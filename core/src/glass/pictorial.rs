//! Pictorial stained glass: a window drawn from a picture, generated from
//! a prompt by a local text-to-image model (the editor's generator, see
//! docs/generator.md) or taken from an image file, and turned into glass
//! by the converter ([`super::convert`]).
//!
//! The user's conditions (2026-11-23), and where each is kept:
//!
//! 1. A picture is made larger than the window, the subject in the middle
//!    and a margin round it, at the window's proportions ([`MARGIN`]); the
//!    window's outline cuts it (the canvas's cells inside the window).
//! 2. Stretching the window first shows more of the margin ([`View`]);
//!    past it the picture is extended in its own style (the editor asks
//!    the generator to outpaint, [`Need::Extend`]).
//! 3. Shrinking it well below the size it was made for asks for a simpler
//!    picture ([`Need::Simpler`], under [`SIMPLER_BELOW`] of it).
//! 4. No picture under [`LEAST`] cells either way: the window falls back
//!    to coloured pieces, with a note (`glass::settle`).
//! 5. The picture is saved with the form ([`Source::png`], in the save's
//!    `picture` line), so reopening never generates and needs no model.
//! 6. The prompt and seed it was made from are kept beside it.
//! 7. Nothing leaves the computer: the generator is a service on this
//!    computer's loopback (the editor's `generator` module).

use super::convert::{self, Image, Map, Options, Tables};
use super::crop::{self, Shape};
use super::stained::{Canvas, Picture};
use crate::par::Threads;
use std::sync::{Arc, Mutex, OnceLock};

/// How much larger than the window a generated picture is each way: the
/// window is the middle 1/1.4 of it, so that stretching the window by up
/// to two fifths along one side shows more of the same picture and needs
/// no new one.
pub const MARGIN: f64 = 1.4;

/// The fewest cells a window must be across, each way, to be given a
/// picture: at 20 a piece of 3 cells is a seventh of the window, and a
/// subject drawn smaller is a few blots of colour.
pub const LEAST: i32 = 20;

/// Shrunk to under this share of the size it was made for, a window asks
/// for a simpler picture: the old one's detail, shrunk, is pieces too
/// small to read.
pub const SIMPLER_BELOW: f64 = 0.6;

/// The most pixels a picture is kept at along its longer side, in a save:
/// at 640 a window of 150 cells has three or four pixels a cell, which the
/// converter reads at half cells. A generated picture of 1024 is shrunk to
/// it, and a photograph of 3000.
pub const KEPT: usize = 640;

/// The longest prompt, in characters (as the generator takes).
pub const MOST_PROMPT: usize = 500;

/// The preset prompts the panel offers, each a subject and its words.
/// Each is a stained-glass window's subject in its own right, and each
/// prompt asks for what the converter reads best: a flat front view, the
/// lead lines black and clear, the glass in jewel colours.
pub const PRESETS: [(&str, &str); 12] = [
    ("Peacock", "a peacock with its tail spread"),
    ("Tree of life", "a tree of life, its roots and branches spreading in a circle"),
    ("Birds on a branch", "two songbirds on a flowering branch"),
    ("Butterflies", "three butterflies among flowers"),
    ("Grapevine", "a grapevine with bunches of grapes and curling leaves"),
    ("Wisteria", "hanging wisteria blossoms"),
    ("Seascape", "a seascape with waves, a sailing ship and a sunset"),
    ("Forest stream", "a stream through a forest with tall trees"),
    ("Roses", "a bunch of red roses with leaves"),
    ("Lilies", "white lilies on tall stems"),
    ("Lotus", "a lotus flower on a pond"),
    ("Landscape", "a landscape of hills, a lake and mountains under a sky"),
];

