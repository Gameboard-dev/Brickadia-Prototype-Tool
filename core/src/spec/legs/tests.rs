//! The arch's legs' tests, after architecture.md §2.6, and the glazed
//! arch on legs and the arched window of glass.md.

use super::*;
use crate::curves::ArchType;
use crate::spec::build;
use std::collections::{HashMap, HashSet};

/// A round arch across x, its feet at the middles of cells -20 and 20 on
/// row 0 at height 30, `thick` and `depth`, standing on `legs` down to 0.
fn arch(kind: ArchType, thick: f64, depth: i32, legs: Option<Legs>) -> Spec {
    Spec { form: Form::Arch(kind), points: vec![DVec3::new(-19.5, 0.5, 30.5), DVec3::new(20.5, 0.5, 30.5)], rise: Some(20.0), thick, depth, legs, ..Spec::default() }
}

fn legs() -> Legs {
    Legs { ground: 0.0, ..Legs::default() }
}

/// The cells whose middles a brick holds: what a sloped brick fills of
/// its box, where a box's every cell would count the corners it leaves.
fn solid_cells(bricks: &[CellBrick]) -> HashSet<[i32; 3]> {
    let mut at = HashSet::new();
    for b in bricks {
        let info = crate::shapes::shape_info(b.mask).expect("a brick of a known shape");
        for x in 0..b.ext[0] {
            for y in 0..b.ext[1] {
                for z in 0..b.ext[2] {
                    let u = |i: i32, k: usize| (i as f64 + 0.5) / b.ext[k] as f64;
                    if crate::shapes::inside_shape(info, u(x, 0), u(y, 1), u(z, 2)) {
                        at.insert([b.min[0] + x, b.min[1] + y, b.min[2] + z]);
                    }
                }
            }
        }
    }
    at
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
    let mosaic = crate::pattern::Mosaic { style, size: 2, bevel: false, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2], border: 0, seed: 1 };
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
    let glass = crate::glass::Glass::DEFAULT;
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
        let glass = crate::glass::Glass::DEFAULT;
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
        assert_eq!(crate::glass::head(17.0, 44.0), crate::glass::Head::Radial);
        assert_eq!(crate::glass::head(18.0, 44.0), crate::glass::Head::Cathedral);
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

/// A column under an arch that is not as deep as it is thick (the user's
/// report, 2026-11-19: 6 thick and 13 deep), or as thick as it is deep, is
/// as smooth as one under a square foot: round, as wide as the arch is
/// thin, its shaft the same cells in every layer and nothing outside its
/// radius; and the report's form has the column, so that its bricks are not
/// measured as standing where the form has nothing.
#[test]
fn a_column_under_an_oblong_foot_is_round_and_straight() {
    for (thick, depth) in [(6.0, 13), (13.0, 6), (6.0, 6), (12.0, 13)] {
        for column in [Order::Tuscan, Order::Corinthian, Order::Doric] {
            let spec = arch(ArchType::Round, thick, depth, Some(Legs { column: Some(column), plinth: 4, impost: true, ..legs() }));
            let built = build(&spec).unwrap();
            let held = cells(&built.bricks);
            let case = format!("{column:?} under {thick} by {depth}");
            assert!(held.values().all(|n| *n == 1), "{case}: a cell held twice");
            // the left column's shaft: the middle third of its height, which is shaft alone
            let d = thick.min(depth as f64);
            let (z0, z1) = (4 + (d / 2.0).round() as i32 + 2, 30 - 1 - d.round() as i32 - 2);
            let solid = solid_cells(&built.bricks);
            let layer = |z: i32| -> HashSet<[i32; 2]> { solid.iter().filter(|c| c[2] == z && c[0] < 0).map(|c| [c[0], c[1]]).collect() };
            let first = layer(z0);
            for z in z0..z1 {
                assert!(layer(z) == first, "{case}: the shaft's section changes at {z}");
            }
            let axis = first.iter().fold(DVec2::ZERO, |a, c| a + DVec2::new(c[0] as f64 + 0.5, c[1] as f64 + 0.5)) / first.len() as f64;
            // (whole cells of the bricks' boxes, a sloped one's among them: a cell's middle within its radius and a cell)
            assert!(first.iter().all(|c| DVec2::new(c[0] as f64 + 0.5, c[1] as f64 + 0.5).distance(axis) <= d / 2.0 + 1.0), "{case}: a cell outside the shaft's radius");
            // the column's whole width, at most the arch's thinner side, and round: less than the square on it
            assert!((first.len() as f64) < 0.9 * d * d, "{case}: a section of {} cells is no round shaft {d} across", first.len());
            // the report's form has the column and the plinths: no brick is measured as all extra
            let probe = crate::spec::Probe::new(&spec, built.grain).unwrap();
            let analysis = crate::report::analyse_probe(&probe, &built).unwrap();
            assert!(analysis.extra < 0.05 * analysis.form_volume, "{case}: {} of {} measured as extra", analysis.extra, analysis.form_volume);
        }
    }
}

