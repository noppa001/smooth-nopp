//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, single, span, ui_color};
use crate::painter::TextStyle;
use crate::springs::{run, swing};
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// Move a visual to a place from wherever it is, always in the same time. A spring would go on with the speed it was led
/// with by hand, and shoot past.
pub fn settle(v: &impl Interface, x: f32, y: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    for (name, to) in [(h!("Offset.X"), x), (h!("Offset.Y"), y)] {
        if time.is_zero() {
            put(&v, name, to)?;
            continue;
        }
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &c.CreateCubicBezierEasingFunction(v2(0.25, 0.1), v2(0.2, 1.0))?)?;
        a.SetDuration(span(time))?;
        run(&v.cast()?, name, &a)?;
    }
    Ok(())
}

/// Move a visual to a place, on a spring or at once.
pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

/// Let a visual go on up or down as fast as it was pushed, in pixels per second.
pub fn push(v: &impl Interface, y: f32, speed: f32, s: Spring) -> Result<()> {
    let v: CompositionObject = v.cast()?;
    let a = v.Compositor()?.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetInitialVelocity(speed)?;
    a.SetFinalValue(&single(y)?)?;
    swing(&v, h!("Offset.Y"), &a, s, y, Duration::ZERO)
}

/// A rounded outline or highlight that glides from place to place.
pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    /// Where it stands, and until when it can be seen if it is on its way out.
    at: Cell<Option<(Rect, Option<Instant>)>>,
    /// Holds its place while a lens decides how much larger it is drawn.
    base: Option<CompositionPropertySet>,
}
const PLACE: [&HSTRING; 4] = [h!("Offset.X"), h!("Offset.Y"), h!("Size.X"), h!("Size.Y")];
const BASE: [&HSTRING; 4] = [h!("x"), h!("y"), h!("w"), h!("h")];
const ROUND: &HSTRING = h!("q");

