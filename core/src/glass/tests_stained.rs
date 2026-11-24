//! Tests of the redesigned stained glass (2026-11-20): the real-glass cut,
//! the colour shares, the measured roses and grisaille. Kept apart from
//! `tests.rs`, which is near the length a file may have.

use super::stained::{paint, Canvas, Outline, Picture, OUTSIDE};
use super::*;
use crate::spec::build_with;
use std::collections::{HashMap, HashSet};

/// A disc of radius `r` cells, as a round window's face.
fn disc(r: usize) -> Canvas {
    let w = 2 * r;
    let inside = (0..w * w).map(|i| { let (x, y) = ((i % w) as f64 + 0.5 - r as f64, (i / w) as f64 + 0.5 - r as f64); x * x + y * y < (r * r) as f64 }).collect();
    Canvas { w, h: w, inside, outline: Outline::Round, size: w as i32 + 4, orders: 1 }
}

/// A round-headed lancet `w` across and `h` tall, as an arched window's face.
fn lancet(w: usize, h: usize) -> Canvas {
    let r = w as f64 / 2.0;
    let spring = h as f64 - r;
    let inside = (0..w * h).map(|i| { let (x, y) = ((i % w) as f64 + 0.5 - r, (i / w) as f64 + 0.5); y < spring || x * x + (y - spring).powi(2) < r * r }).collect();
    Canvas { w, h, inside, outline: Outline::Arched, size: w as i32 + 4, orders: 1 }
}

fn stained_glass() -> Glass {
    Glass { kind: Kind::Stained, piece: 8, lead: 1, border: 2, ..Glass::DEFAULT }
}

/// Every picture of the redesign on a small and a large round window and a
/// lancet: the Floral rose, the cathedral rose, and grisaille.
fn pictures() -> Vec<(String, Picture)> {
    let mut all = Vec::new();
    for (canvas_name, canvas) in [("disc 14", disc(14)), ("disc 70", disc(70)), ("lancet", lancet(40, 110))] {
        let glass = stained_glass();
        all.push((format!("{canvas_name} floral"), paint(Subject::Floral, &canvas, &glass, 3)));
        all.push((format!("{canvas_name} cathedral"), paint(Subject::Cathedral, &canvas, &glass, 3)));
        all.push((format!("{canvas_name} subject grisaille"), paint(Subject::Grisaille, &canvas, &glass, 3)));
    }
    all
}

/// The share of a picture's glass (not lead, not stone) in each colour
/// family of the report (see [`palette::family`]).
fn shares(picture: &Picture, lead: &[bool]) -> [f64; 6] {
    let mut count = [0.0f64; 6];
    for i in 0..picture.piece.len() {
        if picture.piece[i] != OUTSIDE && !lead[i] {
            if let Some(f) = palette::family(picture.colour[picture.piece[i] as usize]) {
                count[f] += 1.0;
            }
        }
    }
    let whole: f64 = count.iter().sum::<f64>().max(1.0);
    count.map(|c| c / whole)
}

/// Every change of colour is on a lead line (report 4.1: "every change of
/// colour needs a lead line"): no two cells of glass side by side differ
/// in colour, at a lead of 1 and of 2, on every picture.
#[test]
fn every_change_of_colour_is_on_lead() {
    for (name, picture) in pictures() {
        for width in [1, 2] {
            let lead = picture.lead(width);
            let (w, h) = (picture.w, picture.h);
            let colour = |i: usize| (picture.piece[i] != OUTSIDE && !lead[i]).then(|| picture.colour[picture.piece[i] as usize]);
            for i in 0..w * h {
                let Some(c) = colour(i) else { continue };
                for n in [(i % w + 1 < w).then_some(i + 1), (i + w < w * h).then_some(i + w)].into_iter().flatten() {
                    assert!(colour(n).is_none_or(|d| d == c), "{name}, lead {width}: colours {c} and {:?} meet at {},{}", colour(n), i % w, i / w);
                }
            }
        }
    }
}

/// Pieces are cut as real glass is (report 5.1): most about the size the
/// Piece size asks (points 6 apart across and 12 along at a piece of 8),
/// none a pane, and longer than wide, along the drawing.
#[test]
fn pieces_are_of_a_glaziers_size_and_longer_than_wide() {
    let (wide, long) = (cut::across(8), cut::across(8) * cut::STRETCH);
    for (name, picture) in pictures().into_iter().filter(|(name, _)| !name.starts_with("disc 14")) {
        let lead = picture.lead(1);
        let mut cells: HashMap<u32, Vec<(f64, f64)>> = HashMap::new();
        for i in 0..picture.piece.len() {
            let p = picture.piece[i];
            if p != OUTSIDE && !lead[i] && picture.colour[p as usize] != 0 {
                cells.entry(p).or_default().push(((i % picture.w) as f64, (i / picture.w) as f64));
            }
        }
        let mut areas: Vec<usize> = cells.values().map(Vec::len).collect();
        areas.sort_unstable();
        let median = areas[areas.len() / 2] as f64;
        assert!(median >= wide * wide / 4.0 && median <= wide * long * 1.5, "{name}: the middle piece is {median} cells of glass");
        let largest = *areas.last().unwrap() as f64;
        // (a grisaille's quarries are its pieces, half as wide again as a piece and as tall again)
        assert!(largest <= 6.0 * wide * long, "{name}: a piece of {largest} cells is a pane");
        // (how long against how wide, from the spread of its cells each way along its own axes)
        let elongation: Vec<f64> = cells.values().filter(|c| c.len() >= 12).map(|c| {
            let n = c.len() as f64;
            let (mx, my) = (c.iter().map(|p| p.0).sum::<f64>() / n, c.iter().map(|p| p.1).sum::<f64>() / n);
            let (sxx, syy, sxy) = c.iter().fold((0.0, 0.0, 0.0), |(a, b, d), p| (a + (p.0 - mx).powi(2), b + (p.1 - my).powi(2), d + (p.0 - mx) * (p.1 - my)));
            let (t, det) = ((sxx + syy) / n, (sxx * syy - sxy * sxy) / (n * n));
            let root = (t * t / 4.0 - det).max(0.0).sqrt();
            ((t / 2.0 + root) / (t / 2.0 - root).max(0.25)).sqrt()
        }).collect();
        let mean = elongation.iter().sum::<f64>() / elongation.len() as f64;
        // (a cathedral's pieces are its tracery's openings, roundels and foils among them, round by design)
        assert!(mean >= 1.4 || name.contains("cathedral"), "{name}: pieces are {mean:.2} times as long as wide on the average");
    }
}

