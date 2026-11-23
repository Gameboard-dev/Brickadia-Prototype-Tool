//! Finding the glass in a picture, so that a photograph of a window is
//! made into glass from the window alone and not its frame, the wall or
//! the room round it (the coordinator's verdict on round 1, 2026-11-23:
//! a lotus and a garden panel photographed in their frames came out muddy
//! brown, and a cathedral's rose among its stone did not read at all).
//!
//! Glass lit from behind is the part of a photograph that is leaded and
//! lit: lines of lead through it, and its panes light or coloured. A wall,
//! a frame, wood or stone is smooth and dull, or dark. The picture is read
//! in blocks (about 80 along its longer side); each block is glass where
//! it holds lead and is lit or coloured, or is vividly coloured; the
//! glass is then the largest patch of such blocks with its holes filled
//! (a large pane of clear glass between leads has no lead of its own). A
//! picture whose glass reaches nearly to its edges is flat glass, a
//! picture of a window and nothing else, and is used whole.

use super::convert::{lead_pixels, oklab, Image};

/// The glass of a picture as blocks: `bw` by `bh` blocks of `block`
/// pixels, each in the glass or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub block: usize,
    pub bw: usize,
    pub bh: usize,
    pub inside: Vec<bool>,
}

impl Shape {
    /// Whether the pixel place `(x, y)` (from the top left) is in the glass.
    pub fn holds(&self, x: f64, y: f64) -> bool {
        if x < 0.0 || y < 0.0 {
            return false;
        }
        let (i, j) = ((x / self.block as f64) as usize, (y / self.block as f64) as usize);
        i < self.bw && j < self.bh && self.inside[i + self.bw * j]
    }

    /// Whether every block is glass: a picture of glass and nothing else.
    pub fn whole(&self) -> bool {
        self.inside.iter().all(|v| *v)
    }

    /// The box of the glass's blocks, in pixels of an image `w` by `h`:
    /// left, top, right and bottom (exclusive).
    fn bounds(&self, w: usize, h: usize) -> Option<[usize; 4]> {
        let mut b: Option<[usize; 4]> = None;
        for (k, _) in self.inside.iter().enumerate().filter(|(_, v)| **v) {
            let (i, j) = (k % self.bw, k / self.bw);
            let r = [i * self.block, j * self.block, ((i + 1) * self.block).min(w), ((j + 1) * self.block).min(h)];
            b = Some(b.map_or(r, |b| [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])]));
        }
        b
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

/// How far round a block (in blocks) the glass is counted, and the share
/// of the blocks there that must be glass-like for it to be glass: a pane
/// of clear glass between leads has no lead of its own, but leads round
/// it a few blocks off, where a wall or a frame has none for many blocks.
const AROUND: i64 = 2;
const DENSE: f32 = 0.5;

/// The share of a picture's width and height its glass must span to be
/// flat glass, used whole: a panel photographed in its frame leaves the
/// frame and more round it.
const FLAT: f64 = 0.9;

/// The glass of `image` as a window's outline: what [`found`] finds where
/// it reaches nearly to the picture's edges both ways (a picture cut to
/// its window, or a round rose in a square), all of it otherwise.
pub fn shape(image: &Image) -> Shape {
    let all = |s: &Shape| Shape { inside: vec![true; s.bw * s.bh], ..s.clone() };
    let found = found(image);
    match found.bounds(image.w, image.h) {
        Some(b) if ((b[2] - b[0]) as f64) >= FLAT * image.w as f64 && ((b[3] - b[1]) as f64) >= FLAT * image.h as f64 => outline(&found).unwrap_or_else(|| all(&found)),
        _ => all(&found),
    }
}

/// The glass found as a window's outline: each row filled from its first
/// block of glass to its last, and kept only where it is the mirror of
/// itself (a window's outline is: a round rose, an arch, an oval), at
/// least nine tenths alike, and fills less than nine tenths of its box
/// (else it is the box). The patch found in a picture of flat glass is
/// ragged where its darkest glass is smooth, and is no outline: the
/// picture is then used whole, none of it margin.
fn outline(found: &Shape) -> Option<Shape> {
    let (bw, bh) = (found.bw, found.bh);
    let mut inside = vec![false; bw * bh];
    for j in 0..bh {
        let row = &found.inside[bw * j..bw * (j + 1)];
        if let (Some(a), Some(b)) = (row.iter().position(|v| *v), row.iter().rposition(|v| *v)) {
            inside[bw * j + a..=bw * j + b].iter_mut().for_each(|v| *v = true);
        }
    }
    let count = inside.iter().filter(|v| **v).count();
    let mirrored = (0..bw * bh).filter(|&k| inside[k] && inside[bw - 1 - k % bw + bw * (k / bw)]).count();
    (count > 0 && mirrored as f64 >= 0.9 * count as f64 && (count as f64) < 0.9 * (bw * bh) as f64).then(|| Shape { inside, ..found.clone() })
}

