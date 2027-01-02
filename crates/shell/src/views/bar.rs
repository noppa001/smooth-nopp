//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::parts::Growth;
use smooth_compose::Align;
use smooth_core::agents::{Maker, Phase};
use smooth_core::battery::{self, Peripheral};
use smooth_core::bluetooth::{rings, DeviceKind};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, AtRest, Count, CpuShows, DateShows, Desks, Detail, DiskShows, Edge, Graph, Island, Level, Marks, Percentage, Ring, Several, Showing, StartButton, Status, Symbol};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{comma, pair, plural, span, tr};
use smooth_core::stash::StashKind;
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;
use smooth_platform::tray::Pace;

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// Between the edge of an island and what is round in it, on every side: highlights and covers.
const EDGE: f32 = 4.0;
/// The sprite of the mark, among those of the apps, and the picture for it among the chosen ones.
pub const START: &str = "start:";
pub const BIN: &str = "shell:RecycleBinFolder";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
/// The most room for words of one's own.
const WORDS_W: f32 = 320.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Between an app icon and the highlight around it.
pub const HUG: f32 = 3.0;
/// Between the highlight of an app icon and the edge of the screen's side of the island.
fn below(st: &State) -> f32 {
    (H / 2.0 + 1.0 - st.cfg.bar.icon_size / 2.0 - HUG).max(2.0)
}
/// How much all app icons grow while the pointer is over their island. The one under it adds the rest of what is chosen.
const ALL: f32 = 0.15;
fn all(st: &State) -> f32 {
    ALL.min(st.cfg.bar.growth - 1.0)
}
/// How far from the pointer that begins: the neighbour gets about half of it, the next one a sixth.
const REACH: f32 = 130.0;
/// Large icons grow less, or two of them would overlap. They are closest with the pointer between them.
fn more(st: &State) -> f32 {
    let between = Growth { all: 0.0, more: 1.0, reach: REACH, shift: (0.0, 0.0) }.of(SLOT / 2.0);
    let most = st.cfg.bar.growth - 1.0 - all(st);
    ((SLOT / st.cfg.bar.icon_size - 1.0 - all(st)) / between).clamp(0.0, most)
}
/// The size of the highlight around the largest icon.
fn largest(st: &State) -> f32 {
    st.cfg.bar.icon_size * (1.0 + all(st) + more(st)) + HUG * 2.0
}
/// How much higher the island of the apps gets, so that the largest icon has as much room above as below. An upright one
/// gets as much wider.
pub fn swell(st: &State) -> Option<f32> {
    (st.cfg.bar.magnify && st.cfg.bar.swell).then(|| (largest(st) + below(st) * 2.0 - H).max(0.0))
}
/// What happens to the app icons meanwhile, at a scale of `k`. They grow around their middle. When
/// their island does too, the row moves so far into the screen that the largest one keeps its distance to the marks at the edge.
pub fn growth(st: &State, k: f32) -> Growth {
    let rise = swell(st).map_or(0.0, |_| st.cfg.bar.icon_size * (all(st) + more(st)) / 2.0);
    Growth { all: all(st), more: more(st), reach: REACH * k, shift: st.cfg.bar.edge.inward(rise * k) }
}
/// What the island of the apps has beside the first and the last of them: again as much as below.
pub fn ends(st: &State) -> f32 {
    match swell(st) {
        Some(_) => (below(st) + (largest(st) - SLOT) / 2.0).max(4.0).round(),
        None => 5.0,
    }
}

/// Lays things out along the bar: from left to right, or `down`. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    /// How far it has got, and how thick the island is.
    x: f32,
    h: f32,
    down: bool,
    /// The panel that is open next to it.
    open: Option<&'u What>,
    /// Where its buttons are, and the only one to draw, if not all of them.
    parts: Vec<Part>,
    only: Option<usize>,
}
/// One of several buttons of an island: where it begins and how wide it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub x: f32,
    pub w: f32,
    /// Whether its panel is open.
    pub open: bool,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    /// An island that runs down is as wide as others are high, so texts have a line each.
    fn new<'u>(ui: Option<&'u mut Ui<'a, 'p>>, sh: &'u Shared, st: &State, ctx: Ctx, i: Island) -> Flow<'u, 'a, 'p> {
        let down = st.cfg.bar.edge.upright() && (i != Island::Pill || !st.pill_lies(ctx.monitor));
        let h = match i {
            Island::Pill if down => PILL_H,
            Island::Pill => pill_height(st, ctx.monitor),
            _ => H,
        };
        Flow { ui, sh, c: st.pal, x: 0.0, h, down, open: None, parts: vec![], only: None }
    }
    /// The same, always from left to right.
    fn lying<'u>(ui: Option<&'u mut Ui<'a, 'p>>, sh: &'u Shared, c: Palette, h: f32) -> Flow<'u, 'a, 'p> {
        Flow { ui, sh, c, x: 0.0, h, down: false, open: None, parts: vec![], only: None }
    }
    fn size(&self) -> (f32, f32) {
        if self.down {
            (self.h, self.x.ceil())
        } else {
            (self.x.ceil(), self.h)
        }
    }
    /// All from there to here, but not the outermost `side` of it.
    fn since(&self, from: f32, side: f32) -> Rect {
        if self.down {
            rect(side, from, self.h - 2.0 * side, self.x - from)
        } else {
            rect(from, side, self.x - from, self.h - 2.0 * side)
        }
    }
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = if self.down { rect(0.0, self.x, self.h, w) } else { rect(self.x, 0.0, w, self.h) };
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        if self.down {
            // Smaller, if it has to be, but with the same height.
            let fit = (self.h - 7.0) / self.wide(s, size, weight).max(self.wide(like, size, weight)).max(1.0);
            return self.add((size * 1.2).ceil(), |ui, r| ui.center(s, r, (size * fit.min(1.0) * 4.0).floor().max(32.0) / 4.0, weight, col));
        }
        let w = self.wide(s, size, weight).max(self.wide(like, size, weight)).ceil() + 1.0;
        let sh = self.sh;
        self.add(w, |ui, r| {
            // Each in the middle of the island, two sizes next to each other could be a pixel apart. What is bigger stands alone.
            let up = if size < 14.0 { sh.baseline(s, size, weight) - sh.baseline("0", 13.0, 400) } else { 0.0 };
            ui.text(s, r.offset(0.0, -up), size, weight, col)
        });
    }
    fn wide(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.sh.measure(s, size, weight, None).0
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
    /// Between a sign and its number. They are closer below each other.
    fn step(&mut self, w: f32) {
        self.x += if self.down { 2.0 } else { w };
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let mut f = Flow::new(None, sh, st, ctx, i);
    island(&mut f, st, ctx, i);
    f.size()
}
/// How much of an upright bar the pill keeps, whatever it says and however large it is for that.
pub fn pill_slot(st: &State, sh: &Shared) -> f32 {
    let mut f = Flow { down: true, ..Flow::lying(None, sh, st.pal, PILL_H) };
    brief(&mut f, st, st.pill_rest());
    f.x.ceil()
}
/// How wide the pill is when it lies, also while it does not.
pub fn pill_width(st: &State, sh: &Shared, ctx: Ctx) -> f32 {
    let mut f = Flow::lying(None, sh, st.pal, PILL_H);
    pill(&mut f, st, ctx);
    f.x.ceil()
}
pub fn pill_height(st: &State, monitor: isize) -> f32 {
    match st.pill(monitor) {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx) = (ui.st, ui.ctx);
    let (sh, upright) = (ui.p.shared(), st.cfg.bar.edge.upright());
    if let Some(whole) = whole(st, i, ctx.monitor).filter(|_| !super::has_buttons(st, ctx.monitor, i)) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, super::radius(st, &What::Island(i), (a.w, a.h)), whole.1);
        let toast = st.toast.as_ref().filter(|_| i == Island::Pill && st.pill(ctx.monitor) == Pill::Toast);
        s.alt = toast.and_then(|t| super::note::about(st, &t.note, t.to == To::Flash)).unwrap_or(Act::Open(What::Menu(Menu::Bar)));
        s.detail = detail(st, i, ctx.monitor);
        s.take = match st.pill(ctx.monitor) {
            Pill::Shot if i == Island::Pill => st.shot.map(|s| s.id),
            Pill::Toast if i == Island::Pill => offered(st),
            _ => None,
        };
        s.tip = match i {
            // A number alone says neither which limit it is nor whether that much is used or left.
            Island::Ai => Some(s.detail.clone()).filter(|d| !d.is_empty()),
            Island::Batteries if !s.detail.is_empty() => Some(s.detail.clone()),
            Island::Batteries | Island::ShowDesktop => Some(s.label.clone()),
            Island::Steam => Some(s.detail.clone()).filter(|d| !d.is_empty()),
            // What was left out, and which number it is.
            i if i.measures() && upright => Some(format!("{} · {}", s.label, s.detail)),
            Island::ScreenTime | Island::Github | Island::Custom if upright => Some([s.label.as_str(), &s.detail].join(" · ").trim_end_matches(" · ").into()),
            Island::Pill if st.pill(ctx.monitor) != Pill::Idle => None,
            Island::Pill if st.cfg.pill.at_rest == AtRest::Dot => Some(s.label.clone()),
            Island::Pill if upright => Some(s.detail.clone()),
            _ => None,
        };
    }
    let whole = ui.out.spots.len();
    island(&mut Flow::new(Some(ui), sh, st, ctx, i), st, ctx, i);
    // The highlights inside are as round as the island around them. Those in the pill stay: some of its buttons have a shape of their own. Those
    // of the apps follow the edge of their island already.
    if !matches!(i, Island::Pill | Island::Apps) {
        for s in &mut ui.out.spots[whole..] {
            s.glow = s.glow.map(|r| r * st.cfg.look.corners / 100.0);
        }
    }
}
/// The buttons of an island that has several, which stay while one of their panels is open.
pub fn buttons(st: &State, sh: &Shared, ctx: Ctx, i: Island, open: Option<&What>) -> Vec<Part> {
    let mut f = Flow { open, ..Flow::lying(None, sh, st.pal, H) };
    island(&mut f, st, ctx, i);
    f.parts
}
/// How far the buttons are from the edge of the panel, in a capsule of their own.
pub const LIFT: f32 = 6.0;
/// What lies behind the buttons while the island is a panel.
pub fn capsule(ui: &mut Ui) {
    let a = ui.p.area();
    ui.p.fill(a, a.h / 2.0, ui.c.card);
}
/// The button of that island a panel belongs to, by what it opens.
pub fn button_of(st: &State, w: &What) -> What {
    match w {
        What::Quick(Quick::Power) if st.battery.is_some() && st.cfg.status.shows(Symbol::Battery) => w.clone(),
        What::Quick(Quick::Sound) if st.cfg.status.shows(Symbol::Sound) => w.clone(),
        What::Quick(Quick::Bluetooth) if st.cfg.status.devices && !rings(&st.net.devices).is_empty() => w.clone(),
        What::Quick(_) => What::Quick(Quick::Main),
        // The brief opens from the same place, where it is set to.
        What::Home => What::Calendar,
        _ => w.clone(),
    }
}
/// The frame around the button whose panel is open. It glides from one to the next.
pub fn marker(ui: &mut Ui, open: &What) {
    let i = super::row_of(ui.st, ui.ctx.monitor, open);
    let on = buttons(ui.st, ui.p.shared(), ui.ctx, i, Some(open)).into_iter().find(|b| b.open);
    ui.out.ring = on.map(|b| (rect(b.x, EDGE, b.w, H - EDGE * 2.0), 16.0));
}
/// Only one of them, in an area of its own.
pub fn button(ui: &mut Ui, open: &What, i: usize) {
    let (st, ctx, c, sh) = (ui.st, ui.ctx, ui.c, ui.p.shared());
    let whose = super::row_of(st, ctx.monitor, open);
    let Some(part) = buttons(st, sh, ctx, whose, None).get(i).copied() else { return };
    island(&mut Flow { x: -part.x, open: Some(open), only: Some(i), ..Flow::lying(Some(ui), sh, c, H) }, st, ctx, whose);
}

/// The meters that need no new picture while what they say stays the same.
pub fn meters(st: &State) -> [(super::topic::Topics, String); 3] {
    use super::topic::*;
    [(MEMORY, Island::Memory), (DISKS, Island::Disk), (TRAFFIC, Island::Network)].map(|(t, i)| (t, detail(st, i, 0)))
}
/// The downloaded file the pill tells about, in the list of what was copied.
pub fn offered(st: &State) -> Option<u64> {
    let To::File(p) = &st.toast.as_ref()?.to else { return None };
    st.stash.items.iter().find(|i| matches!(&i.kind, StashKind::Files(f) if f[..] == [p.clone()])).map(|i| i.id)
}

/// What an island says, in words.
fn detail(st: &State, i: Island, monitor: isize) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => percent(part(s.mem_used, s.mem_total)) + comma() + &bytes(s.mem_used),
        Island::Gpu => percent(s.gpu),
        Island::Cpu => {
            let (cpu, gpu) = cpu_heats(st);
            let mut said = percent(s.cpu);
            if cpu.is_some() {
                said += &(comma().to_string() + &heat(cpu));
            }
            let card = gpu_words(st, gpu);
            if !card.is_empty() {
                said += &(comma().to_string() + &card);
            }
            said
        }
        Island::CpuHeat => heat(s.cpu_heat),
        Island::GpuHeat => heat(s.gpu_heat),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
            // They change too often to be read out.
            DiskShows::Lights => String::new(),
        }),
        Island::Network => format!("{} {}{}{} {}", tr("Download"), speed(st, s.down), comma(), tr("Upload"), speed(st, s.up)),
        Island::Ai => {
            let dual = st.cfg.ai.detail == Detail::Accounts && st.cfg.ai.rings == Ring::Dual;
            let all: Vec<_> = on_bar(st)
                .flat_map(|(p, all)| {
                    // What the two rings stand for, the inner one second.
                    let all = match p.dual(utc(st)).filter(|_| dual) {
                        Some((outer, Some(inner))) => vec![outer, inner],
                        _ => all,
                    };
                    let b = p.balance.as_ref().filter(|_| all.is_empty()).map(|b| pair(&p.name, tr("{} left").replace("{}", &b.text())));
                    all.into_iter().map(|w| pair(format!("{} {}", p.name, super::widgets::window_name(&w)), limit(&st.cfg.ai, w.used))).chain(b)
                })
                .collect();
            all.join(comma())
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Batteries => st
            .device_batteries()
            .iter()
            .map(|d| {
                let mut parts = vec![d.name.as_str()];
                let value = device_battery_text(d);
                if !value.is_empty() {
                    parts.push(&value);
                }
                if d.charging {
                    parts.push("Charging");
                } else if !d.live {
                    parts.push("Last known");
                }
                parts.join(" · ")
            })
            .collect::<Vec<_>>()
            .join(", "),
        Island::Steam => super::steam::detail(st),
        Island::Pill if st.pill(monitor) == Pill::Idle => match &st.weather {
            Some(w) if st.cfg.pill.at_rest == AtRest::Weather => degrees(st, w.temp) + comma() + super::widgets::sky_name(w.sky),
            _ => resting(st),
        },
        _ => String::new(),
    }
}

