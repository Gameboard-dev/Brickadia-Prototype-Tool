//! A bed: a frame on legs, a headboard, a mattress, pillows and a blanket.
//! Its head is at the high y side.
//!
//! The classic bed's headboard is a panel, slats or rails. Four modern
//! designs (the user, 2026-11-23: "add more variations to the bed i.e.,
//! more modern variations") follow them in the same list: a low platform,
//! an upholstered bed, a sleigh bed and a metal frame. The seed picks
//! among all seven (the user, 2026-11-23: "the seed should include the
//! new designs"); a bed saved with its design left to the seed may build
//! as another design than it did, which the user accepts ("don't
//! sacrifice cleaning up the codebase for the sake of compatibility with
//! older save formats").

use super::parts::{back, share, Room};
use super::kinds::Back;
use super::{mask_of, shared, Kind, ACCENT, FABRIC, LINEN, METAL, PANEL, WOOD};

/// What a bed is beyond its headboard: see the module's note.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Design {
    Classic,
    Platform,
    Upholstered,
    Sleigh,
    Metal,
}

/// Which of a bed's seven **Design** choices it is, from 1 as the panel
/// numbers them: the one asked for, or the seed's pick among all seven.
pub(super) fn chosen(f: &super::Furniture) -> i32 {
    super::kinds::picked(f.choice, 7, f.seed, 0xBED0_DE51_6A7C_3E19) as i32 + 1
}

/// A bed's design: the fourth to seventh of its **Design** choices, and
/// otherwise (a panel, slats or rails) the classic. A four-poster's own
/// bed is always the classic: its choice is its design.
pub(super) fn design(f: &super::Furniture) -> Design {
    if f.kind != Kind::Bed {
        return Design::Classic;
    }
    match chosen(f) {
        4 => Design::Platform,
        5 => Design::Upholstered,
        6 => Design::Sleigh,
        7 => Design::Metal,
        _ => Design::Classic,
    }
}

pub(super) fn bed(r: &mut Room) {
    let ((w, d, h), lo, hi, set) = (r.size(), r.lo, r.hi, r.set);
    if w < 5 || d < 8 || h < 5 {
        return r.block(lo, hi, WOOD);
    }
    match design(&r.f) {
        Design::Classic => {}
        Design::Platform => return platform(r),
        Design::Upholstered => return upholstered(r),
        Design::Sleigh => return sleigh(r),
        Design::Metal => return metal(r),
    }
    let frame = set.frame;
    let s = (w / 12 + (set.heavy > 0) as i32).clamp(1, 3);
    // from the floor: legs, a frame, a mattress; the headboard goes on up to the top of the box
    let legs = share(h, 0.14, 1, 4);
    let rail = share(h, 0.14, 1, 4);
    let mattress = share(h, 0.2, 2, 6).min(h - legs - rail - 1);
    let (base, top) = (lo[2] + legs + rail, lo[2] + legs + rail + mattress);
    let foot = r.f.extra;
    let y = (lo[1] + if foot { s } else { 0 }, hi[1] - s);
    r.block([lo[0], y.0, lo[2] + legs], [hi[0], y.1, base], frame);
    // the headboard: two posts to the floor, and between them what the seed has, from the frame up
    let head = |r: &mut Room, at: i32, up: i32| {
        for px in [lo[0], hi[0] - s] {
            r.block([px, at, lo[2]], [px + s, at + s, up], frame);
        }
        let kind = if frame == super::METAL { Back::Ladder } else { set.back };
        let shade = match kind {
            Back::Panel if set.cushion => FABRIC,
            Back::Panel => PANEL,
            _ => frame,
        };
        back(r, (lo[0] + s, hi[0] - s), at + (s - 1) / 2, (lo[2] + legs, up), if kind == Back::Spindles { Back::Slats } else { kind }, shade, set.heavy > 0);
    };
    head(r, hi[1] - s, hi[2]);
    if foot {
        // a footboard, to a little over the mattress
        head(r, lo[1], (top + share(h, 0.12, 1, 4)).min(hi[2]));
    } else {
        for px in [lo[0], hi[0] - s] {
            r.block([px, lo[1], lo[2]], [px + s, lo[1] + s, lo[2] + legs], frame);
        }
    }
    // the mattress, a cell in from the frame's sides where the bed is wide enough to show the frame
    let side = (w >= 10) as i32;
    bedding(r, (lo[0] + side, hi[0] - side), y, base, top);
}

