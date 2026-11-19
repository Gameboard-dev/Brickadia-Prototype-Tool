//! Seating: a dining chair, a bench and a sofa (with one seat, an armchair).
//!
//! Every seat faces the low y side, as a bookcase does, with its back on
//! the high one.

use super::parts::{back, centred, four_legs, leg, share, Room};
use super::settings::{Leg, Stand};
use super::{mask_of, shared, Kind, ACCENT, FABRIC, METAL, PANEL, WOOD};

/// How high a seat is in a piece `h` tall that has a back: a little
/// under half, which is where a dining chair's is (45 cm of 95) and
/// leaves a back tall enough to lean on at any size.
fn seat_height(h: i32) -> i32 {
    share(h, 0.46, 2, h - 2)
}

/// A chair or a bench: a board on legs, with or without a back.
pub(super) fn chair(r: &mut Room, kind: Kind) {
    let ((w, d, h), lo, hi, set) = (r.size(), r.lo, r.hi, r.set);
    if w < 3 || d < 3 || h < 3 {
        return r.block(lo, hi, WOOD);
    }
    let backed = match kind {
        Kind::Chair => h >= 6,
        Kind::Bench => r.f.extra && h >= 6,
        _ => false,
    };
    let least = w.min(d);
    let s = ((least as f64 / 8.0).round() as i32 + (set.heavy > 0) as i32).clamp(1, (least / 4).max(1));
    let top = if backed { lo[2] + seat_height(h) } else { hi[2] };
    let board = (s.min(2)).min(top - lo[2] - 1).max(1);
    let under = top - board;
    let frame = set.frame;
    // a cushion on the seat, a cell in from its edges, where the seed has one and it has room
    let cushion = set.cushion && w >= 5 && d >= 5 && (backed || h >= 5);
    // (a backless seat's cushion is its top: the seat is a cell lower to make room)
    let (top, under) = if cushion && !backed { (top - 1, under - 1) } else { (top, under) };
    if under <= lo[2] {
        return r.block(lo, hi, WOOD);
    }
    r.block([lo[0], lo[1], under], [hi[0], hi[1], top], WOOD);
    let (x, y) = ((lo[0], hi[0]), (lo[1], hi[1]));
    let tall = under - lo[2];
    let kind_of_leg = if matches!(set.leg, Leg::Trestle | Leg::Pedestal) { Leg::Square } else { set.leg };
    if kind == Kind::Bench && set.leg == Leg::Trestle && w >= 8 {
        // a slab at each end, a little in from it, and a rail between them
        let end = (w / 10).max(1);
        for bx in [lo[0] + end, hi[0] - end - s] {
            r.block([bx, lo[1], lo[2]], [bx + s, hi[1], under], frame);
        }
        let rail = centred(lo[1], hi[1], s);
        r.block([lo[0] + end + s, rail.0, lo[2] + tall / 2], [hi[0] - end - s, rail.1, (lo[2] + tall / 2 + s).min(under)], frame);
    } else {
        four_legs(r, x, y, s, (lo[2], under), kind_of_leg, frame);
        // a long bench has a pair of legs in the middle too, or it would sag
        if kind == Kind::Bench && w >= 40 {
            let mid = centred(lo[0], hi[0], s);
            for ly in [y.0, y.1 - s] {
                r.block([mid.0, ly, lo[2]], [mid.1, ly + s, under], frame);
            }
        }
        // rails between the legs low down, all round, where the seed has them
        // (On a turned leg they meet its ball: see `tables::table`. And not on a bench long enough for legs in its middle, which the rails would run through.)
        let low = if kind_of_leg == Leg::Turned && s >= 3 && tall >= 7 { lo[2] + 1 } else { lo[2] + (tall / 3).max(1) };
        if set.stretcher && tall >= 6 && !(kind == Kind::Bench && w >= 40) && x.1 - x.0 > 2 * s && y.1 - y.0 > 2 * s {
            for ax in [x.0, x.1 - s] {
                r.block([ax, y.0 + s, low], [ax + s, y.1 - s, low + 1], frame);
            }
            for ay in [y.0, y.1 - s] {
                r.block([x.0 + s, ay, low], [x.1 - s, ay + 1.min(s), low + 1], frame);
            }
        }
    }
    if cushion {
        let behind = if backed { hi[1] - s } else { hi[1] - 1 };
        // (between the arms' posts, where it has arms)
        let side = if kind == Kind::Chair && r.f.extra { s.max(1) } else { 1 };
        let (x0, x1) = (lo[0] + side, hi[0] - side);
        // A chair's one cushion is its seat's width. A bench's are as many
        // of its cushion width as the seat holds, so a bench stretched
        // longer has more cushions and not one longer one (the user,
        // 2026-11-19: "when you stretch it out more cushions appear").
        let laid = if kind == Kind::Bench { cushions(x1 - x0, r.f.span) } else { vec![(0, x1 - x0)] };
        for (at, wide) in laid {
            pad(r, [x0 + at, lo[1] + 1, top], [x0 + at + wide, behind, top + 1], kind == Kind::Bench && r.f.bevel);
        }
    }
    if !backed {
        return;
    }
    // The back: the two rear legs carried on up as posts, and between them what the seed has. It is as thick as one cell, in the middle of the posts' depth.
    for px in [lo[0], hi[0] - s] {
        r.block([px, hi[1] - s, top], [px + s, hi[1], hi[2]], frame);
    }
    let at = hi[1] - s + (s - 1) / 2;
    // (a panel back is the second wood, or upholstered where the seat is)
    let shade = if set.back == super::settings::Back::Panel { if cushion { FABRIC } else { PANEL } } else if frame == METAL { WOOD } else { frame };
    back(r, (lo[0] + s, hi[0] - s), at, (top + cushion as i32, hi[2]), set.back, shade, set.heavy > 0);
    // arms: the front legs carried up, and a rail from each back to the post behind it
    if kind == Kind::Chair && r.f.extra && w >= 5 && hi[2] - top >= 4 {
        let arm = top + share(hi[2] - top, 0.45, 2, hi[2] - top - 1);
        for ax in [lo[0], hi[0] - s] {
            r.block([ax, lo[1], top], [ax + s, lo[1] + s, arm - 1], frame);
            r.block([ax, lo[1], arm - 1], [ax + s, hi[1] - s, arm], frame);
        }
    }
}

