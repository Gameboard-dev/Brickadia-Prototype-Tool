//! The tools: what each call does to the editor, and the settings and replies it reads and writes.

use super::*;

/// The most steps one call to `pointer` may give: a drag across the window
/// in steps of a few pixels.
pub(super) const MOST_STEPS: usize = 400;

/// The steps a call to `pointer` gives, each checked: a pixel within the
/// largest window there is, and only the keys and buttons named.
pub(super) fn pointer_steps(arguments: &Value) -> Result<Vec<Pointing>, String> {
    let steps = arguments.get("steps").and_then(Value::as_array).filter(|s| (1..=MOST_STEPS).contains(&s.len())).ok_or(format!("steps is a list of one to {MOST_STEPS} steps"))?;
    steps
        .iter()
        .map(|step| {
            let kind = match step.get("action").and_then(Value::as_str) {
                Some("press") => Step::Press,
                Some("move") => Step::Move,
                Some("release") => Step::Release,
                Some(action @ ("key_down" | "key_up")) => {
                    let named = step.get("key").and_then(Value::as_str);
                    let (_, key, numpad) = KEYS.iter().find(|(name, ..)| Some(*name) == named).ok_or(format!("a key step's key is one of {}", KEYS.map(|(name, ..)| name).join(", ")))?;
                    Step::Key { key: *key, down: action == "key_down", numpad: *numpad }
                }
                _ => return Err("each step's action is press, move, release, key_down or key_up".to_string()),
            };
            let pixel = |name: &str| step.get(name).and_then(Value::as_f64).filter(|v| (0.0..=WIDEST as f64).contains(v)).map(|v| v as f32).ok_or(format!("each step's {name} is a pixel of the window, from 0 to {WIDEST}"));
            let flag = |name: &str| match step.get(name) {
                None | Some(Value::Null) => Ok(false),
                Some(given) => given.as_bool().ok_or(format!("{name} is true or false")),
            };
            let right = match step.get("button").and_then(Value::as_str) {
                None | Some("left") => false,
                Some("right") => true,
                Some(_) => return Err("button is left or right".to_string()),
            };
            Ok(Pointing { kind, at: [pixel("x")?, pixel("y")?], right, ctrl: flag("ctrl")?, shift: flag("shift")?, alt: flag("alt")? })
        })
        .collect()
}

/// A setting's value as the text a saved form has it in: a number or a word
/// as it is, a list of numbers joined with commas, a list of lists (points)
/// with semicolons between them.
pub(super) fn setting_text(value: &Value) -> Result<String, String> {
    let plain = |v: &Value| match v {
        Value::String(s) if s.len() <= 4096 && !s.contains('\n') && !s.contains('\r') => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        _ => Err("a setting is a number, true or false, a word, or a list of them".to_string()),
    };
    match value {
        Value::Array(items) if items.iter().any(Value::is_array) => {
            let rows: Result<Vec<String>, String> = items.iter().map(|row| Ok(row.as_array().ok_or("a list of points holds only points")?.iter().map(plain).collect::<Result<Vec<_>, _>>()?.join(","))).collect();
            Ok(rows?.join("; "))
        }
        Value::Array(items) => Ok(items.iter().map(plain).collect::<Result<Vec<_>, _>>()?.join(",")),
        other => plain(other),
    }
}

/// A grid's angle from turns about x, then y, then z, in degrees, as the
/// four numbers a form keeps it in (a quaternion: x, y, z, w).
/// https://en.wikipedia.org/wiki/Conversion_between_quaternions_and_Euler_angles
pub(super) fn grid_from_degrees(degrees: [f64; 3]) -> [f64; 4] {
    let [(sx, cx), (sy, cy), (sz, cz)] = degrees.map(|d| (d.to_radians() / 2.0).sin_cos());
    [sx * cy * cz - cx * sy * sz, cx * sy * cz + sx * cy * sz, cx * cy * sz - sx * sy * cz, cx * cy * cz + sx * sy * sz]
}

/// The reverse, for telling Claude a grid's angle in the terms it sets it in.
pub(super) fn degrees_from_grid([x, y, z, w]: [f64; 4]) -> [f64; 3] {
    let about_x = (2.0 * (w * x + y * z)).atan2(1.0 - 2.0 * (x * x + y * y));
    let about_y = (2.0 * (w * y - z * x)).clamp(-1.0, 1.0).asin();
    let about_z = (2.0 * (w * z + x * y)).atan2(1.0 - 2.0 * (y * y + z * z));
    [about_x, about_y, about_z].map(|a| (a.to_degrees() * 1000.0).round() / 1000.0)
}

/// A form's settings with `changes` made to them. The changes are written
/// after the form's own settings in the text a saved form is kept in, where
/// a later line wins, and the whole is read by the parser that reads a
/// save: there is one reader of settings, and it has its checks already.
/// A band (a greenhouse, a curved wall) made stained over MCP with its
/// subject left out starts as the panel starts one: Geometric, Striped,
/// Along (the user, 2026-11-19; see `brickloft_core::glass::stained_start`).
/// It was Any, Random, Along, which on a band is built striped along all
/// the same, but read back as random, unlike the panel's (the user,
/// 2026-11-20). Only where the glass was not stained before and the
/// `glass` setting names no subject, its ninth value: a subject or
/// pattern asked for is kept, and so is a stained band's own.
pub(super) fn stained_start(was: Option<&Spec>, spec: &mut Spec, settings: &Map<String, Value>) {
    let names_subject = settings.get("glass").is_some_and(|value| match value {
        Value::Array(values) => values.len() > 8,
        Value::String(text) => text.split(',').count() > 8,
        _ => false,
    });
    let newly = !was.and_then(|was| was.glass).is_some_and(|g| g.stained());
    if let Some(glass) = spec.glass.filter(|g| g.stained() && newly && !names_subject) {
        spec.glass = Some(brickloft_core::glass::stained_start(spec, glass));
    }
}

/// A landscape's settings as its `grass` setting asks for them, before
/// they are held: the River width and the Shore width at their places in
/// the line or the list, which `state::follow_landscape` says were asked
/// when it sets them otherwise; the rest, and any not given, as `grass`.
pub(super) fn asked(changes: &Map<String, Value>, grass: &brickloft_core::grass::Grass) -> brickloft_core::grass::Grass {
    use brickloft_core::grass::Grass;
    let whole = |field: &brickloft_core::settings::Field| -> Option<i32> {
        let at = Grass::FIELDS.iter().position(|f| f.name == field.name)?;
        let word = match changes.get("grass")? {
            Value::String(line) => line.split(',').nth(at)?.trim().to_string(),
            Value::Array(list) => list.get(at).map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))?,
            _ => return None,
        };
        word.parse::<f64>().ok().map(|v| v.round() as i32)
    };
    Grass { river: whole(&Grass::TABLE.river).unwrap_or(grass.river), shore: whole(&Grass::TABLE.shore).unwrap_or(grass.shore), ..*grass }
}

