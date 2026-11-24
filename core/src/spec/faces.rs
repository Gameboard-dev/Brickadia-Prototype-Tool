//! The tile patterns laid on the flat faces of a form that is not flat
//! all over and on the sides of a box, and the sunk mortar of a box's
//! back face (moved out of `spec.rs` by concern, 2026-11-20).

use super::*;

/// Lay a form's pattern on whatever of it is flat, where the form is not
/// flat all over: a disc with a rounded rim, a band built as a round tube
/// that is broad enough to have a flat top. Does nothing to a build that
/// has its pattern already, or has none to lay.
///
/// A pattern is tiles pushed straight through the form, so it can be laid
/// wherever the form is whole bricks from one face to the other: there
/// the two faces are flat and level, and a tile pushed through shows on
/// both. Seen along each of the three axes in turn, a column of cells is
/// such a place if unsloped bricks fill it from the form's lowest cell to
/// its highest that way. The axis with the most such columns is the one
/// the pattern is laid along. The bricks of those columns are taken out
/// and the pattern laid in their place; a brick that lies partly in them
/// is cut down to the columns that are not. Everything else (the sloped
/// bricks of a rounded rim, and whatever is under or over them) is left
/// as it was fitted, in the pattern's ground colour.
///
/// A pattern wrapped onto a curved surface was built and taken out. The
/// form's bricks were kept as fitted and each given the pattern's colour
/// at its place on a sheet laid over the form. A sloped brick is one
/// colour, and a curved form's are large and stretched (a sphere's are
/// corner pieces 2 cells by 3 by 10, which cannot be cut smaller without
/// changing the surface), so a pattern's lines fell on brick edges that
/// do not follow them: saw teeth for courses of bricks on a dome,
/// fragments for a rug. Carrying the lines would need the surface cut
/// into bricks a cell across, which is many times the bricks and gives
/// up the smooth fit the sloped bricks are there for.
pub(super) fn pattern_flat_faces(spec: &Spec, built: &mut Built, threads: Threads) {
    let Some(mosaic) = &spec.mosaic else { return };
    if !built.shades.is_empty() || built.bricks.is_empty() {
        return;
    }
    // (fewer flat cells than this is a seam and not a face)
    const LEAST_FACE: usize = 16;
    let mut best: Option<(usize, i32, i32, Vec<(i32, i32)>)> = None;
    for axis in 0..3 {
        let (ua, va) = match axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        let low = built.bricks.iter().map(|b| b.min[axis]).min().unwrap_or(0);
        let high = built.bricks.iter().map(|b| b.min[axis] + b.ext[axis]).max().unwrap_or(0);
        // for each column: how many of its cells unsloped bricks fill, or `None` once a sloped brick is in it
        let mut columns: std::collections::HashMap<(i32, i32), Option<i32>> = std::collections::HashMap::new();
        for brick in &built.bricks {
            for v in brick.min[va]..brick.min[va] + brick.ext[va] {
                for u in brick.min[ua]..brick.min[ua] + brick.ext[ua] {
                    let filled = columns.entry((u, v)).or_insert(Some(0));
                    *filled = if brick.mask == CUBE { filled.map(|cells| cells + brick.ext[axis]) } else { None };
                }
            }
        }
        let mut flat: Vec<(i32, i32)> = columns.into_iter().filter(|(_, filled)| *filled == Some(high - low)).map(|(column, _)| column).collect();
        flat.sort_by_key(|(u, v)| (*v, *u));
        if flat.len() >= LEAST_FACE && best.as_ref().is_none_or(|(_, _, _, most)| flat.len() > most.len()) {
            best = Some((axis, low, high, flat));
        }
    }
    let Some((axis, low, high, flat)) = best else { return };
    let (ua, va) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let within: std::collections::HashSet<(i32, i32)> = flat.iter().copied().collect();
    let mut bricks: Vec<CellBrick> = Vec::with_capacity(built.bricks.len());
    for brick in &built.bricks {
        let columns = || (brick.min[va]..brick.min[va] + brick.ext[va]).flat_map(|v| (brick.min[ua]..brick.min[ua] + brick.ext[ua]).map(move |u| (u, v)));
        if !columns().any(|column| within.contains(&column)) {
            bricks.push(*brick);
            continue;
        }
        // (only an unsloped brick can lie in a flat column) what of it is in other columns stays, as rows of cells
        for v in brick.min[va]..brick.min[va] + brick.ext[va] {
            let mut run: Option<CellBrick> = None;
            for u in brick.min[ua]..brick.min[ua] + brick.ext[ua] {
                if within.contains(&(u, v)) {
                    bricks.extend(run.take());
                    continue;
                }
                run = Some(match run {
                    Some(mut row) => {
                        row.ext[ua] += 1;
                        row
                    }
                    None => {
                        let (mut min, mut ext) = (brick.min, brick.ext);
                        (min[ua], min[va], ext[ua], ext[va]) = (u, v, 1, 1);
                        CellBrick { special: Special::NONE, mask: CUBE, min, ext }
                    }
                });
            }
            bricks.extend(run);
        }
    }
    let mut shades = vec![0u8; bricks.len()];
    // (the threads are for the tiles drawn on each face, see `pattern::drawn`: finding the faces is done here, on one)
    let opts = fit_planar::Opts { max_ext: spec.max_ext, reach: spec.reach, threads };
    let laid_from = bricks.len();
    crate::pattern::lay_mosaic_on(&flat, mosaic, axis, low, high - low, &opts, &mut bricks, &mut shades);
    sink_back_face(mosaic, axis, low, high - low, laid_from, &mut bricks, &mut shades);
    bevel_back_face(mosaic, axis, low, high - low, laid_from, &mut bricks, &mut shades);
    (built.bricks, built.shades) = (bricks, shades);
}

