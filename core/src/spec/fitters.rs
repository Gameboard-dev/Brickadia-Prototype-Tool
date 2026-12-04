//! Which fitter a solid goes to, and the fit: flat outlines, stacked
//! layers, the volume fitter, turned forms, and the layers between
//! (moved out of `spec.rs` by concern, 2026-11-20).

use super::*;

pub(super) fn planar(
    spec: &Spec,
    path: Vec<DVec3>,
    closed: bool,
    axis: usize,
) -> Result<(Solid, Vec<DVec3>), BuildError> {
    let (ua, va) = plane_axes(axis);
    let half = spec.thick / 2.0;
    // Points sit at cell centres, which centres a band an odd number of cells
    // wide: its ends are then run half a cell on, to the faces of the end
    // cells. A band an even number wide has to be centred on a lattice line
    // instead, or each side would cover half a row. Moving it half a cell
    // towards the origin does that, and puts its ends on lattice lines too
    // (an arch's feet land on the same floor either way), so it is not extended.
    //
    // That is the usual case, of points at cell centres. What decides is
    // whether the band's edge falls on a lattice line or half way between
    // two (see `off_lattice`): a ring of radius 38.5 about a cell's centre
    // runs along lattice lines, and it is then the odd widths that need the
    // half cell.
    //
    // An arch is moved apart rather than aside, to keep its own middle (see `lay_band`).
    let (moved, extend) = lay_band(spec, &path, closed, band_off(spec, &path, closed, axis), axis);
    let mut flat: Vec<DVec3> = moved.iter().map(|p| DVec3::new(p[ua], p[va], 0.0)).collect();
    // An arch on legs: its band run on down to each plain pier's foot, as
    // one stroke (see `legs`); or, on columns, cut level at the springing.
    let stance = if closed { None } else { legs::stance(spec, &path, axis) };
    let mut floor = f64::NEG_INFINITY;
    if let Some(stance) = &stance {
        if stance.column.is_none() {
            let n = flat.len() - 1;
            if stance.feet[1].standing {
                flat.push(stance.leg_end(flat[n].x, extend));
            }
            if stance.feet[0].standing {
                flat.insert(0, stance.leg_end(flat[0].x, extend));
            }
        } else {
            floor = stance.feet.iter().map(|f| f.spring).fold(f64::INFINITY, f64::min);
        }
    }
    // (what the outline's box must hold: the band, and a window's opening on columns)
    let mut flat_reach: Vec<DVec3> = Vec::new();
    let region = if spec.fill {
        let mut poly: Vec<DVec2> = flat.iter().map(|p| p.truncate()).collect();
        if closed {
            poly.pop(); // a closed path repeats its first point
        }
        if poly.len() < 3 {
            return Err("there is no area to fill".into());
        }
        // (a filled arch on legs fills down to their feet: the leg's end is a stroke's, run on by `extend`, and the fill reaches the ground itself)
        if let Some(stance) = &stance {
            let n = poly.len() - 1;
            for k in [0, n] {
                if (poly[k].y - stance.floor() - extend).abs() < 1e-9 {
                    poly[k].y -= extend;
                }
            }
            // A window on columns: the head over the opening between the
            // columns, down to the ground (see `legs::Stance::opening`).
            // The band stops at the springing, cut level as it is on
            // columns, and sits on the imposts, or the capitals.
            if let Some(opening) = stance.opening(true) {
                poly = opening.up.iter().copied().chain(poly).chain(opening.down.iter().copied()).collect();
                // (the box reaches down to the opening's foot, as it reaches a pier's)
                flat_reach.extend(opening.up.iter().chain(&opening.down).map(|p| p.extend(0.0)));
            }
        }
        // Glazed, a filled arch is a window: the band is its frame and the
        // fill its opening (see `glass::window`). Plain, it is the fill alone,
        // as it always was.
        if crate::glass::glazed(spec) && matches!(spec.form, Form::Arch(_)) {
            Region::Both(Stroke::new(&flat, half, false, Some(extend)), Fill::new(poly))
        } else {
            Region::Fill(Fill::new(poly))
        }
    } else {
        let band = Stroke::new(&flat, half, closed, Some(extend));
        match &stance {
            Some(stance) if floor.is_finite() || !stance.squares().is_empty() => Region::Legs { band, squares: stance.squares(), floor },
            _ => Region::Stroke(band),
        }
    };
    let pad = if spec.fill { 1.0 } else { half + 1.5 };
    let lo = flat.iter().chain(&flat_reach).fold(DVec3::MAX, |a, p| a.min(*p)) - pad;
    let hi = flat.iter().chain(&flat_reach).fold(DVec3::MIN, |a, p| a.max(*p)) + pad;
    // A glazed filled arch is its band and all the band encloses (see
    // `glass::window`), and the band reaches half its thickness past the
    // path, so a box padded as a fill's cut it: the top of a pointed
    // arch over 2 thick was a flat row of cubes, and the curve's outer
    // ramps near the piers were a straight side (the user, 2026-11-23: "The
    // arch loses its shapes and becomes flat at the top when any glass
    // texture is used"). The box reaches past it, as a band's does.
    let grow = if matches!(region, Region::Both(..)) { band_room(spec) } else { 0 };
    let (min, max) = (
        [lo.x.floor() as i32 - grow, lo.y.floor() as i32],
        [hi.x.ceil() as i32 + grow, hi.y.ceil() as i32 + grow],
    );
    check_size(&[(max[0] - min[0]) as i64, (max[1] - min[1]) as i64], spec.most_cells)?;
    // pushed through the grid, centred on the cell the curve is in
    let w0 = path[0][axis].floor() as i32 - (spec.depth - 1) / 2;
    Ok((
        Solid::Flat {
            region,
            axis,
            min,
            max,
            w0,
            depth: spec.depth,
        },
        path,
    ))
}

