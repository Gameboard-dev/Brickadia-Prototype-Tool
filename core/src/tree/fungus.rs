//! Fungi (docs/plan/plants.md Part 3): the fly agaric, porcini, parasol,
//! shaggy ink cap, chanterelle, field mushroom, morel, puffball and bracket
//! fungi. The stinkhorn and the bonnet are left out, and there are no
//! mushroom houses (the user, 2026-11-18).
//!
//! Each starts at about its real size beside a player, who stands 25
//! microbricks tall (measured by the user, docs/plan/README.md "The
//! player"), so a microbrick is about 7 cm: ankle to shin high, 6 to 8
//! microbricks, with caps 3 to 7 across. That is about life size for a
//! puffball or a bracket, twice life for a fly agaric or a parasol, and up
//! to five times for a chanterelle or a field mushroom, whose real caps of
//! 3 to 15 cm would be one or two microbricks and read as nothing; it is
//! the least at which a cap and a stem are each a brick or more (the user, 2026-11-18, on fungi far too large).
//! A giant mushroom is a deliberate fantasy: any of them built large,
//! with what a size has room for added as it grows (plants.md 3.5), and
//! nothing switched on apart.
//!
//! A mushroom standing up is round about its stem but for its gills,
//! warts and scales, so its cap, ring and bulb are sections spun about its
//! axis (`Shape::Spun`): a chain of round cones in the half-plane, along the
//! middle of the cap's flesh, each as thick as the flesh is there. Spun
//! about a leaning stem's own axis they lean with it, so the members of a
//! clump, which lean outwards, are built the same way as one standing
//! alone. (The plan proposed the Revolve form's lathe fitter for an upright
//! cap; it fits a form's whole solid, where a cap is one part of a plant
//! among its gills and warts, which are fitted cell by cell.)
//!
//! The colour numbers, the tree's eight (plants.md 3.2): `TRUNK` the stem,
//! `LEAF` the cap, `LEAF_DARK` scales and the cap's middle, `LEAF_LIGHT`
//! a lit or pale part, `TOP` warts and wool, `EXTRA` gills or pores, `STAR`
//! the ring and volva, `LIMB` ink and spores.

use super::{across, hash, vogel, Base, Grown, Part, Shape, Tree, EXTRA, GOLDEN_ANGLE, LEAF, LEAF_DARK, LEAF_LIGHT, LIMB, STAR, TOP, TRUNK};
use glam::{DVec2, DVec3};
use std::f64::consts::{PI, TAU};

/// How fungi stand: one alone, a troop scattered over the ground, a clump
/// from one base, or a fairy ring (plants.md 3.3.5). A bracket ignores
/// it: its tiers are its count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Group {
    #[default]
    Single,
    Troop,
    Clump,
    Ring,
}

/// The groups with the words a save writes them by (`fungus = troop`).
pub const GROUPS: [(Group, &str); 4] = [(Group::Single, "single"), (Group::Troop, "troop"), (Group::Clump, "clump"), (Group::Ring, "ring")];

/// One mushroom of a group: where its stem stands, how far its top is
/// carried sideways from over its foot, how tall it is, its cap's radius,
/// how far it has opened (0 egg or button to 1 old), and the kind's own
/// fullness and extras.
#[derive(Clone, Copy)]
struct One {
    foot: DVec3,
    lean: DVec3,
    tall: f64,
    cap: f64,
    stage: f64,
    full: f64,
    extras: bool,
}

impl One {
    /// The stem's line, from its foot (0) to the top of its stem (1),
    /// `high` tall: straight up and bending into its lean as it rises.
    fn stem(&self, high: f64, t: f64) -> DVec3 {
        self.foot + DVec3::Z * high * t + self.lean * t * t
    }

    /// Which way the stem points at its top.
    fn up(&self, high: f64) -> DVec3 {
        (DVec3::Z * high + self.lean * 2.0).normalize()
    }
}

