//! Pictorial stained glass: a window drawn from a picture, generated from
//! a prompt by a local text-to-image model (the editor's generator, see
//! docs/generator.md) or taken from an image file, and turned into glass
//! cell by cell (see [`super::pixels`] and [`super::slants`]).
//!
//! The user's conditions, and where each is kept:
//!
//! 1. The picture covers the window, centred, at the window's proportions
//!    ([`place`]): nothing is looked for in it to cut out (the user,
//!    2026-11-23: "Ignore the crop. I don't think it can be done
//!    reliably. Just refine the generator prompt."), so a picture should be
//!    the glass alone, seen flat from in front, which the generator is
//!    asked for ([`full_prompt`]).
//! 2. A picture too fine for the window is built all the same, coarser,
//!    and a note says from what size it keeps all its shapes
//!    ([`least_across`], `glass::picture_notice`): "Why not let lower
//!    microbricks across load the picture regardless and just load it at
//!    reduced resolution" (the user, 2026-11-23, replacing the refusal
//!    asked for earlier that day). The size is found behind the window
//!    ([`least_behind`]) and never holds up a build.
//! 3. A window reshaped far from its picture's proportions, or shrunk well
//!    below the size it was made for, asks the generator for a picture
//!    extended or made simpler ([`Need`]).
//! 4. The picture is saved with the form ([`Source::png`], in the save's
//!    `picture` line), so reopening never generates and needs no model;
//!    the prompt and seed it was made from are kept beside it.
//! 5. Nothing leaves the computer: the generator is a service on this
//!    computer's loopback (the editor's `generator` module).

use super::pixels::{self, area_mean, encode, Image, Map, Regions};
use super::slants::{self, Slant};
use super::stained::Canvas;
use crate::par::Threads;
use std::sync::{Arc, Mutex, OnceLock};

/// The fewest cells a window must be across, each way, for the generator
/// to be asked for a picture for it, before there is a picture to measure
/// (see [`least_across`]): at 20 a picture is a few blots of colour
/// whatever it shows.
pub const LEAST: i32 = 20;

/// Shrunk to under this share of the size it was made for, a window asks
/// for a simpler picture: the old one's detail, shrunk, is pieces too
/// small to read.
pub const SIMPLER_BELOW: f64 = 0.6;

/// The largest share of a generated picture a window may crop, by being
/// reshaped from the proportions it was made for, before it asks for the
/// picture extended to its new shape: a tenth of each side, about, so that
/// a window made a little taller keeps its picture and one made half as
/// wide again has the picture grown to fill it.
pub const MOST_CROPPED: f64 = 0.2;

/// The most pixels a picture is kept at along its longer side, in a save:
/// at 640 a window of 200 cells has three pixels a cell, finer than its
/// cells, which [`super::slants`] reads to tell where in a cell an edge
/// runs. A generated picture of 1024 is shrunk to it, and a photograph of
/// 3000.
pub const KEPT: usize = 640;

/// The longest prompt, in characters (as the generator takes).
pub const MOST_PROMPT: usize = 500;

/// The preset prompts the panel offers, each a subject and its words; each
/// is put to the generator inside [`full_prompt`]'s guidance.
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

/// The outline of a window, as the generator is asked to fill it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Round,
    Arched,
    Rectangular,
}

impl Shape {
    /// The window's outline in the words of a prompt.
    pub fn words(self) -> &'static str {
        match self {
            Shape::Round => "a round window",
            Shape::Arched => "an arched window",
            Shape::Rectangular => "a rectangular window",
        }
    }
}

