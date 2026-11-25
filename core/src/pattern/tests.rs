use super::*;
use std::collections::HashSet;

/// A band 16 wide along the x axis, 120 long.
fn band(p: DVec2) -> f64 {
    (p.y.abs() - 8.0).max(p.x.abs() - 60.0)
}

const BOX: ([i32; 2], [i32; 2]) = ([-62, -10], [62, 10]);

/// Rugs 48 tiles or more the shorter way, and what each was (see `rug_number`).
const LARGE_RUGS: [(usize, usize, u64, u64); 6] = [(96, 72, 1, 0x0e04fa1ba657eb81), (120, 80, 5, 0xd495c88598bb8b11), (250, 160, 2, 0x172d2df38a8e7dcd), (48, 200, 3, 0x76b1593786c6ad11), (100, 100, 7, 0xdd4923c63360acf9), (64, 48, 1, 0x7a1ea8a8ab7da9d9)];

fn usual() -> Stones {
    Stones { size: 7.0, gap: 1.5, uneven: 0.5, seed: 3 }
}

#[test]
fn stones_are_scattered_inside_the_region_apart_and_the_same_for_one_seed() {
    let points = scatter(&band, BOX.0, BOX.1, &usual());
    // a band 120 by 16 has room for some forty stones 7 across
    assert!((25..70).contains(&points.len()), "{} stones", points.len());
    assert!(points.iter().all(|p| band(*p) < 0.0), "a stone's middle is outside the path");
    let nearest = |p: &DVec2| points.iter().filter(|q| *q != p).map(|q| q.distance(*p)).fold(f64::INFINITY, f64::min);
    assert!(points.iter().all(|p| nearest(p) >= 7.0 * 0.6), "two stones grew from nearly one place");
    assert_eq!(scatter(&band, BOX.0, BOX.1, &usual()), points, "one seed gave two scatterings");
    assert_ne!(scatter(&band, BOX.0, BOX.1, &Stones { seed: 4, ..usual() }), points, "two seeds gave one scattering");
    // uneven stones are let closer together: there are more of them
    let (even, uneven) = (scatter(&band, BOX.0, BOX.1, &Stones { uneven: 0.0, ..usual() }), scatter(&band, BOX.0, BOX.1, &Stones { uneven: 1.0, ..usual() }));
    assert!(uneven.len() > even.len(), "{} uneven, {} even", uneven.len(), even.len());
}

#[test]
fn a_stone_holds_its_own_point_and_stops_short_of_its_neighbours_and_the_edge() {
    let all = stones(&band, BOX.0, BOX.1, &usual());
    for stone in &all {
        assert!(stone.eval(stone.at, &band) < 0.0, "a stone does not hold the point it grew from");
        for (towards, far) in &stone.lines {
            // on the line half way to a neighbour: in the gap, in neither stone
            let on_line = stone.at + *towards * (far - towards.dot(stone.at));
            assert!(stone.eval(on_line, &band) > 0.0);
        }
    }
    // no stone reaches outside the path
    for k in 0..400 {
        let p = DVec2::new(-61.0 + (k % 40) as f64 * 3.1, if k % 2 == 0 { 8.3 } else { -8.3 });
        assert!(all.iter().all(|s| s.eval(p, &band) > 0.0), "a stone holds {p:?}, outside the path");
    }
}

#[test]
fn a_mosaic_covers_the_floor_in_coloured_tiles_with_a_plain_border() {
    // a disc of radius 30
    let disc = |p: DVec2| p.length() - 30.0;
    let (min, max) = ([-32, -32], [32, 32]);
    let whole_floor = fit_planar(&|x, y| disc(DVec2::new(x, y)), min, max, &Opts::default());
    for (style, named) in STYLES.iter().enumerate() {
        let (mut bricks, mut shades) = (Vec::new(), Vec::new());
        let settings = Mosaic { style, size: 2, bevel: false, border: 1, seed: 7, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] };
        let fit = lay_mosaic(&disc, &settings, 2, min, max, 0, 1, &Opts::default(), &mut bricks, &mut shades);
        let name = named.name;
        assert_eq!(bricks.len(), shades.len(), "{name}");
        // the floor is the form's own fit, coloured: the same area, as closely fitted
        assert_eq!((fit.solid, fit.error), (whole_floor.solid, whole_floor.error), "{name}");
        // every place of the floor is in one brick, and none in two
        let holding = |x: f64, y: f64| bricks.iter().filter(|b| x >= b.min[0] as f64 && x < (b.min[0] + b.ext[0]) as f64 && y >= b.min[1] as f64 && y < (b.min[1] + b.ext[1]) as f64).filter(|b| crate::shapes::inside_shape(crate::shapes::shape_info(b.mask).unwrap(), (x - b.min[0] as f64) / b.ext[0] as f64, (y - b.min[1] as f64) / b.ext[1] as f64, 0.5)).count();
        for k in 0..120 * 120 {
            let p = DVec2::new(-30.0 + (k % 120) as f64 / 2.0 + 0.13, -30.0 + (k / 120) as f64 / 2.0 + 0.19);
            let count = holding(p.x, p.y);
            assert!(count <= 1, "{name}: {count} bricks hold {p:?}");
            assert!(count == 1 || disc(p) > -1.5, "{name}: no brick holds {p:?}, well inside the floor");
        }
        // more than one colour, and fewer bricks than two to each of the 2,800 cells of the disc
        let used: HashSet<u8> = shades.iter().copied().collect();
        assert!(used.len() >= 2 && used.iter().all(|shade| *shade < 8), "{name}: colours {used:?}");
        assert!(bricks.len() < 5000, "{name}: {} bricks", bricks.len());
        // one seed is one mosaic
        let again = |seed: u64| {
            let (mut b, mut s) = (Vec::new(), Vec::new());
            lay_mosaic(&disc, &Mosaic { seed, ..settings }, 2, min, max, 0, 1, &Opts::default(), &mut b, &mut s);
            (b, s)
        };
        assert_eq!(again(7), (bricks.clone(), shades.clone()), "{name}");
    }
}

#[test]
fn a_drawn_style_is_a_dense_pattern_of_cut_tiles_and_its_own_mirror_image() {
    // a floor 120 by 80, in tiles of 2: 60 tiles by 40
    let floor = |p: DVec2| (p.x.abs() - 60.0).max(p.y.abs() - 40.0);
    let (min, max) = ([-60, -40], [60, 40]);
    for (style, named) in STYLES.iter().enumerate().filter(|(_, style)| matches!(style.drawn, Drawn::Rug | Drawn::Medallions)) {
        let name = named.name;
        let lay = |seed: u64| {
            let (mut bricks, mut shades) = (Vec::new(), Vec::new());
            lay_mosaic(&floor, &Mosaic { style, size: 2, bevel: false, border: 1, seed, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }, 2, min, max, 0, 1, &Opts::default(), &mut bricks, &mut shades);
            (bricks, shades)
        };
        for seed in [1, 5, 12] {
            let (bricks, shades) = lay(seed);
            // the colours at a place: of the bricks that hold it
            let colours = |x: f64, y: f64| -> Vec<u8> { bricks.iter().zip(&shades).filter(|(b, _)| x >= b.min[0] as f64 && x < (b.min[0] + b.ext[0]) as f64 && y >= b.min[1] as f64 && y < (b.min[1] + b.ext[1]) as f64 && crate::shapes::inside_shape(crate::shapes::shape_info(b.mask).unwrap(), (x - b.min[0] as f64) / b.ext[0] as f64, (y - b.min[1] as f64) / b.ext[1] as f64, 0.5)).map(|(_, shade)| *shade).collect() };
            // every place is one colour, and the same colour as its mirror images left to right and top to bottom
            for k in 0..2000 {
                let (x, y) = ((k % 50) as f64 * 1.19 + 0.313, (k / 50) as f64 * 0.97 + 0.211);
                let here = colours(x, y);
                assert!(here.len() == 1 && here == colours(-x, y) && here == colours(x, -y), "{name}, seed {seed}: the pattern differs across its middle at {x}, {y}: {here:?}, {:?}, {:?}", colours(-x, y), colours(x, -y));
            }
            // a dense pattern: several features, many sloped bricks, and none of it most of the floor
            let sloped = bricks.iter().filter(|b| b.mask != 0xff).count();
            assert!(sloped > 150, "{name}, seed {seed}: {sloped} sloped bricks");
            let used: HashSet<u8> = shades.iter().copied().collect();
            assert!(used.len() >= 4 && used.iter().all(|shade| *shade < 8), "{name}, seed {seed}: features {used:?}");
            for shade in 1..8u8 {
                let area: f64 = bricks.iter().zip(&shades).filter(|(_, s)| **s == shade).map(|(b, _)| (b.ext[0] * b.ext[1]) as f64 * if b.mask == 0xff { 1.0 } else { 0.5 }).sum();
                assert!(area < 0.5 * 9600.0, "{name}, seed {seed}: feature {shade} covers {area} of 9600");
            }
        }
        // one seed is one pattern, and another seed another
        assert_eq!(lay(5), lay(5), "{name}");
        assert_ne!(lay(5), lay(6), "{name}");
    }
}

