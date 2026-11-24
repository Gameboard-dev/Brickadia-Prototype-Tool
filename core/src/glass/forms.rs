//! How each form is glazed: a box ([`cube`]), a greenhouse ([`arch`]),
//! a window of an outline, a round window ([`circle`]) and a dome
//! ([`sphere`]), with the stained glass of each (moved out of `glass.rs` by concern, 2026-11-20).

use super::*;

/// A box glazed: each face a window grid (see the module's notes).
///
/// Every cell is whole, since a box's faces lie on the lattice and its
/// bars along them, so nothing here is sampled: a cell of the box's wall
/// is frame or pane or empty by where it is.
///
/// A box with room for two walls and a gap along every side (see
/// [`has_room`]) is a glass box, solid or not. Each of its six faces is a
/// wall [`box_wall`] deep: its Thickness, and at least [`LEAST_WINDOW`].
/// Each wall has the frame round its edge, the bars across it, and its
/// panes at the middle of its depth, so the frame stands proud of the
/// glass inside the box as well as out. The inside is empty. A cell in two
/// walls at once is on an edge or a corner of the box, and is frame. With
/// the glass's `floor` the bottom wall is all frame, as a greenhouse stands
/// on solid ground. Any other box is one window through its shortest
/// length, as the plain cube lays a pattern through it: the frame round
/// its face and the bars across it are the box's whole depth, and the pane
/// is at the middle. A window less than [`LEAST_WINDOW`] through is built a
/// cell deeper on each face, so that its middle stays where it was: 1
/// through becomes 3, and 2 becomes 4.
///
/// Along x and y the bars are posts, with panes the glass's width between
/// them, and along z they are rails, with panes its height: a side wall's
/// panes are as wide and as tall as asked, and the roof's and the floor's
/// are the width both ways. Each face of a glass box counts its bars from
/// its own opening, the part of it inside the walls that cross it at its
/// edges (see [`framed`]), so all its panes are alike. Two faces that
/// share an edge have the same opening along it, and so the same bars,
/// which meet at the edge; one list of bars along each axis serves every
/// face.
///
/// A pane is one cell thick where the wall's depth is odd and two where it
/// is even, so that it is always at the middle and the frame stands as far
/// proud of it on one face as on the other.
///
/// Stained, each face is glazed in square pieces, quarries, in a grid of
/// lead: the same bars as plain glass with panes the piece's size both
/// ways and bars the lead's width, each quarry one colour by its place
/// (the user, 2026-11-19: a square form gets square windows). A face whose
/// opening is at least [`PICTURE_FROM`] across both ways has a picture in
/// place of its quarries: a square border of square corners and straight
/// bands, and inside it the picture, its large parts cut on a square grid
/// as quarries are (see [`stained::paint`]). The walls round the opening
/// and the edges stay frame, as in plain glass. Each face draws its picture
/// from a seed of its own, so the box shows six and not one six times.
pub(super) fn cube(spec: &Spec, glass: Glass, threads: Threads) -> Option<Laid> {
    if painting(spec).is_some() {
        return canvas_cube(spec, threads);
    }
    let middle = *spec.points.first()?;
    let sides = crate::spec::cube_sides(spec, middle);
    let mut len = sides.map(|(lo, hi)| (hi - lo) as i32);
    let mut min = sides.map(|(lo, _)| lo as i32);
    // (the axis the plain cube is pushed through: the shortest, and of two as short the later)
    let through = (0..3).rev().min_by_key(|&k| len[k]).unwrap_or(2);
    let wall = box_wall(spec);
    let rooms = has_room(spec, len);
    if !rooms && len[through] < LEAST_WINDOW {
        min[through] -= 1;
        len[through] += 2;
    }
    let n = len.map(|l| l.max(0) as usize);
    // the pane's cells across a wall `depth` deep, from its outer face
    let sheet = |depth: i32| {
        let thick = if depth % 2 == 1 { 1 } else { 2.min(depth) };
        let from = (depth - thick) / 2;
        from..from + thick
    };
    // (stained, the bars are the lead and the panes the pieces, square)
    let laid_as = if glass.stained() { glass.as_pieces(1) } else { glass };
    // (along each axis, which cells are frame across a face: rails and the pane's height up z, posts and its width along x and y)
    let across: [Vec<bool>; 3] = std::array::from_fn(|k| {
        let (bar, pane) = if k == 2 { (laid_as.rail, laid_as.height) } else { (laid_as.post, laid_as.width) };
        if rooms { framed(len[k], wall, bar, pane, laid_as.least()) } else { barred(len[k], bar, pane, laid_as.least()) }
    });
    // (stained: along each axis, how many panes come before a cell, to colour each quarry by its place)
    let quarry: [Vec<u64>; 3] = std::array::from_fn(|k| across[k].iter().scan((0u64, true), |(count, was), &bar| { if *was && !bar { *count += 1; } *was = bar; Some(*count) }).collect());
    // (stained: each face's picture, low side and high, where its opening is large enough for one; a face is plane_axes(k) across, so up is z on every upright face)
    let edge = if rooms { wall } else { glass.lead };
    let pictures: [[Option<Drawing>; 2]; 3] = std::array::from_fn(|k| {
        std::array::from_fn(|side| {
            if !glass.stained() || (!rooms && (k != through || side == 1)) {
                return None;
            }
            let (a, b) = plane_axes(k);
            let (w, h) = (n[a], n[b]);
            let opening = (len[a] - 2 * edge).min(len[b] - 2 * edge);
            let inside: Vec<bool> = (0..w * h).map(|i| { let (u, v) = ((i % w) as i32, (i / w) as i32); u >= edge && v >= edge && u < len[a] - edge && v < len[b] - edge }).collect();
            let subject = subject_for(glass, Some(opening));
            let stripes = stripes_of(spec).filter(|_| subject == Subject::Geometric);
            if !stained::PICTURES.contains(&subject) && stripes.is_none() {
                return None;
            }
            let seed = stained::mix(glass.seed, (2 * k + side) as u64);
            let picture = match stripes {
                // (stripes across the face, counted from its middle across and its bottom up, as a window's are; each face its own order of colours)
                Some(direction) => {
                    let pitch = (glass.piece + glass.lead) as f64;
                    let keys: Vec<Option<u64>> = (0..w * h).map(|i| inside[i].then(|| stained::stripe(DVec2::new((i % w) as f64 + 0.5 - w as f64 / 2.0, (i / w) as f64 + 0.5 - edge as f64), direction, pitch, seed) as u64)).collect();
                    stained::Picture::hued(w, h, &keys, |k| hue::Hue::Stripe { seed, k: k as i64 }, |hue| hued(&glass, hue).0)
                }
                None => stained::paint(subject, &stained::Canvas { w, h, inside, outline: stained::Outline::Square, size: opening, orders: 1 }, &glass, seed),
            };
            let lead = picture.lead(glass.lead);
            Some(Drawing::Pieces(picture, lead))
        })
    });
    let mut laid = Laid::new(min, n, spec.most_cells)?;
    for (seed, groups) in pictures.iter().flatten().flatten().filter_map(|Drawing::Pieces(picture, _)| picture.groups.as_ref()) {
        laid.hues.groups(*seed, groups);
    }
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let at = [x, y, z];
                let index = laid.index(at);
                let o = at.map(|v| v as i32);
                // (how far in from the nearer face along each axis)
                let inward: [i32; 3] = std::array::from_fn(|k| o[k].min(len[k] - 1 - o[k]));
                let (face, depth) = if rooms {
                    // (the walls the cell is in: counted and not listed, since this is asked of every cell of the box)
                    let mut walls = (0..3).filter(|&k| inward[k] < wall);
                    match (walls.next(), walls.next()) {
                        (None, _) => continue, // the room inside
                        // (a solid floor: low along z)
                        (Some(2), None) if glass.floor && o[2] < wall => (None, wall),
                        (Some(k), None) => (Some(k), wall),
                        _ => (None, wall), // an edge or a corner of the box
                    }
                } else {
                    (Some(through), len[through])
                };
                // (a stained face with a picture: lead or a colour of glass by the picture)
                let side = face.map_or(0, |k| (rooms && o[k] >= len[k] / 2) as usize);
                if let Some(Drawing::Pieces(picture, lead)) = face.and_then(|k| pictures[k][side].as_ref()) {
                    let k = face.unwrap_or(through);
                    let (a, b) = plane_axes(k);
                    let colour = picture.colour_at(at[a], at[b]).filter(|_| !lead[at[a] + n[a] * at[b]]).map(|_| picture.tint_at(at[a], at[b]));
                    match colour {
                        Some(tint) if sheet(depth).contains(&inward[k]) => laid.put_hued(index, Choice::WHOLE, tint),
                        Some(_) => {}
                        None => laid.put(index, Choice::WHOLE, FRAME),
                    }
                    continue;
                }
                let pane = face.is_some_and(|k| {
                    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                    !across[a][at[a]] && !across[b][at[b]] && sheet(depth).contains(&inward[k])
                });
                let frame = face.is_none_or(|k| {
                    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                    across[a][at[a]] || across[b][at[b]]
                });
                if pane || frame {
                    let tint = match face.filter(|_| pane && glass.stained()) {
                        // (a quarry: one colour by its face and its place on it)
                        Some(k) => {
                            let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                            hued(&glass, hue::Hue::Piece(((2 * k + side) as u64) << 48 | quarry[a][at[a]] << 24 | quarry[b][at[b]]))
                        }
                        None => fixed(plain(pane)),
                    };
                    laid.put_hued(index, Choice::WHOLE, tint);
                }
            }
        }
    }
    Some(laid)
}

/// How a Canvas box is laid (see [`crate::canvas::faces`]): its low corner
/// and lengths, which of its sides (across each axis, low and high) have a
/// canvas, how deep each axis's two sides are (a canvas's [`faces::SKIN`],
/// a plain side's one cell), and each axis's two panes, counted from its
/// low side.
pub(crate) struct CanvasBox {
    pub(crate) min: [i32; 3],
    pub(crate) len: [i32; 3],
    pub(crate) has: [[bool; 2]; 3],
    pub(crate) skin: [i32; 3],
    pub(crate) pane: [[i32; 2]; 3],
}

