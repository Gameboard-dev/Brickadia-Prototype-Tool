//! Pictorial stained glass from pictures, with no editor: each picture
//! cut to the glass in it (as a file given to the editor is) and made into
//! a window (a round one for a square picture, a pointed arch for a tall
//! one) through the image-to-glass converter, and the window's bricks seen
//! straight on beside the picture, with a close-up of the bricks.
//!
//!   cargo run --release -p brickloft-editor --example pictorial_sheet -- OUT_DIR PICTURE.png[@ACROSS] [PICTURE.jpg ...] [--across N] [--simplify S]
//!   cargo run --release -p brickloft-editor --example pictorial_sheet -- --measure ACROSS PAIR.png [PAIR.png ...]
//!
//! Writes `pair-NAME.png` for each picture (the picture, the glass found in
//! it outlined in red | the bricks | the bricks' middle at two and a half
//! times | the bricks with the picture's own lines drawn over them in
//! magenta, so that a shape that came out wrong shows) and `contact-sheet.png` with every pair. Prints for each, measured
//! on the bricks as seen: the pieces (patches of one colour of glass of at
//! least a cell), the separate bits of lead and the specks among them (a bit
//! of lead under three cells long), and the share of the window that is lead
//! beside the share of the picture's glass that is (see `convert::
//! lead_pixels`). `--measure` measures pairs made before, alike.
//! The pictures are only read, never written anywhere.

use brickloft_core::curves::ArchType;
use brickloft_core::glass::convert::{lead_pixels, oklab, Image};
use brickloft_core::glass::front;
use brickloft_core::glass::stained::{Canvas, Outline, Subject, OUTSIDE};
use brickloft_core::glass::{face_box, face_picture, Glass, Kind};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, Form, Legs, Spec};
use brickloft_core::DVec3;
use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;

/// The saturated colour the sheet measures (Oklab chroma), and its hue family
/// (eight of 45 degrees), as `convert::hue_family` has them; written out
/// here so that the sheet measures windows made by earlier rounds alike.
const SATURATED: f32 = 0.08;
fn hue_family(lab: [f32; 3], least: f32) -> Option<u8> {
    (lab[1].hypot(lab[2]) >= least).then(|| ((lab[2].atan2(lab[1]).to_degrees() + 360.0 + 22.5) % 360.0 / 45.0) as u8 % 8)
}

/// Pixels along a side of a tile.
const TILE: usize = 520;
const LEAD: [u8; 3] = [36, 34, 38];
const WALL: [u8; 3] = [236, 232, 224];
const RED: [u8; 3] = [230, 30, 30];
/// How much larger the close-up is than the tile.
const ZOOM: f64 = 2.5;

fn save(path: &str, w: usize, h: usize, pixels: &[[u8; 3]]) {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path).unwrap()), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels.iter().flatten().copied().collect::<Vec<u8>>()).unwrap();
}

