//! A rose window, laid out from the measured roses of
//! brickloft-notes/windows-research/report.md (section 2, and the recipe of
//! 5.2a): a centre roundel, rings of compartments divided by spokes, the
//! spokes doubling or staying the same from one ring to the next, and the
//! outer ring's compartments ending in petals or running straight to the
//! rim as a wheel's do.
//!
//! The rings and spokes are a preset's, measured by program on photographs
//! of three cathedral roses (report 4.4 and 5.2a), and held to what the
//! window's size has room for: each compartment at least [`LEAST_ARC`]
//! cells round its inner edge, so that it keeps one piece and its lead,
//! and each ring at least [`LEAST_RING`] deep. Where a ring has no room for
//! its spokes they are halved, keeping the doubling outward, and where it
//! has none for half of them, or is too shallow, it is joined to the ring
//! beside it ("at small R, drop a ring rather than squeezing the spokes",
//! 5.2a). So a rose grows more rings and spokes as the window grows, until
//! at its preset's own size it has them all (the user, 2026-11-20: "The
//! illustration should become more detailed as the window absolute size
//! becomes larger").
//!
//! Inside the stone: a centre roundel with a band round it and a boss, and
//! a rosette of petals once it is large enough; in each compartment a
//! ground, alternating between two colours round the ring (5.2a step 6),
//! and a medallion where the compartment has room for one (step 6, "one
//! figure in each compartment", which at brick scale is a roundel), with a
//! core of its own in a large one; and in a petal rose, a jewel in each
//! spandrel between two petals where there is room (step 5).

use std::f64::consts::TAU;

use glam::DVec2;

/// A rose's rings and spokes, as measured (report 4.4, 5.2a).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// Paris, Notre-Dame north (c.1250): rings at 0.12, 0.25, 0.50 and
    /// 0.83 of the radius, with 8, 16, 32 and 32 spokes.
    Paris,
    /// Chartres north (c.1230): rings at 0.2, 0.55 and 0.9, with 12, 12 and
    /// 24 spokes, the last a narrow band at the rim.
    Chartres,
    /// York, south transept (stone c.1250): a small centre to 0.13, then 12
    /// spokes to 0.53 and 24 to the rim.
    York,
}

/// The save words of the presets, alphabetical.
pub const PRESETS: [(Preset, &str); 3] = [(Preset::Chartres, "chartres"), (Preset::Paris, "paris"), (Preset::York, "york")];

/// How the outer ring's compartments end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tracery {
    /// Each in an outward foil, cusped at the spokes, with a jewel in the
    /// spandrel between two (report 5.2a, "for petals").
    Petal,
    /// Straight to the rim: spokes alone (report 5.2a, "for a wheel
    /// window, keep the spokes").
    Wheel,
}

/// The save words of the traceries.
pub const TRACERIES: [(Tracery, &str); 2] = [(Tracery::Petal, "petal"), (Tracery::Wheel, "wheel")];

/// A preset's ring boundaries as fractions of the radius, the centre
/// roundel's first and the rim (1) last, and each ring's spokes.
fn measured(preset: Preset) -> (&'static [f64], &'static [u32]) {
    match preset {
        Preset::Paris => (&[0.12, 0.25, 0.50, 0.83, 1.0], &[8, 16, 32, 32]),
        Preset::Chartres => (&[0.2, 0.55, 0.9, 1.0], &[12, 12, 24]),
        Preset::York => (&[0.13, 0.53, 1.0], &[12, 24]),
    }
}

/// Each ring's spokes as a preset was measured, inside out.
pub fn spokes_of(preset: Preset) -> &'static [u32] {
    measured(preset).1
}

/// The least a compartment measures round its inner edge, in cells: one
/// piece and its lead (report 5.2a: "cap each ring's spoke count at about
/// 2 pi times the ring's inner radius over 6").
pub const LEAST_ARC: f64 = 6.0;
/// The least depth of a ring, in cells: a stone circle of 2 and a piece
/// of 4 inside it.
pub const LEAST_RING: f64 = 6.0;
/// The least radius of the centre roundel: under 3 it is all stone.
pub const LEAST_CENTRE: f64 = 3.0;

