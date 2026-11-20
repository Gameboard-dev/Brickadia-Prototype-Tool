//! The Landscape's running water: what water a place is beside ([`Wet`],
//! [`Flow`]) and the streams and falls that join its ponds ([`Waters`]).
//! Where water stands and drains away is `spill` in `grass.rs`. (Moved
//! out of `grass.rs` by concern, 2026-11-20.)

use super::*;

/// What water a place is beside.
pub(super) struct Wet {
    /// the level the water stands at
    pub(super) level: f64,
    /// when that water is a stream's, how far the place is from the middle of it
    pub(super) by: Option<f64>,
    /// The level water comes down onto the place from: that of the reach
    /// above, where the place is in a stream's channel and is the first
    /// of a lower reach, and `level` anywhere else.
    pub(super) over: f64,
    /// how far the place is from where falling water lands, if that is near
    pub(super) foot: Option<f64>,
    /// whether the place is on or beside falling water: bare rock
    pub(super) face: bool,
}

/// One place along a stream.
#[derive(Clone, Copy)]
pub(super) struct Flow {
    pub(super) at: DVec3,
    /// the level of the water here
    pub(super) level: f64,
    /// the level of the water at the place before: what comes down here comes from there
    pub(super) from: f64,
    /// whether a fall lands here: the last place of a run of drops that is three cells or more in all
    pub(super) foot: bool,
}

/// How far a stream's water reaches to each side of its middle.
///
/// It was 3.0, five or six cells of water across, when the soil was balls
/// on a grid 2.4 apart and a narrower channel closed over. The soil is a
/// column under each cell now, and a channel three cells across stays
/// open: a stream to step over, where the wider one was a canal.
pub(super) const STREAM_WIDE: f64 = 1.7;

/// How far a lawn's streams reach to each side of their middles: as they
/// were, [`STREAM_WIDE`], times its River width ([`Grass::river`]).
pub fn stream_wide(grass: &Grass) -> f64 {
    STREAM_WIDE * grass.clamped().river as f64 / 100.0
}

/// How much a stream's water drops from one place to the next before the
/// drop is a fall: bare rock about it, and white water where a run of
/// such drops lands if they are [`LANDS`] in all.
pub(super) const FALLS: f64 = 2.0;
/// See [`FALLS`].
pub(super) const LANDS: f64 = 3.0;

/// Where water stands in a patch of grass that has raised ponds, and the
/// streams and falls that run down from them.
///
/// The rule. The ground is flooded from the edge of the patch inwards
/// (priority flood: Barnes, Lehman and Mulla 2014,
/// https://arxiv.org/abs/1511.04463), which gives every place the height
/// water would have to reach there before it ran off the patch: its spill
/// height. A hollow is the places lying under their spill height that
/// touch one another. Water stands in a hollow as far below its rim as it
/// stands below the lawn in a pond, so a hollow whose rim is on raised
/// ground holds its water higher than the lawn's ponds do, each at the
/// level its own rim gives it, and none of them can overflow. Asked which
/// pond is at which level, the answer is read off the ground the user
/// sculpted and never typed.
///
/// (Every raised pond stood at one height, that of the lowest of them, so
/// that there were two levels and no more. A hollow on a much higher
/// hill then held a puddle at the bottom of a deep pit, or nothing.)
///
/// A stream leaves each raised pond for the nearest water that stands
/// lower, the lawn's own or another raised pond's, by the cheapest way
/// over the ground (Dijkstra's), where a step costs its length and three
/// times as much again for each cell the ground there stands above the
/// pond's water: it goes round a rise sooner than through it. A way that
/// would have to climb over ground higher than the pond's own rim is no
/// way downhill, and that pond has no stream.
///
/// The water's level starts at the pond's and at each cell of the
/// stream's length is the lower of what it was and what the ground there
/// allows, in whole cells: flat reaches with a step down between them,
/// never a rise. The alternative, water sloping with the ground, cannot
/// be built of bricks with level tops. On gentle ground the water lies in
/// a channel, half a cell or more under the lower of its banks here and
/// for two cells on. Where the ground falls away by four fifths of a cell
/// or more for each cell along, it lies on the ground: level with the
/// soil to each side of it, so that it is seen from the side and not
/// hidden in a trench down the face. Each place's water reaches up to the
/// level of the place before (`Flow::from`), so the stream is one piece
/// of water from the pond it leaves to the water it reaches: where the
/// ground is a cliff that piece is a sheet standing against the face,
/// which is the waterfall. Nothing else makes one, and so a stream that
/// meets a cliff part way down becomes a fall there and a stream again
/// below it.
///
/// The flood is on a grid of places 2.4 cells apart, which is the grid
/// the soil was laid on when it was fitted. It is kept, though the soil
/// is now laid cell by cell: a flood of every cell would be six times the
/// work for water whose level is a whole number either way.
#[derive(Clone)]
pub(super) struct Waters {
    pub(super) lo: DVec3,
    pub(super) step: f64,
    pub(super) nx: usize,
    pub(super) ny: usize,
    /// which raised pond a place is in or beside: one more than its number in `ponds`, and 0 for none
    pub(super) pond: Vec<u16>,
    /// the level each raised pond's water stands at
    pub(super) ponds: Vec<f64>,
    pub(super) lower: f64,
    /// the stream's place nearest each cell of the grid, if one is near
    pub(super) near: Vec<u32>,
    /// the streams, a cell apart along their lengths
    pub(super) stream: Vec<Flow>,
    /// how far a stream's water reaches to each side of its middle: [`STREAM_WIDE`] times the lawn's River width
    pub(super) wide: f64,
    /// What the flood was made from, kept for the next: whether the lawn
    /// covers each place of the grid, how high the sculpted ground is
    /// there, and how far inside the outline the place is where the
    /// ground slopes down at the edge (see `Made::far`). Empty where there
    /// was no flood.
    pub(super) inside: Vec<bool>,
    pub(super) lifted: Vec<f64>,
    pub(super) far: Vec<f32>,
}

