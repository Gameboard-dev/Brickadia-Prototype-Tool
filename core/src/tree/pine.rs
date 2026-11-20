//! The pine, a spruce or fir: its whorls of boughs and a Christmas
//! tree's decorations (moved out of `tree.rs` by concern, 2026-11-20).

use super::*;

/// A pine: a spruce or fir, the Christmas tree.
///
/// One straight stem, tapering to a single leader, puts out a whorl of
/// boughs for each year's growth, and the tree's whole look follows from a
/// few facts about those boughs (Norway spruce, *Picea abies*):
/// https://en.wikipedia.org/wiki/Picea_abies
///
/// - They come in tiers with air between, four to six to a tier, and each
///   tier is turned from the one below, so no bough shades the next.
/// - The longest are low down and they shorten to the top, which makes
///   the cone; the lowest of all are a little shorter again. The crown is
///   about half as wide as the tree is tall.
/// - The angle changes with height: the top boughs climb at 40 degrees or
///   more, the middle ones stand level, and the lowest hang below level
///   with their tips turned up again, each bough an S.
///   https://bioresources.cnr.ncsu.edu/resources/crown-architecture-and-structural-development-of-young-norway-spruce-trees-picea-abies-karst-a-basis-for-more-realistic-growth-modelling/
/// - A bough is a flat spray: side shoots to left and right, angled
///   forward, longest a third of the way out, hanging a little, so that a
///   bough seen end on is a shallow roof. Near the trunk the bough is bare.
///
/// Each of these is built as it is said. A cone of leaves on a stick has
/// the outline and none of the rest, and builders of brick spruces say the
/// same: what reads as a spruce is the separate drooping tiers.
/// https://fullplatebuilds.com/2018/04/14/spruce-tutorial/
///
/// The needles are not drawn one by one. A side shoot with its needles is
/// a round cone a little over two cells thick, the least that survives
/// the fit at any angle.
pub(super) fn pine(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, droop) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let tiers = tree.count.max(2) as usize;
    // the stem: a fortieth of its height thick at the foot, which is
    // stouter than a forest spruce and what a trunk two bricks thick needs
    // (as thick as asked, and a cell and a half through at the least: under that a trunk is not eight-sided but a stick)
    let foot = ((height * 0.024).max(1.8) * tree.stout()).max(1.0);
    let tip = 0.7;
    // (it once swayed a hundredth of its height, which was a step in its trunk every few cells and could not be seen as a lean. Its two numbers are drawn and not used, so that every seed grows the pine it grew before; they can go only with a change of the save format's version, which may change what a seed grows.)
    let (lean_way, lean) = (g.between(0.0, TAU), 0.0 * g.unit());
    let stem = |z: f64| DVec3::new(lean_way.cos(), lean_way.sin(), 0.0) * (lean * (z / height * PI * 1.5).sin()) + DVec3::Z * z;
    let thick = |z: f64| tip + (foot - tip) * (1.0 - z / height).max(0.0).powf(0.85) + foot * 0.4 * (-z / (foot * 1.6)).exp();
    // (straight and eight-sided: see [`Grown::trunk`])
    let trunk = g.trunk(DVec3::ZERO, height, Base::Held, &thick, TRUNK);

    // bare below, boughs from there to just under the leader
    let (low, high) = (height * g.between(0.09, 0.14), height * 0.93);
    let gap = (high - low) / (tiers - 1) as f64;
    let mut tips = Vec::new();
    // how long a tier's boughs are, as a share of the longest: shortening
    // to the top, and the lowest tiers drawn in a little
    let share = |u: f64| ((1.0 - u).powf(0.9) * 0.9 + 0.1) * (0.84 + 0.16 * (u / 0.12).min(1.0));
    let longest = (0..tiers).map(|tier| share(tier as f64 / (tiers - 1) as f64)).fold(0.0, f64::max);
    for tier in 0..tiers {
        // 0 at the lowest tier, 1 at the highest
        let u = tier as f64 / (tiers - 1) as f64;
        // the tiers closer together towards the top, where each year's growth is shorter
        let z = low + (high - low) * (0.55 * u + 0.45 * (1.0 - (1.0 - u).powf(1.7)));
        let reach = spread * share(u) / longest;
        let boughs = ((4.0 + 3.0 * (1.0 - u)) * (0.75 + 0.5 * full)).round().max(3.0) as usize;
        let turn = g.between(0.0, TAU);
        for k in 0..boughs {
            let way = turn + TAU * (k as f64 + g.between(-0.22, 0.22)) / boughs as f64;
            // (the first of a tier at its full length, so that the tree is as wide as asked)
            let (length, at) = (reach * if k == 0 { 1.0 } else { g.between(0.84, 1.0) }, z + g.between(-0.2, 0.2) * gap);
            tips.push(bough(g, trunk, stem(at), thick(at), way, length, u, full, droop));
        }
        // and between the tiers, a few shorter boughs: fewer the higher
        // up, and none on a thin tree
        let between = (full * 3.2 * (1.0 - u)).round() as usize;
        for _ in 0..between.min(if tier + 1 < tiers { 9 } else { 0 }) {
            let (way, at) = (g.between(0.0, TAU), z + g.between(0.3, 0.7) * gap);
            let length = reach * g.between(0.4, 0.62);
            bough(g, trunk, stem(at), thick(at), way, length, u, full, droop);
        }
    }
    // The leader: the top of the stem in its own needles, to a point,
    // with two small whorls of climbing shoots under it.
    let top = stem(height);
    g.cone(stem(height * 0.9), top - DVec3::Z * 1.0, 1.7, 1.0, LEAF_LIGHT);
    for (down, length) in [(0.035, 4.0), (0.07, 6.5)] {
        let (turn, at) = (g.between(0.0, TAU), stem(height * (1.0 - down)));
        for k in 0..4 {
            let way = turn + TAU * k as f64 / 4.0;
            let out = DVec3::new(way.cos(), way.sin(), 0.0);
            let length = (length * spread / 36.0f64).clamp(3.0, 9.0);
            g.cone(at, at + (out * 0.75 + DVec3::Z * 0.66) * length, 1.2, 0.85, LEAF_LIGHT);
        }
    }
    // The decorations of a Christmas tree. Whatever random numbers they
    // want come from the place each hangs (see [`hash`]) and not from the
    // run the tree is grown with, so that more baubles or a string of
    // lights leaves every bough where it was.
    let seed = tree.seed as u32 ^ 0xC4A1;
    if tree.extras {
        // A star of five points on the leader, flat and facing a side:
        // five long points and five short between them, as a star cut
        // from card is, where five spokes from a ball, which it was, were
        // a starfish.
        let middle = top + DVec3::Z * 7.0;
        let face = DVec3::new(lean_way.cos(), lean_way.sin(), 0.0);
        let level = face.cross(DVec3::Z);
        g.blob(middle, DVec3::new(2.6, 2.6, 2.6) - face.abs() * 1.2, STAR, false);
        for k in 0..10 {
            let a = PI / 2.0 + TAU * k as f64 / 10.0;
            let (long, thick) = if k % 2 == 0 { (7.5, 1.9) } else { (3.2, 2.0) };
            g.cone(middle, middle + (level * a.cos() + DVec3::Z * a.sin()) * long, thick, 0.6, STAR);
        }
    }
    // how far out the boughs' ends are at a height: the tree's outline, for what is hung round it
    let outline = |z: f64| {
        let (mut near, mut far) = (f64::MAX, 2.0);
        for tip in &tips {
            let off = (tip.z - z).abs();
            if off < near {
                (near, far) = (off, (tip.truncate() - stem(tip.z).truncate()).length());
            }
        }
        far
    };
    let (low, high) = tips.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.z), hi.max(p.z)));
    if tree.baubles > 0 && !tips.is_empty() {
        // Baubles: balls of three sizes and three colours, one under the
        // end of a bough and one under its middle, as many of those
        // places as asked for and none within a cell of another.
        let mut hung: Vec<(DVec3, f64)> = Vec::new();
        let mut places: Vec<(f64, DVec3, usize)> = Vec::new();
        for (n, tip) in tips.iter().enumerate() {
            let inner = stem(tip.z).lerp(*tip, 0.62);
            for (k, at) in [*tip, inner].into_iter().enumerate() {
                places.push((hash(n as i32, k as i32, 1, seed), at, n * 2 + k));
            }
        }
        // (in the order of each place's own number, so that asking for more keeps those there were)
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        let wanted = (places.len() as f64 * tree.baubles.clamp(0, 100) as f64 / 100.0).ceil() as usize;
        for (_, at, n) in places {
            if hung.len() >= wanted {
                break;
            }
            let (size, tone) = (hash(n as i32, 0, 2, seed), hash(n as i32, 0, 3, seed));
            let r = if size < 0.3 { 1.9 } else if size < 0.75 { 2.4 } else { 2.9 };
            let c = at - DVec3::Z * (r + 1.6);
            if c.z < r + 0.5 || hung.iter().any(|(other, wide)| other.distance(c) < r + wide + 1.0) {
                continue;
            }
            hung.push((c, r));
            g.blob(c, DVec3::splat(r), if tone < 0.4 { EXTRA } else if tone < 0.75 { BAUBLE_GOLD } else { BAUBLE_PALE }, false);
        }
    }
    if tree.tinsel && high > low {
        // Tinsel: one garland wound down round the tree from its top to
        // its lowest boughs, a turn for every seventeen cells it falls, lying
        // on the ends of the boughs. It is hung up at six places in each
        // turn and sags between them by two cells and a half; and it is
        // ragged, a ball on it every cell and a half, larger and smaller
        // by turns of each place's own number.
        let turns = ((high - low) / 17.0).max(1.5);
        let steps = (turns * 6.0 * 8.0).ceil() as usize;
        let at = |n: usize| {
            let t = n as f64 / steps as f64;
            let (angle, z) = (lean_way + t * turns * TAU, high + 2.0 - (high + 2.0 - low) * t);
            let sag = 2.5 * (angle * 3.0).sin().powi(2);
            // (As far out as `Tree::hang` says, which starts at four fifths
            // of the way to the tree's outline, among the ends of the
            // boughs. Hung always at the outline itself and a cell beyond,
            // it stood off the tree like a hoop wherever it crossed the gap
            // between two tiers, the outline being the reach of the longest
            // bough at each height and most boughs shorter.)
            stem(z) + DVec3::new(angle.cos(), angle.sin(), 0.0) * (outline(z) * tree.hang as f64 / 100.0) - DVec3::Z * sag
        };
        for n in 0..steps {
            let (a, b) = (at(n), at(n + 1));
            g.cone(a, b, 1.0, 1.0, TINSEL);
            let pieces = (a.distance(b) / 1.5).ceil() as usize;
            for k in 0..pieces {
                let r = 0.8 + 0.7 * hash(n as i32, k as i32, 4, seed);
                g.blob(a.lerp(b, k as f64 / pieces as f64), DVec3::new(r, r, r * 0.8), TINSEL, false);
            }
        }
    }
    if tree.lights > 0 && !tips.is_empty() {
        // A bulb, or a candle's flame, is a box two cells each way that
        // stands on the grid, so that it is fitted as one brick: each is
        // to carry one light in the game, and a ball would be several
        // bricks and several lights. (A column whose slanting faces lie
        // beyond its corners is a box.)
        let lamp = |g: &mut Grown, at: DVec3| {
            // (the tree's foot is the middle of a cell across and the bottom of one up: so whole cells are these)
            let c = DVec3::new(at.x.round() + 0.5, at.y.round() + 0.5, at.z.round());
            g.parts.push(Part { shape: Shape::Column { a: c, b: c + DVec3::Z * 2.0, ra: 1.0, rb: 1.0, slack: 1.0, cut: 2.0 }, shade: FLAME });
        };
        if tree.lights == 1 {
            // a string of lights wound round the tree the other way from the tinsel, a bulb every so far along it, just inside the ends of the boughs
            let turns = ((high - low) / 12.0).max(1.5);
            let long = turns * TAU * outline((low + high) / 2.0);
            let bulbs = ((long / 7.0).ceil() as usize).clamp(6, MOST_LIGHTS);
            for n in 0..bulbs {
                let t = (n as f64 + 0.5) / bulbs as f64;
                let (angle, z) = (lean_way + 1.0 - t * turns * TAU, high + 1.0 - (high + 1.0 - low) * t);
                lamp(g, stem(z) + DVec3::new(angle.cos(), angle.sin(), 0.0) * (outline(z) * 0.9 + 0.5) + DVec3::Z * 1.5);
            }
        } else {
            // candles: one standing on the end of a bough, on as many boughs as there may be lights, spread evenly over the tree
            let every = tips.len().div_ceil(MOST_LIGHTS).max(2);
            for tip in tips.iter().skip(1).step_by(every).take(MOST_LIGHTS) {
                let foot = DVec3::new(tip.x.round() + 0.5, tip.y.round() + 0.5, tip.z.round());
                g.parts.push(Part { shape: Shape::Column { a: foot, b: foot + DVec3::Z * 4.0, ra: 1.0, rb: 1.0, slack: 1.0, cut: 2.0 }, shade: WAX });
                // (The flame is one cell through on a candle of two, and so stands to one side of its middle by half a cell. As wide as the candle, the two were fitted as one brick, which is one colour and would be one light the height of the candle.)
                let wick = foot - DVec3::new(0.5, 0.5, -4.0);
                g.parts.push(Part { shape: Shape::Column { a: wick, b: wick + DVec3::Z * 2.0, ra: 0.5, rb: 0.5, slack: 1.0, cut: 1.0 }, shade: FLAME });
            }
        }
    }
}