/// Grow `one` once, or as many times as the group has members, each set
/// in its place (plants.md 3.3.5). A member of a group is given the cap
/// its height has, in the proportion its kind starts at, where one alone
/// has the spread asked for.
fn grouped(g: &mut Grown, tree: &Tree, height: f64, spread: f64, one: fn(&mut Grown, &One)) {
    // (the kind's own proportion, from the size it starts at: one place for it, its row of `PLANTS`)
    let (usual_height, usual_spread) = Tree::usual_size(tree.kind);
    let ratio = usual_spread / usual_height;
    let (stage, full) = (tree.bend as f64 / 100.0, tree.fullness as f64 / 100.0);
    g.limb_record(vec![DVec3::ZERO, DVec3::Z * height], vec![1.0, 1.0], None, 0);
    let n = tree.count.max(1) as usize;
    // (one alone leans a little, its own way: a mushroom stands as true as a post nowhere)
    let lean = DVec3::new(g.between(-1.0, 1.0), g.between(-1.0, 1.0), 0.0) * height * 0.03;
    let alone = One { foot: DVec3::ZERO, lean, tall: height, cap: spread, stage, full, extras: tree.extras };
    let group = if n == 1 { Group::Single } else { tree.group };
    match group {
        Group::Single => one(g, &alone),
        Group::Troop => {
            let c = spread * 0.85 / (n as f64).sqrt();
            for k in 0..n {
                let (far, way) = vogel(k, c);
                let way = way + g.between(-0.3, 0.3);
                let size = if k == 0 { 1.0 } else { g.between(0.5, 1.0) };
                let tall = height * size;
                let cap = (tall * ratio).min(c * 0.9).max(1.0);
                let foot = DVec3::new(way.cos(), way.sin(), 0.0) * (far * g.between(0.85, 1.1)).min(spread - cap);
                let lean = DVec3::new(g.between(-1.0, 1.0), g.between(-1.0, 1.0), 0.0) * tall * 0.04;
                let stage = (stage + g.between(-0.25, 0.25)).clamp(0.0, 1.0);
                one(g, &One { foot, lean, tall, cap, stage, ..alone });
            }
        }
        Group::Clump => {
            let cap = (height * ratio).min(spread * 0.6).max(1.0);
            let base = (cap * 0.55).max(1.5);
            g.blob(DVec3::Z * base * 0.4, DVec3::new(base, base, base * 0.8), TRUNK, false);
            let turn = g.between(0.0, TAU);
            for k in 0..n {
                let size = if k == 0 { 1.0 } else { g.between(0.65, 0.95) };
                let way = turn + k as f64 * GOLDEN_ANGLE;
                let out = DVec3::new(way.cos(), way.sin(), 0.0);
                let far = if k == 0 { 0.0 } else { base * 0.6 };
                // the outer members lean out, so their caps overlap and do not collide
                let lean = out * if k == 0 { 0.0 } else { (spread - cap * size - far).max(0.0).min(height * 0.45 * size) * (0.4 + 0.6 * (k as f64 / n as f64).sqrt()) };
                let stage = (stage + g.between(-0.15, 0.15)).clamp(0.0, 1.0);
                one(g, &One { foot: out * far, lean, tall: height * size, cap: cap * size, stage, ..alone });
            }
        }
        Group::Ring => {
            let cap = (height * ratio).min(spread * PI / n as f64 * 0.8).max(1.0);
            let round = (spread - cap).max(1.0);
            let turn = g.between(0.0, TAU);
            for k in 0..n {
                let way = turn + TAU * (k as f64 + g.between(-0.2, 0.2)) / n as f64;
                let r = round + g.between(-1.5, 1.5);
                let size = g.between(0.7, 1.0);
                let foot = DVec3::new(way.cos(), way.sin(), 0.0) * r.min(spread - cap * size);
                let stage = (stage + g.between(-0.15, 0.15)).clamp(0.0, 1.0);
                one(g, &One { foot, lean: DVec3::ZERO, tall: height * size, cap: cap * size, stage, ..alone });
            }
        }
    }
}

/// A section spun about an axis through `c` along `up`: a chain of round
/// cones through `points`, each (distance out, height, half thickness).
fn spun(g: &mut Grown, c: DVec3, up: DVec3, points: &[(f64, f64, f64)], shade: u8) {
    for w in points.windows(2) {
        let ((ra, za, ta), (rb, zb, tb)) = (w[0], w[1]);
        g.parts.push(Part { shape: Shape::Spun { c, up, a: DVec2::new(ra, za), b: DVec2::new(rb, zb), ra: ta, rb: tb }, shade });
    }
}

/// A cap's outline in its own half-plane: its top and its underside at
/// each distance out from its axis, `r` its radius.
#[derive(Clone, Copy)]
pub(super) struct Cap {
    pub(super) r: f64,
    /// how high its top is over its margin, as a share of `r`
    top: f64,
    /// how flat it is: 2 a dome, 4 and more a flat disc with a rounded edge
    flat: f64,
    /// how far its underside rises towards the stem, as a share of `r`
    hollow: f64,
    /// how far it bulges below its margin, closed round the stem: a button's
    closed: f64,
    /// a raised boss in the middle (a parasol's umbo), as a share of `r`
    umbo: f64,
    /// how far the margin turns up, in cells (an old cap's)
    curl: f64,
}

impl Cap {
    pub(super) fn top(&self, x: f64) -> f64 {
        let u = (x / self.r).clamp(0.0, 1.0);
        let umbo = self.umbo * self.r * (1.0 - u / 0.18).max(0.0).powf(0.7);
        self.top * self.r * (1.0 - u.powf(self.flat)).max(0.0).powf(0.5) + umbo + self.curl * u.powi(6)
    }

    pub(super) fn under(&self, x: f64) -> f64 {
        let u = (x / self.r).clamp(0.0, 1.0);
        let round = (1.0 - u * u).max(0.0);
        -self.closed * self.r * round.sqrt() + self.hollow * self.r * round + self.curl * u.powi(6)
    }

    /// The section's middle line and half thickness, from the axis to the
    /// margin, so that the round end of the last cone reaches the margin.
    fn section(&self) -> Vec<(f64, f64, f64)> {
        let steps = (self.r / 1.5).ceil().clamp(4.0, 28.0) as usize;
        (0..=steps)
            .map(|k| {
                let x = self.r * k as f64 / steps as f64;
                let (top, under) = (self.top(x), self.under(x));
                let half = ((top - under) / 2.0).max(0.6);
                // (the last pulled in by its own thickness, so the edge is at the margin and not past it)
                let x = if k == steps { (x - half).max(0.0) } else { x };
                (x, (top + under) / 2.0, half)
            })
            .collect()
    }
}

/// How an agaric is made, by kind (see [`agaric`]).
struct Look {
    /// the stem's radius, as a share of the cap's
    stem: f64,
    /// how much wider the stem is at its foot than its top (a porcini's club)
    club: f64,
    /// a bulb at its foot, its radius over the stem's; 0 for none
    bulb: f64,
    /// rings of scales round the top of the bulb: a fly agaric's volva
    volva: bool,
    /// where on the stem its ring is, 0 for none
    ring: f64,
    /// gills, or a face of pores (a porcini's)
    gills: bool,
    /// the cap at a stage
    cap: fn(f64, f64) -> Cap,
    /// the top's own dressing: warts, scales and the like
    dress: fn(&mut Grown, &One, &Cap, DVec3, DVec3),
}

