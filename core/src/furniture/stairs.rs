//! The staircase (docs/plan/victorian-mansion.md 7.4; the user,
//! 2026-11-18): a stair straight, dog-leg (two flights side by side with
//! a half landing), L-shaped (two flights at a right angle with a quarter
//! landing), or spiral, with balusters, a hand rail and newel posts if
//! ticked.
//!
//! The spiral is the straight stair twisted round a central post: the
//! same treads, risers and rail, each tread a wedge from the post to the
//! rail, and the turn from one tread to the next set by the tread's depth
//! on the walking line, two thirds of the way out from the post, where the
//! rule of riser and tread is kept (Kerr, 1865: a riser of 7 inches to a
//! tread of 11). So the spiral's turn follows from its rise and its riser,
//! as the user asked: the box gives its width and its rise, and it turns
//! as far as that many treads take it.
//!
//! The box sets the run and the rise of a straight stair. It holds the
//! stair and its rail: with balusters, the stair climbs the box's height
//! less the rail's height over its top step ([`rise`]), so that nothing is
//! outside it.
//!
//! The riser is 2 cells unless set (the **Riser** setting, 1 to 6). The
//! highest step a player climbs without jumping has not been measured in
//! the game (the plan's question 38); the player is 25 cells tall and about
//! 2 is the step such a figure takes, which is the guess here. Kerr's riser
//! at figure scale would be 3.
//!
//! Every part is drawn as cells (`cells`), and the central post and the
//! newels are the game's poles where a pole fits.

use super::cells::{angle_of, Cells, Square};
use super::parts::Room;
use super::settings::picked;
use super::{shared, FABRIC, PANEL, WOOD};
use crate::pattern::Numbers;
use std::f64::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shape {
    Straight,
    DogLeg,
    L,
    Spiral,
}

pub(super) fn shape(f: &super::Furniture) -> Shape {
    [Shape::Straight, Shape::DogLeg, Shape::L, Shape::Spiral][picked(f.choice, 4, f.seed, 0x57A1_25CA_5E00_D1E5)]
}

/// The riser asked for, or 2 (see the module's comment).
pub(super) fn riser(f: &super::Furniture) -> i32 {
    if f.count > 0 { f.count } else { 2 }
}

/// How high the hand rail stands over a tread, in cells, to its top: half
/// a figure's height (a rail is 0.9 m to a person's 1.75 m, and a figure is
/// 25 cells).
pub(super) const RAIL: i32 = 12;

/// How far the stair climbs in a box `tall` cells high: all of it, or with
/// balusters all but the rail's height over the top step, where there is
/// room for both.
pub(super) fn rise(f: &super::Furniture, tall: i32) -> i32 {
    if railed(f, tall) { tall - RAIL } else { tall }
}

/// Whether it has balusters and a rail: if ticked, and the box is tall enough to climb as high as the rail stands.
fn railed(f: &super::Furniture, tall: i32) -> bool {
    f.extra && tall >= 2 * RAIL
}

/// A tread's depth for a riser, by Kerr's 7 to 11 (victorian-mansion.md 1.7).
fn going(riser: i32) -> f64 {
    (riser as f64 * 11.0 / 7.0).round().max(2.0)
}

/// What a staircase's seed picks: a carpet runner up the middle (where it
/// is ten cells wide or more), riser boards or open risers, and round
/// newels (the game's poles) or square posts with a cap.
#[derive(Clone, Copy)]
struct Look {
    runner: bool,
    risers: bool,
    round: bool,
}

impl Look {
    fn of(seed: u64) -> Look {
        let mut n = Numbers(seed ^ 0x57A1_25CA_5E00_D1E6);
        Look { runner: n.unit() < 0.5, risers: n.unit() < 0.7, round: n.unit() < 0.6 }
    }
}

/// What a straight flight is drawn with: which way it runs, and where.
#[derive(Clone, Copy)]
struct Flight {
    /// the axis it climbs along, and which way along it (1 or -1)
    along: usize,
    way: i32,
    /// where it starts along that axis: the first cell of its first step
    start: i32,
    /// the cells across it, on the other axis
    across: (i32, i32),
}

