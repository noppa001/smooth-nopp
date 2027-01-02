//! The tabs of a browser, as a screen reader sees them. What is on a page is left alone: to look into it makes a browser describe
//! every page from then on, which costs it a lot.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;

/// More parts than the frame of a browser has, so that a strange window does not keep us.
const MOST: usize = 3000;

/// Bring the tab that plays `song` to the front, with its window. `small` are the minimised of `windows`: a browser says nothing of
/// their tabs until they are back. `or` comes forward if no tab names the song. Takes a moment, so call it on its own thread.
pub fn go(windows: &[isize], small: &[isize], or: isize, song: &str) {
    if let Some(w) = show(windows, song) {
        crate::wins::activate(w);
        return;
    }
    // It is in none of those that can be seen.
    let Some(w) = small.iter().find(|w| **w == or).or(small.first()) else {
        crate::wins::activate(or);
        return;
    };
    crate::wins::activate(*w);
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(80));
        if show(&[*w], song).is_some() {
            break;
        }
    }
}
/// Bring that tab to the front of its window, and say which of `windows` that is.
fn show(windows: &[isize], song: &str) -> Option<isize> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
        ui.SetAutoSetFocus(false).ok()?;
        turn(&ui, windows, song)
    }
}
fn turn(ui: &IUIAutomation2, windows: &[isize], song: &str) -> Option<isize> {
    let mut all = vec![];
    for w in windows {
        if let Ok(tabs) = of(ui, HWND(*w as _)) {
            all.extend(tabs.into_iter().map(|(name, tab)| (*w, name, tab)));
        }
    }
    let names: Vec<&str> = all.iter().map(|t| t.1.as_str()).collect();
    let (window, _, tab) = &all[smooth_core::tasks::tab(song, &names)?];
    unsafe { tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).ok()?.Select().ok()? };
    Some(*window)
}
fn of(ui: &IUIAutomation2, window: HWND) -> Result<Vec<(String, IUIAutomationElement)>> {
    unsafe {
        let ask = ui.CreateCacheRequest()?;
        ask.AddProperty(UIA_NamePropertyId)?;
        ask.AddProperty(UIA_ControlTypePropertyId)?;
        let any = ui.CreateTrueCondition()?;
        let (mut look, mut out, mut n) = (vec![ui.ElementFromHandle(window)?], vec![], 0);
        while let Some(e) = look.pop() {
            // Something may close while we look.
            let Ok(parts) = e.FindAllBuildCache(TreeScope_Children, &any, &ask) else { continue };
            for i in 0..parts.Length().unwrap_or(0) {
                n += 1;
                let Ok(p) = parts.GetElement(i) else { continue };
                match p.CachedControlType() {
                    Ok(t) if t == UIA_TabItemControlTypeId => out.push((p.CachedName().unwrap_or_default().to_string(), p)),
                    Ok(t) if t != UIA_DocumentControlTypeId => look.push(p),
                    _ => {}
                }
            }
            if n > MOST {
                break;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    /// `TAB_WINDOW` and `TAB_SONG` say where and what. It turns to that tab.
    #[test]
    #[ignore]
    fn turns_to_a_tab() {
        let window: isize = std::env::var("TAB_WINDOW").unwrap().parse().unwrap();
        let t = std::time::Instant::now();
        let small = if std::env::var_os("TAB_SMALL").is_some() { vec![window] } else { vec![] };
        super::go(&[window], &small, window, &std::env::var("TAB_SONG").unwrap());
        println!("found after {:?}", t.elapsed());
    }
}
