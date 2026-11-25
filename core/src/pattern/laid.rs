//! Bricks laid out course by course, for Horizontal Stagger and Vertical
//! Stagger, over a floor (see [`Laid`]) or round the sides of a box and
//! within its faces (see [`Band`]); the rest of the masonry is drawn by
//! rule in `drawn.rs`.

use super::*;

/// A floor of bricks laid out course by course, in the wall's own measures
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
/// replaces) met that only by chance.
///
/// - Horizontal: no brick starts and ends, along the courses, where a
///   single brick under it does. With Horizontal alone no upright joint
///   stands on one under it at all, and keeps two tiles off it where the
///   bricks are long enough.
/// - Vertical: no brick starts and ends, across the courses, where a brick
///   beside it does, which breaks every line between courses.
///
/// ## How they are laid
///
/// Course by course, each course's upright joints found by a search that
/// takes a length at random from those that keep the rules, the lengths
/// most bricks are first, and backs up a brick where the rest of the
/// course cannot be laid (see [`course`]).
///
/// With Vertical, every upright joint is shared by two courses, the one it
/// was laid in and the next, and the line between those two steps up or
/// down a tile there. Two bricks side by side in a course meet at a joint
/// the course under them shares, where the line under them steps, or at
/// one the course over them shares, where the line over them steps: their
/// bottoms or their tops differ, always. Each line is level between its
/// steps and a tile higher or lower by turns, so a brick is a course high,
/// a tile less or a tile more. The rules for the next course are kept by
/// this one: two of its joints the next course will share are no closer
/// than two least bricks, since the brick between them must be split. The
/// last course shares the joints of the one before and adds none, so a
/// band laid to an edge ends level with it (see [`Band`]).
///
/// The bricks were first laid one at a time on the lowest stretch of the
/// top of what was laid ("skyline" packing, Jylanki, "A Thousand Ways to
/// Pack the Bin", 2010). With both staggers a stretch that is one brick's
/// top must be split in two, and the two may not have one top, so each top
/// was a stretch of its own, narrower: a narrow one could take no two
/// bricks and was grown, and grown again, into pillars several courses
/// tall (brickloft-notes/fixes102/after/1-bricks-both.png). Laid in
/// courses, no brick is taller than its course and a tile.
///
/// Bricks are between three fifths and seven fifths of the usual length
/// where they can be (never shorter than twice the shortest brick that can
/// be laid), and as short as a brick with a body of two tiles where
/// nothing else fits. The floor is laid with a margin round it, so that a
/// brick the edge cuts is laid by the same rules.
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
        let rules = Rules::new(long, mortar, across, up, false);
        // the grid: the floor, a margin of a long brick each way, and a course more below and above
        let margin = 2 * rules.longest + 4;
        let (x0, x1) = (from[0] - margin, to[0] + margin);
        let base = from[1] - margin - 2 * deep;
        let top = to[1] + margin + 2 * deep;
        // (laid round, the grid's right edge next to its left in the margin no one sees: with both staggers a course's first brick at an
        // edge is a brick the next course must split, and the next's again, each shorter than the last, which no number of courses survives)
        let frame = Frame { w: x1 - x0, lines: (0..).map(|k| base + k * deep).take_while(|y| *y <= top).collect(), wrap: true, corners: Vec::new(), ends: false };
        let mut numbers = Numbers(seed ^ 0x6C62_272E_07BB_0142);
        let bricks = lay(&frame, &rules, &mut numbers);
        let grid = Grid::new(&frame, &bricks);
        let shades = grid.shades(&bricks, seed);
        // the floor's own tiles, a tile round
        let (gx0, gy0) = (from[0] - 1, from[1] - 1);
        let size = [to[0] - from[0] + 2, to[1] - from[1] + 2];
        let mut at = vec![NONE; (size[0] * size[1]) as usize];
        for y in 0..size[1] {
            for x in 0..size[0] {
                at[(y * size[0] + x) as usize] = grid.at_height(gx0 + x - x0, gy0 + y);
            }
        }
        let bricks = bricks.iter().map(|b| [b[0] + x0, b[1], b[2] + x0, b[3]]).collect();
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

