//! The bricks of the form being edited, kept by the square of ground each
//! stands on, so that a change to a very large form gives the graphics
//! card only the squares it changed.
//!
//! The view gives the card a form's bricks as buffers of instances (see
//! `bricks`), and filling a buffer costs by its size: measured, 1.0 to 1.5
//! ms for the 28,000 bricks of a lawn 180 cells by 120, about 45
//! nanoseconds a brick. That is little to save on. A lawn ten times the
//! size would be 10 to 15 ms a touch, and a touch of the brush changes
//! the bricks of a few tiles of it only (a lawn is built in tiles so that
//! this is so: see `brickloft_core::grass`). So a form of many bricks is
//! divided among several buffers, a set for each tile of ground, and only
//! the tiles whose bricks changed are filled again.
//!
//! A tile costs a draw call for each brick shape in it at every frame,
//! whether anything changes or not, so a form has no more tiles than its
//! size earns it: one for every [`EACH`] bricks, and a form smaller than
//! twice that is one tile, drawn exactly as if this were not here.
//!
//! The other way was one buffer with a tile's bricks in a part of it,
//! filled a part at a time (`InstanceBuffer::fill_subset`). A touch
//! changes how many bricks a tile has as well as which, so each part
//! would need room to grow into and be moved when it outgrew it: an
//! allocator, to save a few draw calls.
//!
//! What is here is the keeping and the comparing, which need no graphics
//! card and are tested without one. The buffers are filled in `lib.rs`
//! with what [`Tiles::take`] says has changed.

use brickloft_core::shapes::CellBrick;
use std::collections::BTreeMap;
use std::sync::Arc;

/// What one brick is drawn from: the brick, its colour, and along which
/// axes it is drawn half a cell further than its cell: a placed brick that
/// stands a unit off the cells it is built on (see
/// `brickloft_core::bricks::Brick::odd`).
pub type Drawn = (CellBrick, [u8; 3], [bool; 3]);

/// How many bricks earn a form one more tile.
///
/// Filling a buffer was measured at about 45 nanoseconds a brick. A
/// touch on a form of `n` bricks in `t` tiles fills about `4 n / t`
/// bricks' worth (a touch reaches four tiles or so, and fewer where the
/// tiles are large), and every frame draws `t` tiles for each of some
/// dozen shapes. At 16,000 bricks a tile a touch fills 3 ms of buffers at
/// the most, whatever the form's size. What a tile's draw calls cost a
/// frame was not measured apart from the rest: a lawn of 86,000 bricks in
/// four tiles and one of 28,000 in one both took 1.0 ms a frame to draw.
pub const EACH: usize = 16_000;

/// The most tiles a form is divided into, however many bricks it has.
pub const MOST: usize = 64;

/// The least a tile is along each side, in cells: the size a lawn is built
/// in (`brickloft_core::grass::TILE`), so that a tile here is one or more
/// whole tiles there, and never part of one.
pub const LEAST: i32 = brickloft_core::grass::TILE;

/// Which tile a brick is in: the one its lowest corner is in.
pub type Key = [i32; 2];

/// The side of a tile that holds the whole form, wherever it is: every
/// brick is then in the tile numbered 0, 0. Not a size, since tiles lie
/// on a lattice from the form's own zero and a form that reaches to both
/// sides of zero is in two tiles each way however large they are.
const WHOLE: i32 = i32::MAX;

/// A form's bricks by tile, each tile's list shared: by the view, by
/// `shown`'s thread, by the renderer that keeps it (`bricks::Held`) and,
/// where a form was coloured and sorted on another thread, by the
/// [`Sorted`] it came in. A tile was copied to be handed over, 1.4 million
/// bricks of a lawn at each wave of its plants (waves39); shared, a tile
/// that is as it was is the same list, and handing one over copies none.
#[derive(Default)]
pub struct Tiles {
    /// how many cells a tile is along each side now, or [`WHOLE`]; 0 before any bricks have been taken
    side: i32,
    held: BTreeMap<Key, Arc<Vec<Drawn>>>,
}

