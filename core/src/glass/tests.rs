use super::*;
use crate::curves::ArchType;
use crate::shapes::CellBrick;
use crate::spec::build_with;
use std::collections::{HashMap, HashSet};

fn glazed(spec: Spec) -> Built {
    build_with(&Spec { glass: Some(spec.glass.unwrap_or(Glass::USUAL)), ..spec }, true, Threads::ONE).unwrap()
}

/// A hollow sphere of radius 30 with a wall 4 through, about a cell's middle.
fn ball(corners: i32) -> Spec {
    Spec { form: Form::Sphere, points: vec![DVec3::splat(0.5)], radius: 30.0, thick: 4.0, glass: Some(Glass { corners, ..Glass::USUAL }), ..Spec::default() }
}

fn dome(corners: i32) -> Spec {
    Spec { cut: Some((0.0, f64::INFINITY)), ..ball(corners) }
}

/// A round arch 41 across and 60 deep, its band 4 thick: a greenhouse.
fn greenhouse() -> Spec {
    Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-20.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 0.5)], thick: 4.0, depth: 60, glass: Some(Glass::USUAL), ..Spec::default() }
}

/// A box 80 long, 30 wide and 24 tall with walls 3 through: a glass room.
fn room() -> Spec {
    Spec { form: Form::Cube, points: vec![DVec3::new(0.0, 0.0, 12.0)], radius: 40.0, stretch: DVec3::new(1.0, 0.375, 0.3), thick: 3.0, glass: Some(Glass::USUAL), ..Spec::default() }
}

/// A solid box 61 by 3 by 41: one window, through its 3.
fn window() -> Spec {
    Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 30.5, stretch: DVec3::new(1.0, 3.0 / 61.0, 41.0 / 61.0), fill: true, glass: Some(Glass::USUAL), ..Spec::default() }
}

/// Which part each cell is, by the bricks that hold it.
fn parts(built: &Built) -> HashMap<[i32; 3], u8> {
    let mut at = HashMap::new();
    for (brick, &shade) in built.bricks.iter().zip(&built.shades) {
        for cell in brick.cells() {
            assert!(at.insert(cell, shade).is_none(), "two bricks share the cell {cell:?}");
        }
    }
    at
}

#[test]
fn every_brick_is_frame_or_glass_and_both_are_there() {
    for (name, spec) in [("sphere", ball(6)), ("octagon dome", dome(8)), ("dome", dome(6)), ("greenhouse", greenhouse()), ("room", room()), ("window", window())] {
        let built = glazed(spec);
        assert_eq!(built.shades.len(), built.bricks.len(), "{name}");
        assert!(built.shades.iter().all(|s| matches!(*s, FRAME | PANE)), "{name}");
        let panes = built.shades.iter().filter(|s| **s == PANE).count();
        assert!(panes > 0 && panes < built.bricks.len(), "{name}: {panes} panes of {}", built.bricks.len());
        // (and no cell is two bricks', frame and glass included)
        parts(&built);
    }
}

#[test]
fn a_window_has_its_pane_at_the_middle_of_a_frame_through_its_depth() {
    let built = glazed(window());
    let (lo, _) = crate::shapes::bounds(&built.bricks).unwrap();
    for (brick, &shade) in built.bricks.iter().zip(&built.shades) {
        assert_eq!(brick.mask, CUBE);
        if shade == PANE {
            // (3 deep: the pane is the middle one)
            assert_eq!((brick.min[1] - lo[1], brick.ext[1]), (1, 1), "a pane off the middle: {brick:?}");
        } else {
            assert_eq!(brick.ext[1], 3, "a bar not through the whole window: {brick:?}");
        }
    }
}

/// The panes of every length are within the limits, wherever the length
/// leaves room for one of the least width; and the bars are the mirror
/// image of themselves.
#[test]
fn panes_are_within_the_limits() {
    for bar in LEAST_FRAME..=MOST_FRAME {
        for pane in [LEAST_PANE, 10, 16, 33, MOST_PANE] {
            for len in 2 * bar + 1..400 {
                let starts = bars(len, bar, pane).unwrap();
                let widths: Vec<i32> = starts.windows(2).map(|w| w[1] - w[0] - bar).collect();
                assert_eq!((starts[0], starts[starts.len() - 1] + bar), (0, len));
                if len >= LEAST_PANE + 2 * bar {
                    assert!(widths.iter().all(|w| (LEAST_PANE..=MOST_PANE).contains(w)), "len {len}, bar {bar}, pane {pane}: {widths:?}");
                }
                assert!(widths.iter().max().unwrap() - widths.iter().min().unwrap() <= 1, "len {len}: {widths:?}");
                let back: Vec<i32> = starts.iter().rev().map(|s| len - bar - s).collect();
                assert_eq!(starts, back, "len {len}, bar {bar}, pane {pane}");
            }
            assert!(bars(2 * bar, bar, pane).is_none());
        }
    }
    // and on a box as built: each run of glass along a face is within them
    let built = glazed(Spec { glass: Some(Glass { pane: 10, frame: 1, ..Glass::USUAL }), ..window() });
    let mut columns: Vec<i32> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == PANE).map(|(b, _)| b.ext[0]).collect();
    columns.sort_unstable();
    columns.dedup();
    assert!(columns.iter().all(|w| (LEAST_PANE..=MOST_PANE).contains(w)), "{columns:?}");
}

