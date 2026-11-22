//! The broadleaf trees (oak, beech, birch, willow, Scots pine, cherry,
//! kapok): a habit for each, the foot and the shoots a trunk divides
//! into, and the tufts of leaves on them (moved out of `tree.rs` by
//! concern, 2026-11-20).

use super::*;

impl Grown {
    /// The record of a limb whose parts are added some other way.
    pub(super) fn limb_record(&mut self, path: Vec<DVec3>, radius: Vec<f64>, parent: Option<usize>, level: u8) -> usize {
        self.limbs.push(Limb { path, radius, parent, level });
        self.limbs.len() - 1
    }
}

/// How a broadleaf tree grows: the numbers that make the one rule of
/// forking an oak or a beech (see [`broadleaf`]).
pub(super) struct Habit {
    /// the trunk's radius, as a share of the tree's height
    pub(super) girth: f64,
    /// between what shares of the height the trunk first divides
    pub(super) bole: (f64, f64),
    /// a mass of leaves, as a share of the spread: at no fullness, and what full adds
    pub(super) mass: (f64, f64),
    /// whether the trunk carries on up through the crown as the thickest limb
    pub(super) leader: bool,
    /// between what angles from upright the limbs leave the trunk, in radians
    pub(super) polar: (f64, f64),
    /// how hard a heavy limb is drawn outwards and down, and a thin one up
    pub(super) out: f64,
    pub(super) sag: f64,
    pub(super) up: f64,
    /// how far a limb wanders at full crookedness
    pub(super) wander: f64,
    /// how flat a tuft of leaves is: its height over its width
    pub(super) flat: f64,
    /// how far up the crown its widest part is
    pub(super) heart: f64,
    /// branches thinner than this carry leaves along them, not only at their ends
    pub(super) leafy: f64,
    /// how far the roots run out, against an oak's
    pub(super) roots: f64,
    /// 0 for stout crooked twigs, 1 for many slender straight ones (see [`twigs`])
    pub(super) fine: f64,
    /// how far its branch ends hang: 0 for none, 1 for a willow's curtains to near the ground
    pub(super) weep: f64,
    /// how far the smaller tufts of a mass stand above and below its middle: little, for leaves in flat layers
    pub(super) spray: f64,
    /// in blossom: clouds of small clusters along its branches, where another tree has masses of leaves at their ends (see [`CHERRY`])
    pub(super) bloom: bool,
    /// Over how many of the trunk's own thicknesses above its fork its
    /// limbs leave it, one after another, the stem between them thinner
    /// by each that has left (da Vinci's rule at every one). 0 for a
    /// trunk that divides into all of its limbs at one place, as an old
    /// oak's does. A beech, a willow and a cherry did that too, and with
    /// six or seven limbs each was under two fifths of the trunk's width:
    /// a thick post that ended, and thin wood beginning on top of it.
    pub(super) stagger: f64,
    /// how its trunk widens to the ground (see [`Foot`])
    pub(super) foot: Foot,
}

/// How a broadleaf trunk widens to the ground: by `flare` of itself at
/// the foot, dying away over `over` of its thicknesses of height, with
/// buttress ridges reaching `reach` of its radius out along the ground
/// from `from` of its radius up, and how [`Grown::trunk`] lays it.
/// Each kind has its own since the user judged the feet on pictures
/// (2026-11-18).
#[derive(Clone, Copy)]
pub(super) struct Foot {
    pub(super) flare: f64,
    pub(super) over: f64,
    pub(super) reach: (f64, f64),
    pub(super) from: (f64, f64),
    pub(super) base: Base,
}

/// How [`Grown::trunk`] lays a trunk's foot, where it widens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Base {
    /// in lengths of one size each, the top of each sloping in to the next
    Stepped,
    /// so, but held to one size over the trunk's half way up
    Held,
    /// as one length sloping evenly from its size at the ground to the trunk's
    Sloped,
}

/// The foot every broadleaf had until 2026-11-18. The user judged the
/// willow and the birch better so than with [`HELD_FOOT`], on pictures
/// of both (2026-11-18), and they keep it, past the rule of 1.3 times the
/// width half way up that `HELD_FOOT` was made for (docs/plan/plants.md
/// §6): the user's eye outranks the rule.
pub(super) const WIDE_FOOT: Foot = Foot { flare: 0.36, over: 2.2, reach: (1.55, 1.95), from: (2.4, 3.4), base: Base::Stepped };

/// An oak's foot: the flare it always had, sloping evenly to the ground
/// (see [`Base::Sloped`]) to about 1.3 times the trunk's width, with the
/// shorter ridges of [`HELD_FOOT`] starting as high as they did. Held, it
/// was a post on a plinth (the user, 2026-11-18).
pub(super) const OAK_FOOT: Foot = Foot { flare: 0.36, over: 2.2, reach: (1.1, 1.25), from: (2.4, 3.4), base: Base::Sloped };

