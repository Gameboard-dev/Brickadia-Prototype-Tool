//! Where the view's floor is drawn: under the forms in the workspace, at
//! the lowest that any of them holds it down to, less the gap the panel
//! asks for ("Floor below form").
//!
//! A form holds the floor down to its lowest brick, and a Landscape to its
//! own ground: the level its heights are measured from, which its sloped
//! edge comes down to (`brickloft_core::spec::lawn_floor`). The user,
//! 2026-11-18: "the edges of the Landscape are not flush with the lowest
//! 'ground' level. It is still hovering in midair." A pond is dug below
//! that level, so the bed of the deepest pond was the lawn's lowest brick,
//! and the floor was drawn there with the lawn's edge hanging above it.
//! The level is the same with the edge's slope off, where raised ground
//! ends in a wall: the floor is then at the foot of the wall.
//!
//! A pond's water stands below that level too (3 under the lawn, as it
//! comes), and the floor is drawn opaque, so a floor whole at the lawn's
//! ground covered every pond in the low ground with grey. The floor is
//! therefore left open over every brick that goes below it ([`mesh`]):
//! there the lawn is its own ground. A ray from above reaches what is
//! under the floor only through such a hole, past the lawn's own surface,
//! which comes down to the floor at the outline and has no tear in it
//! (`grass`'s soil reaches down to meet the soil beside it). Drawn
//! whole and not writing depth was the other way, and was not taken: from
//! outside the outline the undersides of a pond's banks would then show
//! through the floor.
//!
//! Kept apart from the frame loop in `lib.rs` so that it can be tested.

use crate::state::{Bounds, LEVEL};
use brickloft_core::shapes::CellBrick;
use brickloft_core::spec::{lawn_floor, Spec};
use std::collections::HashMap;
use three_d::{vec3, CpuMesh, Positions};

/// How far the floor reaches from the origin each way, in cells: the
/// half side of the square it always was (three-d's square, scaled 600).
pub const REACH: i32 = 600;

/// A form as the floor sees it: its settings, where it stands in units,
/// the box of its bricks in cells, and the bricks.
pub type Placed<'a> = (&'a Spec, [i32; 3], Option<Bounds>, &'a [CellBrick]);

/// How low the form `spec`, standing at `place`, holds the floor, in
/// units (two to a cell): its lowest brick, or a lawn's own ground. `None`
/// for a form with no bricks, which holds the floor nowhere. A lawn's
/// ground holds it only once the lawn has bricks, as any other form's
/// lowest brick does, so that a lawn too large to build leaves the floor
/// where the forms that were built put it.
pub fn held_by(spec: &Spec, place: [i32; 3], bounds: Option<Bounds>) -> Option<i32> {
    let (low, _) = bounds?;
    Some(2 * lawn_floor(spec).unwrap_or(low[2]) + place[2])
}

/// The height the floor is drawn at, in cells, before the gap: the lowest
/// that any form holds it to, or 0 with no bricks anywhere. A plant on a
/// lawn stands on the lawn's ground and does not take the floor lower,
/// unless something of it is lower still.
pub fn level(forms: &[Placed]) -> f32 {
    forms.iter().filter_map(|(spec, place, bounds, _)| held_by(spec, *place, *bounds)).min().unwrap_or(0) as f32 / 2.0
}

/// Where an arch's legs reach, in cells up from the world's 0, for a
/// form `spec` standing at `place` whose lowest brick is `low` (in the
/// form's own cells): its legs' ground, where its legs are built and
/// reach it; `None` for any other form.
fn on_legs(spec: &Spec, place: [i32; 3], low: i32) -> Option<f64> {
    let legs = spec.legs.filter(|_| matches!(spec.form, brickloft_core::spec::Form::Arch(_)) && brickloft_core::spec::legs_refused(spec).is_none())?;
    let ground = legs.ground.round();
    (low as f64 == ground).then(|| ground + place[2] as f64 / 2.0)
}

