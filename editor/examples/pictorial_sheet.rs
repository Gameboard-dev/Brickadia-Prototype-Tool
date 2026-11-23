//! Pictorial stained glass from pictures, with no editor: each picture
//! made into a window (a round one for a square picture, a pointed arch
//! for a tall one, a box's face for a wide one) through the image-to-glass
//! converter, and the window's bricks seen straight on beside the picture.
//!
//!   cargo run --release -p brickloft-editor --example pictorial_sheet -- OUT_DIR PICTURE.png [PICTURE.jpg ...] [--across N] [--simplify S]
//!
//! Writes `pair-NAME.png` for each picture (the picture | the bricks) and
//! `contact-sheet.png` with every pair, and prints for each the time the
//! conversion took, the pieces and lead segments made, and how far the
//! bricks' colours are from the picture's, as the mean distance in Oklab
//! over the window's face (0 the same; about 0.1 a clear change of hue).
//! The pictures are only read, never written anywhere.

use brickloft_core::curves::ArchType;
use brickloft_core::glass::convert::{oklab, Image};
use brickloft_core::glass::front;
use brickloft_core::glass::stained::Subject;
use brickloft_core::glass::{face_box, face_picture, Glass, Kind};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, Form, Legs, Spec};
use brickloft_core::DVec3;
use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;

/// Pixels along a side of a tile.
const TILE: usize = 520;
const LEAD: [u8; 3] = [36, 34, 38];
const WALL: [u8; 3] = [236, 232, 224];

fn save(path: &str, w: usize, h: usize, pixels: &[[u8; 3]]) {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path).unwrap()), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels.iter().flatten().copied().collect::<Vec<u8>>()).unwrap();
}

/// `image` scaled to fit a tile, centred.
fn tile_of(image: &Image) -> Vec<[u8; 3]> {
    let scale = (TILE as f64 / image.w as f64).min(TILE as f64 / image.h as f64);
    let (ox, oy) = ((TILE as f64 - image.w as f64 * scale) / 2.0, (TILE as f64 - image.h as f64 * scale) / 2.0);
    let mut out = vec![WALL; TILE * TILE];
    for py in 0..TILE {
        for px in 0..TILE {
            let (x, y) = ((px as f64 + 0.5 - ox) / scale, (py as f64 + 0.5 - oy) / scale);
            if x >= 0.0 && y >= 0.0 && (x as usize) < image.w && (y as usize) < image.h {
                out[px + TILE * py] = image.at(x as usize, y as usize);
            }
        }
    }
    out
}

