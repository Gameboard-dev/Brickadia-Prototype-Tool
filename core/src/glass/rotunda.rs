//! A sphere, a dome, a vault and a round greenhouse glazed: one solid,
//! [`Dome`], for a glazed sphere however it is drawn out ([`sphere`]) and
//! for a glazed circle deep enough to be a greenhouse ([`round_house`]),
//! whose walls are the vaulted sphere's upright walls under a roof of a
//! dome, a cone or a flat lid (docs/plan/glass.md, A rotunda).
//!
//! The wall is the shell `thick` through inside the surface and the glass a
//! sheet at its middle, as on every glazed form. The bars follow the part of
//! the surface a place is on. On a round part, the dome's own tiling of 3,
//! 5, 6 or 8 corners (`tiling`). On a straight part, the wall or the barrel
//! the round part is pushed along (see `rotunda::Plan`), the tiling would
//! be the same line all along it, and a tiling's edge that ran near the
//! join would turn a whole wall to frame; there the bars are the
//! greenhouse's: bars across the straight part at even steps of length, the
//! panes' height apart up a wall and their width along a barrel, with one
//! at each end where it meets the round part; and bars along it, round its
//! axis, evenly round: posts up the walls the panes' width apart round the
//! plan, purlins along a barrel the panes' height apart round its arch.
//! Their counts are multiples of four, so that a bar stands at each side
//! and at the crown and the bars are their own mirror image both ways. A
//! cone's or a flat roof's bars are the walls' posts carried on up to the
//! top as rafters, and rings round it the panes' height apart along it.

use super::*;
use crate::rotunda::{Plan, Roof};
use std::f64::consts::TAU;

/// What stands over a dome's upright walls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Top {
    /// the round part of a sphere (see `rotunda::Plan`)
    Round,
    /// a cone of this height over the walls
    Cone(f64),
    /// a flat lid on them, within their height
    Flat,
}

/// A dome's solids: its wall, its sheet of glass and its bars, as
/// distance functions, in one place for the fitting and for measuring it.
///
/// Measured in the dome's own axes, with z up: the world's for a sphere,
/// and for a circle's greenhouse the circle's axes turned so that the axis
/// it faces is z (see [`Dome::local`]). Every place given in the world's
/// axes is turned first.
pub(super) struct Dome {
    /// the world's axis that is the dome's up
    up: usize,
    pub(super) middle: DVec3,
    /// the radii of its round part
    pub(super) radii: DVec3,
    /// how far its round part is pushed along each axis to each side of the middle (see `rotunda::Plan`)
    pub(super) straight: DVec3,
    top: Top,
    /// the flat cuts, on lattice planes
    pub(super) lo: f64,
    pub(super) hi: f64,
    pub(super) wall: f64,
    pub(super) post: f64,
    pub(super) rail: f64,
    pub(super) half_pane: f64,
    pub(super) squash: DVec3,
    pub(super) tiling: tiling::Tiling,
    /// the bars across each straight part: their middles along it, from the dome's middle, and their width
    across: [(Vec<f64>, f64); 3],
    /// how many bars stand round each axis a straight part (or a cone or a flat roof) is pushed along, 0 for none, and their width
    round: [(usize, f64); 3],
    /// a cone's or a flat roof's rings, as lengths along it from the eave
    rings: Vec<f64>,
    /// how far a cone's or a flat roof's surface is from its eave to its top
    slope: f64,
}

/// The two axes other than `k`, in turn after it.
fn others(k: usize) -> (usize, usize) {
    ((k + 1) % 3, (k + 2) % 3)
}

/// How many bars stand round an axis on a part `radius` round, about
/// `pitch` apart round its edge: a multiple of four, so that one stands at
/// each side and at the top, and four at the least.
fn round_count(radius: f64, pitch: f64) -> usize {
    4 * ((TAU * radius / (4.0 * pitch)).round() as usize).max(1)
}