/// The glass of `image` (see the module's notes): the largest patch of
/// glass-like blocks, its holes filled; all of it where none is found.
pub fn found(image: &Image) -> Shape {
    let (w, h) = (image.w, image.h);
    let block = (w.max(h) / BLOCKS).max(1);
    let (bw, bh) = (w.div_ceil(block), h.div_ceil(block));
    let all = Shape { block, bw, bh, inside: vec![true; bw * bh] };
    if w == 0 || h == 0 {
        return all;
    }
    let lead = lead_pixels(image);
    // (each block's lead, lightness and chroma summed)
    let mut sums = vec![[0f32; 5]; bw * bh];
    for y in 0..h {
        for x in 0..w {
            let p = image.at(x, y);
            let lab = oklab([p[0] as f32, p[1] as f32, p[2] as f32]);
            let s = &mut sums[x / block + bw * (y / block)];
            s[0] += lead[x + w * y] as u8 as f32;
            s[1] += lab[0];
            s[2] += lab[1].hypot(lab[2]);
            s[3] += 1.0;
            s[4] += lab[0] * lab[0];
        }
    }
    let like: Vec<f32> = sums
        .iter()
        .map(|s| {
            let (l, c) = (s[1] / s[3], s[2] / s[3]);
            let spread = (s[4] / s[3] - l * l).max(0.0).sqrt();
            (spread >= TEXTURED && l >= DARKEST || c >= VIVID) as u8 as f32
        })
        .collect();
    // (glass where enough of the blocks round it are glass-like)
    let glass: Vec<bool> = (0..bw * bh)
        .map(|k| {
            let (i, j) = ((k % bw) as i64, (k / bw) as i64);
            let (mut sum, mut count) = (0.0, 0.0);
            for y in (j - AROUND).max(0)..=(j + AROUND).min(bh as i64 - 1) {
                for x in (i - AROUND).max(0)..=(i + AROUND).min(bw as i64 - 1) {
                    sum += like[x as usize + bw * y as usize];
                    count += 1.0;
                }
            }
            sum / count >= DENSE
        })
        .collect();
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
    Shape { block, bw, bh, inside: outside.iter().map(|o| !o).collect() }
}

/// The four blocks beside block `k` of a `bw` by `bh` grid.
fn around(k: usize, bw: usize, bh: usize) -> impl Iterator<Item = usize> {
    let (i, j) = (k % bw, k / bw);
    [(i.wrapping_sub(1), j), (i + 1, j), (i, j.wrapping_sub(1)), (i, j + 1)].into_iter().filter(move |(x, y)| *x < bw && *y < bh).map(move |(x, y)| x + bw * y)
}

/// The box of `image`'s glass (see [`shape`]) as shares of its width and
/// height (left, top, right, bottom), with a block's margin kept round it
/// so that the lead round its edge is whole; `None` for flat glass, used
/// whole. Found on a small copy, it crops the picture at its full size.
pub fn glass_box(image: &Image) -> Option<[f64; 4]> {
    let shape = found(image);
    let b = shape.bounds(image.w, image.h).filter(|b| ((b[2] - b[0]) as f64) < FLAT * image.w as f64 || ((b[3] - b[1]) as f64) < FLAT * image.h as f64)?;
    let pad = shape.block;
    let (w, h) = (image.w as f64, image.h as f64);
    Some([b[0].saturating_sub(pad) as f64 / w, b[1].saturating_sub(pad) as f64 / h, (b[2] + pad).min(image.w) as f64 / w, (b[3] + pad).min(image.h) as f64 / h])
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

    /// A leaded panel of coloured glass on a plain grey wall is found and
    /// cut out; a picture all glass is used whole.
    #[test]
    fn a_panel_on_a_wall_is_cut_out_and_a_picture_all_glass_is_kept_whole() {
        let (w, h) = (200, 160);
        let panel = |x: usize, y: usize| (50..150).contains(&x) && (40..120).contains(&y);
        let glass = |x: usize, y: usize| if x % 16 == 0 || y % 16 == 0 { [20, 20, 24] } else if (x / 16 + y / 16) % 2 == 0 { [200, 40, 50] } else { [40, 90, 210] };
        let mut rgb = Vec::new();
        for y in 0..h {
            for x in 0..w {
                rgb.extend_from_slice(&if panel(x, y) { glass(x, y) } else { [150, 146, 140] });
            }
        }
        let cut = to_glass(&Image { w, h, rgb });
        assert!((100..=110).contains(&cut.w) && (80..=90).contains(&cut.h), "{} by {}", cut.w, cut.h);
        let mut rgb = Vec::new();
        for y in 0..h {
            for x in 0..w {
                rgb.extend_from_slice(&glass(x, y));
            }
        }
        let all = Image { w, h, rgb };
        assert_eq!(to_glass(&all), all);
    }
}
