//! Discord's voice buttons, servers and chats, read from its own window and pressed there, the way a screen reader does. Its
//! interface for other programs takes only those that Discord has approved.
use crate::image::Pixels;
use crate::util::process_path;
use crate::{wins, Post};
use smooth_core::discord::{self, Chat, Item, Look, Rail, Voice};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const MUTE: &str = "user-panel-mute";
const DEAFEN: &str = "user-panel-deafen";
const SERVER: &str = "rail-guild";
const FOLDER: &str = "rail-folder";
const CHANNEL: &str = "sidebar-channel";
const CALL: &str = "rtc-channel";
const LEAVE: &str = "rtc-disconnect";
/// When pictures of the servers are taken once the window comes up, in milliseconds.
const AFTER: [u64; 3] = [0, 1500, 6000];
/// How soon to look again while the servers are being scrolled.
const SCROLLING: Duration = Duration::from_millis(120);

pub enum Cmd {
    /// How things are. Without `all` only the voice buttons, which is much less work for Discord.
    Look {
        all: bool,
    },
    Mute(bool),
    Deafen(bool),
    Leave,
    /// Show the server with that name.
    Server(String),
}
pub enum Answer {
    Look(Look),
    /// What servers look like, by name.
    Pictures(Vec<(String, Pixels)>),
}

/// What was found last time. It stays good until Discord builds that part of its window anew.
struct Known {
    window: HWND,
    mute: IUIAutomationElement,
    deafen: IUIAutomationElement,
}

/// One of the servers, to notice cheaply that they were scrolled.
struct Spot {
    server: IUIAutomationElement,
    at: [i32; 3],
}
impl Spot {
    fn new(server: IUIAutomationElement, window: HWND) -> Option<Spot> {
        Some(Spot { at: Spot::of(&server, window)?, server })
    }
    /// Where it is within the window, and how high that is.
    fn of(server: &IUIAutomationElement, window: HWND) -> Option<[i32; 3]> {
        let mut w = RECT::default();
        unsafe {
            GetWindowRect(window, &mut w).ok()?;
            let r = server.CurrentBoundingRectangle().ok()?;
            Some([r.left - w.left, r.top - w.top, w.bottom - w.top])
        }
    }
    fn moved(&self, window: HWND) -> bool {
        Spot::of(&self.server, window) != Some(self.at)
    }
}