/// What the generator is asked for round a prompt, for a window `across`
/// cells at its narrowest, so that the picture is one the converter can
/// read: a flat front view, the lead black and clear, the glass in jewel
/// colours, the subject in the middle with a margin. The smaller the
/// window, the fewer and larger the pieces asked for (condition 3: a
/// window shrunk well below its picture's size is given a simpler one).
/// Written once, here; the service puts it to the model as given.
pub fn full_prompt(prompt: &str, across: i32) -> String {
    let detail = match across {
        ..40 => "a simple design of a few large pieces of glass",
        40..90 => "a design of medium detail, pieces of glass of many sizes",
        _ => "a richly detailed design of many pieces of glass",
    };
    format!("stained glass window of {}, {detail}, flat front view, thick black lead lines between the pieces, jewel colours, lit from behind, the subject centred with a plain border of glass round it", prompt.trim())
}

/// A picture a window is drawn from: the image as saved (`png`), the
/// image's pixels (filled by whoever can read PNG, the editor; empty until
/// then, and a window then has no picture), the window's size in cells it
/// was made for, the image's size in those cells (the window and its
/// margin), and the prompt and seed it was generated from (`None` for an
/// image from a file).
pub struct Source {
    pub png: Vec<u8>,
    pub image: Image,
    pub design: [i32; 2],
    pub span: [i32; 2],
    pub made_from: Option<(String, u32)>,
    tables: OnceLock<Tables>,
    shape: OnceLock<Shape>,
    detail: OnceLock<Vec<[f64; 3]>>,
    palettes: Mutex<Vec<(usize, Vec<[u8; 3]>)>>,
}

impl Source {
    pub fn new(png: Vec<u8>, image: Image, design: [i32; 2], span: [i32; 2], made_from: Option<(String, u32)>) -> Source {
        Source { png, image, design, span, made_from, tables: OnceLock::new(), shape: OnceLock::new(), detail: OnceLock::new(), palettes: Mutex::new(Vec::new()) }
    }

    /// The same picture with its pixels (read from its PNG by the editor).
    pub fn with_image(&self, image: Image) -> Source {
        Source::new(self.png.clone(), image, self.design, self.span, self.made_from.clone())
    }

    /// Whether a window can be drawn from it: it has its pixels.
    pub fn drawable(&self) -> bool {
        self.image.w > 0 && self.image.h > 0 && self.design[0] > 0 && self.design[1] > 0 && self.span[0] > 0 && self.span[1] > 0
    }

    fn tables(&self) -> &Tables {
        self.tables.get_or_init(|| Tables::of(&self.image))
    }

    /// The picture's glass (see [`crop::shape`]): all of it for a picture
    /// of flat glass, the window's own outline for a photograph cropped to
    /// it (a round rose, a round-headed arch).
    pub fn shape(&self) -> &Shape {
        self.shape.get_or_init(|| crop::shape(&self.image))
    }

    /// How much each part of the picture's glass holds, for [`fit`] to
    /// crop where it holds least: at the middle of each of its blocks (see
    /// [`crop::blocks`]) in pixels, and a weight, a quarter for a plain
    /// block and more as its lightness varies and its colour is strong
    /// (lead, painting, colour), a mean of 1 over the glass.
    fn detail(&self) -> &[[f64; 3]] {
        self.detail.get_or_init(|| {
            let b = crop::blocks(&self.image);
            let shape = self.shape();
            let mut points: Vec<[f64; 3]> = (0..b.bw * b.bh)
                .filter_map(|k| {
                    let (x, y) = (((k % b.bw) as f64 + 0.5) * b.block as f64, ((k / b.bw) as f64 + 0.5) * b.block as f64);
                    shape.holds(x, y).then(|| [x, y, (b.spread[k] + b.chroma[k]) as f64])
                })
                .collect();
            let mean = points.iter().map(|p| p[2]).sum::<f64>() / points.len().max(1) as f64;
            for p in &mut points {
                p[2] = 0.25 + 0.75 * p[2] / mean.max(1e-9);
            }
            points
        })
    }

