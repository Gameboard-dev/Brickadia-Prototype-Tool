//! Stepping stones: the points scattered by throwing darts, the stones
//! drawn round them, and each laid as an outline of its own, as the
//! module's doc in `pattern.rs` tells (moved out of `pattern.rs` by concern, 2026-11-20).

use super::*;

/// How a path of stones is laid: the settings a form carries for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stones {
    /// how far apart the stones' middles are, about: a stone is a little
    /// under this across
    pub size: f64,
    /// the gap between neighbouring stones
    pub gap: f64,
    /// 0 for stones as alike as scattered points allow, 1 for stones of
    /// very different sizes and shapes
    pub uneven: f64,
    /// which path of stones: any number, each a different scattering
    pub seed: u64,
}

/// The least a stone may be across and the least gap, in cells: under
/// these the outline fitter has no room to make a stone or to keep two apart.
pub const LEAST_STONE: f64 = 3.0;
pub const LEAST_GAP: f64 = 0.0;

/// Numbers that look random and are the same every time for one seed.
///
/// SplitMix64: one multiply-and-shift mix of a counter. Any generator would
/// do for scattering stones; this one is a dozen lines with no state beyond
/// a number, where the `rand` crate would be a dependency for it.
/// https://prng.di.unimi.it/splitmix64.c
pub(crate) struct Numbers(pub(crate) u64);

