//! Where a plant that lies along a line is laid: the line, the ground
//! a lawn's touches raise under it ([`Sculpt`]), and the run of a hedge
//! or of reeds along it (moved out of `tree.rs` by concern, 2026-11-20).

use super::*;

/// Where a hedge, a stand of reeds or a patch of grass lies: the line it
/// runs along, and for grass the places its ground is raised.
///
/// Everything is given from the plant's own foot, as its parts are.
#[derive(Clone, Debug, Default)]
pub struct Lay {
    /// the line it runs along, as points on the ground; two at least
    pub run: Vec<DVec3>,
    /// whether the line comes back to where it began
    pub closed: bool,
    /// whether the line is straight between its points, with corners at them
    pub sharp: bool,
    /// grass: how far below the level it lies on water stands in any hollow dug deeper than that; `None` for no water
    pub water: Option<f64>,
    /// grass: how thickly reeds stand round the water, 0 to 1
    pub reeds: f64,
    /// grass: 2 if a hollow on raised ground holds water of its own, with streams and falls down from it (see [`Waters`]); anything under 2 and all its water stands at one level
    pub levels: u8,
    /// grass: how readily steep ground is a cliff, 0 for never to 3 (see `grass::Ground`)
    pub cliffs: u8,
    /// grass: how steeply its ground slopes down to the floor at its outline, in cells down for each cell across; `None` for no slope, the ground keeping its height to the outline (see `grass::edged`)
    pub edge: Option<f64>,
    /// grass: what has been done to its ground, in order (see [`Sculpt`])
    pub mounds: Vec<Sculpt>,
    /// grass: how rough its raised and dug ground is, 0 for smooth to 1 (see `grass::roughened`)
    pub rough: f64,
    /// grass: how far a stream's water reaches to each side of its middle, in cells; 0 for the usual 1.7
    pub stream: f64,
    /// grass: a floating island's underside, how far it hangs as a share of the island's narrower width, how far apart its hanging points are pulled (0 to 1) and how many there are (0 for by the seed); `None` for no island (see `grass::underside`)
    pub island: Option<[f64; 3]>,
    /// grass: the smooth curve through its dots, which `curvy` blends its straight outline towards; empty for none
    pub curve: Vec<DVec3>,
    /// grass: how far its outline is from the straight one towards `curve`, 0 to 1, and how far it wobbles in and out, in cells
    pub curvy: f64,
    pub wobble: f64,
    /// grass: how deep under its level its ground may be dug; `None` for no limit
    pub depth: Option<f64>,
    /// grass: the terrain its touches are laid on, from its terrain touch (see `grass::terrain`); `None` for level ground
    pub terrain: Option<crate::grass::Terrain>,
}

/// One touch of a brush on the ground under grass: where, how wide, and
/// what it does. The ground is the floor with every touch applied to it
/// in turn (see [`ground`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sculpt {
    /// where on the ground, from the plant's foot
    pub at: DVec3,
    /// how far out from there it reaches
    pub range: f64,
    /// Pushing: how far the ground is raised at its middle, or lowered if
    /// negative. Flattening: the height the ground is brought to.
    pub amount: f64,
    /// bring the ground to a level, where otherwise it is pushed up or down
    pub flatten: bool,
    /// do all of it out to near the edge of its range and fall away over a narrow band there (see [`ground`]), where otherwise it eases off from its middle
    pub sharp: bool,
    /// a stroke of the Foliage Brush's Grass: no change to the ground, but
    /// the tufts within its range as thick as `amount` says, 0 to 100 (see
    /// `crate::grass::Grass::coverage`); later strokes over earlier ones
    pub tufts: bool,
    /// Its outline, where otherwise it is round: how far its shore is from
    /// its middle each of the sixteen ways round, bent into bays and spits
    /// (see `crate::grass::profile::pond_distance`); Randomize's ponds
    /// (`crate::spec::WARPED`, `crate::spec::pond_outline`). Worked out once
    /// for the touch, and not again at every cell it reaches.
    pub outline: Option<[f32; 16]>,
}

/// The least a brush reaches: under this a push is a spike.
pub const LEAST_RANGE: f64 = 4.0;

