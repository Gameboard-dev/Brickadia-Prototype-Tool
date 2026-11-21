//! What the card has of each tile, kept on the frame loop's side of
//! `shown`: a tile changed is given to the card at once with every face,
//! and with its visible-face bits when they come from `shown`'s thread.
//!
//! Given to the card only once its bits had come, a touch of the brush on
//! the lawn 300 by 240 took 325 ms from the touch to its bricks on the
//! screen, where it took 47 with no bits (docs/performance.md, "Branch A,
//! face bits off the window's thread"). So a tile changed is given in the
//! frame its bricks are made, every face drawn, and drawn as before once
//! its bits come.
//!
//! A tile given before its bits leaves its neighbours as they were: a face
//! of theirs that a brick of the tile hid, and that brick gone, would show
//! a hole through to the sky until the bits came. So while a tile waits
//! for its bits, every face of the tiles beside it that touches the box its
//! bricks had is drawn as well, and taken away again when the bits come.
//! A tile's faces towards a change are a few hundred of its 16,000 bricks.
//!
//! And the bricks with no face to show, which the renderers leave out
//! (`bricks::parts`), are given to the card as a tile of their own where
//! they are near the camera ([`Given::near`]), so that from inside a solid
//! the faces round the camera are drawn (see [`NEAR`]).

use crate::faces::{self, ALL};
use crate::shown::Ready;
use crate::tiles::{Drawn, Key};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use three_d::{InnerSpace, Mat4, SquareMatrix, Vec3};

/// How near the camera, in cells, a brick's hidden faces are drawn: from
/// the camera to the nearest point of the brick's box. The shaders read it
/// (brick.vert, and Vulkan's look.vert, look.mesh and box.mesh).
///
/// The user (2026-11-21): when the camera goes inside the oak, "it should
/// recompute which faces are no longer hidden, so you can see the bricks
/// inside directly enclosing the camera, like LEGO Worlds does it." The
/// bricks round the camera are those touching the brick it is in, and the
/// lawns' and the trees' bricks are 1 to 4 cells across, so 4 cells reaches
/// past the brick the camera is in to the ones round it. Larger costs more
/// for nothing: the hidden faces drawn grow as the cube of the radius, and
/// from outside a solid they lie behind its surface, so they change no
/// pixel (the depth test throws them away) while costing the card.
pub const NEAR: f32 = 4.0;

/// How far the camera may move from where the buried bricks near it were
/// last picked before they are picked again, in cells: they are picked to
/// [`NEAR`] plus this, so that what is given covers the radius wherever
/// the camera is in between.
const NEAR_MOVE: f32 = 4.0;

/// The tile the buried bricks near the camera are given as: no tile of
/// ground is there (a tile is 32 cells across or more).
pub const NEAR_KEY: Key = [i32::MIN, i32::MIN];

/// The bits a buried brick near the camera is given with: no face of its
/// own, which the shaders draw within [`NEAR`] of the camera; the bit past
/// the six is so that the brick is not left out as one with no faces.
pub const BURIED: u8 = 0b100_0000;

/// A box in half cells, as `faces::boxed` gives one: low corner and high.
type Box3 = ([i32; 3], [i32; 3]);

/// One tile as the card has it, or is about to.
struct Tile {
    bricks: Arc<Vec<Drawn>>,
    /// each brick's bits as `shown`'s thread last worked them out; every face while the tile waits for them
    bits: Vec<u8>,
    /// the box round its bricks (low past high when it has none)
    low: [i32; 3],
    high: [i32; 3],
    /// the number of the last ask of it (see `Shown::asked`)
    asked: u64,
    /// while the tile waits for its bits: the box round every brick it has had since they last came, where a face beside it may have been hidden by one gone
    was: Option<Box3>,
    /// the bits the card has, where it shows more faces than `bits` (those towards a tile waiting)
    card: Option<Vec<u8>>,
}

