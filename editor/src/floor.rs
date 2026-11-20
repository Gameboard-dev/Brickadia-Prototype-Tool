//! Where the view's floor is drawn: under the forms in the workspace, at
//! the lowest brick of any of them, less the gap the panel asks for
//! ("Floor below form").
//!
//! A Landscape is no exception since 2026-11-19. Its lowest brick was the
//! bed of its deepest pond, below the level its edge sloped down to, and
//! the floor was drawn at that level with a hole over every brick below it
//! (the user, 2026-11-18: "the edges of the Landscape are not flush with
//! the lowest 'ground' level"). In the game a build rests on its lowest
//! brick, so the edge still hung above the ground there (the user,
//! 2026-11-19). The edge now comes down to the deepest bed itself
//! (`brickloft_core::grass`, `deepest`), the lawn's lowest brick is the
//! foot of its edge, and the floor drawn there is what the game puts it on.
//! No brick of any form is then below the floor, and it is one square.
//!
//! Kept apart from the frame loop in `lib.rs` so that it can be tested.

use crate::state::Bounds;
use brickloft_core::spec::Spec;
use three_d::{vec3, CpuMesh, Positions};

/// How far the floor reaches from the origin each way, in cells: the
/// half side of the square it always was (three-d's square, scaled 600).
pub const REACH: i32 = 600;

/// A form as the floor sees it: its settings, where it stands in units,
/// and the box of its bricks in cells.
pub type Placed<'a> = (&'a Spec, [i32; 3], Option<Bounds>);

/// How low the form `spec`, standing at `place`, holds the floor, in
/// units (two to a cell): its lowest brick. `None` for a form with no
/// bricks, which holds the floor nowhere, so that a lawn too large to
/// build leaves the floor where the forms that were built put it.
pub fn held_by(_spec: &Spec, place: [i32; 3], bounds: Option<Bounds>) -> Option<i32> {
    let (low, _) = bounds?;
    Some(2 * low[2] + place[2])
}