pub fn start(post: Post<Answer>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut asker: Option<IUIAutomation> = None;
        let mut known: Option<Known> = None;
        let mut last = Look::default();
        // Another title is another chat.
        let mut titled = String::new();
        let mut voice = Voice::default();
        let mut file = Saved::default();
        // When something was pressed that nobody has confirmed yet.
        let mut pressed: Option<Instant> = None;
        // When pictures were taken, and of whom there is a good one.
        let mut taken: Option<Instant> = None;
        let mut good: HashSet<String> = HashSet::new();
        // When its window came to be seen, and how many pictures were taken since.
        let mut shown: Option<(Instant, usize)> = None;
        // All servers seen so far, and those in sight.
        let (mut rail, mut sight): (Rail, Vec<String>) = Default::default();
        let mut spot: Option<Spot> = None;
        let mut moving = false;
        // A chat of each server that was open, which leads back there.
        let mut ways: HashMap<String, String> = HashMap::new();
        loop {
            let next = if moving { rx.recv_timeout(SCROLLING) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let mut c = match next {
                Ok(c) => c,
                Err(RecvTimeoutError::Timeout) => Cmd::Look { all: false },
                Err(RecvTimeoutError::Disconnected) => break,
            };
            // An older question is not worth an answer, but what was pressed is always done.
            while let Cmd::Look { all } = c {
                let Ok(next) = rx.try_recv() else { break };
                c = match next {
                    Cmd::Look { all: more } => Cmd::Look { all: all || more },
                    next => next,
                };
            }
            if asker.is_none() {
                asker = asks().ok();
            }
            let Some(ui) = &asker else { continue };
            let Some(window) = window() else {
                known = None;
                (voice, pressed, shown) = (Voice::default(), None, None);
                (spot, moving) = (None, false);
                last = Look::default();
                post(Answer::Look(last.clone()));
                continue;
            };
            if known.as_ref().is_some_and(|k| k.window != window) {
                (known, shown, spot) = (None, None, None);
            }
            // Discord begins to tell what is in its window only once somebody has asked.
            if known.is_none() {
                known = until(8, 120, || find(ui, window).ok());
            }
            let mut all = false;
            match c {
                Cmd::Look { all: a } => all = a,
                Cmd::Mute(on) | Cmd::Deafen(on) => {
                    if let Some(k) = &known {
                        // The window may be behind the times, so it is not asked.
                        let (muted, deaf) = voice.now().unwrap_or_default();
                        let (b, is, then) = if matches!(c, Cmd::Mute(_)) { (&k.mute, muted, (on, deaf && on)) } else { (&k.deafen, deaf, (on || (muted && !deaf), on)) };
                        if is != on && quietly(window, || toggle(b)).is_ok() {
                            voice.pressed(then);
                            pressed = Some(Instant::now());
                        }
                    }
                }
                Cmd::Leave => {
                    if let Ok(b) = one(ui, window, LEAVE) {
                        let _ = quietly(window, || unsafe { b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke() });
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    all = true;
                }
                Cmd::Server(name) => {
                    // One that is scrolled out of sight is not there to be pressed.
                    if select(ui, window, &name).is_err() {
                        if let Some(l) = ways.get(&name).and_then(|w| discord::link(w)) {
                            crate::util::open(&l);
                        }
                    }
                    wins::activate(window.0 as isize);
                    std::thread::sleep(Duration::from_millis(300));
                    all = true;
                }
            }
            let now = title(window);
            all |= now != titled;
            titled = now;
            let seen = unsafe { !IsIconic(window).as_bool() && IsWindowVisible(window).as_bool() };
            let before = std::mem::replace(&mut moving, seen && spot.as_ref().is_some_and(|s| s.moved(window)));
            // At once when it comes up, and again for what it had still to load.
            let first = seen && {
                let (since, n) = shown.get_or_insert((Instant::now(), 0));
                let due = AFTER.get(*n).is_some_and(|ms| since.elapsed() >= Duration::from_millis(*ms));
                *n += due as usize;
                due
            };
            all |= moving || first;
            let mut bar = vec![];
            last = look(ui, window, &mut known, all.then_some(&mut bar), last);
            if all {
                let open = discord::title(&titled).map_or("", |t| t.1);
                if let Some(b) = bar.first() {
                    spot = Spot::new(b.0.clone(), window);
                    sight = bar.iter().filter_map(|b| Some(b.1.server.as_ref()?.name.clone())).collect();
                }
                rail.see(bar.into_iter().map(|b| b.1).collect(), open);
                last.servers = rail.all();
                if let Some(c) = last.chat.as_ref().filter(|c| !c.server.is_empty()) {
                    ways.insert(c.server.clone(), c.path.clone());
                }
            }
            voice.heard(last.muted.zip(last.deaf), file.read());
            if pressed.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) {
                voice.settle();
                pressed = None;
            }
            if last.muted.is_some() {
                (last.muted, last.deaf) = voice.now().unzip();
            }
            post(Answer::Look(last.clone()));
            if !seen {
                shown = None;
                continue;
            }
            let missing = sight.iter().any(|s| !good.contains(s));
            let again = all && taken.is_none_or(|t| t.elapsed() > Duration::from_secs(if missing { 10 } else { 300 }));
            // While they are scrolled past, and once they have come to rest.
            let passing = (moving || before) && missing;
            if first || again || passing {
                taken = Some(Instant::now());
                let v = pictures(ui, window, &mut good, moving, passing && !first).unwrap_or_default();
                if !v.is_empty() {
                    post(Answer::Pictures(v));
                }
            }
        }
    });
    tx
}

