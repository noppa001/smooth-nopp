//! Live pictures of other windows, drawn by the window manager on top of everything else in ours.
use smooth_shapes::{rect, Rect};
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows_numerics::Matrix3x2;

pub(crate) type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

/// Not in the documentation, but what the system's own window switcher is made of. Without it
/// the pictures still work, only their corners are square.
pub(crate) fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

struct Tree {
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
}

impl Tree {
    fn new(win: HWND) -> Option<Tree> {
        unsafe {
            (|| -> Result<Tree> {
                let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
                let _target = dev.CreateTargetForHwnd(win, true)?;
                let host = dev.CreateVisual()?;
                _target.SetRoot(&host)?;
                Ok(Tree { dev, host, _target })
            })()
            .ok()
        }
    }
    fn valid(&self) -> bool {
        unsafe {
            match self.dev.cast::<IDCompositionDevice>() {
                Ok(d) => d.CheckDeviceState().is_ok_and(|ok| ok.as_bool()),
                Err(_) => true,
            }
        }
    }
}

pub struct Thumbs {
    win: HWND,
    tree: Option<Tree>,
    shown: Vec<Pic>,
    /// Those from before, until the ones that take their place can be seen. Each with where it was then, and
    /// where the first of the new ones was: they all move together.
    before: Vec<(Pic, Rect, Rect)>,
    /// The last list applied on the current tree, including windows DWM refused to register.
    wanted: Vec<(isize, Rect)>,
    /// Source windows for which DWM could not provide a thumbnail on the last apply.
    failed: Vec<isize>,
    last_opacity: u8,
    /// Nothing of them may show outside of this, with corners as round as that.
    within: Option<(Rect, f32)>,
    /// `within` has changed since the last commit.
    recut: bool,
}

struct Pic {
    source: isize,
    /// The place it was given, and the part of it that it fills.
    at: Rect,
    fills: Rect,
    id: isize,
    opacity: u8,
    /// Only with rounded corners.
    page: Option<IDCompositionVisual2>,
}

#[derive(Debug, PartialEq)]
enum Recovery {
    /// Committed cleanly, or nothing needed DirectComposition.
    Done,
    /// Device failed on first try: drop it, build a fresh one, and try rounded thumbnails again.
    Rebuild,
    /// Still failing after a rebuild: drop it and fall back to plain DWM thumbnails.
    Plain,
}

fn after_commit(ok: bool, rebuilt: bool) -> Recovery {
    if ok {
        Recovery::Done
    } else if !rebuilt {
        Recovery::Rebuild
    } else {
        Recovery::Plain
    }
}

/// How much there still is of a picture from before, when its successor has come this far. Together they always cover
/// what is behind them, whichever is on top.
fn remains(alpha: u8) -> u8 {
    ((255 - alpha) as u32 * 2).min(255) as u8
}

fn settled(tree_valid: bool, wanted: &[(isize, Rect)], list: &[(isize, Rect)]) -> bool {
    tree_valid && wanted == list
}

