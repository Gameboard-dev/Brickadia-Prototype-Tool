//! Sketches of the Cathedral stained-glass subject, with no editor: each
//! window's face as its build draws it (`glass::face_picture`), its glass
//! in the stained colours and its lead from the lead's own layer
//! (`Picture::dark`, the smooth outline laid in ramps in front of the
//! glass), several pixels to a cell, beside the bricks built from it.
//!
//!   cargo run --release -p brickloft-editor --example cathedral_sketches -- OUT_DIR [REFERENCE.png [RENDERS]]
//!
//! Writes `seed-S-r40.png` for six seeds on a round window of radius 40;
//! `pair-seed-S-rR.png`, the sketch beside the bricks the editor builds
//! seen straight on ([`front::Front`]), for two seeds at radii 30, 50 and
//! 90, and `pair-seed-5-arch.png` for a rose over lancets on a tall arch,
//! printing each pair's dark (lead and stone) shares; and
//! `contact-sheet.png` with them (and the reference picture, if given,
//! scaled into the first tile; it is only read, never written anywhere).
//! Given a folder of the editor's renders (`render-seed-S-rR.png` and
//! `render-seed-5-arch.png`), writes each sketch beside its render as
//! `beside-NAME.png`. Given `lower` after the second reference, writes
//! only a round arch of half width 50 at Lower arches' height 0, 60 and
//! 100 (`pair-` and `beside-arch-round-50-lowerL.png`, the renders from
//! the `arch_renders` example) and its rose at 0 beside a rose alone of
//! the same radius.

use brickloft_core::curves::ArchType;
use brickloft_core::glass::cathedral::Window;
use brickloft_core::glass::front;
use brickloft_core::glass::stained::{Picture, Subject};
use brickloft_core::glass::{face_picture, Glass, Kind, Period};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, Form, Legs, Spec};
use brickloft_core::DVec3;
use std::fs::File;
use std::io::BufWriter;

/// Pixels along a side of a tile of the contact sheet.
const TILE: usize = 480;
/// The lead's colour, and the stone round a window.
const LEAD: [u8; 3] = [36, 34, 38];
const WALL: [u8; 3] = [150, 142, 128];

/// A sketch of `picture` (a window's face, as `glass::face_picture`
/// gives it) drawn `side` pixels tall, as rows of RGB from the top: its
/// glass, and its lead and stone from the lead's own layer; where the
/// window's bricks (`view`) have a brick off the face, its frame, in the
/// lead's colour. The picture's low corner is the bricks' (`view.low`).
fn sketch(picture: &Picture, side: usize, view: &front::Front) -> Vec<[u8; 3]> {
    let colours = brickloft_editor::paint::palette("stained glass");
    let lead = picture.lead(1);
    let (w, h) = (picture.w, picture.h);
    // (a cell of stone shows the glass laid under it, as the window's glass slice does: see `Picture::behind`)
    let glass_at = |x: usize, y: usize| -> Option<u8> {
        match picture.colour_at(x, y)? {
            0 => picture.behind.get(x + w * y).copied().filter(|c| *c != 0),
            c => Some(c),
        }
    };
    let scale = side as f64 / w.max(h) as f64;
    let ox = (side as f64 - w as f64 * scale) / 2.0;
    let mut out = vec![WALL; side * side];
    for py in 0..side {
        for px in 0..side {
            let (x, y) = ((px as f64 + 0.5 - ox) / scale, (side - 1 - py) as f64 / scale + 0.5 / scale);
            if x < 0.0 || y < 0.0 || x >= w as f64 || y >= h as f64 {
                continue;
            }
            let (cx, cy) = ((x as usize).min(w - 1), (y as usize).min(h - 1));
            if picture.colour_at(cx, cy).is_none() {
                let (vx, vy) = ((x * view.per as f64) as usize, (y * view.per as f64) as usize);
                if vx < view.w && vy < view.h && view.shade[vx + view.w * vy].is_some() {
                    out[px + side * py] = LEAD;
                }
                continue;
            }
            let dark = picture.dark(x, y).map_or(lead[cx + w * cy], |d| d < 0.0);
            out[px + side * py] = if dark { LEAD } else { glass_at(cx, cy).map_or(LEAD, |c| { let k = colours[c as usize]; [k[0], k[1], k[2]] }) };
        }
    }
    out
}

