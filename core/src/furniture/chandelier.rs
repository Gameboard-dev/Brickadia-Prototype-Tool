//! The grand chandeliers: Georgian, Maria Theresa, Basket and Gasolier
//! (docs/plan/furniture.md Part 4), their lights and detail growing with
//! their size, as the user asked on 2026-11-18. The plain brass chandelier
//! there was is gone at the user's request; a chandelier too small for any
//! of these is the pendant of `lights`.
//!
//! A chandelier hangs from the top of its box, the ceiling: a rose, a rod
//! or from 40 cells across a chain, a canopy, and under it the design's
//! body. Its parts are drawn as cells (`cells`) in the largest square of
//! its plan, and where its arms come in fours they are drawn in one
//! quarter and turned into the other three, so that it is the same seen
//! from every side, brick for brick.
//!
//! The arm is the S of a Georgian arm: a cubic BÃ©zier in the plane through
//! the axis, from the arm plate down, out and up to the candle. Festoons
//! sag as a parabola, not a catenary: `cosh` is not the same in the last
//! bit on every machine, and over these spans the two differ by under a
//! cell. Angles are turned by `cells::cos_sin` for the same reason.
//!
//! Glass (drops, beads, a Georgian stem, a gas shade) is the furniture's
//! glass number, which the exporter writes as the game's glass and, on a
//! chandelier, as glass a player walks through: a chandelier hangs at head
//! height, and a string of beads one cell thick that stopped a player
//! would be one to snag on (decided here, 2026-11-18, the user having left
//! it open). Its frame of metal stops a player as any brick does.

use super::cells::{cos_sin, Cells, Square};
use super::lights::{chandelier_lights, pendant};
use super::parts::{share, Room};
use super::settings::picked;
use super::{Furniture, GLASS, LINEN, METAL};
use std::f64::consts::TAU;

/// The designs, in the order the panel lists them after Random.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Design {
    /// a stem of glass vases and balls, arms in tiers, drops and festoons
    Georgian,
    /// no stem: a frame of bands between a crown ring and an arm ring, strung with beads, round empty space
    MariaTheresa,
    /// no arms: candles on a hoop, a tent of bead strings above it and a bag below
    Basket,
    /// thick brass arms to glass tulips round a bulb, no drops
    Gasolier,
}

const DESIGNS: [Design; 4] = [Design::Georgian, Design::MariaTheresa, Design::Basket, Design::Gasolier];

/// The design a chandelier has: its own setting, or its seed's pick.
pub(super) fn design(f: &Furniture) -> Design {
    DESIGNS[picked(f.choice, DESIGNS.len(), f.seed, 0xC4A2_D311_E2B0_77A1)]
}

/// What a chandelier is drawn with.
struct Ch {
    c: Cells,
    sq: Square,
    /// the middle of its plan
    mid: (f64, f64),
    /// the radius of its plan, half the square's side
    radius: f64,
    /// how thick an arm is: odd in a square of odd side and even in an even one, so that an arm along an axis lies on the axis
    a: i32,
    floor: i32,
    top: i32,
    height: i32,
}

impl Ch {
    /// The point at distance `along` from the axis at `angle`, at height `z`.
    fn at(&self, angle: f64, along: f64, z: f64) -> [f64; 3] {
        let (c, s) = cos_sin(angle);
        [self.mid.0 + along * c, self.mid.1 + along * s, z]
    }

    /// The layers `z0..z1` of a flat round, `radius` about the axis: the
    /// cells whose middles are nearer the axis than that, and the cells of
    /// the axis itself however small it is. The same set turned a quarter.
    fn disc(&mut self, z0: i32, z1: i32, radius: f64, colour: u8) {
        let (s, half) = (self.sq.s, self.sq.s as f64 / 2.0);
        let band = (s - self.a.min(s)) / 2;
        for z in z0..z1 {
            for j in 0..s {
                for i in 0..s {
                    let (u, v) = (i as f64 + 0.5 - half, j as f64 + 0.5 - half);
                    let axis = (band..s - band).contains(&i) && (band..s - band).contains(&j);
                    if u * u + v * v < radius * radius || axis {
                        self.c.put([self.sq.x0 + i, self.sq.y0 + j, z], colour);
                    }
                }
            }
        }
    }

