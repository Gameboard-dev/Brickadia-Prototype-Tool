//! Tests of ivy and vines (see `climber`): on the kinds that carry them
//! and trees big enough, and on nothing else; touching the wood they
//! climb, never floating and never buried in the bark; and a tree with its
//! box unticked the tree it was.

use super::*;
use crate::spec::{build, Built, Form, Spec};
use std::collections::{HashMap, HashSet, VecDeque};

fn spec_of(tree: Tree, height: f64) -> Spec {
    let (tall, wide) = Tree::usual_size(tree.kind);
    Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: (wide * height / tall).round(), rise: Some(height), tree, ..Spec::default() }
}

fn with_ivy(kind: Kind, seed: u64) -> Tree {
    Tree { seed, ivy: true, ..Tree::of(kind) }
}

#[test]
fn ivy_is_offered_on_the_kinds_that_carry_it_and_vines_on_the_kapok() {
    let carried: Vec<(Kind, Climber)> = PLANTS.iter().filter_map(|p| p.climber.map(|c| (p.kind, c))).collect();
    assert_eq!(carried, vec![(Kind::Oak, Climber::Ivy), (Kind::Beech, Climber::Ivy), (Kind::Birch, Climber::Ivy), (Kind::ScotsPine, Climber::Ivy), (Kind::Kapok, Climber::Vines)]);
    for plant in PLANTS.iter().filter(|p| p.climber.is_none()) {
        assert_eq!(climber_fits(&with_ivy(plant.kind, 1), 150.0), Err(Unfit::Kind), "{:?}", plant.kind);
    }
}

#[test]
fn a_tree_too_short_or_too_thin_for_ivy_has_none() {
    // (an oak is tall enough at 40, and its trunk is 4.8 across there; under 40 it is too short)
    assert_eq!(climber_fits(&with_ivy(Kind::Oak, 1), 44.0), Ok(Climber::Ivy));
    assert!(matches!(climber_fits(&with_ivy(Kind::Oak, 1), 36.0), Err(Unfit::Short { .. })));
    // (a birch's trunk is three cells across at any height, unless it is widened)
    assert!(matches!(climber_fits(&with_ivy(Kind::Birch, 1), 120.0), Err(Unfit::Thin { across: 3.0 })));
    assert_eq!(climber_fits(&Tree { girth: 180, ..with_ivy(Kind::Birch, 1) }, 120.0), Ok(Climber::Ivy));
    // (an oak's trunk made a third of its usual is too thin)
    assert!(matches!(climber_fits(&Tree { girth: 30, ..with_ivy(Kind::Oak, 1) }, 60.0), Err(Unfit::Thin { .. })));
    assert!(matches!(climber_fits(&with_ivy(Kind::Kapok, 1), 60.0), Err(Unfit::Short { least: 70.0, .. })));
    assert_eq!(climber_fits(&with_ivy(Kind::Kapok, 1), 90.0), Ok(Climber::Vines));
    // and what cannot be grown is unticked, with why
    let mut spec = spec_of(with_ivy(Kind::Oak, 1), 36.0);
    let note = settle(&mut spec).expect("a note");
    assert!(!spec.tree.ivy && note.starts_with("Ivy is left off") && note.contains("40"), "{note}");
    let mut spec = spec_of(with_ivy(Kind::Oak, 1), 60.0);
    assert_eq!(settle(&mut spec), None);
    assert!(spec.tree.ivy);
    // (the same through the settling every form has before it is built)
    let mut spec = spec_of(with_ivy(Kind::Pine, 1), 60.0);
    assert!(crate::spec::settle_orders(&mut spec).is_some() && !spec.tree.ivy);
}

#[test]
fn a_tree_too_small_for_ivy_is_the_same_tree_ticked_or_not() {
    let built = |ivy: bool| build(&spec_of(Tree { ivy, ..Tree::of(Kind::Oak) }, 36.0)).unwrap();
    let (a, b) = (built(false), built(true));
    assert_eq!((a.bricks.len(), &a.shades), (b.bricks.len(), &b.shades));
}

