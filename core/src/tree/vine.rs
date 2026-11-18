//! The climbing vine (the user, 2026-11-18): a vine that grows up a wall
//! or round a post as the user's `Creeping Vine` prefab does, in the
//! Potted category beside the trellis.
//!
//! The prefab was measured brick by brick (docs/plan/plants.md, "The
//! climbing vine"). It is 88 microbricks tall, one stem at its foot that
//! branches as it climbs, narrow for its lowest third (8 to 27 cells
//! across) and spreading to 55 by 67 across between a half and four fifths
//! of its height, narrowing again at its top. Its leaves and small flowers
//! are spread all through it, and it is one green. The prefab is made of
//! the game's fixed fern, flower, branch and octagonal plate bricks, which
//! the editor cannot draw; here the stems are a microbrick thick, a leaf
//! is two cells wide and one thick, and a flower is two by two, all
//! microbricks and wedges.
//!
//! The stems are grown as shoots, step by step: each rises, wanders a
//! little, and now and then puts out a side shoot, until it reaches the
//! top or the edge of the outline the prefab has. Against a wall every
//! shoot keeps to the wall's face, so the vine is a flat spread of stems
//! with its leaves in front; round a post the shoots wind up its surface
//! and lean out from it as they rise, as the prefab spreads.

use super::{across, turned, Grown, Tree, LEAF, LEAF_DARK, LEAF_LIGHT, LIMB, STAR, TOP, TRUNK};
use glam::DVec3;
use std::f64::consts::TAU;

/// What a vine climbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Climb {
    /// a wall just behind its point, on its high y side
    #[default]
    Wall,
    /// a wooden post at its point, which is built with it
    Post,
}

/// The ways of climbing with the words a save writes them by (`vine = post`).
pub const CLIMBS: [(Climb, &str); 2] = [(Climb::Wall, "wall"), (Climb::Post, "post")];

/// How far behind its point the wall is, in cells: its stems lie a cell in
/// front of it and its leaves in front of those.
const WALL: f64 = 2.0;

/// How far out the vine reaches at the share `t` of its height, as a
/// share of its spread: the user's prefab measured in tenths of its
/// height (narrow to a third of the way up, widest from a half to four
/// fifths, and drawn in over its top).
fn outline(t: f64) -> f64 {
    let rise = ((t - 0.08) / 0.42).clamp(0.0, 1.0);
    let rise = rise * rise * (3.0 - 2.0 * rise);
    let top = if t > 0.75 { (1.0 - ((t - 0.75) / 0.27).powi(2)).max(0.0).sqrt() } else { 1.0 };
    (0.14 + 0.86 * rise) * top
}

/// One shoot waiting to grow: where it starts, which way, how many steps
/// it may take, how deep in the branching it is, and the limb it springs from.
struct Shoot {
    at: DVec3,
    way: DVec3,
    steps: usize,
    depth: u8,
    parent: usize,
}

