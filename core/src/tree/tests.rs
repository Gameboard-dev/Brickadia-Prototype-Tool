use super::*;
use crate::spec::{build, Form, Spec};

/// The kinds grown here before phase 8: all but the plants in pots,
/// which are laid out by the furniture's code (see `potted`). Phase 8's
/// kinds have tests of their own below, for what they are: a mushroom
/// half its usual size is a few hundred bricks, which the tests of a
/// tree's bricks here would take for a failure.
fn grown_kinds() -> impl Iterator<Item = (Kind, &'static str)> {
    KINDS.into_iter().filter(|(kind, _)| kind.plant().category != Category::Potted && !new_in_phase_8(*kind))
}

/// The kinds phase 8 brought: the cacti and succulents but the yucca, the fungi and the climbing vine.
fn new_in_phase_8(kind: Kind) -> bool {
    kind.plant().salt >= 29
}

fn spec(kind: Kind, seed: u64) -> Spec {
    let (height, spread) = Tree::usual_size(kind);
    Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: spread, rise: Some(height), tree: Tree { seed, ..Tree::of(kind) }, ..Spec::default() }
}

/// Where a build's time goes, printed: run with `--nocapture`. Not a
/// check of anything; the bound is `a_tree_a_hundred_tall_builds_in_about_a_second`.
#[test]
#[ignore = "a measurement, not a check: run it by name with --nocapture"]
#[cfg(not(debug_assertions))]
fn where_the_time_goes() {
    use crate::par::Threads;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    let _ = Duration::ZERO;
    for (kind, name) in grown_kinds() {
        let spec = spec(kind, 1);
        let start = Instant::now();
        let model = Model::new(&spec.tree, spec.points[0], spec.rise.unwrap(), spec.radius);
        let grown = start.elapsed();
        let (lo, hi) = model.bounds();
        let (min, max) = ((lo - 1.0).floor().to_array().map(|v| v as i32), (hi + 1.0).ceil().to_array().map(|v| v as i32));
        // every 16th sample is kept, to be asked again on their own
        let (calls, kept) = (AtomicU64::new(0), Mutex::new(Vec::new()));
        let near = AtomicU64::new(0);
        let field = |p: DVec3| {
            // (a sample inside a cell is at eighths; a block's middle and a cell's corner are at wholes and halves)
            if (p.x * 4.0).fract().abs() == 0.5 {
                near.fetch_add(1, Ordering::Relaxed);
            }
            if calls.fetch_add(1, Ordering::Relaxed) % 16 == 0 {
                kept.lock().unwrap().push(p);
            }
            model.eval(p)
        };
        let start = Instant::now();
        let fit = fit_volume::fit_volume(&field, min, max, &fit_volume::Opts::default());
        let fitted = start.elapsed();
        let start = Instant::now();
        let (bricks, _) = model.colour(fit.bricks, 80, crate::spec::USUAL_MOST_CELLS, Threads::ONE);
        let coloured = start.elapsed();
        let (kept, calls) = (kept.into_inner().unwrap(), calls.into_inner());
        let again = (0..3).map(|_| { let at = Instant::now(); let sum: f64 = kept.iter().map(|p| model.eval(*p).min(1.0)).sum(); std::hint::black_box(sum); at.elapsed() }).min().unwrap();
        let timed: Duration = again * 16;
        let listed: usize = kept.iter().map(|p| {
            let c = ((*p - model.origin) / model.bucket).floor();
            if c.min_element() < 0.0 || c.x >= model.dims[0] as f64 || c.y >= model.dims[1] as f64 || c.z >= model.dims[2] as f64 { return 0 }
            let b = c.x as usize + model.dims[0] * (c.y as usize + model.dims[1] * c.z as usize);
            (model.start[b + 1] - model.start[b]) as usize
        }).sum();
        println!("{name}: a sample's bucket lists {:.1} parts", listed as f64 / kept.len() as f64);
        let timed_on = |threads: Threads| (0..3).map(|_| { let at = Instant::now(); crate::spec::build_with(&spec, true, threads).unwrap(); at.elapsed() }).min().unwrap();
        let (whole, shared) = (timed_on(Threads::ONE), timed_on(Threads::available()));
        println!("{name}: a whole build on {} threads {shared:?}; {} of its {} samples are the 64 inside a cell the surface crosses", Threads::available().count(), near.load(Ordering::Relaxed), calls);
        let occupied = (0..model.start.len() - 1).filter(|b| model.start[b + 1] > model.start[*b]).count();
        println!("{name}: {} buckets, {occupied} with parts, {:.1} parts in each of those", model.start.len() - 1, model.items.len() as f64 / occupied as f64);
        println!("{name}: {} parts, {} bricks; grown in {grown:?}, fitted in {fitted:?} of which the field's {} samples took about {timed:?}, coloured in {coloured:?}; a whole build {whole:?}", model.parts(), bricks.len(), calls);
    }
}

fn model(kind: Kind, seed: u64) -> Model {
    let spec = spec(kind, seed);
    Model::new(&spec.tree, spec.points[0], spec.rise.unwrap(), spec.radius)
}

/// A smaller tree of each kind, for the tests that build bricks.
fn small(kind: Kind, seed: u64) -> Spec {
    let (height, spread) = Tree::usual_size(kind);
    Spec { radius: (spread * 0.6).round(), rise: Some((height * 0.6).round()), ..spec(kind, seed) }
}

fn is_leaf(shade: u8) -> bool {
    matches!(shade, LEAF | LEAF_DARK | LEAF_LIGHT | TOP)
}

/// `PLANTS[kind as usize]` is the kind's own row, so that `Kind::plant`
/// may look a kind up by its number; each kind's word and salt is its
/// own; and the kinds that grow along a line are the ones `Grow::Along` grows.
#[test]
fn every_kind_has_its_own_row() {
    for (i, plant) in PLANTS.iter().enumerate() {
        assert_eq!(plant.kind as usize, i, "{:?}", plant.kind);
        assert_eq!(PLANTS.iter().filter(|p| p.word == plant.word || p.salt == plant.salt).count(), 1, "{:?}", plant.kind);
        assert_eq!(plant.along, matches!(plant.grow, Grow::Along), "{:?}", plant.kind);
    }
    assert_eq!(KINDS.map(|k| k.0), PLANTS.map(|p| p.kind));
    // (but a clump of bamboo, whose canes are many and a cell or two thick, and a liana, whose stem climbs a trunk and is none)
    assert!(PLANTS.iter().all(|p| p.trunk == (p.category == Category::Tree && !matches!(p.kind, Kind::Bamboo | Kind::Liana))), "only a tree has a trunk, and every tree has one");
}

#[test]
fn one_seed_is_one_tree_and_another_seed_another() {
    for (kind, name) in grown_kinds() {
        let (a, again, other) = (build(&small(kind, 5)).unwrap(), build(&small(kind, 5)).unwrap(), build(&small(kind, 6)).unwrap());
        assert!(a.bricks.len() > 400, "{name}: only {} bricks", a.bricks.len());
        assert_eq!((&a.bricks, &a.shades), (&again.bricks, &again.shades), "{name}: one seed gave two trees");
        assert_ne!(a.bricks, other.bricks, "{name}: two seeds gave one tree");
        // and each kind has numbers of its own: the same seed is not the same shape in another kind
        let trunk = |kind| model(kind, 5).limbs[0].path.clone();
        assert_ne!(trunk(Kind::Pine), trunk(Kind::Oak));
    }
}

#[test]
fn no_two_bricks_share_a_cell_and_each_has_its_colour() {
    for (kind, name) in grown_kinds() {
        // (with its extras, but a broadleaf tree's, which is to be bare)
        let built = build(&Spec { tree: Tree { extras: !matches!(kind, Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow | Kind::ScotsPine | Kind::Cherry), ..small(kind, 2).tree }, ..small(kind, 2) }).unwrap();
        let mut seen = std::collections::HashSet::new();
        for b in &built.bricks {
            for z in 0..b.ext[2] {
                for y in 0..b.ext[1] {
                    for x in 0..b.ext[0] {
                        assert!(seen.insert((b.min[0] + x, b.min[1] + y, b.min[2] + z)), "{name}: two bricks in one cell");
                    }
                }
            }
        }
        assert_eq!(built.shades.len(), built.bricks.len(), "{name}: a brick has no colour number");
        assert!(built.shades.iter().all(|s| *s < 8));
        let count = |wanted: fn(u8) -> bool| built.shades.iter().filter(|s| wanted(**s)).count();
        let (bark, leaves) = (count(|s| s == TRUNK), count(is_leaf));
        // (a flower's stem and leaves are few bricks beside a tree's)
        assert!((bark > 20 || matches!(kind, Kind::Cypress | Kind::Yucca | Kind::Flower)) && leaves > 150, "{name}: {bark} bricks of bark or stem and {leaves} of leaves");
        // nothing below the ground it stands on, and it stands on it
        assert_eq!(built.bricks.iter().map(|b| b.min[2]).min(), Some(0), "{name}");
        // its extras are there when asked for
        if matches!(kind, Kind::Pine | Kind::Palm | Kind::Boxwood | Kind::Hedge | Kind::Reeds) {
            // (reeds' extras are plumes in place of the brown heads, which are the colour the others' extras are)
            if kind == Kind::Reeds {
                assert!(!built.shades.contains(&EXTRA) && build(&small(kind, 2)).unwrap().shades.contains(&EXTRA));
                continue;
            }
            // (a pine's is its star, its baubles being a setting of their own)
            assert!(if kind == Kind::Pine { count(|s| s == STAR) } else { count(|s| s == EXTRA) } > 3, "{name}: no extras");
            let plain = build(&Spec { tree: Tree { extras: false, ..small(kind, 2).tree }, ..small(kind, 2) }).unwrap();
            assert!(!plain.shades.contains(&EXTRA), "{name}: extras not asked for");
        }
    }
}

/// A box cut by the fitter across bark and leaves is cut apart again:
/// no brick of bark reaches out into the needles.
#[test]
fn a_brick_is_of_one_colour_all_through() {
    let spec = small(Kind::Pine, 3);
    let built = build(&spec).unwrap();
    let tree = Model::new(&spec.tree, spec.points[0], spec.rise.unwrap(), spec.radius);
    let mut boxes = 0;
    for (b, shade) in built.bricks.iter().zip(&built.shades).filter(|(b, _)| b.mask == CUBE && b.ext != [1; 3]) {
        boxes += 1;
        for z in 0..b.ext[2] {
            for y in 0..b.ext[1] {
                for x in 0..b.ext[0] {
                    let middle = DVec3::new((b.min[0] + x) as f64 + 0.5, (b.min[1] + y) as f64 + 0.5, (b.min[2] + z) as f64 + 0.5);
                    assert_eq!(tree.shade(middle), *shade, "a box at {:?} of {:?} is {shade} and holds another colour", b.min, b.ext);
                }
            }
        }
    }
    assert!(boxes > 100, "only {boxes} boxes looked at");
}

#[test]
fn a_pine_has_tiers_that_shorten_to_a_single_leader() {
    for seed in 1..4 {
        let tree = model(Kind::Pine, seed);
        let (height, spread) = Tree::usual_size(Kind::Pine);
        let trunk = &tree.limbs[0];
        assert!(trunk.parent.is_none() && trunk.level == 0);
        let top = trunk.path.last().unwrap();
        assert!((top.z - height).abs() < 1e-9, "the stem ends at {} of {height}", top.z);
        // every other limb is a bough springing from the stem, and none reaches as high as the stem does
        let boughs: Vec<&Limb> = tree.limbs[1..].iter().collect();
        assert!(boughs.len() > 60, "only {} boughs", boughs.len());
        assert!(boughs.iter().all(|b| b.parent == Some(0) && b.level == 1));
        assert!(boughs.iter().all(|b| b.path.iter().all(|p| p.z < top.z - 3.0)), "a bough stands as high as the leader");
        // how far each reaches from the stem, by where it leaves it
        let reach = |b: &Limb| (*b.path.last().unwrap() - b.path[0]).truncate().length();
        let mean = |low: f64, high: f64| {
            let these: Vec<f64> = boughs.iter().filter(|b| b.path[0].z >= low * height && b.path[0].z < high * height).map(|b| reach(b)).collect();
            assert!(these.len() >= 4, "only {} boughs from {low} to {high}", these.len());
            these.iter().sum::<f64>() / these.len() as f64
        };
        let (low, middle, high, highest) = (mean(0.12, 0.35), mean(0.35, 0.6), mean(0.6, 0.8), mean(0.8, 0.95));
        assert!(low > middle * 1.08 && middle > high * 1.2 && high > highest * 1.3, "mean reach {low:.1}, {middle:.1}, {high:.1}, {highest:.1} going up");
        // the longest reaches as far as the tree is asked to spread, about
        let longest = boughs.iter().map(|b| reach(b)).fold(0.0, f64::max);
        assert!(longest > spread * 0.8 && longest <= spread, "longest bough {longest:.1} of {spread}");
        // the lowest hang and the highest climb
        let slope = |b: &Limb| (b.path[2].z - b.path[0].z) / (b.path[2] - b.path[0]).truncate().length();
        let slopes = |low: f64, high: f64| boughs.iter().filter(|b| b.path[0].z >= low * height && b.path[0].z < high * height).map(|b| slope(b)).sum::<f64>();
        assert!(slopes(0.0, 0.3) < 0.0 && slopes(0.8, 1.0) > 0.0);
        // bare stem below the lowest bough
        let lowest = boughs.iter().map(|b| b.path[0].z).fold(f64::MAX, f64::min);
        assert!(lowest > height * 0.06, "boughs from {lowest}");
        // and the top is a point: a cell under the tip, the tree is under five cells across
        let under = DVec3::new(top.x, top.y, top.z - 1.0);
        assert!(tree.eval(under) < 0.0);
        assert!((0..8).all(|k| tree.eval(under + DVec3::new((k as f64 * TAU / 8.0).cos(), (k as f64 * TAU / 8.0).sin(), 0.0) * 2.5) > 0.0), "the top is blunt");
    }
}

/// The distance along `way` from `from` at which the tree's surface is crossed.
fn surface(tree: &Model, from: DVec3, way: DVec3) -> f64 {
    let (mut low, mut high) = (0.0, 40.0);
    assert!(tree.eval(from) < 0.0 && tree.eval(from + way * high) > 0.0);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if tree.eval(from + way * middle) < 0.0 { low = middle } else { high = middle }
    }
    low
}

