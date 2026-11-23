//! The image-to-glass converter: a picture of a stained-glass window (a
//! generated one, a file, later the Pattern Canvas's Ctrl+V) made into a
//! stained [`Picture`], pieces of glass with lead round each, its lead a
//! layer of its own so that a window lays it in ramps and wedges.
//!
//! The user's method (2026-11-23): "outline derivation from an image of a
//! stained glass window through convolutional kernels or just find the
//! darker ridge parts, angular gradient / same slope identification,
//! shape identification". In order:
//!
//! 1. **Shrink to the grid first.** The image is read through summed
//!    tables ([`Tables`]), so each half cell of the window is one box
//!    average whatever the image's size: its mean glass colour, and how
//!    much of it is lead (pixels darker than [`LEAD_BELOW`] in their
//!    brightest channel). A box mean keeps a lead line thinner than the
//!    box as a share of dark pixels, where a mean colour would wash it out.
//! 2. **Lead as dark ridges.** A half cell a third or more dark is lead;
//!    a dark patch thicker than [`THICK`] half cells is not a line but a
//!    dark field (the night between two windows, a painted shadow) and is
//!    dark glass, its own colour: no lead is laid where the picture has no
//!    line. Where two patches of glass of sharply different colours meet
//!    with no dark line between them ([`HARD`]), the boundary is lead too,
//!    as a glazier would lead it; where they shade into each other, not.
//! 3. **Only lines are lead.** The dark is thinned to centrelines (Zhang
//!    and Suen's thinning); spurs, scraps shorter than the least piece's
//!    side and a half, and the lead round pockets smaller than the least
//!    piece are taken away, and gaps at free ends closed (the coordinator's
//!    verdict on round 1: the lead was black specks and broken fragments).
//! 4. **Smooth curves.** Each centreline is traced from junction to
//!    junction, simplified (Douglas and Peucker) and its corners cut
//!    (Chaikin's), so that it is a smooth curve; the window lays the lead
//!    by sampling it (`forms::windowed`), as ramps and wedges along the
//!    curve, stretched along a run, and not a staircase of pixels.
//! 5. **Shapes.** The glass between the leads is pieces: each patch of one
//!    palette colour, specks under the Simplify setting's least joined to
//!    the neighbour nearest in colour, then each piece's mean colour
//!    reduced to the palette.
//!
//! The palette ([`palette`]) is the image's own, by k-means in Oklab, so a
//! picture keeps its colours; the window's colours are set to it.

use super::lines::*;
use super::stained::{mix, Canvas, Picture};
use crate::par::Threads;

/// An image, `w` by `h` pixels, rows from the top, red, green and blue.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

impl Image {
    /// The pixel at `(x, y)`, from the top left.
    pub fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = 3 * (x + self.w * y);
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    /// The image shrunk to at most `most` pixels along its longer side, by
    /// the mean of each box of pixels (it is not grown).
    pub fn shrunk(&self, most: usize) -> Image {
        let long = self.w.max(self.h);
        if long <= most || self.w == 0 || self.h == 0 {
            return self.clone();
        }
        let (w, h) = (((self.w * most) as f64 / long as f64).round().max(1.0) as usize, ((self.h * most) as f64 / long as f64).round().max(1.0) as usize);
        let tables = Tables::of_all(self);
        let mut rgb = Vec::with_capacity(3 * w * h);
        for y in 0..h {
            for x in 0..w {
                let (x0, x1) = (x * self.w / w, ((x + 1) * self.w / w).max(x * self.w / w + 1));
                let (y0, y1) = (y * self.h / h, ((y + 1) * self.h / h).max(y * self.h / h + 1));
                let n = ((x1 - x0) * (y1 - y0)) as f64;
                for t in &tables.colour {
                    rgb.push((tables.sum(t, x0, y0, x1, y1) as f64 / n).round() as u8);
                }
            }
        }
        Image { w, h, rgb }
    }
}

/// How much darker than the glass either side a pixel must be, in luma
/// (0 to 255), to be lead: the black-hat of the picture (its closing, the
/// dark lines filled in from round them, less the picture). A line of lead
/// is dark beside its glass whatever its own shade, black in a lit window
/// and grey or silver in a photograph of one lit from the front; and a
/// piece of dark glass, a deep green or a ruby, is as dark across as at
/// its edge, so it is glass and not lead. Tried on the user's references
/// (brickloft-notes/pictorial74): 36 finds their leads and leaves their
/// mottled glass.
pub const LEAD_DEPTH: i16 = 36;

/// Which pixels of `image` are lead: darker by [`LEAD_DEPTH`] than the
/// picture closed over a square a 120th of its longer side across (5
/// pixels each way at 640), the widest a line of lead is drawn. The max and
/// min filters are separable, a row pass and a column pass each.
pub fn lead_pixels(image: &Image) -> Vec<bool> {
    line_pixels(image).into_iter().map(|c| c == LEAD).collect()
}

/// A pixel of lead (see [`line_pixels`]).
pub const LEAD: u8 = 1;
/// A pixel of a line painted on the glass (see [`line_pixels`]).
pub const PAINTED: u8 = 2;

/// Which pixels of `image` are lines, and which kind: [`LEAD`] where a line
/// is grey or black, as lead is however it is lit (see [`lead_pixels`]);
/// [`PAINTED`] where a line as dark against its glass is coloured, the
/// shading painted between a flower's petals or the veins of a leaf, which
/// is drawn as a detail line and does not part pieces; 0 elsewhere. Taken
/// as lead, a red flower's dark red shading made its petals lead, and the
/// flower was lost (the user, on round 3's first sheet: "it hasn't got the
/// flower petal shapes correct still").
pub fn line_pixels(image: &Image) -> Vec<u8> {
    let (w, h) = (image.w, image.h);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let r = (w.max(h) / 120).max(3);
    let luma: Vec<i16> = (0..w * h).map(|i| { let p = &image.rgb[3 * i..3 * i + 3]; ((54 * p[0] as u32 + 183 * p[1] as u32 + 19 * p[2] as u32) >> 8) as i16 }).collect();
    let pass = |src: &[i16], max: bool, rows: bool| -> Vec<i16> {
        let mut out = vec![0i16; w * h];
        let (outer, inner) = if rows { (h, w) } else { (w, h) };
        for o in 0..outer {
            for i in 0..inner {
                let (lo, hi) = (i.saturating_sub(r), (i + r).min(inner - 1));
                let at = |k: usize| if rows { src[k + w * o] } else { src[o + w * k] };
                let v = (lo..=hi).map(at).fold(if max { i16::MIN } else { i16::MAX }, |a, b| if max { a.max(b) } else { a.min(b) });
                if rows { out[i + w * o] = v } else { out[o + w * i] = v }
            }
        }
        out
    };
    let closed = pass(&pass(&pass(&pass(&luma, true, true), true, false), false, true), false, false);
    let opened = pass(&pass(&pass(&pass(&luma, false, true), false, false), true, true), true, false);
    // (black, and darker than round it: lead in a lit window; or much darker than round it, by depth and by half:
    // grey lead between pale glass in a photograph lit from the front. A mottle of the glass's own is neither. Or
    // a grey line lighter than the dark glass round it, by depth: lead lit from the front over deep red or green
    // glass, which shows silver, as the petal lines of a dark rose do; the user on round 2: "the Rose petal
    // outlines are completely missing")
    (0..w * h)
        .map(|i| {
            let p = &image.rgb[3 * i..3 * i + 3];
            let grey = p.iter().max().unwrap_or(&0) - p.iter().min().unwrap_or(&0) <= GREY;
            let (depth, black) = (closed[i] - luma[i], p.iter().all(|c| *c < 72));
            let darker = (black && depth >= LEAD_DEPTH / 2) || (depth >= LEAD_DEPTH && 5 * luma[i] <= 3 * closed[i]);
            if (darker && grey) || (grey && luma[i] <= LEAD_LIT && luma[i] - opened[i] >= LEAD_DEPTH && opened[i] <= DARK_GLASS) {
                LEAD
            } else if darker {
                PAINTED
            } else {
                0
            }
        })
        .collect()
}

