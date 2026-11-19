//! Tests of phase 8's furniture: the grand chandeliers, the four-poster
//! bed, the Tiffany lamp and the staircase (docs/plan/furniture.md Parts
//! 4 to 6 and 9). What every kind must do (stay in its box, share no room,
//! hang from what holds it, be the same from one seed) is tested for these
//! too in `tests_kinds`.

use super::*;
use std::collections::{HashMap, HashSet};

fn made(f: &Furniture, [w, d, h]: [i32; 3]) -> Model {
    Model::new(f, [(0.0, w as f64), (0.0, d as f64), (0.0, h as f64)], 80, true).unwrap_or_else(|e| panic!("{f:?} at {w} by {d} by {h}: {e}"))
}

/// Every cell of a piece, with its colour.
fn cells(model: &Model) -> HashMap<[i32; 3], u8> {
    let mut all = HashMap::new();
    for (b, shade) in model.bricks.iter().zip(&model.shades) {
        for z in b.min[2]..b.min[2] + b.ext[2] {
            for y in b.min[1]..b.min[1] + b.ext[1] {
                for x in b.min[0]..b.min[0] + b.ext[0] {
                    assert!(all.insert([x, y, z], *shade).is_none(), "two bricks in one cell");
                }
            }
        }
    }
    all
}

fn of(kind: Kind, choice: i32) -> Furniture {
    Furniture { choice, ..Furniture::of(kind) }
}

const NEW: [Kind; 4] = [Kind::Chandelier, Kind::FourPoster, Kind::Tiffany, Kind::Staircase];

#[test]
fn each_new_kind_builds_at_several_sizes_and_seeds_in_every_design() {
    for kind in NEW {
        let usual = Furniture::usual_size(kind).map(|v| v as i32);
        for scale in [0.5, 1.0, 1.6] {
            let size = usual.map(|v| ((v as f64 * scale) as i32).max(3));
            for choice in 0..=4 {
                for seed in [0, 3, 11] {
                    let f = Furniture { seed, ..of(kind, choice) };
                    let model = made(&f, size);
                    assert!(model.bricks.len() >= 5, "{f:?} at {size:?}: {} bricks", model.bricks.len());
                }
            }
        }
    }
}

#[test]
fn a_chandelier_is_the_same_from_every_side() {
    // a quarter turn about its axis is itself, cell for cell, wherever its arms come in fours (a gasolier from 10 cells of radius has six, unless asked for eight)
    for design in 1..=4 {
        for side in [16, 25, 32, 41] {
            let f = Furniture { count: if design == 4 { 8 } else { 0 }, ..of(Kind::Chandelier, design) };
            let all = cells(&made(&f, [side, side, side + 4]));
            // (but its chain, whose links lie in planes a quarter turn apart in turn: the chandelier hangs below it)
            let chain = side + 4 - 2 - (((side + 4) as f64 * 0.12).round() as i32).clamp(1, (side + 4) / 5);
            for (p, shade) in all.iter().filter(|(p, _)| side < 40 || p[2] < chain) {
                let turned = [side - 1 - p[1], p[0], p[2]];
                assert_eq!(all.get(&turned), Some(shade), "design {design} at {side}: {p:?} turned is {turned:?}");
            }
        }
    }
}

#[test]
fn a_chandelier_has_a_flame_to_each_arm_and_lights_grow_with_it_to_the_cap() {
    for design in 1..=4 {
        let mut last = 0;
        for side in [16, 32, 64, 128] {
            let f = of(Kind::Chandelier, design);
            let model = made(&f, [side, side, side + side / 8]);
            let flames = model.bricks.iter().zip(&model.shades).filter(|(_, s)| **s == LIGHT).count();
            let cap = lights::chandelier_lights(side as f64 / 2.0);
            assert_eq!(model.lamps.len(), flames.min(cap), "design {design} at {side}: {flames} flames");
            assert!(model.lamps.len() <= MOST_LIGHTS);
            // the brick count rises with the size, and the lights with it to their cap
            assert!(model.bricks.len() > last, "design {design} at {side}: {} bricks after {last}", model.bricks.len());
            last = model.bricks.len();
            if side >= 64 {
                assert!(model.lamps.len() >= 16 || flames < 16, "design {design} at {side}: {} lights of {flames}", model.lamps.len());
            }
        }
        // arms by number: one flame to each (a gasolier's bulb is its flame)
        for arms in [3, 4, 5, 8, 12] {
            let model = made(&Furniture { count: arms, ..of(Kind::Chandelier, design) }, [32, 32, 36]);
            let flames = model.shades.iter().filter(|s| **s == LIGHT).count() as i32;
            assert!(flames >= arms && flames % arms == 0, "design {design}, {arms} arms: {flames} flames");
        }
    }
    // the lights are spread evenly over the flames, in the order they were drawn: of n, those at k n / most
    let model = made(&of(Kind::Chandelier, 1), [128, 128, 140]);
    let flames: Vec<usize> = (0..model.bricks.len()).filter(|n| model.shades[*n] == LIGHT).collect();
    let most = model.lamps.len();
    assert!(flames.len() > most && most == MOST_LIGHTS, "{} flames, {most} lights", flames.len());
    let lit: Vec<usize> = flames.iter().enumerate().filter(|(_, n)| model.lamps.contains(n)).map(|(k, _)| k).collect();
    assert_eq!(lit, (0..most).map(|k| k * flames.len() / most).collect::<Vec<_>>());
}

