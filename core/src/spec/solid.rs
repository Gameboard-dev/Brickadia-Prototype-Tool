//! A form's settings to the solid it is: [`Solid`], what is asked of it
//! ([`Probe`]), the curve through its points, its mirror, and the band
//! of a hedge or a strip laid along it (moved out of `spec.rs` by concern, 2026-11-20).

use super::*;

/// A form ready to fit: a flat outline pushed straight through the grid, or
/// a volume. Kept apart from the fitting so that the same form can be asked
/// afterwards where its surface is (see [`Probe`]).
pub enum Solid {
    /// `region` lies across `axis`, in the plane of the other two axes, and
    /// fills cells `w0..w0 + depth` along it.
    Flat {
        region: Region,
        axis: usize,
        min: [i32; 2],
        max: [i32; 2],
        w0: i32,
        depth: i32,
    },
    Volume {
        field: Field,
        min: [i32; 3],
        max: [i32; 3],
    },
    /// A sphere or ellipsoid, which has a fitter of its own (`fit_round`).
    /// `field` is the same solid as a distance function, for measuring the
    /// result and for the cell-by-cell fitter where that one does not apply.
    Round {
        round: Round,
        field: Field,
        min: [i32; 3],
        max: [i32; 3],
    },
    /// A round tube along a curve lying across `axis`, built as a stack of
    /// flat outlines: each of `layers` is an outline, the first cell it
    /// fills along the axis, and how many. `field` is the true round tube,
    /// which the result is measured against.
    Stack {
        layers: Vec<(Region, i32, i32)>,
        axis: usize,
        min: [i32; 2],
        max: [i32; 2],
        field: Field,
    },
    /// A profile spun about an upright axis, which has a fitter of its own
    /// (`fit_lathe`): `profile` is the solid's section in the half-plane of
    /// (distance from the axis, height), reaching `far` from the axis and
    /// from `low` to `high`. `field` is the same solid as a distance function.
    Lathe { profile: Region, axis: DVec2, far: f64, low: f64, high: f64, field: Field, min: [i32; 3], max: [i32; 3] },
    /// A pyramid, whose bricks follow from its size with no fitting (see
    /// `fit_pyramid`); `None` where it cannot be laid out that way. `field`
    /// is the same solid as a distance function.
    Pyramid { bricks: Option<Vec<CellBrick>>, field: Field, min: [i32; 3], max: [i32; 3] },
    /// A round tube along a curve lying across `axis`, built as a pipe: an
    /// octagon in section (see `fit_stack`). `top` is the band of its flat
    /// top and `full` the band of its whole width; it fills `layers` cells
    /// along the axis from `first`, the outer `chamfer` of them at each end
    /// sloping. `field` is the true round tube.
    Pipe {
        top: Region,
        full: Region,
        chamfer: i32,
        /// how many layers each chamfer takes
        rise: i32,
        axis: usize,
        first: i32,
        layers: i32,
        min: [i32; 2],
        max: [i32; 2],
        field: Field,
    },
    /// Furniture, which comes with its bricks and their colours and is
    /// its bricks exactly (see [`crate::furniture`]).
    Furniture(Box<crate::furniture::Model>),
    /// A maze, which is several outlines and colours at once and is built
    /// by its own code (see [`crate::maze::walls`]).
    Maze(Box<crate::maze::walls::Walls>),
    /// A mesh from a file, which is asked for its bricks by its own code
    /// (see [`crate::mesh::form`]).
    Mesh(Box<crate::mesh::Stood>),
    /// A patch of grass, which is laid out from the height of its ground
    /// and is its bricks exactly, as furniture is (see [`crate::grass`]).
    Grass(std::sync::Arc<crate::grass::Model>),
    /// A pillar, laid out part by part and measured afterwards against the
    /// union of its parts (see [`crate::pillar`]).
    Pillar(Box<crate::pillar::Model>),
}

/// The two axes a flat form's outline is drawn in, given the one it lies across.
pub fn plane_axes(axis: usize) -> (usize, usize) {
    [(1, 2), (0, 2), (0, 1)][axis.min(2)]
}

