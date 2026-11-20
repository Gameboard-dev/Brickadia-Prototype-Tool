//! The bushes and flowers of a garden: the hedge, peony, hydrangea,
//! petunia, reeds, cypress, yucca, daisies, daffodils, a flower bed,
//! boxwood, sunflower and tulip (moved out of `tree.rs` by concern,
//! 2026-11-20).

use super::*;

/// A hedge: box clipped to a wall, as long as it is asked to be.
///
/// The same plant as the boxwood and the same tufts of leaves, held to
/// another outline: a long box with its top a little narrower than its
/// foot (the "batter" a hedge is clipped to, so that light reaches its
/// base) and its edges rounded.
/// https://www.rhs.org.uk/plants/types/hedges/pruning-hedges
///
/// It is a kind of its own and not a setting of the boxwood. A bush is
/// round and has a number of stems; a hedge has a length, and is a row of
/// plants, each with its own few stems showing at the foot. One kind with
/// both would have had a length that did nothing to a round bush.
///
/// The tufts are set on the top and the sides in rows, each row half a
/// step along from the last, and pushed in by a random amount the
/// looseness sets: at none it is freshly clipped, at full it has grown
/// out. The inside is filled, so no light shows through it.
pub(super) fn hedge(g: &mut Grown, tree: &Tree, height: f64, spread: f64, long: f64, closed: bool) {
    let (dense, loose) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    // (`closed`: it comes round to its own start, and has no ends)
    let long = long.max(2.0);
    let mass = (spread * (0.26 + 0.1 * dense)).clamp(2.6, height * 0.3);
    let foot = height * 0.1;
    // half its width at a height: narrower towards the top
    let half = |z: f64| (spread - mass * 0.6) * (1.0 - 0.14 * (z / height));
    // the inside: a row of large masses along its middle
    let inner = (spread - mass).max(2.0);
    let fill = ((2.0 * long / inner).ceil() as usize).max(1);
    for n in 0..=fill {
        // (stopping short of the two ends, which the tufts close)
        let reach = if closed { long } else { (long - inner - mass * 0.4).max(0.0) };
        let x = -reach + 2.0 * reach * n as f64 / fill as f64;
        g.blob(DVec3::new(x, 0.0, foot + (height - foot) * 0.5), DVec3::new(inner, inner, ((height - foot) * 0.5 - mass * 0.4).max(2.0)), LEAF_DARK, true);
    }
    // the plants it is a row of: each a few stems from the ground
    let plants = tree.count.max(1) as usize;
    let trunk = g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![1.2, 1.2], None, 0);
    for n in 0..plants {
        let x = -long + 2.0 * long * (n as f64 + 0.5) / plants as f64;
        for _ in 0..2 + (g.unit() * 2.0) as usize {
            let from = DVec3::new(x + g.between(-0.2, 0.2) * spread, g.between(-0.35, 0.35) * spread, 0.0);
            let to = from + DVec3::new(g.between(-0.3, 0.3) * spread, g.between(-0.2, 0.2) * spread, foot + mass);
            let thick = g.between(1.0, 1.5);
            let bent = from.lerp(to, 0.5) + g.any_way() * 0.8;
            g.limb(vec![from, bent, to], vec![thick, thick * 0.9, thick * 0.8], Some(trunk), 1, TRUNK);
        }
    }
    // the tufts: rows along the top and down each side
    let step = mass * 1.15;
    let along = ((2.0 * long / step).ceil() as usize).max(1);
    // (kept inside the hedge's size, its clusters of leaves and all)
    let extras = tree.extras;
    let tuft = |g: &mut Grown, at: DVec3, outward: DVec3| {
        tuft(g, mass, loose, extras, at, outward, 0.0, &|at, r| {
            let (far, wide) = (if closed { long } else { (long - r - 1.7).max(0.0) }, (spread - r - 1.7).max(0.0));
            DVec3::new(at.x.clamp(-far, far), at.y.clamp(-wide, wide), at.z.clamp(foot + r * 0.4, height - r * 0.8))
        })
    };
    let across = ((2.0 * half(height) / step).ceil() as usize).max(1);
    let up = (((height - foot) / step).ceil() as usize).max(1);
    for i in 0..=along {
        for j in 0..=across {
            let x = -long + (2.0 * long) * (i as f64 + 0.5 * (j % 2) as f64) / along as f64;
            tuft(g, DVec3::new(x.min(long), -half(height) + 2.0 * half(height) * j as f64 / across as f64, height), DVec3::Z);
        }
        for k in 0..up {
            let z = foot + mass * 0.6 + (height - foot - mass * 0.6) * k as f64 / up as f64;
            let x = (-long + (2.0 * long) * (i as f64 + 0.5 * (k % 2) as f64) / along as f64).min(long);
            for side in [-1.0, 1.0] {
                tuft(g, DVec3::new(x, side * (half(z) + mass * 0.3), z), DVec3::Y * side);
            }
        }
    }
    // and its two ends, if it has them
    for end in if closed { vec![] } else { vec![-1.0, 1.0] } {
        for j in 0..=across {
            for k in 0..up {
                let z = foot + mass * 0.6 + (height - foot - mass * 0.6) * k as f64 / up as f64;
                tuft(g, DVec3::new(end * long, -half(z) + 2.0 * half(z) * j as f64 / across as f64, z), DVec3::X * end);
            }
        }
    }
}