/// A picture's glass comes in its shares (report 4.4): each
/// family within 0.15 of its share on a large rose, blue and red together
/// and white and yellow together within 0.12; and a grisaille nine tenths
/// white and yellow or more (report 5.2f: "about 0.9 white and yellow").
/// A Floral lancet is left out: its ground, one part of more than half its
/// glass, is one colour, as a lancet's ground is, and no colouring of a
/// few parts can come near six shares.
#[test]
fn a_pictures_colours_come_in_its_shares() {
    for (name, picture) in pictures().into_iter().filter(|(name, _)| name.starts_with("disc 70") || name.ends_with("subject grisaille")) {
        let lead = picture.lead(1);
        let got = shares(&picture, &lead);
        if name.ends_with("subject grisaille") {
            assert!(got[palette::WHITES] + got[palette::YELLOWS] >= 0.85, "{name}: {got:.2?}");
            continue;
        }
        // (a cathedral rose in a rose's shares, deep blue and violet first: see `palette::ROSE`)
        let want = if name.contains("cathedral") { palette::ROSE } else { palette::SHARES }.map(|s| s as f64 / 1000.0);
        for f in 0..6 {
            assert!((got[f] - want[f]).abs() <= 0.15, "{name}: family {f} is {:.2} against {:.2}: {got:.2?}", got[f], want[f]);
        }
        for (a, b) in [(palette::BLUES, palette::REDS), (palette::WHITES, palette::YELLOWS)] {
            assert!((got[a] + got[b] - want[a] - want[b]).abs() <= 0.12, "{name}: families {a} and {b} are {:.2} against {:.2}: {got:.2?}", got[a] + got[b], want[a] + want[b]);
        }
    }
}

/// A round window of radius `radius` glazed in `subject`.
fn round_window(radius: f64, subject: Subject) -> Spec {
    Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, radius + 0.5)], radius, depth: 3, fill: true, plane: 1, glass: Some(Glass { kind: Kind::Stained, subject, ..Glass::DEFAULT }), ..Spec::default() }
}

/// A round window of radius `radius` glazed in the Floral rose.
fn rose_window(radius: f64) -> Spec {
    round_window(radius, Subject::Floral)
}

/// The Floral rose has the spokes it was measured with once it is large
/// enough, and fewer on a smaller window, which a note says, with the size
/// it has them all from; a larger window never has fewer.
#[test]
fn a_rose_window_has_its_presets_spokes_as_its_size_allows() {
    {
        let preset = "paris";
        let measured = rose::SPOKES.to_vec();
        let full = rose::full_from() as f64;
        // (the rim and the border in, and a little over)
        let large = rose_window(full + 8.0);
        assert_eq!(rose_used(&large).map(|laid| laid.spokes()), Some(measured.clone()), "{preset:?}");
        assert_eq!(detail_note(&large), None, "{preset:?}");
        let small = rose_window(20.0);
        let laid = rose_used(&small).unwrap();
        assert!(laid.compartments() < measured.iter().sum::<u32>(), "{preset:?}: {laid:?}");
        let note = detail_note(&small).unwrap_or_else(|| panic!("{preset:?}: nothing said"));
        assert!(note.contains("has them all from"), "{preset:?}: {note}");
        let mut was = 0;
        for radius in (14..90).step_by(4) {
            let now = rose_used(&rose_window(radius as f64)).unwrap().compartments();
            assert!(now >= was, "{preset:?}: {was} compartments, then {now} at radius {radius}");
            was = now;
        }
    }
}

/// A larger window is drawn in more pieces, and its rose in more
/// compartments (the user, 2026-11-20: "The illustration should become
/// more detailed as the window absolute size becomes larger").
#[test]
fn a_larger_window_is_drawn_in_more_detail() {
    for subject in [Subject::Floral, Subject::Cathedral] {
        let glass = stained_glass();
        let counts: Vec<usize> = [14, 30, 50, 80].into_iter().map(|r| paint(subject, &disc(r), &glass, 3).colour.len()).collect();
        assert!(counts.windows(2).all(|w| w[1] > w[0]), "{subject:?}: {counts:?} pieces");
    }
    let counts: Vec<usize> = [(24, 60), (40, 110), (60, 160)].into_iter().map(|(w, h)| paint(Subject::Grisaille, &lancet(w, h), &stained_glass(), 3).colour.len()).collect();
    assert!(counts.windows(2).all(|w| w[1] > w[0]), "grisaille: {counts:?} pieces");
}

