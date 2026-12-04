//! A Canvas's picture: generated from a prompt by a local text-to-image
//! model (the editor's generator, see docs/generator.md) or taken from an
//! image file dropped or pasted on the window, and turned into patches of
//! flat colour and then bricks (see [`super::geometrize`] and
//! [`super::patches`]).
//!
//! It began as stained glass's Pictorial family and moved to the Canvas
//! (the user, 2026-11-23: "It is an image to bricks converter, so it
//! belongs in a different place"). The user's conditions, and where each
//! is kept:
//!
//! 1. The picture covers the face, centred, at the face's proportions
//!    ([`place`]): nothing is looked for in it to cut out (the user,
//!    2026-11-23: "Ignore the crop. I don't think it can be done
//!    reliably. Just refine the generator prompt."), so a picture should be
//!    the subject alone, seen flat from in front, which the generator is
//!    asked for ([`full_prompt`]).
//! 2. A picture too fine for the face is built all the same, coarser,
//!    and a note says from what size it keeps all its shapes
//!    ([`least_across`], `canvas::picture_notice`): "Why not let lower
//!    microbricks across load the picture regardless and just load it at
//!    reduced resolution" (the user, 2026-11-23, replacing the refusal
//!    asked for earlier that day). The size is found behind the window
//!    ([`least_behind`]) and never holds up a build.
//! 3. A face reshaped far from its picture's proportions, or shrunk well
//!    below the size it was made for, asks the generator for a picture
//!    extended or made simpler ([`Need`]).
//! 4. The picture is saved with the form ([`Source::png`], in the save's
//!    `picture` line), so reopening never generates and needs no model;
//!    the prompt and seed it was made from are kept beside it.
//! 5. Nothing leaves the computer: the generator is a service on this
//!    computer's loopback (the editor's `generator` module).

use super::patches::{self, Patched};
use super::pixels::{self, area_mean, encode, Image, Map};
use crate::glass::stained::Canvas;
use crate::par::Threads;
use std::sync::{Arc, Mutex, OnceLock};
/// The fewest cells a face must be across, each way, for the generator
/// to be asked for a picture for it, before there is a picture to measure
/// (see [`least_across`]): at 20 a picture is a few blots of colour
/// whatever it shows.
pub const LEAST: i32 = 20;

/// Shrunk to under this share of the size it was made for, a face asks
/// for a simpler picture: the old one's detail, shrunk, is pieces too
/// small to read.
pub const SIMPLER_BELOW: f64 = 0.6;

/// The largest share of a generated picture a face may crop, by being
/// reshaped from the proportions it was made for, before it asks for the
/// picture extended to its new shape: a tenth of each side, about, so that
/// a face made a little taller keeps its picture and one made half as
/// wide again has the picture grown to fill it.
pub const MOST_CROPPED: f64 = 0.2;

/// The most pixels a picture is kept at along its longer side, in a save:
/// at 640 a face of 200 cells has three pixels a cell, finer than its
/// cells, and Geometrize's fit, at [`super::patches::FIT_LONG`], has more
/// than it needs. A generated picture of 1024 is shrunk to it, and a
/// photograph of 3000.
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

/// The outline of a face, as the generator is asked to fill it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Round,
    Arched,
    Rectangular,
}

impl Shape {
    /// The face's outline in the words of a prompt.
    pub fn words(self) -> &'static str {
        match self {
            Shape::Round => "a circle",
            Shape::Arched => "an arch",
            Shape::Rectangular => "a rectangle",
        }
    }
}