impl Solid {
    /// Negative inside the form, positive outside; near the surface, the
    /// distance to it in cells.
    pub fn distance(&self, p: DVec3) -> f64 {
        match self {
            Solid::Volume { field, .. }
            | Solid::Stack { field, .. }
            | Solid::Round { field, .. }
            | Solid::Pyramid { field, .. }
            | Solid::Lathe { field, .. }
            | Solid::Pipe { field, .. } => field.eval(p),
            Solid::Furniture(model) => model.distance(p),
            Solid::Maze(walls) => walls.distance(p),
            Solid::Mesh(stood) => stood.distance(p),
            Solid::Grass(lawn) => lawn.distance(p),
            Solid::Pillar(model) => model.distance(p),
            Solid::Flat {
                region,
                axis,
                w0,
                depth,
                ..
            } => {
                let (ua, va) = plane_axes(*axis);
                let w = p[*axis];
                region
                    .eval(DVec2::new(p[ua], p[va]))
                    .max(*w0 as f64 - w)
                    .max(w - (*w0 + *depth) as f64)
            }
        }
    }
}

/// The form a spec describes, to ask where it is: for checking a fit against
/// the form itself, independently of the fitter.
pub struct Probe {
    pub(super) solid: Solid,
    /// an arch's plinths, imposts and columns, beside its outline (see `legs::parts`)
    pub(super) legs: Option<legs::Parts>,
    pub(super) grain: f64,
    /// see [`mirrors`]
    pub(super) mirror: [Option<f64>; 3],
    /// see `Spec::turned`
    pub(super) turn: Turn,
    /// the most cells the form may be measured over: its [`Spec::most_cells`] (see `report::measure`)
    pub(crate) most_cells: i64,
}

impl Probe {
    /// The form as it was fitted at brick size `grain` (a `Built`'s `grain`).
    pub fn new(spec: &Spec, grain: i32) -> Result<Probe, String> {
        let coarse = coarse(spec, grain);
        let (solid, path) = solid(&coarse, Threads::available())?;
        let legs = match (&coarse.form, &solid) {
            (Form::Arch(_), Solid::Flat { axis, .. }) => legs::stance(&coarse, &path, *axis).map(|stance| legs::parts(&stance)),
            _ => None,
        };
        Ok(Probe { solid, legs, grain: grain.max(1) as f64, mirror: mirrors(&coarse), turn: Turn::of(&spec.snapped()), most_cells: spec.most_cells })
    }

    /// Signed distance from the form's surface at `p`, in cells: negative inside.
    pub fn distance(&self, p: DVec3) -> f64 {
        // asked about the form as it faces; answered about the form as fitted
        let p = if self.turn.is_none() { p } else { self.turn.back(p) };
        let mut q = p / self.grain;
        for (k, twice) in self.mirror.into_iter().enumerate() {
            if let Some(twice) = twice {
                q[k] = twice - q[k];
            }
        }
        let legs = self.legs.as_ref().map_or(f64::INFINITY, |legs| legs.distance(q));
        self.solid.distance(q).min(legs) * self.grain
    }

    /// For a flat form, the axis it lies across and the first cell and depth
    /// it fills along that axis.
    pub fn flat(&self) -> Option<(usize, i32, i32)> {
        match &self.solid {
            Solid::Flat {
                axis, w0, depth, ..
            } => {
                // mirrored along its own axis, the form fills the cells opposite
                let first = self.mirror[*axis].map_or(*w0, |twice| twice as i32 - *w0 - *depth);
                Some((*axis, first * self.grain as i32, *depth * self.grain as i32))
            }
            Solid::Volume { .. }
            | Solid::Stack { .. }
            | Solid::Round { .. }
            | Solid::Pyramid { .. }
            | Solid::Lathe { .. }
            | Solid::Furniture(_)
            | Solid::Grass(_)
            | Solid::Maze(_)
            | Solid::Mesh(_)
            | Solid::Pillar(_)
            | Solid::Pipe { .. } => None,
        }
    }

    /// A probe of a form at hand, for measuring bricks fitted to it at brick size 1.
    pub(super) fn of(solid: Solid) -> Probe {
        Probe { solid, legs: None, grain: 1.0, mirror: [None; 3], turn: Turn { orientation: UPRIGHT, about: [0; 3] }, most_cells: USUAL_MOST_CELLS }
    }
}

/// The form of an already snapped spec, and its curve for drawing.
///
/// (A sphere or a pyramid with points added to it was once warped here
/// and refitted cell by cell where the points reached, `Field::Warp` and
/// `patched`. Added points were removed from every form but a lawn's
/// ground, which is built by the plant code: they gave bad results on the
/// sphere and the rest.)
/// A form's solid alone, on one thread: for what needs only its outline,
/// such as how large a stained window's face is (`glass::settle`), without
/// building it.
pub(crate) fn solid_of(spec: &Spec) -> Result<Solid, BuildError> {
    solid(spec, Threads::ONE).map(|(solid, _)| solid)
}