/// Each cell of a build with its colour number, and the cells two bricks
/// share: a cell filled whole by one brick is filled by no other (two
/// sloped bricks may each fill part of one, as the fit lays a ridge).
fn cells_and_shared(built: &Built) -> (HashMap<[i32; 3], u8>, Vec<[i32; 3]>) {
    let mut cells: HashMap<[i32; 3], u8> = HashMap::new();
    let mut whole: HashSet<[i32; 3]> = HashSet::new();
    let mut shared = Vec::new();
    for (c, shade, part) in crate::occupied::cells(&built.bricks, &built.shades) {
        let full = part == crate::occupied::Part::Whole;
        if whole.contains(&c) || (full && cells.contains_key(&c)) {
            shared.push(c);
        }
        if full {
            whole.insert(c);
        }
        cells.entry(c).or_insert(shade);
    }
    (cells, shared)
}

fn cells_of(built: &Built) -> HashMap<[i32; 3], u8> {
    let (cells, shared) = cells_and_shared(built);
    assert!(shared.is_empty(), "two bricks share the cell {:?}", shared[0]);
    cells
}

fn is_climber(shade: u8) -> bool {
    matches!(shade, IVY_STEM | IVY | IVY_DARK | IVY_LIGHT)
}

/// What is wrong with a build's ivy or vines, if anything, and how many
/// cells of them there are. They are to climb its wood: every cell of them
/// joined to a cell of trunk or limb through cells of them (at a face, an
/// edge or a corner), so that no group of them floats; every one at the
/// surface, with open air within two cells, so that none is buried deeper
/// in the bark than a patch's inner side goes; and no cell shared by two
/// bricks. (A birch's bark is marked black, `EXTRA`: wood too.)
fn faults(built: &Built, kind: Kind) -> (usize, Vec<String>) {
    let (cells, shared) = cells_and_shared(built);
    let mut wrong = Vec::new();
    if !shared.is_empty() {
        wrong.push(format!("{} cells shared by two bricks, as {:?}", shared.len(), &shared[..shared.len().min(3)]));
    }
    let ours: HashSet<[i32; 3]> = cells.iter().filter(|(_, s)| is_climber(**s)).map(|(c, _)| *c).collect();
    let near = |c: [i32; 3], r: i32| (-r..=r).flat_map(move |x| (-r..=r).flat_map(move |y| (-r..=r).map(move |z| [c[0] + x, c[1] + y, c[2] + z])));
    // (from the wood, through the climber's cells)
    let mut reached: HashSet<[i32; 3]> = HashSet::new();
    let wood = |s: u8| s == TRUNK || s == LIMB || (kind == Kind::Birch && s == EXTRA);
    let mut queue: VecDeque<[i32; 3]> = ours.iter().filter(|c| near(**c, 1).any(|n| cells.get(&n).is_some_and(|s| wood(*s)))).copied().collect();
    reached.extend(queue.iter().copied());
    while let Some(c) = queue.pop_front() {
        for n in near(c, 1) {
            if ours.contains(&n) && reached.insert(n) {
                queue.push_back(n);
            }
        }
    }
    let mut floating: Vec<[i32; 3]> = ours.iter().filter(|c| !reached.contains(*c)).copied().collect();
    if !floating.is_empty() {
        floating.sort();
        wrong.push(format!("{} of {} cells float, as {:?}", floating.len(), ours.len(), &floating[..floating.len().min(4)]));
    }
    let mut buried: Vec<[i32; 3]> = ours.iter().filter(|c| near(**c, 2).all(|n| cells.contains_key(&n))).copied().collect();
    if !buried.is_empty() {
        buried.sort();
        wrong.push(format!("{} cells are buried, as {:?}", buried.len(), &buried[..buried.len().min(4)]));
    }
    (ours.len(), wrong)
}

/// That a build's ivy or vines climb its wood ([`faults`]). Returns how
/// many cells of them there are.
fn climbs(built: &Built, kind: Kind, what: &str) -> usize {
    let (n, wrong) = faults(built, kind);
    assert!(wrong.is_empty(), "{what}: {}", wrong.join("; "));
    n
}

#[test]
fn ivy_climbs_the_trunk_and_limbs_and_never_floats_or_is_buried() {
    for (kind, height, seed) in [(Kind::Oak, 60.0, 1), (Kind::Oak, 70.0, 7), (Kind::Beech, 90.0, 3), (Kind::ScotsPine, 60.0, 2)] {
        let built = build(&spec_of(with_ivy(kind, seed), height)).unwrap();
        let n = climbs(&built, kind, &format!("{kind:?} {height} seed {seed}"));
        assert!(n > 150, "{kind:?}: only {n} cells of ivy");
        // (in leafy patches, its three tones, and its stems)
        let shades: HashSet<u8> = built.shades.iter().copied().filter(|s| is_climber(*s)).collect();
        assert!(shades.contains(&IVY) && shades.contains(&IVY_DARK), "{kind:?}: {shades:?}");
    }
}