/// How high the ground under grass is at `p`, over the floor it lies on.
///
/// The touches are applied in the order they were made, as strokes of a
/// brush are, so a later one works on the ground the earlier ones left.
///
/// A push adds a smooth hill (or takes a hollow out of ground that has
/// been raised): `amount * (1 + cos(pi * d / range)) / 2` at the distance
/// `d` from its middle, nothing beyond its range. That is level at the
/// middle and level again at the edge, so hills run into one another and
/// into the flat with no crease.
/// https://en.wikipedia.org/wiki/Raised_cosine_distribution
///
/// Flattening moves the ground towards one height: all the way within
/// half its range, and by less from there out to the edge, on the same
/// curve. A terrace cut into a hillside then has a level top and a bank
/// that runs smoothly back into the hill.
///
/// A push down may take the ground below the floor the patch lies on:
/// that is how a pond is dug (see [`grass`]). The patch then reaches as
/// far below its own level as it was dug, and wants ground that deep
/// under it, or to be raised by as much.
///
/// A touch with a sharp edge does all it does out to a band at the edge
/// of its range, a fifth of the range wide and two cells at least, and
/// falls away over that band on the same curve: a table with steep
/// sides, or a pit with steep walls. It is there because the easing
/// curve cannot make a cliff under a wide level top: its steepest slope
/// is `pi * amount / (2 * range)`, 40 degrees only where the hill is
/// more than half as high as its range, and 60 where it is higher than
/// its range. Over the band the same height falls five times as steeply.
///
/// These curves are the landscape's shared height profiles
/// (`crate::grass::profile::touch_share`).
pub fn ground(touches: &[Sculpt], p: DVec3) -> f64 {
    ground_on(0.0, touches, p)
}

/// [`ground`], for ground that already stands `height` high at `p` from
/// touches made before these. The touches are applied one after another
/// to one number, so the ground after more touches is the ground before
/// them with those applied: the very same arithmetic in the same order,
/// which is what lets a lawn keep its heights from one touch to the next
/// ([`crate::grass`]) and still be, bit for bit, the lawn built whole.
pub fn ground_on(height: f64, touches: &[Sculpt], p: DVec3) -> f64 {
    let mut height = height;
    for touch in touches.iter().filter(|touch| !touch.tufts) {
        let range = touch.range.max(LEAST_RANGE);
        // (a pond's touch reads its distance against its outline, a closed spline bent by noise, and reaches no further than a round one: see `profile::pond_distance`)
        let d = if let Some(radii) = &touch.outline { crate::grass::profile::pond_distance(touch.at.truncate(), range, radii, p.truncate()) } else { touch.at.truncate().distance(p.truncate()) };
        if d >= range {
            continue;
        }
        let share = crate::grass::profile::touch_share(d, range, touch.sharp, touch.flatten);
        height += if touch.flatten { (touch.amount - height) * share } else { touch.amount * share };
    }
    height
}

impl Lay {
    /// Straight along x, `long` to each side of the foot.
    pub fn straight(long: f64) -> Lay {
        Lay { run: vec![-DVec3::X * long, DVec3::X * long], closed: false, sharp: false, water: None, reeds: 0.0, levels: 1, cliffs: 0, edge: None, mounds: Vec::new(), rough: 0.0, stream: 0.0, island: None, curve: Vec::new(), curvy: 0.0, wobble: 0.0, depth: None, terrain: None }
    }
}

/// A line along the ground with a way of finding the place so far along it.
pub(crate) struct Run {
    pub(crate) points: Vec<DVec3>,
    /// how far along the line each point is
    pub(super) along: Vec<f64>,
}

impl Run {
    pub(crate) fn new(lay: &Lay) -> Run {
        let mut points: Vec<DVec3> = lay.run.iter().map(|p| DVec3::new(p.x, p.y, 0.0)).collect();
        if lay.closed && points.len() > 2 {
            points.push(points[0]);
        }
        // (a point on top of the last has no direction, and is left out)
        points.dedup_by(|b, a| a.distance(*b) < 1e-6);
        if points.len() < 2 {
            points = vec![DVec3::ZERO, DVec3::X];
        }
        let mut along = vec![0.0];
        for i in 1..points.len() {
            along.push(along[i - 1] + points[i].distance(points[i - 1]));
        }
        Run { points, along }
    }

    pub(super) fn long(&self) -> f64 {
        *self.along.last().unwrap()
    }

    /// The place `s` along the line, and the way the line is heading
    /// there. Before its start and past its end it carries straight on.
    pub(super) fn place(&self, s: f64) -> (DVec3, DVec3) {
        let i = self.along.partition_point(|a| *a <= s).clamp(1, self.points.len() - 1);
        let heading = (self.points[i] - self.points[i - 1]).normalize();
        (self.points[i - 1] + heading * (s - self.along[i - 1]), heading)
    }

