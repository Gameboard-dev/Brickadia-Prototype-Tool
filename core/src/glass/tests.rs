use super::*;
use crate::curves::ArchType;
use crate::spec::build_with;
use std::collections::{HashMap, HashSet};

fn glazed(spec: Spec) -> Built {
    build_with(&Spec { glass: Some(spec.glass.unwrap_or(Glass::DEFAULT)), ..spec }, true, Threads::ONE).unwrap()
}

/// A hollow sphere of radius 30 with a wall 4 through, about a cell's middle.
fn ball(corners: i32) -> Spec {
    Spec { form: Form::Sphere, points: vec![DVec3::splat(0.5)], radius: 30.0, thick: 4.0, glass: Some(Glass { corners, ..Glass::DEFAULT }), ..Spec::default() }
}

fn dome(corners: i32) -> Spec {
    Spec { cut: Some((0.0, f64::INFINITY)), ..ball(corners) }
}

/// A round arch 41 across and 60 deep, its band 4 thick: a greenhouse.
fn greenhouse() -> Spec {
    Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-20.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 0.5)], thick: 4.0, depth: 60, glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// A box 80 long, 30 wide and 24 tall with walls 3 through: a glass room.
fn room() -> Spec {
    Spec { form: Form::Cube, points: vec![DVec3::new(0.0, 0.0, 12.0)], radius: 40.0, stretch: DVec3::new(1.0, 0.375, 0.3), thick: 3.0, glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// A solid box 61 by 3 by 41: one window, through its 3.
fn window() -> Spec {
    Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 30.5, stretch: DVec3::new(1.0, 3.0 / 61.0, 41.0 / 61.0), fill: true, glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// A round window of radius 20, standing up, 3 deep: a filled circle facing y.
fn rose() -> Spec {
    Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 20.0, depth: 3, fill: true, plane: 1, glass: Some(Glass::DEFAULT), ..Spec::default() }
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
    for (name, spec) in [("sphere", ball(6)), ("octagon dome", dome(8)), ("dome", dome(6)), ("greenhouse", greenhouse()), ("room", room()), ("window", window()), ("round window", rose())] {
        let built = glazed(spec);
        assert_eq!(built.shades.len(), built.bricks.len(), "{name}");
        assert!(built.shades.iter().all(|s| matches!(*s, FRAME | PANE)), "{name}");
        let panes = built.shades.iter().filter(|s| **s == PANE).count();
        assert!(panes > 0 && panes < built.bricks.len(), "{name}: {panes} panes of {}", built.bricks.len());
        // (and no cell is two bricks', frame and glass included)
        parts(&built);
    }
}

/// A glazed sphere or dome is cubes alone, the user's request
/// (2026-11-18): no ramp, wedge or corner piece on a bar's side or on its
/// own curved faces, at any size.
#[test]
fn a_glazed_sphere_is_cubes_alone() {
    let mut forms = vec![("sphere".to_string(), ball(6))];
    for corners in CORNERS {
        for radius in [5.0, 10.0, 30.0] {
            forms.push((format!("{corners}-cornered dome of radius {radius}"), Spec { radius, ..dome(corners) }));
        }
    }
    for (name, spec) in forms {
        let built = glazed(spec);
        let sloped = built.bricks.iter().filter(|b| b.mask != CUBE).count();
        assert_eq!(sloped, 0, "{name}: {sloped} of {} bricks are not cubes", built.bricks.len());
    }
}

/// A greenhouse and a round window keep the sloped pieces of their own
/// faces, as the user asked (2026-11-18), and a bar's sides stay steps of
/// whole cells: every brick that is not a cube lies on the form's own
/// surface. Across the face (x and z) that is within a cell of the frame's
/// faces or the pane's, measured from the form's curve: a greenhouse 9
/// thick has its frame's faces 4.5 either side of its curve and its pane's
/// 1, and a bar's side lies between, at least 1.75 from both. A round
/// window's frame has its outline, its curve, as its only sloped face, and
/// its glass none.
#[test]
fn an_arch_and_a_circle_slope_only_on_their_own_faces() {
    // (how far a place across the face is from the curve, a path of points)
    let from_curve = |path: &[DVec3], p: DVec2| {
        let flat = |v: DVec3| DVec2::new(v.x, v.z);
        path.windows(2).map(|w| {
            let (a, b) = (flat(w[0]), flat(w[1]));
            let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
            p.distance(a + (b - a) * t)
        }).fold(f64::INFINITY, f64::min)
    };
    let arch = glazed(Spec { thick: 9.0, ..greenhouse() });
    let window = glazed(Spec { depth: 7, ..rose() });
    // (the frame's face and the pane's, from the curve; the window's glass has none)
    for (name, built, faces) in [("greenhouse", &arch, [4.5, 1.0]), ("round window", &window, [0.0, f64::INFINITY])] {
        let mut sloped = 0;
        for (brick, &part) in built.bricks.iter().zip(&built.shades).filter(|(b, _)| b.mask != CUBE) {
            // (the cells its slope cuts: a ramp joined from ramps that run on is whole cells inside, and open air beyond its slope)
            for c in crate::occupied::cells(std::slice::from_ref(brick), &[]).into_iter().filter(|c| c.2 != crate::occupied::Part::Whole).map(|c| c.0) {
                let d = from_curve(&built.path, DVec2::new(c[0] as f64 + 0.5, c[2] as f64 + 0.5));
                let face = faces[(part == PANE) as usize];
                assert!((d - face).abs() <= 1.0, "{name}: a sloped {} cell at {c:?} is {d:.2} from the curve, off its face at {face}", if part == PANE { "glass" } else { "frame" });
                sloped += 1;
            }
        }
        assert!(sloped > 0, "{name}: no sloped faces");
    }
}

/// A box glazed as one window through a length of 1 or 2 is built a cell
/// deeper on each face, so that its pane is set into the frame on both
/// faces, as a round window's is (the user's request, 2026-11-18); and the
/// panel is told so.
#[test]
fn a_thin_window_is_held_to_three_through() {
    for (through, built_deep) in [(1, 3), (2, 4), (3, 3), (5, 5)] {
        // (a solid box 20 by `through` by 16; a stretch is never under 0.05, so a box of radius 10 is the largest that can be 1 through)
        let spec = Spec { radius: 10.0, points: vec![DVec3::new(0.5, 0.5, 8.5)], stretch: DVec3::new(1.0, through as f64 / 20.0, 0.8), ..window() };
        assert_eq!(held_deeper(&spec), through < LEAST_WINDOW, "{through} through");
        let at = parts(&glazed(spec));
        let slices = |part: u8| -> Vec<i32> {
            let mut ys: Vec<i32> = at.iter().filter(|(_, s)| **s == part).map(|(c, _)| c[1]).collect();
            ys.sort_unstable();
            ys.dedup();
            ys
        };
        let (frame, glass) = (slices(FRAME), slices(PANE));
        assert_eq!(frame.len(), built_deep, "{through} through: the frame's slices {frame:?}");
        assert_eq!(glass.len(), if built_deep % 2 == 1 { 1 } else { 2 }, "{through} through: the glass's slices {glass:?}");
        assert!(glass[0] > frame[0] && glass[0] - frame[0] == frame[frame.len() - 1] - glass[glass.len() - 1], "{through} through: the pane is not set in at the middle, {glass:?} in {frame:?}");
    }
    // (a round window asked for 2 is told; a dome never)
    assert!(held_deeper(&Spec { depth: 2, ..rose() }) && !held_deeper(&rose()) && !held_deeper(&dome(6)));
    // A box is a glass box where every side holds two walls and a gap: with walls of 3, a box 7 through and not 6
    for (through, boxed) in [(5, false), (6, false), (7, true)] {
        let spec = Spec { radius: 10.0, points: vec![DVec3::new(0.5, 0.5, 8.5)], stretch: DVec3::new(1.0, through as f64 / 20.0, 0.8), ..window() };
        assert_eq!(glass_box(&spec), boxed, "{through} through");
    }
    // and a glass box's walls are held to 3 as a window is, the panel told where its Thickness asks for less
    assert!(held_deeper(&glass_cube()) && held_deeper(&Spec { thick: 1.0, ..glass_cube() }) && !held_deeper(&Spec { thick: 3.0, ..glass_cube() }));
    assert_eq!(glazed(Spec { thick: 1.0, ..glass_cube() }).bricks, glazed(Spec { thick: 3.0, ..glass_cube() }).bricks);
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
                let starts = bars(len, bar, pane, LEAST_PANE).unwrap();
                let widths: Vec<i32> = starts.windows(2).map(|w| w[1] - w[0] - bar).collect();
                assert_eq!((starts[0], starts[starts.len() - 1] + bar), (0, len));
                if len >= LEAST_PANE + 2 * bar {
                    assert!(widths.iter().all(|w| (LEAST_PANE..=MOST_PANE).contains(w)), "len {len}, bar {bar}, pane {pane}: {widths:?}");
                }
                assert!(widths.iter().max().unwrap() - widths.iter().min().unwrap() <= 1, "len {len}: {widths:?}");
                let back: Vec<i32> = starts.iter().rev().map(|s| len - bar - s).collect();
                assert_eq!(starts, back, "len {len}, bar {bar}, pane {pane}");
            }
            assert!(bars(2 * bar, bar, pane, LEAST_PANE).is_none());
        }
    }
}

/// A window's panes are as wide and as tall as asked, each to within what
/// a whole number of them along its length allows, and its posts and
/// rails as wide as asked.
#[test]
fn a_window_has_panes_and_bars_of_the_sizes_asked() {
    let built = glazed(Spec { glass: Some(Glass { width: 10, height: 20, post: 3, rail: 1, ..Glass::DEFAULT }), ..window() });
    let mut wide: Vec<i32> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == PANE).map(|(b, _)| b.ext[0]).collect();
    let mut tall: Vec<i32> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == PANE).map(|(b, _)| b.ext[2]).collect();
    for sizes in [&mut wide, &mut tall] {
        sizes.sort_unstable();
        sizes.dedup();
    }
    // (61 long less a post is 58, which at 13 a pane and a post is 4 or 5 panes: 4 is 11 or 12 wide; 41 tall less a rail is 40, two panes of 19)
    assert!(wide.iter().all(|w| (9..=12).contains(w)), "{wide:?}");
    assert_eq!(tall, [19], "{tall:?}");
    // the bars across x are 3 wide: every column of frame along x is a multiple of... a post or the rim
    let posts = barred(61, 3, 10, LEAST_PANE);
    assert_eq!(posts.iter().filter(|b| **b).count() % 3, 0);
}

