//! An arch's legs: a pier, or a column, under each foot, down to the
//! ground (docs/plan/architecture.md, Part 2).
//!
//! The user settled the rules on 2026-11-18: the legs always reach the
//! floor, with no setting for their length; an impost, a small ledge where
//! the arch springs, is a tick; a plinth under each leg has a height; and
//! an arch that is uneven, tilted off level, has none.
//!
//! A plain pier is part of the arch's own flat outline: the band run on
//! straight down from each foot to the ground, `thick` wide, as one stroke
//! with a piece more at each end (`spec::planar`). The arch's pattern then
//! runs from the pier into the arch with no seam, a glazed arch's purlins
//! run on down the piers as the walls' rails with a sill at the ground,
//! and its ribs become the walls' posts (docs/plan/glass.md, An arch). A
//! plinth, an impost and a column are not in that outline, since each is
//! wider than the band; they are laid beside it, each in cells the outline
//! does not hold, by [`attach`].
//!
//! Where the curve leaves its foot at a slant (a triangular or a conic
//! arch), the band's end is cut square to the curve, which leaves a notch
//! on the outer side above the pier. A rectangle the band's width runs up
//! from the pier to where the band's outer edge crosses the pier's outer
//! side, and fills it. On a column the band is cut level at the springing
//! instead, with the same rectangle above it, so that the column's
//! capital meets a flat underside: the one-cell impost block of the plan
//! is that rectangle.

use super::{lay_band, band_off, plane_axes, Built, Form, Spec};
use crate::pillar::{Lay, Model, Order};
use crate::sdf::{Fill, Stroke};
use crate::shapes::CellBrick;
use glam::{DVec2, DVec3};

/// An arch's legs, kept in `Spec::legs`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Legs {
    /// The height the legs stand on, in the form's own cells: where the
    /// floor the editor draws is (see the editor's `floor`). Whoever places
    /// the arch keeps it there; the core takes it as it is.
    pub ground: f64,
    /// A small ledge where the arch springs from each leg.
    pub impost: bool,
    /// How tall the plinth under each leg is, in cells; 0 for none.
    pub plinth: i32,
    /// `None` for a plain pier, part of the arch's outline; or a column of
    /// that order (see [`crate::pillar`]).
    pub column: Option<Order>,
}

impl Default for Legs {
    fn default() -> Self {
        Legs { ground: 0.0, impost: false, plinth: 0, column: None }
    }
}

/// The tallest plinth.
pub const MOST_PLINTH: i32 = 200;

impl Legs {
    pub fn clamped(self) -> Legs {
        Legs { plinth: self.plinth.clamp(0, MOST_PLINTH), ground: if self.ground.is_finite() { self.ground.clamp(-super::MAX_SPAN, super::MAX_SPAN) } else { 0.0 }, ..self }
    }
}

/// An arch's two feet, as its points give them: a Conic arch's first and
/// third, any other's first and second.
fn feet(spec: &Spec) -> Option<(DVec3, DVec3)> {
    let p = &spec.points;
    match spec.form {
        Form::Arch(crate::curves::ArchType::Conic) if p.len() >= 3 => Some((p[0], p[2])),
        Form::Arch(_) if p.len() >= 2 => Some((p[0], p[1])),
        _ => None,
    }
}

/// Why an arch may not stand on legs, for the panel to say; `None` where
/// it may. The user's rule (2026-11-18) is that an uneven arch, tilted off
/// level, has none: one whose feet are at different heights rises square
/// to the line through them and leans, and one on a grid tilted off level
/// would have legs leaning with it, ending at the world's floor in a slope
/// that bricks on that grid can only make as steps (architecture.md §2.3).
/// A turn that takes the arch's up elsewhere is the same.
///
/// An arch built as a round tube stands on legs that are the tube carried
/// straight down to the floor (the user, 2026-11-20: "It can still apply,
/// with straight round tubes to the ground"): see [`tube_legs`].
pub fn refused(spec: &Spec) -> Option<&'static str> {
    let Some((a, b)) = feet(spec) else { return Some("Only an arch on its two feet stands on legs.") };
    if (a.z - b.z).abs() > 0.25 {
        return Some("Its feet are at different heights, so it leans: level them for legs.");
    }
    let level_grid = spec.grid[0].abs() < 1e-9 && spec.grid[1].abs() < 1e-9;
    let turn = crate::shapes::ORIENT[(spec.turned % 24) as usize];
    if !level_grid || turn.perm[2] != 2 || turn.neg & 4 != 0 || spec.flip[2] {
        return Some("Its grid is tilted off level, so legs would lean.");
    }
    None
}