fn save(path: &str, w: usize, h: usize, pixels: &[[u8; 3]]) {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path).unwrap()), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels.iter().flatten().copied().collect::<Vec<u8>>()).unwrap();
}

/// The reference picture scaled to fit a tile, centred, or `None`.
fn reference(path: &str) -> Option<Vec<[u8; 3]>> {
    picture_tile(path, 0)
}

/// A picture scaled to fit a tile, centred, `left` columns cut off its left
/// (an editor's render without its panel), or `None`.
fn picture_tile(path: &str, left: usize) -> Option<Vec<[u8; 3]>> {
    let mut reader = png::Decoder::new(File::open(path).ok()?).read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let step = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return None,
    };
    let (full, h) = (info.width as usize, info.height as usize);
    let w = full.saturating_sub(left);
    let scale = (TILE as f64 / w as f64).min(TILE as f64 / h as f64);
    let (ox, oy) = ((TILE as f64 - w as f64 * scale) / 2.0, (TILE as f64 - h as f64 * scale) / 2.0);
    let mut out = vec![[255u8; 3]; TILE * TILE];
    for py in 0..TILE {
        for px in 0..TILE {
            let (x, y) = ((px as f64 - ox) / scale, (py as f64 - oy) / scale);
            if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
                let i = (left + x as usize + full * y as usize) * step;
                out[px + TILE * py] = [buf[i], buf[i + 1], buf[i + 2]];
            }
        }
    }
    Some(out)
}

/// The dark share (lead and stone) of a sketch: of the points `per` to a
/// cell across its face for which `keep` holds (in the picture's cells),
/// how many the lead's layer covers, as [`front_dark`] counts the bricks.
fn sketch_dark(picture: &Picture, per: usize, keep: impl Fn(f64, f64) -> bool) -> f64 {
    let (mut seen, mut dark) = (0usize, 0usize);
    for y in 0..picture.h * per {
        for x in 0..picture.w * per {
            let p = [(x as f64 + 0.5) / per as f64, (y as f64 + 0.5) / per as f64];
            if !keep(p[0], p[1]) {
                continue;
            }
            if let Some(d) = picture.dark(p[0], p[1]) {
                seen += 1;
                dark += (d < 0.0) as usize;
            }
        }
    }
    dark as f64 / seen.max(1) as f64
}

/// The dark share of the bricks seen from the front, of the points for
/// which `keep` holds (in the form's cells across and up).
fn front_dark(view: &front::Front, keep: impl Fn(f64, f64) -> bool) -> f64 {
    let (mut seen, mut dark) = (0usize, 0usize);
    for y in 0..view.h {
        for x in 0..view.w {
            let p = [view.low[0] as f64 + (x as f64 + 0.5) / view.per as f64, view.low[1] as f64 + (y as f64 + 0.5) / view.per as f64];
            if let Some(c) = view.shade[x + view.w * y].filter(|_| keep(p[0], p[1])) {
                seen += 1;
                dark += (c == 0) as usize;
            }
        }
    }
    dark as f64 / seen.max(1) as f64
}

