//! The plants of a tropical rainforest (the user, 2026-11-20), for
//! Tropical's landscapes to grow in layers (`crate::grass::land`):
//!
//! - **The canopy:** the kapok, *Ceiba pentandra*, a tall straight trunk
//!   flared at its foot into plank buttresses, under a wide flat crown.
//! - **The understorey:** the banana, the tree fern and a clump of bamboo.
//! - **The ground:** the monstera, the elephant ear, the bird of paradise,
//!   the heliconia and the hibiscus.
//! - **On the trees:** an orchid clinging to a trunk, and a liana that
//!   climbs one and hangs its stems from under the crown.
//!
//! They are grown from the parts every plant is (see [`super::Shape`]).
//! The large flat leaves, a banana's paddle or a monstera's split blade,
//! are flattened balls laid in the leaf's plane at its own angle (a
//! [`super::Shape::Disc`], as a prickly pear's pads are), two cells thick:
//! the least that is built whole at any angle. A leaf of round cones side
//! by side, as a sunflower's is, is a fan of ribs, and at the size of a
//! banana's it read as a rake.
//!
//! Their parts are coloured by the same eight numbers as every plant's, so
//! the game's file makes a brick walked through or not by its part (see
//! the editor's `brz::stuff_of`): a trunk, a cane, a stalk and a liana's
//! stems are [`TRUNK`] or [`LIMB`] and stop a player; leaves, fronds,
//! bracts and flowers are the other numbers, and are walked through when
//! the plant's leaves are.

use super::succulent::disc;
use super::{across, broadleaf, vogel, Grown, Habit, Tree, EXTRA, GOLDEN_ANGLE, HELD_FOOT, LEAF, LEAF_DARK, LEAF_LIGHT, LIMB, STAR, TOP, TRUNK};
use glam::DVec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// How far behind its point the trunk a liana climbs is, in cells: its
/// stem runs up a cell in front of that face (see [`liana`]), as the
/// climbing vine's runs up its wall.
pub const LIANA_WALL: f64 = 2.0;

/// The least an orchid may be tall: a clump of leaves with a short spray.
pub const ORCHID_LEAST: f64 = 6.0;

/// A kapok's habit, for [`broadleaf`]: a bole three fifths of its height
/// (a kapok in the forest is bare to the canopy, "a straight and massive
/// trunk ... unbranched for 30 m or more"), limbs that leave it in turn up
/// its top and run out near level, and leaves in flat layers over a wide,
/// flat-topped crown.
/// <https://en.wikipedia.org/wiki/Ceiba_pentandra>
/// Its buttresses are its own (see [`kapok`]): the round ridges the
/// broadleaf rule gives an oak's foot are none here (`roots` 0), and no
/// flare either, so the trunk stands straight between its planks.
pub(super) const KAPOK: Habit = Habit { girth: 0.036, bole: (0.58, 0.66), mass: (0.07, 0.045), leader: false, polar: (1.15, 1.45), out: 0.55, sag: 0.02, up: 0.08, wander: 0.25, flat: 0.42, heart: 0.25, leafy: 2.0, roots: 0.0, fine: 0.3, weep: 0.0, spray: 0.15, bloom: false, stagger: 4.0, foot: HELD_FOOT };

/// A kapok: [`broadleaf`] with the [`KAPOK`] habit, and plank buttresses.
///
/// A buttress is a thin upright plank running out from the trunk, high
/// against it and falling away to the ground in a concave sweep, three to
/// six of them round the foot. Each is a row of upright round cones two
/// cells thick under a chain of them along the sweep. Flattened balls
/// through the trunk's middle, tried first, were a plank to each side of
/// it for each one asked.
///
/// None is on the trunk's low y side, a quarter turn of it: in a landscape
/// that is the side a liana roots and an orchid clings on (see
/// `crate::grass::land`), as a climber grows between two buttresses and
/// not through one. A kapok on its own is no less a kapok for it.
pub(super) fn kapok(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    broadleaf(g, tree, height, spread, &KAPOK, false);
    // (the trunk's own size at the ground, a face of its eight: see `Grown::trunk`)
    let girth = (g.limbs[0].radius[0] - 0.5).round() + 0.5;
    let bole = g.limbs[0].path.last().map_or(height * 0.6, |p| p.z);
    let planks = 3 + (g.unit() * 4.0) as usize;
    // (round from just past the low y side, over the three quarters left)
    let (from, round) = (-FRAC_PI_2 + 0.8, TAU - 1.6);
    for k in 0..planks {
        let way = from + round * (k as f64 + 0.5 + g.between(-0.3, 0.3)) / planks as f64;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let (far, high) = (girth * g.between(2.3, 3.4), (girth * g.between(4.5, 7.0)).min(bole * 0.3));
        // its outline from high on the trunk down to the ground far out, falling away fast and then slowly, and filled down to the ground
        let from = girth * 0.8;
        let steps = ((far - from) / 1.2).ceil().max(2.0) as usize;
        let mut was = out * from + DVec3::Z * high;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let p = out * (from + (far - from) * t) + DVec3::Z * high * (1.0 - t) * (1.0 - t);
            g.cone(was, p, 0.85, 0.85, TRUNK);
            g.cone(p, DVec3::new(p.x, p.y, -0.5), 0.85, 0.85, TRUNK);
            was = p;
        }
    }
}