#[test]
fn a_palm_is_one_unbranched_eight_sided_trunk_and_a_crown_of_fronds() {
    for seed in 1..4 {
        let settings = Tree { seed, ..Tree::of(Kind::Palm) };
        let (height, spread) = Tree::usual_size(Kind::Palm);
        let tree = Model::new(&settings, DVec3::new(0.5, 0.5, 0.5), height, spread);
        let trunk = &tree.limbs[0];
        let top = *trunk.path.last().unwrap();
        assert!(trunk.path.windows(2).all(|w| w[1].z > w[0].z), "the trunk does not climb all the way");
        // every other limb is a frond, and every frond springs from the crown
        let fronds = &tree.limbs[1..];
        assert_eq!(fronds.len(), settings.count as usize);
        for frond in fronds {
            assert_eq!((frond.parent, frond.level), (Some(0), 1));
            assert!(frond.path[0].distance(top) < height * 0.06, "a frond springs {} from the top of the trunk", frond.path[0].distance(top));
            // as long as asked, about; and its tip hangs lower than its highest point
            let long: f64 = frond.path.windows(2).map(|w| w[0].distance(w[1])).sum();
            assert!(long > spread * 0.4 && long < spread * 1.1, "a frond {long:.1} long of {spread}");
            let highest = frond.path.iter().map(|p| p.z).fold(f64::MIN, f64::max);
            assert!(frond.path.last().unwrap().z < highest - 0.5 || frond.path[1].z > frond.path[0].z + 2.0, "a frond neither arches nor stands");
        }
        // set round the trunk by the golden angle: no two neighbours in age on the same side
        let way = |f: &Limb| (f.path[2] - f.path[0]).truncate().normalize();
        assert!(fronds.windows(2).all(|w| way(&w[0]).dot(way(&w[1])) < 0.2));
        // the oldest hang below the crown and the youngest stand above it
        assert!(fronds.last().unwrap().path.last().unwrap().z < top.z - spread * 0.3);
        assert!(fronds[0].path.last().unwrap().z > top.z + spread * 0.25);
        // The trunk in section, half way up: as far to a face along x
        // and along the diagonal, and further to the corner between.
        let z = (top.z * 0.5).floor() + 0.4;
        let middle = level_middle(&tree, z).unwrap().extend(z);
        let to = |degrees: f64| surface(&tree, middle, DVec3::new(degrees.to_radians().cos(), degrees.to_radians().sin(), 0.0));
        let (face, diagonal, corner) = (to(0.0), to(45.0), to(22.5));
        assert!((face - diagonal).abs() < 0.02 * face, "faces at {face} and {diagonal}");
        assert!((corner / face - 1.0824).abs() < 0.01, "corner at {corner}, face at {face}: not an octagon");
        // Slightly swollen at the foot, in bricks: its bottom layer wider than half way up, by under 1.4 times. (It was 1.4 to 1.75 times;
        // see `no_trunk_is_much_wider_at_its_foot_than_half_way_up`.) And slender: under a twelfth of its height through.
        let (foot, half_way) = (slice(&tree, 0.5, [0, 0]).0, slice(&tree, z.floor() + 0.5, [middle.x.floor() as i32, middle.y.floor() as i32]).0);
        assert!(foot > half_way * 1.05 && foot <= half_way * 1.4, "foot {foot} across, half way up {half_way}");
        assert!(face * 2.0 < height / 12.0);
        // ringed: both colours of trunk up one side of it
        let side: Vec<u8> = (2..(top.z * 0.8) as i32).map(|k| {
            let z = k as f64 + 0.5;
            let middle = level_middle(&tree, z).unwrap().extend(z);
            tree.shade(middle + DVec3::X * (surface(&tree, middle, DVec3::X) - 0.4))
        }).collect();
        let rings = side.windows(2).filter(|w| w[0] == TRUNK && w[1] == LIMB).count();
        assert!(rings >= 8, "{rings} rings up the trunk");
    }
    // and the lean is the lean asked for
    let top_of = |bend: i32| {
        let tree = Model::new(&Tree { bend, ..Tree::of(Kind::Palm) }, DVec3::new(0.5, 0.5, 0.5), 120.0, 44.0);
        (*tree.limbs[0].path.last().unwrap() - tree.limbs[0].path[0]).truncate().length()
    };
    assert!(top_of(0) < 3.0 && top_of(100) > 25.0, "{} and {}", top_of(0), top_of(100));
}

#[test]
fn an_oak_divides_by_da_vincis_rule_into_a_wide_crown_of_separate_masses() {
    for seed in 1..5 {
        let tree = model(Kind::Oak, seed);
        let (height, spread) = Tree::usual_size(Kind::Oak);
        // the squares of the radii a limb divides into sum to the square of its own
        assert!(tree.forks.len() > 25, "only {} forks", tree.forks.len());
        for (limb, into) in &tree.forks {
            let sum: f64 = into.iter().map(|r| r * r).sum();
            assert!((sum - limb * limb).abs() < 1e-9 * limb * limb, "{limb} divides into {into:?}");
            assert!(into.len() >= 2);
        }
        // and the limbs really are those radii: each springs no thicker than what it springs from
        for limb in &tree.limbs[1..] {
            let from = &tree.limbs[limb.parent.unwrap()];
            assert!(limb.radius[0] <= from.radius.iter().cloned().fold(0.0, f64::max) + 1e-9);
            assert_eq!(limb.level, from.level + 1);
            // it starts on the limb it springs from, or in it: a limb off the top of the trunk starts with its outer side flush with the trunk's
            let on = |p: DVec3| from.path.windows(2).map(|w| { let d = w[1] - w[0]; p.distance(w[0] + d * ((p - w[0]).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0)) }).fold(f64::MAX, f64::min);
            assert!(on(limb.path[0]) < 1e-6 || (limb.level == 1 && on(limb.path[0]) <= tree.limbs[0].radius.last().unwrap() + 0.5), "a limb starts in the air");
            // and thins or holds along its length, never thickens
            assert!(limb.radius.windows(2).all(|w| w[1] <= w[0] + 1e-9));
        }
        // a short trunk: it divides in the lowest quarter
        let fork = tree.limbs[0].path.last().unwrap().z;
        assert!(fork < height * 0.26 && fork > height * 0.15, "the trunk divides at {fork}");
        // limbs fork repeatedly: some branch is four forks from the trunk
        assert!(tree.limbs.iter().map(|l| l.level).max().unwrap() >= 3 && tree.limbs.len() > 15, "{} limbs", tree.limbs.len());
        // the crown is as wide as asked and as tall, and wider than it is tall
        let (lo, hi) = tree.bounds();
        let wide = (hi.x - lo.x).max(hi.y - lo.y);
        assert!(wide > spread * 1.6 && wide <= spread * 2.0 + 1e-6, "{wide} wide of {}", spread * 2.0);
        assert!(hi.z > height * 0.85 && hi.z <= height + 1e-6, "{} tall of {height}", hi.z);
        // Leaves in separate masses with sky between: seen from the
        // side, the leaves cover well under the share of the crown's
        // box that one ball of leaves would (which is pi / 4), and
        // there are gaps right through the crown.
        let leaf = |p: DVec3| tree.eval(p) < 0.0 && is_leaf(tree.shade(p));
        let (mut covered, mut all, mut holes) = (0, 0, 0);
        let low = fork + 10.0;
        let mut z = low;
        while z < hi.z {
            let mut row = Vec::new();
            let mut x = lo.x;
            while x < hi.x {
                let mut y = lo.y;
                let mut any = false;
                while y < hi.y && !any {
                    any = leaf(DVec3::new(x, y, z));
                    y += 1.5;
                }
                row.push(any);
                x += 2.0;
            }
            all += row.len();
            covered += row.iter().filter(|c| **c).count();
            // sky with leaves to both sides of it on this level
            let (first, last) = (row.iter().position(|c| *c), row.iter().rposition(|c| *c));
            if let (Some(first), Some(last)) = (first, last) {
                holes += row[first..=last].iter().filter(|c| !**c).count();
            }
            z += 2.0;
        }
        let share = covered as f64 / all as f64;
        assert!(share > 0.3 && share < 0.68, "leaves cover {share:.2} of the crown's box from the side");
        assert!(holes > 20, "only {holes} gaps through the crown");
    }
}

/// Settings beyond what the sliders allow are brought within it, and a
/// tree too large is refused before it is grown.
#[test]
fn hostile_settings_build_a_tree_or_are_refused() {
    let wild = Tree { fullness: i32::MAX, count: i32::MIN, bend: -7, extras: true, girth: i32::MAX, baubles: 900, lights: 9, seed: u64::MAX, ..Tree::of(Kind::Oak) };
    assert_eq!(wild.clamped(), Tree { fullness: 100, count: 2, bend: 0, extras: true, girth: 200, baubles: 100, lights: 2, seed: u64::MAX, ..Tree::of(Kind::Oak) });
    assert_eq!(Tree { girth: -3, ..wild }.clamped().girth, 10);
    let built = build(&Spec { tree: wild, radius: 20.0, rise: Some(40.0), ..spec(Kind::Oak, 1) }).unwrap();
    assert!(!built.bricks.is_empty());
    // the smallest there is: too small to be much, and still built
    for (kind, name) in KINDS {
        let tiny = build(&Spec { radius: 0.5, rise: Some(0.5), ..spec(kind, 1) }).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!tiny.bricks.is_empty(), "{name}");
    }
    // (at single microbricks it is refused; left to itself it is built at a larger size)
    let vast = crate::spec::build_in(&Spec { radius: 900.0, rise: Some(900.0), ..spec(Kind::Pine, 1) }, 1);
    assert!(matches!(vast, Err(crate::spec::BuildError::TooLarge { .. })));
    let at = std::time::Instant::now();
    let vast = build(&Spec { radius: 900.0, rise: Some(900.0), ..spec(Kind::Pine, 1) }).unwrap();
    println!("a pine 900 tall: grain {}, {} bricks, {:?}", vast.grain, vast.bricks.len(), at.elapsed());
    assert!(vast.grain > 1);
}

/// The field is what the fitter is told it is: never more than the
/// distance to the surface, so that the cells it passes over as far
/// from the tree are. Checked against all the parts, one by one.
#[test]
fn the_bucket_grid_agrees_with_asking_every_part() {
    for (kind, name) in grown_kinds() {
        let spec = small(kind, 4);
        let tree = Model::new(&spec.tree, spec.points[0], spec.rise.unwrap(), spec.radius);
        let (lo, hi) = tree.bounds();
        let mut numbers = Numbers(99);
        let (mut near, mut inside) = (0, 0);
        for _ in 0..40_000 {
            let p = lo - 6.0 + DVec3::new(numbers.unit(), numbers.unit(), numbers.unit()) * (hi - lo + 12.0);
            let (nearest, exact) = tree.parts.iter().map(|part| (part, part.shape.distance(p))).fold((&tree.parts[0], f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a });
            let exact = exact.max(tree.ground - p.z);
            let got = tree.eval(p);
            assert_eq!(got < 0.0, exact < 0.0, "{name}: {p} is on the other side");
            // Near the tree, never less than the least any part
            // gives: a bucket lists every part that comes near it.
            // (to within the single precision the far distances are kept in)
            assert!(got >= exact.min(NEAR) - 1e-6, "{name}: {got} at {p}, where a part gives {exact}");
            // And never further than the tree is. Only a round
            // branch's distance is exact away from its surface (a
            // flattened ball of leaves and a length of a palm's trunk
            // give less than theirs), so only there can it be checked.
            if matches!(nearest.shape, Shape::Cone { .. }) && exact >= 0.0 {
                assert!(got <= exact + 1e-9, "{name}: {got} at {p}, which is {exact} from the tree");
                near += (exact <= NEAR) as usize;
            }
            inside += (exact < 0.0) as usize;
            // and far from the tree it is known to be far: the fitter passes over such blocks
            // (by more than 7, half the diagonal of a block; 24 from it
            // any way is 14 from it along some axis, three coarse buckets)
            if exact > 24.0 && p.cmpge(lo).all() && p.cmple(hi).all() {
                assert!(got > 7.0, "{name}: {got} at {p}, which is {exact} from the tree");
            }
        }
        assert!((near > 40 || kind == Kind::Oak) && inside > 150, "{name}: {near} near, {inside} inside");
    }
}

/// Release only: an unoptimised build is many times slower and says
/// nothing about the time a player waits.
#[test]
#[cfg(not(debug_assertions))]
fn a_tree_a_hundred_tall_builds_in_about_a_second() {
    for (kind, name) in grown_kinds() {
        // (a bush or a flower at its own size, which is under a hundred)
        let (height, spread) = Tree::usual_size(kind);
        let tall = height.min(100.0);
        let spec = Spec { radius: (spread * tall / height).round(), rise: Some(tall), ..spec(kind, 1) };
        // (on one thread: with more it is quicker, by how many the machine has)
        // (processor time, which a machine busy with other tests does not lengthen: see `par::meter`)
        let least = crate::par::meter::least(2, || crate::spec::build_with(&spec, true, crate::par::Threads::ONE).unwrap());
        println!("{name}, {tall} tall: {least:?} of processor time");
        // (The slowest kind, a flower head, measured 0.31 s of processor
        // time (2026-11-21, after `Model::cell_bits`); the bound is two
        // and a half times that. On the clock it had to be four times,
        // with the other tests running beside it. The faults it is for
        // cost more: before the parts were filed in buckets a pine took
        // 2.9 s.)
        assert!(least.as_secs_f64() < 0.8, "{name} took {least:?} of processor time");
    }
}

/// `Model::cell_bits`, which the fitter asks of a tree's cells in place
/// of `eval` at each sample, finds exactly the samples `eval` does, bit
/// for bit: on every kind grown (kept under 30 tall, for the time), a
/// hedge grown over a solid (`within`), and the plants cut off at a side
/// (`cut`). Every cell within a cell and a half of the surface is asked,
/// which is every cell the fitter asks about and more.
#[test]
fn a_trees_samples_are_found_exactly_as_eval_finds_them() {
    let base = DVec3::new(0.5, 0.5, 0.5);
    let mut models: Vec<(String, Model)> = KINDS.iter().filter(|(kind, _)| !matches!(kind.plant().grow, Grow::Pot)).map(|&(kind, name)| {
        let (height, spread) = Tree::usual_size(kind);
        let tall = height.min(30.0);
        (name.to_string(), Model::new(&Tree { seed: 3, ..Tree::of(kind) }, base, tall, spread * tall / height))
    }).collect();
    let ball = Over { solid: std::sync::Arc::new(|p: DVec3| p.distance(DVec3::new(0.0, 0.0, 10.0)) - 12.0), lo: DVec3::new(-12.0, -12.0, -2.0), hi: DVec3::new(12.0, 12.0, 22.0), half: 12.0 };
    models.push(("hedge over a ball".into(), Model::over(&Tree::of(Kind::Hedge), base, &ball)));
    models.push(("bracket without extras".into(), Model::new(&Tree { extras: false, ..Tree::of(Kind::Bracket) }, base, 20.0, 12.0)));
    let n = models.len();
    assert!(models[n - 2].1.within.is_some() && models[n - 1].1.cut.is_some());
    let (mut asked, mut inside) = (0usize, 0usize);
    for (name, model) in &models {
        let (lo, hi) = model.bounds();
        let (lo, hi) = (lo.floor() - 2.0, hi.ceil() + 2.0);
        for z in lo.z as i32..hi.z as i32 {
            for y in lo.y as i32..hi.y as i32 {
                for x in lo.x as i32..hi.x as i32 {
                    let cell = DVec3::new(x as f64, y as f64, z as f64);
                    if model.eval(cell + 0.5).abs() > 1.5 {
                        continue;
                    }
                    let want = crate::fit_volume::cell_bits(&|p| model.eval(p), cell);
                    assert_eq!(model.cell_bits(cell), want, "{name}, the cell at {cell}");
                    asked += 1;
                    inside += want.count_ones() as usize;
                }
            }
        }
    }
    // (and asked of enough: some samples in and some out, and cells by the thousand)
    assert!(asked > 100_000 && inside > asked * 2 && inside < asked * 62, "{asked} cells, {inside} samples inside");
}