use crate::canvas::faces::{self, Face};

impl CanvasBox {
    /// `spec`'s box. The sides across an axis have canvases where their
    /// opening inside a rim [`faces::SKIN`] wide is [`faces::LEAST_FACE`]
    /// each way; the sides across the shortest length always do (as the one
    /// window through it did before). Each side has a pane of its own where
    /// the depth has room, and otherwise the two share one, named by
    /// [`Face::seen`] ([`faces::across`]). A box less than [`LEAST_WINDOW`]
    /// through is built a cell deeper each side, as a window is.
    pub(crate) fn of(spec: &Spec) -> Option<CanvasBox> {
        let middle = *spec.points.first()?;
        let sides = crate::spec::cube_sides(spec, middle);
        let mut len = sides.map(|(lo, hi)| (hi - lo) as i32);
        let mut min = sides.map(|(lo, _)| lo as i32);
        let through = (0..3).rev().min_by_key(|&k| len[k]).unwrap_or(2);
        if len[through] < LEAST_WINDOW {
            min[through] -= 1;
            len[through] += 2;
        }
        let mut has = [[false; 2]; 3];
        let mut pane = [[0; 2]; 3];
        for k in 0..3 {
            let (a, b) = plane_axes(k);
            let (front, back) = faces::panes(len[k]);
            pane[k] = [front, back];
            if k == through || len[a].min(len[b]) >= 2 * faces::SKIN + faces::LEAST_FACE {
                for (face, _) in faces::across(k, len[k]) {
                    has[k][face.side()] = true;
                }
            }
        }
        let skin = std::array::from_fn(|k| if has[k][0] || has[k][1] { faces::SKIN } else { 1 });
        Some(CanvasBox { min, len, has, skin, pane })
    }

    /// The faces with a canvas, each with its axis and side.
    pub(crate) fn faces(&self) -> Vec<(Face, usize, usize)> {
        (0..3).flat_map(|k| (0..2).filter(move |&s| self.has[k][s]).map(move |s| (Face::of_box(k, s), k, s))).collect()
    }

    /// Whether the cell `o` (from the low corner) is in a side across `k`.
    fn in_side(&self, k: usize, o: [i32; 3]) -> bool {
        o[k] < self.skin[k] || self.len[k] - 1 - o[k] < self.skin[k]
    }

    /// The opening of the sides across `k`, in their plane: the cells in no
    /// other axis's sides.
    pub(crate) fn opening(&self, k: usize) -> [i32; 2] {
        let (a, b) = plane_axes(k);
        [self.len[a] - 2 * self.skin[a], self.len[b] - 2 * self.skin[b]]
    }
}

/// A box laid as a Canvas (see [`crate::canvas::faces`]): each side with a
/// canvas a rim of frame [`faces::SKIN`] wide and deep round its picture,
/// which lies [`faces::INSET`] in from the face, the frame standing proud
/// of it, the space before it open and the box's inside empty; each other
/// side a skin of frame a cell deep; the edges and corners frame. A box
/// whose shortest length has room for one pane only has one, seen from
/// both sides. Each picture is drawn the right way round from outside its
/// face ([`Face::mirrored`]) and cut on the slant in its pane.
fn canvas_cube(spec: &Spec, threads: Threads) -> Option<Laid> {
    let b = CanvasBox::of(spec)?;
    let n = b.len.map(|l| l.max(0) as usize);
    let mut laid = Laid::new(b.min, n, spec.most_cells)?;
    laid.tone = vec![NO_TONE; laid.shape.len()];
    // (each face's picture, and its first tone among the box's)
    let mut drawn: [[Option<(Tinted, u32)>; 2]; 3] = Default::default();
    for (face, k, s) in b.faces() {
        let (u, v) = plane_axes(k);
        let (w, h) = (n[u], n[v]);
        let inside: Vec<bool> = (0..w * h).map(|i| { let (x, y) = ((i % w) as i32, (i / w) as i32); x >= b.skin[u] && y >= b.skin[v] && x < b.len[u] - b.skin[u] && y < b.len[v] - b.skin[v] }).collect();
        let opening = b.opening(k);
        let t = Tinted::drawn(spec, face, &stained::Canvas { w, h, inside, outline: stained::Outline::Square, size: opening[0].min(opening[1]), orders: 1 }, threads);
        let first = laid.tints.len() as u32;
        laid.tints.extend(&t.colours);
        drawn[k][s] = Some((t, first));
    }
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let at = [x, y, z];
                let o = at.map(|v| v as i32);
                let mut axes = (0..3).filter(|&k| b.in_side(k, o));
                let (Some(k), None) = (axes.next(), axes.next()) else {
                    // (inside the box, empty; in the sides of two axes or three, an edge or a corner, frame)
                    if (0..3).any(|k| b.in_side(k, o)) {
                        let index = laid.index(at);
                        laid.put(index, Choice::WHOLE, FRAME);
                    }
                    continue;
                };
                let index = laid.index(at);
                if !b.has[k][0] && !b.has[k][1] {
                    laid.put(index, Choice::WHOLE, FRAME);
                    continue;
                }
                // (the low face's pane, or the high one's; any other cell of a side with a canvas is open, before or behind it)
                let Some(side) = (0..2).find(|&s| b.has[k][s] && o[k] == b.pane[k][s]) else { continue };
                let Some((t, first)) = &drawn[k][side] else { continue };
                let (u, v) = plane_axes(k);
                let tone = t.tone[at[u] + n[u] * at[v]];
                if tone != NO_TONE {
                    laid.put_hued(index, Choice::WHOLE, (TINTED, hue::Hue::Fixed));
                    laid.tone[index] = first + tone;
                }
            }
        }
    }
    for k in 0..3 {
        for s in 0..2 {
            if let Some((t, first)) = &drawn[k][s] {
                t.cut(&mut laid, k, *first, b.pane[k][s] as usize);
            }
        }
    }
    Some(laid)
}

/// The cells of a flat outline pushed through a depth, glazed: each cell
/// of the outline decided once (`decide`, given its place in the outline,
/// x fastest, and its samples), and each slice of the depth taking from
/// that what it holds there (`slice`, given the slice's place along the
/// depth): its choice and its part, or nothing.
///
/// An arch and a circle are the same outline in every slice along their
/// axis, so the outline's cells are decided once each, and a form a
/// hundred deep costs no more to lay than one slice of it.
pub(super) fn pushed<T>(axis: usize, flat: Flat, most: i64, decide: impl Fn(usize, &Cell) -> T, slice: impl Fn(&T, usize) -> Option<(Choice, Tint)>) -> Option<Laid> {
    let (ua, va) = plane_axes(axis);
    let (nu, nv) = ((flat.max[0] - flat.min[0]).max(0) as usize, (flat.max[1] - flat.min[1]).max(0) as usize);
    let mut low = [0; 3];
    let mut n = [0; 3];
    (low[ua], low[va], low[axis]) = (flat.min[0], flat.min[1], flat.w0);
    (n[ua], n[va], n[axis]) = (nu, nv, flat.depth.max(0) as usize);
    let mut laid = Laid::new(low, n, most)?;
    let outline: Vec<T> = (0..nu * nv).map(|i| decide(i, &Cell::over(DVec2::new((flat.min[0] + (i % nu) as i32) as f64, (flat.min[1] + (i / nu) as i32) as f64), axis))).collect();
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let at = [x, y, z];
                if let Some((choice, tint)) = slice(&outline[at[ua] + nu * at[va]], at[axis]) {
                    let index = laid.index(at);
                    laid.put_hued(index, choice, tint);
                }
            }
        }
    }
    Some(laid)
}

/// The part a cell told frame or glass by [`Cell::told`] is, in plain glass.
pub(super) fn plain(pane: bool) -> u8 {
    if pane { PANE } else { FRAME }
}

