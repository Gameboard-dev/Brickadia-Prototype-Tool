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
//! A tile is not drawn until its bits come, and comes with the new bits of
//! its neighbours, in one group: given first with every face and its bits
//! later, a neighbour whose face it no longer covers would show a hole
//! through it until they came. A group is the tiles of every change the
//! thread took at once, each with its bits as they are after the last of
//! them, so that what the card has is right whenever a whole group has
//! been given. The cost is a frame or two more from a touch to its bricks
//! drawn, while the thread works.
//!
//! The browser has no threads (`wasm32-unknown-unknown`), so there, and
//! wherever a thread cannot be started, the same work is done in place, as
//! it is asked for.

use crate::faces::{self, Index};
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

/// What the frame loop asks of the thread, in the order it asks.
enum Ask {
    Tile { set: usize, key: Key, epoch: u64, bricks: Vec<Drawn> },
    /// keep the sets up to this one, those past it taken away
    Sets(usize),
}

/// What the thread hands back: how many asks it took, and the group of
/// tiles they changed.
struct Answer {
    asks: u64,
    tiles: Vec<Ready>,
}

/// How many bricks of changed tiles the thread takes into one group at
/// most: about what the frame loop gives the card in its few milliseconds
/// a frame (some 45 nanoseconds a brick, see `tiles`), so that a change of
/// every tile of a large lawn comes in many groups, given over many
/// frames, and not in one.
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

    /// Take the tile `key` of `set` as it now is, and put into `out` it and
    /// each tile beside it whose bricks' bits the change altered.
    ///
    /// Which faces can be seen is worked out for the tile's bricks, against
    /// its own and its neighbours'. A brick of a tile beside it whose box
    /// meets the tile's, as it was or as it is, may have a face hidden or
    /// shown by the change: those are worked out again.
    fn tile(&mut self, set: usize, key: Key, epoch: u64, bricks: Vec<Drawn>, out: &mut Vec<Ready>) {
        if self.sets.len() <= set {
            self.sets.resize_with(set + 1, BTreeMap::new);
        }
        let (held, bricks) = (&mut self.sets[set], Arc::new(bricks));
        if !self.on {
            out.push(Ready { set, key, bits: vec![faces::ALL; bricks.len()], bricks, epoch });
            return;
        }
        let was = held.remove(&key).map(|held| (held.index.low, held.index.high));
        let index = Index::of(&bricks);
        let now = (!bricks.is_empty()).then_some((index.low, index.high));
        let bits = if now.is_some() {
            let near: Vec<&Index> = std::iter::once(&index).chain(held.values().map(|held| &held.index).filter(|other| other.meets(index.low, index.high))).collect();
            faces::bits(&bricks, &near)
        } else {
            Vec::new()
        };
        out.push(Ready { set, key, bricks: bricks.clone(), bits: bits.clone(), epoch });
        if now.is_some() {
            held.insert(key, Held { bricks, index, bits });
        }
        // (the bricks beside the tile, as it reached before and reaches now)
        let reach: Vec<([i32; 3], [i32; 3])> = was.into_iter().chain(now).collect();
        let beside: Vec<Key> = held.iter().filter(|(other, h)| **other != key && reach.iter().any(|&(low, high)| h.index.meets(low, high))).map(|(other, _)| *other).collect();
        for other in beside {
            let h = &held[&other];
            let near: Vec<&Index> = held.values().map(|h| &h.index).filter(|i| i.meets(h.index.low, h.index.high)).collect();
            let mut found = Vec::new();
            let again: Vec<(usize, u8)> = h
                .bricks
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    let (lo, hi) = faces::boxed(d);
                    reach.iter().any(|&(low, high)| (0..3).all(|k| lo[k] <= high[k] && low[k] <= hi[k]))
                })
                .map(|(n, d)| (n, faces::bits_of(d, &near, &mut found)))
                .filter(|&(n, bits)| h.bits[n] != bits)
                .collect();
            if !again.is_empty() {
                let h = held.get_mut(&other).expect("listed above");
                for (n, bits) in again {
                    h.bits[n] = bits;
                }
                out.push(Ready { set, key: other, bricks: h.bricks.clone(), bits: h.bits.clone(), epoch });
            }
        }
    }

    fn take(&mut self, ask: Ask, out: &mut Vec<Ready>) {
        match ask {
            Ask::Tile { set, key, epoch, bricks } => self.tile(set, key, epoch, bricks, out),
            Ask::Sets(count) => self.sets.truncate(count),
        }
    }
}

/// Each tile in a group once, as the last change in it left the tile: a
/// tile changed and then its neighbour's bits changed again by the next
/// tile is given to the card once, not twice.
fn once_each(tiles: Vec<Ready>) -> Vec<Ready> {
    let mut last: BTreeMap<(usize, Key), Ready> = BTreeMap::new();
    for ready in tiles {
        last.insert((ready.set, ready.key), ready);
    }
    last.into_values().collect()
}

/// Where the work is done: on a thread of its own, or here.
enum Work {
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
        #[cfg(not(target_arch = "wasm32"))]
        let work = {
            let (asks, taken) = std::sync::mpsc::channel::<Ask>();
            let (give, answers) = std::sync::mpsc::channel::<Answer>();
            let started = std::thread::Builder::new().name("visible faces".into()).spawn(move || {
                let mut kept = Kept::new();
                // (each wait takes every ask that has come since, up to a group's worth of bricks: see `GROUP`)
                while let Ok(first) = taken.recv() {
                    let (mut asks, mut bricks, mut tiles) = (0u64, 0usize, Vec::new());
                    let mut next = Some(first);
                    while let Some(ask) = next.take() {
                        asks += 1;
                        if let Ask::Tile { bricks: b, .. } = &ask {
                            bricks += b.len();
                        }
                        kept.take(ask, &mut tiles);
                        if bricks < GROUP {
                            next = taken.try_recv().ok();
                        }
                    }
                    if give.send(Answer { asks, tiles: once_each(tiles) }).is_err() {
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
        Shown { work, asked: 0, answered: 0, epochs: vec![0], count: 1 }
    }

    /// The tile `key` of `set` has these bricks now (none to take it away).
    pub fn tile(&mut self, set: usize, key: Key, bricks: Vec<Drawn>) {
        if self.epochs.len() <= set {
            self.epochs.resize(set + 1, 0);
        }
        let epoch = self.epochs[set];
        self.ask(Ask::Tile { set, key, epoch, bricks });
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
            let mut tiles = Vec::new();
            kept.take(ask, &mut tiles);
            answers.push_back(Answer { asks: 1, tiles });
        }
    }

    /// The next group of tiles ready for the card, if one is: give every
    /// tile of it before the frame is drawn (see the top of this file).
    pub fn next(&mut self) -> Option<Vec<Ready>> {
        let answer = match &mut self.work {
            Work::Thread { answers, .. } => answers.try_recv().ok()?,
            Work::Here { answers, .. } => answers.pop_front()?,
        };
        self.answered += answer.asks;
        let epochs = &self.epochs;
        Some(answer.tiles.into_iter().filter(|ready| epochs.get(ready.set) == Some(&ready.epoch) && ready.set < self.count).collect())
    }

    /// Whether every tile handed over has been handed back.
    pub fn idle(&self) -> bool {
        self.asked == self.answered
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
