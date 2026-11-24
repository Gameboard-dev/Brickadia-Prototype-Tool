//! The Cathedral's lead layer as built, drawn and measured, with no
//! editor: each window's bricks seen from the front at 16 points a cell
//! (lead and stone grey, lighter for each slice further out from the
//! glass; the glass in its colours), the drawing's own edge of the front
//! slice over them in orange, and each jag `glass::jags` finds marked (a
//! step red, a spike magenta, a pinch cyan); a cut across the middle row
//! (the stepped profile through the depth); and an angled view.
//!
//!   cargo run --release -p brickloft-editor --example cathedral_lead -- OUT_DIR TAG [all|thick]
//!
//! Writes `TAG-front-NAME.png`, `TAG-cut-NAME.png` and, for thick windows,
//! `TAG-angled-NAME.png`, and prints each slice's jags per window and in
//! all. `thick` draws only the thick windows.

use brickloft_core::curves::ArchType;
use brickloft_core::glass::cathedral::Window;
use brickloft_core::glass::jags::{jags, Bricks, Jag, Jags};
use brickloft_core::glass::stained::Subject;
use brickloft_core::glass::{face_layer, Glass, Kind};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, Form, Legs, Spec};
use brickloft_core::DVec3;
use std::fs::File;
use std::io::BufWriter;

/// Points to a cell in the front view and the cut.
const PER: usize = 16;
const WALL: [u8; 3] = [214, 208, 196];
const EDGE: [u8; 3] = [255, 140, 0];

fn save(path: &str, w: usize, h: usize, pixels: &[[u8; 3]]) {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path).unwrap()), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels.iter().flatten().copied().collect::<Vec<u8>>()).unwrap();
}

fn glass(seed: u64, kind: Kind) -> Glass {
    Glass { kind, subject: Subject::Cathedral, piece: 8, lead: 1, seed, window: Window::Lancets, ..Glass::DEFAULT }
}

/// A round window of radius `r`, as the editor's panel makes one.
fn round(seed: u64, r: f64, depth: i32, thick: f64, kind: Kind) -> Spec {
    Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, r + 0.5)], radius: r, depth, thick, fill: true, plane: 1, glass: Some(glass(seed, kind)), ..Spec::default() }
}

/// A tall filled pointed arch `half` cells from its middle to each leg:
/// a rose over lancets (as `cathedral_sketches` makes it).
fn arched(seed: u64, half: f64, depth: i32, thick: f64, kind: Kind) -> Spec {
    let spring = 3.0 * half + 0.5;
    Spec { form: Form::Arch(ArchType::Pointed), points: vec![DVec3::new(-half - 0.5, 0.5, spring), DVec3::new(half + 0.5, 0.5, spring)], rise: Some(1.6 * half), thick, depth, fill: true, legs: Some(Legs { ground: 0.0, ..Legs::default() }), glass: Some(glass(seed, kind)), ..Spec::default() }
}

/// The glass slices of a window `depth` deep: the first, and how many.
fn glass_slices(depth: i32) -> (i32, i32) {
    let thick = if depth % 2 == 1 { 1 } else { 2.min(depth) };
    ((depth - thick) / 2, thick)
}