/// A paddle leaf: a blade along a midrib that leaves `from` heading out
/// along the level way `out`, `polar` from upright and turned `arch`
/// further over by its tip, `long` long and `wide` to each side at its
/// widest. A banana's, a heliconia's and a bird of paradise's.
///
/// Each length of it is two flattened balls, one to each side of the
/// midrib, lying in the blade's plane and drooping a little from the rib,
/// so that the blade is a shallow roof as a banana leaf is. It is oblong,
/// narrowing over its first quarter and rounded at its tip. `torn` is the
/// share of those halves torn across, as the wind tears a banana's along
/// its veins: a torn half is a strip with a gap of a cell or more to the
/// next, slanting towards the tip.
#[allow(clippy::too_many_arguments)]
fn paddle(g: &mut Grown, from: DVec3, out: DVec3, polar: f64, arch: f64, long: f64, wide: f64, torn: f64, shade: u8, rib: u8) {
    let side = DVec3::Z.cross(out).normalize_or(DVec3::X);
    let steps = ((long / 3.5).round() as usize).max(3);
    let length = long / steps as f64;
    let mut at = from;
    for k in 0..steps {
        let s = (k as f64 + 0.5) / steps as f64;
        let lean = (polar + arch * s * s).min(3.0);
        let along = DVec3::Z * lean.cos() + out * lean.sin();
        let next = at + along * length;
        let middle = (at + next) * 0.5;
        // (the blade's upper face: square to the rib, on the side away from the ground for a leaf held out)
        let up = along.cross(side).normalize_or(DVec3::Z);
        let half = wide * ((s * 4.0).min(1.0) * ((1.0 - s) * 3.0).min(1.0)).sqrt().max(0.3);
        for hand in [-1.0, 1.0] {
            let to = (side * hand - up * 0.28).normalize();
            let rent = g.unit() < torn;
            let (to, reach) = if rent { ((to + along * 0.3).normalize(), length * 0.32) } else { (to, length * 0.62) };
            disc(g, middle + to * half * 0.5, to, along, DVec3::new(half * 0.5 + 0.45, reach, 0.75), shade);
        }
        g.cone(at, next, 0.7, 0.6, rib);
        at = next;
    }
}

/// A banana, *Musa*: a soft trunk of leaf sheaths, half its height, and a
/// crown of huge paddle leaves set round it in a spiral, the youngest
/// standing and the oldest arched over and hanging, many torn across by
/// the wind. With fruit (`extras`), a stalk that arches out of the crown
/// and hangs, with hands of bananas round it and the purple bell at its
/// end.
/// <https://en.wikipedia.org/wiki/Banana>
///
/// Fullness is how broad its leaves are, count how many, and bend how
/// torn: none whole and all of them shredded.
///
/// A banana grows in a clump, a mat of pseudostems from one rootstock:
/// the mother plant and the suckers round it, each shorter than the last
/// (the user, 2026-11-22: "There is only one 'bunch of bananas' on the
/// Banana tree"). Stems is how many, 1 to 4. The first is the banana as
/// it always was, its numbers drawn first, so one stem is the same plant
/// whatever the setting was. Each sucker stands just clear of the stems
/// beside it, a little over the two trunks apart, at 0.75 to 0.9 of the
/// mother's height, then 0.55 to 0.7 and 0.35 to 0.5, with fewer, shorter
/// leaves that keep to its outer side, where the light is, and none
/// through the mother's trunk. A stem 0.7 of the mother's height or more
/// is grown up and fruits: with Extras, each carries its own bunch.
pub(super) fn banana(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, torn) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let stem = ((height * 0.038).max(1.6) * tree.stout()).max(1.1);
    let (lean, tilt) = (g.between(0.0, TAU), g.between(0.0, 0.035) * height);
    let top = DVec3::Z * 0.5 * height + DVec3::new(lean.cos(), lean.sin(), 0.0) * tilt;
    let turn = g.between(0.0, TAU);
    pseudostem(g, tree, (DVec3::ZERO, top, stem), (spread * 1.02, full, torn), turn, None);
    if tree.extras {
        bunch(g, top, height, turn + 1.3);
    }
    let stems = tree.stems.clamp(1, 4) as usize;
    if stems < 2 {
        return;
    }
    // the suckers, round the mother at even turns, each from its own numbers drawn after hers
    let first = g.between(0.0, TAU);
    let mut stood: Vec<(DVec3, f64)> = vec![(DVec3::ZERO, stem + tilt)];
    for k in 1..stems {
        let (least, most) = [(0.75, 0.9), (0.55, 0.7), (0.35, 0.5)][k - 1];
        let part = g.between(least, most);
        let (tall, thick) = (height * part, (stem * part.sqrt()).max(1.1));
        let way = first + TAU * (k - 1) as f64 / (stems - 1) as f64 + g.between(-0.25, 0.25);
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        // (as near the mother as it may stand: a cell and a half clear of every trunk set, hers with her lean)
        let mut far = stem + tilt + thick + 1.5;
        while stood.iter().any(|(at, r)| (out * far).distance(*at) < r + thick + 1.5) {
            far += 0.5;
        }
        let foot = out * far;
        // (leaning a little out from the clump, as a sucker does)
        let crown = foot + DVec3::Z * 0.5 * tall + out * g.between(0.0, 0.035) * tall;
        let leaves = (tree.count as f64 * part).round().max(3.0) as usize;
        pseudostem(g, &Tree { count: leaves as i32, ..*tree }, (foot, crown, thick), (spread * 1.02 * part, full, torn), way, Some(way));
        if tree.extras && part >= 0.7 {
            bunch(g, crown, tall, way);
        }
        stood.push((foot, thick));
    }
}

/// One pseudostem of a banana's clump (see [`banana`]): its trunk from
/// `foot` to `top`, `stem` round at the foot, and its crown of paddle
/// leaves, `long`, `full` broad and `torn`, set round it in a spiral from
/// `turn`. A sucker's (`outward` the way out from the clump) keep within
/// a little over a quarter turn of that way, to its outer side.
fn pseudostem(g: &mut Grown, tree: &Tree, (foot, top, stem): (DVec3, DVec3, f64), (long, full, torn): (f64, f64, f64), turn: f64, outward: Option<f64>) {
    let leaves = tree.count.max(3) as usize;
    g.limb(vec![foot, (foot + top) * 0.5, top], vec![stem, stem * 0.86, stem * 0.72], None, 0, TRUNK);
    for i in 0..leaves {
        // 0 for the youngest, 1 for the oldest
        let age = i as f64 / (leaves - 1).max(1) as f64;
        let spiral = turn + i as f64 * GOLDEN_ANGLE;
        // (a sucker's spiral pressed into the half turn and a little more on its outer side)
        let way = outward.map_or(spiral, |out| out + ((spiral - out + PI).rem_euclid(TAU) - PI) * 0.6);
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let polar = 0.22 + 1.2 * age + g.between(-0.08, 0.08);
        let arch = 0.35 + 1.1 * age;
        let from = top + out * stem * 0.6 - DVec3::Z * age * stem * 2.0;
        // a short stalk, then the blade
        let stalk = (DVec3::Z * polar.cos() + out * polar.sin()) * long * 0.1;
        g.cone(from, from + stalk, 0.85, 0.7, LIMB);
        let shade = if age < 0.2 { LEAF_LIGHT } else if age > 0.75 { LEAF_DARK } else { LEAF };
        let size = long * g.between(0.88, 1.0) * (1.0 - 0.12 * (1.0 - age));
        paddle(g, from + stalk, out, polar, arch, size * 0.9, size * (0.13 + 0.07 * full), torn * (0.25 + 0.75 * age), shade, TOP);
    }
}