/// The mattress filling `mx` by `my` from `base` to `top`, a blanket over
/// the foot two thirds of it, and the pillows at its head (at the high y
/// side), as every design of bed has them.
fn bedding(r: &mut Room, mx: (i32, i32), my: (i32, i32), base: i32, top: i32) {
    let ((_, _, h), hi) = (r.size(), r.hi);
    r.block([mx.0, my.0, base], [mx.1, my.1, top], LINEN);
    // a blanket over the foot two thirds of it, turned back at its head end in another colour
    let covered = share(my.1 - my.0, 0.66, 2, my.1 - my.0 - 3);
    let turned = share(covered, 0.15, 1, 4);
    r.block([mx.0, my.0, top], [mx.1, my.0 + covered - turned, top + 1], FABRIC);
    r.block([mx.0, my.0 + covered - turned, top], [mx.1, my.0 + covered, top + 1], ACCENT);
    // pillows at the head: one or two if asked for, or as many as its width holds
    let n = match r.f.second {
        1 => 1,
        2 => 2,
        _ => pillows(mx.1 - mx.0 - 2),
    }
    .min(((mx.1 - mx.0 - 1) / 4).max(1));
    let deep = share(my.1 - my.0, 0.14, 2, 7).min(my.1 - my.0 - covered - 1);
    let wide = mx.1 - mx.0 - 2 - (n - 1);
    if deep >= 1 && wide >= n && top + 1 < hi[2] {
        let mut at = mx.0 + 1;
        for each in shared(wide, n, false) {
            r.block([at, my.1 - 1 - deep, top], [at + each, my.1 - 1, top + 1 + (h >= 20) as i32], ACCENT);
            at += each + 1;
        }
    }
}

/// A low platform: a wide base on a plinth set back out of sight, the
/// mattress set in from its sides and foot so that the base shows round
/// it, and a plain board of a headboard the whole width, thicker than a
/// classic one, standing on the floor behind it. No legs and no posts.
fn platform(r: &mut Room) {
    let ((w, d, h), lo, hi) = (r.size(), r.lo, r.hi);
    let board = share(d, 0.06, 2, 4);
    let plinth = share(h, 0.08, 1, 2);
    let base = lo[2] + plinth + share(h, 0.1, 1, 3);
    let top = base + share(h, 0.2, 2, 6).min(hi[2] - base - 2).max(1);
    let foot = hi[1] - board;
    let set_back = share(w, 0.1, 1, 4);
    r.block([lo[0], foot, lo[2]], [hi[0], hi[1], hi[2]], WOOD);
    r.block([lo[0] + set_back, lo[1] + set_back, lo[2]], [hi[0] - set_back, foot, lo[2] + plinth], PANEL);
    r.block([lo[0], lo[1], lo[2] + plinth], [hi[0], foot, base], WOOD);
    let over = share(w, 0.08, 1, 3);
    bedding(r, (lo[0] + over, hi[0] - over), (lo[1] + over, foot), base, top);
}