pub(super) fn changed(spec: &Spec, changes: &Map<String, Value>) -> Result<Spec, String> {
    if changes.len() > 64 {
        return Err("too many settings at once".into());
    }
    let mut text = spec_text(spec);
    for (key, value) in changes {
        if !key.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            return Err(format!("`{key}` is not a setting"));
        }
        // (a setting since removed is named as one, without the line of the text it would be on here)
        if let Some(gone) = brickloft_core::report::error::removed(key) {
            return Err(gone);
        }
        let value = match key.as_str() {
            "grid_degrees" => {
                let turns: Vec<f64> = value.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
                let turns = <[f64; 3]>::try_from(turns).map_err(|_| "grid_degrees is three numbers: the turn about x, y and z")?;
                text += &format!("grid = {}\n", grid_from_degrees(turns).map(|v| v.to_string()).join(","));
                continue;
            }
            _ => setting_text(value).map_err(|e| format!("{key}: {e}"))?,
        };
        text += &format!("{key} = {value}\n");
    }
    // A form of a mesh says which mesh by its name in the imports folder, and nothing reaches here that is not a name
    // of that folder's own shape: the parser refuses the rest (`brickloft_core::mesh::Import::named`). The mesh is found
    // by that name. A name with no file behind it leaves the form without a mesh, and it is then refused where every
    // change is refused that cannot be built.
    crate::store::read_form(&text)
}

/// A colour as MCP writes it: `#rrggbb` when it is opaque, as before
/// colours had an alpha, and `#rrggbbaa` when it is not, the alpha last
/// as CSS writes it (https://www.w3.org/TR/css-color-4/#hex-notation).
pub(super) fn hex_of(c: &crate::paint::Rgba) -> String {
    if c[3] < crate::paint::OPAQUE { format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]) } else { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
}

/// The reverse of [`hex_of`]: `#rrggbb`, opaque, or `#rrggbbaa`.
pub(super) fn colour_of_hex(text: &str) -> Option<crate::paint::Rgba> {
    let hex = text.strip_prefix('#').filter(|s| matches!(s.len(), 6 | 8) && s.is_ascii())?;
    let parts: Vec<u8> = (0..hex.len()).step_by(2).map(|at| u8::from_str_radix(&hex[at..at + 2], 16).ok()).collect::<Option<_>>()?;
    Some([parts[0], parts[1], parts[2], parts.get(3).copied().unwrap_or(crate::paint::OPAQUE)])
}

/// A form's colouring with `changes` made to it.
pub(super) fn recoloured(paint: &Paint, changes: &Value) -> Result<Paint, String> {
    let mut paint = paint.clone();
    let changes = changes.as_object().ok_or("colour is an object")?;
    for (key, value) in changes {
        match key.as_str() {
            "mode" => paint.mode = Mode::ALL.into_iter().find(|m| Some(m.word()) == value.as_str()).ok_or("mode is one, blend, stripes or pattern")?,
            "colours" => {
                let colours = value.as_array().filter(|c| (1..=crate::paint::MOST_COLOURS).contains(&c.len())).ok_or("colours is a list of one to 32 colours")?;
                paint.colours = colours.iter().map(|c| c.as_str().and_then(colour_of_hex).ok_or("a colour is written #rrggbb, or #rrggbbaa with its alpha")).collect::<Result<_, _>>()?;
            }
            "runs_along" => paint.axis = ["x", "y", "z"].iter().position(|a| Some(*a) == value.as_str()).ok_or("runs_along is x, y or z")?,
            "stripe_width" => paint.width = value.as_i64().filter(|w| (1..=1000).contains(w)).ok_or("stripe_width is a whole number from 1 to 1000")? as i32,
            other => return Err(format!("`{other}` is not part of a colour")),
        }
    }
    Ok(paint)
}

/// Where a form stands, from microbricks (which may end in a half) to the
/// game's units, of which there are two to a microbrick.
pub(super) fn placed(value: &Value) -> Result<[i32; 3], String> {
    let at: Vec<f64> = value.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let at = <[f64; 3]>::try_from(at).map_err(|_| "place is three numbers: x, y and z in microbricks")?;
    if at.iter().any(|v| !v.is_finite() || v.abs() > brickloft_core::spec::MAX_SPAN) {
        return Err(format!("place is within {} microbricks of the middle", brickloft_core::spec::MAX_SPAN));
    }
    Ok(at.map(|v| (v * 2.0).round() as i32))
}

/// The most legs one flight of the camera may have, the longest one leg
/// may take in seconds, and the furthest from the middle of the world the
/// camera may be sent, in microbricks.
pub(super) const MAX_LEGS: usize = 32;
pub(super) const MAX_SECONDS: f64 = 30.0;
pub(super) const FURTHEST: f64 = 5000.0;

/// Numbers to three places, as Claude is told them.
pub(super) fn rounded(p: DVec3) -> [f64; 3] {
    p.to_array().map(|v| (v * 1000.0).round() / 1000.0)
}

/// Refuses added points on any form but a lawn, where they are the touches
/// of its brush. They were removed from every other form, which they pulled
/// out of shape, because they gave bad results there (and a save of another
/// form with any is refused: see `ReadError::PullsOffGrass`).
pub(super) fn lawn_only(spec: &Spec) -> Result<(), String> {
    if spec.is_grass() {
        Ok(())
    } else {
        Err("only a lawn (form landscape) takes added points, as the touches of its brush on the ground; no other form has them".into())
    }
}

/// Three numbers out of a tool's arguments, each within `limit` of zero.
pub(super) fn three(value: Option<&Value>, name: &str, limit: f64) -> Result<[f64; 3], String> {
    let given: Vec<f64> = value.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let given = <[f64; 3]>::try_from(given).map_err(|_| format!("{name} is three numbers: x, y and z in microbricks"))?;
    if given.iter().any(|v| !v.is_finite() || v.abs() > limit) {
        return Err(format!("{name} is within {limit} microbricks of the middle of the world"));
    }
    Ok(given)
}

/// The box a form's bricks fill: its low and high corners within its grid,
/// in microbricks, and its eight corners' extent in the world, which for a
/// grid at an angle is not the same box.
pub(super) struct Extent {
    pub(super) low: DVec3,
    pub(super) high: DVec3,
    pub(super) world_low: DVec3,
    pub(super) world_high: DVec3,
}

impl Extent {
    pub(super) fn centre_in_world(&self, spec: &Spec) -> DVec3 {
        out_of_grid(spec, (self.low + self.high) / 2.0)
    }
}

/// Each form's extent, the one being edited first; `None` for one with no bricks.
pub(super) fn extents(state: &State) -> Vec<Option<Extent>> {
    let forms = state.forms();
    let bounds = std::iter::once(state.bounds).chain(state.others.iter().map(|o| o.bounds));
    forms
        .iter()
        .zip(bounds)
        .map(|((spec, _, place), bounds)| {
            let (lo, hi) = bounds?;
            // where it stands is in units, of which there are two to a microbrick
            let stands = DVec3::from_array(place.map(|u| u as f64 / 2.0));
            let (low, high) = (DVec3::from_array(lo.map(|v| v as f64)) + stands, DVec3::from_array(hi.map(|v| v as f64)) + stands);
            let corners = (0..8).map(|c| out_of_grid(spec, DVec3::new(if c & 1 == 0 { low.x } else { high.x }, if c & 2 == 0 { low.y } else { high.y }, if c & 4 == 0 { low.z } else { high.z })));
            let (world_low, world_high) = corners.fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
            Some(Extent { low, high, world_low, world_high })
        })
        .collect()
}

