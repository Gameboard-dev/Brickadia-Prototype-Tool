//! The share of a join's fillet each place gets, by the angle at which the
//! two surfaces meet (see [`crease`], and the top of `blend.rs` for the
//! formula). A fillet belongs in a crease: two faces in one plane get none,
//! and the join there is the plain union.

#[cfg(test)]
use super::fillet;
use super::{Joined, MOST};
use glam::DVec3;

/// How far from a place a form's distance is asked, to find which way it
/// rises there (see [`rise_of`]), in cells of the join's lattice.
const NUDGE: f64 = 0.1;

/// The corners of a tetrahedron about a place, each `NUDGE` along every
/// axis from it. A form's distance at these four gives which way it rises
/// with four askings, where central differences take six
/// (<https://iquilezles.org/articles/normalsSDF/>, "tetrahedron technique").
const TETRA: [DVec3; 4] = [DVec3::new(1.0, -1.0, -1.0), DVec3::new(-1.0, -1.0, 1.0), DVec3::new(-1.0, 1.0, -1.0), DVec3::new(1.0, 1.0, 1.0)];

/// Which way, and how fast, a distance rises at a place, from its values at
/// the four [`TETRA`] corners about it. For a true distance this is the
/// surface's normal, and of length 1.
fn rise_of(v: [f64; 4]) -> DVec3 {
    (TETRA[0] * v[0] + TETRA[1] * v[1] + TETRA[2] * v[2] + TETRA[3] * v[3]) / (4.0 * NUDGE)
}

/// How far either side of a crease the two forms are compared (see
/// [`crease`]), in cells: less than a sample's spacing, and far enough that
/// the rounding of a distance's arithmetic does not show.
const ACROSS: f64 = 0.25;

/// What share of its fillet a place gets, 0 to 1, by how sharply the two
/// surfaces meet in the crease the fillet fills: none where they lie in one
/// plane (two cubes side by side with their tops level), all of it where
/// they meet square or sharper (the inside corner of an L), and between
/// them `1 - cos` of the angle between their normals, eased by a
/// [smoothstep](https://en.wikipedia.org/wiki/Smoothstep) so that the
/// fillet comes in with no new crease of its own. `pair` gives the two
/// distances at a place, whose minimum is the hard union; `a` and `b` are
/// their values at `p`, and `ga` and `gb` which way they rise there.
///
/// The smooth minimum alone adds material wherever two distances are
/// close, whatever the angle. Where two faces lie in one plane and face
/// the same way, both distances are about the same just outside them, and
/// it lifted the surface by up to `k / 4` all along the seam: a ridge of
/// wedges standing proud of both faces. A fillet belongs only in a crease.
///
/// The angle is taken at the crease and not at `p`. At `p` it was tried
/// first, and missed the ridge: just outside a box's edge its distance is
/// measured to the edge, or to the plane of a side buried in the other
/// box, so the two normals there are far apart where the faces that show
/// are level. So `p` is moved to where the two distances are equal (one
/// step of [Newton's method](https://en.wikipedia.org/wiki/Newton%27s_method),
/// along the difference of their normals), and the hard union is compared
/// either side of that place, `ACROSS` along the same line. In a crease it
/// bends there: for two planes whose normals are `phi` apart its second
/// difference is `-2 * ACROSS * sin(phi / 2)`, and `1 - cos(phi)` is
/// `2 * sin(phi / 2)^2`. Where the faces are level it does not bend at
/// all, edges or no.
///
/// Weighed in a model of the seam before it was written: a box's edge on
/// the other's face, flush, by a Euclidean distance and by the larger of
/// two planes' (as a cube's top is measured), at a blend of 4. The
/// normals at `p` left a ridge 0.45 and 0.95 cells high; the normals at
/// the equal place 0.1 and 0.2, at its kink; this none at all. In a crease
/// at 90 degrees all three give the whole fillet, and at 45 a fifth of it,
/// about what a round fillet of radius `k` is deep there.
///
/// Two other ways were set aside. A round union of a fixed radius
/// (<https://mercury.sexy/hg_sdf/>, `fOpUnionRound`) fills wherever both
/// distances are under the radius, and lifts a level seam just the same. A
/// smaller blend at a level seam is no blend at all: the fillet is the
/// thing to scale, by the angle, as a gradient-based blend does
/// (Gourmel and others, "A gradient-based implicit blend", 2013).
pub(super) fn crease(pair: impl Fn(DVec3) -> (f64, f64), p: DVec3, (a, b): (f64, f64), (ga, gb): (DVec3, DVec3), k: f64) -> f64 {
    let apart = ga - gb;
    let square = apart.length_squared();
    // (normals alike: the two surfaces run side by side, with no crease between them; not a number counts the same)
    if !(square > 1e-6) {
        return 0.0;
    }
    let step = (a - b) / square;
    // (a crease further off than this is so shallow that its share is under a twentieth, and is taken as none)
    if !(step.abs() * square.sqrt() < 2.0 * k + 2.0) {
        return 0.0;
    }
    let at = p - apart * step;
    let across = apart / square.sqrt() * ACROSS;
    let union = |q: DVec3| {
        let (a, b) = pair(q);
        a.min(b)
    };
    let bend = 2.0 * union(at) - union(at + across) - union(at - across);
    // (a form "far" there: no crease of the two is near)
    if !bend.is_finite() {
        return 0.0;
    }
    let half = (bend / (2.0 * ACROSS)).max(0.0);
    let open = (2.0 * half * half).min(1.0);
    open * open * (3.0 - 2.0 * open)
}

