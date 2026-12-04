//! Alike neighbouring bricks joined into one, whichever fitter laid them.
//!
//! Each fitter joins what it lays: `merge` the whole cells of a volume into
//! boxes, `stretch_ramps` its ramps along their prism axes, the outline
//! fitters each piece through a band's depth. What lies between their
//! passes is left in pieces: a box cut short where the volume's grid ends,
//! the boxes a pattern or a plant's colours laid apart from the rest, a
//! row of ramps laid by one pass beside a ramp laid by another.
//!
//! This is the last pass of every fitted build (`spec::build_at`). Two
//! bricks are joined only where the one brick fills exactly what the two
//! did: the same shape the same way round, of the same colour number, side
//! by side along an axis the shape is the same all along, with the same
//! face where they meet. A box is the same along every axis; a ramp along
//! its prism axis, the edge its slope runs beside. No other shape is the
//! same all along any axis, since every other one narrows. So the solid is
//! unchanged cell for cell (`occupied`, and `core/tests/same_shape.rs`).
//!
//! Along each axis in turn, the bricks that could join are sorted by what
//! must match and then by where they start, and each run of them end to end
//! becomes one brick, up to `longest` cells. A run is joined whole, from its
//! low end, so a form that is its own mirror image is still joined as one.
//! The three axes are joined twice over, since a row joined along one axis
//! may then match its neighbour along another; an axis is passed over the
//! second time if nothing was joined since it was last joined along, which
//! would find nothing (each run already reaches as far as it can).
//!
//! Only the bricks of a kind with two of them end to end are sorted (see
//! the step below), and what is sorted is a copy of each brick's key,
//! packed into three whole numbers in the same order, beside its index:
//! comparing two is three comparisons of numbers in a contiguous list. The
//! first version sorted the indices of every box and ramp and looked each
//! brick's key up afresh at every comparison: a wall of bookcases (3,819
//! bricks, laid in 0.14 ms) was joined in 1.4 ms, and is now in 0.13 ms
//! (docs/performance.md, "Alike bricks joined"). The bricks are the same,
//! brick for brick and in the same order
//! (`the_same_bricks_as_the_first_version`).

use crate::shapes::{shape_info, CellBrick, Kind, CUBE};

/// What a brick's colour number is carried in through the join: the
/// number alone, or with something of the brick's own that goes where the
/// brick goes and is no part of what makes two bricks alike (a glazed
/// form's hue, to tell afterwards whether the join joined two: see
/// `glass::hue`). Only the colour number is read.
pub(crate) trait Shade: Copy {
    fn colour(self) -> u8;
}

impl Shade for u8 {
    fn colour(self) -> u8 {
        self
    }
}

impl Shade for (u8, u32) {
    fn colour(self) -> u8 {
        self.0
    }
}

/// A brick's place in the sort along one axis: its shape, colour number,
/// place and size across the axis, and start along it, each a whole number
/// with its order kept (a signed one with its sign bit flipped), packed so
/// that comparing `key` compares those in turn; then its index, which
/// orders only bricks that are the same in all of those (lying on each
/// other, as no fitter lays them), and its length along the axis.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    /// shape and colour number, place across (u, then v), size across (u, then v), start along
    key: [u64; 3],
    index: u32,
    length: i32,
}

/// `x` as a whole number of the same order from 0 up.
fn ordered(x: i32) -> u64 {
    (x as u32 ^ 0x8000_0000) as u64
}

/// A brick's kind along an axis (its shape, colour number, and place and
/// size across, `u` and `v`) mixed into 64 bits by multiplying by odd
/// constants, whose top bits are a slot (multiplicative hashing: Knuth, The
/// Art of Computer Programming, vol. 3, section 6.4).
fn kind_of(b: &CellBrick, shade: u8, u: usize, v: usize) -> u64 {
    let w0 = (b.mask as u64) << 40 | (shade as u64) << 32 | ordered(b.min[u]);
    let w1 = ordered(b.min[v]) << 32 | ordered(b.ext[u]);
    // (three products apart, not one after another, so that they are worked out at once)
    w0.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ w1.wrapping_mul(0xc2b2_ae3d_27d4_eb4f) ^ ordered(b.ext[v]).wrapping_mul(0x1656_67b1_9e37_79f9)
}

/// The slot among `1 << bits` of a brick of `kind` (see `kind_of`) starting
/// or ending at `place` along the axis.
fn place(kind: u64, place: i32, bits: u32) -> usize {
    ((kind ^ ordered(place)).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - bits)) as usize
}

/// The axes a brick may be joined along, a bit each: a ramp's prism axis,
/// or every axis for a box; none for a brick of any other shape or a
/// curved one, which no pass joins.
fn axes(b: &CellBrick) -> u8 {
    if !b.special.is_none() {
        return 0;
    }
    if b.mask == CUBE {
        return 0b111;
    }
    match shape_info(b.mask) {
        Some(s) if s.kind == Kind::Ramp => 1 << s.axis,
        _ => 0,
    }
}

/// Whether [`join_alike`] joins ramps that run on ([`run_on`]): on since
/// 2026-11-21. The solid is the same cell for cell
/// (`core/tests/same_shape.rs`); a measured fit's figures are moved by what
/// measuring the joined ramps finds otherwise (`report::rejoined`), since
/// the samples on a slope that count as inside are the middle half of each
/// brick's face; and a blend or stripes cut a joined ramp again where its
/// ramps met wherever they would not have been one colour
/// (`editor/src/paint.rs`, `Paint::run_on`), by its [`Seams`].
const RUN_ON: bool = true;

/// Join alike neighbours among `bricks` (with `shades`, one colour number
/// each, or none at all) into bricks of up to `longest` cells: runs end to
/// end along an axis ([`join_runs`]), and, with [`RUN_ON`], [`join_all`].
/// `seams` is made each place along a slope where ramps that run on were
/// joined ([`Seams`]). Returns how many bricks fewer there are.
pub(crate) fn join_alike<S: Shade>(bricks: &mut Vec<CellBrick>, shades: &mut Vec<S>, longest: i32, seams: &mut Vec<(u32, i32)>) -> usize {
    seams.clear();
    #[cfg(test)]
    tests::GIVEN.with(|given| given.borrow_mut().as_mut().map(|given| given.push((bricks.clone(), shades.iter().map(|s| s.colour()).collect(), longest))));
    if RUN_ON {
        return join_all(bricks, shades, longest, seams);
    }
    join_runs(bricks, shades, longest, None, None)
}

/// Where ramps that run on were joined, for each ramp they became, by its
/// index: places along its first axis across, `u` (see [`ramp_between`]).
/// The ramp is the same solid cut there ([`split_ramp`]), and a paint that
/// changes colour along the slope cuts it there again, so that it is
/// coloured as the ramps it was joined from were (the user, 2026-11-21:
/// colours stay exact). Few ramps have any, so they are kept apart.
type Seams = std::collections::BTreeMap<u32, Vec<i32>>;

/// `seams` with the bricks `gone` taken out of the list: each kept index
/// less the number gone before it.
fn renumber(seams: &mut Seams, gone: &[bool]) {
    if seams.is_empty() {
        return;
    }
    let mut before = Vec::with_capacity(gone.len());
    let mut n = 0u32;
    for g in gone {
        before.push(n);
        n += *g as u32;
    }
    *seams = std::mem::take(seams).into_iter().filter(|(i, _)| !gone[*i as usize]).map(|(i, at)| (i - before[i as usize], at)).collect();
}

/// Runs end to end along an axis ([`join_runs`]), then ramps that run on
/// along their slope ([`run_on`]), and the runs again where that joined
/// any. Returns how many bricks fewer there are.
fn join_all<S: Shade>(bricks: &mut Vec<CellBrick>, shades: &mut Vec<S>, longest: i32, out: &mut Vec<(u32, i32)>) -> usize {
    let before = bricks.len();
    join_runs(bricks, shades, longest, None, None);
    let (mut changed, mut seams) = (Vec::new(), Seams::new());
    if run_on(bricks, shades, longest, &mut changed, &mut seams) > 0 {
        join_runs(bricks, shades, longest, Some(&mut changed), Some(&mut seams));
    }
    out.extend(seams.into_iter().flat_map(|(i, at)| at.into_iter().map(move |x| (i, x))));
    before - bricks.len()
}