/// A ring of compartments: from `inner` to `outer` cells from the middle,
/// `spokes` of them round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub inner: f64,
    pub outer: f64,
    pub spokes: u32,
}

/// What a rose of a preset has room for at a radius: its centre roundel's
/// radius and its rings, inside out.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub centre: f64,
    pub rings: Vec<Ring>,
}

impl Layout {
    /// Each ring's spokes, inside out.
    pub fn spokes(&self) -> Vec<u32> {
        self.rings.iter().map(|r| r.spokes).collect()
    }

    /// How much detail: the compartments of every ring together.
    pub fn compartments(&self) -> u32 {
        self.rings.iter().map(|r| r.spokes).sum()
    }
}

/// The spokes each ring keeps, inside out: its own, halved while there is
/// no room for them round its inner edge, so long as half is still a
/// whole number, at least 4 and at least the ring inside has; or the first
/// ring that has no room even so, or is too shallow (`Err`).
fn fitted(rings: &[Ring]) -> Result<Vec<u32>, usize> {
    let mut kept = Vec::with_capacity(rings.len());
    let mut least = 4;
    for (k, ring) in rings.iter().enumerate() {
        let room = TAU * ring.inner / LEAST_ARC;
        let mut n = ring.spokes;
        while n as f64 > room && n % 2 == 0 && n / 2 >= least {
            n /= 2;
        }
        if n as f64 > room || ring.outer - ring.inner < LEAST_RING {
            return Err(k);
        }
        least = n;
        kept.push(n);
    }
    Ok(kept)
}

/// The layout of a rose of `preset` of `radius` cells (see the module's
/// notes). A ring without room is joined to the ring outside it where it is
/// the first, and to the ring inside it otherwise; a rose left with one
/// ring keeps the fewest spokes its halving reaches and widens its centre
/// until they have room, the simplest rose there is.
pub fn layout(preset: Preset, radius: f64) -> Layout {
    let (bounds, spokes) = measured(preset);
    let centre = (bounds[0] * radius).max(LEAST_CENTRE);
    let mut rings: Vec<Ring> = (0..spokes.len()).map(|k| Ring { inner: (bounds[k] * radius).max(centre), outer: (bounds[k + 1] * radius).max(centre), spokes: spokes[k] }).collect();
    loop {
        match fitted(&rings) {
            Ok(kept) => {
                for (ring, n) in rings.iter_mut().zip(kept) {
                    ring.spokes = n;
                }
                return Layout { centre, rings };
            }
            Err(_) if rings.len() == 1 => {
                let mut n = rings[0].spokes;
                while n % 2 == 0 && n / 2 >= 4 {
                    n /= 2;
                }
                let centre = (n as f64 * LEAST_ARC / TAU).max(centre).min(radius - LEAST_RING.min(radius / 2.0));
                return Layout { centre, rings: vec![Ring { inner: centre, outer: radius, spokes: n }] };
            }
            Err(0) => {
                rings[1].inner = rings[0].inner;
                rings.remove(0);
            }
            Err(k) => {
                rings[k - 1].outer = rings[k].outer;
                rings.remove(k);
            }
        }
    }
}

/// The least radius at which a rose of `preset` has every ring and spoke
/// it was measured with, in whole cells.
pub fn full_from(preset: Preset) -> i32 {
    let (_, spokes) = measured(preset);
    (1..1000).find(|&r| layout(preset, r as f64).spokes() == spokes).unwrap_or(1000)
}

/// What a cell of a rose is: stone, or glass of a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Stone,
    /// The centre roundel's band, ground, boss and rosette.
    Band,
    Ground,
    Boss,
    Rosette,
    /// A spandrel's jewel between two petals, and the spandrel's glass
    /// round it.
    Jewel,
    Spandrel,
    /// In ring `0`: a compartment's ground (which of two colours, `1`), a
    /// medallion, a medallion's core.
    Field(usize, usize),
    Medallion(usize),
    Core(usize),
}

