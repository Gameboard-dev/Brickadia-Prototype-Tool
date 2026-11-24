use super::*;
use crate::orient::{Models, Solver};
use crate::shapes::{shape_info, Kind, CUBE};
use std::collections::HashSet;

fn at(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x + 0.5, y + 0.5, z + 0.5)
}

#[test]
fn a_solid_box_with_sunk_mortar_is_a_core_of_mortar_under_a_shell_of_bricks() {
    for (style, size) in [("bricks", [24.0, 24.0, 24.0]), ("cobblestone", [24.0, 24.0, 24.0]), ("bricks", [40.0, 12.0, 30.0])] {
        let index = crate::pattern::STYLES.iter().position(|s| s.name == style).unwrap();
        let mosaic = crate::pattern::Mosaic { style: index, size: 2, bevel: false, border: 0, seed: 3, mortar: true, sunk: true, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] };
        let spec = Spec { form: Form::Cube, points: vec![at(0.0, 0.0, size[2] / 2.0)], radius: size[1] / 2.0, stretch: DVec3::new(size[0] / size[1], 1.0, size[2] / size[1]), fill: true, mosaic: Some(mosaic), ..Spec::default() };
        let built = check(&spec);
        let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
        let what = format!("{style} {size:?}");
        // The mortar is the core alone, a cell in from every face, and the
        // core and the bricks reaching into it (a corner brick's block, the
        // top and bottom courses half a brick deep: see
        // `pattern::wrap_box`) fill it.
        let core: Vec<&CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == 0).map(|(b, _)| b).collect();
        assert!(core.iter().all(|b| b.mask == CUBE && (0..3).all(|k| b.min[k] == lo[k] + 1 || b.min[k] > lo[k] + 1) && (0..3).all(|k| b.min[k] + b.ext[k] <= hi[k] - 1)), "{what}: mortar outside the core");
        let within = |c: &[i32; 3]| (0..3).all(|k| c[k] > lo[k] && c[k] < hi[k] - 1);
        let cells = built.bricks.iter().flat_map(|b| b.cells()).filter(within).count() as i64;
        assert_eq!(cells, (0..3).map(|k| (hi[k] - lo[k] - 2) as i64).product::<i64>(), "{what}: the core is not whole");
        // every other brick is the shell, at the outside of some face, and the shell has gaps on every face for the mortar
        let outer = |b: &CellBrick| (0..3).any(|k| b.min[k] == lo[k] || b.min[k] + b.ext[k] == hi[k]);
        assert!(built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s != 0).all(|(b, _)| outer(b)), "{what}: a brick of the shell is not at a face");
        for (axis, layer) in (0..3).flat_map(|k| [(k, lo[k]), (k, hi[k] - 1)]) {
            // (the cells in the face's layer: a stone of the top or bottom row of cobbles runs on over the edge, so a brick of one face may be deeper than a cell)
            let face: i64 = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s != 0).map(|(b, _)| b.cells().filter(|c| c[axis] == layer).count() as i64).sum();
            let whole = (0..3).filter(|k| *k != axis).map(|k| (hi[k] - lo[k]) as i64).product::<i64>();
            assert!(face > whole / 3 && face < whole, "{what}: face {axis} at {layer} has {face} of {whole} cells of brick");
        }
    }
}

/// What every build must satisfy to be placeable in the game.
fn check(spec: &Spec) -> Built {
    let built = &build(spec).unwrap_or_else(|e| panic!("{spec:?}: {e}"));
    assert!(!built.bricks.is_empty());
    let solver = Solver::new(&Models::default());
    // No room in two bricks. Two may share a cell and no room: the two
    // halves of a box cut along its diagonal, as along the crease of a
    // spun profile. So a cell two bricks share is sampled, at 27 points
    // clear of its faces and of the diagonals, and none may be in both.
    let holds = |b: &CellBrick, p: [f64; 3]| {
        let u = [0, 1, 2].map(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64);
        crate::shapes::inside_shape(shape_info(b.mask).unwrap(), u[0], u[1], u[2])
    };
    let mut seen: std::collections::HashMap<[i32; 3], Vec<&CellBrick>> = std::collections::HashMap::new();
    for b in &built.bricks {
        assert!(b.ext.iter().all(|&e| (1..=80).contains(&e)), "{b:?}");
        assert!(solver.place(b).is_some(), "{b:?} has no orientation");
        for z in 0..b.ext[2] {
            for y in 0..b.ext[1] {
                for x in 0..b.ext[0] {
                    let cell = [b.min[0] + x, b.min[1] + y, b.min[2] + z];
                    let there = seen.entry(cell).or_default();
                    for other in there.iter() {
                        let shared = (0..27).any(|k| {
                            let p = [cell[0] as f64 + (k % 3) as f64 / 3.0 + 0.17, cell[1] as f64 + (k / 3 % 3) as f64 / 3.0 + 0.15, cell[2] as f64 + (k / 9) as f64 / 3.0 + 0.19];
                            holds(b, p) && holds(other, p)
                        });
                        assert!(!shared, "{b:?} overlaps {other:?}");
                    }
                    there.push(b);
                }
            }
        }
    }
    // A sanity bound, not a target: these forms are a few cells thick, so
    // they are mostly surface, which is where all the disagreement is.
    assert!(
        built.error / built.solid < 0.25,
        "{:?}: error {} of {}",
        spec.form,
        built.error,
        built.solid
    );
    built.clone()
}

#[test]
fn a_straight_band_is_exactly_its_thickness() {
    for thick in [1.0, 2.0, 3.0] {
        let spec = Spec {
            form: Form::Spline,
            points: vec![at(0.0, 0.0, 0.0), at(9.0, 0.0, 0.0)],
            thick,
            depth: 3,
            ..Spec::default()
        };
        let built = build(&spec).unwrap();
        assert_eq!(built.bricks.len(), 1, "thick {thick}: {:?}", built.bricks);
        let b = built.bricks[0];
        assert_eq!(b.mask, CUBE);
        // an odd band runs from the first cell's near face to the last
        // cell's far face; an even one sits half a cell back and ends on
        // the last cell's near face
        assert_eq!(b.ext[0], if thick == 2.0 { 9 } else { 10 });
        assert_eq!(b.min[0], 0);
        assert_eq!(b.ext[1], thick as i32);
        assert_eq!(b.ext[2], 3);
        assert_eq!(built.error, 0.0);
    }
}

#[test]
fn a_round_arch_uses_stretched_ramps_and_stands_upright() {
    let spec = Spec {
        form: Form::Arch(ArchType::Round),
        points: vec![at(-12.0, 0.0, 0.0), at(12.0, 0.0, 0.0)],
        thick: 3.0,
        depth: 4,
        ..Spec::default()
    };
    let built = check(&spec);
    // flat across y: every brick is 4 deep in y and none is a corner piece
    assert!(built.bricks.iter().all(|b| b.ext[1] == 4));
    assert!(built
        .bricks
        .iter()
        .all(|b| matches!(shape_info(b.mask).unwrap().kind, Kind::Cube | Kind::Ramp)));
    assert!(built
        .bricks
        .iter()
        .any(|b| b.mask != CUBE && b.ext[0].max(b.ext[2]) >= 3));
    // the crown reaches a semicircle's height, and nothing dips below the feet
    let top = built
        .bricks
        .iter()
        .map(|b| b.min[2] + b.ext[2])
        .max()
        .unwrap();
    assert!((13..=15).contains(&top), "top {top}");
    assert!(built.bricks.iter().all(|b| b.min[2] >= 0));
}

#[test]
fn every_form_builds_placeable_bricks() {
    let three = vec![at(-10.0, 0.0, 0.0), at(0.0, 0.0, 7.0), at(10.0, 0.0, 0.0)];
    let tilted = vec![at(-10.0, -3.0, 0.0), at(0.0, 2.0, 7.0), at(10.0, 6.0, 1.0)];
    let wavy = vec![
        at(-10.0, -3.0, 0.0),
        at(-3.0, 4.0, 5.0),
        at(4.0, -2.0, 9.0),
        at(10.0, 6.0, 1.0),
    ];
    let one = vec![at(0.0, 0.0, 0.0)];
    let base = Spec {
        thick: 3.0,
        depth: 3,
        radius: 9.0,
        ..Spec::default()
    };
    let specs = [
        Spec {
            form: Form::Arc,
            points: three.clone(),
            ..base.clone()
        },
        Spec {
            form: Form::Arc,
            points: three.clone(),
            closed: true,
            fill: true,
            ..base.clone()
        },
        Spec {
            form: Form::Arc,
            points: tilted.clone(),
            ..base.clone()
        },
        Spec {
            form: Form::Circle,
            points: one.clone(),
            ..base.clone()
        },
        Spec {
            form: Form::Circle,
            points: one.clone(),
            fill: true,
            plane: 0,
            ..base.clone()
        },
        Spec {
            form: Form::Arch(ArchType::Pointed),
            points: vec![three[0], three[2]],
            ..base.clone()
        },
        Spec {
            form: Form::Arch(ArchType::Triangular),
            points: vec![three[0], three[2]],
            fill: true,
            ..base.clone()
        },
        Spec {
            form: Form::Arch(ArchType::Catenary),
            points: vec![tilted[0], at(10.0, 6.0, 0.0)],
            ..base.clone()
        },
        Spec {
            form: Form::Spline,
            points: wavy.clone(),
            ..base.clone()
        },
        Spec {
            form: Form::Bezier,
            points: three.clone(),
            weights: vec![1.0, 3.0, 1.0],
            ..base.clone()
        },
        // 5 across: at 3 a round tube's nearest brick form is a square bar,
        // which is right but a quarter larger than the tube it stands for
        Spec {
            form: Form::Bezier,
            points: three.clone(),
            tube: true,
            thick: 5.0,
            ..base.clone()
        },
        Spec {
            form: Form::Sphere,
            points: one.clone(),
            fill: true,
            ..base.clone()
        },
        Spec {
            form: Form::Sphere,
            points: one.clone(),
            cut: Some((-0.5, f64::INFINITY)),
            ..base.clone()
        },
        Spec {
            form: Form::Sphere,
            points: one.clone(),
            fill: true,
            cut: Some((1.5, 5.5)),
            stretch: DVec3::new(1.0, 1.5, 0.8),
            ..base.clone()
        },
        Spec {
            form: Form::Circle,
            points: one.clone(),
            tube: true,
            ..base.clone()
        },
        Spec {
            form: Form::Revolve,
            points: vec![at(0.0, 0.0, 10.0), at(6.0, 0.0, 7.0), at(8.0, 0.0, 0.0)],
            ..base.clone()
        },
        Spec {
            form: Form::Revolve,
            points: vec![at(0.0, 0.0, 10.0), at(6.0, 0.0, 7.0), at(8.0, 0.0, 0.0)],
            fill: true,
            ..base.clone()
        },
    ];
    for spec in specs {
        check(&spec);
    }
}