impl Waters {
    /// Whether the water stands and runs where `other`'s does: all that
    /// a cell's ground is worked out from, which the samples the flood
    /// was made from are not.
    pub(super) fn same_water(&self, other: &Waters) -> bool {
        let bits = |v: DVec3| v.to_array().map(f64::to_bits);
        let levels = |levels: &[f64]| levels.iter().map(|level| level.to_bits()).collect::<Vec<u64>>();
        bits(self.lo) == bits(other.lo) && self.step.to_bits() == other.step.to_bits() && (self.nx, self.ny) == (other.nx, other.ny) && self.pond == other.pond && levels(&self.ponds) == levels(&other.ponds) && self.lower.to_bits() == other.lower.to_bits() && self.wide.to_bits() == other.wide.to_bits() && self.near == other.near
            && self.stream.len() == other.stream.len() && self.stream.iter().zip(&other.stream).all(|(a, b)| bits(a.at) == bits(b.at) && a.level.to_bits() == b.level.to_bits() && a.from.to_bits() == b.from.to_bits() && a.foot == b.foot)
    }

    /// Water at one level and no more: every pond at `lower`, and no stream.
    pub(super) fn still(lower: f64, lo: DVec3, step: f64) -> Waters {
        Waters { lo, step, nx: 0, ny: 0, pond: Vec::new(), ponds: Vec::new(), lower, near: Vec::new(), stream: Vec::new(), wide: STREAM_WIDE, inside: Vec::new(), lifted: Vec::new(), far: Vec::new() }
    }

    /// Whether a lawn with this lay has a flood made of it, on a grid of
    /// `nx` by `ny` places: only one with raised ponds.
    /// (A patch past six hundred cells square keeps one level: the flood is a grid of the whole patch in memory.)
    pub(super) fn floods(lay: &Lay, nx: usize, ny: usize) -> bool {
        lay.levels >= 2 && nx * ny <= 400_000
    }

