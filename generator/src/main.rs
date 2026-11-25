//! The picture generator: a service on this computer's loopback, port
//! 7879, that draws a picture from a prompt for the editor's Canvas
//! (docs/generator.md). The editor starts it when Generate or Install is
//! pressed and it is not running; it stops after ten minutes without a
//! picture, or when the editor asks it to.
//!
//!   brickloft-generator [--device cuda|vulkan|cpu] [--port N] [--verbose]
//!
//! `--device` sets the device rather than choosing it (`device::choose`);
//! `--port` listens on another port of the loopback (the editor passes its
//! own `--generator-port`); `--verbose` writes stable-diffusion.cpp's own
//! diagnostics and every progress report to the log too. All are
//! documented in docs/generator.md, "Launch options".

use brickloft_generator::device::{self, Choice, Facts};
use brickloft_generator::engine::{self, log, Engine};
use brickloft_generator::eta::{Kind, Times};
use brickloft_generator::http::{self, Installer, Service};
use brickloft_generator::jobs::Jobs;
use brickloft_generator::manifest::Manifest;
use brickloft_generator::{install, nvml, places, probe, sd, token};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Where the service listens unless `--port` says otherwise, as the
/// editor's client has it.
const PORT: u16 = 7879;
/// Seconds without a picture before the service stops, giving back the
/// memory the model holds (about 10 GB of the computer's while loaded).
const IDLE: f64 = 600.0;

fn usage(what: &str) -> ! {
    eprintln!("brickloft-generator: {what}; the options are --device cuda|vulkan|cpu, --port N and --verbose (docs/generator.md)");
    std::process::exit(2);
}

fn main() {
    // (before any DLL is loaded, by this program or a library it loads: see `sd::harden_dll_search`)
    if let Err(e) = sd::harden_dll_search() {
        eprintln!("brickloft-generator: {e}");
        std::process::exit(2);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut forced, mut port) = (None, PORT);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--device" => {
                forced = Some(args.get(i + 1).filter(|d| ["cuda", "vulkan", "cpu"].contains(&d.as_str())).cloned().unwrap_or_else(|| usage("--device takes cuda, vulkan or cpu")));
                i += 1;
            }
            "--port" => {
                port = args.get(i + 1).and_then(|p| p.parse().ok()).filter(|p| *p > 0).unwrap_or_else(|| usage("--port takes a port number from 1 to 65535"));
                i += 1;
            }
            "--verbose" => engine::TRACE.store(true, Ordering::Relaxed),
            other => usage(&format!("unknown option {other:?}")),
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

    let manifest = Manifest::built_in();
    let cards = nvml::Nvml::open().map(|n| n.cards()).unwrap_or_default();
    let facts = Facts {
        nvidia: cards.iter().max_by_key(|c| c.total).map(|c| (c.name.clone(), c.total)),
        cuda_installed: manifest.pack("cuda").is_some_and(|p| p.present(&folder)),
        vulkan: probe::vulkan_card(),
        ram: device::ram(),
    };
    log::line("info", &format!("this computer: NVIDIA card {:?}, Vulkan card {:?}, {} MiB of memory, CUDA runtime installed: {}", facts.nvidia, facts.vulkan, facts.ram >> 20, facts.cuda_installed));
    let choice = match forced.as_deref() {
        Some("cpu") => Choice::Cpu(device::Why::None),
        Some("vulkan") => facts.vulkan.as_ref().map_or_else(|| device::choose(&facts), |(n, _)| Choice::Vulkan(n.clone(), device::Why::None)),
        Some("cuda") => facts.nvidia.as_ref().map_or_else(|| device::choose(&facts), |(n, _)| Choice::Cuda(n.clone())),
        _ => device::choose(&facts),
    };
    log::line("info", &format!("device: {} ({}), longest side {}", choice.code(), choice.card().unwrap_or("no card"), choice.most_side()));

    let (api, mut missing, refused) = load_runtime(&folder, manifest, &choice, port);
    if !manifest.pack("model").is_some_and(|p| p.present(&folder)) {
        missing.push("model".into());
    }
    let kind = match choice {
        Choice::Cuda(_) => Kind::Cuda,
        Choice::Vulkan(..) => Kind::Vulkan,
        _ => Kind::Cpu,
    };
    let times_file = folder.join(format!("times-{}.txt", choice.code()));
    let times = std::fs::read_to_string(&times_file).ok().and_then(|t| Times::read(&t)).unwrap_or_else(|| Times::prior(kind));
    let side_mp = (choice.most_side() as f64).powi(2) / 1e6;
    // (`before` runs to the end of the first step: see `eta::left`)
    let seconds = times.before + (engine::STEPS - 1) as f64 * times.step_per_mp * side_mp + times.decode_per_mp * side_mp;
    let jobs = match api {
        Some(api) if missing.is_empty() => {
            let backend = matches!(choice, Choice::Cpu(_)).then_some("CPU");
            match Engine::new(api, &folder, backend, kind) {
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

    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            log::line("error", &format!("could not listen on 127.0.0.1:{port}: {e}. Another generator may be running; close it, or the program holding the port."));
            std::process::exit(3);
        }
    };
    let installer = Installer { folder: folder.clone(), manifest: manifest.clone(), fetch: Arc::new(install::Https), offer: device::offer(&facts), current: Mutex::new(None) };
    let service = Arc::new(Service { jobs, token, port, choice, missing, refused, ram: facts.ram, seconds, installer, quit: AtomicBool::new(false) });
    let stop = Arc::new(AtomicBool::new(false));
    {
        let (service, stop) = (service.clone(), stop.clone());
        std::thread::spawn(move || http::run(service, listener, stop));
    }
    log::line("info", &format!("listening on 127.0.0.1:{port}"));
    // (stop when asked, or after IDLE seconds with no picture and no Install; checked each second, which costs nothing while idle)
    let mut idle_since = std::time::Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        if service.quit.load(Ordering::Relaxed) {
            log::line("info", "stopping: the editor asked");
            break;
        }
        let installing = service.installer.current.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|i| matches!(i.state(), install::State::Running(_)));
        let idle = match &service.jobs {
            Some(j) if !installing => j.idle(),
            _ if installing => 0.0,
            _ => idle_since.elapsed().as_secs_f64(),
        };
        if installing {
            idle_since = std::time::Instant::now();
        }
        if idle > IDLE {
            log::line("info", &format!("stopping: no picture for {} minutes", IDLE / 60.0));
            break;
        }
    }
    // (a moment for the last answer to go)
    std::thread::sleep(Duration::from_millis(200));
    std::process::exit(0);
}

