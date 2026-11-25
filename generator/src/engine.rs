//! The real [`Backend`]: ERNIE-Image-Turbo, set up once and kept between
//! pictures, its files checked against the built-in list before it is
//! read (hashed only when they changed since they last matched), its
//! weights where the memory free allows ([`crate::layout`]), and its
//! stages and steps reported as the protocol's.
//!
//! The model itself is behind [`Runtime`]: stable-diffusion.cpp ([`Sd`])
//! in the program, a stand-in in the tests, so that what is set up when,
//! what is hashed when and what is fallen back to are tested without the
//! library or a graphics card.

use crate::eta::{Kind, Stage};
use crate::jobs::{Backend, Drawn, Event, Failure, Request};
use crate::layout::{self, Layout, Opened};
use crate::manifest::{self, Entry};
use crate::sd::{self, Api, Model, Options};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// The model's files in the models folder: the diffusion model
/// (ERNIE-Image-Turbo, Q5_K_M), the text encoder (Ministral 3 3B, Q8_0)
/// and the VAE (FLUX.2's). Q5_K_M rather than Q6_K: at 6.79 GB the larger
/// leaves too little of an 8 GB card for a step's working memory
/// (brickloft-notes/generator-research.md, "ERNIE-Image-Turbo"). Their
/// downloads and hashes are the `model` pack of `generator/manifest.txt`.
pub const FILES: [&str; 3] = ["ernie-image-turbo-Q5_K_M.gguf", "Ministral-3-3B-Instruct-2512-Q8_0.gguf", "flux2-vae.safetensors"];

/// ERNIE-Image-Turbo's steps: it was distilled to 8, with no guidance.
pub const STEPS: u64 = 8;

/// Whether every progress report of the library is written to the log
/// (`--verbose`), to see its stages as it names them.
pub static TRACE: AtomicBool = AtomicBool::new(false);

/// Whether the library said, since the picture began, that the computer's
/// memory was too short for it ("RAM graph capacity exceeded"), or the
/// card's ("out of memory" from its backend): its status code for both is
/// the general one, so its log is read.
static RAM_SHORT: AtomicBool = AtomicBool::new(false);
static CARD_SHORT: AtomicBool = AtomicBool::new(false);

/// The library's log: warnings and errors (every line with `--verbose`)
/// to the generator's log; and an error of memory too short noted for
/// the picture's failure code.
///
/// # Safety
/// Called by the library with a NUL-terminated string.
pub unsafe extern "C" fn on_library_log(level: std::ffi::c_int, text: *const std::ffi::c_char, _: *mut c_void) {
    // (the library's levels: 0 debug, 1 verbose, 2 info, 3 warning, 4 error)
    let text = sd::text(text);
    if level >= 4 {
        if text.contains("RAM") && text.contains("capacity exceeded") {
            RAM_SHORT.store(true, Ordering::Relaxed);
        } else if text.contains("out of memory") || text.contains("capacity exceeded") {
            CARD_SHORT.store(true, Ordering::Relaxed);
        }
    }
    if level >= 3 || TRACE.load(Ordering::Relaxed) {
        log::line(if level >= 4 { "error" } else if level == 3 { "warning" } else { "library" }, &text);
    }
}

/// The model as the engine uses it: set up in a layout, drawn with, and
/// asked what memory is free.
pub trait Runtime: Send + Sync + 'static {
    type Model: Send + Sync + 'static;
    /// Set up the model with its weights in `layout`: they are read on its
    /// first picture and kept until it is dropped.
    fn open(&self, layout: Layout) -> Result<Self::Model, String>;
    fn draw(&self, model: &Self::Model, request: &Request, report: &mut dyn FnMut(Event)) -> Result<Drawn, Failure>;
    /// Ask a picture being drawn to stop; from another thread.
    fn cancel(&self, model: &Self::Model);
    /// Give back the copies of weights the card holds between pictures,
    /// so that its free memory can be measured.
    fn release(&self, model: &Self::Model);
    /// The computer's memory free now, and the card's if there is one, in bytes.
    fn memory(&self) -> (u64, Option<u64>);
}