/// How far an app is, in words.
pub(super) fn far(p: smooth_platform::tray::Progress) -> String {
    match p.pace {
        Pace::Going => smooth_core::i18n::percent(p.percent),
        Pace::Paused => tr("Paused").into(),
        Pace::Failed => "Failed".into(),
    }
}
/// What is left of it, if that can be told.
fn time_left(secs: i64) -> String {
    tr("{} left").replace("{}", &smooth_core::i18n::span(secs))
}
/// How fast a file is being loaded.
fn pulls(st: &State, window: isize, p: smooth_platform::tray::Progress) -> Option<f64> {
    st.file(window).map(|f| f.1).filter(|v| *v > 0.0 && p.pace == Pace::Going)
}
/// How far it is, how fast, and how long it still takes.
pub(super) fn far_and_left(st: &State, window: isize, p: smooth_platform::tray::Progress) -> String {
    let more = [pulls(st, window, p).map(|v| speed(st, v)), st.left(window).map(time_left)];
    std::iter::once(far(p)).chain(more.into_iter().flatten()).collect::<Vec<_>>().join(" · ")
}
pub(super) fn pace_color(c: Palette, p: Pace) -> Color {
    match p {
        Pace::Going => c.accent,
        Pace::Paused => c.warn,
        Pace::Failed => c.bad,
    }
}
/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island, monitor: isize) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill(monitor) {
            Pill::Toast => super::note::whole(st.toast.as_ref()?),
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (pair(&a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                [a, ..] if a.by != Maker::T3 => (a.by.name().into(), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Work => st.work().map(|(w, app, p)| (pair(&st.work_name(w, app), far_and_left(st, w, p)), Act::Toggle(What::Home)))?,
            Pill::Hint => (st.hint.as_ref().map(|h| format!("{} {}", h.what, h.how).trim().into())?, Act::Toggle(What::Home)),
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (pair(tr("Copy"), &st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(if st.cfg.pill.player { What::Player } else { What::Home })),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Gpu => w("GPU"),
        Island::CpuHeat => w("Processor temperature"),
        Island::GpuHeat => w("Graphics card temperature"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Batteries => Some(("Device batteries".to_string(), Act::Toggle(What::Widget(i)))),
        Island::Steam => w("Steam"),
        Island::Custom => Some(("Custom widgets".to_string(), Act::Toggle(What::Widget(i)))),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray | Island::Desktops | Island::Discord => None,
    }
}

/// The AI accounts on the bar, each with the limits that stand for it. One that has none has a balance.
fn on_bar(st: &State) -> impl Iterator<Item = (&Plan, Vec<Window>)> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 == Showing::Bar).map(|(p, _)| {
        let (ai, now) = (&st.cfg.ai, utc(st));
        // With parts of one's own choice the rings stand for the session and the week, if anything does.
        (p, if ai.detail == Detail::Accounts { p.main(ai.number, now).into_iter().collect() } else { p.shown(ai, now) })
    })
}
/// Limits around each other, the first one outside, in this colour until one is nearly used up.
fn limit_rings(ui: &Ui, r: Rect, all: &[Window], radius: f32, width: f32, quiet: Color) {
    for (i, w) in all.iter().enumerate() {
        let (c, v) = (&ui.c, w.used / 100.0);
        let col = if v > 0.8 { load_color(c, v) } else { quiet };
        ui.p.ring(r.cx(), r.cy(), radius - (width + 1.4) * i as f32, width, ui.st.cfg.ai.shown(v), col, load_track(c, v));
    }
}

/// 0–1, also of nothing.
pub fn part(used: u64, total: u64) -> f32 {
    used as f32 / total.max(1) as f32
}
pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
/// The temperatures of the processor and the graphics card, as far as the processor island is to show them and they are known.
fn cpu_heats(st: &State) -> (Option<f32>, Option<f32>) {
    let shows = st.cfg.bar.cpu_shows;
    let s = &st.stats;
    (s.cpu_heat.filter(|_| matches!(shows, CpuShows::Processor | CpuShows::Both)), s.gpu_heat.filter(|_| matches!(shows, CpuShows::Graphics | CpuShows::Both)))
}
/// Whether anything on the processor island is as busy, or as hot, as it waits for.
pub fn cpu_works(st: &State) -> bool {
    let level = Level::Cpu.load(&st.cfg.bar);
    let (cpu, gpu) = cpu_heats(st);
    st.stats.cpu >= level || st.cfg.bar.gpu_load && st.stats.gpu >= level || [cpu, gpu].into_iter().flatten().any(|t| t >= 80.0)
}
/// Whether the processor island has to know how busy the graphics card is.
pub fn wants_gpu(st: &State) -> bool {
    let b = &st.cfg.bar;
    b.gpu_load || b.gpu_percent > 0 && matches!(b.cpu_shows, CpuShows::Graphics | CpuShows::Both)
}
/// Whether the graphics card is as busy, or as hot, as its place on the processor island waits for.
pub fn gpu_works(st: &State) -> bool {
    st.stats.gpu >= Level::Gpu.load(&st.cfg.bar) || cpu_heats(st).1.is_some_and(|t| t >= 80.0)
}
/// It stays a while after the work is done, so that the bar does not keep moving.
pub fn gpu_stays(st: &State) -> bool {
    st.cfg.bar.gpu_percent == 0 || st.gpu_busy.is_some_and(|t| t.elapsed().as_secs() < 10)
}
fn gpu_words(st: &State, t: Option<f32>) -> String {
    let load = st.cfg.bar.gpu_load.then(|| percent(st.stats.gpu));
    let all: Vec<String> = load.into_iter().chain(t.map(|t| heat(Some(t)))).collect();
    if all.is_empty() {
        String::new()
    } else {
        format!("GPU {}", all.join(" "))
    }
}
/// What the processor island adds to the load, for the top of its panel.
pub fn cpu_extra(st: &State) -> String {
    let (cpu, gpu) = cpu_heats(st);
    cpu.map(|t| format!("CPU {}", heat(Some(t)))).into_iter().chain(Some(gpu_words(st, gpu)).filter(|s| !s.is_empty())).collect::<Vec<_>>().join("  ")
}
/// A graphics card seen from the side: bracket, board with a fan, contacts. The fonts of Windows have none.
fn gpu_icon(f: &mut Flow, col: Color) {
    f.add(18.0, |ui, r| {
        let (x, y) = (r.x + 0.5, r.cy());
        ui.p.fill(rect(x, y - 6.0, 1.4, 12.5), 0.7, col);
        ui.p.stroke(rect(x + 2.4, y - 5.0, 14.0, 9.0), 2.0, 1.3, col);
        ui.p.ring(x + 10.6, y - 0.5, 2.3, 1.2, 1.0, col, col);
        ui.p.fill(rect(x + 5.0, y + 4.6, 6.0, 1.6), 0.6, col);
    });
}
/// A small light: dark glass when off, with a glow when on.
fn lamp(f: &mut Flow, l: &smooth_platform::stats::Light) {
    let c = f.c;
    f.add(9.0, |ui, r| {
        if l.lit {
            let col = if l.hot { c.bad } else { c.good };
            ui.p.circle(r.cx(), r.cy(), 6.5, col.alpha(0.25));
            ui.p.circle(r.cx(), r.cy(), 3.6, col);
        } else {
            ui.p.circle(r.cx(), r.cy(), 3.6, c.track);
        }
    });
}
/// The last minute as a small graph, as wide as the settings want it. Half the width shows half the time.
fn graph(f: &mut Flow, st: &State, history: &std::collections::VecDeque<f32>, color: Color) {
    let (gap, w, n) = match st.cfg.bar.graph {
        Graph::Normal => (8.0, 52.0, 30),
        Graph::Small => (6.0, 24.0, 14),
        Graph::Off => return,
    };
    f.gap(gap);
    f.add(w, |ui, r| {
        let mut h: Vec<f32> = history.iter().copied().collect();
        while h.len() < n {
            h.insert(0, 0.0);
        }
        ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - n..], 1.6, color, true);
    });
}
pub fn heat(t: Option<f32>) -> String {
    t.map_or("–".into(), |t| format!("{t:.0} °C"))
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
pub fn words(ai: &Ai) -> &'static str {
    if ai.count == Count::Left {
        tr("{} left")
    } else {
        tr("{} used")
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    words(ai).replace("{}", &percent(ai.shown(used / 100.0)))
}
/// `v`: bytes a second.
pub fn speed(st: &State, v: f64) -> String {
    if !st.cfg.bar.bits {
        return format!("{}{}", bytes(v as u64), tr("/s"));
    }
    // Bits are counted in thousands.
    let v = v * 8.0;
    match v {
        1e9.. => format!("{:.2} Gbps", v / 1e9),
        1e8.. => format!("{:.0} Mbps", v / 1e6),
        1e6.. => format!("{:.1} Mbps", v / 1e6),
        _ => format!("{:.0} Kbps", v / 1e3),
    }
}
fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        // The fog of Windows is a white square.
        Sky::Partly | Sky::Cloudy | Sky::Fog => "☁️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
/// The sky in the middle of `r`. Fog is a cloud with mist below it.
pub fn sky(ui: &Ui, s: Sky, day: bool, r: Rect, size: f32) {
    let c = ui.c;
    let fog = s == Sky::Fog;
    ui.center(sky_glyph(s, day), r.offset(0.0, if fog { -size * 0.16 } else { 0.0 }), size, 400, c.text);
    if fog {
        for (y, w) in [(0.30, 0.96), (0.50, 0.62)] {
            let h = (size * 0.09).max(1.0);
            ui.p.fill(rect(r.cx() - size * w / 2.0, r.cy() + size * y, size * w, h), h / 2.0, c.text.alpha(c.text.a * 0.62));
        }
    }
}
fn in_units(st: &State, t: f32) -> (i32, &'static str) {
    let (t, unit) = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { (t * 1.8 + 32.0, "°F") } else { (t, "°C") };
    (t.round() as i32, unit)
}
pub fn degrees(st: &State, t: f32) -> String {
    format!("{}°", in_units(st, t).0)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
/// What keeps a connection from the internet.
pub fn cut_off(st: &State) -> Option<&'static str> {
    let n = &st.net;
    (!n.online && !n.name.is_empty()).then(|| if n.portal { tr("Sign-in needed") } else { tr("No internet") })
}
pub fn volume_glyph(st: &State) -> char {
    if st.sound.muted {
        g::MUTE
    } else {
        loud(st.sound.volume)
    }
}
pub fn loud(v: f32) -> char {
    match (v * 100.0) as u32 {
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    if b.saver && !b.plugged {
        return g::SAVER[((b.percent as usize + 5) / 10).min(10)];
    }
    battery_level_glyph(b.percent, b.plugged)
}
pub fn battery_level_glyph(percent: u8, powered: bool) -> char {
    let i = (percent as usize + 5) / 10;
    if powered {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

pub(super) fn device_battery_glyph(d: &Peripheral) -> char {
    match d.kind {
        battery::DeviceKind::Mouse => g::MOUSE,
        battery::DeviceKind::Touchpad => g::TOUCHPAD,
        battery::DeviceKind::Headset => g::HEADPHONES,
        battery::DeviceKind::Keyboard => g::KEYBOARD,
        battery::DeviceKind::Gamepad => g::GAMEPAD,
        battery::DeviceKind::Phone => g::PHONE,
        battery::DeviceKind::Speaker => g::SPEAKER,
        battery::DeviceKind::Other => battery_level_glyph(d.percent.unwrap_or(0), false),
    }
}

fn device_battery_text(d: &Peripheral) -> String {
    d.level_label().unwrap_or_else(|| d.detail.clone())
}

/// What stands out about a battery. `rest` is for one that is simply there.
pub fn battery_color(b: &smooth_platform::power::Battery, c: &Palette, rest: Color) -> Color {
    if b.percent <= 10 && !b.plugged {
        c.bad
    } else if b.saver {
        c.warn
    } else if b.charging {
        c.good
    } else {
        rest
    }
}

pub fn device_glyph(k: DeviceKind) -> char {
    match k {
        DeviceKind::Other => g::BLUETOOTH,
        DeviceKind::Headphones => g::HEADPHONES,
        DeviceKind::Speaker => g::SPEAKER,
        DeviceKind::Keyboard => g::KEYBOARD,
        DeviceKind::Mouse => g::MOUSE,
        DeviceKind::Gamepad => g::GAMEPAD,
        DeviceKind::Phone => g::PHONE,
    }
}
/// The battery of a device is nobody's business until it runs out.
pub fn device_color(percent: u8, c: &Palette) -> Color {
    match percent {
        0..=10 => c.bad,
        11..=Status::LOW => c.warn,
        _ => c.dim,
    }
}

/// The symbols that open the quick settings, from left to right.
fn symbols(st: &State) -> Vec<Symbol> {
    let all = [
        (Symbol::Microphone, !st.in_use.microphone.is_empty()),
        (Symbol::Camera, !st.in_use.camera.is_empty()),
        (Symbol::Network, true),
        (Symbol::Sound, true),
        (Symbol::Battery, st.battery.is_some()),
    ];
    all.into_iter().filter(|(s, there)| *there && st.cfg.status.shows(*s)).map(|(s, _)| s).collect()
}
/// Is there always one of them to click on? What is only in use now and then does not count.
pub fn opens_quick(st: &State) -> bool {
    st.cfg.status.shows(Symbol::Network)
}
/// What one of them says, in words.
fn says(st: &State, s: Symbol) -> Option<String> {
    let net = || st.net.name.clone() + &cut_off(st).map_or(String::new(), |why| comma().to_string() + why);
    match s {
        Symbol::Microphone => Some(tr("{} is listening").replace("{}", &st.app_name(st.in_use.microphone.first()?))),
        Symbol::Camera => Some(pair(tr("Camera in use"), st.app_name(st.in_use.camera.first()?))),
        Symbol::Network if st.net.flight => Some([tr("Airplane mode"), &net()].join(" ").trim_end().to_string()),
        Symbol::Network if cut_off(st).is_some() => Some(net()),
        Symbol::Network if st.net.name.is_empty() => Some(tr("Not connected").to_string()),
        Symbol::Network => Some(st.net.name.clone()),
        Symbol::Sound if st.sound.muted => Some(tr("Muted").to_string()),
        Symbol::Sound => Some(format!("{} {}", tr("Volume"), percent(st.sound.volume))),
        Symbol::Battery => st.battery.as_ref().map(|b| smooth_core::i18n::percent(b.percent) + comma() + &super::quick::battery(b)),
        _ => None,
    }
}
/// What they say, in words.
pub fn status(st: &State) -> Vec<String> {
    symbols(st).into_iter().filter_map(|s| says(st, s)).collect()
}

/// The pinned icons, and how many of them a screen has room for. Without the arrow one place is for the number of the others.
fn pinned_tray(st: &State, ctx: Ctx) -> (Vec<usize>, usize) {
    let (pins, slots) = (st.tray_pins(), ((st.cfg.bar.edge.turn((ctx.w, ctx.h)).0 * 0.18 / 32.0) as usize).max(2));
    let visible = if pins.len() > slots && !st.cfg.bar.tray_arrow { slots - 1 } else { pins.len().min(slots) };
    (pins, visible)
}
/// What is behind the arrow.
pub fn other_tray(st: &State, ctx: Ctx) -> Vec<usize> {
    let (pins, visible) = pinned_tray(st, ctx);
    let mut all = if st.cfg.bar.tray_arrow { st.tray_icons() } else { vec![] };
    all.retain(|i| !pins[..visible].contains(i));
    all
}

/// The edge of the screen the bar is at, for what is painted: in a language that is read from right to left the painter turns
/// both sides around, but an upright bar stays where it is.
fn edge(st: &State) -> Edge {
    match st.cfg.bar.edge {
        Edge::Left if st.rtl => Edge::Right,
        Edge::Right if st.rtl => Edge::Left,
        e => e,
    }
}
/// The middle of a slot, so long along the bar and so deep.
fn cell(slot: Rect, edge: Edge, long: f32, deep: f32) -> Rect {
    let (w, h) = edge.turn((long, deep));
    slot.center(w, h)
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let ((pins, visible), arrow) = (pinned_tray(st, ctx), st.cfg.bar.tray_arrow);
    let others = !other_tray(st, ctx).is_empty();
    if pins.is_empty() && !others {
        return;
    }
    let edge = edge(st);
    f.gap(5.0);
    if others {
        f.add(28.0, |ui, r| {
            let q = cell(r, edge, 28.0, 32.0);
            // To where they open.
            let way = match edge {
                Edge::Bottom => g::UP,
                Edge::Top => g::DOWN,
                Edge::Left => g::RIGHT,
                Edge::Right => g::LEFT,
            };
            ui.p.icon(way, q, 11.0, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Toggle(What::Widget(Island::Tray))).alt = Act::Open(What::Quick(Quick::Tray));
        });
    }
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() && !arrow {
        f.add(36.0, |ui, r| {
            let q = cell(r, edge, 36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Toggle(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

/// What a virtual desktop is called.
pub fn desk_name(st: &State, n: usize) -> String {
    match st.desks.all.get(n).map_or("", |d| &d.name) {
        "" => tr("Desktop {}").replace("{}", &(n + 1).to_string()),
        name => format!("{} · {name}", n + 1),
    }
}
fn desks(f: &mut Flow, st: &State) {
    let (c, edge) = (f.c, st.cfg.bar.edge);
    f.gap(8.0);
    for (n, d) in st.desks.all.iter().enumerate() {
        let on = n == st.desks.shown;
        let w = if st.cfg.bar.desktops == Desks::Numbers || on { 26.0 } else { 18.0 };
        f.add(w, |ui, r| {
            let name = desk_name(st, n);
            let s = ui.spot(cell(r, edge, w, 30.0), &name, 10.0, Act::Desktop(n));
            s.alt = Act::Open(What::Menu(Menu::Desktops));
            s.role = Role::Radio(on);
            s.tip = Some(name);
            if st.cfg.bar.desktops == Desks::Dots {
                let (w, col) = if on { (20.0, c.accent) } else { (7.0, c.faint) };
                // It keeps its identity, so it stretches when it becomes the one that is shown.
                return ui.out.sprites.push(Sprite { key: format!("desk:{}", d.id), r: cell(r, edge, w, 7.0), draw: Drawn::Dot(col), badge: None, magnify: false });
            }
            if on {
                ui.p.fill(r.center(22.0, 22.0), 11.0, c.accent);
            }
            ui.center(&(n + 1).to_string(), r, 12.0, 600, if on { c.on_accent } else { c.dim });
        });
    }
    f.gap(8.0);
}

/// The lights of the drives, each with its letter, or one for all.
fn lamps(f: &mut Flow, st: &State) {
    let c = f.c;
    for l in &st.lights {
        f.gap(8.0);
        lamp(f, l);
        if l.letter == ' ' {
            f.gap(2.0);
        } else {
            f.gap(4.0);
            f.text(&l.letter.to_string(), 12.5, 600, c.dim);
        }
        // An upright bar has no room for it.
        if let Some(v) = l.speed.filter(|_| !f.down) {
            f.gap(4.0);
            // Always in bytes: only connections are sold in bits.
            f.sized(&format!("{}{}", bytes(v as u64), tr("/s")), "88.8 MB/s", 12.5, 400, c.text);
        }
    }
}
/// One of the things that measure the computer, as short as it goes. The rest is in its panel.
fn stat(f: &mut Flow, st: &State, i: Island) {
    let (c, s) = (f.c, &st.stats);
    let part = match i {
        Island::Memory => {
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            v
        }
        Island::Cpu => {
            gauge(f, s.cpu, g::CPU);
            s.cpu
        }
        Island::Gpu => {
            gauge(f, s.gpu, g::SCREEN);
            s.gpu
        }
        Island::Disk => {
            let d = s.disks.first().cloned().unwrap_or_default();
            if st.cfg.bar.disk == DiskShows::Free {
                gauge(f, if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 }, g::DISK);
                f.step(6.0);
                return f.text(&bytes(d.free), 13.0, 600, c.text);
            }
            if st.cfg.bar.disk == DiskShows::Lights {
                f.icon(g::DISK, 15.0, c.dim);
                return lamps(f, st);
            }
            gauge(f, d.busy, g::DISK);
            d.busy
        }
        _ => return traffic(f, st),
    };
    f.step(6.0);
    f.sized(&percent(part), "88%", 13.0, 600, c.text);
}
fn traffic(f: &mut Flow, st: &State) {
    let c = f.c;
    if f.down {
        // The unit has a line of its own.
        for (way, v) in [('↑', st.stats.up), ('↓', st.stats.down)] {
            let says = speed(st, v);
            let (n, unit) = says.rsplit_once(' ').unwrap_or((&says, ""));
            let w = f.wide(n, 12.0, 600).ceil() + 1.0;
            f.gap(if way == '↓' { 4.0 } else { 1.0 });
            f.add(14.0, |ui, r| {
                let mut l = r.center(w + 9.0, r.h);
                ui.text(&way.to_string(), l.cut_left(9.0), 11.0, 600, c.ink);
                ui.text(n, l, 12.0, 600, c.text);
            });
            f.text(unit, 10.0, 400, c.dim);
        }
        return;
    }
    for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
        f.text(&glyph.to_string(), 13.0, 600, c.ink);
        f.gap(4.0);
        f.sized(&speed(st, v), if st.cfg.bar.bits { "888.8 Mbps" } else { "88.8 MB/s" }, 12.5, 400, c.text);
        f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    let stats = st.stats_on(ctx.monitor);
    if stats.first() == Some(&i) {
        f.gap(EDGE);
        for i in stats {
            let Some((label, act)) = whole(st, i, ctx.monitor) else { continue };
            chunk(f, st, &label, detail(st, i, ctx.monitor), None, act, &mut |f| stat(f, st, i));
        }
        return f.gap(EDGE);
    }
    match i {
        Island::Pill if f.down => return brief(f, st, st.pill(ctx.monitor)),
        Island::Pill => return pill(f, st, ctx),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Desktops => return desks(f, st),
        // It is there from the start, but not everybody has Steam.
        Island::Steam if st.steam.exe.is_empty() || st.cfg.steam.only_downloads && st.download.is_none() => return,
        Island::Discord if !st.discord.look.there => return,
        Island::Discord => {
            f.gap(EDGE);
            chunk(f, st, "Discord", super::discord::detail(st), None, Act::Toggle(What::Widget(i)), &mut |f| f.add(22.0, super::discord::counted));
            for (glyph, off, label, act) in super::discord::voice(st).into_iter().flatten() {
                chunk(f, st, label, String::new(), Some(label.into()), act, &mut |f| f.add(18.0, |ui, r| super::discord::sign(ui, glyph, off, r, 15.0, if off { c.bad } else { c.text })));
            }
            return f.gap(EDGE);
        }
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            f.gap(EDGE);
            if let Some(w) = st.weather.as_ref().filter(|_| st.cfg.status.shows(Symbol::Weather)) {
                chunk(f, st, tr("Weather"), degrees(st, w.temp), None, Act::Toggle(What::Weather), &mut |f| {
                    f.add(19.0, |ui, r| sky(ui, w.sky, w.day, r, 14.0));
                    f.step(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            if let Some(l) = st.keyboard.layout() {
                chunk(f, st, tr("Keyboard language"), l.name.clone(), Some(l.name.clone()), Act::Open(What::Menu(Menu::Keyboard)), &mut |f| {
                    // As wide as the widest of them, so that the clock stays where it is.
                    let widest = st.keyboard.layouts.iter().map(|l| l.short.as_str()).max_by(|a, b| f.wide(a, 12.5, 600).total_cmp(&f.wide(b, 12.5, 600)));
                    f.sized(st.keyboard.sign.unwrap_or(&l.short), widest.unwrap_or(""), 12.5, 600, c.dim);
                });
            }
            let rings = if st.cfg.status.devices { rings(&st.net.devices) } else { vec![] };
            if !rings.is_empty() {
                let words: Vec<_> = rings.iter().map(|(d, v)| format!("{} {}", d.name, smooth_core::i18n::percent(*v))).collect();
                chunk(f, st, "Bluetooth", words.join(comma()), Some(words.join(" · ")), Act::Toggle(What::Quick(Quick::Bluetooth)), &mut |f| {
                    for (n, (d, v)) in rings.iter().enumerate() {
                        f.gap(if n > 0 { 7.0 } else { 0.0 });
                        f.add(20.0, |ui, r| {
                            let col = device_color(*v, &c);
                            ui.p.ring(r.cx(), r.cy(), 9.0, 2.0, *v as f32 / 100.0, col, c.track);
                            ui.p.icon(device_glyph(d.kind), r, 9.0, col);
                        });
                    }
                });
            }
            // The sound and the battery have panels of their own.
            let mut shown = symbols(st);
            shown.retain(|s| matches!(s, Symbol::Microphone | Symbol::Camera | Symbol::Network));
            if !shown.is_empty() {
                let words: Vec<_> = shown.iter().filter_map(|s| says(st, *s)).collect();
                chunk(f, st, tr("Quick settings"), words.join(comma()), Some(words.join(" · ")), Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                    for (n, s) in shown.iter().enumerate() {
                        f.gap(if n > 0 { 7.0 } else { 0.0 });
                        match s {
                            Symbol::Microphone => f.icon(g::MIC, 13.0, c.warn),
                            Symbol::Camera => f.icon(g::CAMERA, 13.0, c.good),
                            // Wi-Fi can stay on in airplane mode, and then nothing else would tell.
                            _ if st.net.flight => f.icon(g::AIRPLANE, 15.0, c.text),
                            _ => f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim }),
                        }
                    }
                });
            }
            if st.cfg.status.shows(Symbol::Sound) {
                chunk(f, st, tr("Sound"), percent(st.sound.volume), says(st, Symbol::Sound), Act::Toggle(What::Quick(Quick::Sound)), &mut |f| {
                    f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                });
                // A right click leads there as well, as it does in Windows.
                let here = |s: &&mut Spot| matches!(s.act, Act::Toggle(What::Quick(Quick::Sound)));
                if let Some(s) = f.ui.as_mut().and_then(|ui| ui.out.spots.last_mut()).filter(here) {
                    s.alt = s.act.clone();
                }
            }
            if let Some(b) = st.battery.as_ref().filter(|_| st.cfg.status.shows(Symbol::Battery)) {
                chunk(f, st, tr("Power"), percent(b.percent as f32 / 100.0), says(st, Symbol::Battery), Act::Toggle(What::Quick(Quick::Power)), &mut |f| {
                    f.icon(battery_glyph(b), 17.0, battery_color(b, &c, c.text));
                    let number = match st.cfg.status.battery_percent {
                        Percentage::Always => true,
                        Percentage::Low => b.percent <= Status::LOW && !b.plugged,
                        Percentage::Never => false,
                    };
                    if number {
                        f.step(3.0);
                        f.sized(&smooth_core::i18n::percent(b.percent), &percent(1.0), if f.down { 11.0 } else { 12.5 }, 400, c.dim);
                    }
                });
            }
            // All of a date in numbers is too long for an upright bar.
            let date = st.bar_date(if f.down && st.cfg.status.date != DateShows::Off { DateShows::Day } else { st.cfg.status.date });
            // With everything hidden there would be no island left to click on.
            let clock = st.cfg.status.shows(Symbol::Clock) || date.is_empty() && f.x == EDGE;
            if !clock && date.is_empty() {
                f.gap(EDGE);
                return;
            }
            let long = st.long_date(day) + &st.second(day).map_or(String::new(), |d| format!(" · {}", d.full));
            // The calendar opens from the clock, unless somebody wants all of Home there.
            let (name, opens) = if st.cfg.home.in_place { ("Calendar", What::Calendar) } else { ("Home", What::Home) };
            chunk(f, st, tr(name), format!("{long}{}{}", comma(), st.clock(minutes(st.now))), Some(smooth_core::i18n::capital(&long)), Act::Toggle(opens), &mut |f| {
                let (time, like) = (st.bar_clock(st.now), st.bar_clock(20 * 3600));
                if f.down {
                    return lines(f, if clock { &time } else { "" }, &date);
                }
                if !clock {
                    return f.text(&date, 13.0, 400, c.dim);
                }
                if st.cfg.status.two_lines && !date.is_empty() {
                    let w = f.wide(&date, 11.0, 400).max(f.wide(&time, 12.5, 600)).max(f.wide(&like, 12.5, 600)).ceil() + 1.0;
                    return f.add(w, |ui, r| {
                        ui.center(&time, rect(r.x, r.cy() - 16.0, r.w, 17.0), 12.5, 600, c.text);
                        ui.center(&date, rect(r.x, r.cy() + 1.0, r.w, 14.0), 11.0, 400, c.dim);
                    });
                }
                if !date.is_empty() {
                    f.text(&date, 13.0, 400, c.dim);
                    f.gap(7.0);
                }
                f.sized(&time, &like, 13.5, 600, c.text);
            });
            f.gap(EDGE);
            return;
        }
        _ => {}
    }
    let (before, after) = if f.down { (8.0, 9.0) } else { (10.0, 14.0) };
    f.gap(before);
    if f.down && i.measures() {
        stat(f, st, i);
        return f.gap(after);
    }
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), &percent(1.0), 13.0, 600, c.text);
            f.gap(6.0);
            // As wide as with a digit after the point, which is not always there.
            const GB: u64 = 1 << 30;
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total / GB * GB + GB * 4 / 5), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            let near = if st.cfg.bar.graph == Graph::Normal { 7.0 } else { 5.0 };
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(near);
            f.sized(&percent(v), &percent(1.0), 13.0, 600, c.text);
            let (cpu, gpu) = cpu_heats(st);
            // Quiet until it is hot.
            let warm = |t: f32| if t > 80.0 { load_color(&c, t / 100.0) } else { c.dim };
            if let Some(t) = cpu {
                f.gap(near);
                f.sized(&format!("{t:.0}°"), "88°", 13.0, 600, warm(t));
            }
            let seen = st.gpu_fade.unwrap_or(1.0);
            let shade = |c: Color| c.alpha(c.a * seen);
            if (st.gpu_on || st.gpu_fade.is_some() || st.cfg.bar.gpu_percent == 0) && (st.cfg.bar.gpu_load || gpu.is_some()) {
                f.gap(near + 3.0);
                gpu_icon(f, shade(c.dim));
                if st.cfg.bar.gpu_load {
                    f.gap(near);
                    f.sized(&percent(st.stats.gpu), &percent(1.0), 13.0, 600, shade(c.text));
                }
                if let Some(t) = gpu {
                    f.gap(near);
                    f.sized(&format!("{t:.0}°"), "88°", 13.0, 600, shade(warm(t)));
                }
            }
            graph(f, st, &st.cpu, load_color(&c, v));
        }
        Island::CpuHeat | Island::GpuHeat => {
            let (name, t, h) = if i == Island::CpuHeat { ("CPU", st.stats.cpu_heat, &st.heat[0]) } else { ("GPU", st.stats.gpu_heat, &st.heat[1]) };
            f.text(name, 12.5, 400, c.dim);
            f.gap(if st.cfg.bar.graph == Graph::Normal { 7.0 } else { 5.0 });
            f.sized(&heat(t), "88 °C", 13.0, 600, c.text);
            graph(f, st, h, load_color(&c, t.unwrap_or(0.0) / 100.0));
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), &percent(1.0), 13.0, 600, c.text);
                }
                DiskShows::Lights => {
                    f.icon(g::DISK, 15.0, c.dim);
                    lamps(f, st);
                }
            }
        }
        Island::Network => {
            traffic(f, st);
        }
        Island::Ai => {
            let cfg = &st.cfg.ai;
            let t3_badge = st
                .agents
                .iter()
                .flatten()
                .find_map(|a| {
                    if a.phase.waits() {
                        Some(c.warn)
                    } else if a.phase == smooth_core::agents::Phase::Working {
                        Some(c.ink)
                    } else {
                        None
                    }
                })
                .or_else(|| st.t3_chat.sending.then_some(c.ink));
            if cfg.detail == Detail::Accounts {
                let now = utc(st);
                let mut any = false;
                for (p, windows) in on_bar(st).filter(|(p, w)| !w.is_empty() || p.balance.is_some()) {
                    let v = windows.first().map_or(0.0, |w| w.used / 100.0);
                    f.gap(if any { 12.0 } else { 0.0 });
                    any = true;
                    let mut part = false;
                    match cfg.rings {
                        _ if windows.is_empty() => {}
                        Ring::Single => {
                            f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, cfg.shown(v), load_color(&c, v), load_track(&c, v)));
                            part = true;
                        }
                        Ring::Dual => {
                            let pair = p.dual(now);
                            f.add(24.0, |ui, r| match &pair {
                                Some((outer, Some(inner))) => {
                                    let (vo, vi) = (outer.used / 100.0, inner.used / 100.0);
                                    ui.p.ring(r.cx(), r.cy(), 10.0, 2.4, cfg.shown(vo), load_color(&c, vo), load_track(&c, vo));
                                    let inner_col = if vi > 0.8 { load_color(&c, vi) } else { c.accent.mix(c.text, 0.35) };
                                    ui.p.ring(r.cx(), r.cy(), 5.8, 2.2, cfg.shown(vi), inner_col, load_track(&c, vi));
                                }
                                _ => ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, cfg.shown(v), load_color(&c, v), load_track(&c, v)),
                            });
                            part = true;
                        }
                        Ring::Off => {}
                    }
                    if cfg.logos {
                        if part {
                            f.step(6.0);
                        }
                        f.add(16.0, |ui, r| super::widgets::ai_logo(ui, &p.maker, r.center(16.0, 16.0)));
                        part = true;
                    }
                    if cfg.names && !f.down {
                        if part {
                            f.step(if cfg.logos { 5.0 } else { 7.0 });
                        }
                        f.text(&p.name, 12.5, 400, c.dim);
                        part = true;
                    }
                    if cfg.numbers || windows.is_empty() && !(cfg.logos || cfg.names) {
                        if part {
                            f.step(if cfg.names || cfg.logos { 5.0 } else { 7.0 });
                        }
                        for (i, w) in windows.iter().enumerate() {
                            f.step(if i > 0 { 6.0 } else { 0.0 });
                            f.sized(&percent(cfg.shown(w.used / 100.0)), if i > 0 || windows.len() > 1 { "" } else { "100%" }, 13.0, 600, if i > 0 { c.dim } else { c.text });
                        }
                        if let Some(b) = p.balance.as_ref().filter(|_| windows.is_empty()) {
                            f.text(&b.text(), 13.0, 600, if b.amount > 0.0 { c.text } else { c.bad });
                        }
                    }
                }
                if !any {
                    f.icon(g::BOLT, 14.0, t3_badge.unwrap_or(c.dim));
                    if !f.down {
                        f.gap(7.0);
                        f.text(tr("AI limits"), 12.5, 400, c.dim);
                    }
                }
                return f.gap(if any && !cfg.numbers && !f.down { 12.0 } else { after });
            }
            // Small things, quiet until a limit is nearly used up. The rest is a click away.
            let quiet = matches!(cfg.detail, Detail::Rings | Detail::Apart);
            let marks = matches!(cfg.detail, Detail::Apart | Detail::Marks);
            // The rings, their lines, and the mark in them.
            let (size, width, mark) = match (marks, cfg.both) {
                (true, true) => (29.0, 2.2, 11.0),
                (true, false) => (26.0, 2.3, 13.0),
                (false, both) if quiet || both => (23.5, 2.3, 0.0),
                _ => (20.0, 3.0, 0.0),
            };
            let mut all: Vec<_> = on_bar(st).filter(|(p, w)| !w.is_empty() || p.balance.is_some()).map(|(p, w)| (Some(p), w)).collect();
            if cfg.detail == Detail::Rings && !cfg.both {
                let first: Vec<_> = all.iter().filter_map(|x| x.1.first().cloned()).take(3).collect();
                all.retain(|x| x.1.is_empty());
                if !first.is_empty() {
                    all.insert(0, (None, first));
                }
            }
            if all.is_empty() {
                if f.down {
                    f.add(24.0, |ui, r| ui.p.icon(g::BOLT, r, 15.0, t3_badge.unwrap_or(c.dim)));
                } else {
                    f.icon(g::BOLT, 14.0, t3_badge.unwrap_or(c.dim));
                    f.gap(7.0);
                    f.text(tr("AI limits"), 12.5, 400, c.dim);
                }
            }
            let edge = (f.h - size) / 2.0;
            for (i, (p, windows)) in all.iter().enumerate() {
                let ringed = !windows.is_empty();
                match i {
                    0 if quiet && ringed => f.x = edge,
                    0 => f.gap(if f.down { 3.0 } else { 0.0 }),
                    _ => f.gap(if quiet && ringed { 8.0 } else { 12.0 }),
                }
                let mark = if ringed { mark } else { 16.0 };
                if ringed || marks {
                    f.add(if ringed { size } else { mark }, |ui, r| {
                        limit_rings(ui, r, windows, (size - width) / 2.0, width, if quiet { c.dim } else { c.accent });
                        if let Some(p) = p.filter(|_| marks) {
                            super::marks::draw(ui.p, &p.maker, r.center(mark, mark), c.text);
                        }
                        if let Some(dot) = t3_badge.filter(|_| quiet && i == 0) {
                            ui.p.circle(r.cx() + 10.0, r.cy() - 14.0, 3.6, dot);
                        }
                    });
                }
                let Some(p) = p.filter(|_| !(quiet && ringed)) else { continue };
                f.step(if ringed || marks { 7.0 } else { 0.0 });
                if cfg.detail == Detail::Names && !f.down {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                for (i, w) in windows.iter().enumerate() {
                    f.step(if i > 0 { 6.0 } else { 0.0 });
                    // A limit changes every few minutes, not all the time like a load, so no room is kept for more digits.
                    f.sized(&percent(cfg.shown(w.used / 100.0)), "", 13.0, 600, if i > 0 { c.dim } else { c.text });
                }
                if let Some(b) = p.balance.as_ref().filter(|_| !ringed) {
                    f.text(&b.text(), 13.0, 600, if b.amount > 0.0 { c.text } else { c.bad });
                }
            }
            if quiet && all.last().is_some_and(|x| !x.1.is_empty()) {
                f.x += edge;
                return;
            }
        }
        // The week is a line below the number.
        Island::Github if f.down => {
            let (today, week) = week(st, day);
            f.gap(3.0);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(2.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(4.0);
            f.add(10.0, |ui, r| {
                for (i, level) in week.into_iter().enumerate() {
                    ui.p.fill(rect(r.cx() - 16.5 + 5.0 * i as f32, r.y, 3.0, r.h), 1.5, level_color(&c, level));
                }
            });
            f.gap(4.0);
        }
        Island::Github => {
            let (today, week) = week(st, day);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for (i, level) in week.into_iter().enumerate() {
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i < 6 { 3.0 } else { 0.0 });
            }
        }
        // Only the app used most, and the hours above the minutes.
        Island::ScreenTime if f.down => {
            for (id, _) in st.screen.top(day, 1) {
                f.add(24.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(2.0);
            }
            for part in span(st.screen.total(day)).split(' ') {
                f.text(part, 12.5, 600, c.text);
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Steam => {
            // What Steam downloads right now is told in full; other work of its own is a ring.
            let game = super::steam::playing(st).filter(|_| !st.cfg.steam.only_downloads);
            let load = st.download.as_ref().filter(|p| !p.paused || game.is_none());
            // One name at a time, or the number would seem to belong to the other game.
            let game = game.filter(|_| load.is_none());
            if st.cfg.steam.only_downloads {
                f.icon(if load.is_some_and(|p| p.paused) { g::PAUSE } else { g::DOWNLOAD }, 14.0, c.dim);
            } else {
                f.add(22.0, super::steam::mark);
            }
            if f.down {
                // A name has no room there.
                if let Some(part) = load.map(|p| p.part()).or_else(|| smooth_core::steam::current(&st.steam.games).filter(|_| game.is_none()).map(|c| c.1.part)) {
                    f.gap(2.0);
                    f.sized(&percent(part), &percent(1.0), 13.0, 600, c.text);
                }
                return f.gap(after);
            }
            f.gap(8.0);
            if let Some(g) = game {
                // Some names are as long as the bar.
                let w = (f.sh.measure(&g.name, 13.0, 600, None).0.ceil() + 1.0).min(150.0);
                f.add(w, |ui, r| ui.text(&g.name, r, 13.0, 600, c.text));
            }
            if let Some(p) = load {
                let w = f.sh.measure(&p.name, 12.5, 400, None).0.ceil().min(130.0) + 1.0;
                f.add(w, |ui, r| ui.text(&p.name, r, 12.5, 400, c.dim));
                f.gap(9.0);
                f.add(64.0, |ui, r| {
                    let b = rect(r.x, r.cy() - 2.5, r.w, 5.0);
                    ui.p.fill(b, 2.5, c.track);
                    ui.p.fill(rect(b.x, b.y, (b.w * p.part()).max(5.0), b.h), 2.5, if p.paused { c.faint } else { c.accent });
                });
                f.gap(9.0);
                f.sized(&percent(p.part()), &percent(1.0), 13.0, 600, c.text);
            }
            match smooth_core::steam::current(&st.steam.games).filter(|_| game.is_none()) {
                _ if load.is_some() => {}
                Some((_, l)) => {
                    let col = if l.step == smooth_core::steam::Step::Paused { c.dim } else { c.accent };
                    f.add(18.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 7.5, 2.6, l.part, col, c.track));
                    f.gap(6.0);
                    f.sized(&percent(l.part), &percent(1.0), 13.0, 600, c.text);
                }
                None if game.is_none() => f.text("Steam", 13.0, 600, c.text),
                None => {}
            }
        }
        Island::Custom => {
            f.icon(g::BOLT, 14.0, c.dim);
            if f.down {
                if let Some(r) = st.readings.iter().find(|r| r.ok) {
                    f.gap(2.0);
                    f.text(&r.value, 13.0, 600, c.text);
                }
                return f.gap(after);
            }
            f.gap(8.0);
            match st.readings.iter().find(|r| r.ok) {
                Some(r) => {
                    f.text(&r.name, 12.5, 400, c.dim);
                    f.gap(6.0);
                    f.text(&format!("{}{}", r.value, if r.unit.is_empty() { String::new() } else { format!(" {}", r.unit) }), 13.0, 600, c.text);
                    let more = st.readings.iter().filter(|r| r.ok).count().saturating_sub(1);
                    if more > 0 {
                        f.gap(6.0);
                        f.text(&format!("+{more}"), 12.0, 400, c.faint);
                    }
                }
                None => f.text("Custom widgets", 12.5, 400, c.dim),
            }
        }
        Island::Batteries => {
            f.x = 0.0;
            let devices = st.device_batteries();
            if devices.is_empty() {
                f.add(H, |ui, r| ui.p.icon(g::BATTERY[0], r, 17.0, c.dim));
                return;
            }
            const PAD: f32 = 13.0;
            f.gap(PAD);
            for (i, d) in devices.iter().enumerate() {
                if i > 0 {
                    f.gap(12.0);
                }
                let col = if !d.live {
                    c.dim
                } else if d.percent.is_some_and(|p| p <= 15) && !d.charging {
                    c.bad
                } else {
                    c.text
                };
                f.add(16.0, |ui, r| ui.p.icon(device_battery_glyph(d), r, 16.0, col));
                let level = device_battery_text(d);
                if !level.is_empty() {
                    f.step(4.0);
                    if f.down {
                        f.text(&level, 13.0, 600, col);
                    } else {
                        let w = f.sh.measure(&level, 13.0, 600, None).0.ceil();
                        f.add(w, |ui, r| ui.text(&level, r, 13.0, 600, col));
                    }
                }
                if d.charging {
                    f.gap(2.0);
                    f.add(11.0, |ui, r| ui.p.icon(g::BOLT, r, 11.0, c.ink));
                }
            }
            f.gap(PAD);
            return;
        }
        Island::Wallpaper => {
            f.x = 5.0;
            let down = f.down;
            f.add(if down { 30.0 } else { 74.0 }, |ui, r| {
                let r = if down { r.inset(5.0, 0.0) } else { r.inset(0.0, 5.0) };
                match st.desktops.get(&ctx.monitor) {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// One button of an island that has several, and the panel it opens.
fn chunk(f: &mut Flow, st: &State, label: &str, detail: String, tip: Option<String>, act: Act, draw: &mut dyn FnMut(&mut Flow)) {
    let from = f.x;
    let hidden = if f.only.is_some_and(|i| i != f.parts.len()) { f.ui.take() } else { None };
    let open = matches!((&act, f.open), (Act::Toggle(w), Some(o)) if button_of(st, w) == button_of(st, o));
    // The clickable area goes under what is drawn, so reserve it first.
    let side = if f.down { 7.0 } else { 9.0 };
    f.gap(side);
    draw(f);
    f.gap(side);
    let r = f.since(from, EDGE);
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, label, 16.0, act);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail;
        s.tip = tip;
    }
    f.ui = f.ui.take().or(hidden);
    f.parts.push(Part { x: from, w: r.w, open });
}

/// What was done on GitHub today, and how much on each of the last seven days.
fn week(st: &State, day: Date) -> (u32, [u8; 7]) {
    let on = |d: Date| st.github.iter().find(|x| x.0 == d);
    (on(day).map_or(0, |d| d.2), std::array::from_fn(|i| on(day.add(i as i64 - 6)).map_or(0, |d| d.1)))
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

/// Where the icon of an app goes: a little away from the edge of the screen, where the dots are.
fn place(r: Rect, icon: f32, edge: Edge) -> Rect {
    let (x, y) = edge.inward(1.0);
    rect(r.cx() - icon / 2.0 + x, r.cy() - icon / 2.0 + y, icon, icon)
}
/// The place of a mark that begins there along the bar. Icons grow away from the edge of the screen, so it is on the side
/// of the edge.
fn mark(st: &State, r: Rect, edge: Edge, from: f32, len: f32) -> Rect {
    const THICK: f32 = 2.6;
    let off = (below(st) / 2.0 + 1.7).max(4.2) - THICK;
    match edge {
        Edge::Bottom => rect(from, r.bottom() - off - THICK, len, THICK),
        Edge::Top => rect(from, r.y + off, len, THICK),
        Edge::Left => rect(r.x + off, from, THICK, len),
        Edge::Right => rect(r.right() - off - THICK, from, THICK, len),
    }
}
/// What the icon of a task is about: its app, or one window when each has its own.
pub struct AppButton {
    pub name: String,
    pub act: Act,
    pub menu: Act,
    key: String,
}
pub fn task_button(st: &State, t: &smooth_core::tasks::Task) -> AppButton {
    let id = t.id.clone();
    match st.one(t) {
        Some(w) => AppButton { name: w.title.clone(), act: Act::One(id.clone(), w.hwnd), key: st.icon_of(&id, w.hwnd), menu: Act::Open(What::Menu(Menu::One(id, w.hwnd))) },
        None => AppButton { name: st.app_name(&id), act: Act::App(id.clone()), key: id.clone(), menu: Act::Open(What::Menu(Menu::App(id))) },
    }
}

/// How wide the title next to an icon is, and all of them together. They share what the icons leave of a good part of the
/// screen, and go when that is too little to read.
pub fn titles(st: &State, ctx: Ctx) -> (f32, f32) {
    if !st.cfg.bar.titles || st.cfg.bar.several != Several::Apart || st.cfg.bar.edge.upright() {
        return (0.0, 0.0);
    }
    let all = st.tasks_on(ctx.monitor);
    let n = all.iter().filter(|t| !t.windows.is_empty()).count() as f32;
    let each = ((ctx.w * 0.42 - all.len() as f32 * SLOT) / n.max(1.0)).min(130.0).floor();
    if each < 44.0 {
        (0.0, 0.0)
    } else {
        (each, each * n)
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let (c, edge) = (f.c, edge(st));
    let size = st.cfg.bar.icon_size;
    let place = |r: Rect| place(r, size, edge);
    let hug = |r: Rect| place(r).inset(-HUG, -HUG);
    // The corners of the highlight run along those of the island, which are around the same point.
    let round = (super::radius(st, &What::Island(Island::Apps), (WORDS_W, H + swell(st).unwrap_or(0.0))) - below(st)).max(0.0);
    // They touch, so that there is always one with the highlight.
    let spot = |r: Rect| cell(r, edge, SLOT, 34.0);
    let title = titles(st, ctx).0;
    f.gap(ends(st));
    let tasks = st.tasks_on(ctx.monitor);
    // Without the button there has to be another way to Start, and something else on the island.
    let start = st.cfg.bar.start_button;
    if start != StartButton::Hidden || !st.cfg.general.win_key || tasks.is_empty() {
        f.add(SLOT, |ui, r| {
            let logo = || st.icon(&format!("{}{}", crate::icons::FACE, st.cfg.look.logo)).filter(|_| !st.cfg.look.logo.is_empty());
            let draw = match start {
                StartButton::Squares => Drawn::Squares,
                StartButton::Picture => st.cfg.bar.icons.get(START).and_then(|p| st.icon(p)).map_or(Drawn::Mark, |b| Drawn::Icon(b, 1.0)),
                _ => logo().map_or(Drawn::Mark, |b| Drawn::Icon(b, 1.0)),
            };
            ui.out.sprites.push(Sprite { key: START.into(), r: place(r), draw, badge: None, magnify: true });
            let s = ui.spot(spot(r), tr("Start"), round, Act::Toggle(What::Start));
            s.hug = Some(hug(r));
            s.alt = Act::Open(What::Menu(Menu::System));
            s.pic = Some(START.into());
        });
    }
    let n = tasks.len().min(ctx.apps);
    for (i, t) in tasks[..n].iter().enumerate() {
        let title = if t.windows.is_empty() { 0.0 } else { title };
        f.add(SLOT + title, |ui, all| {
            let r = rect(all.x, all.y, all.w - title, all.h);
            let AppButton { name, act, menu, key } = task_button(st, t);
            let on = t.windows.contains(&st.active);
            let recent = |t: &smooth_core::tasks::Task| t.windows.is_empty() && !t.pinned;
            if recent(t) && (i == 0 || !recent(&tasks[i - 1])) {
                let line = if edge.upright() { rect(all.cx() - 9.0, all.y - 0.5, 18.0, 1.0) } else { rect(all.x - 0.5, all.cy() - 9.0, 1.0, 18.0) };
                ui.p.fill(line, 0.5, c.track);
            }
            if title > 0.0 {
                ui.out.sprites.push(Sprite {
                    key: format!("title:{key}"),
                    r: rect(r.right() - 2.0, r.y, title - 6.0, r.h),
                    draw: Drawn::Label(name.clone(), if on { 600 } else { 400 }, if on { c.text } else { c.dim }),
                    badge: None,
                    magnify: false,
                });
            }
            let alert = st.alert(t);
            let open = if t.windows.is_empty() || key != t.id { String::new() } else { comma().to_string() + &plural(t.windows.len() as u64, "window", "windows") };
            let s = ui.spot(cell(all, edge, SLOT + title, 34.0), &format!("{name}{open}"), round, act);
            // With a title next to it the highlight is around both.
            s.hug = (title == 0.0).then(|| hug(r));
            s.alt = menu;
            let progress = st.progress(t);
            let far = progress.map(|p| smooth_core::i18n::percent(p.percent));
            s.tip = st.cfg.bar.labels.then(|| far.as_ref().map_or(name.clone(), |p| format!("{name} · {p}")));
            s.drag = Some(key.clone());
            s.pic = s.drag.clone();
            let badge = st.badge(t);
            s.detail = match (far, &badge) {
                (Some(p), _) => p,
                (_, Some(Badge::Number(n))) => n.clone(),
                _ if alert => tr("Wants your attention").into(),
                _ => String::new(),
            };
            let draw = match st.app_icon(&t.id) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            let icon = place(r);
            ui.out.sprites.push(Sprite { key: key.clone(), r: icon, draw, badge, magnify: true });
            if alert {
                // It grows with the icon. Those that come later lie below.
                ui.out.sprites.push(Sprite { key: format!("plate:{key}"), r: cell(icon, edge, 36.0, 34.0), draw: Drawn::Plate(c.warn.alpha(0.22), 11.0 * st.cfg.look.corners / 100.0), badge: None, magnify: true });
            }
            if let Some(p) = progress {
                // The dot grows along a line below it, or next to it from the bottom up. It comes first, since each goes
                // beneath the ones before.
                let col = pace_color(c, p.pace);
                let mut line = |key: String, w, col| {
                    let from = if edge.upright() { icon.bottom() - w } else { icon.x };
                    ui.out.sprites.push(Sprite { key, r: mark(st, r, edge, from, w), draw: Drawn::Dot(col), badge: None, magnify: false })
                };
                line(format!("dot:{key}"), (icon.w * p.percent as f32 / 100.0).max(4.0), col);
                line(format!("line:{key}"), icon.w, c.faint.alpha(c.faint.a * 0.6));
            } else if !t.windows.is_empty() && (alert || st.cfg.bar.marks != Marks::None) {
                let lines = st.cfg.bar.marks == Marks::Lines;
                let w = match t.windows.len() {
                    _ if lines => icon.w * if on || alert { 1.0 } else { 0.6 },
                    _ if on || alert => 16.0,
                    1 => 4.0,
                    _ => 9.0,
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{key}"), r: mark(st, r, edge, edge.turn(r.center_point()).0 - w / 2.0, w), draw: Drawn::Dot(col), badge: None, magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.out.sprites.push(Sprite { key: "more:".into(), r: place(r), draw: Drawn::Glyph(g::MORE, if alert { c.warn } else { c.dim }), badge: None, magnify: true });
            ui.spot(spot(r), tr("More apps"), round, Act::Toggle(What::Widget(Island::Apps))).hug = Some(hug(r));
        });
    }
    if st.cfg.bar.recycle_bin {
        f.add(SLOT, |ui, r| {
            ui.out.sprites.push(Sprite { key: "bin:".into(), r: place(r), draw: Drawn::Glyph(g::DELETE, c.dim), badge: None, magnify: true });
            let s = ui.spot(spot(r), tr("Recycle Bin"), round, Act::Url(BIN.into()));
            s.hug = Some(hug(r));
            s.alt = Act::Open(What::Menu(Menu::RecycleBin));
            s.tip = st.cfg.bar.labels.then(|| tr("Recycle Bin").into());
        });
    }
    f.gap(ends(st));
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}{}{name}", comma())
    }
}
/// What the pill says while nothing is going on.
fn resting(st: &State) -> String {
    match st.cfg.pill.at_rest {
        AtRest::Date | AtRest::Weather => smooth_core::i18n::capital(&st.long_date(Date::of(st.now))),
        AtRest::Words if !st.cfg.pill.words.trim().is_empty() => st.cfg.pill.words.trim().into(),
        _ => greeting(st),
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour && st.pal.edge.is_none()).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// How wide a key of the music is.
const KEY: f32 = 34.0;

fn song(ui: &mut Ui, st: &State, t: &smooth_platform::media::Track, r: Rect) {
    let c = ui.c;
    let full = ui.p.measure(&t.title, 13.0, 600);
    let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
    let style = Ui::style(13.0, 600, c.text, Align::Left);
    if full > r.w && st.cfg.look.marquee && st.moves() && !st.saving() {
        ui.out.marquee = Some((title, t.title.clone(), style));
    } else {
        ui.p.text(&t.title, title, style);
    }
    if let Some(a) = artist {
        ui.text(&t.artist, a, 11.5, 400, c.dim);
    }
}

/// How wide the words of a song may be. One width for all of them, or the neighbours would move with every line.
const LYRIC: f32 = 300.0;
/// Whether the pill shows the words of the song.
pub fn singing(st: &State) -> bool {
    st.lyrics.as_ref().is_some_and(|l| !l.is_empty()) && st.music().is_some_and(|t| t.playing)
}
/// Whether the pill keeps room for the words: while they play, and while they are still being fetched. A song without
/// lyrics goes back to its title.
pub fn lyric_room(st: &State) -> bool {
    let waiting = st.cfg.pill.lyrics && st.music().is_some_and(|t| t.playing && t.duration > 0.0) && st.lyrics.is_none();
    singing(st) || waiting
}
fn sung(ui: &mut Ui, st: &State, t: &smooth_platform::media::Track, r: Rect, off: f32) {
    let line = st.line().and_then(|i| Some(st.lyrics.as_ref()?.get(i)?.text.as_str())).filter(|l| !l.is_empty());
    let song = [t.title.as_str(), t.artist.as_str()];
    let (line, below) = match line {
        Some(l) => (l, song.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" – ")),
        None => (song[0], song[1].to_string()),
    };
    // A long line is written smaller before it is cut short.
    let size = [13.5, 12.5, 11.5].into_iter().find(|s| ui.p.measure(line, *s, 600) <= r.w).unwrap_or(11.5);
    let high = if below.is_empty() { r.center(r.w, 22.0) } else { rect(r.x, 5.0, r.w, 20.0) };
    ui.out.verse = Some((high.offset(0.0, off), line.into(), Ui::style(size, 600, ui.c.text, Align::Center)));
    ui.center(&below, rect(r.x, 24.0 + off, r.w, 15.0), 11.0, 400, ui.c.dim);
}
/// The words of the pill on their way up and out, to make room for the keys.
fn words_leave(ui: &mut Ui, st: &State, t: &smooth_platform::media::Track, r: Rect, up: f32) {
    let (c, off) = (ui.c, -up * PILL_H);
    ui.p.clip(rect(r.x - 8.0, 2.0, r.w + 16.0, PILL_H - 4.0));
    ui.p.moving = true;
    if lyric_room(st) {
        sung(ui, st, t, r, off);
        // The line lies on a layer of its own, which would stay behind.
        if let Some((at, line, style)) = ui.out.verse.take() {
            ui.p.text(&line, at, style);
        }
    } else {
        let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
        ui.text(&t.title, title.offset(0.0, off), 13.0, 600, c.text);
        if let Some(a) = artist {
            ui.text(&t.artist, a.offset(0.0, off), 11.5, 400, c.dim);
        }
    }
    ui.p.moving = false;
    ui.p.unclip();
}
/// Where `n` keys begin in a pill, and how far they are apart. They are in the middle of it, or if the cover is in the way of
/// that, in the middle of the `room` beside it. Where there is more of that they are a little further apart.
fn key_row(room: Rect, n: usize) -> (f32, f32) {
    let each = ((room.w - KEY_ROOM) / n as f32).clamp(KEY, KEY * 1.2).floor();
    let all = each * n as f32;
    let middle = (room.right() + 6.0) / 2.0;
    let x = if middle - all / 2.0 >= room.x + KEY_ROOM / 2.0 { middle } else { room.cx() } - all / 2.0;
    (x.round(), each)
}
/// What is kept free beside the keys, half of it on each side.
const KEY_ROOM: f32 = 16.0;
/// The keys of the music, which come up from below.
fn music_keys(ui: &mut Ui, st: &State, t: &smooth_platform::media::Track, room: Rect, k: &crate::state::Keys) {
    use smooth_platform::media::Repeat;
    let (c, tint) = (ui.c, music_color(st));
    // A song runs from left to right in every language.
    let play = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
    let mut keys = vec![(t.can_prev, g::PREV, tr("Previous"), Cmd::Prev, c.text), (true, play.0, play.1, Cmd::Toggle, c.text), (t.can_next, g::NEXT, tr("Next"), Cmd::Next, c.text)];
    let many = t.sources > 1;
    // These two only where there is room for them.
    if t.can_shuffle && t.can_repeat && room.w >= KEY * (5.0 + many as u8 as f32) + KEY_ROOM {
        keys.insert(0, (true, g::SHUFFLE, "Shuffle", Cmd::Shuffle, if t.shuffle { tint } else { c.dim }));
        let (glyph, label) = if t.repeat == Repeat::One { (g::REPEAT_ONE, "Repeat one") } else { (g::REPEAT, "Repeat") };
        keys.push((true, glyph, label, Cmd::Repeat, if t.repeat == Repeat::Off { c.dim } else { tint }));
    }
    if many && room.w >= KEY * (keys.len() + 1) as f32 + KEY_ROOM {
        keys.push((true, g::SWITCH, tr("Another player"), Cmd::Source(t.source.map_or(0, |i| (i + 1) % t.sources)), c.dim));
    }
    if st.rtl {
        keys.reverse();
    }
    let (x, each) = key_row(room, keys.len());
    let off = (1.0 - k.up) * PILL_H;
    let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { Color::WHITE };
    ui.p.clip(room);
    ui.p.moving = k.up < 1.0;
    for (i, (can, glyph, label, cmd, col)) in keys.into_iter().enumerate() {
        let r = rect(x + i as f32 * each, (PILL_H - 32.0) / 2.0, each, 32.0);
        let at = r.offset(0.0, off);
        if cmd == Cmd::Toggle {
            ui.p.circle(at.cx(), at.cy(), 15.0, col);
            ui.p.icon(glyph, at, 13.5, ink);
        } else {
            ui.p.icon(glyph, at, if matches!(cmd, Cmd::Shuffle | Cmd::Repeat) { 13.5 } else { 14.0 }, if can { col } else { c.faint });
        }
        if k.leaves {
            continue;
        }
        if can {
            // The one for another player says which one that is.
            let tip = match cmd {
                Cmd::Source(i) => super::home::player_at(st, i).map_or(label.to_string(), |name| pair(label, name)),
                _ => label.to_string(),
            };
            ui.spot(r, label, 16.0, Act::Media(cmd)).tip = Some(tip);
        } else {
            // It keeps its place, so that the others keep theirs.
            ui.spot(r, label, 0.0, Act::None).glow = None;
        }
    }
    ui.p.moving = false;
    ui.p.unclip();
}
fn pill(f: &mut Flow, st: &State, ctx: Ctx) {
    let now = st.pill(ctx.monitor);
    let level = matches!(now, Pill::Volume | Pill::Light);
    // From an upright bar it comes out over the windows, where nobody has a place to keep.
    let free = level && st.pill_lies(ctx.monitor);
    let wide = if !free && (level || matches!(now, Pill::Keyboard | Pill::Hint)) {
        let mut below = Flow::lying(None, f.sh, f.c, f.h);
        tells(&mut below, st, ctx, st.pill_below(ctx.monitor), 0.0);
        below.x.ceil()
    } else {
        0.0
    };
    let small = level && !free && wide - 46.0 - behind(f) < LINE;
    // Where there was nothing, it has to come out anyway.
    if small && !(st.cfg.pill.at_rest == AtRest::Nothing && st.pill_below(ctx.monitor) == Pill::Idle) {
        let side = (wide - PILL_H).max(0.0) / 2.0;
        f.gap(side);
        brief(f, st, now);
        f.gap(side);
    } else {
        tells(f, st, ctx, now, wide);
    }
}
/// The shortest line that still shows how much. Below that a ring does.
const LINE: f32 = 40.0;
/// What the number behind the line takes.
fn behind(f: &Flow) -> f32 {
    29.0 + f.wide("100%", 13.0, 600).ceil()
}
/// What comes up only for a moment stays as `wide` as what was there, as far as it can, so that the neighbours keep their places.
fn tells(f: &mut Flow, st: &State, ctx: Ctx, what: Pill, wide: f32) {
    let c = f.c;
    match what {
        Pill::Idle => match (st.cfg.pill.at_rest, &st.weather) {
            // As round as it gets.
            (AtRest::Dot, _) => f.add(PILL_H, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent)),
            (AtRest::Weather, Some(w)) => {
                f.gap(16.0);
                f.text(sky_glyph(w.sky, w.day), 16.0, 400, c.text);
                f.gap(8.0);
                f.text(&degrees(st, w.temp), 13.5, 600, c.text);
                f.gap(8.0);
                f.text(super::widgets::sky_name(w.sky), 12.5, 400, c.dim);
                f.gap(18.0);
            }
            _ => {
                let words = resting(st);
                let w = f.sh.measure(&words, 13.5, 600, None).0.ceil() + 1.0;
                f.gap(18.0);
                f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
                f.gap(9.0);
                f.add(w.min(WORDS_W), |ui, r| ui.text(&words, r, 13.5, 600, c.text));
                f.gap(20.0);
            }
        },
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.app_by(a.by) {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None if a.by != Maker::T3 => super::marks::draw(ui.p, a.by.name(), r.center(20.0, 20.0), c.text),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Work => {
            let Some((window, app, p)) = st.work() else { return };
            let col = pace_color(c, p.pace);
            f.add(0.0, |ui, _| {
                // Along the straight part of the edge, as with music.
                let a = ui.p.area();
                let line = rect(a.h / 2.0, a.h - 4.5, a.w - a.h, 2.0);
                ui.p.fill(line, 1.0, c.track);
                ui.p.fill(ui.fixed(rect(line.x, line.y, (line.w * p.percent as f32 / 100.0).max(2.0), line.h), line), 1.0, col);
            });
            f.gap(11.0);
            f.add(26.0, |ui, r| ui.picture(&IconRef::App(app.into()), r.center(26.0, 26.0)));
            f.gap(10.0);
            let name = st.work_name(window, app);
            let w = f.sh.measure(&name, 13.0, 600, None).0.ceil() + 2.0;
            // A narrow screen has no room for the time.
            let left = st.left(window).filter(|_| ctx.w >= 1200.0);
            f.add(w.min(if left.is_some() { 140.0 } else { 180.0 }), |ui, r| ui.text(&name, r, 13.0, 600, c.text));
            f.gap(8.0);
            let like = if p.pace == Pace::Going { smooth_core::i18n::percent(88) } else { far(p) };
            f.sized(&far(p), &like, 13.0, 400, if p.pace == Pace::Going { c.dim } else { col });
            if let Some(v) = pulls(st, window, p).filter(|_| ctx.w >= 1500.0) {
                f.gap(6.0);
                f.sized(&speed(st, v), &speed(st, 88.8e6), 13.0, 400, c.dim);
            }
            if let Some(secs) = left {
                f.gap(6.0);
                // Below an hour it does not move with every minute.
                let like = if secs < 3600 { time_left(58 * 60) } else { String::new() };
                f.sized(&time_left(secs), &like, 13.0, 400, c.dim);
            }
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            if st.cfg.pill.progress && t.duration > 0.0 {
                f.add(0.0, |ui, _| {
                    // Along the straight part of the edge.
                    let a = ui.p.area();
                    let line = rect(a.h / 2.0, a.h - 4.5, a.w - a.h, 2.0);
                    ui.p.fill(line, 1.0, c.track);
                    ui.p.fill(ui.fixed(rect(line.x, line.y, (line.w * (t.now() / t.duration) as f32).max(2.0), line.h), line), 1.0, music_color(st));
                });
            }
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            // With several players there is one more key to be had.
            let shown = w.clamp(if t.sources > 1 { 96.0 } else { 60.0 }, 210.0);
            let keys = st.keys.filter(|k| k.monitor == ctx.monitor && st.cfg.pill.keys);
            let from = f.x;
            // While they are there the pill stays as wide as it was, or they would run away from the pointer with the next song.
            let shown = match keys {
                Some(k) => (k.width - from - 56.0).max(0.0),
                None if lyric_room(st) => LYRIC.min(ctx.w * 0.16),
                None => shown,
            };
            let up = keys.map_or(0.0, |k| k.up);
            f.add(shown, |ui, r| {
                if up <= 0.0 {
                    if lyric_room(st) {
                        sung(ui, st, t, r, 0.0)
                    } else {
                        song(ui, st, t, r)
                    }
                } else if up < 0.99 {
                    words_leave(ui, st, t, r, up);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| {
                let there = (1.0 - up * 1.6).clamp(0.0, 1.0);
                if there > 0.01 {
                    ui.out.wave = Some((r.center(26.0, 20.0), music_color(st).alpha(there)));
                }
            });
            f.gap(16.0);
            if let Some(k) = keys {
                f.x = k.width;
                let room = rect(from - 8.0, 2.0, k.width - from + 2.0, f.h - 4.0);
                if let Some(ui) = &mut f.ui {
                    music_keys(ui, st, t, room, &k);
                }
            }
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let (time, full) = t.shown();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, full, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            let like = if t.counts_up() { time.replace(|c: char| c.is_ascii_digit(), "0") } else { countdown(t.total) };
            f.sized(&time, &like, 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else if t.counts_up() {
                    tr("Stopwatch")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(t @ Toast { note: n, to, .. }) = &st.toast else { return };
            let file = if let To::File(p) = to { Some(p) } else { None };
            f.gap(16.0);
            f.add(32.0, |ui, r| super::note::face(ui, t, r));
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let site = n.source.as_ref().map_or(0.0, |s| (f.sh.measure(s, 11.5, 400, None).0 + 10.0).min(165.0));
            let w = (f.sh.measure(&n.title, 13.5, 600, None).0 + site).max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.headline(if n.title.is_empty() { &n.app } else { &n.title }, n.source.as_deref(), rect(r.x, 11.0, r.w, 20.0), 13.5);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            if let Some(p) = file {
                f.add(30.0, |ui, r| {
                    ui.icon_button(r.center(28.0, 28.0), g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()));
                });
            }
            if let Some((label, name, act, w)) = super::note::extra(f.sh, t) {
                f.add(w, |ui, r| ui.button(r.center(w, 28.0), None, &label, Kind::Normal, act).label = name.into());
                f.gap(6.0);
            }
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            // With the digits that have to be typed.
            let digits = spaced(&k.digits);
            f.add(f.sh.typed(&digits, 16.0, 600, false).ceil() + 1.0, |ui, r| ui.p.typed(&digits, r, 16.0, 600, c.text, false));
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            f.gap(16.0);
            let v = match &st.louder {
                Some((id, v)) => {
                    f.add(18.0, |ui, r| ui.picture(&IconRef::App(id.clone()), r.center(18.0, 18.0)));
                    *v
                }
                None => {
                    f.icon(volume_glyph(st), 16.0, c.text);
                    if st.sound.muted {
                        0.0
                    } else {
                        st.sound.volume
                    }
                }
            };
            f.gap(12.0);
            level(f, v, wide);
        }
        Pill::Light => {
            let Some((v, _)) = st.light else { return };
            f.gap(16.0);
            f.icon(g::SUN, 16.0, c.text);
            f.gap(12.0);
            level(f, v, wide);
        }
        Pill::Keyboard => {
            let Some(l) = st.keyboard.layout() else { return };
            hint(f, g::KEYBOARD, &l.name, "", false, wide);
        }
        Pill::Hint => {
            let Some(Hint { glyph, what, how, turns, .. }) = &st.hint else { return };
            hint(f, *glyph, what, how, *turns, wide);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.ink);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            if let Some(link) = st.call(start) {
                let w = f.sh.measure(tr("Join"), 13.0, 600, None).0.ceil() + 24.0;
                f.gap(10.0);
                f.add(w, |ui, r| {
                    ui.button(r.center(w, 28.0), None, tr("Join"), Kind::Primary, Act::Join(link.clone()));
                });
                f.gap(8.0);
            } else {
                f.gap(18.0);
            }
        }
    }
}

/// The same on an upright bar, where there is room for a sign and a number below it. What only comes for a moment is as
/// round as it gets: the pill lies down for it, unless something is open there.
fn brief(f: &mut Flow, st: &State, what: Pill) {
    let c = f.c;
    let level = |f: &mut Flow, glyph: char, v: f32| {
        f.add(PILL_H, |ui, r| {
            ui.p.ring(r.cx(), r.cy(), 16.0, 2.6, v, c.accent, c.track);
            ui.p.icon(glyph, r, 15.0, c.text);
        })
    };
    let sign = |f: &mut Flow, glyph: char| f.add(PILL_H, |ui, r| ui.p.icon(glyph, r, 17.0, c.dim));
    match what {
        Pill::Idle => match (st.cfg.pill.at_rest, &st.weather) {
            (AtRest::Weather, Some(w)) => {
                f.gap(8.0);
                f.text(sky_glyph(w.sky, w.day), 16.0, 400, c.text);
                f.gap(1.0);
                f.text(&degrees(st, w.temp), 13.5, 600, c.text);
                f.gap(9.0);
            }
            (AtRest::Weather | AtRest::Date, _) => {
                let day = Date::of(st.now);
                f.gap(8.0);
                f.text(smooth_core::i18n::weekday_alone(day.weekday()), 11.0, 400, c.dim);
                f.text(&st.day_number(day), 17.0, 600, c.text);
                f.gap(9.0);
            }
            _ => f.add(PILL_H, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent)),
        },
        Pill::Agents => {
            let list = st.busy_agents();
            let waits = list.first().is_some_and(|a| a.phase.waits());
            f.gap(10.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(3.0);
            f.text(&list.len().to_string(), 13.0, 600, if waits { c.warn } else { c.text });
            f.gap(8.0);
        }
        Pill::Work => {
            let Some((_, app, p)) = st.work() else { return };
            f.gap(10.0);
            f.add(26.0, |ui, r| ui.picture(&IconRef::App(app.into()), r.center(26.0, 26.0)));
            f.gap(3.0);
            f.sized(&smooth_core::i18n::percent(p.percent), "88%", 12.0, 600, if p.pace == Pace::Going { c.text } else { pace_color(c, p.pace) });
            f.gap(8.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            if st.cfg.pill.progress && t.duration > 0.0 {
                f.gap(5.0);
                f.add(2.0, |ui, r| {
                    let r = r.center(26.0, 2.0);
                    ui.p.fill(r, 1.0, c.track);
                    ui.p.fill(ui.fixed(rect(r.x, r.y, (r.w * (t.now() / t.duration) as f32).max(2.0), r.h), r), 1.0, music_color(st));
                });
            }
            f.gap(6.0);
            f.add(18.0, |ui, r| ui.out.wave = Some((r.center(26.0, 18.0), music_color(st))));
            f.gap(9.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let (time, full) = t.shown();
            f.gap(9.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, full, c.accent, c.track);
                ui.p.icon(
                    if t.paused.is_some() {
                        g::PAUSE
                    } else if t.focus {
                        g::FOCUS
                    } else {
                        g::TIMER
                    },
                    r,
                    11.0,
                    c.dim,
                );
            });
            f.gap(2.0);
            f.sized(&time, &time.replace(|c: char| c.is_ascii_digit(), "0"), 12.5, 600, c.text);
            f.gap(9.0);
        }
        Pill::Next(start, _) => {
            let min = (start - st.now + 59) / 60;
            f.gap(10.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(2.0);
            f.text(&if min > 0 { min.to_string() } else { tr("now").to_string() }, 13.0, 600, c.text);
            f.text(if min > 0 { tr("min") } else { "" }, 10.5, 400, c.dim);
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(t) = &st.toast else { return };
            f.add(PILL_H, |ui, r| super::note::face(ui, t, r));
        }
        Pill::Volume => level(f, volume_glyph(st), st.louder.as_ref().map_or(if st.sound.muted { 0.0 } else { st.sound.volume }, |l| l.1)),
        Pill::Light => level(f, g::SUN, st.light.map_or(0.0, |l| l.0)),
        Pill::Keyboard => {
            let l = st.keyboard.layout().map_or("", |l| &l.short);
            f.add(PILL_H, |ui, r| ui.center(l, r, 14.0, 600, c.text));
        }
        Pill::Hint => sign(f, st.hint.as_ref().map_or(g::BELL, |h| h.glyph)),
        Pill::Shot => sign(f, g::CAMERA),
        Pill::Code => sign(f, g::KEY),
    }
}
/// The clock of an upright bar: a line for the hours, the minutes and whatever else belongs to the time, and one for the date.
fn lines(f: &mut Flow, time: &str, date: &str) {
    let c = f.c;
    let numbers = time.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty());
    for (i, n) in numbers.enumerate() {
        // The seconds are not as important.
        if i < 2 {
            f.text(n, 17.0, 600, c.text);
        } else {
            f.text(n, 12.0, 400, c.dim);
        }
    }
    let half: String = time.chars().filter(|c| c.is_alphabetic() || *c == '.').collect();
    for part in [half.as_str(), date].into_iter().filter(|p| !p.is_empty()) {
        f.text(part, 11.0, 400, c.dim);
    }
}

/// What has changed, in the middle of the pill.
fn hint(f: &mut Flow, glyph: char, what: &str, how: &str, turns: bool, wide: f32) {
    let c = f.c;
    let w = f.wide(what, 13.5, 600).min(230.0).ceil() + 1.0;
    let more = if how.is_empty() { 0.0 } else { 9.0 + f.wide(how, 12.5, 400).ceil() };
    let side = ((wide - 63.0 - w - more) / 2.0).max(0.0);
    f.gap(16.0 + side);
    if turns {
        f.add(18.0, |ui, r| ui.turning(r));
    } else {
        f.icon(glyph, 16.0, c.dim);
    }
    f.gap(11.0);
    f.add(w, |ui, r| ui.text(what, r, 13.5, 600, c.text));
    if more > 0.0 {
        f.gap(8.0);
        f.text(how, 12.5, 400, c.dim);
    }
    f.gap(18.0 + side);
}
/// A line that shows how much, and the number.
fn level(f: &mut Flow, v: f32, wide: f32) {
    let c = f.c;
    let room = wide - f.x - behind(f);
    f.add(if room < LINE { 130.0 } else { room }, |ui, r| {
        let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
    });
    f.gap(12.0);
    f.sized(&percent(v), "100%", 13.0, 600, c.text);
    f.gap(16.0);
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = ui.fixed(rect(x, row.y, w, row.h), row);
        ui.plate(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        let ch = ch.to_string();
        ui.p.typed(&ch, r.center(ui.p.shared().typed(&ch, 28.0, 600, false), r.h), 28.0, 600, if k.copied { c.good } else { c.text }, false);
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    fn plain() -> smooth_platform::util::SystemLook {
        smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None }
    }
    #[test]
    fn the_battery_island_includes_every_reading() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1280.0, h: 800.0 };
        let mut devices = vec![Peripheral { name: "Headphones".into(), kind: battery::DeviceKind::Headset, percent: Some(30), live: true, ..Default::default() }];
        st.peripheral_batteries = Some(devices.clone());
        let (one, _) = size(&st, &sh, ctx, Island::Batteries);
        devices.push(Peripheral { name: "Mouse".into(), kind: battery::DeviceKind::Mouse, percent: Some(93), ..Default::default() });
        st.peripheral_batteries = Some(devices);
        let label = detail(&st, Island::Batteries, 0);
        assert!(label.contains("Headphones") && label.contains("Mouse"));
        assert!(size(&st, &sh, ctx, Island::Batteries).0 > one + 20.0);
        assert_ne!(device_battery_glyph(&st.device_batteries()[0]), device_battery_glyph(&st.device_batteries()[1]));
    }

    #[test]
    fn device_battery_text_prefers_level_text_and_keeps_detail_fallback() {
        use super::*;
        let xinput = Peripheral { name: "Xbox".into(), kind: battery::DeviceKind::Gamepad, percent: Some(60), level: "Medium".into(), live: true, ..Default::default() };
        let empty = Peripheral { name: "Xbox".into(), kind: battery::DeviceKind::Gamepad, percent: Some(5), level: "Empty".into(), live: true, ..Default::default() };
        let detail_only = Peripheral { name: "Earbuds".into(), kind: battery::DeviceKind::Headset, detail: "L 40%, R 80%".into(), live: true, ..Default::default() };
        let numeric = Peripheral { name: "Mouse".into(), kind: battery::DeviceKind::Mouse, percent: Some(93), live: true, ..Default::default() };
        assert_eq!(device_battery_text(&xinput), "Medium");
        assert_eq!(device_battery_text(&empty), "Empty");
        assert_eq!(device_battery_text(&detail_only), "L 40%, R 80%");
        assert_eq!(device_battery_text(&numeric), "93%");
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.peripheral_batteries = Some(vec![xinput, detail_only]);
        assert_eq!(detail(&st, Island::Batteries, 0), "Xbox · Medium, Earbuds · L 40%, R 80%");
    }

    #[test]
    fn a_magnified_icon_has_the_same_room_on_every_side() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let up = swell(&st).unwrap();
        let half = largest(&st) / 2.0;
        let beside = ends(&st) + SLOT / 2.0 - half;
        // It grows around its middle, which moves. The island grows away from its edge of the screen.
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            st.cfg.bar.edge = edge;
            assert_eq!(swell(&st), Some(up), "{edge:?}");
            let middle = edge.turn(super::place(rect(0.0, 0.0, H, H), 20.0, edge).center_point()).1 + edge.turn(growth(&st, 1.0).shift).1;
            let (top, bottom) = if matches!(edge, Edge::Bottom | Edge::Right) { (-up, H) } else { (0.0, H + up) };
            let (above, below) = (middle - half - top, bottom - middle - half);
            assert!((below - above).abs() < 0.01 && (below - beside).abs() <= 0.5, "{edge:?}: {above} {below} {beside}");
        }
        for size in 16..=32 {
            st.cfg.bar.icon_size = size as f32;
            assert!(swell(&st).unwrap() >= 0.0 && ends(&st) >= 4.0);
            // Next to each other, also when the pointer is between them.
            let g = growth(&st, 1.0);
            for x in [0.0, 7.0, 14.0, 21.0] {
                let both = st.cfg.bar.icon_size * (2.0 + g.of(x) + g.of(SLOT - x)) / 2.0;
                assert!(both <= SLOT + 0.01, "{size} at {x}: {both}");
            }
        }
        st.cfg.bar.swell = false;
        assert_eq!((swell(&st), ends(&st), growth(&st, 1.0).shift), (None, 5.0, (0.0, 0.0)));
    }
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let st = State::new(Default::default(), plain());
        assert!(matches!(whole(&st, Island::ShowDesktop, 0), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn the_music_pill_keeps_the_lyric_width_while_the_words_are_fetched() {
        use super::*;
        use smooth_core::lyrics::Line;
        use smooth_platform::media::Track;
        let mut st = State::new(Default::default(), plain());
        st.cfg.pill.lyrics = true;
        st.track = Some(Track {
            app: "player".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 180.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            shuffle: false,
            repeat: smooth_platform::media::Repeat::Off,
            can_shuffle: false,
            can_repeat: false,
            source: None,
            sources: 1,
        });
        assert!(!singing(&st) && lyric_room(&st), "waiting for the lyrics keeps the lyric width");
        st.lyrics = Some(vec![Line { at: 1.0, text: "la".into() }].into());
        assert!(singing(&st) && lyric_room(&st));
        st.lyrics = Some(Vec::new().into());
        assert!(!singing(&st) && !lyric_room(&st), "a song without lyrics goes back to its title");
        st.lyrics = None;
        st.track.as_mut().unwrap().playing = false;
        assert!(!singing(&st) && !lyric_room(&st), "a paused song goes back to its title");
    }

    #[test]
    fn highlights_are_as_round_as_the_island() {
        use super::*;
        let easel = crate::ui::tests::Easel::new();
        let mut st = State::new(Default::default(), plain());
        st.cfg.bar.recycle_bin = true;
        let ctx = crate::ui::tests::screen(1080.0);
        let mut glows = |i, corners| {
            st.cfg.look.corners = corners;
            let out = easel.draw(&st, ctx, (400.0, H), |ui| draw(ui, i));
            out.spots.iter().filter_map(|s| s.glow).collect::<Vec<_>>()
        };
        // The pill is one button, the others hold several.
        for i in [Island::Pill, Island::Apps, Island::Status] {
            let full = glows(i, 100.0);
            assert!(!full.is_empty() && full.iter().all(|r| *r > 0.0), "{i:?} {full:?}");
            let half = glows(i, 50.0);
            if i == Island::Apps {
                // As far from the edge as they are, they are less round than half.
                assert!(half.iter().zip(&full).all(|(h, f)| *h > 2.5 && *h < f * 0.5), "{half:?} {full:?}");
            } else {
                assert_eq!(half, full.iter().map(|r| r * 0.5).collect::<Vec<_>>(), "{i:?}");
            }
            assert!(glows(i, 0.0).iter().all(|r| *r == 0.0), "{i:?}");
        }
    }

    #[test]
    fn the_pill_keeps_its_width_while_the_volume_is_turned() {
        use super::*;
        use smooth_core::feeds::{Sky, Weather};
        let gfx = smooth_compose::Gfx::fonts().unwrap();
        let mut st = State::new(Default::default(), plain());
        let wide = |st: &State| size(st, &gfx, crate::ui::tests::screen(1080.0), Island::Pill).0;
        let soon = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
        let check = |st: &mut State, what: &str| {
            let rest = wide(st);
            st.volume_until = soon;
            assert_eq!(wide(st), rest, "volume over {what}");
            (st.volume_until, st.light) = (None, soon.map(|t| (0.4, t)));
            assert_eq!(wide(st), rest, "brightness over {what}");
            st.light = None;
        };
        for rest in [AtRest::Greeting, AtRest::Date, AtRest::Dot] {
            st.cfg.pill.at_rest = rest;
            check(&mut st, &format!("{rest:?}"));
        }
        st.cfg.pill.at_rest = AtRest::Weather;
        for sky in [Sky::Fog, Sky::Clear, Sky::Partly] {
            st.weather = Some(Weather { at: (Date::new(2026, 5, 14), 989), temp: -7.0, feels: -9.0, wind: 14.0, humidity: 62.0, sky, day: true, air: None, hours: vec![], days: vec![] });
            check(&mut st, &format!("{sky:?}"));
        }
        st.cfg.pill.at_rest = AtRest::Words;
        for name in ["Hi", "Ada", "Back at two", "A name that takes a good deal more room"] {
            st.cfg.pill.words = name.into();
            check(&mut st, name);
        }
    }
    #[test]
    fn the_island_of_the_desktops_stays_as_wide_whichever_is_shown() {
        use super::*;
        use smooth_platform::desks;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let mut st = State::new(Default::default(), plain());
        st.desks.all = ["", "Work", ""].iter().enumerate().map(|(n, name)| desks::Desk { id: n.to_string(), name: name.to_string() }).collect();
        for look in [Desks::Dots, Desks::Numbers] {
            st.cfg.bar.desktops = look;
            let w = [0, 1, 2].map(|n| {
                st.desks.shown = n;
                size(&st, &sh, Ctx { apps: 4, monitor: 0, w: 1920.0, h: 1080.0 }, Island::Desktops).0
            });
            assert!(w[0] == w[1] && w[1] == w[2], "{w:?}");
        }
        assert_eq!((desk_name(&st, 0), desk_name(&st, 1)), ("Desktop 1".into(), "2 · Work".into()));
    }

    #[test]
    fn temperatures_follow_the_chosen_units() {
        use super::*;
        let mut st = State::new(Default::default(), plain());
        assert_eq!((degrees(&st, 20.4), in_units(&st, 51.6)), ("20°".into(), (52, "°C")));
        st.cfg.weather.units = smooth_core::config::Units::Fahrenheit;
        assert_eq!((degrees(&st, 20.0), in_units(&st, 52.0)), ("68°".into(), (126, "°F")));
    }
    #[test]
    fn a_limit_says_whether_it_is_used_or_left() {
        use super::*;
        let says = |count| limit(&Ai { count, ..Default::default() }, 62.0);
        assert_eq!((says(Count::Used), says(Count::Left)), ("62% used".into(), "38% left".into()));
    }

    #[test]
    fn a_meter_is_painted_again_only_when_it_says_something_else() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        (st.stats.mem_total, st.stats.mem_used) = (32 << 30, 8 << 30);
        let was = meters(&st);
        st.stats.mem_used += 1000;
        assert_eq!(meters(&st), was);
        st.stats.mem_used += 1 << 30;
        let now = meters(&st);
        assert_ne!(now[0], was[0]);
        assert_eq!(now[1..], was[1..]);
    }

    #[test]
    fn a_connection_in_bits_is_what_it_was_sold_as() {
        use super::*;
        let mut st = State::new(Default::default(), plain());
        let mut says = |bits| {
            st.cfg.bar.bits = bits;
            [0.0, 9e4, 1.4e6, 125e6 / 8.0, 312.5e6].map(|v| speed(&st, v))
        };
        assert_eq!(says(false), ["0 KB/s", "88 KB/s", "1.3 MB/s", "14.9 MB/s", "298 MB/s"]);
        assert_eq!(says(true), ["0 Kbps", "720 Kbps", "11.2 Mbps", "125 Mbps", "2.50 Gbps"]);
    }

    #[test]
    fn the_recycle_bin_stays_when_the_apps_are_many() {
        use super::*;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let mut st = State::new(Default::default(), plain());
        st.cfg.bar.recycle_bin = true;
        st.tasks = (0..40).map(|i| smooth_core::tasks::Task { id: i.to_string(), ..Default::default() }).collect();
        let mut ctx = Ctx { apps: 0, monitor: 1, w: 900.0, h: 600.0 };
        let all = crate::layout::islands(&st, &sh, &mut ctx, None);
        assert!((4..40).contains(&ctx.apps) && all.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= ctx.w), "{} in {all:?}", ctx.apps);
        let wide = size(&st, &sh, ctx, Island::Apps).0;
        st.cfg.bar.recycle_bin = false;
        assert_eq!(wide - size(&st, &sh, ctx, Island::Apps).0, SLOT);
    }

    #[test]
    fn the_buttons_of_an_upright_bar_stand_below_each_other() {
        use super::*;
        use crate::views::{keeps_row, still};
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let mut st = State::new(Default::default(), plain());
        st.cfg.bar.stats_together = true;
        let ctx = Ctx { apps: 5, monitor: 0, w: 1920.0, h: 1080.0 };
        let stats = *st.stats_on(0).first().expect("some are shown at first");
        for i in [Island::Status, stats] {
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                st.cfg.bar.edge = edge;
                // Buttons that stay while a panel opens are always painted next to each other.
                assert_eq!(keeps_row(&st, 0, i), !edge.upright(), "{i:?} {edge:?}");
                assert_eq!(still(&st, &sh, ctx, &What::Island(i), false).is_empty(), edge.upright(), "{i:?} {edge:?}");
                let (w, h) = size(&st, &sh, ctx, i);
                assert_eq!(h > w, edge.upright(), "{i:?} {edge:?}");
            }
        }
    }
    #[test]
    fn the_keys_of_the_music_have_room_on_both_sides() {
        use super::*;
        // As the pill lays them out: beside the cover, up to its end.
        let room = |width: f32| rect(40.0, 2.0, width - 46.0, PILL_H - 4.0);
        for width in 160..460 {
            let (width, r) = (width as f32, room(width as f32));
            for n in if r.w >= KEY * 5.0 + KEY_ROOM { &[3, 5][..] } else { &[3] } {
                let (x, each) = key_row(r, *n);
                let end = x + each * *n as f32;
                assert!(each >= KEY && x >= r.x - 0.5 && end <= width, "{width} {n}: {x} {end}");
                let middle = (x + end) / 2.0;
                let centred = (middle - width / 2.0).abs() <= 1.0;
                assert!(centred || (middle - r.cx()).abs() <= 1.0, "{width} {n}: {middle}");
                assert!(centred || width < 330.0, "a wide one has them in its middle: {width} {n}");
            }
        }
    }
    #[test]
    fn nothing_on_an_upright_bar_is_wider_than_the_bar() {
        use super::*;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 4, monitor: 0, w: 1920.0, h: 1080.0 };
        let mut st = State::new(Default::default(), plain());
        st.cfg.status.seconds = true;
        st.battery = Some(smooth_platform::power::Battery { percent: 100, charging: false, plugged: true, saver: false, minutes: None });
        st.track = Some(crate::state::tests::track("player", true));
        assert_eq!(size(&st, &sh, ctx, Island::Discord).0, 0.0, "it is not running");
        let l = &mut st.discord.look;
        (l.there, l.muted, l.deaf) = (true, Some(true), Some(false));
        for edge in [Edge::Left, Edge::Right] {
            st.cfg.bar.edge = edge;
            st.keys = None;
            for i in Island::ALL.iter().copied() {
                let (w, h) = size(&st, &sh, ctx, i);
                assert_eq!(w, if i == Island::Pill { PILL_H } else { H }, "{i:?}");
                assert!(h > 0.0 || matches!(i, Island::Tray | Island::Steam), "{i:?}");
            }
            assert_eq!(size(&st, &sh, ctx, Island::Pill).1, pill_slot(&st, &sh));
            // Pointed at it says all, and is as wide as on a bar that lies.
            st.keys = Some(Keys { monitor: 0, width: pill_width(&st, &sh, ctx), hold: false, up: 1.0, leaves: false });
            let told = size(&st, &sh, ctx, Island::Pill);
            st.cfg.bar.edge = Edge::Bottom;
            assert_eq!(told, size(&st, &sh, ctx, Island::Pill));
        }
    }

    #[test]
    fn the_pill_shows_how_far_an_app_is() {
        use super::*;
        use smooth_platform::tray::Progress;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let mut st = State::new(Default::default(), plain());
        st.owner.insert(7, "Browser".into());
        let ago = |s| std::time::Instant::now() - std::time::Duration::from_secs(s);
        let at = |st: &mut State, percent, pace| {
            st.goes_on([(7, Progress { percent, pace })].into(), ago(9));
            (whole(st, Island::Pill, 0), size(st, &sh, ctx, Island::Pill).0)
        };
        let (begins, going) = (at(&mut st, 4, Pace::Going), at(&mut st, 45, Pace::Going));
        assert!(matches!(&going.0, Some((name, Act::Toggle(What::Home))) if name.contains("Browser") && name.contains("45%")));
        assert_eq!(begins.1, going.1, "it does not move with every number");
        assert!(matches!(at(&mut st, 45, Pace::Paused).0, Some((name, _)) if name.contains("Paused")));
        for edge in [Edge::Left, Edge::Right] {
            st.cfg.bar.edge = edge;
            assert_eq!(size(&st, &sh, ctx, Island::Pill).0, PILL_H);
        }
    }
    #[test]
    fn the_island_says_only_what_it_shows() {
        use super::*;
        let mut st = State::new(Default::default(), plain());
        st.sound.volume = 0.4;
        let says = |st: &State| status(st).join(" · ");
        assert_eq!(says(&st), "Not connected · Volume 40%");
        st.battery = Some(smooth_platform::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(125) });
        assert_eq!(says(&st), "Not connected · Volume 40% · 78%, 2h 5m left");
        (st.battery, st.sound.muted) = (None, true);
        assert_eq!(says(&st), "Not connected · Muted");
        (st.net.name, st.net.online) = ("Lighthouse".into(), true);
        st.cfg.status.show(Symbol::Sound, false);
        assert_eq!((says(&st), opens_quick(&st)), ("Lighthouse".into(), true));
        st.net.flight = true;
        assert_eq!(says(&st), "Airplane mode Lighthouse");
        st.cfg.status.show(Symbol::Network, false);
        st.in_use.microphone = vec!["C:\\Recorder.exe".into()];
        assert_eq!((symbols(&st), opens_quick(&st)), (vec![Symbol::Microphone], false), "a program that listens does not do so for ever");
        assert_eq!(says(&st), "Recorder is listening");
        // With nothing left the time stays, or there would be nothing to point at.
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
        st.cfg.status.date = smooth_core::config::DateShows::Off;
        st.cfg.status.hidden = vec![Symbol::Clock];
        let whole = size(&st, &sh, ctx, Island::Status).0;
        st.cfg.status.hidden = Symbol::ALL.to_vec();
        let time = size(&st, &sh, ctx, Island::Status).0;
        assert!(time > 40.0 && time < whole, "{time} {whole}");
    }
    #[test]
    fn either_click_on_the_sound_opens_it() {
        use super::*;
        let easel = crate::ui::tests::Easel::new();
        let (st, ctx) = (State::new(Default::default(), plain()), crate::ui::tests::screen(1080.0));
        let size = size(&st, &smooth_compose::Gfx::fonts().unwrap(), ctx, Island::Status);
        let spots = easel.draw(&st, ctx, size, |ui| draw(ui, Island::Status)).spots;
        let sound = |a: &Act| matches!(a, Act::Toggle(What::Quick(Quick::Sound)));
        assert_eq!(spots.iter().filter(|s| sound(&s.act) && sound(&s.alt)).count(), 1);
        assert_eq!(spots.iter().filter(|s| sound(&s.act) != sound(&s.alt)).count(), 0);
    }
    #[test]
    fn a_network_says_when_it_does_not_lead_to_the_internet() {
        use super::*;
        let mut st = State::new(Default::default(), plain());
        let mut says = |online, portal| {
            (st.net.name, st.net.online, st.net.portal) = ("Lighthouse".into(), online, portal);
            status(&st).into_iter().find(|s| s.starts_with("Lighthouse")).unwrap()
        };
        assert_eq!([says(true, false), says(false, false), says(false, true)], ["Lighthouse", "Lighthouse, No internet", "Lighthouse, Sign-in needed"]);
        // As on a plane.
        st.net.flight = true;
        assert!(status(&st).contains(&"Airplane mode Lighthouse, Sign-in needed".into()));
        st.net.name.clear();
        assert_eq!(cut_off(&st), None, "without a connection nothing keeps it from the internet");
    }
    #[test]
    fn a_battery_stands_out_when_something_is_up() {
        use super::*;
        let c = State::new(Default::default(), plain()).pal;
        let look = |percent, charging, plugged, saver| {
            let b = smooth_platform::power::Battery { percent, charging, plugged, saver, minutes: None };
            (battery_glyph(&b), battery_color(&b, &c, c.text))
        };
        assert_eq!(look(48, false, false, false), (g::BATTERY[5], c.text));
        assert_eq!(look(62, true, true, false), (g::CHARGING[6], c.good));
        assert_eq!(look(100, false, true, false), (g::CHARGING[10], c.text), "full and plugged in all day is no news");
        assert_eq!(look(18, false, false, true), (g::SAVER[2], c.warn));
        assert_eq!(look(8, false, false, true), (g::SAVER[1], c.bad), "nearly empty counts for more");
    }
    #[test]
    fn app_titles_move_as_keyed_label_sprites() {
        use super::*;
        let easel = crate::ui::tests::Easel::new();
        let mut st = State::new(Default::default(), plain());
        st.cfg.bar.titles = true;
        st.cfg.bar.several = Several::Apart;
        st.active = 1;
        st.wins = vec![
            smooth_platform::wins::Win { hwnd: 1, title: "Alpha".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 0 },
            smooth_platform::wins::Win { hwnd: 2, title: "Beta".into(), aumid: String::new(), exe: String::new(), pid: 2, minimized: false, monitor: 0 },
        ];
        st.tasks = vec![smooth_core::tasks::Task { id: "a".into(), windows: vec![1], ..Default::default() }, smooth_core::tasks::Task { id: "b".into(), windows: vec![2], ..Default::default() }];
        let ctx = Ctx { apps: 2, monitor: 0, w: 1920.0, h: 1080.0 };
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let (w, h) = size(&st, &sh, ctx, Island::Apps);
        let out = easel.draw(&st, ctx, (w, h), |ui| draw(ui, Island::Apps));
        for (id, hwnd, title) in [("a", 1, "Alpha"), ("b", 2, "Beta")] {
            let key = st.icon_of(id, hwnd);
            assert!(out.sprites.iter().any(|s| s.key == key), "missing icon sprite for {title}");
            assert!(out.sprites.iter().any(|s| s.key == format!("title:{key}") && !s.magnify && matches!(&s.draw, Drawn::Label(t, _, _) if t == title)), "missing label sprite for {title}");
        }
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
