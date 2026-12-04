//! The Landscape in the editor's workspace: what the brush, a form moved
//! beside a lawn, and a landscape's plants cost, through the same `State`
//! functions the panel and the mouse call.

use brickloft_core::spec::Spec;
use brickloft_core::DVec3;
use brickloft_editor::state::{fitted, Menu, State};

/// Centre of the cell with these whole coordinates.
fn cell(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x + 0.5, y + 0.5, z + 0.5)
}

/// What a touch of the brush on a large lawn costs, and a tree joined into it.
pub fn timing_sculpting_a_lawn() {
    use std::time::Instant;
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    state.spec.radius = 60.0;
    state.refresh(|| 0.0);
    println!("lawn: {} bricks, box {:?}", state.built.bricks.len(), state.bounds);
    let mut seed = 7u64;
    let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((seed >> 33) % 1000) as f64 / 1000.0 };
    for n in 0..24 {
        let at = DVec3::new(next() * 100.0 - 50.0, next() * 80.0 - 40.0, 2.0);
        state.spec.pulls.push((at, DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0)));
        if n % 6 == 5 {
            state.busy = true;
            let t = Instant::now();
            state.refresh(|| 0.0);
            let dragging = t.elapsed();
            state.busy = false;
            let t = Instant::now();
            let again = state.refresh(|| 0.0);
            println!("{} touches: {} bricks; built while dragging {:?}; built again on letting go ({again}) {:?}", n + 1, state.built.bricks.len(), dragging, t.elapsed());
        }
    }
    let t = Instant::now();
    std::hint::black_box(state.painted().len());
    println!("painted, nothing joined: {:?}", t.elapsed());
    // an oak moved into it
    state.add_cube();
    state.form = Menu::Plant;
    state.preset();
    state.usual_tree(brickloft_core::tree::Kind::Oak);
    state.refresh(|| 0.0);
    let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
    state.stack = false;
    state.move_by([towards[0], towards[1], towards[2] + 4], DVec3::ZERO);
    println!("oak: {} bricks, joined {}", state.built.bricks.len(), state.joined());
    for n in 0..4 {
        let t = Instant::now();
        state.move_by([if n % 2 == 0 { 2 } else { -2 }, 0, 0], DVec3::ZERO);
        let moved = t.elapsed();
        let t = Instant::now();
        let all = state.painted().len();
        println!("oak moved a cell: move {:?}, painted {:?} ({all} bricks)", moved, t.elapsed());
    }
}

/// What a touch of the brush costs from the build to the
/// tiles the graphics card is given, on lawns of three sizes, with the
/// last build kept (`brickloft_core::grass`) and with nothing kept, as
/// every touch was before.
pub fn timing_a_touch_on_lawns_of_three_sizes() {
    use std::time::{Duration, Instant};
    for (name, long, wide) in [("180 by 120", 180.0, 120.0), ("300 by 240", 300.0, 240.0), ("600 by 480", 600.0, 480.0)] {
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        let (spread, half): (f64, f64) = (wide / 2.0, long / 2.0 - wide / 2.0);
        state.spec.radius = spread;
        state.spec.points = vec![DVec3::new(0.5 - half, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(0.5 + half, 0.5, 0.5)];
        let mut seed = 7u64;
        let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((seed >> 33) % 1000) as f64 / 1000.0 };
        state.spec.pulls = (0..24).map(|_| (DVec3::new((next() - 0.5) * (long - 20.0), (next() - 0.5) * (wide - 20.0), 2.0), DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0))).collect();
        state.refresh(|| 0.0);
        let mut tiles = brickloft_editor::tiles::Tiles::default();
        let mut take = |state: &State| {
            let at = Instant::now();
            let bricks = state.painted();
            let painted = at.elapsed();
            let at = Instant::now();
            let changed = tiles.take(bricks.iter().filter(|b| b.2 == 0).map(|(b, colour, ..)| (*b, { let [r, g, b, _] = colour.unwrap_or([0; 4]); [r, g, b] }, [false; 3])));
            let given: usize = changed.now.iter().map(|key| tiles.of(key).len()).sum();
            (painted, at.elapsed(), given, bricks.len())
        };
        take(&state);
        for kept in [true, false] {
            let mut least = [Duration::MAX; 3];
            let (mut given, mut all) = (0, 0);
            for n in 0..8 {
                // a touch 20 in range made and taken back, turn about; with nothing kept, on a lawn of another seed each time, which is a lawn never built
                if n % 2 == 0 { state.spec.pulls.push((DVec3::new(long / 4.0, wide / 5.0, 2.0), DVec3::new(20.0, 0.0, 7.0))); } else { state.spec.pulls.pop(); }
                if !kept { state.spec.tree.seed += 1; }
                state.busy = true;
                let at = Instant::now();
                state.refresh(|| 0.0);
                let built = at.elapsed();
                state.busy = false;
                let (painted, taken, gave, of) = take(&state);
                least = [least[0].min(built), least[1].min(painted), least[2].min(taken)];
                // (with another seed every tile is other bricks: what is given then says nothing of a touch)
                (given, all) = (gave, of);
            }
            println!("{name}, {}: build {:?}, bricks with their colours {:?}, finding the tiles that changed {:?}; {given} of {all} bricks to give the card", if kept { "the last build kept" } else { "nothing kept" }, least[0], least[1], least[2]);
        }
    }
}

