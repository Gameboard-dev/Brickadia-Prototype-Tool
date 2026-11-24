//! The shapes of Randomize's water (the user, 2026-11-24, on terrain95's
//! pictures): "a river directly next to a pond should connect or merge
//! with it, but there is a thin slice of land dividing them", and "the
//! river and pond shapes are still unnatural circles or straight lines";
//! and from the same pictures, a hill pond that was a thin strip of water.

use super::*;

/// One landscape's water, measured on the ground its touches make: its
/// pieces (cells of water joined side to side or corner to corner), the
/// dry cells with two pieces within three cells of them (a strip of land
/// between two waters), and of each piece with no stream in it and no water
/// falling into it (a pond, and not the river, whose fall goes over the
/// edge):
/// how many cells, how far its shore strays from the circle about its
/// middle (how much further its furthest shore cell is from the middle than
/// its nearest, over the mean: a circle's, in whole plates, a tenth or two), and how far in its deepest
/// cell is from its shore over a circle's radius of its area (a strip's is
/// small).
struct Measured {
    strips: Vec<String>,
    ponds: Vec<(usize, f64, f64)>,
}

fn measured(ground: &Ground) -> Measured {
    let (lo, hi) = ground.cells();
    let (w, h) = ((hi[0] - lo[0]) as usize, (hi[1] - lo[1]) as usize);
    let place = |c: usize| ground.at(lo[0] + (c % w) as i32, lo[1] + (c / w) as i32);
    let wet: Vec<bool> = (0..w * h).map(|c| place(c).is_some_and(|p| p.covered && p.water.is_some())).collect();
    let near = |c: usize, r: i64| {
        let (i, j) = ((c % w) as i64, (c / w) as i64);
        (-r..=r).flat_map(move |b| (-r..=r).map(move |a| (i + a, j + b))).filter(move |(a, b)| *a >= 0 && *b >= 0 && *a < w as i64 && *b < h as i64).map(move |(a, b)| b as usize * w + a as usize)
    };
    let mut piece = vec![u32::MAX; w * h];
    let mut pieces: Vec<Vec<usize>> = Vec::new();
    for start in 0..w * h {
        if !wet[start] || piece[start] != u32::MAX {
            continue;
        }
        let n = pieces.len() as u32;
        piece[start] = n;
        let (mut cells, mut front) = (Vec::new(), vec![start]);
        while let Some(c) = front.pop() {
            cells.push(c);
            for m in near(c, 1) {
                if wet[m] && piece[m] == u32::MAX {
                    piece[m] = n;
                    front.push(m);
                }
            }
        }
        pieces.push(cells);
    }
    // (Pieces of a few cells, the spray and pools at a fall's foot, are not waters a strip could part; nor are two waters at levels more
    // than a cell apart, which ground between them parts as a fall's lip or a bank does: the upper pond on its table over the fall's
    // pool, the river over the pool at the foot of its fall down the bank.)
    let real = |n: u32| pieces[n as usize].len() > 6;
    let level = |n: u32| place(pieces[n as usize][0]).and_then(|p| p.water).unwrap_or(0);
    let strips = (0..w * h)
        .filter(|c| !wet[*c] && place(*c).is_some_and(|p| p.covered))
        .filter(|c| {
            let mut seen = near(*c, 3).filter(|m| wet[*m] && real(piece[*m])).map(|m| piece[m]);
            seen.next().is_some_and(|first| near(*c, 3).any(|m| wet[m] && real(piece[m]) && piece[m] != first && (level(piece[m]) - level(first)).abs() <= 1))
        })
        .map(|c| {
            // (where, and the two waters: how many cells each and the level of each)
            let mut two: Vec<u32> = near(c, 3).filter(|m| wet[*m] && real(piece[*m])).map(|m| piece[m]).collect();
            two.sort_unstable();
            two.dedup();
            let of = |n: u32| (pieces[n as usize].len(), place(pieces[n as usize][0]).and_then(|p| p.water).unwrap_or(0));
            format!("{}, {} between {:?} and {:?}", lo[0] + (c % w) as i32, lo[1] + (c / w) as i32, of(two[0]), of(two[1]))
        })
        .collect();
    let mut ponds = Vec::new();
    for cells in pieces.iter().filter(|cells| cells.len() >= 150 && cells.iter().all(|c| place(*c).is_some_and(|p| !p.stream && p.falls_from.is_none()))) {
        let middle = cells.iter().fold(DVec2::ZERO, |s, c| s + DVec2::new((c % w) as f64, (c / w) as f64)) / cells.len() as f64;
        let shore: Vec<f64> = cells.iter().filter(|c| near(**c, 1).any(|m| !wet[m])).map(|c| DVec2::new((c % w) as f64, (c / w) as f64).distance(middle)).collect();
        let mean = shore.iter().sum::<f64>() / shore.len() as f64;
        let spread = (shore.iter().copied().fold(0.0, f64::max) - shore.iter().copied().fold(f64::MAX, f64::min)) / mean;
        // (how far in, in steps of a cell to any of the eight beside it, from the shore)
        let mut far: std::collections::HashMap<usize, u32> = cells.iter().map(|c| (*c, u32::MAX)).collect();
        let mut front: Vec<usize> = cells.iter().copied().filter(|c| near(*c, 1).any(|m| !wet[m])).collect();
        front.iter().for_each(|c| { far.insert(*c, 0); });
        let mut deepest = 0;
        while !front.is_empty() {
            let mut next = Vec::new();
            for c in front {
                let d = far[&c];
                deepest = deepest.max(d);
                for m in near(c, 1) {
                    if far.get(&m).is_some_and(|f| *f == u32::MAX) {
                        far.insert(m, d + 1);
                        next.push(m);
                    }
                }
            }
            front = next;
        }
        ponds.push((cells.len(), spread, (deepest as f64 + 1.0) / (cells.len() as f64 / std::f64::consts::PI).sqrt()));
    }
    Measured { strips, ponds }
}

