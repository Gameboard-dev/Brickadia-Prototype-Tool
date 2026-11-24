//! The Canvas laid on each form with a flat face: drawn from its picture
//! cell by cell, cut on the slant, built coarser with a note on a small
//! face, opaque or see-through with the same bricks, and offered only
//! where there is a flat face.

use super::picture::{least_across, likeness, Source, FAITHFUL};
use super::patches::MOST_DETAIL;
use super::pixels::Image;
use super::*;
use crate::par::Threads;
use crate::curves::ArchType;
use crate::spec::Spec;
use glam::DVec3;
use std::sync::Arc;

/// `spec` laid as a Canvas in Geometrize at Detail `detail`, drawn from
/// `image` (`w` pixels square) where it is given one.
fn on_canvas(mut spec: Spec, image: Option<(usize, Vec<u8>)>, detail: i32) -> Spec {
    spec.canvas = Some(Canvas { detail, style: Style::Geometrize, ..Canvas::DEFAULT });
    if let Some((w, rgb)) = image {
        let design = face_box(&spec).unwrap();
        spec.picture.source = Some(Arc::new(Source::new(Vec::new(), Image { w, h: w, rgb }, design, Source::covering(w, w, design), None)));
    }
    spec
}

/// A circle of radius `r`, facing Y, laid as a Canvas.
fn disc(r: f64, image: Option<(usize, Vec<u8>)>, detail: i32) -> Spec {
    on_canvas(Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, r + 0.5)], radius: r, depth: 3, fill: true, plane: 1, ..Spec::default() }, image, detail)
}

/// A box `r` each way from its middle along x and z and 1 through y.
fn slab(r: f64, image: Option<(usize, Vec<u8>)>) -> Spec {
    on_canvas(Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, r + 0.5)], radius: r, stretch: DVec3::new(1.0, 0.5 / r, 1.0), ..Spec::default() }, image, 16)
}

/// A filled round arch 60 across.
fn arch(image: Option<(usize, Vec<u8>)>) -> Spec {
    on_canvas(Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-29.5, 0.5, 0.5), DVec3::new(30.5, 0.5, 0.5)], thick: 4.0, depth: 3, fill: true, ..Spec::default() }, image, 16)
}

/// Four flat quarters of colour parted by a black cross on the
/// diagonals, `half` pixels each side of them, `w` pixels square, and a
/// white disc at the middle a fifth of it across.
fn quarters(w: usize, half: i64) -> Vec<u8> {
    let colours = [[200, 30, 40], [40, 80, 200], [240, 200, 40], [40, 160, 70]];
    let mut rgb = Vec::new();
    for y in 0..w {
        for x in 0..w {
            let (d, e) = (x as i64 - y as i64, x as i64 + y as i64 + 1 - w as i64);
            let r = (x as f64 + 0.5 - w as f64 / 2.0).hypot(y as f64 + 0.5 - w as f64 / 2.0);
            rgb.extend(if r < w as f64 / 10.0 { [235, 235, 225] } else if d.abs() < half || e.abs() < half { [10, 10, 10] } else { colours[(d > 0) as usize + 2 * (e > 0) as usize] });
        }
    }
    rgb
}

/// The sloped bricks of the picture a build has: sloped, with a colour of their own.
fn wedges(spec: &Spec) -> usize {
    let built = crate::spec::build(spec).unwrap();
    built.bricks.iter().zip(&built.colours).filter(|(b, t)| t.is_some() && b.mask != crate::shapes::CUBE).count()
}

/// The colours of a build's picture.
fn colours(spec: &Spec) -> std::collections::BTreeSet<[u8; 3]> {
    let built = crate::spec::build(spec).unwrap();
    assert_eq!(built.colours.len(), built.bricks.len());
    built.colours.iter().flatten().copied().collect()
}

/// A Canvas with a picture is drawn from it: the picture's four colours
/// and its black, each brick its own colour (not a palette's), the disc's
/// round edge cut on the slant as ramps of the colour either side, on the
/// Cube's side, the filled Arch and the Circle alike; without a picture
/// each is one blank colour.
#[test]
fn a_canvas_is_drawn_from_its_picture_on_a_box_an_arch_and_a_circle() {
    let picture = || Some((320, quarters(320, 8)));
    for (name, spec) in [("circle", disc(40.0, picture(), MOST_DETAIL - 4)), ("box", slab(40.0, picture())), ("arch", arch(picture()))] {
        let tints = colours(&spec);
        for c in [[200, 30, 40], [40, 80, 200], [240, 200, 40], [40, 160, 70]] {
            assert!(tints.iter().any(|t| (0..3).all(|k| (t[k] as i32 - c[k] as i32).abs() <= 2)), "{name}: {c:?} not among {} colours", tints.len());
        }
        assert!(wedges(&spec) >= 10, "{name}: {} wedges", wedges(&spec));
    }
    for (name, spec) in [("circle", disc(40.0, None, 16)), ("box", slab(40.0, None)), ("arch", arch(None))] {
        assert_eq!(colours(&spec), [BLANK].into(), "{name}");
    }
}

/// The user, 2026-11-23, of a window drawn from a picture in the editor:
/// "It only uses cubes". A round face is cut at every Depth (one of 1 or 2
/// is built three slices through), and so is each face of a box large
/// enough to be hollow, where a slant's sides are one slice each.
#[test]
fn a_canvas_of_any_depth_and_a_hollow_box_are_cut_on_the_slant() {
    for depth in [1, 2, 3, 4] {
        let spec = Spec { depth, ..disc(40.0, Some((320, quarters(320, 8))), 16) };
        assert!(wedges(&spec) >= 10, "depth {depth}: {} wedges", wedges(&spec));
    }
    let cube = on_canvas(Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 40.5)], radius: 40.0, ..Spec::default() }, Some((320, quarters(320, 8))), 16);
    assert!(wedges(&cube) >= 10, "a hollow box: {} wedges", wedges(&cube));
}