/// What the generator is asked for round a prompt, for a window of `shape`
/// `across` cells at its narrowest: the one place this guidance is kept
/// (docs/generator.md explains each part). The converter makes each pixel
/// a cell (see [`super::pixels`]), so the picture must be the glass alone,
/// as it is to look in the window:
///
/// - **flat, from directly in front**: a photograph of a cathedral window
///   from below and at an angle is squeezed and its colours are the light
///   on it, not the glass (the user, 2026-11-23: "Images of cathedral
///   windows from an angle from below translate incorrectly into
///   microbricks since the sample image is deformed and its colours
///   affected wrongly by the lighting");
/// - **filling the canvas edge to edge, in the window's shape**: nothing is
///   cropped out of the picture, so a wall or a frame round the glass would
///   be built as glass;
/// - **even, bright light from behind**, so each piece shows its own colour
///   and no part is in shadow;
/// - **clear contrast between pieces and distinct dark lead lines**, which
///   the cells keep as dark cells;
/// - **the subject in the middle**, as a window covers its picture from the
///   middle out;
/// - **detail by size**: bold large shapes on a small window, which keeps
///   few cells across a shape, and finer detail on a large one.
pub fn full_prompt(prompt: &str, across: i32, shape: Shape) -> String {
    let detail = match across {
        ..60 => "a bold simple design of a few large pieces of glass",
        60..140 => "a design of medium detail, clear shapes in pieces of glass of several sizes",
        _ => "a detailed design of many pieces of glass",
    };
    format!(
        "flat stained glass panel of {}, seen from directly in front, not from below or at an angle; {detail}; the glass fills and fits the whole canvas edge to edge in the shape of {}, no wall, frame or background around it; the subject in the centre; even, bright light from behind; clear colour contrast between neighbouring pieces, with distinct dark lead lines between them",
        prompt.trim(),
        shape.words()
    )
}

/// A picture a window is drawn from: the image as saved (`png`), the
/// image's pixels (filled by whoever can read PNG, the editor; empty until
/// then, and a window then has no picture), the window's size in cells it
/// was made for, the image's size in those cells (covering the window,
/// see [`Source::covering`]), and the prompt and seed it was generated from
/// (`None` for an image from a file).
pub struct Source {
    pub png: Vec<u8>,
    pub image: Image,
    pub design: [i32; 2],
    pub span: [i32; 2],
    pub made_from: Option<(String, u32)>,
    light: OnceLock<Vec<[f32; 3]>>,
    /// the likeness measured at each face size asked, and the least size
    /// across found for each shape (see [`least_across`])
    likeness: Mutex<Vec<([i32; 2], f64)>>,
    least: Mutex<Vec<(i64, i32)>>,
    /// the proportions whose least size is being found behind the window
    /// (see [`least_behind`])
    finding: Mutex<Vec<i64>>,
}

impl Source {
    pub fn new(png: Vec<u8>, image: Image, design: [i32; 2], span: [i32; 2], made_from: Option<(String, u32)>) -> Source {
        Source { png, image, design, span, made_from, light: OnceLock::new(), likeness: Mutex::new(Vec::new()), least: Mutex::new(Vec::new()), finding: Mutex::new(Vec::new()) }
    }

    /// The same picture with its pixels (read from its PNG by the editor).
    pub fn with_image(&self, image: Image) -> Source {
        Source::new(self.png.clone(), image, self.design, self.span, self.made_from.clone())
    }

    /// Whether a window can be drawn from it: it has its pixels.
    pub fn drawable(&self) -> bool {
        self.image.w > 0 && self.image.h > 0 && self.design[0] > 0 && self.design[1] > 0 && self.span[0] > 0 && self.span[1] > 0
    }

    /// The picture in linear light, worked out once.
    pub fn light(&self) -> &[[f32; 3]] {
        self.light.get_or_init(|| self.image.linear())
    }

    /// The span a picture of `w` by `h` pixels has for a window of
    /// `design` cells, covering it: as large as the window both ways, and
    /// in the picture's proportions.
    pub fn covering(w: usize, h: usize, design: [i32; 2]) -> [i32; 2] {
        let aspect = w as f64 / h.max(1) as f64;
        let (dw, dh) = (design[0].max(1) as f64, design[1].max(1) as f64);
        if dw / dh > aspect { [dw.round() as i32, (dw / aspect).round() as i32] } else { [(dh * aspect).round() as i32, dh.round() as i32] }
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

/// What a window of a face `face` cells across and up needs of its
/// generated picture beyond what it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Nothing: the picture fits it.
    Nothing,
    /// The window has been reshaped so far from the picture's proportions
    /// that covering it crops more than [`MOST_CROPPED`] of the picture: the
    /// picture is to be extended to the window's shape. Until it is, it is
    /// cropped.
    Extend,
    /// The window is under [`SIMPLER_BELOW`] of the size the picture was
    /// made for: a simpler picture is to be made for it.
    Simpler,
}

/// How a picture lies on a window: how much larger it is drawn than it was
/// made for (`scale`), how much of the picture shows, in the cells it was
/// made for (`shown`), and what the window needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub scale: f64,
    pub shown: [f64; 2],
    pub need: Need,
}

