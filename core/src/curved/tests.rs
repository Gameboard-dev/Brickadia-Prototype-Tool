use super::*;
use crate::pattern::Mosaic;
use std::f64::consts::TAU;

/// A circle's line about `centre`, `radius` cells, a point every half cell.
fn circle(centre: DVec2, radius: f64) -> Vec<DVec2> {
    let n = (TAU * radius / 0.5).ceil() as usize;
    (0..n).map(|k| centre + DVec2::from_angle(TAU * k as f64 / n as f64) * radius).collect()
}

/// A straight run, a tight half turn and a gentle one: a line whose
/// curvature changes along it, as a spline's does.
fn winding() -> Vec<DVec2> {
    let mut line: Vec<DVec2> = (0..=80).map(|k| DVec2::new(k as f64, 0.0)).collect();
    // a half turn of radius 8 about (80, 8)
    line.extend((1..=60).map(|k| DVec2::new(80.0, 8.0) + DVec2::from_angle(-TAU / 4.0 + TAU / 2.0 * k as f64 / 60.0) * 8.0));
    // back along, then a half turn of radius 60 the other way about (0, 76)
    line.extend((1..=80).map(|k| DVec2::new(80.0 - k as f64, 16.0)));
    line.extend((1..=300).map(|k| DVec2::new(0.0, 76.0) + DVec2::from_angle(-TAU / 4.0 - TAU / 2.0 * k as f64 / 300.0) * 60.0));
    line
}

fn mosaic(style: &str) -> Mosaic {
    let style = crate::pattern::STYLES.iter().position(|s| s.name == style).unwrap();
    Mosaic { style, ..Mosaic::default() }
}

/// A sheet of the pattern `style`, as a band's is drawn.
fn sheet_of(style: &str, long: usize, tall: usize) -> Sheet {
    let opts = crate::fit_planar::Opts { max_ext: 4000, reach: 4000, threads: crate::par::Threads::ONE };
    Sheet::new(crate::maze::walls::sheet(&mosaic(style), long, tall, &opts), long, tall)
}

fn laying(style: &str, whole: bool) -> Laying {
    Laying { plane: Plane::across(2), period: period(&mosaic(style)), max_ext: 4000, whole }
}

/// The chords of a circle and of a winding line keep within the tolerance
/// of the line between their ends.
#[test]
fn every_chord_keeps_within_the_tolerance() {
    for (path, closed) in [(circle(DVec2::ZERO, 60.0), true), (circle(DVec2::ZERO, 12.0), true), (winding(), false)] {
        let line = Line::new(&path, closed);
        let cuts = plan(&path, closed, &[], 9.0, TOLERANCE);
        assert!(cuts.len() > 3);
        for pair in cuts.windows(2) {
            let off = line.departure(pair[0], pair[1]);
            assert!(off <= TOLERANCE + 1e-9, "a chord from {} to {} leaves the line by {off}", pair[0], pair[1]);
        }
        assert!((cuts[cuts.len() - 1] - line.long()).abs() < 1e-9, "the cuts reach the line's end");
    }
}

/// The user, 2026-11-25: "The segments of wall should be variable lengths
/// to follow the curvature of the circle/spline etc". Where the winding
/// line bends tightly its segments are short, where it bends gently long,
/// and where it runs straight longest; on a circle they are even.
#[test]
fn segment_lengths_follow_the_curvature() {
    let path = winding();
    let cuts = plan(&path, false, &[], 9.0, TOLERANCE);
    // (where each segment's middle is along the line: the tight turn is from 80 to about 105, the gentle one from about 185)
    let lengths = |from: f64, to: f64| -> Vec<f64> { cuts.windows(2).filter(|c| (c[0] + c[1]) / 2.0 > from && (c[0] + c[1]) / 2.0 < to).map(|c| c[1] - c[0]).collect() };
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let tight = lengths(84.0, 100.0);
    let gentle = lengths(200.0, 360.0);
    assert!(!tight.is_empty() && !gentle.is_empty());
    // (a chord of half a cell's departure is sqrt(8 r 0.5) long: 5.7 on radius 8, 15.5 on radius 60, cut back to whole bricks of 9)
    assert!(mean(&tight) < 7.0, "the tight turn's segments are {tight:?}");
    assert!(mean(&gentle) > 1.5 * mean(&tight), "the gentle turn's segments {gentle:?} are no longer than the tight one's {tight:?}");
    assert!(gentle.iter().all(|l| (l - 9.0).abs() < 1e-6 || *l >= 9.0 - 1e-6 || *l > 4.0), "{gentle:?}");
    // the straight run is one segment
    assert!(cuts[1] >= 79.0, "the straight run is cut at {}", cuts[1]);
    // On a circle all are alike, but the last two, which share what is left.
    let ring = plan(&circle(DVec2::ZERO, 60.0), true, &[], 9.0, TOLERANCE);
    let lengths: Vec<f64> = ring.windows(2).map(|c| c[1] - c[0]).collect();
    let n = lengths.len();
    assert!(lengths[..n - 2].iter().all(|l| (l - lengths[0]).abs() < 1e-6), "{lengths:?}");
    // and whole bricks: a multiple of the pattern's length where the tolerance leaves room for one
    assert!((lengths[0] / 9.0 - (lengths[0] / 9.0).round()).abs() < 1e-6, "{}", lengths[0]);
}