    /// A ring `radius` about the axis at height `z`, `thick` cells: a
    /// quarter of it, turned into the other three, so that it closes.
    fn ring(&mut self, z: f64, radius: f64, thick: i32, colour: u8) {
        let steps = ((radius * 2.0) as usize).max(4);
        let points: Vec<[f64; 3]> = (0..=steps).map(|n| self.at(TAU / 4.0 * n as f64 / steps as f64, radius, z)).collect();
        let sq = self.sq;
        self.c.stroke(&points, thick, colour, Some(&sq));
    }

    /// An arm at `angle` from `(r0, z0)` to `(r1, z1)`, dipping `dip` below
    /// its start on the way: the S of the module's comment.
    fn arm(&mut self, angle: f64, (r0, z0): (f64, f64), (r1, z1): (f64, f64), dip: f64, thick: i32, colour: u8, sym: bool) -> Vec<[f64; 3]> {
        let long = r1 - r0;
        let control = [(r0, z0), (r0 + 0.6 * long, z0 - dip), (r1, z0 - dip), (r1, z1)];
        let steps = ((long + dip + (z1 - z0).abs()) * 3.0).ceil().max(8.0) as usize;
        let points: Vec<[f64; 3]> = (0..=steps)
            .map(|n| {
                let t = n as f64 / steps as f64;
                let u = 1.0 - t;
                let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                let (r, z) = (0..4).fold((0.0, 0.0), |(r, z), k| (r + w[k] * control[k].0, z + w[k] * control[k].1));
                self.at(angle, r, z)
            })
            .collect();
        let sq = self.sq;
        self.c.stroke(&points, thick, colour, sym.then_some(&sq));
        points
    }

