//! The arch's legs' tests, after architecture.md §2.6, and the glazed
//! arch on legs and the arched window of glass.md.

use super::*;
use crate::curves::ArchType;
use crate::spec::build;
use std::collections::{HashMap, HashSet};

/// A round arch across x, its feet at the middles of cells -20 and 20 on
/// row 0 at height 30, `thick` and `depth`, standing on `legs` down to 0.
fn arch(kind: ArchType, thick: f64, depth: i32, legs: Option<Legs>) -> Spec {
    Spec { form: Form::Arch(kind), points: vec![DVec3::new(-19.5, 0.5, 30.5), DVec3::new(20.5, 0.5, 30.5)], rise: Some(20.0), thick, depth, grain: 1, legs, ..Spec::default() }
}

fn legs() -> Legs {
    Legs { ground: 0.0, ..Legs::default() }
}

/// Every cell some brick's box holds, with how many bricks hold it.
fn cells(bricks: &[CellBrick]) -> HashMap<[i32; 3], u32> {
    let mut at = HashMap::new();
    for b in bricks {
        for x in b.min[0]..b.min[0] + b.ext[0] {
            for y in b.min[1]..b.min[1] + b.ext[1] {
                for z in b.min[2]..b.min[2] + b.ext[2] {
                    *at.entry([x, y, z]).or_insert(0) += 1;
                }
            }
        }
    }
    at
}

/// Test 2.6.1: each pier's lowest cell is the ground's, exactly, and its
/// footprint is the band's width by its depth; and test 2.6.2: no cell is
/// held by two bricks, and on each pier's outer side a brick runs from
/// below the springing on up into the band, which shows the two were
/// fitted as one outline and not stacked.
#[test]
fn the_legs_reach_the_ground_as_part_of_the_arch() {
    for (thick, depth) in [(4.0, 4), (5.0, 3), (8.0, 8)] {
        for ground in [0.0, 7.0, -12.0] {
            let built = build(&arch(ArchType::Round, thick, depth, Some(Legs { ground, ..legs() }))).unwrap();
            let held = cells(&built.bricks);
            assert!(held.values().all(|n| *n == 1), "thick {thick}: a cell held twice");
            let lowest = held.keys().map(|c| c[2]).min().unwrap();
            assert_eq!(lowest, ground as i32, "thick {thick}, ground {ground}: the legs end at {lowest}");
            // the footprint at the ground: two rectangles, each thick by depth
            let foot: HashSet<[i32; 2]> = held.keys().filter(|c| c[2] == lowest).map(|c| [c[0], c[1]]).collect();
            assert_eq!(foot.len() as i32, 2 * thick as i32 * depth, "thick {thick}: the piers' footprint");
            let xs: Vec<i32> = foot.iter().map(|c| c[0]).collect();
            let (lo, hi) = (*xs.iter().min().unwrap(), *xs.iter().max().unwrap() + 1);
            // (the band about its feet, moved apart where it is an even number of cells wide: see `lay_band`)
            assert_eq!(hi - lo, 40 + thick as i32 + (thick as i32 + 1) % 2, "thick {thick}: the piers' outer sides");
            // a brick on the outer side of the left pier, from below the springing into the band
            let spring = 30;
            assert!(built.bricks.iter().any(|b| b.min[0] == lo && b.min[2] < spring && b.min[2] + b.ext[2] > spring), "thick {thick}: the pier and the band were not fitted as one outline");
        }
    }
}

/// Test 2.6.3: with the bricks pattern and its mortar, a pier's face is
/// coursed, more than one colour, as the arch's face is.
#[test]
fn the_arch_pattern_runs_down_its_piers() {
    let style = crate::pattern::STYLES.iter().position(|s| s.name == "bricks").unwrap();
    let mosaic = crate::pattern::Mosaic { style, size: 2, bevel: false, mortar: true, sunk: false, stagger: 50, upright: false, uneven: [0; 2], border: 0, seed: 1 };
    let spec = Spec { mosaic: Some(mosaic), ..arch(ArchType::Round, 8.0, 8, Some(Legs { plinth: 4, ..legs() })) };
    let built = build(&spec).unwrap();
    let pier: HashSet<u8> = built.bricks.iter().zip(&built.shades).filter(|(b, _)| b.min[2] >= 4 && b.min[2] + b.ext[2] <= 30).map(|(_, s)| *s).collect();
    assert!(pier.len() >= 3, "the pier's face is {pier:?}");
    // test 2.6.6: the plinth, 4 tall and a margin wider than the pier each way, with its sides coursed too
    let plinth: Vec<(&CellBrick, &u8)> = built.bricks.iter().zip(&built.shades).filter(|(b, _)| b.min[2] < 4).collect();
    let shades: HashSet<u8> = plinth.iter().map(|(_, s)| **s).collect();
    assert!(shades.len() > 1, "the plinth is all one colour");
    let held: HashSet<[i32; 3]> = cells(&plinth.iter().map(|(b, _)| **b).collect::<Vec<_>>()).into_keys().collect();
    let (ys, zs): (Vec<i32>, Vec<i32>) = held.iter().map(|c| (c[1], c[2])).unzip();
    let margin = (8.0_f64 / 6.0).round() as i32;
    assert_eq!(ys.iter().max().unwrap() - ys.iter().min().unwrap() + 1, 8 + 2 * margin, "the plinth's depth");
    assert_eq!(zs.iter().max().unwrap() + 1, 4, "the plinth's height");
}

