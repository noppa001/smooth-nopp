//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::looks::{Asks, Looks};
use smooth_core::store;
use smooth_core::toast::{asks, face, lines, session, source, Click, Face};
use std::collections::{BTreeMap, HashSet};
use std::ffi::CStr;
use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::System::Com::{CoAllowSetForegroundWindow, CoCreateInstance, CLSCTX_LOCAL_SERVER};
use windows::Win32::UI::Notifications::INotificationActivationCallback;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    pub click: Option<Click>,
    /// The website, when a browser passes on what one of them says.
    pub source: Option<String>,
    /// The tray icon it came with, whose program wants to know about a click.
    pub tray: Option<crate::tray::Icon>,
    /// It waits for an answer, which only the banner of Windows can take.
    pub asks: bool,
}
impl Note {
    /// The program, and the website if there is one.
    pub fn whole_sender(&self) -> String {
        self.source.as_ref().map_or_else(|| self.app.clone(), |s| format!("{} · {s}", self.app))
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    /// One is about to come, and somebody waits for it.
    Expect,
    Remove(u32),
    Clear,
    /// The end of it. Without this it goes on, even when nobody can ask for anything any more.
    Stop,
}

/// How often to see whether something was written. Windows does tell when a folder changes, but not while the file stays
/// open, and it does: a notification would be a minute late.
pub(crate) const TURN: Duration = Duration::from_millis(500);
/// How long the list may be out of reach before Windows is asked instead.
const PATIENCE: Duration = Duration::from_millis(7500);
const IDLE: Duration = Duration::from_secs(60);

/// Windows counts tenths of a microsecond since 1601.
pub(crate) const SECOND: i64 = 10_000_000;
pub(crate) const EPOCH: i64 = 11_644_473_600;

/// The list that Windows itself keeps.
pub(crate) fn database() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
pub(crate) type Stamp = (u64, SystemTime);
/// Changes whenever a notification comes or goes, and costs next to nothing to ask for. The time in the
/// folder lags behind, only an open file tells the real one.
pub(crate) fn stamp() -> Option<(Stamp, Option<Stamp>)> {
    let of = |p: PathBuf| {
        let m = File::open(p).ok()?.metadata().ok()?;
        Some((m.len(), m.modified().ok()?))
    };
    let db = database()?;
    // New entries go to a second file first, which is not always there.
    Some((of(db.clone())?, of(db.with_extension("db-wal"))))
}

/// Read them from the list that Windows itself keeps. Asking for it makes Windows write that list anew, many megabytes
/// when it is long, and the official way to the words of a notification brings some builds of Windows 11 down, along with
/// whoever asked, as soon as there are three of them. It also leaves out the pictures. `None` when the list cannot be
/// read or looks different than expected. `known` are those from the last time.
fn read(known: &[Note]) -> Option<Vec<Note>> {
    notes(&Db::open(&database()?)?, crate::util::now(), crate::privacy::boot() as i64, known)
}
fn notes(db: &Db, now: i64, booted: i64, known: &[Note]) -> Option<Vec<Note>> {
    // One that has run out stays there for a while. Some are only good until Windows starts anew.
    const ALL: &CStr = c"SELECT n.Id, n.Payload, h.PrimaryId, n.ArrivalTime, CASE WHEN n.ExpiresOnReboot IN (1, 'TRUE') THEN n.BootId END, n.\"Group\", coalesce(n.Tag, '') FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'toast' AND (coalesce(n.ExpiryTime, 0) = 0 OR n.ExpiryTime > ?1)";
    // What the sender gave apart from the text, which then only says `{name}` in that place.
    const VALUES: &CStr = c"SELECT Key, Value FROM NotificationData WHERE NotificationId = ?1";
    let mut out = vec![];
    for row in db.rows(ALL, (now + EPOCH) * SECOND)? {
        let [id, xml, sender, at, boot, group, tag] = <[String; 7]>::try_from(row).ok()?;
        // The clock may have been set a little since then.
        if boot.parse::<i64>().is_ok_and(|b| b != 0 && b.saturating_add(300 * SECOND) < booted) {
            continue;
        }
        let id: u32 = id.parse().ok()?;
        // Without that table there is still the text.
        let values = if xml.contains('{') { db.rows(VALUES, id as i64).unwrap_or_default() } else { vec![] };
        let values: Vec<(String, String)> = values.into_iter().filter_map(|r| <[String; 2]>::try_from(r).ok()).map(|[k, v]| (k, v)).collect();
        let mut lines = lines(&xml, &values);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            click: session(&sender, &group).map(Click::Open).or_else(|| smooth_core::toast::click(&xml, &tag)),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / SECOND - EPOCH,
            face: face(&xml),
            source: source(&xml, &values),
            asks: asks(&xml),
            tray: None,
        });
    }
    Some(out)
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / SECOND - EPOCH,
        face: None,
        click: None,
        source: None,
        // There is no telling, so Windows had better show it.
        asks: true,
        tray: None,
    })
}

