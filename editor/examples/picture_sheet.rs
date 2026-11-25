//! The contact sheet of the Canvas's pictures, with no editor: each
//! picture laid on a Canvas (a round one for a square picture, a
//! pointed arch for a tall one) and its bricks seen straight on beside the
//! picture, with what was measured written under each.
//!
//!   cargo run --release -p brickloft-editor --example picture_sheet -- OUT_DIR PICTURE.png [PICTURE.png ...]
//!   cargo run --release -p brickloft-editor --example picture_sheet -- --likeness OUT_DIR PICTURE.png [...]
//!
//! The first writes `contact-sheet.png` in OUT_DIR and prints the
//! measures (and writes them to `metrics.txt`): for every picture its
//! window at 100 and at 200 across; the first picture at Detail 20, 12 and
//! 4; a window too small for its picture, with its note; and a close-up of
//! a curved edge of the first picture's window at 200 across, cut on the
//! slant beside the same edge in cubes alone, 15 pixels a cell, also on
//! its own as `close-up.png`.
//! Each window's likeness to its picture is the structural similarity of
//! the bricks seen from the front, four points a cell, against the picture
//! at those points (`pixels::ssim`, the mean of red, green and blue). A
//! window smaller than its picture keeps all its shapes at is built
//! coarser, and its note is written beside it.
//!
//! `--bricks FILE` writes each window's bricks as a number a line, to show
//! that two versions of the converter lay the same bricks, and prints how
//! long each part took (see `bricks`).
//!
//! `--likeness` writes `likeness.png`, each picture made into cells at a
//! ladder of sizes with each size's likeness (`picture::likeness`) under
//! it, and prints the least size across for a ladder of thresholds: the
//! pictures the threshold `picture::FAITHFUL` was chosen from.
//!
//! `--montage OUT COLUMNS WIDTH SHEETS` lays sheets written by the other
//! modes side by side in one picture (see `montage`).
//!
//! `--grid OUT DETAILS [--style S] [--shapes S] [--across 34,100,200]
//! PICTURES` lays each picture at each Detail (or Block size, in Pixels)
//! and size (see `grid`); its measures include the colour error
//! (`colour_error`). `--time PICTURE SHAPES...` times a fresh fit (see
//! `time`). `--mirror IN OUT` writes IN's left half and its mirror image.
//!
//! The pictures are only read, never written anywhere.

use brickloft_core::curves::ArchType;
use brickloft_core::glass::front::Front;
use brickloft_core::canvas::picture::{self, Source};
use brickloft_core::canvas::pixels::{self, area_mean, encode};
use brickloft_core::canvas::{face_box, Canvas as Settings, Style};
use brickloft_core::spec::settle_orders as settle;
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
/// The most lines of text under a tile.
const TEXT_LINES: usize = 4;
/// Pixels along a side of a close-up's tile, and the points a cell of the
/// window is drawn at in it: 40 cells of a window 200 across, each cell
/// 15 pixels, so that each ramp's slope can be seen.
const CLOSE: usize = 600;
const CLOSE_PER: usize = 15;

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

    /// `text` under a tile whose top left is `(x, y)`, wrapped to the
    /// tile's width so that it never runs into the next column, at most
    /// [`TEXT_LINES`] lines.
    fn label(&mut self, text: &str, x: usize, y: usize) {
        for (j, l) in wrapped(text, TILE / (4 * LETTER)).iter().take(TEXT_LINES).enumerate() {
            self.write(l, x, y + j * LINE);
        }
    }
}