/// An arched window's opening on columns, for its glazing to fill (see
/// `legs::Stance::opening`): the inner faces of its columns, and the ground
/// its sill stands on. `None` for any other form. `spec` is the form as
/// the lattice has it, as `glass::fit` is given it.
pub(crate) fn window_opening(spec: &Spec) -> Option<(f64, f64, f64)> {
    let (solid, path) = solid(spec, Threads::ONE).ok()?;
    let Solid::Flat { axis, .. } = solid else { return None };
    let opening = legs::stance(spec, &path, axis)?.opening(spec.fill)?;
    Some((opening.left, opening.right, opening.bottom))
}

/// How many whole cells an arched window's box (`Region::Both`, see
/// `fitters::planar`) reaches past a filled outline's, on each side and
/// above: the band's outer half, which lies outside the path the box is
/// measured from. Not below, where the band ends at its feet or on the
/// ground, so that what is counted from the box's bottom (a stripe's
/// origin) stays where it was. `glass::across` takes it off again, and the
/// stained picture is drawn on the box without it (`glass::forms::window`),
/// so that the face's size and its picture are what they were.
pub(crate) fn band_room(spec: &Spec) -> i32 {
    (spec.thick / 2.0).ceil().max(0.0) as i32
}

pub(super) fn solid(spec: &Spec, threads: Threads) -> Result<(Solid, Vec<DVec3>), BuildError> {
    // (how many points a form needs is one of its facts; each arm asks for them before anything else it does)
    let needs = spec.form.facts().points;
    let need = || if spec.points.len() < needs { Err(BuildError::NeedsPoints { needs, has: spec.points.len() }) } else { Ok(&spec.points[..]) };
    match spec.form {
        Form::Arc => {
            let p = need()?;
            let c = circle3(p[0], p[1], p[2]).ok_or("the three points are in a straight line")?;
            let path = c.path(0.0, if spec.closed { 2.0 * PI } else { c.a2 });
            curve(spec, path, spec.closed, Some(c.normal))
        }
        Form::Circle => {
            let centre = need()?[0];
            let c = Circle::axis_aligned(centre, spec.radius, spec.plane.min(2));
            // stretched within its own plane, a circle is an ellipse; its
            // stretch across the plane is the depth of a round tube (see `stacked`)
            let mut within = spec.stretch.max(DVec3::splat(0.05));
            within[spec.plane.min(2)] = 1.0;
            let path = c.path(0.0, 2.0 * PI).into_iter().map(|p| centre + (p - centre) * within).collect();
            curve(spec, path, true, Some(c.normal))
        }
        Form::Arch(kind) => {
            let p = need()?;
            // (A Conic's feet are its first and third points, and its control
            // the second, with its weight. Given its feet alone, it is the
            // parabola of its rise, as the Parabolic type was: see `arch`.)
            let (feet, control) = match kind {
                ArchType::Conic if p.len() >= 3 => ((p[0], p[2]), Some(Control { at: p[1], weight: spec.weights.get(1).copied().unwrap_or(1.0) })),
                _ => ((p[0], p[1]), None),
            };
            let rise = spec
                .rise
                .unwrap_or_else(|| kind.default_rise(feet.0.distance(feet.1) / 2.0));
            let (path, normal) = arch(feet.0, feet.1, kind, rise, DVec3::Z, control)?;
            curve(spec, path, false, Some(normal))
        }
        Form::Spline => curve(spec, catmull_rom(need()?, spec.closed)?, spec.closed, None),
        Form::Bezier => curve(spec, rational_bezier(need()?, &spec.weights)?, false, None),
        Form::Sphere => {
            let center = need()?[0];
            // (its round part and how far it is pulled apart: an ellipsoid, or vaulted; see `rotunda::Plan`)
            let plan = crate::rotunda::Plan::of_sphere(spec);
            let radii = plan.round;
            let (lo, hi) = spec
                .cut
                .map_or((f64::NEG_INFINITY, f64::INFINITY), |(lo, hi)| {
                    (center.z + lo, center.z + hi)
                });
            let field = Field::Ellipsoid {
                center,
                radii,
                shell: (!spec.fill).then_some(spec.thick),
                lo,
                hi,
                straight: plan.straight,
            };
            let (mut min, mut max) = (center - plan.reach(), center + plan.reach());
            min.z = min.z.max(lo);
            max.z = max.z.min(hi);
            let (solid, path) = volume(field.clone(), min, max, Vec::new(), spec.most_cells)?;
            let Solid::Volume { min, max, .. } = solid else {
                unreachable!()
            };
            let round = Round {
                center,
                radii,
                shell: (!spec.fill).then_some(spec.thick),
                lo,
                hi,
                max_ext: spec.max_ext,
                straight: plan.straight.to_array().map(|v| v as i32),
            };
            Ok((
                Solid::Round {
                    round,
                    field,
                    min,
                    max,
                },
                path,
            ))
        }
        Form::Pyramid => {
            let base = need()?[0];
            let half = [spec.radius * spec.stretch.x.max(0.05), spec.radius * spec.stretch.y.max(0.05)];
            // not filled, it is hollow: a tent with walls `thick` through, measured straight up
            let pyramid = Pyramid { base, half, height: spec.rise.unwrap_or(spec.radius), max_ext: spec.max_ext, reach: spec.reach, shell: (!spec.fill).then_some(spec.thick) };
            // measured against the pyramid as the lattice has it; off the
            // half-cell grid it has no such place and is fitted as it stands
            let (field, lo, hi) = match pyramid.snapped() {
                Some(at) => {
                    let floor = DVec3::new(base.x, base.y, at.floor as f64);
                    (Field::Pyramid { base: floor, half: at.half, top: at.top, height: at.height as f64 }, floor - DVec3::new(at.half[0], at.half[1], 0.0), floor + DVec3::new(at.half[0], at.half[1], at.height as f64))
                }
                None => (Field::Pyramid { base, half, top: [0.0; 2], height: pyramid.height.max(1.0) }, base - DVec3::new(half[0], half[1], 0.0), base + DVec3::new(half[0], half[1], pyramid.height.max(1.0))),
            };
            // less the pyramid of air inside it, where it is hollow and big enough to be
            let field = match pyramid.hollow() {
                Some(air) => {
                    // standing on the same floor, so the hollow is open underneath
                    let floor = DVec3::new(base.x, base.y, air.floor as f64);
                    Field::Without(Box::new(field), Box::new(Field::Pyramid { base: floor, half: air.half, top: air.top, height: air.height as f64 }))
                }
                None => field,
            };
            let (solid, path) = volume(field.clone(), lo, hi, Vec::new(), spec.most_cells)?;
            let Solid::Volume { min, max, .. } = solid else { unreachable!() };
            Ok((Solid::Pyramid { bricks: fit_pyramid(&pyramid), field, min, max }, path))
        }
        Form::Cube => cube::cube(spec, need()?[0]),
        // (its box is a cube's, so that its dots and sizes are a cube's too; it has no curve to draw)
        Form::Furniture => Ok((Solid::Furniture(Box::new(crate::furniture::Model::new(&spec.furniture, cube::sides(spec, need()?[0]), spec.max_ext)?)), Vec::new())),
        Form::Maze => {
            // (a rug is not wrapped along walls, and a hedge takes no pattern: see `maze::walls`)
            let walls = crate::maze::walls::Walls::new(&spec.maze, need()?[0], spec.radius, spec.thick, spec.rise, &spec.tree, spec.mosaic.is_some())?;
            let (lo, hi) = walls.bounds();
            check_size(&[(hi.x - lo.x) as i64, (hi.y - lo.y) as i64, (hi.z - lo.z) as i64], spec.most_cells)?;
            Ok((Solid::Maze(Box::new(walls)), Vec::new()))
        }
        Form::Pillar => {
            let foot = need()?[0];
            let lay = crate::pillar::Lay { max_ext: spec.max_ext, reach: spec.reach, threads, most_cells: spec.most_cells };
            Ok((Solid::Pillar(Box::new(crate::pillar::Model::new(&spec.pillar, foot, spec.radius, spec.rise, lay)?)), Vec::new()))
        }
        // (nothing is fitted to placed bricks, and they join nothing: see `try_build`)
        Form::Bricks => Err("placed bricks are not a solid to fit".into()),
        Form::Imported => Ok((Solid::Mesh(Box::new(crate::mesh::Stood::new(&spec.import, need()?[0], spec.radius, (!spec.fill).then_some(spec.thick), spec.most_cells)?)), Vec::new())),
        Form::Tree => {
            let foot = need()?[0];
            let (usual, _) = crate::tree::Tree::usual_size(spec.tree.kind);
            let (height, spread) = (spec.rise.unwrap_or(usual), spec.radius);
            // A plant in a pot is laid out by the furniture's code, as it
            // was when it was furniture, in the box on its point's floor:
            // `rise` tall, `radius` to each side front to back and
            // `stretch.x` times that side to side.
            if let Some(piece) = spec.tree.pot.furniture(spec.tree.kind, spec.tree.seed, spec.tube) {
                let side = |middle: f64, half: f64| {
                    let long = (2.0 * half).round().max(1.0);
                    let low = (middle - long / 2.0 - 0.5).ceil();
                    (low, low + long)
                };
                let floor = foot.z.floor();
                let sides = [side(foot.x, spread * spec.stretch.x.max(0.05)), side(foot.y, spread), (floor, floor + height.round().max(1.0))];
                return Ok((Solid::Furniture(Box::new(crate::furniture::Model::new(&piece, sides, spec.max_ext)?)), Vec::new()));
            }
            // Refused by its size before it is grown: a tree's parts are
            // as many as its size has room for. This is a guard against
            // a size no tree could be grown at, and is loose on purpose:
            // half the most a tree could reach each way. The room the
            // grown tree does take is checked when it is fitted. (At the
            // full reach each way, eight times the cells, an oak was
            // refused from about 150 tall, a size it builds at easily.)
            let (lay, path) = tree_lay(spec, foot)?;
            let reach = (spread + height / 2.0) as i64 + 8;
            let run = lay.run.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            // (a plant with no line takes no more room for one)
            let (long, wide) = if lay.run.is_empty() { (reach, reach) } else { ((run.1.x - run.0.x) as i64 / 2 + reach, (run.1.y - run.0.y) as i64 / 2 + reach) };
            check_size(&[long, wide, height as i64 + 8], spec.most_cells)?;
            let tree = std::sync::Arc::new(crate::tree::Model::laid(&spec.tree, foot, height, spread, &lay));
            let (lo, hi) = tree.bounds();
            volume(Field::Tree(tree), lo, hi, path, spec.most_cells)
        }
        // A lawn is laid out and not fitted (see `crate::grass`): it comes with its bricks, as furniture does.
        Form::Landscape => {
            let foot = need()?[0];
            let (height, spread) = (spec.rise.unwrap_or(crate::grass::USUAL_SIZE.0), spec.radius);
            let (lay, path) = tree_lay(spec, foot)?;
            lawn_room(&lay, height, spread, spec.most_cells)?;
            Ok((Solid::Grass(crate::grass::Model::new(&spec.grass, foot, height, spread, &lay, spec.max_ext, threads)), path))
        }
        Form::Revolve => {
            let p = need()?;
            let axis = p[0].truncate();
            let profile: Vec<DVec3> = p
                .iter()
                .map(|q| DVec3::new(q.truncate().distance(axis), q.z, 0.0))
                .collect();
            let path = catmull_rom(&profile, false)?;
            // (the spline through the profile's points can swing past the
            // axis between two points near it: held to the axis's own side)
            let path: Vec<DVec3> = path.into_iter().map(|q| DVec3::new(q.x.max(0.0), q.y, 0.0)).collect();
            let region = if spec.fill {
                // close the profile along the axis
                let mut poly: Vec<DVec2> = path.iter().map(|q| q.truncate()).collect();
                poly.push(DVec2::new(0.0, path[path.len() - 1].y));
                poly.push(DVec2::new(0.0, path[0].y));
                Region::Fill(Fill::new(poly))
            } else {
                Region::Stroke(Stroke::new(&path, spec.thick / 2.0, false, Some(0.0)))
            };
            let far = path.iter().fold(0.0, |m: f64, q| m.max(q.x)) + spec.thick / 2.0;
            let (z0, z1) = path
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.y), b.max(q.y)));
            let half = spec.thick / 2.0;
            let min = DVec3::new(axis.x - far, axis.y - far, z0 - half);
            let max = DVec3::new(axis.x + far, axis.y + far, z1 + half);
            // the curve drawn in the editor: the profile, back in space
            let shown = catmull_rom(p, false)?;
            let (solid, path) = volume(Field::Revolve { axis, region: region.clone() }, min, max, shown, spec.most_cells)?;
            let Solid::Volume { field, min, max } = solid else { unreachable!() };
            Ok((Solid::Lathe { profile: region, axis, far, low: z0 - half, high: z1 + half, field, min, max }, path))
        }
    }
}

