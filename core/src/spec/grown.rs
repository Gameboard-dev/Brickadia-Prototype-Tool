//! The Plant's and the Landscape's models from a spec: a plant's line,
//! the touches of the brush, the lawn and its ground, a landscape's area
//! (moved out of `spec.rs` by concern, 2026-11-20).

use super::*;

/// Where a hedge, a stand of reeds or a patch of grass lies (see
/// [`crate::tree::Lay`]), from its foot, and the same line in space for
/// drawing and for points to take hold of.
///
/// With two points or more the line is the smooth curve through them, as
/// a spline's is, closed if the form is. Grass's added points are the
/// touches of a brush on its ground (see [`crate::tree::Sculpt`]) and
/// leave its line alone: each is where it touched, and in place of how far
/// it was pulled, its range, whether it flattens (anything but 0), and its
/// amount. (A hedge or reeds were once bent further by points added to
/// their line. Added points were removed from every form but a lawn's
/// ground, because they gave bad results everywhere else.)
///
/// With one point it is straight along x, `stretch.x` times its radius
/// (half its thickness) each way: what a hedge was before it had a line, and what
/// MCP still asks for by giving a hedge or reeds one point. A length tied
/// to the thickness lengthens a hedge as it is widened: a hedge 240 long
/// made 160 thick was 1,600 long and three quarters of a million bricks,
/// each change of the slider back took seconds, and past a point the build
/// was refused and the giant stood. So a line has a length of its own,
/// which the thickness does not touch.
///
/// Public for the lawn measurements in core/examples/measure_core, which lay a
/// lawn from nothing (`grass::Model::fresh`) as the tests do.
pub fn tree_lay(spec: &Spec, foot: DVec3) -> Result<(crate::tree::Lay, Vec<DVec3>), BuildError> {
    use crate::tree::{Kind, Lay, Tree};
    let level = |p: DVec3| DVec3::new(p.x, p.y, foot.z);
    let grass = spec.form == Form::Landscape;
    if !grass && !Tree::lies_along(spec.tree.kind) {
        // (a cherry's `closed`, which a tree has no other use for, is whether its fallen petals lie under it)
        return Ok((Lay { closed: spec.tree.kind == Kind::Cherry && spec.closed, ..Lay::default() }, Vec::new()));
    }
    let path: Vec<DVec3> = if spec.points.len() < 2 {
        let long = spec.radius * spec.stretch.x.clamp(1.0, MAX_SPAN);
        vec![foot - DVec3::X * long, foot + DVec3::X * long]
    } else {
        let through: Vec<DVec3> = spec.points.iter().map(|p| level(*p)).collect();
        let closed = spec.closed && through.len() > 2;
        // (`protrude`, which a plant has no other use for: straight from point to point, with a corner at each)
        if spec.protrude { through } else { catmull_rom(&through, closed)? }
    };
    let closed = spec.closed && spec.points.len() > 2;
    // (a lawn's ground and water are its own settings'; a hedge or reeds have none)
    let lay = if grass {
        let lawn = spec.grass.clamped();
        // (how far across its dots reach, for an edge that wobbles more on a larger landscape: the user, 2026-11-22, Curviness stronger on bigger landscapes)
        let span = spec.points.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let span = (span.1 - span.0).max(DVec3::ZERO);
        // (the smooth curve the dots pull towards, which Curviness rounds a landscape's outline to, see `rounded`; its straight outline is `path`)
        let curve: Vec<DVec3> = if spec.protrude && spec.closed && spec.points.len() > 2 && lawn.curvy > 0 { rounded(&spec.points.iter().map(|p| level(*p) - foot).collect::<Vec<_>>()) } else { Vec::new() };
        Lay { run: path.iter().map(|p| *p - foot).collect(), closed, sharp: spec.protrude && spec.points.len() >= 2, water: (lawn.water > 0).then(|| -(lawn.water as f64)), reeds: lawn.reeds as f64 / 10.0, levels: if lawn.raised { 2 } else { 1 }, cliffs: lawn.cliffs as u8, edge: lawn.edge.then(|| lawn.slope as f64 / 100.0), mounds: grass_touches(spec, foot), rough: lawn.rough as f64 / 100.0, stream: crate::grass::stream_wide(&lawn), island: lawn.island.then(|| [lawn.protrude as f64 / 100.0, lawn.separation as f64 / 100.0, lawn.tips as f64]), curve, curvy: if spec.protrude { (lawn.curvy as f64 / 30.0).min(1.0) } else { 0.0 }, wobble: ((lawn.curvy as f64 - 30.0) / 70.0).max(0.0) * crate::grass::WOBBLE * crate::grass::grown_by(span.x * span.y), depth: Some(lawn.depth as f64), terrain: terrain_of(spec, foot) }
    } else {
        Lay { run: path.iter().map(|p| *p - foot).collect(), closed, sharp: spec.protrude && spec.points.len() >= 2, ..Lay::default() }
    };
    Ok((lay, path))
}