/// Join runs of alike bricks end to end along each axis into bricks of up
/// to `longest` cells. Returns how many bricks fewer there are.
///
/// With `changed` (a flag for each brick), the bricks were joined before
/// and only those flagged have changed since: only the kinds of those are
/// looked at, since every other run was joined then. On a large tree this
/// is a few milliseconds where all of them took thirty. A brick a run
/// becomes is flagged in turn. With `seams`, a run of ramps keeps the
/// seams of every ramp in it (each the same across, so at places alike).
fn join_runs<S: Shade>(bricks: &mut Vec<CellBrick>, shades: &mut Vec<S>, longest: i32, mut changed: Option<&mut Vec<bool>>, mut seams: Option<&mut Seams>) -> usize {
    let before = bricks.len();
    let coloured = !shades.is_empty();
    debug_assert!(!coloured || shades.len() == bricks.len(), "a colour number for every brick or none");
    // (a shape does not change as bricks are joined, so each brick's axes are found once and kept beside it)
    let mut along: Vec<u8> = bricks.iter().map(axes).collect();
    let mut sorted: Vec<Entry> = Vec::new();
    let mut gone: Vec<bool> = Vec::new();
    let (mut ends, mut live, mut wanted, mut kinds): (Vec<u64>, Vec<u64>, Vec<u64>, Vec<(u32, u64)>) = Default::default();
    let mut wanted_keys: Vec<[u64; 3]> = Vec::new();
    let (mut lengths, mut pieces): (Vec<i32>, Vec<(usize, usize)>) = Default::default();
    // the step each axis was last joined along at, and the last step that joined anything
    let (mut joined_at, mut changed_at): ([Option<usize>; 3], Option<usize>) = ([None; 3], None);
    for step in 0..6 {
        let axis = step % 3;
        if joined_at[axis].is_some_and(|at| changed_at.is_none_or(|c| c < at)) {
            continue;
        }
        joined_at[axis] = Some(step);
        let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
        // Only the bricks of a kind (shape, colour number, place and size
        // across) with two of them end to end are sorted, which in most
        // builds is a few: a wall of bookcases has none, and sorting all of
        // its 3,819 boxes three times took ten times as long as laying them.
        // A kind is kept whole or left out whole, so the sorted list is the
        // full one less whole kinds, and its runs are the same. Which kinds
        // is found with two tables of bits: each brick marks where it ends
        // in one; a brick that starts at a mark marks its kind in the other.
        // A bit is a slot of a kind (`kind_of`) or of a kind's end (`place`);
        // two that share one only keep a few kinds more than need be. (A
        // table has 32 slots or more for each brick it holds.)
        let bits_for = |n: usize| (n * 32).next_power_of_two().trailing_zeros().max(6);
        let clear = |table: &mut Vec<u64>, bits: u32| {
            table.clear();
            table.resize(1 << (bits - 6), 0);
        };
        let set = |table: &mut [u64], slot: usize| table[slot >> 6] |= 1 << (slot & 63);
        let has = |table: &[u64], slot: usize| table[slot >> 6] >> (slot & 63) & 1 != 0;
        let shade = |i: usize| if coloured { shades[i].colour() } else { 0 };
        // (an `Entry`'s key but for its start along)
        let across = |i: usize, b: &CellBrick| [(b.mask as u64) << 40 | (shade(i) as u64) << 32 | ordered(b.min[u]), ordered(b.min[v]) << 32 | ordered(b.ext[u]), ordered(b.ext[v]) << 32];
        // With `changed`, the kinds of the bricks changed, in a table of
        // their own and then exactly, in order: a kind let in by sharing a
        // slot may hold a run that two passes along the axes left, and would
        // be joined in a form and not in its mirror image.
        let wanted_bits = changed.as_deref().map(|changed| {
            let bits = bits_for(changed.iter().filter(|c| **c).count());
            clear(&mut wanted, bits);
            wanted_keys.clear();
            for (i, b) in bricks.iter().enumerate().filter(|&(i, _)| changed[i] && along[i] >> axis & 1 != 0) {
                set(&mut wanted, (kind_of(b, shade(i), u, v) >> (64 - bits)) as usize);
                wanted_keys.push(across(i, b));
            }
            wanted_keys.sort_unstable();
            bits
        });
        kinds.clear();
        for (i, (b, &axes)) in bricks.iter().zip(&along).enumerate() {
            if axes >> axis & 1 != 0 {
                let kind = kind_of(b, shade(i), u, v);
                if wanted_bits.is_none_or(|bits| has(&wanted, (kind >> (64 - bits)) as usize) && wanted_keys.binary_search(&across(i, b)).is_ok()) {
                    kinds.push((i as u32, kind));
                }
            }
        }
        if kinds.len() < 2 {
            continue;
        }
        let bits = bits_for(kinds.len());
        clear(&mut ends, bits);
        clear(&mut live, bits);
        for &(i, kind) in &kinds {
            let b = &bricks[i as usize];
            set(&mut ends, place(kind, b.min[axis].wrapping_add(b.ext[axis]), bits));
        }
        for &(i, kind) in &kinds {
            if has(&ends, place(kind, bricks[i as usize].min[axis], bits)) {
                set(&mut live, (kind >> (64 - bits)) as usize);
            }
        }
        sorted.clear();
        for &(i, kind) in &kinds {
            if has(&live, (kind >> (64 - bits)) as usize) {
                let b = &bricks[i as usize];
                let [k0, k1, k2] = across(i as usize, b);
                sorted.push(Entry { key: [k0, k1, k2 | ordered(b.min[axis])], index: i, length: b.ext[axis] });
            }
        }
        if sorted.len() < 2 {
            continue;
        }
        let start = |e: &Entry| (e.key[2] & 0xffff_ffff) as u32 as i32 ^ i32::MIN;
        sorted.sort_unstable();
        // the same shape, colour, place and size across: all but the start along
        let alike = |a: &Entry, b: &Entry| a.key[0] == b.key[0] && a.key[1] == b.key[1] && a.key[2] >> 32 == b.key[2] >> 32;
        let mut joined = false;
        let mut at = 0;
        while at < sorted.len() {
            // the whole run, however long; then cut where `split_run` says
            let mut end = at + 1;
            while end < sorted.len() {
                let (last, next) = (&sorted[end - 1], &sorted[end]);
                if !alike(last, next) || start(last) + last.length != start(next) {
                    break;
                }
                end += 1;
            }
            lengths.clear();
            lengths.extend(sorted[at..end].iter().map(|e| e.length));
            pieces.clear();
            split_run(&lengths, longest, &mut pieces);
            for &(lo, hi) in &pieces {
                if hi - lo < 2 {
                    continue;
                }
                let (at, end) = (at + lo, at + hi);
                let first = &sorted[at];
                let length: i32 = lengths[lo..hi].iter().sum();
                let keep = sorted[at..end].iter().map(|e| e.index).min().unwrap_or(first.index);
                if !joined {
                    gone.clear();
                    gone.resize(bricks.len(), false);
                    joined = true;
                }
                // The run becomes the one of its bricks laid first, and
                // not the lowest: a form flipped is its bricks mirrored
                // one by one in the same order (`spec::build_at`), so it
                // then keeps the same bricks in the same order as the
                // form unflipped, colour numbers and all. Kept as the
                // lowest, a flipped piece of furniture had its colour
                // numbers in another order.
                for e in &sorted[at..end] {
                    gone[e.index as usize] = e.index != keep;
                }
                let b = &mut bricks[keep as usize];
                (b.min[axis], b.ext[axis]) = (start(first), length);
                if let Some(changed) = changed.as_deref_mut() {
                    changed[keep as usize] = true;
                }
                if let Some(seams) = seams.as_deref_mut().filter(|seams| !seams.is_empty()) {
                    let mut all: Vec<i32> = sorted[at..end].iter().filter_map(|e| seams.remove(&e.index)).flatten().collect();
                    if !all.is_empty() {
                        all.sort_unstable();
                        all.dedup();
                        seams.insert(keep, all);
                    }
                }
            }
            at = end;
        }
        if joined {
            changed_at = Some(step);
            if let Some(seams) = seams.as_deref_mut() {
                renumber(seams, &gone);
            }
            let mut k = 0;
            bricks.retain(|_| {
                k += 1;
                !gone[k - 1]
            });
            let mut k = 0;
            along.retain(|_| {
                k += 1;
                !gone[k - 1]
            });
            if let Some(changed) = changed.as_deref_mut() {
                let mut k = 0;
                changed.retain(|_| {
                    k += 1;
                    !gone[k - 1]
                });
            }
            if coloured {
                let mut k = 0;
                shades.retain(|_| {
                    k += 1;
                    !gone[k - 1]
                });
            }
        }
    }
    before - bricks.len()
}