/// Windows gives the focus to whatever is pressed this way unless told otherwise, and that would bring Discord to the front.
fn asks() -> Result<IUIAutomation> {
    unsafe {
        let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        ui.SetAutoSetFocus(false)?;
        ui.cast()
    }
}
/// Do something to Discord that must not change what is in front.
fn quietly<T>(window: HWND, f: impl FnOnce() -> Result<T>) -> Result<T> {
    let (ours, front) = (window.0 as isize, wins::foreground());
    let small = unsafe { IsIconic(window) }.as_bool();
    let x = f();
    if front != ours && until(5, 30, || (wins::foreground() == ours).then_some(())).is_some() {
        if small {
            let _ = unsafe { ShowWindowAsync(window, SW_SHOWMINNOACTIVE) };
        }
        if front != 0 {
            wins::front(front);
        }
    }
    x
}
/// The file where Discord writes down whether the user is muted.
#[derive(Default)]
struct Saved {
    of: Option<SystemTime>,
    says: Option<(bool, bool)>,
}
impl Saved {
    fn read(&mut self) -> Option<(bool, bool)> {
        let p = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join(r"discord\phoenix\roaming_prefs.json");
        let of = std::fs::metadata(&p).and_then(|m| m.modified()).ok()?;
        if self.of != Some(of) {
            // It may be half written. Then the next look is soon.
            if let Some(says) = std::fs::read_to_string(&p).ok().and_then(|s| discord::saved(&s)) {
                (self.of, self.says) = (Some(of), Some(says));
            }
        }
        self.says
    }
}
/// The pictures of the servers, out of the picture of the window. A number that lies on one spoils it a little, so another is
/// taken once that is gone, and so is one taken while they are `moving`. With `new` only those without a good one are taken.
fn pictures(ui: &IUIAutomation, window: HWND, good: &mut HashSet<String>, moving: bool, new: bool) -> Result<Vec<(String, Pixels)>> {
    unsafe {
        if IsIconic(window).as_bool() || !IsWindowVisible(window).as_bool() {
            return Ok(vec![]);
        }
        let ask = ui.CreateCacheRequest()?;
        for p in [UIA_NamePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsOffscreenPropertyId] {
            ask.AddProperty(p)?;
        }
        let found = ui.ElementFromHandle(window)?.FindAllBuildCache(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(SERVER))?, &ask)?;
        let mut at = vec![];
        for i in 0..found.Length()? {
            let e = found.GetElement(i)?;
            if !e.CachedIsOffscreen()?.as_bool() {
                at.push((discord::server(&e.CachedName()?.to_string(), false), e.CachedBoundingRectangle()?));
            }
        }
        let spot = if found.Length()? > 0 { Spot::new(found.GetElement(0)?, window) } else { None };
        let side = at.iter().map(|a| a.1.bottom - a.1.top).max().unwrap_or(0);
        let Some((all, bgra)) = crate::wallpaper::capture_window(window) else { return Ok(vec![]) };
        // They were scrolled in the meantime, so nothing is where it was.
        if spot.is_none_or(|s| s.moved(window)) {
            return Ok(vec![]);
        }
        let (w, h) = (all.right - all.left, all.bottom - all.top);
        let mut out = vec![];
        for (s, r) in at {
            let (x, y) = ((r.left + r.right - side) / 2 - all.left, r.top - all.top);
            let clean = s.mentions == 0;
            // One that is cut off at the end of the list is not whole.
            if side < 16 || r.bottom - r.top != side || x < 0 || y < 0 || x + side > w || y + side > h || ((new || !clean) && good.contains(&s.name)) {
                continue;
            }
            let mut p = Pixels { w: side as u32, h: side as u32, bgra: Vec::with_capacity((side * side * 4) as usize) };
            for row in y..y + side {
                let i = ((row * w + x) * 4) as usize;
                p.bgra.extend_from_slice(&bgra[i..i + side as usize * 4]);
            }
            p.bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|c| c[3] = 255);
            if p.bgra.as_chunks::<4>().0.iter().all(|c| *c == p.bgra[..4]) {
                continue;
            }
            if clean && !moving {
                good.insert(s.name.clone());
            }
            out.push((s.name, p));
        }
        Ok(out)
    }
}