/// Sink the mortar of the face opposite a pattern's top, as the laying
/// sinks it at the top (see [`mortar_sunk`]).
///
/// A pattern is tiles pushed through cells `w0..w0 + depth` along `axis`,
/// and the laying cuts its sunk mortar into the high end only. Where the
/// form is 3 or more deep (so a cell of mortar is left between the two
/// sunk faces), the pattern's own mortar bricks, those laid from
/// `laid_from` on in the ground colour 0, are cut a cell short at the low
/// end too. Not the form's other bricks of colour 0, a rounded rim among
/// them, which are no mortar. Called wherever a pattern is laid through a
/// form: a flat form's top (`pattern_flat_faces`) and a box or band's
/// layout (`fit`), which a cube takes.
pub(super) fn sink_back_face(mosaic: &crate::pattern::Mosaic, axis: usize, w0: i32, depth: i32, laid_from: usize, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) {
    if !mortar_sunk(mosaic) || depth < 3 {
        return;
    }
    let mut kept = 0;
    for n in 0..bricks.len() {
        let (mut brick, shade) = (bricks[n], shades[n]);
        if n >= laid_from && shade == 0 && brick.min[axis] == w0 && even_along(brick.mask, axis) {
            if brick.ext[axis] == 1 {
                continue;
            }
            (brick.min[axis], brick.ext[axis]) = (w0 + 1, brick.ext[axis] - 1);
        }
        (bricks[kept], shades[kept]) = (brick, shade);
        kept += 1;
    }
    bricks.truncate(kept);
    shades.truncate(kept);
}

/// Whether a pattern's mortar is sunk below its bricks or stones (see
/// `pattern::Mosaic::sunk`), which is cut into every face of a form and
/// not only its top: the user found a box with a sunk top and flat sides
/// half done (2026-11-18).
pub(super) fn mortar_sunk(mosaic: &crate::pattern::Mosaic) -> bool {
    mosaic.sunk && mosaic.mortar && matches!(crate::pattern::STYLES.get(mosaic.style).map(|s| s.name), Some("bricks" | "cobblestone"))
}

/// Whether a pattern's bricks are bevelled (see `pattern::Mosaic::bevel`):
/// bricks alone, and not where their mortar is sunk, which cuts the same
/// top cell. Cut into every flat face of a form, as sunk mortar is: the
/// user found the bevel on a box's top alone (2026-11-24: "'bevelled'
/// only makes sense for flat surfaces").
pub(super) fn bevelled(mosaic: &crate::pattern::Mosaic) -> bool {
    mosaic.bevel && !mortar_sunk(mosaic) && crate::pattern::STYLES.get(mosaic.style).is_some_and(|s| s.name == "bricks")
}