/// Transparency changes no brick: at 0 the picture is opaque, from 1 the
/// game's glass, the same bricks either way (the editor colours them, see
/// [`alpha`]).
#[test]
fn transparency_changes_no_brick_and_zero_is_opaque() {
    let opaque = disc(30.0, Some((320, quarters(320, 8))), 16);
    let clear = Spec { canvas: Some(Canvas { transparency: 7, ..opaque.canvas.unwrap() }), ..opaque.clone() };
    let (a, b) = (crate::spec::build(&opaque).unwrap(), crate::spec::build(&clear).unwrap());
    assert_eq!((a.bricks, a.shades, a.colours), (b.bricks, b.shades, b.colours));
    assert_eq!(alpha(0), 255);
    assert!((1..=10).all(|t| alpha(t) < 255 && alpha(t) == crate::glass::alpha_clear(t)));
    assert!(alpha(10) < alpha(1));
}

/// A Canvas is offered where there is a flat face, never on a sphere; a
/// form that has none as it stands is set to what is built and said so.
#[test]
fn a_canvas_goes_only_on_flat_faces_and_says_so_where_there_is_none() {
    assert!(!offered(Form::Sphere));
    assert!([Form::Cube, Form::Circle, Form::Arch(ArchType::Round), Form::Spline].into_iter().all(offered));
    let sphere = on_canvas(Spec { form: Form::Sphere, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 20.0, ..Spec::default() }, None, 16);
    assert!(glazed(&sphere).is_none());
    assert_eq!(crate::spec::build(&sphere).unwrap().colours.len(), 0);
    let mut band = Spec { fill: false, ..arch(Some((320, quarters(320, 8)))) };
    let note = settle(&mut band).expect("a note");
    assert!(band.canvas.is_none() && band.picture.source.is_some(), "the Canvas off, the picture kept");
    assert!(note.contains("Texture is set to none") && note.contains("Tick Fill"), "{note}");
    let mut ring = Spec { fill: false, ..disc(30.0, None, 16) };
    assert!(settle(&mut ring).is_some_and(|n| n.contains("Fill is ticked")) && ring.fill && ring.canvas.is_some());
    assert_eq!(settle(&mut disc(30.0, None, 16)), None);
}

/// A picture too fine for its face is built all the same, coarser (the
/// user, 2026-11-23: "Why not let lower microbricks across load the
/// picture regardless and just load it at reduced resolution"): under the
/// least size across its likeness asks for, the face is drawn from the
/// picture, and the notice says the issue, what it means and what to set
/// for the full picture, once the size has been found behind the window;
/// at that size there is none. A picture of large flat shapes needs a
/// smaller face than one of fine stripes.
#[test]
fn a_canvas_too_small_for_its_picture_is_built_coarser_with_a_notice_saying_what_to_set() {
    let fine: Vec<u8> = (0..320 * 320).flat_map(|i| if (i % 320 / 3 + i / 320 / 3) % 2 == 0 { [250, 240, 230] } else { [20, 30, 120] }).collect();
    let source = Source::new(Vec::new(), Image { w: 320, h: 320, rgb: fine.clone() }, [40, 40], [40, 40], None);
    let bold = Source::new(Vec::new(), Image { w: 320, h: 320, rgb: quarters(320, 8) }, [40, 40], [40, 40], None);
    let (need_fine, need_bold) = (least_across(&source, [40, 40], Threads::forced(3)), least_across(&bold, [40, 40], Threads::ONE));
    // (the same size however many threads measure ahead)
    let again = Source::new(Vec::new(), source.image.clone(), [40, 40], [40, 40], None);
    assert_eq!(least_across(&again, [40, 40], Threads::ONE), need_fine);
    assert!(need_bold < need_fine, "bold shapes need {need_bold}, fine stripes {need_fine}");
    assert!(likeness(&source, [need_fine, need_fine]) >= FAITHFUL && likeness(&source, [need_fine - 1, need_fine - 1]) < FAITHFUL);
    let mut small = disc(30.0, Some((320, fine.clone())), 16);
    assert_eq!(settle(&mut small), None);
    // (the size is found behind the window: until it is, no notice and nothing held up)
    let mut needs = picture_needs(&small);
    for _ in 0..2000 {
        if needs.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        needs = picture_needs(&small);
    }
    assert_eq!(needs, Some(need_fine));
    let note = picture_notice(&small).expect("a notice");
    assert!(note.starts_with("This face is 61 across; the picture keeps all its shapes from ") && note.contains("so finer shapes and lines merge") && note.contains("Set Radius to") && note.ends_with("for the full picture."), "{note}");
    // (the face is drawn from its picture: each brick its own colour)
    assert!(crate::spec::build(&small).unwrap().colours.iter().flatten().count() > 0);
    // (the radius the notice gives is large enough)
    let r: f64 = note.split("Set Radius to ").nth(1).and_then(|r| r.split(" or more").next()).and_then(|r| r.parse().ok()).unwrap();
    let grown = disc(r, Some((320, fine)), 16);
    let _ = least_across(grown.picture.source.as_ref().unwrap(), face_box(&grown).unwrap(), Threads::ONE);
    assert_eq!(picture_notice(&grown), None);
}

