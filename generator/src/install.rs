//! The Install action: the packs the player chose (the runtime's DLLs for
//! their device, and the model's weights) downloaded from the URLs in the
//! built-in list, each download and each file installed checked against
//! its SHA-256 there ([`crate::manifest`]), with the bytes done for a
//! progress bar and a cancel.
//!
//! A file already installed and matching is not fetched again, so an
//! Install stopped part of the way (the network gone, Cancel) loses only
//! the download it was on. A download is written beside its place as
//! `.part` and renamed once it matches, so a half-written file is never
//! taken for an installed one.

use crate::manifest::{self, Entry, Get, Pack};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// Where the bytes come from: HTTPS in the program, a stand-in in the tests.
pub trait Fetch: Send + Sync {
    /// The body of `url`, which must answer 200.
    fn open(&self, url: &str) -> Result<Box<dyn Read + Send>, String>;
}

/// HTTPS with the system's TLS (see the crate's Cargo.toml for why minreq).
pub struct Https;

impl Fetch for Https {
    #[cfg(windows)]
    fn open(&self, url: &str) -> Result<Box<dyn Read + Send>, String> {
        // (minreq's timeout is for the whole body, so it is set from the largest download at a slow 50 kB/s: a stalled
        // connection is given up on then, and Cancel does not wait for it, see `Installing::cancel`)
        let largest = manifest::Manifest::built_in().packs.iter().flat_map(|p| &p.gets).map(|g| g.size).max().unwrap_or(0);
        let response = minreq::get(url).with_header("User-Agent", concat!("brickloft-generator/", env!("CARGO_PKG_VERSION"))).with_timeout(120 + largest / 50_000).with_max_redirects(10).send_lazy().map_err(|e| e.to_string())?;
        if response.status_code != 200 {
            return Err(format!("the server answered {} {}", response.status_code, response.reason_phrase));
        }
        Ok(Box::new(response))
    }

    #[cfg(not(windows))]
    fn open(&self, _: &str) -> Result<Box<dyn Read + Send>, String> {
        Err("the runtime packs are Windows builds; install by hand elsewhere (docs/generator.md)".into())
    }
}

/// Why an Install stopped, as the protocol's codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// a download could not be had: no network, or the server refused
    Network,
    /// a download or a file unpacked did not match its SHA-256
    Mismatch,
    /// the disk could not be written: full, or not allowed
    Disk,
    Cancelled,
}

impl Failure {
    pub fn code(self) -> &'static str {
        match self {
            Failure::Network => "network",
            Failure::Mismatch => "mismatch",
            Failure::Disk => "disk",
            Failure::Cancelled => "cancelled",
        }
    }
}

/// What the Install is doing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// checking the files already there
    Check,
    Download,
    /// unpacking an archive's members
    Unpack,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Check => "check",
            Phase::Download => "download",
            Phase::Unpack => "unpack",
        }
    }
}

/// An Install's state as the protocol says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running(Phase),
    Done,
    Failed(Failure),
}

/// An Install under way or ended: its state, and its bytes downloaded and
/// read (checked or unpacked) of those to do, for the bar and the ETA.
pub struct Installing {
    pub state: Mutex<State>,
    /// the file the failure was on, for the log and the editor's note
    pub failed_on: Mutex<String>,
    pub downloaded: AtomicU64,
    pub to_download: AtomicU64,
    pub read: AtomicU64,
    pub to_read: AtomicU64,
    pub cancel: AtomicBool,
    started: Instant,
    /// microseconds spent downloading, for the download's rate
    download_us: AtomicU64,
}

/// Bytes a second the processor checks or unpacks, before it is measured:
/// SHA-256 with the processor's instructions and inflate together, rounded
/// down (measured on the 5800X3D: 1.9 GB/s hashing alone).
const READ_RATE: f64 = 600e6;
/// Bytes a second a download is assumed to take before its first second.
const DOWNLOAD_RATE: f64 = 10e6;

impl Default for Installing {
    fn default() -> Self {
        Installing { state: Mutex::new(State::Running(Phase::Check)), failed_on: Mutex::new(String::new()), downloaded: AtomicU64::new(0), to_download: AtomicU64::new(0), read: AtomicU64::new(0), to_read: AtomicU64::new(0), cancel: AtomicBool::new(false), started: Instant::now(), download_us: AtomicU64::new(0) }
    }
}