/// The bricks of `spec` seen straight on from the front (the low side of
/// the depth, axis 1), as a tile `side` pixels tall, and the front view.
fn bricks(spec: &Spec, side: usize) -> (Vec<[u8; 3]>, front::Front) {
    let built = build_with(spec, false, Threads::ONE).unwrap();
    let view = front::Front::of(&built, 1, 4);
    let colours = brickloft_editor::paint::palette("stained glass");
    let scale = side as f64 / view.w.max(view.h) as f64;
    let ox = (side as f64 - view.w as f64 * scale) / 2.0;
    let mut out = vec![WALL; side * side];
    for py in 0..side {
        for px in 0..side {
            let (x, y) = ((px as f64 + 0.5 - ox) / scale, (side - 1 - py) as f64 / scale);
            if x < 0.0 || x >= view.w as f64 || y >= view.h as f64 {
                continue;
            }
            if let Some(c) = view.shade[x as usize + view.w * y as usize] {
                out[px + side * py] = if c == 0 { LEAD } else { let k = colours[c as usize]; [k[0], k[1], k[2]] };
            }
        }
    }
    (out, view)
}

/// The Cathedral's glass, as the editor's panel starts it, of `seed`.
fn glass(seed: u64, window: Window) -> Glass {
    Glass { kind: Kind::Stained, subject: Subject::Cathedral, period: Period::Thirteenth, piece: 8, lead: 1, seed, window, ..Glass::DEFAULT }
}

/// Two tiles side by side, a gutter of 8 between.
fn pair(a: &[[u8; 3]], b: &[[u8; 3]]) -> (usize, Vec<[u8; 3]>) {
    let sw = 2 * TILE + 8;
    let mut out = vec![[255u8; 3]; sw * TILE];
    for y in 0..TILE {
        out[sw * y..sw * y + TILE].copy_from_slice(&a[TILE * y..TILE * (y + 1)]);
        out[sw * y + TILE + 8..sw * (y + 1)].copy_from_slice(&b[TILE * y..TILE * (y + 1)]);
    }
    (sw, out)
}

/// A round window of radius `r`, as the editor's panel makes one.
fn round(seed: u64, r: f64) -> Spec {
    Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, r + 0.5)], radius: r, depth: 3, fill: true, plane: 1, glass: Some(glass(seed, Window::Lancets)), ..Spec::default() }
}

/// A tall filled pointed arch `half` cells from its middle to each leg,
/// springing at `3 half` and rising `1.6 half`: a rose over lancets.
fn arched(seed: u64, half: f64) -> Spec {
    let spring = 3.0 * half + 0.5;
    Spec { form: Form::Arch(ArchType::Pointed), points: vec![DVec3::new(-half - 0.5, 0.5, spring), DVec3::new(half + 0.5, 0.5, spring)], rise: Some(1.6 * half), thick: 4.0, depth: 3, fill: true, legs: Some(Legs { ground: 0.0, ..Legs::default() }), glass: Some(glass(seed, Window::Lancets)), ..Spec::default() }
}

/// The sketch of `spec` and its bricks, each a tile `side` pixels tall,
/// and their dark shares over the places `keep` holds for (in the form's
/// cells across and up).
fn compare(spec: &Spec, side: usize, keep: &dyn Fn(f64, f64) -> bool) -> (Vec<[u8; 3]>, Vec<[u8; 3]>, f64, f64) {
    let picture = face_picture(spec).expect("a stained face");
    let (built, view) = bricks(spec, side);
    let (lx, ly) = (view.low[0] as f64, view.low[1] as f64);
    (sketch(&picture, side, &view), built, sketch_dark(&picture, 4, |x, y| keep(x + lx, y + ly)), front_dark(&view, keep))
}