/// Draws and measures one window; returns its jags on the slices out from the glass, nearest first.
fn window(dir: &str, tag: &str, name: &str, spec: &Spec, angled: bool) -> Vec<Jags> {
    let built = build_with(spec, false, Threads::ONE).unwrap();
    let layer = face_layer(spec);
    let bricks = Bricks::of(&built);
    // (the depth runs along y: the windows stand in the plane across x and up z)
    let axis = 1;
    let colours = brickloft_editor::paint::palette("stained glass");
    let (from, _) = glass_slices(spec.depth.max(3));
    let w0 = layer.as_ref().map_or(bricks.low[axis], |l| l.w0);
    let n = from.max(1);
    // (the drawing of the slice `k` out from the glass, in the plane's cells; `None` off the face)
    let ideal = |k: i32, x: f64, y: f64| -> Option<f64> {
        let l = layer.as_ref()?;
        let (px, py) = (x - l.low[0] as f64, y - l.low[1] as f64);
        if px < 0.0 || py < 0.0 || px >= l.picture.w as f64 || py >= l.picture.h as f64 {
            return None;
        }
        l.picture.dark(px, py).map(|d| d + 0.5 * (k - 1) as f64)
    };
    // (a lattice point is measured where all four cells about it are on the face)
    let on_face = |x: i32, y: i32| {
        let Some(l) = layer.as_ref() else { return false };
        [(-1, -1), (0, -1), (-1, 0), (0, 0)].iter().all(|(dx, dy)| {
            let (cx, cy) = (x + dx - l.low[0], y + dy - l.low[1]);
            cx >= 0 && cy >= 0 && (cx as usize) < l.picture.w && (cy as usize) < l.picture.h && l.picture.colour_at(cx as usize, cy as usize).is_some()
        })
    };
    // (with LEAD_CELLS=x0,y0,x1,y1, the drawing at the middles of the sides of those cells, and what is laid in them)
    if let Some(r) = std::env::var("LEAD_CELLS").ok().map(|s| s.split(',').map(|v| v.parse::<i32>().unwrap()).collect::<Vec<_>>()) {
        for y in (r[1]..=r[3]).rev() {
            let row: Vec<String> = (r[0]..=r[2]).map(|x| {
                let f = |px: f64, py: f64| ideal(1, px, py).map_or("  ?".to_string(), |d| format!("{:+.1}", d));
                let laid = (0..4).map(|q| bricks.at([x as f64 + [0.25, 0.75, 0.25, 0.75][q], (w0 + from - 1) as f64 + 0.5, y as f64 + [0.25, 0.25, 0.75, 0.75][q]]).map_or('.', |c| if c == 0 { '#' } else { 'g' })).collect::<String>();
                let glass = bricks.at([x as f64 + 0.5, (w0 + from) as f64 + 0.5, y as f64 + 0.5]).map_or("none".to_string(), |c| c.to_string());
                format!("[{} g{} b{} t{} l{} r{} {}]", laid, glass, f(x as f64 + 0.5, y as f64), f(x as f64 + 0.5, y as f64 + 1.0), f(x as f64, y as f64 + 0.5), f(x as f64 + 1.0, y as f64 + 0.5), on_face(x, y) as u8)
            }).collect();
            println!("{y:4} {}", row.join(" "));
        }
    }
    let mut found: Vec<(i32, Jag)> = Vec::new();
    let mut per = Vec::new();
    for k in 1..=n {
        let slice = w0 + from - k;
        let j = jags(&bricks, axis, slice, &|x, y| ideal(k, x, y), &on_face, &mut |jag| found.push((k, jag)));
        println!("{name}: slice {k} out: edge {} steps {} spikes {} pinches {} (skewed bricks {}; box from {:?})", j.edge, j.steps, j.spikes, j.pinches, bricks.skewed(axis, slice), bricks.low);
        per.push(j);
    }
    // the front view: the first brick from the low side of the depth
    let (u, v) = (0usize, 2usize);
    let (nu, nv) = (bricks.n[u], bricks.n[v]);
    let (w, h) = (nu * PER, nv * PER);
    let mut out = vec![WALL; w * h];
    let shade_of = |p: [f64; 3]| bricks.at(p);
    for py in 0..h {
        for px in 0..w {
            let x = bricks.low[u] as f64 + (px as f64 + 0.5) / PER as f64;
            let y = bricks.low[v] as f64 + (h - 1 - py) as f64 / PER as f64 + 0.5 / PER as f64;
            for s in 0..bricks.n[axis] as i32 {
                let d = bricks.low[axis] + s;
                if let Some(c) = shade_of([x, d as f64 + 0.5, y]) {
                    out[px + w * py] = if c == 0 {
                        // (lead and stone: darker the nearer the glass)
                        let k = (w0 + from - d).max(0);
                        let g = (40 + 45 * k).min(200) as u8;
                        [g, g, g.saturating_add(6)]
                    } else {
                        let k = colours[c as usize];
                        [k[0], k[1], k[2]]
                    };
                    break;
                }
            }
        }
    }
    // the drawing's edge of the front slice, in orange
    let sign = |px: usize, py: usize| {
        let x = bricks.low[u] as f64 + (px as f64 + 0.5) / PER as f64;
        let y = bricks.low[v] as f64 + (h - 1 - py) as f64 / PER as f64 + 0.5 / PER as f64;
        ideal(n, x, y).map(|d| d < 0.0)
    };
    let signs: Vec<Option<bool>> = (0..w * h).map(|i| sign(i % w, i / w)).collect();
    for py in 0..h - 1 {
        for px in 0..w - 1 {
            let a = signs[px + w * py];
            if a.is_some() && ((signs[px + 1 + w * py].is_some() && signs[px + 1 + w * py] != a) || (signs[px + w * (py + 1)].is_some() && signs[px + w * (py + 1)] != a)) {
                out[px + w * py] = EDGE;
            }
        }
    }
    // the jags, as rings round their lattice points
    for (_, jag) in &found {
        let (at, colour) = match jag {
            Jag::Step(at) => (at, [230, 20, 20]),
            Jag::Spike(at) => (at, [230, 0, 230]),
            Jag::Pinch(at) => (at, [0, 220, 230]),
        };
        let (cx, cy) = (((at[0] - bricks.low[u]) as usize * PER) as i64, (h as i64 - ((at[1] - bricks.low[v]) as usize * PER) as i64));
        for dy in -6i64..=6 {
            for dx in -6i64..=6 {
                let r = ((dx * dx + dy * dy) as f64).sqrt();
                if (4.5..=6.0).contains(&r) {
                    let (x, y) = (cx + dx, cy + dy);
                    if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                        out[x as usize + w * y as usize] = colour;
                    }
                }
            }
        }
    }
    save(&format!("{dir}/{tag}-front-{name}.png"), w, h, &out);
    // (a part of it at full size, to see each brick: about the upper right of the face, at most 40 cells square)
    let side = (40 * PER).min(w).min(h);
    let (x0, y0) = (((w as f64 * 0.7) as usize).saturating_sub(side / 2).min(w - side), ((h as f64 * 0.25) as usize).saturating_sub(side / 2).min(h - side));
    let zoom: Vec<[u8; 3]> = (0..side * side).map(|i| out[x0 + i % side + w * (y0 + i / side)]).collect();
    save(&format!("{dir}/{tag}-zoom-{name}.png"), side, side, &zoom);
    // the cut: across x and through the depth, at the middle row of the face
    let row = layer.as_ref().map_or(bricks.low[v] + nv as i32 / 2, |l| l.low[1] + l.picture.h as i32 / 2) as f64 + 0.5;
    let nd = bricks.n[axis];
    let (cw, ch) = (w, nd * PER);
    let mut cut = vec![WALL; cw * ch];
    for py in 0..ch {
        for px in 0..cw {
            let x = bricks.low[u] as f64 + (px as f64 + 0.5) / PER as f64;
            let d = bricks.low[axis] as f64 + (py as f64 + 0.5) / PER as f64;
            if let Some(c) = shade_of([x, d, row]) {
                cut[px + cw * py] = if c == 0 { [50, 50, 56] } else { let k = colours[c as usize]; [k[0], k[1], k[2]] };
            }
        }
    }
    save(&format!("{dir}/{tag}-cut-{name}.png"), cw, ch, &cut);
    if angled {
        angled_view(&format!("{dir}/{tag}-angled-{name}.png"), &bricks, &colours);
    }
    per
}

