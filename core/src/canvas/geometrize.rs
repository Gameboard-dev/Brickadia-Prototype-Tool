// The MIT License (MIT)
//
// geometrize-lib is copyright (c) 2021 Sam Twidale (https://samcodes.co.uk/)
// Originally based on the Primitive library, copyright (c) 2016 Michael Fogleman (https://github.com/fogleman/primitive)
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! A picture reduced to flat-colour shapes: geometrize-lib's method,
//! translated into Rust from geometrize-lib at commit d0f652d (see the
//! notice above, and THIRD-PARTY.md). The user, 2026-11-24, with
//! geometrize.co.uk as the reference: "render it in higher resolution,
//! geometrize it, and then apply a uniform fine-grid to the 'patches' of
//! colours"; and on the way to do it: translate the library into Rust, so
//! that the desktop and the web page run one memory-safe path.
//!
//! What is translated, part for part (the library's files in brackets):
//!
//! - the model: the picture, the canvas painted so far (starting as the
//!   picture's mean colour) and its score, the root mean square difference
//!   over all four channels, 0 to 1 (`model.cpp`, `core.cpp`
//!   `differenceFull`);
//! - a shape's colour, the mean of the picture under its scanlines as the
//!   alpha blends it (`core.cpp` `computeColor`), and its score, the
//!   canvas's score with the shape painted (`differencePartial`, with the
//!   blend of `rasterizer.cpp` `drawLines`);
//! - the scanlines of each shape (`rasterizer.cpp`, `scanline.cpp`): the
//!   rectangle, the rotated rectangle, the triangle, the ellipse, the
//!   rotated ellipse (a polygon of 20 points) and the circle; polygons by
//!   their Bresenham outline and the span between each row's least and
//!   greatest x;
//! - the shapes' random setup and mutation (`shapemutator.cpp`,
//!   `shapefactory.cpp` `randomShapeOf`), with the same ranges;
//! - the search (`core.cpp` `bestRandomState`, `hillClimb`, `model.cpp`
//!   `step`): per worker, the best of `candidates + 1` random shapes,
//!   hill-climbed until `mutations` mutations in a row fail to lower its
//!   score; the best of the workers is painted if it lowers the canvas's
//!   score.
//!
//! Left out: the exporters, lines, polylines and Béziers (they cover no
//! area to make a patch of), and the shape bounds option.
//!
//! Where it differs, on purpose:
//!
//! - **Randomness.** The library seeds a Mersenne Twister per worker from
//!   the seed plus a count of the workers started so far. Here each worker
//!   of each step has its own counter-based stream from
//!   `glass::stained::mix` (the editor's own), seeded from the seed, the
//!   step and the worker. The shapes are as random and as deterministic,
//!   but are not the library's number for number.
//! - **The last row and column.** The library's runner bounds the shapes
//!   by the picture's width less one and its height less one and then
//!   trims each scanline to below those, so its shapes never cover the
//!   picture's last column or row (`commonutil.cpp`
//!   `mapShapeBoundsToImage`, `scanline.cpp` `trimScanlines`). A Canvas's
//!   picture reaches the face's edge, so the bounds here are the width and
//!   height.
//! - **No buffer.** The library scores a shape by copying its scanlines'
//!   pixels to a buffer, painting them there and comparing. Here each
//!   pixel's painted colour is worked out where it is compared, with the
//!   same integer blend: the same score, without a copy of the canvas for
//!   each worker at each step.
//! - **Opaque shapes scored a row at a time** ([`Sums`]): the same colour
//!   and score, in whole numbers, from sums along each row, a few dozen
//!   steps a shape where the library's are a step a pixel. A Canvas's fit
//!   of 291 shapes took 1.1 to 1.4 s, and takes 0.2 s (canvas109).
//! - **Bars.** A shape of the Canvas's own beside the library's
//!   ([`Shape::Bar`], [`BAR`]): a thin rotated rectangle placed by its two
//!   ends, tried by the same search from [`BARS_FROM`] shapes on, so that
//!   the picture's thin lines, which a fit's large shapes cover over, can
//!   be drawn.
//! - **Workers.** The library runs a thread for each worker. Here the
//!   workers are shared out over `Threads` (`crate::par`); their number is
//!   an option and not the count of cores, so the shapes are the same on
//!   any machine.
//! - **Limits.** Sizes and options are checked before a fit ([`MOST_SIDE`],
//!   [`MOST_PIXELS`], [`MOST_SHAPES`], [`Options::checked`]), and a fit
//!   stops between shapes when its build is cancelled.

use crate::glass::stained::mix;
use crate::par::Threads;

/// A rectangle along the axes: the library's `ShapeTypes` numbers, which
/// can be or-ed together.
pub const RECTANGLE: u32 = 1;
pub const ROTATED_RECTANGLE: u32 = 2;
pub const TRIANGLE: u32 = 4;
pub const ELLIPSE: u32 = 8;
pub const ROTATED_ELLIPSE: u32 = 16;
pub const CIRCLE: u32 = 32;

/// The shape types offered, in the library's order (`allShapes`).
pub const TYPES: [u32; 6] = [RECTANGLE, ROTATED_RECTANGLE, TRIANGLE, ELLIPSE, ROTATED_ELLIPSE, CIRCLE];

/// A thin bar, the Canvas's own shape and not the library's (see
/// [`Shape::Bar`]): a rotated rectangle from one end to the other, at most
/// [`BAR_WIDEST`] pixels wide.
pub const BAR: u32 = 64;

/// Every shape type a fit may be asked for: the library's and the bar.
pub const KINDS: [u32; 7] = [RECTANGLE, ROTATED_RECTANGLE, TRIANGLE, ELLIPSE, ROTATED_ELLIPSE, CIRCLE, BAR];

/// The widest a bar is, in the fitted picture's pixels: a line a cell or
/// two wide on a face 100 to 200 across, where a fit of 256 pixels has
/// two or one to a cell.
pub const BAR_WIDEST: i32 = 4;

/// How many shapes a fit has before bars join the shapes it tries, where
/// they are asked for. A bar lowers the score less than a shape that
/// blocks in an area, so among a fit's first shapes it is a wasted try,
/// and on a face with few shapes a stray line (measured on five pictures
/// at 34 across, Detail 8, about 15 shapes: likeness 0.003 to 0.014 lower
/// on four of them with bars from the first shape). Later, with the areas blocked in, the picture's
/// lines are what is left to draw. A count of shapes, never of what is
/// asked, so that a fit's first shapes are the same however many follow.
pub const BARS_FROM: usize = 100;

