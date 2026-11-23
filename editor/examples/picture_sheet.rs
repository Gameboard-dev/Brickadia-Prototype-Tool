//! The contact sheet of stained glass drawn from pictures, with no editor:
//! each picture made into a window (a round one for a square picture, a
//! pointed arch for a tall one) and its bricks seen straight on beside the
//! picture, with what was measured written under each.
//!
//!   cargo run --release -p brickloft-editor --example picture_sheet -- OUT_DIR PICTURE.png [PICTURE.png ...]
//!   cargo run --release -p brickloft-editor --example picture_sheet -- --likeness OUT_DIR PICTURE.png [...]
//!
//! The first writes `contact-sheet.png` in OUT_DIR and prints the
//! measures (and writes them to `metrics.txt`): for every picture its
//! window at 100 and at 200 across; the first picture at Detail 20, 12 and
//! 4; a close-up of a curved edge cut on the slant beside the same edge in
//! cubes alone; and a window too small for its picture, with its note.
//! Each window's likeness to its picture is the structural similarity of
//! the bricks seen from the front, four points a cell, against the picture
//! at those points (`pixels::ssim`, the mean of red, green and blue).
//!
//! `--likeness` writes `likeness.png`, each picture made into cells at a
//! ladder of sizes with each size's likeness (`pictorial::likeness`) under
//! it, and prints the least size across for a ladder of thresholds: the
//! pictures the threshold `pictorial::FAITHFUL` was chosen from.
//!
//! The pictures are only read, never written anywhere.

use brickloft_core::curves::ArchType;
use brickloft_core::glass::front::Front;
use brickloft_core::glass::pictorial::{self, Source};
use brickloft_core::glass::pixels::{self, area_mean, encode};
use brickloft_core::glass::stained::Subject;
use brickloft_core::glass::{face_box, settle, slants, Glass, Kind};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, Built, Form, Legs, Spec};
use brickloft_core::DVec3;
use std::fmt::Write as _;
use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;

/// Pixels along a side of a tile.
const TILE: usize = 400;
const WALL: [u8; 3] = [236, 232, 224];
const LEAD: [u8; 3] = [36, 34, 38];
const INK: [u8; 3] = [20, 20, 24];
/// The height of a line of text under a row, and the scale of its letters.
const LINE: usize = 22;
const LETTER: usize = 3;

fn save(path: &str, w: usize, h: usize, pixels: &[[u8; 3]]) {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path).unwrap()), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels.iter().flatten().copied().collect::<Vec<u8>>()).unwrap();
}

/// A picture of pixels, rows from the top.
#[derive(Clone)]
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![[255; 3]; w * h] }
    }

    /// `other` laid on this with its top left at `(x, y)`.
    fn put(&mut self, other: &Canvas, x: usize, y: usize) {
        for j in 0..other.h.min(self.h.saturating_sub(y)) {
            for i in 0..other.w.min(self.w.saturating_sub(x)) {
                self.px[x + i + self.w * (y + j)] = other.px[i + other.w * j];
            }
        }
    }

    /// `text` in letters [`LETTER`] times the font's, its top left at `(x, y)`.
    fn write(&mut self, text: &str, x: usize, y: usize) {
        let mut at = x;
        for c in text.chars() {
            let bits = glyph(c.to_ascii_uppercase());
            for (k, b) in bits.chars().enumerate() {
                if b == '1' {
                    for dy in 0..LETTER {
                        for dx in 0..LETTER {
                            let (px, py) = (at + (k % 3) * LETTER + dx, y + (k / 3) * LETTER + dy);
                            if px < self.w && py < self.h {
                                self.px[px + self.w * py] = INK;
                            }
                        }
                    }
                }
            }
            at += 4 * LETTER;
        }
    }
}

