//! The workspace as a Brickadia world (.brdb), saved into the game's own
//! worlds folder, where it is listed with the player's other worlds.
//!
//! Why a world as well as the prefab on the clipboard (`brz`): a build of
//! very many bricks close together failed to load into the game as a
//! prefab (the user, 2026-11-22: "Builds with a very large number of
//! bricks close together fail to import into Brickadia as prefabs"). A
//! world is opened, not pasted. (The cause, found later, was the same for
//! both: more bricks in one chunk than the game reads. `brz::prefab` now
//! keeps every chunk under that limit, for worlds and prefabs alike; see
//! `brz::MOST_IN_A_CHUNK`.)
//!
//! The bricks are the prefab's, from `brz::prefab`, grids at an angle,
//! the extra grids of a chunk too full, and the forms' description
//! included; only the bundle's marks differ (see [`world_of`]). A world is an SQLite database, written by the `brdb`
//! crate's `brdb` feature (see editor/Cargo.toml). Desktop only: a web page
//! writes no files.
//!
//! A world is lifted whole so that its lowest brick rests on the game's
//! ground ([`on_ground`]), and raised or lowered from there by the
//! panel's Z offset. A prefab is not: the game sets it down by its own
//! box wherever the player puts it.
//!
//! A world already there is never written over unasked: [`save`] refuses
//! with [`NotSaved::Taken`], and the panel and MCP then ask (Replace, or
//! another name). The file is written beside its place under another name
//! and moved into it only when whole, so a save that fails or is
//! cancelled leaves neither a half-written world nor the old one harmed.

use crate::state::{Painted, Placed, TurnedPainted};
use std::path::{Path, PathBuf};

/// The variable that names a folder to write worlds to in place of
/// Brickadia's: for a game installed elsewhere, or a system where the
/// editor does not know where the game keeps them.
pub const FOLDER_VARIABLE: &str = "BRICKLOFT_WORLDS";

/// The longest a world's file name may be, in characters before `.brdb`:
/// the game's own folder is some 50 characters deep, and Windows' paths
/// stop at 260 unless a program opts into longer ones.
const LONGEST: usize = 100;

/// What a world is called when no name is left after cleaning.
const NAMELESS: &str = "Brickloft world";

/// Where worlds are written, and why it is not the game's own folder if
/// it is not: shown as a note under the name in the panel before a save,
/// and said with every save there (see [`told`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub path: PathBuf,
    /// why the game's worlds folder was not used
    pub fallback: Option<String>,
}

/// The worlds folder: the one [`FOLDER_VARIABLE`] names if it is set,
/// else Brickadia's own (`%LOCALAPPDATA%\Brickadia\Saved\Worlds`) if it is
/// there, else `Documents/brickloft/worlds` with a note saying so. Under a
/// test it is one in the system's temporary folder, so that no test
/// writes among the player's worlds.
pub fn folder() -> Result<Folder, String> {
    if cfg!(test) {
        return Ok(Folder { path: std::env::temp_dir().join(format!("brickloft-test-worlds-{}", std::process::id())), fallback: None });
    }
    let given = std::env::var_os(FOLDER_VARIABLE).filter(|v| !v.is_empty()).map(PathBuf::from);
    choose(given, game_folder(), crate::places::worlds())
}

/// Where Brickadia keeps its worlds: on Windows, `Saved\Worlds` in its
/// folder of `%LOCALAPPDATA%` (seen on the user's computer, 2026-11-22).
/// Elsewhere it is not known here, and [`FOLDER_VARIABLE`] says.
fn game_folder() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(|base| PathBuf::from(base).join("Brickadia").join("Saved").join("Worlds"))
}

