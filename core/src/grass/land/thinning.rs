//! Which of a group's plants a landscape keeps where a bound holds it
//! (see [`super::planted`]): evenly over the lawn, not in the order they
//! were found. Moved out of `land.rs` by concern.

use super::Planted;

/// The order a group held by a bound keeps its plants in, the first kept
/// first: one from each square of [`THINNING`] cells that has any, then a
/// second from each, and so on, each square's by the plants' own seeds,
/// which have nothing to do with where they stand. So every part of the
/// lawn keeps its share of what was found there. (Kept in the order
/// found, as they were, a large lawn held by its bricks kept the trees of
/// the groves begun first, and the bushes, flowers and fungi found round
/// them, and left the rest bare: the user, 2026-11-22, "it didn't spread
/// the plants which were placed down across the entire area of the land".
/// Kept by seed alone, a share of every part on average, but a square of
/// a few plants lost all of them as often as not.)
pub(super) fn thinning(group: &[Planted]) -> Vec<usize> {
    let square = |n: usize| (group[n].cell[0].div_euclid(THINNING), group[n].cell[1].div_euclid(THINNING));
    let mut by_square: Vec<usize> = (0..group.len()).collect();
    by_square.sort_by_key(|&n| (square(n), group[n].seed, n));
    // (how many of its square come before it)
    let mut rank = vec![0usize; group.len()];
    for k in 1..by_square.len() {
        if square(by_square[k]) == square(by_square[k - 1]) {
            rank[by_square[k]] = rank[by_square[k - 1]] + 1;
        }
    }
    let mut order: Vec<usize> = (0..group.len()).collect();
    order.sort_by_key(|&n| (rank[n], group[n].seed, n));
    order
}

/// The side of the squares [`thinning`] keeps plants evenly over, in
/// cells: about the crowns of two large trees across.
const THINNING: i32 = 64;

/// Which of a group's plants are among the first `n` of [`thinning`]'s
/// order, in the order they were found.
pub(super) fn keeping(group: &[Planted], n: usize) -> Vec<bool> {
    let mut keep = vec![n >= group.len(); group.len()];
    for k in thinning(group).into_iter().take(n) {
        keep[k] = true;
    }
    keep
}