/// An upholstered bed: a padded base on short legs, and a tall padded
/// headboard the whole width on the floor, in upright channels four cells
/// apart with a cell set back as the seam between two, counted from its
/// two edges so that it is its own mirror image.
fn upholstered(r: &mut Room) {
    let ((w, d, h), lo, hi, frame) = (r.size(), r.lo, r.hi, r.set.frame);
    let board = share(d, 0.08, 2, 4);
    let legs = share(h, 0.08, 1, 2);
    let base = lo[2] + legs + share(h, 0.14, 1, 4);
    let top = base + share(h, 0.2, 2, 6).min(hi[2] - base - 2).max(1);
    let foot = hi[1] - board;
    // (legs at the foot only: the head rests on the headboard)
    let leg = (w / 12).clamp(1, 3);
    for x in [lo[0] + 1, hi[0] - 1 - leg] {
        r.block([x, lo[1] + 1, lo[2]], [x + leg, lo[1] + 1 + leg, lo[2] + legs], frame);
    }
    r.block([lo[0], lo[1], lo[2] + legs], [hi[0], foot, base], FABRIC);
    for x in lo[0]..hi[0] {
        let k = (x - lo[0]).min(hi[0] - 1 - x);
        let seam = w >= 12 && k > 0 && k % 4 == 0;
        r.block([x, foot + seam as i32, lo[2]], [x + 1, hi[1], hi[2]], FABRIC);
    }
    let side = (w >= 10) as i32;
    bedding(r, (lo[0] + side, hi[0] - side), (lo[1] + side, foot), base, top);
}

/// A sleigh bed: a headboard and a lower footboard each curving out and
/// away from the mattress as it rises above it, as a sleigh's front does,
/// on solid side panels to the floor.
fn sleigh(r: &mut Room) {
    let ((w, d, h), lo, hi) = (r.size(), r.lo, r.hi);
    let thick = 2.min(d / 8).max(1);
    // how far each board leans out at its top: a tenth of the length
    let lean = share(d, 0.1, thick, 8);
    let base = lo[2] + share(h, 0.2, 2, 5);
    let top = base + share(h, 0.2, 2, 6).min(hi[2] - base - 2).max(1);
    let foot_top = (top + share(h, 0.2, 2, 6)).min(hi[2]);
    let (head_in, foot_in) = (hi[1] - lean - thick, lo[1] + lean + thick);
    sleigh_board(r, head_in, true, thick, lean, (lo[2], top, hi[2]));
    sleigh_board(r, foot_in, false, thick, lean, (lo[2], top, foot_top));
    // the sides, a panel from the floor to the mattress, and a deck between them
    let side = (w / 12).clamp(1, 2);
    for x in [lo[0], hi[0] - side] {
        r.block([x, foot_in, lo[2]], [x + side, head_in, base], WOOD);
    }
    r.block([lo[0] + side, foot_in, base - 1], [hi[0] - side, head_in, base], WOOD);
    bedding(r, (lo[0] + side, hi[0] - side), (foot_in, head_in), base, top);
}

/// One board of a sleigh bed across the bed's width, `thick` deep, its
/// face to the mattress at `y0` (the board lying on its high y side if
/// `out`, the head, and on its low side otherwise), upright from `z.0`
/// to the top of the mattress at `z.1`, and from there to `z.2` leaning
/// out as a parabola does from its vertex, `lean` cells by its top.
///
/// The curve is laid in ramps, not in rows stepped a cell out at a time
/// (the user, 2026-11-23: "fix the sleigh with ramps"): between the
/// heights at which the parabola is a whole cell further out, the board
/// is a ramp under its inner face, a box, and a ramp over its outer face,
/// a parallelogram in section whose corners lie on the curve. A step is
/// one cell out for a cell up at the most, where the parabola is steeper
/// than that, so that each length meets the one under it with the board's
/// whole thickness and the two ramps never meet edge to edge alone; above
/// the height where it can lean no further it stands upright. A board one
/// cell thick stands upright the whole way, as a ramp each side would
/// meet only along an edge, and so would a length a brick cannot be as tall
/// as (`Room::sloped`), which is laid as the row it rises from.
fn sleigh_board(r: &mut Room, y0: i32, out: bool, thick: i32, lean: i32, z: (i32, i32, i32)) {
    let (x0, x1) = (r.lo[0], r.hi[0]);
    // (the cells `long` deep from `at` cells out from the face)
    let across = |at: i32, long: i32| if out { (y0 + at, y0 + at + long) } else { (y0 - at - long, y0 - at) };
    let (outer, inner) = (out as u8, !out as u8);
    let (y, yy) = across(0, thick);
    r.block([x0, y, z.0], [x1, yy, z.1.min(z.2)], WOOD);
    let (mut at, mut from) = (0, z.1);
    if thick >= 2 && z.2 > z.1 {
        for k in 1..=lean {
            let to = ((z.1 as f64 + (z.2 - z.1) as f64 * (k as f64 / lean as f64).sqrt()).round() as i32).max(from + 1);
            if to > z.2 {
                break;
            }
            if r.sloped(1, to - from) {
                let (y, yy) = across(at, 1);
                r.lay.piece(mask_of(|_, y, z| z == 0 || y == outer), [x0, y, from], [x1, yy, to], WOOD, 0);
                let (y, yy) = across(at + 1, thick - 1);
                r.block([x0, y, from], [x1, yy, to], WOOD);
                let (y, yy) = across(at + thick, 1);
                r.lay.piece(mask_of(|_, y, z| z == 1 || y == inner), [x0, y, from], [x1, yy, to], WOOD, 0);
            } else {
                let (y, yy) = across(at, thick);
                r.block([x0, y, from], [x1, yy, to], WOOD);
            }
            (at, from) = (k, to);
        }
    }
    let (y, yy) = across(at, thick);
    r.block([x0, y, from], [x1, yy, z.2], WOOD);
}

