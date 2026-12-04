//! The built-in list of every file the generator downloads, installs and
//! loads, each with its size and SHA-256 (`generator/manifest.txt`, built
//! into the program). A file is checked against it when it is installed
//! and again before each load: the runtime's DLLs when the program starts,
//! before any is loaded, and the model's weights before the model is read
//! (docs/generator.md, "Security and verification"). A file that does not
//! match is refused, never loaded, and the Install action fetches it again.
//!
//! The list is a text file rather than Rust so that the release workflow
//! (`.github/workflows/release.yml`) can write it from the DLLs it has just
//! compiled, with the `manifest` example, before it builds the generator.
//! Its lines:
//!
//! ```text
//! pack NAME                       a set installed together (cuda, vulkan, model)
//! get URL SIZE SHA256             a download; a URL ending .zip is an archive
//! file PATH SIZE SHA256           a file installed, under the generator's folder;
//!                                 after a zip, the member of the same base name
//! ```
//!
//! Why the folder of DLLs is also searched for DLLs the list does not name:
//! ggml loads every `ggml-*.dll` it finds beside it as a backend
//! (`ggml_backend_load_all_from_path`), so a planted one would be run even
//! though every listed file matched.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;

/// The list as built into this program.
pub const BUILT_IN: &str = include_str!("../manifest.txt");

/// A file installed: its path under the generator's folder (forward
/// slashes), its size in bytes and its SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub sha256: [u8; 32],
}

impl Entry {
    /// Its last path part: the member's name in a zip.
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// Where it is on this computer, under `folder`.
    pub fn at(&self, folder: &Path) -> PathBuf {
        self.path.split('/').fold(folder.to_path_buf(), |p, part| p.join(part))
    }
}

/// A download and the files it installs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Get {
    pub url: String,
    pub size: u64,
    pub sha256: [u8; 32],
    pub files: Vec<Entry>,
}

impl Get {
    pub fn zip(&self) -> bool {
        self.url.ends_with(".zip")
    }
}

/// A set of downloads installed together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    pub name: String,
    pub gets: Vec<Get>,
}

impl Pack {
    pub fn files(&self) -> impl Iterator<Item = &Entry> {
        self.gets.iter().flat_map(|g| g.files.iter())
    }

    /// Bytes to download.
    pub fn download(&self) -> u64 {
        self.gets.iter().map(|g| g.size).sum()
    }

    /// Bytes once installed.
    pub fn disk(&self) -> u64 {
        self.files().map(|f| f.size).sum()
    }

    /// Whether every file is there at its size (the hashes are checked
    /// before a load, which reads them whole; this is for the health answer).
    pub fn present(&self, folder: &Path) -> bool {
        self.files().all(|f| std::fs::metadata(f.at(folder)).is_ok_and(|m| m.is_file() && m.len() == f.size))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub packs: Vec<Pack>,
}

/// 64 hexadecimal digits as 32 bytes.
pub fn unhex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (k, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * k..2 * k + 2], 16).ok()?;
    }
    Some(out)
}