/// A beech's foot: [`HELD_FOOT`]'s fifth of a flare, sloping evenly to
/// the ground over the oak's height of it. Held, it was a plinth three
/// layers tall, as the oak's was (see `no_trunk_stands_on_a_plinth`).
pub(super) const BEECH_FOOT: Foot = Foot { flare: 0.22, over: 2.2, reach: (1.1, 1.25), from: (1.6, 2.2), base: Base::Sloped };

/// A foot no more than about 1.3 times the trunk's width half way up
/// (docs/plan/plants.md §6.3): a fifth of a flare over one and a half
/// thicknesses, shorter ridges starting lower, and the foot held to a
/// size over the trunk's. The cherry and the Scots pine, which the user
/// passed on the pictures (2026-11-18).
pub(super) const HELD_FOOT: Foot = Foot { flare: 0.22, over: 1.5, reach: (1.1, 1.25), from: (1.6, 2.2), base: Base::Held };

/// An oak: low fork, wide heavy limbs, leaves in separate masses.
pub(super) const OAK: Habit = Habit { girth: 0.055, bole: (0.17, 0.23), mass: (0.058, 0.045), leader: false, polar: (0.78, 1.22), out: 0.36, sag: 0.1, up: 0.15, wander: 0.44, flat: 0.78, heart: 0.15, leafy: 1.5, roots: 1.0, fine: 0.0, weep: 0.0, spray: 0.5, bloom: false, stagger: 0.0, foot: OAK_FOOT };

/// A Japanese flowering cherry in blossom, *Prunus serrulata* or the
/// Yoshino cherry: a short dark trunk banded across with pale lenticels,
/// forking low into wide limbs that sweep a little upwards, and a broad
/// airy crown wider than the tree is tall. It flowers before its leaves,
/// so what is seen is blossom along the bare dark branches, in clouds.
/// https://en.wikipedia.org/wiki/Prunus_serrulata
/// https://en.wikipedia.org/wiki/Cherry_blossom
/// The oak's rule of forking, with limbs that leave the trunk wide and
/// turn up a little, and with blossom on every branch under five and a
/// half cells thick and not only at the ends, which is what puts it along the
/// branches.
pub(super) const CHERRY: Habit = Habit { girth: 0.042, bole: (0.15, 0.2), mass: (0.065, 0.04), leader: false, polar: (1.0, 1.4), out: 0.46, sag: 0.0, up: 0.1, wander: 0.3, flat: 0.6, heart: 0.18, leafy: 5.5, roots: 0.8, fine: 0.5, weep: 0.0, spray: 0.42, bloom: true, stagger: 3.6, foot: HELD_FOOT };

/// A beech, *Fagus sylvatica*: a smooth grey trunk that carries on up
/// through a dense, oval crown about three quarters as wide as the tree
/// is tall, with limbs that climb and then sweep out into flat sprays of
/// slender twigs.
/// https://en.wikipedia.org/wiki/Fagus_sylvatica
/// https://plants.ces.ncsu.edu/plants/fagus-sylvatica/common-name/european-beech
/// It is the oak's rule with other numbers, which is the reason the rule
/// has numbers: a leading stem, limbs that wander less, flatter tufts of
/// leaves on more of the branches (so the crown closes), and small roots.
pub(super) const BEECH: Habit = Habit { girth: 0.04, bole: (0.22, 0.28), mass: (0.09, 0.055), leader: true, polar: (0.75, 1.1), out: 0.24, sag: 0.0, up: 0.1, wander: 0.24, flat: 0.42, heart: 0.34, leafy: 3.0, roots: 0.55, fine: 1.0, weep: 0.0, spray: 0.12, bloom: false, stagger: 5.5, foot: BEECH_FOOT };

/// A silver birch, *Betula pendula*: a slender white trunk marked with
/// black, carrying on to the top of a narrow, open crown of thin
/// climbing limbs whose ends hang.
/// https://en.wikipedia.org/wiki/Betula_pendula
pub(super) const BIRCH: Habit = Habit { girth: 0.019, bole: (0.26, 0.34), mass: (0.12, 0.06), leader: true, polar: (0.4, 0.75), out: 0.12, sag: 0.0, up: 0.18, wander: 0.22, flat: 0.8, heart: 0.4, leafy: 2.6, roots: 0.4, fine: 1.0, weep: 0.3, spray: 0.5, bloom: false, stagger: 0.0, foot: WIDE_FOOT };

/// A weeping willow, *Salix babylonica*: a short stout trunk, limbs that
/// climb and spread into a wide dome, and from every branch end a
/// curtain of long thin shoots hanging straight down, some to the ground.
/// https://en.wikipedia.org/wiki/Salix_babylonica
pub(super) const WILLOW: Habit = Habit { girth: 0.05, bole: (0.2, 0.26), mass: (0.06, 0.035), leader: false, polar: (0.5, 0.95), out: 0.3, sag: 0.0, up: 0.16, wander: 0.36, flat: 0.7, heart: 0.45, leafy: 1.8, roots: 0.9, fine: 1.0, weep: 1.0, spray: 0.4, bloom: false, stagger: 3.6, foot: WIDE_FOOT };

