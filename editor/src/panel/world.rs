//! Save as World: its button beside Copy to Clipboard, the box for the
//! world's name under them, and the question asked when that name is
//! taken (see `crate::world`). Desktop only: a web page writes no files.
//!
//! The name typed, the Z offset and a taken name awaiting an answer are
//! kept in egui's memory, as the Save report prompt's choice is: the panel
//! is all that reads them, and MCP's `save_world` is given its own name
//! and offset.

use super::{help, helped, told, Asked};
use crate::state::State;
use three_d::egui::{self, Ui};

fn name_id() -> egui::Id {
    egui::Id::new("world name")
}

fn taken_id() -> egui::Id {
    egui::Id::new("world name taken")
}

/// The Z offset, in microbricks, whole or ending in a half.
fn offset_id() -> egui::Id {
    egui::Id::new("world z offset")
}

/// The Z offset in game units, two to a microbrick, as `world::save`
/// takes it: above the ground, where every world is first set.
fn raise(ctx: &egui::Context) -> i32 {
    (ctx.data(|data| data.get_temp::<f64>(offset_id())).unwrap_or(0.0) * 2.0).round() as i32
}

/// Whether the name box is to take the keys, after "Choose another name".
fn focus_id() -> egui::Id {
    egui::Id::new("world name focus")
}

/// Where worlds go, looked for once and again when the button is pressed,
/// and not on every frame: a look at the disk.
fn folder_id() -> egui::Id {
    egui::Id::new("worlds folder")
}

/// The name to save under: what is typed, or else the usual one.
fn chosen(typed: &str, state: &State) -> String {
    match typed.trim() {
        "" => crate::world::usual_name(&state.save_name, state.form.name()),
        name => name.to_string(),
    }
}

/// The Save as World button, in the row of Copy to Clipboard. Pressed, it
/// saves at once if the name is free (`Asked::world`), and otherwise asks
/// first (see [`taken`]).
pub(super) fn button(ui: &mut Ui, state: &mut State, asked: &mut Asked, can: bool) {
    if !helped(ui, help("save_as_world"), |ui| ui.add_enabled(can, egui::Button::new("Save as World"))).clicked() {
        return;
    }
    let typed: String = ui.ctx().data(|data| data.get_temp(name_id())).unwrap_or_default();
    let name = chosen(&typed, state);
    // (where it would go is looked at when pressed, and not on every frame: a check of the disk)
    let found = crate::world::folder();
    ui.ctx().data_mut(|data| data.insert_temp(folder_id(), found.clone()));
    match found {
        Err(e) => state.alert = Some(("Not saved as a world", e)),
        Ok(folder) => {
            let path = crate::world::path_in(&folder.path, &name);
            if path.exists() {
                ui.ctx().data_mut(|data| data.insert_temp(taken_id(), (name, path.display().to_string())));
            } else {
                asked.world = Some((name, false, raise(ui.ctx())));
            }
        }
    }
}

/// The box for the world's name, under the buttons, with the file it
/// makes: the name as Windows takes it (see `world::file_stem`), so that
/// the name shown is the file written. And a note if worlds cannot go to
/// the game's own folder, saying why and where they go instead. Under
/// them, the Z offset (see [`offset_row`]).
pub(super) fn name_box(ui: &mut Ui, state: &State) {
    let ctx = ui.ctx().clone();
    let mut typed: String = ctx.data(|data| data.get_temp(name_id())).unwrap_or_default();
    let usual = crate::world::usual_name(&state.save_name, state.form.name());
    ui.horizontal(|ui| {
        told(ui.label("World name"), help("world_name"));
        let edit = told(ui.add(egui::TextEdit::singleline(&mut typed).hint_text(usual.as_str()).desired_width(150.0)), help("world_name"));
        if ctx.data_mut(|data| data.remove_temp::<bool>(focus_id())).is_some() {
            edit.request_focus();
        }
    });
    ui.label(egui::RichText::new(format!("Saved as {}.brdb", crate::world::file_stem(&chosen(&typed, state)))).weak());
    ctx.data_mut(|data| data.insert_temp(name_id(), typed));
    offset_row(ui);
    let found = ctx.data(|data| data.get_temp::<Result<crate::world::Folder, String>>(folder_id())).unwrap_or_else(|| {
        let found = crate::world::folder();
        ctx.data_mut(|data| data.insert_temp(folder_id(), found.clone()));
        found
    });
    match found {
        Ok(crate::world::Folder { path, fallback: Some(why) }) => {
            super::note_line(ui, format!("{why}: worlds are saved in {} instead", path.display()), help("world_name"));
        }
        Err(why) => {
            super::note_line(ui, why, help("world_name"));
        }
        Ok(_) => {}
    }
}

/// The Z offset, under the world's name (the row beside it has no room):
/// how many microbricks the world is raised above the game's ground, or
/// sunk into it if less than 0, typed or dragged, whole or ending in a
/// half (a game unit, the finest step a world places a brick by). At 0,
/// its usual, the lowest brick rests on the ground: every world is lifted
/// there first (`world::on_ground`), and the offset is added to that.
fn offset_row(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut offset: f64 = ctx.data(|data| data.get_temp(offset_id())).unwrap_or(0.0);
    ui.horizontal(|ui| {
        told(ui.label("Z offset"), help("world_z_offset"));
        let most = brickloft_core::spec::MAX_SPAN;
        told(ui.add(egui::DragValue::new(&mut offset).range(-most..=most).speed(0.5).max_decimals(1).suffix(" microbricks")), help("world_z_offset"));
    });
    // (to the nearest half: a number typed may be any)
    let offset = (offset * 2.0).round() / 2.0;
    ctx.data_mut(|data| data.insert_temp(offset_id(), offset));
}

/// The question when a world of the name is there already: Replace it, or
/// choose another name, which puts the keys in the name box. Escape
/// chooses another name; Enter does nothing, so that a world is never
/// replaced by a key pressed for something else.
pub(super) fn taken(ui: &mut Ui, asked: &mut Asked) {
    let id = taken_id();
    let Some((name, path)) = ui.ctx().data(|data| data.get_temp::<(String, String)>(id)) else { return };
    let mut done = false;
    egui::Window::new("World name taken").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
        ui.set_max_width(420.0);
        ui.label(format!("A world is already saved as {path}. Replace it, or choose another name?"));
        ui.horizontal(|ui| {
            if ui.button("Replace").clicked() {
                (asked.world, done) = (Some((name.clone(), true, raise(ui.ctx()))), true);
            }
            if ui.button("Choose another name").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                done = true;
                ui.ctx().data_mut(|data| data.insert_temp(focus_id(), true));
            }
        });
    });
    if done {
        ui.ctx().data_mut(|data| data.remove::<(String, String)>(id));
    }
}