/// Why a tube arch's legs have no plinth, impost or column, for the panel
/// to say in their place; `None` for an arch that is no tube.
///
/// Hidden and not offered, because each is laid as the flat band's: a
/// plinth and an impost are boxes a sixth and a quarter of the band's
/// thickness proud of it, and a column as thick as the band is thin. Round
/// a pipe the boxes would be square collars on a round stem, and a column
/// would stand where the tube itself is the column. A ring at the
/// springing and a round base would be parts of their own, which no one
/// has asked for; a tube's legs are tubes.
pub fn tube_parts(spec: &Spec) -> Option<&'static str> {
    spec.tube.then_some("A tube's legs are tubes, carried straight down to the floor: no plinth, impost or column.")
}

/// A tube arch's centre line run on straight down from each foot that
/// stands above the ground to the ground (see [`refused`]): the leg is the
/// same round tube, along the same line, so it is joined to the curve with
/// no seam, the tube's own section sweeping round the corner where the
/// curve does not come down upright. Ending half a cell over the ground,
/// as the tube is run on half a cell past its ends, so that it stands on
/// the ground. `path` is unchanged for an arch with no legs.
pub(super) fn tube_legs(spec: &Spec, path: &mut Vec<DVec3>) {
    let Some(legs) = asked(spec).filter(|_| spec.tube && path.len() >= 2) else { return };
    let ground = legs.ground.round();
    let down = |foot: DVec3| (foot.z - 0.5 >= ground + 1.0).then(|| DVec3::new(foot.x, foot.y, ground + 0.5));
    let n = path.len() - 1;
    if let Some(end) = down(path[n]) {
        path.push(end);
    }
    if let Some(end) = down(path[0]) {
        path.insert(0, end);
    }
}

/// The thinnest an arch may be, through its thickness or its depth, to
/// stand on columns: under it a column would be a post, which the plain
/// pier already is.
pub const LEAST_COLUMN: f64 = 6.0;

/// Whether an arch may stand on columns, and not only plain piers: an
/// arch built as a band, or a filled arch glazed as a window (the user,
/// 2026-11-20: "make it so windows supports pillars, even when filled, but
/// filled alone does not"). A filled arch of brick is a wall, standing on
/// its own band carried down to the floor; a window is an opening framed
/// by the band, which columns can carry as they carry an arcade's arch.
/// A hedge stands on hedge.
pub fn takes_columns(spec: &Spec) -> bool {
    !spec.hedged() && (!spec.fill || crate::glass::arched_window(spec))
}

/// Why an arch on legs offers no columns, for the panel to say where the
/// Column list would be; `None` where it does (see [`takes_columns`]).
pub fn no_columns(spec: &Spec) -> Option<&'static str> {
    if let Some(why) = tube_parts(spec) {
        Some(why)
    } else if spec.hedged() {
        Some("A hedge arch stands on hedge, not on columns.")
    } else if !takes_columns(spec) {
        Some("A filled arch stands on its band carried down to the floor, not on columns: untick Fill for columns, or give it Glass to make it a window, which stands on columns.")
    } else {
        None
    }
}

/// An arch's column made the order it is built as, and why, where the
/// arch is too thin for the order asked (see `pillar::settle`): a simpler
/// order, or none, a plain pier, under [`LEAST_COLUMN`]; and none, a plain
/// pier, on an arch that takes no columns (see [`takes_columns`]): the
/// column a window stood on is cleared when the window's glass is taken
/// off or it is made hedge, so that what the Column list and MCP say is
/// what is built. Cleared and not kept for when the glass comes back,
/// since kept it would be a column said and a pier built. `None` where the
/// column is built as asked, or there is none.
pub fn settle(spec: &mut Spec) -> Option<String> {
    let legs = asked(spec)?;
    // (a tube's legs have none of the band's parts: said, and set to what is built)
    if let Some(why) = tube_parts(spec).filter(|_| legs.column.is_some() || legs.impost || legs.plinth > 0) {
        spec.legs = Some(Legs { column: None, impost: false, plinth: 0, ..legs });
        return Some(format!("{why} They are set to none."));
    }
    let order = legs.column?;
    if let Some(why) = no_columns(spec) {
        spec.legs = Some(Legs { column: None, ..legs });
        return Some(format!("{why} The {} column is set to none.", crate::pillar::named(order)));
    }
    let d = spec.thick.min(spec.depth as f64);
    let size = format!("{} by {}", spec.thick, spec.depth);
    let (built, note) = if d < LEAST_COLUMN {
        (None, format!("A column needs the arch {LEAST_COLUMN} thick and deep; it is {size}, so it stands on plain piers."))
    } else {
        let built = crate::pillar::built_as(order, d);
        if built == order {
            return None;
        }
        (Some(built), format!("A {} column needs the arch {} thick and deep; it is {size}, so the column is {}.", crate::pillar::named(order), crate::pillar::least(order), crate::pillar::named(built)))
    };
    spec.legs = Some(Legs { column: built, ..legs });
    Some(note)
}