    /// The picture's glass colours at `simplify` for a window `across`
    /// cells at its narrowest (see [`colours`]), worked out once and kept.
    pub fn palette(&self, simplify: i32, across: i32) -> Vec<[u8; 3]> {
        let count = colours(simplify, across);
        let mut kept = self.palettes.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, p)) = kept.iter().find(|(n, _)| *n == count) {
            return p.clone();
        }
        let p = convert::palette(&self.image, count);
        kept.push((count, p.clone()));
        p
    }

    /// The span a picture of `w` by `h` pixels has for a window of
    /// `design` cells, covering it: as large as the window both ways, and
    /// in the picture's proportions.
    pub fn covering(w: usize, h: usize, design: [i32; 2]) -> [i32; 2] {
        let aspect = w as f64 / h.max(1) as f64;
        let (dw, dh) = (design[0].max(1) as f64, design[1].max(1) as f64);
        if dw / dh > aspect { [dw.round() as i32, (dw / aspect).round() as i32] } else { [(dh * aspect).round() as i32, dh.round() as i32] }
    }

    /// The span a picture of `w` by `h` pixels has for a window of
    /// `design` cells, fitting in it: as large as it can be inside the
    /// window's box, in the picture's proportions, so that none of it is
    /// cut off (a picture from a file; the coordinator, 2026-11-23: "fit
    /// the picture to the window keeping its proportions ... never squeeze
    /// or chop the subject"). The rest of the window is its margin.
    pub fn fitting(w: usize, h: usize, design: [i32; 2]) -> [i32; 2] {
        let aspect = w as f64 / h.max(1) as f64;
        let (dw, dh) = (design[0].max(1) as f64, design[1].max(1) as f64);
        if dw / dh > aspect { [((dh * aspect).round() as i32).max(1), dh.round() as i32] } else { [dw.round() as i32, ((dw / aspect).round() as i32).max(1)] }
    }
}

impl PartialEq for Source {
    fn eq(&self, other: &Source) -> bool {
        // (the pixels are read from the PNG, so two with the same PNG are the same picture; without one, the pixels are compared)
        (&self.png, self.design, self.span, &self.made_from) == (&other.png, other.design, other.span, &other.made_from) && (!self.png.is_empty() || self.image == other.image)
    }
}

impl std::fmt::Debug for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Source({} by {} pixels, {} bytes saved, made for {:?} cells, spanning {:?}, from {:?})", self.image.w, self.image.h, self.png.len(), self.design, self.span, self.made_from)
    }
}

/// A form's pictorial glass: the prompt in its field, the seed the next
/// picture is generated with, and the picture it is drawn from, if any.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Pictorial {
    pub prompt: String,
    pub seed: u32,
    pub source: Option<Arc<Source>>,
}

impl Pictorial {
    /// The picture, where a window can be drawn from it.
    pub fn drawable(&self) -> Option<&Source> {
        self.source.as_deref().filter(|s| s.drawable())
    }
}

/// How many glass colours a picture is drawn in at `simplify` (0 to 10)
/// on a window `across` cells at its narrowest: at 100 across, 24, fewer
/// by two a step, 4 at the most simple; more on a larger window and fewer
/// on a smaller, as the square root of its size (from half as many to 1.6
/// times), at most 31 (the editor's 32 colours less the lead). A larger
/// window has room for the finer gradients of a picture, its pieces more
/// cells, and a small one only for its main colours (the user, 2026-11-23:
/// "more detail ... as it becomes larger in size"); Simplify is the bias on
/// top of what the size allows.
pub fn colours(simplify: i32, across: i32) -> usize {
    let base = (24 - 2 * simplify.clamp(0, 10)) as f64;
    let size = (across.max(1) as f64 / 100.0).sqrt().clamp(0.5, 1.6);
    ((base * size).round() as usize).clamp(4, 31)
}

/// How a picture is converted at `simplify` and a lead `lead` cells wide:
/// the least piece, 2 cells and one more a step; and the straight runs of
/// lead within half a cell of the traced line, a little looser a step.
pub fn options(simplify: i32, lead: i32) -> Options {
    let s = simplify.clamp(0, 10) as f64;
    Options { lead: lead.max(1) as f64, least: 2.0 + s, tolerance: 0.5 + 0.08 * s }
}

/// What a window of a face `face` cells across and up needs of its
/// picture beyond what it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Nothing: the picture covers it.
    Nothing,
    /// The window reaches past the picture's margin: the picture is to be
    /// extended in its own style. Until it is, the picture's edge is drawn
    /// on outwards.
    Extend,
    /// The window is under [`SIMPLER_BELOW`] of the size the picture was
    /// made for: a simpler picture is to be made for it.
    Simpler,
}

