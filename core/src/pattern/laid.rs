//! Bricks laid out one at a time over a floor, for Horizontal Stagger and
//! Vertical Stagger (see [`Laid`]); the rest of the masonry is drawn by
//! rule in `drawn.rs`.

use super::*;

/// A floor of bricks laid out one at a time, in the wall's own measures
/// (see [`Masonry::own`]): each brick a rectangle of whole tiles with its
/// mortar along its low sides, and for each tile of the floor the brick it
/// is part of.
///
/// ## What the staggers ask
///
/// The user, 2026-11-24: "for 'Horizontal Staggering' tickbox, no two
/// corners of a brick on the top or bottom sides should meet both corners
/// of the brick immediately above or immediately below it. For 'Vertical
/// Staggering', the same applies for the corners on the right and left
/// sides." Bricks moved by an amount of their own (the Uneven sliders this
/// replaces) met that only by chance: a joint moved this way in one course
/// and that way in the next could land on the same tile, and every brick
/// of a course had the course's top and bottom.
///
/// So the bricks are laid in order, each where it may go:
///
/// - Horizontal: no brick starts and ends, along the courses, where a
///   single brick under it does. Where it can, a joint also keeps off the
///   joints under it altogether, by two tiles where the bricks are long
///   enough, so that upright joints do not line up course to course.
/// - Vertical: no brick starts and ends, across the courses, where a brick
///   beside it does. That breaks every line between courses, so bricks
///   are of three heights about a course's.
///
/// ## How they are laid
///
/// The lowest stretch of the top of what is laid so far (the "skyline")
/// is filled, whole, by a row of bricks standing on it, and that again
/// until the floor is covered. A row's lengths are found by a search
/// that takes a length at random from those that keep the rules and backs
/// up when the rest of the stretch cannot be filled (it seldom has to); a
/// brick's height is taken at random from those its neighbours leave it.
/// With Horizontal alone every brick is a course high and the skyline
/// level, so the rows are courses. One case has no answer: a stretch that
/// is the whole top of a single brick and too narrow for two. Then that
/// brick is made taller instead, by one to three tiles, which no rule
/// forbids; it is rare, and a brick a little taller than its neighbours
/// is something a wall laid by hand has.
///
/// The joints are where a seeded search put them and nowhere else, so no
/// pattern repeats. Bricks are between three fifths and seven fifths of
/// the usual length (never shorter than twice the shortest brick that can
/// be laid, so that a stretch the width of one brick can always take two),
/// and at the edges of the floor and where nothing else fits as short as
/// a brick with a body of two tiles. The floor is laid with a margin
/// round it, so that a brick the edge cuts is laid by the same rules.
///
/// This is the skyline approach of rectangle packing, used here to tile:
/// <https://en.wikipedia.org/wiki/Packing_problems> (Jylanki, "A Thousand
/// Ways to Pack the Bin", 2010, for the skyline itself).
pub(super) struct Laid {
    /// the first tile of the grid, and how many tiles each way
    from: [i32; 2],
    size: [i32; 2],
    /// for each tile of the grid, row by row, the brick it is part of
    at: Vec<u32>,
    /// each brick: its low corner and its high one, mortar and all
    pub(super) bricks: Vec<[i32; 4]>,
    /// each brick's number (see [`Masonry::shade`]), 1 to 6
    shades: Vec<u8>,
}

/// No brick there (yet).
const NONE: u32 = u32::MAX;

