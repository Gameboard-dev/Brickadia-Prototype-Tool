//! Cacti and succulents: the nine kinds the user chose of the thirteen in
//! docs/plan/plants.md Part 2 (2026-11-18), the yucca among them, and the
//! yucca and aloe grown up on trunks into a Joshua tree and a quiver tree.
//!
//! Four builders cover them, each kept to what tells the plant from the
//! others at the sizes the editor builds (plants.md 2.1.1):
//!
//! - a **ribbed stem** ([`ribbed`]) for the saguaro, the organ pipe, the
//!   barrel and the candelabra's branches;
//! - **pads**, flattened balls at angles, for the prickly pear;
//! - **rosettes** of leaves set a golden angle apart for the agave, the aloe
//!   and the echeveria, as the yucca's are;
//! - **trunks that fork** under rosettes, for the yucca and aloe with their
//!   Trunk setting.
//!
//! The colour numbers are the tree's eight, so the palette machinery works
//! unchanged (plants.md 2.2): `LEAF` the ribs' crests, `LEAF_DARK` their
//! grooves, `LEAF_LIGHT` a lit or young part, `TOP` areoles' wool, `EXTRA`
//! spines and teeth, `STAR` flowers, `LIMB` fruit and flower stalks, and
//! `TRUNK` a woody trunk.