/// Bevel the face opposite a pattern's top, as the laying bevels the top
/// (see [`bevelled`]). The laying lays every brick a cell short of the top
/// and the top cell of each as its bevel; here, where the form is 3 or
/// more deep, the pattern's bricks from `laid_from` on that start at the
/// low end are cut a cell short there too, and the top cells are laid
/// again at the low end, turned over. The mortar is then a cell below
/// both faces, at the foot of both bevels.
pub(super) fn bevel_back_face(mosaic: &crate::pattern::Mosaic, axis: usize, w0: i32, depth: i32, laid_from: usize, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) {
    if !bevelled(mosaic) || depth < 3 {
        return;
    }
    let top = w0 + depth - 1;
    let mut turned: Vec<(CellBrick, u8)> = Vec::new();
    let mut kept = 0;
    for n in 0..bricks.len() {
        let (mut brick, shade) = (bricks[n], shades[n]);
        if n >= laid_from && brick.min[axis] == top && brick.ext[axis] == 1 {
            let mut under = brick;
            (under.min[axis], under.mask) = (w0, crate::shapes::mirror_mask(brick.mask, axis));
            turned.push((under, shade));
        } else if n >= laid_from && brick.min[axis] == w0 && even_along(brick.mask, axis) {
            if brick.ext[axis] == 1 {
                continue;
            }
            (brick.min[axis], brick.ext[axis]) = (w0 + 1, brick.ext[axis] - 1);
        }
        (bricks[kept], shades[kept]) = (brick, shade);
        kept += 1;
    }
    bricks.truncate(kept);
    shades.truncate(kept);
    for (brick, shade) in turned {
        bricks.push(brick);
        shades.push(shade);
    }
}

