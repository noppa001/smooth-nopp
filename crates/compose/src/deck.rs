//! Live pictures of windows that can stand at an angle, one behind the other. From basarersek's edition of Smooth.
use crate::gfx::{Gfx, Layer};
use crate::glass::{go, ui_color};
use crate::parts::Frame;
use crate::thumbs::shared;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::UI::Composition::*;
use windows_numerics::{Matrix4x4, Vector2, Vector3};

/// A window as the window manager draws it, as a visual like any other.
struct Live {
    visual: Visual,
    id: isize,
}
impl Live {
    fn new(gfx: &Gfx, win: HWND, source: HWND, from: SIZE, to: SIZE) -> Result<Live> {
        // Without it such a picture is always flat.
        const ENABLE_3D: u32 = 0x400_0000;
        let whole = |s: SIZE| RECT { left: 0, top: 0, right: s.cx, bottom: s.cy };
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
            rcDestination: whole(to),
            rcSource: whole(from),
            opacity: 255,
            fVisible: true.into(),
            ..Default::default()
        };
        let (Some(make), Some(device)) = (shared(), gfx.device()) else { return Err(E_NOINTERFACE.into()) };
        let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
        unsafe {
            make(win, source, 2, &p, device.as_raw(), &mut v, &mut id).ok()?;
            let visual = if v.is_null() { Err(E_NOINTERFACE.into()) } else { IUnknown::from_raw(v).cast::<Visual>() };
            if visual.is_err() {
                let _ = DwmUnregisterThumbnail(id);
            }
            Ok(Live { visual: visual?, id })
        }
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}
fn size_of(win: HWND, source: HWND) -> Result<SIZE> {
    unsafe {
        let id = DwmRegisterThumbnail(win, source)?;
        let size = DwmQueryThumbnailSourceSize(id);
        let _ = DwmUnregisterThumbnail(id);
        size.and_then(|s| if s.cx > 0 && s.cy > 0 { Ok(s) } else { Err(E_FAIL.into()) })
    }
}

/// The room the cards stand in, seen from `distance` in front of `centre`.
pub struct Deck {
    pub visual: ContainerVisual,
    cards: HashMap<isize, (Card, isize)>,
    /// They change ends, and fade where they were.
    left: Vec<(isize, Card, Instant)>,
    /// From the one at the very back.
    order: Vec<isize>,
    /// How many have left, for a name of their own.
    count: isize,
}
impl Deck {
    pub fn new(gfx: &Gfx, centre: (f32, f32), distance: f32) -> Result<Deck> {
        let visual = gfx.compositor.CreateContainerVisual()?;
        let far = Matrix4x4 { M34: -1.0 / distance, ..Matrix4x4::translation(0.0, 0.0, 0.0) };
        visual.SetTransformMatrix(Matrix4x4::translation(-centre.0, -centre.1, 0.0) * far * Matrix4x4::translation(centre.0, centre.1, 0.0))?;
        Ok(Deck { visual, cards: HashMap::new(), left: vec![], order: vec![], count: 0 })
    }
    fn remove(&self, c: &Card) {
        if c.visual.Parent().is_ok() {
            let _ = self.visual.Children().and_then(|k| k.Remove(&c.visual));
        }
    }
    /// The windows and how many places they are to the right of the chosen one. The cards go there; those that come along
    /// or change ends fade where they are, so that none is ever seen further out than the outermost one.
    pub fn show(&mut self, list: &[(isize, isize)], pose: impl Fn(isize) -> Pose, mut make: impl FnMut(isize) -> Result<Card>, on: Option<Spring>, time: Duration) -> Result<()> {
        let now = Instant::now();
        let new = self.cards.is_empty();
        let gone: Vec<isize> = self.cards.keys().filter(|w| !list.iter().any(|c| c.0 == **w)).copied().collect();
        for w in gone {
            let (c, _) = self.cards.remove(&w).unwrap();
            self.remove(&c);
        }
        let by = list.iter().find(|c| c.1 == 0).and_then(|c| self.cards.get(&c.0)).map_or(0, |c| c.1);
        for &(win, away) in list {
            if self.cards.get(&win).is_some_and(|c| changes_ends(c.1, away, by)) {
                let (c, was) = self.cards.remove(&win).unwrap();
                if let Some(s) = on {
                    c.go(None, Pose { alpha: 0.0, ..pose(was) }, on)?;
                    c.mark(false, time)?;
                    self.count += 1;
                    let id = isize::MIN + self.count;
                    if let Some(o) = self.order.iter_mut().find(|o| **o == win) {
                        *o = id;
                    }
                    self.left.push((id, c, now + Duration::from_secs_f32(s.settle(0.01))));
                } else {
                    self.remove(&c);
                }
            }
            let first = !self.cards.contains_key(&win);
            if first {
                let card = make(win)?;
                self.cards.insert(win, (card, away));
            }
            let c = self.cards.get_mut(&win).unwrap();
            c.1 = away;
            let from = (first && !new).then(|| Pose { alpha: 0.0, ..pose(away) });
            c.0.go(from, pose(away), on.filter(|_| !(first && new)))?;
            c.0.mark(away == 0, time)?;
        }
        self.tick(now).map(|_| ())
    }
    /// What is nearer lies above. Cards change their order while they pass each other, not when they set out: the edge of the
    /// next one is hidden behind the chosen one, and would be seen on top of it at once. Says whether some still move.
    pub fn tick(&mut self, now: Instant) -> Result<bool> {
        let (stay, over): (Vec<_>, Vec<_>) = std::mem::take(&mut self.left).into_iter().partition(|c| now < c.2);
        self.left = stay;
        for c in over {
            self.remove(&c.1);
        }
        let cards: HashMap<isize, &Card> = self.cards.iter().map(|(id, c)| (*id, &c.0)).chain(self.left.iter().map(|c| (c.0, &c.1))).collect();
        let want = by_depth(&self.order, cards.iter().map(|(id, c)| (*id, c.way.get().at(now).0)).collect());
        let same = self.order.iter().zip(&want).take_while(|(a, b)| a == b).count();
        for id in &want[same..] {
            self.remove(cards[id]);
            self.visual.Children()?.InsertAtTop(&cards[id].visual)?;
        }
        let moving = !self.left.is_empty() || cards.values().any(|c| c.way.get().moves(now));
        self.order = want;
        Ok(moving)
    }
}