/// The cells of every brick, none in two bricks.
fn cells(built: &Built) -> HashSet<[i32; 3]> {
    let mut at = HashSet::new();
    for brick in &built.bricks {
        for cell in brick.cells() {
            assert!(at.insert(cell), "two bricks share the cell {cell:?}");
        }
    }
    at
}

/// No two bricks share a cell, on round windows, an arched window and a
/// box face in each new subject.
#[test]
fn no_two_bricks_of_a_stained_picture_share_a_cell() {
    let arched = Spec { form: Form::Arch(crate::curves::ArchType::Round), points: vec![DVec3::new(-19.5, 0.5, 30.5), DVec3::new(20.5, 0.5, 30.5)], rise: Some(20.0), thick: 4.0, depth: 3, fill: true, legs: Some(crate::spec::Legs { ground: 0.0, ..crate::spec::Legs::default() }), glass: Some(Glass::DEFAULT), ..Spec::default() };
    let window = Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 30.5, stretch: DVec3::new(1.0, 3.0 / 61.0, 41.0 / 61.0), fill: true, glass: Some(Glass::DEFAULT), ..Spec::default() };
    for subject in [Subject::Floral, Subject::Grisaille, Subject::Cathedral] {
        for (name, spec) in [("round window", rose_window(20.0)), ("large round window", rose_window(45.0)), ("arched window", arched.clone()), ("window", window.clone())] {
            let glass = Glass { kind: Kind::Stained, subject, ..spec.glass.unwrap() };
            let built = build_with(&Spec { glass: Some(glass), ..spec }, true, crate::par::Threads::ONE).unwrap();
            assert!(!cells(&built).is_empty(), "{subject:?} {name}");
            assert!(built.shades.iter().any(|s| *s > 1), "{subject:?} {name}: one colour");
        }
    }
}

/// A rose is drawn as its own mirror image left to right, stone for stone,
/// and each ring the same round it, colour for colour, turned by two of
/// its first ring's compartments; a grisaille is its own mirror image,
/// lead and colour.
#[test]
fn a_symmetric_picture_is_drawn_symmetrically() {
    let canvas = disc(60);
    let r = 60.0;
    {
        {
            let (preset, tracery) = ("paris", "petal");
            let glass = stained_glass();
            let picture = paint(Subject::Floral, &canvas, &glass, 3);
            let lead = picture.lead(1);
            let (w, h) = (picture.w, picture.h);
            let stone = |x: usize, y: usize| picture.piece[x + w * y] != OUTSIDE && picture.colour[picture.piece[x + w * y] as usize] == 0;
            let (mut same, mut all) = (0, 0);
            for y in 0..h {
                for x in 0..w {
                    if picture.piece[x + w * y] != OUTSIDE {
                        all += 1;
                        same += (stone(x, y) == stone(w - 1 - x, y)) as usize;
                    }
                }
            }
            assert!(same * 1000 >= all * 995, "{preset:?} {tracery:?}: stone mirrored at {same} of {all}");
            // turned about the middle by two compartments of the first ring
            let first = rose::layout(stained::rose_reach(Outline::Round, canvas.size, 1, 2)).rings[0].spokes;
            let turn = 2.0 * std::f64::consts::TAU / first as f64;
            let (mut same, mut all) = (0, 0);
            for y in 0..h {
                for x in 0..w {
                    let i = x + w * y;
                    if picture.piece[i] == OUTSIDE || lead[i] {
                        continue;
                    }
                    let d = DVec2::new(x as f64 + 0.5 - r, y as f64 + 0.5 - r);
                    let t = DVec2::from_angle(turn).rotate(d) + DVec2::splat(r);
                    let (tx, ty) = (t.x.floor() as usize, t.y.floor() as usize);
                    let j = tx + w * ty;
                    if tx < w && ty < h && picture.piece[j] != OUTSIDE && !lead[j] {
                        all += 1;
                        same += (picture.colour[picture.piece[i] as usize] == picture.colour[picture.piece[j] as usize]) as usize;
                    }
                }
            }
            assert!(same * 100 >= all * 95, "{preset:?} {tracery:?}: colours the same turned at {same} of {all}");
        }
    }
    let canvas = lancet(40, 110);
    let picture = paint(Subject::Grisaille, &canvas, &stained_glass(), 3);
    // (colour by colour, its lead aside: a lead of one cell lies on the low side of each edge, so a mirrored edge has its lead a cell over)
    let look = |i: usize| (picture.piece[i] != OUTSIDE).then(|| picture.colour[picture.piece[i] as usize]);
    let (w, h) = (picture.w, picture.h);
    let same = (0..w * h).filter(|&i| look(i).is_some() && look(i) == look((w - 1 - i % w) + w * (i / w))).count();
    let all = (0..w * h).filter(|&i| look(i).is_some()).count();
    assert!(same * 100 >= all * 97, "grisaille mirrored at {same} of {all}");
}

