//! Cells of the lattice, each of one colour, drawn one at a time and then
//! joined into boxes: how the round and curving pieces of phase 8 are
//! laid (the chandeliers, the four-poster bed, the Tiffany lamp, the
//! staircase).
//!
//! The pieces before them are boards, and a board is a box from the
//! start. A chandelier's arm is a curve, a spiral stair's tread a wedge,
//! a lampshade a shell of many colours; drawn as boxes they would be a
//! box for every cell, and boxes laid one at a time must be kept from
//! overlapping by hand. Drawn as cells, two parts that cross are simply
//! the cells of both, the first to claim a cell keeping it, and the
//! greedy join at the end makes as few boxes of each colour as it finds
//! (the pass of `fit_volume::merge`, by colour).
//!
//! The cells are kept in a hash map and not a grid over the box: a
//! chandelier 300 cells across is a few thousand cells in a box of
//! twenty million.

use super::parts::Room;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A cell claimed by a special brick or a light, laid apart from the
/// joined boxes: nothing else may be drawn there, and it is not laid.
const KEPT: u8 = u8::MAX;

/// The most cells one piece may draw. A spiral stair or a chandelier
/// asked for at a thousand cells each way would be tens of millions;
/// past this it is refused with a message, before a brick is laid.
pub(super) const MOST_CELLS: usize = 6_000_000;

/// A hasher for the packed cell keys: one multiply. The keys are
/// positions, already spread over 63 bits, and the standard hasher's
/// protection against chosen keys is no use against a lattice.
#[derive(Default)]
pub(super) struct Packed(u64);

impl Hasher for Packed {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (v ^ v >> 29).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

pub(super) fn key(p: [i32; 3]) -> u64 {
    // 21 bits each way, which holds any position a form may have (`spec::MAX_SPAN` is far less)
    let k = |v: i32| (v + (1 << 20)) as u64 & 0x1F_FFFF;
    k(p[0]) | k(p[1]) << 21 | k(p[2]) << 42
}

/// A square of the plan, `s` cells each way from `x0, y0`, and the quarter
/// turns about its middle: a chandelier is drawn in one quarter and turned
/// into the other three, so that it is the same from every side, brick for
/// brick, which a curve drawn four times over at four angles would not be.
#[derive(Clone, Copy, Debug)]
pub(super) struct Square {
    pub x0: i32,
    pub y0: i32,
    pub s: i32,
}

impl Square {
    /// The largest square in the middle of the plan of `lo..hi`.
    pub fn of(lo: [i32; 3], hi: [i32; 3]) -> Square {
        let (w, d) = (hi[0] - lo[0], hi[1] - lo[1]);
        let s = w.min(d);
        Square { x0: lo[0] + (w - s) / 2, y0: lo[1] + (d - s) / 2, s }
    }

    /// Its middle, in the plan.
    pub fn middle(&self) -> (f64, f64) {
        (self.x0 as f64 + self.s as f64 / 2.0, self.y0 as f64 + self.s as f64 / 2.0)
    }

    /// The cell `p` turned a quarter `k` times about the middle.
    pub fn turn(&self, p: [i32; 3], k: u8) -> [i32; 3] {
        let (mut i, mut j) = (p[0] - self.x0, p[1] - self.y0);
        for _ in 0..k % 4 {
            (i, j) = (self.s - 1 - j, i);
        }
        [self.x0 + i, self.y0 + j, p[2]]
    }