impl Laid {
    /// The bricks over own tiles `from..to` (each way), `long` tiles a
    /// brick and `deep` a course, each with `mortar`; staggered along the
    /// courses (`across`) or across them (`up`) or both.
    pub(super) fn new(from: [i32; 2], to: [i32; 2], long: i32, deep: i32, mortar: i32, across: bool, up: bool, seed: u64) -> Laid {
        // the shortest brick laid, with a body of two tiles; the lengths
        // most are laid at; the most any is, with room to split a stretch
        let least = mortar + 2;
        let short = (2 * least).max((0.6 * long as f64).round() as i32);
        let most = (short + 2).max((1.4 * long as f64).round() as i32);
        let longest = most + least + 1;
        // the heights: a course's, or three about it, the least with a body of one tile
        let low = if up { (deep - 1).max(mortar + 1) } else { deep };
        let heights: Vec<i32> = if up { (low..low + 3).collect() } else { vec![deep] };
        let tallest = *heights.last().unwrap();
        // the grid: the floor, a margin of a long brick each way, and below it room for the first row
        let margin = 2 * longest + 4;
        let (x0, x1) = (from[0] - margin, to[0] + margin);
        let base = from[1] - margin - 2 * tallest;
        let top = to[1] + margin + 4 * tallest;
        let mut laying = Laying { w: x1 - x0, y0: base, h: top - base, at: vec![NONE; ((x1 - x0) * (top - base)) as usize], bricks: Vec::new(), sky: vec![base; (x1 - x0) as usize], numbers: Numbers(seed ^ 0x6C62_272E_07BB_0142) };
        // The first row: with Vertical, bricks of any of the heights side by
        // side, so that the floor starts with no level line; with
        // Horizontal alone, a level start for the courses.
        if up {
            let mut x = 0;
            while x < laying.w {
                let l = (short + (laying.numbers.unit() * (most - short + 1) as f64) as i32).min(laying.w - x);
                let h = heights[(laying.numbers.unit() * heights.len() as f64) as usize % heights.len()];
                laying.put([x, base, x + l, base + h]);
                x += l;
            }
        }
        let rules = Rules { across, up, least, short, most, longest, heights };
        // Every stretch of the skyline that could be the lowest, by its
        // height and where it starts, the lowest and furthest left first;
        // one that has since been built on or joined is passed over.
        let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(i32, i32)>> = std::collections::BinaryHeap::new();
        for x in 0..laying.w {
            if x == 0 || laying.sky[x as usize] != laying.sky[x as usize - 1] {
                heap.push(std::cmp::Reverse((laying.sky[x as usize], x)));
            }
        }
        while let Some(std::cmp::Reverse((y, s0))) = heap.pop() {
            if y >= to[1] + margin {
                break;
            }
            let s = s0 as usize;
            if laying.sky[s] != y || (s > 0 && laying.sky[s - 1] == y) {
                continue;
            }
            let mut s1 = s0 + 1;
            while s1 < laying.w && laying.sky[s1 as usize] == y {
                s1 += 1;
            }
            // (a stretch's end at the grid's right edge, `w`, starts nothing)
            for start in laying.fill(&rules, s0, s1, y).into_iter().filter(|s| (0..laying.w).contains(s)) {
                heap.push(std::cmp::Reverse((laying.sky[start as usize], start)));
            }
            // (a brick made taller, or the stretch it leaves: its stretch is asked again)
            if laying.sky[s] == y {
                heap.push(std::cmp::Reverse((y, s0)));
            }
        }
        let shades = laying.shades(seed);
        // the floor's own tiles, a tile round
        let (gx0, gy0) = (from[0] - 1, from[1] - 1);
        let size = [to[0] - from[0] + 2, to[1] - from[1] + 2];
        let mut at = vec![NONE; (size[0] * size[1]) as usize];
        for y in 0..size[1] {
            for x in 0..size[0] {
                at[(y * size[0] + x) as usize] = laying.owner(gx0 + x - x0, gy0 + y - base);
            }
        }
        let bricks = laying.bricks.iter().map(|b| [b[0] + x0, b[1], b[2] + x0, b[3]]).collect();
        Laid { from: [gx0, gy0], size, at, bricks, shades }
    }