/// The runtime for the device, checked and loaded: the library (`None` if
/// it is not installed, failed its check, or would not load), what is
/// missing, and the file refused if one was.
fn load_runtime(folder: &Path, manifest: &Manifest, choice: &Choice, port: u16) -> (Option<&'static sd::Api>, Vec<String>, Option<String>) {
    let Some(pack) = choice.runtime().and_then(|set| manifest.pack(set)) else { return (None, Vec::new(), None) };
    if !pack.present(folder) {
        return (None, vec!["runtime".into()], None);
    }
    match sd::load(folder, pack) {
        Ok(api) => {
            let api: &'static sd::Api = Box::leak(Box::new(api));
            // SAFETY: a plain function with no data
            unsafe { (api.set_log_callback)(Some(engine::on_library_log), std::ptr::null_mut()) };
            for d in api.devices() {
                log::line("info", &format!("ggml device {}: {}, {} of {} MiB free", d.name, d.description, d.free >> 20, d.total >> 20));
            }
            (Some(api), Vec::new(), None)
        }
        Err(sd::NotLoaded::Refused(r)) => {
            log::line("error", &format!("the {} runtime was not loaded: {r}. Press Install in the editor's Canvas controls to download it again.", pack.name));
            (None, vec!["runtime".into()], Some(r.file().to_string()))
        }
        Err(sd::NotLoaded::Failed(e)) if matches!(choice, Choice::Cuda(_)) => {
            // (the CUDA set would not load, a driver too old perhaps: the Vulkan set cannot be loaded beside it in this
            // process, as both have a ggml.dll, so the service starts again on Vulkan)
            log::line("warning", &format!("starting again on Vulkan, as the CUDA runtime would not load: {e}"));
            if let Ok(exe) = std::env::current_exe() {
                let mut again = std::process::Command::new(exe);
                again.args(["--device", "vulkan", "--port", &port.to_string()]);
                if engine::TRACE.load(Ordering::Relaxed) {
                    again.arg("--verbose");
                }
                let _ = again.spawn();
            }
            std::process::exit(0);
        }
        Err(sd::NotLoaded::Failed(e)) => {
            log::line("error", &format!("could not load the {} runtime: {e}", pack.name));
            (None, vec!["runtime".into()], None)
        }
    }
}
