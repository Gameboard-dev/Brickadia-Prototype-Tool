//! The plates every landscape's ground is laid in (see `plated`), the
//! tufts of grass over them, and the shore, beds and water they make.
//! Moved out of `tests.rs` by concern, 2026-11-22.

use super::*;

// The plates (see `plated`).

/// The lawns with the most to them, at a Grass coverage: hills and
/// hollows, a fall over cliffs of rock, rugged ground with raised ponds,
/// and steep hills.
fn plated_lawns(coverage: i32) -> Vec<(String, Spec)> {
    every_lawn().into_iter().filter(|(name, _)| ["sculpted", "two levels", "a fall", "rugged", "steep hills", "closed"].contains(&name.as_str())).map(|(name, spec)| (name, with(spec, |g| g.coverage = coverage))).collect()
}

/// Whether the point `p` is inside the shape of `b`, exactly: a piece of
/// the game's by its own shape at its size, a microbrick by its corners.
fn holds(b: &CellBrick, p: DVec3) -> bool {
    let t = [0, 1, 2].map(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64);
    if t.iter().any(|v| !(0.0..1.0).contains(v)) {
        return false;
    }
    if b.special.is_none() { crate::shapes::inside_shape(crate::shapes::shape_info(b.mask).unwrap(), t[0], t[1], t[2]) } else { b.special.inside_sized(b.ext, t) }
}

#[test]
fn a_plated_lawn_is_studded_bricks_on_the_stud_grid_whole_plates_tall_with_the_games_ramps() {
    for style in [0, 30, 100] {
        for (name, spec) in plated_lawns(style) {
            let built = build(&spec).unwrap();
            // (no two bricks in one cell: a ramp's apron sits on the plate it lands on, and nothing overlaps it)
            cells_of(&built);
            let (mut plates, mut ramps, mut corners) = (0, 0, 0);
            for b in built.bricks.iter().filter(|b| !b.special.is_none()) {
                let piece = b.special.piece().unwrap();
                assert!(piece.studded(), "{name}, {style:?}: a {} in a lawn", piece.name());
                // on the stud grid across and whole plates up, from the form's own origin
                assert!((0..2).all(|k| b.min[k].rem_euclid(crate::studded::STUD) == 0 && b.ext[k] % crate::studded::STUD == 0) && b.min[2].rem_euclid(crate::studded::PLATE) == 0 && b.ext[2] % crate::studded::PLATE == 0, "{name}, {style:?}: {b:?} is off the grid");
                // a size the game makes the piece at
                let size = b.special.local_size(b.ext);
                assert!(b.special.asset(b.ext).is_some() && size[0] >= if piece == crate::special::Piece::Studded { 5 } else { 10 } && size[1] >= if piece == crate::special::Piece::RampCorner { 10 } else { 5 } && size[2] >= 2, "{name}, {style:?}: {b:?} is no size of the game's");
                match piece {
                    crate::special::Piece::Studded => plates += 1,
                    crate::special::Piece::Ramp => ramps += 1,
                    _ => corners += 1,
                }
            }
            assert!(plates > 50 && ramps > 10, "{name}, {style:?}: {plates} plates, {ramps} ramps, {corners} corners");
            // and every brick within the most a brick may be
            assert!(built.bricks.iter().all(|b| b.ext.iter().all(|e| *e >= 1 && *e <= spec.max_ext)), "{name}, {style:?}");
        }
    }
}

#[test]
fn a_plated_lawn_built_touch_by_touch_from_what_was_kept_is_the_lawn_built_whole() {
    for style in [0, 30] {
        for (name, spec) in plated_lawns(style) {
            let spec = spec.snapped();
            let mut lawn = kept::Lawn::default();
            for (k, pulls) in comings_and_goings(&spec.pulls).into_iter().enumerate() {
                let now = Spec { pulls, ..spec.clone() };
                let threads = [Threads::ONE, Threads::forced(3), Threads::available()][k % 3];
                let (from_kept, whole) = (laid_from(&mut lawn, &now, threads), fresh_of(&now, Threads::ONE));
                assert!(from_kept.bricks == whole.bricks && from_kept.shades == whole.shades, "{name}, {style:?}, step {k}: other bricks from what was kept ({} and {})", from_kept.bricks.len(), whole.bricks.len());
                assert!(same_ground(&from_kept.ground, &whole.ground) && from_kept.ground.plated.base == whole.ground.plated.base && from_kept.ground.plated.kind == whole.ground.plated.kind, "{name}, {style:?}, step {k}: another ground");
            }
        }
    }
}