/// Bricks laid in a band with no margin: round the four sides of a box as
/// one strip (`wrap`, the tiles along it counted round the box and the
/// last next to the first), or over a face within its rim. Tile (x, y) of
/// the band, y from 0 to `h`; bricks have their mortar on their low sides,
/// as a floor's do, so a band starts with mortar along y = 0 and x = 0 (a
/// face's border) and ends without.
///
/// The courses are fitted to the band's height, each a course deep or a
/// tile deeper, and the band ends level at both of its ends whatever the
/// staggers (see [`Laid`]). Round a box, with the courses level
/// (Horizontal alone, or neither stagger), each course has a corner brick
/// at each corner, its long side on one face and its end on the next, the
/// other way round in the next course (see [`corner_bricks`]); with
/// Vertical, no joint is laid within two tiles of a corner, so a brick at
/// a corner runs a few tiles round it.
pub(super) struct Band {
    pub(super) w: i32,
    mortar: i32,
    grid: Grid,
    /// each brick, x1 past `w` where one runs on round a strip's end
    pub(super) bricks: Vec<[i32; 4]>,
    shades: Vec<u8>,
}

impl Band {
    /// A band `w` by `h` tiles, its corners (round a box) at columns
    /// `corners`; as [`Laid::new`] for the rest, and `fixed` for bricks of
    /// one length (neither stagger), laid in the half-brick bond.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(w: i32, h: i32, wrap: bool, corners: &[i32], long: i32, deep: i32, mortar: i32, across: bool, up: bool, fixed: bool, seed: u64) -> Band {
        let rules = Rules::new(long, mortar, across && !fixed, up && !fixed, fixed);
        let frame = Frame { w, lines: course_lines(h, deep), wrap, corners: corners.to_vec(), ends: true };
        let mut numbers = Numbers(seed ^ 0x2545_F491_4F6C_DD1D);
        let bricks = lay(&frame, &rules, &mut numbers);
        let grid = Grid::new(&frame, &bricks);
        let shades = grid.shades(&bricks, seed);
        Band { w, mortar, grid, bricks, shades }
    }

    /// The brick tile (x, y) is part of, x counted round a strip.
    pub(super) fn brick(&self, x: i32, y: i32) -> Option<usize> {
        let n = self.grid.at_height(x, y);
        (n != NONE).then_some(n as usize)
    }

    /// The brick whose body tile (x, y) is: `None` in the mortar.
    pub(super) fn body(&self, x: i32, y: i32) -> Option<usize> {
        let n = self.brick(x, y)?;
        let b = self.bricks[n];
        let along = if self.grid.wrap { (x - b[0]).rem_euclid(self.w) } else { x - b[0] };
        (along >= self.mortar && y - b[1] >= self.mortar).then_some(n)
    }

    /// Brick `n`'s number, 1 to 6, unlike those of the bricks it touches.
    pub(super) fn shade(&self, n: usize) -> u8 {
        self.shades.get(n).copied().unwrap_or(1)
    }
}

/// The lines between the courses of a band `h` tiles high: courses `deep`
/// tiles, the tiles left over shared out a tile apiece among the last
/// courses, so that none is a sliver.
fn course_lines(h: i32, deep: i32) -> Vec<i32> {
    let n = (h / deep.max(1)).max(1);
    let over = h - n * deep;
    let mut lines = vec![0];
    for k in 0..n {
        // (the last `over` courses a tile deeper, or more where there are fewer courses than tiles over)
        let extra = over / n + (k >= n - over % n) as i32;
        lines.push(lines[k as usize] + deep + extra);
    }
    lines
}

/// What a brick may be, for [`course`].
struct Rules {
    across: bool,
    up: bool,
    /// bricks of one length (`long`), as near as the rest allow
    fixed: bool,
    long: i32,
    mortar: i32,
    /// the shortest brick, with a body of two tiles; the lengths most are
    /// laid at; the most any is, with room to split a stretch
    least: i32,
    short: i32,
    most: i32,
    longest: i32,
    /// how far an upright joint keeps off one under it, where it can
    apart: i32,
}

impl Rules {
    fn new(long: i32, mortar: i32, across: bool, up: bool, fixed: bool) -> Rules {
        let least = mortar + 2;
        let short = (2 * least).max((0.6 * long as f64).round() as i32);
        let most = (short + 2).max((1.4 * long as f64).round() as i32);
        Rules { across, up, fixed, long, mortar, least, short, most, longest: most + least + 1, apart: if short >= 6 { 2 } else { 1 } }
    }
}