/// An agaric: a cap on a stem, with gills or pores under it, and a ring,
/// bulb or volva as its kind has them (plants.md 3.3.1).
///
/// The cap's flesh is one spun section, a skin of its own colour laid
/// along its top and another of the gills' along its underside, so a cell
/// at either face takes that face's colour and not the flesh's. Above a
/// radius of 40 cells the cap is those two skins over a hollow, so its
/// bricks grow with its surface and not its volume (plants.md 3.3.6).
/// Under a radius of 10 its gills are the underside's colour; from 10
/// they are sheets one cell thick, one cell apart at the margin, and in
/// series of shorter ones where the full ones would crowd at the stem.
fn agaric(g: &mut Grown, o: &One, look: &Look) {
    let cap = (look.cap)(o.cap, o.stage);
    // the stem runs up into the cap, which sits on its top
    let high = (o.tall - cap.top(0.0) - cap.umbo * cap.r).max(o.tall * 0.25).max(1.0);
    let rs = (o.cap * look.stem).max(0.6);
    let up = o.up(high);
    let top = o.stem(high, 1.0);
    let steps = 6;
    let path: Vec<DVec3> = (0..=steps).map(|k| o.stem(high, k as f64 / steps as f64)).collect();
    let thick = |t: f64| rs * (1.0 + (look.club - 1.0) * (1.0 - t).powi(2));
    for k in 1..=steps {
        let (a, b) = ((k - 1) as f64 / steps as f64, k as f64 / steps as f64);
        g.cone(path[k - 1], path[k], thick(a), thick(b), TRUNK);
    }
    g.limb_record(path, (0..=steps).map(|k| thick(k as f64 / steps as f64)).collect(), Some(0), 1);
    if look.bulb > 0.0 {
        let b = rs * look.bulb;
        g.blob(o.foot + DVec3::Z * b * 0.7, DVec3::new(b, b, b * 0.8), if look.volva { STAR } else { TRUNK }, false);
        if look.volva && b >= 1.6 {
            // a ring or two of scales round its rim, left by the veil the egg burst
            for row in 0..(1 + (b >= 3.0) as usize) {
                let (round, z) = (b * (0.95 - 0.12 * row as f64), b * (1.05 + 0.35 * row as f64));
                let n = (TAU * round / 2.2).round().max(5.0) as usize;
                for k in 0..n {
                    let a = TAU * (k as f64 + 0.5 * row as f64) / n as f64;
                    g.blob(o.foot + DVec3::new(a.cos(), a.sin(), 0.0) * round + DVec3::Z * z, DVec3::splat(0.75), STAR, false);
                }
            }
        }
    }
    // (no ring under a cap 10 across: on a stem a cell thick, a skirt round
    // it is wider than the stem and hides it, and the mushroom reads as two caps)
    if look.ring > 0.0 && o.stage > 0.3 && o.cap >= 5.0 {
        let at = o.stem(high, look.ring);
        let r = thick(look.ring);
        // (a skirt hanging from the stem, not a second cap: as wide as the stem at the most, and hanging steeply)
        let skirt = (r * 0.4 + 0.8 + o.cap * 0.03).min(r + 1.0);
        spun(g, at, up, &[(r - 0.3, 0.0, 0.6), (r + skirt, -skirt * 1.3, 0.55)], STAR);
    }
    // the cap: flesh, its top's skin, and its underside's
    let section = cap.section();
    let hollow = cap.r > 40.0;
    if !hollow {
        spun(g, top, up, &section, LEAF);
    }
    let skin = |x: f64, z: f64| (x, z, if hollow { 1.5 } else { 0.75 });
    let n = section.len();
    let tops: Vec<(f64, f64, f64)> = section.iter().map(|&(x, _, _)| skin(x, cap.top(x) - if hollow { 1.5 } else { 0.35 })).collect();
    spun(g, top, up, &tops[..n - 1], LEAF);
    let inner = rs + if look.gills { 0.5 } else { 0.0 };
    let unders: Vec<(f64, f64, f64)> = section.iter().filter(|s| s.0 >= inner || hollow).map(|&(x, _, _)| skin(x, cap.under(x) + if hollow { 1.5 } else { 0.35 })).collect();
    if unders.len() >= 2 && (cap.r >= 3.0 || hollow) {
        spun(g, top, up, &unders[..unders.len() - 1], if hollow { LEAF } else { EXTRA });
    }
    if hollow {
        // the margin, closing the two skins
        let x = cap.r - 1.5;
        spun(g, top, up, &[skin(x, cap.top(x) - 1.5), skin(x, cap.under(x) + 1.5)], LEAF);
    }
    if look.gills && cap.r >= 10.0 && cap.closed == 0.0 {
        gills(g, top, up, &cap, rs);
    } else if hollow || (!look.gills && cap.r >= 10.0) {
        // a face of pores, flat under the flesh
        let face: Vec<(f64, f64, f64)> = section.iter().filter(|s| s.0 >= rs).map(|&(x, _, _)| (x, cap.under(x) - 0.2, 0.7)).collect();
        if face.len() >= 2 {
            spun(g, top, up, &face, EXTRA);
        }
    }
    (look.dress)(g, o, &cap, top, up);
}

