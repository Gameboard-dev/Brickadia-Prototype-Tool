//! Tests of how a Randomized landscape's plants differ from one another
//! (the user, 2026-11-22: "All the trees/plants look very similar when I
//! use 'Randomize' on Landscape"): every plant within its kind's
//! [`land::limits`], the trees of all ages, heights, widths and trunks,
//! and ivy or vines only where they belong.

use super::land;
use super::tests::climates;
use crate::tree::{climber_fits, Category, Kind, Tree};

/// A plant's width for its height, over its kind's proportions (a
/// kapok's crown is grown three quarters as wide: see `land::found`).
fn aspect(p: &land::Planted) -> f64 {
    let (tall, wide) = Tree::usual_size(p.kind);
    p.spread / (wide * p.height / tall * if p.kind == Kind::Kapok { 0.75 } else { 1.0 })
}

/// Whether a plant's width is its own: a tree, a bush, a flower or a
/// succulent standing on the ground (a liana's and an orchid's go by the
/// tree they grow on, a troop of fungi's by how many there are).
fn shaped(p: &land::Planted) -> bool {
    matches!(p.kind.plant().category, Category::Tree | Category::Bush | Category::Flower | Category::Succulent) && p.kind != Kind::Orchid
}

fn within<T: PartialOrd + std::fmt::Debug>(v: T, range: (T, T), what: &str, name: &str) {
    assert!(range.0 <= v && v <= range.1, "{what}: its {name} {v:?} is outside {range:?}");
}

#[test]
fn every_planted_plant_is_within_its_kinds_limits() {
    for seed in 1..=3u64 {
        for (climate, plants) in climates(seed, 100) {
            for p in &plants {
                let limits = land::limits(p.kind, &land::Ranges::default());
                let what = format!("{climate:?}, seed {seed}: {p:?}");
                within(p.height, limits.height, &what, "height");
                within(p.girth, limits.girth, &what, "trunk");
                within(p.fullness, limits.fullness, &what, "fullness");
                within(p.count, limits.count, &what, "count");
                within(p.bend, limits.bend, &what, "bend");
                // (its width for its height, a half cell either way for rounding, or the least a plant is given)
                if shaped(p) {
                    let (tall, wide) = Tree::usual_size(p.kind);
                    let half = 0.5 / (wide * p.height / tall);
                    assert!(aspect(p) <= limits.aspect.1 + half && (aspect(p) >= limits.aspect.0 - half || p.spread <= 4.0), "{what}: its width for its height is {:.2} of its kind's", aspect(p));
                }
                // no extras that are no part of a wild plant: a pine's star, a bracket's stump of its own
                assert!(!p.extras || !matches!(p.kind, Kind::Pine | Kind::Bracket | Kind::Cherry | Kind::Cypress), "{what}");
                // ivy only on a tree that carries it and is big enough
                if p.ivy {
                    let tree = Tree { seed: p.seed, girth: p.girth, ivy: true, ..Tree::of(p.kind) };
                    assert!(climber_fits(&tree, p.height).is_ok(), "{what}: ivy on a tree that cannot carry it");
                    within(p.growth, limits.growth, &what, "ivy growth");
                } else {
                    assert_eq!(p.growth, crate::tree::GROWTH.2, "{what}: no ivy, and its growth not the start's");
                }
            }
        }
    }
}

/// The spread of a list, as its standard deviation.
fn deviation(values: &[f64]) -> f64 {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64).sqrt()
}