    /// The brick a place is part of, in own measures: the one of the tile
    /// it is in, or of the nearest tile of the grid.
    pub(super) fn piece(&self, q: DVec2) -> usize {
        let x = (q.x.floor() as i32 - self.from[0]).clamp(0, self.size[0] - 1);
        let y = (q.y.floor() as i32 - self.from[1]).clamp(0, self.size[1] - 1);
        let n = self.at[(y * self.size[0] + x) as usize];
        if n == NONE { 0 } else { n as usize }
    }

    /// Whether every tile of the grid is part of a brick.
    #[cfg(test)]
    pub(super) fn covers(&self) -> bool {
        !self.at.contains(&NONE)
    }

    /// Brick `n`'s number.
    pub(super) fn shade(&self, n: usize) -> u8 {
        self.shades.get(n).copied().unwrap_or(1)
    }
}

/// What a brick may be, for [`Laying::fill`].
struct Rules {
    across: bool,
    up: bool,
    least: i32,
    short: i32,
    most: i32,
    longest: i32,
    heights: Vec<i32>,
}

/// The bricks being laid, in the grid's own tiles (x from the grid's left,
/// y from its bottom, `y0` the bottom's place).
struct Laying {
    w: i32,
    y0: i32,
    h: i32,
    at: Vec<u32>,
    /// each brick: x, y (from `y0`'s place up), x and y past its far corner
    bricks: Vec<[i32; 4]>,
    /// how high the bricks laid stand at each column
    sky: Vec<i32>,
    numbers: Numbers,
}

impl Laying {
    /// The brick at column `x`, row `y` of the grid (y counted from its bottom).
    fn owner(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { NONE } else { self.at[(y * self.w + x) as usize] }
    }

    /// The brick at column `x` and height `y` (a place, not counted from the bottom).
    fn at_height(&self, x: i32, y: i32) -> u32 {
        self.owner(x, y - self.y0)
    }

    /// Lay a brick, its corners given with heights as places.
    fn put(&mut self, b: [i32; 4]) {
        let n = self.bricks.len() as u32;
        for y in (b[1] - self.y0).max(0)..(b[3] - self.y0).min(self.h) {
            for x in b[0].max(0)..b[2].min(self.w) {
                self.at[(y * self.w + x) as usize] = n;
            }
        }
        for x in b[0].max(0)..b[2].min(self.w) {
            self.sky[x as usize] = self.sky[x as usize].max(b[3]);
        }
        self.bricks.push(b);
    }

