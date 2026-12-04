//! Tests of the tools that add, change and remove forms and bricks, by form.

use super::*;

/// A Bricks form built through the tools: bricks placed, listed, moved,
/// resized and turned, each refused with why where it would overlap a
/// brick on the grid or make a size the game has not got.
#[test]
fn bricks_are_placed_and_changed_and_refused_with_why() {
    let mut state = State::new();
    state.refresh(|| 0.0);
    apply(&mut state, "add_form", &json!({ "settings": { "form": "bricks" }, "place": [100, 0, 0] }), || 0.0).unwrap();
    let place = |state: &mut State, asset: &str, at: [i32; 3]| apply(state, "place_brick", &json!({ "index": 0, "asset": asset, "at": at }), || 0.0);
    place(&mut state, "PB_DefaultMicroWedge", [0, 0, 0]).unwrap();
    place(&mut state, "B_1x1_Round", [4, 0, 0]).unwrap();
    assert!(place(&mut state, "PB_DefaultMicroBrick", [1, 1, 1]).unwrap_err().contains("overlap"));
    assert!(place(&mut state, "PB_Nothing", [9, 9, 9]).unwrap_err().contains("list_brick_assets"));
    let listed: Value = serde_json::from_str(&apply(&mut state, "list_bricks", &json!({ "index": 0 }), || 0.0).unwrap()).unwrap();
    assert_eq!(listed["bricks"].as_array().unwrap().len(), 2);
    assert!(apply(&mut state, "move_bricks", &json!({ "index": 0, "bricks": [0], "by": [3, 0, 0] }), || 0.0).unwrap_err().contains("overlap"));
    apply(&mut state, "move_bricks", &json!({ "index": 0, "bricks": [0], "by": [0, 0, 6] }), || 0.0).unwrap();
    assert!(apply(&mut state, "resize_brick", &json!({ "index": 0, "brick": 1, "size": [6, 5, 6] }), || 0.0).unwrap_err().contains("one size"));
    apply(&mut state, "resize_brick", &json!({ "index": 0, "brick": 0, "size": [3, 2, 1] }), || 0.0).unwrap();
    apply(&mut state, "turn_bricks", &json!({ "index": 0, "bricks": [0], "axis": "z" }), || 0.0).unwrap();
    assert_eq!(state.spec.bricks[0].ext(), [2, 3, 1]);
    apply(&mut state, "delete_bricks", &json!({ "index": 0, "bricks": [1] }), || 0.0).unwrap();
    assert_eq!(state.spec.bricks.len(), 1);
    // A place or a move in microbricks may end in a half (the user asked
    // for bricks centred on others, 2026-11-18): a round brick a stud
    // wide put half a microbrick off the cells, listed there, moved by
    // another half, and refused half a microbrick into another.
    apply(&mut state, "place_brick", &json!({ "index": 0, "asset": "B_1x1_Round", "at": [20.5, 0, 0] }), || 0.0).unwrap();
    assert_eq!(state.spec.bricks[1].low, [41, 0, 0]);
    let listed: Value = serde_json::from_str(&apply(&mut state, "list_bricks", &json!({ "index": 0 }), || 0.0).unwrap()).unwrap();
    assert_eq!(listed["bricks"][1]["low"], json!([20.5, 0.0, 0.0]));
    apply(&mut state, "move_bricks", &json!({ "index": 0, "bricks": [1], "by": [0.5, 0, 0] }), || 0.0).unwrap();
    assert_eq!(state.spec.bricks[1].low, [42, 0, 0]);
    assert!(apply(&mut state, "place_brick", &json!({ "index": 0, "asset": "B_1x1_Round", "at": [25.5, 0, 0] }), || 0.0).unwrap_err().contains("overlap"));
    apply(&mut state, "place_brick", &json!({ "index": 0, "asset": "B_1x1_Round", "at": [26, 0, 0] }), || 0.0).unwrap();
    assert!(apply(&mut state, "move_bricks", &json!({ "index": 0, "bricks": [1], "by": [0.25, 0, 0] }), || 0.0).unwrap_err().contains("half"));
    assert!(apply(&mut state, "list_bricks", &json!({ "index": 1 }), || 0.0).unwrap_err().contains("not a Bricks form"));
}

/// The plants in pots are the Plant form's Potted category (the user,
/// 2026-11-18): asked for as furniture, each is no piece of furniture,
/// and as a plant it is made.
#[test]
fn a_plant_in_a_pot_is_a_plant() {
    let mut state = State::new();
    for kind in ["potted", "basket", "windowbox", "trellis"] {
        assert!(apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": kind } }), || 0.0).is_err(), "{kind}");
        apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": kind } }), || 0.0).unwrap_or_else(|e| panic!("{kind}: {e}"));
        assert!(state.problem.is_none() && !state.built.bricks.is_empty(), "{kind}");
    }
}

#[test]
fn forms_are_added_changed_coloured_turned_and_removed() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "sphere", "points": [[0.5, 0.5, 10.5]], "radius": 9.5, "fill": true }, "colour": { "mode": "blend", "colours": ["#ff0000", "#0000ff"], "runs_along": "x" }, "place": [20, 0, 3.5] }), || 0.0).unwrap());
    let forms = added["forms"].as_array().unwrap();
    assert_eq!(forms.len(), 2);
    // the new form is the one being edited, and is as asked
    assert_eq!((forms[0]["settings"]["form"].as_str(), forms[0]["settings"]["radius"].as_str()), (Some("sphere"), Some("9.5")));
    assert_eq!(forms[0]["place"], json!([20.0, 0.0, 3.5]));
    assert_eq!(forms[0]["colour"]["colours"], json!(["#ff0000", "#0000ff"]));
    // with an alpha: taken as #rrggbbaa and told back the same, and opaque told back as #rrggbb however it was given
    let clear = said(apply(&mut state, "update_form", &json!({ "index": 0, "colour": { "colours": ["#ff0000ff", "#0000ff33", "#00ff0000"] } }), || 0.0).unwrap());
    assert_eq!((clear["forms"][0]["colour"]["colours"].clone(), state.paint.colours.clone()), (json!(["#ff0000", "#0000ff33", "#00ff0000"]), vec![[255, 0, 0, 255], [0, 0, 255, 51], [0, 255, 0, 0]]));
    apply(&mut state, "update_form", &json!({ "index": 0, "colour": { "colours": ["#ff0000", "#0000ff"] } }), || 0.0).unwrap();
    assert!(forms[0]["bricks"].as_u64().unwrap() > 50 && forms[0]["discrepancy_percent"].as_f64().unwrap() < 10.0);
    assert_eq!(state.spec.radius, 9.5);

    // the other form (the arch the editor starts with), turned on its grid
    let turned = said(apply(&mut state, "update_form", &json!({ "index": 1, "settings": { "thick": 3, "grid_degrees": [0, 0, 90] } }), || 0.0).unwrap());
    assert_eq!(turned["forms"][1]["settings"]["thick"], "3");
    assert_eq!(turned["forms"][1]["grid_degrees"], json!([0.0, 0.0, 90.0]));
    assert_eq!(turned["forms"][0]["settings"]["radius"], "9.5", "the form not named was changed");
    // and it is one step to undo
    assert!(state.undo());
    assert_eq!(state.others[0].spec.grid, [0.0, 0.0, 0.0, 1.0]);

    let fewer = said(apply(&mut state, "remove_form", &json!({ "index": 1 }), || 0.0).unwrap());
    assert_eq!(fewer["forms"].as_array().unwrap().len(), 1);
    assert!(apply(&mut state, "remove_form", &json!({ "index": 0 }), || 0.0).is_err(), "the last form was removed");
}

#[test]
fn what_cannot_be_built_is_refused_and_changes_nothing() {
    let mut state = State::new();
    let before = state.forms();
    for bad in [
        json!({ "index": 0, "settings": { "radius": "wide" } }),
        json!({ "index": 0, "settings": { "radius": -4 } }),
        json!({ "index": 0, "settings": { "thick": 1e9 } }),
        json!({ "index": 0, "settings": { "form": "teapot" } }),
        json!({ "index": 0, "settings": { "radius\nform": 3 } }),
        json!({ "index": 0, "settings": { "points": "1,2,3\nradius = 5" } }),
        json!({ "index": 7, "settings": { "radius": 5 } }),
        json!({ "index": 0, "colour": { "colours": ["red"] } }),
        json!({ "index": 0, "colour": { "colours": ["#ff00ff0"] } }),
        json!({ "index": 0, "colour": { "colours": ["#ff00ff0g"] } }),
        json!({ "index": 0, "colour": { "colours": ["#ff00ff0000"] } }),
        json!({ "index": 0, "colour": { "colours": [] } }),
        json!({ "index": 0, "place": [1e12, 0, 0] }),
        json!({ "index": 0, "settings": { "grid_degrees": [1, 2] } }),
        json!({ "settings": { "radius": 5 } }),
    ] {
        assert!(apply(&mut state, "update_form", &bad, || 0.0).is_err(), "{bad} was accepted");
        assert_eq!(state.forms(), before, "{bad} changed the workspace");
    }
    assert!(apply(&mut state, "add_form", &json!({ "settings": { "radius": 5 } }), || 0.0).is_err(), "a form of no kind was added");
    // a setting since removed is named as gone, with what is done instead
    for (key, label, instead) in brickloft_core::report::error::REMOVED {
        let refused = apply(&mut state, "update_form", &json!({ "index": 0, "settings": { key: 40 } }), || 0.0).unwrap_err();
        assert_eq!(refused, format!("`{key}` is the {label} setting, which no longer exists: {instead}"));
        assert_eq!(state.forms(), before, "{key} changed the workspace");
    }
    assert!(apply(&mut state, "add_form", &json!({ "settings": { "form": "sphere", "points": vec![[0, 0, 0]; 100] } }), || 0.0).is_err());
}

#[test]
fn a_form_added_with_no_points_stands_where_the_editor_would_put_it() {
    let mut state = State::new();
    for form in ["arch pointed", "arch conic", "circle", "spline", "spline pulled", "sphere", "revolve", "pyramid", "cube"] {
        let said = apply(&mut state, "add_form", &json!({ "settings": { "form": form } }), || 0.0);
        assert!(said.is_ok(), "{form}: {said:?}");
        assert!(!state.built.bricks.is_empty(), "{form} was added with no bricks");
    }
}

