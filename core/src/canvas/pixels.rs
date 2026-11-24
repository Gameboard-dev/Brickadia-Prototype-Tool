//! A picture as cells of glass: the converter from a picture (a generated
//! one or a file) to the colours of a window's face.
//!
//! The user's direction (2026-11-23), after three rounds of tracing lead
//! lines that stayed jagged and lost shapes: "The picture is itself a high
//! fidelity bitmap. Each pixel can be seen as a square (a cube), resulting
//! in the maximum faithfulness to the original image", and "Run conversion
//! of the original bitmap into cubes, find cubes (pixels) which have
//! similar 'colour' within a sensitivity, and merge them into
//! ramps/rectangles." So there is no tracing, no palette and no lead of
//! its own here:
//!
//! 1. **Cells.** The picture covers the face, centred (`picture::place`),
//!    and each cell takes the mean colour of the pixels it covers, each
//!    pixel weighted by how much of it the cell covers ([`cells`]). The mean
//!    is taken in linear light, as light adds, and not of the sRGB bytes: a
//!    cell half black and half white is the grey of half the light (188),
//!    where the mean of the bytes (128) is much darker than the eye sees
//!    the two from afar. <https://en.wikipedia.org/wiki/SRGB#Transfer_function_(%22gamma%22)>
//! 2. **Pieces.** Neighbouring cells whose colours are close are joined into
//!    one piece of one colour, the area-weighted mean of its cells
//!    ([`regions`]). How close is the Detail setting: at its top
//!    nothing is joined and every cell keeps its own colour (the user: "the
//!    highest detail level (sensitivity) should basically be the maximum
//!    fidelity representation of the colours and contours in the input
//!    image"); each step down joins colours a hundredth further apart in
//!    Oklab. A piece is joined only while every cell in it stays within
//!    that distance of the piece's colour, so a long gradient is not
//!    joined into one mean that none of its cells is (no "colours eaten
//!    away").
//! 3. **Dark lines** are dark cells, as the picture has them: the lead of a
//!    picture of a window is in the picture.
//!
//! Where the source shows a slope that the cells draw as a staircase, the
//! window lays it as stretched ramps ([`super::slants`]).
//!
//! Distances are in Oklab (Björn Ottosson's,
//! <https://bottosson.github.io/posts/oklab/>), where a step means about
//! the same to the eye in every colour: in sRGB a dark blue and a black
//! are near and two greens far. A difference of 0.02 is about the least
//! the eye tells apart side by side.

use crate::glass::stained::Canvas;
use crate::par::Threads;
use std::sync::OnceLock;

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

    /// The image in linear light, a pixel a time, rows from the top.
    pub fn linear(&self) -> Vec<[f32; 3]> {
        self.rgb.chunks_exact(3).map(|p| [linear(p[0]), linear(p[1]), linear(p[2])]).collect()
    }

    /// The image shrunk to at most `most` pixels along its longer side,
    /// each new pixel the mean of the old ones it covers, in linear light
    /// (see [`area_mean`]); a smaller image is kept as it is.
    ///
    /// Shared out over `threads` by rows, each new pixel worked out alone,
    /// so it is the same on any number: a photograph of 3000 by 3000 took
    /// 180 ms on one thread, the window held still the while.
    pub fn shrunk(&self, most: usize, threads: Threads) -> Image {
        let long = self.w.max(self.h);
        if long <= most || self.w == 0 || self.h == 0 {
            return self.clone();
        }
        let (w, h) = (((self.w * most) as f64 / long as f64).round().max(1.0) as usize, ((self.h * most) as f64 / long as f64).round().max(1.0) as usize);
        // (a pixel in linear light is a lookup, about a nanosecond: 200,000 to a thread at the least)
        let lin: Vec<[f32; 3]> = threads.map_ranges(self.w * self.h, 200_000, |r| self.rgb[3 * r.start..3 * r.end].chunks_exact(3).map(|p| [linear(p[0]), linear(p[1]), linear(p[2])]).collect::<Vec<_>>()).concat();
        let (sx, sy) = (self.w as f64 / w as f64, self.h as f64 / h as f64);
        // (a row of new pixels, each the mean of a few dozen old ones: about a tenth of a millisecond)
        let rgb = threads
            .map_ranges(h, 8, |rows| {
                let mut rgb = Vec::with_capacity(3 * w * rows.len());
                for y in rows {
                    for x in 0..w {
                        let c = area_mean(&lin, self.w, self.h, [x as f64 * sx, y as f64 * sy], [(x + 1) as f64 * sx, (y + 1) as f64 * sy]);
                        rgb.extend(c.map(encode));
                    }
                }
                rgb
            })
            .concat();
        Image { w, h, rgb }
    }
}