/// A peony, *Paeonia lactiflora*, of the double kind, or a clump of them.
///
/// A double peony's bloom is many petals in rounds: a few broad guard
/// petals outside, and inside them round after round of narrower ones,
/// the innermost made over from stamens. It opens from a hard round bud,
/// through a soft ball, to a full-blown bowl with its guard petals laid
/// back and, in a semi-double, a heart of yellow stamens showing.
/// https://americanpeonysociety.org/?p=35
/// https://en.wikipedia.org/wiki/Paeonia_lactiflora
///
/// The petals are set by the golden angle, the innermost first, which
/// puts no petal behind another in any round (see [`vogel`]); rings of
/// petals, the other way, stack them in spokes. Each petal is two ribs
/// side by side that leave the heart leaning out by an angle of its own
/// and curl back in along their length. Opening is those two numbers:
/// in the bud every petal stands nearly upright and curls over hard, so
/// the bloom is a ball; full blown, the outer petals lean right out and
/// lie nearly straight, and each round inside leans and uncurls less.
/// So one setting takes the same petals from bud to bowl.
///
/// The plant is a clump of stems from one crown, leaning apart, each with
/// a few leaves of three lobed leaflets and one bloom at its top.
pub(super) fn peony(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, open) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let stems = tree.count.max(1) as usize;
    let turn = g.between(0.0, TAU);
    for plant in 0..stems {
        // the first upright, the rest leaning out from the crown, a golden angle apart
        let way = turn + plant as f64 * GOLDEN_ANGLE;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let lean = if plant == 0 { 0.06 } else { g.between(0.22, 0.5) };
        let tall = height * if plant == 0 { 1.0 } else { g.between(0.72, 0.95) };
        let bloom = spread * if plant == 0 { 1.0 } else { g.between(0.8, 0.98) };
        let top = tall - bloom * (0.55 + 0.25 * (1.0 - open));
        let steps = 7;
        let stem = |t: f64| out * (1.5 * (plant.min(1) as f64) + lean * top * (t + 0.6 * t * t) / 1.6) + DVec3::Z * top * t;
        let thick = (tall * 0.028).clamp(1.2, 1.8);
        let limb = g.limb((0..=steps).map(|k| stem(k as f64 / steps as f64)).collect(), vec![thick; steps + 1], None, 0, TRUNK);
        // the leaves: each a stalk with three lobed leaflets
        let leaves = 3 + (tall / 30.0) as usize;
        let around = g.between(0.0, TAU);
        for n in 0..leaves {
            let t = 0.22 + 0.55 * n as f64 / (leaves - 1).max(1) as f64;
            let at = around + n as f64 * GOLDEN_ANGLE;
            let (to, side) = (DVec3::new(at.cos(), at.sin(), 0.0), DVec3::new(-at.sin(), at.cos(), 0.0));
            let long = bloom * (1.1 - 0.4 * t) * (0.7 + 0.5 * full);
            let stalk = stem(t) + (to * 0.85 + DVec3::Z * 0.5) * long * 0.45;
            g.cone(stem(t), stalk, 1.0, 0.9, LIMB);
            for leaflet in [-1.0, 0.0, 1.0] {
                let along = (to + side * leaflet * 0.9 - DVec3::Z * 0.2).normalize();
                blade(g, stalk, along, along.cross(DVec3::Z).normalize_or_zero(), long * if leaflet == 0.0 { 0.8 } else { 0.62 }, 1, 0.42, 0.18);
            }
            g.limbs.push(Limb { path: vec![stem(t), stalk], radius: vec![1.0, 0.9], parent: Some(limb), level: 1 });
        }
        // the bloom
        let axis = (stem(1.0) - stem(0.88)).normalize();
        let (u, v) = (across(axis), axis.cross(across(axis)));
        let heart = stem(1.0);
        g.cone(heart - axis * 1.0, heart + axis * bloom * 0.12, thick, bloom * 0.3, LIMB);
        // the stamens, which only an open bloom shows
        for k in 1..=((bloom * 0.22 / 1.2).powi(2)) as usize {
            let (far, at) = vogel(k, 1.2);
            g.blob(heart + (u * at.cos() + v * at.sin()) * far + axis * bloom * 0.3, DVec3::splat(1.2), STAR, false);
        }
        let petals = (22.0 + 22.0 * full + bloom) as usize;
        for k in 0..petals {
            // 0 for the innermost, 1 for the guard petals
            let t = (k as f64 + 0.5) / petals as f64;
            let at = k as f64 * GOLDEN_ANGLE;
            let (to, round) = (u * at.cos() + v * at.sin(), v * at.cos() - u * at.sin());
            // how far it leans out where it leaves the heart, and how hard it curls back in
            let leans = 0.25 + 0.5 * t + open * (0.2 + 0.95 * t.powf(1.3));
            let curl = (1.0 - open * (0.35 + 0.6 * t)) * (1.5 + 0.9 * t);
            let long = bloom * (0.46 + 0.44 * t) * (0.86 + 0.14 * open);
            let wide = 0.6 + 1.3 * t;
            for hand in [-1.0, 1.0] {
                let mut place = heart + axis * bloom * (0.18 + 0.1 * (1.0 - t)) + to * bloom * (0.05 + 0.2 * t) + round * hand * wide * 0.5;
                for step in 0..3 {
                    let angle: f64 = leans - curl * (step as f64 + 0.5) / 3.0;
                    let next = place + (axis * angle.cos() + to * angle.sin() + round * hand * 0.12 * (1.0 - step as f64)).normalize() * long / 3.0;
                    g.cone(place, next, 1.25 - 0.1 * step as f64, 1.15 - 0.1 * step as f64, if t < 0.5 { EXTRA } else { TOP });
                    place = next;
                }
            }
        }
    }
}

/// The twigs of a bare tree at the end of a branch: forks of thin shoots,
/// `deep` forks of them, each shorter than the last.
///
/// A tree in leaf ends its branches where they are a cell thick, with
/// the leaves hiding the stop. Bare, that stop is a stump. The twigs
/// carry the branching on: they cannot thin as real twigs do, a cell
/// being the least that is built, so they are told from the branches by
/// their number and their shortness and not by their thickness. `fine`
/// is how slender the tree's habit is: a beech's twigs are many, straight
/// and close-angled, an oak's fewer, stouter and crooked.
#[allow(clippy::too_many_arguments)]
pub(super) fn twigs(g: &mut Grown, from: DVec3, way: DVec3, long: f64, deep: u8, fine: f64, crooked: f64, hold: &dyn Fn(DVec3) -> DVec3) {
    let mut waiting = vec![(from, way, long, deep)];
    while let Some((at, way, long, left)) = waiting.pop() {
        let way = (way + g.any_way() * (0.15 + 0.5 * crooked) + DVec3::Z * 0.12).normalize();
        let end = hold(at + way * long * g.between(0.8, 1.2));
        let thick = 0.95 - 0.1 * fine;
        g.cone(at, end, thick, thick - 0.1, LIMB);
        if left > 0 {
            let hinge = turned(across(way), way, g.between(0.0, TAU));
            let angle = g.between(0.4, 0.6) + 0.35 * (1.0 - fine);
            waiting.push((end, turned(way, hinge, angle), long * 0.78, left - 1));
            waiting.push((end, turned(way, hinge, -angle * g.between(0.5, 1.0)), long * 0.78, left - 1));
            // (a beech carries its leader on between the two as well)
            if fine > 0.5 && left > 1 {
                waiting.push((end, way, long * 0.85, left - 2));
            }
        }
    }
}