/// Stained glass as it was before the periods, roses and grisaille (built
/// at commit 43a60bb) is built the same, brick for brick and colour for
/// colour: greenhouses random and striped, round
/// windows striped and random, an arched window's and a box window's
/// quarries, and domes random and striped (the user, 2026-11-20: Striped
/// stays as it is on greenhouses).
#[test]
fn stained_glass_of_before_is_unchanged() {
    let greenhouse = Spec { form: Form::Arch(crate::curves::ArchType::Round), points: vec![DVec3::new(-20.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 0.5)], thick: 4.0, depth: 60, glass: Some(Glass::DEFAULT), ..Spec::default() };
    let round = Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 20.0, depth: 3, fill: true, plane: 1, glass: Some(Glass::DEFAULT), ..Spec::default() };
    let arched = Spec { form: Form::Arch(crate::curves::ArchType::Round), points: vec![DVec3::new(-19.5, 0.5, 30.5), DVec3::new(20.5, 0.5, 30.5)], rise: Some(20.0), thick: 4.0, depth: 3, fill: true, legs: Some(crate::spec::Legs { ground: 0.0, ..crate::spec::Legs::default() }), glass: Some(Glass::DEFAULT), ..Spec::default() };
    let window = Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 30.5, stretch: DVec3::new(1.0, 3.0 / 61.0, 41.0 / 61.0), fill: true, glass: Some(Glass::DEFAULT), ..Spec::default() };
    let dome = Spec { form: Form::Sphere, points: vec![DVec3::splat(0.5)], radius: 30.0, thick: 4.0, cut: Some((0.0, f64::INFINITY)), glass: Some(Glass::DEFAULT), ..Spec::default() };
    let geometric = |spec: &Spec, pattern: Pattern, direction: Direction| Spec { glass: Some(Glass { kind: Kind::Stained, subject: Subject::Geometric, pattern, direction, ..Glass::DEFAULT }), ..spec.clone() };
    let forms = [
        ("greenhouse random", geometric(&greenhouse, Pattern::Random, Direction::Along), 1253, 0xe449ea25645a312a, (13200, 5902677280913091429)),
        ("greenhouse along", geometric(&greenhouse, Pattern::Striped, Direction::Along), 1253, 0xeb3c8aa3e85d20f2, (13200, 18303908836678425061)),
        ("greenhouse across", geometric(&greenhouse, Pattern::Striped, Direction::Across), 477, 0xa7a29830c037de91, (13312, 17518893965285028645)),
        ("round window striped", geometric(&round, Pattern::Striped, Direction::Diagonal), 282, 0x1acb071ece50ce2d, (2245, 15805184839238376728)),
        // (pinned again, 2026-11-24: a round window's coloured pieces are the quarries every window has, no longer rings
        // and spokes, which the user had removed as "the rose that doesn't look like a rose")
        ("round window random", geometric(&round, Pattern::Random, Direction::Along), 149, 0xa7c4a122d72634ed, (2361, 2719306492386024600)),
        // (pinned again, 2026-11-23: the box it was laid in cut its band's outer half; its pieces are as they were)
        ("arched window random", geometric(&arched, Pattern::Random, Direction::Along), 112, 0x71f335c03cc65968, (4153, 14487196275390570770)),
        ("window random", geometric(&window, Pattern::Random, Direction::Along), 65, 0xbca19adac2c10e50, (3687, 9854728502076392102)),
        ("dome random", geometric(&dome, Pattern::Random, Direction::Along), 2573, 0x1fb599f11f32ee98, (12580, 8575611195768892986)),
        ("dome striped", geometric(&dome, Pattern::Striped, Direction::Along), 2573, 0xae6b8efd26c04ecc, (12580, 1575697970511260093)),
    ];
    let digest = |built: &Built| built.bricks.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| [b.mask as i32].iter().chain(&b.min).chain(&b.ext).fold(h, |h, v| (h ^ *v as u32 as u64).wrapping_mul(0x0100_0000_01b3)));
    for (name, spec, count, pinned, shape) in forms {
        let built = build_with(&spec, true, crate::par::Threads::ONE).unwrap();
        assert_eq!((built.bricks.len(), digest(&built), crate::occupied::digest(&built.bricks, &built.shades)), (count, pinned, shape), "{name}");
    }
}

/// A pinned build: its name, how many bricks, the digest of its bricks
/// ([`bricks_digest`]) and of its cells and colours
/// (`occupied::digest`).
pub(super) type Pin = (&'static str, usize, u64, (usize, u64));

/// The pin of `built` under `name`.
pub(super) fn pin_of(name: &'static str, built: &Built) -> Pin {
    (name, built.bricks.len(), bricks_digest(built), crate::occupied::digest(&built.bricks, &built.shades))
}

/// Every build against its pin, all at once: where one differs, every
/// build's pin is printed as a line to paste, so that a change made on
/// purpose is pinned again in one run and its reason written beside it.
pub(super) fn check_pins(got: &[Pin], pins: &[Pin]) {
    if got != pins {
        let lines: Vec<String> = got.iter().map(|(n, c, d, s)| format!("        (\"{n}\", {c}, {d:#x}, ({}, {})),", s.0, s.1)).collect();
        panic!("built otherwise than pinned; as built now:\n{}", lines.join("\n"));
    }
}

/// The digest of a build's bricks, each brick's mask, corner and extent.
fn bricks_digest(built: &Built) -> u64 {
    built.bricks.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| [b.mask as i32].iter().chain(&b.min).chain(&b.ext).fold(h, |h, v| (h ^ *v as u32 as u64).wrapping_mul(0x0100_0000_01b3)))
}