impl Thumbs {
    pub fn new(win: isize) -> Thumbs {
        Thumbs { win: HWND(win as _), tree: None, shown: vec![], before: vec![], wanted: vec![], failed: vec![], last_opacity: 255, within: None, recut: false }
    }
    /// Whether the composition device, if created, is still valid.
    pub fn healthy(&self) -> bool {
        self.tree.as_ref().is_none_or(Tree::valid)
    }
    fn tree(&mut self) -> Option<&Tree> {
        if !self.healthy() {
            self.tree = None;
        }
        if self.tree.is_none() {
            self.tree = Tree::new(self.win);
            self.cut();
        }
        self.tree.as_ref()
    }
    /// Whether this exact list has already been applied on a healthy device.
    pub fn shows(&self, list: &[(isize, Rect)]) -> bool {
        settled(self.healthy(), &self.wanted, list)
    }
    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }
    /// Whether the currently shown thumbnails match the exact source windows in `list`.
    pub fn sources_match(&self, list: &[(isize, Rect)]) -> bool {
        self.shown.len() == list.len() && self.shown.iter().zip(list).all(|(a, b)| a.source == b.0)
    }
    /// Source windows for which DWM could not provide a thumbnail on the last apply.
    pub fn failed(&self) -> &[isize] {
        &self.failed
    }
    /// Drop the composition device so the next preview builds a fresh one after a display or DWM reset.
    pub fn recover(&mut self) {
        self.clear();
        self.tree = None;
    }
    /// Cut off what reaches out of this, such as a panel that is still on its way to another size. It is seen with the
    /// next `show`. Returns whether that is a change.
    pub fn keep_within(&mut self, r: Option<(Rect, f32)>) -> bool {
        let new = self.within != r;
        if new {
            self.within = r;
            self.recut = true;
            self.cut();
        }
        new
    }
    fn cut(&self) {
        let Some(t) = &self.tree else { return };
        let _ = unsafe {
            match self.within {
                Some((r, radius)) => rounded(&t.dev, r, radius).and_then(|c| t.host.SetClip(&c)),
                None => t.host.SetClip(None),
            }
        };
    }
    /// Show exactly these windows at these places, in pixels of our window. Each is fitted inside its place.
    pub fn show(&mut self, list: &[(isize, Rect)], radius: f32) {
        self.show_opacity(list, radius, 1.0);
    }
    /// Same as `show`, with a uniform opacity (`0.0..=1.0`) applied to every thumbnail.
    pub fn show_opacity(&mut self, list: &[(isize, Rect)], radius: f32, opacity: f32) {
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        if !self.healthy() {
            self.recover();
        }
        if self.wanted == list && self.last_opacity == alpha && !self.recut {
            return;
        }
        self.apply(list, radius, true, alpha);
        let mut rebuilt = false;
        loop {
            let ok = self.tree.as_ref().is_none_or(|t| unsafe { t.dev.Commit() }.is_ok());
            match after_commit(ok, rebuilt) {
                Recovery::Done => break,
                Recovery::Rebuild => {
                    rebuilt = true;
                    self.recover();
                    self.apply(list, radius, true, alpha);
                }
                Recovery::Plain => {
                    self.recover();
                    self.apply(list, radius, false, alpha);
                    break;
                }
            }
        }
        self.wanted.clear();
        self.wanted.extend_from_slice(list);
        self.last_opacity = alpha;
        self.recut = false;
    }
    fn apply(&mut self, list: &[(isize, Rect)], radius: f32, rounded: bool, alpha: u8) {
        let mut old = std::mem::take(&mut self.shown);
        self.failed.clear();
        for (source, at) in list {
            // Starting over makes it blink, so one that has only moved is moved. Rounding to whole
            // pixels may have changed its size by one.
            let same = |p: &Pic| p.source == *source && (p.at.w - at.w).abs() < 1.5 && (p.at.h - at.h).abs() < 1.5;
            let pic = match old.iter().position(same) {
                Some(i) => {
                    let mut p = old.remove(i);
                    if p.at != *at {
                        p = p.moved(*at);
                    }
                    if p.opacity != alpha {
                        p.set_opacity(alpha);
                    }
                    Some(p)
                }
                None => self.add(*source, *at, radius, rounded, alpha),
            };
            match pic {
                Some(p) => self.shown.push(p),
                None => self.failed.push(*source),
            }
        }
        let lead = list.first().map(|l| l.1);
        match lead.filter(|_| alpha < 255) {
            Some(lead) => {
                self.before.extend(old.into_iter().map(|p| {
                    let at = p.at;
                    (p, at, lead)
                }));
                let left = remains(alpha);
                self.before = std::mem::take(&mut self.before)
                    .into_iter()
                    .map(|(p, at, from)| {
                        let to = at.offset(lead.x - from.x, lead.y - from.y);
                        let mut p = if p.at != to { p.moved(to) } else { p };
                        // One that had not come far itself does not get stronger now.
                        if left < p.opacity {
                            p.set_opacity(left);
                        }
                        (p, at, from)
                    })
                    .collect();
            }
            None => {
                for p in old.into_iter().chain(std::mem::take(&mut self.before).into_iter().map(|b| b.0)) {
                    self.drop_pic(p);
                }
            }
        }
    }
    /// Whether any of these windows is on show.
    pub fn any(&self, list: &[(isize, Rect)]) -> bool {
        self.shown.iter().any(|p| list.iter().any(|l| l.0 == p.source))
    }
    pub fn clear(&mut self) {
        self.wanted.clear();
        self.failed.clear();
        if self.shown.is_empty() && self.before.is_empty() {
            if !self.healthy() {
                self.tree = None;
            }
            return;
        }
        for p in std::mem::take(&mut self.shown).into_iter().chain(std::mem::take(&mut self.before).into_iter().map(|b| b.0)) {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            if !t.valid() || unsafe { t.dev.Commit() }.is_err() {
                self.tree = None;
            }
        }
    }
    fn drop_pic(&self, p: Pic) {
        unsafe {
            let _ = DwmUnregisterThumbnail(p.id);
            if let (Some(v), Some(t)) = (p.page, &self.tree) {
                let _ = t.host.RemoveVisual(&v);
            }
        }
    }
    fn add(&mut self, src: isize, at: Rect, radius: f32, rounded: bool, opacity: u8) -> Option<Pic> {
        let win = self.win;
        let source = HWND(src as _);
        unsafe {
            let plain = DwmRegisterThumbnail(win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            if size.cx <= 0 || size.cy <= 0 {
                let _ = DwmUnregisterThumbnail(plain);
                return None;
            }
            let (w, h) = (size.cx as f32, size.cy as f32);
            let k = (at.w / w).min(at.h / h).min(1.0);
            let q = at.center((w * k).round().max(1.0), (h * k).round().max(1.0));
            let q = rect(q.x.round(), q.y.round(), q.w, q.h);
            let whole = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
            if rounded {
                if let (Some(f), Some(t)) = (shared(), self.tree()) {
                    const ENABLE_3D: u32 = 0x400_0000;
                    // Windows makes it small. Shrunk by the compositor, text loses whole rows of pixels.
                    let p = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
                        rcDestination: RECT { left: 0, top: 0, right: q.w as i32, bottom: q.h as i32 },
                        rcSource: whole,
                        opacity: 255,
                        fVisible: true.into(),
                        ..Default::default()
                    };
                    let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
                    if f(win, source, 2, &p, t.dev.as_raw(), &mut v, &mut id).is_ok() && !v.is_null() {
                        let v = IUnknown::from_raw(v);
                        if let Ok(page) = place(t, &v, q, radius) {
                            if let Ok(v3) = page.cast::<IDCompositionVisual3>() {
                                let _ = v3.SetOpacity2(opacity as f32 / 255.0);
                            } else if opacity != 255 {
                                let op = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_OPACITY, opacity, fVisible: true.into(), ..Default::default() };
                                let _ = DwmUpdateThumbnailProperties(id, &op);
                            }
                            let _ = DwmUnregisterThumbnail(plain);
                            return Some(Pic { source: src, at, fills: q, id, opacity, page: Some(page) });
                        }
                        let _ = DwmUnregisterThumbnail(id);
                    }
                }
            }
            let p = Pic { source: src, at, fills: q, id: plain, opacity, page: None };
            p.put();
            Some(p)
        }
    }
}