/// What a touch of a brush on grass has in the middle number of its
/// added point: this if it flattens, [`SHARP`] more if its edge is sharp
/// (see [`crate::tree::Sculpt`]). A touch saved before there were sharp
/// edges has this or 0, and is what it was.
pub const FLATTENS: f64 = 16.0;
/// See [`FLATTENS`].
pub const SHARP: f64 = 32.0;
/// What an added point says of a stroke of the Foliage Brush's Grass, in
/// the same place: tufts as thick as its amount says over its range, and no
/// change to the ground (see [`crate::tree::Sculpt::tufts`]). Over
/// [`FLATTENS`] and [`SHARP`] together, so no touch before it reads as one.
pub const TUFTS: f64 = 64.0;
/// What an added point says of a landscape's terrain (see
/// [`crate::grass::terrain`]): this and the terrain's seed, a whole number
/// under [`TERRAIN_SEEDS`], in its middle number; where the landscape's
/// middle was, its breadth in place of a range and its height in place of
/// an amount. Over [`TUFTS`], so no touch before it reads as one. A touch
/// and not a setting, so that the terrain moves with the lawn, grows with
/// Area Size and is undone as a touch is; and every touch after it works
/// on it.
pub const TERRAIN: f64 = 128.0;
/// How many seeds a terrain touch may have: few enough that its middle
/// number is a whole number a save writes exactly.
pub const TERRAIN_SEEDS: u32 = 1 << 20;

/// What an added point of a landscape says of a touch whose outline is
/// bent by noise (Randomize's ponds, see
/// `crate::grass::profile::pond_distance`): this more than a round
/// touch's middle number ([`FLATTENS`], [`SHARP`] or 0). Over every
/// [`TERRAIN`] seed, so no touch before it reads as one, and a whole number
/// a save writes exactly; and a multiple of [`SHARP`] and [`FLATTENS`], so
/// that what is left over says what it does as a round touch's does.
pub const WARPED: f64 = (1u32 << 21) as f64;

/// What an added point of a landscape says of one of a river's control
/// points (see `crate::grass::river`): this, and 1 more for the first point
/// of a river; where the point is, how far the river reaches to each side
/// there in place of a range, and the height its bed is brought to there in
/// place of an amount. A river is its points in the order they were added,
/// a spline through them as the Spline form's is, and the build lays its
/// bed along that, so that moving a point bends the river (the user,
/// 2026-11-24: "'select' a river and pull out its meander or 'bend' like
/// you can with the spline already"). Over every [`WARPED`] touch.
pub const RIVER: f64 = (1u32 << 22) as f64;

/// What an added point of a landscape says of a point of a pond's outline:
/// the [`POND_POINTS`] after a pond's touch ([`WARPED`]) are where its
/// shore is, each the way from the pond's middle one of
/// `crate::grass::noise::WAYS` goes, in order; how far along that way it is
/// is the shore's distance there (see `crate::grass::profile::pond_distance`).
/// Its range and amount are not read. So a pond's shore is dragged out or
/// in by its dots as a river is bent by its points (the user, 2026-11-24).
/// A pond's touch with none after it has the outline the noise gives it.
pub const POND_POINT: f64 = (1u32 << 23) as f64;