/// The legs an arch is built with: its own, where it has them and may
/// stand on them (see [`refused`]).
pub(super) fn asked(spec: &Spec) -> Option<Legs> {
    spec.legs.filter(|_| refused(spec).is_none()).map(Legs::clamped)
}

/// One foot of a flat arch as its band lies in its plane: across, from
/// `u - half` to `u + half`; the height its band springs from (`spring`);
/// where its band's outer edge crosses the leg's outer side (`cross`, no
/// lower than `spring`); and whether a leg stands under it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Foot {
    pub u: f64,
    pub spring: f64,
    pub cross: f64,
    pub standing: bool,
}

/// How a flat arch stands on its legs: the plane it lies in, its feet,
/// and where its legs and their parts are, all in whole cells where they
/// are on the lattice.
#[derive(Clone, Debug)]
pub(super) struct Stance {
    pub axis: usize,
    pub half: f64,
    pub w0: i32,
    pub depth: i32,
    pub ground: f64,
    /// how tall each plinth is built: as asked, less what the shorter leg has no room for
    pub plinth: i32,
    /// the impost's height (0 for none) and how far it stands out from the leg
    pub impost: (i32, i32),
    pub feet: [Foot; 2],
    /// the column's order and diameter, where there is one
    pub column: Option<(Order, f64)>,
    /// the most cells a block of a leg may be merged in ([`Spec::most_cells`])
    pub most_cells: i64,
}

impl Stance {
    /// How far a plinth stands out from its leg on every side: a sixth of
    /// the arch's thickness, and a cell at the least (architecture.md §2.3).
    fn margin(&self) -> i32 {
        ((2.0 * self.half) / 6.0).round().max(1.0) as i32
    }

    /// Where the band, run down as a plain pier, ends: the plinth's top.
    pub fn floor(&self) -> f64 {
        self.ground + self.plinth as f64
    }

    /// The point a plain pier's stroke runs down to from a foot at `u`,
    /// before the stroke runs it on by `extend`.
    pub fn leg_end(&self, u: f64, extend: f64) -> DVec3 {
        DVec3::new(u, self.floor() + extend, 0.0)
    }