/// The workspace as Claude is told it: every form, the one being edited first.
pub(super) fn workspace(state: &State) -> Value {
    let forms = state.forms();
    let built: Vec<_> = std::iter::once(&*state.built).chain(state.others.iter().map(|o| &*o.built)).collect();
    // (a form set down without bricks, a plant of a Randomize, while its bricks are built behind the window: see `State::build_owed`)
    let building: Vec<bool> = std::iter::once(false).chain(state.others.iter().map(|o| o.owed)).collect();
    let extents = extents(state);
    // (why a form has no bricks, asked here: a mesh's answer is kept by the one place that remembers the last mesh read, see `import::built`)
    let problems: Vec<Option<String>> = (0..forms.len())
        .map(|index| {
            if index == 0 {
                state.problem.clone()
            } else if built[index].bricks.is_empty() && !building[index] {
                crate::import::built(&crate::state::fitted(state.most_cells, &forms[index].0)).err()
            } else {
                None
            }
        })
        .collect();
    // Each form told, on every core: each is its settings written out and
    // its counts, a function of the form alone, and a landscape's 771
    // forms one after another were 60 to 70 ms of the window's thread in
    // the frame a Randomize was answered in, and in each get_workspace
    // (finish42). What only the form being edited has, from the editor, is
    // put in after.
    let one = |index: usize| {
        let ((spec, paint, place), built) = (&forms[index], built[index]);
        // (a picture's line is its PNG in base64, hundreds of kilobytes: told by its sizes, and in full in `canvas_picture`)
        let settings: Map<String, Value> = spec_text(spec).lines().filter_map(|line| line.split_once(" = ").or_else(|| line.split_once(" ="))).map(|(k, v)| (k.to_string(), Value::String(if k == "picture" { v.split_whitespace().take(6).collect::<Vec<_>>().join(" ") + " (picture)" } else { v.trim().to_string() }))).collect();
        let mut told = json!({
            "index": index,
            "being_edited": index == 0,
            "settings": settings,
            "grid_degrees": degrees_from_grid(spec.grid),
            "colour": {
                "mode": paint.mode.word(),
                "colours": paint.colours.iter().map(hex_of).collect::<Vec<_>>(),
                "runs_along": (["x", "y", "z"][paint.axis.min(2)]),
                "stripe_width": paint.width,
            },
            "place": place.map(|u| u as f64 / 2.0),
            "points": spec.points.iter().map(|p| rounded(*p)).collect::<Vec<_>>(),
            "added_points": spec.pulls.iter().map(|(at, by)| json!({ "at": rounded(*at), "pulled_by": rounded(*by) })).collect::<Vec<_>>(),
            "box_in_grid": extents[index].as_ref().map(|e| json!({ "low": rounded(e.low), "high": rounded(e.high), "size": rounded(e.high - e.low) })),
            "box_in_world": extents[index].as_ref().map(|e| json!({ "low": rounded(e.world_low), "high": rounded(e.world_high), "centre": rounded(e.centre_in_world(spec)) })),
            // (a glazed dome's windows may have fewer corners than its glass asks for, at its size)
            "glass_corners_used": brickloft_core::glass::corners_used(spec),
            // (what a stained form is drawn in: the picture the seed chose for Any, or coloured pieces where it has no face for one)
            "glass_subject_used": brickloft_core::glass::subject_used(spec).and_then(|used| brickloft_core::glass::SUBJECTS.iter().find(|s| s.0 == used)).map(|s| s.1),
            // (and how its coloured pieces are laid out, random or striped: a band's own stripes where Any is asked)
            "glass_pattern_used": (brickloft_core::glass::subject_used(spec) == Some(brickloft_core::glass::Subject::Geometric)).then(|| brickloft_core::glass::pattern_used(spec)).and_then(|used| brickloft_core::glass::PATTERNS.iter().find(|p| p.0 == used)).map(|p| p.1),
            "bricks": built.bricks.len() + built.turned.iter().map(|part| part.bricks.len()).sum::<usize>(),
            // (of them, those on grids of their own, turned to follow a curved wall: see `brickloft_core::curved`)
            "turned_grids": built.turned.len(),
            // (of them, the game's poles, round and octagonal bricks and rounded microbricks: furniture lays them where a part is round)
            "round_bricks": built.bricks.iter().filter(|b| b.is_special()).count(),
            "discrepancy_percent": if built.solid > 0.0 { Value::from((10000.0 * built.error / built.solid).round() / 100.0) } else { Value::Null },
            "not_built_because": problems[index],
            // (its bricks, box and counts are none yet, and not what it will have)
            "still_building": building[index],
            // (the form being edited's landscape edge, below)
            "landscape_edge": Value::Null,
            // (and the form being edited's Pillar height, below)
            "pillar_height": Value::Null,
        });
        // (and its notes, below)
        for (name, _) in State::NOTES {
            told[name] = Value::Null;
        }
        told
    };
    let mut listed: Vec<Value> = brickloft_core::par::Threads::available().map_ranges(forms.len(), 64, |range| range.map(one).collect::<Vec<Value>>()).concat();
    // (a landscape's edge: how far lowering its ground grew it past its points, and where its dots are, on that edge)
    listed[0]["landscape_edge"] = json!(state.landscape_edge().map(|(grown, dots)| json!({ "grown_past_points": (grown * 100.0).round() / 100.0, "dots": dots.iter().map(|d| rounded(*d)).collect::<Vec<_>>() })));
    // (how high an arch on legs stands on them, as the panel's Pillar height says it: where it stands, which its settings do not hold)
    listed[0]["pillar_height"] = json!(state.arch_pillar_height());
    // (why a setting of the form being edited fell back or is held back, each note the panel shows: see `State::NOTES`)
    for (name, note) in State::NOTES {
        listed[0][name] = json!(note(state));
    }
    // (a Canvas: its settings, its prompt, its picture, what it needs and the generator's job)
    listed[0]["canvas_picture"] = json!(state.picture_summary());
    // (a setting of this computer and not of any form: see `State::most_cells`)
    // (and whether frames rest in the background, and how many have: see `rest`)
    let mut told = json!({ "forms": listed, "most_cells_in_one_form": state.most_cells, "most_plant_bricks": state.most_plant_bricks.0, "rest_in_background": state.rest_in_background, "frames_rested": state.frames_rested });
    let left = building.iter().filter(|b| **b).count();
    if left > 0 {
        told["forms_still_building"] = json!(left);
        told["building"] = json!(format!("{left} of the forms (each marked still_building) are being built behind the window and have no bricks yet: get_jobs tells how far they have got, and take_screenshot waits for them."));
    }
    told
}