/// Test 2.6.4, as the user ruled (2026-11-18): an arch whose feet are at
/// different heights, tilted off level, stands on no legs, and says why;
/// so does one on a grid tilted off level, while one turned about the
/// upright alone keeps them.
#[test]
fn an_uneven_arch_has_no_legs() {
    let mut uneven = arch(ArchType::Round, 4.0, 4, Some(legs()));
    uneven.points[1].z = 24.5;
    assert!(refused(&uneven).is_some());
    assert_eq!(build(&uneven).unwrap().bricks, build(&Spec { legs: None, ..uneven.clone() }).unwrap().bricks);
    let tilted = Spec { grid: [0.17364817766693033, 0.0, 0.0, 0.984807753012208], ..arch(ArchType::Round, 4.0, 4, Some(legs())) };
    assert!(refused(&tilted).is_some());
    let turned = Spec { grid: [0.0, 0.0, 0.25881904510252074, 0.9659258225036094], ..arch(ArchType::Round, 4.0, 4, Some(legs())) };
    assert!(refused(&turned).is_none());
}

/// Test 2.6.5: a foot at or below the ground has nothing under it.
#[test]
fn a_foot_below_the_ground_has_no_leg() {
    let spec = arch(ArchType::Round, 4.0, 4, Some(Legs { ground: 40.0, ..legs() }));
    assert_eq!(build(&spec).unwrap().bricks, build(&Spec { legs: None, ..spec.clone() }).unwrap().bricks);
}

/// Test 2.6.7: with a Tuscan column, the column's capital meets the
/// band's level underside with no gap, its axis is under the foot to half
/// a cell, and it stands on the ground; on a slanted springing (a
/// triangular arch) as well, where the band's end is squared off above it.
#[test]
fn a_column_carries_the_arch() {
    for kind in [ArchType::Round, ArchType::Triangular] {
        let spec = arch(kind, 12.0, 12, Some(Legs { column: Some(Order::Tuscan), ..legs() }));
        let built = build(&spec).unwrap();
        let held = cells(&built.bricks);
        assert!(held.values().all(|n| *n == 1), "{kind:?}: a cell held twice");
        assert_eq!(held.keys().map(|c| c[2]).min(), Some(0), "{kind:?}: the column is not on the ground");
        // the column's own cells at mid height, through the middle of the depth: centred under the band's foot
        let row: Vec<i32> = held.keys().filter(|c| c[2] == 15 && c[1] == 0 && c[0] < 0).map(|c| c[0]).collect();
        let middle = (*row.iter().min().unwrap() + *row.iter().max().unwrap() + 1) as f64 / 2.0;
        // (the left foot, -19.5, as the band lies: an even width is moved apart half a cell and down to the lattice, see `lay_band`)
        let foot = -20.0;
        assert!((middle - foot).abs() <= 0.5 + 1e-9, "{kind:?}: the column's axis at {middle}, the foot at {foot}");
        // straight up its axis: built from the ground into the band, with no gap under the springing
        for z in 0..34 {
            assert!(held.contains_key(&[middle.floor() as i32, 0, z]), "{kind:?}: a gap under the foot at {z}");
        }
        // and less than the pier's square there: a round shaft
        let section = held.keys().filter(|c| c[2] == 15 && c[0] < 0).count();
        assert!(section < 130, "{kind:?}: no column ({section} cells, a pier's 144)");
    }
}

/// Test 2.6.8: a symmetric arch on legs with plinths and imposts is its
/// own mirror image, cell for cell.
#[test]
fn an_arch_on_legs_is_its_own_mirror_image() {
    for column in [None, Some(Order::Doric)] {
        for kind in [ArchType::Round, ArchType::Pointed, ArchType::Triangular] {
            let spec = Spec { symmetric: true, ..arch(kind, 10.0, 10, Some(Legs { plinth: 3, impost: true, column, ..legs() })) };
            let held: HashSet<[i32; 3]> = cells(&build(&spec).unwrap().bricks).into_keys().collect();
            let (lo, hi) = (held.iter().map(|c| c[0]).min().unwrap(), held.iter().map(|c| c[0]).max().unwrap());
            assert!(held.iter().all(|c| held.contains(&[lo + hi - c[0], c[1], c[2]])), "{kind:?} on {column:?}");
        }
    }
}