/// What the generator is asked for round a prompt, for a face of `shape`
/// `across` cells at its narrowest: the one place this guidance is kept
/// (docs/generator.md explains each part). The converter makes each pixel
/// a cell (see [`super::pixels`]), so the picture must be the face alone,
/// as it is to look in bricks:
///
/// - **flat, from directly in front**: a photograph taken from below and
///   at an angle is squeezed and its colours are the light on it (the
///   user, 2026-11-23: "Images of cathedral windows from an angle from
///   below translate incorrectly into microbricks since the sample image
///   is deformed and its colours affected wrongly by the lighting");
/// - **filling the picture edge to edge, in the face's shape**: nothing is
///   cropped out of the picture, so a wall or a frame round the subject
///   would be built as part of it;
/// - **even light**, so each shape shows its own colour and no part is in
///   shadow;
/// - **flat areas of clear colour with distinct dark outlines**, which the
///   cells keep as pieces of one colour and dark cells;
/// - **the subject in the middle**, as a face covers its picture from the
///   middle out;
/// - **detail by size**: bold large shapes on a small face, which keeps
///   few cells across a shape, and finer detail on a large one.
///
/// It asked for a stained glass panel while the converter was stained
/// glass's; a Canvas is any bricks, opaque or glass, so it asks for a flat
/// picture, and a stained-glass look is a prompt's own words.
pub fn full_prompt(prompt: &str, across: i32, shape: Shape) -> String {
    let detail = match across {
        ..60 => "a bold simple design of a few large shapes",
        60..140 => "a design of medium detail, clear shapes of several sizes",
        _ => "a detailed design of many shapes",
    };
    format!(
        "flat picture of {}, seen from directly in front, not from below or at an angle; {detail}; the picture fills and fits the whole canvas edge to edge in the shape of {}, no wall, frame or background around it; the subject in the centre; even light; flat areas of clear colour with strong contrast between neighbouring shapes and distinct dark outlines",
        prompt.trim(),
        shape.words()
    )
}

/// A picture a face is drawn from: the image as saved (`png`), the
/// image's pixels (filled by whoever can read PNG, the editor; empty until
/// then, and a face then has no picture), the face's size in cells it
/// was made for, the image's size in those cells (covering the face,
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
    /// the proportions whose least size is being found behind the face
    /// (see [`least_behind`])
    finding: Mutex<Vec<i64>>,
    /// the longest fit of the picture with shapes made so far, for each
    /// way of fitting it (see [`patches::fitted`])
    pub(crate) fits: Mutex<Vec<super::geometrize::Fitted>>,
}

impl Source {
    pub fn new(png: Vec<u8>, image: Image, design: [i32; 2], span: [i32; 2], made_from: Option<(String, u32)>) -> Source {
        Source { png, image, design, span, made_from, light: OnceLock::new(), likeness: Mutex::new(Vec::new()), least: Mutex::new(Vec::new()), finding: Mutex::new(Vec::new()), fits: Mutex::new(Vec::new()) }
    }

    /// The same picture with its pixels (read from its PNG by the editor).
    pub fn with_image(&self, image: Image) -> Source {
        Source::new(self.png.clone(), image, self.design, self.span, self.made_from.clone())
    }

    /// Whether a face can be drawn from it: it has its pixels.
    pub fn drawable(&self) -> bool {
        self.image.w > 0 && self.image.h > 0 && self.design[0] > 0 && self.design[1] > 0 && self.span[0] > 0 && self.span[1] > 0
    }

    /// The picture in linear light, worked out once.
    pub fn light(&self) -> &[[f32; 3]] {
        self.light.get_or_init(|| self.image.linear())
    }

    /// The span a picture of `w` by `h` pixels has for a face of
    /// `design` cells, covering it: as large as the face both ways, and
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

/// A form's Canvas picture: the prompt in its field, the seed the next
/// picture is generated with, and the picture it is drawn from, if any.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Picture {
    pub prompt: String,
    pub seed: u32,
    pub source: Option<Arc<Source>>,
}

impl Picture {
    /// The picture, where a face can be drawn from it.
    pub fn drawable(&self) -> Option<&Source> {
        self.source.as_deref().filter(|s| s.drawable())
    }
}

/// What a face `face` cells across and up needs of its
/// generated picture beyond what it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Nothing: the picture fits it.
    Nothing,
    /// The face has been reshaped so far from the picture's proportions
    /// that covering it crops more than [`MOST_CROPPED`] of the picture: the
    /// picture is to be extended to the face's shape. Until it is, it is
    /// cropped.
    Extend,
    /// The face is under [`SIMPLER_BELOW`] of the size the picture was
    /// made for: a simpler picture is to be made for it.
    Simpler,
}