/// A run of bricks end to end, of `lengths` in order, cut into pieces of
/// up to `longest` (each a range of the run): the whole run if it is no
/// longer. A longer one is cut alike from both ends, so that a form and
/// its mirror image are cut alike (the user's request, 2026-11-21): the
/// most bricks from the lower end that fit and the most from the upper
/// end, then the same of what is left between. Where those two overlap,
/// the run is no longer than two of `longest`, and it is cut in two at its
/// middle if a brick ends there, or else on either side of the brick the
/// middle falls in. Cut from the lower end alone, a run of 4,500 was 4,000
/// and 500, and its mirror image 500 and 4,000: a solid the same, other
/// bricks. A brick longer than `longest` alone is a piece of its own.
fn split_run(lengths: &[i32], longest: i32, pieces: &mut Vec<(usize, usize)>) {
    let longest = longest as i64;
    let (mut lo, mut hi) = (0, lengths.len());
    // (the pieces from the upper end, the uppermost first)
    let mut from_top: Vec<(usize, usize)> = Vec::new();
    while lo < hi {
        let total: i64 = lengths[lo..hi].iter().map(|&l| l as i64).sum();
        if total <= longest {
            pieces.push((lo, hi));
            break;
        }
        let (mut p, mut low) = (lo + 1, lengths[lo] as i64);
        while p < hi && low + lengths[p] as i64 <= longest {
            low += lengths[p] as i64;
            p += 1;
        }
        let (mut s, mut high) = (hi - 1, lengths[hi - 1] as i64);
        while s > lo && high + lengths[s - 1] as i64 <= longest {
            s -= 1;
            high += lengths[s] as i64;
        }
        if p <= s {
            pieces.push((lo, p));
            from_top.push((s, hi));
            (lo, hi) = (p, s);
            continue;
        }
        // (the brick `k` the middle falls in, or that starts there)
        let (mut k, mut before) = (lo, 0i64);
        while 2 * (before + lengths[k] as i64) <= total {
            before += lengths[k] as i64;
            k += 1;
        }
        let cuts = if 2 * before == total { [(lo, k), (k, hi), (hi, hi)] } else { [(lo, k), (k, k + 1), (k + 1, hi)] };
        pieces.extend(cuts.into_iter().filter(|(a, b)| a < b));
        break;
    }
    pieces.extend(from_top.into_iter().rev());
}

/// How many times [`run_on`] looks again, each after the last time joined
/// some. Each time joins the ramps of a slope in pairs, so a slope of `n`
/// ramps in a row is one after about log2(n) times: 12 reach the game's
/// longest brick of one-cell ramps (4,000).
const RUN_ON_TIMES: u8 = 12;

/// A plain ramp's prism axis, and the two ends of its slope across that
/// axis (each a corner of its box on the other two axes, `u` then `v`):
/// `from` and `to`, in the one order every ramp of its mask has. Another
/// ramp of the same mask whose `from` is this one's `to`, of the same
/// slope, lies on the line of this one's slope, further along it. `None`
/// for any other brick.
pub fn slope(b: &CellBrick) -> Option<(usize, [i32; 2], [i32; 2])> {
    if !b.special.is_none() || b.mask == CUBE {
        return None;
    }
    let s = shape_info(b.mask).filter(|s| s.kind == Kind::Ramp)?;
    let axis = s.axis as usize;
    let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
    // (`corner` is a corner of the missing edge: the slope goes towards it along u, and away from it along v)
    let (rise_u, rise_v) = (s.corner >> u & 1 == 1, s.corner >> v & 1 == 0);
    let (lo, hi) = ([b.min[u], b.min[v]], [b.min[u] + b.ext[u], b.min[v] + b.ext[v]]);
    let from = [if rise_u { lo[0] } else { hi[0] }, if rise_v { lo[1] } else { hi[1] }];
    let to = [if rise_u { hi[0] } else { lo[0] }, if rise_v { hi[1] } else { lo[1] }];
    Some((axis, from, to))
}

/// The piece of ramp `b` between two places `x0` and `x1` along its slope,
/// each a place along its first axis across (`u`) where ramps that run on
/// met: a ramp of the same shape and slope, from where the slope is at `x0`
/// to where it is at `x1`. `None` if `b` is not a plain ramp, or the slope
/// is not at a whole cell there.
pub fn ramp_between(b: &CellBrick, x0: i32, x1: i32) -> Option<CellBrick> {
    let (axis, from, to) = slope(b)?;
    let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
    let (y0, y1) = (across(from, to, x0)?, across(from, to, x1)?);
    let mut piece = *b;
    (piece.min[u], piece.ext[u]) = (x0.min(x1), (x1 - x0).abs());
    (piece.min[v], piece.ext[v]) = (y0.min(y1), (y1 - y0).abs());
    Some(piece)
}

/// Where a slope from `from` to `to` (as [`slope`] gives them) is across
/// `v` where it is at `x` along `u`, in proportion; `None` if not at a
/// whole cell.
fn across(from: [i32; 2], to: [i32; 2], x: i32) -> Option<i32> {
    let (run, rise) = ((to[0] - from[0]) as i64, (to[1] - from[1]) as i64);
    let y = from[1] as i64 * run + (x - from[0]) as i64 * rise;
    (y % run == 0).then(|| (y / run) as i32)
}

/// The point of ramp `b`'s slope where it is at `x` along `u`, on the low
/// face of its box across the prism axis; `None` if `b` is not a plain
/// ramp or the slope is not at a whole cell there. A seam ([`Seams`]) is
/// a place along `u`, and a turn of the ramp may make its `u` the turned
/// ramp's `v`: so a turned build carries each seam over as this point,
/// turned, and reads the turned ramp's `u` of it (`spec::try_build`).
pub fn slope_point(b: &CellBrick, x: i32) -> Option<[i32; 3]> {
    let (axis, from, to) = slope(b)?;
    let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
    let mut p = b.min;
    (p[u], p[v]) = (x, across(from, to, x)?);
    Some(p)
}

/// Ramp `b` cut where the slope is at each of `at` (places along its
/// first axis across, `u`, as [`ramp_between`]): a ramp of the same shape
/// and slope between each two cuts, and the box beside each lower piece
/// and under the rest, which the one ramp held. The same solid cell for
/// cell, as two ramps that run on and the box between them are one ramp
/// ([`run_on`]). The pieces from the lower end of the slope up, each ramp
/// before its box. `None` if `b` is not a plain ramp, or a cut is not at
/// a whole cell or is outside it.
pub fn split_ramp(b: &CellBrick, at: &[i32]) -> Option<Vec<CellBrick>> {
    let (axis, from, to) = slope(b)?;
    let v = [2, 2, 1][axis];
    let up = (to[0] - from[0]).signum();
    let mut cuts: Vec<i32> = at.iter().copied().filter(|&x| x != from[0] && x != to[0]).collect();
    if cuts.iter().any(|&x| (x - from[0]) * up < 0 || (to[0] - x) * up < 0) {
        return None;
    }
    // (from the lower end up)
    cuts.sort_unstable_by_key(|&x| (x - from[0]) * up);
    cuts.dedup();
    let mut pieces = Vec::with_capacity(cuts.len() * 2 + 1);
    let mut start = from[0];
    for &x in cuts.iter().chain([to[0]].iter()) {
        let piece = ramp_between(b, start, x)?;
        pieces.push(piece);
        if x != to[0] {
            // beside this piece across `u`, and from where it ends across `v` to the ramp's upper end
            let mut room = piece;
            room.mask = CUBE;
            let (y, end) = (if to[1] > from[1] { piece.min[v] + piece.ext[v] } else { piece.min[v] }, to[1]);
            (room.min[v], room.ext[v]) = (y.min(end), (end - y).abs());
            pieces.push(room);
        }
        start = x;
    }
    Some(pieces)
}

/// A box of cells: its lowest cell and one past its highest.
pub(crate) type Room = ([i32; 3], [i32; 3]);

pub(crate) fn room(b: &CellBrick) -> Room {
    (b.min, [0, 1, 2].map(|q| b.min[q] + b.ext[q]))
}

/// Two ramps that run on: the lower one's index, the upper one's, the
/// prism axis, the box between them (beside the lower, under the upper),
/// and the box on the other side of their slope (beside the upper, over
/// the lower), which the one ramp's box holds and its solid does not.
struct Pair {
    low: u32,
    high: u32,
    axis: usize,
    between: Room,
    open: Room,
}

