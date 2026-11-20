//! Tests of the kinds phase 8 brought: the cacti and succulents, the fungi,
//! the small flowers and the climbing vine (docs/plan/plants.md Parts 2
//! and 3, and the user's requests of 2026-11-18). The plants there were
//! before them are pinned brick for brick in `core/tests/pinned.rs`.

use super::*;
use crate::spec::{build, Built, Form, Spec};
use std::collections::{HashMap, HashSet, VecDeque};

/// The kinds phase 8 brought, but the jungle's, which have tests of
/// their own (`tests_jungle`).
fn new_kinds() -> Vec<Kind> {
    PLANTS.iter().filter(|p| (29..47).contains(&p.salt)).map(|p| p.kind).collect()
}

fn spec_of(tree: Tree, height: f64, spread: f64) -> Spec {
    Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: spread, rise: Some(height), grain: 0, tree, ..Spec::default() }
}

fn grow(tree: Tree, height: f64, spread: f64) -> Built {
    build(&spec_of(tree, height, spread)).unwrap_or_else(|e| panic!("{:?} at {height} by {spread}: {e}", tree.kind))
}

/// Every cell a brick of `built` fills, with its colour number.
fn cells(built: &Built) -> HashMap<[i32; 3], u8> {
    let mut out = HashMap::new();
    for (b, shade) in built.bricks.iter().zip(&built.shades) {
        for c in b.cells() {
            out.insert(c, *shade);
        }
    }
    out
}

/// The pieces a build falls into, each as its cells, cells that touch at
/// a face, an edge or a corner being of one piece: a wedge's slope meets
/// the next brick at an edge.
fn pieces(cells: &HashMap<[i32; 3], u8>) -> Vec<Vec<[i32; 3]>> {
    pieces_by(cells, false)
}

/// [`pieces`], or with `faces` cells of one piece only where they share a
/// face: two heads whose wedges' tips meet at a corner are two heads.
fn pieces_by(cells: &HashMap<[i32; 3], u8>, faces: bool) -> Vec<Vec<[i32; 3]>> {
    let mut seen: HashSet<[i32; 3]> = HashSet::new();
    let mut out = Vec::new();
    for start in cells.keys() {
        if !seen.insert(*start) {
            continue;
        }
        let (mut piece, mut queue) = (vec![*start], VecDeque::from([*start]));
        while let Some(c) = queue.pop_front() {
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let n = [c[0] + dx, c[1] + dy, c[2] + dz];
                        if faces && dx * dx + dy * dy + dz * dz != 1 {
                            continue;
                        }
                        if cells.contains_key(&n) && seen.insert(n) {
                            piece.push(n);
                            queue.push_back(n);
                        }
                    }
                }
            }
        }
        out.push(piece);
    }
    out
}

/// Each new kind, with its own settings varied (a yucca and an aloe on a
/// trunk, troops of fungi, a vine on a post), builds at several sizes
/// and seeds, stands on the ground it is put on, and has no part floating
/// free: every piece of it reaches the ground, or for a bracket with no
/// stump the face it grows on.
#[test]
fn every_new_kind_builds_at_several_sizes_and_seeds_with_nothing_floating() {
    let mut cases: Vec<Tree> = new_kinds().into_iter().map(Tree::of).collect();
    cases.push(Tree { trunk: 60, ..Tree::of(Kind::Yucca) });
    cases.push(Tree { trunk: 100, ..Tree::of(Kind::Aloe) });
    cases.push(Tree { count: 7, ..Tree::of(Kind::FlyAgaric) });
    cases.push(Tree { count: 5, ..Tree::of(Kind::Chanterelle) });
    cases.push(Tree { count: 12, ..Tree::of(Kind::Porcini) });
    cases.push(Tree { extras: true, ..Tree::of(Kind::Bracket) });
    cases.push(Tree { climb: Climb::Post, ..Tree::of(Kind::Vine) });
    for tree in cases {
        let (height, spread) = Tree::usual_size(tree.kind);
        for (n, share) in [0.0, 0.5, 1.0].into_iter().enumerate() {
            let tall = (Tree::least_height(tree.kind).max(8.0) + (height - 8.0).max(0.0) * share).round();
            let wide = (spread * tall / height).round().max(LEAST_SPREAD);
            for seed in [1, 2 + n as u64] {
                let tree = Tree { seed, extras: tree.extras || seed % 2 == 0, ..tree };
                let built = grow(tree, tall, wide);
                let name = format!("{:?} of {} {:?} at {tall} by {wide}, seed {seed}", tree.kind, tree.count, tree.climb);
                assert!(built.bricks.len() > 10, "{name}: {} bricks", built.bricks.len());
                let face = (0.5 + wide).floor() as i32 - 1;
                // (a bracket with no stump grows on whatever it is set against, off the ground)
                let against = tree.kind == Kind::Bracket && !tree.extras;
                assert!(against || built.bricks.iter().map(|b| b.min[2]).min() == Some(0), "{name}: not on the ground");
                let all = cells(&built);
                for piece in pieces(&all) {
                    let held = if against { piece.iter().any(|c| c[1] >= face - 1) } else { piece.iter().any(|c| c[2] == 0) };
                    assert!(held, "{name}: a piece of {} cells floats, at {:?}", piece.len(), piece[0]);
                }
            }
        }
    }
}