/// The model, set up on its first picture and kept between pictures.
pub struct Engine<R: Runtime> {
    runtime: R,
    pub kind: Kind,
    /// the generator's folder, under which the files are checked
    folder: PathBuf,
    /// the model's files in the built-in list
    entries: Vec<Entry>,
    /// the model as set up, and what it was set up with
    current: Mutex<Option<(Opened, Arc<R::Model>)>>,
    /// whether the current model has drawn a picture, so its weights are read
    loaded: AtomicBool,
    /// stops the check of the files, as a cancel stops a picture
    stop: AtomicBool,
    /// how many times the model was set up, and the bytes hashed, in all
    opens: AtomicU32,
    hashed: AtomicU64,
}

impl<R: Runtime> Engine<R> {
    /// The engine for `runtime`, whose model's files are `entries` under `folder`.
    pub fn new(runtime: R, folder: &Path, entries: Vec<Entry>, kind: Kind) -> Engine<R> {
        Engine { runtime, kind, folder: folder.to_path_buf(), entries, current: Mutex::new(None), loaded: AtomicBool::new(false), stop: AtomicBool::new(false), opens: AtomicU32::new(0), hashed: AtomicU64::new(0) }
    }

    /// How many times the model has been set up.
    pub fn opens(&self) -> u32 {
        self.opens.load(Ordering::Relaxed)
    }

    /// The bytes of the model's files hashed since the engine began.
    pub fn hashed(&self) -> u64 {
        self.hashed.load(Ordering::Relaxed)
    }

    /// What the model is set up with, if it is.
    pub fn opened(&self) -> Option<Opened> {
        self.current.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(o, _)| *o)
    }

    /// Check the model's files against the built-in list before the
    /// library reads them: each one's size and time against the record
    /// (cheap, before every picture, as the library reads the weights from
    /// disk again whenever it has given their memory back), and hashed in
    /// full only if they differ, reporting the bytes as the check stage.
    fn verify(&self, report: &mut dyn FnMut(Event)) -> Result<(), Failure> {
        let entries: Vec<&Entry> = self.entries.iter().collect();
        let todo = manifest::unchecked(&self.folder, &entries);
        if todo.is_empty() {
            return Ok(());
        }
        let hashing: Vec<&Entry> = todo.iter().map(|(e, _)| *e).collect();
        let of: u64 = hashing.iter().map(|e| e.size).sum();
        let counted = AtomicU64::new(0);
        let outcome = std::thread::scope(|s| {
            let checking = s.spawn(|| manifest::check_all(&self.folder, &hashing, &counted, &self.stop));
            while !checking.is_finished() {
                report(Event { stage: Stage::Check, done: counted.load(Ordering::Relaxed), of });
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            checking.join().unwrap_or(Err(manifest::Refused::Cancelled))
        });
        self.hashed.fetch_add(counted.load(Ordering::Relaxed), Ordering::Relaxed);
        match outcome {
            Ok(()) => {
                log::line("info", &format!("checked {} of the model's files ({} MB) against the built-in list", hashing.len(), of >> 20));
                if let Err(e) = manifest::remember(&self.folder, &todo) {
                    log::line("warning", &format!("could not write {}: {e}; the model's files will be hashed again before the next picture", manifest::RECORD));
                }
                Ok(())
            }
            Err(manifest::Refused::Cancelled) => Err(Failure::Cancelled),
            Err(r) => {
                log::line("error", &format!("the model was not read: {r}. Press Install in the editor's Canvas controls to download it again."));
                Err(Failure::Refused)
            }
        }
    }

    /// Set the model up in `layout`, dropping any set up before.
    fn open(&self, current: &mut Option<(Opened, Arc<R::Model>)>, layout: Layout) -> Result<Arc<R::Model>, Failure> {
        // (the old model dropped first, so that its memory is free for the new one and counted so)
        *current = None;
        let (ram, card_free) = self.runtime.memory();
        let model = Arc::new(self.runtime.open(layout).map_err(|e| {
            log::line("error", &format!("could not set up the model: {e}"));
            Failure::ModelFailed
        })?);
        let opened = Opened { layout, card_free };
        self.opens.fetch_add(1, Ordering::Relaxed);
        self.loaded.store(false, Ordering::Relaxed);
        log::line("info", &format!("model set up with its weights {} ({} MiB of memory free, the card's {}){}", layout.code(), ram >> 20, card_free.map_or("unknown".into(), |f| format!("{} MiB free", f >> 20)), opened.short().map_or(String::new(), |s| format!("; slower than it could be: {}", s.code()))));
        *current = Some((opened, model.clone()));
        Ok(model)
    }

    /// The model for the next picture: set up on the first, then kept;
    /// set up again only when it was set up short of memory and the memory
    /// has come back since.
    fn model(&self) -> Result<Arc<R::Model>, Failure> {
        let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        let degraded = match &*current {
            None => {
                let (ram, _) = self.runtime.memory();
                return self.open(&mut current, Layout::choose(ram));
            }
            Some((opened, model)) if opened.short().is_some() => {
                self.runtime.release(model);
                let (ram, card_free) = self.runtime.memory();
                layout::better(opened, ram, card_free).then(|| Layout::choose(ram.saturating_add(opened.layout.ram_need())))
            }
            Some(_) => None,
        };
        match degraded {
            Some(layout) => {
                log::line("info", "memory has come back since the model was set up short of it: setting it up again");
                self.open(&mut current, layout)
            }
            None => Ok(current.as_ref().map(|(_, m)| m.clone()).expect("set up above")),
        }
    }
}