/// The window for a picture of aspect `tall` (height over width), about
/// `across` cells across.
fn window(tall: f64, across: f64) -> Spec {
    let glass = Glass { kind: Kind::Stained, subject: Subject::Image, lead: 1, border: 0, ..Glass::DEFAULT };
    if tall > 1.25 {
        // a pointed arch: its feet `half` either side, springing so that the whole is `tall` times as high as wide
        let half = across / 2.0;
        let rise = 1.6 * half;
        let spring = (tall * across - rise).max(4.0) + 0.5;
        Spec { form: Form::Arch(ArchType::Pointed), points: vec![DVec3::new(-half - 0.5, 0.5, spring), DVec3::new(half + 0.5, 0.5, spring)], rise: Some(rise), thick: 3.0, depth: 3, fill: true, legs: Some(Legs { ground: 0.0, ..Legs::default() }), glass: Some(glass), ..Spec::default() }
    } else {
        let r = across / 2.0;
        Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, r + 0.5)], radius: r, depth: 3, fill: true, plane: 1, glass: Some(glass), ..Spec::default() }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().expect("an output folder").clone();
    let mut across = 100.0;
    let mut simplify = 4;
    let mut pictures = Vec::new();
    let mut k = 1;
    while k < args.len() {
        match args[k].as_str() {
            "--across" => { across = args[k + 1].parse().unwrap(); k += 1; }
            "--simplify" => { simplify = args[k + 1].parse().unwrap(); k += 1; }
            path => pictures.push(path.to_string()),
        }
        k += 1;
    }
    std::fs::create_dir_all(&out).unwrap();
    let mut pairs = Vec::new();
    for path in &pictures {
        let name = std::path::Path::new(path).file_stem().unwrap().to_string_lossy().to_string();
        let bytes = std::fs::read(path).unwrap();
        let shown = brickloft_editor::image_file::decode(&bytes).unwrap();
        let tall = shown.h as f64 / shown.w as f64;
        let mut spec = window(tall, across);
        spec.glass = spec.glass.map(|g| Glass { simplify, ..g });
        let design = face_box(&spec).unwrap();
        let source = brickloft_editor::image_file::source(&bytes, design, None, None).unwrap();
        let palette = source.palette(simplify);
        spec.picture.source = Some(Arc::new(source));
        let started = std::time::Instant::now();
        let picture = face_picture(&spec).expect("a picture");
        let took = started.elapsed();
        let built = build_with(&spec, false, Threads::available()).unwrap();
        let view = front::Front::of(&built, 1, 4);
        let colour = |c: u8| if c == 0 { LEAD } else { palette[c as usize - 1] };
        // the bricks seen from the front, in a tile
        let scale = TILE as f64 / view.w.max(view.h) as f64;
        let ox = (TILE as f64 - view.w as f64 * scale) / 2.0;
        let oy = (TILE as f64 - view.h as f64 * scale) / 2.0;
        let mut bricks = vec![WALL; TILE * TILE];
        for py in 0..TILE {
            for px in 0..TILE {
                let (x, y) = ((px as f64 + 0.5 - ox) / scale, (TILE as f64 - 0.5 - py as f64 - oy) / scale);
                if x < 0.0 || y < 0.0 || x >= view.w as f64 || y >= view.h as f64 {
                    continue;
                }
                if let Some(c) = view.shade[x as usize + view.w * y as usize] {
                    bricks[px + TILE * py] = colour(c);
                }
            }
        }
        // how far the bricks' glass is from the picture: the picture as the window lays it (its own colours, the converter's map)
        let source = spec.picture.source.as_ref().unwrap();
        let v = brickloft_core::glass::pictorial::view(source, design);
        let (mut sum, mut seen) = (0.0f64, 0usize);
        for y in 0..view.h {
            for x in 0..view.w {
                let Some(c) = view.shade[x + view.w * y].filter(|c| *c != 0) else { continue };
                // (the place in the face's own cells, from its middle, to the picture's pixel)
                let (fx, fy) = ((x as f64 + 0.5) / view.per as f64 - view.w as f64 / view.per as f64 / 2.0, (y as f64 + 0.5) / view.per as f64 - view.h as f64 / view.per as f64 / 2.0);
                let (u, w) = (source.image.w as f64 / 2.0 + fx / v.scale * source.image.w as f64 / source.span[0] as f64, source.image.h as f64 / 2.0 - fy / v.scale * source.image.h as f64 / source.span[1] as f64);
                if u < 0.0 || w < 0.0 || u as usize >= source.image.w || w as usize >= source.image.h {
                    continue;
                }
                let p = source.image.at(u as usize, w as usize);
                let a = oklab([p[0] as f32, p[1] as f32, p[2] as f32]);
                let g = colour(c);
                let b = oklab([g[0] as f32, g[1] as f32, g[2] as f32]);
                sum += (((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)) as f64).sqrt();
                seen += 1;
            }
        }
        println!("{name}: face {design:?}, {} pieces, {} colours, {:.1} ms to convert, {} bricks, colour distance {:.3}", picture.colour.len(), palette.len(), took.as_secs_f64() * 1000.0, built.bricks.len(), sum / seen.max(1) as f64);
        let sw = 2 * TILE + 8;
        let shown_tile = tile_of(&shown);
        let mut pair = vec![[255u8; 3]; sw * TILE];
        for y in 0..TILE {
            pair[sw * y..sw * y + TILE].copy_from_slice(&shown_tile[TILE * y..TILE * (y + 1)]);
            pair[sw * y + TILE + 8..sw * (y + 1)].copy_from_slice(&bricks[TILE * y..TILE * (y + 1)]);
        }
        save(&format!("{out}/pair-{name}.png"), sw, TILE, &pair);
        pairs.push(pair);
    }
    // the contact sheet: two pairs a row
    let sw = 2 * TILE + 8;
    let cols = 2.min(pairs.len().max(1));
    let rows = pairs.len().div_ceil(cols);
    let (cw, ch) = (cols * sw + (cols - 1) * 24, rows * TILE + rows.saturating_sub(1) * 16);
    let mut sheet = vec![[255u8; 3]; cw * ch];
    for (k, pair) in pairs.iter().enumerate() {
        let (cx, cy) = ((k % cols) * (sw + 24), (k / cols) * (TILE + 16));
        for y in 0..TILE {
            sheet[cx + cw * (cy + y)..cx + cw * (cy + y) + sw].copy_from_slice(&pair[sw * y..sw * (y + 1)]);
        }
    }
    save(&format!("{out}/contact-sheet.png"), cw, ch, &sheet);
}