/// One seed is one plant, on any number of threads, and another seed is
/// another.
#[test]
fn a_new_kind_is_one_plant_per_seed_and_another_for_another() {
    for kind in new_kinds() {
        let (height, spread) = Tree::usual_size(kind);
        let spec = spec_of(Tree { seed: 5, ..Tree::of(kind) }, (height * 0.6).round(), (spread * 0.6).round());
        let one = crate::spec::build_with(&spec, true, crate::par::Threads::ONE).unwrap();
        let many = crate::spec::build_with(&spec, true, crate::par::Threads::available()).unwrap();
        assert_eq!((&one.bricks, &one.shades), (&many.bricks, &many.shades), "{kind:?}: the threads changed it");
        let other = build(&Spec { tree: Tree { seed: 6, ..spec.tree }, ..spec.clone() }).unwrap();
        assert_ne!(one.bricks, other.bricks, "{kind:?}: two seeds gave one plant");
    }
}

/// The layer of cells at height `z` falls into how many separate patches.
fn patches(all: &HashMap<[i32; 3], u8>, z: i32) -> usize {
    let layer: HashMap<[i32; 3], u8> = all.iter().filter(|(c, _)| c[2] == z).map(|(c, s)| (*c, *s)).collect();
    pieces(&layer).len()
}

/// The saguaro is one column low down, and each arm ends higher than it
/// leaves the trunk: it turns up (plants.md 2.6).
#[test]
fn a_saguaro_is_one_trunk_and_its_arms_turn_up() {
    for seed in 1..4 {
        let tree = Tree { seed, count: 5, ..Tree::of(Kind::Saguaro) };
        let built = grow(tree, 120.0, 30.0);
        assert_eq!(patches(&cells(&built), 18), 1, "seed {seed}");
        let model = Model::new(&tree, DVec3::new(0.5, 0.5, 0.0), 120.0, 30.0);
        let arms: Vec<&Limb> = model.limbs.iter().filter(|l| l.level == 1).collect();
        assert_eq!(arms.len(), 5);
        for arm in arms {
            let (from, to) = (arm.path[0], *arm.path.last().unwrap());
            assert!(to.z > from.z + 10.0, "seed {seed}: an arm from {from} ends at {to}");
        }
    }
}

/// An organ pipe stands on many stems from the ground: its layer at 15%
/// of its height is in as many patches as it has stems, or three.
#[test]
fn an_organ_pipe_is_many_stems_from_the_ground() {
    for seed in 1..4 {
        let built = grow(Tree { seed, count: 9, ..Tree::of(Kind::OrganPipe) }, 90.0, 30.0);
        assert!(patches(&cells(&built), 14) >= 3, "seed {seed}");
    }
}