/// An arch too thin for its column's order has its column set to the
/// order it is built as, or to none under 6, with why; and the bricks are
/// those of the order it now names (the user, 2026-11-19).
#[test]
fn a_column_too_wide_for_its_arch_is_set_to_what_is_built() {
    let mut thin = arch(ArchType::Round, 6.0, 13, Some(Legs { column: Some(Order::Corinthian), ..legs() }));
    let why = crate::spec::settle_orders(&mut thin).expect("a reason");
    assert_eq!(thin.legs.unwrap().column, Some(Order::Tuscan));
    assert!(why.contains("Corinthian") && why.contains("12") && why.contains("Tuscan"), "{why}");
    let mut post = arch(ArchType::Round, 4.0, 13, Some(Legs { column: Some(Order::Doric), ..legs() }));
    assert!(crate::spec::settle_orders(&mut post).is_some_and(|why| why.contains("plain piers")));
    assert_eq!(post.legs.unwrap().column, None);
    let mut wide = arch(ArchType::Round, 12.0, 12, Some(Legs { column: Some(Order::Corinthian), ..legs() }));
    assert!(crate::spec::settle_orders(&mut wide).is_none());
    assert_eq!(wide.legs.unwrap().column, Some(Order::Corinthian));
}

/// The user's report 9 (2026-11-19): an arch 10 thick and 15 deep, mirrored
/// along x and y, on Tuscan columns 50 down, whose columns came out "less
/// smooth when the arch is thicker". Each shaft is the same round section
/// all the way up, and the report's form has the columns.
#[test]
fn the_users_thick_arch_stands_on_smooth_columns() {
    let spec = crate::report::parse_spec("form = arch round\npoints = -7.5,0.5,0.5; 27.5,0.5,0.5\nrise = 20\nthick = 10\ndepth = 15\nmirror = true,true,false\nlegs = -50,1,4,tuscan\n").unwrap();
    let built = build(&spec).unwrap();
    let held = cells(&built.bricks);
    assert!(held.values().all(|n| *n == 1), "a cell held twice");
    assert_eq!(held.keys().map(|c| c[2]).min(), Some(-50));
    for side in [-1, 1] {
        let solid = solid_cells(&built.bricks);
        let layer = |z: i32| -> HashSet<[i32; 2]> { solid.iter().filter(|c| c[2] == z && (c[0] - 10) * side > 0).map(|c| [c[0], c[1]]).collect() };
        let first = layer(-38);
        assert!(!first.is_empty() && (first.len() as f64) < 0.9 * 100.0, "no round shaft: {} cells", first.len());
        for z in -38..-12 {
            assert!(layer(z) == first, "side {side}: the shaft's section changes at {z}");
        }
    }
    let probe = crate::spec::Probe::new(&spec, built.grain).unwrap();
    let analysis = crate::report::analyse_probe(&probe, &built).unwrap();
    assert!(analysis.extra < 0.05 * analysis.form_volume, "{} of {} measured as extra", analysis.extra, analysis.form_volume);
}