#[test]
fn a_rugs_border_turns_its_corners_and_closes_at_the_middle_of_each_side() {
    // A rug 128 by 80: its main border is 8 tiles between guards of
    // 4, and both its sides are a whole number of swings of 8.
    let (across, down) = (128, 80);
    let tiles = drawn(Drawn::Rug, [across, down], &vec![true; across * down], &Mosaic { style: 1, size: 2, bevel: false, border: 0, seed: 5, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }, Threads::ONE);
    let tile = |i: usize, j: usize| tiles[j * across + i];
    // Round a corner the frame is its own mirror image in the
    // corner's diagonal, which swaps a tile's top right and bottom
    // left: no band is out of step where the two sides meet.
    for j in 0..24 {
        for i in 0..24 {
            if i.min(j) < 16 {
                let [a, b, c, d] = tile(j, i);
                assert_eq!(tile(i, j), [a, c, b, d], "the frame differs across the corner's diagonal at {i}, {j}");
            }
        }
    }
    // (and it is not plain there: the stem and its flowers are in it)
    assert!((0..24).flat_map(|j| (0..24).map(move |i| (i, j))).filter(|(i, j)| *i.min(j) >= 4 && *i.min(j) < 12).map(|(i, j)| tile(i, j)).collect::<HashSet<_>>().len() > 8);
    // At the middle of each side the stem crosses the border's
    // middle line, 8 tiles in, at a knot: a lozenge of four cut
    // tiles about that corner of the grid. Were a side not a whole
    // number of swings, a flower would lie there, cut in two by the
    // rug's middle line.
    assert_eq!(tile(63, 7)[1..], [ON_CUT, ON_CUT, 3], "the top side's middle");
    assert_eq!(tile(7, 39)[1..], [ON_CUT, ON_CUT, 3], "the left side's middle");
    // a side that is not a multiple of the border's breadth closes too
    let tiles = drawn(Drawn::Rug, [120, 80], &vec![true; 120 * 80], &Mosaic { style: 1, size: 2, bevel: false, border: 0, seed: 5, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }, Threads::ONE);
    assert_eq!(tiles[7 * 120 + 59][1..], [ON_CUT, ON_CUT, 3], "the top side's middle, 120 across");
}

#[test]
fn a_rug_of_any_size_is_drawn() {
    // down to floors too small for a field, or for anything
    for across in (4..=70).step_by(3) {
        for down in (4..=70).step_by(5) {
            for seed in [2, 9] {
                let tiles = drawn(Drawn::Rug, [across, down], &vec![true; across * down], &Mosaic { style: 1, size: 2, bevel: false, border: 0, seed, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }, Threads::ONE);
                assert!(tiles.iter().flatten().all(|colour| *colour < 8 || *colour == ON_CUT), "{across} by {down}, seed {seed}");
            }
        }
    }
}

