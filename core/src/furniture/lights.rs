//! Lights: a lamp (on a table or standing on the floor), a pendant (the
//! smallest chandelier) and a wall sconce. The chandelier's designs are in
//! `chandelier`, and the Tiffany lamp in `tiffany`.
//!
//! Each has one or more bricks that are its light (see `Room::lamp`):
//! written to the game's file they glow, and carry a real light if the
//! piece says its lights shine. A chandelier hangs from the
//! top of its box, which is the ceiling (too small for arms, it is a
//! single shade on a rod); a sconce is fixed to the high
//! y side of its box, which is the wall.

use super::parts::{centred, ring, share, Room};
use super::settings::Shade;
use super::{LIGHT, LINEN, METAL, PANEL, WOOD};

/// The most bricks of one piece that carry a light in the game: a grand
/// chandelier's, the one piece with more than a few.
///
/// The user asked (2026-11-18) that a chandelier's lights grow with its
/// size up to the game's limits. The game sets no published limit of its
/// own: lights count against a per-player quota of active components that
/// each server sets (Brickadia, Early Access 2), with no default given. So
/// the cap is this program's. It was 8, when a chandelier had eight
/// candles at most. It is 24 now: one light to each arm of a chandelier's
/// lowest tier at its largest, three tiers' worth of the old eight, and
/// under the dressed pine's 40 (`tree::MOST_LIGHTS`), so that one grand
/// chandelier costs a server's quota less than one Christmas tree. A
/// chandelier with more flames than its share lights some of them, spread
/// evenly (`cells::Cells::light_evenly`); the rest glow. Every other kind
/// has one light, or three for a large Tiffany lamp.
pub const MOST_LIGHTS: usize = 24;

/// A chandelier's share of [`MOST_LIGHTS`] by the radius of its plan, in
/// cells: 8 under 20 (a chandelier as large as the old one was), 16 under
/// 40, and 24 from 40. A small chandelier's flames are close together,
/// and more lights among them would light the room no more.
pub(super) fn chandelier_lights(radius: f64) -> usize {
    if radius < 20.0 {
        8
    } else if radius < 40.0 {
        16
    } else {
        MOST_LIGHTS
    }
}