/// A form's bricks sorted into tiles away from the window's thread (see
/// [`sorted`]), for [`Tiles::adopt`]: the side, and each tile's bricks.
#[derive(Debug, Default, PartialEq)]
pub struct Sorted {
    pub side: i32,
    pub tiles: BTreeMap<Key, Arc<Vec<Drawn>>>,
}

/// `bricks` sorted into tiles as [`Tiles::take`] sorts them for a form
/// whose tiles were `was` cells a side (0 for none), on any thread: what a
/// join's thread does for each form, so that the window's thread is left
/// to compare the tiles (see `state::drawing`).
pub fn sorted(bricks: impl Iterator<Item = Drawn> + Clone, was: i32) -> Sorted {
    let (mut side, mut held) = (was, BTreeMap::<Key, Vec<Drawn>>::new());
    sort(&mut side, &mut held, bricks, |drawn| [drawn.0.min[0], drawn.0.min[1]], false);
    Sorted { side, tiles: held.into_iter().map(|(key, tile)| (key, Arc::new(tile))).collect() }
}

/// What [`Tiles::take`] found changed.
#[derive(Debug, Default, PartialEq)]
pub struct Changed {
    /// the tiles whose bricks are not what they were, the new ones among them
    pub now: Vec<Key>,
    /// the tiles that had bricks and have none
    pub gone: Vec<Key>,
}

impl Tiles {
    /// The side of a tile for a form of `bricks` bricks whose lowest
    /// corners are in the cells from `lo` to before `hi`: the least that
    /// divides it into no more tiles than its bricks earn it (see [`EACH`]).
    ///
    /// Or the side held, `was`, where it is half that and divides the form
    /// into no more than twice as many tiles: a form that has grown keeps
    /// its tiles a while longer. (A form that has shrunk takes the larger
    /// side at once, which it then keeps if it grows again.) A side that
    /// changes makes every tile another tile, all given to the card again:
    /// a touch that grew the Blades lawn 1000 by 800 past a tile's edge
    /// filled every brick of it again, 50 to 95 ms in that frame.
    fn side_for(lo: [i32; 2], hi: [i32; 2], bricks: usize, was: i32) -> i32 {
        let most = (bricks / EACH).clamp(1, MOST);
        if most == 1 {
            return WHOLE;
        }
        let mut side = LEAST;
        let count = |side: i32| (0..2).map(|k| ((hi[k] - 1).div_euclid(side) - lo[k].div_euclid(side) + 1).max(1) as usize).product::<usize>();
        // (while halving the tiles' number can still help: a form about its own zero is four tiles at the fewest)
        while count(side) > most && count(side) > 4 {
            side *= 2;
        }
        if was != WHOLE && was == side / 2 && count(was) <= 2 * most {
            return was;
        }
        side
    }

    /// Take the form's bricks as they now are, and say which tiles differ
    /// from what was held. The bricks of a tile are compared as they come,
    /// in order: a build that lays the same bricks in another order is
    /// taken for another build, which costs a tile's bricks given to the
    /// card once more and nothing else.
    pub fn take(&mut self, bricks: impl Iterator<Item = Drawn> + Clone) -> Changed {
        sort(&mut self.side, &mut self.held, bricks, |drawn| [drawn.0.min[0], drawn.0.min[1]], false)
    }

