//! The real [`Backend`]: ERNIE-Image-Turbo through stable-diffusion.cpp
//! ([`crate::sd`]), its files checked against the built-in list before it
//! is first read, and its stages and steps reported as the protocol's.

use crate::eta::Stage;
use crate::jobs::{Backend, Drawn, Event, Failure, Request};
use crate::sd::{self, Api, Model, Options};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// The model's files in the models folder: the diffusion model
/// (ERNIE-Image-Turbo, Q5_K_M), the text encoder (Ministral 3 3B, Q8_0)
/// and the VAE (FLUX.2's). Q5_K_M rather than Q6_K: at 6.79 GB the larger
/// leaves too little of an 8 GB card for a step's working memory
/// (brickloft-notes/generator-research.md, "ERNIE-Image-Turbo"). Their
/// downloads and hashes are the `model` pack of `generator/manifest.txt`.
pub const FILES: [&str; 3] = ["ernie-image-turbo-Q5_K_M.gguf", "Ministral-3-3B-Instruct-2512-Q8_0.gguf", "flux2-vae.safetensors"];

/// The weights' budget in the computer's memory, GiB (see `Engine::new`).
pub const MAX_RAM_GIB: &str = "12";

/// ERNIE-Image-Turbo's steps: it was distilled to 8, with no guidance.
pub const STEPS: u64 = 8;

/// Whether every progress report of the library is written to the log
/// (`--verbose`), to see its stages as it names them.
pub static TRACE: AtomicBool = AtomicBool::new(false);

/// Whether the library said, since the picture began, that the computer's
/// memory was too short for it ("RAM graph capacity exceeded"): its
/// status code for that is the general one, so its log is read.
static MEMORY_SHORT: AtomicBool = AtomicBool::new(false);

