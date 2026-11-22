//! Tests of the Landscape over MCP.

use super::*;

/// The user, 2026-11-19: "The grass is the same colour on every
/// climate. For example, climate desert should be sand. Tropical should
/// have darker grass." A landscape's ground follows its climate at once,
/// and back again; colours the user chose stay as they are; each
/// climate's ground differs from the others' and from the plants it
/// grows; and a lawn saved before climates opens in its own colours.
#[test]
fn a_landscapes_ground_takes_its_climates_colours() {
    use brickloft_core::grass::land::{Climate, CLIMATES};
    let sets = crate::paint::palettes("grass");
    let mut state = State::new();
    apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape" } }), || 0.0).unwrap();
    assert_eq!(state.paint.colours, sets[0]);
    let line = |state: &State| state.forms()[0].0.grass;
    for (climate, word) in CLIMATES.iter().copied().chain([(Climate::Temperate, "temperate")]) {
        let mut grass = line(&state);
        grass.climate = climate;
        let text = brickloft_core::report::spec_text(&brickloft_core::spec::Spec { grass, ..state.forms()[0].0.clone() });
        let value = text.lines().find_map(|line| line.strip_prefix("grass = ")).unwrap().to_string();
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": value } }), || 0.0).unwrap();
        assert_eq!(state.paint.colours, sets[crate::paint::grass_set_of(climate)], "{word}");
    }
    // colours of the user's own, or another of grass's sets, are replaced by the new climate's, the user's own said to be (the user, 2026-11-20: one climate list)
    for (chosen, own) in [(sets[4].clone(), false), ((0..14).map(|n| [n * 15, 80, 40, 255]).collect::<Vec<_>>(), true)] {
        let paint = crate::paint::Paint { colours: chosen, ..state.paint.clone() };
        assert_eq!(crate::paint::climate_colours(&paint, Climate::Temperate, Climate::Desert).map(|(p, o)| (p.colours, o)), Some((sets[6].clone(), own)));
    }
    // each climate's greens unlike another's, and unlike the leaves of the plants it grows (the second colour of each kind's first set)
    let far = |a: [u8; 4], b: [u8; 4]| (0..3).map(|k| (a[k] as f64 - b[k] as f64).powi(2)).sum::<f64>().sqrt();
    for (climate, kinds) in [(Climate::Mediterranean, &["cypress", "datepalm", "yucca", "agave", "pricklypear"][..]), (Climate::Desert, &["saguaro", "barrel", "pricklypear", "organpipe", "agave", "yucca", "aloe", "candelabra"][..]), (Climate::Tropical, &["palm", "datepalm", "aloe"][..])] {
        let ground = &sets[crate::paint::grass_set_of(climate)];
        assert!(far(ground[1], sets[0][1]) > 40.0, "{climate:?} is the lawn's green");
        for kind in kinds {
            let leaf = crate::paint::palettes(kind)[0][1];
            assert!((1..=3).all(|k| far(ground[k], leaf) > 25.0), "a {kind} lost in the {climate:?} ground: {:?} on {:?}", leaf, &ground[1..4]);
        }
    }
}