/// Where bricks are laid: `w` tiles along the courses, the lines between
/// the courses (as laid: the line of course k is `lines[k]`, stepped by a
/// tile where Vertical asks), whether the band closes on itself, and the
/// columns of the box's corners there.
struct Frame {
    w: i32,
    lines: Vec<i32>,
    wrap: bool,
    corners: Vec<i32>,
    /// whether the band ends level at its last line (a floor runs on into its margin)
    ends: bool,
}

impl Frame {
    /// A column as the band counts it: round a strip, in `0..w`.
    fn norm(&self, x: i32) -> i32 {
        if self.wrap { x.rem_euclid(self.w) } else { x }
    }
}

/// A course's upright joints: each a column, the first tile of a brick (its
/// mortar); and of those the ones the next course shares (see [`Laid`]).
#[derive(Clone)]
struct Course {
    joints: Vec<i32>,
    new: Vec<i32>,
}

/// What a place along a course is to [`course`]'s search.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// the band's edge
    Edge,
    /// a joint the course under this one laid for it to share, or a corner brick's end
    Kept,
    /// a joint of this course's own
    New,
    /// the end of the search: the band's far edge, or round a strip the first joint again
    End,
}

/// The bricks of a frame, course by course (see [`Laid`]), each as its low
/// corner and its high one, mortar and all.
fn lay(frame: &Frame, rules: &Rules, numbers: &mut Numbers) -> Vec<[i32; 4]> {
    let n = frame.lines.len() - 1;
    let mut courses: Vec<Course> = Vec::with_capacity(n);
    // (a course that cannot be laid on the one under it has that one laid again, a few times over)
    let mut again = 0;
    // (how often each course has failed: one that fails again and again has the two under it laid again)
    let mut failed = vec![0; n];
    while courses.len() < n {
        let k = courses.len();
        let under = courses.last();
        let below: &[i32] = under.map_or(&[], |c| &c.joints);
        let kept: Vec<i32> = if rules.up { under.map(|c| c.new.clone()).unwrap_or_default() } else { Vec::new() };
        match course(frame, rules, k, below, &kept, frame.ends && rules.up && k + 1 == n, frame.ends && rules.up && k + 2 == n, numbers) {
            Some(laid) => courses.push(laid),
            None if k > 0 && again < 8 * n => {
                again += 1;
                failed[k] += 1;
                if failed[k] % 4 == 0 && k > 1 {
                    courses.pop();
                }
                courses.pop();
            }
            // (no course keeps the rules: one keeping the lengths alone, which has not been seen)
            None => {
                courses.push(plain(frame, rules, &kept))
            }
        }
    }
    // the bricks between each course's joints, each line stepped a tile at the joints that course shares with the one before
    let step = |x: i32, steps: &[i32]| steps.iter().filter(|s| **s <= frame.norm(x)).count() as i32 % 2;
    let mut bricks = Vec::new();
    for (k, laid) in courses.iter().enumerate() {
        let (low, high): (&[i32], &[i32]) = if rules.up { (if k > 0 { &courses[k - 1].new } else { &[] }, &laid.new) } else { (&[], &[]) };
        let mut ends: Vec<i32> = laid.joints.clone();
        if frame.wrap {
            ends.push(ends[0] + frame.w);
        } else {
            ends.insert(0, 0);
            ends.push(frame.w);
            ends.dedup();
        }
        for pair in ends.windows(2) {
            let (x0, x1) = (pair[0], pair[1]);
            bricks.push([x0, frame.lines[k] + step(x0, low), x1, frame.lines[k + 1] + step(x0, high)]);
        }
    }
    bricks
}