/// A round window of radius 20 and one of 45, a tall arched window (40
/// across, its head over legs to the ground) and a box window, each glazed
/// in a picture of `subject` and `glass`, by name.
fn picture_windows(subject: Subject, glass: Glass) -> [(&'static str, Spec); 4] {
    let glass = Some(Glass { kind: Kind::Stained, subject, ..glass });
    let round = Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 20.0, depth: 3, fill: true, plane: 1, glass, ..Spec::default() };
    let large = Spec { points: vec![DVec3::new(0.5, 0.5, 45.5)], radius: 45.0, ..round.clone() };
    let arched = Spec { form: Form::Arch(crate::curves::ArchType::Round), points: vec![DVec3::new(-19.5, 0.5, 30.5), DVec3::new(20.5, 0.5, 30.5)], rise: Some(20.0), thick: 4.0, depth: 3, fill: true, legs: Some(crate::spec::Legs { ground: 0.0, ..crate::spec::Legs::default() }), glass, ..Spec::default() };
    let window = Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 30.5, stretch: DVec3::new(1.0, 3.0 / 61.0, 41.0 / 61.0), fill: true, glass, ..Spec::default() };
    [("round window", round), ("large round window", large), ("tall arched window", arched), ("box window", window)]
}

/// The Rose subject is the Floral picture as it was before the measured
/// roses (built at commit 43a60bb), brick for brick and colour for
/// colour: a round window small and large, a tall arched window with its
/// stem and leaves, and a box window with its corner flowers, at the start
/// and at another piece, lead, border and seed (the user, 2026-11-23: "I
/// liked the original stained glass design with the rose flower. Can we
/// keep it in addition to the new one?").
///
/// Pinned again (2026-11-23) when its ground was cut in scattered pieces
/// in place of squares, at the user's asking ("They should be voronoi
/// segments. The symmetrical squares make it look cheap"): the pin was
/// to 43a60bb only so that the rose could be restored as it was.
#[test]
fn the_rose_is_built_as_before() {
    let other = Glass { piece: 12, lead: 2, border: 0, seed: 7, ..Glass::DEFAULT };
    let pins: [Pin; 7] = [
        ("round window", 388, 0x65a3ae5a45911e43, (2839, 2199738281115830702)),
        ("large round window", 1774, 0x76c0776da5aa8026, (12605, 7994241604541485058)),
        // (the tall arched windows pinned again, 2026-11-23: the box they were laid in cut their band's outer half; the picture is as it was)
        ("tall arched window", 445, 0x6a90e6ef9bd41e28, (4843, 5133504218084458510)),
        ("box window", 551, 0xde8cfffe85a96927, (4749, 16470306012905162739)),
        ("large round window, piece 12, lead 2, no border, seed 7", 1220, 0x92b1174595947ca8, (13463, 18191381030499973684)),
        ("tall arched window, piece 12, lead 2, no border, seed 7", 346, 0x525ebf4de368292a, (5161, 5485030604376979356)),
        ("box window, piece 12, lead 2, no border, seed 7", 418, 0x2d6d300aa0463028, (5523, 4239989109121951748)),
    ];
    let forms = picture_windows(Subject::Rose, Glass::DEFAULT).into_iter().chain(picture_windows(Subject::Rose, other).into_iter().skip(1));
    let mut got = Vec::new();
    for ((name, spec), (pinned_name, ..)) in forms.zip(pins) {
        assert!(pinned_name.starts_with(name), "{name} against {pinned_name}");
        let built = build_with(&spec, true, crate::par::Threads::ONE).unwrap();
        assert_eq!((subject_used(&spec), rose_used(&spec), detail_note(&spec)), (Some(Subject::Rose), None, None), "{pinned_name}");
        got.push(pin_of(pinned_name, &built));
    }
    check_pins(&got, &pins);
}

/// The Floral rose is built as it was when the Rose subject was added
/// back: a large round window (built at commit 9f24cda) and a tall arched
/// window (built after the stem was made to meet the head,
/// `stained::tests::a_floral_stem_meets_its_head`), in the 13th century's
/// colours. Its Chartres and York presets and its Wheel tracery were
/// dropped (the user, 2026-11-23).
#[test]
fn the_floral_roses_are_unchanged_by_the_rose() {
    let pins = [
        // (pinned again, 2026-11-24: drawn in the usual shares, as Period, which was 13th century here, was cut)
        ("large round window", 1838, 0xb95fd1741c547a50, (14111, 16216281657066170261)),
        // (pinned again, 2026-11-23: the box it was laid in cut its band's outer half; the picture is as it was)
        // (pinned again, 2026-11-24, in the usual shares: Period was cut)
        ("tall arched window", 452, 0x70e0068fbaf7942e, (4945, 14102001002146284336)),
    ];
    let mut pins = pins.into_iter();
    {
        let windows = picture_windows(Subject::Floral, Glass::DEFAULT);
        for (form, spec) in [&windows[1], &windows[2]] {
            let (name, count, pinned, shape) = pins.next().unwrap();
            assert_eq!(name, *form);
            let built = build_with(spec, true, crate::par::Threads::ONE).unwrap();
            assert_eq!((built.bricks.len(), bricks_digest(&built), crate::occupied::digest(&built.bricks, &built.shades)), (count, pinned, shape), "{name}");
        }
    }
    assert!(pins.next().is_none());
}

/// A cathedral picture of `seed` on `canvas`, in the 13th century's colours.
fn cathedral(canvas: &Canvas, seed: u64) -> Picture {
    paint(Subject::Cathedral, canvas, &Glass { seed, ..stained_glass() }, seed)
}

