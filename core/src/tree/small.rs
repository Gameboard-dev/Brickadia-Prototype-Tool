//! Flowers at the size of the user's own small builds (2026-11-18): a
//! clump of flowers a hand high, and sunflowers a little taller.
//!
//! The user's `Smaller Flowers` and `Smaller Sunflowers` prefabs were
//! measured brick by brick (docs/plan/plants.md, "Smaller flowers from the
//! user's examples"). What they are made of sets what is built here:
//!
//! - **Small flowers** stand 6 to 13 microbricks tall. A head is one
//!   microbrick thick and two or three across: four wedges round a point, or
//!   four longer wedges in a pinwheel round a middle. A leaf is a pair of
//!   wedges side by side, two cells wide and one to four long, slanting up
//!   and out. Ferns sit at the foot.
//! - **Small sunflowers** stand up to 23 tall. A head is a disc one cell
//!   thick facing sideways, about four across: a two by two middle of the
//!   dark colour ringed with petals, and paler tips at its corners. Its
//!   leaves are the same pairs of wedges, three to eight cells long.
//!
//! At these sizes a plant is laid out cell by cell in effect: every part is
//! placed on the lattice of cells (the plant's foot stands in the middle
//! of a cell, see `Model::grown`), as thin as one cell where the user's
//! parts are, and the fitter cuts the slants into wedges. The full-size
//! flowers' parts are two cells thick at the least, and below 20 cells
//! tall they were blobs on sticks. The game's own fixed flower, fern and
//! branch bricks, which the user's builds use too, cannot be drawn by the
//! editor, so the ferns and stems here are microbricks and wedges.

use super::{Grown, Kind, Limb, Tree, EXTRA, LEAF, LEAF_DARK, LEAF_LIGHT, STAR, TOP, TRUNK};
use glam::DVec3;
use std::f64::consts::TAU;

/// Whether a flower of `kind` is built small at `height`: under 20 cells
/// tall, or 32 for a sunflower, whose small ones stand 23 tall in the
/// user's build and whose large ones need some dozens of seeds across.
pub(super) fn is_small(kind: Kind, height: f64) -> bool {
    match kind {
        Kind::Sunflower => height < 32.0,
        Kind::Daisy | Kind::Daffodil | Kind::Tulip | Kind::Peony | Kind::Petunia | Kind::Bed => height < 20.0,
        _ => false,
    }
}

/// The four ways along the grid, level.
const WAYS: [DVec3; 4] = [DVec3::X, DVec3::Y, DVec3::NEG_X, DVec3::NEG_Y];

/// A head's look.
#[derive(Clone, Copy, PartialEq)]
enum Head {
    /// two by two, facing up: four wedges round a point
    Cup,
    /// three by three, facing up: a pinwheel round a middle of another colour
    Star,
    /// a cup with a second, smaller one standing in it: a daffodil's trumpet
    Bell,
    /// two by two and two tall: a tulip's
    Tall,
    /// three by three and two tall: a peony's ball
    Ball,
}

/// The cell at `p`, rounded to the lattice of cell middles.
fn on_grid(p: DVec3) -> DVec3 {
    p.round()
}

/// A stem one cell thick from `foot` up `tall` cells, standing in the
/// middle of its cell. A round cone of radius 0.55 takes the cells its
/// line runs through and no others.
fn stem(g: &mut Grown, foot: DVec3, tall: f64) -> usize {
    let top = foot + DVec3::Z * tall.round();
    g.cone(foot, top, 0.55, 0.55, TRUNK);
    g.limbs.push(Limb { path: vec![foot, top], radius: vec![0.55, 0.55], parent: Some(0), level: 1 });
    g.limbs.len() - 1
}

/// A leaf as the user builds one: two wedges side by side, two cells
/// wide and one thick, `long` cells along `way` from the stem, slanting
/// up by `rise` (0 level, 1 straight up). It leaves the stem from the
/// cell at `from`.
fn leaf(g: &mut Grown, from: DVec3, way: DVec3, long: f64, rise: f64, shade: u8) {
    let up = (way * (1.0 - rise) + DVec3::Z * rise).normalize();
    let side = DVec3::Z.cross(way).normalize();
    // (its middle half a cell to one side, so its two cells of width lie on the lattice)
    let middle = from + way * 0.5 + up * long * 0.5 + side * 0.5;
    super::succulent::disc(g, middle, up, side, DVec3::new(long * 0.5 + 0.3, 1.05, 0.55), shade);
}