/// A round face's rim ends level at each of its four compass points, in a
/// run of whole cubes either side of the axis, and not in the tent of two
/// ramps a cell high that stood out there (canvas93's pictures): at a whole
/// radius about a cell's middle, where the edge crosses the end cells'
/// upper half, at radii where it crosses their lower half or near their
/// far side, and about a lattice point, without a picture and with one.
/// (Plain and stained round windows have the same tent, and are left as
/// built: the user asked that Plain stay exactly so.)
#[test]
fn a_round_face_ends_level_at_its_four_compass_points() {
    for (x, radius) in [(0.5, 40.0), (0.5, 39.8), (0.5, 40.3), (0.5, 25.0), (0.0, 30.0), (0.0, 29.6)] {
        for drawn in [false, true] {
            let mut spec = Spec { form: Form::Circle, points: vec![DVec3::new(x, 0.5, radius + x)], radius, depth: 3, fill: true, plane: 1, ..Spec::default() };
            spec = on_canvas(spec, drawn.then(|| (320, quarters(320, 8))), 16);
            let built = crate::spec::build(&spec).unwrap();
            // (what holds each cell of the middle slice, across x and up z: whether it is a whole cube)
            let mut cells = std::collections::HashMap::new();
            for b in built.bricks.iter().filter(|b| b.min[1] <= 0 && 0 < b.min[1] + b.ext[1]) {
                for u in b.min[0]..b.min[0] + b.ext[0] {
                    for v in b.min[2]..b.min[2] + b.ext[2] {
                        cells.insert((u, v), b.mask == crate::shapes::CUBE);
                    }
                }
            }
            let middle = [x.floor() as i32, (radius + x).floor() as i32];
            for (a, s) in [(0usize, 1i32), (0, -1), (1, 1), (1, -1)] {
                let at = |along: i32, across: i32| if a == 0 { (along, across) } else { (across, along) };
                let end = (0..200).map(|t| middle[a] + s * t).take_while(|&k| cells.contains_key(&at(k, middle[1 - a]))).last().unwrap();
                let row: Vec<Option<&bool>> = (-1..=1).map(|d| cells.get(&at(end, middle[1 - a] + d))).collect();
                assert!(row.iter().all(|c| c == &Some(&true)), "radius {radius} about x {x}, a picture {drawn}: the end along axis {a} way {s}, at {end}, is not a level run of cubes: {row:?}");
            }
        }
    }
}

/// How many of `built`'s bricks hold the place `p` (in cells).
fn holding(built: &crate::spec::Built, p: [f64; 3]) -> usize {
    built.bricks.iter().filter(|b| (0..3).all(|k| b.min[k] as f64 <= p[k] && p[k] < (b.min[k] + b.ext[k]) as f64)).filter(|b| {
        let l: [f64; 3] = std::array::from_fn(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64);
        b.mask == crate::shapes::CUBE || crate::shapes::shape_info(b.mask).is_some_and(|info| crate::shapes::inside_shape(info, l[0], l[1], l[2]))
    }).count()
}

/// The places of each slice of `built`'s picture across y, by the slice:
/// every brick of the picture one slice through.
fn picture_slices(built: &crate::spec::Built, name: &str) -> std::collections::BTreeMap<i32, Vec<crate::shapes::CellBrick>> {
    let mut slices: std::collections::BTreeMap<i32, Vec<crate::shapes::CellBrick>> = std::collections::BTreeMap::new();
    for (b, _) in built.bricks.iter().zip(&built.colours).filter(|(_, c)| c.is_some()) {
        assert_eq!(b.ext[1], 1, "{name}: a brick of the picture more than one slice through: {b:?}");
        slices.entry(b.min[1]).or_default().push(*b);
    }
    slices
}

/// Each place of the slice `y` of the picture `painted` between its first
/// and last cell along a row (x along, z up) is held by exactly one brick
/// of `built`, the two ramps of a cut cell together.
fn assert_flush(built: &crate::spec::Built, painted: &[crate::shapes::CellBrick], y: i32, name: &str) {
    let mut rows: std::collections::BTreeMap<i32, (i32, i32)> = std::collections::BTreeMap::new();
    for b in painted {
        for z in b.min[2]..b.min[2] + b.ext[2] {
            let r = rows.entry(z).or_insert((i32::MAX, i32::MIN));
            *r = (r.0.min(b.min[0]), r.1.max(b.min[0] + b.ext[0]));
        }
    }
    for (&z, &(lo, hi)) in &rows {
        for x in lo..hi {
            for (i, j) in [(0.137, 0.219), (0.461, 0.552), (0.783, 0.871), (0.871, 0.137), (0.219, 0.783)] {
                let p = [x as f64 + i, y as f64 + 0.5, z as f64 + j];
                assert_eq!(holding(built, p), 1, "{name}: the pane at {p:?} is held by {} bricks", holding(built, p));
            }
        }
    }
}

