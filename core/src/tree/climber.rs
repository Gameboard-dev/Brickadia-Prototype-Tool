//! Ivy and vines on a tree: its Ivy box (the user, 2026-11-22: "For Oak
//! trees, and some other trees, they frequently appear in nature with Ivy
//! growing around them ... For Jungle trees, Ivy doesn't make sense and the
//! tickbox is for Vines instead ... If the tree is too small or isn't seen
//! with Ivy/Vines in real life then it doesn't appear").
//!
//! **Which kinds** ([`Plant::climber`]). Common ivy, *Hedera helix*, is a
//! climber of Europe's woods that roots into bark and climbs most
//! broadleaf trees and many conifers; an old oak with its trunk and lower
//! limbs clad in ivy is the picture of it
//! (<https://en.wikipedia.org/wiki/Hedera_helix>). Of the kinds here it is
//! given to:
//!
//! - the **oak**, whose rough furrowed bark it holds best;
//! - the **beech**, smooth-barked, which carries it in woods and hedgerows;
//! - the **birch**, which carries it too (a birch's trunk is about three
//!   cells across at any height here, so only one given a wider trunk is
//!   big enough: see below);
//! - the **Scots pine**, whose tall bare trunk ivy climbs in British and
//!   European pinewoods.
//!
//! And not to: the weeping **willow**, whose curtains hang to the ground
//! round its trunk, so ivy on it would not be seen; the Japanese **cherry**,
//! a tree of gardens kept clear and seen in blossom on a short trunk; the
//! **spruce** (Pine), whose boughs reach the ground and whose shade ivy
//! does not climb into; the **cypress**, leafy to its foot; the palms,
//! cacti and succulents of warm dry climates, where ivy is not.
//!
//! Lianas, woody climbers rooted in the ground that climb to a
//! rainforest's canopy and hang from it, are as much a part of a tropical
//! forest's tall trees (<https://en.wikipedia.org/wiki/Liana>). The
//! **kapok** has them, as Vines. The palms do not: a palm has no limbs to
//! run out on and sheds its fronds, and lianas are rare on them. The
//! banana, the tree fern and bamboo are understorey, too small and soft.
//!
//! **Big enough** ([`climber_fits`]): ivy on a tree 40 tall or more whose
//! trunk is at least [`LEAST_CLIMBED_TRUNK`] cells from its middle to its
//! side at its foot, four cells across; a patch of ivy is two or three
//! cells thick, and on a thinner trunk it was the trunk's own width again.
//! Vines on a kapok 70 tall or more, as a landscape's lianas are, whose
//! crown is high enough to hang from.
//!
//! **How it is grown.** After the tree, from its skeleton (its trunk and
//! the limbs that leave it, [`super::Limb`]) and from numbers of its own,
//! so that a tree with its box unticked is the tree it was, part for part.
//! A strand climbs the trunk, wandering a little round it; at each step
//! the bark's surface is found by walking out from the trunk's middle
//! until the tree's wood is left (its distance, the parts' own, which is
//! exact), and a thin stem is laid along it. Patches of leaves are
//! flattened balls lying against the bark, their middle just outside it
//! and their inner side a little into it, so that every patch touches the
//! wood and none floats, and none goes deeper into the bark than half a
//! patch's thickness: a brick takes the part it is deepest in, so a cell
//! deeper than that is bark. Some strands go on up the main limbs, on
//! their tops and sides. Vines are a liana's growth (`jungle::liana`):
//! thick stems up the trunk, runs out along the main limbs with leaves
//! in the light, and stems hanging from under the limbs, straight or in
//! loops.
//!
//! **How far it has grown** (the tree's `growth`, [`GROWTH`]; the user,
//! 2026-11-22: "For vines and for ivy, there should be a slider that
//! determines its length (vines) of extent of growth (ivy)"). Ivy takes
//! years to climb a tree: young, it is a few strands at the trunk's foot;
//! old, it clads the trunk and the main limbs in a thick coat. Lianas
//! run further along the limbs and hang further down as they grow. The
//! slider reads 0 to 100 and starts at 50, the look the box had before
//! it, and every amount is a factor that is exactly 1 (or a term that
//! is exactly 0) there, with the same numbers drawn in the same order, so
//! a tree at 50 is the tree it was, brick for brick (pinned in
//! `tests/pinned.rs`). Under 50 the strands are shorter and fewer and
//! climb no limbs at 0; over 50 they reach the fork, go on along every
//! main limb and carry more patches, closer together. Vines keep their
//! stems up the trunk, which a liana has from the ground, and their
//! runs along the limbs and the stems hanging from them grow longer, at
//! the most to near the ground.
//!
//! One solid with the tree, fitted with it at the closest fit, so the
//! ivy's outline is as exact as the leaves' are and no brick of it can
//! share a cell with one of the tree (the user's rule, 2026-11-21: never
//! a coarser outline for fewer bricks).