/// Spline's Bézier mode, `spline pulled`, and the Conic arch, whose
/// weight 1 is a parabola; `bezier` and `arch parabolic` are no forms.
#[test]
fn a_bezier_spline_and_a_conic_arch_are_added() {
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let mut state = State::new();
    assert!(apply(&mut state, "add_form", &json!({ "settings": { "form": "bezier" } }), || 0.0).is_err());
    assert!(apply(&mut state, "add_form", &json!({ "settings": { "form": "arch parabolic" } }), || 0.0).is_err());
    // the Bézier mode, with a pull for each point, and told as what it is
    let pulled = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "spline pulled", "points": [[-7.5, 0.5, 0.5], [0.5, 0.5, 12.5], [8.5, 0.5, 0.5]], "weights": [1, 3, 1] } }), || 0.0).unwrap());
    assert_eq!((pulled["forms"][0]["settings"]["form"].as_str(), state.form, state.pulled), (Some("spline pulled"), crate::state::Menu::Spline, true));
    // a Conic arch: two feet and its control, its weight the second of three
    let conic = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "arch conic", "points": [[-11.5, 0.5, 0.5], [0.5, 0.5, 20.5], [12.5, 0.5, 0.5]], "weights": [1, 2, 1] } }), || 0.0).unwrap());
    assert_eq!((conic["forms"][0]["settings"]["form"].as_str(), state.conic(), state.spec.weights[1]), (Some("arch conic"), true, 2.0));
    assert!(!state.built.bricks.is_empty() && state.problem.is_none());
}

/// A pillar and an arch's legs over MCP: added, told back as a save
/// writes them, changed, and refused when they are nonsense; an arch on
/// legs reaches the floor under the other forms, a cube set down below
/// it lengthens them, and an uneven arch keeps its setting but stands
/// on none.
#[test]
fn a_pillar_and_an_arch_on_legs_go_over_mcp_and_back() {
    use brickloft_core::pillar::{Order, Pillar};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "pillar" } }), || 0.0).unwrap());
    assert_eq!((state.spec.form, state.spec.pillar, state.spec.radius), (brickloft_core::spec::Form::Pillar, Pillar::default(), crate::state::USUAL_PILLAR_RADIUS));
    assert_eq!(added["forms"][0]["settings"]["pillar"], "tuscan,0,1,0,0,0,0,4,1,2.25");
    assert_eq!((state.paint.mode, &state.paint.colours), (Mode::Pattern, &crate::paint::palette("pillar")));
    let changed = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "pillar": ["ionic", 0, 1, 0, 0, 1, 1, 4, 3, 2] } }), || 0.0).unwrap());
    assert_eq!(state.forms()[0].0.pillar, Pillar { order: Order::Ionic, pedestal: true, entablature: true, count: 3, spacing: 2.0, ..Pillar::default() });
    assert_eq!(changed["forms"][0]["settings"]["pillar"], "ionic,0,1,0,0,1,1,4,3,2");
    assert!(changed["forms"][0]["bricks"].as_u64().unwrap() > 1000);
    for bad in [json!({ "pillar": "papyrus" }), json!({ "pillar": "ionic,0,thick" }), json!({ "legs": "0,1,2,papyrus" })] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": bad }), || 0.0).is_err(), "{bad} was accepted");
    }
    // too thin for its order: set to what it is built as, and told why (the user, 2026-11-19)
    let thin = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "pillar": "corinthian", "radius": 4 } }), || 0.0).unwrap());
    assert_eq!(state.spec.pillar.order, Order::Tuscan);
    assert!(thin["forms"][0]["settings"]["pillar"].as_str().unwrap().starts_with("tuscan"), "{}", thin["forms"][0]["settings"]["pillar"]);
    assert!(thin["forms"][0]["order_set_because"].as_str().is_some_and(|why| why.contains("Corinthian")), "{}", thin["forms"][0]);
    // the reason stays for the panel until the width changes, and widened the order can be chosen again
    assert!(state.fallback_note().is_some());
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "pillar": "corinthian", "radius": 12 } }), || 0.0).unwrap();
    assert_eq!((state.spec.pillar.order, state.fallback_note()), (Order::Corinthian, None));
    // an arch on legs, standing over the pillar's floor at 0; then a cube below it moves the floor down
    let arch = json!({ "settings": { "form": "arch round", "points": [[-19.5, 0.5, 30.5], [20.5, 0.5, 30.5]], "thick": 4, "depth": 4, "legs": "0,1,4,none" }, "place": [0, 200, 0] });
    let added = said(apply(&mut state, "add_form", &arch, || 0.0).unwrap());
    assert_eq!(added["forms"][0]["settings"]["legs"], "0,1,4,none");
    let lowest = |state: &State| state.built.bricks.iter().map(|b| b.min[2]).min().unwrap() + state.place[2] / 2;
    assert_eq!(lowest(&state), 0, "the legs do not reach the floor");
    apply(&mut state, "add_form", &json!({ "settings": { "form": "cube", "points": [[0.5, 0.5, -20.5]], "radius": 4 }, "place": [0, -200, 0] }), || 0.0).unwrap();
    let arch = state.forms().iter().position(|f| f.0.legs.is_some()).unwrap();
    apply(&mut state, "select_form", &json!({ "index": arch }), || 0.0).unwrap();
    state.refresh(|| 0.0);
    let floor = crate::floor::legs_ground(&state.others.iter().map(|i| (&i.spec, i.place, i.bounds)).collect::<Vec<_>>(), state.floor_gap);
    assert_eq!(lowest(&state) as f64, floor, "the legs did not follow the floor down");
    assert!(floor < 0.0);
    // uneven: kept, told back, and built without legs
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "points": [[-19.5, 0.5, 30.5], [20.5, 0.5, 36.5]] } }), || 0.0).unwrap();
    assert!(state.spec.legs.is_some());
    assert!(lowest(&state) > 20, "an uneven arch stood on legs");
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "legs": "none" } }), || 0.0).unwrap();
    assert_eq!(state.spec.legs, None);
}

/// An arch's Pillar height over MCP: told by get_workspace, set by
/// set_pillar_height, which moves the arch and not its points, one step
/// to undo; refused for a form without legs and for a height that is no
/// height.
#[test]
fn an_arches_pillar_height_goes_over_mcp_and_back() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let arch = json!({ "settings": { "form": "arch round", "points": [[-19.5, 0.5, 30.5], [20.5, 0.5, 30.5]], "thick": 4, "depth": 4, "legs": "0,0,0,none" }, "place": [0, 200, 0] });
    let added = said(apply(&mut state, "add_form", &arch, || 0.0).unwrap());
    assert!(added["forms"][1]["pillar_height"].is_null(), "a form not being edited is told a pillar height");
    // (alone, so that its legs reach the world's 0)
    let alone = said(apply(&mut state, "remove_form", &json!({ "index": 1 }), || 0.0).unwrap());
    assert_eq!(alone["forms"][0]["pillar_height"], 30.0);
    let set = said(apply(&mut state, "set_pillar_height", &json!({ "index": 0, "height": 42 }), || 0.0).unwrap());
    assert_eq!((set["forms"][0]["pillar_height"].as_f64(), set["forms"][0]["place"][2].as_f64()), (Some(42.0), Some(12.0)));
    assert_eq!(state.spec.points, [DVec3::new(-19.5, 0.5, 30.5), DVec3::new(20.5, 0.5, 30.5)]);
    assert_eq!(said(apply(&mut state, "get_workspace", &json!({}), || 0.0).unwrap())["forms"][0]["pillar_height"], 42.0);
    assert!(state.undo());
    assert_eq!(state.arch_pillar_height(), Some(30.0));
    for bad in [json!({ "index": 0, "height": -1 }), json!({ "index": 0, "height": "tall" }), json!({ "index": 0 })] {
        assert!(apply(&mut state, "set_pillar_height", &bad, || 0.0).unwrap_err().contains("microbricks"), "{bad} was accepted");
    }
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "legs": "none" } }), || 0.0).unwrap();
    assert!(apply(&mut state, "set_pillar_height", &json!({ "index": 0, "height": 10 }), || 0.0).unwrap_err().contains("legs"));
}

#[test]
fn a_maze_is_added_and_changed_and_a_hostile_one_refused() {
    use brickloft_core::maze::{Kind, Maze, USUAL_HEIGHT, USUAL_SIZE};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    // by its form alone: the size the editor starts one at, plain walls, a maze's three colours
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "maze" } }), || 0.0).unwrap());
    assert_eq!((state.spec.form, state.spec.maze), (brickloft_core::spec::Form::Maze, Maze::default()));
    assert_eq!((state.spec.radius, state.spec.thick, state.spec.rise), (USUAL_SIZE.0, USUAL_SIZE.1, Some(USUAL_HEIGHT)));
    assert_eq!((state.paint.mode, &state.paint.colours), (Mode::Pattern, &crate::paint::maze_palettes("none")[0]));
    assert_eq!(added["forms"][0]["settings"]["maze"], "theta,6,4,0,1,270,0,0,0,0");
    assert!(added["forms"][0]["bricks"].as_u64().unwrap() > 300, "{}", added["forms"][0]);
    let plain = state.built.bricks.len();
    // changed: more rings, a floor and the way through, which is painted the third colour
    let changed = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "theta,8,6,2,9,90,2,1,0", "radius": 160 } }), || 0.0).unwrap());
    assert_eq!(state.forms()[0].0.maze, Maze { kind: Kind::Theta, rings: 8, divisions: 6, grow: 2, seed: 9, entrance: 90, floor: 2, solution: true, hedge: false, path: false });
    assert!(changed["forms"][0]["bricks"].as_u64().unwrap() as usize > plain);
    let way = crate::paint::WAY;
    assert!(state.painted().iter().filter(|b| b.1 == Some(way)).count() > 10, "the way through is not in its colour");
    // brick walls come in brick colours with the way through last; and a hedge in a hedge's
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "mosaic": ["bricks", 2, 0, 0, 1, 1, 50, 0, 0, 0] } }), || 0.0).unwrap();
    let bricks = &crate::paint::maze_palettes("bricks")[0];
    assert_eq!((&state.forms()[0].1.colours, bricks.len(), bricks[7]), (bricks, 8, way));
    // (the strip on the maze's own grid; the walls, a theta maze's in bricks, on grids turned to them: see `State::turned_painted`)
    let walls = state.turned_painted().iter().flat_map(|part| part.bricks.iter().map(|b| b.1)).filter(|c| *c == Some(bricks[1])).count();
    assert!(state.painted().iter().filter(|b| b.1 == Some(way)).count() > 10 && walls > 100, "{walls} wall bricks of the first brick colour");
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "grid,4,4,0,2,0,0,0,1", "radius": 70, "thick": 6, "rise": 14 } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].1.colours, crate::paint::maze_palettes("hedge")[0]);
    assert!(state.forms()[0].0.maze.hedge && state.built.bricks.len() > 3000, "{} bricks of hedge", state.built.bricks.len());
    // and its footpath, in the stones' colours after the hedge's sixteen
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "grid,4,4,0,2,0,0,0,1,1" } }), || 0.0).unwrap();
    let stones = crate::paint::path_colours();
    assert!(state.forms()[0].0.maze.path && state.forms()[0].1.colours.len() == 16 && state.painted().iter().filter(|b| b.1.is_some_and(|c| stones.contains(&c))).count() > 50);
    // colours given are kept
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "grid,4" }, "colour": { "mode": "pattern", "colours": ["#101010", "#f0f0f0", "#ff0000"] } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].1.colours, vec![[16, 16, 16, 255], [240, 240, 240, 255], [255, 0, 0, 255]]);
    // what is no maze is refused; numbers out of range are brought within it; and one too large or too narrow is refused with the workspace as it was
    for bad in [json!("hexagons"), json!("theta,minus one"), json!("theta,1,2,3,4,5,6,1,0,0,0"), json!(""), json!("theta\nradius = 900")] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": bad } }), || 0.0).is_err(), "{bad} was accepted");
    }
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "theta,-7,9999,-2,3,725,99,5,0", "radius": 60, "thick": 2 } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].0.maze, Maze { kind: Kind::Theta, rings: 2, divisions: 64, grow: 0, seed: 3, entrance: 5, floor: 8, solution: true, hedge: false, path: false });
    let before = state.forms();
    for (hostile, why) in [(json!({ "maze": "theta,40,64,1", "radius": 1000, "thick": 2 }), "too large"), (json!({ "maze": "theta,40", "radius": 100 }), "corridors"), (json!({ "radius": 1e9 }), "too large")] {
        let refused = apply(&mut state, "update_form", &json!({ "index": 0, "settings": hostile }), || 0.0).unwrap_err();
        assert!(refused.contains(why), "{hostile}: {refused}");
        assert_eq!(state.forms(), before);
    }
    // too much hedge for single microbricks is built in larger ones, and says why
    let stepped = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "theta,10,4,0,1,0,0,0,1", "radius": 600, "thick": 30, "rise": 200 } }), || 0.0).unwrap());
    let why = stepped["forms"][0]["size_set_because"].as_str().unwrap_or_default();
    assert!(state.built.grain > 1 && why.contains("hedge"), "brick size {}: {why}", state.built.grain);
}