/// How far apart a pixel's channels may be for it to be grey, as lead is
/// (0 to 255): silver lead over red glass is still within 48.
const GREY: u8 = 48;

/// The lightest (luma, 0 to 255) a light line may be to be lead lit from
/// the front: lead shows mid grey or silver, where a thin pane of white
/// glass between dark leaves is lighter.
const LEAD_LIT: i16 = 170;

/// The lightest (luma, 0 to 255) the glass round a light line may be for
/// the line to be lead lit from the front: deep red, green or blue glass.
/// Round pale glass, a light line is a pane of its own.
const DARK_GLASS: i16 = 90;

/// How much of a sample must be dark for it to be lead: a third, so that
/// a line of lead a third as wide as a sample is still found.
const DARK_SHARE: f32 = 0.33;

/// How deep in cells (from its edge to its middle) a dark patch must be, at
/// the least, to be a dark field of stone and not a line of lead: a cell
/// and a half, a patch three cells across, wider than any lead.
const THICK: f64 = 1.5;


/// Summed tables of an image: of each colour over the glass (pixels not
/// lead), and of the lead's pixels, so that any box of pixels is read in
/// four lookups. Made once a picture (see `pictorial::Source`) and kept.
pub struct Tables {
    w: usize,
    h: usize,
    /// red, green and blue summed over pixels that are not lead
    colour: [Vec<u32>; 3],
    /// pixels that are lead
    dark: Vec<u32>,
    /// pixels that are painted lines (see [`line_pixels`])
    paint: Vec<u32>,
    /// red, green and blue summed over the pixels that are lead, so that a
    /// dark field (a black night, a deep shadow) has its own colour
    lead: [Vec<u32>; 3],
}

/// One half cell of a window read from its image: how much of it is lead,
/// and its glass's mean colour in Oklab (`None` where it is all lead).
#[derive(Clone, Copy, Debug)]
struct Sample {
    dark: f32,
    /// how much of it is a painted line
    paint: f32,
    lab: Option<[f32; 3]>,
    /// the mean colour of every pixel, lead too
    all: [f32; 3],
}

impl Tables {
    /// The tables of `image`, lead told apart.
    pub fn of(image: &Image) -> Tables {
        Tables::made(image, true)
    }

    /// The tables of every pixel, none told apart as lead (for shrinking).
    fn of_all(image: &Image) -> Tables {
        Tables::made(image, false)
    }

    fn made(image: &Image, lead: bool) -> Tables {
        let (w, h) = (image.w, image.h);
        let mask = if lead { line_pixels(image) } else { vec![0; w * h] };
        let stride = w + 1;
        let mut colour = [vec![0u32; stride * (h + 1)], vec![0u32; stride * (h + 1)], vec![0u32; stride * (h + 1)]];
        let mut dark = vec![0u32; stride * (h + 1)];
        let mut paint = vec![0u32; stride * (h + 1)];
        let mut lead_colour = [vec![0u32; stride * (h + 1)], vec![0u32; stride * (h + 1)], vec![0u32; stride * (h + 1)]];
        for y in 0..h {
            let mut row = [0u32; 8];
            for x in 0..w {
                let p = image.at(x, y);
                let is_dark = mask[x + w * y] == LEAD;
                row[7] += (mask[x + w * y] == PAINTED) as u32;
                let at = if is_dark { 4 } else { 0 }; // (the glass's colour in 0 to 2, the lead's in 4 to 6)
                row[3] += is_dark as u32;
                for c in 0..3 {
                    row[at + c] += p[c] as u32;
                }
                let i = (x + 1) + stride * (y + 1);
                for c in 0..3 {
                    colour[c][i] = colour[c][i - stride] + row[c];
                    lead_colour[c][i] = lead_colour[c][i - stride] + row[4 + c];
                }
                dark[i] = dark[i - stride] + row[3];
                paint[i] = paint[i - stride] + row[7];
            }
        }
        Tables { w, h, colour, dark, paint, lead: lead_colour }
    }

    /// The sum of `t` over pixels `x0..x1`, `y0..y1`.
    fn sum(&self, t: &[u32], x0: usize, y0: usize, x1: usize, y1: usize) -> u32 {
        let s = self.w + 1;
        t[x1 + s * y1] + t[x0 + s * y0] - t[x0 + s * y1] - t[x1 + s * y0]
    }

    /// The box of pixels from `u0, v0` to `u1, v1` (any reals: held to the
    /// image, the edge's pixels standing for what is past it, and at least
    /// a pixel each way).
    fn sample(&self, u0: f64, v0: f64, u1: f64, v1: f64) -> Sample {
        let span = |a: f64, b: f64, n: usize| {
            let lo = (a.min(b).round().max(0.0) as usize).min(n - 1);
            let hi = (a.max(b).round() as usize).clamp(lo + 1, n);
            (lo, hi)
        };
        let (x0, x1) = span(u0, u1, self.w);
        let (y0, y1) = span(v0, v1, self.h);
        let all = ((x1 - x0) * (y1 - y0)) as u32;
        let dark = self.sum(&self.dark, x0, y0, x1, y1);
        let glass = all - dark;
        let lab = (glass > 0).then(|| {
            let mean = |c: usize| self.sum(&self.colour[c], x0, y0, x1, y1) as f32 / glass as f32;
            oklab([mean(0), mean(1), mean(2)])
        });
        let whole = |c: usize| (self.sum(&self.colour[c], x0, y0, x1, y1) + self.sum(&self.lead[c], x0, y0, x1, y1)) as f32 / all as f32;
        Sample { dark: dark as f32 / all as f32, paint: self.sum(&self.paint, x0, y0, x1, y1) as f32 / all as f32, lab, all: oklab([whole(0), whole(1), whole(2)]) }
    }
}