use super::succulent::disc;
use super::*;
use std::f64::consts::FRAC_PI_2;

/// What climbs a tree: ivy, or a rainforest's vines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Climber {
    Ivy,
    Vines,
}

impl Climber {
    /// Its name on the tree's box, and in a note.
    pub fn title(self) -> &'static str {
        match self {
            Climber::Ivy => "Ivy",
            Climber::Vines => "Vines",
        }
    }

    /// Its Growth slider's label on the tree: how far ivy has grown, and
    /// how long vines are (the user's words: "its length (vines) of extent
    /// of growth (ivy)").
    pub fn growth_label(self) -> &'static str {
        match self {
            Climber::Ivy => "Ivy growth",
            Climber::Vines => "Vine length",
        }
    }

    /// The least height of a tree it is grown on, in cells.
    pub fn least_height(self) -> f64 {
        match self {
            Climber::Ivy => 40.0,
            Climber::Vines => 70.0,
        }
    }
}

/// The least a trunk is from its middle to its side at the foot, in cells,
/// for ivy: four cells across. Ivy two or three cells thick on a trunk
/// three across (a birch's) doubled its width.
pub const LEAST_CLIMBED_TRUNK: f64 = 2.0;

/// How far a tree's ivy has grown, or how long its vines are (`growth`):
/// the least, the most, and where it starts, the look the box had before
/// the setting (see the notes above).
pub const GROWTH: (i32, i32, i32) = (0, 100, 50);

/// A tree's `growth` from -1 (the least) through 0 (its start) to 1 (the
/// most): exactly 0 at the start, so that every amount below that goes by
/// it is the amount it was.
fn grown(tree: &Tree) -> f64 {
    (tree.growth.clamp(GROWTH.0, GROWTH.1) - GROWTH.2) as f64 / (GROWTH.1 - GROWTH.2) as f64
}

/// `at` (the value at the start) moved by `d` ([`grown`]) towards `most`
/// for `d` over 0 and scaled by `1 + low * d` under it: `at` itself at 0.
fn toward(at: f64, d: f64, most: f64, low: f64) -> f64 {
    if d > 0.0 {
        at + (most - at) * d
    } else {
        at * (1.0 + low * d)
    }
}

/// Why a tree has no climber where its box is ticked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unfit {
    /// nothing climbs this kind in nature, or nothing that would be seen
    Kind,
    /// it is `height` tall, under its climber's least
    Short { height: f64, least: f64 },
    /// its trunk's foot is `across` cells across, under four
    Thin { across: f64 },
}

/// The habit a tree's trunk is grown by, for its width: a broadleaf's, or
/// the kapok's (grown by the broadleaf rule within `jungle::kapok`).
fn habit_of(kind: Kind) -> Option<&'static Habit> {
    match kind.plant().grow {
        Grow::Broadleaf { habit, .. } => Some(habit),
        _ if kind == Kind::Kapok => Some(&jungle::KAPOK),
        _ => None,
    }
}

/// What climbs `tree` at `height` with its box ticked, or why nothing
/// does: its kind's climber, where the tree is tall enough and, for ivy,
/// its trunk wide enough (see the notes above). Worked out from the same
/// rule the trunk is grown by ([`trunk_girth`]), without growing it, so
/// the panel can ask it every frame.
pub fn climber_fits(tree: &Tree, height: f64) -> Result<Climber, Unfit> {
    let climber = tree.kind.plant().climber.ok_or(Unfit::Kind)?;
    if height < climber.least_height() {
        return Err(Unfit::Short { height, least: climber.least_height() });
    }
    if climber == Climber::Ivy {
        let girth = habit_of(tree.kind).map_or(0.0, |habit| trunk_girth(habit, height, tree.stout()).1);
        // (a trunk's size on the lattice, from its middle to a face, as `Grown::trunk` lays it)
        let face = (girth - 0.5).round() + 0.5;
        if face < LEAST_CLIMBED_TRUNK {
            return Err(Unfit::Thin { across: 2.0 * face });
        }
    }
    Ok(climber)
}

