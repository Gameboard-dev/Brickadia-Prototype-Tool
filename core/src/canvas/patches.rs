//! A picture's flat-colour shapes laid on a face's cells (the user,
//! 2026-11-24: "apply a uniform fine-grid to the 'patches' of colours which
//! are various organic shapes, and then find the concave/convex corners in
//! fitting right-angled triangles and then filling the rest in with
//! rectangles with the colour being the same as in that patch, a rectangle
//! never crossing outside its own colour patch so it splits when the colour
//! changes").
//!
//! 1. The picture is fitted with shapes ([`super::geometrize`]), opaque, so
//!    every place of it is exactly one shape's colour: the last painted
//!    over it, or the first colour where none is. The shapes' visible parts
//!    are the patches.
//! 2. Each shape is taken as exact geometry ([`Region`]): the area its
//!    scanlines cover, as a polygon or an ellipse, not a raster.
//! 3. Each cell belongs to the patch covering most of it, sampled
//!    [`SAMPLES`] by [`SAMPLES`] times a cell, and takes its colour.
//! 4. Each side of each cell belongs to the patch at its middle, and the
//!    cells are cut on the slant by the Cathedral's rule
//!    ([`crate::snap::patches`]): the edges moved to the lattice's nearest
//!    points, a cell cut on its diagonal where two patches each hold two
//!    sides meeting at a corner, and one stretched ramp of each patch along
//!    a run of one slope. The rest of each patch is joined into rectangles
//!    of its own colour (`glass::Laid`'s joining, a tone at a time), so no
//!    rectangle crosses into another patch.

use super::geometrize::{self, Bitmap, Fitted, Options, Shape};
use super::picture::Source;
use crate::glass::stained::Canvas;
use crate::par::Threads;
use crate::snap::{self, Cut};

/// Samples a cell each way when its patch is read (36 a cell): a patch
/// covering a cell is told to within a thirty-sixth.
pub const SAMPLES: usize = 6;

/// The longest side the picture is fitted at, in pixels: at least twice the
/// cells of a face 128 across, and the library's shapes start up to 32
/// pixels across and move up to 16 a mutation, sizes made for a picture
/// of about this. The shapes are exact whatever it is. Chosen by the
/// pictures of brickloft-notes/canvas101 (see docs/features.md).
pub const FIT_LONG: usize = 256;

/// How the Canvas fits its pictures: opaque, so that each patch is one
/// shape's flat colour, with the library's own search; the shape types are
/// the Canvas's Shapes setting's ([`super::Shapes::types`]), and these the
/// bake-off's choice (brickloft-notes/canvas101/bakeoff).
pub const OPTIONS: Options = Options { shape_types: geometrize::ROTATED_RECTANGLE | geometrize::TRIANGLE, alpha: 255, candidates: 50, mutations: 100, seed: 9001, workers: 8 };

/// The options a Canvas fits with the shapes `shapes`.
pub fn options(shapes: super::Shapes) -> Options {
    Options { shape_types: shapes.types(), ..OPTIONS }
}

/// The highest Detail (see [`shapes_for`]).
pub const MOST_DETAIL: i32 = 20;

/// The width of face, in cells, a Detail's count of shapes is for: a face
/// 100 across is fitted with as many as canvas101 to canvas106 gave every
/// face, 291 at Detail 12.
pub const PER_WIDTH: f64 = 100.0;

/// The fewest shapes a face is fitted with: under it a small face at a low
/// Detail is a few blots that keep nothing of the picture.
pub const FEWEST: usize = 8;

/// How many shapes Detail `detail` (0 to [`MOST_DETAIL`]) asks for on a
/// face of `cells` cells: 20 at 0 for each [`PER_WIDTH`] of the face's
/// width (the root of its area) and a quarter more each step, 1730 at 20,
/// so that each step up is the same share finer, as the eye judges detail;
/// low gives bold large patches, high fine ones. One count for every face
/// made a face 34 across "a busy mosaic"; a count in proportion to the
/// area left it about 40 shapes, which lost a detailed picture (a peacock
/// became a grey blot). In proportion to the width (the user, 2026-11-24,
/// "Scale by width") a small face keeps enough shapes to read (about 100
/// at 34 across) and a large one gains fewer (about 580 at 200 across).
/// Held to [`FEWEST`] and the most a fit makes ([`geometrize::MOST_SHAPES`]).
pub fn shapes_for(detail: i32, cells: usize) -> usize {
    let n = 20.0 * 1.25f64.powi(detail.clamp(0, MOST_DETAIL)) * (cells as f64).sqrt() / PER_WIDTH;
    (n.round() as usize).clamp(FEWEST, geometrize::MOST_SHAPES)
}

