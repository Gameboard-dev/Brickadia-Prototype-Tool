//! The editor's settings on this computer: the few choices that are kept
//! from one run to the next because they belong to the person at this
//! desk and not to any form (tooltips switched off, so far).
//!
//! They are one small text file, `settings`, in the per-device folder
//! (`places::device`), of one `name = value` line to a setting:
//!
//! ```text
//! # Brickloft's settings on this computer: one name = value to a line.
//! tooltips = off
//! ```
//!
//! A text file of lines and not JSON: a person can read and mend it in any
//! editor, a line that cannot be read is skipped without losing the rest,
//! and reading it needs nothing the standard library lacks. The file is
//! shared by everything that keeps a setting here (the local service's
//! token is meant to join it, docs/plan/trellis.md), so writing one setting
//! reads the file again first and keeps every other line it holds, in its
//! place, including names this version does not know.
//!
//! Nothing here may stop the editor or ask the player anything. A file
//! that cannot be read gives the usual settings. A setting that cannot be
//! written lasts until the program closes, and `remember` says why in its
//! error, which the caller prints as one line. A file that is there but
//! cannot be read is not written over either: it may hold a line someone
//! else needs, and a file of one line put in its place would lose it.
//!
//! The browser page keeps the same text in the page's local storage, which
//! is the only place a page may keep anything (see `store`).

/// The most of the file that is read. It holds a handful of short lines;
/// a file far larger is not one this program wrote, and is left alone
/// rather than read into memory whole.
const LARGEST: u64 = 64 * 1024;

/// The line written at the top of the file, for a person who opens it.
const HEADER: &str = "# Brickloft's settings on this computer: one name = value to a line.";

/// The settings as the file has them, in its order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    lines: Vec<(String, String)>,
}

/// Whether `name` may be a setting's name: lowercase letters, digits and
/// underscores, as `help.json`'s names are. Anything else in the file is a
/// line this program did not write and does not act on.
fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Whether `value` can be written on one line and read back the same:
/// printable, with no line break, and with nothing at either end for the
/// reader's trim to take off. An empty value is no setting at all.
fn is_value(value: &str) -> bool {
    !value.is_empty() && value.len() <= 1024 && value == value.trim() && !value.chars().any(char::is_control)
}

impl Settings {
    /// The settings in `text`, a file's contents. Blank lines, `#` lines
    /// and lines without a good name and value are skipped; the last of
    /// two lines with one name is the one kept.
    pub fn parse(text: &str) -> Settings {
        let mut settings = Settings::default();
        // (a byte-order mark, which Notepad once put at the top of every file it saved, is not part of the first name)
        for line in text.strip_prefix('\u{feff}').unwrap_or(text).lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((name, value)) = line.split_once('=') else { continue };
            let (name, value) = (name.trim(), value.trim());
            if is_name(name) && is_value(value) {
                settings.set(name, value);
            }
        }
        settings
    }

    /// The value of the setting called `name`, if the file has one.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.lines.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// Set `name` to `value`, in the place it had, or at the end. A name or
    /// value that could not be read back is not set.
    pub fn set(&mut self, name: &str, value: &str) {
        if !is_name(name) || !is_value(value) {
            return;
        }
        match self.lines.iter_mut().find(|(n, _)| n == name) {
            Some(line) => line.1 = value.to_string(),
            None => self.lines.push((name.to_string(), value.to_string())),
        }
    }

    /// The text of the file.
    pub fn text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for (name, value) in &self.lines {
            text.push_str(&format!("{name} = {value}\n"));
        }
        text
    }
}

/// The settings of this computer, or none if there are none or they
/// cannot be read.
pub fn load() -> Settings {
    read().ok().flatten().map(|text| Settings::parse(&text)).unwrap_or_default()
}

/// Keep `name = value` for the next run. On failure, what went wrong and
/// where, for the caller to print; the setting still holds until the
/// program closes.
pub fn remember(name: &str, value: &str) -> Result<(), String> {
    // (read again first: another setting may have been written since this run began)
    let mut settings = read()?.map(|text| Settings::parse(&text)).unwrap_or_default();
    settings.set(name, value);
    write(&settings.text())
}

#[cfg(not(target_arch = "wasm32"))]
fn file() -> Result<std::path::PathBuf, String> {
    Ok(crate::places::device()?.join("settings"))
}

#[cfg(not(target_arch = "wasm32"))]
fn read() -> Result<Option<String>, String> {
    read_from(&file()?)
}

#[cfg(not(target_arch = "wasm32"))]
fn write(text: &str) -> Result<(), String> {
    write_to(&file()?, text)
}

/// The text of the file at `path`: `None` if there is no file yet, and an
/// error if there is one that cannot be read (too large, not text, or not
/// readable). Apart from `read` so that a test can give it a folder of its
/// own.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn read_from(path: &std::path::Path) -> Result<Option<String>, String> {
    use std::io::Read;
    let opened = match std::fs::File::open(path) {
        Ok(opened) => opened,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("could not read {}: {e}", path.display())),
    };
    let mut text = String::new();
    // (one byte past the limit, to tell a file of exactly the limit from a larger one)
    opened.take(LARGEST + 1).read_to_string(&mut text).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    if text.len() as u64 > LARGEST {
        return Err(format!("{} is larger than {LARGEST} bytes, so it is not one this program wrote; it was left alone", path.display()));
    }
    Ok(Some(text))
}