/// Measured, a Randomized landscape's trees differ: over three seeds of
/// three climates each landscape's tallest tree is at least 1.8 times its
/// shortest (before, every tree was 0.3 to 0.5 of the patch's size, so at
/// most 1.67 times, and mostly much less), their widths for their heights
/// differ by a standard deviation of 0.06 or more of their kind's
/// proportions (before, none: each was its kind's), and their trunks by
/// 30 points of Trunk width or more (before, all 100). And some of them
/// have their extras, and some ivy or vines.
#[test]
fn a_landscapes_trees_differ_in_height_width_and_trunk() {
    let (mut extras, mut ivy, mut vines) = (0, 0, 0);
    // (the ivy and vines counted over five seeds, the rest measured on three: a landscape's trees stand in groves of one kind, and since the
    // hills stand all over (land105) the temperate groves of these three seeds are birches and cherries, two beeches among them, which carry
    // ivy four times in ten)
    for seed in 1..=5u64 {
        for (climate, plants) in climates(seed, 100).into_iter().filter(|(c, _)| matches!(c, land::Climate::Temperate | land::Climate::Mediterranean | land::Climate::Tropical)) {
            let trees: Vec<&land::Planted> = plants.iter().filter(|p| p.kind.plant().category == Category::Tree && p.lift == 0).collect();
            let heights: Vec<f64> = trees.iter().map(|p| p.height).collect();
            let (low, high) = (heights.iter().cloned().fold(f64::MAX, f64::min), heights.iter().cloned().fold(0.0, f64::max));
            let aspects: Vec<f64> = trees.iter().map(|p| aspect(p)).collect();
            let girths: Vec<i32> = trees.iter().filter(|p| Tree::has_trunk(p.kind)).map(|p| p.girth).collect();
            let girth_span = girths.iter().max().unwrap() - girths.iter().min().unwrap();
            println!("{climate:?} seed {seed}: {} trees, {low} to {high} tall, widths deviate {:.3}, trunks {girth_span} apart", trees.len(), deviation(&aspects));
            if seed <= 3 {
                assert!(high >= 1.8 * low, "{climate:?}, seed {seed}: its trees are {low} to {high} tall");
                assert!(deviation(&aspects) >= 0.06, "{climate:?}, seed {seed}: its trees' widths deviate by {:.3}", deviation(&aspects));
                assert!(girth_span >= 30, "{climate:?}, seed {seed}: its trunks are {girth_span} apart");
            }
            extras += plants.iter().filter(|p| p.extras).count();
            ivy += trees.iter().filter(|p| p.ivy && p.kind != Kind::Kapok).count();
            vines += trees.iter().filter(|p| p.ivy && p.kind == Kind::Kapok).count();
        }
    }
    println!("{extras} with extras, {ivy} with ivy, {vines} with vines");
    assert!(extras >= 5 && ivy >= 1 && vines >= 1, "{extras} with extras, {ivy} with ivy, {vines} with vines");
}

/// Ivy or vines are on a tree nothing else grows on: no liana, orchid or
/// bracket fungus stands against a trunk that has them, which they would
/// grow through.
#[test]
fn nothing_else_grows_on_a_tree_with_ivy() {
    let mut clad = 0;
    for seed in 1..=4u64 {
        for (climate, plants) in climates(seed, 100).into_iter().filter(|(c, _)| matches!(c, land::Climate::Temperate | land::Climate::Tropical)) {
            let at = |p: &land::Planted| glam::DVec2::new(p.cell[0] as f64 + 0.5, p.cell[1] as f64 + 0.5);
            for tree in plants.iter().filter(|p| p.ivy) {
                clad += 1;
                let reach = 0.06 * tree.height * tree.girth as f64 / 100.0 + 8.0;
                let on = plants.iter().filter(|p| matches!(p.kind, Kind::Liana | Kind::Orchid | Kind::Bracket) && (at(p) - at(tree)).length() < reach).count();
                assert_eq!(on, 0, "{climate:?}, seed {seed}: {tree:?} has ivy and {on} plants on it");
            }
        }
    }
    assert!(clad >= 2, "{clad} trees with ivy or vines over eight landscapes");
}

/// The user, 2026-11-22: a slider for how far ivy has grown and how long
/// vines are. Randomize sets it for each tree it gives ivy or vines,
/// within realistic limits by its age (`land::ivy_growth`): never 0, the
/// barest start, and vines never 100, which hang to the ground through the
/// undergrowth; and not all alike. (Each is held to its kind's limits in
/// `every_planted_plant_is_within_its_kinds_limits`.)
#[test]
fn randomize_sets_how_far_each_trees_ivy_has_grown() {
    let mut grown: Vec<(Kind, i32)> = Vec::new();
    for seed in 1..=4u64 {
        for (_, plants) in climates(seed, 100).into_iter().filter(|(c, _)| matches!(c, land::Climate::Temperate | land::Climate::Tropical)) {
            grown.extend(plants.iter().filter(|p| p.ivy).map(|p| (p.kind, p.growth)));
        }
    }
    println!("{grown:?}");
    for (kind, growth) in &grown {
        let (least, most) = land::limits(*kind, &land::Ranges::default()).growth;
        assert!(least > crate::tree::GROWTH.0 && (*kind != Kind::Kapok || most < crate::tree::GROWTH.1), "{kind:?}: {least} to {most}");
        assert!((least..=most).contains(growth), "{kind:?}: {growth}");
    }
    let values: Vec<f64> = grown.iter().map(|(_, g)| *g as f64).collect();
    assert!(values.len() >= 4 && deviation(&values) >= 8.0, "{grown:?}");
}