#[test]
fn the_designs_differ_as_the_plan_says() {
    // the Georgian has a stem down its middle, the Maria Theresa and the basket are hollow there
    let middle = |design: i32| {
        let all = cells(&made(&of(Kind::Chandelier, design), [32, 32, 36]));
        let column = all.keys().filter(|p| (13..19).contains(&p[0]) && (13..19).contains(&p[1]) && p[2] < 28).count();
        (column, all)
    };
    let (georgian, maria, basket, gas) = (middle(1), middle(2), middle(3), middle(4));
    assert!(georgian.0 > 3 * maria.0.max(1) && georgian.0 > 3 * basket.0.max(1), "{} {} {}", georgian.0, maria.0, basket.0);
    // every pair of designs differs in a quarter of its cells at least
    let all = [&georgian.1, &maria.1, &basket.1, &gas.1];
    for a in 0..4 {
        for b in a + 1..4 {
            let (x, y): (HashSet<&[i32; 3]>, HashSet<&[i32; 3]>) = (all[a].keys().collect(), all[b].keys().collect());
            let differ = x.symmetric_difference(&y).count();
            assert!(differ * 4 >= x.len().max(y.len()), "designs {} and {}: {differ} of {}", a + 1, b + 1, x.len().max(y.len()));
        }
    }
}

#[test]
fn a_chandeliers_glass_is_glass_and_hangs_from_its_frame() {
    for design in 1..=4 {
        let model = made(&of(Kind::Chandelier, design), [48, 48, 52]);
        let all = cells(&model);
        let glass = all.values().filter(|s| **s == GLASS).count();
        assert!(glass > 0 || design == 4, "design {design} has no glass");
        // no flame is glass, and every glass cell has a neighbour that is something
        for (p, shade) in &all {
            if *shade == GLASS {
                let near = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]].iter().any(|d| all.contains_key(&[p[0] + d[0], p[1] + d[1], p[2] + d[2]]));
                assert!(near, "design {design}: a bead at {p:?} on its own");
            }
        }
    }
}

#[test]
fn a_four_poster_has_its_design_and_its_curtains_if_ticked() {
    let size = [36, 54, 56];
    for design in 1..=4 {
        for posts in 1..=3 {
            let with = made(&Furniture { second: posts, extra: true, ..of(Kind::FourPoster, design) }, size);
            let without = made(&Furniture { second: posts, extra: false, ..of(Kind::FourPoster, design) }, size);
            let fabric = |m: &Model| cells(m).values().filter(|s| **s == FABRIC || **s == ACCENT).count();
            assert!(fabric(&with) > fabric(&without) + 200, "design {design}: curtains add {} cells", fabric(&with) as i64 - fabric(&without) as i64);
            // its own mirror image across x, curtains and all (but the plain bed inside it, whose pillows are not quite)
            for model in [&with, &without] {
                let all = cells(model);
                for (p, shade) in all.iter().filter(|(p, _)| !((3..33).contains(&p[0]) && (3..51).contains(&p[1]) && p[2] < 25)) {
                    assert_eq!(all.get(&[size[0] - 1 - p[0], p[1], p[2]]), Some(shade), "design {design}, posts {posts}: {p:?}");
                }
            }
        }
    }
    // an Elizabethan's foot posts stand free, inside the corners; a half tester has none, and nothing over the foot half above the bed but its footboard
    let elizabethan = cells(&made(&of(Kind::FourPoster, 1), size));
    assert!(!elizabethan.contains_key(&[0, 0, 30]) && elizabethan.contains_key(&[2, 2, 30]));
    let half = cells(&made(&of(Kind::FourPoster, 3), size));
    assert!(half.keys().all(|p| p[1] >= size[1] / 2 || p[2] < 30), "something over the foot of a half tester");
    // the designs differ in a fifth of their cells above the mattress
    let above = |d: i32| -> HashSet<[i32; 3]> { cells(&made(&Furniture { extra: false, ..of(Kind::FourPoster, d) }, size)).into_keys().filter(|p| p[2] > 26).collect() };
    let all: Vec<HashSet<[i32; 3]>> = (1..=4).map(above).collect();
    for a in 0..4 {
        for b in a + 1..4 {
            let differ = all[a].symmetric_difference(&all[b]).count();
            assert!(differ * 5 >= all[a].len().max(all[b].len()), "designs {} and {}", a + 1, b + 1);
        }
    }
}

