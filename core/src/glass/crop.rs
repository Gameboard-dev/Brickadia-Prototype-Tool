//! Finding the glass in a picture, so that a photograph of a window is
//! made into glass from the window alone and not its frame, the wall or
//! the room round it (the coordinator's verdict on round 1, 2026-11-23:
//! a lotus and a garden panel photographed in their frames came out muddy
//! brown, and a cathedral's rose among its stone did not read at all; and
//! the user's on round 2: the garden's crop "wanders into the room's window
//! bars and background").
//!
//! Glass lit from behind is the part of a photograph that is leaded and
//! lit: lines of lead through it, and its panes light or coloured. A wall,
//! a frame, wood or stone is smooth and dull, or dark. The picture is read
//! in blocks (about 80 along its longer side); each block is glass-like
//! where it holds lead and is lit, or is vividly coloured. The glass-like
//! blocks are closed by one block (a lead line's gap) and the largest patch
//! of them taken, its holes filled (a large pane of clear glass between
//! leads has no lead of its own) ([`found`]).
//!
//! That patch is ragged, and where the room behind a panel is leaded too
//! (a window's bars) it can run into it. So the glass is not the patch but
//! the window outline that best matches it ([`shape`]): a rectangle, a
//! round-headed arch, a pointed arch, an oval or an ellipse, each fitted by
//! its middle, width, top and bottom to agree with the patch on as many
//! blocks as it can. A room's bars, joined to the panel by a strip of its
//! frame, add more blocks of frame than of bars to any outline that takes
//! them in, so the fitted outline is the panel's own; and the outline is
//! smooth and the mirror of itself, as a window is, where the patch is
//! ragged at every block.

use super::convert::{lead_pixels, oklab, Image};

/// The glass found as blocks: `bw` by `bh` blocks of `block` pixels, each
/// in the glass or not (see [`found`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Blob {
    pub block: usize,
    pub bw: usize,
    pub bh: usize,
    pub inside: Vec<bool>,
}

impl Blob {
    /// Whether the pixel place `(x, y)` (from the top left) is in the glass.
    pub fn holds(&self, x: f64, y: f64) -> bool {
        if x < 0.0 || y < 0.0 {
            return false;
        }
        let (i, j) = ((x / self.block as f64) as usize, (y / self.block as f64) as usize);
        i < self.bw && j < self.bh && self.inside[i + self.bw * j]
    }
}

/// The outlines a window's glass is fitted to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rectangle,
    /// a half circle on a rectangle
    RoundArch,
    /// two arcs meeting at a point, each of the width's radius (an
    /// equilateral arch), on a rectangle
    PointedArch,
    /// a half circle at the top and the bottom of a rectangle
    Oval,
    Ellipse,
}

const KINDS: [Kind; 5] = [Kind::Rectangle, Kind::RoundArch, Kind::PointedArch, Kind::Oval, Kind::Ellipse];

/// A picture's glass as a window's outline: `kind`, its middle across
/// `cx`, half its width `a`, and its `top` and `bottom`, in pixels of an
/// image `w` by `h` from its top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub kind: Kind,
    pub cx: f64,
    pub a: f64,
    pub top: f64,
    pub bottom: f64,
    pub w: f64,
    pub h: f64,
}

impl Shape {
    /// The whole of an image `w` by `h`.
    pub fn all(w: usize, h: usize) -> Shape {
        Shape { kind: Kind::Rectangle, cx: w as f64 / 2.0, a: w as f64 / 2.0, top: 0.0, bottom: h as f64, w: w as f64, h: h as f64 }
    }

    /// Half the outline's width at the height `y` (pixels down), or `None`
    /// above or below it.
    pub fn half_width(&self, y: f64) -> Option<f64> {
        let (a, top, bottom) = (self.a, self.top, self.bottom);
        if y < top || y > bottom || a <= 0.0 {
            return None;
        }
        let circle = |d: f64, r: f64| (r * r - d * d).max(0.0).sqrt();
        Some(match self.kind {
            Kind::Rectangle => a,
            Kind::RoundArch => if y < top + a { circle(top + a - y, a) } else { a },
            Kind::PointedArch => { let rise = 3f64.sqrt() * a; if y < top + rise { (circle(top + rise - y, 2.0 * a) - a).max(0.0) } else { a } }
            Kind::Oval => {
                let r = a.min((bottom - top) / 2.0);
                if y < top + r { circle(top + r - y, r) / r * a } else if y > bottom - r { circle(y - (bottom - r), r) / r * a } else { a }
            }
            Kind::Ellipse => { let (m, b) = ((top + bottom) / 2.0, (bottom - top) / 2.0); a * circle(y - m, b) / b.max(1e-9) }
        })
    }

