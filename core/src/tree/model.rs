//! What a plant is made of and how it is fitted to bricks: the simple
//! solids it is the union of ([`Shape`]), its limbs and parts as they
//! grow ([`Grown`]), and the [`Model`] that answers for each cell how
//! much of it the plant fills (moved out of `tree.rs` by concern,
//! 2026-11-20).

use super::*;

/// One simple solid of the many a tree is the union of.
///
/// A plain enum matched where it is used, and not a trait object: a fit
/// asks for some millions of distances, and a call through a table for each
/// part of each would be a large share of the time.
#[derive(Clone, Copy, Debug)]
pub(super) enum Shape {
    /// A round cone: the solid swept by a ball moving from `a` to `a + ba`
    /// while its radius goes from `ra` to `rb`. Exact distance, after
    /// Quilez: https://iquilezles.org/articles/distfunctions/
    /// A tube with its radius merely blended along it is cheaper and is
    /// not a distance: it claims the surface of a steep taper is further
    /// off than it is, which the fitter's skipping of empty space trusts.
    Cone { a: DVec3, ba: DVec3, ra: f64, rb: f64, l2: f64, il2: f64, a2: f64 },
    /// An ellipsoid. `leafy` ones are leaves, lit from above (see [`Model::shade`]).
    Blob { c: DVec3, inv: DVec3, least: f64, leafy: bool },
    /// A length of a palm's trunk: eight-sided in plan, from height
    /// `a.z` to `b.z`, its middle going from `a` to `b` and its size from
    /// `ra` to `rb` (the distance from the middle to a face). The section
    /// is taken level and not square to the lean, which keeps four of the
    /// eight faces on the grid's own planes whatever the lean; `slack`
    /// makes up for the lean, so the value is never more than the distance.
    /// `cut` is where its four slanting faces are, as the sum of the two
    /// distances out along x and y at which they lie: for a regular
    /// octagon the size times the root of 2, and for a trunk on the
    /// lattice the whole number nearest that (see [`Grown::trunk`]). 0
    /// for regular, and under 0 for a length that slopes from one size
    /// on the lattice to another.
    Column { a: DVec3, b: DVec3, ra: f64, rb: f64, slack: f64, cut: f64 },
    /// An ellipsoid at any angle: `turn` takes a point into its own frame,
    /// where it is a `Blob` of radii `1 / inv`. Turning changes no length,
    /// so its value is Blob's, never more than the distance. A prickly
    /// pear's pad, a vine's leaf and a bracket's shelf lie at angles
    /// a Blob, square to the grid, cannot take (plants.md 2.2). A quaternion
    /// and not a matrix: four numbers where nine would make every part
    /// larger, and parts are read millions of times a fit.
    Disc { c: DVec3, turn: glam::DQuat, inv: DVec3, least: f64 },
    /// A round cone in the half-plane through an axis, spun about it: the
    /// solid of revolution whose section is the round cone from `a` to
    /// `b` (each as distance out from the axis and height along it) of
    /// radii `ra` and `rb`. The axis goes through `c` along `up`. A
    /// mushroom's cap and its ring are such solids, a chain of
    /// these following the section's middle line (plants.md 3.3.1).
    ///
    /// The distance is the section's, which for a solid of revolution is
    /// the true distance: the nearest point of it lies in the half-plane
    /// through the point and the axis. It is exact, as a round cone is,
    /// where a stack of flattened balls was not even a lower bound once
    /// stacked, and a flat cap of round cones along the axis swelled into
    /// balls as wide as the cap. A section that reaches the axis is taken
    /// with its mirror image, as the solid it spins into is.
    Spun { c: DVec3, up: DVec3, a: glam::DVec2, b: glam::DVec2, ra: f64, rb: f64 },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Part {
    pub(super) shape: Shape,
    pub(super) shade: u8,
}

impl Shape {
    pub(super) fn cone(a: DVec3, b: DVec3, ra: f64, rb: f64) -> Shape {
        let ba = b - a;
        let (l2, rr) = (ba.length_squared(), ra - rb);
        // one end's ball holds the other's: the whole is that ball
        if l2 <= rr * rr + 1e-9 {
            let (c, r) = if ra >= rb { (a, ra) } else { (b, rb) };
            return Shape::Blob { c, inv: DVec3::splat(1.0 / r), least: r, leafy: false };
        }
        Shape::Cone { a, ba, ra, rb, l2, il2: 1.0 / l2, a2: l2 - rr * rr }
    }

    pub(super) fn distance(&self, p: DVec3) -> f64 {
        match *self {
            Shape::Cone { a, ba, ra, rb, l2, il2, a2 } => {
                let (pa, rr) = (p - a, ra - rb);
                let y = pa.dot(ba);
                let z = y - l2;
                let x2 = (pa * l2 - ba * y).length_squared();
                let (y2, z2) = (y * y * l2, z * z * l2);
                let k = rr.signum() * rr * rr * x2;
                if z.signum() * a2 * z2 > k {
                    (x2 + z2).sqrt() * il2 - rb
                } else if y.signum() * a2 * y2 < k {
                    (x2 + y2).sqrt() * il2 - ra
                } else {
                    ((x2 * a2 * il2).sqrt() + y * rr) * il2 - ra
                }
            }
            // (as `sdf::Field::Ellipsoid`: exact for a ball, and never more than the distance)
            Shape::Blob { c, inv, least, .. } => (((p - c) * inv).length() - 1.0) * least,
            Shape::Disc { c, turn, inv, least } => ((turn * (p - c) * inv).length() - 1.0) * least,
            Shape::Spun { c, up, a, b, ra, rb } => {
                let d = p - c;
                let along = d.dot(up);
                let out = (d - up * along).length();
                let q = glam::DVec2::new(out, along);
                spun(q, a, b, ra, rb).min(spun(glam::DVec2::new(-out, along), a, b, ra, rb))
            }
            Shape::Column { a, b, ra, rb, slack, cut } => {
                let t = ((p.z - a.z) / (b.z - a.z)).clamp(0.0, 1.0);
                let q = (p.truncate() - a.truncate().lerp(b.truncate(), t)).abs();
                let size = ra + (rb - ra) * t;
                let slant = if cut > 0.0 {
                    (q.x + q.y - cut) * FRAC_1_SQRT_2
                } else if cut < 0.0 {
                    // (a trunk's slope from one size to the next: from the one's slanting faces to the other's)
                    let on = |r: f64| (r * std::f64::consts::SQRT_2).round();
                    (q.x + q.y - (on(ra) + (on(rb) - on(ra)) * t)) * FRAC_1_SQRT_2
                } else {
                    (q.x + q.y) * FRAC_1_SQRT_2 - size
                };
                let out = (q.x.max(q.y) - size).max(slant);
                (out * slack).max(a.z - p.z).max(p.z - b.z)
            }
        }
    }

