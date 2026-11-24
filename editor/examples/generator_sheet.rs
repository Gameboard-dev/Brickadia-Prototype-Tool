//! The generator bake-off's contact sheets: for each prompt, each model's
//! picture at 1024 and at 608 pixels, and the 608 picture made into a
//! round Canvas 100 microbricks across, seen straight on, with the seconds
//! each picture took written under it.
//!
//!   cargo run --release -p brickloft-editor --example generator_sheet -- BAKEOFF_DIR
//!
//! BAKEOFF_DIR is the bake-off's folder (`brickloft-generator`'s example
//! `bakeoff`): `prompts.txt` (a subject a line), `timings.csv` and
//! `MODEL/SIZE/NN.png`. It writes `sheet-1.png` and `sheet-2.png` (ten
//! prompts each) and `converted/MODEL-NN.png`, each Canvas alone. 608 is
//! what the editor asks for a face 100 across (`generator::Ask::pixels`).
//! The pictures are only read.

use brickloft_core::canvas::{face_box, Canvas as Settings};
use brickloft_core::glass::front::Front;
use brickloft_core::par::Threads;
use brickloft_core::spec::settle_orders as settle;
use brickloft_core::spec::{build_with, Form, Spec};
use brickloft_core::DVec3;
use std::sync::Arc;

const TILE: usize = 300;
const GAP: usize = 8;
const LINE: usize = 22;
const LETTER: usize = 3;
const WALL: [u8; 3] = [236, 232, 224];
const INK: [u8; 3] = [20, 20, 24];
const MODELS: [(&str, &str); 2] = [("z", "Z-Image-Turbo"), ("ernie", "ERNIE-Image-Turbo")];
const ROWS: usize = 10;

struct Pixels {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}

impl Pixels {
    fn put(&mut self, o: &Pixels, x: usize, y: usize) {
        for j in 0..o.h.min(self.h.saturating_sub(y)) {
            for i in 0..o.w.min(self.w.saturating_sub(x)) {
                self.px[x + i + self.w * (y + j)] = o.px[i + o.w * j];
            }
        }
    }