impl Frame {
    /// `line`: thickness of the outline; 0 for a filled highlight.
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None), base: None };
        f.color(gfx, col)?;
        Ok(f)
    }
    /// From now on it grows and moves with what is in it, `pad` away from that on every side. It may get as much
    /// larger than its area as that is deep. `upright`: the bar runs down.
    pub fn magnified(mut self, lens: &Lens, by: Growth, pad: f32, upright: bool) -> Result<Frame> {
        let c = self.visual.Compositor()?;
        let base = c.CreatePropertySet()?;
        for n in BASE {
            base.InsertScalar(n, 0.0)?;
        }
        base.InsertScalar(ROUND, 0.0)?;
        let area = self.visual.Size()?;
        let (side, room) = if upright { (area.X, 0.0) } else { (0.0, area.Y) };
        self.visual.SetOffset(v3(-side, -room))?;
        self.visual.SetSize(v2(area.X + side * 2.0, area.Y + room * 2.0))?;
        let (more, (across, down)) = (by.at(if upright { "(g.y + g.h / 2)" } else { "(g.x + g.w / 2)" }), by.shift);
        for (name, e) in [
            (h!("Offset"), format!("Vector2(g.x + {side} + l.k * {across} - (g.w - {pad} * 2) * {more} / 2, g.y + {room} + l.k * {down} - (g.h - {pad} * 2) * {more} / 2)")),
            (h!("Size"), format!("Vector2(g.w + (g.w - {pad} * 2) * {more}, g.h + (g.h - {pad} * 2) * {more})")),
            // As round as it is meant to be when it is large, and a circle as long as it is too small for that.
            (h!("CornerRadius"), format!("Vector2(1, 1) * Min(g.q, Min(g.w + (g.w - {pad} * 2) * {more}, g.h + (g.h - {pad} * 2) * {more}) / 2)")),
        ] {
            let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
            e.SetReferenceParameter(h!("g"), &base)?;
            lens.bind(&e)?;
            self.geo.StartAnimation(name, &e)?;
        }
        self.base = Some(base);
        Ok(self)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get().filter(|a| a.1.is_none()).map(|a| a.0)
    }
    /// The same, or where it is just fading.
    pub fn seen(&self) -> Option<Rect> {
        self.at.get().filter(|a| a.1.is_none_or(|end| Instant::now() < end)).map(|a| a.0)
    }
    /// Glides when it can be seen, otherwise appears in place.
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let (was, shown) = (self.seen(), self.at().is_some());
        self.at.set(Some((r, None)));
        if !shown {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        if was == Some(r) {
            return Ok(());
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        match &self.base {
            Some(b) => b.InsertScalar(ROUND, radius)?,
            None => self.geo.SetCornerRadius(v2(q, q))?,
        }
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                if self.base.is_none() {
                    self.geo.SetOffset(v2(a.x, a.y))?;
                    self.geo.SetSize(v2(a.w, a.h))?;
                }
                let (o, parts) = self.parts(a)?;
                parts.into_iter().try_for_each(|(n, v)| put(&o, n, v))?;
            }
        }
        Ok(())
    }
    /// Put it where it was sent, for the reason `Glass::settle` gives.
    pub fn settle(&self) -> Result<()> {
        let (Some(r), i) = (self.at(), self.line / 2.0) else { return Ok(()) };
        let (o, parts) = self.parts(r.inset(i, i))?;
        parts.into_iter().try_for_each(|(n, v)| put(&o, n, v))
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        let (o, parts) = self.parts(a)?;
        parts.into_iter().try_for_each(|(n, v)| go(&o, n, None, v, Some(on), Duration::ZERO))
    }
    /// What holds the four numbers of its place, and their names there.
    fn parts(&self, a: Rect) -> Result<(CompositionObject, [(&'static HSTRING, f32); 4])> {
        let (o, n) = match &self.base {
            Some(b) => (b.cast()?, BASE),
            None => (self.geo.cast()?, PLACE),
        };
        Ok((o, [(n[0], a.x), (n[1], a.y), (n[2], a.w), (n[3], a.h)]))
    }
    /// Light that spreads from a point inside the highlight, `reach` far, and keeps to its outline however that changes.
    pub fn bloom(&self, gfx: &Gfx, at: (f32, f32), reach: f32, col: Color, time: Duration) -> Result<ContainerVisual> {
        let c = &gfx.compositor;
        let (off, size) = (self.visual.Offset()?, self.visual.Size()?);
        let v = c.CreateContainerVisual()?;
        v.SetOffset(off)?;
        v.SetSize(size)?;
        v.SetClip(&c.CreateGeometricClipWithGeometry(&self.geo)?)?;
        crate::play::spread(gfx, &v, (at.0 - off.X, at.1 - off.Y), reach, col, time)?;
        Ok(v)
    }
    /// Draw in by `by` under a finger, and out again with 0.
    pub fn squeeze(&self, by: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at(), on) {
            (Some(r), Some(s)) => self.shape_to(r.inset(i, i), s),
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        self.hide_after(time, Duration::ZERO)
    }
    /// Wait a little before it fades: on the way over the gap to the next place it should not blink.
    pub fn hide_after(&self, time: Duration, wait: Duration) -> Result<()> {
        let Some((r, end)) = self.at.get() else { return Ok(()) };
        let gone = Instant::now() + wait + time;
        if end.is_some_and(|t| t <= gone) {
            return Ok(());
        }
        self.at.set(Some((r, Some(gone))));
        fade(&self.visual, None, 0.0, time, wait)
    }
}

/// Bars that dance to the music.
pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shapes: Vec<CompositionSpriteShape>,
}
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        let step = r.w / BAR.len() as f32;
        let w = (step * 0.62).round().max(2.0);
        let mut shapes = vec![];
        for (i, n) in BAR.iter().enumerate() {
            props.InsertScalar(n, 0.0)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = (i as f32 * step + (step - w) / 2.0).round();
            let tall = format!("({w} + ({} - {w}) * p.{n})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            visual.Shapes()?.Append(&s)?;
            shapes.push(s);
        }
        let w = Wave { visual, props, shapes };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        self.shapes.iter().try_for_each(|s| s.SetFillBrush(&b))
    }
    /// Loudness of each bar, 0–1; it is reached in `time`.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        for (n, v) in BAR.iter().zip(levels) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