    /// Whether the pixel place `(x, y)` (from the top left) is in the glass.
    pub fn holds(&self, x: f64, y: f64) -> bool {
        x >= 0.0 && y >= 0.0 && x < self.w && y < self.h && self.half_width(y).is_some_and(|hw| (x - self.cx).abs() <= hw)
    }

    /// Whether it is the whole picture: a picture of glass and nothing else.
    pub fn whole(&self) -> bool {
        self.kind == Kind::Rectangle && self.cx - self.a <= 0.5 && self.cx + self.a >= self.w - 0.5 && self.top <= 0.5 && self.bottom >= self.h - 0.5
    }

    /// Its box: left, top, right and bottom, held to the image.
    pub fn bounds(&self) -> [f64; 4] {
        [(self.cx - self.a).max(0.0), self.top.max(0.0), (self.cx + self.a).min(self.w), self.bottom.min(self.h)]
    }
}

/// How many blocks along a picture's longer side its glass is found in:
/// 80, so that a block is 8 pixels at the kept 640, wider than a line of
/// lead and narrower than the frame round a panel.
const BLOCKS: usize = 80;

/// How much a block's lightness varies (Oklab, its standard deviation)
/// for it to be like glass: leaded, mottled, painted glass varies (lead
/// across a block of pale glass is 0.1 and more) where a wall, a frame,
/// plaster or wood is smooth.
const TEXTURED: f32 = 0.05;

/// How colourful a block is to be glass whether it holds lead or not: a
/// pane of vivid glass lit from behind (0.12 and more); brown wood and
/// yellow stone are under 0.10.
const VIVID: f32 = 0.12;

/// The darkest a block of glass is: lit glass is lighter than the wood,
/// the night or the shadow round a window (dark brown wood is under 0.4).
const DARKEST: f32 = 0.2;

/// The share of a picture's width and height its glass must span to be
/// used whole, uncropped: a panel photographed in its frame leaves the
/// frame and more round it.
const FLAT: f64 = 0.9;

/// Each block's mean lightness, its spread and its mean chroma (Oklab),
/// over blocks of `block` pixels, `bw` by `bh`.
pub struct Blocks {
    pub block: usize,
    pub bw: usize,
    pub bh: usize,
    pub light: Vec<f32>,
    pub spread: Vec<f32>,
    pub chroma: Vec<f32>,
}

/// The side of a block, in pixels, of a picture `w` by `h`.
pub fn blocks_of(w: usize, h: usize) -> usize {
    (w.max(h) / BLOCKS).max(1)
}

/// The blocks of `image` (see [`Blocks`]).
pub fn blocks(image: &Image) -> Blocks {
    let (w, h) = (image.w, image.h);
    let block = blocks_of(w, h);
    let (bw, bh) = (w.div_ceil(block), h.div_ceil(block));
    let mut sums = vec![[0f32; 4]; bw * bh];
    for y in 0..h {
        for x in 0..w {
            let p = image.at(x, y);
            let lab = oklab([p[0] as f32, p[1] as f32, p[2] as f32]);
            let s = &mut sums[x / block + bw * (y / block)];
            s[0] += lab[0];
            s[1] += lab[0] * lab[0];
            s[2] += lab[1].hypot(lab[2]);
            s[3] += 1.0;
        }
    }
    let n = |s: &[f32; 4]| s[3].max(1.0);
    Blocks {
        block,
        bw,
        bh,
        light: sums.iter().map(|s| s[0] / n(s)).collect(),
        spread: sums.iter().map(|s| { let l = s[0] / n(s); (s[1] / n(s) - l * l).max(0.0).sqrt() }).collect(),
        chroma: sums.iter().map(|s| s[2] / n(s)).collect(),
    }
}

