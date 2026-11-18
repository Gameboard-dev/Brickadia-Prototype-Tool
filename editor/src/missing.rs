//! The bricks pastes could not show, kept from run to run in
//! `missing-bricks.txt` in the folder of this computer's settings
//! (`places::device()`): the user's choice of question 27 by default
//! (docs/plan/README.md). A list of what the renderer should learn next.
//!
//! The file is one asset name to a line, sorted, without repeats. A line
//! that is not a name (the file may be edited by hand) is skipped and not
//! written back. Each paste reads the file, adds its names and writes it
//! only if the list changed, whole and by a rename (`settings::write_to`),
//! so that two editors open at once lose nothing but a race between their
//! two writes, and a stop half way leaves the old list. Reading and writing
//! fail soft, as the settings do: a paste never fails for the list, and
//! says where it could not write it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The most names kept, and the longest file read.
const MOST_NAMES: usize = 10_000;
const LARGEST: u64 = 2 << 20;

/// Where the list is kept.
pub fn file() -> Result<PathBuf, String> {
    Ok(crate::places::device()?.join("missing-bricks.txt"))
}

/// Whether `name` is an asset name as the game writes them: 1 to 128 of
/// letters, digits, `_`, `-` and `.`.
fn is_name(name: &str) -> bool {
    (1..=128).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// The names in the list's text, sorted, without repeats or lines that are not names.
pub fn parse(text: &str) -> BTreeSet<String> {
    text.lines().map(str::trim).filter(|l| is_name(l)).take(MOST_NAMES).map(str::to_string).collect()
}

/// The list as its file holds it.
pub fn text(names: &BTreeSet<String>) -> String {
    names.iter().map(|n| format!("{n}\n")).collect()
}

/// The list in the file at `path`: empty if there is none, and an error if
/// one is there that cannot be read.
fn read_from(path: &Path) -> Result<BTreeSet<String>, String> {
    use std::io::Read;
    let opened = match std::fs::File::open(path) {
        Ok(opened) => opened,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(format!("could not read {}: {e}", path.display())),
    };
    let mut text = String::new();
    opened.take(LARGEST).read_to_string(&mut text).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    Ok(parse(&text))
}

/// Add `names` to the list in the file at `path`, writing it only if it
/// changed. Returns whether it changed.
pub fn add_to(path: &Path, names: &[String]) -> Result<bool, String> {
    let mut list = read_from(path)?;
    let before = list.len();
    for name in names.iter().filter(|n| is_name(n)) {
        if list.len() >= MOST_NAMES {
            break;
        }
        list.insert(name.clone());
    }
    if list.len() == before {
        return Ok(false);
    }
    crate::settings::write_to(path, &text(&list))?;
    Ok(true)
}

/// Add `names` to the list kept on this computer. On failure, what went
/// wrong and where, to be added to the paste's message.
pub fn add(names: &[String]) -> Result<(), String> {
    add_to(&file()?, names).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("brickloft-test-missing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    /// A list edited by hand, with repeats, a blank line, a name too long
    /// and one with a space, is written back sorted and clean; adding the
    /// same names again leaves the file alone; and a list that cannot be
    /// read or written is an error, never a panic.
    #[test]
    fn the_list_is_kept_sorted_and_clean_and_fails_soft() {
        let folder = scratch("list");
        let path = folder.join("deeper").join("missing-bricks.txt");
        assert!(add_to(&path, &["B_Flower".into(), "B_Fern".into(), "B_Flower".into()]).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "B_Fern\nB_Flower\n");
        std::fs::write(&path, format!("B_Zed\nB_Fern\n\nB_Fern\nnot a name\n{}\n", "x".repeat(200))).unwrap();
        assert!(add_to(&path, &["B_Branch".into(), "bad name".into()]).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "B_Branch\nB_Fern\nB_Zed\n");
        let when = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert!(!add_to(&path, &["B_Fern".into()]).unwrap());
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), when);
        // a folder where the file should be: an error, both ways
        let blocked = folder.join("blocked");
        std::fs::create_dir_all(blocked.join("missing-bricks.txt")).unwrap();
        assert!(add_to(&blocked.join("missing-bricks.txt"), &["B_Fern".into()]).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