/// What moving and reshaping a form beside a large lawn costs, part by
/// part.
pub fn timing_a_cube_on_a_lawn() {
    use std::time::Instant;
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    state.spec.radius = 60.0;
    state.refresh(|| 0.0);
    println!("lawn: {} bricks, box {:?}", state.built.bricks.len(), state.bounds);
    state.add_cube();
    state.refresh(|| 0.0);
    // onto the lawn
    let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
    state.move_by([towards[0], towards[1], 40], DVec3::ZERO);
    println!("cube at {:?}, lawn at {:?}", state.place, state.others[0].place);
    let time = |what: &str, mut run: Box<dyn FnMut() + '_>| {
        let at = Instant::now();
        for _ in 0..20 {
            run();
        }
        println!("{what}: {:.2} ms each", at.elapsed().as_secs_f64() * 1000.0 / 20.0);
    };
    let mut n = 0;
    time("move the cube a unit", Box::new(|| { n += 1; state.move_by([if n % 2 == 0 { 1 } else { -1 }, 0, 0], DVec3::ZERO); }));
    time("painted", Box::new(|| { std::hint::black_box(state.painted().len()); }));
    time("join_where_touching", Box::new(|| state.join_where_touching([0; 3], false)));
    // down among the blades, inside the lawn's box
    state.stack = false;
    state.move_by([0, 0, -30], DVec3::ZERO);
    state.stack = true;
    state.spec.blend = None;
    println!("cube at {:?}", state.place);
    let mut n = 0;
    time("move the cube a unit, among the blades", Box::new(|| { n += 1; state.move_by([if n % 2 == 0 { 1 } else { -1 }, 0, 0], DVec3::ZERO); }));
    time("join_where_touching, among the blades", Box::new(|| state.join_where_touching([0; 3], false)));
    let mut n = 0;
    time("resize the cube and refresh", Box::new(|| { n += 1; state.spec.radius += if n % 2 == 0 { 1.0 } else { -1.0 }; state.refresh(|| 0.0); }));
    time("record a step to undo", Box::new(|| state.record()));
    state.activate(0);
    state.refresh(|| 0.0);
    let mut n = 0;
    time("move the lawn a unit", Box::new(|| { n += 1; state.move_by([if n % 2 == 0 { 1 } else { -1 }, 0, 0], DVec3::ZERO); }));
    time("join_where_touching from the lawn", Box::new(|| state.join_where_touching([0; 3], false)));
}