/// How far out the solid reaches from `middle` along the level way at
/// `angle`, to a tenth of a cell.
fn reach(model: &Model, middle: DVec3, angle: f64, most: f64) -> f64 {
    let way = DVec3::new(angle.cos(), angle.sin(), 0.0);
    let (mut inside, mut outside) = (0.0, most);
    while outside - inside > 0.1 {
        let mid = (inside + outside) / 2.0;
        if model.eval(middle + way * mid) < 0.0 {
            inside = mid;
        } else {
            outside = mid;
        }
    }
    inside
}

/// A barrel's outline round its middle, sampled at 720 angles, has as its
/// strongest frequency its rib count, as many as its girth has room for,
/// and its grooves are a cell deep or more (plants.md 2.1.3 and 2.6).
#[test]
fn ribs_are_as_many_as_fit_and_a_cell_deep() {
    for (count, spread) in [(21, 16.0), (40, 12.0), (12, 9.0)] {
        let tree = Tree { count, fullness: 0, ..Tree::of(Kind::Barrel) };
        let model = Model::new(&tree, DVec3::ZERO, 30.0, spread);
        let middle = DVec3::Z * 30.0 * 0.45;
        // (the middle of five heights a cell apart at each angle: an areole's wool stands out at one height of a crest, and every other crest's at another)
        let r: Vec<f64> = (0..720).map(|k| { let mut at: Vec<f64> = (-2..=2).map(|z| reach(&model, middle + DVec3::Z * z as f64, TAU * k as f64 / 720.0, spread + 4.0)).collect(); at.sort_by(f64::total_cmp); at[2] }).collect();
        let strength = |n: usize| {
            let (c, s) = r.iter().enumerate().fold((0.0, 0.0), |(c, s), (k, v)| (c + v * (TAU * (n * k) as f64 / 720.0).cos(), s + v * (TAU * (n * k) as f64 / 720.0).sin()));
            (c * c + s * s).sqrt()
        };
        let ribs = (count as usize).min(succulent::most_ribs(spread));
        let strongest = (2..60).max_by(|a, b| strength(*a).total_cmp(&strength(*b))).unwrap();
        assert_eq!(strongest, ribs, "{count} ribs asked on a barrel of {spread}");
        let (hi, lo) = (r.iter().cloned().fold(0.0, f64::max), r.iter().cloned().fold(f64::MAX, f64::min));
        assert!(hi - lo >= 1.0, "grooves {} deep", hi - lo);
    }
}

/// A prickly pear's pads are flat: each is a flattened ball at least
/// three times as wide as it is thick.
#[test]
fn a_prickly_pears_pads_are_flat() {
    let model = Model::new(&Tree { seed: 3, ..Tree::of(Kind::PricklyPear) }, DVec3::ZERO, 40.0, 30.0);
    let pads: Vec<DVec3> = model.parts.iter().filter_map(|p| match p.shape { Shape::Disc { inv, .. } if p.shade != TOP => Some(1.0 / inv), _ => None }).collect();
    assert!(pads.len() >= 4, "{} pads", pads.len());
    assert!(pads.iter().all(|r| r.max_element() >= 3.0 * r.min_element()), "{pads:?}");
}

/// The leaves of a rosette leave its heart a golden angle apart, as the
/// seeds of a head do.
#[test]
fn rosette_leaves_are_a_golden_angle_apart() {
    for kind in [Kind::Agave, Kind::Aloe, Kind::Yucca] {
        let model = Model::new(&Tree::of(kind), DVec3::ZERO, 40.0, 30.0);
        let ways: Vec<f64> = model.limbs.iter().filter(|l| l.level == 1).map(|l| { let d = l.path[1] - l.path[0]; d.y.atan2(d.x) }).collect();
        assert!(ways.len() > 8, "{kind:?}");
        for w in ways.windows(2) {
            let turn = (w[1] - w[0]).rem_euclid(TAU);
            assert!((turn - GOLDEN_ANGLE).abs() < 0.15, "{kind:?}: leaves {turn} apart");
        }
    }
}