/// A cap's gills, from under the stem's edge to just inside the margin,
/// each a radial sheet one cell thick (plants.md 3.3.2).
///
/// A sheet one cell thick with a one-cell gap is the closest bricks can
/// show, so the margin has `N = 2 pi R / 2` of them. Only those that fit
/// round the stem at that spacing run all the way in; the rest are
/// lamellulae, in series: one between each pair of full ones from half
/// way out, then quarter-length ones between those, and an eighth series
/// on the largest caps.
fn gills(g: &mut Grown, top: DVec3, up: DVec3, cap: &Cap, rs: f64) {
    let full = ((TAU * (rs + 1.0) / 2.0).floor() as usize).max(3);
    let series = ((TAU * cap.r / 2.0 / full as f64).log2().ceil().clamp(0.0, 3.0)) as u32;
    let n = full << series;
    let (u, v) = (across(up), up.cross(across(up)));
    // (0.18 of the radius deep, a few cells at the most: a giant's gills
    // twenty cells deep were half its bricks, behind the first few rows
    // where nothing sees them)
    let deep = (cap.r * 0.18).clamp(1.2, 4.5);
    let rows = (deep / 1.1).ceil() as usize;
    for j in 0..n {
        // how far in it reaches: all the way, or a half, a quarter or an eighth of the way out
        let level = (0..=series).find(|s| j % (1 << (series - s)) == 0).unwrap_or(series);
        let from = if level == 0 { rs + 1.0 } else { cap.r * (1.0 - 0.5f64.powi(level as i32)) };
        let to = cap.r - 0.8;
        if to - from < 1.0 {
            continue;
        }
        let a = TAU * j as f64 / n as f64;
        let out = u * a.cos() + v * a.sin();
        let at = |x: f64, down: f64| top + out * x + up * (cap.under(x) - down);
        for row in 0..rows {
            let down = 0.4 + row as f64 * 1.1;
            // (shallower towards the margin, where the cap thins)
            let mid = (from + to) / 2.0;
            g.cone(at(from, down), at(mid, down), 0.6, 0.6, EXTRA);
            if row == 0 || (to - mid) > deep {
                g.cone(at(mid, down), at(to, down * 0.6 + 0.2), 0.6, 0.55, EXTRA);
            }
        }
    }
}

/// Points spread over a cap's top by Vogel's model, `apart` cells from
/// one another: their place, and the way out of the surface there.
fn over_top(cap: &Cap, top: DVec3, up: DVec3, apart: f64, turn: f64) -> Vec<(DVec3, DVec3)> {
    let (u, v) = (across(up), up.cross(across(up)));
    let mut out = Vec::new();
    for k in 1.. {
        let (far, way) = vogel(k, apart / 1.77);
        if far > cap.r * 0.9 {
            break;
        }
        let way = way + turn;
        let radial = u * way.cos() + v * way.sin();
        let slope = (cap.top(far + 0.5) - cap.top(far - 0.5)).clamp(-4.0, 4.0);
        out.push((top + radial * far + up * cap.top(far), (up - radial * slope).normalize()));
    }
    out
}

/// The fly agaric, *Amanita muscaria*: the storybook toadstool. A red
/// cap with white warts, domed and then flat, on a white stem with a
/// hanging ring and a swollen foot ringed with the scales of its volva;
/// as an egg, a white-warted ball sitting in that volva.
/// https://www.first-nature.com/fungi/amanita-muscaria.php
///
/// Bend is its stage, from egg to old; fullness how many warts the rain
/// has left.
pub(super) fn fly_agaric(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    grouped(g, tree, height, spread, |g, o| {
        agaric(g, o, &Look { stem: 0.15, club: 1.15, bulb: 2.0, volva: true, ring: 0.72, gills: true, cap: domed, dress: warts })
    });
}

/// The agarics' caps by stage, for the test that they open as bend rises:
/// the fly agaric's and field mushroom's, the porcini's and the parasol's.
#[cfg(test)]
pub(super) fn tests_cap(n: usize) -> fn(f64, f64) -> Cap {
    [domed, bun, drumstick][n]
}

/// A cap that opens from a closed ball through a dome to flat, the margin
/// turning up when old: a fly agaric's and a field mushroom's.
fn domed(r: f64, s: f64) -> Cap {
    let closed = ((0.35 - s) / 0.35).clamp(0.0, 1.0);
    let r = r * (0.6 + 0.4 * (s / 0.35).min(1.0));
    let top = if s < 0.35 { 0.75 - 0.2 * s / 0.35 } else { 0.55 - 0.4 * ((s - 0.35) / 0.65) };
    Cap { r, top, flat: 2.0 + 2.0 * s, hollow: 0.12 * (1.0 - closed), closed: closed * 0.55, umbo: 0.0, curl: ((s - 0.85) / 0.15).max(0.0) * (r * 0.06).max(1.0) }
}

/// White warts over a cap, as many as fullness leaves: colour dots on a
/// small cap, blobs on a large one, and on a giant's pointed cones two to
/// four cells tall (First Nature describes them as pointed).
fn warts(g: &mut Grown, o: &One, cap: &Cap, top: DVec3, up: DVec3) {
    let apart = (2.6 + cap.r * 0.05).max(2.6);
    let turn = g.between(0.0, TAU);
    for (at, out) in over_top(cap, top, up, apart, turn) {
        if g.unit() > o.full {
            continue;
        }
        let size = if cap.r < 10.0 { 0.7 } else { (0.8 + cap.r * 0.025).min(2.2) };
        if cap.r >= 25.0 {
            let tall = (cap.r * 0.06).clamp(2.0, 4.0);
            g.cone(at - out * 0.4, at + out * tall, size, 0.45, TOP);
        } else {
            g.blob(at + out * (size * 0.3 - 0.1), DVec3::splat(size), TOP, false);
        }
    }
}

/// A porcini, the penny bun, *Boletus edulis*: a thick brown bun with a
/// face of pores in place of gills, on a fat pale club of a stem netted
/// near its top, and no ring.
/// https://www.first-nature.com/fungi/boletus-edulis.php
///
/// Fullness is how much of the net shows.
pub(super) fn porcini(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    grouped(g, tree, height, spread, |g, o| {
        agaric(g, o, &Look { stem: 0.42, club: 1.4, bulb: 0.0, volva: false, ring: 0.0, gills: false, cap: bun, dress: net })
    });
}

