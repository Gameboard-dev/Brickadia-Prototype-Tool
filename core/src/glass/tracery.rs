//! Compass-and-ruler tracery: the shapes a Gothic window's stone is drawn
//! with, as signed distances (negative inside the glass), for the
//! Cathedral subject ([`super::cathedral`]).
//!
//! Every shape is circles and straight lines, as a mason sets tracery out
//! with compasses and a rule (Havemann and Fellner, "Generative parametric
//! design of Gothic window tracery", 2004): a light's sides are two spokes,
//! its head a semicircle, an equilateral pointed arch or three foils; a
//! foil's lobes are circles tangent to their roundel and to each other,
//! of radius `g sin(pi/k) / (1 + sin(pi/k))` in a roundel of radius `g`;
//! a pointed light is split into two lights and a roundel above them by
//! the same rule again. Distances and not cell tests, so that the same
//! drawing gives each cell its piece and the lead's own layer its smooth
//! outline (see `stained::Picture::ridge`).
//!
//! A ring of `count` copies is drawn from one of them: a place is folded
//! into the right half of its copy ([`fold`]), so the whole is exactly
//! symmetric by construction, its mirror image to the last bit.

use std::f64::consts::{PI, TAU};

use glam::DVec2;

/// A place folded into one of `count` copies round the middle (see
/// [`fold`]).
#[derive(Clone, Copy, Debug)]
pub struct Folded {
    /// the place in its copy: x along the copy's middle line from the
    /// middle, y across it, never negative
    pub q: DVec2,
    /// which copy, counted clockwise from straight up
    pub copy: u32,
    /// whether the place is clockwise of the copy's middle line
    pub right: bool,
}

/// `p` (from the middle, y up) folded into its copy of `count` copies
/// round, their middle lines at `k * TAU / count` clockwise from straight
/// up, or half a copy on from that where `staggered`. The angle is taken
/// from the place's mirror image on the right, so a place and its mirror
/// image fold to the same `q`.
pub fn fold(p: DVec2, count: u32, staggered: bool) -> Folded {
    let step = TAU / count as f64;
    let offset = if staggered { step / 2.0 } else { 0.0 };
    let r = p.length();
    let theta = p.x.abs().atan2(p.y);
    let j = ((theta - offset) / step).round();
    let local = theta - offset - j * step;
    let q = DVec2::new(r * local.cos(), r * local.abs().sin());
    // (on the left the copies run the other way: copy -j, or -j - 1 where staggered)
    let n = count as i64;
    let (copy, right) = if p.x >= 0.0 { (j as i64, local >= 0.0) } else { (-(j as i64) - staggered as i64, local < 0.0) };
    Folded { q, copy: copy.rem_euclid(n) as u32, right }
}

/// The gap between copy `copy` and the next clockwise, for a place on
/// the `right` of `copy` or on the left of the next: a shape that lies
/// across the line between two copies is one piece.
pub fn gap(f: &Folded, count: u32) -> u32 {
    if f.right { f.copy } else { (f.copy + count - 1) % count }
}

/// How far `q` is outside a disc of radius `r` about `c`.
pub fn disc(q: DVec2, c: DVec2, r: f64) -> f64 {
    (q - c).length() - r
}

/// How far `q` (a folded place, y up to the copy's edge) is from the
/// glass between its copy's two spokes, each spoke stone `s` wide along
/// the line between two copies of half angle `h`.
pub fn between_spokes(q: DVec2, h: f64, s: f64) -> f64 {
    s / 2.0 - (q.x * h.sin() - q.y * h.cos())
}

/// The shape of a light's head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    /// a semicircle
    Round,
    /// an equilateral pointed arch: two arcs of the light's width, each
    /// struck from the other's springing
    Pointed,
    /// three foils: two at the springing and one above
    Trefoil,
    /// pointed, split into two pointed lights with a roundel over them
    /// (geometric tracery: the rule applied again inside the light)
    Twin,
}

impl Head {
    /// How far above its springing the head's glass rises, in half widths.
    pub fn rise(self) -> f64 {
        match self {
            Head::Round => 1.0,
            Head::Trefoil => 1.3,
            Head::Pointed | Head::Twin => 3f64.sqrt(),
        }
    }
}

/// Where a light's head springs, and its glass's half width there, for a
/// light whose spokes have half angle `h`, stone `s` wide, its head's
/// glass topping out at `top`: solved directly, the half width growing
/// along the light as `u tan h - s / (2 cos h)`.
pub fn springing(top: f64, h: f64, s: f64, head: Head) -> (f64, f64) {
    let f = head.rise();
    let b = s / 2.0 / h.cos();
    let sp = (top + f * b) / (1.0 + f * h.tan());
    (sp, sp * h.tan() - b)
}

/// How far `q` is outside a light's head glass of half width `w`
/// springing at `sp`, along x; no bound below the springing.
pub fn head(q: DVec2, sp: f64, w: f64, kind: Head) -> f64 {
    let u = q.x - sp;
    if u <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let v = q.y.abs();
    match kind {
        Head::Round => DVec2::new(u, v).length() - w,
        Head::Pointed | Head::Twin => DVec2::new(u, v + w).length() - 2.0 * w,
        // (two lobes of half the width at the springing, tangent on the middle line, a third above overlapping both)
        Head::Trefoil => (DVec2::new(u, v - w / 2.0).length() - w / 2.0).min(DVec2::new(u - 0.8 * w, v).length() - w / 2.0),
    }
}