    /// Fill the stretch of the skyline from column `s0` to `s1` at height
    /// `y` with a row of bricks standing on it, or, where that cannot be
    /// done, make the brick under its start taller. Returns the columns a
    /// stretch may now start at.
    fn fill(&mut self, rules: &Rules, s0: i32, s1: i32, y: i32) -> Vec<i32> {
        // the bricks under the stretch, each as its ends
        let mut under: Vec<(i32, i32, u32)> = Vec::new();
        for x in s0..s1 {
            let n = self.at_height(x, y - 1);
            if n != NONE && under.last().is_none_or(|u| u.2 != n) {
                let b = self.bricks[n as usize];
                under.push((b[0], b[2], n));
            }
        }
        let mut row: Vec<i32> = Vec::new();
        let budget = 400 + 20 * ((s1 - s0) / rules.least.max(1)) as usize;
        let lengths = self.row(rules, s0, s1, &under, &mut row, budget);
        if !lengths {
            // A stretch that is a single brick's top, too narrow for two
            // bricks (or a search that ran out): the brick under its start
            // made taller.
            let n = under.first().map(|u| u.2).unwrap_or(NONE);
            if n == NONE {
                // (nothing under it: the grid's bottom, which is never so)
                let end = (s0 + rules.longest).min(s1);
                self.put([s0, y, end, y + rules.heights[0]]);
                return vec![s0, end];
            }
            let b = self.bricks[n as usize];
            // Up to the top of a brick beside the well (no more than two
            // courses up), so that the well joins that one's stretch and
            // the next row covers both; else by one to three tiles. (Open:
            // with both staggers a narrow brick can still be grown again
            // and again into a pillar; see brickloft-notes/fixes102/handoff.md.)
            let tallest = *rules.heights.last().unwrap();
            let beside: Vec<i32> = [b[0] - 1, b[2]].into_iter().filter(|x| (0..self.w).contains(x)).map(|x| self.sky[x as usize]).filter(|top| *top > b[3] && *top <= b[3] + 2 * tallest).collect();
            // (the lower first, then the higher, each or a tile or two past it, where a brick beside has the same bottom and so may not have the same top)
            let mut tops: Vec<i32> = beside.clone();
            tops.sort_unstable();
            let grown = tops.into_iter().flat_map(|top| top..top + 3).chain((1..=3).map(|g| b[3] + g)).find(|top| !rules.up || self.side_free(b[0], b[2], b[1], *top)).unwrap_or(b[3] + 1);
            for yy in b[3]..grown {
                for x in b[0].max(0)..b[2].min(self.w) {
                    let k = ((yy - self.y0) * self.w + x) as usize;
                    if (yy - self.y0) < self.h {
                        self.at[k] = n;
                    }
                }
            }
            for x in b[0].max(0)..b[2].min(self.w) {
                self.sky[x as usize] = grown;
            }
            self.bricks[n as usize][3] = grown;
            return vec![b[0].max(0), b[2].min(self.w)];
        }
        // the heights, each from those the bricks beside it leave
        let mut starts = Vec::new();
        let mut x = s0;
        let mut last_top: Option<i32> = None;
        for (k, end) in row.iter().enumerate() {
            let options: Vec<i32> = rules.heights.iter().map(|h| y + h).filter(|top| {
                if !rules.up {
                    return true;
                }
                // (not the top of the brick before it in the row, nor of one beside it at either end standing on the same line)
                let beside = |at: i32| {
                    let n = self.at_height(at, y);
                    n != NONE && self.bricks[n as usize][1] == y && self.bricks[n as usize][3] == *top
                };
                Some(*top) != last_top && (k > 0 || !beside(x - 1)) && (k + 1 < row.len() || !beside(*end))
            }).collect();
            let top = if options.is_empty() { y + rules.heights[0] } else { options[(self.numbers.unit() * options.len() as f64) as usize % options.len()] };
            self.put([x, y, *end, top]);
            starts.push(x);
            last_top = Some(top);
            x = *end;
        }
        starts.push(s1);
        starts
    }

    /// Whether a brick from `x0` to `x1` and `bottom` to `top` would have
    /// no brick beside it of the same bottom and top.
    fn side_free(&self, x0: i32, x1: i32, bottom: i32, top: i32) -> bool {
        let same = |at: i32| (bottom..top).any(|yy| {
            let n = self.at_height(at, yy);
            n != NONE && self.bricks[n as usize][1] == bottom && self.bricks[n as usize][3] == top
        });
        !same(x0 - 1) && !same(x1)
    }

    /// The ends of a row of bricks filling `s0..s1` over the bricks `under`
    /// (their ends), into `row`: a search that tries the lengths keeping
    /// the rules, best first (see [`Laying::tries`]), and backs up a brick
    /// where the rest cannot be filled. Returns whether a row was found in
    /// `budget` tries. (Kept as a stack and not by recursion: a row across
    /// a floor thousands of tiles wide is hundreds of bricks.)
    fn row(&mut self, rules: &Rules, s0: i32, s1: i32, under: &[(i32, i32, u32)], row: &mut Vec<i32>, mut budget: usize) -> bool {
        let first = self.tries(rules, s0, s0, s1, under);
        let mut stack: Vec<Vec<i32>> = vec![first];
        let mut x = s0;
        while let Some(options) = stack.last_mut() {
            match options.pop() {
                Some(l) => {
                    row.push(x + l);
                    x += l;
                    if x == s1 {
                        return true;
                    }
                    if budget == 0 {
                        return false;
                    }
                    budget -= 1;
                    let next = self.tries(rules, s0, x, s1, under);
                    stack.push(next);
                }
                None => {
                    stack.pop();
                    row.pop();
                    x = row.last().copied().unwrap_or(s0);
                }
            }
        }
        false
    }