impl Installing {
    pub fn state(&self) -> State {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set(&self, s: State) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = s;
    }

    /// Bytes done and of, all told.
    pub fn counts(&self) -> (u64, u64) {
        let l = |a: &AtomicU64| a.load(Ordering::Relaxed);
        (l(&self.downloaded) + l(&self.read), l(&self.to_download) + l(&self.to_read))
    }

    /// Seconds left: the bytes still to download at the rate measured so
    /// far (after a second of it), and the bytes still to read at the
    /// processor's rate.
    pub fn eta(&self) -> f64 {
        let l = |a: &AtomicU64| a.load(Ordering::Relaxed) as f64;
        let secs = l(&self.download_us) / 1e6;
        let rate = if secs >= 1.0 && l(&self.downloaded) > 0.0 { l(&self.downloaded) / secs } else { DOWNLOAD_RATE };
        ((l(&self.to_download) - l(&self.downloaded)).max(0.0) / rate + (l(&self.to_read) - l(&self.read)).max(0.0) / READ_RATE).max(0.0)
    }

    pub fn elapsed(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn fail(&self, f: Failure, on: &str) -> Failure {
        *self.failed_on.lock().unwrap_or_else(|e| e.into_inner()) = on.to_string();
        f
    }
}

/// Bytes counted into `counter` as they pass, and into `time` the
/// microseconds spent waiting for them.
struct Counted<'a, R> {
    inner: R,
    counter: &'a AtomicU64,
    time: Option<&'a AtomicU64>,
    cancel: &'a AtomicBool,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled"));
        }
        let t = Instant::now();
        let n = self.inner.read(buf)?;
        if let Some(time) = self.time {
            time.fetch_add(t.elapsed().as_micros() as u64, Ordering::Relaxed);
        }
        self.counter.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

/// A writer that hashes what it writes.
struct Hashing<W> {
    inner: W,
    hasher: sha2::Sha256,
}

impl<W: Write> Write for Hashing<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        sha2::Digest::update(&mut self.hasher, &buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn part(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

/// Write what `r` gives to `dest` by way of its `.part`, and keep it only
/// if it is `size` bytes of SHA-256 `sha`.
fn write_checked(mut r: impl Read, dest: &Path, size: u64, sha: &[u8; 32], st: &Installing, name: &str) -> Result<(), Failure> {
    let tmp = part(dest);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|_| st.fail(Failure::Disk, name))?;
    }
    let file = std::fs::File::create(&tmp).map_err(|_| st.fail(Failure::Disk, name))?;
    let mut w = Hashing { inner: std::io::BufWriter::with_capacity(1 << 20, file), hasher: sha2::Digest::new() };
    let copied = std::io::copy(&mut r, &mut w).and_then(|n| w.flush().map(|_| n));
    let outcome = match copied {
        Err(_) if st.cancel.load(Ordering::Relaxed) => Err(Failure::Cancelled),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => Err(st.fail(Failure::Mismatch, name)),
        Err(e) if matches!(e.kind(), std::io::ErrorKind::StorageFull | std::io::ErrorKind::PermissionDenied) => Err(st.fail(Failure::Disk, name)),
        Err(_) => Err(st.fail(Failure::Network, name)),
        Ok(n) if n != size || <[u8; 32]>::from(sha2::Digest::finalize(w.hasher.clone())) != *sha => Err(st.fail(Failure::Mismatch, name)),
        Ok(_) => Ok(()),
    };
    drop(w);
    if outcome.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return outcome;
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&tmp, dest).map_err(|_| st.fail(Failure::Disk, name))
}

/// Install `packs` under `folder` from `fetch`, reporting on `st`.
pub fn run(folder: &Path, packs: &[&Pack], fetch: &dyn Fetch, st: &Installing) -> Result<(), Failure> {
    let outcome = install(folder, packs, fetch, st);
    if outcome.is_ok() {
        // (every file was just checked or written through its check: kept in the record, so that the generator does
        // not hash the model's 9.9 GB again when it first loads it; see `manifest::RECORD`)
        let all: Vec<(&Entry, Option<(u64, u128)>)> = packs.iter().flat_map(|p| p.files()).map(|e| (e, manifest::stamp(&e.at(folder)))).collect();
        if let Err(e) = manifest::remember(folder, &all) {
            crate::engine::log::line("warning", &format!("install: could not write {}: {e}; the model's files will be hashed again before it is loaded", manifest::RECORD));
        }
    }
    st.set(match outcome {
        Ok(()) => State::Done,
        Err(f) => State::Failed(f),
    });
    outcome
}

