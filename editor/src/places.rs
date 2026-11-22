//! Where the program keeps its files, on the desktop.
//!
//! Nothing is written beside where the program was started: a player with
//! only the executable may have started it from anywhere, a read-only
//! folder included. Each kind of file has one place instead, the same on
//! Windows, macOS and Linux relative to the user's home folder:
//!
//! | Files | Folder |
//! |---|---|
//! | saved forms | `Documents/brickloft/forms/` |
//! | mesh files that have been opened | `Documents/brickloft/imports/` |
//! | screenshots, and recordings of the window | `Pictures/brickloft/` |
//! | reports, and the prefab a copy puts on the clipboard | `brickloft/` in the system's temporary folder |
//! | worlds saved with Save as World, when the game's own worlds folder is not there (see `world`) | `Documents/brickloft/worlds/` |
//! | settings that belong to this computer (see `settings`) | `%LOCALAPPDATA%\brickloft\` on Windows, `$XDG_CONFIG_HOME/brickloft/` (else `~/.config/brickloft/`) elsewhere |
//!
//! `Documents` and `Pictures` are taken to be in the home folder, which is
//! where all three systems keep them unless the user has moved them. A user
//! who has gets a folder of that name in the old place. Asking each system
//! where the folders really are takes a system interface per platform (or
//! the `dirs` crate, which wraps them), for folders every message names
//! anyway.
//!
//! The temporary folder is the system's own, from the standard library:
//! https://doc.rust-lang.org/std/env/fn.temp_dir.html
//!
//! The settings of this computer are kept apart from `Documents`, which is
//! often synchronised to a cloud drive and so shared between computers: a
//! choice made at one desk (tooltips off), and later the local service's
//! token (docs/plan/trellis.md), belong to the computer they were made on.
//! `%LOCALAPPDATA%` is Windows' folder for exactly that, and the XDG
//! configuration folder is the same for Linux. macOS has
//! `~/Library/Application Support`, but `~/.config` works there as well and
//! keeps one rule for the two Unix systems.
//! https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#FOLDERID_LocalAppData
//! https://specifications.freedesktop.org/basedir-spec/latest/

use std::path::PathBuf;

/// The name of the program's folder in each place.
const OURS: &str = "brickloft";

fn made(folder: PathBuf) -> Result<PathBuf, String> {
    std::fs::create_dir_all(&folder).map_err(|e| format!("could not make {}: {e}", folder.display()))?;
    Ok(folder)
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).ok_or_else(|| "the home folder is not known".to_string())
}

/// Where saved forms are kept. Not made until something is saved: see `store`.
pub fn forms() -> Result<PathBuf, String> {
    Ok(home()?.join("Documents").join(OURS).join("forms"))
}

/// Where the mesh files that have been opened are kept, each under a name
/// made from its content (see `import`). Not made until one is opened.
/// Beside the saved forms, which name them: the two are backed up or moved
/// to another computer together.
pub fn imports() -> Result<PathBuf, String> {
    Ok(home()?.join("Documents").join(OURS).join("imports"))
}

/// Where Save as World writes worlds when Brickadia's own worlds folder is
/// not there (see `world::folder`). Not made until one is saved.
pub fn worlds() -> Result<PathBuf, String> {
    Ok(home()?.join("Documents").join(OURS).join("worlds"))
}

/// Where screenshots and GIF recordings go, made if it is not there.
pub fn screenshots() -> Result<PathBuf, String> {
    made(home()?.join("Pictures").join(OURS))
}

/// Where files that need not be kept go, made if it is not there.
pub fn passing() -> Result<PathBuf, String> {
    made(std::env::temp_dir().join(OURS))
}

/// Where the settings that belong to this computer are kept (see
/// `settings`). Not made until a setting is written, so that a player who
/// changes nothing leaves nothing behind.
pub fn device() -> Result<PathBuf, String> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        // (an account with no LOCALAPPDATA, which a service account can be, gets the folder Windows would have given it)
        set("LOCALAPPDATA").map_or_else(|| home().map(|h| h.join("AppData").join("Local")), Ok)?
    } else {
        set("XDG_CONFIG_HOME").map_or_else(|| home().map(|h| h.join(".config")), Ok)?
    };
    Ok(base.join(OURS))
}
