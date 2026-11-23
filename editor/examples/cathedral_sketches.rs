//! Sketches of the Cathedral stained-glass subject, straight from its
//! geometry, with no editor: each design drawn as `stained::paint` draws
//! it, its glass in the stained colours and its lead from the lead's own
//! layer (`Picture::dark`, the smooth outline laid in ramps in front of
//! the glass), several pixels to a cell.
//!
//!   cargo run --release -p brickloft-editor --example cathedral_sketches -- OUT_DIR [REFERENCE.png]
//!
//! Writes `seed-S-rR.png` for six seeds on a round window of radius 40
//! and one seed at radii 16, 40 and 80, a rose over lancets on a tall arch,
//! and `contact-sheet.png` with
//! them all (and the reference picture, if given, scaled into the first
//! tile; it is only read, never written anywhere).

use brickloft_core::glass::stained::{paint, Canvas, Outline, Picture, Subject};
use brickloft_core::glass::{Glass, Kind, Period};
use std::fs::File;
use std::io::BufWriter;

/// Pixels along a side of a tile of the contact sheet.
const TILE: usize = 480;
/// The lead's colour, and the stone round a window.
const LEAD: [u8; 3] = [36, 34, 38];
const WALL: [u8; 3] = [150, 142, 128];

/// A disc of radius `r` cells, as a round window's face.
fn disc(r: usize) -> Canvas {
    let w = 2 * r;
    let inside = (0..w * w).map(|i| { let (x, y) = ((i % w) as f64 + 0.5 - r as f64, (i / w) as f64 + 0.5 - r as f64); x * x + y * y < (r * r) as f64 }).collect();
    Canvas { w, h: w, inside, outline: Outline::Round, size: w as i32 + 4 }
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
    let glass = Glass { kind: Kind::Stained, subject: Subject::Cathedral, period: Period::Thirteenth, seed, ..Glass::DEFAULT };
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = args.get(1).expect("an output folder");
    let mut tiles: Vec<Vec<[u8; 3]>> = Vec::new();
    if let Some(r) = args.get(2).and_then(|p| reference(p)) {
        tiles.push(r);
    }
    let seeds = [1u64, 2, 3, 4, 5, 6];
    let mut runs: Vec<(u64, usize)> = seeds.iter().map(|s| (*s, 40)).collect();
    runs.extend([(1, 16), (1, 80)]);
    for (seed, r) in runs {
        let (pixels, picture) = sketch(seed, &disc(r), TILE);
        save(&format!("{dir}/seed-{seed}-r{r}.png"), TILE, TILE, &pixels);
        println!("seed {seed} radius {r}: {} pieces, design {:?}", picture.colour.len(), brickloft_core::glass::cathedral::Design::of(seed));
        tiles.push(pixels);
    }
    // (a rose over lancets on a tall arch)
    let (pixels, _) = sketch(2, &arch(70, 190), TILE);
    save(&format!("{dir}/seed-2-arch.png"), TILE, TILE, &pixels);
    tiles.push(pixels);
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