/// A climbing vine: Count main stems from its foot, fullness its leaves,
/// bend how far its stems wander, and Extras its small flowers.
pub(super) fn vine(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    let (full, wander) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let post = tree.climb == Climb::Post;
    let step = 2.5;
    let rp = (spread * 0.07).clamp(1.5, 3.0);
    let root = g.limb_record(vec![DVec3::ZERO, DVec3::Z * height], vec![rp, rp], None, 0);
    if post {
        g.cone(DVec3::ZERO, DVec3::Z * height, rp, rp, LIMB);
    }
    let plane = WALL - 1.0;
    // keeps a point where the vine may be: on the wall's face, or off the post's surface
    let hold = |p: DVec3| -> DVec3 {
        if post {
            let flat = p.truncate();
            let out = flat.length();
            let least = rp + 0.9;
            if out < least {
                let way = if out > 1e-6 { flat / out } else { glam::DVec2::X };
                return DVec3::new(way.x * least, way.y * least, p.z);
            }
            p
        } else {
            DVec3::new(p.x, plane, p.z)
        }
    };
    let stems = tree.count.max(1) as usize;
    let mut waiting: Vec<Shoot> = Vec::new();
    let turn = g.between(0.0, TAU);
    for k in 0..stems {
        let a = turn + TAU * k as f64 / stems as f64;
        let at = if post { hold(DVec3::new(a.cos(), a.sin(), 0.0) * (rp + 0.9)) } else { hold(DVec3::X * (k as f64 - (stems - 1) as f64 / 2.0) * 2.0) };
        waiting.push(Shoot { at, way: DVec3::Z, steps: (height / step * 1.25) as usize, depth: 0, parent: root });
    }
    let mut tips: Vec<(DVec3, DVec3)> = Vec::new();
    let mut shoots = 0;
    while let Some(s) = waiting.pop() {
        shoots += 1;
        if shoots > 400 {
            break;
        }
        let mut path = vec![s.at];
        let (mut at, mut way) = (s.at, s.way);
        let hand = if g.unit() < 0.5 { -1.0 } else { 1.0 };
        // (which way along the wall a side shoot heads: the way it left its stem)
        let aside = if s.way.x.abs() > 0.05 { s.way.x.signum() } else { hand };
        for n in 0..s.steps {
            let t = (at.z / height).clamp(0.0, 1.0);
            let reach = spread * outline(t);
            // which way is out from the vine's middle, level
            let out = if post { DVec3::new(at.x, at.y, 0.0).normalize_or_zero() } else { DVec3::X * at.x.signum() };
            let far = if post { at.truncate().length() } else { at.x.abs() };
            // Rising, wandering, and a side shoot heading out until it
            // nears the outline: without that it turned up at once, and a
            // vine on a wall was a column one stem wide.
            let lateral = if s.depth == 0 { 0.0 } else { 0.9 * (1.0 - far / reach.max(1.0)).max(0.0) };
            let mut next = way + DVec3::new(g.between(-1.0, 1.0), g.between(-1.0, 1.0), g.between(-0.5, 0.5)) * (0.2 + 0.5 * wander) + DVec3::Z * if s.depth == 0 { 0.45 } else { 0.25 } + if post { out } else { DVec3::X * aside } * lateral;
            if post {
                // round the post as it climbs, and out from it once the vine spreads
                next += out.cross(DVec3::Z) * hand * 0.35 + out * (0.45 * outline(t) - 0.15);
            }
            if far > reach {
                next -= out * 0.9;
            }
            if !post {
                next.y = 0.0;
            }
            way = next.normalize_or_zero();
            if way == DVec3::ZERO {
                way = DVec3::Z;
            }
            let ahead = hold(at + way * step);
            if ahead.z > height - 1.0 || ahead.z < 0.0 {
                break;
            }
            at = ahead;
            path.push(at);
            // leaves beside the stem, in front of it, as fullness has them
            let along = (at - path[path.len() - 2]).normalize_or_zero();
            for _ in 0..1 + (full > 0.5 && g.unit() < full) as usize {
                if g.unit() > 0.45 + 0.5 * full {
                    continue;
                }
                let front = if post { out } else { DVec3::NEG_Y };
                let side = along.cross(front).normalize_or_zero();
                let lean = if (n + g.limbs.len()) % 2 == 0 && g.unit() < 0.8 { 1.0 } else { -1.0 };
                let centre = at + side * lean * 1.1 + front * 0.9;
                let up = (along + side * lean * 0.6).normalize_or_zero();
                let shade = [LEAF, LEAF_DARK, LEAF, LEAF_LIGHT][(g.unit() * 4.0) as usize % 4];
                super::succulent::disc(g, centre, up, side, DVec3::new(1.4, 1.1, 0.6), shade);
            }
            if tree.extras && g.unit() < 0.06 {
                flower(g, at, if post { out } else { DVec3::NEG_Y }, along);
            }
            // a side shoot now and then, less often the deeper it is
            if s.depth < 5 && n >= 1 && g.unit() < (0.24 + 0.2 * full) / (1.0 + s.depth as f64 * 0.35) {
                let swing = g.between(0.5, 1.0) * if g.unit() < 0.5 { -1.0 } else { 1.0 };
                let axis = if post { out } else { DVec3::Y };
                let branch = turned(way, axis, swing).normalize();
                waiting.push(Shoot { at, way: branch, steps: ((s.steps - n) as f64 * g.between(0.45, 0.8)) as usize, depth: s.depth + 1, parent: g.limbs.len() });
            }
        }
        if path.len() < 2 {
            continue;
        }
        let radius = if s.depth == 0 { 0.62 } else { 0.56 };
        let n = path.len();
        tips.push((path[n - 1], (path[n - 1] - path[n - 2]).normalize_or_zero()));
        g.limb(path, vec![radius; n], Some(s.parent.min(g.limbs.len().saturating_sub(1))), s.depth + 1, TRUNK);
    }
    if tree.extras {
        for (at, way) in tips {
            let front = if post { DVec3::new(at.x, at.y, 0.0).normalize_or_zero() } else { DVec3::NEG_Y };
            flower(g, at + way, front, way);
        }
    }
}

/// A small flower two by two and one thick, facing `front`, beside the
/// stem at `at` that runs along `along`, with a heart of another colour.
fn flower(g: &mut Grown, at: DVec3, front: DVec3, along: DVec3) {
    let front = if front == DVec3::ZERO { DVec3::NEG_Y } else { front };
    let side = along.cross(front).normalize_or(across(front));
    let up = front.cross(side).normalize();
    let middle = at + front * 0.9;
    super::succulent::disc(g, middle, side, up, DVec3::new(1.05, 1.05, 0.6), TOP);
    g.blob(middle + front * 0.3, glam::DVec3::splat(0.6), STAR, false);
}