/// A shade filling `lo..hi` with its bulb inside, and where a stem coming
/// from below or a rod from above meets the bulb: the bulb's low and high
/// faces.
///
/// The bulb is not a small thing hidden in a hollow shade. A drum is a
/// wall round a block of light that stops a cell short of the wall's top
/// and foot, so the light shows from above and below as the mouth of a
/// lit shade does. A cone is a sloped ring round such a block. A globe is
/// light all through. A shade one brick thick round a true bulb would
/// have hidden the glowing brick from every side, and would have hung in
/// the air round it, touching nothing.
fn shade(r: &mut Room, lo: [i32; 3], hi: [i32; 3], kind: Shade) -> (i32, i32) {
    let (w, d, h) = (hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
    let colour = LINEN;
    let least = w.min(d);
    match kind {
        Shade::Globe if least >= 3 && h >= 3 => {
            // three layers, the middle one the widest: all of them glow, and the middle one is the light
            let cap = (h / 4).max(1);
            r.lamp([lo[0], lo[1], lo[2] + cap], [hi[0], hi[1], hi[2] - cap]);
            r.block([lo[0] + 1, lo[1] + 1, lo[2]], [hi[0] - 1, hi[1] - 1, lo[2] + cap], LIGHT);
            r.block([lo[0] + 1, lo[1] + 1, hi[2] - cap], [hi[0] - 1, hi[1] - 1, hi[2]], LIGHT);
            (lo[2], hi[2])
        }
        Shade::Cone if least >= 3 && h >= 2 && r.sloped(((least - 1) / 3).max(1), h) => {
            // narrower at its top by a third of its width each side
            let m = ((least - 1) / 3).max(1);
            ring(r, lo, hi, m, 0, colour);
            r.lamp([lo[0] + m, lo[1] + m, lo[2]], [hi[0] - m, hi[1] - m, hi[2]]);
            (lo[2], hi[2])
        }
        _ if least >= 3 => {
            ring_of_walls(r, lo, hi, colour);
            let rim = (h >= 3) as i32;
            r.lamp([lo[0] + 1, lo[1] + 1, lo[2] + rim], [hi[0] - 1, hi[1] - 1, hi[2] - rim]);
            (lo[2] + rim, hi[2] - rim)
        }
        _ => {
            r.lamp(lo, hi);
            (lo[2], hi[2])
        }
    }
}

/// Four walls one cell thick round the inside of `lo..hi`.
fn ring_of_walls(r: &mut Room, lo: [i32; 3], hi: [i32; 3], shade: u8) {
    r.block(lo, [hi[0], lo[1] + 1, hi[2]], shade);
    r.block([lo[0], hi[1] - 1, lo[2]], hi, shade);
    r.block([lo[0], lo[1] + 1, lo[2]], [lo[0] + 1, hi[1] - 1, hi[2]], shade);
    r.block([hi[0] - 1, lo[1] + 1, lo[2]], [hi[0], hi[1] - 1, hi[2]], shade);
}

/// A lamp: a base, a stem, and a shade at the top. Tall, it is a standard
/// lamp on the floor, with a smaller shade and a wider base for its
/// height; short, a table lamp.
pub(super) fn standing(r: &mut Room) {
    let ((w, d, h), lo, hi, set) = (r.size(), r.lo, r.hi, r.set);
    if h < 4 {
        return r.lamp(lo, hi);
    }
    // (Taller than this it stands on the floor: a table lamp starts 15 tall
    // and a standard lamp about 40, and a lamp a figure 25 tall could reach
    // up to from a table is under 24. One kind with its proportions from
    // its height, where there were two kinds of one function.)
    let floor = h >= 24;
    // the shade: two fifths of a table lamp's height, a fifth of a standing lamp's
    let tall = share(h, if floor { 0.2 } else { 0.4 }, 2, h - 2);
    let (low, _) = shade(r, [lo[0], lo[1], hi[2] - tall], hi, set.shade);
    let foot = share(h, if floor { 0.04 } else { 0.1 }, 1, 3);
    let (bx, by) = (centred(lo[0], hi[0], share(w, if floor { 0.8 } else { 0.6 }, 2, w)), centred(lo[1], hi[1], share(d, if floor { 0.8 } else { 0.6 }, 2, d)));
    // (metal most often, as most lamps are; wood on some seeds, unless the set's frames are metal)
    let frame = if set.frame == METAL || set.more < 0.6 { METAL } else { WOOD };
    // a round base, a round jar and a pole for the stem: a lamp is turned, and these are the game's round bricks (the bricks phase, 2026-11-18)
    r.disc([bx.0, by.0, lo[2]], [bx.1, by.1, lo[2] + foot], frame);
    let (sx, sy) = (centred(lo[0], hi[0], 1), centred(lo[1], hi[1], 1));
    let mut from = lo[2] + foot;
    // a table lamp's body: a jar of the second colour for the lower part of the stem, where the seed has one
    if !floor && set.jar && w >= 5 && d >= 5 && low - from >= 3 {
        let (jx, jy) = (centred(lo[0], hi[0], (bx.1 - bx.0 - 2).max(sx.1 - sx.0 + 2)), centred(lo[1], hi[1], (by.1 - by.0 - 2).max(sy.1 - sy.0 + 2)));
        let jar = share(low - from, 0.7, 1, low - from - 1);
        r.disc([jx.0, jy.0, from], [jx.1, jy.1, from + jar], PANEL);
        from += jar;
    }
    r.pole([sx.0, sy.0, from], [sx.1, sy.1, low], 2, frame);
}

/// A chandelier too small for arms: a rose on the ceiling, a rod, and a
/// shade at its end.
pub(super) fn pendant(r: &mut Room) {
    let ((w, d, h), lo, hi, set) = (r.size(), r.lo, r.hi, r.set);
    if h < 4 {
        return r.lamp(lo, hi);
    }
    let tall = share(h, 0.4, 2, h - 2);
    let (_, high) = shade(r, lo, [hi[0], hi[1], lo[2] + tall], set.shade);
    let (rx, ry) = (centred(lo[0], hi[0], share(w, 0.34, 1, w)), centred(lo[1], hi[1], share(d, 0.34, 1, d)));
    r.block([rx.0, ry.0, hi[2] - 1], [rx.1, ry.1, hi[2]], METAL);
    let (sx, sy) = (centred(lo[0], hi[0], 1), centred(lo[1], hi[1], 1));
    r.block([sx.0, sy.0, high], [sx.1, sy.1, hi[2] - 1], METAL);
}

/// A sconce: a plate on the wall, an arm out from it, and a shade.
pub(super) fn sconce(r: &mut Room) {
    let ((w, d, h), lo, hi, set) = (r.size(), r.lo, r.hi, r.set);
    if d < 3 || h < 3 {
        return r.lamp(lo, hi);
    }
    // the shade in the upper part, standing a cell off the wall where there is room
    let off = 1 + (d >= 5) as i32;
    let tall = share(h, 0.55, 2, h - 1);
    let (low, _) = shade(r, [lo[0], lo[1], hi[2] - tall], [hi[0], hi[1] - off, hi[2]], set.shade);
    let (px, pz) = (centred(lo[0], hi[0], share(w, 0.5, 1, w)), (lo[2], (hi[2] - tall + 2).min(hi[2])));
    r.block([px.0, hi[1] - 1, pz.0], [px.1, hi[1], pz.1], METAL);
    // an arm from the plate under the shade, and up into its mouth to the bulb
    let under = hi[2] - tall;
    let ax = centred(lo[0], hi[0], 1);
    let ay = centred(lo[1], hi[1] - off, 1);
    r.block([ax.0, ay.0, under - 1], [ax.1, hi[1] - 1, under], METAL);
    r.block([ax.0, ay.0, under], [ax.1, ay.1, low], METAL);
}