/// Where a bench's cushions lie along a seat `room` cells long, each
/// `span` wide: as offsets from the seat's end and widths. As many whole
/// cushions as fit with a seam of one cell between each two, the run of
/// them in the middle and what is left over shared between the two ends
/// (the cell an odd leftover leaves going to the far end); one cushion
/// the seat's length if a cushion is as long as the seat or longer.
///
/// Whole cushions of the one width, and not the seat shared out among as
/// many as fit (which is how a sofa's seats are found, `shared`): the
/// user asked for the width to be "a fixed slider value", and cushions
/// that grew and shrank as the bench was dragged would make the slider's
/// number untrue of what is built.
pub(super) fn cushions(room: i32, span: i32) -> Vec<(i32, i32)> {
    let span = span.max(1);
    if span >= room {
        return vec![(0, room.max(0))];
    }
    let n = (room + 1) / (span + 1);
    let start = (room - (n * span + n - 1)) / 2;
    (0..n).map(|k| (start + k * (span + 1), span)).collect()
}

/// One cushion filling `lo..hi` (a cell tall): a flat box, or with its top
/// edge bevelled all round, a ramp along each side and the game's hip at
/// each corner (`parts::ring`, the bookcase cornice's ring, widest at its
/// foot), round a flat middle. A bevel needs a middle a cell across at
/// least, so a cushion under 3 cells either way is flat; and where sloped
/// pieces are not wanted (`Room::sloped`) `ring` lays square bands, which
/// is the flat box again. `spec::settle_orders` sets the tick to what is
/// built and says why.
fn pad(r: &mut Room, lo: [i32; 3], hi: [i32; 3], bevel: bool) {
    let (w, d) = (hi[0] - lo[0], hi[1] - lo[1]);
    if bevel && w >= 3 && d >= 3 && r.sloped(1, hi[2] - lo[2]) {
        super::parts::ring(r, lo, hi, 1, 0, FABRIC);
        r.block([lo[0] + 1, lo[1] + 1, lo[2]], [hi[0] - 1, hi[1] - 1, hi[2]], FABRIC);
    } else {
        r.block(lo, hi, FABRIC);
    }
}