    pub(super) fn cell(&self, p: DVec3) -> Option<usize> {
        let (i, j) = (((p.x - self.lo.x) / self.step).round(), ((p.y - self.lo.y) / self.step).round());
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.nx && (j as usize) < self.ny).then(|| j as usize * self.nx + i as usize)
    }

    /// The stream beside a place: how far its middle, the place of it
    /// that is nearest, and how far off the nearest foot of a fall is
    /// and the nearest place the water falls at.
    pub(super) fn beside(&self, p: DVec3) -> Option<(f64, Flow, [Option<f64>; 2])> {
        let k = *self.near.get(self.cell(p)?)? as usize;
        if k >= self.stream.len() {
            return None;
        }
        let about = k.saturating_sub(5)..(k + 6).min(self.stream.len());
        let far = |n: usize| (self.stream[n].at - p).truncate().length();
        let nearest = about.clone().map(|n| (far(n), n)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let foot = about.clone().filter(|n| self.stream[*n].foot).map(far).min_by(|a, b| a.total_cmp(b));
        let fall = about.filter(|n| self.stream[*n].from - self.stream[*n].level >= FALLS).map(far).min_by(|a, b| a.total_cmp(b));
        Some((nearest.0, self.stream[nearest.1], [foot, fall]))
    }

    /// The ground at a place with the streams' channels cut into it: a
    /// bed [`BED_UNDER`] the water, two cells wide (and as much wider as
    /// the stream is), and banks that rise to the ground as it was over
    /// the next cell and a half, or over more where the cut is deep.
    pub(super) fn ground(&self, p: DVec3, was: f64) -> f64 {
        match self.beside(p) {
            Some((far, flow, _)) if was > flow.level - BED_UNDER => {
                let deep = was - flow.level + BED_UNDER;
                let t = ((far - (self.wide - (STREAM_WIDE - 1.0))) / (0.6 * deep).max(1.5)).clamp(0.0, 1.0);
                flow.level - BED_UNDER + deep * t * t * (3.0 - 2.0 * t)
            }
            _ => was,
        }
    }

    /// The water a place is beside, given the ground there as it was sculpted.
    pub(super) fn level(&self, p: DVec3, was: f64) -> Wet {
        let pond = match self.cell(p).map(|c| self.pond[c]) {
            Some(raised) if raised > 0 => self.ponds[raised as usize - 1],
            _ => self.lower,
        };
        let Some((far, flow, [foot, fall])) = self.beside(p) else { return Wet { level: pond, by: None, over: pond, foot: None, face: false } };
        let foot = foot.filter(|far| *far < 3.6);
        if far < 5.0 + (self.wide - STREAM_WIDE) && was + 1.0 >= pond {
            let over = if far < self.wide { flow.from } else { flow.level };
            // (Rock for six cells round wherever the water falls, the channel's bed and its banks: sand does not lie on a face. Six, because ground within five of a stream and low beside it is sand, and at four a strip of sand was left down each side of the fall.)
            return Wet { level: flow.level, by: Some(far), over, foot, face: fall.is_some_and(|far| far < 6.5) };
        }
        // (in a pond, the pond's water: and where a stream comes down into it, what comes down)
        let lands = flow.level == pond && far < self.wide;
        Wet { level: pond, by: None, over: if lands { flow.from } else { pond }, foot: foot.filter(|_| flow.level == pond), face: false }
    }

    /// The water of a lawn with raised ponds, from the grid's samples:
    /// `inside`, whether the lawn covers each place, and `high`, how high
    /// the sculpted ground is at each it covers (0 at the others). `lifted`
    /// is the sculpted ground anywhere, for the banks of a stream.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn found(lower: f64, wide: f64, inside: &[bool], high: &[f64], lifted: &dyn Fn(DVec3) -> f64, lo: DVec3, step: f64, nx: usize, ny: usize, seed: u32) -> Waters {
        use std::{cmp::Reverse, collections::BinaryHeap};
        let mut waters = Waters { wide, ..Waters::still(lower, lo, step) };
        let at = |c: usize| DVec3::new(lo.x + (c % nx) as f64 * step, lo.y + (c / nx) as f64 * step, 0.0);
        let around = |c: usize| {
            let (i, j) = ((c % nx) as i64, (c / nx) as i64);
            [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)].into_iter().map(move |(di, dj)| (i + di, j + dj)).map(move |(i, j)| (i >= 0 && j >= 0 && i < nx as i64 && j < ny as i64).then(|| j as usize * nx + i as usize))
        };
        // (heights as whole numbers, a thousandth of a cell, for the heap to order)
        let key = |h: f64| (h * 1024.0).round() as i64;
        // the flood, from the edge of the patch inwards
        let mut fill = vec![f64::NAN; nx * ny];
        let mut heap = BinaryHeap::new();
        for c in (0..nx * ny).filter(|c| inside[*c]) {
            if around(c).any(|n| n.is_none_or(|n| !inside[n])) {
                fill[c] = high[c];
                heap.push(Reverse((key(high[c]), c)));
            }
        }
        while let Some(Reverse((_, c))) = heap.pop() {
            for n in around(c).flatten() {
                if inside[n] && fill[n].is_nan() {
                    fill[n] = high[n].max(fill[c]);
                    heap.push(Reverse((key(fill[n]), n)));
                }
            }
        }
        // the hollows, and of them the raised ones deep enough to hold water: each with the level its water stands at
        let (mut hollow, mut raised) = (vec![u32::MAX; nx * ny], Vec::<(f64, u32)>::new());
        let mut hollows = 0;
        for c in 0..nx * ny {
            if !inside[c] || hollow[c] != u32::MAX || fill[c] - high[c] <= 0.05 {
                continue;
            }
            let (mut stack, mut deep) = (vec![c], 0.0f64);
            hollow[c] = hollows;
            while let Some(c) = stack.pop() {
                deep = deep.max(fill[c] - high[c]);
                for n in around(c).flatten() {
                    if inside[n] && hollow[n] == u32::MAX && fill[n] - high[n] > 0.05 {
                        hollow[n] = hollows;
                        stack.push(n);
                    }
                }
            }
            let own = (fill[c] + lower).floor();
            // (as many as a place of the grid can be numbered among)
            if deep > 1.0 - lower && own > lower + 1.5 && raised.len() < u16::MAX as usize - 1 {
                raised.push((own, hollows));
            }
            hollows += 1;
        }
        waters.nx = nx;
        waters.ny = ny;
        waters.pond = vec![0; nx * ny];
        waters.near = vec![u32::MAX; nx * ny];
        if raised.is_empty() {
            return waters;
        }
        waters.ponds = raised.iter().map(|pond| pond.0).collect();
        // each raised hollow and its banks, three cells of the grid out but not over its rim and down the far side
        let number: std::collections::HashMap<u32, u16> = raised.iter().enumerate().map(|(n, pond)| (pond.1, n as u16 + 1)).collect();
        let mut edge: Vec<usize> = Vec::new();
        for c in 0..nx * ny {
            if let Some(n) = number.get(&hollow[c]) {
                waters.pond[c] = *n;
                edge.push(c);
            }
        }
        for _ in 0..3 {
            let mut next = Vec::new();
            for c in edge {
                for n in around(c).flatten() {
                    if inside[n] && waters.pond[n] == 0 && fill[n] >= fill[c] - 0.05 {
                        waters.pond[n] = waters.pond[c];
                        fill[n] = fill[n].min(fill[c] + 0.04);
                        next.push(n);
                    }
                }
            }
            edge = next;
        }
        // the level of the water standing at a place of the grid, if any does: a raised pond's in its own hollow, the lawn's anywhere that is no raised pond's
        let ponds = waters.ponds.clone();
        let belongs = waters.pond.clone();
        let standing = |c: usize| {
            if !inside[c] {
                None
            } else if belongs[c] > 0 {
                let level = ponds[belongs[c] as usize - 1];
                (number.get(&hollow[c]) == Some(&belongs[c]) && high[c] + 1.0 < level).then_some(level)
            } else {
                (high[c] + 1.0 < lower).then_some(lower)
            }
        };
        // the streams: at most twelve, each a search of the whole grid
        let mut near = vec![f32::MAX; nx * ny];
        for (pond, &(own, which)) in raised.iter().enumerate().take(12) {
            let mine = pond as u16 + 1;
            let (mut cost, mut from) = (vec![f64::MAX; nx * ny], vec![u32::MAX; nx * ny]);
            let mut heap = BinaryHeap::new();
            let mut rim = f64::MIN;
            for c in (0..nx * ny).filter(|c| hollow[*c] == which) {
                rim = rim.max(fill[c]);
                if high[c] + 1.0 < own {
                    cost[c] = 0.0;
                    heap.push(Reverse((0i64, c)));
                }
            }
            let mut end = None;
            while let Some(Reverse((k, c))) = heap.pop() {
                if k > key(cost[c]) {
                    continue;
                }
                // (water that stands lower, and is not this pond's own)
                if belongs[c] != mine && standing(c).is_some_and(|level| level < own - 0.5) {
                    end = Some(c);
                    break;
                }
                for n in around(c).flatten().filter(|n| inside[*n]) {
                    let long = if n % nx != c % nx && n / nx != c / nx { step * std::f64::consts::SQRT_2 } else { step };
                    let to = cost[c] + long * (1.0 + 3.0 * (high[n] - own).max(0.0));
                    if key(to) < key(cost[n]) {
                        cost[n] = to;
                        from[n] = c as u32;
                        heap.push(Reverse((key(to), n)));
                    }
                }
            }
            let Some(mut c) = end else { continue };
            let reached = standing(c).unwrap_or(lower);
            let mut way = vec![at(c)];
            let mut top = high[c];
            while from[c] != u32::MAX {
                c = from[c] as usize;
                top = top.max(high[c]);
                way.push(at(c));
            }
            // no way that does not climb over more than its own rim: no stream
            if top > rim + 1.0 || way.len() < 2 {
                continue;
            }
            way.reverse();
            for _ in 0..2 {
                let was = way.clone();
                for i in 1..way.len() - 1 {
                    way[i] = (was[i - 1] + was[i] * 2.0 + was[i + 1]) / 4.0;
                }
            }
            // along it a cell at a time, wandering to each side by the seed, most in its middle and not at all at its ends
            let lengths: Vec<f64> = std::iter::once(0.0).chain(way.windows(2).scan(0.0, |sum, w| { *sum += (w[1] - w[0]).length(); Some(*sum) })).collect();
            let long = *lengths.last().unwrap();
            let (phase, swing) = (hash(which as i32, 0, 9, seed) * TAU, (long / 10.0).min(2.4));
            let mut leg = 0;
            let mut places: Vec<(DVec3, f64)> = Vec::new();
            for n in 0..=long.floor() as usize {
                let s = (n as f64).min(long);
                while leg + 2 < way.len() && lengths[leg + 1] < s {
                    leg += 1;
                }
                let (a, b) = (way[leg], way[leg + 1]);
                let along = (b - a).normalize_or_zero();
                let across = DVec3::new(-along.y, along.x, 0.0);
                let p = a.lerp(b, ((s - lengths[leg]) / (lengths[leg + 1] - lengths[leg]).max(1e-9)).clamp(0.0, 1.0)) + across * swing * (std::f64::consts::PI * s / long).sin() * (phase + s * TAU / 28.0).sin();
                // (the lower of its two banks, so that it stands above neither)
                let bank = [-1.8, -0.9, 0.0, 0.9, 1.8].iter().map(|side| lifted(p + across * *side * (wide / STREAM_WIDE))).fold(f64::MAX, f64::min);
                places.push((p, bank));
            }
            let first = waters.stream.len();
            let mut level = own;
            let steep: Vec<bool> = (0..places.len()).map(|n| (places[n.saturating_sub(1)].1 - places[(n + 1).min(places.len() - 1)].1) / 2.0 >= 0.8).collect();
            for (n, &(p, bank)) in places.iter().enumerate() {
                let before = level;
                // (Still at the pond's own level until it is out through the rim. From there, on gentle ground under its banks here and for two cells on, as far as the ground stays gentle: a cell of water takes the level of the place on the stream nearest it, which may be a little upstream of it. On steep ground level with the soil beside it: see `Waters`.)
                if !waters.cell(p).is_some_and(|c| waters.pond[c] == mine) {
                    let allowed = if steep[n] { (bank + SOIL_OVER).round() } else { ((n..(n + 3).min(places.len())).take_while(|m| !steep[*m]).map(|m| places[m].1).fold(f64::MAX, f64::min) - 0.5).floor() };
                    level = level.min(allowed).max(reached);
                }
                let k = waters.stream.len() as u32;
                waters.stream.push(Flow { at: p, level, from: before, foot: false });
                let reach = (16.0 / step).ceil() as i64;
                let (ci, cj) = (((p.x - lo.x) / step).round() as i64, ((p.y - lo.y) / step).round() as i64);
                for j in (cj - reach).max(0)..=(cj + reach).min(ny as i64 - 1) {
                    for i in (ci - reach).max(0)..=(ci + reach).min(nx as i64 - 1) {
                        let c = j as usize * nx + i as usize;
                        let far = (at(c) - p).length() as f32;
                        if far < 16.0 && far < near[c] {
                            near[c] = far;
                            waters.near[c] = k;
                        }
                    }
                }
            }
            // Where falls land: the last place of each run of places the
            // water drops at, if one of the drops is a fall and the run
            // comes down far enough in all. (A run and not a single drop:
            // down a face at 60 degrees the water drops two cells, two
            // cells, one cell, and that is one fall landing once.)
            let (mut top, mut fell) = (None, false);
            for n in first..waters.stream.len() {
                let flow = waters.stream[n];
                let drop = flow.from - flow.level;
                if drop >= 1.0 {
                    top.get_or_insert(flow.from);
                    fell |= drop >= FALLS;
                }
                if n + 1 == waters.stream.len() || waters.stream[n + 1].level > flow.level - 1.0 {
                    if let Some(from) = top.take() {
                        waters.stream[n].foot = fell && from - flow.level >= LANDS;
                    }
                    fell = false;
                }
            }
            // (a gap in the numbering, so that one stream's places are not taken for the next's)
            for _ in 0..12 {
                waters.stream.push(Flow { at: DVec3::splat(f64::MAX / 4.0), level: lower, from: lower, foot: false });
            }
        }
        waters
    }
}
