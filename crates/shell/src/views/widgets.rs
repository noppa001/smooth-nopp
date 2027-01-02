//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Count, Island, Showing, Units};
use smooth_core::date::{Date, DAY};
use smooth_core::feeds::air_level;
use smooth_core::i18n::{capital, pair, plural, span, tr, weekday, weekday_short};
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::stats::{sort, By};
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const TOP: usize = 6;
const TRANSPORT: f32 = 44.0;
const BATTERY_ROW: f32 = 46.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

/// How many windows of an app stand next to each other: not so many that they cover the icon at an upright bar.
fn abreast(st: &State, ctx: Ctx) -> usize {
    if st.cfg.bar.edge.upright() {
        (((ctx.w - crate::layout::strip(st) - 36.0) / 236.0) as usize).clamp(1, 4)
    } else {
        4
    }
}

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, WEATHER + forecast(st, max) as f32 * FORECAST),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let most = abreast(st, ctx);
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (n.min(most) as f32 * 236.0 + 20.0, (n.div_ceil(most) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory => (340.0, PAD * 2.0 + 30.0 + 92.0 + 34.0 + TOP as f32 * 38.0),
            Island::Cpu => (340.0, PAD * 2.0 + 30.0 + 92.0 + 34.0 + TOP as f32 * 38.0),
            Island::Gpu => {
                // As high with either tab, and as what the driver tells may need.
                let card = TILE + st.card.as_ref().map_or(8, |c| facts(c).len()).div_ceil(2) as f32 * TILE - 10.0;
                (340.0, (PAD * 2.0 + TABS + card.max(34.0 + TOP as f32 * 38.0)).min(max))
            }
            Island::Network => (340.0, PAD * 2.0 + 30.0 + 150.0 + 66.0 + 12.0 + 34.0 + TOP as f32 * 38.0),
            Island::CpuHeat | Island::GpuHeat => (340.0, PAD * 2.0 + 30.0 + 80.0),
            Island::Disk => (330.0, PAD * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * 72.0 + 40.0),
            Island::Batteries => (340.0, (PAD * 2.0 + 30.0 + battery_rows_height(st).max(80.0)).min(max).min(460.0)),
            Island::Ai => match st.t3_chat.tab {
                AiTab::Chat => (416.0, (ctx.h - 96.0).clamp(480.0, 740.0).min(max)),
                AiTab::Limits => {
                    let tabs = if st.cfg.ai.chat { 44.0 } else { 0.0 };
                    (404.0, (PAD * 2.0 + 34.0 + tabs + if plans(st).next().is_none() { 210.0 } else { plans_height(st) }).min(max))
                }
            },
            Island::Github => (400.0, 260.0),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Steam => super::steam::size(st, ctx),
            Island::Discord => super::discord::size(st, ctx),
            Island::Custom => (380.0, (PAD * 2.0 + 34.0 + st.cfg.widgets.len().max(1) as f32 * 58.0).min(max)),
            Island::Tray => super::quick::tray_size(st, ctx),
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

/// The title, the tabs and the load of the graphics card.
const TABS: f32 = 30.0 + 44.0 + 92.0;
/// A place for one fact, and the room below it.
const TILE: f32 = 62.0;
/// What the driver tells, in words. What it does not know is left out.
fn facts(c: &smooth_platform::gpu::Card) -> Vec<(&'static str, String)> {
    let with = |v: Option<u32>, unit: &str| v.map(|v| format!("{v}{unit}"));
    let power = c.power.map(|w| c.power_limit.map_or(format!("{w} W"), |l| format!("{w} / {l} W")));
    let fan = match (c.fan, c.fan_part) {
        (Some(0), _) | (None, Some(0)) => Some("Off".into()),
        (Some(n), Some(p)) => Some(format!("{n} RPM · {p}%")),
        (Some(n), None) => Some(format!("{n} RPM")),
        (None, p) => with(p, "%"),
    };
    let all = [
        ("Temperature", with(c.heat, " °C")),
        ("Hot spot", with(c.hottest, " °C")),
        ("Memory temperature", with(c.memory_heat, " °C")),
        ("Power", power),
        ("Core clock", with(c.clock, " MHz")),
        ("Memory clock", with(c.memory_clock, " MHz")),
        ("Fan", fan),
        ("Voltage", c.volts.map(|v| format!("{:.2} V", v as f32 / 1000.0))),
    ];
    all.into_iter().filter_map(|(name, v)| Some((name, v?))).collect()
}
fn graphics(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(card) = &st.card else { return ui.center("Asking the driver…", a, 13.0, 400, c.dim) };
    let r = a.cut_top(TILE - 10.0);
    a.cut_top(10.0);
    ui.card(r);
    let mut q = r.inset(14.0, 8.0);
    let v = card.used as f32 / card.total.max(1) as f32;
    let mut line = q.cut_top(20.0);
    ui.right(&format!("{} / {}", bytes(card.used), bytes(card.total)), line.cut_right(180.0), 12.5, 600, c.text);
    ui.text("VRAM", line, 12.0, 400, c.dim);
    let b = rect(q.x, q.bottom() - 8.0, q.w, 7.0);
    ui.p.fill(b, 3.5, c.track);
    ui.p.fill(rect(b.x, b.y, (b.w * v.min(1.0)).max(7.0), b.h), 3.5, load_color(&c, v));
    let all = facts(card);
    if all.is_empty() {
        return ui.center("The driver does not tell more than this", a, 12.5, 400, c.dim);
    }
    for two in all.chunks(2) {
        for (r, (name, v)) in a.cut_top(TILE - 10.0).columns(2, 10.0).into_iter().zip(two) {
            ui.card(r);
            ui.text(name, rect(r.x + 14.0, r.y + 8.0, r.w - 20.0, 17.0), 12.0, 400, c.dim);
            ui.text(v, rect(r.x + 14.0, r.y + 25.0, r.w - 20.0, 21.0), 14.5, 600, c.text);
        }
        a.cut_top(10.0);
    }
}

/// The top of the panel of the graphics card, which stays while its tabs change.
pub fn head(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, PAD);
    title(ui, &mut a, "GPU", st.card.as_ref().map_or("", |c| &c.name));
    let tab = |name: &str, t: GpuTab| (name.to_string(), st.gpu_tab == t, Act::GpuTab(t));
    ui.tabs(a.cut_top(34.0), &[tab(tr("Apps"), GpuTab::Programs), tab("Graphics card", GpuTab::Card)]);
    a.cut_top(10.0);
    load(ui, &mut a, st.stats.gpu, &mut st.gpu.iter().copied());
}
/// How busy something is, and has been.
fn load(ui: &mut Ui, a: &mut Rect, v: f32, all: &mut dyn Iterator<Item = f32>) {
    let c = ui.c;
    let mut r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    r = r.inset(14.0, 12.0);
    ui.text(&percent(v), r.cut_left(86.0), 26.0, 600, c.text);
    let mut h: Vec<f32> = all.collect();
    while h.len() < 60 {
        h.insert(0, 0.0);
    }
    ui.p.chart(r, &h, 2.0, load_color(&c, v), true);
}

fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

/// The same with a way to the Task Manager, for those who want to know more.
fn meter_title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    ui.icon_button(rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0), g::SPEED, tr("Task Manager"), Act::Url(smooth_platform::util::system("taskmgr.exe")));
    let mut t = rect(a.x, a.y, a.w - 34.0, a.h);
    title(ui, &mut t, s, right);
    *a = rect(a.x, t.y, a.w, t.h);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(Island::Tray) => return super::quick::tray_panel(ui),
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            top(ui, a, By::Memory);
        }
        Island::Gpu => {
            a.cut_top(TABS);
            match st.gpu_tab {
                GpuTab::Card => graphics(ui, a),
                GpuTab::Programs => top(ui, a, By::Gpu),
            }
        }
        Island::Cpu => {
            title(ui, &mut a, tr("Processor"), &super::bar::cpu_extra(st));
            load(ui, &mut a, st.stats.cpu, &mut st.cpu.iter().copied());
            top(ui, a, By::Cpu);
        }
        Island::CpuHeat | Island::GpuHeat => {
            let cpu = i == Island::CpuHeat;
            let (name, t, h) = if cpu { (tr("Processor temperature"), st.stats.cpu_heat, &st.heat[0]) } else { (tr("Graphics card temperature"), st.stats.gpu_heat, &st.heat[1]) };
            title(ui, &mut a, name, "");
            let mut r = a.cut_top(80.0);
            ui.card(r);
            r = r.inset(14.0, 12.0);
            let Some(t) = t else {
                ui.text(if cpu { tr("Shown while Core Temp is running") } else { tr("Not available") }, r, 13.0, 400, c.dim);
                return;
            };
            ui.text(&heat(Some(t)), r.cut_left(98.0), 26.0, 600, c.text);
            let mut h: Vec<f32> = h.iter().copied().collect();
            while h.len() < 60 {
                h.insert(0, 0.0);
            }
            ui.p.chart(r, &h, 2.0, load_color(&c, t / 100.0), true);
        }
        Island::Network => {
            let name = &st.net.name;
            meter_title(ui, &mut a, tr("Network"), if name.is_empty() { tr("Not connected") } else { name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(st, peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            let cards = a.cut_top(66.0);
            for (r, (l, v, col, glyph)) in cards.columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.ink, g::ARROW_DOWN), (tr("Upload"), st.stats.up, c.good, g::ARROW_UP)]) {
                ui.card(r);
                ui.p.icon(glyph, rect(r.x + 12.0, r.y + 13.0, 14.0, 14.0), 11.5, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(st, v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
            }
            a.cut_top(12.0);
            net_apps(ui, a);
        }
        Island::Disk => {
            meter_title(ui, &mut a, tr("Disks"), "");
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(72.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = d.name();
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free))), t.cut_right(180.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                level(ui, b, 1.0 - part(d.free, d.total));
                ui.spot(r, &name, 16.0, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai if st.cfg.ai.chat => ai_drawer(ui, a),
        Island::Ai => limits(ui, a),
        Island::Batteries => {
            title(ui, &mut a, "Device batteries", "");
            if st.device_batteries().is_empty() {
                let message = if st.peripheral_batteries.is_none() { "Refreshing…" } else { "No device battery readings" };
                ui.center(message, a, 13.0, 400, c.dim);
            } else {
                ui.out.body = Some((a, battery_rows_height(st)));
            }
        }
        Island::Github => github(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Custom => custom(ui, a),
        Island::Steam => super::steam::draw(ui),
        Island::Discord => super::discord::draw(ui),
        Island::Wallpaper => {
            let show_engine = st.cfg.bar.wallpaper_engine;
            let engine_running = show_engine && st.wall_engine_running;
            let engine_installed = show_engine && st.wall_engine;
            title(ui, &mut a, tr("Wallpaper"), if engine_running { "Wallpaper Engine" } else { "" });
            let has_engine = show_engine && (st.wall_engine || st.wallpapers.iter().any(|(p, _)| smooth_core::wallpaper_engine::is_project(p)));
            if has_engine && !engine_running {
                let tabs = [
                    ("All".to_string(), st.wall_tab == WallTab::All, Act::WallTab(WallTab::All)),
                    ("Wallpaper Engine".to_string(), st.wall_tab == WallTab::Engine, Act::WallTab(WallTab::Engine)),
                    ("Windows".to_string(), st.wall_tab == WallTab::Windows, Act::WallTab(WallTab::Windows)),
                ];
                ui.segments(a.cut_top(34.0), &tabs);
                a.cut_top(10.0);
            } else {
                a.cut_top(4.0);
            }
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            if engine_running {
                let cols = foot.columns(2, 8.0);
                if st.wall_paused {
                    ui.button(cols[0], Some(g::PLAY), tr("Play"), Kind::Normal, Act::WallEngine(WallCmd::Play));
                } else {
                    ui.button(cols[0], Some(g::PAUSE), tr("Pause"), Kind::Normal, Act::WallEngine(WallCmd::Pause));
                }
                ui.button(cols[1], None, "Wallpaper Engine", Kind::Normal, Act::WallEngine(WallCmd::Open));
            } else if engine_installed {
                let cols = foot.columns(2, 8.0);
                ui.button(cols[0], None, "Wallpaper Engine", Kind::Normal, Act::WallEngine(WallCmd::Open));
                ui.button(cols[1], None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            } else {
                ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            }
            let items = st.shown_wallpapers();
            if items.is_empty() && show_engine && (engine_running || st.wall_tab == WallTab::Engine) {
                ui.empty(a, g::PICTURE, "No Wallpaper Engine wallpapers", "Subscribe or create one in Wallpaper Engine");
            } else {
                ui.out.body = Some((a, items.len().div_ceil(3) as f32 * 88.0));
            }
        }
        Island::Apps => {
            let n = st.tasks_on(ui.ctx.monitor).len().saturating_sub(ui.ctx.apps);
            ui.out.body = Some((ui.p.area().inset(12.0, 12.0), n.div_ceil(5) as f32 * 86.0));
        }
        _ => {}
    }
}

/// The apps there was no room for on the bar.
fn more_apps(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let tasks = st.tasks_on(ui.ctx.monitor);
    let mut a = ui.p.area();
    for row in tasks[ui.ctx.apps.min(tasks.len())..].chunks(5) {
        let mut line = a.cut_top(86.0);
        for t in row {
            let r = line.cut_left(84.0).inset(2.0, 2.0);
            let AppButton { name, act, menu, .. } = super::bar::task_button(st, t);
            ui.spot(r, &name, 14.0, act).alt = menu;
            let icon = rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0);
            ui.picture(&IconRef::App(t.id.clone()), icon);
            if let Some(b) = st.badge(t) {
                b.draw(ui.p, b.place(icon));
            }
            ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
            if !t.windows.is_empty() {
                let col = if st.alert(t) { c.warn } else { c.accent };
                ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
            }
        }
    }
}

fn level(ui: &Ui, r: Rect, v: f32) {
    ui.p.fill(r, r.h / 2.0, ui.c.track);
    ui.p.fill(rect(r.x, r.y, (r.w * v.min(1.0)).max(r.h), r.h), r.h / 2.0, load_color(&ui.c, v));
}
fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    ui.text(&percent(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), 26.0, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    smooth_core::i18n::percent(if p < 9.95 { tenths(p as f64) } else { format!("{p:.0}") })
}
fn top(ui: &mut Ui, mut a: Rect, by: By) {
    let (st, c) = (ui.st, ui.c);
    ui.text(if by == By::Memory { tr("Takes the most memory") } else { tr("Works the hardest") }, a.cut_top(28.0), 12.5, 600, c.dim);
    a.cut_top(6.0);
    let mut list = st.top.clone();
    sort(&mut list, by);
    let row = (a.h / TOP as f32).clamp(38.0, 46.0);
    for p in list.iter().take(TOP) {
        let mut r = a.cut_top(row);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        let v = match by {
            By::Memory => bytes(p.memory),
            By::Cpu => share(p.cpu),
            By::Gpu => share(p.gpu),
        };
        ui.right(&v, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

fn net_apps(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut head = a.cut_top(28.0);
    // Windows tells only administrators how much each connection carries.
    static ALLOWED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| smooth_platform::wins::elevated(std::process::id()));
    if !*ALLOWED {
        ui.right("Speeds need administrator", head.cut_right(160.0), 11.0, 400, c.faint);
    }
    ui.text("Using the network", head, 12.5, 600, c.dim);
    a.cut_top(6.0);
    if st.net_apps.is_empty() {
        ui.center("No active connections", a, 12.5, 400, c.faint);
        return;
    }
    for p in st.net_apps.iter().take(TOP) {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        let rate = p.down + p.up;
        let (label, col) = if rate >= 1.0 { (speed(st, rate), c.text) } else { (format!("{} conn", p.connections), c.dim) };
        ui.right(&label, r.cut_right(86.0), 12.5, if rate >= 1.0 { 600 } else { 400 }, col);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

/// All but the days, and one of them.
const WEATHER: f32 = PAD * 2.0 + 64.0 + 8.0 + 46.0 + 10.0 + 92.0 + 10.0;
const FORECAST: f32 = 27.0;
fn forecast(st: &State, max: f32) -> usize {
    st.weather.as_ref().map_or(0, |w| w.days.len()).min(((max - WEATHER) / FORECAST) as usize)
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    let r = h.cut_left(60.0);
    sky(ui, w.sky, w.day, rect(r.x, r.y, 58.0, r.h), 42.0);
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let fahrenheit = st.cfg.weather.units == Units::Fahrenheit;
    let mut facts = vec![
        (tr("Feels like"), degrees(st, w.feels), c.dim),
        (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h")), c.dim),
        (tr("Humidity"), smooth_core::i18n::percent(w.humidity.round()), c.dim),
        (tr("UV index"), w.days.first().and_then(|d| d.uv).map_or("–".into(), |v| format!("{v:.0}")), c.dim),
    ];
    facts.extend(w.sun().map(|(rises, at)| (if rises { tr("Sunrise") } else { tr("Sunset") }, st.clock(at), c.dim)));
    if let Some(v) = w.air.map(|v| v[fahrenheit as usize]) {
        let (word, col) = [(tr("good"), c.dim), (tr("moderate"), c.dim), (tr("poor"), c.warn), (tr("very poor"), c.warn)][air_level(v, fahrenheit)];
        facts.push((tr("Air"), format!("{v:.0} {word}"), col));
    }
    // The longest of each column decides how wide it is.
    let wide = |ui: &Ui, n: usize| facts.iter().skip(n).step_by(3).map(|(l, v, _)| ui.p.measure(l, 12.0, 400) + 5.0 + ui.p.measure(v, 12.0, 600)).fold(0.0, f32::max).ceil() + 1.0;
    let cols = [0, 1, 2].map(|n| wide(ui, n));
    let gap = ((a.w - cols.iter().sum::<f32>()) / 2.0).clamp(6.0, 40.0);
    for row in facts.chunks(3) {
        let mut line = a.cut_top(23.0);
        for ((l, v, col), w) in row.iter().zip(cols) {
            let mut r = line.cut_left(w);
            line.cut_left(gap);
            let lw = ui.p.measure(l, 12.0, 400) + 5.0;
            ui.text(l, r.cut_left(lw), 12.0, 400, c.faint);
            ui.text(v, r, 12.0, 600, *col);
        }
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    // `10:00 p. m.` is wider than a column.
    let size = 10.8 * ((hours.w - 16.0) / 7.0 / (ui.p.measure(&st.clock(22 * 60), 10.8, 400) + 5.0)).min(1.0);
    let chance = |rain: f32| if rain >= 10.0 { smooth_core::i18n::percent(rain.round()) } else { String::new() };
    for (r, h) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours(st.forecast)) {
        ui.center(&st.clock(h.hour as i64 * 60), rect(r.x, r.y, r.w, 16.0), size, 400, c.faint);
        sky(ui, h.sky, h.light, rect(r.x, r.y + 18.0, r.w, 24.0), 17.0);
        ui.center(&degrees(st, h.temp), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&chance(h.rain), rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.ink);
    }
    a.cut_top(10.0);
    let shown = &w.days[..((a.h / FORECAST + 0.5) as usize).min(w.days.len())];
    let (lo, hi) = shown.iter().fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.low), m.1.max(d.high)));
    for (n, d) in shown.iter().enumerate() {
        let mut r = a.cut_top(FORECAST);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.date.weekday())) };
        let row = rect(r.x - 8.0, r.y + 1.0, r.w + 16.0, r.h - 2.0);
        if n == st.forecast {
            ui.plate(row, 9.0, c.card);
        }
        ui.spot(row, &name, 9.0, Act::Forecast(n)).role = Role::Radio(n == st.forecast);
        ui.text(&name, r.cut_left(106.0), 13.0, 400, c.text);
        sky(ui, d.sky, true, r.cut_left(28.0), 15.0);
        ui.right(&chance(d.rain), r.cut_left(36.0), 11.5, 400, c.ink);
        ui.right(&degrees(st, d.low), r.cut_left(36.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, d.high), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (d.low - lo) / k, b.y, (b.w * (d.high - d.low) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
pub fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Showing::Hidden).map(|x| x.0)
}
const GAP: f32 = 10.0;
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// Two limits side by side.
const PAIR: f32 = 32.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().map(|w| w.current(now)).filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| pair(window_name(&w), tr("at this pace runs out in {}").replace("{}", &span(s))))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8 + p.balance.is_some() as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE
}
/// The accounts of the panel by service.
fn groups(st: &State) -> Vec<Vec<&Plan>> {
    let mut all: Vec<Vec<&Plan>> = vec![];
    for p in plans(st) {
        match all.iter_mut().find(|g| g[0].maker == p.maker) {
            Some(g) => g.push(p),
            None => all.push(vec![p]),
        }
    }
    all
}
/// An account that is alone and called like its service needs no line for its name.
fn named(group: &[&Plan]) -> bool {
    group.len() > 1 || group[0].name != group[0].maker
}
const NEXT: f32 = 8.0;
fn group_height(group: &[&Plan]) -> f32 {
    let line = if named(group) { LINE } else { 0.0 };
    26.0 + HEAD + group.iter().map(|p| line + p.windows.len().div_ceil(2) as f32 * PAIR + NEXT).sum::<f32>() - NEXT
}
fn plans_height(st: &State) -> f32 {
    // The scroll extent and the space reserved by size() must agree. A gap
    // belongs between cards, never after the last one.
    let now = utc(st);
    let all: Vec<f32> = if st.cfg.ai.grouped { groups(st).iter().map(|g| group_height(g)).collect() } else { plans(st).map(|p| plan_height(p, now)).collect() };
    all.iter().sum::<f32>() + GAP * all.len().saturating_sub(1) as f32
}

fn ai_drawer(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let mut head = a.cut_top(34.0);
    a.cut_top(10.0);

    // Top-right actions
    let close = head.cut_right(32.0);
    ui.icon_button(close.center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(4.0);
    match st.t3_chat.tab {
        AiTab::Chat => {
            let ext = head.cut_right(32.0);
            ui.icon_button(ext.center(30.0, 30.0), g::WINDOW, "Open in T3 Code", Act::T3OpenExternal).tip = Some("Open in T3 Code".into());
            head.cut_right(4.0);
            let add = head.cut_right(32.0);
            let s = ui.icon_button(add.center(30.0, 30.0), g::ADD, "New thread", Act::T3New);
            s.tip = Some("New thread".into());
            head.cut_right(8.0);
        }
        AiTab::Limits => {
            let gear = head.cut_right(32.0);
            ui.icon_button(gear.center(30.0, 30.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
            head.cut_right(8.0);
        }
    }

    let seg_w = head.w.min(204.0);
    let tabs = [("T3 Code".to_string(), st.t3_chat.tab == AiTab::Chat, Act::AiTab(AiTab::Chat)), ("Limits".to_string(), st.t3_chat.tab == AiTab::Limits, Act::AiTab(AiTab::Limits))];
    ui.segments(head.cut_left(seg_w), &tabs);

    match st.t3_chat.tab {
        AiTab::Chat => t3_chat(ui, a),
        AiTab::Limits => limits(ui, a),
    }
}

const CHAT_PAD_X: f32 = 12.0;
const CHAT_PAD_Y: f32 = 9.0;
const CHAT_GAP: f32 = 10.0;
const CHAT_TEXT_SIZE: f32 = 13.0;
const CHAT_CODE_SIZE: f32 = 12.0;
const CHAT_CODE_PAD_X: f32 = 10.0;
const CHAT_CODE_PAD_Y: f32 = 7.0;
const CHAT_BLOCK_GAP: f32 = 6.0;

fn chat_blocks_for(m: &smooth_core::agents::ChatMessage) -> Vec<smooth_core::agents::MsgBlock> {
    let blocks = smooth_core::agents::parse_markdown_blocks(&m.text);
    if blocks.is_empty() && m.streaming {
        vec![smooth_core::agents::MsgBlock::Text("…".into())]
    } else if blocks.is_empty() {
        vec![smooth_core::agents::MsgBlock::Text(m.text.trim().to_string())]
    } else {
        blocks
    }
}

fn chat_bubble_size(ui: &Ui, blocks: &[smooth_core::agents::MsgBlock], max_w: f32) -> (f32, f32) {
    let inner_max = (max_w - CHAT_PAD_X * 2.0).max(40.0);
    let mut widest = 28.0f32;
    let mut has_code = false;
    for b in blocks {
        match b {
            smooth_core::agents::MsgBlock::Text(t) => {
                for line in t.lines() {
                    widest = widest.max(ui.p.measure(line, CHAT_TEXT_SIZE, 400));
                }
            }
            smooth_core::agents::MsgBlock::Code(code) => {
                has_code = true;
                for line in code.lines() {
                    widest = widest.max(ui.p.measure(line, CHAT_CODE_SIZE, 400) + CHAT_CODE_PAD_X * 2.0);
                }
            }
        }
    }
    let content_w = if has_code { inner_max } else { widest.min(inner_max) };
    let mut content_h = 0.0f32;
    for (idx, b) in blocks.iter().enumerate() {
        if idx > 0 {
            content_h += CHAT_BLOCK_GAP;
        }
        match b {
            smooth_core::agents::MsgBlock::Text(t) => {
                content_h += ui.p.height(t, CHAT_TEXT_SIZE, 400, content_w).max(18.0);
            }
            smooth_core::agents::MsgBlock::Code(code) => {
                let code_w = (content_w - CHAT_CODE_PAD_X * 2.0).max(40.0);
                content_h += ui.p.height(code, CHAT_CODE_SIZE, 400, code_w).max(16.0) + CHAT_CODE_PAD_Y * 2.0;
            }
        }
    }
    ((content_w + CHAT_PAD_X * 2.0).min(max_w), content_h + CHAT_PAD_Y * 2.0)
}

fn t3_active_phase(st: &State) -> Option<smooth_core::agents::Phase> {
    let id = st.t3_chat.active_thread.as_deref()?;
    st.agents.as_deref().unwrap_or(&st.t3_chat.threads).iter().find(|a| a.id == id).or_else(|| st.t3_chat.threads.iter().find(|a| a.id == id)).map(|a| a.phase)
}

fn t3_chat_body_height(ui: &Ui, area_w: f32) -> f32 {
    let st = ui.st;
    let mut h = 8.0;
    let max_user = (area_w * 0.80).max(120.0);
    let max_ai = (area_w - 28.0).min(area_w * 0.88).max(120.0);
    for m in &st.t3_chat.messages {
        let blocks = chat_blocks_for(m);
        let max_w = if m.role == smooth_core::agents::ChatRole::User { max_user } else { max_ai };
        let (_, bh) = chat_bubble_size(ui, &blocks, max_w);
        h += bh + CHAT_GAP;
    }
    let phase = t3_active_phase(st);
    if st.t3_chat.sending || matches!(phase, Some(smooth_core::agents::Phase::Working | smooth_core::agents::Phase::Question | smooth_core::agents::Phase::Approval)) {
        h += 34.0 + CHAT_GAP;
    }
    h + 6.0
}

fn t3_chat(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let chat = &st.t3_chat;

    // Thread / project pill strip right below the header
    let mut strip = a.cut_top(30.0);
    a.cut_top(8.0);
    if chat.composing_new {
        if !chat.threads.is_empty() {
            let bw = ui.p.measure("← Back", 11.5, 500) + 18.0;
            let r = strip.cut_left(bw);
            ui.p.fill(r, 15.0, c.card);
            ui.center("← Back", r, 11.5, 500, c.dim);
            ui.spot(r, "Back to the threads", 15.0, Act::T3Thread(chat.threads[0].id.clone()));
            strip.cut_left(6.0);
        }
        for p in chat.projects.iter().take(3) {
            let active = chat.new_project.as_deref() == Some(p.id.as_str());
            let label = if p.title.chars().count() > 16 { format!("{}…", p.title.chars().take(15).collect::<String>()) } else { p.title.clone() };
            let pw = (ui.p.measure(&label, 11.5, if active { 600 } else { 400 }) + 20.0).min(strip.w);
            if pw < 28.0 {
                break;
            }
            let r = strip.cut_left(pw);
            ui.p.fill(r, 15.0, if active { c.accent.alpha(0.28) } else { c.card });
            if active {
                ui.p.stroke(r, 15.0, 1.0, c.accent.alpha(0.55));
            }
            ui.center(&label, r, 11.5, if active { 600 } else { 400 }, if active { c.text } else { c.dim });
            ui.spot(r, &p.title, 15.0, Act::T3Project(p.id.clone())).role = Role::Radio(active);
            strip.cut_left(6.0);
        }

        // Provider / model selector strip for the new thread
        if !chat.providers.is_empty() {
            let mut prov_row = a.cut_top(28.0);
            a.cut_top(8.0);
            let auto_on = chat.new_provider.is_none();
            let aw = ui.p.measure("Auto", 11.0, if auto_on { 600 } else { 400 }) + 18.0;
            let ar = prov_row.cut_left(aw);
            ui.p.fill(ar, 14.0, if auto_on { c.accent.alpha(0.26) } else { c.card });
            if auto_on {
                ui.p.stroke(ar, 14.0, 1.0, c.accent.alpha(0.50));
            }
            ui.center("Auto", ar, 11.0, if auto_on { 600 } else { 400 }, if auto_on { c.text } else { c.dim });
            ui.spot(ar, "The model the project uses", 14.0, Act::T3Provider(None)).role = Role::Radio(auto_on);
            prov_row.cut_left(6.0);

            for pr in chat.providers.iter().take(4) {
                let on = chat.new_provider.as_deref() == Some(pr.id.as_str());
                let pw = (ui.p.measure(&pr.label, 11.0, if on { 600 } else { 400 }) + 20.0).min(prov_row.w);
                if pw < 32.0 {
                    break;
                }
                let r = prov_row.cut_left(pw);
                ui.p.fill(r, 14.0, if on { c.accent.alpha(0.26) } else { c.card });
                if on {
                    ui.p.stroke(r, 14.0, 1.0, c.accent.alpha(0.50));
                }
                ui.center(&pr.label, r, 11.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
                let s = ui.spot(r, &format!("{} ({})", pr.label, pr.model), 14.0, Act::T3Provider(Some(pr.id.clone())));
                s.role = Role::Radio(on);
                s.tip = Some(format!("{} · {}", pr.label, pr.model));
                prov_row.cut_left(6.0);
            }
        }
    } else if !chat.threads.is_empty() {
        for t in chat.threads.iter().take(3) {
            let active = chat.active_thread.as_deref() == Some(t.id.as_str());
            let raw = if t.title.is_empty() { "Thread" } else { t.title.as_str() };
            let label = if raw.chars().count() > 17 { format!("{}…", raw.chars().take(16).collect::<String>()) } else { raw.to_string() };
            let dot_space = if matches!(t.phase, smooth_core::agents::Phase::Working | smooth_core::agents::Phase::Question | smooth_core::agents::Phase::Approval) { 12.0 } else { 0.0 };
            let pw = (ui.p.measure(&label, 11.5, if active { 600 } else { 400 }) + 20.0 + dot_space).min(strip.w);
            if pw < 36.0 {
                break;
            }
            let r = strip.cut_left(pw);
            ui.p.fill(r, 15.0, if active { c.accent.alpha(0.26) } else { c.card });
            if active {
                ui.p.stroke(r, 15.0, 1.0, c.accent.alpha(0.50));
            }
            let mut inner = r.inset(10.0, 0.0);
            if dot_space > 0.0 {
                let col = if t.phase.waits() { c.warn } else { c.accent };
                let d = inner.cut_left(10.0);
                ui.p.circle(d.cx() - 1.0, d.cy(), 3.2, col);
                inner.cut_left(2.0);
            }
            ui.text(&label, inner, 11.5, if active { 600 } else { 400 }, if active { c.text } else { c.dim });
            let s = ui.spot(r, raw, 15.0, Act::T3Thread(t.id.clone()));
            s.role = Role::Radio(active);
            s.tip = Some(raw.to_string());
            strip.cut_left(6.0);
        }
    } else {
        let status = if chat.server_online { "Connected to T3 Code" } else { "Open T3 Code to chat" };
        ui.text(status, strip, 12.0, 400, c.dim);
    }

    // Bottom composer area: [Camera] [Input field] [Mic (Win+H)] [Send]
    let mut composer = a.cut_bottom(44.0);
    a.cut_bottom(8.0);
    let send_box = composer.cut_right(38.0);
    composer.cut_right(5.0);
    let mic_box = composer.cut_right(36.0);
    composer.cut_right(6.0);
    let cam_box = composer.cut_left(36.0);
    composer.cut_left(6.0);

    let cam_btn = cam_box.center(34.0, 34.0);
    ui.p.fill(cam_btn, 17.0, if chat.attached_shot.is_some() { c.accent.alpha(0.28) } else { c.card });
    ui.p.icon(g::CAMERA, cam_btn, 14.5, if chat.attached_shot.is_some() { c.text } else { c.dim });
    ui.spot(cam_btn, "Capture the screen for T3 Code", 17.0, Act::T3Capture).tip = Some("Attach a picture of the screen".into());

    let placeholder = if chat.composing_new { "New message to T3 Code…" } else { "Write to T3 Code…" };
    ui.field(composer.inset(0.0, 2.0), Field::T3Chat, placeholder, None, 13.5);

    let mic_btn = mic_box.center(34.0, 34.0);
    if chat.listening {
        let red = smooth_core::color::rgb(0xef4444);
        ui.p.fill(mic_btn, 17.0, red.alpha(0.88));
        ui.p.stroke(mic_btn, 17.0, 1.2, smooth_core::color::Color::WHITE.alpha(0.35));
        ui.p.icon(g::STOP, mic_btn, 12.5, smooth_core::color::Color::WHITE);
        ui.spot(mic_btn, "Stop dictating", 17.0, Act::T3Dictate).tip = Some("Stop dictating".into());
    } else {
        ui.p.fill(mic_btn, 17.0, c.card);
        ui.p.icon(g::MIC, mic_btn, 14.5, c.dim);
        ui.spot(mic_btn, "Dictate", 17.0, Act::T3Dictate).tip = Some("Dictate. Windows sends the sound to Microsoft".into());
    }

    let can_send = !chat.sending && (!st.draft(Field::T3Chat).trim().is_empty() || !chat.partial_speech.trim().is_empty() || chat.attached_shot.is_some());
    let send_btn = send_box.center(36.0, 36.0);
    ui.p.fill(send_btn, 18.0, if can_send { c.accent } else { c.card });
    ui.p.icon(g::SEND, send_btn, 14.0, if can_send { c.on_accent } else { c.faint });
    if can_send {
        ui.spot(send_btn, "Send", 18.0, Act::Submit(Field::T3Chat));
    }

    // Native Liquid Glass live listening pill (no Windows popup!)
    if chat.listening {
        let bar = a.cut_bottom(28.0);
        a.cut_bottom(6.0);
        let red = smooth_core::color::rgb(0xef4444);
        let live_txt = if chat.partial_speech.trim().is_empty() { "Listening…".to_string() } else { format!("“{}”", chat.partial_speech.trim()) };
        ui.p.fill(bar, 14.0, red.alpha(if c.dark { 0.18 } else { 0.12 }));
        ui.p.stroke(bar, 14.0, 1.0, red.alpha(0.45));
        let mut q = bar.inset(10.0, 0.0);
        let dot = q.cut_left(10.0);
        ui.p.circle(dot.cx(), dot.cy(), 3.6, red);
        q.cut_left(6.0);
        let stop_lbl = q.cut_right(44.0);
        ui.right("Stop", stop_lbl, 11.0, 600, c.dim);
        ui.text(&live_txt, q, 11.5, 500, c.text);
        ui.spot(bar, "Stop dictating", 14.0, Act::T3Dictate);
    }

    // Optional attachment pill above composer
    if chat.attached_shot.is_some() {
        let mut bar = a.cut_bottom(26.0);
        a.cut_bottom(6.0);
        let pill_w = (ui.p.measure("Picture of the screen attached", 11.5, 500) + 52.0).min(bar.w);
        let pill = bar.cut_left(pill_w);
        ui.p.fill(pill, 13.0, c.accent.alpha(0.22));
        ui.p.stroke(pill, 13.0, 1.0, c.accent.alpha(0.45));
        let mut q = pill.inset(8.0, 0.0);
        ui.p.icon(g::ATTACH, q.cut_left(16.0), 11.5, c.text);
        q.cut_left(4.0);
        let x = q.cut_right(18.0);
        ui.p.icon(g::CLOSE, x, 9.5, c.dim);
        ui.text("Picture of the screen attached", q, 11.5, 500, c.text);
        ui.spot(pill, "Remove the picture", 13.0, Act::T3ClearAttach);
    }

    // Optional error strip
    if let Some(err) = &chat.error {
        let err_r = a.cut_bottom(26.0);
        a.cut_bottom(6.0);
        ui.p.fill(err_r, 10.0, c.warn.alpha(0.20));
        ui.text(err, err_r.inset(10.0, 0.0), 11.5, 500, c.warn);
    }

    // Scrollable conversation viewport
    if chat.messages.is_empty() {
        let (title_txt, sub_txt) = if chat.composing_new {
            let pname = chat.projects.iter().find(|p| chat.new_project.as_deref() == Some(p.id.as_str())).map(|p| p.title.as_str()).unwrap_or("Default project");
            let mname =
                chat.new_provider.as_deref().and_then(|pid| chat.providers.iter().find(|p| p.id == pid)).map(|p| format!("{} · {}", p.label, p.model)).unwrap_or_else(|| "Default model".into());
            ("New thread", format!("{pname} — {mname}"))
        } else if !chat.server_online {
            ("T3 Code is not running", "Open T3 Code, then write here".into())
        } else {
            ("T3 Code is ready", "Ask something, dictate, or attach your screen".into())
        };
        ui.empty(a, g::SPARKLE, title_txt, &sub_txt);
        return;
    }

    let total = t3_chat_body_height(ui, a.w);
    ui.out.stick_bottom = true;
    ui.out.body = Some((a, total));
}

fn t3_chat_body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let max_user = (a.w * 0.80).max(120.0);
    let max_ai = (a.w - 28.0).min(a.w * 0.88).max(120.0);
    let copied_idx = st.t3_chat.copied.filter(|(_, until)| std::time::Instant::now() < *until).map(|(i, _)| i);
    a.cut_top(8.0);

    for (msg_idx, m) in st.t3_chat.messages.iter().enumerate() {
        let blocks = chat_blocks_for(m);
        let is_user = m.role == smooth_core::agents::ChatRole::User;
        let max_w = if is_user { max_user } else { max_ai };
        let (bw, bh) = chat_bubble_size(ui, &blocks, max_w);
        let row = a.cut_top(bh);
        a.cut_top(CHAT_GAP);

        let bubble = if is_user {
            rect(row.right() - bw - 4.0, row.y, bw, bh)
        } else {
            let badge = rect(row.x + 2.0, row.y + 6.0, 18.0, 18.0);
            ui.p.icon(g::SPARKLE, badge, 12.5, c.ink);
            rect(row.x + 24.0, row.y, bw, bh)
        };

        if is_user {
            ui.p.fill(bubble, 16.0, c.accent.alpha(if c.dark { 0.28 } else { 0.20 }));
            ui.p.stroke(bubble, 16.0, 1.0, c.accent.alpha(0.45));
        } else {
            ui.p.fill(bubble, 16.0, c.card);
            ui.p.stroke(bubble, 16.0, 1.0, smooth_core::color::Color::WHITE.alpha(if c.dark { 0.12 } else { 0.28 }));
        }

        // Click anywhere on the bubble to copy the full message (code blocks below register on top to copy just the code!)
        let copy_spot = ui.spot(bubble, "Copy the message", 16.0, Act::T3Copy(msg_idx, m.text.clone()));
        copy_spot.tip = Some("Click to copy".into());

        let mut inner = bubble.inset(CHAT_PAD_X, CHAT_PAD_Y);
        for (b_idx, block) in blocks.iter().enumerate() {
            if b_idx > 0 {
                inner.cut_top(CHAT_BLOCK_GAP);
            }
            match block {
                smooth_core::agents::MsgBlock::Text(t) => {
                    let th = ui.p.height(t, CHAT_TEXT_SIZE, 400, inner.w).max(18.0);
                    let tr = inner.cut_top(th);
                    ui.p.text(t, tr, smooth_compose::TextStyle { size: CHAT_TEXT_SIZE, weight: 400, color: c.text, align: smooth_compose::Align::Left, wrap: true });
                }
                smooth_core::agents::MsgBlock::Code(code) => {
                    let cw = (inner.w - CHAT_CODE_PAD_X * 2.0).max(40.0);
                    let ch = ui.p.height(code, CHAT_CODE_SIZE, 400, cw).max(16.0) + CHAT_CODE_PAD_Y * 2.0;
                    let cr = inner.cut_top(ch);
                    ui.p.fill(cr, 10.0, smooth_core::color::Color::BLACK.alpha(if c.dark { 0.46 } else { 0.09 }));
                    ui.p.stroke(cr, 10.0, 1.0, smooth_core::color::Color::WHITE.alpha(if c.dark { 0.11 } else { 0.22 }));
                    ui.p.text(
                        code,
                        cr.inset(CHAT_CODE_PAD_X, CHAT_CODE_PAD_Y),
                        smooth_compose::TextStyle { size: CHAT_CODE_SIZE, weight: 400, color: c.text.alpha(0.95), align: smooth_compose::Align::Left, wrap: true },
                    );
                    let cs = ui.spot(cr, "Copy the code", 10.0, Act::T3Copy(msg_idx, code.clone()));
                    cs.tip = Some("Click to copy the code".into());
                }
            }
        }

        if copied_idx == Some(msg_idx) {
            let pw = ui.p.measure("✓ Copied", 10.5, 600) + 16.0;
            let pill = rect(bubble.right() - pw - 6.0, bubble.y + 5.0, pw, 20.0);
            ui.p.fill(pill, 10.0, c.good.alpha(0.88));
            ui.center("✓ Copied", pill, 10.5, 600, c.on_accent);
        }
    }

    let phase = t3_active_phase(st);
    if st.t3_chat.sending || matches!(phase, Some(smooth_core::agents::Phase::Working | smooth_core::agents::Phase::Question | smooth_core::agents::Phase::Approval)) {
        let row = a.cut_top(34.0);
        let (msg, col) = match phase {
            Some(smooth_core::agents::Phase::Question) => ("T3 Code is waiting for your answer", c.warn),
            Some(smooth_core::agents::Phase::Approval) => ("T3 Code needs your permission: open it", c.warn),
            _ if st.t3_chat.sending => ("Sending…", c.accent),
            _ => ("T3 Code is working…", c.accent),
        };
        let pw = (ui.p.measure(msg, 12.0, 500) + 36.0).min(row.w - 28.0);
        let pill = rect(row.x + 24.0, row.y + 2.0, pw, 28.0);
        ui.p.fill(pill, 14.0, col.alpha(0.18));
        ui.p.stroke(pill, 14.0, 1.0, col.alpha(0.42));
        let mut q = pill.inset(10.0, 0.0);
        ui.p.circle(q.cut_left(10.0).cx(), q.cy(), 3.2, col);
        q.cut_left(4.0);
        ui.text(msg, q, 12.0, 500, c.text);
    }
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    if st.cfg.ai.chat {
        title(ui, &mut a, tr("AI limits"), what);
    } else {
        // No tabs above it, so the way to its settings is here.
        let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
        ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
        title(ui, &mut a, tr("AI limits"), "");
        ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    }
    a.cut_top(4.0);
    if plans(st).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
fn custom(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    title(ui, &mut a, "Custom widgets", "");
    if st.cfg.widgets.is_empty() {
        ui.empty(a, g::BOLT, "No custom widgets", "Add [[widgets]] entries to config.toml");
        return;
    }
    for (i, w) in st.cfg.widgets.iter().enumerate() {
        let r = a.cut_top(58.0).inset(0.0, 4.0);
        ui.card(r);
        let mut q = r.inset(14.0, 0.0);
        let reading = st.readings.get(i);
        let val = match reading {
            Some(rd) if rd.ok => {
                if rd.unit.is_empty() {
                    rd.value.clone()
                } else {
                    format!("{} {}", rd.value, rd.unit)
                }
            }
            Some(_) => "—".into(),
            None => "…".into(),
        };
        let vw = ui.p.measure(&val, 15.0, 600) + 6.0;
        ui.right(&val, q.cut_right(vw), 15.0, 600, if reading.is_some_and(|rd| rd.ok) { c.text } else { c.dim });
        ui.text(&w.name, q, 13.0, 500, c.dim);
        if w.link.starts_with("https://") {
            ui.spot(r, &w.name, 14.0, Act::Url(w.link.clone()));
        }
    }
}

pub fn ai_logo(ui: &Ui, maker: &str, r: Rect) {
    let bytes: Option<&'static [u8]> = if maker.eq_ignore_ascii_case("claude") {
        Some(include_bytes!("../../assets/claude.png"))
    } else if maker.eq_ignore_ascii_case("codex") || maker.eq_ignore_ascii_case("openai") {
        Some(if ui.c.dark { include_bytes!("../../assets/openai-dark.png") } else { include_bytes!("../../assets/openai-light.png") })
    } else if maker.eq_ignore_ascii_case("antigravity") {
        Some(include_bytes!("../../assets/antigravity.png"))
    } else {
        None
    };
    if let Some(b) = bytes.and_then(embedded_logo) {
        ui.p.image_fit(&b, r, 1.0);
        return;
    }
    let app = ui.st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(maker)).or_else(|| ui.st.apps.iter().find(|a| a.name.starts_with(maker)));
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), r),
        None if super::marks::known(maker).is_some() => super::marks::draw(ui.p, maker, r.center(r.w * 0.82, r.h * 0.82), ui.c.text),
        None => letter(ui.p, &ui.c, maker, r),
    }
}