/// A brick of a part as its outline in the plane `z = 0` of the form's
/// grid (the parts here are turned about the upright alone), and the
/// courses it spans.
fn outline(part: &Turned, b: &CellBrick) -> (Vec<DVec2>, (i32, i32)) {
    let (x0, x1, y0, y1) = (b.min[0] as f64, (b.min[0] + b.ext[0]) as f64, b.min[1] as f64, (b.min[1] + b.ext[1]) as f64);
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| part.point(DVec3::new(x, y, 0.0)).truncate());
    (corners.to_vec(), (b.min[2], b.min[2] + b.ext[2]))
}

/// Two neighbouring segments meet at their corners: no cell of one is laid
/// where a cell of the other is (they share no area in any course), and on
/// each face of the wall the last cell of one and the first of the next,
/// carried from their grids into the form's (`Turned::point`), leave a
/// wedge between them of under a cell along the wall (the step of a grid's
/// cells; on the outside of the bend a cell more, see `joint`) and the
/// turn's sine, and stand within the tolerance of each other across it.
#[test]
fn neighbouring_segments_meet_at_their_corners() {
    for radius in [16.0, 40.0, 120.0] {
        for (style, sheet) in [("plain", None), ("bricks", Some(sheet_of("bricks", (TAU * radius) as usize + 4, 6))), ("cobblestone", Some(sheet_of("cobblestone", (TAU * radius) as usize + 4, 6)))] {
            let wall = Wall { path: circle(DVec2::new(3.0, -2.0), radius), closed: true, thick: 5, low: 0, high: 6, start: 0.0, joints: Vec::new() };
            let long = (TAU * radius) as usize + 4;
            let (sheet, whole) = match sheet {
                Some(sheet) => (sheet, true),
                None => (Sheet::new(vec![1; long * 6], long, 6), false),
            };
            let parts = lay(&wall, &sheet, &laying(if whole { style } else { "bricks" }, whole));
            assert!(parts.len() > 4);
            let mut joints = 0;
            let (mut widest, mut apart): (f64, f64) = (0.0, f64::NEG_INFINITY);
            for i in 0..parts.len() {
                let (a, b) = (&parts[i], &parts[(i + 1) % parts.len()]);
                // no area shared, course by course
                for ab in &a.bricks {
                    let (pa, za) = outline(a, ab);
                    for bb in &b.bricks {
                        let (pb, zb) = outline(b, bb);
                        if za.0 < zb.1 && zb.0 < za.1 {
                            let common = shared_area(&pa, &pb);
                            assert!(common < 1e-4, "radius {radius}, {style}: segments {i} and the next share {common:.4} cells of area");
                        }
                    }
                }
                let turn = a.turn.x_axis.truncate().angle_to(b.turn.x_axis.truncate()).abs();
                for (row, face) in [(0, 0.0), (4, 5.0)] {
                    for z in 0..6 {
                        let cells = |p: &Turned| p.bricks.iter().filter(move |c| c.min[1] <= row && row < c.min[1] + c.ext[1] && c.min[2] <= z && z < c.min[2] + c.ext[2]).map(|c| (c.min[0], c.min[0] + c.ext[0])).collect::<Vec<_>>();
                        let end = cells(a).iter().map(|c| c.1).max().unwrap();
                        let start = cells(b).iter().map(|c| c.0).min().unwrap();
                        let (p, q) = (a.point(DVec3::new(end as f64, face, z as f64 + 0.5)), b.point(DVec3::new(start as f64, face, z as f64 + 0.5)));
                        let mitre = (a.turn.x_axis + b.turn.x_axis).normalize();
                        let past = (p - q).dot(mitre);
                        widest = widest.max(-past);
                        // (on the outside of the bend, face 0 of an anticlockwise ring, a row stops short of the mitre where its corner would stand out: a cell more)
                        let notch = if row == 0 { 1.0 } else { 0.0 };
                        assert!(past >= -(1.0 + notch + turn.sin() + SLACK) - 1e-6, "radius {radius}, {style}: a gap of {:.3} between segments {i} and the next on face {face}", -past);
                        let aside = (p - q).cross(mitre).length();
                        apart = apart.max(aside - turn.sin());
                        assert!(aside <= TOLERANCE + turn.sin(), "radius {radius}, {style}: the corners of segments {i} and the next are {aside:.3} apart across the mitre");
                        joints += 1;
                    }
                }
            }
            assert_eq!(joints, parts.len() * 12);
            eprintln!("radius {radius}, {style}: {} segments, widest wedge on a face {widest:.3}, apart less the sine {apart:.3}", parts.len());
        }
    }
}

/// Every segment is cubes: no ramp follows the curve.
#[test]
fn a_curved_wall_is_straight_bricks_only() {
    let wall = Wall { path: winding(), closed: false, thick: 4, low: 2, high: 20, start: 0.0, joints: Vec::new() };
    for style in ["bricks", "cobblestone"] {
        let parts = lay(&wall, &sheet_of(style, 600, 18), &laying(style, true));
        assert!(parts.len() > 10);
        assert!(parts.iter().flat_map(|p| &p.bricks).all(|b| b.mask == CUBE && b.special == Special::NONE));
        // (the grids are turns, never mirror images)
        assert!(parts.iter().all(|p| (p.turn.determinant() - 1.0).abs() < 1e-9));
    }
}