    /// The opening of an arched window on columns, in its plane: from the
    /// inner face of the left column to that of the right (`left`, `right`),
    /// and from the ground, where its sill is, up; and the outline of that
    /// opening below the head, `poly`, up the left column's side and down
    /// the right's, stepped in round each plinth and impost, which stand
    /// out from the leg past the column's face. `None` where the arch is no
    /// window on columns.
    ///
    /// Between the columns' inner faces, and not the band's ends, so that
    /// the posts and rails, or the picture, fill the space the columns
    /// leave: a column as thick as the band is thin, on a band thicker than
    /// it is deep, stands in from the band's inner side.
    pub fn opening(&self, fill: bool) -> Option<Opening> {
        let (order, d) = self.column.filter(|_| fill && self.feet.iter().all(|f| f.standing))?;
        let ground = self.ground;
        let m = self.margin() as f64;
        let (tall, out) = (self.impost.0 as f64, self.impost.1 as f64);
        let middle = (self.feet[0].u + self.feet[1].u) / 2.0;
        // each side's outline below the head, from the ground up, as (across, up), the across measured inward from the column's axis
        let side = |foot: &Foot| {
            let inward = if foot.u < middle { 1.0 } else { -1.0 };
            let face = |u: f64| if inward > 0.0 { u.ceil() } else { u.floor() };
            // (the column's widest, its base or its capital, which may stand out past its diameter)
            let (ua, _) = plane_axes(self.axis);
            let top = foot.spring.round();
            let model = Model::column_form(order, false, d, column_axis(self, foot), (ground as i32) + self.plinth, top as i32 - self.impost.0);
            let widest = model.map_or(column_u(self, foot) + inward * d / 2.0, |m| if inward > 0.0 { m.extent().1[ua] } else { m.extent().0[ua] });
            let column = face(widest);
            // (the plinth and the impost, where they stand further in than the column)
            let further = |u: f64| if inward > 0.0 { u.max(column) } else { u.min(column) };
            let band = (foot.u + inward * self.half).round();
            let plinth = further(band + inward * m);
            let impost = further(band + inward * out);
            // (Each side a hair inside the column, plinth or impost it runs
            // along. The window's outline is swollen a little, so that a
            // cell half in it is kept (see `glass::window`); along the
            // whole cells of a leg's parts it would take a sliver of each.)
            let (inside, x, up) = (0.25, |u: f64| u + inward * 0.25, ground + self.plinth as f64);
            let mut at = Vec::new();
            if self.plinth > 0 {
                at.push(DVec2::new(x(plinth), ground));
                at.push(DVec2::new(x(plinth), up + inside));
            } else {
                at.push(DVec2::new(x(column), ground));
            }
            at.push(DVec2::new(x(column), up + if self.plinth > 0 { inside } else { 0.0 }));
            if tall > 0.0 {
                at.push(DVec2::new(x(column), top - tall - inside));
                at.push(DVec2::new(x(impost), top - tall - inside));
                at.push(DVec2::new(x(impost), top));
            } else {
                at.push(DVec2::new(x(column), top));
            }
            (column, at)
        };
        let (left, mut up) = side(&self.feet[0]);
        let (right, down) = side(&self.feet[1]);
        let (left, right) = if left < right { (left, right) } else { (right, left) };
        up.dedup();
        let mut down = down;
        down.dedup();
        down.reverse();
        Some(Opening { left, right, bottom: ground, up, down })
    }

    /// The rectangles that square the band's end above each standing
    /// foot, in the plane: from the pier's top (the plinth's, for a plain
    /// pier; the springing, for a column) up to `cross`.
    pub fn squares(&self) -> Vec<Fill> {
        self.feet
            .iter()
            .filter(|f| f.standing && f.cross > f.spring + 1e-6)
            .map(|f| {
                let low = if self.column.is_some() { f.spring } else { self.floor() };
                let (a, b) = (f.u - self.half, f.u + self.half);
                Fill::new(vec![DVec2::new(a, low), DVec2::new(b, low), DVec2::new(b, f.cross), DVec2::new(a, f.cross)])
            })
            .collect()
    }
}

/// How a flat arch lying across `axis` stands on its legs, from its curve
/// `path` (its feet first and last): `None` where it has none, or neither
/// foot is above the ground. The band is laid as `spec::planar` lays it
/// (`lay_band`), so that the legs are where its ends are.
pub(super) fn stance(spec: &Spec, path: &[DVec3], axis: usize) -> Option<Stance> {
    let legs = asked(spec)?;
    if axis == 2 || path.len() < 2 {
        return None;
    }
    let (ua, va) = plane_axes(axis);
    let (moved, extend) = lay_band(spec, path, false, band_off(spec, path, false, axis), axis);
    let flat: Vec<DVec3> = moved.iter().map(|p| DVec3::new(p[ua], p[va], 0.0)).collect();
    let half = spec.thick / 2.0;
    let ground = legs.ground.round();
    let band = Stroke::new(&flat, half, false, Some(extend));
    let n = flat.len() - 1;
    // the middle, which the outer side of each foot faces away from
    let middle = (flat[0].x + flat[n].x) / 2.0;
    let foot = |at: DVec3| {
        let spring = at.y - extend;
        let out = if at.x < middle { -1.0 } else { 1.0 };
        // (up the leg's outer side, a hair inside it, to where the band begins)
        let side = at.x + out * (half - 1e-3);
        let cross = (0..=((4.0 * half + 8.0) * 20.0) as i32).map(|k| spring + k as f64 / 20.0).find(|v| band.eval(DVec3::new(side, *v, 0.0)) <= 0.0).unwrap_or(spring);
        Foot { u: at.x, spring, cross, standing: spring >= ground + 1.0 }
    };
    let feet = [foot(flat[0]), foot(flat[n])];
    if !feet.iter().any(|f| f.standing) {
        return None;
    }
    // the plinth no taller than leaves a cell of leg under the lower foot
    let lowest = feet.iter().filter(|f| f.standing).map(|f| f.spring).fold(f64::INFINITY, f64::min);
    let room = (lowest - ground - 1.0).floor() as i32;
    let plinth = legs.plinth.min(room).max(0);
    let impost = if legs.impost { (((2.0 * half) / 4.0).round().max(1.0) as i32, ((2.0 * half) / 8.0).round().max(1.0) as i32) } else { (0, 0) };
    // A column as thick as the band is thin each way; one under 6 across
    // would be a post (see `pillar::built_as`), which the plain pier is
    // already, so the pier is built in its place. A filled arch of brick is
    // a wall, and stands on piers; a window stands on columns where both
    // its feet do, its opening between them (see `Stance::opening`).
    let d = (2.0 * half).min(spec.depth as f64);
    let tallest = feet.iter().filter(|f| f.standing).map(|f| f.spring - impost.0 as f64 - ground - plinth as f64).fold(f64::INFINITY, f64::min);
    let both = feet.iter().all(|f| f.standing);
    let column = legs.column.filter(|_| d >= LEAST_COLUMN && takes_columns(spec) && (!spec.fill || both) && tallest >= 3.0).map(|order| (order, d));
    let w0 = path[0][axis].floor() as i32 - (spec.depth - 1) / 2;
    Some(Stance { axis, half, w0, depth: spec.depth, ground, plinth, impost, feet, column, most_cells: spec.most_cells })
}