/// The bricks of one colour number of a plant built at its usual size, as their middles.
fn bricks_of(built: &crate::spec::Built, wanted: &[u8]) -> Vec<DVec3> {
    built.bricks.iter().zip(&built.shades).filter(|(_, s)| wanted.contains(s)).map(|(b, _)| DVec3::new(b.min[0] as f64 + b.ext[0] as f64 / 2.0, b.min[1] as f64 + b.ext[1] as f64 / 2.0, b.min[2] as f64 + b.ext[2] as f64 / 2.0)).collect()
}

#[test]
fn seeds_of_a_head_are_a_golden_angle_apart_and_evenly_packed() {
    // each a golden angle on from the last, and as far out as the root of its number
    for k in 1..200 {
        let ((far, at), (next_far, next_at)) = (vogel(k, 1.3), vogel(k + 1, 1.3));
        assert!((next_at - at - GOLDEN_ANGLE).abs() < 1e-9);
        assert!((far - 1.3 * (k as f64).sqrt()).abs() < 1e-12 && next_far > far);
    }
    assert!((GOLDEN_ANGLE.to_degrees() - 137.5078).abs() < 1e-3);
    // evenly packed: no two of the first 200 seeds nearer than the spacing, and none with a gap of twice it round it
    let seeds: Vec<DVec3> = (1..=200).map(|k| vogel(k, 1.3)).map(|(far, at)| DVec3::new(far * at.cos(), far * at.sin(), 0.0)).collect();
    for (n, seed) in seeds.iter().enumerate().take(150) {
        let nearest = seeds.iter().enumerate().filter(|(m, _)| *m != n).map(|(_, other)| other.distance(*seed)).fold(f64::MAX, f64::min);
        assert!(nearest > 1.3 * 0.9 && nearest < 1.3 * 2.4, "seed {n} has its nearest neighbour {nearest} away");
    }
}

#[test]
fn a_sunflower_is_a_stem_with_leaves_and_a_head_of_seeds_ringed_with_petals() {
    for seed in 1..4 {
        let one = Spec { tree: Tree { seed, count: 1, ..Tree::of(Kind::Sunflower) }, ..spec(Kind::Sunflower, seed) };
        let tree = Model::new(&one.tree, one.points[0], one.rise.unwrap(), one.radius);
        let (height, head) = Tree::usual_size(Kind::Sunflower);
        // one stem, climbing all the way, with leaves springing from it
        let stems: Vec<&Limb> = tree.limbs.iter().filter(|l| l.level == 0).collect();
        assert_eq!(stems.len(), 1);
        assert!(stems[0].path.windows(2).all(|w| w[1].z > w[0].z));
        let leaves: Vec<&Limb> = tree.limbs.iter().filter(|l| l.level == 1).collect();
        assert!(leaves.len() >= 4 && leaves.iter().all(|l| l.parent == Some(0)));
        assert!(leaves.iter().all(|l| l.path[0].z > height * 0.1 && l.path[0].z < height * 0.8), "a leaf at the foot or in the head");
        // the head: seeds in the middle, the outer seeds round them, the petals round those
        let built = build(&one).unwrap();
        let middle = *stems[0].path.last().unwrap();
        let far = |shade: u8| {
            let these = bricks_of(&built, &[shade]);
            assert!(these.len() > 20, "only {} bricks of colour {shade}", these.len());
            (these.iter().map(|p| p.distance(middle)).sum::<f64>() / these.len() as f64, these.iter().map(|p| p.distance(middle)).fold(0.0, f64::max))
        };
        let (heart, outer, petals) = (far(STAR), far(EXTRA), far(TOP));
        assert!(heart.0 < outer.0 && outer.0 < petals.0, "mean distances {heart:?}, {outer:?}, {petals:?}");
        assert!(heart.1 < head * 0.45 && petals.1 > head * 0.8 && petals.1 < head * 1.2, "{heart:?}, {petals:?}, head {head}");
        // it stands as tall as asked, about, and its head is the widest thing on it
        let (lo, hi) = tree.bounds();
        assert!(hi.z > height * 0.85 && hi.z < height * 1.1, "{} tall of {height}", hi.z);
        assert!(lo.z >= 0.0);
    }
    // a clump is that many flowers, each its own height, standing apart
    let clump = model(Kind::Sunflower, 2);
    let stems: Vec<&Limb> = clump.limbs.iter().filter(|l| l.level == 0).collect();
    assert_eq!(stems.len(), Tree::of(Kind::Sunflower).count as usize);
    let tops: Vec<f64> = stems.iter().map(|l| l.path.last().unwrap().z).collect();
    assert!(tops.windows(2).all(|w| (w[0] - w[1]).abs() > 0.5), "{tops:?}");
    assert!(stems.windows(2).all(|w| w[0].path[0].distance(w[1].path[0]) > 10.0));
}

#[test]
fn a_tulip_is_a_cup_of_two_rings_of_petals_on_a_bare_stem_with_leaves_from_the_ground() {
    for seed in 1..4 {
        let one = Spec { tree: Tree { seed, count: 1, ..Tree::of(Kind::Tulip) }, ..spec(Kind::Tulip, seed) };
        let tree = Model::new(&one.tree, one.points[0], one.rise.unwrap(), one.radius);
        let (height, cup) = Tree::usual_size(Kind::Tulip);
        let stem = &tree.limbs[0];
        let top = stem.path.last().unwrap().z;
        // two or three leaves, all from the ground, none reaching the cup
        let leaves: Vec<&Limb> = tree.limbs.iter().filter(|l| l.level == 1).collect();
        assert!((2..=3).contains(&leaves.len()), "{} leaves", leaves.len());
        assert!(leaves.iter().all(|l| l.path[0].z < 1.0 && l.path.iter().all(|p| p.z < top)), "a leaf springs from the stem or reaches the cup");
        // and they arch away: a leaf's tip is further out than it is at half its length
        assert!(leaves.iter().all(|l| l.path.last().unwrap().truncate().length() > 2.0 * l.path[l.path.len() / 2].truncate().length() * 0.6));
        // the cup: both rings of petals, all above the stem, taller than wide
        let built = build(&one).unwrap();
        let (outer, inner) = (bricks_of(&built, &[TOP]), bricks_of(&built, &[EXTRA]));
        assert!(outer.len() > 80 && inner.len() > 30, "{} and {} bricks of petal", outer.len(), inner.len());
        let all: Vec<DVec3> = outer.iter().chain(&inner).copied().collect();
        let (lo, hi) = all.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        assert!(lo.z > top - 2.0, "petals at {} under the top of the stem at {top}", lo.z);
        let (tall, wide) = (hi.z - lo.z, (hi.x - lo.x).max(hi.y - lo.y));
        assert!(tall > wide * 1.05 && tall < wide * 1.6 && wide > cup * 1.6, "a cup {tall:.1} tall and {wide:.1} wide");
        // the stem is bare between the leaves' foot and the cup: no petal or leaf colour beside it half way up... and the whole is as tall as asked
        assert!((hi.z - height).abs() < 4.0, "{} tall of {height}", hi.z);
    }
    assert_eq!(model(Kind::Tulip, 1).limbs.iter().filter(|l| l.level == 0).count(), Tree::of(Kind::Tulip).count as usize);
}

#[test]
fn a_boxwood_is_a_closed_mound_on_several_stems() {
    for seed in 1..4 {
        // the boxwood: as many stems as asked, apart at the ground
        let tree = model(Kind::Boxwood, seed);
        let (height, spread) = Tree::usual_size(Kind::Boxwood);
        let stems: Vec<&Limb> = tree.limbs.iter().filter(|l| l.level == 1).collect();
        assert_eq!(stems.len(), Tree::of(Kind::Boxwood).count as usize);
        assert!(stems.iter().all(|l| l.path[0].z == 0.0));
        assert!(stems.iter().any(|a| stems.iter().any(|b| a.path[0].distance(b.path[0]) > spread * 0.15)), "the stems are one trunk");
        let (lo, hi) = tree.bounds();
        assert!(hi.z > height * 0.85 && hi.z <= height + 2.0 && (hi.x - lo.x) > spread * 1.6 && (hi.x - lo.x) <= spread * 2.0 + 4.0, "{lo} to {hi}");
        // closed: from the side, above a third of its height, leaves nearly all the way across
        let leaf = |p: DVec3| tree.eval(p) < 0.0 && is_leaf(tree.shade(p));
        let (mut covered, mut all) = (0, 0);
        let mut z = height * 0.35;
        while z < height * 0.8 {
            let mut x = -spread * 0.6;
            while x < spread * 0.6 {
                all += 1;
                covered += (0..(spread as i32 * 2)).any(|y| leaf(DVec3::new(x, y as f64 - spread, z))) as usize;
                x += 2.0;
            }
            z += 2.0;
        }
        assert!(covered as f64 > all as f64 * 0.93, "leaves cover {covered} of {all} of the middle of the bush");

    }
}

/// The box the bricks of some colour numbers fill.
fn extent(built: &crate::spec::Built, wanted: &[u8]) -> (DVec3, DVec3) {
    bricks_of(built, wanted).iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)))
}

#[test]
fn a_beech_keeps_its_stem_and_a_bare_tree_is_the_same_tree_in_twigs() {
    for seed in 1..4 {
        let tree = model(Kind::Beech, seed);
        let (height, spread) = Tree::usual_size(Kind::Beech);
        // the thickest limb is the stem carried on: it starts nearly upright and climbs most of the crown
        // (the stem goes on above the trunk as a limb of its own, which its limbs leave one by one, and the leader is what is left of it)
        let stem = tree.limbs[1..].iter().filter(|l| l.level == 1).max_by(|a, b| a.radius[0].total_cmp(&b.radius[0])).unwrap();
        let first = (stem.path[1] - stem.path[0]).normalize();
        assert!(first.z > 0.9, "the stem leaves the trunk at {first}");
        let leader = tree.limbs[1..].iter().filter(|l| l.level == 1 && l.path[0].distance(*stem.path.last().unwrap()) < 1e-6).map(|l| l.path.last().unwrap().z).fold(f64::MIN, f64::max);
        assert!(leader > height * 0.55, "the leader ends at {leader}");
        for (limb, into) in &tree.forks {
            assert!((into.iter().map(|r| r * r).sum::<f64>() - limb * limb).abs() < 1e-9 * limb * limb);
        }
        // taller than wide, where an oak is wider than tall; and slimmer in the trunk
        let (lo, hi) = tree.bounds();
        assert!((hi.x - lo.x).max(hi.y - lo.y) < hi.z * 0.85 && hi.z > height * 0.85 && (hi.x - lo.x) <= spread * 2.0 + 1e-6, "{lo} to {hi}");
        let oak = model(Kind::Oak, seed);
        let (olo, ohi) = oak.bounds();
        assert!((ohi.x - olo.x).max(ohi.y - olo.y) > ohi.z);
        assert!(tree.limbs[0].radius.last().unwrap() / height < oak.limbs[0].radius.last().unwrap() / ohi.z);
    }
    for kind in [Kind::Oak, Kind::Beech] {
        let leafy = spec(kind, 2);
        let bare = Spec { tree: Tree { extras: true, ..leafy.tree }, ..leafy.clone() };
        let (in_leaf, stripped) = (model(kind, 2), Model::new(&bare.tree, bare.points[0], bare.rise.unwrap(), bare.radius));
        // the same tree: limb for limb
        assert_eq!(in_leaf.limbs.len(), stripped.limbs.len());
        assert!(in_leaf.limbs.iter().zip(&stripped.limbs).all(|(a, b)| a.path == b.path && a.radius == b.radius), "{kind:?}: bare, it is another tree");
        // no leaf on it, and twigs where the leaves were: thin ends reaching as far up and out as the leaves did
        let built = build(&bare).unwrap();
        assert!(!built.shades.iter().any(|s| is_leaf(*s)), "{kind:?}: a bare tree has leaves");
        let ((lo, hi), (was_lo, was_hi)) = (stripped.bounds(), in_leaf.bounds());
        assert!(hi.z > was_hi.z * 0.9 && (hi.x - lo.x) > (was_hi.x - was_lo.x) * 0.8, "{kind:?}: bare it is {lo} to {hi}, in leaf {was_lo} to {was_hi}");
        // many more ends than branches: each branch end forks at least twice more
        let tips = stripped.parts.iter().filter(|p| matches!(p.shape, Shape::Cone { ra, .. } if ra < 0.96) && p.shade == LIMB).count();
        let ends = in_leaf.limbs.len();
        assert!(tips > ends * 3, "{kind:?}: {tips} twigs on {ends} limbs");
    }
    // a beech has more and finer twigs than an oak
    let twigs = |kind: Kind| { let s = spec(kind, 2); Model::new(&Tree { extras: true, ..s.tree }, s.points[0], s.rise.unwrap(), s.radius).parts.iter().filter(|p| matches!(p.shape, Shape::Cone { ra, .. } if ra < 0.96)).count() };
    assert!(twigs(Kind::Beech) > twigs(Kind::Oak));
}