/// An sRGB colour, 0 to 255 a channel, in Oklab (Björn Ottosson's,
/// <https://bottosson.github.io/posts/oklab/>): distances in it are near
/// what the eye sees, so the palette and the nearest colour are chosen in
/// it, where in RGB a dark blue and a black are near and two greens far.
pub fn oklab(c: [f32; 3]) -> [f32; 3] {
    let lin = |v: f32| {
        let v = v / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

/// The reverse of [`oklab`], held to 0 to 255.
pub fn srgb(lab: [f32; 3]) -> [u8; 3] {
    let l = (lab[0] + 0.396_337_78 * lab[1] + 0.215_803_76 * lab[2]).powi(3);
    let m = (lab[0] - 0.105_561_346 * lab[1] - 0.063_854_17 * lab[2]).powi(3);
    let s = (lab[0] - 0.089_484_18 * lab[1] - 1.291_485_5 * lab[2]).powi(3);
    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let b = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
    let gamma = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        let e = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (e * 255.0).round() as u8
    };
    [gamma(r), gamma(g), gamma(b)]
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// The nearest of `palette` (in Oklab) to `lab`.
fn nearest(palette: &[[f32; 3]], lab: [f32; 3]) -> usize {
    (0..palette.len()).min_by(|&a, &b| distance(palette[a], lab).total_cmp(&distance(palette[b], lab))).unwrap_or(0)
}

/// How strong a colour (Oklab chroma) a pocket of glass must be, most of
/// it, to be kept as a piece of a cell or more (see `fill_pockets`): a
/// pale green leaf or a pink bud (0.05 and more), where clear, white and
/// grey glass are under 0.03.
const COLOURED: f32 = 0.05;

/// How strong a colour (Oklab chroma) a pixel must be to count as
/// saturated: a red flower, a green leaf, a blue sky (0.08 and more);
/// clear and white glass, grey lead and beige stone are under it.
pub const SATURATED: f32 = 0.08;

/// The hue family of an Oklab colour, one of eight of 45 degrees of hue
/// (red, orange, yellow, green, teal, blue, violet, pink, about), or
/// `None` where it is too grey (chroma under `least`) to have one: what the
/// palette keeps a colour of wherever a picture has some, and how the sheet
/// measures whether a saturated colour came through.
pub fn hue_family(lab: [f32; 3], least: f32) -> Option<u8> {
    let c = lab[1].hypot(lab[2]);
    (c >= least).then(|| ((lab[2].atan2(lab[1]).to_degrees() + 360.0 + 22.5) % 360.0 / 45.0) as u8 % 8)
}

/// How much more a saturated pixel counts in the palette than a grey one:
/// up to 9 times, from chroma 0.04 to 0.16. Counted by area alone, the
/// large pale panes of a picture (clear glass, a frame) take most of the
/// colours and a small red flower is given the nearest beige (the user on
/// round 2: "reds, blues and greens washed to beige; flowers lost").
fn weight(lab: [f32; 3]) -> f32 {
    1.0 + 8.0 * ((lab[1].hypot(lab[2]) - 0.04) / 0.12).clamp(0.0, 1.0)
}

/// The share of a picture's glass (its pixels not lead) that one hue
/// family of saturated colour must have for the palette to keep a colour
/// of it: one in 250, a few small flowers in a large panel.
const FAMILY_SHARE: f64 = 0.004;

/// The image's own glass colours, `count` of them: k-means in Oklab over
/// its pixels that are not lead (a sample of at most about 40,000, every
/// so many rows and columns), each weighted by how saturated it is
/// ([`weight`]), started by k-means++ from a fixed seed, so that the same
/// image always gives the same palette. Then every hue family the picture
/// has a share of ([`FAMILY_SHARE`], saturated) is given a colour if it has
/// none, in place of the colour nearest another: a picture of pale glass
/// with a few red flowers keeps a red. In order of lightness, darkest
/// first, for the panel to list them alike each time.
pub fn palette(image: &Image, count: usize) -> Vec<[u8; 3]> {
    let count = count.max(1);
    let step = ((image.w * image.h) as f64 / 40_000.0).sqrt().ceil().max(1.0) as usize;
    let lead = lead_pixels(image);
    let mut points: Vec<[f32; 3]> = Vec::new();
    for y in (0..image.h).step_by(step) {
        for x in (0..image.w).step_by(step) {
            let p = image.at(x, y);
            if !lead[x + image.w * y] {
                points.push(oklab([p[0] as f32, p[1] as f32, p[2] as f32]));
            }
        }
    }
    if points.is_empty() {
        return vec![[128, 128, 128]; 1];
    }
    let weights: Vec<f32> = points.iter().map(|p| weight(*p)).collect();
    // k-means++: each next centre drawn with odds by its weight and squared distance to the nearest so far
    let mut centres = vec![points[(mix(0x9a1e, points.len() as u64) % points.len() as u64) as usize]];
    let mut near: Vec<f32> = points.iter().map(|p| distance(*p, centres[0])).collect();
    while centres.len() < count {
        let total: f64 = near.iter().zip(&weights).map(|(d, w)| (*d * *w) as f64).sum();
        if total <= 0.0 {
            break;
        }
        let mut at = (mix(0x9a1e, centres.len() as u64 + 1) % 1_000_000) as f64 / 1_000_000.0 * total;
        let mut chosen = points.len() - 1;
        for (i, d) in near.iter().enumerate() {
            at -= (*d * weights[i]) as f64;
            if at <= 0.0 {
                chosen = i;
                break;
            }
        }
        let c = points[chosen];
        centres.push(c);
        for (i, p) in points.iter().enumerate() {
            near[i] = near[i].min(distance(*p, c));
        }
    }
    let lloyd = |centres: &mut Vec<[f32; 3]>, rounds: usize| {
        for _ in 0..rounds {
            let mut sums = vec![[0f64; 4]; centres.len()];
            for (p, w) in points.iter().zip(&weights) {
                let k = nearest(centres, *p);
                for c in 0..3 {
                    sums[k][c] += (p[c] * w) as f64;
                }
                sums[k][3] += *w as f64;
            }
            for (k, s) in sums.iter().enumerate() {
                if s[3] > 0.0 {
                    centres[k] = [(s[0] / s[3]) as f32, (s[1] / s[3]) as f32, (s[2] / s[3]) as f32];
                }
            }
        }
    };
    lloyd(&mut centres, 12);
    // (each hue family the picture has enough of, given a colour where it has none)
    let mut family = [(0usize, [0f64; 3]); 8];
    for p in &points {
        if let Some(f) = hue_family(*p, SATURATED) {
            let e = &mut family[f as usize];
            e.0 += 1;
            for c in 0..3 {
                e.1[c] += p[c] as f64;
            }
        }
    }
    let mut added = false;
    for (f, (n, sum)) in family.iter().enumerate() {
        // (a colour of the family as strong as three quarters of the family's mean: a tan does not stand for a gold)
        let mean = [(sum[0] / (*n).max(1) as f64) as f32, (sum[1] / (*n).max(1) as f64) as f32, (sum[2] / (*n).max(1) as f64) as f32];
        let strong = 0.75 * mean[1].hypot(mean[2]);
        if (*n as f64) < FAMILY_SHARE * points.len() as f64 || centres.len() < 2 || centres.iter().any(|c| hue_family(*c, strong) == Some(f as u8)) {
            continue;
        }
        // (in place of the centre nearest another: the palette's most alike pair gives up one)
        let redundant = (0..centres.len()).min_by(|&a, &b| {
            let gap = |k: usize| (0..centres.len()).filter(|&o| o != k).map(|o| distance(centres[k], centres[o])).fold(f32::MAX, f32::min);
            gap(a).total_cmp(&gap(b))
        });
        if let Some(r) = redundant {
            centres[r] = mean;
            added = true;
        }
    }
    if added {
        lloyd(&mut centres, 4);
    }
    centres.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut colours: Vec<[u8; 3]> = centres.into_iter().map(srgb).collect();
    colours.dedup();
    colours
}

/// Where a window's cells fall on its image: the cell place `(x, y)`
/// (across and up from the canvas's low corner) is the pixel
/// `(origin[0] + x scale[0], origin[1] - y scale[1])` (pixels from the
/// image's top left).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map {
    pub origin: [f64; 2],
    pub scale: [f64; 2],
}

/// How a picture is converted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// how wide the lead is, in cells
    pub lead: f64,
    /// the fewest cells a piece of glass may be; smaller patches are joined
    /// to the piece beside them nearest in colour
    pub least: f64,
    /// how far, in cells, a traced line of lead may be from the straight
    /// runs it is simplified to
    pub tolerance: f64,
}

/// The picture of `image` on `canvas`, its cells placed on the image by
/// `map`, its glass in `palette` (colour `k + 1` is `palette[k]`; 0 is
/// stone), its lead as a layer of its own (see [`Picture::ridge`]).
///
/// The pieces are the regions the image's own lead parts, each its mean
/// colour: painted shading inside a piece does not cut it, as the user's
/// method has it ("the regions between leads are pieces"). Only where one
/// region holds two large patches of clearly different colour (a line of
/// lead the image shows too faintly to find) is it cut between them, with
/// lead, as a glazier would.
pub fn convert(tables: &Tables, map: Map, canvas: &Canvas, palette: &[[u8; 3]], options: Options, picture: Option<&(dyn Fn(f64, f64) -> bool + Sync)>, threads: Threads) -> Picture {
    traced(tables, map, canvas, palette, options, picture, threads).0
}