/// A round-tube arch on legs (the user, 2026-11-20: "It can still apply,
/// with straight round tubes to the ground"): each foot carries on straight
/// down to the floor as the same tube. Both reach the ground; below the
/// springing each leg is upright, every layer of it the same cells as the
/// one above moved down; it meets the curve with no gap and no cell held
/// twice; and the arch is its own mirror image, as without legs. Feet at
/// different heights and a tilted grid are still refused; a plinth, an
/// impost or a column asked of it is set to none, with the reason.
#[test]
fn a_tube_arch_stands_on_straight_tubes_to_the_ground() {
    for kind in [ArchType::Round, ArchType::Pointed] {
        for thick in [4.0, 6.0] {
            let spec = Spec { tube: true, ..arch(kind, thick, 4, Some(legs())) };
            assert!(refused(&spec).is_none(), "{kind:?}");
            let built = build(&spec).unwrap();
            let at = cells(&built.bricks);
            assert!(at.values().all(|n| *n == 1), "{kind:?} {thick}: a cell held twice");
            let held: HashSet<[i32; 3]> = at.into_keys().collect();
            assert_eq!(held.iter().map(|c| c[2]).min(), Some(0), "{kind:?} {thick}: not down to the ground");
            // each leg, layer by layer up to under its foot: the same cells as the layer above, and never none
            let (lo, hi) = (held.iter().map(|c| c[0]).min().unwrap(), held.iter().map(|c| c[0]).max().unwrap());
            for side in [lo, hi] {
                let near = |c: &&[i32; 3]| (c[0] - side).abs() <= thick as i32;
                let layer = |z: i32| { let mut l: Vec<[i32; 2]> = held.iter().filter(near).filter(|c| c[2] == z).map(|c| [c[0], c[1]]).collect(); l.sort(); l };
                let first = layer(0);
                assert!(!first.is_empty(), "{kind:?} {thick}: no leg at {side}");
                for z in 1..26 {
                    assert_eq!(layer(z), first, "{kind:?} {thick}: the leg at {side} is not upright at {z}");
                }
            }
            // the tube with its legs is joined: every cell of it reached from the ground through cells side by side
            let mut seen = HashSet::new();
            let mut todo: Vec<[i32; 3]> = held.iter().filter(|c| c[2] == 0).copied().collect();
            while let Some(c) = todo.pop() {
                if !seen.insert(c) {
                    continue;
                }
                for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
                    let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
                    if held.contains(&n) && !seen.contains(&n) {
                        todo.push(n);
                    }
                }
            }
            assert_eq!(seen.len(), held.len(), "{kind:?} {thick}: a gap between the curve and a leg");
            // its own mirror image
            let mirrored = Spec { symmetric: true, ..spec.clone() };
            let held: HashSet<[i32; 3]> = cells(&build(&mirrored).unwrap().bricks).into_keys().collect();
            let (lo, hi) = (held.iter().map(|c| c[0]).min().unwrap(), held.iter().map(|c| c[0]).max().unwrap());
            assert!(held.iter().all(|c| held.contains(&[lo + hi - c[0], c[1], c[2]])), "{kind:?} {thick}: not its own mirror image");
        }
    }
    let mut uneven = Spec { tube: true, ..arch(ArchType::Round, 4.0, 4, Some(legs())) };
    uneven.points[1].z = 24.5;
    assert!(refused(&uneven).is_some());
    let mut parts = Spec { tube: true, ..arch(ArchType::Round, 4.0, 4, Some(Legs { plinth: 3, impost: true, column: Some(Order::Doric), ..legs() })) };
    let note = settle(&mut parts).expect("a tube's plinth said nothing");
    assert!(note.contains("tubes") && parts.legs == Some(legs()), "{note}");
}

