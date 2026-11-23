//! A tall arched Cathedral window's own tracery (see [`super::Window`]):
//! recursive Gothic tracery, the arch split in two and again, a roundel
//! over each two, the rose in the first, lancets the last; and the
//! lancets' slots, the regions a picture may fill. Kept apart from
//! `cathedral.rs`, the rose, which is near the length a file may have.

use super::*;

/// An arch of a window's tracery, in cells: its middle `x`, half width
/// `w`, springing `y`, its head two arcs of radius `r` struck from the
/// springing line (`r = w` a semicircle, `r = 2w` equilateral), its shaft
/// straight down from the springing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arch {
    pub x: f64,
    pub w: f64,
    pub y: f64,
    pub r: f64,
}

impl Arch {
    /// How far `p` is outside the arch: its shaft's sides below the
    /// springing, the two arcs above.
    pub fn outside(&self, p: DVec2) -> f64 {
        let u = p.x - self.x;
        if p.y <= self.y {
            return u.abs() - self.w;
        }
        let k = self.r - self.w;
        DVec2::new(u + k, p.y - self.y).length().max(DVec2::new(u - k, p.y - self.y).length()) - self.r
    }

    /// The arch's two halves, each a like arch half as wide on the same
    /// springing, touching at its middle (geometric tracery: Havemann and
    /// Fellner, "Generative parametric design of Gothic window tracery",
    /// 2004).
    fn halves(&self) -> [Arch; 2] {
        let w = self.w / 2.0;
        [Arch { x: self.x - w, w, y: self.y, r: self.r / 2.0 }, Arch { x: self.x + w, w, y: self.y, r: self.r / 2.0 }]
    }

    /// The roundel over the two halves: touching both their heads outside
    /// and the arch's inside, its middle on the arch's middle line. Its
    /// height above the springing and its radius, from the two tangencies
    /// `|c - a| = R - rho` and `|c - b| = R / 2 + rho` with `a` and `b`
    /// the arcs' centres.
    fn roundel(&self) -> (f64, f64) {
        let (big, small) = (self.r, self.r / 2.0);
        let a = big - self.w;
        let rho = (big * big - small * small - a * a + small * small) / (2.0 * (big + small));
        (((big - rho).powi(2) - a * a).max(0.0).sqrt(), rho)
    }
}

/// A light's interior that a picture may fill: the user (2026-11-23)
/// wants real lights' scenes, drawn by the Pictorial family, in the
/// tracery this subject draws by rule. Its glass is inside `arch` (in the
/// canvas's cells, y up from its bottom row), `border` in from its
/// outline and above `sill`. Until a picture fills it, it is glazed with
/// [`mosaic`] inside a border. The lights of one window can take one
/// scene across all of them behind the mullions (each slot shows the part
/// of the scene behind it) or a picture each: `index` counts them from
/// the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub index: u32,
    pub arch: Arch,
    pub border: f64,
    pub sill: f64,
}

impl Slot {
    /// Whether the middle of cell `(x, y)` of the canvas is in the slot's
    /// glass, inside its border.
    pub fn contains(&self, x: usize, y: usize) -> bool {
        let p = DVec2::new(x as f64 + 0.5, y as f64 + 0.5);
        self.arch.outside(p) + self.border < 0.0 && p.y > self.sill + self.border
    }
}

/// A tall arched window's tracery (see [`Window::Lancets`]): its arch
/// split in two again and again, a roundel over each two halves, the rose
/// in the first, the lancets the last halves.
pub(super) struct Tracery {
    main: Arch,
    depth: u32,
    stone: f64,
    /// the rose in the first roundel
    rose: Plan,
    /// what each later level's roundels hold
    figures: [Option<(Medallion, u32)>; 4],
    piece: f64,
}

/// The stone round a tracery's halves and roundels at `level`: two
/// stones where the arch first splits, one below.
fn bar(level: u32, s: f64) -> f64 {
    if level == 0 { 2.0 * s } else { s }
}