/// The user, 2026-11-24, of the ramps laid one in the picture's slice and
/// the other in the slice in front: "I am seeing single ramps, often in a
/// line, with gaps and the bricks supposed to fill them are placed
/// 'behind' them. When the cube is squashed into a flat square, the reverse
/// seems to happen - ramps of different colours scatter 'on top' of it
/// rather than all being placed in the same 2D 'pane' of Canvas." And: "the
/// canvas remains 2-4 microbricks indented into the face". On a box's
/// side, a circle and a filled arch, at every depth from 1 to 7, each face's
/// picture is one slice, its pane, flush (each place of it held by exactly
/// one brick), [`faces::INSET`] in from its face where the depth has room
/// for a pane each side, and one pane seen from both sides where it has not
/// ([`faces::across`]). On a cube each face's picture is its own slice,
/// [`faces::INSET`] in from it.
#[test]
fn each_face_is_one_flush_pane_inset_at_every_depth() {
    let picture = || Some((320, quarters(320, 8)));
    for depth in 1..=7 {
        let d = depth as f64;
        let forms = [
            ("box", on_canvas(Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: d / 2.0, stretch: DVec3::new(40.0 / d, 1.0, 40.0 / d), ..Spec::default() }, picture(), 16)),
            ("circle", Spec { depth, ..disc(20.0, picture(), 16) }),
            ("arch", Spec { depth, ..arch(picture()) }),
        ];
        for (name, spec) in forms {
            let name = format!("{name} {depth} deep");
            let built = crate::spec::build(&spec).unwrap();
            assert!(wedges(&spec) >= 10, "{name}: {} wedges", wedges(&spec));
            // (each form faces y, built at least 3 deep: its panes, from its low side)
            let low = built.bricks.iter().map(|b| b.min[1]).min().unwrap();
            let high = built.bricks.iter().map(|b| b.min[1] + b.ext[1]).max().unwrap();
            let want: Vec<i32> = faces::across(1, high - low).into_iter().map(|(_, pane)| low + pane).collect();
            let slices = picture_slices(&built, &name);
            assert_eq!(slices.keys().copied().collect::<Vec<_>>(), want, "{name}: the picture's slices, from {low} to {high}");
            if high - low >= 2 * faces::INSET + 2 {
                assert_eq!(want, vec![low + faces::INSET, high - 1 - faces::INSET], "{name}: the panes are not inset");
            }
            for (y, painted) in &slices {
                assert_flush(&built, painted, *y, &name);
            }
        }
    }
    // a cube 30 each way: each face's picture one slice, INSET in from it, on all six
    let spec = on_canvas(Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 15.5)], radius: 15.0, ..Spec::default() }, picture(), 16);
    let built = crate::spec::build(&spec).unwrap();
    let (lo, hi) = ([-15, -15, 0], [15, 15, 30]);
    let mut seen = [[false; 2]; 3];
    for (b, _) in built.bricks.iter().zip(&built.colours).filter(|(_, c)| c.is_some()) {
        let walls: Vec<(usize, usize)> = (0..3).flat_map(|k| [(k, 0), (k, 1)]).filter(|&(k, s)| b.ext[k] == 1 && b.min[k] == if s == 0 { lo[k] + faces::INSET } else { hi[k] - 1 - faces::INSET }).collect();
        assert!(!walls.is_empty(), "a brick of the cube's picture off its face's pane: {b:?}");
        walls.iter().for_each(|&(k, s)| seen[k][s] = true);
    }
    assert_eq!(seen, [[true; 2]; 3], "a face of the cube has no picture");
}

/// The colours of the four quarters of [`marker`], from its top left
/// along each row: red, green; blue, yellow.
const MARKER: [[u8; 3]; 4] = [[220, 40, 40], [40, 180, 60], [40, 70, 220], [240, 210, 40]];

/// A picture `w` pixels square in four flat quarters of [`MARKER`]'s
/// colours, as `arch_renders` gives each Canvas form.
fn marker(w: usize) -> Vec<u8> {
    (0..w * w).flat_map(|i| MARKER[(i / w >= w / 2) as usize * 2 + (i % w >= w / 2) as usize]).collect()
}

/// The four-colour marker (64 pixels square) on a box's side and a
/// circle, odd and even across: its two edges, upright and level, are
/// each one straight line between whole cells, with no ramp on them
/// (canvas93: "a column of small ramps, a saw-tooth strip") and no row or
/// column of a colour between two quarters' ("a row of the mean colour,
/// purple between red and blue"). Where an edge falls down the middle of a
/// cell, the cell takes one side whole.
#[test]
fn a_straight_edge_is_a_straight_line_of_whole_cells() {
    let boxed = |n: f64| on_canvas(Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, n / 2.0 + 0.5)], radius: 1.5, stretch: DVec3::new(n / 3.0, 1.0, n / 3.0), ..Spec::default() }, Some((64, marker(64))), 16);
    for (name, spec) in [("box 81", boxed(81.0)), ("box 80", boxed(80.0)), ("box 61", boxed(61.0)), ("box 64", boxed(64.0)), ("circle 81", disc(40.0, Some((64, marker(64))), 16)), ("circle 80", disc(39.5, Some((64, marker(64))), 16))] {
        let built = crate::spec::build(&spec).unwrap();
        // (the colour of each cell of the picture, across x and up z)
        let mut cells = std::collections::BTreeMap::new();
        for (b, c) in built.bricks.iter().zip(&built.colours) {
            let Some(c) = c else { continue };
            assert_eq!(b.mask, crate::shapes::CUBE, "{name}: a ramp on the marker, at {:?} {:?}", b.min, b.ext);
            assert!(MARKER.iter().any(|m| (0..3).all(|k| (m[k] as i32 - c[k] as i32).abs() <= 2)), "{name}: {c:?} is no quarter's colour, at {:?}", b.min);
            for x in b.min[0]..b.min[0] + b.ext[0] {
                for z in b.min[2]..b.min[2] + b.ext[2] {
                    cells.insert((x, z), *c);
                }
            }
        }
        // (where the colour changes along each row and up each column: one place each, the same in every row and column)
        let mut across = std::collections::BTreeSet::new();
        let mut up = std::collections::BTreeSet::new();
        for (&(x, z), c) in &cells {
            if cells.get(&(x + 1, z)).is_some_and(|d| d != c) {
                across.insert(x);
            }
            if cells.get(&(x, z + 1)).is_some_and(|d| d != c) {
                up.insert(z);
            }
        }
        assert!(across.len() == 1 && up.len() == 1, "{name}: the colour changes after x {across:?} and after z {up:?}");
    }
}