/// Where a form is mirrored along `axis` (see `Spec::mirror`): the middle
/// of its points, to the nearest half cell, so that a mirror image of a
/// brick is on the lattice too.
pub(super) fn mirror_plane(spec: &Spec, axis: usize) -> Option<f64> {
    let lo = spec.points.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
    let hi = spec.points.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max);
    lo.is_finite().then(|| snap((lo + hi) / 2.0))
}

/// A curve made its own mirror image along `axis` about the plane at
/// `plane`: the part of it on the low side is kept, and followed by its
/// mirror image back the other way.
///
/// This is done to the curve and not to the bricks afterwards, as
/// [`symmetrise`] does for a form that is already symmetric: a brick that
/// lies across the middle of a lopsided form has no mirror image that
/// fits, and the two halves of the form would not meet. Mirrored first, the
/// form is fitted as any symmetric form is.
///
/// A curve that crosses the plane more than once (twice, if it is closed)
/// has no one low side to keep, and is returned as it is.
pub fn mirrored(path: &[DVec3], closed: bool, axis: usize, plane: f64) -> Vec<DVec3> {
    let n = path.len();
    if n < 2 {
        return path.to_vec();
    }
    let low = |p: DVec3| p[axis] <= plane + 1e-9;
    let image = |p: DVec3| {
        let mut q = p;
        q[axis] = 2.0 * plane - p[axis];
        q
    };
    // where the piece from `a` to `b` meets the plane
    let meets = |a: DVec3, b: DVec3| {
        let mut at = a + (b - a) * ((plane - a[axis]) / (b[axis] - a[axis]));
        at[axis] = plane;
        at
    };
    let pieces = if closed { n } else { n - 1 };
    // the pieces that go from one side to the other
    let crossings: Vec<usize> = (0..pieces).filter(|&i| low(path[i]) != low(path[(i + 1) % n])).collect();
    // the low side, from where it comes in to where it goes out
    let kept: Vec<DVec3> = match (closed, crossings.as_slice()) {
        (false, &[i]) if low(path[0]) => path[..=i].iter().copied().chain([meets(path[i], path[i + 1])]).collect(),
        // it ends on the low side: kept from the plane to its end, then turned round to start there
        (false, &[i]) => {
            let mut kept: Vec<DVec3> = [meets(path[i], path[i + 1])].into_iter().chain(path[i + 1..].iter().copied()).collect();
            kept.reverse();
            kept
        }
        (true, &[i, j]) => {
            // comes in over one crossing and goes out over the other
            let (into, out) = if low(path[(i + 1) % n]) { (i, j) } else { (j, i) };
            let mut kept = vec![meets(path[into], path[(into + 1) % n])];
            let mut at = (into + 1) % n;
            loop {
                kept.push(path[at]);
                if at == out {
                    break;
                }
                at = (at + 1) % n;
            }
            kept.push(meets(path[out], path[(out + 1) % n]));
            // from the plane, round the low side, back to the plane; the
            // image then comes back, less the two points on the plane
            let back: Vec<DVec3> = kept[1..kept.len() - 1].iter().rev().map(|p| image(*p)).collect();
            kept.extend(back);
            return kept;
        }
        _ => return path.to_vec(),
    };
    // out along the low side to the plane, and its image back from there
    let back: Vec<DVec3> = kept[..kept.len() - 1].iter().rev().map(|p| image(*p)).collect();
    kept.into_iter().chain(back).collect()
}