/// A cell of a rose: its part; where it lies in the one compartment its
/// compartment repeats, mirrored into its right half (in cells, x along
/// the compartment's middle line outward); which way the drawing runs
/// there; which copy of the compartment it is in; and whether it is in the
/// first copy's right half, where its pieces are laid out (see
/// [`super::cut`]).
#[derive(Clone, Copy, Debug)]
pub struct RoseCell {
    pub part: Part,
    pub at: DVec2,
    pub along: DVec2,
    pub copy: u32,
    pub canon: bool,
}

/// A rose drawn at a radius: its layout, how it ends, and how wide its
/// stone is.
pub struct Rose {
    pub layout: Layout,
    pub tracery: Tracery,
    pub stone: f64,
    pub radius: f64,
    /// petals of the centre's rosette, 0 for none
    rosette: u32,
}

impl Rose {
    /// A rose of `preset`'s layout at `nominal` cells, drawn `radius`
    /// cells across: the two differ by the cell or two a window's outline
    /// takes, and the layout is chosen at the size the window is said to
    /// be, so that what is built and what the panel says are one.
    pub fn new(preset: Preset, tracery: Tracery, nominal: f64, radius: f64, stone: f64) -> Rose {
        let mut layout = layout(preset, nominal.max(1.0));
        let scale = radius / nominal.max(1.0);
        layout.centre *= scale;
        for ring in &mut layout.rings {
            ring.inner *= scale;
            ring.outer *= scale;
        }
        // (a rosette in a centre with room for petals of a piece each: as many as the first ring's spokes, or 6 where they are 12)
        let first = layout.rings.first().map_or(8, |r| r.spokes);
        let rosette = if layout.centre >= 9.0 { if first % 6 == 0 { 6 } else { 8 } } else { 0 };
        Rose { layout, tracery, stone, radius, rosette }
    }