#[test]
fn a_hollow_dome_is_empty_inside_and_flat_underneath() {
    let spec = Spec {
        form: Form::Sphere,
        points: vec![at(0.0, 0.0, 0.0)],
        radius: 10.0,
        thick: 2.0,
        cut: Some((-0.5, f64::INFINITY)),
        ..Spec::default()
    };
    let built = check(&spec);
    assert!(
        built.bricks.iter().all(|b| b.min[2] >= 0),
        "something is below the base"
    );
    let covers = |c: [i32; 3]| {
        built
            .bricks
            .iter()
            .any(|b| (0..3).all(|i| c[i] >= b.min[i] && c[i] < b.min[i] + b.ext[i]))
    };
    assert!(!covers([0, 0, 3]), "the middle is not hollow");
    assert!(covers([0, 0, 9]), "the top is missing");
}

#[test]
fn points_off_the_grid_build_the_same_as_their_snapped_selves() {
    let on = Spec {
        form: Form::Arc,
        points: vec![at(-10.0, 0.0, 0.0), at(0.0, 0.0, 7.0), at(10.0, 0.0, 0.0)],
        ..Spec::default()
    };
    let mut off = on.clone();
    for (p, d) in off.points.iter_mut().zip([0.2, -0.24, 0.13]) {
        *p += DVec3::new(d, -d, d / 2.0);
    }
    off.thick += 0.2;
    assert_eq!(off.snapped(), on);
    assert_eq!(build(&off).unwrap().bricks, build(&on).unwrap().bricks);
    // whole units: half cells stay where they are
    assert_eq!(snap(3.5), 3.5);
    assert_eq!(snap(3.3), 3.5);
    assert_eq!(snap(-0.2), 0.0);
}

/// `spec` allowed only the cells it needs at the largest brick size it may
/// be built in, and built: the way a test builds a form in larger bricks,
/// since a form steps up to them only when it is too large for finer ones.
fn at_coarsest(spec: &Spec) -> Built {
    let cells = match try_build(&Spec { most_cells: 1, ..spec.clone() }, false, Threads::ONE) {
        Err(BuildError::TooLarge { cells, .. }) => cells,
        other => panic!("not refused as too large: {:?}", other.map(|b| b.grain)),
    };
    build(&Spec { most_cells: cells, ..spec.clone() }).unwrap()
}

#[test]
fn a_coarser_grain_gives_fewer_larger_bricks() {
    let sphere = Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 16.0, fill: true, ..Spec::default() };
    let (fine, coarse) = (build(&sphere).unwrap(), at_coarsest(&sphere));
    assert_eq!((fine.grain, coarse.grain), (1, 4));
    assert!(coarse.bricks.len() * 2 < fine.bricks.len(), "{} vs {}", coarse.bricks.len(), fine.bricks.len());
    assert!(coarse.bricks.iter().all(|b| b.min.iter().chain(&b.ext).all(|v| v % 4 == 0)));
    // the same form: its volume agrees, and the coarse fit is the rougher
    assert!((coarse.solid / fine.solid - 1.0).abs() < 0.02, "{} vs {}", coarse.solid, fine.solid);
    assert!(coarse.error > fine.error);
    let arch = Spec { form: Form::Arch(ArchType::Round), points: vec![at(-24.0, 0.0, 0.0), at(24.0, 0.0, 0.0)], thick: 6.0, depth: 6, ..Spec::default() };
    assert_eq!(at_coarsest(&arch).grain, 3);
    check(&arch);
}

#[test]
fn a_pattern_is_laid_on_the_flat_faces_of_a_form_that_is_not_flat_all_over() {
    // A filled circle built as a round tube: a disc 8 deep with a rounded rim.
    let disc = |mosaic| Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 30.0, thick: 8.0, depth: 8, fill: true, tube: true, plane: 2, mosaic, ..Spec::default() };
    let medallions = crate::pattern::STYLES.iter().position(|style| style.name == "medallions").unwrap();
    let plain = build(&disc(None)).unwrap();
    let built = build(&disc(Some(crate::pattern::Mosaic { style: medallions, size: 2, bevel: false, border: 0, seed: 5, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }))).unwrap();
    assert!(plain.shades.is_empty() && plain.bricks.iter().any(|b| b.mask != CUBE), "the plain disc has no rounded rim to speak of");
    assert_eq!(built.shades.len(), built.bricks.len());
    // the pattern is there: several colours, on bricks that run the form's whole depth
    let (low, high) = (built.bricks.iter().map(|b| b.min[2]).min().unwrap(), built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap());
    let coloured: Vec<&CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, shade)| **shade != 0).map(|(b, _)| b).collect();
    assert!(coloured.len() > 200 && coloured.iter().all(|b| b.min[2] == low && b.min[2] + b.ext[2] == high), "{} coloured bricks", coloured.len());
    assert!(built.shades.iter().collect::<HashSet<_>>().len() >= 3);
    // the rim is as it was: every sloped brick of the plain disc is still there, in the ground colour
    let sloped = |built: &Built| built.bricks.iter().filter(|b| b.mask != CUBE).map(|b| (b.mask, b.min, b.ext)).collect::<HashSet<_>>();
    assert!(sloped(&plain).is_subset(&sloped(&built)), "the rim was changed");
    assert!(built.bricks.iter().zip(&built.shades).filter(|(b, _)| b.mask != CUBE && sloped(&plain).contains(&(b.mask, b.min, b.ext))).all(|(_, shade)| *shade == 0));
    // the same room is filled as before: whole bricks, and the pattern's tiles cut in two, which are half a box each
    let cells = |built: &Built| built.bricks.iter().filter(|b| b.mask == CUBE).map(|b| b.ext.iter().product::<i32>()).sum::<i32>();
    let halves: i32 = built.bricks.iter().filter(|b| b.mask != CUBE && !sloped(&plain).contains(&(b.mask, b.min, b.ext))).map(|b| b.ext.iter().product::<i32>()).sum();
    assert_eq!(cells(&plain), cells(&built) + halves / 2);
    for (n, a) in built.bricks.iter().enumerate().filter(|(_, a)| a.mask == CUBE) {
        assert!(built.bricks[n + 1..].iter().filter(|b| b.mask == CUBE).all(|b| (0..3).any(|k| a.min[k] + a.ext[k] <= b.min[k] || b.min[k] + b.ext[k] <= a.min[k])), "two bricks share room");
    }
}

#[test]
fn a_pattern_is_laid_on_the_sides_of_a_form_with_some_height() {
    // a block 40 by 30 and 12 high, as a filled closed outline, laid as planks
    let block = |depth: i32, mosaic| Spec { form: Form::Spline, points: vec![DVec3::new(-19.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 0.5)], thick: 30.0, depth, plane: 2, mosaic, ..Spec::default() };
    let planks = crate::pattern::STYLES.iter().position(|style| style.name == "planks").unwrap();
    let laid = |depth: i32| build(&block(depth, Some(crate::pattern::Mosaic { style: planks, size: 2, bevel: false, border: 0, seed: 3, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }))).unwrap();
    let (plain, built) = (build(&block(12, None)).unwrap(), laid(12));
    assert_eq!(built.shades.len(), built.bricks.len());
    let (lo, hi) = ([0, 1, 2].map(|k| built.bricks.iter().map(|b| b.min[k]).min().unwrap()), [0, 1, 2].map(|k| built.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap()));
    // On each of the four sides, between the top cell and the bottom
    // one, the colours change going up the side: a pattern seen from
    // the side, where tiles pushed through from the top would give
    // every column of a side one colour from top to bottom.
    let colour_at = |cell: [i32; 3]| built.bricks.iter().zip(&built.shades).find(|(b, _)| (0..3).all(|k| cell[k] >= b.min[k] && cell[k] < b.min[k] + b.ext[k])).map(|(_, shade)| *shade);
    for (side, at) in [(0, lo[0]), (0, hi[0] - 1), (1, lo[1]), (1, hi[1] - 1)] {
        let other = 1 - side;
        let changing = (lo[other] + 2..hi[other] - 2).filter(|along| {
            let column: HashSet<Option<u8>> = (lo[2] + 1..hi[2] - 1).map(|up| { let mut cell = [0, 0, up]; (cell[side], cell[other]) = (at, *along); colour_at(cell) }).collect();
            assert!(!column.contains(&None), "a cell of the side is empty");
            column.len() > 1
        }).count();
        assert!(changing > 5, "side {side} at {at}: {changing} columns change colour going up");
    }
    // the same room is filled as with no pattern, each cell once
    let cells = |built: &Built| built.bricks.iter().map(|b| b.ext.iter().product::<i32>()).sum::<i32>();
    assert_eq!(cells(&built), cells(&plain));
    for (n, a) in built.bricks.iter().enumerate() {
        assert!(built.bricks[n + 1..].iter().all(|b| (0..3).any(|k| a.min[k] + a.ext[k] <= b.min[k] || b.min[k] + b.ext[k] <= a.min[k])), "two bricks share room");
    }
    // A wall of bevelled bricks six deep: its face is the bevelled
    // bricks' own tops, sloped, and not a layer of tiles laid over them.
    let bricks = crate::pattern::STYLES.iter().position(|style| style.name == "bricks").unwrap();
    let wall = build(&block(6, Some(crate::pattern::Mosaic { style: bricks, size: 2, bevel: true, border: 0, seed: 3, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }))).unwrap();
    let face = wall.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap();
    let tops: Vec<&CellBrick> = wall.bricks.iter().filter(|b| b.min[2] + b.ext[2] == face).collect();
    assert!(tops.iter().filter(|b| b.mask != CUBE).count() > 100 && wall.bricks.iter().zip(&wall.shades).filter(|(b, _)| b.min[2] + b.ext[2] == face).all(|(_, shade)| *shade != 0), "the wall's face was laid over");
    // a floor two deep has no sides to speak of: every brick runs through it
    let floor = laid(2);
    assert!(floor.bricks.iter().all(|b| b.min[2] == floor.bricks[0].min[2] && b.ext[2] == 2));
}