impl<R: Runtime> Backend for Engine<R> {
    fn draw(&self, request: &Request, report: &mut dyn FnMut(Event)) -> Result<Drawn, Failure> {
        self.stop.store(false, Ordering::Relaxed);
        self.verify(report)?;
        let mut model = self.model()?;
        loop {
            match self.runtime.draw(&model, request, report) {
                Ok(d) => {
                    self.loaded.store(true, Ordering::Relaxed);
                    return Ok(d);
                }
                // (short of the computer's memory: the same picture again at once with the weights in less of it)
                Err(Failure::MemoryShort) if !self.stop.load(Ordering::Relaxed) => {
                    // (the lock let go before reporting: the report takes the jobs' lock, under which the protocol asks this engine its layout)
                    model = {
                        let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
                        let Some(next) = current.as_ref().and_then(|(o, _)| o.layout.next()) else { return Err(Failure::MemoryShort) };
                        log::line("warning", &format!("the computer's memory was too short for the model; trying again with its weights {}", next.code()));
                        self.open(&mut current, next)?
                    };
                    report(Event { stage: Stage::Load, done: 0, of: 1 });
                }
                Err(f) => return Err(f),
            }
        }
    }

    fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
        let model = self.current.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(_, m)| m.clone());
        if let Some(m) = model {
            self.runtime.cancel(&m);
        }
    }

    fn loaded(&self) -> bool {
        self.loaded.load(Ordering::Relaxed)
    }

    /// (before the model is set up, the layout it would be set up in now, for the first picture's estimate)
    fn layout(&self) -> &'static str {
        self.opened().map_or_else(|| Layout::choose(self.runtime.memory().0), |o| o.layout).code()
    }

    fn short(&self) -> Option<&'static str> {
        self.opened().and_then(|o| o.short()).map(|s| s.code())
    }
}