impl Flight {
    /// The cell `u` along the flight from its start and at `v` across.
    fn cell(&self, u: i32, v: i32, z: i32) -> [i32; 3] {
        let mut p = [0, 0, z];
        p[self.along] = self.start + self.way * u;
        p[1 - self.along] = v;
        p
    }
}

/// Draws a flight's steps: for each, how deep it is along the flight and
/// the height of its tread's top. A tread is a riser and a cell thick, so
/// that each meets the next face to face and the flight is one piece; a
/// riser board stands under each tread's nose; a string runs up each side
/// of a flight four cells wide or more. With `rails`, balusters and a
/// stepped hand rail along the sides it says (low v, high v).
fn flight(c: &mut Cells, f: &Flight, steps: &[(i32, i32)], riser: i32, floor: i32, rails: [bool; 2], look: Look) {
    let runner = look.runner && f.across.1 - f.across.0 >= 10;
    let (v0, v1) = f.across;
    let strings = v1 - v0 >= 4;
    let thick = riser + 1;
    let mut u = 0;
    for (n, &(deep, top)) in steps.iter().enumerate() {
        let below = if n == 0 { floor } else { steps[n - 1].1 };
        for du in 0..deep {
            for v in v0..v1 {
                // the strings at the sides, deeper than the treads
                let side = strings && (v == v0 || v == v1 - 1);
                let low = if side { (top - thick - 2 * riser).max(floor) } else { (top - thick).max(floor) };
                // a carpet runner down the middle half, where the seed lays one
                let carpet = runner && !side && 4 * (v - v0) >= v1 - v0 && 4 * (v1 - v) > v1 - v0;
                for z in low..top {
                    c.put(f.cell(u + du, v, z), if carpet && z == top - 1 { FABRIC } else { WOOD });
                }
                // the riser board under the tread's nose, down to the tread below
                if du == 0 && !side && look.risers {
                    for z in below..top - thick {
                        c.put(f.cell(u, v, z), PANEL);
                    }
                }
            }
        }
        // a baluster at the middle of each tread on a railed side, and the rail over the tread
        for (k, v) in [v0, v1 - 1].into_iter().enumerate() {
            if !rails[k] {
                continue;
            }
            for z in top..top + RAIL - thick {
                c.put(f.cell(u + deep / 2, v, z), PANEL);
            }
            for du in 0..deep {
                for z in top + RAIL - thick..top + RAIL {
                    c.put(f.cell(u + du, v, z), WOOD);
                }
            }
        }
        u += deep;
    }
}

/// A newel post at the cells `lo..hi` of the plan, from the floor to
/// `top`: a pole where one fits and the seed has round newels, and else a
/// square post with a cap a cell wider round its top.
fn newel(c: &mut Cells, lo: [i32; 2], hi: [i32; 2], z: (i32, i32), longest: i32, round: bool) {
    let (lo, hi) = ([lo[0], lo[1], z.0], [hi[0], hi[1], z.1]);
    if round && hi[0] - lo[0] == hi[1] - lo[1] && hi[0] - lo[0] <= longest {
        c.pole(lo, hi, 2, WOOD);
    } else {
        c.fill(lo, hi, WOOD);
        if z.1 - z.0 >= 4 {
            c.fill([lo[0] - 1, lo[1] - 1, hi[2] - 1], [hi[0] + 1, hi[1] + 1, hi[2]], PANEL);
        }
    }
}

/// The heights of `n` risers climbing `rise` from `from`, as near equal as whole cells allow: where each tread's top is.
fn tops(from: i32, rise: i32, n: i32) -> Vec<i32> {
    let mut at = from;
    shared(rise, n, false).into_iter().map(|r| { at += r; at }).collect()
}

