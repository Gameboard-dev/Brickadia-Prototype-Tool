//! The Tiffany lamp (docs/plan/furniture.md Part 6): a shade of coloured
//! glass pieces, each edged in metal foil, on a bronze base, with a bulb
//! inside. A kind of its own, as the plan has it.
//!
//! The shade is a shell of cells turned about the lamp's axis: a cone, a
//! dome with a short upright skirt, or a dome whose lower edge droops in
//! lobes (Irregular). A cell of the shell is given a piece by where it is
//! on the shade unrolled: how far round the axis (the angle, by
//! `cells::angle_of`, a polynomial, so the same seed is the same lamp on
//! every machine) and how far down the section from the crown (the arc
//! length of the profile). The glazing's rule numbers the piece and
//! colours it; wherever two pieces meet, the cell on one side of the join
//! is foil, so the lines are one cell wide and no two pieces of glass meet
//! face to face.
//!
//! Its colour numbers are its own, as a picture's are: bronze, foil, the
//! bulb (`LIGHT`, so that the bulb is a light as any lamp's is), and
//! eight glass colours. The glass colours carry an alpha, so the game's
//! file has them as its glass (`paint::Rgba`, and the exporter's rule that
//! a colour less than opaque is glass). The bronze and the foil are
//! written as the game's metal. Whether the bulb's light reaches the room
//! through the glass in the game is not yet known (the plan's question
//! 26): the light is a point light inside the shade, as any lamp's.

use super::cells::{angle_of, key, Cells, Square};
use super::parts::{share, Room};
use super::settings::picked;
use super::LIGHT;
use crate::pattern::Numbers;
use std::f64::consts::{PI, TAU};