#[test]
fn the_most_cells_a_form_may_span_is_its_own_and_not_the_programs() {
    // A box 400 by 400 by 250, 40 million cells: over the usual limit,
    // and within a raised one. A box is laid out and not fitted cell by
    // cell, so it is quick at either.
    let block = Spec { form: Form::Cube, points: vec![at(0.0, 0.0, 125.0)], radius: 200.0, stretch: DVec3::new(1.0, 1.0, 0.625), fill: true, ..Spec::default() };
    // (at single microbricks it is refused under the usual limit, and so is built in larger bricks; under the raised one it is not)
    let refused = build_in(&block, 1);
    assert!(matches!(refused, Err(BuildError::TooLarge { most: USUAL_MOST_CELLS, cells }) if cells > USUAL_MOST_CELLS), "{:?}", refused.map(|b| b.grain));
    assert!(try_build(&block, false, Threads::available()).is_ok_and(|b| b.grain > 1));
    let raised = Spec { most_cells: 50_000_000, ..block.clone() };
    assert!(try_build(&raised, false, Threads::available()).is_ok_and(|b| !b.bricks.is_empty() && b.grain == 1));
    // and a small limit refuses what the usual one allows, saying the numbers
    let oak = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 30.0, rise: Some(60.0), tree: crate::tree::Tree::of(crate::tree::Kind::Oak), ..Spec::default() };
    assert!(try_build(&oak, false, Threads::available()).is_ok());
    let small = build_in(&Spec { most_cells: 20_000, ..oak.clone() }, 1);
    assert!(matches!(small, Err(BuildError::TooLarge { most: 20_000, .. })), "{:?}", small.map(|b| b.grain));
    assert!(String::from(small.unwrap_err()).contains("the most allowed is 20,000"));
    // a plant at an automatic size goes to larger bricks under it, as it does under the usual one
    let coarser = try_build(&Spec { most_cells: 20_000, ..oak.clone() }, false, Threads::available()).unwrap();
    assert!(coarser.grain > 1, "{}", coarser.grain);
    // The limit is the computer's and not the form's: a save is the same whatever it is.
    assert_eq!(crate::report::spec_text(&Spec { most_cells: 7, ..oak.clone() }), crate::report::spec_text(&oak));
    assert_eq!(crate::report::parse_spec(&crate::report::spec_text(&raised)).unwrap().most_cells, USUAL_MOST_CELLS);
}

#[test]
fn a_limit_past_what_the_computer_has_is_refused_as_out_of_memory_and_does_not_stop_the_program() {
    // A million million cells, three bytes each, is more than any
    // computer's address space (2^47 bytes on today's 64-bit systems), so
    // this fails everywhere, however the system counts its memory.
    let asked = check_size(&[100_000, 100_000, 100_000], i64::MAX);
    assert!(matches!(asked, Err(BuildError::OutOfMemory { cells: 1_000_000_000_000_000, .. })), "{asked:?}");
    assert!(String::from(asked.unwrap_err()).contains("1,000,000,000,000,000 cells"));
    // within the usual limit nothing is asked of the computer
    assert_eq!(check_size(&[300, 300, 300], USUAL_MOST_CELLS), Ok(()));
    assert_eq!(grouped(41_000_000), "41,000,000");
    assert_eq!((grouped(0), grouped(999), grouped(1000), grouped(-12_345)), ("0".into(), "999".into(), "1,000".into(), "-12,345".into()));
}

#[test]
fn a_tree_too_large_for_single_microbricks_is_built_at_a_larger_size() {
    let oak = |height: f64| Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: height * 0.55, rise: Some(height), tree: crate::tree::Tree { kind: crate::tree::Kind::Oak, ..Default::default() }, ..Spec::default() };
    // (at single microbricks it is over the limit of cells, and is refused)
    assert!(matches!(build_in(&oak(600.0), 1), Err(BuildError::TooLarge { .. })));
    let built = build(&oak(600.0)).unwrap();
    let top = built.bricks.iter().map(|b| (b.min[2] + b.ext[2]) * built.grain).max().unwrap();
    assert!(built.grain > 1 && top > 400, "grain {}, {top} tall", built.grain);
}

#[test]
fn a_pattern_colours_a_form_and_does_not_reshape_it() {
    // a band 20 wide curving through a third of a turn, whose edges slant
    let band = |mosaic| Spec { form: Form::Spline, points: vec![DVec3::new(-61.5, 0.5, -0.5), DVec3::new(-3.5, 0.5, 6.5), DVec3::new(4.5, 0.5, 2.5), DVec3::new(47.5, 0.5, -42.5)], thick: 20.0, depth: 1, plane: 2, mosaic, ..Spec::default() };
    let medallions = crate::pattern::STYLES.iter().position(|style| style.name == "medallions").unwrap();
    let plain = build(&band(None)).unwrap();
    let built = build(&band(Some(crate::pattern::Mosaic { style: medallions, size: 2, bevel: false, border: 0, seed: 14, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }))).unwrap();
    // as close to the form as it is plain, to the last figure
    assert_eq!((built.solid, built.error), (plain.solid, plain.error));
    // The sloped bricks of the edge are the plain form's own, each
    // whole or taken apart into smaller ones of its slope: every one
    // of the patterned form's lies inside one of the plain form's,
    // with the same shape, and none is longer than the longest there.
    let sloped = |built: &Built| built.bricks.iter().filter(|b| b.mask != CUBE).copied().collect::<Vec<CellBrick>>();
    let longest = |bricks: &[CellBrick]| bricks.iter().map(|b| b.ext[0].max(b.ext[1])).max().unwrap();
    assert!(longest(&sloped(&plain)) > 5, "the plain band has no long sloped brick to keep");
    let edge: Vec<CellBrick> = sloped(&built).into_iter().filter(|b| !sloped(&plain).iter().any(|whole| whole.mask == b.mask && (0..3).all(|k| whole.min[k] <= b.min[k] && b.min[k] + b.ext[k] <= whole.min[k] + whole.ext[k]))).collect();
    // (what is left are the pattern's own tiles cut in two, a cell each)
    assert!(edge.iter().all(|b| b.ext == [1, 1, 1]), "a sloped brick of the patterned band is not one of the plain band's: {:?}", edge.iter().find(|b| b.ext != [1, 1, 1]));
}

#[test]
fn a_pattern_of_cut_tiles_measures_as_close_to_a_rounded_form_as_no_pattern() {
    // a disc with a rounded rim: the pattern is on its flat top and does not change its shape
    let disc = |mosaic| Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 40.0, thick: 10.0, fill: true, tube: true, mosaic, ..Spec::default() };
    let medallions = crate::pattern::STYLES.iter().position(|style| style.name == "medallions").unwrap();
    let plain = build(&disc(None)).unwrap();
    let built = build(&disc(Some(crate::pattern::Mosaic { style: medallions, size: 2, bevel: false, border: 0, seed: 14, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }))).unwrap();
    assert!(built.bricks.iter().any(|b| b.mask != CUBE && b.ext == [1, 1, built.bricks.iter().map(|b| b.ext[2]).max().unwrap()]), "no tile is cut in two");
    // (the very same figure: it is the form's bricks as they were before the pattern that are measured)
    assert!(built.error == plain.error && built.solid == plain.solid, "plain {} of {}, patterned {} of {}", plain.error, plain.solid, built.error, built.solid);
}

#[test]
fn a_pattern_is_laid_at_single_microbricks() {
    // a floor 240 by 160 and 4 deep, which as a plain floor is a handful of bricks (a floor one deep is at single microbricks anyway: there is no coarser brick it can be built of)
    let floor = |mosaic| Spec { form: Form::Spline, points: vec![DVec3::new(-119.5, 0.5, 0.5), DVec3::new(120.5, 0.5, 0.5)], thick: 160.0, depth: 4, plane: 2, mosaic, ..Spec::default() };
    let rug = crate::pattern::STYLES.iter().position(|style| style.name == "rug").unwrap();
    let built = build(&floor(Some(crate::pattern::Mosaic { style: rug, size: 2, bevel: false, border: 0, seed: 8, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }))).unwrap();
    // At the finest size: some 25,000 bricks. (Held to the brick budget
    // the editor once had, it was bricks 2 or more across and under 8,000.)
    assert!(built.bricks.len() > 20_000, "{} bricks", built.bricks.len());
    assert_eq!(built.shades.len(), built.bricks.len());
}

#[test]
fn a_form_that_fits_is_built_at_single_microbricks() {
    // (each was built in larger bricks under the brick budget of 2,500 the editor started forms with)
    let ball = Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 30.0, fill: true, ..Spec::default() };
    let shell = Spec { thick: 4.0, fill: false, ..ball.clone() };
    let ring = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, thick: 16.0, tube: true, ..Spec::default() };
    for spec in [ball, shell, ring] {
        let built = build(&spec).unwrap();
        assert_eq!(built.grain, 1, "{:?}", spec.form);
    }
}

#[test]
fn a_form_too_large_steps_up_to_the_finest_size_that_fits() {
    let ball = Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 30.0, fill: true, ..Spec::default() };
    // allowed some 27,000 cells, a third of what single microbricks need: a size between those and the coarsest
    let held = build(&Spec { most_cells: 30 * 30 * 30, ..ball.clone() }).unwrap();
    assert!(held.grain > 1 && held.grain < 6, "brick size {}", held.grain);
    assert!(held.bricks.iter().all(|b| b.min.iter().chain(&b.ext).all(|v| v % held.grain == 0)));
    // the finest that fits: one size finer is refused
    let finer = GRAINS[GRAINS.iter().position(|g| *g == held.grain).unwrap() - 1];
    assert!(build_at(&Spec { most_cells: 30 * 30 * 30, ..ball.clone() }, finer, false, Threads::ONE).is_err(), "{finer} fits too");
    // held to its coarsest size, a solid sphere of radius 30 being at least 4 bricks to its radius (see `coarsest_grain`)
    assert_eq!(at_coarsest(&ball).grain, 6);
    // and refused at every size, the coarsest's refusal is told
    let coarsest = match try_build(&Spec { most_cells: 1, ..ball.clone() }, false, Threads::ONE) {
        Err(BuildError::TooLarge { cells, .. }) => cells,
        other => panic!("not refused: {:?}", other.map(|b| b.grain)),
    };
    let refused = build(&Spec { most_cells: coarsest - 1, ..ball.clone() }).unwrap_err();
    assert!(refused.contains("too large") && refused.contains("allow more cells"), "{refused}");
}