/// The types a fit tries for its shape after `made` shapes: `types`, with
/// bars only from [`BARS_FROM`] on (or where they are all that is asked).
fn types_at(types: u32, made: usize) -> u32 {
    if made >= BARS_FROM || types & !BAR == 0 { types } else { types & !BAR }
}

/// The longest side of a picture fitted, in pixels.
pub const MOST_SIDE: usize = 2048;
/// The most pixels a picture fitted may have: a fit keeps two copies of it.
pub const MOST_PIXELS: usize = 1 << 20;
/// The most shapes a fit is asked for.
pub const MOST_SHAPES: usize = 5000;

/// The library's `ImageRunnerOptions`, as far as they are translated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// the types of shape tried, or-ed ([`KINDS`])
    pub shape_types: u32,
    /// how opaque each shape is painted, 1 to 255
    pub alpha: u8,
    /// random shapes each worker tries a step (`shapeCount`), 1 to 1000
    pub candidates: u32,
    /// mutations in a row that fail before a worker's climb stops
    /// (`maxShapeMutations`), 1 to 1000
    pub mutations: u32,
    pub seed: u32,
    /// climbs each step, each from its own seed (`maxThreads`), 1 to 64
    pub workers: u32,
}

impl Options {
    /// The library's own defaults, but opaque and with every shape type.
    pub const LIBRARY: Options = Options { shape_types: RECTANGLE | ROTATED_RECTANGLE | TRIANGLE | ELLIPSE | ROTATED_ELLIPSE | CIRCLE, alpha: 128, candidates: 50, mutations: 100, seed: 9001, workers: 8 };

    /// These options where each is in its range, and why not otherwise.
    pub fn checked(self) -> Result<Options, String> {
        if self.shape_types & !KINDS.iter().fold(0, |m, t| m | t) != 0 || self.shape_types == 0 {
            return Err(format!("shape types {:#x} are not a set of the seven offered", self.shape_types));
        }
        if self.alpha == 0 {
            return Err("alpha 0 paints nothing".into());
        }
        for (name, value, most) in [("candidates", self.candidates, 1000), ("mutations", self.mutations, 1000), ("workers", self.workers, 64)] {
            if !(1..=most).contains(&value) {
                return Err(format!("{name} is {value}, outside 1 to {most}"));
            }
        }
        Ok(self)
    }
}

/// A picture as the library keeps one: `w` by `h` pixels of red, green,
/// blue and alpha, rows from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

impl Bitmap {
    /// A picture of one colour.
    pub fn filled(w: usize, h: usize, colour: [u8; 4]) -> Bitmap {
        Bitmap { w, h, rgba: colour.repeat(w * h) }
    }

    /// Whether its size is one a fit takes, and why not otherwise.
    pub fn check(&self) -> Result<(), String> {
        if self.w == 0 || self.h == 0 || self.w > MOST_SIDE || self.h > MOST_SIDE || self.w * self.h > MOST_PIXELS {
            return Err(format!("a picture of {} by {} pixels is not fitted: each side 1 to {MOST_SIDE}, at most {MOST_PIXELS} pixels", self.w, self.h));
        }
        if self.rgba.len() != self.w * self.h * 4 {
            return Err(format!("a picture of {} by {} pixels has {} bytes, not {}", self.w, self.h, self.rgba.len(), self.w * self.h * 4));
        }
        Ok(())
    }

    fn pixel(&self, x: i32, y: i32) -> [u8; 4] {
        let i = 4 * (x as usize + self.w * y as usize);
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    fn set(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let i = 4 * (x as usize + self.w * y as usize);
        self.rgba[i..i + 4].copy_from_slice(&c);
    }
}

/// A run of pixels along row `y` from `x1` to `x2`, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scanline {
    pub y: i32,
    pub x1: i32,
    pub x2: i32,
}

/// A shape, its numbers as the library keeps them (whole pixels; angles
/// in degrees).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Rectangle { x1: i32, y1: i32, x2: i32, y2: i32 },
    RotatedRectangle { x1: i32, y1: i32, x2: i32, y2: i32, angle: i32 },
    Triangle { x1: i32, y1: i32, x2: i32, y2: i32, x3: i32, y3: i32 },
    Ellipse { x: i32, y: i32, rx: i32, ry: i32 },
    RotatedEllipse { x: i32, y: i32, rx: i32, ry: i32, angle: i32 },
    Circle { x: i32, y: i32, r: i32 },
    /// A thin bar from `(x1, y1)` to `(x2, y2)`, `width` pixels wide (1 to
    /// [`BAR_WIDEST`]), the Canvas's own (see [`BAR`]): the library's
    /// rotated rectangle placed by its two ends, as a lead line or an
    /// outline is drawn, and never wider than a line.
    Bar { x1: i32, y1: i32, x2: i32, y2: i32, width: i32 },
}

/// Where shapes are placed: from `(x_min, y_min)` to below `(x_max, y_max)`.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    x_min: i32,
    y_min: i32,
    x_max: i32,
    y_max: i32,
}

/// The editor's seeded numbers, one stream a worker a step (see the
/// module's notes): `glass::stained::mix` of a seed and a count.
struct Rng {
    seed: u64,
    n: u64,
}

impl Rng {
    /// A whole number from `min` to `max`, both included (`randomRange`).
    fn range(&mut self, min: i32, max: i32) -> i32 {
        let span = (max as i64 - min as i64 + 1).max(1) as u64;
        self.n += 1;
        (min as i64 + (mix(self.seed, self.n) % span) as i64) as i32
    }
}

fn clamp(v: i32, lo: i32, hi: i32) -> i32 {
    v.max(lo).min(hi)
}