/// Randomize's landscapes on lawns 216 by 144 to 1000 by 800: no strip of
/// land between two waters, ponds whose shores stray from a circle, none of
/// them a strip, and a river whose bed is not one width all along.
#[test]
fn randomized_water_is_one_where_it_meets_and_its_ponds_are_not_circles_or_strips() {
    let mut failed = Vec::new();
    for (long, wide, seeds) in [(216.0, 144.0, 1..=4u64), (500.0, 400.0, 1..=3), (1000.0, 800.0, 1..=2)] {
        for seed in seeds {
            let lawn = land::settings(&plain(long, wide));
            let made = land::compose(&lawn, seed, None).unwrap();
            let ground = crate::spec::lawn_ground(&Spec { pulls: made.pulls.clone(), ..lawn.clone() }.snapped()).unwrap();
            let m = measured(&ground);
            let name = format!("{long}x{wide} seed {seed}");
            // (the river's bed: its control points, all but the sills at its end)
            let water = lawn.grass.water as f64;
            let bed: Vec<f64> = made.pulls.iter().filter(|(_, by)| crate::spec::river_point(*by).is_some() && by.z == -(water + 3.5)).map(|(_, by)| by.x).collect();
            let widths = bed.iter().copied().fold(f64::MAX, f64::min)..=bed.iter().copied().fold(0.0, f64::max);
            eprintln!("{name}: {} strip cells, ponds (cells, off a circle, depth over a circle's) {:?}, river bed {} touches {widths:?}", m.strips.len(), m.ponds.iter().map(|(n, s, d)| format!("{n} {s:.3} {d:.2}")).collect::<Vec<_>>(), bed.len());
            if !m.strips.is_empty() {
                failed.push(format!("{name}: {} cells of land between two waters, e.g. {:?}", m.strips.len(), &m.strips[..m.strips.len().min(3)]));
            }
            for (cells, spread, depth) in &m.ponds {
                if *spread < 0.18 {
                    failed.push(format!("{name}: a pond of {cells} cells as round as a circle ({spread:.3})"));
                }
                if *depth < 0.45 {
                    failed.push(format!("{name}: a pond of {cells} cells is a strip ({depth:.2})"));
                }
            }
            if bed.len() >= 6 && widths.end() / widths.start() < 1.25 {
                failed.push(format!("{name}: a river bed of one width, {widths:?}"));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// A pond's touch (`crate::spec::WARPED`) digs water whose shore is the
/// closed spline through points round its middle pushed in by noise: on a
/// level lawn, for a dozen places, its shore strays from a circle and none
/// is a strip; on the whole half as far again as the same hollow's, round.
#[test]
fn a_ponds_touch_digs_water_with_bays_and_spits() {
    let (mut spreads, mut rounds) = (Vec::new(), Vec::new());
    for k in 0..12 {
        let at = DVec3::new(-40.0 + 7.0 * k as f64, 3.0 * k as f64 - 20.0, 0.0);
        for warped in [false, true] {
            let kind = if warped { crate::spec::WARPED } else { 0.0 };
            let lawn = Spec { pulls: vec![(at + DVec3::new(0.5, 0.5, 0.5), DVec3::new(36.0, kind, -14.0))], ..plain(160.0, 140.0) };
            let ground = crate::spec::lawn_ground(&lawn.snapped()).unwrap();
            let m = measured(&ground);
            let (lo, hi) = ground.cells();
            let wet: Vec<(i32, Option<i32>, bool)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| ground.at(x, y)).filter(|p| p.covered && p.water.is_some()).map(|p| (p.top, p.water, p.stream)).take(3).collect();
            assert_eq!(m.ponds.len(), 1, "at {at}, warped {warped}: {} ponds, cells {lo:?} to {hi:?}, water such as {wet:?}", m.ponds.len());
            let (cells, spread, depth) = m.ponds[0];
            if warped {
                assert!(spread >= 0.35 && depth >= 0.45, "at {at}: a pond of {cells} cells strays {spread:.3} from a circle, depth {depth:.2}");
                spreads.push(spread);
            } else {
                rounds.push(spread);
            }
        }
    }
    // (the round ones stray a little too: the ground is plates, whole blocks five cells across)
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    eprintln!("ponds' shores off a circle: {spreads:.3?}, round {rounds:.3?}");
    assert!(mean(&spreads) > 1.5 * mean(&rounds), "bent {:.3} against round {:.3}", mean(&spreads), mean(&rounds));
}

/// A river is kept as its control points (`crate::spec::RIVER`) and laid
/// along the spline through them: moving one point bends it there, the
/// water following, and leaves its ends where they were.
#[test]
fn moving_a_rivers_point_bends_it() {
    let lawn = land::settings(&plain(216.0, 144.0));
    // (the first seed whose river has three points or more on its bed: the main river's, the first run of them, and not a channel's to a mere; and not the sill at its end, off the lawn)
    let (made, points) = (1..=8).map(|seed| { let made = land::compose(&lawn, seed, None).unwrap(); let first = made.pulls.iter().position(|(_, by)| crate::spec::river_point(*by) == Some(true)).unwrap_or(made.pulls.len()); let points: Vec<usize> = (first + 1..made.pulls.len()).take_while(|i| crate::spec::river_point(made.pulls[*i].1) == Some(false)).filter(|i| made.pulls[*i].1.z == -(lawn.grass.water as f64 + 3.5)).collect(); (made, points) }).find(|(_, points)| points.len() >= 2).unwrap();
    assert!(points.len() * 3 < made.pulls.len() * 2, "{} river points of {} touches", points.len(), made.pulls.len());
    let wet = |pulls: &[(DVec3, DVec3)]| {
        let ground = crate::spec::lawn_ground(&Spec { pulls: pulls.to_vec(), ..lawn.clone() }.snapped()).unwrap();
        let (lo, hi) = ground.cells();
        (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| ground.at(x, y).is_some_and(|p| p.covered && p.water.is_some())).collect::<std::collections::HashSet<_>>()
    };
    let before = wet(&made.pulls);
    let mut moved = made.pulls.clone();
    let middle = points[(points.len() - 1) / 2];
    moved[middle].0 += DVec3::new(0.0, 12.0, 0.0);
    let after = wet(&moved);
    let (gone, new) = (before.difference(&after).count(), after.difference(&before).count());
    assert!(gone + new > 100 && new > 20, "moving a river's middle point 12 cells moved {gone} cells of water out and {new} in");
    // (and the water by the river's first point is where it was)
    let first = made.pulls[..points[0]].iter().rev().find(|(_, by)| crate::spec::river_point(*by) == Some(true)).unwrap().0;
    let near = |set: &std::collections::HashSet<(i32, i32)>| set.iter().filter(|(x, y)| (*x as f64 - first.x).hypot(*y as f64 - first.y) < 4.0).count();
    assert_eq!(near(&before), near(&after));
}