#[test]
fn a_lawn_is_made_a_landscape_and_what_was_made_is_told() {
    let mut state = State::new();
    let corners = json!([[-89.5, -59.5, 0.5], [90.5, -59.5, 0.5], [90.5, 60.5, 0.5], [-89.5, 60.5, 0.5]]);
    // (grass is no plant: a lawn is the Landscape form)
    assert!(apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": "grass", "points": corners, "closed": true, "protrude": true, "radius": 4 } }), || 0.0).is_err());
    apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": corners, "closed": true, "protrude": true, "radius": 4 } }), || 0.0).unwrap();
    let said: Value = serde_json::from_str(&apply(&mut state, "randomize_lawn", &json!({ "index": 0, "seed": 7, "foliage": 40 }), || 0.0).unwrap()).unwrap();
    let made = &said["landscape"];
    let plants = made["plants"].as_array().unwrap();
    assert!(made["seed"] == 7 && made["waterfall_height"].as_i64().is_some_and(|tall| tall >= 6) && made["ponds"].as_u64().is_some_and(|ponds| ponds >= 2) && plants.len() >= 4, "{made}");
    assert!(plants.iter().all(|plant| plant["kind"].is_string() && plant["place"].as_array().is_some_and(|at| at.len() == 3) && plant["height"].as_f64().is_some_and(|tall| tall >= 6.0)));
    // The answer comes before the plants are built (2026-11-21: built
    // first, a large lawn's held the editor past the asker's patience):
    // every plant is in the workspace told, the lawn first and then a form
    // for each, still building, and said to be.
    let forms = said["forms"].as_array().unwrap();
    // (the form the workspace began with, set aside unbuilt when the lawn was added, is built behind the window with them)
    let building: Vec<&Value> = forms.iter().filter(|form| form["still_building"] == true).collect();
    assert!(made["plants_still_building"] == building.len() && said["forms_still_building"] == building.len() && building.len() >= plants.len() && said["building"].is_string(), "{made}");
    assert!(building.iter().all(|form| form["bricks"] == 0 && form["not_built_because"].is_null()) && forms[0]["still_building"] == false);
    assert!(forms.iter().filter(|form| form["settings"]["form"] == "tree").all(|form| form["still_building"] == true));
    // once built, the workspace tells their bricks, and nothing still building
    state.build_owed_now();
    let said: Value = serde_json::from_str(&apply(&mut state, "get_workspace", &json!({}), || 0.0).unwrap()).unwrap();
    let forms = said["forms"].as_array().unwrap();
    assert!(said.get("forms_still_building").is_none() && forms.iter().all(|form| form["still_building"] == false));
    // (a troop of fungi may be a few dozen bricks)
    let built = forms.iter().filter(|form| form["settings"]["form"] == "tree" && form["bricks"].as_u64().is_some_and(|bricks| bricks > 10)).count();
    // (its raised ponds on: the sixth of its own settings)
    let raised = forms[0]["settings"]["grass"].as_str().and_then(|grass| grass.split(',').nth(5)) == Some("1");
    assert!(raised && built == plants.len(), "{built} forms with bricks for {} plants", plants.len());
    // its fall faces the view: the camera's heading, rounded to 5 degrees, kept in the lawn for the next press
    assert!(made["facing"].as_i64().is_some_and(|facing| facing % 5 == 0), "{made}");
    // the same seed again: the same landscape, its plants in place of the last ones and no more forms than before
    let again: Value = serde_json::from_str(&apply(&mut state, "randomize_lawn", &json!({ "index": 0, "seed": 7, "foliage": 40 }), || 0.0).unwrap()).unwrap();
    assert!(again["landscape"]["plants"] == made["plants"] && again["landscape"]["plants_replaced"] == plants.len() && again["forms"].as_array().unwrap().len() == forms.len());
    // with no seed, the next one; and not for a form that is no lawn
    let next: Value = serde_json::from_str(&apply(&mut state, "randomize_lawn", &json!({ "index": 0 }), || 0.0).unwrap()).unwrap();
    assert!(next["landscape"]["seed"] == 8);
    assert!(apply(&mut state, "randomize_lawn", &json!({ "index": 1 }), || 0.0).is_err() && apply(&mut state, "randomize_lawn", &json!({ "index": 0, "foliage": 500 }), || 0.0).is_err());
}

/// The user, 2026-11-20: "To make shores and beds have plates, the
/// minimum river width may be increased." A River width under the
/// narrowest a plated style builds, asked for over MCP, is set to it
/// and said why, as `river_set_because`; in Blades it is kept.
#[test]
fn a_plated_landscapes_river_too_narrow_is_set_to_a_stud_and_says_why() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let made = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape" } }), || 0.0).unwrap());
    let mut line: Vec<String> = made["forms"][0]["settings"]["grass"].as_str().unwrap().split(',').map(str::to_string).collect();
    // (River width is the sixteenth number of the line; the style is found by its name)
    line[15] = "50".into();
    let blades = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": line.join(",") } }), || 0.0).unwrap());
    assert_eq!((state.spec.grass.river, blades["forms"][0]["river_set_because"].is_null()), (50, true), "{}", blades["forms"][0]);
    let style = brickloft_core::grass::Grass::FIELDS.iter().position(|f| f.name == "style").unwrap();
    line[style] = "plates".into();
    let plates = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": line.join(",") } }), || 0.0).unwrap());
    assert_eq!(state.spec.grass.river, brickloft_core::grass::PLATE_RIVER);
    assert!(plates["forms"][0]["river_set_because"].as_str().is_some_and(|why| why.contains("50%") && why.contains("150%")), "{}", plates["forms"][0]);
}