/// An arched window's opening on columns (see [`Stance::opening`]).
#[derive(Clone, Debug)]
pub(crate) struct Opening {
    /// the inner faces of the columns, across the arch's plane
    pub left: f64,
    pub right: f64,
    /// the ground, where the sill is
    pub bottom: f64,
    /// the outline below the head, up the first foot's side from the ground to the springing
    pub up: Vec<DVec2>,
    /// and down the other's, from the springing to the ground
    pub down: Vec<DVec2>,
}

/// The cells of a box, `lo..hi` in (across, up, through) of a flat arch
/// lying across `axis`, as the world's (x, y, z).
fn world(axis: usize, u: i32, v: i32, w: i32) -> [i32; 3] {
    let (ua, va) = plane_axes(axis);
    let mut c = [0; 3];
    (c[ua], c[va], c[axis]) = (u, v, w);
    c
}

/// A box of whole cells in the arch's plane and depth, as bricks.
fn block(stance: &Stance, u: (i32, i32), v: (i32, i32), w: (i32, i32), skip: impl Fn(i32, i32, i32) -> bool, max_ext: i32) -> Vec<CellBrick> {
    let mut cells = Vec::new();
    for uu in u.0..u.1 {
        for vv in v.0..v.1 {
            for ww in w.0..w.1 {
                if !skip(uu, vv, ww) {
                    cells.push(world(stance.axis, uu, vv, ww));
                }
            }
        }
    }
    crate::fit_volume::merged(&cells, max_ext, stance.most_cells)
}

