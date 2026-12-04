//! The coconut and date palms: a leaning trunk and a crown of fronds
//! placed by rule (moved out of `tree.rs` by concern, 2026-11-20).

use super::*;

/// A palm: a coconut palm, *Cocos nucifera*.
///
/// One slender stem with no branch on it anywhere, and at its top a single
/// crown of fronds. The figures are a coconut palm's:
/// https://www3.ctahr.hawaii.edu/gsp/doc/Forestry/Little_Skolmen_CFT/CFT_Cocos_nucifera.pdf
///
/// - The trunk is swollen at the foot, nearly twice as thick as higher
///   up, and above that hardly tapers. It leans from the foot and curves
///   back to upright, having grown towards the light. It is ringed with
///   the scars of fallen fronds.
/// - The fronds are a quarter to a third of the tree's height long, each
///   set 137.5 degrees round from the last (see [`GOLDEN_ANGLE`]). The
///   youngest stand nearly upright in the middle, older ones arch out
///   with their tips hanging, and the oldest hang down against the trunk.
/// - A frond is pinnate: a midrib with a row of narrow leaflets down each
///   side, shortest at its two ends, drooping from the rib.
///
/// The trunk is eight-sided, as asked for and as brick palms are built, of
/// short lengths each a little wider at its top than the next is at its
/// foot: that step is the ring.
/// https://fullplatebuilds.com/2018/11/21/palm-tree-tutorial/
///
/// The fronds are placed by rule and not grown by a general branching
/// model, as Weber and Penn do with their fan mode for palms: a palm has
/// one level of structure, and the rule says it directly.
pub(super) fn palm(g: &mut Grown, tree: &Tree, height: f64, spread: f64, date: bool) {
    let (full, lean) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let fronds = tree.count.max(3) as usize;
    // the upper fronds stand above the top of the trunk by about a third of their length
    let top = (height - spread * 0.34).max(height * 0.45);
    // A date palm, *Phoenix dactylifera*, is the same plant in other
    // proportions: a trunk half as thick again, upright, rough all the
    // way up with the stumps of cut fronds; three times the fronds, stiff
    // and nearly straight, set all round into a ball, the lowest hanging;
    // and narrow leaflets held up in a V.
    // https://en.wikipedia.org/wiki/Date_palm
    // (as thick as asked: its rings, its swollen foot and the boss under its crown are all so many of this, and follow)
    let slim = ((height * 0.021).max(1.6) * if date { 1.55 } else { 1.0 } * tree.stout()).max(1.3);
    // The lean: steepest at the foot, gone by the top. The slope at
    // height t (0 to 1) is `steep * (1 - t)^1.7`, and the stem's place is
    // the sum of the slopes below it.
    // (And steeper the more it leans, by its fourth power, so that Bend at
    // its top is a palm grown out over a beach, its crown some 42 degrees
    // from its foot (a date palm's 18), and near its start, 45, much as it
    // was. The slope at the foot was the Bend times 0.85 alone: at 100 the
    // crown stood 17 degrees off, and a landscape's palms, 20 to 70, 4 to
    // 13, which the user found "imperceptible", 2026-11-23. Coastal coconut
    // palms lean 20 to 45 degrees and more out to the light over the shore.)
    let (way, steep) = (g.between(0.0, TAU), if date { 0.3 * lean + 0.6 * lean.powi(4) } else { 0.85 * lean + 1.6 * lean.powi(4) });
    let (wave, wave_at) = (g.between(-0.012, 0.012) * top * (0.3 + lean), g.between(0.0, TAU));
    let towards = DVec3::new(way.cos(), way.sin(), 0.0);
    let cross = DVec3::new(-way.sin(), way.cos(), 0.0);
    let middle = |z: f64| {
        let t = (z / top).clamp(0.0, 1.0);
        towards * (steep * top * (1.0 - (1.0 - t).powf(2.7)) / 2.7) + cross * (wave * (t * TAU * 0.8 + wave_at).sin() * t) + DVec3::Z * z
    };
    // The foot was swollen by three quarters of the trunk, nearly twice
    // as wide as near the top. A coconut palm's trunk is "slender and
    // slightly swollen at the base" (World Agroforestry, Cocos nucifera),
    // and swells by 0.3 (the user asked on 2026-11-18 that no trunk be
    // too wide at its foot; plants.md §6). The date palm was made a near
    // column too, and the user judged it better as it was on the pictures
    // (2026-11-18): it keeps its three quarters.
    let (taper, swell) = if date { (0.22, 0.75) } else { (0.22, 0.3) };
    let thick = |z: f64| slim * (1.0 + taper * (1.0 - z / top)) + slim * swell * (-z / (slim * 2.4)).exp();
    // the trunk, ring by ring
    let ring = (slim * 1.5).clamp(3.0, 7.0).round();
    let rings = (top / ring).ceil() as usize;
    let mut path = Vec::new();
    for i in 0..rings {
        let (z0, z1) = (i as f64 * ring, ((i + 1) as f64 * ring).min(top));
        let (a, b) = (middle(z0), middle(z1));
        let run = (b - a).truncate().length() / (z1 - z0).max(1e-9);
        // (the last may be cut short by the top of the trunk, and widens by as much less)
        let (ra, rb) = (thick(z0) - 0.3, thick(z1) - 0.3 + if date { 1.3 } else { 0.65 } * (z1 - z0) / ring);
        // (its middle line moves `run` across for each one up and its size `taper`, and a side can rise by both at once)
        let slack = 1.0 / (1.0 + (run + ((rb - ra) / (z1 - z0).max(1e-9)).abs()).powi(2)).sqrt();
        // its top cell is the scar: a ring of another colour
        let scar = (z1 - 1.0).max(z0);
        let at = a.lerp(b, (scar - z0) / (z1 - z0).max(1e-9));
        let r_at = ra + (rb - ra) * (scar - z0) / (z1 - z0).max(1e-9);
        if scar > z0 {
            g.parts.push(Part { shape: Shape::Column { a, b: at, ra, rb: r_at, slack, cut: 0.0 }, shade: TRUNK });
        }
        g.parts.push(Part { shape: Shape::Column { a: at, b, ra: r_at, rb, slack, cut: 0.0 }, shade: LIMB });
        path.push(a);
    }
    let heart = middle(top);
    path.push(heart);
    let radius = path.iter().map(|p| thick(p.z)).collect();
    let trunk = g.limb_record(path, radius, None, 0);
    // the fibre and old leaf bases under the crown
    g.blob(heart - DVec3::Z * slim * 0.3, DVec3::new(slim * 1.5, slim * 1.5, slim * 1.9), STAR, false);

    let longest = spread;
    for i in 0..fronds {
        // 0 for the youngest, 1 for the oldest
        let age = i as f64 / (fronds - 1).max(1) as f64;
        let way = i as f64 * GOLDEN_ANGLE + g.between(-0.15, 0.15);
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let side = DVec3::new(-way.sin(), way.cos(), 0.0);
        // The angle from upright it leaves the crown at, and how much
        // further it has turned over by its tip: a young frond stands and
        // arches a little, an old one leaves level and hangs.
        let leaves_at = if date { 0.1 + 2.1 * age } else { 0.12 + 1.32 * age.powf(0.85) } + g.between(-0.07, 0.07);
        let arch = (0.75 + 0.95 * age) * g.between(0.85, 1.15) * if date { 0.3 } else { 1.0 };
        let length = longest * (0.5 + 0.5 * (age * 3.0).min(1.0)) * g.between(0.9, 1.06);
        let steps = ((length / 3.0).ceil() as usize).max(4);
        let from = heart + out * slim * 0.5 - DVec3::Z * (age * slim * 1.6) + DVec3::Z * slim * 0.8;
        let mut rib = vec![from];
        let mut ways = Vec::new();
        for k in 0..steps {
            let s = (k as f64 + 0.5) / steps as f64;
            let polar = (leaves_at + arch * s.powf(1.7)).min(3.0);
            let d = DVec3::Z * polar.cos() + out * polar.sin();
            ways.push(d);
            rib.push(rib[k] + d * length / steps as f64);
        }
        let radius: Vec<f64> = (0..=steps).map(|k| 1.35 - 0.55 * k as f64 / steps as f64).collect();
        // The leaflets, a pair every three cells from a fifth of the way
        // along: the stalk below that is bare.
        let tone = if age < 0.22 { LEAF_LIGHT } else if age > 0.72 { LEAF_DARK } else { LEAF };
        let long = length * 0.27 * (0.65 + 0.7 * full) * if date { 0.6 } else { 1.0 };
        let pairs = (length * 0.82 / 3.0).floor() as usize;
        for k in 0..pairs {
            let s = 0.18 + 0.82 * (k as f64 + 0.5) / pairs as f64;
            let f = (s * steps as f64).min(steps as f64 - 1e-9);
            let (n, forward) = (f as usize, ways[f as usize]);
            let p = rib[n].lerp(rib[n + 1], f - n as f64);
            // the frond's underside: square to the rib, in the plane it arches in
            let under = side.cross(forward) * -1.0;
            let under = if under.z > 0.0 && forward.z.abs() < 0.95 { -under } else { under };
            // shortest at the two ends of the rib
            let leaflet = long * ((PI * (0.1 + 0.86 * (s - 0.18) / 0.82)).sin().powf(0.6)).max(0.25) * g.between(0.9, 1.1);
            for hand in [-1.0, 1.0] {
                // held out to the side on a young frond, hanging on an old one
                let hang = if date { -0.25 } else { 0.15 + 0.75 * age };
                let d = (side * hand * (1.0 - 0.5 * hang) + under * hang + forward * 0.38 - DVec3::Z * (0.15 + 0.45 * age)).normalize();
                let bend = (d - DVec3::Z * 0.55).normalize();
                let (elbow, end) = (p + d * leaflet * 0.55, p + d * leaflet * 0.55 + bend * leaflet * 0.45);
                g.cone(p, elbow, 1.1, 1.0, tone);
                g.cone(elbow, end, 1.0, 0.75, if tone == LEAF_DARK { LEAF_DARK } else { LEAF });
            }
        }
        g.limb(rib, radius, Some(trunk), 1, TOP);
    }
    // the spear: the newest frond, still furled, standing in the middle
    g.cone(heart, heart + (DVec3::Z + towards * 0.08) * longest * 0.42, 1.3, 0.7, LEAF_LIGHT);
    if tree.extras && date {
        // dates: bunches hanging on stalks from under the crown
        for k in 0..6 {
            let way = k as f64 * GOLDEN_ANGLE;
            let out = DVec3::new(way.cos(), way.sin(), 0.0);
            let (from, to) = (heart - DVec3::Z * slim, heart + out * slim * 3.0 - DVec3::Z * slim * 3.5);
            g.cone(from, to, 1.0, 0.9, LIMB);
            for n in 0..7 {
                let off = g.any_way();
                g.blob(to + DVec3::new(off.x, off.y, off.z.abs() * -1.5) * slim * 0.7 - DVec3::Z * n as f64 * 0.4, DVec3::splat(1.3), EXTRA, false);
            }
        }
    } else if tree.extras {
        // coconuts, in a cluster under the crown round the trunk
        let nut = (slim * 1.0).max(2.2);
        let nuts = 6 + (g.unit() * 4.0) as usize;
        for k in 0..nuts {
            let way = k as f64 * GOLDEN_ANGLE;
            let at = heart + DVec3::new(way.cos(), way.sin(), 0.0) * (slim + nut * 0.9) - DVec3::Z * (slim * 1.6 + nut * 1.1 * (k % 3) as f64);
            g.blob(at, DVec3::splat(nut), EXTRA, false);
        }
    }
}