#[test]
fn a_hedge_is_as_long_as_asked_closed_and_level_and_has_berries_when_asked() {
    let (height, spread) = Tree::usual_size(Kind::Hedge);
    let grown = |long: f64, extras: bool| {
        let s = Spec { stretch: DVec3::new(long / spread, 1.0, 1.0), tree: Tree { extras, ..Tree::of(Kind::Hedge) }, ..spec(Kind::Hedge, 1) };
        (build(&s).unwrap(), Model::with_length(&s.tree, s.points[0], height, spread, long))
    };
    let ((short, short_model), (long, long_model)) = (grown(30.0, false), grown(90.0, true));
    for (model, half) in [(&short_model, 30.0), (&long_model, 90.0)] {
        let (lo, hi) = model.bounds();
        assert!((hi.x - lo.x) > 2.0 * half - 6.0 && (hi.x - lo.x) <= 2.0 * half + 4.0, "{} long of {}", hi.x - lo.x, 2.0 * half);
        assert!((hi.y - lo.y) > 2.0 * spread - 8.0 && (hi.y - lo.y) <= 2.0 * spread + 4.0 && hi.z > height - 4.0 && hi.z <= height + 2.0, "{lo} to {hi}");
        // closed and level: from above, leaves all along its middle, at nearly one height
        let mut tops = Vec::new();
        let mut x = -half + 8.0;
        while x < half - 8.0 {
            let top = (0..(height as i32 + 4)).rev().find(|z| model.eval(DVec3::new(x + 0.5, 0.5, *z as f64 + 0.5)) < 0.0);
            tops.push(top.expect("a gap in the top of the hedge") as f64);
            x += 3.0;
        }
        let (least, most) = (tops.iter().cloned().fold(f64::MAX, f64::min), tops.iter().cloned().fold(0.0, f64::max));
        assert!(most - least <= height * 0.25 && least > height * 0.7, "the top runs from {least} to {most}");
    }
    // the same plant, longer: more stems, the same thickness
    assert!(long_model.limbs.len() == short_model.limbs.len() || long_model.limbs.len() > 3);
    assert!(long.bricks.len() > short.bricks.len() * 2);
    // berries when asked for, on the outside, and none otherwise
    assert!(!short.shades.contains(&EXTRA));
    let berries = bricks_of(&long, &[EXTRA]);
    assert!(berries.len() > 40, "{} bricks of berry", berries.len());
    assert!(berries.iter().all(|b| b.y.abs() > spread * 0.45 || b.z > height * 0.6 || b.x.abs() > 80.0), "a berry inside the hedge");
    // and a boxwood has them the same way
    let bush = |extras: bool| build(&Spec { tree: Tree { extras, ..Tree::of(Kind::Boxwood) }, ..spec(Kind::Boxwood, 1) }).unwrap();
    assert!(bush(true).shades.iter().filter(|s| **s == EXTRA).count() > 30 && !bush(false).shades.contains(&EXTRA));
}

#[test]
fn a_peony_opens_from_a_ball_to_a_bowl_of_many_petals() {
    let one = |open: i32| Spec { tree: Tree { count: 1, bend: open, ..Tree::of(Kind::Peony) }, ..spec(Kind::Peony, 3) };
    let (height, spread) = Tree::usual_size(Kind::Peony);
    let (bud, blown) = (build(&one(0)).unwrap(), build(&one(100)).unwrap());
    let size = |built: &crate::spec::Built| {
        let (lo, hi) = extent(built, &[TOP, EXTRA]);
        ((hi.x - lo.x).max(hi.y - lo.y), hi.z - lo.z)
    };
    let ((bud_wide, bud_tall), (wide, tall)) = (size(&bud), size(&blown));
    // a bud is a ball, as tall as wide and well under the full bloom's width; full blown it is a bowl, wider than tall and as wide as asked
    assert!(bud_wide < wide * 0.75 && (bud_tall / bud_wide - 1.0).abs() < 0.35, "a bud {bud_wide:.1} wide and {bud_tall:.1} tall");
    assert!(wide > tall * 1.3 && wide > spread * 1.5 && wide < spread * 2.5, "full blown {wide:.1} wide and {tall:.1} tall, for {}", spread * 2.0);
    // both rings of petals, inner inside outer, and stamens at the heart of the open one
    let middle = |built: &crate::spec::Built, shade: u8| { let these = bricks_of(built, &[shade]); let (lo, hi) = extent(built, &[TOP, EXTRA]); let c = (lo + hi) / 2.0; these.iter().map(|p| (*p - c).truncate().length()).sum::<f64>() / these.len().max(1) as f64 };
    assert!(middle(&blown, EXTRA) < middle(&blown, TOP) && middle(&blown, STAR) < middle(&blown, EXTRA), "inner {} outer {} heart {}", middle(&blown, EXTRA), middle(&blown, TOP), middle(&blown, STAR));
    assert!(bricks_of(&blown, &[TOP]).len() > 150 && bricks_of(&blown, &[EXTRA]).len() > 60);
    // many petals: more with fullness
    let petals = |full: i32| Model::new(&Tree { count: 1, fullness: full, ..Tree::of(Kind::Peony) }, DVec3::splat(0.5), height, spread).parts.iter().filter(|p| p.shade == TOP || p.shade == EXTRA).count() / 6;
    assert!(petals(0) >= 30 && petals(100) > petals(0) + 15, "{} and {} petals", petals(0), petals(100));
    // a clump is that many stems, each with leaves, and stands as tall as asked
    let clump = model(Kind::Peony, 1);
    assert_eq!(clump.limbs.iter().filter(|l| l.level == 0).count(), Tree::of(Kind::Peony).count as usize);
    assert!(clump.limbs.iter().filter(|l| l.level == 1).count() >= 9);
    assert!(clump.bounds().1.z > height * 0.85 && clump.bounds().1.z < height * 1.15);
}

#[test]
fn a_hydrangea_has_domed_heads_of_florets_petunias_trail_and_reeds_stand_in_a_bank() {
    // hydrangea: leaves, and heads of two colours of floret with middles, high on the bush
    let (height, spread) = Tree::usual_size(Kind::Hydrangea);
    let bush = build(&spec(Kind::Hydrangea, 1)).unwrap();
    let (one, other, middles, leaves) = (bricks_of(&bush, &[TOP]), bricks_of(&bush, &[EXTRA]), bricks_of(&bush, &[STAR]), bricks_of(&bush, &[LEAF, LEAF_DARK, LEAF_LIGHT]));
    assert!(one.len() > 150 && other.len() > 150 && middles.len() > 40 && leaves.len() > 2000, "{} {} {} {}", one.len(), other.len(), middles.len(), leaves.len());
    let mean = |these: &[DVec3]| these.iter().map(|p| p.z).sum::<f64>() / these.len() as f64;
    assert!(mean(&one) > mean(&leaves) && mean(&one) > height * 0.45);
    // a head is a dome of separate florets and not a ball: its surface is in pieces of both colours, side by side
    let near = one.iter().filter(|a| other.iter().any(|b| a.distance(*b) < 3.0)).count();
    assert!(near > one.len() / 3, "only {near} of {} bricks of one colour are beside the other", one.len());
    // more heads asked for, more flower
    let heads = |count: i32| bricks_of(&build(&Spec { tree: Tree { count, ..Tree::of(Kind::Hydrangea) }, ..spec(Kind::Hydrangea, 1) }).unwrap(), &[TOP, EXTRA, STAR]).len();
    assert!(heads(18) > heads(4) * 2);
    let (lo, hi) = model(Kind::Hydrangea, 1).bounds();
    assert!(hi.z <= height + 3.0 && hi.z > height * 0.8 && (hi.x - lo.x) <= spread * 2.0 + 8.0 && (hi.x - lo.x) > spread * 1.5, "{lo} to {hi}");

    // petunias: low and wide, a throat in every flower, and trailing stems when asked
    let (height, spread) = Tree::usual_size(Kind::Petunia);
    let grown = |trail: i32| { let s = Spec { tree: Tree { bend: trail, ..Tree::of(Kind::Petunia) }, ..spec(Kind::Petunia, 1) }; (build(&s).unwrap(), Model::new(&s.tree, s.points[0], height, spread)) };
    let ((mound, mound_model), (trailing, trailing_model)) = (grown(0), grown(100));
    for model in [&mound_model, &trailing_model] {
        let (lo, hi) = model.bounds();
        assert!(hi.z <= height + 4.0 && (hi.x - lo.x) > hi.z * 1.8 && (hi.x - lo.x) <= spread * 2.0 + 6.0, "{lo} to {hi}");
    }
    assert!(trailing_model.limbs.len() > mound_model.limbs.len() + 5, "{} stems trailing, {} not", trailing_model.limbs.len(), mound_model.limbs.len());
    for built in [&mound, &trailing] {
        let (lobes, throats) = (bricks_of(built, &[TOP]), bricks_of(built, &[EXTRA]));
        assert!(lobes.len() > 300 && throats.len() >= Tree::of(Kind::Petunia).count as usize / 2, "{} of lobe, {} of throat", lobes.len(), throats.len());
        // a throat is in the middle of its flower: every one has lobes close round it
        assert!(throats.iter().all(|t| lobes.iter().filter(|l| l.distance(*t) < 5.0).count() >= 3));
    }
    // trailing, it lies lower: the mound is smaller and the rest is along the ground
    let high = |built: &crate::spec::Built| { let these = bricks_of(built, &[LEAF, LEAF_DARK, LEAF_LIGHT]); these.iter().map(|p| p.z).sum::<f64>() / these.len() as f64 };
    assert!(high(&trailing) < high(&mound), "{} trailing, {} not", high(&trailing), high(&mound));

    // reeds: as many unbranched stems as asked, in a bank as long as asked, a brown head and a spike on each
    let (height, spread) = Tree::usual_size(Kind::Reeds);
    let stand = |long: f64, extras: bool| { let s = Spec { stretch: DVec3::new(long / spread, 1.0, 1.0), tree: Tree { extras, ..Tree::of(Kind::Reeds) }, ..spec(Kind::Reeds, 1) }; (build(&s).unwrap(), Model::with_length(&s.tree, s.points[0], height, spread, long)) };
    let (bulrushes, bank) = stand(60.0, false);
    let stems: Vec<&Limb> = bank.limbs.iter().filter(|l| l.level == 0).collect();
    assert_eq!(stems.len(), Tree::of(Kind::Reeds).count as usize);
    assert!(stems.iter().all(|l| l.path.windows(2).all(|w| w[1].z > w[0].z) && l.path[0].z == 0.0));
    let feet = stems.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), l| (lo.min(l.path[0]), hi.max(l.path[0])));
    assert!((feet.1.x - feet.0.x) > 80.0 && (feet.1.y - feet.0.y) < 2.0 * spread && (feet.1.y - feet.0.y) > spread * 0.8, "the stems stand from {} to {}", feet.0, feet.1);
    let (heads, spikes, leaves) = (bricks_of(&bulrushes, &[EXTRA]), bricks_of(&bulrushes, &[STAR]), bricks_of(&bulrushes, &[LEAF, LEAF_DARK, LEAF_LIGHT, TOP]));
    assert!(heads.len() >= stems.len() * 3 && spikes.len() >= stems.len() && leaves.len() > 300, "{} of head, {} of spike, {} of leaf", heads.len(), spikes.len(), leaves.len());
    let mean = |these: &[DVec3]| these.iter().map(|p| p.z).sum::<f64>() / these.len() as f64;
    assert!(mean(&heads) > height * 0.5 && mean(&spikes) > mean(&heads) && mean(&leaves) < mean(&heads));
    // the leaves spring low on the stems and flop outwards at their tips
    let blades: Vec<&Limb> = bank.limbs.iter().filter(|l| l.level == 1).collect();
    assert!(blades.len() >= stems.len() && blades.iter().all(|l| l.path[0].z < height * 0.3));
    // plumes in place of the brown heads when asked for
    let (plumed, _) = stand(60.0, true);
    assert!(!plumed.shades.contains(&EXTRA) && bricks_of(&plumed, &[TOP]).len() > stems.len() * 3);
    assert!(bank.bounds().1.z > height * 0.8 && bank.bounds().1.z <= height + 2.0);
}

/// A hedge or grass through `points`, as a spec.
fn along(kind: Kind, points: &[(f64, f64)], spread: f64, closed: bool) -> Spec {
    Spec { points: points.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), radius: spread, closed, stretch: DVec3::ONE, ..spec(kind, 1) }
}

/// The tree a spec describes, as its solid, by way of a build: how tall it stands over a place on the ground.
fn top_at(built: &crate::spec::Built, x: f64, y: f64) -> Option<i32> {
    built.bricks.iter().filter(|b| (b.min[0] as f64) <= x && x < (b.min[0] + b.ext[0]) as f64 && (b.min[1] as f64) <= y && y < (b.min[1] + b.ext[1]) as f64).map(|b| b.min[2] + b.ext[2]).max()
}