/// Each place on a dome's wall is glass or frame: looking out from the
/// middle in any direction above its rim, something is met. The frame is
/// one piece, every bar joined to the rest. And straight up there is a
/// pane, held by the frame round it, and not a bar or a hole.
#[test]
fn a_dome_is_closed_and_has_a_pane_at_the_top() {
    for corners in [6, 8] {
        let built = glazed(dome(corners));
        let at = parts(&built);
        let middle = DVec3::splat(0.5);
        let mut holes = 0;
        for i in 0..400 {
            // (directions spread over the half above the rim, by the golden angle)
            let z = 0.05 + 0.95 * (i as f64 + 0.5) / 400.0;
            let turn = i as f64 * 2.399_963;
            let r = (1.0 - z * z).sqrt();
            let way = DVec3::new(r * turn.cos(), r * turn.sin(), z);
            let met = (0..140).any(|s| at.contains_key(&(middle + way * (20.0 + s as f64 * 0.1)).floor().to_array().map(|v| v as i32)));
            holes += !met as usize;
        }
        assert_eq!(holes, 0, "{corners} corners: {holes} ways out of 400");
        // the top: the highest cell straight over the middle is glass
        let top = (0..40).rev().find_map(|z| at.get(&[0, 0, z])).copied();
        assert_eq!(top, Some(PANE), "{corners} corners");
        // the frame is in one piece (cells touching by a face, an edge or a corner)
        let frame: HashSet<[i32; 3]> = at.iter().filter(|(_, s)| **s == FRAME).map(|(c, _)| *c).collect();
        let first = *frame.iter().min().unwrap();
        let (mut seen, mut next) = (HashSet::from([first]), vec![first]);
        while let Some(c) = next.pop() {
            for d in 0..27 {
                let n = [c[0] + d % 3 - 1, c[1] + d / 3 % 3 - 1, c[2] + d / 9 - 1];
                if frame.contains(&n) && seen.insert(n) {
                    next.push(n);
                }
            }
        }
        let apart: Vec<&[i32; 3]> = frame.iter().filter(|c| !seen.contains(*c)).collect();
        assert!(apart.is_empty(), "{corners} corners: the frame is in pieces, these apart: {apart:?}");
    }
}

/// A sphere too small for a pane of the least width between its bars is a
/// bubble of glass, with no frame but the rim of a dome.
#[test]
fn a_small_sphere_is_plain_glass() {
    let small = glazed(Spec { radius: 5.0, thick: 2.0, ..ball(6) });
    assert!(small.shades.iter().all(|s| *s == PANE));
    let small = glazed(Spec { radius: 5.0, thick: 2.0, ..dome(6) });
    let rim = small.bricks.iter().zip(&small.shades).filter(|(_, s)| **s == FRAME);
    // (the base is at 1, the face above the middle's row of cells, as a plain dome's is; the rim a bar of 2 above it)
    assert!(rim.clone().count() > 0 && rim.clone().all(|(b, _)| b.min[2] < 3), "a frame above the rim");
}

/// Mirror images of each other, the bricks of a form that is its own
/// mirror image along `axis`.
fn mirrored(built: &Built, axis: usize) -> bool {
    let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
    let flip = |b: &CellBrick| {
        let mut m = *b;
        m.min[axis] = lo[axis] + hi[axis] - b.min[axis] - b.ext[axis];
        m.mask = crate::shapes::mirror_mask(b.mask, axis);
        m
    };
    let cells = |of: &dyn Fn(&CellBrick) -> CellBrick| -> Vec<(u8, [i32; 3], u8)> {
        let mut all: Vec<(u8, [i32; 3], u8)> = built.bricks.iter().zip(&built.shades).flat_map(|(b, s)| {
            let b = of(b);
            // (cell by cell: the same bricks joined in another order are the same glass)
            let unit = if b.mask == CUBE { Some(CUBE) } else { None };
            b.cells().map(move |c| (unit.unwrap_or(b.mask), c, *s)).collect::<Vec<_>>()
        }).collect();
        all.sort_unstable();
        all
    };
    let (plain, flipped) = (cells(&|b| *b), cells(&flip));
    // (stretched ramps keep their mask over several cells, so compare the cubes cell by cell and the rest as bricks)
    plain.iter().filter(|c| c.0 == CUBE).eq(flipped.iter().filter(|c| c.0 == CUBE))
}