/// A letter of a 3 by 5 font, row by row.
fn glyph(c: char) -> &'static str {
    match c {
        'A' => "010101111101101", 'B' => "110101110101110", 'C' => "011100100100011", 'D' => "110101101101110", 'E' => "111100110100111",
        'F' => "111100110100100", 'G' => "011100101101011", 'H' => "101101111101101", 'I' => "111010010010111", 'J' => "001001001101010",
        'K' => "101101110101101", 'L' => "100100100100111", 'M' => "101111111101101", 'N' => "110101101101101", 'O' => "010101101101010",
        'P' => "110101110100100", 'Q' => "010101101110011", 'R' => "110101110101101", 'S' => "011100010001110", 'T' => "111010010010010",
        'U' => "101101101101111", 'V' => "101101101101010", 'W' => "101101111111101", 'X' => "101101010101101", 'Y' => "101101010010010",
        'Z' => "111001010100111", '0' => "111101101101111", '1' => "010110010010111", '2' => "110001010100111", '3' => "110001010001110",
        '4' => "101101111001001", '5' => "111100110001110", '6' => "011100111101111", '7' => "111001010010010", '8' => "111101111101111",
        '9' => "111101111001110", '.' => "000000000000010", ',' => "000000000010100", ':' => "000010000010000", '%' => "101001010100101",
        '-' => "000000111000000", '/' => "001001010100100", '(' => "010100100100010", ')' => "010001001001010", '=' => "000111000111000",
        '\'' => "010010000000000", _ => "000000000000000",
    }
}