#[test]
fn a_single_flower_keeps_which_flower_it_is_and_how_it_lies_through_undo_copy_and_save() {
    use brickloft_core::tree::{Bloom, Flower, Kind, Tree};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    // by its kind alone it is a red rose facing up, at its usual size
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": "flower" } }), || 0.0).unwrap());
    assert_eq!((state.spec.tree, state.spec.radius, state.spec.rise), (Tree::of(Kind::Flower), Tree::usual_size(Kind::Flower).1, Some(Tree::usual_size(Kind::Flower).0)));
    assert_eq!((added["forms"][0]["settings"]["bloom"].as_str(), state.paint.colours.as_slice()), (Some("rose,0,0,0,0"), crate::paint::palette("flower").as_slice()));
    let upright = state.built.bricks.clone();
    // which flower and how it lies, given beside the kind in either order of the two, and alone afterwards
    let lying = Bloom { flower: Flower::WaterLily, tilt: 60, turn: 45, stem: true, fallen: true };
    let changed = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "bloom": "waterlily,60,45,1,1", "tree": "flower,3,80,1,90,1" } }), || 0.0).unwrap());
    let wanted = Tree { seed: 3, fullness: 80, bend: 90, extras: true, bloom: lying, ..Tree::of(Kind::Flower) };
    assert_eq!(state.forms()[0].0.tree, wanted);
    assert_eq!(changed["forms"][0]["settings"]["bloom"], "waterlily,60,45,1,1");
    assert_ne!(state.built.bricks, upright);
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "bloom": ["rose", 20] } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].0.tree, Tree { bloom: Bloom { tilt: 20, ..Bloom::default() }, ..wanted });
    // one step back is the lily lying down, and forward again the rose
    assert!(state.undo());
    assert_eq!(state.forms()[0].0.tree, wanted);
    // copied and pasted, and saved and opened, it is the same flower lying the same way
    let (_, copied) = state.copied();
    state.paste(copied);
    assert_eq!(state.forms().iter().filter(|form| form.0.tree == wanted).count(), 2);
    let opened = crate::store::forms_in(&crate::store::describe(&state.forms())).unwrap();
    assert_eq!(opened.iter().map(|form| form.0.tree).collect::<Vec<_>>(), state.forms().iter().map(|form| form.0.tree).collect::<Vec<_>>());
    // what is no flower is refused, and what is out of range is brought within it
    let before = state.forms();
    for bad in [json!("orchid"), json!("rose,steep"), json!("rose,1,2,3,4,5"), json!(""), json!("rose\nradius = 900")] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "bloom": bad } }), || 0.0).is_err(), "{bad} was accepted");
    }
    assert_eq!(state.forms(), before);
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "bloom": "gerbera,900,-90,5,5" } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].0.tree.bloom, Bloom { flower: Flower::Gerbera, tilt: 90, turn: 270, stem: true, fallen: true });
}

#[test]
fn a_dome_is_glazed_when_asked_and_its_glass_is_told_back() {
    use brickloft_core::glass::{Glass, PANE};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    // asked for with the dome, it comes glazed in glass's colours, and its glass is in the settings told back
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "sphere", "points": [[0.5, 0.5, 0.5]], "radius": 20, "thick": 4, "cut": [0, "inf"], "glass": [12, 20, 2, 3, 8] } }), || 0.0).unwrap());
    assert_eq!(state.spec.glass, Some(Glass { width: 12, height: 20, post: 2, rail: 3, corners: 8, ..Glass::DEFAULT }));
    assert_eq!((added["forms"][0]["settings"]["glass"].as_str(), state.paint.mode, state.paint.colours.clone()), (Some("12,20,2,3,8,blocks,0,plain,any,8,1,6,2,1,random,along,lancets,60,5"), Mode::Pattern, crate::paint::palette("glass")));
    // a dome of radius 20 is too small for octagons, and the windows it has are told back
    assert_eq!(added["forms"][0]["glass_corners_used"].as_i64(), Some(6));
    // its panes are as clear as their colour's alpha, told back as #rrggbbaa, and drawn seen through in their colour
    let pane = crate::paint::palette("glass")[PANE as usize];
    assert_eq!((pane[3], added["forms"][0]["colour"]["colours"][1].as_str()), (crate::paint::PANE_ALPHA, Some(hex_of(&pane).as_str())));
    assert!(hex_of(&pane).ends_with("33"));
    assert!(state.built.shades.contains(&PANE) && state.built.shades.len() == state.built.bricks.len());
    let waters = state.waters();
    let drawn: Vec<Option<crate::paint::Rgba>> = state.painted().iter().map(|b| crate::state::seen_through(&waters, b.1, b.2)).collect();
    assert!(state.built.shades.iter().zip(&drawn).all(|(s, d)| (*s == PANE) == d.is_some()), "a pane drawn solid, or a frame seen through");
    assert!(drawn.iter().flatten().all(|d| *d == [pane[0], pane[1], pane[2], crate::paint::drawn_alpha(brickloft_core::glass::alpha_clear(brickloft_core::glass::USUAL_TRANSPARENCY))]));
    // given more alpha, the panes are written to the game as less clear glass
    apply(&mut state, "update_form", &json!({ "index": 0, "colour": { "colours": ["#3d3d40", "#eae0d6cc"] } }), || 0.0).unwrap();
    assert_eq!(state.paint.colours[PANE as usize][3], 0xcc);
    // (and back in glass's own colours, which the glass taken off below takes with it)
    let own: Vec<String> = crate::paint::palette("glass").iter().map(hex_of).collect();
    apply(&mut state, "update_form", &json!({ "index": 0, "colour": { "colours": own } }), || 0.0).unwrap();
    // a glass with the transparency it once had, a sixth number, is refused
    assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, 80] } }), || 0.0).is_err());
    // the first few values alone, the rest as glass starts out
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [24] } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].0.glass, Some(Glass { width: 24, ..Glass::DEFAULT }));
    // a glass box's solid floor, the seventh value, 1 or 0
    let floored = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, "blocks", 1] } }), || 0.0).unwrap());
    assert_eq!((state.forms()[0].0.glass, floored["forms"][0]["settings"]["glass"].as_str()), (Some(Glass { floor: true, ..Glass::DEFAULT }), Some("16,16,2,2,6,blocks,1,plain,any,8,1,6,2,1,random,along,lancets,60,5")));
    // taken off, it is the plain dome in the plain colour
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": "none" } }), || 0.0).unwrap();
    assert_eq!((state.forms()[0].0.glass, state.forms()[0].1.mode), (None, Mode::Solid));
    assert!(state.built.shades.is_empty());
    // and a value that is not a number is refused, with nothing changed
    assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": ["clear"] } }), || 0.0).is_err());
    assert_eq!(state.forms()[0].0.glass, None);
}

/// Stained glass over MCP: a round window given stained glass comes in
/// stained glass's colours and tells the subject it drew; a picture
/// asked for on a window too small for one is set to geometric, with the
/// reason told back, which goes once the window is made larger; plain
/// glass again brings plain glass's colours; and a spline that cannot be
/// glazed has its glass taken off, says why, and is in the plain colour.
#[test]
fn stained_glass_is_told_back_with_its_fallback() {
    use brickloft_core::glass::{Kind, Subject};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "circle", "points": [[0.5, 0.5, 8.5]], "radius": 8, "depth": 3, "fill": true, "plane": 1, "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained", "cathedral"] } }), || 0.0).unwrap());
    let glass = state.spec.glass.unwrap();
    assert_eq!((glass.kind, glass.subject), (Kind::Stained, Subject::Geometric));
    let why = added["forms"][0]["glass_set_because"].as_str().unwrap_or_default();
    assert!(why.contains("24") && why.contains("Geometric"), "{}", added["forms"][0]);
    assert_eq!(added["forms"][0]["glass_subject_used"].as_str(), Some("geometric"));
    assert_eq!(state.paint.colours, crate::paint::palette("stained glass"));
    // made larger, the reason goes, and the subject stays as it was set
    let grown = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "radius": 20 } }), || 0.0).unwrap());
    assert!(grown["forms"][0]["glass_set_because"].is_null(), "{}", grown["forms"][0]);
    assert_eq!(grown["forms"][0]["glass_subject_used"].as_str(), Some("geometric"));
    // asked again for a picture, the larger window draws it
    let pictured = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained", "cathedral"] } }), || 0.0).unwrap());
    assert_eq!((pictured["forms"][0]["glass_subject_used"].as_str(), pictured["forms"][0]["glass_set_because"].is_null()), (Some("cathedral"), true));
    assert!(state.built.shades.iter().collect::<std::collections::HashSet<_>>().len() >= 5);
    // a greenhouse in stripes across its curve, and asked for diagonal stripes, along it, with the reason told back
    let green = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "arch round", "points": [[-20.5, 0.5, 0.5], [20.5, 0.5, 0.5]], "thick": 4, "depth": 40, "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained", "geometric", 8, 1, 6, 2, 1, "striped", "across"] } }), || 0.0).unwrap());
    assert_eq!((green["forms"][0]["glass_pattern_used"].as_str(), green["forms"][0]["glass_set_because"].is_null()), (Some("striped"), true));
    let slanted = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained", "geometric", 8, 1, 6, 2, 1, "striped", "diagonal"] } }), || 0.0).unwrap());
    assert!(slanted["forms"][0]["glass_set_because"].as_str().is_some_and(|why| why.contains("Along")), "{}", slanted["forms"][0]);
    assert_eq!(state.spec.glass.map(|g| g.direction), Some(brickloft_core::glass::Direction::Along));
    // plain again, in plain glass's colours
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, "blocks", 0, "plain"] } }), || 0.0).unwrap();
    assert_eq!(state.paint.colours, crate::paint::palette("glass"));
    // a spline out of its plane cannot be glazed: its glass is taken off, it is said why, and it is in the plain colour
    let tilted = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "spline", "points": [[-20.5, 0.5, 0.5], [0.5, 4.5, 0.5], [20.5, 0.5, 9.5]], "thick": 3, "depth": 10, "glass": [16] } }), || 0.0).unwrap());
    assert!(tilted["forms"][0]["glass_set_because"].as_str().is_some_and(|why| why.contains("one plane")), "{}", tilted["forms"][0]);
    assert_eq!((state.spec.glass, state.paint.mode), (None, Mode::Solid));
}