#[test]
fn the_largest_brick_size_is_held_to_the_thinnest_part() {
    // a shell 4 thick: its wall is to be at least two bricks thick
    let shell = Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 30.0, thick: 4.0, fill: false, ..Spec::default() };
    let built = at_coarsest(&shell);
    assert_eq!(built.grain, 2);
    assert!(built.error / built.solid < 0.2, "error {} of {}", built.error, built.solid);
    assert_eq!(at_coarsest(&Spec { thick: 2.0, ..shell.clone() }).grain, 1);
    // and it is still a shell: hollow in the middle
    assert!(!built.bricks.iter().any(|b| (0..3).all(|i| b.min[i] <= 0 && 0 < b.min[i] + b.ext[i])));
    // a band 1 thick stays at single microbricks however few cells it is allowed
    let band = Spec { form: Form::Arch(ArchType::Round), points: vec![at(-20.0, 0.0, 0.0), at(20.0, 0.0, 0.0)], thick: 1.0, depth: 6, ..Spec::default() };
    assert_eq!(at_coarsest(&band).grain, 1);
    // a band 6 thick could take bricks 3 across, but not at a depth of 4:
    // 4 is not a whole number of 3s, so it takes 2
    let deep = |depth: i32| at_coarsest(&Spec { thick: 6.0, depth, ..band.clone() });
    assert_eq!(deep(6).grain, 3);
    assert_eq!(deep(4).grain, 2);
    assert!(deep(4).bricks.iter().all(|b| b.ext[1] == 4), "the depth is unchanged");
    // a ring is a round solid, four bricks across at the least (see
    // `RING_BRICKS_ACROSS`), where a band or a tube along any other curve is two
    let ring = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, thick: 16.0, tube: true, ..Spec::default() };
    assert_eq!(at_coarsest(&ring).grain, 4);
    assert_eq!(at_coarsest(&Spec { thick: 12.0, ..ring.clone() }).grain, 3);
    assert_eq!(at_coarsest(&Spec { form: Form::Arch(ArchType::Round), points: vec![at(-60.0, 0.0, 0.0), at(60.0, 0.0, 0.0)], ..ring.clone() }).grain, 8);
}

/// From a saved report: where one long ramp ends and the next begins a
/// cell away diagonally, the cell between them was left as a square step,
/// because the form fills only a fifth of it. (Its feet were 16 cells
/// apart until arches were moved apart and not aside to land on the
/// lattice (see `lay_band`), which took that step away; 17 apart has one.)
#[test]
fn a_step_between_two_ramps_is_bridged() {
    let spec = Spec {
        form: Form::Arch(ArchType::Round),
        points: vec![at(-9.0, 0.0, 0.0), at(8.0, 0.0, 0.0)],
        rise: Some(8.0),
        thick: 2.0,
        depth: 2,
        ..Spec::default()
    };
    let built = build(&spec).unwrap();
    for (x, mask) in [(-6, 0xaf), (5, 0x5f)] {
        let found = built
            .bricks
            .iter()
            .find(|b| b.min == [x, 0, 7] && b.ext == [1, 2, 1]);
        assert_eq!(
            found.map(|b| b.mask),
            Some(mask),
            "no ramp bridging the step at x = {x}: {:?}",
            built.bricks
        );
    }
    check(&spec);
}

#[test]
fn depth_does_not_change_a_flat_forms_outline() {
    let outline = |depth: i32| {
        let spec = Spec {
            form: Form::Arch(ArchType::Round),
            points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0)],
            rise: Some(8.0),
            thick: 2.0,
            depth,
            ..Spec::default()
        };
        let built = build(&spec).unwrap();
        assert!(built.bricks.iter().all(|b| b.ext[1] == depth));
        let mut pieces: Vec<_> = built
            .bricks
            .iter()
            .map(|b| (b.mask, b.min[0], b.min[2], b.ext[0], b.ext[2]))
            .collect();
        pieces.sort();
        pieces
    };
    let shallow = outline(1);
    for depth in [2, 5, 11, 40] {
        assert_eq!(outline(depth), shallow, "depth {depth}");
    }
}

/// From a saved report (rise 11.5): a symmetric arch came out with
/// different bricks on its two sides. Then, from a picture (2026-11-17):
/// an arch with its feet on cell centres, as the editor always places
/// them (`floor() + 0.5`), came out with a hole at the crown, a brick
/// hanging below it, and the ramps at its feet stacked in a sawtooth.
/// The test had only tried feet on cell corners, which the editor never
/// makes, so both are tried here, at an even and an odd span.
#[test]
fn a_symmetric_arch_is_fitted_symmetrically() {
    use std::collections::HashSet;
    let flip = |mask: u8| crate::shapes::mirror_mask(mask, 0);
    // feet given as they are, not through `at` (which adds half a cell),
    // all on cell centres as the editor places them: an even number of
    // cells apart (the first is where this test's feet always were), an
    // odd number, even again the other way round, and the arch of the picture
    for (left, right) in [(-7.5, 8.5), (-8.5, 8.5), (-8.5, 7.5), (-20.5, 20.5)] {
    // twice the arch's own middle, about which its bricks must mirror
    let twice = (left + right) as i32;
    for kind in crate::curves::ARCH_TYPES {
        for rise in (12..=40).map(|r| r as f64 / 2.0) {
            for (thick, depth) in [(2.0, 1), (8.0, 8)] {
            let spec = Spec {
                form: Form::Arch(kind),
                points: vec![DVec3::new(left, 0.5, 30.5), DVec3::new(right, 0.5, 30.5)],
                rise: Some(rise),
                thick,
                depth,
                ..Spec::default()
            };
            let built = build(&spec).unwrap();
            // ramps must pair up exactly; cubes are merged in scan
            // order, so for those it is the cells they cover that must
            let ramps: HashSet<(u8, [i32; 3], [i32; 3])> = built
                .bricks
                .iter()
                .filter(|b| b.mask != 0xff)
                .map(|b| (b.mask, b.min, b.ext))
                .collect();
            let mut cubes = HashSet::new();
            for b in built.bricks.iter().filter(|b| b.mask == 0xff) {
                cubes.extend((0..b.ext[0]).flat_map(|x| {
                    (0..b.ext[2]).map(move |z| (b.min[0] + x, b.min[2] + z))
                }));
            }
            let case = format!("feet {left} {right}, {kind:?} rise {rise} thick {thick}");
            for &(mask, min, ext) in &ramps {
                let mirrored = (flip(mask), [twice - min[0] - ext[0], min[1], min[2]], ext);
                assert!(ramps.contains(&mirrored), "{case}: ramp {mask:#x} at {min:?} size {ext:?} has no mirror image");
            }
            for &(x, z) in &cubes {
                assert!(cubes.contains(&(twice - x - 1, z)), "{case}: cube cell ({x}, {z}) has no mirror image");
            }
            }
        }
    }
    }
}

/// From a picture (2026-11-17): under the crown of an arch 41 across, two
/// unit ramps met at its middle in a point hanging down from the soffit,
/// where the arch's underside is at its highest. The half-full cells
/// there had been made squares because the solid is above and beside
/// them, which suits the top of a crown and not the underside of one
/// (see `fit_planar`'s settling of half-full cells).
#[test]
fn nothing_hangs_from_the_middle_of_an_arch() {
    // a ramp with its whole top kept and its bottom edge on one side:
    // on the low x side 0xf5, on the high x side 0xfa
    for (left, right) in [(-20.5, 20.5), (-8.5, 8.5), (-14.5, 14.5)] {
        let twice = (left + right) as i32;
        for kind in crate::curves::ARCH_TYPES {
            for (thick, depth) in [(2.0, 1), (8.0, 8)] {
                let spec = Spec { form: Form::Arch(kind), points: vec![DVec3::new(left, 0.5, 30.5), DVec3::new(right, 0.5, 30.5)], thick, depth, ..Spec::default() };
                for b in build(&spec).unwrap().bricks {
                    let from_right = b.mask == 0xf5 && 2 * b.min[0] == twice;
                    let from_left = b.mask == 0xfa && 2 * (b.min[0] + b.ext[0]) == twice;
                    assert!(!from_right && !from_left, "feet {left} {right}, {kind:?} thick {thick}: ramp {:#x} at {:?} size {:?} points down at the middle", b.mask, b.min, b.ext);
                }
            }
        }
    }
}

/// From saved reports 8 to 10: a thin round tube along an arc came out
/// as hundreds of unit corner pieces.
#[test]
fn a_flat_tube_is_stacked_outlines_not_a_cloud_of_corner_pieces() {
    let arc = vec![
        at(-25.0, 0.0, -2.0),
        at(-1.0, 0.0, 17.0),
        at(19.0, 0.0, 1.0),
    ];
    let tube = |thick: f64| Spec {
        form: Form::Arc,
        points: arc.clone(),
        thick,
        tube: true,
        ..Spec::default()
    };
    let band = build(&Spec {
        tube: false,
        thick: 2.0,
        depth: 2,
        ..tube(2.0)
    })
    .unwrap();

    // 2 across, a round tube is as near a square band as bricks allow
    let thin = build(&tube(2.0)).unwrap();
    assert_eq!(thin.bricks.len(), band.bricks.len(), "was 265 bricks");
    assert!(thin
        .bricks
        .iter()
        .all(|b| matches!(shape_info(b.mask).unwrap().kind, Kind::Cube | Kind::Ramp)));
    assert!(
        thin.bricks.iter().all(|b| b.ext[1] == 2 && b.min[1] == 0),
        "{:?}",
        thin.bricks[0]
    );

    // 6 across: narrower layers outside, wider within, all in whole cells
    let thick = check(&Spec { protrude: true, ..tube(6.0) });
    // the six layers across y, cells -2 to 3: one narrow, four wide as one, one narrow
    let depths: HashSet<(i32, i32)> =
        thick.bricks.iter().map(|b| (b.min[1], b.ext[1])).collect();
    assert_eq!(depths, HashSet::from([(-2, 1), (-1, 4), (3, 1)]));
    assert!(
        thick.bricks.len() < 250,
        "{} bricks; the volume fit was 785",
        thick.bricks.len()
    );
    assert!(
        thick
            .bricks
            .iter()
            .any(|b| b.mask != CUBE && b.ext[0].max(b.ext[2]) >= 3),
        "no long ramps along the curve"
    );
    // measured against the true round tube, not against its own layers
    assert!(
        thick.solid > 0.0 && thick.error / thick.solid < 0.2,
        "error {} of {}",
        thick.error,
        thick.solid
    );

    // a tube that does not lie flat is still fitted as a volume
    let tilted = vec![at(-10.0, -3.0, 0.0), at(0.0, 2.0, 7.0), at(10.0, 6.0, 1.0)];
    assert!(build(&Spec {
        points: tilted,
        ..tube(4.0)
    })
    .unwrap()
    .bricks
    .iter()
    .any(|b| shape_info(b.mask).unwrap().kind == Kind::Tet));
}

