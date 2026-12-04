//! The Landscape's water: what water a place is beside ([`Wet`],
//! [`Flow`]), the streams and falls that join its ponds ([`Waters`]),
//! where water stands and drains away ([`spill`]) and the bricks of what
//! stands ([`pooled`]). (Moved out of `grass.rs` by concern, 2026-11-20.)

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

/// How wide water must be to be a pond's and not a river's (see
/// [`deepened`]), in cells: the widest Randomize's river is at this River
/// width, and three cells more. Its bed is level out to within two cells of
/// the reach of the touches that lay it, which is a cell and 3.5 for each
/// 100% (`land::RIVER_REACH`), and its water a cell or two wider than the
/// bed: 7 cells for each 100% and a cell or two, 10 at 150% (seeds 1 to 6
/// of a lawn 180 by 120). A pond is rounder and wider than that, and a
/// stream from a raised pond narrower. Since 2026-11-22 the river is laid
/// as wide as its landscape's size and the press's seed say
/// (`land::drawn`): the seed is the landscape's ([`Grass::landscape`]), and
/// `cells` how many the landscape covers.
pub(super) fn narrow_water(grass: &Grass, cells: f64) -> f64 {
    let river = if grass.landscape == 0 { grass.river.max(RIVER.0) as f64 / 100.0 * crate::grass::grown_by(cells) } else { super::land::drawn(grass, grass.landscape, cells).0 };
    // (three cells more and not four: a pool by the edge whose river is its sill alone stands a cell lower, over the sill, and its middle was fifteen cells from its shore against the 15.1 that four gave, so it was dug as a river; seed 1, 2026-11-23. The river's own water is a cell or two wider than its bed, so three still keeps the widest river's middle under the mark.)
    7.0 * river + 3.0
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
                flow.level - BED_UNDER + deep * noise::ease(t)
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
                // (a cell deeper than the lawn's water needs to stand at all: water open to the edge stands a cell under the lawn's (see
                // `spill`, which runs after this), as Randomize's pool does with its river, and a stream that ended where the lawn's water
                // would have stood ended a few cells short of the pool, a strip of land between them; the user, 2026-11-24)
                (high[c] + 2.0 < lower).then_some(lower)
            }
        };
        // the streams: at most twelve, each a search of the whole grid
        let mut near = vec![f32::MAX; nx * ny];
        // (None longer than three tenths of the landscape's breadth, and 80 cells at the least: a pond whose way down to lower water is longer
        // keeps its water, as a lake with no outlet does. A hollow dammed behind the fall's table on a landscape 1000 by 800 sent its stream 700
        // cells round along the edge to the river, the user, 2026-11-24: shorter hill-pond streams; "they run a long way round near the edge".)
        let longest = (0.3 * (inside.iter().filter(|b| **b).count() as f64).sqrt() * step).max(80.0);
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
            // no way that does not climb over more than its own rim: no stream; nor one too long
            if top > rim + 1.0 || way.len() < 2 || way.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f64>() > longest {
                continue;
            }
            way.reverse();
            for _ in 0..2 {
                let was = way.clone();
                for i in 1..way.len() - 1 {
                    way[i] = (was[i - 1] + was[i] * 2.0 + was[i + 1]) / 4.0;
                }
            }
            // (Along it a cell at a time, wandering to each side by the meander a river winds by (`noise::meander`, a bend about every 14
            // cells), most in its middle and not at all at its ends. It was a sine of its own, every bend the same, 28 cells a wave.)
            let lengths: Vec<f64> = std::iter::once(0.0).chain(way.windows(2).scan(0.0, |sum, w| { *sum += (w[1] - w[0]).length(); Some(*sum) })).collect();
            let long = *lengths.last().unwrap();
            let swing = (long / 10.0).min(2.4);
            let mut leg = 0;
            let straight: Vec<(DVec3, DVec3)> = (0..=long.floor() as usize)
                .map(|n| {
                    let s = (n as f64).min(long);
                    while leg + 2 < way.len() && lengths[leg + 1] < s {
                        leg += 1;
                    }
                    let (a, b) = (way[leg], way[leg + 1]);
                    let along = (b - a).normalize_or_zero();
                    (a.lerp(b, ((s - lengths[leg]) / (lengths[leg + 1] - lengths[leg]).max(1e-9)).clamp(0.0, 1.0)), DVec3::new(-along.y, along.x, 0.0))
                })
                .collect();
            // (Only on gentle ground: within three cells of a place where the ground under the unbent way falls more than about half a cell
            // a cell, it does not wander, and goes straight down the slope as water does where it is steep; meanders are a lowland river's
            // (<https://en.wikipedia.org/wiki/Meander>). Wandering there took the stream off the notch it cuts through a table's lip,
            // whose sides are then its banks, and its water fell a cell before the edge.)
            let under: Vec<f64> = straight.iter().map(|(p, _)| lifted(*p)).collect();
            let fall: Vec<f64> = (0..under.len()).map(|n| under[n.saturating_sub(1)..(n + 2).min(under.len())].windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0, f64::max)).collect();
            let mut places: Vec<(DVec3, f64)> = Vec::new();
            for (n, &(on, across)) in straight.iter().enumerate() {
                let s = (n as f64).min(long);
                let steep = fall[n.saturating_sub(3)..(n + 4).min(fall.len())].iter().fold(0.0, |a: f64, b| a.max(*b));
                let p = on + across * swing * 4.0 * (s / long) * (1.0 - s / long) * 1.5 * noise::meander(s, 14.0, which, seed) * (1.0 - noise::smoothstep(0.3, 0.6, steep));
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

/// A cell [`spill`] changed, as it was before: its number in the table,
/// its soil's top, its water's level and top, its flags, its skin and
/// whether it was covered.
#[derive(Clone, Copy)]
pub(super) struct Spilled {
    pub(super) c: u32,
    pub(super) top: i32,
    pub(super) level: i32,
    pub(super) over: i32,
    pub(super) flags: u8,
    pub(super) skin: u8,
}

/// The water [`spill`] laid outside the outline, on the bank or falling off
/// it, that no water inside the outline feeds once the plates are laid
/// (`plated`), put back as it was before the spill: dry. `outlined` says
/// whether a cell is inside the outline (see [`spill`]).
///
/// Why after the plates: they lay the ground inside the outline a block of
/// five cells by five at a time, and a block more than half of whose cells
/// hold water is water and the rest dry ground (`plated`). A pond's outflow
/// to the edge is laid cell by cell, as wide as a stream, and where it runs
/// a few cells across the corner of blocks, or the pond reaches toward the
/// edge in a finger narrower than a block, the plates lay it as grass,
/// while the fall from it down the bank, outside the outline, where the
/// ground is laid cell by cell, stayed: a fall with no river above it (the
/// user, 2026-11-23: "Waterfalls are being created where there is no
/// river"; 180 by 120 of seeds 3 and 5, as rough as a new lawn). Asking the
/// spill to lay its water as the plates will, block by block, would be the
/// plates' rules written twice.
///
/// Fed: joined to water inside the outline through water, two cells apart
/// at the most (a fall's sheet down a bank goes corner to corner, and the
/// sill at the outline may be a dry cell off its outflow). Only the cells
/// the spill changed are put back; the spill's list still has them, so the
/// next build puts them back as it does the rest. Where one is in a block
/// the plates laid (a bank wholly covered is plated too), what the plates
/// did is put back first and they are laid again, from `seed`, as the next
/// build does it.
pub(super) fn unfed_dried(made: &mut Ground, outlined: &dyn Fn(usize) -> bool, seed: u32) {
    let Some(spilled) = made.made.as_ref().map(|m| &m.spilled).filter(|s| !s.is_empty()) else { return };
    let n = made.n;
    let wet = |made: &Ground, c: usize| made.flags[c] & WET != 0;
    let marginal = |made: &Ground, c: usize| made.plated.kind.get(c).is_none_or(|k| *k == plated::MARGIN);
    let mut fed = vec![false; n[0] * n[1]];
    let mut front: Vec<usize> = (0..n[0] * n[1]).filter(|c| wet(made, *c) && outlined(*c)).collect();
    front.iter().for_each(|c| fed[*c] = true);
    while let Some(c) = front.pop() {
        let (i, j) = ((c % n[0]) as i64, (c / n[0]) as i64);
        for dj in -2i64..=2 {
            for di in -2i64..=2 {
                let (x, y) = (i + di, j + dj);
                if x < 0 || y < 0 || x >= n[0] as i64 || y >= n[1] as i64 {
                    continue;
                }
                let m = y as usize * n[0] + x as usize;
                if !fed[m] && wet(made, m) {
                    fed[m] = true;
                    front.push(m);
                }
            }
        }
    }
    let back: Vec<Spilled> = spilled.iter().copied().filter(|s| { let c = s.c as usize; wet(made, c) && !fed[c] && !outlined(c) }).collect();
    if back.is_empty() {
        return;
    }
    let replate = back.iter().any(|s| !marginal(made, s.c as usize));
    // (the plates put back as the next build puts them back: their water, flags and skins, then their tops)
    if replate {
        let plates = std::mem::take(&mut made.plated);
        for s in plates.undo.iter().rev() {
            let c = s.c as usize;
            (made.level[c], made.over[c], made.flags[c], made.skin[c]) = (s.level, s.over, s.flags, s.skin);
        }
        if plates.raw.len() == made.top.len() {
            made.top = plates.raw;
        }
    }
    for s in &back {
        let c = s.c as usize;
        (made.top[c], made.level[c], made.over[c], made.flags[c], made.skin[c]) = (s.top, s.level, s.over, s.flags, s.skin);
    }
    if replate {
        plated::lay_out(made, seed);
    }
}

/// A raised pond's water held in at its edge: a cell of a pond's water
/// (not a stream's, which runs) beside dry soil lower than the water is
/// made the pond's rim, its soil brought up to the water's top. The flood
/// that finds a raised pond's level is on a grid 2.4 cells apart
/// ([`Waters`]), and where a cliff stands within a step of the pond's
/// edge, a cell between them was given the pond's water with the foot of
/// the cliff beside it, water standing in the air (a lawn 80 by 60 from
/// Randomize, seed 3, under the table's fall). Made dry, its neighbours'
/// water would stand beside it in turn, and the pond drain away cell by
/// cell; a rim a cell wide holds it, as the ground the flood saw did.
/// Returns what it changed, as [`spill`] does.
pub(super) fn rimmed(made: &mut Ground) -> Vec<Spilled> {
    let n = made.n;
    let mut changed = Vec::new();
    for c in 0..n[0] * n[1] {
        if made.flags[c] & (WET | STREAM | COVERED) != (WET | COVERED) || made.over[c] != made.level[c] {
            continue;
        }
        let (i, j) = ((c % n[0]) as i64, (c / n[0]) as i64);
        let leaks = [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)].iter().any(|(di, dj)| {
            let (i, j) = (i + di, j + dj);
            if i < 0 || j < 0 || i >= n[0] as i64 || j >= n[1] as i64 {
                return false;
            }
            let m = j as usize * n[0] + i as usize;
            made.flags[m] & (WET | COVERED) == COVERED && made.top[m] < made.level[c]
        });
        if leaks {
            changed.push(Spilled { c: c as u32, top: made.top[c], level: made.level[c], over: made.over[c], flags: made.flags[c], skin: made.skin[c] });
            made.top[c] = made.level[c];
            made.flags[c] &= !(WET | POOL);
        }
    }
    changed
}

