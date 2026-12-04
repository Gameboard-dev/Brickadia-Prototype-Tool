//! The visible-face bits (see `faces`) worked out on a thread of their
//! own, and handed to the renderer with the tile they belong to.
//!
//! Worked out on the window's thread, as each tile was given to the card,
//! they took the slowest 1% of frames while brushing the Blades lawn 1000
//! by 800 from 143 ms to 428 (docs/performance.md, "Branch A, fewer
//! triangles"): a tile of 16,000 bricks takes some 3 ms to index and 4 to
//! 10 to work out, and the tiles beside it as much again. So the frame loop
//! hands each tile's new bricks here, and a thread keeps every tile's
//! covering faces and works out the bits of the tile and of the bricks
//! beside it that the change may hide or show. What it hands back is given
//! to the card a few milliseconds' worth a frame, a group at a time.
//!
//! A tile changed is given to the card at once, every face drawn, and the
//! faces of the tiles beside it towards it with it (see `given`, which
//! keeps what the card has); its bits come later, with the new bits of its
//! neighbours, in one group. A group is the tiles of every change the
//! thread took at once, each with its bits as they are after the last of
//! them. Waiting for the bits to give a tile at all took a touch of the
//! brush on the lawn 300 by 240 from 47 ms to 325 to show.
//!
//! The layers of bricks seen through (water, glass) come here too, for
//! the faces glass of one colour hides where it meets more of that colour
//! (`faces::seen_bits`, the user's rule of 2026-11-21). Worked out on the
//! window's thread, they were the whole layer again at each change of it:
//! a landscape's water, as its lawn came in, some 20 ms of that frame
//! (finish42). A layer is kept as the card has it until its bits come,
//! a frame or two later, and then given whole, so that no face shows
//! between two panes of one glass while they are worked out; only the
//! last layer asked for is worked out where several wait. A recolour that
//! moves bricks between the solid tiles and a layer (a Canvas made
//! see-through) gives the layer at once, as the tiles are (see
//! [`Shown::seen`]).
//!
//! The browser has no threads (`wasm32-unknown-unknown`), so there, and
//! wherever a thread cannot be started, the same work is done in place, as
//! it is asked for.

use crate::faces::{self, Index};
use crate::render::{Layer, Seen};
use crate::tiles::{Drawn, Key};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// A tile's bricks as the card is to have them, with each brick's
/// visible-face bits: none takes the tile away.
pub struct Ready {
    pub set: usize,
    pub key: Key,
    pub bricks: Arc<Vec<Drawn>>,
    pub bits: Vec<u8>,
    /// the set's number of times taken away when the change was asked for (see [`Shown::sets`])
    epoch: u64,
}

impl Ready {
    /// A tile as the card is to have it, made on the frame loop's side (see `given`).
    pub fn new(set: usize, key: Key, bricks: Arc<Vec<Drawn>>, bits: Vec<u8>) -> Ready {
        Ready { set, key, bricks, bits, epoch: 0 }
    }
}

/// What the frame loop asks of the thread, in the order it asks.
enum Ask {
    Tile { set: usize, key: Key, epoch: u64, bricks: Arc<Vec<Drawn>> },
    /// keep the sets up to this one, those past it taken away
    Sets(usize),
    /// a layer of bricks seen through, with each one's box and key (see `faces::seen_bits`), and the number of the ask
    Seen { layer: Layer, bricks: Vec<Seen>, boxes: Vec<(faces::Boxed, u64)>, n: u64 },
}

/// A layer seen through as the thread hands it back: which layer, its
/// bricks with their bits, the number of the ask, and the [`print`] of its
/// boxes.
type LayerDone = (Layer, Vec<Seen>, u64, u64);

/// What the thread hands back: how many asks it took, and the group of
/// tiles they changed, each once.
struct Answer {
    asks: u64,
    tiles: Vec<Ready>,
    /// and the layers seen through it was asked for, each with its bits
    seen: Vec<LayerDone>,
}