fn bun(r: f64, s: f64) -> Cap {
    let closed = ((0.3 - s) / 0.3).clamp(0.0, 1.0);
    Cap { r: r * (0.75 + 0.25 * (s / 0.3).min(1.0)), top: 0.6 - 0.2 * s, flat: 2.5 + s, hollow: 0.05, closed: closed * 0.3, umbo: 0.0, curl: ((s - 0.85) / 0.15).max(0.0) * 1.0 }
}

/// The net on a porcini's stem: its upper part is marked `STAR`, which
/// `shade` draws as a net of pale ridges as far as fullness reaches.
fn net(g: &mut Grown, o: &One, cap: &Cap, top: DVec3, up: DVec3) {
    if o.full <= 0.05 || cap.r < 3.0 {
        return;
    }
    let rs = (o.cap * 0.42).max(0.6);
    let reach = (o.tall * 0.5 * o.full).max(2.0);
    g.cone(top - up * reach, top - up * 0.5, rs * 1.02, rs * 1.0, STAR);
}

/// A parasol, *Macrolepiota procera*: a very thin tall stem with a bulb
/// and snakeskin bands, a large double ring, and a cap that opens from a
/// ball on a stalk (a drumstick) to a wide flat disc with a boss in its
/// middle, its brown scales in rings.
/// https://www.first-nature.com/fungi/macrolepiota-procera.php
pub(super) fn parasol(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    grouped(g, tree, height, spread, |g, o| {
        agaric(g, o, &Look { stem: 0.07, club: 1.1, bulb: 2.2, volva: false, ring: 0.78, gills: true, cap: drumstick, dress: scales })
    });
}

fn drumstick(r: f64, s: f64) -> Cap {
    if s < 0.3 {
        let t = s / 0.3;
        return Cap { r: r * (0.42 + 0.2 * t), top: 0.9 - 0.3 * t, flat: 2.0, hollow: 0.0, closed: 0.7 * (1.0 - t), umbo: 0.0, curl: 0.0 };
    }
    Cap { r, top: 0.12 + 0.1 * (1.0 - ((s - 0.3) / 0.4).min(1.0)), flat: 4.0, hollow: 0.06, closed: 0.0, umbo: 0.1, curl: 0.0 }
}

/// A parasol's scales: its middle solid brown, and outside it rings of
/// small raised patches whose spacing grows outwards.
fn scales(g: &mut Grown, o: &One, cap: &Cap, top: DVec3, up: DVec3) {
    let (u, v) = (across(up), up.cross(across(up)));
    let middle = (cap.r * 0.2).max(1.0);
    spun(g, top, up, &[(0.0, cap.top(0.0) - 0.2, 0.8), (middle, cap.top(middle) - 0.2, 0.8)], LEAF_DARK);
    if cap.r < 5.0 {
        return;
    }
    let mut x = middle + 1.5;
    let mut row = 0;
    while x < cap.r * 0.9 {
        let n = (TAU * x / (2.2 + x * 0.12)).round() as usize;
        for k in 0..n {
            if g.unit() > 0.3 + 0.7 * o.full {
                continue;
            }
            let a = TAU * (k as f64 + 0.5 * (row % 2) as f64) / n as f64;
            g.blob(top + (u * a.cos() + v * a.sin()) * x + up * (cap.top(x) + 0.1), DVec3::splat(0.7), LEAF_DARK, false);
        }
        x += 1.8 + x * 0.08;
        row += 1;
    }
}

/// A shaggy ink cap, *Coprinus comatus*: a tall bell about twice as high
/// as it is wide, shaggy with recurved scales, that opens from its lower
/// edge and dissolves into black ink from there up.
/// https://www.first-nature.com/fungi/coprinus-comatus.php
///
/// Bend is its stage: a closed bell, its edge come free of the stem, then
/// inked; fullness how shaggy it is.
pub(super) fn ink_cap(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    grouped(g, tree, height, spread, |g, o| {
        let r = o.cap.max(1.2);
        let bell = (r * 2.3).min(o.tall * 0.65);
        let high = (o.tall - bell * 0.85).max(1.0);
        let rs = (r * 0.3).max(0.6);
        let up = o.up(o.tall - bell);
        let path: Vec<DVec3> = (0..=4).map(|k| o.stem(high, k as f64 / 4.0)).collect();
        for w in path.windows(2) {
            g.cone(w[0], w[1], rs, rs * 0.9, TRUNK);
        }
        g.limb_record(path, vec![rs; 5], Some(0), 1);
        let foot = o.stem(o.tall - bell, 1.0);
        // the bell's section, from its crown down to its edge, which
        // stands off the stem once it opens; inked from the edge up when old
        let open = (o.stage / 0.5).min(1.0);
        let ink = ((o.stage - 0.6) / 0.4).clamp(0.0, 1.0) * 0.6;
        let steps = (bell / 1.5).ceil().max(4.0) as usize;
        let section: Vec<(f64, f64, f64)> = (0..=steps)
            .map(|k| {
                let t = k as f64 / steps as f64;
                // (an ellipse's quarter from the crown down to the widest, and in a little towards the edge)
                let out = r * (1.0 - (1.0 - t).powi(2)).sqrt() * (1.0 - 0.15 * (1.0 - open) * t.powi(4));
                ((out - 0.6).max(0.0), bell * (1.0 - t), 0.6 + (1.0 - t) * r * 0.15)
            })
            .collect();
        let edge = ((1.0 - ink) * steps as f64).round() as usize;
        spun(g, foot, up, &section[..=edge.min(steps)], LEAF);
        if edge < steps {
            spun(g, foot, up, &section[edge..], LIMB);
        }
        // the inside of the bell closes on the stem
        g.cone(foot, foot + up * bell * 0.9, (r * 0.75).max(rs), rs, LEAF_DARK);
        if r >= 3.0 && o.full > 0.05 {
            // rows of scales curling out and down, each row offset by half a scale
            let (u, v) = (across(up), up.cross(across(up)));
            let mut row = 0;
            let mut z = bell * 0.15;
            while z < bell * (0.92 - ink) {
                let t = 1.0 - z / bell;
                let out = r * (1.0 - (1.0 - t).powi(2)).sqrt();
                let n = (TAU * out / 2.6).round().max(4.0) as usize;
                for k in 0..n {
                    if g.unit() > o.full {
                        continue;
                    }
                    let a = TAU * (k as f64 + 0.5 * (row % 2) as f64) / n as f64;
                    let radial = u * a.cos() + v * a.sin();
                    let at = foot + up * z + radial * (out - 0.3);
                    g.cone(at, at + radial * 1.0 - up * 1.0, 0.65, 0.45, TOP);
                }
                z += 2.4;
                row += 1;
            }
        }
    });
}