/// One bough of a pine, from the stem at `from` out the way `way`, `length`
/// long. `u` is how high up the crown it is, 0 to 1. Returns where it ends.
#[allow(clippy::too_many_arguments)]
pub(super) fn bough(g: &mut Grown, trunk: usize, from: DVec3, stem: f64, way: f64, length: f64, u: f64, full: f64, droop: f64) -> DVec3 {
    let out = DVec3::new(way.cos(), way.sin(), 0.0);
    let side = DVec3::new(-way.sin(), way.cos(), 0.0);
    // The angle above level it leaves the stem at, lowest boughs hanging
    // and highest climbing; then how far it sags on the way out, and how
    // far its tip turns up again.
    let leaves_at = -0.2 + 0.95 * u.powf(1.4) - 0.22 * droop * (1.0 - u);
    let (sag, lift) = (droop * 0.55 * (1.0 - 0.7 * u), 0.5 - 0.2 * u);
    let climb = |s: f64| leaves_at - sag * 2.0 * s + (sag * 2.0 + lift) * s * s * s;
    let steps = ((length / 3.5).ceil() as usize).max(3);
    let step = (length - stem * 0.5) / steps as f64;
    let mut path = vec![from + out * stem * 0.5];
    for i in 0..steps {
        let e = climb((i as f64 + 0.5) / steps as f64) + g.between(-0.05, 0.05);
        path.push(path[i] + (out * e.cos() + DVec3::Z * e.sin()) * step);
    }
    let wood = (length * 0.04).clamp(0.8, 2.0);
    let radius: Vec<f64> = (0..=steps).map(|i| wood + (0.6 - wood) * i as f64 / steps as f64).collect();
    let at = |s: f64| {
        let f = (s * steps as f64).min(steps as f64 - 1e-9);
        let i = f as usize;
        (path[i].lerp(path[i + 1], f - i as f64), (path[i + 1] - path[i]).normalize())
    };
    // bare near the stem, and the lower the bough the more of it is bare:
    // its oldest needles are shaded out
    let bare = (0.05 + 0.15 * (1.0 - u)).min(1.0 - 4.0 / length.max(5.0)).max(0.0);
    // the bough's own needles, dark: it is the inside of the spray
    let own = ((1.0 - bare) * steps as f64).ceil() as usize * 2;
    for i in 0..own {
        let (s0, s1) = (bare + (1.0 - bare) * i as f64 / own as f64, bare + (1.0 - bare) * (i + 1) as f64 / own as f64);
        let shade = if i + 2 >= own { LEAF_LIGHT } else { LEAF_DARK };
        g.cone(at(s0).0, at(s1).0, 1.5 - 0.4 * s0, 1.5 - 0.4 * s1, shade);
    }
    // The side shoots, a pair every 2.3 cells: close enough to make one
    // spray, far enough apart that its edge is toothed.
    let widest = length * 0.36 * (0.7 + 0.6 * full);
    let pairs = (((1.0 - bare) * length / 2.3).floor() as usize).max(1);
    for i in 0..pairs {
        let part = (i as f64 + 0.6) / pairs as f64;
        let (p, forward) = at(bare + (1.0 - bare) * part * 0.97);
        // longest a quarter of the way along, tapering to the tip
        let long = widest * (part / 0.25).min(1.0).powf(0.7) * (1.0 - 0.8 * part) * g.between(0.85, 1.12);
        if long < 2.0 {
            continue;
        }
        for hand in [-1.0, 1.0] {
            let mut d = forward * 0.62 + side * hand * 0.78;
            d.z -= 0.2 + 0.4 * droop;
            let d = d.normalize();
            let (middle, end) = (p + d * long * 0.62, p + d * long - DVec3::Z * (0.08 + 0.1 * droop) * long);
            g.cone(p, middle, 1.2, 1.05, LEAF);
            g.cone(middle, end, 1.05, 0.85, LEAF_LIGHT);
            // on a long shoot, shoots of its own, forward and back in turn
            if long >= 6.0 {
                let sprigs = (long / 2.6) as usize;
                for k in 1..sprigs {
                    let along = k as f64 / sprigs as f64;
                    let q = p.lerp(middle, (along / 0.62).min(1.0)).lerp(end, ((along - 0.62) / 0.38).clamp(0.0, 1.0));
                    let toward = if k % 2 == 0 { forward } else { side * hand * 0.4 - forward * 0.8 };
                    let sprig = (d * 0.55 + toward * 0.8 - DVec3::Z * 0.2).normalize() * (long * 0.3 * (1.0 - 0.6 * along)).clamp(2.0, 4.5);
                    g.cone(q, q + sprig, 1.0, 0.8, if k % 2 == 0 { LEAF_LIGHT } else { LEAF });
                }
            }
        }
    }
    let tip = *path.last().unwrap();
    g.limb(path, radius, Some(trunk), 1, LIMB);
    tip
}
