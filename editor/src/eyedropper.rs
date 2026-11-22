//! The eyedropper beside every colour wheel (the user, 2026-11-22): click
//! its icon, then a brick in the view, and the colour becomes that
//! brick's. Escape, or the icon again, lets go without changing it.
//!
//! What asks for a colour and what gives one meet only here, so that each
//! side can be something else later: a colour asks with [`button`] under an
//! id of its own and takes the colour picked with [`take`]; whatever is
//! clicked hands its colour over with [`give`]. Today the asker is
//! `panel::colour_button` and the giver the view (`lib.rs`, a brick's colour
//! by `State::colour_at`); the Pattern Canvas, when it comes, asks for a 2D
//! shape's colour with the same two calls, and may give one from its own
//! shapes with the third.
//!
//! Kept in egui's memory under one id, which the panel and the frame loop
//! both reach through the context, and not in `State`: the asker is a
//! widget, which has a context and no `State` of its own.

use crate::paint::Rgba;
use three_d::egui;

/// What the eyedropper is doing: waiting for a click for the colour asking
/// under its id, or holding the colour picked until that colour takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Dropper {
    Waiting(egui::Id),
    Picked(egui::Id, Rgba),
}

fn key() -> egui::Id {
    egui::Id::new("eyedropper")
}

fn now(ctx: &egui::Context) -> Option<Dropper> {
    ctx.data(|data| data.get_temp(key()))
}

/// Whether a colour is waiting for a click to give it one.
pub fn waiting(ctx: &egui::Context) -> bool {
    matches!(now(ctx), Some(Dropper::Waiting(_)))
}

/// Wait for a click to give the colour asking under `id` one: what the
/// icon does, for whatever asks without one.
pub fn ask(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|data| data.insert_temp(key(), Dropper::Waiting(id)));
}

/// Let go of the eyedropper, changing nothing: Escape.
pub fn cancel(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<Dropper>(key()));
}

/// Give `colour` to the colour waiting for one. Whether one was.
pub fn give(ctx: &egui::Context, colour: Rgba) -> bool {
    let Some(Dropper::Waiting(id)) = now(ctx) else { return false };
    ctx.data_mut(|data| data.insert_temp(key(), Dropper::Picked(id, colour)));
    true
}

/// The colour picked for the colour asking under `id`, once, if one has been.
pub fn take(ctx: &egui::Context, id: egui::Id) -> Option<Rgba> {
    let Some(Dropper::Picked(asked, colour)) = now(ctx) else { return None };
    (asked == id).then(|| {
        cancel(ctx);
        colour
    })
}

/// The eyedropper's icon for the colour asking under `id`: clicked, it waits
/// for a click to give that colour one, or stops waiting. Shown pressed while
/// it waits. Drawn and not a letter of a font: a pipette, a slanted stem
/// with a bulb at its top.
pub fn button(ui: &mut egui::Ui, id: egui::Id, help: &str) -> egui::Response {
    let on = now(ui.ctx()) == Some(Dropper::Waiting(id));
    let size = egui::vec2(18.0, 18.0);
    let response = ui.add(egui::Button::new("").min_size(size).selected(on));
    let rect = response.rect.shrink(4.0);
    let stroke = egui::Stroke::new(1.8_f32, ui.visuals().widgets.style(&response).fg_stroke.color);
    let painter = ui.painter();
    painter.line_segment([rect.left_bottom(), rect.center() + egui::vec2(2.0, -2.0)], stroke);
    painter.circle_filled(rect.right_top() + egui::vec2(-2.5, 2.5), 3.0, stroke.color);
    if response.clicked() {
        if on {
            cancel(ui.ctx());
        } else {
            ask(ui.ctx(), id);
        }
    }
    response.on_hover_text(help)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colour asking takes the colour given, once, and no other colour
    /// does; given nothing, or let go of, it keeps its own.
    #[test]
    fn a_colour_given_goes_to_the_colour_that_asked_once() {
        let ctx = egui::Context::default();
        let (mine, other) = (egui::Id::new("mine"), egui::Id::new("other"));
        assert!(!give(&ctx, [1, 2, 3, 255]), "given with nothing waiting");
        ask(&ctx, mine);
        assert!(waiting(&ctx));
        assert_eq!(take(&ctx, mine), None, "taken before it was given");
        assert!(give(&ctx, [10, 20, 30, 255]));
        assert!(!waiting(&ctx));
        assert_eq!(take(&ctx, other), None);
        assert_eq!(take(&ctx, mine), Some([10, 20, 30, 255]));
        assert_eq!(take(&ctx, mine), None, "taken twice");
        ask(&ctx, mine);
        cancel(&ctx);
        assert!(!waiting(&ctx) && !give(&ctx, [1, 1, 1, 255]));
    }

    /// The icon clicked waits for a click in the view; clicked again, it
    /// lets go. (The windowless way of running egui, as the panel's tests do.)
    #[test]
    #[allow(deprecated)]
    fn the_icon_clicked_waits_and_clicked_again_lets_go() {
        let ctx = egui::Context::default();
        let id = egui::Id::new("a colour");
        let mut at = None;
        let mut seen = Vec::new();
        for frame in 0..6 {
            let mut input = egui::RawInput::default();
            if let Some(rect) = at {
                let pos = egui::Rect::center(&rect);
                input.events.push(egui::Event::PointerMoved(pos));
                if (1..=4).contains(&frame) {
                    input.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: frame % 2 == 1, modifiers: Default::default() });
                }
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| at = Some(button(ui, id, "help").rect));
            });
            seen.push(waiting(&ctx));
        }
        assert_eq!(seen, [false, false, true, true, false, false]);
    }
}
