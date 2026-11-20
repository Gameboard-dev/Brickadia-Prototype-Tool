use super::*;

#[test]
fn a_triangle_measures_the_same_by_rows_as_by_cells() {
    // a solid with no pattern to it, and every triangle that fits in it
    let (w, h) = (9, 7);
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let solid: Vec<u64> = (0..w * h)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        })
        .collect();
    let rows = row_counts(&solid, w, h).unwrap();
    let mut tried = 0;
    for corner in 0..4u8 {
        for (x, y, pw, ph) in (0..w as i32).flat_map(|x| (0..h as i32).flat_map(move |y| (1..=5).flat_map(move |pw| (1..=5).map(move |ph| (x, y, pw, ph))))) {
            if x + pw > w as i32 || y + ph > h as i32 {
                continue;
            }
            let piece = Piece { mask: 15 & !(1 << (corner ^ 3)), x, y, w: pw, h: ph };
            assert_eq!(triangle_error_by_rows(&piece, corner, &rows, w), triangle_error(&piece, corner, &solid, w), "{piece:?}");
            tried += 1;
        }
    }
    assert!(tried > 2000);
}

use std::f64::consts::PI;

fn no_overlap(pieces: &[Piece]) {
    let mut seen = HashSet::new();
    for p in pieces {
        assert!(p.w >= 1 && p.h >= 1);
        for y in p.y..p.y + p.h {
            for x in p.x..p.x + p.w {
                assert!(seen.insert((x, y)), "cell {x},{y} is covered twice");
            }
        }
    }
}

/// The disagreement measured independently of the fitter, on a finer grid.
fn measured_error(
    g: &impl Fn(f64, f64) -> f64,
    pieces: &[Piece],
    min: [i32; 2],
    max: [i32; 2],
) -> f64 {
    let n = 16;
    let mut wrong = 0u64;
    for sy in 0..(max[1] - min[1]) * n {
        for sx in 0..(max[0] - min[0]) * n {
            let (x, y) = (
                min[0] as f64 + (sx as f64 + 0.5) / n as f64,
                min[1] as f64 + (sy as f64 + 0.5) / n as f64,
            );
            let in_piece = pieces.iter().any(|p| {
                let (u, v) = ((x - p.x as f64) / p.w as f64, (y - p.y as f64) / p.h as f64);
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    return false;
                }
                if p.mask == 15 {
                    return true;
                }
                let missing = (!p.mask & 15).trailing_zeros();
                let a = if missing & 1 != 0 { 1.0 - u } else { u };
                let b = if missing & 2 != 0 { 1.0 - v } else { v };
                a + b > 1.0
            });
            wrong += (in_piece != (g(x, y) < 0.0)) as u64;
        }
    }
    wrong as f64 / (n * n) as f64
}

#[test]
fn a_lattice_rectangle_is_one_exact_piece() {
    let g = |x: f64, y: f64| ((x - 5.0).abs() - 4.0).max((y - 2.0).abs() - 1.0);
    let fit = fit_planar(&g, [-2, -2], [12, 6], &Opts::default());
    assert_eq!(
        fit.pieces,
        vec![Piece {
            mask: 15,
            x: 1,
            y: 1,
            w: 8,
            h: 2
        }]
    );
    assert_eq!(fit.error, 0.0);
    assert_eq!(fit.solid, 16.0);
}

#[test]
fn a_lattice_triangle_is_one_stretched_wedge() {
    // under the line from (0, 0) to (6, 2), right of x = 0... a right
    // triangle with its right angle at (6, 0)
    let g = |x: f64, y: f64| ((y * 6.0 - x * 2.0) / 40f64.sqrt()).max(-y).max(x - 6.0);
    let fit = fit_planar(&g, [-2, -2], [9, 5], &Opts::default());
    // filled corner is +x -y, so the missing one is -x +y: bit 2
    assert_eq!(
        fit.pieces,
        vec![Piece {
            mask: 0b1011,
            x: 0,
            y: 0,
            w: 6,
            h: 2
        }]
    );
    assert_eq!(fit.error, 0.0);
}

#[test]
fn a_45_degree_edge_merges_into_one_wedge() {
    let g = |x: f64, y: f64| ((x + y - 7.0) / 2f64.sqrt()).max(-x).max(-y);
    let fit = fit_planar(&g, [-2, -2], [10, 10], &Opts::default());
    assert_eq!(
        fit.pieces,
        vec![Piece {
            mask: 0b0111,
            x: 0,
            y: 0,
            w: 7,
            h: 7
        }]
    );
}

fn ring(x: f64, y: f64) -> f64 {
    let d = x.hypot(y);
    (d - 20.0).max(17.0 - d)
}

