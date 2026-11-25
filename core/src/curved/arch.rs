//! A thick upright band, an arch's, laid as a brick or stone arch is built:
//! in voussoirs, each a brick or stone standing across the band, its long
//! way towards the arch's middle, in one ring or more.
//!
//! The user, 2026-11-25, on round 2's pictures of an arch 12 thick, where a
//! wall's segments (long, with their courses running through the band's
//! depth) showed on its front as one slab each: "it must read as a real
//! brick arch. The front face shows voussoir bricks radiating from the
//! centre, in one or more rings, with radial mortar joints that line up. No
//! block on the face may be bigger than one brick. Seen from the front,
//! nothing may show through between segments, and the inner and outer
//! curves must be smooth." And of cobbles, which read as radial stripes:
//! "it must read as stones".
//!
//! ## What is done
//!
//! - **Rings.** The band is as many rings as it takes for none to be deeper
//!   than a brick or stone is long ([`lay_arch`]), their depths alike to a
//!   cell, with a row of mortar between two.
//! - **One voussoir to a segment.** Each ring is cut along its own middle
//!   line into segments one piece broad, each on a grid of its own turned to
//!   its chord, its rows running across the ring: a brick's course or a
//!   stone along the ring's middle, narrower towards its inner edge and wider towards its outer as
//!   a voussoir is. The joints between two are the mitres, on lines
//!   through the arch's middle, so they radiate; a ring's own voussoirs are
//!   laid by its own length, so an outer ring has more of them, as a
//!   builder's has (a voussoir as broad as the inner ring's would be half
//!   as broad again at the outside of a thick arch, wider than a brick).
//!   A segment one piece broad is the fit: it is the one way a joint
//!   between two pieces is the turn between two grids, so that every joint
//!   radiates, and no piece is cut by one.
//! - **The outer edge is whole cells.** Each voussoir is cut so long that
//!   its row on the outside of the ring, the longest, is a whole number of
//!   cells from mitre to mitre (from the turn at its end as the next one
//!   would make it), and its grid is moved so that row starts on a cell:
//!   the extrados is then rows ending on their mitres, smooth, and not a
//!   cell's corner standing out at every joint.
//! - **Joints are raked.** Two grids at an angle share no edge, so at a
//!   joint whole cells either leave a wedge, which shows through an upright
//!   band from front to back, or overlap; where they overlap, two cells of
//!   different colours on the same face flicker through each other. So each
//!   row of a voussoir runs on to cover its side of each mitre, and the
//!   cells that reach a mitre are mortar, both sides' overlapping inside the
//!   band, and set back a cell from the front and the back, where only
//!   whole bricks stand: the joint is a groove a cell deep with mortar at
//!   its foot, as a raked joint is, and nothing shows through it. The rows
//!   of mortar between rings are set back alike, and each ring overlaps the
//!   one inside it by as much as their chords leave between them.
//! - **Through the depth** a piece is as long as the band is deep, up to
//!   about a piece's length; a deeper band has pieces end to end through
//!   it, every other voussoir's moved by half a piece.
//! - **The ends.** At an open end (an arch's feet) the end voussoir lies
//!   along the line's own way there, short enough to keep within `CORNER`
//!   of the line, so the arch stands on a flat foot.

use super::*;

/// The pieces a thick upright band is laid in.
#[derive(Clone, Debug)]
pub struct Voussoir {
    /// how long a brick or stone is, without its mortar: no ring is deeper
    pub long: i32,
    /// how broad one is along the band with its mortar, along its ring's middle
    pub broad: f64,
    /// how many cells of mortar lie between two: 1 or 0
    pub mortar: i32,
    /// the colour numbers the pieces are given, the pattern's own
    pub shades: Vec<u8>,
}