/// The sketch `drawn` of `name` beside the editor's render of it,
/// `RENDERS/render-NAME.png` (its panel, the left 333 columns, cut off),
/// as `beside-NAME.png`, where there is one.
fn beside(dir: &str, renders: Option<&str>, name: &str, drawn: &[[u8; 3]]) {
    if let Some(render) = renders.and_then(|r| picture_tile(&format!("{r}/render-{name}.png"), 333)) {
        let (sw, out) = pair(drawn, &render);
        save(&format!("{dir}/beside-{name}.png"), sw, TILE, &out);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = args.get(1).expect("an output folder");
    let mut tiles: Vec<Vec<[u8; 3]>> = Vec::new();
    if let Some(r) = args.get(2).and_then(|p| reference(p)) {
        tiles.push(r);
    }
    let renders = args.get(3).map(String::as_str).filter(|r| *r != "-");
    // (the arch's tracery on a round, an elliptical and a pointed head at two sizes each, and nothing else, given
    // `arches` after the second reference)
    if args.get(5).map(String::as_str) == Some("arches") {
        for (kind, word, rise) in [(ArchType::Round, "round", 1.0), (ArchType::Elliptical, "elliptical", 1.25), (ArchType::Pointed, "pointed", 1.6)] {
            for half in [30.0, 50.0] {
                let spec = Spec { form: Form::Arch(kind), rise: Some(rise * half), ..arched(5, half) };
                let (drawn, built, _, _) = compare(&spec, TILE, &|_, _| true);
                let name = format!("arch-{word}-{half}");
                let (sw, out) = pair(&drawn, &built);
                save(&format!("{dir}/pair-{name}.png"), sw, TILE, &out);
                beside(dir, renders, &name, &drawn);
            }
        }
        return;
    }
    // (a round arch of half width 50 at Lower arches' height 0, 60 and 100, beside its bricks and, given RENDERS,
    // the editor's render from `arch_renders`; and the rose at 0 beside a rose alone in a round window of the same
    // radius, each the upper middle of a sketch twice the tile's size, to compare their detail, given `lower`)
    if args.get(5).map(String::as_str) == Some("lower") {
        let half = 50.0;
        for lower in [0, 60, 100] {
            let mut spec = Spec { form: Form::Arch(ArchType::Round), rise: Some(half), ..arched(5, half) };
            spec.glass = spec.glass.map(|g| Glass { lower_arches: lower, ..g });
            let (drawn, built, _, _) = compare(&spec, TILE, &|_, _| true);
            let name = format!("arch-round-50-lower{lower}");
            println!("{name}: rose radius {:.1}", brickloft_core::glass::cathedral::arch_rose(half, half, lower));
            let (sw, out) = pair(&drawn, &built);
            save(&format!("{dir}/pair-{name}.png"), sw, TILE, &out);
            beside(dir, renders, &name, &drawn);
            if lower == 0 {
                // (the arch is 4 half widths tall, so at twice the tile its head, 2 half widths across, is the tile's
                // width: the upper middle quarter)
                let (big, _, _, _) = compare(&spec, 2 * TILE, &|_, _| true);
                let head: Vec<[u8; 3]> = (0..TILE * TILE).map(|i| big[TILE / 2 + i % TILE + 2 * TILE * (i / TILE)]).collect();
                let rho = brickloft_core::glass::cathedral::arch_rose(half, half, 0);
                let (alone, _, _, _) = compare(&round(5, rho.round()), TILE, &|_, _| true);
                let (sw, out) = pair(&head, &alone);
                save(&format!("{dir}/rose-lower0-beside-round-r{}.png", rho.round()), sw, TILE, &out);
            }
        }
        return;
    }
    for seed in [1u64, 2, 3, 4, 5, 6] {
        let (drawn, _, _, _) = compare(&round(seed, 40.0), TILE, &|_, _| true);
        save(&format!("{dir}/seed-{seed}-r40.png"), TILE, TILE, &drawn);
        beside(dir, renders, &format!("seed-{seed}-r40"), &drawn);
        println!("seed {seed}: design {:?}", brickloft_core::glass::cathedral::Design::of(seed));
        tiles.push(drawn);
    }
    // (the sketch beside the bricks the editor builds, and their dark shares, inside the rim)
    for seed in [1u64, 2] {
        for r in [30usize, 50, 90] {
            let within = r as f64 - 2.0;
            let keep = |x: f64, y: f64| (x - 0.5).hypot(y - r as f64 - 0.5) < within;
            let (drawn, built, a, b) = compare(&round(seed, r as f64), TILE, &keep);
            println!("seed {seed} radius {r}: dark share sketch {a:.3}, bricks {b:.3}");
            let (sw, out) = pair(&drawn, &built);
            save(&format!("{dir}/pair-seed-{seed}-r{r}.png"), sw, TILE, &out);
            beside(dir, renders, &format!("seed-{seed}-r{r}"), &drawn);
            // (the upper right quarter of each, twice as large, to see the shapes cell by cell)
            if r == 30 {
                let quarter = |big: &[[u8; 3]]| (0..TILE * TILE).map(|i| big[TILE + i % TILE + 2 * TILE * (i / TILE)]).collect::<Vec<_>>();
                let (a, b, _, _) = compare(&round(seed, r as f64), 2 * TILE, &keep);
                let (sw, out) = pair(&quarter(&a), &quarter(&b));
                save(&format!("{dir}/zoom-seed-{seed}-r{r}.png"), sw, TILE, &out);
            }
            if r == 50 {
                tiles.push(drawn);
                tiles.push(built);
            }
        }
    }
    // (one seed small and large)
    for r in [16usize, 90] {
        let (drawn, _, _, _) = compare(&round(1, r as f64), TILE, &|_, _| true);
        if r == 16 {
            beside(dir, renders, "seed-1-r16", &drawn);
        }
        tiles.push(drawn);
    }
    // (the arch's tracery beside the reference of recursive tracery, if given: two sizes, each inside its frame,
    // 6 cells up to its top; the larger named as before)
    if let Some(r) = args.get(4).and_then(|p| reference(p)) {
        tiles.push(r);
    }
    for (half, name) in [(24.0, "seed-5-arch-small"), (36.0, "seed-5-arch"), (60.0, "seed-5-arch-large")] {
        let keep = |x: f64, y: f64| (x - 0.5).abs() < half - 6.0 && (6.0..4.4 * half).contains(&y);
        let (drawn, built, a, b) = compare(&arched(5, half), TILE, &keep);
        println!("{name}: dark share sketch {a:.3}, bricks {b:.3}");
        let (sw, out) = pair(&drawn, &built);
        save(&format!("{dir}/pair-{name}.png"), sw, TILE, &out);
        beside(dir, renders, name, &drawn);
        tiles.push(drawn);
        if half == 36.0 {
            tiles.push(built);
        }
    }
    // (thick windows, 7 deep: the tracery in three orders, its stone a cell wider each side for each past the first)
    for (spec, name) in [(Spec { depth: 7, ..round(1, 40.0) }, "seed-1-r40-thick"), (Spec { depth: 7, ..arched(5, 36.0) }, "seed-5-arch-thick")] {
        let (drawn, built, _, _) = compare(&spec, TILE, &|_, _| true);
        let (sw, out) = pair(&drawn, &built);
        save(&format!("{dir}/pair-{name}.png"), sw, TILE, &out);
        beside(dir, renders, name, &drawn);
        tiles.push(drawn);
    }
    // (three tiles to a row, a gutter of 8 between)
    let (cols, gutter) = (3, 8);
    let rows = tiles.len().div_ceil(cols);
    let (sw, sh) = (cols * TILE + (cols + 1) * gutter, rows * TILE + (rows + 1) * gutter);
    let mut sheet = vec![[255u8; 3]; sw * sh];
    for (k, tile) in tiles.iter().enumerate() {
        let (x0, y0) = (gutter + (k % cols) * (TILE + gutter), gutter + (k / cols) * (TILE + gutter));
        for y in 0..TILE {
            sheet[x0 + sw * (y0 + y)..x0 + sw * (y0 + y) + TILE].copy_from_slice(&tile[TILE * y..TILE * (y + 1)]);
        }
    }
    save(&format!("{dir}/contact-sheet.png"), sw, sh, &sheet);
}