/// How `source` lies on a face `face` cells across and up: covering it
/// (see [`place`]), so scaled with the window's looser side.
pub fn view(source: &Source, face: [i32; 2]) -> View {
    let s = [source.span[0].max(1) as f64, source.span[1].max(1) as f64];
    let f = [face[0].max(1) as f64, face[1].max(1) as f64];
    let scale = (f[0] / s[0]).max(f[1] / s[1]);
    let shown = [f[0] / scale, f[1] / scale];
    let cropped = 1.0 - shown[0] * shown[1] / (s[0] * s[1]);
    let made = source.design[0].min(source.design[1]).max(1) as f64;
    let need = if (face[0].min(face[1]) as f64) < SIMPLER_BELOW * made { Need::Simpler } else if cropped > MOST_CROPPED { Need::Extend } else { Need::Nothing };
    View { scale, shown, need }
}

/// The span a picture extended for a face `face` has, in the cells `source`
/// was made for: the least box of the face's proportions that holds the
/// whole of the old picture, which stays in its middle.
pub fn extended(source: &Source, face: [i32; 2]) -> [i32; 2] {
    let (sw, sh) = (source.span[0].max(1) as f64, source.span[1].max(1) as f64);
    let aspect = face[0].max(1) as f64 / face[1].max(1) as f64;
    if sw / sh < aspect { [(sh * aspect).round() as i32, sh as i32] } else { [sw as i32, (sw / aspect).round() as i32] }
}

/// Where the canvas's cells fall on `source`'s image: the picture covers
/// the box of the canvas's inside cells, centred, keeping its proportions,
/// so that it fills the window and the sides of it past the window's
/// proportions are cropped. Nothing is looked for in the picture: it is
/// taken to be the glass alone (see [`full_prompt`]).
pub fn place(source: &Source, canvas: &Canvas) -> Option<Map> {
    let (lo, hi) = canvas.bounds()?;
    let face = [(hi[0] - lo[0]) as f64, (hi[1] - lo[1]) as f64];
    let (iw, ih) = (source.image.w as f64, source.image.h as f64);
    // (pixels a cell: the picture's tighter way, so that it covers the other)
    let per = (iw / face[0]).min(ih / face[1]);
    let centre = [(lo[0] + hi[0]) as f64 / 2.0, (lo[1] + hi[1]) as f64 / 2.0];
    Some(Map { origin: [iw / 2.0 - centre[0] * per, ih / 2.0 + centre[1] * per], scale: [per, per] })
}

/// A face drawn from a picture: its pieces (which piece each cell is in,
/// and each piece's colour; see [`pixels::regions`]) and where it is cut on
/// the slant (see [`slants::slants`]).
#[derive(Clone, Debug, Default)]
pub struct Face {
    pub w: usize,
    pub h: usize,
    pub regions: Regions,
    pub slants: Vec<Slant>,
}

/// The face `canvas` drawn from `source` at Detail `detail`: each cell the
/// mean of the picture it covers, cells within the Detail's colour
/// distance joined into pieces, and slopes the picture shows cut on the
/// slant. The slants' search is shared out over `threads`.
pub fn paint(source: &Source, canvas: &Canvas, detail: i32, threads: Threads) -> Face {
    let (w, h) = (canvas.w, canvas.h);
    let Some(map) = place(source, canvas) else { return Face { w, h, regions: pixels::regions(w, h, &canvas.inside, &vec![[0.0; 3]; w * h], 0.0), slants: Vec::new() } };
    let (iw, ih) = (source.image.w, source.image.h);
    let light = source.light();
    let cells = pixels::cells(light, iw, ih, map, canvas);
    let regions = pixels::regions(w, h, &canvas.inside, &cells, pixels::joined_within(detail));
    let slants = slants::slants(w, h, &canvas.inside, &regions, |x, y| pixels::pixel(light, iw, ih, map.pixel(x, y)), threads);
    Face { w, h, regions, slants }
}