/// How a picture lies on a window: how much larger the subject is drawn
/// than it was made for (`scale`), how much of the picture shows, in the
/// cells it was made for (`shown`), and what the window needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub scale: f64,
    pub shown: [f64; 2],
    pub need: Need,
}

/// How `source` lies on a face `face` cells across and up.
///
/// The subject keeps its proportions and is scaled with the window's
/// tighter side, so that it always fits: a window stretched along one side
/// keeps its subject's size and shows more of the margin that way, and a
/// window grown both ways grows its subject. Past the margin, or shrunk
/// under [`SIMPLER_BELOW`], it needs a new picture.
pub fn view(source: &Source, face: [i32; 2]) -> View {
    let d = [source.design[0].max(1) as f64, source.design[1].max(1) as f64];
    let f = [face[0].max(1) as f64, face[1].max(1) as f64];
    let scale = (f[0] / d[0]).min(f[1] / d[1]);
    let shown = [f[0] / scale, f[1] / scale];
    // (a cell over, each way, is the rounding of the window's size and not a stretch)
    let past = shown[0] > source.span[0] as f64 + 1.0 || shown[1] > source.span[1] as f64 + 1.0;
    let need = if scale < SIMPLER_BELOW { Need::Simpler } else if past { Need::Extend } else { Need::Nothing };
    View { scale, shown, need }
}

/// Where the canvas's cells fall on `source`'s image: the canvas's box of
/// inside cells is `face`, centred on the picture's middle, at the view's
/// scale.
///
/// A picture from a file fits inside the window's own outline and not
/// only its box ([`fit`]): a rectangle in a pointed arch is made smaller
/// until its top corners are inside the arch, a round rose fills a round
/// window, and the window's cells past the picture are its margin.
///
/// Public for the sheet that draws the picture's lines over the bricks
/// (`editor/examples/pictorial_sheet.rs`), so that it uses the very place
/// the window was drawn from.
pub fn place(source: &Source, canvas: &Canvas) -> Option<Map> {
    map(source, canvas).map(|(m, _)| m)
}

/// Where the canvas's cells fall on `source`'s image, and its view (see
/// [`place`]).
fn map(source: &Source, canvas: &Canvas) -> Option<(Map, View)> {
    let (lo, hi) = canvas.bounds()?;
    let face = [(hi[0] - lo[0]) as i32, (hi[1] - lo[1]) as i32];
    let v = view(source, face);
    let (iw, ih) = (source.image.w as f64, source.image.h as f64);
    let centre = [(lo[0] + hi[0]) as f64 / 2.0, (lo[1] + hi[1]) as f64 / 2.0];
    let size = [source.span[0] as f64 * v.scale, source.span[1] as f64 * v.scale];
    let (k, shift) = if source.made_from.is_none() { fit(source, canvas, centre, size) } else { (1.0, [0.0, 0.0]) };
    let scale = [iw / (size[0] * k), ih / (size[1] * k)];
    let at = [centre[0] + shift[0], centre[1] + shift[1]];
    Some((Map { origin: [iw / 2.0 - at[0] * scale[0], ih / 2.0 + at[1] * scale[1]], scale }, v))
}

/// How much a cell of margin costs against a cell of the picture's glass
/// cropped away (of mean detail, see [`Source::detail`]): two, so that the
/// picture covers the window and is cropped rather than shrunk into a
/// margin, and a margin is left only where the two outlines differ so much
/// that covering it would crop twice as much of the picture.
const MARGIN_COST: f64 = 2.0;

