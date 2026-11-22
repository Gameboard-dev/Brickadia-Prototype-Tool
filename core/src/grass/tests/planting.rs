//! A large lawn's planting (the user, 2026-11-21: on a very large lawn
//! with every slider at 100% "I am only seeing a few trees being placed,
//! and no flowers"). The bounds were the same on any lawn, and the trees,
//! kept first, spent the bricks of all; on a lawn 1000 by 800 seed 1
//! planted 13 cypresses and 4 date palms, and nothing else.

use super::*;
use land::Climate::{Mediterranean, Temperate, Tropical};

fn lawn_of(long: f64, wide: f64, seed: u64) -> Ground {
    let lawn = land::settings(&plain(long, wide));
    let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
    crate::spec::lawn_ground(&spec).unwrap()
}

/// Plants for every 10,000 cells of lawn.
fn density(planting: &land::Planting, ground: &Ground) -> f64 {
    let (lo, hi) = ground.cells();
    let cells = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|(x, y)| ground.at(*x, *y).is_some_and(|place| place.covered)).count();
    planting.plants.len() as f64 * 10_000.0 / cells as f64
}

/// A lawn 500 by 400, five times the usual, with every slider at 100 and
/// no ceiling in the way: every group the climate has is planted, each at
/// least in proportion to what it found room for (the groups thinned
/// alike where the lawn's share of bricks is less than they found), and
/// the plants are half as thick or more as on the usual lawn 180 by 120,
/// where they were a ninth as thick before (the trees are taller on a
/// larger lawn, and stand further apart: the spacing rules are the same).
#[test]
fn a_large_lawn_plants_every_group_about_as_thickly_as_the_usual_one() {
    if cfg!(debug_assertions) {
        return;
    }
    for seed in 1..=2u64 {
        let (usual, large) = (lawn_of(180.0, 120.0, seed), lawn_of(500.0, 400.0, seed));
        for climate in [Mediterranean, Temperate, Tropical] {
            let all = land::Density::all(100);
            let small = land::planted(&usual, seed, all, climate, f64::INFINITY);
            let p = land::planted(&large, seed, all, climate, f64::INFINITY);
            // (every group thinned alike: each keeps about the part of what it found that all of them keep, less one for the rounding)
            let part = p.plants.len() as f64 / p.found.iter().sum::<usize>() as f64;
            for (g, name) in land::GROUPS.iter().enumerate() {
                assert!(p.found[g] == 0 || p.kept[g] > 0 && p.kept[g] as f64 >= 0.75 * part * p.found[g] as f64 - 1.0, "{climate:?}, seed {seed}: {} of {} {name} kept, where {part:.2} of all were: {:?} of {:?}", p.kept[g], p.found[g], p.kept, p.found);
            }
            let groups = |p: &land::Planting| p.kept.iter().filter(|n| **n > 0).count();
            assert!(groups(&p) >= groups(&small) && groups(&p) >= 3, "{climate:?}, seed {seed}: {:?} against {:?}", p.kept, small.kept);
            let (thick, usual_thick) = (density(&p, &large), density(&small, &usual));
            println!("{climate:?} seed {seed}: {thick:.1} plants for every 10,000 cells against {usual_thick:.1} on the usual lawn; {:?}", p.kept);
            assert!(thick >= 0.5 * usual_thick, "{climate:?}, seed {seed}: {thick:.1} plants for every 10,000 cells against {usual_thick:.1}");
            assert!(p.bricks <= p.share + p.plants.iter().map(land::reckoned).fold(0.0, f64::max));
        }
    }
}