/// sRGB's byte `v` in linear light, 0 to 1 (the sRGB transfer function,
/// IEC 61966-2-1), by a table of the 256.
pub fn linear(v: u8) -> f32 {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let v = i as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        })
    })[v as usize]
}

/// The reverse of [`linear`]: a linear light 0 to 1 as sRGB's byte.
pub fn encode(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let e = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (e * 255.0).round() as u8
}

/// A colour in linear light in Oklab.
pub fn oklab(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c;
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).max(0.0).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).max(0.0).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).max(0.0).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

/// The reverse of [`oklab`]: an Oklab colour in linear light.
pub fn light(lab: [f32; 3]) -> [f32; 3] {
    let l = (lab[0] + 0.396_337_78 * lab[1] + 0.215_803_76 * lab[2]).powi(3);
    let m = (lab[0] - 0.105_561_346 * lab[1] - 0.063_854_17 * lab[2]).powi(3);
    let s = (lab[0] - 0.089_484_18 * lab[1] - 1.291_485_5 * lab[2]).powi(3);
    [4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s, -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s].map(|v| v.clamp(0.0, 1.0))
}

/// The picture `lin` (`w` by `h`, linear light) at the place `p` (pixels
/// from the top left): the pixel it falls in, held to the picture at its
/// edges. Each pixel is a square of its colour, as the user put it ("Each
/// pixel can be seen as a square"): sampled finer than its cells, the
/// picture shows where in a cell an edge runs, to the pixel. A blend
/// between pixels (bilinear) was tried first and smeared each edge over a
/// pixel, a third of a cell at 200 cells across, so that no edge read as
/// two colours.
pub fn pixel(lin: &[[f32; 3]], w: usize, h: usize, p: [f64; 2]) -> [f32; 3] {
    let x = (p[0].max(0.0) as usize).min(w - 1);
    let y = (p[1].max(0.0) as usize).min(h - 1);
    lin[x + w * y]
}

