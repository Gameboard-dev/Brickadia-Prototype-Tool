//! The bake-off: the same Canvas prompts through two models, timed, with
//! the card's peak memory, to choose the generator's default model
//! (brickloft-notes/generator-research.md, "One alternative should be
//! tested").
//!
//!   cargo run --release -p brickloft-generator --example bakeoff -- RUNTIME MODELS OUT MODEL SIZES [FIRST..LAST] [BACKEND]
//!
//! RUNTIME is a set of stable-diffusion.cpp's DLLs as the generator's
//! built-in list names it (`cuda` or `vulkan`), under the generator's
//! folder and checked against the list before it is loaded, MODELS the
//! folder of weights, MODEL `z` (Z-Image-Turbo) or `ernie`
//! (ERNIE-Image-Turbo), SIZES the sides in pixels, comma-separated (each a
//! square picture), FIRST..LAST the prompts to run (1-based, all by
//! default), BACKEND a device name from the list printed at start (the
//! first graphics card by default). Each picture is written to
//! `OUT/MODEL/SIZE/NN.png` and a line of its timings to
//! `OUT/timings.csv`; the library's log goes to `OUT/MODEL-log.txt`.
//!
//! Every prompt is wrapped as the editor wraps it for a round Canvas 100
//! microbricks across (`full_prompt`), so the pictures are the ones the
//! editor would get.

use brickloft_core::canvas::picture::{full_prompt, Shape};
use brickloft_generator::nvml::Nvml;
use brickloft_generator::sd::{self, Model, Options};
use std::ffi::{c_char, c_int, c_void};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The subjects: varied, as the Canvas will be asked for.
pub const SUBJECTS: [&str; 20] = [
    "a peacock with its tail spread",
    "a red rose with leaves",
    "a sailing ship on waves",
    "a castle on a hill",
    "a landscape of hills, a lake and mountains under a sky",
    "a portrait of a woman's face",
    "a heraldic emblem of a lion on a shield",
    "a geometric pattern of interlocking stars",
    "a tree of life, its roots and branches spreading in a circle",
    "two songbirds on a flowering branch",
    "a lotus flower on a pond",
    "a dragon",
    "a sunflower",
    "an owl",
    "a lighthouse by the sea at sunset",
    "a koi fish among water lilies",
    "a compass rose",
    "a fox",
    "a mandala",
    "a hot air balloon over fields",
];

/// The seed of every picture, so the two models start from the same noise
/// where their latents match.
const SEED: i64 = 7;

/// What the callbacks record of the picture being made.
#[derive(Default)]
struct Run {
    started: Option<Instant>,
    /// each stage's name and when it was first reported
    stages: Vec<(String, Instant)>,
    /// when each sampling step was reported done
    steps: Vec<Instant>,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);
static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

unsafe extern "C" fn on_log(level: c_int, text: *const c_char, _: *mut c_void) {
    if let Some(f) = LOG.lock().unwrap().as_mut() {
        let _ = write!(f, "[{level}] {}", sd::text(text));
    }
}