/// The colonnade (the user, 2026-11-21): a deepened arch on columns stands
/// on a row of them through its depth under each foot, one at each corner
/// and evenly between, as many as [`COLONNADE_SPACING`] asks of the depth
/// and the diameter. At mid height each foot's shafts are counted, the
/// first and the last are flush with the band's faces (within the half
/// cell a column is moved to the lattice), the gaps between them differ by
/// a cell at the most, and the row is its own mirror image through the
/// depth. No cell is held twice. An arch too shallow for two apart keeps
/// its one column, centred.
#[test]
fn a_deepened_arch_stands_on_a_colonnade() {
    for (thick, depth, count) in [(8.0, 30, 2), (8.0, 60, 3), (8.0, 90, 4), (12.0, 70, 2), (12.0, 90, 3), (8.0, 13, 1), (6.0, 13, 1)] {
        for column in [Order::Tuscan, Order::Doric] {
            let case = format!("{column:?} under {thick} by {depth}");
            let spec = arch(ArchType::Round, thick, depth, Some(Legs { column: Some(column), plinth: 2, impost: true, ..legs() }));
            let built = build(&spec).unwrap();
            let held = cells(&built.bricks);
            assert!(held.values().all(|n| *n == 1), "{case}: a cell held twice");
            let solid = solid_cells(&built.bricks);
            // (the band's cells through its depth: the arch's points are on row 0, see `arch`)
            let w0 = -(depth - 1) / 2;
            let w1 = w0 + depth;
            for left in [true, false] {
                let rows: std::collections::BTreeSet<i32> = solid.iter().filter(|c| c[2] == 15 && (c[0] < 0) == left).map(|c| c[1]).collect();
                // the shafts: runs of rows through the depth
                let mut runs: Vec<(i32, i32)> = Vec::new();
                for &w in &rows {
                    match runs.last_mut() {
                        Some(run) if run.1 + 1 == w => run.1 = w,
                        _ => runs.push((w, w)),
                    }
                }
                assert_eq!(runs.len(), count, "{case}: {runs:?}");
                assert!(rows.iter().all(|w| (w0..w1).contains(w)), "{case}: a shaft outside the depth {w0}..{w1}: {runs:?}");
                if count >= 2 {
                    assert!(runs[0].0 - w0 <= 1 && w1 - 1 - runs[count - 1].1 <= 1, "{case}: the corner columns {runs:?} not at the faces {w0}..{w1}");
                    let gaps: Vec<i32> = runs.windows(2).map(|r| r[1].0 - r[0].1).collect();
                    assert!(gaps.iter().max().unwrap() - gaps.iter().min().unwrap() <= 1, "{case}: uneven gaps {gaps:?}");
                } else {
                    let middle = (runs[0].0 + runs[0].1 + 1) as f64 / 2.0;
                    assert!((middle - (w0 + w1) as f64 / 2.0).abs() <= 0.5, "{case}: the one column at {middle}");
                }
                // its own mirror image through the depth
                let flipped: std::collections::BTreeSet<i32> = rows.iter().map(|w| w0 + w1 - 1 - w).collect();
                assert_eq!(rows, flipped, "{case}: the row is not its own mirror image");
            }
            // the report's form has every column: none is measured as all extra
            let probe = crate::spec::Probe::new(&spec, built.grain).unwrap();
            let analysis = crate::report::analyse_probe(&probe, &built).unwrap();
            assert!(analysis.extra < 0.05 * analysis.form_volume, "{case}: {} of {} measured as extra", analysis.extra, analysis.form_volume);
        }
    }
    // a window on a colonnade: the frame between each column and the opening, and no cell held twice
    let window = Spec { glass: Some(crate::glass::Glass::DEFAULT), fill: true, ..arch(ArchType::Round, 8.0, 40, Some(Legs { column: Some(Order::Tuscan), ..legs() })) };
    let held = cells(&build(&window).unwrap().bricks);
    assert!(held.values().all(|n| *n == 1), "the window on a colonnade: a cell held twice");
}