impl Voussoir {
    /// The voussoir of `mosaic`, its pieces coloured from `shades`. A brick
    /// stands with its length across the band and its course's height
    /// along it, as in a rowlock arch; a stone is as broad as it is long.
    pub fn of(mosaic: &crate::pattern::Mosaic, shades: Vec<u8>) -> Voussoir {
        let size = mosaic.size.clamp(1, 16) as f64;
        let mortar = mosaic.mortar as i32;
        let cobbles = crate::pattern::STYLES.get(mosaic.style).is_some_and(|s| s.name == "cobblestone");
        // (as `pattern::Masonry` draws them: a brick 4 size long and 1.5 size a course, a stone 2 size + 3 each way)
        let (long, broad) = if cobbles { (2.0 * size + 3.0, 2.0 * size + 3.0) } else { (4.0 * size, (1.5 * size).round()) };
        // (Along its ring's inner edge a voussoir is a course or a stone, its
        // mortar, and half a cell more: each side's whole cells at a joint
        // reach its mitre, and the mortar seen between two bricks is a cell
        // on the whole, from under one to under two.)
        Voussoir { long: long as i32, broad: broad + mortar as f64 + 0.5, mortar, shades: if shades.is_empty() { vec![1] } else { shades } }
    }
}

/// A ring's row of cells across a segment: where its cells start and end
/// (`lo..hi`) and where its whole brick does (`brick.0..brick.1`), in the
/// segment's columns. The cells outside the brick are the joints'.
struct Row {
    lo: i64,
    hi: i64,
    brick: (i64, i64),
}

/// A line `off` cells to the left of `line`, along every point of it.
fn beside(line: &Line, closed: bool, off: f64) -> Line {
    let points: Vec<DVec2> = line.points.iter().zip(&line.along).map(|(p, s)| *p + line.way(*s).perp() * off).collect();
    Line::new(&points, closed)
}

