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
//!    stone. Where two patches of glass of different colours meet with no
//!    dark line between them, the boundary is lead too, as a glazier
//!    would lead it.
//! 3. **Thinned to centrelines** (Zhang and Suen's thinning), short spurs
//!    pruned.
//! 4. **Same slope.** Each centreline is traced from junction to junction,
//!    simplified (Douglas and Peucker), and each straight run turned to the
//!    nearest slope a brick has ([`SLOPES`]: level, upright, 1:1, 1:2,
//!    1:3, 1:4), so that it is laid as one stretched ramp and not a
//!    staircase. Runs of one slope side by side are one run.
//! 5. **Shapes.** The glass between the leads is pieces: each patch of one
//!    palette colour, specks under the Simplify setting's least joined to
//!    the neighbour nearest in colour, then each piece's mean colour
//!    reduced to the palette.
//!
//! The palette ([`palette`]) is the image's own, by k-means in Oklab, so a
//! picture keeps its colours; the window's colours are set to it.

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
    // (black, and darker than round it: lead in a lit window; or much darker than round it, by depth and by half:
    // grey lead between pale glass in a photograph lit from the front. A mottle of the glass's own is neither.)
    (0..w * h)
        .map(|i| {
            let (depth, black) = (closed[i] - luma[i], image.rgb[3 * i..3 * i + 3].iter().all(|c| *c < 72));
            (black && depth >= LEAD_DEPTH / 2) || (depth >= LEAD_DEPTH && 5 * luma[i] <= 3 * closed[i])
        })
        .collect()
}

/// How much of a half cell must be dark for it to be lead: a third, so
/// that a line of lead a third as wide as a half cell is still found.
const DARK_SHARE: f32 = 0.33;

/// How many half cells across a dark patch must be, at the least, to be a
/// dark field of stone and not a line of lead: 6, three cells, wider than
/// any lead.
const THICK: u32 = 3;

/// The slopes a straight run of lead is turned to (as across and up):
/// level, upright, 1:1, and 1:2, 1:3 and 1:4 each way, the slopes of the
/// game's ramps stretched along their run.
pub const SLOPES: [(f64, f64); 16] = [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, -1.0), (2.0, 1.0), (2.0, -1.0), (1.0, 2.0), (1.0, -2.0), (3.0, 1.0), (3.0, -1.0), (1.0, 3.0), (1.0, -3.0), (4.0, 1.0), (4.0, -1.0), (1.0, 4.0), (1.0, -4.0)];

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
}

