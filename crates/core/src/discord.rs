//! What Discord's window says, taken apart: its servers, its chats and the voice buttons.
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Server {
    pub name: String,
    pub unread: bool,
    pub mentions: u32,
    /// It is the one that is open.
    pub here: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Chat {
    /// Where it is: `/channels/<server>/<channel>`.
    pub path: String,
    pub name: String,
    pub server: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub there: bool,
    /// `None` when its button is not to be seen.
    pub muted: Option<bool>,
    pub deaf: Option<bool>,
    /// The voice channel the user is in.
    pub call: Option<String>,
    pub servers: Vec<Server>,
    pub chat: Option<Chat>,
}

/// Something on the bar of servers, in the order it stands there: its place, counted from 1, and out of how many.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub place: u32,
    pub of: u32,
    /// `None`: a folder. It has a place like a server, and those in it are counted from 1 again.
    pub server: Option<Server>,
}
/// Where a server is: its place on the bar, or that of its folder and then the place in there.
type At = (u32, u32);

/// The bar of servers. Discord builds only the part of it that is to be seen, so what was seen before is kept, each at its place.
#[derive(Default)]
pub struct Rail {
    at: BTreeMap<At, Server>,
    of: u32,
}
impl Rail {
    /// What is to be seen now. `open` is the server that is open.
    pub fn see(&mut self, seen: Vec<Item>, open: &str) {
        if !seen.iter().any(|i| i.server.is_some()) {
            return;
        }
        // Discord of old says no places.
        let placed = seen.iter().all(|i| i.place > 0 && i.of > 0);
        let (of, seen) = if placed { self.places(seen) } else { (0, (1..).zip(seen.into_iter().filter_map(|i| i.server)).map(|(n, s)| ((n, 0), s)).collect()) };
        let old = std::mem::take(&mut self.at);
        // Where those that are still there were before: whoever came or went moved the others along. One that went further was dragged,
        // and says nothing about the others.
        let far = of.abs_diff(self.of).max(1);
        let moved: Vec<(At, At)> = old.iter().filter_map(|(p, o)| Some((*p, seen.iter().find(|s| s.1.name == o.name)?.0))).collect();
        // None of them, and another number: that is another account.
        if placed && (!moved.is_empty() || self.of == of) {
            for (p, mut s) in old {
                if seen.iter().any(|n| n.1.name == s.name) {
                    continue;
                }
                let near = moved.iter().filter(|(a, b)| (a.1 == 0) == (b.1 == 0) && a.0.abs_diff(b.0) <= far).min_by_key(|m| m.0 .0.abs_diff(p.0));
                let to = near.map_or(p.0 as i64, |m| p.0 as i64 + m.1 .0 as i64 - m.0 .0 as i64);
                if (1..=of as i64).contains(&to) {
                    s.here = s.name == open;
                    self.at.insert((to as u32, p.1), s);
                }
            }
        }
        self.at.extend(seen);
        self.of = of;
    }
    /// How long the bar is, and where each server on it is.
    fn places(&self, seen: Vec<Item>) -> (u32, Vec<(At, Server)>) {
        // Those at the top may be in a folder that is out of sight already. Then they do not go on in what follows them.
        let first = seen.windows(2).position(|w| w[1].place != w[0].place + 1 || w[1].of != w[0].of || w[0].server.is_none()).map_or(seen.len(), |i| i + 1);
        let after = seen.get(first).filter(|_| seen[first - 1].server.is_some());
        let known = |n: &str| self.at.iter().find(|(_, s)| s.name == n).map(|(at, _)| *at);
        let name = |i: &Item| i.server.as_ref().map(|s| s.name.clone()).unwrap_or_default();
        // Its place, and what is expected next within it, out of how many.
        let mut folder: Option<(u32, u32, u32)> = match after {
            Some(a) => Some((a.place - 1, seen[0].place, seen[0].of)),
            None if seen[0].server.is_some() && self.of > 0 && seen[0].of != self.of => known(&name(&seen[0])).filter(|at| at.1 > 0).map(|at| (at.0, seen[0].place, seen[0].of)),
            None => None,
        };
        let (mut of, mut out) = (0, vec![]);
        for i in seen {
            let inside = folder.filter(|(_, next, n)| i.place == *next && (*n == 0 || i.of == *n));
            match (i.server, inside) {
                (None, _) => (folder, of) = (Some((i.place, 1, 0)), i.of),
                (Some(s), Some((f, next, _))) => {
                    out.push(((f, next), s));
                    folder = Some((f, next + 1, i.of));
                }
                (Some(s), None) => {
                    out.push(((i.place, 0), s));
                    (folder, of) = (None, i.of);
                }
            }
        }
        (if of == 0 { self.of } else { of }, out)
    }
    pub fn all(&self) -> Vec<Server> {
        self.at.values().cloned().collect()
    }
}