/// How many points a pond's outline is kept as (see [`POND_POINT`]): one
/// for each of the sixteen ways round its middle.
pub const POND_POINTS: usize = 16;

/// Whether an added point of a landscape is its terrain (see [`TERRAIN`]).
pub fn is_terrain(by: DVec3) -> bool {
    by.y >= TERRAIN && by.y < WARPED
}

/// Whether an added point of a landscape is a river's control point (see
/// [`RIVER`]), and whether it is the first of its river.
pub fn river_point(by: DVec3) -> Option<bool> {
    (RIVER..POND_POINT).contains(&by.y).then_some(by.y > RIVER)
}

/// Whether an added point of a landscape is a point of a pond's outline
/// (see [`POND_POINT`]).
pub fn is_pond_point(by: DVec3) -> bool {
    by.y >= POND_POINT
}

/// Whether an added point of a landscape is a pond's touch, whose outline
/// is bent (see [`WARPED`]).
pub fn is_pond(by: DVec3) -> bool {
    (WARPED..RIVER).contains(&by.y)
}

/// Whether an added point is a touch of a kind the brush does not make, a
/// river's point, a pond's touch or a point of its outline (see [`RIVER`],
/// [`WARPED`], [`POND_POINT`]): what the panel may change of it is its
/// range and its amount, and not its kind; and it is dragged over the
/// ground, not up and down.
pub fn is_shaped(by: DVec3) -> bool {
    by.y >= WARPED
}

/// What a touch's middle number says it does, with [`WARPED`] taken off.
fn as_round(by: DVec3) -> f64 {
    if is_pond(by) { by.y - WARPED } else { by.y }
}

/// Whether an added point of a landscape is a stroke of the Foliage
/// Brush's Grass (see [`TUFTS`]).
pub fn is_tufts(by: DVec3) -> bool {
    !is_terrain(by) && by.y < RIVER && as_round(by) >= TUFTS
}

/// Whether an added point of a landscape is a touch with a sharp edge (see
/// [`SHARP`]).
pub fn is_sharp(by: DVec3) -> bool {
    !is_terrain(by) && by.y < RIVER && (SHARP..TUFTS).contains(&as_round(by))
}

/// The terrain a landscape's added points lay its ground on, from its foot:
/// the first terrain touch's, if it has one (see [`TERRAIN`]).
pub fn terrain_of(spec: &Spec, foot: DVec3) -> Option<crate::grass::Terrain> {
    spec.pulls.iter().find(|(_, by)| is_terrain(*by)).map(|(at, by)| crate::grass::Terrain { at: (*at - foot).truncate(), breadth: by.x.max(1.0), height: by.z, seed: (by.y - TERRAIN).clamp(0.0, (TERRAIN_SEEDS - 1) as f64) as u32 })
}

/// The outline of the pond whose touch is added point `i` of `pulls`:
/// how far its shore is from its middle each of the sixteen ways round
/// (`crate::grass::noise::WAYS`), as the [`POND_POINT`]s after it say, and
/// as the noise gives it the ways none does (see
/// `crate::grass::profile::pond_radii`); and the range the touch reaches,
/// its own or more, so that its shore is inside it however far out a
/// point has been dragged. `foot` is the lawn's, which the noise is read
/// from as the build reads it.
pub fn pond_outline(pulls: &[(DVec3, DVec3)], i: usize, foot: DVec3) -> ([f32; POND_POINTS], f64) {
    let (at, by) = pulls[i];
    let middle = (at - foot).truncate();
    let mut radii = crate::grass::profile::pond_radii(middle, by.x);
    let mut range = by.x;
    for (k, (point, _)) in pulls[i + 1..].iter().take_while(|(_, by)| is_pond_point(*by)).take(POND_POINTS).enumerate() {
        let r = ((*point - at).truncate().dot(DVec2::from(crate::grass::noise::WAYS[k]))).max(1.0);
        radii[k] = r as f32;
        range = range.max(r / crate::grass::profile::FULL);
    }
    (radii, range)
}