/// A box with a pattern, solid or hollow and closed, built as a core one
/// cell in from every face and over it a shell one cell deep, each of its
/// six faces laid with the pattern on its whole area. Returns whether the
/// build was such a box and was rebuilt.
///
/// What the shell is goes by the pattern's depth. Flat, it is the pattern
/// as it is, mortar and all, and the core is hidden. With the mortar sunk
/// (the user, 2026-11-18: the mortar to be one cube), it is the pattern's
/// bricks or stones alone, and the core shows through a cell down where
/// the pattern has mortar. Bevelled, it is the bevelled top cells of the
/// bricks alone, so that every face is bevelled as the top was and the
/// mortar is the core, a cell down at the foot of each bevel (the user,
/// 2026-11-24).
///
/// The pattern was laid through the box and again on each of its sides,
/// one cell deep and a cell short of the top and the bottom. Through the
/// box, a tile cut along its diagonal is two sloped bricks the box's whole
/// height, and on a side, where it is open to the air, a side's pattern
/// cannot be laid over a sloped brick: cobblestone without its mortar,
/// whose stones meet in cut tiles all over, had long thin bricks running
/// from the top of each side to the bottom (the user, 2026-11-24). Its top
/// alone was bevelled, and the bottom was the top seen from underneath.
///
/// The six faces take the pattern on their whole area, the top and
/// bottom first: a cell on an edge or a corner is the first face's. All
/// six start their pattern at the same place, the box's lowest corner, so
/// a course of one side meets the same course round the corner. Each face
/// is laid as a flat form's outline is (`pattern::lay_mosaic`), so that a
/// medallion or a rug has its plain border on every face.
pub(super) fn shell_box(spec: &Spec, mosaic: &crate::pattern::Mosaic, built: &mut Built, threads: Threads) -> bool {
    // (a box, known by the form: a pulled one is not a box any more)
    if spec.form != Form::Cube || !spec.pulls.is_empty() {
        return false;
    }
    let Some((lo, hi)) = crate::shapes::bounds(&built.bricks) else { return false };
    let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
    // (and with room for a core)
    if size.iter().any(|v| *v < 3) {
        return false;
    }
    let (sunk, bevel) = (mortar_sunk(mosaic), bevelled(mosaic));
    // Solid, or hollow and closed all round (see `box_hollow`). A frame,
    // open through its shortest length, keeps its faces as they were laid: its
    // two faces with the opening are no rectangles. A closed box's walls
    // were laid with the pattern pushed through one pair of them, so that
    // pair's faces were plain over the hollow, a square of ground colour in
    // the middle of each, which the shell covers. (A wall of one cell is
    // the shell alone, and has no core for sunk mortar or the foot of a
    // bevel to show: such a box keeps its faces as they were laid.)
    let Ok(hollow) = box_hollow(spec, size) else { return false };
    if hollow.is_some_and(|wall| (sunk || bevel) && wall < 2) {
        return false;
    }
    let limit = spec.max_ext.max(1);
    let (mut bricks, mut shades): (Vec<CellBrick>, Vec<u8>) = (Vec::new(), Vec::new());
    // Bricks and cobblestone run on round the box's corners (see
    // `pattern::wrap_box`); upright courses, the other styles and a box too
    // small for a brick at each end of a side keep the faces laid apart.
    if crate::pattern::wrap_box(lo, hi, hollow, mosaic, limit, &mut bricks, &mut shades) {
        (built.bricks, built.shades) = (bricks, shades);
        return true;
    }
    box_core(lo, hi, 1, hollow, limit, &mut bricks, &mut shades);
    // the shell: each face's pattern, cut where a face before it has a cell
    let opts = fit_planar::Opts { max_ext: spec.max_ext, reach: spec.reach, threads };
    // (sunk mortar is the pattern laid flat without its mortar; a bevel is laid two deep, for its top cells)
    let laid = if sunk { crate::pattern::Mosaic { bevel: false, sunk: false, ..*mosaic } } else { *mosaic };
    let mut taken: std::collections::HashSet<[i32; 3]> = std::collections::HashSet::new();
    for axis in [2, 0, 1] {
        let (ua, va) = plane_axes(axis);
        let (u, v) = ((lo[ua] as f64, hi[ua] as f64), (lo[va] as f64, hi[va] as f64));
        let face = |p: DVec2| (u.0 - p.x).max(p.x - u.1).max(v.0 - p.y).max(p.y - v.1);
        let (min, max) = ([lo[ua] - 1, lo[va] - 1], [hi[ua] + 1, hi[va] + 1]);
        for (layer, outwards) in [(hi[axis] - 1, 1), (lo[axis], -1)] {
            let (mut face_bricks, mut colours) = (Vec::new(), Vec::new());
            // (a bevel's top cells are laid on the layer behind the face and kept alone; laid looking the low way, they are turned over after)
            let w0 = if bevel && outwards > 0 { layer - 1 } else { layer };
            crate::pattern::lay_mosaic(&face, &laid, axis, min, max, w0, if bevel { 2 } else { 1 }, &opts, &mut face_bricks, &mut colours);
            let mut this_face: Vec<[i32; 3]> = Vec::new();
            let mut loose: Vec<(CellBrick, u8)> = Vec::new();
            for (mut brick, colour) in face_bricks.into_iter().zip(colours) {
                if bevel {
                    if brick.min[axis] != w0 + 1 {
                        continue;
                    }
                    if outwards < 0 {
                        (brick.min[axis], brick.mask) = (layer, crate::shapes::mirror_mask(brick.mask, axis));
                    }
                } else if sunk && colour == 0 {
                    continue;
                }
                let cells: Vec<[i32; 3]> = brick.cells().collect();
                if !cells.iter().any(|cell| taken.contains(cell)) {
                    this_face.extend(cells);
                    bricks.push(brick);
                    shades.push(colour);
                    continue;
                }
                // A brick running over an edge another face has: what of
                // it is this face's own, a cell at a time, joined again
                // below. Every brick of a face is one cell deep and the
                // same shape all along whatever way it is longer than a
                // cell (a block, a tile cut in two, a bevel's slope along
                // a side), so its cells are each the same shape.
                for cell in cells.into_iter().filter(|cell| !taken.contains(cell)) {
                    this_face.push(cell);
                    loose.push((CellBrick { special: Special::NONE, mask: brick.mask, min: cell, ext: [1; 3] }, colour));
                }
            }
            for (brick, colour) in crate::pattern::joined(loose, limit) {
                bricks.push(brick);
                shades.push(colour);
            }
            taken.extend(this_face);
        }
    }
    (built.bricks, built.shades) = (bricks, shades);
    true
}