/// `text` broken into lines of at most `most` letters.
fn wrapped(text: &str, most: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().unwrap();
        if !line.is_empty() && line.len() + 1 + word.len() > most {
            lines.push(word.to_string());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

/// The window for a picture of aspect `tall` (height over width), about
/// `across` cells across, at Detail `detail`.
fn window(tall: f64, across: f64, detail: i32) -> Spec {
    let glass = Glass { kind: Kind::Stained, subject: Subject::Image, detail, ..Glass::DEFAULT };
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

/// A window of `spec` given the picture `bytes`: the window, settled (a
/// picture too fine for it refused, with its note), and the picture.
fn with_picture(mut spec: Spec, bytes: &[u8]) -> (Spec, Option<String>, Arc<Source>) {
    let source = Arc::new(brickloft_editor::image_file::source(bytes, face_box(&spec).unwrap(), None, None).unwrap());
    spec.picture.source = Some(source.clone());
    let note = settle(&mut spec);
    (spec, note, source)
}

/// A built window seen from the front, `per` points a cell, as a picture
/// (rows from the top): each point its brick's own colour, the frame lead,
/// coloured pieces in the stained set's colours; and which points are the
/// picture's glass.
fn seen(built: &Built, per: usize) -> (Canvas, Vec<bool>, Front) {
    let view = Front::of(built, 1, per);
    let set = brickloft_editor::paint::palette("stained glass");
    let mut out = Canvas { w: view.w, h: view.h, px: vec![WALL; view.w * view.h] };
    let mut glass = vec![false; view.w * view.h];
    for y in 0..view.h {
        for x in 0..view.w {
            let k = x + view.w * y;
            let row = x + view.w * (view.h - 1 - y);
            out.px[row] = match (view.tint[k], view.shade[k]) {
                (Some(t), _) => {
                    glass[row] = true;
                    t
                }
                (None, Some(0)) => LEAD,
                (None, Some(s)) => { let c = set[s as usize % set.len()]; [c[0], c[1], c[2]] }
                (None, None) => WALL,
            };
        }
    }
    (out, glass, view)
}

/// `picture` scaled to fit a `w` by `h` tile (nearest point), centred.
fn fitted(picture: &Canvas, w: usize, h: usize) -> Canvas {
    let scale = (w as f64 / picture.w.max(1) as f64).min(h as f64 / picture.h.max(1) as f64);
    let (ox, oy) = ((w as f64 - picture.w as f64 * scale) / 2.0, (h as f64 - picture.h as f64 * scale) / 2.0);
    let mut out = Canvas { w, h, px: vec![[255; 3]; w * h] };
    for py in 0..h {
        for px in 0..w {
            let (x, y) = ((px as f64 + 0.5 - ox) / scale, (py as f64 + 0.5 - oy) / scale);
            if x >= 0.0 && y >= 0.0 && (x as usize) < picture.w && (y as usize) < picture.h {
                out.px[px + w * py] = picture.px[x as usize + picture.w * y as usize];
            }
        }
    }
    out
}

/// The picture as the window's glass covers it, at the points of the
/// view `seen` gives (its glass `glass`): each point the mean of the
/// picture it covers, the points that are not glass left as the view has
/// them. The glass's box is the face the picture covers, centred (see
/// `pictorial::place`).
fn source_at(source: &Source, view: &Canvas, glass: &[bool], per: usize) -> Canvas {
    let (mut lo, mut hi) = ([usize::MAX; 2], [0usize; 2]);
    for (k, g) in glass.iter().enumerate() {
        if *g {
            let (x, y) = (k % view.w, k / view.w);
            lo = [lo[0].min(x), lo[1].min(y)];
            hi = [hi[0].max(x + 1), hi[1].max(y + 1)];
        }
    }
    let mut out = view.clone();
    if lo[0] == usize::MAX {
        return out;
    }
    let (iw, ih) = (source.image.w, source.image.h);
    // (cells of the face, from the points: the face is whole cells, so its box is too)
    let (fw, fh) = ((hi[0] - lo[0]) as f64 / per as f64, (hi[1] - lo[1]) as f64 / per as f64);
    let px_cell = (iw as f64 / fw).min(ih as f64 / fh);
    let (cx, cy) = ((lo[0] + hi[0]) as f64 / 2.0, (lo[1] + hi[1]) as f64 / 2.0);
    let step = px_cell / per as f64;
    let light = source.light();
    for (k, g) in glass.iter().enumerate() {
        if *g {
            let (x, y) = ((k % view.w) as f64, (k / view.w) as f64);
            let p = [iw as f64 / 2.0 + (x - cx) * step, ih as f64 / 2.0 + (y - cy) * step];
            out.px[k] = area_mean(light, iw, ih, p, [p[0] + step, p[1] + step]).map(encode);
        }
    }
    out
}

/// The structural similarity of two views of a window, the mean of red,
/// green and blue.
fn likeness(a: &Canvas, b: &Canvas) -> f64 {
    (0..3).map(|k| pixels::ssim(&a.px.iter().map(|p| p[k] as f32 / 255.0).collect::<Vec<_>>(), &b.px.iter().map(|p| p[k] as f32 / 255.0).collect::<Vec<_>>(), a.w, a.h)).sum::<f64>() / 3.0
}

/// What is measured of a window: its likeness to its picture, its bricks,
/// and the share of its glass's cells cut on the slant (cells showing two
/// colours of glass), as a line.
fn measured(built: &Built, source: &Source) -> (String, Canvas, Canvas) {
    const PER: usize = 4;
    let (view, glass, _) = seen(built, PER);
    let truth = source_at(source, &view, &glass, PER);
    let (cw, ch) = (view.w / PER, view.h / PER);
    let (mut cells, mut split) = (0usize, 0usize);
    for cy in 0..ch {
        for cx in 0..cw {
            let mut colours: Vec<[u8; 3]> = Vec::new();
            for j in 0..PER {
                for i in 0..PER {
                    let k = cx * PER + i + view.w * (cy * PER + j);
                    if glass[k] && !colours.contains(&view.px[k]) {
                        colours.push(view.px[k]);
                    }
                }
            }
            cells += !colours.is_empty() as usize;
            split += (colours.len() >= 2) as usize;
        }
    }
    let line = format!("ssim {:.3}, {} bricks, {:.1}% of cells cut on the slant", likeness(&view, &truth), built.bricks.len(), 100.0 * split as f64 / cells.max(1) as f64);
    (line, view, truth)
}

fn build(spec: &Spec) -> Built {
    build_with(spec, false, Threads::available()).unwrap()
}

fn name_of(path: &str) -> String {
    std::path::Path::new(path).file_stem().unwrap().to_string_lossy().to_string()
}

/// The pictures made into cells at a ladder of sizes, each with its
/// likeness, and the least size across for a ladder of thresholds.
fn ladder(out: &str, pictures: &[String]) {
    const SIZES: [i32; 8] = [30, 45, 60, 80, 100, 140, 200, 280];
    const CELL_TILE: usize = 220;
    let mut sheet = Canvas::new(SIZES.len() * (CELL_TILE + 8) + 300, pictures.len() * (CELL_TILE + LINE + 8));
    for (row, path) in pictures.iter().enumerate() {
        let bytes = std::fs::read(path).unwrap();
        let image = brickloft_editor::image_file::decode(&bytes).unwrap().shrunk(pictorial::KEPT);
        let tall = image.h as f64 / image.w as f64;
        let face = if tall > 1.25 { [100, (100.0 * tall).round() as i32] } else { [100, 100] };
        let source = Source::new(Vec::new(), image, face, face, None);
        let y0 = row * (CELL_TILE + LINE + 8);
        let mut line = format!("{}: likeness", name_of(path));
        for (k, &across) in SIZES.iter().enumerate() {
            let f = if face[0] <= face[1] { [across, (across as f64 * face[1] as f64 / face[0] as f64).round() as i32] } else { [across, across] };
            let l = pictorial::likeness(&source, f);
            let _ = write!(line, " {across}:{l:.3}");
            // (the cells, as `likeness` makes them)
            let (iw, ih) = (source.image.w, source.image.h);
            let per = (iw as f64 / f[0] as f64).min(ih as f64 / f[1] as f64);
            let (x0, y0p) = ((iw as f64 - f[0] as f64 * per) / 2.0, (ih as f64 - f[1] as f64 * per) / 2.0);
            let mut cells = Canvas { w: f[0] as usize, h: f[1] as usize, px: Vec::new() };
            for y in 0..f[1] as usize {
                for x in 0..f[0] as usize {
                    let p = [x0 + x as f64 * per, y0p + y as f64 * per];
                    cells.px.push(area_mean(source.light(), iw, ih, p, [p[0] + per, p[1] + per]).map(encode));
                }
            }
            sheet.put(&fitted(&cells, CELL_TILE, CELL_TILE), k * (CELL_TILE + 8), y0);
            sheet.write(&format!("{across}: {l:.2}"), k * (CELL_TILE + 8) + 4, y0 + CELL_TILE + 4);
        }
        let mut needs = String::new();
        for t in [0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8] {
            let s = Source::new(Vec::new(), source.image.clone(), face, face, None);
            let _ = write!(needs, " {t}: {}", least_at(&s, face, t));
        }
        println!("{line}\n  least across at a likeness of{needs}");
    }
    save(&format!("{out}/likeness.png"), sheet.w, sheet.h, &sheet.px);
}

/// The least size across at which `source` reaches the likeness `t`, by a
/// walk up in steps of 5.
fn least_at(source: &Source, face: [i32; 2], t: f64) -> i32 {
    (20..=640).step_by(5).find(|&a| pictorial::likeness(source, if face[0] <= face[1] { [a, (a as f64 * face[1] as f64 / face[0] as f64).round() as i32] } else { [a, a] }) >= t).unwrap_or(640)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--likeness") {
        std::fs::create_dir_all(&args[1]).unwrap();
        return ladder(&args[1], &args[2..]);
    }
    let out = args.first().expect("an output folder").clone();
    let pictures = &args[1..];
    std::fs::create_dir_all(&out).unwrap();
    let mut metrics = String::new();
    let gap = 8;
    let text_rows = 3;
    let row_h = TILE + text_rows * LINE + gap;
    let rows = pictures.len() + 3;
    let mut sheet = Canvas::new(4 * (TILE + gap), rows * row_h + 2 * LINE);
    // (each picture: the picture as its window covers it, the window at 100 and at 200)
    for (row, path) in pictures.iter().enumerate() {
        let bytes = std::fs::read(path).unwrap();
        let image = brickloft_editor::image_file::decode(&bytes).unwrap();
        let tall = image.h as f64 / image.w as f64;
        let y0 = row * row_h;
        let name = name_of(path);
        sheet.write(&name, 4, y0 + TILE + 4);
        for (k, across) in [100.0, 200.0].into_iter().enumerate() {
            let (spec, note, source) = with_picture(window(tall, across, Glass::DEFAULT.detail), &bytes);
            let started = std::time::Instant::now();
            let built = build(&spec);
            let took = started.elapsed().as_secs_f64() * 1000.0;
            let (line, view, truth) = measured(&built, &source);
            if k == 0 {
                sheet.put(&fitted(&truth, TILE, TILE), 0, y0);
            }
            sheet.put(&fitted(&view, TILE, TILE), (k + 1) * (TILE + gap), y0);
            let timed = std::time::Instant::now();
            let needs = pictorial::least_across(&source, face_box(&spec).unwrap());
            let needs_ms = timed.elapsed().as_secs_f64() * 1000.0;
            let said = note.map(|n| format!(" REFUSED: {n}")).unwrap_or_default();
            sheet.write(&format!("{across}: {line}"), (k + 1) * (TILE + gap), y0 + TILE + 4);
            sheet.write(&format!("needs {needs} across"), (k + 1) * (TILE + gap), y0 + TILE + 4 + LINE);
            let _ = writeln!(metrics, "{name} at {across}: face {:?}, {line}, needs {needs} across (found in {needs_ms:.0} ms), built in {took:.0} ms{said}", face_box(&spec).unwrap());
        }
    }
    // (the first picture at Detail 20, 12 and 4, at 200 across)
    let first = std::fs::read(&pictures[0]).unwrap();
    let tall = { let i = brickloft_editor::image_file::decode(&first).unwrap(); i.h as f64 / i.w as f64 };
    let y0 = pictures.len() * row_h;
    sheet.write(&format!("{}: detail 20, 12, 4", name_of(&pictures[0])), 4, y0 + TILE + 4);
    for (k, detail) in [20, 12, 4].into_iter().enumerate() {
        let (spec, _, source) = with_picture(window(tall, 200.0, detail), &first);
        let built = build(&spec);
        let (line, view, truth) = measured(&built, &source);
        if k == 0 {
            sheet.put(&fitted(&truth, TILE, TILE), 0, y0);
        }
        sheet.put(&fitted(&view, TILE, TILE), (k + 1) * (TILE + gap), y0);
        for (j, l) in wrapped(&format!("detail {detail}: {line}"), 32).iter().enumerate() {
            sheet.write(l, (k + 1) * (TILE + gap), y0 + TILE + 4 + j * LINE);
        }
        let _ = writeln!(metrics, "{} at 200, detail {detail}: {line}", name_of(&pictures[0]));
    }
    // (a curved edge close up: the picture, the window cut on the slant, the same window in cubes alone)
    let y0 = (pictures.len() + 1) * row_h;
    let (spec, _, source) = with_picture(window(tall, 100.0, Glass::DEFAULT.detail), &first);
    let cut = build(&spec);
    let cubes = slants::without(|| build_with(&spec, false, Threads::ONE).unwrap());
    const ZOOM_PER: usize = 12;
    let (cut_view, glass, _) = seen(&cut, ZOOM_PER);
    let (cube_view, _, _) = seen(&cubes, ZOOM_PER);
    let truth = source_at(&source, &cut_view, &glass, ZOOM_PER);
    // (a square a third of the window across, about the middle a little up and left, where the rose's petals curve)
    let side = cut_view.w / 3;
    let (zx, zy) = (cut_view.w / 2 - side / 2 - cut_view.w / 10, cut_view.h / 2 - side / 2 - cut_view.h / 10);
    let crop = |c: &Canvas| Canvas { w: side, h: side, px: (0..side * side).map(|k| c.px[zx + k % side + c.w * (zy + k / side)]).collect() };
    for (k, (c, label)) in [(&truth, "the picture"), (&cut_view, "cut on the slant"), (&cube_view, "cubes alone")].into_iter().enumerate() {
        sheet.put(&fitted(&crop(c), TILE, TILE), k * (TILE + gap), y0);
        sheet.write(label, k * (TILE + gap), y0 + TILE + 4);
    }
    let _ = writeln!(metrics, "close-up at 100: {} bricks cut on the slant, {} in cubes alone", cut.bricks.len(), cubes.bricks.len());
    // (a window too small for its picture: the most detailed picture at 40 across)
    let y0 = (pictures.len() + 2) * row_h;
    let small_path = pictures.iter().max_by_key(|p| { let b = std::fs::read(p).unwrap(); let (s, _, src) = with_picture(window(1.0, 100.0, 16), &b); pictorial::least_across(&src, face_box(&s).unwrap()) }).unwrap();
    let bytes = std::fs::read(small_path).unwrap();
    let tall = { let i = brickloft_editor::image_file::decode(&bytes).unwrap(); i.h as f64 / i.w as f64 };
    let (spec, note, source) = with_picture(window(tall, 40.0, Glass::DEFAULT.detail), &bytes);
    let built = build(&spec);
    let (view, _, _) = seen(&built, 8);
    let whole = source.image.clone();
    let shown = Canvas { w: whole.w, h: whole.h, px: (0..whole.w * whole.h).map(|k| whole.at(k % whole.w, k / whole.w)).collect() };
    sheet.put(&fitted(&shown, TILE, TILE), 0, y0);
    sheet.put(&fitted(&view, TILE, TILE), TILE + gap, y0);
    let note = note.unwrap_or_else(|| "no note".into());
    for (j, l) in wrapped(&note, 64).iter().enumerate() {
        sheet.write(l, 2 * (TILE + gap), y0 + j * LINE);
    }
    sheet.write(&format!("{} at 40 across", name_of(small_path)), 4, y0 + TILE + 4);
    let _ = writeln!(metrics, "{} at 40: {note}", name_of(small_path));
    print!("{metrics}");
    std::fs::write(format!("{out}/metrics.txt"), &metrics).unwrap();
    save(&format!("{out}/contact-sheet.png"), sheet.w, sheet.h, &sheet.px);
}