/// The glass of `image` as found (see the module's notes): the largest
/// patch of glass-like blocks, closed by a block and its holes filled; all
/// of it where none is found.
pub fn found(image: &Image) -> Blob {
    let b = blocks(image);
    let (block, bw, bh) = (b.block, b.bw, b.bh);
    let all = Blob { block, bw, bh, inside: vec![true; bw * bh] };
    if image.w == 0 || image.h == 0 {
        return all;
    }
    // (a block holding lead: some of its pixels are, see `convert::lead_pixels`)
    let lead = lead_pixels(image);
    let mut leaded = vec![0u32; bw * bh];
    for y in 0..image.h {
        for x in 0..image.w {
            leaded[x / block + bw * (y / block)] += lead[x + image.w * y] as u32;
        }
    }
    let like: Vec<bool> = (0..bw * bh).map(|k| (b.spread[k] >= TEXTURED && b.light[k] >= DARKEST && leaded[k] > 0) || b.chroma[k] >= VIVID).collect();
    // (closed by a block: a gap of one block in the glass, a pane's middle between leads, is glass; a frame two
    // blocks and more wide is not)
    let grow = |set: &[bool], value: bool| -> Vec<bool> {
        (0..bw * bh).map(|k| { let (i, j) = ((k % bw) as i64, (k / bw) as i64); let mut any = !value; for dj in -1..=1 { for di in -1..=1 { let (x, y) = (i + di, j + dj); let v = if x < 0 || y < 0 || x >= bw as i64 || y >= bh as i64 { set[k] } else { set[(x + bw as i64 * y) as usize] }; if v == value { any = value; } } } any }).collect()
    };
    let glass = grow(&grow(&like, true), false);
    // the largest patch, joined side to side, its holes filled
    let mut label = vec![u32::MAX; bw * bh];
    let mut best = (0usize, u32::MAX);
    let mut stack = Vec::new();
    for start in 0..bw * bh {
        if !glass[start] || label[start] != u32::MAX {
            continue;
        }
        let id = start as u32;
        let mut size = 0;
        label[start] = id;
        stack.push(start);
        while let Some(k) = stack.pop() {
            size += 1;
            for n in around(k, bw, bh) {
                if glass[n] && label[n] == u32::MAX {
                    label[n] = id;
                    stack.push(n);
                }
            }
        }
        if size > best.0 {
            best = (size, id);
        }
    }
    if best.0 == 0 {
        return all;
    }
    // (the blocks outside it reached from the picture's edge are outside; the rest, its holes, are in)
    let mut outside = vec![false; bw * bh];
    stack.extend((0..bw * bh).filter(|&k| (k % bw == 0 || k % bw == bw - 1 || k / bw == 0 || k / bw == bh - 1) && label[k] != best.1));
    for &k in &stack {
        outside[k] = true;
    }
    while let Some(k) = stack.pop() {
        for n in around(k, bw, bh) {
            if !outside[n] && label[n] != best.1 {
                outside[n] = true;
                stack.push(n);
            }
        }
    }
    Blob { block, bw, bh, inside: outside.iter().map(|o| !o).collect() }
}

/// The four blocks beside block `k` of a `bw` by `bh` grid.
fn around(k: usize, bw: usize, bh: usize) -> impl Iterator<Item = usize> {
    let (i, j) = (k % bw, k / bw);
    [(i.wrapping_sub(1), j), (i + 1, j), (i, j.wrapping_sub(1)), (i, j + 1)].into_iter().filter(move |(x, y)| *x < bw && *y < bh).map(move |(x, y)| x + bw * y)
}