/// A grid of buckets over some boxes, each bucket listing the boxes that
/// reach it, so that a brick looks only at the boxes near it, and a brick
/// far from all of them at none. About eight buckets a box, of a side a
/// power of two, at least 8 cells.
pub(crate) struct Grid {
    lo: [i32; 3],
    hi: [i32; 3],
    shift: u32,
    dims: [usize; 3],
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Grid {
    pub(crate) fn new(rooms: &[Room]) -> Grid {
        let (mut lo, mut hi) = rooms[0];
        for r in rooms {
            (lo, hi) = ([0, 1, 2].map(|k| lo[k].min(r.0[k])), [0, 1, 2].map(|k| hi[k].max(r.1[k])));
        }
        let span = |shift: u32| [0, 1, 2].map(|k| ((hi[k] - 1 - lo[k]) as i64 >> shift) as u64 + 1);
        let mut shift = 3;
        while span(shift).iter().product::<u64>() > rooms.len() as u64 * 8 + 64 {
            shift += 1;
        }
        let dims = span(shift).map(|d| d as usize);
        let mut grid = Grid { lo, hi, shift, dims, start: vec![0; dims[0] * dims[1] * dims[2] + 1], items: Vec::new() };
        // two passes, as `tree::Model`'s buckets: count each bucket's boxes, then fill
        let each = |grid: &Grid, f: &mut dyn FnMut(usize, u32)| {
            for (n, r) in rooms.iter().enumerate() {
                let (a, b) = (grid.bucket(r.0), grid.bucket(r.1.map(|x| x - 1)));
                for z in a[2]..=b[2] {
                    for y in a[1]..=b[1] {
                        for x in a[0]..=b[0] {
                            f(grid.index([x, y, z]), n as u32);
                        }
                    }
                }
            }
        };
        let mut start = std::mem::take(&mut grid.start);
        each(&grid, &mut |b, _| start[b + 1] += 1);
        for b in 1..start.len() {
            start[b] += start[b - 1];
        }
        let mut items = vec![0u32; *start.last().unwrap() as usize];
        let mut next = start.clone();
        each(&grid, &mut |b, n| {
            items[next[b] as usize] = n;
            next[b] += 1;
        });
        (grid.start, grid.items) = (start, items);
        grid
    }

    fn bucket(&self, p: [i32; 3]) -> [usize; 3] {
        [0, 1, 2].map(|k| ((p[k] - self.lo[k]) >> self.shift) as usize)
    }

    fn index(&self, c: [usize; 3]) -> usize {
        c[0] + self.dims[0] * (c[1] + self.dims[1] * c[2])
    }

    /// Each of the grid's boxes (by its place in the list it was made of)
    /// that `r` meets, once each, with the room they share.
    pub(crate) fn meeting(&self, r: Room, mut f: impl FnMut(usize, Room), rooms: &[Room]) {
        if (0..3).any(|q| r.1[q] <= self.lo[q] || r.0[q] >= self.hi[q]) {
            return;
        }
        let (a, b) = (self.bucket([0, 1, 2].map(|q| r.0[q].max(self.lo[q]))), self.bucket([0, 1, 2].map(|q| r.1[q].min(self.hi[q]) - 1)));
        for z in a[2]..=b[2] {
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    let at = self.index([x, y, z]);
                    for &n in &self.items[self.start[at] as usize..self.start[at + 1] as usize] {
                        let p = rooms[n as usize];
                        let shared = ([0, 1, 2].map(|q| r.0[q].max(p.0[q])), [0, 1, 2].map(|q| r.1[q].min(p.1[q])));
                        // (counted once: in the bucket of the lowest cell they share)
                        if (0..3).all(|q| shared.0[q] < shared.1[q]) && self.bucket(shared.0) == [x, y, z] {
                            f(n as usize, shared);
                        }
                    }
                }
            }
        }
    }
}

/// Ramps that run on, joined into one: two ramps of the same shape the
/// same way round and the same colour number, of the same slope and the
/// same place and length along their prism axis, one starting where the
/// other's slope ends. One ramp as wide and as tall as both holds them,
/// one box more beside the lower and under the upper (on the side of
/// their square corner: the cells across of the lower one's `u` and the
/// upper one's `v`), and on the other side of the slope a box its solid
/// does not reach into but its box does. So they are joined only where
/// the box between is wholly filled by plain boxes of their colour and
/// the box on the other side holds no brick at all (no two bricks may
/// share a cell). The boxes between are cut away round it: a box wholly
/// in it goes, and a box across it and out of one side only is cut short
/// to that side. Any other box there, which would be cut in two or more,
/// keeps the ramps apart. Three bricks or more become two or fewer each
/// time, and the solid is the same cell for cell: the slope is one plane
/// along both ramps, and the cells beside it are whole on the one side
/// and empty on the other.
///
/// The ramps of a slope are joined in pairs, again and again, up to
/// [`RUN_ON_TIMES`]: along each slope from its lower end (its `from`),
/// each pair that can be joined is, and the ramp after it starts the next.
/// A box two pairs would cut is left to neither. So which pairs are joined
/// follows from the bricks' places alone, not their order, and a form that
/// is its own mirror image is joined as one (an arch's feet alike); taken
/// in the order the ramps were laid, an arch's left foot joined one pair
/// of a slope of three and its right foot the other. A mirror image keeps
/// a slope's lower end, as the turn that exchanges two axes does not;
/// nor are boxes joined the same with two axes exchanged ([`join_runs`]
/// joins along x first), and the boxes say which ramps may join, so a form
/// the same turned is the same shape turned but not always the same bricks.
/// The joined ramp is the one of the two laid first: a flipped form, its
/// bricks mirrored one by one in the same order, keeps the same order.
/// Each brick that changes is flagged in `changed` (made one flag a
/// brick), for [`join_runs`], and each joined ramp's [`Seams`] put in
/// `seams`. Returns how many bricks fewer there are.
///
/// Every brick is looked at once, the first time; after that, only the
/// ramps paired then and the bricks in the way of their slopes. A joined
/// ramp starts where its first ramp did and ends where its last did, so
/// two joined ramps that run on hold two of the first pairs end to end;
/// and the boxes between and on the other side lie in the box round the
/// whole slope they are on. Looking at all 317,000 bricks of a large oak
/// each time took 20 ms a time, five times.
fn run_on<S: Shade>(bricks: &mut Vec<CellBrick>, shades: &mut Vec<S>, longest: i32, changed: &mut Vec<bool>, seams: &mut Seams) -> usize {
    let before = bricks.len();
    changed.clear();
    changed.resize(bricks.len(), false);
    // (no brick is taken out of the list until the end, so an index stays the brick's)
    let mut ramps: Vec<u32> = (0..bricks.len() as u32).filter(|&i| slope(&bricks[i as usize]).is_some()).collect();
    if ramps.len() < 2 {
        return 0;
    }
    let mut gone = vec![false; bricks.len()];
    let mut near: Vec<u32> = Vec::new();
    for time in 0..RUN_ON_TIMES {
        let pairs = pairs(bricks, shades, longest, &ramps);
        if pairs.is_empty() {
            break;
        }
        if time == 0 {
            (ramps, near) = in_the_way(bricks, &pairs);
        }
        if !take(bricks, shades, &pairs, &near, &mut gone, changed, seams) {
            break;
        }
        ramps.retain(|&i| !gone[i as usize]);
        near.retain(|&k| !gone[k as usize]);
    }
    if gone.iter().any(|g| *g) {
        renumber(seams, &gone);
        let keep = |k: &mut usize| {
            *k += 1;
            !gone[*k - 1]
        };
        let mut k = 0;
        bricks.retain(|_| keep(&mut k));
        let mut k = 0;
        changed.retain(|_| keep(&mut k));
        if !shades.is_empty() {
            let mut k = 0;
            shades.retain(|_| keep(&mut k));
        }
    }
    before - bricks.len()
}

/// The pairs of `ramps` (indices in order) that run on, in the order of
/// their lower ramps. They are found by sorting the ramps by what must
/// match and their `from`, and looking each one's `to` up.
fn pairs<S: Shade>(bricks: &[CellBrick], shades: &[S], longest: i32, ramps: &[u32]) -> Vec<Pair> {
    let shade = |i: usize| shades.get(i).map_or(0, |s| s.colour());
    // what must match (shape, colour, place and length along the prism axis), then an end of the slope
    let key = |b: &CellBrick, shade: u8, axis: usize, at: [i32; 2]| [(b.mask as u64) << 40 | (shade as u64) << 32 | ordered(b.min[axis]), ordered(b.ext[axis]) << 32 | ordered(at[0]), ordered(at[1])];
    let (mut starts, mut ends): (Vec<([u64; 3], u32)>, Vec<(u32, u8, [u64; 3])>) = (Vec::with_capacity(ramps.len()), Vec::with_capacity(ramps.len()));
    for &i in ramps {
        let b = &bricks[i as usize];
        let (axis, from, to) = slope(b).expect("a ramp");
        starts.push((key(b, shade(i as usize), axis, from), i));
        ends.push((i, axis as u8, key(b, shade(i as usize), axis, to)));
    }
    starts.sort_unstable();
    let mut pairs = Vec::new();
    for &(i, axis, to) in &ends {
        let Ok(at) = starts.binary_search_by(|s| s.0.cmp(&to)) else { continue };
        let (j, axis) = (starts[at].1, axis as usize);
        let (a, b) = (&bricks[i as usize], &bricks[j as usize]);
        let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
        // the same slope, and no longer than allowed
        if a.ext[u] as i64 * b.ext[v] as i64 != b.ext[u] as i64 * a.ext[v] as i64 || a.ext[u] + b.ext[u] > longest || a.ext[v] + b.ext[v] > longest {
            continue;
        }
        let (mut lo, mut hi) = ([0; 3], [0; 3]);
        (lo[u], hi[u]) = (a.min[u], a.min[u] + a.ext[u]);
        (lo[v], hi[v]) = (b.min[v], b.min[v] + b.ext[v]);
        (lo[axis], hi[axis]) = (a.min[axis], a.min[axis] + a.ext[axis]);
        let (mut olo, mut ohi) = (lo, hi);
        (olo[u], ohi[u]) = (b.min[u], b.min[u] + b.ext[u]);
        (olo[v], ohi[v]) = (a.min[v], a.min[v] + a.ext[v]);
        pairs.push(Pair { low: i, high: j, axis, between: (lo, hi), open: (olo, ohi) });
    }
    pairs
}