pub(super) fn staircase(r: &mut Room) {
    let ((w, d, h), lo, hi) = (r.size(), r.lo, r.hi);
    let riser = riser(&r.f).min(h).max(1);
    let shape = shape(&r.f);
    let railed = railed(&r.f, h);
    let climb = rise(&r.f, h);
    let n = ((climb as f64 / riser as f64).round() as i32).max(1);
    let look = Look::of(r.f.seed);
    let longest = r.lay.longest;
    let mut c = Cells::new(lo, hi);
    let newel_w = if w >= 8 { 2 } else { 1 };
    match shape {
        Shape::Straight => {
            let f = Flight { along: 1, way: 1, start: lo[1], across: (lo[0], hi[0]) };
            if railed {
                for x in [lo[0], hi[0] - newel_w] {
                    newel(&mut c, [x, lo[1]], [x + newel_w, lo[1] + newel_w], (lo[2], lo[2] + RAIL + riser + 1), longest, look.round);
                    newel(&mut c, [x, hi[1] - newel_w], [x + newel_w, hi[1]], (lo[2], hi[2]), longest, look.round);
                }
            }
            let steps: Vec<(i32, i32)> = shared(d, n, false).into_iter().zip(tops(lo[2], climb, n)).collect();
            flight(&mut c, &f, &steps, riser, lo[2], [railed; 2], look);
        }
        Shape::DogLeg | Shape::L => {
            // two flights of half the width (the L's of half the shorter side), the landing between them square
            let wide = if shape == Shape::DogLeg { (w / 2).max(1) } else { (w.min(d) / 2).max(1) };
            let landing = wide.min(d - 1).max(1);
            let (run1, run2) = if shape == Shape::DogLeg { (d - landing, d - landing) } else { (d - landing, w - wide) };
            // the risers shared between the two flights by their runs, the landing being the first flight's last tread
            let n1 = ((n as f64 * (run1 + 1) as f64 / (run1 + run2 + 2) as f64).round() as i32).clamp(1, (n - 1).max(1));
            let n2 = (n - n1).max(0);
            let all = tops(lo[2], climb, n);
            let first = Flight { along: 1, way: 1, start: lo[1], across: (lo[0], lo[0] + wide) };
            let mut steps: Vec<(i32, i32)> = shared(run1, (n1 - 1).max(1), false).into_iter().zip(all.iter().copied()).take((n1 - 1).max(0) as usize).collect();
            let level = all[(n1 - 1) as usize];
            steps.push((landing.min(d - steps.iter().map(|s| s.0).sum::<i32>()), level));
            if railed {
                newel(&mut c, [lo[0], lo[1]], [lo[0] + newel_w, lo[1] + newel_w], (lo[2], lo[2] + RAIL + riser + 1), longest, look.round);
                newel(&mut c, [lo[0] + wide - newel_w, lo[1]], [lo[0] + wide, lo[1] + newel_w], (lo[2], lo[2] + RAIL + riser + 1), longest, look.round);
                // a newel at the landing's inner corner, from the floor to the rail over it
                newel(&mut c, [lo[0] + wide - newel_w, hi[1] - landing - newel_w], [lo[0] + wide, hi[1] - landing], (lo[2], (level + RAIL).min(hi[2])), longest, look.round);
            }
            flight(&mut c, &first, &steps, riser, lo[2], [railed, railed && shape == Shape::L], look);
            // the dog-leg's landing goes on across the second flight's half
            if shape == Shape::DogLeg {
                c.fill([lo[0] + wide, hi[1] - landing, (level - riser - 1).max(lo[2])], [hi[0], hi[1], level], WOOD);
            }
            let rest: Vec<i32> = all[n1 as usize..].to_vec();
            let second = if shape == Shape::DogLeg {
                Flight { along: 1, way: -1, start: hi[1] - landing - 1, across: (lo[0] + wide, hi[0]) }
            } else {
                Flight { along: 0, way: 1, start: lo[0] + wide, across: (hi[1] - landing, hi[1]) }
            };
            if n2 > 0 {
                let steps: Vec<(i32, i32)> = shared(run2, n2, false).into_iter().zip(rest).collect();
                // (the dog-leg's second flight railed on its outer side only: its inner side is the first flight's rail)
                let rails = if shape == Shape::DogLeg { [false, railed] } else { [railed, railed] };
                flight(&mut c, &second, &steps, riser, lo[2], rails, look);
            }
            if railed {
                // the landing's rail along its outer edges
                let (x0, x1) = (lo[0], if shape == Shape::DogLeg { hi[0] } else { lo[0] + wide });
                for x in x0..x1 {
                    for z in level..level + RAIL {
                        c.put([x, hi[1] - 1, z], if z >= level + RAIL - riser - 1 || (x - x0) % 3 == 1 { WOOD } else { continue });
                    }
                }
                for y in hi[1] - landing..hi[1] {
                    for z in level..level + RAIL {
                        c.put([lo[0], y, z], if z >= level + RAIL - riser - 1 || (y - hi[1]) % 3 == 1 { WOOD } else { continue });
                    }
                }
            }
        }
        Shape::Spiral => spiral(&mut c, r, riser, climb, n, railed, longest),
    }
    c.lay(r);
}