/// How many cells across a round tube is built. For bands laid side by side,
/// the thickness to the nearest cell. For a pipe, whichever of the whole
/// numbers either side of the thickness gives the octagon nearer the circle
/// in area: a tube 6.5 across is far closer to an octagon 6 across (28 cells
/// against the circle's 33) than to one 7 across (41).
pub(super) fn tube_count(spec: &Spec) -> i32 {
    let radius = spec.thick / 2.0;
    let round_area = PI * radius * radius;
    let octagon = |count: i32| ((count * count - 2 * chamfer_of(count).pow(2)) as f64 - round_area).abs();
    let (below, above) = ((spec.thick.floor() as i32).max(1), (spec.thick.ceil() as i32).max(1));
    let pipe = !spec.protrude;
    if !pipe { (spec.thick.round() as i32).max(1) } else if octagon(below) <= octagon(above) { below } else { above }
}

/// The cells cut from each corner of a pipe `count` cells across, to make
/// its section an octagon.
pub(super) fn chamfer_of(count: i32) -> i32 {
    ((count as f64 * (1.0 - std::f64::consts::FRAC_1_SQRT_2)).round() as i32).min((count - 1) / 2)
}

/// A round tube along a curve that lies flat across the grid, as a stack of
/// flat outlines.
///
/// Fitted as a volume, such a tube is hundreds of unit ramps and corner
/// pieces, since nothing in the volume fitter can follow a curve with a long
/// brick: a thin arc measured 265 bricks and 30% discrepancy, against 28
/// bricks as a flat band. But a tube lying flat is, in each layer of cells
/// across it, just a band of some width: widest through the middle, narrower
/// towards the two sides. Each layer is fitted as an outline, with long ramps
/// following the curve, and the layers are stacked. The tube's cross-section
/// comes out stepped, not chamfered; along its length, which is what the eye
/// follows, it is smooth.
pub(super) fn stacked(
    spec: &Spec,
    path: Vec<DVec3>,
    closed: bool,
    axis: usize,
) -> Result<(Solid, Vec<DVec3>), BuildError> {
    let (ua, va) = plane_axes(axis);
    let radius = spec.thick / 2.0;
    // as for a flat band: centred on a lattice line if an even number of
    // cells across, on a row of cells if odd (see `planar`)
    // (how many cells across: see `tube_count`)
    let pipe = !spec.protrude;
    let count = tube_count(spec);
    let (moved, extend) = lay_band(spec, &path, closed, off_lattice(&path, closed, ua, count), axis);
    let flat: Vec<DVec3> = moved.iter().map(|p| DVec3::new(p[ua], p[va], 0.0)).collect();
    // A circle may be stretched across its plane, which makes its tube that
    // many times as deep as it is wide: an oval in section.
    let deep = if spec.form == Form::Circle { spec.stretch[axis].max(0.05) } else { 1.0 };
    let depth = ((count as f64 * deep).round() as i32).max(1);
    let w0 = path[0][axis].floor() as i32 - (depth - 1) / 2;
    let centre = w0 as f64 + depth as f64 / 2.0;
    // a closed curve may be filled: each band then takes in all it encloses
    let outline: Vec<DVec2> = flat.iter().take(flat.len() - 1).map(|p| p.truncate()).collect();
    let filled = spec.fill && closed && outline.len() >= 3;
    let band = |half_width: f64| {
        let stroke = Stroke::new(&flat, half_width, closed, Some(extend));
        if filled { Region::Both(stroke, Fill::new(outline.clone())) } else { Region::Stroke(stroke) }
    };

    // each layer's half-width, from the circle, in whole cells less than the
    // radius so that every layer shares the tube's centre line
    let widths: Vec<f64> = (0..depth)
        .map(|i| {
            let off = (w0 as f64 + i as f64 + 0.5 - centre) / deep;
            let reach = (radius * radius - off * off).max(0.0).sqrt();
            (radius - (radius - reach).round()).max(0.5)
        })
        .collect();
    // neighbouring layers of one width are one deeper layer
    let mut layers: Vec<(Region, i32, i32)> = Vec::new();
    let mut at = 0;
    while at < widths.len() {
        let run = widths[at..]
            .iter()
            .take_while(|w| **w == widths[at])
            .count();
        layers.push((band(widths[at]), w0 + at as i32, run as i32));
        at += run;
    }

    let pad = radius + 1.5;
    let lo = flat.iter().fold(DVec3::MAX, |a, p| a.min(*p)) - pad;
    let hi = flat.iter().fold(DVec3::MIN, |a, p| a.max(*p)) + pad;
    let (min, max) = (
        [lo.x.floor() as i32, lo.y.floor() as i32],
        [hi.x.ceil() as i32, hi.y.ceil() as i32],
    );
    check_size(&[(max[0] - min[0]) as i64, (max[1] - min[1]) as i64, depth as i64], spec.most_cells)?;

    // the round tube itself, along the same shifted centre line
    let centre_line: Vec<DVec3> = flat
        .iter()
        .map(|p| {
            let mut q = DVec3::ZERO;
            (q[ua], q[va], q[axis]) = (p.x, p.y, centre);
            q
        })
        .collect();
    let mut field = Field::Tube(Stroke::new(&centre_line, radius, closed, Some(extend)));
    if deep != 1.0 {
        field = Field::Squash { inner: Box::new(field), axis, centre, factor: deep };
    }
    if filled {
        // filled, it is a plate with a rounded rim
        let plate = Field::Plate { fill: Fill::new(outline.clone()), axis, lo: w0 as f64, hi: (w0 + depth) as f64 };
        field = Field::Either(Box::new(field), Box::new(plate));
    }
    // As a pipe: a regular octagon, the roundest section bricks allow. Its
    // sloping sides are as long as its flat ones when each chamfer is
    // 1 - 1/sqrt(2) of the whole width. The flat top must be a band with an
    // inside, so the chamfer stops at least half a cell short of the middle;
    // a tube too thin for any chamfer is a square bar either way.
    // https://en.wikipedia.org/wiki/Octagon#Regular_octagon
    let half = count as f64 / 2.0;
    let chamfer = chamfer_of(count);
    // how many layers the chamfer takes: as many as it is wide, times the
    // stretch, and always leaving a wall between the two chamfers
    let rise = ((chamfer as f64 * deep).round() as i32).min((depth - 1) / 2);
    if pipe && chamfer > 0 && rise > 0 {
        let (top, full) = (band(half - chamfer as f64), band(half));
        return Ok((Solid::Pipe { top, full, chamfer, rise, axis, first: w0, layers: depth, min, max, field }, path));
    }
    Ok((
        Solid::Stack {
            layers,
            axis,
            min,
            max,
            field,
        },
        path,
    ))
}