    /// A string of glass from `from` to `to`, sagging `sag` at its middle: a festoon, or one string of a tent or bag.
    fn string(&mut self, from: [f64; 3], to: [f64; 3], sag: f64, sym: bool) {
        let long = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2) + (to[2] - from[2]).powi(2)).sqrt();
        let steps = (long * 3.0).ceil().max(2.0) as usize;
        let points: Vec<[f64; 3]> = (0..=steps)
            .map(|n| {
                let t = n as f64 / steps as f64;
                let drop = sag * (1.0 - (2.0 * t - 1.0) * (2.0 * t - 1.0));
                [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t - drop]
            })
            .collect();
        let sq = self.sq;
        self.c.stroke(&points, 1, GLASS, sym.then_some(&sq));
    }

    /// The cell a stroke of thickness `thick` lays lowest under a point: the one a drop hangs from.
    fn under(&self, p: [f64; 3], thick: i32) -> [i32; 3] {
        let corner = p.map(|v| (v - thick as f64 / 2.0 + 0.5).floor() as i32);
        [corner[0] + (thick - 1) / 2, corner[1] + (thick - 1) / 2, corner[2]]
    }

    /// Glass hung `long` under the cell under `p`.
    fn drop_from(&mut self, p: [f64; 3], thick: i32, long: i32, sym: bool) {
        let (cell, sq) = (self.under(p, thick), self.sq);
        self.c.hang(cell, long, GLASS, sym.then_some(&sq));
    }

    /// A light `thick` across, `tall` high, standing at `p`: a flame or a bulb, turned into all four quarters if `sym`.
    fn light(&mut self, p: [f64; 3], thick: i32, tall: i32, sym: bool) {
        let corner = p.map(|v| (v - thick as f64 / 2.0 + 0.5).floor() as i32);
        let (lo, hi) = ([corner[0], corner[1], p[2] as i32], [corner[0] + thick, corner[1] + thick, p[2] as i32 + tall]);
        for k in 0..if sym { 4 } else { 1 } {
            let (lo, hi) = self.sq.turn_box(lo, hi, k);
            self.c.light(lo, hi, true);
        }
    }

    /// What stands at the end of an arm at `p` (its nozzle, at the height
    /// the arm ends): a bobÃ¨che, a cup, a candle and its flame; or for a
    /// gasolier a cup, a bulb and a glass tulip round it. Drops hang from
    /// the bobÃ¨che's rim if `drops`.
    fn end(&mut self, angle: f64, p: [f64; 3], gas: bool, drops: bool, sym: bool) {
        let (a, r) = (self.a, self.radius);
        let sq = self.sq;
        let z = p[2].floor();
        let column = |ch: &mut Ch, z0: f64, z1: f64, colour: u8| {
            let points: Vec<[f64; 3]> = [z0, z1 - 1.0].map(|z| [p[0], p[1], z]).into_iter().filter(|q| q[2] >= z0).collect();
            ch.c.stroke(&points, a, colour, sym.then_some(&sq));
        };
        // the bobÃ¨che, a dish wider than the arm, as many cells across as a twelfth of the radius, at least the arm and two
        let wide = (0.06 * r).max(a as f64 / 2.0 + 1.0);
        let dish: Vec<[f64; 3]> = (0..=16).map(|n| [p[0] + wide * cos_sin(TAU * n as f64 / 16.0).0, p[1] + wide * cos_sin(TAU * n as f64 / 16.0).1, z]).collect();
        if !gas {
            for q in &dish {
                self.c.stroke(&[*q, [p[0], p[1], z]], 1, METAL, sym.then_some(&sq));
            }
        }
        column(self, z + 1.0, z + 2.0, METAL);
        if gas {
            // a bulb in a tulip of glass widening upwards, open at the top
            let bulb = 1 + (r >= 20.0) as i32;
            self.light([p[0], p[1], z + 2.0], a, bulb, sym);
            let tall = bulb + 2;
            for k in 0..tall {
                let spread = a as f64 / 2.0 + 0.5 + (k as f64 + 1.0) * 0.5;
                let rim: Vec<[f64; 3]> = (0..=24).map(|n| [p[0] + spread * cos_sin(TAU * n as f64 / 24.0).0, p[1] + spread * cos_sin(TAU * n as f64 / 24.0).1, z + 2.0 + k as f64]).collect();
                self.c.stroke(&rim, 1, GLASS, sym.then_some(&sq));
            }
            return;
        }
        let candle = share(self.height, 0.08, 2, 8).min(self.top - z as i32 - 4).max(1) as f64;
        column(self, z + 2.0, z + 2.0 + candle, LINEN);
        self.light([p[0], p[1], z + 2.0 + candle], a, 1 + (r >= 20.0) as i32, sym);
        if drops {
            // pendeloques at the four points of the rim, and prisms between them from 20 cells of radius
            for k in 0..if r >= 20.0 { 8 } else { 4 } {
                let (c, s) = cos_sin(angle + TAU * k as f64 / 8.0 * if r >= 20.0 { 1.0 } else { 2.0 });
                let rim = [p[0] + (wide - 0.5) * c, p[1] + (wide - 0.5) * s, z];
                self.drop_from(rim, 1, if k % 2 == 1 { 3 } else { 2 }, sym);
            }
        }
    }
}

/// A chandelier, as its design and its size have it (furniture.md 4.5).
pub(super) fn chandelier(r: &mut Room) {
    let (_, _, h) = r.size();
    let sq = Square::of(r.lo, r.hi);
    // (under 10 across or 8 high, there is room for no arms: a shade on a rod)
    if sq.s < 10 || h < 8 {
        return pendant(r);
    }
    let radius = sq.s as f64 / 2.0;
    let a = {
        let base = 1 + (radius >= 20.0) as i32;
        if base % 2 != sq.s % 2 { base + 1 } else { base }
    };
    let mut ch = Ch { c: Cells::new(r.lo, r.hi), sq, mid: sq.middle(), radius, a, floor: r.lo[2], top: r.hi[2], height: h };
    let design = design(&r.f);
    // From the ceiling down: a rose, what it hangs by, and a canopy.
    let big = radius >= 20.0;
    let rose = 1 + big as i32;
    ch.disc(ch.top - rose, ch.top, (0.2 * radius).max(2.0), METAL);
    let hang = share(h, 0.12, 1, (h / 5).max(1));
    let canopy = 1 + big as i32;
    let body = ch.top - rose - hang - canopy;
    let canopy_r = (0.18 * radius).max(2.0);
    ch.disc(body, body + canopy, canopy_r, METAL);
    let held = ch.top - rose;
    if big {
        chain(&mut ch, body + canopy, held);
    } else {
        ch.disc(body + canopy, held, 0.0, METAL);
    }
    let arms = |by_size: i32| if r.f.count > 0 { r.f.count } else { by_size };
    match design {
        Design::Georgian => georgian(&mut ch, body, canopy_r, arms(if radius < 10.0 { 4 } else if radius < 40.0 { 8 } else { 16 })),
        Design::MariaTheresa => maria_theresa(&mut ch, body, arms(if radius < 10.0 { 4 } else if radius < 20.0 { 8 } else { 12 })),
        Design::Basket => basket(&mut ch, body, canopy_r, arms(if radius < 10.0 { 4 } else if radius < 20.0 { 8 } else if radius < 40.0 { 12 } else { 24 })),
        Design::Gasolier => gasolier(&mut ch, body, arms(if radius < 10.0 { 4 } else if radius < 20.0 { 6 } else { 8 })),
    }
    ch.c.light_evenly(chandelier_lights(radius));
    ch.c.lay(r);
}