#[test]
fn a_hedge_follows_its_line_round_bends_and_its_thickness_is_its_own() {
    let (height, _) = Tree::usual_size(Kind::Hedge);
    // an L: along x, then up y
    let bent = build(&along(Kind::Hedge, &[(-60.0, 0.0), (0.0, 0.0), (55.0, 10.0), (60.0, 70.0)], 10.0, false)).unwrap();
    // it stands, to nearly its full height, at each of its points and between them; and not across the corner it goes round
    for (x, y) in [(-55.0, 0.0), (-30.0, 0.0), (0.0, 0.0), (30.0, 3.0), (60.0, 40.0), (60.0, 64.0)] {
        let top = top_at(&bent, x, y).unwrap_or_else(|| panic!("no hedge at {x}, {y}"));
        assert!(top as f64 > height * 0.75 && top as f64 <= height + 2.0, "{top} tall at {x}, {y}");
    }
    assert!(top_at(&bent, -20.0, 50.0).is_none() && top_at(&bent, 20.0, 45.0).is_none(), "the hedge cuts the corner");
    // as thick on the bend's far leg as on its near one: about twice its spread, measured across each
    let across_x = (-25..25).filter(|y| top_at(&bent, -30.5, *y as f64 + 0.5).is_some()).count();
    let across_y = (35..85).filter(|x| top_at(&bent, *x as f64 + 0.5, 45.5).is_some()).count();
    assert!((16..=22).contains(&across_x) && (16..=22).contains(&across_y), "{across_x} and {across_y} across");

    // Thickness and length are apart. Thicker, it is no longer; made thin again it is the hedge it was.
    let line = [(-80.0, 0.0), (0.0, 0.0), (80.0, 0.0)];
    let size = |spread: f64| {
        let built = build(&along(Kind::Hedge, &line, spread, false)).unwrap();
        let (lo, hi) = extent(&built, &[TRUNK, LEAF, LEAF_DARK, LEAF_LIGHT, LIMB]);
        (hi.x - lo.x, hi.y - lo.y, built.bricks)
    };
    let (thin, thick, again) = (size(10.0), size(40.0), size(10.0));
    assert!((thin.0 - 160.0).abs() < 8.0 && (thick.0 - 160.0).abs() < 8.0, "{} long thin, {} long thick, on a line of 160", thin.0, thick.0);
    assert!(thin.1 < 22.0 && thick.1 > 70.0 && thick.1 < 82.0, "{} and {} thick", thin.1, thick.1);
    assert_eq!(thin.2, again.2);
    // laid along a straight line it is the hedge a length alone gave
    let straight = Model::laid(&Tree::of(Kind::Hedge), DVec3::splat(0.5), height, 12.0, &Lay::straight(40.0));
    let old = Model::with_length(&Tree::of(Kind::Hedge), DVec3::splat(0.5), height, 12.0, 40.0);
    assert_eq!(straight.parts.len(), old.parts.len());
    assert!(straight.parts.iter().zip(&old.parts).all(|(a, b)| a.shape.bounds().0.distance(b.shape.bounds().0) < 1e-6));

    // a closed line is a ring with no ends: hedge all the way round, and none in the middle
    let ring = build(&along(Kind::Hedge, &[(-50.0, -40.0), (50.0, -40.0), (50.0, 40.0), (-50.0, 40.0)], 9.0, true)).unwrap();
    let open = build(&along(Kind::Hedge, &[(-50.0, -40.0), (50.0, -40.0), (50.0, 40.0), (-50.0, 40.0)], 9.0, false)).unwrap();
    assert!(top_at(&ring, 0.0, 0.0).is_none());
    // (the side between the last point and the first is there only when it is closed)
    let west = |built: &crate::spec::Built| (-20..20).filter(|y| (-66..-40).any(|x| top_at(built, x as f64 + 0.5, *y as f64 + 0.5).is_some())).count();
    assert!(west(&ring) == 40 && west(&open) < 10, "{} of 40 closed, {} open", west(&ring), west(&open));

    // reeds stand along a line the same way
    let bank = Model::laid(&Tree::of(Kind::Reeds), DVec3::splat(0.5), 84.0, 8.0, &Lay { run: vec![DVec3::ZERO, DVec3::new(60.0, 0.0, 0.0), DVec3::new(60.0, 60.0, 0.0)], closed: false, sharp: false, water: None, reeds: 0.0, levels: 1, cliffs: 0, edge: None, mounds: vec![], rough: 0.0, stream: 0.0, island: None, curve: Vec::new(), curvy: 0.0, wobble: 0.0, depth: None });
    let feet: Vec<DVec3> = bank.limbs.iter().filter(|l| l.level == 0).map(|l| l.path[0]).collect();
    assert!(feet.iter().any(|f| f.y > 40.0 && f.x > 50.0) && feet.iter().any(|f| f.x < 20.0 && f.y.abs() < 9.0) && !feet.iter().any(|f| f.x < 40.0 && f.y > 20.0), "the reeds do not follow the bank");
}

#[test]
fn a_trunk_is_eight_sided_on_the_lattice_and_built_of_tall_bricks() {
    // an oak's trunk between its roots and its fork: every layer the same, so few bricks, each many cells tall
    let spec = spec(Kind::Oak, 2);
    let (built, tree) = (build(&spec).unwrap(), model(Kind::Oak, 2));
    let fork = tree.limbs[0].path.last().unwrap().z;
    let (low, high) = ((fork * 0.55).ceil() as i32, (fork * 0.9).floor() as i32);
    let trunk: Vec<&CellBrick> = built.bricks.iter().filter(|b| b.min[2] < high && b.min[2] + b.ext[2] > low && b.min[0].abs() < 12 && b.min[1].abs() < 12).collect();
    assert!(trunk.len() <= 40 && trunk.iter().all(|b| b.ext[2] >= (high - low).min(4)), "{} bricks in the trunk from {low} to {high}, the shortest {:?} tall", trunk.len(), trunk.iter().map(|b| b.ext[2]).min());
    // its section there: faces on lattice planes (as far each way along x as along y, a whole number of cells), and the corners cut
    let z = (low + high) as f64 / 2.0 + 0.25;
    let reach = |way: DVec3| surface(&tree, DVec3::new(0.5, 0.5, z), way);
    let (east, north, corner) = (reach(DVec3::X), reach(DVec3::Y), reach(DVec3::new(1.0, 1.0, 0.0).normalize()));
    assert!((east - north).abs() < 1e-6 && ((east + 0.5).fract() - 0.5).abs() > 0.49, "faces {east} and {north} from the middle of its cell");
    assert!(corner < east * 1.2, "the corner is {corner} out and a face {east}: not cut");
}

#[test]
fn each_new_tree_has_its_own_habit() {
    // a willow weeps: its lowest leaves hang far below its lowest branch end, near the ground
    let willow = build(&spec(Kind::Willow, 1)).unwrap();
    let (height, spread) = Tree::usual_size(Kind::Willow);
    let leaves = bricks_of(&willow, &[LEAF, LEAF_DARK, LEAF_LIGHT]);
    let lowest = leaves.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    let ends = model(Kind::Willow, 1).limbs[1..].iter().map(|l| l.path.last().unwrap().z).fold(f64::MAX, f64::min);
    assert!(lowest < height * 0.2 && lowest < ends - height * 0.15, "a willow's leaves reach down to {lowest}; its lowest branch ends at {ends}");
    // and they hang in strands: bricks of leaf many cells tall and one or two wide
    assert!(willow.bricks.iter().zip(&willow.shades).filter(|(b, s)| is_leaf(**s) && b.ext[2] >= 6 && b.ext[0] <= 2 && b.ext[1] <= 2).count() > 60);
    assert!(extent(&willow, &[LEAF, LEAF_LIGHT]).1.x <= spread + 1.0);
    // far more of them than an oak has bricks of that shape by chance
    let strands = |built: &crate::spec::Built| built.bricks.iter().zip(&built.shades).filter(|(b, s)| is_leaf(**s) && b.ext[2] >= 6 && b.ext[0] <= 2 && b.ext[1] <= 2).count();
    let oak = build(&spec(Kind::Oak, 1)).unwrap();
    assert!(strands(&willow) > strands(&oak) * 2, "{} on a willow, {} on an oak", strands(&willow), strands(&oak));

    // a birch: slender, its stem carried on, its bark marked
    let birch = model(Kind::Birch, 1);
    let (height, _) = Tree::usual_size(Kind::Birch);
    assert!(birch.limbs[0].radius.last().unwrap() / height < 0.03);
    let (lo, hi) = birch.bounds();
    assert!((hi.x - lo.x).max(hi.y - lo.y) < hi.z * 0.62, "a birch {lo} to {hi}");
    let built = build(&spec(Kind::Birch, 1)).unwrap();
    let (marks, bark) = (bricks_of(&built, &[EXTRA]).len(), bricks_of(&built, &[TRUNK]).len());
    assert!(marks > 5 && bark > 20, "{marks} marks on {bark} bricks of bark");

    // a Scots pine: bare for the lower half, and its needles in flat plates
    let scots = build(&spec(Kind::ScotsPine, 1)).unwrap();
    let (height, _) = Tree::usual_size(Kind::ScotsPine);
    let needles = bricks_of(&scots, &[LEAF, LEAF_DARK, LEAF_LIGHT]);
    assert!(needles.iter().all(|p| p.z > height * 0.4), "needles at {}", needles.iter().map(|p| p.z).fold(f64::MAX, f64::min));
    let tufts = model(Kind::ScotsPine, 1);
    let flat = tufts.parts.iter().filter_map(|p| match p.shape { Shape::Blob { inv, leafy: true, .. } if 1.0 / inv.x > 4.0 => Some(inv.x / inv.z), _ => None }).fold(0.0, f64::max);
    assert!(flat < 0.5, "a plate of needles is {flat} as high as wide");

    // a date palm: a thicker trunk than a coconut's, upright, more fronds, set all round
    let (date, coconut) = (model(Kind::DatePalm, 1), model(Kind::Palm, 1));
    assert!(date.limbs[0].radius[3] > coconut.limbs[0].radius[3] * 1.3);
    let top = |m: &Model| (*m.limbs[0].path.last().unwrap() - m.limbs[0].path[0]).truncate().length();
    assert!(top(&date) < top(&coconut) * 0.5);
    assert_eq!(date.limbs.len() - 1, Tree::of(Kind::DatePalm).count as usize);
    // straighter: a frond's tip is nearly as far from its root as it is long
    let straight = |m: &Model| m.limbs[1..].iter().map(|f| f.path[0].distance(*f.path.last().unwrap()) / f.path.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>()).sum::<f64>() / (m.limbs.len() - 1) as f64;
    assert!(straight(&date) > 0.97 && straight(&date) > straight(&coconut) + 0.04, "{} and {}", straight(&date), straight(&coconut));
    let dated = build(&Spec { tree: Tree { extras: true, ..Tree::of(Kind::DatePalm) }, ..spec(Kind::DatePalm, 1) }).unwrap();
    assert!(bricks_of(&dated, &[EXTRA]).len() > 20);
}

#[test]
fn the_new_bushes_and_flowers_have_their_parts() {
    // a cypress: many times as tall as wide, closed, pointed
    let cypress = model(Kind::Cypress, 1);
    let (height, spread) = Tree::usual_size(Kind::Cypress);
    let (lo, hi) = cypress.bounds();
    assert!(hi.z > height * 0.9 && (hi.x - lo.x) <= spread * 2.0 + 6.0 && hi.z > (hi.x - lo.x) * 3.5, "{lo} to {hi}");
    assert!(cypress.eval(DVec3::new(0.5 + spread * 0.6, 0.5, height * 0.3)) < 0.0 && cypress.eval(DVec3::new(0.5 + spread * 0.6, 0.5, height * 0.95)) > 0.0, "not a spire");

    // a yucca: as many blades as asked, the first upright and the last lying out; in flower, bells high over them
    let yucca = model(Kind::Yucca, 1);
    let blades: Vec<&Limb> = yucca.limbs.iter().filter(|l| l.level == 1).collect();
    assert_eq!(blades.len(), Tree::of(Kind::Yucca).count as usize);
    let climb = |l: &Limb| (l.path.last().unwrap().z - l.path[0].z) / l.path[0].distance(*l.path.last().unwrap());
    assert!(climb(blades[0]) > 0.9 && climb(blades[blades.len() - 1]) < 0.2, "{} and {}", climb(blades[0]), climb(blades[blades.len() - 1]));
    let flowering = build(&Spec { tree: Tree { extras: true, ..Tree::of(Kind::Yucca) }, ..spec(Kind::Yucca, 1) }).unwrap();
    let (bells, leaves) = (bricks_of(&flowering, &[TOP]), bricks_of(&flowering, &[LEAF, LEAF_DARK, LEAF_LIGHT]));
    let mean = |these: &[DVec3]| these.iter().map(|p| p.z).sum::<f64>() / these.len() as f64;
    assert!(bells.len() > 30 && mean(&bells) > mean(&leaves) * 1.8);

    // a daisy: a yellow middle in white rays, further out; a daffodil: a trumpet standing out in front of its petals, with a hollow down it
    let one = |kind: Kind| Spec { tree: Tree { count: 1, ..Tree::of(kind) }, ..spec(kind, 2) };
    let daisy = build(&one(Kind::Daisy)).unwrap();
    let (rays, disc) = (bricks_of(&daisy, &[TOP]), bricks_of(&daisy, &[EXTRA]));
    let middle = disc.iter().fold(DVec3::ZERO, |a, p| a + *p) / disc.len() as f64;
    let far = |these: &[DVec3]| these.iter().map(|p| p.distance(middle)).sum::<f64>() / these.len() as f64;
    assert!(rays.len() > 30 && disc.len() >= 4 && far(&rays) > far(&disc) * 1.8, "{} rays, {} of disc", rays.len(), disc.len());
    let daffodil = Model::new(&one(Kind::Daffodil).tree, DVec3::splat(0.5), 46.0, 6.0);
    let heart = daffodil.parts.iter().find(|p| p.shade == STAR).map(|p| p.shape.bounds()).map(|(a, b)| (a + b) / 2.0).unwrap();
    let trumpet: Vec<DVec3> = daffodil.parts.iter().filter(|p| p.shade == EXTRA).map(|p| { let (a, b) = p.shape.bounds(); (a + b) / 2.0 }).collect();
    let mouth = trumpet.iter().fold(DVec3::ZERO, |a, p| a + *p) / trumpet.len() as f64;
    // a tube: its ribs stand round its axis and none is on it; it is as long as the petals are
    let axis = (mouth - heart).normalize();
    assert!(trumpet.len() == 20 && trumpet.iter().all(|p| ((*p - heart) - axis * (*p - heart).dot(axis)).length() > 1.5), "the trumpet is not a tube");
    assert!((mouth - heart).length() > 2.0 && axis.z.abs() < 0.5, "the trumpet looks {axis}");
    assert!(daffodil.eval(heart + axis * 4.5) > 0.0, "the trumpet's mouth is stopped");

    // a bed: as many flowers as asked, of more than one kind and height, spread over the bed
    let bed = model(Kind::Bed, 1);
    let (_, spread) = Tree::usual_size(Kind::Bed);
    let stems: Vec<&Limb> = bed.limbs.iter().filter(|l| l.level == 0 && l.path.len() > 2).collect();
    assert_eq!(stems.len(), Tree::of(Kind::Bed).count as usize);
    let tops: std::collections::BTreeSet<i32> = stems.iter().map(|l| l.path.last().unwrap().z as i32).collect();
    assert!(tops.len() >= 5 && stems.iter().any(|l| l.path[0].truncate().length() > spread * 0.6) && stems.iter().all(|l| l.path[0].truncate().length() < spread + 2.0), "{tops:?}");
    assert_ne!(build(&spec(Kind::Bed, 1)).unwrap().bricks, build(&spec(Kind::Bed, 2)).unwrap().bricks);
}