/// A chanterelle, *Cantharellus cibarius*: a yellow funnel with a wavy
/// margin, its stem merging into it, with forked false gills running down
/// the stem under it.
/// https://www.first-nature.com/fungi/cantharellus-cibarius.php
///
/// Bend is how wavy its margin is; fullness how deep its false gills.
pub(super) fn chanterelle(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    grouped(g, tree, height, spread, |g, o| {
        let r = o.cap.max(1.5);
        let rise = r * 0.38;
        let high = (o.tall - rise).max(1.0);
        let up = o.up(high);
        let top = o.stem(high, 1.0);
        let rs = (r * 0.2).max(0.6);
        // the stem, widening into the funnel
        // (its top end's ball sunk under the funnel's floor, where it stood up through it as a knob)
        let sunk = rs * 1.8 - r * 0.1;
        let path: Vec<DVec3> = (0..=4).map(|k| o.stem(high - sunk.max(0.0), k as f64 / 4.0)).collect();
        for (k, w) in path.windows(2).enumerate() {
            let t = |k: usize| k as f64 / 4.0;
            g.cone(w[0], w[1], rs * (1.0 + t(k).powi(3) * 0.8), rs * (1.0 + t(k + 1).powi(3) * 0.8), LEAF_LIGHT);
        }
        g.limb_record(path, vec![rs; 5], Some(0), 1);
        let steps = (r / 1.5).ceil().max(4.0) as usize;
        let funnel: Vec<(f64, f64, f64)> = (0..=steps)
            .map(|k| {
                let x = r * k as f64 / steps as f64;
                let half = (r * 0.13 * (1.0 - 0.4 * x / r)).max(0.6);
                ((x - if k == steps { half } else { 0.0 }).max(0.0), rise * (x / r).powf(1.6) - half * 0.3, half)
            })
            .collect();
        spun(g, top, up, &funnel, LEAF);
        // the wavy margin: lobes where the wave stands out
        let (u, v) = (across(up), up.cross(across(up)));
        let waves = 5 + (g.unit() * 5.0) as usize;
        let wave = o.stage * 0.14;
        let turn = g.between(0.0, TAU);
        if wave > 0.01 && r >= 3.0 {
            for k in 0..waves {
                let a = turn + TAU * (k as f64 + 0.25) / waves as f64;
                let lobe = (r * 0.22).max(1.0);
                let at = top + (u * a.cos() + v * a.sin()) * (r * (1.0 + wave) - lobe) + up * (rise - 0.2);
                g.blob(at, DVec3::new(lobe, lobe, (r * 0.1).max(0.7)), LEAF, false);
            }
        }
        // false gills: ridges from down the stem out under the funnel to its edge
        if r >= 3.0 && o.full > 0.05 {
            let n = ((TAU * r / 3.0).round() as usize).max(5);
            for k in 0..n {
                let a = TAU * k as f64 / n as f64;
                let out = u * a.cos() + v * a.sin();
                let low = top - up * (rise * 0.6 + o.full * rise);
                let at = |x: f64| top + out * x + up * (rise * (x / r).powf(1.6) - r * 0.13 * (1.0 - 0.4 * x / r) - 0.4);
                g.cone(low + out * rs * 0.9, at(r * 0.45), 0.6, 0.6, EXTRA);
                g.cone(at(r * 0.45), at(r * 0.9), 0.6, 0.55, EXTRA);
            }
        }
    });
}

/// The field mushroom, *Agaricus*, and the button mushroom of the shops:
/// a white cap, hemispherical then flat, a thin ring, pink then brown
/// gills. In its colour set the honey fungus, which grows in clumps on
/// stumps (plants.md 3.1).
/// https://www.first-nature.com/fungi/agaricus-bisporus.php
pub(super) fn field_mushroom(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    grouped(g, tree, height, spread, |g, o| {
        agaric(g, o, &Look { stem: 0.24, club: 1.05, bulb: 0.0, volva: false, ring: 0.62, gills: true, cap: domed, dress: flecks })
    });
}

/// A few darker scales on a field mushroom's cap, as fullness has them.
fn flecks(g: &mut Grown, o: &One, cap: &Cap, top: DVec3, up: DVec3) {
    let turn = g.between(0.0, TAU);
    for (at, out) in over_top(cap, top, up, 3.2, turn) {
        if g.unit() < o.full * 0.5 {
            g.blob(at + out * 0.05, DVec3::splat(0.65), LEAF_DARK, false);
        }
    }
}