/// An arch glazed as a greenhouse (see the module's notes), or a spline's
/// band glazed the same way.
///
/// The arch is the flat band `spec::planar` made of it: `stroke` across
/// `axis`, filling `flat`. The purlins (rails) are bars across the band at
/// even steps of length along it, measured along the band's middle, one at
/// each foot; the ribs (posts) are slices of the whole band at even steps
/// along its depth, one at each end. Where the arch is too shallow for a
/// pane between two ribs it has no ribs, and is glazed along its curve
/// alone; where its band is too short for a pane between its feet, it is
/// frame.
///
/// A rib is the band's whole wall in its slices of the depth. Elsewhere a
/// cell is frame or glass by its middle (see [`Cell::told`]), so the sides
/// of a purlin are steps of whole cells. The band's own curved faces, and
/// the pane's, are fitted with sloped shapes ([`Faces::Sloped`]), as the
/// roof of the user's greenhouse is laid with wedges.
///
/// Stained, the frame is the plain greenhouse's, ribs, purlins and all,
/// cell for cell, and the stained kind's own lead lies in the pane:
/// the pieces a piece wide along the depth and [`stained::ALONG_CURVE`]
/// pieces long round the curve, and the lead between them the lead's width
/// (two at the least across the curve): pieces stretched along the curve,
/// so that a colour changes mostly along the straight depth and seldom
/// round the curve, and the lead between them follows the curve as a rib
/// does (the user, 2026-11-19: colour changes are kept from running across
/// a curve, "to maintain curvature"). Each piece is one colour, by its
/// place between the lead and the bars across the curve and along it.
///
/// The lead was laid as ribs and purlins of the whole wall, a piece apart,
/// which on a thick band stood each strip of glass at the bottom of a
/// slot as deep as the frame is proud of the pane: seen at any slant, the
/// slots' walls hid the glass, and only where the eye looked straight
/// down them, about the middle of the depth, was any colour seen (the
/// user, 2026-11-20, on a greenhouse thickened to stand on columns: "The
/// glass renders at the midpoint depth"). Lead in a window is a came
/// about the glass, not a wall; and a stained form is to keep the plain
/// form's frame (docs/plan/glass.md, Stained glass), which the slots did
/// not.
pub(super) fn arch(spec: &Spec, glass: Glass, region: &Region, stroke: &Stroke, axis: usize, flat: Flat) -> Option<Laid> {
    let stained = glass.stained();
    // (the frame of the plain kind, whatever kind this is: see above)
    let frame = Glass { kind: Kind::Plain, ..glass };
    // (stained: stripes along the curve, stripes across it, or random pieces; see `pattern_used`)
    let striped = (stained && pattern_used(spec) == Pattern::Striped).then_some(glass.direction);
    let laid_as = glass.as_pieces(stained::ALONG_CURVE);
    let rail = frame.rail.max(CURVED_FRAME) as f64;
    let half_pane = (CURVED_PANE / 2.0).min(stroke.half());
    // how far along the band's middle each of its pieces starts
    let pieces = stroke.pieces();
    let mut along = Vec::with_capacity(pieces.len() + 1);
    along.push(0.0);
    for (a, b) in pieces {
        along.push(along.last().copied().unwrap_or(0.0) + a.distance(*b));
    }
    let length = along.last().copied().unwrap_or(0.0);
    // the purlins' middles; one bar the whole length where no pane fits between the feet
    let purlins = if length < 2.0 * rail + 1.0 { Vec::new() } else { middles(length, rail, frame.height as f64) };
    // how far along the band a place is, `None` off its ends
    let at = |p: DVec3| {
        let hit = stroke.nearest(p);
        (hit.seg != usize::MAX).then(|| along[hit.seg] + hit.t * (along[hit.seg + 1] - along[hit.seg]))
    };
    let bar = |p: DVec3| {
        if purlins.is_empty() {
            return f64::NEG_INFINITY;
        }
        at(p).map_or(f64::INFINITY, |s| from_nearest(&purlins, s) - rail / 2.0)
    };
    let ribs = bars(flat.depth, frame.post, frame.width, frame.least()).map_or_else(|| vec![false; flat.depth.max(0) as usize], |_| barred(flat.depth, frame.post, frame.width, frame.least()));
    // (the arch's whole outline: its band, run on down its piers, and the rectangles that square it above them; see `spec::legs`)
    let wall = |p: DVec3| region.eval(DVec2::new(p.x, p.y));
    let sheet = |p: DVec3| wall(p).max(stroke.nearest(p).d - half_pane);
    let faces = faces(spec);
    if !stained {
        return pushed(axis, flat, spec.most_cells, |_, cell| (cell.against(&wall, faces), cell.told(&wall, &sheet, &bar, faces)), |(rib, inner), w| if ribs[w] { rib.map(|c| (c, fixed(FRAME))) } else { inner.map(|(c, pane)| (c, fixed(plain(pane)))) });
    }
    // The lead in the pane: across the curve a piece's length apart (or a
    // stripe's, striped across it; none, striped along it, where the
    // purlins at the feet bound each stripe), and along it a piece's width
    // apart (none, striped across it, where the ribs at the ends bound
    // each stripe).
    let lead_rail = laid_as.rail.max(CURVED_FRAME) as f64;
    let lead_purlins = match striped {
        _ if length < 2.0 * lead_rail + 1.0 => Vec::new(),
        Some(Direction::Along | Direction::Diagonal) => Vec::new(),
        Some(Direction::Across) => middles(length, lead_rail, glass.piece as f64),
        None => middles(length, lead_rail, laid_as.height as f64),
    };
    let lead_ribs = match striped {
        Some(Direction::Across) => vec![false; flat.depth.max(0) as usize],
        _ => bars(flat.depth, laid_as.post, laid_as.width, laid_as.least()).map_or_else(|| vec![false; flat.depth.max(0) as usize], |_| barred(flat.depth, laid_as.post, laid_as.width, laid_as.least())),
    };
    let leaded = |p: DVec3| !lead_purlins.is_empty() && at(p).is_some_and(|s| from_nearest(&lead_purlins, s) < lead_rail / 2.0);
    // The lead lies in the pane's cells, and not in the wall about them:
    // lead of the whole wall stood the glass of a thick band at the bottom
    // of a slot. Its cells are laid against a sheet a cell thicker than the
    // pane on each face, so that where the pane's face crosses a cell the
    // lead's is shaped otherwise (fuller): a ramp of the pane stretched
    // along its prism then stops at the lead, where laid against the pane's
    // own sheet it ran on over the lead and the next piece in one piece's
    // colour (`Laid::finish` stretches ramps whatever their colour).
    let lead_wall = |p: DVec3| wall(p).max(stroke.nearest(p).d - half_pane - LEAD_PROUD);
    // Each slice's place between the lead along the depth, and each cell's
    // between the lead across the curve, to colour the pieces by. By the
    // lead alone: a rib or a purlin of the frame that crosses a piece is a
    // bar laid over one piece of glass, which is one colour either side of
    // it, as a stripe is, so that the colour still changes seldom round the
    // curve.
    let between_ribs: Vec<u64> = lead_ribs.iter().scan((0u64, true), |(count, was), &lead| { if *was && !lead { *count += 1; } *was = lead; Some(*count) }).collect();
    let between_purlins = |p: DVec3| at(p).map_or(0, |s| lead_purlins.partition_point(|m| *m < s) as u64);
    pushed(axis, flat, spec.most_cells, |_, cell| (cell.against(&wall, faces), cell.told(&wall, &sheet, &bar, faces), between_purlins(cell.middle), leaded(cell.middle), cell.against(&lead_wall, faces)), |(rib, inner, purlin, lead, came), w| {
        if ribs[w] {
            return rib.map(|c| (c, fixed(FRAME)));
        }
        // (the lead, where the cell is the pane's and not a bar of the frame's)
        if (lead_ribs[w] || *lead) && inner.is_some_and(|(_, pane)| pane) {
            return came.map(|c| (c, fixed(FRAME)));
        }
        // (a piece's colour: by its place between the purlins and the ribs, or a stripe's by its place along whichever runs across it)
        let hue = match striped {
            Some(Direction::Across) => hue::Hue::Stripe { seed: glass.seed, k: *purlin as i64 },
            Some(_) => hue::Hue::Stripe { seed: glass.seed, k: between_ribs[w] as i64 },
            None => hue::Hue::Piece(purlin << 20 | between_ribs[w]),
        };
        inner.map(|(c, pane)| (c, if pane { hued(&glass, hue) } else { fixed(FRAME) }))
    })
}

/// How much thicker, on each face, the sheet a stained greenhouse's lead
/// is laid against is than its pane's, in cells: see [`arch`].
pub(super) const LEAD_PROUD: f64 = 1.0;

/// How the bars of an arched window's head are laid: down from its
/// springing line in a grid, and in its head one of two ways.
///
/// AWAITING THE USER (2026-11-18): the rule that chooses between the two
/// is the coordinator's proposal, built to be swapped. A head at least
/// two fifths as tall as the window is wide (a round arch, a pointed one) is
/// laid as a cathedral window's: its mullions run on up into the head,
/// and a band of tracery follows the arch inside the frame. A flatter head
/// (a segmental, an elliptical or a low triangular arch) is laid as a
/// round window's: spokes from the middle of the springing line out to
/// the arch, and rings about the same middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Cathedral,
    Radial,
}

/// Which way an arched window's head is barred, by its height (`rise`,
/// the arch's crown above its springing) against its width (`span`, foot
/// to foot). See [`Head`]: the rule awaits the user.
pub fn head(rise: f64, span: f64) -> Head {
    // (two fifths and not a half: a semicircle's crown stands a little under half its span above the springing as the band lies, measured from where the band leaves the upright)
    if rise >= 0.4 * span { Head::Cathedral } else { Head::Radial }
}

