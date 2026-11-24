//! The real [`Backend`]: Z-Image-Turbo through stable-diffusion.cpp
//! ([`crate::sd`]), its stages and steps reported as the protocol's.

use crate::eta::Stage;
use crate::jobs::{Backend, Drawn, Event, Failure, Request};
use crate::sd::{self, Api, Model, Options};
use std::ffi::c_void;
use std::path::Path;
use std::sync::Mutex;

/// The model's files in the models folder: the diffusion model, the text
/// encoder and the VAE (docs/generator.md, "Install").
pub const FILES: [&str; 3] = ["z_image_turbo-Q6_K.gguf", "Qwen3-4B-Instruct-2507-Q8_0.gguf", "ae.safetensors"];

/// Z-Image-Turbo's steps: it was distilled to 8, with no guidance.
pub const STEPS: u64 = 8;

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

/// stable-diffusion.cpp's stage names in the protocol's: loading and
/// preparing before the steps are the load and the prompt read; anything
/// after them (loading the VAE, decoding) is the decode.
fn stage_of(name: &str, completed: i64, total: i64, relay: &mut Relay) -> Option<Event> {
    let count = |d: i64, o: i64| (d.max(0) as u64, o.max(1) as u64);
    match name {
        "sampling" => {
            relay.sampling = true;
            let (done, of) = count(completed, total);
            if total > 0 && completed >= total {
                relay.sampled = true;
            }
            Some(Event { stage: Stage::Picture, done, of })
        }
        _ if relay.sampled || relay.sampling => {
            relay.sampled = true;
            Some(Event { stage: Stage::Decode, done: 0, of: 1 })
        }
        "loading" => {
            let (done, of) = count(completed, total);
            Some(Event { stage: Stage::Load, done, of })
        }
        "preparing" => Some(Event { stage: Stage::Encode, done: 0, of: 1 }),
        _ => None,
    }
}

unsafe extern "C" fn on_progress(p: *const sd::GenerationProgress, _: *mut c_void) {
    let p = &*p;
    let name = sd::text(p.stage);
    let mut relay = RELAY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(event) = stage_of(&name, p.completed, p.total, &mut relay) {
        if let Some(report) = relay.report {
            // SAFETY: set by `draw` for its own length, on this thread
            (*report)(event);
        }
    }
}

/// The model, loaded on the first picture and kept between pictures.
pub struct Engine {
    model: Model<'static>,
    /// the device's backend name for stable-diffusion.cpp ("CPU" on the processor)
    pub kind: crate::eta::Kind,
}

impl Engine {
    /// Set up the model from `models` on the device `backend` (a ggml
    /// device name, or `None` for the first graphics card).
    pub fn new(api: &'static Api, models: &Path, backend: Option<&str>, kind: crate::eta::Kind) -> Result<Engine, String> {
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
        // picture failed; with 2 GiB it streams and draws a 1024 picture in
        // about 24 s (docs/guides/performance.md of the release).
        options.string("params_backend", "cpu")?;
        options.string("max_vram", "-2")?;
        if let Some(b) = backend {
            options.string("backend", b)?;
        }
        let model = Model::new(api, &options)?;
        // SAFETY: the callback keeps no data of its own; it reads the relay
        unsafe { model.on_progress(Some(on_progress), std::ptr::null_mut()) };
        Ok(Engine { model, kind })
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
}

impl Backend for Engine {
    fn draw(&self, request: &Request, report: &mut dyn FnMut(Event)) -> Result<Drawn, Failure> {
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
        let drawn = self.model.generate(&options);
        RELAY.lock().unwrap_or_else(|e| e.into_inner()).report = None;
        match drawn {
            Ok(p) => Ok(Drawn { width: p.width, height: p.height, rgb: p.rgb }),
            Err((status, why)) => {
                log::line("error", &format!("drawing failed: status {status}: {why}"));
                Err(match status {
                    sd::CANCELLED => Failure::Cancelled,
                    sd::OUT_OF_MEMORY => Failure::NotEnoughMemory,
                    sd::LOAD_FAILED => Failure::ModelsMissing,
                    _ => Failure::ModelFailed,
                })
            }
        }
    }

    fn cancel(&self) {
        self.model.cancel();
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
        // (the text encoder loaded and run, the diffusion model loaded, the steps, the VAE loaded and run)
        assert_eq!(seen("loading", 100, 386), Some((Stage::Load, 100, 386)));
        assert_eq!(seen("preparing", 0, 0), Some((Stage::Encode, 0, 1)));
        assert_eq!(seen("loading", 0, 452), Some((Stage::Load, 0, 452)));
        assert_eq!(seen("sampling", 0, 8), Some((Stage::Picture, 0, 8)));
        assert_eq!(seen("sampling", 8, 8), Some((Stage::Picture, 8, 8)));
        assert_eq!(seen("loading", 10, 138), Some((Stage::Decode, 0, 1)));
        assert_eq!(seen("vae_decode", 0, 0), Some((Stage::Decode, 0, 1)));
        assert_eq!(seen("something new", 0, 0), Some((Stage::Decode, 0, 1)));
    }
}
