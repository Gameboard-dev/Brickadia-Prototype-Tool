//! Fungi (docs/plan/plants.md Part 3): the fly agaric, porcini,
//! chanterelle and bracket fungi. The stinkhorn and the bonnet were left
//! out, and there are no mushroom houses (the user, 2026-11-18). The field
//! mushroom, morel, parasol, puffball and shaggy ink cap were built and
//! taken out on the user's seeing them in the editor (2026-11-19): they
//! lacked distinct shapes and a structure that pleases when placed in the
//! game. A save naming one reads as a kept kind (see `tree::RETIRED`).
//!
//! Each starts at about its real size beside a player, who stands 25
//! microbricks tall (measured by the user, docs/plan/README.md "The
//! player"), so a microbrick is about 7 cm: ankle to shin high, 6 to 8
//! microbricks, with caps 3 to 7 across. That is about life size for a
//! bracket, twice life for a fly agaric or a porcini, and up to five
//! times for a chanterelle, whose real caps of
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
//! `LEAF` the cap, `LEAF_LIGHT` a lit or pale
//! part, `TOP` warts and wool, `EXTRA` gills or pores, `STAR`
//! the ring and volva.

use super::{across, vogel, Base, Grown, Part, Shape, Tree, EXTRA, LEAF, LEAF_LIGHT, STAR, TOP, TRUNK};
use glam::{DVec2, DVec3};
use std::f64::consts::TAU;

/// The words a save wrote for how fungi stood, before the setting was
/// taken out (2026-11-19): every fungus now stands in a troop, or alone
/// when there is one. A save's `fungus` line is read and then ignored, so
/// a save with a clump or a fairy ring opens as a troop.
pub const OLD_GROUPS: [&str; 4] = ["single", "troop", "clump", "ring"];