pub fn hex(h: &[u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether a path from the list is one the generator may write: relative,
/// of plain parts, no `..` (the list is built in, but a mistake in it must
/// not write outside the folder).
fn safe_path(p: &str) -> bool {
    !p.is_empty() && p.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest, String> {
        let mut packs: Vec<Pack> = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |why: &str| format!("manifest line {}: {why}: {line}", n + 1);
            let words: Vec<&str> = line.split_whitespace().collect();
            let sized = |w: &[&str]| -> Result<(u64, [u8; 32]), String> { Ok((w[2].parse().map_err(|_| bad("a size"))?, unhex(w[3]).ok_or_else(|| bad("a SHA-256"))?)) };
            match words.as_slice() {
                ["pack", name] => packs.push(Pack { name: name.to_string(), gets: Vec::new() }),
                ["get", url, _, _] => {
                    if !url.starts_with("https://") {
                        return Err(bad("downloads are over HTTPS only"));
                    }
                    let (size, sha256) = sized(&words)?;
                    packs.last_mut().ok_or_else(|| bad("a get before any pack"))?.gets.push(Get { url: url.to_string(), size, sha256, files: Vec::new() });
                }
                ["file", path, _, _] => {
                    if !safe_path(path) {
                        return Err(bad("a path under the generator's folder"));
                    }
                    let (size, sha256) = sized(&words)?;
                    let get = packs.last_mut().and_then(|p| p.gets.last_mut()).ok_or_else(|| bad("a file before any get"))?;
                    if !get.zip() && (!get.files.is_empty() || get.sha256 != sha256 || get.size != size) {
                        return Err(bad("a plain download installs one file, the one downloaded"));
                    }
                    get.files.push(Entry { path: path.to_string(), size, sha256 });
                }
                _ => return Err(bad("not a pack, get or file line")),
            }
        }
        if let Some(g) = packs.iter().flat_map(|p| &p.gets).find(|g| g.files.is_empty()) {
            return Err(format!("manifest: {} installs no file", g.url));
        }
        Ok(Manifest { packs })
    }

    /// The list built into this program.
    pub fn built_in() -> &'static Manifest {
        static PARSED: OnceLock<Manifest> = OnceLock::new();
        PARSED.get_or_init(|| Manifest::parse(BUILT_IN).expect("generator/manifest.txt is checked by the test `the_built_in_manifest_reads`"))
    }

    pub fn pack(&self, name: &str) -> Option<&Pack> {
        self.packs.iter().find(|p| p.name == name)
    }

    /// The entry for `path`, in any pack.
    pub fn entry(&self, path: &str) -> Option<&Entry> {
        self.packs.iter().flat_map(|p| p.files()).find(|f| f.path == path)
    }

    /// The manifest as text again: what `parse` reads.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for p in &self.packs {
            out += &format!("pack {}\n", p.name);
            for g in &p.gets {
                out += &format!("get {} {} {}\n", g.url, g.size, hex(&g.sha256));
                for f in &g.files {
                    out += &format!("file {} {} {}\n", f.path, f.size, hex(&f.sha256));
                }
            }
        }
        out
    }
}

/// Why a file was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Missing(String),
    WrongSize(String),
    WrongHash(String),
    /// a DLL in a runtime folder that the list does not name
    Unlisted(String),
    Unreadable(String, String),
    Cancelled,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Missing(p) => write!(f, "{p} is missing"),
            Refused::WrongSize(p) => write!(f, "{p} is not the size the built-in list gives"),
            Refused::WrongHash(p) => write!(f, "{p} does not match its SHA-256 in the built-in list"),
            Refused::Unlisted(p) => write!(f, "{p} is a DLL the built-in list does not name"),
            Refused::Unreadable(p, e) => write!(f, "{p} could not be read: {e}"),
            Refused::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl Refused {
    /// The file's name, for the protocol (`refused` in the health answer).
    pub fn file(&self) -> &str {
        match self {
            Refused::Missing(p) | Refused::WrongSize(p) | Refused::WrongHash(p) | Refused::Unlisted(p) | Refused::Unreadable(p, _) => p,
            Refused::Cancelled => "",
        }
    }
}

/// SHA-256 of what `r` gives, adding each block's length to `counted`;
/// stopped by `cancel`.
pub fn sha256_of(mut r: impl Read, counted: &AtomicU64, cancel: &AtomicBool) -> std::io::Result<[u8; 32]> {
    let mut hasher = Sha256::new();
    // (1 MiB blocks: large enough that the read calls cost nothing beside the hashing, small enough that the
    // progress bar moves smoothly)
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled"));
        }
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        counted.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(hasher.finalize().into())
}

/// Check one file against its entry.
pub fn check(folder: &Path, e: &Entry, counted: &AtomicU64, cancel: &AtomicBool) -> Result<(), Refused> {
    let path = e.at(folder);
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Err(Refused::Missing(e.path.clone())),
        Err(err) => return Err(Refused::Unreadable(e.path.clone(), err.to_string())),
    };
    if file.metadata().map(|m| m.len()).ok() != Some(e.size) {
        return Err(Refused::WrongSize(e.path.clone()));
    }
    match sha256_of(std::io::BufReader::with_capacity(1 << 20, file), counted, cancel) {
        Ok(h) if h == e.sha256 => Ok(()),
        Ok(_) => Err(Refused::WrongHash(e.path.clone())),
        Err(_) if cancel.load(Ordering::Relaxed) => Err(Refused::Cancelled),
        Err(err) => Err(Refused::Unreadable(e.path.clone(), err.to_string())),
    }
}