    // Every shape's value is never more than the distance to its surface,
    // from inside as well as from outside, which `Model::cell_bits` relies
    // on to settle a cell's samples from the cell's middle. The round cone
    // and the solid spun from one are exact distances; an ellipsoid's value
    // (`Blob`, `Disc`) is under the distance both ways (its points scaled
    // by the radii move at most one over the least radius as far); and a
    // trunk's length (`Column`) rises no more than one for each one across,
    // which its `slack` sees to (`a_trunks_value_rises_no_faster_than_the_distance`).
    // Until runon43 a length that slopes from one size to the next rose
    // faster, so a trunk was asked at every sample its box did not miss;
    // asked from the middle as the rest are, the bricks are the same and
    // the time too (an oak six times its size 5.0 s on one thread either
    // way, a palm 300 tall 0.31 s), and the box test went.

    /// A box that holds it.
    pub(super) fn bounds(&self) -> (DVec3, DVec3) {
        match *self {
            Shape::Cone { a, ba, ra, rb, .. } => ((a - ra).min(a + ba - rb), (a + ra).max(a + ba + rb)),
            Shape::Blob { c, inv, .. } => (c - 1.0 / inv, c + 1.0 / inv),
            Shape::Column { a, b, ra, rb, .. } => {
                // (to its corners, which are further out than its faces)
                let r = ra.max(rb) * 1.09;
                (a.min(b) - DVec3::new(r, r, 0.0), a.max(b) + DVec3::new(r, r, 0.0))
            }
            // (a ball round its middle as wide as its longest radius: a box round it turned is no tighter for most turns)
            Shape::Disc { c, inv, .. } => {
                let r = 1.0 / inv.min_element();
                (c - r, c + r)
            }
            // (a ball round where the section's ends lie on the axis, as far as the section reaches)
            Shape::Spun { c, up, a, b, ra, rb } => {
                let (low, high) = ((a.y - ra).min(b.y - rb), (a.y + ra).max(b.y + rb));
                let out = (a.x.abs() + ra).max(b.x.abs() + rb);
                let (m, half) = (c + up * (low + high) / 2.0, (high - low) / 2.0);
                let r = (out * out + half * half).sqrt();
                (m - r, m + r)
            }
        }
    }

    /// Moved by `by`.
    pub(super) fn moved(&mut self, by: DVec3) {
        match self {
            Shape::Cone { a, .. } => *a += by,
            Shape::Blob { c, .. } | Shape::Disc { c, .. } | Shape::Spun { c, .. } => *c += by,
            Shape::Column { a, b, .. } => {
                *a += by;
                *b += by;
            }
        }
    }
}

/// The distance from `q` to the round cone from `a` to `b` of radii `ra`
/// and `rb`, in the plane: Quilez's uneven capsule.
/// https://iquilezles.org/articles/distfunctions2d/
pub(super) fn spun(q: glam::DVec2, a: glam::DVec2, b: glam::DVec2, ra: f64, rb: f64) -> f64 {
    let (p, ab) = (q - a, b - a);
    let h = ab.length_squared();
    if h < 1e-12 {
        return p.length() - ra.max(rb);
    }
    let r = ra - rb;
    // one end's circle holds the other's: the whole is that circle
    if h <= r * r {
        return if ra >= rb { p.length() - ra } else { (q - b).length() - rb };
    }
    let q = glam::DVec2::new(p.dot(glam::DVec2::new(ab.y, -ab.x)).abs(), p.dot(ab)) / h;
    let c = glam::DVec2::new((h - r * r).sqrt(), r);
    let (k, m, n) = (c.x * q.y - c.y * q.x, c.dot(q), q.dot(q));
    if k < 0.0 {
        (h * n).sqrt() - ra
    } else if k > c.x {
        (h * (n + 1.0 - 2.0 * q.y)).sqrt() - rb
    } else {
        m - ra
    }
}

/// One limb of a tree's skeleton, for whoever wants to check a tree's
/// structure: the line it follows, and how thick it is at each point of it.
#[derive(Clone, Debug)]
pub struct Limb {
    pub path: Vec<DVec3>,
    pub radius: Vec<f64>,
    /// the limb it springs from; `None` for the trunk
    pub parent: Option<usize>,
    /// 0 for the trunk, 1 for what springs from it, and so on
    pub level: u8,
}

/// What a tree is grown into before it is a solid: its parts and skeleton.
pub(super) struct Grown {
    pub(super) parts: Vec<Part>,
    pub(super) limbs: Vec<Limb>,
    /// each place a limb divides: its radius there, and the radii of what it divides into
    pub(super) forks: Vec<(f64, Vec<f64>)>,
    pub(super) numbers: Numbers,
}

impl Grown {
    pub(super) fn unit(&mut self) -> f64 {
        self.numbers.unit()
    }

    /// From `low` to `high`.
    pub(super) fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    /// A direction, any at all, evenly.
    pub(super) fn any_way(&mut self) -> DVec3 {
        let (z, turn) = (self.between(-1.0, 1.0), self.between(0.0, TAU));
        let flat = (1.0 - z * z).max(0.0).sqrt();
        DVec3::new(flat * turn.cos(), flat * turn.sin(), z)
    }

    pub(super) fn cone(&mut self, a: DVec3, b: DVec3, ra: f64, rb: f64, shade: u8) {
        self.parts.push(Part { shape: Shape::cone(a, b, ra, rb), shade });
    }

    pub(super) fn blob(&mut self, c: DVec3, radii: DVec3, shade: u8, leafy: bool) {
        self.parts.push(Part { shape: Shape::Blob { c, inv: 1.0 / radii, least: radii.min_element(), leafy }, shade });
    }

