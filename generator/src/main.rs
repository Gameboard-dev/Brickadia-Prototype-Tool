//! The picture generator: a service on this computer's loopback, port
//! 7879, that draws a picture from a prompt for the editor's Canvas
//! (docs/generator.md). The editor starts it when Generate is pressed and
//! it is not running; it stops after ten minutes without a picture, or
//! when the editor asks it to.
//!
//!   brickloft-generator [--device cuda|vulkan|cpu] [--verbose]
//!
//! `--device` sets the device rather than choosing it (`device::choose`);
//! `--verbose` writes stable-diffusion.cpp's own diagnostics to the log
//! too. Both are documented in docs/generator.md, "Launch options".

use brickloft_generator::device::{self, Choice, Facts};
use brickloft_generator::engine::{self, log, Engine};
use brickloft_generator::eta::{Kind, Times};
use brickloft_generator::http::{self, Service};
use brickloft_generator::jobs::Jobs;
use brickloft_generator::{nvml, places, sd, token};
use std::ffi::{c_char, c_int, c_void};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Where the service listens, as the editor's client has it.
const PORT: u16 = 7879;
/// Seconds without a picture before the service stops, giving back the
/// memory the model holds (about 10 GB of the computer's while loaded).
const IDLE: f64 = 600.0;

static VERBOSE: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn on_library_log(level: c_int, text: *const c_char, _: *mut c_void) {
    // (the library's levels: 0 debug, 1 verbose, 2 info, 3 warning, 4 error; only warnings and errors unless --verbose)
    if level >= 3 || VERBOSE.load(Ordering::Relaxed) {
        log::line(if level >= 4 { "error" } else if level == 3 { "warning" } else { "library" }, &sd::text(text));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut forced = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--device" => {
                forced = args.get(i + 1).cloned();
                i += 1;
            }
            "--verbose" => VERBOSE.store(true, Ordering::Relaxed),
            other => {
                eprintln!("brickloft-generator: unknown option {other:?}; the options are --device cuda|vulkan|cpu and --verbose (docs/generator.md)");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let folder = match places::folder() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("brickloft-generator: {e}");
            std::process::exit(2);
        }
    };
    let _ = std::fs::create_dir_all(&folder);
    log::to(&folder.join("generator.log"));
    log::line("info", &format!("brickloft-generator {} starting in {}", env!("CARGO_PKG_VERSION"), folder.display()));

    let token = places::token().unwrap_or_else(|e| {
        log::line("error", &format!("could not keep the token: {e}. The editor will say the generator refused it; check that {} can be written.", folder.display()));
        token::hex(16)
    });

    let (choice, api) = choose(&folder, forced.as_deref());
    log::line("info", &format!("device: {} ({}), longest side {}", choice.code(), choice.card().unwrap_or("no card"), choice.most_side()));
    let mut missing: Vec<String> = engine::FILES.iter().filter(|f| !folder.join("models").join(f).is_file()).map(|f| f.to_string()).collect();
    if choice.runtime().is_some() && api.is_none() {
        missing.push("runtime".into());
    }
    let kind = match choice {
        Choice::Cuda(_) => Kind::Cuda,
        Choice::Vulkan(..) => Kind::Vulkan,
        _ => Kind::Cpu,
    };
    let times_file = folder.join(format!("times-{}.txt", choice.code()));
    let times = std::fs::read_to_string(&times_file).ok().and_then(|t| Times::read(&t)).unwrap_or_else(|| Times::prior(kind));
    let jobs = match api {
        Some(api) if missing.is_empty() => {
            let backend = matches!(choice, Choice::Cpu(_)).then_some("CPU");
            match Engine::new(api, &folder.join("models"), backend, kind) {
                Ok(engine) => Some(Jobs::new(engine, times, engine::STEPS, Box::new(move |t: Times| { let _ = std::fs::write(&times_file, t.line()); }))),
                Err(e) => {
                    log::line("error", &format!("could not set up the model: {e}"));
                    missing.push("model".into());
                    None
                }
            }
        }
        _ => None,
    };
    if !missing.is_empty() {
        log::line("warning", &format!("not installed: {}; the editor's Install action downloads them", missing.join(", ")));
    }

    let listener = match TcpListener::bind(("127.0.0.1", PORT)) {
        Ok(l) => l,
        Err(e) => {
            log::line("error", &format!("could not listen on 127.0.0.1:{PORT}: {e}. Another generator may be running; close it, or the program holding the port."));
            std::process::exit(3);
        }
    };
    let service = Arc::new(Service { jobs, token, port: PORT, choice, missing, quit: AtomicBool::new(false) });
    let stop = Arc::new(AtomicBool::new(false));
    {
        let (service, stop) = (service.clone(), stop.clone());
        std::thread::spawn(move || http::run(service, listener, stop));
    }
    log::line("info", &format!("listening on 127.0.0.1:{PORT}"));
    // (stop when asked, or after IDLE seconds with no picture; checked each second, which costs nothing while idle)
    loop {
        std::thread::sleep(Duration::from_secs(1));
        if service.quit.load(Ordering::Relaxed) {
            log::line("info", "stopping: the editor asked");
            break;
        }
        let idle = service.jobs.as_ref().map_or(f64::INFINITY, |j| j.idle());
        if idle > IDLE {
            log::line("info", &format!("stopping: no picture for {} minutes", IDLE / 60.0));
            break;
        }
    }
    // (a moment for the last answer to go)
    std::thread::sleep(Duration::from_millis(200));
    std::process::exit(0);
}