/// The face of a box a cell thick, `n` across, drawn from the picture
/// `rgb` (320 pixels square) by the Canvas's settings `how`, as the build
/// lays its front (a frame a cell wide round it, so the face is the cells
/// 1 to `n - 1` each way): the face's cells, x fastest, and the canvas.
fn square_face(n: usize, rgb: Vec<u8>, how: Canvas) -> (super::patches::Patched, crate::glass::stained::Canvas) {
    let inside: Vec<bool> = (0..n * n).map(|i| (1..n - 1).contains(&(i % n)) && (1..n - 1).contains(&(i / n))).collect();
    let canvas = crate::glass::stained::Canvas { w: n, h: n, inside, outline: crate::glass::stained::Outline::Square, size: n as i32 - 2, orders: 1 };
    let source = Source::new(Vec::new(), Image { w: 320, h: 320, rgb }, [n as i32, n as i32], [n as i32, n as i32], None);
    (picture::paint(&source, &canvas, how, Threads::ONE), canvas)
}

/// The user, 2026-11-24: "the fallback is just trivial pixelation at
/// decreasing resolutions", the blocks' size its own slider in
/// microbricks, 1 to 21 (the user's choice of that day, in place of a
/// Detail). Pixels, the default style, starts at a block of 1, every cell
/// its own pixel, and lays the picture in square blocks of one colour each
/// (placed by `picture::block_start`), coarser at each larger size; built,
/// the picture has no wedge or ramp at all.
#[test]
fn pixels_are_square_blocks_of_the_block_size_with_no_wedge() {
    assert_eq!((Canvas::DEFAULT.style, Canvas::DEFAULT.block, Canvas::usual().block), (Style::Pixels, 1, 1));
    assert_eq!((Canvas::TABLE.block.low, Canvas::TABLE.block.high), (1.0, 21.0));
    let mut most = 0;
    for block in [1, 2, 5, 9, 14, 21] {
        let (face, canvas) = square_face(61, quarters(320, 8), Canvas { block, ..Canvas::DEFAULT });
        assert!(face.cuts.is_empty(), "blocks of {block}: Pixels has cuts");
        // (every cell its block's tone: the tone of the block's first cell on the face)
        let start = picture::block_start(1, 60, block as usize);
        let first = |v: usize| ((v as isize - start) / block as isize * block as isize + start).max(1) as usize;
        for (c, &tone) in face.tone.iter().enumerate() {
            let (x, y) = (c % 61, c / 61);
            if !canvas.inside[c] {
                assert_eq!(tone, super::patches::NONE);
                continue;
            }
            assert_eq!(tone, face.tone[first(x) + 61 * first(y)], "blocks of {block}: the cell {x} {y} is not its block's colour");
        }
        // (the colours: many more at 1 than at 21; between, a block's edge may fall on a line of the picture or
        // across it, so a step may add a few)
        let colours = face.tone.iter().filter(|&&t| t != super::patches::NONE).collect::<std::collections::BTreeSet<_>>().len();
        most = most.max(colours);
        if block == 21 {
            assert!(colours * 4 < most, "{colours} colours in blocks of 21, {most} in blocks of 1");
        }
    }
    for (name, spec) in [("circle", disc(40.0, Some((320, quarters(320, 8))), 16)), ("box", slab(40.0, Some((320, quarters(320, 8))))), ("arch", arch(Some((320, quarters(320, 8)))))] {
        for block in [1, 7, 15] {
            let spec = Spec { canvas: Some(Canvas { block, style: Style::Pixels, ..spec.canvas.unwrap() }), ..spec.clone() };
            assert_eq!(wedges(&spec), 0, "{name} in blocks of {block}: wedges in Pixels");
            assert!(colours(&spec).len() > 4, "{name} in blocks of {block}: the picture is not drawn");
        }
    }
}

/// A picture that is its own mirror image left to right, `w` pixels
/// square: upright bands of red and blue, and a yellow disc on the middle
/// line, nearer the top.
fn mirrored_picture(w: usize) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(3 * w * w);
    for y in 0..w {
        for x in 0..w {
            let dx = (x as f64 + 0.5 - w as f64 / 2.0).abs();
            let c = if dx.hypot(y as f64 + 0.5 - 0.3 * w as f64) < 0.2 * w as f64 { [230, 200, 40] } else if (dx / 9.0) as usize % 2 == 0 { [200, 30, 40] } else { [40, 80, 200] };
            rgb.extend(c);
        }
    }
    rgb
}

/// Pixels' blocks are centred on the face: a picture that is its own
/// mirror image is laid as a face that is its own, at every Block size,
/// on a face of an odd and of an even width, where whole cells allow (a
/// block of an even width on a face of an odd one cannot be centred, and
/// its two part blocks differ by one cell). Counted from the face's low
/// corner, as canvas106 did, a part block stood at one side only, and this
/// fails.
#[test]
fn pixels_blocks_are_centred_so_a_mirrored_picture_lays_a_mirrored_face() {
    for n in [61, 62] {
        let (lo, hi) = (1usize, n - 1);
        for block in 1..=picture::MOST_BLOCK {
            let b = block as usize;
            let start = picture::block_start(lo, hi, b);
            // (the cells of the face in the first block and in the last)
            let first = (start + b as isize - lo as isize) as usize;
            let last = (hi as isize - start) as usize % b;
            let last = if last == 0 { b } else { last };
            let even = b % 2 == 1 || (hi - lo) % 2 == 0;
            assert!(first.min(b) == last || (!even && first.min(b).abs_diff(last) == 1), "{} across, blocks of {b}: part blocks of {first} and {last}", hi - lo);
            if !even {
                continue;
            }
            let (face, _) = square_face(n, mirrored_picture(320), Canvas { block, ..Canvas::DEFAULT });
            for y in lo..hi {
                for x in lo..hi {
                    let (a, m) = (face.colours[face.tone[x + n * y] as usize], face.colours[face.tone[(lo + hi - 1 - x) + n * y] as usize]);
                    // (the two means are added up in a different order: a byte apart at most)
                    assert!((0..3).all(|k| a[k].abs_diff(m[k]) <= 1), "{} across, blocks of {b}: the cell {x} {y} is {a:?}, its mirror image {m:?}", hi - lo);
                }
            }
        }
    }
}