/// The parts of the legs that are not in the arch's outline, added to its
/// bricks: a plinth under each leg, an impost at each springing, and the
/// columns. Each is in cells nothing else holds. A plinth takes the arch's
/// pattern, laid as the Cube form lays one on a box (`pattern_side_faces`),
/// so that its sides are coursed as the pier's face is. The impost and a
/// column take the arch's ground colour (the column carries the arch's
/// colour, not its pattern, architecture.md §2.1); under glass, the frame's.
///
/// Returns the volume added, which the arch's measure leaves out.
pub(super) fn attach(spec: &Spec, stance: &Stance, built: &mut Built, glazed: bool, threads: crate::par::Threads) -> f64 {
    let max_ext = spec.max_ext.max(1);
    let m = stance.margin();
    let (w0, w1) = (stance.w0, stance.w0 + stance.depth);
    let coloured = !built.shades.is_empty();
    let plain = if glazed { crate::glass::FRAME } else { 0 };
    let mut added = 0.0;
    let mut add = |bricks: Vec<CellBrick>, shades: Option<Vec<u8>>, built: &mut Built| {
        added += bricks.iter().map(CellBrick::volume).sum::<f64>();
        if coloured {
            let shades = shades.filter(|s| s.len() == bricks.len()).unwrap_or_else(|| vec![plain; bricks.len()]);
            built.shades.extend(shades);
        }
        built.bricks.extend(bricks);
    };
    let ground = stance.ground as i32;
    let opening = stance.opening(spec.fill);
    for foot in stance.feet.iter().filter(|f| f.standing) {
        let (u0, u1) = ((foot.u - stance.half).round() as i32, (foot.u + stance.half).round() as i32);
        if stance.plinth > 0 {
            let (lo, hi) = ([u0 - m, ground, w0 - m], [u1 + m, ground + stance.plinth, w1 + m]);
            // (the Cube form's own box about its middle, so that it is laid and patterned as a box is: see `spec::cube`)
            let middle = DVec3::from_array(world(stance.axis, lo[0] + hi[0], lo[1] + hi[1], lo[2] + hi[2]).map(|v| v as f64 / 2.0));
            let long = world(stance.axis, hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]).map(|v| v as f64);
            let cube = Spec { form: Form::Cube, points: vec![middle], radius: 0.5, stretch: DVec3::from_array(long), fill: true, legs: None, glass: None, stones: None, flip: [false; 3], mirror: [false; 3], symmetric: false, hedge: false, turned: crate::shapes::UPRIGHT, ..spec.clone() };
            match super::build_at(&cube, 1, false, threads) {
                Ok(laid) if !glazed => add(laid.bricks, Some(laid.shades), built),
                _ => add(block(stance, (lo[0], hi[0]), (lo[1], hi[1]), (lo[2], hi[2]), |_, _, _| false, max_ext), None, built),
            }
        }
        let (tall, out) = stance.impost;
        let top = foot.spring.round() as i32;
        if tall > 0 {
            // a ledge round the pier, or a block on the column's capital
            let pier = stance.column.is_none();
            add(block(stance, (u0 - out, u1 + out), (top - tall, top), (w0 - out, w1 + out), |u, _, w| pier && (u0..u1).contains(&u) && (w0..w1).contains(&w), max_ext), None, built);
        }
        if let Some((order, d)) = stance.column {
            let lay = Lay { max_ext, reach: spec.reach, threads, most_cells: spec.most_cells };
            // (the row along the depth, each column apart from the next: see `column_axes`)
            let columns: Vec<CellBrick> = column_axes(stance, foot).into_iter().filter_map(|axis| Model::column(order, false, d, axis, ground + stance.plinth, top - tall, lay)).flat_map(|column| column.bricks).collect();
            if !columns.is_empty() {
                let filler = opening.as_ref().map(|opening| between(stance, foot, opening, &columns, (ground + stance.plinth, top - tall), max_ext)).unwrap_or_default();
                add(columns, None, built);
                add(filler, None, built);
            }
        }
    }
    added
}

/// The frame between a window's round column and the straight side of its
/// opening (see [`Stance::opening`]): in each row of cells across the
/// column, up it and through the depth, a cube in every cell from the
/// column's innermost cell to the opening's side. So no glass meets a
/// curved column: each pane stops at a straight edge of frame, as it does
/// at the band. The other way, the opening's side following the shaft,
/// would cut the window's grid of posts and rails round every swelling
/// and fluting of the shaft, and leave panes a cell wide beside it.
fn between(stance: &Stance, foot: &Foot, opening: &Opening, column: &[CellBrick], (z0, z1): (i32, i32), max_ext: i32) -> Vec<CellBrick> {
    let (ua, va) = plane_axes(stance.axis);
    let middle = (stance.feet[0].u + stance.feet[1].u) / 2.0;
    let inward = if foot.u < middle { 1 } else { -1 };
    let side = (if inward > 0 { opening.left } else { opening.right }) as i32;
    let (w0, w1) = (stance.w0, stance.w0 + stance.depth);
    // the innermost cell of the column in each row of (up, through)
    let mut inner: std::collections::HashMap<(i32, i32), i32> = std::collections::HashMap::new();
    for cell in column.iter().flat_map(|b| b.cells()) {
        let (u, v, w) = (cell[ua], cell[va], cell[stance.axis]);
        let at = inner.entry((v, w)).or_insert(u);
        *at = if inward > 0 { (*at).max(u) } else { (*at).min(u) };
    }
    let mut cells = Vec::new();
    for v in z0..z1 {
        for w in w0..w1 {
            let Some(&from) = inner.get(&(v, w)) else { continue };
            // (left: the cells after the column's, up to the side; right: from the side up to the column's)
            let (lo, hi) = if inward > 0 { (from + 1, side) } else { (side, from) };
            cells.extend((lo..hi).map(|u| world(stance.axis, u, v, w)));
        }
    }
    crate::fit_volume::merged(&cells, max_ext, stance.most_cells)
}