/// The ramps of the first `pairs`, which are the only ones that can ever
/// join, and the bricks that can ever be in their way: those in the box
/// round a slope of them, the pairs end to end. Each in order.
fn in_the_way(bricks: &[CellBrick], pairs: &[Pair]) -> (Vec<u32>, Vec<u32>) {
    let mut ramps: Vec<u32> = pairs.iter().flat_map(|p| [p.low, p.high]).collect();
    ramps.sort_unstable();
    ramps.dedup();
    let mut slopes: Vec<Room> = Vec::new();
    along_slopes(pairs, |run| {
        let mut r = room(&bricks[pairs[run[0]].low as usize]);
        for &n in run {
            let s = room(&bricks[pairs[n].high as usize]);
            r = ([0, 1, 2].map(|q| r.0[q].min(s.0[q])), [0, 1, 2].map(|q| r.1[q].max(s.1[q])));
        }
        slopes.push(r);
    });
    let grid = Grid::new(&slopes);
    let mut near = Vec::new();
    for (k, b) in bricks.iter().enumerate() {
        let mut meets = false;
        grid.meeting(room(b), |_, _| meets = true, &slopes);
        if meets {
            near.push(k as u32);
        }
    }
    (ramps, near)
}

/// Each slope of `pairs` (made by [`pairs`], so in the order of their
/// lower ramps), from its lowest pair up, as the pairs' places in the list.
/// A ramp has one ramp at most running on from it, and one at most it runs
/// on from: two would share its cells.
fn along_slopes(pairs: &[Pair], mut f: impl FnMut(&[usize])) {
    let mut highs: Vec<u32> = pairs.iter().map(|p| p.high).collect();
    highs.sort_unstable();
    let mut run = Vec::new();
    for first in 0..pairs.len() {
        if highs.binary_search(&pairs[first].low).is_ok() {
            continue;
        }
        run.clear();
        let mut at = first;
        loop {
            run.push(at);
            let Ok(next) = pairs.binary_search_by_key(&pairs[at].high, |p| p.low) else { break };
            at = next;
        }
        f(&run);
    }
}