/// A line of text too long for its place, passing by with soft edges.
pub struct Marquee {
    pub visual: SpriteVisual,
    text: Layer,
    _mask: Layer,
}
impl Marquee {
    /// Stay where it has got to.
    pub fn stop(&self) -> Result<()> {
        self.text.brush().StopAnimation(h!("Offset.X"))
    }
    /// `rtl`: the text is read from right to left, so it begins there and passes the other way.
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle, rtl: bool) -> Result<Marquee> {
        let c = &gfx.compositor;
        // The edge where it begins lies before the text, so its first letter is whole at rest.
        const SOFT: f32 = 8.0;
        let r = rect(if rtl { r.x } else { r.x - SOFT * scale }, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.mirror(rtl);
            p.text(text, rect(SOFT, 0.0, one, h), style);
            p.text(text, rect(SOFT + one, 0.0, one, h), style);
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.mirror(rtl);
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        // Rest, pass by, rest again.
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go) = (3.0, one / 32.0);
        let away = -(one * scale).round();
        let (from, to) = if rtl { (away, 0.0) } else { (0.0, away) };
        a.InsertKeyFrame(0.0, from)?;
        a.InsertKeyFrame(rest / (rest + go), from)?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, text: line, _mask: mask })
    }
}

/// One line of text that gives way to the next: the old one rises and fades while the new one comes up into its place.
pub struct Verse {
    pub visual: ContainerVisual,
    line: Option<Layer>,
    /// The one on its way out, kept until the next takes its turn.
    gone: Option<Layer>,
}
impl Verse {
    pub fn new(gfx: &Gfx, r: Rect) -> Result<Verse> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetClip(&c.CreateInsetClip()?)?;
        Ok(Verse { visual, line: None, gone: None })
    }
    /// `on` and `time` are the way it moves and fades; without a spring the text is simply replaced. `rtl`: as `Painter::mirror`.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, gfx: &Rc<Gfx>, scale: f32, text: &str, style: TextStyle, rtl: bool, on: Option<Spring>, time: Duration) -> Result<()> {
        let size = self.visual.Size()?;
        let kids = self.visual.Children()?;
        let new = gfx.layer()?;
        new.paint(size.X / scale, size.Y / scale, scale, |p| {
            p.mirror(rtl);
            p.text(text, p.area(), style)
        })?;
        if let Some(old) = self.gone.take() {
            kids.Remove(&old.visual)?;
        }
        let far = (size.Y * 0.7).round();
        let moves = on.filter(|_| self.line.is_some());
        if let Some(old) = self.line.take() {
            if moves.is_some() {
                go(&old.visual, h!("Offset.Y"), None, -far, moves, Duration::ZERO)?;
                fade(&old.visual, None, 0.0, time, Duration::ZERO)?;
                self.gone = Some(old);
            } else {
                kids.Remove(&old.visual)?;
            }
        }
        kids.InsertAtTop(&new.visual)?;
        if moves.is_some() {
            go(&new.visual, h!("Offset.Y"), Some(far), 0.0, moves, Duration::ZERO)?;
            fade(&new.visual, Some(0.0), 1.0, time, Duration::ZERO)?;
        }
        self.line = Some(new);
        Ok(())
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips, `y` is the strip's place on it, `view` and `total` are heights.
pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, y: f32, view: f32, total: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr(format!("Vector2(0, -s.Offset.Y - {y})"))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(strip.brush())?;
    b.SetMask(&g)?;
    strip.visual.SetBrush(&b)
}

/// The blinking line in a text field.
pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    /// Every move starts the blink over, so it is always visible while typing.
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