/// A hydrangea: a mophead, *Hydrangea macrophylla*.
///
/// A rounded shrub about as wide as it is tall, of broad leaves, carrying
/// at the ends of its shoots large domed heads of flowers. A head is some
/// hundreds of florets, each of four petal-like sepals, and is blue on
/// acid ground and pink on chalk.
/// https://plants.ces.ncsu.edu/plants/hydrangea-macrophylla/
///
/// The shrub is the boxwood's (stems by forks, tufts of leaves over a
/// dome) with larger, fewer tufts, for a leaf a hand long. The heads
/// stand on the upper part of the dome, a golden angle apart. A head is
/// not a ball: its florets are set over a cap by Vogel's model (see
/// [`vogel`]), and each floret is four small balls in a cross about a
/// middle of another colour, lying on the cap. Four cells across is the
/// least a cross can be, so a head has a few dozen florets where the
/// plant's has hundreds; what is kept is that the head is a dome of
/// separate four-parted flowers. The florets of a head are of two colour
/// numbers, mixed, which the sets paint as two tones of one colour or as
/// the blue running to pink of a bush on middling ground.
pub(super) fn hydrangea(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (dense, loose) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let heads = tree.count.max(1) as usize;
    let mass = (spread * (0.26 + 0.1 * dense)).clamp(2.8, height * 0.3);
    let head = (spread * 0.3).min(height * 0.28).max(3.0);
    let heart = DVec3::Z * height * 0.48;
    let dome = DVec3::new((spread - mass * 0.9).max(2.0), (spread - mass * 0.9).max(2.0), (height * 0.5 - head * 0.7).max(2.0));
    // a few stems from the ground, to show at its foot
    let trunk = g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![1.2, 1.2], None, 0);
    let turn = g.between(0.0, TAU);
    for k in 0..5 {
        let way = turn + TAU * k as f64 / 5.0 + g.between(-0.3, 0.3);
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let (from, to) = (out * spread * g.between(0.08, 0.2), out * spread * g.between(0.3, 0.5) + DVec3::Z * height * 0.4);
        let bent = from.lerp(to, 0.5) + g.any_way() * 1.2;
        g.limb(vec![from, bent, to], vec![1.4, 1.2, 1.0], Some(trunk), 1, TRUNK);
    }
    // the leaves: tufts over the dome, the lowest left out
    let tufts = ((0.8 + 0.7 * dense) * 4.0 * dome.x * dome.z.max(dome.x) / (mass * mass)).ceil() as usize;
    for n in 0..tufts {
        let up = 1.0 - 2.0 * (n as f64 + 0.5) / tufts as f64;
        if up < -0.7 {
            continue;
        }
        let (level, way) = ((1.0 - up * up).sqrt(), n as f64 * GOLDEN_ANGLE);
        let at = heart + DVec3::new(level * way.cos(), level * way.sin(), up) * dome * (1.0 - loose * g.between(0.0, 0.3));
        let r = mass * g.between(0.75, 1.15);
        g.leaves(DVec3::new(at.x, at.y, at.z.max(r * 0.8)), DVec3::new(r, r, r * 0.7));
    }
    // the heads: over the upper two thirds of the dome
    for n in 0..heads {
        let up = 1.0 - 1.25 * (n as f64 + 0.5) / heads as f64;
        let (level, way) = ((1.0 - up * up).sqrt(), n as f64 * GOLDEN_ANGLE + turn);
        let normal = (DVec3::new(level * way.cos(), level * way.sin(), up) + DVec3::Z * 0.35).normalize();
        let size = head * g.between(0.8, 1.1);
        let middle = heart + DVec3::new(level * way.cos(), level * way.sin(), up) * dome + normal * size * 0.25;
        let (u, v) = (across(normal), normal.cross(across(normal)));
        // a green cushion under the florets, so that no light shows through the head
        g.blob(middle - normal * size * 0.15, DVec3::splat(size * 0.62), LEAF_DARK, false);
        let apart = 3.3;
        for k in 1..=((size / apart).powi(2) * 2.4) as usize {
            let (far, at) = vogel(k, apart * 0.62);
            if far > size {
                break;
            }
            // on a cap: the further out, the further round the dome of the head
            let round = far / size * 1.25;
            let out = u * at.cos() + v * at.sin();
            let face = (normal * round.cos() + out * round.sin()).normalize();
            let floret = middle + face * size * 0.78;
            let (a, b) = (across(face), face.cross(across(face)));
            let twist = g.between(0.0, TAU);
            let shade = if g.unit() < 0.5 { TOP } else { EXTRA };
            for petal in 0..4 {
                let to = twist + TAU * petal as f64 / 4.0;
                g.blob(floret + (a * to.cos() + b * to.sin()) * 1.15, DVec3::splat(1.0), shade, false);
            }
            g.blob(floret + face * 0.55, DVec3::splat(0.75), STAR, false);
        }
    }
}

/// A petunia: a garden petunia of the spreading kind, *Petunia x hybrida*.
///
/// A low mound of small leaves, a hand high and several across, whose
/// stems lie along the ground with their tips turned up, covered in
/// funnel-shaped flowers of five joined lobes, often with a darker throat.
/// https://plants.ces.ncsu.edu/plants/petunia-x-hybrida/
///
/// The mound is tufts of leaves over a low dome, and the trailing stems
/// run out from under it along the ground, as far as the trailing setting
/// says, each ending in a tuft and a flower. The flowers stand all over
/// the mound a golden angle apart, facing outwards and up. A flower is a
/// short green tube, five lobes round its mouth (each a short round rib
/// leaning back, so that the face is a shallow funnel and not a flat
/// star) and a throat of another colour number sunk in the middle.
pub(super) fn petunia(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (dense, trail) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let flowers = tree.count.max(1) as usize;
    let mass = (spread * 0.16).clamp(2.6, height * 0.4);
    let bloom = (spread * 0.14).clamp(3.0, 5.5);
    // the mound keeps to the middle; the more it trails, the smaller the mound and the longer the stems
    let mound = spread * (1.0 - 0.45 * trail);
    let heart = DVec3::Z * height * 0.15;
    let dome = DVec3::new((mound - mass).max(2.0), (mound - mass).max(2.0), (height * 0.85 - mass * 0.7 - bloom * 0.5).max(2.0));
    let trunk = g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![1.0, 1.0], None, 0);
    let tufts = ((1.0 + 0.8 * dense) * 2.0 * dome.x * dome.x / (mass * mass)).ceil() as usize;
    for n in 0..tufts {
        let up = 1.0 - (n as f64 + 0.5) / tufts as f64;
        let (level, way) = ((1.0 - up * up).sqrt(), n as f64 * GOLDEN_ANGLE);
        let at = heart + DVec3::new(level * way.cos(), level * way.sin(), up) * dome;
        let r = mass * g.between(0.75, 1.15);
        g.leaves(DVec3::new(at.x, at.y, at.z.max(r * 0.55)), DVec3::new(r, r, r * 0.6));
    }
    // a flower at `at`, facing `face`
    let flower = |g: &mut Grown, at: DVec3, face: DVec3| {
        let (a, b) = (across(face), face.cross(across(face)));
        let size = bloom * g.between(0.85, 1.1);
        g.cone(at - face * size * 0.5, at, 1.0, 1.5, LIMB);
        let twist = g.between(0.0, TAU);
        for lobe in 0..5 {
            let to = twist + TAU * lobe as f64 / 5.0;
            let out = a * to.cos() + b * to.sin();
            g.cone(at + out * 1.0, at + out * size + face * size * 0.3, 1.25, 1.1, TOP);
        }
        g.blob(at + face * 0.3, DVec3::splat(1.3), EXTRA, false);
    };
    // the trailing stems, and how many of the flowers they carry
    let stems = (3.0 + 9.0 * trail) as usize;
    let turn = g.between(0.0, TAU);
    let mut left = flowers;
    for k in 0..stems.min(flowers) {
        let way = turn + k as f64 * GOLDEN_ANGLE;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let far = mound * 0.6 + (spread - mound * 0.6 - bloom) * g.between(0.6, 1.0);
        let (from, low, tip) = (out * mound * 0.4 + DVec3::Z * 1.2, out * far * 0.7 + DVec3::Z * 1.0, out * far + DVec3::Z * (1.5 + mass * 0.6));
        g.limb(vec![from, low, tip], vec![1.0, 0.95, 0.9], Some(trunk), 1, TRUNK);
        g.leaves(low + DVec3::Z * mass * 0.3, DVec3::new(mass * 0.8, mass * 0.8, mass * 0.5));
        g.leaves(tip, DVec3::new(mass * 0.75, mass * 0.75, mass * 0.5));
        flower(g, tip + (out * 0.5 + DVec3::Z).normalize() * mass * 0.6, (out * 0.7 + DVec3::Z).normalize());
        left -= 1;
    }
    for n in 0..left {
        let up = 1.0 - 0.92 * (n as f64 + 0.5) / left as f64;
        let (level, way) = ((1.0 - up * up).sqrt(), n as f64 * GOLDEN_ANGLE + turn);
        let normal = DVec3::new(level * way.cos(), level * way.sin(), up);
        let at = heart + normal * (dome + mass * 0.75);
        flower(g, DVec3::new(at.x, at.y, at.z.max(bloom * 0.6)), (normal + DVec3::Z * 0.5).normalize());
    }
}