/// One course's joints over the course `below` (its joints) and sharing
/// the joints `kept` (see [`Laid`]): a search that tries the lengths that
/// keep the rules, best first, and backs up a brick where the rest cannot
/// be laid. `last` is the course at the band's far end, which shares the
/// joints of the one before and adds none; `second` the one before it,
/// which lays its joints so that the last can. `None` where no course
/// was found in the tries given.
#[allow(clippy::too_many_arguments)]
fn course(frame: &Frame, rules: &Rules, k: usize, below: &[i32], kept: &[i32], last: bool, second: bool, numbers: &mut Numbers) -> Option<Course> {
    let w = frame.w;
    // where no joint of this course's own may be: inside a corner brick, or near a corner
    let mut mandatory: Vec<i32> = kept.to_vec();
    let mut zones: Vec<(i32, i32)> = Vec::new();
    let mut corner_starts: Vec<i32> = Vec::new();
    if frame.wrap && !frame.corners.is_empty() {
        if rules.up {
            zones.extend(frame.corners.iter().map(|c| (c - 2, 5)));
        } else {
            let corners = corner_bricks(frame, rules, k, below, numbers)?;
            for (a, b) in corners {
                mandatory.extend([frame.norm(a), frame.norm(b)]);
                zones.push((a + 1, b - a - 1));
                corner_starts.push(frame.norm(a));
            }
        }
    }
    mandatory.sort_unstable();
    mandatory.dedup();
    let on_below = |x: i32| k > 0 && below.binary_search(&frame.norm(x)).is_ok();
    let in_zone = |x: i32| zones.iter().any(|(z, len)| if frame.wrap { (x - z).rem_euclid(w) < *len } else { x >= *z && x < z + len });
    // how far a column is from the nearest joint under it
    let off = |x: i32| below.iter().map(|b| { let d = (frame.norm(x) - b).abs(); if frame.wrap { d.min(w - d) } else { d } }).min().unwrap_or(i32::MAX);
    // a brick from x to y that is a brick of the course under it, end to end
    let edge = |x: i32| !frame.wrap && (x == 0 || x == w);
    let below_brick = |x: i32, y: i32| k > 0 && (on_below(x) || edge(x)) && (on_below(y) || edge(y)) && !below.iter().any(|b| {
        let at = if frame.wrap { x + (b - x).rem_euclid(w) } else { *b };
        at > x && at < y
    });
    if last {
        // (the last course adds no joint: its bricks are those the one before left it, which it laid to be bricks)
        return (!mandatory.is_empty() || !frame.wrap).then(|| Course { joints: mandatory.clone(), new: Vec::new() });
    }
    for attempt in 0..12usize {
        // where the search starts and ends: the band's edges, or round a strip a joint and the same joint again
        let (start, kind) = if !frame.wrap {
            (0, Kind::Edge)
        } else if !mandatory.is_empty() {
            // (each try from another of the joints kept, so that what is left to the end differs)
            (mandatory[attempt * 7 % mandatory.len()], Kind::Kept)
        } else {
            let mut anchor = None;
            for _ in 0..64 {
                let x = (numbers.unit() * w as f64) as i32 % w;
                if !in_zone(x) && !on_below(x) {
                    anchor = Some(x);
                    break;
                }
            }
            (anchor?, Kind::New)
        };
        let end = if frame.wrap { start + w } else { w };
        let stops: Vec<i32> = {
            let mut s: Vec<i32> = mandatory.iter().map(|m| if frame.wrap { start + (m - start).rem_euclid(w) } else { *m }).filter(|m| *m > start && *m < end).collect();
            s.sort_unstable();
            s
        };
        let budget = 2000 + 20 * (w / rules.least.max(1)) as usize;
        // the lengths a brick from `x` may be, the one to try first last
        let tries = |path: &[(i32, Kind)], numbers: &mut Numbers| -> Vec<(i32, Kind)> {
            let (x, pk) = *path.last().unwrap();
            let next = stops.iter().copied().find(|m| *m > x).unwrap_or(end);
            let corner = corner_starts.contains(&frame.norm(x)) && pk == Kind::Kept;
            let news = path.iter().filter(|p| p.1 == Kind::New).count();
            let last_new = path.iter().rev().find(|p| p.1 == Kind::New).map(|p| p.0);
            let first_new = path.iter().find(|p| p.1 == Kind::New).map(|p| p.0);
            let mut out: Vec<(u8, u32, i32, Kind)> = Vec::new();
            let reach = if corner { next } else { next.min(x + rules.longest) };
            for y in x + 1..=reach {
                let kind = if y == next { if y == end { Kind::End } else { Kind::Kept } } else { Kind::New };
                let len = y - x;
                if corner && kind != Kind::Kept && kind != Kind::End {
                    continue;
                }
                if !corner && (len < rules.least || len > rules.longest) {
                    continue;
                }
                // (with Vertical, a joint on one under it is only less liked: the rules are kept without that, and the courses are tighter)
                if kind == Kind::New && (in_zone(y) || (on_below(y) && !rules.up)) {
                    continue;
                }
                if rules.across && below_brick(x, y) {
                    continue;
                }
                // (a brick between two joints of this course's own; the end of a strip is its first joint)
                // (a band's edge is as much a joint the next course shares as one of this course's own)
                let own = |k: Kind| k == Kind::New || k == Kind::Edge;
                let both_new = (own(pk) && kind == Kind::New) || (pk == Kind::New && kind == Kind::End && own(path[0].1));
                if rules.up {
                    if both_new && (second || len < 2 * rules.least) {
                        continue;
                    }
                    // (and where it runs round a corner, room for the next course's joint on one face or the other, clear of the corner)
                    if both_new && frame.wrap && frame.corners.iter().map(|c| x + (c - x).rem_euclid(w)).any(|c| c < y && x > c - 3 - rules.least && y < c + 3 + rules.least) {
                        continue;
                    }
                    // The joints of this course's own are no further apart
                    // than the longest brick (from the band's edges too), so
                    // that the next course, which shares them, has room
                    // between them for one brick or two; and, for the one
                    // before the last, the last course's bricks.
                    let from = last_new.or((!frame.wrap).then_some(0));
                    let gap_ok = |gap: i32| gap <= rules.longest && (!second || gap >= rules.least);
                    // (from a band's edge a brick less, so that the course before the last has a joint it shares to put its first own joint after)
                    let edge_ok = |gap: i32| gap_ok(gap) && (second || gap <= rules.longest - rules.least);
                    match kind {
                        Kind::New if last_new.is_none() && from.is_some_and(|g| !edge_ok(y - g)) => continue,
                        Kind::New if from.is_some_and(|g| !gap_ok(y - g)) => continue,
                        Kind::End if !frame.wrap && !edge_ok(w - from.unwrap_or(0)) => continue,
                        Kind::Kept if from.is_some_and(|g| y + rules.least - g > rules.longest) => continue,
                        Kind::End => {
                            let gap = match (frame.wrap, last_new, first_new) {
                                (false, _, _) => w - from.unwrap_or(0),
                                (true, Some(g), Some(f)) => f + w - g,
                                (true, _, _) => if second { -1 } else { 0 },
                            };
                            if !gap_ok(gap) || gap < 0 {
                                continue;
                            }
                        }
                        _ => {}
                    }
                    if second {
                        // the last course's bricks are this one's joints of its own, each no single brick of this course
                        if kind == Kind::New && pk != Kind::Kept {
                            continue;
                        }
                        if kind == Kind::End && !frame.wrap && pk == Kind::New {
                            continue;
                        }
                    }
                    // round a strip the line over the course steps at each joint it shares, so they are an even number
                    if kind == Kind::End && frame.wrap && news % 2 == 1 {
                        continue;
                    }
                }
                let usual = if rules.fixed {
                    if len == rules.long { 2 } else if (2 * len - rules.long).abs() <= 2 { 1 } else { 0 }
                } else if corner || (rules.short..=rules.most).contains(&len) {
                    2
                } else {
                    0
                };
                let clear = kind != Kind::New || off(y) >= rules.apart;
                let roomy = !rules.up || !both_new || len >= 2 * rules.short;
                out.push((usual * 4 + 2 * roomy as u8 + clear as u8, (numbers.next() >> 40) as u32, y, kind));
            }
            out.sort_unstable();
            out.into_iter().map(|t| (t.2, t.3)).collect()
        };
        let mut path: Vec<(i32, Kind)> = vec![(start, kind)];
        let mut stack: Vec<Vec<(i32, Kind)>> = vec![tries(&path, numbers)];
        let mut budget = budget;
        let found = loop {
            let Some(options) = stack.last_mut() else { break false };
            match options.pop() {
                Some((y, kind)) => {
                    path.push((y, kind));
                    if kind == Kind::End {
                        break true;
                    }
                    if budget == 0 {
                        break false;
                    }
                    budget -= 1;
                    let next = tries(&path, numbers);
                    stack.push(next);
                }
                None => {
                    stack.pop();
                    path.pop();
                }
            }
        };
        if !found {
            continue;
        }
        let mut joints: Vec<i32> = path.iter().filter(|p| matches!(p.1, Kind::Kept | Kind::New)).map(|p| frame.norm(p.0)).collect();
        let mut new: Vec<i32> = path.iter().filter(|p| p.1 == Kind::New).map(|p| frame.norm(p.0)).collect();
        joints.sort_unstable();
        joints.dedup();
        new.sort_unstable();
        return Some(Course { joints, new });
    }
    None
}

