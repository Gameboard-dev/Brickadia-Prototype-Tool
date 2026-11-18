//! An arch's legs: a pier, or a column, under each foot, down to the
//! ground (docs/plan/architecture.md, Part 2).
//!
//! The user settled the rules on 2026-11-18: the legs always reach the
//! floor, with no setting for their length; an impost, a small ledge where
//! the arch springs, is a tick; a plinth under each leg has a height; and
//! an arch that is uneven, tilted off level, has none.
//!
//! A plain pier is part of the arch's own flat outline: the band run on
//! straight down from each foot to the ground, `thick` wide, as one stroke
//! with a piece more at each end (`spec::planar`). The arch's pattern then
//! runs from the pier into the arch with no seam, a glazed arch's purlins
//! run on down the piers as the walls' rails with a sill at the ground,
//! and its ribs become the walls' posts (docs/plan/glass.md, An arch). A
//! plinth, an impost and a column are not in that outline, since each is
//! wider than the band; they are laid beside it, each in cells the outline
//! does not hold, by [`attach`].
//!
//! Where the curve leaves its foot at a slant (a triangular or a conic
//! arch), the band's end is cut square to the curve, which leaves a notch
//! on the outer side above the pier. A rectangle the band's width runs up
//! from the pier to where the band's outer edge crosses the pier's outer
//! side, and fills it. On a column the band is cut level at the springing
//! instead, with the same rectangle above it, so that the column's
//! capital meets a flat underside: the one-cell impost block of the plan
//! is that rectangle.

use super::{lay_band, band_off, plane_axes, Built, Form, Spec};
use crate::pillar::{Lay, Model, Order};
use crate::sdf::{Fill, Stroke};
use crate::shapes::CellBrick;
use glam::{DVec2, DVec3};

/// An arch's legs, kept in `Spec::legs`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Legs {
    /// The height the legs stand on, in the form's own cells: where the
    /// floor the editor draws is (see the editor's `floor`). Whoever places
    /// the arch keeps it there; the core takes it as it is.
    pub ground: f64,
    /// A small ledge where the arch springs from each leg.
    pub impost: bool,
    /// How tall the plinth under each leg is, in cells; 0 for none.
    pub plinth: i32,
    /// `None` for a plain pier, part of the arch's outline; or a column of
    /// that order (see [`crate::pillar`]).
    pub column: Option<Order>,
}

impl Default for Legs {
    fn default() -> Self {
        Legs { ground: 0.0, impost: false, plinth: 0, column: None }
    }
}

/// The tallest plinth.
pub const MOST_PLINTH: i32 = 200;

impl Legs {
    pub fn clamped(self) -> Legs {
        Legs { plinth: self.plinth.clamp(0, MOST_PLINTH), ground: if self.ground.is_finite() { self.ground.clamp(-super::MAX_SPAN, super::MAX_SPAN) } else { 0.0 }, ..self }
    }
}

/// An arch's two feet, as its points give them: a Conic arch's first and
/// third, any other's first and second.
fn feet(spec: &Spec) -> Option<(DVec3, DVec3)> {
    let p = &spec.points;
    match spec.form {
        Form::Arch(crate::curves::ArchType::Conic) if p.len() >= 3 => Some((p[0], p[2])),
        Form::Arch(_) if p.len() >= 2 => Some((p[0], p[1])),
        _ => None,
    }
}

/// Why an arch may not stand on legs, for the panel to say; `None` where
/// it may. The user's rule (2026-11-18) is that an uneven arch, tilted off
/// level, has none: one whose feet are at different heights rises square
/// to the line through them and leans, and one on a grid tilted off level
/// would have legs leaning with it, ending at the world's floor in a slope
/// that bricks on that grid can only make as steps (architecture.md §2.3).
/// A turn that takes the arch's up elsewhere is the same. An arch built as
/// a round tube has no flat band to run on down.
pub fn refused(spec: &Spec) -> Option<&'static str> {
    let Some((a, b)) = feet(spec) else { return Some("Only an arch on its two feet stands on legs.") };
    if (a.z - b.z).abs() > 0.25 {
        return Some("Its feet are at different heights, so it leans: level them for legs.");
    }
    let level_grid = spec.grid[0].abs() < 1e-9 && spec.grid[1].abs() < 1e-9;
    let turn = crate::shapes::ORIENT[(spec.turned % 24) as usize];
    if !level_grid || turn.perm[2] != 2 || turn.neg & 4 != 0 || spec.flip[2] {
        return Some("Its grid is tilted off level, so legs would lean.");
    }
    if spec.tube {
        return Some("A round tube has no flat band to run down as legs.");
    }
    None
}

/// The legs an arch is built with: its own, where it has them and may
/// stand on them (see [`refused`]).
pub(super) fn asked(spec: &Spec) -> Option<Legs> {
    spec.legs.filter(|_| refused(spec).is_none()).map(Legs::clamped)
}