/// What a new lawn's River depth and Pond depth start at, and the most
/// either may be, in cells ([`Grass::river_depth`], [`Grass::pond_depth`]).
/// A player is 25 cells tall: a river 10 deep is to its waist and a pond
/// 16 to its chest, where Randomize dug water one to nine cells deep and a
/// stream's was one or two (the user, 2026-11-22: "the water depth
/// (compared to player size) is always really shallow"). 40 is the most
/// water may stand under the lawn ([`MOST_WATER`]), and half again a
/// player's height; 80 since 2026-11-22 (the user: water depth up to twice
/// as deep), three players, which Max depth must have room for. Randomize digs its water as deep as these say (the
/// user, 2026-11-22: it picked its own until then, and set the sliders).
pub const WATER_DEPTH: (i32, i32, i32) = (10, 16, 80);

/// Puts back the beds a ground's last build set (`list`, see
/// [`deepened`]), before the next is made from it; and says what each was
/// set to, to find the cells whose bed is other this time.
pub(super) fn undeepened(ground: &mut Ground, list: &[Deepened]) -> Vec<(u32, i32)> {
    let mut were = Vec::with_capacity(list.len());
    for d in list.iter().rev() {
        let c = d.c as usize;
        // (a plated ground's own tops are in `raw`: its `top` is its plates')
        were.push((d.c, ground.plated.raw.get(c).copied().unwrap_or(ground.top[c])));
        (ground.top[c], ground.high[c]) = (d.top, d.high);
        if !ground.hang.is_empty() {
            ground.hang[c] = d.hang;
        }
        if let Some(raw) = ground.plated.raw.get_mut(c) {
            *raw = d.top;
        }
    }
    were
}

/// What [`deepened`] changed of one cell, as it was before: put back before
/// the next build, as [`Spilled`] is, so that a ground made from one kept is
/// the ground made whole.
#[derive(Clone, Copy)]
pub(super) struct Deepened {
    pub(super) c: u32,
    pub(super) top: i32,
    pub(super) high: f64,
    pub(super) hang: i32,
}

/// How many cells in from its shore a pond's bed reaches the Pond depth,
/// and a river's the River depth. A stream is five cells of water across
/// at the least a plated style builds (`PLATE_RIVER`), three cells from its
/// shore to its middle, so a river reaches its depth there; a pond's bank
/// goes down over twice that, a bowl with a level floor where a river is a
/// channel. Steeper than the ground was dug where the depth is more than
/// the bank's width, which is what holds a pond 30 deep in a hollow 20
/// across: a bank no steeper than the brush's bowl (at most a cell down for
/// a cell across, near its rim) would reach 30 cells down only 30 cells
/// from the shore.
pub(super) const BANK: [f64; 2] = [3.0, 6.0];