/// The courses run on round the curve at the same heights: in every
/// segment the bricks start at the same heights as in every other.
#[test]
fn the_courses_run_on_across_every_joint() {
    let mosaic = Mosaic { horizontal_stagger: false, vertical_stagger: false, ..mosaic("bricks") };
    let opts = crate::fit_planar::Opts { max_ext: 4000, reach: 4000, threads: crate::par::Threads::ONE };
    let (long, tall) = (400, 20);
    let sheet = Sheet::new(crate::maze::walls::sheet(&mosaic, long, tall, &opts), long, tall);
    let wall = Wall { path: circle(DVec2::ZERO, 50.0), closed: true, thick: 5, low: 0, high: 20, start: 0.0, joints: Vec::new() };
    let parts = lay(&wall, &sheet, &Laying { plane: Plane::across(2), period: period(&mosaic), max_ext: 4000, whole: true });
    let heights = |p: &Turned| p.bricks.iter().map(|b| b.min[2]).collect::<std::collections::BTreeSet<i32>>();
    let first = heights(&parts[0]);
    assert!(first.len() >= 5, "{first:?}");
    for (i, part) in parts.iter().enumerate() {
        assert_eq!(heights(part), first, "segment {i}'s courses");
    }
}

/// The staggers hold across the joints: on the wall's face, measured in
/// the form's grid round the curve, no upright joint of one course lines
/// up with one in the course above it, whichever segments they are in.
#[test]
fn the_staggers_hold_across_every_joint() {
    let (long, tall) = (330, 24);
    let wall = Wall { path: circle(DVec2::ZERO, 50.0), closed: true, thick: 3, low: 0, high: tall as i32, start: 0.0, joints: Vec::new() };
    for horizontal in [true, false] {
        let mosaic = Mosaic { horizontal_stagger: horizontal, ..mosaic("bricks") };
        let opts = crate::fit_planar::Opts { max_ext: 4000, reach: 4000, threads: crate::par::Threads::ONE };
        let sheet = Sheet::new(crate::maze::walls::sheet(&mosaic, long, tall, &opts), long, tall);
        let parts = lay(&wall, &sheet, &Laying { plane: Plane::across(2), period: period(&mosaic), max_ext: 4000, whole: true });
        assert!(parts.len() > 10);
        // the upright joints on the outer face (row 0), as the angle round the circle in cells along its middle line, by height
        let mut joints: std::collections::BTreeMap<i32, Vec<f64>> = Default::default();
        for part in &parts {
            for (b, shade) in part.bricks.iter().zip(&part.shades) {
                if *shade == 0 && b.ext[0] == 1 && b.min[1] == 0 {
                    let middle = part.point(DVec3::new(b.min[0] as f64 + 0.5, 0.5, 0.0));
                    let along = middle.y.atan2(middle.x).rem_euclid(TAU) * 50.0;
                    for z in b.min[2]..b.min[2] + b.ext[2] {
                        joints.entry(z).or_default().push(along);
                    }
                }
            }
        }
        // (away from the seam where the closed ring's sheet starts again)
        let away = |a: f64| a > 12.0 && a < TAU * 50.0 - 12.0;
        assert!(joints.values().map(|v| v.len()).sum::<usize>() > 100);
        // A joint in one course and the next course's nearest are never at the same place.
        let courses: Vec<Vec<f64>> = {
            // the heights where the mortar between courses lies: rows with no upright joint at all
            let lines: Vec<i32> = (0..tall as i32).filter(|z| (0..long).filter(|a| sheet.shade(*a as i64, *z as usize) == 0).count() * 10 > long * 9).collect();
            let mut spans = Vec::new();
            let mut from = 0;
            for line in lines.iter().copied().chain([tall as i32]) {
                if line > from {
                    let mut all: Vec<f64> = (from..line).flat_map(|z| joints.get(&z).cloned().unwrap_or_default()).filter(|a| away(*a)).collect();
                    all.sort_by(f64::total_cmp);
                    all.dedup_by(|a, b| (*a - *b).abs() < 0.75);
                    spans.push(all);
                }
                from = line + 1;
            }
            spans
        };
        assert!(courses.len() >= 4, "{} courses", courses.len());
        for pair in courses.windows(2) {
            for a in &pair[0] {
                let nearest = pair[1].iter().map(|b| (a - b).abs()).fold(f64::INFINITY, f64::min);
                assert!(nearest > 0.75, "horizontal {horizontal}: an upright joint at {a:.1} along lines up with one in the next course");
            }
        }
    }
}