/// A cathedral window is exactly its own mirror image, cell for cell:
/// stone, colour, the pieces paired one to one, and the lead's own layer
/// to the last bit (the cells of `Picture::lead` lie on the low side of
/// each edge by rule, and are hidden behind that layer); and a rose whose rings are all whole quarters
/// round is the same turned a quarter, stone for stone but for one cell
/// in a hundred.
#[test]
fn a_cathedral_window_is_exactly_symmetric() {
    for seed in 1..=8 {
        for (name, canvas) in [("disc", disc(40)), ("arch", lancet(60, 150))] {
            let picture = cathedral(&canvas, seed);
            let (w, h) = (picture.w, picture.h);
            let mut pair: HashMap<u32, u32> = HashMap::new();
            for y in 0..h {
                for x in 0..w {
                    let (i, m) = (x + w * y, w - 1 - x + w * y);
                    assert_eq!(picture.colour_at(x, y), picture.colour_at(w - 1 - x, y), "seed {seed} {name} at {x},{y}");
                    if picture.piece[i] != OUTSIDE {
                        assert_eq!(*pair.entry(picture.piece[i]).or_insert(picture.piece[m]), picture.piece[m], "seed {seed} {name}: a piece mirrored into two");
                    }
                }
            }
            let ridge = picture.ridge.as_ref().expect("a cathedral has a lead's own layer");
            let fw = 2 * w + 1;
            for (k, v) in ridge.iter().enumerate() {
                assert_eq!(*v, ridge[fw - 1 - k % fw + fw * (k / fw)], "seed {seed} {name}: the lead's layer at {k}");
            }
        }
        let design = cathedral::Design::of(seed);
        let plan = cathedral::plan(&design, cathedral::reach(Outline::Round, 84, 1), cathedral::stone(1));
        if plan.rings.iter().all(|r| r.count % 4 == 0) && plan.medallion.is_none_or(|m| m.1 % 4 == 0) {
            let picture = cathedral(&disc(40), seed);
            let stone = |x: usize, y: usize| picture.colour_at(x, y) == Some(0);
            let turned = (0..80 * 80).filter(|i| stone(i % 80, i / 80) != stone(i / 80, 79 - i % 80)).count();
            // (within 1 per cent: a line of stone a cell wide along the grid has its edges through cells' middles,
            // which a place and the place a quarter turn from it may round either way)
            assert!(turned * 100 <= 80 * 80, "seed {seed}: {turned} cells of stone not turned a quarter");
        }
    }
}

/// Every piece of a cathedral window is at least 3 cells of glass, at
/// every size, and a larger window has more pieces (the user: "detail
/// growing with size").
#[test]
fn a_cathedral_window_has_no_piece_under_three_cells_and_more_as_it_grows() {
    for seed in 1..=12 {
        let mut was = 0;
        for r in [16, 28, 40, 60, 80] {
            let picture = cathedral(&disc(r), seed);
            let lead = picture.lead(1);
            let mut glass = vec![0usize; picture.colour.len()];
            for (i, p) in picture.piece.iter().enumerate() {
                if *p != OUTSIDE && !lead[i] {
                    glass[*p as usize] += 1;
                }
            }
            let least = glass.iter().zip(&picture.colour).filter(|(_, c)| **c != 0).map(|(n, _)| *n).min().unwrap();
            if least < 3 {
                let small: Vec<usize> = glass.iter().enumerate().filter(|(p, n)| **n < 3 && picture.colour[*p] != 0).map(|(p, _)| p).collect();
                let at: Vec<(usize, usize)> = (0..picture.piece.len()).filter(|i| small.contains(&(picture.piece[*i] as usize))).map(|i| (i % picture.w, i / picture.w)).take(12).collect();
                panic!("seed {seed} radius {r}: a piece of {least} cells, at {at:?}");
            }
            assert!(picture.colour.len() > was, "seed {seed} radius {r}: {} pieces after {was}", picture.colour.len());
            was = picture.colour.len();
        }
    }
}

/// Under the lead's own layer every change of colour of the glass is
/// covered, as built: seen straight on, no two points side by side (8 to
/// a cell) are glass of two colours. Measured on the bricks since the
/// layer is laid on the lattice (`snap`) and not as drawn: the drawing's
/// own layer (`Picture::dark`) was the measure before, and the glass under
/// a cell the drawing covered at its middle was lead whatever was laid.
#[test]
fn a_cathedral_windows_lead_covers_every_change_of_colour_as_built() {
    let arch = |seed: u64| Spec { form: Form::Arch(crate::curves::ArchType::Pointed), points: vec![DVec3::new(-30.5, 0.5, 90.5), DVec3::new(30.5, 0.5, 90.5)], rise: Some(48.0), thick: 4.0, depth: 3, fill: true, legs: Some(crate::spec::Legs { ground: 0.0, ..crate::spec::Legs::default() }), glass: Some(Glass { seed, ..stained_glass() }), ..Spec::default() };
    for seed in 1..=4 {
        let round = Spec { glass: Some(Glass { seed, ..stained_glass() }), ..round_window(40.0, Subject::Cathedral) };
        for (name, spec) in [("round", round), ("arch", arch(seed))] {
            let view = front::Front::of(&build_with(&spec, false, crate::par::Threads::ONE).unwrap(), 1, 8);
            let shade = |x: usize, y: usize| view.shade[x + view.w * y].filter(|s| *s != FRAME);
            let mut seams = Vec::new();
            for y in 0..view.h - 1 {
                for x in 0..view.w - 1 {
                    for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                        if let (Some(a), Some(b)) = (shade(x, y), shade(nx, ny)) {
                            if a != b {
                                seams.push((view.low[0] as f64 + x as f64 / 8.0, view.low[1] as f64 + y as f64 / 8.0));
                            }
                        }
                    }
                }
            }
            assert!(seams.is_empty(), "seed {seed} {name}: {} points of glass beside glass of another colour, first at {:?}", seams.len(), &seams[..seams.len().min(6)]);
        }
    }
}