/// How a picture from a file lies on `canvas`: how many times `size`
/// (cells, the picture fitted in the window's box) it is drawn, and how far
/// its middle is moved from `centre` (cells), so that its glass (see
/// [`crop::shape`]) fills the window (the user, 2026-11-23, on round 2: the
/// picture "sits small in the window with a big empty beige margin"; "fit
/// the glass panel's shape to the window's shape (cover, cropping the least
/// meaningful edge)").
///
/// The cost of a placing is the window's cells that fall past the glass,
/// the margin, at [`MARGIN_COST`] each, and the glass that falls past the
/// window, weighted by its detail, so that a plain border is cropped before
/// the subject. The size is tried from half to three times on a geometric
/// ladder, then the middle moved by up to a fifth of the picture each way
/// (only for a gain: a picture alike all round stays centred), then the
/// size again. A window the same shape as the glass is filled at 1 with
/// neither: a round rose in a round window.
fn fit(source: &Source, canvas: &Canvas, centre: [f64; 2], size: [f64; 2]) -> (f64, [f64; 2]) {
    let shape = source.shape();
    let detail = source.detail();
    let (iw, ih) = (source.image.w as f64, source.image.h as f64);
    let block = crop::blocks_of(source.image.w, source.image.h) as f64;
    // (the window's cells, every `stride` each way, and the area each stands for)
    let stride = (canvas.w.min(canvas.h) / 60).max(1);
    let cells: Vec<[f64; 2]> = (0..canvas.h).step_by(stride).flat_map(|y| (0..canvas.w).step_by(stride).map(move |x| (x, y))).filter(|&(x, y)| canvas.inside[x + canvas.w * y]).map(|(x, y)| [x as f64 + 0.5, y as f64 + 0.5]).collect();
    let inside = |x: f64, y: f64| x >= 0.0 && y >= 0.0 && (x as usize) < canvas.w && (y as usize) < canvas.h && canvas.inside[x as usize + canvas.w * y as usize];
    let cost = |k: f64, s: [f64; 2]| -> f64 {
        let (sx, sy) = (size[0] * k / iw, size[1] * k / ih); // cells a pixel
        let margin = cells.iter().filter(|c| !shape.holds(iw / 2.0 + (c[0] - centre[0] - s[0]) / sx, ih / 2.0 - (c[1] - centre[1] - s[1]) / sy)).count() as f64 * (stride * stride) as f64;
        let cropped: f64 = detail.iter().filter(|p| !inside(centre[0] + s[0] + (p[0] - iw / 2.0) * sx, centre[1] + s[1] - (p[1] - ih / 2.0) * sy)).map(|p| p[2]).sum::<f64>() * block * block * sx * sy;
        MARGIN_COST * margin + cropped
    };
    let ladder = |lo: f64, hi: f64, n: usize| (0..=n).map(move |i| lo * (hi / lo).powf(i as f64 / n as f64));
    let mut best = (cost(1.0, [0.0, 0.0]), 1.0, [0.0, 0.0]);
    for k in ladder(0.5, 3.0, 48) {
        let c = cost(k, [0.0, 0.0]);
        if c < best.0 {
            best = (c, k, [0.0, 0.0]);
        }
    }
    let k = best.1;
    for j in -5..=5 {
        for i in -5..=5 {
            let s = [i as f64 * 0.04 * size[0] * k, j as f64 * 0.04 * size[1] * k];
            let c = cost(k, s);
            // (a move must gain a hundredth of the cost, so that a picture alike all round is not moved for nothing)
            if c < best.0 - 0.01 * best.0.abs() - 1e-9 {
                best = (c, k, s);
            }
        }
    }
    let s = best.2;
    for k in ladder(0.94 * k, k / 0.94, 12) {
        let c = cost(k, s);
        if c < best.0 {
            best = (c, k, s);
        }
    }
    (best.1, best.2)
}

/// The stained picture of `source` on `canvas`, as `glass` says (its lead,
/// and how simple: see [`options`] and [`colours`]). The colours are 1 and
/// on, the picture's palette ([`Source::palette`]) in order, which the
/// editor gives the form.
pub fn paint(source: &Source, across: i32, canvas: &Canvas, glass: &super::Glass) -> Picture {
    let Some((map, _)) = map(source, canvas) else { return Picture::of(canvas.w, canvas.h, &vec![None; canvas.w * canvas.h], |_| 0) };
    let palette = source.palette(glass.simplify, across);
    // (the window's cells past the picture's glass are its margin: past the image, and for a photograph cropped to a
    // window, past the window's outline in it)
    let (iw, ih) = (source.image.w as f64, source.image.h as f64);
    let shape = source.shape();
    let holds = |x: f64, y: f64| x >= 0.0 && y >= 0.0 && x < iw && y < ih && shape.holds(x, y);
    convert::convert(source.tables(), map, canvas, &palette, options(glass.simplify, glass.lead), Some(&holds), Threads::available())
}