/// Where a column under `foot` stands, in the world's x and y: under the
/// middle of the foot across the arch and of the band through its depth.
///
/// Where one of those middles is a cell's middle and the other a lattice
/// line (a band an even number of cells thick on one an odd number deep,
/// or the other way), the axis is moved half a cell outward along the
/// arch, away from its middle, so that both are of a kind: each foot the
/// same way, so that the arch is still its own mirror image. Only about
/// such an axis is a ring of cells its own image under a quarter turn, and
/// the base and capital were laid as rings (by `fit_lathe`, as they then
/// were) only about one: about any other they were fitted cell by cell
/// into points, and the user's arch 6 thick and 13 deep stood on columns
/// "not fitted smoothly", with "jagged protrusions" (2026-11-19), where one
/// 6 by 6 did not.
fn column_axis(stance: &Stance, foot: &Foot) -> DVec2 {
    let across = (stance.w0 as f64 + (stance.w0 + stance.depth) as f64) / 2.0;
    let u = column_u(stance, foot);
    let (ua, _) = plane_axes(stance.axis);
    if ua == 0 { DVec2::new(u, across) } else { DVec2::new(across, u) }
}

/// The clear space between two columns of an arch's row along its depth
/// that the count aims for, in diameters: Vitruvius's eustyle (III.3.6),
/// the Pillar form's usual spacing ([`crate::pillar::Pillar`]'s
/// `spacing`), so that a colonnade under an arch is spaced as a row of
/// pillars is.
pub const COLONNADE_SPACING: f64 = 2.25;

/// The least clear space, in cells, between the widest parts (base and
/// capital) of two neighbouring columns of a row. Two cells and not one:
/// each column's place is moved up to half a cell to put it on the lattice
/// (see [`column_axes`]), and two may move towards each other.
const COLONNADE_GAP: f64 = 2.0;

/// Where the columns under `foot` stand along the arch's depth, as the
/// world's (x, y) of each axis: a row through the depth (the user,
/// 2026-11-21: "the pillars run along the depth: one at each corner ... and
/// more between them as the depth grows").
///
/// The first and last stand at the corners, each shaft's face flush with
/// the band's face at that end, so that no corner of the arch juts out
/// past its column; the rest are evenly between. How many is chosen from
/// the depth and the column's diameter `d`: as near
/// [`COLONNADE_SPACING`] diameters of clear space between shafts as a
/// whole number of columns comes, and two at the least, the corners. Fewer
/// where the bases and capitals, which stand out past the shaft, would
/// come nearer than [`COLONNADE_GAP`]; and where even two cannot stand
/// apart, one, centred on the depth as before, whose corners then stand a
/// little past it: two that touched would be one wide column with a seam,
/// and two that overlapped would share cells.
///
/// Each axis is of the same kind as the depth's middle, on a lattice line
/// or half way between (see [`column_axis`]): the corner column moved
/// inward to it where it is not, so that it stands within the depth, and
/// the others to the nearest, so that the gaps stay within a cell of each
/// other. That is done for the first half's columns, and the second half
/// are their mirror images about the middle, so the row is its own mirror
/// image through the depth.
fn column_axes(stance: &Stance, foot: &Foot) -> Vec<DVec2> {
    let middle_axis = column_axis(stance, foot);
    let Some((order, d)) = stance.column else { return vec![middle_axis] };
    // (the depth's world axis, x or y: an arch on legs lies across one of them, see `stance`)
    let wa = stance.axis;
    let across = (stance.w0 as f64 + (stance.w0 + stance.depth) as f64) / 2.0;
    // the widest the column is through the depth: its base or its capital
    let widest = Model::column_form(order, false, d, middle_axis, stance.ground as i32 + stance.plinth, foot.spring.round() as i32 - stance.impost.0).map_or(d, |m| m.extent().1[wa] - m.extent().0[wa]);
    let room = stance.depth as f64 - d;
    let wanted = (room / (d * (1.0 + COLONNADE_SPACING))).round().max(1.0) as usize;
    let Some(count) = (1..=wanted).rev().find(|&gaps| room / gaps as f64 >= widest + COLONNADE_GAP).map(|gaps| gaps + 1) else { return vec![middle_axis] };
    let half_way = (across - across.floor() - 0.5).abs() < 0.25;
    let pitch = room / (count - 1) as f64;
    let first = stance.w0 as f64 + d / 2.0;
    // (to the depth middle's kind of place: the corner column inward, so that it stands within the depth, and the others to the nearest, so that the gaps stay even)
    let inward = |w: f64| if half_way { (w - 0.5).ceil() + 0.5 } else { w.ceil() };
    let nearest = |w: f64| if half_way { (w - 0.5).round() + 0.5 } else { w.round() };
    let placed = |k: usize| if k == 0 { inward(first) } else { nearest(first + k as f64 * pitch) };
    (0..count)
        .map(|k| {
            let w = if 2 * k + 1 == count { across } else if 2 * k < count { placed(k) } else { 2.0 * across - placed(count - 1 - k) };
            let mut axis = middle_axis;
            axis[wa] = w;
            axis
        })
        .collect()
}

