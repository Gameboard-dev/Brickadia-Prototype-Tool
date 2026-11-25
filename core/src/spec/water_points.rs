//! Moving a landscape's river points and pond points over the ground, and
//! keeping a river joined to the pond it runs into while either moves (the
//! user, 2026-11-24: "'select' a river and pull out its meander or 'bend'
//! like you can with the spline already"). The editor's drag and MCP's
//! `move_pull_point` both move a touch through [`move_touch`], so the two
//! keep a river and its pond joined the same way.
//!
//! A river is a run of control points ([`RIVER`]); a pond is a touch
//! ([`WARPED`]) followed by the points of its outline ([`POND_POINT`]), each
//! on one of sixteen ways out from its middle. A river's end is joined to a
//! pond where its bed reaches into the pond's outline: the end, brought in
//! towards the pond's middle by the river's reach there, is inside it.

use super::*;
use crate::grass::{noise, profile};

/// How far into a pond's outline a joined river's end is kept, in cells,
/// past where its bed would just touch the shore: so that the bed and the
/// pond's water overlap, and no strip of land stands between them.
const JOIN_INTO: f64 = 2.0;

/// The middle of the cell `p` is in: where Randomize keeps its touches.
fn on_cell(p: DVec2) -> DVec2 {
    p.floor() + DVec2::splat(0.5)
}

/// The pond's touch an added point belongs to: itself if it is one, the
/// touch before its run of outline points if it is one of those.
fn pond_of(pulls: &[(DVec3, DVec3)], i: usize) -> Option<usize> {
    if is_pond(pulls[i].1) {
        return Some(i);
    }
    if !is_pond_point(pulls[i].1) {
        return None;
    }
    (0..i).rev().find(|j| !is_pond_point(pulls[*j].1)).filter(|j| is_pond(pulls[*j].1))
}

/// The first and last added point of each river (see [`RIVER`]).
fn river_ends(pulls: &[(DVec3, DVec3)]) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut run: Option<(usize, usize)> = None;
    for (i, (_, by)) in pulls.iter().enumerate() {
        match river_point(*by) {
            Some(first) if !first && run.is_some() => run = run.map(|(start, _)| (start, i)),
            Some(_) => {
                ends.extend(run.into_iter().flat_map(|(start, end)| [start, end]));
                run = Some((i, i));
            }
            None => {}
        }
    }
    ends.extend(run.into_iter().flat_map(|(start, end)| [start, end]));
    ends.dedup();
    ends
}

/// Whether the river point `end` reaches into the water of the pond `pond`
/// on a lawn whose water stands `water` under its level: the point brought
/// towards the pond's middle by its reach, and [`JOIN_INTO`] further, is
/// where the pond's hollow is dug deep enough for water to stand there
/// ([`WET_UNDER`]; its outline is further out than its shore: the hollow
/// falls away to nothing at it, see `crate::grass::profile::pond_distance`).
fn joined(pulls: &[(DVec3, DVec3)], foot: DVec3, water: f64, pond: usize, end: usize) -> bool {
    let (radii, range) = pond_outline(pulls, pond, foot);
    let middle = pulls[pond].0.truncate();
    let at = pulls[end].0.truncate();
    let off = at - middle;
    let into = off.normalize_or_zero() * (off.length() - pulls[end].1.x.max(0.0) - JOIN_INTO).max(0.0);
    let d = profile::pond_distance(middle - foot.truncate(), range, &radii, middle + into - foot.truncate());
    d < range && profile::bell(d, range) * (-pulls[pond].1.z).max(0.0) > water + WET_UNDER
}

/// How far under the lawn's water a pond joined to a river must be dug for
/// water to stand in it: its water is the river's, a cell under the
/// lawn's (`crate::grass::land` lays the river so); the soil's top is
/// [`crate::grass::SOIL_OVER`] over the ground, rounded to a whole cell; and
/// water stands where the soil's top is a cell under it at least. It was a
/// cell and a half, the lawn's own water and no soil: a river's end dragged
/// out of its pond (216 by 144, seed 3) brought the shore out to where the
/// hollow was 4.4 to 6 cells deep, and two blocks of dry ground were left
/// between the pond and the river.
const WET_UNDER: f64 = 1.0 + crate::grass::SOIL_OVER + 0.5;