/// Reeds: a stand of bulrushes (cattails), *Typha latifolia*, or with
/// feathery plumes, of common reed, *Phragmites australis*.
///
/// Tall unbranched stems, close together, with long narrow leaves that
/// stand nearly upright and flop at their tips. A bulrush carries the
/// brown sausage it is known by, a thumb thick and a hand long, with a
/// thinner spike above it; a common reed carries a loose plume that
/// hangs to one side.
/// https://en.wikipedia.org/wiki/Typha_latifolia
/// https://en.wikipedia.org/wiki/Phragmites_australis
///
/// The bulrush is what a stand starts as, because its head is the one
/// that can be told at this size: a plume is a soft thing, and in bricks
/// a soft thing is a rough lump. The plume is there to be chosen.
///
/// The stems stand in an oval, as long as the stand is asked to be and
/// as wide as its spread, scattered evenly by throwing each a golden
/// angle and a square root further out than the last (see [`vogel`]),
/// stretched to the oval. All lean the same way by an amount of their
/// own, as reeds do in a wind.
pub(super) fn reeds(g: &mut Grown, tree: &Tree, height: f64, spread: f64, long: f64, within: Option<&Run>) {
    let long = long.max(2.0);
    let (full, sway) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let stems = tree.count.max(1) as usize;
    let _ = spread;
    let wind = g.between(0.0, TAU);
    let downwind = DVec3::new(wind.cos(), wind.sin(), 0.0);
    for n in 0..stems {
        let (far, at) = vogel(n + 1, 1.0 / (stems as f64).sqrt());
        let mut foot = DVec3::new(far * at.cos() * (long - 2.0).max(1.0), far * at.sin() * (spread - 2.0).max(1.0), 0.0);
        // Inside a closed line they fill it: each stem thrown into the
        // line's box until it lands inside (a few dozen tries at most,
        // and a stem that never does is left out).
        if let Some(run) = within {
            let (lo, hi) = run.points.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            let landed = (0..40).map(|_| lo + DVec3::new(g.unit(), g.unit(), 0.0) * (hi - lo)).find(|p| run.holds(*p));
            match landed {
                Some(p) => foot = p,
                None => continue,
            }
        }
        let tall = height * g.between(0.7, 1.0);
        let lean = sway * g.between(0.05, 0.3);
        let own = (downwind + g.any_way() * 0.5).normalize_or_zero();
        let stem = |t: f64| foot + DVec3::new(own.x, own.y, 0.0) * lean * tall * t * t + DVec3::Z * tall * t;
        let steps = 6;
        let limb = g.limb((0..=steps).map(|k| stem(0.86 * k as f64 / steps as f64)).collect(), vec![1.0; steps + 1], None, 0, TRUNK);
        // the head
        let (low, high) = (stem(0.72), stem(0.86));
        if tree.extras {
            // a plume: soft shoots hanging to the lee
            for k in 0..6 {
                let from = low.lerp(stem(0.98), k as f64 / 5.0);
                let hang = (downwind * 0.9 + g.any_way() * 0.5 + DVec3::Z * (0.5 - 0.15 * k as f64)).normalize();
                g.cone(from, from + hang * tall * 0.07, 1.2, 0.85, TOP);
            }
            g.cone(low, stem(0.98), 1.0, 0.8, TOP);
        } else {
            // the sausage, and the thin spike that stands out of its top
            g.cone(low, high, 1.9, 1.9, EXTRA);
            g.cone(high, stem(1.0), 0.9, 0.8, STAR);
        }
        // the leaves: from low on the stem, nearly upright, flopping at the tip
        let leaves = 1 + (full * 2.6) as usize;
        for k in 0..leaves {
            let way = at + k as f64 * GOLDEN_ANGLE;
            let out = DVec3::new(way.cos(), way.sin(), 0.0);
            let reach = tall * g.between(0.45, 0.8);
            let mut place = stem(0.03 + 0.1 * k as f64);
            let mut path = vec![place];
            for step in 0..5 {
                let polar: f64 = 0.12 + (0.5 + 0.9 * sway) * ((step as f64 + 0.5) / 5.0).powi(3) * 1.6;
                let next = place + (DVec3::Z * polar.cos() + out * polar.sin()) * reach / 5.0;
                g.cone(place, next, 1.0 - 0.03 * step as f64, 0.97 - 0.03 * step as f64, if k % 2 == 0 { LEAF } else { LEAF_DARK });
                place = next;
                path.push(place);
            }
            let radius = vec![1.0; path.len()];
            g.limbs.push(Limb { path, radius, parent: Some(limb), level: 1 });
        }
    }
}

/// A cypress: the upright Italian cypress, *Cupressus sempervirens*, or
/// a column juniper.
///
/// A narrow spire many times as tall as it is wide, closed to the ground,
/// of sprays that sweep upwards against the stem.
/// https://en.wikipedia.org/wiki/Cupressus_sempervirens
///
/// Tufts are set up a spindle by the golden angle, each a ball of leaves
/// stretched upwards, so the outline is ribbed with upward strokes where
/// a boxwood's is lumpy all ways. The spindle is widest a third of the
/// way up and comes to a point.
pub(super) fn cypress(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (dense, loose) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let mass = (spread * 0.42).clamp(2.6, 7.0);
    let stem = ((height * 0.02).clamp(1.0, 2.5) * tree.stout()).max(1.0);
    g.limb(vec![DVec3::ZERO, DVec3::Z * height * 0.5], vec![stem, stem * 0.7], None, 0, TRUNK);
    // half its width at the share `t` of its height
    let wide = |t: f64| spread * (t / 0.1).min(1.0).powf(0.6) * (1.0 - ((t - 0.3).max(0.0) / 0.7).powf(1.8)).max(0.0).powf(0.75);
    let foot = height * 0.05;
    let tufts = ((0.8 + 0.8 * dense) * 2.6 * spread * height / (mass * mass)).ceil() as usize;
    for n in 0..tufts {
        let t = (n as f64 + 0.5) / tufts as f64;
        let way = n as f64 * GOLDEN_ANGLE;
        let r = mass * g.between(0.75, 1.1) * (0.55 + 0.45 * (wide(t) / spread));
        let out = (wide(t) - r * 0.8).max(0.0) * (1.0 - loose * g.between(0.0, 0.35));
        let at = DVec3::new(way.cos() * out, way.sin() * out, foot + (height - foot - r * 1.5) * t + r * 0.8);
        g.leaves(at, DVec3::new(r, r, r * 1.7));
    }
    // filled up the middle, so that no light shows through it
    let fill = (height / (spread * 0.8)).ceil() as usize;
    for n in 0..fill {
        let t = (n as f64 + 0.5) / fill as f64;
        let r = (wide(t) - mass * 0.5).max(1.0);
        g.blob(DVec3::Z * (foot + (height - foot) * t), DVec3::new(r, r, (height / fill as f64).max(r)), LEAF_DARK, true);
    }
    g.cone(DVec3::Z * (height - mass * 2.0), DVec3::Z * (height - 1.0), mass * 0.7, 1.0, LEAF_LIGHT);
}