/// The picture as it is fitted: area means of it in linear light, down to
/// `long` pixels on its longer side, in sRGB as the library works.
fn target(source: &Source, long: usize) -> Bitmap {
    let (w, h) = (source.image.w, source.image.h);
    let per = (w.max(h) as f64 / long as f64).max(1.0);
    let (tw, th) = (((w as f64 / per).round() as usize).max(1), ((h as f64 / per).round() as usize).max(1));
    let (sx, sy) = (w as f64 / tw as f64, h as f64 / th as f64);
    let light = source.light();
    let mut rgba = Vec::with_capacity(tw * th * 4);
    for y in 0..th {
        for x in 0..tw {
            let (x, y) = (x as f64, y as f64);
            let c = super::pixels::area_mean(light, w, h, [x * sx, y * sy], [(x + 1.0) * sx, (y + 1.0) * sy]);
            rgba.extend([super::pixels::encode(c[0]), super::pixels::encode(c[1]), super::pixels::encode(c[2]), 255]);
        }
    }
    Bitmap { w: tw, h: th, rgba }
}

/// `source` fitted with `count` shapes of the kinds `shapes`: kept with
/// the picture, the longest fit of those shapes made so far, so that a
/// lower Detail is its first shapes and a higher one continues it (see
/// [`Fitted::of`]).
pub fn fitted(source: &Source, count: usize, shapes: super::Shapes, threads: Threads) -> Option<Fitted> {
    let o = options(shapes);
    let mut kept = source.fits.lock().unwrap_or_else(|e| e.into_inner());
    let target = target(source, FIT_LONG);
    let from = kept.iter().find(|f| f.w == target.w && f.h == target.h && f.options() == o);
    let fit = match Fitted::of(&target, count, o, from, threads) {
        Ok(fit) => fit,
        Err(why) => {
            eprintln!("Canvas: the picture was not fitted with shapes ({why}); the face is laid in its first colour. Choose a smaller picture.");
            return None;
        }
    };
    // (keep the longest of each kind; a fit cut short is not continued, so the longer one stays)
    if from.is_none_or(|f| f.shapes.len() < fit.shapes.len()) {
        kept.retain(|f| !(f.w == fit.w && f.h == fit.h && f.options() == o));
        kept.push(fit.clone());
    }
    Some(fit)
}