use super::{across, turned, vogel, yucca, Base, Grown, Limb, Part, Shape, Tree, EXTRA, GOLDEN_ANGLE, LEAF, LEAF_DARK, LEAF_LIGHT, LIMB, STAR, TOP, TRUNK};
use glam::{DMat3, DQuat, DVec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The most ribs a stem of radius `r` cells can show: a rib reads as one
/// when its crest is at least 2.5 cells from the next (plants.md 2.1.3),
/// so the natural counts of 12 to 35 are held to this.
pub(super) fn most_ribs(r: f64) -> usize {
    (TAU * r / 2.5).floor().max(0.0) as usize
}

/// How a ribbed stem is dressed.
#[derive(Clone, Copy)]
struct Ribs {
    /// the kind's natural count, held to [`most_ribs`]
    count: usize,
    /// how deep a groove is, as a share of the radius; one cell at the least
    depth: f64,
    /// radians the crests turn round the stem per cell along it: spiral ribs
    twist: f64,
    /// the least radius that has ribs: under it a stem is smooth (plants.md 2.5)
    least: f64,
    /// cells between areoles along a crest; 0 for none (the candelabra has none)
    areoles: f64,
    /// how far a central spine stands out from its areole, in cells; 0 for none
    spines: f64,
    /// a barrel's spines are hooked at their tips
    hooked: bool,
    /// thorns in pairs either side of each crest, a euphorbia's in place of areoles
    thorns: bool,
}

/// The radius of a crest tube for grooves `depth` deep on a stem of
/// radius `r` with `n` ribs, and the radius of the groove between them.
///
/// With `n` tubes of radius `rho` whose middles are `c = r - rho` from
/// the axis, the outline half way between two crests is at
/// `c cos(pi/n) + sqrt(rho^2 - c^2 sin^2(pi/n))` (plants.md 2.3.1). That
/// falls as `rho` shrinks, so `rho` is found by halving the interval
/// between the tubes just touching and one tube filling the stem.
fn crest(r: f64, n: usize, depth: f64) -> (f64, f64) {
    let (s, co) = ((PI / n as f64).sin(), (PI / n as f64).cos());
    let groove = |rho: f64| {
        let c = r - rho;
        c * co + (rho * rho - c * c * s * s).max(0.0).sqrt()
    };
    let (mut low, mut high) = (r * s / (1.0 + s) + 1e-6, r);
    // (the deepest groove there is, when the tubes just touch)
    if r - groove(low) <= depth {
        return (low, groove(low));
    }
    for _ in 0..40 {
        let mid = (low + high) / 2.0;
        if r - groove(mid) > depth {
            low = mid;
        } else {
            high = mid;
        }
    }
    (high, groove(high))
}

/// A ribbed stem along `path`, `radius` thick at each of its points.
///
/// The union of a core as thick as the grooves and one tube along each
/// crest. A radius modulated by angle was the brief's suggestion, and is
/// not a distance a fitter may trust: its slope is unbounded at the
/// groove (plants.md 2.3.1). A union of round cones is exact. Each tube
/// follows the stem's own line, offset by its crest's angle in a frame
/// carried along the line without twisting (a parallel transport), so an
/// arm that bends keeps its ribs round the bend.
fn ribbed(g: &mut Grown, path: &[DVec3], radius: &[f64], ribs: &Ribs) {
    let widest = radius.iter().cloned().fold(0.0, f64::max);
    let n = ribs.count.min(most_ribs(widest));
    if widest < ribs.least || n < 3 {
        for i in 1..path.len() {
            g.cone(path[i - 1], path[i], radius[i - 1], radius[i], LEAF);
        }
        return;
    }
    let (rho, _) = crest(widest, n, (ribs.depth * widest).max(1.0));
    // the frame at each point, and how far along the stem it is
    let mut frames = Vec::with_capacity(path.len());
    let mut way = (path[1] - path[0]).normalize();
    // (the ribs turned round by the seed, so no two plants have them in the same place)
    let mut u = turned(across(way), way, g.between(0.0, TAU));
    let mut along = 0.0;
    for i in 0..path.len() {
        if i > 0 {
            along += path[i].distance(path[i - 1]);
            way = (path[i] - path[i - 1]).normalize();
            u = (u - way * u.dot(way)).normalize();
        }
        frames.push((u, way.cross(u), along));
    }
    // (each point's crest tube in proportion to its radius, so the ribs close over a domed top)
    let tube = |i: usize| rho * radius[i] / widest;
    let groove = |i: usize| {
        let (rho, r) = (tube(i), radius[i]);
        let c = r - rho;
        let s = (PI / n as f64).sin();
        c * (PI / n as f64).cos() + (rho * rho - c * c * s * s).max(0.0).sqrt()
    };
    for i in 1..path.len() {
        g.cone(path[i - 1], path[i], groove(i - 1).max(0.5), groove(i).max(0.5), LEAF_DARK);
    }
    let out = |i: usize, angle: f64| {
        let (u, v, _) = frames[i];
        u * angle.cos() + v * angle.sin()
    };
    for k in 0..n {
        let at = |i: usize| TAU * k as f64 / n as f64 + ribs.twist * frames[i].2;
        for i in 1..path.len() {
            let (a, b) = (path[i - 1] + out(i - 1, at(i - 1)) * (radius[i - 1] - tube(i - 1)), path[i] + out(i, at(i)) * (radius[i] - tube(i)));
            g.cone(a, b, tube(i - 1).max(0.5), tube(i).max(0.5), LEAF);
        }
        if ribs.areoles <= 0.0 && !ribs.thorns {
            continue;
        }
        // Along the crest, one every so many cells, the crests offset by
        // half a step in turn so the areoles stand in a lattice.
        let step = ribs.areoles.max(3.0);
        let mut s = step * (0.5 + 0.5 * (k % 2) as f64);
        let mut i = 1;
        while i < path.len() {
            if frames[i].2 < s {
                i += 1;
                continue;
            }
            let t = ((s - frames[i - 1].2) / (frames[i].2 - frames[i - 1].2).max(1e-9)).clamp(0.0, 1.0);
            let (middle, r, rho) = (path[i - 1].lerp(path[i], t), radius[i - 1] + (radius[i] - radius[i - 1]) * t, tube(i - 1) + (tube(i) - tube(i - 1)) * t);
            let angle = at(i - 1) + (at(i) - at(i - 1)) * t;
            let o = out(i - 1, angle).lerp(out(i, angle), t).normalize();
            s += step;
            if r < 1.5 {
                continue;
            }
            if ribs.thorns {
                let tangent = (frames[i].1 * angle.cos() - frames[i].0 * angle.sin()).normalize();
                for hand in [-1.0, 1.0] {
                    g.blob(middle + o * (r - 0.2) + tangent * hand * rho * 0.7, DVec3::splat(0.7), EXTRA, false);
                }
                continue;
            }
            // the wool, a little proud of the crest, which is what the eye finds first
            let wool = middle + o * (r - 0.3);
            g.blob(wool, DVec3::splat(0.8), TOP, false);
            // (a spine on every other areole: on each, they hid the ribs they stand on)
            if ribs.spines > 0.0 && (ribs.hooked || (s / step).round() as i64 % 2 == 0) {
                // (0.9 thick: every cell its line passes through has its
                // middle within that, so its bricks are one piece; thinner,
                // a spine at a slant was cells floating clear of the plant)
                let tip = wool + o * ribs.spines;
                g.cone(wool - o * 0.5, tip, 0.9, 0.9, EXTRA);
                if ribs.hooked {
                    g.cone(tip, tip - frames[i].1 * 1.2 + o * 0.3, 0.9, 0.9, EXTRA);
                }
            }
        }
    }
}

/// A smooth curve through `points`, `steps` points between each pair:
/// Catmull-Rom, so it passes through every point given.
fn smooth(points: &[DVec3], steps: usize) -> Vec<DVec3> {
    let mut out = vec![points[0]];
    for i in 0..points.len() - 1 {
        let (p0, p1, p2) = (points[i.saturating_sub(1)], points[i], points[i + 1]);
        let p3 = points[(i + 2).min(points.len() - 1)];
        for k in 1..=steps {
            let t = k as f64 / steps as f64;
            let (t2, t3) = (t * t, t * t * t);
            out.push(((p1 * 2.0) + (p2 - p0) * t + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2 + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3) * 0.5);
        }
    }
    out
}

/// The radius at each point of `path`, `r` thick but domed over its last
/// `r` of length, as a column cactus's top is: round, not cut off.
fn domed(path: &[DVec3], r: f64) -> Vec<f64> {
    let total: f64 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut along = 0.0;
    path.iter()
        .enumerate()
        .map(|(i, p)| {
            if i > 0 {
                along += p.distance(path[i - 1]);
            }
            let from_top = (total - along).max(0.0);
            if from_top < r {
                r * (1.0 - ((r - from_top) / r).powi(2)).max(0.0).sqrt().max(0.3)
            } else {
                r
            }
        })
        .collect()
}

/// Flowers round the top of a stem whose last point is `top`, leaning
/// out from `up`: a ring of cups, white or red by the colour set, with a
/// fruit or two among them when `fruit`.
fn crown(g: &mut Grown, top: DVec3, up: DVec3, r: f64, fruit: bool) {
    let cups = (3.0 + r * 0.6).round().clamp(3.0, 9.0) as usize;
    let (u, v) = (across(up), up.cross(across(up)));
    let turn = g.between(0.0, TAU);
    let size = (r * 0.28).clamp(0.9, 3.0);
    for k in 0..cups {
        let a = turn + TAU * k as f64 / cups as f64;
        let at = top + (u * a.cos() + v * a.sin()) * r * 0.55 + up * size * 0.3;
        let shade = if fruit && k % 3 == 1 { LIMB } else { STAR };
        g.blob(at, DVec3::new(size, size, size * 1.1), shade, false);
    }
}

/// A saguaro, *Carnegiea gigantea*: one ribbed column with a few arms
/// that leave it low down, run out level, and turn up parallel to it.
/// https://desertmuseum.org/books/nhsd_cactus_.php
///
/// The trunk is a twelfth of the height across its radius, thicker than
/// life (about a twentieth) so that its ribs show at the sizes the editor
/// builds (the user, 2026-11-18). Arms are 0.65 of it, leave between a
/// quarter and over half the height, a golden angle apart round it, and
/// rise to 0.6 to 0.9 of the height. Bend lowers the elbow and lets an
/// arm droop below level before it rises, as old saguaros' do.
pub(super) fn saguaro(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (spiny, droop) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let r = (height / 12.0).min(spread * 0.5).max(1.5);
    let ribs = Ribs { count: 16, depth: 0.14, twist: 0.0, least: 4.0, areoles: 4.0, spines: if r >= 8.0 { 0.8 + 1.4 * spiny } else { 0.0 }, hooked: false, thorns: false };
    let steps = (height / (r * 0.6).max(2.0)).ceil().max(4.0) as usize;
    let wobble = DVec3::new(g.between(-1.0, 1.0), g.between(-1.0, 1.0), 0.0) * r * 0.15;
    let path: Vec<DVec3> = (0..=steps).map(|k| {
        let t = k as f64 / steps as f64;
        DVec3::Z * height * t + wobble * (t * PI).sin()
    }).collect();
    let radius = domed(&path, r);
    let trunk = g.limb_record(path.clone(), radius.clone(), None, 0);
    ribbed(g, &path, &radius, &ribs);
    // the arms, lowest first
    let arms = tree.count.max(0) as usize;
    let turn = g.between(0.0, TAU);
    let ra = r * 0.65;
    let mut tips = vec![(*path.last().unwrap(), DVec3::Z, r)];
    for k in 0..arms {
        let from = height * g.between(0.25, 0.55) * (1.0 - 0.25 * droop);
        let way = turn + k as f64 * GOLDEN_ANGLE;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let at = |z: f64| DVec3::Z * z + wobble * (z / height * PI).sin();
        // out level (or dipping) to its elbow, a quarter turn, then up
        let reach = (r + ra * g.between(1.0, 2.0)).min(spread - ra).max(r + ra * 0.6);
        let dip = droop * ra * g.between(0.8, 1.6);
        let top = height * g.between(0.6, 0.9);
        let elbow = at(from) + out * reach - DVec3::Z * dip;
        let points = [at(from), at(from) + out * (reach * 0.55) - DVec3::Z * dip * 0.6, elbow, elbow + out * ra * 0.5 + DVec3::Z * (ra * 1.2 + dip * 0.5), elbow + out * ra * 0.7 + DVec3::Z * ((top - from) * 0.55 + dip), at(top) + out * (reach + ra * 0.7)];
        let line = smooth(&points, 3);
        let radius = domed(&line, ra);
        g.limb_record(line.clone(), radius.clone(), Some(trunk), 1);
        ribbed(g, &line, &radius, &Ribs { count: 12, ..ribs });
        let n = line.len();
        tips.push((line[n - 1], (line[n - 1] - line[n - 2]).normalize(), ra));
    }
    if tree.extras {
        for (top, up, r) in tips {
            crown(g, top - up * r * 0.25, up, r, true);
        }
    }
}

/// An organ pipe cactus, *Stenocereus thurberi*: many ribbed stems rising
/// from a short shared base, rarely branching.
/// https://en.wikipedia.org/wiki/Stenocereus_thurberi
///
/// Count stems are set round the base by Vogel's model, each leaning out
/// by bend and curving upright, 0.6 to 1.0 of the plant's height. The
/// hedgehog cactus is this kind short (plants.md 2.1.2): a stem shorter
/// than four times its width carries its flowers on its side, a taller
/// one at its tip.
pub(super) fn organ_pipe(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (spiny, splay) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let stems = tree.count.max(1) as usize;
    let r = (height / 16.0).min(spread / (1.1 * (stems as f64).sqrt() + 1.0)).clamp(1.5, 12.0);
    let base = (r * 1.9 * (stems as f64).sqrt() * 0.5).min(spread * 0.6);
    g.limb_record(vec![DVec3::ZERO, DVec3::Z * r], vec![base, base], None, 0);
    g.blob(DVec3::Z * r * 0.4, DVec3::new(base + r * 0.6, base + r * 0.6, r * 1.1), LEAF_DARK, false);
    let ribs = Ribs { count: 14, depth: 0.16, twist: 0.0, least: 4.0, areoles: 4.0, spines: if r >= 8.0 { 0.8 + 1.4 * spiny } else { 0.0 }, hooked: false, thorns: false };
    for k in 0..stems {
        let (far, way) = vogel(k, r * 1.9);
        let way = way + g.between(-0.2, 0.2);
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let foot = out * far.min(base);
        let tall = height * if k == 0 { 1.0 } else { g.between(0.6, 1.0) } - foot.z;
        // leaning out further the further out it stands, then upright
        let lean = (0.08 + splay * 0.55) * (far / base.max(1.0)).min(1.0) + g.between(0.0, 0.08);
        let bow = (spread - r - far.min(base)).max(0.0).min(tall * lean.sin() * 0.6);
        let points = [foot, foot + out * bow * 0.45 + DVec3::Z * tall * 0.25, foot + out * bow * 0.85 + DVec3::Z * tall * 0.55, foot + out * bow + DVec3::Z * tall];
        let line = smooth(&points, 3);
        let radius = domed(&line, r * g.between(0.85, 1.05));
        g.limb_record(line.clone(), radius.clone(), Some(0), 1);
        ribbed(g, &line, &radius, &ribs);
        if tree.extras {
            let n = line.len();
            let up = (line[n - 1] - line[n - 2]).normalize();
            if tall < 4.0 * 2.0 * r {
                // the hedgehog's: buds burst through the side of the stem
                for _ in 0..2 {
                    let a = g.between(0.0, TAU);
                    let at = line[n / 2] + (across(up) * a.cos() + up.cross(across(up)) * a.sin()) * r;
                    g.blob(at, DVec3::splat((r * 0.4).clamp(1.0, 2.5)), STAR, false);
                }
            } else {
                crown(g, line[n - 1] - up * r * 0.3, up, r, true);
            }
        }
    }
}

/// A barrel cactus, *Ferocactus*, or the golden barrel in its colour set:
/// one ribbed body, a ball or a squat column, with a sunken woolly crown.
/// https://arboretum.arizona.edu/synder-preserve-ferocactus-wislizenii
///
/// Its radius follows an ellipse in height, cut by the ground below its
/// widest, so it sits on a flattened foot. Count is its ribs, which its
/// girth holds to as many as can show. Fullness is how long its spines
/// are, hooked at their tips (*F. wislizeni*'s are), and bend leans it.
pub(super) fn barrel(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (spiny, lean) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let w = spread.min(height * 1.1).max(1.5);
    let (middle, half) = (height * 0.45, height * 0.55);
    let way = g.between(0.0, TAU);
    let tilt = DVec3::new(way.cos(), way.sin(), 0.0) * lean * 0.3;
    let steps = (height / 1.5).ceil().max(4.0) as usize;
    let path: Vec<DVec3> = (0..=steps).map(|k| DVec3::Z * height * k as f64 / steps as f64).map(|p| p + tilt * p.z).collect();
    let radius: Vec<f64> = path.iter().map(|p| w * (1.0 - ((p.z - middle) / half).powi(2)).max(0.0).sqrt().max(0.4)).collect();
    g.limb_record(path.clone(), radius.clone(), None, 0);
    ribbed(g, &path, &radius, &Ribs { count: tree.count.max(3) as usize, depth: 0.13, twist: 0.0, least: 3.0, areoles: 3.0, spines: if w >= 8.0 && spiny > 0.0 { 1.2 + 2.5 * spiny } else { 0.0 }, hooked: true, thorns: false });
    let top = *path.last().unwrap();
    g.blob(top - DVec3::Z * w * 0.08, DVec3::new(w * 0.28, w * 0.28, (w * 0.1).max(1.0)), TOP, false);
    if tree.extras {
        let cups = (8.0 + w * 0.4).round().min(16.0) as usize;
        for k in 0..cups {
            let a = TAU * k as f64 / cups as f64;
            g.blob(top + DVec3::new(a.cos(), a.sin(), 0.0) * w * 0.32 - DVec3::Z * w * 0.02, DVec3::splat((w * 0.11).clamp(0.9, 2.5)), STAR, false);
        }
    }
}

/// A candelabra euphorbia, *Euphorbia ingens*: not a cactus, but read as
/// one. A bare woody trunk under a crown of branches that run out and
/// turn up, each in segments pinched at their joints, with four or five
/// sharp ridges, no areoles, and thorns in pairs along the ridges.
/// https://en.wikipedia.org/wiki/Euphorbia_ingens
///
/// Narrow crest tubes on a thin core give the ridges their wings. Count is
/// its branches; bend how far they run out before they rise.
pub(super) fn candelabra(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (dense, out) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let bole = height * g.between(0.3, 0.42);
    let thick = (height / 28.0).max(1.4);
    let trunk = g.trunk(DVec3::ZERO, bole, Base::Sloped, &|z: f64| thick * (1.15 - 0.3 * z / bole), TRUNK);
    let rb = (height / 40.0 * (0.8 + 0.4 * dense)).clamp(1.2, 6.0);
    let ribs = Ribs { count: 5, depth: 0.35, twist: 0.0, least: 1.8, areoles: 3.0, spines: 0.0, hooked: false, thorns: true };
    let branches = tree.count.max(1) as usize;
    let turn = g.between(0.0, TAU);
    let mut tops = Vec::new();
    for k in 0..branches {
        let way = turn + k as f64 * GOLDEN_ANGLE;
        let dir = DVec3::new(way.cos(), way.sin(), 0.0);
        // the inner ones rise sooner; the whorl is a bowl
        let ring = (k as f64 / branches as f64).sqrt();
        let reach = (spread - rb) * (0.25 + 0.75 * ring) * (0.5 + 0.5 * out);
        let from = DVec3::Z * (bole - thick * 0.5) + dir * thick * 0.4;
        let top = height * g.between(0.78, 1.0) * (1.0 - 0.15 * ring);
        let points = [from, from + dir * reach * 0.6 + DVec3::Z * rb, from + dir * reach + DVec3::Z * (rb * 2.5 + reach * 0.2), DVec3::Z * top + dir * reach * 1.04];
        let line = smooth(&points, 4);
        // segments pinched at their joints: every 3 to 6 branch radii
        let mut radius = Vec::with_capacity(line.len());
        let (mut along, mut next) = (0.0, rb * g.between(3.0, 6.0));
        for i in 0..line.len() {
            if i > 0 {
                along += line[i].distance(line[i - 1]);
            }
            let pinch = if along >= next { next += rb * g.between(3.0, 6.0); 0.7 } else { 1.0 };
            radius.push(rb * pinch);
        }
        let n = line.len();
        radius[n - 1] = rb * 0.6;
        g.limb_record(line.clone(), radius.clone(), Some(trunk), 1);
        ribbed(g, &line, &radius, &ribs);
        tops.push((line[n - 1], (line[n - 1] - line[n - 2]).normalize()));
    }
    if tree.extras {
        for (top, up) in tops {
            for k in 0..3 {
                let a = TAU * k as f64 / 3.0 + g.between(0.0, 1.0);
                let at = top + (across(up) * a.cos() + up.cross(across(up)) * a.sin()) * rb * 0.6;
                g.blob(at, DVec3::splat((rb * 0.35).max(0.9)), if k == 0 { LIMB } else { STAR }, false);
            }
        }
    }
}

/// The turn that takes a point into the frame whose axes are `x`, `y`
/// and `z` (each a unit length, square to the others): for a [`Shape::Disc`].
fn into(x: DVec3, y: DVec3, z: DVec3) -> DQuat {
    DQuat::from_mat3(&DMat3::from_cols(x, y, z)).inverse()
}

/// An ellipsoid of half-sizes `radii` along `x`, `y` and `z`, round `c`.
pub(super) fn disc(g: &mut Grown, c: DVec3, x: DVec3, y: DVec3, radii: DVec3, shade: u8) {
    let z = x.cross(y).normalize();
    let y = z.cross(x).normalize();
    g.parts.push(Part { shape: Shape::Disc { c, turn: into(x.normalize(), y, z), inv: 1.0 / radii, least: radii.min_element() }, shade });
}

/// A prickly pear, *Opuntia*: flat pads 1.3 to 2 times as long as wide,
/// each bearing one to three more on its upper rim, turned 20 to 50
/// degrees from it and facing many ways.
/// https://plants.ces.ncsu.edu/plants/opuntia/common-name/prickly-pear-cactus
///
/// A pad is a flattened ball at its own angle, two cells thick at the
/// least. Its areoles are a diagonal lattice of wool on both faces, and in
/// flower its top pads carry cups and red fruit on their rims. Count is
/// its pads, fullness their size, bend how far they sprawl.
pub(super) fn prickly_pear(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (big, sprawl) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let pads = tree.count.max(1) as usize;
    let long = (height * (0.22 + 0.14 * big)).min(spread * 0.9).max(4.0);
    let thick = (long * 0.06).clamp(1.0, 2.0);
    g.limb_record(vec![DVec3::ZERO, DVec3::Z * long * 0.5], vec![thick, thick], None, 0);
    // (where each pad is: its middle, its long axis, its face, its length)
    let mut made: Vec<(DVec3, DVec3, DVec3, f64)> = Vec::new();
    let mut waiting: Vec<(DVec3, DVec3, f64)> = Vec::new();
    let first = 1 + (g.unit() * 2.0 + pads as f64 / 12.0).min(2.0) as usize;
    for k in 0..first {
        let way = g.between(0.0, TAU) + k as f64 * 2.0;
        let lean = g.between(0.05, 0.3) + sprawl * 0.25;
        let axis = (DVec3::Z * lean.cos() + DVec3::new(way.cos(), way.sin(), 0.0) * lean.sin()).normalize();
        let foot = DVec3::new(way.cos(), way.sin(), 0.0) * long * 0.15 * k as f64;
        waiting.push((foot, axis, long * if k == 0 { 1.0 } else { 0.9 }));
    }
    let mut i = 0;
    while i < waiting.len() && made.len() < pads {
        let (foot, axis, l) = waiting[i];
        i += 1;
        let middle = foot + axis * l * 0.45;
        // keeps to its box and above the ground
        if middle.truncate().length() + l * 0.3 > spread || middle.z + l * 0.45 > height + 1.0 || middle.z < l * 0.3 || made.iter().any(|m| m.0.distance(middle) < l * 0.45) {
            continue;
        }
        let face = turned(across(axis), axis, g.between(0.0, TAU));
        let width = l * g.between(0.5, 0.72);
        disc(g, middle, axis, face.cross(axis), DVec3::new(l * 0.5, width * 0.5, thick), if made.len() % 3 == 2 { LEAF_LIGHT } else { LEAF });
        g.limbs.push(Limb { path: vec![foot, foot + axis * l * 0.9], radius: vec![thick, thick], parent: Some(0), level: 1 });
        made.push((middle, axis, face.cross(axis).normalize(), l));
        // one to three on its rim, the further up the fewer
        let children = 1 + (g.unit() * 2.4) as usize;
        for _ in 0..children {
            let rim = g.between(-0.9, 0.9);
            let side = face.cross(axis).normalize();
            let at = middle + axis * l * 0.45 * rim.cos() + side * width * 0.45 * rim.sin();
            let swing = (g.between(0.35, 0.85) + sprawl * 0.3) * rim.signum();
            let mut next = turned(axis, face, swing);
            // (rising, unless it sprawls)
            if next.z < 0.15 - sprawl * 0.3 {
                next = (next + DVec3::Z * 0.4).normalize();
            }
            // (set on the rim and not into the pad: overlapping, two pads read as one lump)
            waiting.push((at + next * l * 0.05, next, l * g.between(0.85, 1.0)));
        }
    }
    // areoles on both faces: a diagonal lattice in each pad's own frame
    for &(middle, axis, side, l) in &made {
        let face = axis.cross(side);
        if l >= 8.0 {
            let step = (l / 6.0).clamp(2.6, 4.0);
            let w = l * 0.32;
            let rows = (l * 0.45 / step) as i32;
            for a in -rows..=rows {
                for b in -(w / step) as i32..=(w / step) as i32 {
                    let (x, y) = (a as f64 * step + if b % 2 == 0 { 0.0 } else { step * 0.5 }, b as f64 * step);
                    if (x / (l * 0.47)).powi(2) + (y / w).powi(2) > 0.8 {
                        continue;
                    }
                    for hand in [-1.0, 1.0] {
                        g.blob(middle + axis * x + side * y + face * hand * (thick - 0.35), DVec3::splat(0.7), TOP, false);
                    }
                }
            }
        }
    }
    if tree.extras {
        // on the rims of the highest pads
        let mut tops: Vec<usize> = (0..made.len()).collect();
        tops.sort_by(|a, b| made[*b].0.z.total_cmp(&made[*a].0.z));
        for &n in tops.iter().take((made.len() / 3).max(1)) {
            let (middle, axis, side, l) = made[n];
            for k in 0..2 {
                let rim = g.between(-0.7, 0.7);
                let at = middle + axis * l * 0.5 * rim.cos() + side * l * 0.3 * rim.sin();
                let s = (l * 0.08).clamp(0.9, 2.2);
                if k == 0 {
                    g.blob(at + axis * s * 0.6, DVec3::new(s, s, s * 1.1), STAR, false);
                } else {
                    g.blob(at + axis * s * 0.5, DVec3::new(s * 0.8, s * 0.8, s * 1.2), LIMB, false);
                }
            }
        }
    }
}

/// One leaf of a rosette: from `from` out along `out` (level), its
/// angle from upright growing from `polar` by `bend` along it, `long`
/// long and `wide` to each side at its root, as two edge ribs meeting at
/// its tip and a middle rib between them, lower, so it is channelled.
/// Returns its edges' points, for teeth.
#[allow(clippy::too_many_arguments)]
fn leaf(g: &mut Grown, from: DVec3, out: DVec3, polar: f64, bend: f64, long: f64, wide: f64, thick: f64, shade: u8) -> Vec<(DVec3, DVec3)> {
    let side = DVec3::Z.cross(out).normalize();
    let steps = 5;
    let mut at = from;
    let mut edges = Vec::new();
    for k in 0..steps {
        let lean = (polar + bend * ((k as f64 + 0.5) / steps as f64).powi(2)).min(2.5);
        let way = DVec3::Z * lean.cos() + out * lean.sin();
        let next = at + way * long / steps as f64;
        let up = way.cross(side).normalize();
        let narrow = |k: usize| wide * (1.0 - (k as f64 / steps as f64).powf(1.3));
        let r = |k: usize| (thick * (1.0 - 0.35 * k as f64 / steps as f64)).max(0.75);
        for hand in [-1.0, 1.0] {
            g.cone(at + side * hand * narrow(k) + up * thick * 0.3, next + side * hand * narrow(k + 1) + up * thick * 0.3, r(k), r(k + 1), shade);
        }
        g.cone(at, next, r(k) * 1.05, r(k + 1), shade);
        edges.push((at + side * narrow(k), at - side * narrow(k)));
        at = next;
    }
    edges.push((at, at));
    edges
}

/// The leaves of a rosette, a golden angle apart, each at its age's
/// angle from upright: the youngest stand in the middle and each older one
/// leans further out (plants.md 2.3.5). Returns each leaf's edges.
#[allow(clippy::too_many_arguments)]
fn rosette(g: &mut Grown, heart: DVec3, leaves: usize, tall: f64, spread: f64, upright: (f64, f64), bend: f64, wide: &dyn Fn(f64) -> f64, thick: f64) -> Vec<Vec<(DVec3, DVec3)>> {
    let turn = g.between(0.0, TAU);
    (0..leaves)
        .map(|n| {
            let age = (n as f64 + 0.5) / leaves as f64;
            let way = turn + n as f64 * GOLDEN_ANGLE;
            let out = DVec3::new(way.cos(), way.sin(), 0.0);
            let polar = upright.0 + (upright.1 - upright.0) * age.powf(0.8) + g.between(-0.06, 0.06);
            let long = (tall - heart.z) * (1.0 - age) + spread * age * 0.95;
            let shade = [LEAF_LIGHT, LEAF, LEAF_DARK][n % 3];
            leaf(g, heart + out * 0.6, out, polar, bend * (0.4 + age), long, wide(age), thick, shade)
        })
        .collect()
}

/// An agave, *Agave americana*: a stemless rosette of broad, thick,
/// channelled grey leaves with teeth along their edges and a dark spine
/// at each tip. In flower, once in its life, a mast two to four times the
/// rosette's height, branching near its top into level arms with yellow
/// clusters.
/// https://en.wikipedia.org/wiki/Agave_americana
///
/// Broad and toothed where the yucca's blades are thin and smooth, so the
/// two are no longer one plant in bricks (plants.md 2.1.4).
pub(super) fn agave(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, bend) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let leaves = tree.count.max(3) as usize;
    let tall = if tree.extras { height * 0.3 } else { height };
    let heart = DVec3::Z * (tall * 0.12).min(2.0);
    let trunk = g.limb(vec![DVec3::ZERO, heart], vec![2.0, 2.0], None, 0, LEAF_DARK);
    let thick = (spread * 0.06).clamp(1.0, 2.2);
    let wide = |age: f64| (1.6 + 2.6 * full) * (0.55 + 0.45 * age) * (spread / 32.0).clamp(0.5, 2.5);
    let edges = rosette(g, heart, leaves, tall, spread, (0.12, 1.25), 0.3 + bend * 1.1, &wide, thick);
    for (n, leaf) in edges.iter().enumerate() {
        g.limbs.push(Limb { path: leaf.iter().map(|e| (e.0 + e.1) / 2.0).collect(), radius: vec![thick; leaf.len()], parent: Some(trunk), level: 1 });
        // teeth every couple of cells along both edges, and the spine at the tip
        let (tip, before) = (leaf[leaf.len() - 1].0, (leaf[leaf.len() - 2].0 + leaf[leaf.len() - 2].1) / 2.0);
        if spread >= 10.0 {
            for k in 1..leaf.len() - 1 {
                if (k + n) % 2 == 0 {
                    let mid = (leaf[k].0 + leaf[k].1) / 2.0;
                    for edge in [leaf[k].0, leaf[k].1] {
                        g.blob(edge + (edge - mid).normalize_or_zero() * thick * 0.9, DVec3::splat(0.65), EXTRA, false);
                    }
                }
            }
        }
        let way = (tip - before).normalize_or_zero();
        g.cone(tip, tip + way * (2.0 + 2.0 * full).min(spread * 0.15), 0.75, 0.45, EXTRA);
    }
    if tree.extras {
        let top = DVec3::Z * height;
        let r = (height * 0.012).clamp(1.0, 2.5);
        g.cone(heart, top, r * 1.4, r * 0.8, LIMB);
        // level arms on the upper part of the mast, each with a cluster at its end
        let arms = (height / 8.0).clamp(4.0, 14.0) as usize;
        for k in 0..arms {
            let t = 0.55 + 0.42 * k as f64 / arms as f64;
            let way = k as f64 * GOLDEN_ANGLE;
            let out = DVec3::new(way.cos(), way.sin(), 0.0);
            let from = heart.lerp(top, t);
            let long = (height * 0.12 * (1.1 - t)).max(2.5);
            let end = from + out * long + DVec3::Z * long * 0.25;
            g.cone(from, end, r * 0.8, r * 0.6, LIMB);
            g.blob(end + DVec3::Z * 0.8, DVec3::new(long * 0.4 + 1.0, long * 0.4 + 1.0, long * 0.3 + 1.0), STAR, false);
        }
    }
}