fn tell(class: &GUID, aumid: &str, words: &str) -> Result<()> {
    unsafe {
        let who: INotificationActivationCallback = CoCreateInstance(class, None, CLSCTX_LOCAL_SERVER)?;
        // It may come to the front.
        let _ = CoAllowSetForegroundWindow(&who, None);
        crate::wins::let_forward();
        who.Activate(&HSTRING::from(aumid), &HSTRING::from(words), &[])
    }
}

/// Removing or clearing a notification through the listener does not always take: Windows keeps handing
/// the same ones back, so they would reappear. We remember the ids the user got rid of and leave them out
/// until Windows drops them for good. That may take days, so they are written down with the time they came at.
type Gone = BTreeMap<u32, i64>;
fn gone_file() -> PathBuf {
    crate::util::data_dir().join("cleared.json")
}
/// Whether this is one of them, and not a later one that was given the same number.
fn is_gone(gone: &Gone, id: u32, at: i64) -> bool {
    gone.get(&id).is_some_and(|g| (g - at).abs() < 120)
}
/// Once Windows forgets one, so do we. `present` is what it lists now. Nothing at all may also mean that its list is
/// just being written anew.
fn still_gone(gone: &mut Gone, present: &[(u32, i64)]) {
    if !present.is_empty() {
        gone.retain(|id, at| present.iter().any(|p| p.0 == *id && (p.1 - *at).abs() < 120));
    }
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let _ = tx.send(Cmd::Look);
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        let mut denied = !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join()));
        if denied {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        // Since when it cannot be read, and when to ask Windows instead.
        let (mut late, mut asks): (Option<Instant>, _) = (None, Asks::default());
        let mut seen: Option<HashSet<u32>> = None;
        // The ones the user removed or cleared, kept out until Windows stops listing them.
        let mut gone: Gone = store::load(&gone_file());
        let mut written = gone.clone();
        let (mut looks, mut before) = (Looks::default(), Instant::now());
        let mut hurry: Option<Instant> = None;
        loop {
            // The change event only works for packaged apps, so see whether something was written. Now and then look
            // anyway: some run out.
            match rx.recv_timeout(if hurry.is_some_and(|t| t > Instant::now()) { Duration::from_millis(80) } else { TURN }) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                    let at = last.iter().find(|n| n.id == id).map_or_else(crate::util::now, |n| n.at);
                    gone.entry(id).or_insert(at);
                    looks.again();
                }
                Ok(Cmd::Clear) => {
                    // `ClearNotifications` finds nothing unless the program was installed as a package.
                    for n in &last {
                        let _ = l.RemoveNotification(n.id);
                    }
                    gone.extend(last.iter().map(|n| (n.id, n.at)));
                    looks.again();
                }
                Ok(Cmd::Look) => looks.again(),
                Ok(Cmd::Expect) => {
                    hurry = Some(Instant::now() + Duration::from_secs(3));
                    looks.again();
                }
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Cmd::Stop) | Err(_) => break,
            }
            if gone != written && store::save(&gone_file(), &gone).is_ok() {
                written = gone.clone();
            }
            if before.elapsed() >= IDLE {
                looks.again();
            }
            // Before the look: what is written during it counts for the next one.
            if !looks.due(stamp()) {
                continue;
            }
            before = Instant::now();
            let access = l.GetAccessStatus();
            if !allowed(access.clone()) {
                // It can be taken back at any time. No answer is not a no.
                if access.is_ok() && !std::mem::replace(&mut denied, true) {
                    post(Event::Denied);
                }
                looks.again();
                continue;
            }
            let mut now: Vec<Note> = match read(&last) {
                Some(v) => {
                    late = None;
                    still_gone(&mut gone, &v.iter().map(|n| (n.id, n.at)).collect::<Vec<_>>());
                    v
                }
                // Windows may be busy with it.
                None if late.get_or_insert_with(Instant::now).elapsed() < PATIENCE => {
                    looks.again();
                    continue;
                }
                None => {
                    let mark = stamp();
                    if asks.due(mark, Instant::now()) {
                        let list = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join());
                        asks.asked(Instant::now(), list.is_ok());
                        // To see how it was left.
                        looks.again();
                        let Ok(list) = list else { continue };
                        list.into_iter().filter_map(|n| ask(&n).ok()).collect()
                    } else if seen.is_some() {
                        if !asks.knows(&mark) {
                            looks.again();
                        }
                        // Still the same, except for what the user got rid of.
                        last.clone()
                    } else {
                        looks.again();
                        continue;
                    }
                }
            };
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            // Leave out the ones the user got rid of, so a closed panel stays cleared.
            now.retain(|n| !is_gone(&gone, n.id, n.at));
            now.sort_by_key(|n| std::cmp::Reverse((n.at, n.id)));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
            seen = Some(ids);
            // Even if there is nothing, now that it may be read.
            if std::mem::take(&mut denied) || now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