/// Untick a plant's Ivy box where nothing would be grown for it, and say
/// why (the user's rule: a setting that falls back says what was built
/// and why, and its control shows it). `None` where it is unticked or
/// grown as asked.
pub fn settle(spec: &mut crate::spec::Spec) -> Option<String> {
    let tree = &mut spec.tree;
    if !tree.ivy {
        return None;
    }
    let height = spec.rise.unwrap_or(Tree::usual_size(tree.kind).0);
    let why = climber_fits(tree, height).err()?;
    tree.ivy = false;
    let name = tree.kind.plant().word;
    let what = tree.kind.plant().climber.map_or("Ivy", Climber::title);
    Some(match why {
        Unfit::Kind => format!("{what} is left off: a {name} is not a tree ivy or vines grow on."),
        Unfit::Short { height, least } => format!("{what} is left off: this {name} is {} tall, and {} is grown on one {least} tall or more. Make it taller and tick it again.", height.round(), what.to_lowercase()),
        Unfit::Thin { across } => format!("{what} is left off: this {name}'s trunk is {across} cells across at its foot, and ivy is grown on one 4 across or more, where it does not hide the trunk's shape. Widen the trunk, or make the tree taller, and tick it again."),
    })
}

/// Grow `tree`'s climber on what `g` has grown of it, `height` tall: ivy
/// or vines (see the notes above). The tree's own parts and limbs are
/// left as they are; the climber's are added after them.
pub(super) fn grow(g: &mut Grown, tree: &Tree, height: f64, climber: Climber) {
    if g.limbs.is_empty() {
        return;
    }
    // (numbers of its own, so the tree's are drawn as they were whether or not it carries ivy)
    let kept = std::mem::replace(&mut g.numbers, crate::pattern::Numbers(tree.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x1717_C11B));
    let wood = Wood::of(g);
    let d = grown(tree);
    match climber {
        Climber::Ivy => ivy(g, &wood, d),
        Climber::Vines => vines(g, &wood, height, d),
    }
    g.numbers = kept;
}

/// The tree's wood (its trunk's and limbs' parts) as it was before the
/// climber, to find the bark by: each part and its box, so that a part
/// whose box is further than the nearest found so far is passed over.
/// A few thousand parts, asked some thousands of times: tens of
/// milliseconds for a large oak, against seconds for its fit, and no
/// grid to build as `Model` files parts in.
struct Wood {
    parts: Vec<(Shape, DVec3, DVec3)>,
}

impl Wood {
    fn of(g: &Grown) -> Wood {
        Wood::with(g, |shade| matches!(shade, TRUNK | LIMB))
    }

    /// The same of the parts whose colour number `keep` keeps: the crown's,
    /// everything grown before the climber but the wood.
    fn with(g: &Grown, keep: impl Fn(u8) -> bool) -> Wood {
        Wood { parts: g.parts.iter().filter(|p| keep(p.shade)).map(|p| { let (lo, hi) = p.shape.bounds(); (p.shape, lo, hi) }).collect() }
    }

    /// How far `p` is from the wood: under 0 inside it.
    fn distance(&self, p: DVec3) -> f64 {
        let mut best = f64::MAX;
        for (shape, lo, hi) in &self.parts {
            if (*lo - p).max(p - *hi).max(DVec3::ZERO).length() < best {
                best = best.min(shape.distance(p));
            }
        }
        best
    }

    /// Where the bark is, walking from `from` (inside the wood) along
    /// `way`: the first place a quarter cell out of it, and how far out
    /// that is. `None` if `from` is not in the wood or no bark is within
    /// `reach`.
    fn bark(&self, from: DVec3, way: DVec3, reach: f64) -> Option<(DVec3, f64)> {
        if self.distance(from) > 0.0 {
            return None;
        }
        let mut r = 0.0;
        while r < reach {
            r += 0.25;
            if self.distance(from + way * r) > 0.0 {
                return Some((from + way * r, r));
            }
        }
        None
    }
}

/// The main limbs: those of the first level, which leave the trunk or the
/// stem it carries on up as (a beech's, a kapok's), the thickest first.
fn main_limbs(g: &Grown) -> Vec<Limb> {
    let mut limbs: Vec<Limb> = g.limbs.iter().filter(|l| l.level == 1 && l.path.len() >= 2 && l.radius[0] >= 1.0).cloned().collect();
    limbs.sort_by(|a, b| b.radius[0].total_cmp(&a.radius[0]));
    limbs
}

