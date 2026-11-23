//! Sketches of the Cathedral stained-glass subject, straight from its
//! geometry, with no editor: each design drawn as `stained::paint` draws
//! it, its glass in the stained colours and its lead from the lead's own
//! layer (`Picture::dark`, the smooth outline laid in ramps in front of
//! the glass), several pixels to a cell.
//!
//!   cargo run --release -p brickloft-editor --example cathedral_sketches -- OUT_DIR [REFERENCE.png]
//!
//! Writes `seed-S-r40.png` for six seeds on a round window of radius 40;
//! `pair-seed-S-rR.png`, the sketch beside the bricks the editor builds
//! seen straight on ([`front::Front`]), for two seeds at radii 30, 50 and
//! 90, and `pair-seed-5-arch.png` for a rose over lancets on a tall arch,
//! printing each pair's dark (lead and stone) shares; and
//! `contact-sheet.png` with them (and the reference picture, if given,
//! scaled into the first tile; it is only read, never written anywhere).

use brickloft_core::curves::ArchType;
use brickloft_core::glass::cathedral::Window;
use brickloft_core::glass::front;
use brickloft_core::glass::stained::{paint, Canvas, Outline, Picture, Subject};
use brickloft_core::glass::{Glass, Kind, Period};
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

/// The face of a round window of radius `r` as the editor builds one
/// about a cell's middle: `2r + 1` cells across, inside its rim of 2 (see
/// `glass::forms::circle`), so that the sketch is the picture the bricks
/// are laid from.
fn disc(r: usize) -> Canvas {
    let w = 2 * r + 1;
    let c = r as f64 + 0.5;
    let inside = (0..w * w).map(|i| ((i % w) as f64 + 0.5 - c).hypot((i / w) as f64 + 0.5 - c) < r as f64 - 2.0).collect();
    Canvas { w, h: w, inside, outline: Outline::Round, size: w as i32 }
}

/// A pointed-arched window `w` across and `h` tall, its head struck from
/// its springing.
fn arch(w: usize, h: usize) -> Canvas {
    let r = w as f64 / 2.0;
    let spring = h as f64 - r;
    let inside = (0..w * h).map(|i| { let (x, y) = ((i % w) as f64 + 0.5 - r, (i / w) as f64 + 0.5); y < spring || x * x + (y - spring).powi(2) < r * r }).collect();
    Canvas { w, h, inside, outline: Outline::Arched, size: w as i32 + 4 }
}

/// The picture of `seed` on `canvas`, drawn `side` pixels tall, as rows
/// of RGB from the top.
fn sketch(seed: u64, canvas: &Canvas, side: usize) -> (Vec<[u8; 3]>, Picture) {
    let glass = self::glass(seed, Window::Lancets);
    let picture = paint(Subject::Cathedral, canvas, &glass, seed);
    let colours = brickloft_editor::paint::palette("stained glass");
    let lead = picture.lead(glass.lead);
    let (w, h) = (picture.w, picture.h);
    // (a cell of lead or stone takes its nearest glass's colour, which the lead's layer then covers where it reaches)
    let glass_at = |x: usize, y: usize| -> Option<u8> {
        for reach in 0..=3isize {
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                        let i = nx as usize + w * ny as usize;
                        if !lead[i] {
                            if let Some(c) = picture.colour_at(nx as usize, ny as usize).filter(|c| *c != 0) {
                                return Some(c);
                            }
                        }
                    }
                }
            }
        }
        None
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
                continue;
            }
            let dark = picture.dark(x, y).map_or(lead[cx + w * cy], |d| d < 0.0);
            out[px + side * py] = if dark { LEAD } else { glass_at(cx, cy).map_or(LEAD, |c| { let k = colours[c as usize]; [k[0], k[1], k[2]] }) };
        }
    }
    (out, picture)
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
    let mut reader = png::Decoder::new(File::open(path).ok()?).read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let step = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return None,
    };
    let (w, h) = (info.width as usize, info.height as usize);
    let scale = (TILE as f64 / w as f64).min(TILE as f64 / h as f64);
    let (ox, oy) = ((TILE as f64 - w as f64 * scale) / 2.0, (TILE as f64 - h as f64 * scale) / 2.0);
    let mut out = vec![[255u8; 3]; TILE * TILE];
    for py in 0..TILE {
        for px in 0..TILE {
            let (x, y) = ((px as f64 - ox) / scale, (py as f64 - oy) / scale);
            if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
                let i = (x as usize + w * y as usize) * step;
                out[px + TILE * py] = [buf[i], buf[i + 1], buf[i + 2]];
            }
        }
    }
    Some(out)
}