unsafe extern "C" fn on_progress(p: *const sd::GenerationProgress, _: *mut c_void) {
    let p = &*p;
    let stage = sd::text(p.stage);
    let now = Instant::now();
    if let Some(run) = RUN.lock().unwrap().as_mut() {
        if run.stages.last().map(|s| &s.0) != Some(&stage) {
            run.stages.push((stage.clone(), now));
        }
        if stage == "sampling" && p.completed > 0 && p.completed as usize > run.steps.len() {
            run.steps.push(now);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [runtime, models, out, which, sizes] = [0, 1, 2, 3, 4].map(|i| args.get(i).cloned().expect("RUNTIME MODELS OUT MODEL SIZES [FIRST..LAST] [BACKEND]"));
    let (first, last) = args.get(5).and_then(|r| r.split_once("..")).map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())).unwrap_or((1, SUBJECTS.len()));
    let backend = args.get(6).cloned();
    let sizes: Vec<u32> = sizes.split(',').map(|s| s.parse().unwrap()).collect();
    let (models, out) = (Path::new(&models), Path::new(&out));
    std::fs::create_dir_all(out).unwrap();
    // (for the contact sheet: the editor's example `generator_sheet`)
    std::fs::write(out.join("prompts.txt"), SUBJECTS.join("\n") + "\n").unwrap();
    *LOG.lock().unwrap() = Some(std::fs::File::create(out.join(format!("{which}-log.txt"))).unwrap());

    // (RUNTIME is a set of the built-in list, checked and loaded from the generator's folder as the service does)
    sd::harden_dll_search().unwrap();
    let folder = brickloft_generator::places::folder().unwrap();
    let pack = brickloft_generator::manifest::Manifest::built_in().pack(&runtime).unwrap_or_else(|| panic!("no runtime set {runtime}: cuda or vulkan"));
    let api = sd::load(&folder, pack).unwrap_or_else(|e| panic!("{e}"));
    // SAFETY: a plain function with no data
    unsafe { (api.set_log_callback)(Some(on_log), std::ptr::null_mut()) };
    println!("stable-diffusion.cpp {}", sd::text(unsafe { (api.version)() }));
    for d in api.devices() {
        println!("device {}: {} ({}), {} of {} MiB free", d.name, d.description, if d.gpu { "graphics card" } else { "processor" }, d.free >> 20, d.total >> 20);
    }

    // (the card's memory in use, polled every 20 ms on a thread of its own, its highest kept since the last reset)
    let nvml = Nvml::open();
    let baseline = nvml.as_ref().and_then(|n| n.used(0)).unwrap_or(0);
    let peak = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let poller = {
        let (peak, stop) = (peak.clone(), stop.clone());
        std::thread::spawn(move || {
            let Some(nvml) = Nvml::open() else { return };
            while !stop.load(Ordering::Relaxed) {
                if let Some(u) = nvml.used(0) {
                    peak.fetch_max(u, Ordering::Relaxed);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };
    println!("card memory in use before: {} MiB", baseline >> 20);

    let options = Options::context(&api).unwrap();
    let (dit, llm, vae) = match which.as_str() {
        "z" => ("z_image_turbo-Q6_K.gguf", "Qwen3-4B-Instruct-2507-Q8_0.gguf", "ae.safetensors"),
        "ernie" => ("ernie-image-turbo-Q5_K_M.gguf", "Ministral-3-3B-Instruct-2512-Q8_0.gguf", "flux2-vae.safetensors"),
        other => panic!("no model {other}: z or ernie"),
    };
    options.string("diffusion_model_path", &models.join(dit).to_string_lossy()).unwrap();
    options.string("llm_path", &models.join(llm).to_string_lossy()).unwrap();
    options.string("vae_path", &models.join(vae).to_string_lossy()).unwrap();
    options.int("n_threads", std::thread::available_parallelism().map_or(4, |n| n.get()) as i64).unwrap();
    // (weights kept in memory and moved to the card a segment at a time, with a gigabyte of the card's free memory
    // at start held back: the release's own advice for a model near the card's size, docs/guides/performance.md.
    // Without it, a 1024 picture failed whenever other programs held more of the card, as the desktop does.)
    // (BAKEOFF_CTX replaces these with its own `key=value` pairs, `;` between, to time other layouts: gen118's
    // measurements of where the weights live, brickloft-notes/gen118/layouts.csv)
    match std::env::var("BAKEOFF_CTX") {
        Ok(pairs) => {
            for (k, v) in pairs.split(';').filter_map(|p| p.split_once('=')) {
                options.string(k, v).unwrap_or_else(|e| panic!("{e}"));
            }
        }
        Err(_) => {
            options.string("params_backend", "cpu").unwrap();
            options.string("max_vram", &std::env::var("BAKEOFF_MAX_VRAM").unwrap_or("-2".into())).unwrap();
        }
    }
    if let Some(b) = &backend {
        options.string("backend", b).unwrap();
    }
    let tiling = std::env::var("BAKEOFF_TILING").is_ok();
    let model = Model::new(&api, &options).unwrap_or_else(|e| panic!("{e}"));
    // SAFETY: the callback keeps no data
    unsafe { model.on_progress(Some(on_progress), std::ptr::null_mut()) };

    let csv_path = out.join("timings.csv");
    let fresh = !csv_path.exists();
    let mut csv = std::fs::OpenOptions::new().create(true).append(true).open(&csv_path).unwrap();
    if fresh {
        writeln!(csv, "model,backend,size,prompt,seconds,before_sampling_s,sampling_s,step_mean_s,after_sampling_s,peak_vram_mib,vram_before_mib,stages").unwrap();
    }
    for &size in &sizes {
        let dir = out.join(&which).join(size.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        for k in first..=last {
            let prompt = full_prompt(SUBJECTS[k - 1], 100, Shape::Round);
            let image = Options::image(&api).unwrap();
            image.string("prompt", &prompt).unwrap();
            image.int("width", size as i64).unwrap();
            image.int("height", size as i64).unwrap();
            image.int("seed", SEED).unwrap();
            image.int("sample.steps", 8).unwrap();
            image.float("sample.guidance.txt_cfg", 1.0).unwrap();
            if tiling {
                image.bool("vae_tiling.enabled", true).unwrap();
            }
            peak.store(0, Ordering::Relaxed);
            // (what other programs, and this one between pictures, hold just before: the peak less this is the picture's own)
            let before_mib = nvml.as_ref().and_then(|n| n.used(0)).unwrap_or(0) >> 20;
            let started = Instant::now();
            *RUN.lock().unwrap() = Some(Run { started: Some(started), ..Run::default() });
            let picture = model.generate(&image);
            let took = started.elapsed().as_secs_f64();
            let run = RUN.lock().unwrap().take().unwrap();
            let picture = match picture {
                Ok(p) => p,
                Err((status, why)) => {
                    println!("{which} {size} #{k}: failed, status {status}: {why}");
                    writeln!(csv, "{which},{},{size},{k},FAILED {status},,,,,,", backend.as_deref().unwrap_or("default")).unwrap();
                    continue;
                }
            };
            let path = dir.join(format!("{k:02}.png"));
            let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&path).unwrap()), picture.width, picture.height);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&picture.rgb).unwrap();
            let t0 = run.started.unwrap();
            let sampling = run.stages.iter().find(|s| s.0 == "sampling").map(|s| s.1);
            let (before, during, mean, after) = match (sampling, run.steps.first(), run.steps.last()) {
                (Some(s), Some(_), Some(&e)) => {
                    let gaps: Vec<f64> = std::iter::once(s).chain(run.steps.iter().copied()).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).as_secs_f64()).collect();
                    // (the mean step leaves out the first, which carries the warm-up)
                    let mean = if gaps.len() > 1 { gaps[1..].iter().sum::<f64>() / (gaps.len() - 1) as f64 } else { gaps[0] };
                    ((s - t0).as_secs_f64(), (e - s).as_secs_f64(), mean, took - (e - t0).as_secs_f64())
                }
                _ => (f64::NAN, f64::NAN, f64::NAN, f64::NAN),
            };
            let stages: Vec<String> = run.stages.iter().map(|(n, t)| format!("{n}@{:.2}", (*t - t0).as_secs_f64())).collect();
            let vram = peak.load(Ordering::Relaxed) >> 20;
            println!("{which} {size} #{k}: {took:.2} s (before sampling {before:.2}, sampling {during:.2}, step {mean:.3}, after {after:.2}), peak {vram} MiB in use, {before_mib} before");
            writeln!(csv, "{which},{},{size},{k},{took:.3},{before:.3},{during:.3},{mean:.3},{after:.3},{vram},{before_mib},{}", backend.as_deref().unwrap_or("default"), stages.join(" ")).unwrap();
        }
    }
    stop.store(true, Ordering::Relaxed);
    let _ = poller.join();
}