/// A morel, *Morchella*: a hollow cone of pits and ridges like a
/// honeycomb on a short pale stalk; the black morel's ridges run up it.
/// https://mdc.mo.gov/discover-nature/field-guide/yellow-morel-common-morel
///
/// The pits are drawn by `shade`, as a pattern of scattered points
/// (plants.md 3.3.3), coloured and not sunk: a pit sunk a cell into the
/// distance would make its steps sharper than the distance says. Bend
/// runs from the yellow morel to the black; Extras leaves the cap's lower
/// edge free of the stalk.
pub(super) fn morel(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    grouped(g, tree, height, spread, |g, o| {
        let r = o.cap.max(1.2);
        let cone = (o.tall * 0.62).max(r * 1.6);
        let high = (o.tall - cone).max(1.0);
        let rs = (r * 0.55).max(0.6);
        let up = o.up(high);
        let path: Vec<DVec3> = (0..=3).map(|k| o.stem(high, k as f64 / 3.0)).collect();
        for w in path.windows(2) {
            g.cone(w[0], w[1], rs * 1.1, rs, TRUNK);
        }
        g.limb_record(path, vec![rs; 4], Some(0), 1);
        let top = o.stem(high, 1.0);
        let black = o.stage > 0.5;
        // an egg drawn to a blunt point: widest a quarter of the way up
        let steps = (cone / 1.5).ceil().max(4.0) as usize;
        let section: Vec<(f64, f64, f64)> = (0..=steps)
            .map(|k| {
                let t = k as f64 / steps as f64;
                let wide = r * (t / 0.25).min(1.0).powf(0.5) * (1.0 - ((t - 0.25).max(0.0) / 0.75).powf(1.4 - 0.4 * o.stage)).max(0.0).powf(0.6);
                (0.0, cone * t, wide.max(rs * 0.8).min(r))
            })
            .collect();
        let section: Vec<(f64, f64, f64)> = section.into_iter().map(|(x, z, w)| (x, z.min(cone - w * 0.6), w)).collect();
        spun(g, top, up, &section, if black { LIMB } else { LEAF });
        if o.extras {
            spun(g, top, up, &[(rs, cone * 0.15, 0.6), (r * 0.95, -r * 0.1, 0.6)], if black { LIMB } else { LEAF });
        }
    });
}

/// A puffball: the giant puffball, *Calvatia gigantea*, a lumpy ball
/// with no stem, or the common puffball, *Lycoperdon perlatum*, a pear
/// covered in warts with a pore at its top.
/// https://www.first-nature.com/fungi/calvatia-gigantea.php
///
/// Bend runs from the ball to the pear; fullness is its warts; Extras is
/// ripe: a ball's skin cracks (drawn by `shade`), a pear's pore opens.
pub(super) fn puffball(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    grouped(g, tree, height, spread, |g, o| {
        let r = o.cap.max(1.5);
        let pear = o.stage;
        let tall = o.tall.min(r * (1.7 + 1.0 * pear)).max(2.0);
        let up = o.up(tall);
        let steps = (tall / 1.2).ceil().max(4.0) as usize;
        let section: Vec<(f64, f64, f64)> = (0..=steps)
            .map(|k| {
                let t = k as f64 / steps as f64;
                // a ball: a flattened circle; a pear: narrowed to a stalk below its middle
                let ball = (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt();
                let neck = 0.35 + 0.65 * (t / 0.55).min(1.0).powf(1.5);
                let wide = r * ball.max(0.25) * (1.0 - pear + pear * neck);
                (0.0, (tall * t).min(tall - wide * 0.6).max(wide * 0.5), wide.max(0.6))
            })
            .collect();
        let ripe_ball = o.extras && pear < 0.5;
        spun(g, o.foot, up, &section, if ripe_ball { LIMB } else { LEAF });
        g.limbs.push(super::Limb { path: vec![o.foot, o.foot + up * tall], radius: vec![r, r], parent: Some(0), level: 1 });
        // warts by the spherical form of Vogel's model
        if o.full > 0.05 && r >= 2.5 {
            let (u, v) = (across(up), up.cross(across(up)));
            let n = ((4.0 * PI * r * r) / (2.4 * 2.4) * o.full) as usize;
            for k in 0..n {
                let z = 1.0 - (2.0 * k as f64 + 1.0) / n.max(1) as f64;
                if z < -0.1 {
                    continue;
                }
                let a = k as f64 * GOLDEN_ANGLE;
                let h = tall * (0.5 + 0.5 * z);
                let t = h / tall;
                let ball = (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt();
                let neck = 0.35 + 0.65 * (t / 0.55).min(1.0).powf(1.5);
                let wide = r * ball.max(0.25) * (1.0 - pear + pear * neck);
                g.blob(o.foot + up * h + (u * a.cos() + v * a.sin()) * (wide - 0.1), DVec3::splat(0.65), TOP, false);
            }
        }
        if o.extras && pear >= 0.5 {
            g.blob(o.foot + up * (tall - 0.4), DVec3::new(r * 0.2 + 0.6, r * 0.2 + 0.6, 0.8), LIMB, false);
        }
    });
}

/// Bracket fungi: the artist's conk, the hoof fungus, chicken of the
/// woods, and the oyster mushroom in its colour set, which has the same
/// shape (plants.md 3.1). Shelves on wood, half a flattened disc in plan,
/// thick where they meet the wood and thin at their edge, in tiers each a
/// little smaller and to one side of the one below.
/// https://www.first-nature.com/fungi/ganoderma-applanatum.php
///
/// Count is its tiers, fullness how thick the shelves are (from a thin
/// shelf to a hoof about half as deep as it is wide), bend how wavy their
/// edges. With Extras it grows on a stump of its own; without, against the
/// high y side of its box, so it can be set against a tree, a wall or a
/// post (plants.md 3.3.4), and nothing of it reaches past that side (see
/// `Model::cut`). Its top is banded in growth zones and its underside is
/// a face of pores, both by `shade`.
pub(super) fn bracket(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (thick, wave) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let tiers = tree.count.max(1) as usize;
    let stump = tree.extras;
    // the host: a stump, or the face of whatever stands on the high y side
    let host = (spread * 0.42).max(2.0);
    let (face, out): (DVec3, DVec3) = if stump { (DVec3::ZERO, DVec3::ZERO) } else { (DVec3::Y * spread, -DVec3::Y) };
    if stump {
        g.trunk(DVec3::ZERO, height, Base::Sloped, &|z: f64| host * (1.12 - 0.12 * z / height), TRUNK);
    } else {
        g.limb_record(vec![face, face + DVec3::Z * height], vec![1.0, 1.0], None, 0);
    }
    let reach = if stump { spread - host } else { spread * 1.2 }.max(2.0);
    let turn = g.between(0.0, TAU);
    for k in 0..tiers {
        let t = if tiers == 1 { 0.5 } else { k as f64 / (tiers - 1) as f64 };
        let size = 1.0 - 0.3 * t * g.between(0.6, 1.0);
        let r = reach * size;
        let deep = (r * (0.18 + 0.5 * thick)).max(1.2);
        let z = height * (0.15 + 0.75 * t) + g.between(-1.0, 1.0);
        let (at, way) = if stump {
            let a = turn + k as f64 * 2.1;
            let w = DVec3::new(a.cos(), a.sin(), 0.0);
            (w * host * 0.7 + DVec3::Z * z, w)
        } else {
            (face + DVec3::X * spread * 0.45 * g.between(-1.0, 1.0) * (1.0 - size * 0.5) + DVec3::Z * z, out)
        };
        let side = DVec3::Z.cross(way).normalize();
        // (its own lean down from the wood, a few degrees)
        let x = (way - DVec3::Z * 0.08).normalize();
        super::succulent::disc(g, at, x, side, DVec3::new(r, r * 1.15, deep * 0.5), LEAF);
        // a wavy edge: lobes along it
        if wave > 0.05 && r >= 4.0 {
            let lobes = 3 + (wave * 4.0) as usize;
            for j in 0..lobes {
                let a = -1.2 + 2.4 * (j as f64 + 0.5) / lobes as f64;
                let rim = at + x * r * 0.86 * a.cos() + side * r * 1.0 * a.sin();
                let lobe = r * 0.22 * wave + 0.8;
                super::succulent::disc(g, rim, x, side, DVec3::new(lobe, lobe * 1.3, (deep * 0.25).max(0.7)), LEAF);
            }
        }
    }
}

/// A number from 0 to 1 for each lattice point and each of three ways.
fn jitter(x: i32, y: i32, z: i32, seed: u32) -> DVec3 {
    DVec3::new(hash(x, y, z, seed), hash(x, y, z, seed ^ 0x9E37), hash(x, y, z, seed ^ 0x7F4A))
}

/// How near `p` is to the edge between the two nearest of points
/// scattered one to each cell of a lattice `size` cells on a side
/// (Worley's cellular pattern): the distance to the second nearest less
/// that to the nearest, in cells. Small on a ridge between two points.
/// https://en.wikipedia.org/wiki/Worley_noise
fn ridge(p: DVec3, size: DVec3, seed: u32) -> f64 {
    let q = p / size;
    let base = q.floor();
    let (mut first, mut second) = (f64::INFINITY, f64::INFINITY);
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let cell = base + DVec3::new(dx as f64, dy as f64, dz as f64);
                let point = cell + jitter(cell.x as i32, cell.y as i32, cell.z as i32, seed) * 0.8 + 0.1;
                let d = ((q - point) * size).length();
                if d < first {
                    (first, second) = (d, first);
                } else if d < second {
                    second = d;
                }
            }
        }
    }
    second - first
}

