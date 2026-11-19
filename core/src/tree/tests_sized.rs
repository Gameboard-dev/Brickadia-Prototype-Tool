//! Tests of how large a plant is: that a plant in a pot keeps to its
//! container (the user, 2026-11-19: tulips and daffodils stood out past
//! the pot and over the front of a window box), and that the Size
//! control scales a whole plant.

use super::*;
use crate::spec::{build, Built, Form, Spec};

/// A plant of `kind` in its usual box, of `seed`, as the editor starts one.
fn potted(kind: Kind, seed: u64) -> Spec {
    let [wide, deep, tall] = usual_box(kind).unwrap();
    Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: deep / 2.0, stretch: DVec3::new(wide / deep, 1.0, 1.0), rise: Some(tall), tree: Tree { seed, ..Tree::of(kind) }, ..Spec::default() }
}

/// The container's footprint, across and front to back: the bounds of
/// its pot, rim, bowl, trough or planter.
fn footprint(built: &Built) -> ([i32; 2], [i32; 2]) {
    let container = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s <= crate::furniture::RIM).map(|(b, _)| b);
    container.fold(([i32::MAX; 2], [i32::MIN; 2]), |(lo, hi), b| ([lo[0].min(b.min[0]), lo[1].min(b.min[1])], [hi[0].max(b.min[0] + b.ext[0]), hi[1].max(b.min[1] + b.ext[1])]))
}

/// No cell of a plant in a pot is further past its container's footprint
/// than a leaf over the rim, and the plant as grown, before it is cut
/// there, reaches no further either: it is sized to its pot, and not only
/// cut to it (a cut flower is half a flower). Its flowers are sized to be
/// within the footprint, and are, but at a window box's least plant, 12
/// tall with heads 6 across in a trough 10 deep, where a petal's edge
/// may reach over the rim; so they too are held to the overhang. For
/// each kind in a pot and two hundred
/// seeds, which between them grow every plant a pot is given. Seeds 31,
/// 35 and 36 of a potted plant and 15 and 16 of a window box are the
/// user's: tulips, daffodils and daisies that stood out past the pot. A
/// window box is four plants fitted one by one, over a second each, so
/// it is tested at every fifth seed and the user's two, some forty, which
/// still give each of its five plants several times.
///
/// The seeds are shared out over threads: each build fits on threads of
/// its own too, but a small plant's fit is too short to keep them busy.
#[test]
fn a_plant_in_a_pot_keeps_to_its_container() {
    use crate::furniture::{OVERHANG, STEM};
    let mut asked: Vec<(Kind, u64)> = Vec::new();
    for kind in [Kind::Potted, Kind::Basket, Kind::WindowBox, Kind::Trellis] {
        asked.extend((0..200).filter(|seed| kind != Kind::WindowBox || seed % 5 == 0 || [15, 16].contains(seed)).map(|seed| (kind, seed)));
    }
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let worst: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers).map(|w| {
            let asked = &asked;
            scope.spawn(move || {
                let mut worst = Vec::new();
                for (kind, seed) in asked.iter().skip(w).step_by(workers) {
                    crate::furniture::PAST.with(|past| past.set(0.0));
                    let built = build(&potted(*kind, *seed)).unwrap();
                    // (the plant as grown, before it is cut to the rim: sized to the pot, and not only cut to it)
                    let grown = crate::furniture::PAST.with(|past| past.get());
                    let (lo, hi) = footprint(&built);
                    let past = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s >= STEM).map(|(b, _)| (0..2).map(|k| (lo[k] - b.min[k]).max(b.min[k] + b.ext[k] - hi[k])).max().unwrap()).max().unwrap_or(0);
                    if past > OVERHANG || grown > OVERHANG as f64 {
                        worst.push(format!("{kind:?} seed {seed}: {past} past, grown {grown:.1} past"));
                    }
                }
                worst
            })
        }).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(worst.is_empty(), "plants reach past their containers: {worst:?}");
}

/// A plant as the editor starts one of `kind`: its usual size, and a line
/// of three points for a kind that lies along one.
fn usual(kind: Kind) -> Spec {
    if usual_box(kind).is_some() {
        return potted(kind, 3);
    }
    let (tall, spread) = Tree::usual_size(kind);
    let at = DVec3::new(0.5, 0.5, 0.0);
    let points = if Tree::lies_along(kind) { vec![at - DVec3::X * 24.0, at, at + DVec3::X * 24.0] } else { vec![at] };
    Spec { form: Form::Tree, points, radius: spread, rise: Some(tall), tree: Tree { seed: 3, ..Tree::of(kind) }, ..Spec::default() }
}

/// How large a build's bricks are each way.
fn extent(built: &Built) -> DVec3 {
    let lo = built.bricks.iter().fold([i32::MAX; 3], |lo, b| [0, 1, 2].map(|k| lo[k].min(b.min[k])));
    let hi = built.bricks.iter().fold([i32::MIN; 3], |hi, b| [0, 1, 2].map(|k| hi[k].max(b.min[k] + b.ext[k])));
    DVec3::new((hi[0] - lo[0]) as f64, (hi[1] - lo[1]) as f64, (hi[2] - lo[2]) as f64)
}