    /// Where a point of a plant grown straight along x, `half` to each
    /// side of its middle, is once the plant is laid along this line: as
    /// far along the line as it was along x, and as far to the side of it.
    pub(super) fn laid(&self, p: DVec3, half: f64) -> DVec3 {
        let (at, heading) = self.place(p.x + half);
        at + DVec3::new(-heading.y, heading.x, 0.0) * p.y + DVec3::Z * p.z
    }

    /// How far a point of the ground is from the line.
    pub(crate) fn distance(&self, p: DVec3) -> f64 {
        self.points.windows(2).map(|w| {
            let ab = w[1] - w[0];
            let t = ((p - w[0]).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            (w[0] + ab * t).truncate().distance(p.truncate())
        }).fold(f64::INFINITY, f64::min)
    }

    /// Whether a point of the ground is inside the line, taken as an
    /// outline (the even-odd rule, as `sdf::Fill` has it).
    pub(crate) fn holds(&self, p: DVec3) -> bool {
        let mut inside = false;
        let mut a = *self.points.last().unwrap();
        for &b in &self.points {
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
            a = b;
        }
        inside
    }
}

impl Grown {
    /// Lay everything grown since `parts` and `limbs` along `run` (see
    /// [`Run::laid`]).
    ///
    /// A hedge is grown straight and then laid along its line, where it
    /// could have been grown along the line from the start. Grown straight,
    /// its rows of tufts, its stems and its filling are each a few plain
    /// loops; and a hedge laid along a straight line is, part for part, the
    /// hedge there was before it could bend. A ball stays a ball and a
    /// branch a branch: each is moved, and none is sheared, so on a bend
    /// the tufts on the outside stand a little apart and those on the
    /// inside crowd, as leaves do.
    pub(super) fn lay_along(&mut self, parts: usize, limbs: usize, run: &Run, half: f64) {
        for part in &mut self.parts[parts..] {
            part.shape = match part.shape {
                Shape::Cone { a, ba, ra, rb, .. } => Shape::cone(run.laid(a, half), run.laid(a + ba, half), ra, rb),
                Shape::Blob { c, inv, least, leafy } => Shape::Blob { c: run.laid(c, half), inv, least, leafy },
                other => other,
            };
        }
        for limb in &mut self.limbs[limbs..] {
            limb.path.iter_mut().for_each(|p| *p = run.laid(*p, half));
        }
    }
}

impl Grown {
    /// Move everything grown since `parts` and `limbs` by `by`: a plant
    /// grown at the foot of a bed, set down in its place in it.
    pub(super) fn shift(&mut self, parts: usize, limbs: usize, by: DVec3) {
        for part in &mut self.parts[parts..] {
            part.shape.moved(by);
        }
        for limb in &mut self.limbs[limbs..] {
            limb.path.iter_mut().for_each(|p| *p += by);
        }
    }