/// How far apart two Oklab colours are.
pub fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The mean of `lin` (an image `w` by `h` in linear light) over the box
/// `lo..hi` (pixels from the top left), each pixel weighted by how much of
/// it the box covers: a box mean, which keeps the light of a line thinner
/// than the box as its share. A box that misses the image takes the
/// nearest pixel.
pub fn area_mean(lin: &[[f32; 3]], w: usize, h: usize, lo: [f64; 2], hi: [f64; 2]) -> [f32; 3] {
    let (x0, x1) = (lo[0].max(0.0), hi[0].min(w as f64));
    let (y0, y1) = (lo[1].max(0.0), hi[1].min(h as f64));
    if x1 <= x0 || y1 <= y0 {
        let x = (((lo[0] + hi[0]) / 2.0).max(0.0) as usize).min(w - 1);
        let y = (((lo[1] + hi[1]) / 2.0).max(0.0) as usize).min(h - 1);
        return lin[x + w * y];
    }
    let (mut sum, mut weight) = ([0f64; 3], 0f64);
    for py in (y0.floor() as usize)..(y1.ceil() as usize).min(h) {
        let wy = (y1.min(py as f64 + 1.0) - y0.max(py as f64)).max(0.0);
        for px in (x0.floor() as usize)..(x1.ceil() as usize).min(w) {
            let wx = (x1.min(px as f64 + 1.0) - x0.max(px as f64)).max(0.0);
            let c = lin[px + w * py];
            for k in 0..3 {
                sum[k] += c[k] as f64 * wx * wy;
            }
            weight += wx * wy;
        }
    }
    sum.map(|s| (s / weight.max(1e-12)) as f32)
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

impl Map {
    /// The pixel place of the cell place `(x, y)`.
    pub fn pixel(&self, x: f64, y: f64) -> [f64; 2] {
        [self.origin[0] + x * self.scale[0], self.origin[1] - y * self.scale[1]]
    }
}

/// Each cell of `canvas` inside its face as the picture `lin` (`w` by `h`,
/// linear light) shows it through `map`: the mean of the pixels it covers
/// in linear light ([`area_mean`]), or, where a straight edge of the
/// picture along the grid crosses it, the colour of the side covering more
/// of it ([`straight_edge`]). Cells outside the face are black.
///
/// A cell smaller than a pixel is that pixel's colour: a window larger
/// than its picture repeats the picture's pixels and invents nothing.
pub fn cells(lin: &[[f32; 3]], w: usize, h: usize, map: Map, canvas: &Canvas) -> Vec<[f32; 3]> {
    let middle = [w as f64 / 2.0, h as f64 / 2.0];
    (0..canvas.w * canvas.h)
        .map(|i| {
            if !canvas.inside[i] {
                return [0.0; 3];
            }
            let (x, y) = ((i % canvas.w) as f64, (i / canvas.w) as f64);
            let (a, b) = (map.pixel(x, y + 1.0), map.pixel(x + 1.0, y));
            straight_edge(lin, w, h, a, b, middle).unwrap_or_else(|| area_mean(lin, w, h, a, b))
        })
        .collect()
}

/// How far apart in Oklab two pixels may be and count as one flat colour:
/// a little over the least difference the eye sees side by side (0.02).
const FLAT: f32 = 0.03;

/// How far apart in Oklab the two sides of an edge must be for a cell
/// crossed by it to take one side's colour: as for a cut on the slant
/// ([`super::slants::LEAST_EDGE`]), an edge the eye sees.
const EDGE: f32 = 0.06;

/// The colour of the box `lo..hi` (pixels of `lin`, `w` by `h`, from the
/// top left) where a straight edge along the grid crosses it, an upright
/// one, a level one or one of each: the colour of the side covering more
/// of it, so that the edge is a straight line between whole cells and not
/// a row of the two colours' mean (canvas93's pictures: "a row of the mean
/// colour, purple between red and blue"). The box is cut at one pixel
/// boundary across and one up at the most, each part flat (every pixel
/// within [`FLAT`] of the part's mean), and parts at least [`EDGE`] apart
/// are two sides. On a tie, as where an edge runs down the middle of a face
/// an odd number of cells across, the side nearer `middle` (the picture's
/// middle, in pixels) is taken, so that a picture the same both sides of
/// its middle is laid the same both sides; and of two as near, the first
/// across, then down. `None` where no such edge crosses the box: a flat
/// box, a gradient, grain, or more than one edge, as fine stripes are,
/// whose mean is the faithful colour.
pub fn straight_edge(lin: &[[f32; 3]], w: usize, h: usize, lo: [f64; 2], hi: [f64; 2], middle: [f64; 2]) -> Option<[f32; 3]> {
    let (x0, x1) = (lo[0].max(0.0), hi[0].min(w as f64));
    let (y0, y1) = (lo[1].max(0.0), hi[1].min(h as f64));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    // (the pixels the box covers each way: each one's place, and where the box covers it from and to)
    let span = |a: f64, b: f64| -> Vec<(usize, f64, f64)> { ((a.floor() as usize)..(b.ceil() as usize)).map(|p| (p, a.max(p as f64), b.min(p as f64 + 1.0))).filter(|(_, s, e)| e - s > 1e-9).collect() };
    let (cols, rows) = (span(x0, x1), span(y0, y1));
    if cols.len() * rows.len() < 2 {
        return None;
    }
    let lab: Vec<[f32; 3]> = rows.iter().flat_map(|&(py, _, _)| cols.iter().map(move |&(px, _, _)| oklab(lin[px + w * py]))).collect();
    let at = |c: usize, r: usize| lab[c + cols.len() * r];
    // (the one pixel boundary across, and the one up, where the colour changes, if any: two or more is no straight edge)
    let changes = |n: usize, m: usize, differ: &dyn Fn(usize, usize) -> bool| -> Option<Option<usize>> {
        let mut found = (1..n).filter(|&k| (0..m).any(|j| differ(k, j)));
        let first = found.next();
        found.next().is_none().then_some(first)
    };
    let kx = changes(cols.len(), rows.len(), &|k, r| distance(at(k - 1, r), at(k, r)) >= FLAT)?;
    let ky = changes(rows.len(), cols.len(), &|k, c| distance(at(c, k - 1), at(c, k)) >= FLAT)?;
    if kx.is_none() && ky.is_none() {
        return None;
    }
    let split = |k: Option<usize>, n: usize| match k {
        Some(k) => vec![0..k, k..n],
        None => vec![0..n],
    };
    // (the parts, up to four boxes of pixels: each one's weight, its sum of light, its mean in Oklab and its middle)
    let mut parts: Vec<(f64, [f64; 3], [f32; 3], [f64; 2])> = Vec::with_capacity(4);
    for ry in split(ky, rows.len()) {
        for rx in split(kx, cols.len()) {
            let (mut weight, mut sum) = (0f64, [0f64; 3]);
            for r in ry.clone() {
                for c in rx.clone() {
                    let v = lin[cols[c].0 + w * rows[r].0];
                    let wt = (cols[c].2 - cols[c].1) * (rows[r].2 - rows[r].1);
                    weight += wt;
                    for k in 0..3 {
                        sum[k] += v[k] as f64 * wt;
                    }
                }
            }
            let mean = oklab(sum.map(|v| (v / weight.max(1e-12)) as f32));
            if ry.clone().any(|r| rx.clone().any(|c| distance(at(c, r), mean) > FLAT)) {
                return None;
            }
            let mid = [(cols[rx.start].1 + cols[rx.end - 1].2) / 2.0, (rows[ry.start].1 + rows[ry.end - 1].2) / 2.0];
            parts.push((weight, sum, mean, mid));
        }
    }
    // (the sides: the parts of one colour together, each part with the first side it is within EDGE of)
    let mut sides: Vec<(f64, [f64; 3], [f32; 3], f64)> = Vec::new();
    for (weight, sum, lab, mid) in parts {
        let near = (mid[0] - middle[0]).hypot(mid[1] - middle[1]);
        match sides.iter_mut().find(|s| distance(s.2, lab) < EDGE) {
            Some(side) => {
                side.0 += weight;
                side.1 = std::array::from_fn(|k| side.1[k] + sum[k]);
                side.3 = side.3.min(near);
            }
            None => sides.push((weight, sum, lab, near)),
        }
    }
    if sides.len() < 2 {
        return None;
    }
    // (the side covering more; of two as large the nearer the middle; then the first)
    let total: f64 = sides.iter().map(|s| s.0).sum();
    let tied = |a: f64, b: f64, scale: f64| (a - b).abs() <= 1e-6 * scale;
    let mut best = 0;
    for k in 1..sides.len() {
        let (a, b) = (&sides[k], &sides[best]);
        if if tied(a.0, b.0, total) { !tied(a.3, b.3, 1.0) && a.3 < b.3 } else { a.0 > b.0 } {
            best = k;
        }
    }
    let s = &sides[best];
    Some(s.1.map(|v| (v / s.0) as f32))
}

/// The pieces of a face: which piece each cell is in ([`crate::glass::stained::OUTSIDE`]
/// outside the face), and each piece's colour in linear light (the mean of
/// its cells) and in Oklab.
#[derive(Clone, Debug, Default)]
pub struct Regions {
    pub of: Vec<u32>,
    pub light: Vec<[f32; 3]>,
    pub lab: Vec<[f32; 3]>,
}

impl Regions {
    /// A piece's colour as sRGB bytes.
    pub fn srgb(&self, r: u32) -> [u8; 3] {
        self.light[r as usize].map(encode)
    }
}

/// The highest Detail, at which nothing is joined (see
/// [`joined_within`]).
pub const MOST_DETAIL: i32 = 20;

/// How far apart in Oklab two colours may be and still be one piece at
/// `detail`: none at [`MOST_DETAIL`], and a hundredth more each
/// step down, to 0.2 at 0, where a red and an orange are one piece. A
/// hundredth is half the least difference the eye sees side by side
/// (about 0.02), so the steps near the top are each just short of a
/// difference anyone would see.
pub fn joined_within(detail: i32) -> f32 {
    0.01 * (MOST_DETAIL - detail.clamp(0, MOST_DETAIL)) as f32
}

/// Join the cells of a `w` by `h` face (`inside` it) into pieces: two
/// neighbouring cells (side by side) whose colours (`light`, linear light)
/// are within `within` of each other in Oklab are one piece, as long as
/// every cell of the piece stays within `within` of the piece's colour,
/// the mean of its cells. At 0 only cells of the very same colour are
/// joined, and every cell keeps its own.
///
/// The joins are made nearest first (Kruskal's order:
/// <https://en.wikipedia.org/wiki/Kruskal%27s_algorithm>), each by a
/// union of two sets (<https://en.wikipedia.org/wiki/Disjoint-set_data_structure>),
/// so the result does not depend on where the scan starts, and a gradient
/// is cut where its colours have drifted furthest from its pieces' means
/// and not at the cell the scan happened to reach. A piece's cells are
/// held within `within` of its mean by the box of their Oklab colours: a
/// join is made only if the corner of the joined box furthest from the
/// joined mean is within, which holds every cell inside it within too.
pub fn regions(w: usize, h: usize, inside: &[bool], light: &[[f32; 3]], within: f32) -> Regions {
    let n = w * h;
    let lab: Vec<[f32; 3]> = light.iter().map(|c| oklab(*c)).collect();
    // (the joins to try: cells side by side, both inside, nearest first)
    let mut edges: Vec<(f32, u32, u32)> = Vec::new();
    for i in 0..n {
        if !inside[i] {
            continue;
        }
        let (x, y) = (i % w, i / w);
        for j in [(x + 1 < w).then_some(i + 1), (y + 1 < h).then_some(i + w)].into_iter().flatten() {
            if inside[j] {
                let d = distance(lab[i], lab[j]);
                if d <= within {
                    edges.push((d, i as u32, j as u32));
                }
            }
        }
    }
    edges.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut parent: Vec<u32> = (0..n as u32).collect();
    fn root(parent: &mut [u32], mut i: u32) -> u32 {
        while parent[i as usize] != i {
            parent[i as usize] = parent[parent[i as usize] as usize];
            i = parent[i as usize];
        }
        i
    }
    // (each set's sum of light, its cell count, and the box of its Oklab colours)
    let mut sum: Vec<[f64; 3]> = light.iter().map(|c| c.map(|v| v as f64)).collect();
    let mut count = vec![1u32; n];
    let mut low: Vec<[f32; 3]> = lab.clone();
    let mut high: Vec<[f32; 3]> = lab.clone();
    for (_, i, j) in edges {
        let (a, b) = (root(&mut parent, i), root(&mut parent, j));
        if a == b {
            continue;
        }
        let (a, b) = (a as usize, b as usize);
        let total = (count[a] + count[b]) as f64;
        let mean = oklab(std::array::from_fn(|k| ((sum[a][k] + sum[b][k]) / total) as f32));
        let lo: [f32; 3] = std::array::from_fn(|k| low[a][k].min(low[b][k]));
        let hi: [f32; 3] = std::array::from_fn(|k| high[a][k].max(high[b][k]));
        let far: [f32; 3] = std::array::from_fn(|k| (mean[k] - lo[k]).abs().max((hi[k] - mean[k]).abs()));
        if (far[0] * far[0] + far[1] * far[1] + far[2] * far[2]).sqrt() > within {
            continue;
        }
        parent[b] = a as u32;
        count[a] += count[b];
        sum[a] = std::array::from_fn(|k| sum[a][k] + sum[b][k]);
        (low[a], high[a]) = (lo, hi);
    }
    let mut of = vec![crate::glass::stained::OUTSIDE; n];
    let mut number = vec![u32::MAX; n];
    let (mut out_light, mut out_lab) = (Vec::new(), Vec::new());
    for i in 0..n {
        if !inside[i] {
            continue;
        }
        let r = root(&mut parent, i as u32) as usize;
        if number[r] == u32::MAX {
            number[r] = out_light.len() as u32;
            let c: [f32; 3] = std::array::from_fn(|k| (sum[r][k] / count[r] as f64) as f32);
            out_light.push(c);
            out_lab.push(oklab(c));
        }
        of[i] = number[r];
    }
    Regions { of, light: out_light, lab: out_lab }
}

/// The structural similarity of two pictures `w` by `h` of one channel, 0
/// to 1 a value (Wang, Bovik, Sheikh and Simoncelli, 2004,
/// <https://www.cns.nyu.edu/pub/eero/wang03-reprint.pdf>): the mean over
/// every 8 by 8 window of how alike the two are in mean, contrast and
/// structure, 1 for the same picture. It sees what a person sees of a
/// picture made coarser: edges gone soft or stepped, and small shapes lost,
/// where a mean difference of colour hardly notices them. Plain windows
/// (the paper's own suggestion for speed) by summed tables.
pub fn ssim(a: &[f32], b: &[f32], w: usize, h: usize) -> f64 {
    const WIN: usize = 8;
    const C1: f64 = 0.01 * 0.01;
    const C2: f64 = 0.03 * 0.03;
    if w < WIN || h < WIN {
        return 1.0;
    }
    let (tw, th) = (w + 1, h + 1);
    let mut tables = vec![[0f64; 5]; tw * th];
    for y in 0..h {
        let mut row = [0f64; 5];
        for x in 0..w {
            let (p, q) = (a[x + w * y] as f64, b[x + w * y] as f64);
            let v = [p, q, p * p, q * q, p * q];
            for k in 0..5 {
                row[k] += v[k];
                tables[(x + 1) + tw * (y + 1)][k] = tables[(x + 1) + tw * y][k] + row[k];
            }
        }
    }
    let sum = |k: usize, x: usize, y: usize| tables[(x + WIN) + tw * (y + WIN)][k] - tables[x + tw * (y + WIN)][k] - tables[(x + WIN) + tw * y][k] + tables[x + tw * y][k];
    let n = (WIN * WIN) as f64;
    let (mut total, mut count) = (0f64, 0usize);
    for y in 0..=h - WIN {
        for x in 0..=w - WIN {
            let (ma, mb) = (sum(0, x, y) / n, sum(1, x, y) / n);
            let (va, vb, cov) = (sum(2, x, y) / n - ma * ma, sum(3, x, y) / n - mb * mb, sum(4, x, y) / n - ma * mb);
            total += ((2.0 * ma * mb + C1) * (2.0 * cov + C2)) / ((ma * ma + mb * mb + C1) * (va + vb + C2));
            count += 1;
        }
    }
    total / count as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cell half black and half white is the grey of half the light,
    /// not the mean of the bytes.
    #[test]
    fn a_cell_is_the_mean_of_its_pixels_in_linear_light() {
        let lin = vec![[0.0; 3], [1.0; 3]];
        let c = area_mean(&lin, 2, 1, [0.0, 0.0], [2.0, 1.0]);
        assert_eq!(c.map(encode), [188; 3]);
        // (a quarter of the white pixel)
        let c = area_mean(&lin, 2, 1, [0.75, 0.0], [1.25, 1.0]);
        assert!((c[0] - 0.5).abs() < 1e-6);
        assert_eq!(encode(linear(77)), 77);
    }

    /// At the top Detail every cell keeps its own colour; lower, a
    /// gradient is cut into pieces none of whose cells is further than the
    /// threshold from its piece's colour, and two clearly different
    /// colours are never one piece.
    #[test]
    fn pieces_hold_every_cell_within_the_threshold() {
        let (w, h) = (40, 6);
        let inside = vec![true; w * h];
        // (a grey ramp across, then a red block on the right)
        let light: Vec<[f32; 3]> = (0..w * h).map(|i| { let x = i % w; if x >= 34 { [0.6, 0.05, 0.05] } else { [linear((40 + 4 * x) as u8); 3] } }).collect();
        let all = regions(w, h, &inside, &light, joined_within(MOST_DETAIL));
        assert_eq!(all.light.len(), 34 + 1, "each column of the ramp its own piece, the block one");
        for s in [16, 10, 4, 0] {
            let within = joined_within(s);
            let r = regions(w, h, &inside, &light, within);
            for i in 0..w * h {
                let d = distance(oklab(light[i]), r.lab[r.of[i] as usize]);
                assert!(d <= within + 1e-4, "detail {s}: a cell {d} from its piece");
            }
            assert_ne!(r.of[33], r.of[34], "detail {s}: the red block joined to the grey");
            assert!(r.light.len() < 35);
        }
    }

    /// The same picture is alike 1; a picture blurred less alike than one
    /// barely changed.
    #[test]
    fn structural_similarity_is_one_for_the_same_and_less_for_a_coarser() {
        let (w, h) = (32, 32);
        let a: Vec<f32> = (0..w * h).map(|i| if (i % w / 4 + i / w / 4) % 2 == 0 { 0.9 } else { 0.1 }).collect();
        assert!((ssim(&a, &a, w, h) - 1.0).abs() < 1e-9);
        let flat = vec![0.5; w * h];
        let near: Vec<f32> = a.iter().map(|v| v * 0.98 + 0.01).collect();
        assert!(ssim(&a, &flat, w, h) < 0.1);
        assert!(ssim(&a, &near, w, h) > 0.95);
    }
}