/// A yucca: a rosette of sword leaves, *Yucca filamentosa* or an agave.
///
/// Stiff pointed blades from one crown, each a golden angle round from
/// the last. The youngest stand upright in the middle and each older one
/// leans further out, to level and below it at the outside. In flower it
/// sends up one tall stalk of hanging cream bells.
/// https://en.wikipedia.org/wiki/Yucca_filamentosa
///
/// A blade is two ribs side by side at its root that meet at its tip, as
/// a sunflower's petal is, and straight but for the bend asked for.
pub(super) fn yucca(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, bend) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let blades = tree.count.max(3) as usize;
    let trunk = g.limb(vec![DVec3::ZERO, DVec3::Z * height * 0.12], vec![2.2, 1.8], None, 0, TRUNK);
    let heart = DVec3::Z * height * 0.1;
    // (in flower, the blades are the lower half of it and the stalk the rest)
    let tall = if tree.extras { height * 0.5 } else { height };
    for n in 0..blades {
        let age = (n as f64 + 0.5) / blades as f64;
        let way = n as f64 * GOLDEN_ANGLE;
        let (out, side) = (DVec3::new(way.cos(), way.sin(), 0.0), DVec3::new(-way.sin(), way.cos(), 0.0));
        let polar: f64 = 0.1 + 1.6 * age.powf(0.8) + g.between(-0.08, 0.08);
        // as long as reaches the height standing up and the spread lying out
        let long = (tall - heart.z) * (1.0 - age) + spread * age;
        let wide = (0.8 + 1.2 * full) * (0.6 + 0.4 * age);
        let steps = 4;
        let mut at = heart + out * 0.8;
        let mut path = vec![at];
        for k in 0..steps {
            let lean = (polar + bend * 0.9 * ((k as f64 + 0.5) / steps as f64).powi(2)).min(2.4);
            let next = at + (DVec3::Z * lean.cos() + out * lean.sin()) * long / steps as f64;
            let narrow = |k: usize| wide * (1.0 - k as f64 / steps as f64);
            for hand in [-1.0, 1.0] {
                g.cone(at + side * hand * narrow(k), next + side * hand * narrow(k + 1), 1.1, if k + 1 == steps { 0.7 } else { 1.05 }, if n % 3 == 0 { LEAF_LIGHT } else if n % 3 == 1 { LEAF } else { LEAF_DARK });
            }
            at = next;
            path.push(at);
        }
        let radius = vec![1.0; path.len()];
        g.limbs.push(Limb { path, radius, parent: Some(trunk), level: 1 });
    }
    if tree.extras {
        let top = DVec3::Z * height;
        g.cone(heart, top, 1.3, 0.9, LIMB);
        let bells = (height * 0.5 / 2.2) as usize;
        for n in 0..bells {
            let t = n as f64 / bells as f64;
            let way = n as f64 * GOLDEN_ANGLE;
            let at = heart.lerp(top, 0.5 + 0.5 * t) + DVec3::new(way.cos(), way.sin(), 0.0) * (1.6 + 3.2 * (1.0 - t));
            g.blob(at - DVec3::Z * 0.6, DVec3::new(1.5, 1.5, 1.9), TOP, false);
        }
    }
}

/// One daisy, *Bellis* or an ox-eye: a thin stem and a flat head facing
/// the sky, a button of yellow in a single ring of white rays.
/// https://en.wikipedia.org/wiki/Leucanthemum_vulgare
///
/// A sunflower's head, by the same model of seeds, made small and
/// simple: one row of rays, laid nearly flat, and a disc a third of the
/// head's width. Its leaves are low on the stem.
pub(super) fn daisy_at(g: &mut Grown, foot: DVec3, tall: f64, head: f64, full: f64) {
    let facing = g.between(0.0, TAU);
    let tilt = g.between(0.1, 0.5);
    let face = DVec3::new(facing.cos(), facing.sin(), 0.0);
    let normal = (DVec3::Z * tilt.cos() + face * tilt.sin()).normalize();
    let lean = g.between(0.03, 0.12) * tall;
    let stem = |t: f64| foot + face * lean * t * t + DVec3::Z * (tall - 1.5) * t;
    let limb = g.limb((0..=5).map(|k| stem(k as f64 / 5.0)).collect(), vec![1.0; 6], None, 0, TRUNK);
    for n in 0..3 {
        let way = facing + 1.0 + n as f64 * GOLDEN_ANGLE;
        let (out, across) = (DVec3::new(way.cos(), way.sin(), 0.0), DVec3::new(-way.sin(), way.cos(), 0.0));
        let from = stem(0.08 + 0.12 * n as f64);
        blade(g, from, (out + DVec3::Z * 0.5).normalize(), across, head * (1.0 + 0.6 * full), 1, 0.35, 0.3);
        g.limbs.push(Limb { path: vec![from, from + out], radius: vec![1.0, 1.0], parent: Some(limb), level: 1 });
    }
    let middle = stem(1.0);
    let (u, v) = (across(normal), normal.cross(across(normal)));
    let disc = (head * 0.36).max(1.8);
    g.cone(middle - normal * 1.2, middle, 1.0, disc * 0.8, LIMB);
    for k in 1..=((disc / 1.3).powi(2)).max(3.0) as usize {
        let (far, at) = vogel(k, 1.3);
        g.blob(middle + (u * at.cos() + v * at.sin()) * far.min(disc - 0.6) + normal * (0.9 - 0.4 * far / disc), DVec3::splat(1.25), EXTRA, false);
    }
    let rays = if head < 6.0 { 13 } else { 21 };
    for n in 0..rays {
        let at = TAU * n as f64 / rays as f64;
        let (out, round) = (u * at.cos() + v * at.sin(), v * at.cos() - u * at.sin());
        let tip = middle + out * head * g.between(0.92, 1.0) - normal * g.between(0.0, 0.12) * head;
        for hand in [-0.5, 0.5] {
            g.cone(middle + out * disc * 0.8 + round * hand, tip, 1.05, 0.8, TOP);
        }
    }
}