/// The impost: a ledge round each pier just under the springing, a cell
/// or more out from it on every side.
#[test]
fn an_impost_stands_out_at_the_springing() {
    let plain = cells(&build(&arch(ArchType::Round, 8.0, 8, Some(legs()))).unwrap().bricks);
    let ledge = cells(&build(&arch(ArchType::Round, 8.0, 8, Some(Legs { impost: true, ..legs() }))).unwrap().bricks);
    let added: Vec<[i32; 3]> = ledge.keys().filter(|c| !plain.contains_key(*c)).copied().collect();
    assert!(!added.is_empty());
    assert!(added.iter().all(|c| (28..30).contains(&c[2])), "the impost is not at the springing");
    assert!(added.iter().any(|c| c[1] < -3) && added.iter().any(|c| c[1] >= 5), "the impost does not stand out front and back");
}

/// Glass on legs (docs/plan/glass.md, An arch): the piers are glazed as the
/// arch is, walls with panes in them, a sill of frame along the ground, and
/// every cell of the walls frame or glass with nothing held twice.
#[test]
fn a_glazed_arch_on_legs_has_glazed_walls() {
    let glass = crate::glass::Glass::USUAL;
    let spec = Spec { glass: Some(glass), ..arch(ArchType::Round, 6.0, 40, Some(legs())) };
    let built = build(&spec).unwrap();
    assert!(cells(&built.bricks).values().all(|n| *n == 1));
    let wall = |b: &CellBrick| b.min[2] < 28 && b.min[0] < -15;
    let parts: HashSet<u8> = built.bricks.iter().zip(&built.shades).filter(|(b, _)| wall(b)).map(|(_, s)| *s).collect();
    assert!(parts.contains(&crate::glass::PANE) && parts.contains(&crate::glass::FRAME), "the wall is {parts:?}");
    // the sill: everything on the ground is frame
    assert!(built.bricks.iter().zip(&built.shades).filter(|(b, _)| b.min[2] == 0).all(|(_, s)| *s == crate::glass::FRAME), "glass on the ground");
}

/// The arched window: a filled, glazed arch on legs is a window, its
/// panes in the middle of its depth and its frame all round, and it is the
/// whole opening from the ground to the arch: no hole through it.
#[test]
fn a_filled_glazed_arch_on_legs_is_a_window() {
    for kind in [ArchType::Round, ArchType::Elliptical] {
        let glass = crate::glass::Glass::USUAL;
        let spec = Spec { glass: Some(glass), fill: true, ..arch(kind, 4.0, 1, Some(legs())) };
        let built = build(&spec).unwrap();
        let held = cells(&built.bricks);
        assert!(held.values().all(|n| *n == 1), "{kind:?}");
        let ys: HashSet<i32> = held.keys().map(|c| c[1]).collect();
        assert_eq!(ys.len() as i32, crate::glass::LEAST_WINDOW, "{kind:?}: a window 1 deep is held to 3");
        let panes: Vec<&CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == crate::glass::PANE).map(|(b, _)| b).collect();
        assert!(!panes.is_empty(), "{kind:?}: no glass");
        assert!(panes.iter().all(|b| b.min[1] == 0 && b.ext[1] == 1), "{kind:?}: glass off the middle of the depth");
        // through the middle slice, from the ground to under the crown, every cell between the legs is built
        for z in 0..40 {
            assert!(held.contains_key(&[0, 0, z]), "{kind:?}: a hole at {z}");
        }
        // the sill is frame
        assert!(built.bricks.iter().zip(&built.shades).filter(|(b, _)| b.min[2] == 0).all(|(_, s)| *s == crate::glass::FRAME), "{kind:?}: glass on the ground");
        assert_eq!(crate::glass::head(20.0, 44.0), crate::glass::Head::Radial);
        assert_eq!(crate::glass::head(22.0, 44.0), crate::glass::Head::Cathedral);
    }
}

/// An arch askew to the grid stands on plain piers to the ground, and one
/// built as hedge grows its hedge down over them.
#[test]
fn an_askew_arch_and_a_hedge_reach_the_ground() {
    let askew = Spec { points: vec![DVec3::new(-15.5, -10.5, 30.5), DVec3::new(15.5, 12.5, 30.5)], ..arch(ArchType::Round, 4.0, 4, Some(legs())) };
    let lowest = |spec: &Spec| build(spec).unwrap().bricks.iter().map(|b| b.min[2]).min().unwrap();
    assert_eq!(lowest(&askew), 0, "askew");
    let hedge = Spec { hedge: true, ..arch(ArchType::Round, 4.0, 4, Some(legs())) };
    assert!(lowest(&hedge) <= 2, "hedge: {}", lowest(&hedge));
    assert!(lowest(&Spec { legs: None, ..hedge }) > 20);
}

/// Legs are written and read back with the arch, and an arch with none
/// writes no line for them.
#[test]
fn legs_are_saved_and_read_back() {
    use crate::report::{parse_spec, spec_text};
    for legs in [legs(), Legs { ground: -7.5, impost: true, plinth: 6, column: Some(Order::Corinthian) }, Legs { column: Some(Order::Pier), ..legs() }] {
        let spec = arch(ArchType::Round, 4.0, 4, Some(legs));
        assert_eq!(parse_spec(&spec_text(&spec)).unwrap().legs, Some(legs));
    }
    assert!(!spec_text(&arch(ArchType::Round, 4.0, 4, None)).contains("legs"));
}