/// The agave and the yucca are not one plant in bricks (plants.md 2.1.4):
/// the agave's leaves are toothed and spined, and broader.
#[test]
fn agave_and_yucca_are_not_one_plant() {
    let agave = grow(Tree::of(Kind::Agave), 40.0, 32.0);
    let yucca = grow(Tree::of(Kind::Yucca), 40.0, 32.0);
    let count = |b: &Built, wanted: u8| b.shades.iter().filter(|s| **s == wanted).count();
    assert!(count(&agave, EXTRA) > 30 && count(&yucca, EXTRA) == 0);
    let leafy = |b: &Built| cells(b).values().filter(|s| matches!(**s, LEAF | LEAF_DARK | LEAF_LIGHT)).count() as f64;
    // (per leaf: a yucca starts with 34, an agave with 30)
    assert!(leafy(&yucca) / 34.0 < 0.6 * leafy(&agave) / 30.0);
}

/// The candelabra has no areoles, and its branches pinch at their joints.
#[test]
fn the_candelabra_has_no_areoles_and_segmented_branches() {
    let tree = Tree { seed: 2, ..Tree::of(Kind::Candelabra) };
    assert!(!grow(tree, 110.0, 40.0).shades.contains(&TOP));
    let model = Model::new(&tree, DVec3::ZERO, 110.0, 40.0);
    for branch in model.limbs.iter().filter(|l| l.level == 1) {
        let widest = branch.radius.iter().cloned().fold(0.0, f64::max);
        assert!(branch.radius[..branch.radius.len() - 1].iter().any(|r| *r < widest * 0.8), "{:?}", branch.radius);
    }
}

/// A yucca or an aloe with Trunk stands on a trunk that forks, with a
/// rosette at each tip: a Joshua tree and a quiver tree.
#[test]
fn a_yucca_or_an_aloe_on_a_trunk_forks_into_rosettes() {
    for kind in [Kind::Yucca, Kind::Aloe] {
        let model = Model::new(&Tree { trunk: 80, ..Tree::of(kind) }, DVec3::ZERO, 80.0, 30.0);
        assert!(model.forks.len() >= 3, "{kind:?}: {} forks", model.forks.len());
        let built = grow(Tree { trunk: 80, ..Tree::of(kind) }, 80.0, 30.0);
        let all = cells(&built);
        // bark low down and leaves only high up
        assert!(all.iter().filter(|(c, _)| c[2] < 20).all(|(_, s)| *s == TRUNK), "{kind:?}");
        assert!(all.iter().any(|(c, s)| c[2] > 50 && matches!(*s, LEAF | LEAF_DARK | LEAF_LIGHT)), "{kind:?}");
    }
}

/// A fly agaric has white warts on its cap, and a ring and a volva.
#[test]
fn a_fly_agaric_has_warts_a_ring_and_a_volva() {
    let built = grow(Tree { fullness: 50, ..Tree::of(Kind::FlyAgaric) }, 30.0, 14.0);
    let count = |wanted: u8| built.shades.iter().filter(|s| **s == wanted).count();
    assert!(count(TOP) > 10 && count(STAR) > 10, "{} warts, {} ring and volva", count(TOP), count(STAR));
    // the foot swells into its bulb
    let all = cells(&built);
    let wide = |z: i32| all.keys().filter(|c| c[2] == z).map(|c| c[0]).max().unwrap() - all.keys().filter(|c| c[2] == z).map(|c| c[0]).min().unwrap();
    assert!(wide(1) > wide(8), "foot {} and stem {}", wide(1), wide(8));
}

/// A cap opens as its stage rises: its height over its radius falls
/// (plants.md 3.6). The stage is each mushroom's own (see `fungus::troop`).
#[test]
fn a_cap_opens_as_its_stage_rises() {
    for (name, cap) in [("domed", fungus::tests_cap(0)), ("bun", fungus::tests_cap(1))] {
        let shares: Vec<f64> = (0..=10).map(|k| { let c = cap(20.0, k as f64 / 10.0); (c.top(0.0) - c.under(0.0)) / c.r }).collect();
        assert!(shares.windows(2).all(|w| w[1] <= w[0] + 1e-9), "{name}: {shares:?}");
        assert!(shares[10] < shares[0] * 0.6, "{name}: {shares:?}");
    }
}