/// One mushroom of a troop: where its stem stands, how far its top is
/// carried sideways from over its foot (where its cap's middle is), how
/// tall it is, its cap's radius,
/// how far it has opened (0 egg or button to 1 old), and the kind's own
/// fullness.
#[derive(Clone, Copy)]
pub(super) struct One {
    pub(super) foot: DVec3,
    pub(super) lean: DVec3,
    pub(super) tall: f64,
    pub(super) cap: f64,
    pub(super) stage: f64,
    full: f64,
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

/// Grow `one` once, or Count times as a troop (the user, 2026-11-19: the
/// clump and the fairy ring, and a setting to choose among them, were
/// confusing; a fungus is always a troop).
///
/// Each mushroom's cap follows its height, in the proportion its kind
/// starts at, and the troop takes the room its caps need: no two caps
/// overlap, with two cells between them, however many there are.
/// The spread (the form's dot) is how widely they scatter, and a lower
/// bound only: a troop too many for it spreads wider. Before, the caps
/// were sized from the spread, so raising the count did nothing until the
/// dot was dragged out, and then they clipped into one another.
///
/// They are placed by dart throwing (a Poisson disc sampling, rejecting a
/// place too near one already taken): half the darts are thrown near a
/// mushroom already standing, so a troop has clusters, and the rest over
/// the whole area. A mushroom no dart can place widens the area by a tenth
/// and is thrown again, so every one is placed.
/// https://en.wikipedia.org/wiki/Supersampling#Poisson_disk
///
/// The stage (how far a cap has opened) is no longer a setting: a troop
/// has a stage of its own from its seed, and each mushroom one near it,
/// near its neighbours' too (a slow wave across the troop plus a little of
/// its own), so a troop has buttons beside open caps. A kind whose `bend`
/// is something else (the chanterelle's waviness) is grown with `staged`
/// false and keeps it.
fn grouped(g: &mut Grown, tree: &Tree, height: f64, spread: f64, staged: bool, one: fn(&mut Grown, &One)) {
    g.limb_record(vec![DVec3::ZERO, DVec3::Z * height], vec![1.0, 1.0], None, 0);
    for o in troop(g, tree, height, spread, staged) {
        one(g, &o);
    }
}

/// Where each mushroom of a troop stands, how tall, how wide its cap and
/// how far opened (see [`grouped`]), all chosen before any is grown.
pub(super) fn troop(g: &mut Grown, tree: &Tree, height: f64, spread: f64, staged: bool) -> Vec<One> {
    // (the kind's own proportion, from the size it starts at: one place for it, its row of `PLANTS`)
    let (usual_height, usual_spread) = Tree::usual_size(tree.kind);
    let ratio = usual_spread / usual_height;
    let full = tree.fullness as f64 / 100.0;
    let n = tree.count.max(1) as usize;
    // the troop's own stage, and the slow wave of stage across it
    let mean = g.between(0.3, 0.8);
    let (wave, phase) = (g.between(0.0, TAU), g.between(0.0, TAU));
    // each one's height, cap and lean, the first the tallest; placed largest first, so the small fill the gaps
    let members: Vec<(f64, f64, DVec3)> = (0..n)
        .map(|k| {
            let tall = height * if k == 0 { 1.0 } else { g.between(0.55, 1.0) };
            let cap = (tall * ratio).max(1.0);
            // (one alone leans a little, its own way: a mushroom stands as true as a post nowhere)
            let lean = DVec3::new(g.between(-1.0, 1.0), g.between(-1.0, 1.0), 0.0) * tall * 0.03;
            (tall, cap, lean)
        })
        .collect();
    // How far apart two caps' middles must be: their radii, with room for a
    // chanterelle's wavy margin (up to a seventh wider) and two cells more,
    // since the fitter's bricks reach up to half a cell past a surface and
    // two caps a cell and a half apart were bricks touching at a corner.
    let clear = |a: f64, b: f64| (a + b) * 1.15 + 2.0;
    let room: f64 = members.iter().map(|m| (m.1 * 1.15 + 1.0).powi(2)).sum();
    // (a disc holds its circles at about 0.5 of its area when thrown at random)
    let mut reach = if n == 1 { 0.0 } else { spread.max((room / 0.5).sqrt()) };
    let mut placed: Vec<(DVec3, f64)> = Vec::new();
    let mut out = Vec::with_capacity(n);
    for &(tall, cap, lean) in &members {
        let mut at = None;
        while at.is_none() {
            for dart in 0..60 {
                let p = if placed.is_empty() {
                    DVec3::ZERO
                } else if dart % 2 == 0 {
                    // near one standing: a cluster
                    let (q, r) = placed[(g.unit() * placed.len() as f64) as usize % placed.len()];
                    let a = g.between(0.0, TAU);
                    q + DVec3::new(a.cos(), a.sin(), 0.0) * clear(r, cap) * g.between(1.0, 1.4)
                } else {
                    let (a, r) = (g.between(0.0, TAU), reach * g.unit().sqrt());
                    DVec3::new(a.cos(), a.sin(), 0.0) * r
                };
                // its cap's middle, where its stem's lean carries it
                let top = p + lean;
                if top.truncate().length() + cap > reach.max(cap) + 1e-9 && n > 1 {
                    continue;
                }
                if placed.iter().all(|(q, r)| q.truncate().distance(top.truncate()) >= clear(*r, cap)) {
                    at = Some(p);
                    break;
                }
            }
            if at.is_none() {
                reach *= 1.1;
            }
        }
        let foot = at.unwrap();
        placed.push((foot + lean, cap));
        let stage = if staged {
            let local = 0.15 * ((foot.x / (4.0 * cap)).sin() * wave.cos() + (foot.y / (4.0 * cap) + phase).sin() * wave.sin());
            (mean + local + g.between(-0.08, 0.08)).clamp(0.0, 1.0)
        } else {
            tree.bend as f64 / 100.0
        };
        out.push(One { foot, lean, tall, cap, stage, full });
    }
    out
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
    /// how far the margin turns up, in cells (an old cap's)
    curl: f64,
}

impl Cap {
    pub(super) fn top(&self, x: f64) -> f64 {
        let u = (x / self.r).clamp(0.0, 1.0);
        self.top * self.r * (1.0 - u.powf(self.flat)).max(0.0).powf(0.5) + self.curl * u.powi(6)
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
    let high = (o.tall - cap.top(0.0)).max(o.tall * 0.25).max(1.0);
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
    grouped(g, tree, height, spread, true, |g, o| {
        agaric(g, o, &Look { stem: 0.15, club: 1.15, bulb: 2.0, volva: true, ring: 0.72, gills: true, cap: domed, dress: warts })
    });
}

/// The agarics' caps by stage, for the test that they open as bend rises:
/// the fly agaric's and the porcini's.
#[cfg(test)]
pub(super) fn tests_cap(n: usize) -> fn(f64, f64) -> Cap {
    [domed, bun][n]
}

/// A cap that opens from a closed ball through a dome to flat, the margin
/// turning up when old: a fly agaric's.
fn domed(r: f64, s: f64) -> Cap {
    let closed = ((0.35 - s) / 0.35).clamp(0.0, 1.0);
    let r = r * (0.6 + 0.4 * (s / 0.35).min(1.0));
    let top = if s < 0.35 { 0.75 - 0.2 * s / 0.35 } else { 0.55 - 0.4 * ((s - 0.35) / 0.65) };
    Cap { r, top, flat: 2.0 + 2.0 * s, hollow: 0.12 * (1.0 - closed), closed: closed * 0.55, curl: ((s - 0.85) / 0.15).max(0.0) * (r * 0.06).max(1.0) }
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
    grouped(g, tree, height, spread, true, |g, o| {
        agaric(g, o, &Look { stem: 0.42, club: 1.4, bulb: 0.0, volva: false, ring: 0.0, gills: false, cap: bun, dress: |_, _, _, _, _| {} })
    });
}

fn bun(r: f64, s: f64) -> Cap {
    let closed = ((0.3 - s) / 0.3).clamp(0.0, 1.0);
    Cap { r: r * (0.75 + 0.25 * (s / 0.3).min(1.0)), top: 0.6 - 0.2 * s, flat: 2.5 + s, hollow: 0.05, closed: closed * 0.3, curl: ((s - 0.85) / 0.15).max(0.0) * 1.0 }
}

/// A chanterelle, *Cantharellus cibarius*: a yellow funnel with a wavy
/// margin, its stem merging into it, with forked false gills running down
/// the stem under it.
/// https://www.first-nature.com/fungi/cantharellus-cibarius.php
///
/// Bend is how wavy its margin is; fullness how deep its false gills.
pub(super) fn chanterelle(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    grouped(g, tree, height, spread, false, |g, o| {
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

/// The patterns on fungi, by kind, part and colour number: a bracket's
/// growth zones and pores. Each is a
/// pure function of the place, as the birch's marks are, so a brick's
/// colour does not depend on the order it is asked in.
pub(super) fn shade(kind: super::Kind, shape: Shape, part: u8, p: DVec3) -> u8 {
    use super::Kind;
    match (kind, shape, part) {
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