impl Tracery {
    /// The tracery of a tall arch whose own arch is `main`, its rose of
    /// `design` (see [`Window::Lancets`]): as many splits as keep each
    /// lancet 13 cells across or more, up to three (eight lancets).
    pub(super) fn of(main: Arch, design: &Design, s: f64, piece: f64) -> Tracery {
        let depth = (0..=3u32).rev().find(|&d| main.w / f64::from(1 << d) >= 6.5).unwrap_or(0);
        let rho = main.roundel().1;
        let rose = plan(design, rho, s);
        let mut figures = [None; 4];
        let mut arch = main;
        for (level, figure) in figures.iter_mut().enumerate() {
            arch = arch.halves()[0];
            let g = arch.roundel().1 - bar(level as u32 + 1, s) / 2.0;
            *figure = [6, 4].into_iter().find(|&k| { let (r, b) = crown_of(g, k); shows(r - 0.5) && shows(b - 0.5) }).map(|k| (Medallion::Crown, k)).or_else(|| shows(lobe(g, 4)).then_some((Medallion::Foiled, 4)));
        }
        Tracery { main, depth, stone: s, rose, figures, piece }
    }

    /// The lancets' slots, from the left, in the canvas's cells about
    /// its middle `centre`.
    fn slots(&self, centre: f64, bottom: f64) -> Vec<Slot> {
        let n = 1u32 << self.depth;
        let w = self.main.w / f64::from(n);
        let b = if self.depth == 0 { 0.0 } else { bar(self.depth - 1, self.stone) };
        (0..n).map(|i| {
            let arch = Arch { x: centre + self.main.x - self.main.w + w * (2 * i + 1) as f64, w, y: self.main.y + bottom, r: self.main.r / f64::from(n) };
            Slot { index: i, arch, border: b / 2.0 + border(w - b / 2.0), sill: bottom + self.stone / 2.0 }
        }).collect()
    }

    /// What a place `p` is, its `x` from the window's middle line
    /// (never negative: the place's mirror image on the right) and `y`
    /// up from its bottom, `side` 1 where the place was right of the
    /// middle.
    pub(super) fn hit(&self, p: DVec2, side: u32) -> Hit {
        let s = self.stone;
        let mut arch = self.main;
        let mut open = (s / 2.0 - p.y).max(arch.outside(p));
        let mut node = 1u32;
        for level in 0..self.depth {
            let b = bar(level, s);
            let half = arch.halves()[(p.x >= arch.x) as usize];
            let into = half.outside(p);
            if into < 0.0 {
                open = open.max(into + b / 2.0);
                node = 2 * node + (p.x >= arch.x) as u32;
                arch = half;
                continue;
            }
            let (c, rho) = arch.roundel();
            let e = p - DVec2::new(arch.x, arch.y + c);
            let ring = 9 + level as usize;
            if e.length() < rho {
                let found = if level == 0 {
                    // (the rose is its own mirror image: drawn from the place, not its image on the right)
                    rose_hit(&self.rose, DVec2::new(if side == 1 { e.x } else { -e.x }, e.y), self.piece)
                } else {
                    medallion_hit(rho - b / 2.0, self.figures[level as usize - 1], ring, 2 * node + side, e)
                };
                let open = open.max(found.open);
                return if open >= 0.0 { Hit::stone(open) } else { Hit { open, ..found } };
            }
            // the spandrels: above the roundel, beside it each side, and under it between the halves' heads
            let spandrel = open.max(b / 2.0 - into).max(b / 2.0 - (e.length() - rho));
            if spandrel >= 0.0 {
                return Hit::stone(spandrel);
            }
            let (top, low) = (c.atan2(arch.r - arch.w), (-c).atan2(arch.r / 2.0));
            let a = e.y.atan2(e.x.abs());
            let region = if a > top { 0 } else if a < low { 2 } else { 1 };
            let beside = if region == 1 { 1 + (e.x > 0.0) as u32 } else { 0 };
            let side = if level == 0 && region != 1 { 0 } else { side };
            return Hit { open: spandrel, lead: f64::INFINITY, code: code(role::SPANDREL, ring, region, false), piece: key(ring, role::SPANDREL, 4 * region + beside, node, side) };
        }
        // a lancet: its border, a piece each side, and its slot inside, glazed with the mosaic until a picture fills it
        if open >= 0.0 {
            return Hit::stone(open);
        }
        const RING: usize = 13;
        let b = if self.depth == 0 { 0.0 } else { bar(self.depth - 1, s) };
        let edge = border(arch.w - b / 2.0);
        let odd = node % 2 == 1;
        let lside = (p.x > arch.x) as u32;
        if open > -edge {
            return Hit { open, lead: open + edge, code: code(role::BORDER, RING, 0, odd), piece: key(RING, role::BORDER, lside, node, side) };
        }
        let slot = |l: DVec2| { let q = DVec2::new(arch.x + l.y, l.x + s / 2.0 + edge); -(arch.outside(q) + b / 2.0 + edge).max(s / 2.0 + edge - q.y) };
        let (m, part, (i, j)) = mosaic(DVec2::new(p.y - s / 2.0 - edge, p.x - arch.x), pitch(self.piece), slot);
        // (the diamonds on the middle line one colour, those beside it another, the roundels a third: a pattern)
        let (role, sub) = match part { 1 => (role::MOSAIC, (i / 2).rem_euclid(2) as u32), 2 => (role::LANCET, 1 + (j != 0) as u32), _ => (role::LANCET, 0) };
        Hit { open, lead: m.min(-open - edge), code: code(role, RING, sub, odd), piece: key(RING, role, part + 4 * (i + 8).max(0) as u32, node * 64 + (j + 32).max(0) as u32, side) }
    }
}