/// The water of a lawn set as deep as its River depth and Pond depth say
/// (`depths`, 0 for one left as the ground was dug), by moving the bed of
/// every cell of water that stands level (not falling: a fall's cells reach
/// up to the level they fall from) up or down. The water's surface, and so
/// its shore, is where it was: only the bed moves. Run after [`spill`],
/// over the water as it finally stands.
///
/// How deep a cell is goes by how far it is from the shore (a [chamfer
/// distance](https://en.wikipedia.org/wiki/Distance_transform), 1 for a
/// cell of water beside dry ground or none): a cell beside the shore a
/// cell deep, and deeper by an equal step a cell further in until the
/// depth is reached [`BANK`] cells in. Not by how deep the ground was dug
/// there: a hollow dug as a shallow bowl is a deep pond all the same,
/// which is what a depth asked for means, and a slider at 3 makes the
/// deepest pond 3 deep.
///
/// Which water is a river's and which a pond's: a stream's (the cells
/// marked [`STREAM`]) is a river's; of the rest, water too narrow to hold
/// a disc `narrow` cells across is a river's, and the rest a pond's (a
/// [morphological opening](https://en.wikipedia.org/wiki/Opening_(morphology))
/// of the water by that disc). So Randomize's river, a chain of hollows at
/// the lawn's level that runs out of a pond, is a river's from where it
/// leaves the pond, and the pond's middle is not.
///
/// `least` is the lowest a bed's top may be (on the cell over the
/// landscape's foot, and no deeper than Max depth); a floating island's
/// rock reaches at least four cells under the bed, as the rows lay it.
pub(super) fn deepened(made: &mut Ground, floor: i32, depths: [i32; 2], narrow: f64, least: i32) -> Vec<Deepened> {
    let mut changed = Vec::new();
    if depths == [0, 0] {
        return changed;
    }
    let n = made.n;
    let cells = n[0] * n[1];
    let level = |made: &Ground, c: usize| made.flags[c] & (WET | COVERED) == (WET | COVERED) && made.over[c] == made.level[c];
    let wet: Vec<bool> = (0..cells).map(|c| level(made, c)).collect();
    if !wet.iter().any(|w| *w) {
        return changed;
    }
    // How far each cell of water is from the shore: a chamfer distance of
    // two passes, a step along a row or column 1 and one along a diagonal
    // 1.4 (Borgefors 1986), from 0 at every cell that is not water and
    // past the table's edge.
    // (`past`, what the cells past the table's edge are)
    let distance = |sources: &dyn Fn(usize) -> bool, past: f32| {
        let mut d: Vec<f32> = (0..cells).map(|c| if sources(c) { 0.0 } else { f32::INFINITY }).collect();
        let at = |d: &[f32], i: i64, j: i64| if i < 0 || j < 0 || i >= n[0] as i64 || j >= n[1] as i64 { past } else { d[j as usize * n[0] + i as usize] };
        for pass in 0..2 {
            for jj in 0..n[1] as i64 {
                for ii in 0..n[0] as i64 {
                    let (i, j, s) = if pass == 0 { (ii, jj, -1) } else { (n[0] as i64 - 1 - ii, n[1] as i64 - 1 - jj, 1) };
                    let c = j as usize * n[0] + i as usize;
                    if d[c] == 0.0 {
                        continue;
                    }
                    let best = (at(&d, i + s, j) + 1.0).min(at(&d, i, j + s) + 1.0).min(at(&d, i + s, j + s) + 1.4).min(at(&d, i - s, j + s) + 1.4);
                    d[c] = d[c].min(best);
                }
            }
        }
        d
    };
    let shore = distance(&|c| !wet[c], 0.0);
    // the pond's water: within the disc's reach of a cell at least that far from the shore
    let half = (narrow / 2.0) as f32;
    let core = distance(&|c| wet[c] && shore[c] >= half, f32::INFINITY);
    for c in (0..cells).filter(|c| wet[*c]) {
        let pond = made.flags[c] & STREAM == 0 && core[c] < half;
        let (depth, bank) = if pond { (depths[1], BANK[1]) } else { (depths[0], BANK[0]) };
        if depth == 0 {
            continue;
        }
        // (a cell deep at the shore, `depth` at `bank` cells in, and as deep from there)
        let deep = profile::ramp(shore[c] as f64 - 1.0, bank - 1.0, 1.0, depth as f64).round() as i32;
        let top = (made.level[c] - deep.max(1)).max(least);
        if top == made.top[c] {
            continue;
        }
        let hang = made.hang.get(c).copied().unwrap_or(i32::MAX);
        changed.push(Deepened { c: c as u32, top: made.top[c], high: made.high[c], hang });
        made.top[c] = top;
        made.high[c] = (top - floor) as f64 - SOIL_OVER;
        if hang != i32::MAX {
            made.hang[c] = hang.min((top - 4).div_euclid(2) * 2);
        }
    }
    changed
}


/// How high over its water a shore [`Grass::shore`] cells wide reaches,
/// in cells: a beach rises gently, three tenths of a cell for each cell
/// across, so the usual four reach 1.2 over the water, as the sand always
/// did. Without the rise a wider shore would stop where a bank climbs 1.2
/// over the water, and be no wider on any slope.
pub(super) fn shore_rise(shore: i32) -> f64 {
    1.2 * (shore as f64 / 4.0)
}

/// The fewest cells of water inside the outline a hollow open to the edge
/// must hold to stand and fall over its rim (see [`spill`]): a disc five
/// cells across, the narrowest river a plated landscape lays.
const LEAST_SPILLING: usize = 20;