/// A print of a layer's boxes, without their keys: which bricks it holds,
/// to tell whether a layer asked for holds the bricks the card's does (see
/// [`Shown::seen`]). The multiply-and-rotate of `state::print_of`.
fn print(boxes: &[(faces::Boxed, u64)]) -> u64 {
    let mix = |h: u64, n: u64| (h.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    boxes.iter().fold(boxes.len() as u64, |h, ((low, high, fills), _)| low.iter().chain(high).fold(mix(h, *fills as u64), |h, &v| mix(h, v as u32 as u64)))
}

/// How many bricks of changed tiles the thread takes into one group at
/// most: about what the frame loop gives the card in its few milliseconds
/// a frame (some 45 nanoseconds a brick, see `tiles`), so that a change of
/// every tile of a large lawn comes in many groups, given over many
/// frames, and not in one.
#[cfg(not(target_arch = "wasm32"))]
const GROUP: usize = 4 * crate::tiles::EACH;

/// Whether hidden faces are worked out and left out: unless the
/// environment variable `BRICKLOFT_FACE_BITS` is `0`, which draws every
/// face, to measure what they save.
fn on() -> bool {
    !std::env::var("BRICKLOFT_FACE_BITS").is_ok_and(|v| v == "0")
}

/// One tile as the thread keeps it: its bricks, their covering faces (see
/// `faces::Index`), and their bits.
struct Held {
    bricks: Arc<Vec<Drawn>>,
    index: Index,
    bits: Vec<u8>,
}

/// Every set's tiles, as the bits were last worked out for them.
struct Kept {
    sets: Vec<BTreeMap<Key, Held>>,
    on: bool,
}

impl Kept {
    fn new() -> Kept {
        Kept { sets: Vec::new(), on: on() }
    }

    /// Take the changes asked for, and put into `out` each tile changed and
    /// each tile beside them whose bricks' bits the changes altered, each
    /// once, with its bits as they are after them all.
    ///
    /// Only the last change of a tile counts: a touch of the brush that
    /// is dragged builds the lawn again at each frame of the drag, and the
    /// tiles of the builds before the last are not worked out at all. And
    /// the tiles beside are worked out once for all the changes, not once
    /// for each: worked out a change at a time, a touch of the lawn 300 by
    /// 240 took 264 ms from the touch to its bricks drawn, where it took 47
    /// with no bits.
    ///
    /// And each layer seen through asked for, the last ask of it alone,
    /// into `seen` with its bits.
    fn take(&mut self, asks: Vec<Ask>, out: &mut Vec<Ready>, seen: &mut Vec<LayerDone>) {
        let mut last: BTreeMap<(usize, Key), (u64, Arc<Vec<Drawn>>)> = BTreeMap::new();
        let mut layers: Vec<(Layer, Vec<Seen>, Vec<(faces::Boxed, u64)>, u64)> = Vec::new();
        for ask in asks {
            match ask {
                Ask::Seen { layer, bricks, boxes, n } => {
                    layers.retain(|(was, ..)| *was != layer);
                    layers.push((layer, bricks, boxes, n));
                }
                Ask::Tile { set, key, epoch, bricks } => {
                    last.insert((set, key), (epoch, bricks));
                }
                // (a set taken away takes the changes asked for it before with it)
                Ask::Sets(count) => {
                    last.retain(|(set, _), _| *set < count);
                    self.sets.truncate(count);
                }
            }
        }
        let mut by_set: BTreeMap<usize, Vec<(Key, u64, Arc<Vec<Drawn>>)>> = BTreeMap::new();
        for ((set, key), (epoch, bricks)) in last {
            by_set.entry(set).or_default().push((key, epoch, bricks));
        }
        for (set, changes) in by_set {
            self.change(set, changes, out);
        }
        // (not left to the switch above, which measures what the bits of solid bricks save: glass of one colour shows one block, see `faces::seen_bits`)
        for (layer, mut bricks, boxes, n) in layers {
            for (brick, bits) in bricks.iter_mut().zip(faces::seen_bits(&boxes)) {
                brick.bits = bits;
            }
            seen.push((layer, bricks, n, print(&boxes)));
        }
    }

    /// [`Kept::take`] for the changes to one set.
    ///
    /// A touch of the brush lays every tile it reaches out again, but
    /// changes the bricks of a small part of each: the bricks that are
    /// what they were keep their bits, unless a brick that changed, here or
    /// in another tile, meets them. Which bricks changed is found by their
    /// boxes and the sides they fill, which are all the bits go by; where
    /// they are is kept as the squares of ground they touch (see
    /// [`Near`]). Only the bricks that touch one are worked out again, in
    /// the changed tiles and in the tiles beside them. Each changed tile's
    /// covering faces are changed in place for the bricks that came and
    /// went (`faces::Index::update`), or indexed again whole where most of
    /// its bricks changed (`faces::Index::of`, a few milliseconds a tile).
    fn change(&mut self, set: usize, changes: Vec<(Key, u64, Arc<Vec<Drawn>>)>, out: &mut Vec<Ready>) {
        if self.sets.len() <= set {
            self.sets.resize_with(set + 1, BTreeMap::new);
        }
        let held = &mut self.sets[set];
        // (the set's tiles beside the changes are as the latest of them asked: they share one number, see `Shown::sets`)
        let epoch = changes.iter().map(|c| c.1).max().unwrap_or(0);
        let mut near = Near::default();
        // each changed tile, its bricks' bits as kept, and which of them are new
        let mut changed: Vec<(Key, u64, Vec<u8>, Vec<bool>)> = Vec::new();
        for (key, epoch, bricks) in changes {
            if !self.on {
                out.push(Ready { set, key, bits: vec![faces::ALL; bricks.len()], bricks, epoch });
                continue;
            }
            let was = held.remove(&key);
            // (each brick as it was, by what its bits go by, to find it again among the new)
            let mut before: std::collections::HashMap<Shape, Vec<usize>> = std::collections::HashMap::new();
            if let Some(was) = &was {
                for (n, d) in was.bricks.iter().enumerate() {
                    before.entry(shape(d)).or_default().push(n);
                }
            }
            let (mut bits, mut fresh) = (vec![faces::ALL; bricks.len()], vec![true; bricks.len()]);
            let mut came: Vec<faces::Boxed> = Vec::new();
            for (n, d) in bricks.iter().enumerate() {
                match before.get_mut(&shape(d)).and_then(|at| at.pop()) {
                    Some(at) => (bits[n], fresh[n]) = (was.as_ref().expect("found in it").bits[at], false),
                    None => {
                        near.mark(d);
                        came.push(shape(d));
                    }
                }
            }
            // (and the bricks that are gone)
            let mut gone: Vec<faces::Boxed> = Vec::new();
            if let Some(was) = &was {
                for at in before.values().flatten() {
                    near.mark(&was.bricks[*at]);
                    gone.push(shape(&was.bricks[*at]));
                }
            }
            if bricks.is_empty() {
                out.push(Ready { set, key, bricks, bits: Vec::new(), epoch });
                continue;
            }
            // (changed in place where a few bricks changed: merging them in is one pass, where indexing whole sorts every face again)
            let index = match was {
                Some(was) if 2 * (came.len() + gone.len()) < bricks.len() => {
                    let mut index = was.index;
                    index.update(&gone, &came);
                    index
                }
                _ => Index::of(&bricks),
            };
            held.insert(key, Held { bricks, index, bits: Vec::new() });
            changed.push((key, epoch, bits, fresh));
        }
        if !near.any() && changed.is_empty() {
            return;
        }
        // The changed tiles: their new bricks, and those beside a change.
        for (key, epoch, mut bits, fresh) in changed {
            let h = &held[&key];
            let index = &h.index;
            let tiles: Vec<&Index> = held.values().map(|other| &other.index).filter(|other| other.meets(index.low, index.high)).collect();
            let again: Vec<usize> = (0..h.bricks.len()).filter(|&n| fresh[n] || near.meets(&h.bricks[n])).collect();
            // (shared among the threads where there are many, as a new tile's are: see `faces::bits`)
            let worked = faces::bits(&again.iter().map(|&n| h.bricks[n]).collect::<Vec<Drawn>>(), &tiles);
            for (n, b) in again.into_iter().zip(worked) {
                bits[n] = b;
            }
            let h = held.get_mut(&key).expect("put in above");
            h.bits = bits;
            out.push(Ready { set, key, bricks: h.bricks.clone(), bits: h.bits.clone(), epoch });
        }
        // The tiles beside them: their bricks beside a change, given again if one's bits changed.
        let beside: Vec<Key> = held.iter().filter(|(other, h)| !out.iter().any(|r| r.set == set && r.key == **other) && near.reaches(&h.index)).map(|(other, _)| *other).collect();
        for other in beside {
            let h = &held[&other];
            let tiles: Vec<&Index> = held.values().map(|h| &h.index).filter(|i| i.meets(h.index.low, h.index.high)).collect();
            let mut found = Vec::new();
            let again: Vec<(usize, u8)> = h.bricks.iter().enumerate().filter(|(_, d)| near.meets(d)).map(|(n, d)| (n, faces::bits_of(d, &tiles, &mut found))).filter(|&(n, bits)| h.bits[n] != bits).collect();
            if !again.is_empty() {
                let h = held.get_mut(&other).expect("listed above");
                for (n, bits) in again {
                    h.bits[n] = bits;
                }
                out.push(Ready { set, key: other, bricks: h.bricks.clone(), bits: h.bits.clone(), epoch });
            }
        }
    }
}

/// What a brick's bits and the bits it gives its neighbours go by: its box
/// in half cells, and the sides of it it fills (see `faces`).
type Shape = faces::Boxed;

fn shape(d: &Drawn) -> Shape {
    let (low, high) = faces::boxed(d);
    (low, high, faces::fills(&d.0))
}

/// Where bricks changed: the squares of ground, [`SQUARE`] half cells a
/// side, that the boxes of the bricks that came or went touch. A brick
/// whose box touches no such square touches no brick that changed, so its
/// bits are as they were. (A brick that touches one may touch no change,
/// and is worked out again for nothing, which costs little.)
#[derive(Default)]
struct Near {
    squares: std::collections::HashSet<[i32; 2]>,
    /// the box round them all, in half cells
    low: [i32; 3],
    high: [i32; 3],
}

/// The side of a square of [`Near`], in half cells: 16 cells.
const SQUARE: i32 = 32;

impl Near {
    /// The squares a box touches, its edges included.
    fn squares_of(low: [i32; 3], high: [i32; 3]) -> impl Iterator<Item = [i32; 2]> {
        let (x, y) = (low[0].div_euclid(SQUARE)..=high[0].div_euclid(SQUARE), low[1].div_euclid(SQUARE)..=high[1].div_euclid(SQUARE));
        x.flat_map(move |i| y.clone().map(move |j| [i, j]))
    }

    fn mark(&mut self, d: &Drawn) {
        let (low, high) = faces::boxed(d);
        if self.squares.is_empty() {
            (self.low, self.high) = (low, high);
        }
        for k in 0..3 {
            (self.low[k], self.high[k]) = (self.low[k].min(low[k]), self.high[k].max(high[k]));
        }
        self.squares.extend(Near::squares_of(low, high));
    }

    fn any(&self) -> bool {
        !self.squares.is_empty()
    }

    /// Whether `d` may touch a brick that changed.
    fn meets(&self, d: &Drawn) -> bool {
        let (low, high) = faces::boxed(d);
        self.any() && (0..3).all(|k| low[k] <= self.high[k] && self.low[k] <= high[k]) && Near::squares_of(low, high).any(|s| self.squares.contains(&s))
    }

    /// Whether a brick of the tile `index` may touch one.
    fn reaches(&self, index: &Index) -> bool {
        self.any() && index.meets(self.low, self.high)
    }
}

/// Where the work is done: on a thread of its own, or here.
enum Work {
    // (none in a browser, which has no threads)
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Thread { asks: std::sync::mpsc::Sender<Ask>, answers: std::sync::mpsc::Receiver<Answer> },
    Here { kept: Kept, answers: VecDeque<Answer> },
}

/// The frame loop's side: it hands tiles over with [`Shown::tile`], and
/// takes what is ready with [`Shown::next`].
pub struct Shown {
    work: Work,
    /// asks handed over, and asks answered
    asked: u64,
    answered: u64,
    /// each set's number of times taken away; an answer for a set as it was before is dropped
    epochs: Vec<u64>,
    /// how many sets there are now
    count: usize,
    /// the layers seen through whose bits have come, for the card (see [`Shown::seen`])
    seen: Vec<(Layer, Vec<Seen>)>,
    /// each layer as the card has it: the [`print`] of its boxes, and the
    /// ask it was last given at for (an answer to an ask before it is older
    /// than what the card has, and dropped)
    laid: Vec<(Layer, u64, u64)>,
    /// what the card has of each tile, and the tiles to give it at once (see `given`)
    given: crate::given::Given,
}

impl Default for Shown {
    fn default() -> Shown {
        Shown::new()
    }
}

impl Shown {
    pub fn new() -> Shown {
        let here = || Work::Here { kept: Kept::new(), answers: VecDeque::new() };
        #[cfg(target_arch = "wasm32")]
        let work = here();
        // (with the bits off the thread has nothing to work out, and every tile is given as it is asked for)
        #[cfg(not(target_arch = "wasm32"))]
        let work = if !on() {
            here()
        } else {
            let (asks, taken) = std::sync::mpsc::channel::<Ask>();
            let (give, answers) = std::sync::mpsc::channel::<Answer>();
            let started = std::thread::Builder::new().name("visible faces".into()).spawn(move || {
                let mut kept = Kept::new();
                // (each wait takes every ask that has come since, up to a group's worth of bricks: see `GROUP`)
                while let Ok(first) = taken.recv() {
                    let (mut asks, mut bricks) = (Vec::new(), 0usize);
                    let mut next = Some(first);
                    while let Some(ask) = next.take() {
                        if let Ask::Tile { bricks: b, .. } = &ask {
                            bricks += b.len();
                        }
                        asks.push(ask);
                        if bricks < GROUP {
                            next = taken.try_recv().ok();
                        }
                    }
                    let (count, mut tiles, mut seen) = (asks.len() as u64, Vec::new(), Vec::new());
                    kept.take(asks, &mut tiles, &mut seen);
                    if give.send(Answer { asks: count, tiles, seen }).is_err() {
                        return;
                    }
                }
            });
            match started {
                Ok(_) => Work::Thread { asks, answers },
                Err(e) => {
                    eprintln!("brickloft: could not start the thread that works out which faces of the bricks can be seen ({e}); they are worked out on the window's thread, which slows each change.");
                    here()
                }
            }
        };
        Shown { work, asked: 0, answered: 0, epochs: vec![0], count: 1, seen: Vec::new(), laid: Vec::new(), given: Default::default() }
    }

    /// The tile `key` of `set` has these bricks now (none to take it away):
    /// a list of its own, or one shared with `tiles::Tiles` and never copied.
    pub fn tile(&mut self, set: usize, key: Key, bricks: impl Into<Arc<Vec<Drawn>>>) {
        if self.epochs.len() <= set {
            self.epochs.resize(set + 1, 0);
        }
        let epoch = self.epochs[set];
        let bricks = bricks.into();
        // (given to the card at once where the bits come from a thread; worked out here, they come in this frame)
        let first = matches!(self.work, Work::Thread { .. });
        self.given.asked(set, key, bricks.clone(), self.asked + 1, first);
        self.ask(Ask::Tile { set, key, epoch, bricks });
    }

    /// The layer `layer` of bricks seen through is `bricks` now, each with
    /// its box and key in `boxes` (see `faces::seen_bits`): handed back,
    /// with their bits, by [`Shown::take_seen`]. The card keeps the layer
    /// it has until then (see the top of this file).
    ///
    /// But where its set's bricks are those of the last frame coloured
    /// otherwise (`recoloured`), and the layer holds other bricks than the
    /// card's: then bricks have gone between it and the solid tiles, which
    /// are given at once (see `given`), and it is given at once too, every
    /// face drawn, and again with its bits when they come. Kept till then,
    /// a Canvas's picture made see-through was in neither (the solid tiles
    /// had let it go, and the layer did not yet have it), and made solid
    /// again was in both; the user (2026-11-25): "Setting transparency to
    /// anything other than 0 for Canvas results in a fully transparent
    /// (invisible) Canvas ... there is a significant delay between setting
    /// a new transparency value and seeing it render". A layer of the same
    /// bricks in other colours (a window's Transparency, whose panes are
    /// glass at every step) loses none, and waits for its bits as before;
    /// so does a layer changed with its bricks (a pond dug), whose old
    /// water stays a frame or two where every face drawn at each touch of
    /// the brush would darken it.
    pub fn seen(&mut self, layer: Layer, bricks: Vec<Seen>, boxes: Vec<(faces::Boxed, u64)>, recoloured: bool) {
        let n = self.asked + 1;
        let printed = recoloured.then(|| print(&boxes));
        let at = self.laid.iter().position(|(was, ..)| *was == layer);
        if let Some(printed) = printed.filter(|printed| at.is_none_or(|at| self.laid[at].1 != *printed)) {
            self.seen.retain(|(was, _)| *was != layer);
            // (their bits as they are asked for: every face, `faces::ALL`)
            self.seen.push((layer, bricks.clone()));
            self.laid.retain(|(was, ..)| *was != layer);
            self.laid.push((layer, printed, n));
        }
        self.ask(Ask::Seen { layer, bricks, boxes, n });
    }

    /// The layers seen through whose bits have come since the last call,
    /// each the last asked for of its layer: give each to the card. Those
    /// come with the groups of [`Shown::next`], so ask after it.
    pub fn take_seen(&mut self) -> Vec<(Layer, Vec<Seen>)> {
        std::mem::take(&mut self.seen)
    }

    /// Keep the sets of the edited form and of `others` other forms, those
    /// past them taken away, as `render::Renderer::sets` is told.
    pub fn sets(&mut self, others: usize) {
        let count = others + 1;
        if count < self.count {
            let till = self.count.min(self.epochs.len());
            for epoch in &mut self.epochs[count.min(till)..till] {
                *epoch += 1;
            }
            self.ask(Ask::Sets(count));
            self.given.sets(count);
        }
        self.count = count;
    }

    fn ask(&mut self, ask: Ask) {
        self.asked += 1;
        let ask = match &mut self.work {
            Work::Thread { asks, .. } => match asks.send(ask) {
                Ok(()) => return,
                // (the thread has stopped, which it does only if it panicked: the work is done here from now on)
                Err(std::sync::mpsc::SendError(ask)) => {
                    eprintln!("brickloft: the thread that works out which faces of the bricks can be seen has stopped; they are worked out on the window's thread from now on, and the tiles it had are drawn again.");
                    self.work = Work::Here { kept: Kept::new(), answers: VecDeque::new() };
                    ask
                }
            },
            Work::Here { .. } => ask,
        };
        if let Work::Here { kept, answers } = &mut self.work {
            let (mut tiles, mut seen) = (Vec::new(), Vec::new());
            kept.take(vec![ask], &mut tiles, &mut seen);
            answers.push_back(Answer { asks: 1, tiles, seen });
        }
    }

    /// The next group of tiles ready for the card, if one is: give every
    /// tile of it before the frame is drawn (see the top of this file).
    /// The tiles changed come first, each with every face (see `given`),
    /// then those whose bits have come.
    pub fn next(&mut self) -> Option<Vec<Ready>> {
        if let Some(group) = self.given.take_due() {
            return Some(group);
        }
        let answer = match &mut self.work {
            Work::Thread { answers, .. } => answers.try_recv().ok()?,
            Work::Here { answers, .. } => answers.pop_front()?,
        };
        self.answered += answer.asks;
        for (layer, bricks, n, printed) in answer.seen {
            // (a layer asked for before the one given at once: older than what the card has)
            match self.laid.iter_mut().find(|(was, ..)| *was == layer) {
                Some((_, _, since)) if n < *since => continue,
                Some(laid) => laid.1 = printed,
                None => self.laid.push((layer, printed, 0)),
            }
            self.seen.retain(|(was, _)| *was != layer);
            self.seen.push((layer, bricks));
        }
        let epochs = &self.epochs;
        let tiles = answer.tiles.into_iter().filter(|ready| epochs.get(ready.set) == Some(&ready.epoch) && ready.set < self.count).collect();
        Some(self.given.answered(tiles, self.answered))
    }

    /// Whether every tile handed over has been handed back, and the card
    /// has each with its own bits.
    pub fn idle(&self) -> bool {
        self.asked == self.answered && self.seen.is_empty() && self.given.settled()
    }

    /// Where the set stands, and how its grid is turned (see `given`).
    pub fn grid(&mut self, set: usize, at: three_d::Mat4) {
        self.given.grid(set, at);
    }

    /// The buried bricks near the camera at `eye` to give the card, where they change (see `given::NEAR`).
    pub fn near(&mut self, eye: three_d::Vec3) -> Vec<Ready> {
        self.given.near(eye)
    }

    /// Whether every tile handed over has been given to the card, with its
    /// bits or with every face: what a touch waits for to be on the screen.
    pub fn all_given(&self) -> bool {
        self.given.all_given() && (matches!(self.work, Work::Thread { .. }) || self.asked == self.answered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickloft_core::shapes::{CellBrick, Special, CUBE};

    fn brick(min: [i32; 3]) -> Drawn {
        (CellBrick { mask: CUBE, special: Special::NONE, min, ext: [1; 3] }, [200, 200, 200], [false; 3])
    }

    fn wait(shown: &mut Shown) -> Vec<Ready> {
        let mut all = Vec::new();
        let start = std::time::Instant::now();
        while !shown.idle() {
            assert!(start.elapsed().as_secs() < 10, "the thread answered nothing");
            all.extend(shown.next().into_iter().flatten());
        }
        all
    }

    /// A layer seen through comes back with the bits `faces::seen_bits`
    /// gives it, and not before they are worked out; a layer asked for
    /// again before its bits came comes once, as last asked.
    #[test]
    fn a_layer_seen_through_comes_with_its_bits() {
        let seen = |n: usize| Seen { look: 0, at: three_d::Mat4::from_scale(1.0), colour: [200, 40, 40, 120], form: n, bits: faces::ALL };
        let cube = |x: i32| (([2 * x, 0, 0], [2 * x + 2, 2, 2], faces::fills(&brick([x, 0, 0]).0)), 7u64);
        let mut shown = Shown::new();
        // (two panes of one glass side by side, then three)
        shown.seen(Layer::Clear, vec![seen(0), seen(1)], vec![cube(0), cube(1)], false);
        let boxes = vec![cube(0), cube(1), cube(2)];
        shown.seen(Layer::Clear, vec![seen(0), seen(1), seen(2)], boxes.clone(), false);
        assert!(!shown.idle(), "idle before the bits came");
        let mut got = Vec::new();
        let start = std::time::Instant::now();
        while !shown.idle() {
            assert!(start.elapsed().as_secs() < 10, "the thread answered nothing");
            shown.next();
            got.extend(shown.take_seen());
        }
        got.extend(shown.take_seen());
        let last = got.last().expect("the layer");
        assert_eq!(last.0, Layer::Clear);
        assert_eq!(last.1.iter().map(|b| b.bits).collect::<Vec<_>>(), faces::seen_bits(&boxes));
        assert_eq!(last.1.iter().map(|b| b.form).collect::<Vec<_>>(), [0, 1, 2]);
        // (the middle pane's sides towards the others hidden)
        assert_eq!(last.1[1].bits, faces::ALL & !0b11);
        assert!(got.len() <= 2 && shown.take_seen().is_empty());
    }

    /// Two cubes side by side in two tiles: each hides the other's face,
    /// and taking one away gives the other its face back, in one group.
    #[test]
    fn a_tile_comes_with_its_neighbours_bits() {
        let mut shown = Shown::new();
        shown.tile(0, [0, 0], vec![brick([0, 0, 0])]);
        shown.tile(0, [1, 0], vec![brick([1, 0, 0])]);
        let got = wait(&mut shown);
        let last = |key: Key| got.iter().rev().find(|r| r.key == key).map(|r| r.bits[0]);
        // (bit 1 is the high end of x, bit 0 the low end)
        assert_eq!(last([0, 0]), Some(faces::ALL & !0b10));
        assert_eq!(last([1, 0]), Some(faces::ALL & !0b01));
        shown.tile(0, [1, 0], Vec::new());
        let got = wait(&mut shown);
        assert!(got.iter().any(|r| r.key == [1, 0] && r.bricks.is_empty()));
        assert_eq!(got.iter().find(|r| r.key == [0, 0]).map(|r| r.bits[0]), Some(faces::ALL));
    }

    /// A block of cubes in four tiles, dug into a brick at a time across a
    /// tile's edge: the bits kept and worked out again where a brick
    /// changed are the bits worked out afresh for every brick.
    #[test]
    fn bits_kept_where_nothing_changed_are_right() {
        let tile_of = |b: &Drawn| [b.0.min[0].div_euclid(4), b.0.min[1].div_euclid(4)];
        let mut block: Vec<Drawn> = (0..8 * 8 * 3).map(|n| brick([n % 8, n / 8 % 8, n / 64])).collect();
        let mut shown = Shown::new();
        let mut drawn: BTreeMap<Key, (Arc<Vec<Drawn>>, Vec<u8>)> = BTreeMap::new();
        for dig in [[3, 3, 2], [4, 3, 2], [4, 3, 1], [3, 4, 2], [0, 0, 2]] {
            block.retain(|b| b.0.min != dig);
            let mut tiles: BTreeMap<Key, Vec<Drawn>> = [[0, 0], [0, 1], [1, 0], [1, 1]].into_iter().map(|k| (k, Vec::new())).collect();
            for b in &block {
                tiles.get_mut(&tile_of(b)).expect("four tiles").push(*b);
            }
            for (key, bricks) in &tiles {
                shown.tile(0, *key, bricks.clone());
            }
            for ready in wait(&mut shown) {
                drawn.insert(ready.key, (ready.bricks, ready.bits));
            }
            let indexes: Vec<Index> = tiles.values().map(|b| Index::of(b)).collect();
            let near: Vec<&Index> = indexes.iter().collect();
            for (key, (bricks, bits)) in &drawn {
                assert_eq!(bits, &faces::bits(bricks, &near), "tile {key:?} after digging {dig:?}");
            }
        }
    }

    /// A tile of a set taken away before its bits came is not handed back.
    #[test]
    fn a_set_taken_away_drops_its_tiles() {
        let mut shown = Shown::new();
        shown.sets(1);
        shown.tile(1, [0, 0], vec![brick([0, 0, 0])]);
        shown.sets(0);
        assert!(wait(&mut shown).iter().all(|r| r.set == 0));
    }
}