/// How alike a window of a face `face` cells is to its picture, laid in
/// cubes, 0 to 1: the picture's part that covers the face (see [`place`]),
/// made into cells (each the mean of its pixels in linear light) and drawn
/// back at the picture's own pixels, a cell a block of its colour, against
/// the picture itself, by structural similarity ([`pixels::ssim`], the mean
/// of red, green and blue as the picture's bytes show them). It is what
/// the cells keep of the picture's shapes: a shape a few pixels across in
/// a window whose cells are each many pixels is lost or stepped, and the
/// likeness falls. Kept for each face measured.
pub fn likeness(source: &Source, face: [i32; 2]) -> f64 {
    if let Some(&(_, l)) = source.likeness.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(f, _)| *f == face) {
        return l;
    }
    let (iw, ih) = (source.image.w, source.image.h);
    let (fw, fh) = (face[0].max(1) as f64, face[1].max(1) as f64);
    let per = (iw as f64 / fw).min(ih as f64 / fh);
    // (the part covered, in whole pixels, centred)
    let (cw, ch) = (((fw * per).floor() as usize).clamp(1, iw), ((fh * per).floor() as usize).clamp(1, ih));
    let (x0, y0) = ((iw - cw) / 2, (ih - ch) / 2);
    let light = source.light();
    let cells: Vec<[f32; 3]> = (0..face[1].max(1) as usize * face[0].max(1) as usize)
        .map(|i| {
            let (x, y) = ((i % fw as usize) as f64, (i / fw as usize) as f64);
            area_mean(light, iw, ih, [x0 as f64 + x * per, y0 as f64 + y * per], [x0 as f64 + (x + 1.0) * per, y0 as f64 + (y + 1.0) * per])
        })
        .collect();
    let mut total = 0.0;
    for k in 0..3 {
        let (mut a, mut b) = (Vec::with_capacity(cw * ch), Vec::with_capacity(cw * ch));
        for y in 0..ch {
            for x in 0..cw {
                a.push(source.image.rgb[3 * (x0 + x + iw * (y0 + y)) + k] as f32 / 255.0);
                let (cx, cy) = (((x as f64 + 0.5) / per) as usize, ((y as f64 + 0.5) / per) as usize);
                let c = cells[cx.min(fw as usize - 1) + fw as usize * cy.min(fh as usize - 1)];
                b.push(encode(c[k]) as f32 / 255.0);
            }
        }
        total += pixels::ssim(&a, &b, cw, ch);
    }
    let l = total / 3.0;
    source.likeness.lock().unwrap_or_else(|e| e.into_inner()).push((face, l));
    l
}

/// How alike a window must be to its picture ([`likeness`]) to be built:
/// below it a picture's shapes are lost or broken in the cells. Chosen
/// from the eight test pictures looked at side by side at the sizes where
/// each first keeps its shapes (brickloft-notes/pixel80, the contact
/// sheet's "least size" row): see docs/features.md.
pub const FAITHFUL: f64 = 0.45;

/// The least size across (the face's narrower side) a window of the
/// proportions of `face` must be for `source` to be built faithfully: the
/// least whose [`likeness`] is [`FAITHFUL`] or more, found by halving
/// between [`LEAST`] and the size at which a cell is a pixel (where the
/// window is the picture itself), taking the likeness to grow with the
/// size. Kept for each proportion asked, so that it is found again only
/// when the picture or the window's proportions change, and not when its
/// Detail does.
///
/// Each likeness takes 30 to 80 ms (a picture of 640 pixels), and the
/// halving takes about ten, one after another. So the sizes of the next
/// [`AHEAD`] steps, both ways at each, are measured at once on `threads`
/// before the halving walks through them: the walk is the same as one step
/// at a time, and so is the size found, in a third of the time where there
/// are cores for them.
pub fn least_across(source: &Source, face: [i32; 2], threads: Threads) -> i32 {
    if let Some(a) = least_known(source, face) {
        return a;
    }
    let (fw, fh) = (face[0].max(1) as f64, face[1].max(1) as f64);
    let key = proportion(face);
    let sized = |a: i32| if fw <= fh { [a, (a as f64 * fh / fw).round() as i32] } else { [(a as f64 * fw / fh).round() as i32, a] };
    let narrow = fw.min(fh);
    // (where a cell is a pixel: the picture's pixels across the face's narrower side)
    let per = (source.image.w as f64 / fw).min(source.image.h as f64 / fh);
    let (mut low, mut high) = (LEAST, ((narrow * per).ceil() as i32).max(LEAST));
    // (the sizes the halving from `low`, `high` may ask at its next `depth` steps)
    fn ahead(low: i32, high: i32, depth: u32, out: &mut Vec<i32>) {
        if depth == 0 || high - low <= 1 {
            return;
        }
        let mid = (low + high) / 2;
        out.push(mid);
        ahead(low, mid, depth - 1, out);
        ahead(mid, high, depth - 1, out);
    }
    let faithful = |a: i32| likeness(source, sized(a)) >= FAITHFUL;
    let mut first = true;
    loop {
        let mut sizes = if first { vec![LEAST] } else { Vec::new() };
        ahead(low, high, AHEAD, &mut sizes);
        // (each kept by `likeness`, so the walk below reads them back)
        threads.map(sizes.len(), 1, |k| likeness(source, sized(sizes[k])));
        if std::mem::take(&mut first) && faithful(low) {
            high = low;
        }
        while high - low > 1 && sizes.contains(&((low + high) / 2)) {
            let mid = (low + high) / 2;
            if faithful(mid) { high = mid } else { low = mid }
        }
        if high - low <= 1 {
            break;
        }
    }
    source.least.lock().unwrap_or_else(|e| e.into_inner()).push((key, high));
    high
}

