//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Movements run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use crate::painter::Bitmap;
use crate::parts::Lens;
use crate::springs::{run, swing};
use crate::Layer;
use smooth_motion::{Moving, Pair, Path, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource};
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

/// Liquid Glass optical parameters (adapted from `SaMaili/liquid-glass-renderer`'s
/// `background-refraction-edge.frag` / `background-all.frag` math).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Liquid {
    /// Refraction displacement strength, 0–100.
    pub refraction: f32,
    /// Bevel/lens depth in logical pixels, 4–60.
    pub depth: f32,
    /// Chromatic aberration (RGB split) strength, 0–100.
    pub dispersion: f32,
    /// Diffusion blur radius inside the glass, 0–24.
    pub frost: f32,
    /// Light direction in degrees, -180–180.
    pub light_angle: f32,
    /// Specular rim & caustic intensity, 0–100.
    pub light_intensity: f32,
    /// Inner bevel sheen spread, 0–100.
    pub splay: f32,
    /// Subtle outer/inner glass border outline opacity, 0–100 (0 removes the border).
    pub border: f32,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    /// None at all, if nobody wants one.
    pub shadow: Option<CompositionNineGridBrush>,
    pub shadow_reach: f32,
    /// How far to the right and down it falls.
    shadow_drop: (f32, f32),
    pub frost_blur: f32,
    pub liquid: Option<Liquid>,
    pub raw_wall: Option<Rc<Bitmap>>,
    pub scale: f32,
    pub dark: bool,
    pub live_mode: bool,
}

/// Appearance parameters for creating a `GlassStyle`.
#[derive(Clone)]
pub struct GlassOptions {
    pub backdrop: Backdrop,
    pub scale: f32,
    pub shadow_strength: f32,
    pub shadow_radius: f32,
    /// 1 for a shadow of round corners, 0 for one of square ones.
    pub round: f32,
    pub blur: f32,
    pub liquid: Option<Liquid>,
    pub raw_wall: Option<Rc<Bitmap>>,
    pub dark: bool,
    /// Where the shadow falls: one pixel that way.
    pub way: (f32, f32),
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, opts: GlassOptions) -> Result<GlassStyle> {
        let GlassOptions { backdrop, scale, shadow_strength: strength, shadow_radius: radius, round, blur, liquid, raw_wall, dark, way } = opts;
        let frost_blur = (blur * scale).max(0.0);
        let reach = (radius * scale).round();
        let strength = strength.clamp(0.0, 1.0);
        let (shadow, shadow_reach) = if strength <= 0.0 || reach < 1.0 {
            (None, 0.0)
        } else {
            let corner = (22.0 * scale * round).round();
            let inset = reach + corner;
            let n = (inset * 2.0) as u32 + 2;
            let px = shadow_pixels(n, reach, corner, strength);
            let layer = gfx.layer()?;
            layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
            layer.stretch()?;
            let nine = gfx.compositor.CreateNineGridBrush()?;
            nine.SetInsets(inset)?;
            nine.SetSource(layer.brush())?;
            (Some(nine), reach)
        };
        let drop = (shadow_reach * 0.18).round();
        let live_mode = matches!(backdrop, Backdrop::Live);
        Ok(GlassStyle { backdrop, shadow, shadow_reach, shadow_drop: (way.0 * drop, way.1 * drop), frost_blur, liquid, raw_wall, scale, dark, live_mode })
    }
}

/// Smooth Snell's-law meniscus refraction displacement (C¹ continuous, no infinite cliff at the edge).
fn meniscus_deflect(u: f32, ior: f32) -> f32 {
    let sin_a = ((1.0 - u) * 0.78).clamp(0.0, 0.78);
    let cos_a = (1.0 - sin_a * sin_a).max(0.08).sqrt();
    let sin_b = sin_a / ior;
    let cos_b = (1.0 - sin_b * sin_b).max(0.01).sqrt();
    let raw = ((sin_a / cos_a) - (sin_b / cos_b)).min(1.5);
    let smooth = (1.0 - u).powf(1.55);
    raw * smooth
}

/// Separable 3-pass box blur over a small BGRA buffer (fast approximation of Gaussian diffusion).
fn box_blur_bgra(buf: &mut [u8], w: usize, h: usize, radius: usize) {
    if w == 0 || h == 0 || radius == 0 {
        return;
    }
    let r = radius.min(w.max(h));
    let mut tmp = vec![0u8; buf.len()];
    let pass = |src: &[u8], dst: &mut [u8], n: usize, lines: usize, step: usize, line: usize| {
        let div = (2 * r + 1) as u32;
        for l in 0..lines {
            let at = |i: isize| l * line + (i.clamp(0, n as isize - 1) as usize) * step;
            for c in 0..3 {
                let mut sum: u32 = (-(r as isize)..=r as isize).map(|i| src[at(i) + c] as u32).sum();
                for i in 0..n as isize {
                    dst[at(i) + c] = (sum / div) as u8;
                    sum = sum + src[at(i + r as isize + 1) + c] as u32 - src[at(i - r as isize) + c] as u32;
                }
            }
            for i in 0..n {
                dst[l * line + i * step + 3] = 255;
            }
        }
    };
    for _ in 0..3 {
        pass(buf, &mut tmp, w, h, 4, w * 4);
        pass(&tmp, buf, h, w, w * 4, 4);
    }
}