/// The core of a box of cells `lo..hi` under a shell `inset` deep: the
/// box `inset` in from every face, less the hollow `wall` in from every
/// face where it is hollow, in as few bricks as the longest brick
/// (`limit`) allows, in the ground colour 0.
fn box_core(lo: [i32; 3], hi: [i32; 3], inset: i32, hollow: Option<i32>, limit: i32, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) {
    let pieces = |from: i32, to: i32| (from..to).step_by(limit as usize).map(move |at| (at, (to - at).min(limit)));
    let mut block = |from: [i32; 3], to: [i32; 3]| {
        for (z, d) in pieces(from[2], to[2]) {
            for (y, h) in pieces(from[1], to[1]) {
                for (x, w) in pieces(from[0], to[0]) {
                    bricks.push(CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, z], ext: [w, h, d] });
                    shades.push(0);
                }
            }
        }
    };
    let (inner_lo, inner_hi) = (lo.map(|v| v + inset), hi.map(|v| v - inset));
    let Some(wall) = hollow else {
        block(inner_lo, inner_hi);
        return;
    };
    // (the hollow's faces, and the core's walls: floor and lid across z, then the x walls between them, then the y walls between those)
    let (h_lo, h_hi) = (lo.map(|v| v + wall), hi.map(|v| v - wall));
    block(inner_lo, [inner_hi[0], inner_hi[1], h_lo[2]]);
    block([inner_lo[0], inner_lo[1], h_hi[2]], inner_hi);
    block([inner_lo[0], inner_lo[1], h_lo[2]], [h_lo[0], inner_hi[1], h_hi[2]]);
    block([h_hi[0], inner_lo[1], h_lo[2]], [inner_hi[0], inner_hi[1], h_hi[2]]);
    block([h_lo[0], inner_lo[1], h_lo[2]], [h_hi[0], h_lo[1], h_hi[2]]);
    block([h_lo[0], h_hi[1], h_lo[2]], [h_hi[0], inner_hi[1], h_hi[2]]);
}

/// Whether a box is hollow, as `cube::cube` builds it from its sizes
/// (cells along each axis): `Some(wall)` for one hollow and closed all
/// round, `None` for a solid one, and `Err(())` for a frame, hollow right
/// through its shortest length. Hollow where two walls are shorter than
/// the box's middle length, closed where they are shorter than its
/// shortest too.
fn box_hollow(spec: &Spec, size: [i32; 3]) -> Result<Option<i32>, ()> {
    let wall = spec.thick.round().max(1.0) as i32;
    let mut sorted = size;
    sorted.sort_unstable();
    if spec.fill || 2 * wall >= sorted[1] {
        Ok(None)
    } else if 2 * wall < sorted[0] {
        Ok(Some(wall))
    } else {
        Err(())
    }
}

/// A box with stepping stones, solid or hollow and closed: stones over
/// all six faces, each a stone's depth (see
/// `pattern::box_stone_depth`) over a core, the stones running on round
/// the edges (see `pattern::lay_box_stones`). The bricks, their numbers,
/// and the volume and the volume amiss; `None` for any other form, which
/// lays its stones through it as a path's are.
///
/// The user, 2026-11-24: on a cube the stones were "set ... with depth
/// from the top face to the bottom", as a path's stones are pushed
/// through a floor, and the sides showed their ends. Where the box is too
/// thin for a stone's depth on both faces and a core between, or its
/// hollow walls too thin for a core, it is laid that way still: a floor a
/// few cells deep is a path.
pub(super) fn stones_box(spec: &Spec, threads: Threads) -> Option<(Vec<CellBrick>, Vec<u8>, f64, f64)> {
    let stones = spec.stones.as_ref()?;
    if spec.form != Form::Cube || !spec.pulls.is_empty() || spec.points.is_empty() {
        return None;
    }
    let sides = cube_sides(spec, spec.points[0]);
    let (lo, hi) = (sides.map(|s| s.0 as i32), sides.map(|s| s.1 as i32));
    let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
    let depth = crate::pattern::box_stone_depth(stones);
    let hollow = box_hollow(spec, size).ok()?;
    if size.iter().any(|s| *s <= 2 * depth + 1) || hollow.is_some_and(|wall| wall <= depth) {
        return None;
    }
    let (mut bricks, mut shades) = (Vec::new(), Vec::new());
    box_core(lo, hi, depth, hollow, spec.max_ext.max(1), &mut bricks, &mut shades);
    let core: f64 = bricks.iter().map(|b| b.ext.iter().map(|e| *e as f64).product::<f64>()).sum();
    let opts = fit_planar::Opts { max_ext: spec.max_ext, reach: spec.reach, threads };
    let fit = crate::pattern::lay_box_stones(lo, hi, depth, stones, &opts, &mut bricks, &mut shades);
    Some((bricks, shades, core + fit.solid * depth as f64, fit.error * depth as f64))
}