/// A cathedral rose on a window too small for all its parts says so over
/// MCP as the panel does, naming the control and the value that give it
/// all (the user, 2026-11-23: "exactly what you need to do to fix it");
/// the radius set to that value, the note goes, and half a microbrick
/// less it stays. The user's window: 101 microbricks across.
#[test]
fn a_cathedral_note_names_the_radius_that_removes_it() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "circle", "points": [[0.5, 0.5, 50.5]], "radius": 50, "depth": 3, "fill": true, "plane": 1, "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained", "cathedral"] } }), || 0.0).unwrap());
    let note = added["forms"][0]["detail_held_because"].as_str().unwrap_or_else(|| panic!("no note: {}", added["forms"][0])).to_string();
    assert!(note.starts_with("This window is too small for the whole cathedral rose"), "{note}");
    let radius: f64 = note.split("Set Radius to ").nth(1).and_then(|r| r.split(" or more").next()).and_then(|r| r.parse().ok()).unwrap_or_else(|| panic!("no Radius and value in {note:?}"));
    assert_eq!(state.detail_note().as_deref(), Some(note.as_str()), "the panel and MCP say the same");
    assert!(state.detail_more().is_some_and(|more| more.starts_with("Left out at this size: ")), "{:?}", state.detail_more());
    let under = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "radius": radius - 0.5 } }), || 0.0).unwrap());
    assert!(under["forms"][0]["detail_held_because"].is_string(), "{}", under["forms"][0]);
    let set = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "radius": radius } }), || 0.0).unwrap());
    assert!(set["forms"][0]["detail_held_because"].is_null(), "Radius set to {radius} as the note said, and still: {}", set["forms"][0]["detail_held_because"]);
}

/// Lower arches' height, the last value of `glass`, set over MCP on a
/// Cathedral arched window with tracery: told back, offered by the panel
/// there, and building another window, the arches under the rose lower.
#[test]
fn lower_arches_height_changes_a_cathedral_arched_window() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let glass = |lower: i32| json!([16, 16, 2, 2, 6, "blocks", 0, "stained", "cathedral", 8, 1, 6, 2, 1, "random", "along", "lancets", lower]);
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "arch round", "points": [[-39.5, 0.5, 60.5], [40.5, 0.5, 60.5]], "thick": 4, "depth": 3, "fill": true, "legs": "0,1,4,none", "glass": glass(60) } }), || 0.0).unwrap());
    assert!(added["forms"][0]["settings"]["glass"].as_str().is_some_and(|g| g.ends_with(",lancets,60,5")), "{}", added["forms"][0]["settings"]);
    assert!(brickloft_core::glass::has_tracery(&state.full_spec()), "no tracery on a tall round arch");
    let usual = state.built.bricks.clone();
    let lowered = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": glass(0) } }), || 0.0).unwrap());
    assert!(lowered["forms"][0]["settings"]["glass"].as_str().is_some_and(|g| g.ends_with(",lancets,0,5")), "{}", lowered["forms"][0]["settings"]);
    assert_eq!(state.forms()[0].0.glass.map(|g| g.lower_arches), Some(0));
    assert_ne!(state.built.bricks, usual, "the window was built the same with the arches under the rose at their lowest");
    // (out of range, held to it)
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": glass(250) } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].0.glass.map(|g| g.lower_arches), Some(100));
}

/// The fallbacks of 2026-11-20 over MCP, said as `glass_set_because`
/// and set: a ring given glass is filled, and a frame of poles, not
/// built yet, is blocks, with the save field still read.
/// A curved band given just `stained` over MCP starts as the panel
/// starts one, Geometric, Striped, Along; a round window and a band
/// whose subject is named keep what they are given.
#[test]
fn a_band_made_stained_over_mcp_starts_striped_along_its_curve() {
    use brickloft_core::glass::{Direction, Pattern, Subject};
    let mut state = State::new();
    let green = json!({ "form": "arch round", "points": [[-20.5, 0.5, 0.5], [20.5, 0.5, 0.5]], "thick": 4, "depth": 40 });
    let mut settings = green.clone();
    settings["glass"] = json!([16, 16, 2, 2, 6, "blocks", 0, "stained"]);
    apply(&mut state, "add_form", &json!({ "settings": settings }), || 0.0).unwrap();
    let glass = state.spec.glass.unwrap();
    assert_eq!((glass.subject, glass.pattern, glass.direction), (Subject::Geometric, Pattern::Striped, Direction::Along));
    // plain, then made stained by update_form: the same
    let mut plain = green.clone();
    plain["glass"] = json!("16");
    apply(&mut state, "add_form", &json!({ "settings": plain }), || 0.0).unwrap();
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": "16,16,2,2,6,blocks,0,stained" } }), || 0.0).unwrap();
    let glass = state.spec.glass.unwrap();
    assert_eq!((glass.subject, glass.pattern), (Subject::Geometric, Pattern::Striped));
    // a subject named is kept
    let mut named = green;
    named["glass"] = json!([16, 16, 2, 2, 6, "blocks", 0, "stained", "any"]);
    apply(&mut state, "add_form", &json!({ "settings": named }), || 0.0).unwrap();
    assert_eq!(state.spec.glass.map(|g| g.subject), Some(Subject::Any));
    // a round window is no band, and starts as stained glass does
    apply(&mut state, "add_form", &json!({ "settings": { "form": "circle", "points": [[0.5, 0.5, 20.5]], "radius": 20, "depth": 3, "fill": true, "plane": 1, "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained"] } }), || 0.0).unwrap();
    assert_eq!(state.spec.glass.map(|g| (g.subject, g.pattern)), Some((Subject::Any, Pattern::Random)));
}

#[test]
fn a_glazed_ring_and_a_frame_of_poles_fall_back_and_say_why() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let ring = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "circle", "points": [[0.5, 0.5, 20.5]], "radius": 20, "depth": 3, "fill": false, "plane": 1, "glass": [16, 16, 2, 2, 6, "poles"] } }), || 0.0).unwrap());
    let why = ring["forms"][0]["glass_set_because"].as_str().unwrap_or_default();
    assert!(why.contains("ring") && why.contains("poles"), "{}", ring["forms"][0]);
    assert_eq!(ring["forms"][0]["settings"]["fill"].as_str(), Some("true"), "{}", ring["forms"][0]["settings"]);
    assert!(state.spec.fill && state.spec.glass.is_some_and(|g| g.frame == brickloft_core::glass::Bars::Blocks));
}

#[test]
fn an_arch_is_built_as_hedge_when_asked_and_stays_hedge_through_undo_copy_and_save() {
    use brickloft_core::tree::{Kind, Tree};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let feet = json!([[-29.5, 0.5, 0.5], [30.5, 0.5, 0.5]]);
    // asked for with the arch, it comes as hedge in a hedge's colours, with the hedge's own settings beside it
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "arch pointed", "points": feet, "thick": 10, "depth": 12, "hedge": true, "tree": "hedge,3,80,5,40,1" } }), || 0.0).unwrap());
    assert!(state.spec.hedge && state.spec.hedged());
    assert_eq!(state.spec.tree, Tree { seed: 3, fullness: 80, bend: 40, extras: true, ..Tree::of(Kind::Hedge) });
    assert_eq!((added["forms"][0]["settings"]["hedge"].as_str(), state.paint.mode, state.paint.colours.as_slice()), (Some("true"), Mode::Pattern, crate::paint::palette("hedge").as_slice()));
    let hedge = state.built.bricks.len();
    assert!(hedge > 2000 && state.built.shades.len() == hedge, "{hedge} bricks");
    // taken off, it is the plain arch; put back on a plain arch, it is hedge in a hedge's colours again
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "hedge": false }, "colour": { "mode": "one", "colours": ["#808080"] } }), || 0.0).unwrap();
    assert!(!state.forms()[0].0.hedge && state.built.bricks.len() < 400, "{} bricks", state.built.bricks.len());
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "hedge": true } }), || 0.0).unwrap();
    assert_eq!((state.built.bricks.len(), state.forms()[0].1.colours.as_slice()), (hedge, crate::paint::palette("hedge").as_slice()));
    // one step back is the plain arch, and forward again the hedge
    assert!(state.undo() && !state.forms()[0].0.hedge);
    assert!(state.redo() && state.forms()[0].0.hedge);
    // copied and pasted, and saved and opened, both are hedge
    let (_, copied) = state.copied();
    state.paste(copied);
    assert_eq!(state.forms().iter().filter(|form| form.0.hedged()).count(), 2);
    let opened = crate::store::forms_in(&crate::store::describe(&state.forms())).unwrap();
    assert_eq!(opened.iter().map(|form| (form.0.hedge, form.0.tree)).collect::<Vec<_>>(), state.forms().iter().map(|form| (form.0.hedge, form.0.tree)).collect::<Vec<_>>());
    // what is neither true nor false is refused
    for bad in [json!("yes"), json!(1), json!("true\nradius = 900"), json!("")] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "hedge": bad } }), || 0.0).is_err(), "{bad} was accepted");
    }
}