/// Under the drawing's lead's own layer every change of colour of the
/// glass is covered: where two cells of glass side by side differ, the
/// layer in front is lead at the middle of the edge between them, or
/// within a quarter of a cell of it (the lead is a cell wide, and the
/// glass's step strays up to 0.71 of a cell from its line at 45 degrees).
/// Of the drawing's own glass: each cell's colour, a cell of stone the
/// glass nearest it.
#[test]
fn a_cathedral_windows_lead_layer_covers_every_change_of_colour() {
    // (a rose, and a rose over lancets with their borders and medallions)
    for (seed, canvas) in (1..=8).flat_map(|seed| [(seed, disc(40)), (seed, lancet(70, 180))]) {
        let picture = cathedral(&canvas, seed);
        let (w, h) = (picture.w, picture.h);
        let inside: Vec<bool> = (0..w * h).map(|i| picture.piece[i] != OUTSIDE).collect();
        let ridge = forms::Ridge::of(cathedral(&canvas, seed), inside);
        // (a cell the drawing's layer covers at its middle, half a cell in, is lead: its glass is not seen)
        let glass = |x: usize, y: usize| if picture.dark(x as f64 + 0.5, y as f64 + 0.5).is_some_and(|d| d < -0.5) { FRAME } else { ridge.glass[x + w * y] };
        for y in 0..h {
            for x in 0..w {
                for (dx, dy) in [(1, 0), (0, 1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < w && ny < h {
                        let (a, b) = (glass(x, y), glass(nx, ny));
                        if a != b && a != FRAME && b != FRAME {
                            let d = picture.dark(x as f64 + 0.5 + dx as f64 / 2.0, y as f64 + 0.5 + dy as f64 / 2.0).unwrap();
                            assert!(d < 0.25, "seed {seed}: colours {a} and {b} meet at {x},{y} ({dx},{dy}) without lead ({d}); picture {:?} {:?}", picture.colour_at(x, y), picture.colour_at(nx, ny));
                        }
                    }
                }
            }
        }
    }
}

/// A cathedral round window's lead is laid in ramps and wedges in front
/// of its glass, some stretched along a run of one slope, as well as
/// cubes; a Floral window's lead is cubes alone, as before, and its
/// only sloped bricks are its rim's.
#[test]
fn a_cathedral_windows_lead_is_laid_in_ramps() {
    let sloped = |subject: Subject| {
        let built = build_with(&round_window(30.0, subject), true, crate::par::Threads::ONE).unwrap();
        let lead: Vec<_> = built.bricks.iter().zip(&built.shades).filter(|(b, s)| **s == FRAME && b.mask != crate::shapes::CUBE).map(|(b, _)| *b).collect();
        (lead.len(), lead.iter().filter(|b| b.ext[0].max(b.ext[2]) > 1).count())
    };
    // (both have the sloped outline of a round window's rim; the cathedral's lead adds its own)
    let ((ramps, stretched), (rim, rim_stretched)) = (sloped(Subject::Cathedral), sloped(Subject::Floral));
    assert!(ramps > rim + 100 && stretched > rim_stretched + 10, "{ramps} sloped bricks of lead, {stretched} stretched, against the rim's {rim} and {rim_stretched}");
}

/// A small cathedral rose says so in plain words and names the control
/// and the value that give it all its parts: "Set Radius to R or more"
/// (the user, 2026-11-23: a note must say "exactly what you need to do to
/// fix it"). Set to R, the note goes; half a microbrick less, it stays.
/// The parts left out are for the tooltip, not the note. A large one needs
/// no note.
#[test]
fn a_small_cathedral_rose_says_what_it_leaves_out() {
    let with_seed = |seed: u64, radius: f64| Spec { glass: Some(Glass { seed, ..round_window(radius, Subject::Cathedral).glass.unwrap() }), ..round_window(radius, Subject::Cathedral) };
    for seed in 1..=6 {
        // (14, and 50: the user's window was 101 across)
        for radius in [14.0, 50.0] {
            let small = with_seed(seed, radius);
            let Some(note) = detail_note(&small) else {
                assert!(radius > 14.0, "seed {seed}: a small cathedral rose says nothing");
                continue;
            };
            assert!(note.starts_with("This window is too small for the whole cathedral rose"), "{note}");
            let set = note.split("Set Radius to ").nth(1).and_then(|r| r.split(" or more").next()).and_then(|r| r.parse::<f64>().ok());
            let set = set.unwrap_or_else(|| panic!("seed {seed}: no control and value in {note:?}"));
            assert!(!note.contains("roundel") && !note.contains("medallion"), "the parts are for the tooltip: {note}");
            let more = detail_more(&small).expect("the parts left out, for the tooltip");
            assert!(more.starts_with("Left out at this size: "), "{more}");
            assert_eq!(detail_note(&with_seed(seed, set)), None, "seed {seed}: set Radius to {set} as the note says, and it is still said");
            assert!(detail_note(&with_seed(seed, set - 0.5)).is_some(), "seed {seed}: {set} is not the least Radius that has it all");
        }
        let full = cathedral::full_from(&cathedral::Design::of(seed), cathedral::stone(1)) as f64 + 4.0;
        assert_eq!(detail_note(&with_seed(seed, full)), None, "seed {seed} at radius {full}");
    }
}

/// A cathedral rose on a flat box names the two Size along sliders of its
/// largest face and the length to set them to, and set to it the note
/// goes, as the panel's sliders set a box's lengths.
#[test]
fn a_small_cathedral_box_names_its_sizes() {
    let window = Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 30.5, stretch: DVec3::new(1.0, 3.0 / 61.0, 41.0 / 61.0), fill: true, glass: Some(Glass { kind: Kind::Stained, subject: Subject::Cathedral, seed: 1, ..Glass::DEFAULT }), ..Spec::default() };
    let note = detail_note(&window).expect("a box 61 by 41 is too small for a whole cathedral rose");
    assert!(note.starts_with("This box's largest face is too small"), "{note}");
    let n: f64 = note.split("Set Size along X and Size along Z to ").nth(1).and_then(|r| r.split(" or more").next()).and_then(|r| r.parse().ok()).unwrap_or_else(|| panic!("no sizes and value in {note:?}"));
    let sized = |n: f64| Spec { stretch: DVec3::new(n / 2.0 / 30.5, 3.0 / 61.0, n / 2.0 / 30.5), ..window.clone() };
    assert_eq!(detail_note(&sized(n)), None, "both set to {n} as the note says, and it is still said");
    assert!(detail_note(&sized(n - 1.0)).is_some(), "{n} is not the least");
}