/// A brick's colour from `#rrggbb` or `#rrggbbaa` (an alpha under ff is the game's glass).
pub(super) fn brick_colour(text: &str) -> Result<[u8; 4], String> {
    let hex = text.trim_start_matches('#');
    let byte = |k: usize| hex.get(2 * k..2 * k + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
    match hex.len() {
        6 => Some([byte(0), byte(1), byte(2), Some(255)]),
        8 => Some([byte(0), byte(1), byte(2), byte(3)]),
        _ => None,
    }
    .and_then(|c| Some([c[0]?, c[1]?, c[2]?, c[3]?]))
    .ok_or(format!("colour is #rrggbb or #rrggbbaa, not {text}"))
}

/// Carry out one tool call on the workspace. `Ok` is what to tell Claude,
/// `Err` why it was not done; nothing is changed by a call that fails.
pub fn apply(state: &mut State, name: &str, arguments: &Value, now_ms: impl Fn() -> f64 + Copy) -> Result<String, String> {
    // Whether a change is built before the answer is given, as every change
    // is unless `update_form` is told `wait: false`. The form is then built
    // behind the window, as a change the player makes in the panel is,
    // with its progress bar; `get_jobs` tells how far it has got and
    // `cancel_job` stops it. A tree some times its usual size takes
    // seconds to build, all of them with the editor held and the window
    // not drawn while a call waits for it.
    let waited = name != "update_form" || arguments.get("wait").and_then(Value::as_bool).unwrap_or(true);
    // (each change is built here as the editor builds it, held to this computer's "Most cells in one form": see `state::fitted`)
    let most = state.most_cells;
    let index = |forms: &[Placed]| -> Result<usize, String> {
        let index = arguments.get("index").and_then(Value::as_u64).ok_or("index is the form's place in the list get_workspace gives")? as usize;
        if index < forms.len() { Ok(index) } else { Err(format!("there is no form {index}: the workspace has {}", forms.len())) }
    };
    let no_settings = Map::new();
    let settings = match arguments.get("settings") {
        None | Some(Value::Null) => &no_settings,
        Some(given) => given.as_object().ok_or("settings is an object of names and values")?,
    };
    let mut forms = state.forms();
    // what asks about the workspace or moves the camera, and changes no form
    match name {
        // a recording of the window (see `gif`): into the pictures folder and nowhere else, whatever is asked
        "start_gif" => {
            let chosen = |named: &str, among: &[&str]| match arguments.get(named) {
                None | Some(Value::Null) => Ok(None),
                Some(given) => among.iter().position(|one| given.as_str() == Some(one) || given.as_u64().is_some_and(|n| n.to_string() == *one)).map(Some).ok_or(format!("{named} is one of {}", among.join(", "))),
            };
            let (size, rate) = (chosen("size", &["full", "half", "third"])?, chosen("rate", &["10", "20", "25"])?);
            (state.gif.size, state.gif.rate) = (size.unwrap_or(state.gif.size), rate.unwrap_or(state.gif.rate));
            let panel = arguments.get("panel").and_then(Value::as_bool).unwrap_or(true);
            let limits = state.gif.limits();
            return state.gif.start(panel, now_ms()).map(|said| format!("{said}. It records until stop_gif, or stops by itself at {} (the panel's Longest recording).", limits.said()));
        }
        "stop_gif" => {
            if !state.gif.recording() {
                return Err("Nothing is being recorded".into());
            }
            return match state.gif.wait(now_ms()) {
                Some(crate::gif::Said::Done(said)) => {
                    state.toast = Some((said.clone(), None));
                    Ok(format!("{said}. {}", state.gif.cost))
                }
                Some(crate::gif::Said::Failed(why)) => Err(why),
                None => Err("Nothing is being recorded".into()),
            };
        }
        "get_camera" => {
            let (at, looking) = state.camera_at;
            let looking = DVec3::from_array(looking);
            return Ok(json!({
                "position": rounded(DVec3::from_array(at)),
                "looking_along": rounded(looking),
                "heading_degrees": (looking.y.atan2(looking.x).to_degrees() * 10.0).round() / 10.0,
                "tilt_degrees": (looking.z.clamp(-1.0, 1.0).asin().to_degrees() * 10.0).round() / 10.0,
                "legs_still_to_fly": state.flight.len(),
            })
            .to_string());
        }
        "move_camera" => {
            let path = arguments.get("path").and_then(Value::as_array).filter(|p| (1..=MAX_LEGS).contains(&p.len())).ok_or(format!("path is a list of one to {MAX_LEGS} places"))?;
            let mut legs = Vec::new();
            for leg in path {
                let to = three(leg.get("position"), "position", FURTHEST)?;
                let look_at = three(leg.get("look_at"), "look_at", FURTHEST)?;
                let seconds = match leg.get("seconds") {
                    None | Some(Value::Null) => 0.0,
                    Some(given) => given.as_f64().filter(|s| (0.0..=MAX_SECONDS).contains(s)).ok_or(format!("seconds is from 0 to {MAX_SECONDS}"))?,
                };
                legs.push(Leg { to, look_at, seconds });
            }
            // a new flight takes the place of one still being flown
            state.flight = legs.into();
            let whole: f64 = state.flight.iter().map(|l| l.seconds).sum();
            return Ok(format!("The camera is on its way: {} leg{}, {whole} seconds in all. A screenshot asked for now is taken once it has arrived.", state.flight.len(), if state.flight.len() == 1 { "" } else { "s" }));
        }
        "set_view" => {
            let flag = |name: &str| -> Result<Option<bool>, String> {
                match arguments.get(name) {
                    None | Some(Value::Null) => Ok(None),
                    Some(given) => given.as_bool().map(Some).ok_or(format!("{name} is true or false")),
                }
            };
            let number = |name: &str, low: f64, high: f64| -> Result<Option<f64>, String> {
                match arguments.get(name) {
                    None | Some(Value::Null) => Ok(None),
                    Some(given) => given.as_f64().filter(|v| (low..=high).contains(v)).map(Some).ok_or(format!("{name} is a number from {low} to {high}")),
                }
            };
            // all read before any is set, so that a request with a mistake in it changes nothing
            let (rulers, rings, arrows, dots) = (flag("rulers")?, flag("rings")?, flag("arrows")?, flag("dots")?);
            let floor = number("floor_below", 0.0, 40.0)?;
            // (what the brick bar's search box holds: the bar shows only the bricks it matches, as when the player types it)
            let search = match arguments.get("brick_search") {
                None | Some(Value::Null) => None,
                Some(given) => Some(given.as_str().filter(|s| s.chars().count() <= 100).ok_or("brick_search is text of 100 characters at most")?.to_string()),
            };
            if let Some(search) = search {
                state.brick_search = search;
            }
            state.show_ruler = rulers.unwrap_or(state.show_ruler);
            state.show_rings = rings.unwrap_or(state.show_rings);
            state.show_arrows = arrows.unwrap_or(state.show_arrows);
            state.show_dots = dots.unwrap_or(state.show_dots);
            state.floor_gap = floor.unwrap_or(state.floor_gap);
            state.scene += 1;
            return Ok(json!({ "rulers": state.show_ruler, "rings": state.show_rings, "arrows": state.show_arrows, "dots": state.show_dots, "floor_below": state.floor_gap, "brick_search": state.brick_search }).to_string());
        }
        // (answered by the connection's thread when called over the socket: see `Board`)
        "get_jobs" => return Ok(jobs_told(&state.jobs(), crate::now_ms())),
        "list_meshes" => {
            let meshes: Vec<Value> = crate::import::listed().into_iter().map(|(name, bytes)| json!({ "name": name, "bytes": bytes })).collect();
            return Ok(json!({ "meshes": meshes }).to_string());
        }
        "measure_between" => {
            let which = |name: &str| -> Result<usize, String> {
                let index = arguments.get(name).and_then(Value::as_u64).ok_or(format!("{name} is a form's place in the list get_workspace gives"))? as usize;
                if index < forms.len() { Ok(index) } else { Err(format!("there is no form {index}: the workspace has {}", forms.len())) }
            };
            let (from, to) = (which("from")?, which("to")?);
            let extents = extents(state);
            let (Some(a), Some(b)) = (&extents[from], &extents[to]) else {
                let building = [from, to].iter().any(|&k| k > 0 && state.others.get(k - 1).is_some_and(|o| o.owed));
                return Err(if building { "one of the two is still being built behind the window and has no bricks yet: ask again once get_jobs shows the plants built".into() } else { "one of the two has no bricks to measure".into() });
            };
            let (ca, cb) = (a.centre_in_world(&forms[from].0), b.centre_in_world(&forms[to].0));
            // how far apart the two boxes are along each axis: less than nothing where they overlap
            let gap = |lo_a: DVec3, hi_a: DVec3, lo_b: DVec3, hi_b: DVec3| rounded((lo_b - hi_a).max(lo_a - hi_b));
            let same_grid = forms[from].0.on_grid == forms[to].0.on_grid;
            return Ok(json!({
                "centre_to_centre_in_world": rounded(cb - ca),
                "distance_between_centres": ((cb - ca).length() * 1000.0).round() / 1000.0,
                "gap_between_boxes_in_world": gap(a.world_low, a.world_high, b.world_low, b.world_high),
                "on_the_same_grid": same_grid,
                "gap_between_boxes_in_their_grid": if same_grid { Value::from(gap(a.low, a.high, b.low, b.high).to_vec()) } else { Value::Null },
            })
            .to_string());
        }
        _ => {}
    }
    match name {
        // (only asks: told as the rest are, once the workspace is current, but with nothing counted as changed)
        "get_workspace" => {
            state.refresh(now_ms);
            // (the plants built since the last frame are put in place, and those still building are told as such: it waits for none of them)
            state.build_owed();
            return Ok(workspace(state).to_string());
        }
        "add_form" => {
            if forms.len() >= MAX_FORMS {
                return Err(format!("the workspace is full at {MAX_FORMS} forms"));
            }
            if !settings.contains_key("form") {
                return Err("settings needs at least `form`: the kind of form to add".into());
            }
            let mut spec = changed(&Spec::default(), settings)?;
            let form = crate::state::Menu::of(spec.form);
            // (a form given no size is the size the editor starts one at: see `state::usual_sizes`)
            crate::state::usual_sizes(form, &mut spec, |key| settings.contains_key(key));
            // (and a hedge, reeds or a lawn given no line and no length lies three times as long as it reaches to a side, as `State::lay_tree` lays it)
            let along = match form {
                crate::state::Menu::Plant => brickloft_core::tree::Tree::lies_along(spec.tree.kind),
                crate::state::Menu::Landscape => true,
                _ => false,
            };
            if along && !settings.contains_key("stretch") && spec.points.len() < 2 {
                spec.stretch.x = brickloft_core::tree::HEDGE_LENGTH;
            }
            if form == crate::state::Menu::Imported && spec.import.name.is_empty() {
                return Err("an imported form needs `import`: the name of a mesh in the imports folder, as list_meshes gives it".into());
            }
            if spec.points.is_empty() {
                // set down where the editor would set one down
                let (points, weights) = crate::state::usual_points(form, crate::state::half_height(form, &spec));
                spec.points = points;
                if spec.weights.is_empty() {
                    spec.weights = weights;
                }
            }
            // (a landscape is the area inside its dots: four round one point, or the area a strip or a reach given describes, see `state::lay_lawn`)
            if form == crate::state::Menu::Landscape {
                crate::state::lay_lawn(&mut spec);
                // (its points as given, or laid round one, are its size at 100%: see `state::scale_area`)
                crate::state::scale_area(&mut spec, 100);
            }
            stained_start(None, &mut spec, settings);
            // (a landscape's settings as the panel's would have them, from a lawn's start: a Winter pond frozen, a plated lawn on the studs and its rivers wide enough for plates, see `state::follow_landscape`)
            let asked = asked(settings, &spec.grass);
            let started = brickloft_core::grass::Grass::default();
            let landscape = form == crate::state::Menu::Landscape;
            let followed = if landscape { crate::state::follow_landscape(&started, &asked, &mut spec.grass, &mut Paint::default(), true) } else { Default::default() };
            crate::import::built(&crate::state::fitted(most, &spec))?;
            let paint = arguments.get("colour").map(|c| recoloured(&Paint::default(), c)).transpose()?;
            let place = arguments.get("place").map(placed).transpose()?;
            state.record();
            // set down where asked, or else beside what is there, and edited
            // (a form with colours of its own given none comes in them, as it does from the panel: see `state::own_paint`)
            let own = crate::state::own_paint(None, &spec, &Paint::default());
            // (set down where it is asked to be, so that it is joined to what it is set in as it is built: see `State::add_form_at`)
            state.add_form_at(spec, place);
            // (where it was set down, onto the studs if it is plated)
            state.place = state.on_studs(state.place);
            state.keep_notes(&started, &followed);
            if let Some(paint) = paint.or(own) {
                state.paint = paint;
            }
        }
        "update_form" => {
            let at = index(&forms)?;
            let (spec, paint, place) = &mut forms[at];
            let was = spec.clone();
            *spec = changed(spec, settings)?;
            stained_start(Some(&was), spec, settings);
            // (built here, to refuse what cannot be built, unless it is to be built behind the window: see below)
            if waited {
                crate::import::built(&crate::state::fitted(most, spec))?;
            }
            // (colours given win; else those a form takes on becoming what it now is, in one order with `add_form` and the panel)
            let own = match arguments.get("colour") {
                Some(colour) => Some(recoloured(paint, colour)?),
                None => crate::state::own_paint(Some(&was), spec, paint),
            };
            let colours_set = own.is_some();
            if let Some(own) = own {
                *paint = own;
            }
            if let Some(to) = arguments.get("place") {
                // (a place given is on the studs if the form is a plated landscape, as a move in the panel puts it)
                *place = crate::state::on_studs(spec, placed(to)?);
            }
            // (and what a landscape's change sets beyond itself, as the panel does it: see `state::follow_landscape`)
            let stood = *place;
            let followed = if spec.form == brickloft_core::spec::Form::Landscape { crate::state::follow_landscape(&was.grass, &asked(settings, &was.grass), &mut spec.grass, paint, colours_set) } else { Default::default() };
            // (and its dots and touches moved for a new Area Size, as the panel's slider moves them: see `state::scale_area`)
            if spec.form == brickloft_core::spec::Form::Landscape {
                crate::state::scale_area(spec, was.grass.area);
            }
            // (a landscape given a new climate is planted again for it, as the panel's Climate list does: see `State::replant`)
            let landscape = spec.form == brickloft_core::spec::Form::Landscape;
            let climate = landscape && spec.grass.climate != was.grass.climate;
            let (lawn, soft, grass) = (*place, spec.grass.soft, spec.grass);
            if followed.soft {
                crate::state::State::soften(&mut forms, lawn, soft);
            }
            // (and its plants follow ground the change moved under them, as the panel's do: see `State::follow_ground`; asked only of a landscape with plants Randomize set, as making it the form being edited reorders the forms)
            let regrow = landscape && grass != was.grass && forms.iter().any(|(spec, _, place)| crate::state::State::marked_from(spec, *place, stood));
            state.open(forms);
            if at == 0 {
                state.keep_notes(&was.grass, &followed);
            }
            if climate || regrow {
                if at > 0 {
                    state.activate(at - 1);
                }
                // (planted again once: for the ground, in the new climate's plants, or for the climate on the same ground)
                if state.follow_ground(stood).is_none() && climate {
                    state.replant();
                }
            }
        }
        // One dot of a form, as the mouse moves one: a point the form is
        // drawn through, or a touch of a lawn's brush. The
        // whole list could be sent through `update_form` instead, which
        // means reading it, changing one entry and writing every entry
        // back in the text a save keeps them in: arithmetic and copying
        // that a caller gets wrong, for what is one drag in the editor.
        "move_point" => {
            let at = index(&forms)?;
            let which = arguments.get("point").and_then(Value::as_u64).ok_or("point is the number of one of the form's points, counted from 0")? as usize;
            let to = three(arguments.get("to"), "to", brickloft_core::spec::MAX_SPAN)?;
            let spec = &mut forms[at].0;
            let count = spec.points.len();
            *spec.points.get_mut(which).ok_or(format!("the form has {count} points, numbered from 0"))? = DVec3::from_array(to);
            crate::import::built(&crate::state::fitted(most, spec))?;
            state.open(forms);
        }
        "add_pull_point" => {
            let at = index(&forms)?;
            let hold = three(arguments.get("at"), "at", brickloft_core::spec::MAX_SPAN)?;
            let by = three(arguments.get("pulled_by"), "pulled_by", brickloft_core::spec::MAX_SPAN)?;
            let spec = &mut forms[at].0;
            lawn_only(spec)?;
            if spec.pulls.len() >= brickloft_core::spec::MOST_TOUCHES {
                return Err(format!("a lawn takes at most {} touches", brickloft_core::spec::MOST_TOUCHES));
            }
            spec.pulls.push((DVec3::from_array(hold), DVec3::from_array(by)));
            if let Some(reach) = arguments.get("reach").filter(|r| !r.is_null()) {
                spec.pull_reach = reach.as_f64().filter(|r| (1.0..=brickloft_core::spec::MAX_SPAN).contains(r)).ok_or("reach is a number of microbricks, 1 or more")?;
            }
            brickloft_core::spec::build(&crate::state::fitted(most, spec))?;
            state.open(forms);
        }
        "move_pull_point" | "remove_pull_point" => {
            let at = index(&forms)?;
            let which = arguments.get("added_point").and_then(Value::as_u64).ok_or("added_point is the number of one of the form's added points, counted from 0")? as usize;
            let spec = &mut forms[at].0;
            lawn_only(spec)?;
            let count = spec.pulls.len();
            if which >= count {
                return Err(format!("the form has {count} added points, numbered from 0"));
            }
            // (moved over the ground as dragging its dot moves it: a river's point bends the river, a pond's point its shore, and a river stays joined to its pond, see `brickloft_core::spec::move_touch`)
            let moved = arguments.get("to").filter(|to| !to.is_null()).map(|to| three(Some(to), "to", brickloft_core::spec::MAX_SPAN)).transpose()?;
            let changed = arguments.get("pulled_by").filter(|by| !by.is_null()).map(|by| three(Some(by), "pulled_by", brickloft_core::spec::MAX_SPAN)).transpose()?;
            if name == "remove_pull_point" {
                spec.pulls.remove(which);
            } else {
                if moved.is_none() && changed.is_none() {
                    return Err("give pulled_by, what the touch now does, or to, where it now is, or both".into());
                }
                if let Some(by) = changed {
                    spec.pulls[which].1 = DVec3::from_array(by);
                }
                if let Some(to) = moved {
                    brickloft_core::spec::move_touch(spec, which, brickloft_core::DVec2::new(to[0], to[1]));
                }
            }
            brickloft_core::spec::build(&crate::state::fitted(most, spec))?;
            let shaped = name == "move_pull_point" && forms[at].0.pulls.get(which).is_some_and(|(_, by)| brickloft_core::spec::is_shaped(*by));
            state.open(forms);
            // (and a river's or pond's point moved on the form being edited is the touch the panel changes, its river's line drawn, as after a drag: see `State::guide_dots`)
            if shaped && at == 0 {
                state.touched = Some(which);
            }
        }
        "line_up_arch" => {
            let at = index(&forms)?;
            if at > 0 {
                state.activate(at - 1);
            }
            if !state.askew() {
                return Err("that form is not an arch at an angle to its grid: its two feet must differ along both x and y".into());
            }
            state.record();
            if !state.line_up() {
                return Err("an arch that has been given quarter turns cannot be lined up; set `turned` back to 16 first".into());
            }
        }
        "level_arch_feet" => {
            let at = index(&forms)?;
            if at > 0 {
                state.activate(at - 1);
            }
            if !state.uneven_feet() {
                return Err("that form is not an arch with its feet at different heights: they are level already, or it is not an arch".into());
            }
            state.record();
            state.level_feet();
        }
        "set_pillar_height" => {
            let at = index(&forms)?;
            let height = arguments.get("height").and_then(Value::as_f64).filter(|h| (0.0..=brickloft_core::spec::MAX_SPAN).contains(h)).ok_or("height is a number of microbricks, 0 or more")?;
            if at > 0 {
                state.activate(at - 1);
            }
            if state.arch_pillar_height().is_none() {
                return Err("that form is not an arch with legs: give it `legs` first".into());
            }
            state.record();
            state.set_arch_pillar_height(height);
        }
        "remove_form" => {
            let at = index(&forms)?;
            if forms.len() == 1 {
                return Err("the last form stays: a workspace is never empty. Change it instead.".into());
            }
            forms.remove(at);
            state.open(forms);
        }
        "select_form" => {
            let at = index(&forms)?;
            if at > 0 {
                state.activate(at - 1);
            }
        }
        // What Copy to Clipboard would copy, saved as a world in the game's
        // worlds folder (see `world`). Written here and not behind the
        // window: the answer is the file, and a save of 113,000 bricks
        // takes about a second (the test of `world`).
        "save_world" => {
            let name = arguments.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).ok_or("name is the world's name; its file in the game's worlds folder is that name with .brdb")?;
            let replace = arguments.get("replace").and_then(Value::as_bool).unwrap_or(false);
            // The Z offset above the ground, where every world is set (see
            // `world::on_ground`), in microbricks whole or ending in a half,
            // as every length MCP is given; in game units, two to a
            // microbrick, as `world::save` takes it.
            let most = brickloft_core::spec::MAX_SPAN;
            let offset = match arguments.get("z_offset") {
                None => 0,
                Some(v) => v.as_f64().map(|v| v * 2.0).filter(|u| u.fract() == 0.0 && u.abs() <= 2.0 * most).ok_or(format!("z_offset is a number of microbricks, whole or ending in a half (2.5), within {most} of 0"))? as i32,
            };
            // (every brick, those of plants still waiting to be built among them, as a copy has)
            state.build_owed_now();
            let (bricks, forms) = state.copied();
            let turned = state.turned_copied();
            let folder = crate::world::folder()?;
            let saved = crate::world::save_with(&bricks, &forms, &turned, &folder.path, name, replace, offset).map_err(|e| match e {
                crate::world::NotSaved::Taken(path) => format!("a world is already saved as {}. Call save_world again with replace: true to replace it, or give another name", path.display()),
                crate::world::NotSaved::Failed(why) => format!("Not saved as a world: {why}"),
            })?;
            let said = crate::world::told(&saved, &folder);
            state.toast = Some((said, None));
            return Ok(json!({ "saved": saved.path.display().to_string(), "bricks": saved.bricks, "bytes": saved.bytes, "z_offset": f64::from(offset) / 2.0, "raised": f64::from(saved.raise) / 2.0, "outside_the_games_folder": folder.fallback }).to_string());
        }
        // A Canvas's picture: generated from a prompt on this computer, or
        // read from a file (see `state::canvas`). Each acts on the form
        // being edited.
        #[cfg(not(target_arch = "wasm32"))]
        "generate_canvas_picture" => {
            if arguments.get("cancel").and_then(Value::as_bool).unwrap_or(false) {
                return if state.cancel_generation() { Ok(format!("The picture being made is cancelled. {}", workspace(state))) } else { Err("no picture is being made".into()) };
            }
            if let Some(prompt) = arguments.get("prompt") {
                let prompt = prompt.as_str().ok_or("prompt is text")?;
                if prompt.chars().count() > brickloft_core::canvas::picture::MOST_PROMPT || prompt.chars().any(char::is_control) {
                    return Err(format!("prompt is one line of at most {} characters", brickloft_core::canvas::picture::MOST_PROMPT));
                }
                state.spec.picture.prompt = prompt.to_string();
            }
            if let Some(seed) = arguments.get("seed") {
                state.spec.picture.seed = seed.as_u64().filter(|s| *s <= u32::MAX as u64).ok_or("seed is a whole number from 0 to 4294967295")? as u32;
            }
            // (for the face named, with one picture a face; the face picked otherwise, or the form's own picture)
            let to = state.face_asked(arguments.get("face").map(|f| f.as_str().ok_or("face is a face's name, as get_workspace's canvas_picture faces lists them")).transpose()?)?;
            // (the face named is picked, in the panel too, as the player picks one there)
            state.canvas_face = to.or(state.canvas_face);
            state.check_generator();
            state.toast = Some(("Claude: generate a picture".into(), None));
            state.generate_for(crate::generator::Purpose::New, to)?;
            return Ok(format!("Started: the generator is drawing the picture, which takes from seconds to a minute; get_workspace's canvas_picture tells how far it has got, and the Canvas takes the picture when it is done. {}", workspace(state)));
        }
        #[cfg(not(target_arch = "wasm32"))]
        "open_canvas_image" => {
            let path = arguments.get("path").and_then(Value::as_str).ok_or("path is a PNG or JPG file's full path")?;
            let path = std::path::Path::new(path);
            if !path.extension().is_some_and(|e| crate::image_file::TAKEN.iter().any(|t| e.eq_ignore_ascii_case(t))) {
                return Err("path is a .png, .jpg or .jpeg file".into());
            }
            let face = arguments.get("face").map(|f| f.as_str().ok_or("face is a face's name, as get_workspace's canvas_picture faces lists them")).transpose()?;
            let said = state.open_picture(path, face)?;
            // (built before the answer, as every change is: answered unbuilt, it told the bricks the Canvas had before the picture, and the next
            // change, even one of Transparency alone, which builds nothing, was the first to lay the picture, so a recolour moved bricks)
            state.scene += 1;
            state.refresh(now_ms);
            return Ok(format!("{said}. {}", workspace(state)));
        }
        "cancel_job" => {
            let word = arguments.get("job").and_then(Value::as_str).unwrap_or("");
            let what = crate::jobs::Cancel::of_word(word).ok_or("job is the `cancel` word get_jobs gives a job that can be stopped: build, plants, search, mesh, report or copy")?;
            let said = state.cancel(what)?;
            return Ok(format!("{said}. {}", workspace(state)));
        }
        "randomize_lawn" => {
            let (seed, density) = randomize_asked(state, arguments)?;
            let made = state.randomize_lawn(seed, density);
            return randomized(state, made, now_ms);
        }
        "clear_plants" => {
            let at = index(&forms)?;
            if forms[at].0.form != brickloft_core::spec::Form::Landscape {
                return Err("that form is not a landscape: clear_plants takes away the plants randomize_lawn set on a lawn (form `landscape`)".into());
            }
            if at > 0 {
                state.activate(at - 1);
            }
            let gone = state.clear_plants();
            state.refresh(now_ms);
            let mut told = workspace(state);
            told["plants_cleared"] = json!(gone);
            return Ok(told.to_string());
        }
        // The Bricks form, brick by brick (see `state::bricks`). Each change
        // is refused whole, with why, if it would overlap a brick on the
        // form's grid or make a size the game has not got of an asset.
        "list_brick_assets" => {
            let assets: Vec<Value> = brickloft_core::bricks::CATALOGUE.iter().map(|a| {
                let sizes = match a.sizes {
                    brickloft_core::bricks::Sizes::Fixed(size) => json!({ "fixed": size }),
                    brickloft_core::bricks::Sizes::Free { least, step } => json!({ "least": least, "step": step, "most": brickloft_core::bricks::MOST }),
                };
                json!({ "asset": a.name, "label": a.label, "sizes": sizes, "usual": a.usual })
            }).collect();
            return Ok(json!({ "assets": assets, "note": "sizes are in microbricks along the brick's own x, y and z; a step of 0 is an axis it is not resized along" }).to_string());
        }
        "list_bricks" | "place_brick" | "move_bricks" | "resize_brick" | "turn_bricks" | "delete_bricks" => {
            let at = index(&forms)?;
            if forms[at].0.form != brickloft_core::spec::Form::Bricks {
                return Err(format!("form {at} is not a Bricks form: add one with add_form and `form = bricks`"));
            }
            if at > 0 {
                state.activate(at - 1);
            }
            let numbers = |key: &str| -> Result<Vec<usize>, String> { arguments.get(key).and_then(Value::as_array).ok_or(format!("{key} is a list of brick numbers from list_bricks"))?.iter().map(|n| n.as_u64().map(|n| n as usize).ok_or(format!("{key} is a list of whole numbers"))).collect() };
            let whole3 = |key: &str| -> Result<[i32; 3], String> { let v: Vec<i32> = arguments.get(key).and_then(Value::as_array).ok_or(format!("{key} is three whole numbers"))?.iter().filter_map(|n| n.as_i64()).filter(|n| n.abs() <= 1_000_000).map(|n| n as i32).collect(); <[i32; 3]>::try_from(v).map_err(|_| format!("{key} is three whole numbers")) };
            // A place or a move of a placed brick, in microbricks that may end
            // in a half, as every length MCP is given; in units, two to a
            // microbrick, as the bricks stand (`brickloft_core::bricks::Brick::low`).
            let halves3 = |key: &str| -> Result<[i32; 3], String> {
                let wrong = || format!("{key} is three numbers of microbricks, each whole or ending in a half (2.5)");
                let v: Vec<i32> = arguments.get(key).and_then(Value::as_array).ok_or_else(wrong)?.iter().map(|n| n.as_f64().map(|n| n * 2.0).filter(|u| u.fract() == 0.0 && u.abs() <= 2_000_000.0).map(|u| u as i32).ok_or_else(wrong)).collect::<Result<_, _>>()?;
                <[i32; 3]>::try_from(v).map_err(|_| wrong())
            };
            match name {
                "list_bricks" => {
                    let listed: Vec<Value> = state.spec.bricks.iter().enumerate().map(|(n, b)| json!({ "brick": n, "asset": b.asset().name, "orientation": b.orientation, "low": b.low.map(|u| u as f64 / 2.0), "size": b.size, "extent": b.ext(), "colour": format!("#{:02x}{:02x}{:02x}{:02x}", b.colour[0], b.colour[1], b.colour[2], b.colour[3]), "material": brickloft_core::bricks::MATERIALS.iter().find(|m| m.0 == b.material).map_or("plastic", |m| m.2) })).collect();
                    return Ok(json!({ "form": at, "bricks": listed, "note": "low is the low corner of a brick's box in microbricks of the form, whole or ending in a half; size is along its own axes and extent along the world's, in whole microbricks" }).to_string());
                }
                "place_brick" => {
                    let name = arguments.get("asset").and_then(Value::as_str).ok_or("asset is a brick's name from list_brick_assets")?;
                    let asset = brickloft_core::bricks::find(name).ok_or(format!("{name} is not a brick the editor can draw: list_brick_assets lists them"))?;
                    let mut brick = brickloft_core::bricks::Brick::new(asset, halves3("at")?, state.brick_colour);
                    if arguments.get("size").is_some_and(|s| !s.is_null()) {
                        brick.size = whole3("size")?;
                    }
                    if let Some(o) = arguments.get("orientation").filter(|o| !o.is_null()) {
                        brick.orientation = o.as_u64().filter(|o| *o < 24).ok_or("orientation is one of the game's 24, 0 to 23; 16 is upright")? as u8;
                    }
                    if let Some(colour) = arguments.get("colour").and_then(Value::as_str) {
                        brick.colour = brick_colour(colour)?;
                    }
                    state.record();
                    state.place_exactly(brick)?;
                }
                "move_bricks" => {
                    let (which, by) = (numbers("bricks")?, halves3("by")?);
                    state.record();
                    state.move_exactly(&which, by)?;
                }
                "resize_brick" => {
                    let which = arguments.get("brick").and_then(Value::as_u64).ok_or("brick is a brick's number from list_bricks")? as usize;
                    let size = whole3("size")?;
                    state.record();
                    state.resize_exactly(which, size)?;
                }
                "turn_bricks" => {
                    let which = numbers("bricks")?;
                    state.numbered(&which)?;
                    let axis = ["x", "y", "z"].iter().position(|a| Some(*a) == arguments.get("axis").and_then(Value::as_str)).ok_or("axis is x, y or z")?;
                    let back = arguments.get("back").and_then(Value::as_bool).unwrap_or(false);
                    state.record();
                    state.selected = which;
                    state.turn_bricks(axis, back)?;
                }
                _ => {
                    let which = numbers("bricks")?;
                    state.numbered(&which)?;
                    state.record();
                    state.selected = which;
                    state.delete_bricks();
                }
            }
        }
        other => return Err(format!("Unknown tool: {other}")),
    }
    state.scene += 1;
    if !waited {
        // (the form being edited is built at the next frame, behind the window where it is slow: see `State::refresh_behind`)
        let mut told = workspace(state);
        told["building"] = json!("The change is being built behind the window: get_jobs tells how far it has got, and the bricks above are those it had before.");
        return Ok(told.to_string());
    }
    state.refresh(now_ms);
    // (a landscape opened or put back has plants waiting to be built: they are built behind the window, and told as still building until they are)
    state.build_owed();
    // A form just added, or just chosen to be edited, is brought to the
    // middle of the view: the camera flies to face it from where it now
    // looks, far enough off to take it all in. A form is set down beside
    // the others, which is often out of sight of a camera left where it
    // was, and a change the player cannot see might as well not have been
    // made.
    if matches!(name, "add_form" | "select_form") {
        if let Some(Some(extent)) = extents(state).first() {
            let (centre, size) = (extent.centre_in_world(&state.full_spec()), (extent.world_high - extent.world_low).max_element());
            let looking = DVec3::from_array(state.camera_at.1);
            let back = centre - looking * (1.8 * size + 12.0);
            state.flight = [Leg { to: back.to_array(), look_at: centre.to_array(), seconds: 0.6 }].into();
        }
    }
    Ok(workspace(state).to_string())
}