/// Phase 8's kinds and their settings over MCP: a quiver tree, a troop
/// of porcini and a vine on a post are added, told back in the workspace,
/// and read from a save as they were sent; how fungi stand, a setting
/// taken out, is refused with what to send.
#[test]
fn phase_8s_plants_go_there_and_back_over_mcp() {
    use brickloft_core::tree::{Climb, Kind, Tree};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let cases = [
        (json!({ "form": "tree", "tree": "aloe,4", "trunk": 70, "rise": 40, "radius": 18 }), "trunk", "70", Tree { seed: 4, trunk: 70, ..Tree::of(Kind::Aloe) }),
        (json!({ "form": "tree", "tree": "porcini,2,30,8", "rise": 6, "radius": 3 }), "tree", "porcini,2,30,8,60,0,100,0,0,0,1,80,0,50,1", Tree { seed: 2, fullness: 30, count: 8, ..Tree::of(Kind::Porcini) }),
        (json!({ "form": "tree", "tree": "vine,3", "vine": "post", "rise": 40, "radius": 15 }), "vine", "post", Tree { seed: 3, climb: Climb::Post, ..Tree::of(Kind::Vine) }),
        (json!({ "form": "tree", "tree": "saguaro", "rise": 60, "radius": 15 }), "tree", "saguaro,1,50,3,10,0,100,0,0,0,1,80,0,50,1", Tree::of(Kind::Saguaro)),
    ];
    for (settings, key, told, tree) in cases {
        let added = said(apply(&mut state, "add_form", &json!({ "settings": settings }), || 0.0).unwrap());
        assert_eq!(state.spec.tree, tree);
        // (the plant just added: a new workspace starts with a form of its own, and the list is not in the order they were added)
        let kind = tree.kind.plant().word;
        let last = added["forms"].as_array().unwrap().iter().find(|f| f["settings"]["form"] == "tree" && f["settings"]["tree"].as_str().is_some_and(|t| t.split(',').next() == Some(kind) && t.split(',').nth(1) == Some(&tree.seed.to_string()))).unwrap();
        assert_eq!(last["settings"][key], told, "{}", last["settings"]);
        assert!(state.built.bricks.len() > 50, "{key}: {} bricks", state.built.bricks.len());
    }
    let opened = crate::store::forms_in(&crate::store::describe(&state.forms())).unwrap();
    assert_eq!(opened.iter().map(|form| form.0.tree).collect::<Vec<_>>(), state.forms().iter().map(|form| form.0.tree).collect::<Vec<_>>());
    let ring = state.forms().iter().position(|form| form.0.tree.kind == Kind::Porcini).unwrap();
    assert!(apply(&mut state, "update_form", &json!({ "index": ring, "settings": { "fungus": "ring" } }), || 0.0).is_err());
    // a kind taken out (2026-11-19) is no kind, and the kinds there are are named
    for old in [json!("mushroom,3"), json!(["morel", 2]), json!("echeveria,4")] {
        let refused = apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": old } }), || 0.0).unwrap_err();
        assert!(refused.contains("`porcini`"), "{refused}");
    }
}

#[test]
fn a_tree_is_added_by_its_kind_alone_at_its_usual_size_and_in_its_own_colours() {
    use brickloft_core::tree::{Kind, Tree};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    // by its kind and seed alone: the usual size, and not a form's usual radius of 8
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": "palm,3" } }), || 0.0).unwrap());
    let (height, spread) = Tree::usual_size(Kind::Palm);
    assert_eq!((state.spec.form, state.spec.tree.kind, state.spec.tree.seed), (brickloft_core::spec::Form::Tree, Kind::Palm, 3));
    assert_eq!((state.spec.rise, state.spec.radius), (Some(height), spread));
    assert_eq!(state.spec.tree, Tree { seed: 3, ..Tree::of(Kind::Palm) }, "the settings not given are not the kind's own");
    assert!(state.built.bricks.len() > 5000 && state.built.shades.len() == state.built.bricks.len(), "{} bricks", state.built.bricks.len());
    // in the palm's colours, as the pattern has them, and told so
    assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (Mode::Pattern, crate::paint::palette("palm").as_slice()));
    assert_eq!(added["forms"][0]["colour"]["mode"], "pattern");
    assert_eq!(added["forms"][0]["settings"]["tree"], "palm,3,60,20,45,0,100,0,0,0,1,80,0,50,1");
    // every brick is painted the colour of its part: trunk and leaves both
    let painted = state.painted();
    let of = |n: usize| painted.iter().filter(|b| b.2 == 0 && b.1 == Some(crate::paint::palette("palm")[n])).count();
    assert!(of(0) > 100 && of(1) > 1000, "{} of trunk, {} of leaves", of(0), of(1));
    // a size and a list of settings are taken as given, and a form changed into a tree comes in the tree's colours
    let small = said(apply(&mut state, "update_form", &json!({ "index": 1, "settings": { "form": "tree", "tree": ["oak", 7, 80, 3, 20, 0], "radius": 20, "rise": 36, "points": [[0.5, 0.5, 0.5]] } }), || 0.0).unwrap());
    assert_eq!(small["forms"][1]["settings"]["tree"], "oak,7,80,3,20,0,100,0,0,0,1,80,0,50,1");
    assert_eq!(small["forms"][1]["colour"]["mode"], "pattern");
    assert_eq!(small["forms"][1]["box_in_grid"]["size"][2].as_f64().map(|v| v <= 37.0 && v > 28.0), Some(true), "{}", small["forms"][1]["box_in_grid"]);
    // what is not a tree is refused, and what is out of range is brought within it
    for bad in [json!("baobab"), json!("oak,minus one"), json!("oak,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15"), json!(""), json!("pine\nradius = 900")] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "tree": bad } }), || 0.0).is_err(), "{bad} was accepted");
    }
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "tree": "pine,1,5000,-3,999,7", "radius": 12, "rise": 30 } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].0.tree, Tree { fullness: 100, count: 4, bend: 100, extras: true, ..Tree::of(Kind::Pine) });
    // a tree too large to build at any brick size is refused, and the workspace is as it was
    let before = state.forms();
    assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "radius": 5000, "rise": 5000 } }), || 0.0).is_err());
    assert_eq!(state.forms(), before);
    // a bush and a flower are kinds of the same form, each at its own size and in its own colours
    for (kind, name) in brickloft_core::tree::KINDS {
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "arch round", "points": [[0.5, 0.5, 0.5], [9.5, 0.5, 0.5]], "radius": 8, "rise": "natural" } }), || 0.0).unwrap();
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "tree", "tree": name, "radius": Tree::usual_size(kind).1 / 2.0, "rise": Tree::usual_size(kind).0 / 2.0, "points": [[0.5, 0.5, 0.5]] } }), || 0.0).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (spec, paint, _) = &state.forms()[0];
        assert_eq!((spec.form, spec.tree, paint.colours.as_slice()), (brickloft_core::spec::Form::Tree, Tree::of(kind), crate::paint::palette(name).as_slice()), "{name}");
    }
    // a plant made an arch again goes back to the plain colour, as the panel's Form list leaves it
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "arch round", "points": [[0.5, 0.5, 0.5], [9.5, 0.5, 0.5]], "radius": 8, "rise": "natural" } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].1, Paint::default());
}

#[test]
fn forms_are_told_where_they_are_and_how_far_apart() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    // two balls of radius 5.5, 30 apart along x, the second on a grid turned a quarter turn about z
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "sphere", "points": [[0.5, 0.5, 0.5]], "radius": 5.5, "fill": true }, "place": [0, 0, 0] }), || 0.0).unwrap();
    let both = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "sphere", "points": [[0.5, 0.5, 0.5]], "radius": 5.5, "fill": true }, "place": [30, 0, 0] }), || 0.0).unwrap());
    let (near, far) = (&both["forms"][1], &both["forms"][0]);
    assert_eq!(near["box_in_grid"], json!({ "low": [-5.0, -5.0, -5.0], "high": [6.0, 6.0, 6.0], "size": [11.0, 11.0, 11.0] }));
    assert_eq!(far["box_in_world"]["centre"], json!([30.5, 0.5, 0.5]));
    let apart = said(apply(&mut state, "measure_between", &json!({ "from": 1, "to": 0 }), || 0.0).unwrap());
    assert_eq!(apart["centre_to_centre_in_world"], json!([30.0, 0.0, 0.0]));
    assert_eq!(apart["distance_between_centres"], 30.0);
    // 19 of air between them along x; along y and z they overlap by their whole width
    assert_eq!(apart["gap_between_boxes_in_their_grid"], json!([19.0, -11.0, -11.0]));
    // on a grid of its own, a quarter turn about z: x in the grid is y in the world
    let turned = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "on_grid": 5, "grid_degrees": [0, 0, 90] } }), || 0.0).unwrap());
    assert_eq!(turned["forms"][0]["box_in_world"]["centre"], json!([-0.5, 30.5, 0.5]));
    let apart = said(apply(&mut state, "measure_between", &json!({ "from": 1, "to": 0 }), || 0.0).unwrap());
    assert_eq!((apart["on_the_same_grid"].clone(), apart["gap_between_boxes_in_their_grid"].clone()), (json!(false), Value::Null));
    assert!(apply(&mut state, "measure_between", &json!({ "from": 0, "to": 9 }), || 0.0).is_err());
}

#[test]
fn one_dot_of_a_form_is_moved_added_and_taken_off() {
    let mut state = State::new(); // an arch: two feet
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let before = state.spec.points.clone();
    let moved = said(apply(&mut state, "move_point", &json!({ "index": 0, "point": 1, "to": [12.5, 0.5, 0.5] }), || 0.0).unwrap());
    assert_eq!(moved["forms"][0]["points"][1], json!([12.5, 0.5, 0.5]));
    assert_eq!((state.spec.points[0], state.spec.points[1]), (before[0], DVec3::new(12.5, 0.5, 0.5)), "the other foot moved too");
    // An arch takes no added point, nor does any form but grass: each
    // tool says so and leaves the workspace as it was.
    let now = state.forms();
    for (tool, arguments) in [
        ("add_pull_point", json!({ "index": 0, "at": [2.5, 0.5, 8.5], "pulled_by": [0, 0, 3] })),
        ("move_pull_point", json!({ "index": 0, "added_point": 0, "pulled_by": [0, 0, 6] })),
        ("remove_pull_point", json!({ "index": 0, "added_point": 0 })),
    ] {
        let refused = apply(&mut state, tool, &arguments, || 0.0).unwrap_err();
        assert!(refused.starts_with("only a lawn"), "{tool}: {refused}");
        assert_eq!(state.forms(), now, "{tool} changed the workspace");
    }
    // On a lawn they are the touches of its brush: one added, made to push further, and taken off.
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "landscape" } }), || 0.0).unwrap();
    let foot = state.spec.points[0];
    let touched = said(apply(&mut state, "add_pull_point", &json!({ "index": 0, "at": foot.to_array(), "pulled_by": [12, 0, 3], "reach": 6 }), || 0.0).unwrap());
    assert_eq!(touched["forms"][0]["added_points"], json!([{ "at": rounded(foot), "pulled_by": [12.0, 0.0, 3.0] }]));
    assert_eq!(state.spec.pull_reach, 6.0);
    let high = state.built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap();
    apply(&mut state, "move_pull_point", &json!({ "index": 0, "added_point": 0, "pulled_by": [12, 0, 15] }), || 0.0).unwrap();
    assert!(state.built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap() > high, "pushing the touch further did not raise the ground");
    apply(&mut state, "remove_pull_point", &json!({ "index": 0, "added_point": 0 }), || 0.0).unwrap();
    assert!(state.spec.pulls.is_empty());
    // each is one step to undo
    assert!(state.undo() && state.spec.pulls.len() == 1);
    let now = state.forms();
    for (tool, bad) in [
        // (a lawn from another form's points has dots round the area they covered, a dozen or so: see `brickloft_core::spec::landscape_area`)
        ("move_point", json!({ "index": 0, "point": 999, "to": [0, 0, 0] })),
        ("move_point", json!({ "index": 0, "point": 0, "to": [0, 0] })),
        ("move_point", json!({ "index": 0, "point": 0, "to": [1e9, 0, 0] })),
        ("move_pull_point", json!({ "index": 0, "added_point": 4, "pulled_by": [0, 0, 1] })),
        ("remove_pull_point", json!({ "index": 0 })),
        ("add_pull_point", json!({ "index": 0, "at": [0, 0, 0], "pulled_by": [0, 0, 1], "reach": 0 })),
    ] {
        assert!(apply(&mut state, tool, &bad, || 0.0).is_err(), "{tool} took {bad}");
        assert_eq!(state.forms(), now, "{tool} with {bad} changed the workspace");
    }
}

