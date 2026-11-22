//! A sphere's Elongate and a round greenhouse's Roof in the side panel
//! (see `brickloft_core::rotunda`).

use super::*;
use brickloft_core::rotunda::{Elongate, Plan, Roof, Rotunda, RotundaTable, ELONGATES, ROOFS};

/// The table's labels and help (see `brickloft_core::rotunda::settings`).
const T: &RotundaTable = &Rotunda::TABLE;

/// What the panel calls a way of drawing a sphere out.
fn elongate_title(way: Elongate) -> &'static str {
    match way {
        Elongate::Stretch => "Stretch",
        Elongate::Vault => "Vault",
    }
}

/// What the panel calls a roof.
fn roof_title(roof: Roof) -> &'static str {
    match roof {
        Roof::Dome => "Dome",
        Roof::Cone => "Cone",
        Roof::Flat => "Flat",
    }
}

/// A sphere's Elongate list, under its stretch. Vault changes nothing on a
/// sphere no longer one way than round, so a line says so there, and what
/// it builds where it does.
pub(super) fn elongate(ui: &mut Ui, s: &mut brickloft_core::spec::Spec) {
    helped(ui, T.elongate.help, |ui| {
        ComboBox::from_label(T.elongate.label).selected_text(elongate_title(s.rotunda.elongate)).show_ui(ui, |ui| {
            for n in in_order(&ELONGATES.map(|(way, _)| elongate_title(way)), 0) {
                ui.selectable_value(&mut s.rotunda.elongate, ELONGATES[n].0, elongate_title(ELONGATES[n].0));
            }
        })
        .response
    });
    if s.rotunda.elongate == Elongate::Vault {
        let straight = Plan::of(s.radius, s.stretch, Elongate::Vault).straight;
        let said = match (straight.z > 0.0, straight.x.max(straight.y) > 0.0) {
            (false, false) => "Round or squashed, a vault is the same as a stretch: stretch it longer than round to vault it.",
            (true, false) => "Taller than wide: upright walls under a dome.",
            (false, true) => "Longer one way: a vault with domed ends.",
            (true, true) => "Taller and longer: upright walls under a vault with domed ends.",
        };
        told(ui.label(said), T.elongate.help);
    }
}

/// A round greenhouse's Roof list, for a filled glazed circle lying flat
/// and deep enough to be one (`as_built`, the spec with its form). A shallower one is a
/// round window and has no roof; its Depth's help says how deep makes it
/// a greenhouse.
pub(super) fn roof(ui: &mut Ui, s: &mut brickloft_core::spec::Spec, as_built: &brickloft_core::spec::Spec) {
    if !brickloft_core::rotunda::round_house(as_built) {
        return;
    }
    helped(ui, T.roof.help, |ui| {
        ComboBox::from_label(T.roof.label).selected_text(roof_title(s.rotunda.roof)).show_ui(ui, |ui| {
            for n in in_order(&ROOFS.map(|(roof, _)| roof_title(roof)), 0) {
                ui.selectable_value(&mut s.rotunda.roof, ROOFS[n].0, roof_title(ROOFS[n].0));
            }
        })
        .response
    });
}