/// A plated landscape's Shore width is whole studs: 7 asked is 5 built,
/// and `shore_set_because` says so; under Blades 7 is 7, with no note.
#[test]
fn a_plated_landscapes_shore_is_whole_studs_and_says_why() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let made = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape" } }), || 0.0).unwrap());
    let mut line: Vec<String> = made["forms"][0]["settings"]["grass"].as_str().unwrap().split(',').map(str::to_string).collect();
    let at = |name: &str| brickloft_core::grass::Grass::FIELDS.iter().position(|f| f.name == name).unwrap();
    line[at("shore")] = "7".into();
    let blades = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": line.join(",") } }), || 0.0).unwrap());
    assert_eq!((state.spec.grass.shore, blades["forms"][0]["shore_set_because"].is_null()), (7, true), "{}", blades["forms"][0]);
    line[at("style")] = "plates".into();
    let plates = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": line.join(",") } }), || 0.0).unwrap());
    assert_eq!(state.spec.grass.shore, 5);
    assert!(plates["forms"][0]["shore_set_because"].as_str().is_some_and(|why| why.contains("7 was asked") && why.contains("5 is built")), "{}", plates["forms"][0]);
}

/// A landscape added at one point is the lawn the editor starts, four
/// dots 158 by 106 round it (its edge rounded inside them, as the
/// editor's lawn starts: see `state::lay_lawn`), and a strip, a line and
/// a reach, the area it covers. (Read through a save's text before it
/// was laid, the one point and a form's usual reach were taken for a
/// strip, and the lawn was a speck 33 by 17 with 22 dots.)
#[test]
fn a_landscape_added_at_one_point_is_the_lawn_the_editor_starts() {
    let mut state = State::new();
    apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": [[0.5, 0.5, 0.5]] } }), || 0.0).unwrap();
    let p = &state.spec.points;
    let span = |k: usize| p.iter().map(|q| q[k]).fold(f64::MIN, f64::max) - p.iter().map(|q| q[k]).fold(f64::MAX, f64::min);
    assert!(p.len() == 4 && state.spec.closed && state.spec.radius == 0.0 && (span(0), span(1)) == (158.0, 106.0), "{p:?}");
    apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": [[-30.5, 0.5, 0.5], [0.5, 0.5, 0.5], [30.5, 0.5, 0.5]], "radius": 20, "protrude": false } }), || 0.0).unwrap();
    let p = &state.spec.points;
    let span = |k: usize| p.iter().map(|q| q[k]).fold(f64::MIN, f64::max) - p.iter().map(|q| q[k]).fold(f64::MAX, f64::min);
    assert!(p.len() >= 4 && state.spec.closed && state.spec.radius == 0.0 && (span(0) - 101.0).abs() <= 2.0 && (span(1) - 41.0).abs() <= 2.0, "{p:?}");
}