/// One half cell of a window read from its image: how much of it is lead,
/// and its glass's mean colour in Oklab (`None` where it is all lead).
#[derive(Clone, Copy, Debug)]
struct Sample {
    dark: f32,
    lab: Option<[f32; 3]>,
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
        let mask = if lead { lead_pixels(image) } else { vec![false; w * h] };
        let stride = w + 1;
        let mut colour = [vec![0u32; stride * (h + 1)], vec![0u32; stride * (h + 1)], vec![0u32; stride * (h + 1)]];
        let mut dark = vec![0u32; stride * (h + 1)];
        for y in 0..h {
            let mut row = [0u32; 4];
            for x in 0..w {
                let p = image.at(x, y);
                let is_dark = mask[x + w * y];
                if is_dark {
                    row[3] += 1;
                } else {
                    for c in 0..3 {
                        row[c] += p[c] as u32;
                    }
                }
                let i = (x + 1) + stride * (y + 1);
                for c in 0..3 {
                    colour[c][i] = colour[c][i - stride] + row[c];
                }
                dark[i] = dark[i - stride] + row[3];
            }
        }
        Tables { w, h, colour, dark }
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
        Sample { dark: dark as f32 / all as f32, lab }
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

/// The image's own glass colours, `count` of them: k-means in Oklab over
/// its pixels that are not lead (a sample of at most about 40,000, every
/// so many rows and columns), started by k-means++ from a fixed seed, so
/// that the same image always gives the same palette. In order of
/// lightness, darkest first, for the panel to list them alike each time.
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
    // k-means++: each next centre drawn with odds by its squared distance to the nearest so far
    let mut centres = vec![points[(mix(0x9a1e, points.len() as u64) % points.len() as u64) as usize]];
    let mut near: Vec<f32> = points.iter().map(|p| distance(*p, centres[0])).collect();
    while centres.len() < count {
        let total: f64 = near.iter().map(|d| *d as f64).sum();
        if total <= 0.0 {
            break;
        }
        let mut at = (mix(0x9a1e, centres.len() as u64 + 1) % 1_000_000) as f64 / 1_000_000.0 * total;
        let mut chosen = points.len() - 1;
        for (i, d) in near.iter().enumerate() {
            at -= *d as f64;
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
    for _ in 0..12 {
        let mut sums = vec![[0f64; 4]; centres.len()];
        for p in &points {
            let k = nearest(&centres, *p);
            for c in 0..3 {
                sums[k][c] += p[c] as f64;
            }
            sums[k][3] += 1.0;
        }
        for (k, s) in sums.iter().enumerate() {
            if s[3] > 0.0 {
                centres[k] = [(s[0] / s[3]) as f32, (s[1] / s[3]) as f32, (s[2] / s[3]) as f32];
            }
        }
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
pub fn convert(tables: &Tables, map: Map, canvas: &Canvas, palette: &[[u8; 3]], options: Options, threads: Threads) -> Picture {
    let (w, h) = (canvas.w, canvas.h);
    let (gw, gh) = (2 * w, 2 * h);
    let n = gw * gh;
    let lab_palette: Vec<[f32; 3]> = palette.iter().map(|c| oklab([c[0] as f32, c[1] as f32, c[2] as f32])).collect();
    let inside_sample = |i: usize, j: usize| canvas.inside[i / 2 + w * (j / 2)];
    // 1. the half cells read from the image
    let samples: Vec<Option<Sample>> = threads
        .map(gh, 64, |j| {
            (0..gw)
                .map(|i| {
                    inside_sample(i, j).then(|| {
                        let (x0, y0) = (i as f64 / 2.0, j as f64 / 2.0);
                        let (x1, y1) = (x0 + 0.5, y0 + 0.5);
                        tables.sample(map.origin[0] + x0 * map.scale[0], map.origin[1] - y1 * map.scale[1], map.origin[0] + x1 * map.scale[0], map.origin[1] - y0 * map.scale[1])
                    })
                })
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
    // 2. lead, and dark fields (stone) where the dark is thick
    let dark: Vec<bool> = samples.iter().map(|s| s.is_some_and(|s| s.dark >= DARK_SHARE || s.lab.is_none())).collect();
    let depth = chamfer(gw, gh, &dark);
    let mut stone = vec![false; n];
    for k in (0..n).filter(|&k| depth[k] >= THICK) {
        // (the whole of a thick patch's core, and the half cells round it within its depth)
        let (i, j) = ((k % gw) as i64, (k / gw) as i64);
        let r = depth[k] as i64 - 1;
        for dj in -r..=r {
            for di in -r..=r {
                let (x, y) = (i + di, j + dj);
                if x >= 0 && y >= 0 && x < gw as i64 && y < gh as i64 && dark[(x + gw as i64 * y) as usize] {
                    stone[(x + gw as i64 * y) as usize] = true;
                }
            }
        }
    }
    // 3. the image's lead: thinned to its middle, spurs pruned, gaps closed, traced and turned to the bricks' slopes
    let mut line: Vec<bool> = (0..n).map(|k| dark[k] && !stone[k]).collect();
    thin(gw, gh, &mut line);
    prune(gw, gh, &mut line, 3);
    drop_scraps(gw, gh, &mut line, 6);
    close_gaps(gw, gh, &mut line, 5);
    let mut segments: Vec<([f64; 2], [f64; 2])> = trace(gw, gh, &line).into_iter().flat_map(|chain| snap(&simplify(&chain, options.tolerance))).collect();
    // 4. the regions between the lead: the half cells the straightened lead does not pass through, side to side
    let mut wall = stone.clone();
    for (a, b) in &segments {
        cover(gw, gh, *a, *b, &mut wall);
    }
    let open: Vec<Option<u32>> = (0..n).map(|k| (samples[k].is_some() && !wall[k]).then_some(0)).collect();
    let region = patches(gw, gh, &open);
    // 5. each region's colour patches, small ones joined to the patch beside them nearest in colour (in the same
    // region: two regions never touch side to side); a patch kept apart only where it is large
    let quantised: Vec<Option<u32>> = (0..n).map(|k| region[k].and(samples[k]).and_then(|s| s.lab).map(|lab| nearest(&lab_palette, lab) as u32)).collect();
    let keyed: Vec<Option<u32>> = (0..n).map(|k| Some(region[k]? * lab_palette.len() as u32 + quantised[k].unwrap_or(0))).collect();
    let mut piece = patches(gw, gh, &keyed);
    let mut means = region_means(&piece, &samples, &dark, gw);
    let least = (4.0 * options.least).round().max(1.0) as u32;
    join_specks(gw, gh, &mut piece, &mut means, least * SPLIT);
    // (each piece the palette colour most of its glass is: the mean of a piece of mottled glass, blue, green and violet
    // painted together, is a grey that none of it is, where the colour most of it is reads as the piece)
    let mut votes = vec![0u32; means.len() * lab_palette.len()];
    for k in 0..n {
        if let (Some(p), Some(q)) = (piece[k], quantised[k].filter(|_| !dark[k])) {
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
    // 6. lead between two pieces of one region that differ in colour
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
    thin(gw, gh, &mut split);
    segments.extend(trace(gw, gh, &split).into_iter().flat_map(|chain| snap(&simplify(&chain, options.tolerance))));
    // 7. each cell's piece: the piece most of its four half cells are in; a cell all lead takes the nearest
    let mut key: Vec<Option<u64>> = vec![None; w * h];
    for y in 0..h {
        for x in 0..w {
            let c = x + w * y;
            if !canvas.inside[c] {
                continue;
            }
            let mut votes: Vec<(u32, u32)> = Vec::with_capacity(4);
            let mut stones = 0;
            for (i, j) in [(2 * x, 2 * y), (2 * x + 1, 2 * y), (2 * x, 2 * y + 1), (2 * x + 1, 2 * y + 1)] {
                let k = i + gw * j;
                stones += stone[k] as u32;
                if let Some(r) = piece[k] {
                    match votes.iter_mut().find(|v| v.0 == r) {
                        Some(v) => v.1 += 1,
                        None => votes.push((r, 1)),
                    }
                }
            }
            if stones >= 2 {
                key[c] = Some(u64::MAX - 1);
            } else if let Some(best) = votes.iter().max_by_key(|v| (v.1, std::cmp::Reverse(v.0))) {
                key[c] = Some(best.0 as u64);
            }
        }
    }
    // (a cell all lead takes the piece of the nearest cell of glass, laid under the lead as a glazier lays it)
    spread(w, h, &mut key, &canvas.inside);
    let mut picture = Picture::of(w, h, &key, |k| if k == u64::MAX - 1 { 0 } else { piece_colour.get(k as usize).copied().unwrap_or(0) });
    // 8. the lead's layer: how far each half-cell lattice point is outside the lead (negative inside)
    picture.ridge = Some(ridge(w, h, &segments, &stone, options.lead, threads));
    picture
}

/// How many times the least piece a patch of one colour must be to be
/// cut from the rest of its region with lead of its own: four, so that
/// shading painted across a piece stays one piece and only a region of two
/// large colours, whose lead the image showed too faintly, is cut.
const SPLIT: u32 = 4;

/// Mark on a `gw` by `gh` grid of half cells every one the segment from
/// `a` to `b` (in cells) passes through, stepping side to side, so that
/// the marks part what lies either side (Amanatides and Woo's traversal).
fn cover(gw: usize, gh: usize, a: [f64; 2], b: [f64; 2], set: &mut [bool]) {
    let (ax, ay, bx, by) = (2.0 * a[0], 2.0 * a[1], 2.0 * b[0], 2.0 * b[1]);
    let (mut i, mut j) = (ax.floor() as i64, ay.floor() as i64);
    let (ei, ej) = (bx.floor() as i64, by.floor() as i64);
    let (dx, dy) = (bx - ax, by - ay);
    let (si, sj) = (dx.signum() as i64, dy.signum() as i64);
    let next = |p: f64, s: i64| if s > 0 { p.floor() + 1.0 } else { p.floor() };
    let mut tx = if dx != 0.0 { (next(ax, si) - ax) / dx } else { f64::INFINITY };
    let mut ty = if dy != 0.0 { (next(ay, sj) - ay) / dy } else { f64::INFINITY };
    let (stepx, stepy) = (if dx != 0.0 { (1.0 / dx).abs() } else { f64::INFINITY }, if dy != 0.0 { (1.0 / dy).abs() } else { f64::INFINITY });
    for _ in 0..(4 * (gw + gh)) {
        if i >= 0 && j >= 0 && (i as usize) < gw && (j as usize) < gh {
            set[i as usize + gw * j as usize] = true;
        }
        if i == ei && j == ej {
            break;
        }
        if tx < ty {
            tx += stepx;
            i += si;
        } else {
            ty += stepy;
            j += sj;
        }
    }
}

/// Take away each piece of a thinned `set` of fewer than `least` half
/// cells, joined corner or side: a scrap of line that stops in the glass
/// at both ends is the glass's own mottle or a painted stroke, not lead
/// round a piece.
fn drop_scraps(gw: usize, gh: usize, set: &mut [bool], least: usize) {
    let mut seen = vec![false; gw * gh];
    for start in 0..gw * gh {
        if !set[start] || seen[start] {
            continue;
        }
        let mut part = vec![start];
        seen[start] = true;
        let mut at = 0;
        while at < part.len() {
            let k = part[at];
            at += 1;
            for (x, y) in neighbours(set, gw, gh, k % gw, k / gw) {
                let q = x + gw * y;
                if !seen[q] {
                    seen[q] = true;
                    part.push(q);
                }
            }
        }
        if part.len() < least {
            for k in part {
                set[k] = false;
            }
        }
    }
}

/// Close each gap at a free end of a thinned `set` of lead: from an end,
/// along the line's last direction, up to `reach` half cells; where that
/// meets another line, the gap between is lead. A line of lead in a
/// picture is broken where it passes a light piece of glass painted over
/// it, and a piece read through the gap would join its neighbour.
fn close_gaps(gw: usize, gh: usize, set: &mut [bool], reach: usize) {
    let ends: Vec<usize> = (0..gw * gh).filter(|&k| set[k] && neighbours(set, gw, gh, k % gw, k / gw).len() == 1).collect();
    for end in ends {
        // (the line's last few half cells, to see its direction and not meet itself)
        let mut back = vec![end];
        while back.len() < 5 {
            let at = *back.last().unwrap_or(&end);
            let next: Vec<usize> = neighbours(set, gw, gh, at % gw, at / gw).into_iter().map(|(x, y)| x + gw * y).filter(|k| !back.contains(k)).collect();
            if next.len() != 1 {
                break;
            }
            back.push(next[0]);
        }
        if back.len() < 3 {
            continue;
        }
        let (e, b) = (middle(end, gw), middle(*back.last().unwrap_or(&end), gw));
        let len = ((e[0] - b[0]).powi(2) + (e[1] - b[1]).powi(2)).sqrt().max(1e-9);
        let d = [(e[0] - b[0]) / len, (e[1] - b[1]) / len];
        let mut path = Vec::new();
        for step in 1..=(2 * reach) {
            let p = [e[0] + d[0] * step as f64 / 4.0, e[1] + d[1] * step as f64 / 4.0];
            let (i, j) = ((2.0 * p[0]).floor() as i64, (2.0 * p[1]).floor() as i64);
            if i < 0 || j < 0 || i >= gw as i64 || j >= gh as i64 {
                break;
            }
            let k = i as usize + gw * j as usize;
            if back.contains(&k) || path.contains(&k) {
                continue;
            }
            // (a half cell beside the line's own end is not another line)
            let touches_own = back.iter().any(|&o| ((o % gw) as i64 - i).abs() <= 1 && ((o / gw) as i64 - j).abs() <= 1);
            if set[k] && !touches_own {
                for q in path {
                    set[q] = true;
                }
                break;
            }
            path.push(k);
        }
    }
}

/// The eight half cells round `(i, j)` that are on a `gw` by `gh` grid.
fn around8(i: usize, j: usize, gw: usize, gh: usize) -> impl Iterator<Item = (usize, usize)> {
    (-1i64..=1).flat_map(move |dj| (-1i64..=1).map(move |di| (di, dj))).filter(|d| *d != (0, 0)).map(move |(di, dj)| (i as i64 + di, j as i64 + dj)).filter(move |(x, y)| *x >= 0 && *y >= 0 && *x < gw as i64 && *y < gh as i64).map(|(x, y)| (x as usize, y as usize))
}

/// How deep each set place of `set` is in it: 1 at its edge (beside a
/// place not set, or the grid's edge), counting in steps of eight
/// neighbours; 0 where not set. Two passes, as a chamfer distance is.
fn chamfer(gw: usize, gh: usize, set: &[bool]) -> Vec<u32> {
    let mut d: Vec<u32> = set.iter().map(|s| if *s { u32::MAX / 2 } else { 0 }).collect();
    let at = |d: &Vec<u32>, x: i64, y: i64| if x < 0 || y < 0 || x >= gw as i64 || y >= gh as i64 { 0 } else { d[(x + gw as i64 * y) as usize] };
    for y in 0..gh as i64 {
        for x in 0..gw as i64 {
            let k = (x + gw as i64 * y) as usize;
            if set[k] {
                let m = at(&d, x - 1, y).min(at(&d, x, y - 1)).min(at(&d, x - 1, y - 1)).min(at(&d, x + 1, y - 1));
                d[k] = d[k].min(m + 1);
            }
        }
    }
    for y in (0..gh as i64).rev() {
        for x in (0..gw as i64).rev() {
            let k = (x + gw as i64 * y) as usize;
            if set[k] {
                let m = at(&d, x + 1, y).min(at(&d, x, y + 1)).min(at(&d, x + 1, y + 1)).min(at(&d, x - 1, y + 1));
                d[k] = d[k].min(m + 1);
            }
        }
    }
    d
}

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
fn region_means(region: &[Option<u32>], samples: &[Option<Sample>], dark: &[bool], gw: usize) -> Vec<(f64, f64, f64, f64)> {
    let count = region.iter().flatten().map(|r| *r as usize + 1).max().unwrap_or(0);
    let mut means = vec![(0.0, 0.0, 0.0, 0.0); count];
    let _ = gw;
    for (k, r) in region.iter().enumerate() {
        let (Some(r), Some(Some(lab))) = (r, samples[k].map(|s| s.lab)) else { continue };
        if dark[k] {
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
fn join_specks(gw: usize, gh: usize, region: &mut [Option<u32>], means: &mut [(f64, f64, f64, f64)], least: u32) {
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

/// Thin `set` to lines a half cell wide down its middle: Zhang and Suen's
/// thinning (Communications of the ACM 27(3), 1984), two sub-passes a
/// round until nothing changes.
fn thin(gw: usize, gh: usize, set: &mut [bool]) {
    let get = |s: &[bool], x: i64, y: i64| x >= 0 && y >= 0 && x < gw as i64 && y < gh as i64 && s[(x + gw as i64 * y) as usize];
    loop {
        let mut changed = false;
        for pass in 0..2 {
            let mut gone = Vec::new();
            for y in 0..gh as i64 {
                for x in 0..gw as i64 {
                    if !set[(x + gw as i64 * y) as usize] {
                        continue;
                    }
                    // P2 to P9, clockwise from above
                    let p = [get(set, x, y - 1), get(set, x + 1, y - 1), get(set, x + 1, y), get(set, x + 1, y + 1), get(set, x, y + 1), get(set, x - 1, y + 1), get(set, x - 1, y), get(set, x - 1, y - 1)];
                    let b = p.iter().filter(|v| **v).count();
                    let a = (0..8).filter(|&k| !p[k] && p[(k + 1) % 8]).count();
                    let (c, d) = if pass == 0 { (p[0] && p[2] && p[4], p[2] && p[4] && p[6]) } else { (p[0] && p[2] && p[6], p[0] && p[4] && p[6]) };
                    if (2..=6).contains(&b) && a == 1 && !c && !d {
                        gone.push((x + gw as i64 * y) as usize);
                    }
                }
            }
            for k in &gone {
                set[*k] = false;
            }
            changed |= !gone.is_empty();
        }
        if !changed {
            break;
        }
    }
}

/// The set places of `set` beside `(i, j)`, of its eight.
fn neighbours(set: &[bool], gw: usize, gh: usize, i: usize, j: usize) -> Vec<(usize, usize)> {
    around8(i, j, gw, gh).filter(|(x, y)| set[x + gw * y]).collect()
}

/// Take away each spur of a thinned `set` shorter than `shortest` half
/// cells: a line from a free end to a junction, which the thinning leaves
/// where a line had a bump.
fn prune(gw: usize, gh: usize, set: &mut [bool], shortest: usize) {
    for start in 0..gw * gh {
        if !set[start] || neighbours(set, gw, gh, start % gw, start / gw).len() != 1 {
            continue;
        }
        let mut path = vec![start];
        let mut at = start;
        loop {
            let next: Vec<usize> = neighbours(set, gw, gh, at % gw, at / gw).into_iter().map(|(x, y)| x + gw * y).filter(|k| !path.contains(k)).collect();
            if next.len() != 1 || path.len() > shortest {
                // (a junction reached: the spur is the path before it; a free end at both ends is a short line, kept)
                if next.len() > 1 && path.len() <= shortest {
                    for k in &path {
                        set[*k] = false;
                    }
                }
                break;
            }
            at = next[0];
            if neighbours(set, gw, gh, at % gw, at / gw).len() > 2 {
                if path.len() <= shortest {
                    for k in &path {
                        set[*k] = false;
                    }
                }
                break;
            }
            path.push(at);
        }
    }
}

/// The middle of half cell `k` of a `gw`-wide grid, in cells.
fn middle(k: usize, gw: usize) -> [f64; 2] {
    [((k % gw) as f64 + 0.5) / 2.0, ((k / gw) as f64 + 0.5) / 2.0]
}

/// The lines of a thinned `set` as chains of points (in cells), each from
/// a free end or a junction to the next, and each closed loop once.
fn trace(gw: usize, gh: usize, set: &[bool]) -> Vec<Vec<[f64; 2]>> {
    let degree = |k: usize| neighbours(set, gw, gh, k % gw, k / gw).len();
    let node = |k: usize| degree(k) != 2;
    let mut seen = vec![false; gw * gh];
    let mut chains = Vec::new();
    let walk = |from: usize, first: usize, seen: &mut Vec<bool>| -> Vec<[f64; 2]> {
        let mut chain = vec![middle(from, gw), middle(first, gw)];
        let (mut prev, mut at) = (from, first);
        while !node(at) {
            seen[at] = true;
            let next = neighbours(set, gw, gh, at % gw, at / gw).into_iter().map(|(x, y)| x + gw * y).find(|k| *k != prev && (!seen[*k] || node(*k) || *k == from));
            let Some(next) = next else { break };
            chain.push(middle(next, gw));
            if next == from || seen[next] && !node(next) {
                break;
            }
            (prev, at) = (at, next);
        }
        chain
    };
    for k in (0..gw * gh).filter(|&k| set[k] && node(k)) {
        if degree(k) == 0 {
            // (a lone half cell: a dot of lead)
            let m = middle(k, gw);
            chains.push(vec![m, m]);
            continue;
        }
        for (x, y) in neighbours(set, gw, gh, k % gw, k / gw) {
            let q = x + gw * y;
            if node(q) {
                if k < q {
                    chains.push(vec![middle(k, gw), middle(q, gw)]);
                }
            } else if !seen[q] {
                chains.push(walk(k, q, &mut seen));
            }
        }
    }
    // (closed loops with no junction on them)
    for k in 0..gw * gh {
        if set[k] && !seen[k] && !node(k) {
            let first = neighbours(set, gw, gh, k % gw, k / gw)[0];
            seen[k] = true;
            chains.push(walk(k, first.0 + gw * first.1, &mut seen));
        }
    }
    chains
}

/// A chain of points simplified to the fewest straight runs within
/// `tolerance` of it (Douglas and Peucker, 1973).
fn simplify(chain: &[[f64; 2]], tolerance: f64) -> Vec<[f64; 2]> {
    if chain.len() <= 2 {
        return chain.to_vec();
    }
    let mut keep = vec![false; chain.len()];
    keep[0] = true;
    keep[chain.len() - 1] = true;
    let mut stack = vec![(0, chain.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (mut far, mut at) = (0.0, a);
        for k in a + 1..b {
            let d = to_segment(chain[k], chain[a], chain[b]);
            if d > far {
                (far, at) = (d, k);
            }
        }
        if far > tolerance {
            keep[at] = true;
            stack.push((a, at));
            stack.push((at, b));
        }
    }
    chain.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// How far `p` is from the segment `a` to `b`.
fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}

/// Which of [`SLOPES`] a run from `a` to `b` is nearest, as a direction of
/// length one.
fn slope_of(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(1e-9);
    let (ux, uy) = (dx / len, dy / len);
    let best = SLOPES.iter().map(|(sx, sy)| { let l = (sx * sx + sy * sy).sqrt(); [sx / l, sy / l] }).max_by(|p, q| (p[0] * ux + p[1] * uy).abs().total_cmp(&(q[0] * ux + q[1] * uy).abs())).unwrap_or([1.0, 0.0]);
    best
}

/// A simplified chain's runs turned to the bricks' slopes, as segments:
/// runs side by side of one slope made one; each run a line of its slope
/// through its middle; a corner where two runs' lines meet (or, where they
/// would meet far off, the chain's own corner, joined to each); the chain's
/// two ends kept where they were, joined to its first and last line by a
/// short piece, so that a line still meets the lines it met.
fn snap(points: &[[f64; 2]]) -> Vec<([f64; 2], [f64; 2])> {
    if points.len() < 2 {
        return Vec::new();
    }
    if points.len() == 2 && points[0] == points[1] {
        return vec![(points[0], points[1])];
    }
    // runs of one slope side by side, made one
    let mut runs: Vec<([f64; 2], [f64; 2], [f64; 2])> = Vec::new();
    for pair in points.windows(2) {
        let s = slope_of(pair[0], pair[1]);
        match runs.last_mut() {
            Some(last) if last.2 == s => last.1 = pair[1],
            _ => runs.push((pair[0], pair[1], s)),
        }
    }
    // each run's line: through its middle, along its slope
    let lines: Vec<([f64; 2], [f64; 2])> = runs.iter().map(|(a, b, s)| ([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], *s)).collect();
    let project = |p: [f64; 2], (m, s): ([f64; 2], [f64; 2])| {
        let t = (p[0] - m[0]) * s[0] + (p[1] - m[1]) * s[1];
        [m[0] + t * s[0], m[1] + t * s[1]]
    };
    let mut out = Vec::new();
    let first = project(runs[0].0, lines[0]);
    if (first[0] - runs[0].0[0]).hypot(first[1] - runs[0].0[1]) > 0.05 {
        out.push((runs[0].0, first));
    }
    let mut at = first;
    for k in 0..runs.len() {
        let end = if k + 1 < runs.len() {
            let (m1, s1) = lines[k];
            let (m2, s2) = lines[k + 1];
            let cross = s1[0] * s2[1] - s1[1] * s2[0];
            let corner = runs[k].1;
            let meet = (cross.abs() > 1e-9).then(|| { let t = ((m2[0] - m1[0]) * s2[1] - (m2[1] - m1[1]) * s2[0]) / cross; [m1[0] + t * s1[0], m1[1] + t * s1[1]] });
            match meet.filter(|p| (p[0] - corner[0]).hypot(p[1] - corner[1]) < 1.5) {
                Some(p) => p,
                None => {
                    // (lines that meet far off: each to the chain's corner)
                    let here = project(corner, lines[k]);
                    out.push((at, here));
                    out.push((here, corner));
                    let next = project(corner, lines[k + 1]);
                    out.push((corner, next));
                    at = next;
                    continue;
                }
            }
        } else {
            project(runs[k].1, lines[k])
        };
        out.push((at, end));
        at = end;
    }
    let last = runs[runs.len() - 1].1;
    if (at[0] - last[0]).hypot(at[1] - last[1]) > 0.05 {
        out.push((at, last));
    }
    out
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

/// The lead's own layer of a `w` by `h` picture (see [`Picture::ridge`]):
/// at each point of the half-cell lattice, its distance from the nearest
/// segment less half the lead's width, and inside a dark field (`stone`,
/// by half cell) at most -0.5. Segments are kept in buckets of 4 cells so
/// that each point looks at those near it alone; past `REACH` cells from
/// any the value is the same, which is all the layer's fitting reads.
fn ridge(w: usize, h: usize, segments: &[([f64; 2], [f64; 2])], stone: &[bool], lead: f64, threads: Threads) -> Vec<f32> {
    const BUCKET: f64 = 4.0;
    let reach = lead / 2.0 + 2.0;
    let (bw, bh) = ((w as f64 / BUCKET).ceil() as usize + 1, (h as f64 / BUCKET).ceil() as usize + 1);
    let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); bw * bh];
    for (k, (a, b)) in segments.iter().enumerate() {
        let lo = [(a[0].min(b[0]) - reach).max(0.0), (a[1].min(b[1]) - reach).max(0.0)];
        let hi = [a[0].max(b[0]) + reach, a[1].max(b[1]) + reach];
        for by in (lo[1] / BUCKET) as usize..=((hi[1] / BUCKET) as usize).min(bh - 1) {
            for bx in (lo[0] / BUCKET) as usize..=((hi[0] / BUCKET) as usize).min(bw - 1) {
                buckets[bx + bw * by].push(k as u32);
            }
        }
    }
    let (fw, fh) = (2 * w + 1, 2 * h + 1);
    let gw = 2 * w;
    threads
        .map(fh, 32, |j| {
            (0..fw)
                .map(|i| {
                    let p = [i as f64 / 2.0, j as f64 / 2.0];
                    let bucket = &buckets[((p[0] / BUCKET) as usize).min(bw - 1) + bw * ((p[1] / BUCKET) as usize).min(bh - 1)];
                    let near = bucket.iter().map(|&k| to_segment(p, segments[k as usize].0, segments[k as usize].1)).fold(reach, f64::min);
                    let mut v = near - lead / 2.0;
                    // (a lattice point between four half cells of a dark field is inside it)
                    let around = [(i.wrapping_sub(1), j.wrapping_sub(1)), (i, j.wrapping_sub(1)), (i.wrapping_sub(1), j), (i, j)];
                    let dark = around.iter().filter(|(x, y)| *x < gw && *y < 2 * h && stone[x + gw * y]).count();
                    if dark >= 3 {
                        v = v.min(-0.5);
                    }
                    v as f32
                })
                .collect::<Vec<f32>>()
        })
        .into_iter()
        .flatten()
        .collect()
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
        Canvas { w, h, inside: vec![true; w * h], outline: Outline::Square, size: w.min(h) as i32 }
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
        let picture = convert(&tables, Map { origin: [0.0, 160.0], scale: [4.0, 4.0] }, &c, &palette, OPTIONS, Threads::ONE);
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

    /// A lead line at a slope of 1:2 is laid along that slope exactly: the
    /// layer's zero line is straight, at one cell across for each two up,
    /// and not a staircase; a line a little off it is turned to it.
    #[test]
    fn a_line_of_lead_near_one_to_two_is_turned_to_one_to_two() {
        // (a line through the middle at 1 across for 2.1 up, on two colours)
        let img = image(200, 200, |x, y| {
            let (fx, fy) = (x as f64 - 100.0, 100.0 - y as f64);
            let d = (fx - fy / 2.1) * 2.1 / (1.0f64 + 2.1 * 2.1).sqrt();
            if d.abs() < 2.5 { [8, 8, 8] } else if d < 0.0 { [40, 90, 200] } else { [220, 190, 60] }
        });
        let palette = palette(&img, 2);
        let tables = Tables::of(&img);
        let c = canvas(50, 50);
        let picture = convert(&tables, Map { origin: [0.0, 200.0], scale: [4.0, 4.0] }, &c, &palette, OPTIONS, Threads::ONE);
        // the layer's deepest point along each row of the middle third: one cell across for each two up
        let deepest = |y: f64| (0..=100).map(|i| i as f64 / 2.0).min_by(|a, b| picture.dark(*a, y).unwrap().total_cmp(&picture.dark(*b, y).unwrap())).unwrap();
        let (a, b) = (deepest(16.0), deepest(34.0));
        assert!(((b - a) / 18.0 - 0.5).abs() < 0.03, "slope {} across a cell up", (b - a) / 18.0);
    }

    /// Small patches of noise in a pane are joined to it: a pane with
    /// specks of another colour is one piece.
    #[test]
    fn specks_are_joined_to_the_piece_round_them() {
        let img = image(120, 120, |x, y| if (x * 7 + y * 13) % 97 == 0 { [230, 230, 230] } else { [40, 80, 200] });
        let palette = palette(&img, 2);
        let tables = Tables::of(&img);
        let c = canvas(30, 30);
        let picture = convert(&tables, Map { origin: [0.0, 120.0], scale: [4.0, 4.0] }, &c, &palette, OPTIONS, Threads::ONE);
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
        let one = convert(&tables, Map { origin: [0.0, 100.0], scale: [2.5, 2.5] }, &c, &palette, OPTIONS, Threads::ONE);
        let many = convert(&tables, Map { origin: [0.0, 100.0], scale: [2.5, 2.5] }, &c, &palette, OPTIONS, Threads::forced(4));
        assert_eq!((one.piece, one.colour, one.ridge), (many.piece, many.colour, many.ridge));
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