/// Who hears about clicks, by the name of the sender. Looking for it takes too long to begin with it at the click.
static LISTENERS: Mutex<Vec<(String, Option<GUID>)>> = Mutex::new(vec![]);
/// A notification has come: find out who is to be told if it is clicked.
pub fn prepare(aumid: &str, app: &str) -> Option<GUID> {
    let c = crate::apps::listener(aumid).or_else(|| crate::apps::listener(app).filter(|_| app != aumid));
    let mut all = LISTENERS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|l| l.0 != aumid);
    all.push((aumid.into(), c));
    c
}
/// Tell the program that sent it that it was clicked, as Windows does. It can then show what it is about, and is started
/// first if need be. False if it cannot be told.
pub fn click(aumid: &str, app: &str, words: &str) -> bool {
    let known = LISTENERS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|l| l.0 == aumid).map(|l| l.1);
    let Some(class) = known.unwrap_or_else(|| prepare(aumid, app)) else { return false };
    tell(&class, aumid, words).is_ok()
}

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(psz_sound: *const u16, hmod: *mut std::ffi::c_void, fdw_sound: u32) -> i32;
}

fn expand_env(path: &str) -> String {
    if !path.contains('%') {
        return path.to_string();
    }
    let wide = HSTRING::from(path);
    unsafe {
        let needed = windows::Win32::System::Environment::ExpandEnvironmentStringsW(&wide, None);
        if needed == 0 {
            return path.to_string();
        }
        let mut buf = vec![0u16; needed as usize];
        let written = windows::Win32::System::Environment::ExpandEnvironmentStringsW(&wide, Some(&mut buf));
        if written == 0 {
            return path.to_string();
        }
        crate::util::text(&buf[..written.min(buf.len() as u32) as usize])
    }
}

/// Plays the user's configured Windows default notification sound asynchronously.
/// Respects `(None)` when the Windows Sound event is cleared.
pub fn play_sound() {
    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_ALIAS: u32 = 0x0001_0000;
    const SND_FILENAME: u32 = 0x0002_0000;
    let key = r"AppEvents\Schemes\Apps\.Default\Notification.Default\.Current";
    match crate::util::reg_text(windows::Win32::System::Registry::HKEY_CURRENT_USER, key, "") {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return;
            }
            let path = expand_env(trimmed);
            let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let _ = PlaySoundW(wide.as_ptr(), std::ptr::null_mut(), SND_FILENAME | SND_ASYNC | SND_NODEFAULT);
            }
        }
        None => {
            let alias: Vec<u16> = "Notification.Default".encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let _ = PlaySoundW(alias.as_ptr(), std::ptr::null_mut(), SND_ALIAS | SND_ASYNC | SND_NODEFAULT);
            }
        }
    }
}