/// The tools as listed carry the Landscape's settings from its table:
/// every value by name, in the save line's order, each with its sentence,
/// and no placeholder left (see `tools_text`).
#[test]
fn the_landscapes_mcp_text_comes_from_its_table() {
    use brickloft_core::grass::Grass;
    let listed: Value = serde_json::from_str(tools_text()).expect("the tools as listed are not JSON");
    let add = listed["tools"].as_array().unwrap().iter().find(|t| t["name"] == "add_form").unwrap();
    let text = add["description"].as_str().unwrap();
    assert!(!text.contains('@'), "a placeholder was left in the tools' text");
    let grass = text.split("\n- grass: ").nth(1).unwrap().split("\n- pot:").next().unwrap();
    let names: Vec<&str> = Grass::FIELDS.iter().map(|f| f.name).collect();
    assert!(grass.contains(&format!("`{}`", names.join(","))), "{grass}");
    let mut from = 0;
    for f in Grass::FIELDS {
        let at = grass[from..].find(f.mcp).unwrap_or_else(|| panic!("{} is not told, or not in its place", f.name));
        from += at;
    }
    if std::env::var_os("BRICKLOFT_PRINT_MCP").is_some() {
        println!("{grass}");
    }
}

/// The user, 2026-11-21: "The user should also be warned if bricks are not
/// placed because of a cap." A landscape whose plants are held to the most
/// bricks this computer gives them says so as `plants_held_because`: how
/// many were left out, about how many bricks, and by which bound; and one
/// held by nothing says nothing.
#[test]
fn a_landscape_held_to_the_ceiling_says_what_it_left_out() {
    let corners = json!([[-89.5, -59.5, 0.5], [90.5, -59.5, 0.5], [90.5, 60.5, 0.5], [-89.5, 60.5, 0.5]]);
    for (ceiling, held) in [(f64::INFINITY, false), (20_000.0, true)] {
        let mut state = State::new();
        state.most_plant_bricks = (ceiling, "a test's".into());
        apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": corners, "closed": true, "protrude": true, "radius": 4 } }), || 0.0).unwrap();
        let said: Value = serde_json::from_str(&apply(&mut state, "randomize_lawn", &json!({ "index": 0, "seed": 3, "foliage": 100 }), || 0.0).unwrap()).unwrap();
        let note = &said["forms"][0]["plants_held_because"];
        assert_eq!(note.is_string(), held, "{note}");
        if held {
            let why = note.as_str().unwrap();
            assert!(why.contains("were left out") && why.contains("20,000") && why.contains("a test's") && why.contains("trees"), "{why}");
            assert_eq!(state.planting_note(), Some(why));
        }
    }
}

/// **Most plant bricks** (the user, 2026-11-22: "Can you let the user set
/// any arbitrary value for the maximum number of plant bricks (the cap)
/// even to a ridiculous value"): set small, Randomize leaves plants out
/// and says the setting did; set to a hundred million, it is taken as it
/// is, `get_workspace` gives it, and nothing is left out.
#[test]
fn most_plant_bricks_takes_any_number_and_holds_the_plants_to_it() {
    let corners = json!([[-89.5, -59.5, 0.5], [90.5, -59.5, 0.5], [90.5, 60.5, 0.5], [-89.5, 60.5, 0.5]]);
    for (most, held) in [(20_000.0, true), (100_000_000.0, false)] {
        let mut state = State::new();
        state.set_most_plant_bricks(most);
        apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": corners, "closed": true, "protrude": true, "radius": 4 } }), || 0.0).unwrap();
        let said: Value = serde_json::from_str(&apply(&mut state, "randomize_lawn", &json!({ "index": 0, "seed": 3, "foliage": 100 }), || 0.0).unwrap()).unwrap();
        assert_eq!(said["most_plant_bricks"].as_f64(), Some(most));
        let note = &said["forms"][0]["plants_held_because"];
        assert_eq!(note.is_string(), held, "{note}");
        if let Some(why) = note.as_str() {
            assert!(why.contains("Most plant bricks") && why.contains("20,000") && why.contains(crate::state::SET_IN_PANEL), "{why}");
        }
    }
}