/// An aloe, *Aloe vera* or *A. arborescens*, or a haworthia in the zebra
/// colour set: a rosette of narrower, more upright fleshy leaves, flecked
/// white (a rule of `Model::shade`), with small pale teeth on a large one.
/// In flower, an unbranched spike of hanging tubes.
/// https://en.wikipedia.org/wiki/Aloe_vera
///
/// With Trunk above 0 it stands on a trunk that forks in two again and
/// again, a quiver tree (see [`on_trunk`]).
pub(super) fn aloe(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    if tree.trunk > 0 {
        return on_trunk(g, tree, height, spread, aloe, true);
    }
    let (full, bend) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let leaves = tree.count.max(3) as usize;
    let tall = if tree.extras { height * 0.45 } else { height };
    let heart = DVec3::Z * (tall * 0.1).min(2.0);
    let trunk = g.limb(vec![DVec3::ZERO, heart], vec![1.6, 1.6], None, 0, LEAF_DARK);
    let thick = (spread * 0.07).clamp(1.0, 1.8);
    let wide = |age: f64| (0.9 + 1.6 * full) * (0.6 + 0.4 * age) * (spread / 20.0).clamp(0.5, 2.5);
    let edges = rosette(g, heart, leaves, tall, spread, (0.08, 0.85), 0.2 + bend * 0.9, &wide, thick);
    for leaf in &edges {
        g.limbs.push(Limb { path: leaf.iter().map(|e| (e.0 + e.1) / 2.0).collect(), radius: vec![thick; leaf.len()], parent: Some(trunk), level: 1 });
        if spread >= 15.0 {
            for k in (1..leaf.len() - 1).step_by(2) {
                let mid = (leaf[k].0 + leaf[k].1) / 2.0;
                g.blob(leaf[k].0 + (leaf[k].0 - mid).normalize_or_zero() * thick * 0.8, DVec3::splat(0.6), TOP, false);
            }
        }
    }
    if tree.extras {
        let top = DVec3::Z * height;
        let r = (height * 0.015).clamp(0.8, 1.8);
        g.cone(heart, top, r * 1.2, r * 0.7, LIMB);
        let bells = ((height - tall) / 1.8).max(3.0) as usize;
        for k in 0..bells {
            let t = k as f64 / bells as f64;
            let way = k as f64 * GOLDEN_ANGLE;
            let at = heart.lerp(top, 0.6 + 0.4 * t) + DVec3::new(way.cos(), way.sin(), 0.0) * (r + 1.0);
            g.blob(at - DVec3::Z * 0.8, DVec3::new(0.9, 0.9, 1.7), if t > 0.75 { LEAF_LIGHT } else { STAR }, false);
        }
    }
}