/// The colour each patch of `fit` (a fit of `source`) is laid in: the
/// mean, in linear light, of the picture over the pixels where the patch
/// shows in the fitted picture, by each shape's id (0 the first colour,
/// shape k at k + 1; shapes of one colour are one patch, as [`lay`] takes
/// them). A patch no pixel shows keeps its colour.
///
/// Why not the shape's own colour. The library colours a shape with the
/// mean of the picture's bytes under the whole of it when it is painted
/// (`compute_color`), which is not what is seen: shapes painted later
/// cover parts of it, so that what shows of it is a smaller area whose
/// mean is another; and a mean of sRGB bytes is darker than the picture
/// mixes to from afar, where light adds (a cell half black and half white
/// is 188, not 128: see [`super::pixels`]), and duller where hues mix.
/// The fit is the library's still, scored on the bytes, so that its shapes
/// are the ones it would choose; only the colours laid are the picture's
/// own over each patch, as Pixels' blocks are. Measured on the eight
/// test pictures at Detail 12 (brickloft-notes/canvas109/colour, areas 8
/// cells square mixed in linear light, Oklab): in the shapes' own colours
/// an area was up to 0.036 darker than the picture (bunch-of-roses-round at
/// 100 across; 0.02 is about the least difference seen); the mean of the
/// bytes over the part that shows took 0.004 of that; the mean in linear
/// light over it, as here, left at most 0.004 either way, and the colour
/// difference fell by a third to a half (0.039 to 0.017 there). Chroma was
/// lost by at most 0.006 either way, not changed by this.
pub fn shown(fit: &Fitted, source: &Source) -> Vec<[u8; 4]> {
    let colour_of = |id: usize| if id == 0 { fit.background } else { fit.shapes[id - 1].1 };
    let mut first_of: std::collections::HashMap<[u8; 4], usize> = std::collections::HashMap::new();
    let patch: Vec<usize> = (0..=fit.shapes.len()).map(|id| *first_of.entry(colour_of(id)).or_insert(id)).collect();
    // (the patch showing at each pixel: each shape's scanlines painted over the ones before)
    let mut at = vec![0usize; fit.w * fit.h];
    for (k, (shape, _)) in fit.shapes.iter().enumerate() {
        for l in geometrize::scanlines_of(shape, fit.w, fit.h) {
            let row = fit.w * l.y as usize;
            at[row + l.x1 as usize..=row + l.x2 as usize].fill(patch[k + 1]);
        }
    }
    let picture = target(source, FIT_LONG);
    if (picture.w, picture.h) != (fit.w, fit.h) {
        return (0..=fit.shapes.len()).map(colour_of).collect();
    }
    let mut sums = vec![([0f64; 3], 0usize); fit.shapes.len() + 1];
    for (p, &id) in at.iter().enumerate() {
        let s = &mut sums[id];
        for k in 0..3 {
            s.0[k] += super::pixels::linear(picture.rgba[4 * p + k]) as f64;
        }
        s.1 += 1;
    }
    (0..=fit.shapes.len())
        .map(|id| {
            let (sum, n) = sums[patch[id]];
            if n == 0 {
                return colour_of(id);
            }
            let c = sum.map(|v| super::pixels::encode((v / n as f64) as f32));
            [c[0], c[1], c[2], 255]
        })
        .collect()
}

/// A shape as exact geometry, in the fitted picture's pixels (x right, y
/// down): a convex polygon, or an ellipse, its middle and two half-axes
/// (the points `c + a cos t + b sin t`).
#[derive(Clone, Debug, PartialEq)]
pub enum Region {
    Polygon(Vec<[f64; 2]>),
    Ellipse { c: [f64; 2], a: [f64; 2], b: [f64; 2] },
}