/// A banana's bunch, from the crown at `top` of a stem `height` tall: the
/// stalk out of the crown the way `way`, over and down, the hands of
/// bananas along it and the purple bell at its end.
fn bunch(g: &mut Grown, top: DVec3, height: f64, way: f64) {
    let out = DVec3::new(way.cos(), way.sin(), 0.0);
    let drop = height * 0.2;
    let path = [top, top + out * 3.0 + DVec3::Z * 1.5, top + out * 5.5 - DVec3::Z * drop * 0.4, top + out * 6.0 - DVec3::Z * drop];
    for w in path.windows(2) {
        g.cone(w[0], w[1], 0.8, 0.75, LIMB);
    }
    let hands = 5;
    for h in 0..hands {
        let c = path[2].lerp(path[3], h as f64 / hands as f64);
        for f in 0..7 {
            let a = TAU * f as f64 / 7.0 + h as f64 * 0.4;
            let off = DVec3::new(a.cos(), a.sin(), 0.0) * 1.5;
            g.blob(c + off + DVec3::Z * 0.6, DVec3::new(0.8, 0.8, 1.4), EXTRA, false);
        }
    }
    g.blob(path[3] - DVec3::Z * 1.8, DVec3::new(1.5, 1.5, 2.3), STAR, false);
}

/// A tree fern, *Cyathea* or *Dicksonia*: a thin rough trunk, a little
/// wider at its foot, and at its top a crown of long fronds that arch out
/// and over, each a stalk with leaflets in pairs along it, longest a third
/// of the way out, the frond's tip curling down. In the middle stand the
/// new fronds, still coiled as fiddleheads.
/// <https://en.wikipedia.org/wiki/Cyatheales>
///
/// A palm's crown is the nearest thing, and a tree fern is not a palm:
/// its fronds are lacy and lie flat where a palm's leaflets hang in a V,
/// and its trunk is a thin post where a coconut's is ringed and thick. The
/// leaflets are flattened balls in the frond's own plane, many and short.
/// Fullness is how long its leaflets are, count its fronds, and bend how
/// far they arch over.
pub(super) fn tree_fern(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, droop) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let fronds = tree.count.max(3) as usize;
    let long = spread * 1.05;
    let top = (height - long * 0.45).max(height * 0.45);
    let thin = ((height * 0.022).max(1.3) * tree.stout()).max(1.0);
    // (a slight bow, one way, gone by the top)
    let (way, bow) = (g.between(0.0, TAU), g.between(0.0, 0.04) * height);
    let off = DVec3::new(way.cos(), way.sin(), 0.0) * bow;
    let path: Vec<DVec3> = (0..=4).map(|k| { let t = k as f64 / 4.0; DVec3::Z * top * t + off * (t * PI).sin() }).collect();
    let radius: Vec<f64> = (0..=4).map(|k| thin * (1.35 - 0.35 * (k as f64 / 4.0).sqrt())).collect();
    g.limb(path.clone(), radius, None, 0, TRUNK);
    let heart = *path.last().unwrap();
    // the old leaf bases round the top, the darker crown the fronds leave
    g.blob(heart, DVec3::new(thin * 1.6, thin * 1.6, thin * 1.3), LIMB, false);
    let turn = g.between(0.0, TAU);
    for i in 0..fronds {
        let age = i as f64 / (fronds - 1).max(1) as f64;
        let way = turn + i as f64 * GOLDEN_ANGLE + g.between(-0.12, 0.12);
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let side = DVec3::Z.cross(out);
        let leaves_at = 0.4 + 0.85 * age + g.between(-0.06, 0.06);
        let arch = (0.5 + 1.1 * droop) * (0.7 + 0.6 * age);
        let length = long * (0.7 + 0.3 * (age * 3.0).min(1.0)) * g.between(0.92, 1.05);
        let steps = ((length / 2.5).ceil() as usize).max(5);
        let mut rib = vec![heart + out * thin * 0.8];
        let mut ways = Vec::new();
        for k in 0..steps {
            let s = (k as f64 + 0.5) / steps as f64;
            let polar = (leaves_at + arch * s.powf(1.6)).min(2.9);
            let d = DVec3::Z * polar.cos() + out * polar.sin();
            ways.push(d);
            rib.push(rib[k] + d * length / steps as f64);
        }
        let radius: Vec<f64> = (0..=steps).map(|k| 0.8 - 0.25 * k as f64 / steps as f64).collect();
        let tone = if age < 0.2 { LEAF_LIGHT } else if age > 0.75 { LEAF_DARK } else { LEAF };
        let pairs = (length * 0.88 / 2.2).floor() as usize;
        for k in 0..pairs {
            let s = 0.1 + 0.88 * (k as f64 + 0.5) / pairs as f64;
            let f = (s * steps as f64).min(steps as f64 - 1e-9);
            let (n, forward) = (f as usize, ways[f as usize]);
            let p = rib[n].lerp(rib[n + 1], f - n as f64);
            let up = forward.cross(side).normalize_or(DVec3::Z);
            // longest a third of the way out, and short at the tip
            let leaflet = (length * 0.2 * (PI * (0.08 + 0.92 * s)).sin().powf(0.7) * (0.7 + 0.6 * full)).max(1.6);
            for hand in [-1.0, 1.0] {
                let to = (side * hand + forward * 0.35 - up * 0.12).normalize();
                disc(g, p + to * leaflet * 0.5, to, forward, DVec3::new(leaflet * 0.5 + 0.3, 1.0, 0.7), tone);
            }
        }
        g.limb(rib, radius, Some(0), 1, TOP);
    }
    // the fiddleheads: two or three new fronds, each a stalk curled over at its top
    for k in 0..(2 + (g.unit() * 2.0) as usize) {
        let way = turn + 0.9 + k as f64 * 2.3;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let stand = heart + out * thin * 0.5 + DVec3::Z * (thin + 2.5);
        g.cone(heart, stand, 0.8, 0.75, LEAF_LIGHT);
        let mut at = stand;
        for step in 1..=7 {
            let a = step as f64 / 7.0 * 1.6 * PI;
            let r = 2.0 * (1.0 - 0.45 * step as f64 / 7.0);
            let next = stand + out * r * a.sin().max(-0.5) * 0.9 + DVec3::Z * r * (1.0 - a.cos()) * 0.55 + out * r * 0.3;
            g.cone(at, next, 0.8, 0.75, LEAF_LIGHT);
            at = next;
        }
    }
}