/// The tracing [`paint`] lays its bricks from (see [`convert::traced`]),
/// for the sheet that measures the tracing apart from the bricks.
pub fn traced(source: &Source, across: i32, canvas: &Canvas, glass: &super::Glass) -> Option<convert::Traced> {
    let (map, _) = map(source, canvas)?;
    let palette = source.palette(glass.simplify, across);
    let (iw, ih) = (source.image.w as f64, source.image.h as f64);
    let shape = source.shape();
    let holds = |x: f64, y: f64| x >= 0.0 && y >= 0.0 && x < iw && y < ih && shape.holds(x, y);
    Some(convert::traced(source.tables(), map, canvas, &palette, options(glass.simplify, glass.lead), Some(&holds), Threads::available()).1)
}

/// The base64 of `bytes` (RFC 4648, with padding), for the save's line.
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The bytes of a base64 text, `None` if it is not base64.
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let text = text.trim().trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for chunk in text.chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (k, c) in chunk.iter().enumerate() {
            n |= (value(*c)? as u32) << (18 - 6 * k);
        }
        for k in 0..chunk.len() - 1 {
            out.push((n >> (16 - 8 * k)) as u8);
        }
    }
    Some(out)
}

/// The save's `picture` line's value for `source`: `made SEED` or `file
/// 0`, the window's size it was made for, the picture's span, and the PNG
/// in base64.
pub fn line(source: &Source) -> String {
    let (kind, seed) = match &source.made_from {
        Some((_, seed)) => ("made", *seed),
        None => ("file", 0),
    };
    format!("{kind} {seed} {} {} {} {} {}", source.design[0], source.design[1], source.span[0], source.span[1], base64(&source.png))
}

