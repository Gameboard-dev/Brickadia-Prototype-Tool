//! A curved band in bricks or cobbles laid as a wall: in straight segments,
//! each on a grid turned to it (see [`crate::curved`]), in place of the band
//! fitted with sloped bricks on the form's grid and patterned on its flat
//! faces alone.
//!
//! ## Which bands
//!
//! A band whose curve lies in a plane of the grid and whose faces are the
//! wall's: an arc, a circle's ring, an arch's band or a spline's, not a
//! round tube (curved all round, which straight bricks cannot follow), not
//! filled (a floor, with nothing to bend round), not glazed, hedge or a
//! Canvas. A band lying on the ground is a wall only where it stands at
//! least as tall as it is thick; lower, it is a path, and keeps the floor's
//! pattern on its top (`pattern_flat_faces`). A band standing upright (an
//! arch, a spline drawn in an upright plane, a circle facing sideways) is a
//! wall where it is at least as thick as one brick or stone is long
//! (`piece_length`), and is laid in voussoirs, a brick or stone to each
//! segment in one ring or more (`curved::arch`; round 2 laid it as a wall
//! along its curve, and each segment showed on its front as one slab). A
//! thinner one keeps the fit on its own grid, its front showing the
//! pattern in courses: there a segment would be a flat slab a brick long,
//! which the user found worse (2026-11-25, on a 6 thick arch in bricks of
//! size 2, 8 long: "For thinner arches the 'before' picture is actually
//! better and I see no reason to use separate grids for that"; "the issue
//! still stands for thicker arches"; judged on pictures of arches 2 to 12
//! thick, both ways).
//!
//! An arch on legs keeps its fit: its band runs on down into its piers and
//! round its plinths as one outline (`legs`), which this does not lay.
//!
//! A revolved form is not a wall: its profile turns as well as its round,
//! curved two ways at once like a dome, and straight bricks cannot follow
//! that (see `pattern::settle`, which keeps bricks off it).

use super::*;
use crate::curved::{lay, lay_arch, laid_turned, measure, period, Laying, Plane, Sheet, Voussoir, Wall};

/// Whether `spec` is a band that is laid as a curved wall when it stands as
/// one: its form, texture and settings (see the module's notes). Whether a
/// band lying on the ground stands tall enough is told by its build.
pub fn walled(spec: &Spec) -> bool {
    matches!(spec.form, Form::Arc | Form::Circle | Form::Arch(_) | Form::Spline | Form::Bezier)
        && spec.mosaic.as_ref().is_some_and(laid_turned)
        && spec.stones.is_none()
        && spec.glass.is_none()
        && spec.canvas.is_none()
        && !spec.tube
        && !spec.fill
        && !spec.hedged()
        && legs::asked(spec).is_none()
}

/// How long one brick or stone of `mosaic` is along a wall, without its
/// mortar: an upright band at least this thick is laid on turned grids.
pub fn piece_length(mosaic: &crate::pattern::Mosaic) -> f64 {
    period(mosaic) - if mosaic.mortar { 1.0 } else { 0.0 }
}

/// Whether the curve of `spec` comes round to its start.
fn closed(spec: &Spec) -> bool {
    match spec.form {
        Form::Circle => true,
        Form::Arc | Form::Spline => spec.closed,
        _ => false,
    }
}

/// `spec`'s band laid as a wall on turned grids, if it is one (see the
/// module's notes); `None` to fit it as any band is. `path` is the curve
/// the band follows, as `solid` gave it.
pub(super) fn band_wall(spec: &Spec, solid: &Solid, path: &[DVec3], threads: Threads) -> Option<Built> {
    let Solid::Flat { region: Region::Stroke(_), axis, w0, depth, .. } = solid else { return None };
    let thick = spec.thick.round().max(1.0) as i32;
    if !walled(spec) || path.len() < 2 || (*axis == 2 && (*depth < 2 || *depth < thick)) {
        return None;
    }
    let mosaic = spec.mosaic?;
    if *axis != 2 && (thick as f64) < piece_length(&mosaic) {
        return None;
    }
    let closed = closed(spec);
    let plane = Plane::across(*axis);
    // The band's line as `planar` lays it: moved half a cell where its
    // edges would fall between lattice lines, and run on at an open end
    // to the face of the end cell (see `lay_band`).
    let (moved, extend) = lay_band(spec, path, closed, band_off(spec, path, closed, *axis), *axis);
    let mut line: Vec<DVec2> = moved.iter().map(|p| DVec2::new(p[plane.u], p[plane.v])).collect();
    if closed && line.len() > 2 && line[0].distance(line[line.len() - 1]) < 1e-6 {
        line.pop();
    }
    if !closed && extend > 0.0 {
        let n = line.len();
        let (out0, out1) = ((line[0] - line[1]).normalize_or_zero(), (line[n - 1] - line[n - 2]).normalize_or_zero());
        line[0] += out0 * extend;
        line[n - 1] += out1 * extend;
    }
    let wall = Wall { path: line, closed, thick, low: *w0, high: w0 + depth, start: 0.0, joints: Vec::new() };
    // the pattern on a sheet as long as the line and as tall as the band is deep, drawn as a maze's walls' is
    let long: f64 = wall.path.windows(2).map(|p| p[0].distance(p[1])).sum::<f64>() + if closed { wall.path[0].distance(wall.path[wall.path.len() - 1]) } else { 0.0 };
    let (long, tall) = (long.ceil() as usize + 2, *depth as usize);
    let opts = crate::fit_planar::Opts { max_ext: spec.max_ext, reach: spec.reach, threads };
    let sheet = Sheet::new(crate::maze::walls::sheet(&mosaic, long, tall, &opts), long, tall);
    let (turned, (solid, error)) = if *axis == 2 {
        let how = Laying { plane, period: period(&mosaic), max_ext: spec.max_ext, whole: true };
        (lay(&wall, &sheet, &how), measure(&wall, how.period))
    } else {
        // an upright band in voussoirs, coloured as the pattern's pieces are (see `curved::arch`)
        let piece = Voussoir::of(&mosaic, sheet.piece_shades());
        (lay_arch(&wall, &piece, plane, spec.max_ext), measure(&wall, piece.broad))
    };
    Some(Built { turned, solid, error, path: path.to_vec(), grain: 1, ..Built::default() })
}