/// The point `s` of the way along a path, and the way it heads there.
fn along(path: &[DVec3], s: f64) -> (DVec3, DVec3) {
    let lengths: Vec<f64> = path.windows(2).map(|w| w[0].distance(w[1])).collect();
    let mut left = s.max(0.0) * lengths.iter().sum::<f64>();
    for (i, l) in lengths.iter().enumerate() {
        if left <= *l || i + 1 == lengths.len() {
            let t = (left / l.max(1e-9)).min(1.0);
            return (path[i].lerp(path[i + 1], t), (path[i + 1] - path[i]).try_normalize().unwrap_or(DVec3::Z));
        }
        left -= l;
    }
    (path[0], DVec3::Z)
}

/// The two ways square to `ahead`: the one nearest straight up (or along
/// x, for a limb that is upright), and the one square to both.
fn square_to(ahead: DVec3) -> (DVec3, DVec3) {
    let up = (DVec3::Z - ahead * ahead.z).try_normalize().unwrap_or_else(|| (DVec3::X - ahead * ahead.x).normalize());
    (up, ahead.cross(up))
}

/// A patch of leaves lying against bark at `on`, facing out along `out`,
/// `up` the way it is longest along (the trunk's or the limb's): a
/// flattened ball whose middle is three fifths of its thickness out from
/// the bark, so that its inner side is two fifths into it and it touches,
/// with now and then a smaller spray standing out from it. Its width
/// across the bark is held to what a trunk of `round` radius stays under,
/// so that its edges lie against the bark and do not stand off it. Laid
/// as `lay` says ([`Lay`]); its numbers are drawn whether it is laid or not.
fn patch(g: &mut Grown, on: DVec3, out: DVec3, up: DVec3, round: f64, lay: &Lay) {
    let thick = g.between(0.9, 1.3) * lay.flat;
    let (long, wide) = (g.between(1.6, 3.0), g.between(1.5, 2.8).min(0.8 * round + 0.6));
    let middle = on + out * thick * 0.6;
    let laid = on.z <= lay.cut;
    if laid {
        disc(g, middle, out, up, DVec3::new(thick, long, wide), IVY);
    }
    if g.unit() < 0.35 * lay.flat {
        let side = out.cross(up).normalize_or_zero();
        let at = middle + out * thick * 0.7 + up * g.between(-1.5, 0.5) + side * g.between(-1.0, 1.0);
        let (r, thin) = (g.between(1.0, 1.5), g.between(0.8, 1.0));
        if laid {
            disc(g, at, out, up, DVec3::new(thin, r, r), IVY);
        }
    }
}

/// How ivy is laid: what it is at its start ([`Lay::START`]), cut to a
/// height under it, or grown on over it.
#[derive(Clone, Copy)]
struct Lay {
    /// nothing is laid whose place on the bark is higher (under the start)
    cut: f64,
    /// a patch's thickness, and its chance of a spray, against its start's
    flat: f64,
    /// the share of what is left to a patch's chance that is given it
    denser: f64,
    /// a step up the bark, against its start's
    closer: f64,
}

impl Lay {
    const START: Lay = Lay { cut: f64::INFINITY, flat: 1.0, denser: 0.0, closer: 1.0 };
}

/// A strand of ivy up the trunk: the way round it that it starts, how far
/// it sways and where in its sway, how high it has climbed and its last
/// stem, so that one grown on carries on from where it stopped.
struct Strand {
    start: f64,
    sway: f64,
    phase: f64,
    z: f64,
    was: Option<DVec3>,
}

/// Climb `strand` up `trunk` (its top at `top`, `foot` its radius at the
/// ground) to `to`, a stem along the bark and patches on it, thick near
/// the foot and thinner up the trunk.
#[allow(clippy::too_many_arguments)]
fn climb_trunk(g: &mut Grown, wood: &Wood, trunk: &Limb, top: f64, foot: f64, strand: &mut Strand, to: f64, lay: &Lay) {
    while strand.z < to {
        let turn = strand.start + strand.sway * (strand.z / 7.0 + strand.phase).sin();
        let way = DVec3::new(turn.cos(), turn.sin(), 0.0);
        let (middle, _) = along(&trunk.path, strand.z / top.max(1e-9));
        if let Some((on, r)) = wood.bark(DVec3::new(middle.x, middle.y, strand.z), way, 4.0 * foot + 8.0) {
            let stem = on + way * 0.35;
            if let Some(was) = strand.was.filter(|_| stem.z <= lay.cut) {
                g.cone(was, stem, 0.6, 0.6, IVY_STEM);
            }
            strand.was = Some(stem);
            let chance = 0.9 - 0.35 * strand.z / top.max(1e-9);
            if g.unit() < chance + (1.0 - chance) * lay.denser {
                patch(g, on, way, DVec3::Z, r, lay);
            }
        }
        strand.z += g.between(1.4, 2.2) * lay.closer;
    }
}