/// Check every entry, several files at once (each file is read by one
/// thread, so a set of one large file and many small ones takes about the
/// large one's time). The first refusal found, if any.
pub fn check_all(folder: &Path, entries: &[&Entry], counted: &AtomicU64, cancel: &AtomicBool) -> Result<(), Refused> {
    let next = AtomicU64::new(0);
    // (largest first, so the longest file starts at once rather than last)
    let mut order: Vec<&Entry> = entries.to_vec();
    order.sort_by_key(|e| std::cmp::Reverse(e.size));
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4).min(order.len().max(1));
    let found: std::sync::Mutex<Option<Refused>> = std::sync::Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed) as usize;
                let Some(e) = order.get(k) else { break };
                if let Err(r) = check(folder, e, counted, cancel) {
                    let mut f = found.lock().unwrap_or_else(|p| p.into_inner());
                    f.get_or_insert(r);
                    cancel_local(&next, order.len());
                }
            });
        }
    });
    match found.into_inner().unwrap_or_else(|p| p.into_inner()) {
        Some(r) => Err(r),
        None => Ok(()),
    }
}

/// Stop handing out files once one is refused.
fn cancel_local(next: &AtomicU64, len: usize) {
    next.store(len as u64, Ordering::Relaxed);
}

/// The record of the files found to match, in the generator's folder: a
/// line each of the SHA-256 they matched, their size, their modification
/// time and their path. The model's 9.9 GB took about 4 s to hash on the
/// 5800X3D, and the files do not change between pictures, so a file is
/// hashed again only when its size or modification time, or the hash the
/// built-in list wants, differs from its line (docs/generator.md,
/// "Security and verification"). The DLLs are not skipped so: they are
/// code, and are hashed in full each time the generator starts.
pub const RECORD: &str = "checked.txt";

/// A file's size and modification time in nanoseconds, as the record keeps them.
pub fn stamp(path: &Path) -> Option<(u64, u128)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos()))
}

/// The record's lines: path, then the hash, size and time it was kept with.
fn recorded(folder: &Path) -> std::collections::HashMap<String, ([u8; 32], u64, u128)> {
    let text = std::fs::read_to_string(folder.join(RECORD)).unwrap_or_default();
    text.lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            match w.as_slice() {
                [sha, size, time, path] => Some((path.to_string(), (unhex(sha)?, size.parse().ok()?, time.parse().ok()?))),
                _ => None,
            }
        })
        .collect()
}

/// The entries that must be hashed before use: each whose size or time on
/// disk, or the hash the list wants, is not the record's; with the stamp
/// each had before it is hashed (taken first, so that a file changed while
/// it is read is hashed again next time).
pub fn unchecked<'a>(folder: &Path, entries: &[&'a Entry]) -> Vec<(&'a Entry, Option<(u64, u128)>)> {
    let record = recorded(folder);
    entries
        .iter()
        .map(|e| (*e, stamp(&e.at(folder))))
        .filter(|(e, now)| match (record.get(&e.path), now) {
            (Some((sha, size, time)), Some((s, t))) => *sha != e.sha256 || (*size, *time) != (*s, *t),
            _ => true,
        })
        .collect()
}

/// Add `matched` (entries found to match, each with the stamp it had
/// before it was hashed) to the record, written whole to a new file and
/// renamed over the old.
pub fn remember(folder: &Path, matched: &[(&Entry, Option<(u64, u128)>)]) -> std::io::Result<()> {
    let mut record = recorded(folder);
    for (e, stamp) in matched {
        match stamp {
            Some((size, time)) => record.insert(e.path.clone(), (e.sha256, *size, *time)),
            None => record.remove(&e.path),
        };
    }
    let mut lines: Vec<String> = record.iter().map(|(p, (sha, size, time))| format!("{} {size} {time} {p}", hex(sha))).collect();
    lines.sort();
    let tmp = folder.join(format!("{RECORD}.part"));
    std::fs::write(&tmp, lines.join("\n") + "\n")?;
    std::fs::rename(&tmp, folder.join(RECORD))
}