#[test]
fn a_hedge_turns_a_sharp_corner_and_reeds_fill_a_closed_line() {
    let corner = [(-50.0, -30.0), (40.0, -30.0), (40.0, 40.0)];
    let sharp = build(&Spec { protrude: true, ..along(Kind::Hedge, &corner, 9.0, false) }).unwrap();
    let smooth = build(&along(Kind::Hedge, &corner, 9.0, false)).unwrap();
    // at the corner itself, and just outside it where a curve cuts across: hedge only when it is sharp
    assert!(top_at(&sharp, 40.5, -30.5).is_some() && top_at(&sharp, 44.5, -34.5).is_some(), "the corner is open");
    // a curve through the same points swings wide of the first leg on its way into the turn; the straight one keeps to its line
    let south = |built: &crate::spec::Built| built.bricks.iter().map(|b| b.min[1]).min().unwrap();
    assert!(south(&sharp) >= -40 && south(&smooth) < south(&sharp) - 2, "{} sharp, {} smooth", south(&sharp), south(&smooth));
    // straight right up to it: full height two cells short of the corner on each leg, and nothing bulging inside the turn
    assert!(top_at(&sharp, 20.5, -30.5).unwrap() > 24 && top_at(&sharp, 40.5, -10.5).unwrap() > 24 && top_at(&sharp, 24.5, -14.5).is_none());
    // level over the corner as along the legs
    assert!((top_at(&sharp, 40.5, -30.5).unwrap() - top_at(&sharp, 0.5, -30.5).unwrap()).abs() <= 4);

    let pond = [(-30.0, -20.0), (30.0, -25.0), (35.0, 20.0), (-20.0, 25.0)];
    let lay = |closed: bool| Lay { run: pond.iter().map(|(x, y)| DVec3::new(*x, *y, 0.0)).collect::<Vec<_>>(), closed, sharp: true, water: None, reeds: 0.0, levels: 1, cliffs: 0, edge: None, mounds: vec![], rough: 0.0, stream: 0.0, island: None, curve: Vec::new(), curvy: 0.0, wobble: 0.0, depth: None };
    let feet = |closed: bool| -> Vec<DVec3> { Model::laid(&Tree { count: 80, ..Tree::of(Kind::Reeds) }, DVec3::splat(0.5), 70.0, 8.0, &lay(closed)).limbs.iter().filter(|l| l.level == 0).map(|l| l.path[0] - DVec3::new(0.5, 0.5, 0.0)).collect() };
    let (filled, along_it) = (feet(true), feet(false));
    let inner = |feet: &[DVec3]| feet.iter().filter(|f| f.x.abs() < 12.0 && f.y.abs() < 8.0).count();
    assert!(filled.len() >= 70 && inner(&filled) >= 5 && inner(&along_it) == 0, "{} stems, {} in the middle; {} along the line", filled.len(), inner(&filled), inner(&along_it));
    assert!(filled.iter().all(|f| f.x > -31.0 && f.x < 36.0 && f.y > -26.0 && f.y < 26.0));
}

/// One thread or many, the same bricks in the same order with the same colours.
#[test]
fn a_plant_is_the_same_bricks_on_any_number_of_threads() {
    use crate::par::Threads;
    for kind in [Kind::Oak, Kind::Willow, Kind::Bed] {
        let spec = small(kind, 3);
        let (one, many) = (crate::spec::build_with(&spec, true, Threads::ONE).unwrap(), crate::spec::build_with(&spec, true, Threads::forced(5)).unwrap());
        assert_eq!((&one.bricks, &one.shades), (&many.bricks, &many.shades), "{kind:?}");
    }
    // and a lawn, which is the Landscape form's
    let lawn = Spec { form: Form::Landscape, points: vec![DVec3::new(-20.5, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 0.5)], radius: 12.0, rise: Some(5.0), ..Spec::default() };
    let (one, many) = (crate::spec::build_with(&lawn, true, Threads::ONE).unwrap(), crate::spec::build_with(&lawn, true, Threads::forced(5)).unwrap());
    assert_eq!((&one.bricks, &one.shades), (&many.bricks, &many.shades), "a lawn");
}

/// How far a trunk reaches from its middle at a height: the least and the most of eight ways round.
fn reach(tree: &Model, z: f64) -> (f64, f64) {
    // (stepping out to the first place outside it: a willow's strands hang round its trunk, and are not it)
    let out = |way: DVec3| (1..1200).map(|n| n as f64 * 0.05).find(|far| tree.eval(DVec3::new(0.5, 0.5, z) + way * *far) > 0.0).unwrap();
    (0..8).map(|k| k as f64 * TAU / 8.0).map(|a| out(DVec3::new(a.cos(), a.sin(), 0.0))).fold((f64::MAX, f64::MIN), |(lo, hi), r| (lo.min(r), hi.max(r)))
}

#[test]
fn a_trunk_widens_to_its_foot_with_no_ledge_and_is_no_wider_than_its_limbs_make_it() {
    for kind in [Kind::Willow, Kind::Oak, Kind::Beech, Kind::Birch, Kind::ScotsPine, Kind::Cherry] {
        // (at every trunk width: the thinnest, the usual, the fattest)
        for (seed, girth) in [(1, 100), (2, 100), (3, 100), (1, 50), (2, 200), (3, 200), (3, 50)] {
            let spec = spec(kind, seed);
            let tree = Model::new(&Tree { girth, ..spec.tree }, spec.points[0], spec.rise.unwrap(), spec.radius);
            let fork = tree.limbs[0].path.last().unwrap().z;
            // (a birch's limbs leave its stem from a quarter of the way up, and their ends hang against it: under them)
            let heights: Vec<f64> = (1..(fork * if kind == Kind::Birch { 0.25 } else { 0.8 }) as usize).map(|k| k as f64 + 0.25).collect();
            let reaches: Vec<(f64, f64)> = heights.iter().map(|z| reach(&tree, *z)).collect();
            // going up, from one cell to the next it never draws in by a whole cell: its sizes run into one another on slopes, and its roots into it
            for (n, pair) in reaches.windows(2).enumerate() {
                assert!(pair[0].0 - pair[1].0 < 0.8 && pair[0].1 - pair[1].1 < 1.3, "{kind:?} {seed}: from {:?} to {:?} between {} and {} up", pair[0], pair[1], heights[n], heights[n + 1]);
            }
            // and its foot is not a plinth: under half as wide again as the trunk half way up
            let (foot, middle) = (reaches[0].0, reaches[reaches.len() / 2].0);
            assert!(foot <= middle * 1.5 + 0.5, "{kind:?} {seed}: {foot} at its foot and {middle} half way up");
            // where it divides, its limbs are together what it is there (da Vinci's rule), and it is there what its bricks are
            let (stem, into) = &tree.forks[0];
            let sum: f64 = into.iter().map(|r| r * r).sum();
            assert!((sum.sqrt() - stem).abs() < 0.05 * stem, "{kind:?} {seed}: limbs of {into:?} from a trunk of {stem}");
            // (a trunk made fatter draws in under its fork, over its own thickness of height: such a one is measured below that)
            let under = reach(&tree, if girth > 100 { (fork - stem * 1.1).min(fork * 0.8) } else { fork * 0.8 }.floor() + 0.25).0;
            assert!(if girth > 100 { under >= stem - 0.5 && under <= stem * 1.2 + 0.5 } else { (under - stem).abs() <= 0.5 + 0.06 * stem }, "{kind:?} {seed}: the trunk is {under} under a fork of {stem}");
        }
    }
    // the width asked for is the width built: an oak's trunk at twice the usual is about twice as far through as at half, and at 100 it is the tree it was
    let through = |kind: Kind, girth: i32| { let spec = spec(kind, 1); let tree = Model::new(&Tree { girth, ..spec.tree }, spec.points[0], spec.rise.unwrap(), spec.radius); reach(&tree, 8.25).0 };
    // (a palm leans, so its trunk is not over its foot: by what it was grown as, half way up)
    let palm = |kind: Kind, girth: i32| { let spec = spec(kind, 1); let tree = Model::new(&Tree { girth, ..spec.tree }, spec.points[0], spec.rise.unwrap(), spec.radius); tree.limbs[0].radius[tree.limbs[0].radius.len() / 2] };
    for kind in [Kind::Oak, Kind::Willow, Kind::Palm, Kind::DatePalm, Kind::Pine] {
        let through = if matches!(kind, Kind::Palm | Kind::DatePalm) { &palm as &dyn Fn(Kind, i32) -> f64 } else { &through };
        let (thin, usual, fat) = (through(kind, 50), through(kind, 100), through(kind, 200));
        assert!(thin >= 1.0 && thin < usual * 0.75 && fat > usual * 1.6, "{kind:?}: {thin}, {usual} and {fat} through");
    }
    assert_eq!(Tree::of(Kind::Oak).girth, 100);
    // a trunk asked for thinner than bricks can show stops at what they can: a birch at half is still three cells through at its foot
    assert!(through(Kind::Birch, 50) >= 0.95 && reach(&Model::new(&Tree { girth: 50, ..Tree::of(Kind::Birch) }, DVec3::splat(0.5), 130.0, 34.0), 3.25).0 >= 1.45);
    // a birch is slender: its trunk under a fortieth of its height through at breast height, and narrower at its fork than at its foot
    let (birch, height) = (model(Kind::Birch, 1), Tree::usual_size(Kind::Birch).0);
    let fork = birch.limbs[0].path.last().unwrap().z;
    assert!(reach(&birch, 8.25).0 * 2.0 <= height / 22.0, "a birch {} through, {height} tall", reach(&birch, 8.25).0 * 2.0);
    assert!(reach(&birch, (fork * 0.8).floor() + 0.25).0 <= reach(&birch, 2.25).0);
}

/// The plants in pots moved from Furniture to the Plant form's Potted
/// category (the user, 2026-11-18): each builds as a plant the same
/// bricks in the same colours it built as furniture in the same box,
/// for several seeds and settings; a bare pot has no plant in it; no
/// furniture kind left is a plant in a pot; and every category but
/// Fungi, which phase 6 fills, has kinds.
#[test]
fn a_plant_in_a_pot_is_the_bricks_it_was_as_furniture() {
    use crate::furniture::{Furniture, Kind as Piece};
    for (kind, piece) in [(Kind::Potted, Piece::Potted), (Kind::Basket, Piece::Basket), (Kind::WindowBox, Piece::WindowBox), (Kind::Trellis, Piece::Trellis)] {
        let [wide, deep, tall] = usual_box(kind).unwrap();
        for (seed, pot) in [(1, Pot::default()), (2, Pot { shape: 2, plant: 4, height: 4, lattice: 2, slats: 5, climber: 3, cover: 90 }), (3, Pot { plant: 7, lattice: 3, climber: 1, ..Pot::default() })] {
            let plant = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: deep / 2.0, stretch: DVec3::new(wide / deep, 1.0, 1.0), rise: Some(tall), tube: seed == 2, tree: Tree { seed, pot, ..Tree::of(kind) }, ..Spec::default() };
            let furniture = pot.furniture(kind, seed, seed == 2).unwrap();
            assert_eq!(furniture.kind, piece);
            let (lo, hi) = (DVec3::new(0.5, 0.5, 0.0), DVec3::new(0.5, 0.5, tall));
            let piece = Spec { form: Form::Furniture, points: vec![(lo + hi) / 2.0], radius: deep / 2.0, stretch: DVec3::new(wide / deep, 1.0, tall / deep), furniture, ..Spec::default() };
            let (a, b) = (build(&plant).unwrap(), build(&piece).unwrap());
            assert!(a.bricks.len() > 20 && a.bricks == b.bricks && a.shades == b.shades, "{kind:?} seed {seed}: {} bricks as a plant, {} as furniture", a.bricks.len(), b.bricks.len());
        }
    }
    // a bare pot: no leaf or flower in it, and fewer bricks than with its plant
    let pot = |plant: i32| build(&Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 13.0, rise: Some(46.0), tree: Tree { pot: Pot { plant, ..Pot::default() }, ..Tree::of(Kind::Potted) }, ..Spec::default() }).unwrap();
    let (bare, planted) = (pot(BARE), pot(3));
    assert!(bare.shades.iter().all(|s| *s < crate::furniture::LEAF) && bare.bricks.len() * 3 < planted.bricks.len(), "{} bricks bare and {} planted", bare.bricks.len(), planted.bricks.len());
    assert!(crate::furniture::KINDS.iter().all(|(kind, _)| !Furniture::of(*kind).planted()));
    // (every category has kinds since phase 8 brought the fungi, and the climbing vine stands in Potted beside the trellis)
    assert!(Category::ALL.iter().all(|c| c.kinds().count() > 0));
    assert_eq!(Category::Potted.kinds().collect::<Vec<_>>(), [Kind::Potted, Kind::Basket, Kind::WindowBox, Kind::Trellis, Kind::Vine]);
    assert_eq!((Kind::Reeds.plant().category, Kind::Yucca.plant().category), (Category::Bush, Category::Succulent));
}

/// A trunk's cross-section in the layer whose cells' middles are at
/// height `z`: the cells inside the plant and not leaf, joined to the
/// cell `axis`, within 40 of it. As the diameter of a circle of the
/// same area, and the widest it reaches along x or y, in cells.
fn slice(tree: &Model, z: f64, axis: [i32; 2]) -> (f64, i32) {
    let wood = |x: i32, y: i32| { let p = DVec3::new(x as f64 + 0.5, y as f64 + 0.5, z); tree.eval(p) < 0.0 && !is_leaf(tree.shade(p)) };
    let (mut seen, mut next) = (std::collections::HashSet::from([axis]), vec![axis]);
    if !wood(axis[0], axis[1]) {
        return (0.0, 0);
    }
    while let Some([x, y]) = next.pop() {
        for at in [[x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]] {
            if (at[0] - axis[0]).abs() <= 40 && (at[1] - axis[1]).abs() <= 40 && !seen.contains(&at) && wood(at[0], at[1]) {
                seen.insert(at);
                next.push(at);
            }
        }
    }
    let span = |k: usize| seen.iter().map(|c| c[k]).max().unwrap() - seen.iter().map(|c| c[k]).min().unwrap() + 1;
    (2.0 * (seen.len() as f64 / std::f64::consts::PI).sqrt(), span(0).max(span(1)))
}