/// Write the file whole: to a file beside it first, then moved into its
/// place, so that a program stopped half way through leaves the old file
/// and not half of a new one. (`rename` replaces the file it is moved onto,
/// on Windows as elsewhere: https://doc.rust-lang.org/std/fs/fn.rename.html)
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write_to(path: &std::path::Path, text: &str) -> Result<(), String> {
    let folder = path.parent().ok_or("the settings file has no folder")?;
    std::fs::create_dir_all(folder).map_err(|e| format!("could not make {}: {e}", folder.display()))?;
    let fresh = path.with_extension("new");
    std::fs::write(&fresh, text).map_err(|e| format!("could not write {}: {e}", fresh.display()))?;
    std::fs::rename(&fresh, path).map_err(|e| format!("could not replace {}: {e}", path.display()))
}

#[cfg(target_arch = "wasm32")]
const KEY: &str = "brickloft-settings";

#[cfg(target_arch = "wasm32")]
fn storage() -> Result<web_sys::Storage, String> {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten()).ok_or_else(|| "this browser is not letting the page keep anything (private browsing, or storage switched off)".to_string())
}

#[cfg(target_arch = "wasm32")]
fn read() -> Result<Option<String>, String> {
    let text = storage()?.get_item(KEY).map_err(|_| "the page's storage could not be read".to_string())?;
    Ok(text.filter(|text| text.len() as u64 <= LARGEST))
}

#[cfg(target_arch = "wasm32")]
fn write(text: &str) -> Result<(), String> {
    storage()?.set_item(KEY, text).map_err(|_| "the browser's storage for this page is full".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_read_back_as_they_were_written_and_other_lines_are_kept() {
        let mut settings = Settings::parse("# a note\nservice_token = abc123\n\nnot a setting\nNAME = upper\ntooltips=on\n");
        assert_eq!(settings.get("tooltips"), Some("on"));
        assert_eq!(settings.get("NAME"), None, "a name this program would not write is not read");
        settings.set("tooltips", "off");
        settings.set("new_one", "with spaces inside");
        let again = Settings::parse(&settings.text());
        assert_eq!(again, settings);
        // (the token, which this version has no use for, is kept, and in its place)
        assert_eq!(again.lines.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["service_token", "tooltips", "new_one"]);
        assert_eq!(again.get("service_token"), Some("abc123"));
        assert!(settings.text().starts_with('#'));
    }

    #[test]
    fn a_setting_that_could_not_be_read_back_is_not_written() {
        let mut settings = Settings::default();
        for (name, value) in [("tooltips", "off\nservice_token = stolen"), ("tooltips", " padded "), ("a b", "x"), ("", "x"), ("tooltips", "bell\u{7}")] {
            settings.set(name, value);
        }
        assert_eq!(settings, Settings::default(), "{}", settings.text());
        // and a value with an = in it is read whole
        settings.set("sum", "a = b");
        assert_eq!(Settings::parse(&settings.text()).get("sum"), Some("a = b"));
    }

    #[test]
    fn rubbish_in_the_file_gives_the_usual_settings_and_no_panic() {
        for text in ["", "=", "= =", "tooltips", "tooltips =", "\0\0\0", "tooltips = \u{7}"] {
            assert_eq!(Settings::parse(text).get("tooltips"), None, "{text:?}");
        }
        // (a line ending in CR, from a file edited on Windows, still reads, and so does a file that starts with a byte-order mark)
        assert_eq!(Settings::parse("tooltips = off\r\n").get("tooltips"), Some("off"));
        assert_eq!(Settings::parse("\u{feff}tooltips = off").get("tooltips"), Some("off"));
    }

    /// A folder of the test's own in the system's temporary folder, empty.
    fn scratch(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("brickloft-test-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn the_file_is_written_read_back_and_failures_are_errors_and_not_panics() {
        let folder = scratch("file");
        let path = folder.join("deeper").join("settings");
        // no file yet: no settings, and no error
        assert_eq!(read_from(&path), Ok(None));
        // written, its folder made on the way, and read back
        let mut settings = Settings::default();
        settings.set("tooltips", "off");
        write_to(&path, &settings.text()).unwrap();
        assert_eq!(Settings::parse(&read_from(&path).unwrap().unwrap()), settings);
        assert!(!path.with_extension("new").exists(), "the file written first was left behind");
        // a file far larger than this program writes is refused, not read whole
        std::fs::write(&path, vec![b'#'; LARGEST as usize + 1]).unwrap();
        assert!(read_from(&path).is_err());
        // a folder where the file should be cannot be read or written, and says so
        let blocked = folder.join("blocked");
        std::fs::create_dir_all(blocked.join("settings")).unwrap();
        assert!(read_from(&blocked.join("settings")).is_err());
        assert!(write_to(&blocked.join("settings"), "tooltips = off\n").is_err());
        // and a file where its folder should be
        std::fs::write(folder.join("a file"), "").unwrap();
        assert!(write_to(&folder.join("a file").join("settings"), "tooltips = off\n").is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