/// The library's log: warnings and errors (every line with `--verbose`)
/// to the generator's log; and an error of memory too short noted for
/// the picture's failure code.
///
/// # Safety
/// Called by the library with a NUL-terminated string.
pub unsafe extern "C" fn on_library_log(level: std::ffi::c_int, text: *const std::ffi::c_char, _: *mut c_void) {
    // (the library's levels: 0 debug, 1 verbose, 2 info, 3 warning, 4 error)
    let text = sd::text(text);
    if level >= 4 && (text.contains("capacity exceeded") || text.contains("out of memory")) {
        MEMORY_SHORT.store(true, Ordering::Relaxed);
    }
    if level >= 3 || TRACE.load(Ordering::Relaxed) {
        log::line(if level >= 4 { "error" } else if level == 3 { "warning" } else { "library" }, &text);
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

/// The model, set up at start, read from disk on the first picture and
/// kept in memory between pictures.
pub struct Engine {
    model: Model<'static>,
    pub kind: crate::eta::Kind,
    /// the generator's folder, whose `models/` the files are checked in
    folder: PathBuf,
    /// whether the model has been read, so its files need no check again
    loaded: AtomicBool,
    /// stops the check of the files, as `sd_cancel_generation` stops a picture
    stop_check: AtomicBool,
}

impl Engine {
    /// Set up the model from the folder's `models/` on the device
    /// `backend` (a ggml device name, or `None` for the first graphics card).
    pub fn new(api: &'static Api, folder: &Path, backend: Option<&str>, kind: crate::eta::Kind) -> Result<Engine, String> {
        let models = folder.join("models");
        let options = Options::context(api)?;
        options.string("diffusion_model_path", &models.join(FILES[0]).to_string_lossy())?;
        options.string("llm_path", &models.join(FILES[1]).to_string_lossy())?;
        options.string("vae_path", &models.join(FILES[2]).to_string_lossy())?;
        options.int("n_threads", std::thread::available_parallelism().map_or(4, |n| n.get()) as i64)?;
        // The weights stay in the computer's memory and go to the card a
        // segment at a time, with 2 GiB of the card's memory free at start
        // held back. Measured on the RTX 4060 Ti: with the release's own
        // advice of 1 GiB, or none, the library planned the whole model on
        // the card when the desktop held little of it, then found the CUDA
        // runtime's own share left too little for the workspace, and every
        // picture failed; with 2 GiB it streams and draws a 1024 picture of
        // ERNIE-Image-Turbo in about 25 s (docs/guides/performance.md of
        // the release; brickloft-notes/gen99/bakeoff).
        options.string("params_backend", "cpu")?;
        options.string("max_vram", "-2")?;
        // The weights' own budget in the computer's memory, set rather than
        // left to the library, which otherwise takes the memory free at the
        // moment: measured here with 4 to 10 GB free of 32 (the editor, a
        // compiler, a browser), it found "0 bytes available" for the text
        // encoder's working memory or the diffusion model's first segment
        // and every picture failed, twice in a row with the retry (the
        // bake-off's 2 failures in 40 were this too). The weights are 9.24
        // GiB; 12 leaves their working memory room, and Windows pages out
        // what other programs hold rather than refuse. The processor's
        // fallback asks for 15 GiB of memory for this reason
        // (`device::RAM_LEAST`).
        options.string("max_ram", MAX_RAM_GIB)?;
        if let Some(b) = backend {
            options.string("backend", b)?;
        }
        let model = Model::new(api, &options)?;
        // SAFETY: the callback keeps no data of its own; it reads the relay
        unsafe { model.on_progress(Some(on_progress), std::ptr::null_mut()) };
        Ok(Engine { model, kind, folder: folder.to_path_buf(), loaded: AtomicBool::new(false), stop_check: AtomicBool::new(false) })
    }

    fn options(&self, r: &Request) -> Result<Options<'static>, String> {
        let o = Options::image(self.model.api)?;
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

    /// Check the model's files against the built-in list, reporting the
    /// bytes read as the check stage; on a thread of its own, so that the
    /// bytes are reported as they go.
    fn check(&self, report: &mut dyn FnMut(Event)) -> Result<(), Failure> {
        let pack = crate::manifest::Manifest::built_in().pack("model").ok_or(Failure::ModelsMissing)?;
        let entries: Vec<&crate::manifest::Entry> = pack.files().collect();
        let of: u64 = entries.iter().map(|e| e.size).sum();
        let counted = AtomicU64::new(0);
        self.stop_check.store(false, Ordering::Relaxed);
        let outcome = std::thread::scope(|s| {
            let checking = s.spawn(|| crate::manifest::check_all(&self.folder, &entries, &counted, &self.stop_check));
            while !checking.is_finished() {
                report(Event { stage: Stage::Check, done: counted.load(Ordering::Relaxed), of });
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            checking.join().unwrap_or(Err(crate::manifest::Refused::Cancelled))
        });
        match outcome {
            Ok(()) => Ok(()),
            Err(crate::manifest::Refused::Cancelled) => Err(Failure::Cancelled),
            Err(r) => {
                log::line("error", &format!("the model was not read: {r}. Press Install in the editor's Canvas controls to download it again."));
                Err(Failure::Refused)
            }
        }
    }
}

impl Backend for Engine {
    fn draw(&self, request: &Request, report: &mut dyn FnMut(Event)) -> Result<Drawn, Failure> {
        // (the files checked just before the library first reads them, so a file changed since the install is never read)
        if !self.loaded.load(Ordering::Relaxed) {
            self.check(report)?;
        }
        self.model.reset_cancel();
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
        MEMORY_SHORT.store(false, Ordering::Relaxed);
        let drawn = self.model.generate(&options);
        RELAY.lock().unwrap_or_else(|e| e.into_inner()).report = None;
        match drawn {
            Ok(p) => {
                self.loaded.store(true, Ordering::Relaxed);
                Ok(Drawn { width: p.width, height: p.height, rgb: p.rgb })
            }
            Err((status, why)) => {
                log::line("error", &format!("drawing failed: status {status}: {why}"));
                Err(match status {
                    sd::CANCELLED => Failure::Cancelled,
                    sd::OUT_OF_MEMORY => Failure::NotEnoughMemory,
                    sd::LOAD_FAILED => Failure::ModelsMissing,
                    _ if MEMORY_SHORT.load(Ordering::Relaxed) => Failure::MemoryShort,
                    _ => Failure::ModelFailed,
                })
            }
        }
    }

    fn cancel(&self) {
        self.stop_check.store(true, Ordering::Relaxed);
        self.model.cancel();
    }

    fn loaded(&self) -> bool {
        self.loaded.load(Ordering::Relaxed)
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
}