/// Whether the user is muted and deafened. Two places tell of it, and each can lag behind: Discord's window says nothing new while
/// it is minimised, and its file is written a little later. So whoever changed last is believed, and so is what was pressed.
#[derive(Default)]
pub struct Voice {
    now: Option<(bool, bool)>,
    window: Option<(bool, bool)>,
    file: Option<(bool, bool)>,
}
impl Voice {
    pub fn now(&self) -> Option<(bool, bool)> {
        self.now
    }
    /// What each says at this moment, if it can be asked.
    pub fn heard(&mut self, window: Option<(bool, bool)>, file: Option<(bool, bool)>) {
        if self.now.is_none() {
            self.now = file.or(window);
        }
        for (new, old) in [(window, &mut self.window), (file, &mut self.file)] {
            if new.is_some() && new != *old {
                if old.is_some() {
                    self.now = new;
                }
                *old = new;
            }
        }
    }
    pub fn pressed(&mut self, now: (bool, bool)) {
        self.now = Some(now);
    }
    /// The file has had the time to follow a press by now.
    pub fn settle(&mut self) {
        self.now = self.file.or(self.now);
    }
}
/// What Discord has written down: muted, and deafened. Who hears nothing is not heard either.
pub fn saved(file: &str) -> Option<(bool, bool)> {
    let all: serde_json::Value = serde_json::from_str(file).ok()?;
    let v: serde_json::Value = serde_json::from_str(all.get("libdiscord.voice.self_mute_deaf")?.as_str()?).ok()?;
    let deaf = v.get("deaf")?.as_bool()?;
    Some((v.get("mute")?.as_bool()? || deaf, deaf))
}