impl Shape {
    /// A shape of type `kind` placed at random (`shapemutator.cpp` `setup`).
    fn setup(kind: u32, b: Bounds, r: &mut Rng) -> Shape {
        match kind {
            RECTANGLE => {
                let (x1, y1) = (r.range(b.x_min, b.x_max - 1), r.range(b.y_min, b.y_max - 1));
                let x2 = clamp(x1 + r.range(1, 32), b.x_min, b.x_max - 1);
                let y2 = clamp(y1 + r.range(1, 32), b.y_min, b.y_max - 1);
                Shape::Rectangle { x1, y1, x2, y2 }
            }
            ROTATED_RECTANGLE => {
                let (x1, y1) = (r.range(b.x_min, b.x_max - 1), r.range(b.y_min, b.y_max - 1));
                let x2 = clamp(x1 + r.range(1, 32), b.x_min, b.x_max);
                let y2 = clamp(y1 + r.range(1, 32), b.y_min, b.y_max);
                Shape::RotatedRectangle { x1, y1, x2, y2, angle: r.range(0, 360) }
            }
            TRIANGLE => {
                let (x1, y1) = (r.range(b.x_min, b.x_max - 1), r.range(b.y_min, b.y_max - 1));
                let (x2, y2) = (x1 + r.range(-32, 32), y1 + r.range(-32, 32));
                let (x3, y3) = (x1 + r.range(-32, 32), y1 + r.range(-32, 32));
                Shape::Triangle { x1, y1, x2, y2, x3, y3 }
            }
            ELLIPSE => {
                let (x, y) = (r.range(b.x_min, b.x_max - 1), r.range(b.y_min, b.y_max - 1));
                Shape::Ellipse { x, y, rx: r.range(1, 32), ry: r.range(1, 32) }
            }
            ROTATED_ELLIPSE => {
                let (x, y) = (r.range(b.x_min, b.x_max - 1), r.range(b.y_min, b.y_max - 1));
                let (rx, ry) = (r.range(1, 32), r.range(1, 32));
                Shape::RotatedEllipse { x, y, rx, ry, angle: r.range(0, 360) }
            }
            BAR => {
                // (its first end as any shape's corner is placed, its second as a triangle's, up to 32 pixels away)
                let (x1, y1) = (r.range(b.x_min, b.x_max - 1), r.range(b.y_min, b.y_max - 1));
                let (x2, y2) = (clamp(x1 + r.range(-32, 32), b.x_min, b.x_max), clamp(y1 + r.range(-32, 32), b.y_min, b.y_max));
                Shape::Bar { x1, y1, x2, y2, width: r.range(1, BAR_WIDEST) }
            }
            _ => {
                let (x, y) = (r.range(b.x_min, b.x_max - 1), r.range(b.y_min, b.y_max - 1));
                Shape::Circle { x, y, r: r.range(1, 32) }
            }
        }
    }

    /// A random shape of one of `types` (`randomShapeOf`, then `setup`).
    fn random(types: u32, b: Bounds, r: &mut Rng) -> Shape {
        let offered: Vec<u32> = KINDS.iter().copied().filter(|t| types & t == *t).collect();
        let kind = offered[r.range(0, offered.len() as i32 - 1) as usize];
        Shape::setup(kind, b, r)
    }

    /// One small random change (`shapemutator.cpp` `mutate`).
    fn mutate(&mut self, b: Bounds, r: &mut Rng) {
        let step = |v: i32, r: &mut Rng, d: i32, lo: i32, hi: i32| clamp(v + r.range(-d, d), lo, hi);
        match self {
            Shape::Rectangle { x1, y1, x2, y2 } => {
                if r.range(0, 1) == 0 {
                    *x1 = step(*x1, r, 16, b.x_min, b.x_max - 1);
                    *y1 = step(*y1, r, 16, b.y_min, b.y_max - 1);
                } else {
                    *x2 = step(*x2, r, 16, b.x_min, b.x_max - 1);
                    *y2 = step(*y2, r, 16, b.y_min, b.y_max - 1);
                }
            }
            Shape::RotatedRectangle { x1, y1, x2, y2, angle } => match r.range(0, 2) {
                0 => {
                    *x1 = step(*x1, r, 16, b.x_min, b.x_max);
                    *y1 = step(*y1, r, 16, b.y_min, b.y_max);
                }
                1 => {
                    *x2 = step(*x2, r, 16, b.x_min, b.x_max);
                    *y2 = step(*y2, r, 16, b.y_min, b.y_max);
                }
                _ => *angle = step(*angle, r, 4, 0, 360),
            },
            Shape::Triangle { x1, y1, x2, y2, x3, y3 } => {
                let (x, y) = match r.range(0, 2) {
                    0 => (x1, y1),
                    1 => (x2, y2),
                    _ => (x3, y3),
                };
                *x = step(*x, r, 32, b.x_min, b.x_max);
                *y = step(*y, r, 32, b.y_min, b.y_max);
            }
            Shape::Ellipse { x, y, rx, ry } => match r.range(0, 2) {
                0 => {
                    *x = step(*x, r, 16, b.x_min, b.x_max - 1);
                    *y = step(*y, r, 16, b.y_min, b.y_max - 1);
                }
                1 => *rx = step(*rx, r, 16, 1, b.x_max - 1),
                _ => *ry = step(*ry, r, 16, 1, b.y_max - 1),
            },
            Shape::RotatedEllipse { x, y, rx, ry, angle } => match r.range(0, 3) {
                0 => {
                    *x = step(*x, r, 16, b.x_min, b.x_max - 1);
                    *y = step(*y, r, 16, b.y_min, b.y_max - 1);
                }
                1 => *rx = step(*rx, r, 16, 1, b.x_max - 1),
                2 => *ry = step(*ry, r, 16, 1, b.y_max - 1),
                _ => *angle = step(*angle, r, 16, 0, 360),
            },
            Shape::Circle { x, y, r: radius } => {
                if r.range(0, 1) == 0 {
                    *x = step(*x, r, 16, b.x_min, b.x_max - 1);
                    *y = step(*y, r, 16, b.y_min, b.y_max - 1);
                } else {
                    *radius = step(*radius, r, 16, 1, b.x_max - 1);
                }
            }
            // (an end moved as a rotated rectangle's corner is, or the width by a pixel)
            Shape::Bar { x1, y1, x2, y2, width } => match r.range(0, 2) {
                0 => {
                    *x1 = step(*x1, r, 16, b.x_min, b.x_max);
                    *y1 = step(*y1, r, 16, b.y_min, b.y_max);
                }
                1 => {
                    *x2 = step(*x2, r, 16, b.x_min, b.x_max);
                    *y2 = step(*y2, r, 16, b.y_min, b.y_max);
                }
                _ => *width = step(*width, r, 1, 1, BAR_WIDEST),
            },
        }
    }