/// The base, the crown and the finial: written as the game's metal.
pub const BRONZE: u8 = 0;
/// The foil and solder between the pieces: metal, a darker bronze.
pub const FOIL: u8 = 1;
/// The colour numbers of its eight glasses, around the bulb's: the four
/// tones of the ground from the crown to the rim, a band or sky, a dark
/// (a dragonfly's body), a bright (its eyes, a jewel) and a third (its
/// wings, the wisteria's flowers).
pub const GLASS_AT: [u8; 8] = [2, 3, 4, 6, 7, 8, 9, 10];
const _: () = assert!(LIGHT == 5);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Form {
    Cone,
    Dome,
    Irregular,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glazing {
    Geometric,
    Dragonfly,
    Wisteria,
}

pub(super) fn form(f: &super::Furniture) -> Form {
    [Form::Cone, Form::Dome, Form::Irregular][picked(f.choice, 3, f.seed, 0x71FF_A2A5_4ADE_0001)]
}

/// The glazing a lamp has: its own setting, or its seed's pick. Its set of
/// colours follows it (`paint::furniture_paint`).
pub fn glazing(f: &super::Furniture) -> Glazing {
    [Glazing::Geometric, Glazing::Dragonfly, Glazing::Wisteria][picked(f.second, 3, f.seed, 0x71FF_A2A5_4ADE_0002)]
}

/// A triangle wave of period 1, from 0 at whole numbers to 1 half way: a
/// lobe's outline round the shade without a sine.
fn wave(t: f64) -> f64 {
    1.0 - (2.0 * t.rem_euclid(1.0) - 1.0).abs()
}

/// One cell of the shell: where it is unrolled, and its piece.
#[derive(Clone, Copy)]
struct Spot {
    /// round the axis, 0 to a whole turn
    angle: f64,
    /// its distance from the axis
    out: f64,
    /// down the section from the crown, in cells
    arc: f64,
}

pub(super) fn tiffany(r: &mut Room) {
    let ((_, _, h), lo, hi) = (r.size(), r.lo, r.hi);
    // (A shade is never more than twice the lamp's height across: Tiffany's
    // are about two thirds of it. A box far wider than it is tall has the
    // lamp in its middle at that width, and not a shade hundreds of cells
    // across and a few tall, which would be a disc of hundreds of
    // thousands of cells that is no lamp.)
    let (w, d) = (hi[0] - lo[0], hi[1] - lo[1]);
    let size = w.min(d).min(2 * h);
    let sq = Square { x0: lo[0] + (w - size) / 2, y0: lo[1] + (d - size) / 2, s: size };
    if size < 3 || h < 5 {
        return r.lamp(lo, hi);
    }
    let form = form(&r.f);
    let glazing = glazing(&r.f);
    let mut numbers = Numbers(r.f.seed ^ 0x71FF_A2A5_4ADE_0003);
    let mut c = Cells::new(lo, hi);
    let (mx, my) = sq.middle();
    let rim = size as f64 / 2.0;
    let crown = (0.12 * size as f64).max(1.0);
    let tall = share(size, if form == Form::Irregular { 0.55 } else { 0.45 }, 2, (h * 3 / 5).max(2));
    let (bottom, top) = (hi[2] - tall, hi[2]);
    // the profile: how far out the shade is at each height, from the rim (t = 0) to the crown (t = 1)
    let radius = |t: f64| match form {
        Form::Cone => rim + (crown - rim) * t,
        _ => {
            let skirt = 1.0 / 6.0;
            if t < skirt { rim } else { crown + (rim - crown) * (1.0 - ((t - skirt) / (1.0 - skirt)).powi(2)).max(0.0).sqrt() }
        }
    };
    let at = |z: i32| radius(((z - bottom) as f64 + 0.5) / tall as f64);
    // the arc down the section to each layer, from the crown
    let mut arc = vec![0.0; tall as usize];
    for k in (0..tall as usize - 1).rev() {
        let (a, b) = (at(bottom + k as i32), at(bottom + k as i32 + 1));
        arc[k] = arc[k + 1] + (1.0 + (a - b) * (a - b)).sqrt();
    }
    let arc_of = |z: i32| arc[(z - bottom) as usize] + 0.5;
    let whole = arc[0] + 1.0;
    let inside = |p: [i32; 3]| {
        if p[2] < bottom || p[2] >= top {
            return false;
        }
        let (u, v) = (p[0] as f64 + 0.5 - mx, p[1] as f64 + 0.5 - my);
        u * u + v * v < at(p[2]) * at(p[2])
    };
    let piece = (size / 8).clamp(3, 6) as f64;
    let cap = (whole * 0.08).max(1.0);
    // the shell: cells of the solid with a cell not of it beside them, above them, or at a corner of either (not below: the shade is open underneath)
    let wall = 1 + (size >= 48) as i32;
    let mut shell: Vec<([i32; 3], Spot)> = Vec::new();
    for z in bottom..top {
        // (a cell nearer the axis than every layer it looks at, by more than its reach, is inside the shade and no part of the shell: asked of no neighbour)
        let deep = (z..=z + wall).map(|zz| if zz < top { at(zz) } else { 0.0 }).fold(f64::MAX, f64::min) - wall as f64 * 1.5 - 0.01;
        for y in sq.y0..sq.y0 + size {
            for x in sq.x0..sq.x0 + size {
                let p = [x, y, z];
                if !inside(p) {
                    continue;
                }
                let (u, v) = (x as f64 + 0.5 - mx, y as f64 + 0.5 - my);
                if deep > 0.0 && u * u + v * v < deep * deep {
                    continue;
                }
                let edge = (0..=wall).any(|dz| (-wall..=wall).any(|dy| (-wall..=wall).any(|dx| !inside([x + dx, y + dy, z + dz]))));
                if edge {
                    shell.push((p, Spot { angle: angle_of(u, v), out: (u * u + v * v).sqrt(), arc: arc_of(z) }));
                }
            }
        }
    }
    // The bulb (three from 24 across) under the crown, on the stem: laid
    // first, so that in a shade too small to be hollow the shell gives way
    // to it and every lamp has its light.
    let stem_w = if size % 2 == 0 { 2 } else { 1 };
    let at_axis = (sq.x0 + (size - stem_w) / 2, sq.y0 + (size - stem_w) / 2);
    let crown_z = top - ((cap.ceil() as i32).max(1)).min(tall - 1);
    let bulb = (1 + (size >= 16) as i32).min(crown_z - lo[2] - 3).max(1);
    let lit_lo = crown_z - bulb;
    c.fill([at_axis.0, at_axis.1, crown_z], [at_axis.0 + stem_w, at_axis.1 + stem_w, top], BRONZE);
    c.light([at_axis.0, at_axis.1, lit_lo], [at_axis.0 + stem_w, at_axis.1 + stem_w, crown_z], true);
    if size >= 24 {
        for dx in [-stem_w, stem_w] {
            c.light([at_axis.0 + dx, at_axis.1, lit_lo], [at_axis.0 + dx + stem_w, at_axis.1 + stem_w, crown_z], true);
        }
    }
    // the irregular lower edge: lobes, or for wisteria the flowers' tips
    let flowers = racemes(size, whole, &mut numbers);
    let edge = |s: &Spot| -> f64 {
        if form != Form::Irregular {
            return f64::MAX;
        }
        let lobes = (size / 6).max(6) as f64;
        let mut lowest = whole - 0.25 * whole * (1.0 - wave(s.angle / TAU * lobes));
        if glazing == Glazing::Wisteria {
            for f in &flowers {
                if ((s.angle - f.angle + PI).rem_euclid(TAU) - PI).abs() * s.out < f.wide {
                    lowest = lowest.max(f.tip);
                }
            }
        }
        lowest
    };
    shell.retain(|(_, s)| s.arc <= edge(s));
    // The crown: a bronze cap over the hole, and for an irregular shade from 32 across an openwork of bronze branches below it.
    let openwork = form == Form::Irregular && size >= 32;
    let mut pieces: Vec<(i64, u8)> = Vec::with_capacity(shell.len());
    for (_, s) in &shell {
        let id = if s.arc < cap || s.out < crown + 0.5 {
            (-1, BRONZE)
        } else if openwork && s.arc < whole * 0.2 {
            let branch = (s.angle / TAU * 8.0 + 0.5).fract() - 0.5;
            if branch.abs() * TAU / 8.0 * s.out < 0.8 || (s.arc - whole * 0.13).abs() < 0.6 { (-1, BRONZE) } else { (-2, 0) }
        } else {
            glass(glazing, s, whole, piece, size, &flowers, r.f.seed)
        };
        pieces.push(id);
    }
    // the foil: a glass cell beside a cell of another piece, on the side whose number is the larger; and the rim
    // (keyed as the cells are, with their one-multiply hasher: a shade 700 across is 400,000 cells of shell)
    let index: std::collections::HashMap<u64, usize, std::hash::BuildHasherDefault<super::cells::Packed>> = shell.iter().enumerate().map(|(n, (p, _))| (key(*p), n)).collect();
    for (n, (p, _)) in shell.iter().enumerate() {
        let (id, colour) = pieces[n];
        if id == -2 {
            continue;
        }
        if id == -1 {
            c.put(*p, BRONZE);
            continue;
        }
        let near = |d: [i32; 3]| index.get(&key([p[0] + d[0], p[1] + d[1], p[2] + d[2]])).map(|m| pieces[*m]);
        let rim = near([0, 0, -1]).is_none() && !inside([p[0], p[1], p[2] - 1]);
        let lined = rim || [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]].into_iter().any(|d| near(d).is_some_and(|(other, _)| other != id && (other < id || other < 0)));
        c.put(*p, if lined { FOIL } else { colour });
    }
    // The base: a domed foot, and a stem up to the bulb; for wisteria a trunk with roots.
    let foot = share(h, 0.1, 1, 4).min(lit_lo - lo[2] - 1).max(1);
    let spread = (0.35 * size as f64).max(stem_w as f64 / 2.0 + 0.5);
    let disc = |c: &mut Cells, z: i32, radius: f64| {
        for y in sq.y0..sq.y0 + size {
            for x in sq.x0..sq.x0 + size {
                let (u, v) = (x as f64 + 0.5 - mx, y as f64 + 0.5 - my);
                let axis = (at_axis.0..at_axis.0 + stem_w).contains(&x) && (at_axis.1..at_axis.1 + stem_w).contains(&y);
                if u * u + v * v < radius * radius || axis {
                    c.put([x, y, z], BRONZE);
                }
            }
        }
    };
    for k in 0..foot {
        let t = k as f64 / foot as f64;
        disc(&mut c, lo[2] + k, spread * (1.0 - 0.6 * t * t));
    }
    let trunk = glazing == Glazing::Wisteria && size >= 12;
    let mut from = lo[2] + foot;
    if trunk {
        // a trunk narrowing over a third of the stem, and roots out over the foot
        let rise = ((lit_lo - from) / 3).max(1);
        for k in 0..rise {
            disc(&mut c, from + k, (spread * 0.5) * (1.0 - k as f64 / rise as f64) + stem_w as f64 / 2.0);
        }
        let roots = 5;
        for k in 0..roots {
            let angle = TAU * k as f64 / roots as f64 + 0.3;
            let (cs, sn) = super::cells::cos_sin(angle);
            let points: Vec<[f64; 3]> = (0..=8).map(|m| {
                let t = m as f64 / 8.0;
                [mx + cs * spread * t, my + sn * spread * t, (from as f64 + 1.5 - 1.5 * t).max(lo[2] as f64 + 0.5)]
            }).collect();
            c.stroke(&points, 1, BRONZE, None);
        }
        from += rise;
    } else if h >= 20 {
        // a stick base ribbed with a ring every four cells
        for z in (from + 2..lit_lo - 1).step_by(4) {
            disc(&mut c, z, stem_w as f64 / 2.0 + 0.6);
        }
    }
    c.pole([at_axis.0, at_axis.1, from], [at_axis.0 + stem_w, at_axis.1 + stem_w, lit_lo], 2, BRONZE);
    c.lay(r);
}