/// From saved reports 13 and 15: a round tube built as bands side by
/// side reads as narrow arches stuck on a wide one, and a torus fitted
/// cell by cell is a third treads and risers.
#[test]
fn a_round_tube_is_a_pipe_with_chamfered_edges() {
    let stepped = |spec: &Spec| {
        let built = check(spec);
        let survey = crate::surface::survey(&Probe::new(spec, built.grain).unwrap(), &built).unwrap();
        (built, survey.stepped / survey.area)
    };
    let arch = Spec { form: Form::Arch(ArchType::Round), points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0)], thick: 6.5, tube: true, ..Spec::default() };
    let (pipe, pipe_steps) = stepped(&arch);
    let (_, band_steps) = stepped(&Spec { protrude: true, ..arch.clone() });
    assert!(pipe_steps < 0.06 && band_steps > 0.25, "pipe {pipe_steps}, bands {band_steps}");
    // an octagon across: 6 cells wide, the outer 2 each side sloping
    let across: HashSet<(i32, i32)> = pipe.bricks.iter().map(|b| (b.min[1], b.ext[1])).collect();
    assert_eq!(across, HashSet::from([(-2, 2), (0, 2), (2, 2), (-2, 6)]), "{across:?}");
    for kind in [Kind::Ramp, Kind::Tet, Kind::Cut] {
        assert!(pipe.bricks.iter().any(|b| shape_info(b.mask).unwrap().kind == kind && b.ext[1] == 2 && b.min[1] != 0), "no {kind:?} in the chamfer");
    }
    // the same seen from either side, about the arch's own middle at
    // x = 0.5 (see `lay_band`), and from front and back
    let cells: HashSet<[i32; 3]> = pipe.bricks.iter().flat_map(|b| (0..b.ext[0]).flat_map(move |x| (0..b.ext[1]).flat_map(move |y| (0..b.ext[2]).map(move |z| [b.min[0] + x, b.min[1] + y, b.min[2] + z])))).collect();
    assert!(cells.iter().all(|c| cells.contains(&[-c[0], c[1], c[2]]) && cells.contains(&[c[0], 1 - c[1], c[2]])), "the pipe is lopsided");
    // a wall with no holes: every cell of the middle layers that is well inside the tube is built
    let probe = Probe::new(&arch, pipe.grain).unwrap();
    for z in 0..12 {
        for x in -12..12 {
            let centre = DVec3::new(x as f64 + 0.5, 0.5, z as f64 + 0.5);
            assert!(probe.distance(centre) > -1.0 || cells.contains(&[x, 0, z]), "a hole at {x}, {z}");
        }
    }

    // From saved report 18: a wide ring. Its top band is two cells wide
    // and runs diagonally for much of the way round, where it cannot be
    // fitted with slopes; built outwards from that band the chamfer was
    // lost there and the ring was 29% steps.
    let ring = Spec { form: Form::Circle, points: vec![at(-1.0, 0.0, 3.0)], radius: 19.0, thick: 6.5, tube: true, ..Spec::default() };
    let (_, wide_steps) = stepped(&ring);
    assert!(wide_steps < 0.03, "wide ring {wide_steps}");

    // a torus is a pipe along a circle
    let torus = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 18.5, thick: 5.5, tube: true, ..Spec::default() };
    let (_, ring_steps) = stepped(&torus);
    assert!(ring_steps < 0.06, "pipe {ring_steps}");
}

#[test]
fn a_flipped_form_is_the_mirror_image_brick_for_brick() {
    let dome = Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 4.0)], radius: 9.5, thick: 2.0, cut: Some((-0.5, f64::INFINITY)), ..Spec::default() };
    let arc = Spec { form: Form::Arc, points: vec![at(-9.0, 0.0, 0.0), at(-2.0, 0.0, 7.0), at(10.0, 0.0, 1.0)], thick: 2.0, ..Spec::default() };
    for (spec, axis) in [(dome, 2), (arc.clone(), 0), (arc, 2)] {
        let mut flip = [false; 3];
        flip[axis] = true;
        let flipped_spec = Spec { flip, ..spec.clone() };
        let (plain, flipped) = (build(&spec).unwrap(), check(&flipped_spec));
        assert_ne!(plain.bricks, flipped.bricks);
        // the dome's base is now its top; the arc's low end has changed sides
        let lo = spec.points.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
        let hi = spec.points.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max);
        let twice = (lo + hi).round() as i32;
        let mut back: Vec<CellBrick> = flipped.bricks.clone();
        for b in &mut back {
            b.min[axis] = twice - b.min[axis] - b.ext[axis];
            b.mask = crate::shapes::mirror_mask(b.mask, axis);
        }
        assert_eq!(back, plain.bricks);
        // and measured against the mirrored form, it fits exactly as well
        let measured = crate::report::analyse(&flipped_spec, &flipped).unwrap();
        let before = crate::report::analyse(&spec, &plain).unwrap();
        assert!((measured.missing + measured.extra - before.missing - before.extra).abs() < 1e-9);
    }
}

/// From saved report 22: an arch taller than a semicircle ends on feet
/// cut at a slant, and its two feet came out as different bricks.
#[test]
fn a_horseshoe_arch_has_two_feet_alike() {
    let flip = |mask: u8| crate::shapes::mirror_mask(mask, 0);
    for (thick, tube) in [(7.0, false), (7.5, true), (3.0, false), (5.0, true)] {
        for rise in [20.0, 24.0, 27.0] {
            let spec = Spec { form: Form::Arch(ArchType::Round), points: vec![at(7.0, 0.0, 0.0), at(37.0, 0.0, 0.0)], rise: Some(rise), thick, depth: 1, tube, ..Spec::default() };
            let built = check(&spec);
            let sloped: HashSet<(u8, [i32; 3], [i32; 3])> = built.bricks.iter().filter(|b| b.mask != CUBE).map(|b| (b.mask, b.min, b.ext)).collect();
            assert!(sloped.len() > 10);
            for &(mask, min, ext) in &sloped {
                // the arch's middle is the plane x = 22.5
                let mirrored = (flip(mask), [45 - min[0] - ext[0], min[1], min[2]], ext);
                assert!(sloped.contains(&mirrored), "thick {thick} tube {tube} rise {rise}: {mask:#x} at {min:?} size {ext:?} has no mirror image");
            }
        }
    }
}

/// From saved report 23 and a screenshot of it: a torus of radius 38.5,
/// 5.5 thick, had a row of unit triangles like saw teeth where its
/// outline crosses each axis, and elsewhere alternated between two
/// slopes instead of turning steadily.
#[test]
fn a_ring_turns_steadily_all_the_way_round() {
    for (radius, thick) in [(38.5, 5.5), (19.0, 6.5), (19.0, 3.0), (26.0, 4.0)] {
        let spec = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 1.0)], radius, thick, tube: true, ..Spec::default() };
        let built = check(&spec);
        // the wall's upright sloped pieces: one quarter of the outer outline,
        // in order round it, as the angle each side makes with the y axis
        let mid = built.bricks.iter().map(|b| b.min[2]).min().unwrap() + (thick as i32) / 2;
        let centre = built.bricks.iter().fold([i32::MAX, i32::MIN, i32::MAX, i32::MIN], |m, b| [m[0].min(b.min[0]), m[1].max(b.min[0] + b.ext[0]), m[2].min(b.min[1]), m[3].max(b.min[1] + b.ext[1])]);
        let (cx, cy) = ((centre[0] + centre[1]) as f64 / 2.0, (centre[2] + centre[3]) as f64 / 2.0);
        let mut sides: Vec<(f64, f64)> = built
            .bricks
            .iter()
            .filter(|b| b.min[2] <= mid && mid < b.min[2] + b.ext[2] && shape_info(b.mask).unwrap().kind == Kind::Ramp)
            .filter_map(|b| {
                let (x, y) = (b.min[0] as f64 + b.ext[0] as f64 / 2.0 - cx, b.min[1] as f64 + b.ext[1] as f64 / 2.0 - cy);
                (x > 0.0 && y > 0.0 && x.hypot(y) > radius).then(|| (y.atan2(x), (b.ext[0] as f64).atan2(b.ext[1] as f64).to_degrees()))
            })
            .collect();
        sides.sort_by(|a, b| a.0.total_cmp(&b.0));
        let slopes: Vec<f64> = sides.iter().map(|s| s.1.round()).collect();
        assert!(slopes.len() >= 5, "radius {radius}: only {} sloped sides in a quarter", slopes.len());
        assert!(slopes.windows(2).all(|w| w[0] <= w[1]), "radius {radius} thick {thick}: the outline's slopes go back and forth: {slopes:?}");
        // nearly upright where it leaves the x axis, nearly level at the y axis
        assert!(slopes[0] < 30.0 && slopes[slopes.len() - 1] > 60.0, "radius {radius} thick {thick}: {slopes:?}");
    }
}