pub(super) fn volume(
    field: Field,
    lo: DVec3,
    hi: DVec3,
    path: Vec<DVec3>,
    most: i64,
) -> Result<(Solid, Vec<DVec3>), BuildError> {
    let min = (lo - 1.0).floor().to_array().map(|v| v as i32);
    let max = (hi + 1.0).ceil().to_array().map(|v| v as i32);
    check_size(&[0, 1, 2].map(|i| (max[i] - min[i]) as i64), most)?;
    Ok((Solid::Volume { field, min, max }, path))
}

/// A turned form laid out one of the two ways `fit_lathe` knows; `None` if
/// `solid` is not one or cannot be laid out so.
pub(super) fn turned(spec: &Spec, solid: &Solid, short_sides: bool, threads: Threads) -> Option<Vec<CellBrick>> {
    let Solid::Lathe { profile, axis, far, low, high, .. } = solid else { return None };
    let section = |out: f64, up: f64| profile.eval(DVec2::new(out, up));
    let lathe = Lathe { axis: *axis, section: &section, far: *far, low: *low, high: *high, short_sides, max_ext: spec.max_ext, reach: spec.reach, threads };
    fit_lathe(&lathe)
}

/// Fit bricks to a form that has been shrunk by `g` (see [`build_at`]).
///
/// The brick price applies to flat forms only (see `fit_volume::Opts` for
/// why a volume has none). It is given in fine cells and a flat form is
/// priced in its outline, by area, so on the coarse lattice it is divided by
/// `g` squared: deliberately not by the volume its depth gives each piece,
/// since depth only pushes the outline through the grid and making the form
/// deeper must not change how its outline is fitted.
pub(super) fn fit(spec: &Spec, solid: &Solid, path: Vec<DVec3>, g: f64, threads: Threads) -> Built {
    // (a box with stepping stones: stones round all six faces over a core, not pushed through it; see `stones_box`)
    if let Some((bricks, shades, solid, error)) = stones_box(spec, threads) {
        return Built { seams: Vec::new(), bricks, solid, error, path, grain: 1, unmeasured: false, shades, tints: None, colours: Vec::new(), turned: Vec::new() };
    }
    match solid {
        // nothing to fit, and nothing to measure: the furniture is these bricks
        Solid::Furniture(model) => Built { seams: Vec::new(), bricks: model.bricks.clone(), solid: model.volume, error: model.error, path, grain: 1, unmeasured: false, shades: model.shades.clone(), tints: None, colours: Vec::new(), turned: Vec::new() },
        // (a pillar is laid out part by part, each part measured as it is laid: see `pillar::Slab::lay`)
        Solid::Pillar(model) => Built { seams: Vec::new(), bricks: model.bricks.clone(), solid: model.solid, error: model.error, path, grain: 1, unmeasured: false, shades: model.shades.clone(), tints: None, colours: Vec::new(), turned: Vec::new() },
        // (nor a lawn: it is these bricks)
        Solid::Grass(lawn) => Built { seams: Vec::new(), bricks: lawn.bricks.clone(), solid: lawn.volume, error: 0.0, path, grain: 1, unmeasured: false, shades: lawn.shades.clone(), tints: None, colours: Vec::new(), turned: Vec::new() },
        Solid::Maze(walls) => {
            let ((bricks, shades, solid, error), turned) = walls.built_turned(spec.mosaic.as_ref(), spec.max_ext, spec.reach, spec.most_cells, threads);
            Built { seams: Vec::new(), bricks, solid, error, path, grain: 1, unmeasured: false, shades, tints: None, colours: Vec::new(), turned }
        }
        Solid::Mesh(stood) => {
            // (a brick's price is in cells of the finest lattice: `g` cubed of them to a cell of this one)
            let laid = stood.built(spec.max_ext, spec.reach, threads);
            Built { seams: Vec::new(), bricks: laid.bricks, solid: laid.solid, error: laid.error, path, grain: 1, unmeasured: false, shades: laid.shades, tints: None, colours: Vec::new(), turned: Vec::new() }
        }
        Solid::Volume { field, min, max } => {
            let opts = fit_volume::Opts {
                max_ext: spec.max_ext,
                wedges: true,
                stretch: true,
                threads,
            };
            // (a tree's share of a progress bar, as timed: see `build_at`)
            let colours = matches!(field, Field::Tree(_));
            let fit = crate::progress::part(0.0, if colours { 0.88 } else { 1.0 }, crate::progress::Stage::Fitting, || match field {
                // (a tree says which of a cell's samples are inside faster than it gives each one's distance: see `tree::Model::cell_bits`)
                Field::Tree(tree) => fit_volume::fit_volume_with(&|p| tree.eval(p), &|cell| tree.cell_bits(cell), *min, *max, &opts),
                _ => fit_volume(&|p| field.eval(p), *min, *max, &opts),
            });
            // a tree's bricks each have the colour of the part they are of
            let (bricks, shades) = match field {
                Field::Tree(tree) => crate::progress::part(0.88, 1.0, crate::progress::Stage::Colouring, || tree.colour(fit.bricks, spec.max_ext, spec.most_cells, threads)),
                _ => (fit.bricks, Vec::new()),
            };
            Built {
                colours: Vec::new(),
                turned: Vec::new(),
                seams: Vec::new(),
                bricks,
                solid: fit.solid,
                error: fit.error,
                path,
                grain: 1,
                unmeasured: false,
                shades,
                tints: None,
            }
        }
        Solid::Lathe { field, min, max, .. } => {
            // Laid out both ways `fit_lathe` knows, and the closer kept: which
            // way suits depends on the form (a straight cone one, a thin
            // curved wall the other), and measuring both is cheaper than a
            // rule that would have to guess.
            let mut seen = crate::report::Seen::new();
            let form = Probe::of(Solid::Volume { field: field.clone(), min: *min, max: *max });
            let ways = [false, true].map(|short_sides| {
                // (half of a progress bar's share each: see `build_at`)
                let half = if short_sides { 0.5 } else { 0.0 };
                let bricks = crate::progress::part(half, half + 0.1, crate::progress::Stage::Fitting, || turned(spec, solid, short_sides, threads))?;
                let mut built = Built { seams: Vec::new(), bricks, solid: 0.0, error: 0.0, path: Vec::new(), grain: 1, unmeasured: true, shades: Vec::new(), tints: None, colours: Vec::new(), turned: Vec::new() };
                // The two totals only: the record a report keeps of every
                // cell took most of the time here, and was thrown away. And
                // what the form holds of each cell is asked once for both.
                if let Ok((volume, wrong)) = crate::progress::part(half + 0.1, half + 0.5, crate::progress::Stage::Measuring, || crate::report::measure_with(&form, &built, &mut seen, threads)) {
                    (built.solid, built.error, built.unmeasured) = (volume, wrong, false);
                }
                Some(built)
            });
            let closer = ways.into_iter().flatten().min_by(|a, b| a.error.total_cmp(&b.error));
            match closer {
                Some(built) => Built { path, ..built },
                None => fit(spec, &Solid::Volume { field: field.clone(), min: *min, max: *max }, path, g, threads),
            }
        }
        Solid::Pyramid { bricks, field, min, max } => match bricks.clone() {
            Some(bricks) => Built { seams: Vec::new(), bricks, solid: 0.0, error: 0.0, path, grain: 1, unmeasured: true, shades: Vec::new(), tints: None, colours: Vec::new(), turned: Vec::new() },
            None => fit(spec, &Solid::Volume { field: field.clone(), min: *min, max: *max }, path, g, threads),
        },
        Solid::Round {
            round,
            field,
            min,
            max,
        } => match crate::progress::part(0.0, 0.1, crate::progress::Stage::Fitting, || fit_round_on(round, threads)) {
            Some(bricks) => Built {
                seams: Vec::new(),
                colours: Vec::new(),
                turned: Vec::new(),
                bricks,
                solid: 0.0,
                error: 0.0,
                path,
                grain: 1,
                unmeasured: true,
                shades: Vec::new(),
                tints: None,
            },
            // (the rest of the bar, if the sphere could not be laid out after all: see `build_at`)
            None => crate::progress::part(0.1, 1.0, crate::progress::Stage::Fitting, || fit(
                spec,
                &Solid::Volume {
                    field: field.clone(),
                    min: *min,
                    max: *max,
                },
                path,
                g,
                threads,
            )),
        },
        Solid::Flat {
            region,
            axis,
            min,
            max,
            w0,
            depth,
        } => {
            let mut bricks = Vec::new();
            let mut shades = Vec::new();
            let opts = fit_planar::Opts { max_ext: spec.max_ext, reach: spec.reach, threads };
            let fit = match (&spec.stones, &spec.mosaic) {
                // each stone its own outline, where a solid form is one
                (Some(stones), _) => crate::pattern::lay_stones(&|p| region.eval(p), stones, *axis, *min, *max, *w0, *depth, &opts, &mut bricks, &mut shades),
                // each colour of the mosaic its own outline
                (None, Some(mosaic)) => {
                    let fit = crate::pattern::lay_mosaic(&|p| region.eval(p), mosaic, *axis, *min, *max, *w0, *depth, &opts, &mut bricks, &mut shades);
                    sink_back_face(mosaic, *axis, *w0, *depth, 0, &mut bricks, &mut shades);
                    bevel_back_face(mosaic, *axis, *w0, *depth, 0, &mut bricks, &mut shades);
                    fit
                }
                (None, None) => fit_layer(spec, region, *axis, *min, *max, *w0, *depth, threads, &mut bricks),
            };
            let depth = *depth as f64;
            Built {
                colours: Vec::new(),
                turned: Vec::new(),
                seams: Vec::new(),
                bricks,
                solid: fit.solid * depth,
                error: fit.error * depth,
                path,
                grain: 1,
                unmeasured: false,
                shades,
                tints: None,
            }
        }
        Solid::Pipe { top, full, chamfer, rise, axis, first, layers, min, max, .. } => {
            let opts = fit_planar::Opts { max_ext: spec.max_ext, reach: spec.reach, threads };
            let narrower = |x: f64, y: f64| top.eval(DVec2::new(x, y));
            let fit = fit_planar_towards(&|x, y| full.eval(DVec2::new(x, y)), *min, *max, &opts, Some((&narrower, *chamfer)));
            let pipe = crate::fit_stack::Pipe { wall: &fit.pieces, top: &narrower, chamfer: *chamfer, rise: *rise, axis: *axis, first: *first, layers: *layers, max_ext: spec.max_ext };
            // measured against the round tube by the caller
            Built { seams: Vec::new(), bricks: crate::fit_stack::pipe(&pipe), solid: 0.0, error: 0.0, path, grain: 1, unmeasured: true, shades: Vec::new(), tints: None, colours: Vec::new(), turned: Vec::new() }
        }
        Solid::Stack {
            layers,
            axis,
            min,
            max,
            ..
        } => {
            let mut bricks = Vec::new();
            for (region, w0, depth) in layers {
                fit_layer(spec, region, *axis, *min, *max, *w0, *depth, threads, &mut bricks);
            }
            // measured against the round tube by the caller
            Built {
                colours: Vec::new(),
                turned: Vec::new(),
                seams: Vec::new(),
                bricks,
                solid: 0.0,
                error: 0.0,
                path,
                grain: 1,
                unmeasured: true,
                shades: Vec::new(),
                tints: None,
            }
        }
    }
}

