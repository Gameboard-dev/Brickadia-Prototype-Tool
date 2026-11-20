//! Tests of the jungle's plants (see `jungle`): that each builds at the
//! heights a Tropical landscape gives it with nothing floating, keeps to
//! its height and spread, is one plant for one seed, and is written to a
//! save and read back; that a kapok stands on plank buttresses; and that
//! a trunk is where [`Trunk::face`] says, which is what an orchid and a
//! liana are set against.

use super::*;
use crate::spec::{build, Built, Form, Spec};
use glam::DVec2;
use std::collections::{HashSet, VecDeque};

/// The jungle's kinds.
fn jungle() -> Vec<Kind> {
    PLANTS.iter().filter(|p| p.salt >= 47).map(|p| p.kind).collect()
}

/// The heights a kind is tested at: the least and the most a landscape
/// gives it, or half its usual height and its usual height for the kapok
/// and the liana, whose heights go by the patch and by their tree.
fn heights(kind: Kind) -> [f64; 2] {
    let usual = Tree::usual_size(kind).0;
    crate::grass::land::jungle_heights(kind).map_or([(usual * 0.5).round(), usual], |(least, most)| [least, most])
}

fn spec_of(tree: Tree, height: f64, spread: f64) -> Spec {
    Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: spread, rise: Some(height), grain: 0, tree, ..Spec::default() }
}

/// Its spread at `height`, in its kind's proportions.
fn spread_at(kind: Kind, height: f64) -> f64 {
    let (tall, wide) = Tree::usual_size(kind);
    (wide * height / tall).round().max(3.0)
}

fn grow(tree: Tree, height: f64) -> Built {
    build(&spec_of(tree, height, spread_at(tree.kind, height))).unwrap_or_else(|e| panic!("{:?} at {height}: {e}", tree.kind))
}

/// The pieces a build falls into, cells that touch at a face, an edge or a corner being of one piece.
fn pieces(built: &Built) -> Vec<Vec<[i32; 3]>> {
    let cells: HashSet<[i32; 3]> = built.bricks.iter().flat_map(|b| b.cells()).collect();
    let mut seen: HashSet<[i32; 3]> = HashSet::new();
    let mut out = Vec::new();
    for start in &cells {
        if !seen.insert(*start) {
            continue;
        }
        let (mut piece, mut queue) = (vec![*start], VecDeque::from([*start]));
        while let Some(c) = queue.pop_front() {
            for n in (-1..=1).flat_map(|dz| (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| [c[0] + dx, c[1] + dy, c[2] + dz]))) {
                if cells.contains(&n) && seen.insert(n) {
                    piece.push(n);
                    queue.push_back(n);
                }
            }
        }
        out.push(piece);
    }
    out
}

/// Each of the jungle's kinds, at the least and the most a landscape
/// grows it and at two seeds (the banana with its fruit at the second),
/// builds; stands on the ground, or for an orchid against the face of its
/// box it grows on; has no piece floating free; reaches between three
/// quarters of its height and a little over it; and keeps within its
/// spread, but for a cell or two of a leaf's tip.
#[test]
fn each_jungle_plant_builds_at_its_sizes_and_keeps_to_them_with_nothing_floating() {
    for kind in jungle() {
        for height in heights(kind) {
            let spread = spread_at(kind, height);
            for seed in [1, 2] {
                let tree = Tree { seed, extras: seed == 2 && kind == Kind::Banana, ..Tree::of(kind) };
                let built = grow(tree, height);
                let name = format!("{kind:?} {height} tall, spread {spread}, seed {seed}");
                assert!(built.bricks.len() > 10, "{name}: {} bricks", built.bricks.len());
                let top = built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap() as f64;
                assert!(top >= 0.75 * height && top <= 1.1 * height + 1.0, "{name}: reaches {top}");
                // (from its point's cell)
                let reach = built.bricks.iter().flat_map(|b| b.cells()).map(|c| DVec2::new(c[0] as f64, c[1] as f64).length()).fold(0.0, f64::max);
                assert!(reach <= 1.3 * spread + 3.0, "{name}: reaches {reach:.1} to a side");
                let face = (0.5 + spread).floor() as i32 - 1;
                let against = kind == Kind::Orchid;
                for piece in pieces(&built) {
                    let held = if against { piece.iter().any(|c| c[1] >= face) } else { piece.iter().any(|c| c[2] == 0) };
                    assert!(held, "{name}: a piece of {} cells floats, at {:?}", piece.len(), piece[0]);
                }
                if against {
                    assert!(built.bricks.iter().all(|b| b.min[1] + b.ext[1] <= face + 1), "{name}: past the face it grows on");
                }
            }
        }
    }
}