    /// A tuft of leaves: a ball of them, `radii` to each side of `c`.
    ///
    /// Built as a smaller ball with many small ones standing out of it all
    /// over, each a cluster of leaves two or three cells across, and the
    /// gaps between them the hollows. A smooth ball of bricks is a
    /// boulder. The first roughening was smooth noise added to the ball's
    /// distance, which looked much the same and cost four times as much:
    /// noise steepens a distance function, so every value had to be more
    /// than halved to stay an underestimate, and the fitter then sampled
    /// twice as deep a shell of cells, working the noise out at each. A
    /// union of balls is an exact distance with nothing to make up for.
    pub(super) fn leaves(&mut self, c: DVec3, radii: DVec3) {
        let least = radii.min_element();
        self.blob(c, (radii - 1.5).max(DVec3::splat(1.0)), LEAF, true);
        if least < 2.6 {
            return; // too small to have clusters: the ball itself
        }
        // enough clusters to cover three quarters of it
        let area = 4.0 * PI * (radii.x * radii.y + radii.x * radii.z + radii.y * radii.z) / 3.0;
        for _ in 0..(area * 0.75 / (PI * 2.3 * 2.3)).round() as usize {
            let (way, r) = (self.any_way(), self.between(1.6, 3.0).min(least * 0.75));
            self.blob(c + way * (radii - 0.9), DVec3::new(r, r, r * 0.85), LEAF, true);
        }
    }

    /// A limb along `path`, as round cones end to end, and its record.
    pub(super) fn limb(&mut self, path: Vec<DVec3>, radius: Vec<f64>, parent: Option<usize>, level: u8, shade: u8) -> usize {
        for i in 1..path.len() {
            self.cone(path[i - 1], path[i], radius[i - 1], radius[i], shade);
        }
        self.limbs.push(Limb { path, radius, parent, level });
        self.limbs.len() - 1
    }
}

/// Smallest bucket of the grid the parts are filed in, in cells, and the
/// most buckets it may have (as `sdf::PolyDist`).
///
/// One cell, where a path's segments are filed four cells to a bucket.
/// A bough of a pine is side shoots two cells apart, and a bucket four
/// cells wide lists fifty of them: measured, a pine then spent 350
/// nanoseconds a sample and three seconds a build, all of it comparing
/// with parts that were not the nearest. A bucket of one cell lists the
/// three or four that could be. A tree too large for that many buckets
/// gets larger ones.
pub(super) const BUCKET: f64 = 1.0;
pub(super) const MAX_BUCKETS: f64 = 2_000_000.0;

/// How near a bucket a part must come to be filed in it. A sample whose
/// bucket lists nothing is at least this far from the tree, which is all
/// the fitter asks of a far sample: over 0.87 of a cell, a cell's half
/// diagonal, it does not look closer.
pub(super) const NEAR: f64 = 0.9;

/// How far a sample of a cell is from the cell's middle at the most: the
/// samples are at 1/8 and 3/8 of a cell to each side of it
/// (`fit_volume::sample`), so the root of 3 times 3/8, 0.6495, with room
/// over for rounding. A part whose value at the middle is over this holds
/// none of the cell's samples (see [`Model::cell_bits`]).
const SAMPLE_REACH: f64 = 0.65;

/// The most parts [`Model::cell_bits`] keeps track of for one cell, on
/// the stack. A cell is filed in some five; one near more is asked
/// sample by sample, as `eval` asks.
const CELL_PARTS: usize = 64;

/// How many buckets, each way, to one of the coarse grid that says how far
/// the empty buckets are from the tree.
pub(super) const COARSE: usize = 4;

/// The patches of light and shade on leaves repeat every this many of
/// their own lengths, each way: their numbers are a table.
pub(super) const LATTICE: usize = 32;

/// A tree as a solid: its parts, filed for quick lookup.
#[derive(Clone)]
pub struct Model {
    pub(super) kind: Kind,
    pub(super) parts: Vec<Part>,
    /// the tree's skeleton (see [`Limb`])
    pub limbs: Vec<Limb>,
    /// each place a limb divides: its radius there, and the radii of what it divides into
    pub forks: Vec<(f64, Vec<f64>)>,
    /// the height of the ground it stands on: nothing of it is below
    pub(super) ground: f64,
    pub(super) lo: DVec3,
    pub(super) hi: DVec3,
    pub(super) origin: DVec3,
    pub(super) bucket: f64,
    /// one over `bucket`
    pub(super) per_bucket: f64,
    pub(super) dims: [usize; 3],
    /// the size of the coarse grid `clear` is on
    pub(super) coarse: [usize; 3],
    /// bucket b holds `items[start[b]..start[b + 1]]`
    pub(super) start: Vec<u32>,
    pub(super) items: Vec<u32>,
    /// for each bucket of a grid `COARSE` times coarser, a distance every point of it is at least from every part not listed in its bucket
    pub(super) clear: Vec<f32>,
    /// the numbers the patches of light on leaves are blended from (see [`LATTICE`])
    pub(super) lattice: Vec<f32>,
    /// A solid the plant is cut off at, [`PROUD`] outside it: for hedge grown over a form (see [`over`]). Asked where the plant is, not from its foot.
    pub(super) within: Option<std::sync::Arc<dyn Fn(DVec3) -> f64 + Send + Sync>>,
    /// The most y anything of it reaches: the face of the tree a bracket
    /// fungus stands against, which is the high y side of its box when it
    /// has no stump of its own (plants.md 3.3.4), and the trunk an orchid
    /// or a liana grows on (see [`jungle`]). A half-space cut off by a
    /// plain `max`, which keeps the value under the distance.
    pub(super) cut: Option<f64>,
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a {:?} of {} parts", self.kind, self.parts.len())
    }
}

/// A number from 0 up to 1 for each lattice point, the same every time.
pub(crate) fn hash(x: i32, y: i32, z: i32, seed: u32) -> f64 {
    // a few rounds of multiply and shift, as in `pattern::Numbers`
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (z as u32).wrapping_mul(0xC2B2_AE3D) ^ seed;
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f64 / 4_294_967_296.0
}