/// Check a runtime folder: every listed file of `pack` under it, and no DLL
/// there that the list does not name.
pub fn check_runtime(folder: &Path, pack: &Pack, counted: &AtomicU64) -> Result<(), Refused> {
    let entries: Vec<&Entry> = pack.files().collect();
    let dirs: std::collections::BTreeSet<PathBuf> = entries.iter().filter_map(|e| e.at(folder).parent().map(Path::to_path_buf)).collect();
    for dir in &dirs {
        let Ok(list) = std::fs::read_dir(dir) else { continue };
        for item in list.flatten() {
            let name = item.file_name().to_string_lossy().to_string();
            let is_dll = Path::new(&name).extension().is_some_and(|x| x.eq_ignore_ascii_case("dll"));
            if is_dll && !entries.iter().any(|e| e.at(folder) == item.path()) {
                let shown = item.path().strip_prefix(folder).map_or(name.clone(), |p| p.to_string_lossy().replace('\\', "/"));
                return Err(Refused::Unlisted(shown));
            }
        }
    }
    check_all(folder, &entries, counted, &AtomicBool::new(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(bytes: &[u8]) -> [u8; 32] {
        Sha256::digest(bytes).into()
    }

    #[test]
    fn the_built_in_manifest_reads() {
        let m = Manifest::parse(BUILT_IN).unwrap();
        for name in ["cuda", "vulkan", "model"] {
            assert!(m.pack(name).is_some_and(|p| p.disk() > 0), "the pack {name}");
        }
        // (the model's files are the engine's, at the pinned revisions)
        for f in crate::engine::FILES {
            assert!(m.pack("model").unwrap().files().any(|e| e.path == format!("models/{f}")), "{f}");
        }
        assert!(m.pack("model").unwrap().gets.iter().all(|g| g.url.starts_with("https://huggingface.co/") && g.url.contains("/resolve/") && !g.url.contains("/resolve/main/")), "weights only from pinned revisions");
        assert_eq!(Manifest::parse(&m.text()).unwrap(), m);
    }

    #[test]
    fn a_manifest_with_a_path_outside_the_folder_or_a_plain_http_download_is_refused() {
        let h = "0".repeat(64);
        assert!(Manifest::parse(&format!("pack a\nget https://x/y 1 {h}\nfile ../evil.dll 1 {h}\n")).is_err());
        assert!(Manifest::parse(&format!("pack a\nget http://x/y 1 {h}\nfile y 1 {h}\n")).is_err());
        assert!(Manifest::parse(&format!("pack a\nget https://x/y 1 {h}\nfile y 2 {h}\n")).is_err());
        assert!(Manifest::parse(&format!("pack a\nget https://x/y 1 {h}\nfile a/y 1 {h}\n")).is_ok());
    }

    /// A folder of its own under the system's temporary folder.
    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("brickloft-generator-test-{name}-{}", crate::token::hex(4)));
        std::fs::create_dir_all(d.join("runtime").join("set")).unwrap();
        d
    }

    #[test]
    fn a_tampered_file_or_an_unlisted_dll_is_refused_and_a_matching_set_passes() {
        let dir = scratch("tamper");
        let (dll, txt) = (b"MZ not really a library".to_vec(), b"licence".to_vec());
        std::fs::write(dir.join("runtime/set/ggml.dll"), &dll).unwrap();
        std::fs::write(dir.join("runtime/set/ggml.txt"), &txt).unwrap();
        let e = |p: &str, b: &[u8]| Entry { path: p.into(), size: b.len() as u64, sha256: sha(b) };
        let pack = Pack { name: "set".into(), gets: vec![Get { url: "https://example.invalid/set.zip".into(), size: 1, sha256: [0; 32], files: vec![e("runtime/set/ggml.dll", &dll), e("runtime/set/ggml.txt", &txt)] }] };
        let counted = AtomicU64::new(0);
        assert_eq!(check_runtime(&dir, &pack, &counted), Ok(()));
        assert_eq!(counted.load(Ordering::Relaxed), (dll.len() + txt.len()) as u64);
        // (one byte changed, the size the same)
        let mut tampered = dll.clone();
        tampered[3] ^= 1;
        std::fs::write(dir.join("runtime/set/ggml.dll"), &tampered).unwrap();
        assert_eq!(check_runtime(&dir, &pack, &counted), Err(Refused::WrongHash("runtime/set/ggml.dll".into())));
        std::fs::write(dir.join("runtime/set/ggml.dll"), b"short").unwrap();
        assert_eq!(check_runtime(&dir, &pack, &counted), Err(Refused::WrongSize("runtime/set/ggml.dll".into())));
        std::fs::write(dir.join("runtime/set/ggml.dll"), &dll).unwrap();
        // (a backend planted beside the listed ones, which ggml would load)
        std::fs::write(dir.join("runtime/set/ggml-cpu-evil.dll"), b"MZ").unwrap();
        assert_eq!(check_runtime(&dir, &pack, &counted), Err(Refused::Unlisted("runtime/set/ggml-cpu-evil.dll".into())));
        std::fs::remove_file(dir.join("runtime/set/ggml-cpu-evil.dll")).unwrap();
        std::fs::remove_file(dir.join("runtime/set/ggml.txt")).unwrap();
        assert_eq!(check_runtime(&dir, &pack, &counted), Err(Refused::Missing("runtime/set/ggml.txt".into())));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