/// A clump of bamboo, of a clumping kind such as *Bambusa*: tall canes
/// close together from one root, the middle ones the tallest, leaning out
/// a little and bowing at their tops. A cane is jointed every few cells,
/// a ring at each joint, and from the joints of its upper part come short
/// branches with sprays of narrow leaves that hang.
/// <https://en.wikipedia.org/wiki/Bambusa>
///
/// A cane stands on the lattice, a round cone about three cells through,
/// and its joints are a ring of another colour a cell tall: a ring that
/// stood out from the cane was a step in a cane three cells across. Count
/// is its canes, fullness how leafy, and bend how far they lean and bow.
pub(super) fn bamboo(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, lean) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let canes = tree.count.max(1) as usize;
    let root = (spread * 0.3).max(1.5);
    let apart = (root / (canes as f64).sqrt()).max(1.8);
    g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![root, root], None, 0);
    let turn = g.between(0.0, TAU);
    let joint = (height * 0.045).clamp(3.5, 7.0);
    for k in 0..canes {
        let (far, at) = if k == 0 { (0.0, 0.0) } else { vogel(k, apart) };
        let foot = DVec3::new((far * (at + turn).cos()).round(), (far * (at + turn).sin()).round(), 0.0);
        let out = if far > 0.0 { DVec3::new((at + turn).cos(), (at + turn).sin(), 0.0) } else { DVec3::new(turn.cos(), turn.sin(), 0.0) };
        let near = (far / root.max(1.0)).min(1.0);
        let tall = height * (1.0 - 0.28 * near) * g.between(0.86, 1.0);
        let thick = (height * 0.011).clamp(1.0, 1.6) * g.between(0.88, 1.1);
        let (tilt, bow) = ((0.02 + 0.06 * lean) * (0.3 + near), (0.02 + 0.08 * lean) * g.between(0.6, 1.2));
        let cane = |t: f64| foot + out * (tilt * t + bow * t * t * t) * tall + DVec3::Z * t * tall;
        let mut z = 0.0;
        let mut node = 0;
        while z < tall - 1.0 {
            let next = (z + joint * g.between(0.9, 1.1)).min(tall);
            let (t0, t1, tj) = (z / tall, (next - 1.0).max(z) / tall, next / tall);
            let r = |t: f64| thick * (1.0 - 0.3 * t);
            g.cone(cane(t0), cane(t1), r(t0), r(t1), TRUNK);
            if next < tall {
                g.cone(cane(t1), cane(tj), r(tj), r(tj), LIMB);
            }
            // a branch with a spray of leaves at every other joint of the upper three fifths
            if tj > 0.4 && node % 2 == 0 {
                let way = at + node as f64 * GOLDEN_ANGLE + g.between(-0.4, 0.4);
                let side = (DVec3::new(way.cos(), way.sin(), 0.0) + out * 0.6).normalize();
                // (from inside the cane, so that it is joined to it at any lean)
                let from = cane(tj) + side * r(tj) * 0.3;
                let end = from + (side + DVec3::Z * 0.35).normalize() * g.between(2.0, 3.5);
                g.cone(from, end, 0.55, 0.5, LIMB);
                for leaf in 0..(3.0 + 3.0 * full) as usize {
                    let fan = across(side) * g.between(-0.9, 0.9);
                    let d = (side * 0.7 + fan - DVec3::Z * g.between(0.3, 0.8)).normalize();
                    let shade = [LEAF, LEAF_DARK, LEAF_LIGHT][leaf % 3];
                    let long = g.between(3.0, 4.5);
                    g.cone(end, end + d * long, 0.85, 0.5, shade);
                }
            }
            z = next;
            node += 1;
        }
        // a last spray at the top
        let tip = cane(1.0);
        for leaf in 0..4 {
            let way = at + leaf as f64 * 1.6;
            let d = (DVec3::new(way.cos(), way.sin(), 0.0) + out * 0.5 - DVec3::Z * 0.5).normalize();
            g.cone(tip, tip + d * 4.5, 0.85, 0.5, [LEAF_LIGHT, LEAF][leaf % 2]);
        }
    }
}

/// A monstera, *Monstera deliciosa*, on the ground: leaves on long stalks
/// from a short stem, each a heart-shaped blade cut from its edge most of
/// the way to the midrib, so that it is a fan of strips with gaps between
/// them. The youngest leaf is whole.
/// <https://en.wikipedia.org/wiki/Monstera_deliciosa>
///
/// A blade is a strip along its midrib and, to each side, its lobes: each
/// a flattened ball from the midrib to the edge, slanting forward, the
/// first ones back past the stalk, which is the heart. A lobe is narrower
/// than the room between it and the next by the depth of the cut, so the
/// gaps widen to the edge as the leaf's cuts do. Fullness is how large the
/// leaves are, count how many, bend how deeply they are cut.
pub(super) fn monstera(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, cut) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let leaves = tree.count.max(1) as usize;
    g.limb(vec![DVec3::ZERO, DVec3::Z * 2.5], vec![1.4, 1.1], None, 0, TRUNK);
    let turn = g.between(0.0, TAU);
    for i in 0..leaves {
        let age = (i as f64 + 0.5) / leaves as f64;
        let way = turn + i as f64 * GOLDEN_ANGLE;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let side = DVec3::Z.cross(out);
        let long = spread * (0.5 + 0.2 * full) * (0.75 + 0.25 * (1.0 - (age - 0.5).abs() * 2.0)) * g.between(0.92, 1.05);
        // the stalk: up and out, the older leaves further out and lower
        let tilt = 0.35 + 0.5 * age + g.between(-0.08, 0.08);
        let end = out * spread * (0.15 + 0.3 * age) + DVec3::Z * ((height * (0.98 - 0.35 * age) - long * tilt.sin() * 0.25).max(4.0));
        let bend = DVec3::Z * 1.5 + (end - DVec3::Z * 1.5) * 0.55 + out * 1.0;
        g.cone(DVec3::Z * 1.5, bend, 0.65, 0.6, TRUNK);
        g.cone(bend, end, 0.6, 0.55, TRUNK);
        // the blade, tilted down from where the stalk meets it, the midrib out from there
        let along = (out * tilt.cos() - DVec3::Z * tilt.sin()).normalize();
        let shade = if i == 0 { LEAF_LIGHT } else if age > 0.75 { LEAF_DARK } else { LEAF };
        let half = long * 0.45;
        disc(g, end + along * long * 0.45, along, side, DVec3::new(long * 0.5, half * 0.32, 0.75), shade);
        g.cone(end, end + along * long * 0.92, 0.75, 0.5, LEAF_LIGHT);
        // (the youngest is whole, and the cut deepens with the slider)
        let lobes = 4 + (2.0 * full) as usize;
        let narrow = if i == 0 { 1.0 } else { 1.0 - 0.55 * cut };
        for j in 0..lobes {
            let t = (j as f64 + 0.5) / lobes as f64;
            let on = end + along * (t * long * 0.88 - long * 0.04);
            let reach = half * (PI * (0.12 + 0.82 * t)).sin().powf(0.55) * g.between(0.92, 1.05);
            let slant = 1.95 - 1.15 * t;
            for hand in [-1.0, 1.0] {
                let to = (along * slant.cos() + side * hand * slant.sin()).normalize();
                let length = reach / slant.sin().max(0.55);
                let room = long * 0.88 / lobes as f64;
                disc(g, on + to * length * 0.5, to, along, DVec3::new(length * 0.5 + 0.3, (room * 0.5 * narrow).max(0.9), 0.75), shade);
            }
        }
    }
}