/// A chain from `z0` up to `z1`: links four cells tall, each a loop in an
/// upright plane, every other one turned a quarter, each sharing its top
/// row with the bottom row of the one above.
fn chain(ch: &mut Ch, z0: i32, z1: i32) {
    let sq = ch.sq;
    let band = (sq.s - ch.a) / 2;
    let (b0, b1) = (sq.x0 + band, sq.x0 + band + ch.a);
    let (c0, c1) = (sq.y0 + band, sq.y0 + band + ch.a);
    let mut z = z1 - 4;
    let mut along_x = true;
    while z + 4 > z0 {
        let lo = z.max(z0);
        // two upright sides just outside the axis, and a row across at the top and the bottom
        let (side, across) = if along_x { ((b0 - 1, b1), (c0, c1)) } else { ((c0 - 1, c1), (b0, b1)) };
        for zz in lo..z + 4 {
            let row = zz == z || zz == z + 3;
            for u in side.0..=side.1 {
                if !row && u != side.0 && u != side.1 {
                    continue;
                }
                for v in across.0..across.1 {
                    let p = if along_x { [u, v, zz] } else { [v, u, zz] };
                    ch.c.put(p, METAL);
                }
            }
        }
        z -= 3;
        along_x = !along_x;
    }
}

/// The arms of one tier: `n` at `start` and every `n`th of a turn from
/// it, drawn in one quarter and turned where `n` is a multiple of four.
/// Each ends in a candle (or a gas bulb); the ends are returned.
fn tier(ch: &mut Ch, n: i32, start: f64, from: (f64, f64), to: (f64, f64), dip: f64, thick: i32, gas: bool, drops: bool) -> Vec<(f64, [f64; 3])> {
    let sym = n % 4 == 0;
    let mut ends = Vec::new();
    for k in 0..if sym { n / 4 } else { n } {
        let angle = start + TAU * k as f64 / n as f64;
        let points = ch.arm(angle, from, to, dip, thick, METAL, sym);
        if gas && ch.radius >= 14.0 {
            // a gas cock: a knob on top of the arm a third of the way out
            let (p, sq) = (points[points.len() / 3], ch.sq);
            let corner = p.map(|v| (v - thick as f64 / 2.0 + 0.5).floor() as i32);
            let knob = [corner[0] + (thick - 1) / 2, corner[1] + (thick - 1) / 2, corner[2] + thick];
            if sym { ch.c.put4(&sq, knob, METAL) } else { ch.c.put(knob, METAL) }
        }
        let end = *points.last().unwrap();
        ch.end(angle, end, gas, drops, sym);
        ends.push((angle, end));
    }
    ends
}

/// How far below its plate an arm may dip and still be in the box, and
/// how far its end rises above the plate, for an arm `long` out from a
/// plate at `z0`.
fn dip_and_rise(ch: &Ch, z0: f64, long: f64, deep: f64) -> (f64, f64) {
    let dip = (deep * long).min((z0 - ch.floor as f64 - 1.0) / 0.75).max(0.0);
    let rise = (0.15 * long).min(ch.top as f64 - z0 - 6.0).max(0.0);
    (dip, rise)
}