/// A raceme of wisteria: its angle round the shade, how far down the
/// section it starts and where its tip is, and its half width.
struct Raceme {
    angle: f64,
    start: f64,
    tip: f64,
    wide: f64,
}

/// The racemes of a shade `size` across with a section `whole` long: one
/// every five cells or so round the rim, at least six, each hanging from
/// about a third of the way down to near the rim, the seed moving each a
/// little.
fn racemes(size: i32, whole: f64, numbers: &mut Numbers) -> Vec<Raceme> {
    let n = ((PI * size as f64 / 5.0).round() as usize).max(6);
    (0..n)
        .map(|k| {
            let (a, b, c) = (numbers.unit(), numbers.unit(), numbers.unit());
            Raceme { angle: TAU * (k as f64 + 0.3 * (a - 0.5)) / n as f64, start: whole * (0.32 + 0.1 * b), tip: whole * (0.86 + 0.2 * c), wide: (size as f64 / 16.0).clamp(1.0, 3.0) }
        })
        .collect()
}

/// The piece a cell of glass is in, as a number unique to the piece, and its colour.
fn glass(glazing: Glazing, s: &Spot, whole: f64, piece: f64, size: i32, flowers: &[Raceme], seed: u64) -> (i64, u8) {
    let g = |k: usize| GLASS_AT[k];
    // the ground: rows round the shade, each as tall as its pieces are wide, staggered by half a piece as bricks in a wall
    let rows = (whole / piece).ceil().max(1.0) as i64;
    let row = ((s.arc / piece) as i64).min(rows - 1);
    let around = ((TAU * s.out / piece / 4.0).round().max(1.0) * 4.0) as i64;
    let col = ((s.angle / TAU * around as f64 + if row % 2 == 1 { 0.5 } else { 0.0 }).floor() as i64).rem_euclid(around);
    let ground_id = 1 + row * 4096 + col;
    // colours graded from dark at the crown to light at the rim, a band two rows above the rim, and now and then a piece a tone off
    let grade = |row: i64| ((row * 4 / rows) as usize).min(3);
    let mut tone = grade(row);
    let jitter = Numbers(seed ^ (ground_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)).unit();
    if jitter < 0.15 && tone < 3 {
        tone += 1;
    }
    let ground = if rows >= 4 && row == rows - 3 { (ground_id, g(4)) } else { (ground_id, g(tone)) };
    // (a shade under 16 across has room for nothing but the ground)
    if size < 16 {
        return ground;
    }
    match glazing {
        Glazing::Geometric => ground,
        Glazing::Dragonfly => {
            // dragonflies round the lower third, heads down towards the rim
            let n = ((PI * size as f64 / 18.0).floor() as i64).max(3);
            let k = (s.angle / TAU * n as f64).round() as i64;
            let centre = TAU * k as f64 / n as f64;
            let du = ((s.angle - centre + PI).rem_euclid(TAU) - PI) * s.out;
            let band = whole / 3.0;
            let dv = s.arc - (whole - band * 0.55);
            let span = TAU * s.out / n as f64 * 0.46;
            let id = |part: i64| 1_000_000 + k.rem_euclid(n) * 16 + part;
            let body = if size >= 32 { 1.0 } else { 0.5 };
            if size >= 32 && (dv - band * 0.38).abs() < 0.6 && (du.abs() - 1.0).abs() < 0.6 {
                return (id(1), g(6));
            }
            if du.abs() < body && dv > -band * 0.5 && dv < band * 0.4 {
                return (id(0), g(5));
            }
            // two pairs of wings, each a lobe as long as half the dragonfly's share of the round and a fifth of the band deep
            for (pair, middle) in [(2, band * 0.2), (4, -band * 0.12)] {
                let (a, b) = (span / 2.0, (band * 0.2).max(1.0));
                let off = du.abs() - a;
                if (off / a).powi(2) + ((dv - middle) / b).powi(2) < 1.0 {
                    return (id(pair + (du > 0.0) as i64), g(7));
                }
            }
            ground
        }
        Glazing::Wisteria => {
            // sky at the crown, leaves in the upper half, flowers hanging, a pale ground between them low down
            for (k, f) in flowers.iter().enumerate() {
                let du = ((s.angle - f.angle + PI).rem_euclid(TAU) - PI) * s.out;
                let t = (s.arc - f.start) / (f.tip - f.start);
                if (0.0..=1.0).contains(&t) && du.abs() < f.wide * (1.0 - t * 0.8) + 0.3 {
                    // small round pieces two cells tall, side by side, in three tones by the height of the piece
                    let high = ((s.arc - f.start) / 2.0) as i64;
                    let tone = [7, 6, 5][(((high * 2) as f64 + 1.0) / (f.tip - f.start) * 3.0).clamp(0.0, 2.0) as usize];
                    return (2_000_000 + k as i64 * 1000 + high * 2 + (du > 0.0) as i64, g(tone));
                }
            }
            // (by the middle of the row, so that a piece is one colour)
            let middle = (row as f64 + 0.5) * piece;
            if middle < whole * 0.15 {
                (ground_id, g(4))
            } else if middle < whole * 0.5 {
                (ground_id, g(if jitter < 0.5 { 0 } else { 1 }))
            } else {
                (ground_id, g(if jitter < 0.5 { 2 } else { 3 }))
            }
        }
    }
}