#[test]
fn a_circle_built_as_a_tube_stretches_and_fills() {
    let ring = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 14.0, thick: 6.0, tube: true, ..Spec::default() };
    let size = |built: &Built, k: usize| built.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap() - built.bricks.iter().map(|b| b.min[k]).min().unwrap();
    let plain = check(&ring);
    assert_eq!([size(&plain, 0), size(&plain, 1), size(&plain, 2)], [34, 34, 6]);
    // stretched within its plane it is an ellipse, and across it a deeper or shallower tube
    let wide = check(&Spec { stretch: DVec3::new(1.5, 1.0, 1.0), ..ring.clone() });
    assert_eq!([size(&wide, 0), size(&wide, 1), size(&wide, 2)], [48, 34, 6]);
    let deep = check(&Spec { stretch: DVec3::new(1.0, 1.0, 2.0), ..ring.clone() });
    assert_eq!([size(&deep, 0), size(&deep, 1), size(&deep, 2)], [34, 34, 12]);
    let shallow = check(&Spec { stretch: DVec3::new(1.0, 1.0, 0.5), ..ring.clone() });
    assert_eq!(size(&shallow, 2), 3);
    for built in [&deep, &shallow] {
        assert!(built.bricks.iter().any(|b| shape_info(b.mask).unwrap().kind == Kind::Tet), "no chamfer left");
    }
    // facing x, its plane is y and z, and x is its depth
    let turned = check(&Spec { plane: 0, stretch: DVec3::new(2.0, 1.0, 1.5), ..ring.clone() });
    assert_eq!([size(&turned, 0), size(&turned, 1), size(&turned, 2)], [12, 34, 48]);
    // filled, the hole is gone and the rim is still rounded
    let filled = check(&Spec { fill: true, ..ring.clone() });
    let covers = |built: &Built, c: [i32; 3]| built.bricks.iter().any(|b| (0..3).all(|i| c[i] >= b.min[i] && c[i] < b.min[i] + b.ext[i]));
    assert!(covers(&filled, [0, 0, 0]) && !covers(&plain, [0, 0, 0]));
    assert_eq!([size(&filled, 0), size(&filled, 2)], [34, 6]);
    assert!(filled.bricks.iter().any(|b| shape_info(b.mask).unwrap().kind == Kind::Tet));
    assert!(filled.error / filled.solid < 0.05, "error {} of {}", filled.error, filled.solid);
}

#[test]
fn a_pyramid_is_built_exactly_from_a_handful_of_bricks() {
    let spec = Spec { form: Form::Pyramid, points: vec![at(0.0, 0.0, 0.0)], radius: 8.5, rise: Some(8.0), fill: true, ..Spec::default() };
    let built = check(&spec);
    let kind = |k: Kind| built.bricks.iter().filter(|b| shape_info(b.mask).unwrap().kind == k).count();
    // centred in a cell: a hip on each ridge, a ramp on each side, a column up the middle
    assert_eq!((built.bricks.len(), kind(Kind::Hip), kind(Kind::Ramp), kind(Kind::Cube)), (9, 4, 4, 1));
    assert_eq!(built.bricks.iter().map(|b| b.min[2]).min(), Some(0));
    assert_eq!(built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max(), Some(8));
    // exact: what little is measured is the sampling of sloped faces
    assert!(built.error / built.solid < 0.03, "error {} of {}", built.error, built.solid);
    let survey = crate::surface::survey(&Probe::new(&spec, built.grain).unwrap(), &built).unwrap();
    assert!(survey.stepped == 0.0 && survey.mean_angle < 2.0, "stepped {}, mean angle {}", survey.stepped, survey.mean_angle);
    // oblong, and flipped into a funnel
    let oblong = check(&Spec { stretch: DVec3::new(2.0, 1.0, 1.0), flip: [false, false, true], ..spec.clone() });
    let size = |k: usize| oblong.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap() - oblong.bricks.iter().map(|b| b.min[k]).min().unwrap();
    assert_eq!([size(0), size(1), size(2)], [35, 17, 8]);

    // Not filled, it is a tent: the same outside, a valley up each
    // inside ridge, and still exactly the form it is measured against.
    let tent = check(&Spec { radius: 12.5, rise: Some(12.0), thick: 4.0, fill: false, ..spec.clone() });
    let of = |k: Kind| tent.bricks.iter().filter(|b| shape_info(b.mask).unwrap().kind == k).count();
    assert!(of(Kind::Hip) >= 4 && of(Kind::Inner) >= 4, "{} hips, {} inner corners", of(Kind::Hip), of(Kind::Inner));
    assert!(tent.error < 0.01 * tent.solid, "a tent {} wrong of {}", tent.error, tent.solid);
    let whole = check(&Spec { radius: 12.5, rise: Some(12.0), fill: true, ..spec.clone() });
    assert!(tent.solid < 0.8 * whole.solid, "the tent is not hollow: {} of {}", tent.solid, whole.solid);
}

/// From saved report 24: a hollow turned form, fitted cell by cell, was
/// a quarter treads and risers.
#[test]
fn a_turned_form_is_sloped_rings_not_a_staircase() {
    let stepped = |spec: &Spec| {
        let built = check(spec);
        let survey = crate::surface::survey(&Probe::new(spec, built.grain).unwrap(), &built).unwrap();
        (built, survey.stepped / survey.area)
    };
    let bell = Spec { form: Form::Revolve, points: vec![at(0.0, 0.0, 29.0), at(17.0, 0.0, 9.0), at(24.0, 0.0, 16.0)], thick: 3.5, fill: false, ..Spec::default() };
    let (built, steps) = stepped(&bell);
    // (0.118 while the lip's crest and the groove inside it were whole cubes)
    assert!(steps < 0.08, "the bell is {steps} steps");
    for kind in [Kind::Ramp, Kind::Tet, Kind::Cut] {
        assert!(built.bricks.iter().any(|b| shape_info(b.mask).unwrap().kind == kind), "no {kind:?}");
    }
    // the same all the way round: mirrored in x and in y, and with the two
    // exchanged. The cells the bricks fill, and not their boxes: a ramp
    // joined from ramps that run on has open air in its box beyond its
    // slope, and boxes are joined along x first (`fit_volume::join`), so the
    // bricks are not the same with x and y exchanged, only what they fill.
    let cells: HashSet<[i32; 3]> = crate::occupied::cells(&built.bricks, &[]).into_iter().map(|c| c.0).collect();
    assert!(cells.iter().all(|c| cells.contains(&[-c[0], c[1], c[2]]) && cells.contains(&[c[0], -c[1], c[2]]) && cells.contains(&[c[1], c[0], c[2]])), "the bell is not the same all round");
    // Built for a drag it is laid out, sloped rings and all, but not
    // measured; and the two ways it can be laid out are measured as one
    // way alone would be.
    let quick = build_as(&bell, false).unwrap();
    assert!(quick.unmeasured && quick.error == 0.0 && quick.bricks.iter().any(|b| b.mask != CUBE));
    assert!(!built.unmeasured && built.error > 0.0);
    let (volume, wrong) = crate::report::measure(&Probe::new(&bell, built.grain).unwrap(), &built, Threads::available()).unwrap();
    assert!((volume - built.solid).abs() < 1e-9 && (wrong - built.error).abs() < 1e-9, "measured apart {wrong} of {volume}, together {} of {}", built.error, built.solid);
    // solid, and a plain dome's profile
    let (_, solid) = stepped(&Spec { fill: true, ..bell.clone() });
    let (_, dome) = stepped(&Spec { points: vec![at(0.0, 0.0, 14.0), at(9.0, 0.0, 11.0), at(14.0, 0.0, 0.0)], fill: true, ..bell.clone() });
    assert!(solid < 0.1 && dome < 0.06, "solid {solid}, dome {dome}");
    // an axis between the two grids is still fitted cell by cell
    check(&Spec { points: vec![DVec3::new(0.5, 0.0, 14.5), DVec3::new(9.5, 0.0, 11.5), DVec3::new(14.5, 0.0, 0.5)], fill: true, ..bell.clone() });
    // Shells with creases: a bowl with a lip turned outwards, and a
    // vase with a neck and a flared mouth. The crest of each lip, where
    // the outer face and the hollow's wall end on one circle, was a ring
    // of whole cubes until the two shared an outline there (9.5% and
    // 6.0% stepped). The vase's bound was 5% while a brick had a price of a
    // quarter of a cell; at the closest fit a few steps that fit closer
    // than a slope are kept, and it is 5.3%, still clear of the crest of
    // cubes.
    let (_, bowl) = stepped(&Spec { points: vec![at(0.0, 0.0, 4.0), at(14.0, 0.0, 6.0), at(22.0, 0.0, 14.0), at(21.0, 0.0, 22.0), at(26.0, 0.0, 25.0)], thick: 3.0, ..bell.clone() });
    let (_, vase) = stepped(&Spec { points: vec![at(0.0, 0.0, 3.0), at(9.0, 0.0, 3.0), at(17.0, 0.0, 18.0), at(8.0, 0.0, 30.0), at(6.0, 0.0, 35.0), at(13.0, 0.0, 42.0)], thick: 3.0, ..bell });
    assert!(bowl < 0.085 && vase < 0.056, "bowl {bowl}, vase {vase}");
}

/// A spline through points at different heights that also wander from
/// side to side lies in no plane of the grid. It is fitted cell by cell
/// along its curve, as a band or a tube, mirrored or not. (A flat curve
/// pulled out of its plane by an added point was once raised in columns
/// between two sloped surfaces. That went with added points on every
/// form but grass, and a curve like this one never came that way.)
#[test]
fn a_curve_in_no_plane_is_fitted_along_it() {
    let points = vec![at(-15.0, 0.0, 0.0), at(-5.0, 6.0, 8.0), at(5.0, -4.0, 16.0), at(15.0, 3.0, 4.0)];
    for (tube, mirror) in [(false, [false; 3]), (true, [false; 3]), (false, [false, false, true]), (true, [true, false, false])] {
        let spec = Spec { form: Form::Spline, points: points.clone(), thick: 4.0, depth: 3, tube, mirror, ..Spec::default() };
        let built = check(&spec);
        let span = |k: usize| (built.bricks.iter().map(|b| b.min[k]).min().unwrap(), built.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap());
        if mirror == [false; 3] {
            // from below its lowest point to above its highest, and across the other two axes
            let ((west, east), (south, north), (low, high)) = (span(0), span(1), span(2));
            assert!(west <= -15 && east >= 16 && low <= 0 && high >= 17 && south <= -4 && north >= 7, "tube {tube}: x {west} to {east}, y {south} to {north}, z {low} to {high}");
        } else {
            // about as far to each side of the mirror, half way between its points' lowest and highest: x 0.5, z 8.5
            // (to a cell: a curve fitted cell by cell is not held to its own mirror image brick for brick)
            let (axis, twice) = if mirror[0] { (0, 1) } else { (2, 17) };
            let (from, to) = span(axis);
            assert!((from + to - twice).abs() <= 1, "tube {tube}, mirror {mirror:?}: from {from} to {to}");
        }
        // every brick on the curve: its middle no more than a cell outside the form
        let probe = Probe::new(&spec, built.grain).unwrap();
        for b in &built.bricks {
            let middle = DVec3::from_array([0, 1, 2].map(|k| b.min[k] as f64 + b.ext[k] as f64 / 2.0));
            assert!(probe.distance(middle) < 1.0, "tube {tube}, mirror {mirror:?}: {b:?} stands off the curve");
        }
    }
}