/// Smooth noise from -1 to 1: a number at each lattice point, blended
/// between them ("value noise"). Gradient noise is smoother still and costs
/// three times the arithmetic, for a surface that is then cut into bricks.
/// https://en.wikipedia.org/wiki/Value_noise
pub(super) fn noise(lattice: &[f32], p: DVec3) -> f64 {
    let f = p.floor();
    let (x, y, z) = (f.x as i64, f.y as i64, f.z as i64);
    let t = p - f;
    let t = t * t * (3.0 - 2.0 * t);
    let wrap = |v: i64| v.rem_euclid(LATTICE as i64) as usize;
    let at = |i: i64, j: i64, k: i64| lattice[wrap(x + i) + LATTICE * (wrap(y + j) + LATTICE * wrap(z + k))] as f64;
    let along = |j: i64, k: i64| at(0, j, k) + (at(1, j, k) - at(0, j, k)) * t.x;
    let low = along(0, 0) + (along(1, 0) - along(0, 0)) * t.y;
    let high = along(0, 1) + (along(1, 1) - along(0, 1)) * t.y;
    2.0 * (low + (high - low) * t.z) - 1.0
}

impl Model {
    /// Grow the tree `tree` describes, standing at `base`, `height` tall
    /// and reaching `spread` to each side.
    ///
    /// The parts are filed in a uniform grid of buckets, each listing the
    /// parts that come within [`NEAR`] of it, so that a sample reads one
    /// bucket's list (some five parts) and not all of them (some five
    /// thousand). A tree of boxes round the parts would serve as well and
    /// be no faster here: the parts are small and spread evenly through
    /// the crown, which is the case a uniform grid is best at, and a
    /// sample finds its bucket by three multiplications with no descent.
    pub fn new(tree: &Tree, base: DVec3, height: f64, spread: f64) -> Model {
        Model::with_length(tree, base, height, spread, spread * HEDGE_LENGTH)
    }

    /// [`Model::new`], for a plant that has a length as well: a hedge
    /// reaches `long` to each side of its middle along x. Other kinds take
    /// no notice of it.
    pub fn with_length(tree: &Tree, base: DVec3, height: f64, spread: f64, long: f64) -> Model {
        Model::laid(tree, base, height, spread, &Lay::straight(long))
    }

    /// [`Model::new`], for a plant that lies along a line: a hedge, a
    /// stand of reeds or a patch of grass (see [`Lay`]). Other kinds take
    /// no notice of the line.
    pub fn laid(tree: &Tree, base: DVec3, height: f64, spread: f64, lay: &Lay) -> Model {
        Model::laid_all(tree, base, height, spread, std::slice::from_ref(lay))
    }

    /// [`Model::laid`], for a hedge or reeds along several lines at once,
    /// as one plant: the walls of a maze (see [`crate::maze`]). The parts
    /// grown along every line are one solid, so where two lines meet the
    /// hedges run into each other, and no brick is laid twice. The plants
    /// the kind counts are shared among the lines by their length, one to
    /// a line at the least. Other kinds grow along the first line only.
    ///
    /// This is the one way a maze reaches into this file. A hedge for
    /// each wall, each built on its own, would have been bricks laid
    /// twice over wherever two walls meet.
    pub fn laid_all(tree: &Tree, base: DVec3, height: f64, spread: f64, lays: &[Lay]) -> Model {
        Model::grown(tree, base, height, spread, lays, None, true)
    }

    /// [`Model::new`], for the plant in a pot (`furniture::pots`): never
    /// built as the user's small flowers are (see `small`), however small
    /// its pot makes it. A pot's plant is grown at the size its pot has
    /// room for, a tulip in a small pot under 20 cells, and was built as a
    /// tulip is before the small flowers came; it is kept so.
    ///
    /// Built small was tried when the plants were first sized to their
    /// pots (2026-11-19), and was worse: a small flower's head is two
    /// cells on a stem one cell thick, and in a pot of brown stems it was
    /// sticks with a dot on each. Sized by its flowers, with its leaves
    /// let hang over the rim (see `pots::grow`), the plant has room
    /// enough to be built whole.
    pub(crate) fn in_pot(tree: &Tree, base: DVec3, height: f64, spread: f64) -> Model {
        Model::grown(tree, base, height, spread, &[Lay::straight(spread * HEDGE_LENGTH)], None, false)
    }

    /// Hedge grown over a solid, which is given from `base` as a plant's
    /// parts are (see [`over`]). `tree` gives its density, its looseness,
    /// its berries and its seed, whatever kind it says it is.
    pub fn over(tree: &Tree, base: DVec3, over: &Over) -> Model {
        Model::grown(&Tree { kind: Kind::Hedge, ..*tree }, base, over.hi.z, over.half, &[], Some(over), false)
    }