/// What `randomize_lawn` asks for, with the lawn made the form being
/// edited and given the facing and densities asked: the seed and the
/// density, or why it cannot be. Refused while a Randomize is composed
/// behind the window, whose lawn this would change under it.
pub(super) fn randomize_asked(state: &mut State, arguments: &Value) -> Result<(u64, i32), String> {
    if state.composing() {
        return Err("A Randomize is under way already: its call is answered when the landscape is made (get_jobs shows how far it has got), and randomize_lawn can be called again then".into());
    }
    let forms = state.forms();
    let at = arguments.get("index").and_then(Value::as_u64).ok_or("index is the form's place in the list get_workspace gives")? as usize;
    let lawn = &forms.get(at).ok_or(format!("there is no form {at}: the workspace has {}", forms.len()))?.0;
    if lawn.form != brickloft_core::spec::Form::Landscape {
        return Err("that form is not a landscape: Randomize makes a landscape of a lawn (form `landscape`)".into());
    }
    // (each from the lawn's own settings, where the last press left them, if not given)
    let seed = match arguments.get("seed") {
        None | Some(Value::Null) => lawn.grass.landscape + 1,
        Some(given) => given.as_u64().ok_or("seed is a whole number, not negative")?,
    };
    // (one density given is every group's, as a lawn saved with one has it: see `land::Density`)
    let given = match arguments.get("foliage") {
        None | Some(Value::Null) => None,
        Some(given) => Some(given.as_i64().filter(|d| (0..=100).contains(d)).ok_or("foliage is a whole number from 0, for no plants, to 100")?),
    };
    let density = given.unwrap_or(lawn.grass.foliage as i64);
    let facing = match arguments.get("facing") {
        None | Some(Value::Null) => None,
        Some(given) => Some(given.as_i64().filter(|d| (0..360).contains(d)).ok_or("facing is a whole number of degrees from 0 to 359")? as i32),
    };
    if at > 0 {
        state.activate(at - 1);
    }
    if let Some(facing) = facing {
        state.spec.grass.facing = facing;
    }
    if let Some(all) = given {
        let g = &mut state.spec.grass;
        (g.bushes, g.flowers, g.fungi) = (all as i32, all as i32, all as i32);
    }
    Ok((seed, density as i32))
}