    /// Take the form's bricks as sorted elsewhere ([`sorted`]), and say
    /// which tiles differ from what was held, as [`Tiles::take`] does: a
    /// tile is the same if it is the very list held, or its bricks are the
    /// same in the same order (then the list held is kept, which the card
    /// has). Tiles of another side are other tiles, all of them changed.
    pub fn adopt(&mut self, sorted: &Sorted) -> Changed {
        let mut changed = Changed::default();
        let mut held = std::mem::take(&mut self.held);
        if sorted.side != self.side {
            changed.gone = std::mem::take(&mut held).into_keys().collect();
            self.side = sorted.side;
        }
        for (key, tile) in &sorted.tiles {
            match held.remove(key) {
                Some(was) if Arc::ptr_eq(&was, tile) || was == *tile => {
                    self.held.insert(*key, was);
                }
                _ => {
                    changed.now.push(*key);
                    self.held.insert(*key, tile.clone());
                }
            }
        }
        changed.gone.extend(held.into_keys());
        changed.gone.retain(|key| !sorted.tiles.contains_key(key));
        changed
    }

    /// The bricks held for a tile.
    pub fn of(&self, key: &Key) -> &[Drawn] {
        self.held.get(key).map_or(&[], |bricks| bricks)
    }

    /// The bricks held for a tile, shared and not copied: for `shown`.
    pub fn shared(&self, key: &Key) -> Arc<Vec<Drawn>> {
        self.held.get(key).cloned().unwrap_or_default()
    }

    /// The tiles held.
    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        self.held.keys()
    }

    /// How many bricks are held in all.
    pub fn count(&self) -> usize {
        self.held.values().map(|bricks| bricks.len()).sum()
    }
}

/// One brick of the form being edited as it was built, as [`Parts`]
/// keeps it: the brick, and its shade of the form's pattern (0 where it
/// has none).
pub type Part = (CellBrick, u8);

/// The bricks of the form being edited as they were built, before they
/// are coloured, kept by tile as [`Tiles`] keeps them coloured.
///
/// [`Tiles`] colours every brick of the form, and then finds the tiles
/// whose coloured bricks changed: on the Blades lawn 1000 by 800, 1.57
/// million bricks, a touch of the brush spent 160 to 240 ms colouring and
/// 42 ms sorting into tiles to find the four tiles it had changed (step 0
/// in docs/performance.md). A brick's colour is a matter of the brick, its
/// shade and how the form is painted, and of nothing else of the build
/// (`state::Painter`), so the tiles are found from the bricks as built,
/// and only those found changed are coloured, where the painting is the
/// same; all of them where it is not.
///
/// The other way was to have the build say which tiles it changed: a lawn
/// knows (`brickloft_core::grass::kept`), but no other form does, and a
/// lawn too large to keep lays every tile again. Comparing the bricks
/// costs a copy of each and a comparison, 10 to 20 ms for the lawn above.
#[derive(Default)]
pub struct Parts {
    side: i32,
    held: BTreeMap<Key, Vec<Part>>,
}

impl Parts {
    /// Take the form's bricks as built, with their shades (as many as the
    /// bricks, or none), and say which tiles differ from what was held;
    /// with `fresh`, every tile there is now, whether it differs or not,
    /// since it is to be coloured again.
    pub fn take(&mut self, bricks: &[CellBrick], shades: &[u8], fresh: bool) -> Changed {
        let shade = |n: usize| shades.get(n).copied().unwrap_or(0);
        sort(&mut self.side, &mut self.held, bricks.iter().enumerate().map(|(n, b)| (*b, shade(n))), |part| [part.0.min[0], part.0.min[1]], fresh)
    }

    /// The bricks held for a tile.
    pub fn of(&self, key: &Key) -> &[Part] {
        self.held.get(key).map_or(&[], |bricks| bricks)
    }

    /// The tiles held.
    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        self.held.keys()
    }
}