/// The glass of `image` as a window's outline (see the module's notes):
/// the outline of [`KINDS`] that agrees best with the patch [`found`], one
/// block for one block, each tried from the patch's box and moved by its
/// middle, width, top and bottom while that agrees better (by steps of
/// four blocks down to half a block). Where two kinds agree alike, the one
/// first in [`KINDS`] (the plainer) is kept.
pub fn shape(image: &Image) -> Shape {
    let blob = found(image);
    let (bw, bh, block) = (blob.bw, blob.bh, blob.block as f64);
    if blob.inside.iter().all(|v| *v) {
        return Shape::all(image.w, image.h);
    }
    // (each row's running sum of +1 for a block of the patch and -1 for one not, so a row's run is two lookups)
    let mut rows = vec![0i32; (bw + 1) * bh];
    for j in 0..bh {
        for i in 0..bw {
            rows[(i + 1) + (bw + 1) * j] = rows[i + (bw + 1) * j] + if blob.inside[i + bw * j] { 1 } else { -1 };
        }
    }
    // (in blocks: an outline over the block grid, its blocks those whose middles it holds)
    let score = |s: &Shape| -> i32 {
        let mut total = 0;
        let (j0, j1) = ((s.top - 0.5).ceil().max(0.0) as usize, ((s.bottom - 0.5).floor().max(-1.0) + 1.0).min(bh as f64) as usize);
        for j in j0..j1 {
            let Some(hw) = s.half_width(j as f64 + 0.5) else { continue };
            let (lo, hi) = ((s.cx - hw - 0.5).ceil().max(0.0) as usize, ((s.cx + hw - 0.5).floor() + 1.0).clamp(0.0, bw as f64) as usize);
            if hi > lo {
                total += rows[hi + (bw + 1) * j] - rows[lo + (bw + 1) * j];
            }
        }
        total
    };
    let (mut lo, mut hi) = ([bw, bh], [0, 0]);
    for k in (0..bw * bh).filter(|&k| blob.inside[k]) {
        let (i, j) = (k % bw, k / bw);
        lo = [lo[0].min(i), lo[1].min(j)];
        hi = [hi[0].max(i + 1), hi[1].max(j + 1)];
    }
    let mut best: Option<(i32, Shape)> = None;
    for kind in KINDS {
        let mut s = Shape { kind, cx: (lo[0] + hi[0]) as f64 / 2.0, a: (hi[0] - lo[0]) as f64 / 2.0, top: lo[1] as f64, bottom: hi[1] as f64, w: bw as f64, h: bh as f64 };
        let mut at = score(&s);
        for step in [4.0, 2.0, 1.0, 0.5] {
            loop {
                let mut moved = false;
                for (field, sign) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0), (3, 1.0), (3, -1.0)] {
                    let mut t = s;
                    match field {
                        0 => t.cx += sign * step,
                        1 => t.a += sign * step,
                        2 => t.top += sign * step,
                        _ => t.bottom += sign * step,
                    }
                    if t.a < 1.0 || t.bottom - t.top < 2.0 {
                        continue;
                    }
                    let v = score(&t);
                    if v > at {
                        (s, at, moved) = (t, v, true);
                    }
                }
                if !moved {
                    break;
                }
            }
        }
        // (a kind after the first must agree better by a hundredth of the blocks: a picture all glass but for a ragged
        // block or two at its corners is a rectangle, not an ellipse a little larger than the picture)
        if best.is_none_or(|(b, _)| at > b + (bw * bh) as i32 / 100) {
            best = Some((at, s));
        }
    }
    let Some((_, s)) = best else { return Shape::all(image.w, image.h) };
    // (in pixels, held to the picture)
    let (w, h) = (image.w as f64, image.h as f64);
    let mut out = Shape { kind: s.kind, cx: s.cx * block, a: s.a * block, top: (s.top * block).max(0.0), bottom: (s.bottom * block).min(h), w, h };
    if out.kind == Kind::Rectangle && out.cx - out.a <= block && out.cx + out.a >= w - block && out.top <= block && out.bottom >= h - block {
        out = Shape::all(image.w, image.h);
    }
    out
}

/// The box of `image`'s glass (see [`shape`]) as shares of its width and
/// height (left, top, right, bottom), with a block's margin kept round it
/// so that the lead round its edge is whole; `None` where the glass spans
/// nine tenths of the picture both ways, and it is used uncut. Found on a
/// small copy, it crops the picture at its full size.
pub fn glass_box(image: &Image) -> Option<[f64; 4]> {
    let s = shape(image);
    let b = s.bounds();
    let (w, h) = (image.w as f64, image.h as f64);
    if b[2] - b[0] >= FLAT * w && b[3] - b[1] >= FLAT * h {
        return None;
    }
    let pad = (image.w.max(image.h) / BLOCKS).max(1) as f64;
    Some([(b[0] - pad).max(0.0) / w, (b[1] - pad).max(0.0) / h, (b[2] + pad).min(w) / w, (b[3] + pad).min(h) / h])
}