/// A lancet's border, inside its stone, for glass `hw` cells either side
/// of its middle: a band of glass a quarter of that, 3 to 5 cells, where
/// the lancet is 15 across or more; else none.
fn border(hw: f64) -> f64 {
    if hw >= 7.5 { (0.25 * hw).clamp(3.0, 5.0) } else { 0.0 }
}

/// The arch of an arched canvas, in its cells from its middle and bottom:
/// its half width the canvas's, its arcs fitted through its top and the
/// row where it is half as wide (a pointed head narrows slowly at first,
/// so its springing is not where the rows first narrow): with `d` the
/// height of the top above the springing and `e` that of the half-width
/// row, `d^2 = 2Rw - w^2` and `e^2 = Rw - w^2/4`, the arcs' radius `R`
/// found by halving from `d - e`, the gap measured, which grows with `R`;
/// a semicircle where the head is that round or rounder.
pub(super) fn arch_of(canvas: &Canvas, place: &Place) -> Arch {
    let (cw, ch) = (canvas.w, canvas.h);
    let w = place.half;
    let width = |y: usize| (0..cw).filter(|&x| canvas.inside[x + cw * y]).count() as f64;
    let bottom = place.bottom as usize;
    let top = place.tall * w;
    let half_row = (bottom..ch).find(|&y| width(y) > 0.0 && width(y) <= w).map_or(top, |y| (y - bottom) as f64 + 0.5);
    let gap = |r: f64| (2.0 * r * w - w * w).sqrt() - (r * w - w * w / 4.0).sqrt();
    let target = top - half_row;
    let r = if target <= gap(w) {
        w
    } else {
        let (mut lo, mut hi) = (w, 40.0 * w);
        for _ in 0..60 {
            let mid = (lo + hi) / 2.0;
            if gap(mid) < target { lo = mid } else { hi = mid }
        }
        lo
    };
    Arch { x: 0.0, w, y: top - (2.0 * r * w - w * w).sqrt(), r }
}

/// The slots of a cathedral window's lights (see [`Slot`]), in the
/// canvas's cells: a tall arched window's lancets; none for a rose alone.
pub fn slots(canvas: &Canvas, glass: &crate::glass::Glass) -> Vec<Slot> {
    let Some(place) = Place::of(canvas) else { return Vec::new() };
    if canvas.outline != Outline::Arched || place.tall <= 2.2 || glass.window != Window::Lancets {
        return Vec::new();
    }
    let s = stone(glass.lead) + (canvas.orders.max(1) - 1) as f64;
    Tracery::of(arch_of(canvas, &place), &Design::of(glass.seed), s, glass.piece.max(4) as f64).slots(place.centre, place.bottom)
}