/// A Scots pine, *Pinus sylvestris*, grown old: a tall bare trunk, its
/// lower boughs long shed, and at the top a flat, broken crown of
/// needles in plates on a few crooked level limbs. Its upper bark is
/// orange, which the colours give its limbs.
/// https://en.wikipedia.org/wiki/Pinus_sylvestris
/// It is grown by the forking rule and not the pine's tiers: an old
/// Scots pine has lost the tiers a young one had, and what is left is a
/// few limbs that fork.
pub(super) const SCOTS: Habit = Habit { girth: 0.034, bole: (0.52, 0.6), mass: (0.12, 0.06), leader: true, polar: (1.0, 1.45), out: 0.3, sag: 0.04, up: 0.02, wander: 0.5, flat: 0.34, heart: 0.5, leafy: 1.3, roots: 0.5, fine: 0.0, weep: 0.0, spray: 0.1, bloom: false, stagger: 0.0, foot: HELD_FOOT };

/// The radius a broadleaf trunk is grown from at its foot, before its
/// flare, for a tree `height` tall whose Trunk width makes it `stout`
/// times the usual: what its crown is grown from, and what it is. One
/// rule for [`broadleaf`] and for whether a tree is big enough for ivy
/// ([`super::climber_fits`]), so the two cannot drift apart.
pub(super) fn trunk_girth(habit: &Habit, height: f64, stout: f64) -> (f64, f64) {
    // (As thick as asked, and three cells through at the least. Its limbs share what it is at its fork, so they follow it: a stout trunk has stout limbs.)
    let usual = (height * habit.girth).max(2.4);
    // The trunk of a birch is seven tenths of what its crown is grown
    // from, and of a beech, a willow or a cherry five sixths: each was
    // too wide for the limbs it carried. Their crowns are grown as they
    // were, and their limbs are thinner with their trunks.
    let slim = if habit.leader && habit.girth < 0.03 { 0.71 } else if habit.stagger > 0.0 { 0.83 } else { 1.0 };
    (usual, (usual * slim * stout).max(1.6))
}

/// The thinnest an oak's branch is followed to, in cells: thinner than
/// this it would not survive the fit, and it ends in leaves.
pub(super) const TWIG: f64 = 1.0;

/// A branch of an oak still to be grown: where it starts, which way it is
/// heading, how thick it is, and which limb it springs from.
pub(super) struct Shoot {
    pub(super) from: DVec3,
    pub(super) way: DVec3,
    pub(super) radius: f64,
    pub(super) parent: usize,
    pub(super) level: u8,
    /// the turn of its last fork about its own line: the next is a golden angle on
    pub(super) roll: f64,
}