    /// The box `lo..hi` turned the same way.
    pub fn turn_box(&self, lo: [i32; 3], hi: [i32; 3], k: u8) -> ([i32; 3], [i32; 3]) {
        let (a, b) = (self.turn(lo, k), self.turn([hi[0] - 1, hi[1] - 1, hi[2] - 1], k));
        ([a[0].min(b[0]), a[1].min(b[1]), lo[2]], [a[0].max(b[0]) + 1, a[1].max(b[1]) + 1, hi[2]])
    }
}

/// The cosine and sine of `angle` (radians), by a polynomial of additions
/// and multiplications alone. The standard library's come from each
/// platform's own mathematics library, which need not agree in the last
/// bit, and a cell that falls on one side of a line on one machine and the
/// other on another is a different chandelier: a build must be the same on
/// every machine (the user's rule). Exact to about 1e-15 after the angle is
/// brought into the eighth of a turn about an axis.
pub(super) fn cos_sin(angle: f64) -> (f64, f64) {
    use std::f64::consts::FRAC_PI_2;
    let quarter = (angle / FRAC_PI_2).round();
    let x = angle - quarter * FRAC_PI_2;
    let x2 = x * x;
    // Taylor series to the 16th power: |x| <= pi/4, so the next term is under 1e-17
    let mut c = 1.0;
    let mut s = 1.0;
    let (mut tc, mut ts) = (1.0, 1.0);
    for n in 1..=8 {
        let n = n as f64;
        tc *= -x2 / ((2.0 * n - 1.0) * (2.0 * n));
        ts *= -x2 / ((2.0 * n) * (2.0 * n + 1.0));
        c += tc;
        s += ts;
    }
    let s = s * x;
    match (quarter as i64).rem_euclid(4) {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

/// The angle of `(x, y)` about the origin, from 0 up to a whole turn, by
/// a polynomial for the reason [`cos_sin`] gives.
pub(super) fn angle_of(x: f64, y: f64) -> f64 {
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    let (ax, ay) = (x.abs(), y.abs());
    // the arctangent of t = small / large, in 0..=1, brought to under tan(pi/8) by the half-angle step
    let t = ax.min(ay) / ax.max(ay);
    let (u, add) = if t > 0.414_213_562_373_095_1 { ((t - 1.0) / (t + 1.0), FRAC_PI_4) } else { (t, 0.0) };
    let u2 = u * u;
    let (mut term, mut sum) = (u, u);
    for n in 1..=14 {
        term *= -u2;
        sum += term / (2 * n + 1) as f64;
    }
    let a = add + sum;
    let a = if ay > ax { FRAC_PI_2 - a } else { a };
    let a = match (x >= 0.0, y >= 0.0) {
        (true, true) => a,
        (false, true) => PI - a,
        (false, false) => PI + a,
        (true, false) => 2.0 * PI - a,
    };
    a.rem_euclid(2.0 * PI)
}

/// The cells drawn so far, each with its colour, and what is laid apart
/// from them.
pub(super) struct Cells {
    map: HashMap<u64, u8, BuildHasherDefault<Packed>>,
    lo: [i32; 3],
    hi: [i32; 3],
    /// round posts, laid as the game's poles: low corner, high corner, axis, colour
    poles: Vec<([i32; 3], [i32; 3], usize, u8)>,
    /// round slabs lying flat, laid as `Room::disc` lays them: low corner, high corner, colour
    discs: Vec<([i32; 3], [i32; 3], u8)>,
    /// single cells laid as a sloped piece or a special brick and not joined into boxes: where, the corner mask, the special brick (or none), colour
    shaped: Vec<([i32; 3], u8, crate::special::Special, u8)>,
    /// lights: low corner, high corner, and whether it carries a light in the game
    lights: Vec<([i32; 3], [i32; 3], bool)>,
    /// boxes where nothing is drawn: what is laid there apart (a bed inside its posts)
    forbidden: Vec<([i32; 3], [i32; 3])>,
    /// whether more cells were asked for than [`MOST_CELLS`]
    pub over: bool,
}

impl Cells {
    /// Cells for a piece filling `lo..hi`: nothing is drawn outside it.
    pub fn new(lo: [i32; 3], hi: [i32; 3]) -> Cells {
        Cells { map: HashMap::default(), lo, hi, poles: Vec::new(), discs: Vec::new(), shaped: Vec::new(), lights: Vec::new(), forbidden: Vec::new(), over: false }
    }

    fn inside(&self, p: [i32; 3]) -> bool {
        (0..3).all(|k| p[k] >= self.lo[k] && p[k] < self.hi[k]) && !self.forbidden.iter().any(|(lo, hi)| (0..3).all(|k| p[k] >= lo[k] && p[k] < hi[k]))
    }

    /// Keeps every cell of `lo..hi` empty: something else is laid there.
    pub fn forbid(&mut self, lo: [i32; 3], hi: [i32; 3]) {
        self.forbidden.push((lo, hi));
    }

    /// The cell at `p` in `colour`, unless it is outside the box or already drawn.
    pub fn put(&mut self, p: [i32; 3], colour: u8) {
        if self.inside(p) {
            if self.map.len() >= MOST_CELLS {
                self.over = true;
                return;
            }
            self.map.entry(key(p)).or_insert(colour);
        }
    }

    /// The colour of the cell at `p`, if it is drawn (a kept cell is drawn, in no colour).
    pub fn at(&self, p: [i32; 3]) -> Option<u8> {
        self.map.get(&key(p)).copied()
    }

    /// Every cell of the box `lo..hi`.
    pub fn fill(&mut self, lo: [i32; 3], hi: [i32; 3], colour: u8) {
        if (hi[0] - lo[0]) as i64 * (hi[1] - lo[1]) as i64 * (hi[2] - lo[2]) as i64 > MOST_CELLS as i64 {
            self.over = true;
            return;
        }
        for z in lo[2]..hi[2] {
            for y in lo[1]..hi[1] {
                for x in lo[0]..hi[0] {
                    self.put([x, y, z], colour);
                }
            }
        }
    }

    /// The cell at `p` and its three quarter turns about the middle of `sq`.
    pub fn put4(&mut self, sq: &Square, p: [i32; 3], colour: u8) {
        for k in 0..4 {
            self.put(sq.turn(p, k), colour);
        }
    }

    /// Whether every cell of `lo..hi` is free and in the box.
    pub fn free(&self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        (0..3).all(|k| lo[k] >= self.lo[k] && hi[k] <= self.hi[k] && hi[k] > lo[k]) && (lo[2]..hi[2]).all(|z| (lo[1]..hi[1]).all(|y| (lo[0]..hi[0]).all(|x| self.inside([x, y, z])))) && (lo[2]..hi[2]).all(|z| (lo[1]..hi[1]).all(|y| (lo[0]..hi[0]).all(|x| !self.map.contains_key(&key([x, y, z])))))
    }

    /// Claims `lo..hi` for something laid apart, if all of it is free.
    fn keep(&mut self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        if !self.free(lo, hi) {
            return false;
        }
        self.fill(lo, hi, KEPT);
        true
    }

    /// A round post filling `lo..hi` along `axis`, as the game's pole: if
    /// it is free, and else what of it is free in cells.
    pub fn pole(&mut self, lo: [i32; 3], hi: [i32; 3], axis: usize, colour: u8) {
        if self.keep(lo, hi) {
            self.poles.push((lo, hi, axis, colour));
        } else {
            self.fill(lo, hi, colour);
        }
    }

    /// A round slab lying flat in `lo..hi` (see `Room::disc`: the game's
    /// round brick or plate where one is its size, a short pole
    /// otherwise): if it is free, and else what of it is free in cells.
    pub fn disc(&mut self, lo: [i32; 3], hi: [i32; 3], colour: u8) {
        if self.keep(lo, hi) {
            self.discs.push((lo, hi, colour));
        } else {
            self.fill(lo, hi, colour);
        }
    }

    /// The cell at `p` as one brick of its own: the sloped piece `mask`
    /// says (`shapes`), or the special brick `special` filling the cell,
    /// unless the cell is outside the box or drawn already. Kept out of
    /// the join into boxes, which knows only cubes; laid in runs where the
    /// same piece follows along x or y and is the same all along it.
    pub fn shaped(&mut self, p: [i32; 3], mask: u8, special: crate::special::Special, colour: u8) {
        if self.keep(p, [p[0] + 1, p[1] + 1, p[2] + 1]) {
            self.shaped.push((p, mask, special, colour));
        }
    }

    /// A box that glows, carrying a light in the game if `lit`. Not laid
    /// where anything is drawn already.
    pub fn light(&mut self, lo: [i32; 3], hi: [i32; 3], lit: bool) -> bool {
        let kept = self.keep(lo, hi);
        if kept {
            self.lights.push((lo, hi, lit));
        }
        kept
    }

    /// Makes the lights carry a light in the game: `most` of them, spread
    /// evenly over all there are in the order they were drawn (of `n`,
    /// those at `k n / most`), so that the light is spread round the
    /// piece and not bunched in the part drawn first.
    pub fn light_evenly(&mut self, most: usize) {
        let n = self.lights.len();
        let most = most.min(n);
        for light in &mut self.lights {
            light.2 = false;
        }
        for k in 0..most {
            self.lights[k * n / most].2 = true;
        }
    }

    /// A stroke through `points`: a cube of `thick` cells at each, and
    /// cells enough between them that each cube meets the next face to
    /// face. A cube is centred on its point (`thick` cells whose middles are
    /// nearest it), so a stroke of 2 along a line between two cells is
    /// centred on that line.
    pub fn stroke(&mut self, points: &[[f64; 3]], thick: i32, colour: u8, sq: Option<&Square>) {
        let corner = |p: [f64; 3]| p.map(|v| (v - thick as f64 / 2.0 + 0.5).floor() as i32);
        let mut last: Option<[i32; 3]> = None;
        for p in points {
            let to = corner(*p);
            let mut at = last.unwrap_or(to);
            loop {
                for dz in 0..thick {
                    for dy in 0..thick {
                        for dx in 0..thick {
                            let c = [at[0] + dx, at[1] + dy, at[2] + dz];
                            match sq {
                                Some(sq) => self.put4(sq, c, colour),
                                None => self.put(c, colour),
                            }
                        }
                    }
                }
                if at == to {
                    break;
                }
                // one step along the axis furthest from where it goes, so that every step is to a face
                let k = (0..3).max_by_key(|k| ((to[*k] - at[*k]).abs(), 3 - *k)).unwrap();
                at[k] += (to[k] - at[k]).signum();
            }
            last = Some(to);
        }
    }

    /// Hangs `long` cells of `colour` straight down from below `p`, as far
    /// as they are free: a drop under a bobèche, a bead under a band. It
    /// hangs only if the cell it hangs from is drawn, so it never floats.
    pub fn hang(&mut self, p: [i32; 3], long: i32, colour: u8, sq: Option<&Square>) {
        if !matches!(self.at(p), Some(c) if c != KEPT) {
            return;
        }
        for dz in 1..=long {
            let c = [p[0], p[1], p[2] - dz];
            if self.at(c).is_some() || !self.inside(c) {
                break;
            }
            match sq {
                Some(sq) => self.put4(sq, c, colour),
                None => self.put(c, colour),
            }
        }
    }

    /// Lays what is drawn into `r`: the cells of each colour joined into
    /// boxes, greedily (along x, then those rows along y, then those slabs
    /// up), each box no longer than a brick may be; then the poles; then
    /// the lights. Too many cells, and nothing is laid and the piece is
    /// refused.
    pub fn lay(mut self, r: &mut Room) {
        if self.over {
            r.refused = Some(format!("the {} would be more than {MOST_CELLS} cells: make it smaller", r.name()));
            return;
        }
        let longest = r.lay.longest.max(1);
        let mut order: Vec<[i32; 3]> = Vec::with_capacity(self.map.len());
        let unpack = |k: u64| [0, 21, 42].map(|s| ((k >> s) & 0x1F_FFFF) as i32 - (1 << 20));
        order.extend(self.map.iter().filter(|(_, c)| **c != KEPT).map(|(k, _)| unpack(*k)));
        order.sort_unstable_by_key(|p| (p[2], p[1], p[0]));
        for p in order {
            let Some(&colour) = self.map.get(&key(p)) else { continue };
            if colour == KEPT {
                continue;
            }
            let same = |map: &HashMap<u64, u8, BuildHasherDefault<Packed>>, q: [i32; 3]| map.get(&key(q)) == Some(&colour);
            let mut ext = [1, 1, 1];
            while ext[0] < longest && same(&self.map, [p[0] + ext[0], p[1], p[2]]) {
                ext[0] += 1;
            }
            while ext[1] < longest && (0..ext[0]).all(|dx| same(&self.map, [p[0] + dx, p[1] + ext[1], p[2]])) {
                ext[1] += 1;
            }
            while ext[2] < longest && (0..ext[1]).all(|dy| (0..ext[0]).all(|dx| same(&self.map, [p[0] + dx, p[1] + dy, p[2] + ext[2]]))) {
                ext[2] += 1;
            }
            for dz in 0..ext[2] {
                for dy in 0..ext[1] {
                    for dx in 0..ext[0] {
                        self.map.remove(&key([p[0] + dx, p[1] + dy, p[2] + dz]));
                    }
                }
            }
            r.block(p, [p[0] + ext[0], p[1] + ext[1], p[2] + ext[2]], colour);
        }
        for (lo, hi, axis, colour) in self.poles {
            r.pole(lo, hi, axis, colour);
        }
        for (lo, hi, colour) in self.discs {
            r.disc(lo, hi, colour);
        }
        // The single shaped cells, a sloped piece joined to the next along x
        // (or else y) where that cell is the same piece in the same colour
        // and the piece is the same all along that axis: a ring of a cone's
        // ramps is then a few long ramps where it runs straight, and not a
        // brick to every cell (`Lay::piece` cuts it at the longest a brick
        // may be).
        let longest = r.lay.longest.max(1);
        let along_ok = |mask: u8, k: usize| {
            let bit = 1u8 << k;
            (0..8u8).filter(|c| c & bit == 0).all(|c| (mask >> c & 1) == (mask >> (c | bit) & 1))
        };
        let mut shaped = self.shaped;
        shaped.sort_unstable_by_key(|(p, ..)| (p[2], p[1], p[0]));
        let at: HashMap<u64, usize, BuildHasherDefault<Packed>> = shaped.iter().enumerate().map(|(n, (p, ..))| (key(*p), n)).collect();
        let mut used = vec![false; shaped.len()];
        for n in 0..shaped.len() {
            if used[n] {
                continue;
            }
            let (p, mask, special, colour) = shaped[n];
            used[n] = true;
            if !special.is_none() {
                r.lay.bricks.push(crate::shapes::CellBrick { mask: crate::shapes::CUBE, special, min: p, ext: [1, 1, 1] });
                r.lay.shades.push(colour);
                continue;
            }
            let mut hi = [p[0] + 1, p[1] + 1, p[2] + 1];
            let mut along = 0;
            for k in [0, 1] {
                if !along_ok(mask, k) {
                    continue;
                }
                let mut q = p;
                q[k] += 1;
                while q[k] - p[k] < longest {
                    match at.get(&key(q)) {
                        Some(&m) if !used[m] && shaped[m].1 == mask && shaped[m].2.is_none() && shaped[m].3 == colour => {
                            used[m] = true;
                            q[k] += 1;
                        }
                        _ => break,
                    }
                }
                if q[k] - p[k] > 1 {
                    hi[k] = q[k];
                    along = k;
                    break;
                }
            }
            r.lay.piece(mask, p, hi, colour, along);
        }
        for (lo, hi, lit) in self.lights {
            if lit {
                r.lamp(lo, hi);
            } else {
                r.block(lo, hi, super::LIGHT);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_polynomial_turns_agree_with_the_library_and_with_each_other() {
        for n in -400..400 {
            let a = n as f64 * 0.0371;
            let (c, s) = cos_sin(a);
            assert!((c - a.cos()).abs() < 1e-14 && (s - a.sin()).abs() < 1e-14, "{a}");
            let back = angle_of(c, s);
            assert!((back - a.rem_euclid(std::f64::consts::TAU)).abs() < 1e-12 || (back - a.rem_euclid(std::f64::consts::TAU)).abs() > 6.28, "{a}: {back}");
        }
    }

    #[test]
    fn a_square_turned_four_times_is_where_it_started() {
        let sq = Square { x0: 3, y0: -2, s: 7 };
        for p in [[3, -2, 0], [9, 4, 1], [5, 1, 2]] {
            assert_eq!(sq.turn(sq.turn(sq.turn(sq.turn(p, 1), 1), 1), 1), p);
            assert_eq!(sq.turn(p, 2), sq.turn(sq.turn(p, 1), 1));
        }
        assert_eq!(sq.turn_box([3, -2, 0], [5, -1, 4], 1), ([9, -2, 0], [10, 0, 4]));
    }
}