/// A piece the joint falls through is laid whole on one side, where the
/// turn is gentle enough for it to run on within `RUN_ON_STEP`: of a wall
/// on a wide circle, few pieces are cut by a joint.
#[test]
fn stones_and_bricks_are_kept_whole_at_gentle_joints() {
    for style in ["cobblestone", "bricks"] {
        let (long, tall) = (1000, 12);
        let sheet = sheet_of(style, long, tall);
        let wall = Wall { path: circle(DVec2::ZERO, 150.0), closed: true, thick: 3, low: 0, high: tall as i32, start: 0.0, joints: Vec::new() };
        let parts = lay(&wall, &sheet, &laying(style, true));
        // each segment's pieces (a brick or stone's colour cells), by their sheet column: a cell's column from its place round the circle
        let mut owner: std::collections::HashMap<(i64, usize), usize> = Default::default();
        let (mut split, mut seen) = (0, 0);
        for (i, part) in parts.iter().enumerate() {
            for (b, shade) in part.bricks.iter().zip(&part.shades).filter(|(b, s)| **s != 0 && b.min[1] <= 1 && 1 < b.min[1] + b.ext[1]) {
                for x in b.min[0]..b.min[0] + b.ext[0] {
                    let middle = part.point(DVec3::new(x as f64 + 0.5, 1.5, 0.0));
                    let a = (middle.y.atan2(middle.x).rem_euclid(TAU) * 150.0).floor() as i64;
                    if !(10..(TAU * 150.0) as i64 - 10).contains(&a) {
                        continue;
                    }
                    for z in b.min[2]..b.min[2] + b.ext[2] {
                        let piece = sheet.piece_at(a, z as i64);
                        if piece == NONE || sheet.shade(a, z as usize) != *shade {
                            continue;
                        }
                        seen += 1;
                        if let Some(other) = owner.insert((piece as i64, 0), i) {
                            if other != i {
                                split += 1;
                            }
                        }
                    }
                }
            }
        }
        // (Round 2 ran pieces on until they stood half a cell off the next
        // face, and no stone here was cut. Now a piece runs on only as far
        // as it stands no more than `CORNER` off (the user found the half
        // cell steps ragged), so a stone whose joint falls far from its
        // middle is cut; the joints fall between pieces on every other
        // course, and few are.)
        let cells = seen;
        eprintln!("{style}: {split} cells of {cells} laid on another segment than the rest of their piece");
        assert!(split * 20 < cells,"{style}: {split} cells of {cells} laid on another segment than the rest of their piece");
    }
}

fn built(spec: &crate::spec::Spec) -> crate::spec::Built {
    crate::spec::build(spec).unwrap()
}

/// A theta maze in bricks or cobbles has its walls on turned grids, every
/// brick of them a cube: no ramp follows a ring wall's curve, and its own
/// grid holds its floor alone.
#[test]
fn a_theta_maze_has_no_ramps_in_its_walls() {
    use crate::spec::{Form, Spec};
    for (style, floor) in [("bricks", 0), ("cobblestone", 2)] {
        let maze = crate::maze::Maze { floor, ..crate::maze::Maze::default() };
        let spec = Spec { form: Form::Maze, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: 144.0, thick: 5.0, mosaic: Some(mosaic(style)), maze, ..Spec::default() };
        let built = built(&spec);
        assert!(built.turned.len() > 50, "{style}: {} grids", built.turned.len());
        let walls: Vec<&CellBrick> = built.turned.iter().flat_map(|p| &p.bricks).collect();
        assert!(walls.len() > 1000);
        assert!(walls.iter().all(|b| b.mask == CUBE && b.special == Special::NONE), "{style}: a wall brick is not a cube");
        // (the maze's own grid: its floor, and nothing above it)
        assert!(built.bricks.iter().all(|b| b.min[2] + b.ext[2] <= floor), "{style}: a brick on the maze's own grid stands above its floor");
        assert_eq!(built.bricks.is_empty(), floor == 0);
        // every grid is level: turned about the upright alone
        assert!(built.turned.iter().all(|p| (p.turn.z_axis - DVec3::Z).length() < 1e-9));
    }
}

/// No cell of a theta maze's walls is laid twice: no two of its parts share
/// area in a course, neither two segments of a ring wall nor a spoke and the
/// ring walls it meets (a spoke ran on through them to their far faces, and
/// the two showed through each other in stripes).
#[test]
fn no_two_parts_of_a_theta_maze_share_a_cell() {
    use crate::spec::{Form, Spec};
    for style in ["bricks", "cobblestone"] {
        let spec = Spec { form: Form::Maze, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: 144.0, thick: 5.0, mosaic: Some(mosaic(style)), ..Spec::default() };
        let parts = built(&spec).turned;
        let outlines: Vec<Vec<(Vec<DVec2>, (i32, i32), (DVec2, DVec2))>> = parts
            .iter()
            .map(|p| {
                p.bricks
                    .iter()
                    .map(|b| {
                        let (o, z) = outline(p, b);
                        let bx = o.iter().fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
                        (o, z, bx)
                    })
                    .collect()
            })
            .collect();
        let near = |a: &(DVec2, DVec2), b: &(DVec2, DVec2)| a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y;
        let mut pairs = 0;
        for i in 0..parts.len() {
            for j in i + 1..parts.len() {
                for (pa, za, ba) in &outlines[i] {
                    for (pb, zb, bb) in &outlines[j] {
                        if za.0 < zb.1 && zb.0 < za.1 && near(ba, bb) {
                            pairs += 1;
                            let common = shared_area(pa, pb);
                            assert!(common < 1e-4, "{style}: parts {i} and {j} share {common:.4} cells of area");
                        }
                    }
                }
            }
        }
        assert!(pairs > 100, "{style}: {pairs} pairs near each other");
    }
}