/// Sort `items` into tiles of the side their number and reach earns them,
/// in place of those `held`, and say which tiles differ from what was held
/// (every tile there is now, with `fresh`). `corner` is the cell an item's
/// lowest corner is in, which its tile goes by. `side` is the side of the
/// tiles held.
fn sort<T: PartialEq + Clone, H: Held<T>>(side_held: &mut i32, held: &mut BTreeMap<Key, H>, items: impl Iterator<Item = T> + Clone, corner: impl Fn(&T) -> [i32; 2], fresh: bool) -> Changed {
    // (once through them for how many there are and how far they reach, which the tiles' size goes by)
    let (mut count, mut lo, mut hi) = (0, [i32::MAX; 2], [i32::MIN; 2]);
    for item in items.clone() {
        let at = corner(&item);
        count += 1;
        (lo, hi) = ([lo[0].min(at[0]), lo[1].min(at[1])], [hi[0].max(at[0] + 1), hi[1].max(at[1] + 1)]);
    }
    let side = Tiles::side_for(lo, hi, count, *side_held);
    let mut changed = Changed::default();
    if side != *side_held {
        // (tiles of another size are other tiles: all that were held are gone)
        changed.gone = std::mem::take(held).into_keys().collect();
        *side_held = side;
    }
    // Each item to its tile, compared as it comes with the item the tile
    // held in its place. A tile is copied out only from its first item
    // that differs, so a tile that is as it was is the list it was, kept,
    // and a large form a touch changed in a few tiles is read once and
    // written in those few. Copied whole and compared after, taking the
    // lawn of 130,000 bricks below was 2.0 ms, and so it is 0.8
    // (`how_long_taking_a_lawn_is`); the 1.77 million of the Blades lawn
    // 1000 by 800 took 25 to 34 ms a touch.
    //
    // A build lays its bricks a tile at a time, so the next item is
    // nearly always of the tile the last was: that tile is kept in hand,
    // and the table of tiles is looked in only when the tile changes.
    // Looked in for every brick, taking a lawn of 130,000 bricks was 6 to
    // 7 ms, and so it is 3.5 (`how_long_taking_a_lawn_is`, below).
    enum Fill<T> {
        /// as many items as these have been the tile's own, in order
        Same(usize),
        New(Vec<T>),
    }
    let empty: &[T] = &[];
    let mut now: BTreeMap<Key, Fill<T>> = BTreeMap::new();
    let mut hand: Option<(Key, Fill<T>, &[T])> = None;
    for item in items {
        let key = if side == WHOLE { [0, 0] } else { corner(&item).map(|c| c.div_euclid(side)) };
        if hand.as_ref().is_none_or(|(at, ..)| *at != key) {
            let was = held.get(&key).map_or(empty, |was| was.items());
            if let Some((at, fill, _)) = hand.replace((key, now.remove(&key).unwrap_or(Fill::Same(0)), was)) {
                now.insert(at, fill);
            }
        }
        let (_, fill, was) = hand.as_mut().unwrap();
        match fill {
            Fill::Same(n) if was.get(*n) == Some(&item) => *n += 1,
            Fill::Same(n) => {
                // (Given the room the tile filled the last time, which is near what it will fill now: grown as its bricks came, taking 130,000 bricks was 2.5 ms, and so it is 2.0.)
                let mut tile = Vec::with_capacity(was.len() + was.len() / 16);
                tile.extend_from_slice(&was[..*n]);
                tile.push(item);
                *fill = Fill::New(tile);
            }
            Fill::New(tile) => tile.push(item),
        }
    }
    if let Some((at, fill, _)) = hand {
        now.insert(at, fill);
    }
    changed.gone.extend(held.keys().filter(|key| !now.contains_key(*key)).copied());
    let mut kept = BTreeMap::new();
    for (key, fill) in now {
        let tile = match fill {
            Fill::Same(n) => {
                let was = held.remove(&key).unwrap_or_else(|| H::from(Vec::new()));
                // (a tile that ended early has lost its last items: changed)
                if n < was.items().len() || fresh {
                    changed.now.push(key);
                }
                was.truncated(n)
            }
            Fill::New(tile) => {
                changed.now.push(key);
                H::from(tile)
            }
        };
        kept.insert(key, tile);
    }
    // (a tile gone and come again in one go, as when the size changed, is one that is new)
    changed.gone.retain(|key| !changed.now.contains(key));
    *held = kept;
    changed
}