/// The Size slider (the user, 2026-11-19: "Size scales everything"): a
/// plant of each category, a hedge on its line and a trellis with its
/// slats set, made half and twice its size, is built a box half and twice
/// as large each way, within rounding and the few parts that keep a
/// least size (a stem a cell thick); its spread keeps its proportion to
/// its height, and its counts and percentages are as they were. A size a
/// setting cannot reach is held at its limit and said.
#[test]
fn size_scales_a_plants_box_and_keeps_its_ratios() {
    let trellis = Spec { tree: Tree { pot: Pot { slats: 3, lattice: 1, climber: 1, ..Pot::default() }, ..potted(Kind::Trellis, 3).tree }, ..potted(Kind::Trellis, 3) };
    let plants = [Kind::Oak, Kind::Tulip, Kind::Boxwood, Kind::Hedge, Kind::Potted, Kind::WindowBox, Kind::Agave, Kind::Bracket, Kind::Vine].map(usual).into_iter().chain([trellis]);
    for spec in plants {
        let kind = spec.tree.kind;
        // (a plant in a pot by its container, which is laid by rule and so scales exactly: the plant in it is sized to it, see `a_plant_in_a_pot_keeps_to_its_container`)
        let measured = |spec: &Spec| {
            let built = build(spec).unwrap();
            if usual_box(spec.tree.kind).is_some() {
                let keep: Vec<bool> = built.shades.iter().map(|s| *s <= crate::furniture::RIM).collect();
                extent(&Built { bricks: built.bricks.iter().zip(&keep).filter(|(_, k)| **k).map(|(b, _)| *b).collect(), ..built })
            } else {
                extent(&built)
            }
        };
        let at = measured(&spec);
        assert_eq!(size_of(&spec), 100.0, "{kind:?}");
        // (three quarters and twice: at half, a hedge or a boxwood is
        // near the least size of its tufts, which keep their size; and a
        // kind held at three quarters, a fungus at its least height
        // already, is made larger alone)
        let factors = if resized(&spec, 0.75, 1000.0).1.is_empty() { [0.75, 2.0] } else { [1.5, 2.0] };
        for factor in factors {
            let (made, held) = resized(&spec, factor, 1000.0);
            assert!(held.is_empty(), "{kind:?} at {factor}: {held:?}");
            // (to the whole cell a height is rounded to)
            assert!((size_of(&made) - 100.0 * factor).abs() * Tree::usual_size(kind).0 / 100.0 <= 0.5, "{kind:?} at {factor}: Size reads {}", size_of(&made));
            // the ratios: spread to height, width to depth, and every count and percentage
            let ratio = |s: &Spec| s.radius / s.rise.unwrap();
            assert!((ratio(&made) / ratio(&spec) - 1.0).abs() < 0.1, "{kind:?} at {factor}: spread over height {} from {}", ratio(&made), ratio(&spec));
            assert!((made.stretch.x / spec.stretch.x - 1.0).abs() < 0.1, "{kind:?} at {factor}");
            let kept = |t: &Tree| Tree { pot: Pot { slats: 0, ..t.pot }, ..*t };
            assert_eq!(kept(&made.tree), kept(&spec.tree), "{kind:?} at {factor}");
            let now = measured(&made);
            let scaled = now / at;
            // Within a fifth each way, or 2 cells where that is more, for
            // rounding and the parts of least size (a bracket's shelf a few
            // cells thick, a vine one cell from its wall at any size). A
            // plant of another shape would be far outside it.
            let off = (0..3).find(|&k| (now[k] - at[k] * factor).abs() > (0.2 * at[k] * factor).max(2.0));
            assert!(off.is_none(), "{kind:?} made {factor} times its size is {scaled:?} times as large each way, from {at:?} to {now:?}");
        }
    }
    // a trellis's slats are scaled with it, and a mushroom at half its size is held at its least height, and says so
    assert_eq!(resized(&usual(Kind::Trellis), 2.0, 1000.0).0.tree.pot.slats, 0, "a trellis's slats as its width has them stay so");
    let porcini = resized(&usual(Kind::Porcini), 0.5, 1000.0);
    assert_eq!(porcini.0.rise, Some(Tree::least_height(Kind::Porcini)));
    assert_eq!(porcini.1, [Held { setting: "Height", at: 6.0, least: true, sliders: false }]);
    // a trellis is held where it still has its lattice, and says so
    let small = resized(&usual(Kind::Trellis), 0.5, 1000.0);
    assert_eq!((small.0.radius, small.1.iter().map(|h| h.setting).collect::<Vec<_>>()), (3.0, vec!["Depth"]));
    assert_eq!(too_small(Kind::Trellis, [18.0, 5.0, 28.0]).is_some(), too_small(Kind::Trellis, [18.0, 6.0, 28.0]).is_none());
    // and an oak at the sliders' most is held there
    assert!(resized(&usual(Kind::Oak), 20.0, 1000.0).1.iter().any(|h| h.setting == "Height" && !h.least && h.sliders));
}