/// The convex hull of `points`, anticlockwise (Andrew's monotone chain).
fn hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|p, q| p[0].total_cmp(&q[0]).then(p[1].total_cmp(&q[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = out.len();
        let iter: Box<dyn Iterator<Item = &[f64; 2]>> = if pass == 0 { Box::new(points.iter()) } else { Box::new(points.iter().rev()) };
        for &p in iter {
            while out.len() >= start + 2 && cross(out[out.len() - 2], out[out.len() - 1], p) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

/// A polygon of whole-pixel corners with each edge that is a pixel off
/// level or upright over two or more pixels made the step its outline is
/// drawn as: level (or upright) to its middle, a pixel's step, and on.
///
/// Why. The fit scores a shape's pixels, and such an edge's pixels are two
/// straight runs a pixel apart. As a line it slants half a pixel across
/// them both ways, a slope the fit never chose: the library's angles are
/// whole degrees and its corners whole pixels, so a shape laid along a
/// straight edge of the picture is often a degree or two off it, and the
/// shapes that mend its pixels at the step are as far off the other way.
/// On a face where a pixel is a cell or more, those slivers moved the
/// picture's straight edges a cell to and fro (canvas103,
/// `a_straight_edge_is_a_straight_line_of_whole_cells`). Steeper edges keep
/// their line: there it is the shape the fit chose, and its pixels a
/// staircase about it. The step keeps each row's part of the polygon one
/// run, which is all [`Region::span`] needs.
fn stepped(points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let n = points.len();
    let mut out = Vec::with_capacity(n * 2);
    for k in 0..n {
        let (p, q) = (points[k], points[(k + 1) % n]);
        out.push(p);
        let (dx, dy) = ((q[0] - p[0]).abs(), (q[1] - p[1]).abs());
        if dx == 1.0 && dy >= 2.0 {
            let m = ((p[1] + q[1]) / 2.0).round();
            out.extend([[p[0], m], [q[0], m]]);
        } else if dy == 1.0 && dx >= 2.0 {
            let m = ((p[0] + q[0]) / 2.0).round();
            out.extend([[m, p[1]], [m, q[1]]]);
        }
    }
    out
}

impl Region {
    /// The area `shape`'s scanlines cover, as geometry. A pixel is the
    /// square from `(x, y)` to `(x + 1, y + 1)`.
    ///
    /// - A polygon (the rotated rectangle, the triangle, the rotated
    ///   ellipse's 20 points): the library makes its corners whole and
    ///   draws its outline pixel by pixel, so the area is the polygon
    ///   through those pixels' middles grown by half a pixel each way
    ///   (each middle's pixel square, hulled).
    /// - The rectangle: its pixels, both ends included.
    /// - The ellipse and the circle: about their middle pixel's middle; the
    ///   ellipse's rows reach `ry - 1` from it and its widest row `rx`, and
    ///   the circle's `r` each way, each half a pixel more to the pixels'
    ///   edges.
    ///
    /// Not followed: where the library holds a scanline's ends to the
    /// picture, it also moves a run wholly outside onto the edge column; a
    /// shape is fitted inside the picture, and the faces read only inside it.
    pub fn of(shape: &Shape) -> Region {
        match *shape {
            Shape::Rectangle { x1, y1, x2, y2 } => {
                let (xa, xb, ya, yb) = (x1.min(x2) as f64, x1.max(x2) as f64 + 1.0, y1.min(y2) as f64, y1.max(y2) as f64 + 1.0);
                Region::Polygon(vec![[xa, ya], [xb, ya], [xb, yb], [xa, yb]])
            }
            Shape::Ellipse { x, y, rx, ry } => Region::Ellipse { c: [x as f64 + 0.5, y as f64 + 0.5], a: [rx as f64 + 0.5, 0.0], b: [0.0, (ry as f64 - 0.5).max(0.5)] },
            Shape::Circle { x, y, r } => Region::Ellipse { c: [x as f64 + 0.5, y as f64 + 0.5], a: [r as f64 + 0.5, 0.0], b: [0.0, r as f64 + 0.5] },
            _ => {
                let squares = shape.corners().into_iter().flat_map(|p| {
                    let (x, y) = ((p[0] as i32) as f64, (p[1] as i32) as f64);
                    [[x, y], [x + 1.0, y], [x, y + 1.0], [x + 1.0, y + 1.0]]
                });
                Region::Polygon(stepped(hull(squares.collect())))
            }
        }
    }

    /// The region moved by `f`, which must be affine.
    pub fn mapped(&self, f: impl Fn([f64; 2]) -> [f64; 2]) -> Region {
        match self {
            Region::Polygon(p) => Region::Polygon(p.iter().map(|q| f(*q)).collect()),
            Region::Ellipse { c, a, b } => {
                let m = f(*c);
                let (fa, fb) = (f([c[0] + a[0], c[1] + a[1]]), f([c[0] + b[0], c[1] + b[1]]));
                Region::Ellipse { c: m, a: [fa[0] - m[0], fa[1] - m[1]], b: [fb[0] - m[0], fb[1] - m[1]] }
            }
        }
    }

    /// Its lowest and highest y.
    fn rows(&self) -> (f64, f64) {
        match self {
            Region::Polygon(p) => p.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| (lo.min(q[1]), hi.max(q[1]))),
            Region::Ellipse { c, a, b } => {
                let half = a[1].hypot(b[1]);
                (c[1] - half, c[1] + half)
            }
        }
    }

    /// Where the line at height `y` is inside it: from x to x.
    fn span(&self, y: f64) -> Option<(f64, f64)> {
        match self {
            Region::Polygon(p) => {
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for k in 0..p.len() {
                    let (s, e) = (p[k], p[(k + 1) % p.len()]);
                    if (s[1] <= y && y <= e[1]) || (e[1] <= y && y <= s[1]) {
                        if s[1] == e[1] {
                            (lo, hi) = (lo.min(s[0].min(e[0])), hi.max(s[0].max(e[0])));
                        } else {
                            let x = s[0] + (e[0] - s[0]) * (y - s[1]) / (e[1] - s[1]);
                            (lo, hi) = (lo.min(x), hi.max(x));
                        }
                    }
                }
                (lo <= hi).then_some((lo, hi))
            }
            Region::Ellipse { c, a, b } => {
                // (inside where |[a b]⁻¹ (p - c)| <= 1: a quadratic in x along the line)
                let det = a[0] * b[1] - a[1] * b[0];
                let dy = y - c[1];
                let qa = a[1] * a[1] + b[1] * b[1];
                if qa <= 0.0 || det == 0.0 {
                    return None;
                }
                let qb = -2.0 * dy * (a[0] * a[1] + b[0] * b[1]);
                let qc = dy * dy * (a[0] * a[0] + b[0] * b[0]) - det * det;
                let disc = qb * qb - 4.0 * qa * qc;
                (disc >= 0.0).then(|| {
                    let r = disc.sqrt();
                    (c[0] + (-qb - r) / (2.0 * qa), c[0] + (-qb + r) / (2.0 * qa))
                })
            }
        }
    }

    /// Whether it holds the place `(x, y)`: half-open, its low edges in and
    /// its high ones out, so that a place on the edge two regions share is
    /// the same one's whichever is painted last (see [`Region::spans`]).
    pub fn holds(&self, x: f64, y: f64) -> bool {
        let (lo, hi) = self.rows();
        lo <= y && y < hi && self.span(y).is_some_and(|(a, b)| a <= x && x < b)
    }

    /// The pixels of a `w` by `h` raster whose middles it holds, as runs
    /// along rows: `out(row, from, to)`, `to` exclusive. Half-open, as
    /// [`Region::holds`]: a middle on a straight edge of the picture, where
    /// one shape ends and another begins, is the second's in every row
    /// (with both ends in, it was whichever was painted last, and a straight
    /// edge down the middle of a column of cells came out ragged).
    pub fn spans(&self, w: usize, h: usize, mut out: impl FnMut(usize, usize, usize)) {
        let (lo, hi) = self.rows();
        let first = (lo - 0.5).ceil().max(0.0);
        let last = ((hi - 0.5).ceil() - 1.0).min(h as f64 - 1.0);
        if !(first <= last) {
            return;
        }
        for row in first as usize..=last as usize {
            if let Some((a, b)) = self.span(row as f64 + 0.5) {
                let from = (a - 0.5).ceil().max(0.0);
                let to = (b - 0.5).ceil().min(w as f64);
                if from < to {
                    out(row, from as usize, to as usize);
                }
            }
        }
    }
}

/// A face drawn from a picture's patches: each cell's tone (`u32::MAX`
/// outside the face), each tone's colour, and the cuts between patches,
/// each with the tones of its two sides (see [`crate::snap::Cut`]).
#[derive(Clone, Debug, Default)]
pub struct Patched {
    pub w: usize,
    pub h: usize,
    pub tone: Vec<u32>,
    pub colours: Vec<[u8; 3]>,
    pub cuts: Vec<Cut>,
}

/// No tone: a cell outside the face.
pub const NONE: u32 = u32::MAX;

/// The face `canvas` drawn from the fit `fit` of its picture, which lies
/// on the face by `place` (the fitted picture's pixel of a place in cells,
/// across and up from the face's low corner), each patch in the colour
/// `shown` gives its shapes (see [`shown`]), or in its shapes' own where
/// `None`.
pub fn lay(fit: &Fitted, canvas: &Canvas, shown: Option<&[[u8; 4]]>, place: impl Fn([f64; 2]) -> [f64; 2]) -> Patched {
    let (w, h) = (canvas.w, canvas.h);
    // (each shape in cells: `place` is affine, so its inverse is found from three points)
    let (o, ex, ey) = (place([0.0, 0.0]), place([1.0, 0.0]), place([0.0, 1.0]));
    let (ax, ay) = ([ex[0] - o[0], ex[1] - o[1]], [ey[0] - o[0], ey[1] - o[1]]);
    let det = ax[0] * ay[1] - ax[1] * ay[0];
    let to_cells = |p: [f64; 2]| {
        let d = [p[0] - o[0], p[1] - o[1]];
        [(d[0] * ay[1] - d[1] * ay[0]) / det, (ax[0] * d[1] - ax[1] * d[0]) / det]
    };
    let regions: Vec<Region> = fit.shapes.iter().map(|(s, _)| Region::of(s).mapped(to_cells)).collect();
    // (a patch is a colour, as laid: shapes of one colour are one patch, so no cut is laid between two shapes of one
    // flat colour, which would be ramps in a flat field; each shape's patch is the first id of its colour, 0 the first
    // colour and shape k at k + 1. Two patches of the fit that are shown alike, as two shapes in one flat area of the
    // picture are, are one)
    let colour_of = |id: usize| shown.map_or_else(|| if id == 0 { fit.background } else { fit.shapes[id - 1].1 }, |s| s[id]);
    let mut first_of: std::collections::HashMap<[u8; 4], u32> = std::collections::HashMap::new();
    let patch: Vec<u32> = (0..=fit.shapes.len()).map(|id| *first_of.entry(colour_of(id)).or_insert(id as u32)).collect();
    // (which samples of a grid, along one axis, fall inside the fitted picture: the sample `i`'s middle is the cell
    // place `(i + 0.5 - off) / k`, and `px` gives its pixel along the axis; the first and the last inside)
    let inside_run = |n: usize, k: f64, off: f64, px: &dyn Fn(f64) -> f64, size: usize| {
        let inside: Vec<usize> = (0..n).filter(|&i| (0.0..size as f64).contains(&px((i as f64 + 0.5 - off) / k))).collect();
        inside.first().zip(inside.last()).map(|(a, b)| (*a, *b))
    };
    // (the map is a scale and a shift each way, or a flip, never a turn; a turned one would be read as it is)
    let square = ax[1].abs() < 1e-9 && ay[0].abs() < 1e-9;
    // (the patch at each sample of each cell, SAMPLES a cell each way, and at each point of the half-cell lattice:
    // `k` samples a cell, the first `off` from the low corner. A sample off the fitted picture is the nearest one on
    // it, so that the picture's edge is drawn outwards, as `pixels::pixel` holds a place to the picture: the shapes'
    // outlines run on past the picture where their pixels stop, each its own way, and laid as they are they cut the
    // face's border row on the slant)
    let paint = |sw: usize, sh: usize, k: f64, off: f64| {
        let mut ids = vec![patch[0]; sw * sh];
        for (n, r) in regions.iter().enumerate() {
            r.mapped(|p| [p[0] * k + off, p[1] * k + off]).spans(sw, sh, |y, a, b| ids[y * sw + a..y * sw + b].fill(patch[n + 1]));
        }
        let held = square.then(|| (inside_run(sw, k, off, &|c| o[0] + ax[0] * c, fit.w), inside_run(sh, k, off, &|c| o[1] + ay[1] * c, fit.h)));
        let Some((Some((x0, x1)), Some((y0, y1)))) = held else { return ids };
        if x0 == 0 && x1 + 1 == sw && y0 == 0 && y1 + 1 == sh {
            return ids;
        }
        (0..sw * sh).map(|i| ids[(i / sw).clamp(y0, y1) * sw + (i % sw).clamp(x0, x1)]).collect()
    };
    let s = SAMPLES;
    let fine = paint(w * s, h * s, s as f64, 0.0);
    let half = paint(2 * w + 1, 2 * h + 1, 2.0, 0.5);
    // each cell's patch: the most of its samples (of as many, the one painted last)
    let mut cell: Vec<u32> = (0..w * h)
        .map(|c| {
            let (x, y) = (c % w, c / w);
            let mut seen: Vec<u32> = (0..s * s).map(|k| fine[(y * s + k / s) * w * s + x * s + k % s]).collect();
            seen.sort_unstable();
            let mut best = (0usize, 0u32);
            let mut k = 0;
            while k < seen.len() {
                let run = seen[k..].iter().take_while(|&&v| v == seen[k]).count();
                if run >= best.0 {
                    best = (run, seen[k]);
                }
                k += run;
            }
            best.1
        })
        .collect();
    // (each side's patch, by its middle, held to the patches of the cells either side of it: a patch that holds
    // neither is a sliver thinner than half a cell there, which a cut would lay as a lone wedge of it in a field of
    // another, the "ramps in a flat series" the user would not have. The side then takes whichever of the two cells'
    // patches is the nearer colour to the sliver's, so that the sliver's place looks most like it; of two as near,
    // the one whose colour the fit first painted later (the higher patch number, as a cell's tie is broken). Neither
    // depends on which cell is below or to the left: taking the
    // first cell's, as canvas103 did, gave a picture and its mirror image different faces, a symmetric picture an
    // asymmetric face (`a_mirrored_picture_lays_a_mirrored_face`).)
    let apart = |p: u32, q: u32| {
        let (a, b) = (colour_of(p as usize), colour_of(q as usize));
        (0..3).map(|k| (a[k] as i32 - b[k] as i32).pow(2)).sum::<i32>()
    };
    let held = |id: u32, cells: [Option<usize>; 2]| {
        let near = cells.map(|c| c.map(|c| cell[c]));
        if near.contains(&Some(id)) {
            return id;
        }
        near.into_iter().flatten().min_by_key(|&p| (apart(p, id), std::cmp::Reverse(p))).unwrap_or(id)
    };
    let along_u: Vec<u32> = (0..=h).flat_map(|j| (0..w).map(move |k| (k, j))).map(|(k, j)| held(half[2 * j * (2 * w + 1) + 2 * k + 1], [j.checked_sub(1).map(|b| k + w * b), (j < h).then_some(k + w * j)])).collect();
    let along_v: Vec<u32> = (0..=w).flat_map(|i| (0..h).map(move |k| (i, k))).map(|(i, k)| held(half[(2 * k + 1) * (2 * w + 1) + 2 * i], [i.checked_sub(1).map(|l| l + w * k), (i < w).then_some(i + w * k)])).collect();
    // (a patch's square corner is left whole, its cell given to the patch the corner's edges give it)
    let cuts = snap::patches(w, h, &along_u, &along_v, &mut cell, |c| canvas.inside[c]);
    // (tones: the patches present on the face, numbered as met)
    let mut tone_of = std::collections::HashMap::new();
    let mut colours = Vec::new();
    let mut tone = |id: u32| {
        *tone_of.entry(id).or_insert_with(|| {
            let c = colour_of(id as usize);
            colours.push([c[0], c[1], c[2]]);
            colours.len() as u32 - 1
        })
    };
    let tones: Vec<u32> = (0..w * h).map(|c| if canvas.inside[c] { tone(cell[c]) } else { NONE }).collect();
    let cuts = cuts.into_iter().map(|c| Cut { sides: c.sides.map(&mut tone), ..c }).collect();
    Patched { w, h, tone: tones, colours, cuts }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A polygon shape's region holds the middles of the pixels its
    /// scanlines cover, but for those within a hair of its edge.
    #[test]
    fn a_region_is_the_area_its_shapes_scanlines_cover() {
        let shapes = [
            Shape::Triangle { x1: 3, y1: 2, x2: 40, y2: 11, x3: 12, y3: 37 },
            Shape::RotatedRectangle { x1: 8, y1: 9, x2: 30, y2: 21, angle: 37 },
            Shape::RotatedEllipse { x: 20, y: 22, rx: 14, ry: 6, angle: 120 },
            Shape::Rectangle { x1: 5, y1: 30, x2: 17, y2: 41 },
            Shape::Ellipse { x: 24, y: 24, rx: 11, ry: 7 },
            Shape::Circle { x: 22, y: 20, r: 9 },
            Shape::Bar { x1: 4, y1: 40, x2: 43, y2: 9, width: 3 },
            Shape::Bar { x1: 10, y1: 6, x2: 38, y2: 6, width: 2 },
        ];
        for s in shapes {
            let region = Region::of(&s);
            let lines = geometrize::scanlines_of(&s, 48, 48);
            let mut covered = vec![false; 48 * 48];
            for l in &lines {
                for x in l.x1..=l.x2 {
                    covered[x as usize + 48 * l.y as usize] = true;
                }
            }
            // (the outline drawn pixel by pixel wanders up to half a pixel from the line: a pixel may differ only where
            // the region's edge passes within a pixel of its middle)
            for i in (0..48 * 48).filter(|&i| covered[i] != region.holds((i % 48) as f64 + 0.5, (i / 48) as f64 + 0.5)) {
                let (x, y) = ((i % 48) as f64 + 0.5, (i / 48) as f64 + 0.5);
                let near: Vec<bool> = (0..9).map(|k| region.holds(x + (k % 3) as f64 - 1.0, y + (k / 3) as f64 - 1.0)).collect();
                assert!(near.iter().any(|h| *h) && near.iter().any(|h| !*h), "{s:?}: the pixel at {x} {y} differs away from the edge");
            }
        }
    }

    /// A picture that is its own mirror image lays a face that is its own
    /// mirror image: each cell the colour of the cell opposite, each cut
    /// the mirror of a cut opposite. The picture: a blue wedge in each top
    /// corner of a red field, and along each wedge's slant a green band
    /// about a third of a cell wide, the slivers whose sides go to a
    /// neighbouring cell's patch. A fit searched for is never exactly
    /// symmetric, so the shapes are given. Pixels are 5 to a cell, so that
    /// none of a cell's [`SAMPLES`] falls on a pixel's edge, where the
    /// half-open regions would part it one way. With the side of a sliver
    /// given to the cell below or to the left, as canvas103 did, this fails.
    #[test]
    fn a_mirrored_picture_lays_a_mirrored_face() {
        let (w, h, per) = (16usize, 12usize, 5.0);
        let (pw, ph) = (w * per as usize, h * per as usize);
        let (blue, green) = ([40, 60, 200, 255], [60, 190, 70, 255]);
        let mirror = |x: i32| pw as i32 - 1 - x;
        let mut shapes = Vec::new();
        for flip in [false, true] {
            let x = |x: i32| if flip { mirror(x) } else { x };
            shapes.push((Shape::Triangle { x1: x(0), y1: 0, x2: x(36), y2: 0, x3: x(0), y3: 50 }, blue));
            shapes.push((Shape::Triangle { x1: x(37), y1: 0, x2: x(0), y2: 51, x3: x(0), y3: 51 }, green));
        }
        let fit = Fitted::drawn(pw, ph, [200, 40, 40, 255], shapes);
        let canvas = Canvas { w, h, inside: vec![true; w * h], outline: crate::glass::stained::Outline::Square, size: h as i32, orders: 1 };
        // (cells across and up from the low corner; the picture's y runs down)
        let face = lay(&fit, &canvas, None, |p| [p[0] * per, (h as f64 - p[1]) * per]);
        let colour = |x: usize, y: usize| face.colours[face.tone[x + w * y] as usize];
        assert!(face.colours.len() >= 3 && !face.cuts.is_empty(), "the picture is not drawn: {:?}, {} cuts", face.colours, face.cuts.len());
        for y in 0..h {
            for x in 0..w / 2 {
                assert_eq!(colour(x, y), colour(w - 1 - x, y), "the cells {x} {y} and {} {y} differ", w - 1 - x);
            }
        }
        // (a cut mirrored: its box from the other side, its right angle's corner left for right, 0 for 1 and 2 for 3;
        // named the one way of its two, a side's triangle at a corner being the other's at the opposite corner)
        let named = |c: &Cut| {
            let sides = c.sides.map(|t| face.colours[t as usize]);
            (c.low, c.ext, c.corner, sides).min((c.low, c.ext, c.corner ^ 3, [sides[1], sides[0]]))
        };
        let mut cuts: Vec<_> = face.cuts.iter().map(named).collect();
        let mut mirrored: Vec<_> = face.cuts.iter().map(|c| Cut { low: [w - c.low[0] - c.ext[0], c.low[1]], corner: c.corner ^ 1, ..*c }).map(|c| named(&c)).collect();
        cuts.sort();
        mirrored.sort();
        assert_eq!(cuts, mirrored, "the cuts are not their own mirror image");
    }
}
