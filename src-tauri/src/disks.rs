//! Where the rewinding is kept: on the disk that the program is installed on, on another
//! one, or nowhere.

use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};

/// winbase.h: a disk that is built in, or one that says so.
const FIXED: u32 = 3;

#[derive(serde::Serialize)]
pub struct Disk {
    letter: char,
    /// Bytes.
    free: u64,
    /// The one that is taken where nothing was chosen.
    own: bool,
}

fn wide(letter: char) -> Vec<u16> {
    format!("{letter}:\\\0").encode_utf16().collect()
}

fn is_fixed(letter: char) -> bool {
    // SAFETY: the text ends with a zero and lives longer than the call.
    unsafe { GetDriveTypeW(wide(letter).as_ptr()) == FIXED }
}

fn letter_of(path: &Path) -> Option<char> {
    let text = path.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.chars().next().filter(|_| text.get(1..2) == Some(":")).map(|c| c.to_ascii_uppercase())
}

/// The disk of the program, or that of its cache where it runs from somewhere else.
fn own(cache: &Path) -> Option<char> {
    std::env::current_exe().ok().and_then(|p| letter_of(&p)).filter(|l| is_fixed(*l)).or_else(|| letter_of(cache))
}

pub fn all(cache: &Path) -> Vec<Disk> {
    // SAFETY: takes nothing and returns bits.
    let there = unsafe { GetLogicalDrives() };
    let own = own(cache);
    ('A'..='Z')
        .enumerate()
        .filter(|(i, letter)| there >> i & 1 == 1 && is_fixed(*letter))
        .filter_map(|(_, letter)| {
            let mut free = 0;
            // SAFETY: as above; the two that are not wanted may be null.
            let known = unsafe { GetDiskFreeSpaceExW(wide(letter).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0;
            known.then_some(Disk { letter, free, own: own == Some(letter) })
        })
        .collect()
}

/// The folder for what the user chose: "" is nothing yet, "off" is none, and a letter
/// is a disk. Only what is inside of the last folder is ever deleted.
pub fn folder(cache: &Path, choice: &str) -> Result<Option<PathBuf>, String> {
    let mut letters = choice.chars();
    let letter = match (choice, letters.next(), letters.next()) {
        ("", ..) => own(cache),
        ("off", ..) => return Ok(None),
        (_, Some(letter @ 'A'..='Z'), None) => Some(letter),
        _ => None,
    };
    match letter {
        // The program has a folder of its own there already.
        l if l == letter_of(cache) && (l.is_some() || choice.is_empty()) => Ok(Some(crate::shift::folder(cache))),
        Some(l) if is_fixed(l) => Ok(Some(PathBuf::from(format!("{l}:\\Free TV rewind")).join("live"))),
        _ => Err("there is no such disk".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_of_a_choice() {
        let cache = Path::new(r"C:\Users\x\cache");
        assert_eq!(folder(cache, "C"), Ok(Some(cache.join("live"))));
        assert!(folder(cache, "").unwrap().is_some());
        assert_eq!(folder(cache, "off"), Ok(None));
        for wrong in ["c", "CC", "C:", r"..\x", "1", "off "] {
            assert!(folder(cache, wrong).is_err(), "{wrong}");
        }
        assert_eq!(letter_of(Path::new(r"\\?\d:\x")), Some('D'));
        assert_eq!(letter_of(Path::new(r"\\server\x")), None);
        let disks = all(cache);
        assert_eq!(disks.iter().filter(|d| d.own).count(), 1);
        for d in disks.iter().filter(|d| d.letter != 'C') {
            assert_eq!(folder(cache, &d.letter.to_string()), Ok(Some(PathBuf::from(format!(r"{}:\Free TV rewind\live", d.letter)))));
        }
    }
}