/// Where across the arch's plane the column under `foot` stands: see
/// [`column_axis`].
fn column_u(stance: &Stance, foot: &Foot) -> f64 {
    let across = (stance.w0 as f64 + (stance.w0 + stance.depth) as f64) / 2.0;
    let half_way = |v: f64| (v - v.floor() - 0.5).abs() < 0.25;
    let middle = (stance.feet[0].u + stance.feet[1].u) / 2.0;
    if half_way(foot.u) != half_way(across) { foot.u + if foot.u < middle { -0.5 } else { 0.5 } } else { foot.u }
}

/// The parts of the legs beside the arch's outline, as a solid to ask
/// where it is: the plinths and imposts as boxes, and the columns. The
/// arch's own outline is the flat form; without these a report measured
/// the plinths, imposts and columns as bricks where the form had nothing,
/// and drew no column (the user's report of 2026-11-19).
pub(crate) struct Parts {
    boxes: Vec<(DVec3, DVec3)>,
    columns: Vec<Model>,
}

impl Parts {
    pub fn distance(&self, p: DVec3) -> f64 {
        let boxed = self.boxes.iter().map(|(lo, hi)| {
            let q = (*lo - p).max(p - *hi);
            if q.max_element() > 0.0 { q.max(DVec3::ZERO).length() } else { q.max_element() }
        });
        self.columns.iter().map(|c| c.distance(p)).chain(boxed).fold(f64::INFINITY, f64::min)
    }
}

/// Where each standing foot's plinth and impost are, as boxes of whole
/// cells in the world's axes, and each of its columns' axis and height.
fn places(stance: &Stance) -> Vec<(Option<([i32; 3], [i32; 3])>, Option<([i32; 3], [i32; 3])>, Vec<(DVec2, i32, i32)>)> {
    let m = stance.margin();
    let (w0, w1) = (stance.w0, stance.w0 + stance.depth);
    let ground = stance.ground as i32;
    let corner = |lo: [i32; 3], hi: [i32; 3]| {
        let (a, b) = (world(stance.axis, lo[0], lo[1], lo[2]), world(stance.axis, hi[0], hi[1], hi[2]));
        ([0, 1, 2].map(|k| a[k].min(b[k])), [0, 1, 2].map(|k| a[k].max(b[k])))
    };
    stance
        .feet
        .iter()
        .filter(|f| f.standing)
        .map(|foot| {
            let (u0, u1) = ((foot.u - stance.half).round() as i32, (foot.u + stance.half).round() as i32);
            let plinth = (stance.plinth > 0).then(|| corner([u0 - m, ground, w0 - m], [u1 + m, ground + stance.plinth, w1 + m]));
            let (tall, out) = stance.impost;
            let top = foot.spring.round() as i32;
            let impost = (tall > 0).then(|| corner([u0 - out, top - tall, w0 - out], [u1 + out, top, w1 + out]));
            let columns = if stance.column.is_some() { column_axes(stance, foot).into_iter().map(|axis| (axis, ground + stance.plinth, top - tall)).collect() } else { Vec::new() };
            (plinth, impost, columns)
        })
        .collect()
}

/// The legs' parts beside the outline, as a solid (see [`Parts`]).
pub(crate) fn parts(stance: &Stance) -> Parts {
    let mut boxes = Vec::new();
    let mut columns = Vec::new();
    let as_f = |c: [i32; 3]| DVec3::from_array(c.map(|v| v as f64));
    for (plinth, impost, row) in places(stance) {
        boxes.extend(plinth.into_iter().chain(impost).map(|(lo, hi)| (as_f(lo), as_f(hi))));
        if let Some((order, d)) = stance.column {
            columns.extend(row.into_iter().filter_map(|(axis, z0, z1)| Model::column_form(order, false, d, axis, z0, z1)));
        }
    }
    Parts { boxes, columns }
}

#[cfg(test)]
mod tests;