/// The picture's outlines as traced, before any brick is laid: `sub`
/// samples a cell each way, `gw` by `gh` of them, each sample's piece
/// (`None` where it is lead or outside), and the lead's smooth curves in
/// cells. For measuring the tracing apart from the laying (the sheet).
pub struct Traced {
    pub sub: usize,
    pub gw: usize,
    pub gh: usize,
    pub piece: Vec<Option<u32>>,
    pub segments: Vec<([f64; 2], [f64; 2])>,
}

/// How many samples a cell is traced at each way, at the least and at
/// the most: the picture is traced at its own pixels (about a sample a
/// pixel) where it has them, and never under 4 a cell, so that a shape is
/// decided on a grid much finer than the bricks and only then laid in
/// them (the user, on round 3's first sheet: "the tracing needs to be more
/// fine and it should compute a more high-resolution tracing first"; it
/// was at 2 a cell, half cells, before).
const SUB: (usize, usize) = (4, 8);

/// [`convert`], with the tracing it was laid from.
pub fn traced(tables: &Tables, map: Map, canvas: &Canvas, palette: &[[u8; 3]], options: Options, picture: Option<&(dyn Fn(f64, f64) -> bool + Sync)>, threads: Threads) -> (Picture, Traced) {
    let (w, h) = (canvas.w, canvas.h);
    let sub = (map.scale[0].min(map.scale[1]).round() as usize).clamp(SUB.0, SUB.1);
    let s = sub as f64;
    let (gw, gh) = (sub * w, sub * h);
    let n = gw * gh;
    let lab_palette: Vec<[f32; 3]> = palette.iter().map(|c| oklab([c[0] as f32, c[1] as f32, c[2] as f32])).collect();
    let inside_sample = |i: usize, j: usize| canvas.inside[i / sub + w * (j / sub)];
    let pixel = |i: usize, j: usize| [map.origin[0] + (i as f64 + 0.5) / s * map.scale[0], map.origin[1] - (j as f64 + 0.5) / s * map.scale[1]];
    // (lengths and areas in samples, from cells)
    let long = |cells: f64| (cells * s).round().max(1.0) as usize;
    let area = |cells: f64| (cells * s * s).round().max(1.0) as usize;
    // 1. the samples read from the image
    let mut samples: Vec<Option<Sample>> = threads
        .map(gh, 64, |j| {
            (0..gw)
                .map(|i| {
                    inside_sample(i, j).then(|| {
                        let (x0, y0) = (i as f64 / s, j as f64 / s);
                        let (x1, y1) = (x0 + 1.0 / s, y0 + 1.0 / s);
                        tables.sample(map.origin[0] + x0 * map.scale[0], map.origin[1] - y1 * map.scale[1], map.origin[0] + x1 * map.scale[0], map.origin[1] - y0 * map.scale[1])
                    })
                })
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
    // (the margin: the window's samples past the picture, plain glass the colour of the picture's edge, led off
    // from it, until the generator extends the picture; see `pictorial`)
    let margin: Vec<bool> = (0..n).map(|k| samples[k].is_some() && picture.is_some_and(|holds| { let p = pixel(k % gw, k / gw); !holds(p[0], p[1]) })).collect();
    let edge: Vec<bool> = (0..n).map(|k| { let (i, j) = (k % gw, k / gw); [(i.wrapping_sub(1), j), (i + 1, j), (i, j.wrapping_sub(1)), (i, j + 1)].iter().any(|&(x, y)| x < gw && y < gh && samples[x + gw * y].is_some() && margin[x + gw * y] != margin[k]) }).collect();
    if margin.iter().any(|m| *m) {
        let ring: Vec<[f32; 3]> = (0..n).filter(|&k| !margin[k] && edge[k]).filter_map(|k| samples[k].and_then(|s| s.lab)).collect();
        let mean = if ring.is_empty() { [0.7, 0.0, 0.0] } else { let f = ring.len() as f32; [0, 1, 2].map(|c| ring.iter().map(|l| l[c]).sum::<f32>() / f) };
        for k in (0..n).filter(|&k| margin[k]) {
            samples[k] = Some(Sample { dark: 0.0, paint: 0.0, lab: Some(mean), all: mean });
        }
    }
    // 2. lead, and dark fields where the dark is thick: dark glass, not lead (no lead where the picture has no line)
    let dark: Vec<bool> = samples.iter().map(|s| s.is_some_and(|s| s.dark >= DARK_SHARE || s.lab.is_none())).collect();
    let depth = chamfer(gw, gh, &dark);
    let thick = long(THICK) as u32;
    let mut field = vec![false; n];
    for k in (0..n).filter(|&k| depth[k] >= thick) {
        // (the whole of a thick patch's core, and the samples round it within its depth)
        let (i, j) = ((k % gw) as i64, (k / gw) as i64);
        let r = depth[k] as i64 - 1;
        for dj in -r..=r {
            for di in -r..=r {
                let (x, y) = (i + di, j + dj);
                if x >= 0 && y >= 0 && x < gw as i64 && y < gh as i64 && dark[(x + gw as i64 * y) as usize] {
                    field[(x + gw as i64 * y) as usize] = true;
                }
            }
        }
    }
    // 3. the image's lead, kept only where it is a line: thinned to its middle; spurs, scraps and the lead round
    // pockets too small to be a piece taken away; gaps closed; then traced and smoothed to curves
    let least = area(options.least);
    let (spur, scrap) = (long((options.least + 2.0) / 2.0), long(options.least));
    let present: Vec<bool> = samples.iter().map(|s| s.is_some()).collect();
    let mut line: Vec<bool> = (0..n).map(|k| (dark[k] && !field[k]) || (margin[k] && edge[k])).collect();
    // (every line the picture has, thinned, before any is taken away: what is left of it after the lead is found is
    // its painted detail, see below)
    let mut drawn: Vec<bool> = (0..n).map(|k| line[k] || samples[k].is_some_and(|s| s.paint >= DARK_SHARE)).collect();
    thin(gw, gh, &mut drawn);
    // (a pocket of glass too small to be a piece is filled before thinning, so that its lead thins to one line
    // through it and the piece is one with its neighbours, and a fleck of light in a line of lead is no hole in it;
    // but a pocket of strong colour of a cell or more is a piece, a flower or a leaf, and is kept: the user on
    // round 2, flowers "lost")
    let vivid: Vec<bool> = samples.iter().map(|s| s.and_then(|s| s.lab).is_some_and(|l| l[1].hypot(l[2]) >= COLOURED)).collect();
    let cell = area(1.0);
    fill_pockets(gw, gh, &mut line, &present, &vivid, least, cell);
    thin(gw, gh, &mut line);
    for _ in 0..2 {
        prune(gw, gh, &mut line, spur);
        drop_scraps(gw, gh, &mut line, scrap);
        close_gaps(gw, gh, &mut line, spur);
        if !fill_pockets(gw, gh, &mut line, &present, &vivid, least / 2, cell) {
            break;
        }
        thin(gw, gh, &mut line);
    }
    prune(gw, gh, &mut line, spur);
    drop_scraps(gw, gh, &mut line, scrap);
    // (the chains in samples, smoothed, then in cells; and as the lead is laid, see `laid`)
    let curves = |set: &[bool], shortest: usize| -> Vec<Vec<[f64; 2]>> {
        trace(gw, gh, set).into_iter().filter(|c| c.len() >= shortest).map(|chain| smooth(&chain, options.tolerance * s).into_iter().map(|p| [p[0] / s, p[1] / s]).collect()).collect()
    };
    let lay = |chains: Vec<Vec<[f64; 2]>>| -> Vec<([f64; 2], [f64; 2])> { chains.iter().flat_map(|c| laid(c, options.lead)).collect() };
    let lines = curves(&line, 0);
    // 4. the regions between the lead: the samples the lead's smooth curves pass through, side to side
    let mut wall = vec![false; n];
    for (a, b) in lines.iter().flat_map(|c| pairs(c)) {
        cover(gw, gh, [a[0] * s, a[1] * s], [b[0] * s, b[1] * s], &mut wall);
    }
    // (the picture's own lines that the lead left out, a vein painted in a leaf, a petal's line that stops in the
    // glass: drawn as lines of lead that part nothing, laid after the regions are found, where they are at least
    // [`DETAIL`] cells long; so a line shows once the window is large enough for it to be that many cells, and is
    // not lost among its pieces)
    let near_lead = grown(gw, gh, &line, sub);
    for k in 0..n {
        drawn[k] &= !near_lead[k] && !margin[k];
    }
    drop_scraps(gw, gh, &mut drawn, long(DETAIL));
    let mut segments = lay(lines);
    let detail = lay(curves(&drawn, long(DETAIL / 2.0)));
    let open: Vec<Option<u32>> = (0..n).map(|k| (samples[k].is_some() && !wall[k]).then_some(0)).collect();
    let region = patches(gw, gh, &open);
    // 5. each region's colour patches, small ones joined to the patch beside them nearest in colour (in the same
    // region: two regions never touch side to side); a patch kept apart only where it is large. A sample of lead
    // the lead does not cover, or of a dark field, is its colour, lead and all.
    // (a sample of a line has no colour of its own: the line's colour, by a sample a pixel, would be a sliver of a
    // piece along it, and a sliver's lead beside the line's)
    let rim: Vec<bool> = (0..n).map(|k| dark[k] && !field[k]).collect();
    let colour_of = |k: usize| samples[k].map(|s| if field[k] { s.all } else { s.lab.unwrap_or(s.all) });
    let quantised: Vec<Option<u32>> = (0..n).map(|k| region[k].and(colour_of(k)).filter(|_| !rim[k]).map(|lab| nearest(&lab_palette, lab) as u32)).collect();
    let keyed: Vec<Option<u32>> = (0..n).map(|k| Some(region[k]? * lab_palette.len() as u32 + quantised[k]?)).collect();
    let mut piece = patches(gw, gh, &keyed);
    let mut means = region_means(&piece, &samples, &dark, &field);
    join_specks(gw, gh, &mut piece, &mut means, least as u32 * SPLIT, cell as f64);
    join_soft(gw, gh, &mut piece, &mut means, &region);
    // (the samples of a line's rim, which have no colour of their own, given the piece beside them in their region, so
    // that two pieces either side of a line the lead left out are side by side and led apart below)
    let mut queue: std::collections::VecDeque<usize> = (0..n).filter(|&k| piece[k].is_some()).collect();
    while let Some(k) = queue.pop_front() {
        let (i, j) = (k % gw, k / gw);
        for (x, y) in [(i.wrapping_sub(1), j), (i + 1, j), (i, j.wrapping_sub(1)), (i, j + 1)] {
            if x < gw && y < gh {
                let m = x + gw * y;
                if piece[m].is_none() && region[m].is_some() && region[m] == region[k] {
                    piece[m] = piece[k];
                    queue.push_back(m);
                }
            }
        }
    }
    // (each piece the palette colour most of its glass is: the mean of a piece of mottled glass, blue, green and violet
    // painted together, is a grey that none of it is, where the colour most of it is reads as the piece)
    let mut votes = vec![0u32; means.len() * lab_palette.len()];
    for k in 0..n {
        if let (Some(p), Some(q)) = (piece[k], quantised[k].filter(|_| !dark[k] || field[k])) {
            votes[p as usize * lab_palette.len() + q as usize] += 1;
        }
    }
    let piece_colour: Vec<u8> = (0..means.len())
        .map(|p| {
            let row = &votes[p * lab_palette.len()..(p + 1) * lab_palette.len()];
            match row.iter().enumerate().max_by_key(|(q, v)| (**v, std::cmp::Reverse(*q))) {
                Some((q, v)) if *v > 0 => 1 + q as u8,
                _ => { let m = means[p]; if m.3 > 0.0 { 1 + nearest(&lab_palette, [(m.0 / m.3) as f32, (m.1 / m.3) as f32, (m.2 / m.3) as f32]) as u8 } else { 0 } }
            }
        })
        .collect();
    // 6. lead between every two pieces of one region of different colours, as a glazier leads every change of glass
    // (pieces that shade into each other were joined into one by `join_soft`, so these are sharp changes): laid as
    // smooth curves in front of the glass, the lead hides the glass's steps of a cell, one colour a cell (the user on
    // round 2: "a lot of jagged staircase patterns which should be smooth curves")
    let mut split = vec![false; n];
    for j in 0..gh {
        for i in 0..gw {
            let Some(a) = piece[i + gw * j] else { continue };
            for (x, y) in [(i + 1, j), (i, j + 1)] {
                if x < gw && y < gh {
                    if let Some(b) = piece[x + gw * y] {
                        if b != a && piece_colour[a as usize] != piece_colour[b as usize] {
                            split[x + gw * y] = true;
                        }
                    }
                }
            }
        }
    }
    // (not beside the lead already laid: two lines side by side are one ragged band)
    let by_lead = grown(gw, gh, &line, sub / 2 + 1);
    for k in 0..n {
        split[k] &= !by_lead[k];
    }
    thin(gw, gh, &mut split);
    prune(gw, gh, &mut split, long(0.5));
    drop_scraps(gw, gh, &mut split, long(1.0));
    segments.extend(lay(curves(&split, 0)));
    segments.extend(detail);
    // 7. each cell's piece: the piece most of what shows of it is in, past the lead laid in front of it (its samples
    // outside the lead's smooth curves), so that where two pieces meet under a line of lead the glass either side of
    // the line is each side's own and the cells' steps are under the lead; a cell the lead covers whole, by all its
    // samples; a cell all lead in the picture takes the nearest
    let near = Near::of(w, h, &segments, options.lead);
    let mut key: Vec<Option<u64>> = threads
        .map(h, 16, |y| {
            (0..w)
                .map(|x| {
                    if !canvas.inside[x + w * y] {
                        return None;
                    }
                    let (mut shown, mut all): (Vec<(u32, u32)>, Vec<(u32, u32)>) = (Vec::new(), Vec::new());
                    fn vote(votes: &mut Vec<(u32, u32)>, r: u32) {
                        match votes.iter_mut().find(|v| v.0 == r) {
                            Some(v) => v.1 += 1,
                            None => votes.push((r, 1)),
                        }
                    }
                    for (si, sj) in (0..sub).flat_map(|sj| (0..sub).map(move |si| (si, sj))) {
                        let (i, j) = (sub * x + si, sub * y + sj);
                        let Some(r) = piece[i + gw * j] else { continue };
                        vote(&mut all, r);
                        if near.depth([(i as f64 + 0.5) / s, (j as f64 + 0.5) / s]) > 0.0 {
                            vote(&mut shown, r);
                        }
                    }
                    let votes = if shown.is_empty() { all } else { shown };
                    votes.iter().max_by_key(|v| (v.1, std::cmp::Reverse(v.0))).map(|best| best.0 as u64)
                })
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
    // (a cell all lead takes the piece of the nearest cell of glass, laid under the lead as a glazier lays it)
    spread(w, h, &mut key, &canvas.inside);
    let mut picture = Picture::of(w, h, &key, |k| piece_colour.get(k as usize).copied().unwrap_or(0));
    // (every edge between two cells of different glass that no lead covers yet, led too: the cells are one colour
    // each, so such an edge is a step of a cell, which a line of lead along it hides; the user on round 2, "a lot of
    // jagged staircase patterns which should be smooth curves". The edges are marked on the samples of the cell above
    // or to the right of each, traced and laid as any line is)
    let mut bare = vec![false; n];
    let glass_at = |x: usize, y: usize| picture.colour_at(x, y).filter(|c| *c != 0);
    for y in 0..h {
        for x in 0..w {
            let Some(a) = glass_at(x, y) else { continue };
            for (dx, dy) in [(1usize, 0usize), (0, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= w || ny >= h || glass_at(nx, ny).is_none_or(|b| b == a) {
                    continue;
                }
                // (the edge's middle, and its two quarter points, all clear of the lead)
                let along = |t: f64| if dx == 1 { [nx as f64, y as f64 + t] } else { [x as f64 + t, ny as f64] };
                if [0.25, 0.5, 0.75].iter().any(|t| near.depth(along(*t)) > 0.0) {
                    for t in 0..sub {
                        let (i, j) = if dx == 1 { (sub * nx, sub * y + t) } else { (sub * x + t, sub * ny) };
                        bare[i + gw * j] = true;
                    }
                }
            }
        }
    }
    let near = if bare.iter().any(|b| *b) {
        segments.extend(lay(curves(&bare, 0)));
        Near::of(w, h, &segments, options.lead)
    } else {
        near
    };
    // 8. the lead's layer: how far each half-cell lattice point is outside the lead (negative inside)
    picture.ridge = Some(ridge(w, h, &near, threads));
    (picture, Traced { sub, gw, gh, piece, segments })
}

/// How many cells long a line of the picture's own must be, at the least,
/// to be drawn as a detail line where the lead leaves it out (see
/// `convert`, step 4): three, so that a line shows once it is three cells
/// long in the window and a dash or a speck of the glass's mottle never
/// does.
const DETAIL: f64 = 3.0;

/// How far apart (in Oklab) the colours of two pieces side by side must be
/// for lead to be laid between them where the picture shows none: a clear
/// change of hue or of light (red to green is 0.3, a white to a pale grey
/// 0.12), and not the steps of a shading painted across the glass (0.05
/// to 0.08 between neighbouring colours of the palette).
const HARD: f32 = 0.11;

/// Join each two pieces side by side in one region (no lead between them)
/// whose mean colours are nearer than [`HARD`]: a shading painted across a
/// piece, which the picture shows with no line, is one piece of glass and
/// not a patchwork of the palette's steps.
fn join_soft(gw: usize, gh: usize, piece: &mut [Option<u32>], means: &mut [(f64, f64, f64, f64)], region: &[Option<u32>]) {
    let mut parent: Vec<u32> = (0..means.len() as u32).collect();
    fn root(parent: &mut [u32], mut r: u32) -> u32 {
        while parent[r as usize] != r {
            parent[r as usize] = parent[parent[r as usize] as usize];
            r = parent[r as usize];
        }
        r
    }
    let colour = |m: (f64, f64, f64, f64)| [(m.0 / m.3.max(1.0)) as f32, (m.1 / m.3.max(1.0)) as f32, (m.2 / m.3.max(1.0)) as f32];
    for j in 0..gh {
        for i in 0..gw {
            let k = i + gw * j;
            let Some(a) = piece[k] else { continue };
            for m in [(i + 1 < gw).then(|| k + 1), (j + 1 < gh).then(|| k + gw)].into_iter().flatten() {
                let Some(b) = piece[m] else { continue };
                let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                if ra != rb && region[k] == region[m] && distance(colour(means[ra as usize]), colour(means[rb as usize])) < HARD * HARD {
                    let (keep, gone) = if means[ra as usize].3 >= means[rb as usize].3 { (ra, rb) } else { (rb, ra) };
                    parent[gone as usize] = keep;
                    let g = means[gone as usize];
                    let kept = &mut means[keep as usize];
                    *kept = (kept.0 + g.0, kept.1 + g.1, kept.2 + g.2, kept.3 + g.3);
                }
            }
        }
    }
    for p in piece.iter_mut() {
        if let Some(r) = *p {
            *p = Some(root(&mut parent, r));
        }
    }
}

/// Fill each pocket of glass (half cells of `present` not in `set`,
/// joined side to side) of fewer than `least` half cells: a piece smaller
/// than the least piece is no piece of glass. Filled, the lead round it
/// thins to one line through it. A pocket of two `cell`s (its samples) or
/// more, most of it `vivid`, is kept: a small flower or leaf; and so is
/// any pocket half of `least` or more, a piece the picture leads all
/// round, which at a sample a pixel is no fleck of light in the lead. Says whether
/// any was filled.
fn fill_pockets(gw: usize, gh: usize, set: &mut [bool], present: &[bool], vivid: &[bool], least: usize, cell: usize) -> bool {
    let open: Vec<Option<u32>> = (0..gw * gh).map(|k| (present[k] && !set[k]).then_some(0)).collect();
    let region = patches(gw, gh, &open);
    let count = region.iter().flatten().map(|r| *r as usize + 1).max().unwrap_or(0);
    let mut size = vec![(0usize, 0usize); count];
    for (k, r) in region.iter().enumerate() {
        if let Some(r) = r {
            size[*r as usize].0 += 1;
            size[*r as usize].1 += vivid[k] as usize;
        }
    }
    let mut changed = false;
    for k in 0..gw * gh {
        if region[k].is_some_and(|r| { let (n, v) = size[r as usize]; n < least && !(n >= 2 * cell && 2 * v > n) && 2 * n < least }) {
            set[k] = true;
            changed = true;
        }
    }
    changed
}

/// How many times the least piece a patch of one colour must be to be
/// cut from the rest of its region with lead of its own: four, so that
/// shading painted across a piece stays one piece and only a region of two
/// large colours, whose lead the image showed too faintly, is cut.
const SPLIT: u32 = 4;

/// Each patch of one colour, joined side to side, numbered from 0; `None`
/// where there is no colour (lead, stone, outside).
fn patches(gw: usize, gh: usize, colour: &[Option<u32>]) -> Vec<Option<u32>> {
    let mut region = vec![None; gw * gh];
    let mut next = 0u32;
    let mut stack = Vec::new();
    for start in 0..gw * gh {
        let Some(c) = colour[start] else { continue };
        if region[start].is_some() {
            continue;
        }
        region[start] = Some(next);
        stack.push(start);
        while let Some(k) = stack.pop() {
            let (i, j) = (k % gw, k / gw);
            for (x, y) in [(i.wrapping_sub(1), j), (i + 1, j), (i, j.wrapping_sub(1)), (i, j + 1)] {
                if x < gw && y < gh {
                    let m = x + gw * y;
                    if region[m].is_none() && colour[m] == Some(c) {
                        region[m] = Some(next);
                        stack.push(m);
                    }
                }
            }
        }
        next += 1;
    }
    region
}

/// Each region's summed Oklab colour and its count of half cells.
fn region_means(region: &[Option<u32>], samples: &[Option<Sample>], dark: &[bool], field: &[bool]) -> Vec<(f64, f64, f64, f64)> {
    let count = region.iter().flatten().map(|r| *r as usize + 1).max().unwrap_or(0);
    let mut means = vec![(0.0, 0.0, 0.0, 0.0); count];
    for (k, r) in region.iter().enumerate() {
        // (a dark field's colour is its pixels', lead and all; lead elsewhere is left out of its piece's colour)
        let (Some(r), Some(Some(lab))) = (r, samples[k].map(|s| if field[k] { Some(s.all) } else { s.lab })) else { continue };
        if dark[k] && !field[k] {
            continue;
        }
        let m = &mut means[*r as usize];
        m.0 += lab[0] as f64;
        m.1 += lab[1] as f64;
        m.2 += lab[2] as f64;
        m.3 += 1.0;
    }
    means
}

/// Join every region of fewer than `least` half cells to the region beside
/// it nearest in mean colour, smallest first; a region with no region
/// beside it (an island in the lead) of fewer than a quarter of `least` is
/// lead.
fn join_specks(gw: usize, gh: usize, region: &mut [Option<u32>], means: &mut [(f64, f64, f64, f64)], least: u32, cell: f64) {
    let count = means.len();
    let mut parent: Vec<u32> = (0..count as u32).collect();
    fn root(parent: &mut [u32], mut r: u32) -> u32 {
        while parent[r as usize] != r {
            parent[r as usize] = parent[parent[r as usize] as usize];
            r = parent[r as usize];
        }
        r
    }
    // (each pair of regions side by side, once)
    let mut beside: Vec<Vec<u32>> = vec![Vec::new(); count];
    for j in 0..gh {
        for i in 0..gw {
            let Some(a) = region[i + gw * j] else { continue };
            for (x, y) in [(i + 1, j), (i, j + 1)] {
                if x < gw && y < gh {
                    if let Some(b) = region[x + gw * y] {
                        if a != b && !beside[a as usize].contains(&b) {
                            beside[a as usize].push(b);
                            beside[b as usize].push(a);
                        }
                    }
                }
            }
        }
    }
    let mut order: Vec<u32> = (0..count as u32).collect();
    order.sort_by(|a, b| means[*a as usize].3.total_cmp(&means[*b as usize].3).then(a.cmp(b)));
    let mut lead_of = vec![false; count];
    for r in order {
        let r = root(&mut parent, r);
        let m = means[r as usize];
        if m.3 >= least as f64 {
            continue;
        }
        let colour = |m: (f64, f64, f64, f64)| [(m.0 / m.3.max(1.0)) as f32, (m.1 / m.3.max(1.0)) as f32, (m.2 / m.3.max(1.0)) as f32];
        let mut best: Option<(f32, u32)> = None;
        for b in beside[r as usize].clone() {
            let b = root(&mut parent, b);
            if b == r || lead_of[b as usize] {
                continue;
            }
            let d = distance(colour(m), colour(means[b as usize]));
            if best.is_none_or(|(bd, bb)| d < bd || (d == bd && b < bb)) {
                best = Some((d, b));
            }
        }
        // (a patch of a cell or more of strong colour, far from every colour beside it, is kept: a small red flower
        // among green leaves is a piece of its own however small)
        let c = colour(m);
        if m.3 >= 2.0 * cell && c[1].hypot(c[2]) >= COLOURED && best.is_some_and(|(d, _)| d >= 4.0 * HARD * HARD) {
            continue;
        }
        match best {
            Some((_, b)) => {
                parent[r as usize] = b;
                let mb = &mut means[b as usize];
                *mb = (mb.0 + m.0, mb.1 + m.1, mb.2 + m.2, mb.3 + m.3);
                let moved = std::mem::take(&mut beside[r as usize]);
                for c in moved {
                    if !beside[b as usize].contains(&c) {
                        beside[b as usize].push(c);
                    }
                }
            }
            None if m.3 * 4.0 < least as f64 => lead_of[r as usize] = true,
            None => {}
        }
    }
    for k in 0..region.len() {
        if let Some(r) = region[k] {
            let r = root(&mut parent, r);
            region[k] = (!lead_of[r as usize]).then_some(r);
        }
    }
}

/// Give each inside cell with no piece the piece of the nearest cell with
/// one, side to side.
fn spread(w: usize, h: usize, key: &mut [Option<u64>], inside: &[bool]) {
    let mut queue: std::collections::VecDeque<usize> = (0..w * h).filter(|&c| key[c].is_some()).collect();
    while let Some(c) = queue.pop_front() {
        let (x, y) = (c % w, c / w);
        for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
            if nx < w && ny < h {
                let m = nx + w * ny;
                if inside[m] && key[m].is_none() {
                    key[m] = key[c];
                    queue.push_back(m);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glass::stained::Outline;

    /// A test image: `w` by `h`, white, with `paint` setting colours.
    fn image(w: usize, h: usize, paint: impl Fn(usize, usize) -> [u8; 3]) -> Image {
        let mut rgb = Vec::with_capacity(3 * w * h);
        for y in 0..h {
            for x in 0..w {
                rgb.extend(paint(x, y));
            }
        }
        Image { w, h, rgb }
    }

    fn canvas(w: usize, h: usize) -> Canvas {
        Canvas { w, h, inside: vec![true; w * h], outline: Outline::Square, size: w.min(h) as i32, orders: 1 }
    }

    const OPTIONS: Options = Options { lead: 1.0, least: 3.0, tolerance: 0.6 };

    /// Four panes of four colours parted by a black cross of lead: four
    /// pieces in the four colours, the lead's layer along the cross, and
    /// the cross's two lines level and upright.
    #[test]
    fn four_panes_parted_by_a_cross_of_lead_are_four_pieces_with_lead_on_the_cross() {
        let colours = [[200, 30, 40], [40, 80, 200], [240, 200, 40], [40, 160, 70]];
        let img = image(160, 160, |x, y| if (78..82).contains(&x) || (78..82).contains(&y) { [10, 10, 10] } else { colours[(x / 80) + 2 * (y / 80)] });
        let palette = palette(&img, 4);
        assert_eq!(palette.len(), 4, "{palette:?}");
        let tables = Tables::of(&img);
        // a window of 40 cells over the image, 4 pixels a cell
        let c = canvas(40, 40);
        let picture = convert(&tables, Map { origin: [0.0, 160.0], scale: [4.0, 4.0] }, &c, &palette, OPTIONS, None, Threads::ONE);
        assert_eq!(picture.colour.len(), 4, "pieces: {:?}", picture.colour);
        // each quarter's middle is its own colour
        let lab: Vec<[f32; 3]> = palette.iter().map(|c| oklab([c[0] as f32, c[1] as f32, c[2] as f32])).collect();
        for (k, at) in [(10usize, 30usize), (30, 30), (10, 10), (30, 10)].into_iter().enumerate() {
            let want = colours[k];
            let got = picture.colour_at(at.0, at.1).unwrap();
            assert_eq!(nearest(&lab, oklab([want[0] as f32, want[1] as f32, want[2] as f32])) as u8 + 1, got, "quarter {k}");
        }
        // the lead's layer is inside the lead on the cross and outside it elsewhere
        assert!(picture.dark(20.0, 10.0).unwrap() <= 0.0 && picture.dark(10.0, 20.0).unwrap() <= 0.0);
        assert!(picture.dark(10.0, 10.0).unwrap() > 0.0 && picture.dark(30.0, 30.0).unwrap() > 0.0);
    }

    /// A straight line of lead at 1:2.1 is laid straight along its own
    /// slope, a smooth line and not a staircase of the pixels it was traced
    /// from.
    #[test]
    fn a_straight_line_of_lead_is_laid_straight_along_its_slope() {
        // (a line through the middle at 1 across for 2.1 up, on two colours)
        let img = image(200, 200, |x, y| {
            let (fx, fy) = (x as f64 - 100.0, 100.0 - y as f64);
            let d = (fx - fy / 2.1) * 2.1 / (1.0f64 + 2.1 * 2.1).sqrt();
            if d.abs() < 2.5 { [8, 8, 8] } else if d < 0.0 { [40, 90, 200] } else { [220, 190, 60] }
        });
        let palette = palette(&img, 2);
        let tables = Tables::of(&img);
        let c = canvas(50, 50);
        let picture = convert(&tables, Map { origin: [0.0, 200.0], scale: [4.0, 4.0] }, &c, &palette, OPTIONS, None, Threads::ONE);
        // the layer's deepest point along each row of the middle third: on one straight line, of the picture's slope
        let deepest = |y: f64| (0..=400).map(|i| i as f64 / 8.0).min_by(|a, b| picture.dark(*a, y).unwrap().total_cmp(&picture.dark(*b, y).unwrap())).unwrap();
        let (a, b) = (deepest(16.0), deepest(34.0));
        assert!(((b - a) / 18.0 - 1.0 / 2.1).abs() < 0.03, "slope {} across a cell up", (b - a) / 18.0);
        let off = (17..34).map(|y| (deepest(y as f64) - (a + (b - a) * (y as f64 - 16.0) / 18.0)).abs()).fold(0.0, f64::max);
        // (the layer is kept on a lattice of half cells, so its deepest point in a row is found to within a quarter
        // cell either way of the line; a staircase of the pixels traced would stray a cell and more)
        assert!(off < 0.55, "the line strays {off} cells from straight");
    }

    /// Dark specks and short dashes scattered over a pane (its mottle, a
    /// painted stroke) are not lead, and a dark field too thick to be a
    /// line is dark glass, not lead: the pane and the field are each one
    /// piece of glass, with no lead in either.
    #[test]
    fn specks_and_dashes_are_not_lead_and_a_dark_field_is_dark_glass() {
        let img = image(200, 200, |x, y| {
            let field = (x as i64 - 140).pow(2) + (y as i64 - 140).pow(2) < 35 * 35;
            let dash = (x % 37) < 9 && (y % 41) < 2 && x < 100;
            let speck = (x * 7 + y * 13) % 89 < 2;
            if field { [12, 14, 30] } else if dash || speck { [6, 6, 6] } else { [60, 120, 210] }
        });
        let palette = palette(&img, 4);
        let tables = Tables::of(&img);
        let c = canvas(50, 50);
        let picture = convert(&tables, Map { origin: [0.0, 200.0], scale: [4.0, 4.0] }, &c, &palette, OPTIONS, None, Threads::ONE);
        // no lead in the pane's dashes, nor in the middle of the field
        for (x, y) in [(5.0, 45.0), (12.0, 40.0), (20.0, 30.0), (35.0, 15.0)] {
            assert!(picture.dark(x, y).unwrap() > 0.0, "lead at {x}, {y}");
        }
        let field = picture.colour_at(35, 15).unwrap();
        assert!(field != 0 && field != picture.colour_at(5, 45).unwrap(), "the field is {field}");
    }

    /// Small patches of noise in a pane are joined to it: a pane with
    /// specks of another colour is one piece.
    #[test]
    fn specks_are_joined_to_the_piece_round_them() {
        let img = image(120, 120, |x, y| if (x * 7 + y * 13) % 97 == 0 { [230, 230, 230] } else { [40, 80, 200] });
        let palette = palette(&img, 2);
        let tables = Tables::of(&img);
        let c = canvas(30, 30);
        let picture = convert(&tables, Map { origin: [0.0, 120.0], scale: [4.0, 4.0] }, &c, &palette, OPTIONS, None, Threads::ONE);
        assert_eq!(picture.colour.len(), 1, "pieces {:?}", picture.colour);
    }

    /// The same image and window make the same picture with one thread and
    /// with several, and the same palette each time.
    #[test]
    fn a_conversion_is_the_same_with_any_number_of_threads() {
        let img = image(150, 100, |x, y| [(x * 255 / 150) as u8, (y * 255 / 100) as u8, if (x / 15 + y / 15) % 2 == 0 { 30 } else { 220 }]);
        let palette = palette(&img, 8);
        assert_eq!(palette, super::palette(&img, 8));
        let tables = Tables::of(&img);
        let c = canvas(60, 40);
        let one = convert(&tables, Map { origin: [0.0, 100.0], scale: [2.5, 2.5] }, &c, &palette, OPTIONS, None, Threads::ONE);
        let many = convert(&tables, Map { origin: [0.0, 100.0], scale: [2.5, 2.5] }, &c, &palette, OPTIONS, None, Threads::forced(4));
        assert_eq!((one.piece, one.colour, one.ridge), (many.piece, many.colour, many.ridge));
    }

    /// Shapes come back with their outlines: a circle, a teardrop, a
    /// rounded star and a flower head on its stem, each yellow glass led
    /// round in black on blue, are each one piece whose cells are the
    /// shape's, all but a few and those within a cell and a half of its
    /// true outline (the user, 2026-11-23: "careful tracing is needed").
    #[test]
    fn shapes_come_back_as_one_piece_each_with_their_outlines() {
        type Shape = fn(f64, f64) -> bool;
        let shapes: [(&str, Shape); 4] = [
            ("circle", |x, y| x * x + y * y < 15.0 * 15.0),
            ("teardrop", |x, y| x * x + (y + 4.0) * (y + 4.0) < 12.0 * 12.0 || (y > -4.0 && y < 20.0 && x.abs() < 12.0 * (1.0 - (y + 4.0) / 24.0))),
            ("star", |x, y| { let (r, a) = (x.hypot(y), y.atan2(x)); r < 17.0 * (0.72 + 0.28 * (5.0 * a).cos()) }),
            ("flower on a stem", |x, y| x * x + (y - 9.0) * (y - 9.0) < 10.0 * 10.0 || (x.abs() < 2.0 && y > -24.0 && y < 2.0)),
        ];
        for (name, shape) in shapes {
            // (60 cells, 4 pixels a cell; the shape about the middle, in cells, up positive)
            let at = |px: f64, py: f64| shape(px / 4.0 - 30.0, (240.0 - py) / 4.0 - 30.0);
            let img = image(240, 240, |x, y| {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let inside = at(px, py);
                let edge = (0..8).any(|k| { let a = k as f64 * std::f64::consts::FRAC_PI_4; at(px + 3.0 * a.cos(), py + 3.0 * a.sin()) != inside });
                if edge && inside { [8, 8, 8] } else if inside { [240, 200, 40] } else { [40, 80, 200] }
            });
            let palette = palette(&img, 3);
            let tables = Tables::of(&img);
            let c = canvas(60, 60);
            let picture = convert(&tables, Map { origin: [0.0, 240.0], scale: [4.0, 4.0] }, &c, &palette, OPTIONS, None, Threads::ONE);
            let want = |x: usize, y: usize| shape(x as f64 + 0.5 - 30.0, y as f64 + 0.5 - 30.0);
            let piece = picture.piece[30 + 60 * 32];
            let (mut both, mut either, mut far) = (0, 0, 0);
            for y in 0..60 {
                for x in 0..60 {
                    let (got, wanted) = (picture.piece[x + 60 * y] == piece, want(x, y));
                    both += (got && wanted) as usize;
                    either += (got || wanted) as usize;
                    // (a cell given wrongly is within a cell and a half of the outline)
                    if got != wanted {
                        let near = (0..16).any(|k| { let a = k as f64 * std::f64::consts::PI / 8.0; [0.5, 1.0, 1.5].iter().any(|r| shape(x as f64 + 0.5 - 30.0 + r * a.cos(), y as f64 + 0.5 - 30.0 + r * a.sin()) != wanted) });
                        far += (!near) as usize;
                    }
                }
            }
            let iou = both as f64 / either as f64;
            assert!(iou >= 0.85 && far == 0, "{name}: IoU {iou:.2}, {far} cells wrong far from the outline");
        }
    }

    /// Oklab and back gives the colour it was given.
    #[test]
    fn oklab_turns_back_to_the_colour_it_was() {
        for c in [[0u8, 0, 0], [255, 255, 255], [40, 80, 200], [190, 30, 50], [120, 190, 70]] {
            let back = srgb(oklab([c[0] as f32, c[1] as f32, c[2] as f32]));
            assert!((0..3).all(|k| (back[k] as i32 - c[k] as i32).abs() <= 1), "{c:?} came back {back:?}");
        }
    }
}