/// Whether a brick's shape is the same all along `axis`: a box, or a
/// piece whose slope lies across the axis. Such a brick can be made a
/// cell shorter along the axis and still be the same shape.
pub(super) fn even_along(mask: u8, axis: usize) -> bool {
    (0..8u8).all(|c| (mask >> c & 1) == (mask >> (c ^ (1 << axis)) & 1))
}

/// Lay a patterned form's pattern on its flat sides too.
///
/// A pattern is tiles pushed through a form one way, so it shows on the
/// two faces across that way and, on the form's sides, only as the tiles'
/// ends: stripes. On a floor a cell or two deep that is all a side is.
/// On a box with some height the sides are faces of their own, and want
/// the pattern as much as the top does.
///
/// So where the form's outermost layer of cells, either of the other two
/// ways, is whole bricks open to the air over at least half the form's
/// length each way (and four cells at the least), that layer is taken off
/// and the pattern laid there in its place, one cell deep, seen from that
/// side. A box has four such sides. A disc has none: its rim is a curve,
/// and the short flat steps a curve is built of are not faces. The top and
/// bottom cells of the form are left to the pattern that runs through
/// it, so that the top face's own edge is not overwritten by a side's.
/// A cell in a corner, open two ways, goes to whichever side is taken
/// first.
///
/// Which cells are open is asked of a grid of every cell the form fills,
/// one bit apiece: a brick's neighbours are not otherwise to be found
/// without searching every other brick. A form too large for such a grid
/// to be reasonable keeps its sides as they are.
pub(super) fn pattern_side_faces(spec: &Spec, built: &mut Built, threads: Threads) {
    let Some(mosaic) = &spec.mosaic else { return };
    if built.shades.len() != built.bricks.len() || built.bricks.is_empty() {
        return;
    }
    if shell_box(spec, mosaic, built, threads) {
        return;
    }
    // the least a side must be each way to be a face, and the most cells a form may fill for its sides to be looked for
    const LEAST_SIDE: i32 = 4;
    const MOST_CELLS: i64 = 1 << 26;
    // (`else` cannot be taken: there are bricks, as asked above)
    let Some((lo, hi)) = crate::shapes::bounds(&built.bricks) else { return };
    let size = [0, 1, 2].map(|k| (hi[k] - lo[k]) as i64);
    if size.iter().product::<i64>() > MOST_CELLS {
        return;
    }
    // The way the pattern runs through the form: the way most of its
    // bricks run from one face to the other, or to a cell short of the
    // other, as the bricks under a bevelled top do. (Counting only those
    // that ran the whole way, a wall of bevelled bricks had none, some
    // other way was taken, and the wall's own face was patterned over as
    // if it were a side. Since the back face is bevelled too, the bricks
    // under the bevels stop a cell short of both faces.)
    let through = (0..3).max_by_key(|k| built.bricks.iter().filter(|b| b.min[*k] <= lo[*k] + 1 && b.min[*k] + b.ext[*k] >= hi[*k] - 1 && b.ext[*k] >= (hi[*k] - lo[*k] - 2).max(1)).count()).unwrap_or(2);
    if hi[through] - lo[through] < LEAST_SIDE + 2 {
        return;
    }
    let at = |cell: [i32; 3]| (0..3).all(|k| cell[k] >= lo[k] && cell[k] < hi[k]).then(|| (((cell[2] - lo[2]) as i64 * size[1] + (cell[1] - lo[1]) as i64) * size[0] + (cell[0] - lo[0]) as i64) as usize);
    let cells_of = |min: [i32; 3], ext: [i32; 3]| (0..ext[2]).flat_map(move |z| (0..ext[1]).flat_map(move |y| (0..ext[0]).map(move |x| [min[0] + x, min[1] + y, min[2] + z])));
    let mut filled = vec![false; size.iter().product::<i64>() as usize];
    for brick in &built.bricks {
        for cell in cells_of(brick.min, brick.ext) {
            filled[at(cell).unwrap()] = true;
        }
    }
    // the faces: which way each looks, the layer of cells it is, and its cells
    let mut claimed = vec![false; filled.len()];
    // which way each face looks (-1 or 1), and whether it is laid two cells deep, for sunk mortar
    let mut faces: Vec<(usize, i32, Vec<(i32, i32)>, i32, bool)> = Vec::new();
    // (sunk mortar and a bevel each need a second layer behind the face)
    let sink = mortar_sunk(mosaic) || bevelled(mosaic);
    // The tiles cut along a diagonal that run through the form: two sloped
    // bricks a cell across, sharing their cells. On a side they are as much
    // the face as whole bricks are, and are cut to what the face leaves of
    // them (below). Left, each showed on the side as a line of its colour a
    // cell wide from the top of the form to the bottom: on cobblestone
    // without mortar, whose stones meet in cut tiles, a side had several
    // (the user, 2026-11-24).
    let (ta, tb) = plane_axes(through);
    let mut columns: std::collections::HashMap<([i32; 3], [i32; 3]), u8> = std::collections::HashMap::new();
    for brick in built.bricks.iter().filter(|b| b.mask != CUBE && b.special.is_none() && b.ext[ta] == 1 && b.ext[tb] == 1 && even_along(b.mask, through)) {
        *columns.entry((brick.min, brick.ext)).or_default() += 1;
    }
    let halved = |brick: &CellBrick| brick.mask != CUBE && columns.get(&(brick.min, brick.ext)) == Some(&2);
    for side in (0..3).filter(|k| *k != through) {
        let (ua, va) = match side {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        for outwards in [-1, 1] {
            let mut layers: std::collections::BTreeMap<i32, Vec<[i32; 3]>> = std::collections::BTreeMap::new();
            for brick in built.bricks.iter().filter(|b| b.mask == CUBE || halved(b)) {
                let layer = if outwards < 0 { brick.min[side] } else { brick.min[side] + brick.ext[side] - 1 };
                let (mut min, mut ext) = (brick.min, brick.ext);
                (min[side], ext[side]) = (layer, 1);
                for cell in cells_of(min, ext).filter(|cell| cell[through] > lo[through] && cell[through] < hi[through] - 1) {
                    let mut beyond = cell;
                    beyond[side] += outwards;
                    if at(beyond).is_none_or(|k| !filled[k]) && !claimed[at(cell).unwrap()] {
                        layers.entry(layer).or_default().push(cell);
                    }
                }
            }
            for (layer, cells) in layers {
                let span = |k: usize| cells.iter().map(|cell| cell[k]).max().unwrap() - cells.iter().map(|cell| cell[k]).min().unwrap() + 1;
                // A side of the form, and not a step of a curve: it is the
                // form's outermost layer that way, and runs at least half
                // the form's length each way across it. The rim of a disc
                // is steps a few cells long, each flat and open to the
                // air, and a patch of pattern on every one made a curve
                // into a patchwork.
                let outermost = layer == if outwards < 0 { lo[side] } else { hi[side] - 1 };
                let broad = |k: usize| span(k) >= LEAST_SIDE && 2 * span(k) >= hi[k] - lo[k];
                if !outermost || !broad(ua) || !broad(va) {
                    continue;
                }
                for cell in &cells {
                    claimed[at(*cell).unwrap()] = true;
                }
                // Sunk mortar needs a second layer behind the face, for the
                // mortar to keep a cell of while the bricks keep two. Taken
                // only where the whole of it is there and no other face has
                // it (a corner), or the face is laid one cell deep and flat.
                let inner = |cell: &[i32; 3]| {
                    let mut behind = *cell;
                    behind[side] -= outwards;
                    behind
                };
                let deep = sink && cells.iter().all(|cell| at(inner(cell)).is_some_and(|k| filled[k] && !claimed[k]));
                if deep {
                    for cell in &cells {
                        claimed[at(inner(cell)).unwrap()] = true;
                    }
                }
                let mut flat: Vec<(i32, i32)> = cells.iter().map(|cell| (cell[ua], cell[va])).collect();
                flat.sort_by_key(|(u, v)| (*v, *u));
                // (a cut tile's cells come once from each of its two halves)
                flat.dedup();
                faces.push((side, layer, flat, outwards, deep));
            }
        }
    }
    if faces.is_empty() {
        return;
    }
    // Every whole brick gives up its cells that are part of a face. Such a
    // cell is in one of the brick's six outer layers (it is open to the
    // air one way), so the brick is peeled a layer at a time, each layer
    // that holds any: the rest of that layer stays as loose cells, to be
    // joined up again, and what is left of the brick stays one brick.
    let (mut bricks, mut shades): (Vec<CellBrick>, Vec<u8>) = (Vec::with_capacity(built.bricks.len()), Vec::with_capacity(built.bricks.len()));
    let mut loose: Vec<(CellBrick, u8)> = Vec::new();
    for (brick, shade) in built.bricks.iter().zip(&built.shades) {
        // (half of a cut tile through the form keeps the runs of its cells no face has, the same shape)
        if halved(brick) {
            let mut run: Option<CellBrick> = None;
            for cell in cells_of(brick.min, brick.ext) {
                if claimed[at(cell).unwrap()] {
                    if let Some(kept) = run.take() {
                        bricks.push(kept);
                        shades.push(*shade);
                    }
                    continue;
                }
                match &mut run {
                    Some(kept) => kept.ext[through] += 1,
                    None => run = Some(CellBrick { special: Special::NONE, mask: brick.mask, min: cell, ext: [1; 3] }),
                }
            }
            if let Some(kept) = run {
                bricks.push(kept);
                shades.push(*shade);
            }
            continue;
        }
        let (mut min, mut ext) = (brick.min, brick.ext);
        // (again while it still holds any: a face laid two cells deep claims a second layer, which is a brick's outer layer only once the first is gone)
        let mut peeled = brick.mask == CUBE;
        while peeled {
            peeled = false;
            for k in 0..3 {
                for far in [false, true] {
                    if ext.contains(&0) {
                        continue;
                    }
                    let (mut from, mut span) = (min, ext);
                    (from[k], span[k]) = (if far { min[k] + ext[k] - 1 } else { min[k] }, 1);
                    if !cells_of(from, span).any(|cell| claimed[at(cell).unwrap()]) {
                        continue;
                    }
                    loose.extend(cells_of(from, span).filter(|cell| !claimed[at(*cell).unwrap()]).map(|cell| (CellBrick { special: Special::NONE, mask: CUBE, min: cell, ext: [1; 3] }, *shade)));
                    ext[k] -= 1;
                    if !far {
                        min[k] += 1;
                    }
                    peeled = true;
                }
            }
        }
        if !ext.contains(&0) {
            bricks.push(CellBrick { special: Special::NONE, mask: brick.mask, min, ext });
            shades.push(*shade);
        }
    }
    for (brick, shade) in crate::pattern::joined(loose, spec.max_ext.max(1)) {
        bricks.push(brick);
        shades.push(shade);
    }
    // (the threads are for the tiles drawn on each face, see `pattern::drawn`: finding the faces is done here, on one)
    let opts = fit_planar::Opts { max_ext: spec.max_ext, reach: spec.reach, threads };
    for (side, layer, flat, outwards, deep) in &faces {
        if !deep {
            crate::pattern::lay_mosaic_on(flat, mosaic, *side, *layer, 1, &opts, &mut bricks, &mut shades);
            continue;
        }
        // Two cells deep, its top (where the mortar is sunk) the layer open
        // to the air. The laying cuts into the high side of what it lays,
        // so a face looking the low way is laid and then turned over along
        // its axis, about the middle of its two layers.
        let w0 = if *outwards > 0 { layer - 1 } else { *layer };
        let from = bricks.len();
        crate::pattern::lay_mosaic_on(flat, mosaic, *side, w0, 2, &opts, &mut bricks, &mut shades);
        if *outwards < 0 {
            for brick in &mut bricks[from..] {
                brick.min[*side] = 2 * w0 + 2 - (brick.min[*side] + brick.ext[*side]);
                brick.mask = crate::shapes::mirror_mask(brick.mask, *side);
            }
        }
    }
    (built.bricks, built.shades) = (bricks, shades);
}