/// One daffodil, *Narcissus pseudonarcissus*: six petals laid out flat
/// in a star, and standing out of their middle a trumpet as long as they
/// are, flared at its mouth. The flower faces sideways on a bent neck.
/// https://en.wikipedia.org/wiki/Narcissus_pseudonarcissus
///
/// The trumpet is a tube and is built as one: a ring of ribs round an
/// empty middle, leaning outwards at the mouth, with a heart of another
/// colour seen down it. A ball there would be a daffodil's colour and
/// not its shape. Its leaves are a tulip's, narrower and upright.
pub(super) fn daffodil_at(g: &mut Grown, foot: DVec3, tall: f64, head: f64, full: f64) {
    let facing = g.between(0.0, TAU);
    let face = (DVec3::new(facing.cos(), facing.sin(), 0.0) + DVec3::Z * g.between(0.0, 0.35)).normalize();
    let top = tall - head * 0.6;
    let stem = |t: f64| foot + DVec3::Z * top * t;
    let limb = g.limb(vec![stem(0.0), stem(0.5), stem(1.0)], vec![1.1; 3], None, 0, TRUNK);
    // the neck, bent over to face the way it looks
    let middle = stem(1.0) + face * 2.0 + DVec3::Z * 0.5;
    g.cone(stem(1.0), middle, 1.1, 1.2, LIMB);
    let (u, v) = (across(face), face.cross(across(face)));
    let twist = g.between(0.0, TAU);
    for n in 0..6 {
        let at = twist + TAU * n as f64 / 6.0;
        let (out, round) = (u * at.cos() + v * at.sin(), v * at.cos() - u * at.sin());
        let (half, tip) = (middle + out * head * 0.55 + face * 0.4, middle + out * head - face * 0.3);
        for hand in [-0.9, 0.9] {
            g.cone(middle + round * hand * 0.4, half + round * hand, 1.1, 1.15, TOP);
            g.cone(half + round * hand, tip, 1.15, 0.8, TOP);
        }
    }
    let (bore, long) = ((head * 0.34).max(1.9), head * 0.95);
    for n in 0..10 {
        let at = TAU * n as f64 / 10.0;
        let out = u * at.cos() + v * at.sin();
        g.cone(middle + out * bore + face * 0.6, middle + out * bore * 1.05 + face * long * 0.75, 1.05, 1.05, EXTRA);
        g.cone(middle + out * bore * 1.05 + face * long * 0.75, middle + out * bore * 1.5 + face * long, 1.05, 0.9, EXTRA);
    }
    g.blob(middle + face * 0.9, DVec3::splat((bore * 0.6).max(1.1)), STAR, false);
    let leaves = 2 + (full * 2.5) as usize;
    for n in 0..leaves {
        let way = facing + 2.0 + n as f64 * GOLDEN_ANGLE;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let reach = tall * g.between(0.6, 0.85);
        let mut at = foot + out * 1.2;
        let mut path = vec![at];
        for k in 0..5 {
            let polar: f64 = 0.08 + 0.5 * ((k as f64 + 0.5) / 5.0).powi(3);
            let next = at + (DVec3::Z * polar.cos() + out * polar.sin()) * reach / 5.0;
            g.cone(at, next, 1.15 - 0.04 * k as f64, 1.1 - 0.04 * k as f64, if n % 2 == 0 { LEAF } else { LEAF_DARK });
            at = next;
            path.push(at);
        }
        let radius = vec![1.1; path.len()];
        g.limbs.push(Limb { path, radius, parent: Some(limb), level: 1 });
    }
}

/// A clump of daisies or of daffodils: so many from one seed, standing
/// apart as a bed of flowers does (see [`standing`]).
pub(super) fn clump(g: &mut Grown, tree: &Tree, height: f64, spread: f64, one: fn(&mut Grown, DVec3, f64, f64, f64)) {
    let full = tree.fullness as f64 / 100.0;
    for plant in 0..tree.count.max(1) as usize {
        let foot = standing(g, plant, spread * 1.7);
        let tall = height * if plant == 0 { 1.0 } else { g.between(0.65, 0.95) };
        let head = spread * if plant == 0 { 1.0 } else { g.between(0.8, 1.0) };
        one(g, foot, tall, head, full);
    }
}

/// A bed of mixed flowers from one seed: tulips, daffodils, daisies and
/// peonies in turn, scattered evenly over a round bed (see [`vogel`]),
/// the tall kinds and the short among one another.
///
/// Each flower is grown as it is alone, at the foot of the bed, and set
/// down in its place. They share the bed's colours part for part, petals
/// with petals and hearts with hearts, so a bed is of a few colours that
/// go together and not of every colour each kind comes in.
pub(super) fn bed(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, loose) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let flowers = tree.count.max(1) as usize;
    g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![1.0, 1.0], None, 0);
    for n in 0..flowers {
        let (far, way) = vogel(n + 1, (spread - 4.0).max(2.0) / (flowers as f64).sqrt());
        let at = DVec3::new(way.cos(), way.sin(), 0.0) * far + DVec3::new(g.between(-1.0, 1.0), g.between(-1.0, 1.0), 0.0) * loose * 3.0;
        let (parts, limbs) = (g.parts.len(), g.limbs.len());
        let tall = height * g.between(0.8, 1.0);
        let one = Tree { count: 1, ..*tree };
        match (n + (g.unit() * 1.3) as usize) % 4 {
            0 => tulip(g, &one, tall, (tall * 0.095).max(4.0)),
            1 => daffodil_at(g, DVec3::ZERO, tall * 0.72, (tall * 0.11).max(4.5), full),
            2 => daisy_at(g, DVec3::ZERO, tall * 0.6, (tall * 0.11).max(4.5), full),
            _ => peony(g, &Tree { bend: 80, ..one }, tall * 0.86, (tall * 0.16).max(6.0)),
        }
        g.shift(parts, limbs, at);
    }
}

/// Where the `k`-th seed of a flower head is, by Vogel's model: how far
/// from the middle, and at what angle round it.
///
/// Each seed is a golden angle on from the last and `c * sqrt(k)` out,
/// which packs the seeds evenly and gives the crossing spirals of a
/// sunflower's head (Vogel 1979, "A better way to construct the sunflower
/// head"). Rings of seeds, the obvious alternative, leave gaps between
/// the rings and line the seeds up in spokes.
/// https://en.wikipedia.org/wiki/Fermat%27s_spiral#The_golden_ratio_and_the_golden_angle
pub fn vogel(k: usize, c: f64) -> (f64, f64) {
    (c * (k as f64).sqrt(), k as f64 * GOLDEN_ANGLE)
}

/// Where each plant of a clump stands, the first in the middle and the
/// rest round it `apart` from one another, by the same model: a bed of
/// flowers is itself a head of seeds.
pub(super) fn standing(g: &mut Grown, plant: usize, apart: f64) -> DVec3 {
    let (far, way) = vogel(plant, apart);
    let way = way + g.between(-0.3, 0.3);
    DVec3::new(way.cos(), way.sin(), 0.0) * far * if plant == 0 { 0.0 } else { g.between(0.85, 1.1) }
}