/// A face's proportions, as [`least_across`] keeps its sizes by.
fn proportion(face: [i32; 2]) -> i64 {
    (face[1].max(1) as f64 / face[0].max(1) as f64 * 1000.0).round() as i64
}

/// [`least_across`] for `face`'s proportions, if it has been found.
pub fn least_known(source: &Source, face: [i32; 2]) -> Option<i32> {
    let key = proportion(face);
    source.least.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key).map(|&(_, a)| a)
}

/// [`least_across`] for `face`'s proportions if it has been found, and
/// otherwise `None`, with it found on a thread of its own, once: so that
/// the size check never holds up a build or the window (the user,
/// 2026-11-23: a window smaller than that is built all the same, coarser,
/// and a note says so once the size is known). The browser page has no
/// threads, and finds it there and then.
pub fn least_behind(source: &Arc<Source>, face: [i32; 2]) -> Option<i32> {
    if let Some(a) = least_known(source, face) {
        return Some(a);
    }
    if cfg!(target_arch = "wasm32") {
        return Some(least_across(source, face, Threads::ONE));
    }
    let key = proportion(face);
    {
        let mut finding = source.finding.lock().unwrap_or_else(|e| e.into_inner());
        if finding.contains(&key) {
            return None;
        }
        finding.push(key);
    }
    let source = source.clone();
    std::thread::spawn(move || {
        least_across(&source, face, Threads::available());
        source.finding.lock().unwrap_or_else(|e| e.into_inner()).retain(|k| *k != key);
    });
    None
}