/// An echeveria, or a houseleek in its colour set: a tight low rosette of
/// short fleshy spoon leaves, the outer lying nearly flat and the inner
/// standing up, with small rosettes on short runners round it as fullness
/// rises ("hen and chicks", plants.md 2.1.2), and an arching stalk of small
/// bells in flower.
/// https://plants.ces.ncsu.edu/plants/echeveria/
pub(super) fn echeveria(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (offsets, open) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let chicks = (offsets * 8.0).round() as usize;
    let mother = if chicks > 0 { spread * 0.68 } else { spread };
    g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![1.0, 1.0], None, 0);
    spoons(g, DVec3::ZERO, tree.count.max(6) as usize, height.min(mother * 1.2), mother, open);
    let turn = g.between(0.0, TAU);
    for k in 0..chicks {
        let way = turn + k as f64 * GOLDEN_ANGLE;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let size = mother * g.between(0.25, 0.4);
        let at = out * (mother * 0.85 + size * 0.9).min(spread - size);
        g.cone(out * mother * 0.5 + DVec3::Z * 0.6, at + DVec3::Z * 0.6, 0.6, 0.6, LEAF_DARK);
        spoons(g, at, ((tree.count as f64) * 0.4).max(6.0) as usize, size * 0.9, size, open);
    }
    if tree.extras {
        let way = turn + 1.0;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let rise = (height * 1.6).max(mother * 1.2);
        let points = [DVec3::Z * height * 0.4, out * mother * 0.3 + DVec3::Z * rise * 0.8, out * mother * 0.75 + DVec3::Z * rise, out * mother * 1.05 + DVec3::Z * rise * 0.85];
        let line = smooth(&points, 3);
        for w in line.windows(2) {
            g.cone(w[0], w[1], 0.7, 0.6, LIMB);
        }
        for p in line.iter().skip(line.len() / 2) {
            g.blob(*p - DVec3::Z * 0.9, DVec3::new(0.9, 0.9, 1.2), STAR, false);
        }
    }
}