/// A curve as a flat band, a filled outline or a tube.
pub(super) fn curve(
    spec: &Spec,
    path: Vec<DVec3>,
    closed: bool,
    normal: Option<DVec3>,
) -> Result<(Solid, Vec<DVec3>), BuildError> {
    if path.len() < 2 {
        return Err("the curve has no length".into());
    }
    // Made its own mirror image, along each axis asked for. A curve that
    // lies flat stays flat: `mirrored` changes only the coordinate along the
    // mirror's axis, and a curve lying flat across that same axis never
    // crosses the mirror, and is returned as it is.
    //
    // (A curve pulled out of its plane by an added point was once raised
    // here into columns between two sloped surfaces, `raised` and
    // `lifted_tube`. Added points were removed from every form but a
    // lawn's ground, because they gave bad results on the sphere and the
    // rest, and a curve that does not lie in one plane has never come this
    // way without them: it is fitted cell by cell as a tube or a band,
    // below.)
    let mut path = path;
    for axis in (0..3).filter(|a| spec.mirror[*a]) {
        if let Some(plane) = mirror_plane(spec, axis) {
            path = mirrored(&path, closed, axis, plane);
        }
    }
    if spec.hedged() {
        return hedge_over(spec, path, closed, normal);
    }
    // (a tube arch on legs: its tube run on down to the ground, see `legs::tube_legs`)
    if matches!(spec.form, Form::Arch(_)) && !closed {
        legs::tube_legs(spec, &mut path);
    }
    // the axis the curve lies flat across, if any: every point shares that coordinate
    let flat = (0..3).rev().find(|&a| {
        path.iter().all(|p| (p[a] - path[0][a]).abs() < 1e-6)
            && normal.is_none_or(|n| n[a].abs() > 1.0 - 1e-9)
    });
    let half = spec.thick / 2.0;
    if let Some(axis) = flat {
        return if spec.tube {
            stacked(spec, path, closed, axis)
        } else {
            planar(spec, path, closed, axis)
        };
    }
    if spec.fill {
        return Err(
            "only a curve lying flat along the grid can be filled; this one is tilted".into(),
        );
    }
    let reach = if spec.tube {
        half
    } else {
        half.max(spec.depth as f64 / 2.0)
    };
    let lo = path.iter().fold(DVec3::MAX, |a, p| a.min(*p)) - reach;
    let hi = path.iter().fold(DVec3::MIN, |a, p| a.max(*p)) + reach;
    let mut field = match normal {
        Some(normal) if !spec.tube => Field::Band {
            stroke: Stroke::new(&path, half, closed, Some(0.5)),
            origin: path[0],
            normal,
            half_depth: spec.depth as f64 / 2.0,
        },
        // a curve that does not lie in one plane has no flat band; a tube needs no plane
        _ => Field::Tube(Stroke::new(&path, half, closed, Some(0.5))),
    };
    // An arch askew to the grid stands on plain piers alone: each a box
    // the band's width and depth, turned to the arch, pushed up from the
    // ground to its foot (architecture.md §2.3, step 3). It is fitted cell
    // by cell, so a plinth, an impost or a column would be steps; and it
    // takes no pattern now, so the piers change nothing there.
    let mut lo = lo;
    if let (Some(legs), Some(normal), false, false) = (legs::asked(spec), normal, closed, spec.tube) {
        let ground = legs.ground.round();
        let along = (path[path.len() - 1] - path[0]).truncate().normalize_or_zero();
        let across = normal.truncate().normalize_or_zero();
        for foot in [path[0], path[path.len() - 1]].into_iter().filter(|f| f.z - 0.5 >= ground + 1.0 && along != DVec2::ZERO) {
            let at = foot.truncate();
            let (a, b) = (along * half, across * spec.depth as f64 / 2.0);
            let fill = Fill::new(vec![at - a - b, at + a - b, at + a + b, at - a + b]);
            field = Field::Either(Box::new(field), Box::new(Field::Plate { fill, axis: 2, lo: ground, hi: foot.z }));
            lo.z = lo.z.min(ground);
        }
    }
    volume(field, lo, hi, path, spec.most_cells)
}