fn georgian(ch: &mut Ch, body: i32, canopy_r: f64, n: i32) {
    let (radius, floor) = (ch.radius, ch.floor);
    let tall = body - floor;
    let finial = share(ch.height, 0.08, 1, 6).min(tall / 4).max(1);
    // the stem: glass vases and balls from the canopy down, as many as a tenth of its height
    let thin = ch.a as f64 / 2.0;
    let fat = (0.09 * radius).max(thin + 0.6);
    let pieces = (tall / 10).clamp(2, 6);
    let stem = tall - finial;
    for z in floor + finial..body {
        let along = (body - 1 - z) as f64 / stem as f64 * pieces as f64;
        let (piece, t) = (along.floor() as i32, along.fract());
        // a ball where the piece is even, swelling in the middle; a vase where it is odd, widest low down
        let swell = if piece % 2 == 0 { 4.0 * t * (1.0 - t) } else { (t * 1.6).min(1.0) * (1.0 - t) * 2.5 };
        ch.disc(z, z + 1, thin + (fat - thin) * swell.min(1.0), GLASS);
    }
    // a finial: a glass drop narrowing to a point
    for k in 0..finial {
        ch.disc(floor + k, floor + k + 1, thin * (k + 1) as f64 / finial as f64 + 0.01, GLASS);
    }
    let plate_r = (fat + 1.0).max(0.15 * radius);
    let bobeche = (0.06 * radius).max(ch.a as f64 / 2.0 + 1.0);
    // (out to the bobèche's edge at nine tenths of the radius, and at least two cells past the plate however small it is)
    let r1 = (0.9 * radius - bobeche).max(plate_r + 2.0);
    let z0 = (floor + (0.4 * tall as f64).round().max(3.0) as i32) as f64;
    let tiers = 1 + (radius >= 20.0 && ch.height as f64 >= 1.2 * radius) as i32 + (radius >= 40.0 && ch.height as f64 >= 1.2 * radius) as i32;
    let mut lowest = Vec::new();
    for t in 0..tiers {
        let r1 = r1 * 0.6f64.powi(t);
        // (a fifth of the height above the tier below, where the plan had a quarter: at a quarter, three tiers and the canopy need a chandelier half as tall again as it is wide)
        let z0 = z0 + (0.2 * ch.height as f64 * t as f64).round();
        let long = r1 - plate_r;
        // (a tier above the first only where it has room under the canopy for its candles)
        if t > 0 && (long < 2.0 || z0 + 8.0 > body as f64) {
            break;
        }
        let plate = 1 + (radius >= 20.0) as i32;
        ch.disc(z0 as i32 - plate + 1, z0 as i32 + 1, plate_r, METAL);
        let (dip, rise) = dip_and_rise(ch, z0, long, 0.5);
        let count = if t == 0 { n } else { n.min(8) };
        // (each tier above turned half an arm from the one below, so that its candles show between)
        let ends = tier(ch, count, t as f64 * TAU / count as f64 / 2.0, (plate_r - 0.5, z0 + 0.5), (r1, z0 + 0.5 + rise), dip, ch.a, false, radius >= 12.0);
        if t == 0 {
            lowest = ends;
        }
    }
    // festoons of beads from bobÃ¨che to bobÃ¨che from 14 cells of radius, and from the canopy to each from 20
    if radius >= 14.0 && lowest.len() >= 1 {
        let sym = n % 4 == 0;
        for (angle, end) in lowest.clone() {
            let next = ch.at(angle + TAU / n as f64, (end[0] - ch.mid.0).hypot(end[1] - ch.mid.1), end[2]);
            let span = ((next[0] - end[0]).powi(2) + (next[1] - end[1]).powi(2)).sqrt();
            ch.string([end[0], end[1], end[2].floor() - 0.5], [next[0], next[1], next[2].floor() - 0.5], 0.15 * span, sym);
            if radius >= 20.0 {
                let from = ch.at(angle, canopy_r - 0.5, body as f64 - 0.5);
                ch.string(from, [end[0], end[1], end[2].floor() - 0.5], 0.1 * span, sym);
            }
        }
    }
}