/// What is said before a name: whether there is something new, and how often the user is mentioned.
fn news(label: &str) -> (bool, u32, &str) {
    let Some((first, rest)) = label.split_once(", ") else { return (false, 0, label) };
    if ["unread", "unread messages"].iter().any(|w| first.eq_ignore_ascii_case(w)) {
        return (true, 0, rest);
    }
    match first.split_once(' ') {
        Some((n, "mention" | "mentions")) if n.parse::<u32>().is_ok() => {
            // Both can be said, one after the other.
            (true, n.parse().unwrap_or(0), news(rest).2)
        }
        _ => (false, 0, label),
    }
}
pub fn server(label: &str, here: bool) -> Server {
    let (unread, mentions, name) = news(label.trim());
    Server { name: name.into(), unread, mentions, here }
}
/// `unread, general (text channel)` is `general`.
pub fn channel(label: &str) -> &str {
    let name = news(label.trim()).2;
    name.rsplit_once(" (").filter(|(_, kind)| kind.ends_with(')')).map_or(name, |x| x.0)
}
/// The chat and its server, from the title of the window.
pub fn title(s: &str) -> Option<(&str, &str)> {
    let s = s.strip_suffix(" - Discord")?.trim();
    // `(3) #general`: how many are new.
    let s = s.strip_prefix('(').and_then(|r| r.split_once(") ")).filter(|(n, _)| n.parse::<u32>().is_ok()).map_or(s, |x| x.1);
    let (chat, server) = s.split_once(" | ").unwrap_or((s, ""));
    (!chat.is_empty()).then_some((chat, server))
}
/// The link to a chat. Nothing but numbers goes into it.
pub fn link(path: &str) -> Option<String> {
    let id = |s: &str| (15..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let mut parts = path.strip_prefix("/channels/")?.split('/');
    let (server, chat) = (parts.next()?, parts.next()?);
    ((server == "@me" || id(server)) && id(chat) && parts.next().is_none()).then(|| format!("discord://-{path}"))
}
/// The one seen now comes first.
pub fn remember(all: &mut Vec<Chat>, c: &Chat, most: usize) -> bool {
    if all.first() == Some(c) {
        return false;
    }
    all.retain(|x| x.path != c.path);
    all.insert(0, c.clone());
    all.truncate(most);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_told_from_what_is_new() {
        let s = |l| {
            let s = server(l, false);
            (s.name, s.unread, s.mentions)
        };
        assert_eq!(s("Unread messages, Ann | Games"), ("Ann | Games".into(), true, 0));
        assert_eq!(s("1 mention, Rust, but fun"), ("Rust, but fun".into(), true, 1));
        assert_eq!(s("12 mentions, unread messages, Rust"), ("Rust".into(), true, 12));
        assert_eq!(s("Tea, cake"), ("Tea, cake".into(), false, 0), "a comma of its own");
        assert_eq!((channel("unread, general (text channel)"), channel("rules")), ("general", "rules"));
        assert_eq!(channel("plans (old) (text channel)"), "plans (old)");
    }
    #[test]
    fn the_title_names_the_chat() {
        assert_eq!(title("#general | Ann | Games - Discord"), Some(("#general", "Ann | Games")));
        assert_eq!(title("(3) @Ann - Discord"), Some(("@Ann", "")));
        assert_eq!((title("Discord"), title("Discord Updater"), title(" - Discord")), (None, None, None));
    }
    #[test]
    fn a_link_holds_only_numbers() {
        assert_eq!(link("/channels/123456789012345678/223456789012345678").as_deref(), Some("discord://-/channels/123456789012345678/223456789012345678"));
        assert!(link("/channels/@me/223456789012345678").is_some());
        for x in ["", "/channels/1/2", "/channels/123456789012345678", "/channels/@me/223456789012345678/x", "/settings/account", "/channels/@me/22345678901234567\" x"] {
            assert_eq!(link(x), None, "{x}");
        }
    }
    #[test]
    fn who_is_muted_is_told_by_whoever_changed_last() {
        let (on, off) = (Some((true, false)), Some((false, false)));
        let mut v = Voice::default();
        v.heard(off, off);
        assert_eq!(v.now(), off);
        // Pressed while the window is minimised: it goes on saying the old.
        v.pressed((true, false));
        v.heard(off, off);
        assert_eq!(v.now(), on);
        v.heard(off, on);
        v.settle();
        assert_eq!(v.now(), on);
        // The window comes back and catches up, and then the user unmutes in Discord itself.
        v.heard(on, on);
        assert_eq!(v.now(), on);
        v.heard(off, on);
        assert_eq!(v.now(), off, "the window is first");
        v.heard(off, off);
        assert_eq!(v.now(), off);
        // By a shortcut, while the window is minimised.
        v.heard(off, on);
        assert_eq!(v.now(), on);
        // A press that came to nothing.
        v.pressed((false, false));
        v.heard(off, on);
        v.settle();
        assert_eq!(v.now(), on);
        let mut old = Voice::default();
        old.heard(on, None);
        old.pressed((false, false));
        old.settle();
        assert_eq!(old.now(), off, "without a file the press counts");
    }
    #[test]
    fn what_is_written_down_is_read() {
        let f = |m, d| saved(&format!(r#"{{"x":"1","libdiscord.voice.self_mute_deaf":"{{\"mute\":{m},\"deaf\":{d}}}"}}"#));
        assert_eq!((f(false, false), f(true, false), f(false, true)), (Some((false, false)), Some((true, false)), Some((true, true))));
        assert_eq!((saved(""), saved("{}"), saved(r#"{"libdiscord.voice.self_mute_deaf":"{"}"#)), (None, None, None));
    }
    fn names(r: &Rail) -> String {
        r.all().iter().map(|s| s.name.clone()).collect()
    }
    #[test]
    fn servers_stay_in_order_when_they_scroll_out_of_sight() {
        let v = |of: u32, from: u32, names: &str| names.chars().zip(from..).map(|(c, place)| Item { place, of, server: Some(Server { name: c.into(), ..Default::default() }) }).collect::<Vec<_>>();
        let mut r = Rail::default();
        r.see(v(8, 1, "abc"), "");
        r.see(v(8, 6, "fgh"), "a");
        assert_eq!(names(&r), "abcfgh", "those between were never seen");
        assert!(r.all()[0].here);
        r.see(v(8, 3, "cdef"), "d");
        assert_eq!(names(&r), "abcdefgh");
        assert!(!r.all()[0].here);
        r.see(vec![], "");
        assert_eq!(names(&r), "abcdefgh", "a page without the bar says nothing");
        // One is new at the top, and then one of those out of sight is gone.
        r.see(v(9, 1, "xab"), "");
        assert_eq!(names(&r), "xabcdefgh");
        r.see(v(8, 5, "efgh"), "");
        r.see(v(8, 1, "xacd"), "");
        assert_eq!(names(&r), "xacdefgh");
        r.see(v(3, 1, "pq"), "");
        assert_eq!(names(&r), "pq", "another account");
        r.see(v(0, 0, "a").into_iter().chain(v(0, 0, "b")).collect(), "");
        r.see(v(0, 0, "b").into_iter().chain(v(0, 0, "c")).collect(), "");
        assert_eq!(names(&r), "bc", "without places only what is to be seen");
    }
    /// A bar of 33 with an open folder at 25, 32 and 33, of 1, 4 and 6 servers.
    #[test]
    fn servers_in_folders_stay_with_their_folder() {
        let mut bar = vec![];
        for place in 1..=33 {
            let inside = match place {
                25 => 1,
                32 => 4,
                33 => 6,
                _ => 0,
            };
            let server = |name: String| Some(Server { name, ..Default::default() });
            bar.push(Item { place, of: 33, server: if inside == 0 { server(format!("{place} ")) } else { None } });
            bar.extend((1..=inside).map(|n| Item { place: n, of: inside, server: server(format!("{place}.{n} ")) }));
        }
        let all: String = bar.iter().filter_map(|i| Some(i.server.as_ref()?.name.clone())).collect();
        let at = |n: usize| bar[n..(n + 19).min(bar.len())].to_vec();
        // Down, up, by leaps, and from the middle, wherever the part in sight begins: also within a folder.
        let ways: [Vec<usize>; 5] = [(0..bar.len() - 3).collect(), (0..bar.len() - 3).rev().collect(), vec![0, 13, 25, 0], vec![0, 27, 12, 25], (20..bar.len() - 3).chain((0..20).rev()).collect()];
        for way in ways {
            let mut r = Rail::default();
            way.iter().for_each(|n| r.see(at(*n), ""));
            assert_eq!(names(&r), all, "{way:?}");
        }
        // One that is closed now keeps what is known of it.
        let mut r = Rail::default();
        r.see(bar.clone(), "");
        bar.retain(|i| i.of != 4);
        r.see(bar[20..].to_vec(), "");
        assert_eq!(names(&r), all);
    }
    #[test]
    fn the_newest_chat_is_first_and_there_once() {
        let c = |n: &str| Chat { path: n.into(), name: n.into(), server: String::new() };
        let mut v = vec![];
        assert!(["a", "b", "c", "a"].iter().all(|n| remember(&mut v, &c(n), 2)));
        assert!(!remember(&mut v, &c("a"), 2));
        assert_eq!(v, [c("a"), c("c")]);
    }
}