#[test]
fn on_a_plated_lawn_the_ground_is_at_its_top_and_nothing_is_over_it() {
    // what is ground and not water, stones, reeds or blades
    let ground_part = |s: u8| [TRUNK, SAND, LEAF, LEAF_DARK, LEAF_LIGHT, CLIFF, ROCK, ROCK_DARK, ROCK_LIGHT, LEDGE].contains(&s);
    for (name, spec) in plated_lawns(0) {
        let built = build(&spec).unwrap();
        let ground = crate::spec::lawn_ground(&spec.snapped()).unwrap();
        let mut near: HashMap<[i32; 2], Vec<usize>> = HashMap::new();
        for (n, b) in built.bricks.iter().enumerate().filter(|(n, _)| ground_part(built.shades[*n])) {
            for y in b.min[1]..b.min[1] + b.ext[1] {
                for x in b.min[0]..b.min[0] + b.ext[0] {
                    near.entry([x, y]).or_default().push(n);
                }
            }
        }
        let (lo, hi) = ground.cells();
        let mut checked = 0;
        for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
            let Some(place) = ground.at(x, y).filter(|p| p.covered && p.water.is_none()) else { continue };
            let solid = |z: f64| near.get(&[x, y]).is_some_and(|bricks| bricks.iter().any(|n| holds(&built.bricks[*n], DVec3::new(x as f64 + 0.5, y as f64 + 0.5, z))));
            // The ground under its top, at the cell's middle, and none over
            // it: a plant set on the top stands on the ground, neither in it
            // nor over a gap. Over a slope, within half a cell: the top is
            // the slope's height at the middle of the cell, to the nearest.
            assert!(solid(place.top as f64 - 0.5) && !solid(place.top as f64 + 0.51), "{name}: at {x}, {y} the top is {} and the ground {} ({:?}, its block's column to {:?})", place.top, (place.top - 6..place.top + 6).filter(|z| solid(*z as f64 + 0.5)).map(|z| z.to_string()).collect::<Vec<_>>().join(" "), place, ground.index(x, y).map(|c| ground.plated.base[c]));
            checked += 1;
        }
        assert!(checked > 1000, "{name}: {checked}");
    }
}

#[test]
fn the_plants_of_a_plated_landscape_stand_on_its_plates() {
    for seed in 1..=3u64 {
        let lawn = land::settings(&with(plain(180.0, 120.0), |g| g.coverage = 0));
        let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
        let ground = crate::spec::lawn_ground(&spec).unwrap();
        let plants = land::planting(&ground, seed, land::Density::all(100), land::Climate::Temperate);
        assert!(plants.len() > 10, "seed {seed}: {} plants", plants.len());
        for plant in plants.iter().filter(|p| p.lift == 0) {
            let place = ground.at(plant.cell[0], plant.cell[1]).unwrap();
            assert!(place.covered && place.water.is_none() && place.cliff == 0 && plant.top == place.top, "seed {seed}: {plant:?} stands on {place:?}");
        }
        // and on the stud grid's plates: most where a plate block is, at a whole plate
        let on_plates = plants.iter().filter(|p| p.top.rem_euclid(crate::studded::PLATE) == 0).count();
        assert!(on_plates * 2 > plants.len(), "seed {seed}: {on_plates} of {} plants at a whole plate", plants.len());
    }
}

