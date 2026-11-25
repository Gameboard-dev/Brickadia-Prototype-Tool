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

/// Where Randomize's river leaves its pool, in the ground as it is built,
/// plates and all: on lawns 216 by 144 to 1000 by 800, the river's own
/// way and facing the camera, the river's water and the pool's are one
/// water, and the river has water all along, from the pool to a reach and
/// a bank short of the edge (the user, 2026-11-24: "a river directly next
/// to a pond should connect or merge with it, but there is a thin slice of
/// land dividing them"). At 216 by 144, seed 1, the pool was by the edge,
/// the river was all sill, its top at the pool's water, and it was a dry
/// trench at the pool's level beside it.
#[test]
fn a_river_runs_out_of_its_pool_as_one_water() {
    let mut failed = Vec::new();
    for (long, wide, seeds) in [(216.0, 144.0, 1..=4u64), (500.0, 400.0, 1..=2), (1000.0, 800.0, 1..=1)] {
        for seed in seeds {
            for facing in [None, Some(270)] {
                let lawn = land::settings(&plain(long, wide));
                let made = land::compose(&lawn, seed, facing).unwrap();
                let ground = crate::spec::lawn_ground(&Spec { pulls: made.pulls.clone(), ..lawn.clone() }.snapped()).unwrap();
                let flat = crate::spec::lawn_ground(&Spec { pulls: Vec::new(), ..lawn.clone() }.snapped()).unwrap();
                let name = format!("{long}x{wide} seed {seed} facing {facing:?}");
                // (the main river's points, and the pool: the pond nearest its first)
                let first = made.pulls.iter().position(|(_, by)| crate::spec::river_point(*by) == Some(true)).unwrap_or_else(|| panic!("{name}: no river"));
                let points: Vec<(DVec2, f64)> = std::iter::once(first).chain((first + 1..made.pulls.len()).take_while(|i| crate::spec::river_point(made.pulls[*i].1) == Some(false))).map(|i| (made.pulls[i].0.truncate(), made.pulls[i].1.x)).collect();
                // (to its sill, the lip its water runs over at the edge, which is a cell higher than its bed: see `land::layout`)
                let sill = (first..first + points.len()).position(|i| made.pulls[i].1.z > -(lawn.grass.water as f64 + 3.0)).unwrap_or(points.len());
                let lip = points.get(sill).copied();
                let points = &points[..(sill + 1).min(points.len())];
                let pool = made.pulls.iter().filter(|(_, by)| crate::spec::is_pond(*by)).map(|(at, _)| at.truncate()).min_by(|a, b| a.distance(points[0].0).total_cmp(&b.distance(points[0].0))).unwrap();
                // (the pool's water: its cells joined side to side, from its middle)
                let wet = |x: i32, y: i32| ground.at(x, y).is_some_and(|p| p.covered && p.water.is_some());
                let cell = |p: DVec2| (p.x.floor() as i32, p.y.floor() as i32);
                assert!(wet(cell(pool).0, cell(pool).1), "{name}: no water at the pool's middle {pool}");
                let mut one = std::collections::HashSet::from([cell(pool)]);
                let mut front = vec![cell(pool)];
                while let Some((x, y)) = front.pop() {
                    for (a, b) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                        if wet(a, b) && one.insert((a, b)) {
                            front.push((a, b));
                        }
                    }
                }
                // (each cell along the line through the river's points, from the pool on, while the lawn as laid out reaches a reach and a bank past it to every side)
                let inside = |p: DVec2, r: f64| (0..16).all(|k| { let q = p + DVec2::from_angle(std::f64::consts::TAU * k as f64 / 16.0) * r; flat.at(q.x.floor() as i32, q.y.floor() as i32).is_some_and(|place| place.covered) });
                let (mut along, mut dry) = (0, Vec::new());
                for w in points.windows(2) {
                    let steps = w[0].0.distance(w[1].0).ceil().max(1.0) as usize;
                    for k in 0..steps {
                        let p = w[0].0.lerp(w[1].0, k as f64 / steps as f64);
                        if !inside(p, w[0].1 + 4.0) || lip.is_some_and(|(at, r)| p.distance(at) < r + 2.0) {
                            continue;
                        }
                        along += 1;
                        if !one.contains(&cell(p)) {
                            dry.push(cell(p));
                        }
                    }
                }
                eprintln!("{name}: {along} cells along the river, {} not the pool's water", dry.len());
                // (and a river at all: one that is a sill from its head, its water at the sill's top, is no water, a dry trench by the pool)
                if along < 5 {
                    failed.push(format!("{name}: {along} cells of the river before its sill"));
                }
                if !dry.is_empty() {
                    failed.push(format!("{name}: {} of {along} cells along the river are not one water with the pool, from {:?}", dry.len(), dry[0]));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// The bends of a river's line through its points `points` (each where it
/// is and its reach there): how many times it turns one way by 45 degrees
/// or more before it turns the other, how much longer it is than the
/// straight line from its first point to its last (its sinuosity), and how
/// tight its tightest turn is, in shares of its reach (the radius of the
/// circle through three places of the line a reach apart).
fn bends(points: &[(DVec2, f64)]) -> (usize, f64, f64) {
    let line: Vec<DVec2> = crate::curves::catmull_rom(&points.iter().map(|p| p.0.extend(0.0)).collect::<Vec<_>>(), false).unwrap().iter().map(|p| p.truncate()).collect();
    let reach = points.iter().map(|p| p.1).sum::<f64>() / points.len() as f64;
    // (the line taken every half reach)
    let mut even = vec![line[0]];
    for p in &line[1..] {
        if p.distance(*even.last().unwrap()) >= 0.5 * reach {
            even.push(*p);
        }
    }
    let turns: Vec<f64> = even.windows(3).map(|w| (w[1] - w[0]).angle_to(w[2] - w[1])).collect();
    let (mut count, mut run, mut way) = (0, 0.0f64, 0.0f64);
    for t in &turns {
        if t.signum() != way && t.abs() > 1e-6 {
            if run.abs() >= 45f64.to_radians() {
                count += 1;
            }
            (run, way) = (0.0, t.signum());
        }
        run += t;
    }
    count += (run.abs() >= 45f64.to_radians()) as usize;
    let swing = even.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() / even[0].distance(*even.last().unwrap());
    let tightest = even.windows(5).step_by(1).map(|w| { let (p, q, r) = (w[0], w[2], w[4]); let area2 = (q - p).perp_dot(r - p).abs(); if area2 < 1e-9 { f64::INFINITY } else { p.distance(q) * q.distance(r) * r.distance(p) / (2.0 * area2) } }).fold(f64::INFINITY, f64::min);
    (count, swing, tightest / reach)
}

/// Randomize's big rivers on a landscape 1000 by 800, where they run 300
/// cells or more, wind in three bends of 45 degrees or more and are a fifth
/// longer than the straight way; and none bends tighter than half the
/// river's reach at its middle line. They had two or three gentle bends on
/// runs of 400 to 500 cells (seed 1: one or three, 1.08 and 1.14 times the
/// straight way), the swing held to 36 to 50 cells by the tightest bend a
/// sine's offsets could take (land107). See `land::layout::river_line`.
#[test]
fn big_rivers_wind_in_many_bends_none_too_tight() {
    let mut failed = Vec::new();
    for seed in 1..=3u64 {
        for facing in [None, Some(270)] {
            let lawn = land::settings(&plain(1000.0, 800.0));
            let made = land::compose(&lawn, seed, facing).unwrap();
            let first = made.pulls.iter().position(|(_, by)| crate::spec::river_point(*by) == Some(true)).unwrap();
            let points: Vec<(DVec2, f64)> = std::iter::once(first).chain((first + 1..made.pulls.len()).take_while(|i| crate::spec::river_point(made.pulls[*i].1) == Some(false))).filter(|i| made.pulls[*i].1.z < -(lawn.grass.water as f64 + 3.0)).map(|i| (made.pulls[i].0.truncate(), made.pulls[i].1.x)).collect();
            let (count, swing, tightest) = bends(&points);
            let long: f64 = points.windows(2).map(|w| w[0].0.distance(w[1].0)).sum();
            eprintln!("1000x800 seed {seed} facing {facing:?}: a river {long:.0} long, {} points, reach {:.1}: {count} bends, sinuosity {swing:.2}, tightest {tightest:.2} reaches", points.len(), points[1].1);
            if long >= 300.0 && (count < 3 || swing < 1.2) {
                failed.push(format!("seed {seed} facing {facing:?}: {count} bends, sinuosity {swing:.2}"));
            }
            if tightest < 0.5 {
                failed.push(format!("seed {seed} facing {facing:?}: a bend {tightest:.2} reaches round"));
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