/// How many steps of [`least_across`]'s halving are measured at once: 7
/// sizes, as each likeness holds about 20 MB while it is worked out (the
/// summed tables of [`pixels::ssim`]), and 15 at a time would be 300 MB.
const AHEAD: u32 = 3;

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

    /// A generated picture's view: reshaped a little it needs nothing;
    /// reshaped far, it needs extending to the new shape, which holds the
    /// old picture whole; shrunk well below its size, it needs a simpler one.
    #[test]
    fn a_window_reshaped_far_needs_extending_and_shrunk_needs_a_simpler_picture() {
        let source = Source::new(Vec::new(), Image { w: 40, h: 60, rgb: vec![0; 40 * 60 * 3] }, [40, 60], [40, 60], None);
        assert_eq!(view(&source, [40, 60]).need, Need::Nothing);
        assert_eq!(view(&source, [44, 60]).need, Need::Nothing);
        assert_eq!(view(&source, [60, 60]).need, Need::Extend);
        assert_eq!(extended(&source, [60, 60]), [60, 60]);
        assert_eq!(extended(&source, [40, 30]), [80, 60]);
        assert_eq!(view(&source, [80, 120]).need, Need::Nothing);
        assert_eq!(view(&source, [20, 30]).need, Need::Simpler);
    }

    /// A round window of `r` drawn from `image` (`w` pixels square).
    fn window(r: f64, subject: super::super::Subject, image: Option<(usize, Vec<u8>)>, detail: i32) -> crate::spec::Spec {
        use crate::glass::{Glass, Kind};
        use crate::spec::{Form, Spec};
        let mut spec = Spec { form: Form::Circle, points: vec![glam::DVec3::new(0.5, 0.5, r + 0.5)], radius: r, depth: 3, fill: true, plane: 1, glass: Some(Glass { kind: Kind::Stained, subject, detail, ..Glass::DEFAULT }), ..Spec::default() };
        if let Some((w, rgb)) = image {
            let design = crate::glass::face_box(&spec).unwrap();
            spec.picture.source = Some(Arc::new(Source::new(Vec::new(), Image { w, h: w, rgb }, design, Source::covering(w, w, design), None)));
        }
        spec
    }

    /// Four flat quarters of colour parted by a black cross on the
    /// diagonals, `half` pixels each side of them, `w` pixels square, and a
    /// white disc at the middle a fifth of it across.
    fn quarters(w: usize, half: i64) -> Vec<u8> {
        let colours = [[200, 30, 40], [40, 80, 200], [240, 200, 40], [40, 160, 70]];
        let mut rgb = Vec::new();
        for y in 0..w {
            for x in 0..w {
                let (d, e) = (x as i64 - y as i64, x as i64 + y as i64 + 1 - w as i64);
                let r = (x as f64 + 0.5 - w as f64 / 2.0).hypot(y as f64 + 0.5 - w as f64 / 2.0);
                rgb.extend(if r < w as f64 / 10.0 { [235, 235, 225] } else if d.abs() < half || e.abs() < half { [10, 10, 10] } else { colours[(d > 0) as usize + 2 * (e > 0) as usize] });
            }
        }
        rgb
    }

    /// A window with a picture is drawn from it: its glass the picture's
    /// four colours and its black, each brick of glass its own colour (not a
    /// palette's), the disc's round edge cut on the slant as ramps and
    /// wedges of the colour either side; without a picture it is coloured
    /// pieces.
    #[test]
    fn a_window_is_drawn_from_its_picture_cell_by_cell_with_its_diagonals_cut() {
        use super::super::{subject_used, Subject};
        let spec = window(40.0, Subject::Image, Some((320, quarters(320, 8))), pixels::MOST_DETAIL - 4);
        assert_eq!(subject_used(&spec), Some(Subject::Image));
        let built = crate::spec::build(&spec).unwrap();
        assert_eq!(built.colours.len(), built.bricks.len());
        let tints: std::collections::BTreeSet<[u8; 3]> = built.colours.iter().flatten().copied().collect();
        for c in [[200, 30, 40], [40, 80, 200], [240, 200, 40], [40, 160, 70]] {
            assert!(tints.iter().any(|t| (0..3).all(|k| (t[k] as i32 - c[k] as i32).abs() <= 2)), "{c:?} not among {} colours", tints.len());
        }
        // (wedges of glass: sloped bricks with a colour of their own)
        let wedges = built.bricks.iter().zip(&built.colours).filter(|(b, t)| t.is_some() && b.mask != crate::shapes::CUBE).count();
        assert!(wedges >= 10, "{wedges} wedges of glass");
        assert_eq!(subject_used(&window(40.0, Subject::Generated, None, 16)), Some(Subject::Geometric));
    }

    /// The wedges of glass a build has: sloped bricks with a colour of their own.
    fn wedges(spec: &crate::spec::Spec) -> usize {
        let built = crate::spec::build(spec).unwrap();
        built.bricks.iter().zip(&built.colours).filter(|(b, t)| t.is_some() && b.mask != crate::shapes::CUBE).count()
    }

    /// The user, 2026-11-23, of a window drawn from a picture in the
    /// editor: "It only uses cubes". A round or arched window is cut at
    /// every Depth (one of 1 or 2 is built three slices through), but a
    /// glass box's faces were never cut. A box's face is now cut as a flat
    /// window is, and where its wall is two slices of glass with none free
    /// beside them, a slant's sides are one slice each.
    #[test]
    fn a_window_of_any_depth_and_a_glass_box_are_cut_on_the_slant() {
        use super::super::{Glass, Kind, Subject};
        use crate::spec::{Form, Spec};
        for depth in [1, 2, 3, 4] {
            let mut spec = window(40.0, Subject::Image, Some((320, quarters(320, 8))), 16);
            spec.depth = depth;
            assert!(wedges(&spec) >= 10, "depth {depth}: {} wedges", wedges(&spec));
        }
        let mut cube = Spec { form: Form::Cube, points: vec![glam::DVec3::new(0.5, 0.5, 40.5)], radius: 40.0, glass: Some(Glass { kind: Kind::Stained, subject: Subject::Image, ..Glass::DEFAULT }), ..Spec::default() };
        let design = crate::glass::face_box(&cube).unwrap();
        cube.picture.source = Some(Arc::new(Source::new(Vec::new(), Image { w: 320, h: 320, rgb: quarters(320, 8) }, design, Source::covering(320, 320, design), None)));
        assert_eq!(super::super::subject_used(&cube), Some(Subject::Image));
        assert!(wedges(&cube) >= 10, "a glass box: {} wedges", wedges(&cube));
    }

    /// A picture too fine for its window is built all the same, coarser
    /// (the user, 2026-11-23: "Why not let lower microbricks across load
    /// the picture regardless and just load it at reduced resolution"):
    /// under the least size across its likeness asks for, the window is
    /// drawn from the picture, its Subject kept, and the notice says the
    /// issue, what it means and what to set for the full picture, once the
    /// size has been found behind the window; at that size there is none.
    /// A picture of large flat shapes needs a smaller window than one of
    /// fine stripes.
    #[test]
    fn a_window_too_small_for_its_picture_is_built_coarser_with_a_notice_saying_what_to_set() {
        use super::super::{picture_needs, picture_notice, settle, subject_used, Subject};
        let fine: Vec<u8> = (0..320 * 320).flat_map(|i| if (i % 320 / 3 + i / 320 / 3) % 2 == 0 { [250, 240, 230] } else { [20, 30, 120] }).collect();
        let source = Source::new(Vec::new(), Image { w: 320, h: 320, rgb: fine.clone() }, [40, 40], [40, 40], None);
        let bold = Source::new(Vec::new(), Image { w: 320, h: 320, rgb: quarters(320, 8) }, [40, 40], [40, 40], None);
        let (need_fine, need_bold) = (least_across(&source, [40, 40], Threads::forced(3)), least_across(&bold, [40, 40], Threads::ONE));
        // (the same size however many threads measure ahead)
        let again = Source::new(Vec::new(), source.image.clone(), [40, 40], [40, 40], None);
        assert_eq!(least_across(&again, [40, 40], Threads::ONE), need_fine);
        assert!(need_bold < need_fine, "bold shapes need {need_bold}, fine stripes {need_fine}");
        assert!(likeness(&source, [need_fine, need_fine]) >= FAITHFUL && likeness(&source, [need_fine - 1, need_fine - 1]) < FAITHFUL);
        let mut small = window(30.0, Subject::Image, Some((320, fine.clone())), 16);
        assert_eq!(settle(&mut small), None);
        assert_eq!((small.glass.unwrap().subject, subject_used(&small)), (Subject::Image, Some(Subject::Image)));
        // (the size is found behind the window: until it is, no notice and nothing held up)
        let mut needs = picture_needs(&small);
        for _ in 0..2000 {
            if needs.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            needs = picture_needs(&small);
        }
        assert_eq!(needs, Some(need_fine));
        let note = picture_notice(&small).expect("a notice");
        assert!(note.starts_with("This window is 61 across; the picture keeps all its shapes from ") && note.contains("so finer shapes and lines merge") && note.contains("Set Radius to") && note.ends_with("for the full picture."), "{note}");
        // (the window is drawn from its picture: each brick of glass its own colour)
        assert!(crate::spec::build(&small).unwrap().colours.iter().flatten().count() > 0);
        // (the radius the notice gives is large enough)
        let r: f64 = note.split("Set Radius to ").nth(1).and_then(|r| r.split(" or more").next()).and_then(|r| r.parse().ok()).unwrap();
        let grown = window(r, Subject::Image, Some((320, fine)), 16);
        let _ = least_across(grown.picture.source.as_ref().unwrap(), super::super::face_box(&grown).unwrap(), Threads::ONE);
        assert_eq!(picture_notice(&grown), None);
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

    /// The generator's guidance holds every part the user asked for.
    #[test]
    fn the_prompt_asks_for_a_flat_front_view_filling_the_window_lit_evenly_with_clear_lead() {
        let p = full_prompt(" a peacock ", 100, Shape::Round);
        for part in ["a peacock,", "directly in front", "not from below or at an angle", "edge to edge", "a round window", "centre", "even, bright light from behind", "contrast", "dark lead lines"] {
            assert!(p.contains(part), "{part:?} missing from {p:?}");
        }
        assert!(full_prompt("x", 40, Shape::Arched).contains("bold"));
    }
}