/// An image as a picture of pixels.
fn whole(image: &brickloft_core::canvas::pixels::Image) -> Canvas {
    Canvas { w: image.w, h: image.h, px: (0..image.w * image.h).map(|k| image.at(k % image.w, k / image.w)).collect() }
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

/// The Canvas's settings the sheet lays its windows with, but for the
/// style's slider: as a Canvas starts, or the style and shapes `--grid` is
/// given (`--style pixels|geometrize`, `--shapes WORD`, the save's words).
static LAID: std::sync::OnceLock<Settings> = std::sync::OnceLock::new();

/// The settings the sheet lays with.
fn laid() -> Settings {
    *LAID.get_or_init(|| Settings::DEFAULT)
}

/// The style's slider as a Canvas starts: Block size in Pixels, Detail in
/// Geometrize.
fn usual() -> i32 {
    match laid().style {
        Style::Pixels => laid().block,
        Style::Geometrize => laid().detail,
    }
}

/// The window for a picture of aspect `tall` (height over width), about
/// `across` cells across, its style's slider at `value`: Block size in
/// Pixels, Detail in Geometrize.
fn window(tall: f64, across: f64, value: i32) -> Spec {
    let canvas = match laid().style {
        Style::Pixels => Settings { block: value, ..laid() },
        Style::Geometrize => Settings { detail: value, ..laid() },
    };
    if tall > 1.25 {
        // a pointed arch: its feet `half` either side, springing so that the whole is `tall` times as high as wide
        let half = across / 2.0;
        let rise = 1.6 * half;
        let spring = (tall * across - rise).max(4.0) + 0.5;
        Spec { form: Form::Arch(ArchType::Pointed), points: vec![DVec3::new(-half - 0.5, 0.5, spring), DVec3::new(half + 0.5, 0.5, spring)], rise: Some(rise), thick: 3.0, depth: 3, fill: true, legs: Some(Legs { ground: 0.0, ..Legs::default() }), canvas: Some(canvas), ..Spec::default() }
    } else {
        let r = across / 2.0;
        Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, r + 0.5)], radius: r, depth: 3, fill: true, plane: 1, canvas: Some(canvas), ..Spec::default() }
    }
}