impl Dome {
    /// A glazed sphere's: the ellipsoid of its stretch, or the Vault's
    /// round part and straight walls or barrel (see `rotunda::Plan`).
    pub(super) fn new(spec: &Spec, glass: Glass) -> Option<Dome> {
        let middle = *spec.points.first()?;
        let plan = Plan::of_sphere(spec);
        // (the flat cuts on lattice planes, as the plain dome's are: a cut through the middle of a row of cells goes to the face above it; see `fit_round`)
        let plane = |z: f64| (z + 0.5).floor();
        let (lo, hi) = spec.cut.map_or((f64::NEG_INFINITY, f64::INFINITY), |(lo, hi)| (plane(middle.z + lo), plane(middle.z + hi)));
        Some(Dome::made(2, middle, plan, Top::Round, (lo, hi), spec.thick, glass))
    }

    /// A dome standing `up`, its middle `middle` in its own axes (see
    /// [`Dome::local`]), shaped as `plan` with `top` over any walls, cut
    /// flat at `lo..hi`, its wall `thick` through.
    fn made(up: usize, middle: DVec3, plan: Plan, top: Top, (lo, hi): (f64, f64), thick: f64, glass: Glass) -> Dome {
        let radii = plan.round;
        let shortest = radii.min_element();
        let wall = thick.clamp(1.0, shortest);
        let post = glass.post.max(CURVED_FRAME) as f64;
        let rail = glass.rail as f64;
        let (width, height) = (glass.width as f64, glass.height as f64);
        let h = plan.straight;
        // bars across each straight part: rails up the walls, the panes' height apart and one at each end; ribs along a barrel, the panes' width apart
        let across = [0, 1, 2].map(|k| {
            if h[k] <= 0.0 {
                return (Vec::new(), 0.0);
            }
            let (from, to) = if k == 2 { ((-h.z).max(lo - middle.z), h.z.min(hi - middle.z)) } else { (-h[k], h[k]) };
            if to <= from {
                return (Vec::new(), 0.0);
            }
            let (bar, pane) = if k == 2 { (rail.max(LEAST_FRAME as f64), height) } else { (post, width) };
            (middles(to - from, bar, pane).into_iter().map(|m| from + m).collect(), bar)
        });
        // bars round each axis a straight part runs along: posts up the walls (and on up a cone or a flat roof), purlins along a barrel
        let walled = h.z > 0.0 || top != Top::Round;
        let round = [0, 1, 2].map(|k| {
            let (a, b) = others(k);
            let reach = radii[a].min(radii[b]);
            match k {
                2 if walled => (round_count(reach, width + post), post),
                0 | 1 if h[k] > 0.0 => (round_count(reach, height + rail), rail.max(LEAST_FRAME as f64)),
                _ => (0, 0.0),
            }
        });
        // a cone's or a flat roof's rings, from the eave up
        let across_plan = radii.x.min(radii.y);
        let slope = match top {
            Top::Round => 0.0,
            Top::Cone(rise) => across_plan.hypot(rise),
            Top::Flat => across_plan,
        };
        let rings = if top == Top::Round { Vec::new() } else { middles(slope, rail.max(LEAST_FRAME as f64), height) };
        Dome { up, middle, radii, straight: h, top, lo, hi, wall, post, rail, half_pane: (CURVED_PANE / 2.0).min(wall / 2.0), squash: DVec3::splat(shortest) / radii, tiling: tiling::Tiling::new(shortest, glass.width, post, glass.corners), across, round, rings, slope }
    }

    /// A place in the world's axes in the dome's own: the axis it stands up
    /// along made z, the other two turned round after it, so that nothing is
    /// mirrored.
    fn local(&self, p: DVec3) -> DVec3 {
        let (a, b) = others(self.up);
        DVec3::new(p[a], p[b], p[self.up])
    }

