//! Sticks, cards and disks that can be pulled out. How to tell them from the others comes from fursonek/smooth.
use crate::stats::{ask, ask_with, disk, drive, letters, FIXED};
use windows::Win32::Storage::FileSystem::{BusType1394, BusTypeUsb};
use windows::Win32::System::Ioctl::*;

const REMOVABLE: u32 = 2;

/// One device, with all the letters it has.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Drive {
    pub number: u32,
    pub letters: String,
    /// What its first part is called, if it has a name.
    pub label: String,
}
impl Drive {
    /// `Holiday (E:)`, or with what stands for a name.
    pub fn name(&self, nameless: &str) -> String {
        let letters: Vec<_> = self.letters.chars().map(|l| format!("{l}:")).collect();
        format!("{} ({})", if self.label.is_empty() { nameless } else { &self.label }, letters.join(" "))
    }
    fn same(&self, other: &Drive) -> bool {
        (self.number, &self.letters) == (other.number, &other.letters)
    }
}
/// What has gone since then, and what has come: `false` and `true`.
pub fn news(was: &[Drive], now: &[Drive]) -> Vec<(Drive, bool)> {
    let not_in = |a: &[Drive], b: &[Drive], new: bool| a.iter().filter(|d| !b.iter().any(|o| o.same(d))).map(|d| (d.clone(), new)).collect::<Vec<_>>();
    [not_in(was, now, false), not_in(now, was, true)].concat()
}

/// Those that are plugged in now. A slot without a card is none, and neither is the drive Windows runs from. May take a moment.
pub fn list() -> Vec<Drive> {
    let system = std::env::var("SystemDrive").ok().and_then(|d| drive(d.chars().next()?));
    let there = letters().into_iter().filter(|(l, kind)| outside(*l, *kind));
    // One that is locked says nothing of itself, but is there.
    group(there.filter_map(|(l, _)| Some((drive(l)?, l, disk(l).map_or(String::new(), |d| d.label)))), system)
}
fn group(all: impl Iterator<Item = (u32, char, String)>, system: Option<u32>) -> Vec<Drive> {
    let mut out: Vec<Drive> = vec![];
    for (number, letter, label) in all.filter(|d| Some(d.0) != system) {
        match out.iter_mut().find(|d| d.number == number) {
            Some(d) => d.letters.push(letter),
            None => out.push(Drive { number, letters: letter.into(), label }),
        }
    }
    out
}
/// Windows calls a large disk in a case of its own a fixed one, so the cable has to tell.
fn outside(letter: char, kind: u32) -> bool {
    let path = format!(r"\\.\{letter}:");
    match kind {
        REMOVABLE => ask::<u32>(&path, IOCTL_STORAGE_CHECK_VERIFY2).is_some(),
        FIXED => {
            let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
            ask_with::<_, STORAGE_DEVICE_DESCRIPTOR>(&path, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q)).is_some_and(|d| [BusTypeUsb, BusType1394].contains(&d.BusType))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_one_device_go_together_and_windows_stays() {
        let one = |n, l, label: &str| (n, l, label.to_string());
        let all = group([one(0, 'C', "Windows"), one(2, 'E', "Holiday"), one(3, 'F', ""), one(2, 'G', "More"), one(0, 'H', "")].into_iter(), Some(0));
        assert_eq!(all.iter().map(|d| d.name("USB drive")).collect::<Vec<_>>(), ["Holiday (E: G:)", "USB drive (F:)"]);
    }
    #[test]
    fn tells_what_has_come_and_gone() {
        let d = |number, letters: &str, label: &str| Drive { number, letters: letters.into(), label: label.into() };
        let (a, b) = (d(2, "E", "Holiday"), d(3, "F", ""));
        assert!(news(&[a.clone(), b.clone()], &[b.clone(), a.clone()]).is_empty());
        assert_eq!(news(&[a.clone()], &[b.clone()]), [(a.clone(), false), (b.clone(), true)]);
        // It was only given another name.
        assert!(news(&[a.clone()], &[d(2, "E", "Work")]).is_empty());
    }
    #[test]
    fn the_drive_of_windows_is_not_among_them() {
        let system = std::env::var("SystemDrive").unwrap().chars().next().unwrap();
        assert!(list().iter().all(|d| !d.letters.contains(system)));
    }
}