/// The device, and the library loaded for it (`None` if its DLLs are not
/// installed or would not load).
fn choose(folder: &Path, forced: Option<&str>) -> (Choice, Option<&'static sd::Api>) {
    let runtime = folder.join("runtime");
    let cards = nvml::Nvml::open().map(|n| n.cards()).unwrap_or_default();
    let best = cards.iter().max_by_key(|c| c.total).map(|c| (c.name.clone(), c.total));
    let mut facts = Facts { nvidia: best, cuda_installed: runtime.join("cuda").join("stable-diffusion.dll").is_file(), vulkan: None, ram: device::ram() };
    let load = |set: &str| -> Option<&'static sd::Api> {
        match sd::load(&runtime.join(set)) {
            Ok(api) => {
                let api: &'static sd::Api = Box::leak(Box::new(api));
                // SAFETY: a plain function with no data
                unsafe { (api.set_log_callback)(Some(on_library_log), std::ptr::null_mut()) };
                Some(api)
            }
            Err(e) => {
                log::line("error", &format!("could not load the {set} runtime: {e}"));
                None
            }
        }
    };
    let want_cuda = match forced {
        Some("cuda") => true,
        Some("vulkan" | "cpu") => false,
        _ => device::cuda(&facts).is_some(),
    };
    if want_cuda {
        if let Some(api) = load("cuda") {
            let name = facts.nvidia.as_ref().map_or_else(|| "an NVIDIA card".to_string(), |(n, _)| n.clone());
            return (Choice::Cuda(name), Some(api));
        }
        // (the CUDA set would not load, a driver too old perhaps: the Vulkan set cannot be loaded beside it in this
        // process, as both have a ggml.dll, so the service starts again on Vulkan)
        log::line("warning", "starting again on Vulkan, as the CUDA runtime would not load");
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).args(["--device", "vulkan"]).spawn();
        }
        std::process::exit(0);
    }
    let api = load("vulkan");
    if let Some(api) = api {
        facts.vulkan = api.devices().into_iter().filter(|d| d.gpu).max_by_key(|d| d.total).map(|d| (d.description, d.total));
    }
    let choice = match forced {
        Some("cpu") => Choice::Cpu(device::Why::None),
        Some("vulkan") => facts.vulkan.as_ref().map_or_else(|| device::choose(&facts), |(n, _)| Choice::Vulkan(n.clone(), device::Why::None)),
        _ => device::choose(&facts),
    };
    (choice, api)
}