/// An elephant ear, *Colocasia* or *Alocasia*: a few huge leaves on long
/// upright stalks, each blade heart-shaped, its point hanging down and
/// out, its two rounded lobes back past where the stalk meets it, and its
/// veins pale.
/// <https://en.wikipedia.org/wiki/Colocasia_esculenta>
///
/// A blade is a long flattened ball to its point, a smaller one at the
/// point, and one to each side behind for the lobes; the midrib and three
/// veins to each side are round ribs of another colour lying on its upper
/// face. Fullness is how large the leaves are, count how many, bend how
/// far they hang.
pub(super) fn elephant_ear(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, hang) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let leaves = tree.count.max(1) as usize;
    g.limb(vec![DVec3::ZERO, DVec3::Z * 2.0], vec![1.6, 1.3], None, 0, TRUNK);
    let turn = g.between(0.0, TAU);
    for i in 0..leaves {
        let age = (i as f64 + 0.5) / leaves as f64;
        let way = turn + i as f64 * GOLDEN_ANGLE;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let side = DVec3::Z.cross(out);
        let long = spread * (0.6 + 0.2 * full) * (0.8 + 0.2 * (1.0 - age)) * g.between(0.92, 1.04);
        let end = out * spread * (0.22 + 0.33 * age) + DVec3::Z * ((height - long * 0.2) * (1.0 - 0.28 * age)).max(5.0);
        let bend = (end * 0.5) + out * 0.8;
        g.cone(DVec3::Z, bend, 0.85, 0.75, TRUNK);
        g.cone(bend, end, 0.75, 0.65, TRUNK);
        let drop = 0.35 + 0.6 * hang + 0.2 * age + g.between(-0.08, 0.08);
        let along = (out * drop.cos() - DVec3::Z * drop.sin()).normalize();
        let up = along.cross(side).normalize();
        let shade = if age < 0.25 { LEAF_LIGHT } else if age > 0.8 { LEAF_DARK } else { LEAF };
        disc(g, end + along * long * 0.4, along, side, DVec3::new(long * 0.48, long * 0.34, 0.75), shade);
        disc(g, end + along * long * 0.78, along, side, DVec3::new(long * 0.24, long * 0.16, 0.75), shade);
        for hand in [-1.0, 1.0] {
            let back = (-along * 0.55 + side * hand * 0.85).normalize();
            disc(g, end + back * long * 0.2, back, along, DVec3::new(long * 0.25, long * 0.19, 0.75), shade);
        }
        // the veins, on the upper face
        let face = up * 0.45;
        g.cone(end + face, end + face + along * long * 0.9, 0.6, 0.5, TOP);
        for k in 0..3 {
            let from = end + face + along * long * (0.12 + 0.24 * k as f64);
            for hand in [-1.0, 1.0] {
                let to = (along * 0.55 + side * hand * 0.85).normalize();
                g.cone(from, from + to * long * (0.3 - 0.06 * k as f64), 0.5, 0.45, TOP);
            }
        }
    }
}

/// A bird of paradise, *Strelitzia reginae*: grey-green paddle leaves on
/// long stalks in a fan, all in one plane as the plant grows them, and
/// among them on stems as tall the flowers, each a beak: a long boat-shaped
/// bract held level, from whose top rise orange sepals like a crest and a
/// blue arrow of petals pointing forward.
/// <https://en.wikipedia.org/wiki/Strelitzia_reginae>
///
/// The flower is about twice its real size: at its own, 20 cm, it is three
/// cells, and its crest and arrow would be one brick each. Count is its
/// leaves, with a flower for every five, fullness how broad the leaves
/// are, and bend how far the fan opens.
pub(super) fn bird_of_paradise(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, splay) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let leaves = tree.count.max(2) as usize;
    let flowers = (1 + leaves / 5).min(4);
    let fan = g.between(0.0, PI);
    let (plane, aside) = (DVec3::new(fan.cos(), fan.sin(), 0.0), DVec3::new(-fan.sin(), fan.cos(), 0.0));
    g.limb(vec![DVec3::ZERO, DVec3::Z * 2.0], vec![1.5, 1.2], None, 0, TRUNK);
    let long = (height * 0.36).max(4.0);
    let open = (spread - long * 0.35).max(2.0).atan2(height * 0.5) + 0.25 * splay;
    for i in 0..leaves {
        let f = 2.0 * (i as f64 + 0.5) / leaves as f64 - 1.0 + g.between(-0.08, 0.08);
        let a = f * open;
        let out = if a >= 0.0 { plane } else { -plane };
        let rise = DVec3::Z * a.cos() + plane * a.sin() + aside * g.between(-0.12, 0.12);
        let stalk = height * (0.5 + 0.08 * (1.0 - f.abs())) * g.between(0.92, 1.04);
        let end = DVec3::Z * 1.5 + rise * stalk;
        g.cone(DVec3::Z * 1.0, end, 0.65, 0.55, TRUNK);
        let shade = if f.abs() < 0.3 { LEAF_LIGHT } else if f.abs() > 0.8 { LEAF_DARK } else { LEAF };
        paddle(g, end, out, a.abs() + 0.08, 0.3, long, (long * (0.17 + 0.08 * full)).max(1.2), 0.06, shade, LEAF_LIGHT);
    }
    let size = (height / 24.0).clamp(0.7, 1.6);
    for k in 0..flowers {
        let top = DVec3::Z * height * g.between(0.72, 0.86) + aside * g.between(-2.5, 2.5) + plane * g.between(-2.0, 2.0);
        g.cone(DVec3::Z * 1.0, top, 0.6, 0.55, TRUNK);
        // the beak, level and a little upturned, across the fan
        let way = fan + FRAC_PI_2 + if k % 2 == 0 { 0.0 } else { PI } + g.between(-0.6, 0.6);
        let beak = DVec3::new(way.cos(), way.sin(), 0.22).normalize();
        let side = DVec3::Z.cross(beak).normalize();
        disc(g, top + beak * 2.6 * size, beak, side, DVec3::new(3.3 * size, 1.0, 0.85), STAR);
        disc(g, top + beak * 5.4 * size + DVec3::Z * 0.4, beak, side, DVec3::new(1.4 * size, 0.7, 0.7), STAR);
        // the crest of sepals over it, and the arrow
        let crest = top + beak * 2.2 * size + DVec3::Z * 0.9;
        for (lean, fan) in [(0.0, 0.0), (0.35, 0.35), (-0.3, -0.35)] {
            let d = (DVec3::Z * 0.9 + beak * (0.35 + lean) + side * fan).normalize();
            g.cone(crest, crest + d * 3.8 * size, 0.8, 0.55, EXTRA);
        }
        let arrow = top + beak * 3.0 * size + DVec3::Z * 1.0;
        g.cone(arrow, arrow + (beak * 0.85 + DVec3::Z * 0.5).normalize() * 2.8 * size, 0.7, 0.5, TOP);
    }
}