/// How a picture lies on a face: how much larger it is drawn than it was
/// made for (`scale`), how much of the picture shows, in the cells it was
/// made for (`shown`), and what the face needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub scale: f64,
    pub shown: [f64; 2],
    pub need: Need,
}

/// How `source` lies on a face `face` cells across and up: covering it
/// (see [`place`]), so scaled with the face's looser side.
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
/// so that it fills the face and the sides of it past the face's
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

/// The face `canvas` drawn from `source` by the Canvas's settings `how`:
/// in Pixels, square blocks of the picture ([`pixelated`]); in Geometrize,
/// the picture fitted with as many flat-colour shapes of the chosen kinds
/// as the Detail asks ([`patches::shapes_for`]), the fit's workers shared
/// out over `threads`, and its patches laid on the cells
/// ([`patches::lay`]). A picture that cannot be fitted (see
/// [`super::geometrize::Bitmap::check`]) leaves the face blank, and says so.
pub fn paint(source: &Source, canvas: &Canvas, how: super::Canvas, threads: Threads) -> Patched {
    let (w, h) = (canvas.w, canvas.h);
    let blank = || Patched { w, h, tone: canvas.inside.iter().map(|&i| if i { 0 } else { patches::NONE }).collect(), colours: vec![super::BLANK], cuts: Vec::new() };
    let Some(map) = place(source, canvas) else { return blank() };
    if how.style == super::Style::Pixels {
        return pixelated(source, canvas, map, how.block.clamp(1, MOST_BLOCK) as usize);
    }
    let cells = canvas.inside.iter().filter(|&&i| i).count();
    let Some(fit) = patches::fitted(source, patches::shapes_for(how.detail, cells), how.shapes, threads) else { return blank() };
    // (a place in cells to the fitted picture's pixels: through the picture's own pixels, then shrunk as it was fitted)
    let (kx, ky) = (fit.w as f64 / source.image.w as f64, fit.h as f64 / source.image.h as f64);
    patches::lay(&fit, canvas, Some(&patches::shown(&fit, source)), |p| {
        let q = map.pixel(p[0], p[1]);
        [q[0] * kx, q[1] * ky]
    })
}

/// The largest Pixels block, in cells (the Canvas's Block size): 21, the
/// coarsest of the Detail it replaced.
pub const MOST_BLOCK: i32 = 21;

/// Where the first of the blocks `block` cells wide starts along a face
/// from the cell `lo` to below `hi`: at or before `lo`, so that the blocks
/// are centred on the face and a block the face's edge cuts is cut alike
/// at both ends. They were counted from `lo` (canvas106), so a picture that
/// is its own mirror image was laid with a part block at one side only.
/// Exactly alike where the face's width less the blocks' is even: a block
/// of an odd width is then given an even number of blocks on an even face
/// and an odd number on an odd one, even if that leaves a part block a
/// cell wide at each end, since a face that is not its own mirror image
/// is the more visible fault. A block of an even width on a face of an odd
/// one cannot be centred in whole cells; its two part blocks then differ
/// by a cell.
pub fn block_start(lo: usize, hi: usize, block: usize) -> isize {
    let span = hi.saturating_sub(lo);
    let mut n = span.div_ceil(block).max(1);
    if block % 2 == 1 && (n * block - span) % 2 == 1 {
        n += 1;
    }
    lo as isize - ((n * block - span) / 2) as isize
}