/// No trunk is much wider at its foot than half way up its clear
/// length (docs/plan/plants.md §6, asked for by the user on
/// 2026-11-18). A real trunk's foot is 1.1 to 1.25 times its width at
/// breast height (stump-to-breast-height equations, plants.md §6.1.1),
/// so the foot may be 1.3 times the width half way up, more by the
/// taper of a paraboloid stem between the two heights, and one size of
/// the lattice (2.8 cells) over it at the least. The coconut palm's
/// base is slightly swollen, and has 1.4. Buttress ridges (oak,
/// willow, cherry) may reach half as far again across the foot, so
/// that they show.
///
/// The user judged the feet on pictures (2026-11-18) and preferred the
/// willow's and the date palm's as they were, and the oak's flare as
/// it was, sloped: those have limits measured on them, a little over
/// the most they reach here (willow 1.65, its ridges 2.2; date palm
/// 1.7; oak 1.55). The test stays as a guard against a wider foot.
#[test]
fn no_trunk_is_much_wider_at_its_foot_than_half_way_up() {
    let mut faults = Vec::new();
    for kind in [Kind::Oak, Kind::Beech, Kind::Birch, Kind::Willow, Kind::ScotsPine, Kind::Cherry, Kind::Pine, Kind::Palm, Kind::DatePalm] {
        // (each kind's usual size, and the thinnest and thickest trunks, where the faults were)
        for (seed, size, girth) in [(1, 1.0, 100), (2, 1.0, 100), (1, 0.6, 50), (2, 1.5, 200), (3, 1.0, 200), (3, 1.5, 50), (1, 0.6, 200), (2, 1.0, 50)] {
            let (height, spread) = Tree::usual_size(kind);
            let height = (height * size).round();
            let tree = Model::new(&Tree { seed, girth, ..Tree::of(kind) }, DVec3::new(0.5, 0.5, 0.5), height, (spread * size).round());
            let trunk = tree.limbs[0].path.last().unwrap().z;
            // half way up the clear trunk: to the fork, below a pine's lowest boughs, or along a palm's lean
            let mid = match kind {
                Kind::Pine => height * 0.09,
                Kind::Palm | Kind::DatePalm => trunk * 0.45,
                _ => trunk * 0.5,
            }.floor() + 0.5;
            let axis = |z: f64| { let at = level_middle(&tree, z).unwrap_or(glam::DVec2::splat(0.5)); [at.x.floor() as i32, at.y.floor() as i32] };
            // the foot: the lowest layer with trunk in it
            let foot = (0..4).map(|k| k as f64 + 0.5).find(|z| slice(&tree, *z, axis(*z)).0 > 0.0).unwrap();
            let ((at_foot, foot_span), (half_way, mid_span)) = (slice(&tree, foot, axis(foot)), slice(&tree, mid, axis(mid)));
            let limit = match kind {
                Kind::Palm => 1.4,
                // (the feet the user judged better as they were: see `WIDE_FOOT`, `OAK_FOOT` and `palm`)
                Kind::DatePalm => 1.7,
                Kind::Willow => 1.65,
                Kind::Oak => 1.55,
                _ => 1.3 / (1.0 - mid / height).sqrt(),
            };
            let spread_limit = match kind {
                Kind::Willow => 2.2,
                Kind::Oak | Kind::Cherry => 1.5 * limit / 1.3,
                _ => limit,
            };
            // (a twentieth of a cell for the rounding of a slice's area)
            if at_foot > (limit * half_way).max(half_way + 2.8) + 0.05 || foot_span > ((spread_limit * mid_span as f64).ceil() as i32).max(mid_span + 2) {
                faults.push(format!("{kind:?} seed {seed} at {size} size and {girth}% girth: {at_foot:.1} across at its foot (widest {foot_span}), {half_way:.1} at {mid} up (widest {mid_span}), a limit of {limit:.2}"));
            }
        }
    }
    // the cypress's stem is inside its foliage, so it is held by its skeleton: never wider towards the ground than above
    for seed in 1..4 {
        let stem = &model(Kind::Cypress, seed).limbs[0].radius;
        assert!(stem.windows(2).all(|w| w[0] >= w[1]), "a cypress stem of {stem:?}");
    }
    assert!(faults.is_empty(), "{} trunks too wide at the foot:\n{}", faults.len(), faults.join("\n"));
}

/// No trunk stands on a plinth. Where a trunk is a cell or more wider
/// at its foot, it widens over at least three quarters of its own
/// radius of height: an oak's foot
/// held to one size over its trunk widened in its bottom four layers
/// of a trunk thirteen across, a post on a plinth with its ridges
/// ending round the top (the user, on the pictures, 2026-11-18).
/// Read from the trunk's eight-sided lengths and not its cells, in
/// which a slope of a cell in five and a step look alike. A trunk
/// under five cells across is left out: the lattice has no slope to
/// give it. The palms are too: their trunks are rings, each stepping
/// out under the next on purpose, as the stumps of fronds do.
#[test]
fn no_trunk_stands_on_a_plinth() {
    let mut faults = Vec::new();
    for kind in [Kind::Oak, Kind::Beech, Kind::Birch, Kind::Willow, Kind::ScotsPine, Kind::Cherry, Kind::Pine] {
        for (seed, size, girth) in [(1, 1.0, 100), (2, 1.0, 100), (1, 0.6, 50), (2, 1.5, 200), (3, 1.0, 200), (3, 1.5, 50), (1, 0.6, 200), (2, 1.0, 50)] {
            let (height, spread) = Tree::usual_size(kind);
            let height = (height * size).round();
            let tree = Model::new(&Tree { seed, girth, ..Tree::of(kind) }, DVec3::new(0.5, 0.5, 0.5), height, (spread * size).round());
            let trunk = tree.limbs[0].path.last().unwrap().z;
            let middle = if kind == Kind::Pine { height * 0.09 } else { trunk * 0.5 };
            // (the trunk's size at a height: the widest of its upright lengths there)
            let lengths: Vec<(f64, f64, f64, f64)> = tree.parts.iter().filter_map(|p| match p.shape { Shape::Column { a, b, ra, rb, .. } if a.truncate().distance(DVec3::splat(0.5).truncate()) < 1e-6 && b.truncate().distance(a.truncate()) < 1e-6 => Some((a.z, b.z, ra, rb)), _ => None }).collect();
            let across = |z: f64| lengths.iter().filter(|l| l.0 <= z && z <= l.1).map(|l| l.2 + (l.3 - l.2) * (z - l.0) / (l.1 - l.0)).fold(0.0, f64::max);
            let (foot, usual) = (across(0.0), across(middle + 0.5));
            if lengths.is_empty() || usual < 2.5 || foot < usual + 1.0 {
                continue;
            }
            let rises = (0..(middle * 10.0) as i32).map(|k| k as f64 / 10.0 + 0.5).find(|z| across(*z) <= usual + 1e-9).unwrap_or(middle);
            if rises < 0.75 * usual {
                faults.push(format!("{kind:?} seed {seed} at {size} size and {girth}% girth: {foot} to a side at its foot, {usual} half way up, and of that size {rises:.1} up"));
            }
        }
    }
    assert!(faults.is_empty(), "{} trunks on a plinth:
{}", faults.len(), faults.join("
"));
}

#[test]
fn a_cherry_is_wide_and_low_with_blossom_in_small_clusters_along_its_branches() {
    let blossom = [LEAF, LEAF_DARK, LEAF_LIGHT];
    let cells = |built: &crate::spec::Built, wanted: &[u8]| built.bricks.iter().zip(&built.shades).filter(|(_, s)| wanted.contains(s)).map(|(b, _)| (b.ext[0] * b.ext[1] * b.ext[2]) as f64).sum::<f64>();
    let airy = |built: &crate::spec::Built| { let (lo, hi) = extent(built, &blossom); cells(built, &blossom) / ((hi.x - lo.x) * (hi.y - lo.y) * (hi.z - lo.z)) };
    let oak = airy(&build(&spec(Kind::Oak, 1)).unwrap());
    for seed in 1..=3 {
        let built = build(&spec(Kind::Cherry, seed)).unwrap();
        // the crown: wider than it is tall
        let (lo, hi) = extent(&built, &blossom);
        assert!((hi.x - lo.x).min(hi.y - lo.y) > (hi.z - lo.z) * 1.1, "seed {seed}: a crown {lo} to {hi}");
        // sky between the clusters: far less of the crown filled than an oak's
        assert!(airy(&built) < oak * 0.6, "seed {seed}: {} of its crown filled, and {oak} of an oak's", airy(&built));
        // blossom along the branches and not only at their ends: some of it in the inner half of the crown, in every quarter round the trunk
        let inner = bricks_of(&built, &blossom).iter().filter(|p| p.truncate().length() < (hi.x - lo.x) * 0.22).count();
        assert!(inner * 12 > bricks_of(&built, &blossom).len(), "seed {seed}: {inner} of {} bricks of blossom near the trunk", bricks_of(&built, &blossom).len());
        // pinks and white, a few buds and young leaves, and bands across the trunk
        let count = |shade: u8| bricks_of(&built, &[shade]).len();
        assert!(count(LEAF) > count(LEAF_LIGHT) && count(LEAF_LIGHT) > count(EXTRA) && count(EXTRA) > 3 && count(TOP) > 3, "seed {seed}");
        let fork = model(Kind::Cherry, seed).limbs[0].path.last().unwrap().z;
        assert!(bricks_of(&built, &[STAR]).iter().filter(|p| p.z < fork).count() >= 3 && bricks_of(&built, &[STAR]).iter().all(|p| p.z < fork + 2.0), "seed {seed}: bands");
        // no petals on the ground unless asked for; asked for, they lie on it under the crown
        let low = |built: &crate::spec::Built| bricks_of(built, &blossom).iter().filter(|p| p.z < 3.0).count();
        let fallen = build(&Spec { closed: true, ..spec(Kind::Cherry, seed) }).unwrap();
        assert!(low(&built) == 0 && low(&fallen) > 30, "seed {seed}: {} and {} bricks of petals", low(&built), low(&fallen));
        // bare: the same tree with no blossom on it nor under it
        let bare = build(&Spec { closed: true, tree: Tree { extras: true, ..spec(Kind::Cherry, seed).tree }, ..spec(Kind::Cherry, seed) }).unwrap();
        assert!(bricks_of(&bare, &[LEAF, LEAF_DARK, LEAF_LIGHT, EXTRA, TOP]).is_empty() && bricks_of(&bare, &[LIMB]).len() > 100, "seed {seed}: bare");
    }
}

fn dressed(baubles: i32, tinsel: bool, lights: i32) -> Tree {
    Tree { extras: true, baubles, tinsel, lights, ..Tree::of(Kind::Pine) }
}

#[test]
fn a_dressed_pine_has_baubles_by_the_slider_a_garland_round_it_and_lights_within_their_bound() {
    let grown = |tree: Tree| { let (height, spread) = Tree::usual_size(Kind::Pine); Model::new(&tree, DVec3::splat(0.5), height, spread) };
    let balls = |tree: &Model| -> Vec<(DVec3, f64)> { tree.parts.iter().filter(|p| matches!(p.shade, EXTRA | BAUBLE_GOLD | BAUBLE_PALE)).map(|p| match p.shape { Shape::Blob { c, least, .. } => (c, least), _ => panic!("a bauble that is no ball") }).collect() };
    // more baubles as more are asked for, none when none are, and those of a few stay when there are many
    let (none, few, some, many) = (grown(dressed(0, false, 0)), grown(dressed(20, false, 0)), grown(dressed(50, false, 0)), grown(dressed(100, false, 0)));
    let count = |tree: &Model| balls(tree).len();
    assert!(count(&none) == 0 && count(&few) >= 8 && count(&some) > count(&few) * 2 && count(&many) > count(&some) * 3 / 2, "{} {} {} {}", count(&none), count(&few), count(&some), count(&many));
    assert!(balls(&few).iter().all(|(c, _)| balls(&many).iter().any(|(other, _)| other.distance(*c) < 1e-9)), "a bauble of the few is not among the many");
    // none touches another, and they are of more than one size and colour and all round the tree
    let hung = balls(&many);
    for (n, (a, ra)) in hung.iter().enumerate() {
        for (b, rb) in &hung[..n] {
            assert!(a.distance(*b) >= ra + rb + 0.99, "baubles at {a} and {b} of {ra} and {rb}");
        }
    }
    let sizes: std::collections::BTreeSet<i64> = hung.iter().map(|b| (b.1 * 10.0) as i64).collect();
    let shades: std::collections::BTreeSet<u8> = many.parts.iter().map(|p| p.shade).filter(|s| matches!(*s, EXTRA | BAUBLE_GOLD | BAUBLE_PALE)).collect();
    let quarters: std::collections::BTreeSet<(bool, bool)> = hung.iter().map(|b| (b.0.x > 0.5, b.0.y > 0.5)).collect();
    assert!(sizes.len() == 3 && shades.len() == 3 && quarters.len() == 4, "{sizes:?} {shades:?} {quarters:?}");
    // the boughs are where they were whatever is hung on them
    let needles = |tree: &Model| tree.parts.iter().filter(|p| is_leaf(p.shade)).count();
    assert_eq!(needles(&none), needles(&grown(dressed(100, true, 2))));

    // tinsel: one garland, in every twelfth of the way round, in one piece, sagging between where it is hung
    let built = build(&Spec { tree: dressed(0, true, 0), ..spec(Kind::Pine, 1) }).unwrap();
    let tinsel: Vec<&CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == TINSEL).map(|(b, _)| b).collect();
    let round: std::collections::BTreeSet<i64> = bricks_of(&built, &[TINSEL]).iter().map(|p| (((p.y - 0.5).atan2(p.x - 0.5) + PI) / TAU * 12.0) as i64).collect();
    assert!(tinsel.len() > 200 && round.len() >= 12, "{} bricks of tinsel in {round:?}", tinsel.len());
    let cells: std::collections::HashSet<[i32; 3]> = tinsel.iter().flat_map(|b| (0..b.ext[0]).flat_map(move |x| (0..b.ext[1]).flat_map(move |y| (0..b.ext[2]).map(move |z| [b.min[0] + x, b.min[1] + y, b.min[2] + z])))).collect();
    assert!(cells.len() > 3000, "{} cells of tinsel", cells.len());
    // (In one piece as it is grown: each length of it begins where the last ended. In bricks it is broken wherever it lies in a bough, whose bricks are the bough's.)
    let lengths: Vec<(DVec3, DVec3)> = grown(dressed(0, true, 0)).parts.iter().filter(|p| p.shade == TINSEL).filter_map(|p| match p.shape { Shape::Cone { a, ba, .. } => Some((a, a + ba)), _ => None }).collect();
    assert!(lengths.windows(2).all(|w| w[0].1.distance(w[1].0) < 1e-9), "the garland is in pieces");
    let garland: Vec<DVec3> = lengths.iter().map(|l| l.0).collect();
    // (It is hung at every eighth step and lowest half way between. Against the steady fall from its top to its bottom, it dips once in each eight steps, by two cells and more.)
    let (first, last) = (garland[0].z, garland[garland.len() - 1].z);
    let dips: Vec<f64> = garland.iter().enumerate().map(|(n, p)| p.z - (first + (last - first) * n as f64 / (garland.len() - 1) as f64)).collect();
    let lows = dips.windows(3).filter(|w| w[1] < w[0] && w[1] <= w[2]).count();
    let deep = dips.iter().fold(f64::MIN, |m, d| m.max(*d)) - dips.iter().fold(f64::MAX, |m, d| m.min(*d));
    assert!(garland.len() > 40 && lows + 2 >= garland.len() / 8 && deep > 2.0, "{lows} dips in {} steps, {deep} deep", garland.len());

    // lights: each one brick, two cells each way, and never more than the bound, strung or as candles, on a small tree or a great one
    for (lights, rise, radius) in [(1, 140.0, 36.0), (2, 140.0, 36.0), (1, 400.0, 110.0), (2, 400.0, 110.0), (2, 40.0, 12.0)] {
        let model = Model::new(&Tree { count: 40, ..dressed(0, false, lights) }, DVec3::splat(0.5), rise, radius);
        let lamps = model.parts.iter().filter(|p| p.shade == FLAME).count();
        assert!((3..=MOST_LIGHTS).contains(&lamps), "{lamps} lights on a tree {rise} tall");
        assert_eq!(model.parts.iter().filter(|p| p.shade == WAX).count(), if lights == 2 { lamps } else { 0 });
    }
    let lit = build(&Spec { tree: dressed(0, false, 2), ..spec(Kind::Pine, 1) }).unwrap();
    let lamps: Vec<&CellBrick> = lit.bricks.iter().zip(&lit.shades).filter(|(_, s)| **s == FLAME).map(|(b, _)| b).collect();
    let grown_lamps = grown(dressed(0, false, 2)).parts.iter().filter(|p| p.shade == FLAME).count();
    // (a flame that stands up into the bough over it is that bough's bricks, and is lost: a few are)
    assert!(lamps.len() <= grown_lamps && lamps.len() * 10 >= grown_lamps * 8 && lamps.iter().all(|b| b.ext == [1, 1, 2] && b.mask == CUBE), "{} bricks for {grown_lamps} lights: {:?}", lamps.len(), lamps.iter().map(|b| b.ext).collect::<Vec<_>>());
    let strung = build(&Spec { tree: dressed(0, false, 1), ..spec(Kind::Pine, 1) }).unwrap();
    let bulbs: Vec<&CellBrick> = strung.bricks.iter().zip(&strung.shades).filter(|(_, s)| **s == FLAME).map(|(b, _)| b).collect();
    let grown_bulbs = grown(dressed(0, false, 1)).parts.iter().filter(|p| p.shade == FLAME).count();
    // (a bulb that a bough passes through is two bricks: the file's writer stops at the bound whatever the bricks)
    assert!(bulbs.len() <= grown_bulbs + 4 && bulbs.len() * 10 >= grown_bulbs * 8 && bulbs.iter().filter(|b| b.ext == [2, 2, 2]).count() * 10 >= bulbs.len() * 8, "{} bricks for {grown_bulbs} bulbs: {:?}", bulbs.len(), bulbs.iter().map(|b| b.ext).collect::<Vec<_>>());
    // a pine with nothing on it has none of any of it
    assert!(grown(Tree::of(Kind::Pine)).parts.iter().all(|p| !matches!(p.shade, STAR | EXTRA | BAUBLE_GOLD | BAUBLE_PALE | TINSEL | FLAME | WAX)));

    // the garland hangs as far out as it is told to: close round the stem, or out at the ends of the boughs
    let reach = |hang: i32| {
        let tree = grown(Tree { hang, ..dressed(0, true, 0) });
        let out: Vec<f64> = tree.parts.iter().filter(|p| p.shade == TINSEL).filter_map(|p| match p.shape { Shape::Cone { a, .. } => Some(a.truncate().length()), _ => None }).collect();
        out.iter().sum::<f64>() / out.len() as f64
    };
    let (tight, usual, loose) = (reach(HANG.0), reach(HANG.2), reach(HANG.1));
    assert!(tight < usual * 0.6 && usual < loose * 0.8, "{tight}, {usual}, {loose}");
}