#[test]
fn a_symmetric_form_is_glazed_symmetrically() {
    // hexagons: the icosahedron has its corner straight up and is its own mirror image across x
    assert!(mirrored(&glazed(ball(6)), 0), "hexagon sphere across x");
    assert!(mirrored(&glazed(dome(6)), 0), "hexagon dome across x");
    for axis in 0..2 {
        assert!(mirrored(&glazed(dome(8)), axis), "octagon dome across {axis}");
    }
    for axis in 0..3 {
        assert!(mirrored(&glazed(room()), axis), "room across {axis}");
        assert!(mirrored(&glazed(window()), axis), "window across {axis}");
    }
    // a greenhouse: along its depth, and from foot to foot
    assert!(mirrored(&glazed(greenhouse()), 1), "greenhouse along its depth");
    assert!(mirrored(&glazed(greenhouse()), 0), "greenhouse from foot to foot");
}

#[test]
fn glazing_is_the_same_every_time_and_on_any_number_of_threads() {
    for spec in [dome(6), dome(8), greenhouse(), room()] {
        let spec = Spec { glass: spec.glass, ..spec };
        let once = build_with(&spec, true, Threads::ONE).unwrap();
        let again = build_with(&spec, true, Threads::forced(4)).unwrap();
        assert_eq!((&once.bricks, &once.shades), (&again.bricks, &again.shades), "{:?}", spec.form);
    }
}

/// Glass changes nothing on a form that does not take it, and a form that
/// does is built plain without it.
#[test]
fn glass_on_another_form_changes_nothing() {
    let circle = Spec { form: Form::Circle, points: vec![DVec3::splat(0.5)], radius: 12.0, thick: 3.0, ..Spec::default() };
    let plain = build_with(&circle, true, Threads::ONE).unwrap();
    let glassy = build_with(&Spec { glass: Some(Glass::USUAL), ..circle }, true, Threads::ONE).unwrap();
    assert_eq!((plain.bricks, plain.shades), (glassy.bricks, glassy.shades));
}

#[test]
fn glass_is_saved_and_read_back() {
    use crate::report::{parse_spec, spec_text};
    for glass in [Glass::USUAL, Glass { pane: 40, frame: 1, corners: 8, clear: 35 }, Glass { pane: LEAST_PANE, frame: MOST_FRAME, corners: 6, clear: 0 }] {
        let spec = Spec { glass: Some(glass), ..dome(6) };
        let text = spec_text(&spec);
        assert!(text.contains(&format!("glass = {},{},{},{}\n", glass.pane, glass.frame, glass.corners, glass.clear)), "{text}");
        assert_eq!(parse_spec(&text).unwrap().glass, Some(glass));
    }
    // a form with none says nothing of it, so its save is as it was before glass
    assert!(!spec_text(&Spec::default()).contains("glass"));
    assert_eq!(parse_spec("glass = none").unwrap().glass, None);
    // left out, a value is as glass starts out; past its range, it is held to it
    assert_eq!(parse_spec("glass = 24").unwrap().glass, Some(Glass { pane: 24, ..Glass::USUAL }));
    assert_eq!(parse_spec("glass = 1,9,7,150").unwrap().glass, Some(Glass { pane: LEAST_PANE, frame: MOST_FRAME, corners: 8, clear: 100 }));
    assert!(parse_spec("glass = 16,2,6,80,1").is_err() && parse_spec("glass = clear").is_err());
}

#[test]
fn transparency_maps_to_intensity() {
    // (a low intensity is the clearer, unless the constant says otherwise)
    let expected: [(i32, u8); 7] = [(100, 0), (80, 2), (75, 3), (50, 5), (24, 8), (0, 10), (-5, 10)];
    for (clear, low_is_clear) in expected {
        assert_eq!(intensity(clear), if CLEARER_AT_HIGHER { 10 - low_is_clear } else { low_is_clear }, "{clear}%");
    }
    // the usual setting is the intensity of the user's own greenhouse panes
    assert_eq!(intensity(Glass::USUAL.clear), 2);
    assert!((0..=100).all(|c| intensity(c) <= 10));
}

/// How long glazing takes, against the same form plain. Run by hand:
/// `cargo test --release -p brickloft-core how_long_glazing_takes -- --ignored --nocapture`.
#[test]
#[ignore]
fn how_long_glazing_takes() {
    let timed = |spec: &Spec| {
        let started = std::time::Instant::now();
        let built = build_with(spec, true, Threads::available()).unwrap();
        (started.elapsed().as_secs_f64() * 1000.0, built.bricks.len())
    };
    for (name, spec) in [("dome 60", Spec { radius: 60.0, ..dome(6) }), ("octagon dome 60", Spec { radius: 60.0, ..dome(8) }), ("greenhouse", greenhouse()), ("room", room())] {
        let (glazed_ms, glazed_bricks) = timed(&spec);
        let (plain_ms, plain_bricks) = timed(&Spec { glass: None, ..spec });
        println!("{name}: glazed {glazed_ms:.0} ms, {glazed_bricks} bricks; plain {plain_ms:.0} ms, {plain_bricks} bricks");
    }
}