/// A lawn whose plants would be more bricks than the ceiling is planted
/// to it, with every group whose slider is above zero still in it, thinned
/// alike, and says which bound held it and what it left out. At 0 a group
/// is none of it, and the others are still held.
#[test]
fn a_lawn_past_the_ceiling_keeps_every_group_and_says_so() {
    if cfg!(debug_assertions) {
        return;
    }
    let large = lawn_of(500.0, 400.0, 1);
    for climate in [Mediterranean, Temperate, Tropical] {
        let ceiling = 400_000.0;
        let p = land::planted(&large, 1, land::Density::all(100), climate, ceiling);
        assert_eq!(p.held(), Some(land::Held::Ceiling), "{climate:?}: {p:?}");
        let (left, bricks) = p.left_out();
        assert!(left > 0 && bricks > 0.0 && p.wanted > ceiling, "{climate:?}: {left} left out, {bricks} bricks");
        // (within the ceiling, but for the first of a group, kept whatever it is)
        assert!(p.bricks <= ceiling * 1.1, "{climate:?}: {} bricks", p.bricks);
        for (g, name) in land::GROUPS.iter().enumerate() {
            assert!(p.found[g] == 0 || p.kept[g] > 0, "{climate:?}: no {name} of {} found", p.found[g]);
        }
        assert!(p.kept[0] > 0 && p.kept[3] > 0 && p.kept[4] > 0, "{climate:?}: {:?}", p.kept);
        // (no flowers asked for: none, and the trees and bushes still within the ceiling)
        let none = land::planted(&large, 1, land::Density { flowers: 0, ..land::Density::all(100) }, climate, ceiling);
        assert!(none.kept[4] == 0 && none.kept[5] == 0 && none.kept[0] > 0 && none.kept[3] > 0 && none.held() == Some(land::Held::Ceiling), "{climate:?}: {none:?}");
    }
    // the usual lawn is held by nothing, at 100 in every group, under the fixed ceiling
    for climate in [Mediterranean, Temperate, Tropical] {
        let p = land::planted(&lawn_of(180.0, 120.0, 1), 1, land::Density::all(100), climate, land::MOST_PLANTED_BRICKS);
        assert_eq!(p.held(), None, "{climate:?}: {p:?}");
    }
}

/// The bounds of a lawn no larger than the base are as they were, and
/// grow in proportion past it.
#[test]
fn the_bounds_grow_with_the_lawn_past_the_base() {
    assert_eq!(land::scale(44_000.0), 1.0);
    assert_eq!(land::scale(land::BASE_CELLS), 1.0);
    assert_eq!(land::scale(4.0 * land::BASE_CELLS), 4.0);
    // (the lawns the plantings are pinned on are no larger than the base, so their bounds are as they were)
    for seed in 1..=3u64 {
        let ground = lawn_of(180.0, 120.0, seed);
        assert_eq!(land::planted(&ground, seed, land::Density::all(70), Temperate, f64::INFINITY).share, land::MOST_BRICKS, "seed {seed}");
    }
}