/// A window of `spec` given the picture `bytes`: the window, settled; the
/// note said of it, if any (a window smaller than its picture keeps all
/// its shapes at is built coarser and says so, once the size is found,
/// which here is waited for); and the picture.
fn with_picture(mut spec: Spec, bytes: &[u8]) -> (Spec, Option<String>, Arc<Source>) {
    let source = Arc::new(brickloft_editor::image_file::source(bytes, face_box(&spec).unwrap(), None, None).unwrap());
    spec.picture.source = Some(source.clone());
    let settled = settle(&mut spec);
    picture::least_across(&source, face_box(&spec).unwrap(), Threads::available());
    let note = settled.or_else(|| brickloft_core::canvas::picture_notice(&spec));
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
    // (a point on the diagonal of a cut, which neither of its two halves holds, as `Front` samples each brick at its
    // points' middles, a square box's along its diagonal: given the point beside it, so that the picture's cuts do
    // not show as faint lines of the wall across every tile, and across the picture's own tile, which takes its
    // points from here; a point between glass on both sides along a row or a column is such a point)
    for y in 0..view.h {
        for x in 0..view.w {
            let k = x + view.w * y;
            if glass[k] || out.px[k] != WALL {
                continue;
            }
            let along = (x > 0 && x + 1 < view.w && glass[k - 1] && glass[k + 1]).then(|| k - 1);
            let across = (y > 0 && y + 1 < view.h && glass[k - view.w] && glass[k + view.w]).then(|| k - view.w);
            if let Some(from) = along.or(across) {
                (out.px[k], glass[k]) = (out.px[from], true);
            }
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
/// `picture::place`).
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

/// How far the colours of a window's glass `view` are from its picture
/// `truth` (both `per` points a cell), in Oklab, where 0.02 is about the
/// least difference seen: point by point, the mean lightness and the mean
/// chroma of the glass less the picture's (below 0: darker, duller); and
/// over blocks 8 cells square, each the mean of its glass in linear light,
/// as the eye mixes an area from afar, the same two and the mean colour
/// difference, which leave out where an edge lies and keep only whether
/// an area is the picture's colour.
fn colour_error(view: &Canvas, truth: &Canvas, glass: &[bool], per: usize) -> [f64; 5] {
    let lab = |c: [u8; 3]| pixels::oklab(c.map(pixels::linear));
    let chroma = |l: [f32; 3]| (l[1] as f64).hypot(l[2] as f64);
    let (mut dl, mut dc, mut n) = (0f64, 0f64, 0usize);
    for k in (0..glass.len()).filter(|&k| glass[k]) {
        let (a, b) = (lab(view.px[k]), lab(truth.px[k]));
        dl += (a[0] - b[0]) as f64;
        dc += chroma(a) - chroma(b);
        n += 1;
    }
    let side = 8 * per;
    let (mut bl, mut bc, mut de, mut blocks) = (0f64, 0f64, 0f64, 0usize);
    for by in 0..view.h.div_ceil(side) {
        for bx in 0..view.w.div_ceil(side) {
            let (mut sa, mut sb, mut m) = ([0f64; 3], [0f64; 3], 0usize);
            for y in by * side..((by + 1) * side).min(view.h) {
                for x in bx * side..((bx + 1) * side).min(view.w) {
                    let k = x + view.w * y;
                    if glass[k] {
                        for c in 0..3 {
                            sa[c] += pixels::linear(view.px[k][c]) as f64;
                            sb[c] += pixels::linear(truth.px[k][c]) as f64;
                        }
                        m += 1;
                    }
                }
            }
            // (blocks mostly glass only, so that the frame's edge does not weigh)
            if m * 2 >= side * side {
                let mean = |s: [f64; 3]| pixels::oklab(s.map(|v| (v / m as f64) as f32));
                let (a, b) = (mean(sa), mean(sb));
                bl += (a[0] - b[0]) as f64;
                bc += chroma(a) - chroma(b);
                de += pixels::distance(a, b) as f64;
                blocks += 1;
            }
        }
    }
    let (n, blocks) = (n.max(1) as f64, blocks.max(1) as f64);
    [dl / n, dc / n, bl / blocks, bc / blocks, de / blocks]
}

/// What is measured of a window: its likeness to its picture, its bricks,
/// the share of its glass's cells cut on the slant (cells showing two
/// colours of glass), and its colours against the picture's
/// ([`colour_error`]), as a line.
fn measured(built: &Built, source: &Source) -> (String, Canvas, Canvas) {
    let (line, view, truth, _) = measured_cells(built, source);
    (line, view, truth)
}

/// [`measured`], and the cells of the window's glass.
fn measured_cells(built: &Built, source: &Source) -> (String, Canvas, Canvas, usize) {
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
    let [dl, dc, bl, bc, de] = colour_error(&view, &truth, &glass, PER);
    let line = format!("ssim {:.3}, {} bricks, {:.1}% of cells cut on the slant, dL {dl:+.3} dC {dc:+.3}, dL8 {bl:+.3} dC8 {bc:+.3} dE8 {de:.3}", likeness(&view, &truth), built.bricks.len(), 100.0 * split as f64 / cells.max(1) as f64);
    (line, view, truth, cells)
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
        let image = brickloft_editor::image_file::decode(&bytes).unwrap().shrunk(picture::KEPT, Threads::available());
        let tall = image.h as f64 / image.w as f64;
        let face = if tall > 1.25 { [100, (100.0 * tall).round() as i32] } else { [100, 100] };
        let source = Source::new(Vec::new(), image, face, face, None);
        let y0 = row * (CELL_TILE + LINE + 8);
        let mut line = format!("{}: likeness", name_of(path));
        for (k, &across) in SIZES.iter().enumerate() {
            let f = if face[0] <= face[1] { [across, (across as f64 * face[1] as f64 / face[0] as f64).round() as i32] } else { [across, across] };
            let l = picture::likeness(&source, f);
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
    (20..=640).step_by(5).find(|&a| picture::likeness(source, if face[0] <= face[1] { [a, (a as f64 * face[1] as f64 / face[0] as f64).round() as i32] } else { [a, a] }) >= t).unwrap_or(640)
}

/// A built window's bricks, shades, colours and seams as one number
/// (FNV-1a over their printed form): two builds with the same number laid
/// the same bricks. <https://en.wikipedia.org/wiki/Fowler%E2%80%93Noll%E2%80%93Vo_hash_function>
fn fingerprint(built: &Built) -> u64 {
    let text = format!("{:?}{:?}{:?}{:?}", built.bricks, built.shades, built.colours, built.seams);
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Every picture's window at 100 and 200 across, each at Detail 20, 16, 12
/// and 4: the least size across, the bricks' count and [`fingerprint`] a
/// line each, written to `file`, so that two versions of the converter can
/// be shown to lay the same bricks (compare the files). With the time of
/// each part: the first size check (a picture's least size across, found
/// once per picture and shape) and each build, on all cores as the editor
/// builds, unmeasured (while a slider moves) and measured (once it is let go).
fn bricks(file: &str, pictures: &[String]) {
    let mut out = String::new();
    for path in pictures {
        let bytes = std::fs::read(path).unwrap();
        let image = brickloft_editor::image_file::decode(&bytes).unwrap();
        let tall = image.h as f64 / image.w as f64;
        for across in [100.0, 200.0] {
            let mut spec = window(tall, across, 16);
            let source = Arc::new(brickloft_editor::image_file::source(&bytes, face_box(&spec).unwrap(), None, None).unwrap());
            spec.picture.source = Some(source.clone());
            let started = std::time::Instant::now();
            let needs = picture::least_across(&source, face_box(&spec).unwrap(), Threads::available());
            let check =started.elapsed().as_secs_f64() * 1000.0;
            let mut times = String::new();
            for detail in [20, 16, 12, 4] {
                let mut spec = spec.clone();
                spec.canvas.as_mut().unwrap().detail = detail;
                let note = settle(&mut spec);
                let started = std::time::Instant::now();
                let built = build_with(&spec, false, Threads::available()).unwrap();
                let fast = started.elapsed().as_secs_f64() * 1000.0;
                let started = std::time::Instant::now();
                let measured = build_with(&spec, true, Threads::available()).unwrap();
                let slow = started.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(fingerprint(&built), fingerprint(&measured));
                let _ = writeln!(out, "{} {across} detail {detail}: needs {needs}, {} bricks, {:016x}{}", name_of(path), built.bricks.len(), fingerprint(&built), if note.is_some() { " coarser" } else { "" });
                let _ = write!(times, " d{detail} {fast:.0}/{slow:.0}");
            }
            println!("{} at {across}: size check {check:.0} ms; builds (ms, unmeasured/measured){times}", name_of(path));
        }
    }
    std::fs::write(file, out).unwrap();
}

/// `--time PICTURE SHAPES...`: how long the picture takes to be fitted with
/// each count of shapes, fresh (nothing kept), in the Canvas's usual
/// shapes, on all the threads and on one, the least of three runs each;
/// and that the fits on one thread and on all are the same.
fn time(path: &str, counts: &[usize]) {
    let bytes = std::fs::read(path).unwrap();
    for &count in counts {
        let mut best = [f64::MAX; 2];
        let mut fits = Vec::new();
        for (k, threads) in [Threads::available(), Threads::ONE].into_iter().enumerate() {
            for _ in 0..3 {
                let source = brickloft_editor::image_file::source(&bytes, [100, 100], None, None).unwrap();
                let t = std::time::Instant::now();
                let fit = brickloft_core::canvas::patches::fitted(&source, count, laid().shapes, threads).unwrap();
                best[k] = best[k].min(t.elapsed().as_secs_f64());
                fits.push(fit.shapes);
            }
        }
        let same = fits.windows(2).all(|f| f[0] == f[1]);
        println!("{} with {count} shapes: {:.2} s on {} threads, {:.2} s on one; the same on both: {same}", name_of(path), best[0], Threads::available().count(), best[1]);
    }
}

/// How long each step from a dropped file to a round window's bricks takes
/// for the picture `path`: reading the file, decoding it, shrinking it to
/// what is kept, writing that as a PNG, the size check, and the build at
/// 100 and 200 across.
fn load(path: &str) {
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
    let t = std::time::Instant::now();
    let bytes = std::fs::read(path).unwrap();
    let read = ms(t);
    let t = std::time::Instant::now();
    let image = brickloft_editor::image_file::decode(&bytes).unwrap();
    let decoded = ms(t);
    let t = std::time::Instant::now();
    let kept = image.shrunk(picture::KEPT, Threads::available());
    let shrunk = ms(t);
    let t = std::time::Instant::now();
    let _ = brickloft_editor::image_file::encode_png(&kept).unwrap();
    let png = ms(t);
    println!("{}: {} bytes, {} by {} pixels; read {read:.0} ms, decoded {decoded:.0} ms, shrunk to {} by {} in {shrunk:.0} ms, PNG {png:.0} ms", name_of(path), bytes.len(), image.w, image.h, kept.w, kept.h);
    // (the size check as it was, one likeness after another, for the time before it measured ahead)
    let fresh = Source::new(Vec::new(), kept.clone(), [101, 101], [101, 101], None);
    let t = std::time::Instant::now();
    let (mut low, mut high) = (picture::LEAST, (fresh.image.w.min(fresh.image.h) as i32).max(picture::LEAST));
    if picture::likeness(&fresh, [low, low]) >= picture::FAITHFUL {
        high = low;
    }
    while high - low > 1 {
        let mid = (low + high) / 2;
        if picture::likeness(&fresh, [mid, mid]) >= picture::FAITHFUL { high = mid } else { low = mid }
    }
    println!("  size check one step at a time (as before): {high} across in {:.0} ms", ms(t));
    for across in [100.0, 200.0] {
        let t = std::time::Instant::now();
        let (spec, note, source) = with_picture(window(kept.h as f64 / kept.w as f64, across, usual()), &bytes);
        let taken = ms(t);
        let t = std::time::Instant::now();
        let built = build(&spec);
        println!("  at {across}: the picture taken and its size checked in {taken:.0} ms (needs {} across{}), built in {:.0} ms, {} bricks", picture::least_across(&source, face_box(&spec).unwrap(), Threads::available()), if note.is_some() { ", coarser" } else { "" }, ms(t), built.bricks.len());
    }
}

/// The sizes across `--grid` lays each picture at, if not 100 and 200
/// (`--across 34,100,200`).
static ACROSS: std::sync::OnceLock<Vec<i32>> = std::sync::OnceLock::new();

/// `--grid OUT DETAILS PICTURE...` (DETAILS as `8,12,16`): for each
/// picture a sheet `NAME.png` in OUT, a row for each size, 100 and 200
/// across or those `--across` gives, each row the picture as the window
/// covers it and then the bricks at each Detail (or Block size); a
/// close-up `NAME-close.png` of the picture against the bricks at the
/// largest size and the middle Detail, 40 cells square, 15 pixels a cell;
/// and a line of measures for each, with how
/// long the build took (the fit of the picture with shapes is kept with
/// it, so each Detail after the first, higher one is cut from it: the
/// times are the build of a picture new to the window), in
/// `grid-metrics.txt`.
fn grid(out: &str, details: &[i32], pictures: &[String]) {
    std::fs::create_dir_all(out).unwrap();
    let mut metrics = String::new();
    let gap = 8;
    let row_h = TILE + TEXT_LINES * LINE + gap;
    for path in pictures {
        let bytes = std::fs::read(path).unwrap();
        let image = brickloft_editor::image_file::decode(&bytes).unwrap();
        let tall = image.h as f64 / image.w as f64;
        let name = name_of(path);
        let sizes = ACROSS.get().cloned().unwrap_or_else(|| vec![100, 200]);
        let largest = sizes.iter().copied().max().unwrap_or(200);
        let mut sheet = Canvas::new((details.len() + 1) * (TILE + gap), sizes.len() * row_h);
        for (row, across) in sizes.into_iter().enumerate() {
            let y0 = row * row_h;
            let style = match laid().style {
                Style::Pixels => "pixels".to_string(),
                Style::Geometrize => format!("geometrize, {}", laid().shapes.label().to_lowercase()),
            };
            sheet.label(&format!("{name} at {across}, {style}"), 4, y0 + TILE + 4);
            // (finest first: in Geometrize the fit made for the highest Detail serves the lower ones, so each time is a
            // fresh fit or a cut of it)
            let mut order: Vec<(usize, i32)> = details.iter().copied().enumerate().collect();
            order.sort_by_key(|(_, d)| if laid().style == Style::Pixels { *d } else { -d });
            for (k, detail) in order {
                let (spec, _, source) = with_picture(window(tall, across as f64, detail), &bytes);
                let started = std::time::Instant::now();
                let built = build(&spec);
                let took = started.elapsed().as_secs_f64() * 1000.0;
                let (line, view, truth, cells) = measured_cells(&built, &source);
                if k == 0 {
                    sheet.put(&fitted(&truth, TILE, TILE), 0, y0);
                }
                let x = (k + 1) * (TILE + gap);
                sheet.put(&fitted(&view, TILE, TILE), x, y0);
                let (slider, how) = match laid().style {
                    Style::Pixels => ("block", format!("blocks of {detail}")),
                    Style::Geometrize => ("detail", format!("{} shapes ({})", brickloft_core::canvas::patches::shapes_for(detail, cells), laid().shapes.label())),
                };
                sheet.label(&format!("{slider} {detail}: {line}"), x, y0 + TILE + 4);
                let _ = writeln!(metrics, "{name} at {across}, {slider} {detail}: face {:?}, {line}, {how}, built in {took:.0} ms", face_box(&spec).unwrap());
                if across == largest && detail == details[details.len() / 2] {
                    let (cut_view, glass, _) = seen(&built, CLOSE_PER);
                    let truth = source_at(&source, &cut_view, &glass, CLOSE_PER);
                    let side = CLOSE;
                    let (zx, zy) = (cut_view.w / 2 - side / 2 - cut_view.w / 10, cut_view.h / 2 - side / 2 - cut_view.h / 10);
                    let crop = |c: &Canvas| Canvas { w: side, h: side, px: (0..side * side).map(|k| c.px[zx + k % side + c.w * (zy + k / side)]).collect() };
                    let mut close = Canvas::new(2 * CLOSE + gap, CLOSE);
                    close.put(&crop(&truth), 0, 0);
                    close.put(&crop(&cut_view), CLOSE + gap, 0);
                    save(&format!("{out}/{name}-close.png"), close.w, close.h, &close.px);
                }
            }
        }
        save(&format!("{out}/{name}.png"), sheet.w, sheet.h, &sheet.px);
    }
    print!("{metrics}");
    std::fs::write(format!("{out}/grid-metrics.txt"), &metrics).unwrap();
}

/// `--montage OUT COLUMNS WIDTH PICTURE...`: the pictures (sheets the
/// other modes wrote) side by side in rows of COLUMNS, each scaled to
/// WIDTH pixels across at the first one's proportions, its folder and name
/// under it, written to OUT: many sheets in one picture, to look over a
/// whole run at once.
fn montage(out: &str, columns: usize, width: usize, pictures: &[String]) {
    let load = |path: &String| {
        let image = brickloft_editor::image_file::decode(&std::fs::read(path).unwrap()).unwrap();
        Canvas { w: image.w, h: image.h, px: image.rgb.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect() }
    };
    let first = load(&pictures[0]);
    let height = width * first.h / first.w.max(1);
    let (cell_w, cell_h) = (width + 8, height + LINE + 8);
    let rows = pictures.len().div_ceil(columns.max(1));
    let mut sheet = Canvas::new(columns * cell_w, rows * cell_h);
    for (k, path) in pictures.iter().enumerate() {
        let (x, y) = (k % columns * cell_w, k / columns * cell_h);
        sheet.put(&fitted(&load(path), width, height), x, y);
        let folder = std::path::Path::new(path).parent().and_then(|p| p.file_name()).map_or(String::new(), |f| f.to_string_lossy().to_string());
        sheet.write(&format!("{folder}/{}", name_of(path)), x + 4, y + height + 4);
    }
    save(out, sheet.w, sheet.h, &sheet.px);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--likeness") {
        std::fs::create_dir_all(&args[1]).unwrap();
        return ladder(&args[1], &args[2..]);
    }
    if args.first().map(String::as_str) == Some("--bricks") {
        return bricks(&args[1], &args[2..]);
    }
    // (`--mirror IN OUT`: IN's left half and its mirror image, a picture that is its own mirror image, to see that a
    // face laid from it is too)
    if args.first().map(String::as_str) == Some("--mirror") {
        let image = brickloft_editor::image_file::decode(&std::fs::read(&args[1]).unwrap()).unwrap();
        let px: Vec<[u8; 3]> = (0..image.w * image.h).map(|k| { let (x, y) = (k % image.w, k / image.w); image.at(x.min(image.w - 1 - x), y) }).collect();
        return save(&args[2], image.w, image.h, &px);
    }
    if args.first().map(String::as_str) == Some("--time") {
        return time(&args[1], &args[2..].iter().map(|c| c.parse().expect("a count of shapes")).collect::<Vec<_>>());
    }
    if args.first().map(String::as_str) == Some("--load") {
        return load(&args[1]);
    }
    if args.first().map(String::as_str) == Some("--montage") {
        return montage(&args[1], args[2].parse().expect("--montage OUT COLUMNS WIDTH PICTURES"), args[3].parse().expect("a tile width in pixels"), &args[4..]);
    }
    if args.first().map(String::as_str) == Some("--grid") {
        let details: Vec<i32> = args[2].split(',').map(|d| d.parse().unwrap()).collect();
        // (the style and shapes, as `--style WORD` and `--shapes WORD` before the pictures)
        let mut laid = Settings::DEFAULT;
        let mut rest = &args[3..];
        while let [flag, word, more @ ..] = rest {
            match flag.as_str() {
                "--style" => laid.style = brickloft_core::canvas::STYLES.iter().find(|s| s.1 == word).expect("--style pixels or geometrize").0,
                "--shapes" => laid.shapes = brickloft_core::canvas::SHAPES.iter().find(|s| s.1 == word).expect("--shapes: a save word of the Shapes setting").0,
                "--across" => {
                    let _ = ACROSS.set(word.split(',').map(|a| a.parse().expect("--across: sizes such as 34,100,200")).collect());
                }
                _ => break,
            }
            rest = more;
        }
        let _ = LAID.set(laid);
        return grid(&args[1], &details, rest);
    }
    let out = args.first().expect("an output folder").clone();
    let pictures = &args[1..];
    std::fs::create_dir_all(&out).unwrap();
    let mut metrics = String::new();
    let gap = 8;
    let row_h = TILE + TEXT_LINES * LINE + gap;
    let close_h = CLOSE + TEXT_LINES * LINE + gap;
    let rows = pictures.len() + 2;
    let mut sheet = Canvas::new((4 * (TILE + gap)).max(3 * (CLOSE + gap)), rows * row_h + close_h + 2 * LINE);
    // (each picture: the picture as its window covers it, the window at 100 and at 200)
    for (row, path) in pictures.iter().enumerate() {
        let bytes = std::fs::read(path).unwrap();
        let image = brickloft_editor::image_file::decode(&bytes).unwrap();
        let tall = image.h as f64 / image.w as f64;
        let y0 = row * row_h;
        let name = name_of(path);
        sheet.label(&name, 4, y0 + TILE + 4);
        // (the picture's tile: the picture as the window at 100 covers it)
        for (k, across) in [100, 200].into_iter().enumerate() {
            let (spec, note, source) = with_picture(window(tall, across as f64, usual()), &bytes);
            let started = std::time::Instant::now();
            let built = build(&spec);
            let took = started.elapsed().as_secs_f64() * 1000.0;
            let needs = picture::least_across(&source, face_box(&spec).unwrap(), Threads::available());
            let x = (k + 1) * (TILE + gap);
            let (line, view, truth) = measured(&built, &source);
            if k == 0 {
                sheet.put(&fitted(&truth, TILE, TILE), 0, y0);
            }
            sheet.put(&fitted(&view, TILE, TILE), x, y0);
            let line = format!("{line}; all shapes from {needs} across{}", if note.is_some() { ", so coarser" } else { "" });
            sheet.label(&format!("{across} across: {line}"), x, y0 + TILE + 4);
            let said = note.map(|n| format!(" NOTE: {n}")).unwrap_or_default();
            let _ = writeln!(metrics, "{name} at {across}: face {:?}, {line}, built in {took:.0} ms{said}", face_box(&spec).unwrap());
        }
    }
    // (the first picture at three steps of its style's slider, at 200 across: Block size 1, 5 and 9, or Detail 20,
    // 12 and 4)
    let first = std::fs::read(&pictures[0]).unwrap();
    let tall = { let i = brickloft_editor::image_file::decode(&first).unwrap(); i.h as f64 / i.w as f64 };
    let y0 = pictures.len() * row_h;
    let steps = if laid().style == Style::Pixels { [1, 5, 9] } else { [20, 12, 4] };
    sheet.label(&format!("{}: {steps:?}", name_of(&pictures[0])), 4, y0 + TILE + 4);
    for (k, detail) in steps.into_iter().enumerate() {
        let (spec, _, source) = with_picture(window(tall, 200.0, detail), &first);
        let built = build(&spec);
        let (line, view, truth) = measured(&built, &source);
        if k == 0 {
            sheet.put(&fitted(&truth, TILE, TILE), 0, y0);
        }
        sheet.put(&fitted(&view, TILE, TILE), (k + 1) * (TILE + gap), y0);
        sheet.label(&format!("detail {detail}: {line}"), (k + 1) * (TILE + gap), y0 + TILE + 4);
        let _ = writeln!(metrics, "{} at 200, detail {detail}: {line}", name_of(&pictures[0]));
    }
    // (a window too small for its picture: the most detailed picture at 40 across, the picture whole, its
    // coarser glass, and the note)
    let y0 = (pictures.len() + 1) * row_h;
    let small_path = pictures.iter().max_by_key(|p| { let b = std::fs::read(p).unwrap(); let (s, _, src) = with_picture(window(1.0, 100.0, 16), &b); picture::least_across(&src, face_box(&s).unwrap(), Threads::available()) }).unwrap();
    let bytes = std::fs::read(small_path).unwrap();
    let tall_small = { let i = brickloft_editor::image_file::decode(&bytes).unwrap(); i.h as f64 / i.w as f64 };
    let (spec, note, source) = with_picture(window(tall_small, 40.0, usual()), &bytes);
    let built = build(&spec);
    let (view, _, _) = seen(&built, 8);
    sheet.put(&fitted(&whole(&source.image), TILE, TILE), 0, y0);
    sheet.put(&fitted(&view, TILE, TILE), TILE + gap, y0);
    let note = note.unwrap_or_else(|| "no note".into());
    for (j, l) in wrapped(&note, (2 * TILE) / (4 * LETTER)).iter().enumerate() {
        sheet.write(l, 2 * (TILE + gap), y0 + j * LINE);
    }
    sheet.label(&format!("{} at 40 across", name_of(small_path)), 4, y0 + TILE + 4);
    sheet.label("built coarser, with its note", TILE + gap, y0 + TILE + 4);
    let _ = writeln!(metrics, "{} at 40: {note}", name_of(small_path));
    // (a curved edge close up, at 200 across: the picture, the window cut on the slant, the same window in cubes
    // alone, 40 cells of it, each cell CLOSE_PER pixels)
    let y0 = (pictures.len() + 2) * row_h;
    let (spec, _, source) = with_picture(window(tall, 200.0, usual()), &first);
    let cut = build(&spec);
    let (cut_view, glass, _) = seen(&cut, CLOSE_PER);
    let truth = source_at(&source, &cut_view, &glass, CLOSE_PER);
    // (a square a fifth of the window across, about the middle a little up and left, where the rose's petals curve)
    let side = CLOSE;
    let (zx, zy) = (cut_view.w / 2 - side / 2 - cut_view.w / 10, cut_view.h / 2 - side / 2 - cut_view.h / 10);
    let crop = |c: &Canvas| Canvas { w: side, h: side, px: (0..side * side).map(|k| c.px[zx + k % side + c.w * (zy + k / side)]).collect() };
    // (and the three on their own, `close-up.png`, to be seen at their size: the sheet is too large to see whole)
    let mut close = Canvas::new(2 * CLOSE + gap, CLOSE);
    for (k, (c, label)) in [(&truth, "the picture"), (&cut_view, "the bricks")].into_iter().enumerate() {
        sheet.put(&crop(c), k * (CLOSE + gap), y0);
        sheet.label(&format!("{label}, 200 across, close up"), k * (CLOSE + gap), y0 + CLOSE + 4);
        close.put(&crop(c), k * (CLOSE + gap), 0);
    }
    save(&format!("{out}/close-up.png"), close.w, close.h, &close.px);
    let _ = writeln!(metrics, "close-up at 200: {} bricks", cut.bricks.len());
    print!("{metrics}");
    std::fs::write(format!("{out}/metrics.txt"), &metrics).unwrap();
    save(&format!("{out}/contact-sheet.png"), sheet.w, sheet.h, &sheet.px);
}