/// An oak: an open-grown English or white oak, *Quercus robur* or *alba*.
///
/// A short thick trunk, flared at the foot, divides low down into a few
/// heavy limbs, and from there on there is no leading stem: every limb
/// divides again and again until it is twigs. Grown in the open it is as
/// wide as it is tall or wider, with "large branches striking out at wide
/// angles" and its lowest limbs nearly level.
/// https://en.wikipedia.org/wiki/Quercus_alba
///
/// The rule of growth is one fork, applied over and over:
///
/// - A limb runs a length in proportion to its thickness, wandering as it
///   goes (the gnarl), and then divides in two.
/// - The two share its cross-section: the squares of their radii sum to
///   the square of its own. That is Leonardo da Vinci's rule, and measured
///   trees keep it to within a tenth or two of the exponent 2:
///   https://arxiv.org/abs/1105.2591
///   The share is uneven, anywhere from an even fork to a small side
///   branch off a limb that carries on.
/// - The thinner one turns aside further than the thicker, and each fork
///   is turned by the golden angle about the limb from the fork before, so
///   the crown fills in all round.
/// - A heavy limb is drawn outwards and sags; a thin one turns up to the
///   light. That gives limbs that climb, then spread, with their ends
///   turned up (Weber and Penn's "attraction up").
/// - A branch thinner than a cell ends in a mass of leaves.
///
/// The skeleton is grown at no particular size and then stretched to the
/// height and spread asked for, the limbs keeping their thickness. Growing
/// it to size directly would need the lengths chosen so that the crown
/// came out as wide as asked, which no rule gives: the reach of a crooked
/// limb is known only once it is grown.
///
/// The leaves are in masses at the ends of the branches and nowhere
/// else, so the crown is clumps with sky between them and the limbs show
/// from below, as on the tree. Each mass is a few flattened balls with a
/// rough surface (see [`ROUGH`]).
pub(super) fn broadleaf(g: &mut Grown, tree: &Tree, height: f64, spread: f64, habit: &Habit, fallen: bool) {
    let (dense, gnarl) = (tree.fullness as f64 / 100.0, tree.bend as f64 / 100.0);
    let limbs = tree.count.max(2) as usize;
    let (usual, girth) = trunk_girth(habit, height, tree.stout());
    // The crown is grown as the usual trunk's would be, and its limbs
    // then made thicker or thinner by what the trunk is. Grown from the
    // trunk asked for, which was tried, a thin trunk's limbs came to twigs
    // after a fork or two and its crown was a third of the leaves, and a
    // fat trunk's was twice them: the slider is the trunk's, not the crown's.
    let fat = girth / usual;
    // the height the trunk divides at: for an oak low, a fifth to a quarter of the way up
    let base = height * g.between(habit.bole.0, habit.bole.1);
    // A slender tree, a birch, is a stem to three fifths of its height
    // with limbs off it at intervals from `base` up, and divides only
    // there. Dividing at `base` as an oak does, which it did, it was a
    // short post with a bush of dark limbs on it.
    let slender = habit.leader && habit.girth < 0.03;
    let bole = if slender { height * 0.6 } else { base };
    // how big a mass of leaves is
    let mass = (spread * (habit.mass.0 + habit.mass.1 * dense)).max(2.6);

    // the trunk, widening to its foot
    // (straight and eight-sided: see [`Grown::trunk`]. It was a little
    // crooked, by half its thickness at most, which in bricks was a
    // trunk stepped all the way up and not one seen to be crooked; an
    // oak's crookedness is in its limbs. The number its crook was drawn from is drawn still and not used, so that every seed grows the tree it grew before.)
    let _ = g.between(0.0, TAU);
    let stem = |z: f64| DVec3::Z * z;
    // (widening to its foot by its kind's flare: see `Foot`)
    // A tree that keeps its stem through its crown narrows all the way up
    // it, and is at its fork a little over three quarters of what it is
    // near the ground; one that divides there into limbs is a column to
    // its fork. What it is at the fork is what its limbs share.
    // (A slender one to three fifths. And one whose limbs leave it up a length of stem narrows by a seventh below them, where an oak, which divides at one place, is a column.)
    let neck = if slender { girth * 0.62 } else if habit.leader { girth * 0.78 } else if habit.stagger > 0.0 { girth * 0.86 } else { girth };
    // (the flare of a trunk made fatter is no taller than the usual trunk's: twice as tall, it would reach the fork, and the trunk be a cone)
    // The flare was 0.36 of the trunk over 2.2 of its thicknesses of
    // height for every kind, which with the buttresses made an oak's foot
    // 1.4 to 1.5 times as wide as its trunk half way up. A real trunk's
    // foot is 1.1 to 1.25 times its width at breast height
    // (docs/plan/plants.md §6.1.1). Each kind now has its own (`Foot`),
    // after the user judged them on pictures (2026-11-18).
    let flare = girth * habit.foot.over / tree.stout().max(1.0);
    // A trunk made fatter draws in under its fork, by up to three
    // tenths over its own thickness of height: its limbs leave from
    // round its middle, and left square its top was a shelf round them.
    // (a trunk that divides into all its limbs at one place, as an oak's does: see where its limbs are laid)
    let one_place = !habit.leader && habit.stagger == 0.0;
    let shoulder = 0.3 * (fat - 1.0).clamp(0.0, 1.0);
    let thick = |z: f64| (girth + (neck - girth) * (z / bole).min(1.0)) * (1.0 + habit.foot.flare * habit.roots * (-z / flare).exp()) * (1.0 - shoulder * { let t = ((z - bole + girth) / girth).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) });
    let trunk = g.trunk(DVec3::ZERO, bole, habit.foot.base, &thick, TRUNK);
    // (the size of its top on the lattice, from its middle to a face: see `Grown::trunk`)
    let rim = (thick(bole) - 0.5).round() + 0.5;
    // and narrowing under its fork to what its limbs are together, so that they do not leave a shoulder
    // (an oak's from the size of the trunk's top: from three quarters of it, the top was bare outside it between the limbs)
    let collar = if one_place { rim } else { neck * 0.85 };
    g.cone(DVec3::Z * (bole - neck * 0.4), DVec3::Z * (bole + neck * 0.7), collar, neck * 0.6, TRUNK);
    // the roots where they leave the trunk: buttresses running down into the ground
    let roots = 5 + (g.unit() * 3.0) as usize;
    let turn = g.between(0.0, TAU);
    for k in 0..roots {
        let way = turn + TAU * (k as f64 + g.between(-0.25, 0.25)) / roots as f64;
        let out = DVec3::new(way.cos(), way.sin(), 0.0);
        // A buttress is a thin ridge running down the flare of the
        // trunk and out along the ground a little way. They were stout
        // cones reaching two and a half trunks out, ending half way up
        // a trunk that had hardly widened: a wide skirt with a post
        // standing in it. A slender tree has none.
        // They reached 1.55 to 1.95 trunk radii out, from 2.4 to 3.4 up,
        // which made the foot's widest span nearly twice the trunk's.
        // They stay (the user, 2026-11-18), as far and as high as the
        // kind's `Foot` says: shortened for the oak and the cherry, as
        // docs/plan/plants.md §6.3 proposes, and as they were for the
        // willow. The number of draws is the same, so a seed's crown is
        // the one it was.
        let far = girth * g.between(habit.foot.reach.0, habit.foot.reach.1) * habit.roots;
        // (and no higher than half way up to its fork)
        let high = (girth * g.between(habit.foot.from.0, habit.foot.from.1) * habit.roots).min(bole * 0.5);
        if habit.roots >= 0.7 {
            g.cone(out * girth * 0.72 + DVec3::Z * high, out * far - DVec3::Z * girth * 0.2, girth * 0.3, girth * 0.24, TRUNK);
        }
    }

    // The crown's outline: a dome, widest a fifth of the way up it and
    // reaching a little below where the trunk divides, as the lowest
    // limbs of an oak in the open do. Branch ends stop short of it by
    // the leaves they carry.
    let fork = stem(bole);
    let (out, over) = ((spread - mass * 1.4).max(spread * 0.5), (height - mass * 1.3).max(height * 0.6));
    let heart = DVec3::new(fork.x, fork.y, base + (over - base) * habit.heart);
    let dome = DVec3::new(out, out, over - heart.z);
    let under = heart.z - base * 0.8;
    // where a point is in the dome: 0 at its heart, 1 on its outline
    let within = |p: DVec3| {
        let q = p - heart;
        DVec3::new(q.x / dome.x, q.y / dome.y, q.z / if q.z < 0.0 { under } else { dome.z })
    };

    // The branches are grown twice from the same numbers. The first
    // time at no particular size, to find how far they reach; the second
    // at the size that fills the dome, and held within it: a branch near
    // the outline turns along it. Growing once and stretching the result
    // to fit was tried first, and one long limb then set the size of the
    // whole crown, with the rest of it huddled round the trunk.
    let (first, first_fork, numbers) = (g.limbs.len(), g.forks.len(), g.numbers.0);
    let mut ends: Vec<(DVec3, DVec3, f64)> = Vec::new();
    let mut scale = 1.0;
    for sized in [false, true] {
        g.limbs.truncate(first);
        g.forks.truncate(first_fork);
        g.numbers.0 = numbers;
        ends.clear();
        // the limbs the trunk divides into, sharing its cross-section
        // (a slender tree's top divides in three, the rest of its limbs having left its stem lower down)
        let top = if slender { limbs.min(3) } else { limbs };
        let mut shares: Vec<f64> = (0..top).map(|_| g.between(0.7, 1.3)).collect();
        if habit.leader {
            // (the stem carries on as the thickest of them: of a slender tree, a birch, the same)
            shares[0] *= 2.4;
        }
        let total: f64 = shares.iter().sum();
        let turn = g.between(0.0, TAU);
        let mut waiting = Vec::new();
        let mut radii = Vec::new();
        for (k, share) in shares.iter().enumerate() {
            let radius = neck / fat * (share / total).sqrt();
            radii.push(radius);
            let way = turn + TAU * (k as f64 + g.between(-0.2, 0.2)) / top as f64;
            // striking out at wide angles, 45 to 70 degrees off upright;
            // and where there are four or more, one of them nearer
            // upright, to fill the top of the crown
            let polar = if k == 0 && habit.leader { g.between(0.02, 0.12) } else if k == 0 && limbs >= 4 { g.between(0.15, 0.4) } else { g.between(habit.polar.0, habit.polar.1) };
            waiting.push(Shoot { from: fork, way: DVec3::new(way.cos() * polar.sin(), way.sin() * polar.sin(), polar.cos()), radius, parent: trunk, level: 1, roll: g.between(0.0, TAU) });
        }
        g.forks.push((neck, radii.iter().map(|r| r * fat).collect()));
        if habit.stagger > 0.0 && top >= 3 {
            // The limbs leave the stem one after another up a length of
            // it, and the first of them (the leader, or the one nearest
            // upright) is what is left of it at the top. The stem between
            // is a limb of its own, as thick at each place as the limbs
            // still to leave it make it.
            let long = habit.stagger * usual;
            let (mut path, mut thick, mut left) = (vec![fork], vec![neck / fat], (neck / fat).powi(2));
            for k in 1..top {
                let at = stem(bole + long * k as f64 / (top - 1) as f64);
                left = (left - radii[k] * radii[k]).max(radii[0] * radii[0]);
                path.push(at);
                thick.push(left.sqrt());
                waiting[k].from = at;
            }
            waiting[0].from = *path.last().unwrap();
            let above = g.limb_record(path, thick, Some(trunk), 1);
            for shoot in waiting.iter_mut().take(top) {
                shoot.parent = above;
            }
        }
        if slender {
            // the limbs off the stem: one to each length of it, each round from the last by the golden angle, half as thick as the stem is there
            for k in 0..limbs {
                let z = base + (bole - base) * (k as f64 + g.between(0.1, 0.9)) / limbs as f64;
                let (way, polar) = (turn + k as f64 * 2.4, g.between(habit.polar.0, habit.polar.1));
                let radius = ((girth + (neck - girth) * z / bole) / fat * 0.5).max(1.2);
                waiting.push(Shoot { from: stem(z), way: DVec3::new(way.cos() * polar.sin(), way.sin() * polar.sin(), polar.cos()), radius, parent: trunk, level: 1, roll: g.between(0.0, TAU) });
            }
        }

        while let Some(shoot) = waiting.pop() {
            let (mut at, mut way, mut radius, mut roll) = (shoot.from, shoot.way, shoot.radius, shoot.roll);
            let (mut path, mut thick) = (vec![at], vec![radius]);
            // (it is recorded once grown, and its children are told then which limb it is)
            let mut children = Vec::new();
            loop {
                // one length between forks, in two steps so that it can bend
                let run = scale * 6.2 * radius.powf(0.62) * g.between(0.8, 1.25);
                for _ in 0..2 {
                    let outward = DVec3::new(at.x - fork.x, at.y - fork.y, 0.0).normalize_or_zero();
                    let heavy = (radius / usual).min(1.0);
                    // heavy limbs spread and sag; thin ones turn up
                    let mut pull = outward * (habit.out * heavy) - DVec3::Z * (habit.sag * heavy) + DVec3::Z * (habit.up * (1.0 - heavy).powi(2));
                    let wander = g.any_way() * (habit.wander * gnarl);
                    if sized {
                        // near the outline, turned back along it
                        let q = within(at);
                        let near = q.length();
                        if near > 0.7 {
                            pull -= (q / dome).normalize_or_zero() * ((near - 0.7) * 3.5);
                        }
                    }
                    way = (way + wander + pull).normalize();
                    // no limb of an oak dives
                    if way.z < -0.15 {
                        way = DVec3::new(way.x, way.y, -0.15).normalize();
                    }
                    at += way * run * 0.5;
                    path.push(at);
                    thick.push(radius);
                }
                if radius < TWIG {
                    ends.push((at, way, 1.0));
                    break;
                }
                // the outer branches carry leaves along them too
                if radius < habit.leafy {
                    ends.push((at, way, 0.7));
                }
                // the fork: `share` of the cross-section carries on
                let share = g.between(0.52, 0.86);
                let (carries, aside) = (radius * share.sqrt(), radius * (1.0 - share).sqrt());
                g.forks.push((radius, vec![carries, aside]));
                roll += GOLDEN_ANGLE + g.between(-0.5, 0.5);
                let mut hinge = turned(across(way), way, roll);
                let angle = g.between(0.6, 1.15);
                let mut side_way = turned(way, hinge, angle);
                // a side branch goes out or up, seldom down
                let chance = g.unit();
                if side_way.z < -0.05 && chance < 0.85 {
                    hinge = -hinge;
                    side_way = turned(way, hinge, angle);
                }
                // the limb itself turns the other way, by less the more of it carries on
                way = turned(way, hinge, -angle * (1.0 - share) * 0.9);
                if aside >= 0.72 {
                    children.push(Shoot { from: at, way: side_way, radius: aside, parent: 0, level: shoot.level + 1, roll: g.between(0.0, TAU) });
                } else {
                    // too thin to follow: a tuft of leaves on the limb here
                    ends.push((at, side_way, 0.7));
                }
                radius = carries;
            }
            let me = g.limb_record(path, thick, Some(shoot.parent), shoot.level);
            for mut child in children {
                child.parent = me;
                waiting.push(child);
            }
        }
        if !sized {
            // the size at which all but the furthest seventh of the ends are within nine tenths of the dome's width
            let mut far: Vec<f64> = ends.iter().map(|e| (e.0 - fork).truncate().length()).collect();
            far.sort_by(f64::total_cmp);
            scale = 0.9 * out / far[(far.len() * 6 / 7).min(far.len() - 1)].max(1e-9);
        }
    }
    // What the holding in leaves over is taken up by stretching: the
    // furthest end to the dome's width and the highest to its top.
    let reach = ends.iter().map(|e| (e.0 - fork).truncate().length()).fold(1e-9, f64::max);
    let rise = ends.iter().map(|e| e.0.z - bole).fold(1e-9, f64::max);
    let (wide, tall) = (out / reach, (over - bole) / rise);
    let place = |p: DVec3| DVec3::new(fork.x + (p.x - fork.x) * wide, fork.y + (p.y - fork.y) * wide, bole + (p.z - bole) * tall);
    for n in first..g.limbs.len() {
        let mut path: Vec<DVec3> = g.limbs[n].path.iter().map(|p| place(*p)).collect();
        // (as thick as the trunk makes them, but a thin tree's twigs no thinner than twigs are)
        let radius: Vec<f64> = g.limbs[n].radius.iter().map(|r| (r * fat).max(r.min(TWIG))).collect();
        // An oak's limbs leave the top of its trunk each with its outer
        // side flush with the trunk's, and not from its axis. From the
        // axis, five limbs each under half the trunk's width, and a collar
        // three quarters of it, left the trunk cut off level round them a
        // cell and a half to two wide: a shelf where the trunk ended and
        // the branching began, at every size and thickness (the user, on
        // the pictures, 2026-11-18; see
        // `a_trunk_runs_into_its_limbs_with_no_ledge_where_it_divides`).
        // A trunk drawn in under its fork instead, which was tried, was a
        // bottle with the limbs spreading from its neck, and on a small
        // tree a waist. Only a limb's first point moves, once the crown is
        // grown, so that each seed's crown is the one it was. The other
        // kinds carry their stem on through the fork at its own width, a
        // leader or limbs leaving it one after another, and had no shelf.
        if one_place && g.limbs[n].parent == Some(trunk) {
            let way = (path[1] - path[0]).truncate().normalize_or_zero();
            path[0] += (way * (rim - radius[0]).max(0.0)).extend(0.0);
        }
        g.limbs[n].radius = radius.clone();
        let level = g.limbs[n].level;
        for i in 1..path.len() {
            g.cone(path[i - 1], path[i], radius[i - 1], radius[i], // (a slender tree's limbs keep its trunk's bark while they are over a cell and a half thick: a birch is white well up into its crown)
            if (level == 1 && radius[i] > girth * 0.42) || (habit.girth < 0.03 && radius[i] > 1.02) { TRUNK } else { LIMB });
        }
        g.limbs[n].path = path;
    }

    // The leaves. A branch that ends is carried on as a spray of
    // twigs too thin to build, wandering on and up for three lengths,
    // and at each length there is a tuft: one flattened ball of leaves
    // and two smaller beside it. A branch's tufts run into each other
    // and into its neighbours', which makes the masses; no mass is one
    // ball, which in bricks is a clipped bush.
    let hold = |c: DVec3| {
        let (room, far) = ((spread - 1.0).max(0.0), (c - fork).truncate().length());
        let back = (c - fork).truncate() * (room / far.max(1e-9)).min(1.0);
        DVec3::new(fork.x + back.x, fork.y + back.y, c.z.clamp(bole * 0.6, height - 1.0))
    };
    for (end, way, size) in ends {
        let mut at = place(end);
        let mut way = DVec3::new(way.x * wide, way.y * wide, way.z * tall).normalize_or_zero();
        if tree.extras {
            // bare: the branch carried on in twigs, where in leaf it ends in tufts (see [`twigs`])
            // (a fork deeper on a tall tree, which has the room for it)
            let deep = if size >= 1.0 { 2 + habit.fine as u8 + (height > 150.0) as u8 } else { 1 };
            twigs(g, at, way, mass * (1.25 + 0.2 * habit.fine), deep, habit.fine, gnarl, &hold);
            continue;
        }
        if habit.bloom {
            // Blossom: a loose cloud of small clusters round this place
            // on the branch, each its own ball two to three cells
            // through and most a cell or two from the next, so that sky
            // and the dark branch show between them. One ball of
            // clusters, as an oak's tuft is, would be a pink oak. Of
            // every twenty clusters nine are the middle pink, five
            // white, four the deep pink, one a dark bud and one a young
            // bronze leaf.
            let clusters = ((9.0 + 16.0 * dense) * size) as usize;
            for _ in 0..clusters {
                let (off, far, throw) = (g.any_way(), g.unit().sqrt() * mass * 2.1, g.unit());
                let r = if throw >= 0.9 { g.between(1.2, 1.6) } else { g.between(1.6, 2.7) };
                let c = hold(at + DVec3::new(off.x, off.y, off.z * 0.45) * far + DVec3::Z * mass * 0.25);
                let shade = if throw < 0.45 { LEAF } else if throw < 0.7 { LEAF_LIGHT } else if throw < 0.9 { LEAF_DARK } else if throw < 0.95 { EXTRA } else { TOP };
                g.blob(DVec3::new(c.x, c.y, c.z.min(height - r)), DVec3::new(r, r, r * 0.8), shade, false);
            }
            continue;
        }
        if habit.weep > 0.0 && size >= 1.0 {
            // Hanging shoots: from the branch end a few thin strands of
            // leaves, out a little and then straight down. A birch's are
            // a few cells long; a willow's reach most of the way to the
            // ground, each its own length, which is its curtain.
            let drop = if habit.weep >= 1.0 { (at.z - height * 0.06).max(4.0) } else { mass * 2.5 * habit.weep / 0.3 };
            for _ in 0..(2.0 + 3.0 * dense * habit.weep.min(1.0) + 1.0) as usize {
                let off = g.any_way();
                let from = hold(at + DVec3::new(off.x, off.y, 0.3) * mass * 1.2);
                let long = drop * g.between(0.45, 0.97);
                let knee = from + DVec3::new(off.x, off.y, 0.0) * mass * 0.4 - DVec3::Z * long * 0.3;
                let lean = g.any_way();
                g.cone(from, knee, 1.15, 1.1, LEAF);
                g.cone(knee, knee + DVec3::new(lean.x * 0.08, lean.y * 0.08, -1.0) * long * 0.7, 1.1, 0.85, LEAF_LIGHT);
            }
        }
        for tuft in 0..if size >= 1.0 { 3 } else { 1 } {
            let r = mass * size * g.between(0.85, 1.35) * (1.0 - 0.14 * tuft as f64) * if habit.weep >= 1.0 { 0.7 } else { 1.0 };
            // (each ball kept inside the tree's size, clusters and all: the
            // spray wanders, and the spread asked for is the spread)
            let held = |c: DVec3, r: f64| {
                let (room, far) = ((spread - r - 1.7).max(0.0), (c - fork).truncate().length());
                let back = (c - fork).truncate() * (room / far.max(1e-9)).min(1.0);
                DVec3::new(fork.x + back.x, fork.y + back.y, c.z.min(height - r - 1.7))
            };
            at = held(at, r);
            g.leaves(held(at + DVec3::Z * r * 0.2, r), DVec3::new(r, r, r * habit.flat));
            for _ in 0..2 {
                let (off, small) = (g.any_way(), r * g.between(0.55, 0.8));
                g.leaves(held(at + DVec3::new(off.x, off.y, off.z * habit.spray) * r * 0.9, small), DVec3::new(small, small, small * 0.72 * (habit.flat / 0.78).min(1.0)));
            }
            way = (way + g.any_way() * 0.6 + DVec3::Z * 0.2).normalize();
            way.z = way.z.max(-0.1) * (habit.spray / 0.5).min(1.0);
            at += way * r * 1.15;
        }
    }
    if fallen && habit.bloom && !tree.extras {
        // fallen petals: small flat drifts on the ground under the crown, thickest under its middle
        for _ in 0..(spread * spread * 0.035) as usize {
            let (way, far) = (g.between(0.0, TAU), g.unit().powf(0.7) * (spread - 2.0));
            let (r, pale) = (g.between(1.2, 2.0), g.unit() < 0.4);
            g.blob(DVec3::new(fork.x + way.cos() * far, fork.y + way.sin() * far, 0.35), DVec3::new(r, r, 0.75), if pale { LEAF_LIGHT } else { LEAF }, false);
        }
    }
}