/// Where a ring's line is cut into voussoirs (see the module's notes): from
/// each open end a segment along the line's own way, then one voussoir
/// after another towards the middle from both ends, each so long that the
/// longer of its two edges (`half` either side of the line) is whole cells
/// and its middle about `broad`, and a keystone between them of what is
/// left. A closed line is cut evenly.
fn voussoir_cuts(line: &Line, closed: bool, half: f64, broad: f64) -> Vec<f64> {
    let long = line.long();
    // (the edges' lengths over a stretch, its ends turned `t` (tangents of half the turns) from the ways beside it)
    let edges = |line: &Line, a: f64, b: f64, before: Option<DVec2>, after: Option<DVec2>| -> (f64, f64, DVec2) {
        let (p, q) = (line.at(a), line.at(b));
        let way = (q - p).normalize_or_zero();
        let t = |w: Option<DVec2>, first: bool| w.map_or(0.0, |w| (if first { angle(w, way) } else { angle(way, w) } / 2.0).tan());
        let ts = t(before, true) + t(after, false);
        let (right, left) = (p.distance(q) + half * ts, p.distance(q) - half * ts);
        (right.min(left), right.max(left), way)
    };
    if closed {
        let n = (long / broad).round().max(3.0) as usize;
        return (0..=n).map(|k| long * k as f64 / n as f64).collect();
    }
    // one end's cuts, walking in from it to `until`: the end segment along the line's way, then voussoirs
    let walk = |line: &Line, until: f64| -> Vec<f64> {
        let first = line.along_way(true, CORNER).min(broad).max(1.0);
        let mut cuts = vec![0.0, first];
        let mut before = Some(line.way(0.0));
        let mut a = first;
        loop {
            // (the next voussoir's way, as one as long as this would lie)
            let stretch = |b: f64| {
                let next = (line.at((b + (b - a)).min(long)) - line.at(b)).normalize_or_zero();
                edges(line, a, b, before, Some(next))
            };
            let find = |goal: f64, outer: bool| -> f64 {
                let (mut lo, mut hi) = (a + 0.2 * broad, (a + 4.0 * broad).min(long));
                while hi - lo > 1e-4 {
                    let mid = (lo + hi) / 2.0;
                    let (inner, out, _) = stretch(mid);
                    if (if outer { out } else { (inner + out) / 2.0 }) < goal {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                lo
            };
            let b0 = find(broad, false);
            let whole = stretch(b0).1.round().max(1.0);
            let b = find(whole, true);
            if b > until || b >= long {
                break;
            }
            before = Some(stretch(b).2);
            cuts.push(b);
            a = b;
        }
        cuts
    };
    let mid = long / 2.0;
    let mut from_start = walk(line, mid);
    let back = Line::new(&line.points.iter().rev().copied().collect::<Vec<_>>(), false);
    let from_end: Vec<f64> = walk(&back, mid).into_iter().map(|s| long - s).collect();
    // What is left between the two walks is shared evenly by the voussoirs
    // about the crown, the last two of each walk's and as many between as
    // are about as broad as theirs: no keystone a sliver or one and a half.
    let mut from_end = from_end;
    for _ in 0..2 {
        if from_start.len() > 2 {
            from_start.pop();
        }
        if from_end.len() > 2 {
            from_end.pop();
        }
    }
    let (f, e) = (*from_start.last().unwrap(), *from_end.last().unwrap());
    let typical = if from_start.len() > 2 { from_start[from_start.len() - 1] - from_start[from_start.len() - 2] } else { broad }.max(1.0);
    let mut cuts = from_start;
    if e > f {
        let count = ((e - f) / typical).round().max(1.0) as usize;
        cuts.extend((1..count).map(|k| f + (e - f) * k as f64 / count as f64));
    }
    cuts.extend(from_end.into_iter().rev().skip_while(|s| *s <= f + 1e-6));
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    if *cuts.last().unwrap() < long - 1e-6 {
        cuts.push(long);
    }
    cuts
}

/// The thick upright band of `wall` laid in voussoirs of `piece` (see the
/// module's notes): a [`Turned`] for each voussoir, ring by ring.
pub fn lay_arch(wall: &Wall, piece: &Voussoir, plane: Plane, max_ext: i32) -> Vec<Turned> {
    if wall.path.len() < 2 || wall.thick < 1 || wall.high <= wall.low {
        return Vec::new();
    }
    let line = Line::new(&wall.path, wall.closed);
    let (thick, m) = (wall.thick, piece.mortar);
    // as many rings as keep each no deeper than a piece is long, with a cell of mortar between two
    let mut n = ((thick + m) as f64 / (piece.long.max(1) + m) as f64).ceil().max(1.0) as i32;
    while n > 1 && thick - (n - 1) * m < n {
        n -= 1;
    }
    let left = thick - (n - 1) * m;
    // (each ring's rows: its bricks' and the mortar's above them, but the last's; an outer ring takes a row left over)
    let rows: Vec<i32> = (0..n).map(|j| left / n + (j >= n - left % n) as i32 + if j < n - 1 { m } else { 0 }).collect();
    let rings = |lows: &[f64]| -> Vec<(Line, Vec<f64>)> {
        (0..n as usize)
            .map(|j| {
                let half = rows[j] as f64 / 2.0;
                let ring = beside(&line, wall.closed, lows[j] + half);
                let cuts = voussoir_cuts(&ring, wall.closed, half, piece.broad);
                (ring, cuts)
            })
            .collect()
    };
    // Each ring overlaps the mortar under it by as much as the two rings'
    // chords leave the curve (`TOLERANCE`'s departure), so that its inner
    // edge is within the mortar's outer edge everywhere: the band is then
    // that much thinner, its two faces moved in by half of it each.
    let nominal: Vec<f64> = (0..n as usize).map(|j| -thick as f64 / 2.0 + rows[..j].iter().sum::<i32>() as f64).collect();
    let sag: Vec<f64> = rings(&nominal).iter().map(|(ring, cuts)| cuts.windows(2).map(|c| ring.departure(c[0], c[1])).fold(0.0, f64::max)).collect();
    let overlap: Vec<f64> = (0..n as usize - 1).map(|j| (sag[j].max(sag[j + 1]) + 0.02).min(0.5)).collect();
    let shrink = overlap.iter().sum::<f64>();
    let lows: Vec<f64> = (0..n as usize).map(|j| nominal[j] + shrink / 2.0 - overlap[..j].iter().sum::<f64>()).collect();
    let deep = (wall.high - wall.low) as usize;
    // (the joints are set back from the front and back where there are cells between them to keep)
    let raked = deep >= 3;
    // through the depth: pieces end to end where it is deeper than about one's length
    let lengths = (((deep as i32 + m) as f64 / (piece.long + m) as f64).round().max(1.0)) as usize;
    let mut out = Vec::new();
    for (j, (ring, cuts)) in rings(&lows).into_iter().enumerate() {
        let tall = rows[j] as usize;
        let mortar_row = j + 1 < n as usize && m > 0;
        let count = cuts.len() - 1;
        let open = !wall.closed && count >= 2;
        let mut points: Vec<DVec2> = cuts.iter().map(|s| ring.at(*s)).collect();
        if open {
            // (the end voussoirs along the line's own way at the feet, as `lay` lays a wall's ends)
            let (w0, w1) = (ring.way(0.0), ring.way(ring.long()));
            if count == 2 {
                let d = w0.perp_dot(w1);
                let t = if d.abs() > 1e-9 { (points[2] - points[0]).perp_dot(w1) / d } else { -1.0 };
                if t > 0.0 && t < ring.long() {
                    points[1] = points[0] + w0 * t;
                }
            } else {
                points[1] = points[0] + w0 * (points[1] - points[0]).dot(w0);
                points[count - 1] = points[count] - w1 * (points[count] - points[count - 1]).dot(w1);
            }
        }
        let ways: Vec<DVec2> = (0..count).map(|i| (points[i + 1] - points[i]).normalize_or_zero()).collect();
        // the turn at each cut, from the way before to the way after, as `lay` takes it: half at a joint, whole at an open end
        let turns: Vec<(f64, f64)> = (0..=count)
            .map(|k| {
                let (before, after) = if wall.closed && (k == 0 || k == count) {
                    (ways[count - 1], ways[0])
                } else if k == 0 {
                    (ring.way(0.0), ways[0])
                } else if k == count {
                    (ways[count - 1], ring.way(ring.long()))
                } else {
                    (ways[k - 1], ways[k])
                };
                let turn = angle(before, after);
                let end = !wall.closed && (k == 0 || k == count);
                (if end { turn.tan() } else { (turn / 2.0).tan() }, turn)
            })
            .collect();
        for i in 0..count {
            let (p, way) = (points[i], ways[i]);
            let chord = p.distance(points[i + 1]);
            let ((t0, _), (t1, _)) = (turns[i], turns[i + 1]);
            let half = tall as f64 / 2.0;
            // the outer edge, the longer: its start falls on a cell's edge (and an end segment's foot does)
            let outer = if chord + half * (t0 + t1) >= chord - half * (t0 + t1) { -half } else { half };
            let edge = if open && i == count - 1 { chord - outer * t1 } else { outer * t0 };
            let edge = if open && i == 0 { 0.0 } else if open && i == count - 1 { chord } else { edge };
            let shift = edge - edge.floor();
            let foot = |k: usize| open && (k == 0 || k == count);
            let row_of = |r: usize| -> Row {
                let (y0, y1) = (r as f64 - half, r as f64 + 1.0 - half);
                let (s0, s1) = ((y0 * t0).min(y1 * t0) - shift, (y0 * t0).max(y1 * t0) - shift);
                let (e0, e1) = ((chord - y0 * t1).min(chord - y1 * t1) - shift, (chord - y0 * t1).max(chord - y1 * t1) - shift);
                // (Every row covers its side of each mitre, the outer row too:
                // where a voussoir's outer row is not whole cells, at the
                // keystone and the feet, its corner stands out past the next
                // one's by what it runs on times the turn's sine, under a
                // sixth of a cell here; stopped short, it left a notch seen
                // through from the front.)
                let (mut lo, mut brick_lo) = ((s0 + 1e-6).floor() as i64, (s1 - 1e-6).ceil() as i64);
                if foot(i) {
                    lo = s0.round() as i64;
                    brick_lo = lo;
                }
                let (mut hi, mut brick_hi) = ((e1 - 1e-6).ceil() as i64, (e0 + 1e-6).floor() as i64);
                if foot(i + 1) {
                    hi = e1.round() as i64;
                    brick_hi = hi;
                } else {
                    // (a joint has a cell of mortar at the least: the segment before's, where its row ends on the mitre)
                    if brick_hi >= hi {
                        brick_hi = hi - 1;
                    }
                }
                Row { lo, hi, brick: (brick_lo, brick_hi.max(brick_lo)) }
            };
            let lines: Vec<Row> = (0..tall).map(row_of).collect();
            let first = lines.iter().map(|l| l.lo).min().unwrap();
            let last = lines.iter().map(|l| l.hi).max().unwrap().max(first + 1);
            let wide = (last - first) as usize;
            let mut cells = vec![u8::MAX; wide * tall * deep];
            // the piece's colour, by ring, voussoir and length through the depth
            let colour = |q: usize| {
                let h = (j as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (i as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ (q as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
                piece.shades[((h ^ (h >> 29)) % piece.shades.len() as u64) as usize]
            };
            // Where each length through the depth starts (every other voussoir's
            // moved by half a length, kept off the front and back): a layer
            // of mortar, the joint between two lengths, is the one before it.
            let step = (deep as i32 + m) as f64 / lengths as f64;
            let (moved, joints) = if lengths > 1 && i % 2 == 1 { (step / 2.0, lengths) } else { (0.0, lengths - 1) };
            let starts: Vec<usize> = (1..=joints).map(|q| ((q as f64 * step - moved).round() as usize).clamp(2, deep.saturating_sub(1).max(2))).collect();
            let length_of = |z: usize| -> (usize, bool) { (starts.iter().filter(|s| **s <= z).count(), m > 0 && starts.contains(&(z + 1))) };
            let mortar = if m > 0 { 0 } else { colour(0) };
            for z in 0..deep {
                let face = raked && (z == 0 || z + 1 == deep);
                let (q, joint) = length_of(z);
                for (r, line) in lines.iter().enumerate() {
                    let row_mortar = mortar_row && r + 1 == tall;
                    for a in line.lo..line.hi {
                        let inside = a >= line.brick.0 && a < line.brick.1 && !row_mortar;
                        if !inside && face {
                            continue;
                        }
                        let shade = if !inside { mortar } else if joint { 0 } else { colour(q) };
                        cells[(z * tall + r) * wide + (a - first) as usize] = shade;
                    }
                }
            }
            let (bricks, shades) = boxes(&cells, [wide, tall, deep], max_ext);
            let flip = plane.sign < 0.0;
            let bricks = bricks
                .into_iter()
                .map(|b| {
                    let w = wall.low + b.min[2];
                    let z = if flip { -(w + b.ext[2]) } else { w };
                    CellBrick { min: [b.min[0], b.min[1], z], ..b }
                })
                .collect();
            let n_ = way.perp();
            // (the grid's origin: its column 0 is the segment's `first` column, its row 0 the ring's inner edge)
            let o = p + way * (first as f64 + shift) - n_ * half;
            let turn = DMat3::from_cols(plane.lift(way, 0.0), plane.lift(n_, 0.0), plane.lift(DVec2::ZERO, plane.sign));
            out.push(Turned { turn, at: plane.lift(o, 0.0), bricks, shades });
        }
    }
    out
}