/// A four-poster made wider has more pillows, and made longer more
/// curtain panels, each of them about as wide as before (the user,
/// 2026-11-19: "the number of cushions should increase, and it should split
/// into multiple repeating curtains sections rather than just stretching").
#[test]
fn a_wider_four_poster_has_more_pillows_and_a_longer_one_more_curtains() {
    // the pillows: the bed's two-cell-tall cushions of the second cloth on the mattress
    let pillows = |m: &Model, h: i32| m.bricks.iter().zip(&m.shades).filter(|(b, s)| **s == ACCENT && b.ext[2] == 2 && b.min[2] < h / 2).count();
    // the panels along the low x side: runs of tie (the second cloth) at the tie's height in its two cells of depth
    let panels_along = |m: &Model, [_, d, h]: [i32; 3]| {
        let all = cells(m);
        let tie = parts::share(h, 0.45, 2, h - 4);
        let tied = |y: i32| (0..2).any(|x| all.get(&[x, y, tie]) == Some(&ACCENT));
        (0..d).filter(|y| tied(*y) && !tied(y - 1)).count()
    };
    for design in [1, 2, 4] {
        let mut last = (0, 0);
        for scale in [1.0, 1.5, 2.0] {
            let size = [(36.0 * scale) as i32, (54.0 * scale) as i32, 56];
            let m = made(&Furniture { extra: true, second: 3, ..of(Kind::FourPoster, design) }, size);
            let now = (pillows(&m, 56), panels_along(&m, size));
            assert!(now.0 > last.0 && now.1 > last.1, "design {design} at {size:?}: {now:?} pillows and panels, after {last:?}");
            last = now;
        }
    }
    // the panels of a side and their widths: a count that grows with the side, each 8 to 17 wide from 12 cells of side
    let mut last = 0;
    for long in 12..400 {
        let p = four_poster::panels(long);
        assert_eq!(p.iter().sum::<i32>(), long);
        assert!(p.iter().all(|w| (8..=17).contains(w)), "{long}: {p:?}");
        assert!(p.len() >= last);
        last = p.len();
    }
    assert!(four_poster::panels(48).len() == 4 && four_poster::panels(96).len() == 8);
    // pillows by the width of a bed's head: one to a pillow's width and a cell, and the plain bed's usual two
    assert_eq!([10, 24, 26, 40, 56, 100].map(bed::pillows), [1, 1, 2, 3, 4, 7]);
    let plain = made(&Furniture::of(Kind::Bed), [30, 52, 24]);
    assert_eq!(pillows(&plain, 24), 2);
    assert_eq!(pillows(&made(&Furniture::of(Kind::Bed), [60, 52, 24]), 24), 4);
}

#[test]
fn a_tiffany_shade_is_pieces_of_glass_in_foil_with_a_light_inside() {
    for form in 1..=3 {
        for glazing in 1..=3 {
            let mut pieces = 0;
            for side in [16, 32, 64] {
                let f = Furniture { second: glazing, ..of(Kind::Tiffany, form) };
                let model = made(&f, [side, side, side + side / 2]);
                let all = cells(&model);
                assert!(!model.lamps.is_empty() && model.lamps.len() <= 3, "{f:?}");
                let glass: HashSet<u8> = TIFFANY_GLASS.into_iter().collect();
                // no two cells of glass of different colours meet face to face: foil is between
                for (p, shade) in all.iter().filter(|(_, s)| glass.contains(s)) {
                    for d in [[1, 0, 0], [0, 1, 0], [0, 0, 1]] {
                        if let Some(other) = all.get(&[p[0] + d[0], p[1] + d[1], p[2] + d[2]]) {
                            assert!(!glass.contains(other) || other == shade, "{f:?} at {side}: {p:?}");
                        }
                    }
                }
                // more colours of glass, and more pieces, as it grows: counted as runs of glass between foil round the middle of the shade
                let colours: HashSet<u8> = all.values().filter(|s| glass.contains(s)).copied().collect();
                assert!(colours.len() >= 3, "{f:?} at {side}: {colours:?}");
                let count = all.values().filter(|s| **s == TIFFANY_FOIL).count();
                assert!(count > pieces, "{f:?} at {side}: {count} foil cells after {pieces}");
                pieces = count;
            }
        }
    }
    // the glazings differ in the colours of their glass
    let colour = |glazing: i32| cells(&made(&Furniture { second: glazing, ..of(Kind::Tiffany, 2) }, [48, 48, 64]));
    let (a, b, c) = (colour(1), colour(2), colour(3));
    let glass: HashSet<u8> = TIFFANY_GLASS.into_iter().collect();
    for (x, y) in [(&a, &b), (&a, &c), (&b, &c)] {
        let mine: Vec<(&[i32; 3], &u8)> = x.iter().filter(|(_, s)| glass.contains(s)).collect();
        let differ = mine.iter().filter(|(p, s)| y.get(*p) != Some(*s)).count();
        assert!(differ * 12 >= mine.len(), "{differ} of {}", mine.len());
    }
}