fn embedded_logo(bytes: &'static [u8]) -> Option<std::rc::Rc<smooth_compose::Bitmap>> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static CACHE: RefCell<HashMap<usize, Option<std::rc::Rc<smooth_compose::Bitmap>>>> = Default::default();
    }
    CACHE.with(|c| {
        let mut map = c.borrow_mut();
        map.entry(bytes.as_ptr() as usize).or_insert_with(|| smooth_platform::image::decode(bytes, 0).ok().map(|p| smooth_compose::Bitmap::new(p.w, p.h, p.bgra))).clone()
    })
}

/// The card of a service, with its icon. What is left of its first line, and what is below.
fn service(ui: &mut Ui, r: Rect, maker: &str) -> (Rect, Rect) {
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    let icon = h.cut_left(22.0);
    ai_logo(ui, maker, icon);
    h.cut_left(9.0);
    (h, q)
}
fn old(p: &Plan, now: i64) -> Option<String> {
    (now - p.seen > 1800).then(|| tr("Last seen {} ago").replace("{}", &span(now - p.seen)))
}
/// How full a limit is, and where an even pace would be by now.
fn limit_bar(ui: &Ui, bar: Rect, w: &Window) {
    let (c, v, ai) = (&ui.c, w.used / 100.0, &ui.st.cfg.ai);
    let (shown, round) = (ai.shown(v), bar.h / 2.0);
    ui.p.fill(bar, round, load_track(c, v));
    if shown > 0.0 {
        ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(bar.h), bar.h), round, load_color(c, v));
    }
    if let Some(g) = w.gone(utc(ui.st)) {
        let x = bar.x + bar.w * ai.shown(g);
        ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, bar.h + 4.0), 1.0, c.text.alpha(0.55));
    }
}
fn group(ui: &mut Ui, r: Rect, group: &[&Plan]) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    let (mut head, mut q) = service(ui, r, &group[0].maker);
    let named = named(group);
    if !named {
        rest(ui, &mut head, group[0], 14.0);
    }
    ui.text(&group[0].maker, head, 14.0, 600, c.text);
    for p in group {
        if named {
            let mut l = q.cut_top(LINE);
            rest(ui, &mut l, p, 13.0);
            ui.text(&p.name, l, 13.0, 600, c.text);
        }
        for pair in p.windows.chunks(2) {
            for (w, r) in pair.iter().zip(q.cut_top(PAIR).columns(2, 14.0)) {
                let w = w.current(now);
                let v = w.used / 100.0;
                let mut t = rect(r.x, r.y, r.w, 20.0);
                // There is no room to say when it will be over, only that it will be too early.
                let col = if v > 0.8 { load_color(&c, v) } else { w.runs_out(now).map_or(c.text, |_| c.warn) };
                ui.right(&percent(st.cfg.ai.shown(v)), t.cut_right(40.0), 12.5, 600, col);
                let name = window_name(&w);
                let long = ui.p.measure(&name, 12.5, 400) + 6.0;
                ui.text(&name, t.cut_left(long), 12.5, 400, c.dim);
                // Of a limit on spending the sum says more than the time.
                let more = w.money(st.cfg.ai.shown(v)).map(|m| m.text()).or_else(|| (w.resets_at > now).then(|| span(w.resets_at - now)));
                ui.text(&more.unwrap_or_default(), t, 12.0, 400, c.faint);
                limit_bar(ui, rect(r.x, r.y + 22.0, r.w, 5.0), &w);
            }
        }
        q.cut_top(NEXT);
    }
}
/// What there is to say about an account besides its limits, at the end of its line, as far as its name leaves room.
fn rest(ui: &Ui, line: &mut Rect, p: &Plan, size: f32) {
    let name = ui.p.measure(&p.name, size, 600) + 8.0;
    let c = &ui.c;
    let balance = p.balance.as_ref().map(|b| (b.text(), if b.amount > 0.0 { c.text } else { c.bad }));
    let spare = (p.spare > 0).then(|| (plural(p.spare as u64, "reset left to use", "resets left to use"), c.dim));
    for (t, col) in [balance, spare, old(p, utc(ui.st)).map(|t| (t, c.faint))].into_iter().flatten() {
        let w = ui.p.measure(&t, 12.0, 400) + 4.0;
        if line.w < name + w {
            break;
        }
        ui.right(&t, line.cut_right(w), 12.0, 400, col);
        line.cut_right(8.0);
    }
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    let (mut h, mut q) = service(ui, r, &p.maker);
    if let Some(old) = old(p, now) {
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => tr("resets in {}").replace("{}", &span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        let name = window_name(&w);
        let long = ui.p.measure(&name, 13.0, 400) + 8.0;
        ui.text(&name, t.cut_left(long), 13.0, 400, c.dim);
        if let Some(m) = w.money(shown) {
            ui.text(&words(&st.cfg.ai).replace("{}", &m.text()), t, 12.0, 400, c.faint);
        }
        limit_bar(ui, rect(l.x, l.y + 5.0, l.w, 7.0), &w);
    }
    if let Some(b) = &p.balance {
        let mut l = q.cut_top(LINE);
        let b = (b.text(), if b.amount > 0.0 { c.text } else { c.bad });
        let w = ui.p.measure(&b.0, 13.0, 600) + 4.0;
        ui.right(&b.0, l.cut_right(w), 13.0, 600, b.1);
        ui.text(tr("Balance"), l, 13.0, 400, c.dim);
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(&plural(p.spare as u64, "reset left to use", "resets left to use"), q.cut_top(LINE), 12.0, 400, c.dim);
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    let profile = Act::Url(format!("https://github.com/{user}"));
    if !user.is_empty() {
        // Also the way to see whether the name is right, as long as there is nothing else.
        let w = ui.p.measure(user, 12.5, 400) + 16.0;
        ui.spot(rect(a.right() + 8.0 - w, a.y, w, 24.0), tr("Open profile"), 8.0, profile.clone());
    }
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(4, 8.0);
    let days = |n| plural(n, "day", "days");
    for (r, (l, v)) in row.into_iter().zip([(tr("Today").into(), sum(1)), (days(7), sum(7)), (days(30), sum(30)), (tr("Streak").into(), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 11.0, r.y + 7.0, r.w - 14.0, 24.0), 18.0, 600, c.text);
        ui.text(&l, rect(r.x + 11.0, r.y + 31.0, r.w - 14.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.first_day()).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, profile).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => st.long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.first_day());
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.plate(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &pair(weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// Whether it is this window that plays. Windows only names the program, so of several it is the one with the song in its title.
fn plays(st: &State, id: &str, w: &Win) -> bool {
    st.owner.values().filter(|o| *o == id).count() < 2 || st.track.as_ref().is_some_and(|t| smooth_core::tasks::names(&w.title, &t.title))
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let st = ui.st;
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let most = abreast(st, ui.ctx);
    let rows = list.len().div_ceil(most).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % most) as f32 * 236.0, 13.0 + (n / most) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.chosen(r, 15.0, 0.18);
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player.filter(|_| plays(st, id, w)));
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd)).tip = None;
    }
    let owner = ui.st.owner.get(&w.hwnd).cloned();
    if let Some(id) = &owner {
        ui.picture(&IconRef::App(id.clone()), h.cut_left(18.0).center(17.0, 17.0));
        h.cut_left(7.0);
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    let failed = ui.st.thumb_failed.borrow().contains(&w.hwnd);
    if !failed {
        ui.plate(shot, 9.0, ui.c.card);
    }
    if failed || w.minimized {
        if failed {
            ui.p.fill(shot, 9.0, if ui.c.dark { smooth_core::color::Color::BLACK.alpha(0.38) } else { ui.c.card });
        }
        if let Some(id) = owner {
            if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
                if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                    let side = (shot.h - 16.0).min(104.0);
                    let tint = music_color(ui.st);
                    ui.wash(shot, 9.0, tint, 0.08);
                    ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                    return;
                }
            }
            ui.picture(&IconRef::App(id), shot.center(40.0, 40.0));
        }
    }
    // Always request DWM thumbnail (works for minimized windows too after Win+D).
    ui.out.thumbs.push((w.hwnd, shot));
}