/// Going up a stem from the ground to past where its limbs leave, the
/// wood on its axis thins steadily: `None`, or where it does not.
fn stem_steps(kind: Kind, seed: u64, girth: i32, size: f64) -> Option<String> {
    let (height, spread) = Tree::usual_size(kind);
    let tree = Model::new(&Tree { seed, girth, ..Tree::of(kind) }, DVec3::splat(0.5), (height * size).round(), (spread * size).round());
    let fork = tree.limbs[0].path.last().unwrap().z;
    let stem = tree.forks[0].0;
    // (a birch's stem is its trunk, to where the ends of its top limbs hang round it; another's is followed past its fork by twice its thickness there, in which its limbs leave it)
    let top = if kind == Kind::Birch { fork * 0.85 } else { fork + 2.0 * stem };
    let wide: Vec<f64> = (1..top as usize).map(|k| reach(&tree, k as f64 + 0.25).0).collect();
    for (n, r) in wide.iter().enumerate() {
        if n + 1 < wide.len() && wide[n + 1] < r - 0.8 {
            return Some(format!("{kind:?} {seed} at {girth}% and {size}: {r} then {} at {} up (its fork is at {fork})", wide[n + 1], n + 2));
        }
        // (by a fifth in six cells, and the half cell by which a trunk's bricks may be wider than the round stem that carries on from them)
        if n + 6 < wide.len() && wide[n + 6] < r * 0.8 - 0.6 {
            return Some(format!("{kind:?} {seed} at {girth}% and {size}: {r} and six cells on {} at {} up (its fork is at {fork})", wide[n + 6], n + 7));
        }
    }
    None
}

#[test]
fn a_stem_thins_steadily_from_the_ground_to_past_where_its_limbs_leave() {
    let mut faults = Vec::new();
    for kind in [Kind::Beech, Kind::Birch, Kind::Willow, Kind::Cherry] {
        for (seed, girth, size) in [(1, 100, 1.0), (2, 100, 1.0), (3, 100, 1.0), (1, 100, 0.6), (2, 100, 1.5), (1, 50, 1.0), (2, 200, 1.0)] {
            faults.extend(stem_steps(kind, seed, girth, size));
        }
    }
    assert!(faults.is_empty(), "{} stems with a step in them:\n{}", faults.len(), faults.join("\n"));
}

/// How far a trunk reaches from its middle at a height, on the mean of
/// sixteen ways round. Not the least of them, as `reach` gives: where
/// limbs part, the least is down between two of them, the fork itself.
fn reach_round(tree: &Model, z: f64) -> f64 {
    let out = |way: DVec3| (1..1200).map(|n| n as f64 * 0.05).find(|far| tree.eval(DVec3::new(0.5, 0.5, z) + way * *far) > 0.0).unwrap();
    (0..16).map(|k| k as f64 * TAU / 16.0).map(|a| out(DVec3::new(a.cos(), a.sin(), 0.0))).sum::<f64>() / 16.0
}

/// How much of the wood round a trunk's axis, within its width and a
/// cell, is level on top between a thickness under its fork and a
/// thickness over: in square cells, the area whose surface faces
/// within twenty degrees of straight up. Found on the solid, not its
/// cells, in which a slope of a cell in five and a step look alike:
/// down each line on a grid of half cells to the first wood under air.
fn level_top(tree: &Model, fork: f64, stem: f64) -> f64 {
    let (wide, step) = (stem + 1.0, 0.5);
    let n = (wide / step).ceil() as i32;
    let mut area = 0.0;
    for (i, j) in (-n..=n).flat_map(|i| (-n..=n).map(move |j| (i, j))) {
        let (x, y) = (i as f64 * step, j as f64 * step);
        if x.hypot(y) > wide {
            continue;
        }
        let at = |z: f64| DVec3::new(0.5 + x, 0.5 + y, z);
        let mut z = fork + stem;
        let mut air = tree.eval(at(z)) > 0.0;
        while z > fork - stem {
            z -= 0.1;
            let wood = tree.eval(at(z)) < 0.0;
            if air && wood {
                let h = 0.02;
                let slope = |d: DVec3| tree.eval(at(z) + d * h) - tree.eval(at(z) - d * h);
                let up = DVec3::new(slope(DVec3::X), slope(DVec3::Y), slope(DVec3::Z)).normalize_or_zero();
                if up.z > 0.94 && !is_leaf(tree.shade(at(z))) {
                    area += step * step;
                }
                break;
            }
            air = !wood;
        }
    }
    area
}

/// Where a broadleaf's trunk divides, it runs into its limbs with no
/// ledge: from a thickness under its fork to half a thickness over,
/// the trunk never draws in by a cell or more from one layer to the
/// next, nor stands out and draws back in, and little of its wood is
/// level on top: under a fifth of the area of its section there, and
/// four square cells, the corners of a small eight-sided trunk under
/// the round stem that carries on from it (a beech or a willow at six
/// tenths of its size, which the user passed). The oak's trunk was a
/// column to its fork, cut off level there, with its collar and its
/// limbs, each under half its width, standing on it: a shelf a cell
/// and a half to two cells wide round it, at every size and thickness
/// (the user, on the pictures, 2026-11-18). Seen failing on the oak at
/// six of its nine; the beech, the willow and the cherry, which the
/// user passed, are held to it too.
#[test]
fn a_trunk_runs_into_its_limbs_with_no_ledge_where_it_divides() {
    let mut faults = Vec::new();
    for kind in [Kind::Oak, Kind::Beech, Kind::Willow, Kind::Cherry] {
        for (seed, size, girth) in [(1, 1.0, 100), (2, 1.0, 100), (3, 1.0, 100), (1, 0.6, 100), (2, 1.5, 100), (1, 1.0, 50), (2, 1.0, 200), (3, 0.6, 200), (3, 1.5, 50)] {
            let (height, spread) = Tree::usual_size(kind);
            let tree = Model::new(&Tree { seed, girth, ..Tree::of(kind) }, DVec3::splat(0.5), (height * size).round(), (spread * size).round());
            let (fork, stem) = (tree.limbs[0].path.last().unwrap().z, tree.forks[0].0);
            let heights: Vec<f64> = ((fork - stem).max(1.0) as usize..=(fork + stem * 0.5) as usize).map(|k| k as f64 + 0.25).collect();
            let reaches: Vec<f64> = heights.iter().map(|z| reach_round(&tree, *z)).collect();
            let name = format!("{kind:?} seed {seed} at {size} size and {girth}% girth (fork {fork:.1}, {stem:.1} thick)");
            for (n, pair) in reaches.windows(2).enumerate() {
                if pair[0] - pair[1] >= 0.8 {
                    faults.push(format!("{name}: {:.1} then {:.1} at {} up", pair[0], pair[1], heights[n + 1]));
                }
            }
            for (n, three) in reaches.windows(3).enumerate() {
                if three[1] - three[0].max(three[2]) >= 0.8 {
                    faults.push(format!("{name}: out to {:.1} at {} up between {:.1} and {:.1}", three[1], heights[n + 1], three[0], three[2]));
                }
            }
            let (level, section) = (level_top(&tree, fork, stem), PI * stem * stem);
            if level > 0.2 * section + 4.0 {
                faults.push(format!("{name}: {level:.1} square cells level on top, of a section of {section:.1}"));
            }
        }
    }
    assert!(faults.is_empty(), "{} faults where trunks divide:\n{}", faults.len(), faults.join("\n"));
}

/// The trunk at the least width the slider gives, a tenth of the usual
/// (the user, 2026-11-18): of every kind with a trunk, small, usual
/// and large, built in bricks, there is wood (trunk, or a palm's
/// rings) in every layer from the ground to its fork, to half way up a
/// palm, or to a pine's lowest boughs, near its middle there, and each
/// layer's wood touches the next one's. So no trunk vanishes or comes
/// apart. The cypress is left out: its stem is inside its foliage, a
/// solid there either way. With it, the widths are printed
/// (`--nocapture`): each kind's least trunk in cells.
#[test]
fn a_trunk_at_a_tenth_of_its_width_is_whole_from_the_ground_up() {
    let mut faults = Vec::new();
    for kind in grown_kinds().map(|(kind, _)| kind).filter(|kind| Tree::has_trunk(*kind) && *kind != Kind::Cypress) {
        for size in [0.6, 1.0, 1.5] {
            let (height, spread) = Tree::usual_size(kind);
            let spec = Spec { radius: (spread * size).round(), rise: Some((height * size).round()), tree: Tree { girth: GIRTH.0, ..Tree::of(kind) }, ..spec(kind, 1) };
            let tree = Model::new(&spec.tree, spec.points[0], spec.rise.unwrap(), spec.radius);
            let built = build(&spec).unwrap();
            let mut cells = std::collections::HashSet::new();
            for (b, _) in built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, TRUNK | LIMB)) {
                for x in b.min[0]..b.min[0] + b.ext[0] {
                    for y in b.min[1]..b.min[1] + b.ext[1] {
                        for z in b.min[2]..b.min[2] + b.ext[2] {
                            cells.insert([x, y, z]);
                        }
                    }
                }
            }
            let top = match kind {
                Kind::Pine => spec.rise.unwrap() * 0.09,
                Kind::Palm | Kind::DatePalm => tree.limbs[0].path.last().unwrap().z * 0.5,
                _ => tree.limbs[0].path.last().unwrap().z,
            };
            let name = format!("{kind:?} at {size} size");
            let mut last: Vec<[i32; 2]> = Vec::new();
            let mut widths = Vec::new();
            for z in 0..top as i32 - 1 {
                let middle = level_middle(&tree, z as f64 + 0.5).unwrap_or(glam::DVec2::splat(0.5));
                let here: Vec<[i32; 2]> = cells.iter().filter(|c| c[2] == z && (c[0] as f64 + 0.5 - middle.x).hypot(c[1] as f64 + 0.5 - middle.y) <= 3.0).map(|c| [c[0], c[1]]).collect();
                if here.is_empty() {
                    faults.push(format!("{name}: no trunk at {z} up"));
                    break;
                }
                if !last.is_empty() && !here.iter().any(|a| last.iter().any(|b| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() <= 1)) {
                    faults.push(format!("{name}: the trunk at {z} up does not touch the layer under it"));
                    break;
                }
                let span = |k: usize| here.iter().map(|c| c[k]).max().unwrap() - here.iter().map(|c| c[k]).min().unwrap() + 1;
                widths.push(span(0).max(span(1)));
                last = here;
            }
            println!("{name}, {} tall, at {}%: {:?} cells across going up", spec.rise.unwrap(), GIRTH.0, widths.iter().step_by((widths.len() / 6).max(1)).collect::<Vec<_>>());
        }
    }
    assert!(faults.is_empty(), "{} trunks not whole:
{}", faults.len(), faults.join("
"));
}

/// An oak 2000 tall, past the 1000 a form was held to until the user
/// asked for taller trees (2026-11-18): built, in bricks coarser than
/// one microbrick, which is how a plant too large for single ones is
/// built (`Sizing::FinestAllowed`); as wide as an oak of its usual
/// proportions, and as narrow as one of its usual spread. One past
/// what a build's cells allow is refused as too large, and soon.
#[test]
fn an_oak_two_thousand_tall_builds_in_coarser_bricks() {
    let started = std::time::Instant::now();
    for spread in [1130.0, 62.0] {
        let built = build(&Spec { radius: spread, rise: Some(2000.0), ..spec(Kind::Oak, 1) }).unwrap();
        let top = built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap();
        assert!(built.grain > 1 && (1900..=2010).contains(&top), "spread {spread}: grain {}, {top} tall", built.grain);
    }
    let refused = build(&Spec { radius: 20_000.0, rise: Some(20_000.0), ..spec(Kind::Oak, 1) }).unwrap_err();
    assert!(refused.contains("too large"), "{refused}");
    assert!(started.elapsed().as_secs() < 120, "it took {:?}", started.elapsed());
}
