//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use crate::ask::{self, Audience, Outcome, Who};
use smooth_core::agents::{Agent, ChatMessage, Maker, Project, ProviderOption};
use smooth_core::color::Color;
use smooth_core::config::{Ai, Config, DiskSpeed, Tool, WidgetCfg};
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::live::{self, Area, Pace, Rush};
use smooth_core::lyrics::{self, Song};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, picture_sum, read_text, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_core::widgets::{self, Reading};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Which of several answers to the same question counts. A slow one may arrive after a newer one, or after what it is
/// about was removed from the settings. Each answer carries the number of its question.
pub struct Turn(AtomicU64);
impl Turn {
    /// Another question: answers to the ones before no longer count.
    pub fn next(&self) -> u64 {
        self.0.fetch_add(1, SeqCst) + 1
    }
    pub fn counts(&self, turn: u64) -> bool {
        self.0.load(SeqCst) == turn
    }
}
pub static WEATHER: Turn = Turn(AtomicU64::new(0));
pub static TOWNS: Turn = Turn(AtomicU64::new(0));
pub static CALENDARS: Turn = Turn(AtomicU64::new(0));
pub static GITHUB: Turn = Turn(AtomicU64::new(0));
pub static DOCUMENTS: Turn = Turn(AtomicU64::new(0));