/// The spiral: treads as wedges round a central post in the largest
/// square of the plan, each turned from the last by its depth on the
/// walking line.
fn spiral(c: &mut Cells, r: &Room, riser: i32, climb: i32, n: i32, railed: bool, longest: i32) {
    let (lo, hi) = (r.lo, r.hi);
    let sq = Square::of(lo, hi);
    let radius = sq.s as f64 / 2.0;
    // the post: an eighth of the width, odd or even as the square is so that it stands in its middle
    let mut post = (sq.s / 8).max(1);
    if post % 2 != sq.s % 2 {
        post += 1;
    }
    let post = post.min(sq.s);
    let at = (sq.s - post) / 2;
    let (p0, p1) = ([sq.x0 + at, sq.y0 + at], [sq.x0 + at + post, sq.y0 + at + post]);
    // (the central post always a pole where one fits: the user, 2026-11-18)
    newel(c, p0, p1, (lo[2], hi[2]), longest, true);
    let inner = post as f64 / 2.0;
    let walking = inner + (radius - inner) * 2.0 / 3.0;
    let turn = going(riser) / walking.max(0.5);
    let thick = riser + 1;
    let (mx, my) = sq.middle();
    // every cell of the ring between the post and the rim, with its angle, worked out once
    let mut ring: Vec<([i32; 2], f64, f64)> = Vec::new();
    for j in 0..sq.s {
        for i in 0..sq.s {
            let (u, v) = (sq.x0 as f64 + i as f64 + 0.5 - mx, sq.y0 as f64 + j as f64 + 0.5 - my);
            let cell = [sq.x0 + i, sq.y0 + j];
            let in_post = (p0[0]..p1[0]).contains(&cell[0]) && (p0[1]..p1[1]).contains(&cell[1]);
            let out = (u * u + v * v).sqrt();
            if !in_post && out < radius {
                ring.push((cell, angle_of(u, v), out));
            }
        }
    }
    let tops = tops(lo[2], climb, n);
    for (k, top) in tops.iter().enumerate() {
        let start = (k as f64 * turn).rem_euclid(TAU);
        let mine = |a: f64| turn >= TAU || (a - start).rem_euclid(TAU) < turn;
        for (cell, _, _) in ring.iter().filter(|(_, a, _)| mine(*a)) {
            for z in (top - thick).max(lo[2])..*top {
                c.put([cell[0], cell[1], z], if z == top - 1 { WOOD } else { PANEL });
            }
        }
        if railed {
            // a baluster at the rim in the middle of the tread, and the rail over the tread's rim
            let middle = (start + turn.min(TAU) / 2.0).rem_euclid(TAU);
            let rim: Vec<&([i32; 2], f64, f64)> = ring.iter().filter(|(_, a, out)| mine(*a) && *out >= radius - 1.0).collect();
            if let Some((cell, _, _)) = rim.iter().min_by(|a, b| ((a.1 - middle).rem_euclid(TAU).min((middle - a.1).rem_euclid(TAU))).total_cmp(&(b.1 - middle).rem_euclid(TAU).min((middle - b.1).rem_euclid(TAU)))) {
                for z in *top..top + RAIL - thick {
                    c.put([cell[0], cell[1], z], PANEL);
                }
            }
            for (cell, _, _) in rim {
                for z in top + RAIL - thick..top + RAIL {
                    c.put([cell[0], cell[1], z], WOOD);
                }
            }
        }
    }
}