/// A filled arch glazed as a window: the arched window of the stained
/// glass plan (docs/plan/glass.md, The arched window), its head the
/// arch's own curve, as the user asked.
///
/// The outline is the band and everything it encloses down to its feet
/// (or, on legs, down to the ground): `stroke` the band, which is the
/// window's frame, and `fill` the opening. A sill a rail tall runs along
/// the bottom. Below the springing the opening is barred as a box's face
/// is, posts the glass's width apart and rails its height apart; the
/// head is barred as [`head`] chooses. The frame is the window's whole
/// depth, at least [`LEAST_WINDOW`], and the pane a cell or two thick at
/// its middle, as a round window's is; a cell is frame or glass by its
/// middle (see [`Cell::told`]), so the bars' sides are steps of whole
/// cells, and the outline's own curved faces are sloped.
///
/// Stained, the band and the sill are the frame as they are in plain
/// glass, so the window's outline and its sloped faces are the plain
/// window's cell for cell, and the opening inside them is the face: a
/// picture where it is large enough (see [`subject_for`]), and otherwise a
/// grid of quarries, coloured as a mirror image of themselves (see
/// [`stained_roles`]).
pub(super) fn window(spec: &Spec, glass: Glass, stroke: &Stroke, fill: &Fill, axis: usize, flat: Flat, face: Option<(Subject, i32)>, columns: Option<(f64, f64, f64)>, threads: Threads) -> Option<Laid> {
    let (post, rail) = (glass.post.max(LEAST_FRAME) as f64, glass.rail.max(LEAST_FRAME) as f64);
    let pieces = stroke.pieces();
    let (first, last) = (pieces.first()?.0, pieces.last()?.1);
    // the opening's bottom, its springing (the arch's feet: the curve's lowest points that are not legs) and its sides
    let ends: Vec<DVec3> = pieces.iter().map(|p| p.0).chain([last]).collect();
    let crown = ends.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let half = stroke.half();
    // (on columns, from one column's inner face to the other's and down to the ground, where the band stops at the springing: see `spec::window_opening`)
    let (bottom, left, right) = match columns {
        Some((left, right, bottom)) => (bottom, left, right),
        None => (first.y.min(last.y), first.x.min(last.x) + half, first.x.max(last.x) - half),
    };
    // the springing: the lowest place where the band leaves the upright, found from where it turns inward
    let spring = ends.iter().filter(|p| (p.x - first.x).abs() > 0.25 && (p.x - last.x).abs() > 0.25).map(|p| p.y).fold(crown, f64::min).min(crown);
    let middle = (left + right) / 2.0;
    let width = right - left;
    let posts = middles(width, post, glass.width as f64).into_iter().map(|m| left + m).collect::<Vec<f64>>();
    let rails = middles((spring - bottom - rail).max(0.0), rail, glass.height as f64).into_iter().map(|m| bottom + rail + m).filter(|m| *m < spring - rail).collect::<Vec<f64>>();
    let layout = head(crown - spring, width + 2.0 * half);
    let rings = middles(width / 2.0, rail, glass.height as f64);
    let spokes = ((std::f64::consts::PI * width / 2.0) / (glass.width as f64 + post)).round().max(2.0) as usize;
    let bar = |p: DVec3| {
        let at = DVec2::new(p.x, p.y);
        // the band, the sill and the bars of the lower part
        let mut nearest = stroke.eval(p).min(at.y - (bottom + rail));
        // Everything outside the opening is frame: the band's outer half,
        // and the cells past its outer face that the outline's sloped
        // pieces are fitted in. Measured by the band alone, a cell whose
        // middle lay just past the band's outer face was outside every bar,
        // and so glass: thin sloped pieces of glass lay on top of the frame
        // all round the arch (the user, 2026-11-19: "Some thin glass pieces
        // are placed outside the arch, on top").
        nearest = nearest.min(-fill.eval(at));
        if at.y < spring || layout == Head::Cathedral {
            nearest = nearest.min(from_nearest(&posts, at.x) - post / 2.0);
        }
        if at.y < spring {
            nearest = nearest.min(from_nearest(&rails, at.y) - rail / 2.0);
            // (the springing line itself, a rail across under the head)
            nearest = nearest.min((at.y - spring).abs() - rail / 2.0);
        } else {
            match layout {
                // a band of tracery inside the frame, following the arch a pane's height in
                Head::Cathedral => nearest = nearest.min((stroke.nearest(p).d - (half + glass.height as f64 + rail / 2.0)).abs() - rail / 2.0),
                Head::Radial => {
                    let q = at - DVec2::new(middle, spring);
                    let r = q.length();
                    nearest = nearest.min(from_nearest(&rings, r) - rail / 2.0);
                    // spokes, folded about the middle so that the head is its own mirror image
                    let step = std::f64::consts::PI / spokes as f64;
                    let angle = q.y.atan2(q.x.abs());
                    let off = angle - (angle / step).round() * step;
                    nearest = nearest.min(r * off.sin().abs() - post / 2.0);
                }
            }
        }
        nearest
    };
    // (swollen a little, as the round window's outline is, so that a cell exactly half in is kept)
    const SWELL: f64 = 0.15;
    let wall = |p: DVec3| stroke.eval(p).min(fill.eval(DVec2::new(p.x, p.y))) - SWELL;
    let roles = match face {
        None => outline_roles(flat, |p| plain(bar(p) > 0.0)),
        Some(subject) => {
            // the frame: the band and the sill, as in plain glass
            let framed = |p: DVec3| stroke.eval(p) <= 0.0 || p.y < bottom + rail;
            let pitch = (glass.piece + glass.lead) as f64;
            let key = |p: DVec3| quarry(p, middle, bottom, pitch);
            // (a Canvas: drawn over the whole box, the face being the fill inside the frame, as `face_box` has it)
            if painting(spec).is_some() {
                return windowed(spec, axis, flat, &wall, &stained_roles(glass, (painting(spec), threads, axis), flat, subject, None, stained::Outline::Arched, |p| fill.eval(DVec2::new(p.x, p.y)) < 0.0 && !framed(p), key, |k| hue::Hue::Piece(mirrored(k))));
            }
            // (the picture drawn on the box less the room it has past the band, the box a fill's outline has, so
            // that a picture laid out by its canvas's size, a Floral or a Grisaille one, is where it was: the face
            // is inside the fill, and the room is all frame; see `spec::band_room`)
            let room = crate::spec::band_room(spec);
            let canvas = Flat { min: [flat.min[0] + room, flat.min[1]], max: [flat.max[0] - room, flat.max[1] - room], ..flat };
            widened(canvas, flat, stained_roles(glass, (None, threads, axis), canvas, subject, stripes_of(spec), stained::Outline::Arched, |p| fill.eval(DVec2::new(p.x, p.y)) < 0.0 && !framed(p), key, |k| hue::Hue::Piece(mirrored(k))))
        }
    };
    windowed(spec, axis, flat, &wall, &roles)
}

/// Which quarry of a grid `pitch` apart a place is in, its columns
/// centred on `middle` and its rows counted up from `bottom`: the column
/// and the row, each moved up by 4096 to be whole, as one key.
pub(super) fn quarry(p: DVec3, middle: f64, bottom: f64, pitch: f64) -> u64 {
    let column = ((p.x - middle) / pitch + 0.5).floor() as i64 + 4096;
    let row = ((p.y - bottom) / pitch).floor() as i64 + 4096;
    (column as u64) << 32 | row as u64
}

/// The direction a stained form's stripes run, where it is striped.
pub(super) fn stripes_of(spec: &Spec) -> Option<Direction> {
    let glass = spec.glass.filter(Glass::stained)?;
    (pattern_used(spec) == Pattern::Striped).then_some(glass.direction)
}

/// A quarry's key (its column counted from the middle, and its row, each
/// moved up by 4096 to be whole) as its mirror image's: the column counted
/// out from the middle either way, so that quarries mirrored across the
/// middle are coloured alike.
pub(super) fn mirrored(k: u64) -> u64 {
    ((k >> 32) as i64 - 4096).unsigned_abs() << 32 | (k & 0xffff_ffff)
}

/// The middles of the cells of a flat outline's box, x fastest, as
/// [`Cell::over`] places them, each given its part by `part`.
pub(super) fn outline_roles(flat: Flat, part: impl Fn(DVec3) -> u8) -> Roles {
    let nu = (flat.max[0] - flat.min[0]).max(0) as usize;
    let nv = (flat.max[1] - flat.min[1]).max(0) as usize;
    let tint = (0..nu * nv).map(|i| fixed(part(DVec3::new((flat.min[0] + (i % nu) as i32) as f64 + 0.5, (flat.min[1] + (i / nu) as i32) as f64 + 0.5, 0.0)))).collect();
    Roles { tint, ridge: None, groups: None, tinted: Vec::new() }
}

/// The parts of a flat window's outline cells, x fastest, each with the
/// hue it follows (see [`hue`]); with its lead's own layer where it has one
/// ([`Ridge`]), and the parts of the picture its hues colour by group.
pub(super) struct Roles {
    pub(super) tint: Vec<Tint>,
    pub(super) ridge: Option<Ridge>,
    pub(super) groups: Option<(u64, Vec<palette::Group>)>,
    /// a Canvas's faces drawn from pictures (see [`Tinted`]), each with its
    /// pane, a slice of the depth from its low side (see
    /// [`faces::across`]); none for any other window
    pub(super) tinted: Vec<(Tinted, i32)>,
}

/// A flat outline pushed through a depth as a window: each cell of the
/// outline given its part by `roles` (see [`outline_roles`]) and fitted
/// against the window's `wall`, the outline. The frame (part [`FRAME`]) is
/// the whole depth, and the glass, in any other part, the middle slice of
/// it or the middle two of an even depth, so that the frame stands proud
/// of the glass on both faces. The cells' shapes do not depend on their
/// parts: every cell is fitted against the outline alone, so a stained
/// window's outline is the plain window's whatever its colours.
///
/// With a lead's own layer (`ridge`, see [`Ridge`]), a cell of the
/// picture's face is laid otherwise: in the glass slices the glass
/// [`Ridge`] says, and in the slices proud of it the lead and the stone
/// alone, fitted against the layer's smooth outline with `fit_volume`'s
/// shapes, so that a curve or a slope of lead is ramps and wedges
/// (stretched along a run of one slope by `Laid::finish`) and not a
/// staircase of cubes: the user, 2026-11-23, "ramps should be used to
/// smooth out diagonal lead which are currently staircases". Seen from
/// either face the glass shows through the open half of each wedge. No
/// two bricks share a cell: each cell of a slice is one brick or none.
///
/// A Canvas's faces drawn from pictures (`tinted`, see [`Tinted`]) are
/// each a pane, a single slice at its place in the depth, with each cell
/// the colour of its patch and the cuts laid as two ramps a run (see
/// [`Tinted::lay`]); the face's other slices are open, before, between and
/// behind the panes, as a box's inside is.
pub(super) fn windowed(spec: &Spec, axis: usize, flat: Flat, wall: &impl Fn(DVec3) -> f64, roles: &Roles) -> Option<Laid> {
    let mut laid = windowed_cells(spec, axis, flat, wall, roles)?;
    for (t, pane) in &roles.tinted {
        t.lay(&mut laid, axis, *pane as usize);
    }
    Some(laid)
}

