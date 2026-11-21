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