fn until<T>(times: u32, ms: u64, f: impl Fn() -> Option<T>) -> Option<T> {
    for i in 0..times {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(ms));
        }
        if let Some(x) = f() {
            return Some(x);
        }
    }
    None
}
fn state(b: &IUIAutomationElement) -> Option<bool> {
    unsafe { b.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).ok()?.CurrentToggleState().ok().map(|s| s == ToggleState_On) }
}
fn toggle(b: &IUIAutomationElement) -> Result<()> {
    unsafe { b.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?.Toggle() }
}
fn one(ui: &IUIAutomation, window: HWND, id: &str) -> Result<IUIAutomationElement> {
    unsafe { ui.ElementFromHandle(window)?.FindFirst(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(id))?) }
}
/// Discord of old gives its buttons no names of their own; there they are told by what is written on them, in English.
fn named(ui: &IUIAutomation, window: HWND, name: &str) -> Result<IUIAutomationElement> {
    unsafe {
        let is =
            ui.CreateAndCondition(&ui.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(name))?, &ui.CreatePropertyCondition(UIA_IsTogglePatternAvailablePropertyId, &VARIANT::from(true))?)?;
        ui.ElementFromHandle(window)?.FindFirst(TreeScope_Descendants, &is)
    }
}
fn find(ui: &IUIAutomation, window: HWND) -> Result<Known> {
    let mute = one(ui, window, MUTE).or_else(|_| named(ui, window, "Mute"))?;
    let deafen = one(ui, window, DEAFEN).or_else(|_| named(ui, window, "Deafen"))?;
    Ok(Known { window, mute, deafen })
}

