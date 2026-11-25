//! Where the generator keeps its files: the computer's own folder for
//! Brickloft, as the editor has it (`editor/src/places.rs`, `device`):
//! `%LOCALAPPDATA%\brickloft` on Windows, `~/.config/brickloft` elsewhere.
//! Under it, `generator/` holds the DLLs (`runtime/`), the weights
//! (`models/`), the log and the remembered times; the token the editor
//! shows is `generator-token` beside it, where the editor reads it.

use std::path::PathBuf;

/// The computer's Brickloft folder.
pub fn brickloft() -> Result<PathBuf, String> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = || set(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok_or_else(|| "no home folder is set (USERPROFILE or HOME), so the generator has nowhere to keep its files".to_string());
    let base = if cfg!(windows) { set("LOCALAPPDATA").map_or_else(|| home().map(|h| h.join("AppData").join("Local")), Ok)? } else { set("XDG_CONFIG_HOME").map_or_else(|| home().map(|h| h.join(".config")), Ok)? };
    Ok(base.join("brickloft"))
}

/// The generator's folder.
pub fn folder() -> Result<PathBuf, String> {
    Ok(brickloft()?.join("generator"))
}

/// The token the editor must show: the one kept, if it is valid, else a
/// new one written for the editor to read.
pub fn token() -> Result<String, String> {
    let path = brickloft()?.join("generator-token");
    if let Ok(t) = std::fs::read_to_string(&path) {
        if crate::token::valid(t.trim()) {
            return Ok(t.trim().to_string());
        }
    }
    let t = crate::token::hex(16);
    std::fs::create_dir_all(path.parent().unwrap_or(&path)).and_then(|_| std::fs::write(&path, &t)).map_err(|e| format!("writing {}: {e}", path.display()))?;
    Ok(t)
}
