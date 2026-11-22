//! A floating island's hanging points: **Points** says how many, and
//! **Separation** pulls them apart (the user, 2026-11-22: "pull hanging
//! points apart so each stalactite reads on its own at high Protrusion").
//! See `underside`.

use super::*;

/// The hanging points of an island 121 cells square hung 100% of its
/// width, at `separation` (0 to 1) and `tips`, seed `seed`: the middles of
/// the places hanging seven tenths of the deepest down or more, each place
/// the cells joined side to side. Only a point hangs so far: a lump is two
/// thirds of the depth at the most, the bowl under half, and the noise on
/// them three or four cells.
fn points(separation: f64, tips: f64, seed: u32) -> Vec<DVec2> {
    const N: usize = 121;
    let far: Vec<f32> = (0..N * N).map(|c| ((c % N).min(c / N).min(N - 1 - c % N).min(N - 1 - c / N) as f32) + 0.5).collect();
    let hung = underside(&far, [N, N], DVec2::ZERO, [1.0, separation, tips], seed);
    let deep = 0.7 * N as f32;
    let mut seen = vec![false; N * N];
    let mut middles = Vec::new();
    for start in 0..N * N {
        if seen[start] || hung[start] < deep {
            continue;
        }
        let (mut todo, mut sum, mut count) = (vec![start], DVec2::ZERO, 0.0);
        seen[start] = true;
        while let Some(c) = todo.pop() {
            sum += DVec2::new((c % N) as f64, (c / N) as f64);
            count += 1.0;
            let (x, y) = ((c % N) as i32, (c / N) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if (0..N as i32).contains(&nx) && (0..N as i32).contains(&ny) {
                    let n = ny as usize * N + nx as usize;
                    if !seen[n] && hung[n] >= deep {
                        seen[n] = true;
                        todo.push(n);
                    }
                }
            }
        }
        middles.push(sum / count);
    }
    middles
}

/// The least distance between two of them.
fn closest(middles: &[DVec2]) -> f64 {
    let mut least = f64::MAX;
    for (i, a) in middles.iter().enumerate() {
        for b in &middles[i + 1..] {
            least = least.min(a.distance(*b));
        }
    }
    least
}

/// Points sets how many hang, each on its own once pulled apart; Separation
/// sets them further apart than they hang where the seed puts them; and
/// at 0 and 0 the seed says how many, one to three, as before either
/// was a choice.
#[test]
fn points_say_how_many_hang_and_separation_pulls_them_apart() {
    let (mut apart, mut together) = (0.0, 0.0);
    for seed in 1..=6u32 {
        for tips in [2.0, 4.0, 6.0] {
            let pulled = points(1.0, tips, seed);
            assert_eq!(pulled.len(), tips as usize, "seed {seed}: {tips} points asked, pulled apart, and {} hang on their own: {pulled:?}", pulled.len());
            let left = points(0.0, tips, seed);
            assert!(!left.is_empty() && left.len() <= tips as usize, "seed {seed}: {tips} points asked, {} hang", left.len());
            // (where the seed's run together, nearer than any two pulled apart)
            apart += closest(&pulled);
            together += if left.len() < 2 { 0.0 } else { closest(&left) };
        }
        let by_seed = points(0.0, 0.0, seed).len();
        assert!((1..=3).contains(&by_seed), "seed {seed}: {by_seed} points by the seed");
    }
    assert!(apart > 1.5 * together, "pulled apart, the closest two are {apart:.0} apart in all; where the seed puts them, {together:.0}");
}