/// The reverse of [`line`], with the prompt it was made from (the save's
/// `made` line). The pixels are left for the editor to read from the PNG.
pub fn read_line(value: &str, made: &str) -> Option<Source> {
    let mut words = value.split_whitespace();
    let kind = words.next()?;
    let mut number = || words.next()?.parse::<i64>().ok();
    let seed = number()?;
    let sizes = [number()?, number()?, number()?, number()?];
    if sizes.iter().any(|s| !(1..=100_000).contains(s)) || !(0..=u32::MAX as i64).contains(&seed) {
        return None;
    }
    let png = unbase64(value.split_whitespace().nth(6)?)?;
    let made_from = match kind {
        "made" => Some((made.chars().take(MOST_PROMPT).collect(), seed as u32)),
        "file" => None,
        _ => return None,
    };
    Some(Source::new(png, Image::default(), [sizes[0] as i32, sizes[1] as i32], [sizes[2] as i32, sizes[3] as i32], made_from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_turns_back_to_its_bytes() {
        for n in 0..20 {
            let bytes: Vec<u8> = (0..n).map(|k| (k * 37 + 11) as u8).collect();
            assert_eq!(unbase64(&base64(&bytes)), Some(bytes));
        }
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(unbase64("TW*u"), None);
    }

    /// A picture's view: stretched one way within the margin it shows more
    /// of the picture and needs nothing; past the margin it needs the
    /// picture extended; grown both ways its subject grows; shrunk well
    /// below it needs a simpler one.
    #[test]
    fn a_window_stretched_shows_more_margin_then_needs_extending_and_shrunk_needs_a_simpler_picture() {
        let source = Source::new(Vec::new(), Image { w: 56, h: 84, rgb: vec![0; 56 * 84 * 3] }, [40, 60], [56, 84], None);
        assert_eq!(view(&source, [40, 60]), View { scale: 1.0, shown: [40.0, 60.0], need: Need::Nothing });
        let wider = view(&source, [52, 60]);
        assert_eq!((wider.scale, wider.need), (1.0, Need::Nothing));
        assert_eq!(view(&source, [60, 60]).need, Need::Extend);
        let grown = view(&source, [80, 120]);
        assert_eq!((grown.scale, grown.need), (2.0, Need::Nothing));
        assert_eq!(view(&source, [26, 39]).need, Need::Nothing);
        assert_eq!(view(&source, [20, 30]).need, Need::Simpler);
    }

    /// A round window of `r` drawn from a picture of four coloured
    /// quarters parted by a black cross on its diagonals.
    fn window(r: f64, subject: super::super::Subject, picture: bool) -> crate::spec::Spec {
        use crate::glass::{Glass, Kind};
        use crate::spec::{Form, Spec};
        let colours = [[200, 30, 40], [40, 80, 200], [240, 200, 40], [40, 160, 70]];
        let mut rgb = Vec::new();
        for y in 0..120usize {
            for x in 0..120usize {
                let (d, e) = (x as i64 - y as i64, x as i64 + y as i64 - 119);
                rgb.extend(if d.abs() < 3 || e.abs() < 3 { [10, 10, 10] } else { colours[(d > 0) as usize + 2 * (e > 0) as usize] });
            }
        }
        let mut spec = Spec { form: Form::Circle, points: vec![glam::DVec3::new(0.5, 0.5, r + 0.5)], radius: r, depth: 3, fill: true, plane: 1, glass: Some(Glass { kind: Kind::Stained, subject, ..Glass::DEFAULT }), ..Spec::default() };
        if picture {
            let design = crate::glass::face_box(&spec).unwrap();
            spec.picture.source = Some(Arc::new(Source::new(Vec::new(), Image { w: 120, h: 120, rgb }, design, Source::covering(120, 120, design), None)));
        }
        spec
    }

    /// A window with a picture is drawn from it: four colours of glass and
    /// lead laid in wedges along the cross; without one it is coloured
    /// pieces until it has one; under 20 across it falls back to coloured
    /// pieces with a note saying what to do.
    #[test]
    fn a_window_is_drawn_from_its_picture_and_falls_back_under_twenty_across() {
        use super::super::{settle, subject_used, Subject};
        let spec = window(25.0, Subject::Image, true);
        assert_eq!(subject_used(&spec), Some(Subject::Image));
        let picture = crate::glass::face_picture(&spec).expect("a picture");
        let colours: std::collections::BTreeSet<u8> = picture.colour.iter().copied().collect();
        assert_eq!(colours.len(), 4, "{colours:?}");
        assert!(picture.ridge.is_some());
        // (the lead laid in ramps and wedges: more sloped bricks of lead than the window's rim alone has, as coloured pieces)
        let sloped = |spec: &crate::spec::Spec| { let built = crate::spec::build(spec).unwrap(); built.bricks.iter().zip(&built.shades).filter(|(b, s)| **s == crate::glass::FRAME && b.mask != crate::shapes::CUBE).count() };
        let (drawn, rim) = (sloped(&spec), sloped(&window(25.0, Subject::Geometric, true)));
        assert!(drawn > rim + 10, "{drawn} sloped bricks of lead against the rim's {rim}");
        assert_eq!(subject_used(&window(25.0, Subject::Generated, false)), Some(Subject::Geometric));
        let mut small = window(8.0, Subject::Generated, true);
        let note = settle(&mut small).expect("a note");
        assert!(note.contains("at least 20") && note.contains("Make the window at least 20 across"), "{note}");
        assert_eq!(small.glass.unwrap().subject, Subject::Geometric);
    }

    #[test]
    fn a_picture_line_reads_back_as_it_was_written() {
        let source = Source::new(vec![1, 2, 3, 250], Image::default(), [30, 44], [42, 62], Some(("a peacock".into(), 77)));
        let back = read_line(&line(&source), "a peacock").unwrap();
        assert_eq!(back, source);
        let file = Source::new(vec![9; 10], Image::default(), [30, 30], [30, 40], None);
        assert_eq!(read_line(&line(&file), "").unwrap(), file);
        assert!(read_line("made 1 0 30 40 40 AAAA", "").is_none());
    }
}