    /// The corners of a polygon shape as the library works them out, in
    /// pixels, before they are made whole (`getCornerPoints`, the triangle's
    /// corners, `getPointsOnRotatedEllipse` with 20 points); empty for the
    /// ellipse, the circle and the rectangle along the axes.
    pub fn corners(&self) -> Vec<[f32; 2]> {
        // (the library's own pi, 3.141, kept so that the corners are where its pictures put them)
        const PI: f32 = 3.141;
        match *self {
            Shape::RotatedRectangle { x1, y1, x2, y2, angle } => {
                let (x1, x2, y1, y2) = (x1.min(x2) as f32, x1.max(x2) as f32, y1.min(y2) as f32, y1.max(y2) as f32);
                let (cx, cy) = ((x2 + x1) / 2.0, (y2 + y1) / 2.0);
                let (ox1, ox2, oy1, oy2) = (x1 - cx, x2 - cx, y1 - cy, y2 - cy);
                let rads = angle as f32 * PI / 180.0;
                let (c, s) = (rads.cos(), rads.sin());
                let at = |ox: f32, oy: f32| [ox * c - oy * s + cx, ox * s + oy * c + cy];
                vec![at(ox1, oy1), at(ox2, oy1), at(ox2, oy2), at(ox1, oy2)]
            }
            Shape::Triangle { x1, y1, x2, y2, x3, y3 } => vec![[x1 as f32, y1 as f32], [x2 as f32, y2 as f32], [x3 as f32, y3 as f32]],
            Shape::Bar { x1, y1, x2, y2, width } => {
                // (half the width either side of the line from end to end; a bar whose ends meet lies level)
                let (dx, dy) = ((x2 - x1) as f32, (y2 - y1) as f32);
                let length = dx.hypot(dy);
                let (ux, uy) = if length > 0.0 { (dx / length, dy / length) } else { (1.0, 0.0) };
                let (nx, ny) = (-uy * width as f32 / 2.0, ux * width as f32 / 2.0);
                let (ax, ay, bx, by) = (x1 as f32, y1 as f32, x2 as f32, y2 as f32);
                vec![[ax + nx, ay + ny], [bx + nx, by + ny], [bx - nx, by - ny], [ax - nx, ay - ny]]
            }
            Shape::RotatedEllipse { x, y, rx, ry, angle } => {
                let rads = angle as f32 * (PI / 180.0);
                let (co, si) = (rads.cos(), rads.sin());
                (0..20)
                    .map(|i| {
                        let a = ((360.0f32 / 20.0) * i as f32) * (PI / 180.0);
                        let (crx, cry) = (rx as f32 * a.cos(), ry as f32 * a.sin());
                        [crx * co - cry * si + x as f32, crx * si + cry * co + y as f32]
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// Its scanlines in a picture bounded by `b` (`rasterizer.cpp`
    /// `rasterize`, then `trimScanlines`).
    fn scanlines(&self, b: Bounds, out: &mut Vec<Scanline>) {
        out.clear();
        match *self {
            Shape::Rectangle { x1, y1, x2, y2 } => {
                let (xa, xb, ya, yb) = (x1.min(x2), x1.max(x2), y1.min(y2), y1.max(y2));
                out.extend((ya..=yb).map(|y| Scanline { y, x1: xa, x2: xb }));
            }
            Shape::Ellipse { x, y, rx, ry } => {
                let aspect = rx as f32 / ry as f32;
                for dy in 0..ry {
                    let (ya, yb) = (y - dy, y + dy);
                    if (ya < b.y_min || ya >= b.y_max) && (yb < b.y_min || yb >= b.y_max) {
                        continue;
                    }
                    let v = (((ry * ry - dy * dy) as f32).sqrt() * aspect) as i32;
                    let (xa, xb) = ((x - v).max(b.x_min), (x + v).min(b.x_max - 1));
                    // (the library tests the upper row against x_min, which is y_min here: both 0)
                    if ya >= b.x_min && ya < b.y_max {
                        out.push(Scanline { y: ya, x1: xa, x2: xb });
                    }
                    if yb >= b.y_min && yb < b.y_max && dy > 0 {
                        out.push(Scanline { y: yb, x1: xa, x2: xb });
                    }
                }
            }
            Shape::Circle { x, y, r } => {
                // (the library tries every dx from -r to r and keeps the first and last with dx² + dy² <= r²: those are
                // minus and plus the whole square root of r² - dy², found here at once)
                for dy in -r..=r {
                    let room = (r as i64 * r as i64 - dy as i64 * dy as i64).max(0);
                    let mut m = (room as f64).sqrt() as i64;
                    while m * m > room {
                        m -= 1;
                    }
                    while (m + 1) * (m + 1) <= room {
                        m += 1;
                    }
                    let m = m as i32;
                    out.push(Scanline { y: y + dy, x1: clamp(x - m, b.x_min, b.x_max - 1), x2: clamp(x + m, b.x_min, b.x_max - 1) });
                }
            }
            _ => polygon(&self.corners(), out),
        }
        trim(out, b);
    }
}

/// The scanlines of a polygon (`scanlinesForPolygon`): its corners made
/// whole, its outline drawn by Bresenham's lines, and each row the span
/// from the outline's least x to its greatest.
fn polygon(points: &[[f32; 2]], out: &mut Vec<Scanline>) {
    // (each row's least and greatest x, in a list by row from the lowest: the library's map of sets, kept as its two ends)
    let whole: Vec<[i32; 2]> = points.iter().map(|p| [p[0] as i32, p[1] as i32]).collect();
    let Some(low) = whole.iter().map(|p| p[1]).min() else { return };
    let high = whole.iter().map(|p| p[1]).max().unwrap_or(low);
    let mut rows = vec![(i32::MAX, i32::MIN); (high as i64 - low as i64 + 1) as usize];
    for k in 0..whole.len() {
        bresenham(whole[k], whole[(k + 1) % whole.len()], |x, y| {
            let e = &mut rows[(y - low) as usize];
            *e = (e.0.min(x), e.1.max(x));
        });
    }
    out.extend(rows.into_iter().enumerate().filter(|(_, (a, b))| a <= b).map(|(k, (x1, x2))| Scanline { y: low + k as i32, x1, x2 }));
}

/// The points of Bresenham's line from `a` to `b`, both included (`bresenham`).
fn bresenham(a: [i32; 2], b: [i32; 2], mut point: impl FnMut(i32, i32)) {
    let [mut x1, mut y1] = a;
    let (mut dx, mut dy) = (b[0] - x1, b[1] - y1);
    let (ix, iy) = (dx.signum(), dy.signum());
    dx = dx.abs() << 1;
    dy = dy.abs() << 1;
    point(x1, y1);
    if dx >= dy {
        let mut error = dy - (dx >> 1);
        while x1 != b[0] {
            if error >= 0 && (error != 0 || ix > 0) {
                error -= dx;
                y1 += iy;
            }
            error += dy;
            x1 += ix;
            point(x1, y1);
        }
    } else {
        let mut error = dx - (dy >> 1);
        while y1 != b[1] {
            if error >= 0 && (error != 0 || iy > 0) {
                error -= dy;
                x1 += ix;
            }
            error += dx;
            y1 += iy;
            point(x1, y1);
        }
    }
}

/// Scanlines kept to the bounds (`trimScanlines`): rows outside dropped,
/// and each end held to the columns inside.
fn trim(lines: &mut Vec<Scanline>, b: Bounds) {
    lines.retain(|l| l.y >= b.y_min && l.y < b.y_max && l.x1 <= l.x2);
    for l in lines.iter_mut() {
        l.x1 = clamp(l.x1, b.x_min, b.x_max - 1);
        l.x2 = clamp(l.x2, b.x_min, b.x_max - 1);
    }
}

/// The colour that best fits the picture under `lines`, blended at
/// `alpha` over the canvas (`computeColor`).
fn compute_color(target: &Bitmap, current: &Bitmap, lines: &[Scanline], alpha: u8) -> [u8; 4] {
    if lines.is_empty() {
        return [0; 4];
    }
    let (mut total, mut count) = ([0i64; 3], 0i64);
    let a = (257.0f32 * 255.0 / alpha as f32) as i64;
    for l in lines {
        for x in l.x1..=l.x2 {
            let (t, c) = (target.pixel(x, l.y), current.pixel(x, l.y));
            for k in 0..3 {
                total[k] += (t[k] as i64 - c[k] as i64) * a + c[k] as i64 * 257;
            }
            count += 1;
        }
    }
    let channel = |k: usize| (((total[k] / count) as i32) >> 8).clamp(0, 255) as u8;
    [channel(0), channel(1), channel(2), alpha]
}

/// `colour` painted over `d` (`drawLines`, a pixel of it).
fn blend(d: [u8; 4], colour: [u8; 4]) -> [u8; 4] {
    let a = colour[3] as u32;
    let premultiplied = |c: u8| ((c as u32 | (c as u32) << 8) * a) / 255;
    let s = [premultiplied(colour[0]), premultiplied(colour[1]), premultiplied(colour[2]), a | a << 8];
    let m = 65535u32;
    let aa = (m - s[3]) * 257;
    std::array::from_fn(|k| (((d[k] as u32 * aa + s[k] * m) / m) >> 8) as u8)
}

fn squared(a: [u8; 4], b: [u8; 4]) -> i64 {
    (0..4).map(|k| (a[k] as i64 - b[k] as i64).pow(2)).sum()
}

/// The root mean square difference of two pictures over all four
/// channels, 0 to 1 (`differenceFull`).
fn difference_full(a: &Bitmap, b: &Bitmap) -> f64 {
    let total: i64 = a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)).map(|(p, q)| squared([p[0], p[1], p[2], p[3]], [q[0], q[1], q[2], q[3]])).sum();
    (total as f64 / (a.w as f64 * a.h as f64 * 4.0)).sqrt() / 255.0
}

/// The canvas's score with `colour` painted on `lines`, from its score
/// now (`differencePartial`, the painted pixels worked out in place: see
/// the module's notes).
fn difference_partial(target: &Bitmap, current: &Bitmap, score: f64, lines: &[Scanline], colour: [u8; 4]) -> f64 {
    let count = (target.w * target.h * 4) as f64;
    let mut total = ((score * 255.0) * (score * 255.0) * count) as u64 as i64;
    for l in lines {
        for x in l.x1..=l.x2 {
            let (t, b) = (target.pixel(x, l.y), current.pixel(x, l.y));
            total += squared(t, blend(b, colour)) - squared(t, b);
        }
    }
    (total.max(0) as f64 / count).sqrt() / 255.0
}

/// Sums along each row of the picture and of the canvas's difference from
/// it, so that an opaque shape is coloured and scored in a step a
/// scanline, not a step a pixel ([`Sums::energy`]): exactly what
/// [`compute_color`] and [`difference_partial`] give, in whole numbers.
///
/// Why. Opaque, a shape's colour is the mean of the picture under it, and
/// its pixels' new difference from the picture is a sum of squares about
/// that colour: both are sums of the picture over the shape, and the old
/// difference a sum of the canvas's, so each is two lookups a scanline in
/// a row's running sums. A fit spends nearly all its time scoring shapes
/// (about 150 to 400 a worker a step), each over its pixels, up to a
/// thousand of them; here each costs its rows, a few dozen. Each row's
/// sums of the canvas are worked out again when a shape is painted over
/// it. A shape not opaque blends with what is under it pixel by pixel, and
/// is scored as the library does.
struct Sums {
    /// a row's entries: its pixels and one more
    stride: usize,
    /// the picture's red, green and blue, summed along each row: the entry
    /// `x + stride y` is the sum of row `y`'s pixels from 0 to below `x`
    t: Vec<[u32; 3]>,
    /// the same of what [`squared`] adds for the picture's own pixel
    /// against an opaque colour: r² + g² + b² + (a - 255)²
    q: Vec<u64>,
    /// the same of [`squared`] of the picture's pixel and the canvas's
    e: Vec<u64>,
}

impl Sums {
    fn of(target: &Bitmap, current: &Bitmap) -> Sums {
        let stride = target.w + 1;
        let mut s = Sums { stride, t: vec![[0; 3]; stride * target.h], q: vec![0; stride * target.h], e: vec![0; stride * target.h] };
        for y in 0..target.h {
            let row = stride * y;
            for x in 0..target.w {
                let p = target.pixel(x as i32, y as i32);
                let (i, j) = (row + x, row + x + 1);
                s.t[j] = std::array::from_fn(|k| s.t[i][k] + p[k] as u32);
                s.q[j] = s.q[i] + (0..3).map(|k| (p[k] as u64).pow(2)).sum::<u64>() + (255 - p[3] as u64).pow(2);
            }
            s.repaint(target, current, y);
        }
        s
    }

    /// Row `y`'s sums of the canvas's difference, worked out again.
    fn repaint(&mut self, target: &Bitmap, current: &Bitmap, y: usize) {
        let row = self.stride * y;
        for x in 0..target.w {
            let (t, c) = (target.pixel(x as i32, y as i32), current.pixel(x as i32, y as i32));
            self.e[row + x + 1] = self.e[row + x] + squared(t, c) as u64;
        }
    }

    /// An opaque shape's colour over `lines` and the canvas's score with it
    /// painted, from the score `score` now, for a picture of `pixels`
    /// pixels: [`compute_color`] and then [`difference_partial`], term for
    /// term. Opaque, `compute_color`'s sum is the picture's alone, times
    /// 257; and a pixel's `squared` against the colour, summed, is the sum
    /// of the picture's squares, less twice the colour times the picture's
    /// sum, plus the colour's square for each pixel.
    fn energy(&self, lines: &[Scanline], score: f64, pixels: usize) -> ([u8; 4], f64) {
        let (mut n, mut sum, mut q, mut e) = (0i64, [0i64; 3], 0i64, 0i64);
        for l in lines {
            let row = self.stride * l.y as usize;
            let (a, b) = (row + l.x1 as usize, row + l.x2 as usize + 1);
            n += (l.x2 - l.x1 + 1) as i64;
            for k in 0..3 {
                sum[k] += (self.t[b][k] - self.t[a][k]) as i64;
            }
            q += (self.q[b] - self.q[a]) as i64;
            e += (self.e[b] - self.e[a]) as i64;
        }
        let channel = |k: usize| (((sum[k] * 257 / n) as i32) >> 8).clamp(0, 255) as u8;
        let colour = if n == 0 { [0; 4] } else { [channel(0), channel(1), channel(2), 255] };
        let count = (pixels * 4) as f64;
        let mut total = ((score * 255.0) * (score * 255.0) * count) as u64 as i64;
        total += q - 2 * (0..3).map(|k| colour[k] as i64 * sum[k]).sum::<i64>() + n * (0..3).map(|k| (colour[k] as i64).pow(2)).sum::<i64>() - e;
        (colour, (total.max(0) as f64 / count).sqrt() / 255.0)
    }
}

/// A shape and the canvas's score with it painted (`State`).
#[derive(Clone, Copy, Debug)]
struct State {
    shape: Shape,
    score: f64,
}

/// The pictures a step works on, read only.
struct Board<'a> {
    target: &'a Bitmap,
    current: &'a Bitmap,
    score: f64,
    bounds: Bounds,
    alpha: u8,
    /// the rows' sums, where the shapes are opaque
    sums: Option<&'a Sums>,
}

impl Board<'_> {
    /// The canvas's score with `shape` painted (`defaultEnergyFunction`).
    fn energy(&self, shape: &Shape, lines: &mut Vec<Scanline>) -> f64 {
        shape.scanlines(self.bounds, lines);
        self.scored(lines).1
    }

    /// The colour of a shape over `lines` and the canvas's score with it
    /// painted: by the rows' sums where the shapes are opaque, the same as
    /// pixel by pixel.
    fn scored(&self, lines: &[Scanline]) -> ([u8; 4], f64) {
        if let Some(sums) = self.sums {
            return sums.energy(lines, self.score, self.target.w * self.target.h);
        }
        let colour = compute_color(self.target, self.current, lines, self.alpha);
        (colour, difference_partial(self.target, self.current, self.score, lines, colour))
    }

    /// One worker's shape, of the types `types`: the best of
    /// `candidates + 1` random shapes, hill-climbed (`bestHillClimbState`).
    fn climb(&self, o: Options, types: u32, r: &mut Rng) -> State {
        let mut lines = Vec::new();
        // (`bestRandomState`: the first shape is made and scored, and replaced by the loop's first)
        let first = Shape::random(types, self.bounds, r);
        let mut best = State { shape: first, score: self.energy(&first, &mut lines) };
        for i in 0..=o.candidates {
            let shape = Shape::random(types, self.bounds, r);
            let score = self.energy(&shape, &mut lines);
            if i == 0 || score < best.score {
                best = State { shape, score };
            }
        }
        // (`hillClimb`: mutate, keep a mutation that scores better, and stop after `mutations` in a row that do not)
        let mut s = best;
        let mut age = 0;
        while age < o.mutations {
            let undo = s;
            s.shape.mutate(self.bounds, r);
            s.score = self.energy(&s.shape, &mut lines);
            if s.score >= best.score {
                s = undo;
                age += 1;
            } else {
                best = s;
                age = 0;
            }
        }
        best
    }
}

/// A picture fitted with shapes: the canvas's first colour (the picture's
/// mean), then each shape with its colour (red, green, blue, alpha),
/// painted in order, and the canvas's score after each. With what a fit
/// is continued from: the options, the steps taken (a step whose best
/// shape did not lower the score adds none), the canvas and its score.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub w: usize,
    pub h: usize,
    pub background: [u8; 4],
    pub shapes: Vec<(Shape, [u8; 4])>,
    pub scores: Vec<f64>,
    options: Options,
    steps: u64,
    current: Bitmap,
    score: f64,
}