/// A tile's list as [`sort`] holds it: a list of its own ([`Parts`]) or
/// a shared one ([`Tiles`]).
trait Held<T>: From<Vec<T>> {
    fn items(&self) -> &[T];
    /// the first `n` items (a shared list is copied only where it is cut short, which a tile that lost its last bricks is)
    fn truncated(self, n: usize) -> Self;
}

impl<T> Held<T> for Vec<T> {
    fn items(&self) -> &[T] {
        self
    }
    fn truncated(mut self, n: usize) -> Self {
        self.truncate(n);
        self
    }
}

impl<T: Clone> Held<T> for Arc<Vec<T>> {
    fn items(&self) -> &[T] {
        self
    }
    fn truncated(self, n: usize) -> Self {
        if n >= self.len() {
            return self;
        }
        Arc::new(self[..n].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickloft_core::shapes::{Special, CUBE};

    fn brick(x: i32, y: i32, z: i32) -> Drawn {
        (CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, z], ext: [1; 3] }, [10, 20, 30], [false; 3])
    }

    /// A field of bricks, as many as earn it every tile it lies in: `across` tiles' width by `along` of the least size, from 40 cells below zero each way (so it lies in one tile more each way than that), each brick with a number of its own for a colour.
    fn field(across: i32, along: i32) -> Vec<Drawn> {
        let each = (EACH as i32 * 2).div_euclid(LEAST * LEAST) + 1;
        (0..along * LEAST).flat_map(|y| (0..across * LEAST).flat_map(move |x| (0..each).map(move |z| (CellBrick { special: Special::NONE, mask: CUBE, min: [x - 40, y - 40, z], ext: [1; 3] }, [(x & 255) as u8, (y & 255) as u8, z as u8], [false; 3])))).collect()
    }

    #[test]
    fn only_the_tiles_whose_bricks_changed_are_said_to_have() {
        let mut tiles = Tiles::default();
        let first = field(4, 3);
        // (tiles to the left of and below zero too)
        let all = tiles.take(first.iter().copied());
        assert_eq!((all.now.len(), all.gone.len(), tiles.count()), (5 * 4, 0, first.len()));
        assert!(tiles.of(&[-2, -2]).len() > 0 && tiles.of(&[-2, -2]).iter().all(|(b, ..)| b.min[0] < -32 && b.min[1] < -32));
        // the same again: nothing
        assert_eq!(tiles.take(first.iter().copied()), Changed::default());
        // one brick moved within its tile, one recoloured in another: those two tiles and no more
        let mut second = first.clone();
        let (moved, recoloured) = (second.iter().position(|(b, ..)| b.min == [5, 5, 0]).unwrap(), second.iter().position(|(b, ..)| b.min == [40, 5, 0]).unwrap());
        second[moved].0.min[2] = 99;
        second[recoloured].1 = [1, 2, 3];
        let some = tiles.take(second.iter().copied());
        assert_eq!((some.now, some.gone), (vec![[0, 0], [1, 0]], vec![]));
        assert!(tiles.of(&[1, 0]).contains(&second[recoloured]));
        // a tile emptied is gone, and the rest are as they were
        let third: Vec<Drawn> = second.iter().copied().filter(|(b, ..)| b.min[0] < 64).collect();
        let last = tiles.take(third.iter().copied());
        assert!(last.now.is_empty() && last.gone.len() == 4 && last.gone.iter().all(|key| key[0] == 2), "{last:?}");
    }

    #[test]
    fn a_form_of_few_bricks_is_one_tile_however_far_it_reaches() {
        let mut tiles = Tiles::default();
        // (to both sides of zero, each way)
        let few: Vec<Drawn> = (-20..20).flat_map(|i| (-20..20).map(move |j| brick(i * 30, j * 30, 0))).collect();
        let all = tiles.take(few.iter().copied());
        assert_eq!((all.now.len(), tiles.count()), (1, 1600));
    }

