//! The four-poster bed (docs/plan/furniture.md Part 5): a bed with a post
//! at each corner, a tester over it, and curtains if ticked (the user,
//! 2026-11-18: optional curtains, and the Elizabethan among several
//! designs). Its head is at the high y side, as a plain bed's is.
//!
//! A kind of its own and not a design of the Bed, as the plan chose: it
//! is twice the plain bed's height, with settings the plain bed has no use
//! for, and a Bed design that changed the usual height would leave every
//! plain bed made from it too tall. Inside its posts it is the plain bed
//! (`bed::bed`): frame, mattress, pillows and blanket.
//!
//! The five designs:
//!
//! - **Elizabethan:** a solid wooden tester with a frieze and coffers
//!   underneath, a panelled headboard to the tester whose upper row is
//!   arcaded, and free-standing foot posts with a cup-and-cover bulb twice
//!   their width.
//! - **Full tester:** a light frame of rails on four posts, a valance round
//!   it, the head posts plain because hangings hid them.
//! - **Half tester:** a canopy over the head third only, carried by the head
//!   posts, the headboard rising to it; no foot posts.
//! - **Canopy:** rails one cell across, two arched rails over the top, and
//!   cloth swagged between the posts.
//! - **Modern:** thin square posts, one cell or two, a plain frame of rails
//!   one cell square and no valance; the bed under it has no footboard.
//!
//! The seed picks among all five.
//!
//! Its parts other than the bed are drawn as cells (`cells`), kept out of
//! the bed's own box. Curtains hang in the planes of the posts, outside
//! the bed, gathered at a tie: pleated as columns set back a cell in turn,
//! with the creases upright as cloth hangs (furniture.md 5.3, "How folds
//! read in bricks").