#[test]
fn vines_climb_a_kapok_and_hang_from_its_limbs() {
    for seed in [1, 4] {
        let built = build(&spec_of(with_ivy(Kind::Kapok, seed), 110.0)).unwrap();
        let n = climbs(&built, Kind::Kapok, &format!("kapok seed {seed}"));
        assert!(n > 300, "kapok: only {n} cells of vines");
        // (and some hang: cells of stem under the lowest limb's fork, away from the trunk)
        let cells = cells_of(&built);
        let hanging = cells.iter().filter(|(c, s)| **s == IVY_STEM && (c[0] * c[0] + c[1] * c[1]) as f64 > 15.0 * 15.0 && c[2] < 60).count();
        assert!(hanging > 20, "kapok seed {seed}: {hanging} cells hang");
    }
}

#[test]
fn a_tree_with_its_box_unticked_is_grown_as_it_was() {
    // (the climber is grown from numbers of its own, after the tree: the tree's parts are the first, unchanged)
    for kind in [Kind::Oak, Kind::Kapok] {
        let height = if kind == Kind::Kapok { 100.0 } else { 60.0 };
        let (tall, wide) = Tree::usual_size(kind);
        let spread = wide * height / tall;
        let (_, _, _, bare) = Model::grow(&Tree::of(kind), height, spread, &[], None, false);
        let (_, _, _, clad) = Model::grow(&with_ivy(kind, Tree::of(kind).seed), height, spread, &[], None, false);
        assert!(clad.parts.len() > bare.parts.len());
        assert_eq!(format!("{:?}", bare.parts.iter().map(|p| p.shape).collect::<Vec<_>>()), format!("{:?}", clad.parts[..bare.parts.len()].iter().map(|p| p.shape).collect::<Vec<_>>()));
        assert!(clad.parts[bare.parts.len()..].iter().all(|p| is_climber(p.shade)));
    }
}

/// The Growth slider (the user, 2026-11-22: "For vines and for ivy, there
/// should be a slider that determines its length (vines) of extent of
/// growth (ivy)"): at its least, its start and its most, the ivy covers
/// more cells each time, and the vines' stems are longer, every cell still
/// climbing the wood, none floating, buried or sharing a cell. Ivy at the
/// least stays low on the trunk, and at the most reaches higher than at the
/// start; vines at the most hang lower than at the start.
#[test]
fn growth_grows_ivy_further_and_vines_longer() {
    let (least, most, start) = GROWTH;
    for (kind, height, seed) in [(Kind::Oak, 70.0, 7), (Kind::Beech, 90.0, 3), (Kind::ScotsPine, 60.0, 2), (Kind::Kapok, 110.0, 1), (Kind::Kapok, 180.0, 2)] {
        let mut was: Option<(usize, usize, i32, i32)> = None;
        for growth in [least, start, most] {
            let what = format!("{kind:?} seed {seed} at {growth}");
            let built = build(&spec_of(Tree { growth, ..with_ivy(kind, seed) }, height)).unwrap();
            let n = climbs(&built, kind, &what);
            let cells = cells_of(&built);
            let climber: Vec<[i32; 3]> = cells.iter().filter(|(_, s)| is_climber(**s)).map(|(c, _)| *c).collect();
            let stems = cells.values().filter(|s| **s == IVY_STEM).count();
            let high = climber.iter().map(|c| c[2]).max().unwrap();
            // (the lowest cell of it away from the trunk: what hangs from a limb, where the stems up the trunk are not)
            let hung = climber.iter().filter(|c| c[0] * c[0] + c[1] * c[1] > 15 * 15).map(|c| c[2]).min().unwrap_or(i32::MAX);
            println!("{what}: {n} cells, {stems} of stem, up to {high}, hanging to {hung}");
            if let Some((n0, stems0, high0, hung0)) = was {
                assert!(n > n0, "{what}: {n} cells, {n0} before");
                if kind == Kind::Kapok {
                    assert!(stems > stems0 && hung <= hung0, "{what}: {stems} cells of stem hanging to {hung}, {stems0} to {hung0} before");
                } else {
                    assert!(high >= high0, "{what}: up to {high}, {high0} before");
                }
            }
            was = Some((n, stems, high, hung));
        }
    }
}


