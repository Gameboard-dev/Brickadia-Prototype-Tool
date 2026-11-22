//! How deep the water stands: River depth and Pond depth (the user,
//! 2026-11-22: "There is still no pond/river depth slider"; the water of a
//! landscape stood one to nine cells deep, a player 25 tall). See
//! `water::deepened`.

use super::*;

/// A landscape from Randomize, 180 by 120, with room to dig 80 deep and
/// its rivers and ponds `river` and `pond` deep.
fn deep_landscape(seed: u64, river: i32, pond: i32, style: style::Style) -> Spec {
    let lawn = land::settings(&with(plain(180.0, 120.0), |g| (g.depth, g.style) = (DEPTH.1, style)));
    with(Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }, |g| (g.river_depth, g.pond_depth) = (river, pond)).snapped()
}

/// How deep the water stands in each cell of it that stands level (not a
/// fall's): the cells within the reach of the touches that lay
/// Randomize's river, less the two cells of their eased edge; of the rest,
/// a stream's and a pond's, as the ground says.
fn depths_of(spec: &Spec, g: &Ground) -> (Vec<i32>, Vec<i32>, Vec<i32>) {
    let foot = spec.points[0];
    let river: Vec<(DVec2, f64)> = spec.pulls.iter().filter(|(_, by)| by.y == crate::spec::SHARP + crate::spec::FLATTENS).map(|(at, by)| ((*at - foot).truncate(), by.x)).collect();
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
fn surface(g: &Ground) -> std::collections::BTreeMap<[i32; 2], i32> {
    let (lo, hi) = g.cells();
    (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| g.at(x, y).and_then(|p| p.water.filter(|_| p.covered && p.falls_from.is_none()).map(|w| ([x, y], w)))).collect()
}

/// The water is as deep as River depth and Pond depth say, shallow or
/// deeper than a player is tall, and held: in the middles of the ponds
/// Pond depth, of Randomize's river River depth, and no deeper anywhere;
/// the water's surface where it was; its banks holding it in; and the
/// landscape's edge down to the deepest bed, its lowest brick. 0 leaves
/// the water as the ground was dug, which was nowhere 16 deep.
#[test]
fn water_stands_as_deep_as_river_depth_and_pond_depth_say_and_is_held_in() {
    let mut rivers_seen = 0;
    for seed in 1..=3u64 {
        let dug = deep_landscape(seed, 0, 0, style::Style::Blades);
        let as_dug = crate::spec::lawn_ground(&dug).unwrap();
        let (_, dug_ponds, _) = depths_of(&dug, &as_dug);
        assert!(dug_ponds.iter().max().is_some_and(|d| *d < 16), "seed {seed}: ponds as dug to {:?}", dug_ponds.iter().max());
        for (river, pond) in [(3, 3), (10, 16), (8, 30), (30, 30)] {
            let spec = deep_landscape(seed, river, pond, style::Style::Blades);
            let g = crate::spec::lawn_ground(&spec).unwrap();
            let (streams, ponds, rivers) = depths_of(&spec, &g);
            let deepest = |v: &[i32]| v.iter().copied().max().unwrap_or(0);
            // (a lawn whose pool is by the edge has no river: see `land::laid_out`)
            rivers_seen += !rivers.is_empty() as usize;
            assert!(deepest(&ponds) == pond && (rivers.is_empty() || deepest(&rivers) == river) && deepest(&streams) <= river.max(pond), "seed {seed}, river {river}, pond {pond}: ponds to {}, the river to {}, streams to {}", deepest(&ponds), deepest(&rivers), deepest(&streams));
            // (and as deep in much of a pond, not a well in its middle)
            let full = ponds.iter().filter(|d| **d == pond).count();
            assert!(full > 100, "seed {seed}, pond {pond}: {full} cells that deep");
            assert_eq!(surface(&g), surface(&as_dug), "seed {seed}, river {river}, pond {pond}: the water's surface moved");
            held_in(&g).unwrap_or_else(|why| panic!("seed {seed}, river {river}, pond {pond}: {why}"));
            let built = build(&spec).unwrap();
            assert_eq!(built.bricks.iter().map(|b| b.min[2]).min(), g.foot(), "seed {seed}, river {river}, pond {pond}: a brick under the foot");
        }
    }
    assert!(rivers_seen >= 8, "a river on {rivers_seen} of 12");
}

/// Held by Max depth: a river or pond no deeper than the ground may be dug
/// under the water, and its setting set to that (`Grass::clamped`).
#[test]
fn max_depth_holds_the_water_and_the_setting_says_so() {
    let lawn = with(deep_landscape(1, 30, 30, style::Style::Blades), |g| g.depth = 20);
    let held = lawn.grass.clamped();
    // (and the two cells the soil's top is over the ground, see `SOIL_OVER`)
    assert_eq!((held.river_depth, held.pond_depth), (20 - lawn.grass.water - 2, 20 - lawn.grass.water - 2));
    assert_eq!(with(lawn.clone(), |g| g.water = 0).grass.clamped().pond_depth, 30, "with no water nothing holds it");
    assert_eq!(with(lawn.clone(), |g| g.pond_depth = 0).grass.clamped().pond_depth, 0, "as dug is kept");
    let g = crate::spec::lawn_ground(&lawn).unwrap();
    let (_, ponds, _) = depths_of(&lawn, &g);
    assert_eq!(ponds.iter().max(), Some(&held.pond_depth));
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
            let g = crate::spec::lawn_ground(&deep_landscape(seed, river, pond, style::Style::Plates)).unwrap();
            let cells = g.plated.kind.iter().filter(|k| **k & plated::KIND == plated::MARGIN).count();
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

/// Randomize picks how deep its rivers and ponds are, from the seed and
/// within [`land::WATER_PICKS`], held by Max depth; not every seed the
/// same, and the same seed the same.
#[test]
fn randomize_picks_a_depth_for_its_rivers_and_ponds() {
    let usual = Grass::usual();
    let picks: Vec<[i32; 2]> = (1..=12).map(|seed| land::depths(&usual, seed)).collect();
    for [river, pond] in &picks {
        assert!((land::WATER_PICKS[0].0..=land::WATER_PICKS[0].1).contains(river) && (land::WATER_PICKS[1].0..=land::WATER_PICKS[1].1.min(usual.depth - usual.water)).contains(pond), "{picks:?}");
    }
    assert!(picks.iter().any(|p| *p != picks[0]), "{picks:?}");
    assert_eq!(land::depths(&usual, 5), land::depths(&usual, 5));
    let shallow = Grass { depth: 10, ..usual };
    assert!(land::depths(&shallow, 3).iter().all(|d| *d <= 10 - usual.water));
}