#[test]
fn no_brick_is_longer_than_the_longest_allowed() {
    // large forms of every kind, with the longest brick set well below
    // what each would otherwise use
    let longest = 12;
    let base = Spec { max_ext: longest, ..Spec::default() };
    let forms = [
        ("sphere", Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, fill: true, ..base.clone() }),
        ("shell", Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 40.0, thick: 4.0, fill: false, ..base.clone() }),
        ("pyramid", Spec { form: Form::Pyramid, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, fill: true, ..base.clone() }),
        ("tent", Spec { form: Form::Pyramid, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, thick: 4.0, fill: false, ..base.clone() }),
        ("arch", Spec { form: Form::Arch(ArchType::Round), points: vec![at(-60.0, 0.0, 0.0), at(60.0, 0.0, 0.0)], thick: 6.0, depth: 40, ..base.clone() }),
        ("disc", Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, thick: 4.0, depth: 30, fill: true, ..base.clone() }),
        ("torus", Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, thick: 10.0, tube: true, ..base.clone() }),
        ("bell", Spec { form: Form::Revolve, points: vec![at(0.0, 0.0, 60.0), at(30.0, 0.0, 40.0), at(50.0, 0.0, 0.0)], thick: 4.0, ..base.clone() }),
    ];
    for (name, spec) in forms {
        let built = build(&spec).unwrap_or_else(|e| panic!("{name}: {e}"));
        let worst = built.bricks.iter().flat_map(|b| b.ext).max().unwrap();
        assert!(worst <= longest, "{name}: a brick {worst} long at brick size {}, with {longest} allowed", built.grain);
    }
}

#[test]
fn a_turned_form_is_the_same_bricks_facing_another_way() {
    use crate::shapes::{compose, quarter};
    let pyramid = Spec { form: Form::Pyramid, points: vec![at(3.0, -2.0, 5.0)], radius: 6.5, rise: Some(9.0), fill: true, ..Spec::default() };
    let upright = build(&pyramid).unwrap();
    // a quarter turn about x: what stood up along z lies along y
    let lying = Spec { turned: quarter(0), ..pyramid.clone() };
    let built = check(&lying);
    let span = |b: &Built, k: usize| b.bricks.iter().map(|p| p.min[k] + p.ext[k]).max().unwrap() - b.bricks.iter().map(|p| p.min[k]).min().unwrap();
    assert_eq!([span(&built, 0), span(&built, 1), span(&built, 2)], [span(&upright, 0), span(&upright, 2), span(&upright, 1)]);
    assert_eq!(built.bricks.len(), upright.bricks.len());
    // as well fitted lying down as standing: measured against the form as it now faces
    assert!((built.error - upright.error).abs() < 1e-6 && (built.solid - upright.solid).abs() < 1e-6);
    // four quarter turns, one after another, are the form as it was
    let round = (0..4).fold(crate::shapes::UPRIGHT, |o, _| compose(o, quarter(2)));
    let mut again = build(&Spec { turned: round, ..pyramid.clone() }).unwrap().bricks;
    let mut first = upright.bricks.clone();
    again.sort_by_key(|b| (b.min, b.ext, b.mask));
    first.sort_by_key(|b| (b.min, b.ext, b.mask));
    assert_eq!(again, first);
    // a point of the form goes where the turn says, and comes back
    let turn = Turn::of(&lying);
    let p = DVec3::new(1.25, -4.0, 9.5);
    assert!((turn.back(turn.point(p)) - p).length() < 1e-12);
    assert!((turn.point(p) - turn.point(DVec3::ZERO) - turn.back_way(turn.back_way(turn.back_way(p)))).length() < 1e-12, "three turns back are one turn on");
}

#[test]
fn a_mirrored_form_is_its_low_side_twice() {
    // an arch with one foot two cells higher than the other
    let lopsided = Spec { form: Form::Arch(ArchType::Round), points: vec![at(-12.0, 0.0, -2.0), at(16.0, 0.0, 0.0)], thick: 3.0, ..Spec::default() };
    let cells = |b: &Built| -> HashSet<[i32; 3]> { b.bricks.iter().flat_map(|k| (0..k.ext[0]).flat_map(move |x| (0..k.ext[1]).flat_map(move |y| (0..k.ext[2]).map(move |z| [k.min[0] + x, k.min[1] + y, k.min[2] + z])))).collect() };
    // the middle of its points along x is 2.5, so cell x has its image at 4 - x
    let same_both_sides = |c: &HashSet<[i32; 3]>| c.iter().all(|p| c.contains(&[4 - p[0], p[1], p[2]]));
    let plain = cells(&build(&lopsided).unwrap());
    assert!(!same_both_sides(&plain), "the arch was symmetric to begin with");
    let fixed = check(&Spec { mirror: [true, false, false], ..lopsided.clone() });
    let both = cells(&fixed);
    assert!(same_both_sides(&both), "the mirrored arch is not the same on both sides");
    // its low side is the arch's own low side, foot and all
    let lowest = |c: &HashSet<[i32; 3]>, side: fn(i32) -> bool| c.iter().filter(|p| side(p[0])).map(|p| p[2]).min().unwrap();
    assert_eq!(lowest(&both, |x| x < -6), lowest(&plain, |x| x < -6));
    assert_eq!(lowest(&both, |x| x > 10), lowest(&plain, |x| x < -6), "the far foot is not the near foot's image");
    // and brick for brick, not only cell for cell
    let mut left: Vec<(u8, [i32; 3], [i32; 3])> = fixed.bricks.iter().map(|b| (b.mask, b.min, b.ext)).collect();
    let mut right: Vec<(u8, [i32; 3], [i32; 3])> = fixed.bricks.iter().map(|b| ((0..8u8).fold(0u8, |m, c| m | (b.mask >> c & 1) << (c ^ 1)), [5 - b.min[0] - b.ext[0], b.min[1], b.min[2]], b.ext)).collect();
    left.sort();
    right.sort();
    assert_eq!(left, right);

    // the curve itself: an open one kept from whichever end is low, a closed one round its low side
    let open = [DVec3::new(-4.0, 0.0, 0.0), DVec3::new(0.0, 0.0, 3.0), DVec3::new(2.0, 0.0, 5.0), DVec3::new(6.0, 0.0, 9.0)];
    let made = mirrored(&open, false, 0, 1.0);
    assert_eq!((made[0], made[made.len() - 1]), (open[0], DVec3::new(6.0, 0.0, 0.0)));
    assert!(made.iter().zip(made.iter().rev()).all(|(p, q)| (p.x + q.x - 2.0).abs() < 1e-9 && (p.z - q.z).abs() < 1e-9));
    let turned: Vec<DVec3> = open.iter().rev().copied().collect();
    assert_eq!(mirrored(&turned, false, 0, 1.0), made);
    let square = [DVec3::new(-3.0, 0.0, 0.0), DVec3::new(5.0, 0.0, 0.0), DVec3::new(5.0, 0.0, 4.0), DVec3::new(-3.0, 0.0, 2.0)];
    let made = mirrored(&square, true, 0, 0.0);
    assert!(made.iter().all(|p| made.iter().any(|q| (p.x + q.x).abs() < 1e-9 && (p.z - q.z).abs() < 1e-9)) && made.iter().any(|p| p.x == 3.0));
    // crossing the middle three times, there is no one low side: left as it is
    let wavy = [DVec3::new(-2.0, 0.0, 0.0), DVec3::new(2.0, 0.0, 1.0), DVec3::new(-2.0, 0.0, 2.0), DVec3::new(2.0, 0.0, 3.0)];
    assert_eq!(mirrored(&wavy, false, 0, 0.0), wavy.to_vec());
    // and mirrored along the axis it lies flat across, a flat curve is
    // left as it is, on either side of the mirror: it never leaves its
    // plane (see `curve`)
    for plane in [-1.0, 0.0, 1.0] {
        assert_eq!(mirrored(&open, false, 1, plane), open.to_vec());
        assert_eq!(mirrored(&square, true, 1, plane), square.to_vec());
    }
}

#[test]
fn fix_symmetry_makes_the_high_side_the_mirror_of_the_low() {
    // a ball of radius 6 about the origin, in eight like corners
    let ball = |p: DVec3| p.length() - 6.0;
    let whole: Vec<CellBrick> = (0..8)
        .map(|c| CellBrick { special: Special::NONE, mask: CUBE, min: [0, 1, 2].map(|k| if c >> k & 1 == 1 { 0 } else { -4 }), ext: [4; 3] })
        .collect();
    // already symmetric: nothing to do
    let mut bricks = whole.clone();
    assert!(!symmetrise(&mut bricks, &ball));
    assert_eq!(bricks, whole);
    // one high corner turned into a ramp, another lost: both put right, from the low side
    let mut bricks = whole.clone();
    bricks[7].mask = 0x77;
    bricks.remove(3);
    assert!(symmetrise(&mut bricks, &ball));
    let mut found = bricks.clone();
    found.sort_by_key(|b| b.min);
    let mut expected = whole.clone();
    expected.sort_by_key(|b| b.min);
    assert_eq!(found, expected);
    // a form that is not symmetric along an axis is left alone along it
    let lopsided = |p: DVec3| (p - DVec3::new(0.0, 0.0, 1.5)).length() - 6.0;
    let mut bricks = whole.clone();
    for b in bricks.iter_mut().filter(|b| b.min[2] == 0) {
        b.ext[2] = 2; // the top half as thick, all four corners alike
    }
    let short = bricks.clone();
    assert!(!symmetrise(&mut bricks, &lopsided));
    assert_eq!(bricks, short);
    // and through a whole build it changes nothing where the fit is already symmetric
    let arch = Spec { form: Form::Arch(ArchType::Round), points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0)], thick: 3.0, ..Spec::default() };
    let mut plain = build(&arch).unwrap().bricks;
    let mut fixed = check(&Spec { symmetric: true, ..arch.clone() }).bricks;
    plain.sort_by_key(|b| (b.min, b.ext, b.mask));
    fixed.sort_by_key(|b| (b.min, b.ext, b.mask));
    assert_eq!(plain, fixed);
}

