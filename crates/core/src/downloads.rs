//! When a download is complete, and how it goes until then. Browsers write to a file with an ending of their own and give it its
//! name at the end.
use std::collections::{HashMap, VecDeque};

const UNFINISHED: [&str; 7] = [".crdownload", ".part", ".partial", ".opdownload", ".download", ".!ut", ".!qb"];

fn unfinished(name: &str) -> bool {
    let name = name.to_lowercase();
    // Word saves into `~WRD0001.tmp` and then gives it the name of the document. That is no download.
    UNFINISHED.iter().any(|e| name.ends_with(e)) || name.ends_with(".tmp") && !name.starts_with('~')
}
/// Whether opening the file starts something, which nobody should do by a click on what has just come up in the pill.
pub fn starts_something(name: &str) -> bool {
    // Also what is carried out by another program, and disks, which show up as a drive.
    const PROGRAMS: &str = "exe com scr pif cpl msc msi msp msix msixbundle appx appxbundle appinstaller application appref-ms \
        bat cmd ps1 psm1 vbs vbe js jse wsf wsh ws wsc sct hta chm jar jnlp py pyw ahk xll reg inf diagcab \
        lnk url rdp website library-ms search-ms settingcontent-ms iso img vhd vhdx";
    name.rsplit_once('.').is_some_and(|(_, end)| PROGRAMS.split_whitespace().any(|p| p == end.trim_end().to_lowercase()))
}
/// Whether a file that was called `from` and is now called `to` has just been downloaded.
pub fn complete(from: &str, to: &str) -> bool {
    unfinished(from) && !unfinished(to)
}

/// The ending that a browser gives to what it is still loading.
pub fn ending(exe: &str) -> Option<&'static str> {
    let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_lowercase();
    Some(match name.strip_suffix(".exe").unwrap_or(&name) {
        "chrome" | "msedge" | "brave" | "vivaldi" | "chromium" | "thorium" | "arc" => ".crdownload",
        "opera" => ".opdownload",
        "firefox" | "zen" | "librewolf" | "waterfox" | "floorp" => ".part",
        _ => return None,
    })
}
/// What a file will be called that is not complete, if that is known already. `waits`: whether there is an empty file of that
/// name, with which Firefox keeps the place.
pub fn name(file: &str, waits: impl Fn(&str) -> bool) -> Option<String> {
    let low = file.to_ascii_lowercase();
    if let Some(stem) = low.strip_suffix(".part").map(|s| &file[..s.len()]) {
        // `setup.x7Kd9aBq.exe`: the part in the middle is only there for now.
        let parts: Vec<&str> = stem.split('.').collect();
        let without = |i: usize| parts.iter().enumerate().filter(|p| p.0 != i).map(|p| *p.1).collect::<Vec<_>>().join(".");
        return Some((1..parts.len()).map(without).find(|n| waits(n)).unwrap_or(stem.into())).filter(|n| !n.is_empty());
    }
    let stem = [".crdownload", ".opdownload"].iter().find_map(|e| low.strip_suffix(e)).map(|s| &file[..s.len()])?;
    // `Unconfirmed 482913`, in the language of the browser: it does not say what it is yet.
    let secret = !stem.contains('.') && stem.rsplit_once(' ').is_some_and(|(_, n)| n.len() > 2 && n.bytes().all(|b| b.is_ascii_digit()));
    (!secret && !stem.is_empty()).then(|| stem.into())
}