/// The two lights and the roundel of a twin head (see [`Head::Twin`]),
/// for a place `q` in the right half of the light: how far it is outside
/// the right light's glass (bounded by `s` of mullion on the middle line
/// and its own pointed head) and outside the roundel's, the roundel's
/// middle and its glass's radius. The roundel is tangent inside the main
/// arch and outside both small ones: its centre `sqrt(5) / 2` of the half
/// width above the springing, its radius half the half width.
pub fn twin(q: DVec2, sp: f64, w: f64, s: f64) -> (f64, f64, DVec2, f64) {
    let u = q.x - sp;
    let v = q.y.abs();
    let mullion = s / 2.0 - v;
    let small = if u <= 0.0 { f64::NEG_INFINITY } else { (DVec2::new(u, v).length() - w).max(DVec2::new(u, v - w).length() - w) + s / 2.0 };
    let centre = DVec2::new(sp + 1.25f64.sqrt() * w, 0.0);
    let glass = w / 2.0 - s / 2.0;
    (mullion.max(small), disc(q, centre, glass), centre, glass)
}

/// A vesica, a pointed oval of two arcs, along x from `a` to `b` and
/// `half` wide at its middle: how far `q` is outside it.
pub fn vesica(q: DVec2, a: f64, b: f64, half: f64) -> f64 {
    let m = (a + b) / 2.0;
    let l = (b - a) / 2.0;
    let rho = (l * l + half * half) / (2.0 * half);
    let d = rho - half;
    disc(q, DVec2::new(m, -d), rho).max(disc(q, DVec2::new(m, d), rho))
}

/// A foil of `k` lobes in a round opening of glass radius `g` about the
/// origin of `q`, a lobe pointing at angle `turn` from +x: how far `q` is
/// outside its glass, how far from the lead round its centre piece
/// (infinite where it has none), and which piece it is in (0 the centre,
/// `1 + i` lobe `i`). The lobes are tangent to the opening and to each
/// other; a disc at the middle reaching their points of contact joins
/// them into one opening, its cusps stone.
pub fn foil(q: DVec2, g: f64, k: u32, turn: f64) -> (f64, f64, u32) {
    let kf = k as f64;
    let sin = (PI / kf).sin();
    let lobe = g * sin / (1.0 + sin);
    let reach = g - lobe;
    let middle = reach * (PI / kf).cos();
    let angle = (q.y.atan2(q.x) - turn).rem_euclid(TAU);
    let i = ((angle / (TAU / kf)).round() as u32) % k;
    let c = DVec2::from_angle(turn + i as f64 * TAU / kf) * reach;
    let open = disc(q, c, lobe).min(q.length() - middle).max(q.length() - g);
    // (a centre piece of its own where it is 3 cells across inside its lead)
    let centred = middle >= 2.0;
    let lead = if centred { (q.length() - middle).abs() } else { f64::INFINITY };
    (open, lead, if centred && q.length() < middle { 0 } else { 1 + i })
}

/// The glass radius of a foil's lobes in an opening of glass radius `g`.
pub fn lobe(g: f64, k: u32) -> f64 {
    let sin = (PI / k as f64).sin();
    g * sin / (1.0 + sin)
}

/// The largest roundel centred on the line at half angle `h` (between two
/// copies) and between radii `from` and `to` that keeps clear of the
/// glass `outside` measures (how far a place is outside it): its distance
/// along that line and its glass radius, leaving `s` of stone round it.
pub fn spandrel(from: f64, to: f64, h: f64, s: f64, outside: impl Fn(DVec2) -> f64) -> (f64, f64) {
    let dir = DVec2::new(h.cos(), h.sin());
    let mut best = (from, f64::NEG_INFINITY);
    for step in 0..=48 {
        let t = from + (to - from) * step as f64 / 48.0;
        let g = (outside(dir * t) - s).min(to - t - s / 2.0).min(t - from - s / 2.0);
        if g > best.1 {
            best = (t, g);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place and its mirror image fold alike, and a place is in the
    /// copy whose middle line is nearest it.
    #[test]
    fn a_place_and_its_mirror_image_fold_alike() {
        for count in [6, 8, 12, 16, 24] {
            for staggered in [false, true] {
                for k in 0..500 {
                    let p = DVec2::new((k as f64 * 0.731).sin() * 40.0, (k as f64 * 1.37).cos() * 40.0);
                    let (a, b) = (fold(p, count, staggered), fold(DVec2::new(-p.x, p.y), count, staggered));
                    assert_eq!(a.q, b.q);
                    let step = TAU / count as f64;
                    let middle = a.copy as f64 * step + if staggered { step / 2.0 } else { 0.0 };
                    let angle = p.x.atan2(p.y).rem_euclid(TAU);
                    let off = (angle - middle + PI).rem_euclid(TAU) - PI;
                    assert!(off.abs() <= step / 2.0 + 1e-9 && (off >= 0.0) == a.right || off.abs() < 1e-9, "{count} {staggered} {p:?}: {a:?}");
                }
            }
        }
    }

    /// A foil's lobes touch their opening: the glass reaches the opening's
    /// edge at each lobe's tip and not between two lobes.
    #[test]
    fn a_foils_lobes_reach_its_opening() {
        for k in 3..=6 {
            let (g, turn) = (10.0, 0.3);
            let tip = DVec2::from_angle(turn) * (g - 0.01);
            let cusp = DVec2::from_angle(turn + PI / k as f64) * (g - 0.5);
            assert!(foil(tip, g, k, turn).0 < 0.0 && foil(cusp, g, k, turn).0 > 0.0, "{k}");
        }
    }
}