/// A run of ivy along a main limb: the side of it it keeps to and where
/// in its wander, how far along it is (a share of the limb's length) and
/// its last stem, so that one grown on carries on from where it stopped.
struct Run {
    side: f64,
    phase: f64,
    s: f64,
    was: Option<DVec3>,
}

/// Run `run` along `limb` to `end` of its length, on its top and sides,
/// passing over where `crotch` says the limb is still among the others
/// leaving the trunk, and stopping where a part of `crown` would cover it.
#[allow(clippy::too_many_arguments)]
fn climb_limb(g: &mut Grown, wood: &Wood, limb: &Limb, run: &mut Run, end: f64, lay: &Lay, crotch: impl Fn(DVec3, DVec3) -> bool, crown: Option<&Wood>) {
    let length: f64 = limb.path.windows(2).map(|w| w[0].distance(w[1])).sum();
    while run.s < end {
        let (middle, ahead) = along(&limb.path, run.s);
        if crotch(middle, ahead) {
            run.s += 1.0 / length.max(1.0);
            continue;
        }
        let (up, across) = square_to(ahead);
        // (on its top and sides, wandering a little)
        let a = run.side + 0.35 * (run.s * length / 6.0 + run.phase).sin();
        let way = up * a.cos() + across * a.sin();
        let i = ((run.s * (limb.radius.len() - 1) as f64).round() as usize).min(limb.radius.len() - 1);
        if let Some((on, _)) = wood.bark(middle, way, 3.0 * limb.radius[i] + 6.0) {
            // (where the limb has gone into the crown the leaves take the cells round it, and ivy among them touches no wood and is not seen)
            if crown.is_some_and(|crown| crown.distance(on + way * 1.5) < 0.0) {
                run.s = end;
                return;
            }
            let stem = on + way * 0.35;
            if let Some(was) = run.was.filter(|_| stem.z <= lay.cut) {
                g.cone(was, stem, 0.55, 0.55, IVY_STEM);
            }
            run.was = Some(stem);
            if g.unit() < 0.7 + 0.3 * lay.denser {
                patch(g, on, way, ahead, limb.radius[i], lay);
            }
        }
        run.s += g.between(1.4, 2.2) * lay.closer / length.max(1.0);
    }
}