/// The face `canvas` laid in Pixels: square blocks `block` cells across,
/// centred on the face's bounds ([`block_start`]), each the area mean of
/// the picture it covers in linear light (by `map`), so a block is the
/// colour the picture shows from afar. A block at the face's edge, partly
/// outside, is the mean of its whole square, so that it is the same colour
/// as on a face that holds it all. Blocks of one colour are one tone, and
/// the layout joins each tone's cells into the fewest bricks as it joins
/// any. No cut, no slope: each cell is a cube of its block's colour (the
/// user: "the fallback is just trivial pixelation at decreasing
/// resolutions").
pub fn pixelated(source: &Source, canvas: &Canvas, map: Map, block: usize) -> Patched {
    let (w, h) = (canvas.w, canvas.h);
    let block = block.max(1);
    let (lo, hi) = canvas.bounds().unwrap_or(([0, 0], [w, h]));
    let start = [block_start(lo[0], hi[0], block), block_start(lo[1], hi[1], block)];
    let (iw, ih) = (source.image.w, source.image.h);
    let light = source.light();
    let mut tone_of: std::collections::HashMap<[u8; 3], u32> = std::collections::HashMap::new();
    let mut colours = Vec::new();
    // (each block's tone, found the first time one of its cells is met)
    let mut blocks: std::collections::HashMap<[usize; 2], u32> = std::collections::HashMap::new();
    let tone = (0..w * h)
        .map(|c| {
            if !canvas.inside[c] {
                return patches::NONE;
            }
            let at = [((c % w) as isize - start[0]).max(0) as usize / block, ((c / w) as isize - start[1]).max(0) as usize / block];
            *blocks.entry(at).or_insert_with(|| {
                let (x0, y0) = ((start[0] + (at[0] * block) as isize) as f64, (start[1] + (at[1] * block) as isize) as f64);
                let (a, b) = (map.pixel(x0, y0), map.pixel(x0 + block as f64, y0 + block as f64));
                let mean = area_mean(light, iw, ih, [a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
                let colour = mean.map(encode);
                *tone_of.entry(colour).or_insert_with(|| {
                    colours.push(colour);
                    colours.len() as u32 - 1
                })
            })
        })
        .collect();
    Patched { w, h, tone, colours, cuts: Vec::new() }
}

/// How alike a face of `face` cells is to its picture, laid in
/// cubes, 0 to 1: the picture's part that covers the face (see [`place`]),
/// made into cells (each the mean of its pixels in linear light) and drawn
/// back at the picture's own pixels, a cell a block of its colour, against
/// the picture itself, by structural similarity ([`pixels::ssim`], the mean
/// of red, green and blue as the picture's bytes show them). It is what
/// the cells keep of the picture's shapes: a shape a few pixels across in
/// a face whose cells are each many pixels is lost or stepped, and the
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

/// How alike a face must be to its picture ([`likeness`]) to be built:
/// below it a picture's shapes are lost or broken in the cells. Chosen
/// from the eight test pictures looked at side by side at the sizes where
/// each first keeps its shapes (brickloft-notes/pixel80, the contact
/// sheet's "least size" row): see docs/features.md.
pub const FAITHFUL: f64 = 0.45;

/// The least size across (the face's narrower side) a face of the
/// proportions of `face` must be for `source` to be built faithfully: the
/// least whose [`likeness`] is [`FAITHFUL`] or more, found by halving
/// between [`LEAST`] and the size at which a cell is a pixel (where the
/// face is the picture itself), taking the likeness to grow with the
/// size. Kept for each proportion asked, so that it is found again only
/// when the picture or the face's proportions change, and not when its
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
/// the size check never holds up a build or the face (the user,
/// 2026-11-23: a face smaller than that is built all the same, coarser,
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
/// 0`, the face's size it was made for, the picture's span, and the PNG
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
    fn the_prompt_asks_for_a_flat_front_view_filling_the_face_lit_evenly_with_clear_outlines() {
        let p = full_prompt(" a peacock ", 100, Shape::Round);
        for part in ["a peacock,", "directly in front", "not from below or at an angle", "edge to edge", "a circle", "centre", "even light", "contrast", "dark outlines"] {
            assert!(p.contains(part), "{part:?} missing from {p:?}");
        }
        assert!(!p.contains("glass"), "a Canvas is any bricks, not glass alone: {p:?}");
        assert!(full_prompt("x", 40, Shape::Arched).contains("bold"));
    }
}