/// A sofa, or with one seat an armchair: upholstered, so a body with arms and a back
/// in one colour and loose cushions in another.
///
/// From the floor: short legs, or a skirt to the floor; a base between
/// the arms; a seat cushion for each seat; a back the whole width between
/// the arms, and against it a back cushion for each seat, thicker at its
/// foot than at its top, which is the rake of the back. (A back leaning
/// as a whole would be a sheared box as wide as the sofa, which is no
/// brick; the cushions carry the slope and the back behind them stands
/// upright, as the frame of a real sofa does.)
pub(super) fn sofa(r: &mut Room) {
    let ((w, d, h), lo, hi, set) = (r.size(), r.lo, r.hi, r.set);
    if w < 6 || d < 5 || h < 6 {
        return r.block(lo, hi, FABRIC);
    }
    let skirt = set.stand == Stand::Plinth;
    let feet = if skirt { 0 } else { share(h, 0.12, 1, 3) };
    let arm = share(w.min(2 * d), if set.rolled { 0.16 } else { 0.1 }, 2, 6).min((w - 2) / 2);
    let (seat, arm_top) = (lo[2] + share(h, 0.42, feet + 2, h - 3), lo[2] + share(h, 0.64, feet + 3, h - 1));
    let pad = share(h, 0.14, 1, 3).min(seat - lo[2] - feet - 1).max(1);
    let behind = share(d, 0.2, 2, 5);
    let floor = lo[2] + feet;
    let inner = (lo[0] + arm, hi[0] - arm);
    // the arms, each with its top sloped away outwards if it is rolled
    for (ax, outer) in [(lo[0], 0u8), (hi[0] - arm, 1)] {
        let roll = if set.rolled && r.sloped(arm, 1.max(arm / 2)) { (arm / 2).max(1) } else { 0 };
        r.block([ax, lo[1], floor], [ax + arm, hi[1], arm_top - roll], FABRIC);
        if roll > 0 {
            r.lay.piece(mask_of(|x, _, z| !(x == outer && z == 1)), [ax, lo[1], arm_top - roll], [ax + arm, hi[1], arm_top], FABRIC, 1);
        }
    }
    // the back and the base
    r.block([inner.0, hi[1] - behind, floor], [inner.1, hi[1], hi[2]], FABRIC);
    r.block([inner.0, lo[1] + 1, floor], [inner.1, hi[1] - behind, seat - pad], FABRIC);
    // seats: as many as asked for, or one for each stretch as wide as the seat is deep (one seat is an armchair, which was a kind of its own until it was seen to be this)
    let deep = hi[1] - behind - lo[1];
    let wide = inner.1 - inner.0;
    let seats = if r.f.count > 0 { r.f.count } else { ((wide as f64 / (deep as f64 * 0.95)).round() as i32).max(1) }.clamp(1, (wide / 3).max(1));
    let lean = share(deep, 0.22, 1, 4).min(deep - 2).max(1);
    let mut at = inner.0;
    for each in shared(wide, seats, false) {
        r.block([at, lo[1], seat - pad], [at + each, hi[1] - behind, seat], ACCENT);
        // (to a little under the top of the back, so the back's own edge shows behind it)
        let up = (hi[2] - 1).max(seat + 1);
        if r.sloped(lean, up - seat) {
            r.lay.piece(mask_of(|_, y, z| !(y == 0 && z == 1)), [at, hi[1] - behind - lean, seat], [at + each, hi[1] - behind, up], ACCENT, 0);
        } else {
            r.block([at, hi[1] - behind - 1, seat], [at + each, hi[1] - behind, up], ACCENT);
        }
        at += each;
    }
    // legs at the corners, and under the middle of a long one
    if feet > 0 {
        let s = (arm / 2).clamp(1, 2);
        four_legs(r, (lo[0], hi[0]), (lo[1], hi[1]), s, (lo[2], floor), Leg::Square, set.frame);
        if w >= 40 {
            let mid = centred(lo[0], hi[0], s);
            for ly in [lo[1] + 1, hi[1] - s] {
                leg(r, [mid.0, ly], mid.1 - mid.0, (lo[2], floor), Leg::Square, [true, true], set.frame);
            }
        }
    }
}