/// The height the floor is drawn at, in cells: under the lowest that any
/// form holds it to by `gap` (the panel's "Floor below form"), or at
/// `-gap` with no bricks anywhere; and at the foot of an arch's legs where
/// they are lower still. The legs reach the floor the view draws (the
/// user, 2026-11-18), so the floor is not then drawn a gap below them,
/// which would leave them standing on nothing.
pub fn drawn(forms: &[Placed], gap: f64) -> f32 {
    let at = |(spec, place, bounds, _): &Placed| {
        let (low, _) = (*bounds)?;
        Some(on_legs(spec, *place, low[2]).unwrap_or_else(|| held_by(spec, *place, *bounds).unwrap_or(0) as f64 / 2.0 - gap))
    };
    forms.iter().filter_map(at).fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.min(b)))).unwrap_or(-gap) as f32
}

/// The ground an arch's legs stand on, in cells up from the world's 0:
/// the floor the view draws under the other forms (`forms`, which the
/// caller gives without the arch), less the gap, counting no form that
/// itself stands on legs, or the world's 0 where there is none.
///
/// Not under every form: the arch's own lowest brick would hold the floor
/// at its feet, and its legs would have no length. Nor under other arches
/// on legs, each of which would then hold the floor where the other's legs
/// end. The world's 0 where nothing else is there: an arch raised above
/// it, alone, then has legs to 0, and raising it lengthens them, as the
/// plan has it (architecture.md §2.2).
pub fn legs_ground(forms: &[Placed], gap: f64) -> f64 {
    let free: Vec<i32> = forms.iter().filter(|(spec, ..)| spec.legs.is_none() || !matches!(spec.form, brickloft_core::spec::Form::Arch(_))).filter_map(|(spec, place, bounds, _)| held_by(spec, *place, *bounds)).collect();
    free.iter().min().map_or(0.0, |low| *low as f64 / 2.0 - gap)
}