    /// A place in the dome's own axes in the world's (see [`Dome::local`]).
    fn world(&self, l: DVec3) -> DVec3 {
        let (a, b) = others(self.up);
        let mut p = DVec3::ZERO;
        (p[a], p[b], p[self.up]) = (l.x, l.y, l.z);
        p
    }

    /// The cells of the world it may reach: from `low` up to `high`.
    fn cells(&self) -> ([i32; 3], [i32; 3]) {
        let reach = self.radii + self.straight;
        let above = match self.top {
            Top::Round => reach.z,
            Top::Cone(rise) => self.straight.z + rise,
            Top::Flat => self.straight.z,
        };
        let lo = DVec3::new(self.middle.x - reach.x, self.middle.y - reach.y, (self.middle.z - reach.z).max(self.lo));
        let hi = DVec3::new(self.middle.x + reach.x, self.middle.y + reach.y, (self.middle.z + above).min(self.hi));
        let (a, b) = (self.world(lo), self.world(hi));
        (a.min(b).floor().to_array().map(|v| v as i32), a.max(b).ceil().to_array().map(|v| v as i32))
    }

    /// How far outside the ellipsoid of radii `r` the place `q` (from the
    /// middle) is, never more than it really is.
    pub(super) fn outside(q: DVec3, r: DVec3) -> f64 {
        if r.min_element() > 0.0 { ((q / r).length() - 1.0) * r.min_element() } else { f64::INFINITY }
    }

    /// The part of `q` (from the middle) that is round about the straight
    /// core (see `rotunda::Plan::rounded`).
    fn rounded(&self, q: DVec3) -> DVec3 {
        q - q.clamp(-self.straight, self.straight)
    }

    /// How far round a cone's or a flat roof's plan `q` is, as the circle
    /// of the plan's narrower radius (an ellipse's squashed to it), and
    /// that radius.
    fn plan_reach(&self, q: DVec3) -> (f64, f64) {
        let across = self.radii.x.min(self.radii.y);
        (DVec2::new(q.x / self.radii.x, q.y / self.radii.y).length() * across, across)
    }

    /// The upright side and the top of a cone's or a flat roof's solid made
    /// `inset` smaller: how far outside each `q` is.
    fn side_and_top(&self, q: DVec3, inset: f64) -> (f64, f64) {
        let flat = DVec3::new(q.x, q.y, 0.0);
        let side = Dome::outside(flat, DVec3::new(self.radii.x - inset, self.radii.y - inset, 1.0));
        let up = q.z - self.straight.z;
        let top = match self.top {
            Top::Cone(rise) => {
                let (out, across) = self.plan_reach(q);
                (out * rise + across * up - across * rise) / across.hypot(rise) + inset
            }
            _ => up + inset,
        };
        (side, top)
    }

    /// How far outside the solid made `inset` smaller the place `q` (from
    /// the middle) is.
    fn shape(&self, q: DVec3, inset: f64) -> f64 {
        match self.top {
            Top::Round => Dome::outside(self.rounded(q), self.radii - inset),
            Top::Cone(_) | Top::Flat => {
                let (side, top) = self.side_and_top(q, inset);
                side.max(top)
            }
        }
    }

    /// The wall: the shell `wall` through inside the surface, cut flat.
    pub(super) fn full(&self, p: DVec3) -> f64 {
        let l = self.local(p);
        let q = l - self.middle;
        self.shape(q, 0.0).max(-self.shape(q, self.wall)).max(self.lo - l.z).max(l.z - self.hi)
    }

    /// The glass: a sheet at the middle of the wall.
    pub(super) fn sheet(&self, p: DVec3) -> f64 {
        self.full(p).max(self.shape(self.local(p) - self.middle, self.wall / 2.0).abs() - self.half_pane)
    }

    /// The rim: within a rail of a flat cut. A horizontal band, so its cells are whole.
    pub(super) fn rim(&self, p: DVec3) -> f64 {
        let z = self.local(p).z;
        (z - self.lo - self.rail).min(self.hi - self.rail - z)
    }