/// One foot of a flat arch as its band lies in its plane: across, from
/// `u - half` to `u + half`; the height its band springs from (`spring`);
/// where its band's outer edge crosses the leg's outer side (`cross`, no
/// lower than `spring`); and whether a leg stands under it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Foot {
    pub u: f64,
    pub spring: f64,
    pub cross: f64,
    pub standing: bool,
}

/// How a flat arch stands on its legs: the plane it lies in, its feet,
/// and where its legs and their parts are, all in whole cells where they
/// are on the lattice.
#[derive(Clone, Debug)]
pub(super) struct Stance {
    pub axis: usize,
    pub half: f64,
    pub w0: i32,
    pub depth: i32,
    pub ground: f64,
    /// how tall each plinth is built: as asked, less what the shorter leg has no room for
    pub plinth: i32,
    /// the impost's height (0 for none) and how far it stands out from the leg
    pub impost: (i32, i32),
    pub feet: [Foot; 2],
    /// the column's order and diameter, where there is one
    pub column: Option<(Order, f64)>,
}

impl Stance {
    /// How far a plinth stands out from its leg on every side: a sixth of
    /// the arch's thickness, and a cell at the least (architecture.md §2.3).
    fn margin(&self) -> i32 {
        ((2.0 * self.half) / 6.0).round().max(1.0) as i32
    }

    /// Where the band, run down as a plain pier, ends: the plinth's top.
    pub fn floor(&self) -> f64 {
        self.ground + self.plinth as f64
    }

    /// The point a plain pier's stroke runs down to from a foot at `u`,
    /// before the stroke runs it on by `extend`.
    pub fn leg_end(&self, u: f64, extend: f64) -> DVec3 {
        DVec3::new(u, self.floor() + extend, 0.0)
    }

    /// The rectangles that square the band's end above each standing
    /// foot, in the plane: from the pier's top (the plinth's, for a plain
    /// pier; the springing, for a column) up to `cross`.
    pub fn squares(&self) -> Vec<Fill> {
        self.feet
            .iter()
            .filter(|f| f.standing && f.cross > f.spring + 1e-6)
            .map(|f| {
                let low = if self.column.is_some() { f.spring } else { self.floor() };
                let (a, b) = (f.u - self.half, f.u + self.half);
                Fill::new(vec![DVec2::new(a, low), DVec2::new(b, low), DVec2::new(b, f.cross), DVec2::new(a, f.cross)])
            })
            .collect()
    }
}

/// How a flat arch lying across `axis` stands on its legs, from its curve
/// `path` (its feet first and last): `None` where it has none, or neither
/// foot is above the ground. The band is laid as `spec::planar` lays it
/// (`lay_band`), so that the legs are where its ends are.
pub(super) fn stance(spec: &Spec, path: &[DVec3], axis: usize) -> Option<Stance> {
    let legs = asked(spec)?;
    if axis == 2 || path.len() < 2 {
        return None;
    }
    let (ua, va) = plane_axes(axis);
    let (moved, extend) = lay_band(spec, path, false, band_off(spec, path, false, axis), axis);
    let flat: Vec<DVec3> = moved.iter().map(|p| DVec3::new(p[ua], p[va], 0.0)).collect();
    let half = spec.thick / 2.0;
    let ground = legs.ground.round();
    let band = Stroke::new(&flat, half, false, Some(extend));
    let n = flat.len() - 1;
    // the middle, which the outer side of each foot faces away from
    let middle = (flat[0].x + flat[n].x) / 2.0;
    let foot = |at: DVec3| {
        let spring = at.y - extend;
        let out = if at.x < middle { -1.0 } else { 1.0 };
        // (up the leg's outer side, a hair inside it, to where the band begins)
        let side = at.x + out * (half - 1e-3);
        let cross = (0..=((4.0 * half + 8.0) * 20.0) as i32).map(|k| spring + k as f64 / 20.0).find(|v| band.eval(DVec3::new(side, *v, 0.0)) <= 0.0).unwrap_or(spring);
        Foot { u: at.x, spring, cross, standing: spring >= ground + 1.0 }
    };
    let feet = [foot(flat[0]), foot(flat[n])];
    if !feet.iter().any(|f| f.standing) {
        return None;
    }
    // the plinth no taller than leaves a cell of leg under the lower foot
    let lowest = feet.iter().filter(|f| f.standing).map(|f| f.spring).fold(f64::INFINITY, f64::min);
    let room = (lowest - ground - 1.0).floor() as i32;
    let plinth = legs.plinth.min(room).max(0);
    let impost = if legs.impost { (((2.0 * half) / 4.0).round().max(1.0) as i32, ((2.0 * half) / 8.0).round().max(1.0) as i32) } else { (0, 0) };
    // A column as thick as the band is thin each way; one under 6 across
    // would be a post (see `pillar::built_as`), which the plain pier is
    // already, so the pier is built in its place. A filled arch is a wall
    // or a window, and stands on piers.
    let d = (2.0 * half).min(spec.depth as f64);
    let tallest = feet.iter().filter(|f| f.standing).map(|f| f.spring - impost.0 as f64 - ground - plinth as f64).fold(f64::INFINITY, f64::min);
    let column = legs.column.filter(|_| d >= 6.0 && !spec.fill && tallest >= 3.0).map(|order| (order, d));
    let w0 = path[0][axis].floor() as i32 - (spec.depth - 1) / 2;
    Some(Stance { axis, half, w0, depth: spec.depth, ground, plinth, impost, feet, column })
}