    /// `text` wrapped to `most` letters a line, from `(x, y)`.
    fn write(&mut self, text: &str, x: usize, y: usize, most: usize) {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let l = lines.last_mut().unwrap();
            if !l.is_empty() && l.len() + 1 + word.len() > most {
                lines.push(word.to_string());
            } else {
                if !l.is_empty() {
                    l.push(' ');
                }
                l.push_str(word);
            }
        }
        for (row, line) in lines.iter().enumerate() {
            for (k, c) in line.chars().enumerate() {
                for (b, bit) in glyph(c.to_ascii_uppercase()).chars().enumerate() {
                    if bit == '1' {
                        for d in 0..LETTER * LETTER {
                            let (px, py) = (x + k * 4 * LETTER + (b % 3) * LETTER + d % LETTER, y + row * LINE + (b / 3) * LETTER + d / LETTER);
                            if px < self.w && py < self.h {
                                self.px[px + self.w * py] = INK;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Scaled to fit a `side` square (nearest point), centred, on white.
    fn fitted(&self, side: usize) -> Pixels {
        let scale = (side as f64 / self.w as f64).min(side as f64 / self.h as f64);
        let (ox, oy) = ((side as f64 - self.w as f64 * scale) / 2.0, (side as f64 - self.h as f64 * scale) / 2.0);
        let px = (0..side * side)
            .map(|k| {
                let (x, y) = (((k % side) as f64 + 0.5 - ox) / scale, ((k / side) as f64 + 0.5 - oy) / scale);
                if x >= 0.0 && y >= 0.0 && (x as usize) < self.w && (y as usize) < self.h { self.px[x as usize + self.w * y as usize] } else { [255; 3] }
            })
            .collect();
        Pixels { w: side, h: side, px }
    }

    fn save(&self, path: &std::path::Path) {
        std::fs::write(path, brickloft_editor::image_file::encode_png(&brickloft_core::canvas::pixels::Image { w: self.w, h: self.h, rgb: self.px.iter().flatten().copied().collect() }).unwrap()).unwrap();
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
        '9' => "111101111001110", '.' => "000000000000010", ',' => "000000000010100", ':' => "000010000010000", '-' => "000000111000000",
        '/' => "001001010100100", '\'' => "010010000000000", _ => "000000000000000",
    }
}

/// The picture at `path` made into a round Canvas 100 across, seen from
/// the front, 4 points a cell: each point its brick's colour.
fn converted(bytes: &[u8]) -> Pixels {
    let mut spec = Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 50.5)], radius: 50.0, depth: 3, fill: true, plane: 1, canvas: Some(Settings::DEFAULT), ..Spec::default() };
    let source = Arc::new(brickloft_editor::image_file::source(bytes, face_box(&spec).unwrap(), None, None).unwrap());
    spec.picture.source = Some(source);
    settle(&mut spec);
    let built = build_with(&spec, false, Threads::available()).unwrap();
    let view = Front::of(&built, 1, 4);
    let set = brickloft_editor::paint::palette("stained glass");
    let px = (0..view.w * view.h)
        .map(|k| {
            let (x, y) = (k % view.w, k / view.w);
            match (view.tint[x + view.w * (view.h - 1 - y)], view.shade[x + view.w * (view.h - 1 - y)]) {
                (Some(t), _) => t,
                (None, Some(0)) => [36, 34, 38],
                (None, Some(s)) => { let c = set[s as usize % set.len()]; [c[0], c[1], c[2]] }
                (None, None) => WALL,
            }
        })
        .collect();
    Pixels { w: view.w, h: view.h, px }
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("the bake-off's folder"));
    let subjects: Vec<String> = std::fs::read_to_string(dir.join("prompts.txt")).unwrap().lines().map(str::to_string).collect();
    // (seconds by model, size and prompt)
    let csv = std::fs::read_to_string(dir.join("timings.csv")).unwrap_or_default();
    let seconds = |model: &str, size: u32, k: usize| -> String {
        // (the last line for it: a picture made again replaces the first)
        csv.lines().skip(1).filter_map(|l| { let f: Vec<&str> = l.split(',').collect(); (f.len() > 9 && f[0] == model && f[2] == size.to_string() && f[3] == k.to_string()).then(|| format!("{:.1} s, peak {} MiB", f[4].parse::<f64>().unwrap_or(f64::NAN), f[9])) }).last().unwrap_or_else(|| "no time".into())
    };
    std::fs::create_dir_all(dir.join("converted")).unwrap();
    let text_w = 240;
    let cols = 6;
    let width = text_w + cols * (TILE + GAP);
    let row_h = TILE + 2 * LINE + GAP;
    let head = 2 * LINE + GAP;
    for (sheet, chunk) in (0..subjects.len()).collect::<Vec<_>>().chunks(ROWS).enumerate() {
        let mut out = Pixels { w: width, h: head + chunk.len() * row_h, px: vec![[255; 3]; width * (head + chunk.len() * row_h)] };
        for (m, (_, name)) in MODELS.iter().enumerate() {
            let x = text_w + m * 3 * (TILE + GAP);
            out.write(&format!("{name}: 1024, 608, 608 as a Canvas 100 across"), x, 4, 3 * (TILE + GAP) / (4 * LETTER));
        }
        for (r, &k) in chunk.iter().enumerate() {
            let y = head + r * row_h;
            out.write(&format!("{}. {}", k + 1, subjects[k]), 4, y, text_w / (4 * LETTER) - 1);
            for (m, (model, _)) in MODELS.iter().enumerate() {
                for (c, size) in [1024u32, 608].into_iter().enumerate() {
                    let x = text_w + (m * 3 + c) * (TILE + GAP);
                    let path = dir.join(model).join(size.to_string()).join(format!("{:02}.png", k + 1));
                    let Ok(bytes) = std::fs::read(&path) else { out.write("missing", x, y, 20); continue };
                    let image = brickloft_editor::image_file::decode(&bytes).unwrap();
                    let picture = Pixels { w: image.w, h: image.h, px: (0..image.w * image.h).map(|i| image.at(i % image.w, i / image.w)).collect() };
                    out.put(&picture.fitted(TILE), x, y);
                    out.write(&seconds(model, size, k + 1), x, y + TILE + 4, 40);
                    if size == 608 {
                        let canvas = converted(&bytes);
                        canvas.save(&dir.join("converted").join(format!("{model}-{:02}.png", k + 1)));
                        let x = text_w + (m * 3 + 2) * (TILE + GAP);
                        out.put(&canvas.fitted(TILE), x, y);
                    }
                }
            }
        }
        out.save(&dir.join(format!("sheet-{}.png", sheet + 1)));
        println!("sheet-{}.png", sheet + 1);
    }
}