    /// The part of the cell at `d` cells from the rose's middle (y up), or
    /// `None` outside it.
    pub fn at(&self, d: DVec2) -> Option<RoseCell> {
        let r = d.length();
        if r >= self.radius {
            return None;
        }
        let half = self.stone / 2.0;
        // (the angle from straight up, clockwise, so that the rose is its own mirror image left to right)
        let theta = d.x.atan2(d.y).rem_euclid(TAU);
        let centre = self.layout.centre;
        // stone circles: round the centre and between rings; the last ring's outer edge is the window's rim
        let circles = std::iter::once(centre).chain(self.layout.rings.iter().rev().skip(1).map(|ring| ring.outer));
        if circles.into_iter().any(|b| (r - b).abs() < half) {
            return Some(self.stone_cell(d));
        }
        if r < centre {
            let n = if self.rosette > 0 { self.rosette } else { self.layout.rings.first().map_or(8, |r| r.spokes) };
            let (at, copy, canon) = folded(r, theta, n);
            let inside = centre - half;
            let boss = (0.28 * inside).max(1.2);
            let part = if inside >= 5.0 && r > inside * 0.74 {
                Part::Band
            } else if inside >= 4.0 && r < boss {
                Part::Boss
            } else if self.rosette > 0 && {
                // (a petal: out from the boss towards the band, widest on its middle line)
                let a = at.y.atan2(at.x);
                let reach = boss + (inside * 0.74 - boss) * (0.25 + 0.75 * (a * n as f64 / 2.0).cos().abs().sqrt());
                r < reach
            } {
                Part::Rosette
            } else {
                Part::Ground
            };
            return Some(RoseCell { part, at, along: radial(at), copy, canon });
        }
        let k = self.layout.rings.iter().position(|ring| r < ring.outer).unwrap_or(self.layout.rings.len() - 1);
        let ring = self.layout.rings[k];
        let outer_ring = k + 1 == self.layout.rings.len();
        let n = ring.spokes;
        let step = TAU / n as f64;
        let phi = step / 2.0;
        let (at, copy, canon) = folded(r, theta, n);
        // (from the nearest spoke, as an angle)
        let off = phi - at.y.atan2(at.x);
        let petal = outer_ring && self.tracery == Tracery::Petal;
        // The foil of a petal rose's outer compartment: a circle touching
        // both spokes and the rim, centred on the compartment's middle line
        // (report 1.4, its radius from its count: sin(phi) / (1 + sin(phi))
        // of the rim's). Its spokes stop where it touches them.
        let foil = ring.outer / (1.0 + phi.sin());
        let rho = foil * phi.sin();
        if r * off.sin() < half && (!petal || r < foil * phi.cos()) {
            return Some(self.stone_cell(d));
        }
        let middle = (ring.inner + ring.outer) / 2.0;
        // a long compartment's pieces run out along its spokes, a short wide one's round the ring
        let along = if ring.outer - ring.inner >= middle * step { radial(at) } else { radial(at).perp() };
        let field = |medallion: DVec2, room: f64| {
            let m = room - half - 1.5;
            let from = (at - medallion).length();
            if m >= 2.5 && from < m {
                if m >= 5.0 && from < m * 0.45 { Part::Core(k) } else { Part::Medallion(k) }
            } else {
                Part::Field(k, (copy / 2 % 2) as usize)
            }
        };
        let cell = |part: Part| Some(RoseCell { part, at, along, copy, canon });
        if petal {
            let centre = DVec2::new(foil, 0.0);
            let from = (at - centre).length();
            if at.x < foil * phi.cos() || from < rho - half {
                return cell(field(centre, rho));
            }
            // (the foil's outline, stone)
            if from < rho + half {
                return Some(self.stone_cell(d));
            }
            // The spandrel between two foils, glazed as a pierced spandrel
            // is, about the spoke they meet on: a jewel on the spoke where
            // there is room, touching the rim and both foils (its radius s
            // from (A - s)^2 + rho^2 = (s + rho)^2, A the rim less the foil's
            // middle along the spoke; report 5.2a step 5), and glass round it.
            let along_spoke = ring.outer - foil * phi.cos();
            let s = along_spoke * along_spoke / (2.0 * (along_spoke + rho));
            let jewel = s - self.stone;
            let m = DVec2::new(r * off.cos(), r * off.sin());
            // (the spoke it is about, and which side of it: the far end of its compartment, or the near)
            let (k, near) = (copy / 2, copy % 2);
            let spoke = if near == 1 { k } else { (k + 1) % n };
            if jewel >= 1.5 && (m - DVec2::new(ring.outer - s, 0.0)).length() < jewel {
                // (one piece about its spoke: both sides one copy)
                return Some(RoseCell { part: Part::Jewel, at: m, along: DVec2::X, copy: spoke, canon: spoke == 0 && near == 0 });
            }
            return Some(RoseCell { part: Part::Spandrel, at: m, along: radial(m), copy: 2 * spoke + near, canon: spoke == 0 && near == 0 });
        }
        cell(field(DVec2::new(middle, 0.0), ((ring.outer - ring.inner) / 2.0).min(middle * phi.sin())))
    }

    fn stone_cell(&self, d: DVec2) -> RoseCell {
        RoseCell { part: Part::Stone, at: d, along: DVec2::Y, copy: 0, canon: false }
    }

    /// The parts of every ring, in order, each once: the four of the centre
    /// and the two of the spandrels, then each ring's two grounds,
    /// medallion and core.
    pub fn parts(&self) -> Vec<Part> {
        let mut parts = vec![Part::Band, Part::Ground, Part::Boss, Part::Rosette, Part::Jewel, Part::Spandrel];
        for k in 0..self.layout.rings.len() {
            parts.extend([Part::Field(k, 0), Part::Field(k, 1), Part::Medallion(k), Part::Core(k)]);
        }
        parts
    }

    /// Which parts must differ in colour from which, as indices into
    /// [`Rose::parts`]: those that lie side by side with no stone between,
    /// and the two grounds of a ring and of the rings beside it.
    pub fn apart(&self) -> Vec<(usize, usize)> {
        let mut apart = vec![(0, 1), (1, 2), (3, 1), (3, 2), (0, 3), (4, 5)];
        let rings = self.layout.rings.len();
        for k in 0..rings {
            let at = 6 + 4 * k;
            apart.extend([(at, at + 1), (at + 2, at), (at + 2, at + 1), (at + 3, at + 2)]);
            if k + 1 < rings {
                apart.extend([(at, at + 4), (at + 1, at + 5)]);
            }
        }
        if rings > 0 {
            let last = 6 + 4 * (rings - 1);
            apart.extend([(4, last), (4, last + 1), (5, last), (5, last + 1)]);
            apart.extend([(0, 6), (0, 7)]);
        }
        apart
    }