/// One seed is one plant, on any number of threads, and another seed another.
#[test]
fn a_jungle_plant_is_one_plant_per_seed_and_another_for_another() {
    for kind in jungle() {
        let height = heights(kind)[0];
        let spec = spec_of(Tree { seed: 5, ..Tree::of(kind) }, height, spread_at(kind, height));
        let one = crate::spec::build_with(&spec, true, crate::par::Threads::ONE).unwrap();
        let many = crate::spec::build_with(&spec, true, crate::par::Threads::available()).unwrap();
        assert_eq!((&one.bricks, &one.shades), (&many.bricks, &many.shades), "{kind:?}: the threads changed it");
        let other = build(&Spec { tree: Tree { seed: 6, ..spec.tree }, ..spec.clone() }).unwrap();
        assert_ne!(one.bricks, other.bricks, "{kind:?}: two seeds gave one plant");
    }
}

/// Each is written to a save by its own word and read back as it was.
#[test]
fn a_jungle_plants_settings_survive_a_save() {
    use crate::report::{parse_spec, spec_text};
    for kind in jungle() {
        let tree = Tree { seed: 9, fullness: 33, count: Tree::count_range(kind).1, bend: 71, extras: true, ..Tree::of(kind) };
        let text = spec_text(&spec_of(tree, 30.0, 10.0));
        assert!(text.contains(&format!("tree = {},", kind.plant().word)), "{text}");
        assert_eq!(parse_spec(&text).unwrap().tree, tree, "{text}");
    }
}

/// A kapok stands on plank buttresses: at its foot it reaches over twice
/// as far from its middle as its trunk does half way up to its limbs,
/// and the planks are thin, so that its foot is mostly air between them;
/// and none is on its low y side, where a liana climbs.
#[test]
fn a_kapok_stands_on_plank_buttresses_clear_of_its_low_y_side() {
    for seed in 1..=4 {
        let tree = Tree { seed, ..Tree::of(Kind::Kapok) };
        let built = grow(tree, 120.0);
        let cells: Vec<[i32; 3]> = built.bricks.iter().flat_map(|b| b.cells()).collect();
        let at = |z: i32| cells.iter().filter(|c| c[2] == z).map(|c| DVec2::new(c[0] as f64, c[1] as f64)).collect::<Vec<_>>();
        let reach = |layer: &[DVec2]| layer.iter().map(|p| p.length()).fold(0.0, f64::max);
        let trunk = Model::new(&tree, DVec3::ZERO, 120.0, spread_at(Kind::Kapok, 120.0)).limbs[0].clone();
        let bole = trunk.path.last().unwrap().z;
        let (foot, middle) = (at(1), at((bole * 0.5) as i32));
        assert!(reach(&foot) > 2.0 * reach(&middle), "seed {seed}: its foot reaches {:.1}, its trunk {:.1}", reach(&foot), reach(&middle));
        // (air between the planks: the foot's layer is under half the disc it reaches round)
        assert!((foot.len() as f64) < 0.5 * PI * reach(&foot).powi(2), "seed {seed}: {} cells at its foot", foot.len());
        let low_y = foot.iter().filter(|p| p.length() > reach(&middle) + 1.5 && p.y < 0.0 && p.x.abs() < -p.y * 0.4).count();
        assert_eq!(low_y, 0, "seed {seed}: a plank on its low y side");
    }
}

/// [`Trunk::face`] is where the trunk is: a cell and a fifth outside the
/// face it gives is outside the tree, and as far inside it is inside (a
/// palm's rings widen to their tops, and its face is half way), at heights up
/// a kapok, a palm leaning and a date palm, at its middle and to a side.
#[test]
fn a_trunks_face_is_where_the_tree_is() {
    for (kind, height, bend) in [(Kind::Kapok, 120.0, 30), (Kind::Palm, 90.0, 80), (Kind::DatePalm, 90.0, 10)] {
        let tree = Tree { seed: 3, bend, ..Tree::of(kind) };
        let spread = spread_at(kind, height);
        let model = Model::new(&tree, DVec3::ZERO, height, spread);
        let trunk = trunk(&tree, height, spread).unwrap();
        for share in [0.2, 0.4, 0.6] {
            for aside in [0.0, 1.0] {
                let z = trunk.top() * share;
                let (middle, deep) = trunk.face(z, aside).unwrap();
                let on = |out: f64| model.eval(DVec3::new(middle.x + aside, middle.y - out, z));
                assert!(on(deep - 1.2) < 0.0 && on(deep + 1.2) > 0.0, "{kind:?} at {z:.0}, {aside} aside: face {deep:.2} from {middle:?}, {:.2} inside and {:.2} outside", on(deep - 1.2), on(deep + 1.2));
            }
        }
    }
    assert!(trunk(&Tree::of(Kind::Monstera), 20.0, 10.0).is_none());
}
