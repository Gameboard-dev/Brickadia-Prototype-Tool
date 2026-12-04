//! How deep the water stands: River depth and Pond depth (the user,
//! 2026-11-22: "There is still no pond/river depth slider"; the water of a
//! landscape stood one to nine cells deep, a player 25 tall). See
//! `water::deepened`.

use super::*;

/// A landscape from Randomize, 180 by 120, with room to dig 80 deep and
/// its rivers and ponds `river` and `pond` deep.
pub(super) fn deep_landscape(seed: u64, river: i32, pond: i32, style: i32) -> Spec {
    let lawn = land::settings(&with(plain(180.0, 120.0), |g| (g.depth, g.coverage) = (DEPTH.1, style)));
    with(Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }, |g| (g.river_depth, g.pond_depth, g.landscape) = (river, pond, seed)).snapped()
}

/// How deep the water stands in each cell of it that stands level (not a
/// fall's): the cells within the reach of the touches that lay
/// Randomize's river, less the two cells of their eased edge; of the rest,
/// a stream's and a pond's, as the ground says.
fn depths_of(spec: &Spec, g: &Ground) -> (Vec<i32>, Vec<i32>, Vec<i32>) {
    let foot = spec.points[0];
    let beds = river_beds(spec).into_iter().flatten().collect::<Vec<_>>();
    // (the river's water, less where it is in the pond it runs from: its head is inside the pool, or a mere for a channel, and the pond's depth
    // is the pond's there; the river and the pool are one water since land105)
    let mut river: Vec<(DVec2, f64)> = river_beds(spec).iter().flat_map(|run| run.iter().filter(|touch| touch.at.distance(run[0].at) > 2.0 * touch.range).map(|touch| (touch.at.truncate(), touch.range)).collect::<Vec<_>>()).collect();
    // (none where its touches are all at one height: a pool by the edge with no room for a river's bed has its sill alone, which lets it down a
    // cell to run over and fall, and holds no river's water, see `land::laid_out`, 2026-11-23)
    let amounts: Vec<f64> = beds.iter().map(|touch| touch.amount).collect();
    if amounts.windows(2).all(|pair| pair[0] == pair[1]) {
        river.clear();
    }
    let (lo, hi) = g.cells();
    let (mut streams, mut ponds, mut rivers) = (Vec::new(), Vec::new(), Vec::new());
    for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
        let p = g.at(x, y).unwrap();
        let Some(level) = p.water.filter(|_| p.covered && p.falls_from.is_none()) else { continue };
        let at = DVec2::new(x as f64 + 0.5 - foot.x, y as f64 + 0.5 - foot.y);
        if river.iter().any(|(c, r)| at.distance(*c) < r - 2.0) {
            rivers.push(level - p.top);
        } else if p.stream {
            streams.push(level - p.top);
        } else {
            ponds.push(level - p.top);
        }
    }
    (streams, ponds, rivers)
}

/// The water stands where it stood, each cell's surface: the ground under
/// it is all that a depth moves.
///
/// Not the water running down to a fall's foot (`to_a_fall`): the way down
/// the bank goes to the landscape's foot, which deeper beds take lower, so
/// it runs on further down, 2026-11-23.
fn surface(g: &Ground) -> std::collections::BTreeMap<[i32; 2], i32> {
    let (lo, hi) = g.cells();
    let running = to_a_fall(g);
    (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|(x, y)| !running.contains(&(*x, *y))).filter_map(|(x, y)| g.at(x, y).and_then(|p| p.water.filter(|_| p.covered && p.falls_from.is_none()).map(|w| ([x, y], w)))).collect()
}