/// A bar stool: a round seat high up, on a pole with a foot at the floor
/// and a ring to rest the feet on, or on four round legs with rails
/// between them; with a back if it has one. The seat faces the low y side.
///
/// Laid as docs/plan/furniture.md Part 3 sets out, in the game's round
/// bricks (the bricks phase, 2026-11-18): the seat is a round slab as wide
/// as the box (at the usual 10 across and 2 thick, exactly the game's 2x2
/// round plate), a collar under it, the column a pole, the foot a round
/// slab four fifths as wide. The foot ring is a square of bars a cell thick
/// with its four corners the game's rounded microbrick, joined to the
/// column by four spokes: a round ring a cell thick and eight across is
/// no brick of the game's, and stepped out of cells it would be a square
/// with notches. The plan's cross foot and curved back rail are left for
/// later.
pub(super) fn bar_stool(r: &mut Room) {
    use crate::special::{upright_towards, Piece, Special};
    let ((w, d, h), lo, hi, set) = (r.size(), r.lo, r.hi, r.set);
    if w < 3 || d < 3 || h < 5 {
        return r.block(lo, hi, WOOD);
    }
    // the seat's diameter, and its square in the middle of the box
    let across = w.min(d);
    let (sx, sy) = (centred(lo[0], hi[0], across), centred(lo[1], hi[1], across));
    let backed = r.f.extra && h >= 12 && across >= 5;
    // (with a back, the seat at about three quarters of the height, which is a bar stool's seat under a back a third as tall again)
    let top = if backed { lo[2] + share(h, 0.72, 4, h - 3) } else { hi[2] };
    let cushion = match r.f.second { 1 => false, 2 => true, _ => set.cushion } && across >= 5;
    let seat_top = top - cushion as i32;
    let thick = 2.min(seat_top - lo[2] - 2).max(1);
    let under = seat_top - thick;
    r.disc([sx.0, sy.0, under], [sx.1, sy.1, seat_top], WOOD);
    if cushion {
        let (cx, cy) = (centred(lo[0], hi[0], across - 2), centred(lo[1], hi[1], across - 2));
        r.disc([cx.0, cy.0, seat_top], [cx.1, cy.1, top], FABRIC);
    }
    // (a pedestal most often, as most bar stools stand: a seed in three has legs)
    let pedestal = match r.f.choice { 1 => true, 2 => false, _ => set.more < 0.65 };
    // the foot ring, or the rails, at two fifths of the height: where a foot rests with the knee bent
    let rest = lo[2] + share(h, 0.4, 1, h - 3);
    if pedestal {
        // (a pedestal is metal: a column with a gas lift in it, on a cast foot)
        let frame = METAL;
        let foot = (h / 12).max(1);
        let (fx, fy) = (centred(lo[0], hi[0], share(across, 0.8, 3, across)), centred(lo[1], hi[1], share(across, 0.8, 3, across)));
        r.disc([fx.0, fy.0, lo[2]], [fx.1, fy.1, lo[2] + foot], frame);
        let c = share(across, 0.15, 1, across);
        let (cx, cy) = (centred(lo[0], hi[0], c), centred(lo[1], hi[1], c));
        // the collar where the seat turns, under it
        let collar = (h >= 12 && under - 1 > rest + 1) as i32;
        if collar > 0 {
            let (kx, ky) = (centred(lo[0], hi[0], (across + 3) / 4 + 1), centred(lo[1], hi[1], (across + 3) / 4 + 1));
            r.disc([kx.0, ky.0, under - 1], [kx.1, ky.1, under], frame);
        }
        r.pole([cx.0, cy.0, lo[2] + foot], [cx.1, cy.1, under - collar], 2, frame);
        // the ring: a cell inside the foot's width, with room for spokes to reach it
        let (gx, gy) = (centred(lo[0], hi[0], share(across, 0.8, 3, across)), centred(lo[1], hi[1], share(across, 0.8, 3, across)));
        if rest > lo[2] + foot && gx.0 + 1 < cx.0 && gy.0 + 1 < cy.0 {
            let z = (rest, rest + 1);
            r.block([gx.0 + 1, gy.0, z.0], [gx.1 - 1, gy.0 + 1, z.1], frame);
            r.block([gx.0 + 1, gy.1 - 1, z.0], [gx.1 - 1, gy.1, z.1], frame);
            r.block([gx.0, gy.0 + 1, z.0], [gx.0 + 1, gy.1 - 1, z.1], frame);
            r.block([gx.1 - 1, gy.0 + 1, z.0], [gx.1, gy.1 - 1, z.1], frame);
            for (x, high_x) in [(gx.0, true), (gx.1 - 1, false)] {
                for (y, high_y) in [(gy.0, true), (gy.1 - 1, false)] {
                    // (solid towards the ring's inside, rounded on its outside)
                    let special = Special::new(Piece::RoundCorner, upright_towards(Piece::RoundCorner, [high_x, high_y]));
                    r.lay.bricks.push(crate::shapes::CellBrick { mask: crate::shapes::CUBE, special, min: [x, y, z.0], ext: [1, 1, 1] });
                    r.lay.shades.push(frame);
                }
            }
            // spokes from the column out to the ring along x and y
            r.block([gx.0 + 1, cy.0, z.0], [cx.0, cy.1, z.1], frame);
            r.block([cx.1, cy.0, z.0], [gx.1 - 1, cy.1, z.1], frame);
            r.block([cx.0, gy.0 + 1, z.0], [cx.1, cy.0, z.1], frame);
            r.block([cx.0, cy.1, z.0], [cx.1, gy.1 - 1, z.1], frame);
        }
        if backed {
            // a flat bar up from the seat's back edge, and a rail across its top
            let rail = 2.min(hi[2] - top - 1).max(1);
            let bar = centred(lo[0], hi[0], (across / 4).max(1));
            // (from the seat itself, outside a cushion, which stops a cell short of its edge)
            r.block([bar.0, sy.1 - 1, seat_top], [bar.1, sy.1, hi[2] - rail], frame);
            let wide = centred(lo[0], hi[0], (across / 2).max(bar.1 - bar.0));
            r.block([wide.0, sy.1 - 1, hi[2] - rail], [wide.1, sy.1, hi[2]], frame);
        }
        return;
    }
    // Four round legs, set in from the seat's square far enough that each
    // leg's outer corner is inside the seat's circle: a corner in by 0.15 of
    // the diameter each way is 0.99 of the radius from the middle.
    let frame = set.frame;
    let s = ((across as f64 / 7.0).round() as i32).clamp(1, (across / 4).max(1));
    let inset = ((across as f64 * 0.15).ceil() as i32).min((across - 2 * s) / 2).max(0);
    let (x, y) = ((sx.0 + inset, sx.1 - inset), (sy.0 + inset, sy.1 - inset));
    for lx in [x.0, x.1 - s] {
        for ly in [y.0, y.1 - s] {
            // (the back legs go on up as the back's posts)
            let up = if backed && ly == y.1 - s { hi[2] } else { under };
            r.pole([lx, ly, lo[2]], [lx + s, ly + s, under], 2, frame);
            if up > top {
                r.pole([lx, ly, top], [lx + s, ly + s, up], 2, frame);
            }
        }
    }
    if rest + 1 < under && x.1 - x.0 > 2 * s && y.1 - y.0 > 2 * s {
        for ax in [x.0, x.1 - s] {
            r.block([ax, y.0 + s, rest], [ax + s, y.1 - s, rest + 1], frame);
        }
        for ay in [y.0, y.1 - s] {
            r.block([x.0 + s, ay, rest], [x.1 - s, ay + s, rest + 1], frame);
        }
    }
    if backed && x.1 - x.0 > 2 * s {
        let rail = 2.min(hi[2] - top - 1).max(1);
        r.block([x.0 + s, y.1 - s, hi[2] - rail], [x.1 - s, y.1, hi[2]], frame);
    }
}