/// The part of `image` in `share` (as [`glass_box`] gives it).
pub fn cut(image: &Image, share: [f64; 4]) -> Image {
    let x = |f: f64| ((f * image.w as f64).round() as usize).min(image.w);
    let y = |f: f64| ((f * image.h as f64).round() as usize).min(image.h);
    let (x0, y0, x1, y1) = (x(share[0]), y(share[1]), x(share[2]).max(x(share[0]) + 1).min(image.w), y(share[3]).max(y(share[1]) + 1).min(image.h));
    let mut rgb = Vec::with_capacity(3 * (x1 - x0) * (y1 - y0));
    for row in y0..y1 {
        rgb.extend_from_slice(&image.rgb[3 * (x0 + image.w * row)..3 * (x1 + image.w * row)]);
    }
    Image { w: x1 - x0, h: y1 - y0, rgb }
}

/// `image` cropped to its glass: the whole of it for flat glass.
pub fn to_glass(image: &Image) -> Image {
    glass_box(image).map_or_else(|| image.clone(), |b| cut(image, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaded(x: usize, y: usize) -> [u8; 3] {
        if x % 16 == 0 || y % 16 == 0 { [20, 20, 24] } else if (x / 16 + y / 16) % 2 == 0 { [200, 40, 50] } else { [40, 90, 210] }
    }

    fn image(w: usize, h: usize, paint: impl Fn(usize, usize) -> [u8; 3]) -> Image {
        let mut rgb = Vec::new();
        for y in 0..h {
            for x in 0..w {
                rgb.extend_from_slice(&paint(x, y));
            }
        }
        Image { w, h, rgb }
    }

    /// A leaded panel of coloured glass on a plain grey wall is found and
    /// cut out; a picture all glass is used whole.
    #[test]
    fn a_panel_on_a_wall_is_cut_out_and_a_picture_all_glass_is_kept_whole() {
        let panel = |x: usize, y: usize| (50..150).contains(&x) && (40..120).contains(&y);
        let cut = to_glass(&image(200, 160, |x, y| if panel(x, y) { leaded(x, y) } else { [150, 146, 140] }));
        assert!((100..=110).contains(&cut.w) && (80..=90).contains(&cut.h), "{} by {}", cut.w, cut.h);
        let all = image(200, 160, leaded);
        assert_eq!(to_glass(&all), all);
        assert!(shape(&all).whole());
    }

    /// A round-headed panel in a smooth frame, in front of a room's window
    /// whose bars are leaded glass too and join the frame at its sides: the
    /// glass is the panel's own outline, a round-headed arch, and not the
    /// room's bars (the user on round 2's garden panel: the crop "wanders
    /// into the room's window bars and background").
    #[test]
    fn a_round_headed_panel_before_a_barred_window_is_cut_to_its_own_arch() {
        let (w, h) = (300, 360);
        // (the panel: 100 to 200 across, its head a half circle from 60 down, to 320)
        let arch = |x: f64, y: f64| y <= 320.0 && (x - 150.0).abs() <= 50.0 && (y >= 110.0 || (x - 150.0).hypot(y - 110.0) <= 50.0);
        let frame = |x: f64, y: f64| !arch(x, y) && y <= 340.0 && (x - 150.0).abs() <= 70.0 && (y >= 110.0 || (x - 150.0).hypot(y - 110.0) <= 70.0);
        let img = image(w, h, |x, y| {
            let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
            if arch(fx, fy) { leaded(x, y) } else if frame(fx, fy) { [228, 222, 210] } else if x % 40 < 4 || y % 50 < 4 { [60, 60, 66] } else { [235, 240, 245] }
        });
        let s = shape(&img);
        assert_eq!(s.kind, Kind::RoundArch, "{s:?}");
        let b = s.bounds();
        assert!((b[0] - 100.0).abs() <= 8.0 && (b[2] - 200.0).abs() <= 8.0 && (b[1] - 60.0).abs() <= 10.0 && (b[3] - 320.0).abs() <= 10.0, "{b:?}");
    }
}