/// Bilinear sample of RGB channels (BGRA layout) in one index calculation.
#[inline]
fn sample_rgb(buf: &[u8], w: usize, h: usize, x: f32, y: f32) -> (f32, f32, f32) {
    let fx = x.clamp(0.0, (w - 1) as f32);
    let fy = y.clamp(0.0, (h - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let itx = 1.0 - tx;
    let ity = 1.0 - ty;
    let w00 = itx * ity;
    let w10 = tx * ity;
    let w01 = itx * ty;
    let w11 = tx * ty;
    let i00 = (y0 * w + x0) * 4;
    let i10 = (y0 * w + x1) * 4;
    let i01 = (y1 * w + x0) * 4;
    let i11 = (y1 * w + x1) * 4;
    let b = buf[i00] as f32 * w00 + buf[i10] as f32 * w10 + buf[i01] as f32 * w01 + buf[i11] as f32 * w11;
    let g = buf[i00 + 1] as f32 * w00 + buf[i10 + 1] as f32 * w10 + buf[i01 + 1] as f32 * w01 + buf[i11 + 1] as f32 * w11;
    let r = buf[i00 + 2] as f32 * w00 + buf[i10 + 2] as f32 * w10 + buf[i01 + 2] as f32 * w01 + buf[i11 + 2] as f32 * w11;
    (r, g, b)
}

/// Exact port of Apple iOS 26's `aberrate()` triangular linear dispersion kernel from
/// `SaMaili/liquid-glass-renderer` (`shaders/background-all.frag`).
/// Weights sum to exactly `(R=1.000, G=1.000, B=1.000)` so neutral areas never gain a tint cast.
#[inline]
fn aberrate_sample(buf: &[u8], w: usize, h: usize, cx: f32, cy: f32, ox: f32, oy: f32) -> (f32, f32, f32) {
    const FWD: [f32; 3] = [1.0, 2.0 / 3.0, 1.0 / 3.0];
    const BWD: [f32; 4] = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
    let (mut sr, mut sg, mut sb) = (0.0f32, 0.0f32, 0.0f32);
    for t in FWD {
        let (r, g, _) = sample_rgb(buf, w, h, cx + t * ox, cy + t * oy);
        sr += r * t;
        sg += g * (1.0 - t);
    }
    for t in BWD {
        let (_, g, b) = sample_rgb(buf, w, h, cx - t * ox, cy - t * oy);
        sg += g * (1.0 - t);
        sb += b * t;
    }
    (sr * 0.5, sg * (1.0 / 3.0), sb * 0.5)
}

/// Renders a pixel-accurate Liquid Glass lens texture matching `SaMaili/liquid-glass-renderer`:
/// - Snell's-law meniscus bevel with smooth radial corner blending (even when `depth > corner`)
/// - Exact Apple iOS 26 `aberrate()` dispersion (`R=1.0, G=1.0, B=1.0` — zero hue cast)
/// - Downsampled 3-pass separable Gaussian frost across the full glass surface (corners included)
/// - Crisp 1px SDF Fresnel border with opposite caustic bounce & inner thickness shadow
pub fn render_liquid_preview(src: &Bitmap, overlay: (f32, f32), shape: Shape, liq: &Liquid, scale: f32, dark: bool) -> (u32, u32, Vec<u8>) {
    render_liquid_pixels(src, overlay, shape, liq, scale, dark, false)
}

fn render_liquid_pixels(src: &Bitmap, overlay: (f32, f32), shape: Shape, liq: &Liquid, scale: f32, dark: bool, bevel_only: bool) -> (u32, u32, Vec<u8>) {
    let area = (shape.rect.w * shape.rect.h).max(1.0);
    let res = if area <= 1_000_000.0 { 1.0_f32 } else { (1_000_000.0 / area).sqrt().clamp(0.6, 1.0) };
    let rw = ((shape.rect.w * res).round() as usize).clamp(4, 1920);
    let rh = ((shape.rect.h * res).round() as usize).clamp(4, 1200);
    let (ow, oh) = (overlay.0.max(1.0), overlay.1.max(1.0));
    let (sw, sh) = (src.w.max(1) as usize, src.h.max(1) as usize);
    let sx_scale = (sw as f32 - 1.0) / ow;
    let sy_scale = (sh as f32 - 1.0) / oh;

    let half_w = rw as f32 * 0.5;
    let half_h = rh as f32 * 0.5;
    let min_half = half_w.min(half_h).max(1.0);
    let corner = (shape.radius * res).min(min_half).max(1.0);
    let depth_px = (liq.depth * scale * res).clamp(3.0, min_half);
    let inv_depth = 1.0 / depth_px;

    let has_frost = liq.frost > 0.01;
    // When frost > 0, cover the entire surface (including corners and center) with smooth
    // Figma/iOS Gaussian diffusion instead of mixing with muddy DWM Acrylic underneath.
    let use_bevel_only = bevel_only && !has_frost;
    let refr_amp = (liq.refraction / 100.0) * depth_px * 1.45;
    let disp_amp = (liq.dispersion / 100.0) * 0.65;
    let disp_base = if disp_amp > 0.01 { refr_amp.max(depth_px * 0.16 * disp_amp) } else { refr_amp };
    let use_prism = disp_amp > 0.01 && disp_base > 0.05;

    // Optional aggressively downsampled Gaussian frost buffer (never ds=1!).
    // `mappedFace()` vibrancy & milky veil are pre-baked onto the tiny buffer ONCE
    // instead of running per pixel across the entire panel.
    let blur_sigma = if has_frost { liq.frost * scale * res * 0.85 } else { 0.0 };
    let pad = (disp_base * 1.5 * (1.0 + disp_amp)).ceil().clamp(4.0, 80.0) as usize;
    let frost_buf: Option<(Vec<u8>, usize, usize, f32)> = if has_frost {
        let ds: usize = if blur_sigma >= 12.0 {
            8
        } else if blur_sigma >= 3.0 {
            4
        } else {
            2
        };
        let ds_f = ds as f32;
        let cw = rw + pad * 2;
        let ch = rh + pad * 2;
        let dw = (cw / ds).max(4);
        let dh = (ch / ds).max(4);
        let mut buf = vec![0u8; dw * dh * 4];
        for y in 0..dh {
            let oy = shape.rect.y + ((y as f32 + 0.5) * ds_f - pad as f32) / res;
            let sy = oy * sy_scale;
            for x in 0..dw {
                let ox = shape.rect.x + ((x as f32 + 0.5) * ds_f - pad as f32) / res;
                let sx = ox * sx_scale;
                let (r, g, b) = sample_rgb(&src.bgra, sw, sh, sx, sy);
                let idx = (y * dw + x) * 4;
                buf[idx] = b.round().clamp(0.0, 255.0) as u8;
                buf[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
                buf[idx + 2] = r.round().clamp(0.0, 255.0) as u8;
                buf[idx + 3] = 255;
            }
        }
        let r_ds = (blur_sigma / ds_f).round().max(1.0) as usize;
        box_blur_bgra(&mut buf, dw, dh, r_ds);
        Some((buf, dw, dh, ds_f))
    } else {
        None
    };

    // Unified sampling helper: zero-copy straight from `src` when frost == 0,
    // bilinear upsample from the pre-mapped downsampled frost buffer when frost > 0.
    let (sample_buf, sample_w, sample_h, map_origin_x, map_origin_y, map_scale_x, map_scale_y) = match &frost_buf {
        Some((buf, dw, dh, ds_f)) => (buf.as_slice(), *dw, *dh, pad as f32 / *ds_f, pad as f32 / *ds_f, 1.0 / *ds_f, 1.0 / *ds_f),
        None => (src.bgra.as_slice(), sw, sh, shape.rect.x * sx_scale, shape.rect.y * sy_scale, sx_scale / res, sy_scale / res),
    };

    let rad = liq.light_angle.to_radians();
    let (ldx, ldy) = (rad.cos(), rad.sin());
    let intensity = (liq.light_intensity / 100.0).clamp(0.0, 1.0);
    let splay = (liq.splay / 100.0).clamp(0.0, 1.0);
    let ior = 1.52;
    // Smooth corner transition width so normals never snap diagonally when depth > corner.
    let corner_blend_w = depth_px.max(corner) * 0.70;

    let mut out = vec![0u8; rw * rh * 4];
    for y in 0..rh {
        let sy = (y as f32 + 0.5) - half_h;
        let py = sy.abs();
        let qy = py - half_h + corner;
        for x in 0..rw {
            let sx = (x as f32 + 0.5) - half_w;
            let px = sx.abs();
            let qx = px - half_w + corner;
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            let idx = (y * rw + x) * 4;
            if d > 0.5 {
                continue;
            }

            // Fast path for flat interior pixels well inside the bevel.
            if d < -depth_px - 3.5 {
                if !use_bevel_only {
                    let fx = map_origin_x + x as f32 * map_scale_x;
                    let fy = map_origin_y + y as f32 * map_scale_y;
                    let (r, g, b) = sample_rgb(sample_buf, sample_w, sample_h, fx, fy);
                    out[idx] = b.round().clamp(0.0, 255.0) as u8;
                    out[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
                    out[idx + 2] = r.round().clamp(0.0, 255.0) as u8;
                    out[idx + 3] = 255;
                }
                continue;
            }

            // Smooth corner-wrapping outward normal (eliminates uncovered corners / 45° seams when depth > corner).
            let (gx, gy) = if qx > 0.0 || qy > 0.0 {
                let (mx, my) = (qx.max(0.0), qy.max(0.0));
                let len = mx.hypot(my).max(1e-5);
                (mx / len * sx.signum(), my / len * sy.signum())
            } else {
                let t = ((qx - qy) / corner_blend_w * 0.5 + 0.5).clamp(0.0, 1.0);
                let s = t * t * (3.0 - 2.0 * t);
                let nx = s * sx.signum();
                let ny = (1.0 - s) * sy.signum();
                let len = nx.hypot(ny).max(1e-5);
                (nx / len, ny / len)
            };

            let u = (-d * inv_depth).clamp(0.0, 1.0);
            let bevel_mask = (1.0 - u).powf(1.10);
            let deflect = meniscus_deflect(u, ior);
            let shift = deflect * refr_amp;
            let cx = map_origin_x + x as f32 * map_scale_x;
            let cy = map_origin_y + y as f32 * map_scale_y;
            let bx = cx - gx * shift * map_scale_x;
            let by = cy - gy * shift * map_scale_y;

            // Apple iOS 26 neutral-balanced chromatic aberration along the bevel normal.
            let (mut r, mut g, mut b) = if use_prism {
                let disp = deflect * disp_base * disp_amp;
                aberrate_sample(sample_buf, sample_w, sample_h, bx, by, gx * disp * map_scale_x, gy * disp * map_scale_y)
            } else {
                sample_rgb(sample_buf, sample_w, sample_h, bx, by)
            };

            if !has_frost {
                // Subtle vibrancy lift along the clear refracted bevel.
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let sat = 1.0 + (if dark { 0.28 } else { 0.22 }) * bevel_mask;
                r = (luma + (r - luma) * sat).clamp(0.0, 255.0);
                g = (luma + (g - luma) * sat).clamp(0.0, 255.0);
                b = (luma + (b - luma) * sat).clamp(0.0, 255.0);
            }

            // Directional specular crescent + opposite caustic bounce + inner thickness shadow.
            let ndotl = -(gx * ldx + gy * ldy);
            let bevel_pow = bevel_mask * bevel_mask;
            let bevel_hi = ndotl.max(0.0).powi(2) * bevel_pow * intensity * (0.18 + 0.22 * splay) * 255.0;
            let bevel_opp = (-ndotl).max(0.0).powf(2.4) * bevel_pow * intensity * 0.12 * 255.0;
            let bevel_add = bevel_hi + bevel_opp;
            r = (r + bevel_add).clamp(0.0, 255.0);
            g = (g + bevel_add).clamp(0.0, 255.0);
            b = (b + bevel_add).clamp(0.0, 255.0);

            let shade_band = (1.0 - (d + 2.2).abs() / 1.8).clamp(0.0, 1.0);
            let border = (liq.border / 100.0).clamp(0.0, 1.0);
            let shade_a = shade_band * border * (if dark { 0.16 } else { 0.10 }) * (0.5 + 0.5 * ndotl.abs());
            r *= 1.0 - shade_a;
            g *= 1.0 - shade_a;
            b *= 1.0 - shade_a;

            let border_band = (1.0 - (d + 0.75).abs() / 1.05).clamp(0.0, 1.0);
            let fresnel = (1.0 - (-d).max(0.0) / 3.2).clamp(0.0, 1.0).powi(2);
            let spec = ndotl.max(0.0).powf(1.8) * intensity;
            let opp = (-ndotl).max(0.0).powf(2.2) * intensity * 0.55;
            let base_rim = (if dark { 0.18 } else { 0.26 }) * border;
            let rim_a = (border_band * (base_rim + (0.85 * spec + 0.65 * opp) * border.max(0.0)) + fresnel * 0.10 * border).clamp(0.0, 0.96);

            let edge_aa = (0.5 - d).clamp(0.0, 1.0);
            let lens_a = if use_bevel_only { ((1.0 - u).powf(0.88) * (0.90 + 0.10 * splay)).clamp(0.0, 1.0) } else { 1.0 };

            let out_a = (rim_a + lens_a * (1.0 - rim_a)) * edge_aa;
            let pre_b = (255.0 * rim_a + b * lens_a * (1.0 - rim_a)) * edge_aa;
            let pre_g = (255.0 * rim_a + g * lens_a * (1.0 - rim_a)) * edge_aa;
            let pre_r = (255.0 * rim_a + r * lens_a * (1.0 - rim_a)) * edge_aa;

            out[idx] = pre_b.round().clamp(0.0, 255.0) as u8;
            out[idx + 1] = pre_g.round().clamp(0.0, 255.0) as u8;
            out[idx + 2] = pre_r.round().clamp(0.0, 255.0) as u8;
            out[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    (rw as u32, rh as u32, out)
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

#[derive(Clone)]
struct LiquidCache {
    params: Liquid,
    wall: Option<Rc<Bitmap>>,
    overlay: (f32, f32),
    scale: f32,
    dark: bool,
    bevel_only: bool,
    last_key: Option<(i32, i32, i32, i32, i32)>,
}

/// How far content is from its place on the glass, in physical pixels.
pub struct Slide {
    props: CompositionPropertySet,
    pub x: Moving,
    pub y: Moving,
}
impl Slide {
    pub fn new(gfx: &Gfx) -> Result<Slide> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("y"), 0.0)?;
        Ok(Slide { props, x: Moving::new(0.0), y: Moving::new(0.0) })
    }
    pub fn at(&self, now: Instant) -> (f32, f32) {
        (self.x.value(now), self.y.value(now))
    }
    /// Go to `to`, from where it is, `after` that time. What moves runs out softly first.
    pub fn go(&mut self, now: Instant, to: (f32, f32), how: Path, after: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        for (name, a, to) in [(h!("x"), &mut self.x, to.0), (h!("y"), &mut self.y, to.1)] {
            let mut turn = a.turning(now, to, RUN_ON);
            turn.wait = turn.wait.max(after.as_secs_f32());
            a.go(now, to, how, turn, None);
            start(&c, &self.props, name, a, now)?;
        }
        Ok(())
    }
    /// Something that is only moved by this.
    pub fn carries(&self, v: &ContainerVisual) -> Result<()> {
        let x = v.Compositor()?.CreateExpressionAnimationWithExpression(h!("Vector3(s.x, s.y, 0)"))?;
        x.SetReferenceParameter(h!("s"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }
    pub fn left(&self, now: Instant) -> Duration {
        self.x.left(now, 0.5).max(self.y.left(now, 0.5))
    }
}

/// Frames of the monitor, counted while something moves.
pub static FRAMES: AtomicU64 = AtomicU64::new(0);

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    /// The movements behind the numbers in `props`.
    parts: CompositionPropertySet,
    backdrop: SpriteVisual,
    lens: Layer,
    gpu_lens: RefCell<Option<crate::liquid_gpu::GpuLens>>,
    sheen: SpriteVisual,
    tint: SpriteVisual,
    /// Hardly a trace of white, and only while the glass is drawn anew.
    veil: SpriteVisual,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    body: ContainerVisual,
    /// Holds the content, and cuts it to the shape while something moves (see `cut`).
    pane: ContainerVisual,
    inside: CompositionGeometricClip,
    is_cut: Cell<bool>,
    /// Its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Moving; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    bare: Cell<bool>,
    /// There is no glass at all, not even the live one.
    gone: Cell<bool>,
    /// Whether it throws a shadow, while it is not bare.
    shaded: Cell<bool>,
    lifted: Cell<(f32, f32)>,
    /// How much higher and rounder it is under the lens.
    swells: Cell<(f32, f32, f32)>,
    /// How much of that there is, 0 to 1: the strength of the lens, followed here for the picture in the glass.
    swollen: RefCell<Moving>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    liquid_cache: RefCell<Option<LiquidCache>>,
    /// It was on the move at the last look.
    settling: Cell<bool>,
    /// When its picture was last made.
    baked: Cell<Option<Instant>>,
    /// The frame of the monitor that was for.
    frame: Cell<u64>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];
/// What still moves may go past where it was heading by so many pixels, when it has to turn round.
const RUN_ON: f32 = 12.0;

/// Number `i` of a shape follows its movement, and is larger by so much while the lens is at work.
fn sum(props: &CompositionPropertySet, parts: &CompositionPropertySet, i: usize, more: Option<(&Lens, f32)>) -> Result<()> {
    let extra = more.map_or(String::new(), |m| format!(" + l.k * {}", m.1));
    let e = props.Compositor()?.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("p.{}{extra}", NAMES[i])))?;
    e.SetReferenceParameter(h!("p"), parts)?;
    if let Some((l, _)) = more {
        l.bind(&e)?;
    }
    props.StartAnimation(NAMES[i], &e)
}

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let parts = c.CreatePropertySet()?;
        for (i, n) in NAMES.iter().enumerate() {
            parts.InsertScalar(n, 0.0)?;
            sum(&props, &parts, i, None)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, Min(g.w, g.h) / 2), Min(g.r, Min(g.w, g.h) / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let backdrop = c.CreateSpriteVisual()?;
        backdrop.StartAnimation(h!("Offset"), &pos3)?;
        backdrop.StartAnimation(h!("Size"), &size)?;
        body.Children()?.InsertAtTop(&backdrop)?;

        let lens = gfx.layer()?;
        lens.stretch()?;
        lens.visual.StartAnimation(h!("Offset"), &pos3)?;
        lens.visual.StartAnimation(h!("Size"), &size)?;
        lens.visual.SetIsVisible(false)?;
        body.Children()?.InsertAtTop(&lens.visual)?;

        let (sheen, tint, veil) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        veil.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 1, R: 255, G: 255, B: 255 })?)?;
        veil.SetOpacity(0.0)?;
        for v in [&sheen, &tint, &veil] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        sheen.SetIsVisible(false)?;
        let content = c.CreateContainerVisual()?;
        let pane = c.CreateContainerVisual()?;
        pane.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        pane.Children()?.InsertAtTop(&content)?;
        // Within the rim, which then covers the cut.
        let inner = c.CreateRoundedRectangleGeometry()?;
        inner.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 1, g.py - g.h * g.ay + 1)"))?)?;
        inner.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 2, 0), Max(g.h - 2, 0))"))?)?;
        inner.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Max(Min(g.r, g.h / 2) - 1, 0), Max(Min(g.r, g.h / 2) - 1, 0))"))?)?;
        let inside = c.CreateGeometricClipWithGeometry(&inner)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Max(Min(g.r, Min(g.w, g.h) / 2) - 0.5, 0), Max(Min(g.r, Min(g.w, g.h) / 2) - 0.5, 0))"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&pane)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            parts,
            backdrop,
            lens,
            gpu_lens: RefCell::new(None),
            sheen,
            tint,
            veil,
            shadow,
            rim,
            body,
            pane,
            inside,
            is_cut: Cell::new(false),
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new(std::array::from_fn(|_| Moving::new(0.0))),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            bare: Cell::new(false),
            gone: Cell::new(false),
            shaded: Cell::new(true),
            lifted: Cell::new((0.0, 0.0)),
            swells: Cell::new((0.0, 0.0, 0.0)),
            swollen: RefCell::new(Moving::new(0.0)),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
            liquid_cache: RefCell::new(None),
            settling: Cell::new(false),
            baked: Cell::new(None),
            frame: Cell::new(0),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    fn bake_liquid(&self, shape: Shape, force: bool) -> Result<()> {
        if self.gone.get() {
            return Ok(());
        }
        let mut slot = self.liquid_cache.borrow_mut();
        let Some(cache) = slot.as_mut() else {
            self.lens.visual.SetIsVisible(false)?;
            if let Some(gl) = self.gpu_lens.borrow().as_ref() {
                gl.visual.SetIsVisible(false)?;
            }
            return Ok(());
        };
        if shape.rect.w < 4.0 || shape.rect.h < 4.0 {
            return Ok(());
        }
        let Some(wall) = cache.wall.as_ref() else {
            self.lens.visual.SetIsVisible(false)?;
            if let Some(gl) = self.gpu_lens.borrow().as_ref() {
                gl.visual.SetIsVisible(false)?;
            }
            return Ok(());
        };
        let key =
            ((shape.rect.x / 2.0).round() as i32, (shape.rect.y / 2.0).round() as i32, (shape.rect.w / 2.0).round() as i32, (shape.rect.h / 2.0).round() as i32, (shape.radius / 2.0).round() as i32);
        if !force && cache.last_key == Some(key) {
            return Ok(());
        }
        self.baked.set(Some(Instant::now()));
        let goal = self.seen_target().rect;
        // Prefer hardware D3D11 HLSL shader (< 0.3 ms/frame, full 60 FPS, silky GPU Gaussian frost).
        // Falls back cleanly to CPU rasterization if no hardware GPU is available.
        let mut rendered_gpu = false;
        if let Some(gpu) = crate::liquid_gpu::LiquidGpu::shared() {
            let mut gl_slot = self.gpu_lens.borrow_mut();
            if gl_slot.is_none() {
                if let Ok(gl) = crate::liquid_gpu::GpuLens::new(&self.gfx.compositor, gpu, goal.w.round() as u32, goal.h.round() as u32) {
                    let _ = gl.visual.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?);
                    let _ = gl.visual.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?);
                    let _ = self.backdrop.Parent()?.Children()?.InsertAbove(&gl.visual, &self.lens.visual);
                    *gl_slot = Some(gl);
                }
            }
            if let Some(gl) = gl_slot.as_mut() {
                if gl.render(wall, cache.overlay, shape, (goal.w, goal.h), self.still(Instant::now()), &cache.params, cache.scale, cache.dark, cache.bevel_only).is_ok() {
                    let _ = gl.visual.SetIsVisible(true);
                    let _ = self.lens.visual.SetIsVisible(false);
                    rendered_gpu = true;
                }
            }
        }
        if !rendered_gpu {
            if let Some(gl) = self.gpu_lens.borrow().as_ref() {
                let _ = gl.visual.SetIsVisible(false);
            }
            let (pw, ph, px) = render_liquid_pixels(wall, cache.overlay, shape, &cache.params, cache.scale, cache.dark, cache.bevel_only);
            self.lens.paint(pw as f32, ph as f32, 1.0, |p| p.raw(pw, ph, &px))?;
            self.lens.stretch()?;
            self.lens.visual.SetIsVisible(true)?;
        }
        cache.last_key = Some(key);
        Ok(())
    }

    /// Drops the GPU swap chain and clears any cached Liquid Glass texture references.
    fn release_lens(&self) {
        let _ = self.lens.visual.SetIsVisible(false);
        if let Some(gl) = self.gpu_lens.borrow_mut().take() {
            let _ = gl.visual.SetIsVisible(false);
            if let Ok(parent) = gl.visual.Parent() {
                let _ = parent.Children().and_then(|kids| kids.Remove(&gl.visual));
            }
        }
    }

    pub fn update_raw_wall(&self, wall: Rc<Bitmap>) -> Result<()> {
        let mut slot = self.liquid_cache.borrow_mut();
        let Some(cache) = slot.as_mut() else { return Ok(()) };
        cache.wall = Some(wall);
        cache.last_key = None;
        drop(slot);
        if self.visible() {
            // Bake at the live animated shape (not target!) so opening/closing Start never squishes.
            let now = Instant::now();
            let cur = self.seen(now);
            let _ = self.bake_liquid(cur, true);
        }
        Ok(())
    }

    fn apply_liquid_rim(&self, border_pct: f32) -> Result<()> {
        let b = (border_pct / 100.0).clamp(0.0, 1.0);
        if b <= 0.005 {
            return self.rim.SetIsVisible(false);
        }
        let c = &self.gfx.compositor;
        let shape = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        let a = 0.28 * b;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(Color::WHITE.alpha(a)))?)?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(Color::WHITE.alpha(a * 0.45)))?)?;
        shape.SetStrokeThickness(1.0)?;
        shape.SetStrokeBrush(&rim)?;
        self.rim.SetIsVisible(true)
    }

    /// Updates only the Liquid Glass parameters without rebuilding brushes, layers, or UI text.
    pub fn update_liquid(&self, params: Liquid) -> Result<()> {
        let mut slot = self.liquid_cache.borrow_mut();
        let Some(cache) = slot.as_mut() else { return Ok(()) };
        if cache.params == params {
            return Ok(());
        }
        cache.params = params;
        cache.last_key = None;
        drop(slot);
        let _ = self.apply_liquid_rim(params.border);
        if self.visible() {
            let cur = self.seen(Instant::now());
            let _ = self.bake_liquid(cur, true);
        }
        Ok(())
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        match (&s.backdrop, s.liquid) {
            (Backdrop::Live, Some(liq)) => {
                // When we have a live desktop capture, keep `backdrop` completely transparent so
                // neither `frost == 0` nor `frost > 0` picks up muddy DWM Acrylic underneath.
                // Our `lens` layer handles both clear refraction and Figma/iOS Gaussian frost.
                if liq.frost <= 0.01 || s.raw_wall.is_some() {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(Color::BLACK.alpha(0.0)))?)?;
                    self.backdrop.SetOpacity(0.0)?;
                } else {
                    let host: CompositionBrush = c.CreateHostBackdropBrush()?.cast()?;
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let mut node: IGraphicsEffectSource = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.6 } else { 1.38 }).cast()?;
                    let extra = ((liq.frost - 6.0).max(0.0) * s.scale * 1.4).max(0.0);
                    if extra > 0.25 {
                        node = Effect::blur(node, extra).cast()?;
                    }
                    let fx: IGraphicsEffect = node.cast()?;
                    let b = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    b.SetSourceParameter(h!("behind"), &host)?;
                    self.backdrop.SetBrush(&b)?;
                    self.backdrop.SetOpacity((liq.frost / 8.0).clamp(0.12, 1.0))?;
                }
            }
            (Backdrop::Live, None) => {
                // In Blur mode, wire the Blur slider directly to the live backdrop:
                // 0 removes blur entirely, 1..=8 ramps Acrylic haze, 8..=24 adds Gaussian blur.
                if s.frost_blur <= 0.01 {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(Color::BLACK.alpha(0.0)))?)?;
                    self.backdrop.SetOpacity(0.0)?;
                } else if let Ok(host) = c.CreateHostBackdropBrush() {
                    let host: CompositionBrush = host.cast()?;
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let mut node: IGraphicsEffectSource = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 }).cast()?;
                    let extra = (s.frost_blur - 16.0 * s.scale).max(0.0) * 1.1;
                    if extra > 0.25 {
                        node = Effect::blur(node, extra).cast()?;
                    }
                    let fx: IGraphicsEffect = node.cast()?;
                    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &host)?;
                    self.backdrop.SetBrush(&brush)?;
                    self.backdrop.SetOpacity((s.frost_blur / (16.0 * s.scale)).clamp(0.12, 1.0))?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                    self.backdrop.SetOpacity(1.0)?;
                }
            }
            (Backdrop::Wallpaper(b), _) => {
                self.backdrop.SetBrush(b)?;
                self.backdrop.SetOpacity(1.0)?;
            }
            (Backdrop::Solid, _) => {
                self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                self.backdrop.SetOpacity(1.0)?;
            }
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            // In Liquid Glass mode, menus over panels follow glass_frost instead of look.blur.
            // Skip stacking the compositor BackdropBrush behind an active raw-wall Liquid Glass lens
            // so rounded corners, resizes, or initial frames cannot flash a mismatched backdrop.
            let menu_blur = match s.liquid {
                Some(liq) => (liq.frost * s.scale).max(0.0),
                None => s.frost_blur,
            };
            let lens_active = s.liquid.is_some() && s.raw_wall.is_some();
            let show = live && !lens_active && menu_blur > 0.25;
            if show {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, menu_blur))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(show)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }

        // Update the optical Liquid Glass lens layer.
        if let Some(liq) = s.liquid {
            if matches!(s.backdrop, Backdrop::Solid) {
                self.liquid_cache.replace(None);
                self.release_lens();
            } else {
                let ov = self.rim.Size()?;
                self.liquid_cache.replace(Some(LiquidCache { params: liq, wall: s.raw_wall.clone(), overlay: (ov.X, ov.Y), scale: s.scale, dark: s.dark, bevel_only: s.live_mode, last_key: None }));
                let cur = self.seen(Instant::now());
                let _ = self.bake_liquid(cur, true);
            }
        } else {
            self.liquid_cache.replace(None);
            self.release_lens();
        }

        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        if s.liquid.is_some() {
            // Keep Liquid Glass tint neutral (never coloured by the UI accent hue) so
            // chromatic aberration and refracted wallpaper colours stay completely natural.
            let base = if p.dark { Color { r: 0.08, g: 0.09, b: 0.11, a: p.tint.0.a * 0.62 } } else { Color::WHITE.alpha(p.tint.0.a * 0.50) };
            let deep = if p.dark { Color { r: 0.05, g: 0.06, b: 0.08, a: p.tint.1.a * 0.66 } } else { Color::WHITE.alpha(p.tint.1.a * 0.44) };
            tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(base))?)?;
            tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(deep))?)?;
        } else {
            tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.tint.0))?)?;
            tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.tint.1))?)?;
        }
        self.tint.SetBrush(&tint)?;

        let shape = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        if let Some(liq) = s.liquid {
            self.sheen.SetIsVisible(false)?;
            let _ = self.apply_liquid_rim(liq.border);
        } else {
            self.rim.SetIsVisible(true)?;
            self.sheen.SetIsVisible(false)?;
            let rim = c.CreateLinearGradientBrush()?;
            rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim.0))?)?;
            rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.1))?)?;
            shape.SetStrokeThickness(if p.edge.is_some() { 2.0 } else { 1.0 })?;
            shape.SetStrokeBrush(&rim)?;
        }

        if let Some(brush) = &s.shadow {
            let r = s.shadow_reach;
            self.shadow.SetBrush(brush)?;
            self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {}, g.py - g.h * g.ay - {}, 0)", r - s.shadow_drop.0, r - s.shadow_drop.1)))?)?;
            self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)?;
            self.shadow.SetIsVisible(true)
        } else {
            self.shadow.SetIsVisible(false)
        }
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.pane.SetSize(s)?;
        self.body.SetSize(s)?;
        if let Some(cache) = self.liquid_cache.borrow_mut().as_mut() {
            cache.overlay = (w, h);
            cache.last_key = None;
        }
        Ok(())
    }

    /// Cut the content to the shape, with smooth edges. Only needed while the glass or the content moves:
    /// at rest it fits, and is left alone.
    pub fn cut(&self, on: bool) -> Result<()> {
        if self.is_cut.replace(on) == on {
            return Ok(());
        }
        self.pane.SetBorderMode(if on { CompositionBorderMode::Soft } else { CompositionBorderMode::Inherit })?;
        if on {
            self.pane.SetClip(&self.inside)
        } else {
            self.pane.SetClip(None)
        }
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32, slide: &Slide) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax + s.x, g.py - {h} * g.ay + s.y, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        x.SetReferenceParameter(h!("s"), &slide.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    /// Tie a visual to `(dx, dy)` relative to the glass's animated top-left corner.
    pub fn pin_offset(&self, v: &Visual, dx: f32, dy: f32) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax + {dx}, g.py - g.h * g.ay + {dy}, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    /// Tie something small to the edge the glass rests on: at `x` when the glass is `whole` wide, and from there it
    /// gets the part `along` of what the glass is wider. When the glass is higher than that by itself, it goes `lift` away from the edge.
    pub fn moor(&self, v: &ContainerVisual, (w, h): (f32, f32), x: f32, whole: f32, along: f32, lift: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let at = self
            .expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax + {x} + (g.w - {whole}) * {along}, g.py - {h} * g.ay - (2 * g.ay - 1) * {lift} * Clamp((g.h - {h}) / {}, 0, 1), 0)", h * 2.0)))?;
        v.StartAnimation(h!("Offset"), &at)
    }

    /// Have something show only while the glass is large: not at all up to a height of `from`, and wholly from `to` on.
    pub fn show_from(&self, v: &impl Interface, from: f32, to: f32) -> Result<()> {
        let x = self.expr(&HSTRING::from(format!("Clamp((g.h - {from}) / {}, 0, 1)", to - from)))?;
        v.cast::<Visual>()?.StartAnimation(h!("Opacity"), &x)
    }

    /// Make room for what the lens magnifies: so much wider and higher, away from the edge it rests on, and rounder.
    pub fn swell(&self, lens: &Lens, by: (f32, f32, f32)) -> Result<()> {
        if self.swells.replace(by) == by {
            return Ok(());
        }
        sum(&self.props, &self.parts, 2, Some((lens, by.0)))?;
        sum(&self.props, &self.parts, 3, Some((lens, by.1)))?;
        sum(&self.props, &self.parts, 4, Some((lens, by.2)))
    }

    /// The lens is on its way to the strength `k`, on the same spring.
    pub fn swelling(&self, k: f32, on: Option<Spring>) {
        self.swollen.borrow_mut().go(Instant::now(), k, on.into(), Default::default(), None);
    }
    fn swelled(&self, s: Shape, k: f32) -> Shape {
        let ((side, up, round), (ax, ay)) = (self.swells.get(), self.anchor.get());
        let r = s.rect;
        Shape { rect: rect(r.x - side * k * ax, r.y - up * k * ay, r.w + side * k, r.h + up * k), radius: s.radius + round * k }
    }
    /// The shape with what the lens adds to it, as it is seen.
    pub fn seen(&self, now: Instant) -> Shape {
        let k = self.swollen.borrow().value(now);
        self.swelled(self.shape(now), k)
    }
    /// Where that is heading.
    pub fn seen_target(&self) -> Shape {
        let k = self.swollen.borrow().target();
        self.swelled(self.target(), k)
    }
    fn still(&self, now: Instant) -> bool {
        self.settled(now) && self.swollen.borrow().settled(now)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, how: impl Into<Pair>) -> Result<()> {
        let Pair { across, down, heave } = how.into();
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        let taller = if vals[3].target() == target[3] { 0.0 } else { (target[3] - vals[3].value(now)).abs() };
        // Away from the edge it rests on.
        let aside = heave.filter(|_| taller > 0.0).map(|h| (h, taller * (1.0 - 2.0 * self.anchor.get().1)));
        // The place goes with the size on the same side, or the edges would wobble.
        let turns = [2, 3].map(|i| vals[i].turning(now, target[i], RUN_ON));
        for (i, a) in vals.iter_mut().enumerate() {
            let (path, turn) = if matches!(i, 1 | 3) { (down, turns[1]) } else { (across, turns[0]) };
            let aside = aside.filter(|_| i == 1);
            let stays = a.target() == target[i] && (path != Path::Jump || a.settled(now));
            if !stays || aside.is_some() {
                a.go(now, target[i], path, turn, aside);
                start(&self.gfx.compositor, &self.parts, NAMES[i], a, now)?;
            }
        }
        drop(vals);
        // Bake at the current animated shape rather than the final target so spring
        // open/close transitions (like the Win/Start menu) never stretch the glass texture.
        let cur = self.seen(now);
        let _ = self.bake_liquid(cur, false);
        self.frame.set(FRAMES.load(Relaxed));
        Ok(())
    }
    /// Put what has arrived where it belongs once more. A spring that runs while the screen is off can get
    /// stuck on its way, and nothing tells.
    pub fn settle(&self) -> Result<()> {
        let now = Instant::now();
        for (a, name) in self.values.borrow().iter().zip(NAMES) {
            if a.settled(now) {
                start(&self.gfx.compositor, &self.parts, name, a, now)?;
            }
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.release_lens();
        self.root.SetIsVisible(false)
    }
    /// Have all of it drawn again for a moment. Windows keeps the blur it has until something in front of
    /// it changes, even one that was made while other glass was open.
    pub fn freshen(&self) -> Result<()> {
        fade(&self.veil, Some(1.0), 0.0, Duration::from_millis(1500), Duration::ZERO)
    }
    /// Only what is in it can be seen, because it lies on glass that is there for several.
    pub fn bare(&self, on: bool, time: Duration) -> Result<()> {
        if self.bare.replace(on) == on {
            return Ok(());
        }
        let parts: [Visual; 3] = [self.backdrop.cast()?, self.tint.cast()?, self.rim.cast()?];
        parts.iter().try_for_each(|v| fade(v, None, if on { 0.0 } else { 1.0 }, time, Duration::ZERO))?;
        fade(&self.shadow, None, if on || !self.shaded.get() { 0.0 } else { 1.0 }, time, Duration::ZERO)
    }
    /// Take the glass away and leave what is in it, or bring it back.
    pub fn without(&self, on: bool) -> Result<()> {
        if self.gone.replace(on) == on {
            return Ok(());
        }
        // Not their visibility, which goes with the style.
        let to = if on { 0.0 } else { 1.0 };
        self.body.SetOpacity(to)?;
        self.rim.SetOpacity(to)?;
        self.shadow.SetOpacity(to)?;
        if !on {
            let _ = self.bake_liquid(self.seen(Instant::now()), true);
        }
        Ok(())
    }
    /// Let its shadow come or go.
    pub fn shade(&self, on: bool, time: Duration) -> Result<()> {
        if self.shaded.replace(on) == on || self.bare.get() {
            return Ok(());
        }
        fade(&self.shadow, None, if on { 1.0 } else { 0.0 }, time, Duration::ZERO)
    }
    /// It ends where windows begin, so it throws no shadow on them.
    pub fn flat(&self) -> Result<()> {
        self.shadow.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by so many pixels; none to lie down again.
    pub fn lift(&self, by: (f32, f32), on: Option<Spring>) -> Result<()> {
        let was = self.lifted.replace(by);
        if was.0 != by.0 {
            go(&self.root, h!("Offset.X"), None, by.0, on, Duration::ZERO)?;
        }
        if was.1 != by.1 {
            go(&self.root, h!("Offset.Y"), None, by.1, on, Duration::ZERO)?;
        }
        Ok(())
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.fade_out(time)?;
        zoom(&self.root, None, 0.96, time)
    }
    /// Appear in place. On its way out it turns around where it is.
    pub fn fade_in(&self, time: Duration) -> Result<()> {
        let from = (!self.leaving()).then_some(0.0);
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, from, 1.0, time, Duration::ZERO)
    }
    pub fn fade_out(&self, time: Duration) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)
    }
    /// The same for an island that leaves the row for good: farther and slower, so that it can be seen beside the others closing the gap.
    pub fn pop_away(&self, center: (f32, f32), time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        self.root.SetCenterPoint(Vector3 { X: center.0, Y: center.1, Z: 0.0 })?;
        let v: Visual = self.root.cast()?;
        let c = v.Compositor()?;
        // `ease` does most of its way at once, which on the way out looks as if there was nothing at all.
        let even = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.4, Y: 0.0 }, Vector2 { X: 0.7, Y: 0.6 })?;
        let run = |name: &HSTRING, to: f32| {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, to, &even)?;
            a.SetDuration(span(time))?;
            crate::springs::run(&v.cast()?, name, &a)
        };
        run(h!("Opacity"), 0.0)?;
        SIDES.iter().try_for_each(|n| run(n, 0.7))
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out` and keep Liquid Glass synchronized while a spring transition settles.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        if self.visible() && self.liquid_cache.borrow().is_some() && !self.still(now) {
            self.settling.set(true);
            // Everything that happens asks for a look here. One picture for each frame of the monitor is what it takes:
            // fewer, and the glass is stretched in between; more are a waste. The wait is for when nobody counts them.
            const FRAME: Duration = Duration::from_millis(6);
            const LOST: Duration = Duration::from_millis(16);
            let frame = FRAMES.load(Relaxed);
            if self.frame.get() == frame && self.baked.get().is_some_and(|t| now < t + LOST) {
                return Ok(Some(now + FRAME));
            }
            self.frame.set(frame);
            let _ = self.bake_liquid(self.seen(now), true);
            return Ok(Some(now + FRAME));
        }
        if self.settling.take() && self.visible() {
            // Once more at the size it has now: anything else is stretched to fit, and looks soft.
            let _ = self.bake_liquid(self.seen_target(), true);
        }
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Have the compositor do what `a` does from now on. `a` has just set out.
fn start(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &Moving, now: Instant) -> Result<()> {
    if a.settled(now) {
        props.InsertScalar(name, a.target())?;
        return put(props, name, a.target());
    }
    let points = a.points(0.1);
    let (x, line, all) = (c.CreateScalarKeyFrameAnimation()?, c.CreateLinearEasingFunction()?, points[points.len() - 1].0);
    for (t, v) in &points {
        x.InsertKeyFrameWithEasingFunction((t / all).min(1.0), *v, &line)?;
    }
    x.SetDuration(span(Duration::from_secs_f32(all)))?;
    props.StartAnimation(name, &x)
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_by(ease, v, from, to, time, delay)
}
/// Stays in sight for most of the time, for what should be seen leaving.
pub fn fade_late(v: &impl Interface, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_by(|c| c.CreateCubicBezierEasingFunction(Vector2 { X: 0.4, Y: 0.0 }, Vector2 { X: 0.85, Y: 1.0 }), v, None, to, time, delay)
}
fn fade_by(ease: impl Fn(&Compositor) -> Result<CubicBezierEasingFunction>, v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| run(&v.cast()?, n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    run(&o, name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    go_at(o, name, from, to, on, after, None)
}
/// The same with a speed of its own to set out with.
pub fn go_at(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration, speed: Option<f32>) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if let Some(v) = speed {
        a.SetInitialVelocity(v)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    swing(&o, name, &a, s, to, after)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Liquid water-drop squash-and-stretch keyframe curve on `Scale.X` / `Scale.Y`.
pub fn water_drop(v: &impl Interface, time: Duration, enter: bool) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let dur = span(time.max(Duration::from_millis(1)));
    type Curve = &'static [(f32, f32)];
    let (kx, ky): (Curve, Curve) = if enter {
        (&[(0.0, 0.56), (0.35, 0.78), (0.68, 1.12), (0.86, 0.97), (1.0, 1.0)], &[(0.0, 1.48), (0.35, 1.24), (0.68, 0.88), (0.86, 1.03), (1.0, 1.0)])
    } else {
        (&[(0.0, 1.0), (0.45, 0.86), (1.0, 0.60)], &[(0.0, 1.0), (0.45, 1.16), (1.0, 1.42)])
    };
    for (prop, keys) in [(h!("Scale.X"), kx), (h!("Scale.Y"), ky)] {
        let a = c.CreateScalarKeyFrameAnimation()?;
        let e = ease(&c)?;
        for (i, &(t, val)) in keys.iter().enumerate() {
            if i == 0 {
                a.InsertKeyFrame(t, val)?;
            } else {
                a.InsertKeyFrameWithEasingFunction(t, val, &e)?;
            }
        }
        a.SetDuration(dur)?;
        v.StartAnimation(prop, &a)?;
    }
    Ok(())
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}