/// Each place on a dome's wall is glass or frame: looking out from the
/// middle in any direction above its rim, something is met. The frame is
/// one piece, every bar joined to the rest. And straight up there is a
/// pane, held by the frame round it, and not a bar or a hole.
#[test]
fn a_dome_is_closed_and_has_a_pane_at_the_top() {
    for corners in CORNERS {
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
        // the top: the highest cell straight over the middle is glass (for
        // triangles, a corner of the solid they are cut from is at the top,
        // where bars meet)
        let top = (0..40).rev().find_map(|z| at.get(&[0, 0, z])).copied();
        assert_eq!(top, Some(if corners == 3 { FRAME } else { PANE }), "{corners} corners");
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

/// A dome's bars are as wide as they are asked to be: the frame's bricks
/// fill within a twentieth of what the bars would fill built exactly.
#[test]
fn a_domes_bars_keep_their_width() {
    for corners in CORNERS {
        let (wrong, frame) = against_exact(&dome(corners));
        // (read here, where the dome's own bars can be asked: `how_much_frame` in core/examples/measure_core prints the rest of what glazing builds)
        println!("{corners} corners: {wrong:.0} samples wrong against frame and glass built exactly; the frame fills {:.0}, exactly {:.0}", frame[0], frame[1]);
        assert!((frame[0] - frame[1]).abs() < 0.05 * frame[1], "{corners} corners: the frame fills {:.0}, the bars {:.0}", frame[0], frame[1]);
    }
}

/// Each number of corners is its own tiling, by the edges of its windows:
/// at its fewest windows, the tetrahedron's 6 edges, the dodecahedron's
/// 30, the 120 of twelve pentagons and thirty hexagons, and the truncated
/// cube's 36; and the triangles cut finer.
#[test]
fn each_number_of_corners_is_its_own_tiling() {
    use tiling::Tiling;
    // (bars of 2, and windows asked as wide as they may be, so that each is at its fewest)
    for (corners, radius, edges) in [(3, 4.5, 6), (5, 8.0, 30), (6, 15.0, 120), (8, 22.0, 36)] {
        assert_eq!(tiling::corners_used(radius, 2.0, corners), corners, "{corners} corners at radius {radius}");
        assert_eq!(Tiling::new(radius, MOST_PANE, 2.0, corners).edges.len(), edges, "{corners} corners at radius {radius}");
    }
    // finer: the octahedron's 12 edges, then the icosahedron's 30 and 120
    assert_eq!(Tiling::new(9.0, 6, 2.0, 3).edges.len(), 12);
}

/// A dome too small for windows of the corners asked for has fewer: as
/// it shrinks, 8 corners become 6, then 5 and 3, never 4 or 7, each where
/// the one before would leave its smallest window under 6 across between
/// bars of 2 (at radii 21.3, 14.5 and 7.2). A number set in code that is
/// not offered is taken as the most offered below it.
#[test]
fn a_smaller_dome_has_windows_of_fewer_corners() {
    let used = |radius: f64, most: i32| tiling::corners_used(radius, 2.0, most);
    let at = |most: i32| [30.0, 21.4, 21.2, 18.0, 14.5, 14.4, 12.0, 7.3, 7.2, 6.0, 4.5, 2.0].map(|r| used(r, most));
    assert_eq!(at(8), [8, 8, 6, 6, 6, 5, 5, 5, 3, 3, 3, 3]);
    assert_eq!(at(6), [6, 6, 6, 6, 6, 5, 5, 5, 3, 3, 3, 3]);
    assert_eq!(at(5), [5, 5, 5, 5, 5, 5, 5, 5, 3, 3, 3, 3]);
    assert_eq!(at(3), [3; 12]);
    assert_eq!([2, 3, 4, 5, 6, 7, 8, 9].map(super::corners), [3, 3, 3, 5, 6, 6, 8, 8]);
    // and so says the form
    assert_eq!(corners_used(&Spec { radius: 12.0, ..dome(8) }), Some(5));
    assert_eq!(corners_used(&Spec { radius: 6.0, ..dome(8) }), Some(3));
    assert_eq!(corners_used(&greenhouse()), None);
}

/// A solid cube 30 on a side about the middle of a cell, glazed: the
/// Cube's usual state, which was one window with a single pane in the
/// middle until the user asked for "one independent glass inset for each
/// face of the cube. Six in total" (2026-11-18).
fn glass_cube() -> Spec {
    Spec { form: Form::Cube, points: vec![DVec3::new(0.0, 0.0, 15.0)], radius: 15.0, fill: true, glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// For each face of a glazed box, low x, high x, low y and so on, whether
/// it has glass. A glass cell belongs to the face it is nearest, which
/// [`a_glazed_box_is_a_hollow_box_of_six_glazed_faces`] checks is within
/// one wall of it.
fn glazed_faces(at: &HashMap<[i32; 3], u8>, lo: [i32; 3], hi: [i32; 3]) -> [bool; 6] {
    let mut faces = [false; 6];
    for (c, _) in at.iter().filter(|(_, s)| **s == PANE) {
        let (k, high) = (0..3).flat_map(|k| [(k, false), (k, true)]).min_by_key(|&(k, high)| if high { hi[k] - 1 - c[k] } else { c[k] - lo[k] }).unwrap();
        faces[2 * k + high as usize] = true;
    }
    faces
}

/// A glazed box is a hollow glass box, solid or not (the user's decision,
/// 2026-11-18): each of its six faces a wall with its own panes, the panes
/// set into the wall so that the frame stands proud of them inside and out,
/// and nothing inside. With a solid floor its bottom face is frame, and the
/// other five have glass.
#[test]
fn a_glazed_box_is_a_hollow_box_of_six_glazed_faces() {
    // (the cube 30 on a side, its Thickness 2 held to 3; and a long box 60 by 20 by 20, walls 4)
    let long = Spec { points: vec![DVec3::new(0.0, 0.0, 10.0)], radius: 30.0, stretch: DVec3::new(1.0, 1.0 / 3.0, 1.0 / 3.0), thick: 4.0, ..glass_cube() };
    for (name, spec, wall) in [("cube", glass_cube(), 3), ("long box", long, 4)] {
        assert!(glass_box(&spec), "{name}");
        // (whether it is filled makes no difference)
        let solid = glazed(spec.clone());
        let hollow = glazed(Spec { fill: false, ..spec.clone() });
        assert_eq!((&solid.bricks, &solid.shades), (&hollow.bricks, &hollow.shades), "{name}: solid and hollow glazed differently");
        for floor in [false, true] {
            let built = glazed(Spec { glass: Some(Glass { floor, ..Glass::DEFAULT }), ..spec.clone() });
            let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
            let at = parts(&built);
            // (how far in a cell is from the nearer face along each axis)
            let inward = |c: [i32; 3]| -> [i32; 3] { std::array::from_fn(|k| (c[k] - lo[k]).min(hi[k] - 1 - c[k])) };
            // nothing inside the walls
            assert!(at.keys().all(|&c| inward(c).iter().any(|&d| d < wall)), "{name}: a brick inside");
            // glass on six faces, or on all but the floor
            let faces = glazed_faces(&at, lo, hi);
            assert_eq!(faces, [true, true, true, true, !floor, true], "{name}, solid floor {floor}: the faces with glass (low x, high x, low y, high y, low z, high z)");
            for (&c, _) in at.iter().filter(|(_, s)| **s == PANE) {
                // every pane inset: on one face alone, off both its surfaces, with nothing beside it along the face's normal
                let d = inward(c);
                let k = (0..3).min_by_key(|&k| d[k]).unwrap();
                assert!((0..3).all(|j| j == k || d[j] >= wall), "{name}: glass on an edge at {c:?}");
                assert!(d[k] >= 1 && d[k] <= wall - 2, "{name}: glass on a surface of its wall at {c:?}");
                for step in [-1, 1] {
                    let mut next = c;
                    next[k] += step;
                    assert!(at.get(&next).is_none_or(|s| *s == PANE), "{name}: a pane at {c:?} not set in");
                }
                // and the frame beside it, across the face, is the wall's whole depth, so it stands proud of the pane on both faces
                let mut beside = c;
                while at.get(&beside) == Some(&PANE) {
                    beside[(k + 1) % 3] += 1;
                }
                let (outer, inwards) = if c[k] - lo[k] == d[k] { (lo[k], 1) } else { (hi[k] - 1, -1) };
                for t in 0..wall {
                    beside[k] = outer + inwards * t;
                    assert_eq!(at.get(&beside), Some(&FRAME), "{name}: the frame beside the pane at {c:?} is not the wall's whole depth");
                }
            }
        }
    }
}

/// A round window's pane is a sheet at the middle of its depth, thinner
/// than the frame, so that the rim, the rings, the spokes and the boss
/// stand proud of the glass on both faces (the user's request,
/// 2026-11-18). A circle asked to be 1 or 2 deep, where the pane would be
/// as thick as the frame, is built [`LEAST_WINDOW`] deep.
#[test]
fn a_round_window_has_its_pane_set_into_its_frame() {
    for depth in 1..=6 {
        let built = glazed(Spec { depth, ..rose() });
        let at = parts(&built);
        // (the slices through the depth, along y, that hold frame and that hold glass)
        let slices = |part: u8| -> Vec<i32> {
            let mut ys: Vec<i32> = at.iter().filter(|(_, s)| **s == part).map(|(c, _)| c[1]).collect();
            ys.sort_unstable();
            ys.dedup();
            ys
        };
        let (frame, glass) = (slices(FRAME), slices(PANE));
        let built_deep = depth.max(LEAST_WINDOW);
        assert_eq!(frame.len() as i32, built_deep, "depth {depth}: the frame's slices {frame:?}");
        assert_eq!(glass.len(), if built_deep % 2 == 1 { 1 } else { 2 }, "depth {depth}: the glass's slices {glass:?}");
        // as far in from both faces
        assert_eq!(glass[0] - frame[0], frame[frame.len() - 1] - glass[glass.len() - 1], "depth {depth}: the pane is off the middle, {glass:?} in {frame:?}");
        assert!(glass[0] > frame[0], "depth {depth}: the pane is not set in");
    }
}

/// A round window has its boss at the middle, glass round it, and a cross
/// of spokes: along both axes of its face, from the boss outwards, it is
/// frame through its whole depth.
#[test]
fn a_round_window_has_a_boss_and_spokes() {
    let built = glazed(rose());
    let at = parts(&built);
    // (the middle is cell 0 along x, and 20 along z; the window is cells -1 to 1 along y)
    for r in 0..18 {
        for (x, z) in [(r, 20), (-r, 20), (0, 20 + r), (0, 20 - r)] {
            assert_eq!(at.get(&[x, 0, z]), Some(&FRAME), "at {x}, {z}");
        }
    }
    // off the spokes, between the boss and the rim, there is glass
    assert!(at.iter().any(|(c, s)| *s == PANE && c[0] > 4 && c[2] > 24));
}

/// A sphere of any size has a frame: one too small for panes of the least
/// width has fewer, larger ones (twelve pentagons, or six octagons), with
/// bars between them and not only at a dome's rim.
#[test]
fn a_small_sphere_still_has_a_frame() {
    for radius in [4.5, 5.0, 7.0, 10.0] {
        for corners in [6, 8] {
            let small = glazed(Spec { radius, thick: 3.0, ..dome(corners) });
            // (the dome stands on 1, and its rim is a rail of 2: cells 1 and 2)
            let above_rim = small.bricks.iter().zip(&small.shades).filter(|(b, s)| **s == FRAME && b.min[2] >= 3).count();
            assert!(above_rim > 0, "radius {radius}, {corners} corners: no frame above the rim");
            assert!(small.shades.contains(&FRAME) && small.shades.contains(&PANE), "radius {radius}, {corners} corners");
        }
    }
}

/// Whether `turn`, a map of cells, carries a form's cells onto themselves,
/// each with its part, frame onto frame and glass onto glass. Cell by cell,
/// since the same cells joined into bricks another way are the same form;
/// and as a glazed form is cubes alone (`a_glazed_form_is_cubes_alone`), a
/// cell's place and part are all there is to compare.
fn carried(built: &Built, turn: impl Fn([i32; 3]) -> [i32; 3]) -> bool {
    let at = parts(built);
    // (a map of cells is one to one, so every cell carried onto one of the same part is the whole form carried onto itself)
    at.iter().all(|(c, s)| at.get(&turn(*c)) == Some(s))
}

/// Whether a form is its own mirror image across `axis`, about the middle
/// of its bricks' box.
fn mirrored(built: &Built, axis: usize) -> bool {
    let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
    carried(built, |mut c| {
        c[axis] = lo[axis] + hi[axis] - 1 - c[axis];
        c
    })
}

/// A form and its tiling's symmetries, where the lattice shares them, are
/// the glazed form's: each cell is decided by its middle alone, and the
/// middles of a cell and its image are images of each other. The domes
/// below stand about the middle of cell 0, so a mirror across x takes cell
/// x to cell -x.
///
/// Triangles, pentagons and hexagons are laid on a solid with a corner
/// straight up and one in the plane x = 0 (a tetrahedron, an octahedron or
/// an icosahedron), so each is its own mirror image across x. The
/// icosahedron's other upright mirror planes are at 36 degrees to that one
/// and the tetrahedron's at 60, angles the cubic lattice does not have. The octagons are laid on a cube, which has the lattice's own
/// symmetries: mirrors across x, across y and across the diagonal x = y. A
/// whole sphere of pentagons, hexagons or octagons is its own image
/// through its middle as well, since the icosahedron and the cube are.
#[test]
fn a_symmetric_form_is_glazed_symmetrically() {
    let across_x = |c: [i32; 3]| [-c[0], c[1], c[2]];
    let across_y = |c: [i32; 3]| [c[0], -c[1], c[2]];
    let diagonal = |c: [i32; 3]| [c[1], c[0], c[2]];
    let through = |c: [i32; 3]| c.map(|v| -v);
    for corners in CORNERS {
        for radius in [10.0, 30.0, 60.0] {
            let spec = Spec { radius, ..dome(corners) };
            let built = glazed(spec.clone());
            assert!(carried(&built, across_x), "{corners}-cornered dome of radius {radius} across x");
            // (a dome of radius 10 asked for octagons has pentagons)
            if corners_used(&spec) == Some(8) {
                assert!(carried(&built, across_y) && carried(&built, diagonal), "octagon dome of radius {radius} across y and x = y");
            }
        }
    }
    for corners in [5, 6, 8] {
        let built = glazed(ball(corners));
        assert!(carried(&built, across_x) && carried(&built, through), "{corners}-cornered sphere across x and through its middle");
    }
    // (a glass box across x, y and z; with a solid floor, not from top to bottom)
    for axis in 0..3 {
        assert!(mirrored(&glazed(room()), axis), "glass box across {axis}");
        assert!(mirrored(&glazed(glass_cube()), axis), "glass cube across {axis}");
    }
    let floored = glazed(Spec { glass: Some(Glass { floor: true, ..Glass::DEFAULT }), ..room() });
    assert!(mirrored(&floored, 0) && mirrored(&floored, 1) && !mirrored(&floored, 2));
    for axis in 0..3 {
        assert!(mirrored(&glazed(window()), axis), "window across {axis}");
    }
    // a greenhouse: along its depth, and from foot to foot
    assert!(mirrored(&glazed(greenhouse()), 1), "greenhouse along its depth");
    assert!(mirrored(&glazed(greenhouse()), 0), "greenhouse from foot to foot");
    // a round window: across its face both ways, and through its depth
    for axis in 0..3 {
        assert!(mirrored(&glazed(rose()), axis), "round window across {axis}");
    }
}

#[test]
fn glazing_is_the_same_every_time_and_on_any_number_of_threads() {
    for spec in [dome(6), dome(8), dome(3), greenhouse(), room(), rose()] {
        let once = build_with(&spec, true, Threads::ONE).unwrap();
        let again = build_with(&spec, true, Threads::forced(4)).unwrap();
        assert_eq!((&once.bricks, &once.shades), (&again.bricks, &again.shades), "{:?}", spec.form);
    }
}

/// Glass changes nothing on a form that does not take it.
#[test]
fn glass_on_another_form_changes_nothing() {
    let band = Spec { form: Form::Revolve, points: vec![DVec3::new(0.5, 0.5, 0.5), DVec3::new(6.5, 0.5, 6.5), DVec3::new(3.5, 0.5, 12.5)], thick: 3.0, ..Spec::default() };
    let plain = build_with(&band, true, Threads::ONE).unwrap();
    let glassy = build_with(&Spec { glass: Some(Glass::DEFAULT), ..band }, true, Threads::ONE).unwrap();
    assert_eq!((plain.bricks, plain.shades), (glassy.bricks, glassy.shades));
}

#[test]
fn glass_is_saved_and_read_back() {
    use crate::report::{parse_spec, spec_text};
    for glass in [Glass::DEFAULT, Glass { width: 40, height: 12, post: 1, rail: 3, corners: 8, frame: Bars::Poles, floor: true, ..Glass::DEFAULT }, Glass { kind: Kind::Stained, subject: Subject::Grisaille, piece: 12, lead: 3, colours: 4, border: 0, seed: 12345678901234567890, ..Glass::DEFAULT }, Glass { kind: Kind::Stained, subject: Subject::Geometric, pattern: Pattern::Striped, direction: Direction::Across, ..Glass::DEFAULT }, Glass { kind: Kind::Stained, subject: Subject::Grisaille, ..Glass::DEFAULT }, Glass { kind: Kind::Stained, subject: Subject::Cathedral, window: Window::Rose, ..Glass::DEFAULT }, Glass { kind: Kind::Stained, subject: Subject::Cathedral, lower_arches: 15, ..Glass::DEFAULT }, Glass { kind: Kind::Stained, subject: Subject::Rose, ..Glass::DEFAULT }, Glass { width: LEAST_PANE, height: MOST_PANE, post: MOST_FRAME, rail: LEAST_FRAME, corners: 3, frame: Bars::Blocks, floor: false, ..Glass::DEFAULT }, Glass { corners: 5, floor: true, ..Glass::DEFAULT }, Glass { kind: Kind::Stained, transparency: 9, ..Glass::DEFAULT }, Glass { transparency: 0, ..Glass::DEFAULT }] {
        let spec = Spec { glass: Some(glass), ..dome(6) };
        let text = spec_text(&spec);
        let frame = if glass.frame == Bars::Poles { "poles" } else { "blocks" };
        let kind = if glass.stained() { "stained" } else { "plain" };
        let subject = SUBJECTS.iter().find(|w| w.0 == glass.subject).unwrap().1;
        let pattern = PATTERNS.iter().find(|w| w.0 == glass.pattern).unwrap().1;
        let direction = DIRECTIONS.iter().find(|w| w.0 == glass.direction).unwrap().1;
        let window = WINDOWS.iter().find(|w| w.0 == glass.window).unwrap().1;
        assert!(text.contains(&format!("glass = {},{},{},{},{},{frame},{},{kind},{subject},{},{},{},{},{},{pattern},{direction},{window},{},{}
", glass.width, glass.height, glass.post, glass.rail, glass.corners, glass.floor as u8, glass.piece, glass.lead, glass.colours, glass.border, glass.seed, glass.lower_arches, glass.transparency)), "{text}");
        assert_eq!(parse_spec(&text).unwrap().glass, Some(glass));
    }
    // a form with none says nothing of it, so its save is as it was before glass
    assert!(!spec_text(&Spec::default()).contains("glass"));
    assert_eq!(parse_spec("glass = none").unwrap().glass, None);
    // left out, a value is as glass starts out; past its range, it is held to it
    assert_eq!(parse_spec("glass = 24").unwrap().glass, Some(Glass { width: 24, ..Glass::DEFAULT }));
    assert_eq!(parse_spec("glass = 1,200,9,0,1").unwrap().glass, Some(Glass { width: LEAST_PANE, height: MOST_PANE, post: MOST_FRAME, rail: LEAST_FRAME, corners: 3, frame: Bars::Blocks, floor: false, ..Glass::DEFAULT }));
    assert_eq!(parse_spec("glass = 16,16,2,2,9,poles").unwrap().glass, Some(Glass { corners: 8, frame: Bars::Poles, ..Glass::DEFAULT }));
    assert_eq!(parse_spec("glass = 16,16,2,2,6,blocks,1").unwrap().glass, Some(Glass { floor: true, ..Glass::DEFAULT }));
    // corners of 4 and 7, which the slider no longer offers, are refused, and the message says what may be
    for corners in [4, 7] {
        let refused = parse_spec(&format!("glass = 16,16,2,2,{corners}")).unwrap_err().to_string();
        assert!(refused.contains(&format!("corners is `{corners}`")) && refused.contains("`3`, `5`, `6` or `8`"), "{refused}");
    }
    assert!(parse_spec("glass = 16,16,2,2,6,beams").is_err() && parse_spec("glass = 16,16,2,2,6,blocks,yes").is_err() && parse_spec("glass = 16,16,2,2,6,blocks,1,1").is_err() && parse_spec("glass = clear").is_err());
    // A save from when the glass had a transparency, its sixth value
    // (2026-11-18, before it became the panes' alpha), is refused with a
    // message and not read as other glass: the number is no frame, and
    // with the frame and floor after it there is one value too many.
    for old in ["glass = 16,16,2,2,6,80", "glass = 16,16,2,2,6,80,blocks", "glass = 16,16,2,2,6,80,blocks,0"] {
        let refused = parse_spec(old).unwrap_err().to_string();
        assert!(refused.contains("glass"), "{old}: {refused}");
    }
}

#[test]
fn alpha_maps_to_intensity() {
    // the nearest tenth of the way from opaque to clear, whichever end of the game's scale is clear
    for alpha in 0..=255u8 {
        let clear = ((255.0 - alpha as f64) / 255.0 * 10.0).round() as u8;
        assert_eq!(tenths_clear(alpha), clear, "alpha {alpha}");
        assert_eq!(intensity(alpha), if CLEARER_AT_HIGHER { clear } else { 10 - clear }, "alpha {alpha}");
    }
    // eleven steps, each reached
    let steps: std::collections::HashSet<u8> = (0..=255u8).map(tenths_clear).collect();
    assert_eq!(steps.len(), 11);
    // as the user has it: 0 is opaque and 10 clear, so opaque is 0, the panes' usual 51 is 8 and none at all is 10;
    // and the alphas just under opaque are the first step, glass that is not seen through
    if CLEARER_AT_HIGHER {
        for (alpha, written) in [(255, 0), (254, 0), (243, 0), (242, 1), (128, 5), (51, 8), (0, 10)] {
            assert_eq!(intensity(alpha), written, "alpha {alpha}");
        }
    }
}

/// How many samples a dome's bricks get wrong against the dome as frame
/// and glass would be built exactly, in cells; and the frame's volume, as
/// built and as it would be exactly.
fn against_exact(spec: &Spec) -> (f64, [f64; 2]) {
    let spec = spec.snapped();
    let glass = spec.glass.unwrap().clamped();
    let built = sphere(&spec, glass, Threads::ONE).unwrap().finish(false, 80, Threads::ONE).0;
    let dome = Dome::new(&spec, glass).unwrap();
    let mut held: HashMap<[i32; 3], &crate::shapes::CellBrick> = HashMap::new();
    for b in &built.bricks {
        for c in b.cells() {
            held.insert(c, b);
        }
    }
    let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
    let (mut wrong, mut frame) = (0.0, [0.0; 2]);
    for z in lo[2] - 1..=hi[2] {
        for y in lo[1] - 1..=hi[1] {
            for x in lo[0] - 1..=hi[0] {
                let cell = Cell::at(DVec3::new(x as f64, y as f64, z as f64));
                let brick = held.get(&[x, y, z]);
                if brick.is_none() && dome.full(cell.middle) > CELL_REACH {
                    continue;
                }
                for p in cell.point {
                    let bar = dome.bar(p);
                    let (framed, glazed) = (dome.full(p) < 0.0 && bar < 0.0, dome.sheet(p) < 0.0 && bar >= 0.0);
                    let built = brick.is_some_and(|b| {
                        let t = [0, 1, 2].map(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64);
                        crate::shapes::inside_sampled(crate::shapes::shape_info(b.mask).unwrap(), t[0], t[1], t[2])
                    });
                    wrong += (built != (framed || glazed)) as u8 as f64 / 64.0;
                    frame[1] += framed as u8 as f64 / 64.0;
                }
            }
        }
    }
    frame[0] = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == FRAME).map(|(b, _)| b.volume()).sum();
    (wrong, frame)
}

/// A digest of every brick of a build, in the order built: FNV-1a over
/// each brick's shape, place and size. Two builds with the same digest and
/// count are, but for a collision, the same bricks.
fn digest(built: &Built) -> u64 {
    built.bricks.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| [b.mask as i32].iter().chain(&b.min).chain(&b.ext).fold(h, |h, v| (h ^ *v as u32 as u64).wrapping_mul(0x0100_0000_01b3)))
}

/// A box without glass is built as it was before a glazed box became a
/// hollow glass box (2026-11-18): only the glazed box was asked to change.
/// Pinned as the plain sphere is, by count and digest, from the build of
/// commit 88dadd9: a cube about 30 on a side, a long box 60 by 20 by 20
/// and a thin one 20 by 1 by 16, each solid and hollow.
#[test]
fn a_box_without_glass_is_unchanged() {
    // (name, solid; bricks and digest)
    let pinned = [
        ("cube", true, 1, 0x81d0bf0c64735f62),
        ("cube", false, 6, 0x1d17942908760a9f),
        ("long box", true, 1, 0xe45f44ad2c197e5a),
        ("long box", false, 6, 0x615a67c85200dc9f),
        ("thin box", true, 1, 0x327d34626482098d),
        ("thin box", false, 4, 0x45a4d6f3c71212a2),
    ];
    let mut got = Vec::new();
    for (name, middle, radius, stretch) in [("cube", DVec3::new(0.0, 0.0, 15.0), 15.0, DVec3::ONE), ("long box", DVec3::new(0.0, 0.0, 10.0), 30.0, DVec3::new(1.0, 1.0 / 3.0, 1.0 / 3.0)), ("thin box", DVec3::new(0.0, 0.5, 8.0), 10.0, DVec3::new(1.0, 0.05, 0.8))] {
        for fill in [true, false] {
            let spec = Spec { form: Form::Cube, points: vec![middle], radius, stretch, thick: 3.0, fill, glass: None, ..Spec::default() };
            let built = build_with(&spec, true, Threads::ONE).unwrap();
            got.push((name, fill, built.bricks.len(), digest(&built)));
        }
    }
    assert_eq!(got.as_slice(), pinned.as_slice());
}

/// A sphere without glass is built as it was before glazed spheres were
/// made of cubes alone (2026-11-18): the user asked that the plain sphere
/// and dome stay as they are. Each case is pinned by its brick count and a
/// digest of every brick (FNV-1a over its shape, place and size, in the
/// order built), taken from the build of commit 9960617. If the plain
/// sphere is changed on purpose, take the numbers again from that change.
#[test]
fn a_sphere_without_glass_is_unchanged() {
    // (radius, a dome, filled; bricks and digest)
    // (All taken again on 2026-11-21, when ramps that run on came to be
    // joined into one: each 2% to 12% fewer bricks, the radius 30 shell
    // 1,053 to 933, and every shape the same,
    // `a_sphere_without_glass_fills_the_room_it_did`.)
    let pinned = [
        (5.0, false, false, 234, 0xa0f63bd30b84b8f2),
        (5.0, true, false, 102, 0x852fba728971ae0f),
        (5.0, false, true, 209, 0xb4aaf738dfd9d4f3),
        (10.0, false, false, 694, 0xa8b2e869e1b736f2),
        (10.0, true, false, 324, 0x5eab36f681fb53c2),
        (10.0, false, true, 581, 0x6b1d2d22411374c0),
        (20.0, false, false, 525, 0x45611780b4d8ea5b),
        (20.0, true, false, 244, 0x131dbb09d46ca1eb),
        (20.0, false, true, 429, 0x58f5de53e295ab00),
        (30.0, false, false, 933, 0x60301c2ebe98446b),
        (30.0, true, false, 460, 0x1e07b3b4766a02e6),
        (30.0, false, true, 921, 0xf310de45cb2afa86),
        (60.0, false, false, 4569, 0xb37290263a7f3db4),
        (60.0, true, false, 2208, 0x891eaaeb68f99398),
        // (taken again on 2026-11-21, when bricks came to be as long as the
        // game allows: the solid sphere was 1,609 bricks where it was 1,689,
        // and its shape the same, `a_sphere_without_glass_fills_the_room_it_did`)
        (60.0, false, true, 1585, 0x4e1bd629ec4a6746),
    ];
    let mut got = Vec::new();
    for radius in [5.0, 10.0, 20.0, 30.0, 60.0] {
        for (cut, fill) in [(false, false), (true, false), (false, true)] {
            let spec = Spec { radius, cut: cut.then_some((0.0, f64::INFINITY)), fill, glass: None, ..ball(6) };
            let built = build_with(&spec, true, Threads::ONE).unwrap();
            got.push((radius, cut, fill, built.bricks.len(), digest(&built)));
        }
    }
    assert_eq!(got.as_slice(), pinned.as_slice());
}

/// The plain spheres of [`a_sphere_without_glass_is_unchanged`], each held
/// to the room its bricks fill, cell by cell (`occupied::digest`), and not
/// to the bricks: taken on 465de9a, before bricks came to be as long as the
/// game allows (2026-11-21), which changed the bricks and no shape.
fn plain_sphere_shapes() -> Vec<(f64, bool, bool, (usize, u64))> {
    let mut got = Vec::new();
    for radius in [5.0, 10.0, 20.0, 30.0, 60.0] {
        for (cut, fill) in [(false, false), (true, false), (false, true)] {
            let spec = Spec { radius, cut: cut.then_some((0.0, f64::INFINITY)), fill, glass: None, ..ball(6) };
            let built = build_with(&spec, true, Threads::ONE).unwrap();
            got.push((radius, cut, fill, crate::occupied::digest(&built.bricks, &built.shades)));
        }
    }
    got
}

#[test]
fn a_sphere_without_glass_fills_the_room_it_did() {
    assert_eq!(plain_sphere_shapes(), PLAIN_SPHERE_SHAPES);
}

const PLAIN_SPHERE_SHAPES: [(f64, bool, bool, (usize, u64)); 15] = [(5.0, false, false, (714, 681541590691319058)), (5.0, true, false, (315, 1535060077017055335)), (5.0, false, true, (739, 3956655873083744304)), (10.0, false, false, (4212, 17979067818334585449)), (10.0, true, false, (1988, 14542315063905258249)), (10.0, false, true, (4945, 16688661456582782607)), (20.0, false, false, (21580, 7099981270712236865)), (20.0, true, false, (10516, 12060411090856990049)), (20.0, false, true, (36953, 17275355856821406769)), (30.0, false, false, (55500, 9991663025589254977)), (30.0, true, false, (27412, 6854263925423655105)), (30.0, false, true, (121769, 10558889540330026267)), (60.0, false, false, (216088, 1585321107029919905)), (60.0, true, false, (107176, 552004786845967553)), (60.0, false, true, (936105, 3266473937290628889))];

/// An arched window: a round arch 41 across on legs to the ground, filled and glazed, 3 deep.
fn arched() -> Spec {
    Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-19.5, 0.5, 30.5), DVec3::new(20.5, 0.5, 30.5)], rise: Some(20.0), thick: 4.0, depth: 3, fill: true, legs: Some(crate::spec::Legs { ground: 0.0, ..crate::spec::Legs::default() }), glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// Plain glass is built as it was before stained glass was added as a
/// second kind of glass (2026-11-19): the user asked for Plain to stay
/// exactly as built. Pinned by count and digest from the build of commit
/// 3e7042d, on every glazed form: domes of hexagons and octagons, a whole
/// sphere, a greenhouse, a glass room, a box glazed as one window, a round
/// window, a glass cube and an arched window.
///
/// The arched window was pinned again on purpose when its stray glass was
/// fixed: cells just past its band's outer face, which no bar covered, had
/// been glass, thin sloped pieces on top of the frame. The rest are those
/// of commit 3e7042d still.
#[test]
fn plain_glass_is_unchanged() {
    let pinned = [
        ("dome", 2573, 0xaa971ef73fc6c56e),
        ("octagon dome", 2838, 0x18ca185d80e050d2),
        ("sphere", 3841, 0xff48bb98cc09e66b),
        // (the greenhouse and the arched window taken again on 2026-11-21,
        // when ramps that run on came to be joined into one: 525 to 467 and
        // 76 to 62 bricks, the shape the same, `plain_glass_fills_the_room_it_did`)
        ("greenhouse", 467, 0x4ddf8c1193f35b79),
        ("room", 51, 0xc02b658d31f44663),
        ("window", 23, 0x7035bac94245e246),
        ("round window", 215, 0x5ad80393c73f269),
        ("glass cube", 18, 0x10fc79cb093247f),
        // (re-pinned on purpose, 2026-11-19: plain glass had thin sloped pieces of glass on top of an arched window's band, and they are frame now; see `no_glass_lies_outside_a_glazed_arch`)
        // (and again, 2026-11-23: the box it was laid in cut its band's outer half, 62 to 71 bricks; see `an_arched_window_is_its_arch_at_any_thickness_and_glass`)
        ("arched window", 71, 0xc96ef1192d8ac6ef),
    ];
    let mut got = Vec::new();
    for (name, spec) in plain_glass_forms() {
        let built = glazed(spec);
        got.push((name, built.bricks.len(), digest(&built)));
    }
    assert_eq!(got.as_slice(), pinned.as_slice());
}

/// The glazed forms [`plain_glass_is_unchanged`] pins, by name.
fn plain_glass_forms() -> [(&'static str, Spec); 9] {
    [("dome", dome(6)), ("octagon dome", dome(8)), ("sphere", ball(5)), ("greenhouse", greenhouse()), ("room", room()), ("window", window()), ("round window", rose()), ("glass cube", glass_cube()), ("arched window", arched())]
}

/// The forms of [`plain_glass_is_unchanged`], each held to the room its
/// bricks fill in each colour number (frame, pane), cell by cell
/// (`occupied::digest`), and not to the bricks: taken before ramps that
/// run on came to be joined into one (2026-11-21), which changed the
/// bricks and no shape. The arched window taken again on 2026-11-23, its
/// band's outer half no longer cut by its box (4116 to 4371 cells).
#[test]
fn plain_glass_fills_the_room_it_did() {
    let got: Vec<(&str, (usize, u64))> = plain_glass_forms().into_iter().map(|(name, spec)| {
        let built = glazed(spec);
        (name, crate::occupied::digest(&built.bricks, &built.shades))
    }).collect();
    assert_eq!(got.as_slice(), PLAIN_GLASS_SHAPES.as_slice());
}

const PLAIN_GLASS_SHAPES: [(&str, (usize, u64)); 9] = [("dome", (12580, 3800734308076944761)), ("octagon dome", (13578, 2285503792921194306)), ("sphere", (22110, 531225539306574034)), ("greenhouse", (12480, 15906371384954678501)), ("room", (12480, 10400644213332797733)), ("window", (4005, 4940938543751307762)), ("round window", (2755, 4220957407898537512)), ("glass cube", (6264, 17169892415739073253)), ("arched window", (4371, 3080688752419632322))];

/// The same form's glass made stained, with `subject` and the usual
/// stained settings otherwise.
fn stained(spec: Spec, subject: Subject) -> Spec {
    let glass = spec.glass.unwrap_or(Glass::DEFAULT);
    Spec { glass: Some(Glass { kind: Kind::Stained, subject, ..glass }), ..spec }
}

/// A spline lying flat across y, through five points: a curved band 4
/// thick and 20 deep, glazed.
fn spline_band() -> Spec {
    Spec { form: Form::Spline, points: vec![DVec3::new(-30.5, 0.5, 0.5), DVec3::new(-15.5, 0.5, 18.5), DVec3::new(0.5, 0.5, 24.5), DVec3::new(15.5, 0.5, 18.5), DVec3::new(30.5, 0.5, 0.5)], thick: 4.0, depth: 20, glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// A closed spline lying flat across y, filled: a window of its outline,
/// about 50 across and 40 tall.
fn spline_window() -> Spec {
    Spec { form: Form::Spline, points: vec![DVec3::new(-25.5, 0.5, 0.5), DVec3::new(25.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 30.5), DVec3::new(0.5, 0.5, 40.5), DVec3::new(-20.5, 0.5, 30.5)], closed: true, fill: true, thick: 2.0, depth: 3, glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// The cells of a glazed form as `glass::lay` leaves them, before they are
/// joined into bricks, at the depth the build holds it to.
fn laid(spec: &Spec) -> Laid {
    let spec = Spec { depth: depth(spec), ..spec.snapped() };
    let solid = crate::spec::solid_of(&spec).unwrap();
    lay(&spec, &solid, Threads::ONE).expect("glazed")
}

/// Every form stained glass is offered on, at a size that takes a picture
/// where it can, and the subjects to try on each.
fn offered() -> Vec<(&'static str, Spec, Vec<Subject>)> {
    let pictures = vec![Subject::Geometric, Subject::Grisaille];
    vec![
        ("dome", dome(6), vec![Subject::Geometric]),
        ("octagon sphere", ball(8), vec![Subject::Geometric]),
        ("greenhouse", greenhouse(), vec![Subject::Geometric]),
        ("glass room", room(), pictures.clone()),
        ("glass cube", glass_cube(), pictures.clone()),
        ("box glazed as one window", window(), pictures.clone()),
        ("round window", rose(), pictures.clone()),
        ("round window of radius 12", Spec { radius: 12.0, ..rose() }, pictures.clone()),
        ("ring", Spec { fill: false, thick: 6.0, ..rose() }, vec![Subject::Geometric]),
        ("arched window", arched(), pictures.clone()),
        ("spline band", spline_band(), vec![Subject::Geometric]),
        ("spline window", spline_window(), pictures),
        // stripes, every way they run on each kind of face
        ("greenhouse striped along", striped(greenhouse(), Direction::Along), vec![Subject::Geometric]),
        ("greenhouse striped across", striped(greenhouse(), Direction::Across), vec![Subject::Geometric]),
        ("spline band striped across", striped(spline_band(), Direction::Across), vec![Subject::Geometric]),
        ("round window striped upright", striped(rose(), Direction::Along), vec![Subject::Geometric]),
        ("round window striped diagonally", striped(rose(), Direction::Diagonal), vec![Subject::Geometric]),
        ("arched window striped level", striped(arched(), Direction::Across), vec![Subject::Geometric]),
        ("glass room striped diagonally", striped(room(), Direction::Diagonal), vec![Subject::Geometric]),
        ("dome in rings", striped(dome(6), Direction::Along), vec![Subject::Geometric]),
    ]
}

/// The same form with its glass's pieces in stripes running `direction`.
fn striped(spec: Spec, direction: Direction) -> Spec {
    let glass = spec.glass.unwrap_or(Glass::DEFAULT);
    Spec { glass: Some(Glass { pattern: Pattern::Striped, direction, ..glass }), ..spec }
}

/// Stained glass keeps the plain form's outline and shapes (the user,
/// 2026-11-19: "textures shouldn't significantly alter form topology or
/// shape"). Laid cell by cell, a stained form and the plain one have the
/// same box, and differ only where a cell is lead or frame in one and glass
/// in the other: a cell that is frame in both, or glass in both, has the
/// same shape in both, and a cell built in one alone is frame there, which
/// stands proud of a pane where the other has glass. A window's outline,
/// its sloped cells, is the plain window's in every slice of its depth. On
/// a dome they are the same cells, frame for frame and pane for pane.
#[test]
fn stained_glass_keeps_the_plain_forms_outline_and_shapes() {
    for (name, spec, subjects) in offered() {
        let plain = laid(&spec);
        for subject in subjects {
            let spec = stained(spec.clone(), subject);
            let coloured = laid(&spec);
            assert_eq!((plain.min, plain.n), (coloured.min, coloured.n), "{name}, {subject:?}: another box");
            let mut glass = 0;
            let band = matches!(spec.form, Form::Arch(_) | Form::Spline) && !spec.fill;
            for i in 0..plain.shape.len() {
                let (a, b) = (plain.shape[i], coloured.shape[i]);
                let (frame_a, frame_b) = (plain.part[i] == FRAME, coloured.part[i] == FRAME);
                glass += (b != 0 && !frame_b) as usize;
                if a != 0 && b != 0 && frame_a == frame_b {
                    assert_eq!(a, b, "{name}, {subject:?}: cell {i} is shaped otherwise");
                } else if a != 0 && b == 0 {
                    assert!(frame_a, "{name}, {subject:?}: cell {i} is glass in plain glass and gone in stained");
                } else if a == 0 && b != 0 {
                    assert!(frame_b, "{name}, {subject:?}: cell {i} is glass in stained glass and empty in plain");
                }
                if spec.form == Form::Sphere {
                    assert_eq!((a, frame_a), (b, frame_b), "{name}: the stained dome's cell {i} is not the plain dome's");
                }
                // (a window's outline, its sloped cells, is the plain window's in every slice of its depth: a band's curved faces are its frame's or its pane's, which the colours choose between)
                if a != 0 && a != CUBE && !band {
                    assert_eq!(a, b, "{name}, {subject:?}: the outline's cell {i} is changed");
                }
            }
            assert!(glass > 0, "{name}, {subject:?}: no glass");
        }
    }
}

/// Lead runs round every colour, as in real stained glass: no two cells of
/// glass side by side are of different colours, on every offered form and
/// subject, but where one of them is a ramp stretched over a gentle slope;
/// and a stained form has glass of two colours at the least, and a picture
/// of four.
///
/// Shape first, a ramp stretched as plain glass stretches it is one colour,
/// its middle cell's, so on a gentle slope a lead line it crosses loses its
/// cells there and two colours touch. That is the price of keeping the
/// plain form's ramps (see `Laid::finish`); the lead is not thickened to
/// hide it. Run with `--nocapture`, the test says how often it happens.
#[test]
fn lead_runs_round_every_colour() {
    for (name, spec, subjects) in offered() {
        for subject in subjects {
            let built = glazed(stained(spec.clone(), subject));
            let at = parts(&built);
            // (the cells of the ramps stretched over a slope, each of which takes one colour over its whole run: shape first)
            let stretched: HashSet<[i32; 3]> = built.bricks.iter().filter(|b| crate::shapes::shape_info(b.mask).is_some_and(|i| i.kind == crate::shapes::Kind::Ramp && (0..3).any(|k| k != i.axis as usize && b.ext[k] > 1))).flat_map(|b| b.cells()).collect();
            let mut colours = HashSet::new();
            let (mut faces, mut touching) = (0, 0);
            for (c, &shade) in at.iter().filter(|(_, s)| **s != FRAME) {
                colours.insert(shade);
                for k in 0..3 {
                    let mut n = *c;
                    n[k] += 1;
                    if let Some(&other) = at.get(&n).filter(|o| **o != FRAME) {
                        faces += 1;
                        if other != shade {
                            touching += 1;
                            assert!(stretched.contains(c) || stretched.contains(&n), "{name}, {subject:?}: glass of colours {shade} and {other} meet at {c:?} with no lead between, and neither is a stretched ramp");
                        }
                    }
                }
            }
            if touching > 0 {
                println!("{name}, {subject:?}: {touching} of {faces} faces between two cells of glass are of two colours, each at a stretched ramp");
            }
            // (a picture in several, a grisaille in its white and yellow and a touch of colour; coloured pieces in two at the least, as a narrow ring's one band of pieces is, in two colours in turn)
            let least = match subject {
                Subject::Geometric => 2,
                Subject::Grisaille => 3,
                _ => 4,
            };
            assert!(colours.len() >= least, "{name}, {subject:?}: only the colours {colours:?}");
        }
    }
}

/// A box's faces are glazed in square pieces in a lead grid, quarries, and
/// not an irregular mosaic (the user, 2026-11-19): on a stained glass box
/// in coloured pieces, every patch of glass of one colour on a face is a
/// filled rectangle, and as near square as the face's length allows, its
/// sides within two of each other.
#[test]
fn a_stained_box_is_glazed_in_square_quarries() {
    for (name, spec) in [("glass cube", glass_cube()), ("glass room", room())] {
        let built = glazed(stained(spec, Subject::Geometric));
        let at = parts(&built);
        let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
        let mut seen = HashSet::new();
        let mut quarries = 0;
        for (&c, &shade) in at.iter().filter(|(_, s)| **s != FRAME) {
            if seen.contains(&c) {
                continue;
            }
            // (the face a glass cell is in is the one it is nearest; on it, the two axes across)
            let k = (0..3).min_by_key(|&k| (c[k] - lo[k]).min(hi[k] - 1 - c[k])).unwrap();
            let (a, b) = ((k + 1) % 3, (k + 2) % 3);
            // the patch: glass of this colour joined across the face, in this cell's layer
            let mut patch = vec![c];
            let mut stack = vec![c];
            seen.insert(c);
            while let Some(p) = stack.pop() {
                for (axis, d) in [(a, 1), (a, -1), (b, 1), (b, -1)] {
                    let mut n = p;
                    n[axis] += d;
                    if !seen.contains(&n) && at.get(&n) == Some(&shade) {
                        seen.insert(n);
                        patch.push(n);
                        stack.push(n);
                    }
                }
            }
            let span = |axis: usize| patch.iter().map(|p| p[axis]).max().unwrap() - patch.iter().map(|p| p[axis]).min().unwrap() + 1;
            let (wa, wb) = (span(a), span(b));
            assert_eq!(patch.len() as i32, wa * wb, "{name}: a patch of glass at {c:?} is not a rectangle");
            assert!((wa - wb).abs() <= 2, "{name}: a quarry at {c:?} is {wa} by {wb}");
            quarries += 1;
        }
        assert!(quarries >= 12, "{name}: {quarries} quarries");
    }
}

/// Round a curve the colour changes less often than along the straight
/// depth (the user, 2026-11-19: colour changes are kept from running across
/// a curve, "to maintain curvature"): on a stained greenhouse, walking the
/// glass round the arch meets under half the changes of colour per
/// microbrick that walking it along the depth does.
#[test]
fn a_greenhouse_changes_colour_less_round_its_curve_than_along_its_depth() {
    let built = glazed(stained(greenhouse(), Subject::Geometric));
    let at = parts(&built);
    // (changes of colour from each glass cell to the next of a line of them, in order)
    let changes = |line: &Vec<(f64, u8)>| {
        let mut line = line.clone();
        line.sort_by(|p, q| p.0.total_cmp(&q.0));
        line.windows(2).filter(|w| w[0].1 != w[1].1).count()
    };
    let mut along: HashMap<(i32, i32), Vec<(f64, u8)>> = HashMap::new();
    let mut round: HashMap<i32, Vec<(f64, u8)>> = HashMap::new();
    for (c, s) in at.iter().filter(|(_, s)| **s != FRAME) {
        along.entry((c[0], c[2])).or_default().push((c[1] as f64, *s));
        // (round the arch: by the angle about the middle of its feet, which stand at a height of 0.5)
        round.entry(c[1]).or_default().push(((c[2] as f64).atan2(c[0] as f64 + 0.5), *s));
    }
    let (depth, arc) = (60.0, std::f64::consts::PI * 20.5);
    let along_rate = along.values().map(changes).sum::<usize>() as f64 / (along.len() as f64 * depth);
    let round_rate = round.values().map(changes).sum::<usize>() as f64 / (round.len() as f64 * arc);
    assert!(along_rate > 0.0 && round_rate > 0.0, "{along_rate} {round_rate}");
    assert!(round_rate * 2.0 < along_rate, "round the curve {round_rate:.3} a microbrick, along the depth {along_rate:.3}");
}

/// A picture asked for where none can be drawn falls back to coloured
/// pieces, and the fallback sets the Subject to Geometric and says what
/// was built and why (the user's rule, 2026-11-19); a spline that cannot
/// be glazed has its glass taken off and says so. Where the picture can be
/// drawn, or Any is asked, nothing is said and nothing is changed.
#[test]
fn a_picture_where_none_can_be_drawn_falls_back_and_says_why() {
    let small = stained(Spec { radius: 8.0, ..rose() }, Subject::Grisaille);
    for (name, spec, says) in [("small round window", small, "at least 24"), ("dome", stained(dome(6), Subject::Grisaille), "geodesic"), ("greenhouse", stained(greenhouse(), Subject::Grisaille), "curve")] {
        let mut settled = spec.clone();
        let note = settle(&mut settled).unwrap_or_else(|| panic!("{name}: nothing said"));
        assert!(note.contains(says) && note.contains("Geometric"), "{name}: {note}");
        assert_eq!(settled.glass.map(|g| g.subject), Some(Subject::Geometric), "{name}");
        // (and settled once, it is built as it says and says nothing more)
        assert_eq!(settle(&mut settled.clone()), None, "{name}");
        assert_eq!(subject_used(&settled), Some(Subject::Geometric), "{name}");
    }
    for (name, spec) in [("round window", stained(rose(), Subject::Grisaille)), ("arched window", stained(arched(), Subject::Grisaille)), ("small round window, any", stained(Spec { radius: 8.0, ..rose() }, Subject::Any)), ("plain", Spec { radius: 8.0, ..rose() })] {
        let mut settled = spec.clone();
        assert_eq!(settle(&mut settled), None, "{name}");
        assert_eq!(settled.glass, spec.glass, "{name}");
    }
    // a round window of radius 12 is just large enough for a picture
    assert_eq!(subject_used(&stained(Spec { radius: 12.0, ..rose() }, Subject::Grisaille)), Some(Subject::Grisaille));
    // a spline out of its plane, or a round tube, cannot be glazed
    let mut tilted = spline_band();
    tilted.points[2].y += 3.0;
    for (name, mut spec) in [("tilted spline", tilted), ("spline tube", Spec { tube: true, ..spline_band() })] {
        let note = settle(&mut spec).unwrap_or_else(|| panic!("{name}: nothing said"));
        assert!(note.contains("without glass") && note.contains("none"), "{name}: {note}");
        assert_eq!(spec.glass, None, "{name}");
    }
}

/// A glass line that stops at the floor or before, as MCP may send one, is
/// plain glass, the rest as glass starts out; and a stained form's settings
/// are read from their places.
#[test]
fn a_short_glass_line_is_plain_glass() {
    use crate::report::parse_spec;
    for old in ["glass = 16,16,2,2,6,blocks,0", "glass = 20,12,1,3,8,poles,1", "glass = 24"] {
        let glass = parse_spec(old).unwrap().glass.unwrap();
        assert_eq!((glass.kind, glass.subject, glass.piece, glass.lead, glass.colours, glass.border, glass.seed), (Kind::Plain, Subject::Any, 8, 1, 6, 2, 1), "{old}");
    }
    let read = parse_spec("glass = 16,16,2,2,6,blocks,0,stained,grisaille,10,2,5,3,99").unwrap().glass.unwrap();
    assert_eq!((read.kind, read.subject, read.piece, read.lead, read.colours, read.border, read.seed), (Kind::Stained, Subject::Grisaille, 10, 2, 5, 3, 99));
    let striped = parse_spec("glass = 16,16,2,2,6,blocks,0,stained,geometric,10,2,5,3,99,striped,across").unwrap().glass.unwrap();
    assert_eq!((striped.subject, striped.pattern, striped.direction), (Subject::Geometric, Pattern::Striped, Direction::Across));
    assert!(parse_spec("glass = 16,16,2,2,6,blocks,0,stained,geometric,10,2,5,3,99,plaid").is_err());
    assert!(parse_spec("glass = 16,16,2,2,6,blocks,0,coloured").is_err() && parse_spec("glass = 16,16,2,2,6,blocks,0,stained,saint").is_err());
}

/// A spline lying flat is glazed: its band as a greenhouse, with frame and
/// glass, and its filled outline as a window, its pane at the middle of its
/// depth; and a large enough outline takes a picture when stained.
#[test]
fn a_flat_spline_is_glazed() {
    for (name, spec) in [("band", spline_band()), ("outline", spline_window())] {
        let built = glazed(spec.clone());
        let panes = built.shades.iter().filter(|s| **s == PANE).count();
        assert!(panes > 0 && panes < built.bricks.len(), "{name}: {panes} panes of {}", built.bricks.len());
    }
    let window = glazed(spline_window());
    let at = parts(&window);
    assert!(at.iter().filter(|(_, s)| **s == PANE).all(|(c, _)| c[1] == 0), "the outline's pane is off the middle of its depth");
    assert_eq!(subject_used(&stained(spline_window(), Subject::Grisaille)), Some(Subject::Grisaille));
}

/// A stained dome is the plain dome's frame and panes with each pane one
/// colour (the user, 2026-11-19: "the exact same algorithm as the glass but
/// would be coloured"), cell for cell (see
/// `stained_glass_keeps_the_plain_forms_outline_and_shapes`), in several
/// colours, and with no picture.
#[test]
fn a_stained_domes_panes_are_each_one_colour() {
    let built = glazed(stained(dome(6), Subject::Any));
    let colours: HashSet<u8> = built.shades.iter().filter(|s| **s != FRAME).copied().collect();
    assert!(colours.len() >= 4, "{colours:?}");
    assert_eq!(subject_used(&stained(dome(6), Subject::Any)), Some(Subject::Geometric));
}

/// No glass and no lead lies outside a glazed arch (the user, 2026-11-19:
/// "Some thin glass pieces are placed outside the arch, on top"). Every
/// arch type, three sizes, bands 2, 4 and 6 thick, with and without legs
/// and filled or not, plain and stained: every cell of the glazed arch is
/// one of the plain arch's own cells (its band and, filled, what the band
/// encloses) or beside one, where two fitters may differ by a cell on a
/// sloped face; and every cell of glass lies inside the glass's own part
/// of the arch, by its middle: a window's opening, or a greenhouse's band
/// (on whose curved faces a sloped cell's middle may lie a little out).
/// Before the fix a window's cells just past the band's outer face, which
/// no bar covered, were glass, a thin sloped piece on top of the frame.
#[test]
fn no_glass_lies_outside_a_glazed_arch() {
    let kinds = [ArchType::Round, ArchType::Pointed, ArchType::Triangular, ArchType::Elliptical, ArchType::Catenary, ArchType::Conic];
    let glasses = [Glass::DEFAULT, Glass { kind: Kind::Stained, subject: Subject::Geometric, ..Glass::DEFAULT }, Glass { kind: Kind::Stained, subject: Subject::Grisaille, ..Glass::DEFAULT }];
    for kind in kinds {
        for (half, rise) in [(20.5, None), (30.5, Some(12.0)), (12.5, Some(30.0))] {
            for thick in [2.0, 4.0, 6.0] {
                for (fill, legs) in [(false, false), (false, true), (true, true), (true, false)] {
                    let spec = Spec { form: Form::Arch(kind), points: vec![DVec3::new(-half, 0.5, 30.5), DVec3::new(half, 0.5, 30.5)], rise, thick, depth: 12, fill, legs: legs.then(|| crate::spec::Legs { ground: 0.0, ..crate::spec::Legs::default() }), glass: None, ..Spec::default() };
                    // the plain arch's own cells: its band, and what a filled one encloses (the cells its bricks fill, and not their boxes: a ramp joined from ramps that run on has open air in its box)
                    let mut own = HashSet::new();
                    for plain in [build_with(&spec, true, Threads::ONE).unwrap(), build_with(&Spec { fill: false, ..spec.clone() }, true, Threads::ONE).unwrap()] {
                        own.extend(crate::occupied::cells(&plain.bricks, &[]).into_iter().map(|c| c.0));
                    }
                    for glass in glasses {
                        let glazed_spec = Spec { glass: Some(glass), ..spec.clone() };
                        let name = format!("{kind:?} {half} wide, rise {rise:?}, {thick} thick, filled {fill}, legs {legs}, {:?} {:?}", glass.kind, glass.subject);
                        let glazed = build_with(&glazed_spec, true, Threads::ONE).unwrap();
                        let snapped = Spec { depth: depth(&glazed_spec), ..glazed_spec.snapped() };
                        let solid = crate::spec::solid_of(&snapped).unwrap();
                        // (how far outside the glass's own part a place in the arch's plane is: a window's opening, inside its band, or a greenhouse's band, on whose own curved faces a sloped cell's middle may lie up to half a cell's diagonal out)
                        let outside = |c: [i32; 3]| {
                            let p = DVec2::new(c[0] as f64 + 0.5, c[2] as f64 + 0.5);
                            match &solid {
                                Solid::Flat { region: Region::Both(_, fill), .. } => fill.eval(p),
                                Solid::Flat { region, .. } => region.eval(p) - CELL_REACH,
                                _ => f64::NEG_INFINITY,
                            }
                        };
                        for (b, &part) in glazed.bricks.iter().zip(&glazed.shades) {
                            for c in crate::occupied::cells(std::slice::from_ref(b), &[]).into_iter().map(|c| c.0) {
                                let near = (-1..=1).any(|dx| (-1..=1).any(|dz| own.contains(&[c[0] + dx, c[1], c[2] + dz])));
                                assert!(near, "{name}: a cell of part {part} at {c:?} is outside the arch");
                                if part != FRAME {
                                    assert!(outside(c) < 0.0, "{name}: glass at {c:?} lies {:.2} outside the arch's glass", outside(c));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Shape first (the user, 2026-11-19: "textures shouldn't significantly
/// alter form topology or shape"): a stained form's finished bricks,
/// stretched ramps and all, are the plain form's wherever the two kinds
/// give the same cells the same part, frame or glass. A brick of either
/// kind whose cells are all of one part in both kinds is the same brick in
/// the other kind: the same shape, and for a sloped brick the same place
/// and size across its slope, so a ramp stretched over three cells of a
/// gentle slope in plain glass is that ramp in stained glass too. Only the
/// colour may differ, and a ramp's length along its own prism (where ramps
/// side by side are joined into one) and how cubes are joined, neither of
/// which changes the form. Stretching a ramp only over cells of one colour,
/// as was done first, broke a long ramp on a gentle slope into one-cell
/// steps wherever a colour or a lead line crossed its run, and this test
/// failed on that.
///
/// Where the parts differ, frame in one and glass in the other, the bricks
/// differ by design: the frame is the wall's whole depth and the glass a
/// sheet at its middle. A ramp over such a cell and its neighbours may
/// then be stretched otherwise, and is not compared.
#[test]
fn a_stained_forms_ramps_are_the_plain_forms() {
    // (each cell's part, frame or glass, and its brick's shape: the mask, and for a sloped brick its place and size along every axis but a ramp's prism; and the cells of its brick across its slope there)
    let shapes = |built: &Built| {
        let mut at = HashMap::new();
        for (b, &part) in built.bricks.iter().zip(&built.shades) {
            let prism = crate::shapes::shape_info(b.mask).filter(|i| i.kind == crate::shapes::Kind::Ramp).map(|i| i.axis as usize);
            let across: Vec<(i32, i32)> = if b.mask == CUBE { Vec::new() } else { (0..3).filter(|k| Some(*k) != prism).map(|k| (b.min[k], b.ext[k])).collect() };
            let cells: Vec<[i32; 3]> = b.cells().collect();
            for c in &cells {
                // (the brick's cells across its slope at this cell: a ramp's in the cell's own slice of its prism)
                let slice: Vec<[i32; 3]> = cells.iter().filter(|d| prism.is_none_or(|k| d[k] == c[k])).copied().collect();
                at.insert(*c, (part == FRAME, b.mask, across.clone(), slice));
            }
        }
        at
    };
    for (name, spec, subjects) in offered() {
        let plain = shapes(&glazed(spec.clone()));
        for subject in subjects {
            let coloured = shapes(&glazed(stained(spec.clone(), subject)));
            // (whether a cell is of one part in both kinds)
            let alike = |c: &[i32; 3]| plain.get(c).zip(coloured.get(c)).is_some_and(|(a, b)| a.0 == b.0);
            let mut sloped = 0;
            for (c, was) in &plain {
                let Some(now) = coloured.get(c) else { continue };
                if was.3.iter().chain(&now.3).all(alike) {
                    assert_eq!((now.0, now.1, &now.2), (was.0, was.1, &was.2), "{name}, {subject:?}: the cell {c:?} is shaped otherwise in stained glass");
                    sloped += (was.1 != CUBE) as usize;
                }
            }
            assert!(sloped > 0 || matches!(spec.form, Form::Sphere | Form::Cube), "{name}, {subject:?}: no sloped cell compared");
        }
    }
}

/// Shape first, on any band and on columns: a stained greenhouse has the
/// plain greenhouse's frame, every cell of the plain one's frame frame and
/// shaped as it is in plain glass, and every cell the two kinds share as
/// glass shaped alike; and the stained kind's lead lies about the pane,
/// not in the wall. So on bands 4, 6 and 12 thick, and on piers and
/// columns of every order.
///
/// The lead was a rib or a purlin of the whole wall a piece apart, and a
/// thick band stood each strip of glass at the bottom of a slot as deep as
/// the frame is proud of the pane, hidden by the slot's walls at any slant
/// but straight down them (the user, 2026-11-20: a greenhouse made thick
/// enough for columns, stained, had its glass seen "at the midpoint
/// depth"). Each kind of stained greenhouse is tried: random pieces, and
/// stripes along and across its curve.
#[test]
fn a_stained_greenhouse_is_the_plain_ones_frame_on_any_band_and_on_columns() {
    use crate::pillar::ORDERS;
    // (no legs; and on legs, plain piers and each order of column)
    let columns = std::iter::once(None).chain(ORDERS.iter().map(|o| Some(o.0))).map(Some);
    let mut tried = 0;
    for (thick, depth, column) in [(4.0, 60, None), (6.0, 60, None), (12.0, 60, None), (12.0, 90, None)].into_iter().chain(columns.map(|c| (12.0, 90, c))) {
        let legs = column.map(|column| crate::spec::Legs { ground: 0.0, column, ..crate::spec::Legs::default() });
        let spec = Spec { points: vec![DVec3::new(-20.5, 0.5, 30.5), DVec3::new(20.5, 0.5, 30.5)], thick, depth, legs, ..greenhouse() };
        let plain = laid(&spec);
        for glass in [stained(spec.clone(), Subject::Geometric), striped(stained(spec.clone(), Subject::Geometric), Direction::Along), striped(stained(spec.clone(), Subject::Geometric), Direction::Across)] {
            let name = format!("{thick} thick, {depth} deep, on {column:?}, {:?}", glass.glass.map(|g| g.direction));
            let coloured = laid(&glass);
            assert_eq!((plain.min, plain.n), (coloured.min, coloured.n), "{name}: another box");
            let mut colours = HashSet::new();
            let [nx, ny, _] = plain.n;
            for i in 0..plain.shape.len() {
                let (a, b, frame_a, frame_b) = (plain.shape[i], coloured.shape[i], plain.part[i] == FRAME, coloured.part[i] == FRAME);
                if a != 0 && frame_a {
                    assert_eq!((b, frame_b), (a, true), "{name}: cell {i} of the plain frame is not the stained one's");
                }
                if a != 0 && b != 0 && !frame_a && !frame_b {
                    assert_eq!(a, b, "{name}: cell {i}, glass in both, is shaped otherwise");
                }
                if b != 0 && !frame_b {
                    colours.insert(coloured.part[i]);
                }
                // (the lead: in the roof, over the springing, no further from the band's middle than the pane's half and a cell, and the half cell a fitted face may reach)
                let c = [i % nx, i / nx % ny, i / (nx * ny)].map(|v| v as i32);
                let at = DVec2::new((plain.min[0] + c[0]) as f64 + 0.5, (plain.min[2] + c[2]) as f64 + 0.5);
                if b != 0 && frame_b && !(a != 0 && frame_a) && at.y > 31.0 {
                    let off = (at.distance(DVec2::new(0.0, 30.5)) - 20.5).abs();
                    assert!(off <= CURVED_PANE / 2.0 + LEAD_PROUD + 1.0, "{name}: lead at {at:?} stands {off:.2} off the band's middle");
                }
            }
            assert!(colours.len() >= 3, "{name}: {colours:?}");
            tried += 1;
        }
        // and built whole, on its legs, every cell one brick's
        parts(&glazed(stained(spec, Subject::Geometric)));
    }
    assert_eq!(tried, 3 * (4 + 1 + ORDERS.len()));
}

/// Diagonal stripes are for a flat window: asked for on a band, they are
/// set to Along with a note (the user, 2026-11-19); on a flat window they
/// stay. And a band asked for Any is striped along its curve, a dome in
/// random pieces.
#[test]
fn diagonal_stripes_on_a_curve_fall_back_to_along() {
    for spec in [greenhouse(), spline_band()] {
        let mut asked = striped(stained(spec, Subject::Geometric), Direction::Diagonal);
        let note = settle(&mut asked).expect("a note");
        assert!(note.contains("Along") && note.contains("curve"), "{note}");
        assert_eq!(asked.glass.map(|g| g.direction), Some(Direction::Along));
        assert_eq!(settle(&mut asked.clone()), None);
    }
    let mut flat = striped(stained(rose(), Subject::Geometric), Direction::Diagonal);
    assert_eq!(settle(&mut flat), None);
    assert_eq!(flat.glass.map(|g| g.direction), Some(Direction::Diagonal));
    assert_eq!(pattern_used(&stained(greenhouse(), Subject::Any)), Pattern::Striped);
    assert_eq!(pattern_used(&stained(dome(6), Subject::Any)), Pattern::Random);
    assert_eq!(pattern_used(&stained(rose(), Subject::Any)), Pattern::Random);
}

/// Striped, each stripe is one colour and the next another: on a flat
/// window, walking across the stripes meets a new colour at each lead line,
/// never the colour just left.
#[test]
fn neighbouring_stripes_are_never_one_colour() {
    for direction in [Direction::Along, Direction::Across, Direction::Diagonal] {
        let built = glazed(striped(stained(Spec { radius: 30.0, ..rose() }, Subject::Geometric), direction));
        let colours: HashSet<u8> = built.shades.iter().filter(|s| **s != FRAME).copied().collect();
        assert_eq!(colours.len(), Glass::DEFAULT.colours as usize, "{direction:?}: {colours:?}");
    }
    // (the order itself is tested in `stained::tests::stripes_use_every_colour_in_no_fixed_order`)
}

/// The fallbacks of 2026-11-20, each made and said (the user's rule: "If
/// it falls back, a clear fallback message must be shown and why, and it
/// must actually set the correct [setting]"): a ring glazed has its Fill
/// ticked, since a ring takes no glass; a frame of poles, not built yet,
/// is set to blocks; and both at once are both said, in one note.
#[test]
fn a_glazed_ring_is_filled_and_poles_are_blocks_and_each_says_why() {
    let ring = Spec { fill: false, thick: 6.0, ..rose() };
    let mut settled = ring.clone();
    let note = settle(&mut settled).expect("a ring glazed says nothing");
    assert!(settled.fill && note.contains("ring") && note.contains("Fill is ticked"), "{note}");
    assert_eq!(settle(&mut settled.clone()), None, "settled once, it says nothing more");
    let poles = Spec { glass: Some(Glass { frame: Bars::Poles, ..Glass::DEFAULT }), ..greenhouse() };
    let mut settled = poles.clone();
    let note = settle(&mut settled).expect("poles say nothing");
    assert_eq!(settled.glass.map(|g| g.frame), Some(Bars::Blocks));
    assert!(note.contains("poles") && note.contains("Blocks"), "{note}");
    // (built as blocks either way: the same bricks)
    assert_eq!(glazed(poles).bricks, glazed(greenhouse()).bricks);
    let mut both = Spec { glass: Some(Glass { frame: Bars::Poles, ..Glass::DEFAULT }), ..ring };
    let note = settle(&mut both).unwrap();
    assert!(note.contains("poles") && note.contains("ring") && both.fill && both.glass.map(|g| g.frame) == Some(Bars::Blocks), "{note}");
}

/// An arched window on columns (the user, 2026-11-20: "make it so windows
/// supports pillars, even when filled, but filled alone does not"): on
/// each order it builds, every cell one brick's; no glass lies outside the
/// opening between the columns' inner faces, so none is on or against a
/// column; the columns, plinths and imposts are frame; and stained glass
/// is the plain window's shape, cell for cell, where the two agree on what
/// a cell is.
#[test]
fn an_arched_window_stands_on_columns_of_every_order() {
    use crate::pillar::ORDERS;
    for (order, name) in ORDERS {
        let spec = Spec { thick: 8.0, depth: 6, legs: Some(crate::spec::Legs { ground: 0.0, impost: true, plinth: 3, column: Some(order) }), ..arched() };
        let (left, right, bottom) = crate::spec::window_opening(&Spec { depth: depth(&spec), ..spec.snapped() }).unwrap_or_else(|| panic!("{name}: no opening on columns"));
        assert!(left < right && bottom == 0.0, "{name}: {left} {right} {bottom}");
        for glass in [Glass::DEFAULT, Glass { kind: Kind::Stained, subject: Subject::Geometric, ..Glass::DEFAULT }] {
            let built = glazed(Spec { glass: Some(glass), ..spec.clone() });
            let at = parts(&built);
            // (the columns are there: frame reaching the ground under each foot, outside the opening)
            let low_frame = at.iter().filter(|(c, s)| **s == FRAME && c[2] == 5 && ((c[0] as f64) < left || c[0] as f64 >= right)).count();
            assert!(low_frame > 20, "{name}: no column at the foot ({low_frame} cells)");
            for (c, s) in &at {
                if *s != FRAME {
                    assert!(c[0] as f64 >= left && (c[0] as f64) < right, "{name}, {:?}: glass at {c:?} outside the opening {left}..{right}", glass.kind);
                }
            }
            // (and the glass reaches down between the columns, under the springing)
            assert!(at.iter().any(|(c, s)| *s != FRAME && c[2] < 20), "{name}, {:?}: no glass between the columns", glass.kind);
        }
        // stained, the plain window's shape
        let plain = laid(&spec);
        let coloured = laid(&stained(spec.clone(), Subject::Geometric));
        assert_eq!((plain.min, plain.n), (coloured.min, coloured.n), "{name}");
        for i in 0..plain.shape.len() {
            let (a, b, frame_a, frame_b) = (plain.shape[i], coloured.shape[i], plain.part[i] == FRAME, coloured.part[i] == FRAME);
            if a != 0 && b != 0 && frame_a == frame_b {
                assert_eq!(a, b, "{name}: cell {i} is shaped otherwise in stained glass");
            }
            // (a cell kept in one kind alone is frame there: a bar of the plain kind's, or lead, stands proud of the pane where the other's glass is set back)
            if a != 0 && b == 0 {
                assert!(frame_a, "{name}: cell {i} is glass in plain glass and gone in stained");
            } else if a == 0 && b != 0 {
                assert!(frame_b, "{name}: cell {i} is glass in stained glass and empty in plain");
            }
        }
    }
}

/// A filled arch of brick offers no columns, and a column asked of one (a
/// window's, its glass then taken off) is set to none with the reason, so
/// that what is said is what is built; a window keeps its column.
#[test]
fn a_filled_arch_without_glass_refuses_columns_and_says_why() {
    let legs = Some(crate::spec::Legs { ground: 0.0, impost: true, plinth: 0, column: Some(crate::pillar::Order::Tuscan) });
    let window = Spec { thick: 8.0, depth: 6, legs, ..arched() };
    let mut settled = window.clone();
    assert_eq!(crate::spec::settle_orders(&mut settled), None);
    assert!(crate::spec::takes_columns(&window));
    let mut wall = Spec { glass: None, ..window };
    assert!(crate::spec::no_columns(&wall).is_some_and(|why| why.contains("Glass")));
    let note = crate::spec::settle_orders(&mut wall).expect("a filled arch's column said nothing");
    assert!(note.contains("untick Fill") && note.contains("set to none"), "{note}");
    assert_eq!(wall.legs.and_then(|l| l.column), None);
}

/// An arched window is its arch's whole outline at any thickness and
/// under any glass (the user, 2026-11-23: "The arch loses its shapes and
/// becomes flat at the top when any glass texture is used"): the band and
/// all it encloses, every cell whose middle is inside it built; and every
/// kind of glass builds the same outline, cell for cell.
///
/// The box the window was laid in was padded as a fill's, a cell past the
/// band's middle line, and a band more than 2 thick reached past it and
/// was cut: a pointed arch 8 thick had a level row of twelve cubes three
/// cells under its point, and its sides were cut straight where the curve
/// leaves the piers, cubes where its ramps were. (That nothing is built
/// outside the outline is `no_glass_lies_outside_a_glazed_arch`.)
#[test]
fn an_arched_window_is_its_arch_at_any_thickness_and_glass() {
    let stained = |subject| Glass { kind: Kind::Stained, subject, ..Glass::DEFAULT };
    let glasses = [Glass::DEFAULT, stained(Subject::Geometric), stained(Subject::Cathedral), stained(Subject::Grisaille), stained(Subject::Rose), stained(Subject::Grisaille)];
    let kinds = [(ArchType::Pointed, None), (ArchType::Round, None), (ArchType::Elliptical, Some(18.0)), (ArchType::Triangular, None), (ArchType::Catenary, None), (ArchType::Conic, None)];
    for (kind, rise) in kinds {
        for thick in [2.0, 4.0, 8.0] {
            let arch = Spec { form: Form::Arch(kind), points: vec![DVec3::new(-30.5, 0.5, 60.5), DVec3::new(30.5, 0.5, 60.5)], rise, thick, depth: 3, fill: true, legs: Some(crate::spec::Legs { ground: 0.0, ..crate::spec::Legs::default() }), glass: Some(Glass::DEFAULT), ..Spec::default() };
            // (the outline: the cells, across x and up z, whose middles are inside the band or what it encloses)
            let solid = crate::spec::solid_of(&Spec { depth: depth(&arch), ..arch.snapped() }).unwrap();
            let Solid::Flat { region: region @ Region::Both(..), .. } = &solid else { panic!("{kind:?}: an arched window is not a band and its fill") };
            let inside: Vec<(i32, i32)> = (-50..50).flat_map(|x| (-5..140).map(move |z| (x, z))).filter(|(x, z)| region.eval(DVec2::new(*x as f64 + 0.5, *z as f64 + 0.5)) <= 0.0).collect();
            let mut first: Option<HashSet<(i32, i32)>> = None;
            for glass in glasses {
                let name = format!("{kind:?} {thick} thick, {:?} {:?}", glass.kind, glass.subject);
                let built = glazed(Spec { glass: Some(glass), ..arch.clone() });
                // (the cells built, seen from the front through the window's depth)
                let seen: HashSet<(i32, i32)> = crate::occupied::cells(&built.bricks, &[]).into_iter().map(|(c, ..)| (c[0], c[2])).collect();
                let missing: Vec<&(i32, i32)> = inside.iter().filter(|c| !seen.contains(c)).collect();
                assert!(missing.is_empty(), "{name}: {} cells of the outline are not built, the highest at {:?}", missing.len(), missing.iter().max_by_key(|c| c.1));
                match &first {
                    None => first = Some(seen),
                    Some(plain) => assert!(*plain == seen, "{name}: the outline is not plain glass's"),
                }
            }
        }
    }
}