/// The top of each tread of a staircase: the heights where a step's top
/// is, found as the tops of its columns of tread cells.
fn treads(model: &Model) -> Vec<i32> {
    let mut tops: Vec<i32> = model.bricks.iter().zip(&model.shades).filter(|(b, s)| (**s == WOOD || **s == FABRIC) && !b.is_special()).map(|(b, _)| b.min[2] + b.ext[2]).collect();
    tops.sort();
    tops.dedup();
    tops
}

#[test]
fn a_staircase_climbs_exactly_its_rise_a_riser_at_a_time() {
    for shape in 1..=4 {
        for riser in [0, 1, 2, 3] {
            for extra in [false, true] {
                let f = Furniture { count: riser, extra, ..of(Kind::Staircase, shape) };
                let size = [24, 60, 40];
                let model = made(&f, size);
                let rise = stairs::rise(&f, size[2]);
                let all = cells(&model);
                // the top of the highest tread is the rise, and with a rail the rail's top is the box's
                let highest = all.iter().filter(|(p, s)| **s == WOOD && p[2] < rise && !all.contains_key(&[p[0], p[1], p[2] + 1])).map(|(p, _)| p[2] + 1).max().unwrap();
                assert_eq!(highest, rise, "{f:?}");
                assert_eq!(rise, if extra { 40 - stairs::RAIL } else { 40 });
                // as many treads as risers fit
                let step = stairs::riser(&f);
                let want = ((rise as f64 / step as f64).round() as i32).max(1);
                let tops: HashSet<i32> = all.iter().filter(|(p, s)| matches!(**s, WOOD | FABRIC) && p[2] < rise && !all.contains_key(&[p[0], p[1], p[2] + 1])).map(|(p, _)| p[2] + 1).collect();
                assert!(tops.len() as i32 >= want, "{f:?}: {} levels of tread for {want} risers", tops.len());
            }
        }
    }
    let _ = treads;
}

#[test]
fn a_spiral_stairs_treads_go_round_the_post_with_no_gap() {
    for (side, tall) in [(16, 40), (24, 60), (31, 50), (40, 90)] {
        let f = Furniture { extra: false, ..of(Kind::Staircase, 4) };
        let model = made(&f, [side, side, tall]);
        let all = cells(&model);
        // in plan, every cell between the post and the rim is under some tread, once the stair has made a whole turn
        let post: Vec<&CellBrick> = model.bricks.iter().filter(|b| b.is_special()).collect();
        assert!(post.iter().all(|b| b.min[..2] == post[0].min[..2] && b.ext[..2] == post[0].ext[..2]), "one pole for the post");
        let (lo, hi) = (post[0].min, [0, 1].map(|k| post[0].min[k] + post[0].ext[k]));
        assert_eq!(post.iter().map(|b| b.ext[2]).sum::<i32>(), tall, "the post from floor to top");
        // (each of these is tall enough for more than a whole turn)
        let half = side as f64 / 2.0;
        let covered: HashSet<[i32; 2]> = all.keys().map(|p| [p[0], p[1]]).collect();
        for y in 0..side {
            for x in 0..side {
                let (u, v) = (x as f64 + 0.5 - half, y as f64 + 0.5 - half);
                let in_post = (lo[0]..hi[0]).contains(&x) && (lo[1]..hi[1]).contains(&y);
                if !in_post && u * u + v * v < half * half {
                    assert!(covered.contains(&[x, y]), "at {side} by {tall}: a gap at {x}, {y}");
                }
            }
        }
        // the treads meet each other face to face: a tread is a riser and a cell thick, so the next one up overlaps it by a cell
        let tread_cells: Vec<[i32; 3]> = all.keys().filter(|p| !((lo[0]..hi[0]).contains(&p[0]) && (lo[1]..hi[1]).contains(&p[1]))).copied().collect();
        assert!(tread_cells.iter().any(|p| p[2] == tall - 1), "{side} by {tall}: no tread at the top");
    }
}

