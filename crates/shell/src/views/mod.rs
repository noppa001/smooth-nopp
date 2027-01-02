//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod clips;
pub mod discord;
pub mod home;
pub mod island;
pub mod marks;
pub mod menu;
pub mod note;
pub mod quick;
pub mod settings;
pub mod start;
pub mod steam;
pub mod switcher;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;
use smooth_core::config::Island;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    /// One bit for each. 32 were not enough.
    pub type Topics = u64;
    pub const CLOCK: Topics = 1;
    pub const MEDIA: Topics = 1 << 1;
    pub const SOUND: Topics = 1 << 2;
    pub const NET: Topics = 1 << 3;
    pub const POWER: Topics = 1 << 4;
    pub const CPU: Topics = 1 << 5;
    pub const APPS: Topics = 1 << 6;
    pub const ICONS: Topics = 1 << 7;
    pub const NOTES: Topics = 1 << 8;
    pub const TRAY: Topics = 1 << 9;
    pub const WEATHER: Topics = 1 << 10;
    pub const AGENDA: Topics = 1 << 11;
    pub const LISTS: Topics = 1 << 12;
    pub const TIMER: Topics = 1 << 13;
    pub const SEARCH: Topics = 1 << 14;
    pub const LIMITS: Topics = 1 << 15;
    pub const GITHUB: Topics = 1 << 16;
    pub const SCREEN: Topics = 1 << 17;
    pub const WALL: Topics = 1 << 18;
    pub const EDIT: Topics = 1 << 19;
    pub const PRIVACY: Topics = 1 << 20;
    pub const PILL: Topics = 1 << 21;
    pub const VIEW: Topics = 1 << 22;
    pub const UPDATE: Topics = 1 << 23;
    pub const PLAYERS: Topics = 1 << 24;
    pub const STEAM: Topics = 1 << 30;
    pub const T3CHAT: Topics = 1 << 31;
    pub const DISCORD: Topics = 1 << 34;
    pub const PERIPHERALS: Topics = POWER;
    pub const MEMORY: Topics = 1 << 25;
    pub const DISKS: Topics = 1 << 26;
    pub const TRAFFIC: Topics = 1 << 27;
    pub const GPU: Topics = 1 << 30;
    pub const STATS: Topics = CPU | MEMORY | DISKS | TRAFFIC | GPU;
    pub const KEYBOARD: Topics = 1 << 28;
    /// Another second on the clock of the bar, or of Home.
    pub const SECOND: Topics = 1 << 29;
    pub const LIGHTS: Topics = 1 << 32;
    /// The graphics card coming to the processor island, or leaving it.
    pub const FADE: Topics = 1 << 33;
    pub const ALL: Topics = Topics::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Player => tr("Music").into(),
        What::StartFolder(_) => st.start_folder().map_or_else(|| tr("Folder").into(), |f| f.name.clone()),
        What::Calendar => tr("Calendar").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(Menu::Reset(p)) => settings::reset(*p).0.into(),
        What::Menu(Menu::Keyboard) => tr("Keyboard language").into(),
        What::Menu(Menu::Desktops) => tr("Virtual desktops").into(),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::NotifIsland(_) => tr("Notifications").into(),
        What::Island(i) if st.stats_on(st.main).first() == Some(i) => "Computer stats".into(),
        What::Note => tr("Notifications").into(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> topic::Topics {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS | KEYBOARD | WEATHER,
        What::Island(I::Status) => CLOCK | SECOND | NET | SOUND | POWER | WEATHER | PRIVACY | KEYBOARD,
        What::Island(I::Tray) | What::Widget(I::Tray) => TRAY | ICONS,
        What::Island(I::ShowDesktop) => 0,
        What::Island(I::Desktops) => APPS,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory) => MEMORY,
        What::Island(I::Cpu) => CPU | FADE,
        What::Island(I::Gpu | I::CpuHeat | I::GpuHeat) => CPU,
        What::Island(I::Disk) => DISKS | LIGHTS,
        What::Island(I::Network) => TRAFFIC,
        What::Widget(I::Memory | I::Cpu | I::Gpu | I::CpuHeat | I::GpuHeat | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) => LIMITS | CLOCK | T3CHAT,
        What::Widget(I::Ai) => LIMITS | CLOCK | T3CHAT | EDIT | VIEW,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Island(I::Batteries) | What::Widget(I::Batteries) => PERIPHERALS,
        What::Island(I::Steam) => STEAM | ICONS,
        What::Widget(I::Steam) => STEAM | ICONS | VIEW,
        What::Island(I::Discord) => DISCORD | NOTES | ICONS,
        What::Widget(I::Discord) => DISCORD | NOTES | ICONS | VIEW,
        What::Island(I::Custom) | What::Widget(_) => VIEW,
        What::Home => PILL | PLAYERS | MEDIA | SOUND | TIMER | NOTES | ICONS | AGENDA | CLOCK | SECOND | LISTS | EDIT | VIEW | UPDATE,
        What::Player => PLAYERS | MEDIA | SOUND | ICONS | VIEW,
        What::Start | What::StartFolder(_) => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(Quick::Bluetooth | Quick::Vpn) => NET | VIEW | ICONS,
        What::Quick(_) => SOUND | NET | POWER | PRIVACY | TRAY | ICONS | VIEW | EDIT | TIMER | MEDIA | PERIPHERALS,
        What::Weather => WEATHER | VIEW,
        What::Calendar => AGENDA | CLOCK | LISTS | EDIT | VIEW,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Carried(_) => APPS | ICONS,
        What::Menu(Menu::Keyboard) => VIEW | KEYBOARD,
        What::Menu(Menu::Desktops) => VIEW | APPS,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::Note | What::NotifIsland(_) => NOTES | ICONS,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE | PLAYERS,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
    /// Where it lies among the pages of the same panel, from left to right. They slide past each other.
    pub at: i32,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades. An island has no list: what is
    /// different on it cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What, monitor: isize) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill(monitor) {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| if t.duration > 0.0 { t.title.as_str() } else { t.app.as_str() })),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                Pill::Hint => st.hint.as_ref().map_or(String::new(), |h| format!("h{}{}", h.what, h.how)),
                Pill::Idle => format!("{:?}", st.cfg.pill.at_rest),
                p => format!("{p:?}"),
            },
            // The keys come up by themselves, a little with every frame.
            if st.pill(monitor) == Pill::Media && bar::singing(st) { "words" } else { "" }.to_string() + if st.pill_lies(monitor) { " lies" } else { "" },
        ),
        What::Island(i) => (format!("{i:?}{}", keeps_row(st, monitor, *i)), String::new()),
        What::Note => (st.toast.as_ref().map_or(String::new(), |t| format!("note{}{}", t.note.id, t.note.title)), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        What::Player => ("player".into(), (st.tab == Tab::Lyrics).to_string()),
        What::Clips => (format!("clips{}", st.peek), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", start::searching(st)), String::new()),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Settings(_) if settings::finding(st) => ("settings".into(), "find".into()),
        What::Settings(p) => ("settings".into(), format!("{p:?}")),
        What::NotifIsland(seq) => (format!("ni:{seq}"), String::new()),
        What::Widget(I::Gpu) => (format!("gpu{:?}", st.gpu_tab), String::new()),
        What::Widget(I::Ai) => (
            "ai".into(),
            format!(
                "{:?}:{}:{}:{}",
                st.t3_chat.tab,
                if st.t3_chat.composing_new { "new" } else { st.t3_chat.active_thread.as_deref().unwrap_or("") },
                st.t3_chat.new_project.as_deref().unwrap_or(""),
                st.t3_chat.new_provider.as_deref().unwrap_or("")
            ),
        ),
        What::Tip(_) => ("tip".into(), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    let at = match w {
        What::Start => start::searching(st) as i32,
        What::Widget(I::Gpu) => st.gpu_tab as i32,
        _ => 0,
    };
    Key { shell, content, at }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Calendar => home::calendar_size(st, ctx),
        What::Player => home::player_size(st),
        What::Start => start::size(st, ctx),
        What::StartFolder(_) => start::folder_size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Note => note::size(st, sh),
        What::Tip(t) if t.contains('\n') => {
            let wide = t.lines().enumerate().map(|(n, l)| sh.measure(l, 12.5, if n == 0 { 600 } else { 400 }, None).0).fold(0.0, f32::max);
            (wide.min(420.0).ceil() + 26.0, 14.0 + 18.0 * t.lines().count() as f32)
        }
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(640.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::NotifIsland(seq) => island::size(st, sh, ctx, *seq),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
pub fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Corner radius of glass of that size.
pub fn radius(st: &State, what: &What, (w, h): (f32, f32)) -> f32 {
    let round = match what {
        What::Island(_) => (w.min(h) / 2.0).min(24.0),
        What::Menu(_) | What::Widget(smooth_core::config::Island::Tray) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        // Stay 1px under h/2 so CompositionRoundedRectangleGeometry never hits a zero-edge seam artifact.
        What::NotifIsland(_) => return (h / 2.0 - 1.0).max(0.0),
        What::Widget(smooth_core::config::Island::Apps) | What::Windows(_) | What::Note => 24.0,
        _ => 28.0,
    };
    round * st.cfg.look.corners / 100.0
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        // All of it stays when a panel opens: see `still`.
        What::Island(i) if keeps_row(ui.st, ui.ctx.monitor, *i) => {}
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Calendar => home::draw_calendar(ui),
        What::Player => home::draw_player(ui),
        What::Start => start::draw(ui),
        What::StartFolder(_) => start::folder(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Note => note::draw(ui),
        // A name, and more about it below.
        What::Tip(t) if t.contains('\n') => {
            let mut a = ui.p.area().inset(12.0, 7.0);
            for (n, l) in t.lines().enumerate() {
                let (weight, color) = if n == 0 { (600, ui.c.text) } else { (400, ui.c.dim) };
                ui.text(l, a.cut_top(18.0), 12.5, weight, color);
            }
        }
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::NotifIsland(seq) => island::draw(ui, *seq),
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

pub use bar::singing;
/// What stays in its place while pages slide past each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Still {
    /// The search. `draw` leaves room for it.
    Field,
    /// What the buttons of an island lie on while that is a panel.
    Row,
    /// The frame around one of them.
    Marker,
    /// One of the buttons of an island, also while that is a panel.
    Button(usize),
    /// The top of a panel with tabs. Only what is below slides from one to the other.
    Head,
}
/// `row`: whether the panel has the buttons of its island.
pub fn still(st: &State, sh: &Shared, ctx: Ctx, w: &What, row: bool) -> Vec<Still> {
    let mut all: Vec<_> = match w {
        _ if row || matches!(w, What::Island(i) if keeps_row(st, ctx.monitor, *i)) => {
            [Still::Row, Still::Marker].into_iter().chain((0..bar::buttons(st, sh, ctx, row_of(st, ctx.monitor, w), None).len()).map(Still::Button)).collect()
        }
        What::Start => vec![Still::Field],
        _ => vec![],
    };
    all.extend((*w == What::Widget(Island::Gpu)).then_some(Still::Head));
    all
}
pub fn draw_still(ui: &mut Ui, s: Still, w: &What) {
    match s {
        Still::Field => start::field(ui),
        Still::Row => bar::capsule(ui),
        Still::Marker => bar::marker(ui, w),
        Still::Button(i) => bar::button(ui, w, i),
        Still::Head => widgets::head(ui),
    }
}
/// All of it in one picture.
pub fn draw_all(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        _ => draw(ui, w),
    }
    if *w == What::Start {
        start::field(ui);
    }
    if *w == What::Widget(Island::Gpu) {
        widgets::head(ui);
    }
}
/// How wide the panels with those buttons are.
pub const PANEL: f32 = 400.0;
/// Whether an island has several buttons, each with a panel of its own.
pub fn has_buttons(st: &State, monitor: isize, i: Island) -> bool {
    matches!(i, Island::Status | Island::Discord) || st.stats_on(monitor).first() == Some(&i)
}
/// Whether an island keeps its buttons in sight when it turns into a panel. On an upright bar none does, and the buttons,
/// which stand below each other there, are part of its own picture.
pub fn keeps_row(st: &State, monitor: isize, i: Island) -> bool {
    !st.cfg.bar.edge.upright() && has_buttons(st, monitor, i)
}
/// The island whose buttons a panel keeps, if it keeps any.
pub fn row_of(st: &State, monitor: isize, w: &What) -> Island {
    match w {
        What::Island(i) => *i,
        What::Widget(i) => st.host(*i, monitor),
        _ => Island::Status,
    }
}
/// How large an island gets when it turns into a panel.
pub fn grown(st: &State, sh: &Shared, ctx: Ctx, i: Island, w: &What) -> (f32, f32) {
    if !keeps_row(st, ctx.monitor, i) {
        return size(st, sh, ctx, w);
    }
    let (s, row) = (size(st, sh, Ctx { h: ctx.h - bar::H, ..ctx }, w), bar::size(st, sh, ctx, i));
    // All of them are as wide, so nothing moves aside when one takes the place of another.
    (s.0.max(row.0 + bar::LIFT * 2.0).max(PANEL), s.1 + row.1 + bar::LIFT)
}

pub use home::{crowded_out, day, day_row};
/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home | What::Player => home::body(ui),
        What::Start => start::body(ui),
        What::StartFolder(_) => start::folder_body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Menu(m) => menu::body(ui, m),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_live_media_title_change_stays_on_the_same_page() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let mut call = crate::state::tests::track("chrome", true);
        call.duration = 0.0;
        st.track = Some(call);
        let pill = |st: &State| key(st, &What::Island(smooth_core::config::Island::Pill), 0);
        let first = pill(&st);
        st.track.as_mut().unwrap().title = "Call 2".into();
        assert_eq!(change(&first, &pill(&st)), Change::InPlace, "live metadata changes update the same surface");
        st.track.as_mut().unwrap().app = "meet".into();
        assert_eq!(change(&first, &pill(&st)), Change::Page, "another app is another source");
        st.track = Some(crate::state::tests::track("player", true));
        let song = pill(&st);
        st.track.as_mut().unwrap().title = "Another song".into();
        assert_eq!(change(&song, &pill(&st)), Change::Page, "a new finite track still cross-fades");
    }
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home, 0);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home, 0);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home, 0)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General), 0), &key(&st, &What::Settings(Page::Look), 0)), Change::Content);
        let clips = key(&st, &What::Clips, 0);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips, 0)), Change::Content);
        let start = key(&st, &What::Start, 0);
        st.start_folder = Some(1);
        assert_eq!(change(&start, &key(&st, &What::Start, 0)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main), 0), &key(&st, &What::Quick(Quick::Wifi), 0)), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0), 0), &key(&st, &What::Welcome(1), 0)), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General), 0)), Change::Page);
        let tip = |t: &str| What::Tip(t.into());
        assert_eq!(change(&key(&st, &tip("12 MB/s"), 0), &key(&st, &tip("13 MB/s"), 0)), Change::InPlace);
        assert!(flows(&tip("#ff0000"), &tip("#ff0011")) && !flows(&tip("One icon"), &tip("Another")));
        let pill = |st: &State, monitor| key(st, &What::Island(smooth_core::config::Island::Pill), monitor);
        st.track = Some(crate::state::tests::track("player", true));
        let plain = pill(&st, 1);
        st.keys = Some(Keys { monitor: 1, width: 200.0, hold: false, up: 0.5, leaves: false });
        assert_eq!((change(&plain, &pill(&st, 1)), change(&plain, &pill(&st, 2))), (Change::InPlace, Change::InPlace));
        // The words take the place of the title, and that of the next line is no news.
        let line = |at| smooth_core::lyrics::Line { at, text: "La".into() };
        st.lyrics = Some([line(0.0), line(1.0)].into());
        let words = pill(&st, 2);
        assert_eq!((change(&plain, &words), change(&words, &pill(&st, 1))), (Change::Content, Change::InPlace));
        st.track.as_mut().unwrap().position = 1.5;
        assert_eq!(change(&words, &pill(&st, 2)), Change::InPlace);
    }
    #[test]
    fn the_search_lies_right_of_the_start_menu_and_is_as_wide() {
        use crate::state::Field;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (start, wide) = (key(&st, &What::Start, 0), start::size(&st, ctx).0);
        // Only spaces are not a search yet.
        for (text, at) in [(" ", 0), ("a", 1), ("ab", 1)] {
            st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new(text));
            let now = key(&st, &What::Start, 0);
            assert_eq!((now.at, change(&start, &now) == Change::Page), (at, at == 1));
            assert_eq!(start::size(&st, ctx).0, wide);
        }
    }
}