/// The trees found with their climber floating or buried at the start
/// (growth 50), before [`climber`]'s rules against it: a kapok 150 tall at
/// seed 18, the leaves at a hanging stem's end cut off from it by the fit
/// (23 cells); a beech 120 tall at seed 2 and a birch 100 tall at seed 15
/// with its trunk widened to 180%, a cell of ivy buried each (and the
/// birch more as its ivy grows on). Each at 0, 50 and 100, built side by
/// side: no group of climber cells floats, none is buried, no cell shared.
#[test]
fn the_trees_once_floating_or_buried_are_clean_at_any_growth() {
    let trees = [(Kind::Kapok, 150.0, 100, 18), (Kind::Beech, 120.0, 100, 2), (Kind::Birch, 100.0, 180, 15)];
    let jobs: Vec<(Kind, f64, i32, u64, i32)> = trees.iter().flat_map(|&(kind, height, girth, seed)| [0, 50, 100].map(move |growth| (kind, height, girth, seed, growth))).collect();
    let said: Vec<String> = crate::par::Threads::available().map(jobs.len(), 1, |i| {
        let (kind, height, girth, seed, growth) = jobs[i];
        let (n, wrong) = faults(&build(&spec_of(Tree { girth, growth, ..with_ivy(kind, seed) }, height)).unwrap(), kind);
        assert!(n > 0, "{kind:?} at {growth}: no climber grown");
        wrong.iter().map(|w| format!("{kind:?} {height} tall, trunk {girth}%, seed {seed}, at {growth}: {w}")).collect::<Vec<_>>()
    }).concat();
    assert!(said.is_empty(), "{}", said.join("\n"));
}

/// How many cells of a build's ivy are out along its limbs: higher than
/// the trunk's top (by the tree's skeleton) and further from its axis than
/// its rim and four cells more.
fn out_along_the_limbs(built: &Built, tree: &Tree, height: f64) -> usize {
    let (tall, wide) = Tree::usual_size(tree.kind);
    let (_, _, _, bare) = Model::grow(&Tree { ivy: false, ..*tree }, height, wide * height / tall, &[], None, false);
    let (axis, rim) = (*bare.limbs[0].path.last().unwrap(), *bare.limbs[0].radius.last().unwrap());
    let flat = |c: &[i32; 3]| ((c[0] as f64 + 0.5 - axis.x).powi(2) + (c[1] as f64 + 0.5 - axis.y).powi(2)).sqrt();
    cells_of(built).iter().filter(|(c, s)| is_climber(**s) && c[2] as f64 > axis.z && flat(c) > rim + 4.0).count()
}

/// Old ivy creeps on along the main limbs (the user, 2026-11-22, of an oak
/// at 100: "the ivy on the oak tree ... appears to end at the top of the
/// trunk. Real ivy would creep up the branches also at least a little bit
/// at the highest growth level"): grown on, a run passes under the leaves
/// to the open bark beyond, and a second climbs each limb's other side.
/// Before, a run stopped for good at the first leaves over its limb: an
/// oak 110 tall at seed 3 had 89 cells out along its limbs at 50 and 224
/// at 100; now over five times as many at 100 as at 50, every cell still
/// climbing the wood.
#[test]
fn old_ivy_creeps_out_along_the_limbs() {
    let jobs: Vec<(f64, u64, i32)> = [(110.0, 3), (60.0, 1)].iter().flat_map(|&(height, seed)| [0, 50, 75, 100].map(move |growth| (height, seed, growth))).collect();
    let got: Vec<(usize, Vec<String>)> = crate::par::Threads::available().map(jobs.len(), 1, |i| {
        let (height, seed, growth) = jobs[i];
        let tree = Tree { growth, ..with_ivy(Kind::Oak, seed) };
        let built = build(&spec_of(tree, height)).unwrap();
        (out_along_the_limbs(&built, &tree, height), faults(&built, Kind::Oak).1)
    });
    for (row, job) in got.chunks(4).zip(jobs.chunks(4)) {
        let what = format!("oak {} tall, seed {}", job[0].0, job[0].1);
        let out: Vec<usize> = row.iter().map(|(n, _)| *n).collect();
        println!("{what}: {out:?} cells out along the limbs at 0, 50, 75, 100");
        assert!(row.iter().all(|(_, wrong)| wrong.is_empty()), "{what}: {:?}", row.iter().map(|(_, w)| w.join("; ")).collect::<Vec<_>>());
        assert!(out[0] == 0 && out[1] > 0 && out[2] > out[1] && out[3] > out[2] && out[3] > 5 * out[1], "{what}: {out:?}");
    }
}