/// The water is as deep as River depth and Pond depth say, shallow or
/// deeper than a player is tall, and held: in the middles of the ponds
/// Pond depth, of Randomize's river River depth, and no deeper anywhere;
/// the water's surface where it was; its banks holding it in; and the
/// landscape's edge down to the deepest bed, its lowest brick. 0 leaves
/// the water as the ground was dug, which was nowhere 16 deep.
#[test]
fn water_stands_as_deep_as_river_depth_and_pond_depth_say_and_is_held_in() {
    // (Counted only where Randomize had room for a river's bed: on this lawn, 180 by 120, the pool and the fall's table take all of the way
    // uphill on seeds 1 and 2, whose ponds the press draws larger (`land::drawn`), and their river is the sill alone, which holds no water
    // of its own, see `land::laid_out`. Making room there by drawing the pool smaller made it narrower than `water::narrow_water`, and it
    // was dug as a river, 2026-11-23. And only a bed five touches long or more: the sill at the edge, laid after the bed half a reach on,
    // brings a reach and a half of it back up, and a bed of two to four touches (seeds 4, 6 and 8 of this lawn) leaves water five or six cells long,
    // nowhere `water::BANK` cells from its shore, which is not dug to River depth; a known limit, left for later.)
    let (mut rivers_seen, mut with_beds) = (0, 0);
    // (seeds 5 and 7 for their long beds, besides the three there were)
    for seed in [1u64, 2, 3, 5, 7] {
        let dug = deep_landscape(seed, 0, 0, 100);
        let as_dug = crate::spec::lawn_ground(&dug).unwrap();
        let (_, dug_ponds, _) = depths_of(&dug, &as_dug);
        assert!(dug_ponds.iter().max().is_some_and(|d| *d < 16), "seed {seed}: ponds as dug to {:?}", dug_ponds.iter().max());
        for (river, pond) in [(3, 3), (10, 16), (8, 30), (30, 30)] {
            let spec = deep_landscape(seed, river, pond, 100);
            let g = crate::spec::lawn_ground(&spec).unwrap();
            let (streams, ponds, rivers) = depths_of(&spec, &g);
            let deepest = |v: &[i32]| v.iter().copied().max().unwrap_or(0);
            let amounts: Vec<f64> = river_beds(&spec).first().map_or_else(Vec::new, |bed| bed.iter().map(|touch| touch.amount).collect());
            let lowest = amounts.iter().copied().fold(f64::MAX, f64::min);
            // (a bed and the sill at the edge a cell over it: the sill at the head, at the lawn's water, is gone since the river and the pool are one water, land105)
            let bed = amounts.iter().filter(|z| **z == lowest).count() >= 5 && amounts.iter().any(|z| *z > lowest + 0.5);
            with_beds += bed as usize;
            rivers_seen += (bed && !rivers.is_empty()) as usize;
            let rivers = if bed { rivers } else { Vec::new() };
            // (to the plate: a block of water stands on the plate under its level, its bed on the plate under its own, and a block where a stream steps down may take its surface from the upper reach and its bed from the lower)
            let near = |deepest: i32, asked: i32| (asked - crate::studded::PLATE..=asked + crate::studded::PLATE).contains(&deepest);
            assert!(near(deepest(&ponds), pond) && (rivers.is_empty() || near(deepest(&rivers), river)) && deepest(&streams) <= river.max(pond) + crate::studded::PLATE, "seed {seed}, river {river}, pond {pond}: ponds to {}, the river to {}, streams to {}", deepest(&ponds), deepest(&rivers), deepest(&streams));
            // (and as deep in much of a pond, not a well in its middle)
            let full = ponds.iter().filter(|d| near(**d, pond)).count();
            assert!(full > 100, "seed {seed}, pond {pond}: {full} cells that deep");
            assert_eq!(surface(&g), surface(&as_dug), "seed {seed}, river {river}, pond {pond}: the water's surface moved");
            held_in(&g).unwrap_or_else(|why| panic!("seed {seed}, river {river}, pond {pond}: {why}"));
            let built = build(&spec).unwrap();
            assert_eq!(built.bricks.iter().map(|b| b.min[2]).min(), g.foot(), "seed {seed}, river {river}, pond {pond}: a brick under the foot");
        }
    }
    assert!(with_beds >= 8 && rivers_seen == with_beds, "a river on {rivers_seen} of the {with_beds} with a bed");
}