/// The library's `getAverageImageColor`.
fn average(image: &Bitmap) -> [u8; 4] {
    let n = (image.w * image.h).max(1) as u64;
    let mut total = [0u64; 3];
    for p in image.rgba.chunks_exact(4) {
        for k in 0..3 {
            total[k] += p[k] as u64;
        }
    }
    [(total[0] / n) as u8, (total[1] / n) as u8, (total[2] / n) as u8, 255]
}

impl Fitted {
    /// `target` fitted with `count` shapes by `options`: continued from
    /// `from` where it is a fit of the same picture and options (a fit's
    /// first shapes do not depend on how many follow), and cut short where
    /// that has more. Each step's workers are shared out over `threads`.
    /// Between shapes it stops if its build is cancelled
    /// (`crate::progress::check`).
    pub fn of(target: &Bitmap, count: usize, options: Options, from: Option<&Fitted>, threads: Threads) -> Result<Fitted, String> {
        Fitted::fit(target, count, options, from, threads, true)
    }

    /// [`Fitted::of`], opaque shapes scored by the rows' sums ([`Sums`])
    /// where `by_rows`, and pixel by pixel otherwise, as the library does:
    /// the same fit either way, which a test holds it to.
    fn fit(target: &Bitmap, count: usize, options: Options, from: Option<&Fitted>, threads: Threads, by_rows: bool) -> Result<Fitted, String> {
        target.check()?;
        let o = options.checked()?;
        if count > MOST_SHAPES {
            return Err(format!("{count} shapes asked, more than the {MOST_SHAPES} a fit makes"));
        }
        let same = from.filter(|f| f.w == target.w && f.h == target.h && f.options == o);
        if let Some(f) = same.filter(|f| f.shapes.len() >= count) {
            // (a shorter fit: its canvas is painted again from its shapes, in order)
            let mut current = Bitmap::filled(f.w, f.h, f.background);
            let bounds = Bounds { x_min: 0, y_min: 0, x_max: f.w as i32, y_max: f.h as i32 };
            let mut lines = Vec::new();
            for (shape, colour) in &f.shapes[..count] {
                shape.scanlines(bounds, &mut lines);
                for l in &lines {
                    for x in l.x1..=l.x2 {
                        current.set(x, l.y, blend(current.pixel(x, l.y), *colour));
                    }
                }
            }
            let score = if count == 0 { difference_full(target, &current) } else { f.scores[count - 1] };
            // (the steps it took to reach `count` shapes are not kept, so a fit cut short is not continued)
            return Ok(Fitted { shapes: f.shapes[..count].to_vec(), scores: f.scores[..count].to_vec(), current, score, steps: u64::MAX, ..f.clone() });
        }
        let mut fitted = match same.filter(|f| f.steps != u64::MAX) {
            Some(f) => f.clone(),
            None => {
                let background = average(target);
                let current = Bitmap::filled(target.w, target.h, background);
                let score = difference_full(target, &current);
                Fitted { w: target.w, h: target.h, background, shapes: Vec::new(), scores: Vec::new(), options: o, steps: 0, current, score }
            }
        };
        let bounds = Bounds { x_min: 0, y_min: 0, x_max: target.w as i32, y_max: target.h as i32 };
        let mut lines = Vec::new();
        // (a step that adds no shape still counts; a picture no shape improves stops after as many such steps as shapes asked)
        let mut idle = 0;
        let mut sums = (by_rows && o.alpha == 255).then(|| Sums::of(target, &fitted.current));
        let mut rows = Vec::new();
        while fitted.shapes.len() < count && idle < count {
            crate::progress::check();
            let step = fitted.steps;
            fitted.steps += 1;
            let board = Board { target, current: &fitted.current, score: fitted.score, bounds, alpha: o.alpha, sums: sums.as_ref() };
            let types = types_at(o.shape_types, fitted.shapes.len());
            let states = threads.map(o.workers as usize, 1, |k| {
                let mut r = Rng { seed: mix(o.seed as u64, step.wrapping_mul(o.workers as u64) + k as u64), n: 0 };
                board.climb(o, types, &mut r)
            });
            // (`std::min_element`: the first of the lowest)
            let Some(best) = states.iter().copied().reduce(|a, b| if b.score < a.score { b } else { a }) else { break };
            best.shape.scanlines(bounds, &mut lines);
            let (colour, score) = board.scored(&lines);
            if score >= fitted.score {
                idle += 1;
                continue;
            }
            for l in &lines {
                for x in l.x1..=l.x2 {
                    fitted.current.set(x, l.y, blend(fitted.current.pixel(x, l.y), colour));
                }
            }
            if let Some(sums) = sums.as_mut() {
                rows.clear();
                rows.extend(lines.iter().map(|l| l.y as usize));
                rows.sort_unstable();
                rows.dedup();
                for &y in &rows {
                    sums.repaint(target, &fitted.current, y);
                }
            }
            fitted.score = score;
            fitted.shapes.push((best.shape, colour));
            fitted.scores.push(score);
            crate::progress::reached(fitted.shapes.len(), count);
        }
        Ok(fitted)
    }