fn look(ui: &IUIAutomation, window: HWND, known: &mut Option<Known>, all: Option<&mut Bar>, last: Look) -> Look {
    let voice = |k: &Known| Some((state(&k.mute)?, state(&k.deafen)?));
    let mut now = known.as_ref().and_then(voice);
    if now.is_none() {
        *known = find(ui, window).ok();
        now = known.as_ref().and_then(voice);
    }
    let mut l = Look { there: true, muted: now.map(|n| n.0), deaf: now.map(|n| n.1), ..last };
    if let Some(all) = all {
        if let Ok((servers, call, chat)) = lists(ui, window) {
            (*all, l.call, l.chat) = (servers, call, chat);
        }
    }
    l
}
/// The servers and folders in sight.
type Bar = Vec<(IUIAutomationElement, Item)>;
type Lists = (Bar, Option<String>, Option<Chat>);
/// Everything in one question, with the answers along with it.
fn lists(ui: &IUIAutomation, window: HWND) -> Result<Lists> {
    unsafe {
        let ids = [SERVER, CHANNEL, CALL, FOLDER].iter().map(|id| ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(*id))).collect::<Result<Vec<_>>>()?;
        let any = ui.CreateOrCondition(&ui.CreateOrCondition(&ids[0], &ids[1])?, &ui.CreateOrCondition(&ids[2], &ids[3])?)?;
        let ask = ui.CreateCacheRequest()?;
        for p in [UIA_AutomationIdPropertyId, UIA_NamePropertyId, UIA_ValueValuePropertyId, UIA_SelectionItemIsSelectedPropertyId, UIA_PositionInSetPropertyId, UIA_SizeOfSetPropertyId] {
            ask.AddProperty(p)?;
        }
        let found = ui.ElementFromHandle(window)?.FindAllBuildCache(TreeScope_Descendants, &any, &ask)?;
        let (mut servers, mut call, mut chat) = (vec![], None, None);
        let title = title(window);
        let open = discord::title(&title);
        for i in 0..found.Length()? {
            let e = found.GetElement(i)?;
            let name = e.CachedName()?.to_string();
            match e.CachedAutomationId()?.to_string().as_str() {
                id @ (SERVER | FOLDER) => {
                    let number = |p| e.GetCachedPropertyValue(p).ok().and_then(|v| i32::try_from(&v).ok()).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
                    let here = e.GetCachedPropertyValue(UIA_SelectionItemIsSelectedPropertyId).ok().and_then(|v| bool::try_from(&v).ok()).unwrap_or(false);
                    let (place, of) = (number(UIA_PositionInSetPropertyId), number(UIA_SizeOfSetPropertyId));
                    let server = (id == SERVER).then(|| discord::server(&name, here));
                    servers.push((e, Item { place, of, server }));
                }
                CALL => call = Some(name),
                _ => {
                    let Some((is, server)) = open.filter(|(n, _)| chat.is_none() && n.trim_start_matches(['#', '@']) == discord::channel(&name)) else { continue };
                    let path = e.GetCachedPropertyValue(UIA_ValueValuePropertyId).ok().and_then(|v| BSTR::try_from(&v).ok()).unwrap_or_default().to_string();
                    chat = discord::link(&path).map(|_| Chat { path, name: is.into(), server: server.into() });
                }
            }
        }
        Ok((servers, call, chat))
    }
}
fn select(ui: &IUIAutomation, window: HWND, name: &str) -> Result<()> {
    unsafe {
        let all = ui.ElementFromHandle(window)?.FindAll(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(SERVER))?)?;
        for i in 0..all.Length()? {
            let e = all.GetElement(i)?;
            if discord::server(&e.CurrentName()?.to_string(), false).name == name {
                return e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)?.Select();
            }
        }
        Err(E_FAIL.into())
    }
}
fn title(h: HWND) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}
/// Its main window, also while it is minimised or hidden in the tray.
fn window() -> Option<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let mut pid = 0;
        unsafe {
            if GetWindowTextLengthW(h) > 0 && title(h).ends_with("Discord") {
                GetWindowThreadProcessId(h, Some(&mut pid));
                let ours = |p: String| {
                    let p = p.to_ascii_lowercase();
                    [r"\discord.exe", r"\discordptb.exe", r"\discordcanary.exe"].iter().any(|e| p.ends_with(e))
                };
                if process_path(pid).is_some_and(ours) {
                    *(l.0 as *mut Option<HWND>) = Some(h);
                    return false.into();
                }
            }
        }
        true.into()
    }
    let mut out: Option<HWND> = None;
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize)) };
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Reads the Discord that is running and says nothing of what is in it. It presses nothing.
    #[test]
    #[ignore]
    fn reads_discord() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ui = asks().unwrap();
            let w = window().expect("Discord is running");
            let mut known: Option<Known> = None;
            let t = std::time::Instant::now();
            known = known.or_else(|| until(8, 120, || find(&ui, w).ok()));
            println!("found {} after {:?}", known.is_some(), t.elapsed());
            let t = Instant::now();
            let v = pictures(&ui, w, &mut HashSet::new(), false, false).unwrap();
            println!("pictures {} of {:?} in {:?}, saved {:?}", v.len(), v.first().map(|p| &p.1), t.elapsed(), Saved::default().read());
            for (all, wait) in [(true, 0), (false, 0), (false, 8000), (true, 0), (false, 15000), (true, 0)] {
                std::thread::sleep(Duration::from_millis(wait));
                let t = std::time::Instant::now();
                let mut bar = vec![];
                let l = look(&ui, w, &mut known, all.then_some(&mut bar), Look::default());
                println!(
                    "all {all} {:?}: muted {:?} deaf {:?} call {} servers {} unread {} here {} chat {}",
                    t.elapsed(),
                    l.muted,
                    l.deaf,
                    l.call.is_some(),
                    bar.len(),
                    bar.iter().filter(|b| b.1.server.as_ref().is_some_and(|s| s.unread)).count(),
                    bar.iter().filter(|b| b.1.server.as_ref().is_some_and(|s| s.here)).count(),
                    l.chat.is_some()
                );
            }
        }
    }
}