/// [`folder`] from what it found: the folder asked for, the game's, and
/// the editor's own to fall back on.
fn choose(given: Option<PathBuf>, game: Option<PathBuf>, ours: Result<PathBuf, String>) -> Result<Folder, String> {
    if let Some(path) = given {
        return Ok(Folder { path, fallback: None });
    }
    // (only a folder that is there: one made here would hold worlds the game, installed elsewhere or not at all, never lists)
    if let Some(path) = game.as_ref().filter(|g| g.is_dir()) {
        return Ok(Folder { path: path.clone(), fallback: None });
    }
    let path = ours.map_err(|e| format!("neither Brickadia's worlds folder nor the editor's own could be found: {e}. Set {FOLDER_VARIABLE} to a folder to save worlds in"))?;
    let missing = match game {
        Some(game) => format!("Brickadia's worlds folder ({}) was not found", game.display()),
        None => "where Brickadia keeps its worlds on this system is not known".to_string(),
    };
    Ok(Folder { path, fallback: Some(missing) })
}

/// The name as a Windows file name, without its `.brdb`: the characters
/// Windows refuses (`< > : " / \ | ? *` and the control characters) left
/// out, space and dots at the ends trimmed (Windows drops them, so the
/// file would not be the one asked for), at most [`LONGEST`] characters,
/// and a device name (`CON`, `NUL`, `COM1`...) given a `_` before it.
/// The panel shows what it comes to under its box.
/// https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file
pub fn file_stem(name: &str) -> String {
    let kept: String = name.chars().filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')).collect();
    // (cut to length before trimming, so that the cut cannot leave a space or a dot at the end)
    let cut: String = kept.trim().chars().take(LONGEST).collect();
    let stem = cut.trim_matches(|c: char| c == ' ' || c == '.');
    if stem.is_empty() {
        return NAMELESS.into();
    }
    // (a device name is one before its first dot, in any case: `con.x` is CON too)
    let device = stem.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let numbered = |prefix: &str| device.strip_prefix(prefix).is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'0'..=b'9'));
    if matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || numbered("COM") || numbered("LPT") {
        return format!("_{stem}");
    }
    stem.into()
}

/// The world's file in `folder` for a name, cleaned (see [`file_stem`]).
pub fn path_in(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{}.brdb", file_stem(name)))
}

/// The name a world gets unless one is typed: the saved form's name if
/// one is in its box, else "Brickloft" and the form's kind.
pub fn usual_name(save_name: &str, form: &str) -> String {
    match save_name.trim() {
        "" => format!("Brickloft {form}"),
        name => name.to_string(),
    }
}

/// The bricks as a world named `name`: the prefab of them (see
/// `brz::prefab`), with its bundle marked a world and not a prefab.
///
/// What a world has that a prefab has not, from the crate's writer
/// (`World::make_prefab`, `WorldMeta`) and a world the game wrote
/// (Cabana, read 2026-11-22): `Meta/World.json`, which names the
/// environment, here the crate's and that world's `Plate`; a bundle of
/// type `World` with the world's name and the times it was made and
/// changed. The game's own world has a `GameMode/` folder of settings and
/// an author too; the crate writes neither for a world it makes, and
/// the game is left to give its defaults.
///
/// Every brick is `raise` game units higher than the editor has it (two
/// to a microbrick: see [`on_ground`]), grids at an angle with them.
pub fn world_of(bricks: &[Painted], forms: &[Placed], name: &str, raise: i32) -> Result<brdb::World, String> {
    world_with(bricks, forms, &[], name, raise)
}