/// Detail is Geometrize's alone and starts at 12, and its count of shapes
/// is in proportion to the face's area (the user, 2026-11-24: a face 34
/// across at about 290 shapes "looks like a busy mosaic"): 291 at 12 on a
/// face of 100 by 100, a quarter of that on one of 50 by 50 and four times
/// it on one of 200 by 200, held to the fewest and the most a fit makes.
#[test]
fn detail_is_geometrizes_and_its_shapes_go_with_the_faces_area() {
    use super::patches::{shapes_for, FEWEST};
    assert_eq!((Canvas::DEFAULT.detail, Canvas::usual().detail), (12, 12));
    assert_eq!((shapes_for(12, 100 * 100), shapes_for(12, 50 * 50), shapes_for(12, 200 * 200)), (291, 73, 1164));
    assert_eq!((shapes_for(0, 34 * 34), shapes_for(20, 1000 * 1000)), (FEWEST, super::geometrize::MOST_SHAPES));
    for cells in [900, 10_000, 40_000] {
        for detail in 1..=super::patches::MOST_DETAIL {
            assert!(shapes_for(detail, cells) >= shapes_for(detail - 1, cells), "{cells} cells: fewer shapes at Detail {detail}");
        }
    }
}

/// Which of geometrize's shape types `shape` is.
fn type_of(shape: &super::geometrize::Shape) -> u32 {
    use super::geometrize::{self as g, Shape};
    match shape {
        Shape::Rectangle { .. } => g::RECTANGLE,
        Shape::RotatedRectangle { .. } => g::ROTATED_RECTANGLE,
        Shape::Triangle { .. } => g::TRIANGLE,
        Shape::Ellipse { .. } => g::ELLIPSE,
        Shape::RotatedEllipse { .. } => g::ROTATED_ELLIPSE,
        Shape::Circle { .. } => g::CIRCLE,
        Shape::Bar { .. } => g::BAR,
    }
}

/// Each choice of Shapes fits the picture with its own kinds alone, both
/// of them for the default mix, and the fits of two choices are kept
/// apart.
#[test]
fn each_shapes_choice_fits_only_its_kinds() {
    let source = Source::new(Vec::new(), Image { w: 96, h: 96, rgb: quarters(96, 3) }, [40, 40], [40, 40], None);
    for (shapes, _) in SHAPES {
        let fit = super::patches::fitted(&source, 60, shapes, Threads::forced(2)).expect("a fit");
        let kinds = fit.shapes.iter().fold(0, |m, (s, _)| m | type_of(s));
        assert!(!fit.shapes.is_empty() && kinds & !shapes.types() == 0, "{shapes:?}: kinds {kinds:b}, asked {:b}", shapes.types());
        if shapes == Shapes::RotatedRectanglesTriangles {
            // (60 shapes: the bars are not tried yet)
            assert_eq!(kinds, shapes.types() & !super::geometrize::BAR, "{shapes:?}: not both kinds used");
        }
    }
    assert_eq!(source.fits.lock().unwrap().len(), SHAPES.len(), "a fit kept for each choice");
}

/// The default mix tries thin bars only once a fit has its first
/// [`super::geometrize::BARS_FROM`] shapes, and then uses them on a
/// picture of dark lines (the black cross of [`quarters`], and lines added
/// across each quarter, two pixels wide), each no wider than a line.
#[test]
fn bars_join_the_default_mix_after_the_first_shapes() {
    use super::geometrize::{Shape, BARS_FROM, BAR_WIDEST};
    let w = 160;
    let mut rgb = quarters(w, 2);
    for y in 0..w {
        for x in 0..w {
            if (x + 2 * y) % 37 < 2 {
                rgb[3 * (x + w * y)..3 * (x + w * y) + 3].copy_from_slice(&[10, 10, 10]);
            }
        }
    }
    let source = Source::new(Vec::new(), Image { w, h: w, rgb }, [100, 100], [100, 100], None);
    let fit = super::patches::fitted(&source, BARS_FROM + 150, Shapes::RotatedRectanglesTriangles, Threads::available()).expect("a fit");
    let bar = |s: &Shape| matches!(s, Shape::Bar { .. });
    assert!(!fit.shapes[..BARS_FROM].iter().any(|(s, _)| bar(s)), "a bar among the first {BARS_FROM} shapes");
    let bars: Vec<&Shape> = fit.shapes[BARS_FROM..].iter().map(|(s, _)| s).filter(|s| bar(s)).collect();
    assert!(bars.len() >= 10, "only {} bars after the first {BARS_FROM} shapes", bars.len());
    assert!(bars.iter().all(|s| matches!(s, Shape::Bar { width, .. } if (1..=BAR_WIDEST).contains(width))));
}