/// Ivy: strands up the trunk in leafy patches, thickest near the foot and
/// thinning as they climb, some on up the main limbs.
///
/// `d` is how far it has grown ([`grown`]). The ivy of the start is grown
/// at every `d`, from the same numbers in the same order, so that moving
/// the slider changes how much there is and never which ivy it is. Under
/// the start it is laid only up to a height that falls from over the
/// highest it can reach to a tenth of that at the least: what is left is
/// some of the same ivy, a few strands at the foot of the trunk at the
/// least. Over it, it grows on after, from the numbers that follow: each
/// strand that stopped short climbs on towards the fork, as many strands
/// again as half of them more between them, the limbs it ran along run
/// on, and the limbs it did not take are taken, all of them at the most;
/// the patches grown on come closer together and more often, a little
/// flatter, as a coat of them would otherwise bury its own leaves.
fn ivy(g: &mut Grown, wood: &Wood, d: f64) {
    let trunk = g.limbs[0].clone();
    let top = trunk.path.last().map_or(0.0, |p| p.z);
    let foot = trunk.radius.first().copied().unwrap_or(2.0);
    let limbs = main_limbs(g);
    let rim = trunk.radius.last().copied().unwrap_or(foot);
    let axis = trunk.path.last().copied().unwrap_or_default();
    // (the highest the start's ivy can be laid: the fork, or three quarters along a main limb)
    let highest = limbs.iter().map(|l| along(&l.path, 0.75).0.z + l.radius[0]).fold(top * 1.05, f64::max);
    let lay = Lay { cut: if d < 0.0 { highest * (0.1 + 0.9 * (1.0 + d)) } else { f64::INFINITY }, ..Lay::START };
    // (a strand for every three cells round the trunk, three to eight)
    let count = ((TAU * foot / 3.0).round() as usize).clamp(3, 8);
    let mut strands: Vec<(Strand, f64)> = Vec::with_capacity(count);
    let mut onward = 0;
    for k in 0..count {
        let start = TAU * (k as f64 + g.between(-0.3, 0.3)) / count as f64;
        let (sway, phase) = (g.between(0.15, 0.45), g.between(0.0, TAU));
        // (how high it climbs: some to the fork and on, some part way)
        let reach = top * g.between(0.45, 1.05);
        onward += (reach >= top * 0.9) as usize;
        let mut strand = Strand { start, sway, phase, z: g.between(0.0, 1.2), was: None };
        climb_trunk(g, wood, &trunk, top, foot, &mut strand, reach.min(top), &lay);
        strands.push((strand, reach));
    }
    // on up the main limbs, as many as strands reached the fork, and one or two besides
    // (not where it is still within the trunk's top, among the other limbs leaving it: ivy there is in the crotch between them, hidden; a stem carrying on up is climbed all the way)
    let crotch = |middle: DVec3, ahead: DVec3| ahead.z < 0.9 && (middle - axis).truncate().length() < rim + 1.0;
    let mut runs: Vec<Option<(Run, f64)>> = Vec::with_capacity(limbs.len());
    for limb in &limbs {
        if runs.iter().flatten().count() >= onward + 2 || g.unit() > 0.7 {
            runs.push(None);
            continue;
        }
        let end = g.between(0.3, 0.75);
        let mut run = Run { side: g.between(-1.0, 1.0), phase: g.between(0.0, TAU), s: 0.0, was: None };
        climb_limb(g, wood, limb, &mut run, end, &lay, crotch, None);
        runs.push(Some((run, end)));
    }
    if d <= 0.0 {
        return;
    }
    // Grown on (see above).
    let on = Lay { cut: f64::INFINITY, flat: 1.0 - 0.3 * d, denser: 0.8 * d, closer: 1.0 - 0.15 * d };
    for (strand, reach) in strands.iter_mut() {
        climb_trunk(g, wood, &trunk, top, foot, strand, toward(*reach, d, top * 1.05, 0.0).min(top), &on);
    }
    let more = (count as f64 * 0.5 * d).round() as usize;
    for k in 0..more {
        let start = TAU * ((k as f64 + 0.5) * count as f64 / more as f64 + g.between(-0.2, 0.2)) / count as f64;
        let (sway, phase) = (g.between(0.15, 0.45), g.between(0.0, TAU));
        let reach = toward(top * g.between(0.45, 1.05), d, top * 1.05, 0.0);
        let mut strand = Strand { start, sway, phase, z: g.between(0.0, 1.2), was: None };
        climb_trunk(g, wood, &trunk, top, foot, &mut strand, reach.min(top), &on);
    }
    // (every limb climbed fills the crotches between them: so none within the trunk's own girth where a limb leaves it, and two cells more at the most, as along a Scots pine's stem; nor on the first stretch of a limb rising from an oak's fork)
    let crotch = |middle: DVec3, ahead: DVec3| {
        let f = (middle.z / top.max(1e-9)).clamp(0.0, 1.0);
        let (at, _) = along(&trunk.path, f);
        let r = trunk.radius[((f * (trunk.radius.len() - 1) as f64).round() as usize).min(trunk.radius.len() - 1)];
        (ahead.z < 0.9 || middle.z < axis.z + rim * d) && (middle - at).truncate().length() < r + 1.0 + 2.0 * d
    };
    let crown = Wood::with(g, |shade| !matches!(shade, TRUNK | LIMB | IVY_STEM | IVY));
    let untaken = runs.iter().filter(|r| r.is_none()).count();
    let mut taking = (untaken as f64 * d).round() as usize;
    for (limb, run) in limbs.iter().zip(runs.iter_mut()) {
        match run {
            Some((run, end)) => climb_limb(g, wood, limb, run, toward(*end, d, 0.75, 0.0), &on, crotch, Some(&crown)),
            None if taking > 0 => {
                taking -= 1;
                let end = toward(g.between(0.3, 0.75), d, 0.75, 0.0);
                let mut run = Run { side: g.between(-1.0, 1.0), phase: g.between(0.0, TAU), s: 0.0, was: None };
                climb_limb(g, wood, limb, &mut run, end, &on, crotch, Some(&crown));
            }
            None => {}
        }
    }
}