#[test]
fn a_grids_angle_goes_to_four_numbers_and_back() {
    for turns in [[0.0, 0.0, 0.0], [30.0, 0.0, 0.0], [0.0, 45.0, 0.0], [0.0, 0.0, -120.0], [10.0, 20.0, 30.0]] {
        let grid = grid_from_degrees(turns);
        assert!((grid.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-12);
        let back = degrees_from_grid(grid);
        assert!((0..3).all(|k| (back[k] - turns[k]).abs() < 1e-3), "{turns:?} came back as {back:?}");
    }
    // a quarter turn about z takes x to y
    let [x, y, z, w] = grid_from_degrees([0.0, 0.0, 90.0]);
    assert!((x.abs() + y.abs()) < 1e-12 && (z - w).abs() < 1e-12);
}
#[test]
fn a_form_is_joined_to_another_and_its_join_rounded() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "cube", "points": [[0, 0, 8]], "radius": 8, "fill": true }, "place": [0, 0, 0] }), || 0.0).unwrap();
    let ball = json!({ "form": "sphere", "points": [[0, 0, 0]], "radius": 9, "fill": true });
    // set half in the cube's corner, it is joined to it by a smooth union, as a form dragged into another is
    let added = said(apply(&mut state, "add_form", &json!({ "settings": ball, "place": [9, 3, 15] }), || 0.0).unwrap());
    assert_eq!(added["forms"][0]["settings"]["blend"], "2");
    // and set apart, it is only two forms in one place, each its own bricks
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": "none" } }), || 0.0).unwrap();
    state.refresh(|| 0.0);
    let own = state.built.bricks.len() + state.others[0].built.bricks.len();
    assert_eq!(state.painted().len(), own);
    // joined, the two are one build with no brick's box in another's, and a blend rounds the join
    let room = |state: &State| state.painted().iter().map(|b| b.0.volume()).sum::<f64>();
    let shares_room = |state: &State| {
        let all = state.painted();
        let unit_box = |b: &crate::state::Painted| ([0, 1, 2].map(|k| 2 * b.0.min[k] + b.3[k]), [0, 1, 2].map(|k| 2 * (b.0.min[k] + b.0.ext[k]) + b.3[k]));
        all.iter().enumerate().any(|(n, a)| all[n + 1..].iter().any(|b| (0..3).all(|k| unit_box(a).0[k] < unit_box(b).1[k] && unit_box(b).0[k] < unit_box(a).1[k])))
    };
    let joined = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": 0 } }), || 0.0).unwrap());
    assert_eq!(joined["forms"][0]["settings"]["blend"], "0");
    state.refresh(|| 0.0);
    assert!(state.joined() && !shares_room(&state));
    let sharp = room(&state);
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": 4 } }), || 0.0).unwrap();
    state.refresh(|| 0.0);
    assert!(!shares_room(&state) && room(&state) > sharp + 20.0, "a blend of 4 added {} microbricks", room(&state) - sharp);
    // a blend past what a join can be fitted with is refused, and changes nothing
    for blend in [json!(6.5), json!(-1), json!("wide"), json!(1e300)] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": blend } }), || 0.0).is_err(), "{blend} was taken for a blend");
    }
    assert_eq!(state.spec.blend, Some(4.0));
    // and `none` sets the form apart again
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": "none" } }), || 0.0).unwrap();
    assert!(!state.joined());
}

#[test]
fn a_form_is_cut_out_of_another_and_one_joined_half_a_microbrick_off_is_moved() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "cube", "points": [[0, 0, 8]], "radius": 8, "fill": true }, "place": [0, 0, 0] }), || 0.0).unwrap();
    let ball = json!({ "form": "sphere", "points": [[0, 0, 0]], "radius": 9, "fill": true, "blend": 0 });
    let room = |state: &State| state.painted().iter().map(|b| b.0.volume()).sum::<f64>();
    let cube = room(&state);
    // joined half a microbrick off along x and z, it is moved by that half, and the two are fitted as one
    let joined = said(apply(&mut state, "add_form", &json!({ "settings": ball, "place": [9.5, 3, 14.5] }), || 0.0).unwrap());
    assert_eq!((joined["forms"][0]["place"].clone(), joined["forms"][0]["settings"]["carve"].as_str()), (json!([10.0, 3.0, 15.0]), Some("false")));
    assert!(room(&state) > cube + 200.0);
    // cut out instead, none of it is built and the cube has lost a corner
    let cut = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "carve": true, "blend": 2 } }), || 0.0).unwrap());
    assert_eq!(cut["forms"][0]["settings"]["carve"], "true");
    assert!(state.painted().iter().all(|b| b.2 == 1) && room(&state) < cube - 200.0, "{} microbricks left of a cube of {cube}", room(&state));
    // and a setting that is no true or false is refused
    assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "carve": "a little" } }), || 0.0).is_err());
    assert!(state.spec.carve);
}

#[test]
fn a_cube_is_added_resized_and_moved() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let low_high = |state: &State| {
        let b = &state.built.bricks;
        ([0, 1, 2].map(|k| b.iter().map(|b| b.min[k]).min().unwrap()), [0, 1, 2].map(|k| b.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap()))
    };
    // named alone, it stands where the editor would put one: 16 each way, on the floor
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "cube", "fill": true } }), || 0.0).unwrap());
    assert_eq!(added["forms"][0]["settings"]["form"], "cube");
    assert_eq!((state.spec.form, state.others.len()), (brickloft_core::spec::Form::Cube, 1));
    assert_eq!(low_high(&state), ([-8, -8, 0], [8, 8, 16]));
    // a floor 40 by 30 and 2 deep: half a side of 20, and a stretch along each axis
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "points": [[0, 0, 1]], "radius": 20, "stretch": [1, 0.75, 0.05] } }), || 0.0).unwrap();
    assert_eq!(low_high(&state), ([-20, -15, 0], [20, 15, 2]));
    assert_eq!((state.built.bricks.len(), state.built.error), (1, 0.0));
    // hollow, it is a frame; and a pattern is laid through its 2
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "fill": false, "thick": 3 } }), || 0.0).unwrap();
    assert_eq!((state.built.bricks.len(), state.built.error), (4, 0.0));
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "fill": true, "mosaic": ["planks", 2, 0, 0, 1] } }), || 0.0).unwrap();
    assert!(state.built.bricks.len() > 20 && state.built.bricks.iter().all(|b| (b.min[2], b.ext[2]) == (0, 2)));
    // in the planks' colours, as `add_form` and the panel give a mosaic: in one colour it does not show (it kept its one colour)
    assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (crate::paint::Mode::Pattern, crate::paint::palette("planks").as_slice()));
    // and a change that leaves the mosaic as it was leaves the colours, as do colours of the caller's own
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "mosaic": ["planks", 3, 0, 0, 7] } }), || 0.0).unwrap();
    assert_eq!(state.paint.colours, crate::paint::palette("planks"));
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "mosaic": ["bricks", 2, 0, 0, 1] }, "colour": { "mode": "pattern", "colours": ["#101010", "#f0f0f0"] } }), || 0.0).unwrap();
    assert_eq!(state.paint.colours, vec![[16, 16, 16, 255], [240, 240, 240, 255]]);
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "mosaic": ["planks", 2, 0, 0, 1] } }), || 0.0).unwrap();
    // its one point is its middle
    apply(&mut state, "move_point", &json!({ "index": 0, "point": 0, "to": [10, 0, 1] }), || 0.0).unwrap();
    assert_eq!(low_high(&state), ([-10, -15, 0], [30, 15, 2]));
    // a tube left on by another form is not kept, and what cannot be built is refused
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "tube": true, "mosaic": "none" } }), || 0.0).unwrap();
    assert!(!state.spec.tube && state.built.bricks.len() == 1);
    // (the mosaic taken off, it is back in the plain colour, as the panel's Texture list leaves it)
    assert_eq!(state.paint, Paint::default());
    let now = state.forms();
    for bad in [json!({ "stretch": [1, 1] }), json!({ "stretch": [1e9, 1, 1] }), json!({ "radius": 0 }), json!({ "stretch": ["wide", 1, 1] })] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": bad }), || 0.0).is_err(), "{bad} was taken");
        assert_eq!(state.forms(), now, "{bad} changed the workspace");
    }
}