/// A heliconia, the lobster claw: a clump of shoots, each a short soft
/// stem with two or three paddle leaves held up, and on some of them a
/// spike of bracts like boats or claws, set by turns to one side and the
/// other along a zigzag stalk, bright red or yellow with paler tips. Some
/// kinds hold the spike upright (*H. psittacorum*, *H. bihai*) and some
/// hang it (*H. rostrata*), the bracts still facing up. Bend is which:
/// under half upright, from half hanging. Count is its shoots, fullness
/// how broad its leaves are.
/// <https://en.wikipedia.org/wiki/Heliconia>
pub(super) fn heliconia(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let full = tree.fullness as f64 / 100.0;
    let hanging = tree.bend >= 50;
    let shoots = tree.count.max(1) as usize;
    let apart = (spread * 0.3 / (shoots as f64).sqrt()).max(1.8);
    let turn = g.between(0.0, TAU);
    let size = (height / 34.0).clamp(0.6, 1.5);
    g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![1.0, 1.0], None, 0);
    for k in 0..shoots {
        let (far, at) = if k == 0 { (0.0, 0.0) } else { vogel(k, apart) };
        let foot = DVec3::new(far * (at + turn).cos(), far * (at + turn).sin(), 0.0);
        let tall = height * g.between(0.48, 0.6);
        let top = foot + DVec3::Z * tall;
        g.cone(foot, top, 0.95, 0.75, TRUNK);
        // its leaves, by turns to one side and the other in one plane
        let plane = turn + k as f64 * 1.1;
        let long = height * 0.4 * g.between(0.85, 1.0);
        for leaf in 0..(2 + (g.unit() * 2.0) as usize) {
            let way = plane + if leaf % 2 == 0 { 0.0 } else { PI };
            let out = DVec3::new(way.cos(), way.sin(), 0.0);
            let from = foot + DVec3::Z * tall * (0.45 + 0.2 * leaf as f64);
            paddle(g, from, out, 0.35 + 0.15 * leaf as f64, 0.5, long, (long * (0.12 + 0.06 * full)).max(1.2), 0.1, [LEAF, LEAF_LIGHT, LEAF_DARK][leaf % 3], LIMB);
        }
        // the spike, on three shoots in five
        if (k * 3) % 5 < 3 {
            let flat = DVec3::new((plane + FRAC_PI_2).cos(), (plane + FRAC_PI_2).sin(), 0.0);
            let bracts = 5 + (g.unit() * 4.0) as usize;
            let step = 2.0 * size;
            let start = if hanging { top + flat * 2.5 + DVec3::Z * 1.0 } else { top };
            let mut rachis = vec![top];
            if hanging {
                rachis.push(start);
            }
            for b in 0..bracts {
                let along = if hanging { -DVec3::Z } else { DVec3::Z };
                let base = start + along * step * (b as f64 + 0.5) + flat * if b % 2 == 0 { 0.4 } else { -0.4 };
                rachis.push(base);
                let hand = if b % 2 == 0 { 1.0 } else { -1.0 };
                let shrink = 1.0 - 0.06 * if hanging { (bracts - b) as f64 } else { b as f64 };
                let to = (DVec3::Z * 0.6 + flat * hand * 0.8).normalize();
                let reach = 3.4 * size * shrink;
                disc(g, base + to * reach * 0.5, to, flat, DVec3::new(reach * 0.55, 1.05, 0.95), EXTRA);
                disc(g, base + to * reach * 0.95, to, flat, DVec3::new(0.95, 0.85, 0.8), TOP);
                // the small flowers peeping out of the bract
                g.blob(base + to * reach * 0.45 + DVec3::Z * 0.8, DVec3::splat(0.65), STAR, false);
            }
            for w in rachis.windows(2) {
                g.cone(w[0], w[1], 0.6, 0.55, EXTRA);
            }
        }
    }
}