/// The height the floor is drawn at, in cells, before the gap: the lowest
/// that any form holds it to, or 0 with no bricks anywhere.
pub fn level(forms: &[Placed]) -> f32 {
    forms.iter().filter_map(|(spec, place, bounds)| held_by(spec, *place, *bounds)).min().unwrap_or(0) as f32 / 2.0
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
    let at = |(spec, place, bounds): &Placed| {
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
    let free: Vec<i32> = forms.iter().filter(|(spec, ..)| spec.legs.is_none() || !matches!(spec.form, brickloft_core::spec::Form::Arch(_))).filter_map(|(spec, place, bounds)| held_by(spec, *place, *bounds)).collect();
    free.iter().min().map_or(0.0, |low| *low as f64 / 2.0 - gap)
}

/// The floor: a level square [`REACH`] cells to each side of the origin,
/// facing up, at height 0 to be moved to where [`drawn`] puts it.
///
/// (It had a hole over every brick below it, for a lawn's ponds, while
/// the floor was drawn at a lawn's level and not under its lowest brick;
/// see the module's comment.)
pub fn mesh() -> CpuMesh {
    let far = REACH as f32;
    let corner = |x: f32, y: f32| vec3(x, y, 0.0);
    let positions = vec![corner(-far, -far), corner(far, -far), corner(far, far), corner(-far, -far), corner(far, far), corner(-far, far)];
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
        // (square, its outline the cells counted below: a rounded edge has fewer)
        spec.grass.curvy = 0;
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
        (spec, place, bounds(built))
    }

    /// Under a lawn with a pond dug 12 deep the floor is at the lawn's
    /// lowest brick, which is the foot of its edge: well under the lawn's
    /// own level, as the pond's bed is, with the edge sloped and not and
    /// standing an odd unit off. (It was at the lawn's level, with the
    /// edge hanging above the game's ground by the pond's depth.)
    #[test]
    fn under_a_lawn_with_a_pond_the_floor_is_the_foot_of_its_edge() {
        for (z, edge, place) in [(0.5, true, [0, 0, 0]), (0.5, false, [0, 0, 0]), (7.5, true, [3, -5, 9])] {
            let lawn = lawn_with_pond(z, edge);
            let built = build(&lawn).unwrap();
            let foot = brickloft_core::spec::lawn_ground(&lawn).unwrap().foot().unwrap();
            let (ground, lowest) = (z.floor() as i32, bounds(&built).unwrap().0[2]);
            assert!(lowest == foot && foot <= ground - 11, "z {z}, edge {edge}: the lowest brick at {lowest}, the edge's foot at {foot}, the lawn's level {ground}");
            assert_eq!(level(&[placed(&lawn, &built, place)]), foot as f32 + place[2] as f32 / 2.0, "z {z}, edge {edge}, standing at {place:?}");
        }
    }

    /// The soil at the lawn's outline comes down to the floor exactly, with
    /// the edge sloped (its skirt's foot) and not (a wall): the lowest brick
    /// of every column at the outline stands on it, and no brick of the lawn
    /// goes under it.
    #[test]
    fn the_soil_at_the_outline_meets_the_floor() {
        for edge in [true, false] {
            // (and a hill 10 high on the east side, cut by the outline)
            let mut lawn = lawn_with_pond(0.5, edge);
            lawn.pulls.push((DVec3::new(40.5, 0.5, 0.5), DVec3::new(20.0, 0.0, 10.0)));
            let built = build(&lawn).unwrap();
            let floor = level(&[placed(&lawn, &built, [0, 0, 0])]) as i32;
            // the cells at the outline: those the lawn covers with one beside them that it does not
            let ground = brickloft_core::spec::lawn_ground(&lawn).unwrap();
            let covered = |x: i32, y: i32| ground.at(x, y).is_some_and(|p| p.covered);
            let (lo, hi) = ground.cells();
            let outline: Vec<(i32, i32)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| covered(x, y) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| !covered(x + dx, y + dy))).collect();
            assert!(outline.len() > 250, "edge {edge}: only {} cells at the outline", outline.len());
            for (x, y) in outline {
                let lowest = built.bricks.iter().filter(|b| b.min[0] <= x && x < b.min[0] + b.ext[0] && b.min[1] <= y && y < b.min[1] + b.ext[1]).map(|b| b.min[2]).min();
                assert_eq!(lowest, Some(floor), "edge {edge}: the soil at the outline, at ({x}, {y})");
            }
            assert!(built.bricks.iter().all(|b| b.min[2] >= floor), "edge {edge}: a brick under the floor");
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
        assert_eq!(level(&[placed(&cube, &built, [0, 0, 0]), (&cube, [0, 0, -40], None)]), low as f32);
        assert_eq!(level(&[]), 0.0);
        // a cube on a lawn does not take the floor below the lawn's lowest brick; a cube sunk under it does
        let lawn = lawn_with_pond(0.5, true);
        let lawn_built = build(&lawn).unwrap();
        let foot = bounds(&lawn_built).unwrap().0[2];
        assert_eq!(level(&[placed(&lawn, &lawn_built, [0, 0, 0]), placed(&cube, &built, [0, 0, 0])]), foot as f32);
        assert_eq!(level(&[placed(&lawn, &lawn_built, [0, 0, 0]), placed(&cube, &built, [0, 0, -80])]), low as f32 - 40.0);
    }

    /// The floor is one square, facing up, [`REACH`] to each side.
    #[test]
    fn the_floor_is_one_square_facing_up() {
        let mesh = mesh();
        let Positions::F32(corners) = &mesh.positions else { panic!("not in f32") };
        assert_eq!(corners.len(), 6);
        assert!(corners.iter().all(|c| c.x.abs() == REACH as f32 && c.y.abs() == REACH as f32 && c.z == 0.0));
        for t in corners.chunks_exact(3) {
            assert!((t[1] - t[0]).cross(t[2] - t[0]).z > 0.0, "a triangle facing down");
        }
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