/// What a lens does to things. Sizes are physical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Growth {
    /// So much of their size is added to all of them,
    pub all: f32,
    /// and so much to the one right under the pointer.
    pub more: f32,
    /// How far from the pointer that begins.
    pub reach: f32,
    /// How far they go meanwhile, across and down.
    pub shift: (f32, f32),
}
/// Growth falls off from a round top, so that nothing jerks when the pointer passes a middle, and fades out
/// slowly. This part of the reach is round.
const SOFT: f32 = 1.0 / 16.0;
impl Growth {
    /// The same as the formula, for something `far` from the pointer.
    pub fn of(&self, far: f32) -> f32 {
        let soft = self.reach * SOFT;
        let near = (1.0 - (far.hypot(soft) - soft) / self.reach).max(0.0);
        self.all + self.more * near * near
    }
    /// What is added to something with its middle at `x`, as a formula in which `l` is the lens.
    fn at(&self, x: &str) -> String {
        let Growth { all, more, reach, .. } = self;
        let soft = reach * SOFT;
        format!("(l.k * ({all} + {more} * Square(Max(0, 1 - (Sqrt(Square({x} - l.x) + {soft} * {soft}) - {soft}) / {reach}))))")
    }
}

/// While the pointer is over a bar its icons grow, and those near it a little more. One per bar.
pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    /// Let a visual grow around its centre point. Where it is counts in the coordinates of the lens.
    /// `upright`: the bar runs down.
    pub fn attach(&self, v: &Visual, by: Growth, upright: bool) -> Result<()> {
        let more = by.at(if upright { "(this.Target.Offset.Y + this.Target.Size.Y / 2)" } else { "(this.Target.Offset.X + this.Target.Size.X / 2)" });
        let e = v.Compositor()?.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + {more}, 1 + {more}, 1)")))?;
        self.bind(&e)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    /// Let a visual go that far while the lens is at work.
    pub fn shift(&self, v: &Visual, (x, y): (f32, f32)) -> Result<()> {
        let e = v.Compositor()?.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(l.k * {x}, l.k * {y}, 0)")))?;
        self.bind(&e)?;
        v.StartAnimation(h!("Offset"), &e)
    }
    /// Let `l` in a formula be this lens.
    pub(crate) fn bind(&self, e: &ExpressionAnimation) -> Result<()> {
        e.SetReferenceParameter(h!("l"), &self.props)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    /// 1 while the pointer is over the bar, 0 otherwise.
    pub fn strength(&self, k: f32, on: Option<Spring>) -> Result<()> {
        go(&self.props, h!("k"), None, k, on, Duration::ZERO)
    }
}

/// A glowing circular countdown ring driven entirely by the compositor.
pub struct CountdownRing {
    pub visual: ShapeVisual,
    geos: [CompositionEllipseGeometry; 3],
    shapes: [CompositionSpriteShape; 4],
}

impl CountdownRing {
    /// Centred at `(cx, cy)` with radius `r` and core stroke width `stroke`, in physical pixels.
    pub fn new(gfx: &Gfx, cx: f32, cy: f32, r: f32, stroke: f32, col: Color) -> Result<CountdownRing> {
        let c = &gfx.compositor;
        let pad = (stroke * 3.5).ceil();
        let side = (r + pad) * 2.0;
        let half = side / 2.0;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(side, side))?;
        visual.SetOffset(v3((cx - half).round(), (cy - half).round()))?;
        visual.SetCenterPoint(v3(half, half))?;
        visual.SetRotationAngleInDegrees(-90.0)?;
        visual.SetOpacity(0.0)?;

        let make_geo = || -> Result<CompositionEllipseGeometry> {
            let g = c.CreateEllipseGeometry()?;
            g.SetCenter(v2(half, half))?;
            g.SetRadius(v2(r, r))?;
            Ok(g)
        };
        let make_shape = |g: &CompositionEllipseGeometry, width: f32, round: bool| -> Result<CompositionSpriteShape> {
            let s = c.CreateSpriteShapeWithGeometry(g)?;
            s.SetStrokeThickness(width)?;
            if round {
                s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
                s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
            }
            visual.Shapes()?.Append(&s)?;
            Ok(s)
        };