/// Randomize's bananas grow in clumps of one to four stems, chosen by
/// each one's seed (`land::clump`), several of them clumps of more than
/// one, as a mat of bananas is; every other plant has the one stem. The
/// ground kept clear under a clump reaches out to its suckers.
#[test]
fn a_landscapes_bananas_grow_in_clumps_of_one_to_four_stems() {
    let mut counts = [0usize; 5];
    // (Six landscapes: how many bananas there are goes by where the trees stand, which the river and ponds move. Since the meanders of
    // land110 seeds 1 to 3 planted two bananas, a clump of three stems and a single, and seeds 4 to 6 two more, of two stems each; a
    // banana is one of three kinds under the jungle's trees, and some landscapes have none.)
    for seed in 1..=6u64 {
        for (climate, plants) in climates(seed, 100) {
            for p in &plants {
                if p.kind == Kind::Banana {
                    assert!((1..=4).contains(&p.stems), "{climate:?}, seed {seed}: {p:?}");
                    counts[p.stems as usize] += 1;
                } else {
                    assert_eq!(p.stems, 1, "{climate:?}, seed {seed}: {p:?}");
                }
            }
        }
    }
    assert!(counts[2..].iter().sum::<usize>() >= 3, "stems of the bananas: {counts:?}");
    let shares: Vec<i32> = (0..10_000u64).map(|seed| land::clump(seed.wrapping_mul(2_654_435_761) % (1 << 32))).collect();
    let share = |n: i32| shares.iter().filter(|s| **s == n).count() as f64 / shares.len() as f64;
    assert!((share(1) - 0.2).abs() < 0.03 && (share(2) - 0.35).abs() < 0.03 && (share(3) - 0.3).abs() < 0.03 && (share(4) - 0.15).abs() < 0.03, "{:?}", (1..=4).map(share).collect::<Vec<_>>());
}


/// A Randomized lawn `long` by `wide` of seed `seed`, its ground.
fn ground_of(long: f64, wide: f64, seed: u64) -> super::Ground {
    let lawn = land::settings(&super::tests::plain(long, wide));
    let spec = crate::spec::Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
    crate::spec::lawn_ground(&spec).unwrap()
}