/// A boxwood: a dense rounded evergreen shrub, *Buxus sempervirens*.
///
/// Several stems from the ground, forking early and often, under a
/// closed canopy of small leaves about as wide as it is tall.
/// https://en.wikipedia.org/wiki/Buxus_sempervirens
///
/// The stems are grown as an oak's limbs are, by forks, three forks deep.
/// The canopy is not left to the ends of the branches, as an oak's is: a
/// boxwood has no sky in it. Tufts of leaves are set all over a dome, a
/// golden angle apart so that they cover it evenly, each pushed in or out
/// a little, and the lowest fifth of the dome is left open so that the
/// stems show at the foot. That is the lumpy, layered outline of a shrub
/// that has been left to grow, where one smooth ball is a clipped one.
pub(super) fn boxwood(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (dense, loose) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let stems = tree.count.max(1) as usize;
    let mass = (spread * (0.2 + 0.1 * dense)).clamp(2.6, height * 0.3);
    let stem = (height * 0.03).clamp(1.0, 1.7);
    // the dome the leaves lie on, its middle half way up
    let heart = DVec3::Z * height * 0.5;
    let dome = DVec3::new((spread - mass).max(2.0), (spread - mass).max(2.0), (height * 0.5 - mass * 0.8).max(2.0));
    let turn = g.between(0.0, TAU);
    let trunk = g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![stem, stem], None, 0);
    for k in 0..stems {
        let way = turn + TAU * (k as f64 + g.between(-0.3, 0.3)) / stems as f64;
        let polar = g.between(0.2, 0.85);
        // (each from its own place in the ground, a little apart: a bush has no trunk)
        let apart = spread * g.between(0.08, 0.3);
        let mut waiting = vec![(DVec3::new(way.cos(), way.sin(), 0.0) * apart, DVec3::new(way.cos() * polar.sin(), way.sin() * polar.sin(), polar.cos()), stem, 0u8)];
        while let Some((from, mut way, radius, depth)) = waiting.pop() {
            let run = height * 0.2 * g.between(0.75, 1.2);
            let mut path = vec![from];
            for _ in 0..2 {
                way = (way + g.any_way() * (0.15 + 0.3 * loose) + DVec3::Z * 0.12).normalize();
                let mut next = *path.last().unwrap() + way * run * 0.5;
                // held inside the canopy
                let q = (next - heart) / dome;
                if q.length() > 0.85 {
                    next = heart + q * (0.85 / q.length()) * dome;
                }
                next.z = next.z.max(0.5);
                path.push(next);
            }
            let end = *path.last().unwrap();
            let thin = (radius * 0.78).max(0.85);
            g.limb(path, vec![radius, (radius + thin) / 2.0, thin], Some(trunk), depth + 1, if depth == 0 { TRUNK } else { LIMB });
            if depth < 2 {
                let hinge = turned(across(way), way, g.between(0.0, TAU));
                let angle = g.between(0.45, 0.85);
                g.forks.push((radius, vec![thin, thin]));
                waiting.push((end, turned(way, hinge, angle), thin, depth + 1));
                waiting.push((end, turned(way, hinge, -angle), thin, depth + 1));
            } else {
                g.leaves(end, DVec3::new(mass, mass, mass * 0.8));
            }
        }
    }
    // the canopy: tufts all over the dome, evenly, the lowest left out
    let tufts = ((0.9 + 0.9 * dense) * 4.0 * dome.x * dome.z.max(dome.x) / (mass * mass)).ceil() as usize;
    for n in 0..tufts {
        let up = 1.0 - 2.0 * (n as f64 + 0.5) / tufts as f64;
        if up < -0.72 {
            continue;
        }
        let (level, way) = ((1.0 - up * up).sqrt(), n as f64 * GOLDEN_ANGLE);
        let at = heart + DVec3::new(level * way.cos(), level * way.sin(), up) * dome * (1.0 - loose * g.between(0.0, 0.3));
        let r = mass * g.between(0.75, 1.2);
        g.leaves(DVec3::new(at.x, at.y, at.z.max(r * 0.8)), DVec3::new(r, r, r * 0.8));
        if tree.extras && g.unit() < 0.35 {
            berries(g, DVec3::new(at.x, at.y, at.z.max(r * 0.8)), r * 0.8, heart);
        }
    }
}

/// A leaf blade as a fan of round ribs from `from`: the middle rib along
/// `along` and `long`, the ribs to each side shorter and swung out in the
/// blade's own plane, across `side`. Five ribs make the heart of a
/// sunflower's leaf, three close together the strap of a tulip's.
#[allow(clippy::too_many_arguments)]
pub(super) fn blade(g: &mut Grown, from: DVec3, along: DVec3, side: DVec3, long: f64, ribs: i32, swing: f64, droop: f64) {
    for n in -ribs..=ribs {
        let angle = swing * n as f64;
        let reach = long * (1.0 - 0.42 * (n as f64 / ribs.max(1) as f64).abs());
        let way = (along * angle.cos() + side * angle.sin()).normalize();
        let (half, end) = (from + way * reach * 0.55, from + way * reach - DVec3::Z * droop * reach);
        let shade = if n == 0 { LEAF_LIGHT } else if n.abs() == ribs { LEAF_DARK } else { LEAF };
        g.cone(from, half, 1.1, 1.25, shade);
        g.cone(half, end, 1.25, 0.8, shade);
    }
}

/// A sunflower, *Helianthus annuus*, or a clump of them.
///
/// The head is built by rule, as the plant builds it. The seeds of the
/// disc are set by Vogel's model (see [`vogel`]), each a small ball, the
/// inner ones one colour and the outer ring another, on a disc that
/// bulges a little in the middle. Round it are the ray florets, the
/// petals: 13, 21 or 34 of them by the size of the head, as a real
/// head's are Fibonacci numbers, with a second row behind and between
/// the first. A head faces to one side and nods, more as it ripens.
/// https://en.wikipedia.org/wiki/Common_sunflower
///
/// The stem is stout and nearly straight, and carries broad heart-shaped
/// leaves that grow smaller up it, each a golden angle round from the
/// last (see [`blade`]).
///
/// A flower is large here, 90 cells tall with a head 34 across. A seed
/// has to be two cells through to be built at all, and a head needs
/// some dozens of seeds before its spirals can be seen, so the head sets
/// the size and the rest is in proportion.
pub(super) fn sunflower(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, nod) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    // the heads of a clump face one way, give or take: grown heads all face east
    let east = g.between(0.0, TAU);
    for plant in 0..tree.count.max(1) as usize {
        let foot = standing(g, plant, spread * 1.25);
        let size = if plant == 0 { 1.0 } else { g.between(0.72, 0.95) };
        let (tall, head) = (height * if plant == 0 { 1.0 } else { g.between(0.6, 0.92) }, spread * size);
        // which way it faces, and the stem up to it: leaning a little that way, bending over at the top
        let facing = east + g.between(-0.6, 0.6);
        let face = DVec3::new(facing.cos(), facing.sin(), 0.0);
        let side = DVec3::new(-facing.sin(), facing.cos(), 0.0);
        let over = 0.75 + 0.75 * nod + g.between(-0.1, 0.1);
        let normal = (face * over.sin() + DVec3::Z * over.cos()).normalize();
        let thick = (tall * 0.02).clamp(1.3, 2.4);
        let top = tall - head * (over.sin() * 0.9).max(0.3) - 1.0;
        let steps = 9;
        let lean = g.between(0.02, 0.08) * tall;
        let stem = |t: f64| foot + face * (lean * t * t + head * 0.35 * ((t - 0.85) / 0.15).max(0.0).powi(2)) + DVec3::Z * top * t;
        let path: Vec<DVec3> = (0..=steps).map(|k| stem(k as f64 / steps as f64)).collect();
        let middle = *path.last().unwrap() + normal * 1.0;
        let limb = g.limb(path, (0..=steps).map(|k| thick * (1.0 - 0.25 * k as f64 / steps as f64)).collect(), None, 0, TRUNK);
        // the leaves, from a fifth of the way up to four fifths
        let leaves = 4 + (tall / 22.0) as usize;
        let turn = g.between(0.0, TAU);
        for n in 0..leaves {
            let t = 0.2 + 0.6 * n as f64 / (leaves - 1).max(1) as f64;
            let way = turn + n as f64 * GOLDEN_ANGLE;
            let (out, across) = (DVec3::new(way.cos(), way.sin(), 0.0), DVec3::new(-way.sin(), way.cos(), 0.0));
            let long = head * (0.95 - 0.45 * t) * (0.75 + 0.5 * full);
            let stalk = stem(t) + (out * 0.9 + DVec3::Z * 0.45) * long * 0.3;
            g.cone(stem(t), stalk, 1.0, 0.9, LIMB);
            blade(g, stalk, (out - DVec3::Z * 0.25).normalize(), across, long, 2, 0.5, 0.25);
            g.limbs.push(Limb { path: vec![stem(t), stalk], radius: vec![1.0, 0.9], parent: Some(limb), level: 1 });
        }
        // the head: its back, the disc of seeds, and the petals round it
        let (u, v) = (side, normal.cross(side).normalize());
        let disc = head * 0.5;
        // (its back is a plate of the same pattern, coarser, and not one
        // solid: a ball or cone as wide as the disc is as deep as it is
        // wide, and swallowed the seeds)
        g.cone(*g.limbs[limb].path.last().unwrap(), middle - normal * 1.2, thick * 0.8, thick * 1.5, LIMB);
        for k in 1..=((disc / 2.0).powi(2)) as usize {
            let (far, at) = vogel(k, 2.0);
            g.blob(middle + (u * at.cos() + v * at.sin()) * far.min(disc - 1.0) - normal * 1.5, DVec3::splat(1.7), LIMB, false);
        }
        let apart = 1.3;
        for k in 1..=((disc / apart).powi(2)) as usize {
            let (far, at) = vogel(k, apart);
            // (domed: a head is a shallow cushion, highest in the middle)
            let bulge = disc * 0.34 * (1.0 - (far / disc).powi(2));
            let seed = middle + (u * at.cos() + v * at.sin()) * far + normal * bulge;
            g.blob(seed, DVec3::splat(1.3), if far < disc * 0.6 { STAR } else { EXTRA }, false);
        }
        let petals = if head < 12.0 { 13 } else if head < 26.0 { 21 } else { 34 };
        for row in 0..2 {
            for n in 0..petals {
                let at = TAU * (n as f64 + 0.5 * row as f64) / petals as f64;
                let (out, round) = (u * at.cos() + v * at.sin(), v * at.cos() - u * at.sin());
                let long = (head - disc) * (1.0 - 0.14 * row as f64) * g.between(0.88, 1.05) * (0.8 + 0.3 * full);
                let from = middle + out * disc * 0.92 - normal * (0.3 + 1.1 * row as f64);
                // Cupped forward where it leaves the disc and laid back
                // at its tip, so the ring of petals is a shallow bowl
                // with a rolled rim and not a flat plate. Two ribs side by
                // side at its root, meeting at its tip: a petal is flat.
                let half = from + out * long * 0.5 + normal * long * (0.2 - 0.06 * row as f64);
                let tip = from + out * long * 0.96 - normal * long * g.between(0.12, 0.3);
                for hand in [-0.75, 0.75] {
                    g.cone(from + round * hand, half + round * hand * 0.6, 1.15, 1.05, TOP);
                    g.cone(half + round * hand * 0.6, tip, 1.05, 0.75, TOP);
                }
            }
        }
    }
}