#[test]
fn a_bookcase_is_added_by_its_form_alone_and_resized_and_refilled() {
    use brickloft_core::furniture::{Furniture, Kind};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let low_high = |state: &State| {
        let b = &state.built.bricks;
        ([0, 1, 2].map(|k| b.iter().map(|b| b.min[k]).min().unwrap()), [0, 1, 2].map(|k| b.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap()))
    };
    let books = |state: &State| state.built.shades.iter().filter(|s| **s >= brickloft_core::furniture::FIRST_BOOK).count();
    // named alone, it is the bookcase the editor starts: its usual size, on the floor, in its own colours
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture" } }), || 0.0).unwrap());
    assert_eq!((added["forms"][0]["settings"]["form"].as_str(), added["forms"][0]["settings"]["furniture"].as_str()), (Some("furniture"), Some("bookcase,1,2,0,11,34,3,1,1,85,0,0,0,0,1,32,0")));
    assert_eq!((state.spec.form, state.spec.furniture, state.others.len()), (brickloft_core::spec::Form::Furniture, Furniture::of(Kind::Bookcase), 1));
    assert_eq!(low_high(&state), ([-18, -5, 0], [18, 5, 60]));
    assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (Mode::Pattern, crate::paint::palette("bookcase").as_slice()));
    assert!(state.built.error == 0.0 && state.built.shades.len() == state.built.bricks.len() && books(&state) > 40);
    // resized as a cube is, by half a side and a stretch, and its settings given as a list: 80 by 8 by 48, bare
    let wide = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": ["bookcase", 7, 1, 4, 9, 0, 0, 0, 0, 0], "radius": 4, "stretch": [10, 1, 6], "points": [[0, 0, 24]] } }), || 0.0).unwrap());
    assert_eq!(wide["forms"][0]["settings"]["furniture"], "bookcase,7,1,4,9,0,0,0,0,0,0,0,0,0,1,32,0");
    assert_eq!(low_high(&state), ([-40, -4, 0], [40, 4, 48]));
    // two sides, a top, a bottom and four shelves, each one brick
    assert_eq!((state.built.bricks.len(), books(&state), state.built.error), (8, 0, 0.0));
    assert_eq!(state.paint.colours.as_slice(), crate::paint::palette("bookcase").as_slice(), "update_form recoloured a form it was not asked to");
    // filled, by the kind and the settings up to the one wanted; the same seed is the same books, and another seed others
    let fill = json!({ "index": 0, "settings": { "furniture": "bookcase,7,1,4,9,0,0,0,0,100" } });
    apply(&mut state, "update_form", &fill, || 0.0).unwrap();
    let first = state.built.bricks.clone();
    assert!(books(&state) > 150, "{} books", books(&state));
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": "bookcase,8,1,4,9,0,0,0,0,100" } }), || 0.0).unwrap();
    assert!(state.built.bricks != first);
    apply(&mut state, "update_form", &fill, || 0.0).unwrap();
    assert_eq!(state.built.bricks, first);
    // the kind alone is the kind as it starts, and the first few settings leave the rest its own
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": "bookcase,3,4" } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].0.furniture, Furniture { seed: 3, board: 4, ..Furniture::of(Kind::Bookcase) });
    // what is out of range is brought within it, and what is no furniture is refused, leaving the workspace as it was
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": "bookcase,1,99,999,1,2,99,5,5,500" } }), || 0.0).unwrap();
    assert_eq!(state.forms()[0].0.furniture, Furniture { kind: Kind::Bookcase, seed: 1, board: 8, shelves: 60, spacing: 3, bay: 4, plinth: 20, back: true, moulding: true, books: 100, ..brickloft_core::furniture::Furniture::of(brickloft_core::furniture::Kind::Bookcase) });
    let now = state.forms();
    for bad in [json!({ "furniture": "wardrobe" }), json!({ "furniture": "bookcase,-1" }), json!({ "furniture": "bookcase,1,thick" }), json!({ "furniture": "bookcase,1,2,0,11,34,3,1,1,85,modern" }), json!({ "furniture": "bookcase", "radius": 1000 }), json!({ "furniture": "bookcase,1,1,0,3,4,0,1,0,100", "radius": 500, "stretch": [2, 0.05, 2] })] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": bad }), || 0.0).is_err(), "{bad} was taken");
        assert_eq!(state.forms(), now, "{bad} changed the workspace");
    }
    // a form changed into furniture comes in the furniture's colours, and keeps the colours asked for with the change
    apply(&mut state, "update_form", &json!({ "index": 1, "settings": { "form": "furniture", "radius": 5, "stretch": [2, 1, 3], "points": [[0, 0, 15]] } }), || 0.0).unwrap();
    let (spec, paint, _) = &state.forms()[1];
    assert_eq!((spec.form, paint.mode, paint.colours.as_slice()), (brickloft_core::spec::Form::Furniture, Mode::Pattern, crate::paint::palette("bookcase").as_slice()));
    apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": "bookcase,2" }, "colour": { "mode": "pattern", "colours": ["#ffffff", "#dddddd", "#ff0000", "#00ff00", "#0000ff"] } }), || 0.0).unwrap();
    assert_eq!(state.paint.colours.len(), 5);
}

#[test]
fn every_kind_of_furniture_is_added_by_its_name_and_changed_by_its_settings() {
    use brickloft_core::furniture::{Furniture, KINDS};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    for (kind, name) in KINDS {
        // named alone, it is the kind as the editor starts it: its usual size, on the floor, in the colours its seed picks
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": name } }), || 0.0).unwrap_or_else(|e| panic!("{name}: {e}")));
        let [w, d, h] = Furniture::usual_size(kind).map(|v| v as i32);
        assert_eq!((state.spec.form, state.spec.furniture), (brickloft_core::spec::Form::Furniture, Furniture::of(kind)), "{name}");
        let b = &state.built.bricks;
        let (low, high) = ([0, 1, 2].map(|k| b.iter().map(|b| b.min[k]).min().unwrap()), [0, 1, 2].map(|k| b.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap()));
        // (on the floor, or for what hangs with its top where its box's is)
        assert!((low[2] == 0 || high[2] == h) && (0..3).all(|k| high[k] - low[k] <= [w, d, h][k]) && high[2] - low[2] >= h / 2, "{name}: from {low:?} to {high:?}");
        assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (Mode::Pattern, crate::paint::furniture_paint(&state.spec.furniture).as_slice()), "{name}");
        assert!(state.built.shades.len() == state.built.bricks.len() && added["forms"][0]["settings"]["furniture"].as_str().unwrap().starts_with(name), "{name}");
        // its seed and its own settings are the values after the bookcase's ten, and are read back as they were sent
        let sent = json!([name, 5, 2, 0, 11, 34, 3, 1, 1, 40, 2, 3, 1, 1, 0, 12, 1]);
        let before = (state.built.bricks.clone(), state.built.shades.clone());
        let changed = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": sent } }), || 0.0).unwrap_or_else(|e| panic!("{name}: {e}")));
        assert_eq!(state.forms()[0].0.furniture, Furniture { seed: 5, books: 40, count: 2, choice: 3, second: 1, extra: true, shine: false, span: 12, bevel: true, ..Furniture::of(kind) }, "{name}");
        assert_eq!(changed["forms"][0]["settings"]["furniture"], format!("{name},5,2,0,11,34,3,1,1,40,2,3,1,1,0,12,1"), "{name}");
        assert!((state.built.bricks.clone(), state.built.shades.clone()) != before, "{name}: the same piece after its seed and settings were changed");
        apply(&mut state, "remove_form", &json!({ "index": 0 }), || 0.0).unwrap();
    }
    // phase 8's kinds in each of their designs, sent and read back as they were (2026-11-18)
    for (name, most) in [("chandelier", 4), ("fourposter", 4), ("tiffany", 3), ("staircase", 4)] {
        for choice in 1..=most {
            let text = format!("{name},7,2,0,11,34,3,1,1,85,3,{choice},2,1,1,32,0");
            let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": text } }), || 0.0).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(added["forms"][0]["settings"]["furniture"], text);
            assert!(!state.built.bricks.is_empty(), "{text}");
            apply(&mut state, "remove_form", &json!({ "index": 0 }), || 0.0).unwrap();
        }
    }
    // a style word (styles are gone), a kind that is none or was removed, and a value too many are refused, and leave the workspace as it was
    apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": "sofa,3" } }), || 0.0).unwrap();
    assert_eq!(state.paint.colours.as_slice(), crate::paint::furniture_paint(&state.spec.furniture).as_slice());
    let now = state.forms();
    for bad in ["sofa,3,2,0,11,34,3,1,1,85,random", "hammock", "armchair", "stool", "sofa,3,2,0,11,34,3,1,1,85,1,1,1,1,1,12,1,1", "sofa,3,2,0,11,34,3,1,1,85,many"] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": bad } }), || 0.0).is_err(), "{bad} was taken");
        assert_eq!(state.forms(), now, "{bad} changed the workspace");
    }
    // what is out of range is brought within it
    apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": "sofa,3,2,0,11,34,3,1,1,85,999,-4,77" } }), || 0.0).unwrap();
    let f = state.forms()[0].0.furniture;
    assert_eq!((f.count, f.choice, f.second), (12, 0, 12));
}

#[test]
fn a_rule_program_is_refused_and_leaves_the_workspace_as_it_was() {
    let mut state = State::new();
    let before = state.forms();
    assert!(apply(&mut state, "add_form", &json!({ "settings": { "form": "program" } }), || 0.0).is_err());
    assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "program": "Escher,5,5,5" } }), || 0.0).is_err());
    assert!(apply(&mut state, "run_program", &json!({ "action": "play" }), || 0.0).is_err() && apply(&mut state, "list_programs", &json!({}), || 0.0).is_err());
    assert_eq!(state.forms(), before);
}

/// A sphere's Elongate and a round greenhouse's Roof over MCP (the user,
/// 2026-11-21 and 2026-11-22): `rotunda` is told back only off its usual,
/// a vaulted dome raised is taller than wide on upright walls, a glazed
/// circle deeper than 3 is a greenhouse with its roof over the depth and
/// at 3 a window, and a word that is no way or roof is refused.
#[test]
fn a_vault_and_a_round_greenhouse_go_over_mcp_and_back() {
    use brickloft_core::rotunda::{Elongate, Roof};
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let dome = json!({ "settings": { "form": "sphere", "radius": 20, "cut": [0, "inf"], "fill": false, "thick": 3, "stretch": [1, 1, 2] } });
    let added = said(apply(&mut state, "add_form", &dome, || 0.0).unwrap());
    assert!(added["forms"][0]["settings"].get("rotunda").is_none(), "the usual is not told: {}", added["forms"][0]["settings"]);
    let tall = |state: &State| {
        let z: Vec<i32> = state.built.bricks.iter().flat_map(|b| [b.min[2], b.min[2] + b.ext[2]]).collect();
        z.iter().max().unwrap() - z.iter().min().unwrap()
    };
    let stretched = tall(&state);
    let changed = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "rotunda": "vault" } }), || 0.0).unwrap());
    assert_eq!(state.forms()[0].0.rotunda.elongate, Elongate::Vault);
    assert_eq!(changed["forms"][0]["settings"]["rotunda"], "vault,dome");
    assert!((tall(&state) - stretched).abs() <= 1, "a vault as tall as the stretch: {} and {stretched}", tall(&state));
    let circle = |depth: i32, roof: &str| json!({ "settings": { "form": "circle", "radius": 16, "fill": true, "thick": 4, "depth": depth, "glass": "16", "rotunda": format!("stretch,{roof}") } });
    said(apply(&mut state, "add_form", &circle(3, "cone"), || 0.0).unwrap());
    assert_eq!(state.spec.rotunda.roof, Roof::Cone);
    let window = tall(&state);
    assert_eq!(window, 3, "a glazed circle 3 deep is a window");
    said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "depth": 10 } }), || 0.0).unwrap());
    assert!(tall(&state) > 10 + 10, "a greenhouse 10 deep under a cone as tall as the radius: {}", tall(&state));
    for bad in [json!({ "rotunda": "arched" }), json!({ "rotunda": "vault,dome,1" })] {
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": bad }), || 0.0).is_err(), "{bad} was accepted");
    }
}