/// The patterns on fungi, by kind, part and colour number: the pits and
/// ridges of a morel, a ripe puffball's cracks, a porcini's net, a
/// parasol's snakeskin, and a bracket's growth zones and pores. Each is a
/// pure function of the place, as the birch's marks are, so a brick's
/// colour does not depend on the order it is asked in.
pub(super) fn shade(kind: super::Kind, shape: Shape, part: u8, p: DVec3, seed: u32) -> u8 {
    use super::Kind;
    match (kind, shape, part) {
        (Kind::Morel, Shape::Spun { .. }, LEAF) => if ridge(p, DVec3::splat(3.6), seed) < 0.9 { LEAF_LIGHT } else { LEAF_DARK },
        // (the black morel's ridges run up the cone: its points stretched upwards)
        (Kind::Morel, Shape::Spun { .. }, LIMB) => if ridge(p, DVec3::new(3.2, 3.2, 6.0), seed) < 0.9 { LEAF_LIGHT } else { LEAF_DARK },
        (Kind::Puffball, Shape::Spun { c, up, .. }, LIMB) => if (p - c).dot(up) > 0.0 && ridge(p, DVec3::splat(4.5), seed) < 0.7 { LEAF_DARK } else { LEAF },
        (Kind::Porcini, _, STAR) => if ridge(p, DVec3::new(2.6, 2.6, 3.4), seed) < 0.7 { TOP } else { TRUNK },
        (Kind::Parasol, Shape::Cone { a, ba, .. }, TRUNK) => {
            let along = ba.normalize_or_zero();
            let d = p - a;
            let flat = d - along * d.dot(along);
            let (u, v) = (across(along), along.cross(across(along)));
            let angle = flat.dot(v).atan2(flat.dot(u));
            if ((d.dot(along) + 0.7 * (angle * 5.0).sin()) / 2.6).floor() as i64 % 2 == 0 { LEAF_DARK } else { TRUNK }
        }
        (Kind::Bracket, Shape::Disc { c, turn, inv, .. }, LEAF) => {
            let local = turn * (p - c);
            let scaled = local * inv;
            if scaled.z < -0.2 {
                EXTRA
            } else if (local.x * local.x + local.y * local.y).sqrt() > 0.88 / inv.x.min(inv.y) || ((local.x * local.x + local.y * local.y).sqrt() / 2.4) as i64 % 2 == 1 {
                LEAF_LIGHT
            } else {
                LEAF
            }
        }
        (_, _, part) => part,
    }
}