use super::cells::{angle_of, Cells};
use super::parts::{share, Room};
use super::kinds::picked;
use super::{ACCENT, BACK, FABRIC, PANEL, TOP, WOOD};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Design {
    Elizabethan,
    FullTester,
    HalfTester,
    Canopy,
    /// thin square posts and a plain frame of rails, with no valance (the
    /// user, 2026-11-23: more modern variations)
    Modern,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Posts {
    Turned,
    Reeded,
    Plain,
}

pub(super) fn design(f: &super::Furniture) -> Design {
    // (the seed picks among all five, the modern one included: the user, 2026-11-23, "the seed should include the new designs")
    [Design::Elizabethan, Design::FullTester, Design::HalfTester, Design::Canopy, Design::Modern][picked(f.choice, 5, f.seed, 0xBED4_9057_E125_0A11)]
}

pub(super) fn posts(f: &super::Furniture) -> Posts {
    [Posts::Turned, Posts::Reeded, Posts::Plain][picked(f.second, 3, f.seed, 0x9057_5EED_77A3_C2B1)]
}

/// One post standing on the floor at `x..x + s`, `y..y + s`, up to `top`,
/// turned to `profile`: what its width at each height is (from 0, square
/// to the edges of its box, as a fraction of its half width), and whether
/// its shaft is reeded there.
fn post(c: &mut Cells, x: i32, y: i32, s: i32, z: (i32, i32), profile: &dyn Fn(f64) -> (f64, bool), wide: i32) {
    let (mx, my) = (x as f64 + s as f64 / 2.0, y as f64 + s as f64 / 2.0);
    let tall = (z.1 - z.0).max(1) as f64;
    // (a bulb wider than the post spreads about its middle, `wide` cells across)
    let spread = (wide - s) / 2;
    for zz in z.0..z.1 {
        let (radius, reeded) = profile((zz - z.0) as f64 / tall);
        for j in y - spread..y + s + spread {
            for i in x - spread..x + s + spread {
                let (u, v) = (i as f64 + 0.5 - mx, j as f64 + 0.5 - my);
                // (a radius of 1 or more is square: the post's own box; less is round, a fraction of its half width)
                let inside = if radius >= 1.0 { (i >= x && i < x + s && j >= y && j < y + s) || u * u + v * v < (radius * s as f64 / 2.0).powi(2) } else { u * u + v * v < (radius * s as f64 / 2.0).powi(2) + 0.26 };
                if !inside {
                    continue;
                }
                // reeds: grooves one cell deep round a shaft from 8 across, 4 for every 8 cells of its round (furniture.md 5.3)
                if reeded && s >= 8 {
                    let n = 4 * ((std::f64::consts::PI * s as f64 / 8.0).floor() as i32).max(1);
                    let angle = angle_of(u, v) / std::f64::consts::TAU * n as f64;
                    let outer = u * u + v * v > (radius * s as f64 / 2.0 - 1.0).powi(2);
                    if outer && (angle.fract() - 0.5).abs() < 0.2 {
                        continue;
                    }
                }
                c.put([i, j, zz], WOOD);
            }
        }
    }
}

/// The profile of a post of `kind`, as `post` takes it: the block it
/// stands on to `block` of its height, then its turning.
fn profile(kind: Posts, block: f64) -> impl Fn(f64) -> (f64, bool) {
    move |t: f64| {
        if t < block || kind == Posts::Plain {
            return (1.0, false);
        }
        let t = (t - block) / (1.0 - block);
        match kind {
            // a vase, a ring, a long shaft narrowing a little, a collar
            Posts::Turned => match t {
                t if t < 0.15 => (0.75 + 0.5 * (4.0 * (t / 0.15) * (1.0 - t / 0.15)).min(1.0) * 0.5, false),
                t if t < 0.19 => (0.95, false),
                t if t < 0.92 => (0.7 - 0.1 * (t - 0.19) / 0.73, false),
                _ => (0.9, false),
            },
            // an urn, then a reeded shaft
            Posts::Reeded => match t {
                t if t < 0.12 => (0.6 + 0.45 * (t / 0.12), false),
                t if t < 0.16 => (0.7, false),
                _ => (0.8, true),
            },
            Posts::Plain => (1.0, false),
        }
    }
}

/// An Elizabethan foot post's profile: the block, a cup-and-cover bulb
/// twice the shaft's width over a fifth of its height, and a column.
fn cup_and_cover(block: f64) -> impl Fn(f64) -> (f64, bool) {
    move |t: f64| {
        if t < block {
            return (1.0, false);
        }
        let t = (t - block) / (1.0 - block);
        if t < 0.22 {
            let b = t / 0.22;
            // the cup swelling, a waist at three fifths, and the domed cover
            let r = if b < 0.6 { 1.2 + 0.8 * (4.0 * (b / 0.6) * (1.0 - b / 0.6)) } else { 1.0 + 0.9 * (1.0 - ((b - 0.8) / 0.2).powi(2)).max(0.0) };
            (r, false)
        } else if t < 0.26 {
            (0.9, false)
        } else {
            (0.7, false)
        }
    }
}

/// A swag's lower edge: `deep` at the middle of each of `n` swags along
/// `long` cells and half that at their joins, as the parabola of the
/// chandelier's festoons (furniture.md 5.3 step 5).
fn swag(at: i32, long: i32, n: i32, deep: i32) -> i32 {
    let each = long as f64 / n.max(1) as f64;
    let t = ((at as f64 + 0.5) / each).fract();
    let shallow = (deep + 1) / 2;
    shallow + ((deep - shallow) as f64 * 4.0 * t * (1.0 - t)).round() as i32
}

pub(super) fn four_poster(r: &mut Room) {
    let ((w, d, h), lo, hi) = (r.size(), r.lo, r.hi);
    if w < 5 || d < 8 || h < 8 {
        return super::bed::bed(r);
    }
    let design = design(&r.f);
    let kind = posts(&r.f);
    let curtains = r.f.extra;
    // (under 12 wide or 20 tall: square posts and a frame of rails, with no turning, curtains or cornice to show)
    let small = w < 12 || h < 20 || d < 16;
    // (a modern bed's posts are thin at any width: one cell, two from 24 wide)
    let s = if small { 1 } else if design == Design::Modern { 1 + (w >= 24) as i32 } else { share(w, 1.0 / 12.0, 1, 8) };
    let foot = if design == Design::Elizabethan && !small { 2 * s } else { s };
    let tester = if design == Design::Elizabethan { (h / 20).max(2) } else { 1 + (s >= 3) as i32 };
    // a canopy's arched rails rise above its square ones by a sixth of the width
    let rise = if design == Design::Canopy && !small { (w / 6).min(h / 6) } else { 0 };
    let under = hi[2] - tester - rise;
    // The bed, between the posts, as high as a plain bed of its width.
    let bed_top = lo[2] + share(h, 0.43, 5, (under - lo[2] - 2).max(5));
    let bed_lo = [lo[0] + s, lo[1] + if design == Design::HalfTester { 0 } else { foot }, lo[2]];
    let bed_hi = [hi[0] - s, hi[1] - s, bed_top.min(hi[2])];
    let (keep_lo, keep_hi, keep_f) = (r.lo, r.hi, r.f);
    (r.lo, r.hi) = (bed_lo, bed_hi);
    // (the plain bed's footboard but for the Elizabethan's free foot posts; its pillows as its width has them)
    r.f.extra = !matches!(design, Design::Elizabethan | Design::Modern);
    r.f.second = 0;
    super::bed::bed(r);
    (r.lo, r.hi, r.f) = (keep_lo, keep_hi, keep_f);
    let mut c = Cells::new(lo, hi);
    c.forbid(bed_lo, bed_hi);
    // The posts: at the head corners, and at the foot but for a half tester.
    let block = (bed_top - lo[2]) as f64 * 0.55 / (under - lo[2]).max(1) as f64;
    let plain = profile(Posts::Plain, 1.0);
    let turned = profile(if small { Posts::Plain } else { kind }, block);
    let bulb = cup_and_cover(block);
    let head_plain = matches!(design, Design::FullTester | Design::Canopy | Design::Modern) || small;
    for x in [lo[0], hi[0] - s] {
        post(&mut c, x, hi[1] - s, s, (lo[2], under), if head_plain { &plain } else { &turned }, s);
        match design {
            Design::HalfTester => {}
            Design::Elizabethan if !small => {
                // free-standing, in the middle of their own wider squares
                let at = if x == lo[0] { lo[0] + s / 2 } else { hi[0] - s - s / 2 };
                post(&mut c, at, lo[1] + s / 2, s, (lo[2], under), &bulb, 2 * s);
            }
            Design::Modern => post(&mut c, x, lo[1], s, (lo[2], under), &plain, s),
            _ => post(&mut c, x, lo[1], s, (lo[2], under), &turned, s),
        }
    }
    // The tester.
    let rails = |c: &mut Cells, y0: i32, z: (i32, i32), wide: i32, shade: u8| {
        c.fill([lo[0], y0, z.0], [hi[0], y0 + wide, z.1], shade);
        c.fill([lo[0], hi[1] - wide, z.0], [hi[0], hi[1], z.1], shade);
        c.fill([lo[0], y0, z.0], [lo[0] + wide, hi[1], z.1], shade);
        c.fill([hi[0] - wide, y0, z.0], [hi[0], hi[1], z.1], shade);
    };
    let top = (under, under + tester);
    let rail = s.min(2);
    match design {
        Design::Elizabethan => {
            // the slab, its frieze a band of the second colour round its lower layer, and its underside coffered
            c.fill([lo[0], lo[1], top.0 + 1], [hi[0], hi[1], top.1], WOOD);
            rails(&mut c, lo[1], (top.0, top.0 + 1), 1, PANEL);
            let inset = s.max(2) + 1;
            let (cw, cd) = (hi[0] - lo[0] - 2 * inset, hi[1] - lo[1] - 2 * inset);
            let coffer = if w >= 48 { 10 } else if w >= 30 { 8 } else { 6 };
            // (a rib every `coffer` cells counted from the nearer end, so that the grid is its own mirror image)
            let rib = |i: i32, long: i32| i.min(long - 1 - i) % coffer == 0;
            for y in lo[1] + 1..hi[1] - 1 {
                for x in lo[0] + 1..hi[0] - 1 {
                    let (i, j) = (x - lo[0] - inset, y - lo[1] - inset);
                    let sunk = !small && tester >= 2 && i >= 0 && j >= 0 && i < cw && j < cd && !rib(i, cw) && !rib(j, cd);
                    if !sunk {
                        c.put([x, y, top.0], WOOD);
                    }
                }
            }
        }
        Design::FullTester => rails(&mut c, lo[1], top, rail, WOOD),
        Design::Modern => rails(&mut c, lo[1], top, 1, WOOD),
        Design::HalfTester => {
            // a frame over the head third, its middle cloth
            let front = hi[1] - (d / 3).max(s + 2);
            rails(&mut c, front, top, rail, WOOD);
            c.fill([lo[0], front, top.0], [hi[0], hi[1], top.1], FABRIC);
        }
        Design::Canopy => {
            rails(&mut c, lo[1], (under, under + 1), 1, WOOD);
            // two arched rails over the width, at a third and two thirds of the length
            // (a parabola in whole numbers, the same from either end; each column down to the lower of its neighbours, so that the rail is joined face to face)
            let m = (w - 1).max(1) as i64;
            let arch = |x: i32| under + ((4 * rise as i64 * (x - lo[0]) as i64 * (m - (x - lo[0]) as i64) + m * m / 2) / (m * m)) as i32;
            for y in [lo[1] + d / 3, hi[1] - 1 - d / 3] {
                for x in lo[0]..hi[0] {
                    let low = arch(x).min(if x > lo[0] { arch(x - 1) } else { under }).min(if x + 1 < hi[0] { arch(x + 1) } else { under });
                    for z in low..=arch(x) {
                        c.put([x, y, z.min(hi[2] - 1)], WOOD);
                    }
                }
            }
            // a finial over each post
            for (x, y) in [(lo[0], lo[1]), (hi[0] - s, lo[1]), (lo[0], hi[1] - s), (hi[0] - s, hi[1] - s)] {
                post(&mut c, x, y, s, (under, (under + 1 + s.max(2)).min(hi[2])), &|t| (0.6 + 0.4 * (4.0 * t * (1.0 - t)), false), s);
            }
        }
    }
    // The valance: cloth round the tester's frame, a tenth of the height
    // deep, scalloped into swags a curtain panel long (`CURTAIN`), so that a
    // longer bed has more swags and not longer ones (the user, 2026-11-19).
    // (It was one swag for every 24 cells, and a plain band under 24 cells
    // of bay, which stretched with the bed.)
    if !small && !matches!(design, Design::Elizabethan | Design::Modern) {
        let deep = (h / 10).max(2);
        let front = if design == Design::HalfTester { hi[1] - (d / 3).max(s + 2) } else { lo[1] };
        let hem = |c: &mut Cells, at: [i32; 2], along: usize, long: i32| {
            let n = ((long as f64 / CURTAIN as f64).round() as i32).max(1);
            for k in 0..long {
                let down = swag(k, long, n, deep);
                let mut p = [at[0], at[1], 0];
                p[along] += k;
                for z in under - down..under {
                    c.put([p[0], p[1], z], FABRIC);
                }
                // a tassel at each join of two swags: the cell or two nearest it, so that a side is its own mirror image
                let each = long as f64 / n as f64;
                let t = ((k as f64 + 0.5) / each).fract();
                let joint = n > 1 && k > 0 && k < long - 1 && (t * each <= 0.5 + 1e-9 || (1.0 - t) * each <= 0.5 + 1e-9);
                if joint {
                    c.put([p[0], p[1], under - down - 1], ACCENT);
                    c.put([p[0], p[1], under - down - 2], ACCENT);
                }
            }
        };
        hem(&mut c, [lo[0], front], 0, w);
        hem(&mut c, [lo[0], front], 1, hi[1] - front);
        hem(&mut c, [hi[0] - 1, front], 1, hi[1] - front);
        if design != Design::HalfTester {
            hem(&mut c, [lo[0], hi[1] - 1], 0, w);
        }
    }
    let hem_z = if !small && !matches!(design, Design::Elizabethan | Design::Modern) { under - (h / 10).max(2) } else { under };
    // The headboard rising above the bed: the Elizabethan's panelled to the tester, the half tester's to its canopy.
    let (hx0, hx1) = (lo[0] + s, hi[0] - s);
    match design {
        Design::Elizabethan if !small => headboard(&mut c, (hx0, hx1), hi[1] - s, hi[1], (lo[2], under), w >= 32),
        Design::HalfTester => c.fill([hx0, hi[1] - 1, bed_top], [hx1, hi[1], under], PANEL),
        _ if curtains && !small => c.fill([hx0, hi[1] - 1, bed_top], [hx1, hi[1], hem_z], FABRIC),
        _ => {}
    }
    // The curtains: panels side by side along each side, each its own
    // width (about `CURTAIN`, by `panels`), hanging from the tester the
    // whole of that width, gathered by its own tie to a quarter of it, and
    // flaring below to four fifths at the floor, pleated from its own
    // edges. A longer bed has more panels and not wider ones (the user,
    // 2026-11-19: "it should split into multiple repeating curtains
    // sections rather than just stretching"). They were one curtain from
    // each post, a quarter of the side wide above its tie and a half at the
    // floor, which a long bed stretched into a sheet.
    if curtains && !small {
        let tie = lo[2] + share(h, 0.45, 2, h - 4);
        let thick = 2.min(s);
        let hang = |c: &mut Cells, plane: (usize, i32), from: i32, long: i32, top: i32| {
            // (across the foot, an even number of panels over an odd width cannot be the same from each
            // side, so the middle two part there by a cell, as bed curtains part: the user asked, 2026-11-23,
            // that every bed be its own mirror image at odd widths and even)
            let mut list = panels(long);
            let parting = plane.0 == 1 && long % 2 == 1 && list.len() % 2 == 0;
            if parting {
                list = super::shared(long - 1, list.len() as i32, false);
            }
            let half = list.len() / 2;
            let mut at = from;
            for (i, wide) in list.into_iter().enumerate() {
                at += (parting && i == half) as i32;
                let waist = (wide / 4).max(1) as f64;
                for z in lo[2]..top {
                    // (full a little below the tester, as cloth gathered at a point falls: the square root of the way up from the tie)
                    let across = if z >= tie { waist + (wide as f64 - waist) * ((z - tie) as f64 / (top - 1 - tie).max(1) as f64).sqrt() } else { waist + (0.8 * wide as f64 - waist).max(0.0) * (tie - z) as f64 / (tie - lo[2]).max(1) as f64 };
                    // (as wide as that, to the cell that keeps it in the middle of the panel)
                    let mut n = (across.round() as i32).clamp(1, wide);
                    if (wide - n) % 2 != 0 {
                        n += if n < wide { 1 } else { -1 };
                    }
                    let off = (wide - n) / 2;
                    for k in off..off + n {
                        // pleats four cells long from the panel's own edges, two standing out the full depth and two set back, so each panel is its own mirror image
                        let back = thick == 2 && k.min(wide - 1 - k) % 4 >= 2;
                        for depth in back as i32..thick {
                            let mut p = [0, 0, z];
                            p[plane.0] = plane.1 + if plane.1 == lo[plane.0] { depth } else { -depth };
                            p[1 - plane.0] = at + k;
                            c.put(p, if z == tie { ACCENT } else { FABRIC });
                        }
                    }
                }
                at += wide;
            }
        };
        // (a half tester's under its canopy alone, at the head)
        let (y0, y1) = (if design == Design::HalfTester { hi[1] - (d / 3).max(s + 2) } else { lo[1] + foot }, hi[1] - s);
        for x in [lo[0], hi[0] - 1] {
            hang(&mut c, (0, x), y0, y1 - y0, hem_z);
        }
        if design != Design::HalfTester {
            let (x0, x1) = (lo[0] + if design == Design::Elizabethan { 2 * s } else { s }, hi[0] - if design == Design::Elizabethan { 2 * s } else { s });
            hang(&mut c, (1, lo[1]), x0, x1 - x0, hem_z);
        }
    }
    // The cloth hung here (curtains, valance, tassels, a half tester's
    // cloth, the curtain behind the head) is walked through in the game
    // (the user, 2026-11-23). It is every brick of the two cloth colours
    // laid from these cells: the bed's blanket, sheet and pillows, of the
    // same colours, were laid before them by `bed::bed` and stay solid.
    let start = r.lay.bricks.len();
    c.lay(r);
    r.drapes.extend((start..r.lay.bricks.len()).filter(|n| matches!(r.lay.shades[*n], FABRIC | ACCENT)));
}

/// How wide a curtain panel is, about, in cells: half a metre at furniture
/// scale, where Georgian bed curtains were made up of widths of cloth
/// about that wide and hung several to a side. A valance's swags are as
/// long.
pub(super) const CURTAIN: i32 = 12;

/// The panels a side `long` cells long is hung with: as many as leave
/// each nearest [`CURTAIN`] wide, the length shared among them as evenly as
/// whole cells allow. From 12 cells of side each is 8 to 17 wide.
pub(super) fn panels(long: i32) -> Vec<i32> {
    let n = ((long as f64 / CURTAIN as f64).round() as i32).max(1);
    super::shared(long.max(1), n, false)
}

/// The Elizabethan headboard: a panelled board from `z.0` to `z.1` across
/// `x`, `y0..y1` deep, its panels sunk a cell into its front, the upper
/// row's tops round arches, and, if `inlaid`, the panels in two colours by
/// turns (the marquetry, from 32 cells wide).
fn headboard(c: &mut Cells, x: (i32, i32), y0: i32, y1: i32, z: (i32, i32), inlaid: bool) {
    let (wide, tall) = (x.1 - x.0, z.1 - z.0);
    let frame = 1 + (wide >= 40) as i32;
    let across = ((wide - frame) / 8).max(1);
    let up = ((tall - frame) / 10).clamp(1, 4);
    let (pw, ph) = ((wide - frame) / across - frame, (tall - frame) / up - frame);
    for zz in z.0..z.1 {
        for xx in x.0..x.1 {
            // (counted from the nearer side, so that the board is its own mirror image)
            let (i, k) = ((xx - x.0).min(x.1 - 1 - xx) - frame, zz - z.0 - frame);
            let (col, row) = (i.div_euclid(pw + frame), k.div_euclid(ph + frame));
            let (pi, pk) = (i.rem_euclid(pw + frame), k.rem_euclid(ph + frame));
            let mut sunk = i >= 0 && k >= 0 && col < across && row < up && pi < pw && pk < ph && pw >= 2 && ph >= 2;
            // the top row's panels end in a round arch
            if sunk && row == up - 1 && pw >= 4 {
                let half = pw as f64 / 2.0;
                let (u, v) = (pi as f64 + 0.5 - half, pk as f64 + 0.5 - (ph as f64 - half));
                sunk = v < 0.0 || u * u + v * v < half * half;
            }
            for yy in y0..y1 {
                let front = yy == y0 && y1 - y0 >= 2;
                if sunk && front {
                    continue;
                }
                let shade = if sunk { if inlaid && (col + row) % 2 == 1 { TOP } else { BACK } } else { WOOD };
                c.put([xx, yy, zz], shade);
            }
        }
    }
}