/// A spline drawn on the ground and standing taller than it is thick, an
/// arch's band and a circle's ring, in bricks or cobbles, are laid on
/// turned grids in cubes alone, and stand where their bands do: every
/// cell of every segment within a cell and a half of the band fitted the
/// usual way.
#[test]
fn a_band_standing_as_a_wall_is_laid_on_turned_grids() {
    use crate::curves::ArchType;
    use crate::spec::{Form, Spec};
    let spline = Spec { form: Form::Spline, points: vec![DVec3::new(-30.5, 0.5, 0.0), DVec3::new(-10.5, 20.5, 0.0), DVec3::new(10.5, -5.5, 0.0), DVec3::new(40.5, 10.5, 0.0)], thick: 4.0, depth: 16, ..Spec::default() };
    let arch = Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-20.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 0.5)], thick: 8.0, depth: 6, ..Spec::default() };
    let ring = Spec { form: Form::Circle, points: vec![DVec3::splat(0.5)], radius: 30.0, thick: 3.0, depth: 12, ..Spec::default() };
    for spec in [spline, arch, ring] {
        for style in ["bricks", "cobblestone"] {
            let walled = Spec { mosaic: Some(mosaic(style)), ..spec.clone() };
            let built = built(&walled);
            assert!(built.bricks.is_empty() && built.turned.len() > 4, "{:?} in {style}: {} grids, {} bricks on its own", spec.form, built.turned.len(), built.bricks.len());
            assert!(built.turned.iter().flat_map(|p| &p.bricks).all(|b| b.mask == CUBE));
            // where the plain band is
            let plain = built_plain(&spec);
            let cells: std::collections::HashSet<[i32; 3]> = plain.bricks.iter().flat_map(|b| (0..b.ext[0]).flat_map(move |x| (0..b.ext[1]).flat_map(move |y| (0..b.ext[2]).map(move |z| [b.min[0] + x, b.min[1] + y, b.min[2] + z])))).collect();
            let near = |p: DVec3| {
                let c = p.floor();
                (-1..=1).any(|dx| (-1..=1).any(|dy| (-1..=1).any(|dz| cells.contains(&[c.x as i32 + dx, c.y as i32 + dy, c.z as i32 + dz]))))
            };
            for part in &built.turned {
                for b in &part.bricks {
                    for corner in 0..8 {
                        let local = DVec3::new(b.min[0] as f64 + 0.5 + if corner & 1 == 1 { b.ext[0] as f64 - 1.0 } else { 0.0 }, b.min[1] as f64 + 0.5 + if corner & 2 == 2 { b.ext[1] as f64 - 1.0 } else { 0.0 }, b.min[2] as f64 + 0.5 + if corner & 4 == 4 { b.ext[2] as f64 - 1.0 } else { 0.0 });
                        assert!(near(part.point(local)), "{:?} in {style}: a cell at {:?} is off the band", spec.form, part.point(local));
                    }
                }
            }
        }
    }
}

/// An upright band is laid on turned grids only where it is at least as
/// thick as one brick or stone is long (`walled::piece_length`): an arch
/// of bricks of size 2 (8 long) 7 thick keeps its fit on its own grid, and
/// 8 thick is laid on turned grids; in cobbles of size 2 (stones 7 long),
/// 6 and 7 thick. A ring on the ground is a wall whatever its thickness,
/// where it stands taller than it is thick.
#[test]
fn an_upright_band_is_laid_on_turned_grids_only_when_thick() {
    use crate::curves::ArchType;
    use crate::spec::{Form, Spec};
    let arch = |thick: f64, style: &str| Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-30.5, 0.5, 0.5), DVec3::new(30.5, 0.5, 0.5)], thick, depth: 8, mosaic: Some(mosaic(style)), ..Spec::default() };
    for (style, thin, thick) in [("bricks", 7.0, 8.0), ("cobblestone", 6.0, 7.0)] {
        let (thin, thick) = (built(&arch(thin, style)), built(&arch(thick, style)));
        assert!(thin.turned.is_empty() && !thin.bricks.is_empty(), "{style}: a thin arch is on {} turned grids", thin.turned.len());
        assert!(thick.turned.len() > 4 && thick.bricks.is_empty(), "{style}: a thick arch is on {} turned grids, {} bricks on its own", thick.turned.len(), thick.bricks.len());
    }
    let ring = Spec { form: Form::Circle, points: vec![DVec3::splat(0.5)], radius: 30.0, thick: 2.0, depth: 12, mosaic: Some(mosaic("bricks")), ..Spec::default() };
    assert!(built(&ring).turned.len() > 4, "a thin ring wall is laid on turned grids");
}

fn built_plain(spec: &crate::spec::Spec) -> crate::spec::Built {
    built(spec)
}

/// A brick's cells in its grid at the face of a part that looks towards
/// the form's `w` = `face` (an upright band's front), as the part's own
/// columns and rows, with each cell's colour number: the cells a viewer
/// sees from in front, where a brick reaches that face.
fn front_cells(part: &Turned, w: usize, face: f64) -> std::collections::HashMap<(i32, i32), u8> {
    let mut cells = std::collections::HashMap::new();
    for (b, shade) in part.bricks.iter().zip(&part.shades) {
        // (the face the brick's low or high side in its grid's z stands at)
        let ends = [b.min[2], b.min[2] + b.ext[2]].map(|z| part.point(DVec3::new(b.min[0] as f64, b.min[1] as f64, z as f64))[w]);
        if ends.iter().any(|e| (e - face).abs() < 1e-6) {
            for x in b.min[0]..b.min[0] + b.ext[0] {
                for y in b.min[1]..b.min[1] + b.ext[1] {
                    cells.insert((x, y), *shade);
                }
            }
        }
    }
    cells
}

/// The pieces seen on a part's face: cells of one colour side by side,
/// mortar's (0) apart, as how broad each is along the grid (its broadest
/// row: a voussoir's rows step a cell in and out with its mitres) and how
/// many rows it spans across it.
fn face_pieces(cells: &std::collections::HashMap<(i32, i32), u8>) -> Vec<(i32, i32)> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (&start, &shade) in cells {
        if shade == 0 || !seen.insert(start) {
            continue;
        }
        let mut rows: std::collections::HashMap<i32, i32> = Default::default();
        let mut todo = vec![start];
        while let Some((x, y)) = todo.pop() {
            *rows.entry(y).or_default() += 1;
            for n in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if cells.get(&n) == Some(&shade) && seen.insert(n) {
                    todo.push(n);
                }
            }
        }
        out.push((*rows.values().max().unwrap(), rows.len() as i32));
    }
    out
}