/// The lawn's own water in hollows open to the landscape's edge, which
/// drains away (see [`DRAIN`]), standing instead at the lowest point of
/// each hollow's rim, and running over the rim there and down to the
/// landscape's foot as a fall (the user, 2026-11-20: a pond dug at the edge
/// "is created cut off by the edge of the landscape, and it becomes grass
/// surrounded by pond edges ... it should create waterfalls instead at the
/// edge of the landscape"; the user chose the level, the rim's lowest
/// point).
///
/// The rim's lowest point is where a priority flood from the landscape's
/// edge inwards (as `Waters::found` floods for raised ponds) reaches the
/// hollow: every covered cell's spill height, the lowest a path out of it
/// over the ground must climb to. The cell there is the lip.
///
/// The water's top is the lip's soil top: the pond is full to the brim at
/// its outlet, as a pond with an outflow is, and stands in every cell of
/// the hollow inside the rim whose soil is under that. (It was the spill
/// height of the ground taken down to a whole cell, about two cells under
/// the soil's top, [`SOIL_OVER`]: the water stood only in the hollow's deep
/// middle, and the ground the brush dug from there to the rim was dry
/// grass with the fall beyond it, "a river going off towards the border
/// got cut off by grass", as the user saw it, 2026-11-20.) The cells from
/// the water's edge to the lip, whose soil is level with the water's top,
/// are its outflow: a channel three cells wide cut a cell into the rim,
/// along which the water runs at the pond's level to the lip. So the water
/// is one from the pond to the fall, and a fall is laid only where that
/// channel reaches the lip from the water. A natural outflow, and not a
/// stream running down from the pond: water over a sill is level with the
/// pond behind it until it goes over.
///
/// The beach goes with the water: the sand that ringed the lawn's level
/// round the dry hollow is soil again, and sand rings the new level, on
/// the ground inside the rim. And the ground round the hollow that was by
/// the lawn's level is by the new one: the grass thins and the reeds stand
/// by the water that is there, and not by a level no water stands at,
/// which left a ring of bare soil with reeds in it round the dry hollow.
///
/// From the lip the fall goes down the steepest way,
/// cell by cell over covered ground, a sheet of water one cell thick whose
/// every cell reaches up to the one before (as a stream's fall does, see
/// `Waters`), on bare rock, to where the ground stops falling: on a sloped
/// edge the landscape's foot, where it lands in white water and a pool a
/// few cells round. (Marked as a stream's water, which runs: it is not
/// held in as a pond is.) Where the edge is a wall, the fall stands against the
/// wall in the cell outside it, down to the foot, white at the bottom;
/// off a floating island, it drops into the air past the island's lowest
/// rock, as far as [`Grass::fall`] says, and
/// ends in spray.
///
/// `floor` is the lawn's level as a cell's floor; `still`, the top of the
/// lawn's own water; `drained`, the cells whose water drains to the edge;
/// `foot`, the landscape's foot as a cell's floor (`None` for an island);
/// `sheer`, whether the edge is a wall or an island's, with nothing beyond;
/// `shore`, how wide the beach is round a new level ([`Grass::shore`]).
/// `deep`, the deeper of River depth and Pond depth, which the beds are dug
/// to after this (see [`deepened`]); `fall`, how far a fall off a floating
/// island drops past its lowest rock ([`Grass::fall`]); `wide`, how far
/// a stream's water reaches to each side of its middle (`STREAM_WIDE` or
/// River width's), which the outflow does too. `outlined`, whether a cell
/// (by its number in the table) is inside the outline, and not on the
/// bank grown round it: only a basin that reaches in there holds water.
/// Returns what it changed (see [`Made::spilled`]).
pub(super) fn spill(made: &mut Ground, floor: i32, still: i32, drained: &[bool], outlined: &dyn Fn(usize) -> bool, foot: Option<i32>, sheer: bool, shore: i32, deep: i32, fall: i32, wide: f64) -> Vec<Spilled> {
    use std::{cmp::Reverse, collections::BinaryHeap};
    let n = made.n;
    let cells = n[0] * n[1];
    let mut changed: Vec<Spilled> = Vec::new();
    // (the floor of a floating island's lowest rock, which its falls drop past: see `Grass::fall`)
    // (and under the beds that River depth and Pond depth dig after this, `deepened`, which take the rock under them down with them: the lowest that can be, under the lawn's own water that deep, a plate under its bed)
    let lowest = made.hang.iter().copied().filter(|h| *h != i32::MAX).min().unwrap_or(i32::MAX).min(if made.hang.is_empty() { i32::MAX } else { still - deep.max(1) - 6 });
    if !drained.iter().any(|d| *d) {
        return changed;
    }
    let covered = |made: &Ground, c: usize| made.flags[c] & COVERED != 0;
    let around4 = |c: usize| {
        let (i, j) = ((c % n[0]) as i64, (c / n[0]) as i64);
        [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)].into_iter().map(move |(di, dj)| (i + di, j + dj)).map(move |(i, j)| (i >= 0 && j >= 0 && i < n[0] as i64 && j < n[1] as i64).then(|| j as usize * n[0] + i as usize))
    };
    // the flood, from the covered cells at the edge of what is covered inwards
    let key = |h: f64| (h * 1024.0).round() as i64;
    let mut fill = vec![f64::NAN; cells];
    let mut heap = BinaryHeap::new();
    for c in (0..cells).filter(|c| covered(made, *c)) {
        if around4(c).any(|m| m.is_none_or(|m| !covered(made, m))) {
            fill[c] = made.high[c];
            heap.push(Reverse((key(made.high[c]), c)));
        }
    }
    // (Only as far as it matters. The flood goes up by height (the cells
    // come off the heap lowest first, and none is given a height under the
    // one it was reached from), and all that is asked of it past the
    // drained cells' own spill heights is whether a cell is under or over
    // one of them. So once every drained cell has its height and the next
    // cell off the heap is over the highest of them, every cell not yet
    // reached is over it too, and is given an endless height, which
    // answers every such question as its own would have. On a deep-dug
    // lawn 600 by 480 with a sloped edge the flood was 40 to 90 ms a
    // build over its 645,000 cells, most of it the high ground the water
    // never reaches; see docs/performance.md.)
    let mut left = drained.iter().filter(|d| **d).count();
    let mut highest = f64::NEG_INFINITY;
    for c in (0..cells).filter(|c| drained[*c] && !fill[*c].is_nan()) {
        (left, highest) = (left - 1, highest.max(fill[c]));
    }
    while let Some(Reverse((k, c))) = heap.pop() {
        // (a key is the height rounded to 1/1024: one under it is under the height)
        if left == 0 && (k - 1) as f64 / 1024.0 > highest {
            for (c, fill) in fill.iter_mut().enumerate() {
                if fill.is_nan() && covered(made, c) {
                    *fill = f64::INFINITY;
                }
            }
            break;
        }
        for m in around4(c).flatten() {
            if covered(made, m) && fill[m].is_nan() {
                fill[m] = made.high[m].max(fill[c]);
                heap.push(Reverse((key(fill[m]), m)));
                if drained[m] {
                    (left, highest) = (left - 1, highest.max(fill[m]));
                }
            }
        }
    }
    // (Each cell changed is kept once, as it was before the first change,
    // in the order first changed. Which cells are kept is marked cell by
    // cell: looked for in the list instead, a cell at a time, it was the
    // whole of a build's time once the bank round a deep-dug landscape
    // drained, 117,000 cells and 2 to 5 seconds a touch on a lawn 600 by
    // 480, see docs/performance.md.)
    let mut noted = vec![false; cells];
    let note = |made: &Ground, c: usize, changed: &mut Vec<Spilled>, noted: &mut [bool]| {
        if !std::mem::replace(&mut noted[c], true) {
            changed.push(Spilled { c: c as u32, top: made.top[c], level: made.level[c], over: made.over[c], flags: made.flags[c], skin: made.skin[c] });
        }
    };
    // The beach round the lawn's own level, where the water drains: the sand
    // reached from a drained cell through drained cells and dry sand is soil
    // again (a beach is laid again round each basin's own level, below).
    // Not sand within the Shore width of water that stands: that is another
    // water's beach, and a wide shore joins the beaches of a whole lawn into
    // one, which the spread cleared to the last cell (shore 10 and 20 on
    // seed 3 had none). (Looked for in the square round the cell, which
    // finds water at once by any beach: sand farther from water than the
    // Shore width is gone already, see `Ground::after`.)
    let reach = shore.max(0);
    let wet_near = |made: &Ground, c: usize| {
        let (x, y) = ((c % n[0]) as i32, (c / n[0]) as i32);
        (y - reach..=y + reach).filter(|y| *y >= 0 && *y < n[1] as i32).any(|y| (x - reach..=x + reach).filter(|x| *x >= 0 && *x < n[0] as i32).any(|x| made.flags[y as usize * n[0] + x as usize] & WET != 0))
    };
    let mut cleared = vec![false; cells];
    let mut front: Vec<usize> = (0..cells).filter(|c| drained[*c]).collect();
    front.iter().for_each(|c| cleared[*c] = true);
    while let Some(c) = front.pop() {
        for m in around4(c).flatten() {
            if !cleared[m] && (drained[m] || (made.skin[m] == SAND && !wet_near(made, m))) && made.flags[m] & WET == 0 {
                cleared[m] = true;
                front.push(m);
            }
        }
    }
    let sand: Vec<usize> = (0..cells).filter(|c| cleared[*c] && made.skin[*c] == SAND).collect();
    for c in sand {
        note(made, c, &mut changed, &mut noted);
        made.skin[c] = TRUNK;
    }
    // (for each cell of water laid here, its basin's spill height: the ground beside it is by that water only on the basin's side of the rim)
    let mut rim_of = vec![f64::NAN; cells];
    // Each basin of the water that drains: the drained cells under their
    // spill height, side by side, which all spill at one height. (Not each
    // hollow of drained cells: on a sloped edge the hollow runs on down the
    // bank to the foot, which spills at its own height, the lowest.)
    let under = |c: usize| drained[c] && !fill[c].is_nan() && fill[c] - made.high[c] > 1e-6;
    // (which basin each cell is in, by number: asked of every cell beside a
    // basin as its lip is looked for, where looking in the basin's list of
    // cells was a search as long as the basin for each)
    let mut basin_of = vec![u32::MAX; cells];
    // (which basin's sill each cell is on, by number, as `basin_of`: see the lip below)
    let mut sill_of = vec![u32::MAX; cells];
    // (for the way down across level ground, below: which search reached each cell, and from where; made when first wanted)
    let mut level_way: Option<(Vec<u32>, Vec<u32>)> = None;
    let mut searches = 0u32;
    let mut basins: Vec<(f64, usize, Vec<usize>)> = Vec::new();
    for start in 0..cells {
        if !under(start) || basin_of[start] != u32::MAX {
            continue;
        }
        let mut basin = vec![start];
        basin_of[start] = start as u32;
        let mut k = 0;
        while k < basin.len() {
            for m in around4(basin[k]).flatten() {
                if under(m) && basin_of[m] == u32::MAX {
                    basin_of[m] = start as u32;
                    basin.push(m);
                }
            }
            k += 1;
        }
        // (Only a basin that reaches inside the outline holds water: a pond's or a river's, dug in the landscape and open to its edge. One
        // wholly outside it is a dip in the bank, below the lawn's water only because the bank goes down past it to the floor: nothing
        // feeds it, and it stays dry. Each was a pool, with its sand and reeds, and a fall from it down the bank, "waterfalls ... created
        // where there is no river" (the user, 2026-11-23); a rough bank, whose terraces dip, had a dozen.)
        if !basin.iter().any(|c| outlined(*c)) {
            continue;
        }
        // its rim's lowest point, as the flood found it
        basins.push((basin.iter().map(|c| fill[*c]).fold(f64::NEG_INFINITY, f64::max), start, basin));
    }
    // (The lowest spilling first, so that a fall from a higher basin that runs down into a lower one finds that one's water there and
    // ends in it (see the way down, below). On a patch 12 by 12, seed 1, the pool reaches past the outline and drains low, and the river
    // spills back into it: the river's fall ran on down through the pool's water to its floor, laid as a stream six cells under the
    // pool's top, and was counted a waterfall from no table. Taken in the table's order, a lower basin after the higher one would be
    // dry where the fall comes down into it, and its water laid round the fall in the same way.)
    basins.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (spill_at, start, basin) in basins {
        // the ground on the basin's side of its rim
        let inside = |c: usize| !fill[c].is_nan() && fill[c] >= spill_at - 1e-6;
        // The lip: a cell beside the basin whose own height is the spill
        // height (the flood reached it from outside, and the basin over
        // it), on the way out: beside the edge of what is covered, or
        // beside ground that drains on out without climbing back to it.
        let in_basin = |c: usize| basin_of[c] == start as u32;
        let outward = |c: usize| around4(c).any(|m| m.is_none_or(|m| !covered(made, m) || fill[m] < spill_at - 1e-6));
        // (Or, where the ground at the spill height is a level sill some cells
        // across, as a river's is at the edge (see `crate::grass::land`), the
        // first cell on the way out of the ground at that height reached from
        // beside the basin, by steps side by side. Looked for beside the
        // basin only, the cell there was not on the way out, the sill's other
        // cells being at its height too, and there was no lip: the river's
        // water stood in its bed and went nowhere, short of the edge by the
        // sill's width, on five seeds in eight; the user, 2026-11-22, "the
        // river just seems to stop at the edge and doesn't run off as a
        // waterfall". The cells beside the basin come first, so a lip beside
        // it is the one it was.)
        // (at the spill height within a twentieth of a cell, the same soil top: the touches that level a sill ease into one another, and left its cells a hundred-thousandth of a cell apart, which stopped the search at the first)
        // (and of the water that drains, under the lawn's own level, straight to the edge and in no basin: so the search keeps to the sill, and not to dry ground that happens to be at its height)
        // (On a sheer edge, a wall's or an island's, on through that ground a cell and a half under the spill height as well, to the outline, where nothing is beyond and the water falls off at once. A pool by the edge spilled over its own rim a little over the river's sill below it, and the way down from there ran along the edge, to stand in a pool and fall nowhere; seed 2. Not on a sloped edge, whose bank is ground under the spill height to its foot, down which the fall runs from the lip, below.)
        // (On a sloped edge, at the spill height to a millionth, as the lip was: within a twentieth there, the lip was found on a level shelf over the bank a hair over the ground beside it, whose way down went nowhere, and its channel stood outside the outline.)
        let flat = if sheer { 0.05 } else { 1e-6 };
        let at_spill = |made: &Ground, c: usize| !in_basin(c) && drained[c] && !under(c) && covered(made, c) && made.high[c] < spill_at + flat && made.high[c] > spill_at - if sheer { 1.5 } else { flat };
        let at_outline = |made: &Ground, c: usize| sheer && around4(c).flatten().any(|m| !covered(made, m));
        let mut sill: Vec<usize> = Vec::new();
        for m in basin.iter().flat_map(|c| around4(*c).flatten()) {
            if sill_of[m] != start as u32 && at_spill(made, m) {
                sill_of[m] = start as u32;
                sill.push(m);
            }
        }
        let (mut lip, mut at_edge) = (None, None);
        let mut k = 0;
        while k < sill.len() {
            let c = sill[k];
            if lip.is_none() && (made.high[c] - spill_at).abs() < flat && outward(c) {
                lip = Some(c);
            }
            if at_edge.is_none() && at_outline(made, c) {
                at_edge = Some(c);
            }
            // (the whole sill, to lay the water over it below)
            for m in around4(c).flatten() {
                if sill_of[m] != start as u32 && at_spill(made, m) {
                    sill_of[m] = start as u32;
                    sill.push(m);
                }
            }
            k += 1;
        }
        // the water's top: the lip's soil top (or, with no lip, where soil at the spill height would be)
        let surface = lip.map_or(floor + (spill_at + SOIL_OVER).round() as i32, |lip| made.top[lip]);
        // (and the water goes over at the outline, where the search came to it with the water's top over the soil)
        let lip = at_edge.filter(|c| made.top[*c] <= surface).or(lip);
        // (the same as a height of the ground, as a pond's level is: see `Ground::after`)
        let level = (surface - floor) as f64;
        // the water: from the basin, every cell inside the rim whose soil is under its top
        let mut is_wet = vec![false; cells];
        let mut wet: Vec<usize> = basin.iter().copied().filter(|c| made.top[*c] < surface).collect();
        wet.iter().for_each(|c| is_wet[*c] = true);
        let mut k = 0;
        while k < wet.len() {
            for m in around4(wet[k]).flatten() {
                if !is_wet[m] && covered(made, m) && made.flags[m] & WET == 0 && inside(m) && made.top[m] < surface {
                    is_wet[m] = true;
                    wet.push(m);
                }
            }
            k += 1;
        }
        // (and only if its water inside the outline is a pond's or a river's: as much as a disc a stud across, five cells, the narrowest
        // river (`PLATE_RIVER`), [`LEAST_SPILLING`] cells. Less is a dip at the outline that a touch reaching past the edge left, or a
        // terrace of a rough hill by it, one or two cells under the lawn's water: each was a fall down the bank with no pond above it,
        // three on a lawn 180 by 120 of seed 3, as rough as a new one. Water the plates then lay as dry ground is seen to after them:
        // see `unfed_dried`.)
        if wet.iter().filter(|c| outlined(**c)).count() < LEAST_SPILLING {
            continue;
        }
        // (the beach at the new level: the cleared ground the water reaches, inside the rim, as high as a beach is over its water)
        // (and no more than the Shore width from the water, by steps side by side: along a bank the band of that height runs on round the whole landscape)
        let mut reached = is_wet.clone();
        let mut front: Vec<usize> = wet.clone();
        for _ in 0..shore {
            let mut next = Vec::new();
            for c in front {
                for m in around4(c).flatten() {
                    if !reached[m] && cleared[m] && made.flags[m] & WET == 0 && inside(m) && made.high[m] <= level + shore_rise(shore) {
                        reached[m] = true;
                        next.push(m);
                        note(made, m, &mut changed, &mut noted);
                        made.skin[m] = SAND;
                        made.flags[m] &= !DRAIN;
                        (made.level[m], made.over[m]) = (surface, surface);
                    }
                }
            }
            front = next;
        }
        for &c in &wet {
            note(made, c, &mut changed, &mut noted);
            made.flags[c] = (made.flags[c] | WET | POOL) & !DRAIN;
            (made.level[c], made.over[c]) = (surface, surface);
            made.skin[c] = if made.high[c] <= level - 1.5 { BED } else { SAND };
            rim_of[c] = spill_at;
        }
        let Some(lip) = lip else { continue };
        // The outflow: the shortest way from the water to the lip over the
        // ground inside the rim that is level with the water's top (by steps
        // side by side, https://en.wikipedia.org/wiki/Breadth-first_search),
        // as wide as a stream (below), cut a cell down with the pond's water in it.
        // (or on the sill, whose cells at the far side are a little under the spill height, outside the rim as the flood found it)
        let level_with = |made: &Ground, c: usize| covered(made, c) && made.flags[c] & WET == 0 && (inside(c) || sill_of[c] == start as u32) && made.top[c] <= surface;
        // (From the water the plates lay, a plate deep or more under its top taken down to a whole plate (`bed`), and on
        // through the shallower water at its edge, which the plates lay as dry ground: from all of it, the way began in water a cell
        // deep that the plates left out, and its outflow, cut a cell into the rim, with it, so that the fall down the bank began five
        // cells of grass from the pond; 180 by 120, seed 3, as rough as a new lawn.)
        let bed = surface.div_euclid(crate::studded::PLATE) * crate::studded::PLATE - crate::studded::PLATE;
        let mut back = vec![usize::MAX; cells];
        let mut queue: std::collections::VecDeque<usize> = wet.iter().copied().filter(|c| made.top[*c] <= bed).collect();
        // (all of it where none is so deep yet: a river's bed, dug to River depth after this, see `deepened`)
        if queue.is_empty() {
            queue = wet.iter().copied().collect();
        }
        queue.iter().for_each(|c| back[*c] = *c);
        while let Some(c) = queue.pop_front() {
            if c == lip {
                break;
            }
            for m in around4(c).flatten() {
                if back[m] == usize::MAX && (level_with(made, m) || is_wet[m]) {
                    back[m] = c;
                    queue.push_back(m);
                }
            }
        }
        // (no way from the water to the lip: the water is held in, and nothing falls)
        if back[lip] == usize::MAX {
            continue;
        }
        let mut way = vec![lip];
        while back[*way.last().unwrap()] != *way.last().unwrap() {
            way.push(back[*way.last().unwrap()]);
        }
        // (As wide as a stream, `wide` to each side of the way, across ground no more than two cells over the water's top, cut down under
        // it: across only ground level with the water, a channel dug by hand with the round brush, a cell wide at its bottom, carried a
        // thread of water to the edge and a fall a cell wide off it; the user, 2026-11-23, "They're also very thin, even when I manually
        // dig them". The cells each way in turn, stopping at the first that is not so, so that the water is one.)
        let cut = |made: &Ground, m: usize| covered(made, m) && made.flags[m] & WET == 0 && (inside(m) || sill_of[m] == start as u32) && made.top[m] <= surface + 2;
        let side = wide.round().max(1.0) as usize;
        let mut outflow: Vec<usize> = Vec::new();
        for pair in way.windows(2) {
            let (c, was) = (pair[0], pair[1]);
            let step = if (c as i64 - was as i64).abs() == 1 { n[0] } else { 1 };
            let mut wanted = vec![c];
            for toward in [-1i64, 1] {
                for k in 1..=side as i64 {
                    let m = c as i64 + toward * k * step as i64;
                    // (in the grid, and on the same row where the steps go along one)
                    if m < 0 || m as usize >= cells || (step == 1 && m as usize / n[0] != c / n[0]) || !cut(made, m as usize) {
                        break;
                    }
                    wanted.push(m as usize);
                }
            }
            for m in wanted {
                // (the shallow water on the way cut down as well)
                if made.flags[m] & WET != 0 {
                    if is_wet[m] && made.top[m] > bed {
                        note(made, m, &mut changed, &mut noted);
                        made.top[m] = bed;
                    }
                    continue;
                }
                outflow.push(m);
                note(made, m, &mut changed, &mut noted);
                made.top[m] = made.top[m].min(bed);
                made.flags[m] = (made.flags[m] | WET | POOL | STREAM) & !(DRAIN | REED);
                (made.level[m], made.over[m]) = (surface, surface);
                made.skin[m] = SAND;
                rim_of[m] = spill_at;
            }
        }
        // (and over the rest of the sill, the same, on a sheer edge, so that a river's water runs over the whole of its sill to the edge as wide as it is and falls off it, and not in a channel three cells wide across dry ground; not on a sloped edge, where the sill reaches out over the bank until the bank is under the water, and its water was a sheet standing outside the outline)
        let mut over_sill = vec![lip];
        if sheer {
            for &m in &sill {
                if made.flags[m] & WET != 0 || !level_with(made, m) {
                    continue;
                }
                note(made, m, &mut changed, &mut noted);
                made.top[m] = made.top[m].min(surface - 1);
                made.flags[m] = (made.flags[m] | WET | POOL | STREAM) & !(DRAIN | REED);
                (made.level[m], made.over[m]) = (surface, surface);
                made.skin[m] = SAND;
                rim_of[m] = spill_at;
                over_sill.push(m);
            }
        }
        // the fall, down the steepest way from the lip and away from the basin (where the flood says the ground drains on out), a sheet a cell thick each cell of which reaches up to the one before
        // (and off the outline where it comes to it on the way and there is a drop beyond, on a floating island or a walled landscape: the way down over the cells at the outline that a river's round touches left under its sill took it along the edge, to stand in a pool there, and nothing fell off; and not where the ground is the foot of a sloped edge, with nothing to fall to)
        let bottom = match foot {
            // (down the wall to the foot, a cell of white water on it)
            Some(foot) => foot + 1,
            // (into the air past the island's lowest rock, ending in spray)
            None => lowest.min(surface) - fall,
        };
        let off = |made: &Ground, c: usize| (sheer || c == lip) && bottom < made.top[c] && around4(c).flatten().any(|m| !covered(made, m));
        let mut at = lip;
        let mut from = surface;
        let mut path = Vec::new();
        while !off(made, at) {
            let next = around4(at).flatten().filter(|m| covered(made, *m) && fill[*m] < spill_at - 1e-6 && made.high[*m] < made.high[at]).min_by(|a, b| made.high[*a].total_cmp(&made.high[*b]));
            // (Where nothing beside it is lower, on across the level ground there to the nearest of it beside lower ground, by steps side by side, and down from there: on the level shelf a river's sill makes through a sloped edge's bank, until the bank is under its water, the way down stopped at the first cell, and its water stood outside the outline with no fall; 80 by 60, seed 3. A shelf is a few hundred cells; past 4,096 it is no shelf, and the way stops.)
            let Some(next) = next else {
                let (seen, back) = level_way.get_or_insert_with(|| (vec![0; cells], vec![0; cells]));
                searches += 1;
                let level = made.high[at];
                let (mut queue, mut reached, mut found) = (std::collections::VecDeque::from([at]), 1, None);
                seen[at] = searches;
                while let Some(c) = queue.pop_front() {
                    if around4(c).flatten().any(|m| covered(made, m) && fill[m] < spill_at - 1e-6 && made.high[m] < level - 0.05) {
                        found = Some(c);
                        break;
                    }
                    for m in around4(c).flatten() {
                        if seen[m] != searches && reached < 4096 && covered(made, m) && fill[m] < spill_at - 1e-6 && (made.high[m] - level).abs() <= 0.05 {
                            (seen[m], back[m]) = (searches, c as u32);
                            queue.push_back(m);
                            reached += 1;
                        }
                    }
                }
                let Some(found) = found.filter(|found| *found != at) else { break };
                let mut across = vec![found];
                while back[*across.last().unwrap()] as usize != at {
                    across.push(back[*across.last().unwrap()] as usize);
                }
                path.extend(across.into_iter().rev());
                at = found;
                continue;
            };
            // (and ends where it comes to water, a lower basin's laid before it: it falls into that water, white where it lands)
            if made.flags[next] & WET != 0 {
                break;
            }
            path.push(next);
            at = next;
            if path.len() > 4 * (n[0] + n[1]) {
                break;
            }
        }
        // (as wide as the outflow: the path, and `side` cells to each side of it across its way, while they are covered, dry and outside the
        // rim; a cell to each side before, 2026-11-23, and a fall a cell wide before that was lost among the grass beside it)
        let mut was = lip;
        for (k, &c) in path.iter().enumerate() {
            let step = if (c as i64 - was as i64).abs() == 1 { n[0] } else { 1 };
            let mut wanted = vec![c];
            for toward in [-1i64, 1] {
                for j in 1..=side as i64 {
                    let m = c as i64 + toward * j * step as i64;
                    if m < 0 || m as usize >= cells || (step == 1 && m as usize / n[0] != c / n[0]) || !covered(made, m as usize) || made.flags[m as usize] & WET != 0 || fill[m as usize] >= spill_at - 1e-6 {
                        break;
                    }
                    wanted.push(m as usize);
                }
            }
            for m in wanted {
                note(made, m, &mut changed, &mut noted);
                let level = made.top[m] + 1;
                made.flags[m] = (made.flags[m] | WET | POOL | ROCKY | STREAM) & !(DRAIN | REED);
                (made.level[m], made.over[m]) = (level, from.max(level));
                made.skin[m] = SAND;
                if k + 1 == path.len() {
                    made.flags[m] |= FOAMS;
                }
            }
            from = made.top[c] + 1;
            was = c;
        }
        // where it lands: a pool a few cells round, white, on the ground at the foot (or the lip, where the fall goes off the edge at once)
        let end = path.last().copied().unwrap_or(lip);
        let (ei, ej) = ((end % n[0]) as i64, (end / n[0]) as i64);
        let landed = made.top[end];
        let fell = off(made, end);
        if !path.is_empty() && !fell {
            for dj in -2i64..=2 {
                for di in -2i64..=2 {
                    let (i, j) = (ei + di, ej + dj);
                    if di * di + dj * dj > 5 || i < 0 || j < 0 || i >= n[0] as i64 || j >= n[1] as i64 {
                        continue;
                    }
                    let c = j as usize * n[0] + i as usize;
                    if c == end || !covered(made, c) || made.flags[c] & WET != 0 || made.top[c] > landed + 1 {
                        continue;
                    }
                    note(made, c, &mut changed, &mut noted);
                    made.flags[c] = (made.flags[c] | WET | POOL | FOAMS | STREAM) & !(DRAIN | REED);
                    (made.level[c], made.over[c]) = (landed + 1, landed + 1);
                    made.skin[c] = SAND;
                }
            }
        }
        // Off the edge: the lip, or the way down from it, at the outline of
        // a lawn whose edge is a wall or an island's, the fall in the cell
        // beyond it.
        // (From every cell of the water over the sill at the outline, so that the fall is as wide as the river where it goes over: from the lip alone it was a cell wide, a thread off a river eight cells across.)
        if fell {
            // (and from the outflow's cells there, which reach it where a channel dug by hand comes to the edge with no sill: from the lip alone the fall was a cell wide)
            let sources: Vec<usize> = if path.is_empty() { over_sill.into_iter().chain(outflow).collect() } else { vec![end] };
            for (out, source) in sources.iter().flat_map(|c| around4(*c).flatten().map(move |m| (m, *c))).collect::<Vec<_>>() {
                if covered(made, out) || bottom >= made.level[source] {
                    continue;
                }
                note(made, out, &mut changed, &mut noted);
                made.flags[out] = (made.flags[out] | COVERED | WET | POOL | ROCKY | FOAMS | STREAM) & !(DRAIN | REED);
                made.top[out] = bottom;
                (made.level[out], made.over[out]) = (bottom + 1, made.level[source]);
                // (what the cell stands on, the cells under the water: white water at the foot, spray in the air)
                made.skin[out] = FOAM;
            }
        }
    }
    // The ground round the hollows that was by the lawn's own level (a
    // dry cell's level is the water's nearest it, see `Ground::after`):
    // within NEAR cells of the water that drained, by steps side by side,
    // the level of the nearest water now there, if the cell is on that
    // water's side of its rim; and no water, as on the bank, if none is.
    const NEAR: usize = 8;
    let by_lawn = |made: &Ground, c: usize| covered(made, c) && made.flags[c] & WET == 0 && (made.level[c] == still || made.flags[c] & DRAIN != 0);
    let mut near = vec![false; cells];
    let mut front: Vec<usize> = (0..cells).filter(|c| drained[*c] && by_lawn(made, *c)).collect();
    front.iter().for_each(|c| near[*c] = true);
    for _ in 0..NEAR {
        let mut next = Vec::new();
        for c in front {
            for m in around4(c).flatten() {
                if !near[m] && by_lawn(made, m) {
                    near[m] = true;
                    next.push(m);
                }
            }
        }
        front = next;
    }
    // (the nearest water, from every cell of water, through those cells)
    let mut nearest = vec![usize::MAX; cells];
    let mut front: Vec<usize> = (0..cells).filter(|c| made.flags[*c] & WET != 0 && covered(made, *c)).collect();
    front.iter().for_each(|c| nearest[*c] = *c);
    for _ in 0..NEAR {
        let mut next = Vec::new();
        for c in front {
            for m in around4(c).flatten() {
                if near[m] && nearest[m] == usize::MAX {
                    nearest[m] = nearest[c];
                    next.push(m);
                }
            }
        }
        front = next;
    }
    for c in (0..cells).filter(|c| near[*c]) {
        // (water of the lawn's own level that stayed, or water laid here whose rim the cell is inside)
        let by = Some(nearest[c]).filter(|w| *w != usize::MAX && (rim_of[*w].is_nan() || (!fill[c].is_nan() && fill[c] >= rim_of[*w] - 1e-6)));
        match by {
            Some(w) if made.level[w] == made.level[c] && made.flags[c] & DRAIN == 0 => {}
            Some(w) => {
                note(made, c, &mut changed, &mut noted);
                if made.flags[c] & DRAIN != 0 {
                    made.flags[c] &= !DRAIN;
                    made.skin[c] = TRUNK;
                }
                (made.level[c], made.over[c]) = (made.level[w], made.level[w]);
            }
            None if made.flags[c] & DRAIN == 0 => {
                note(made, c, &mut changed, &mut noted);
                made.flags[c] |= DRAIN;
            }
            None => {}
        }
    }
    changed
}