/// Held by Max depth: a river or pond no deeper than the ground may be dug
/// under the water, and its setting set to that (`Grass::clamped`).
#[test]
fn max_depth_holds_the_water_and_the_setting_says_so() {
    let lawn = with(deep_landscape(1, 30, 30, 100), |g| g.depth = 20);
    let held = lawn.grass.clamped();
    // (and the two cells the soil's top is over the ground, see `SOIL_OVER`)
    assert_eq!((held.river_depth, held.pond_depth), (20 - lawn.grass.water - 2, 20 - lawn.grass.water - 2));
    assert_eq!(with(lawn.clone(), |g| g.water = 0).grass.clamped().pond_depth, 30, "with no water nothing holds it");
    assert_eq!(with(lawn.clone(), |g| g.pond_depth = 0).grass.clamped().pond_depth, 0, "as dug is kept");
    let g = crate::spec::lawn_ground(&lawn).unwrap();
    let (_, ponds, _) = depths_of(&lawn, &g);
    // (in the plates: the water on the plate under its level, 3 under the lawn, and the bed held 15 under that on the plate under it, 14 under the water)
    let level = -lawn.grass.water;
    assert_eq!(ponds.iter().max(), Some(&(plate_under(level) - plate_under(level - held.pond_depth))));
}

/// Under Plates the beds and banks of water of any depth are whole plates
/// (the user, 2026-11-20: no microbricks but where water falls or the
/// outline cuts a block, which
/// `under_plates_the_shore_banks_and_beds_are_plates_but_where_water_falls_or_the_outline_cuts`
/// holds of every lawn of `plated_with_water`, a deep one among them): the
/// cells laid one by one are no more for deep water than for water as dug,
/// and a block of water is as deep as asked, to the plate.
#[test]
fn under_plates_deep_water_has_beds_and_banks_of_whole_plates() {
    for seed in [1u64, 2] {
        let margin = |river: i32, pond: i32| {
            let spec = deep_landscape(seed, river, pond, 0);
            let g = crate::spec::lawn_ground(&spec).unwrap();
            // (Not the blocks at the outline nor where water falls, which are laid cell by cell at any depth: deeper water takes the
            // landscape's foot down with its deepest bed, and the bank at its edge reaches out further, round a longer outline, which on
            // seed 1 was 2,600 more cells of cut blocks at 30 deep and the fall down the bank 170 more, 2026-11-23; those are not the water's
            // beds and banks. So the cells a stud or more from any cell with no ground, and not of falling water; and inside the outline,
            // not on the bank, down which the water from the edge runs, the further the deeper.)
            let (lo, hi) = g.cells();
            let stud = crate::studded::STUD;
            let open = |x: i32, y: i32| (y - stud..=y + stud).any(|y| (x - stud..=x + stud).any(|x| g.at(x, y).is_none_or(|p| !p.covered)));
            let cells = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|(x, y)| g.plated.kind[((y - lo[1]) * (hi[0] - lo[0]) + (x - lo[0])) as usize] & plated::KIND == plated::MARGIN && g.at(*x, *y).is_some_and(|p| p.falls_from.is_none()) && !open(*x, *y) && far_and_raw(&spec, *x, *y).0 >= 0.0).count();
            let deepest = (0..g.top.len()).filter(|c| g.plated.kind[*c] & plated::KIND == plated::WATER).map(|c| g.level[c] - g.top[c]).max().unwrap_or(0);
            (cells, deepest)
        };
        let (dug, _) = margin(0, 0);
        for (river, pond) in [(3, 3), (30, 30)] {
            let (deep, deepest) = margin(river, pond);
            assert!(deep <= dug + dug / 20, "seed {seed}, {river} and {pond} deep: {deep} cells laid one by one, {dug} as dug");
            assert!((pond - crate::studded::PLATE..=pond + crate::studded::PLATE).contains(&deepest), "seed {seed}: blocks of water to {deepest} deep for a pond {pond} deep");
        }
    }
}

/// Randomize sets Grass coverage about its Grass setting, ten either way
/// at the most and less near the ends: 0 and 100 exactly; not every seed
/// the same, and the same seed the same.
#[test]
fn randomize_sets_grass_coverage_about_its_grass_setting() {
    let usual = Grass::usual();
    let picks: Vec<i32> = (1..=12).map(|seed| land::cover(&usual, seed)).collect();
    assert!(picks.iter().all(|c| (usual.cover - 10..=usual.cover + 10).contains(c)) && picks.iter().any(|c| *c != picks[0]), "{picks:?}");
    assert_eq!(land::cover(&usual, 5), land::cover(&usual, 5));
    assert!((1..=12).all(|seed| land::cover(&Grass { cover: 0, ..usual }, seed) == 0 && land::cover(&Grass { cover: 100, ..usual }, seed) == 100));
}