/// [`world_of`], with the forms' parts on grids of their own (see [`save_with`]).
pub fn world_with(bricks: &[Painted], forms: &[Placed], turned: &[TurnedPainted], name: &str, raise: i32) -> Result<brdb::World, String> {
    let mut world = crate::brz::prefab_within(bricks, forms, turned, crate::brz::MOST_IN_A_CHUNK, raise)?;
    // (all `make_prefab` changed: the type, and Prefab.json in place of World.json)
    world.meta.prefab = None;
    world.meta.world = brdb::WorldJson::default();
    let bundle = &mut world.meta.bundle;
    bundle.level_type = "World".into();
    bundle.name = name.into();
    let now = stamp(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    (bundle.created_at, bundle.updated_at) = (now.clone(), now);
    Ok(world)
}

/// The lift that sets the bricks on the game's ground, in game units:
/// what raises the bottom of the lowest brick to the world's 0 (see
/// `brz::lowest`), or lowers it there if the build floats. Every world is
/// given it ([`save`]); the panel's Z offset is added to it. `None` with
/// no bricks.
///
/// Why: the editor's floor is drawn under its lowest brick, wherever that
/// is, while the world's 0 is the game's ground. A landscape's lowest
/// brick is the foot of its edge, brought down to the bed of its deepest
/// pond or river, well below the editor's 0 where the lawn is set down,
/// so a world saved as the editor has it was part sunk in the game's
/// ground (the user, 2026-11-23: "The landscape is saving part of it
/// submerged into the ground of Brickadia"; "It should be pushed up
/// accordingly so all are above the ground").
///
/// Game units, of which a microbrick is two: the file places bricks in
/// them, and a brick written from the editor's cells has its floor on an
/// odd unit when its form stands on an even one (cell 0 spans -1 to 1), so
/// that sitting it on the ground can take half a microbrick. A grid at an
/// angle may leave its lowest corner between units: it is raised to the
/// unit above, so that nothing is below the ground.
pub fn on_ground(bricks: &[Painted], forms: &[Placed]) -> Option<i32> {
    on_ground_with(bricks, forms, &[])
}

/// [`on_ground`], with the forms' parts on grids of their own (see [`save_with`]).
pub fn on_ground_with(bricks: &[Painted], forms: &[Placed], turned: &[TurnedPainted]) -> Option<i32> {
    // (less a hair, so that a corner a rounding error above a whole unit is not raised a unit more)
    crate::brz::lowest(bricks, forms, turned).map(|low| (-low - 1e-6).ceil() as i32)
}

/// A time as the game writes it in a bundle, `2026.11.17-22.35.53`, in
/// UTC, from seconds since 1970. The calendar is Howard Hinnant's
/// `civil_from_days`, rather than a date crate for one line.
/// https://howardhinnant.github.io/date_algorithms.html#civil_from_days
fn stamp(seconds: u64) -> String {
    let (days, rest) = ((seconds / 86_400) as i64, seconds % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}.{month:02}.{day:02}-{:02}.{:02}.{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// A world written: where, of how many bricks, and how large.
#[derive(Debug)]
pub struct Saved {
    pub path: PathBuf,
    pub bricks: usize,
    pub bytes: u64,
    /// how far every brick was raised from where the editor has it, in
    /// game units: the lift to the ground and the Z offset together
    pub raise: i32,
}

/// Why a world was not written.
#[derive(Debug, PartialEq)]
pub enum NotSaved {
    /// a world of that name is there already, and replacing it was not asked
    Taken(PathBuf),
    /// anything else, said as a sentence
    Failed(String),
}

impl NotSaved {
    /// What to tell the player or Claude.
    pub fn told(&self) -> String {
        match self {
            NotSaved::Taken(path) => format!("a world is already saved as {}. Replace it, or choose another name", path.display()),
            NotSaved::Failed(why) => why.clone(),
        }
    }
}

/// A file being written, taken away when dropped unless kept: a save that
/// fails, or is cancelled (which unwinds: see `brickloft_core::progress`),
/// leaves nothing behind in the worlds folder.
struct Part(PathBuf, bool);

impl Drop for Part {
    fn drop(&mut self) {
        if !self.1 {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

/// Write the bricks as a world called `name` (cleaned: see [`file_stem`])
/// into `folder`, made if it is not there, lifted so that its lowest
/// brick rests on the game's ground ([`on_ground`]) and then `offset`
/// game units higher (the panel's Z offset, 0 unless set; less than 0
/// sinks it). Refused with [`NotSaved::Taken`] if a world of that name is
/// there, unless `replace`.
///
/// Written first as `<name>.brdb.part` beside it, a name the game does not
/// list, and moved over `<name>.brdb` once whole (a move within a folder,
/// which replaces a file at once on Windows). Writing into the world's own
/// file would have SQLite add a revision to the world that is there
/// rather than replace it (`Brdb::new` opens a file that exists).
pub fn save(bricks: &[Painted], forms: &[Placed], folder: &Path, name: &str, replace: bool, offset: i32) -> Result<Saved, NotSaved> {
    save_with(bricks, forms, &[], folder, name, replace, offset)
}

/// [`save`], with the forms' parts on grids of their own (a curved wall's
/// segments, see `State::turned_painted`), each a grid of the world at its
/// place and turn, lifted with the rest onto the ground.
pub fn save_with(bricks: &[Painted], forms: &[Placed], turned: &[TurnedPainted], folder: &Path, name: &str, replace: bool, offset: i32) -> Result<Saved, NotSaved> {
    use NotSaved::{Failed, Taken};
    if bricks.is_empty() && turned.iter().all(|part| part.bricks.is_empty()) {
        return Err(Failed("there are no bricks to save".into()));
    }
    let stem = file_stem(name);
    let path = path_in(folder, &stem);
    if !replace && path.exists() {
        return Err(Taken(path));
    }
    // (one pass over the bricks, cheap beside writing them)
    let raise = on_ground_with(bricks, forms, turned).unwrap_or(0).saturating_add(offset);
    let world = world_with(bricks, forms, turned, &stem, raise).map_err(|e| Failed(format!("could not make the world: {e}")))?;
    std::fs::create_dir_all(folder).map_err(|e| Failed(format!("could not make the folder {}: {e}", folder.display())))?;
    let part = Part(folder.join(format!("{stem}.brdb.part")), false);
    // (one left by a save the computer stopped in the middle of: SQLite would open it as a world and add to it)
    let _ = std::fs::remove_file(&part.0);
    {
        let db = brdb::Brdb::create(&part.0).map_err(|e| Failed(format!("could not write {}: {e}", part.0.display())))?;
        db.save("Saved by Brickloft", &world).map_err(|e| Failed(format!("could not write {}: {e}", part.0.display())))?;
        // (the database is closed here, before it is moved)
    }
    // (a save cancelled while it was written stops here, and its part is taken away)
    brickloft_core::progress::check();
    // (asked again: another save may have taken the name while this one was written)
    if !replace && path.exists() {
        return Err(Taken(path));
    }
    std::fs::rename(&part.0, &path).map_err(|e| Failed(format!("could not put the world in place as {}: {e}. If that world is open in Brickadia, leave it and try again", path.display())))?;
    let mut part = part;
    part.1 = true;
    let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
    Ok(Saved { path, bricks: bricks.len(), bytes, raise })
}

/// What to tell the player of a world saved: where, and, if it is not in
/// the game's folder, why and what to do.
pub fn told(saved: &Saved, folder: &Folder) -> String {
    let what = format!("Saved the world {} ({} bricks, {} bytes).", saved.path.display(), saved.bricks, saved.bytes);
    match &folder.fallback {
        None => format!("{what} Open it from Brickadia's list of worlds."),
        Some(why) => format!("{what} {why}, so it was saved here instead. To open it in the game, move it into the game's Saved\\Worlds folder, or set {FOLDER_VARIABLE} to that folder."),
    }
}

/// Save the bricks as a world in the worlds folder ([`folder`]): what
/// the panel's Save as World does, behind the window. Returns what to
/// tell the player, which begins "Saved" if it was.
pub fn save_named(bricks: &[Painted], forms: &[Placed], turned: &[TurnedPainted], name: &str, replace: bool, offset: i32) -> String {
    let folder = match folder() {
        Ok(folder) => folder,
        Err(e) => return format!("Not saved as a world: {e}"),
    };
    match save_with(bricks, forms, turned, &folder.path, name, replace, offset) {
        Ok(saved) => told(&saved, &folder),
        Err(e) => format!("Not saved as a world: {}", e.told()),
    }
}

#[cfg(test)]
mod tests;