/// All cards go the same way by as many places. In a ring the outermost one comes in again at the other end, and must not
/// fly there through all the others.
fn changes_ends(was: isize, is: isize, by: isize) -> bool {
    is != was - by && was.signum() * is.signum() < 0
}

/// From the back to the front. Those equally deep stay as they are.
fn by_depth(order: &[isize], mut depths: Vec<(isize, f32)>) -> Vec<isize> {
    let place = |id: isize| order.iter().position(|o| *o == id).unwrap_or(usize::MAX);
    depths.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| place(a.0).cmp(&place(b.0))));
    depths.into_iter().map(|d| d.0).collect()
}

/// How deep a card is while the compositor moves it, which does not tell.
#[derive(Clone, Copy)]
struct Way {
    from: (f32, f32),
    to: f32,
    since: Instant,
    on: Option<Spring>,
}
impl Way {
    /// The place and the speed.
    fn at(&self, now: Instant) -> (f32, f32) {
        self.on.map_or((self.to, 0.0), |s| s.sample(self.from.0, self.from.1, self.to, now.saturating_duration_since(self.since).as_secs_f32()))
    }
    fn moves(&self, now: Instant) -> bool {
        self.on.is_some_and(|s| now.saturating_duration_since(self.since).as_secs_f32() < s.settle(0.002))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: (f32, f32),
    pub z: f32,
    pub turn: f32,
    pub shade: f32,
    pub alpha: f32,
}

pub struct Card {
    visual: ContainerVisual,
    shade: SpriteVisual,
    outline: Frame,
    fills: Rect,
    radius: f32,
    /// What is seen when there is no picture of the window.
    pub back: Layer,
    size: (f32, f32),
    way: Cell<Way>,
    _live: Option<Live>,
}
impl Card {
    pub fn new(gfx: &std::rc::Rc<Gfx>, win: isize, source: isize, size: (f32, f32), radius: f32, line: (f32, Color)) -> Result<Card> {
        let c = &gfx.compositor;
        let whole = Vector2 { X: size.0, Y: size.1 };
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(whole)?;
        visual.SetCenterPoint(Vector3 { X: size.0 / 2.0, Y: size.1 / 2.0, Z: 0.0 })?;
        visual.SetRotationAxis(Vector3 { X: 0.0, Y: 1.0, Z: 0.0 })?;
        let back = gfx.layer()?;
        let kids = visual.Children()?;
        kids.InsertAtTop(&back.visual)?;
        let (win, source) = (HWND(win as _), HWND(source as _));
        let mut fills = rect(0.0, 0.0, size.0, size.1);
        let live = size_of(win, source).ok().and_then(|s| {
            let k = (size.0 / s.cx as f32).min(size.1 / s.cy as f32).min(1.0);
            let q = fills.center((s.cx as f32 * k).round().max(1.0), (s.cy as f32 * k).round().max(1.0));
            let q = rect(q.x.round(), q.y.round(), q.w, q.h);
            let l = Live::new(gfx, win, source, s, SIZE { cx: q.w as i32, cy: q.h as i32 }).ok()?;
            l.visual.SetOffset(Vector3 { X: q.x, Y: q.y, Z: 0.0 }).ok()?;
            fills = q;
            Some(l)
        });
        if let Some(l) = &live {
            kids.InsertAtTop(&l.visual)?;
        }
        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.SetOffset(Vector2 { X: fills.x, Y: fills.y })?;
        geo.SetSize(Vector2 { X: fills.w, Y: fills.h })?;
        let q = radius.min(fills.w / 2.0).min(fills.h / 2.0);
        geo.SetCornerRadius(Vector2 { X: q, Y: q })?;
        visual.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let shade = c.CreateSpriteVisual()?;
        shade.SetSize(whole)?;
        shade.SetBrush(&c.CreateColorBrushWithColor(ui_color(Color::BLACK))?)?;
        kids.InsertAtTop(&shade)?;
        let outline = Frame::new(gfx, size, line.0, line.1)?;
        kids.InsertAtTop(&outline.visual)?;
        Ok(Card { visual, shade, outline, fills, radius, back, size, way: Cell::new(Way { from: (0.0, 0.0), to: 0.0, since: Instant::now(), on: None }), _live: live })
    }
    /// At once without a spring. One that was not seen yet has to be told where it comes `from`: the compositor knows nothing
    /// of a place it was given just now, and would let it set out from the corner.
    pub fn go(&self, from: Option<Pose>, p: Pose, on: Option<Spring>) -> Result<()> {
        let to = |name, get: fn(&Pose) -> f32, less: f32| go(&self.visual, name, from.map(|f| get(&f) - less), get(&p) - less, on, Duration::ZERO);
        to(h!("Offset.X"), |p| p.at.0, self.size.0 / 2.0)?;
        to(h!("Offset.Y"), |p| p.at.1, self.size.1 / 2.0)?;
        to(h!("Offset.Z"), |p| p.z, 0.0)?;
        let now = Instant::now();
        self.way.set(Way { from: from.map_or_else(|| self.way.get().at(now), |f| (f.z, 0.0)), to: p.z, since: now, on });
        to(h!("RotationAngleInDegrees"), |p| p.turn, 0.0)?;
        // One that is on its way to the middle already must not be seen through.
        let quick = on.map(|s| Spring::new(s.omega * 3.0, 1.0));
        go(&self.visual, h!("Opacity"), from.map(|f| f.alpha), p.alpha, quick, Duration::ZERO)?;
        go(&self.shade, h!("Opacity"), from.map(|f| f.shade), p.shade, on, Duration::ZERO)
    }
    pub fn mark(&self, on: bool, time: Duration) -> Result<()> {
        if on {
            self.outline.go(self.fills, self.radius, None, time)
        } else {
            self.outline.hide(time)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_change_their_order_only_when_they_pass_each_other() {
        let start = Instant::now();
        let on = Some(Spring::new(22.0, 0.82));
        let way = |from, to| Way { from: (from, 0.0), to, since: start, on };
        let (old, new) = (way(0.0, -320.0), way(-320.0, 0.0));
        let order = |ms| {
            let now = start + Duration::from_millis(ms);
            by_depth(&[2, 1], vec![(1, old.at(now).0), (2, new.at(now).0)])
        };
        assert_eq!((order(0), order(50)), (vec![2, 1], vec![2, 1]), "the next one is still behind");
        assert_eq!((order(90), order(400)), (vec![1, 2], vec![1, 2]));
        assert!(new.moves(start) && !new.moves(start + Duration::from_secs(2)));
        assert_eq!(by_depth(&[3, 1, 2], vec![(1, 5.0), (2, 5.0), (3, 5.0)]), [3, 1, 2]);
    }
    #[test]
    fn only_the_outermost_card_of_a_ring_changes_ends() {
        // Five of them, one step on: each goes one place to the left.
        let now = [0, 1, 2, -2, -1];
        let next = [-1, 0, 1, 2, -2];
        assert_eq!(now.iter().zip(next).map(|(a, b)| changes_ends(*a, b, 1)).collect::<Vec<_>>(), [false, false, false, true, false]);
        assert!(!changes_ends(1, -2, 3), "all of them go that far");
        assert!(!changes_ends(-1, -1, 1), "a window was closed");
    }
    #[test]
    fn our_compositor_takes_pictures_of_windows() {
        use windows::Win32::System::WinRT::*;
        let queue = DispatcherQueueOptions { dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        assert!(Gfx::new().unwrap().device().is_some());
    }
}