/// Where the reports of the picture being drawn go: set for the length of
/// one `draw`, on the worker's thread, which is the thread
/// stable-diffusion.cpp calls back on.
struct Relay {
    report: Option<*mut (dyn FnMut(Event) + 'static)>,
    /// whether the sampling steps have begun, and ended
    sampling: bool,
    sampled: bool,
}

// SAFETY: the pointer is set and read only on the worker's thread, inside `draw`
unsafe impl Send for Relay {}

static RELAY: Mutex<Relay> = Mutex::new(Relay { report: None, sampling: false, sampled: false });

/// stable-diffusion.cpp's stage names in the protocol's. Seen with
/// `--verbose` on this release (generator.log, 25 November 2026), a
/// picture reports: "loading" three times with no count (the three files
/// opened), "preparing" twice (the text encoder read from disk and the
/// prompt read), "sampling" 0 of 8 (the steps about to begin), "preparing"
/// again (the diffusion model read from disk and put in place, which on a
/// first picture is most of the 12 s before step 1 ends), "sampling" 1 to
/// 8 of 8, then "loading" and "preparing" (the VAE) and the decode. So
/// the steps are counted from the first one done, and until then the
/// picture is loading; once the last step is done, all left is the decode.
fn stage_of(name: &str, completed: i64, total: i64, relay: &mut Relay) -> Option<Event> {
    if relay.sampled || name == "vae_decode" {
        relay.sampled = true;
        return Some(Event { stage: Stage::Decode, done: 0, of: 1 });
    }
    match name {
        "sampling" if total == STEPS as i64 && completed >= 1 => {
            relay.sampling = true;
            if completed >= total {
                relay.sampled = true;
            }
            Some(Event { stage: Stage::Picture, done: completed as u64, of: total as u64 })
        }
        // (the steps about to begin, and the diffusion model read for them)
        "sampling" => {
            relay.sampling = true;
            Some(Event { stage: Stage::Load, done: 0, of: 1 })
        }
        "preparing" if relay.sampling => Some(Event { stage: Stage::Load, done: 0, of: 1 }),
        "loading" => Some(Event { stage: Stage::Load, done: completed.max(0) as u64, of: total.max(1) as u64 }),
        "preparing" => Some(Event { stage: Stage::Encode, done: 0, of: 1 }),
        _ => None,
    }
}

unsafe extern "C" fn on_progress(p: *const sd::GenerationProgress, _: *mut c_void) {
    let p = &*p;
    let name = sd::text(p.stage);
    if TRACE.load(Ordering::Relaxed) {
        log::line("library", &format!("progress: stage {name:?} detail {:?} unit {:?} pass {} {} of {}", sd::text(p.detail), sd::text(p.unit), p.sample_pass, p.completed, p.total));
    }
    let mut relay = RELAY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(event) = stage_of(&name, p.completed, p.total, &mut relay) {
        if let Some(report) = relay.report {
            // SAFETY: set by `draw` for its own length, on this thread
            (*report)(event);
        }
    }
}

/// stable-diffusion.cpp as the [`Runtime`].
pub struct Sd {
    pub api: &'static Api,
    /// the folder of the weights
    pub models: PathBuf,
    /// a ggml device name to run on, or `None` for the first graphics card
    pub backend: Option<String>,
}

impl Sd {
    fn options(&self, r: &Request) -> Result<Options<'static>, String> {
        let o = Options::image(self.api)?;
        o.string("prompt", &r.prompt)?;
        o.int("width", r.width as i64)?;
        o.int("height", r.height as i64)?;
        o.int("seed", r.seed as i64)?;
        o.int("sample.steps", STEPS as i64)?;
        o.float("sample.guidance.txt_cfg", 1.0)?;
        if let Some((old, ow, oh, keep)) = &r.extend {
            let (rgb, mask) = crate::picture::extension(old, *ow, *oh, r.width, r.height, *keep);
            o.tensor_u8("init_image", 3, r.width, r.height, &rgb)?;
            o.tensor_u8("mask_image", 1, r.width, r.height, &mask)?;
            o.float("strength", 1.0)?;
        }
        Ok(o)
    }
}

impl Runtime for Sd {
    type Model = Model<'static>;