    /// The index of a part in [`Rose::parts`].
    pub fn index(part: Part) -> Option<usize> {
        Some(match part {
            Part::Stone => return None,
            Part::Band => 0,
            Part::Ground => 1,
            Part::Boss => 2,
            Part::Rosette => 3,
            Part::Jewel => 4,
            Part::Spandrel => 5,
            Part::Field(k, side) => 6 + 4 * k + side,
            Part::Medallion(k) => 8 + 4 * k,
            Part::Core(k) => 9 + 4 * k,
        })
    }
}

/// A place at `r` cells and `theta` from straight up, folded into the
/// right half of the first of `n` compartments round: where it lies there
/// (x along the compartment's middle line), which copy it is in (two to a
/// compartment, its right half and its left), and whether it is the first.
fn folded(r: f64, theta: f64, n: u32) -> (DVec2, u32, bool) {
    let step = TAU / n as f64;
    let k = ((theta / step).floor() as u32).min(n - 1);
    let a = theta - (k as f64 + 0.5) * step;
    let at = DVec2::new(r * a.abs().cos(), r * a.abs().sin());
    (at, 2 * k + (a < 0.0) as u32, k == 0 && a >= 0.0)
}

/// Straight out from the middle, at a folded place.
fn radial(at: DVec2) -> DVec2 {
    at.normalize_or(DVec2::X)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each preset has its measured spokes, ring by ring, once the window
    /// is large enough, and never more round a ring than its inner edge
    /// has room for (report 5.2a), but for a rose of one ring, which widens
    /// its centre for them.
    #[test]
    fn a_roses_spokes_are_its_presets_and_within_the_cap() {
        for (preset, _) in PRESETS {
            let full = full_from(preset);
            assert!(full < 200, "{preset:?}: full only from {full}");
            assert_eq!(layout(preset, full as f64 + 30.0).spokes(), measured(preset).1, "{preset:?}");
            for radius in 8..200 {
                let laid = layout(preset, radius as f64);
                assert!(!laid.rings.is_empty(), "{preset:?} {radius}");
                for (k, ring) in laid.rings.iter().enumerate() {
                    assert!(ring.spokes >= 4 && ring.inner < ring.outer, "{preset:?} {radius}: {laid:?}");
                    if laid.rings.len() > 1 {
                        assert!(ring.spokes as f64 <= TAU * ring.inner / LEAST_ARC + 1e-9, "{preset:?} {radius}: ring {k} {ring:?}");
                    }
                    // (the spokes double or stay the same outward)
                    if k > 0 {
                        let inside = laid.rings[k - 1].spokes;
                        assert!(ring.spokes % inside == 0 && (ring.spokes / inside).is_power_of_two(), "{preset:?} {radius}: {laid:?}");
                    }
                }
                assert!((laid.rings.last().unwrap().outer - radius as f64).abs() < 1e-9);
            }
        }
        // Paris at R = 40, the radius of the report's worked example: rings of 4, 16 and 32 (its 0.12 to 0.25 is too shallow and joins the next, whose 16 halve twice to have room)
        assert_eq!(layout(Preset::Paris, 40.0).spokes(), vec![4, 16, 32]);
        assert_eq!(full_from(Preset::Paris), 64);
    }

    /// A larger rose has as many compartments as a smaller one or more, and
    /// at its full size more than at the least.
    #[test]
    fn a_rose_grows_more_detailed_as_it_grows() {
        for (preset, _) in PRESETS {
            let mut was = 0;
            for radius in 10..150 {
                let now = layout(preset, radius as f64).compartments();
                assert!(now >= was, "{preset:?}: {was} compartments at {} and {now} at {radius}", radius - 1);
                was = now;
            }
            assert!(layout(preset, 150.0).compartments() >= 4 * layout(preset, 10.0).compartments(), "{preset:?}");
        }
    }
}