/// `randomize_lawn`'s answer, once the Randomize is `made` (here, or
/// behind the window: see `Server::serve`): the workspace, with what the
/// landscape is.
pub(super) fn randomized(state: &mut State, made: Result<crate::state::Made, String>, now_ms: impl Fn() -> f64 + Copy) -> Result<String, String> {
    randomized_told(state, made, now_ms).map(|told| told.to_string())
}

/// [`randomized`] before it is written out: what the socket's thread
/// writes, where a Randomize composed behind the window is answered (see
/// `Server::serve`). The workspace of a landscape and its 769 plants is
/// some 3 MB of text, 35 ms of the window's thread to write (finish42).
pub(super) fn randomized_told(state: &mut State, made: Result<crate::state::Made, String>, now_ms: impl Fn() -> f64 + Copy) -> Result<Value, String> {
    let made = made?;
    // The answer comes as soon as the plants are set down, and their
    // bricks are built behind the window as the panel's Randomize
    // builds them. Built here first, the plants of a large lawn held
    // the frame loop for a minute or more, and the call's asker gave
    // up waiting after 30 seconds (2026-11-21).
    state.build_owed();
    state.scene += 1;
    state.refresh(now_ms);
    let names = brickloft_core::tree::KINDS;
    let plants: Vec<Value> = made.plants.iter().map(|(kind, place, height, spread)| json!({ "kind": names[*kind as usize].1, "place": place.map(|u| u as f64 / 2.0), "height": height, "spread": spread })).collect();
    let mut told = workspace(state);
    told["landscape"] = json!({ "seed": made.seed, "touches": made.touches, "ponds": made.ponds, "waterfall_height": made.fall, "facing": state.spec.grass.facing, "tries": made.tries, "plants": plants, "plants_replaced": made.replaced, "plants_still_building": state.owed() });
    Ok(told)
}