/// One style (the user, 2026-11-22): the ground is plates, with tufts as
/// thickly as Grass coverage says, which is saved at the end of the line.
#[test]
fn grass_coverage_is_saved_and_none_is_bare_plates() {
    let line = |grass: &str| crate::report::text::parse_spec(&format!("form = landscape
grass = {grass}
")).map(|spec| spec.grass.coverage);
    assert_eq!(line("31,6,2,1,7,1,0,44,5,135,0,80,65,220,75,0,desert,30,70,10,1,85,30,60,5,9,20").unwrap(), USUAL_COVERAGE);
    assert_eq!(line("31,6,2,1,7,1,0,44,5,135,0,80,65,220,75,0,desert,30,70,10,1,85,30,60,5,9,20,45").unwrap(), 45);
    // bare plates have no blade, and full coverage blades on the grass
    let lawn = plated_lawns(0).remove(0).1;
    let greens = |built: &crate::spec::Built| built.bricks.iter().zip(&built.shades).filter(|(b, s)| [LEAF, LEAF_DARK, LEAF_LIGHT].contains(s) && b.special.is_none() && b.ext == [1, 1, 1]).count();
    let (bare, full) = (build(&lawn).unwrap(), build(&with(lawn.clone(), |g| g.coverage = 100)).unwrap());
    assert!(greens(&full) > 20 * greens(&bare).max(1) && full.bricks.len() > 2 * bare.bricks.len(), "{} cells of blades bare, {} covered", greens(&bare), greens(&full));
}

#[test]
fn a_studded_plate_is_never_joined_to_a_plain_cube_of_its_colour() {
    let studded = CellBrick { mask: CUBE, special: Special::new(crate::special::Piece::Studded, crate::shapes::UPRIGHT), min: [0, 0, 0], ext: [5, 5, 2] };
    let cube = CellBrick { mask: CUBE, special: Special::NONE, min: [5, 0, 0], ext: [5, 5, 2] };
    let joined = crate::pattern::joined(vec![(studded, LEAF), (cube, LEAF), (CellBrick { min: [10, 0, 0], ..studded }, LEAF)], 100);
    assert_eq!(joined.len(), 3, "{joined:?}");
    // (and two plain cubes still are)
    assert_eq!(crate::pattern::joined(vec![(cube, LEAF), (CellBrick { min: [10, 0, 0], ..cube }, LEAF)], 100).len(), 1);
}


/// Plated lawns with water in them: those of [`plated_lawns`] in Plates, a
/// landscape from Randomize, and the user's pond dug to the edge.
fn plated_with_water() -> Vec<(String, Spec)> {
    let mut all = plated_lawns(0);
    let lawn = land::settings(&with(plain(180.0, 120.0), |g| g.coverage = 0));
    all.push(("a landscape".into(), Spec { pulls: land::compose(&lawn, 2, None).unwrap().pulls, ..lawn }));
    all.push(("the user's pond".into(), with(edge_water::dug_to_the_edge(50), |g| g.coverage = 0)));
    all.into_iter().map(|(name, spec)| (name, spec.snapped())).collect()
}

/// Whether the block of cell `(x, y)` is one of the places a plated
/// ground is laid cell by cell (see `plated`): a block the landscape's
/// outline cuts, or one with falling water in it.
fn laid_by_cells(g: &Ground, x: i32, y: i32) -> bool {
    let (bx, by) = (x.div_euclid(crate::studded::STUD) * crate::studded::STUD, y.div_euclid(crate::studded::STUD) * crate::studded::STUD);
    (0..crate::studded::STUD).flat_map(|j| (0..crate::studded::STUD).map(move |i| (bx + i, by + j))).any(|(x, y)| match g.index(x, y) {
        None => true,
        Some(c) => g.flags[c] & COVERED == 0 || (g.flags[c] & WET != 0 && (g.flags[c] & ROCKY != 0 || g.over[c] > g.level[c] + 1)),
    })
}

/// The user, 2026-11-20: the shore, the banks and the beds of a plated
/// landscape in studded plates on the stud grid, and not microbricks. No
/// microbrick of the ground (soil, sand, a bed, grass, rock) is laid but
/// where water falls, where the outline cuts a block, and the ramps'
/// microbrick wedges and aprons; and there are blocks of water, of sand
/// and of the shore. (Of the ground: under the top of the cell it starts
/// in. A reed's head is the colour of a bed, and stands over it.)
#[test]
fn under_plates_the_shore_banks_and_beds_are_plates_but_where_water_falls_or_the_outline_cuts() {
    let ground_part = |s: u8| [TRUNK, SAND, BED, LEAF, LEAF_DARK, LEAF_LIGHT, CLIFF, ROCK, ROCK_DARK, ROCK_LIGHT, LEDGE].contains(&s);
    let (mut water, mut sand, mut shore) = (0, 0, 0);
    for (name, spec) in plated_with_water() {
        let built = build(&spec).unwrap();
        let g = crate::spec::lawn_ground(&spec).unwrap();
        for (b, s) in built.bricks.iter().zip(&built.shades).filter(|(b, s)| b.special.is_none() && ground_part(**s)) {
            for (x, y) in (b.min[1]..b.min[1] + b.ext[1]).flat_map(|y| (b.min[0]..b.min[0] + b.ext[0]).map(move |x| (x, y))) {
                let Some(c) = g.index(x, y).filter(|c| b.min[2] < g.top[*c]) else { continue };
                let kind = g.plated.kind[c];
                if kind == plated::MARGIN {
                    assert!(laid_by_cells(&g, x, y), "{name}: a microbrick of {s} at {x}, {y} ({b:?}), in a block inside the outline with no water falling in it");
                } else {
                    assert!(kind & plated::PIECE != 0 && matches!(kind & plated::KIND, plated::GRASS | plated::SOIL | plated::ROCKS), "{name}: a microbrick of {s} at {x}, {y} ({b:?}) on a block of plates of kind {kind}");
                }
            }
        }
        water += g.plated.kind.iter().filter(|k| **k & plated::KIND == plated::WATER).count();
        sand += g.plated.kind.iter().filter(|k| **k & plated::KIND == plated::SAND_BLOCK).count();
        shore += g.plated.kind.iter().filter(|k| **k & plated::SHORE != 0).count();
    }
    assert!(water > 2000 && sand > 100 && shore > 2000, "{water} cells of blocks of water, {sand} of sand, {shore} of the shore");
}

/// Each water surface on a whole plate (the user, 2026-11-20): in every
/// cell of a block of water the water stands at a whole plate, and its
/// water bricks reach to it, but where a reed or a stone on the bed
/// stands in it.
#[test]
fn under_plates_the_water_of_a_block_of_water_stands_at_a_whole_plate() {
    let mut checked = 0;
    for (name, spec) in plated_with_water() {
        // (the lawn as it is laid, whose ground marks where its reeds stand)
        let built = fresh_of(&spec, Threads::ONE);
        let g = &built.ground;
        let (mut tops, mut stones): (HashMap<[i32; 2], i32>, std::collections::HashSet<[i32; 2]>) = Default::default();
        for (b, s) in built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, WATER | FOAM | STONE)) {
            for (x, y) in (b.min[1]..b.min[1] + b.ext[1]).flat_map(|y| (b.min[0]..b.min[0] + b.ext[0]).map(move |x| (x, y))) {
                if *s == STONE {
                    stones.insert([x, y]);
                    continue;
                }
                let top = tops.entry([x, y]).or_insert(i32::MIN);
                *top = (*top).max(b.min[2] + b.ext[2]);
            }
        }
        let (lo, hi) = g.cells();
        for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
            let c = g.index(x, y).unwrap();
            if g.plated.kind[c] & plated::KIND != plated::WATER {
                continue;
            }
            let level = g.at(x, y).unwrap().water.unwrap_or_else(|| panic!("{name}: no water at {x}, {y} in a block of water"));
            assert_eq!(level.rem_euclid(crate::studded::PLATE), 0, "{name}: water at {x}, {y} stands at {level}");
            if g.flags[c] & REED == 0 && !stones.contains(&[x, y]) {
                assert_eq!(tops.get(&[x, y]), Some(&level), "{name}: the water bricks at {x}, {y} reach to {:?}, the water stands at {level}", tops.get(&[x, y]));
            }
            checked += 1;
        }
    }
    assert!(checked > 2000, "{checked} cells of water checked");
}