pub(super) fn battery_rows_height(st: &State) -> f32 {
    BATTERY_ROW * st.device_batteries().len() as f32
}

pub(super) fn battery_rows(ui: &mut Ui, mut a: Rect) {
    let c = ui.c;
    for d in ui.st.device_batteries() {
        let row = a.cut_top(BATTERY_ROW).inset(12.0, 2.0);
        let level = d.level_label().unwrap_or_default();
        let sub = if !d.live {
            "Last known"
        } else if !d.detail.is_empty() {
            &d.detail
        } else if d.charging {
            "Charging"
        } else {
            ""
        };
        ui.info(row, &d.name, battery_row_status(d, &level));
        let mut r = row;
        let col = if d.live { c.text } else { c.dim };
        let glyph = device_battery_glyph(d);
        ui.p.icon(glyph, r.cut_left(20.0), 17.0, col);
        r.cut_left(12.0);
        if !level.is_empty() {
            let width = (ui.p.measure(&level, 12.5, 600) + 10.0).min(r.w / 3.0);
            ui.right(&level, r.cut_right(width), 12.5, 600, col);
            r.cut_right(8.0);
        }
        if sub.is_empty() {
            ui.text(&d.name, r, 13.0, 600, col);
        } else {
            ui.text(&d.name, rect(r.x, r.y + 2.0, r.w, 20.0), 13.0, 600, col);
            ui.text(sub, rect(r.x, r.y + 21.0, r.w, 16.0), 11.5, 400, c.dim);
        }
    }
}

