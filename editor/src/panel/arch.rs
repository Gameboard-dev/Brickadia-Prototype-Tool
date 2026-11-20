//! An arch's legs in the side panel.

use super::pillar::order_title;
use super::*;

/// The controls of a maze: its kind, its rings and how they are divided,
/// its walls' height, its way in, its floor, and which maze it is. What
/// its walls are made of is the Texture list, further up.
/// An arch's legs (see `brickloft_core::spec::Legs`): the tick, greyed
/// out with a line saying why on an arch that may not have them (the
/// user, 2026-11-18: an uneven arch has none), and under it the impost,
/// the plinth and the column. Their length is not a setting: they always
/// reach the floor the view draws, which the editor keeps them at (see
/// `State::full_spec`). A hedge takes no plinth, impost or column, and a
/// filled arch of brick, a wall, stands on piers; a window, a filled arch
/// of glass, stands on columns as an open arch does (the user,
/// 2026-11-20). Where columns are not offered, a line says why in the
/// Column list's place (`no_columns`): the list went without a word on a
/// filled arch, and the user thought it lost.
pub(super) fn arch_legs(ui: &mut Ui, s: &mut brickloft_core::spec::Spec, refused: Option<&'static str>, no_columns: Option<&'static str>, fallback: Option<&str>) {
    use brickloft_core::pillar::{Order, ORDERS};
    use brickloft_core::spec::{Legs, MOST_PLINTH};
    let mut on = s.legs.is_some();
    let changed = helped(ui, help("arch_legs"), |ui| ui.add_enabled(refused.is_none(), egui::Checkbox::new(&mut on, "Pillars to the ground"))).changed();
    if let Some(why) = refused {
        told(ui.label(why), help("arch_legs"));
        return;
    }
    if changed {
        s.legs = on.then(Legs::default);
    }
    let hedge = s.hedge;
    // (a tube's legs are tubes: no plinth, impost or column, said in their place; see `brickloft_core::spec::tube_parts`)
    let tube = brickloft_core::spec::tube_parts(s);
    let Some(legs) = &mut s.legs else { return };
    // Dragging a foot's dot moves that foot alone, so the arch tilts and its
    // legs are refused; the user lost time this way (2026-11-18), so say
    // under the tick how to lift the whole arch.
    ui.label(egui::RichText::new("Move up by selecting the arch itself, not the control points, to reveal pillars").small().weak());
    if hedge {
        if let Some(why) = no_columns {
            told(ui.label(why), help("arch_column"));
        }
        return;
    }
    if let Some(why) = tube {
        told(ui.label(why), help("arch_legs"));
        if let Some(note) = fallback {
            told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("arch_legs"));
        }
        return;
    }
    helped(ui, help("arch_impost"), |ui| ui.checkbox(&mut legs.impost, "Impost (a ledge where it springs)"));
    let mut plinth = legs.plinth > 0;
    if helped(ui, help("arch_plinth"), |ui| ui.checkbox(&mut plinth, "Plinth")).changed() {
        legs.plinth = if plinth { 4 } else { 0 };
    }
    if legs.plinth > 0 {
        // (from 2: a plinth needs two cells of height to show, architecture.md §2.5)
        helped(ui, help("arch_plinth_height"), |ui| ui.add(Slider::new(&mut legs.plinth, 2..=MOST_PLINTH).logarithmic(true).text("Plinth height")));
    }
    if let Some(why) = no_columns {
        told(ui.label(why), help("arch_column"));
        if let Some(note) = fallback {
            told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("arch_column"));
        }
        return;
    }
    let titled = |order: Option<Order>| order.map_or("None (a plain pier)", order_title);
    let names: Vec<&str> = std::iter::once(None).chain(ORDERS.iter().map(|o| Some(o.0))).map(titled).collect();
    let choices: Vec<Option<Order>> = std::iter::once(None).chain(ORDERS.iter().map(|o| Some(o.0))).collect();
    let d = s.thick.min(s.depth as f64);
    helped(ui, help("arch_column"), |ui| {
        ComboBox::from_label("Column").selected_text(titled(legs.column)).show_ui(ui, |ui| {
            for n in in_order(&names, 1) {
                // (one the arch is too thin for greyed, saying how thick it needs it: chosen, it would be built as another, see `brickloft_core::spec::settle_orders`)
                let needs = choices[n].map_or(0.0, |o| brickloft_core::pillar::least(o).max(brickloft_core::spec::LEAST_COLUMN));
                ui.add_enabled_ui(needs <= d, |ui| ui.selectable_value(&mut legs.column, choices[n], names[n])).inner.on_disabled_hover_text(format!("Needs the arch {needs} thick and deep."));
            }
        })
        .response
    });
    if let Some(note) = fallback {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("arch_column"));
    }
}
