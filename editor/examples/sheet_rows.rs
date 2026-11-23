//! A contact sheet put together from pictures already made: each `--row`
//! is its pictures side by side, the row scaled as a whole (nearest
//! pixel, so that the bricks' edges stay sharp) to the sheet's width, and
//! the rows one under another with a gap. For the stained-glass rounds'
//! sheets, where one row sets a round's picture beside the last round's.
//!
//!   cargo run --release -p brickloft-editor --example sheet_rows -- OUT.png WIDTH --row A.png B.png --row C.png ...
//!
//! The pictures are only read.

use std::fs::File;
use std::io::BufWriter;

const GAP: usize = 16;
const PAPER: [u8; 3] = [255, 255, 255];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().expect("an output file").clone();
    let width: usize = args.get(1).and_then(|w| w.parse().ok()).expect("a width in pixels");
    let mut rows: Vec<Vec<String>> = Vec::new();
    for a in &args[2..] {
        if a == "--row" {
            rows.push(Vec::new());
        } else if let Some(row) = rows.last_mut() {
            row.push(a.clone());
        }
    }
    let mut lines: Vec<(usize, Vec<[u8; 3]>)> = Vec::new();
    for row in rows.iter().filter(|r| !r.is_empty()) {
        let pictures: Vec<_> = row.iter().map(|p| brickloft_editor::image_file::decode(&std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"))).unwrap_or_else(|e| panic!("{p}: {e}"))).collect();
        // (side by side at their own sizes, tops aligned, then scaled to the width)
        let (w, h) = (pictures.iter().map(|p| p.w).sum::<usize>() + GAP * (pictures.len() - 1), pictures.iter().map(|p| p.h).max().unwrap_or(1));
        let mut joined = vec![PAPER; w * h];
        let mut x0 = 0;
        for p in &pictures {
            for y in 0..p.h {
                for x in 0..p.w {
                    joined[x0 + x + w * y] = p.at(x, y);
                }
            }
            x0 += p.w + GAP;
        }
        let scale = width as f64 / w as f64;
        let sh = ((h as f64 * scale).round() as usize).max(1);
        let scaled: Vec<[u8; 3]> = (0..width * sh).map(|k| joined[(((k % width) as f64 / scale) as usize).min(w - 1) + w * (((k / width) as f64 / scale) as usize).min(h - 1)]).collect();
        lines.push((sh, scaled));
    }
    let height = lines.iter().map(|l| l.0).sum::<usize>() + GAP * lines.len().saturating_sub(1);
    let mut sheet = Vec::with_capacity(width * height);
    for (k, (_, pixels)) in lines.iter().enumerate() {
        if k > 0 {
            sheet.extend(std::iter::repeat_n(PAPER, width * GAP));
        }
        sheet.extend_from_slice(pixels);
    }
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(&out).unwrap()), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&sheet.iter().flatten().copied().collect::<Vec<u8>>()).unwrap();
}