/// A porcini's stem is fat: a third of its cap's width or more.
#[test]
fn a_porcini_is_fat_stemmed() {
    let all = cells(&grow(Tree { bend: 80, ..Tree::of(Kind::Porcini) }, 24.0, 14.0));
    let span = |z: i32| { let xs: Vec<i32> = all.keys().filter(|c| c[2] == z).map(|c| c[0]).collect(); (xs.iter().max().unwrap() - xs.iter().min().unwrap() + 1) as f64 };
    let top = all.keys().map(|c| c[2]).max().unwrap();
    let cap = (0..=top).map(span).fold(0.0, f64::max);
    let stem = span((top as f64 * 0.45) as i32);
    assert!(stem / cap >= 0.33, "stem {stem} under a cap {cap}");
}

/// Seen from below, a large cap's underside is its gills.
#[test]
fn the_underside_can_be_seen() {
    let all = cells(&grow(Tree { bend: 80, ..Tree::of(Kind::FlyAgaric) }, 40.0, 20.0));
    let (mut columns, mut gilled) = (0, 0);
    for x in -14..=14 {
        for y in -14..=14 {
            let r = ((x * x + y * y) as f64).sqrt();
            if !(8.0..=16.0).contains(&r) {
                continue;
            }
            if let Some((_, shade)) = all.iter().filter(|(c, _)| c[0] == x && c[1] == y).min_by_key(|(c, _)| c[2]) {
                columns += 1;
                gilled += (*shade == EXTRA) as usize;
            }
        }
    }
    assert!(columns > 100 && gilled * 2 > columns, "{gilled} of {columns}");
}

/// A bracket with no stump keeps to its side of the face it grows on, and
/// meets it.
#[test]
fn a_bracket_is_flat_against_its_host() {
    let all = cells(&grow(Tree::of(Kind::Bracket), 30.0, 16.0));
    let most = all.keys().map(|c| c[1]).max().unwrap();
    assert_eq!(most, 15, "it reaches y {most}, and the face is at 16.5");
    assert!(all.keys().filter(|c| c[1] == most).count() > 20);
}

/// Each fungus starts at about its real size beside a player, who stands
/// 25 microbricks tall (the user, 2026-11-18, finding them far too
/// large): no taller than a player's shin, its cap under nine microbricks
/// across, and still a mushroom and not a lump: built at that size it is
/// some dozens of bricks, as tall as asked, with its cap in another colour
/// from its stem.
#[test]
fn a_fungus_starts_at_its_real_size_beside_a_player() {
    const PLAYER: f64 = 25.0;
    for kind in Category::Fungi.kinds() {
        let (height, spread) = Tree::usual_size(kind);
        assert!((Tree::least_height(kind)..=PLAYER * 0.4).contains(&height), "{kind:?} starts {height} tall");
        assert!(spread >= Tree::least_spread(kind) && spread * 2.0 <= 9.0, "{kind:?} starts {spread} to a side");
        for seed in 1..4 {
            let built = grow(Tree { seed, ..Tree::of(kind) }, height, spread);
            let all = cells(&built);
            let tall = all.keys().map(|c| c[2]).max().unwrap() + 1;
            let colours: HashSet<u8> = all.values().copied().collect();
            assert!(all.len() >= 20 && (tall as f64 - height).abs() <= 2.0 && colours.len() >= 2, "{kind:?} seed {seed}: {} cells, {tall} tall, {} colours", all.len(), colours.len());
        }
    }
}

