//! The Discord island and its panel: the voice buttons, what was written lately, and the ways to chats and servers.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::Island;
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;
const VOICE: f32 = 58.0;
const GAP: f32 = 10.0;
const ROW: f32 = 48.0;
const LINE: f32 = 36.0;
const TITLE: f32 = 26.0;
/// How many chats are remembered.
pub const RECENT: usize = 5;
const NOTES: usize = 5;

/// All its notifications.
pub fn said(st: &State) -> impl Iterator<Item = &Note> {
    st.notes.iter().filter(|n| n.app == "Discord" || n.aumid.to_ascii_lowercase().contains("discord"))
}
/// What Discord has said and nobody has looked at yet, the newest first.
pub fn notes(st: &State) -> Vec<&Note> {
    let mut v: Vec<&Note> = vec![];
    for n in said(st) {
        // Of each chat only the last one.
        if !v.iter().any(|x| x.title == n.title) {
            v.push(n);
        }
    }
    v.truncate(NOTES);
    v
}
/// Its icon is that of the program.
pub fn mark(ui: &mut Ui, r: Rect) {
    match ui.st.apps.iter().find(|a| a.name == "Discord").map(|a| a.id.clone()) {
        Some(id) => ui.picture(&IconRef::App(id), r.center(20.0, 20.0)),
        None => ui.p.icon(g::CHAT, r, 16.0, ui.c.dim),
    }
}
/// On the bar, with how many notifications there are.
pub fn counted(ui: &mut Ui, r: Rect) {
    mark(ui, r);
    let n = said(ui.st).count();
    if n > 0 {
        let s = if n > 99 { "99+".to_string() } else { n.to_string() };
        let w = (ui.p.measure(&s, 9.5, 700).ceil() + 7.0).max(14.0);
        let b = rect(r.cx() + 3.0, r.cy() - 14.0, w, 14.0);
        ui.p.fill(b, 7.0, ui.c.bad);
        ui.center(&s, b, 9.5, 700, Color::WHITE);
    }
}
/// The two voice buttons: what they show, what they are called, and what a press does.
pub fn voice(st: &State) -> [Option<(char, bool, &'static str, Act)>; 2] {
    let l = &st.discord.look;
    [
        l.muted.map(|on| (if on { g::MIC_OFF } else { g::MIC }, on, if on { "Unmute" } else { "Mute" }, Act::DiscordMute(!on))),
        l.deaf.map(|on| (g::HEADPHONES, on, if on { "Undeafen" } else { "Deafen" }, Act::DiscordDeafen(!on))),
    ]
}
/// There is no picture of crossed out headphones, so the line is drawn.
pub fn sign(ui: &Ui, glyph: char, off: bool, r: Rect, size: f32, col: Color) {
    ui.p.icon(glyph, r, size, col);
    if off && glyph == g::HEADPHONES {
        let d = size * 0.5;
        for i in 0..=24 {
            let t = d * (i as f32 / 12.0 - 1.0);
            ui.p.circle(r.cx() + t, r.cy() + t, 0.85, col);
        }
    }
}
/// What the island says, in words.
pub fn detail(st: &State) -> String {
    let l = &st.discord.look;
    let n = said(st).count();
    let mut v: Vec<String> = l.call.iter().cloned().collect();
    v.extend((n > 0).then(|| if n == 1 { "1 notification".to_string() } else { format!("{n} notifications") }));
    v.join(", ")
}

/// How high the list is.
fn list(st: &State) -> f32 {
    let d = &st.discord;
    let part = |n: usize, row: f32| if n == 0 { 0.0 } else { TITLE + n as f32 * row + 6.0 };
    part(notes(st).len(), ROW) + part(d.recent.len(), LINE) + part(d.look.servers.len(), LINE)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let list = if st.discord.look.there { list(st).max(LINE) } else { 90.0 };
    (360.0, (PAD * 2.0 + HEAD + GAP + VOICE + GAP + list).min(ctx.h - 90.0).min(620.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    a.cut_top(GAP);
    let d = &st.discord;
    if let Some(app) = st.apps.iter().find(|x| x.name == "Discord") {
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::WINDOW, "Open Discord", Act::App(app.id.clone()));
    }
    mark(ui, head.cut_left(26.0));
    head.cut_left(6.0);
    ui.text("Discord", head, 15.0, 600, c.text);
    if !d.look.there {
        return ui.empty(a, g::CHAT, "Discord is not running", "");
    }
    let r = a.cut_top(VOICE);
    a.cut_top(GAP);
    ui.card(r);
    let mut q = r.inset(12.0, 9.0);
    if d.look.call.is_some() {
        let b = q.cut_right(40.0);
        ui.p.fill(b, 20.0, c.bad.alpha(0.22));
        ui.p.icon(g::HANG_UP, b, 16.0, c.bad);
        ui.spot(b, "Leave the call", 20.0, Act::DiscordLeave).tip = Some("Leave the call".into());
        q.cut_right(8.0);
    }
    for (glyph, off, label, act) in voice(st).into_iter().flatten().rev() {
        let b = q.cut_right(40.0);
        ui.plate(b, 20.0, if off { c.bad.alpha(0.22) } else { c.track });
        sign(ui, glyph, off, b, 16.0, if off { c.bad } else { c.text });
        ui.spot(b, label, 20.0, act).tip = Some(label.into());
        q.cut_right(8.0);
    }
    let (title, sub) = match &d.look.call {
        Some(call) => (call.as_str(), "In a voice channel"),
        None if d.look.muted.is_none() => ("Voice", "Discord shows no voice buttons"),
        None => ("Voice", "Not in a call"),
    };
    ui.text(title, rect(q.x, q.y + 1.0, q.w, 20.0), 13.5, 600, c.text);
    ui.text(sub, rect(q.x, q.y + 21.0, q.w, 17.0), 12.0, 400, c.dim);
    ui.out.body = Some((a, list(st)));
}

fn heading(ui: &Ui, a: &mut Rect, s: &str) {
    ui.text(s, a.cut_top(TITLE), 12.5, 600, ui.c.dim);
}
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let d = &st.discord;
    let notes = notes(st);
    if !notes.is_empty() {
        let clear = rect(a.right() - 58.0, a.y, 58.0, TITLE - 2.0);
        heading(ui, &mut a, "New messages");
        ui.button(clear, None, "Clear", Kind::Quiet, Act::DiscordClear);
        for n in &notes {
            let mut r = a.cut_top(ROW);
            ui.spot(r.inset(0.0, 1.0), &format!("{}. {}", n.title, n.body), 12.0, Act::DiscordNote(n.id));
            r.cut_left(6.0);
            ui.sender(n, r.cut_left(32.0).center(30.0, 30.0));
            r.cut_left(10.0);
            ui.text(&n.title, rect(r.x, r.y + 5.0, r.w - 6.0, 19.0), 13.0, 600, c.text);
            ui.text(&n.body.replace('\n', " "), rect(r.x, r.y + 24.0, r.w - 6.0, 18.0), 12.0, 400, c.dim);
        }
        a.cut_top(6.0);
    }
    if !d.recent.is_empty() {
        heading(ui, &mut a, "Recent chats");
        for x in &d.recent {
            let mut r = a.cut_top(LINE);
            ui.spot(r.inset(0.0, 1.0), &x.name, 12.0, Act::DiscordChat(x.path.clone()));
            r.cut_left(8.0);
            let w = (ui.p.measure(&x.name, 13.0, 600).ceil() + 2.0).min(r.w * 0.62);
            ui.text(&x.name, r.cut_left(w), 13.0, 600, c.text);
            r.cut_left(8.0);
            ui.text(&x.server, r, 12.0, 400, c.faint);
        }
        a.cut_top(6.0);
    }
    if !d.look.servers.is_empty() {
        heading(ui, &mut a, "Servers");
        for s in &d.look.servers {
            let mut r = a.cut_top(LINE);
            let hit = r.inset(0.0, 1.0);
            if s.here {
                ui.plate(hit, 12.0, c.card);
            }
            ui.spot(hit, &s.name, 12.0, Act::DiscordServer(s.name.clone()));
            r.cut_left(8.0);
            let b = r.cut_left(26.0).center(24.0, 24.0);
            if let Some(p) = d.pictures.get(&s.name) {
                ui.p.image(p, b, 8.0, 1.0);
            } else {
                ui.plate(b, 8.0, c.track);
                let first: String = s.name.chars().find(|x| x.is_alphanumeric()).map(|x| x.to_uppercase().collect()).unwrap_or_default();
                ui.center(&first, b, 12.0, 600, c.dim);
            }
            r.cut_left(10.0);
            let mut end = r.cut_right(34.0);
            if s.mentions > 0 {
                let b = end.cut_right(30.0).center(26.0, 18.0);
                ui.p.fill(b, 9.0, c.bad);
                ui.center(&if s.mentions > 99 { "99+".into() } else { s.mentions.to_string() }, b, 11.0, 600, Color::WHITE);
            } else if s.unread {
                ui.p.circle(end.right() - 15.0, end.cy(), 3.5, c.text);
            }
            ui.text(&s.name, r, 13.0, if s.unread { 600 } else { 400 }, if s.unread || s.here { c.text } else { c.dim });
        }
    }
}
/// Whether the panel is what somebody looks at.
pub fn open(w: Option<&What>) -> bool {
    w == Some(&What::Widget(Island::Discord))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_chat_is_there_once_with_its_last_message() {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let n = |id, title: &str, app: &str| Note {
            id,
            title: title.into(),
            app: app.into(),
            aumid: String::new(),
            body: String::new(),
            at: 0,
            face: None,
            click: None,
            source: None,
            tray: None,
            asks: false,
        };
        st.notes = vec![n(4, "Ann", "Discord"), n(3, "Bo", "Discord"), n(2, "Ann", "Discord"), n(1, "Ann", "Mail")];
        assert_eq!(notes(&st).iter().map(|n| n.id).collect::<Vec<_>>(), [4, 3]);
        assert_eq!(said(&st).count(), 3, "all are counted");
    }
}
