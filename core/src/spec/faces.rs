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
    let opts = fit_planar::Opts { brick_cost: 0.0, max_ext: spec.max_ext, wedges: spec.wedges, threads };
    let laid_from = bricks.len();
    crate::pattern::lay_mosaic_on(&flat, mosaic, axis, low, high - low, &opts, &mut bricks, &mut shades);
    sink_back_face(mosaic, axis, low, high - low, laid_from, &mut bricks, &mut shades);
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

/// A solid box whose pattern has its mortar sunk, built as what such a
/// thing is: a core of mortar one cell in from every face, and over it a
/// shell one cell deep of the pattern's bricks or stones alone. Where the
/// pattern has mortar the shell has a gap, and the core shows through a
/// cell down. Returns whether the build was such a box and was rebuilt.
///
/// Laying the pattern through the box and again on each side gave every
/// face a pattern of its own: their courses and joints stopped at the
/// edges, and the mortar of one face ran on past an edge into the next.
/// The user asked for the mortar to be one cube (2026-11-18). With a
/// core, every face, edge and corner sinks its mortar by one rule, and
/// the core is a handful of bricks where the mortar's joints were
/// hundreds.
///
/// The six faces take the pattern on their whole area, the top and
/// bottom first: a cell on an edge or a corner is the first face's. The
/// sides start their courses at the same place, the box's lowest corner,
/// so a course of one side meets the same course round the corner.
pub(super) fn sunk_box(spec: &Spec, mosaic: &crate::pattern::Mosaic, built: &mut Built, threads: Threads) -> bool {
    // (a solid box: a hollow one or a frame keeps its faces as they were laid. Known by the form, since its bricks have had the mortar of a face cut out already.)
    if !mortar_sunk(mosaic) || spec.form != Form::Cube || !spec.fill || !spec.pulls.is_empty() {
        return false;
    }
    let Some((lo, hi)) = crate::shapes::bounds(&built.bricks) else { return false };
    let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
    // (and with room for a core)
    if size.iter().any(|v| *v < 3) {
        return false;
    }
    let limit = spec.max_ext.max(1);
    let (mut bricks, mut shades): (Vec<CellBrick>, Vec<u8>) = (Vec::new(), Vec::new());
    // the core, in as few bricks as the longest brick allows
    let pieces = |from: i32, to: i32| (from..to).step_by(limit as usize).map(move |at| (at, (to - at).min(limit)));
    for (z, d) in pieces(lo[2] + 1, hi[2] - 1) {
        for (y, h) in pieces(lo[1] + 1, hi[1] - 1) {
            for (x, w) in pieces(lo[0] + 1, hi[0] - 1) {
                bricks.push(CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, z], ext: [w, h, d] });
                shades.push(0);
            }
        }
    }
    // the shell: each face's pattern without its mortar, cut where a face before it has a cell
    let opts = fit_planar::Opts { brick_cost: 0.0, max_ext: spec.max_ext, wedges: spec.wedges, threads };
    let flat_pattern = crate::pattern::Mosaic { bevel: false, sunk: false, ..*mosaic };
    let mut taken: std::collections::HashSet<[i32; 3]> = std::collections::HashSet::new();
    for axis in [2, 0, 1] {
        let (ua, va) = plane_axes(axis);
        let flat: Vec<(i32, i32)> = (lo[va]..hi[va]).flat_map(|v| (lo[ua]..hi[ua]).map(move |u| (u, v))).collect();
        for layer in [hi[axis] - 1, lo[axis]] {
            let (mut face, mut colours) = (Vec::new(), Vec::new());
            crate::pattern::lay_mosaic_on(&flat, &flat_pattern, axis, layer, 1, &opts, &mut face, &mut colours);
            let mut this_face: Vec<[i32; 3]> = Vec::new();
            let mut loose: Vec<(CellBrick, u8)> = Vec::new();
            for (brick, colour) in face.into_iter().zip(colours) {
                if colour == 0 {
                    continue;
                }
                let cells: Vec<[i32; 3]> = brick.cells().collect();
                if !cells.iter().any(|cell| taken.contains(cell)) {
                    this_face.extend(cells);
                    bricks.push(brick);
                    shades.push(colour);
                } else if brick.mask == CUBE {
                    // (a brick running over an edge another face has: what of it is this face's own, a cell at a time, joined again below)
                    for cell in cells.into_iter().filter(|cell| !taken.contains(cell)) {
                        this_face.push(cell);
                        loose.push((CellBrick { special: Special::NONE, mask: CUBE, min: cell, ext: [1; 3] }, colour));
                    }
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
    if sunk_box(spec, mosaic, built, threads) {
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
    // if it were a side.)
    let through = (0..3).max_by_key(|k| built.bricks.iter().filter(|b| b.min[*k] == lo[*k] && b.ext[*k] >= (hi[*k] - lo[*k] - 1).max(1)).count()).unwrap_or(2);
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
    let sink = mortar_sunk(mosaic);
    for side in (0..3).filter(|k| *k != through) {
        let (ua, va) = match side {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        for outwards in [-1, 1] {
            let mut layers: std::collections::BTreeMap<i32, Vec<[i32; 3]>> = std::collections::BTreeMap::new();
            for brick in built.bricks.iter().filter(|b| b.mask == CUBE) {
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
    let opts = fit_planar::Opts { brick_cost: 0.0, max_ext: spec.max_ext, wedges: spec.wedges, threads };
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