/// A file that is being loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct Loading {
    pub ending: &'static str,
    pub name: Option<String>,
    /// Bytes per second.
    pub speed: f64,
}
/// Follows the files in the folder for downloads by how large they are.
#[derive(Default)]
pub struct Follow {
    /// For each of them when it had how many bytes, in seconds.
    files: HashMap<String, VecDeque<(f64, u64)>>,
}
impl Follow {
    /// The speed is that of so many seconds.
    const SPAN: f64 = 5.0;
    /// One that has not grown for this long is from another day, or waits.
    const STILL: f64 = 10.0;
    /// `all`: what the files are called that are not complete, and how large they are. `waits`: see `name`.
    pub fn look(&mut self, now: f64, all: &[(String, u64)], waits: impl Fn(&str) -> bool) -> Vec<Loading> {
        self.files.retain(|f, _| all.iter().any(|a| a.0 == *f));
        let mut out = vec![];
        for (file, size) in all {
            let low = file.to_ascii_lowercase();
            let Some(ending) = [".crdownload", ".opdownload", ".part"].into_iter().find(|e| low.ends_with(e)) else { continue };
            let seen = self.files.entry(file.clone()).or_default();
            seen.push_back((now, *size));
            // Nobody knows when it came to what it was at the first look.
            let grown = seen.iter().zip(seen.iter().skip(1)).filter(|(a, b)| b.1 > a.1).map(|(_, b)| b.0).next_back();
            while seen.len() > 2 && now - seen[1].0 >= if grown.is_some_and(|g| now - g < Self::SPAN) { Self::SPAN } else { Self::STILL } {
                seen.pop_front();
            }
            if grown.is_none_or(|g| now - g >= Self::STILL) {
                continue;
            }
            let (from, was) = seen[0];
            let speed = if now > from { size.saturating_sub(was) as f64 / (now - from) } else { 0.0 };
            out.push(Loading { ending, name: name(file, &waits), speed: rounded(speed) });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }
}
/// Two digits are enough, and it does not change all the time.
fn rounded(v: f64) -> f64 {
    if v < 1.0 {
        return 0.0;
    }
    let step = 10f64.powi(v.log10().floor() as i32 - 1);
    (v / step).round() * step
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_a_file_will_be_called() {
        let of = |f: &str| name(f, |n| n == "setup.exe" || n == "notes");
        assert_eq!(of("ubuntu 24.04.iso.crdownload").as_deref(), Some("ubuntu 24.04.iso"));
        assert_eq!([of("Unconfirmed 482913.crdownload"), of("Nicht bestätigt 482913.crdownload"), of(".part"), of("report.pdf")], [None, None, None, None]);
        assert_eq!(of("setup.x7Kd9aBq.exe.part").as_deref(), Some("setup.exe"));
        assert_eq!(of("notes.x7Kd9aBq.part").as_deref(), Some("notes"));
        assert_eq!(of("archive.tar.gz.part").as_deref(), Some("archive.tar.gz"), "nothing keeps its place, so that is all of it");
        assert_eq!([ending(r"C:\Apps\Chrome.EXE"), ending("firefox.exe"), ending("explorer.exe")], [Some(".crdownload"), Some(".part"), None]);
    }
    #[test]
    fn only_files_that_grow_are_being_loaded() {
        let mut f = Follow::default();
        let all = |size| vec![("film.mp4.crdownload".to_string(), size), ("old.zip.crdownload".to_string(), 77), ("x.tmp".to_string(), size)];
        assert!(f.look(0.0, &all(50_000_000), |_| false).is_empty(), "it may be from another day");
        for s in 1..=8 {
            let now = f.look(s as f64, &all(50_000_000 + s * 12_345_678), |_| false);
            assert_eq!(now, [Loading { ending: ".crdownload", name: Some("film.mp4".into()), speed: 12e6 }], "{s}");
        }
        // It stands still: slower and slower, and then it is none any more.
        let size = 50_000_000 + 8 * 12_345_678;
        let speeds: Vec<_> = (9..=20).map(|s| f.look(s as f64, &all(size), |_| false).first().map(|l| l.speed)).collect();
        assert!(speeds[0].unwrap() < 12e6 && speeds[7] < speeds[0], "{speeds:?}");
        assert_eq!(speeds.last(), Some(&None));
        // And it goes on.
        f.look(21.0, &all(size + 1000), |_| false);
        assert_eq!(f.look(22.0, &all(size + 2000), |_| false).len(), 1);
        assert!(f.look(23.0, &[], |_| false).is_empty() && f.files.is_empty());
    }
    #[test]
    fn programs_are_not_opened_by_a_click() {
        assert!(["setup.exe", "photo.jpg.SCR", "tool.PS1", "game.url", "disk.iso"].iter().all(|n| starts_something(n)));
        assert!(["report.pdf", "exe", "notes.exe.txt", "archive.zip"].iter().all(|n| !starts_something(n)));
    }
    #[test]
    fn complete_when_it_gets_its_name() {
        assert!(complete("Unconfirmed 482913.crdownload", "report.pdf"));
        assert!(complete("setup.x7Kd.exe.part", "setup.exe"));
        assert!(!complete("Unconfirmed 482913.crdownload", "report.pdf.crdownload"), "still on its way");
        assert!(!complete("report.pdf", "report (old).pdf"), "somebody tidies up");
        assert!(!complete("~WRL0001.tmp", "~WRL0002.tmp"));
        assert!(!complete("~WRD0001.tmp", "letter.docx"), "Word saves a document like this");
        assert!(complete("3f2a9c1e-7b40.tmp", "report.pdf"));
    }
}