    /// A trunk standing straight up from `foot` to the height `top`, as
    /// thick at each height as `thick` says: eight-sided, in lengths each
    /// of one size all the way up it.
    ///
    /// A round trunk fitted cell by cell is ramps and steps that change
    /// from one layer to the next, because a circle crosses every cell
    /// differently. An octagon whose four straight faces lie on the
    /// grid's own planes and whose four slanting ones run through cell
    /// corners is the same in every layer of a length, so each face is
    /// one tall brick and each corner one tall ramp, with a step only
    /// where the trunk changes size. Its size is therefore rounded to
    /// what puts its faces there: so many cells and a half from its
    /// middle, which stands in the middle of a cell. Below a cell and a
    /// half it is too thin to be eight-sided and is round as before.
    ///
    /// The sizes go in steps of a whole cell of radius, so a thin trunk's
    /// foot one step wider than its middle was 1.4 to 1.7 times as wide
    /// however little flare was asked for. Near the foot (below three
    /// thicknesses up, and half the trunk) it is therefore held to one
    /// step over its size there, and to that size itself where the trunk
    /// is three cells across: a flare is then shown only where the lattice
    /// can show it in proportion (docs/plan/plants.md §6.3). That is
    /// [`Base::Held`], and [`Base::Stepped`] is the foot as it was before.
    ///
    /// Held, an oak's foot was a plinth: its trunk a post straight down to
    /// a few layers off the ground, where it stepped out a cell all round,
    /// with a ledge on top (the user, on the pictures, 2026-11-18). A size
    /// rounded to the lattice can only widen in such steps, each sloped
    /// only over the length it ends. [`Base::Sloped`] makes the flare one
    /// length that slopes evenly from its size at the ground to the
    /// trunk's above it, so the trunk widens by a cell every few layers
    /// all the way down and has no straight length under its flare.
    pub(super) fn trunk(&mut self, foot: DVec3, top: f64, base: Base, thick: &dyn Fn(f64) -> f64, shade: u8) -> usize {
        let raw = |z: f64| (thick(z) - 0.5).round() + 0.5;
        let above = (top * 0.5).min(3.0 * thick(0.0));
        let cap = if raw(above) < 2.5 { raw(above) } else { raw(above) + 1.0 };
        // (sloped, the lengths over the flare's ramps are no wider than where the ramps end)
        let size = |z: f64| match base {
            Base::Held if z < above => raw(z).min(cap),
            Base::Sloped if z < above => raw(z).min(raw(above)),
            _ => raw(z),
        };
        let (mut path, mut radius) = (vec![foot], vec![thick(0.0)]);
        let mut from = 0.0;
        // (The sloped flare: a cell of size for every five layers of
        // height, from its size at the ground in to the trunk's size half
        // way up, or three thicknesses up, where `Held` holds it to. Five
        // up for each cell in is the slope the trunk's lengths take (see
        // below), and long ramps lie on it; one gentler slope over the
        // whole flare, tried first, was cut by the fit into upright faces
        // with a ledge where each ran out. Squeezed if need be to end by
        // that height: past it, a trunk made fatter is drawing in under
        // its fork, and ramps run on into that stood out from it.)
        if base == Base::Sloped && raw(0.0) >= 2.5 && raw(0.0) > raw(above) {
            let steps = raw(0.0) - raw(above);
            let each = (5.0f64).min((above / steps).floor()).max(1.0);
            let mut size = raw(0.0);
            while size > raw(above) {
                let (a, b) = (foot + DVec3::Z * from, foot + DVec3::Z * (from + each));
                self.parts.push(Part { shape: Shape::Column { a, b, ra: size, rb: size - 1.0, slack: slack_of(size, size - 1.0, each), cut: -1.0 }, shade });
                from += each;
                size -= 1.0;
                path.push(b);
                radius.push(thick(from));
            }
        }
        // the lengths of one size, from the ground (or the flare's top) up
        let mut lengths: Vec<(f64, f64, f64)> = Vec::new();
        while from < top {
            let now = size(from);
            let mut to = (from + 1.0).min(top);
            while to < top && size(to) == now {
                to = (to + 1.0).min(top);
            }
            lengths.push((from, to, now));
            from = to;
        }
        for (i, &(from, to, now)) in lengths.iter().enumerate() {
            // Where the next length is narrower, the top of this one
            // slopes in to it, five cells up for each cell in where it has
            // the length: a face of long ramps. (Two up for each in, tried
            // first, was a chamfer: a table leg, turned.) Left square, each change of size was a ledge
            // round the trunk, and a trunk that widens to its foot was a
            // post standing on a plinth.
            let next = lengths.get(i + 1).map_or(now, |l| l.2);
            let slope = if next < now && next >= 1.5 { (5.0 * (now - next)).min(to - from) } else { 0.0 };
            let (a, m, b) = (foot + DVec3::Z * from, foot + DVec3::Z * (to - slope), foot + DVec3::Z * to);
            if now >= 1.5 {
                if to - slope > from {
                    self.parts.push(Part { shape: Shape::Column { a, b: m, ra: now, rb: now, slack: 1.0, cut: (now * std::f64::consts::SQRT_2).round() }, shade });
                }
                if slope > 0.0 {
                    self.parts.push(Part { shape: Shape::Column { a: m, b, ra: now, rb: next, slack: slack_of(now, next, slope), cut: -1.0 }, shade });
                }
            } else {
                self.cone(a, b, thick(from).max(0.7), thick(to).max(0.7), shade);
            }
            path.push(b);
            radius.push(thick(to));
        }
        self.limb_record(path, radius, None, 0)
    }
}

/// The `slack` of a trunk's length that slopes in from size `ra` to `rb`
/// over `h` up (`Shape::Column` with `cut < 0`): one over the steepest its
/// terms rise, so that its value is never more than the distance. Its side
/// rises `(ra - rb) / h` for each one up; its slanting faces, which go
/// from the one size's octagon to the other's, `(on(ra) - on(rb)) / (h *
/// sqrt 2)`, which is more where `on` steps by two (4 to 3).
fn slack_of(ra: f64, rb: f64, h: f64) -> f64 {
    let on = |r: f64| (r * std::f64::consts::SQRT_2).round();
    let rise = ((ra - rb) / h).abs().max(((on(ra) - on(rb)) / (h * std::f64::consts::SQRT_2)).abs());
    1.0 / (1.0 + rise * rise).sqrt()
}