/// [`windowed`]'s cells, before a picture's colours are given them.
fn windowed_cells(spec: &Spec, axis: usize, flat: Flat, wall: &impl Fn(DVec3) -> f64, roles: &Roles) -> Option<Laid> {
    let ridge = roles.ridge.as_ref();
    let depth = flat.depth.max(1);
    // (a Canvas's pictures are its panes, a slice each, whatever the depth: see `Tinted::lay`)
    let thick = if depth % 2 == 1 || !roles.tinted.is_empty() { 1 } else { 2.min(depth) };
    let from = (depth - thick) / 2;
    let panes: Vec<i32> = roles.tinted.iter().map(|t| t.1).collect();
    let faces = faces(spec);
    // (the lead's layer in each order of slices out from the glass: the `k`th slice out holds what lies more than
    // `(k - 1) / 2` cells inside the stone and lead, so a bar of stone as wide as its orders (half a cell more
    // each side for each) steps back half a cell each side at each slice out from the glass, laid as ramps where
    // the step is half a cell, and a line of lead, a cell wide, is in the first alone; see `orders`)
    let n = orders(flat.depth) as usize;
    // (each order's layer laid smooth on the lattice once, for every slice of it: see `snap`; a ramp only over
    // cells of the face, the rest of the box being the frame's)
    let (nu, nv) = ((flat.max[0] - flat.min[0]).max(0) as usize, (flat.max[1] - flat.min[1]).max(0) as usize);
    let smooth: Vec<snap::Snapped> = ridge.map_or_else(Vec::new, |r| (1..=n).map(|k| snap::Snapped::of(nu, nv, |x, y| r.picture.dark(x - r.at[0] as f64, y - r.at[1] as f64).map_or(1.0, |d| d + 0.5 * (k - 1) as f64), |c| r.face[c])).collect());
    let under = ridge.zip(smooth.first()).map(|(r, first)| r.under(first));
    let decide = |i: usize, cell: &Cell| {
        let layer = ridge.zip(under.as_ref()).filter(|(r, _)| r.face[i]).map(|(_, under)| (smooth.iter().map(|s| snapped_choice(s, i, axis)).collect::<Vec<_>>(), under[i]));
        (roles.tint[i], cell.against(wall, faces), layer)
    };
    // (in a slice that stands proud of the glass, a cell that is not frame is empty)
    let mut laid = pushed(axis, flat, spec.most_cells, decide, |(role, choice, layer), w| {
        let glass_slice = if panes.is_empty() { (from..from + thick).contains(&(w as i32)) } else { panes.contains(&(w as i32)) };
        // (how many slices out from the glass this one is, 1 the nearest)
        let out = if (w as i32) < from { from - w as i32 } else { w as i32 - from - thick + 1 };
        match layer {
            // (the glass under the lead's layer says nothing of its hue: see `stained::paint`)
            Some((_, part)) if glass_slice => choice.map(|c| (c, if *part == FRAME { fixed(FRAME) } else { (*part, hue::Hue::Unknown) })),
            Some((lead, _)) => lead[(out.max(1) as usize).min(n) - 1].map(|c| (c, fixed(FRAME))),
            None if glass_slice || role.0 == FRAME => choice.map(|c| (c, *role)),
            None => None,
        }
    })?;
    // (the layer's stretched ramps, in each slice proud of the glass, whose cells were left empty above)
    let (ua, va) = plane_axes(axis);
    for w in (0..depth).filter(|w| !(from..from + thick).contains(w)) {
        let out = if w < from { from - w } else { w - from - thick + 1 };
        let Some(layer) = smooth.get((out.max(1) as usize).min(n) - 1) else { continue };
        for ramp in &layer.ramps {
            let (mut min, mut ext) = ([0; 3], [1; 3]);
            (min[ua], min[va], min[axis]) = (ramp.low[0] as i32, ramp.low[1] as i32, w);
            (ext[ua], ext[va]) = (ramp.ext[0] as i32, ramp.ext[1] as i32);
            laid.extra.push((crate::shapes::CellBrick { mask: snap::across(ramp.corners, axis), special: crate::shapes::Special::NONE, min, ext }, FRAME));
        }
    }
    if let Some((seed, groups)) = &roles.groups {
        laid.hues.groups(*seed, groups);
    }
    Some(laid)
}

/// How many orders a window of `depth` slices has its tracery in: one
/// for each slice that stands proud of its glass on each side (the user,
/// 2026-11-23: "increasing thickness, for a stained glass window should
/// lead to a 'stepped' tracing", as the Protruded section of a tube is
/// flat bands each standing proud of the next). The glass is the middle
/// slice (two where the depth is even); a window 3 deep, the usual, has
/// one order and builds as before.
pub(crate) fn orders(depth: i32) -> u32 {
    let depth = depth.max(1);
    let thick = if depth % 2 == 1 { 1 } else { 2.min(depth) };
    ((depth - thick) / 2).max(1) as u32
}

/// The value of a cell of no tone (see [`Tinted`]): outside the face, or
/// not its glass.
pub(super) const NO_TONE: u32 = u32::MAX;

/// A Canvas as the layout draws it (see [`crate::canvas`]): the form, whose
/// faces' pictures and Detail it is drawn from; `None` for a form that is
/// no Canvas, whose faces are glass.
pub(super) type Painting<'a> = Option<&'a Spec>;

/// `spec`'s [`Painting`].
pub(super) fn painting(spec: &Spec) -> Painting<'_> {
    spec.canvas.map(|_| spec)
}

/// What a stained face is drawn as, on a box's face: pieces with lead
/// round each (its picture and its cells of lead). A Canvas box is laid by
/// `canvas_cube`.
pub(super) enum Drawing {
    Pieces(stained::Picture, Vec<bool>),
}

/// A face drawn from a picture, as it is laid: each cell's tone (its
/// patch, [`NO_TONE`] outside the face), each tone's colour, and the cuts
/// between patches, each with the tones of its two sides (see
/// [`crate::canvas::patches`]). Its glass is [`TINTED`], one part, and
/// each brick of it its tone's colour (`Built::tints`): a picture's
/// colours are its own, as many as it has, and not a palette's.
pub(super) struct Tinted {
    w: usize,
    pub(super) tone: Vec<u32>,
    pub(super) colours: Vec<[u8; 3]>,
    cuts: Vec<crate::snap::Cut>,
}

impl Tinted {
    /// The face `face` of the Canvas `spec`, laid on `canvas`: drawn from
    /// its picture ([`crate::canvas::faces::source_of`]) at the Canvas's
    /// Detail (see [`crate::canvas::picture::paint`]), or blank, one tone
    /// of [`crate::canvas::BLANK`], before it has one. A face that reads
    /// mirrored in its plane ([`Face::mirrored`]) is drawn on the canvas
    /// mirrored and then turned back, so that it reads the right way round
    /// from outside.
    pub(super) fn drawn(spec: &Spec, face: Face, canvas: &stained::Canvas, threads: Threads) -> Tinted {
        let how = spec.canvas.unwrap_or(crate::canvas::Canvas::DEFAULT);
        let (w, h) = (canvas.w, canvas.h);
        let flip = |inside: &[bool]| -> Vec<bool> { (0..w * h).map(|i| inside[(w - 1 - i % w) + w * (i / w)]).collect() };
        let mirrored = face.mirrored();
        let on = stained::Canvas { w, h, inside: if mirrored { flip(&canvas.inside) } else { canvas.inside.clone() }, outline: canvas.outline, size: canvas.size, orders: canvas.orders };
        let t = match crate::canvas::faces::source_of(spec, face) {
            Some(source) => Tinted::of(crate::canvas::picture::paint(source, &on, how, threads)),
            None => Tinted { w, tone: on.inside.iter().map(|&i| if i { 0 } else { NO_TONE }).collect(), colours: vec![crate::canvas::BLANK], cuts: Vec::new() },
        };
        if !mirrored {
            return t;
        }
        // (turned back across: each cell to its mirror image, each cut's box with it and its corner across)
        let tone = (0..w * h).map(|i| t.tone[(w - 1 - i % w) + w * (i / w)]).collect();
        let cuts = t.cuts.iter().map(|c| crate::snap::Cut { low: [w - c.low[0] - c.ext[0], c.low[1]], corner: c.corner ^ 1, ..*c }).collect();
        Tinted { w, tone, colours: t.colours, cuts }
    }

    /// A face's patches as tones: a tone a patch present on the face.
    pub(super) fn of(face: crate::canvas::patches::Patched) -> Tinted {
        Tinted { w: face.w, tone: face.tone, colours: face.colours, cuts: face.cuts }
    }

    /// Give the glass of `laid` (a flat outline pushed through its depth
    /// across `axis`, as [`pushed`] lays it) in the slice `pane` its tones,
    /// and cut its slants. The picture is that one slice, whatever the
    /// depth ([`faces::across`] places it).
    fn lay(&self, laid: &mut Laid, axis: usize, pane: usize) {
        let (ua, va) = plane_axes(axis);
        if laid.tone.is_empty() {
            laid.tone = vec![NO_TONE; laid.shape.len()];
        }
        let base = laid.tints.len() as u32;
        laid.tints.extend(&self.colours);
        for (i, &tone) in self.tone.iter().enumerate() {
            if tone == NO_TONE {
                continue;
            }
            let mut at = [0; 3];
            (at[ua], at[va], at[axis]) = (i % self.w, i / self.w, pane);
            let k = laid.index(at);
            if laid.part[k] == TINTED && laid.shape[k] != 0 {
                laid.tone[k] = base + tone;
            }
        }
        self.cut(laid, axis, base, pane);
    }