fn install(folder: &Path, packs: &[&Pack], fetch: &dyn Fetch, st: &Installing) -> Result<(), Failure> {
    let gets: Vec<&Get> = packs.iter().flat_map(|p| p.gets.iter()).collect();
    // (first, which downloads are needed: those with a file missing, or not matching)
    st.set(State::Running(Phase::Check));
    let present: Vec<&Entry> = gets.iter().flat_map(|g| g.files.iter()).filter(|f| std::fs::metadata(f.at(folder)).is_ok_and(|m| m.len() == f.size)).collect();
    st.to_read.store(present.iter().map(|f| f.size).sum(), Ordering::Relaxed);
    let mut needed: Vec<&Get> = Vec::new();
    for g in &gets {
        let whole = g.files.iter().all(|f| present.contains(&f) && manifest::check(folder, f, &st.read, &st.cancel).is_ok());
        if st.cancel.load(Ordering::Relaxed) {
            return Err(Failure::Cancelled);
        }
        if !whole {
            needed.push(g);
        }
    }
    st.to_download.store(needed.iter().map(|g| g.size).sum(), Ordering::Relaxed);
    st.to_read.fetch_add(needed.iter().filter(|g| g.zip()).map(|g| g.files.iter().map(|f| f.size).sum::<u64>()).sum(), Ordering::Relaxed);
    let downloads = folder.join("downloads");
    for g in needed {
        st.set(State::Running(Phase::Download));
        let name = g.url.rsplit('/').next().unwrap_or("download").to_string();
        let body = fetch.open(&g.url).map_err(|e| {
            crate::engine::log::line("error", &format!("install: could not download {}: {e}", g.url));
            st.fail(Failure::Network, &name)
        })?;
        let counted = Counted { inner: body, counter: &st.downloaded, time: Some(&st.download_us), cancel: &st.cancel };
        if !g.zip() {
            write_checked(counted, &g.files[0].at(folder), g.size, &g.sha256, st, &name)?;
            continue;
        }
        let archive = downloads.join(&name);
        write_checked(counted, &archive, g.size, &g.sha256, st, &name)?;
        st.set(State::Running(Phase::Unpack));
        let unpacked = (|| {
            let mut file = std::fs::File::open(&archive).map_err(|_| st.fail(Failure::Disk, &name))?;
            let members = crate::zip::members(&mut file).map_err(|_| st.fail(Failure::Mismatch, &name))?;
            for f in &g.files {
                let m = members.iter().find(|m| m.name == f.name()).ok_or_else(|| st.fail(Failure::Mismatch, &f.path))?;
                let mut bytes = Vec::new();
                // (unpacked into memory, then written through the same check as a download: the largest member is
                // 675 MB, which the computer that runs the model has to spare)
                crate::zip::unpack(&mut file, m, &mut bytes).map_err(|_| st.fail(Failure::Mismatch, &f.path))?;
                let counted = Counted { inner: bytes.as_slice(), counter: &st.read, time: None, cancel: &st.cancel };
                write_checked(counted, &f.at(folder), f.size, &f.sha256, st, &f.path)?;
            }
            Ok(())
        })();
        let _ = std::fs::remove_file(&archive);
        unpacked?;
    }
    let _ = std::fs::remove_dir(&downloads);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Digest;

    /// Serves the bytes it holds for each URL, as a server would.
    struct StandIn(Vec<(String, Vec<u8>)>);

    impl Fetch for StandIn {
        fn open(&self, url: &str) -> Result<Box<dyn Read + Send>, String> {
            let body = self.0.iter().find(|(u, _)| u == url).map(|(_, b)| b.clone()).ok_or("404")?;
            Ok(Box::new(std::io::Cursor::new(body)))
        }
    }

    fn entry(path: &str, b: &[u8]) -> Entry {
        Entry { path: path.into(), size: b.len() as u64, sha256: sha2::Sha256::digest(b).into() }
    }

    fn scratch() -> PathBuf {
        let d = std::env::temp_dir().join(format!("brickloft-generator-install-{}", crate::token::hex(4)));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_pack_is_downloaded_unpacked_and_checked_and_a_tampered_download_is_refused() {
        let (dll, txt, weights) = (b"MZ the backend".to_vec(), b"the licence".to_vec(), vec![7u8; 5000]);
        let zip = crate::zip::tests::make(&[("ggml.dll", &dll), ("ggml.txt", &txt), ("sd-cli.exe", b"not taken")]);
        let runtime = Pack { name: "set".into(), gets: vec![Get { url: "https://example.invalid/set.zip".into(), size: zip.len() as u64, sha256: sha2::Sha256::digest(&zip).into(), files: vec![entry("runtime/set/ggml.dll", &dll), entry("runtime/set/ggml.txt", &txt)] }] };
        let model = Pack { name: "model".into(), gets: vec![Get { url: "https://example.invalid/w.gguf".into(), size: 5000, sha256: sha2::Sha256::digest(&weights).into(), files: vec![entry("models/w.gguf", &weights)] }] };
        let dir = scratch();
        let fetch = StandIn(vec![("https://example.invalid/set.zip".into(), zip.clone()), ("https://example.invalid/w.gguf".into(), weights.clone())]);
        let st = Installing::default();
        assert_eq!(run(&dir, &[&runtime, &model], &fetch, &st), Ok(()));
        assert_eq!(st.state(), State::Done);
        assert_eq!(std::fs::read(dir.join("runtime/set/ggml.dll")).unwrap(), dll);
        assert_eq!(std::fs::read(dir.join("models/w.gguf")).unwrap(), weights);
        assert!(!dir.join("runtime/set/sd-cli.exe").exists(), "only the listed members are taken");
        assert!(!dir.join("downloads").exists());
        let (done, of) = st.counts();
        assert_eq!((done, of), (zip.len() as u64 + 5000 + (dll.len() + txt.len()) as u64, done));
        // (installed and matching: nothing fetched again)
        let st = Installing::default();
        assert_eq!(run(&dir, &[&runtime, &model], &StandIn(vec![]), &st), Ok(()));
        assert_eq!(st.downloaded.load(Ordering::Relaxed), 0);
        // (a weights file altered on disk is fetched again; a server sending other bytes is refused and leaves nothing)
        std::fs::write(dir.join("models/w.gguf"), vec![8u8; 5000]).unwrap();
        let mut evil = weights.clone();
        evil[10] = 0;
        let st = Installing::default();
        assert_eq!(run(&dir, &[&model], &StandIn(vec![("https://example.invalid/w.gguf".into(), evil)]), &st), Err(Failure::Mismatch));
        assert_eq!(st.state(), State::Failed(Failure::Mismatch));
        assert!(!dir.join("models/w.gguf.part").exists());
        assert_eq!(run(&dir, &[&model], &fetch, &Installing::default()), Ok(()));
        assert_eq!(std::fs::read(dir.join("models/w.gguf")).unwrap(), weights);
        // (no network)
        std::fs::remove_file(dir.join("models/w.gguf")).unwrap();
        assert_eq!(run(&dir, &[&model], &StandIn(vec![]), &Installing::default()), Err(Failure::Network));
        // (cancelled)
        let st = Installing::default();
        st.cancel.store(true, Ordering::Relaxed);
        assert_eq!(run(&dir, &[&model], &fetch, &st), Err(Failure::Cancelled));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_eta_is_the_bytes_left_at_the_rates() {
        let st = Installing::default();
        st.to_download.store(100_000_000, Ordering::Relaxed);
        st.to_read.store(600_000_000, Ordering::Relaxed);
        // (before a second of downloading, the assumed 10 MB/s: 10 s, and 1 s to read)
        assert!((st.eta() - 11.0).abs() < 1e-9);
        // (50 MB in 2 s: 25 MB/s for the 50 MB left)
        st.downloaded.store(50_000_000, Ordering::Relaxed);
        st.download_us.store(2_000_000, Ordering::Relaxed);
        st.read.store(300_000_000, Ordering::Relaxed);
        assert!((st.eta() - (2.0 + 0.5)).abs() < 1e-9);
    }
}