/// A round arch 12 thick and 8 deep with its feet 61 apart, as the
/// pictures have it, in `style`: its parts, and its line in the plane of
/// its front (x and z), a point every hundredth of its half turn. Its line
/// is the half circle through its feet, or that moved half a cell to the
/// lattice where the band's edges would fall between lattice lines
/// (`spec::solid::lay_band`: down half a cell and stretched half a cell
/// apart, a half ellipse): of the two, the one the parts keep to.
fn thick_arch(style: &str) -> (Vec<Turned>, Vec<DVec2>) {
    use crate::curves::ArchType;
    use crate::spec::{Form, Spec};
    let spec = Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-30.5, 0.5, 0.5), DVec3::new(30.5, 0.5, 0.5)], thick: 12.0, depth: 8, mosaic: Some(mosaic(style)), ..Spec::default() };
    let parts = built(&spec).turned;
    assert!(parts.len() > 10, "{style}: the arch is on {} turned grids", parts.len());
    let half = |middle: DVec2, wide: f64, high: f64| (0..=2000).map(|k| middle + DVec2::new(wide * (PI * k as f64 / 2000.0).cos(), high * (PI * k as f64 / 2000.0).sin())).collect::<Vec<_>>();
    let corners: Vec<DVec2> = parts.iter().flat_map(|p| p.bricks.iter().flat_map(move |b| (0..4).map(move |c| p.point(DVec3::new((b.min[0] + if c & 1 == 1 { b.ext[0] } else { 0 }) as f64, (b.min[1] + if c & 2 == 2 { b.ext[1] } else { 0 }) as f64, b.min[2] as f64))))).map(|p| DVec2::new(p.x, p.z)).collect();
    let off = |line: &Vec<DVec2>| corners.iter().map(|c| (away(line, *c) - 6.0).max(0.0)).sum::<f64>();
    let line = [half(DVec2::new(0.0, 0.5), 30.5, 30.5), half(DVec2::ZERO, 31.0, 30.5)].into_iter().min_by(|a, b| off(a).total_cmp(&off(b))).unwrap();
    (parts, line)
}

use std::f64::consts::PI;