/// Join those of `pairs` that may be (see [`run_on`]), finding what is in
/// their way among the bricks `near`, along each slope from its lower end:
/// `gone` the bricks joined into another or cut away whole, `changed` each
/// one changed, and `seams` each joined ramp's. Whether any were joined.
fn take<S: Shade>(bricks: &mut [CellBrick], shades: &[S], pairs: &[Pair], near: &[u32], gone: &mut [bool], changed: &mut [bool], seams: &mut Seams) -> bool {
    let shade = |i: usize| shades.get(i).map_or(0, |s| s.colour());
    // each pair's box between, then its box on the other side
    let rooms: Vec<Room> = pairs.iter().flat_map(|p| [p.between, p.open]).collect();
    let grid = Grid::new(&rooms);
    // How many cells of each box between the plain boxes in it fill, and
    // whether any brick keeps the pair apart: in it, of another colour or
    // shape, or cut in two by it; on the other side, any brick at all.
    let (mut filled, mut spoilt, mut hits) = (vec![0i64; pairs.len()], vec![false; pairs.len()], Vec::<(u32, u32)>::new());
    for &k in near {
        let b = &bricks[k as usize];
        let r = room(b);
        let plain = b.mask == CUBE && b.special.is_none();
        grid.meeting(r, |m, shared| {
            let (n, between) = (m / 2, rooms[m & !1]);
            let sides = (0..3).filter(|&q| r.0[q] < between.0[q]).count() + (0..3).filter(|&q| r.1[q] > between.1[q]).count();
            if m & 1 == 1 || !plain || shade(k as usize) != shade(pairs[n].low as usize) || sides > 1 {
                spoilt[n] = true;
            } else {
                filled[n] += (0..3).map(|q| (shared.1[q] - shared.0[q]) as i64).product::<i64>();
                hits.push((k, n as u32));
            }
        }, &rooms);
    }
    // a box two pairs would cut, left to neither
    hits.sort_unstable();
    for w in hits.windows(2) {
        if w[0].0 == w[1].0 {
            (spoilt[w[0].1 as usize], spoilt[w[1].1 as usize]) = (true, true);
        }
    }
    hits.sort_unstable_by_key(|&(k, n)| (n, k));
    let boxes = |n: usize| {
        let from = hits.partition_point(|h| (h.1 as usize) < n);
        &hits[from..hits.partition_point(|h| (h.1 as usize) <= n)]
    };
    let can = |n: usize| {
        let (lo, hi) = pairs[n].between;
        !spoilt[n] && filled[n] == (0..3).map(|q| (hi[q] - lo[q]) as i64).product::<i64>()
    };
    let mut joining = Vec::new();
    along_slopes(pairs, |run| {
        let mut at = 0;
        while at < run.len() {
            if can(run[at]) {
                joining.push(run[at]);
                // (its upper ramp is taken: the next pair that may join starts above it)
                at += 2;
            } else {
                at += 1;
            }
        }
    });
    for &n in &joining {
        let p = &pairs[n];
        let (i, j) = (p.low as usize, p.high as usize);
        let (a, b) = (bricks[i], bricks[j]);
        let mut ramp = a;
        let (u, v) = [(1, 2), (0, 2), (0, 1)][p.axis];
        for q in [u, v] {
            let (low, high) = (a.min[q].min(b.min[q]), (a.min[q] + a.ext[q]).max(b.min[q] + b.ext[q]));
            (ramp.min[q], ramp.ext[q]) = (low, high - low);
        }
        bricks[i.min(j)] = ramp;
        changed[i.min(j)] = true;
        gone[i.max(j)] = true;
        // (the seams of both, and where they meet: the upper end of the lower one's slope)
        let mut at: Vec<i32> = [i, j].iter().filter_map(|k| seams.remove(&(*k as u32))).flatten().collect();
        at.push(slope(&a).expect("a ramp").2[0]);
        at.sort_unstable();
        seams.insert(i.min(j) as u32, at);
        let (lo, hi) = p.between;
        for &(k, _) in boxes(n) {
            let k = k as usize;
            changed[k] = true;
            let c = &mut bricks[k];
            let high = [0, 1, 2].map(|q| c.min[q] + c.ext[q]);
            if let Some(q) = (0..3).find(|&q| c.min[q] < lo[q]) {
                c.ext[q] = lo[q] - c.min[q];
            } else if let Some(q) = (0..3).find(|&q| high[q] > hi[q]) {
                (c.min[q], c.ext[q]) = (hi[q], high[q] - hi[q]);
            } else {
                gone[k] = true;
            }
        }
    }
    !joining.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::occupied::digest;
    use crate::shapes::{all_masks, Special};

    thread_local! {
        /// What [`join_alike`] was given on this thread while `Some`: a
        /// build's bricks before the join, so a test can time the join alone.
        pub(super) static GIVEN: std::cell::RefCell<Option<Vec<(Vec<CellBrick>, Vec<u8>, i32)>>> = const { std::cell::RefCell::new(None) };
    }

    /// The join's own processor time (`par::meter`), the runs alone and with
    /// ramps that run on, on the forms of `core/tests/same_shape.rs` that
    /// have ramps to join and the oak six times its size: the figures of
    /// docs/performance.md, "Alike bricks joined". Each is the least of two
    /// goes (one of a build) of the work repeated until a go is a quarter of a second or
    /// more, so that the system clock's ticks of 15.6 ms are lost in it; a
    /// join is timed on copies of the bricks the build gave it, less the
    /// copying. Ramps that run on add to the join less than a tenth of the
    /// time the whole build takes.
    #[test]
    fn ramps_that_run_on_add_little_to_a_builds_time() {
        use crate::par::meter::least;
        // (milliseconds a time of `work`, repeated until a go is long enough to time)
        let each = |goes: usize, work: &mut dyn FnMut() -> usize| {
            let mut times = 1;
            loop {
                let took = least(goes, || (0..times).map(|_| work()).sum::<usize>());
                let took = took.as_secs_f64();
                if took >= 0.25 || times >= 1 << 20 {
                    return took * 1000.0 / times as f64;
                }
                // (straight to a third of a second once a go is a few ticks long)
                times = if took >= 0.05 { (times as f64 * 0.33 / took).ceil() as usize } else { times * 8 };
            }
        };
        let forms = [
            ("sphere r30 filled", "form = sphere\npoints = 0.5,0.5,0.5\nradius = 30\nfill = true"),
            ("sphere r30 shell", "form = sphere\npoints = 0.5,0.5,0.5\nradius = 30\nfill = false\nthick = 3"),
            ("sphere r80 filled", "form = sphere\npoints = 0.5,0.5,0.5\nradius = 80\nfill = true"),
            ("sphere r80 shell", "form = sphere\npoints = 0.5,0.5,0.5\nradius = 80\nfill = false\nthick = 4"),
            ("dome", "form = sphere\npoints = 0.5,0.5,0.5\nradius = 40\ncut = 0,inf\nfill = false\nthick = 3"),
            ("arch span 240", "form = arch round\npoints = -119.5,0.5,0.5;120.5,0.5,0.5\nthick = 8\ndepth = 8"),
            ("revolve bell", "form = revolve\npoints = 0.5,0.5,40;9,0.5,39;13,0.5,33;15,0.5,22;18,0.5,10;24,0.5,3;26,0.5,0\nfill = true"),
            ("spline band", "form = spline\npoints = 0.5,0.5,0.5;40.5,30.5,0.5;80.5,0.5,0.5;120.5,20.5,0.5\nthick = 4\ndepth = 3"),
            ("maze", "form = maze\npoints = 0.5,0.5,0.5\nradius = 144"),
            ("pillar", "form = pillar\npoints = 0.5,0.5,0\nradius = 10\npillar = corinthian"),
            ("oak six times", "form = tree\ntree = oak,2\npoints = 0.5,0.5,0\nradius = 186\nrise = 660"),
        ];
        for (name, text) in forms {
            let spec = crate::report::parse_spec(text).unwrap();
            GIVEN.with(|given| *given.borrow_mut() = Some(Vec::new()));
            let built = crate::spec::build(&spec).unwrap();
            let given = GIVEN.with(|given| given.borrow_mut().take()).unwrap();
            let build = each(1, &mut || crate::spec::build(&spec).unwrap().bricks.len());
            // (the form's own join: a patterned form's plain copy is joined after it)
            let (bricks, shades, longest) = &given[0];
            let copied = each(2, &mut || (bricks.clone(), shades.clone()).0.len());
            let runs = each(2, &mut || { let (mut b, mut s) = (bricks.clone(), shades.clone()); join_runs(&mut b, &mut s, *longest, None, None); b.len() });
            let all = each(2, &mut || { let (mut b, mut s) = (bricks.clone(), shades.clone()); join_all(&mut b, &mut s, *longest); b.len() });
            let (mut off, mut on) = (bricks.clone(), bricks.clone());
            join_runs(&mut off, &mut shades.clone(), *longest, None, None);
            join_all(&mut on, &mut shades.clone(), *longest);
            assert_eq!(on.len(), built.bricks.len(), "{name}");
            let (runs, all) = ((runs - copied).max(0.0), (all - copied).max(0.0));
            eprintln!("{name}: {} bricks given, {} joined without ramps that run on, {} with; join {runs:.3} ms, with them {all:.3} ms; the build {build:.1} ms", bricks.len(), off.len(), on.len());
            assert!(all - runs < build / 10.0, "{name}: ramps that run on took {all:.3} ms where the runs took {runs:.3} ms, of a build of {build:.1} ms");
        }
    }

    /// [`super::join_all`], its seams left out.
    fn join_all(bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>, longest: i32) -> usize {
        super::join_all(bricks, shades, longest, &mut Vec::new())
    }

    fn brick(mask: u8, min: [i32; 3], ext: [i32; 3]) -> CellBrick {
        CellBrick { mask, special: Special::NONE, min, ext }
    }

    /// Boxes in a row and in a slab become one; a ramp joins along its own
    /// axis and not across its slope; other colours and other shapes stay
    /// apart; and the solid is the same throughout.
    #[test]
    fn alike_neighbours_join_and_nothing_else_does() {
        let ramp = all_masks().into_iter().find(|m| shape_info(*m).is_some_and(|s| s.kind == Kind::Ramp && s.axis == 0)).unwrap();
        let tet = all_masks().into_iter().find(|m| shape_info(*m).is_some_and(|s| s.kind == Kind::Tet)).unwrap();
        let mut bricks = vec![
            // a slab of four boxes, 2 by 2
            brick(CUBE, [0, 0, 0], [3, 1, 1]),
            brick(CUBE, [3, 0, 0], [2, 1, 1]),
            brick(CUBE, [0, 1, 0], [3, 1, 1]),
            brick(CUBE, [3, 1, 0], [2, 1, 1]),
            // three ramps along x, their own axis
            brick(ramp, [0, 0, 5], [1, 1, 1]),
            brick(ramp, [1, 0, 5], [2, 1, 1]),
            brick(ramp, [3, 0, 5], [1, 1, 1]),
            // two ramps across their slope, along y: not one ramp
            brick(ramp, [0, 4, 5], [1, 1, 1]),
            brick(ramp, [0, 5, 5], [1, 1, 1]),
            // two tetrahedra side by side
            brick(tet, [9, 0, 0], [1, 1, 1]),
            brick(tet, [10, 0, 0], [1, 1, 1]),
            // a box of another colour beside the slab
            brick(CUBE, [5, 0, 0], [1, 1, 1]),
        ];
        let mut shades = vec![0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 3];
        let was = digest(&bricks, &shades);
        // (the slab's four boxes are one and the three ramps along x are one: five fewer)
        assert_eq!(join_alike(&mut bricks, &mut shades, 4000, &mut Vec::new()), 5);
        assert_eq!(digest(&bricks, &shades), was);
        assert!(bricks.contains(&brick(CUBE, [0, 0, 0], [5, 2, 1])) && bricks.contains(&brick(ramp, [0, 0, 5], [4, 1, 1])), "{bricks:?}");
        // and no longer than allowed
        let mut row: Vec<CellBrick> = (0..10).map(|x| brick(CUBE, [x, 0, 0], [1; 3])).collect();
        join_alike(&mut row, &mut Vec::<u8>::new(), 4, &mut Vec::new());
        // (as many cut from each end: `split_run`)
        assert_eq!(row.iter().map(|b| b.ext[0]).collect::<Vec<_>>(), [4, 2, 4]);
    }

    /// A run longer than the longest brick is cut alike from both ends, so
    /// a row and its mirror image are the same bricks mirrored: 4,500 cells
    /// in two of 2,250, 4,503 in threes about the middle one, 9,001 and
    /// 12,345 in pieces of 4,000 from each end and the rest between, cut
    /// again the same way (a brick more than from one end: 12,345 is four
    /// from one end, and five cut alike, as its middle 4,345 is odd).
    #[test]
    fn a_run_longer_than_the_longest_brick_is_cut_alike_from_both_ends() {
        let mirrored = |row: &[CellBrick]| row.iter().map(|b| brick(b.mask, [-b.min[0] - b.ext[0], b.min[1], b.min[2]], b.ext)).collect::<Vec<_>>();
        let sorted = |mut row: Vec<CellBrick>| { row.sort_by_key(|b| b.min); row };
        for (pieces, each, want) in [(4500, 1, vec![2250, 2250]), (1501, 3, vec![2250, 3, 2250]), (9001, 1, vec![4000, 1001, 4000]), (12345, 1, vec![4000, 2172, 1, 2172, 4000]), (3000, 1, vec![3000])] {
            for start in [0, 7] {
                let row: Vec<CellBrick> = (0..pieces).map(|n| brick(CUBE, [start + n * each, 0, 0], [each, 1, 1])).collect();
                let was = digest(&row, &[]);
                let (mut joined, mut flipped) = (row.clone(), mirrored(&row));
                join_alike(&mut joined, &mut Vec::<u8>::new(), 4000, &mut Vec::new());
                join_alike(&mut flipped, &mut Vec::<u8>::new(), 4000, &mut Vec::new());
                assert_eq!(digest(&joined, &[]), was);
                let lengths: Vec<i32> = sorted(joined.clone()).iter().map(|b| b.ext[0]).collect();
                assert!(lengths == want || lengths.iter().rev().eq(want.iter()), "{pieces} of {each}: {lengths:?}");
                assert_eq!(sorted(mirrored(&flipped)), sorted(joined), "{pieces} of {each}: not the mirror image");
            }
        }
        // ramps in a run along their prism axis too, and their mirror image
        let ramp = all_masks().into_iter().find(|&m| shape_info(m).is_some_and(|s| s.kind == Kind::Ramp && s.axis == 0)).unwrap();
        let row: Vec<CellBrick> = (0..4500).map(|n| brick(ramp, [n, 0, 0], [1, 2, 3])).collect();
        let (mut joined, mut flipped) = (row.clone(), mirrored(&row));
        join_alike(&mut joined, &mut Vec::<u8>::new(), 4000, &mut Vec::new());
        join_alike(&mut flipped, &mut Vec::<u8>::new(), 4000, &mut Vec::new());
        assert_eq!(sorted(joined.clone()).iter().map(|b| b.ext[0]).collect::<Vec<_>>(), [2250, 2250]);
        assert_eq!(digest(&mirrored(&flipped), &[]), digest(&joined, &[]));
    }

    /// The first version of [`join_runs`] (9171496), which sorted indices
    /// and looked each brick's key up at every comparison: kept to show the
    /// faster one gives the same bricks.
    fn first_version(bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>, longest: i32) -> usize {
        let before = bricks.len();
        let coloured = !shades.is_empty();
        debug_assert!(!coloured || shades.len() == bricks.len(), "a colour number for every brick or none");
        // A ramp's prism axis, or every axis for a box; none for a brick of
        // any other shape or a curved one, which no pass joins.
        let along = |b: &CellBrick, axis: usize| -> bool {
            if !b.special.is_none() {
                return false;
            }
            b.mask == CUBE || shape_info(b.mask).is_some_and(|s| s.kind == Kind::Ramp && s.axis as usize == axis)
        };
        for _ in 0..2 {
            let mut changed = false;
            for axis in 0..3 {
                let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
                let mut order: Vec<usize> = (0..bricks.len()).filter(|&i| along(&bricks[i], axis)).collect();
                if order.len() < 2 {
                    continue;
                }
                let shade = |i: usize| if coloured { shades[i] } else { 0 };
                let key = |i: usize| {
                    let b = &bricks[i];
                    (b.mask, shade(i), b.min[u], b.min[v], b.ext[u], b.ext[v], b.min[axis])
                };
                order.sort_unstable_by_key(|&i| key(i));
                // (taken before any brick is lengthened: what must match does not change as a run is joined)
                let keys: Vec<_> = order.iter().map(|&i| key(i)).collect();
                let mut gone = vec![false; bricks.len()];
                // (cut as `join_runs` cuts a run longer than `longest`, `split_run`)
                let mut runs = Vec::new();
                let mut at = 0;
                while at < order.len() {
                    let mut end = at + 1;
                    while end < order.len() {
                        let (last, next) = (order[end - 1], order[end]);
                        let (a, b) = (keys[end - 1], keys[end]);
                        let touching = bricks[last].min[axis] + bricks[last].ext[axis] == bricks[next].min[axis];
                        if (a.0, a.1, a.2, a.3, a.4, a.5) != (b.0, b.1, b.2, b.3, b.4, b.5) || !touching {
                            break;
                        }
                        end += 1;
                    }
                    let mut pieces = Vec::new();
                    split_run(&order[at..end].iter().map(|&i| bricks[i].ext[axis]).collect::<Vec<_>>(), longest, &mut pieces);
                    runs.extend(pieces.into_iter().map(|(lo, hi)| (at + lo, at + hi)));
                    at = end;
                }
                for (at, end) in runs {
                    let first = order[at];
                    let length: i32 = order[at..end].iter().map(|&i| bricks[i].ext[axis]).sum();
                    if end - at > 1 {
                        // The run becomes the one of its bricks laid first, and
                        // not the lowest: a form flipped is its bricks mirrored
                        // one by one in the same order (`spec::build_at`), so it
                        // then keeps the same bricks in the same order as the
                        // form unflipped, colour numbers and all. Kept as the
                        // lowest, a flipped piece of furniture had its colour
                        // numbers in another order.
                        let keep = order[at..end].iter().copied().min().unwrap_or(first);
                        for &i in &order[at..end] {
                            gone[i] = i != keep;
                        }
                        (bricks[keep].min[axis], bricks[keep].ext[axis]) = (bricks[first].min[axis], length);
                        changed = true;
                    }
                }
                if gone.iter().any(|g| *g) {
                    let mut k = 0;
                    bricks.retain(|_| {
                        k += 1;
                        !gone[k - 1]
                    });
                    if coloured {
                        let mut k = 0;
                        shades.retain(|_| {
                            k += 1;
                            !gone[k - 1]
                        });
                    }
                }
            }
            if !changed {
                break;
            }
        }
        before - bricks.len()
    }

    /// The same bricks as the first version, in the same order, colour
    /// numbers and all: on bricks laid at random in a small block, boxes of
    /// a few sizes, ramps every way round, tetrahedra and curved bricks, in
    /// two colours, joined up to several longest lengths.
    #[test]
    fn the_same_bricks_as_the_first_version() {
        let masks = all_masks();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |n: u64| {
            // (xorshift: any spread of numbers will do)
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let mut joined = 0;
        for round in 0..400 {
            let side = 4 + next(9) as i32;
            let mut filled = vec![false; (side * side * side) as usize];
            let at = |p: [i32; 3]| (p[0] * side * side + p[1] * side + p[2]) as usize;
            let (mut bricks, mut shades) = (Vec::new(), Vec::new());
            for x in 0..side {
                for y in 0..side {
                    for z in 0..side {
                        if filled[at([x, y, z])] || next(5) == 0 {
                            continue;
                        }
                        // mostly boxes, which join most; a box a few cells long where it fits
                        let mask = if next(3) > 0 { CUBE } else { masks[next(masks.len() as u64) as usize] };
                        let mut ext = [1, 1, 1];
                        if mask == CUBE && next(3) == 0 {
                            let k = next(3) as usize;
                            let mut p = [x, y, z];
                            for _ in 0..next(3) {
                                p[k] += 1;
                                if p[k] >= side || filled[at(p)] {
                                    break;
                                }
                                ext[k] += 1;
                            }
                        }
                        for dx in 0..ext[0] {
                            for dy in 0..ext[1] {
                                for dz in 0..ext[2] {
                                    filled[at([x + dx, y + dy, z + dz])] = true;
                                }
                            }
                        }
                        let special = if next(40) == 0 { Special::new(crate::special::Piece::Round, 0) } else { Special::NONE };
                        bricks.push(CellBrick { mask, special, min: [x - 3, y - 3, z - 3], ext });
                        shades.push(next(2) as u8);
                    }
                }
            }
            let longest = [2, 3, 5, 4000][round % 4];
            let mut plain = bricks.clone();
            let (mut a, mut a_shades, mut b, mut b_shades) = (bricks.clone(), shades.clone(), bricks, shades);
            let fewer = join_runs(&mut a, &mut a_shades, longest, None, None);
            assert_eq!(fewer, first_version(&mut b, &mut b_shades, longest));
            assert!(a == b && a_shades == b_shades, "round {round}: other bricks");
            // and with no colour numbers
            let mut first = plain.clone();
            join_runs(&mut plain, &mut Vec::<u8>::new(), longest, None, None);
            first_version(&mut first, &mut Vec::<u8>::new(), longest);
            assert!(plain == first, "round {round}, uncoloured: other bricks");
            joined += fewer;
        }
        assert!(joined > 10_000, "only {joined} joined: the test lays too few alike bricks");
    }
    /// A ramp of `n` steps of `p` by `q` cells across (along `u`, then
    /// `v`) and `long` along its prism axis, from `at`: laid as `n` ramps
    /// of `p` by `q` end to end along its slope, and boxes of `p` by `q`
    /// filling the rest of it (each step's cells that are whole). The ramps
    /// first, from the lower end, then the boxes.
    fn stairs(mask: u8, at: [i32; 3], n: i32, p: i32, q: i32, long: i32) -> Vec<CellBrick> {
        let axis = shape_info(mask).unwrap().axis as usize;
        let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
        let mut size = [0; 3];
        (size[u], size[v], size[axis]) = (p, q, long);
        let step = brick(mask, at, size);
        let (_, from, to) = slope(&step).unwrap();
        let (du, dv) = ((to[0] - from[0]).signum(), (to[1] - from[1]).signum());
        let mut whole = step;
        (whole.ext[u], whole.ext[v]) = (n * p, n * q);
        (whole.min[u], whole.min[v]) = (at[u] - if du < 0 { (n - 1) * p } else { 0 }, at[v] - if dv < 0 { (n - 1) * q } else { 0 });
        let mut out: Vec<CellBrick> = (0..n)
            .map(|t| {
                let mut b = step;
                (b.min[u], b.min[v]) = (at[u] + du * t * p, at[v] + dv * t * q);
                b
            })
            .collect();
        let full: std::collections::HashSet<[i32; 3]> = crate::occupied::cells(&[whole], &[]).into_iter().filter(|c| c.2 == crate::occupied::Part::Whole).map(|c| c.0).collect();
        for s in 0..n {
            for t in 0..n {
                let mut b = brick(CUBE, whole.min, size);
                (b.min[u], b.min[v]) = (whole.min[u] + s * p, whole.min[v] + t * q);
                if b.cells().all(|c| full.contains(&c)) {
                    out.push(b);
                }
            }
        }
        assert_eq!(digest(&out, &[]), digest(&[whole], &[]), "the stairs are not the ramp");
        out
    }

    fn ramps() -> Vec<u8> {
        all_masks().into_iter().filter(|m| shape_info(*m).is_some_and(|s| s.kind == Kind::Ramp)).collect()
    }

    /// Two ramps that run on, and the box under the upper one, are one
    /// ramp, of every mask; a slope of eight is one, of ramps of any one
    /// slope; and nothing else joins: not with the box of another colour,
    /// cut in two by the ramp (it reaches out on both sides), or not
    /// there at all.
    #[test]
    fn ramps_that_run_on_are_one_ramp() {
        for mask in ramps() {
            let mut two = stairs(mask, [0, 0, 0], 2, 1, 1, 3);
            assert_eq!(two.len(), 3);
            let was = digest(&two, &[]);
            assert_eq!(join_all(&mut two, &mut Vec::<u8>::new(), 4000), 2, "{mask:#x}");
            assert_eq!(digest(&two, &[]), was);
            assert_eq!((two[0].mask, two[0].ext.iter().product::<i32>()), (mask, 12));
            for (p, q) in [(1, 1), (2, 1), (1, 3), (2, 5)] {
                let mut eight = stairs(mask, [5, -3, 7], 8, p, q, 4);
                let was = digest(&eight, &[]);
                let mut seams = Vec::new();
                super::join_all(&mut eight, &mut Vec::<u8>::new(), 4000, &mut seams);
                assert_eq!(digest(&eight, &[]), was);
                assert_eq!(eight.len(), 1, "{mask:#x}, {p} by {q}: {eight:?}");
                // seams where the eight met, and cut there the eight ramps again, and the same solid
                let at: Vec<i32> = seams.iter().map(|s| s.1).collect();
                assert!(seams.iter().all(|s| s.0 == 0) && at.len() == 7, "{mask:#x}, {p} by {q}: {seams:?}");
                let cut = split_ramp(&eight[0], &at).unwrap();
                assert_eq!(digest(&cut, &[]), was);
                assert_eq!(cut.iter().filter(|b| b.mask == mask && b.ext == eight[0].ext.map(|e| if e == 4 { 4 } else { e / 8 })).count(), 8, "{mask:#x}, {p} by {q}: {cut:?}");
            }
            // and no longer than allowed
            let mut eight = stairs(mask, [0, 0, 0], 8, 1, 1, 1);
            join_all(&mut eight, &mut Vec::<u8>::new(), 4);
            assert!(eight.iter().all(|b| b.ext.iter().all(|e| *e <= 4)) && eight.len() > 1);
        }
        let mask = ramps()[0];
        let axis = shape_info(mask).unwrap().axis as usize;
        let two = stairs(mask, [0, 0, 0], 2, 1, 1, 3);
        // another colour
        let (mut bricks, mut shades) = (two.clone(), vec![1, 1, 2]);
        assert_eq!(join_all(&mut bricks, &mut shades, 4000), 0);
        // the box out on both sides along the prism axis
        let mut bricks = two.clone();
        (bricks[2].min[axis], bricks[2].ext[axis]) = (-1, 5);
        assert_eq!(join_all(&mut bricks, &mut Vec::<u8>::new(), 4000), 0);
        // out on one side: cut short, and the ramps joined
        let mut bricks = two.clone();
        bricks[2].ext[axis] = 5;
        let was = digest(&bricks, &[]);
        assert_eq!(join_all(&mut bricks, &mut Vec::<u8>::new(), 4000), 1);
        assert_eq!(digest(&bricks, &[]), was);
        // no box
        let mut bricks = two[..2].to_vec();
        assert_eq!(join_all(&mut bricks, &mut Vec::<u8>::new(), 4000), 0);
        // a brick on the other side of the slope, in the one ramp's box but not its solid
        let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
        let mut beyond = brick(CUBE, [0; 3], [1; 3]);
        (beyond.min[u], beyond.min[v]) = (two[1].min[u], two[0].min[v]);
        let mut bricks = two.clone();
        bricks.push(beyond);
        assert_eq!(join_all(&mut bricks, &mut Vec::<u8>::new(), 4000), 0);
    }

    /// Slopes of ramps laid at random, every way round, cut at random into
    /// boxes, colours and lengths, with bricks laid at random beside them:
    /// the solid is the same after the join, no two bricks share a cell,
    /// and the same bricks mirrored along any axis are joined into the same
    /// bricks mirrored, in the same order (`spec::build_at` flips a form
    /// before the join, and a form that is its own mirror image is to be
    /// fitted so: an arch's two feet alike).
    #[test]
    fn ramps_that_run_on_keep_the_solid_and_its_mirror_image() {
        let masks = ramps();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = |n: u64| {
            // (xorshift: any spread of numbers will do)
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let mirror = |bricks: &[CellBrick], axis: usize| -> Vec<CellBrick> {
            let mut out = bricks.to_vec();
            for b in &mut out {
                b.min[axis] = 1 - b.min[axis] - b.ext[axis];
                b.mask = crate::shapes::mirror_mask(b.mask, axis);
            }
            out
        };
        let shared = |bricks: &[CellBrick]| {
            let mut seen = std::collections::HashSet::new();
            !bricks.iter().flat_map(|b| b.cells()).all(|c| seen.insert(c))
        };
        let mut fewer = 0;
        for round in 0..300 {
            let (mut bricks, mut shades) = (Vec::new(), Vec::new());
            for k in 0..1 + next(6) as i32 {
                let mask = masks[next(masks.len() as u64) as usize];
                let (n, p, q, long) = (1 + next(9) as i32, 1 + next(3) as i32, 1 + next(3) as i32, 1 + next(5) as i32);
                let mut laid = stairs(mask, [k * 40, 0, 0], n, p, q, long);
                let axis = shape_info(mask).unwrap().axis as usize;
                // some boxes left out, and some cut in two along the prism axis
                laid.retain(|b| b.mask != CUBE || next(12) != 0);
                let mut cut = Vec::new();
                for b in &mut laid {
                    if b.mask == CUBE && b.ext[axis] > 1 && next(3) == 0 {
                        let at = 1 + next(b.ext[axis] as u64 - 1) as i32;
                        let mut rest = *b;
                        (rest.min[axis], rest.ext[axis]) = (b.min[axis] + at, b.ext[axis] - at);
                        b.ext[axis] = at;
                        cut.push(rest);
                    }
                }
                laid.extend(cut);
                // laid in any order
                for i in (1..laid.len()).rev() {
                    laid.swap(i, next(i as u64 + 1) as usize);
                }
                // and bricks of one cell here and there round them, where there is room
                let (lo, hi) = crate::shapes::bounds(&laid).unwrap();
                for _ in 0..next(6) {
                    let at: [i32; 3] = [0, 1, 2].map(|q| lo[q] - 1 + next((hi[q] - lo[q] + 2) as u64) as i32);
                    if !laid.iter().chain(&bricks).any(|b| (0..3).all(|q| b.min[q] <= at[q] && at[q] < b.min[q] + b.ext[q])) {
                        laid.push(brick(if next(2) == 0 { CUBE } else { masks[next(masks.len() as u64) as usize] }, at, [1; 3]));
                    }
                }
                let colour = next(2) as u8;
                for _ in 0..laid.len() {
                    shades.push(if next(10) == 0 { 1 - colour } else { colour });
                }
                bricks.extend(laid);
            }
            assert!(!shared(&bricks));
            let was = digest(&bricks, &shades);
            let (mut joined, mut joined_shades, mut seams) = (bricks.clone(), shades.clone(), Vec::new());
            fewer += super::join_all(&mut joined, &mut joined_shades, 4000, &mut seams);
            assert_eq!(digest(&joined, &joined_shades), was, "round {round}: the solid changed");
            assert!(!shared(&joined), "round {round}: two bricks share a cell");
            // each joined ramp cut again where its ramps met: the same solid, and no cell shared
            assert!(seams.windows(2).all(|w| w[0] < w[1]), "round {round}: seams out of order");
            let (mut cut, mut cut_shades) = (Vec::new(), Vec::new());
            for (i, b) in joined.iter().enumerate() {
                let at: Vec<i32> = seams.iter().filter(|s| s.0 as usize == i).map(|s| s.1).collect();
                let pieces = if at.is_empty() { vec![*b] } else { split_ramp(b, &at).unwrap_or_else(|| panic!("round {round}: seams {at:?} not on {b:?}")) };
                cut_shades.extend(pieces.iter().map(|_| joined_shades[i]));
                cut.extend(pieces);
            }
            assert_eq!(digest(&cut, &cut_shades), was, "round {round}: cut at its seams, the solid changed");
            assert!(!shared(&cut), "round {round}: cut at its seams, two bricks share a cell");
            for axis in 0..3 {
                let (mut flipped, mut flipped_shades) = (mirror(&bricks, axis), shades.clone());
                join_all(&mut flipped, &mut flipped_shades, 4000);
                assert!(mirror(&flipped, axis) == joined && flipped_shades == joined_shades, "round {round}, flipped along {axis}: other bricks");
            }
        }
        assert!(fewer > 1000, "only {fewer} fewer: the test joins too little");
    }
}