/// One echeveria rosette at `foot`: `leaves` spoon leaves, each a
/// flattened ball tipped with a point, packed by the golden angle.
fn spoons(g: &mut Grown, foot: DVec3, leaves: usize, tall: f64, spread: f64, open: f64) {
    let turn = g.between(0.0, TAU);
    let heart = foot + DVec3::Z * (tall * 0.35).max(1.0);
    g.blob(heart - DVec3::Z * tall * 0.15, DVec3::new(spread * 0.3, spread * 0.3, tall * 0.3), LEAF_LIGHT, false);
    for n in 0..leaves {
        let age = (n as f64 + 0.5) / leaves as f64;
        let way = turn + n as f64 * GOLDEN_ANGLE;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        // upright in the middle, nearly flat at the outside
        let polar = 0.25 + (1.05 + 0.4 * open) * age.powf(0.7);
        let along = DVec3::Z * polar.cos() + out * polar.sin();
        let long = spread * (0.3 + 0.7 * age) * 0.62;
        let flat = along.cross(DVec3::Z.cross(out)).normalize_or_zero();
        let side = DVec3::Z.cross(out).normalize();
        let middle = heart + out * spread * 0.05 * age + along * long * 0.55;
        let thick = (long * 0.16).clamp(0.9, 2.0);
        disc(g, middle, along, side, DVec3::new(long * 0.55, long * 0.32, thick), if n % 2 == 0 { LEAF } else { LEAF_LIGHT });
        // the point, a little up off the spoon's end
        let tip = middle + along * long * 0.55;
        g.cone(tip - along * 0.3, tip + along * (long * 0.1).max(0.6) - flat * 0.2, 0.6, 0.45, LEAF_DARK);
    }
}