/// `image` scaled to fit a tile, centred, and where it lies in the tile
/// (offset across, offset down, scale).
fn tile_of(image: &Image) -> (Vec<[u8; 3]>, [f64; 3]) {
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
    (out, [ox, oy, scale])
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

/// What a tile of bricks (`stride` pixels a row, `x0..x0 + TILE` of each)
/// shows, `cell` pixels to a cell: pieces of glass (patches of one colour,
/// side to side, of at least a cell), the separate bits of lead (joined
/// corner or side) and the specks among them (under three cells along the
/// longer side of their box), and the share of the window that is lead.
fn measure(pixels: &[[u8; 3]], stride: usize, x0: usize, cell: f64) -> (usize, usize, usize, f64) {
    let at = |x: usize, y: usize| pixels[x0 + x + stride * y];
    let mut seen = vec![false; TILE * TILE];
    let (mut pieces, mut bits, mut specks, mut lead, mut face) = (0, 0, 0, 0usize, 0usize);
    for start in 0..TILE * TILE {
        let c = at(start % TILE, start / TILE);
        if c == WALL || c == [255, 255, 255] {
            continue;
        }
        face += 1;
        lead += (c == LEAD) as usize;
        if seen[start] {
            continue;
        }
        let mut stack = vec![start];
        seen[start] = true;
        let (mut size, mut lo, mut hi) = (0usize, [usize::MAX; 2], [0usize; 2]);
        while let Some(k) = stack.pop() {
            size += 1;
            let (x, y) = (k % TILE, k / TILE);
            lo = [lo[0].min(x), lo[1].min(y)];
            hi = [hi[0].max(x), hi[1].max(y)];
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    if (dx == 0 && dy == 0) || (c != LEAD && dx != 0 && dy != 0) {
                        continue;
                    }
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < TILE && (ny as usize) < TILE {
                        let m = nx as usize + TILE * ny as usize;
                        if !seen[m] && at(nx as usize, ny as usize) == c {
                            seen[m] = true;
                            stack.push(m);
                        }
                    }
                }
            }
        }
        if c == LEAD {
            bits += 1;
            let long = (hi[0] - lo[0] + 1).max(hi[1] - lo[1] + 1) as f64;
            specks += (long < 3.0 * cell) as usize;
        } else if size as f64 >= cell * cell {
            pieces += 1;
        }
    }
    (pieces, bits, specks, lead as f64 / face.max(1) as f64)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--measure") {
        // (pairs made before: the bricks are the second tile)
        let across: f64 = args[1].parse().unwrap();
        for path in &args[2..] {
            let image = brickloft_editor::image_file::decode(&std::fs::read(path).unwrap()).unwrap();
            let pixels: Vec<[u8; 3]> = (0..image.w * image.h).map(|k| image.at(k % image.w, k / image.w)).collect();
            // (a cell's pixels: the window's width over its cells, the frame's cell either side too)
            let x0 = TILE + 8;
            let used: Vec<usize> = (0..TILE).filter(|&x| (0..TILE).any(|y| { let c = pixels[x0 + x + image.w * y]; c != WALL && c != [255, 255, 255] })).collect();
            let cell = (used.last().unwrap_or(&0) - used.first().unwrap_or(&0) + 1) as f64 / (across + 2.0);
            let (pieces, bits, specks, lead) = measure(&pixels, image.w, x0, cell);
            println!("{path}: {pieces} pieces, {bits} bits of lead, {specks} specks, lead {:.0}% of the window", 100.0 * lead);
        }
        return;
    }
    let out = args.first().expect("an output folder").clone();
    let mut across = 100.0;
    let mut simplify = 4;
    // (each zoom: the middle across and down as shares of the bricks seen, and how many cells across it shows)
    let mut zooms: Vec<Vec<f64>> = Vec::new();
    let mut pictures = Vec::new();
    let mut k = 1;
    while k < args.len() {
        match args[k].as_str() {
            "--across" => { across = args[k + 1].parse().unwrap(); k += 1; }
            "--simplify" => { simplify = args[k + 1].parse().unwrap(); k += 1; }
            "--zoom" => { zooms.push(args[k + 1].split(',').map(|v| v.parse::<f64>().unwrap()).collect::<Vec<f64>>()); k += 1; }
            path => pictures.push(path.to_string()),
        }
        k += 1;
    }
    std::fs::create_dir_all(&out).unwrap();
    let mut pairs = Vec::new();
    let sw = 4 * TILE + 24;
    for given in &pictures {
        let (path, wide) = match given.rsplit_once('@') {
            Some((p, n)) if n.parse::<f64>().is_ok() => (p.to_string(), n.parse::<f64>().unwrap()),
            _ => (given.clone(), across),
        };
        let mut name = std::path::Path::new(&path).file_stem().unwrap().to_string_lossy().to_string();
        if wide != across {
            name = format!("{name}-{wide}");
        }
        let bytes = std::fs::read(&path).unwrap();
        let shown = brickloft_editor::image_file::decode(&bytes).unwrap();
        let glass = brickloft_editor::image_file::glass_of(&bytes).unwrap();
        let tall = glass.h as f64 / glass.w as f64;
        let mut spec = window(tall, wide);
        spec.glass = spec.glass.map(|g| Glass { simplify, ..g });
        let design = face_box(&spec).unwrap();
        let source = brickloft_editor::image_file::source(&bytes, design, None, None).unwrap();
        let palette = source.palette(simplify, brickloft_core::glass::picture_across(&spec));
        let source_lead = { let l = lead_pixels(&source.image); l.iter().filter(|v| **v).count() as f64 / l.len().max(1) as f64 };
        spec.picture.source = Some(Arc::new(source));
        let started = std::time::Instant::now();
        let picture = face_picture(&spec).expect("a picture");
        let took = started.elapsed();
        let built = build_with(&spec, false, Threads::available()).unwrap();
        let view = front::Front::of(&built, 1, 16);
        let sloped = built.bricks.iter().filter(|b| b.mask != 0xff || !b.special.is_none()).count();
        println!("{} bricks, {sloped} of them sloped (wedges, ramps, corners)", built.bricks.len());
        let colour = |c: u8| if c == 0 { LEAD } else { palette[c as usize - 1] };
        // the bricks seen from the front, in a tile, and the middle of them larger
        let scale = TILE as f64 / view.w.max(view.h) as f64;
        let ox = (TILE as f64 - view.w as f64 * scale) / 2.0;
        let oy = (TILE as f64 - view.h as f64 * scale) / 2.0;
        let bricks_at = |zoom: f64| {
            let mut tile = vec![WALL; TILE * TILE];
            for py in 0..TILE {
                for px in 0..TILE {
                    let (cx, cy) = (TILE as f64 / 2.0 + (px as f64 + 0.5 - TILE as f64 / 2.0) / zoom, TILE as f64 / 2.0 + (py as f64 + 0.5 - TILE as f64 / 2.0) / zoom);
                    let (x, y) = ((cx - ox) / scale, (TILE as f64 - cy - oy) / scale);
                    if x < 0.0 || y < 0.0 || x >= view.w as f64 || y >= view.h as f64 {
                        continue;
                    }
                    if let Some(c) = view.shade[x as usize + view.w * y as usize] {
                        tile[px + TILE * py] = colour(c);
                    }
                }
            }
            tile
        };
        let mut zoom_tiles: Vec<Vec<[u8; 3]>> = Vec::new();
        // (each zoom of the bricks at the 16 points a cell they are seen at, each point two pixels)
        for (z, spec) in zooms.iter().enumerate() {
            let side = (spec[2] * view.per as f64) as usize;
            let (x0, y0) = ((spec[0] * view.w as f64) as i64 - side as i64 / 2, ((1.0 - spec[1]) * view.h as f64) as i64 - side as i64 / 2);
            let mut zoomed = vec![WALL; 4 * side * side];
            for py in 0..2 * side {
                for px in 0..2 * side {
                    let (x, y) = (x0 + (px / 2) as i64, y0 + (side - 1 - py / 2) as i64);
                    if x >= 0 && y >= 0 && (x as usize) < view.w && (y as usize) < view.h {
                        if let Some(c) = view.shade[x as usize + view.w * y as usize] {
                            zoomed[px + 2 * side * py] = colour(c);
                        }
                    }
                }
            }
            save(&format!("{out}/zoom{z}-{name}.png"), 2 * side, 2 * side, &zoomed);
            zoom_tiles.push(zoomed);
        }
        let bricks = bricks_at(1.0);
        let close = bricks_at(ZOOM);
        // the picture's own lines (its lead, see `convert::lead_pixels`) drawn over the bricks, and how well its shapes
        // came through: each region of the picture between its lines (of at least four least pieces, its main shapes)
        // against the piece of the window most of it is in, as the share both cover of all either covers (IoU)
        let source = spec.picture.source.clone().unwrap();
        let canvas = Canvas { w: picture.w, h: picture.h, inside: picture.piece.iter().map(|p| *p != OUTSIDE).collect(), outline: Outline::Square, size: design[0].min(design[1]), orders: 1 };
        let map = brickloft_core::glass::pictorial::place(&source, &canvas).unwrap();
        let (iw, ih) = (source.image.w, source.image.h);
        let lines = lead_pixels(&source.image);
        let pixel_of = |cx: f64, cy: f64| { let (u, v) = (map.origin[0] + cx * map.scale[0], map.origin[1] - cy * map.scale[1]); (u >= 0.0 && v >= 0.0 && (u as usize) < iw && (v as usize) < ih).then(|| u as usize + iw * v as usize) };
        let (vw, vh) = (view.w as f64 / view.per as f64, view.h as f64 / view.per as f64);
        // (each zoom's picture: what the same cells show of the picture, beside the bricks)
        for (z, spec) in zooms.iter().enumerate() {
            let side = (spec[2] * view.per as f64) as usize;
            let (x0, y0) = ((spec[0] * view.w as f64) as i64 - side as i64 / 2, ((1.0 - spec[1]) * view.h as f64) as i64 - side as i64 / 2);
            let mut seen = vec![WALL; 4 * side * side];
            for py in 0..2 * side {
                for px in 0..2 * side {
                    let (x, y) = ((x0 as f64 + px as f64 / 2.0) / view.per as f64, (y0 as f64 + (2 * side - py) as f64 / 2.0) / view.per as f64);
                    if let Some(k) = pixel_of(x - (vw - picture.w as f64) / 2.0, y - (vh - picture.h as f64) / 2.0) {
                        seen[px + 2 * side * py] = source.image.at(k % iw, k / iw);
                    }
                }
            }
            save(&format!("{out}/source{z}-{name}.png"), 2 * side, 2 * side, &seen);
            // (the lead as traced, its smooth band over the cells' glass, before it is laid in bricks)
            let mut ideal = vec![WALL; 4 * side * side];
            for py in 0..2 * side {
                for px in 0..2 * side {
                    let (x, y) = ((x0 as f64 + px as f64 / 2.0) / view.per as f64 - (vw - picture.w as f64) / 2.0, (y0 as f64 + (2 * side - py) as f64 / 2.0) / view.per as f64 - (vh - picture.h as f64) / 2.0);
                    if x >= 0.0 && y >= 0.0 && (x as usize) < picture.w && (y as usize) < picture.h {
                        if picture.dark(x, y).is_some_and(|d| d <= 0.0) {
                            ideal[px + 2 * side * py] = LEAD;
                        } else if let Some(c) = picture.colour_at(x as usize, y as usize) {
                            ideal[px + 2 * side * py] = colour(c);
                        }
                    }
                }
            }
            // (the picture, the tracing and the bricks side by side)
            let wide = 6 * side + 16;
            let mut both = vec![[255u8; 3]; wide * 2 * side];
            for y in 0..2 * side {
                let row = 2 * side * y..2 * side * (y + 1);
                both[wide * y..wide * y + 2 * side].copy_from_slice(&seen[row.clone()]);
                both[wide * y + 2 * side + 8..wide * y + 4 * side + 8].copy_from_slice(&ideal[row.clone()]);
                both[wide * y + 4 * side + 16..wide * (y + 1)].copy_from_slice(&zoom_tiles[z][row]);
            }
            save(&format!("{out}/both{z}-{name}.png"), wide, 2 * side, &both);
        }
        let mut drawn = bricks.clone();
        for py in 0..TILE {
            for px in 0..TILE {
                let (x, y) = ((px as f64 + 0.5 - ox) / scale / view.per as f64, (TILE as f64 - py as f64 - 0.5 - oy) / scale / view.per as f64);
                let (cx, cy) = (x - (vw - picture.w as f64) / 2.0, y - (vh - picture.h as f64) / 2.0);
                if cx < 0.0 || cy < 0.0 || cx >= picture.w as f64 || cy >= picture.h as f64 || !canvas.inside[cx as usize + picture.w * cy as usize] {
                    continue;
                }
                if pixel_of(cx, cy).is_some_and(|k| lines[k]) {
                    drawn[px + TILE * py] = [255, 40, 200];
                }
            }
        }
        // (the picture's regions: its pixels not lead, joined side to side)
        let mut region = vec![u32::MAX; iw * ih];
        let mut count = 0u32;
        for start in 0..iw * ih {
            if lines[start] || region[start] != u32::MAX {
                continue;
            }
            let mut stack = vec![start];
            region[start] = count;
            while let Some(k) = stack.pop() {
                let (x, y) = (k % iw, k / iw);
                for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                    if nx < iw && ny < ih && !lines[nx + iw * ny] && region[nx + iw * ny] == u32::MAX {
                        region[nx + iw * ny] = count;
                        stack.push(nx + iw * ny);
                    }
                }
            }
            count += 1;
        }
        // (each cell's region at its middle, and its piece)
        let mut meets: std::collections::HashMap<(u32, u32), usize> = Default::default();
        let mut of_region = vec![0usize; count as usize];
        let mut of_piece = vec![0usize; picture.colour.len()];
        for cy in 0..picture.h {
            for cx in 0..picture.w {
                let p = picture.piece[cx + picture.w * cy];
                if p == OUTSIDE {
                    continue;
                }
                of_piece[p as usize] += 1;
                if let Some(r) = pixel_of(cx as f64 + 0.5, cy as f64 + 0.5).map(|k| region[k]).filter(|r| *r != u32::MAX) {
                    of_region[r as usize] += 1;
                    *meets.entry((r, p)).or_default() += 1;
                }
            }
        }
        let main = (4.0 * brickloft_core::glass::pictorial::options(simplify, 1).least) as usize;
        let mut best = vec![(0usize, 0u32); count as usize];
        for ((r, p), n) in &meets {
            if *n > best[*r as usize].0 {
                best[*r as usize] = (*n, *p);
            }
        }
        let (mut iou, mut weight, mut shapes) = (0.0, 0.0, 0);
        for r in 0..count as usize {
            if of_region[r] >= main {
                let (both, p) = best[r];
                let one = both as f64 / (of_region[r] + of_piece[p as usize] - both) as f64;
                iou += one * of_region[r] as f64;
                weight += of_region[r] as f64;
                shapes += 1;
            }
        }
        let iou = iou / weight.max(1.0);
        // [traced] (the same against the tracing, before any brick: each sample's piece, so that what the tracing loses
        // and what the laying in bricks loses are told apart)
        let traced_iou = {
            let t = brickloft_core::glass::pictorial::traced(&source, brickloft_core::glass::picture_across(&spec), &canvas, &spec.glass.unwrap()).unwrap();
            let s = t.sub as f64;
            let mut meets: std::collections::HashMap<(u32, u32), usize> = Default::default();
            let (mut of_region, mut of_piece) = (vec![0usize; count as usize], std::collections::HashMap::<u32, usize>::new());
            for k in 0..t.gw * t.gh {
                let Some(p) = t.piece[k] else { continue };
                *of_piece.entry(p).or_default() += 1;
                if let Some(r) = pixel_of(((k % t.gw) as f64 + 0.5) / s, ((k / t.gw) as f64 + 0.5) / s).map(|k| region[k]).filter(|r| *r != u32::MAX) {
                    of_region[r as usize] += 1;
                    *meets.entry((r, p)).or_default() += 1;
                }
            }
            let mut best = vec![(0usize, 0u32); count as usize];
            for ((r, p), n) in &meets {
                if *n > best[*r as usize].0 {
                    best[*r as usize] = (*n, *p);
                }
            }
            let (mut iou, mut weight) = (0.0, 0.0);
            let cells_main = main as f64 * s * s;
            for r in 0..count as usize {
                if of_region[r] as f64 >= cells_main {
                    let (both, p) = best[r];
                    iou += both as f64 / (of_region[r] + of_piece.get(&p).copied().unwrap_or(0) - both) as f64 * of_region[r] as f64;
                    weight += of_region[r] as f64;
                }
            }
            iou / weight.max(1.0)
        };
        let iou_note = format!("traced at IoU {traced_iou:.2}, ");
        // [/traced]
        // (saturated colour kept: of the cells whose place in the picture is saturated glass, the share whose glass in
        // the window is of the same hue family; cells under the lead at their middle are not counted)
        let (mut saturated, mut kept) = (0usize, 0usize);
        for cy in 0..picture.h {
            for cx in 0..picture.w {
                let Some(k) = pixel_of(cx as f64 + 0.5, cy as f64 + 0.5) else { continue };
                let (Some(c), Some(d)) = (picture.colour_at(cx, cy).filter(|c| *c != 0), picture.dark(cx as f64 + 0.5, cy as f64 + 0.5)) else { continue };
                if lines[k] || d <= 0.0 || !source.shape().holds((k % iw) as f64 + 0.5, (k / iw) as f64 + 0.5) {
                    continue;
                }
                let p = source.image.at(k % iw, k / iw);
                if let Some(f) = hue_family(oklab([p[0] as f32, p[1] as f32, p[2] as f32]), SATURATED) {
                    saturated += 1;
                    let g = palette[c as usize - 1];
                    kept += (hue_family(oklab([g[0] as f32, g[1] as f32, g[2] as f32]), 0.04) == Some(f)) as usize;
                }
            }
        }
        let survival = kept as f64 / saturated.max(1) as f64;
        let cell = scale * view.per as f64;
        let (pieces, bits, specks, lead) = measure(&bricks, TILE, 0, cell);
        println!("{name}: face {design:?}, picture {} by {}, {pieces} pieces ({} in the picture), {bits} bits of lead, {specks} specks, lead {:.0}% of the window ({:.0}% of the picture's glass), {shapes} main shapes at IoU {iou:.2} ({iou_note}bricks), saturated colour kept {:.0}% of {saturated} cells, {} colours, {:.1} ms to convert, {} bricks", glass.w, glass.h, picture.colour.len(), 100.0 * lead, 100.0 * source_lead, 100.0 * survival, palette.len(), took.as_secs_f64() * 1000.0, built.bricks.len());
        // the picture, the glass found in it outlined
        let (mut shown_tile, [sx, sy, ss]) = tile_of(&shown);
        let small = shown.shrunk(brickloft_core::glass::pictorial::KEPT);
        // (the glass's outline fitted, in cyan)
        let found = brickloft_core::glass::crop::shape(&small);
        for py in 0..TILE {
            for px in 0..TILE {
                let (x, y) = ((px as f64 + 0.5 - sx) / ss * small.w as f64 / shown.w as f64, (py as f64 + 0.5 - sy) / ss * small.h as f64 / shown.h as f64);
                let d = 2.0 * small.w as f64 / shown.w as f64 / ss;
                if x >= 0.0 && y >= 0.0 && x < small.w as f64 && y < small.h as f64 && found.holds(x, y) && [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d)].iter().any(|(dx, dy)| !found.holds(x + dx, y + dy)) {
                    shown_tile[px + TILE * py] = [40, 220, 255];
                }
            }
        }
        if let Some(b) = brickloft_core::glass::crop::glass_box(&small) {
            let (x0, y0, x1, y1) = ((sx + b[0] * shown.w as f64 * ss) as usize, (sy + b[1] * shown.h as f64 * ss) as usize, ((sx + b[2] * shown.w as f64 * ss) as usize).min(TILE - 1), ((sy + b[3] * shown.h as f64 * ss) as usize).min(TILE - 1));
            for t in 0..3 {
                for x in x0..=x1 {
                    shown_tile[x + TILE * (y0 + t).min(TILE - 1)] = RED;
                    shown_tile[x + TILE * y1.saturating_sub(t)] = RED;
                }
                for y in y0..=y1 {
                    shown_tile[(x0 + t).min(TILE - 1) + TILE * y] = RED;
                    shown_tile[x1.saturating_sub(t) + TILE * y] = RED;
                }
            }
        }
        let mut pair = vec![[255u8; 3]; sw * TILE];
        for y in 0..TILE {
            pair[sw * y..sw * y + TILE].copy_from_slice(&shown_tile[TILE * y..TILE * (y + 1)]);
            pair[sw * y + TILE + 8..sw * y + 2 * TILE + 8].copy_from_slice(&bricks[TILE * y..TILE * (y + 1)]);
            pair[sw * y + 2 * TILE + 16..sw * y + 3 * TILE + 16].copy_from_slice(&close[TILE * y..TILE * (y + 1)]);
            pair[sw * y + 3 * TILE + 24..sw * (y + 1)].copy_from_slice(&drawn[TILE * y..TILE * (y + 1)]);
        }
        save(&format!("{out}/pair-{name}.png"), sw, TILE, &pair);
        pairs.push(pair);
    }
    // the contact sheet: a pair a row
    let rows = pairs.len();
    let (cw, ch) = (sw, rows * TILE + rows.saturating_sub(1) * 16);
    let mut sheet = vec![[255u8; 3]; cw * ch];
    for (k, pair) in pairs.iter().enumerate() {
        let cy = k * (TILE + 16);
        for y in 0..TILE {
            sheet[cw * (cy + y)..cw * (cy + y) + sw].copy_from_slice(&pair[sw * y..sw * (y + 1)]);
        }
    }
    save(&format!("{out}/contact-sheet.png"), cw, ch, &sheet);
}