impl Pic {
    fn moved(mut self, at: Rect) -> Pic {
        let q = at.center(self.fills.w, self.fills.h);
        // Between two pixels it would be blurred.
        self.fills = rect(q.x.round(), q.y.round(), q.w, q.h);
        self.at = at;
        self.put();
        self
    }
    fn set_opacity(&mut self, alpha: u8) {
        self.opacity = alpha;
        unsafe {
            if let Some(v) = &self.page {
                if let Ok(v3) = v.cast::<IDCompositionVisual3>() {
                    if v3.SetOpacity2(alpha as f32 / 255.0).is_ok() {
                        return;
                    }
                }
            }
            let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_OPACITY, opacity: alpha, fVisible: true.into(), ..Default::default() };
            let _ = DwmUpdateThumbnailProperties(self.id, &p);
        }
    }
    fn put(&self) {
        let q = self.fills;
        unsafe {
            let _ = match &self.page {
                Some(v) => v.SetTransform2(&Matrix3x2::translation(q.x, q.y)),
                None => {
                    let to = RECT { left: q.x as i32, top: q.y as i32, right: q.right() as i32, bottom: q.bottom() as i32 };
                    let p = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY,
                        rcDestination: to,
                        opacity: self.opacity,
                        fVisible: true.into(),
                        ..Default::default()
                    };
                    DwmUpdateThumbnailProperties(self.id, &p)
                }
            };
        }
    }
}