    /// Lay the cuts of a face whose picture is the slice `pane` across
    /// `axis` (its tones from `base` on in `laid.tints`): for a flat window
    /// and for each face of a box alike. Each cut's cells (one, or a run),
    /// whole cubes of the picture, are laid as two ramps stretched over the
    /// box of them, both in the pane and filling the box between them, each
    /// its patch's triangle of the box (see [`crate::snap::patches`]). The face stays flush:
    /// nothing stands proud of the pane or is set back from it. The user,
    /// 2026-11-24, of the ramps pixel80 laid one in the pane and the other
    /// in the slice in front: "I am seeing single ramps, often in a line,
    /// with gaps and the bricks supposed to fill them are placed 'behind'
    /// them". The two ramps share the run's box, one each side of its
    /// diagonal, as the two rings of a crease share a box (algorithm.md,
    /// 7.6): their solids meet only along the cut. A run whose cells are not
    /// whole picture (the frame's, an outline's sloped cells), or whose two
    /// sides are one tone, stays cubes.
    pub(super) fn cut(&self, laid: &mut Laid, axis: usize, base: u32, pane: usize) {
        let (ua, va) = plane_axes(axis);
        let index = |laid: &Laid, u: usize, v: usize| {
            let mut at = [0; 3];
            (at[ua], at[va], at[axis]) = (u, v, pane);
            laid.index(at)
        };
        // the brick of a run's side holding face corner `corner` (bit 0 high across, bit 1 high up): a ramp whose
        // missing edge, along the depth, is at the opposite corner, so that the ramps of `corner` and `corner ^ 3`
        // are the two halves of one box
        let wedge = |corner: u8| {
            let (cu, cv) = ((corner & 1) as usize, (corner >> 1 & 1) as usize);
            (0..8u8).filter(|b| (*b as usize >> ua & 1) != cu && (*b as usize >> va & 1) != cv).fold(CUBE, |m, b| m & !(1 << b))
        };
        for cut in &self.cuts {
            let tones = cut.sides;
            if tones[0] == tones[1] {
                continue;
            }
            let cells: Vec<(usize, usize)> = (0..cut.ext[1]).flat_map(|j| (0..cut.ext[0]).map(move |i| (cut.low[0] + i, cut.low[1] + j))).collect();
            let whole = cells.iter().all(|&(u, v)| {
                let k = index(laid, u, v);
                laid.shape[k] == CUBE && laid.part[k] == TINTED && laid.sampled.binary_search_by_key(&k, |s| s.0).is_err()
            });
            if !whole {
                continue;
            }
            for &(u, v) in &cells {
                let k = index(laid, u, v);
                (laid.shape[k], laid.tone[k]) = (0, NO_TONE);
            }
            let (mut min, mut ext) = ([0i32; 3], [0i32; 3]);
            (min[ua], min[va], min[axis]) = (cut.low[0] as i32, cut.low[1] as i32, pane as i32);
            (ext[ua], ext[va], ext[axis]) = (cut.ext[0] as i32, cut.ext[1] as i32, 1);
            for (side, corner) in [cut.corner, cut.corner ^ 3].into_iter().enumerate() {
                laid.made.push((CellBrick { mask: wedge(corner), special: crate::shapes::Special::NONE, min, ext }, base + tones[side]));
            }
        }
    }
}

/// A stained picture's lead as a layer of its own (see [`windowed`]):
/// the picture, whose [`stained::Picture::dark`] is the layer's outline;
/// which cells of the outline are its face; and each face cell's part in
/// the glass slices: its glass, a cell of lead too, and a cell of stone
/// the glass nearest it (see `stained::Picture::behind`). Laid, a cell the
/// layer in front covers whole is lead, and one it leaves partly open the
/// glass on the open side (see [`Ridge::under`]), so that what shows
/// through a wedge is glass and not a step of lead behind it, and a change
/// of colour is under the lead.
pub(super) struct Ridge {
    picture: stained::Picture,
    face: Vec<bool>,
    pub(super) glass: Vec<u8>,
    /// Where the picture's low corner is in the outline's box, in cells:
    /// nothing but where it was drawn on a part of the box (see [`widened`]).
    at: [i32; 2],
}

impl Ridge {
    /// The layer of `picture` (which has one) on the face `face`.
    pub(super) fn of(picture: stained::Picture, face: Vec<bool>) -> Ridge {
        let (w, h) = (picture.w, picture.h);
        let glass_at = |x: usize, y: usize| picture.colour_at(x, y).filter(|c| *c != 0);
        let glass = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let own = glass_at(x, y);
                if !face[i] {
                    return FRAME;
                }
                if let Some(c) = own {
                    return c;
                }
                // (stone: the glass nearest it, laid under the line, which shows where the layer in front leaves
                // part of the cell open: see `stained::Picture::behind`; else stone)
                match picture.behind.get(i) {
                    Some(&c) if c != 0 => c,
                    _ => FRAME,
                }
            })
            .collect();
        Ridge { picture, face, glass, at: [0, 0] }
    }

    /// Each cell's part in the glass slices under `first`, the layer laid in
    /// the slice nearest the glass (the widest; see [`windowed`]): lead
    /// where it covers the cell whole, and elsewhere glass, one colour over
    /// each opening of the layer: the cells whose open parts meet across a
    /// side the layer leaves open, coloured as most of their own glass is
    /// (a cell open whole counting twice a cell open in part; of two as
    /// many, the lower number, so that a window that is its own mirror
    /// image stays one). Seen from the front, each opening then shows one
    /// piece of glass and every change of colour is under the lead: the
    /// drawing's lines are moved onto the lattice by up to half a cell, so a
    /// cell's own glass, the colour at its middle, may lie on the other side
    /// of the line as laid, and where a line moved off a gap between two
    /// pieces, the two are seen as one.
    pub(super) fn under(&self, first: &snap::Snapped) -> Vec<u8> {
        let (nu, nv) = (first.nu, self.glass.len() / first.nu.max(1));
        let open = |i: usize| self.face[i] && first.open(i).is_some();
        let mut part = vec![u32::MAX; nu * nv];
        let mut under: Vec<u8> = (0..nu * nv).map(|i| if !self.face[i] { self.glass[i] } else { FRAME }).collect();
        let mut stack = Vec::new();
        for start in 0..nu * nv {
            if !open(start) || part[start] != u32::MAX {
                continue;
            }
            let id = start as u32;
            part[start] = id;
            stack.push(start);
            let mut cells = Vec::new();
            while let Some(i) = stack.pop() {
                cells.push(i);
                let (x, y) = (i % nu, i / nu);
                // (left, right, below, above; and the side the cell across has on its own part)
                for (side, (dx, dy), back) in [(0, (-1i64, 0i64), 1), (1, (1, 0), 0), (2, (0, -1), 3), (3, (0, 1), 2)] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx < 0 || ny < 0 || nx as usize >= nu || ny as usize >= nv {
                        continue;
                    }
                    let n = nx as usize + nu * ny as usize;
                    if part[n] == u32::MAX && open(n) && !first.covers(i, side) && !first.covers(n, back) {
                        part[n] = id;
                        stack.push(n);
                    }
                }
            }
            let mut votes = [0u32; 256];
            for &i in &cells {
                if self.glass[i] != FRAME {
                    votes[self.glass[i] as usize] += if first.open(i) == Some(true) { 2 } else { 1 };
                }
            }
            let best = (0..256).filter(|&c| votes[c] > 0).max_by_key(|&c| (votes[c], std::cmp::Reverse(c))).map_or(FRAME, |c| c as u8);
            for &i in &cells {
                under[i] = best;
            }
        }
        under
    }
}

/// The parts of a flat window's cells and its lead's layer, drawn on the
/// part `canvas` of its box, as the whole box `whole` has them: frame
/// outside `canvas`, and no face there. For an arched window, whose box
/// reaches past its band's outer half (see `spec::band_room`) while its
/// picture is drawn where it was before.
pub(super) fn widened(canvas: Flat, whole: Flat, Roles { tint: roles, ridge, groups, .. }: Roles) -> Roles {
    let (nu, nv) = ((whole.max[0] - whole.min[0]).max(0) as usize, (whole.max[1] - whole.min[1]).max(0) as usize);
    let (cu, cv) = ((canvas.max[0] - canvas.min[0]).max(0) as usize, (canvas.max[1] - canvas.min[1]).max(0) as usize);
    let at = [canvas.min[0] - whole.min[0], canvas.min[1] - whole.min[1]];
    // (each cell of the whole box, as the index of the canvas's cell it is, where it is one)
    let from = |i: usize| {
        let (x, y) = ((i % nu) as i32 - at[0], (i / nu) as i32 - at[1]);
        (x >= 0 && y >= 0 && (x as usize) < cu && (y as usize) < cv).then(|| x as usize + cu * y as usize)
    };
    let tint = (0..nu * nv).map(|i| from(i).map_or(fixed(FRAME), |j| roles[j])).collect();
    let ridge = ridge.map(|r| Ridge {
        face: (0..nu * nv).map(|i| from(i).is_some_and(|j| r.face[j])).collect(),
        glass: (0..nu * nv).map(|i| from(i).map_or(FRAME, |j| r.glass[j])).collect(),
        at: [r.at[0] + at[0], r.at[1] + at[1]],
        picture: r.picture,
    });
    Roles { tint, ridge, groups, tinted: Vec::new() }
}

thread_local! {
    /// The picture a build on this thread drew its stained face from,
    /// kept while [`face_picture`] asks for it (`Some(None)` until drawn).
    static FACE: std::cell::RefCell<Option<Option<FaceLayer>>> = const { std::cell::RefCell::new(None) };
}

/// The stained picture `spec`'s face is drawn from, as its build draws
/// it, or `None` where it has none: for the sketches beside a window's
/// bricks (`editor/examples/cathedral_sketches.rs`), so that a sketch is of
/// the very canvas the bricks are laid on and not one made to look like it.
pub fn face_picture(spec: &Spec) -> Option<stained::Picture> {
    face_layer(spec).map(|f| f.picture)
}

/// A stained window's face as its build draws it, with where it lies: the
/// picture's low corner in the window's plane (cells, across and up) and
/// the window's slices along its depth. For measuring the lead's layer as
/// built against the picture it was laid from (see [`super::jags`]).
#[derive(Clone)]
pub struct FaceLayer {
    pub picture: stained::Picture,
    pub low: [i32; 2],
    /// the first slice along the depth, and how many there are
    pub w0: i32,
    pub depth: i32,
}

/// [`face_picture`], with where the picture lies (see [`FaceLayer`]).
pub fn face_layer(spec: &Spec) -> Option<FaceLayer> {
    FACE.with(|f| *f.borrow_mut() = Some(None));
    let _ = crate::spec::build_with(spec, false, crate::par::Threads::ONE);
    FACE.with(|f| f.borrow_mut().take().flatten())
}