#[test]
fn a_ring_is_symmetric_and_the_right_area() {
    let fit = fit_planar(&ring, [-23, -23], [23, 23], &Opts::default());
    no_overlap(&fit.pieces);

    let exact = PI * (20.0 * 20.0 - 17.0 * 17.0);
    assert!(
        (fit.solid / exact - 1.0).abs() < 0.005,
        "sampled solid {} vs {exact}",
        fit.solid
    );
    let area: f64 = fit.pieces.iter().map(Piece::area).sum();
    assert!((area / exact - 1.0).abs() < 0.02, "area {area} vs {exact}");

    // stretched wedges, not just unit ones
    let long = fit
        .pieces
        .iter()
        .filter(|p| p.mask != 15 && p.w.max(p.h) >= 3)
        .count();
    assert!(long >= 8, "only {long} long wedges");

    // every triangle has its mirror image in x and in y. Rectangles are
    // merged in scan order and need not pair up, but the cells they cover must.
    let set: HashSet<(u8, i32, i32, i32, i32)> = fit
        .pieces
        .iter()
        .map(|p| (p.mask, p.x, p.y, p.w, p.h))
        .collect();
    let flip_x = |m: u8| (m & 0b0101) << 1 | (m & 0b1010) >> 1;
    let flip_y = |m: u8| (m & 0b0011) << 2 | (m & 0b1100) >> 2;
    let mut covered = HashSet::new();
    for p in &fit.pieces {
        if p.mask == 15 {
            covered
                .extend((p.y..p.y + p.h).flat_map(|y| (p.x..p.x + p.w).map(move |x| (x, y))));
            continue;
        }
        assert!(
            set.contains(&(flip_x(p.mask), -p.x - p.w, p.y, p.w, p.h)),
            "no x mirror of {p:?}"
        );
        assert!(
            set.contains(&(flip_y(p.mask), p.x, -p.y - p.h, p.w, p.h)),
            "no y mirror of {p:?}"
        );
    }
    for &(x, y) in &covered {
        assert!(
            covered.contains(&(-x - 1, y)) && covered.contains(&(x, -y - 1)),
            "cell {x},{y} has no mirror"
        );
    }
}

#[test]
fn the_reported_error_is_the_real_disagreement() {
    let fit = fit_planar(&ring, [-23, -23], [23, 23], &Opts::default());
    let real = measured_error(&ring, &fit.pieces, [-23, -23], [23, 23]);
    assert!(
        (fit.error - real).abs() < 0.05 * real + 0.5,
        "reported {} vs measured {real}",
        fit.error
    );
}

#[test]
fn a_brick_cost_trades_fit_for_fewer_bricks() {
    let fit = |brick_cost: f64| {
        fit_planar(
            &ring,
            [-23, -23],
            [23, 23],
            &Opts {
                brick_cost,
                ..Opts::default()
            },
        )
    };
    let (close, balanced, sparse) = (fit(0.0), fit(0.25), fit(2.0));
    no_overlap(&balanced.pieces);
    assert!(
        balanced.pieces.len() < close.pieces.len(),
        "{} vs {}",
        balanced.pieces.len(),
        close.pieces.len()
    );
    assert!(sparse.pieces.len() < balanced.pieces.len());
    assert!(close.error <= balanced.error && balanced.error <= sparse.error);
    // the price is honoured: each brick saved cost at most its price in fit
    let saved = (close.pieces.len() - balanced.pieces.len()) as f64;
    assert!(
        balanced.error - close.error <= 0.25 * saved + 1e-9,
        "{} more error for {saved} fewer bricks",
        balanced.error - close.error
    );
    // the reported error is still the real one, not error plus costs
    let real = measured_error(&ring, &balanced.pieces, [-23, -23], [23, 23]);
    assert!(
        (balanced.error - real).abs() < 0.05 * real + 0.5,
        "reported {} vs measured {real}",
        balanced.error
    );
}

#[test]
fn stretched_wedges_beat_unit_pieces_and_squares_alone() {
    let units = fit_planar(
        &ring,
        [-23, -23],
        [23, 23],
        &Opts {
            max_ext: 1,
            ..Opts::default()
        },
    );
    let squares_only = fit_planar(
        &ring,
        [-23, -23],
        [23, 23],
        &Opts {
            wedges: false,
            ..Opts::default()
        },
    );
    assert!(squares_only.pieces.iter().all(|p| p.mask == 15));
    assert!(squares_only.error > units.error);
    let full = fit_planar(&ring, [-23, -23], [23, 23], &Opts::default());
    assert!(
        full.error < units.error * 0.8,
        "stretched {} vs unit {}",
        full.error,
        units.error
    );
    // per cell of outline (inner and outer circles), well under a tenth of a cell
    let outline = 2.0 * PI * (20.0 + 17.0);
    assert!(
        full.error / outline < 0.1,
        "{} over an outline of {outline}",
        full.error
    );
    // squares alone: every cell is the better of empty and full
    let squares: f64 = {
        let n = 8;
        let mut total = 0.0;
        for cy in -23..23 {
            for cx in -23..23 {
                let mut inside = 0;
                for s in 0..n * n {
                    let (u, v) = (
                        ((s % n) as f64 + 0.5) / n as f64,
                        ((s / n) as f64 + 0.5) / n as f64,
                    );
                    inside += (ring(cx as f64 + u, cy as f64 + v) < 0.0) as u32;
                }
                total += inside.min(n * n - inside) as f64 / (n * n) as f64;
            }
        }
        total
    };
    assert!(
        units.error < squares * 0.7,
        "unit pieces {} vs squares {squares}",
        units.error
    );
}