/// Vines on a kapok: a liana's growth (`jungle::liana`) round the tree's
/// own trunk and limbs. Two or three thick stems up the trunk's low y side,
/// which its buttresses leave clear (`jungle::kapok`), each with a thinner
/// one twined round it; at the fork they run out along the main limbs,
/// leafy where they reach the light, and stems hang from under the limbs
/// some way down, straight with leaves at their ends or in loops.
///
/// `d` is how long they are ([`grown`]): the runs from three tenths of
/// what they were at the least to nearly a limb's end at the most, and what
/// hangs from a quarter as far down to near the ground. As with ivy, the
/// start's vines are grown at every `d` from the same numbers: under it
/// the runs are laid part of the way and the stems hang shorter, and over
/// it the runs run on after, so the slider makes the same vines longer.
fn vines(g: &mut Grown, wood: &Wood, height: f64, d: f64) {
    let trunk = g.limbs[0].clone();
    let top = trunk.path.last().map_or(0.0, |p| p.z);
    let foot = trunk.radius.first().copied().unwrap_or(2.0);
    let strands = 2 + (g.unit() * 2.0) as usize;
    for k in 0..strands {
        // (spread over the low y side, between the buttresses: see `jungle::kapok`)
        let start = -FRAC_PI_2 + 0.5 * (k as f64 - (strands - 1) as f64 / 2.0) + g.between(-0.12, 0.12);
        let (sway, phase) = (g.between(0.05, 0.15), g.between(0.0, TAU));
        let mut z = 0.0;
        let mut was: Option<(DVec3, DVec3)> = None;
        while z <= top {
            let turn = start + sway * (z / 11.0 + phase).sin();
            let way = DVec3::new(turn.cos(), turn.sin(), 0.0);
            let (middle, _) = along(&trunk.path, z / top.max(1e-9));
            if let Some((on, _)) = wood.bark(DVec3::new(middle.x, middle.y, z), way, 4.0 * foot + 8.0) {
                let stem = on + way * 0.6;
                // (a thinner stem twined round it)
                let side = DVec3::Z.cross(way);
                let twine = stem + side * 1.2 * (z / 3.5).sin() + way * 0.5 * (z / 3.5).cos().abs();
                if let Some((was, twined)) = was {
                    g.cone(was, stem, 0.9, 0.85, IVY_STEM);
                    g.cone(twined, twine, 0.55, 0.55, IVY_STEM);
                }
                was = Some((stem, twine));
                // (few leaves low down, in the shade; more as it climbs)
                if z > top * 0.4 && g.unit() < 0.3 {
                    patch(g, on, way, DVec3::Z, foot, &Lay::START);
                }
            }
            z += 2.0;
        }
    }
    // the runs along the main limbs, and what hangs from them
    // (the limbs that run out, not a stem carrying on up)
    let limbs: Vec<Limb> = main_limbs(g).into_iter().filter(|l| along(&l.path, 0.5).1.z < 0.7).collect();
    let runs = (strands + 1).min(limbs.len());
    let mut hung: Vec<DVec3> = Vec::new();
    let mut ran: Vec<(Run, f64)> = Vec::with_capacity(runs);
    for limb in limbs.iter().take(runs) {
        let end = g.between(0.5, 0.9);
        let mut run = Run { side: g.between(-0.8, 0.8), phase: 0.0, s: 0.0, was: None };
        run_vine(g, wood, limb, &mut run, end, if d < 0.0 { end * (1.0 + 0.7 * d) } else { end }, &mut hung);
        ran.push((run, end));
    }
    hang(g, &hung, height, d);
    // (grown on, the runs run on from where they stopped, and what hangs from the new stretch hangs after)
    if d > 0.0 {
        let mut more: Vec<DVec3> = Vec::new();
        for (limb, (run, end)) in limbs.iter().zip(ran.iter_mut()) {
            run_vine(g, wood, limb, run, toward(*end, d, 0.97, 0.0), f64::INFINITY, &mut more);
        }
        hang(g, &more, height, d);
    }
}