/// The parts of a stained flat window's outline cells (see
/// [`outline_roles`]): its frame where `face` says a cell is not on the
/// face, and on the face a [`stained::Picture`] of `subject`, lead round
/// each of its pieces. A picture is drawn by [`stained::paint`]; coloured
/// pieces are the patches of one `key` (from a cell's middle), each
/// coloured `colour` of its key.
///
/// Striped (`stripes`, its direction), the pieces are stripes a piece and a
/// lead apart, counted from the middle of the outline's box across and from
/// its bottom up (see [`stained::stripe`]), each its colour of the seed's
/// order, and `key` and `colour` are not asked.
///
/// A Canvas's face (`painting`, see [`painting`]) is [`TINTED`] with no
/// lead of its own, each cell its picture's colour (see [`Tinted`]), and
/// the frame round it.
pub(super) fn stained_roles(glass: Glass, (painting, threads, axis): (Painting, Threads, usize), flat: Flat, (subject, size): (Subject, i32), stripes: Option<Direction>, outline: stained::Outline, face: impl Fn(DVec3) -> bool, key: impl Fn(DVec3) -> u64, hue: impl Fn(u64) -> hue::Hue) -> Roles {
    let nu = (flat.max[0] - flat.min[0]).max(0) as usize;
    let nv = (flat.max[1] - flat.min[1]).max(0) as usize;
    let middle = |i: usize| DVec3::new((flat.min[0] + (i % nu) as i32) as f64 + 0.5, (flat.min[1] + (i / nu) as i32) as f64 + 0.5, 0.0);
    let inside: Vec<bool> = (0..nu * nv).map(|i| face(middle(i))).collect();
    if let Some(drawn) = painting {
        let tint = inside.iter().map(|&i| fixed(if i { TINTED } else { FRAME })).collect();
        // (each face across the depth its own pane, or one seen from both sides: see `faces::across`)
        let canvas = stained::Canvas { w: nu, h: nv, inside, outline, size, orders: orders(flat.depth) };
        let tinted = faces::across(axis, flat.depth).into_iter().map(|(face, pane)| (Tinted::drawn(drawn, face, &canvas, threads), pane)).collect();
        return Roles { tint, ridge: None, groups: None, tinted };
    }
    let picture = if stained::PICTURES.contains(&subject) {
        stained::paint(subject, &stained::Canvas { w: nu, h: nv, inside: inside.clone(), outline, size, orders: orders(flat.depth) }, &glass, glass.seed)
    } else if let Some(direction) = stripes {
        // (from the middle of the box across, and from its bottom, inside the cell of room `spec::planar` leaves)
        let origin = DVec2::new((flat.min[0] + flat.max[0]) as f64 / 2.0, (flat.min[1] + 1) as f64);
        let pitch = (glass.piece + glass.lead) as f64;
        let keys: Vec<Option<u64>> = (0..nu * nv).map(|i| inside[i].then(|| { let m = middle(i); stained::stripe(DVec2::new(m.x, m.y) - origin, direction, pitch, glass.seed) as u64 })).collect();
        stained::Picture::hued(nu, nv, &keys, |k| hue::Hue::Stripe { seed: glass.seed, k: k as i64 }, |h| hued(&glass, h).0)
    } else {
        let keys: Vec<Option<u64>> = (0..nu * nv).map(|i| inside[i].then(|| key(middle(i)))).collect();
        stained::Picture::hued(nu, nv, &keys, hue, |h| hued(&glass, h).0)
    };
    FACE.with(|f| if let Some(kept) = f.borrow_mut().as_mut() { *kept = Some(FaceLayer { picture: picture.clone(), low: flat.min, w0: flat.w0, depth: flat.depth }) });
    let lead = picture.lead(glass.lead);
    let tint = (0..nu * nv).map(|i| if lead[i] { fixed(FRAME) } else { picture.tint_at(i % nu, i / nu) }).collect();
    let groups = picture.groups.clone();
    // (a picture with a lead's own layer, the Cathedral's, comes with it, for `windowed` to lay)
    let ridge = picture.ridge.is_some().then(|| Ridge::of(picture, inside));
    Roles { tint, ridge, groups, tinted: Vec::new() }
}

/// A circle glazed as a round window, after the user's own: a rim round
/// its edge, a boss at its middle, rings between, and spokes from the
/// boss to the rim with the panes between them (see the module's notes).
///
/// The circle is the flat outline `spec::planar` made of it, a filled disc
/// or a ring, across `axis`, filling `flat`. The window's face is the
/// outline, and its depth the circle's Depth, at least [`LEAST_WINDOW`]:
/// the frame is the whole depth and the pane at the middle of it, as a
/// box's window is.
///
/// The rings are placed as a wall's rails are, from the boss (or a ring's
/// inner edge) to the rim, the glass's height apart. The spokes are posts,
/// a cross of four at the least, and between each pair of rings there are
/// as many as keep the panes about the glass's width round their outer
/// edge, doubled as often as that needs from the ring inside: so every
/// spoke runs on from the ring where it starts out to the rim, as a rose
/// window's tracery does, and the panes near the middle are not slivers.
///
/// In a slice of the depth that is the pane's, a cell is frame or glass by
/// its middle (see [`Cell::told`]); in a slice that stands proud of the
/// pane, it is frame or nothing. The rings and spokes run at every angle to
/// the grid, and their sides are steps of whole cells. The window's
/// outline, the outer edge of its rim (and the inner edge of a ring's), is
/// fitted with sloped shapes ([`Faces::Sloped`]), as the ring of the
/// user's round window is laid with wedges.
///
/// Stained, the rim is the frame, a lead's width and at least
/// [`CURVED_FRAME`] (it runs at every angle), so the window's outline is the
/// plain window's cell for cell; inside it the face is a picture where the
/// window is large enough (see [`subject_for`]), and otherwise coloured
/// pieces in rings and spokes as a rose window's, a boss at the middle, each
/// ring's pieces in two colours in turn. The lead between them is drawn
/// round each piece (see [`stained::Picture::lead`]), so a lead of 1 holds
/// at every angle, where a bar of 1 does not.
pub(super) fn circle(spec: &Spec, glass: Glass, region: &Region, axis: usize, flat: Flat, face: Option<(Subject, i32)>, threads: Threads) -> Option<Laid> {
    let (ua, va) = plane_axes(axis);
    let middle = *spec.points.first()?;
    let (post, rail) = (glass.post.max(CURVED_FRAME) as f64, glass.rail.max(CURVED_FRAME) as f64);
    // The middle as the outline has it. A band an even number of cells
    // wide is laid half a cell over towards the low side of both axes
    // (`spec::planar`), which no setting says: so the middle is whichever
    // of the point and the point moved so is the one the outline is the
    // mirror image of itself about.
    let point = DVec2::new(middle[ua], middle[va]);
    let reach = spec.radius * 0.7;
    let lopsided = |c: DVec2| (0..8).map(|k| f64::from(k) * std::f64::consts::FRAC_PI_4).map(|a| DVec2::from_angle(a) * reach).map(|d| (region.eval(c + d) - region.eval(c - d)).abs()).sum::<f64>();
    // The outline's box is laid about the outline's own middle, so its middle is that one of the two where it
    // is one of them; the one the outline is least lopsided about otherwise. Measured by the outline alone, a
    // polygon a little off the circle, the choice went the wrong way at some radii (40 among them): the rim, the
    // face and the picture on it lay half a cell off the outline's middle, the window not its own mirror image
    // (found measuring the Cathedral's symmetry, 2026-11-24).
    let boxed = DVec2::new((flat.min[0] + flat.max[0]) as f64 / 2.0, (flat.min[1] + flat.max[1]) as f64 / 2.0);
    let centre = [point, point - DVec2::splat(0.5)].into_iter().find(|c| *c == boxed).unwrap_or_else(|| [point, point - DVec2::splat(0.5)].into_iter().min_by(|a, b| lopsided(*a).total_cmp(&lopsided(*b))).unwrap_or(point));
    // A spoke along an axis of the face is a whole number of cells wide:
    // with its edges half way through a row of cells, the middles of those
    // cells lie on the spoke's edge, and whether each is kept turns on the
    // last digit of a sine (fitted with sloped pieces, as it first was, the
    // spoke had a seam down each side). So a window whose middle is a cell's middle has odd
    // spokes, and one whose middle is a lattice point even ones; a width
    // asked for that is not is made one wider. The user's own round window
    // has spokes one cell wide, about a cell's middle.
    let on_cell = (centre.x - centre.x.floor() - 0.5).abs() < 0.25;
    let post = if (post as i32 % 2 == 1) == on_cell { post } else { post + 1.0 };
    // an ellipse as the circle of its shorter radius, squashed to it
    let stretch = DVec2::new(spec.stretch[ua], spec.stretch[va]).max(DVec2::splat(0.05));
    let squash = DVec2::splat(stretch.min_element()) / stretch;
    let radius = spec.radius * stretch.min_element();
    let filled = matches!(region, Region::Fill(_));
    // the glazed part: from the boss (a disc) or the ring's inside edge, to its outside edge
    let boss = if filled { post.max(2.0) } else { 0.0 };
    let (inner, outer) = if filled { (boss, radius) } else { ((radius - spec.thick / 2.0).max(0.0), radius + spec.thick / 2.0) };
    let rings: Vec<f64> = middles(outer - inner, rail, glass.height as f64).into_iter().map(|m| inner + m).collect();
    // spokes between each ring and the next: a cross at the least, doubled to keep the panes about their width
    let mut spokes = Vec::with_capacity(rings.len());
    let mut count = 4usize;
    for k in 0..rings.len().saturating_sub(1) {
        // (doubled while the panes round the outside of this band would still be three quarters of their width or more)
        let round = std::f64::consts::TAU * rings[k + 1];
        while round / (2 * count) as f64 >= 0.75 * (glass.width as f64 + post) && count < 1024 {
            count *= 2;
        }
        spokes.push(count);
    }
    // How far a place is outside every bar. Measured from the middle and
    // not from the outline, whose edge is a polygon a little off the
    // circle; and the angle is taken in the quarter of the face the place
    // is in, folded over both axes: the spokes are a multiple of four from
    // the first axis, so this is the same, and a place and its mirror image
    // are then the same numbers to the last digit, where an angle measured
    // round the whole circle is not.
    let bar = |p: DVec3| {
        let q = ((DVec2::new(p.x, p.y) - centre) * squash).abs();
        let r = q.length();
        // the rim, round the window's edge (inside and out, for a ring), and the boss
        let mut nearest = (outer - r).min(if filled { f64::INFINITY } else { r - inner }) - rail;
        nearest = nearest.min(r - boss);
        nearest = nearest.min(from_nearest(&rings, r) - rail / 2.0);
        // the spokes of the band of rings the place is in
        let band = rings.partition_point(|m| *m <= r);
        if let Some(&count) = band.checked_sub(1).and_then(|b| spokes.get(b)) {
            let step = std::f64::consts::TAU / count as f64;
            let angle = q.y.atan2(q.x);
            let off = angle - (angle / step).round() * step;
            nearest = nearest.min(r * off.sin().abs() - post / 2.0);
        }
        nearest
    };
    // The outline pushed out by a little: a disc about a cell's middle with
    // a whole radius has its edge through the middle of the end cells of
    // the row at each of its four ends, and those cells, exactly half full,
    // were left out, a notch in the rim at each end. At 0.15 of a cell (the
    // least of `fit_round`'s swells, for the same reason) their middles are
    // inside and they are kept, as the plain disc keeps them.
    const SWELL: f64 = 0.15;
    // (a Canvas's alone: plain and stained round windows have the same tent, but are pinned as built, the user
    // having asked that Plain stay exactly so; see `plain_glass_is_unchanged`)
    let caps = if painting(spec).is_some() { level_caps(&|q| region.eval(q) - SWELL, centre, DVec2::splat(outer) / squash) } else { Vec::new() };
    let wall = |p: DVec3| capped(region.eval(DVec2::new(p.x, p.y)) - SWELL, DVec2::new(p.x, p.y), &caps);
    let roles = match face {
        None => outline_roles(flat, |p| plain(bar(p) > 0.0)),
        Some(subject) => {
            let rim = glass.lead.max(CURVED_FRAME) as f64;
            let polar = |p: DVec3| {
                let q = (DVec2::new(p.x, p.y) - centre) * squash;
                (q.length(), q.y.atan2(q.x).rem_euclid(std::f64::consts::TAU))
            };
            let rimmed = |p: DVec3| {
                let r = polar(p).0;
                (outer - r).min(if filled { f64::INFINITY } else { r - inner }) - rim <= 0.0
            };
            // Coloured pieces as every other window has them: a grid of quarries centred on the window and
            // coloured as their own mirror image across its middle. They were rings and spokes in two colours
            // in turn, a rose window's layout, which the user had removed (2026-11-24: the "rose that doesn't
            // look like a rose" in Geometric; the Cathedral subject draws a real rose window).
            let pitch = (glass.piece + glass.lead) as f64;
            let key = |p: DVec3| quarry(p, centre.x, centre.y - outer, pitch);
            stained_roles(glass, (painting(spec), threads, axis), flat, subject, stripes_of(spec), stained::Outline::Round, |p| region.eval(DVec2::new(p.x, p.y)) < 0.0 && !rimmed(p), key, |k| hue::Hue::Piece(mirrored(k)))
        }
    };
    windowed(spec, axis, flat, &wall, &roles)
}