    /// How far outside the bars round axis `k` the place `q` is (see
    /// [`round_count`]): measured round the part's section, an ellipse's
    /// squashed to the circle of its narrower radius.
    fn round_bar(&self, k: usize, q: DVec3) -> f64 {
        let (count, width) = self.round[k];
        if count == 0 {
            return f64::INFINITY;
        }
        let (a, b) = others(k);
        let r = self.rounded(q);
        let reach = self.radii[a].min(self.radii[b]);
        let v = DVec2::new(r[a] * reach / self.radii[a], r[b] * reach / self.radii[b]);
        // (Folded into the first eighth of the turn, which the bars, a
        // multiple of four from a side, are their own mirror image across
        // both axes and the diagonal into: so a place and its mirror image
        // are measured with the same numbers, and a cell on the edge of a
        // bar goes the same way on both sides, as it would not measured
        // round from a side.)
        let (x, y) = (v.x.abs(), v.y.abs());
        let v = DVec2::new(x.max(y), x.min(y));
        let step = TAU / count as f64;
        let angle = v.y.atan2(v.x);
        let nearest = (angle / step).round() * step;
        v.length() * (angle - nearest).sin().abs() - width / 2.0
    }

    /// How far outside the bars across straight part `k` the place `q` is.
    fn across_bar(&self, k: usize, q: DVec3) -> f64 {
        let (middles, width) = &self.across[k];
        from_nearest(middles, q[k]) - width / 2.0
    }

    /// How far outside every bar a place is.
    pub(super) fn bar(&self, p: DVec3) -> f64 {
        let q = self.local(p) - self.middle;
        let rim = self.rim(p);
        // (a cone's or a flat roof's own part: where its top is nearer than its side)
        if self.top != Top::Round {
            let (side, top) = self.side_and_top(q, self.wall / 2.0);
            if top > side {
                let (out, across) = self.plan_reach(q);
                let along = (across - out).max(0.0) / across * self.slope;
                let ring = from_nearest(&self.rings, along) - self.rail.max(LEAST_FRAME as f64) / 2.0;
                return rim.min(self.round_bar(2, q)).min(ring);
            }
        }
        let on: Vec<usize> = (0..3).filter(|&k| self.straight[k] > 0.0 && q[k].abs() < self.straight[k]).collect();
        match on[..] {
            // (round: the tiling's, as a dome's always was)
            [] if self.top == Top::Round => (self.tiling.distance(q * self.squash) - self.post / 2.0).min(rim),
            [] => rim,
            // (a straight part along one axis, round about it: across it and round it)
            [k] => rim.min(self.across_bar(k, q)).min(self.round_bar(k, q)),
            // (flat, along two or more: across each)
            _ => on.iter().map(|&k| self.across_bar(k, q)).fold(rim, f64::min),
        }
    }
}

/// The cells of a dome laid as frame and glass, a layer at a time on as
/// many threads as are worth it: each cell depends on nothing but itself,
/// and the layers come back in order. Each cell is frame, glass or nothing
/// by its middle (see [`Cell::told`]), so the dome is cubes alone: a
/// bar's sides and the wall's faces are steps of whole cells.
fn laid(spec: &Spec, glass: Glass, dome: &Dome, threads: Threads) -> Option<Laid> {
    let (low, high) = dome.cells();
    let n = [0, 1, 2].map(|k| (high[k] - low[k]).max(0) as usize);
    // (made first: a box too large to keep is refused before any of it is fitted)
    let mut laid = Laid::new(low, n, spec.most_cells)?;
    let (full, sheet) = (|p: DVec3| dome.full(p), |p: DVec3| dome.sheet(p));
    let layers = threads.map(n[2], (8_000 / (n[0] * n[1]).max(1)).max(1), |z| {
        let mut cells = Vec::new();
        for y in 0..n[1] {
            for x in 0..n[0] {
                let cell = Cell::at(DVec3::new((low[0] + x as i32) as f64, (low[1] + y as i32) as f64, (low[2] + z as i32) as f64));
                // (the wall's own distance first: most of the box is far from it)
                if full(cell.middle) > CELL_REACH {
                    continue;
                }
                if let Some((choice, pane)) = cell.told(&full, &sheet, &|p| dome.bar(p), Faces::Cubes) {
                    cells.push((x + n[0] * y, choice, pane));
                }
            }
        }
        cells
    });
    for (z, cells) in layers.into_iter().enumerate() {
        for (at, choice, pane) in cells {
            laid.put(at + n[0] * n[1] * z, choice, plain(pane));
        }
    }
    if glass.stained() {
        colour_panes(&mut laid, glass, pattern_used(spec) == Pattern::Striped);
    }
    Some(laid)
}