/// The touches on a patch of grass's ground, as its added points have them:
/// a river's points (see [`RIVER`]) as the touches that lay its bed along
/// the spline through them (`crate::grass::river::bed`), where they are,
/// and a pond's touch with the outline its points give it (see
/// [`pond_outline`]).
pub(super) fn grass_touches(spec: &Spec, foot: DVec3) -> Vec<crate::tree::Sculpt> {
    let mut touches = Vec::with_capacity(spec.pulls.len());
    let mut river: Vec<(DVec2, f64, f64)> = Vec::new();
    for (i, (at, by)) in spec.pulls.iter().enumerate().filter(|(_, (_, by))| !is_terrain(*by) && !is_pond_point(*by)) {
        match river_point(*by) {
            Some(first) => {
                if first && !river.is_empty() {
                    touches.extend(crate::grass::river::bed(&std::mem::take(&mut river)));
                }
                river.push(((*at - foot).truncate(), by.x, by.z));
            }
            None => {
                touches.extend(crate::grass::river::bed(&std::mem::take(&mut river)));
                // (anything from 32 up is sharp, and of what is left anything but 0 flattens, as anything but 0 always did; the terrain is no touch of the brush, see `terrain_of`)
                let kind = as_round(*by);
                let range = if by.x > 0.0 { by.x } else { spec.pull_reach };
                let (outline, range) = if is_pond(*by) { let (radii, reach) = pond_outline(&spec.pulls, i, foot); (Some(radii), reach.max(range)) } else { (None, range) };
                touches.push(crate::tree::Sculpt { at: *at - foot, range, flatten: kind < TUFTS && kind % SHARP != 0.0, sharp: is_sharp(*by), amount: by.z, tufts: is_tufts(*by), outline });
            }
        }
    }
    touches.extend(crate::grass::river::bed(&river));
    touches
}

/// The plant a spec describes, as the solid its bricks were fitted to:
/// for whoever needs to know which part of it a brick is (see
/// `tree::Model::shade`). `None` for a spec that is no plant. A plant
/// too large for single microbricks is built in larger bricks, which are
/// not where this solid is: whoever has its bricks looks at `Built::grain`.
pub fn plant(spec: &Spec) -> Option<std::sync::Arc<crate::tree::Model>> {
    let spec = spec.snapped();
    // (nor a plant in a pot, which is laid out as furniture is: see `solid_as_made`)
    if spec.form != Form::Tree || spec.tree.kind.plant().category == crate::tree::Category::Potted {
        return None;
    }
    let foot = *spec.points.first()?;
    let (lay, _) = tree_lay(&spec, foot).ok()?;
    let height = spec.rise.unwrap_or(crate::tree::Tree::usual_size(spec.tree.kind).0);
    Some(std::sync::Arc::new(crate::tree::Model::laid(&spec.tree, foot, height, spec.radius, &lay)))
}

/// The lawn a spec describes, as it was laid out: its bricks, which part
/// each is, and the ground under them (see [`crate::grass`]). `None` for
/// a spec that is no patch of grass.
///
/// As [`plant`] is for the other plants, and for the same askers: what a
/// brick of a lawn is made of in the game's file goes by its part.
pub fn lawn(spec: &Spec) -> Option<std::sync::Arc<crate::grass::Model>> {
    if spec.form != Form::Landscape {
        return None;
    }
    let spec = spec.snapped();
    let foot = *spec.points.first()?;
    let (lay, _) = tree_lay(&spec, foot).ok()?;
    let height = spec.rise.unwrap_or(crate::grass::USUAL_SIZE.0);
    Some(crate::grass::Model::new(&spec.grass, foot, height, spec.radius, &lay, spec.max_ext, Threads::available()))
}