/// The dark share (lead and stone) of a sketch: of the points `per` to a
/// cell across its face within `within` of `centre` (cells), how many the
/// lead's layer covers, as [`front::Front::dark_share`] counts the bricks.
fn sketch_dark(picture: &Picture, per: usize, centre: [f64; 2], within: f64) -> f64 {
    let (mut seen, mut dark) = (0usize, 0usize);
    for y in 0..picture.h * per {
        for x in 0..picture.w * per {
            let p = [(x as f64 + 0.5) / per as f64, (y as f64 + 0.5) / per as f64];
            if (p[0] - centre[0]).hypot(p[1] - centre[1]) > within {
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = args.get(1).expect("an output folder");
    let mut tiles: Vec<Vec<[u8; 3]>> = Vec::new();
    if let Some(r) = args.get(2).and_then(|p| reference(p)) {
        tiles.push(r);
    }
    for seed in [1u64, 2, 3, 4, 5, 6] {
        let (pixels, picture) = sketch(seed, &disc(40), TILE);
        save(&format!("{dir}/seed-{seed}-r40.png"), TILE, TILE, &pixels);
        println!("seed {seed} radius 40: {} pieces, design {:?}", picture.colour.len(), brickloft_core::glass::cathedral::Design::of(seed));
        tiles.push(pixels);
    }
    // (the sketch beside the bricks the editor builds, and their dark shares, inside the rim)
    for seed in [1u64, 2] {
        for r in [30usize, 50, 90] {
            let (drawn, picture) = sketch(seed, &disc(r), TILE);
            let spec = Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, r as f64 + 0.5)], radius: r as f64, depth: 3, fill: true, plane: 1, glass: Some(glass(seed, Window::Lancets)), ..Spec::default() };
            let (built, view) = bricks(&spec, TILE);
            let within = r as f64 - 2.0;
            let (a, b) = (sketch_dark(&picture, 4, [r as f64 + 0.5, r as f64 + 0.5], within), view.dark_share(0, Some(([0.5, r as f64 + 0.5], within))));
            println!("seed {seed} radius {r}: dark share sketch {a:.3}, bricks {b:.3}");
            let (sw, out) = pair(&drawn, &built);
            save(&format!("{dir}/pair-seed-{seed}-r{r}.png"), sw, TILE, &out);
            if r == 50 {
                tiles.push(drawn);
                tiles.push(built);
            }
        }
    }
    // (a rose over lancets on a tall pointed arch, the sketch on a canvas of its shape and the bricks)
    {
        let half = 36.0;
        let (drawn, picture) = sketch(5, &arch(73, 190), TILE);
        let spec = Spec { form: Form::Arch(ArchType::Pointed), points: vec![DVec3::new(-half - 0.5, 0.5, 3.0 * half + 0.5), DVec3::new(half + 0.5, 0.5, 3.0 * half + 0.5)], rise: Some(1.6 * half), thick: 4.0, depth: 3, fill: true, legs: Some(Legs { ground: 0.0, ..Legs::default() }), glass: Some(glass(5, Window::Lancets)), ..Spec::default() };
        let (built, view) = bricks(&spec, TILE);
        let (a, b) = (sketch_dark(&picture, 4, [36.5, 95.0], 1e9), view.dark_share(0, None));
        println!("seed 5 arch: dark share sketch {a:.3}, bricks {b:.3}");
        let (sw, out) = pair(&drawn, &built);
        save(&format!("{dir}/pair-seed-5-arch.png"), sw, TILE, &out);
        tiles.push(drawn);
        tiles.push(built);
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