/// The bricks seen at a slant from the front's upper left, 8 points a
/// cell, by marching down each ray in sixteenths of a cell; lit from the
/// upper left.
fn angled_view(path: &str, bricks: &Bricks, colours: &[[u8; 4]]) {
    let d = DVec3::new(0.55, 1.0, -0.35).normalize();
    let right = d.cross(DVec3::Z).normalize();
    let up = right.cross(d).normalize();
    let light = DVec3::new(-0.5, -1.0, 0.7).normalize();
    let low = DVec3::new(bricks.low[0] as f64, bricks.low[1] as f64, bricks.low[2] as f64);
    let high = low + DVec3::new(bricks.n[0] as f64, bricks.n[1] as f64, bricks.n[2] as f64);
    let corners: Vec<DVec3> = (0..8).map(|c| DVec3::new(if c & 1 == 0 { low.x } else { high.x }, if c & 2 == 0 { low.y } else { high.y }, if c & 4 == 0 { low.z } else { high.z })).collect();
    let (mut r0, mut r1, mut u0, mut u1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for c in &corners {
        r0 = r0.min(c.dot(right));
        r1 = r1.max(c.dot(right));
        u0 = u0.min(c.dot(up));
        u1 = u1.max(c.dot(up));
    }
    let per = 8.0;
    let (w, h) = (((r1 - r0) * per) as usize, ((u1 - u0) * per) as usize);
    let start = corners.iter().map(|c| c.dot(d)).fold(f64::MAX, f64::min) - 1.0;
    let length = corners.iter().map(|c| c.dot(d)).fold(f64::MIN, f64::max) + 1.0 - start;
    let at = |p: DVec3| bricks.at([p.x, p.y, p.z]);
    let mut out = vec![WALL; w * h];
    for py in 0..h {
        for px in 0..w {
            let o = right * (r0 + (px as f64 + 0.5) / per) + up * (u1 - (py as f64 + 0.5) / per) + d * start;
            let steps = (length * 16.0) as usize;
            for s in 0..steps {
                let p = o + d * (s as f64 / 16.0);
                if p.x < low.x || p.y < low.y || p.z < low.z || p.x >= high.x || p.y >= high.y || p.z >= high.z {
                    continue;
                }
                if let Some(c) = at(p) {
                    let e = 0.07;
                    let occ = |q: DVec3| at(q).is_some() as i32 as f64;
                    let g = DVec3::new(occ(p + DVec3::X * e) - occ(p - DVec3::X * e), occ(p + DVec3::Y * e) - occ(p - DVec3::Y * e), occ(p + DVec3::Z * e) - occ(p - DVec3::Z * e));
                    let normal = if g.length() > 0.0 { -g.normalize() } else { -d };
                    let lit = 0.35 + 0.65 * normal.dot(light).max(0.0);
                    let base = if c == 0 { [120.0, 118.0, 125.0] } else { let k = colours[c as usize]; [k[0] as f64, k[1] as f64, k[2] as f64] };
                    out[px + w * py] = base.map(|b| (b * lit).min(255.0) as u8);
                    break;
                }
            }
        }
    }
    save(path, w, h, &out);
}

/// `crop IN OUT X Y W H SCALE`: a part of a picture, each point made a
/// square of `SCALE`, to look at a few bricks closely.
fn crop(args: &[String]) {
    let n = |k: usize| args[k].parse::<usize>().unwrap();
    let mut reader = png::Decoder::new(File::open(&args[2]).unwrap()).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let (x0, y0, w, h, s) = (n(4), n(5), n(6), n(7), n(8));
    let full = info.width as usize;
    let out: Vec<[u8; 3]> = (0..w * s * h * s).map(|i| {
        let (x, y) = (x0 + i % (w * s) / s, y0 + i / (w * s) / s);
        let j = (x + full * y) * step;
        [buf[j], buf[j + 1], buf[j + 2]]
    }).collect();
    save(&args[3], w * s, h * s, &out);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("crop") {
        return crop(&args);
    }
    let dir = args.get(1).expect("an output folder");
    let tag = args.get(2).map(String::as_str).unwrap_or("now");
    let only_thick = args.get(3).map(String::as_str) == Some("thick");
    let mut windows: Vec<(String, Spec, bool)> = Vec::new();
    if !only_thick {
        for seed in [1u64, 2, 3] {
            for r in [24.0, 40.0, 64.0] {
                windows.push((format!("round-s{seed}-r{r}"), round(seed, r, 3, 2.0, Kind::Stained), false));
            }
        }
        for seed in [5u64, 2, 1] {
            for half in [30.0, 48.0] {
                windows.push((format!("arch-s{seed}-h{half}"), arched(seed, half, 3, 4.0, Kind::Stained), false));
            }
        }
    }
    for depth in [5, 9] {
        windows.push((format!("round-s1-r40-d{depth}"), round(1, 40.0, depth, 2.0, Kind::Stained), true));
        windows.push((format!("arch-s5-h36-d{depth}"), arched(5, 36.0, depth, 4.0, Kind::Stained), true));
    }
    let mut all = Jags::default();
    // (LEAD_ONLY=NAME draws that window alone)
    let only = std::env::var("LEAD_ONLY").ok();
    for (name, spec, angled) in windows.iter().filter(|w| only.as_ref().is_none_or(|o| *o == w.0)) {
        let per = window(dir, tag, name, spec, *angled);
        let total = per.iter().fold(Jags::default(), |a, b| a.add(*b));
        println!("{name}: in all edge {} steps {} spikes {} pinches {}", total.edge, total.steps, total.spikes, total.pinches);
        all = all.add(total);
    }
    println!("ALL: edge {} steps {} spikes {} pinches {}", all.edge, all.steps, all.spikes, all.pinches);
}