/// Opens the classic Windows Sound control panel directly on the **Sounds** tab.
pub fn open_sound_settings() {
    crate::util::run("rundll32.exe", "shell32.dll,Control_RunDLL mmsys.cpl,,2", false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Notifications::*;

    /// Stands for a program that listens to clicks.
    #[implement(INotificationActivationCallback)]
    struct Ear(std::sync::mpsc::Sender<(String, String)>);
    impl INotificationActivationCallback_Impl for Ear_Impl {
        fn Activate(&self, app: &PCWSTR, words: &PCWSTR, _: *const NOTIFICATION_USER_INPUT_DATA, _: u32) -> Result<()> {
            let _ = unsafe { self.0.send((app.to_string()?, words.to_string()?)) };
            Ok(())
        }
    }
    #[implement(IClassFactory)]
    struct Door(INotificationActivationCallback);
    impl IClassFactory_Impl for Door_Impl {
        fn CreateInstance(&self, _: Ref<IUnknown>, iid: *const GUID, out: *mut *mut std::ffi::c_void) -> Result<()> {
            unsafe { self.0.query(iid, out).ok() }
        }
        fn LockServer(&self, _: BOOL) -> Result<()> {
            Ok(())
        }
    }
    #[test]
    fn the_program_hears_of_a_click() {
        let class = GUID::from_u128(0x3f0c1a52_7d6e_4b1c_9a57_52c1d90e6b11 ^ std::process::id() as u128);
        let (tx, rx) = channel();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            assert!(tell(&class, "Some.App", "a").is_err(), "nobody listens yet");
            let door: IClassFactory = Door(Ear(tx).into()).into();
            let open = CoRegisterClassObject(&class, &door, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap();
            tell(&class, "Some.App", "action=open&chat=7").unwrap();
            CoRevokeClassObject(open).unwrap();
        }
        assert_eq!(rx.try_recv().unwrap(), ("Some.App".to_string(), "action=open&chat=7".to_string()));
    }
    #[test]
    fn only_current_toasts_are_read() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        assert!(notes(&db, 0, 0, &[]).is_none(), "a list that looks different is not an empty one");
        for sql in [
            c"CREATE TEMP TABLE NotificationHandler (RecordId, PrimaryId)",
            c"CREATE TEMP TABLE Notification (Id, HandlerId, Type, Payload, ExpiryTime, ArrivalTime, ExpiresOnReboot, BootId, \"Group\", Tag)",
            c"INSERT INTO NotificationHandler VALUES (1, 'Some.App')",
            c"INSERT INTO Notification SELECT column1, 1, column2, '<toast><visual><binding><text>Hi</text><text>there</text></binding></visual></toast>', (column3 + 11644473600) * 10000000, (900 + 11644473600) * 10000000, column4, column5 * 10000000, NULL, CASE column1 WHEN 1 THEN 'abc' END
              FROM (VALUES (1, 'toast', 1001, 0, 100), (2, 'toast', 1000, 0, 500), (3, 'toast', -11644473600, 1, 500), (4, 'toast', NULL, 'TRUE', 0), (5, 'badge', 1001, 0, 500),
                            (6, 'toast', NULL, 1, 100), (7, 'toast', NULL, 'TRUE', 100), (8, 'toast', NULL, 1, 450))",
        ] {
            db.rows(sql, 0).unwrap();
        }
        let known = Note { id: 9, app: "Some app".into(), aumid: "Some.App".into(), title: String::new(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false };
        let all = notes(&db, 1000, 500 * SECOND, std::slice::from_ref(&known)).unwrap();
        assert_eq!(all.iter().map(|n| n.id).collect::<Vec<_>>(), [1, 3, 4, 8], "2 has run out, 5 is no toast, 6 and 7 are from before the restart");
        assert_eq!(all[0], Note { id: 1, title: "Hi".into(), body: "there".into(), at: 900, click: Some(Click::Tell("type=click&tag=abc".into())), ..known });
        assert_eq!(all[1].click, Some(Click::Tell(String::new())), "without a tag");
        for sql in [
            c"CREATE TEMP TABLE NotificationData (NotificationId, Key, Value)",
            c"INSERT INTO NotificationData VALUES (1, 'who', 'Jan'), (3, 'who', 'Ola')",
            c"UPDATE Notification SET Payload = replace(Payload, 'Hi', '{who}')",
        ] {
            db.rows(sql, 0).unwrap();
        }
        let all = notes(&db, 1000, 500 * SECOND, &[]).unwrap();
        assert_eq!(all.iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), ["Jan", "Ola", "{who}", "{who}"]);
    }

    #[test]
    fn cleared_notifications_stay_gone_until_windows_drops_them() {
        // The user cleared while 1, 2 and 3 were listed.
        let all = [(1, 1000), (2, 2000), (3, 3000)];
        let mut gone = Gone::from(all);
        let held = |g: &Gone| all.iter().filter(|(id, at)| is_gone(g, *id, *at)).map(|n| n.0).collect::<Vec<_>>();
        // Windows keeps handing the same ones back: still left out, so the reopened panel is empty.
        still_gone(&mut gone, &all);
        assert_eq!(held(&gone), [1, 2, 3]);
        // Also after Smooth was started again, and when the list was empty for a moment.
        let mut gone: Gone = serde_json::from_str(&serde_json::to_string(&gone).unwrap()).unwrap();
        still_gone(&mut gone, &[]);
        assert_eq!(held(&gone), [1, 2, 3]);
        // Windows finally drops 2: forgotten, the other two stay out. A new one is not held back.
        still_gone(&mut gone, &[(1, 1000), (3, 3000), (4, 4000)]);
        assert_eq!(held(&gone), [1, 3]);
        assert!(!is_gone(&gone, 4, 4000));
    }

    #[test]
    fn a_number_that_is_used_again_is_not_held_back() {
        let mut gone = Gone::from([(7, 1000)]);
        assert!(is_gone(&gone, 7, 1001), "the clocks may differ a little");
        assert!(!is_gone(&gone, 7, 90_000));
        still_gone(&mut gone, &[(7, 90_000)]);
        assert!(gone.is_empty());
    }
}