fn maria_theresa(ch: &mut Ch, body: i32, n: i32) {
    let (radius, floor) = (ch.radius, ch.floor);
    let tall = body - floor;
    let crown_z = body as f64 - 0.5;
    let (crown, lower) = (0.45 * radius, 0.3 * radius);
    let lower_z = (floor as f64 + (0.4 * tall as f64).round().max(3.0)) + 0.5;
    // the crown ring under the canopy, joined to the rod by four spokes
    ch.ring(crown_z, crown, 1, METAL);
    let sq = ch.sq;
    let spoke = [ch.at(0.0, 0.0, crown_z), ch.at(0.0, crown, crown_z)];
    ch.c.stroke(&spoke, ch.a, METAL, Some(&sq));
    ch.ring(lower_z, lower, ch.a, METAL);
    // bands from the lower ring up to the crown, bowed outwards; four, or eight from 10 cells of radius
    let bands = if radius < 10.0 { 4 } else { 8 };
    let bow = 0.2 * radius;
    let steps = ((crown_z - lower_z) * 3.0).ceil().max(4.0) as usize;
    // (each with whether it was drawn in one quarter and turned, so that its beads are too)
    let mut strung: Vec<(Vec<[f64; 3]>, bool)> = Vec::new();
    for k in 0..bands / 4 {
        let angle = TAU * k as f64 / bands as f64;
        let points: Vec<[f64; 3]> = (0..=steps)
            .map(|m| {
                let t = m as f64 / steps as f64;
                ch.at(angle, lower + (crown - lower) * t + bow * 4.0 * t * (1.0 - t), lower_z + (crown_z - lower_z) * t)
            })
            .collect();
        ch.c.stroke(&points, 1, METAL, Some(&sq));
        strung.push((points, true));
    }
    // the arms, rising outwards from the lower ring
    let bobeche = (0.06 * radius).max(ch.a as f64 / 2.0 + 1.0);
    let r1 = 0.9 * radius - bobeche;
    let (dip, rise) = dip_and_rise(ch, lower_z, r1 - lower, 0.3);
    let sym = n % 4 == 0;
    for k in 0..if sym { n / 4 } else { n } {
        let angle = TAU * (k as f64 + 0.5) / n as f64;
        let points = ch.arm(angle, (lower, lower_z), (r1, lower_z + rise), dip, ch.a, METAL, sym);
        let end = *points.last().unwrap();
        ch.end(angle, end, false, radius >= 12.0, sym);
        strung.push((points, sym));
    }
    // beads under every other cell of each band and arm, from 10 cells of radius
    if radius >= 10.0 {
        for (points, sym) in &strung {
            for p in points.iter().step_by(6) {
                let (cell, sq) = (ch.under(*p, 1), ch.sq);
                ch.c.hang(cell, 1, GLASS, sym.then_some(&sq));
            }
        }
    }
    // a short bag of strings under the lower ring, meeting below it
    let deep = (0.3 * tall as f64).min(lower_z - floor as f64 - 2.0);
    if deep >= 2.0 {
        bag(ch, lower, lower_z - 1.0, deep, 8.max(n));
    }
}

/// A bag: `n` strings from a ring `radius` about the axis at `z`, curving
/// in to meet `deep` below it, and a drop where they meet.
fn bag(ch: &mut Ch, radius: f64, z: f64, deep: f64, n: i32) {
    let sym = n % 4 == 0;
    let steps = ((radius + deep) * 3.0).ceil() as usize;
    for k in 0..if sym { n / 4 } else { n } {
        let angle = TAU * k as f64 / n as f64;
        let points: Vec<[f64; 3]> = (0..=steps)
            .map(|m| {
                let t = m as f64 / steps as f64;
                ch.at(angle, radius * (1.0 - t * t), z - deep * t)
            })
            .collect();
        let sq = ch.sq;
        ch.c.stroke(&points, 1, GLASS, sym.then_some(&sq));
    }
    // (turned into all four quarters: on the axis of an even square it is the four cells round the axis)
    let point = ch.at(0.0, 0.0, z - deep);
    ch.drop_from(point, ch.a, 2, true);
}