/// Every set's tiles as the card has them, and the tiles to give it at once.
#[derive(Default)]
pub struct Given {
    sets: Vec<BTreeMap<Key, Tile>>,
    /// tiles asked for and not yet given, each with the ask that put it here, given a few milliseconds' worth a frame
    due: VecDeque<(usize, Key, u64)>,
    /// how many tiles show faces towards a tile waiting (`Tile::card`)
    widened: usize,
    /// each set's grid, from its lattice to the world (see `render::Renderer::set_grid`)
    grids: Vec<Mat4>,
    /// each set's buried bricks near the camera as the card has them: where on its lattice they were picked round (none if not), and whether any were
    near: Vec<(Option<Vec3>, bool)>,
}

/// The box round `bricks`, in half cells.
fn box_of(bricks: &[Drawn]) -> Box3 {
    bricks.iter().fold(([i32::MAX; 3], [i32::MIN; 3]), |(lo, hi), d| {
        let (l, h) = faces::boxed(d);
        ([0, 1, 2].map(|k| lo[k].min(l[k])), [0, 1, 2].map(|k| hi[k].max(h[k])))
    })
}

/// Whether two boxes meet, touching included.
fn meet((l1, h1): Box3, (l2, h2): Box3) -> bool {
    (0..3).all(|k| l1[k] <= h2[k] && l2[k] <= h1[k])
}

/// `bits` with every face of `bricks` that lies on a box of `boxes` set:
/// its plane within the box along its axis, and across the plane its face
/// and the box overlapping. A face a brick gone may have hidden is one of
/// these.
fn towards(bricks: &[Drawn], bits: &[u8], boxes: &[Box3]) -> Vec<u8> {
    bricks
        .iter()
        .zip(bits)
        .map(|(d, &bits)| {
            if bits == ALL {
                return bits;
            }
            let (lo, hi) = faces::boxed(d);
            let mut bits = bits;
            for &(bl, bh) in boxes.iter().filter(|&&b| meet((lo, hi), b)) {
                for side in 0..6 {
                    let a = side / 2;
                    let plane = if side % 2 == 1 { hi[a] } else { lo[a] };
                    if bl[a] <= plane && plane <= bh[a] && (0..3).filter(|&k| k != a).all(|k| lo[k] < bh[k] && bl[k] < hi[k]) {
                        bits |= 1 << side;
                    }
                }
            }
            bits
        })
        .collect()
}

impl Given {
    /// The tile `key` of `set` was asked for with these bricks, by the ask
    /// numbered `n`; `first` gives it to the card at once, every face
    /// drawn (where the bits are worked out on a thread).
    pub fn asked(&mut self, set: usize, key: Key, bricks: Arc<Vec<Drawn>>, n: u64, first: bool) {
        if self.sets.len() <= set {
            self.sets.resize_with(set + 1, BTreeMap::new);
        }
        let tiles = &mut self.sets[set];
        let old = tiles.remove(&key);
        let was = old.as_ref().map(|old| {
            let b = (old.low, old.high);
            old.was.map_or(b, |w| ([0, 1, 2].map(|k| w.0[k].min(b.0[k])), [0, 1, 2].map(|k| w.1[k].max(b.1[k]))))
        });
        if old.as_ref().is_some_and(|old| old.card.is_some()) {
            self.widened -= 1;
        }
        let (low, high) = box_of(&bricks);
        let bits = vec![ALL; bricks.len()];
        tiles.insert(key, Tile { bricks, bits, low, high, asked: n, was: was.or(Some(([i32::MAX; 3], [i32::MIN; 3]))), card: None });
        if first {
            self.due.push_back((set, key, n));
        }
    }

    /// The boxes of the tiles of `set` waiting for their bits, but `key`'s, that meet `low` to `high`.
    fn waiting(&self, set: usize, key: Key, b: Box3) -> Vec<Box3> {
        self.sets[set].iter().filter(|(k, _)| **k != key).filter_map(|(_, t)| t.was).filter(|&w| meet(w, b)).collect()
    }