/// Everything that arrives from other threads. A number in front is the turn it belongs to.
pub enum Msg {
    /// What is pinned in the Start menu of Windows, if it tells.
    StartPins(Option<Vec<smooth_core::tasks::Shortcut>>),
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    /// Recordings of the song with that key; `None` if nobody answered.
    Songs(String, Option<Vec<Song>>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    /// A key has changed the brightness, or could do no more.
    Brightness(u8),
    Net(os::net::Net),
    PeripheralBatteries(Vec<smooth_core::battery::Peripheral>),
    /// A Bluetooth device has connected or left.
    Device,
    Screens(Vec<os::power::Screen>),
    Schemes((Option<os::power::Mode>, Vec<os::power::Plan>)),
    InUse(os::privacy::InUse),
    /// Windows is in Xbox mode, or no longer.
    Xbox(bool),
    Keyboard(os::keyboard::Now),
    Desks(os::desks::Desks),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Numbers(os::badges::Numbers),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>, Option<os::gpu::Card>, Option<Vec<os::stats::NetApp>>),
    /// The lights of the drives, and whether one was busy enough lately for the island to show.
    Lights(Vec<os::stats::Light>, bool),
    Copied(Copied),
    /// Pictures dropped on the bar that were no files, and the text that came with them.
    Brought(Vec<Copied>, Option<String>),
    Downloaded(os::downloads::Download),
    /// The files that browsers are loading.
    Loading(Vec<smooth_core::downloads::Loading>),
    /// Can Windows read words in pictures?
    Reads(bool),
    /// The words in a picture, or what went wrong.
    Words(Result<String, String>),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    /// The program behind this notification knows of the click, or cannot be told.
    Clicked(u32),
    /// Nobody was there to hear of the click on a notification of that app.
    Unheard(String),
    /// An app with that name could not open what was dropped on it.
    NotOpened(String),
    /// To be pinned to the bar behind that app, or first of all.
    Dropped(Vec<smooth_core::tasks::Shortcut>, Option<String>),
    /// A file that could not be written.
    NotSaved(PathBuf),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    Steam(smooth_core::steam::Library),
    Discord(os::discord::Answer),
    /// Steam has written something down.
    SteamChanged,
    /// Something was written in our own folder, by us or by somebody else.
    DataChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    /// What is pinned to the Windows 11 Start menu.
    WindowsPins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    /// The last files of the app whose menu was opened.
    Documents(u64, Vec<String>),
    Files(String, Vec<os::files::Hit>),
    Weather(u64, Option<Weather>),
    Towns(u64, Vec<Town>),
    /// Latitude and longitude of this computer, if Windows tells.
    Here(u64, Option<(f64, f64)>),
    Events(u64, Vec<Event>),
    Github(u64, Vec<(Date, u8, u32)>),
    Readings(Vec<Reading>),
    Mouse(Option<os::mouse::Mouse>),
    Download(Option<smooth_core::download::Progress>, Option<Arc<Pixels>>),
    Limits(Vec<Plan>, Found),
    /// One of the programs has answered, or a file with limits was written.
    MoreLimits,
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The agents of a program, if they could be read, and the files that tell about them where they are not always the same.
    Agents(Maker, Option<Vec<Agent>>, Vec<PathBuf>),
    /// Snapshot for the attached T3 Code taskbar chat drawer.
    T3Snapshot {
        threads: Vec<Agent>,
        projects: Vec<Project>,
        providers: Vec<ProviderOption>,
        thread_id: Option<String>,
        messages: Vec<ChatMessage>,
        server_online: bool,
    },
    /// Outcome of sending a message or starting a new thread via `t3`.
    T3Sent(Result<Option<String>, String>),
    /// Captured desktop screenshot path ready to attach to the next T3 Code message.
    T3Captured(Option<String>),
    /// Live WinRT speech dictation event (no OS popup).
    T3Speech(os::speech::Event),
    /// The desktop picture of every screen, the accent colour of the main one, blurred pictures for the glass, and sharper unblurred
    /// ones for Liquid Glass.
    Wallpaper(Vec<(isize, Pixels)>, Option<Color>, Vec<(isize, Pixels)>, Vec<(isize, Pixels)>),
    /// The wallpaper may have changed.
    DesktopChanged,
    /// Live refreshed desktop frame(s) for Liquid Glass refraction without full restyle/repaint.
    GlassFrame(Vec<GlassPiece>),
    Wallpapers(Vec<(String, String)>, Vec<String>, Vec<String>, bool, bool),
    ChosenIcon(String, String),
    /// The drives that can be pulled out.
    Drives(Vec<os::drives::Drive>),
    /// Whether that one may be pulled out now.
    Ejected(os::drives::Drive, bool),
    /// What is in the recycle bin now.
    Recycled(String),
    ChosenTool(Tool, String),
    /// The settings are in the file the user chose, or what went wrong.
    Kept(Result<(), String>),
    /// Settings from such a file; `None` if there are none in it.
    Loaded(Option<Box<Config>>),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        self.wake();
    }
    pub fn wake(&self) {
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// How many handles, the handles, and how long at most in milliseconds. 0 is the next frame.
type Clock = unsafe extern "system" fn(u32, *const isize, u32) -> u32;
/// Only Windows 11 has it, so it cannot be linked.
fn compositor_clock() -> Option<Clock> {
    use windows::core::{s, w};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    unsafe {
        let lib = LoadLibraryExW(w!("dcomp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let f = GetProcAddress(lib, s!("DCompositionWaitForCompositorClock"))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Clock>(f))
    }
}

/// Waits for the next frame of the monitor, whatever its rate is.
pub struct NextFrame(Option<Clock>);
impl NextFrame {
    pub fn new() -> NextFrame {
        NextFrame(compositor_clock())
    }
    pub fn wait(&self) {
        let start = Instant::now();
        // `DwmFlush` waits for the next time that something is drawn, and that may be a frame later.
        let ok = self.0.is_some_and(|wait| unsafe { wait(0, std::ptr::null(), 100) } == 0) || unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_ok();
        // It returns at once when there is nothing to wait for.
        if !ok || start.elapsed() < Duration::from_micros(50) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// Wakes the interface once for every frame of the monitor while something moves. The timers of Windows are too coarse
/// for that: they come 64 times a second.
pub struct Frames(Sender<()>);
impl Frames {
    pub fn new(link: &Link) -> Frames {
        let (tx, rx) = channel::<()>();
        let link = link.clone();
        thread("frames", move || {
            let clock = NextFrame::new();
            while rx.recv().is_ok() {
                clock.wait();
                // However often it was asked for meanwhile.
                while rx.try_recv().is_ok() {}
                smooth_compose::glass::FRAMES.fetch_add(1, SeqCst);
                link.wake();
            }
        });
        Frames(tx)
    }
    /// The next one matters.
    pub fn next(&self) {
        let _ = self.0.send(());
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<(String, Option<isize>)>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<(String, Option<isize>)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok((key, window)) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key, window);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String, window: Option<isize>) {
        let _ = self.0.send((key, window));
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let (reader, mut sequence) = (os::clipboard::reader(), 0);
        while rx.recv().is_ok() {
            // Some programs clear it first and open it again to fill it, and would find us in the way.
            std::thread::sleep(Duration::from_millis(20));
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let mut from = os::clipboard::owner_program().unwrap_or_default();
            // The Snipping Tool gives up saving its file when somebody opens the clipboard before it is done.
            if is_shot(&from, os::keys::since_snip()) {
                os::clipboard::settle();
                // Something else may have been copied meanwhile.
                from = os::clipboard::owner_program().unwrap_or(from);
            }
            let shot = || is_shot(&from, os::keys::since_snip());
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(reader, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, shot()),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), shot()),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// Keep pictures that came as the bytes of a file. Whatever cannot be read is left out.
pub fn bring(link: &Link, pictures: Vec<Vec<u8>>, text: Option<String>) {
    let link = link.clone();
    thread("bring", move || {
        let one = |b: &Vec<u8>| {
            let png = b.starts_with(b"\x89PNG").then_some(&b[..]);
            // Never a screenshot, whatever was pressed a moment ago.
            keep_picture(&os::image::decode(b, 0).ok()?, png, false)
        };
        link.send(Msg::Brought(pictures.iter().filter_map(one).collect(), text));
    });
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, shot: bool) -> Option<Copied> {
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = picture_sum(p.w, p.h, &p.bgra);
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = Some(old).filter(|o| o.exists()).or_else(there).unwrap_or_else(|| {
        let what = if shot { tr("Screenshot") } else { tr("Picture") };
        own.join(format!("{what} {}.png", date::stamp(os::util::local_now())))
    });
    let bytes = match os::vault::read(&path) {
        Ok(b) => b.len(),
        // Not there yet, or sealed with a key that is gone.
        Err(_) => {
            let b = png.map_or_else(|| os::image::png(p), |b| Ok(b.to_vec())).ok()?;
            let n = b.len();
            smooth_core::store::write_atomic(&path, &os::vault::seal(b)).ok()?;
            n
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: bytes as u64, shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

#[derive(Clone, Copy)]
pub struct StatsAsk {
    pub disks: bool,
    pub disk_activity: bool,
    pub gpu: bool,
    /// Also how much each program asks of it.
    pub programs: bool,
    /// The temperature of the processor, and of the graphics card.
    pub heat: (bool, bool),
    /// Also what the driver of the graphics card tells.
    pub card: bool,
    /// Also which programs take the most.
    pub top: bool,
    pub net_apps: bool,
}

pub fn reads(link: &Link) {
    let link = link.clone();
    thread("reads", move || link.send(Msg::Reads(os::ocr::ready())));
}
pub fn words(link: &Link, path: String) {
    let link = link.clone();
    thread("words", move || link.send(Msg::Words(os::ocr::read(&path).map(|l| read_text(&l)).map_err(|e| e.message()))));
}

/// Measures the computer when asked.
pub fn stats(link: &Link) -> Sender<Option<StatsAsk>> {
    let (tx, rx) = channel::<Option<StatsAsk>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        // Kept only while it is looked at: none yet, or none that could be found.
        let mut card: Option<Option<os::gpu::Reader>> = None;
        while let Ok(mut ask) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                ask = next;
            }
            let Some(ask) = ask else {
                // Nobody looks any more. What it holds is given back.
                (s, card) = (os::stats::Sampler::default(), None);
                continue;
            };
            if s.stale() {
                // A load needs two looks, and nobody wants to wait for the next one.
                s.sample(ask.disks, ask.disk_activity, ask.gpu, ask.programs, ask.heat);
                if ask.top {
                    s.top(0);
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            let now = s.sample(ask.disks, ask.disk_activity, ask.gpu, ask.programs, ask.heat);
            let list = ask.top.then(|| s.top(6));
            if list.is_none() {
                s.clear_top();
            }
            if !ask.card {
                card = None;
            }
            let told = ask.card.then(|| card.get_or_insert_with(os::gpu::Reader::new).as_mut().map(|r| r.read())).flatten();
            let net = if ask.net_apps {
                Some(s.net_apps(6))
            } else {
                s.clear_net();
                None
            };
            link.send(Msg::Stats(now, list, told, net));
        }
    });
    tx
}

#[derive(Clone, Copy, PartialEq)]
pub struct Watch {
    /// How busy a drive has to be, 0–1.
    pub level: f32,
    /// The same for heavy load.
    pub hot: f32,
    /// With every read and write, not a second on and a second off.
    pub live: bool,
    /// One light for all of them.
    pub one: bool,
    /// Whether there are lights to be seen at all.
    pub lamps: bool,
    /// How busy a drive has to be for the island to show, 0–1.
    pub show: f32,
    pub speed: DiskSpeed,
}
/// Watches the drives while it is told to, and tells only what changes.
pub fn lights(link: &Link) -> Sender<Option<Watch>> {
    use std::sync::mpsc::RecvTimeoutError::*;
    let (tx, rx) = channel::<Option<Watch>>();
    let link = link.clone();
    thread("lights", move || {
        let mut watch: Option<Watch> = None;
        let mut lights = os::stats::Lights::default();
        let mut told = None;
        // The island stays a while, so that the bar does not keep moving.
        const STAY: Duration = Duration::from_secs(10);
        let mut busy: Option<Instant> = None;
        let mut fast: std::collections::HashMap<char, Instant> = Default::default();
        // Calm: a look every two seconds, and between two looks the light goes off and on by itself, faster for a drive with hardly a pause.
        const LOOK: u64 = 2000;
        let mut seen: Vec<os::stats::Light> = vec![];
        let (mut step, mut steps) = (0, 1);
        loop {
            let next = match watch {
                Some(w) => rx.recv_timeout(Duration::from_millis(if w.live && w.lamps { 125 } else { LOOK / steps })),
                None => rx.recv().map_err(|_| Disconnected),
            };
            match next {
                Ok(w) => {
                    watch = w;
                    (lights, told, busy, fast) = Default::default();
                    (step, steps) = (0, 1);
                }
                Err(Disconnected) => return,
                Err(Timeout) => step = (step + 1) % steps,
            }
            let Some(w) = watch else { continue };
            if step == 0 {
                let (all, load) = lights.look(w.level, w.hot, if w.live { 8 } else { 1 });
                if load >= w.show {
                    busy = Some(Instant::now());
                }
                seen = if w.lamps { all } else { vec![] };
                if w.one && w.lamps {
                    seen = together(&seen);
                }
                for l in &mut seen {
                    if l.lit && l.hot {
                        fast.insert(l.letter, Instant::now());
                    }
                    let shown = w.speed == DiskSpeed::Always || w.speed == DiskSpeed::Busy && fast.get(&l.letter).is_some_and(|t| t.elapsed() < STAY);
                    l.speed = l.speed.filter(|_| shown);
                }
                steps = blinks(w.live, &seen);
            }
            let now = seen.iter().map(|l| os::stats::Light { lit: l.lit && step % 2 == 0, ..*l }).collect::<Vec<_>>();
            let now = (now, busy.is_some_and(|t| t.elapsed() < STAY));
            if told.as_ref() != Some(&now) {
                link.send(Msg::Lights(now.0.clone(), now.1));
                told = Some(now);
            }
        }
    });
    tx
}

/// One light that stands for all drives.
fn together(seen: &[os::stats::Light]) -> Vec<os::stats::Light> {
    vec![os::stats::Light { letter: ' ', lit: seen.iter().any(|l| l.lit), hot: seen.iter().any(|l| l.lit && l.hot), speed: Some(seen.iter().filter_map(|l| l.speed).sum()) }]
}
/// Into how many parts, on and off in turn, the time between two looks is cut.
fn blinks(live: bool, seen: &[os::stats::Light]) -> u64 {
    if live || !seen.iter().any(|l| l.lit) {
        1
    } else if seen.iter().any(|l| l.lit && l.hot) {
        8
    } else {
        2
    }
}
#[test]
fn a_busy_drive_blinks_faster() {
    let l = |lit, hot| os::stats::Light { letter: 'C', lit, hot, speed: Some(1.5) };
    assert_eq!(blinks(false, &[l(false, false)]), 1);
    assert_eq!(blinks(false, &[l(true, false), l(false, true)]), 2);
    assert_eq!(blinks(false, &[l(true, false), l(true, true)]), 8);
    assert_eq!(blinks(true, &[l(true, true)]), 1);
    // Heavy load below the level of the light is none for the one light either.
    let one = together(&[l(true, false), l(false, true)]);
    assert!(one.len() == 1 && one[0].lit && !one[0].hot && one[0].speed == Some(3.0));
}

static APPS: AtomicU64 = AtomicU64::new(0);
/// `folders`: also those of the Start menu.
pub fn apps(link: &Link, folders: bool) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        if folders {
            os::apps::sort_into_folders(&mut v);
        }
        let games = os::apps::steam();
        fn key(a: &os::apps::App) -> (&str, &str) {
            (&a.id, &a.name)
        }
        let shortcuts = smooth_core::tasks::steam_shortcuts(v.iter().map(key), games.iter().map(key));
        for (g, shortcut) in games.into_iter().zip(shortcuts) {
            // Keep the Start shortcut and let the manifest supply the game folder.
            if let Some(i) = shortcut {
                let a = &mut v[i];
                if a.id == g.id && a.place.is_empty() {
                    a.place = g.place;
                }
            } else {
                v.push(g);
            }
        }
        v.sort_by_cached_key(|a| smooth_core::search::plain(&a.name));
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
pub fn drives(link: &Link) {
    let link = link.clone();
    thread("drives", move || link.send(Msg::Drives(os::drives::list())));
}
pub fn eject(link: &Link, d: os::drives::Drive) {
    let link = link.clone();
    thread("eject", move || {
        let done = os::drives::eject(&d);
        link.send(Msg::Ejected(d, done));
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn steam(link: &Link) {
    let link = link.clone();
    thread("steam", move || link.send(Msg::Steam(os::steam::library())));
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
/// Ask Windows what is pinned in its Start menu.
pub fn start_pins(link: &Link) {
    let link = link.clone();
    thread("start-pins", move || link.send(Msg::StartPins(os::apps::start_pins())));
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn documents(link: &Link, id: String) {
    let (link, turn) = (link.clone(), DOCUMENTS.next());
    thread("documents", move || link.send(Msg::Documents(turn, os::jumps::recent(&id))));
}
/// Without this one, and with the next in its place.
pub fn forget_recent(link: &Link, path: String) {
    let link = link.clone();
    thread("recent", move || {
        os::apps::forget_recent(&path);
        link.send(Msg::Recent(os::apps::recent(6)))
    });
}
pub fn wallpapers(link: &Link, use_engine: bool) {
    let link = link.clone();
    thread("wallpapers", move || {
        let active = os::wallpaper::active_all();
        if !use_engine {
            let list = os::wallpaper::choices_named(120, 60);
            link.send(Msg::Wallpapers(list, active, vec![], false, false));
            return;
        }
        let (installed, running) = os::wallpaper_engine::status();
        let recent = os::wallpaper_engine::recent_projects();
        let list = if running { os::wallpaper_engine::choices(120) } else { os::wallpaper::choices_named(120, 60) };
        link.send(Msg::Wallpapers(list, active, recent, installed, running));
    });
}

static QUERY: AtomicU64 = AtomicU64::new(0);
static FILES_TX: Mutex<Option<Sender<(u64, String, bool)>>> = Mutex::new(None);

pub fn files(link: &Link, query: String, everything: bool) {
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    let mut slot = FILES_TX.lock().unwrap();
    let sent = slot.as_ref().is_some_and(|tx| tx.send((turn, query.clone(), everything)).is_ok());
    if sent {
        return;
    }
    let (tx, rx) = channel::<(u64, String, bool)>();
    let _ = tx.send((turn, query, everything));
    *slot = Some(tx);
    drop(slot);
    let link = link.clone();
    thread("files", move || {
        use std::collections::HashSet;
        const MAX: usize = 8;
        let mut session = os::files::Session::new();
        while let Ok(mut job) = rx.recv() {
            // Drain straight to the newest queued query if typing moved ahead.
            while let Ok(newer) = rx.try_recv() {
                job = newer;
            }
            let (turn, query, everything) = job;
            let current = || QUERY.load(SeqCst) == turn;
            if !current() {
                continue;
            }
            if let Some(hits) = everything.then(|| os::files::everything(&query, MAX)).flatten() {
                if current() {
                    link.send(Msg::Files(query, hits));
                }
                continue;
            }
            let mut hits = session.search(&query, MAX).unwrap_or_default();
            let mut seen: HashSet<String> = hits.iter().map(|h| h.path.to_ascii_lowercase()).collect();
            if current() && !hits.is_empty() {
                link.send(Msg::Files(query.clone(), hits.clone()));
            }
            // Second pass: indexed file contents/metadata when name hits did not fill the list.
            if hits.len() < MAX && current() {
                let more = session.search_content(&query, MAX - hits.len());
                let mut added = false;
                for h in more {
                    if hits.len() >= MAX {
                        break;
                    }
                    if seen.insert(h.path.to_ascii_lowercase()) {
                        hits.push(h);
                        added = true;
                    }
                }
                if added && current() {
                    link.send(Msg::Files(query.clone(), hits.clone()));
                }
            }
            // Third pass: fast bounded scan of user folders for unindexed profiles or brand-new files.
            if hits.len() < MAX && current() {
                let more = os::files::scan_fallback(&query, MAX - hits.len(), &seen, &|| !current());
                if !more.is_empty() && current() {
                    hits.extend(more);
                    link.send(Msg::Files(query.clone(), hits.clone()));
                }
            }
            if hits.is_empty() && current() {
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town, air: bool) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,uv_index_max,sunrise,sunset&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let air = air.then(|| format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={:.3}&longitude={:.3}&current=european_aqi,us_aqi", t.lat, t.lon));
    let (link, turn) = (link.clone(), WEATHER.next());
    thread("weather", move || {
        let mut w = os::web::get(&url).ok().and_then(|j| feeds::weather(&j));
        if let (Some(w), Some(air)) = (&mut w, air) {
            w.air = os::web::get(&air).ok().and_then(|j| feeds::air(&j));
        }
        link.send(Msg::Weather(turn, w))
    });
}
pub fn songs(link: &Link, key: String, url: String) {
    let link = link.clone();
    thread("lyrics", move || {
        let found = match os::web::get(&url) {
            Ok(j) => Some(lyrics::songs(&j)),
            Err(e) if os::web::missing(&e) => Some(vec![]),
            Err(_) => None,
        };
        link.send(Msg::Songs(key, found))
    });
}
pub fn towns(link: &Link, name: &str) {
    // It knows `zh`, but not `zh-tw`.
    let lang = smooth_core::i18n::language_code().split('-').next().unwrap_or("en");
    let (link, turn, names) = (link.clone(), TOWNS.next(), feeds::town_names(name));
    thread("towns", move || {
        let ask = |name: &String| {
            let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=50&language={lang}&name={}", smooth_core::search::encode(name));
            Some(feeds::towns(&os::web::get(&url).ok()?, name)).filter(|t| !t.is_empty())
        };
        link.send(Msg::Towns(turn, names.iter().find_map(ask).unwrap_or_default()));
    });
}
pub fn here(link: &Link) {
    let (link, turn) = (link.clone(), TOWNS.next());
    thread("here", move || link.send(Msg::Here(turn, os::place::here().ok())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    // Many years of appointments can be longer than other documents.
    const LARGEST: usize = 32 << 20;
    let (link, turn) = (link.clone(), CALENDARS.next());
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        let mut keep = std::collections::HashSet::new();
        for u in &urls {
            let local = std::path::Path::new(u).is_file();
            let name = format!("{:016x}.ics", hash(u));
            let copy = dir.join(&name);
            let text = if local {
                ics::read_file(std::path::Path::new(u), LARGEST).unwrap_or_default()
            } else {
                keep.insert(name);
                match os::web::get_up_to(u, LARGEST) {
                    Ok(t) if ics::whole(&t) => {
                        let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                        t
                    }
                    _ => std::fs::read_to_string(&copy).unwrap_or_default(),
                }
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        // Remove cached copies of calendars that were removed from settings.
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.ends_with(".ics") && !keep.contains(&name) {
                let _ = std::fs::remove_file(e.path());
            }
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(turn, all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let (link, turn) = (link.clone(), GITHUB.next());
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(turn, feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it about an account; the usual one has no name.
pub fn claude_file(account: &str) -> PathBuf {
    data_dir().join(if account.is_empty() { "claude.json".into() } else { format!("claude-{account}.json") })
}
fn age(p: &Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// A change to local sign-in state can mean a different account.
    pub codex_since: Option<i64>,
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// The same for Orca.
    pub orca: Option<usize>,
    /// The Claude app writes its limits down here.
    pub claude: bool,
    /// Whether the Antigravity CLI (`agy`) is installed on this PC.
    pub antigravity: bool,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
    /// GitHub Copilot has been used on this PC, and OpenCode.
    pub copilot: bool,
    pub opencode: bool,
    /// What came of asking Claude Code and Codex.
    pub asked: [Outcome; 2],
}

pub fn agents(link: &Link, by: Maker) {
    let link = link.clone();
    thread("agents", move || {
        let (all, files) = match by {
            Maker::T3 => (os::agents::root().and_then(|r| os::agents::read(&r)).map(|r| smooth_core::agents::agents(&r, by)), vec![]),
            Maker::OpenCode => (os::opencode::database().and_then(|f| os::opencode::read(&f)).map(|r| smooth_core::agents::agents(&r, by)), vec![]),
            Maker::Copilot => os::copilot::root().map(|r| os::copilot::read(&r)).map_or((None, vec![]), |(all, files)| (Some(all), files)),
        };
        link.send(Msg::Agents(by, all, files));
    });
}
pub fn t3_load(link: &Link, active_thread: Option<String>) {
    let link = link.clone();
    thread("t3-load", move || {
        let Some(root) = os::agents::root() else {
            link.send(Msg::T3Snapshot { threads: vec![], projects: vec![], providers: vec![], thread_id: None, messages: vec![], server_online: false });
            return;
        };
        let server_online = os::agents::server_running(&root);
        let threads = os::agents::read_recent(&root, 8).map(|r| smooth_core::agents::agents(&r, Maker::T3)).unwrap_or_default();
        let projects = os::agents::read_projects(&root).unwrap_or_default();
        let providers = os::agents::read_providers(&root);
        let chosen = active_thread.filter(|id| threads.iter().any(|t| &t.id == id)).or_else(|| threads.first().map(|t| t.id.clone()));
        let messages = chosen.as_deref().and_then(|id| os::agents::read_messages(&root, id, 24)).unwrap_or_default();
        link.send(Msg::T3Snapshot { threads, projects, providers, thread_id: chosen, messages, server_online });
    });
}
pub fn t3_send(link: &Link, thread_id: Option<String>, project_id: Option<String>, provider: Option<(String, String)>, message: String) {
    let link = link.clone();
    thread("t3-send", move || {
        let Some(root) = os::agents::root() else {
            link.send(Msg::T3Sent(Err("T3 Code was not found on this PC".into())));
            return;
        };
        let res = match thread_id {
            Some(id) => os::agents::send_message(&root, &id, &message).map(|()| None),
            None => {
                let proj = project_id.or_else(|| os::agents::read_projects(&root).and_then(|v| v.into_iter().next().map(|p| p.id))).unwrap_or_else(|| ".".into());
                let prov_ref = provider.as_ref().map(|(id, m)| (id.as_str(), m.as_str()));
                os::agents::start_thread(&root, &proj, prov_ref, &message).map(Some)
            }
        };
        link.send(Msg::T3Sent(res));
    });
}
/// Pictures for T3 Code stay for a day: it reads them after they are sent.
fn old_pictures() {
    for f in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let ours = f.file_name().to_str().is_some_and(|n| n.starts_with("smooth-t3-screen-") && n.ends_with(".png"));
        let old = || f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(86400)));
        if ours && old() {
            let _ = std::fs::remove_file(f.path());
        }
    }
}
pub fn t3_capture(link: &Link, x: i32, y: i32, w: i32, h: i32, exclude: Vec<isize>) {
    let link = link.clone();
    thread("t3-capture", move || {
        let pixels = os::wallpaper::MagCapture::new(w, h, &exclude)
            .and_then(|cap| {
                let mut bgra = Vec::new();
                cap.capture_into(x, y, &mut bgra).then_some(Pixels { w: w as u32, h: h as u32, bgra })
            })
            .or_else(|| os::wallpaper::capture_screen(x, y, w, h));
        old_pictures();
        let saved = pixels.and_then(|p| {
            let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let path = std::env::temp_dir().join(format!("smooth-t3-screen-{ts}.png"));
            os::image::save_png(&path, &p).ok()?;
            Some(path.to_string_lossy().into_owned())
        });
        link.send(Msg::T3Captured(saved));
    });
}
/// Tells the limits, and asks the programs themselves if what they left is old and somebody would see the answer.
pub fn limits(link: &Link, cfg: &Ai, by: Audience) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let Some((all, found)) = read_limits(&cfg) else { return };
        let seen = |id: &str| all.iter().find(|p| p.id == id).map(|p| p.seen);
        let asks = [(Who::Claude, cfg.claude && cfg.ask_claude, seen("claude")), (Who::Codex, cfg.codex && cfg.ask_codex, seen("codex"))];
        // Nobody waits for the answers.
        link.send(Msg::Limits(all, found));
        let mut new = false;
        for (who, wanted, seen) in asks {
            if wanted {
                new |= ask::ask(who, seen, by);
            } else {
                ask::forget(who);
            }
        }
        if new {
            link.send(Msg::MoreLimits);
        }
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name. `None` if somebody signed in meanwhile.
fn read_limits(cfg: &Ai) -> Option<(Vec<Plan>, Found)> {
    let app = claude_app_file();
    let claude = app.is_some();
    let mut all = vec![];
    if cfg.claude {
        // An account nobody has used for a month is probably gone.
        let recent = os::util::now() - 30 * 86400;
        let told = smooth_core::store::claude_files(&data_dir()).into_iter().filter_map(|(account, f)| usage::claude_of(&account, &os::util::read(&f)?, age(&f)?));
        all.extend(told.filter(|p| p.id == "claude" || p.seen > recent));
        all.extend(app.and_then(claude_app));
        all.extend(ask::known(Who::Claude).0.filter(|_| cfg.ask_claude));
    }
    let home = cfg.codex.then(codex_home).flatten();
    let since = || age(&home.as_ref()?.join("auth.json"));
    let codex_since = since();
    if let Some(home) = &home {
        all.extend(codex(home.join("sessions"), codex_since));
        let (asked, _) = ask::known(Who::Codex);
        if asked.as_ref().is_some_and(|p| codex_since.is_some_and(|t| p.seen < t)) {
            ask::forget(Who::Codex);
        } else {
            all.extend(asked.filter(|_| cfg.ask_codex));
        }
    }
    let agy = agy_exe();
    if let Some(exe) = agy.as_ref().filter(|_| cfg.antigravity) {
        all.extend(antigravity(exe));
    }
    let files = os::agents::limits(cfg.t3);
    let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|t| usage::t3(t)).collect();
    // It reads all accounts together, so one that stayed behind was removed there.
    let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
    t3.retain(|p| p.seen > newest - 86400);
    let orca = orca_file().map(|f| if cfg.orca { orca(f) } else { vec![] });
    let mut found = Found {
        codex_since,
        t3: files.map(|_| t3.len()),
        orca: orca.as_ref().map(Vec::len),
        claude,
        antigravity: agy.is_some(),
        own: vec![],
        copilot: os::copilot::root().is_some(),
        opencode: os::opencode::database().is_some(),
        asked: [Who::Claude, Who::Codex].map(|w| ask::known(w).1),
    };
    all.extend(t3);
    all.extend(orca.into_iter().flatten());
    for s in &cfg.sources {
        let own = match s.starts_with("https://") {
            true => usage::own(&fetched(s), s, os::util::now()),
            false => os::util::read(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
        };
        found.own.push(own.len());
        all.extend(own);
    }
    // A slow custom source may have kept this worker alive across an account switch.
    (since() == codex_since).then(|| (usage::in_order(usage::merge(all)), found))
}
/// Tells when a file with limits of one's own changes, for as long as the answer is kept. Others may be written all the time next to it.
pub fn watch_source(link: &Link, path: &str) -> Option<os::files::Watch> {
    let (link, path) = (link.clone(), PathBuf::from(path));
    let dir = path.parent()?.to_path_buf();
    let written = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    let mut last = written(&path);
    os::files::watch(&dir, move || {
        let now = written(&path);
        if now != std::mem::replace(&mut last, now) {
            link.send(Msg::MoreLimits);
        }
    })
}
/// A page that was asked for before.
struct Page {
    url: String,
    text: String,
    /// When it came. `None` while somebody is still waiting for it.
    at: Option<Instant>,
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<Page>> = Mutex::new(vec![]);
    kept(&KEPT, url, || os::web::get(url).ok())
}
/// Nobody waits for a page that somebody else is fetching: a server may take very long, and the other limits have nothing to do with it.
fn kept(pages: &Mutex<Vec<Page>>, url: &str, get: impl FnOnce() -> Option<String>) -> String {
    {
        let mut pages = pages.lock().unwrap();
        match pages.iter_mut().find(|p| p.url == url) {
            Some(p) if p.at.is_none_or(|t| t.elapsed().as_secs() < 290) => return p.text.clone(),
            Some(p) => p.at = None,
            None => pages.push(Page { url: url.into(), text: String::new(), at: None }),
        }
    }
    let got = get();
    let mut pages = pages.lock().unwrap();
    match got {
        Some(text) => {
            if let Some(p) = pages.iter_mut().find(|p| p.url == url) {
                (p.text, p.at) = (text.clone(), Some(Instant::now()));
            }
            text
        }
        None => {
            pages.retain(|p| p.url != url);
            String::new()
        }
    }
}
type Dated = (std::time::SystemTime, PathBuf);
fn orca_file() -> Option<Dated> {
    let f = PathBuf::from(std::env::var_os("APPDATA")?).join(r"orca\orca-usage-readings.json");
    Some((f.metadata().ok()?.modified().ok()?, f))
}
/// It keeps many readings, so they are only gone through again when there are new ones.
fn orca(f: Dated) -> Vec<Plan> {
    static KEPT: Mutex<Option<(Dated, Vec<Plan>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    match &*kept {
        Some((of, plans)) if *of == f => plans.clone(),
        _ => {
            let plans = os::util::read(&f.1).map(|t| usage::orca(&t)).unwrap_or_default();
            kept.insert((f, plans)).1.clone()
        }
    }
}
/// In the folder of the Claude app: there is one for each edition of it, including MSIX packages.
fn claude_app_file() -> Option<Dated> {
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    claude_app_file_in(dir("LOCALAPPDATA").as_deref(), dir("APPDATA").as_deref())
}
fn claude_app_file_in(local: Option<&Path>, roaming: Option<&Path>) -> Option<Dated> {
    const NAME: &str = "plan-usage-history.json";
    let editions = local.into_iter().flat_map(|d| std::fs::read_dir(d.join("Claude-Data")).into_iter().flatten().flatten().map(|e| e.path()));
    let msix = local.into_iter().flat_map(|d| {
        std::fs::read_dir(d.join("Packages"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("claude_"))
            .map(|e| e.path().join(r"LocalCache\Roaming\Claude"))
    });
    let files = editions.chain(msix).chain(roaming.map(|d| d.join("Claude"))).map(|d| d.join(NAME));
    files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).max_by_key(|f| f.0)
}
fn claude_app(f: Dated) -> Option<Plan> {
    // It is written a few times an hour and looked at more often.
    static KEPT: Mutex<Option<(Dated, String)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|k| k.0 != f) {
        let text = os::util::read(&f.1)?;
        *kept = Some((f, text));
    }
    usage::claude_app(&kept.as_ref()?.1, os::util::now())
}
fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}
fn codex(root: PathBuf, since: Option<i64>) -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    let files = usage::codex_files(&root);
    // Nothing has to be read again while none of them has grown.
    type Seen = (Option<i64>, Vec<(PathBuf, u64)>);
    static KEPT: Mutex<Option<(Seen, Option<Plan>)>> = Mutex::new(None);
    let seen = (since, files.iter().map(|(_, f)| (f.clone(), f.metadata().map_or(0, |m| m.len()))).collect());
    let mut kept = KEPT.lock().unwrap();
    if let Some((_, plan)) = kept.as_ref().filter(|k| k.0 == seen) {
        return plan.clone();
    }
    let plan = usage::newest_codex(&files, since, |f| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.take(512 << 10).read_to_end(&mut b).ok()?;
        Some(b)
    });
    *kept = Some((seen, plan.clone()));
    plan
}

static LOOK: AtomicU64 = AtomicU64::new(0);
/// The longer side of the small picture of a desktop.
const SMALL: f32 = 480.0;
/// `screens`: all with a bar, the main one first, as id, x, y, width, height. `blur`: how strongly the pictures for the glass are
/// blurred, if it needs any. `raw_screens`: unblurred copies for Liquid Glass refraction.
pub fn wallpaper(link: &Link, screens: Vec<(isize, i32, i32, i32, i32)>, blur: Option<usize>, raw_screens: Vec<(isize, i32, i32, i32, i32)>) {
    let link = link.clone();
    let turn = LOOK.fetch_add(1, SeqCst) + 1;
    thread("wallpaper", move || {
        let (mut small, mut accent, mut blurred) = (vec![], None, vec![]);
        for (id, x, y, w, h) in screens {
            let now = os::wallpaper::current(x + w / 2, y + h / 2);
            let k = SMALL / w.max(h).max(1) as f32;
            let p = os::wallpaper::pixels(&now, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
            if small.is_empty() {
                accent = smooth_core::color::accent(&p.rgba());
            }
            small.push((id, p));
            if let Some(radius) = blur {
                let mut p = os::wallpaper::pixels(&now, (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(radius);
                blurred.push((id, p));
            }
        }
        let raw = raw_screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                // Initial one-shot frame uses Progman (never captures Smooth itself without WDA_EXCLUDEFROMCAPTURE);
                // live app frames come immediately from `glass-loop` via `MagCapture`.
                let cap = os::wallpaper::capture_desktop(x, y, w, h);
                let p = cap.unwrap_or_else(|| {
                    let rw = (w.max(1) as u32).min(1920);
                    let rh = (h.max(1) as u32).min(1080);
                    os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), rw, rh)
                });
                (id, p)
            })
            .collect();
        // Drop the result if a newer check has started.
        if LOOK.load(SeqCst) == turn {
            link.send(Msg::Wallpaper(small, accent, blurred, raw));
        }
    });
}

/// What was seen behind the glass of one screen: all of it, or the part that is different now.
pub struct GlassPiece {
    pub screen: isize,
    /// `None`: this is the whole screen.
    pub at: Option<Area>,
    pub p: Pixels,
}
/// Behind the bar, and behind whatever is open above it.
/// Behind the bar, behind what is open, and behind the notifications at the top.
pub type GlassAreas = [Option<Area>; 3];

#[derive(Clone, Default)]
struct GlassTarget {
    run: bool,
    live_apps: bool,
    screens: Vec<(isize, i32, i32, i32, i32)>,
    exclude: Vec<isize>,
}
static GLASS_PENDING: AtomicBool = AtomicBool::new(false);
/// The loop has looked behind what is open since it was opened.
static GLASS_FRESH: AtomicBool = AtomicBool::new(true);
static GLASS_RUNNING: AtomicBool = AtomicBool::new(false);
/// The loop is there, even if there is nothing to look at. Only changed together with the target.
static GLASS_ALIVE: AtomicBool = AtomicBool::new(false);
static GLASS_TARGET: Mutex<Option<GlassTarget>> = Mutex::new(None);
static GLASS_AREAS: Mutex<Vec<(isize, GlassAreas)>> = Mutex::new(Vec::new());
/// When the pointer was last on the bar.
static GLASS_SOON: Mutex<Option<Instant>> = Mutex::new(None);
/// Something is ready to look at what is behind a panel.
static GLASS_READY: AtomicBool = AtomicBool::new(false);
/// So long that is kept after it was last of use. It takes some 50 MB.
pub const PANEL_LINGER: Duration = Duration::from_secs(30);
static GLASS_STIR: AtomicU64 = AtomicU64::new(0);
/// Since when a window is dragged. Nobody drags one for minutes, but the end of it may go unheard.
static GLASS_DRAG: Mutex<Option<Instant>> = Mutex::new(None);
/// The screens of which the interface has a whole picture, as of which epoch. It keeps them while nobody looks.
static GLASS_WHOLE: Mutex<(u64, Vec<Whole>)> = Mutex::new((0, vec![]));
type Whole = (isize, (i32, i32));
/// Whether what is behind the notifications has been seen.
static TOP_READY: AtomicBool = AtomicBool::new(false);
/// The same for notifications, which often come together.
const TOP_LINGER: Duration = Duration::from_secs(10);
static GLASS_THREAD: Mutex<Option<std::thread::Thread>> = Mutex::new(None);
/// Goes up when the pictures that pieces are put into have been thrown away.
static GLASS_EPOCH: AtomicU64 = AtomicU64::new(1);

fn glass_look() {
    if let Some(t) = GLASS_THREAD.lock().unwrap().as_ref() {
        t.unpark();
    }
}
/// Called by the UI thread right after handling `Msg::GlassFrame` to release backpressure.
pub fn glass_frame_done() {
    GLASS_PENDING.store(false, SeqCst);
    glass_look();
}
/// A window appeared, went or came to the front, so there may soon be something to see.
pub fn glass_stir() {
    GLASS_STIR.fetch_add(1, SeqCst);
    glass_look();
}
/// A window is dragged and may come behind the glass at any moment.
pub fn glass_drag(on: bool) {
    *GLASS_DRAG.lock().unwrap() = on.then(Instant::now);
    glass_stir();
}
/// The next look has to bring whole screens again.
pub fn glass_from_scratch() {
    GLASS_EPOCH.fetch_add(1, SeqCst);
    glass_look();
}
/// The pointer is on the bar, so something may open soon.
pub fn glass_soon() {
    let before = GLASS_SOON.lock().unwrap().replace(Instant::now());
    if before.is_none_or(|t| t.elapsed() > PANEL_LINGER) {
        glass_look();
    }
}
/// Tell the loop where glass is. When that is news it looks there at once. True if something opened that needs
/// a picture of what is behind it.
pub fn set_glass_areas(areas: Vec<(isize, GlassAreas)>) -> bool {
    let mut now = GLASS_AREAS.lock().unwrap();
    if *now == areas {
        return false;
    }
    // Not when it only grows, as from one app's windows to the next: the wait would be seen in its movement.
    let had = |id: isize| now.iter().any(|a| a.0 == id && a.1[1].is_some());
    let opened = areas.iter().any(|a| a.1[1].is_some() && !had(a.0));
    *now = areas;
    drop(now);
    if opened {
        GLASS_FRESH.store(false, SeqCst);
    }
    glass_look();
    opened && GLASS_RUNNING.load(SeqCst)
}
/// Whether anybody looks at what is behind the glass.
pub fn glass_running() -> bool {
    GLASS_RUNNING.load(SeqCst)
}
/// Whether notifications can start with the right picture.
pub fn top_ready() -> bool {
    TOP_READY.load(SeqCst)
}
/// Wait for that picture, but not so long that anybody would notice.
pub fn await_glass() {
    let since = Instant::now();
    // Opened with a key, when there was no sign of it before, it takes a moment longer.
    let most = Duration::from_millis(if GLASS_READY.load(SeqCst) { 50 } else { 140 });
    while !GLASS_FRESH.load(SeqCst) && since.elapsed() < most {
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// One place that is being watched.
struct Eye {
    area: Area,
    caps: Magnifiers,
    last: Vec<u8>,
    spare: Vec<u8>,
    pace: Pace,
    rush: Rush,
    due: Instant,
    /// Since when a smaller area would do. Glass on the move changes its mind too often to follow at once.
    roomy: Option<Instant>,
}

/// Starts, updates, or stops the capture loop for Liquid Glass.
/// When `live_apps` is true, it watches what is behind the glass via `MagCapture` (`MW_FILTERMODE_EXCLUDE`)
/// so Smooth omits only itself from its own capture while staying visible in all screenshots.
/// Otherwise captures `Progman` (desktop + Wallpaper Engine only).
pub fn set_glass_target(link: &Link, active: bool, live_apps: bool, screens: Vec<(isize, i32, i32, i32, i32)>, exclude: Vec<isize>) {
    let run = active && !screens.is_empty();
    let mut target = GLASS_TARGET.lock().unwrap();
    *target = Some(GlassTarget { run, live_apps, screens, exclude });
    if !run {
        return;
    }
    let ran = GLASS_RUNNING.swap(true, SeqCst);
    if GLASS_ALIVE.swap(true, SeqCst) {
        drop(target);
        if !ran {
            glass_look();
        }
        return;
    }
    drop(target);
    let link = link.clone();
    thread("glass-loop", move || {
        *GLASS_THREAD.lock().unwrap() = Some(std::thread::current());
        glass_loop(&link);
        *GLASS_THREAD.lock().unwrap() = None;
    });
}

/// End the loop and wait for it. It owns windows and a capture of the screen, and the program must not end under its feet.
pub fn stop_glass() {
    *GLASS_TARGET.lock().unwrap() = None;
    glass_look();
    let since = Instant::now();
    while GLASS_ALIVE.load(SeqCst) && since.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Magnifiers nobody needs at the moment, and since when. Windows keeps the picture of every magnifier that was closed for
/// good, up to 3 MB, which came to hundreds within hours. So they are used again, and closed only after a while.
#[derive(Default)]
struct Pool {
    spare: Vec<(Instant, os::wallpaper::MagCapture)>,
    /// How many are in use.
    out: usize,
}
/// What Windows kept so far.
static GLASS_LOST: AtomicU64 = AtomicU64::new(0);
thread_local! {
    static POOL: std::cell::RefCell<Pool> = std::cell::RefCell::default();
}
impl Pool {
    const LINGER: Duration = Duration::from_secs(90);
    /// Each takes some 40 MB while it is there. Once so much is lost, they rather stay.
    const LOSS: u64 = 24 << 20;
    /// Unless nobody looks for so long, as during a game.
    const AWAY: Duration = Duration::from_secs(600);
    fn take(exclude: &[isize]) -> Option<os::wallpaper::MagCapture> {
        POOL.with_borrow_mut(|p| {
            // They start small and get their size when it is their turn: Windows keeps memory for the largest they ever had.
            let m = p.spare.pop().map(|s| s.1).or_else(|| os::wallpaper::MagCapture::new(64, 64, exclude))?;
            m.anew();
            p.out += 1;
            Some(m)
        })
    }
    fn give(all: impl Iterator<Item = os::wallpaper::MagCapture>) {
        POOL.with_borrow_mut(|p| {
            for m in all {
                p.spare.push((Instant::now(), m));
                p.out -= 1;
            }
        });
    }
    fn out() -> usize {
        POOL.with_borrow(|p| p.out)
    }
    /// Close those that have not been needed for a while. True if none is left.
    fn tidy(looking: bool) -> bool {
        POOL.with_borrow_mut(|p| {
            while let Some((since, m)) = p.spare.first() {
                let (idle, cost) = (since.elapsed(), m.largest() as u64);
                if idle < Self::LINGER || GLASS_LOST.load(SeqCst) + cost > Self::LOSS && (looking || idle < Self::AWAY) {
                    break;
                }
                GLASS_LOST.fetch_add(cost, SeqCst);
                p.spare.remove(0);
            }
            p.spare.is_empty()
        })
    }
}

/// A magnifier has a new picture only at every third frame of the monitor, so three of them take turns while
/// something moves behind the bar. Not two: they would show the older picture after the newer one.
#[derive(Default)]
struct Magnifiers {
    all: Vec<os::wallpaper::MagCapture>,
    turn: usize,
    /// Looks since the last one was made. Making one takes 40 ms, so not all at once.
    looks: u32,
    needed: Option<Instant>,
}
impl Magnifiers {
    const LINGER: Duration = Duration::from_secs(20);
    /// So many in all, and one for each further screen.
    const MOST: usize = 3;
    fn new(exclude: &[isize]) -> Self {
        Self { all: Pool::take(exclude).into_iter().collect(), ..Default::default() }
    }
    /// `most`: how many there may be, those of others included.
    fn next(&mut self, fast: bool, most: usize, exclude: &[isize]) -> Option<&mut os::wallpaper::MagCapture> {
        self.looks = self.looks.saturating_add(1);
        if fast {
            self.needed = Some(Instant::now());
            // Fewer than three are of no use.
            if self.all.len() < 3 && self.looks > 6 && Pool::out() - self.all.len() + 3 <= most {
                self.all.extend(Pool::take(exclude));
                self.looks = 0;
            }
        } else if self.all.len() > 1 && self.needed.is_none_or(|t| t.elapsed() > Self::LINGER) {
            self.only_one();
        }
        self.turn = if self.all.len() == 3 { (self.turn + 1) % 3 } else { 0 };
        self.all.get_mut(self.turn)
    }
    fn only_one(&mut self) {
        Pool::give(self.all.drain(1.min(self.all.len())..));
    }
}
impl Drop for Magnifiers {
    fn drop(&mut self) {
        Pool::give(self.all.drain(..));
    }
}

fn glass_loop(link: &Link) {
    #[link(name = "winmm")]
    extern "system" {
        fn timeBeginPeriod(uperiod: u32) -> u32;
        fn timeEndPeriod(uperiod: u32) -> u32;
    }
    const MOVING: Duration = Duration::from_micros(16_600);
    let began = Instant::now();
    // Windows wakes nobody more exactly than every 15 ms unless asked to, which costs power. So only while things move.
    let mut exact = false;
    let mut eyes: std::collections::HashMap<(isize, usize), Eye> = Default::default();
    // The screens of which the interface has a whole picture.
    let (mut epoch, kept) = std::mem::take(&mut *GLASS_WHOLE.lock().unwrap());
    let mut whole: std::collections::HashMap<isize, (i32, i32)> = kept.into_iter().collect();
    let mut stirred = 0;
    // When a panel was last open.
    let mut used: Option<Instant> = None;
    // Whether the windows were watched too, the last time.
    let mut mode = None;
    // And a notification at the top.
    let mut told: Option<Instant> = None;
    loop {
        os::wallpaper::MagCapture::listen();
        let none_left = Pool::tidy(GLASS_RUNNING.load(SeqCst));
        let t = {
            let target = GLASS_TARGET.lock().unwrap();
            let run = target.as_ref().is_some_and(|t| t.run);
            if !run {
                GLASS_RUNNING.store(false, SeqCst);
                // The program ends, or nobody has looked for so long that everything is closed.
                if target.is_none() || none_left && eyes.is_empty() {
                    GLASS_ALIVE.store(false, SeqCst);
                    break;
                }
            }
            target.clone().unwrap_or_default()
        };
        if !t.run {
            // The bar is often away only for a moment.
            eyes.clear();
            TOP_READY.store(false, SeqCst);
            GLASS_READY.store(false, SeqCst);
            if std::mem::take(&mut exact) {
                unsafe { timeEndPeriod(1) };
            }
            std::thread::park_timeout(Duration::from_secs(2));
            continue;
        }
        let most = Magnifiers::MOST + t.screens.len().saturating_sub(1);
        // Something that just opened waits for its picture, and nobody takes the one before until it has it.
        if GLASS_PENDING.load(SeqCst) && GLASS_FRESH.load(SeqCst) {
            std::thread::park_timeout(Duration::from_millis(4));
            continue;
        }
        let e = GLASS_EPOCH.load(SeqCst);
        // What was last seen one way says nothing about the picture the interface has after the other.
        let switched = mode.replace(t.live_apps).is_some_and(|m| m != t.live_apps);
        if e != epoch || switched {
            epoch = e;
            whole.clear();
            eyes.values_mut().for_each(|e| e.last.clear());
        }
        eyes.retain(|k, _| t.screens.iter().any(|s| s.0 == k.0));
        whole.retain(|k, _| t.screens.iter().any(|s| s.0 == *k));
        let areas = GLASS_AREAS.lock().unwrap().clone();
        let start = Instant::now();
        let news = GLASS_STIR.load(SeqCst);
        let dragged = GLASS_DRAG.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(60));
        if std::mem::replace(&mut stirred, news) != news {
            for e in eyes.values_mut() {
                e.pace.wake();
                e.due = e.due.min(start);
            }
        } else if dragged {
            eyes.values_mut().for_each(|e| e.pace.wake());
        }
        let mut next = start + Duration::from_millis(250);
        let mut out = vec![];
        for (id, x, y, w, h) in t.screens {
            if !t.live_apps {
                // The desktop alone. Most pictures never move, and Wallpaper Engine gets its frames as long as it does.
                let eye = eyes.entry((id, 0)).or_insert_with(|| Eye {
                    area: (0, 0, w, h),
                    caps: Default::default(),
                    last: vec![],
                    spare: vec![],
                    pace: Pace::new(Duration::from_millis(33), Duration::from_millis(1000)),
                    rush: Rush::default(),
                    due: start,
                    roomy: None,
                });
                if eye.due <= start {
                    let mut news = false;
                    if let Some(p) = os::wallpaper::capture_desktop(x, y, w, h) {
                        // Only a part can be sent when the interface has the whole picture it belongs to.
                        let full = (p.w, p.h) == (w as u32, h as u32);
                        let part = full && whole.get(&id) == Some(&(w, h)) && eye.last.len() == p.bgra.len();
                        let changed = if part { live::changed(&eye.last, &p.bgra, w as usize) } else { None };
                        news = if part { changed.is_some() } else { eye.last != p.bgra };
                        if news {
                            eye.last.clone_from(&p.bgra);
                            out.push(match changed {
                                Some(n) => GlassPiece { screen: id, at: Some(n), p: Pixels { w: n.2 as u32, h: n.3 as u32, bgra: live::cut(&p.bgra, w as usize, n) } },
                                None => {
                                    if full {
                                        whole.insert(id, (w, h));
                                    }
                                    GlassPiece { screen: id, at: None, p }
                                }
                            });
                        }
                    }
                    eye.due = start + eye.pace.next(news);
                }
                next = next.min(eye.due);
                continue;
            }
            if whole.get(&id) != Some(&(w, h)) {
                eyes.iter_mut().filter(|e| e.0 .0 == id).for_each(|e| e.1.last.clear());
                // What is not behind glass is never seen, so the desktop will do. A magnifier would have it all, but Windows
                // keeps the memory for a whole screen each time, also when the magnifier is long gone.
                let p = os::wallpaper::capture_desktop(x, y, w, h);
                let Some(p) = p.filter(|p| (p.w, p.h) == (w as u32, h as u32)) else { continue };
                out.push(GlassPiece { screen: id, at: None, p });
                whole.insert(id, (w, h));
            }
            let places = areas.iter().find(|a| a.0 == id).map_or([None; 3], |a| a.1);
            let rush = eyes.get(&(id, 0)).is_some_and(|e| e.rush.fast(began.elapsed()));
            if places[1].is_none() && rush {
                // Something moves behind the bar, which needs them all.
                eyes.remove(&(id, 1));
            } else if places[1].is_some() && !eyes.contains_key(&(id, 1)) && Pool::out() >= most {
                // What is open now is what one looks at.
                eyes.get_mut(&(id, 0)).into_iter().for_each(|e| e.caps.only_one());
            }
            for (slot, place) in places.into_iter().enumerate() {
                let Some(area) = place.filter(|a| a.0 + a.2 <= w && a.1 + a.3 <= h) else {
                    if let Some(e) = eyes.get_mut(&(id, slot)) {
                        if !e.last.is_empty() {
                            used = Some(start);
                        }
                        (e.last, e.spare, e.due) = (vec![], vec![], start);
                        e.caps.only_one();
                    }
                    if slot == 2 && told.is_some_and(|t| t.elapsed() > TOP_LINGER) {
                        eyes.remove(&(id, 2));
                    }
                    if slot == 1 {
                        // The first look of a magnifier takes long, and a panel should not have to wait for it.
                        let soon = used.max(*GLASS_SOON.lock().unwrap()).is_some_and(|t| start.saturating_duration_since(t) < PANEL_LINGER);
                        let ready = eyes.contains_key(&(id, 1));
                        if soon && !ready && !rush && Pool::out() < most {
                            let caps = Magnifiers::new(&t.exclude);
                            for c in &caps.all {
                                c.capture_into(x, y, &mut vec![]);
                            }
                            eyes.insert((id, 1), Eye { area: (0, 0, w, h), caps, last: vec![], spare: vec![], pace: Pace::new(MOVING, MOVING), rush: Rush::default(), due: start, roomy: None });
                        } else if !soon && ready {
                            eyes.remove(&(id, 1));
                        }
                    }
                    continue;
                };
                if slot == 2 {
                    told = Some(start);
                }
                // Long enough to cost next to nothing, short enough that nobody sees the glass start late.
                // The bar is always there, and is told when windows move. A panel lies over things that change by themselves.
                let pace = Pace::new(MOVING, Duration::from_millis(if slot == 0 { 100 } else { 40 }));
                let eye = eyes.entry((id, slot)).or_insert_with(|| Eye { area, caps: Default::default(), last: vec![], spare: vec![], pace, rush: Rush::default(), due: start, roomy: None });
                let smaller = eye.area != area && live::holds(eye.area, area);
                let since = *eye.roomy.get_or_insert(start);
                if !smaller {
                    eye.roomy = None;
                }
                if eye.area != area && (!smaller || eye.last.is_empty() || start - since > Duration::from_millis(400)) {
                    (eye.area, eye.pace, eye.due, eye.roomy) = (area, pace, start, None);
                    eye.last.clear();
                }
                let area = eye.area;
                if eye.due <= start {
                    let (ax, ay, aw, ah) = area;
                    if eye.caps.all.is_empty() {
                        eye.caps = Magnifiers::new(&t.exclude);
                    }
                    let (mut news, mut again) = (None, false);
                    if let Some(c) = eye.caps.next(slot == 0 && eye.rush.fast(began.elapsed()), most, &t.exclude) {
                        c.resize(aw, ah);
                        c.set_excluded(&t.exclude);
                        if c.capture_into(x + ax, y + ay, &mut eye.spare) {
                            news = if eye.last.len() == eye.spare.len() { live::changed(&eye.last, &eye.spare, aw as usize) } else { Some((0, 0, aw, ah)) };
                            std::mem::swap(&mut eye.last, &mut eye.spare);
                        } else {
                            again = c.in_doubt();
                        }
                    }
                    // Now and then a magnifier brings a torn strip, some 70 pixels high, over windows that the graphics card
                    // draws. Behind an open panel that would flash, so a change that looks like one has to be there twice.
                    if let Some(n) = news.filter(|n| slot == 1 && n.2 == aw && n.3 < ah && n.3 <= (ah / 3).max(96)) {
                        let _ = unsafe { windows::Win32::Graphics::Dwm::DwmFlush() };
                        // When there is no second picture, the first has to do: otherwise nobody would ever send it.
                        let twice = eye.caps.all.first().is_some_and(|c| c.capture_into(x + ax, y + ay, &mut eye.spare));
                        if twice && live::changed(&eye.last, &eye.spare, aw as usize).is_some_and(|again| again.3 <= n.3) {
                            std::mem::swap(&mut eye.last, &mut eye.spare);
                            news = None;
                        }
                    }
                    if let Some(n) = news {
                        let p = Pixels { w: n.2 as u32, h: n.3 as u32, bgra: live::cut(&eye.last, aw as usize, n) };
                        out.push(GlassPiece { screen: id, at: Some((ax + n.0, ay + n.1, n.2, n.3)), p });
                    }
                    if news.is_some() {
                        eye.rush.changed(began.elapsed());
                    }
                    eye.due = if again { start } else { start + eye.pace.next(news.is_some()) };
                }
                next = next.min(eye.due);
            }
        }
        GLASS_READY.store(eyes.keys().any(|k| k.1 == 1), SeqCst);
        let seen_open = eyes.iter().any(|(k, e)| k.1 == 1 && !e.last.is_empty());
        if !out.is_empty() {
            GLASS_PENDING.store(true, SeqCst);
            link.send(Msg::GlassFrame(out));
        }
        TOP_READY.store(eyes.iter().any(|(k, e)| k.1 == 2 && !e.last.is_empty()), SeqCst);
        if seen_open {
            // Unless what is open has changed in the meantime.
            let now = GLASS_AREAS.lock().unwrap();
            if *now == areas {
                GLASS_FRESH.store(true, SeqCst);
            }
        }
        let wait = next.saturating_duration_since(Instant::now());
        let fast = wait < Duration::from_millis(20);
        if fast != exact {
            unsafe {
                if fast {
                    timeBeginPeriod(1);
                } else {
                    timeEndPeriod(1);
                }
            }
            exact = fast;
        }
        if !wait.is_zero() {
            std::thread::park_timeout(wait);
        } else if start.elapsed() > Duration::from_millis(3) {
            // A look takes until the next frame by itself.
        } else if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() {
            std::thread::sleep(Duration::from_millis(7));
        }
    }
    drop(eyes);
    // Here and not at the end of the thread, when Windows takes it apart already. What was lost stays lost.
    drop(POOL.with_borrow_mut(|p| std::mem::take(&mut p.spare)));
    TOP_READY.store(false, SeqCst);
    GLASS_READY.store(false, SeqCst);
    *GLASS_WHOLE.lock().unwrap() = (epoch, whole.into_iter().collect());
    if exact {
        unsafe {
            timeEndPeriod(1);
        }
    }
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::picture() {
            link.send(os::image::load(&p, 16).map_or_else(|e| Msg::Kept(Err(e.message())), |_| Msg::ChosenIcon(id, p)));
        }
    });
}

fn agy_exe() -> Option<PathBuf> {
    let default = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"agy\bin\agy.exe"));
    let from_path = std::env::var_os("PATH").into_iter().flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).map(|d| d.join("agy.exe"));
    default.into_iter().chain(from_path).find(|p| p.is_file())
}

/// Quota from the Antigravity CLI, asked for at most every five minutes.
fn antigravity(exe: &std::path::Path) -> Option<Plan> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;
    static KEPT: Mutex<Option<(Instant, Option<Plan>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if let Some((at, plan)) = kept.as_ref() {
        if at.elapsed().as_secs() < 290 {
            return plan.clone();
        }
    }
    let ask = || {
        let mut p = Command::new(exe).args(["usage", "--json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
        let deadline = Instant::now() + Duration::from_secs(20);
        let ok = loop {
            match p.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
                _ => {
                    let _ = p.kill();
                    break false;
                }
            }
        };
        if !ok {
            return None;
        }
        let out = p.wait_with_output().ok()?;
        usage::antigravity(&String::from_utf8_lossy(&out.stdout), os::util::now())
    };
    let plan = ask();
    *kept = Some((Instant::now(), plan.clone()));
    plan
}


/// Custom metric widgets. At most twelve small JSON documents, each capped
/// at a megabyte, read only while their island is on the bar or open.
pub fn widgets(link: &Link, cfgs: Vec<WidgetCfg>) {
    let link = link.clone();
    thread("widgets", move || {
        let at = os::util::now();
        let readings = cfgs
            .iter()
            .map(|c| {
                let text = if c.source.starts_with("https://") { os::web::get_limited(&c.source, 1 << 20).unwrap_or_default() } else { read_capped(&c.source, 1 << 20) };
                let value = widgets::extract(&text, &c.path);
                Reading { name: c.name.clone(), value: value.clone().unwrap_or_default(), unit: c.unit.clone(), link: c.link.clone(), at, ok: value.is_some() }
            })
            .collect();
        link.send(Msg::Readings(readings));
    });
}

/// A wireless mouse's battery, asked of its dongle. One look every few
/// minutes on a worker thread; nothing stays open between looks.
pub fn mouse(link: &Link) {
    let link = link.clone();
    thread("mouse", move || {
        link.send(Msg::Mouse(os::mouse::battery()));
    });
}

/// How far Steam is with a download.
pub fn download(link: &Link) {
    static WATCH: Mutex<Option<os::download::Watch>> = Mutex::new(None);
    let link = link.clone();
    thread("download", move || {
        let mut w = WATCH.lock().unwrap_or_else(|e| e.into_inner());
        if w.is_none() {
            *w = os::download::Watch::new();
        }
        let p = w.as_mut().and_then(|w| w.look());
        let picture = w.as_ref().filter(|_| p.is_some()).and_then(|w| w.picture());
        link.send(Msg::Download(p, picture));
    });
}

fn read_capped(path: &str, limit: u64) -> String {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let mut b = Vec::new();
    let _ = f.by_ref().take(limit).read_to_end(&mut b);
    String::from_utf8_lossy(&b).into_owned()
}
/// Let the user choose a program that stands in for one of Windows.
pub fn choose_tool(link: &Link, t: Tool) {
    let link = link.clone();
    thread("tool", move || {
        if let Some(p) = crate::pick::program() {
            link.send(Msg::ChosenTool(t, p));
        }
    });
}

/// Write the settings into a file the user chooses.
pub fn keep_settings(link: &Link, cfg: Config) {
    let link = link.clone();
    thread("settings", move || {
        if let Some(p) = crate::pick::settings(true) {
            link.send(Msg::Kept(cfg.save(Path::new(&p)).map_err(|e| e.to_string())));
        }
    });
}
/// Read them from such a file.
pub fn load_settings(link: &Link) {
    let link = link.clone();
    thread("settings", move || {
        if let Some(p) = crate::pick::settings(false) {
            link.send(Msg::Loaded(std::fs::read_to_string(p).ok().and_then(|t| Config::given(&t)).map(Box::new)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_finds_a_resumed_session_in_an_old_folder() {
        use std::fs::{create_dir, create_dir_all, File};
        use std::io::Write;
        use std::time::{SystemTime, UNIX_EPOCH};

        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("smooth-codex-{}-{now}", std::process::id()));
        create_dir(&root).unwrap();
        let session = |day: &str, at: u64| {
            let dir = root.join(day);
            create_dir_all(&dir).unwrap();
            let mut file = File::options().create(true).append(true).open(dir.join("rollout-test.jsonl")).unwrap();
            writeln!(file, r#"{{"timestamp":{at},"payload":{{"rate_limits":{{"primary":{{"used_percent":25}}}}}}}}"#).unwrap();
            file.set_modified(UNIX_EPOCH + Duration::from_secs(at)).unwrap();
        };
        // The twelve newest files already fill the reader's budget.
        for day in 1..=12 {
            session(&format!("2026/03/{day:02}"), 100 + day);
        }
        session("2025/01/01", 50);
        let before = codex(root.clone(), None);
        session("2025/01/01", 200);
        session("backup/01/01", 300);
        let files = usage::codex_files(&root);
        let after = codex(root.clone(), None);
        let switched = codex(root.clone(), Some(200));
        std::fs::remove_dir_all(root).unwrap();
        assert_eq!(before.unwrap().seen, 112);
        assert_eq!(files.len(), 12);
        assert_eq!(files[0].0, 200);
        assert_eq!(after.unwrap().seen, 200);
        assert!(switched.is_none());
    }

    #[test]
    fn claude_app_file_finds_msix_and_picks_newest() {
        let base = std::env::temp_dir().join(format!("smooth-claude-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let local = base.join("Local");
        let roaming = base.join("Roaming");
        let old = roaming.join("Claude");
        let msix = local.join("Packages").join("Claude_pzs8sxrjxfjjc").join("LocalCache").join("Roaming").join("Claude");
        let other = local.join("Packages").join("Other_abc").join("LocalCache").join("Roaming").join("Claude");
        for d in [&old, &msix, &other] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(old.join("plan-usage-history.json"), "{}").unwrap();
        // Ensure a distinct newer timestamp for the MSIX file.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let expected = msix.join("plan-usage-history.json");
        std::fs::write(&expected, "{}").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(other.join("plan-usage-history.json"), "{}").unwrap();

        let found = claude_app_file_in(Some(&local), Some(&roaming)).map(|(_, p)| p);
        assert_eq!(found, Some(expected));

        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn looks_at_orca_again_when_it_wrote_something() {
        let f = std::env::temp_dir().join(format!("smooth-orca-{}.json", std::process::id()));
        let used = |used: i64, secs: u64| {
            std::fs::write(&f, format!(r#"{{"series":{{"local|codex|default|weekly":{{"points":[[100,{used},500]]}}}}}}"#)).unwrap();
            orca((std::time::UNIX_EPOCH + Duration::from_secs(secs), f.clone()))[0].windows[0].used
        };
        assert_eq!((used(15, 1), used(20, 1), used(20, 2)), (15.0, 15.0, 20.0));
        let _ = std::fs::remove_file(f);
    }
    #[test]
    fn a_slow_server_holds_up_nobody_else() {
        let pages = Mutex::new(vec![]);
        kept(&pages, "slow", || {
            // While this one is still on its way.
            assert_eq!(kept(&pages, "quick", || Some("b".into())), "b");
            assert_eq!(kept(&pages, "slow", || unreachable!("asked for twice")), "");
            Some("a".into())
        });
        for (url, text) in [("slow", "a"), ("quick", "b")] {
            assert_eq!(kept(&pages, url, || unreachable!("asked for again too soon")), text);
        }
        // Once it is old it is fetched again, and until then the last answer counts.
        pages.lock().unwrap()[0].at = Instant::now().checked_sub(std::time::Duration::from_secs(300));
        let text = kept(&pages, "slow", || {
            assert_eq!(kept(&pages, "slow", || unreachable!("asked for twice")), "a");
            Some("c".into())
        });
        assert_eq!(text, "c");
    }
}