fn battery_row_status(d: &smooth_core::battery::Peripheral, level: &str) -> String {
    let mut parts = Vec::new();
    if !level.is_empty() {
        parts.push(level);
    }
    if d.live && !d.detail.is_empty() {
        parts.push(d.detail.as_str());
    }
    if d.charging {
        parts.push("Charging");
    } else if !d.live {
        parts.push("Last known");
    }
    parts.join(", ")
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Batteries) {
        battery_rows(ui, a);
        return;
    }
    if *w == What::Widget(Island::Ai) {
        if st.t3_chat.tab == AiTab::Chat {
            t3_chat_body(ui);
            return;
        }
        if st.cfg.ai.grouped {
            for g in groups(st) {
                group(ui, a.cut_top(group_height(&g)), &g);
                a.cut_top(GAP);
            }
            return;
        }
        let all: Vec<_> = plans(st).cloned().collect();
        let now = utc(st);
        for (i, p) in all.iter().enumerate() {
            if i > 0 {
                a.cut_top(GAP);
            }
            plan(ui, a.cut_top(plan_height(p, now)), p);
        }
        return;
    }
    if *w == What::Widget(Island::Discord) {
        return super::discord::body(ui);
    }
    if *w == What::Widget(Island::Steam) {
        return super::steam::body(ui);
    }
    if *w == What::Widget(Island::Apps) {
        return more_apps(ui);
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    let items = st.shown_wallpapers();
    for row in items.chunks(3) {
        for ((p, name), r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.plate(r, 12.0, ui.c.card),
            }
            if smooth_core::wallpaper_engine::is_project(p) {
                let badge = rect(r.x + 6.0, r.bottom() - 24.0, r.w - 12.0, 18.0);
                ui.p.fill(badge, 9.0, smooth_core::color::Color::BLACK.alpha(0.58));
                let mut q = badge.inset(6.0, 0.0);
                ui.p.icon(g::PLAY, q.cut_left(12.0), 8.5, smooth_core::color::Color::WHITE);
                q.cut_left(4.0);
                ui.text(name, q, 10.5, 600, smooth_core::color::Color::WHITE);
            }
            if st.is_wall_active(p) {
                ui.p.stroke(r, 12.0, 2.5, ui.c.accent);
                let w = ui.p.measure("Active", 10.0, 600) + 12.0;
                let pill = rect(r.x + 6.0, r.y + 6.0, w, 17.0);
                ui.p.fill(pill, 8.5, ui.c.accent);
                ui.center("Active", pill, 10.0, 600, ui.c.on_accent);
            } else if st.is_wall_recent(p) {
                let w = ui.p.measure("Recent", 10.0, 600) + 12.0;
                let pill = rect(r.x + 6.0, r.y + 6.0, w, 17.0);
                ui.p.fill(pill, 8.5, smooth_core::color::Color::BLACK.alpha(0.58));
                ui.center("Recent", pill, 10.0, 600, smooth_core::color::Color::WHITE);
            }
            ui.spot(r, name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::Easel;
    use smooth_core::feeds::{Day, Sky, Weather};

    #[test]
    fn limits_fit_the_last_warning_and_scroll_only_at_the_screen_edge() {
        let mut st = example();
        st.cfg.ai.chat = false;
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let panel = What::Widget(Island::Ai);
        assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + 34.0 + 210.0);
        for i in 1..=5 {
            let w = Window { used: 87.0, resets_at: utc(&st) + 4000, length: 7200, ..Default::default() };
            st.accounts.push(Plan { id: i.to_string(), windows: vec![w], spare: 1, ..Default::default() });
            let cards = i as f32 * (26.0 + HEAD + LIMIT + 2.0 * LINE) + (i - 1) as f32 * GAP;
            assert_eq!(plans_height(&st), cards);
            assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + 34.0 + cards);
        }
        assert_eq!(size(&st, Ctx { h: 520.0, ..ctx }, &panel).1, 430.0);
        st.cfg.ai.accounts.insert("5".into(), Showing::Hidden);
        assert_eq!(plans(&st).count(), 4);
        assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + 34.0 + plans_height(&st));
    }

    #[test]
    fn accounts_of_one_service_share_a_card() {
        let mut st = example();
        st.cfg.ai.grouped = true;
        let plan = |name: &str, maker: &str, n| Plan { id: name.into(), name: name.into(), maker: maker.into(), windows: vec![Window::default(); n], ..Default::default() };
        st.accounts = vec![plan("Claude", "Claude", 3), plan("Codex", "Codex", 2), plan("Claude work", "Claude", 2)];
        assert_eq!(groups(&st).iter().map(|g| (g[0].maker.as_str(), g.len(), named(g))).collect::<Vec<_>>(), [("Claude", 2, true), ("Codex", 1, false)]);
        assert_eq!(plans_height(&st), 2.0 * (26.0 + HEAD) + GAP + 2.0 * LINE + 4.0 * PAIR + NEXT);
    }

    #[test]
    fn the_weather_fits_and_each_day_can_be_chosen() {
        let easel = Easel::new();
        let mut st = example();
        let first = Date::new(2026, 12, 24);
        let day = |i| Day { date: first.add(i), low: -20.0, high: 30.0, sky: Sky::Rain, rain: 100.0, uv: None, sun: None };
        let days: Vec<_> = (0..7).map(day).collect();
        st.weather = Some(Weather { at: (first, 0), temp: 1.0, feels: 1.0, wind: 1.0, humidity: 1.0, sky: Sky::Rain, day: true, air: None, hours: vec![], days });
        for (h, n) in [(1080.0, 7), (540.0, 6), (480.0, 4)] {
            let ctx = Ctx { apps: 10, monitor: 1, w: 960.0, h };
            let (w, tall) = size(&st, ctx, &What::Weather);
            let days: Vec<_> = easel.draw(&st, ctx, (w, tall), |ui| draw(ui, &What::Weather)).spots.into_iter().filter(|s| matches!(s.act, Act::Forecast(_))).collect();
            assert_eq!(days.len(), n, "on {h}");
            assert!(tall <= h - 90.0 && days.iter().all(|d| d.r.bottom() <= tall - PAD + 1.0));
        }
    }

    #[test]
    fn previews_of_windows_leave_the_icons_of_an_upright_bar_free() {
        use smooth_core::config::Edge;
        let mut st = example();
        for hwnd in 10..16 {
            st.owner.insert(hwnd, "Player".into());
            st.wins.push(Win { hwnd, ..st.wins[0].clone() });
        }
        let what = What::Windows("Player".into());
        for (w, cols) in [(1920.0, 4), (1080.0, 4), (900.0, 3), (720.0, 2), (400.0, 1)] {
            let ctx = Ctx { apps: 10, monitor: 1, w, h: 1920.0 };
            for (edge, off) in [(Edge::Left, 12.0), (Edge::Right, w - 12.0 - 38.0)] {
                st.cfg.bar.edge = edge;
                let s = size(&st, ctx, &what);
                assert_eq!(s.0, cols as f32 * 236.0 + 20.0, "on {w}");
                let (icon, r) = (rect(off, 900.0, 38.0, 38.0), crate::layout::above(&st, ctx, rect(off, 900.0, 38.0, 38.0), s, 10.0));
                assert!(r.x >= icon.right() || r.right() <= icon.x, "{edge:?} on {w}: {r:?}");
            }
        }
        st.cfg.bar.edge = Edge::Bottom;
        assert_eq!(size(&st, Ctx { apps: 10, monitor: 1, w: 720.0, h: 1280.0 }, &what).0, 4.0 * 236.0 + 20.0);
    }

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn whole_numbers_have_no_zero_behind_them() {
        assert_eq!([80 << 20, 900 << 20, 3 << 29, 16 << 30].map(bytes), ["80 MB", "900 MB", "1.5 GB", "16 GB"]);
        assert_eq!([0.0, 0.004, 0.06, 0.0999, 0.12].map(share), ["0%", "0.4%", "6%", "10%", "12%"]);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }

    #[test]
    fn minimized_windows_have_a_picture_too_unless_they_play() {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let gfx = smooth_compose::Gfx::new().unwrap();
        let ctx = Ctx { w: 1920.0, h: 1080.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let shown = |st: &State| {
            let (w, h) = size(st, ctx, &what);
            let mut list = vec![];
            gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
                p.inner(rect(0.0, 0.0, w, h), |p| {
                    let mut ui = Ui::new(p, st, ctx);
                    draw(&mut ui, &what);
                    list = ui.out.thumbs.iter().map(|t| t.0).collect();
                })
            })
            .unwrap();
            list
        };
        let mut st = example();
        let open = shown(&st);
        st.wins.iter_mut().for_each(|w| w.minimized = true);
        assert!(!open.is_empty());
        assert_eq!(shown(&st), open);
        // The cover of what plays says more than the window did.
        let app = st.wins[0].aumid.clone();
        st.players[1].app = app.clone();
        st.cover = Some((std::sync::Arc::new(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }), smooth_compose::Bitmap::new(1, 1, vec![255; 4]), None));
        st.track = Some(smooth_platform::media::Track {
            app,
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            shuffle: false,
            repeat: smooth_platform::media::Repeat::Off,
            can_shuffle: false,
            can_repeat: false,
            sources: 1,
            source: None,
        });
        assert!(shown(&st).is_empty());
        // Of several windows only the one that plays has it, also when that one is not shown here.
        st.owner.insert(2, "Player".into());
        st.wins.push(Win { hwnd: 2, title: "(3) SONG - Videos".into(), ..st.wins[0].clone() });
        assert_eq!(shown(&st), [1]);
        st.away = vec![2];
        assert_eq!(shown(&st), [1]);
        st.track.as_mut().unwrap().title = " ".into();
        st.away.clear();
        assert_eq!(shown(&st), [1, 2], "nobody knows which one it is");
    }
}