/// `get_workspace` with a thousand forms, about what Randomize sets on a
/// lawn 1000 by 800 (`docs/performance.md`, "Randomize on a large lawn"),
/// answers in well under a second, and asking every frame whether the
/// workspace changed (`record`) costs a fraction of a millisecond.
///
/// The thousand are a small lawn's plants, built, copied over and over,
/// a fifth of them still building: building a large lawn's own would take
/// the other tests' cores for seconds. Measured 2026-11-21: 95 ms for
/// 819 plants (a 1.4 MB answer, most of it the settings of each form and
/// the JSON itself), and `record` 0.1 ms with nothing changed. The bounds
/// are 10 and 20 times those, on the clock, so a machine busy with the
/// other tests does not fail it: they are for what it was before, 11 s
/// (an owed plant built again to say why it had no bricks), and a copy
/// of every form's settings each frame.
#[test]
fn get_workspace_with_a_thousand_forms_answers_quickly() {
    use std::time::Instant;
    let corners = json!([[-89.5, -59.5, 0.5], [90.5, -59.5, 0.5], [90.5, 60.5, 0.5], [-89.5, 60.5, 0.5]]);
    let mut state = State::new();
    apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": corners, "closed": true, "protrude": true, "radius": 4 } }), || 0.0).unwrap();
    state.others.clear();
    apply(&mut state, "randomize_lawn", &json!({ "index": 0, "seed": 3, "foliage": 60 }), || 0.0).unwrap();
    state.build_owed_now();
    let grown = state.others.len();
    assert!(grown >= 4, "{grown} plants");
    // (each plant again and again, a step further along each time, until there are a thousand; one in five not built yet)
    for n in grown..1000 {
        let of = &state.others[n % grown];
        let owed = n % 5 == 0;
        let item = crate::state::Item { spec: of.spec.clone(), paint: of.paint.clone(), place: [of.place[0] + 2 * n as i32, of.place[1], of.place[2]], built: if owed { Default::default() } else { of.built.clone() }, bounds: if owed { None } else { of.bounds }, picked: false, owed };
        state.others.push(item);
    }
    let took = (0..2).map(|_| {
        let t = Instant::now();
        let answer = apply(&mut state, "get_workspace", &json!({}), || 0.0).unwrap();
        let took = t.elapsed();
        let told: Value = serde_json::from_str(&answer).unwrap();
        // (the frame's work is done in a call too, so those not built yet start building behind it: as many or fewer are left)
        assert_eq!(told["forms"].as_array().unwrap().len(), 1001);
        assert!(told["forms_still_building"].as_u64().unwrap_or(0) <= (grown..1000).filter(|n| n % 5 == 0).count() as u64, "{}", told["forms_still_building"]);
        took
    }).min().unwrap();
    // where its time goes, printed for whoever runs it with --nocapture
    let t = Instant::now();
    let forms = state.forms();
    let copied = t.elapsed();
    let t = Instant::now();
    for (spec, _, _) in &forms {
        std::hint::black_box(brickloft_core::report::spec_text(spec));
    }
    let texts = t.elapsed();
    let t = Instant::now();
    let value = super::tools::workspace(&state);
    let built = t.elapsed();
    let t = Instant::now();
    std::hint::black_box(value.to_string());
    println!("get_workspace with 1001 forms: {took:?}; the forms copied {copied:?}, their settings written {texts:?}, the answer built {built:?} and written {:?}", t.elapsed());
    assert!(took.as_secs_f64() < 1.0, "get_workspace with 1001 forms took {took:?}");
    state.record();
    let t = Instant::now();
    for _ in 0..10 {
        state.record();
    }
    let still = t.elapsed() / 10;
    // (as it was: a copy of every form, compared)
    let (noted, t) = (state.forms(), Instant::now());
    std::hint::black_box(state.forms() == noted);
    println!("record with nothing changed: {still:?}, where a copy compared took {:?}", t.elapsed());
    assert!(still.as_secs_f64() < 0.002, "record took {still:?} a frame with nothing changed");
}