/// A hibiscus, *Hibiscus rosa-sinensis*: a rounded shrub of glossy leaves
/// on a few stems, carrying large flowers of five broad petals round a
/// dark eye, with a long column of stamens standing out of the middle.
/// <https://en.wikipedia.org/wiki/Hibiscus_rosa-sinensis>
///
/// The shrub is the hydrangea's (stems from the ground, tufts of leaves
/// over a dome) and the flowers stand on the dome a golden angle apart,
/// facing out and up. A flower is about twice its real size, five or six
/// cells across, so that its petals are each more than a brick. Count is
/// its flowers, fullness how leafy, bend how loose its outline.
pub(super) fn hibiscus(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (dense, loose) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let flowers = tree.count.max(1) as usize;
    let mass = (spread * (0.26 + 0.08 * dense)).clamp(2.6, height * 0.3);
    let bloom = (height * 0.08).clamp(2.0, 3.4);
    let heart = DVec3::Z * height * 0.52;
    let dome = DVec3::new((spread - mass * 0.9).max(2.0), (spread - mass * 0.9).max(2.0), (height * 0.48 - mass * 0.7).max(2.0));
    let trunk = g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![1.2, 1.2], None, 0);
    let turn = g.between(0.0, TAU);
    for k in 0..5 {
        let way = turn + TAU * k as f64 / 5.0 + g.between(-0.3, 0.3);
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        let (from, to) = (out * spread * g.between(0.05, 0.15), out * spread * g.between(0.3, 0.5) + DVec3::Z * height * 0.45);
        let bent = from.lerp(to, 0.5) + g.any_way() * 1.2;
        g.limb(vec![from, bent, to], vec![1.3, 1.1, 0.9], Some(trunk), 1, TRUNK);
    }
    // (a mass of leaves inside the tufts, which holds them and the flowers together: a small shrub's tufts stood apart)
    g.blob(heart, dome * 0.85, LEAF_DARK, true);
    let tufts = ((0.8 + 0.7 * dense) * 4.0 * dome.x * dome.z.max(dome.x) / (mass * mass)).ceil() as usize;
    for n in 0..tufts {
        let up = 1.0 - 2.0 * (n as f64 + 0.5) / tufts as f64;
        if up < -0.65 {
            continue;
        }
        let (level, way) = ((1.0 - up * up).sqrt(), n as f64 * GOLDEN_ANGLE);
        let at = heart + DVec3::new(level * way.cos(), level * way.sin(), up) * dome * (1.0 - loose * g.between(0.0, 0.3));
        let r = mass * g.between(0.75, 1.15);
        g.leaves(DVec3::new(at.x, at.y, at.z.max(r * 0.8)), DVec3::new(r, r, r * 0.75));
    }
    for n in 0..flowers {
        let up = 0.95 - 1.45 * (n as f64 + 0.5) / flowers as f64;
        let (level, way) = ((1.0 - up * up).max(0.0).sqrt(), n as f64 * GOLDEN_ANGLE + turn);
        let round = DVec3::new(level * way.cos(), level * way.sin(), up);
        let face = (round + DVec3::Z * 0.4).normalize();
        let middle = heart + round * dome + face * mass * 0.5;
        let (u, v) = (across(face), face.cross(across(face)));
        let twist = g.between(0.0, TAU);
        for petal in 0..5 {
            let a = twist + TAU * petal as f64 / 5.0;
            let flat = u * a.cos() + v * a.sin();
            // (each a little forward of flat, so the flower is a shallow cup)
            let to = (flat * 0.88 + face * 0.3).normalize();
            let tangent = face.cross(flat);
            disc(g, middle + to * bloom * 0.6, to, tangent, DVec3::new(bloom * 0.6 + 0.3, bloom * 0.45 + 0.2, 0.65), EXTRA);
        }
        g.blob(middle + face * 0.3, DVec3::splat(1.0), STAR, false);
        g.cone(middle + face * 0.5, middle + (face * 0.9 - DVec3::Z * 0.25).normalize() * bloom * 1.1, 0.55, 0.5, TOP);
    }
}

/// An orchid clinging to a trunk, as the epiphytes of a rainforest do,
/// *Phalaenopsis* or *Dendrobium*: grey roots gripping the bark, a few
/// strap leaves arching out from it, and a spray that rises and arches
/// over with its flowers along its outer part, each of five petals round
/// a lip of another colour.
/// <https://en.wikipedia.org/wiki/Epiphytic_orchid>
///
/// It grows against the high y side of its box, as a bracket fungus with
/// no stump does: in a landscape that side is the trunk it is set against
/// (`crate::grass::land`), and nothing of it is built past it (see
/// `Model::cut`). Its spread is how far it stands out from that face. Its
/// flowers are three cells across, twice and more their real size, the
/// least a flower of five petals can be. Count is its flowers, fullness
/// how long its leaves, bend how far its spray arches over.
pub(super) fn orchid(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, arch) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let flowers = tree.count.max(1) as usize;
    let back = spread - 0.6;
    let heart = DVec3::new(0.0, back - 0.5, (height * 0.3).max(2.0));
    g.limb(vec![heart, heart + DVec3::Z * 0.5], vec![1.1, 1.0], None, 0, LIMB);
    // the roots, flat against the face: down, up and to the sides
    let turn = g.between(0.0, TAU);
    for k in 0..5 {
        let way = turn + TAU * k as f64 / 5.0;
        let mut at = DVec3::new(heart.x, back, heart.z);
        for _ in 0..3 {
            let to = DVec3::new(way.cos() + g.between(-0.4, 0.4), 0.0, way.sin() + g.between(-0.4, 0.4)).normalize() * g.between(1.4, 2.4);
            let next = DVec3::new(at.x + to.x, back, (at.z + to.z).max(0.6));
            g.cone(at, next, 0.6, 0.55, LIMB);
            at = next;
        }
    }
    // the leaves, out from the face and arching down
    let leaves = 3 + (g.unit() * 3.0) as usize;
    let long = (spread * (0.7 + 0.35 * full)).max(2.5);
    for k in 0..leaves {
        let out = DVec3::new(g.between(-0.9, 0.9), -1.0, 0.0).normalize();
        let drop = g.between(-0.2, 0.7) + 0.15 * k as f64;
        let along = (out * drop.cos() - DVec3::Z * drop.sin()).normalize();
        let flat = DVec3::Z.cross(out).normalize();
        disc(g, heart + along * long * 0.5, along, flat, DVec3::new(long * 0.5 + 0.3, 1.1 + 0.4 * full, 0.6), [LEAF, LEAF_DARK, LEAF_LIGHT][k % 3]);
    }
    // the spray, up and out from the face and over
    let aside = g.between(-1.5, 1.5);
    let rise = (height - heart.z - 1.5).max(2.0);
    let spray = [heart, heart + DVec3::new(aside * 0.3, -1.2, rise * 0.55), heart + DVec3::new(aside * 0.8, -(spread * 0.55), rise * (0.95 - 0.1 * arch)), heart + DVec3::new(aside * 1.2, -(spread * 0.85), rise * (0.85 - 0.45 * arch))];
    for w in spray.windows(2) {
        g.cone(w[0], w[1], 0.55, 0.5, TRUNK);
    }
    // its flowers along the outer two lengths, three cells apart at the least
    let room = (spray[1].distance(spray[2]) + spray[2].distance(spray[3])) / 2.8;
    let shown = flowers.min(room.floor().max(1.0) as usize);
    for n in 0..shown {
        let t = (n as f64 + 0.5) / shown as f64 * 2.0;
        let at = if t < 1.0 { spray[1].lerp(spray[2], t) } else { spray[2].lerp(spray[3], t - 1.0) } - DVec3::Z * 0.9;
        let face = DVec3::new(g.between(-0.3, 0.3), -0.85, 0.25).normalize();
        let (u, v) = (across(face), face.cross(across(face)));
        for petal in 0..5 {
            let a = TAU * petal as f64 / 5.0 + 0.3;
            g.blob(at + (u * a.cos() + v * a.sin()) * 1.05, DVec3::splat(0.8), EXTRA, false);
        }
        g.blob(at + face * 0.6 - DVec3::Z * 0.3, DVec3::splat(0.75), STAR, false);
    }
}

