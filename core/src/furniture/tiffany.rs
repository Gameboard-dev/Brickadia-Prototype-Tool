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
//! The cells of the shade's outside are laid as the game's sloped pieces,
//! each the piece nearest the corners of its cell that are in the solid
//! (`smooth`), so the outline follows the cone or dome and is not a
//! staircase of cubes; the rim, the stem, the finial and the foot are the
//! game's rounded microbricks, poles and round slabs (the user's review,
//! 2026-11-19; docs/plan/furniture.md Part 6, pass 1).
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
use crate::shapes::CUBE;
use crate::special::{upright_towards, Piece, Special};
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
    /// The shade's radius at its layer, which every cell of the layer
    /// shares: what a piece's width round the shade is measured at, so
    /// that the cells of one layer, inner and outer, fall in the same
    /// pieces. (Measured at each cell's own distance, a cell a step in from
    /// its neighbour had another count of pieces round the shade, and the
    /// two were cut apart by foil that was no line of the design.)
    reach: f64,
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
    // a finial over the crown, a twelfth of the shade across tall (from 12 across, and room for it)
    let fin = if size >= 12 && h >= 12 { (size / 12).clamp(1, 3) } else { 0 };
    let tall = share(size, if form == Form::Irregular { 0.55 } else { 0.45 }, 2, ((h - fin) * 3 / 5).max(2));
    let (bottom, top) = (hi[2] - fin - tall, hi[2] - fin);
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
    let arc_of = |z: i32| arc[(z - bottom).clamp(0, tall - 1) as usize] + 0.5;
    let whole = arc[0] + 1.0;
    let inside = |p: [i32; 3]| {
        if p[2] < bottom || p[2] >= top {
            return false;
        }
        let (u, v) = (p[0] as f64 + 0.5 - mx, p[1] as f64 + 0.5 - my);
        u * u + v * v < at(p[2]) * at(p[2])
    };
    // Which corners of the cell at `p` are in the solid of revolution: the
    // shade's outline at the cell's corners and not its middle, which is
    // what gives each cell of its outside the sloped piece that follows the
    // curve (see `smooth`).
    let corners = |p: [i32; 3]| -> u8 {
        let mut m = 0u8;
        for k in 0..8u8 {
            let (x, y, z) = ((p[0] + (k & 1) as i32) as f64, (p[1] + (k >> 1 & 1) as i32) as f64, p[2] + (k >> 2) as i32);
            if z < bottom || z > top {
                continue;
            }
            let reach = radius((z - bottom) as f64 / tall as f64);
            let (u, v) = (x - mx, y - my);
            if u * u + v * v < reach * reach - 1e-9 {
                m |= 1 << k;
            }
        }
        m
    };
    // (sloped pieces where they are wanted, as every kind lays them: `Room::sloped`)
    let slopes = r.sloped(1, 1);
    let piece = piece_size(size);
    let cap = (whole * 0.08).max(1.0);
    // The shell: cells of the solid with a cell not of it beside them,
    // above them, or at a corner of either (not below: the shade is open
    // underneath); and the cells just outside it that hold most of a cell
    // of it, which the sloped pieces need to close the curve. Each with its
    // piece: a cube, or the sloped piece nearest its corners.
    let wall = 1 + (size >= 48) as i32;
    let mut shell: Vec<([i32; 3], Spot, u8)> = Vec::new();
    for z in bottom..top {
        // (a cell nearer the axis than every layer it looks at, by more than its reach, is inside the shade and no part of the shell: asked of no neighbour)
        let deep = (z..=z + wall).map(|zz| if zz < top { at(zz) } else { 0.0 }).fold(f64::MAX, f64::min) - wall as f64 * 1.5 - 0.01;
        for y in sq.y0..sq.y0 + size {
            for x in sq.x0..sq.x0 + size {
                let p = [x, y, z];
                let (u, v) = (x as f64 + 0.5 - mx, y as f64 + 0.5 - my);
                let spot = Spot { angle: angle_of(u, v), out: (u * u + v * v).sqrt(), reach: at(z), arc: arc_of(z) };
                if !inside(p) {
                    let m = corners(p);
                    if let Some(shape) = smooth(m).filter(|_| slopes && m.count_ones() >= 5) {
                        shell.push((p, spot, shape));
                    }
                    continue;
                }
                if deep > 0.0 && u * u + v * v < deep * deep {
                    continue;
                }
                let edge = (0..=wall).any(|dz| (-wall..=wall).any(|dy| (-wall..=wall).any(|dx| !inside([x + dx, y + dy, z + dz]))));
                if edge {
                    let shape = if slopes { smooth(corners(p)).unwrap_or(CUBE) } else { CUBE };
                    shell.push((p, spot, shape));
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
    // the finial: a pole over the crown's middle
    if fin > 0 {
        c.pole([at_axis.0, at_axis.1, top], [at_axis.0 + stem_w, at_axis.1 + stem_w, top + fin], 2, BRONZE);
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
                if ((s.angle - f.angle + PI).rem_euclid(TAU) - PI).abs() * s.reach < f.wide {
                    lowest = lowest.max(f.tip);
                }
            }
        }
        lowest
    };
    shell.retain(|(_, s, _)| s.arc <= edge(s));
    // The crown: a bronze cap over the hole, and for an irregular shade from 32 across an openwork of bronze branches below it.
    let openwork = form == Form::Irregular && size >= 32;
    let mut pieces: Vec<(i64, u8)> = Vec::with_capacity(shell.len());
    for (_, s, _) in &shell {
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
    // The foil: a glass cell beside a cell of another piece of glass, or of
    // an opening, on the side whose number is the larger; never beside the
    // bronze, which is metal already, so that the metal is the one line a
    // join needs and no more (a line of foil round the crown and the rim
    // beside their bronze was two cells of metal to every edge). And the
    // rim: the lowest cell of the shell round the edge, a band of bronze,
    // each cell where the band turns a corner in plan the game's rounded
    // microbrick, so that its outline is round and not a staircase.
    // (keyed as the cells are, with their one-multiply hasher: a shade 700 across is 400,000 cells of shell)
    let index: std::collections::HashMap<u64, usize, std::hash::BuildHasherDefault<super::cells::Packed>> = shell.iter().enumerate().map(|(n, (p, ..))| (key(*p), n)).collect();
    for (n, (p, _, shape)) in shell.iter().enumerate() {
        let (id, colour) = pieces[n];
        if id == -2 {
            continue;
        }
        let near = |d: [i32; 3]| index.get(&key([p[0] + d[0], p[1] + d[1], p[2] + d[2]])).map(|m| pieces[*m]);
        let rim = near([0, 0, -1]).is_none() && !inside([p[0], p[1], p[2] - 1]);
        let out = |d: [i32; 3]| near(d).is_none() && !inside([p[0] + d[0], p[1] + d[1], p[2] + d[2]]);
        let colour = if id == -1 || rim {
            BRONZE
        } else if [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]].into_iter().any(|d| near(d).is_some_and(|(other, _)| other != id && (other == -2 || (other >= 0 && other < id)))) {
            FOIL
        } else {
            colour
        };
        let (ox, oy) = (if p[0] as f64 + 0.5 > mx { 1 } else { -1 }, if p[1] as f64 + 0.5 > my { 1 } else { -1 });
        if rim && slopes && out([ox, 0, 0]) && out([0, oy, 0]) {
            // (solid towards the axis, rounded away from it, as the bar stool's foot ring's corners)
            let special = Special::new(Piece::RoundCorner, upright_towards(Piece::RoundCorner, [ox < 0, oy < 0]));
            c.shaped(*p, CUBE, special, BRONZE);
        } else if *shape == CUBE {
            c.put(*p, colour);
        } else {
            c.shaped(*p, *shape, Special::NONE, colour);
        }
    }
    // The base, in the game's round bricks: a domed foot of round slabs,
    // each narrower than the one under it, and a stem of poles; for
    // wisteria a trunk with roots. A slab is the game's round brick or
    // plate where one is exactly its size and a short pole otherwise
    // (`Room::disc`), so the foot is round in plan at any size, where it
    // was stepped out of cells.
    let foot = share(h, 0.1, 1, 4).min(lit_lo - lo[2] - 1).max(1);
    let spread = (0.35 * size as f64).max(stem_w as f64 / 2.0 + 0.5);
    // (a slab `radius` out, as wide as the nearest whole number of cells that keeps it on the stem's middle, and no narrower than the stem)
    let slab = |c: &mut Cells, z: (i32, i32), radius: f64| {
        let mut across = ((2.0 * radius).round() as i32).clamp(stem_w, size);
        if (across - stem_w) % 2 != 0 {
            across += 1;
        }
        let across = across.min(size);
        let (x0, y0) = (at_axis.0 - (across - stem_w) / 2, at_axis.1 - (across - stem_w) / 2);
        c.disc([x0, y0, z.0], [x0 + across, y0 + across, z.1], BRONZE);
    };
    for k in 0..foot {
        let t = k as f64 / foot as f64;
        slab(&mut c, (lo[2] + k, lo[2] + k + 1), spread * (1.0 - 0.6 * t * t));
    }
    let trunk = glazing == Glazing::Wisteria && size >= 12;
    let mut from = lo[2] + foot;
    if trunk {
        // a trunk narrowing over a third of the stem, and roots out over the foot
        let rise = ((lit_lo - from) / 3).max(1);
        for k in 0..rise {
            slab(&mut c, (from + k, from + k + 1), (spread * 0.5) * (1.0 - k as f64 / rise as f64) + stem_w as f64 / 2.0);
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
    }
    // the stem: poles, between round collars every four cells on a lamp from 20 tall (a stick base, ribbed)
    let mut at = from;
    if !trunk && h >= 20 {
        for z in (from + 2..lit_lo - 1).step_by(4) {
            c.pole([at_axis.0, at_axis.1, at], [at_axis.0 + stem_w, at_axis.1 + stem_w, z], 2, BRONZE);
            slab(&mut c, (z, z + 1), stem_w as f64 / 2.0 + 1.0);
            at = z + 1;
        }
    }
    c.pole([at_axis.0, at_axis.1, at], [at_axis.0 + stem_w, at_axis.1 + stem_w, lit_lo], 2, BRONZE);
    c.lay(r);
}

/// How long a piece of the ground's glass is, along and down the shade,
/// for a shade `size` across: two fifths of it, from 5 to 9 cells. Each
/// piece has a cell of foil on two of its sides, so a piece of `p` is
/// `(p - 1)^2 / p^2` glass on the face of the shade, and less in the
/// shell, whose cells meet across its steps as well: at the usual 14
/// across, 5.6 cells. (It was an eighth, 3 to 6: at 14 across, pieces of
/// 3, which is glass in four cells of nine and foil in five, and the metal
/// read as a brown shade with glass between, the user's "all brown". A
/// third, 4 to 7, still left as much foil as glass in a small cone.) A
/// large shade has many pieces all the same: 9 cells is 36 cm at
/// furniture scale, the size of Tiffany's larger pieces.
fn piece_size(size: i32) -> f64 {
    (size as f64 / 2.5).clamp(5.0, 9.0)
}

/// The sloped piece of the game nearest a cell whose corners in a solid
/// are `corners` (bit `x | y << 1 | z << 2`, as `shapes` numbers them):
/// the cube for all eight, the piece of exactly those corners where there
/// is one, and otherwise the piece one corner off, more corners before
/// fewer; `None` if no piece is within one corner. Not the inner corner,
/// whose mask is not its corners (`shapes`): the cut cube holds the same
/// seven.
///
/// A table of the 256, made once. This is the shade's own small rule and
/// not the cell-by-cell fitter's (`fit_volume`), which samples each cell
/// many times and joins the result into the fewest bricks: the shade's
/// cells carry colours piece by piece, and are laid as they are.
fn smooth(corners: u8) -> Option<u8> {
    use crate::shapes::{all_masks, shape_info, Kind};
    static TABLE: std::sync::OnceLock<[Option<u8>; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let shapes: Vec<u8> = all_masks().into_iter().filter(|m| shape_info(*m).is_some_and(|i| i.kind != Kind::Inner)).collect();
        let mut t = [None; 256];
        for m in 0..=255u8 {
            t[m as usize] = shapes.iter().copied().min_by_key(|v| ((m ^ v).count_ones(), 8 - v.count_ones(), *v)).filter(|v| (m ^ v).count_ones() <= 1);
        }
        t
    })[corners as usize]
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
    let around = ((TAU * s.reach / piece / 4.0).round().max(1.0) * 4.0) as i64;
    let col = ((s.angle / TAU * around as f64 + if row % 2 == 1 { 0.5 } else { 0.0 }).floor() as i64).rem_euclid(around);
    let ground_id = 1 + row * 4096 + col;
    // Colours graded from the crown to the rim, a band two rows above the
    // rim, a piece in four a tone on, and one in twelve the bright jewel:
    // so that even a small shade of two or three rows has four or five
    // colours of glass and not two (it was one piece in seven a tone on
    // and no jewels, which at 16 across left two colours).
    let grade = |row: i64| ((row * 4 / rows) as usize).min(3);
    let mut tone = grade(row);
    let jitter = Numbers(seed ^ (ground_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)).unit();
    if jitter < 0.25 {
        tone = (tone + 1) % 4;
    }
    let ground = if rows >= 4 && row == rows - 3 { (ground_id, g(4)) } else if jitter > 11.0 / 12.0 { (ground_id, g(6)) } else { (ground_id, g(tone)) };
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
            let du = ((s.angle - centre + PI).rem_euclid(TAU) - PI) * s.reach;
            let band = whole / 3.0;
            let dv = s.arc - (whole - band * 0.55);
            let span = TAU * s.reach / n as f64 * 0.46;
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
                let du = ((s.angle - f.angle + PI).rem_euclid(TAU) - PI) * s.reach;
                let t = (s.arc - f.start) / (f.tip - f.start);
                if (0.0..=1.0).contains(&t) && du.abs() < f.wide * (1.0 - t * 0.8) + 0.3 {
                    // Pieces three cells tall across the raceme, in three tones by
                    // the height of the piece. (They were two cells tall and two to
                    // a row, which made a raceme of 2-cell pieces each with a cell
                    // of foil: more metal than glass.)
                    let high = ((s.arc - f.start) / 3.0) as i64;
                    let tone = [7, 6, 5][(((high * 3) as f64 + 1.5) / (f.tip - f.start) * 3.0).clamp(0.0, 2.0) as usize];
                    return (2_000_000 + k as i64 * 1000 + high, g(tone));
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