/// A vine's run along `limb` to `to` of its length, on the side `run`
/// keeps to, leafy where it reaches the light, with a place under the limb
/// now and then for a stem to hang from, put in `hung`. It is laid only
/// to `laid` of the length (under the start, see [`vines`]), and its
/// numbers are drawn to `to` all the same.
fn run_vine(g: &mut Grown, wood: &Wood, limb: &Limb, run: &mut Run, to: f64, laid: f64, hung: &mut Vec<DVec3>) {
    let length: f64 = limb.path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let unlaid = Lay { cut: f64::NEG_INFINITY, ..Lay::START };
    while run.s < to {
        let lay = if run.s < laid { &Lay::START } else { &unlaid };
        let (middle, ahead) = along(&limb.path, run.s);
        let (up, across) = square_to(ahead);
        let way = up * run.side.cos() + across * run.side.sin();
        let i = ((run.s * (limb.radius.len() - 1) as f64).round() as usize).min(limb.radius.len() - 1);
        if let Some((on, _)) = wood.bark(middle, way, 3.0 * limb.radius[i] + 6.0) {
            let stem = on + way * 0.5;
            if let Some(was) = run.was.filter(|_| run.s < laid) {
                g.cone(was, stem, 0.75, 0.7, IVY_STEM);
            }
            run.was = Some(stem);
            // leaves where it reaches the light
            if g.unit() < 0.75 {
                patch(g, on, way, ahead, limb.radius[i], lay);
            }
        }
        // and from under the limb, now and then, a stem that hangs
        if run.s > 0.15 && g.unit() < 0.22 {
            if let Some((under, _)) = wood.bark(middle, -up, 3.0 * limb.radius[i] + 6.0).filter(|_| run.s < laid) {
                hung.push(under);
            }
        }
        run.s += 2.0 / length.max(1.0);
    }
}

/// Stems hanging from the places in `hung`, on a kapok `height` tall: some
/// way down, straight with leaves at their ends, or every third in a loop
/// to the next. `d` ([`grown`]) makes them longer, at the most to 2 cells
/// over the ground, or as short as a quarter at the least; a stem the
/// start's would leave out is left out, and one too short to hang is not
/// laid but its numbers are drawn, so the rest are the same stems.
fn hang(g: &mut Grown, hung: &[DVec3], height: f64, d: f64) {
    // (a liana thickens as it grows: a stem hanging far is a thick one, and one as thin as the start's, 0.6, lost cells to the fit where it ran between them and was cut in two)
    let thick = 0.6 + 0.3 * d.abs();
    for (k, from) in hung.iter().enumerate() {
        let low = (height * g.between(0.25, 0.6)).min(from.z - 4.0).max(2.0);
        if from.z - low < 4.0 {
            continue;
        }
        // (longer to 2 cells over the ground at the most, a quarter as long at the least: a term that is 0 at the start)
        let low = low + if d > 0.0 { (2.0 - low).min(0.0) * d } else { (from.z - low) * -0.75 * d };
        let long_enough = from.z - low >= 4.0;
        match hung.get(k + 1).filter(|to| k % 3 == 2 && to.distance(*from) > 6.0) {
            // a loop, hanging between two places
            Some(to) => {
                if long_enough {
                    let sag = (from.z.min(to.z) - low) * 0.6;
                    let n = 10;
                    let points: Vec<DVec3> = (0..=n).map(|i| { let t = i as f64 / n as f64; from.lerp(*to, t) - DVec3::Z * sag * 4.0 * t * (1.0 - t) }).collect();
                    for w in points.windows(2) {
                        g.cone(w[0], w[1], thick, thick, IVY_STEM);
                    }
                }
            }
            // straight down, swaying a little, with leaves at its end
            None => {
                let sway = DVec3::new(g.between(-1.0, 1.0), g.between(-1.0, 1.0), 0.0) * g.between(0.5, 1.5);
                if long_enough {
                    let n = ((from.z - low) / 5.0).ceil().max(1.0) as usize;
                    let points: Vec<DVec3> = (0..=n).map(|i| { let t = i as f64 / n as f64; DVec3::new(from.x, from.y, from.z + (low - from.z) * t) + sway * (t * PI).sin() }).collect();
                    for w in points.windows(2) {
                        g.cone(w[0], w[1], thick, thick, IVY_STEM);
                    }
                    let end = *points.last().unwrap();
                    g.blob(end + DVec3::Z * 1.0, DVec3::new(1.3, 1.3, 1.7), IVY, false);
                }
            }
        }
    }
}