/// Over MCP as in the panel: update_form giving a Randomized landscape a
/// new climate plants it again with that climate's plants, and
/// clear_plants takes away the plants randomize_lawn set, a changed one
/// among them, keeps one added by hand, and is one step to undo.
#[test]
fn a_climate_replants_and_clear_plants_clears_over_mcp() {
    let corners = json!([[-89.5, -59.5, 0.5], [90.5, -59.5, 0.5], [90.5, 60.5, 0.5], [-89.5, 60.5, 0.5]]);
    let mut state = State::new();
    apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": corners, "closed": true, "protrude": true, "radius": 4 } }), || 0.0).unwrap();
    state.others.clear();
    let made: Value = serde_json::from_str(&apply(&mut state, "randomize_lawn", &json!({ "index": 0, "seed": 3, "foliage": 60 }), || 0.0).unwrap()).unwrap();
    let count = made["landscape"]["plants"].as_array().unwrap().len();
    state.build_owed_now();
    state.record();
    let kinds = |state: &State| state.others.iter().map(|o| brickloft_core::tree::KINDS[o.spec.tree.kind as usize].1).collect::<Vec<_>>();
    let temperate = kinds(&state);
    let grass = brickloft_core::grass::Grass { climate: brickloft_core::grass::land::Climate::Desert, ..state.forms()[0].0.grass };
    let text = brickloft_core::report::spec_text(&brickloft_core::spec::Spec { grass, ..state.forms()[0].0.clone() });
    let value = text.lines().find_map(|line| line.strip_prefix("grass = ")).unwrap().to_string();
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": value } }), || 0.0).unwrap();
    let desert = kinds(&state);
    assert!(desert.len() >= 4 && desert != temperate && desert.iter().all(|k| ["saguaro", "yucca", "candelabra", "organpipe", "pricklypear", "agave", "barrel", "aloe"].contains(k)), "{desert:?}");
    state.build_owed_now();
    state.record();
    // a plant added by hand on the lawn, which stays
    let at = state.others[0].place.map(|u| u as f64 / 2.0);
    apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": "oak", "points": [[0.5, 0.5, 0.5]] }, "place": at }), || 0.0).unwrap();
    state.record();
    let before = state.forms().len();
    let lawn = state.forms().iter().position(|f| f.0.form == brickloft_core::spec::Form::Landscape).unwrap();
    let said: Value = serde_json::from_str(&apply(&mut state, "clear_plants", &json!({ "index": lawn }), || 0.0).unwrap()).unwrap();
    assert!(said["plants_cleared"] == desert.len() && said["forms"].as_array().unwrap().len() == before - desert.len(), "{}", said["plants_cleared"]);
    assert!(state.forms().iter().filter(|f| f.0.form == brickloft_core::spec::Form::Tree).count() == 1);
    state.record();
    assert!(state.undo() && state.forms().len() == before);
    // (not for a form that is no lawn)
    let tree = state.forms().iter().position(|f| f.0.form == brickloft_core::spec::Form::Tree).unwrap();
    assert!(count > 0 && apply(&mut state, "clear_plants", &json!({ "index": tree }), || 0.0).is_err());
}