    /// Give the tile `key` of `set` the bits it is to have on the card:
    /// its own, with the faces towards the tiles waiting beside it. The
    /// tile's [`Ready`], if the card is to have it again (`always`, or what
    /// the card has differs).
    fn give(&mut self, set: usize, key: Key, always: bool) -> Option<Ready> {
        let t = &self.sets[set][&key];
        let boxes = self.waiting(set, key, (t.low, t.high));
        let card = if boxes.is_empty() { None } else { Some(towards(&t.bricks, &t.bits, &boxes)).filter(|c| *c != t.bits) };
        let t = self.sets[set].get_mut(&key).expect("looked at above");
        if !always && card == t.card {
            return None;
        }
        self.widened = self.widened + card.is_some() as usize - t.card.is_some() as usize;
        let bits = card.clone().unwrap_or_else(|| t.bits.clone());
        t.card = card;
        Some(Ready::new(set, key, t.bricks.clone(), bits))
    }

    /// The next tile due to be given at once, with every face, and the
    /// tiles beside it with their faces towards it: one group, so that
    /// none of their faces shows a hole for a frame. None when no tile is
    /// due.
    pub fn take_due(&mut self) -> Option<Vec<Ready>> {
        while let Some((set, key, n)) = self.due.pop_front() {
            // (a tile asked for again since, or whose bits have come, is given by that)
            let Some(t) = self.sets.get(set).and_then(|tiles| tiles.get(&key)).filter(|t| t.asked == n && t.was.is_some()) else { continue };
            let was = t.was.expect("filtered");
            let mut group = vec![Ready::new(set, key, t.bricks.clone(), t.bits.clone())];
            let beside: Vec<Key> = self.sets[set].iter().filter(|(k, t)| **k != key && t.was.is_none() && meet((t.low, t.high), was)).map(|(k, _)| *k).collect();
            for other in beside {
                group.extend(self.give(set, other, false));
            }
            return Some(group);
        }
        None
    }

    /// A group of tiles come from `shown`'s thread, after its asks up to
    /// the one numbered `answered`: what of it the card is to have. A tile
    /// asked for again since is left for the answer to that ask (it is
    /// drawn with every face till then); the rest take their bits, and the
    /// tiles that showed faces towards one of them waiting no longer do.
    pub fn answered(&mut self, group: Vec<Ready>, answered: u64) -> Vec<Ready> {
        let mut fresh = Vec::new();
        for ready in group {
            let Some(t) = self.sets.get_mut(ready.set).and_then(|tiles| tiles.get_mut(&ready.key)) else { continue };
            if t.asked > answered {
                continue;
            }
            t.bits = ready.bits;
            fresh.push((ready.set, ready.key));
            // (the buried bricks near the camera are picked again, should the tile be among them)
            if let Some(near) = self.near.get_mut(ready.set) {
                near.0 = None;
            }
        }
        // (every tile asked for up to here has its bits: those in no group too, a tile of a set taken away)
        for tiles in &mut self.sets {
            for t in tiles.values_mut().filter(|t| t.asked <= answered) {
                t.was = None;
            }
        }
        let mut out = Vec::new();
        for &(set, key) in &fresh {
            out.extend(self.give(set, key, true));
            if self.sets[set][&key].bricks.is_empty() {
                self.sets[set].remove(&key);
            }
        }
        if self.widened > 0 {
            let wide: Vec<(usize, Key)> = self.sets.iter().enumerate().flat_map(|(set, tiles)| tiles.iter().filter(|(_, t)| t.card.is_some()).map(move |(k, _)| (set, *k))).filter(|w| !fresh.contains(w)).collect();
            for (set, key) in wide {
                out.extend(self.give(set, key, false));
            }
        }
        out
    }