/// The ground of the lawn a spec describes, as its last build left it
/// (see [`crate::grass::Model::kept_ground`]): `None` if it is not kept,
/// or is no patch of grass. Asked of a lawn just built, it is that build's
/// ground, which [`lawn`] lays the whole lawn out again for where the lawn
/// is too large to keep whole.
pub fn kept_lawn_ground(spec: &Spec) -> Option<std::sync::Arc<crate::grass::Ground>> {
    if spec.form != Form::Landscape {
        return None;
    }
    let spec = spec.snapped();
    let foot = *spec.points.first()?;
    let (lay, _) = tree_lay(&spec, foot).ok()?;
    crate::grass::Model::kept_ground(&spec.grass, foot, spec.radius, &lay)
}

/// The ground under the lawn a spec describes, without its bricks: how
/// high each cell of it is, how it slopes, and where water stands and
/// runs (see [`crate::grass::Ground`]). `None` for a spec that is no
/// patch of grass. A millisecond or two, where the bricks are several.
pub fn lawn_ground(spec: &Spec) -> Option<crate::grass::Ground> {
    try_lawn_ground(spec).ok()
}

/// [`lawn_ground`], with why there is none: a lawn over
/// [`Spec::most_cells`] is [`BuildError::TooLarge`], as its build is, so
/// that Randomize can say so and not that the lawn is too small (the
/// user's 8-times landscape, 2026-11-20).
pub fn try_lawn_ground(spec: &Spec) -> Result<crate::grass::Ground, BuildError> {
    if spec.form != Form::Landscape {
        return Err("only a Landscape has ground".into());
    }
    let spec = spec.snapped();
    let foot = *spec.points.first().ok_or(BuildError::NeedsPoints { needs: 1, has: 0 })?;
    let (lay, _) = tree_lay(&spec, foot)?;
    // (held to the room its build is: the ground keeps a cell for every
    // cell it covers, and the reach a lawn may ask for (`MAX_SPAN`) is a
    // ground of billions of them, which Randomize asked for before any
    // build could refuse it)
    lawn_room(&lay, spec.rise.unwrap_or(crate::grass::USUAL_SIZE.0), spec.radius, spec.most_cells)?;
    Ok(crate::grass::Ground::new(&spec.grass.clamped(), foot, spec.radius, &lay, Threads::available()))
}

/// The smooth closed curve a landscape's dots pull towards: the uniform
/// cubic B-spline of the outline, eight places to a side. It rounds each
/// corner off inside the outline, and passes near the dots without going
/// through them, which is what rounding a corner is; the Catmull-Rom curve
/// the spline form uses passes through every dot and bulges out between
/// them, keeping every corner and adding to it.
/// <https://en.wikipedia.org/wiki/B-spline#Cubic_B-Splines>
pub(super) fn rounded(dots: &[DVec3]) -> Vec<DVec3> {
    let n = dots.len();
    (0..n)
        .flat_map(|i| {
            let [a, b, c, d] = [dots[(i + n - 1) % n], dots[i], dots[(i + 1) % n], dots[(i + 2) % n]];
            (0..8).map(move |k| {
                let t = k as f64 / 8.0;
                let (t2, t3) = (t * t, t * t * t);
                (a * (1.0 - t).powi(3) + b * (3.0 * t3 - 6.0 * t2 + 4.0) + c * (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) + d * t3) / 6.0
            })
        })
        .collect()
}