impl Numbers {
    pub(super) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// From 0 up to, not including, 1.
    pub(crate) fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The points the stones grow from: scattered over the part of cells
/// `min..max` where `region` is negative (inside), none nearer another than
/// a least distance that `uneven` loosens.
pub fn scatter(region: &dyn Fn(DVec2) -> f64, min: [i32; 2], max: [i32; 2], stones: &Stones) -> Vec<DVec2> {
    let size = stones.size.max(LEAST_STONE);
    let uneven = stones.uneven.clamp(0.0, 1.0);
    // Even stones: points kept well apart, which leaves them close to a
    // honeycomb. Uneven: points allowed nearly twice as close, so that
    // some stones are crowded small and others left large.
    let apart = size * (0.86 - 0.36 * uneven);
    let (lo, span) = (DVec2::new(min[0] as f64, min[1] as f64), DVec2::new((max[0] - min[0]) as f64, (max[1] - min[1]) as f64));
    // a grid of squares one least distance wide: a new point need only be
    // compared with the points in the nine squares about it
    let across = ((span.x / apart).ceil() as usize + 1, (span.y / apart).ceil() as usize + 1);
    let square = |p: DVec2| (((p.x - lo.x) / apart) as usize, ((p.y - lo.y) / apart) as usize);
    let mut held: HashMap<(usize, usize), Vec<DVec2>> = HashMap::new();
    let mut points: Vec<DVec2> = Vec::new();
    let mut numbers = Numbers(stones.seed ^ 0x51ED_270B_7F4A_7C15);
    // Enough darts that the region is full: thirty for each stone the box
    // has room for. Past that a dart almost never finds a place, and a
    // fixed count keeps the time in hand on a region with little inside it.
    let darts = ((span.x * span.y / (apart * apart)).ceil() as usize * 30).clamp(30, 400_000);
    for _ in 0..darts {
        let p = lo + DVec2::new(numbers.unit(), numbers.unit()) * span;
        // a stone's middle is kept in from the region's edge, so that the
        // edge cuts a little off a stone and not most of it
        if region(p) > -size * 0.3 {
            continue;
        }
        let (i, j) = square(p);
        let crowded = (i.saturating_sub(1)..=(i + 1).min(across.0)).any(|a| (j.saturating_sub(1)..=(j + 1).min(across.1)).any(|b| held.get(&(a, b)).is_some_and(|there| there.iter().any(|q| q.distance(p) < apart))));
        if !crowded {
            held.entry((i, j)).or_default().push(p);
            points.push(p);
        }
    }
    points
}

/// One stone: the point it grew from and the lines half way to the stones
/// round it.
pub struct Stone {
    pub at: DVec2,
    /// For each stone round it, the line half way between the two, as the
    /// direction towards the other stone and how far along that direction
    /// the line is: a place `p` is `far - towards.dot(p)` on this stone's
    /// side of it.
    pub(super) lines: Vec<(DVec2, f64)>,
    pub(super) half_gap: f64,
    /// how sharply its corners are rounded: higher is sharper
    pub(super) sharp: f64,
}

impl Stone {
    /// The stone as a solid for the outline fitter: negative inside.
    ///
    /// A point is inside by its distance from each line half way to a
    /// neighbouring stone, and from the region's edge, less half the gap.
    /// The least of those distances would give the Voronoi cell exactly,
    /// drawn in by half the gap, with sharp corners. A smooth least
    /// (the "log-sum-exp" one) gives the same edges and rounds the corners
    /// where two of them meet, as a stone's are.
    /// https://en.wikipedia.org/wiki/LogSumExp
    ///
    /// The smooth least differs from the plain least only where two of the
    /// distances are within a cell or so of each other, which is at the
    /// corners. So the plain least is found first, and a place it puts
    /// well inside the stone or well outside is answered from it. Taking
    /// the exponential of every distance at every place asked about was
    /// most of the time a path of stones took: 170 ms for a path that is
    /// 20 ms as solid brick.
    pub fn eval(&self, p: DVec2, region: &dyn Fn(DVec2) -> f64) -> f64 {
        // how far the smooth least can fall below the plain least, with room to spare
        let near = 2.0 / self.sharp;
        let mut least = f64::INFINITY;
        for (towards, far) in &self.lines {
            least = least.min(far - towards.dot(p));
        }
        if least < self.half_gap - near {
            return self.half_gap - least; // well past a neighbour's line: outside
        }
        let edge = -region(p);
        let least = least.min(edge);
        if least < self.half_gap - near || least > self.half_gap + near {
            return self.half_gap - least;
        }
        let mut sum = (-self.sharp * edge).exp();
        for (towards, far) in &self.lines {
            sum += (-self.sharp * (far - towards.dot(p))).exp();
        }
        self.half_gap + sum.ln() / self.sharp
    }
}

impl Stone {
    /// The stone's ground as an outline whose corners are corners of the
    /// grid: what is on its side of the line half way to every stone round
    /// it, within cells `from..to` and a margin, each corner then moved
    /// to the nearest corner of the grid. `None` for a stone moved down to
    /// nothing. (See `lay_stones`, "With no gap", for what it is for.)
    ///
    /// The ground is cut out of a box by one line after another, which
    /// is how any outline with no hollows is cut by a straight line:
    /// <https://en.wikipedia.org/wiki/Sutherland%E2%80%93Hodgman_algorithm>
    pub(super) fn outline(&self, from: [i32; 2], to: [i32; 2]) -> Option<crate::sdf::Fill> {
        let (lo, hi) = (DVec2::new(from[0] as f64 - 2.0, from[1] as f64 - 2.0), DVec2::new(to[0] as f64 + 2.0, to[1] as f64 + 2.0));
        let mut ground = vec![lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
        for (towards, far) in &self.lines {
            let inside = |p: DVec2| far - towards.dot(p);
            let mut kept = Vec::with_capacity(ground.len() + 1);
            for (n, a) in ground.iter().enumerate() {
                let b = ground[(n + 1) % ground.len()];
                let (da, db) = (inside(*a), inside(b));
                if da >= 0.0 {
                    kept.push(*a);
                }
                if (da >= 0.0) != (db >= 0.0) {
                    kept.push(a.lerp(b, da / (da - db)));
                }
            }
            ground = kept;
            if ground.len() < 3 {
                return None;
            }
        }
        let mut corners: Vec<DVec2> = Vec::with_capacity(ground.len());
        for p in ground {
            let p = p.round();
            if corners.last() != Some(&p) {
                corners.push(p);
            }
        }
        if corners.len() > 1 && corners.first() == corners.last() {
            corners.pop();
        }
        (corners.len() >= 3).then(|| crate::sdf::Fill::new(corners))
    }
}

/// The stones of a region: one for each scattered point, knowing the
/// stones round it.
pub fn stones(region: &dyn Fn(DVec2) -> f64, min: [i32; 2], max: [i32; 2], settings: &Stones) -> Vec<Stone> {
    let points = scatter(region, min, max, settings);
    let size = settings.size.max(LEAST_STONE);
    // a stone's edges come from the points within two stones' width of its own
    let reach = size * 2.2;
    points
        .iter()
        .map(|at| Stone {
            at: *at,
            lines: points
                .iter()
                .filter(|q| *q != at && q.distance(*at) < reach)
                .map(|q| {
                    let towards = (*q - *at).normalize();
                    (towards, towards.dot((*q + *at) / 2.0))
                })
                .collect(),
            half_gap: settings.gap.max(LEAST_GAP) / 2.0,
            // Corners rounded over about half a cell, whatever the stone's
            // size. Rounder than that and the smooth least falls short of
            // the true least along the whole of every edge, not only at
            // the corners, since a small stone has several neighbours'
            // lines within a cell or two of any point on its edge: at a
            // sixth of a stone's width the stones came out a cell and a
            // half short all round, with gaps as wide as themselves.
            sharp: 2.5,
        })
        .collect()
}

/// Whether a place, given within a piece's box as two numbers from 0 to 1,
/// is in the piece itself: anywhere, for a rectangle; for a triangle, on
/// the near side of its sloped edge.
pub(super) fn in_piece(mask: u8, u: f64, v: f64) -> bool {
    if mask == 15 {
        return true;
    }
    // the corner the triangle lacks, and how far the place is from the one opposite it
    let missing = (!mask & 15).trailing_zeros();
    let (from_u, from_v) = (if missing & 1 == 1 { u } else { 1.0 - u }, if missing & 2 == 2 { v } else { 1.0 - v });
    from_u + from_v < 1.0
}

/// Fit the stones of a region and push them through cells `w0..w0 + depth`
/// across `axis`, onto `bricks`, with each brick's number (0 to 7) onto
/// `shades`: the bricks of one stone share a number, which whoever paints
/// them turns into a colour (see [`colour_of`]). Returns the sum of the
/// stones' fits: the area of the stones themselves and the area where
/// their bricks disagree with them.
///
/// Each stone is fitted by itself, so that every edge of every stone gets
/// the sloped bricks an outline of its own gets. Fitted all at once as one
/// solid of many parts, two stones either side of a narrow gap wanted
/// cells of the same box for the triangles of their facing edges, the
/// fitter gave the box to one, and the other's edge was finished in steps:
/// a stone with a corner missing its wedge.
///
/// Fitted apart, the triangles of two facing edges may lie in boxes that
/// share cells, and both are kept, since what the two bricks fill does not
/// meet: the gap runs between them. Only where what they fill would meet
/// (each fit may stray half a cell from its stone, and the gap may be
/// nothing) is the later stone fitted again a little smaller: drawn in by
/// half a cell, and then by a whole one. A piece that meets a laid stone
/// even then is left out.
///
/// ## With no gap
///
/// With the gap at 0 every stone meets its neighbours, and fitted to the
/// lines between them they do not meet exactly. Each fit strays up to
/// half a cell from its line, one stone's this way and its neighbour's
/// that, so they overlapped in places, the later stone was drawn in, and
/// seams were left up to a cell wide all round. Two stones meet exactly
/// only if they are given the same edge, and an edge that bricks can lay
/// exactly from both sides.
///
/// A straight line from one corner of the grid to another is such an
/// edge: it is the sloped side of a right triangle, or of a few alike end
/// to end, and the triangle on its other side fills the rest of the same
/// box, as the two halves of a cut tile do. So with no gap each stone's
/// outline is drawn with its corners moved to the nearest corners of the
/// grid ([`Stone::outline`]). A corner is where three stones meet, and
/// each of the three works it out from the same three points and moves it
/// to the same place, so the two stones either side of an edge have the
/// very same two ends for it. Each stone is then fitted to its outline
/// by itself, as before, and the fitter lays an outline of grid corners
/// exactly, with nothing to choose between.
///
/// A stone's corners are sharp this way, where with a gap they are
/// rounded: a rounded corner would be a hole where three stones meet. A
/// corner moves by up to seven tenths of a cell, which changes a stone's
/// shape a little and not its size. Where an edge runs out at the rim of
/// the region it ends on the rim and not on a corner of the grid, and
/// the two stones may still differ there by a sliver.
///
/// Two other ways were tried. Fitting each stone to the bricks of those
/// laid before it, in turn, asked the fitter to follow another fit's
/// staircase, and it smoothed across it by design (a corner costs it
/// something), overlapped the laid bricks, and whole pieces had to be
/// left out: a floor with holes in it. Filling the seams afterwards
/// cannot work, since a seam between two sloped edges that do not match
/// is a sliver no brick fills.
///
/// The stones are fitted on `opts.threads`, and laid on one. A stone's
/// first fit is of the stone as it is and depends on no other stone, and
/// those fits are nearly all the time a path of stones takes. Whether a
/// stone meets one already laid, and its fitting again if it does, depends
/// on every stone before it, so that is done afterwards, stone by stone in
/// their order, exactly as when the first fits were made there too. Fitting
/// each stone at all three of its sizes ahead of time would leave nothing
/// but the checking to the one thread, for three times the work.
#[allow(clippy::too_many_arguments)]
pub fn lay_stones(region: &(dyn Fn(DVec2) -> f64 + Sync), settings: &Stones, axis: usize, min: [i32; 2], max: [i32; 2], w0: i32, depth: i32, opts: &Opts, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) -> Fit {
    let stones = stones(region, min, max, settings);
    let numbers: Vec<u8> = (0..stones.len()).map(|n| (n % 8) as u8).collect();
    lay_given(stones, &numbers, region, settings, axis, min, max, w0, depth, opts, bricks, shades)
}

/// Lay `stones` as [`lay_stones`] lays a region's, each with its number
/// in `numbers`: the stones of a region, or those of a face of a box (see
/// [`lay_box_stones`]).
#[allow(clippy::too_many_arguments)]
fn lay_given(stones: Vec<Stone>, numbers: &[u8], region: &(dyn Fn(DVec2) -> f64 + Sync), settings: &Stones, axis: usize, min: [i32; 2], max: [i32; 2], w0: i32, depth: i32, opts: &Opts, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) -> Fit {
    use crate::fit_planar::Piece;
    let (ua, va) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let size = settings.size.max(LEAST_STONE);
    let mut whole = Fit::default();
    // the pieces laid so far, and for each cell the pieces whose boxes cover it
    let mut laid: Vec<Piece> = Vec::new();
    let mut over: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let cells = |piece: &Piece| {
        let (x, y, w, h) = (piece.x, piece.y, piece.w, piece.h);
        (0..w * h).map(move |k| (x + k % w, y + k / w))
    };
    // whether a piece fills any of what a piece already laid fills: nine places to a cell they share
    let meets = |piece: &Piece, laid: &[Piece], over: &HashMap<(i32, i32), Vec<usize>>| {
        let within = |q: &Piece, x: f64, y: f64| in_piece(q.mask, (x - q.x as f64) / q.w as f64, (y - q.y as f64) / q.h as f64);
        cells(piece).any(|cell| {
            over.get(&cell).is_some_and(|others| {
                (0..9).any(|k| {
                    let (x, y) = (cell.0 as f64 + (k % 3) as f64 / 3.0 + 0.17, cell.1 as f64 + (k / 3) as f64 / 3.0 + 0.16);
                    within(piece, x, y) && others.iter().any(|o| within(&laid[*o], x, y))
                })
            })
        })
    };
    let together = settings.gap.max(LEAST_GAP) <= 0.0;
    // the cells a stone is fitted over, if any of them are in the box
    let room = |stone: &Stone| {
        // No place is further from the nearest stone's point than the
        // points are kept apart, or a dart would have landed there: so a
        // stone reaches no further than that from its own.
        // (and a cell more with no gap, where a corner may be moved outwards to the grid)
        let reach = size * 0.9 + 1.0 + if together { 1.0 } else { 0.0 };
        let (lo, hi) = (stone.at - DVec2::splat(reach), stone.at + DVec2::splat(reach));
        let (from, to) = ([(lo.x.floor() as i32).max(min[0]), (lo.y.floor() as i32).max(min[1])], [(hi.x.ceil() as i32).min(max[0]), (hi.y.ceil() as i32).min(max[1])]);
        (to[0] > from[0] && to[1] > from[1]).then_some((from, to))
    };
    // Each stone is fitted on one thread: it is the stones that are shared
    // out, not the samples of each, which are too few to be worth it.
    let alone = Opts { threads: Threads::ONE, ..*opts };
    // Every stone as it is. A stone 10 cells across takes 1.0 to 1.4
    // milliseconds to fit, and the time goes by its area, so one stone is
    // worth a thread of its own from 6 cells across, and four of the
    // smallest are (see `par::Threads::map_ranges`).
    let stones_a_thread = (36.0 / (size * size)).ceil().max(1.0) as usize;
    if together {
        // Each stone to its outline of grid corners, on its own thread
        // like any other stone's first fit; then laid in their order.
        let outlines: Vec<Option<crate::sdf::Fill>> = stones.iter().map(|stone| room(stone).and_then(|(from, to)| stone.outline(from, to))).collect();
        let fits = opts.threads.map(stones.len(), stones_a_thread, |n| outlines[n].as_ref().zip(room(&stones[n])).map(|(outline, (from, to))| fit_planar(&|x, y| outline.eval(DVec2::new(x, y)).max(region(DVec2::new(x, y))), from, to, &alone)));
        for (nth, fit) in fits.into_iter().enumerate() {
            let Some(fit) = fit else { continue };
            whole.solid += fit.solid;
            whole.error += fit.error;
            // Two outlines share an edge and no ground, so no piece should
            // meet one laid. One does where an edge runs out at the rim
            // (see above). Left out whole, such a piece was a hole the
            // size of a brick in the rim, so it is laid as whatever of
            // its cells it fills entirely and nothing laid has in its
            // box, in rows: the hole is then the sliver that was amiss.
            let mut pieces: Vec<Piece> = Vec::new();
            for piece in fit.pieces {
                if !meets(&piece, &laid, &over) {
                    pieces.push(piece);
                    continue;
                }
                for y in piece.y..piece.y + piece.h {
                    let mut row: Option<Piece> = None;
                    for x in piece.x..piece.x + piece.w {
                        let within = |dx: f64, dy: f64| in_piece(piece.mask, (x as f64 + dx - piece.x as f64) / piece.w as f64, (y as f64 + dy - piece.y as f64) / piece.h as f64);
                        let free = !over.contains_key(&(x, y)) && [(0.01, 0.01), (0.99, 0.01), (0.01, 0.99), (0.99, 0.99)].iter().all(|(dx, dy)| within(*dx, *dy));
                        match (&mut row, free) {
                            (Some(row), true) => row.w += 1,
                            (None, true) => row = Some(Piece { mask: 15, x, y, w: 1, h: 1 }),
                            (_, false) => pieces.extend(row.take()),
                        }
                    }
                    pieces.extend(row);
                }
            }
            for piece in pieces {
                for cell in cells(&piece) {
                    over.entry(cell).or_default().push(laid.len());
                }
                laid.push(piece);
                let mask = (0..8u8).fold(0u8, |m, c| m | (piece.mask >> ((c >> ua & 1) | (c >> va & 1) << 1) & 1) << c);
                let mut at = 0;
                while at < depth {
                    let run = (depth - at).min(opts.max_ext.max(1));
                    let (mut min, mut ext) = ([0; 3], [0; 3]);
                    (min[ua], min[va], min[axis]) = (piece.x, piece.y, w0 + at);
                    (ext[ua], ext[va], ext[axis]) = (piece.w, piece.h, run);
                    bricks.push(CellBrick { special: Special::NONE, mask, min, ext });
                    shades.push(numbers[nth]);
                    at += run;
                }
            }
        }
        return whole;
    }
    let first = opts.threads.map(stones.len(), stones_a_thread, |n| room(&stones[n]).map(|(from, to)| fit_planar(&|x, y| stones[n].eval(DVec2::new(x, y), region), from, to, &alone)));
    // (each stone has a number, for its bricks to be coloured alike by: see `colour_of`)
    for (nth, (mut stone, first)) in stones.into_iter().zip(first).enumerate() {
        let (Some(mut fit), Some((from, to))) = (first, room(&stone)) else { continue };
        // then, if it would meet a stone already laid, drawn in by half a cell, and by a whole one
        for _ in 0..2 {
            if !fit.pieces.iter().any(|piece| meets(piece, &laid, &over)) {
                break;
            }
            stone.half_gap += 0.5;
            fit = fit_planar(&|x, y| stone.eval(DVec2::new(x, y), region), from, to, &alone);
        }
        whole.solid += fit.solid;
        whole.error += fit.error;
        for piece in fit.pieces {
            // (still meeting one after that: left out)
            if meets(&piece, &laid, &over) {
                continue;
            }
            for cell in cells(&piece) {
                over.entry(cell).or_default().push(laid.len());
            }
            laid.push(piece);
            let mask = (0..8u8).fold(0u8, |m, c| m | (piece.mask >> ((c >> ua & 1) | (c >> va & 1) << 1) & 1) << c);
            let mut at = 0;
            while at < depth {
                let run = (depth - at).min(opts.max_ext.max(1));
                let (mut min, mut ext) = ([0; 3], [0; 3]);
                (min[ua], min[va], min[axis]) = (piece.x, piece.y, w0 + at);
                (ext[ua], ext[va], ext[axis]) = (piece.w, piece.h, run);
                bricks.push(CellBrick { special: Special::NONE, mask, min, ext });
                shades.push(numbers[nth]);
                at += run;
            }
        }
    }
    whole
}

/// How deep the stones of a box are laid over its core (see
/// [`lay_box_stones`]): a fifth of a stone, and a cell at the least.
pub fn box_stone_depth(settings: &Stones) -> i32 {
    ((settings.size.max(LEAST_STONE) / 5.0).round() as i32).max(1)
}

/// The faces of a box, in the order their stones are laid: across z
/// first, its top and bottom, then x, then y. A cell of an edge is the
/// first face's. (The order `spec::shell_box` lays a pattern's faces in.)
const BOX_FACES: [usize; 3] = [2, 0, 1];

/// The points stones grow from, over the six faces of the box of cells
/// `lo..hi`, each with its face (`2 * axis`, and 1 more for the high
/// face): as [`scatter`] scatters them over a region, kept apart by
/// their distance through the air. Not from the points of the face
/// opposite, which a thin box (a floor) has a few cells away: those are
/// apart already round the edge, and kept apart through the box too they
/// thinned out both faces.
fn scatter_box(lo: [i32; 3], hi: [i32; 3], stones: &Stones) -> Vec<(DVec3, usize)> {
    let size = stones.size.max(LEAST_STONE);
    let uneven = stones.uneven.clamp(0.0, 1.0);
    let apart = size * (0.86 - 0.36 * uneven);
    let span = [0, 1, 2].map(|k| (hi[k] - lo[k]) as f64);
    let areas: Vec<f64> = (0..6).map(|face| {
        let (ua, va) = plane(face / 2);
        span[ua] * span[va]
    }).collect();
    let total: f64 = areas.iter().sum();
    // a grid of cubes one least distance wide: a new point need only be compared with the points in the 27 about it
    let square = |p: DVec3| [0, 1, 2].map(|k| ((p[k] - lo[k] as f64) / apart).floor() as i64);
    let mut held: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    let mut points: Vec<(DVec3, usize)> = Vec::new();
    let mut numbers = Numbers(stones.seed ^ 0x51ED_270B_7F4A_7C15);
    // (thirty darts for each stone the faces have room for, as for a region, with a bound six regions' worth)
    let darts = ((total / (apart * apart)).ceil() as usize * 30).clamp(30, 2_400_000);
    for _ in 0..darts {
        // a face by its area, and a place on it
        let mut pick = numbers.unit() * total;
        let face = (0..6).find(|f| {
            pick -= areas[*f];
            pick < 0.0
        }).unwrap_or(5);
        let (k, (ua, va)) = (face / 2, plane(face / 2));
        let mut p = DVec3::ZERO;
        p[k] = if face % 2 == 1 { hi[k] } else { lo[k] } as f64;
        p[ua] = lo[ua] as f64 + numbers.unit() * span[ua];
        p[va] = lo[va] as f64 + numbers.unit() * span[va];
        let at = square(p);
        let crowded = (0..27).any(|n| {
            let near = [at[0] + n % 3 - 1, at[1] + n / 3 % 3 - 1, at[2] + n / 9 - 1];
            held.get(&near).is_some_and(|there| there.iter().any(|q| points[*q].1 != face ^ 1 && points[*q].0.distance(p) < apart))
        });
        if !crowded {
            held.entry(at).or_default().push(points.len());
            points.push((p, face));
        }
    }
    points
}

/// The two axes across `axis`, as `spec::plane_axes` has them.
fn plane(axis: usize) -> (usize, usize) {
    match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    }
}

/// Stepping stones over the six faces of a solid box, cells `lo..hi`:
/// each face's stones `depth` cells deep, a stone that runs over an edge
/// going on round it as one stone in one colour. The core under them is
/// the caller's (see `spec::stones_box`), in the ground colour 0, and
/// shows in the gaps; the stones are numbered 1 to 7. Returns the faces'
/// fits, each the area of its stones and where they are amiss.
///
/// The user, 2026-11-24: "When set on a cube, it only sets the top face
/// to stepping stones and doesn't wrap around to the other faces. Instead,
/// it sets stepping stones with depth from the top face to the bottom."
///
/// The points are scattered over the box's surface ([`scatter_box`]), and
/// each place on a face is the stone of the point nearest it through the
/// air. On one face those are the stones of the points on it and on the
/// four faces round it: a point on a face next to it, `h` off the face's
/// plane, is nearer than a point on the face by its distance across the
/// plane less what `h` adds. So the line between the stones of two
/// points `a` and `b`, seen on the face (a' and b' on the face's plane,
/// at heights ha and hb), lies where |p - a'|² + ha² = |p - b'|² + hb²:
/// a straight line at right angles to a'b', at
/// `far = (|b'|² - |a'|² + hb² - ha²) / (2|b' - a'|)` along it. (This is
/// a power diagram: <https://en.wikipedia.org/wiki/Power_diagram>.) Two
/// faces that meet at an edge then put the line between two stones at
/// the same place on the edge, since a place on the edge is on both
/// faces and as far from each point through the air, so a stone crossing
/// it is the same stone on both sides.
///
/// Each face is laid by `lay_stones`' own fitting, on its cells less the
/// strips along its edges that the faces laid before it took, `depth`
/// wide. Its region runs a stone past its cells, so that a stone is not
/// drawn in where it runs on over an edge: the cells cut it square there.
#[allow(clippy::too_many_arguments)]
pub fn lay_box_stones(lo: [i32; 3], hi: [i32; 3], depth: i32, settings: &Stones, opts: &Opts, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) -> Fit {
    let size = settings.size.max(LEAST_STONE);
    let points = scatter_box(lo, hi, settings);
    // a stone's edges come from the points within two stones' width of its own, as for a region's (see `stones`)
    let reach = size * 2.2;
    let square = |p: DVec3| [0, 1, 2].map(|k| ((p[k] - lo[k] as f64) / reach).floor() as i64);
    let mut held: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (n, (p, _)) in points.iter().enumerate() {
        held.entry(square(*p)).or_default().push(n);
    }
    let mut whole = Fit::default();
    for (rank, &k) in BOX_FACES.iter().enumerate() {
        let (ua, va) = plane(k);
        let shrink = |a: usize| if BOX_FACES[..rank].contains(&a) { depth } else { 0 };
        let (min, max) = ([lo[ua] + shrink(ua), lo[va] + shrink(va)], [hi[ua] - shrink(ua), hi[va] - shrink(va)]);
        if max[0] <= min[0] || max[1] <= min[1] {
            continue;
        }
        let (r0, r1) = (DVec2::new(min[0] as f64, min[1] as f64) - DVec2::splat(size), DVec2::new(max[0] as f64, max[1] as f64) + DVec2::splat(size));
        let region = move |p: DVec2| (r0.x - p.x).max(p.x - r1.x).max(r0.y - p.y).max(p.y - r1.y);
        for high in [true, false] {
            let face = 2 * k + high as usize;
            let level = if high { hi[k] } else { lo[k] } as f64;
            // the points of this face and of the four round it whose stones may reach it
            let near: Vec<usize> = (0..points.len()).filter(|n| points[*n].1 != face ^ 1 && (points[*n].0[k] - level).abs() < reach).collect();
            let flat = |p: DVec3| (DVec2::new(p[ua], p[va]), (p[k] - level).abs());
            let stones: Vec<Stone> = near.iter().map(|&a| {
                let (at, ha) = flat(points[a].0);
                let cube = square(points[a].0);
                let mut lines = Vec::new();
                for n in 0..27 {
                    let around = [cube[0] + n % 3 - 1, cube[1] + n / 3 % 3 - 1, cube[2] + n / 9 - 1];
                    for &b in held.get(&around).map_or(&[][..], |v| v.as_slice()) {
                        if b == a || points[b].1 == face ^ 1 || points[b].0.distance(points[a].0) >= reach {
                            continue;
                        }
                        let (to, hb) = flat(points[b].0);                        let across = (to - at).length();
                        // (a point straight over another as seen on the face: one of them is the nearer everywhere on it, and needs no line)
                        if across > 1e-9 {
                            lines.push(((to - at) / across, (to.length_squared() - at.length_squared() + hb * hb - ha * ha) / (2.0 * across)));
                        }
                    }
                }
                Stone { at, lines, half_gap: settings.gap.max(LEAST_GAP) / 2.0, sharp: 2.5 }
            }).collect();
            let numbers: Vec<u8> = near.iter().map(|n| 1 + (n % 7) as u8).collect();
            let w0 = if high { hi[k] - depth } else { lo[k] };
            let fit = lay_given(stones, &numbers, &region, settings, k, min, max, w0, depth, opts, bricks, shades);
            whole.solid += fit.solid;
            whole.error += fit.error;
        }
    }
    whole
}