/// Ferns at the foot: a few leaves slanting out low all round.
fn ferns(g: &mut Grown, foot: DVec3, long: f64) {
    let start = (g.unit() * 4.0) as usize;
    for k in 0..4 {
        if g.unit() < 0.25 {
            continue;
        }
        let way = WAYS[(start + k) % 4];
        let long = long * g.between(0.7, 1.0);
        leaf(g, foot, way, long, 0.3, if k % 2 == 0 { LEAF_DARK } else { LEAF });
    }
}

/// A head of `look` on top of a stem at `top`, `petals` and `middle` its
/// two colours; with a ring of `LEAF_LIGHT` sepals under it if `sepals`.
fn head(g: &mut Grown, top: DVec3, look: Head, petals: u8, middle: u8, sepals: bool) {
    // (a head two across is centred on the corner of the stem's cell, one
    // three across on the cell; and a head one cell thick on a cell's middle
    // in height, which is half a cell up from a whole number: the plant
    // stands on the floor of its cell, so its heights count from a face)
    let corner = top + DVec3::new(0.5, 0.5, 0.0);
    match look {
        Head::Cup => g.blob(corner + DVec3::Z * 1.5, DVec3::new(1.05, 1.05, 0.6), petals, false),
        Head::Star => {
            g.blob(top + DVec3::Z * 1.5, DVec3::new(1.5, 1.5, 0.6), petals, false);
            g.blob(top + DVec3::Z * 1.5, DVec3::splat(0.7), middle, false);
        }
        Head::Bell => {
            g.blob(corner + DVec3::Z * 1.5, DVec3::new(1.05, 1.05, 0.6), petals, false);
            g.blob(corner + DVec3::Z * 2.5, DVec3::new(0.8, 0.8, 0.6), middle, false);
        }
        Head::Tall => {
            g.blob(corner + DVec3::Z * 2.0, DVec3::new(1.05, 1.05, 1.05), petals, false);
            g.blob(corner + DVec3::Z * 2.5, DVec3::new(0.6, 0.6, 0.6), middle, false);
        }
        Head::Ball => {
            g.blob(top + DVec3::Z * 2.0, DVec3::new(1.5, 1.5, 1.05), petals, false);
            g.blob(top + DVec3::Z * 2.5, DVec3::splat(0.75), middle, false);
        }
    }
    if sepals {
        g.blob(top + DVec3::Z * 0.5, DVec3::new(1.05, 0.55, 0.55), LEAF_LIGHT, false);
    }
}

/// A clump of small flowers: `count` of them a few cells apart, each a
/// stem with a leaf or two and a head, ferns at their feet. The heads are
/// of the kind's look; a bed's are cups and pinwheels in two colours, as
/// the user's are.
pub(super) fn flowers(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    if tree.kind == Kind::Sunflower {
        return sunflowers(g, tree, height, spread);
    }
    let full = tree.fullness as f64 / 100.0;
    let n = tree.count.max(1) as usize;
    g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![0.55, 0.55], None, 0);
    // Where each stands: the places of a lattice nearest the middle, a
    // head's width and a cell apart, every other row offset by half, in an
    // order the seed shuffles a little. (The user's ten heads stand in 15 by
    // 21 cells, four or five apart.) Scattered by Vogel's model and nudged
    // apart, as the large flowers are, two heads still met where a nudge
    // ran out of room; on a lattice none can.
    // (a wider spread spaces them further, up to three cells more)
    let least = if matches!(tree.kind, Kind::Daisy | Kind::Peony | Kind::Bed) { 5.0 } else { 4.0 };
    let gap = (spread / (n as f64).sqrt()).round().clamp(least, least + 3.0);
    let rows = (n as f64).sqrt().ceil() as i32 + 1;
    let mut spots: Vec<(f64, DVec3)> = Vec::new();
    for j in -rows..=rows {
        for i in -rows..=rows {
            let at = DVec3::new(i as f64 * gap + if j % 2 != 0 { (gap / 2.0).floor() } else { 0.0 }, j as f64 * gap, 0.0);
            spots.push((at.length() + g.between(0.0, gap * 0.6), at));
        }
    }
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    let spots: Vec<DVec3> = spots.into_iter().map(|s| s.1).collect();
    for k in 0..n {
        let look = match tree.kind {
            Kind::Daisy => Head::Star,
            Kind::Daffodil => Head::Bell,
            Kind::Tulip => Head::Tall,
            Kind::Peony => Head::Ball,
            Kind::Petunia => Head::Cup,
            _ => if g.unit() < 0.5 { Head::Cup } else { Head::Star },
        };
        let foot = spots[k];
        let tall = (height * if k == 0 { 1.0 } else { g.between(0.55, 1.0) } - 2.0).max(3.0);
        // a bed's heads in either of its two colours
        let (petals, middle) = if tree.kind == Kind::Bed && g.unit() < 0.5 { (EXTRA, TOP) } else { (TOP, if tree.kind == Kind::Daisy || tree.kind == Kind::Daffodil { EXTRA } else { STAR }) };
        let petunia = tree.kind == Kind::Petunia;
        // a petunia's flowers stand low over its leaves, on short stems
        let tall = if petunia { (tall * 0.5).max(2.0) } else { tall };
        stem(g, foot, tall);
        let top = foot + DVec3::Z * tall.round();
        let sepals = g.unit() < 0.3;
        head(g, top, look, petals, middle, sepals);
        let leaves = 1 + (full * 2.0 + g.unit()) as usize;
        let start = (g.unit() * 4.0) as usize;
        for j in 0..leaves {
            let at = foot + DVec3::Z * (1.0 + ((tall - 2.0) * (j as f64 + 0.5) / leaves as f64).round()).min(tall - 1.0);
            let long = g.between(1.0, 4.0).min(tall * 0.5).round().max(1.0);
            leaf(g, at, WAYS[(start + 2 * j + j / 2) % 4], long, 0.55, if j % 2 == 0 { LEAF } else { LEAF_DARK });
        }
        if petunia || g.unit() < 0.5 + full * 0.4 {
            ferns(g, foot, (tall * 0.35).clamp(1.5, 3.0));
        }
    }
}