/// Move added point `i` of a landscape to `to` over the ground (from where
/// its points are measured), as dragging its dot does:
///
/// - a river's point goes there, and the river bends through it;
/// - a pond's point goes out or in along its own way from the pond's
///   middle, as far as `to` is along it, so that the outline stays a ring
///   round the middle; a pond's touch moves the pond, its outline with it;
/// - any other touch goes there.
///
/// And a river's end that ran into a pond before still does after: where
/// the end itself was moved out of it, the pond's shore that way comes out
/// to meet it; where the pond moved or its shore came in, the end comes
/// with it, or in along its way to the middle until it reaches the water.
/// Every place on the middle of its cell, as Randomize keeps them.
pub fn move_touch(spec: &mut Spec, i: usize, to: DVec2) {
    let Some(&(from, by)) = spec.pulls.get(i) else { return };
    let foot = spec.snapped().points.first().copied().unwrap_or(DVec3::ZERO);
    let water = spec.grass.water as f64;
    let before = spec.pulls.clone();
    let ends = river_ends(&before);
    let ponds: Vec<usize> = (0..before.len()).filter(|j| is_pond(before[*j].1)).collect();
    // (which river ends ran into which pond, before the move)
    let joins: Vec<(usize, usize)> = ends.iter().flat_map(|end| ponds.iter().filter(|pond| joined(&before, foot, water, **pond, *end)).map(move |pond| (*end, *pond))).collect();
    let to = on_cell(to);
    let pulls = &mut spec.pulls;
    if is_pond(by) {
        let by_how_much = to - from.truncate();
        let count = pulls[i + 1..].iter().take_while(|(_, by)| is_pond_point(*by)).count();
        for (at, _) in &mut pulls[i..=i + count] {
            *at = (at.truncate() + by_how_much).extend(at.z);
        }
        // (a river's end that ran into it goes with it)
        for (end, _) in joins.iter().filter(|(_, pond)| *pond == i) {
            let at = &mut pulls[*end].0;
            *at = (at.truncate() + by_how_much).extend(at.z);
        }
    } else if let Some(pond) = is_pond_point(by).then(|| pond_of(pulls, i)).flatten() {
        let way = DVec2::from(noise::WAYS[(i - pond - 1) % POND_POINTS]);
        let middle = pulls[pond].0.truncate();
        pulls[i].0 = on_cell(middle + way * (to - middle).dot(way).max(2.0)).extend(from.z);
    } else {
        pulls[i].0 = to.extend(from.z);
    }
    for &(end, pond) in &joins {
        if joined(pulls, foot, water, pond, end) {
            continue;
        }
        let middle = pulls[pond].0.truncate();
        if end == i {
            // (the end moved out: the pond's shore the way it went comes out to it, the points either side a little, as a bay reaching to the river)
            let off = pulls[end].0.truncate() - middle;
            let reach = ((off.length() - pulls[end].1.x.max(0.0) - JOIN_INTO) / 0.6).max(2.0);
            let k = (0..POND_POINTS).max_by(|a, b| DVec2::from(noise::WAYS[*a]).dot(off).total_cmp(&DVec2::from(noise::WAYS[*b]).dot(off))).unwrap_or(0);
            let count = pulls[pond + 1..].iter().take_while(|(_, by)| is_pond_point(*by)).count();
            if count < POND_POINTS {
                continue;
            }
            // (Its outline out to where the water would reach it, the water's shore being some three fifths of the way out to the outline; and further
            // each time until it does: the end is up to a sixteenth of a turn off the point's way, and the shore between two points dips under them.)
            for more in 0..12 {
                let reach = reach * (1.0 + 0.15 * more as f64);
                for (step, share) in [(0, 1.0), (1, 0.8), (POND_POINTS - 1, 0.8)] {
                    let n = (k + step) % POND_POINTS;
                    let way = DVec2::from(noise::WAYS[n]);
                    let point = &mut pulls[pond + 1 + n].0;
                    if (point.truncate() - middle).dot(way) < reach * share {
                        *point = on_cell(middle + way * reach * share).extend(point.z);
                    }
                }
                if joined(pulls, foot, water, pond, end) {
                    break;
                }
            }
        } else {
            // (the shore came in, or the pond went away from it: the end in along its way to the pond's middle, as far out as it can be and still reach the water)
            let was = pulls[end].0;
            let (mut inside, mut outside) = (0.0, 1.0);
            for _ in 0..12 {
                let t = 0.5 * (inside + outside);
                pulls[end].0 = middle.lerp(was.truncate(), t).extend(was.z);
                if joined(pulls, foot, water, pond, end) { inside = t } else { outside = t }
            }
            // (a cell and a half further in, so that putting it on its cell keeps it in)
            let inside = (inside - 1.5 / was.truncate().distance(middle).max(1.0)).max(0.0);
            pulls[end].0 = on_cell(middle.lerp(was.truncate(), inside)).extend(was.z);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grass::land;

    /// A Randomized landscape 216 by 144 of `seed`, as a spec.
    fn landscape(seed: u64) -> Spec {
        let corners = [(-108.0, -72.0), (108.0, -72.0), (108.0, 72.0), (-108.0, 72.0)];
        let lawn = land::settings(&Spec { form: Form::Landscape, points: corners.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), closed: true, protrude: true, radius: 4.0, ..Spec::default() });
        Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped()
    }

    /// The cells under water, as the build lays them.
    fn wet(spec: &Spec) -> std::collections::HashSet<(i32, i32)> {
        let ground = lawn_ground(spec).unwrap();
        let (lo, hi) = ground.cells();
        (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| ground.at(x, y).is_some_and(|p| p.covered && p.water.is_some())).collect()
    }

    /// The main river's first point and the pond it runs from.
    fn head_and_pool(spec: &Spec) -> (usize, usize) {
        let foot = spec.points[0];
        let head = spec.pulls.iter().position(|(_, by)| river_point(*by) == Some(true)).expect("no river");
        let pool = (0..spec.pulls.len()).find(|p| is_pond(spec.pulls[*p].1) && joined(&spec.pulls, foot, spec.grass.water as f64, *p, head)).expect("the river runs from no pond");
        (head, pool)
    }

    /// Randomize keeps a pond as its touch and the sixteen points of its
    /// shore, each on its own way from the middle; dragging one out moves
    /// the shore out there, and the water with it, and a drag along the
    /// shore moves it only along its way.
    #[test]
    fn a_ponds_shore_is_kept_as_points_and_a_dragged_point_moves_it() {
        let spec = landscape(1);
        let ponds: Vec<usize> = (0..spec.pulls.len()).filter(|p| is_pond(spec.pulls[*p].1)).collect();
        assert!(!ponds.is_empty(), "no pond");
        for p in &ponds {
            let points = spec.pulls[p + 1..].iter().take_while(|(_, by)| is_pond_point(*by)).count();
            assert_eq!(points, POND_POINTS, "a pond of {points} points");
        }
        let (pond, k) = (ponds[0], 4);
        let (middle, way) = (spec.pulls[pond].0.truncate(), DVec2::from(noise::WAYS[k]));
        let was = (spec.pulls[pond + 1 + k].0.truncate() - middle).dot(way);
        let mut moved = spec.clone();
        // (pulled out 14 cells, and 9 to the side, which it does not go)
        move_touch(&mut moved, pond + 1 + k, middle + way * (was + 14.0) + way.perp() * 9.0);
        let now = moved.pulls[pond + 1 + k].0.truncate() - middle;
        assert!((now.dot(way) - was - 14.0).abs() <= 1.0 && now.perp_dot(way).abs() <= 1.0, "the point is at {now} from the middle, its way {way}, {was} out before");
        let (before, after) = (wet(&spec), wet(&moved));
        let new = after.difference(&before).count();
        assert!(new > 40, "pulling a pond's shore out 14 cells wet {new} cells");
        // (and out that way: the new water on the side of the middle it was pulled to; the plates the water is laid in move a little elsewhere)
        let out = after.difference(&before).filter(|(x, y)| (DVec2::new(*x as f64 + 0.5, *y as f64 + 0.5) - middle).dot(way) > 0.0).count();
        assert!(out * 10 >= new * 8, "{out} of {new} new wet cells out the way it was pulled");
    }

    /// A river that runs into a pond still does while either is dragged:
    /// its end dragged out of the pond, the pond's shore comes out to it;
    /// the pond's shore dragged in past it, or the pond moved, the end
    /// comes with it. And on the ground, its water and the pond's are one,
    /// with no land between.
    #[test]
    fn a_river_stays_joined_to_its_pond_while_either_is_dragged() {
        for seed in 1..=3u64 {
            let spec = landscape(seed);
            let foot = spec.points[0];
            let (head, pool) = head_and_pool(&spec);
            let middle = spec.pulls[pool].0.truncate();
            let out = (spec.pulls[head].0.truncate() - middle).normalize();
            // the river's end dragged 8 cells out of the pond and 10 to the side (and not out to the bank at the lawn's edge, where no water stands: the pool is by it)
            let mut a = spec.clone();
            move_touch(&mut a, head, spec.pulls[head].0.truncate() + out * 8.0 + out.perp() * 10.0);
            assert!(joined(&a.pulls, foot, a.grass.water as f64, pool, head), "seed {seed}: the river's end dragged out left the pond");
            assert!(a.pulls[head].0.truncate().distance(spec.pulls[head].0.truncate()) > 10.0, "seed {seed}: the end did not move");
            // (and on the ground the water from the pond's middle out to the river's end is as whole as it was before the drag, to the end as it
            // was: the plates lay a block as water where more than half its cells hold water, and by the pool a few blocks of the river's head may be
            // dry in Randomize's own landscape, seed 1)
            let pieces = 40;
            let along = |spec: &Spec| { let (water, end) = (wet(spec), spec.pulls[head].0.truncate()); (0..=pieces).filter(|n| { let p = middle.lerp(end, *n as f64 / pieces as f64); water.contains(&(p.x.floor() as i32, p.y.floor() as i32)) }).count() };
            let (was, now) = (along(&spec), along(&a));
            assert!(now + 4 >= was, "seed {seed}: {now} of {} places from the pond's middle to the river's end under water, where before the drag {was}", pieces + 1);
            // the pond's shore that way dragged in to 3 cells from its middle
            let k = (0..POND_POINTS).max_by(|x, y| DVec2::from(noise::WAYS[*x]).dot(out).total_cmp(&DVec2::from(noise::WAYS[*y]).dot(out))).unwrap();
            let mut b = spec.clone();
            move_touch(&mut b, pool + 1 + k, middle + DVec2::from(noise::WAYS[k]) * 3.0);
            assert!(joined(&b.pulls, foot, b.grass.water as f64, pool, head), "seed {seed}: the shore dragged in left the river");
            // the pond moved
            let mut c = spec.clone();
            move_touch(&mut c, pool, middle + DVec2::new(15.0, -10.0));
            assert_eq!(c.pulls[head].0.truncate() - spec.pulls[head].0.truncate(), DVec2::new(15.0, -10.0), "seed {seed}: the river's end did not go with the pond");
            assert!(joined(&c.pulls, foot, c.grass.water as f64, pool, head), "seed {seed}: the pond moved left the river");
            // (and a river's point not at its end bends it alone: the pond is as it was)
            let mut d = spec.clone();
            if let Some(inner) = (head + 1..spec.pulls.len()).take_while(|i| river_point(spec.pulls[*i].1) == Some(false)).nth(1) {
                move_touch(&mut d, inner, spec.pulls[inner].0.truncate() + out.perp() * 10.0);
                assert!(d.pulls[pool..pool + 1 + POND_POINTS] == spec.pulls[pool..pool + 1 + POND_POINTS] && d.pulls[head] == spec.pulls[head], "seed {seed}");
            }
        }
    }
}