/// A long lawn held to half the bricks its plants want keeps them spread
/// over all of it, as they were found (the user, 2026-11-22: at 75% on a
/// large landscape "it didn't spread the plants which were placed down
/// across the entire area of the land"): of the squares of 100 cells with
/// ground to plant, few are bare, and each of five bands along it and
/// three across has at least half its share of the plants, by the ground
/// a plant may stand on. Kept in the order found, as they were, with the
/// bushes and flowers of the trees cut crowded round the trees kept, a
/// band along seed 1's lawn had 0.32 of its share, and 27% of the squares
/// of dry ground were bare over these seeds (11% now, and 7% of those a
/// plant may stand on).
#[test]
fn a_lawn_held_by_its_bricks_keeps_its_plants_spread_over_all_of_it() {
    if cfg!(debug_assertions) {
        return;
    }
    let (mut bare, mut squares) = (0, 0);
    for seed in 1..=4u64 {
        let ground = lawn_of(1000.0, 400.0, seed);
        let all = land::Density::all(75);
        let wanted = land::planted(&ground, seed, all, Temperate, f64::INFINITY).wanted;
        let p = land::planted(&ground, seed, all, Temperate, 0.5 * wanted);
        assert_eq!(p.held(), Some(land::Held::Ceiling), "seed {seed}");
        let (lo, hi) = ground.cells();
        let side = 100;
        let n = [(hi[0] - lo[0] + side - 1) / side, (hi[1] - lo[1] + side - 1) / side];
        let square = |x: i32, y: i32| ((y - lo[1]) / side * n[0] + (x - lo[0]) / side) as usize;
        let (mut room, mut plants) = (vec![0usize; (n[0] * n[1]) as usize], vec![0usize; (n[0] * n[1]) as usize]);
        // (the bands of equal width, five along and three across, cell by cell: made of the squares of 100, the last band across was the last row alone, a third as wide as the others where the lawn is 467 cells across; seed 4's, 67 cells of the edge's slope, held three drifts of flowers or none by chance)
        const BANDS: [(usize, bool); 2] = [(5, true), (3, false)];
        let band = |x: i32, y: i32, bands: usize, along: bool| if along { (x - lo[0]) as usize * bands / (hi[0] - lo[0]) as usize } else { (y - lo[1]) as usize * bands / (hi[1] - lo[1]) as usize };
        let mut band_room = [vec![0usize; 5], vec![0usize; 3]];
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                // (ground a plant may stand on: covered, dry, no cliff, not by a stream and not steep, as `land::found` asks)
                if ground.at(x, y).is_some_and(|place| place.covered && place.water.is_none() && place.cliff == 0 && !place.stream) && ground.slope(x, y).is_some_and(|slope| slope.length() <= 0.45) {
                    room[square(x, y)] += 1;
                    for (k, (bands, along)) in BANDS.iter().enumerate() {
                        band_room[k][band(x, y, *bands, *along)] += 1;
                    }
                }
            }
        }
        for plant in &p.plants {
            plants[square(plant.cell[0], plant.cell[1])] += 1;
        }
        let full: Vec<usize> = (0..room.len()).filter(|c| room[*c] >= 2000).collect();
        squares += full.len();
        bare += full.iter().filter(|c| plants[**c] == 0).count();
        for (k, (bands, along)) in BANDS.into_iter().enumerate() {
            let mut shares = vec![(0.0, 0.0); bands];
            for b in 0..bands {
                shares[b].0 = band_room[k][b] as f64 / band_room[k].iter().sum::<usize>() as f64;
            }
            for plant in &p.plants {
                shares[band(plant.cell[0], plant.cell[1], bands, along)].1 += 1.0 / p.plants.len() as f64;
            }
            for (b, (ground, kept)) in shares.iter().enumerate() {
                assert!(kept / ground >= 0.5, "seed {seed}: band {b} of {bands} {} has {kept:.3} of the plants for {ground:.3} of the ground", if along { "along" } else { "across" });
            }
        }
    }
    assert!(bare * 100 <= 15 * squares, "{bare} of {squares} squares bare");
}

/// No plant Randomize sets on the ground reaches over water (the user,
/// 2026-11-22: "flowers and trees keep spawning over the rivers"): a
/// tree's trunk, and any other plant's spread, is clear of every cell of
/// water, and no water within two cells of its foot stands above it (it is
/// on no bank below the waterline), over several seeds, climates and
/// River widths. Only the foot's own cell was asked to be dry, and 1 to 6
/// plants of each lawn here reached over the water: a willow's trunk, a
/// hydrangea, a heliconia a cell from a river's edge.
#[test]
fn no_plant_stands_on_or_reaches_over_water() {
    let mut planted = 0;
    for seed in 1..=3u64 {
        for river in [crate::grass::RIVER.2, crate::grass::RIVER.1] {
            let lawn = land::settings(&Spec { grass: Grass { river, ..plain(180.0, 120.0).grass }, ..plain(180.0, 120.0) });
            let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
            let ground = crate::spec::lawn_ground(&spec).unwrap();
            for climate in [Temperate, Tropical, Mediterranean, land::Climate::Desert] {
                for plant in land::planting(&ground, seed, land::Density::all(100), climate).iter().filter(|p| p.lift == 0) {
                    planted += 1;
                    let reach = land::foot_reach(plant.kind, plant.height, plant.spread, plant.girth as f64 / 100.0).max(2.0);
                    let r = reach.ceil() as i32;
                    for (dx, dy) in (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy))).filter(|(dx, dy)| ((dx * dx + dy * dy) as f64) <= reach * reach) {
                        let Some(level) = ground.at(plant.cell[0] + dx, plant.cell[1] + dy).and_then(|place| place.water) else { continue };
                        assert!(reach > 2.0 && dx * dx + dy * dy > 8 || level <= plant.top, "seed {seed}, river {river}, {climate:?}: {plant:?} by water standing at {level} two cells or less from its foot");
                        assert!(((dx * dx + dy * dy) as f64) > land::foot_reach(plant.kind, plant.height, plant.spread, plant.girth as f64 / 100.0).powi(2), "seed {seed}, river {river}, {climate:?}: {plant:?} reaches over water {dx}, {dy} from its foot");
                    }
                }
            }
        }
    }
    assert!(planted > 1000, "{planted} plants");
}