/// Berries on a tuft of leaves at `at`, `r` across: a few small balls
/// standing just proud of its outside.
///
/// A box has no berries (its fruit is a small brown capsule); these are a
/// holly's or a cotoneaster's, asked for on a clipped bush because a hedge
/// in berry is what is wanted of it in a build.
/// https://www.rhs.org.uk/plants/hollies
pub(super) fn berries(g: &mut Grown, at: DVec3, r: f64, from: DVec3) {
    for _ in 0..2 {
        let out = ((at - from).normalize_or_zero() + g.any_way() * 0.7).normalize_or_zero();
        g.blob(at + out * (r + 0.3), DVec3::splat(1.25), EXTRA, false);
    }
}

/// One tuft of a hedge's leaves, on a face that looks `outward`, at `at`
/// on that face: a ball of leaves of about the size `mass`, with berries
/// on about one in three if the hedge has them.
///
/// It is set back from the face by its own size, by `back` more, and by
/// more again the looser the hedge. `keep` then has the last word on where
/// it is, given its place and its size: a hedge holds it inside its box.
/// Shared by the hedge laid along a line and the hedge grown over a solid
/// (see [`over`]), so that the two are one hedge.
#[allow(clippy::too_many_arguments)]
pub(super) fn tuft(g: &mut Grown, mass: f64, loose: f64, berried: bool, at: DVec3, outward: DVec3, back: f64, keep: &dyn Fn(DVec3, f64) -> DVec3) {
    let r = mass * g.between(0.8, 1.15);
    let at = at - outward * (r * 0.75 + back + loose * g.between(0.0, 0.45) * mass) + g.any_way() * 0.25 * mass * (0.3 + loose);
    let at = keep(at, r);
    g.leaves(at, DVec3::new(r, r, r * 0.8));
    // (as many to an area on a thin hedge, whose tufts are small and many, as on a thick one)
    if berried && g.unit() < 0.35 * (mass / 4.5).powi(2).min(1.0) {
        berries(g, at, r * 0.8, at - outward * mass);
    }
}