    /// The canvas as painted.
    pub fn canvas(&self) -> &Bitmap {
        &self.current
    }

    /// The options it was fitted by.
    pub fn options(&self) -> Options {
        self.options
    }

    /// A fit of a `w` by `h` picture that is `shapes` on `background` as
    /// given, not searched for: for a test that needs a layout it knows,
    /// such as a mirrored one, which a search never makes exactly. Its
    /// canvas is the background alone (no test reads it).
    #[cfg(test)]
    pub(crate) fn drawn(w: usize, h: usize, background: [u8; 4], shapes: Vec<(Shape, [u8; 4])>) -> Fitted {
        let options = Options { shape_types: TYPES.iter().fold(0, |m, t| m | t), alpha: 255, candidates: 1, mutations: 1, seed: 0, workers: 1 };
        Fitted { w, h, background, scores: vec![0.0; shapes.len()], shapes, options, steps: u64::MAX, current: Bitmap::filled(w, h, background), score: 0.0 }
    }
}

/// The scanlines of `shape` in a picture `w` by `h` (the bounds a fit uses).
pub fn scanlines_of(shape: &Shape, w: usize, h: usize) -> Vec<Scanline> {
    let mut lines = Vec::new();
    shape.scanlines(Bounds { x_min: 0, y_min: 0, x_max: w as i32, y_max: h as i32 }, &mut lines);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test picture: a red disc and a blue band on yellow, with a
    /// gradient across, `w` by `h`.
    fn picture(w: usize, h: usize) -> Bitmap {
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f64 / w as f64, y as f64 / h as f64);
                let c = if (fx - 0.4).hypot(fy - 0.45) < 0.2 { [200, 30, 40] } else if (fx + fy - 1.2).abs() < 0.08 { [30, 60, 200] } else { [230, 200, (60.0 + 120.0 * fx) as u8] };
                rgba.extend([c[0], c[1], c[2], 255]);
            }
        }
        Bitmap { w, h, rgba }
    }

    fn opaque(types: u32) -> Options {
        Options { shape_types: types, alpha: 255, candidates: 20, mutations: 40, ..Options::LIBRARY }
    }

    /// The same picture and options fit the same shapes on one thread and
    /// on several; a fit continued from a shorter one is the fit made
    /// whole, and one cut short is its first shapes.
    #[test]
    fn a_fit_is_the_same_on_any_threads_continued_or_cut_short() {
        let p = picture(64, 48);
        let o = opaque(ROTATED_RECTANGLE | TRIANGLE | ROTATED_ELLIPSE);
        let one = Fitted::of(&p, 30, o, None, Threads::ONE).unwrap();
        let many = Fitted::of(&p, 30, o, None, Threads::forced(4)).unwrap();
        assert_eq!(one, many);
        let short = Fitted::of(&p, 12, o, None, Threads::forced(3)).unwrap();
        assert_eq!(short.shapes[..], one.shapes[..12]);
        assert_eq!(Fitted::of(&p, 30, o, Some(&short), Threads::forced(2)).unwrap(), one);
        let cut = Fitted::of(&p, 12, o, Some(&one), Threads::ONE).unwrap();
        assert_eq!((&cut.shapes, &cut.current), (&short.shapes, &short.current));
    }

    /// Opaque shapes scored by the rows' sums make the same fit, shape for
    /// shape and score for score, as scored pixel by pixel as the library
    /// does, for every shape type and on random pictures with their own
    /// alpha (so that the picture's alpha term counts); continued from a
    /// shorter fit too, where the sums start from a painted canvas.
    #[test]
    fn opaque_shapes_scored_by_rows_fit_as_scored_by_pixels() {
        for seed in 0..6u64 {
            let (w, h) = (40 + (mix(seed, 1) % 50) as usize, 30 + (mix(seed, 2) % 50) as usize);
            let p = if seed % 2 == 0 { picture(w, h) } else { Bitmap { w, h, rgba: (0..w * h * 4).map(|i| (mix(seed, 10 + i as u64 / 4) >> (8 * (i % 4))) as u8).collect() } };
            let types = if seed < 3 { TYPES[seed as usize * 2] | TYPES[seed as usize * 2 + 1] } else if seed == 3 { BAR } else { KINDS.iter().fold(0, |m, t| m | t) };
            let o = Options { seed: seed as u32, ..opaque(types) };
            let rows = Fitted::fit(&p, 25, o, None, Threads::forced(3), true).unwrap();
            let pixels = Fitted::fit(&p, 25, o, None, Threads::ONE, false).unwrap();
            assert_eq!(rows, pixels, "seed {seed}");
            let short = Fitted::fit(&p, 10, o, None, Threads::ONE, false).unwrap();
            assert_eq!(Fitted::fit(&p, 25, o, Some(&short), Threads::ONE, true).unwrap(), pixels, "seed {seed}, continued");
        }
    }

    /// The library's behaviour: each shape lowers the score, which falls
    /// steeply at first and then slowly (the same picture fitted at 256
    /// pixels by geometrize-lib with these shapes falls the same way: a
    /// third of the way down by its 20th shape, and on down by its 200th);
    /// opaque shapes are painted in exactly their colour, the mean of the
    /// picture under them.
    #[test]
    fn the_score_falls_with_every_shape_and_opaque_shapes_are_their_colour() {
        let p = picture(128, 96);
        for types in KINDS {
            let f = Fitted::of(&p, 60, opaque(types), None, Threads::available()).unwrap();
            let start = difference_full(&p, &Bitmap::filled(p.w, p.h, f.background));
            assert!(f.scores.windows(2).all(|w| w[1] < w[0]), "type {types}: {:?}", f.scores);
            assert!(f.scores[0] < start);
            assert!(f.scores[59] < 0.6 * start, "type {types}: from {start} to {}", f.scores[59]);
            let mut lines = Vec::new();
            let bounds = Bounds { x_min: 0, y_min: 0, x_max: p.w as i32, y_max: p.h as i32 };
            let (last, colour) = f.shapes[59];
            last.scanlines(bounds, &mut lines);
            for l in &lines {
                for x in l.x1..=l.x2 {
                    assert_eq!(f.current.pixel(x, l.y), colour);
                }
            }
        }
    }

    /// Hostile sizes and options are refused before any work, and edge
    /// sizes (a pixel, a line, odd sizes) fit without fault.
    #[test]
    fn hostile_sizes_and_options_are_refused_and_edge_sizes_fit() {
        let o = opaque(TRIANGLE | CIRCLE);
        for (w, h, len) in [(0, 5, 0), (5, 0, 0), (MOST_SIDE + 1, 1, (MOST_SIDE + 1) * 4), (1100, 1100, 1100 * 1100 * 4), (4, 4, 63), (4, 4, 65)] {
            assert!(Fitted::of(&Bitmap { w, h, rgba: vec![0; len] }, 3, o, None, Threads::ONE).is_err(), "{w} by {h}, {len} bytes");
        }
        let p = picture(9, 7);
        for bad in [Options { shape_types: 0, ..o }, Options { shape_types: 128, ..o }, Options { alpha: 0, ..o }, Options { candidates: 0, ..o }, Options { mutations: 5000, ..o }, Options { workers: 0, ..o }] {
            assert!(Fitted::of(&p, 3, bad, None, Threads::ONE).is_err(), "{bad:?}");
        }
        assert!(Fitted::of(&p, MOST_SHAPES + 1, o, None, Threads::ONE).is_err());
        for (w, h) in [(1, 1), (1, 9), (9, 1), (2, 2), (3, 17), (31, 2)] {
            for types in KINDS {
                let p = picture(w, h);
                let f = Fitted::of(&p, 5, Options { shape_types: types, ..o }, None, Threads::ONE).unwrap();
                assert!(f.shapes.len() <= 5);
            }
        }
        // (a flat picture: no shape lowers the score, and the fit ends with none)
        let flat = Bitmap::filled(16, 16, [10, 20, 30, 255]);
        assert!(Fitted::of(&flat, 10, o, None, Threads::ONE).unwrap().shapes.is_empty());
    }

    /// Random pictures and random options in range, many seeds: every fit
    /// ends, every scanline lies inside the picture, and the score never
    /// rises.
    #[test]
    fn random_pictures_and_options_fit_inside_the_picture() {
        for seed in 0..40u64 {
            let n = |k: u64, m: u64| mix(seed, k) % m;
            let (w, h) = (1 + n(1, 70) as usize, 1 + n(2, 70) as usize);
            let rgba: Vec<u8> = (0..w * h * 4).map(|i| if i % 4 == 3 { 255 } else { mix(seed, 100 + i as u64) as u8 }).collect();
            let o = Options { shape_types: 1 + n(3, 127) as u32, alpha: 1 + n(4, 255) as u8, candidates: 1 + n(5, 30) as u32, mutations: 1 + n(6, 30) as u32, seed: n(7, 1 << 31) as u32, workers: 1 + n(8, 6) as u32 };
            let p = Bitmap { w, h, rgba };
            let f = Fitted::of(&p, 1 + n(9, 25) as usize, o, None, Threads::forced(3)).unwrap();
            assert!(f.scores.windows(2).all(|s| s[1] < s[0]), "seed {seed}");
            let bounds = Bounds { x_min: 0, y_min: 0, x_max: w as i32, y_max: h as i32 };
            let mut lines = Vec::new();
            for (s, _) in &f.shapes {
                s.scanlines(bounds, &mut lines);
                assert!(lines.iter().all(|l| l.y >= 0 && (l.y as usize) < h && l.x1 >= 0 && l.x1 <= l.x2 && (l.x2 as usize) < w), "seed {seed}: {s:?}");
            }
        }
    }
}