    /// Keep the sets up to `count`, those past it taken away (see `Shown::sets`).
    pub fn sets(&mut self, count: usize) {
        for tiles in self.sets.iter().skip(count) {
            self.widened -= tiles.values().filter(|t| t.card.is_some()).count();
        }
        self.sets.truncate(count);
        self.due.retain(|(set, _, _)| *set < count);
        self.near.truncate(count);
    }

    /// Where the set stands, and how its grid is turned.
    pub fn grid(&mut self, set: usize, at: Mat4) {
        if self.grids.len() <= set {
            self.grids.resize(set + 1, Mat4::identity());
        }
        if self.grids[set] != at {
            self.grids[set] = at;
            if let Some(near) = self.near.get_mut(set) {
                near.0 = None;
            }
        }
    }

    /// The buried bricks near the camera at `eye`, as a tile of each set
    /// ([`NEAR_KEY`]), where they are to change: those whose bits came as
    /// none, within [`NEAR`] and [`NEAR_MOVE`] of it. Picked again only
    /// when the camera has moved [`NEAR_MOVE`] or a tile's bits came, so
    /// mostly nothing; a pick looks at the tiles whose box is that near,
    /// a few at most.
    pub fn near(&mut self, eye: Vec3) -> Vec<Ready> {
        let mut out = Vec::new();
        self.near.resize(self.sets.len(), (None, false));
        for set in 0..self.sets.len() {
            let grid = self.grids.get(set).copied().unwrap_or(Mat4::identity());
            let on = grid.invert().unwrap_or(Mat4::identity()) * eye.extend(1.0);
            let on = on.truncate() / on.w;
            if self.near[set].0.is_some_and(|at| (at - on).magnitude() < NEAR_MOVE) {
                continue;
            }
            // (in half cells, as the boxes are)
            let reach = 2.0 * (NEAR + NEAR_MOVE);
            let (e, r2) = (on * 2.0, reach * reach);
            let ball = ([0, 1, 2].map(|k| (e[k] - reach).floor() as i32), [0, 1, 2].map(|k| (e[k] + reach).ceil() as i32));
            let mut bricks = Vec::new();
            for t in self.sets[set].values().filter(|t| t.was.is_none() && meet((t.low, t.high), ball)) {
                for (d, _) in t.bricks.iter().zip(&t.bits).filter(|(_, &b)| b == 0) {
                    let (lo, hi) = faces::boxed(d);
                    let gap = [0, 1, 2].map(|k| (lo[k] as f32 - e[k]).max(e[k] - hi[k] as f32).max(0.0));
                    if gap[0] * gap[0] + gap[1] * gap[1] + gap[2] * gap[2] <= r2 {
                        bricks.push(*d);
                    }
                }
            }
            let had = self.near[set].1;
            self.near[set] = (Some(on), !bricks.is_empty());
            if had || !bricks.is_empty() {
                let bits = vec![BURIED; bricks.len()];
                out.push(Ready::new(set, NEAR_KEY, Arc::new(bricks), bits));
            }
        }
        out
    }

    /// Whether every tile asked for has been given to the card.
    pub fn all_given(&self) -> bool {
        self.due.is_empty()
    }