/// Fit one flat outline and push it through cells `w0..w0 + depth` across `axis`.
#[allow(clippy::too_many_arguments)]
pub(super) fn fit_layer(
    spec: &Spec,
    region: &Region,
    axis: usize,
    min: [i32; 2],
    max: [i32; 2],
    w0: i32,
    depth: i32,
    threads: Threads,
    bricks: &mut Vec<CellBrick>,
) -> fit_planar::Fit {
    let (ua, va) = plane_axes(axis);
    let opts = fit_planar::Opts {
        max_ext: spec.max_ext,
        reach: spec.reach,
        threads,
    };
    let fit = fit_planar(&|x, y| region.eval(DVec2::new(x, y)), min, max, &opts);
    for piece in &fit.pieces {
        let mask = (0..8u8).fold(0u8, |m, c| {
            m | (piece.mask >> ((c >> ua & 1) | (c >> va & 1) << 1) & 1) << c
        });
        let mut at = 0;
        while at < depth {
            let run = (depth - at).min(spec.max_ext);
            let (mut min, mut ext) = ([0; 3], [0; 3]);
            (min[ua], min[va], min[axis]) = (piece.x, piece.y, w0 + at);
            (ext[ua], ext[va], ext[axis]) = (piece.w, piece.h, run);
            bricks.push(CellBrick { special: Special::NONE, mask, min, ext });
            at += run;
        }
    }
    fit
}