/// The plants of a large landscape, the 1000 by 800
/// Mediterranean at 100 (`docs/performance.md`, "Randomize on a large
/// lawn"), built behind the window as the frames would build them: how
/// long until the last arrives, and the longest a frame waited on
/// `build_owed`. With `BRICKLOFT_ALONE=1`, each plant is also built by
/// itself on one thread, for what that sums to and the slowest few.
pub fn timing_the_plants_of_a_large_landscape() {
    use std::time::Instant;
    let size: f64 = std::env::var("BRICKLOFT_LAWN").ok().and_then(|s| s.parse().ok()).unwrap_or(500.0);
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    let (x, y) = (size, size * 0.8);
    let lawn = Spec { points: vec![cell(-x, -y, 0.0), cell(x, -y, 0.0), cell(x, y, 0.0), cell(-x, y, 0.0)], closed: true, protrude: true, radius: 4.0, ..state.full_spec() };
    state.load_spec(lawn);
    state.refresh(|| 0.0);
    state.set_climate(brickloft_core::grass::land::Climate::Mediterranean);
    // (this computer's ceiling, as the editor finds it: see `memory`)
    state.most_plant_bricks = (std::env::var("BRICKLOFT_CEILING").ok().and_then(|s| s.parse().ok()).unwrap_or(brickloft_editor::memory::HARD_MOST), "the hard maximum".into());
    let g = &mut state.spec.grass;
    (g.bushes, g.flowers, g.fungi) = (100, 100, 100);
    let t = Instant::now();
    state.randomize_lawn(1, 100).unwrap();
    println!("lawn {}x{}: {} bricks; Randomize {:?}; {} plants", 2.0 * x, 2.0 * y, state.built.bricks.len(), t.elapsed(), state.owed());
    let specs: Vec<Spec> = state.others.iter().map(|o| fitted(state.most_cells, &o.spec)).collect();
    if std::env::var("BRICKLOFT_ALONE").is_ok() {
        let mut each: Vec<(f64, usize, usize)> = Vec::new();
        // (where the time goes, by the stage its bar is in, looked at every tenth of a millisecond from another thread)
        let stages = std::sync::Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::<&'static str, f64>::new()));
        for (k, spec) in specs.iter().enumerate() {
            let progress = brickloft_core::progress::Progress::new();
            let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let watcher = {
                let (progress, done, stages) = (progress.clone(), done.clone(), stages.clone());
                std::thread::spawn(move || {
                    let mut last = Instant::now();
                    while !done.load(std::sync::atomic::Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_micros(100));
                        let now = Instant::now();
                        *stages.lock().unwrap().entry(progress.stage().word()).or_default() += (now - last).as_secs_f64() * 1000.0;
                        last = now;
                    }
                })
            };
            let t = Instant::now();
            let built = brickloft_core::progress::run(&progress, || brickloft_core::spec::build_with(spec, true, brickloft_core::par::Threads::ONE)).unwrap().unwrap_or_default();
            each.push((t.elapsed().as_secs_f64() * 1000.0, built.bricks.len(), k));
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            watcher.join().unwrap();
        }
        println!("by stage (ms): {:?}", stages.lock().unwrap());
        let sum: f64 = each.iter().map(|e| e.0).sum();
        each.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("alone on one thread: {sum:.0} ms in all, {:.0} ms over 16 threads; slowest: {:?}", sum / 16.0, &each[..each.len().min(8)].iter().map(|e| (e.0 as i64, e.1, brickloft_core::tree::KINDS[specs[e.2].tree.kind as usize].1)).collect::<Vec<_>>());
    }
    let (t, mut longest, mut frames) = (Instant::now(), 0.0f64, Vec::new());
    while state.owed() > 0 {
        let frame = Instant::now();
        state.build_owed();
        let took = frame.elapsed().as_secs_f64() * 1000.0;
        (longest, frames) = (longest.max(took), { frames.push(took); frames });
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    frames.sort_by(f64::total_cmp);
    let bricks: usize = state.others.iter().map(|o| o.built.bricks.len()).sum();
    // (a print of every plant's bricks and colours, in the workspace's order: a change to the fitter must leave it as it was)
    let mut h = 0xcbf29ce484222325u64;
    let mut take = |v: i64| h = (h ^ v as u64).wrapping_mul(0x100000001b3);
    for o in &state.others {
        for (b, shade) in o.built.bricks.iter().zip(o.built.shades.iter().chain(std::iter::repeat(&0))) {
            take(b.mask as i64);
            b.min.iter().chain(&b.ext).for_each(|v| take(*v as i64));
            take(*shade as i64);
        }
    }
    println!("built behind the window: {:?} for {bricks} bricks, print {h:016x}; build_owed took at most {longest:.2} ms, the slowest 1% {:.2} ms, over {} calls", t.elapsed(), frames[frames.len() * 99 / 100], frames.len());
}