/// The smooth minimum of two forms' distances at `p`, its fillet shared out
/// by [`crease`]: the solid a join of two forms is, to check a fit against.
/// `pair` gives both distances at a place.
#[cfg(test)]
pub(super) fn blended(pair: impl Fn(DVec3) -> (f64, f64), p: DVec3, k: f64) -> f64 {
    let (a, b) = pair(p);
    let most = fillet(a, b, k);
    if most == 0.0 {
        return a.min(b);
    }
    let around = TETRA.map(|t| pair(p + t * NUDGE));
    a.min(b) - most * crease(&pair, p, (a, b), (rise_of(around.map(|v| v.0)), rise_of(around.map(|v| v.1))), k)
}

/// The most fillets one join weighs (see [`crease`]): one for each two
/// forms that add, and one for each form taken away.
pub(super) const PAIRS: usize = MOST * (MOST + 1) / 2;

/// What share of its fillet each pair of a join's forms gets at one place,
/// in the order of `Joined::pairs`.
pub(super) type Shares = [f64; PAIRS];

/// How much more than the blend two distances may differ by at a place and
/// its shares still be weighed: a sample is at most 1.74 from a corner of
/// its cell, over which a difference of two distances changes by up to
/// twice that, and the rim of a hole is a fillet of the rounded union, a
/// quarter of a blend from the plain one.
const WEIGHED: f64 = 5.0;

impl Joined {
    /// The two distances pair `s` of [`Joined::pairs`] puts together by
    /// their minimum, where the parts' own are `d`. For a hole, what is left
    /// is the larger of the rest and the hole's inside, `max(rest, -d)`,
    /// which is `-min(-rest, d)`: the crease of the rim is the crease of
    /// that minimum. The rest is the plain union of the parts that add,
    /// with no fillet: a fillet's own share is not known where this is asked.
    fn sides(&self, d: &[f64; MOST], s: usize) -> (f64, f64) {
        let (i, j) = self.pairs[s];
        if i != j {
            return (d[i], d[j]);
        }
        let rest = (0..self.parts.len()).filter(|p| self.carve[*p].is_none()).map(|p| d[p]).fold(f64::INFINITY, f64::min);
        (-rest, d[i])
    }

    /// [`Joined::sides`] at a place: of a pair that adds, its two parts
    /// alone are asked.
    fn sides_at(&self, p: DVec3, s: usize) -> (f64, f64) {
        let (i, j) = self.pairs[s];
        if i != j {
            return (self.own(i, p), self.own(j, p));
        }
        self.sides(&self.each(p), s)
    }

    /// The blend of pair `s`.
    fn blend(&self, s: usize) -> f64 {
        let (i, j) = self.pairs[s];
        if i == j { self.carve[i].unwrap_or(0.0) } else { self.k[i][j] }
    }

    /// Whether pair `s` has a fillet that may reach a sample near a place
    /// where the parts' own distances are `d`.
    fn weighed(&self, d: &[f64; MOST], s: usize) -> bool {
        let (a, b) = self.sides(d, s);
        a.is_finite() && b.is_finite() && (a - b).abs() < self.blend(s) + WEIGHED
    }

    /// The share of its fillet each pair gets at `p`, where the parts' own
    /// distances are `d` (see [`crease`]). Which way each part rises is
    /// asked only where some fillet may reach: four more askings of every
    /// part, and three of the two in each crease.
    pub(super) fn shares(&self, p: DVec3, d: &[f64; MOST]) -> Shares {
        let mut w = [0.0; PAIRS];
        if !(0..self.pairs.len()).any(|s| self.weighed(d, s)) {
            return w;
        }
        let around = TETRA.map(|t| self.each(p + t * NUDGE));
        for (s, w) in w.iter_mut().enumerate().take(self.pairs.len()) {
            if self.weighed(d, s) {
                let sides = around.map(|e| self.sides(&e, s));
                *w = crease(|q| self.sides_at(q, s), p, self.sides(d, s), (rise_of(sides.map(|v| v.0)), rise_of(sides.map(|v| v.1))), self.blend(s));
            }
        }
        w
    }
}