    /// What [`Model::laid_all`] and [`Model::over`] both are: the plant
    /// grown, moved to where it stands, and filed.
    /// The plant `tree` describes grown standing on the origin, before it
    /// is moved to where it stands and filed: its parts and skeleton, and
    /// the settings, height and spread it was grown at, each held to what
    /// it may be. [`Model::grown`] files what this grows, and [`trunk_face`]
    /// reads a tree's trunk from its skeleton without filing anything.
    pub(super) fn grow(tree: &Tree, height: f64, spread: f64, lays: &[Lay], over: Option<&Over>, small_ok: bool) -> (Tree, f64, f64, Grown) {
        let none = Lay::default();
        let lay = lays.first().unwrap_or(&none);
        let tree = tree.clamped();
        // (a pot's plant at the least it was before flowers could be small: see `Model::in_pot`)
        let least = if small_ok { Tree::least_height(tree.kind) } else { Tree::least_height(tree.kind).max(LEAST_HEIGHT) };
        let (height, spread) = (height.max(least), spread.max(Tree::least_spread(tree.kind)));
        // each kind has numbers of its own from one seed (see `Plant::salt`)
        let salt = 0x7EE5_0001u64 + tree.kind.plant().salt;
        let mut grown = Grown { parts: Vec::new(), limbs: Vec::new(), forks: Vec::new(), numbers: Numbers(tree.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt) };
        match (tree.kind.plant().grow, over) {
            // (hedge grown over a solid, which only `Model::over` asks for, and of a hedge)
            (_, Some(over)) if tree.kind == Kind::Hedge => over::hedge(&mut grown, &tree, over),
            // (a flower under a size is built as the user's small ones are: see `small`)
            (Grow::Plain(_), _) if small_ok && small::is_small(tree.kind, height) => small::flowers(&mut grown, &tree, height, spread),
            (Grow::Plain(grow), _) => grow(&mut grown, &tree, height, spread),
            // (a pot is laid out, not grown: `spec` sends these to the furniture's code before they reach here)
            (Grow::Pot, _) => {}
            (Grow::Broadleaf { habit, fallen }, _) => broadleaf(&mut grown, &tree, height, spread, habit, fallen && lay.closed),
            (Grow::Along, _) => {
                // grown straight, then laid along its line (see [`Grown::lay_along`]); of several lines, each line's after the last's
                let runs: Vec<Run> = lays.iter().map(Run::new).collect();
                let all: f64 = runs.iter().map(|run| run.long()).sum();
                for (lay, run) in lays.iter().zip(&runs) {
                    let (parts, limbs) = (grown.parts.len(), grown.limbs.len());
                    let half = run.long() / 2.0;
                    let closed = lay.closed && lay.run.len() > 2;
                    // (of several lines, each has its share of the plants, by its length)
                    let tree = if lays.len() > 1 { Tree { count: ((tree.count as f64 * run.long() / all.max(1e-9)).round() as i32).max(1), ..tree } } else { tree };
                    if tree.kind == Kind::Hedge {
                        hedge(&mut grown, &tree, height, spread, half, closed);
                        grown.lay_along(parts, limbs, run, half);
                        // At a sharp corner the straight hedge laid round it
                        // opens on the outside like a hinge. A round post of
                        // the same leaves stands in each corner and closes it.
                        if lay.sharp {
                            let corners = if closed { 0..run.points.len() - 1 } else { 1..run.points.len() - 1 };
                            let mass = (spread * 0.3).clamp(2.6, height * 0.3);
                            for at in corners.map(|i| run.points[i]) {
                                grown.blob(at + DVec3::Z * height * 0.5, DVec3::new(spread - mass, spread - mass, height * 0.5 - mass * 0.5), LEAF_DARK, true);
                                let rows = ((height * 0.9) / (mass * 1.15)).ceil() as usize;
                                for row in 0..=rows {
                                    for k in 0..10 {
                                        let way = TAU * (k as f64 + 0.5 * (row % 2) as f64) / 10.0;
                                        let r = mass * grown.between(0.8, 1.1);
                                        let out = if row == rows { (spread - r - 1.7) * (k as f64 / 10.0) } else { spread - r - 1.7 };
                                        grown.leaves(at + DVec3::new(way.cos(), way.sin(), 0.0) * out.max(0.0) + DVec3::Z * (height * 0.1 + r * 0.4 + (height * 0.9 - r * 1.2) * row as f64 / rows as f64), DVec3::new(r, r, r * 0.8));
                                    }
                                }
                            }
                        }
                    } else if closed {
                        reeds(&mut grown, &tree, height, spread, half, Some(run));
                    } else {
                        reeds(&mut grown, &tree, height, spread, half, None);
                        grown.lay_along(parts, limbs, run, half);
                    }
                }
            }
        }
        // its ivy or vines, after the tree, where it is ticked and the tree carries them (see `climber`)
        if tree.ivy {
            if let Ok(climber) = climber_fits(&tree, height) {
                climber::grow(&mut grown, &tree, height, climber);
            }
        }
        (tree, height, spread, grown)
    }