/// A Landscape spec as an area inside its dots, as every landscape is
/// since 2026-11-19 (the user: "a landscape is always an area, never a
/// strip along a line"): one saved before, a strip reaching `radius` to
/// each side of a line or an outline reaching `radius` past its dots, has
/// dots round the area it covered, and no reach (see
/// `crate::grass::legacy_outline`), as has one whose outline was the
/// smooth curve through its dots (`protrude` false), which Curviness does
/// not draw. Its touches are where they were, so its ground is the ground
/// it had. Any other spec is left as it is, as is one of a single point:
/// no save had one, and it is a place to lay a new lawn round (the editor's
/// `lay_lawn`), which made an area here would be a speck the size of a
/// form's usual reach. (MCP's add_form reads its settings through
/// [`crate::report::parse_spec`] before it lays the lawn.)
pub fn landscape_area(spec: &mut Spec) {
    if spec.form != Form::Landscape || spec.points.len() < 2 {
        return;
    }
    if spec.closed && spec.points.len() > 2 && spec.radius <= 0.0 && spec.protrude {
        return;
    }
    let foot = spec.points[0];
    let Ok((lay, _)) = tree_lay(spec, foot) else { return };
    let outline = crate::grass::legacy_outline(&lay.run, lay.closed, spec.radius.max(0.0), foot);
    if outline.len() >= 3 {
        (spec.points, spec.radius, spec.closed, spec.protrude, spec.grass.curvy) = (outline, 0.0, true, true, 0);
    }
}

/// How high the ground of a patch of grass is at a place, over the floor
/// it lies on: for whoever flattens it to the height it has somewhere.
pub fn grass_ground(spec: &Spec, at: DVec3) -> f64 {
    let Some(foot) = spec.points.first().copied() else { return 0.0 };
    // (on its terrain, if it has one: read from the grid the ground is made from, see `grass::terrain_height`)
    let start = match terrain_of(spec, foot) {
        Some(_) => tree_lay(spec, foot).map_or(0.0, |(lay, _)| crate::grass::terrain_height(&spec.grass, &lay, spec.radius, at - foot)),
        None => 0.0,
    };
    crate::tree::ground_on(start, &grass_touches(spec, foot), at - foot)
}

/// Whether a lawn along `lay`, its blades `height` long and reaching
/// `spread` to each side of its line, is within the cells a build may
/// have: refused as too large if not.
///
/// A lawn is laid out and not fitted, so nothing holds a cell of its box:
/// what it holds is its ground, a few tables of one number a cell of its
/// area, and its bricks. It is counted, as a tree is before it is grown,
/// as a box half as long and half as wide as its line, as tall as its
/// blades and a little more.
///
/// A floating island's underside is counted by what it is laid in, and
/// not by the box it hangs in. It hangs at most `D` (its share of the
/// narrower width) under the lawn, and is laid as rock in level beds
/// three cells thick, a piece to a cell of each bed, joined in each bed
/// into rows, the tone changing only from one square of 16 cells to the
/// next (`blades::Rule::underside`, `pattern::joined`): at most a brick
/// to a row of a square in each bed, $`D/48`$ a cell, and a piece or two
/// a cell where a column's first bed and its soil start at its own height.
/// It is counted at $`D/16`$ cells of height, three times that. Counted
/// by its box it was `D` cells of height, which refused the user's island
/// stretched to 8 times (2026-11-20; 1,170 by 780, `D` 390): 96 million
/// cells, where it holds 69 MB of ground and 480,000 bricks of rock (1.6
/// million in all), built in 2 s. Counted so it is 8.8 million. The
/// largest island 32 million allows, about 1,880 by 1,260 at the usual
/// protrusion or 1,320 by 880 at the most, held 4.2 and 2.8 million bricks
/// and 161 and 84 MB of ground, built in 5 s; the largest plain lawn it
/// allows, 3,800 by 2,600 or so, holds over 500 MB of ground alone, so
/// the island is not the heavier.
pub(super) fn lawn_room(lay: &crate::tree::Lay, height: f64, spread: f64, most: i64) -> Result<(), BuildError> {
    let reach = (spread + height / 2.0) as i64 + 8;
    let run = lay.run.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let hangs = lay.island.map_or(0, |share| (share[0] * ((run.1 - run.0).truncate().min_element() + 2.0 * spread) / 16.0).ceil() as i64);
    check_size(&[(run.1.x - run.0.x) as i64 / 2 + reach, (run.1.y - run.0.y) as i64 / 2 + reach, height as i64 + 8 + hangs], most)
}