/// How far `p` is from a line given as points close together.
fn away(line: &[DVec2], p: DVec2) -> f64 {
    line.windows(2)
        .map(|s| {
            let d = s[1] - s[0];
            let t = ((p - s[0]).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            p.distance(s[0] + d * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// A thick arch reads as a brick or stone arch (the user, 2026-11-25, on
/// round 2's pictures, where each segment showed as one slab and cobbles
/// as radial stripes): no piece on its front is longer than a brick or
/// broader than a voussoir (a course or a stone, its mortar, and the cell
/// a voussoir widens by towards its extrados), nor more than about twice as
/// long as it is broad; no cell stands off the band's outline by more than
/// its chords leave and a cell's corner at a joint (a fifth of a cell
/// here); nothing shows through between its segments seen from the front;
/// and no two cells of different colours share any of the front face,
/// where they would show through each other in flickering stripes.
#[test]
fn a_thick_arch_reads_as_voussoirs_of_whole_bricks() {
    for (style, long, wide) in [("bricks", 8, 5), ("cobblestone", 8, 9)] {
        let (parts, line) = thick_arch(style);
        // the outline: every corner of every brick within the band, 6 either side of its line
        let mut off: f64 = 0.0;
        for p in &parts {
            for b in &p.bricks {
                for c in 0..8 {
                    let local = DVec3::new((b.min[0] + if c & 1 == 1 { b.ext[0] } else { 0 }) as f64, (b.min[1] + if c & 2 == 2 { b.ext[1] } else { 0 }) as f64, (b.min[2] + if c & 4 == 4 { b.ext[2] } else { 0 }) as f64);
                    let q = p.point(local);
                    off = off.max(away(&line, DVec2::new(q.x, q.z)) - 6.0);
                }
            }
        }
        // the pieces on the front (the least y any brick reaches), part by part
        let front = parts.iter().flat_map(|p| p.bricks.iter().flat_map(move |b| [b.min[2], b.min[2] + b.ext[2]].map(|z| p.point(DVec3::new(0.0, 0.0, z as f64)).y))).fold(f64::INFINITY, f64::min);
        let mut largest = (0, 0);
        let (mut pieces, mut bad) = (0, None);
        for p in &parts {
            for (a, b) in face_pieces(&front_cells(p, 1, front)) {
                let (big, small) = (a.max(b), a.min(b));
                if big * small > largest.0 * largest.1 {
                    largest = (big, small);
                }
                pieces += 1;
                if !(big <= long.max(wide) && a <= wide && b <= long && big <= 2 * small + 1) {
                    bad.get_or_insert((a, b));
                }
            }
        }
        assert!(pieces > 20, "{style}: {pieces} pieces on the front");
        // Seen from the front: every point of the band more than half a
        // cell in from its faces (the chords' own departure) is in some
        // cell, and no point of the front face is in two cells of different
        // colours. (Points along the line, each square to it.)
        let (mut holes, mut fights, mut samples) = (0, 0, 0);
        for i in 20..line.len() - 20 {
            let n = (line[i + 1] - line[i - 1]).normalize().perp();
            for k in 0..12 {
                let q = line[i] + n * (-5.4 + 10.8 * k as f64 / 11.0);
                let (mut hit, mut shade) = (false, None);
                for p in &parts {
                    let local = p.turn.transpose() * (DVec3::new(q.x, front + 0.5, q.y) - p.at);
                    for (b, s) in p.bricks.iter().zip(&p.shades) {
                        let inside = |k: usize| local[k] >= b.min[k] as f64 && local[k] < (b.min[k] + b.ext[k]) as f64;
                        if inside(0) && inside(1) {
                            hit = true;
                            if inside(2) {
                                if shade.is_some_and(|t| t != *s) {
                                    fights += 1;
                                }
                                shade = Some(*s);
                            }
                        }
                    }
                }
                samples += 1;
                holes += !hit as usize;
            }
        }
        eprintln!("{style}: {} grids, off the outline by {off:.3} at the most, largest piece on the front {largest:?}, {holes} of {samples} points seen through, {fights} in two colours", parts.len());
        assert!(bad.is_none(), "{style}: a piece {bad:?} on the arch's front (one is {long} long and {wide} broad at the most, and no more than about twice as long as broad)");
        assert!(off <= 0.2, "{style}: a cell stands {off:.3} off the band's outline");
        assert_eq!(holes, 0, "{style}: {holes} of {samples} points of the front seen through");
        assert_eq!(fights, 0, "{style}: {fights} of {samples} points of the front in two colours");
    }
}

/// At the joint between two neighbouring segments of a wall `thick` cells
/// through, course by course up to `tall`: how far a corner of either
/// stands out past the other's faces beyond the mitre (a step, where a
/// whole brick runs on past the joint or a row runs on past the mitre), and
/// how wide a slit between the two is seen through from face to face,
/// looking square to either segment or along the mitre.
fn joint_measures(a: &Turned, b: &Turned, thick: i32, tall: i32) -> (f64, f64) {
    let flat = |p: &Turned, x: f64, y: f64| p.point(DVec3::new(x, y, 0.0)).truncate();
    let (da, db) = (a.turn.x_axis.truncate(), b.turn.x_axis.truncate());
    // the joint: where the two middle lines cross
    let (pa, pb) = (flat(a, 0.0, thick as f64 / 2.0), flat(b, 0.0, thick as f64 / 2.0));
    let joint = pa + da * ((pb - pa).perp_dot(db) / da.perp_dot(db));
    let mitre = (da + db).normalize();
    let (mut step, mut slit): (f64, f64) = (0.0, 0.0);
    for z in a.bricks.iter().map(|c| c.min[2]).min().unwrap_or(0)..a.bricks.iter().map(|c| c.min[2]).min().unwrap_or(0) + tall {
        let course = |p: &Turned| p.bricks.iter().filter(move |c| c.min[2] <= z && z < c.min[2] + c.ext[2]).map(|c| [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| flat(p, (c.min[0] + i * c.ext[0]) as f64, (c.min[1] + j * c.ext[1]) as f64))).collect::<Vec<_>>();
        let (qa, qb) = (course(a), course(b));
        // a step: a corner of one side past the mitre standing out past the other's faces
        for (quads, other, ahead) in [(&qa, b, 1.0), (&qb, a, -1.0)] {
            let (y, right, left) = (other.turn.y_axis.truncate(), flat(other, 0.0, 0.0), flat(other, 0.0, thick as f64));
            for c in quads.iter().flatten().filter(|c| (**c - joint).dot(mitre) * ahead > 1e-9 && c.distance(joint) < 12.0) {
                step = step.max(-(*c - right).dot(y)).max((*c - left).dot(y));
            }
        }
        // a slit: a line of sight across the joint that meets no cell
        let near: Vec<&[DVec2; 4]> = qa.iter().chain(&qb).filter(|q| q.iter().any(|c| c.distance(joint) < 8.0)).collect();
        for look in [a.turn.y_axis.truncate(), b.turn.y_axis.truncate(), mitre.perp()] {
            let (mut open, mut run) = (0.0_f64, 0.0_f64);
            for k in -150..=150 {
                let o = joint + look.perp() * (k as f64 * 0.02);
                // (the line o + t look, clipped to each cell's outline: it meets the cell where some t is left)
                let meets = near.iter().any(|q| {
                    let (mut lo, mut hi) = (-20.0_f64, 20.0_f64);
                    for i in 0..4 {
                        let (p, r) = (q[i], q[(i + 1) % 4]);
                        let inward = (r - p).perp();
                        let (at, rate) = ((o - p).dot(inward), look.dot(inward));
                        if rate.abs() < 1e-12 {
                            if at < 0.0 {
                                return false;
                            }
                        } else if rate > 0.0 {
                            lo = lo.max(-at / rate);
                        } else {
                            hi = hi.min(-at / rate);
                        }
                    }
                    lo < hi
                });
                run = if meets { 0.0 } else { run + 0.02 };
                open = open.max(run);
            }
            slit = slit.max(open);
        }
    }
    (step, slit)
}

/// The walls of a theta maze sit flush (the user, 2026-11-25, where a
/// spoke meets a ring wall: "bricks jut out past the wall faces and over
/// the tops at uneven offsets"): at every joint of a ring wall no corner
/// stands out past the neighbouring segment's faces by more than `CORNER`;
/// no cell of a spoke, nor of a ring wall on its outer side (where its
/// chords lie within the circle), stands past the walls' outline
/// (`Layout::wall`), at a door's end of a wall or anywhere else, by more
/// than that; and every brick is within the walls' heights.
#[test]
fn the_walls_of_a_theta_maze_sit_flush() {
    use crate::spec::{Form, Spec};
    for style in ["bricks", "cobblestone"] {
        let spec = Spec { form: Form::Maze, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: 144.0, thick: 5.0, rise: Some(30.0), mosaic: Some(mosaic(style)), ..Spec::default() };
        let walls = crate::maze::walls::Walls::new(&spec.maze, spec.points[0], spec.radius, spec.thick, spec.rise, &spec.tree, true).unwrap();
        let (centre, gap) = (walls.layout.centre(), walls.layout.gap());
        let parts = built(&spec).turned;
        // (a spoke runs out from the middle: its grid's way is along the radius)
        let spoke = |p: &Turned| p.turn.x_axis.truncate().dot((p.point(DVec3::new(0.0, 2.5, 0.0)).truncate() - centre).normalize()).abs() > 0.9;
        let (mut worst, mut at) = (f64::NEG_INFINITY, DVec2::ZERO);
        for p in &parts {
            for b in &p.bricks {
                for c in 0..4 {
                    let q = p.point(DVec3::new((b.min[0] + if c & 1 == 1 { b.ext[0] } else { 0 }) as f64, (b.min[1] + if c & 2 == 2 { b.ext[1] } else { 0 }) as f64, 0.0)).truncate();
                    let r = (q - centre).length();
                    let outer = r >= (r / gap).round() * gap;
                    let out = walls.layout.wall(q);
                    if (spoke(p) || outer) && out > worst {
                        (worst, at) = (out, q);
                    }
                }
                assert!(b.min[2] >= 0 && b.min[2] + b.ext[2] <= 30, "{style}: a brick from {} to {} stands off the walls' heights", b.min[2], b.min[2] + b.ext[2]);
            }
        }
        // a spoke ends alike in every course, row by row: its top course is not ragged at the join
        for p in parts.iter().filter(|p| spoke(p)) {
            let ends = |z: i32| -> Vec<(i32, i32)> { (0..5).map(|y| p.bricks.iter().filter(|b| b.min[1] <= y && y < b.min[1] + b.ext[1] && b.min[2] <= z && z < b.min[2] + b.ext[2]).fold((i32::MAX, i32::MIN), |e, b| (e.0.min(b.min[0]), e.1.max(b.min[0] + b.ext[0])))).collect() };
            assert!((1..30).all(|z| ends(z) == ends(0)), "{style}: a spoke's ends step from course to course: {:?} against {:?}", (0..30).map(ends).find(|e| *e != ends(0)), ends(0));
        }
        // the joints of the ring walls: two parts one after the other, the one's end at the other's start
        let (mut step, mut joints): (f64, usize) = (0.0, 0);
        for pair in parts.windows(2).filter(|w| !spoke(&w[0]) && !spoke(&w[1])) {
            let end = |p: &Turned| p.point(DVec3::new(p.bricks.iter().map(|b| b.min[0] + b.ext[0]).max().unwrap() as f64, 2.5, 0.0)).truncate();
            let start = |p: &Turned| p.point(DVec3::new(p.bricks.iter().map(|b| b.min[0]).min().unwrap() as f64, 2.5, 0.0)).truncate();
            if end(&pair[0]).distance(start(&pair[1])) < 3.0 {
                step = step.max(joint_measures(&pair[0], &pair[1], 5, 30).0);
                joints += 1;
            }
        }
        eprintln!("{style}: a corner {worst:.3} past the walls' faces at the most, at {at:?} ({:.1} from the middle); a step of {step:.3} at the most at {joints} joints", (at - centre).length());
        assert!(joints > 100, "{style}: {joints} joints");
        // (`CORNER`, and the chords' own corners, which stand out past the circle by half the wall's thickness over the cosine of half the turn, less that half: under a tenth of a cell here)
        assert!(worst <= CORNER + 0.1, "{style}: a corner stands {worst:.3} past the walls' faces at {at:?}");
        assert!(step <= CORNER + 1e-6, "{style}: a corner stands {step:.3} past a neighbouring segment's face");
    }
}

/// At the bends of a winding wall (radius 8 and 60): no corner stands out
/// past the neighbouring segment's faces by more than `CORNER` (round 2's
/// stood out half a cell where whole bricks ran on past the joints), and
/// no slit is seen through between two segments' cells wider than whole
/// cells leave.
#[test]
fn steps_and_slits_at_a_bend_are_what_whole_cells_leave() {
    let (thick, tall) = (4, 24);
    let wall = Wall { path: winding(), closed: false, thick, low: 0, high: tall, start: 0.0, joints: Vec::new() };
    let parts = lay(&wall, &sheet_of("bricks", 600, tall as usize), &laying("bricks", true));
    let (mut step, mut slit): (f64, f64) = (0.0, 0.0);
    for pair in parts.windows(2) {
        let (s, t) = joint_measures(&pair[0], &pair[1], thick, tall);
        (step, slit) = (step.max(s), slit.max(t));
    }
    eprintln!("winding wall: {} segments, a step of {step:.3} and a slit of {slit:.3} at the most", parts.len());
    assert!(step <= CORNER + 1e-6, "a step of {step:.3}");
    // (Round 2's: a slit of 0.40 seen through. Whole cells on two grids at
    // an angle leave a wedge at every joint, and where the wedges of every
    // row line up one is seen through.)
    assert!(slit <= 0.3, "a slit of {slit:.3} seen through");
}
