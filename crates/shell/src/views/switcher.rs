//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::SwitcherLook;
use smooth_core::i18n::tr;
use smooth_core::{fan, rect, Rect};

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // Allow a small reduction in tile width to avoid an unnecessarily tall grid.
    // E.g. nine windows on a 1920x1080 screen fit 5+4 almost as large as 3+3+3.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let w = tile(cols);
        let wide = cols as f32 * w / (rows as f32 * (w / 1.6 + HEAD));
        let empty = (cols * rows - n) as f32 / cols as f32;
        (wide / 2.6).ln().abs() + 0.75 * empty
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) >= most * 0.95).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    let w = tile(cols);
    (cols, w, w / 1.6 + HEAD)
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

/// Whether the windows stand behind each other as cards.
pub fn cards(st: &State) -> bool {
    st.cfg.switcher.look == SwitcherLook::Cards
}
/// Whether only the windows are seen, without the glass they lie on. A message needs it.
pub fn bare(st: &State) -> bool {
    st.cfg.switcher.bare && !st.switch.is_empty()
}
/// What is written needs something under it then.
fn under(ui: &Ui, r: Rect, radius: f32) {
    if bare(ui.st) {
        ui.plate(r, radius, ui.c.solid.alpha(0.88));
    }
}
/// The title under the cards.
const TITLE: f32 = 40.0;
/// How large a card is, and how many are seen on each side of the chosen one.
fn card(n: usize, ctx: Ctx) -> ((f32, f32), usize) {
    let side = fan::side(n);
    let w = ((ctx.w * 0.86 - 2.0 * PAD) / (2.0 * fan::edge(side).0)).min((ctx.h * 0.74 - 2.0 * PAD - TITLE) * 1.6).min(560.0);
    ((w.floor(), (w / 1.6).floor()), side)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    if cards(st) {
        let ((w, h), side) = card(n, ctx);
        return ((2.0 * fan::edge(side).0 * w + 2.0 * PAD).ceil(), h + TITLE + 2.0 * PAD + filter);
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        under(ui, f, 12.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    if cards(st) {
        return fanned(ui, a);
    }
    let (cols, w, h) = grid(st.switch.len(), ui.ctx);
    let left = a.cx() - cols as f32 * w / 2.0;
    let mut close = None;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let (x, y) = cell(i, st.switch.len(), cols);
        let r = rect(left + x * w, a.y + y * h, w, h).inset(4.0, 4.0);
        let on = i == st.selected;
        under(ui, r, 16.0);
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        // Where pointing does not choose, it still has to show what a click would hit.
        s.glow = st.cfg.switcher.by_click.then_some(16.0);
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if st.pointed == Some(*hwnd) {
            close = Some((t.cut_right(24.0).center(24.0, 24.0), format!("{} {}", tr("Close"), win.title), *hwnd));
        } else if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.plate(shot, 11.0, c.card);
        if win.minimized {
            // The window manager keeps the last picture of it, which covers this. One that was never open has none.
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        }
        ui.out.thumbs.push((*hwnd, shot));
    }
    // Behind all the others, which keep their numbers while the pointer goes from one to the next.
    if let Some((r, label, hwnd)) = close {
        ui.icon_button(r, g::CLOSE, &label, Act::CloseWindow(hwnd));
    }
}

/// The part of such a card that is not behind another one, and `None` if it is not seen at all.
pub fn strip(away: isize, at: (f32, f32), size: (f32, f32)) -> Option<Rect> {
    let n = away.unsigned_abs();
    if n == 0 {
        return Some(rect(at.0 - size.0 / 2.0, at.1 - size.1 / 2.0, size.0, size.1));
    }
    if n > fan::SIDE {
        return None;
    }
    let (inner, (outer, near)) = (fan::edge(n - 1).0 * size.0, fan::edge(n));
    let (w, h) = (outer * size.0 - inner, size.1 * near);
    Some(rect(if away > 0 { at.0 + inner } else { at.0 - inner - w }, at.1 - h / 2.0, w, h))
}

fn fanned(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (size, _) = card(st.switch.len(), ui.ctx);
    let mut foot = a.cut_bottom(TITLE);
    let at = (a.cx(), a.y + size.1 / 2.0);
    let mut out = Fan { at, size, cards: vec![] };
    for (i, hwnd) in st.switch.iter().enumerate() {
        let away = fan::away(i, st.selected, st.switch.len());
        let title = st.wins.iter().find(|x| x.hwnd == *hwnd).map_or("", |w| w.title.as_str());
        // Every window has a place, seen or not: they are counted by them.
        let r = strip(away, at, size).unwrap_or(rect(at.0, at.1, 0.0, 0.0));
        ui.spot(r, title, 14.0, Act::Window(*hwnd)).role = Role::Radio(away == 0);
        if away.unsigned_abs() <= fan::SIDE + 1 {
            let id = st.owner.get(hwnd).cloned().unwrap_or_default();
            let icon = st.app_icon(&id).map_or_else(|| Drawn::Letter(st.app_name(&id)), |b| Drawn::Icon(b, 1.0));
            out.cards.push(FanCard { win: *hwnd, away, icon });
        }
    }
    let Some(win) = st.switch.get(st.selected).and_then(|h| st.wins.iter().find(|w| w.hwnd == *h)) else {
        ui.out.fan = Some(out);
        return;
    };
    foot.cut_top(10.0);
    let id = st.owner.get(&win.hwnd).cloned().unwrap_or_default();
    let shown = (ui.p.measure(&win.title, 14.0, 600) + 2.0).min(size.0 - 62.0);
    let mut t = foot.center(shown + 62.0, 28.0);
    under(ui, rect(t.x - 10.0, t.y - 1.0, t.w + 14.0, t.h + 2.0), 15.0);
    ui.picture(&IconRef::App(id), t.cut_left(22.0).center(20.0, 20.0));
    t.cut_left(8.0);
    let close = t.cut_right(26.0).center(24.0, 24.0);
    t.cut_right(6.0);
    ui.text(&win.title, t, 14.0, 600, c.text);
    ui.icon_button(close, g::CLOSE, &format!("{} {}", tr("Close"), win.title), Act::CloseWindow(win.hwnd));
    ui.out.fan = Some(out);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Draw the windows given as (window, app, minimized), and say which have a live picture.
    fn drawn(st: &mut State, windows: &[(isize, &str, bool)]) -> Vec<isize> {
        out(st, windows).thumbs.iter().map(|t| t.0).collect()
    }
    fn out(st: &mut State, windows: &[(isize, &str, bool)]) -> Out {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        for &(hwnd, id, minimized) in windows {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.owner.insert(hwnd, id.into());
            st.switch.push(hwnd);
        }
        let st = &*st;
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(st, ctx);
        let mut out = Out::default();
        let gfx = smooth_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                draw(&mut ui);
                out = ui.done();
            })
        })
        .unwrap();
        out
    }
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        State::new(Default::default(), look)
    }
    #[test]
    fn minimized_windows_have_a_picture_too() {
        assert_eq!(drawn(&mut state(), &[(1, "", false), (2, "", true)]), [1, 2]);
    }
    #[test]
    fn the_window_under_the_pointer_can_be_closed() {
        let mut st = state();
        st.pointed = Some(1);
        let is = out(&mut st, &[(1, "", false), (2, "", false)]).spots.into_iter().map(|s| s.act).collect::<Vec<_>>();
        assert!(matches!(is[..], [Act::Window(1), Act::Window(2), Act::CloseWindow(1)]), "the windows keep their places");
    }
    #[test]
    fn a_chosen_icon_is_shown_here_too() {
        let mut st = state();
        st.cfg.bar.icons.insert("a".into(), r"C:\a.png".into());
        drawn(&mut st, &[(1, "a", false), (2, "b", false)]);
        let mut asked: Vec<String> = st.wanted.borrow_mut().drain().collect();
        asked.sort();
        assert_eq!(asked, [r"C:\a.png", "a", "b"], "its own one as well, until the chosen one is there");
    }

    #[test]
    fn a_message_keeps_its_background() {
        let mut st = state();
        st.cfg.switcher.bare = true;
        assert!(!bare(&st), "nothing but a message");
        drawn(&mut st, &[(1, "a", false)]);
        assert!(bare(&st));
    }
    #[test]
    fn cards_keep_the_places_of_all_windows_and_do_not_lie_on_each_other() {
        let mut st = state();
        st.cfg.switcher.look = SwitcherLook::Cards;
        st.selected = 3;
        let list: Vec<_> = (1..=12).map(|h| (h, "a", false)).collect();
        let out = out(&mut st, &list);
        let is: Vec<_> = out.spots.iter().take(12).map(|s| matches!(s.act, Act::Window(_))).collect();
        assert_eq!(is, [true; 12]);
        assert!(matches!(out.spots[12].act, Act::CloseWindow(4)), "that of the chosen one");
        for (i, a) in out.spots.iter().take(12).enumerate() {
            for b in out.spots.iter().take(i) {
                assert!(a.r.w < 1.0 || b.r.w < 1.0 || a.r.x >= b.r.right() - 0.1 || b.r.x >= a.r.right() - 0.1);
            }
        }
        let fan = out.fan.unwrap();
        assert_eq!(fan.cards.iter().map(|c| c.away).collect::<Vec<_>>(), [-3, -2, -1, 0, 1, 2, 3, 4, 5, -5, -4], "the last ones are before the first");
        assert!(out.thumbs.is_empty());
        for (w, h) in [(1920.0, 1080.0), (1080.0, 1920.0), (1366.0, 768.0)] {
            for n in 1..30 {
                st.switch = (1..=n).collect();
                let s = size(&st, Ctx { apps: 0, monitor: 0, w, h });
                assert!(s.0 <= w * 0.87 && s.1 <= h * 0.8, "{n} on {w}x{h}");
            }
        }
    }

    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn nine_windows_use_two_centered_rows_on_landscape_screens() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (2560.0, 1440.0), (3840.0, 2160.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            assert_eq!(grid(8, ctx).0, 4);
            let (cols, tw, th) = grid(9, ctx);
            assert_eq!(cols, 5);
            assert_eq!(cell(5, 9, cols), (0.5, 1.0));
            assert_eq!(cell(8, 9, cols), (3.5, 1.0));
            assert!(cols as f32 * tw + 2.0 * PAD <= w * 0.86 + 0.01);
            assert!(2.0 * th + 2.0 * PAD <= h * 0.74 + 0.01);
            assert_eq!(grid(10, ctx).0, 5);
        }
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 5));
    }
}