    #[test]
    fn a_form_too_large_for_the_most_tiles_has_larger_ones() {
        let mut tiles = Tiles::default();
        // 9 tiles by 9 of the least size, which is over the most however many bricks: tiles of twice the side, 5 by 5
        let large = field(8, 8);
        assert_eq!(tiles.take(large.iter().copied()).now.len(), 25);
        // a quarter of the field lies in 5 tiles by 5 of the least size and has the bricks for them: all of those are new, and the larger tiles that are no tile's number now are gone
        let quarter = field(4, 4);
        let changed = tiles.take(quarter.iter().copied());
        assert_eq!((changed.now.len(), changed.gone.len(), tiles.count()), (25, 9, quarter.len()));
    }

    /// A lawn of over a hundred thousand bricks, as the view takes it: each brick with a colour for its part.
    fn lawn(touches: &[(f64, f64)]) -> Vec<Drawn> {
        use brickloft_core::spec::{build, Form, Spec};
        use brickloft_core::grass::Grass;
        use brickloft_core::DVec3;
        let pulls = touches.iter().map(|(x, y)| (DVec3::new(*x, *y, 0.5), DVec3::new(20.0, 0.0, 7.0))).collect();
        // (dry: a pond's level is found from the whole of the ground)
        let spec = Spec { form: Form::Landscape, points: vec![DVec3::new(-99.5, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(100.5, 0.5, 0.5)], radius: 120.0, rise: Some(5.0), grass: Grass { water: 0, ..Grass::default() }, pulls, ..Spec::default() };
        let built = build(&spec).unwrap();
        built.bricks.iter().zip(&built.shades).map(|(b, shade)| (*b, [*shade, 100, 50], [false; 3])).collect()
    }

    #[test]
    fn a_touch_on_a_large_lawn_changes_a_few_of_its_tiles() {
        let mut tiles = Tiles::default();
        let before = lawn(&[(-150.5, 40.5), (90.5, -60.5)]);
        let all = tiles.take(before.iter().copied());
        assert!(before.len() > 6 * EACH && all.now.len() >= 6, "{} bricks in {} tiles", before.len(), all.now.len());
        // one more touch, 20 in range, near one end
        let after = lawn(&[(-150.5, 40.5), (90.5, -60.5), (-60.5, -30.5)]);
        let changed = tiles.take(after.iter().copied());
        let given: usize = changed.now.iter().map(|key| tiles.of(key).len()).sum();
        assert!(!changed.now.is_empty() && changed.gone.is_empty());
        // (a touch 40 across with a blade's reach round it lies in four tiles at most, of the lawn's six or more)
        assert!(changed.now.len() <= 4 && given * 10 <= after.len() * 7, "{} of {} tiles changed: {given} of {} bricks to give the card again", changed.now.len(), all.now.len(), after.len());
    }

    /// Parts taken one build after another are the parts each build
    /// sorted into tiles afresh, of the side held: each tile holds every
    /// brick whose corner is in it, in the build's order, and nothing
    /// else. Changed are the tiles whose bricks differ from what they held,
    /// and no others; gone, those that held bricks and hold none.
    #[test]
    fn parts_taken_one_build_after_another_are_the_parts_sorted_afresh() {
        let built = |touches: &[(f64, f64)]| -> (Vec<CellBrick>, Vec<u8>) {
            let drawn = lawn(touches);
            (drawn.iter().map(|d| d.0).collect(), drawn.iter().map(|d| d.1[0]).collect())
        };
        let mut parts = Parts::default();
        let mut were: BTreeMap<Key, Vec<Part>> = BTreeMap::new();
        let builds = [vec![(-150.5, 40.5)], vec![(-150.5, 40.5), (90.5, -60.5)], vec![(-150.5, 40.5), (90.5, -60.5)], vec![(90.5, -60.5)], vec![(90.5, -60.5), (-60.5, -30.5), (150.5, 50.5)]];
        for (n, touches) in builds.iter().enumerate() {
            let (bricks, shades) = built(touches);
            let changed = parts.take(&bricks, &shades, false);
            let side = parts.side;
            let mut afresh: BTreeMap<Key, Vec<Part>> = BTreeMap::new();
            for (b, shade) in bricks.iter().zip(&shades) {
                afresh.entry([b.min[0].div_euclid(side), b.min[1].div_euclid(side)]).or_default().push((*b, *shade));
            }
            assert!(parts.held == afresh, "build {n}: not the parts sorted afresh");
            let differ: Vec<Key> = afresh.iter().filter(|(key, tile)| were.get(*key) != Some(*tile)).map(|(key, _)| *key).collect();
            let gone: Vec<Key> = were.keys().filter(|key| !afresh.contains_key(*key)).copied().collect();
            assert_eq!((&changed.now, &changed.gone), (&differ, &gone), "build {n}");
            // (the same build again changes nothing; the first touch's lawn, taken back, a few tiles)
            assert!(n != 2 || differ.is_empty());
            assert!(n != 3 || (1..=4).contains(&differ.len()), "{} tiles", differ.len());
            were = afresh;
        }
        // fresh, every tile is said to have changed, and what is held is the same
        let (bricks, shades) = built(&builds[4]);
        let changed = parts.take(&bricks, &shades, true);
        assert!(changed.now.len() == were.len() && changed.gone.is_empty() && parts.held == were);
    }

    /// A form grown past what its tiles' side divides into the most tiles
    /// keeps that side, up to twice as many tiles: a side changed is every
    /// tile given to the card again.
    #[test]
    fn a_form_grown_a_little_keeps_its_tiles() {
        let mut tiles = Tiles::default();
        let field_of = |across: i32, along: i32, each: i32| -> Vec<Drawn> { (0..along * LEAST).flat_map(|y| (0..across * LEAST).flat_map(move |x| (0..each).map(move |z| (CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, z], ext: [1; 3] }, [1, 2, 3], [false; 3])))).collect() };
        // 8 by 8 tiles of the least side, with the bricks for the most and no more
        let each = (MOST as i32 * EACH as i32 + 64 * LEAST * LEAST - 1) / (64 * LEAST * LEAST);
        tiles.take(field_of(8, 8, each).into_iter());
        assert_eq!((tiles.side, tiles.keys().count()), (LEAST, 64));
        // a row of tiles more is more than the most, and is kept at the least side
        let grown = field_of(8, 9, each);
        let changed = tiles.take(grown.iter().copied());
        assert_eq!((tiles.side, changed.now.len(), changed.gone.len()), (LEAST, 8, 0));
        // fresh, the same bricks would be tiles twice the side
        assert_eq!(Tiles::default().take(grown.iter().copied()).now.len(), 4 * 5);
    }

    /// Not a test: how long taking a large lawn's bricks is. Run by name with `--release -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn how_long_taking_a_lawn_is() {
        let (before, after) = (lawn(&[(-150.5, 40.5), (90.5, -60.5)]), lawn(&[(-150.5, 40.5), (90.5, -60.5), (-60.5, -30.5)]));
        let mut tiles = Tiles::default();
        let mut least = [std::time::Duration::MAX; 2];
        for _ in 0..20 {
            for (n, bricks) in [&before, &after].into_iter().enumerate() {
                let at = std::time::Instant::now();
                std::hint::black_box(tiles.take(bricks.iter().copied()));
                least[n] = least[n].min(at.elapsed());
            }
        }
        println!("taking {} bricks: {:?}, and after a touch {:?}", before.len(), least[0], least[1]);
    }
}