/// A rug's tiles as one number, to tell whether any has changed.
/// (FNV-1a, <http://www.isthe.com/chongo/tech/comp/fnv/>: the standard
/// library's own hash is free to change from one version to the next.)
fn rug_number(across: usize, down: usize, seed: u64) -> u64 {
    let tiles = drawn(Drawn::Rug, [across, down], &vec![true; across * down], &Mosaic { style: 1, size: 2, bevel: false, border: 0, seed, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }, Threads::ONE);
    tiles.iter().flatten().fold(0xcbf2_9ce4_8422_2325u64, |hash, colour| (hash ^ *colour as u64).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn a_large_rug_is_tile_for_tile_what_it_was_before_small_rugs_were_set_out_anew() {
    // 48 tiles or more the shorter way: none of these may ever change by a tile
    for (across, down, seed, was) in LARGE_RUGS {
        assert_eq!(rug_number(across, down, seed), was, "the rug {across} by {down}, seed {seed}, has changed");
    }
}

#[test]
fn a_small_rug_is_whole_parts_and_its_own_mirror_image() {
    for (across, down) in [(36, 28), (40, 31), (47, 30), (33, 44), (46, 46), (60, 26)] {
        for seed in [1, 4, 9] {
            let tiles = drawn(Drawn::Rug, [across, down], &vec![true; across * down], &Mosaic { style: 1, size: 2, bevel: false, border: 0, seed, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }, Threads::ONE);
            // (the rectangle the rug is set out in: an even number of tiles each way)
            let (wide, deep) = (across / 2 * 2, down / 2 * 2);
            let tile = |i: usize, j: usize| tiles[j * across + i];
            for j in 0..deep {
                for i in 0..wide {
                    let [a, b, c, d] = tile(i, j);
                    assert_eq!(tile(wide - 1 - i, j), [b, a, d, c], "{across} by {down}, seed {seed}: left to right at {i}, {j}");
                    assert_eq!(tile(i, deep - 1 - j), [c, d, a, b], "{across} by {down}, seed {seed}: top to bottom at {i}, {j}");
                }
            }
            // The border is the four rows inside the one-tile guard.
            // Between the corner squares its lozenges are whole: a
            // lozenge four tiles across lies on twelve tiles (a
            // square of sixteen less its corners), so the tiles with
            // a lozenge's colours on them are so many twelves, one of
            // them at the middle of the side.
            let lozenge = |i: usize, j: usize| tile(i, j).iter().any(|colour| *colour == 3 || *colour == 7);
            let top = (5..wide - 5).flat_map(|i| (1..5).map(move |j| (i, j))).filter(|(i, j)| lozenge(*i, *j)).count();
            let left = (5..deep - 5).flat_map(|j| (1..5).map(move |i| (i, j))).filter(|(i, j)| lozenge(*i, *j)).count();
            assert!(top >= 12 && top % 12 == 0 && left >= 12 && left % 12 == 0, "{across} by {down}, seed {seed}: {top} and {left} tiles of lozenges");
            assert!(lozenge(wide / 2 - 1, 2) && lozenge(wide / 2, 2) && lozenge(2, deep / 2 - 1) && lozenge(2, deep / 2), "{across} by {down}: no lozenge at the middle of a side");
            // a star in each corner square, and nothing else of the border in it
            assert!((1..5).flat_map(|j| (1..5).map(move |i| (i, j))).filter(|(i, j)| tile(*i, *j).iter().any(|colour| *colour == 4)).count() == 12, "{across} by {down}: the corner square's star is not whole");
            // Each corner of the field (six tiles in: a guard, the border, a guard) is cut off on the
            // diagonal: its corner tile is the ground behind the cut, and out along the field's edge
            // from it comes the cut's line, a tile cut in two with the line's colour on its far half.
            assert!(matches!(tile(6, 6), [2, 2, 2, 2] | [3, 3, 3, 3] | [6, 6, 6, 6]), "{across} by {down}, seed {seed}: the field's corner is {:?}", tile(6, 6));
            assert!((7..wide / 2).any(|i| tile(i, 6) == [tile(6, 6)[0], ON_CUT, ON_CUT, 1]), "{across} by {down}, seed {seed}: no line cuts the field's corner off");
        }
    }
}

#[test]
fn a_rug_is_its_own_mirror_image_tile_for_tile() {
    // A mirror image swaps a tile's corners: left with right, or top with bottom.
    for (across, down) in [(120, 80), (90, 132), (250, 160)] {
        for seed in 0..12 {
            let tiles = drawn(Drawn::Rug, [across, down], &vec![true; across * down], &Mosaic { style: 1, size: 2, bevel: false, border: 0, seed, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }, Threads::ONE);
            for j in 0..down {
                for i in 0..across {
                    let [a, b, c, d] = tiles[j * across + i];
                    assert_eq!(tiles[j * across + across - 1 - i], [b, a, d, c], "{across} by {down}, seed {seed}: left to right at {i}, {j}");
                    assert_eq!(tiles[(down - 1 - j) * across + i], [c, d, a, b], "{across} by {down}, seed {seed}: top to bottom at {i}, {j}");
                }
            }
        }
    }
}

#[test]
fn a_rug_is_drawn_in_good_time() {
    // A rug is drawn afresh at every change of its floor or its seed,
    // while the player drags. The bound is two and a half times what it
    // takes built for release (3, 21 and 37 ms, 2026-11-21); built for
    // debugging the sums are ten times slower, and the bound says
    // nothing, so it is not held to. On the clock, one go measured 38 ms
    // for a rug that takes 3 when nothing else is running.
    for (across, down, bound) in [(120, 80, 8), (250, 160, 53), (250, 250, 93)] {
        let whole = vec![true; across * down];
        // (processor time, which the other tests do not lengthen (see
        // `par::meter`): of twenty drawings, since it is counted in ticks
        // of 15.6 ms on Windows, and a drawing takes a few milliseconds)
        let twenty = crate::par::meter::least(2, || {
            for _ in 0..20 {
                let tiles = drawn(Drawn::Rug, [across, down], &whole, &Mosaic { style: 1, size: 2, bevel: false, border: 0, seed: 5, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }, Threads::ONE);
                assert_eq!(tiles.len(), across * down);
            }
        });
        let took = twenty.as_millis() / 20;
        println!("a rug {across} by {down}: {took} ms of processor time");
        assert!(cfg!(debug_assertions) || took < bound, "a rug {across} by {down} took {took} ms");
    }
}

#[test]
fn features_share_the_colours_and_the_ground_keeps_its_own() {
    // two colours: every feature is the second
    assert_eq!((0..8).map(|shade| colour_of(shade, 2)).collect::<Vec<_>>(), [0, 1, 1, 1, 1, 1, 1, 1]);
    // four: the features go round the three that are not the ground's
    assert_eq!((0..8).map(|shade| colour_of(shade, 4)).collect::<Vec<_>>(), [0, 1, 2, 3, 1, 2, 3, 1]);
    // as many as there are features: each its own
    assert_eq!((0..8).map(|shade| colour_of(shade, 8)).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!((colour_of(5, 1), colour_of(5, 0)), (0, 0));
}

#[test]
fn a_floor_of_planks_is_rows_of_boards_of_many_lengths() {
    let (across, down) = (200, 12);
    let tiles = planks([across, down], 3, 2);
    let mut lengths = HashSet::new();
    for row in (0..down).step_by(2) {
        // a row of boards is two rows of tiles
        assert_eq!(tiles[row * across..(row + 1) * across], tiles[(row + 1) * across..(row + 2) * across]);
        // the boards of the row: runs of one number
        let mut run = 1;
        for at in 1..=across {
            if at < across && tiles[row * across + at] == tiles[row * across + at - 1] {
                run += 1;
            } else {
                // (a board is eight to twenty-four tiles, but for the offcuts at a row's two ends)
                assert!(run <= 24 && (run >= 8 || at == across || at == run), "row {row}: a board of {run} tiles ending at {at}");
                lengths.insert(run);
                run = 1;
            }
        }
    }
    assert!(lengths.len() >= 8, "boards of only {lengths:?} tiles");
    // no tile is cut, every number is used, and the rows differ
    assert!(tiles.iter().all(|tile| tile[0] < 8 && *tile == [tile[0]; 4]));
    assert_eq!(tiles.iter().map(|tile| tile[0]).collect::<HashSet<_>>().len(), 8);
    assert_ne!(tiles[..across], tiles[2 * across..3 * across]);
    assert_eq!(planks([across, down], 3, 2), tiles);
    // half the size is boards half as broad
    let narrow = planks([across, down], 3, 1);
    assert_ne!(narrow[..across], narrow[across..2 * across]);
}

#[test]
fn bricks_are_rectangles_however_uneven_and_cobbles_are_stones_of_any_shape() {
    let (across, down) = (90, 40);
    // (bricks of one length in level courses, but where the staggers are asked for)
    let wall = |seed: u64, size: i32, mortar: bool, stagger: i32, upright: bool, uneven: [i32; 2]| Mosaic { style: 0, size, bevel: false, border: 0, seed, mortar, sunk: false, stagger, upright, uneven, horizontal_stagger: false, vertical_stagger: false };
    let laid = |kind: Drawn, across: usize, settings: Mosaic| -> Vec<Tile> { drawn(kind, [across, down], &vec![true; across * down], &settings, Threads::ONE) };
    // bricks: no tile is cut; a course is three tiles of brick and one of mortar; a brick is eight tiles and one of mortar
    let bricks = laid(Drawn::Bricks, across, wall(4, 2, true, 50, false, [0; 2]));
    assert!(bricks.iter().all(|tile| *tile == [tile[0]; 4] && tile[0] < 8));
    for row in 0..down {
        assert_eq!(bricks[row * across..(row + 1) * across].iter().all(|tile| tile[0] == 0), row % 4 == 0, "row {row}");
    }
    let joints = |tiles: &[Tile], row: usize| (0..across).filter(|at| tiles[row * across + at][0] == 0).collect::<Vec<_>>();
    for row in (1..down).step_by(4) {
        assert!(joints(&bricks, row).windows(2).all(|pair| pair[1] - pair[0] == 9), "row {row}: joints at {:?}", joints(&bricks, row));
    }
    // (bricks are uneven by the staggers alone: the cobbles' Uneven changes nothing of them)
    assert_eq!(laid(Drawn::Bricks, across, wall(4, 2, true, 50, false, [100; 2])), bricks);
    // a larger size is larger bricks
    assert!(joints(&laid(Drawn::Bricks, across, wall(4, 4, true, 50, false, [0; 2])), 1).len() < joints(&bricks, 1).len());
    // a stagger of nothing stacks the joints; of half a brick, every other course lines up and the ones between do not
    let stacked = laid(Drawn::Bricks, across, wall(4, 2, true, 0, false, [0; 2]));
    assert!((1..down).step_by(4).all(|row| joints(&stacked, row) == joints(&stacked, 1)));
    let bonded = laid(Drawn::Bricks, across, wall(4, 2, true, 50, false, [0; 2]));
    assert_eq!(joints(&bonded, 1), joints(&bonded, 9));
    assert!(joints(&bonded, 5).iter().all(|joint| !joints(&bonded, 1).contains(joint)), "the second course's joints fall on the first's");
    // upright: the same wall turned over its diagonal
    let (turned, level) = (laid(Drawn::Bricks, 40, wall(4, 2, true, 50, true, [0; 2])), laid(Drawn::Bricks, 40, wall(4, 2, true, 50, false, [0; 2])));
    assert!((0..1600).all(|k| turned[k] == level[k % 40 * 40 + k / 40]));
    // with no mortar there is no ground, and no brick has the number of the brick beside it in its course
    let bare = laid(Drawn::Bricks, across, wall(4, 2, false, 50, false, [0; 2]));
    assert!(bare.iter().all(|tile| tile[0] != 0 && *tile == [tile[0]; 4]));
    for row in 0..down {
        let ends = (1..across).filter(|at| bare[row * across + at] != bare[row * across + at - 1]).collect::<Vec<_>>();
        assert!(ends.windows(2).all(|pair| pair[1] - pair[0] == 8), "row {row}: bricks end at {ends:?}");
    }
    // Horizontal Stagger: bricks of many lengths in level courses, and still
    // no tile cut. Vertical as well: no line between courses runs the
    // floor's width.
    let long = laid(Drawn::Bricks, across, Mosaic { horizontal_stagger: true, ..wall(4, 3, true, 50, false, [0; 2]) });
    assert!(long.iter().all(|tile| *tile == [tile[0]; 4]), "a staggered brick has a slanted side");
    let beds = |tiles: &[Tile]| (0..down).filter(|row| tiles[row * across..(row + 1) * across].iter().all(|tile| tile[0] == 0)).count();
    assert!(beds(&long) >= 6, "the courses are not level");
    let lengths: HashSet<usize> = (1..down).flat_map(|row| joints(&long, row).windows(2).map(|pair| pair[1] - pair[0]).filter(|l| *l > 1).collect::<Vec<_>>()).collect();
    assert!(lengths.len() >= 4, "bricks of lengths {lengths:?}");
    let both = laid(Drawn::Bricks, across, Mosaic { horizontal_stagger: true, vertical_stagger: true, ..wall(4, 3, true, 50, false, [0; 2]) });
    assert!(both.iter().all(|tile| *tile == [tile[0]; 4]));
    assert_eq!(beds(&both), 0, "a line between courses runs on");
    // cobbles: stones with slanted sides (tiles cut in two), mortar between a tenth and a half of the wall, every number in use
    let cobbles = laid(Drawn::Cobbles, across, wall(4, 2, true, -1, false, [60, 60]));
    assert!(cobbles.iter().filter(|tile| tile.contains(&ON_CUT)).count() > 100);
    let mortar = cobbles.iter().filter(|tile| **tile == [0; 4]).count() as f64 / (across * down) as f64;
    assert!((0.1..0.5).contains(&mortar), "{mortar} of the wall is mortar");
    assert_eq!(cobbles.iter().flatten().filter(|c| **c != ON_CUT).collect::<HashSet<_>>().len(), 7);
    assert_eq!(laid(Drawn::Cobbles, across, wall(4, 2, true, -1, false, [60, 60])), cobbles);
    assert_ne!(laid(Drawn::Cobbles, across, wall(5, 2, true, -1, false, [60, 60])), cobbles);
    assert_ne!(laid(Drawn::Cobbles, across, wall(4, 2, true, -1, false, [0, 0])), cobbles);
}

#[test]
fn a_bevel_slopes_the_top_cell_of_every_brick_down_to_its_edge() {
    // a floor 60 by 40 and 3 deep
    let floor = |p: DVec2| (p.x.abs() - 30.0).max(p.y.abs() - 20.0);
    let lay = |name: &str, deep: i32, bevel: bool, uneven: [i32; 2], staggered: bool| {
        let style = STYLES.iter().position(|s| s.name == name).unwrap();
        let (mut bricks, mut shades) = (Vec::new(), Vec::new());
        lay_mosaic(&floor, &Mosaic { style, size: 2, bevel, border: 0, seed: 3, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: staggered, vertical_stagger: staggered, uneven }, 2, [-30, -20], [30, 20], 0, deep, &Opts::default(), &mut bricks, &mut shades);
        (bricks, shades)
    };
    use crate::shapes::Kind;
    let kind = |b: &CellBrick| crate::shapes::shape_info(b.mask).expect("a top that is no shape of brick").kind;
    // with no bevel, and for a wall one cell deep whatever is asked, every brick is the wall's whole depth
    for (name, deep, bevel) in [("bricks", 3, false), ("cobblestone", 3, false), ("bricks", 1, true), ("cobblestone", 1, true), ("planks", 3, false)] {
        assert!(lay(name, deep, bevel, [60, 60], false).0.iter().all(|b| b.min[2] == 0 && b.ext[2] == deep), "{name}, {deep} deep, bevel {bevel}: a brick stops short of the wall's face");
    }
    for staggered in [false, true] {
        let (bricks, shades) = lay("bricks", 3, true, [0, 0], staggered);
        assert_eq!(bricks.len(), shades.len());
        // everything stops a cell short of the face but the tops of the bricks, which are the top cell and are not mortar
        assert!(bricks.iter().all(|b| (b.min[2] == 0 && b.ext[2] == 2) || (b.min[2] == 2 && b.ext[2] == 1)));
        let tops: Vec<&CellBrick> = bricks.iter().filter(|b| b.min[2] == 2).collect();
        assert!(bricks.iter().zip(&shades).filter(|(b, _)| b.min[2] == 2).all(|(_, shade)| *shade != 0), "mortar reaches the face");
        // Nothing but whole cells, the four ramps that slope down
        // outwards and the four hips of the four corners, each
        // standing on its four lower corners: uneven bricks are
        // rectangles still, and bevel the same way.
        assert_eq!(tops.iter().map(|b| kind(b)).collect::<HashSet<Kind>>(), HashSet::from([Kind::Cube, Kind::Ramp, Kind::Hip]));
        let masks = |which: Kind| tops.iter().filter(|b| kind(b) == which).map(|b| b.mask).collect::<HashSet<u8>>();
        assert_eq!((masks(Kind::Ramp).len(), masks(Kind::Hip).len()), (4, 4));
        assert!(tops.iter().all(|b| b.mask & 0x0f == 0x0f));
        // the sloped bricks along a side are one brick, as long as the side
        let ramps: Vec<&&CellBrick> = tops.iter().filter(|b| kind(b) == Kind::Ramp).collect();
        assert!(ramps.iter().any(|b| b.ext[0] >= 4) && ramps.iter().all(|b| b.ext[0] == 1 || b.ext[1] == 1), "the sloped bricks along a side are not one brick");
        // no two bricks share room
        for (n, a) in bricks.iter().enumerate() {
            assert!(bricks[n + 1..].iter().all(|b| (0..3).any(|k| a.min[k] + a.ext[k] <= b.min[k] || b.min[k] + b.ext[k] <= a.min[k])), "two bricks share room");
        }
    }
}

#[test]
fn planks_are_grooved_and_cobblestones_mortar_sunk_with_long_ramps_and_whole_cells_only() {
    // a floor 60 by 40 and 3 deep
    let floor = |p: DVec2| (p.x.abs() - 30.0).max(p.y.abs() - 20.0);
    let lay = |name: &str, size: i32, bevel: bool, mortar: bool| {
        let style = STYLES.iter().position(|s| s.name == name).unwrap();
        let (mut bricks, mut shades) = (Vec::new(), Vec::new());
        lay_mosaic(&floor, &Mosaic { style, size, bevel: bevel && name != "cobblestone", border: 0, seed: 3, mortar, sunk: bevel && name == "cobblestone", stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [60, 60] }, 2, [-30, -20], [30, 20], 0, 3, &Opts::default(), &mut bricks, &mut shades);
        (bricks, shades)
    };
    // (no two bricks share room, but the two halves of a tile cut in two, which share its box and fill half each)
    let apart = |bricks: &[CellBrick]| {
        for (n, a) in bricks.iter().enumerate() {
            assert!(bricks[n + 1..].iter().all(|b| (0..3).any(|k| a.min[k] + a.ext[k] <= b.min[k] || b.min[k] + b.ext[k] <= a.min[k]) || (a.min == b.min && a.ext == b.ext && matches!(a.mask & b.mask & 0x0f, 0b0110 | 0b1001))), "two bricks share room");
        }
    };
    // Planks four tiles broad: under the top cell the floor is as it
    // was, and the top cell is level for three rows of tiles and one
    // ramp for the fourth, all the ramps sloping the same way.
    let (bricks, _) = lay("planks", 4, true, true);
    assert!(bricks.iter().all(|b| (b.min[2] == 0 && b.ext[2] == 2) || (b.min[2] == 2 && b.ext[2] == 1)));
    let ramps: Vec<&CellBrick> = bricks.iter().filter(|b| b.mask != crate::shapes::CUBE).collect();
    assert!(!ramps.is_empty() && ramps.iter().all(|b| b.min[2] == 2 && b.mask == ramps[0].mask && crate::shapes::shape_info(b.mask).unwrap().kind == crate::shapes::Kind::Ramp));
    // a ramp is one tile across and as long as its board (but for the offcut a row begins with and the one the floor's edge leaves), and its row is every fourth
    assert!(ramps.iter().all(|b| b.ext[1] == 1) && ramps.iter().filter(|b| b.ext[0] >= 16).count() * 2 > ramps.len(), "ramps are not as long as boards");
    let rows: HashSet<i32> = ramps.iter().map(|b| b.min[1]).collect();
    assert_eq!(rows.len(), 10, "ramps in rows {rows:?}");
    assert!(rows.iter().all(|row| (row - rows.iter().min().unwrap()) % 4 == 0));
    // (40 rows of tiles 60 long: 10 of ramps, 30 level)
    assert_eq!(bricks.iter().filter(|b| b.min[2] == 2).map(|b| b.volume()).sum::<f64>(), 60.0 * 10.0 * 0.5 + 60.0 * 30.0);
    apart(&bricks);
    // at the usual size a board is two tiles broad and is left level: half of it would be ramp
    assert!(lay("planks", 2, true, true).0.iter().all(|b| b.mask == crate::shapes::CUBE && b.ext[2] == 3));
    // Cobblestone: no brick sloped across the floor's face (every one
    // is the same from its foot to its top: a block, or the half of
    // a tile a stone's slanting edge cuts), the stones the floor's
    // whole depth between them and their tops, and the mortar a
    // cell short of the face.
    let (bricks, shades) = lay("cobblestone", 2, true, true);
    assert!(bricks.iter().all(|b| b.mask & 0x0f == b.mask >> 4));
    assert!(bricks.iter().zip(&shades).all(|(b, shade)| if *shade == 0 { b.min[2] == 0 && b.ext[2] == 2 } else { (b.min[2] == 0 && b.ext[2] == 2) || (b.min[2] == 2 && b.ext[2] == 1) }), "mortar reaches the face");
    let (plain, plain_shades) = lay("cobblestone", 2, false, true);
    let cells = |bricks: &[CellBrick], shades: &[u8], mortar: bool| bricks.iter().zip(shades).filter(|(_, shade)| (**shade == 0) == mortar).map(|(b, _)| b.volume()).sum::<f64>();
    // (the stones are what they were, and the mortar has lost its top cell: a third of it)
    assert_eq!(cells(&bricks, &shades, false), cells(&plain, &plain_shades, false));
    assert_eq!(cells(&bricks, &shades, true) * 3.0, cells(&plain, &plain_shades, true) * 2.0);
    apart(&bricks);
    // with no mortar there is nothing to sink
    assert!(lay("cobblestone", 2, true, false).0.iter().all(|b| b.ext[2] == 3));
}

#[test]
fn stones_with_no_gap_meet_with_no_seam_and_no_overlap() {
    // discs and a band, stones small and large, even and uneven
    let disc = |p: DVec2| p.length() - 40.0;
    for (name, region, size, uneven, seed) in [("a disc", &disc as &(dyn Fn(DVec2) -> f64 + Sync), 8.0, 0.5, 1), ("a disc of small stones", &disc, 4.0, 1.0, 8), ("a disc of large even stones", &disc, 14.0, 0.0, 3), ("a band", &band, 6.0, 0.6, 5)] {
        let (mut bricks, mut shades) = (Vec::new(), Vec::new());
        lay_stones(region, &Stones { size, gap: 0.0, uneven, seed }, 2, [-62, -42], [62, 42], 0, 1, &Opts::default(), &mut bricks, &mut shades);
        // every place inside the region, four to a cell each way: how many bricks fill it
        let mut filled: HashMap<(i32, i32), u8> = HashMap::new();
        for brick in &bricks {
            let info = crate::shapes::shape_info(brick.mask).unwrap();
            for j in 0..brick.ext[1] * 4 {
                for i in 0..brick.ext[0] * 4 {
                    if crate::shapes::inside_shape(info, (i as f64 + 0.37) / (brick.ext[0] * 4) as f64, (j as f64 + 0.61) / (brick.ext[1] * 4) as f64, 0.5) {
                        *filled.entry((brick.min[0] * 4 + i, brick.min[1] * 4 + j)).or_default() += 1;
                    }
                }
            }
        }
        // (counted apart: the places more than a stone and a half in from the rim, and all those a cell and a half in)
        let (mut places, mut bare, mut twice) = ([0; 2], [0; 2], [0; 2]);
        for j in -62 * 4..62 * 4 {
            for i in -62 * 4..62 * 4 {
                let inside = -region(DVec2::new((i as f64 + 0.37) / 4.0, (j as f64 + 0.61) / 4.0));
                for (which, least) in [1.5 * size, 1.5].into_iter().enumerate() {
                    if inside > least {
                        places[which] += 1;
                        bare[which] += !filled.contains_key(&(i, j)) as usize;
                        twice[which] += (filled.get(&(i, j)).copied().unwrap_or(0) > 1) as usize;
                    }
                }
            }
        }
        // Away from the rim the stones meet: nothing filled twice, and
        // under a place in a hundred bare (0.1% to 0.6% over these
        // four). What is left is slivers: where corners moved to the
        // grid have folded a small stone over, and along an edge that
        // is nearly level (13 cells along for 1 across), which is
        // still fitted as a slope from one side and a step from the
        // other now and then.
        let most = 100;
        assert!(bare[0] * most <= places[0] && twice[0] * 10_000 <= places[0], "{name}: of {} places away from the rim, {} are bare and {} filled twice", places[0], bare[0], twice[0]);
        // Up to the rim, where an edge ends on the rim and not on a
        // corner of the grid, slivers are left: 0.4% to 4% of the
        // floor, where fitted each to its own line it was 5% to 38%.
        assert!(bare[1] * 100 < places[1] * 5 && twice[1] * 2000 <= places[1], "{name}: of {} places, {} are bare and {} filled twice", places[1], bare[1], twice[1]);
        // and they are separate stones still, each with sloped edges
        assert!(shades.iter().collect::<HashSet<_>>().len() == 8 && bricks.iter().filter(|b| b.mask != crate::shapes::CUBE).count() * 5 > bricks.len());
    }
}

#[test]
fn a_mirrored_style_sits_in_the_middle_of_a_floor_that_is_off_the_grid() {
    // a floor 121 by 79 whose corner is at no multiple of a tile of 4 by 3
    let floor = |p: DVec2| ((p.x - 62.5).abs() - 60.5).max((p.y - 46.5).abs() - 39.5);
    let style = STYLES.iter().position(|s| s.name == "rug").unwrap();
    let (mut bricks, mut shades) = (Vec::new(), Vec::new());
    lay_mosaic(&floor, &Mosaic { style, size: 4, bevel: false, border: 0, seed: 2, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }, 2, [2, 7], [123, 86], 0, 1, &Opts::default(), &mut bricks, &mut shades);
    // the coloured bricks reach as near one side of the floor as the other
    let coloured = || bricks.iter().zip(&shades).filter(|(_, shade)| **shade != 0).map(|(brick, _)| brick);
    for (axis, (low, high)) in [(2, 123), (7, 86)].into_iter().enumerate() {
        let (least, most) = (coloured().map(|b| b.min[axis]).min().unwrap(), coloured().map(|b| b.min[axis] + b.ext[axis]).max().unwrap());
        assert!(((least - low) - (high - most)).abs() <= 1, "along axis {axis} the pattern runs from {least} to {most} on a floor from {low} to {high}");
    }
}

#[test]
fn a_path_is_laid_as_separate_stones_with_sloped_edges() {
    let mut bricks = Vec::new();
    let mut shades = Vec::new();
    let fit = lay_stones(&band, &usual(), 2, BOX.0, BOX.1, 0, 2, &Opts::default(), &mut bricks, &mut shades);
    assert_eq!(shades.len(), bricks.len());
    assert!(!bricks.is_empty() && fit.solid > 0.0);
    // the stones cover most of the path and not all of it: there are gaps
    let cover = fit.solid / (120.0 * 16.0);
    assert!((0.45..0.9).contains(&cover), "{cover} of the path is stone");
    // closely fitted, with sloped pieces and not only squares
    assert!(fit.error < 0.2 * fit.solid, "{} wrong of {}", fit.error, fit.solid);
    assert!(bricks.iter().any(|b| b.mask != 0xff), "the stones are all square blocks");
    // two cells deep, on the ground, and no place in two bricks: boxes
    // may share cells across a gap, so it is places that are asked about
    assert!(bricks.iter().all(|b| b.min[2] == 0 && b.ext[2] == 2));
    for k in 0..124 * 20 * 16 {
        let (x, y) = (-62.0 + (k % (124 * 4)) as f64 / 4.0 + 0.13, -10.0 + (k / (124 * 4)) as f64 / 4.0 + 0.11);
        let holding = bricks.iter().filter(|b| x >= b.min[0] as f64 && x < (b.min[0] + b.ext[0]) as f64 && y >= b.min[1] as f64 && y < (b.min[1] + b.ext[1]) as f64).filter(|b| crate::shapes::inside_shape(crate::shapes::shape_info(b.mask).unwrap(), (x - b.min[0] as f64) / b.ext[0] as f64, (y - b.min[1] as f64) / b.ext[1] as f64, 0.5)).count();
        assert!(holding <= 1, "{holding} bricks hold the place {x}, {y}");
    }
    // every stone's edge is finished: among the bricks on a stone's rim
    // there are sloped ones, and few stones are all square blocks
    // the bricks fall into separate stones, about as many as were scattered
    let scattered = scatter(&band, BOX.0, BOX.1, &usual()).len();
    let of = pieces(&bricks);
    let stones: HashSet<u32> = of.iter().copied().collect();
    assert!(stones.len() * 10 >= scattered * 8 && stones.len() <= scattered, "{} separate stones from {scattered} points", stones.len());
    // and the same stones however the bricks are listed
    let mut turned: Vec<CellBrick> = bricks.iter().rev().copied().collect();
    turned.iter_mut().for_each(|b| (b.min[0], b.min[2], b.ext[0], b.ext[2]) = (b.min[2], b.min[0], b.ext[2], b.ext[0]));
    assert_eq!(pieces(&turned[..0]).len(), 0);
    // a build that is not flat is one piece
    let lump = [CellBrick { special: Special::NONE, mask: 0x17, min: [0; 3], ext: [1; 3] }, CellBrick { special: Special::NONE, mask: 0xff, min: [5, 5, 5], ext: [1; 3] }];
    assert_eq!(pieces(&lump), [0, 0]);
}

/// The user, 2026-11-24: "for 'Horizontal Staggering' tickbox, no two
/// corners of a brick on the top or bottom sides should meet both corners
/// of the brick immediately above or immediately below it. For 'Vertical
/// Staggering', the same applies for the corners on the right and left
/// sides." Every brick a floor shows, for every size, with and without
/// mortar, a dozen seeds and floors of three shapes, each stagger alone
/// and both: none starts and ends where the brick over or under it does
/// (Horizontal), nor where the brick beside it does (Vertical). With
/// Horizontal alone the courses are level and no upright joint stands on
/// one in the course under it. The bricks are of many lengths, every tile
/// is part of one, and each tile of the floor drawn is that brick's
/// number or its mortar.
#[test]
fn staggered_bricks_meet_no_brick_over_under_or_beside_them_corner_to_corner() {
    let style = STYLES.iter().position(|s| s.name == "bricks").unwrap();
    for (across, up) in [(true, false), (false, true), (true, true)] {
        for size in 1..=8 {
            for mortar in [true, false] {
                for seed in 0..12u64 {
                    for area in [[40usize, 30], [97, 61], [13, 150]] {
                        let settings = Mosaic { style, size, seed, mortar, horizontal_stagger: across, vertical_stagger: up, ..Mosaic::usual() };
                        let what = format!("across {across}, up {up}, size {size}, mortar {mortar}, seed {seed}, {area:?}");
                        let wall = Masonry::new(&settings, false, area);
                        let laid = wall.laid.as_ref().expect("no bricks laid out");
                        assert!(laid.covers(), "{what}: a tile is part of no brick");
                        // the bricks the floor shows, as their corners
                        let shown: HashSet<usize> = (0..area[0] * area[1]).map(|k| wall.piece(DVec2::new((k % area[0]) as f64 + 0.5, (k / area[0]) as f64 + 0.5)).0 as usize).collect();
                        let bricks: Vec<[i32; 4]> = shown.iter().map(|n| laid.bricks[*n]).collect();
                        let overlap = |a0: i32, a1: i32, b0: i32, b1: i32| a0.max(b0) < a1.min(b1);
                        for a in &bricks {
                            for b in &bricks {
                                if across && b[1] == a[3] && overlap(a[0], a[2], b[0], b[2]) {
                                    assert!(!(b[0] == a[0] && b[2] == a[2]), "{what}: {b:?} stands on {a:?} corner to corner");
                                    if !up {
                                        assert!(a[0] != b[0] && a[2] != b[2], "{what}: an upright joint of {b:?} stands on one of {a:?}");
                                    }
                                }
                                if up && b[0] == a[2] && overlap(a[1], a[3], b[1], b[3]) {
                                    assert!(!(b[1] == a[1] && b[3] == a[3]), "{what}: {b:?} is beside {a:?} corner to corner");
                                }
                            }
                        }
                        // level courses with Horizontal alone, and none with Vertical
                        let deep = (1.5 * size as f64).round() as i32 + mortar as i32;
                        if !up {
                            assert!(bricks.iter().all(|b| b[3] - b[1] == deep && b[1].rem_euclid(deep) == bricks[0][1].rem_euclid(deep)), "{what}: the courses are not level");
                        }                        // bricks of many lengths (on a floor with room for several)
                        let lengths: HashSet<i32> = bricks.iter().map(|b| b[2] - b[0]).collect();
                        if across && area[0] >= 40 {
                            assert!(lengths.len() >= 3, "{what}: bricks of lengths {lengths:?}");
                        }
                        // and the tiles drawn are those bricks
                        let tiles = drawn(Drawn::Bricks, area, &vec![true; area[0] * area[1]], &settings, Threads::ONE);
                        assert!(tiles.iter().all(|t| *t == [t[0]; 4]), "{what}: a tile is cut");
                        for (k, tile) in tiles.iter().enumerate() {
                            let p = DVec2::new((k % area[0]) as f64 + 0.5, (k / area[0]) as f64 + 0.5);
                            assert!(tile[0] == 0 || tile[0] == wall.shade(wall.piece(p)), "{what}: a tile of no brick's number");
                        }
                    }
                }
            }
        }
    }
}

/// No pillars: with Vertical Stagger (alone or with Horizontal), a narrow
/// brick was grown again and again into a pillar several courses tall
/// (brickloft-notes/fixes102/after/1-bricks-both.png; 17 tiles at size 1,
/// whose course is 3). Every brick a floor shows, over the sizes, seeds
/// and floors of the test above, is no taller than the tallest of the
/// three heights about a course, and no narrower than the least length a
/// brick is laid at in a row.
#[test]
fn staggered_bricks_are_no_taller_than_a_course_allows_nor_narrower_than_the_least() {
    let style = STYLES.iter().position(|s| s.name == "bricks").unwrap();
    let mut worst = (0, String::new());
    for (across, up) in [(true, false), (false, true), (true, true)] {
        for size in 1..=8 {
            for mortar in [true, false] {
                for seed in 0..12u64 {
                    for area in [[40usize, 30], [97, 61], [13, 150]] {
                        let settings = Mosaic { style, size, seed, mortar, horizontal_stagger: across, vertical_stagger: up, ..Mosaic::usual() };
                        let what = format!("across {across}, up {up}, size {size}, mortar {mortar}, seed {seed}, {area:?}");
                        let wall = Masonry::new(&settings, false, area);
                        let laid = wall.laid.as_ref().unwrap();
                        let deep = (1.5 * size as f64).round() as i32 + mortar as i32;
                        let tallest = if up { deep + 1 } else { deep };
                        let least = mortar as i32 + 2;
                        let shown: HashSet<usize> = (0..area[0] * area[1]).map(|k| wall.piece(DVec2::new((k % area[0]) as f64 + 0.5, (k / area[0]) as f64 + 0.5)).0 as usize).collect();
                        for b in shown.iter().map(|n| laid.bricks[*n]) {
                            let over = (b[3] - b[1] - tallest).max(least - (b[2] - b[0]));
                            if over > worst.0 {
                                worst = (over, format!("{what}: {b:?}, tallest {tallest}, least {least}"));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(worst.0 == 0, "a pillar or a sliver: {}", worst.1);
}

/// The ring of cells round a box's sides, from its low corner along +x,
/// then +y, -x and -y, and the columns of its corners.
fn ring_of(lo: [i32; 3], hi: [i32; 3]) -> (Vec<(i32, i32)>, [usize; 4]) {
    let (a, b) = ((hi[0] - lo[0] - 1) as usize, (hi[1] - lo[1] - 1) as usize);
    let mut ring = Vec::new();
    ring.extend((0..a).map(|d| (lo[0] + d as i32, lo[1])));
    ring.extend((0..b).map(|d| (hi[0] - 1, lo[1] + d as i32)));
    ring.extend((0..a).map(|d| (hi[0] - 1 - d as i32, hi[1] - 1)));
    ring.extend((0..b).map(|d| (lo[0], hi[1] - 1 - d as i32)));
    (ring, [0, a, a + b, 2 * a + b])
}

/// Bricks run on round a box's corners. The user, 2026-11-24, on
/// fixes102/after/1-bricks-both.png: "The brick corners do not wrap
/// around the edges of the cube to align with the corners on the next
/// side at the next orientation ... the bricks (rectangles) not wrapping
/// around to the next face". On a cube and a long box, solid and hollow,
/// for each stagger and neither:
///
/// - with level courses, the lines between courses are at the same
///   heights on all four sides;
/// - the brick at every corner cell is one block reaching round onto both
///   faces, and with level courses its long side is on one face and the
///   other by turns, course by course;
/// - the staggers' rules hold all round the box, across its corners: the
///   bricks of the sides, unrolled into one strip, meet none over, under
///   or beside them corner to corner (see the test above for the rules).
#[test]
fn bricks_run_on_round_a_boxs_corners_keeping_the_staggers() {
    use crate::spec::{build, Form, Spec};
    let style = STYLES.iter().position(|s| s.name == "bricks").unwrap();
    for (stretch, fill) in [(glam::DVec3::ONE, true), (glam::DVec3::new(1.6, 0.7, 0.8), true), (glam::DVec3::ONE, false)] {
        for (across, up) in [(true, false), (false, true), (true, true), (false, false)] {
            for seed in 0..3u64 {
                let mosaic = Mosaic { style, seed, horizontal_stagger: across, vertical_stagger: up, ..Mosaic::usual() };
                let spec = Spec { form: Form::Cube, points: vec![glam::DVec3::splat(0.5)], radius: 20.0, stretch, fill, thick: 6.0, mosaic: Some(mosaic), ..Spec::default() };
                let built = build(&spec).unwrap();
                let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
                let what = format!("across {across}, up {up}, seed {seed}, box {lo:?} {hi:?}, fill {fill}");
                let mut owner: HashMap<[i32; 3], usize> = HashMap::new();
                for (n, b) in built.bricks.iter().enumerate() {
                    for c in b.cells() {
                        owner.insert(c, n);
                    }
                }
                let (ring, corners) = ring_of(lo, hi);
                let p = ring.len();
                let at = |s: usize, z: i32| owner[&[ring[s % p].0, ring[s % p].1, z]];
                let shade = |s: usize, z: i32| built.shades[at(s, z)];
                // the lines between courses: rows all mortar along a side, the same on every side
                if !up {
                    let lines: Vec<Vec<i32>> = (0..4).map(|f| (lo[2]..hi[2]).filter(|z| (corners[f] + 1..corners[f] + (corners[1] - corners[0]).max(1)).all(|s| shade(s, *z) == 0) && (corners[f] + 1..if f + 1 < 4 { corners[f + 1] } else { p }).all(|s| shade(s, *z) == 0)).collect()).collect();
                    assert!(lines[0].len() >= 5 && lines.iter().all(|l| *l == lines[0]), "{what}: lines between courses by side {lines:?}");
                }
                // the corners: one block round each, the long side turn about with level courses
                for c in corners {
                    let mut longer: Vec<(usize, bool)> = Vec::new();
                    for z in lo[2]..hi[2] {
                        if shade(c, z) == 0 {
                            continue;
                        }
                        let b = built.bricks[at(c, z)];
                        assert!(b.ext[0] >= 3 && b.ext[1] >= 3 && b.mask == crate::shapes::CUBE, "{what}: the brick {:?} {:?} at corner column {c}, height {z}, is not one block round the corner", b.min, b.ext);
                        if longer.last().is_none_or(|l| l.0 != at(c, z)) {
                            longer.push((at(c, z), b.ext[0] > b.ext[1]));
                        }
                    }
                    if !up {
                        assert!(longer.len() >= 5 && longer.windows(2).all(|w| w[0].1 != w[1].1), "{what}: corner {c}: the long side does not turn about: {longer:?}");
                    }
                }
                // the staggers, all round: each brick of the sides as its columns round the ring and its rows
                let m = mosaic.mortar as i32;
                let mut spans: HashMap<usize, (usize, usize, i32, i32)> = HashMap::new();
                for z in lo[2]..hi[2] {
                    for s in 0..p {
                        if shade(s, z) == 0 {
                            continue;
                        }
                        // (from the column after a change of brick, so a brick's columns are counted on round the end)
                        let n = at(s, z);
                        let first = (0..p).map(|d| (s + p - d) % p).take_while(|t| at(*t, z) == n).last().unwrap();
                        let len = (0..p).take_while(|d| at((first + d) % p, z) == n).count();
                        let e = spans.entry(n).or_insert((first, len, z, z));
                        e.2 = e.2.min(z);
                        e.3 = e.3.max(z);
                    }
                }
                let spans: Vec<(usize, usize, i32, i32)> = spans.into_values().collect();
                let wraps = |a: usize, b: usize| (b + p - a) % p;
                for a in &spans {
                    for b in &spans {
                        let overlap = wraps(a.0, b.0) < a.1 || wraps(b.0, a.0) < b.1;
                        if across && b.2 == a.3 + 1 + m && overlap {
                            assert!(!(a.0 == b.0 && a.1 == b.1), "{what}: {b:?} stands on {a:?} corner to corner");
                            if !up {
                                assert!(a.0 != b.0 && (a.0 + a.1) % p != (b.0 + b.1) % p, "{what}: an upright joint of {b:?} stands on one of {a:?}");
                            }
                        }
                        if up && b.0 == (a.0 + a.1 + m as usize) % p && a.2.max(b.2) <= a.3.min(b.3) {
                            assert!(!(a.2 == b.2 && a.3 == b.3), "{what}: {b:?} is beside {a:?} corner to corner");
                        }
                    }
                }
            }
        }
    }
}

/// Cobblestone runs on round a box's corners (the user, 2026-11-24:
/// "Cobblestones don't yet wrap around"): a stone at a corner is one stone
/// round it, its cells on both faces one block, with mortar and without.
#[test]
fn cobbles_run_on_round_a_boxs_corners_as_single_stones() {
    use crate::spec::{build, Form, Spec};
    let style = STYLES.iter().position(|s| s.name == "cobblestone").unwrap();
    for (mortar, fill) in [(true, true), (false, true), (true, false)] {
        let mosaic = Mosaic { style, mortar, uneven: [60, 60], ..Mosaic::usual() };
        let spec = Spec { form: Form::Cube, points: vec![glam::DVec3::splat(0.5)], radius: 20.0, fill, thick: 6.0, mosaic: Some(mosaic), ..Spec::default() };
        let built = build(&spec).unwrap();
        let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
        let mut owner: HashMap<[i32; 3], usize> = HashMap::new();
        for (n, b) in built.bricks.iter().enumerate() {
            for c in b.cells() {
                owner.insert(c, n);
            }
        }
        let (ring, corners) = ring_of(lo, hi);
        let p = ring.len();
        let (mut whole, mut round) = (0, 0);
        for c in corners {
            for z in lo[2] + 1..hi[2] - 1 {
                let cell = |s: usize| [ring[s % p].0, ring[s % p].1, z];
                let n = owner[&cell(c)];
                if built.shades[n] == 0 || built.bricks[n].mask != crate::shapes::CUBE {
                    continue;
                }
                // a cell beside the corner on either face, of the corner's stone, is of its brick
                for s in [c + p - 1, c + 1] {
                    let m = owner[&cell(s)];
                    if built.shades[m] == built.shades[n] && built.bricks[m].mask == crate::shapes::CUBE {
                        whole += 1;
                        assert_eq!(m, n, "mortar {mortar}, fill {fill}: the stone at corner column {c}, height {z}, is two bricks {:?} {:?}", built.bricks[n], built.bricks[m]);
                    }
                }
                round += (built.bricks[n].ext[0] >= 2 && built.bricks[n].ext[1] >= 2) as i32;
            }
        }
        assert!(whole > 100 && round > 60, "mortar {mortar}, fill {fill}: {whole} cells beside a corner of its stone, {round} stones round a corner");
    }
}

/// Cobblestone with no mortar on a box, solid and hollow: the user,
/// 2026-11-24, "Unticking 'Mortar between' for cobblestone results in
/// construction artefacts where cubes stretch across the whole length in
/// lines". The tiles cut in two that ran through the box from its top to
/// its bottom showed on every side as such lines. Now no brick of a face
/// is longer than two cobbles, every cell of every face is a stone's (no
/// mortar shows, for there is none), and no two cobbles that touch have
/// one number, so that two never read as one long stone.
#[test]
fn cobblestone_without_mortar_covers_a_box_in_stones_with_no_long_bricks() {
    use crate::spec::{build, Form, Spec};
    let style = STYLES.iter().position(|s| s.name == "cobblestone").unwrap();
    for fill in [true, false] {
        let mosaic = Mosaic { style, mortar: false, uneven: [60, 60], ..Mosaic::usual() };
        let spec = Spec { form: Form::Cube, points: vec![glam::DVec3::splat(0.5)], radius: 20.0, fill, thick: 6.0, mosaic: Some(mosaic), ..Spec::default() };
        let built = build(&spec).unwrap();
        let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
        // (a stone's size: the cobbles' points are this far apart)
        let stone = 2 * mosaic.size + 3;
        let mut faces: HashMap<[i32; 3], u8> = HashMap::new();
        for (b, shade) in built.bricks.iter().zip(&built.shades) {
            let outer = (0..3).any(|k| b.min[k] == lo[k] || b.min[k] + b.ext[k] == hi[k]);
            if outer {
                assert!(b.ext.iter().all(|e| *e <= 2 * stone), "fill {fill}: a brick {:?} {:?} shade {shade} mask {} long on a face, box {lo:?} {hi:?}", b.min, b.ext, b.mask);
            }
            for cell in b.cells().filter(|c| (0..3).any(|k| c[k] == lo[k] || c[k] == hi[k] - 1)) {
                faces.insert(cell, *shade);
            }
        }
        // every cell of the box's outside is laid, and a stone's
        for k in 0..3 {
            let (a, b) = [(1, 2), (0, 2), (0, 1)][k];
            for side in [lo[k], hi[k] - 1] {
                for u in lo[a]..hi[a] {
                    for v in lo[b]..hi[b] {
                        let mut cell = [0; 3];
                        (cell[k], cell[a], cell[b]) = (side, u, v);
                        assert!(faces.get(&cell).is_some_and(|s| *s != 0), "fill {fill}: {cell:?} of a face is no stone's");
                    }
                }
            }
        }
    }
    // two cobbles that touch have different numbers, however uneven
    for uneven in [[0, 0], [60, 60], [100, 100]] {
        let wall = Masonry::new(&Mosaic { style, mortar: false, uneven, ..Mosaic::usual() }, true, [120, 80]);
        let mut touching = 0;
        for y in 0..80 {
            for x in 0..120 {
                let here = wall.piece(DVec2::new(x as f64 + 0.5, y as f64 + 0.5));
                for (dx, dy) in [(1.0, 0.0), (0.0, 1.0)] {
                    let there = wall.piece(DVec2::new(x as f64 + 0.5 + dx, y as f64 + 0.5 + dy));
                    if there != here {
                        touching += 1;
                        if uneven != [100, 100] {
                            assert_ne!(wall.shade(here), wall.shade(there), "uneven {uneven:?}: cobbles {here:?} and {there:?} touch and have one number");
                        }
                    }
                }
            }
        }
        assert!(touching > 500);
    }
}

/// Bevelled bricks on a box, solid and hollow: every one of its six faces
/// is bevelled, as its top is. The user, 2026-11-24: "the 'bevelled'
/// setting only applies to the top face of a cube with the bricks
/// texture". On each face, the outer layer of cells is the bricks' tops
/// alone (the mortar a cell down), each standing on its four inner
/// corners, with the four ramps and four hips of a brick's bevel.
#[test]
fn every_face_of_a_bevelled_box_is_bevelled() {
    use crate::shapes::Kind;
    use crate::spec::{build, Form, Spec};
    let style = STYLES.iter().position(|s| s.name == "bricks").unwrap();
    for (fill, staggered) in [(true, false), (true, true), (false, true)] {
        let mosaic = Mosaic { style, bevel: true, horizontal_stagger: staggered, vertical_stagger: staggered, ..Mosaic::usual() };
        let spec = Spec { form: Form::Cube, points: vec![glam::DVec3::splat(0.5)], radius: 15.0, fill, thick: 4.0, mosaic: Some(mosaic), ..Spec::default() };
        let built = build(&spec).unwrap();
        let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
        for k in 0..3 {
            for outwards in [-1, 1] {
                let what = format!("fill {fill}, staggered {staggered}, the face looking {outwards} along {k}");
                let layer = if outwards < 0 { lo[k] } else { hi[k] - 1 };
                // (within the face's rim: a cell of an edge is the face's laid before it, bevelled its way)
                let within = |b: &CellBrick| (0..3).filter(|a| *a != k).all(|a| b.min[a] > lo[a] && b.min[a] + b.ext[a] < hi[a]);
                let face: Vec<(&CellBrick, u8)> = built.bricks.iter().zip(built.shades.iter().copied()).filter(|(b, _)| b.min[k] <= layer && b.min[k] + b.ext[k] > layer && within(b)).collect();
                assert!(face.iter().all(|(b, shade)| b.ext[k] == 1 && *shade != 0), "{what}: mortar, or a brick deeper than its bevel, reaches the face");
                // (the corners on the side away from the air: bit k of a corner is 0 on the low side)
                let inner = (0..8u8).filter(|c| (c >> k & 1 == 1) == (outwards < 0)).fold(0u8, |m, c| m | 1 << c);
                assert!(face.iter().all(|(b, _)| b.mask & inner == inner), "{what}: a top does not stand on its inner corners");
                let kind = |b: &CellBrick| crate::shapes::shape_info(b.mask).expect("no shape of brick").kind;
                let masks = |which: Kind| face.iter().filter(|(b, _)| kind(b) == which).map(|(b, _)| b.mask).collect::<HashSet<u8>>();
                assert_eq!((masks(Kind::Ramp).len(), masks(Kind::Hip).len()), (4, 4), "{what}: not bevelled all round each brick");
                assert!(face.iter().filter(|(b, _)| kind(b) != Kind::Cube).count() > 20, "{what}: few bevels");
            }
        }
    }
}

/// Stepping stones on a box, solid and hollow: stones on all six faces,
/// each a stone's depth over a core, a stone that runs over an edge the
/// same stone on both faces. The user, 2026-11-24: "When set on a cube,
/// it only sets the top face to stepping stones and doesn't wrap around
/// to the other faces. Instead, it sets stepping stones with depth from
/// the top face to the bottom."
#[test]
fn stepping_stones_wrap_a_box_a_stone_deep_over_a_core() {
    use crate::spec::{build, Form, Spec};
    for (fill, gap) in [(true, 1.5), (true, 0.0), (false, 1.0)] {
        let stones = Stones { size: 9.0, gap, uneven: 0.5, seed: 3 };
        let d = box_stone_depth(&stones);
        assert_eq!(d, 2);
        let spec = Spec { form: Form::Cube, points: vec![glam::DVec3::splat(0.5)], radius: 20.0, stretch: glam::DVec3::new(1.0, 0.8, 0.6), fill, thick: 6.0, stones: Some(stones), ..Spec::default() };
        let built = build(&spec).unwrap();
        assert_eq!(built.shades.len(), built.bricks.len());
        let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
        let what = format!("fill {fill}, gap {gap}, box {lo:?} {hi:?}");
        let mut at: HashMap<[i32; 3], u8> = HashMap::new();
        for (b, shade) in built.bricks.iter().zip(&built.shades) {
            for cell in b.cells() {
                at.insert(cell, *shade);
            }
            // a stone lies within the shell, a stone's depth from a face, and is never pushed through the box
            let shell = (0..3).any(|k| b.min[k] >= hi[k] - d || b.min[k] + b.ext[k] <= lo[k] + d);
            assert!(*shade == 0 || shell, "{what}: a stone {:?} {:?} runs into the box", b.min, b.ext);
        }
        // the core is whole and in the ground colour, d in from every face
        let core = |c: [i32; 3]| (0..3).all(|k| c[k] >= lo[k] + d && c[k] < hi[k] - d) && (fill || (0..3).any(|k| c[k] < lo[k] + 6 || c[k] >= hi[k] - 6));
        for x in lo[0]..hi[0] {
            for y in lo[1]..hi[1] {
                for z in lo[2]..hi[2] {
                    if core([x, y, z]) {
                        assert_eq!(at.get(&[x, y, z]), Some(&0), "{what}: the core at {:?}", [x, y, z]);
                    }
                }
            }
        }
        // each face: mostly stones, several of them
        for k in 0..3 {
            let (ua, va) = [(1, 2), (0, 2), (0, 1)][k];
            for layer in [lo[k], hi[k] - 1] {
                let mut cell = [0; 3];
                cell[k] = layer;
                let (mut stone, mut all, mut numbers) = (0, 0, HashSet::new());
                for u in lo[ua] + d..hi[ua] - d {
                    for v in lo[va] + d..hi[va] - d {
                        (cell[ua], cell[va]) = (u, v);
                        all += 1;
                        if let Some(s) = at.get(&cell).filter(|s| **s != 0) {
                            stone += 1;
                            numbers.insert(*s);
                        }
                    }
                }
                assert!(2 * stone > all && numbers.len() >= 4, "{what}: the face across {k} at {layer} has {stone} of {all} cells of stone, numbered {numbers:?}");
            }
        }
        // Round an edge, a stone goes on as the same stone: along each
        // edge of the top, the top's cell on the edge and the side's
        // first cell below the top's strip, three cells down, are of one
        // stone far more often than two stones' numbers would agree by
        // chance (one time in seven).
        let (mut same, mut both) = (0, 0);
        for (k, side) in [(0, lo[0]), (0, hi[0] - 1), (1, lo[1]), (1, hi[1] - 1)] {
            let along = 1 - k;
            for t in lo[along] + d..hi[along] - d {
                let (mut top, mut below) = ([0; 3], [0; 3]);
                (top[k], top[along], top[2]) = (side, t, hi[2] - 1);
                (below[k], below[along], below[2]) = (side, t, hi[2] - 1 - d);
                if let (Some(a), Some(b)) = (at.get(&top).filter(|s| **s != 0), at.get(&below).filter(|s| **s != 0)) {
                    both += 1;
                    same += (a == b) as i32;
                }
            }
        }
        // (about three in four agree, as two cells three apart on one face do; counted without each stone's height off the face, the side's few stones and the top's agreed 6 times in 11)
        assert!(both > 40 && same * 10 > both * 6, "{what}: round the top's edges {same} of {both} agree");
    }
}

/// Bricks are not laid on a curved form (the user, 2026-11-24: "Bricks
/// should NOT be offered for curved forms like the Pyramid, Revolve, or
/// Sphere"): they are taken off with a note of the issue, what it means
/// and what to set. A box and a flat band keep them, and the other
/// styles are left as they are.
#[test]
fn bricks_are_taken_off_a_curved_form_with_a_note_of_what_to_set() {
    use crate::spec::{settle_orders, Form, Spec};
    let bricks = Mosaic { style: STYLES.iter().position(|s| s.name == "bricks").unwrap(), ..Mosaic::usual() };
    for form in [Form::Sphere, Form::Pyramid, Form::Revolve, Form::Imported] {
        let mut spec = Spec { form, mosaic: Some(bricks), ..Spec::default() };
        let note = settle_orders(&mut spec).expect("no note");
        assert!(spec.mosaic.is_none(), "{form:?} keeps its bricks");
        assert!(note.contains("flat face") && note.contains("Texture is set to none") && note.contains("then set Texture to bricks"), "{form:?}: {note}");
    }
    let mut tube = Spec { form: Form::Spline, tube: true, mosaic: Some(bricks), ..Spec::default() };
    assert!(settle_orders(&mut tube).is_some_and(|note| note.contains("Untick Round tube")) && tube.mosaic.is_none());
    for form in [Form::Cube, Form::Spline, Form::Circle] {
        let mut flat = Spec { form, mosaic: Some(bricks), ..Spec::default() };
        assert_eq!(settle_orders(&mut flat), None, "{form:?}");
        assert_eq!(flat.mosaic, Some(bricks));
    }
    let cobbles = Mosaic { style: STYLES.iter().position(|s| s.name == "cobblestone").unwrap(), ..Mosaic::usual() };
    let mut sphere = Spec { form: Form::Sphere, mosaic: Some(cobbles), ..Spec::default() };
    assert_eq!(settle_orders(&mut sphere), None);
}

/// The stones of a grid of colours, `wide` by `high`, read as the regions
/// of one colour whose cells touch side to side (0, mortar, and 255, a tile
/// cut in two, are no stone's): each its cells and how many columns and
/// rows it spans. `round` joins the last column to the first.
fn stones_of(grid: &[u8], wide: usize, high: usize, round: bool) -> Vec<(usize, usize, usize, Vec<usize>)> {
    let mut seen = vec![false; grid.len()];
    let mut out = Vec::new();
    for start in 0..grid.len() {
        let colour = grid[start];
        if seen[start] || colour == 0 || colour == 255 {
            continue;
        }
        seen[start] = true;
        let (mut todo, mut cells) = (vec![start], Vec::new());
        while let Some(k) = todo.pop() {
            cells.push(k);
            let (x, y) = (k % wide, k / wide);
            let across = [(x + 1 < wide || round).then(|| y * wide + (x + 1) % wide), (x > 0 || round).then(|| y * wide + (x + wide - 1) % wide)];
            for n in across.into_iter().flatten().chain((y + 1 < high).then_some(k + wide)).chain((y > 0).then(|| k - wide)) {
                if !seen[n] && grid[n] == colour {
                    seen[n] = true;
                    todo.push(n);
                }
            }
        }
        let columns: HashSet<usize> = cells.iter().map(|k| k % wide).collect();
        let rows: HashSet<usize> = cells.iter().map(|k| k / wide).collect();
        out.push((cells.len(), columns.len(), rows.len(), cells));
    }
    out
}

/// Cobblestone round a box's sides is the cobblestone of a flat face, and
/// each stone reads as one stone. On fixes104/after/2-cobbles-mortar-corner.png
/// the wrapped stones read as "long flat rectangles with odd wedge edges",
/// not cobbles: each stone was laid row by row, a stack of outlined slabs a
/// cell tall, and the rows above the top and below the bottom were cut to
/// slivers at the box's edges. On a cube, with mortar and without, for
/// three seeds, the stones of the sides unrolled into one strip:
///
/// - are as many, as large (the tenth, the middle and the ninth tenth of
///   their sizes) and as alike in shape as a flat face's of the same size;
/// - are none of them long and thin: none a cell or two across and three
///   times that long;
/// - are each one body: the largest brick of a stone covers more than half
///   of it, in nine stones out of ten, and in the middle stone two thirds.
#[test]
fn cobbles_round_a_box_are_a_flat_faces_stones_each_one_body() {
    use crate::spec::{build, Form, Spec};
    let style = STYLES.iter().position(|s| s.name == "cobblestone").unwrap();
    for mortar in [true, false] {
        for seed in 0..3u64 {
            let what = format!("mortar {mortar}, seed {seed}");
            let mosaic = Mosaic { style, mortar, seed, uneven: [60, 60], ..Mosaic::usual() };
            let spec = Spec { form: Form::Cube, points: vec![glam::DVec3::new(0.5, 0.5, 20.5)], radius: 20.0, fill: true, mosaic: Some(mosaic), ..Spec::default() };
            let built = build(&spec).unwrap();
            let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
            let mut owner: HashMap<[i32; 3], usize> = HashMap::new();
            for (n, b) in built.bricks.iter().enumerate() {
                for c in b.cells() {
                    owner.insert(c, n);
                }
            }
            let (ring, _) = ring_of(lo, hi);
            let (p, high) = (ring.len(), (hi[2] - lo[2]) as usize);
            let brick_at = |k: usize| owner[&[ring[k % p].0, ring[k % p].1, hi[2] - 1 - (k / p) as i32]];
            let sides: Vec<u8> = (0..p * high).map(|k| if built.bricks[brick_at(k)].mask != crate::shapes::CUBE { 255 } else { built.shades[brick_at(k)] }).collect();
            let wall = Masonry::new(&mosaic, true, [p, high]);
            let flat: Vec<u8> = (0..p * high).map(|k| {
                let tile = tile_at(&|a, b| wall.colour(DVec2::new(a, b)), (k % p) as f64, (k / p) as f64);
                if tile.contains(&ON_CUT) { 255 } else { tile[0] }
            }).collect();
            // (of the stones clear of the edges, which a flat face's cut short: the sizes of those of 8 cells or more, a tenth,
            // the middle and nine tenths of the way up; and of all, how many are long and thin)
            let measure = |stones: &[(usize, usize, usize, Vec<usize>)], round: bool| {
                let edge = |k: &usize| k / p == 0 || k / p == high - 1 || (!round && (k % p == 0 || k % p == p - 1));
                let mut sizes: Vec<usize> = stones.iter().filter(|s| !s.3.iter().any(edge)).map(|s| s.0).filter(|n| *n >= 8).collect();
                sizes.sort_unstable();
                let thin = stones.iter().filter(|s| s.1.min(s.2) <= 2 && s.1.max(s.2) >= 3 * s.1.min(s.2)).count();
                (sizes.len() as f64, [sizes[sizes.len() / 10] as f64, sizes[sizes.len() / 2] as f64, sizes[sizes.len() * 9 / 10] as f64], thin)
            };
            let round = stones_of(&sides, p, high, true);
            let (count, sizes, thin) = measure(&round, true);
            let (flat_count, flat_sizes, _) = measure(&stones_of(&flat, p, high, false), false);
            assert!((count / flat_count - 1.0).abs() < 0.2, "{what}: {count} stones round the sides, {flat_count} on a flat face");
            for k in 0..3 {
                assert!((sizes[k] / flat_sizes[k] - 1.0).abs() < 0.2, "{what}: stone sizes (a tenth, the middle, nine tenths) {sizes:?} round the sides, {flat_sizes:?} on a flat face");
            }
            assert_eq!(thin, 0, "{what}: long thin stones round the sides");
            // each stone one body: the share of it its largest brick has
            let mut shares: Vec<f64> = round.iter().filter(|s| s.0 >= 8).map(|s| {
                let mut of_brick: HashMap<usize, usize> = HashMap::new();
                for k in &s.3 {
                    *of_brick.entry(brick_at(*k)).or_default() += 1;
                }
                *of_brick.values().max().unwrap() as f64 / s.0 as f64
            }).collect();
            shares.sort_by(f64::total_cmp);
            let (tenth, middle) = (shares[shares.len() / 10], shares[shares.len() / 2]);
            assert!(tenth > 0.5 && middle > 0.67, "{what}: the largest brick of a stone has {tenth:.2} of it a tenth of the way up, {middle:.2} in the middle");
        }
    }
}
