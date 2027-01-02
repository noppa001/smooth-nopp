//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface, Turn};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::glass::{fade, water_drop};
use smooth_compose::painter::Shared;
use smooth_compose::parts::{CountdownRing, Frame, Lens};
use smooth_compose::play::{Carrier, Held, Touch, SHADOW};
use smooth_compose::{Backdrop, Bitmap, Gfx, Glass, GlassOptions, GlassStyle, Layer, Liquid, Shape, Thumbs};
use smooth_core::color::Color;
use smooth_core::config::{Backing, Corner, Edge, Island, StartAt, SwitcherAt, TrayDrop};
use smooth_core::layout::Seat;
use smooth_core::live::{self, Area};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Pair, Spring, AWAY};
use smooth_platform::taskbar::{strip_rect, Strip};
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The three buttons of a window together, in pixels at 100 % scaling.
const BUTTONS: f32 = 138.0;
/// How high they are at most.
const BUTTONS_HIGH: f32 = 48.0;

/// Pixels of an edge those buttons take on a screen. They follow its scaling, not the size chosen for the bar.
fn buttons(edge: Edge, scale: f32, whole: i32) -> i32 {
    ((if edge.upright() { BUTTONS_HIGH } else { BUTTONS } * scale).round() as i32).min(whole)
}

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
    /// The island it was opened in, if that is not the usual one.
    pub at: Option<Island>,
}
impl Panel {
    /// The island that expands for it, even when the panels are set to float.
    pub fn owner(&self) -> Option<Island> {
        self.at.or_else(|| panel_owner(&self.what))
    }
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Whether a panel opens beside the bar, though it belongs to an island. Start may be the only one: above its button,
/// so that what plays stays in the pill.
pub fn floats(st: &State, w: &What) -> bool {
    (st.cfg.bar.floats() || *w == What::Start && st.cfg.search.start_at != StartAt::Pill) && panel_owner(w).is_some()
}
/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, p: &Panel) -> Option<Island> {
    if floats(st, &p.what) {
        None
    } else {
        p.owner().map(|i| st.host(i, p.monitor))
    }
}

/// Where the panels of the time island lie: in the order of its buttons, and the pages of the switches right of them.
fn lies(w: &What) -> i32 {
    match w {
        What::Weather => 0,
        What::Quick(Quick::Main) => 1,
        What::Quick(Quick::Sound) => 3,
        What::Quick(Quick::Power) => 4,
        What::Quick(_) => 2,
        _ => 5,
    }
}

/// The side a panel comes from when it takes the place of another one in the same island: 1 is right.
/// The start menu belongs to the apps, wherever they are. A page of the switches lies right of them.
/// `stats`: the buttons of the island that measures the computer.
fn comes_from(old: &What, new: &What, owner: Island, stats: &[Island], places: &[(Island, Rect)]) -> f32 {
    let x = |i: Island| places.iter().find(|p| p.0 == i).map(|p| p.1.cx());
    let start = match (x(Island::Pill), x(Island::Apps)) {
        (Some(pill), Some(apps)) if apps < pill => -1.0,
        _ => 1.0,
    };
    match (old, new) {
        _ if owner == Island::Status => {
            if lies(new) < lies(old) {
                -1.0
            } else {
                1.0
            }
        }
        (What::Widget(a), What::Widget(b)) if stats.contains(a) => {
            let at = |i: &Island| stats.iter().position(|s| s == i);
            if at(b) < at(a) {
                -1.0
            } else {
                1.0
            }
        }
        (_, What::Start) => start,
        (What::Start, _) => -start,
        (_, What::Home) => -1.0,
        _ => 1.0,
    }
}

/// The same for one that floats, which comes from the side its button is on: 1 is further along the bar, and 0 the same place.
/// `was` and `now`: where the two buttons are. The time island knows the order of its own, wherever a panel was opened from.
fn beside(old: &What, new: &What, was: f32, now: f32) -> f32 {
    let status = |w: &What| panel_owner(w) == Some(Island::Status);
    let order = if status(old) && status(new) { lies(new) - lies(old) } else { 0 };
    match order {
        0 if (now - was).abs() <= 1.0 => 0.0,
        0 => (now - was).signum(),
        n => n.signum() as f32,
    }
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Player | What::Start | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(_) | What::Calendar => Some(Island::Status),
        _ => layout::widget_owner(w),
    }
}
/// The island a panel beside an upright bar comes out of and goes back into: the one its button is on, or if it was opened
/// with a key, the one it belongs to. `along`: where the button is.
fn comes_out_of(st: &State, monitor: isize, w: &What, along: f32, places: &[(Island, Rect)]) -> Option<Island> {
    let own = match w {
        What::Start if centred(st, w) => return None,
        What::Start | What::Widget(Island::Apps) => Island::Apps,
        // Several that measure share one island.
        _ => st.host(panel_owner(w)?, monitor),
    };
    let there = |i: Island| places.iter().any(|p| p.0 == i);
    let on = places.iter().find(|(_, r)| {
        let s = st.cfg.bar.edge.turn((r.x, r.y)).0;
        along > s && along < s + st.cfg.bar.edge.turn((r.w, r.h)).0
    });
    on.map(|p| p.0).or(Some(own).filter(|i| there(*i)))
}
/// Where a panel `r` beside an upright bar begins to grow, and ends up again: as large as its island and next to it, but
/// already clear of the bar, or it would cover the islands above and below that one.
fn next_to(edge: Edge, island: Rect, r: Rect) -> Rect {
    let w = island.w.min(r.w);
    rect(if edge == Edge::Right { r.right() - w } else { r.x }, island.y, w, island.h)
}
/// The places of the islands while that is open. The pill of an upright bar says less where it would lie down on it.
pub fn arrange(st: &State, sh: &Shared, ctx: &mut Ctx, open: Option<&Panel>, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    if st.no_place.get() == Some(ctx.monitor) {
        st.no_place.set(None);
    }
    let places = layout::islands(st, sh, ctx, grown);
    let pill = places.iter().find(|p| p.0 == Island::Pill && st.pill_lies(ctx.monitor)).map(|p| p.1);
    let Some((p, b)) = open.zip(pill) else { return places };
    let a = place_of(st, sh, *ctx, &Panel { from: layout::anchored(&p.what, p.from, &places), ..p.clone() }, None);
    if a.x >= b.right() || b.x >= a.right() || a.y >= b.bottom() || b.y >= a.bottom() {
        return places;
    }
    st.no_place.set(Some(ctx.monitor));
    layout::islands(st, sh, ctx, grown)
}

/// Where something goes that is open. `apps`: their island, if its icons get larger under the pointer.
pub fn place_of(st: &State, sh: &Shared, ctx: Ctx, p: &Panel, apps: Option<Rect>) -> Rect {
    let s = views::size(st, sh, ctx, &p.what);
    // Magnified apps reach above the bar, and their island may go with them.
    let over = |gap: f32, bare: f32| match views::bar::swell(st) {
        _ if apps.is_none_or(|a| !a.contains(p.from.cx(), p.from.cy())) => gap,
        Some(up) => gap + up,
        None => bare,
    };
    match &p.what {
        What::Settings(_) => layout::aside(ctx, s, st.settings_at).0,
        What::Switcher if st.cfg.switcher.place == SwitcherAt::Bar => {
            let (edge, screen) = (st.cfg.bar.edge, (ctx.w, ctx.h));
            let middle = Seat { at: edge.turn(screen).0 / 2.0, ..Default::default() };
            layout::above(st, ctx, edge.place(screen, middle), s, 10.0)
        }
        w if in_the_middle(w) => layout::middle(ctx, s),
        w if centred(st, w) => views::start::middle(st, ctx, s),
        What::StartFolder(_) => p.from.center(s.0, s.1),
        What::Note => p.from,
        What::Menu(_) => layout::at(st, ctx, p.from.x, p.from.y, s),
        What::Tip(_) => layout::above(st, ctx, p.from, s, over(9.0, 19.0)),
        What::Home if p.at.is_none() && st.cfg.bar.floating_panels && !st.cfg.bar.edge.upright() => layout::popover_middle(st, ctx, s),
        w if floats(st, w) => layout::popover(st, ctx, p.from, s),
        _ => layout::above(st, ctx, p.from, s, over(10.0, 10.0)),
    }
}

