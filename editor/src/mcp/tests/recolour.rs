//! Tests over MCP of the changes that leave every brick where it is (see
//! `state/tests/recolour.rs`): `update_form` builds nothing for them,
//! and one Ctrl + Z after takes them back building nothing.

use super::*;
use crate::state::tests::recolour::{stained_window, Fitted};
use brickloft_core::spec::Spec;

/// The value MCP is given `key` in, as the settings of `spec` write it.
fn setting(spec: &Spec, key: &str) -> String {
    brickloft_core::report::spec_text(spec).lines().find_map(|line| line.strip_prefix(&format!("{key} = ")).map(str::to_string)).unwrap_or_else(|| panic!("no {key}"))
}

/// The first form changed by `update_form` to `to`'s `key`: no brick is
/// fitted or moved, no build begins, and what is seen and written to the
/// game's file is otherwise as `shows` and `writes` say. Then one Ctrl +
/// Z, and the frame after it, which put it all back, building nothing.
fn changes_no_brick(state: &mut State, key: &str, to: impl FnOnce(&Spec) -> Spec, shows: bool, writes: bool) {
    state.record();
    let fitted = Fitted::of(state);
    let value = setting(&to(&state.forms()[0].0), key);
    apply(state, "update_form", &json!({ "index": 0, "settings": { key: value } }), || 0.0).unwrap();
    assert!(state.jobs().is_empty() && fitted.kept_by(state), "{key} {value}: built again");
    fitted.told(state, shows, writes, &format!("{key} {value}"));
    assert!(state.undo(), "{key}: no step to take back");
    state.build_ms = 1000.0;
    state.refresh_behind(|| 0.0);
    assert!(!state.fitting() && state.jobs().is_empty() && fitted.kept_by(state), "{key} {value}, taken back: built again");
    fitted.told(state, false, false, &format!("{key} {value}, taken back"));
}

#[test]
fn a_stained_windows_period_and_colours_recolour_its_bricks_over_mcp() {
    use brickloft_core::glass::{Glass, Pattern, Period};
    let mut state = State::new();
    // (the form the editor starts with built, as the window's first frame builds it: owed its bricks, it was built at the first change)
    state.refresh(|| 0.0);
    let window = stained_window(Pattern::Random);
    let settings: serde_json::Map<String, Value> = brickloft_core::report::spec_text(&window).lines().filter_map(|line| line.split_once(" = ")).map(|(k, v)| (k.to_string(), Value::String(v.to_string()))).collect();
    apply(&mut state, "add_form", &json!({ "settings": settings }), || 0.0).unwrap();
    assert!(state.built.tints.is_some(), "its hues were not kept");
    let glass = |spec: &Spec, period: Period, colours: i32| Spec { glass: Some(Glass { period, colours, ..spec.glass.unwrap() }), ..spec.clone() };
    changes_no_brick(&mut state, "glass", |s| glass(s, Period::Fourteenth, 6), true, true);
    changes_no_brick(&mut state, "glass", |s| glass(s, Period::Mixed, 3), true, true);
    changes_no_brick(&mut state, "glass", |s| Spec { glass: Some(Glass { transparency: 9, ..s.glass.unwrap() }), ..s.clone() }, true, true);
}

#[test]
fn a_landscapes_climate_frozen_pond_and_passable_build_nothing_over_mcp() {
    use brickloft_core::grass::{land::Climate, Grass};
    let mut state = State::new();
    // (the form the editor starts with built, as the window's first frame builds it: owed its bricks, it was built at the first change)
    state.refresh(|| 0.0);
    apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape" } }), || 0.0).unwrap();
    // (a hollow dug, which water stands in, and tufts on the ground, which are walked through or not)
    state.spec.pulls.push((brickloft_core::DVec3::new(4.5, 0.5, 0.5), brickloft_core::DVec3::new(10.0, 0.0, -8.0)));
    state.spec.grass.coverage = 100;
    state.refresh(|| 0.0);
    assert!(state.waters()[0].is_some(), "no pond");
    let grass = |spec: &Spec, change: fn(&mut Grass)| {
        let mut spec = spec.clone();
        change(&mut spec.grass);
        spec
    };
    changes_no_brick(&mut state, "grass", |s| grass(s, |g| g.climate = Climate::Desert), true, true);
    changes_no_brick(&mut state, "grass", |s| grass(s, |g| g.frozen = true), true, true);
    changes_no_brick(&mut state, "grass", |s| grass(s, |g| g.passable = !g.passable), false, true);
}

#[test]
fn a_plants_leaves_walked_through_build_nothing_over_mcp() {
    let mut state = State::new();
    // (the form the editor starts with built, as the window's first frame builds it: owed its bricks, it was built at the first change)
    state.refresh(|| 0.0);
    apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": "banana" } }), || 0.0).unwrap();
    changes_no_brick(&mut state, "tube", |s| Spec { tube: true, ..s.clone() }, false, true);
}