fn rounded(dev: &IDCompositionDesktopDevice, r: Rect, radius: f32) -> Result<IDCompositionRectangleClip> {
    unsafe {
        let clip = dev.CreateRectangleClip()?;
        clip.SetLeft2(r.x)?;
        clip.SetTop2(r.y)?;
        clip.SetRight2(r.right())?;
        clip.SetBottom2(r.bottom())?;
        clip.SetTopLeftRadiusX2(radius)?;
        clip.SetTopLeftRadiusY2(radius)?;
        clip.SetTopRightRadiusX2(radius)?;
        clip.SetTopRightRadiusY2(radius)?;
        clip.SetBottomLeftRadiusX2(radius)?;
        clip.SetBottomLeftRadiusY2(radius)?;
        clip.SetBottomRightRadiusX2(radius)?;
        clip.SetBottomRightRadiusY2(radius)?;
        Ok(clip)
    }
}

fn place(t: &Tree, v: &IUnknown, at: Rect, radius: f32) -> Result<IDCompositionVisual2> {
    unsafe {
        let v: IDCompositionVisual2 = v.cast()?;
        let clip = rounded(&t.dev, rect(0.0, 0.0, at.w, at.h), radius)?;
        let page = t.dev.CreateVisual()?;
        page.SetTransform2(&Matrix3x2::translation(at.x, at.y))?;
        page.SetClip(&clip)?;
        page.AddVisual(&v, false, None)?;
        t.host.AddVisual(&page, false, None)?;
        Ok(page)
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_failure_rebuilds_once_then_falls_back_to_plain() {
        assert_eq!(after_commit(true, false), Recovery::Done);
        assert_eq!(after_commit(true, true), Recovery::Done);
        assert_eq!(after_commit(false, false), Recovery::Rebuild);
        assert_eq!(after_commit(false, true), Recovery::Plain);
    }

    #[test]
    fn nothing_shines_through_between_two_pictures() {
        for a in 0..=255u8 {
            let (new, old) = (a as f32 / 255.0, remains(a) as f32 / 255.0);
            assert!(1.0 - (1.0 - new) * (1.0 - old) > 0.87, "{a}");
        }
        assert_eq!((remains(0), remains(255)), (255, 0));
    }

    #[test]
    fn settled_list_requires_a_healthy_device_and_matching_targets() {
        let a = [(1, rect(0.0, 0.0, 100.0, 60.0))];
        let b = [(2, rect(0.0, 0.0, 100.0, 60.0))];
        assert!(settled(true, &a, &a));
        assert!(!settled(false, &a, &a), "a lost device must rebuild even for the same list");
        assert!(!settled(true, &a, &b));
        assert!(!settled(true, &[], &a));
    }
}