    fn open(&self, layout: Layout) -> Result<Model<'static>, String> {
        let options = Options::context(self.api)?;
        options.string("diffusion_model_path", &self.models.join(FILES[0]).to_string_lossy())?;
        options.string("llm_path", &self.models.join(FILES[1]).to_string_lossy())?;
        options.string("vae_path", &self.models.join(FILES[2]).to_string_lossy())?;
        options.int("n_threads", std::thread::available_parallelism().map_or(4, |n| n.get()) as i64)?;
        for (key, value) in layout.options() {
            options.string(key, value)?;
        }
        if let Some(b) = &self.backend {
            options.string("backend", b)?;
        }
        let model = Model::new(self.api, &options)?;
        // SAFETY: the callback keeps no data of its own; it reads the relay
        unsafe { model.on_progress(Some(on_progress), std::ptr::null_mut()) };
        Ok(model)
    }

    fn draw(&self, model: &Model<'static>, request: &Request, report: &mut dyn FnMut(Event)) -> Result<Drawn, Failure> {
        model.reset_cancel();
        let options = self.options(request).map_err(|e| {
            log::line("error", &format!("the picture's options: {e}"));
            Failure::ModelFailed
        })?;
        report(Event { stage: Stage::Load, done: 0, of: 1 });
        {
            let mut relay = RELAY.lock().unwrap_or_else(|e| e.into_inner());
            // SAFETY: the pointer lives until it is cleared below, before `report` goes out of scope
            relay.report = Some(unsafe { std::mem::transmute::<*mut dyn FnMut(Event), *mut (dyn FnMut(Event) + 'static)>(report as *mut dyn FnMut(Event)) });
            (relay.sampling, relay.sampled) = (false, false);
        }
        RAM_SHORT.store(false, Ordering::Relaxed);
        CARD_SHORT.store(false, Ordering::Relaxed);
        let drawn = model.generate(&options);
        RELAY.lock().unwrap_or_else(|e| e.into_inner()).report = None;
        match drawn {
            Ok(p) => Ok(Drawn { width: p.width, height: p.height, rgb: p.rgb }),
            Err((status, why)) => {
                log::line("error", &format!("drawing failed: status {status}: {why}"));
                Err(match status {
                    sd::CANCELLED => Failure::Cancelled,
                    sd::LOAD_FAILED => Failure::ModelsMissing,
                    _ if RAM_SHORT.load(Ordering::Relaxed) => Failure::MemoryShort,
                    _ if status == sd::OUT_OF_MEMORY || CARD_SHORT.load(Ordering::Relaxed) => Failure::NotEnoughMemory,
                    _ => Failure::ModelFailed,
                })
            }
        }
    }

    fn cancel(&self, model: &Model<'static>) {
        model.cancel();
    }

    fn release(&self, model: &Model<'static>) {
        if let Err(e) = model.release_staging() {
            log::line("warning", &e);
        }
    }

    fn memory(&self) -> (u64, Option<u64>) {
        let card = if self.backend.as_deref() == Some("CPU") { None } else { self.api.devices().into_iter().find(|d| d.gpu).map(|d| d.free) };
        (crate::device::ram_available(), card)
    }
}

/// The service's log (`generator.log` in its folder): one event a line,
/// with its level.
pub mod log {
    use std::io::Write;
    use std::sync::Mutex;

    static FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);

    /// Write the log to `path` from now on, starting it afresh.
    pub fn to(path: &std::path::Path) {
        *FILE.lock().unwrap_or_else(|e| e.into_inner()) = std::fs::File::create(path).ok();
    }

    pub fn line(level: &str, text: &str) {
        let line = format!("{level}: {}", text.trim_end());
        if let Some(f) = FILE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = writeln!(f, "{line}");
        }
        eprintln!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Digest;

    #[test]
    fn the_librarys_stages_become_the_protocols_in_order() {
        let mut relay = Relay { report: None, sampling: false, sampled: false };
        let mut seen = |name: &str, d: i64, t: i64| stage_of(name, d, t, &mut relay).map(|e| (e.stage, e.done, e.of));
        // (the order seen from this release: the files opened, the text encoder read and run, the steps about to
        // begin, the diffusion model read, the steps, the VAE read and run)
        assert_eq!(seen("loading", 0, 0), Some((Stage::Load, 0, 1)));
        assert_eq!(seen("preparing", 0, 0), Some((Stage::Encode, 0, 1)));
        assert_eq!(seen("sampling", 0, 8), Some((Stage::Load, 0, 1)));
        assert_eq!(seen("preparing", 0, 0), Some((Stage::Load, 0, 1)));
        assert_eq!(seen("sampling", 1, 8), Some((Stage::Picture, 1, 8)));
        assert_eq!(seen("sampling", 8, 8), Some((Stage::Picture, 8, 8)));
        assert_eq!(seen("loading", 0, 0), Some((Stage::Decode, 0, 1)));
        assert_eq!(seen("preparing", 0, 0), Some((Stage::Decode, 0, 1)));
        assert_eq!(seen("vae_decode", 0, 0), Some((Stage::Decode, 0, 1)));
        assert_eq!(seen("something new", 0, 0), Some((Stage::Decode, 0, 1)));
    }

    const GIB: u64 = 1 << 30;

    /// A stand-in for the library: counts the models set up, takes the
    /// memory free from the test (less what the model set up last holds,
    /// as the computer's own count would be), and fails a picture for want
    /// of memory while the layout is one the test says is too large.
    struct Fake {
        ram: AtomicU64,
        holding: Mutex<Option<Layout>>,
        card: AtomicU64,
        /// the layouts that fail for want of memory
        too_large: Mutex<Vec<Layout>>,
        released: AtomicU32,
    }

    impl Runtime for Fake {
        type Model = Layout;
        fn open(&self, layout: Layout) -> Result<Layout, String> {
            *self.holding.lock().unwrap() = Some(layout);
            Ok(layout)
        }
        fn draw(&self, model: &Layout, r: &Request, report: &mut dyn FnMut(Event)) -> Result<Drawn, Failure> {
            report(Event { stage: Stage::Load, done: 0, of: 1 });
            if self.too_large.lock().unwrap().contains(model) {
                return Err(Failure::MemoryShort);
            }
            report(Event { stage: Stage::Picture, done: 8, of: 8 });
            Ok(Drawn { width: r.width, height: r.height, rgb: vec![0; (r.width * r.height * 3) as usize] })
        }
        fn cancel(&self, _: &Layout) {}
        fn release(&self, _: &Layout) {
            self.released.fetch_add(1, Ordering::Relaxed);
        }
        fn memory(&self) -> (u64, Option<u64>) {
            let held = self.holding.lock().unwrap().map_or(0, |l| l.ram_need() - Layout::Disk.ram_need());
            (self.ram.load(Ordering::Relaxed).saturating_sub(held), Some(self.card.load(Ordering::Relaxed)))
        }
    }

    /// An engine on [`Fake`] with `ram` and `card` free, over a model of two
    /// small files in a folder of its own.
    fn engine(name: &str, ram: u64, card: u64) -> Engine<Fake> {
        let folder = std::env::temp_dir().join(format!("brickloft-generator-engine-{name}-{}", crate::token::hex(4)));
        std::fs::create_dir_all(folder.join("models")).unwrap();
        let entries = [("models/a.gguf", b"diffusion".as_slice()), ("models/b.gguf", b"text encoder".as_slice())]
            .iter()
            .map(|(p, bytes)| {
                std::fs::write(folder.join(p), bytes).unwrap();
                Entry { path: p.to_string(), size: bytes.len() as u64, sha256: sha2::Sha256::digest(bytes).into() }
            })
            .collect();
        let fake = Fake { ram: AtomicU64::new(ram), holding: Mutex::new(None), card: AtomicU64::new(card), too_large: Mutex::new(Vec::new()), released: AtomicU32::new(0) };
        Engine::new(fake, &folder, entries, Kind::Cuda)
    }

    fn ask() -> Request {
        Request { prompt: "a rose".into(), seed: 1, width: 64, height: 64, extend: None }
    }

    #[test]
    fn the_model_is_set_up_once_and_its_files_hashed_once_across_several_pictures() {
        let e = engine("once", 20 * GIB, 7 * GIB);
        let mut stages = Vec::new();
        for _ in 0..4 {
            assert!(e.draw(&ask(), &mut |ev| stages.push(ev.stage)).is_ok());
        }
        assert_eq!(e.opens(), 1, "set up once");
        assert_eq!(e.hashed(), ("diffusion".len() + "text encoder".len()) as u64, "hashed once");
        assert_eq!(stages.iter().filter(|s| **s == Stage::Check).count() >= 1, true);
        assert_eq!(e.layout(), "memory");
        assert_eq!(e.short(), None);
        // (a second engine, as after the generator starts again, trusts the record: nothing hashed)
        let again = Engine::new(Fake { ram: AtomicU64::new(20 * GIB), holding: Mutex::new(None), card: AtomicU64::new(7 * GIB), too_large: Mutex::new(Vec::new()), released: AtomicU32::new(0) }, &e.folder, e.entries.clone(), Kind::Cuda);
        assert!(again.draw(&ask(), &mut |_| {}).is_ok());
        assert_eq!(again.hashed(), 0);
    }

    #[test]
    fn a_file_changed_since_it_was_checked_is_hashed_again_and_refused_if_it_no_longer_matches() {
        let e = engine("changed", 20 * GIB, 7 * GIB);
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        let first = e.hashed();
        // (the same size, one letter changed: its time moves, so it is hashed, and refused)
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(e.folder.join("models/a.gguf"), b"diffusioN").unwrap();
        assert_eq!(e.draw(&ask(), &mut |_| {}).err(), Some(Failure::Refused));
        assert_eq!(e.hashed(), first + "diffusion".len() as u64, "only the changed file");
        // (put back: hashed once more, then trusted again)
        std::fs::write(e.folder.join("models/a.gguf"), b"diffusion").unwrap();
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        let after = e.hashed();
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        assert_eq!(e.hashed(), after);
    }

    #[test]
    fn short_of_memory_the_weights_move_to_a_smaller_layout_and_back_once_it_is_free() {
        // (8 GiB free: the text encoder read from disk for each picture from the start)
        let e = engine("short", 8 * GIB, 7 * GIB);
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        assert_eq!((e.layout(), e.short()), ("lean", Some("memory_short")));
        // (a picture that fails for want of memory in the lean layout is drawn at once from disk, not failed)
        e.runtime.too_large.lock().unwrap().push(Layout::Lean);
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        assert_eq!(e.layout(), "disk");
        assert_eq!(e.opens(), 2);
        // (memory free again: set up once more in the full layout, its idle copies on the card released to measure)
        e.runtime.ram.store(20 * GIB, Ordering::Relaxed);
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        assert_eq!((e.layout(), e.short(), e.opens()), ("memory", None, 3));
        assert!(e.runtime.released.load(Ordering::Relaxed) >= 1);
        // (and kept there)
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        assert_eq!(e.opens(), 3);
        // (with every layout too large, the failure is the picture's, for the editor's note)
        *e.runtime.too_large.lock().unwrap() = vec![Layout::Memory, Layout::Lean, Layout::Disk];
        assert_eq!(e.draw(&ask(), &mut |_| {}).err(), Some(Failure::MemoryShort));
    }

    #[test]
    fn another_program_holding_the_cards_memory_is_said_and_the_model_set_up_again_once_it_has_gone() {
        let e = engine("card", 20 * GIB, 3 * GIB);
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        assert_eq!((e.layout(), e.short()), ("memory", Some("card_busy")));
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        assert_eq!(e.opens(), 1, "still busy: kept as it is");
        e.runtime.card.store(7 * GIB, Ordering::Relaxed);
        assert!(e.draw(&ask(), &mut |_| {}).is_ok());
        assert_eq!((e.short(), e.opens()), (None, 2));
    }
}