/// How thick and how deep a form built as hedge is: what it was asked to
/// be, and no less either way than a hedge can be (see
/// [`crate::maze::LEAST_HEDGE`]). A maze's hedges are thickened the same
/// way.
pub fn hedge_size(spec: &Spec) -> (f64, f64) {
    (spec.thick.max(crate::maze::LEAST_HEDGE), (spec.depth as f64).max(crate::maze::LEAST_HEDGE))
}

/// A curve's band or tube built as clipped hedge: the solid the plain form
/// would be, with hedge grown over it (see [`crate::tree::over`]).
///
/// The solid is the band the cell-by-cell fitter is given for a curve
/// that lies askew, whichever way this one lies, because the hedge needs a
/// distance and not an outline. The opening of an arch is therefore the
/// plain arch's: the hedge is cut off a cell outside the band at the most.
/// Filling the opening (`fill`) is not done: a filled arch of hedge is a
/// wall, which the Plant form's hedge is.
///
/// More hedge than may be built is refused in the words a maze's is, and
/// [`build_upright`] then builds it at a larger brick size.
pub(super) fn hedge_over(spec: &Spec, path: Vec<DVec3>, closed: bool, normal: Option<DVec3>) -> Result<(Solid, Vec<DVec3>), BuildError> {
    let (thick, deep) = hedge_size(spec);
    // (on legs, the band run on down from each foot to the ground, and the hedge grown over it all: a plain pier of hedge; a plinth or a column is not offered with hedge, architecture.md §2.3)
    let mut path = path;
    if let (Some(legs), false) = (legs::asked(spec), closed) {
        let ground = legs.ground.round() + 0.5;
        let n = path.len() - 1;
        if path[n].z - 0.5 >= ground + 0.5 {
            path.push(DVec3::new(path[n].x, path[n].y, ground));
        }
        if path[0].z - 0.5 >= ground + 0.5 {
            path.insert(0, DVec3::new(path[0].x, path[0].y, ground));
        }
    }
    let half = thick / 2.0;
    let long: f64 = path.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
    let most = crate::maze::walls::MOST_HEDGE;
    if long * thick * deep > most {
        return Err(BuildError::TooMuchHedge { maze: false, long, thick, deep, most });
    }
    let (field, reach, least) = match normal {
        Some(normal) if !spec.tube => (Field::Band { stroke: Stroke::new(&path, half, closed, Some(0.5)), origin: path[0], normal, half_depth: deep / 2.0 }, half.max(deep / 2.0), half.min(deep / 2.0)),
        // (a curve that has left its plane has no flat band, as in `curve`)
        _ => (Field::Tube(Stroke::new(&path, half, closed, Some(0.5))), half, half),
    };
    let lo = path.iter().fold(DVec3::MAX, |a, p| a.min(*p)) - reach;
    let hi = path.iter().fold(DVec3::MIN, |a, p| a.max(*p)) + reach;
    // it stands on the floor of its lowest point, as a plant stands on the floor of its foot
    let low = path.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    let foot = DVec3::new(0.0, 0.0, low);
    let stand = DVec3::new(0.0, 0.0, low.floor());
    let over = crate::tree::Over { solid: std::sync::Arc::new(move |p: DVec3| field.eval(p + stand)), lo: lo - stand, hi: hi - stand, half: least };
    let hedge = std::sync::Arc::new(crate::tree::Model::over(&spec.tree, foot, &over));
    let (grown_lo, grown_hi) = hedge.bounds();
    volume(Field::Tree(hedge), grown_lo, grown_hi, path, spec.most_cells)
}