/// A tulip, or a clump of them.
///
/// A tulip is a cup of six petals (tepals) in two rings of three, the
/// inner three standing in the gaps of the outer, on a bare stem, with a
/// few broad strap-shaped leaves from the ground that clasp the stem and
/// arch away from it. The cup is taller than it is wide.
/// https://en.wikipedia.org/wiki/Tulip
///
/// Each petal is three ribs side by side, bowed out from the base of the
/// cup and in again at the lip, the middle rib the longest, so the petal
/// comes to a point. The outer ring is one colour number and the inner
/// another, so the cup can be painted in two tones or flamed.
pub(super) fn tulip(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, open) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    for plant in 0..tree.count.max(1) as usize {
        let foot = standing(g, plant, spread * 2.7);
        let tall = height * if plant == 0 { 1.0 } else { g.between(0.68, 0.96) };
        let cup = spread * if plant == 0 { 1.0 } else { g.between(0.8, 0.98) };
        let deep = cup * 2.5;
        let leaning = g.between(0.0, TAU);
        let lean = DVec3::new(leaning.cos(), leaning.sin(), 0.0);
        let sway = g.between(0.02, 0.1) * tall;
        let top = (tall - deep).max(tall * 0.4);
        let stem = |t: f64| foot + lean * sway * t * t + DVec3::Z * top * t;
        let steps = 6;
        let thick = (tall * 0.02).clamp(1.2, 1.9);
        let limb = g.limb((0..=steps).map(|k| stem(k as f64 / steps as f64)).collect(), vec![thick; steps + 1], None, 0, TRUNK);
        // the cup: its axis carries on from the stem
        let axis = (stem(1.0) - stem(0.9)).normalize();
        let (u, v) = (across(axis), axis.cross(across(axis)));
        let base = stem(1.0);
        g.blob(base + axis * cup * 0.35, DVec3::splat(cup * 0.5), TOP, false);
        let turn = g.between(0.0, TAU);
        // how far out a rib is, and how far up the cup, at five places along it
        let bow = [0.3, 0.88, 1.0, 0.92, 0.62 + 0.5 * open];
        let rise = [0.0, 0.2, 0.5, 0.8, 1.0];
        for ring in 0..2 {
            for n in 0..3 {
                let round = turn + TAU * (n as f64 + 0.5 * ring as f64) / 3.0;
                let reach = cup * (1.0 - 0.14 * ring as f64);
                for rib in -1i32..=1 {
                    let at = round + 0.42 * rib as f64;
                    let out = u * at.cos() + v * at.sin();
                    // the side ribs stop short of the lip
                    let ends = if rib == 0 { 4 } else { 3 };
                    for k in 0..ends {
                        let place = |k: usize| base + out * reach * bow[k] + axis * deep * rise[k] * if rib == 0 { 1.0 } else { 0.94 };
                        g.cone(place(k), place(k + 1), 1.3, if k + 1 == ends { 0.85 } else { 1.3 }, if ring == 0 { TOP } else { EXTRA });
                    }
                }
            }
        }
        // the leaves: two or three from the ground, clasping the stem, arching away
        let leaves = 2 + (g.unit() * 1.6) as usize;
        let turn = g.between(0.0, TAU);
        for n in 0..leaves {
            let way = turn + n as f64 * (TAU / leaves as f64) + g.between(-0.4, 0.4);
            let (out, across) = (DVec3::new(way.cos(), way.sin(), 0.0), DVec3::new(-way.sin(), way.cos(), 0.0));
            let long = tall * g.between(0.5, 0.68) * (0.8 + 0.4 * full);
            let wide = (cup * 0.38).clamp(1.2, 3.4);
            let mut record = vec![foot + out * thick];
            for rib in -1i32..=1 {
                let mut at = foot + out * thick + across * wide * rib as f64;
                let reach = long * if rib == 0 { 1.0 } else { 0.86 };
                for k in 0..6i32 {
                    // nearly upright at the ground, turned out by its tip
                    let polar: f64 = 0.12 + 1.15 * ((k as f64 + 0.5) / 6.0).powf(1.5);
                    let next = at + (DVec3::Z * polar.cos() + out * polar.sin() - across * 0.12 * rib as f64).normalize() * reach / 6.0;
                    let thin = |k: i32| 1.35 - 0.1 * k as f64;
                    g.cone(at, next, thin(k), thin(k + 1), if rib == 0 { LEAF_LIGHT } else if n % 2 == 0 { LEAF } else { LEAF_DARK });
                    at = next;
                    if rib == 0 {
                        record.push(at);
                    }
                }
            }
            let radius = vec![1.3; record.len()];
            g.limbs.push(Limb { path: record, radius, parent: Some(limb), level: 1 });
        }
    }
}
