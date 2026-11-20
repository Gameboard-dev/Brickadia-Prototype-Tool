//! The Pillar form's controls in the side panel.

use super::*;
use brickloft_core::pillar::{Pillar, PillarTable};

/// The Pillar's settings: each one's label, range and help (see `brickloft_core::pillar::settings`).
const T: &PillarTable = &Pillar::TABLE;

/// What the panel calls an order. (A `match` and not a list indexed by
/// the order's number, so that an order added to the core does not build
/// until it has a name.)
pub(super) fn order_title(order: brickloft_core::pillar::Order) -> &'static str {
    use brickloft_core::pillar::Order;
    match order {
        Order::Pier => "Pier",
        Order::Tuscan => "Tuscan",
        Order::Doric => "Doric",
        Order::Ionic => "Ionic",
        Order::Corinthian => "Corinthian",
        Order::Clustered => "Clustered pier",
        Order::Cushion => "Cushion (Romanesque)",
    }
}

/// The Pillar form's settings: its order, its height, the settings of
/// that order, and a colonnade's count and spacing (see
/// `brickloft_core::pillar`). A setting an order does not read is not
/// shown: a square clustered pier is not a thing, and a tick that did
/// nothing would say it was.
pub(super) fn pillar(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::pillar::{note, Order, ORDERS};
    let fallback = state.fallback_note().map(str::to_string);
    let s = &mut state.spec;
    s.pillar = s.pillar.clamped();
    let titled = order_title;
    let d = 2.0 * s.radius;
    helped(ui, T.order.help, |ui| {
        ComboBox::from_label(T.order.label).selected_text(titled(s.pillar.order)).show_ui(ui, |ui| {
            for n in in_order(&ORDERS.map(|(order, _)| titled(order)), 0) {
                // (one too wide for the pillar greyed, saying how wide it needs it: chosen, it would be built as another, see `brickloft_core::pillar::settle`)
                let order = ORDERS[n].0;
                let fits = brickloft_core::pillar::least(order) <= d;
                ui.add_enabled_ui(fits, |ui| ui.selectable_value(&mut s.pillar.order, order, titled(order))).inner.on_disabled_hover_text(format!("Needs {} across.", brickloft_core::pillar::least(order)));
            }
        })
        .response
    });
    let order = s.pillar.order;
    let mut natural = s.rise.is_none();
    helped(ui, help("pillar_natural"), |ui| ui.checkbox(&mut natural, "Its order's own height"));
    if natural {
        s.rise = None;
    } else {
        let mut height = s.rise.unwrap_or_else(|| (brickloft_core::pillar::natural_height(order, s.pillar.base) * 2.0 * s.radius).round());
        helped(ui, help("pillar_height"), |ui| ui.add(Slider::new(&mut height, 3.0..=largest.max(3.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text("Column height")));
        s.rise = Some(height);
    }
    if Pillar::squares(order) {
        tick(ui, &mut s.pillar.square, &T.square);
    }
    if matches!(order, Order::Doric | Order::Ionic | Order::Corinthian) {
        tick(ui, &mut s.pillar.fluted, &T.fluted);
    }
    if order == Order::Doric {
        tick(ui, &mut s.pillar.base, &T.base);
    }
    if order == Order::Corinthian {
        tick(ui, &mut s.pillar.composite, &T.composite);
    }
    if order == Order::Clustered {
        helped(ui, T.shafts.help, |ui| {
            ComboBox::from_label(T.shafts.label).selected_text(s.pillar.shafts.to_string()).show_ui(ui, |ui| {
                for shafts in [4, 8] {
                    ui.selectable_value(&mut s.pillar.shafts, shafts, shafts.to_string());
                }
            })
            .response
        });
        if s.pillar.shafts == 8 && s.radius < 12.0 {
            told(ui.label("Eight shafts need 24 across; it has four."), T.shafts.help);
        }
    }
    tick(ui, &mut s.pillar.pedestal, &T.pedestal);
    tick(ui, &mut s.pillar.entablature, &T.entablature);
    slider(ui, &mut s.pillar.count, &T.count);
    if s.pillar.count > 1 {
        decimal(ui, &mut s.pillar.spacing, &T.spacing);
    }
    if let Some(note) = note(&s.pillar, 2.0 * s.radius).or(fallback) {
        note_line(ui, note, help("pillar_thin"));
    }
}