/// The user, 2026-11-20: "To make shores and beds have plates, the
/// minimum river width may be increased." A River width
/// under [`PLATE_RIVER`] is built at that; a
/// lawn with streams asked for at the least River width is the same bricks
/// as at [`PLATE_RIVER`]; and at it every cell of a stream's water is in
/// a run of five cells of water along a row or a column, a stud, whatever
/// the stream's way.
#[test]
fn under_plates_a_river_is_a_stud_wide_at_the_least() {
    let (least, ..) = RIVER;
    assert_eq!(Grass { river: least, ..pinned() }.clamped().river, PLATE_RIVER);
    assert_eq!(Grass { river: 250, ..pinned() }.clamped().river, 250);
    let mut streams = 0;
    for (name, spec) in plated_lawns(0).into_iter().filter(|(_, spec)| spec.grass.raised) {
        let (narrow, wide) = (with(spec.clone(), |g| g.river = least), with(spec.clone(), |g| g.river = PLATE_RIVER));
        assert!(build(&narrow).unwrap().bricks == build(&wide).unwrap().bricks, "{name}: other bricks at a River width of {least} than at {PLATE_RIVER}");
        let g = crate::spec::lawn_ground(&wide.snapped()).unwrap();
        let (lo, hi) = g.cells();
        let wet = |x: i32, y: i32| g.at(x, y).is_some_and(|p| p.water.is_some());
        let run = |x: i32, y: i32, d: [i32; 2]| (1..5).take_while(|k| wet(x + d[0] * k, y + d[1] * k)).count() + (1..5).take_while(|k| wet(x - d[0] * k, y - d[1] * k)).count() + 1;
        for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
            let p = g.at(x, y).unwrap();
            if !(p.stream && p.water.is_some() && p.falls_from.is_none()) {
                continue;
            }
            streams += 1;
            assert!(run(x, y, [1, 0]).max(run(x, y, [0, 1])) >= 5, "{name}: the stream's water at {x}, {y} is {} cells across along x and {} along y", run(x, y, [1, 0]), run(x, y, [0, 1]));
        }
    }
    assert!(streams > 100, "{streams} cells of streams");
}