    /// The lengths a brick from `x` may be in a row filling `s0..s1` over
    /// the bricks `under`, the one to try first last.
    ///
    /// A brick is no shorter than the least and leaves nothing or room for
    /// another, but at the grid's edges, in the margin no one sees. It may
    /// not be a brick under it, end to end (Horizontal), nor leave a rest
    /// that is a single brick under it too narrow for two, which no row
    /// could fill. Of those, it prefers a length most bricks are, then an
    /// end clear of the joints under it (by two tiles where bricks are long
    /// enough to spare them), at random within each.
    fn tries(&mut self, rules: &Rules, s0: i32, x: i32, s1: i32, under: &[(i32, i32, u32)]) -> Vec<i32> {
        let left = s1 - x;
        let (at_left, to_right) = (x == 0, s1 == self.w);
        let alone = |a: i32, b: i32| rules.across && under.iter().any(|u| u.0 == a && u.1 == b);
        // (how far an end is from the nearest joint under the stretch, inside it)
        let off = |b: i32| under.iter().filter(|u| u.1 > s0 && u.1 < s1).map(|u| (u.1 - b).abs()).min().unwrap_or(i32::MAX);
        let apart = if rules.short >= 6 { 2 } else { 1 };
        let mut tries: Vec<(u8, u32, i32)> = Vec::new();
        for l in 1..=left.min(rules.longest) {
            let rest = left - l;
            let fits = (l >= rules.least || at_left || (rest == 0 && to_right)) && (rest == 0 || rest >= rules.least || to_right);
            if !fits || alone(x, x + l) || (rules.across && rest > 0 && rest < 2 * rules.least && !to_right && alone(x + l, s1)) {
                continue;
            }
            // In level courses (Horizontal alone), an upright joint never on
            // one under it: there is always room for that, since the joints
            // under a stretch are a brick apart, and the courses are kept.
            if rules.across && !rules.up && rest > 0 && !to_right && off(x + l) == 0 {
                continue;
            }
            let usual = (rules.short..=rules.most).contains(&l) || (rest == 0 && l >= rules.least);
            let clear = !rules.across || rest == 0 || off(x + l) >= apart;
            let rank = match (usual, clear) {
                (true, true) => 3,
                (false, true) => 2,
                (true, false) => 1,
                (false, false) => 0,
            };
            tries.push((rank, (self.numbers.next() >> 40) as u32, l));
        }
        tries.sort_unstable();
        tries.into_iter().map(|t| t.2).collect()
    }

    /// Each brick's number, 1 to 6: its own from the seed, unless a brick
    /// beside, above or below it numbered already has it, so that with no
    /// mortar two bricks that touch are told apart.
    fn shades(&self, seed: u64) -> Vec<u8> {
        let mut shades: Vec<u8> = vec![0; self.bricks.len()];
        for (n, b) in self.bricks.iter().enumerate() {
            let mut near: Vec<u8> = Vec::new();
            let mut look = |x: i32, yy: i32| {
                let m = self.at_height(x, yy);
                if m != NONE && m as usize != n {
                    near.push(shades[m as usize]);
                }
            };
            for x in b[0]..b[2] {
                look(x, b[1] - 1);
                look(x, b[3]);
            }
            for yy in b[1]..b[3] {
                look(b[0] - 1, yy);
                look(b[2], yy);
            }
            let own = (Numbers(seed ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)).unit() * 6.0) as u8 % 6;
            shades[n] = (0..6).map(|k| 1 + (own + k) % 6).find(|s| !near.contains(s)).unwrap_or(1 + own);
        }
        shades
    }
}