/// Over MCP as in the panel: update_form making a Randomized landscape a
/// floating island plants it again on the island's ground, so that no
/// plant hangs where the slope at its edge was, and clear_plants then
/// takes every plant randomize_lawn set.
#[test]
fn a_floating_island_replants_over_mcp() {
    let corners = json!([[-89.5, -59.5, 0.5], [90.5, -59.5, 0.5], [90.5, 60.5, 0.5], [-89.5, 60.5, 0.5]]);
    let mut state = State::new();
    apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": corners, "closed": true, "protrude": true, "radius": 4 } }), || 0.0).unwrap();
    state.others.clear();
    apply(&mut state, "randomize_lawn", &json!({ "index": 0, "seed": 3, "foliage": 60 }), || 0.0).unwrap();
    state.build_owed_now();
    state.record();
    let was: Vec<[i32; 3]> = state.others.iter().map(|o| o.place).collect();
    let grass = brickloft_core::grass::Grass { island: true, ..state.forms()[0].0.grass };
    let text = brickloft_core::report::spec_text(&brickloft_core::spec::Spec { grass, ..state.forms()[0].0.clone() });
    let value = text.lines().find_map(|line| line.strip_prefix("grass = ")).unwrap().to_string();
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": value } }), || 0.0).unwrap();
    assert!(state.spec.grass.island && state.owed() > 0 && state.others.iter().map(|o| o.place).collect::<Vec<_>>() != was, "not planted again");
    let ground = brickloft_core::spec::lawn_ground(&crate::state::fitted(state.most_cells, &state.full_spec())).unwrap();
    for o in state.others.iter().filter(|o| o.spec.tree.kind != brickloft_core::tree::Kind::Bracket) {
        let at = [0, 1, 2].map(|k| o.place[k] - state.place[k]);
        assert!(ground.at(at[0] / 2, at[1] / 2).is_some_and(|p| p.covered && at[2] == 2 * (p.top - 1)), "a plant off the island at {at:?}");
    }
    let planted = state.others.len();
    let said: Value = serde_json::from_str(&apply(&mut state, "clear_plants", &json!({ "index": 0 }), || 0.0).unwrap()).unwrap();
    assert!(said["plants_cleared"] == planted && state.others.is_empty(), "{}", said["plants_cleared"]);
}

/// randomize_lawn over the socket is composed behind the window, the
/// frame loop going on meanwhile, and answered once the landscape is made,
/// with what a Randomize here and now answers; a second call while one is
/// composed is refused at once (waves40: composed in the call, a lawn
/// 1000 by 800 held the frame loop for 3 to 4.6 s).
#[test]
fn randomize_lawn_over_the_socket_is_answered_when_the_landscape_is_made() {
    let lawn = json!({ "settings": { "form": "landscape", "points": [[-89.5, -59.5, 0.5], [90.5, -59.5, 0.5], [90.5, 60.5, 0.5], [-89.5, 60.5, 0.5]], "closed": true, "protrude": true, "radius": 4 } });
    let ask = json!({ "index": 0, "seed": 7, "foliage": 40 });
    let mut here = State::new();
    apply(&mut here, "add_form", &lawn, || 0.0).unwrap();
    let said = apply(&mut here, "randomize_lawn", &ask, || 0.0).unwrap();
    let mut state = State::new();
    apply(&mut state, "add_form", &lawn, || 0.0).unwrap();
    let (mut server, port) = Server::start_on(0).unwrap();
    let call = |body: String| std::thread::spawn(move || post(port, &format!("127.0.0.1:{port}"), &body));
    let asking = call(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "randomize_lawn", "arguments": ask } }).to_string());
    while !state.composing() {
        server.serve(&mut state, || 0.0);
        std::thread::sleep(Duration::from_millis(5));
    }
    let second = call(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "randomize_lawn", "arguments": { "index": 0, "seed": 8 } } }).to_string());
    // (the frame loop: the calls served, and the landscape made once it is composed)
    while !asking.is_finished() || !second.is_finished() {
        server.serve(&mut state, || 0.0);
        state.poll_randomize();
        std::thread::sleep(Duration::from_millis(5));
    }
    let text = |answer: String| -> (bool, String) {
        let (_, body) = answer.split_once("\r\n\r\n").unwrap();
        let (length, rest) = body.split_once("\r\n").unwrap();
        let length = usize::from_str_radix(length, 16).unwrap();
        let told: Value = serde_json::from_str(&rest[..length]).unwrap();
        (told["result"]["isError"].as_bool().unwrap(), told["result"]["content"][0]["text"].as_str().unwrap().to_string())
    };
    let (refused, why) = text(second.join().unwrap());
    assert!(refused && why.contains("under way already"), "{why}");
    assert_eq!(text(asking.join().unwrap()), (false, said));
}