/// Start can open in the middle of the screen too.
fn centred(st: &State, w: &What) -> bool {
    *w == What::Start && st.cfg.search.start_at == StartAt::Middle
}
/// A centred Start keeps its top edge fixed while its height changes.
fn popover_anchor(st: &State, w: &What, grow: (f32, f32)) -> (f32, f32) {
    if centred(st, w) {
        (0.5, 0.0)
    } else {
        grow
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// Room around the bar for its shadow, for magnified apps and for the light where the pointer calls it.
const REACH: f32 = 40.0;

/// Tie what is drawn to the edge of the window that stays where it is when the window gets larger or smaller.
fn pin(desk: &ContainerVisual, edge: Edge, m: &Monitor) -> Result<()> {
    let (x, y) = match edge {
        Edge::Bottom => (0.0, 1.0),
        Edge::Right => (1.0, 0.0),
        Edge::Top | Edge::Left => (0.0, 0.0),
    };
    desk.SetRelativeOffsetAdjustment(Vector3 { X: x, Y: y, Z: 0.0 })?;
    desk.SetOffset(Vector3 { X: -x * m.w as f32, Y: -y * m.h as f32, Z: 0.0 })
}

/// Bring the settings behind the bar and its panels, or back in front of them.
fn sink(sheet: &Option<Surface>, (front, behind): (&ContainerVisual, &ContainerVisual), sunk: &mut bool, sinks: bool) -> Result<()> {
    let Some(s) = sheet else {
        *sunk = false;
        return Ok(());
    };
    if *sunk != sinks {
        let (from, to) = if sinks { (front, behind) } else { (behind, front) };
        from.Children()?.Remove(&s.glass.root)?;
        to.Children()?.InsertAtTop(&s.glass.root)?;
        *sunk = sinks;
    }
    Ok(())
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    /// The settings, while another panel is open in front of them.
    pub under: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island that is being dragged: on which screen, and where its middle is. On the others it only changes places.
    pub held: Option<(isize, Island, f32)>,
    pub cargo: Option<Cargo>,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Note,
    Sheet,
    Pop,
    Island(usize),
    Bar(Island),
}

struct IslandEntry {
    seq: u64,
    surface: Surface,
    ring: Option<CountdownRing>,
    phase: smooth_core::island::Phase,
    slot: usize,
}

/// How often to ask again for the same strip. Explorer may have its reasons, and asking moves maximised windows.
const STRIP_TRIES: u8 = 5;

/// Whether to ask Explorer for the strip once more. It gets a few tries, and all of them again once the strip has held.
fn ask_again(tries: &mut u8, lost: bool) -> bool {
    *tries = if lost { tries.saturating_add(1) } else { 0 };
    lost && *tries <= STRIP_TRIES
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    /// How much of the screen `show` covers, from the edge of the bar.
    reach: i32,
    pub edge: Edge,
    /// How far the bar reaches from the edge, in units of the interface.
    depth: f32,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// A point of glass above the bar, see `feel`.
    feeler: SpriteVisual,
    /// One piece of glass from side to side, under the islands.
    band: Option<Glass>,
    /// A window fills this screen, up to the bar.
    pub filled: bool,
    /// The thin line where a hidden bar is, and its colour.
    line: Option<(Frame, Color)>,
    /// The islands, and what opens above them.
    shade: SpriteVisual,
    shade_opacity: f32,
    bars: ContainerVisual,
    panels: ContainerVisual,
    /// Below the bar, for the settings while another panel is open.
    behind: ContainerVisual,
    sunk: bool,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    /// The pointer is over the apps, and their island is higher.
    swollen: bool,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    thumbs_for: Vec<(isize, Rect)>,
    /// Smooth fade-in `(start, delay, duration)` when switching between app previews.
    thumbs_fade: Option<(Instant, Duration, Duration)>,
    strip: Option<Strip>,
    strip_tries: u8,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    note: Option<Surface>,
    tip: Option<Surface>,
    notif_islands: Vec<IslandEntry>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    /// Every click on this screen ends up with us.
    covers: bool,
    /// Pixels at the end of that edge which are left to the buttons of a window.
    spared: i32,
    /// What a tray icon has opened, while this is to stay below it.
    guest: isize,
    /// The picture of a screenshot tool, which this stays below for as long as it is there.
    capture: isize,
    hide_at: Option<Instant>,
    /// Since when the bar waits for a picture of what is behind it, to come back with, and whether it is there.
    pub awaited: Option<(Instant, bool)>,
    /// The showing window is gone from the screen.
    out: bool,
}

impl Overlay {
    /// `covered`: something is full screen there, so it starts out of sight. `game`: as after `vanish`.
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor, covered: bool, game: bool) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input, covered, game).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize, covered: bool, game: bool) -> Result<Overlay> {
        let (scale, edge) = (Self::scale_on(st, m), st.cfg.bar.edge);
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;
        // Holds everything at its place on the screen, whatever the size of `show`.
        let desk = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&desk)?;
        pin(&desk, edge, m)?;
        let (bars, panels, behind) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let shade = c.CreateSpriteVisual()?;
        let strip = Self::shade_place(edge, m, (layout::strip(st) * scale).round());
        shade.SetSize(Vector2 { X: strip.w, Y: strip.h })?;
        shade.SetOffset(Vector3 { X: strip.x, Y: strip.y, Z: 0.0 })?;
        shade.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 255, R: 0, G: 0, B: 0 })?)?;
        shade.SetOpacity(0.0)?;
        shade.SetIsVisible(false)?;
        let touch = Touch::new(gfx, edge.turn(Self::touch_size(scale)), Self::glow(st))?;
        desk.Children()?.InsertAtTop(&shade)?;
        let feeler = c.CreateSpriteVisual()?;
        feeler.SetSize(Vector2 { X: 1.0, Y: 1.0 })?;
        // It counts for the blur all the same, but would be a bright dot over a dark window.
        feeler.SetOpacity(0.004)?;
        desk.Children()?.InsertAtTop(&feeler)?;
        desk.Children()?.InsertAtTop(&touch.visual)?;
        desk.Children()?.InsertAtTop(&behind)?;
        desk.Children()?.InsertAtTop(&bars)?;
        desk.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            reach: if edge.upright() { m.w } else { m.h },
            edge,
            depth: layout::strip(st),
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            shade,
            shade_opacity: 0.0,
            feeler,
            band: None,
            line: None,
            filled: false,
            bars,
            panels,
            behind,
            sunk: false,
            touch,
            style: GlassStyle::new(
                gfx,
                GlassOptions {
                    backdrop: Backdrop::Solid,
                    scale,
                    shadow_strength: Self::shadow(st).0,
                    shadow_radius: Self::shadow(st).1,
                    round: Self::shadow(st).2,
                    blur: Self::frost_blur(st),
                    liquid: Self::liquid(st),
                    raw_wall: None,
                    dark: st.pal.dark,
                    way: edge.inward(-1.0),
                },
            )?,
            wall: None,
            lens: Lens::new(gfx)?,
            swollen: false,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            thumbs_for: vec![],
            thumbs_fade: None,
            strip: None,
            strip_tries: 0,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            note: None,
            tip: None,
            notif_islands: vec![],
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: if covered { Side::Gone } else { Side::Here },
            alone: false,
            unseen: false,
            kept_off: covered,
            covers: false,
            spared: 0,
            guest: 0,
            capture: 0,
            hide_at: None,
            awaited: None,
            out: false,
        };
        if !covered {
            win::visible(show, true);
        }
        if !game {
            win::visible(input, true);
        }
        Ok(o)
    }
    /// Where the icon of an app rests, in pixels of the desktop.
    pub fn icon(&self, id: &str) -> Option<[i16; 4]> {
        let bar = self.surface(Slot::Bar(Island::Apps)).filter(|_| self.side.shows(Island::Apps))?;
        let r = bar.page.out.sprites.iter().find(|s| s.key == id)?.r.offset(bar.rect.x, bar.rect.y);
        pixels(r, self.scale, (self.m.x, self.m.y))
    }
    fn scale_on(st: &State, m: &Monitor) -> f32 {
        m.scale * st.cfg.general.size / 100.0
    }
    /// The strip of the edge that gets dark behind the islands, `deep` pixels of it.
    fn shade_place(edge: Edge, m: &Monitor, deep: f32) -> Rect {
        let screen = (m.w as f32, m.h as f32);
        edge.place(screen, Seat { at: 0.0, len: edge.turn(screen).0, off: 0.0, deep })
    }
    fn touch_size(scale: f32) -> (f32, f32) {
        (620.0 * scale, 150.0 * scale)
    }
    /// Take on the size of the settings, with everything that is open. `restyle` and `refresh` do the rest.
    pub fn rescale(&mut self, st: &State) -> Result<()> {
        let scale = Self::scale_on(st, &self.m);
        self.scale = scale;
        self.ctx = Ctx { w: self.m.w as f32 / scale, h: self.m.h as f32 / scale, ..self.ctx };
        // Larger islands need more room than the window may have now.
        self.span(self.m.h);
        let strip = Self::shade_place(self.edge, &self.m, (layout::strip(st) * scale).round());
        self.shade.SetSize(Vector2 { X: strip.w, Y: strip.h })?;
        self.shade.SetOffset(Vector3 { X: strip.x, Y: strip.y, Z: 0.0 })?;
        self.touch.resize(self.edge.turn(Self::touch_size(scale)))?;
        for e in &mut self.notif_islands {
            if let Some(r) = e.ring.take() {
                e.surface.glass.content.Children()?.Remove(&r.visual)?;
            }
        }
        // What is out of sight went as far as the old size needed.
        for (_, c) in self.carriers.iter().filter(|c| !self.side.shows(c.0)) {
            c.stow()?;
        }
        Ok(())
    }
    /// Where the slider for the size is, if it is on show.
    pub fn size_slider(&self) -> Option<Rect> {
        let f = self.sheet.as_ref()?;
        let p = f.page.order().into_iter().find(|p| f.page.spot(*p).is_some_and(|s| matches!(s.act, Act::Slide(Slide::Size))))?;
        Some(f.page.place(p)?.offset(f.rect.x, f.rect.y))
    }
    /// How strong the shadows are, how far they reach, and how round they are.
    fn shadow(st: &State) -> (f32, f32, f32) {
        let l = &st.cfg.look;
        let strength = if st.pal.edge.is_some() { 0.0 } else { l.shadows / 100.0 } * if st.pal.dark { 1.0 } else { 0.55 };
        (strength, l.shadow_radius, l.corners / 100.0)
    }
    fn frost_blur(st: &State) -> f32 {
        (st.cfg.look.blur as f32 / 9.0) * 20.4
    }
    fn liquid(st: &State) -> Option<Liquid> {
        let l = &st.cfg.look;
        (!st.force_blur && l.material == smooth_core::config::Material::Glass).then_some(Liquid {
            refraction: l.glass_refraction,
            depth: l.glass_depth,
            dispersion: l.glass_dispersion,
            frost: l.glass_frost,
            light_angle: l.glass_light_angle,
            light_intensity: l.glass_light_intensity,
            splay: l.glass_splay,
            border: l.glass_border,
        })
    }
    fn glow(st: &State) -> Color {
        st.pal.accent.alpha(0.55)
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// The keyboard on the screen covers this part of the desktop: everything moves above it.
    pub fn make_room(&mut self, keyboard: Option<(i32, i32, i32, i32)>) {
        let m = &self.m;
        let free = keyboard.map_or(m.h, |r| smooth_core::layout::above_keyboard((m.x, m.y, m.x + m.w, m.y + m.h), r));
        self.ctx.h = free as f32 / self.scale;
    }
    fn whole_screen(&self) -> (f32, f32) {
        (self.m.w as f32, self.m.h as f32)
    }
    /// A place on this screen as the bar sees it, in units of the interface.
    pub fn seat(&self, r: Rect) -> Seat {
        self.edge.seat((self.ctx.w, self.ctx.h), r)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }
    /// Where along the bar a place on the desktop is.
    pub fn along(&self, (sx, sy): (i32, i32)) -> f32 {
        self.edge.turn(self.desktop_point(sx, sy)).0
    }
    /// How many pixels a place on the desktop is away from the edge of the bar.
    pub fn off_edge(&self, (sx, sy): (i32, i32)) -> i32 {
        self.edge.seat(self.whole_screen(), rect((sx - self.m.x) as f32, (sy - self.m.y) as f32, 0.0, 0.0)).off as i32
    }
    /// The other way round: a point, and the rectangle it is in.
    pub fn on_desktop(&self, at: (f32, f32), r: Rect) -> (i32, i32, RECT) {
        let point = |x: f32, y: f32| (self.m.x + (x * self.scale).round() as i32, self.m.y + (y * self.scale).round() as i32);
        let ((x, y), (left, top), (right, bottom)) = (point(at.0, at.1), point(r.x, r.y), point(r.right(), r.bottom()));
        (x, y, RECT { left, top, right, bottom })
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>, raw_wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        let (strength, radius, round) = Self::shadow(st);
        let liquid = Self::liquid(st);
        let raw = liquid.and_then(|_| raw_wall.cloned().or_else(|| st.desktops.get(&self.m.id).cloned()));
        self.style = GlassStyle::new(
            &self.gfx,
            GlassOptions {
                backdrop,
                scale: self.scale,
                shadow_strength: strength,
                shadow_radius: radius,
                round,
                blur: Self::frost_blur(st),
                liquid,
                raw_wall: raw,
                dark: st.pal.dark,
                way: self.edge.inward(-1.0),
            },
        )?;
        self.feel(st)?;
        let mut done = Ok(());
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        for s in self
            .bar
            .iter_mut()
            .map(|b| &mut b.1)
            .chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.note, &mut self.tip, &mut self.cargo].into_iter().flatten())
            .chain(self.notif_islands.iter_mut().map(|e| &mut e.surface))
        {
            // As in `refresh`, one that fails does not keep the others from it.
            done = done.and(s.redo(&cx, &self.style));
        }
        if let Some(b) = &self.band {
            b.style(&self.style, &st.pal)?;
        }
        self.target = None;
        if let Some((l, _)) = self.line.take() {
            self.bars.Children()?.Remove(&l.visual)?;
        }
        done.and(self.touch.tint(Self::glow(st)))
    }

    /// How far beyond its edge glass shows something. It bends what is inside, only frost reaches out.
    fn glass_room(&self) -> f32 {
        3.0 + self.style.liquid.map_or(0.0, |l| l.frost * self.scale)
    }
    /// The parts of this screen that are behind glass: the bar's, and that of what is open. Glass on the move
    /// counts where it is and where it is going.
    pub fn glass_areas(&self, st: &State, now: Instant) -> [Option<Area>; 3] {
        if self.style.liquid.is_none() || self.side == Side::Gone && self.awaited.is_none() && st.notif_waiting.is_empty() {
            return [None; 3];
        }
        let screen = (self.m.w, self.m.h);
        let both = |s: &Surface| [s.glass.seen(now).rect, s.glass.seen_target().rect];
        // A panel that grows out of the bar is looked at like all others. The bar has three magnifiers for what moves
        // fast behind it, and that many of such a size take hundreds of megabytes.
        let tall = |s: &Surface| both(s).iter().any(|r| r.h > layout::strip(st) * self.scale * 1.2);
        let here = |i: &Island, s: &Surface| self.side.shows(*i) && s.glass.visible();
        let bar = self.bar.iter().filter(|(i, s)| here(i, s) && !tall(s)).flat_map(|(_, s)| both(s));
        let back = self.bar.iter().filter(|(_, s)| self.awaited.is_some() && !tall(s)).map(|(_, s)| px(s.rect, self.scale));
        let grown = self.bar.iter().filter(|(i, s)| here(i, s) && tall(s)).flat_map(|(_, s)| both(s));
        let as_rect = |a: Area| rect(a.0 as f32, a.1 as f32, a.2 as f32, a.3 as f32);
        let roams = |s: &Surface| matches!(&s.what, What::Carried(_)) || matches!(&s.what, What::Tip(t) if views::swatch(t).is_some());
        let open = [&self.pop, &self.sheet, &self.menu, &self.tip, &self.cargo].into_iter().flatten().filter(|s| s.glass.visible()).flat_map(|s| {
            if roams(s) {
                [as_rect(live::roaming(s.glass.target().rect, screen)); 2]
            } else {
                both(s)
            }
        });
        // One that roams has its room already. The others may go a little past their place, and a magnifier that has
        // to change its size for that shows nothing for a moment.
        let room = if [&self.tip, &self.cargo].into_iter().flatten().any(roams) { 0.0 } else { self.glass_room() + 12.0 * self.scale };
        // Notifications drop in and stretch, and a picture of another size takes a moment. So theirs has the room for all of that.
        let top = (!self.notif_islands.is_empty() || !st.notif_waiting.is_empty()).then(|| {
            let m = views::island::metrics(st, st.cfg.bar.edge == Edge::Top && self.side == Side::Here);
            let (w, h) = (m.pill_max_w.min(self.ctx.w), m.top_margin + smooth_core::island::MAX_STACK as f32 * (m.pill_h + m.stack_gap));
            px(rect((self.ctx.w - w) / 2.0, 0.0, w, h), self.scale)
        });
        [live::around(bar.chain(back), self.glass_room(), screen), live::around(open.chain(grown), room, screen), live::around(top, self.glass_room(), screen)]
    }
    /// Updates only the live Liquid Glass lens texture without repainting UI content or scroll state.
    /// With `at` only what is near that part of the screen, the rest looks the same as before.
    pub fn update_glass(&mut self, raw: &Rc<Bitmap>, at: Option<Area>) {
        if self.style.liquid.is_none() {
            return;
        }
        // Glass that is made later starts with the same picture.
        self.style.raw_wall = Some(raw.clone());
        if self.side == Side::Gone {
            return;
        }
        let now = Instant::now();
        let (room, screen) = (self.glass_room(), (self.m.w, self.m.h));
        let near = |s: &Surface| at.is_none_or(|a| live::around([s.glass.seen(now).rect, s.glass.seen_target().rect], room, screen).is_some_and(|g| live::touch(a, g)));
        // Hidden glass draws nothing now, but it must not hold on to the whole picture from before.
        for (i, s) in &self.bar {
            if at.is_none() || self.side.shows(*i) && s.glass.visible() && near(s) {
                let _ = s.glass.update_raw_wall(raw.clone());
            }
        }
        for s in [&self.pop, &self.sheet, &self.menu, &self.tip, &self.cargo].into_iter().flatten().chain(self.notif_islands.iter().map(|e| &e.surface)) {
            if at.is_none() || s.glass.visible() && near(s) {
                let _ = s.glass.update_raw_wall(raw.clone());
            }
        }
    }

    /// Updates only Liquid Glass tuning sliders without rebuilding brushes or repainting UI content.
    pub fn update_liquid(&mut self, liq: Liquid) {
        if self.style.liquid.is_none() {
            return;
        }
        self.style.liquid = Some(liq);
        if self.side == Side::Gone {
            return;
        }
        for (i, s) in &self.bar {
            if self.side.shows(*i) && s.glass.visible() {
                let _ = s.glass.update_liquid(liq);
            }
        }
        for s in [&self.pop, &self.sheet, &self.menu, &self.tip].into_iter().flatten().chain(self.notif_islands.iter().map(|e| &e.surface)) {
            if s.glass.visible() {
                let _ = s.glass.update_liquid(liq);
            }
        }
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.forget_strip();
            return;
        }
        let deep = (layout::strip(st) * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, self.edge, deep);
    }
    /// Reserve the strip again if Explorer dropped it from this screen's work area. As a new one, since the old one may still
    /// be on Explorer's list without counting.
    pub fn check_strip(&mut self, st: &State) {
        // With several screens Explorer takes seconds for all of them. A strip it has not come to yet is not lost.
        if self.strip.is_none() || !smooth_platform::taskbar::calm(Duration::from_secs(1)) {
            return;
        }
        let deep = (layout::strip(st) * self.scale).round() as i32;
        let Some(work) = smooth_platform::taskbar::work_area(self.m.id) else { return };
        if ask_again(&mut self.strip_tries, smooth_platform::taskbar::strip_uncovered(work, &self.m, self.edge, deep)) {
            self.strip = None;
            self.reserve(st, true);
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let r = strip_rect(&self.m, self.edge, ((st.cfg.bar.distance + views::bar::PILL_H) * self.scale).round() as i32);
        (r.left, r.top, r.right, r.bottom)
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.strip_tries = 0;
    }

    /// The bar is one piece now. What is full screen has nothing of the kind next to it.
    fn whole(&self, st: &State) -> bool {
        let wanted = match st.cfg.bar.backing {
            Backing::Off => false,
            Backing::Filled => self.filled,
            Backing::Always => !self.kept_off,
        };
        wanted && self.side == Side::Here
    }
    /// All that is kept free for the bar, in pixels: exactly as deep as `reserve` has it, or a line of the desktop would show.
    /// `over`: so much larger on all sides but the one towards the windows.
    fn band_place(&self, st: &State, over: f32) -> Rect {
        let (all, deep) = (self.whole_screen(), (layout::strip(st) * self.scale).round());
        self.edge.place(all, Seat { at: -over, len: self.edge.turn(all).0 + 2.0 * over, off: -over, deep: deep + over })
    }
    /// Is this point, in units of the interface, on the bar while that is one piece? There may be no island there.
    pub fn on_band(&self, st: &State, x: f32, y: f32) -> bool {
        self.whole(st) && self.band_place(st, 0.0).contains(x * self.scale, y * self.scale)
    }
    /// Live glass is blurred together with what lies around it, but only as far as there is glass in the same window. The
    /// islands would get brighter or darker whenever something opens above them, so a point of it lies there at all times.
    fn feel(&self, st: &State) -> Result<()> {
        // Liquid Glass takes its picture itself, and this would only cost time there.
        let live = matches!(self.style.backdrop, Backdrop::Live) && self.style.liquid.is_none() && self.side == Side::Here;
        if live {
            let (all, off) = (self.whole_screen(), (layout::strip(st) + REACH - 2.0) * self.scale);
            let r = self.edge.place(all, Seat { at: self.edge.turn(all).0 / 2.0, off, ..Default::default() });
            self.feeler.SetOffset(Vector3 { X: r.x.round(), Y: r.y.round(), Z: 0.0 })?;
            if let (Err(_), Ok(b)) = (self.feeler.Brush(), self.gfx.compositor.CreateHostBackdropBrush()) {
                self.feeler.SetBrush(&b)?;
            }
        }
        self.feeler.SetIsVisible(live)
    }
    /// One strip of glass with everything on it, or a piece for each island.
    fn unite(&mut self, st: &State, motion: Motion, held: Option<Island>) -> Result<()> {
        let (whole, time) = (self.whole(st), motion.popover());
        if whole && self.band.is_none() {
            let b = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
            b.style(&self.style, &st.pal)?;
            b.flat()?;
            self.bars.Children()?.InsertAtBottom(&b.root)?;
            self.band = Some(b);
        }
        if let Some(b) = &self.band {
            // Past the edges of the screen, so that its rim only shows towards the windows.
            b.move_to(Shape { rect: self.band_place(st, 4.0), radius: 0.0 }, None)?;
            match (whole, b.visible()) {
                (true, false) => b.fade_in(time)?,
                (false, true) => b.fade_out(time)?,
                _ => {}
            }
        }
        // Islands that are leaving stay as they are.
        if self.side != Side::Gone {
            for (i, s) in &self.bar {
                // A panel, a message that reaches out of the strip and what hangs on the pointer have glass of their own.
                let deep = self.edge.turn((s.rect.w, s.rect.h)).1;
                let flat = rests(&s.what, deep) && held != Some(*i);
                s.glass.shade(shaded(st, &s.what, deep), time)?;
                s.glass.bare(whole && flat, time)?;
            }
        }
        Ok(())
    }

    /// Leave a thin line where the bar went, or take it away. The window stays with it.
    fn trace(&mut self, st: &State, motion: Motion) -> Result<()> {
        let (wanted, time) = (st.cfg.bar.line && !self.kept_off, motion.popover());
        if self.side == Side::Gone {
            if !wanted {
                self.hide_at = self.hide_at.or((!self.out).then(|| Instant::now() + time));
            } else if self.out {
                self.wake();
            } else {
                self.hide_at = None;
            }
        }
        if !wanted || self.side == Side::Here {
            return self.line.as_ref().map_or(Ok(()), |l| l.0.hide(time));
        }
        // The island that would turn amber is away, so the line does.
        let color = if st.alerts(self.m.id) { st.pal.warn } else { st.pal.accent.alpha(0.8) };
        if self.line.is_none() {
            let f = Frame::new(&self.gfx, (self.m.w as f32, self.m.h as f32), 0.0, color)?;
            self.bars.Children()?.InsertAtBottom(&f.visual)?;
            self.line = Some((f, color));
        }
        let Some((line, was)) = &mut self.line else { return Ok(()) };
        if std::mem::replace(was, color) != color {
            line.color(&self.gfx, color)?;
        }
        // Where the pill comes out.
        const SIZE: (f32, f32) = (120.0, 3.0);
        let place = Seat { at: layout::alone(st, self.ctx, SIZE.0), len: SIZE.0, off: SIZE.1, deep: SIZE.1 };
        line.go(px(self.edge.place((self.ctx.w, self.ctx.h), place), self.scale), SIZE.1 * self.scale / 2.0, None, time)
    }

    /// Paint what blinks or fades in an island that keeps its size, and nothing else.
    pub fn relight(&mut self, st: &State, motion: Motion, dirty: u64) -> Result<()> {
        if self.side != Side::Here {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        for (i, s) in &mut self.bar {
            let what = What::Island(*i);
            if s.what == what && crate::views::topics(&what) & dirty != 0 {
                let r = s.rect;
                s.update(&cx, &what, r, dirty, motion.panel(), None)?;
            }
        }
        Ok(())
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u64) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, under, menu, tip) = (mine(&shown.panel), mine(&shown.under), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let card = self.card(st).map(|c| Panel { what: What::Note, monitor: self.m.id, from: layout::corner(st, self.ctx, c, views::size(st, &sh, self.ctx, &What::Note)), at: None });
        // Where its island is not on the bar at all, a panel floats.
        let owner = |p: &Panel| grows_from(st, p).filter(|i| st.cfg.bar.zone(*i).is_some());
        let grown = panel.as_ref().and_then(|p| owner(p).map(|i| (i, views::grown(st, &sh, self.ctx, i, &p.what))));
        let edge = self.edge;
        let mut places = arrange(st, &sh, &mut self.ctx, panel.as_ref(), grown);
        // The buttons of an island stay in sight when it turns into a panel.
        let row = grown.filter(|g| views::keeps_row(st, self.ctx.monitor, g.0)).map(|(_, s)| layout::row(rect(0.0, 0.0, s.0, s.1), st.cfg.bar.edge));
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if let Some(what @ What::Quick(Quick::Tray | Quick::Main)) = panel.as_ref().map(|p| &p.what) {
            if let Some(x) = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == *what).map(|s| s.rect.x) {
                layout::hold(st, self.ctx, &mut places, Island::Status, x);
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1 = edge.slide(p.1, layout::alone(st, self.ctx, edge.turn((p.1.w, p.1.h)).0));
            }
        }
        let held = shown.held.filter(|h| h.0 == self.m.id).map(|h| (h.1, h.2));
        if let Some((i, at)) = held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                let (len, all) = (edge.turn((p.1.w, p.1.h)).0, edge.turn((self.ctx.w, self.ctx.h)).0);
                p.1 = edge.slide(p.1, (at - len / 2.0).clamp(0.0, (all - len).max(0.0)));
            }
        }
        self.depth = layout::strip(st);
        if self.whole(st) {
            let (x, y) = edge.inward(-layout::sink(st));
            for (_, r) in places.iter_mut().filter(|p| edge.upright() || p.1.h <= views::bar::PILL_H) {
                *r = r.offset(x, y);
            }
        }
        // The point of a place that is closest to the edge.
        let grow = edge.anchor();
        let foot = |r: Rect| (r.x + r.w * grow.0, r.y + r.h * grow.1);
        // Beside an upright bar a panel comes out of its island and goes back into it.
        let (side, scale, monitor) = (self.side, self.scale, self.ctx.monitor);
        let source = |w: &What, along: f32, bar: &[(Island, Surface)]| {
            let there: Vec<_> = bar.iter().filter(|b| edge.upright() && side.shows(b.0)).map(|b| (b.0, b.1.rect)).collect();
            let i = comes_out_of(st, monitor, w, along, &there)?;
            let r = bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)?;
            Some(Shape { rect: px(r, scale), radius: views::radius(st, &What::Island(i), (r.w, r.h)) * scale })
        };
        let source_was = panel.as_ref().and_then(|p| source(&p.what, edge.turn(p.from.center_point()).0, &self.bar));
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        // One island that cannot be painted must not take the others with it: each one stays known, or it could never be
        // taken away again. The first thing that went wrong is told at the end.
        let mut failed = Ok(());
        let mut note = |r: Result<()>| {
            if failed.is_ok() {
                failed = r;
            }
        };
        let mut shut = false;
        let mut old = std::mem::take(&mut self.bar);
        // Another panel in the same island: its neighbours keep their distance on the way.
        let switches = grown.zip(panel.as_ref()).is_some_and(|((owner, _), p)| old.iter().any(|(i, s)| *i == owner && !matches!(s.what, What::Island(_)) && s.what != p.what));
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            let row = row.filter(|_| grown.is_some_and(|(owner, _)| owner == *i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    shut |= !matches!(s.what, What::Island(_)) && matches!(what, What::Island(_));
                    let back = panel.is_none() && r.w <= s.rect.w && r.h <= s.rect.h;
                    // From where it is now, which may be halfway.
                    let is = s.glass.shape(Instant::now()).rect;
                    let (dw, dh) = (r.w - is.w / self.scale, r.h - is.h / self.scale);
                    let springs = match back {
                        _ if held || unseen => Pair::default(),
                        // Only pushed aside: that swings when something opens, and not on the way back.
                        true if (r.w, r.h) == (s.rect.w, s.rect.h) => motion.retreat().into(),
                        false if (r.w, r.h) == (s.rect.w, s.rect.h) => {
                            if switches {
                                motion.switch().into()
                            } else {
                                motion.panel().into()
                            }
                        }
                        true => motion.close((dw, r.w), (dh, r.h)),
                        false if opens => motion.open(dw, dh),
                        // An open panel that only changes its size stays on its edge.
                        false => Pair { heave: None, ..motion.open(dw, dh) },
                    };
                    // What is in the island goes out over the edge of the screen, and the panel follows it.
                    let (out, back) = (edge.inward(-1.0), edge.inward(1.0));
                    let closes = !matches!(s.what, What::Island(_)) && matches!(what, What::Island(_));
                    let from = match () {
                        // Unless that stays: then the glass only uncovers the panel above it.
                        _ if (opens || closes) && views::keeps_row(st, self.ctx.monitor, *i) => Some((0.0, 0.0)),
                        _ if opens => Some(back),
                        _ if closes => Some(out),
                        // Another panel in the same island, such as the brief after the start menu.
                        _ if s.what != what && !matches!(what, What::Island(_)) => Some((comes_from(&s.what, &what, *i, &st.stats_on(self.ctx.monitor), &places), 0.0)),
                        _ => None,
                    };
                    let turn = from.filter(|_| !unseen).and_then(|from| Turn::new(motion, from));
                    s.row = row;
                    let mut update = || -> Result<()> {
                        // It is raised in any case: when painting is tried again, it counts as open already.
                        let painted = s.update(&cx, &what, *r, dirty, springs, turn);
                        if opens || held {
                            s.glass.lift((0.0, 0.0), motion.feedback())?;
                            // Panels lie above the other islands.
                            if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                                self.bars.Children()?.Remove(&c.visual)?;
                                self.bars.Children()?.InsertAtTop(&c.visual)?;
                            }
                        }
                        if *i == Island::Apps {
                            s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                        }
                        painted
                    };
                    note(update());
                    self.bar.push((*i, s));
                }
                None => {
                    // Over the edge, as when it comes alone, once the others have begun to make room.
                    let slides = *i == Island::Pill && what == What::Island(*i);
                    let make = || -> Result<(Surface, Carrier)> {
                        let s = Surface::new(&cx, &self.style, size, &what, *r, grow, row)?;
                        s.glass.shade(shaded(st, &what, edge.turn((r.w, r.h)).1), Duration::ZERO)?;
                        let c = Carrier::new(&self.gfx, &s.glass)?;
                        self.bars.Children()?.InsertAtTop(&c.visual)?;
                        Ok((s, c))
                    };
                    let enter = |s: &Surface, c: &Carrier| -> Result<()> {
                        if first || slides || !self.side.shows(*i) {
                            c.stow()?;
                            s.glass.show()?;
                            if !first && self.side.shows(*i) {
                                c.enter(self.away(st, *r), motion.reveal(), motion.content_out())?;
                            }
                            return Ok(());
                        }
                        let from = if *i == Island::Pill { (foot(*r).0 * self.scale, foot(*r).1 * self.scale) } else { px(*r, self.scale).center_point() };
                        s.glass.pop_in(from, motion.popover())
                    };
                    match make() {
                        Ok((s, c)) => {
                            note(enter(&s, &c));
                            self.carriers.push((*i, c));
                            self.bar.push((*i, s));
                        }
                        Err(e) => note(Err(e)),
                    }
                }
            }
        }
        if shut {
            self.freshen();
        }
        for (i, s) in old {
            note(s.glass.pop_away(px(s.rect, self.scale).center_point(), motion.away()));
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            if let (Island::Pill, Some(c)) = (i, &c) {
                note(c.leave(self.away(st, s.rect), motion.hide(), Duration::ZERO));
            }
            self.leaving.push((s, c));
        }

        self.unite(st, motion, held.map(|h| h.0))?;
        self.trace(st, motion)?;
        self.feel(st)?;
        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating =
            |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet).map(|p| Panel { from: layout::anchored(&p.what, p.from, &places), ..p });
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        if let Some((_, s)) = self.bar.iter().find(|b| b.0 == Island::Apps) {
            let up = views::bar::swell(st).filter(|_| !motion.reduced).unwrap_or(0.0);
            let (side, high) = edge.turn((0.0, up));
            let round = views::radius(st, &s.what, (s.rect.w + side, s.rect.h + high)) - views::radius(st, &s.what, (s.rect.w, s.rect.h));
            s.glass.swell(&self.lens, ((side * self.scale).round(), (high * self.scale).round(), round * self.scale))?;
        }
        let at_bar = st.cfg.switcher.place == SwitcherAt::Bar && panel.as_ref().is_some_and(|p| p.what == What::Switcher);
        let rect_of = |p: &Panel| place_of(st, &sh, cx.ctx, p, apps);
        // Start itself stays in the bar or the popover. Its folder gets the sheet above it.
        let mut sheet = floating(&panel, true);
        let mut folder_icon = None;
        if let Some(p) = panel.as_ref().filter(|p| p.what == What::Start) {
            if let Some(f) = st.start_folder() {
                let from = grown.and_then(|(i, _)| self.island(i)).unwrap_or_else(|| rect_of(p));
                sheet = Some(Panel { what: What::StartFolder(f.id), monitor: p.monitor, from, at: None });
            }
            // On close, the state no longer carries the id but the retiring sheet still does.
            let change = sheet.as_ref().map(|p| &p.what).xor(self.sheet.as_ref().map(|s| &s.what));
            if let Some(What::StartFolder(id)) = change {
                let parent = self.surface(grown.map_or(Slot::Pop, |(i, _)| Slot::Bar(i)));
                folder_icon = parent.and_then(|s| s.folder_icon(*id, self.scale));
            }
        }
        let sinks = sheet.is_none() && under.is_some();
        let sheet = sheet.or(under);
        note(sink(&self.sheet, (&self.panels, &self.behind), &mut self.sunk, sinks));
        let popover = floating(&panel, false);
        let grows = popover.as_ref().map_or(grow, |p| popover_anchor(st, &p.what, grow));
        let slots = [
            (&mut self.pop, popover, grows),
            (&mut self.sheet, sheet, if at_bar { grow } else { (0.5, 0.5) }),
            // It opens to where one reads on.
            (&mut self.menu, menu, (st.rtl as u8 as f32, 0.0)),
            (&mut self.note, card, (0.5, 0.5)),
            (&mut self.tip, tip, grow),
        ];
        // The button something was opened with, along the bar. Its panel may be anchored to the whole island instead.
        let button = |p: &Panel| edge.turn(panel.as_ref().filter(|o| o.what == p.what).map_or(p.from, |o| o.from).center_point()).0;
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures.
                    let quick = s.what == p.what || previews(&s.what, &p.what) || matches!((&s.what, &p.what), (What::Tip(_), What::Tip(_)));
                    let spring = if jump { None } else { motion.follow().filter(|_| quick).or(motion.panel()) };
                    // From one island to the next, the content comes from the side that one is on.
                    let along = button(&p);
                    let side = beside(&s.what, &p.what, s.owner, along);
                    // Not from app to app: the live pictures do not slide along, and whole panels would pass behind them.
                    let slides = side != 0.0 && !previews(&s.what, &p.what) && !in_the_middle(&p.what) && !matches!(p.what, What::Menu(_) | What::Tip(_));
                    let turn = spring.filter(|_| slides).and_then(|_| Turn::beside(motion, edge.turn((side, 0.0))));
                    s.owner = along;
                    note(s.update(&cx, &p.what, r, dirty, spring, turn));
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    if matches!(p.what, What::StartFolder(_)) {
                        let mut make = || -> Result<Surface> {
                            let mut s = match self.leaving.iter().position(|(s, _)| s.what == p.what) {
                                Some(i) => {
                                    let mut s = self.leaving.remove(i).0;
                                    self.panels.Children()?.Remove(&s.glass.root)?;
                                    s.update(&cx, &p.what, r, views::topic::ALL, motion.panel(), None)?;
                                    s
                                }
                                None => Surface::new(&cx, &self.style, size, &p.what, r, anchor, None)?,
                            };
                            self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                            s.unfold(&cx, folder_icon)?;
                            Ok(s)
                        };
                        match make() {
                            Ok(s) => *slot = Some(s),
                            Err(e) => note(Err(e)),
                        }
                        continue;
                    }
                    let make = || -> Result<Surface> {
                        let mut s = Surface::new(&cx, &self.style, size, &p.what, r, anchor, None)?;
                        s.owner = button(&p);
                        // A notification must not cover what somebody has opened.
                        let all = self.panels.Children()?;
                        if p.what == What::Note {
                            all.InsertAtBottom(&s.glass.root)?
                        } else {
                            all.InsertAtTop(&s.glass.root)?
                        }
                        Ok(s)
                    };
                    let mut s = match make() {
                        Ok(s) => s,
                        Err(e) => {
                            note(Err(e));
                            continue;
                        }
                    };
                    if let Some(from) = source_was.filter(|_| panel.as_ref().is_some_and(|open| open.what == p.what)) {
                        let from = Shape { rect: next_to(edge, from.rect, px(r, scale)), ..from };
                        note(s.unfold(&cx, Some(from)));
                        *slot = Some(s);
                        continue;
                    }
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        What::Switcher => foot(r),
                        _ => edge.turn((edge.turn(p.from.center_point()).0, edge.turn(foot(r)).1)),
                    };
                    // Alt+Tab has waited already, and somebody is waiting for it.
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.4) } else { motion.popover() };
                    note(s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time));
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    note(match s.what {
                        What::StartFolder(_) => s.fold(motion, folder_icon),
                        _ => match source(&s.what, s.owner, &self.bar) {
                            Some(to) => s.fold(motion, Some(Shape { rect: next_to(edge, to.rect, px(s.rect, scale)), ..to })),
                            None => s.glass.pop_out(motion.popover().mul_f32(0.8)),
                        },
                    });
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        // It may just have been made, on a screen that was built again.
        note(sink(&self.sheet, (&self.panels, &self.behind), &mut self.sunk, sinks));
        if let Some(s) = &self.sheet {
            note(s.glass.without(s.what == What::Switcher && views::switcher::bare(st)));
        }
        note(self.sync_notif_island(st, motion, dirty));
        note(self.haul(st, motion, shown.cargo.as_ref(), dirty));
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        failed
    }

    /// Take the settings along with the pointer, without a spring. Returns how far from the middle they are now.
    pub fn move_settings(&mut self, st: &State, motion: Motion, by: (f32, f32)) -> (f32, f32) {
        let Some(s) = self.sheet.as_mut().filter(|s| matches!(s.what, What::Settings(_))) else { return by };
        let (r, by) = layout::aside(self.ctx, (s.rect.w, s.rect.h), by);
        if r != s.rect {
            let what = s.what.clone();
            let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
            let _ = s.update(&cx, &what, r, 0, None, None);
            self.mask(st);
        }
        by
    }

    fn sync_notif_island(&mut self, st: &State, motion: Motion, dirty: u64) -> Result<()> {
        use smooth_core::island::{Phase, SpeedProfile};
        let active: Vec<&NotifIsland> = st.notif_islands.iter().filter(|i| i.shows_on(self.m.id)).collect();
        let active_seqs: Vec<u64> = active.iter().map(|i| i.seq).collect();
        let panels_kids = self.panels.Children()?;
        self.notif_islands.retain(|e| {
            let keep = active_seqs.contains(&e.seq);
            if !keep {
                let _ = panels_kids.Remove(&e.surface.glass.root);
            }
            keep
        });
        if active.is_empty() {
            return Ok(());
        }

        let sh = self.gfx.shared.clone();
        let bar_top = st.cfg.bar.edge == Edge::Top && self.side == Side::Here;
        let m = views::island::metrics(st, bar_top);
        let profile = SpeedProfile::of(st.cfg.alerts.island_speed);
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        let size = (self.m.w as f32, self.m.h as f32);
        let k = self.scale;

        // Reorder existing entries to match newest-first stack order while creating missing ones.
        let mut next_entries = Vec::with_capacity(active.len());
        let mut old_entries = std::mem::take(&mut self.notif_islands);
        for (slot, ni) in active.into_iter().enumerate() {
            let pw = views::island::pill_width(ni, &sh, self.ctx, m);
            let (target_rect, _) = m.shape_at(ni.phase, self.ctx.w, pw, slot);
            let what = What::NotifIsland(ni.seq);
            let existing = old_entries.iter().position(|e| e.seq == ni.seq).map(|i| old_entries.remove(i));
            let created = existing.is_none();
            let mut entry = match existing {
                Some(e) => e,
                None => {
                    let (start_rect, _) = if motion.reduced { (target_rect, target_rect.h / 2.0) } else { m.offscreen(self.ctx.w) };
                    let s = Surface::new(&cx, &self.style, size, &what, start_rect, (0.5, 0.0), None)?;
                    panels_kids.InsertAtTop(&s.glass.root)?;
                    s.glass.show()?;
                    if !motion.reduced {
                        s.glass.root.SetCenterPoint(windows_numerics::Vector3 { X: target_rect.cx() * k, Y: target_rect.y * k, Z: 0.0 })?;
                        let _ = water_drop(&s.glass.root, profile.drop_in, true);
                        let _ = fade(&s.glass.root, Some(0.0), 1.0, Duration::from_millis(160), Duration::ZERO);
                    }
                    IslandEntry { seq: ni.seq, surface: s, ring: None, phase: ni.phase, slot }
                }
            };

            let phase_changed = created || entry.phase != ni.phase;
            let spring = (!motion.reduced).then(|| match ni.phase {
                Phase::DropIn => Spring::new(profile.drop_omega, 0.78),
                Phase::Expanded => Spring::new(profile.expand_omega, 0.80),
                Phase::Collapse => Spring::new(profile.collapse_omega, 0.90),
                Phase::Exit => Spring::new(profile.exit_omega, 0.94),
            });
            let paint_dirty = dirty | if phase_changed { views::topic::NOTES } else { 0 };
            entry.surface.update(&cx, &what, target_rect, paint_dirty, spring, None)?;

            if ni.phase == Phase::Expanded && (phase_changed || entry.ring.is_none()) {
                if let Some(old) = entry.ring.take() {
                    let _ = entry.surface.glass.content.Children()?.Remove(&old.visual);
                }
                let (rcx, rcy, rr) = m.ring_bounds();
                let stroke = (2.4 * m.factor * k).max(1.5);
                let col = views::island::ring_color(st, &ni.toast.note);
                let ring = CountdownRing::new(&self.gfx, 0.0, 0.0, rr * k, stroke, col)?;
                let half = ring.visual.Size()?.X / 2.0;
                entry.surface.glass.pin_offset(&ring.visual.cast()?, (rcx * k - half).round(), (rcy * k - half).round())?;
                entry.surface.glass.content.Children()?.InsertAtTop(&ring.visual)?;
                let delay = if motion.reduced || !phase_changed { Duration::ZERO } else { profile.ring_delay };
                ring.start(ni.hold.saturating_sub(delay), Duration::from_millis(240), delay)?;
                entry.ring = Some(ring);
            } else if ni.phase == Phase::Collapse && phase_changed {
                if let Some(ring) = &entry.ring {
                    let _ = ring.hide(Duration::from_millis(140));
                }
            } else if ni.phase == Phase::Exit && phase_changed {
                if let Some(old) = entry.ring.take() {
                    let _ = entry.surface.glass.content.Children()?.Remove(&old.visual);
                }
                if !motion.reduced {
                    entry.surface.glass.root.SetCenterPoint(windows_numerics::Vector3 { X: target_rect.cx() * k, Y: m.top_margin * k, Z: 0.0 })?;
                    let _ = water_drop(&entry.surface.glass.root, profile.exit, false);
                }
                let fade_dur = profile.exit.saturating_sub(Duration::from_millis(20)).max(Duration::from_millis(140));
                let _ = fade(&entry.surface.glass.root, None, 0.0, fade_dur, Duration::from_millis(20));
            }

            entry.phase = ni.phase;
            entry.slot = slot;
            next_entries.push(entry);
        }
        self.notif_islands = next_entries;
        Ok(())
    }
    /// The corner of this screen that a notification shows in now, if it has a card.
    pub fn card(&self, st: &State) -> Option<Corner> {
        st.card(self.m.id).filter(|_| !self.kept_off || st.cfg.alerts.over_full)
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn carried(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.carried(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u64) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.carried(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0), None)?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                let shown = s.glass.show();
                self.cargo = Some(s);
                shown?;
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                let gone = s.glass.pop_out(motion.popover());
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
                gone?;
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            self.thumbs_fade = None;
            let (list, _) = self.wanted_pictures_at(Instant::now());
            self.thumbs.show_opacity(&list, 9.0 * self.scale, 1.0);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self) -> Option<Rect> {
        let s = self.seat(self.pop.as_ref()?.rect);
        let r = self.edge.place((self.ctx.w, self.ctx.h), Seat { off: 0.0, deep: s.far(), ..s });
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Drop the thumbnail composition device after a display or graphics reset and refresh any open preview.
    pub fn recover_thumbs(&mut self) {
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    /// After the screen was off: nothing may be left halfway.
    pub fn settle(&self) {
        for s in self.bar.iter().map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.note, &self.tip, &self.cargo].into_iter().flatten()) {
            let _ = s.glass.settle().and_then(|()| s.page.settle(self.scale));
        }
        for (_, c) in &self.carriers {
            let _ = c.settle();
        }
    }
    /// Rebuild thumbnails only when their composition device has been lost.
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand.
    fn pictures(&mut self, motion: Motion) {
        let now = Instant::now();
        let (list, _) = self.wanted_pictures_at(now);
        self.cut_pictures(now);
        let is_switcher = self.sheet.as_ref().is_some_and(|s| s.what == What::Switcher);
        if list.is_empty() {
            self.thumbs.clear();
            self.thumbs_at = None;
            self.thumbs_for.clear();
            self.thumbs_fade = None;
            return;
        }
        if is_switcher {
            // Show Alt+Tab DWM previews immediately so empty tiles never flash wallpaper.
            self.thumbs_at = None;
            self.thumbs_for.clear();
            self.thumbs_fade = None;
            self.thumbs.show_opacity(&list, 9.0 * self.scale, 1.0);
            return;
        }
        if !self.thumbs.is_empty() && !self.thumbs.sources_match(&list) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            // The old ones stay until the new ones are there, so there is nothing to wait for.
            let (delay, fade) = (Duration::ZERO, motion.content_in());
            if fade.is_zero() {
                self.thumbs_fade = None;
                self.thumbs.show_opacity(&list, 9.0 * self.scale, 1.0);
            } else {
                self.thumbs_fade = Some((now, delay, fade));
                self.thumbs.show_opacity(&list, 9.0 * self.scale, 0.0);
            }
            return;
        }
        if !self.thumbs.is_empty() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let alpha = self.thumb_alpha(now);
            self.thumbs.show_opacity(&list, 9.0 * self.scale, alpha);
            return;
        }
        // They come into view together with the panel. Any later, and its empty dark boxes are seen first.
        let delay = if self.sheet.is_some() { motion.content_out() / 2 } else { Duration::ZERO };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                self.thumbs.clear();
                self.thumbs_at = None;
                self.thumbs_for.clear();
                self.thumbs_fade = None;
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn thumb_alpha(&self, now: Instant) -> f32 {
        let Some((start, delay, dur)) = self.thumbs_fade else { return 1.0 };
        let elapsed = now.saturating_duration_since(start);
        if elapsed <= delay {
            return 0.0;
        }
        if dur.is_zero() {
            return 1.0;
        }
        let t = ((elapsed - delay).as_secs_f32() / dur.as_secs_f32()).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        self.wanted_pictures_at(Instant::now()).0
    }
    /// A panel that changes its size may still be too small for its pictures, or already for those from before.
    fn cut_pictures(&mut self, now: Instant) -> bool {
        let alone = self.sheet.as_ref().is_none_or(|s| matches!(s.what, What::Settings(_))) && self.cargo.is_none();
        let within = self.pop.as_ref().filter(|s| alone && !s.page.out.thumbs.is_empty()).map(|s| {
            let g = if s.glass.settled(now) { s.glass.target() } else { s.glass.shape(now) };
            (g.rect, g.radius)
        });
        self.thumbs.keep_within(within)
    }
    /// Thumbnail destinations in pixels at `now`, following the live animated glass shape.
    fn wanted_pictures_at(&self, now: Instant) -> (Vec<(isize, Rect)>, bool) {
        let k = self.scale;
        let mut out = vec![];
        let mut moving = false;
        for s in [&self.sheet, &self.pop, &self.cargo].into_iter().flatten() {
            if s.page.out.thumbs.is_empty() {
                continue;
            }
            let (ox, oy) = if !s.glass.settled(now) {
                moving = true;
                let cur = s.glass.shape(now);
                let (ax, ay) = s.glass.anchor();
                (cur.rect.x + cur.rect.w * ax - s.page.size.w * ax, cur.rect.y + cur.rect.h * ay - s.page.size.h * ay)
            } else {
                (s.rect.x * k, s.rect.y * k)
            };
            for (h, r) in &s.page.out.thumbs {
                out.push((*h, rect((r.x * k + ox).round(), (r.y * k + oy).round(), (r.w * k).round(), (r.h * k).round())));
            }
        }
        (out, moving)
    }

    /// How thick the part of a hidden bar is that waits for the pointer.
    fn strip(&self) -> i32 {
        (2.0 * self.scale).round().max(2.0) as i32
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.covers {
            v.push((0, 0, self.m.w, self.m.h, 0));
        }
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let r = strip_rect(&Monitor { x: 0, y: 0, ..self.m.clone() }, self.edge, self.strip());
            v.push(match self.edge {
                Edge::Right => (r.left, r.top + self.spared, r.right, r.bottom, 0),
                _ => (r.left, r.top, r.right - self.spared, r.bottom, 0),
            });
        }
        if self.whole(st) {
            let r = self.band_place(st, 0.0);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.0, b.1.rect)).collect();
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.note, &self.menu].into_iter().flatten()) {
            let r = px(self.reach(st, s), k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(st, &s.what, (s.rect.w, s.rect.h)) * k) as i32));
        }
        for e in &self.notif_islands {
            if e.phase != smooth_core::island::Phase::Exit {
                let s = &e.surface;
                let r = px(s.rect, k);
                v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(st, &s.what, (s.rect.w, s.rect.h)) * k) as i32));
            }
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    /// What a surface takes up right now, with the room for magnified icons.
    fn reach(&self, st: &State, s: &Surface) -> Rect {
        let up = views::bar::swell(st).filter(|_| self.swollen && s.what == What::Island(Island::Apps)).unwrap_or(0.0);
        let seat = self.seat(s.rect);
        self.edge.place((self.ctx.w, self.ctx.h), Seat { deep: seat.deep + up, ..seat })
    }
    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The first and the last one
    /// have all of their corner.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let (screen, margin) = ((self.ctx.w, self.ctx.h), st.cfg.bar.distance + 1.0);
        let (s, whole) = (self.seat(r), self.edge.turn(screen).0);
        let (mut from, mut to, mut deep) = (s.at, s.end(), s.off + s.deep / 2.0);
        if i == Island::Pill && self.edge.upright() {
            // All of its place in the column, or the pill would lie down and get up again under a pointer that is still.
            let half = views::bar::pill_slot(st, &self.gfx.shared) / 2.0;
            (from, to, deep) = (from.min(s.middle() - half), to.max(s.middle() + half), s.off.min(st.cfg.bar.distance) + views::bar::PILL_H);
        }
        if from < margin {
            from = 0.0;
        }
        if to > whole - margin {
            to = whole;
        }
        self.edge.place(screen, Seat { at: from, len: to - from, off: 0.0, deep })
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu), (Slot::Note, &mut self.note)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for (idx, e) in self.notif_islands.iter_mut().enumerate() {
            if std::mem::take(&mut e.surface.swapped) {
                out.push(Slot::Island(idx));
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Note => self.note.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Island(i) => self.notif_islands.get(i).map(|e| &e.surface),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Where the icon of an app is on the desktop, or where it would be: a small place in the middle of its island, or
    /// of the bar.
    pub fn app_seat(&self, app: &str) -> Rect {
        const NONE: f32 = 24.0;
        let r = match self.surface(Slot::Bar(Island::Apps)) {
            Some(s) if matches!(s.what, What::Island(_)) => s.page.sprite(app).map(|r| r.offset(s.rect.x, s.rect.y)).unwrap_or_else(|| s.rect.center(NONE, NONE)),
            _ => {
                let screen = (self.m.w as f32 / self.scale, self.m.h as f32 / self.scale);
                self.edge.place(screen, Seat { at: (self.edge.turn(screen).0 - NONE) / 2.0, len: NONE, off: 12.0, deep: NONE })
            }
        };
        px(r, self.scale).offset(self.m.x as f32, self.m.y as f32)
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Note => self.note.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Island(i) => self.notif_islands.get_mut(i).map(|e| &mut e.surface),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// Where a tray icon goes that is let go at this point. `pinned`: it was taken from the bar.
    pub fn tray_drop(&self, st: &State, (x, y): (f32, f32), key: &str, pinned: bool) -> TrayDrop {
        // Open panels are not the bar, even where they lie on it.
        let panels = [&self.menu, &self.sheet, &self.pop].into_iter().flatten().chain(self.bar.iter().map(|b| &b.1).filter(|s| !matches!(s.what, What::Island(_))));
        if let Some(s) = panels.into_iter().find(|s| s.rect.contains(x, y)) {
            let over = s.page.out.spots.iter().find(|p| p.drag.is_some() && p.r.inset(-2.0, -2.0).offset(s.rect.x, s.rect.y).contains(x, y));
            return over.and_then(|p| p.drag.clone()).map_or(TrayDrop::Keep, TrayDrop::Among);
        }
        let islands = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| b.1.rect);
        let Some(all) = islands.reduce(|a, r| rect(a.x.min(r.x), a.y.min(r.y), a.right().max(r.right()) - a.x.min(r.x), a.bottom().max(r.bottom()) - a.y.min(r.y))) else { return TrayDrop::Keep };
        if !all.inset(-12.0, -12.0).contains(x, y) {
            return if pinned { TrayDrop::Out } else { TrayDrop::Keep };
        }
        let others: Vec<&String> = st.cfg.bar.tray_pins.iter().filter(|k| *k != key && st.tray.iter().any(|t| t.available() && t.pin_key == **k)).collect();
        // Without pins there is no place of their own yet, so the whole bar takes it.
        if others.is_empty() {
            return if pinned { TrayDrop::Keep } else { TrayDrop::Pin(None) };
        }
        let Some(tray) = self.surface(Slot::Bar(Island::Tray)).filter(|s| s.rect.inset(-14.0, -14.0).contains(x, y)) else { return TrayDrop::Keep };
        // The gap for the one on the pointer does not count.
        let along = |p: (f32, f32)| self.edge.turn(p).0 * if layout::mirrored(st) { -1.0 } else { 1.0 };
        let centres = tray.page.out.spots.iter().filter_map(|p| Some((p.drag.as_ref()?, along(p.r.offset(tray.rect.x, tray.rect.y).center_point())))).filter(|p| p.0 != key);
        TrayDrop::Pin(centres.filter(|p| p.1 > along((x, y))).map(|p| p.0.clone()).next())
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = if self.sunk { vec![Slot::Menu, Slot::Pop, Slot::Note] } else { vec![Slot::Menu, Slot::Sheet, Slot::Pop, Slot::Note] };
        slots.extend((0..self.notif_islands.len()).map(Slot::Island));
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.extend(self.sunk.then_some(Slot::Sheet));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                if !(self.to_the_edge(st, i, f.rect).contains(x, y) || self.reach(st, f).contains(x, y)) {
                    return None;
                }
                // Out in the corner it is the button next to it that is meant.
                let ((at, _), (len, deep)) = (self.edge.turn((x - f.rect.x, y - f.rect.y)), self.edge.turn((f.rect.w, f.rect.h)));
                let inside = if self.edge.upright() { deep.min(views::bar::PILL_H) } else { deep } / 2.0;
                let at = if (0.0..len).contains(&at) { at } else { at.clamp(inside, (len - inside).max(inside)) };
                let r = self.edge.place((f.rect.w, f.rect.h), Seat { at, off: inside, ..Default::default() });
                Some((r.x, r.y))
            };
            smooth_core::layout::bar_hit(f.local(x, y), below, |x, y| f.page.hit(x, y)).map(|place| (s, place))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    /// Whether a list can be dragged by its edge there, and how far down the mark that is.
    pub fn edge(&self, s: Slot, x: f32, y: f32) -> Option<f32> {
        let f = self.surface(s)?;
        f.page.edge(x - f.rect.x, y - f.rect.y)
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }
    /// Where an island goes once no panel is open on the bar.
    pub fn resting_island(&self, st: &State, i: Island) -> Option<Rect> {
        let mut ctx = self.ctx;
        layout::islands(st, &self.gfx.shared, &mut ctx, None).into_iter().find(|(k, _)| *k == i).map(|(_, r)| r)
    }

    /// The pill, or its place at the edge while it is not on the bar.
    pub fn anchor(&self, st: &State) -> Rect {
        let nothing = Seat { at: layout::alone(st, self.ctx, 0.0), off: st.cfg.bar.distance, ..Default::default() };
        self.island(Island::Pill).unwrap_or_else(|| self.edge.place((self.ctx.w, self.ctx.h), nothing))
    }

    /// The pointer is over the apps, there on the screen in units of the interface, or no longer.
    pub fn magnify(&mut self, st: &State, at: Option<(f32, f32)>, motion: Motion) {
        if self.swollen != (at.is_some() && !motion.reduced) {
            self.swollen = !self.swollen;
            if let Some((_, s)) = self.bar.iter().find(|b| b.0 == Island::Apps) {
                s.glass.swelling(self.swollen as u8 as f32, motion.follow());
            }
        }
        self.mask(st);
        if let Some(at) = at {
            self.lens_to(at);
        }
        let _ = self.lens.strength(at.is_some() as u8 as f32, motion.follow());
    }
    pub fn lens_to(&self, (x, y): (f32, f32)) {
        let r = self.island(Island::Apps).unwrap_or_default();
        let _ = self.lens.follow(self.edge.turn((x - r.x, y - r.y)).0 * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// How far an island goes to be over the edge of the screen. A pill that lies on an upright bar is deeper than all others.
    fn away(&self, st: &State, r: Rect) -> (f32, f32) {
        // Shadows go along, so it is a little further than the bar is deep.
        let far = if self.edge.upright() { r.w.max(views::bar::PILL_H) + 22.0 } else { AWAY - layout::MARGIN } + st.cfg.bar.distance;
        self.edge.inward(-far * self.scale)
    }
    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let x = from.unwrap_or(self.edge.turn((self.ctx.w, self.ctx.h)).0 / 2.0);
        // The pill alone comes out from below itself.
        let far = |s: Seat| if self.alone { 0.0 } else { (s.at - x).max(x - s.end()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((s.rect, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(self.seat(l.0))).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (r, c, on) in list {
            let f = far(self.seat(r));
            let _ = if on {
                c.enter(self.away(st, r), motion.reveal(), motion.wave(f - first))
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(self.away(st, r), motion.hide(), after)
            };
        }
        longest + motion.hide().time() + SHADOW
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                self.lift_up(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        self.out = false;
        win::visible(self.show, true);
        self.lift_up(self.show);
        self.lift_up(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    /// Returns whether that is news.
    pub fn keep_off(&mut self, st: &State, on: bool) -> bool {
        let news = std::mem::replace(&mut self.kept_off, on) != on;
        if news {
            self.mask(st);
        }
        news
    }
    /// Take the clicks of the whole screen, or only those on what is there. At once, and not with the next picture: what
    /// lies below must never be out of reach for longer than there is something to close.
    pub fn cover(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.covers, on) != on {
            if on {
                self.lift_up(self.input);
            }
            self.mask(st);
        }
    }
    /// The part of the strip that lies over the buttons of a window in the upper right corner.
    pub fn corner(&self) -> (i32, i32, i32, i32) {
        let (m, right) = (&self.m, self.m.x + self.m.w);
        match self.edge {
            Edge::Right => (right - self.strip(), m.y, right, m.y + buttons(self.edge, m.scale, m.h)),
            _ => (right - buttons(self.edge, m.scale, m.w), m.y, right, m.y + self.strip()),
        }
    }
    /// Leave that corner to the window there, so its buttons can be pointed at and clicked.
    pub fn spare(&mut self, st: &State, on: bool) {
        let w = if on { buttons(self.edge, self.m.scale, self.m.w.min(self.m.h)) } else { 0 };
        if std::mem::replace(&mut self.spared, w) != w {
            self.mask(st);
        }
    }
    /// Is this point of the desktop in a corner that was left? A bar that is out has all of its edge.
    pub fn spares(&self, (x, y): (i32, i32)) -> bool {
        self.side != Side::Here && if self.edge == Edge::Right { y < self.m.y + self.spared } else { x >= self.m.x + self.m.w - self.spared }
    }
    /// Fade the dark strip behind the bar pills when a window is maximized on this screen.
    pub fn set_maximized_shade(&mut self, opacity: f32, motion: Motion, instant: bool) {
        let to = opacity.clamp(0.0, 1.0);
        if (self.shade_opacity - to).abs() < 0.001 && !instant {
            return;
        }
        self.shade_opacity = to;
        if to > 0.001 {
            let _ = self.shade.SetIsVisible(true);
        }
        let dur = if instant || motion.reduced { Duration::ZERO } else { Duration::from_millis(200) };
        if dur.is_zero() {
            let _ = self.shade.SetOpacity(to);
            if to <= 0.001 {
                let _ = self.shade.SetIsVisible(false);
            }
        } else {
            // Animate from current live opacity (`None`) so rapid toggles stay smooth without snapping.
            let _ = smooth_compose::glass::fade(&self.shade, None, to, dur, Duration::ZERO);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once. `at`: where along the edge.
    pub fn touched(&mut self, motion: Motion, at: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        // With a line there the window is up anyway, and stays.
        if self.side == Side::Gone && (self.out || self.hide_at.is_some()) {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let r = self.edge.place(self.whole_screen(), Seat { at: at * self.scale, ..Default::default() });
        let _ = self.touch.at(r.x, r.y, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let by = if up && !motion.reduced { (3.0 * self.scale).round() } else { 0.0 };
        let _ = s.glass.lift(self.edge.inward(by), motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        // On an upright bar it is not on the pill while that says little.
        if st.pill(self.m.id) != Pill::Shot || self.edge.upright() && !st.pill_lies(self.m.id) {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let place = views::bar::shot_place(st)?;
        let to = px(if st.rtl { place.mirror(pill.w) } else { place }.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// What had to wait for something to slide into place.
    pub fn owed(&mut self) -> u64 {
        self.bar.iter_mut().map(|b| &mut b.1).chain(self.pop.as_mut()).fold(0, |all, s| all | s.owed())
    }
    /// Windows may move or resize our windows while the session is locked. Then the bar is seen in one place and takes its clicks
    /// in another.
    pub fn put_back(&self) {
        let r = strip_rect(&self.m, self.edge, self.reach);
        let b = self.input_bounds;
        for (h, x, y, w, deep) in [(self.show, r.left, r.top, r.right - r.left, r.bottom - r.top), (self.input, self.m.x + b.0, self.m.y + b.1, b.2, b.3)] {
            if win::bounds(h).is_some_and(|now| now != (x, y, w, deep)) {
                win::place(h, x, y, w, deep);
            }
        }
    }
    fn span(&mut self, deep: i32) {
        if deep != self.reach {
            self.reach = deep;
            let r = strip_rect(&self.m, self.edge, deep);
            win::place(self.show, r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
    }
    /// Cover no more of the screen than what is drawn needs. Whoever lets you pick a window, like the Snipping Tool,
    /// takes the topmost one under the pointer, and would find nothing but ours. Returns when to look again.
    fn fit(&mut self, now: Instant) -> Option<Instant> {
        let open = [&self.pop, &self.sheet, &self.menu, &self.note, &self.tip, &self.cargo].into_iter().any(|s| s.is_some())
            || self.bar.iter().any(|b| !matches!(b.1.what, What::Island(_)))
            || !self.leaving.is_empty()
            || !self.notif_islands.is_empty()
            || !self.fading_drags.is_empty()
            || self.shot_flight.is_some()
            || self.held.is_some()
            || self.target.iter().flatten().any(|f| f.at().is_some());
        let furthest = self.bar.iter().map(|b| self.seat(b.1.rect).far()).fold(self.depth, f32::max);
        let rest = (!open).then(|| ((furthest + REACH) * self.scale).ceil() as i32);
        let full = if self.edge.upright() { self.m.w } else { self.m.h };
        let left = self.bar.iter().map(|b| b.1.glass.left(now)).max().unwrap_or_default();
        let h = |still| smooth_core::layout::show_height(self.reach, rest, full, still);
        let (to, then) = (h(left.is_zero()), h(true));
        self.span(to);
        (to != then).then(|| now + left)
    }

    /// What was open is gone, but the blur of the islands may still be the one from before.
    fn freshen(&self) {
        if matches!(self.style.backdrop, Backdrop::Live) {
            for (_, s) in &self.bar {
                let _ = s.glass.freshen();
            }
        }
    }
    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self
            .bar
            .iter_mut()
            .map(|b| &mut b.1)
            .chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.note, &mut self.tip, &mut self.cargo].into_iter().flatten())
            .chain(self.notif_islands.iter_mut().map(|e| &mut e.surface))
        {
            soon(s.tick(now));
        }
        soon(self.band.as_ref().and_then(|b| b.tick(now).ok().flatten()));
        let mut gone = false;
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                // Tips come and go all the time, and are too small for it.
                gone |= !matches!(s.what, What::Tip(_));
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if gone {
            self.freshen();
        }
        let (list, moving) = self.wanted_pictures_at(now);
        let recut = self.cut_pictures(now);
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            if !list.is_empty() {
                self.thumbs_fade = Some((now, Duration::ZERO, THUMBS_IN));
                self.thumbs.show_opacity(&list, 9.0 * self.scale, 0.0);
                soon(Some(now + Duration::from_millis(8)));
            }
        } else if self.thumbs_at.is_none() && !list.is_empty() && (moving || recut || self.thumbs_fade.is_some()) {
            let alpha = self.thumb_alpha(now);
            self.thumbs.show_opacity(&list, 9.0 * self.scale, alpha);
            if self.thumbs_fade.is_some_and(|(start, delay, dur)| now.saturating_duration_since(start) >= delay + dur) {
                self.thumbs_fade = None;
            }
            if moving || self.thumbs_fade.is_some() {
                soon(Some(now + Duration::from_millis(8)));
            }
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            self.out = true;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        if self.style.liquid.is_some() {
            for (_, s) in &self.bar {
                if let Ok(t) = s.glass.tick(now) {
                    soon(t);
                }
            }
            for s in [&self.pop, &self.sheet, &self.menu].into_iter().flatten() {
                if let Ok(t) = s.glass.tick(now) {
                    soon(t);
                }
            }
        }
        soon(self.fit(now));
        next
    }
    pub fn raise(&self) {
        if !self.out {
            self.lift_up(self.show);
        }
        if self.side != Side::Gone || !self.kept_off {
            self.lift_up(self.input);
        }
    }
    fn lift_up(&self, h: isize) {
        if smooth_platform::wins::captures(self.capture, self.m.id) {
            win::behind(h, self.capture);
        } else if self.guest != 0 && smooth_platform::wins::exists(self.guest) {
            win::below(h, self.guest);
        } else {
            win::raise(h);
        }
    }
    /// A screenshot tool has covered a screen. Nothing has to be done when it is gone again: we are still above all others.
    pub fn go_below(&mut self, capture: isize) {
        if smooth_platform::wins::captures(capture, self.m.id) {
            self.capture = capture;
            self.raise();
        }
    }
    /// Stay below this window, or go on top again (0).
    pub fn make_way(&mut self, guest: isize) {
        if std::mem::replace(&mut self.guest, guest) != guest {
            self.raise();
        }
    }
    /// Source windows for which DWM could not provide a thumbnail on this screen.
    pub fn failed_thumbs(&self) -> &[isize] {
        self.thumbs.failed()
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

/// From the windows of one app to those of the next.
pub fn previews(from: &What, to: &What) -> bool {
    matches!((from, to), (What::Windows(_), What::Windows(_)))
}

/// The first pictures come into view this fast.
const THUMBS_IN: Duration = Duration::from_millis(120);

/// Decide whether live window previews need a new reveal timer. Repeated refreshes while a popover
/// is still opening must keep the first deadline instead of pushing it forward indefinitely.
fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

/// A place on a screen as pixels of the desktop, the short numbers Windows wants for it.
fn pixels(r: Rect, scale: f32, (x, y): (i32, i32)) -> Option<[i16; 4]> {
    let at = |from: i32, v: f32| i16::try_from(from + (v * scale).round() as i32).ok();
    Some([at(x, r.x)?, at(y, r.y)?, at(x, r.right())?, at(y, r.bottom())?])
}

/// Whether an island is as it lies on the bar: neither open, nor higher because of a message.
fn rests(w: &What, h: f32) -> bool {
    matches!(w, What::Island(_)) && h <= views::bar::PILL_H
}
/// Whether an island throws a shadow.
fn shaded(st: &State, w: &What, h: f32) -> bool {
    !(st.cfg.look.shadows_open && rests(w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_panel_that_opens_covers_no_other_island() {
        let (island, all) = (rect(8.0, 220.0, 44.0, 230.0), rect(8.0, 0.0, 44.0, 1000.0));
        let r = rect(66.0, 100.0, 340.0, 480.0);
        let from = next_to(Edge::Left, island, r);
        assert_eq!(from, rect(66.0, 220.0, 44.0, 230.0));
        assert!(from.x >= all.right());
        // The same on the other side of the screen.
        let r = rect(1500.0, 100.0, 340.0, 480.0);
        assert_eq!(next_to(Edge::Right, rect(1868.0, 220.0, 44.0, 230.0), r), rect(1796.0, 220.0, 44.0, 230.0));
    }
    #[test]
    fn every_panel_comes_out_of_an_island_of_an_upright_bar() {
        use smooth_core::config::Island as I;
        let mut st = crate::ui::tests::state();
        st.cfg.bar.edge = Edge::Left;
        st.cfg.bar.stats_together = true;
        for i in [I::Disk, I::Memory, I::Gpu] {
            st.cfg.bar.put(i, Some(smooth_core::config::Zone::Left));
        }
        let stats = st.stats_on(0);
        assert!(stats.len() > 1);
        let place = |y: f32, h: f32| rect(6.0, y, 40.0, h);
        let all = [(I::Status, place(10.0, 200.0)), (stats[0], place(220.0, 200.0)), (I::Apps, place(430.0, 300.0)), (I::Pill, place(800.0, 60.0))];
        let from = |w: What, along: f32| comes_out_of(&st, 0, &w, along, &all);
        // All that share an island, not only the first of them, with the pointer or with a key.
        for i in &stats {
            assert_eq!(from(What::Widget(*i), 350.0), Some(stats[0]), "{i:?}");
            assert_eq!(from(What::Widget(*i), 0.0), Some(stats[0]), "{i:?}");
        }
        assert_eq!(from(What::Start, 440.0), Some(I::Apps));
        assert_eq!(from(What::Weather, 0.0), Some(I::Status));
        // The brief opens from the clock as well as from the pill.
        assert_eq!((from(What::Home, 180.0), from(What::Home, 0.0)), (Some(I::Status), Some(I::Pill)));
        assert_eq!(from(What::Settings(crate::state::Page::Look), 100.0), None);
    }
    #[test]
    fn a_panel_comes_from_the_side_its_button_is_on() {
        use smooth_core::config::Island;
        // From the first button of the time island to the last one, even if all were opened from its middle.
        let order = [What::Weather, What::Quick(Quick::Main), What::Quick(Quick::Sound), What::Calendar];
        for (i, a) in order.iter().enumerate() {
            for (k, b) in order.iter().enumerate() {
                assert_eq!(beside(a, b, 80.0, 80.0), (k as f32 - i as f32).signum() * (i != k) as u8 as f32, "{a:?} to {b:?}");
            }
        }
        // Between two islands it is where they are.
        assert_eq!(beside(&What::Weather, &What::Widget(Island::Gpu), 80.0, 300.0), 1.0);
        assert_eq!(beside(&What::Home, &What::Calendar, 900.0, 80.0), -1.0);
    }
    #[test]
    fn panels_of_one_island_come_from_their_side() {
        let (pill, apps) = ((Island::Pill, rect(100.0, 0.0, 50.0, 46.0)), (Island::Apps, rect(300.0, 0.0, 50.0, 46.0)));
        for (places, start) in [(vec![pill, apps], 1.0), (vec![(Island::Pill, apps.1), (Island::Apps, pill.1)], -1.0), (vec![pill], 1.0)] {
            assert_eq!(comes_from(&What::Home, &What::Start, Island::Pill, &[], &places), start);
            assert_eq!(comes_from(&What::Start, &What::Home, Island::Pill, &[], &places), -start);
        }
        // The buttons lie in this order, and so do their panels.
        let row = [What::Weather, What::Quick(Quick::Main), What::Quick(Quick::Wifi), What::Quick(Quick::Sound), What::Quick(Quick::Power), What::Calendar];
        for (i, a) in row.iter().enumerate() {
            for b in &row[i + 1..] {
                assert_eq!((comes_from(a, b, Island::Status, &[], &[]), comes_from(b, a, Island::Status, &[], &[])), (1.0, -1.0), "{a:?} {b:?}");
            }
        }
    }
    #[test]
    fn an_icon_has_a_place_on_the_desktop() {
        let icon = rect(300.0, 20.0, 24.0, 24.0);
        assert_eq!(pixels(icon, 1.25, (-1920, 120)), Some([-1545, 145, -1515, 175]));
        assert_eq!(pixels(icon, 1.5, (0, -1080)), Some([450, -1050, 486, -1014]));
        assert_eq!(pixels(icon, 1.0, (32700, 0)), None, "never at the other end of the desktop");
    }
    #[test]
    fn a_lost_strip_is_asked_for_a_few_times_only() {
        let mut tries = 0;
        assert!(!ask_again(&mut tries, false));
        let asked = (0..600).filter(|_| ask_again(&mut tries, true)).count();
        assert_eq!(asked, STRIP_TRIES as usize);
        // It is back, so the next loss is a new one.
        assert!(!ask_again(&mut tries, false));
        assert!(ask_again(&mut tries, true));
    }
    #[test]
    fn the_buttons_of_a_window_follow_the_scaling_of_its_screen() {
        assert_eq!([1.0, 1.25, 1.5, 2.0].map(|k| buttons(Edge::Top, k, 3840)), [138, 173, 207, 276]);
        assert_eq!(buttons(Edge::Top, 2.0, 200), 200);
        assert_eq!(buttons(Edge::Right, 1.5, 2160), 72, "an upright bar only leaves their height");
    }
    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        // Another refresh arrives before the reveal deadline: keep the original deadline.
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        // Once shown on a healthy device, no extra timer is armed.
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        // Switching to another app reschedules for the new target.
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        // If the preview device is lost (`shown == false`), a refresh schedules recovery immediately.
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    #[test]
    fn everything_takes_on_another_size_where_it_is() {
        let easel = crate::ui::tests::Easel::new();
        // Another test may have done it already.
        let _ = win::register();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        // Beside all screens, and out of sight there too.
        let m = Monitor { id: 7, name: String::new(), x: -30000, y: -30000, w: 1920, h: 1080, scale: 1.0, primary: true };
        let gfx = easel.gfx.clone();
        let motion = Motion { style: smooth_motion::Style::Springy, speed: smooth_motion::Speed::Normal, reduced: false };
        let what = What::Settings(crate::state::Page::General);
        let shown = Shown { panel: Some(Panel { what, monitor: 7, from: Rect::default(), at: None }), ..Default::default() };
        let mut o = Overlay::new(&gfx, &st, &m, true, true).unwrap();
        o.refresh(&st, motion, &shown, crate::views::topic::ALL).unwrap();
        let islands = o.bar.len();
        let one = o.size_slider().expect("the slider is there");
        for size in [70.0, 150.0, 95.0, 100.0] {
            st.cfg.general.size = size;
            o.rescale(&st).unwrap();
            o.restyle(&st, motion, false, None, None).unwrap();
            o.refresh(&st, motion, &shown, crate::views::topic::ALL).unwrap();
            let k = size / 100.0;
            let at = o.size_slider().expect("and stays there");
            assert!((at.w - one.w).abs() < 1.0 && (o.ctx.w * k - 1920.0).abs() < 0.5, "{at:?}");
            // It can be brought back to where the pointer is, in pixels. Up and down there may be no room for that.
            let here = o.move_settings(&st, motion, st.settings_at);
            let by = (one.cx() / k - at.cx(), one.cy() / k - at.cy());
            st.settings_at = o.move_settings(&st, motion, (here.0 + by.0, here.1 + by.1));
            let now = o.size_slider().unwrap();
            assert!((now.cx() * k - one.cx()).abs() < 2.0, "{size}: {:?} {one:?}", px(now, k));
            assert_eq!(o.bar.len(), islands);
            for (i, s) in &o.bar {
                let g = s.glass.target().rect;
                assert!((g.w - s.rect.w * k).abs() < 1.5 && g.bottom() <= 1080.0, "{i:?} at {size}: {g:?}");
            }
        }
    }
    #[test]
    fn covers_only_move_while_one_is_dragged() {
        let easel = crate::ui::tests::Easel::new();
        // Another test may have done it already.
        let _ = win::register();
        let mut st = crate::ui::tests::state();
        st.steam.exe = "steam.exe".into();
        for i in 0..24 {
            let b = smooth_compose::Bitmap::new(600, 900, vec![200; 600 * 900 * 4]);
            st.icons.borrow_mut().insert(format!("{}{i}", crate::icons::COVER), Some(b));
            st.steam.games.push(smooth_core::steam::Game { id: i.to_string(), name: format!("Game {i:02}"), installed: true, ..Default::default() });
        }
        st.cfg.steam.order = (0..24).map(|i| i.to_string()).collect();
        let m = Monitor { id: 7, name: String::new(), x: -30000, y: -30000, w: 1920, h: 1080, scale: 1.0, primary: true };
        let gfx = easel.gfx.clone();
        let motion = Motion { style: smooth_motion::Style::Springy, speed: smooth_motion::Speed::Normal, reduced: false };
        let shown = Shown { panel: Some(Panel { what: What::Widget(Island::Steam), monitor: 7, from: Rect::default(), at: None }), ..Default::default() };
        let mut o = Overlay::new(&gfx, &st, &m, true, true).unwrap();
        o.refresh(&st, motion, &shown, crate::views::topic::ALL).unwrap();
        let slot = [Slot::Pop, Slot::Bar(Island::Steam)].into_iter().find(|s| o.surface(*s).is_some_and(|f| f.page.list_area().is_some())).expect("the list is there");
        let tiles = |o: &mut Overlay| o.surface(slot).unwrap().page.tiles();
        assert!(tiles(&mut o).is_empty(), "at rest the list is one picture");
        st.lifted = Some(("0".into(), 200.0, 200.0));
        o.refresh(&st, motion, &shown, crate::views::topic::STEAM).unwrap();
        let before = tiles(&mut o);
        assert!(before.len() >= 14 && !before.contains_key("0"), "{}", before.len());
        // Where it would go is only shown.
        st.lifted_to = Some((9, 9, true));
        o.refresh(&st, motion, &shown, crate::views::topic::STEAM).unwrap();
        assert!(tiles(&mut o) == before, "the others stay where they are");
        st.lifted_to = None;
        let mut times = vec![];
        for to in 1..5 {
            smooth_core::layout::move_item(&mut st.cfg.steam.order, to - 1, to);
            let t = std::time::Instant::now();
            o.refresh(&st, motion, &shown, crate::views::topic::STEAM).unwrap();
            times.push(t.elapsed().as_micros() as f32 / 1000.0);
        }
        println!("a swap takes {times:?} ms");
        let after = tiles(&mut o);
        for (k, (picture, r)) in &before {
            let (now, to) = &after[k];
            assert!(picture == now, "{k} was painted again");
            assert_eq!(r != to, k.is_empty() || (1..5).any(|i| i.to_string() == *k), "{k}");
        }
        // Down a row the others wrap, with the same pictures.
        let was = tiles(&mut o);
        smooth_core::layout::move_item(&mut st.cfg.steam.order, 4, 12);
        o.refresh(&st, motion, &shown, crate::views::topic::STEAM).unwrap();
        let wrapped = tiles(&mut o);
        assert!(was.iter().all(|(k, v)| wrapped[k].0 == v.0) && was.iter().any(|(k, v)| !k.is_empty() && wrapped[k].1.y != v.1.y));
        smooth_core::layout::move_item(&mut st.cfg.steam.order, 12, 4);
        o.refresh(&st, motion, &shown, crate::views::topic::STEAM).unwrap();
        // Another one is taken before the first has landed.
        st.lifted = Some(("5".into(), 200.0, 200.0));
        o.refresh(&st, motion, &shown, crate::views::topic::STEAM).unwrap();
        let other = tiles(&mut o);
        assert!(other.contains_key("0") && !other.contains_key("5") && other[""].1 == after["5"].1);
        st.lifted = None;
        o.refresh(&st, motion, &shown, crate::views::topic::STEAM).unwrap();
        assert!(tiles(&mut o).is_empty());
    }
    #[test]
    fn what_measures_the_computer_shares_an_island() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let row = [Island::Gpu, Island::Memory, Island::Cpu];
        st.cfg.bar.order = vec![Island::Gpu, Island::Pill, Island::Memory, Island::Cpu, Island::Ai];
        st.cfg.bar.stats_together = false;
        let from = |st: &State, i| grows_from(st, &Panel { what: What::Widget(i), monitor: 0, from: Rect::default(), at: None });
        assert_eq!(row.map(|i| from(&st, i)), row.map(Some), "each has its own");
        st.cfg.bar.stats_together = true;
        assert_eq!(st.stats_on(0), row);
        assert_eq!(row.map(|i| from(&st, i)), [Some(Island::Gpu); 3]);
        assert_eq!(row.map(|i| st.on_screen(i, 0)), [true, false, false]);
        assert_eq!(from(&st, Island::Ai), Some(Island::Ai));
        let side = |a, b| comes_from(&What::Widget(a), &What::Widget(b), Island::Gpu, &row, &[]);
        assert_eq!((side(Island::Gpu, Island::Cpu), side(Island::Cpu, Island::Memory)), (1.0, -1.0));
        // Another screen may show fewer of them, and one alone looks as always.
        (st.main, st.cfg.bar.main_only) = (1, vec![Island::Gpu]);
        assert_eq!((from(&st, Island::Cpu), st.on_screen(Island::Gpu, 0)), (Some(Island::Memory), false));
        st.cfg.bar.main_only.push(Island::Cpu);
        assert_eq!((st.stats_on(0), from(&st, Island::Memory)), (vec![], Some(Island::Memory)));
    }
    #[test]
    fn shadows_can_wait_until_something_is_open() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let (pill, low, high) = (What::Island(Island::Pill), views::bar::PILL_H, views::bar::PILL_H + 40.0);
        let all = |st: &State| [shaded(st, &pill, low), shaded(st, &pill, high), shaded(st, &What::Home, 300.0)];
        assert_eq!(all(&st), [true; 3]);
        st.cfg.look.shadows_open = true;
        assert_eq!(all(&st), [false, true, true], "a pill at rest, one with a message, an open one");
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let open = |what| Panel { what, monitor: 0, from: Rect::default(), at: None };
        // In one pill, their panels would all grow out of that.
        st.cfg.bar.stats_together = false;
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            st.cfg.search.start_at = StartAt::Button;
            assert_eq!(grows_from(&st, &open(What::Start)), None, "it is above its button");
            assert_eq!((floats(&st, &What::Home), floats(&st, &What::Menu(Menu::Bar))), (floating, false));
            st.cfg.search.start_at = StartAt::Pill;
            for what in [What::Start, What::Home, What::Player, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &open(what.clone())), (!floating).then_some(Island::Pill));
            }
            for what in [What::Quick(Quick::Main), What::Weather, What::Calendar] {
                assert_eq!(grows_from(&st, &open(what.clone())), (!floating).then_some(Island::Status));
            }
            assert_eq!(grows_from(&st, &open(What::Widget(Island::Github))), (!floating).then_some(Island::Github));
            // The brief also opens where it was clicked.
            let there = Panel { at: Some(Island::Status), ..open(What::Home) };
            assert_eq!(grows_from(&st, &there), (!floating).then_some(Island::Status));
            // These belong to icons, which have to stay in sight.
            for what in [What::Widget(Island::Apps), What::Windows("a".into())] {
                assert_eq!(grows_from(&st, &open(what.clone())), None);
            }
            for i in [Island::Memory, Island::Cpu, Island::Disk, Island::Network, Island::Ai, Island::ScreenTime, Island::Wallpaper] {
                assert_eq!(grows_from(&st, &open(What::Widget(i))), (!floating).then_some(i), "{i:?}");
            }
        }
        // An upright bar is too narrow to grow into a panel.
        for edge in [Edge::Left, Edge::Right] {
            st.cfg.bar.edge = edge;
            assert_eq!([What::Home, What::Quick(Quick::Main), What::Widget(Island::Cpu)].map(|w| grows_from(&st, &Panel { what: w, monitor: 0, from: Rect::default(), at: None })), [None; 3]);
        }
    }
    #[test]
    fn a_floating_home_panel_lies_in_the_middle_of_the_screen() {
        let sh = Gfx::fonts().unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.floating_panels = true;
        let ctx = Ctx { apps: 4, monitor: 0, w: 1920.0, h: 1080.0 };
        let from = rect(200.0, 1040.0, 120.0, 40.0);
        let r = place_of(&st, &sh, ctx, &Panel { what: What::Home, monitor: 0, from, at: None }, None);
        assert!((r.x + r.w / 2.0 - ctx.w / 2.0).abs() <= 1.0, "{r:?}");
    }
    #[test]
    fn a_pill_never_lies_on_what_is_open_beside_an_upright_bar() {
        let sh = Gfx::fonts().unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        for (edge, w, h) in [(Edge::Left, 1920.0, 1080.0), (Edge::Right, 1920.0, 1080.0), (Edge::Left, 1366.0, 768.0), (Edge::Right, 1080.0, 1920.0)] {
            let mut st = State::new(Default::default(), look);
            let mut ctx = Ctx { apps: 0, monitor: 0, w, h };
            st.cfg.bar.edge = edge;
            st.volume_until = Some(Instant::now() + Duration::from_secs(60));
            let place = |all: &[(Island, Rect)], i: Island| all.iter().find(|p| p.0 == i).map(|p| p.1).unwrap();
            let free = arrange(&st, &sh, &mut ctx, None, None);
            assert!(st.pill_lies(0) && place(&free, Island::Pill).w > views::bar::PILL_H, "it has room");
            for (what, i) in [(What::Home, Island::Pill), (What::Start, Island::Pill), (What::Quick(Quick::Main), Island::Status), (What::Weather, Island::Status)] {
                let open = Panel { what, monitor: 0, from: place(&free, i), at: None };
                let now = arrange(&st, &sh, &mut ctx, Some(&open), None);
                let (a, b) = (place_of(&st, &sh, ctx, &Panel { from: layout::anchored(&open.what, open.from, &now), ..open.clone() }, None), place(&now, Island::Pill));
                assert!(a.x >= b.right() || b.x >= a.right() || a.y >= b.bottom() || b.y >= a.bottom(), "{edge:?} {w}x{h} {:?}: {a:?} {b:?}", open.what);
                // The others do not care what it says.
                assert!(now.iter().zip(&free).all(|(n, f)| n.0 == Island::Pill || n == f));
            }
            // It says everything again when that is closed.
            assert_eq!(arrange(&st, &sh, &mut ctx, None, None), free);
        }
    }
    #[test]
    fn start_opens_where_it_is_told_to() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for (floating, edge) in [(false, Edge::Bottom), (true, Edge::Bottom), (true, Edge::Left)] {
            (st.cfg.bar.floating_panels, st.cfg.bar.edge) = (floating && !edge.upright(), edge);
            for at in [StartAt::Pill, StartAt::Middle, StartAt::Button] {
                st.cfg.search.start_at = at;
                assert_eq!(floats(&st, &What::Start), floating || at != StartAt::Pill);
                assert_eq!(floats(&st, &What::Home), floating, "the others do not care");
            }
        }
    }
    #[test]
    fn centered_start_resize_keeps_its_top_center_anchored() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let grow = (0.0, 1.0);
        st.cfg.search.start_at = StartAt::Middle;
        let anchor = popover_anchor(&st, &What::Start, grow);
        assert_eq!(anchor, (0.5, 0.0));
        assert_eq!(popover_anchor(&st, &What::Home, grow), grow, "other panels keep their anchor");

        let (small, large) = (rect(100.0, 60.0, 640.0, 400.0), rect(20.0, 60.0, 800.0, 560.0));
        let point = |r: Rect| (r.x + r.w * anchor.0, r.y + r.h * anchor.1);
        assert_eq!(point(small), point(large), "resizing preserves the top-center anchor point");
        assert_ne!(small.h, large.h);

        st.cfg.search.start_at = StartAt::Button;
        assert_eq!(popover_anchor(&st, &What::Start, grow), grow, "Start elsewhere keeps its anchor");
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