/// A course that keeps the lengths and none of the staggers' rules: the
/// joints `kept` and a joint wherever a brick would be longer than the
/// usual length. For a band too short for the rules, which is not met in
/// the sizes the editor offers.
fn plain(frame: &Frame, rules: &Rules, kept: &[i32]) -> Course {
    let mut joints: Vec<i32> = kept.to_vec();
    let mut x = if frame.wrap { 0 } else { rules.long };
    while x < frame.w - if frame.wrap { rules.least } else { rules.least + 1 } {
        if !joints.iter().any(|j| (j - x).abs() < rules.least) {
            joints.push(x);
        }
        x += rules.long;
    }
    joints.sort_unstable();
    Course { joints, new: Vec::new() }
}

/// The corner bricks of course `k` round a box, one at each corner: from
/// `a` to `b` round the strip, its long side on the face before the corner
/// and its end on the face after it in even courses, and the other way
/// round in odd ones, as a wall's corners are bonded. The end is half a
/// brick and the long side about a brick, each chosen so that neither end
/// stands on a joint under it.
fn corner_bricks(frame: &Frame, rules: &Rules, k: usize, below: &[i32], numbers: &mut Numbers) -> Option<Vec<(i32, i32)>> {
    let half = ((rules.long - rules.mortar) / 2).max(2);
    let free = |x: i32| k == 0 || below.binary_search(&frame.norm(x)).is_err();
    let clear = |x: i32| below.iter().all(|b| { let d = (frame.norm(x) - b).abs(); d.min(frame.w - d) >= rules.apart });
    let mut bricks = Vec::new();
    for c in &frame.corners {
        let mut options: Vec<(u8, u32, i32, i32)> = Vec::new();
        for end in [half, half + 1] {
            let longs: Vec<i32> = if rules.fixed { vec![rules.long, rules.long - 1, rules.long + 1, rules.long - 2, rules.long + 2] } else { (rules.short.max(end + 2)..=rules.most).collect() };
            for long in longs {
                let (a, b) = if k % 2 == 0 { (c - long + 1, c + end) } else { (c - end + 1, c + long) };
                if !free(a) || !free(b) {
                    continue;
                }
                let usual = if rules.fixed { (long == rules.long) as u8 * 2 + (end == half) as u8 } else { 0 };
                options.push((usual * 2 + (clear(a) && clear(b)) as u8, (numbers.next() >> 40) as u32, a, b));
            }
        }
        let best = options.into_iter().max()?;
        bricks.push((best.2, best.3));
    }
    Some(bricks)
}