/// A Canvas through the tools: refused a picture on a form that is not
/// one; added with its `canvas` setting and told back as `canvas_picture`,
/// blank until open_canvas_image gives it a picture file; its Transparency
/// changed by update_form, its bricks as they were; and a ring given one has
/// its Fill ticked, the reason told back as `canvas_set_because`.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn a_canvas_is_added_given_a_picture_and_told_back() {
    let mut state = State::new();
    let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let path = std::env::temp_dir().join(format!("brickloft-canvas-mcp-{}.png", std::process::id()));
    let image = brickloft_core::canvas::pixels::Image { w: 48, h: 48, rgb: (0..48 * 48).flat_map(|i| if i % 48 < 24 { [220, 180, 40] } else { [30, 90, 60] }).collect() };
    std::fs::write(&path, crate::image_file::encode_png(&image).unwrap()).unwrap();
    let file = path.display().to_string();
    apply(&mut state, "add_form", &json!({ "settings": { "form": "cube", "points": [[0.5, 0.5, 20.5]], "radius": 20 } }), || 0.0).unwrap();
    let refused = apply(&mut state, "open_canvas_image", &json!({ "path": file }), || 0.0).unwrap_err();
    assert!(refused.contains("Texture to Canvas"), "{refused}");
    let refused = apply(&mut state, "generate_canvas_picture", &json!({ "prompt": "a peacock" }), || 0.0).unwrap_err();
    assert!(refused.contains("Canvas"), "{refused}");
    let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "circle", "points": [[0.5, 0.5, 20.5]], "radius": 20, "depth": 3, "fill": true, "plane": 1, "canvas": [16, 0] } }), || 0.0).unwrap());
    let told = &added["forms"][0];
    assert_eq!((told["settings"]["canvas"].as_str(), told["canvas_picture"]["transparency"].as_i64(), told["canvas_picture"]["picture"].is_null()), (Some("16,0,0,pixels,rotated_rectangles_triangles,1"), Some(0), true), "{told}");
    let opened = apply(&mut state, "open_canvas_image", &json!({ "path": file }), || 0.0);
    let _ = std::fs::remove_file(&path);
    let opened = opened.unwrap();
    assert!(opened.contains("is the Canvas's picture"), "{opened}");
    let told: Value = serde_json::from_str(&opened[opened.find('{').unwrap()..]).unwrap();
    assert_eq!(told["forms"][0]["canvas_picture"]["picture"]["pixels"], json!([48, 48]), "{}", told["forms"][0]);
    let built = state.built.clone();
    let clear = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "canvas": [16, 10] } }), || 0.0).unwrap());
    assert_eq!(clear["forms"][0]["canvas_picture"]["transparency"].as_i64(), Some(10));
    let sorted = |b: &[brickloft_core::shapes::CellBrick]| { let mut v: Vec<_> = b.iter().map(|b| (b.min, b.ext, b.mask)).collect(); v.sort(); v };
    assert_eq!(sorted(&built.bricks), sorted(&state.built.bricks), "a change of Transparency moved a brick");
    assert!(std::sync::Arc::ptr_eq(&built, &state.built), "a change of Transparency built the Canvas again");
    let ring = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "circle", "points": [[0.5, 0.5, 20.5]], "radius": 20, "thick": 4, "depth": 3, "fill": false, "plane": 1, "canvas": [16, 0] } }), || 0.0).unwrap());
    let told = &ring["forms"][0];
    assert!(told["canvas_set_because"].as_str().is_some_and(|why| why.contains("Fill is ticked")) && told["settings"]["fill"].as_str() == Some("true"), "{told}");
}

/// MCP moves a river's point as dragging its dot does: `move_pull_point`
/// with `to` bends the river through it, the point now the touch the panel
/// changes; a pond's shore point goes out along its own way; and the river
/// stays joined to its pond when the pond is moved. Each is one step to
/// undo, and a move with neither `to` nor `pulled_by` is refused.
#[test]
fn move_pull_point_moves_a_rivers_point_and_a_ponds_shore() {
    use brickloft_core::spec::{is_pond, is_pond_point, river_point};
    let mut state = State::new();
    state.form = crate::state::Menu::Landscape;
    state.preset();
    state.refresh(|| 0.0);
    state.randomize_lawn(1, 0).unwrap();
    state.refresh(|| 0.0);
    let pulls = state.spec.pulls.clone();
    let i = (0..pulls.len()).filter(|i| river_point(pulls[*i].1) == Some(false)).nth(1).expect("a river of three points");
    let to = pulls[i].0 + DVec3::new(6.0, -4.0, 0.0);
    apply(&mut state, "move_pull_point", &json!({ "index": 0, "added_point": i, "to": to.to_array() }), || 0.0).unwrap();
    assert!(state.spec.pulls[i].0.truncate().distance(to.truncate()) <= 1.0 && state.spec.pulls[i].1 == pulls[i].1 && state.touched == Some(i), "the river's point is at {} with {:?}", state.spec.pulls[i].0, state.spec.pulls[i].1);
    assert!(state.undo() && state.spec.pulls == pulls, "not one step to undo");
    // a pond's shore point: out along its way, however far to the side it is sent
    let pond = (0..pulls.len()).find(|p| is_pond(pulls[*p].1)).expect("no pond");
    let k = pond + 1;
    assert!(is_pond_point(pulls[k].1));
    let (middle, point) = (pulls[pond].0, pulls[k].0);
    let way = (point - middle).truncate().normalize();
    let sent = point + (way * 10.0 + way.perp() * 7.0).extend(0.0);
    apply(&mut state, "move_pull_point", &json!({ "index": 0, "added_point": k, "to": sent.to_array() }), || 0.0).unwrap();
    let now = (state.spec.pulls[k].0 - middle).truncate();
    assert!(now.perp_dot(way).abs() <= 1.5 && now.length() > (point - middle).truncate().length() + 8.0, "the shore's point is at {now} from the middle, its way {way}");
    // the pond moved: the river's end in it goes with it
    state.undo();
    let head = (0..pulls.len()).find(|j| river_point(pulls[*j].1) == Some(true)).unwrap();
    apply(&mut state, "move_pull_point", &json!({ "index": 0, "added_point": pond, "to": (middle + DVec3::new(8.0, 0.0, 0.0)).to_array() }), || 0.0).unwrap();
    assert_eq!(state.spec.pulls[head].0 - pulls[head].0, DVec3::new(8.0, 0.0, 0.0), "the river's end stayed behind its pond");
    let refused = apply(&mut state, "move_pull_point", &json!({ "index": 0, "added_point": i }), || 0.0).unwrap_err();
    assert!(refused.contains("pulled_by") && refused.contains("to"), "{refused}");
}

/// One picture a face through the tools: get_workspace lists a box's six
/// faces with their sizes; open_canvas_image with `face` gives that face
/// its own picture, the form's untouched, and is refused, saying what to
/// set, with per_face off or for a face the form has not got now; the
/// face's picture is kept, and told as kept, while the box is too thin for
/// that face, and the face shows it again once it has room; and the save
/// keeps it.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn each_face_takes_its_own_picture_over_mcp() {
    let mut state = State::new();
    let said = |text: &str| serde_json::from_str::<Value>(&text[text.find('{').unwrap()..]).unwrap();
    let path = std::env::temp_dir().join(format!("brickloft-canvas-face-{}.png", std::process::id()));
    let image = brickloft_core::canvas::pixels::Image { w: 32, h: 32, rgb: (0..32 * 32).flat_map(|i| if i % 32 < 16 { [200, 40, 40] } else { [40, 40, 200] }).collect() };
    std::fs::write(&path, crate::image_file::encode_png(&image).unwrap()).unwrap();
    let file = path.display().to_string();
    apply(&mut state, "add_form", &json!({ "settings": { "form": "cube", "points": [[0.5, 0.5, 15.5]], "radius": 15, "canvas": [16, 0] } }), || 0.0).unwrap();
    let refused = apply(&mut state, "open_canvas_image", &json!({ "path": file, "face": "left" }), || 0.0).unwrap_err();
    assert!(refused.contains("per_face to 1"), "{refused}");
    let on = said(&apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "canvas": [16, 0, 1] } }), || 0.0).unwrap());
    let faces: Vec<&str> = on["forms"][0]["canvas_picture"]["faces"].as_array().unwrap().iter().map(|f| f["face"].as_str().unwrap()).collect();
    assert_eq!(faces, ["front", "back", "left", "right", "top", "bottom"], "{}", on["forms"][0]["canvas_picture"]);
    let opened = apply(&mut state, "open_canvas_image", &json!({ "path": file, "face": "left" }), || 0.0).unwrap();
    assert!(opened.contains("is the picture of the Canvas's left face"), "{opened}");
    let told = said(&opened);
    let left = told["forms"][0]["canvas_picture"]["faces"].as_array().unwrap().iter().find(|f| f["face"] == "left").unwrap().clone();
    assert_eq!((left["shows"].as_str(), left["picture"]["pixels"].clone()), (Some("its own"), json!([32, 32])), "{left}");
    assert!(state.spec.picture.source.is_none(), "the form's picture was set");
    // (made thin, the left face goes and its picture is kept; deep again, it is back)
    let thin = said(&apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "stretch": [1, 1, 0.3], "points": [[0.5, 0.5, 5.0]] } }), || 0.0).unwrap());
    assert_eq!(thin["forms"][0]["canvas_picture"]["kept_for_faces_gone"], json!(["left"]), "{}", thin["forms"][0]["canvas_picture"]);
    let refused = apply(&mut state, "open_canvas_image", &json!({ "path": file, "face": "left" }), || 0.0).unwrap_err();
    assert!(refused.contains("no left face") && refused.contains("top"), "{refused}");
    let deep = said(&apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "stretch": [1, 1, 1], "points": [[0.5, 0.5, 15.5]] } }), || 0.0).unwrap());
    let left = deep["forms"][0]["canvas_picture"]["faces"].as_array().unwrap().iter().find(|f| f["face"] == "left").unwrap().clone();
    assert_eq!(left["shows"].as_str(), Some("its own"), "{left}");
    let _ = std::fs::remove_file(&path);
    // (the save keeps the face's picture, its pixels read back as the editor reads a save)
    let mut read = brickloft_core::report::parse_spec(&brickloft_core::report::spec_text(&state.spec)).unwrap();
    crate::image_file::attach(&mut read);
    let kept = read.face_pictures.iter().find(|(f, _)| *f == brickloft_core::canvas::faces::Face::Left).expect("the left face's picture saved");
    assert_eq!(kept.1.drawable().map(|s| [s.image.w, s.image.h]), Some([32, 32]));
}