/// The user, 2026-11-23: "Decreasing the 'Trees' slider in Randomization
/// settings for Landscape doesn't reduce the number of trees planted. It
/// remains high even at lower levels like 20%." Each group's slider is its
/// share of what 100 plants: at 50 and 20, half and a fifth of the trees,
/// bushes, flowers and fungi of 100, a plant or a tenth either way, over
/// three seeds, four climates and two sizes of lawn, the other sliders at
/// 100. Before, the room ran out at the top of the range: 216 by 144 had 10,
/// 7 and 5 trees at 100, 50 and 20 on seed 1, and 9 to 12 kapoks and
/// understorey at all three.
#[test]
fn each_plant_slider_plants_its_share_of_what_100_plants() {
    use land::Climate::*;
    let mut bad = Vec::new();
    for (long, wide) in [(216.0, 144.0), (400.0, 300.0)] {
        for seed in 1..=3u64 {
            let ground = ground_of(long, wide, seed);
            for climate in [Temperate, Mediterranean, Desert, Tropical] {
                let at = |set: fn(&mut land::Density, i32), d: i32| {
                    let mut density = land::Density::all(100);
                    set(&mut density, d);
                    land::planted(&ground, seed, density, climate, f64::INFINITY).kept
                };
                let sliders: [(&str, fn(&mut land::Density, i32), &[usize]); 4] = [("trees", |s, d| s.trees = d, &[0, 1]), ("bushes", |s, d| s.bushes = d, &[3]), ("flowers", |s, d| s.flowers = d, &[4, 5]), ("fungi", |s, d| s.fungi = d, &[6])];
                for (name, set, groups) in sliders {
                    let full = at(set, 100);
                    for d in [50, 20] {
                        let now = at(set, d);
                        for &g in groups {
                            let (n, of) = (now[g] as f64, full[g] as f64);
                            let wanted = of * d as f64 / 100.0;
                            if of > 0.0 && (n - wanted).abs() > (0.1 * of).max(1.0) {
                                bad.push(format!("{long} by {wide}, seed {seed}, {climate:?}, {name} at {d}: {n} {} of {of} at 100", land::GROUPS[g]));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The user, 2026-11-23: "The trees which do spawn are exactly the same
/// size, and there is no minimum or maximum tree height slider". On a lawn
/// 400 by 300 every tree was 0.17 to 0.56 of the patch's size, 59 to 194,
/// held to 130: most of them 130. Now Tree height's least is the least
/// sapling and its most, on a lawn large enough, the largest veteran: the
/// heights spread over the range, none outside it, few at its top; a
/// smaller lawn's in scale with it, its tallest shorter; and a range set
/// narrower holds them.
#[test]
fn trees_spread_over_the_tree_height_range() {
    use land::Climate::*;
    let tree = |p: &&land::Planted| p.kind.plant().category == Category::Tree && p.lift == 0 && land::jungle_heights(p.kind).is_none();
    for climate in [Temperate, Mediterranean, Tropical] {
        let (mut large, mut small) = (Vec::new(), Vec::new());
        for seed in 1..=3u64 {
            for (heights, long, wide) in [(&mut large, 400.0, 300.0), (&mut small, 180.0, 120.0)] {
                let plants = land::planted(&ground_of(long, wide, seed), seed, land::Density::all(100), climate, f64::INFINITY).plants;
                heights.extend(plants.iter().filter(tree).map(|p| p.height));
            }
        }
        let (least, most) = (crate::grass::TREE_HEIGHT.2 as f64, crate::grass::TREE_HEIGHT.3 as f64);
        let at_top = large.iter().filter(|h| **h >= most - 1.0).count() as f64 / large.len() as f64;
        let span = |h: &[f64]| (h.iter().cloned().fold(f64::MAX, f64::min), h.iter().cloned().fold(0.0, f64::max));
        let (low, high) = span(&large);
        println!("{climate:?}: 400 by 300, {} trees {low} to {high}, {:.0}% at {most}; 180 by 120, {:?}", large.len(), at_top * 100.0, span(&small));
        assert!(large.iter().chain(&small).all(|h| (least..=most).contains(h)), "{climate:?}: a tree outside {least} to {most}");
        assert!(high - low >= 0.6 * (most - least), "{climate:?}: 400 by 300, its trees {low} to {high}");
        assert!(at_top < 0.25, "{climate:?}: {:.0}% of the trees of 400 by 300 at {most}", at_top * 100.0);
    }
    // a range set narrower holds every tree, and a lower least gives small oaks and beeches
    let ranges = land::Ranges { tree: [50, 80], ..land::Ranges::default() };
    let plants = land::planted(&ground_of(400.0, 300.0, 1), 1, land::Density { ranges, ..land::Density::all(100) }, Temperate, f64::INFINITY).plants;
    assert!(plants.iter().filter(tree).all(|p| (50.0..=80.0).contains(&p.height)), "{:?}", plants.iter().filter(tree).map(|p| p.height).collect::<Vec<_>>());
    let low = land::Ranges { tree: [20, 130], ..land::Ranges::default() };
    let small_oaks = (1..=3u64).flat_map(|seed| land::planted(&ground_of(400.0, 300.0, seed), seed, land::Density { ranges: low, ..land::Density::all(100) }, Temperate, f64::INFINITY).plants).filter(|p| matches!(p.kind, Kind::Oak | Kind::Beech) && p.height < 60.0).count();
    assert!(small_oaks > 0, "no oak or beech under 60");
}