/// On a tall filled arch a cathedral window is its rose over lancets, a
/// row of stone mullions and a transom under the rose; as a Rose alone it
/// has no mullions.
#[test]
fn a_cathedral_arch_has_lancets_under_its_rose() {
    let canvas = lancet(60, 150);
    let mullions = |window: cathedral::Window| {
        let picture = paint(Subject::Cathedral, &canvas, &Glass { window, ..stained_glass() }, 3);
        // (a row a quarter of the way up: its stretches of stone, the outer ones beside the jambs among them)
        let y = 150 / 4;
        let row: Vec<bool> = (0..60).map(|x| picture.piece[x + 60 * y] != OUTSIDE && picture.colour[picture.piece[x + 60 * y] as usize] == 0).collect();
        row.windows(2).filter(|p| p[1] && !p[0]).count() + row[0] as usize
    };
    assert!(mullions(cathedral::Window::Lancets) >= 3, "{}", mullions(cathedral::Window::Lancets));
    assert_eq!(mullions(cathedral::Window::Rose), 0);
}

/// A cathedral window's bricks seen straight on are as dark (lead and
/// stone) as the drawing they are laid from, within 0.04, and both are
/// mostly glass, under 0.4 inside the rim: the first round's windows
/// measured 0.4 to 0.56 in both, the drawing's stone the heavy part, and
/// the user saw a window dominated by black stone and lead.
#[test]
fn a_cathedral_windows_bricks_are_as_dark_as_its_sketch() {
    for seed in [1, 2] {
        for r in [30.0, 50.0] {
            let spec = Spec { glass: Some(Glass { seed, ..round_window(r, Subject::Cathedral).glass.unwrap() }), ..round_window(r, Subject::Cathedral) };
            let picture = face_picture(&spec).expect("a stained face");
            let view = front::Front::of(&build_with(&spec, false, crate::par::Threads::ONE).unwrap(), 1, 4);
            let (centre, within) = ([0.5, r + 0.5], r - 2.0);
            let bricks = view.dark_share(FRAME, Some((centre, within)));
            // (the drawing's lead's layer at the same points, its low corner the bricks')
            let (mut seen, mut dark) = (0usize, 0usize);
            for y in 0..4 * picture.h {
                for x in 0..4 * picture.w {
                    let p = [(x as f64 + 0.5) / 4.0, (y as f64 + 0.5) / 4.0];
                    if (p[0] + view.low[0] as f64 - centre[0]).hypot(p[1] + view.low[1] as f64 - centre[1]) < within {
                        let d = picture.dark(p[0], p[1]).unwrap();
                        seen += 1;
                        dark += (d < 0.0) as usize;
                    }
                }
            }
            let sketch = dark as f64 / seen as f64;
            assert!((bricks - sketch).abs() <= 0.04 && sketch < 0.4, "seed {seed} radius {r}: bricks {bricks:.3}, sketch {sketch:.3}");
        }
    }
}

/// A thick cathedral window's tracery is built in stepped orders (the
/// user, 2026-11-23: "increasing thickness, for a stained glass window
/// should lead to a 'stepped' tracing"): 7 deep, its stone and lead
/// stand in three orders each side of the glass, each slice out from the
/// glass holding less of them than the one inside it, the first as much
/// as a window 3 deep has round its glass at most; and its bricks still
/// share no cell.
#[test]
fn a_thick_cathedral_windows_tracery_steps_back_in_orders() {
    let spec = Spec { depth: 7, ..round_window(40.0, Subject::Cathedral) };
    let built = build_with(&spec, true, crate::par::Threads::ONE).unwrap();
    let _ = cells(&built);
    // (the window lies across y, plane 1: its slices are the y of each cell of lead and stone)
    let mut per: HashMap<i32, usize> = HashMap::new();
    for (brick, shade) in built.bricks.iter().zip(&built.shades) {
        if *shade == FRAME {
            for cell in brick.cells() {
                *per.entry(cell[1]).or_default() += 1;
            }
        }
    }
    let mut slices: Vec<(i32, usize)> = per.into_iter().collect();
    slices.sort_unstable();
    assert_eq!(slices.len(), 7, "{slices:?}");
    let n: Vec<usize> = slices.iter().map(|s| s.1).collect();
    assert!(n[0] < n[1] && n[1] < n[2] && n[6] < n[5] && n[5] < n[4], "{n:?} cells of lead and stone by slice");
}