/// The Foliage Brush's Grass (the user, 2026-11-22: "so there can be lush
/// and bare patches"): a stroke (`spec::TUFTS`) sets the tufts' coverage
/// within its range, more tufts than the Grass coverage round it at 100
/// and none at 0, and moves no ground; and, being a touch, it lays again
/// only the tiles it reaches.
#[test]
fn a_stroke_of_grass_thickens_or_thins_the_tufts_where_it_reaches_and_lays_only_its_tiles() {
    let spec = with(sized(300.0, 240.0, 0), |g| (g.coverage, g.reeds) = (40, 0)).snapped();
    let at = DVec3::new(-60.5, 30.5, spec.points[0].z);
    let stroke = |amount: f64| Spec { pulls: vec![(at, DVec3::new(24.0, crate::spec::TUFTS, amount))], ..spec.clone() }.snapped();
    // (the tufts' microbricks, green and not the studded plates, whose middles are within the stroke's full reach, four fifths of its range)
    let tufts = |spec: &Spec| {
        let built = build(spec).unwrap();
        built.bricks.iter().zip(&built.shades).filter(|(b, s)| matches!(**s, LEAF | LEAF_DARK | LEAF_LIGHT) && b.special.piece() != Some(crate::special::Piece::Studded)).filter(|(b, _)| DVec2::new(b.min[0] as f64 + b.ext[0] as f64 / 2.0 - at.x, b.min[1] as f64 + b.ext[1] as f64 / 2.0 - at.y).length() < 19.0).count()
    };
    // (less the green microbricks that are no tufts, the lawn's at Grass coverage 0)
    let none = tufts(&with(spec.clone(), |g| g.coverage = 0));
    let (usual, lush, bare) = (tufts(&spec) - none, tufts(&stroke(100.0)) - none, tufts(&stroke(0.0)) - none);
    // (all but the odd blade of a tuft just past its reach, leaning in)
    assert!(lush > usual * 3 / 2 && bare * 50 < usual && usual > 50, "tufts under the stroke: {usual} at Grass coverage 40, {lush} painted 100, {bare} painted 0");
    // no ground moved
    for p in [at, at + DVec3::new(10.0, 0.0, 0.0), at + DVec3::new(0.0, -20.0, 0.0)] {
        assert_eq!(crate::spec::grass_ground(&spec, p), crate::spec::grass_ground(&stroke(100.0), p));
    }
    // a stroke lays the tiles it reaches, and no others
    let mut lawn = kept::Lawn::default();
    laid_from(&mut lawn, &spec, Threads::available());
    let all = lawn.laid;
    laid_from(&mut lawn, &stroke(100.0), Threads::available());
    assert!((1..=16).contains(&lawn.laid) && lawn.laid < all, "a stroke laid {} of {all} tiles", lawn.laid);
}