fn basket(ch: &mut Ch, body: i32, canopy_r: f64, n: i32) {
    let (radius, floor) = (ch.radius, ch.floor);
    let hoop_z = (ch.top as f64 - (0.55 * ch.height as f64).round()).max(floor as f64 + 3.0).min(body as f64 - 3.0) + 0.5;
    let hoop = 0.9 * radius - ch.a as f64 / 2.0;
    ch.ring(hoop_z, hoop, ch.a, METAL);
    // the strings: as many as the size has room for, the tent from the canopy's rim to the hoop and the bag below it
    let strings = if radius < 10.0 { 8 } else if radius < 20.0 { 16 } else if radius < 40.0 { 24 } else { 48 };
    let sym = strings % 4 == 0;
    for k in 0..strings / 4 {
        let angle = TAU * (k as f64 + 0.5) / strings as f64;
        let from = ch.at(angle, canopy_r - 0.5, body as f64 - 0.5);
        let to = ch.at(angle, hoop, hoop_z + ch.a as f64 / 2.0);
        ch.string(from, to, 0.0, sym);
    }
    let deep = (0.35 * ch.height as f64).min(hoop_z - floor as f64 - 3.0);
    if deep >= 2.0 {
        bag(ch, hoop - 0.5, hoop_z - ch.a as f64 / 2.0, deep, strings);
    }
    // the candles standing on the hoop, and a drop under each from 20 cells of radius
    let sym = n % 4 == 0;
    let candle = share(ch.height, 0.08, 2, 8).min(ch.top - hoop_z as i32 - 4).max(1) as f64;
    let sq = ch.sq;
    for k in 0..if sym { n / 4 } else { n } {
        let angle = TAU * k as f64 / n as f64;
        let p = ch.at(angle, hoop, hoop_z);
        let base = hoop_z.floor() + ((ch.a + 1) / 2) as f64;
        ch.c.stroke(&[[p[0], p[1], base], [p[0], p[1], base + candle - 1.0]], ch.a, LINEN, sym.then_some(&sq));
        ch.light([p[0], p[1], base + candle], ch.a, 1 + (radius >= 20.0) as i32, sym);
        if radius >= 20.0 {
            ch.drop_from([p[0], p[1], hoop_z - ch.a as f64 / 2.0 + 0.5], ch.a, 2, sym);
        }
    }
}

fn gasolier(ch: &mut Ch, body: i32, n: i32) {
    let (radius, floor) = (ch.radius, ch.floor);
    let tall = body - floor;
    // a brass stem with a ring every few cells, and a knob at its foot
    let thin = ch.a as f64 / 2.0;
    let finial = share(ch.height, 0.06, 1, 4).min(tall / 4).max(1);
    for z in floor + finial..body {
        let ringed = (body - z) % 5 == 0 && radius >= 10.0;
        ch.disc(z, z + 1, if ringed { thin + 1.0 } else { thin }, METAL);
    }
    ch.disc(floor, floor + finial, thin + 0.6, METAL);
    // arms as tubes, thicker than a candle chandelier's: two cells, or one or three to lie on the axis
    let tube = if ch.sq.s % 2 == 0 { 2 } else if radius >= 14.0 { 3 } else { 1 };
    let shade = 1.0 + tube as f64 / 2.0 + if radius >= 10.0 { 1.5 } else { 0.0 };
    let z0 = (floor + (0.45 * tall as f64).round().max(3.0) as i32) as f64 + 0.5;
    let plate_r = (thin + 1.0).max(0.12 * radius);
    let r1 = (0.9 * radius - shade).max(plate_r + 2.0);
    let tiers = 1 + (radius >= 20.0 && ch.height as f64 >= 1.2 * radius) as i32;
    let saved = ch.a;
    ch.a = tube;
    for t in 0..tiers {
        let r1 = r1 * 0.6f64.powi(t);
        let z0 = z0 + (0.25 * ch.height as f64 * t as f64).round();
        if t > 0 && (r1 - plate_r < 2.0 || z0 + 8.0 > body as f64) {
            break;
        }
        ch.disc(z0 as i32 - 1, z0 as i32 + 1, plate_r, METAL);
        let (dip, rise) = dip_and_rise(ch, z0, r1 - plate_r, 0.25);
        let count = if t == 0 { n } else { n.min(4) };
        tier(ch, count, t as f64 * TAU / count as f64 / 2.0, (plate_r - 0.5, z0), (r1, z0 + rise), dip, tube, true, false);
    }
    ch.a = saved;
}