/// A yucca, or with Trunk above 0 a Joshua tree (*Yucca brevifolia*): the
/// rosette as it was (see `tree::yucca`) on the ground, or rosettes at the
/// ends of a trunk's branches.
pub(super) fn yucca_plant(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    if tree.trunk > 0 {
        on_trunk(g, tree, height, spread, yucca, false);
    } else {
        yucca(g, tree, height, spread);
    }
}

/// A rosette plant grown up on a trunk (the user's Trunk setting,
/// 2026-11-18, plants.md question 2.7.2): a Joshua tree of yuccas or a
/// quiver tree of aloes.
///
/// The trunk rises a third of the height or more, the more the higher
/// Trunk is, and forks into branches, more times the higher it is. A
/// quiver tree, *Aloidendron dichotomum*, forks in two each time, in a
/// plane turned a quarter from the last, so its crown is a dome of even
/// tips ([Wikipedia](https://en.wikipedia.org/wiki/Aloidendron_dichotomum)).
/// A Joshua tree branches where it has flowered, unevenly, into crooked
/// arms ([Wikipedia](https://en.wikipedia.org/wiki/Yucca_brevifolia)). A
/// smaller rosette of the kind is grown at each tip, as it is on the
/// ground, and moved there, as a bed's flowers are (see `tree::bed`).
fn on_trunk(g: &mut Grown, tree: &Tree, height: f64, spread: f64, rosette: fn(&mut Grown, &Tree, f64, f64), quiver: bool) {
    let t = tree.trunk.clamp(0, 100) as f64 / 100.0;
    let bole = height * (0.32 + 0.3 * t);
    let r = (height / 26.0) * (0.7 + 0.6 * t);
    let r = r.max(1.2);
    let forks = 1 + (t * 3.2) as usize;
    let small = Tree { trunk: 0, count: (tree.count as f64 * 0.55).max(8.0) as i32, ..*tree };
    let (head, wide) = ((height - bole) * 0.55, (spread * (0.42 - 0.18 * t)).max(4.0));
    let trunk = g.limb(vec![DVec3::ZERO, DVec3::Z * bole * 0.5, DVec3::Z * bole], vec![r * 1.3, r * 1.05, r], None, 0, TRUNK);
    // (a branch: from, its way, its radius, how many forks deep)
    let mut waiting = vec![(DVec3::Z * bole, DVec3::Z, r, 0usize, g.between(0.0, TAU))];
    let room = (height - bole - head * 0.7).max(2.0);
    while let Some((from, way, radius, depth, plane)) = waiting.pop() {
        if depth == forks {
            let (parts, limbs) = (g.parts.len(), g.limbs.len());
            rosette(g, &small, head, wide);
            g.shift(parts, limbs, from - DVec3::Z * head * 0.08);
            continue;
        }
        let arms = if quiver { 2 } else { 2 + (g.unit() < 0.35) as usize };
        let long = room / forks as f64 * g.between(0.85, 1.15);
        for k in 0..arms {
            let spread_angle = if quiver { 0.42 } else { g.between(0.45, 0.85) };
            let side = DVec3::new(plane.cos(), plane.sin(), 0.0);
            let hand = if arms == 2 { [-1.0, 1.0][k] } else { [-1.0, 0.0, 1.0][k] };
            let hinge = side.cross(way);
            let hinge = if hinge.length() > 1e-6 { hinge.normalize() } else { DVec3::X };
            let mut next = turned(way, hinge, spread_angle * hand);
            if !quiver {
                next = (next + DVec3::new(g.between(-0.2, 0.2), g.between(-0.2, 0.2), 0.0)).normalize();
            }
            // (kept rising, and the tips within the plant's reach)
            next = (next + DVec3::Z * 0.25).normalize();
            let mut end = from + next * long;
            let out = end.truncate().length();
            if out > spread - wide * 0.8 {
                let keep = (spread - wide * 0.8).max(0.0) / out;
                end = DVec3::new(end.x * keep, end.y * keep, end.z);
            }
            let thin = (radius * 0.72).max(0.9);
            let middle = from.lerp(end, 0.5) + if quiver { DVec3::ZERO } else { DVec3::new(g.between(-1.0, 1.0), g.between(-1.0, 1.0), 0.0) * long * 0.08 };
            g.limb(vec![from, middle, end], vec![radius, (radius + thin) / 2.0, thin], Some(trunk), depth as u8 + 1, if depth == 0 { TRUNK } else { LIMB });
            g.forks.push((radius, vec![thin; arms]));
            waiting.push((end, (end - middle).normalize(), thin, depth + 1, plane + FRAC_PI_2));
        }
    }
}