/// How many works on its own (the user, 2026-11-19): Count N at the
/// kind's usual size and dot gives N mushrooms, each a piece of its own
/// with no cap touching another, the troop spreading wider than its dot
/// when it must; and the caps are a gap clear of one another as placed.
#[test]
fn how_many_gives_that_many_mushrooms_with_no_caps_touching() {
    for kind in [Kind::FlyAgaric, Kind::Porcini, Kind::Chanterelle] {
        let (height, spread) = Tree::usual_size(kind);
        for count in [1, 5, 12, 30] {
            for seed in 1..4 {
                let tree = Tree { seed, count, ..Tree::of(kind) };
                let mut g = Grown { parts: Vec::new(), limbs: Vec::new(), forks: Vec::new(), numbers: crate::pattern::Numbers(seed) };
                let placed = fungus::troop(&mut g, &tree, height, spread, true);
                assert_eq!(placed.len(), count as usize);
                for (i, a) in placed.iter().enumerate() {
                    for b in &placed[..i] {
                        let apart = (a.foot + a.lean).truncate().distance((b.foot + b.lean).truncate());
                        assert!(apart >= (a.cap + b.cap) * 1.15 + 2.0 - 1e-9, "{kind:?} of {count}, seed {seed}: caps of {} and {} {apart} apart", a.cap, b.cap);
                    }
                }
                if count <= 12 {
                    let built = grow(tree, height, spread);
                    let found = pieces(&cells(&built)).len();
                    assert_eq!(found, count as usize, "{kind:?} of {count}, seed {seed}: {found} pieces");
                }
            }
        }
    }
}

/// A troop's stages vary: each mushroom has its own, near the troop's,
/// so a troop has buttons beside open caps; and a troop's own stage
/// differs from seed to seed. The chanterelle, whose bend is its margin's
/// waviness and not a stage, keeps the bend asked for.
#[test]
fn stages_vary_within_a_troop() {
    let stages = |kind: Kind, seed: u64| {
        let tree = Tree { seed, count: 12, ..Tree::of(kind) };
        let mut g = Grown { parts: Vec::new(), limbs: Vec::new(), forks: Vec::new(), numbers: crate::pattern::Numbers(seed) };
        let (height, spread) = Tree::usual_size(kind);
        fungus::troop(&mut g, &tree, height, spread, kind != Kind::Chanterelle).into_iter().map(|o| o.stage).collect::<Vec<f64>>()
    };
    let mut means = Vec::new();
    for seed in 1..8 {
        let s = stages(Kind::FlyAgaric, seed);
        let (lo, hi) = (s.iter().cloned().fold(1.0, f64::min), s.iter().cloned().fold(0.0, f64::max));
        assert!(hi - lo > 0.08 && hi - lo < 0.7, "seed {seed}: stages {s:?}");
        means.push(s.iter().sum::<f64>() / s.len() as f64);
    }
    assert!(means.iter().cloned().fold(0.0, f64::max) - means.iter().cloned().fold(1.0, f64::min) > 0.2, "{means:?}");
    assert!(stages(Kind::Chanterelle, 3).iter().all(|s| (*s - Tree::of(Kind::Chanterelle).bend as f64 / 100.0).abs() < 1e-9));
}

/// A fly agaric 250 tall builds in a few seconds and in under 200,000
/// bricks: its cap is a shell over a hollow. The plan asked for two
/// seconds and 150,000 (plants.md 3.6), which a cap 234 microbricks across
/// cannot meet: its two faces are some 86,000 cells, each a brick or a
/// wedge. Measured 2026-11-18: 161,818 bricks in 4.2 s alone, with the
/// gills held to a few cells deep (they were 256,000 bricks).
#[test]
#[cfg(not(debug_assertions))]
fn a_giant_mushroom_builds_in_a_few_seconds() {
    let spec = spec_of(Tree::of(Kind::FlyAgaric), 250.0, 117.0);
    let at = std::time::Instant::now();
    let built = build(&spec).unwrap();
    let took = at.elapsed();
    println!("a fly agaric 250 tall: {} bricks in {took:?}", built.bricks.len());
    assert!(built.bricks.len() < 200_000 && took.as_secs_f64() < 8.0, "{} bricks in {took:?}", built.bricks.len());
}

/// A new kind at its usual size builds in about a second, as a tree a
/// hundred tall does (see `a_tree_a_hundred_tall_builds_in_about_a_second`).
#[test]
#[cfg(not(debug_assertions))]
fn a_new_kind_builds_in_about_a_second() {
    for kind in new_kinds() {
        let (height, spread) = Tree::usual_size(kind);
        let spec = spec_of(Tree::of(kind), height, spread);
        let least = (0..3).map(|_| { let at = std::time::Instant::now(); crate::spec::build_with(&spec, true, crate::par::Threads::ONE).unwrap(); at.elapsed() }).min().unwrap();
        assert!(least.as_secs_f64() < 2.5, "{kind:?} took {least:?}");
    }
}