/// Small sunflowers: each a stem one cell thick with long slanting leaves
/// and a head facing sideways, one cell thick and about four across. The
/// heads of a clump face one way, give or take a quarter turn, as grown
/// heads all face east.
fn sunflowers(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let full = tree.fullness as f64 / 100.0;
    let n = tree.count.max(1) as usize;
    g.limb_record(vec![DVec3::ZERO, DVec3::Z], vec![0.55, 0.55], None, 0);
    let east = (g.unit() * 4.0) as usize;
    let apart = (spread / (n as f64).sqrt() * 1.3).clamp(5.0, 8.0);
    let mut taken: Vec<DVec3> = Vec::new();
    for k in 0..n {
        let (far, way) = super::vogel(k, apart * 0.6);
        let mut foot = on_grid(DVec3::new(way.cos(), way.sin(), 0.0) * far.min(spread - 2.0));
        let mut tries = 0;
        while taken.iter().any(|t| (t.x - foot.x).abs() < 3.0 && (t.y - foot.y).abs() < 3.0) && tries < 8 {
            foot += WAYS[(k + tries) % 4] * 3.0;
            tries += 1;
        }
        taken.push(foot);
        let tall = (height * if k == 0 { 1.0 } else { g.between(0.5, 0.95) } - 3.0).max(5.0).round();
        stem(g, foot, tall);
        let face = WAYS[(east + (g.unit() < 0.25) as usize) % 4];
        let side = DVec3::Z.cross(face);
        // the head: its middle on the corner of four cells in its own plane, one cell out from the stem's top
        let middle = foot + DVec3::Z * (tall + 2.0) + face + side * 0.5;
        g.cone(foot + DVec3::Z * tall, foot + DVec3::Z * (tall + 1.0) + face, 0.55, 0.55, TRUNK);
        let flat = |along: f64| DVec3::new(if face.x != 0.0 { 0.55 } else { along }, if face.y != 0.0 { 0.55 } else { along }, along);
        g.blob(middle, flat(1.05), STAR, false);
        for j in 0..8 {
            let a = TAU * j as f64 / 8.0;
            let at = middle + (side * a.cos() + DVec3::Z * a.sin()) * 1.75;
            g.blob(at, flat(0.62), TOP, false);
        }
        for j in 0..4 {
            let a = TAU * (j as f64 + 0.5) / 4.0;
            g.blob(middle + (side * a.cos() + DVec3::Z * a.sin()) * 2.6, flat(0.6), EXTRA, false);
        }
        // long leaves up the stem, from a fifth of the way up to three quarters, alternating sides
        let leaves = 2 + ((tall / 6.0) * (0.6 + 0.6 * full)) as usize;
        let start = (g.unit() * 4.0) as usize;
        for j in 0..leaves {
            let t = 0.2 + 0.55 * j as f64 / (leaves - 1).max(1) as f64;
            let at = foot + DVec3::Z * (tall * t).round();
            let long = (tall * (0.42 - 0.2 * t) * (0.8 + 0.4 * full)).round().clamp(3.0, 8.0);
            leaf(g, at, WAYS[(start + j * 3) % 4], long, 0.6, if j % 2 == 0 { LEAF } else { LEAF_DARK });
        }
        ferns(g, foot, 3.0);
    }
}