/// Whether a flat band along `path` has to be moved half a cell to land on
/// the lattice (see `planar`). A filled outline is never moved.
pub(super) fn band_off(spec: &Spec, path: &[DVec3], closed: bool, axis: usize) -> bool {
    !spec.fill && off_lattice(path, closed, plane_axes(axis).0, (spec.thick.round() as i32).max(1))
}

/// Where a band along `path` is laid in its plane, and how far it then runs
/// on past each end of an open path (see `planar`, which explains both).
/// Returns the path with its two coordinates in the plane moved, and the
/// one across the plane as it was.
///
/// A band that is `off` the lattice is moved half a cell towards the origin
/// along both axes of the plane. An arch is moved apart instead along the
/// line through its feet, each foot half a cell outward and the curve
/// between stretched to match, and towards the origin only along the other
/// axis. Moved all one way, an arch with its feet at cell centres, an odd
/// number of cells apart, had its middle moved off the lattice line it was
/// on and onto the middle of a column of cells. Ramps rising from both sides
/// cannot meet in one cell, so that column was built as one tall cube: a
/// hole at the crown, a brick hanging below the arch, and the arch one cell
/// further out on one side than the other (seen in a picture, 2026-11-17).
/// Moved apart, both feet still land on the lattice, since each moves half a
/// cell, and the arch keeps its own middle.
pub(super) fn lay_band(spec: &Spec, path: &[DVec3], closed: bool, off: bool, axis: usize) -> (Vec<DVec3>, f64) {
    if !off {
        return (path.to_vec(), 0.5);
    }
    let (ua, va) = plane_axes(axis);
    let mut moved: Vec<DVec3> = path.to_vec();
    for p in &mut moved {
        (p[ua], p[va]) = (p[ua] - 0.5, p[va] - 0.5);
    }
    // an arch with its feet level along one axis of the plane is moved apart along it
    if let (Form::Arch(_), false, Some(first), Some(last)) = (spec.form, closed, path.first(), path.last()) {
        let along = [(ua, va), (va, ua)].into_iter().find(|&(k, other)| (last[other] - first[other]).abs() < 1e-6 && (last[k] - first[k]).abs() > 0.5);
        if let Some((k, _)) = along {
            let middle = (first[k] + last[k]) / 2.0;
            let half = (last[k] - first[k]).abs() / 2.0;
            let stretch = (half + 0.5) / half;
            for (m, p) in moved.iter_mut().zip(path) {
                m[k] = middle + (p[k] - middle) * stretch;
            }
        }
    }
    (moved, 0.0)
}

/// Whether a band `width` cells wide along `path` would have its edges half
/// way between lattice lines, where no brick can end.
///
/// Judged where the path sets out: an arch's foot. A closed path has no such
/// place, so it is judged at its furthest reach along the axis, which for a
/// ring is where its edge runs straight. Left half a cell off there, a
/// ring's outline fits that straight run as a row of unit triangles, each
/// half a cell, which is right by area and looks like the teeth of a saw.
pub(super) fn off_lattice(path: &[DVec3], closed: bool, axis: usize, width: i32) -> bool {
    let at = if closed { path.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max) } else { path[0][axis] };
    let edge = at + width as f64 / 2.0;
    (edge - edge.round()).abs() > 0.25
}