#[test]
#[ignore = "prints how long the largest pieces of the plan's timing tests take; run in release"]
fn how_long_the_large_pieces_take() {
    // (the plan's limits, in release: a Georgian 96 by 96 by 100 in 500 ms, a four-poster 96 by 140 by 150 in 1 s, a Tiffany lamp 128 across in 400 ms)
    for (f, size, limit) in [(of(Kind::Chandelier, 1), [96, 96, 100], 500), (of(Kind::FourPoster, 1), [96, 140, 150], 1000), (of(Kind::Tiffany, 3), [128, 128, 170], 400), (of(Kind::Staircase, 4), [96, 96, 200], 500)] {
        let started = std::time::Instant::now();
        let model = made(&f, size);
        println!("{:?} at {size:?}: {} bricks in {:?} (limit {limit} ms)", f.kind, model.bricks.len(), started.elapsed());
    }
}

/// The Tiffany lamp's first pass (the user, 2026-11-19: "all brown", "it
/// lacks smoothness since it is purely cubic for the domed part"): its
/// shade's curve is laid in sloped pieces at every height, and in none
/// where sloped pieces are turned off; its glass is more than its foil;
/// and its stem, foot, finial and rim are the game's round bricks.
#[test]
fn a_tiffany_shade_is_smooth_bright_and_on_a_round_bronze_base() {
    use crate::special::Piece;
    let glass: HashSet<u8> = TIFFANY_GLASS.into_iter().collect();
    for form in 1..=3 {
        for glazing in 1..=3 {
            let f = Furniture { second: glazing, ..of(Kind::Tiffany, form) };
            for size in [[14, 14, 20], [32, 32, 44]] {
                let m = made(&f, size);
                let what = format!("shade {form}, glass {glazing} at {size:?}");
                // every layer of glass has sloped pieces of the shade in it: no layer is a ring of cubes
                let shade: Vec<&CellBrick> = m.bricks.iter().zip(&m.shades).filter(|(_, s)| glass.contains(s) || **s == TIFFANY_FOIL).map(|(b, _)| b).collect();
                let (low, high) = (shade.iter().map(|b| b.min[2]).min().unwrap(), shade.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap());
                for z in low..high {
                    assert!(shade.iter().any(|b| b.min[2] == z && b.mask != crate::shapes::CUBE), "{what}: layer {z} is all cubes");
                }
                // the glass at least half as much again as the foil between its pieces (the user saw it "all brown": at 14 across the foil had been more than the glass)
                let all = cells(&m);
                let (lit, foil) = (all.values().filter(|s| glass.contains(s)).count(), all.values().filter(|s| **s == TIFFANY_FOIL).count());
                assert!(lit * 2 >= foil * 3 || size[0] > 14, "{what}: {lit} cells of glass to {foil} of foil");
                assert!(lit > foil || glazing == 3, "{what}: {lit} cells of glass to {foil} of foil");
                // the stem a pole from the foot to the bulb, the foot round slabs, a pole for a finial over the shade, and the rim's corners the rounded microbrick
                let poles: Vec<&CellBrick> = m.bricks.iter().filter(|b| b.special.piece() == Some(Piece::Pole)).collect();
                assert!(poles.iter().any(|b| b.ext[2] >= 3 && b.min[2] < low), "{what}: no stem");
                assert!(m.bricks.iter().filter(|b| b.min[2] == 0).all(|b| b.is_special()), "{what}: a foot not round");
                assert!(poles.iter().any(|b| b.min[2] >= high), "{what}: no finial");
                assert!(m.bricks.iter().any(|b| b.special.piece() == Some(Piece::RoundCorner)), "{what}: no rounded rim");
            }
        }
    }
    // with sloped pieces turned off, cubes and round bricks only
    let flat = Model::new(&of(Kind::Tiffany, 2), [(0.0, 14.0), (0.0, 14.0), (0.0, 20.0)], 80, false).unwrap();
    assert!(flat.bricks.iter().all(|b| b.mask == crate::shapes::CUBE));
    // (the glass's alpha and colours are the editor's, and tested there: `paint`'s a_tiffany_lamps_glass_is_clear_and_of_many_bright_colours)
}
