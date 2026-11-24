//! A picture's pixels: read, shrunk, in linear light and in Oklab, and
//! measured (the area mean of a box of it, structural similarity). The
//! picture is laid on a face by [`super::patches`].
//!
//! Means are taken in linear light, as light adds, and not of the sRGB
//! bytes: a box half black and half white is the grey of half the light
//! (188), where the mean of the bytes (128) is much darker than the eye
//! sees the two from afar.
//! <https://en.wikipedia.org/wiki/SRGB#Transfer_function_(%22gamma%22)>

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
/// The highest Detail (see `super::patches::shapes_for`).
pub const MOST_DETAIL: i32 = 20;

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
