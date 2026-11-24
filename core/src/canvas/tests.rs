//! The Canvas laid on each form with a flat face: drawn from its picture
//! cell by cell, cut on the slant, built coarser with a note on a small
//! face, opaque or see-through with the same bricks, and offered only
//! where there is a flat face.

use super::picture::{least_across, likeness, Source, FAITHFUL};
use super::pixels::{Image, MOST_DETAIL};
use super::*;
use crate::par::Threads;
use crate::curves::ArchType;
use crate::spec::Spec;
use glam::DVec3;
use std::sync::Arc;

/// `spec` laid as a Canvas at Detail `detail`, drawn from `image` (`w`
/// pixels square) where it is given one.
fn on_canvas(mut spec: Spec, image: Option<(usize, Vec<u8>)>, detail: i32) -> Spec {
    spec.canvas = Some(Canvas { detail, ..Canvas::DEFAULT });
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