#[test]
fn problems_are_reported_not_built() {
    let err = |spec: Spec| build(&spec).unwrap_err();
    assert!(err(Spec {
        form: Form::Arc,
        points: vec![at(0.0, 0.0, 0.0)],
        ..Spec::default()
    })
    .contains("3 points"));
    let line = vec![at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(2.0, 0.0, 0.0)];
    assert!(err(Spec {
        form: Form::Arc,
        points: line,
        ..Spec::default()
    })
    .contains("straight line"));
    assert!(err(Spec {
        form: Form::Sphere,
        points: vec![at(0.0, 0.0, 0.0)],
        radius: 5000.0,
        ..Spec::default()
    })
    .contains("too large"));
    // Past the span a form may be (25,000 since 2026-11-18, the user's
    // ceiling), refused by name; within it but too many cells, refused
    // as too large, and soon: a sphere, and a lawn whose ground is not
    // even worked out (`lawn_ground`), which Randomize asked for before
    // any build could refuse it.
    let started = std::time::Instant::now();
    assert!(err(Spec { form: Form::Sphere, points: vec![at(0.5, 0.5, 0.5)], radius: MAX_SPAN + 1.0, ..Spec::default() }).contains("more than 25000 microbricks"));
    assert!(err(Spec { form: Form::Sphere, points: vec![at(0.5, 0.5, 0.5)], radius: 20_000.0, ..Spec::default() }).contains("too large"));
    let lawn = Spec { form: Form::Landscape, points: vec![at(-20.5, 0.5, 0.5), at(20.5, 0.5, 0.5)], radius: 20_000.0, rise: Some(5.0), ..Spec::default() };
    assert!(err(lawn.clone()).contains("too large") && lawn_ground(&lawn).is_none());
    assert!(lawn_ground(&Spec { radius: 40.0, ..lawn }).is_some());
    assert!(started.elapsed().as_secs() < 20, "refusing took {:?}", started.elapsed());
    // a point flung far away is refused at once, whatever the form: these
    // used to run out of memory building the curve before any size check
    let far = vec![at(0.0, 0.0, 0.0), at(3.0e7, 0.0, 2.0e6)];
    for (form, tube) in [
        (Form::Arch(ArchType::Round), false),
        (Form::Spline, false),
        (Form::Spline, true),
        (Form::Bezier, true),
        (Form::Revolve, false),
    ] {
        let started = std::time::Instant::now();
        assert!(
            err(Spec {
                form,
                tube,
                points: far.clone(),
                ..Spec::default()
            })
            .contains("too large"),
            "{form:?}"
        );
        assert!(
            started.elapsed().as_millis() < 200,
            "{form:?} took {:?} to refuse",
            started.elapsed()
        );
    }
    assert!(err(Spec {
        form: Form::Arch(ArchType::Round),
        points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0)],
        rise: Some(1.0e6),
        ..Spec::default()
    })
    .contains("too large"));
    assert!(err(Spec {
        form: Form::Sphere,
        points: vec![at(0.0, 0.0, 0.0)],
        radius: f64::NAN,
        ..Spec::default()
    })
    .contains("positive"));
}

/// Forms of every kind that shares work out over threads, each small
/// enough to build in a few milliseconds.
fn forms_built_on_threads() -> Vec<(&'static str, Spec)> {
    use crate::pattern::{Mosaic, Stones};
    let ball = Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 14.0, fill: true, ..Spec::default() };
    let ring = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 24.0, thick: 6.0, tube: true, ..Spec::default() };
    // a curve through points at different heights and across both of the other axes, in no plane
    let climbing: Vec<DVec3> = vec![at(-24.0, 0.0, 0.0), at(-8.0, 10.0, 6.0), at(8.0, -6.0, 14.0), at(24.0, 4.0, 5.0)];
    let wavy: Vec<DVec3> = (0..5).map(|i| at(i as f64 * 20.0 - 40.0, if i % 2 == 0 { -8.0 } else { 8.0 }, 0.0)).collect();
    let band = Spec { form: Form::Spline, points: wavy, thick: 14.0, depth: 2, ..Spec::default() };
    let floor = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 26.0, fill: true, depth: 3, ..Spec::default() };
    let mosaic = |style: usize| Mosaic { style, size: 2, bevel: false, border: 1, seed: 5, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [40, 30] };
    let cube = Spec { form: Form::Cube, points: vec![at(0.0, 0.0, 0.0)], radius: 13.0, stretch: DVec3::new(1.5, 1.0, 0.6), fill: true, ..Spec::default() };
    vec![
        // measured layer by layer
        ("solid sphere", ball.clone()),
        ("ellipsoid, brick size chosen for it", Spec { stretch: DVec3::new(1.0, 0.7, 1.3), ..ball.clone() }),
        // fitted cell by cell, a row of blocks at a time
        ("thin hollow sphere", Spec { fill: false, thick: 2.0, ..ball.clone() }),
        // circles fitted together
        ("bell", Spec { form: Form::Revolve, points: vec![at(0.0, 0.0, 29.0), at(17.0, 0.0, 9.0), at(24.0, 0.0, 16.0)], thick: 3.5, ..Spec::default() }),
        ("vase, filled", Spec { form: Form::Revolve, points: vec![at(0.0, 0.0, 20.0), at(6.0, 0.0, 10.0), at(8.0, 0.0, 0.0)], fill: true, ..Spec::default() }),
        // outlines sampled together
        ("ring as a pipe", ring.clone()),
        ("ring as stacked bands", Spec { protrude: true, ..ring.clone() }),
        ("tube along a curve in no plane", Spec { form: Form::Spline, points: climbing.clone(), thick: 5.0, tube: true, ..Spec::default() }),
        ("band along a curve in no plane", Spec { form: Form::Spline, points: climbing, thick: 4.0, depth: 3, ..Spec::default() }),
        ("band along a spline", band.clone()),
        ("arch", Spec { form: Form::Arch(ArchType::Round), points: vec![at(-30.0, 0.0, 0.0), at(30.0, 0.0, 0.0)], thick: 3.0, depth: 4, ..Spec::default() }),
        ("pyramid", Spec { form: Form::Pyramid, points: vec![at(0.0, 0.0, 0.0)], radius: 12.0, fill: true, ..Spec::default() }),
        // stones fitted together, then laid in order
        ("stepping stones on a band", Spec { stones: Some(Stones { size: 7.0, gap: 0.5, uneven: 0.6, seed: 3 }), ..band.clone() }),
        ("small stones with no gap on a disc", Spec { stones: Some(Stones { size: 4.0, gap: 0.0, uneven: 1.0, seed: 8 }), ..floor.clone() }),
        // tiles drawn together
        ("medallions", Spec { mosaic: Some(mosaic(0)), ..floor.clone() }),
        ("rug", Spec { mosaic: Some(mosaic(1)), ..floor.clone() }),
        ("planks", Spec { mosaic: Some(mosaic(2)), ..floor.clone() }),
        ("bricks", Spec { mosaic: Some(mosaic(3)), ..floor.clone() }),
        ("bricks with bevelled tops", Spec { mosaic: Some(Mosaic { bevel: true, ..mosaic(3) }), ..floor.clone() }),
        ("bevelled bricks with no mortar on a band", Spec { mosaic: Some(Mosaic { bevel: true, mortar: false, sunk: false, uneven: [0; 2], stagger: 50, ..mosaic(3) }), depth: 4, ..band }),
        ("cobblestone", Spec { mosaic: Some(mosaic(4)), ..floor.clone() }),
        // a pattern on the flat part of a form that is not flat all over, and on a form's sides
        ("rounded disc with a rug", Spec { tube: true, thick: 6.0, mosaic: Some(mosaic(1)), ..floor.clone() }),
        ("rounded disc with cobblestone", Spec { tube: true, thick: 6.0, mosaic: Some(mosaic(4)), ..floor.clone() }),
        ("solid cube", cube.clone()),
        ("hollow cube", Spec { fill: false, thick: 3.0, ..cube.clone() }),
        ("cube with bricks on its top and sides", Spec { mosaic: Some(Mosaic { bevel: true, border: 0, ..mosaic(3) }), ..cube.clone() }),
        ("hollow cube with cobblestone on its sides", Spec { fill: false, thick: 3.0, mosaic: Some(Mosaic { border: 0, ..mosaic(4) }), ..cube }),
    ]
}

/// Whatever differs between two builds of one form: nothing, if they
/// are the same bricks in the same order with the same figures, to the
/// last bit.
fn difference(a: &Built, b: &Built) -> Option<String> {
    if a.bricks.len() != b.bricks.len() {
        return Some(format!("{} bricks against {}", a.bricks.len(), b.bricks.len()));
    }
    if let Some(k) = (0..a.bricks.len()).find(|k| a.bricks[*k] != b.bricks[*k]) {
        return Some(format!("brick {k} of {} is {:?} against {:?}", a.bricks.len(), a.bricks[k], b.bricks[k]));
    }
    if a.shades != b.shades {
        return Some("the same bricks in other colours".into());
    }
    if (a.solid.to_bits(), a.error.to_bits()) != (b.solid.to_bits(), b.error.to_bits()) {
        return Some(format!("volume {} and discrepancy {} against {} and {}", a.solid, a.error, b.solid, b.error));
    }
    ((a.grain, a.unmeasured, &a.path) != (b.grain, b.unmeasured, &b.path)).then(|| "another brick size, curve, or measured and not".into())
}

#[test]
fn a_build_is_the_same_on_any_number_of_threads() {
    // A build is compared with builds saved in reports and tests, and a
    // seeded pattern has to be one pattern on every machine: so the
    // number of threads may decide how long a build takes and nothing
    // else. `forced` shares out even these small forms, which are
    // otherwise under every threshold; 3 and 7 so that the work is cut
    // where no block, row or power of two ends.
    let mut bricks = 0;
    for (name, spec) in forms_built_on_threads() {
        for measured in [true, false] {
            let one = build_with(&spec, measured, Threads::ONE).unwrap_or_else(|e| panic!("{name}: {e}"));
            bricks += one.bricks.len();
            for threads in [2, 3, 7] {
                let several = build_with(&spec, measured, Threads::forced(threads)).unwrap_or_else(|e| panic!("{name} on {threads} threads: {e}"));
                if let Some(differs) = difference(&one, &several) {
                    panic!("{name}, {}, on {threads} threads and on one: {differs}", if measured { "measured" } else { "unmeasured" });
                }
            }
            // and as the editor builds it, on as many as there are, where there is work enough for them
            let usual = build_as(&spec, measured).unwrap();
            assert!(difference(&one, &usual).is_none(), "{name}: {:?}", difference(&one, &usual));
        }
    }
    // (the forms did build: a pattern that laid nothing would pass every comparison)
    assert!(bricks > 20_000, "{bricks}");
}