/// The Geometrize face of [`slab`] as the build lays it, beside the build:
/// the face's patches, the box's low corner, and the bricks of its picture.
fn slab_patches(r: f64, detail: i32) -> (super::patches::Patched, [i32; 3], Vec<(crate::shapes::CellBrick, [u8; 3])>) {
    let spec = Spec { canvas: Some(Canvas { detail, style: Style::Geometrize, ..Canvas::DEFAULT }), ..slab(r, Some((320, quarters(320, 8)))) };
    let built = crate::spec::build(&spec).unwrap();
    let lo: [i32; 3] = std::array::from_fn(|k| built.bricks.iter().map(|b| b.min[k]).min().unwrap());
    let hi: [i32; 3] = std::array::from_fn(|k| built.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap());
    // (a box a cell thick, built 3 through: its front a pane seen from both sides, a cell's frame round it)
    let (w, h) = ((hi[0] - lo[0]) as usize, (hi[2] - lo[2]) as usize);
    let inside: Vec<bool> = (0..w * h).map(|i| (1..w - 1).contains(&(i % w)) && (1..h - 1).contains(&(i / w))).collect();
    let canvas = crate::glass::stained::Canvas { w, h, inside, outline: crate::glass::stained::Outline::Square, size: (w.min(h) - 2) as i32, orders: 1 };
    let face = picture::paint(spec.picture.source.as_ref().unwrap(), &canvas, spec.canvas.unwrap(), Threads::ONE);
    // (the front's pane alone: the slab is built deep enough for a back pane too, drawn mirrored)
    let front = lo[1] + faces::panes(hi[1] - lo[1]).0;
    let painted = built.bricks.iter().zip(&built.colours).filter_map(|(b, c)| c.map(|c| (*b, c))).filter(|(b, _)| b.min[1] == front).collect();
    (face, lo, painted)
}

/// The user, 2026-11-24: "filling the rest in with rectangles with the
/// colour being the same as in that patch, a rectangle never crossing
/// outside its own colour patch so it splits when the colour changes". On
/// a face of the four quarters and their black cross, at Details 8 and 16,
/// every whole brick of the picture is a rectangle of cells all of its own
/// patch.
#[test]
fn no_rectangle_crosses_a_patch() {
    for detail in [8, 16] {
        let (face, lo, painted) = slab_patches(40.0, detail);
        let mut cubes = 0;
        for (b, colour) in painted.iter().filter(|(b, _)| b.mask == crate::shapes::CUBE) {
            for x in b.min[0]..b.min[0] + b.ext[0] {
                for z in b.min[2]..b.min[2] + b.ext[2] {
                    let tone = face.tone[(x - lo[0]) as usize + face.w * (z - lo[2]) as usize];
                    assert!(tone != super::patches::NONE && face.colours[tone as usize] == *colour, "Detail {detail}: the rectangle {b:?} of {colour:?} crosses into {:?} at {x} {z}", face.colours.get(tone as usize));
                }
            }
            cubes += 1;
        }
        assert!(cubes > 20, "Detail {detail}: {cubes} rectangles");
    }
}

/// The user's method: "find the concave/convex corners in fitting
/// right-angled triangles". Every sloped brick of the picture lies where
/// two patches meet: other sloped bricks of another colour share its box
/// (the cut's other half, joined along a slope perhaps otherwise), each
/// cell of its box it covers is its own patch or one of theirs, and its
/// own patch is there or beside it. Inside a patch there is none.
#[test]
fn triangles_lie_only_on_patch_boundaries() {
    for detail in [8, 16] {
        let (face, lo, painted) = slab_patches(40.0, detail);
        let sloped: Vec<&(crate::shapes::CellBrick, [u8; 3])> = painted.iter().filter(|(b, _)| b.mask != crate::shapes::CUBE).collect();
        assert!(sloped.len() >= 10, "Detail {detail}: {} sloped bricks", sloped.len());
        let meets = |a: &crate::shapes::CellBrick, b: &crate::shapes::CellBrick| (0..3).all(|k| a.min[k] < b.min[k] + b.ext[k] && b.min[k] < a.min[k] + a.ext[k]);
        for (b, colour) in &sloped {
            let others: std::collections::BTreeSet<[u8; 3]> = sloped.iter().filter(|(o, c)| c != colour && meets(o, b)).map(|(_, c)| *c).collect();
            assert!(!others.is_empty(), "Detail {detail}: {b:?} of {colour:?} has no other half");
            let mut seen = std::collections::BTreeSet::new();
            // (each cell of its box it covers some of: a slope joined along its run leaves a corner cell untouched)
            let info = crate::shapes::shape_info(b.mask).unwrap();
            let covers = |x: i32, z: i32| [(0.3, 0.3), (0.7, 0.3), (0.3, 0.7), (0.7, 0.7)].iter().any(|&(i, j)| crate::shapes::inside_shape(info, (x as f64 + i - b.min[0] as f64) / b.ext[0] as f64, 0.5, (z as f64 + j - b.min[2] as f64) / b.ext[2] as f64));
            for x in b.min[0]..b.min[0] + b.ext[0] {
                for z in (b.min[2]..b.min[2] + b.ext[2]).filter(|&z| covers(x, z)) {
                    let c = face.colours[face.tone[(x - lo[0]) as usize + face.w * (z - lo[2]) as usize] as usize];
                    assert!(c == *colour || others.contains(&c), "Detail {detail}: the cut {b:?} of {colour:?} and {others:?} is over {c:?} at {x} {z}");
                    seen.insert(c);
                }
            }
            // (and its own patch is there or beside it: a wedge cut off a cell of the other patch is at its edge)
            let near = (b.min[0] - 1..=b.min[0] + b.ext[0]).flat_map(|x| (b.min[2] - 1..=b.min[2] + b.ext[2]).map(move |z| (x, z))).filter_map(|(x, z)| {
                let (u, v) = (x - lo[0], z - lo[2]);
                (u >= 0 && v >= 0 && (u as usize) < face.w && (v as usize) < face.h).then(|| face.tone[u as usize + face.w * v as usize]).filter(|&t| t != super::patches::NONE).map(|t| face.colours[t as usize])
            });
            assert!(near.into_iter().any(|c| c == *colour), "Detail {detail}: the slope {b:?} of {colour:?} is away from its patch, over {seen:?}");
        }
    }
}