/// Water standing over one cell: the cell, and from which height to before which.
pub(super) type Standing = ([i32; 2], i32, i32);

/// A lawn's water as bricks: all of it joined into large boxes.
///
/// Greedily, from the surface down: at each cell of water not yet in a
/// box, the box that is a row along x widened along y, or a row along y
/// widened along x, whichever is the larger, and then made as deep as it
/// can be. Finding the fewest boxes is NP-hard, and a greedy pass is the
/// usual answer: https://0fps.net/2012/06/30/meshing-in-a-minecraft-game/
///
/// From the surface down, because a pond is a bowl: each layer of its
/// water is a whole disc, a little smaller than the one above, and a
/// disc is a few wide boxes. From the bottom up, which is the order the
/// fitter's pass for cubes takes (`fit_volume::merge`), the box over the
/// deepest part goes all the way to the surface and every layer above
/// the lowest is left a ring round it, which is many short boxes.
/// Measured on a pond 31 across and 4 deep, 382 cells of water: 58
/// bricks from the bottom up, 33 from the surface down. On one 44 across
/// and 7 deep, 1017 cells: 93 and 50.
///
/// The whole lawn's at once, where soil and blades are joined a tile at a
/// time: a pond lying across the corner where four tiles meet is four
/// quarter bowls if it is joined by tiles, each with its own boxes (the
/// pond 44 across was 117 bricks by tiles where it was 93 whole). The
/// water is a few hundred bricks at most and the editor draws it as a
/// set of its own, so nothing is lost by its bricks belonging to no tile.
pub(super) fn pooled(water: &[Standing], longest: i32) -> Vec<(CellBrick, u8)> {
    let span = |of: &dyn Fn(&Standing) -> (i32, i32)| water.iter().map(of).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
    let (Some(x), Some(y), Some(z)) = (span(&|w| (w.0[0], w.0[0] + 1)), span(&|w| (w.0[1], w.0[1] + 1)), span(&|w| (w.1, w.2))) else { return Vec::new() };
    let n = [(x.1 - x.0) as usize, (y.1 - y.0) as usize, (z.1 - z.0) as usize];
    let most = longest.max(1) as usize;
    let mut cells = vec![false; n[0] * n[1] * n[2]];
    for &(at, from, to) in water {
        for up in from..to {
            cells[(at[0] - x.0) as usize + n[0] * ((at[1] - y.0) as usize + n[1] * (z.1 - 1 - up) as usize)] = true;
        }
    }
    // (layer `k` is the `k`th down from the surface)
    let mut bricks = Vec::new();
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                // whether every cell of a box is water still to be boxed
                let all = |cells: &[bool], lo: [usize; 3], ext: [usize; 3]| (lo[2]..lo[2] + ext[2]).all(|z| (lo[1]..lo[1] + ext[1]).all(|y| cells[lo[0] + n[0] * (y + n[1] * z)..lo[0] + ext[0] + n[0] * (y + n[1] * z)].iter().all(|c| *c)));
                if !cells[i + n[0] * (j + n[1] * k)] {
                    continue;
                }
                // a row along `first`, then widened along the other of x and y
                let flat = |first: usize| {
                    let (other, mut ext) = (1 - first, [1usize; 3]);
                    for axis in [first, other] {
                        while [i, j, k][axis] + ext[axis] < n[axis] && ext[axis] < most && all(&cells, { let mut lo = [i, j, k]; lo[axis] += ext[axis]; lo }, { let mut one = ext; one[axis] = 1; one }) {
                            ext[axis] += 1;
                        }
                    }
                    ext
                };
                let (along_x, along_y) = (flat(0), flat(1));
                let mut ext = if along_y[0] * along_y[1] > along_x[0] * along_x[1] { along_y } else { along_x };
                while k + ext[2] < n[2] && ext[2] < most && all(&cells, [i, j, k + ext[2]], [ext[0], ext[1], 1]) {
                    ext[2] += 1;
                }
                for z in k..k + ext[2] {
                    for y in j..j + ext[1] {
                        cells[i + n[0] * (y + n[1] * z)..i + ext[0] + n[0] * (y + n[1] * z)].fill(false);
                    }
                }
                bricks.push((CellBrick { special: Special::NONE, mask: CUBE, min: [i as i32 + x.0, j as i32 + y.0, z.1 - (k + ext[2]) as i32], ext: ext.map(|e| e as i32) }, WATER));
            }
        }
    }
    bricks
}