/// A metal frame: thin square posts, a head and a lower foot of a rail at
/// the frame and one at the top with thin spindles between, every third
/// cell from its posts, and thin rails along the sides under the mattress.
/// All in metal, which the game is told is metal.
fn metal(r: &mut Room) {
    let ((w, _, h), lo, hi) = (r.size(), r.lo, r.hi);
    let p = 1 + (w >= 16) as i32;
    let base = lo[2] + share(h, 0.3, 3, 8).min(hi[2] - lo[2] - 4).max(1);
    let top = base + share(h, 0.2, 2, 6).min(hi[2] - base - 2).max(1);
    let foot_top = (top + share(h, 0.2, 2, 6)).min(hi[2]);
    let end = |r: &mut Room, y: i32, up: i32| {
        for x in [lo[0], hi[0] - p] {
            r.block([x, y, lo[2]], [x + p, y + p, up], METAL);
        }
        let mid = y + (p - 1) / 2;
        let (x0, x1) = (lo[0] + p, hi[0] - p);
        r.block([x0, mid, base - 1], [x1, mid + 1, base], METAL);
        r.block([x0, mid, up - 1], [x1, mid + 1, up], METAL);
        for x in x0..x1 {
            let k = (x - x0).min(x1 - 1 - x);
            if (k + 1) % 3 == 0 && up - 1 > base {
                r.block([x, mid, base], [x + 1, mid + 1, up - 1], METAL);
            }
        }
    };
    end(r, hi[1] - p, hi[2]);
    end(r, lo[1], foot_top);
    for x in [lo[0], hi[0] - 1] {
        r.block([x, lo[1] + p, base - 1], [x + 1, hi[1] - p, base], METAL);
    }
    bedding(r, (lo[0], hi[0]), (lo[1] + p, hi[1] - p), base, top);
}

/// The least a pillow is across, in cells: 48 cm at furniture scale, a
/// little under a real pillow's 50 to 66 at one and a half times life, so
/// that the usual bed (30 wide) keeps its two.
pub(super) const PILLOW: i32 = 12;

/// How many pillows a bed's head `room` cells across has as its width has
/// them: as many of [`PILLOW`] as fit with a cell between each two (the
/// user, 2026-11-19: "When the four-poster bed is extended, the number of
/// cushions should increase"). The plain bed's **Pillows** at "As its
/// width has it" and every four-poster go by it.
///
/// Counted at a fixed width, but then laid sharing the room among them
/// (`shared`, as before), and not at that width with the leftover at the
/// ends as a bench's cushions are: pillows reach across the head of a
/// made bed, and a row of them short of its sides by a cell or two looks
/// like a mistake. Each is then from 12 cells to under 25. Two was once
/// from 26 cells wide; it is now from 29, and a bed of 26 to 28 has one.
pub(super) fn pillows(room: i32) -> i32 {
    ((room + 1) / (PILLOW + 1)).max(1)
}