    pub(super) fn grown(tree: &Tree, base: DVec3, height: f64, spread: f64, lays: &[Lay], over: Option<&Over>, small_ok: bool) -> Model {
        let (tree, _, spread, mut grown) = Model::grow(tree, height, spread, lays, over, small_ok);
        // grown standing on the origin; moved to where it stands, on the
        // floor of the cell its point is in
        let floor = base.z.floor();
        let stand = DVec3::new(base.x, base.y, floor);
        let ground = floor;
        for part in &mut grown.parts {
            part.shape.moved(stand);
        }
        for limb in &mut grown.limbs {
            limb.path.iter_mut().for_each(|p| *p += stand);
        }
        let (mut lo, mut hi) = (DVec3::MAX, DVec3::MIN);
        for part in &grown.parts {
            let (a, b) = part.shape.bounds();
            (lo, hi) = (lo.min(a), hi.max(b));
        }
        lo.z = lo.z.max(ground);
        let origin = lo - NEAR - 0.01;
        let size = hi + NEAR + 0.01 - origin;
        let bucket = BUCKET.max((size.x * size.y * size.z / MAX_BUCKETS).cbrt());
        let dims = (size / bucket).to_array().map(|d| d.floor() as usize + 1);
        let index = |x: usize, y: usize, z: usize| x + dims[0] * (y + dims[1] * z);
        let half = bucket * 0.5 * 3f64.sqrt();
        // two passes, as `sdf::PolyDist`: count each bucket's parts, then fill
        let mut start = vec![0u32; dims[0] * dims[1] * dims[2] + 1];
        let each = |f: &mut dyn FnMut(usize, u32)| {
            for (n, part) in grown.parts.iter().enumerate() {
                let (a, b) = part.shape.bounds();
                let reach = NEAR;
                let low = ((a - reach - origin) / bucket).floor().max(DVec3::ZERO).to_array().map(|v| v as usize);
                let high = ((b + reach - origin) / bucket).floor().to_array();
                let high = [0, 1, 2].map(|i| (high[i].max(0.0) as usize).min(dims[i] - 1));
                for z in low[2]..=high[2] {
                    for y in low[1]..=high[1] {
                        for x in low[0]..=high[0] {
                            // its box reaches the bucket; does it? A long
                            // slanting branch's box is mostly empty.
                            let middle = origin + (DVec3::new(x as f64, y as f64, z as f64) + 0.5) * bucket;
                            if part.shape.distance(middle) <= half + reach {
                                f(index(x, y, z), n as u32);
                            }
                        }
                    }
                }
            }
        };
        each(&mut |b, _| start[b + 1] += 1);
        for b in 1..start.len() {
            start[b] += start[b - 1];
        }
        let mut items = vec![0u32; *start.last().unwrap() as usize];
        let mut next = start.clone();
        each(&mut |b, n| {
            items[next[b] as usize] = n;
            next[b] += 1;
        });
        // How clear of the tree the empty buckets are, worked out on a
        // grid `COARSE` times coarser: a coarse bucket k away from every
        // one with anything in it is (k - 1) coarse buckets clear of every
        // part. The fitter passes over a whole block of cells whose middle
        // is 7 cells clear, which is most of the box round a tree. On the
        // buckets themselves this took longer than growing the tree.
        let coarse = dims.map(|d| d.div_ceil(COARSE));
        let wide = |x: usize, y: usize, z: usize| x + coarse[0] * (y + coarse[1] * z);
        let mut steps = vec![u8::MAX; coarse[0] * coarse[1] * coarse[2]];
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let b = index(x, y, z);
                    if start[b + 1] > start[b] {
                        steps[wide(x / COARSE, y / COARSE, z / COARSE)] = 0;
                    }
                }
            }
        }
        let far = (8.0 / (bucket * COARSE as f64)).ceil() as u8 + 1;
        for step in 1..=far {
            let before = steps.clone();
            for z in 0..coarse[2] {
                for y in 0..coarse[1] {
                    for x in 0..coarse[0] {
                        if before[wide(x, y, z)] != u8::MAX {
                            continue;
                        }
                        let beside = (z.saturating_sub(1)..=(z + 1).min(coarse[2] - 1)).any(|k| (y.saturating_sub(1)..=(y + 1).min(coarse[1] - 1)).any(|j| (x.saturating_sub(1)..=(x + 1).min(coarse[0] - 1)).any(|i| before[wide(i, j, k)] == step - 1)));
                        if beside {
                            steps[wide(x, y, z)] = step;
                        }
                    }
                }
            }
        }
        let clear = steps.iter().map(|s| NEAR.max(((*s).clamp(1, far + 1) - 1) as f64 * bucket * COARSE as f64) as f32).collect();
        let seed = tree.seed as u32 ^ 0x5EED;
        let lattice = (0..LATTICE * LATTICE * LATTICE).map(|n| hash((n % LATTICE) as i32, (n / LATTICE % LATTICE) as i32, (n / (LATTICE * LATTICE)) as i32, seed) as f32).collect();
        // (on the last whole cell inside the box's side, so no brick reaches past it)
        // (An orchid grows against that side too, and a liana against a
        // face [`LIANA_WALL`] behind its point: the trunk each is set
        // against in a landscape, which no brick of theirs goes into.)
        let cut = match tree.kind {
            Kind::Bracket if !tree.extras => Some((stand.y + spread).floor()),
            Kind::Orchid => Some((stand.y + spread).floor()),
            Kind::Liana => Some((stand.y + LIANA_WALL).floor()),
            _ => None,
        };
        Model { kind: tree.kind, cut, parts: grown.parts, limbs: grown.limbs, forks: grown.forks, ground, lo, hi, origin, bucket, per_bucket: 1.0 / bucket, dims, coarse, start, items, clear, lattice, within: over.map(|over| {
            let solid = over.solid.clone();
            std::sync::Arc::new(move |p: DVec3| solid(p - stand)) as std::sync::Arc<dyn Fn(DVec3) -> f64 + Send + Sync>
        }) }
    }

    /// The box the tree fills.
    pub fn bounds(&self) -> (DVec3, DVec3) {
        (self.lo, self.hi)
    }

    /// The box round its flowers and fruit: every part that is not wood
    /// or leaf. `None` for a plant with none, a box ball or a palm. A
    /// plant in a pot is sized by these, and its leaves may hang over the
    /// rim (see `furniture::pots::grow`).
    pub(crate) fn flower_bounds(&self) -> Option<(DVec3, DVec3)> {
        let flowers = self.parts.iter().filter(|p| ![TRUNK, LIMB, LEAF, LEAF_DARK, LEAF_LIGHT].contains(&p.shade));
        flowers.map(|p| p.shape.bounds()).reduce(|(lo, hi), (a, b)| (lo.min(a), hi.max(b)))
    }

    /// How many parts the tree is the union of.
    pub fn parts(&self) -> usize {
        self.parts.len()
    }

    /// How many parts the bucket holding `p` lists, 0 outside the grid:
    /// what a sample there reads. For tuning the bucket's size
    /// (`where_the_time_goes` in core/examples/measure_core).
    pub fn listed_at(&self, p: DVec3) -> usize {
        let c = ((p - self.origin) / self.bucket).floor();
        if c.min_element() < 0.0 || c.x >= self.dims[0] as f64 || c.y >= self.dims[1] as f64 || c.z >= self.dims[2] as f64 {
            return 0;
        }
        let b = c.x as usize + self.dims[0] * (c.y as usize + self.dims[1] * c.z as usize);
        (self.start[b + 1] - self.start[b]) as usize
    }

    /// The buckets the parts are filed in, the buckets that list any, and
    /// how many listings there are in all (a part is listed in every
    /// bucket it comes near). For tuning, as [`Model::listed_at`].
    pub fn buckets(&self) -> (usize, usize, usize) {
        let occupied = (0..self.start.len() - 1).filter(|b| self.start[b + 1] > self.start[*b]).count();
        (self.start.len() - 1, occupied, self.items.len())
    }

    /// Negative inside the tree, positive outside; near its surface, no
    /// more than the distance to it in cells. Also the part `p` is deepest
    /// in or nearest to, if any is near.
    ///
    /// With `settle`, the first part found that `p` is well inside ends
    /// the search: the answer is then that part's depth and not the
    /// deepest, which is still no more than the distance, and it is all
    /// the fitter asks of a point inside. Half of a fit's samples are
    /// inside, most of them in several parts at once.
    pub(super) fn nearest(&self, p: DVec3, settle: bool) -> (f64, Option<usize>) {
        // (no rounding down: within the grid these are not negative, and
        // turning one into a whole number drops its fraction. Rounding
        // down is a call into the maths library on a processor not known
        // to have the instruction for it, and three calls a sample were a
        // third of a fit's time.)
        let c = (p - self.origin) * self.per_bucket;
        let under = self.ground - p.z;
        if c.min_element() < 0.0 || c.x >= self.dims[0] as f64 || c.y >= self.dims[1] as f64 || c.z >= self.dims[2] as f64 {
            // outside the grid, which reaches `NEAR` past every part
            let out = (self.origin - p).max(p - (self.origin + DVec3::new(self.dims[0] as f64, self.dims[1] as f64, self.dims[2] as f64) * self.bucket)).max_element();
            return ((out + NEAR).max(under), None);
        }
        let b = c.x as usize + self.dims[0] * (c.y as usize + self.dims[1] * c.z as usize);
        let (mut best, mut which) = (f64::INFINITY, None);
        for &n in &self.items[self.start[b] as usize..self.start[b + 1] as usize] {
            let d = self.parts[n as usize].shape.distance(p);
            if d < best {
                (best, which) = (d, Some(n as usize));
                if settle && d < -NEAR {
                    break;
                }
            }
        }
        if best > NEAR {
            // nothing listed is near: how clear the bucket is of everything else
            let wide = c.x as usize / COARSE + self.coarse[0] * (c.y as usize / COARSE + self.coarse[1] * (c.z as usize / COARSE));
            best = best.min(self.clear[wide] as f64);
        }
        // (cut off where the solid it is grown over ends, a little outside it; asked only near the plant, where it can change the answer)
        if let Some(within) = self.within.as_ref().filter(|_| best < NEAR) {
            best = best.max(within(p) - PROUD);
        }
        if let Some(y) = self.cut {
            best = best.max(p.y - y);
        }
        (best.max(under), which)
    }

    /// Negative inside the tree, positive outside; near its surface, no
    /// more than the distance to it in cells.
    pub fn eval(&self, p: DVec3) -> f64 {
        self.nearest(p, true).0
    }

    /// Which of the 64 samples of the cell whose low corner is `cell` are
    /// inside the tree: bit `s` for `fit_volume::sample(s)`, exactly as
    /// `fit_volume::cell_bits` finds them with [`Model::eval`], and three
    /// to four times as fast. Sampling the cells the surface passes
    /// through was 87% of a plant's time.
    ///
    /// The fitter asks of each sample only whether it is inside, so:
    /// - The parts that could hold a sample are found once for the cell,
    ///   not once a sample. A part whose value at the cell's middle is
    ///   over [`SAMPLE_REACH`] holds none of its samples, since a part's
    ///   value is never more than the distance to it (see [`Shape::distance`]);
    ///   one under minus that holds all of them. A cell is near some five
    ///   parts, and one or two of them pass.
    /// - A sample is inside as soon as one part holds it, where `nearest`
    ///   goes on to find the deepest, and the clear space round the tree
    ///   is not asked at all: it only lengthens a distance already over
    ///   [`NEAR`], so never makes a sample inside.
    ///
    /// The same answer as `eval`, sample by sample: a part holding a
    /// sample is filed in the sample's bucket (it is within [`NEAR`] of
    /// it), and is among the cell's parts here; a part this finds holding
    /// a sample holds it, so `eval`'s least value is under 0 too. What is
    /// cut away from the parts (the ground, `cut`, `within`) is asked of
    /// every sample a part holds, in `nearest`'s own terms. A cell with any
    /// sample outside the buckets' grid is asked sample by sample, as
    /// `eval` does. Checked bit for bit against `eval` on every kind
    /// (`a_trees_samples_are_found_exactly_as_eval_finds_them`), and by
    /// the pinned plantings.
    pub fn cell_bits(&self, cell: DVec3) -> u64 {
        use crate::fit_volume::{sample, K};
        const SAMPLES: usize = K * K * K;
        let (first, last) = (cell + sample(0), cell + sample(SAMPLES - 1));
        let low = (first - self.origin) * self.per_bucket;
        let high = (last - self.origin) * self.per_bucket;
        let one_by_one = || (0..SAMPLES).fold(0u64, |bits, s| bits | ((self.eval(cell + sample(s)) < 0.0) as u64) << s);
        let dims = DVec3::new(self.dims[0] as f64, self.dims[1] as f64, self.dims[2] as f64);
        if low.min_element() < 0.0 || high.cmpge(dims).any() {
            return one_by_one();
        }
        // Every sample below the ground is outside: a cell wholly under it
        // asks nothing more. (`nearest` takes the greater of this and the
        // rest, so a sample is inside only where it is under 0 too.)
        if self.ground - last.z >= 0.0 {
            return 0;
        }
        // the parts filed in the buckets the samples are in, each once,
        // that may hold one of them; and whether one holds every sample
        let middle = cell + 0.5;
        let (mut seen, mut near) = ([0u32; CELL_PARTS], [0u32; CELL_PARTS]);
        let (mut seen_n, mut near_n, mut every) = (0, 0, false);
        let (lo, hi) = (low.to_array().map(|v| v as usize), high.to_array().map(|v| v as usize));
        'buckets: for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    let b = x + self.dims[0] * (y + self.dims[1] * z);
                    for &n in &self.items[self.start[b] as usize..self.start[b + 1] as usize] {
                        if seen[..seen_n].contains(&n) {
                            continue;
                        }
                        if seen_n == CELL_PARTS {
                            return one_by_one();
                        }
                        seen[seen_n] = n;
                        seen_n += 1;
                        let shape = &self.parts[n as usize].shape;
                        let d = shape.distance(middle);
                        if d < -SAMPLE_REACH {
                            every = true;
                            break 'buckets;
                        }
                        if d <= SAMPLE_REACH {
                            near[near_n] = n;
                            near_n += 1;
                        }
                    }
                }
            }
        }
        if !every && near_n == 0 {
            return 0;
        }
        let near = &near[..near_n];
        (0..SAMPLES).fold(0u64, |bits, s| {
            let p = cell + sample(s);
            let held = every || near.iter().any(|&n| self.parts[n as usize].shape.distance(p) < 0.0);
            if !held {
                return bits;
            }
            // as `nearest` goes on from a value under 0 (`within` is asked there for any under `NEAR`)
            let mut v = -1.0f64;
            if let Some(within) = self.within.as_ref() {
                v = v.max(within(p) - PROUD);
            }
            if let Some(y) = self.cut {
                v = v.max(p.y - y);
            }
            bits | ((v.max(self.ground - p.z) < 0.0) as u64) << s
        })
    }

    /// The colour number of the tree at `p`: that of the part `p` is
    /// deepest in, with the light and shade a part has within itself.
    pub fn shade(&self, p: DVec3) -> u8 {
        let Some(n) = self.nearest(p, false).1 else { return TRUNK };
        let part = &self.parts[n];
        match (self.kind, part.shape, part.shade) {
            // The top of a pine's boughs: needles with open air a cell
            // and a half above them. A paler green in the natural sets
            // and white in the snowy ones, where it is the snow lying.
            (Kind::Pine, _, LEAF | LEAF_DARK | LEAF_LIGHT) if self.eval(p + DVec3::Z * 1.6) > 0.0 && self.eval(p + DVec3::Z * 2.6) > 0.0 => TOP,
            // Ivy's and a vine's leaves: lit where open sky is just over
            // them, dark under a patch's overhang and in its own patches
            // of shade, on a finer pattern than a crown's (a leaf of ivy
            // is a cell, a crown's clusters are three).
            (_, _, IVY) => {
                let patch = noise(&self.lattice, p / 3.0 + 7.5);
                if patch < -0.4 || (patch < 0.15 && self.eval(p - DVec3::Z * 1.6) > 0.0) {
                    IVY_DARK
                } else if patch > 0.2 && self.eval(p + DVec3::Z * 1.6) > 0.0 {
                    IVY_LIGHT
                } else {
                    IVY
                }
            }
            // Leaves are light where the sky is over them and dark on
            // the underside of a mass, with the boundaries uneven. By
            // the open air above and below, and not by where in its own
            // ball of leaves a brick is: that lit every ball like a
            // lamp, and a mass read as the balls it was made of.
            (_, Shape::Blob { leafy: true, .. }, _) => {
                let patch = noise(&self.lattice, p / 7.0 + 20.5);
                let open = |up: f64| self.eval(p + DVec3::Z * up) > 0.0;
                if open(2.5 + 2.0 * patch) && open(5.5) {
                    LEAF_LIGHT
                } else if open(-2.2 + patch) || patch < -0.55 {
                    LEAF_DARK
                } else {
                    LEAF
                }
            }
            // a birch's white bark is marked with black: bands and patches, more of them low down
            // a cherry's bark is banded across with pale lenticels: every third layer of its trunk, broken here and there
            (Kind::Cherry, Shape::Column { .. }, TRUNK) if (p.z.floor() as i64).rem_euclid(3) == 1 && noise(&self.lattice, DVec3::new(p.x * 0.6, p.y * 0.6, p.z * 0.3)) > -0.35 => STAR,
            (Kind::Birch, _, TRUNK | LIMB) if noise(&self.lattice, DVec3::new(p.x * 0.35, p.y * 0.35, p.z * 1.1)) > 0.42 => EXTRA,
            // the white flecks of an aloe's leaves, and the bands of a zebra haworthia in its colour set
            (Kind::Aloe, _, LEAF | LEAF_DARK | LEAF_LIGHT) if noise(&self.lattice, DVec3::new(p.x * 0.7, p.y * 0.7, p.z * 1.6)) > 0.55 => TOP,
            // the patterns on fungi: see `fungus::shade`
            (Kind::Bracket, shape, shade) => fungus::shade(self.kind, shape, shade, p),
            (_, _, shade) => shade,
        }
    }

    /// Give each brick of a fit of this tree its colour number, cutting
    /// apart any box that lies in parts of two colours.
    ///
    /// The fitter joins cubes into the largest boxes it can, knowing
    /// nothing of colour, so one box may run from a bough's bark out into
    /// its needles. Colouring such a box by its middle paints bark green or
    /// needles brown. Every cell of every box is asked its colour instead;
    /// a box of one colour is kept, and the cells of the others are joined
    /// up again colour by colour. Sloped bricks are one cell thick across
    /// their slope and take the colour at their middle.
    pub fn colour(&self, bricks: Vec<CellBrick>, max_ext: i32, most_cells: i64, threads: crate::par::Threads) -> (Vec<CellBrick>, Vec<u8>) {
        let (mut out, mut shades) = (Vec::with_capacity(bricks.len()), Vec::with_capacity(bricks.len()));
        // (a list for each of the eight colour numbers and ivy's four: a number over 7 not ivy's is put with 7, as it always was (a pine's decorations; their lamps are counted by it), and ivy's keep their own, which put with 7 painted a cut-up box of ivy the tree's seventh colour)
        let mut loose: [Vec<[i32; 3]>; 12] = Default::default();
        let middle = |c: [i32; 3], e: [i32; 3]| DVec3::new(c[0] as f64 + e[0] as f64 / 2.0, c[1] as f64 + e[1] as f64 / 2.0, c[2] as f64 + e[2] as f64 / 2.0);
        // The asking is shared out over threads: each brick's colours
        // depend on nothing but the brick. What is done with the answers
        // is done in the bricks' own order, so the result is the same
        // on any number of threads.
        let asked: Vec<Vec<u8>> = threads.map(bricks.len(), 2048, |i| {
            let b = &bricks[i];
            if b.mask != CUBE || b.ext == [1; 3] {
                return vec![self.shade(middle(b.min, b.ext))];
            }
            b.cells().map(|cell| self.shade(middle(cell, [1; 3]))).collect()
        });
        for (b, found) in bricks.into_iter().zip(asked) {
            if found.iter().all(|f| *f == found[0]) {
                shades.push(found[0]);
                out.push(b);
                continue;
            }
            // (each cell with what was found there, both in the order `cells` gives)
            for (cell, shade) in b.cells().zip(found) {
                loose[if (IVY_STEM..=IVY_LIGHT).contains(&shade) { shade } else { shade.min(7) } as usize].push(cell);
            }
        }
        for (shade, cells) in loose.iter().enumerate().filter(|(_, cells)| !cells.is_empty()) {
            for b in fit_volume::merged(cells, max_ext, most_cells) {
                out.push(b);
                shades.push(shade as u8);
            }
        }
        (out, shades)
    }
}

/// `v` turned by `angle` about the direction `axis` (Rodrigues' formula).
/// https://en.wikipedia.org/wiki/Rodrigues%27_rotation_formula
pub(super) fn turned(v: DVec3, axis: DVec3, angle: f64) -> DVec3 {
    v * angle.cos() + axis.cross(v) * angle.sin() + axis * axis.dot(v) * (1.0 - angle.cos())
}

/// A direction square to `d`.
pub(super) fn across(d: DVec3) -> DVec3 {
    let other = if d.z.abs() < 0.9 { DVec3::Z } else { DVec3::X };
    d.cross(other).normalize()
}