/// Small flowers are built as the user builds them (`small`): stems one
/// cell thick, heads one or two cells thick and two to four across.
#[test]
fn small_flowers_are_the_size_of_the_users() {
    for kind in [Kind::Daisy, Kind::Daffodil, Kind::Tulip, Kind::Peony, Kind::Petunia, Kind::Bed] {
        assert!(small::is_small(kind, 19.0) && !small::is_small(kind, 20.0), "{kind:?}");
        for seed in 1..3 {
            let built = grow(Tree { seed, ..Tree::of(kind) }, 12.0, 8.0);
            let all = cells(&built);
            assert!(all.keys().map(|c| c[2]).max().unwrap() <= 14, "{kind:?}: too tall");
            // each head on its own: the heads' colours in pieces, each a few cells across
            let heads: HashMap<[i32; 3], u8> = all.iter().filter(|(_, s)| matches!(**s, TOP | EXTRA | STAR)).map(|(c, s)| (*c, *s)).collect();
            for head in pieces_by(&heads, true) {
                let span = |k: usize| head.iter().map(|c| c[k]).max().unwrap() - head.iter().map(|c| c[k]).min().unwrap() + 1;
                assert!(span(0) <= 4 && span(1) <= 4 && span(2) <= 4, "{kind:?} seed {seed}: a head {} by {} by {}", span(0), span(1), span(2));
            }
            // stems a cell thick: no stem cell has a stem cell beside it at its own height
            let stems: HashSet<[i32; 3]> = all.iter().filter(|(_, s)| **s == TRUNK).map(|(c, _)| *c).collect();
            assert!(stems.iter().all(|c| !stems.contains(&[c[0] + 1, c[1], c[2]]) && !stems.contains(&[c[0], c[1] + 1, c[2]])), "{kind:?} seed {seed}");
        }
    }
    // a small sunflower's heads face sideways, one cell thick and four or five across, a two by two middle in each
    assert!(small::is_small(Kind::Sunflower, 31.0) && !small::is_small(Kind::Sunflower, 32.0));
    let all = cells(&grow(Tree { count: 5, ..Tree::of(Kind::Sunflower) }, 24.0, 12.0));
    let heads: HashMap<[i32; 3], u8> = all.iter().filter(|(_, s)| matches!(**s, TOP | EXTRA | STAR)).map(|(c, s)| (*c, *s)).collect();
    // (a head is a piece with its middle in it: a paler tip at a petal's corner may touch its head at an edge alone, and is a piece of its own)
    let found: Vec<Vec<[i32; 3]>> = pieces_by(&heads, true).into_iter().filter(|h| h.iter().filter(|c| heads[*c] == STAR).count() >= 3).collect();
    assert!(found.len() >= 4, "{} heads", found.len());
    for head in found {
        let span = |k: usize| head.iter().map(|c| c[k]).max().unwrap() - head.iter().map(|c| c[k]).min().unwrap() + 1;
        let (thin, wide) = (span(0).min(span(1)), span(0).max(span(1)));
        assert!(thin <= 2 && (3..=6).contains(&wide) && (3..=6).contains(&span(2)), "a head {} by {} by {}", span(0), span(1), span(2));
    }
}

/// A vine on a wall keeps to the wall's face, and spreads as it climbs, as
/// the user's does; one on a post has the post under it, from the ground.
#[test]
fn a_vine_climbs_its_wall_or_its_post() {
    let all = cells(&grow(Tree::of(Kind::Vine), 80.0, 30.0));
    let ys: Vec<i32> = all.keys().map(|c| c[1]).collect();
    assert!(ys.iter().max().unwrap() - ys.iter().min().unwrap() <= 4, "{} to {} deep", ys.iter().min().unwrap(), ys.iter().max().unwrap());
    let wide = |from: i32, to: i32| { let xs: Vec<i32> = all.keys().filter(|c| (from..to).contains(&c[2])).map(|c| c[0]).collect(); xs.iter().max().unwrap() - xs.iter().min().unwrap() };
    assert!(wide(48, 64) > 3 * wide(0, 8), "{} wide at its foot, {} up high", wide(0, 8), wide(48, 64));
    let post = cells(&grow(Tree { climb: Climb::Post, ..Tree::of(Kind::Vine) }, 80.0, 30.0));
    let wood: HashSet<i32> = post.iter().filter(|(_, s)| **s == LIMB).map(|(c, _)| c[2]).collect();
    assert!((0..76).all(|z| wood.contains(&z)), "the post has gaps");
}