    /// Whether every tile on the card has its own bits, and no more faces.
    pub fn settled(&self) -> bool {
        self.due.is_empty() && self.widened == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickloft_core::shapes::{CellBrick, Special, CUBE};

    fn brick(min: [i32; 3]) -> Drawn {
        (CellBrick { mask: CUBE, special: Special::NONE, min, ext: [1; 3] }, [200, 200, 200], [false; 3])
    }

    /// Only the faces of a brick that lie on a box are added: a cube
    /// beside a box along x gains its face towards it, and no other.
    #[test]
    fn the_faces_towards_a_box_are_those_on_it() {
        let cube = [brick([0, 0, 0])];
        // (the box past the cube's high x face: half cells 2 to 4 along x)
        let added = towards(&cube, &[0], &[([2, 0, 0], [4, 2, 2])]);
        assert_eq!(added, [0b10]);
        assert_eq!(towards(&cube, &[0], &[([4, 0, 0], [6, 2, 2])]), [0]);
    }

    /// A tile changed is given at once with every face; the tile beside it,
    /// whose face towards it was hidden, shows that face until the bits
    /// come, and then has its own again.
    #[test]
    fn a_change_is_given_at_once_and_its_neighbour_shows_its_faces_towards_it() {
        let mut given = Given::default();
        let (a, b) = (Arc::new(vec![brick([0, 0, 0])]), Arc::new(vec![brick([1, 0, 0])]));
        given.asked(0, [0, 0], a.clone(), 1, true);
        given.asked(0, [1, 0], b.clone(), 2, true);
        while given.take_due().is_some() {}
        let out = given.answered(vec![Ready::new(0, [0, 0], a.clone(), vec![ALL & !0b10]), Ready::new(0, [1, 0], b.clone(), vec![ALL & !0b01])], 2);
        assert_eq!(out.len(), 2);
        assert!(given.settled());
        // the second tile changed: given at once with every face, and the first with its face towards it
        given.asked(0, [1, 0], Arc::new(Vec::new()), 3, true);
        let group = given.take_due().expect("due");
        assert!(group[0].key == [1, 0] && group[0].bricks.is_empty());
        assert_eq!(group.iter().find(|r| r.key == [0, 0]).map(|r| r.bits[0]), Some(ALL));
        assert!(!given.settled());
        // its bits come: the first has its own again
        let out = given.answered(vec![Ready::new(0, [1, 0], Arc::new(Vec::new()), Vec::new()), Ready::new(0, [0, 0], a.clone(), vec![ALL])], 3);
        assert!(out.iter().any(|r| r.key == [0, 0] && r.bits == [ALL]));
        assert!(given.settled());
    }

    /// The buried brick in the middle of a block is given near the camera
    /// inside the block, and taken away when the camera leaves.
    #[test]
    fn buried_bricks_are_given_near_the_camera() {
        let mut given = Given::default();
        let block: Vec<Drawn> = (0..27).map(|n| brick([n % 3, n / 3 % 3, n / 9])).collect();
        let bits: Vec<u8> = (0..27).map(|n| if n == 13 { 0 } else { ALL }).collect();
        let block = Arc::new(block);
        given.asked(0, [0, 0], block.clone(), 1, false);
        given.answered(vec![Ready::new(0, [0, 0], block, bits)], 1);
        let near = given.near(Vec3::new(1.5, 1.5, 1.5));
        assert!(near.len() == 1 && near[0].key == NEAR_KEY && near[0].bricks.len() == 1 && near[0].bits == [BURIED]);
        assert!(given.near(Vec3::new(1.6, 1.5, 1.5)).is_empty(), "picked again for a small move");
        let gone = given.near(Vec3::new(100.0, 1.5, 1.5));
        assert!(gone.len() == 1 && gone[0].bricks.is_empty());
    }

    /// An answer for a tile asked for again since is not given: the card
    /// keeps the newer bricks.
    #[test]
    fn an_answer_older_than_the_tile_is_left() {
        let mut given = Given::default();
        let (old, new) = (Arc::new(vec![brick([0, 0, 0])]), Arc::new(vec![brick([0, 0, 0]), brick([0, 0, 1])]));
        given.asked(0, [0, 0], old.clone(), 1, true);
        given.asked(0, [0, 0], new.clone(), 2, true);
        let group = given.take_due().expect("the newer ask");
        assert_eq!(group[0].bricks.len(), 2);
        assert!(given.answered(vec![Ready::new(0, [0, 0], old, vec![ALL])], 1).is_empty());
        assert_eq!(given.answered(vec![Ready::new(0, [0, 0], new, vec![ALL, ALL])], 2).len(), 1);
    }
}