        let track_geo = make_geo()?;
        let track = make_shape(&track_geo, stroke, false)?;
        let g_outer = make_geo()?;
        let outer = make_shape(&g_outer, stroke * 3.2, true)?;
        let g_mid = make_geo()?;
        let mid = make_shape(&g_mid, stroke * 2.0, true)?;
        let g_core = make_geo()?;
        let core = make_shape(&g_core, stroke, true)?;

        let ring = CountdownRing { visual, geos: [g_outer, g_mid, g_core], shapes: [track, outer, mid, core] };
        ring.color(gfx, col)?;
        Ok(ring)
    }

    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let c = &gfx.compositor;
        let alphas = [0.14, 0.14, 0.30, 1.0];
        for (shape, a) in self.shapes.iter().zip(alphas) {
            let b = c.CreateColorBrushWithColor(ui_color(col.alpha(a)))?;
            shape.SetStrokeBrush(&b)?;
        }
        Ok(())
    }

    /// Draw the glowing ring 360° around the icon with a soft bloom, then drain smoothly to empty.
    pub fn start(&self, duration: Duration, fade_in: Duration, delay: Duration) -> Result<()> {
        let c = self.visual.Compositor()?;
        let total = duration.max(Duration::from_millis(200));
        let draw_in = Duration::from_millis(650).min(total / 3);
        let draw_frac = (draw_in.as_secs_f32() / total.as_secs_f32()).clamp(0.02, 0.5);
        let linear = c.CreateLinearEasingFunction()?;
        // Gentle ease-in-out so the arc visibly starts from 0° and wraps smoothly to 360°.
        let draw_ease = c.CreateCubicBezierEasingFunction(v2(0.42, 0.0), v2(0.2, 1.0))?;
        for g in &self.geos {
            g.SetTrimEnd(0.0)?;
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(0.0, 0.0)?;
            a.InsertKeyFrameWithEasingFunction(draw_frac, 1.0, &draw_ease)?;
            a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &linear)?;
            a.SetDuration(span(total))?;
            if !delay.is_zero() {
                a.SetDelayTime(span(delay))?;
                a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
            }
            g.StartAnimation(h!("TrimEnd"), &a)?;
        }
        // Quick fade-in so the ring is fully visible from the very beginning of the 0° -> 360° stroke.
        fade(&self.visual, Some(0.0), 1.0, fade_in.min(Duration::from_millis(90)), delay)
    }

    pub fn hide(&self, time: Duration) -> Result<()> {
        fade(&self.visual, None, 0.0, time, Duration::ZERO)
    }
}

/// An arc that goes round while something is being done.
pub struct Spinner {
    pub visual: ShapeVisual,
}
impl Spinner {
    /// In the middle of `r`. Without `turns` it stands still, for those who want no movement.
    pub fn new(gfx: &Gfx, r: Rect, radius: f32, stroke: f32, col: Color, turns: bool) -> Result<Spinner> {
        const ROUND: Duration = Duration::from_millis(900);
        let c = &gfx.compositor;
        let half = (radius + stroke).ceil();
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(half * 2.0, half * 2.0))?;
        visual.SetOffset(v3(r.cx() - half, r.cy() - half))?;
        visual.SetCenterPoint(v3(half, half))?;
        let g = c.CreateEllipseGeometry()?;
        g.SetCenter(v2(half, half))?;
        g.SetRadius(v2(radius, radius))?;
        g.SetTrimEnd(0.3)?;
        let s = c.CreateSpriteShapeWithGeometry(&g)?;
        s.SetStrokeThickness(stroke)?;
        s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
        s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
        s.SetStrokeBrush(&c.CreateColorBrushWithColor(ui_color(col))?)?;
        visual.Shapes()?.Append(&s)?;
        if turns {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(0.0, 0.0)?;
            a.InsertKeyFrameWithEasingFunction(1.0, 360.0, &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(ROUND))?;
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            visual.StartAnimation(h!("RotationAngleInDegrees"), &a)?;
        }
        Ok(Spinner { visual })
    }
}