/// A sphere, a dome or a segment glazed, stretched or vaulted (see the
/// module's notes).
///
/// The wall is the shell `thick` through inside the sphere's surface,
/// whether the sphere is solid or hollow: glass is a wall, and a solid
/// ball with a glass skin would be a ball. The bars are posts, strips of
/// the whole wall within half a post of an edge of the tiling, and a pane
/// is the sheet [`CURVED_PANE`] thick at the middle of the wall between.
/// The flat face of a dome or a segment has a rail along its rim, as a
/// greenhouse dome stands on a ring.
///
/// An ellipsoid is laid out as the sphere of its shortest radius squashed
/// to it, so its bars are wider along its longer axes, in proportion. A
/// vaulted sphere's round part is tiled so, and its straight walls or
/// barrel barred as a greenhouse's.
pub(super) fn sphere(spec: &Spec, glass: Glass, threads: Threads) -> Option<Laid> {
    laid(spec, glass, &Dome::new(spec, glass)?, threads)
}

/// A filled circle with glass deeper than `rotunda::GREENHOUSE_PAST`
/// times a circle's usual depth: a round greenhouse (the user, 2026-11-22).
///
/// Its walls are upright, round the circle (an ellipse where it is
/// stretched), from the bottom of its depth to the top, `flat` being the
/// cells the plain circle's depth fills; its roof stands on them, as
/// `spec.rotunda.roof` says: a dome as tall as the circle's radius, which
/// is the vaulted sphere's rotunda; a cone as tall; or a flat lid within
/// the walls' height. Its wall is the circle's Thickness, as a sphere's
/// is, centred on the circle's line as the plain circle's band is, so it
/// stands where the round window would; and it stands open on the ground,
/// with a rail round its foot.
pub(super) fn round_house(spec: &Spec, glass: Glass, flat: Flat, threads: Threads) -> Option<Laid> {
    let up = spec.plane.min(2);
    let (a, b) = others(up);
    let centre = *spec.points.first()?;
    let mut within = spec.stretch.max(DVec3::splat(0.05));
    within[up] = 1.0;
    // (the wall centred on the circle's line, as its band is: the greenhouse stands on the plain circle's footprint)
    let out = spec.thick / 2.0;
    let (across, along) = (spec.radius * within[a] + out, spec.radius * within[b] + out);
    let half = flat.depth as f64 / 2.0;
    let middle = DVec3::new(centre[a], centre[b], flat.w0 as f64 + half);
    let (top, tall) = match spec.rotunda.roof {
        Roof::Dome => (Top::Round, spec.radius + out),
        Roof::Cone => (Top::Cone(spec.radius + out), across.min(along)),
        Roof::Flat => (Top::Flat, across.min(along)),
    };
    let plan = Plan { round: DVec3::new(across, along, tall), straight: DVec3::new(0.0, 0.0, half) };
    let dome = Dome::made(up, middle, plan, top, (flat.w0 as f64, f64::INFINITY), spec.thick, glass);
    laid(spec, glass, &dome, threads)
}