/// A liana, a woody climber of the rainforest: a stem as thick as an arm
/// that climbs a trunk to its crown, runs out under the crown along its
/// limbs, and hangs its stems down from there, some straight and some in
/// loops, with leaves where it reaches the light.
/// <https://en.wikipedia.org/wiki/Liana>
///
/// It climbs a face [`LIANA_WALL`] behind its point, on the high y side,
/// as the climbing vine climbs its wall: in a landscape the trunk of the
/// tree it is set against, whose lowest limbs are a little over its
/// height (`crate::grass::land`). Its runs leave the top of its stem
/// outwards and to the sides, as far as its spread. Count is how many
/// stems hang, fullness how leafy it is, and bend how far down they hang:
/// at none a short way, and at the most nearly to the ground.
pub(super) fn liana(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, hang) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let strands = tree.count.max(1) as usize;
    let face = LIANA_WALL - 1.0;
    // the stem up the face, wandering a little from side to side
    let (wave, phase) = (g.between(0.8, 1.6), g.between(0.0, TAU));
    let steps = ((height / 6.0).ceil() as usize).max(2);
    let path: Vec<DVec3> = (0..=steps).map(|k| { let z = height * k as f64 / steps as f64; DVec3::new(wave * (z / 9.0 + phase).sin(), face, z) }).collect();
    let radius: Vec<f64> = (0..=steps).map(|k| 1.15 - 0.3 * k as f64 / steps as f64).collect();
    let stem = g.limb(path.clone(), radius, None, 0, TRUNK);
    // a thinner stem twined round it, on its open side
    let twine: Vec<DVec3> = (0..=steps * 3).map(|k| { let z = height * k as f64 / (steps * 3) as f64; DVec3::new(wave * (z / 9.0 + phase).sin() + 1.2 * (z / 3.5).sin(), face - 1.0 - 0.4 * (z / 3.5).cos().abs(), z) }).collect();
    for w in twine.windows(2) {
        g.cone(w[0], w[1], 0.55, 0.55, LIMB);
    }
    let top = *path.last().unwrap();
    // the runs out under the crown
    let runs = 2 + (g.unit() * 2.0) as usize;
    let mut along: Vec<[DVec3; 3]> = Vec::new();
    for k in 0..runs {
        let a = -FRAC_PI_2 + (k as f64 + 0.5 - runs as f64 / 2.0) * 0.8 + g.between(-0.25, 0.25);
        let out = DVec3::new(a.cos(), a.sin(), 0.0);
        let reach = spread * g.between(0.6, 1.0);
        let run = [top, top + out * reach * 0.5 + DVec3::Z * g.between(-0.5, 1.5), top + out * reach - DVec3::Z * reach * 0.06];
        g.limb(run.to_vec(), vec![0.9, 0.8, 0.7], Some(stem), 1, LIMB);
        along.push(run);
        // leaves where it reaches the light
        for n in 0..(2.0 + 4.0 * full) as usize {
            let s = (n as f64 + 0.5) / (2.0 + 4.0 * full).floor();
            let at = if s < 0.5 { run[0].lerp(run[1], s * 2.0) } else { run[1].lerp(run[2], s * 2.0 - 1.0) };
            let r = g.between(1.6, 2.4);
            g.leaves(at + DVec3::Z * 1.0, DVec3::new(r, r, r * 0.7));
        }
    }
    // the stems that hang, from along the runs
    for k in 0..strands {
        let run = &along[k % runs];
        let s = g.between(0.3, 1.0);
        let from = if s < 0.5 { run[0].lerp(run[1], s * 2.0) } else { run[1].lerp(run[2], s * 2.0 - 1.0) };
        let low = (height * (1.0 - (0.2 + 0.72 * hang) * g.between(0.6, 1.05))).max(1.5);
        if k % 3 == 2 {
            // a loop, hanging between two places on the runs
            let other = &along[(k + 1) % runs];
            let to = other[1].lerp(other[2], g.between(0.2, 1.0));
            let sag = (from.z.min(to.z) - low) * 0.8;
            let n = 8;
            let points: Vec<DVec3> = (0..=n).map(|i| { let t = i as f64 / n as f64; from.lerp(to, t) - DVec3::Z * sag * 4.0 * t * (1.0 - t) }).collect();
            for w in points.windows(2) {
                g.cone(w[0], w[1], 0.65, 0.65, LIMB);
            }
        } else {
            let sway = DVec3::new(g.between(-1.0, 1.0), g.between(-1.0, 0.3), 0.0) * g.between(0.5, 1.5);
            let n = ((from.z - low) / 6.0).ceil().max(1.0) as usize;
            let points: Vec<DVec3> = (0..=n).map(|i| { let t = i as f64 / n as f64; DVec3::new(from.x, from.y, from.z + (low - from.z) * t) + sway * (t * PI).sin() }).collect();
            for w in points.windows(2) {
                g.cone(w[0], w[1], 0.65, 0.6, LIMB);
            }
            if full > 0.3 {
                let end = *points.last().unwrap();
                g.blob(end + DVec3::Z * 1.2, DVec3::new(1.3, 1.3, 1.6), LEAF_DARK, true);
            }
        }
    }
}