/// The cells of a box, `lo..hi` in (across, up, through) of a flat arch
/// lying across `axis`, as the world's (x, y, z).
fn world(axis: usize, u: i32, v: i32, w: i32) -> [i32; 3] {
    let (ua, va) = plane_axes(axis);
    let mut c = [0; 3];
    (c[ua], c[va], c[axis]) = (u, v, w);
    c
}

/// A box of whole cells in the arch's plane and depth, as bricks.
fn block(stance: &Stance, u: (i32, i32), v: (i32, i32), w: (i32, i32), skip: impl Fn(i32, i32, i32) -> bool, max_ext: i32) -> Vec<CellBrick> {
    let mut cells = Vec::new();
    for uu in u.0..u.1 {
        for vv in v.0..v.1 {
            for ww in w.0..w.1 {
                if !skip(uu, vv, ww) {
                    cells.push(world(stance.axis, uu, vv, ww));
                }
            }
        }
    }
    crate::fit_volume::merged(&cells, max_ext)
}

/// The parts of the legs that are not in the arch's outline, added to its
/// bricks: a plinth under each leg, an impost at each springing, and the
/// columns. Each is in cells nothing else holds. A plinth takes the arch's
/// pattern, laid as the Cube form lays one on a box (`pattern_side_faces`),
/// so that its sides are coursed as the pier's face is. The impost and a
/// column take the arch's ground colour (the column carries the arch's
/// colour, not its pattern, architecture.md §2.1); under glass, the frame's.
///
/// Returns the volume added, which the arch's measure leaves out.
pub(super) fn attach(spec: &Spec, stance: &Stance, built: &mut Built, glazed: bool, threads: crate::par::Threads) -> f64 {
    let max_ext = spec.max_ext.max(1);
    let m = stance.margin();
    let (w0, w1) = (stance.w0, stance.w0 + stance.depth);
    let coloured = !built.shades.is_empty();
    let plain = if glazed { crate::glass::FRAME } else { 0 };
    let mut added = 0.0;
    let mut add = |bricks: Vec<CellBrick>, shades: Option<Vec<u8>>, built: &mut Built| {
        added += bricks.iter().map(CellBrick::volume).sum::<f64>();
        if coloured {
            let shades = shades.filter(|s| s.len() == bricks.len()).unwrap_or_else(|| vec![plain; bricks.len()]);
            built.shades.extend(shades);
        }
        built.bricks.extend(bricks);
    };
    let ground = stance.ground as i32;
    for foot in stance.feet.iter().filter(|f| f.standing) {
        let (u0, u1) = ((foot.u - stance.half).round() as i32, (foot.u + stance.half).round() as i32);
        if stance.plinth > 0 {
            let (lo, hi) = ([u0 - m, ground, w0 - m], [u1 + m, ground + stance.plinth, w1 + m]);
            // (the Cube form's own box about its middle, so that it is laid and patterned as a box is: see `spec::cube`)
            let middle = DVec3::from_array(world(stance.axis, lo[0] + hi[0], lo[1] + hi[1], lo[2] + hi[2]).map(|v| v as f64 / 2.0));
            let long = world(stance.axis, hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]).map(|v| v as f64);
            let cube = Spec { form: Form::Cube, points: vec![middle], radius: 0.5, stretch: DVec3::from_array(long), fill: true, legs: None, glass: None, stones: None, flip: [false; 3], mirror: [false; 3], symmetric: false, hedge: false, turned: crate::shapes::UPRIGHT, ..spec.clone() };
            match super::build_at(&cube, 1, false, threads) {
                Ok(laid) if !glazed => add(laid.bricks, Some(laid.shades), built),
                _ => add(block(stance, (lo[0], hi[0]), (lo[1], hi[1]), (lo[2], hi[2]), |_, _, _| false, max_ext), None, built),
            }
        }
        let (tall, out) = stance.impost;
        let top = foot.spring.round() as i32;
        if tall > 0 {
            // a ledge round the pier, or a block on the column's capital
            let pier = stance.column.is_none();
            add(block(stance, (u0 - out, u1 + out), (top - tall, top), (w0 - out, w1 + out), |u, _, w| pier && (u0..u1).contains(&u) && (w0..w1).contains(&w), max_ext), None, built);
        }
        if let Some((order, d)) = stance.column {
            let middle = (foot.u, (w0 + w1) as f64 / 2.0);
            let (ua, _) = plane_axes(stance.axis);
            let axis = if ua == 0 { DVec2::new(middle.0, middle.1) } else { DVec2::new(middle.1, middle.0) };
            let lay = Lay { max_ext, wedges: spec.wedges, threads };
            if let Some(column) = Model::column(order, false, d, axis, ground + stance.plinth, top - tall, lay) {
                add(column.bricks, None, built);
            }
        }
    }
    added
}

#[cfg(test)]
mod tests;