/// Each new kind and setting is written to a save and read back as it was.
#[test]
fn a_new_kinds_settings_survive_a_save() {
    use crate::report::{parse_spec, spec_text};
    let mut trees: Vec<Tree> = new_kinds().into_iter().map(|kind| Tree { seed: 9, fullness: 33, count: Tree::count_range(kind).1, bend: 71, extras: true, ..Tree::of(kind) }).collect();
    trees.push(Tree { trunk: 45, ..Tree::of(Kind::Yucca) });
    trees.push(Tree { trunk: 100, ..Tree::of(Kind::Aloe) });
    trees.push(Tree { climb: Climb::Post, ..Tree::of(Kind::Vine) });
    for tree in trees {
        let spec = spec_of(tree, 30.0, 10.0);
        let text = spec_text(&spec);
        assert_eq!(parse_spec(&text).unwrap().tree, tree, "{text}");
    }
    // a save's line of how fungi stood, taken out, is read and set aside: a clump or a fairy ring opens as a troop
    for old in OLD_GROUPS {
        assert_eq!(parse_spec(&format!("tree = chanterelle,3,40,6\nfungus = {old}")).unwrap().tree, Tree { seed: 3, fullness: 40, count: 6, ..Tree::of(Kind::Chanterelle) });
    }
    assert!(!spec_text(&spec_of(Tree::of(Kind::FlyAgaric), 7.0, 3.0)).contains("fungus ="));
    // the lines are written for the kinds that have them only
    let oak = spec_text(&spec_of(Tree::of(Kind::Oak), 30.0, 10.0));
    assert!(!oak.contains("trunk =") && !oak.contains("fungus =") && !oak.contains("vine ="));
    assert!(parse_spec("tree = chanterelle\nfungus = heap").is_err() && parse_spec("tree = vine\nvine = fence").is_err());
}

/// The six kinds the user took out (2026-11-19), five fungi and the
/// echeveria, are gone from the lists, and a save that names one still
/// opens, as the kept kind nearest it, with the rest of its settings (a
/// count held to what the kept kind may have), and is written back by
/// that kind's word.
#[test]
fn a_save_naming_a_kind_taken_out_opens_as_the_nearest_kept_one() {
    use crate::report::{parse_spec, spec_text};
    for (kind, word) in RETIRED {
        assert!(!KINDS.iter().any(|k| k.1 == word), "{word} is still offered");
        let spec = parse_spec(&format!("form = tree\ntree = {word},7,30,4,20\nfungus = ring\npoints = 0.5,0.5,0\nrise = 8\nradius = 3")).unwrap();
        let (least, most) = Tree::count_range(kind);
        assert_eq!(spec.tree, Tree { seed: 7, fullness: 30, count: 4.clamp(least, most), bend: 20, ..Tree::of(kind) }, "{word}");
        assert!(spec_text(&spec).contains(&format!("tree = {},7,", kind.plant().word)));
        assert!(!build(&spec).unwrap().bricks.is_empty());
    }
    assert_eq!(RETIRED.map(|r| r.0), [Kind::Porcini, Kind::Porcini, Kind::Porcini, Kind::Porcini, Kind::Chanterelle, Kind::Aloe]);
    assert_eq!(Category::Succulent.kinds().collect::<Vec<_>>(), [Kind::Yucca, Kind::Saguaro, Kind::OrganPipe, Kind::Barrel, Kind::Candelabra, Kind::PricklyPear, Kind::Agave, Kind::Aloe]);
    assert_eq!(Category::Fungi.kinds().collect::<Vec<_>>(), [Kind::FlyAgaric, Kind::Porcini, Kind::Chanterelle, Kind::Bracket]);
}