/// A row of cells laid level at one of a round outline's four ends (see
/// [`level_caps`]): the cells `lo..hi` of the outline, made whole (`fill`)
/// or empty.
struct Cap {
    lo: DVec2,
    hi: DVec2,
    fill: bool,
}

/// The rows of cells laid level at the four ends of a round outline
/// (`wall`, negative inside, about `centre`, reaching about `reach` from
/// it along each axis).
///
/// At its four ends a circle runs level for several cells: at a radius of
/// 40 it falls a sixth of a cell over the seven cells about each end. Where
/// it crosses those cells part way, each cell fitted alone is best a ramp
/// (a level edge at 0.6 of a cell is 0.26 of the cell wrong as a ramp, 0.4
/// as a cube), the ramps either side of the end face opposite ways, and
/// `fit_volume::stretch_ramps` joins each side's into one: a tent a cell
/// high standing out of the rim, the spike seen at each compass point
/// (canvas93's pictures). A level edge is laid level instead: the row the
/// end crosses is whole where the edge crosses its cells' upper half (its
/// cells whose middles are inside, as [`circle`]'s swell keeps them), and
/// empty where it crosses their lower half (the cells the edge reaches
/// there), so that the rim ends in a flat run of cubes. Past the row's
/// cells the edge falls away, and is fitted as before.
fn level_caps(wall: &impl Fn(DVec2) -> f64, centre: DVec2, reach: DVec2) -> Vec<Cap> {
    let mut caps = Vec::with_capacity(4);
    for (a, s) in [(0usize, 1.0f64), (0, -1.0), (1, 1.0), (1, -1.0)] {
        let b = 1 - a;
        let at = |along: f64, across: f64| {
            let mut q = DVec2::ZERO;
            (q[a], q[b]) = (along, across);
            q
        };
        let inside = |along: f64, across: f64| wall(at(along, across)) < 0.0;
        // (the end along this way: where the edge crosses the axis, found by halving, from inside to out)
        let (mut t_in, mut t_out) = ((reach[a] - 2.0).max(0.0), reach[a] + 2.0);
        if !inside(centre[a] + s * t_in, centre[b]) || inside(centre[a] + s * t_out, centre[b]) {
            continue;
        }
        for _ in 0..40 {
            let mid = (t_in + t_out) / 2.0;
            if inside(centre[a] + s * mid, centre[b]) { t_in = mid } else { t_out = mid }
        }
        let end = centre[a] + s * t_in;
        // (the row of cells the end lies in, and how far into it the edge reaches from its inner side)
        let row = end.floor();
        let into = if s > 0.0 { end - row } else { row + 1.0 - end };
        let fill = into >= 0.5;
        // (whole: the cells whose middles are inside; empty: the cells the edge reaches, inside at the row's inner side)
        let probe = if fill { row + 0.5 } else if s > 0.0 { row } else { row + 1.0 };
        let first = centre[b].floor();
        if !inside(probe, first + 0.5) {
            continue;
        }
        let (mut low, mut high) = (first, first);
        while inside(probe, low - 0.5) {
            low -= 1.0;
        }
        while inside(probe, high + 1.5) {
            high += 1.0;
        }
        caps.push(Cap { lo: at(row, low), hi: at(row + 1.0, high + 1.0), fill });
    }
    caps
}

/// The outline `d` (negative inside) at `q`, with the rows of `caps` made
/// whole or empty.
fn capped(mut d: f64, q: DVec2, caps: &[Cap]) -> f64 {
    for cap in caps {
        // (how far outside the cap's box, negative inside: the sign is all a cell's fit reads near it)
        let out = (cap.lo - q).max(q - cap.hi).max_element();
        d = if cap.fill { d.min(out) } else { d.max(-out) };
    }
    d
}

/// A spline's filled outline glazed as a window: its edge a rim, a rail's
/// width (at least [`CURVED_FRAME`], since it runs at every angle), and
/// across the opening posts and rails as a box's face has them, posts the
/// pane's width apart and rails its height, from the middle of the
/// outline's box so that a symmetric outline is glazed symmetrically. The
/// frame is the window's whole depth, at least [`LEAST_WINDOW`], and the
/// pane at the middle of it, as a round window's is; the outline's own
/// edge is fitted with sloped shapes.
///
/// It is the arched window's glazing without an arch's head and springing,
/// which an outline drawn freely does not have. Stained, the rim is the
/// frame and the opening the face: a picture where it is large enough, and
/// otherwise a grid of quarries coloured as their own mirror image across
/// the outline's middle.
pub(super) fn outline(spec: &Spec, glass: Glass, fill: &Fill, axis: usize, flat: Flat, face: Option<(Subject, i32)>, threads: Threads) -> Option<Laid> {
    // (the outline's own box: `spec::planar`'s, less its cell of room on each side)
    let (left, right) = ((flat.min[0] + 1) as f64, (flat.max[0] - 1) as f64);
    let (bottom, top) = ((flat.min[1] + 1) as f64, (flat.max[1] - 1) as f64);
    let middle = (left + right) / 2.0;
    const SWELL: f64 = 0.15;
    let wall = |p: DVec3| fill.eval(DVec2::new(p.x, p.y)) - SWELL;
    let roles = match face {
        None => {
            let (post, rail) = (glass.post.max(LEAST_FRAME) as f64, glass.rail.max(LEAST_FRAME) as f64);
            let rim = glass.rail.max(CURVED_FRAME) as f64;
            let posts: Vec<f64> = middles(right - left, post, glass.width as f64).into_iter().map(|m| left + m).collect();
            let rails: Vec<f64> = middles(top - bottom, rail, glass.height as f64).into_iter().map(|m| bottom + m).collect();
            let bar = |p: DVec3| (fill.eval(DVec2::new(p.x, p.y)) + rim).min(from_nearest(&posts, p.x) - post / 2.0).min(from_nearest(&rails, p.y) - rail / 2.0);
            outline_roles(flat, |p| plain(bar(p) > 0.0))
        }
        Some(subject) => {
            let rim = glass.lead.max(CURVED_FRAME) as f64;
            let pitch = (glass.piece + glass.lead) as f64;
            let key = |p: DVec3| quarry(p, middle, bottom, pitch);
            stained_roles(glass, (painting(spec), threads, axis), flat, subject, stripes_of(spec), stained::Outline::Free, |p| fill.eval(DVec2::new(p.x, p.y)) < -rim, key, |k| hue::Hue::Piece(mirrored(k)))
        }
    };
    windowed(spec, axis, flat, &wall, &roles)
}