/// The user, 2026-11-24: "each face gets a canvas, assuming it is beyond
/// the minimum length, width, and height". A box's sides whose opening is
/// at least [`faces::LEAST_FACE`] each way inside the frame have a canvas,
/// each laid in its pane: all six of a cube; the two across a slab's
/// shortest length, and the four round it once they have room; and one
/// pane seen from both sides on a box too thin for two, named so that it
/// reads the right way round from above or in front.
#[test]
fn every_box_face_with_room_has_a_canvas() {
    use faces::Face::*;
    let boxed = |len: [f64; 3]| on_canvas(Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, len[2] / 2.0 + 0.5)], radius: len[0] / 2.0, stretch: DVec3::new(1.0, len[1] / len[0], len[2] / len[0]), ..Spec::default() }, Some((64, marker(64))), 8);
    let need = (2 * faces::SKIN + faces::LEAST_FACE) as f64;
    for (len, want) in [
        ([30.0, 30.0, 30.0], vec![Front, Back, Left, Right, Top, Bottom]),
        ([30.0, 30.0, 10.0], vec![Top, Bottom]),
        ([30.0, 30.0, need], vec![Front, Back, Left, Right, Top, Bottom]),
        ([30.0, 30.0, need - 1.0], vec![Top, Bottom]),
        ([30.0, 30.0, 3.0], vec![Top]),
        ([30.0, 3.0, 30.0], vec![Front]),
        ([30.0, 1.0, 30.0], vec![Front, Back]),
        ([4.0, 30.0, 30.0], vec![Left, Right]),
    ] {
        let spec = boxed(len);
        let mut got = faces::faces(&spec);
        let mut want = want.clone();
        got.sort();
        want.sort();
        assert_eq!(got, want, "a box {len:?}");
        // (each face's picture is built: bricks of it in its pane)
        let built = crate::spec::build(&spec).unwrap();
        let b = crate::glass::forms::CanvasBox::of(&crate::canvas::glazed(&spec).unwrap().snapped()).unwrap();
        for (face, k, s) in b.faces() {
            let at = b.min[k] + b.pane[k][s];
            assert!(built.bricks.iter().zip(&built.colours).any(|(br, c)| c.is_some() && br.ext[k] == 1 && br.min[k] == at), "a box {len:?}: no picture on its {face:?}");
        }
    }
}

/// The user, 2026-11-24: "update the UI live whenever additional faces
/// (flat surfaces) appear, or old faces disappear or become too thin". As
/// a box is made thinner the faces round it go once they are too thin, and
/// come back as it is made deeper; a face's own picture is kept while it is
/// gone and shows again when it comes back. A filled circle has its back as
/// a face of its own once it is deep enough for two panes.
#[test]
fn faces_appear_and_disappear_as_a_form_is_resized() {
    use faces::Face::*;
    let own = Arc::new(Source::new(Vec::new(), Image { w: 64, h: 64, rgb: marker(64) }, [24, 24], [24, 24], None));
    let mut spec = on_canvas(Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 15.5)], radius: 15.0, ..Spec::default() }, None, 8);
    spec.canvas.as_mut().unwrap().per_face = true;
    spec.face_pictures.push((Left, picture::Picture { source: Some(own.clone()), ..Default::default() }));
    let need = (2 * faces::SKIN + faces::LEAST_FACE) as f64;
    let mut seen = Vec::new();
    for z in [30.0, 20.0, need, need - 1.0, 8.0, need - 1.0, need, 30.0] {
        let resized = Spec { stretch: DVec3::new(1.0, 1.0, z / 30.0), points: vec![DVec3::new(0.5, 0.5, z / 2.0 + 0.5)], ..spec.clone() };
        let faces = faces::faces(&resized);
        assert_eq!(faces.contains(&Left), z >= need, "{z} deep: {faces:?}");
        assert!(faces.contains(&Top) && faces.contains(&Bottom), "{z} deep: {faces:?}");
        // (the left face's own picture, kept on the form, is the one it shows whenever it is there)
        assert!(std::ptr::eq(faces::source_of(&resized, Left).unwrap(), own.as_ref()));
        seen.push(faces.len());
    }
    assert_eq!(seen, vec![6, 6, 6, 2, 2, 2, 6, 6]);
    for (depth, want) in [(3, vec![Front]), (5, vec![Front]), (6, vec![Front, Back]), (9, vec![Front, Back])] {
        assert_eq!(faces::faces(&Spec { depth, ..disc(30.0, None, 8) }), want, "a circle {depth} deep");
    }
}

/// The same picture laid twice, on fresh pictures (nothing kept between),
/// with the fit's workers on one thread and on four, is the same face
/// brick for brick, in Geometrize and in Pixels.
#[test]
fn a_face_is_the_same_on_any_thread_count() {
    for style in [Style::Geometrize, Style::Pixels] {
        let (a, canvas) = square_face(61, quarters(320, 8), Canvas { detail: 12, block: 3, style, ..Canvas::DEFAULT });
        let source = Source::new(Vec::new(), Image { w: 320, h: 320, rgb: quarters(320, 8) }, [61, 61], [61, 61], None);
        let b = picture::paint(&source, &canvas, Canvas { detail: 12, block: 3, style, ..Canvas::DEFAULT }, Threads::forced(4));
        assert_eq!((&a.tone, &a.colours, &a.cuts), (&b.tone, &b.colours, &b.cuts), "{style:?}");
        let spec = Spec { canvas: Some(Canvas { detail: 12, style, ..Canvas::DEFAULT }), ..slab(30.0, Some((320, quarters(320, 8)))) };
        let again = Spec { canvas: spec.canvas, ..slab(30.0, Some((320, quarters(320, 8)))) };
        let (x, y) = (crate::spec::build(&spec).unwrap(), crate::spec::build(&again).unwrap());
        assert_eq!((x.bricks, x.colours), (y.bricks, y.colours), "{style:?}: two builds differ");
    }
}