/// For each tile of a frame the brick it is part of: rows from the frame's
/// first line, a course more above its last for the lines' steps.
struct Grid {
    w: i32,
    y0: i32,
    h: i32,
    wrap: bool,
    at: Vec<u32>,
}

impl Grid {
    fn new(frame: &Frame, bricks: &[[i32; 4]]) -> Grid {
        let y0 = frame.lines[0];
        let h = frame.lines.last().unwrap() - y0 + 2;
        let mut grid = Grid { w: frame.w, y0, h, wrap: frame.wrap, at: vec![NONE; (frame.w * h) as usize] };
        for (n, b) in bricks.iter().enumerate() {
            for y in b[1]..b[3] {
                for x in b[0]..b[2] {
                    if let Some(k) = grid.index(x, y) {
                        grid.at[k] = n as u32;
                    }
                }
            }
        }
        grid
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let x = if self.wrap { x.rem_euclid(self.w) } else { x };
        let y = y - self.y0;
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    /// The brick at column `x` and height `y` (a place, not counted from the bottom).
    fn at_height(&self, x: i32, y: i32) -> u32 {
        self.index(x, y).map_or(NONE, |k| self.at[k])
    }

    /// Each brick's number, 1 to 6: its own from the seed, unless a brick
    /// beside, above or below it numbered already has it, so that with no
    /// mortar two bricks that touch are told apart.
    fn shades(&self, bricks: &[[i32; 4]], seed: u64) -> Vec<u8> {
        let mut shades: Vec<u8> = vec![0; bricks.len()];
        for (n, b) in bricks.iter().enumerate() {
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