/// The floor, drawn at `at` cells up: a level square [`REACH`] cells to
/// each side of the origin, facing up, at height 0 to be moved there, with
/// a hole over every brick of `forms` that goes below `at`.
///
/// The holes are worked out in units, two to a cell, since a form may
/// stand an odd unit off the cells. The floor outside the box of the holes
/// is four rectangles, and inside it each row's runs of floor, a run
/// joined to the one under it where the two are as wide: two triangles to
/// a rectangle, a few thousand for a lawn with ponds, made again only when
/// the bricks are. A form on a grid at an angle is drawn turned, and its
/// bricks make no hole: none goes below the floor, which is under each
/// form's lowest brick as its grid has it.
pub fn mesh(forms: &[Placed], at: f32) -> CpuMesh {
    let far = 2 * REACH;
    // (a brick whose foot is below the floor by less than this is on it: the floor is drawn a fiftieth of a cell under where it is)
    let under = |foot: i32| (foot as f32) < 2.0 * at - 0.01;
    let mut holes: Vec<[i32; 4]> = Vec::new();
    for (spec, place, bounds, bricks) in forms {
        if spec.grid != LEVEL || !bounds.is_some_and(|(low, _)| under(2 * low[2] + place[2])) {
            continue;
        }
        for b in bricks.iter().filter(|b| under(2 * b.min[2] + place[2])) {
            let (x, y) = (2 * b.min[0] + place[0], 2 * b.min[1] + place[1]);
            holes.push([x, y, x + 2 * b.ext[0], y + 2 * b.ext[1]].map(|u| u.clamp(-far, far)));
        }
    }
    let mut floor: Vec<[i32; 4]> = Vec::new();
    let lo = holes.iter().fold([far, far], |lo, h| [lo[0].min(h[0]), lo[1].min(h[1])]);
    let hi = holes.iter().fold([-far, -far], |hi, h| [hi[0].max(h[2]), hi[1].max(h[3])]);
    if lo[0] >= hi[0] || lo[1] >= hi[1] {
        floor.push([-far, -far, far, far]);
    } else {
        floor.extend([[-far, -far, far, lo[1]], [-far, hi[1], far, far], [-far, lo[1], lo[0], hi[1]], [hi[0], lo[1], far, hi[1]]]);
        let n = [(hi[0] - lo[0]) as usize, (hi[1] - lo[1]) as usize];
        let mut open = vec![false; n[0] * n[1]];
        for h in &holes {
            for y in h[1]..h[3] {
                let row = (y - lo[1]) as usize * n[0];
                open[row + (h[0] - lo[0]) as usize..row + (h[2] - lo[0]) as usize].fill(true);
            }
        }
        // the rectangles the row under this one ended, by where each starts and ends along x
        let mut growing: HashMap<(i32, i32), usize> = HashMap::new();
        for j in 0..n[1] {
            let (y, row) = (lo[1] + j as i32, &open[j * n[0]..(j + 1) * n[0]]);
            let mut grown = HashMap::new();
            let mut i = 0;
            while i < n[0] {
                if row[i] {
                    i += 1;
                    continue;
                }
                let start = i;
                while i < n[0] && !row[i] {
                    i += 1;
                }
                let span = (lo[0] + start as i32, lo[0] + i as i32);
                let k = match growing.get(&span) {
                    Some(&k) => k,
                    None => {
                        floor.push([span.0, y, span.1, y]);
                        floor.len() - 1
                    }
                };
                floor[k][3] = y + 1;
                grown.insert(span, k);
            }
            growing = grown;
        }
    }
    let corner = |x: i32, y: i32| vec3(x as f32 / 2.0, y as f32 / 2.0, 0.0);
    let positions = floor.iter().flat_map(|r| [corner(r[0], r[1]), corner(r[2], r[1]), corner(r[2], r[3]), corner(r[0], r[1]), corner(r[2], r[3]), corner(r[0], r[3])]).collect::<Vec<_>>();
    let normals = Some(vec![vec3(0.0, 0.0, 1.0); positions.len()]);
    CpuMesh { positions: Positions::F32(positions), normals, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickloft_core::spec::{build, Built, Form};
    use brickloft_core::DVec3;

    /// A lawn 80 by 60 with its points at `z`, as the editor sets one down, and a hollow 12 deep dug in its middle: a pond, its bed below the lawn's ground.
    fn lawn_with_pond(z: f64, edge: bool) -> Spec {
        let corners = [(-40.0, -30.0), (40.0, -30.0), (40.0, 30.0), (-40.0, 30.0)];
        let mut spec = Spec { form: Form::Landscape, points: corners.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, z)).collect(), radius: 4.0, rise: Some(4.0), closed: true, protrude: true, stretch: DVec3::ONE, pulls: vec![(DVec3::new(0.5, 0.5, z), DVec3::new(22.0, 0.0, -12.0))], ..Spec::default() };
        spec.grass.edge = edge;
        spec
    }

    /// The box of a form's bricks, as the editor keeps it (`state::bounds_of`).
    fn bounds(built: &Built) -> Option<Bounds> {
        let lo = |k: usize| built.bricks.iter().map(|b| b.min[k]).min().unwrap();
        let hi = |k: usize| built.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap();
        (!built.bricks.is_empty()).then(|| ([0, 1, 2].map(lo), [0, 1, 2].map(hi)))
    }

    /// A built form standing at `place`, as the floor is given it.
    fn placed<'a>(spec: &'a Spec, built: &'a Built, place: [i32; 3]) -> Placed<'a> {
        (spec, place, bounds(built), &built.bricks)
    }

    #[test]
    fn under_a_lawn_with_a_pond_the_floor_is_the_lawns_ground_and_not_the_ponds_bed() {
        for (z, edge, place) in [(0.5, true, [0, 0, 0]), (0.5, false, [0, 0, 0]), (7.5, true, [3, -5, 9])] {
            let lawn = lawn_with_pond(z, edge);
            let built = build(&lawn).unwrap();
            // the pond's bed is the lowest brick, well under the ground
            let (ground, bed) = (z.floor() as i32, bounds(&built).unwrap().0[2]);
            assert!(bed <= ground - 9, "z {z}, edge {edge}: the pond's bed is at {bed}, the ground at {ground}");
            assert_eq!(level(&[placed(&lawn, &built, place)]), ground as f32 + place[2] as f32 / 2.0, "z {z}, edge {edge}, standing at {place:?}");
        }
    }

    /// With the edge sloped, the soil at the lawn's outline comes down to
    /// the floor exactly: the lowest brick of every column at the outline
    /// stands on it, and none goes under it.
    #[test]
    fn the_soil_at_a_sloped_outline_meets_the_floor() {
        // (and a hill 10 high on the east side, cut by the outline: the slope brings it down to the floor there)
        let mut lawn = lawn_with_pond(0.5, true);
        lawn.pulls.push((DVec3::new(40.5, 0.5, 0.5), DVec3::new(20.0, 0.0, 10.0)));
        let built = build(&lawn).unwrap();
        let floor = level(&[placed(&lawn, &built, [0, 0, 0])]) as i32;
        // the cells at the outline: those the lawn covers with one beside them that it does not
        let ground = brickloft_core::spec::lawn_ground(&lawn).unwrap();
        let covered = |x: i32, y: i32| ground.at(x, y).is_some_and(|p| p.covered);
        let (lo, hi) = ground.cells();
        let outline: Vec<(i32, i32)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| covered(x, y) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| !covered(x + dx, y + dy))).collect();
        assert!(outline.len() > 250, "only {} cells at the outline", outline.len());
        for (x, y) in outline {
            let lowest = built.bricks.iter().filter(|b| b.min[0] <= x && x < b.min[0] + b.ext[0] && b.min[1] <= y && y < b.min[1] + b.ext[1]).map(|b| b.min[2]).min();
            assert_eq!(lowest, Some(floor), "the soil at the outline, at ({x}, {y})");
        }
    }

    #[test]
    fn any_other_form_holds_the_floor_at_its_lowest_brick_and_the_lowest_form_wins() {
        let cube = Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 6.5)], radius: 3.0, ..Spec::default() };
        let built = build(&cube).unwrap();
        let low = bounds(&built).unwrap().0[2];
        assert_eq!(level(&[placed(&cube, &built, [0, 0, 0])]), low as f32);
        // an odd unit up is half a cell
        assert_eq!(level(&[placed(&cube, &built, [0, 0, 1])]), low as f32 + 0.5);
        // a form with no bricks holds it nowhere, and with none at all it is at 0
        assert_eq!(level(&[placed(&cube, &built, [0, 0, 0]), (&cube, [0, 0, -40], None, &[])]), low as f32);
        assert_eq!(level(&[]), 0.0);
        // a cube on a lawn's ground does not take the floor below the lawn's ground; a cube sunk under it does
        let lawn = lawn_with_pond(0.5, true);
        let lawn_built = build(&lawn).unwrap();
        assert_eq!(level(&[placed(&lawn, &lawn_built, [0, 0, 0]), placed(&cube, &built, [0, 0, 0])]), 0.0);
        assert_eq!(level(&[placed(&lawn, &lawn_built, [0, 0, 0]), placed(&cube, &built, [0, 0, -40])]), low as f32 - 20.0);
    }

    /// The rectangles of a floor's mesh, in cells: each is two triangles, the first's first and third corners its low and high ones.
    fn rectangles(mesh: &CpuMesh) -> Vec<[f32; 4]> {
        let Positions::F32(corners) = &mesh.positions else { panic!("not in f32") };
        corners.chunks_exact(6).map(|t| [t[0].x, t[0].y, t[2].x, t[2].y]).collect()
    }

    /// Whether the floor is under the point (x, y), and not a hole.
    fn floored(rects: &[[f32; 4]], x: f32, y: f32) -> bool {
        rects.iter().any(|r| r[0] <= x && x < r[2] && r[1] <= y && y < r[3])
    }

    /// The floor is open over the pond, whose bricks go below it, and
    /// nowhere else: it is the whole square less exactly the cells with a
    /// brick under the floor, each rectangle facing up, with no two
    /// overlapping and none outside the square.
    #[test]
    fn the_floor_is_open_over_the_bricks_below_it_and_nowhere_else() {
        let lawn = lawn_with_pond(0.5, true);
        let built = build(&lawn).unwrap();
        for place in [[0, 0, 0], [1, -3, 0]] {
            let forms = [placed(&lawn, &built, place)];
            let at = level(&forms);
            let mesh = mesh(&forms, at);
            let rects = rectangles(&mesh);
            // the cells with a brick under the floor, by their low corners in units of the world
            let mut open = std::collections::HashSet::new();
            for b in built.bricks.iter().filter(|b| 2 * b.min[2] + place[2] < 2 * at as i32) {
                for (x, y) in (b.min[0]..b.min[0] + b.ext[0]).flat_map(|x| (b.min[1]..b.min[1] + b.ext[1]).map(move |y| (x, y))) {
                    open.insert((2 * x + place[0], 2 * y + place[1]));
                }
            }
            assert!(open.len() > 300, "{place:?}: only {} cells open", open.len());
            for &(x, y) in &open {
                // (the middle of each of the cell's four units)
                for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    assert!(!floored(&rects, x as f32 / 2.0 + dx, y as f32 / 2.0 + dy), "{place:?}: floor over a brick below it at ({x}, {y})");
                }
            }
            assert!(rects.iter().all(|r| r[0] < r[2] && r[1] < r[3] && r[0] >= -REACH as f32 && r[1] >= -REACH as f32 && r[2] <= REACH as f32 && r[3] <= REACH as f32), "{place:?}: a rectangle empty or outside the square");
            // (no overlap and no other hole: the area is the square's less the cells left open)
            let area: f64 = rects.iter().map(|r| ((r[2] - r[0]) * (r[3] - r[1])) as f64).sum();
            assert_eq!(area, (2 * REACH) as f64 * (2 * REACH) as f64 - open.len() as f64, "{place:?}");
            // the outline, the lawn's flat ground and far off are floored; the pond's middle is not
            let (x, y) = (place[0] as f32 / 2.0, place[1] as f32 / 2.0);
            assert!(floored(&rects, x - 43.5, y) && floored(&rects, x - 30.0, y + 20.0) && floored(&rects, 500.0, -500.0) && !floored(&rects, x + 0.5, y + 0.5), "{place:?}");
            assert!(rects.len() < 400, "{place:?}: {} rectangles", rects.len());
            // and every triangle faces up, as the floor is drawn from above only
            let Positions::F32(corners) = &mesh.positions else { unreachable!() };
            for t in corners.chunks_exact(3) {
                assert!((t[1] - t[0]).cross(t[2] - t[0]).z > 0.0, "{place:?}: a triangle facing down");
            }
        }
        // lowered by the gap past the pond's bed, the floor is whole: two triangles
        let forms = [placed(&lawn, &built, [0, 0, 0])];
        assert_eq!(mesh(&forms, level(&forms) - 20.0).positions.len(), 6);
        // and with no form below it, as with a cube alone
        let cube = Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 6.5)], radius: 3.0, ..Spec::default() };
        let cubed = build(&cube).unwrap();
        let forms = [placed(&cube, &cubed, [0, 0, 0])];
        assert_eq!(mesh(&forms, level(&forms)).positions.len(), 6);
    }

    /// An arch's legs reach the floor drawn under the other forms, and the
    /// floor is then drawn at their foot with no gap under it; with no
    /// other form they reach the world's 0; another arch on legs does not
    /// hold the floor for it.
    #[test]
    fn an_arch_on_legs_stands_on_the_drawn_floor() {
        use brickloft_core::curves::ArchType;
        use brickloft_core::spec::{Form, Legs};
        let cube = Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, -9.5)], radius: 5.5, fill: true, ..Spec::default() };
        let cubed = build(&cube).unwrap();
        let gap = 3.0;
        let ground = legs_ground(&[placed(&cube, &cubed, [0, 0, 0])], gap);
        assert_eq!(ground, -15.0 - gap);
        assert_eq!(legs_ground(&[], gap), 0.0);
        let arch = Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-9.5, 40.5, 20.5), DVec3::new(10.5, 40.5, 20.5)], thick: 4.0, depth: 4, grain: 1, legs: Some(Legs { ground, ..Legs::default() }), ..Spec::default() };
        let arched = build(&arch).unwrap();
        assert_eq!(arched.bricks.iter().map(|b| b.min[2]).min(), Some(ground as i32));
        let forms = [placed(&cube, &cubed, [0, 0, 0]), placed(&arch, &arched, [0, 0, 0])];
        assert_eq!(drawn(&forms, gap), ground as f32, "the floor is not at the legs' foot");
        // (another arch on legs is not counted)
        assert_eq!(legs_ground(&[placed(&arch, &arched, [0, 0, 0])], gap), 0.0);
    }
}
