//! The side panel: every setting of the form that is not a handle in the view.

use crate::paint::{Mode, MODES};
use crate::state::{Cut, Lock, Menu, State, Texture, ARCHES, SPLINES};
use three_d::egui::{self, Color32, ComboBox, Slider, Ui};


/// What a control is for, by the name it has in `help.json`.
///
/// The explanations are kept in that file, apart from the code that lays
/// the panel out, so that they can be read through and reworded in one
/// place by someone who does not read Rust. The file is built into the
/// program (the program stays one file to hand to someone) and read once,
/// the first time an explanation is wanted. JSON, since the crate that
/// reads it is one the program's prefab writer already brings in; YAML
/// would be one more dependency for the same list of names and sentences.
/// https://docs.rs/serde_json
pub(crate) fn help(name: &str) -> &'static str {
    use std::collections::BTreeMap;
    use std::sync::OnceLock;
    static TEXTS: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    // (a file that cannot be read is a mistake in the file, which the test
    // below catches before the program is ever built for anyone)
    let texts = TEXTS.get_or_init(|| serde_json::from_str(include_str!("help.json")).unwrap_or_default());
    texts.get(name).map_or("No explanation has been written for this control.", String::as_str)
}

/// What an explanation written for every kind of plant says of one kind.
///
/// Such an explanation is a line for each kind, or for several named
/// together: the kinds' names as `brickloft_core::tree::KINDS` has them,
/// a colon, and the sentence. A setting means something different for
/// each plant (a pine's count is its tiers, a palm's its fronds), and the
/// whole list was shown whatever the plant: twenty kinds to read through
/// for the one in hand. An explanation with no line for the kind is given
/// whole, so that a kind added later is not left with nothing.
fn for_kind(text: &'static str, kind: brickloft_core::tree::Kind) -> &'static str {
    for_name(text, brickloft_core::tree::KINDS[kind as usize].1)
}

/// The same for anything whose kinds have names: what an explanation
/// written a line to a kind says of the kind called `name` (a piece of
/// furniture's, as `brickloft_core::furniture::KINDS` has it).
fn for_name(text: &'static str, name: &str) -> &'static str {
    text.lines().find_map(|line| line.split_once(": ").filter(|(kinds, _)| kinds.split(", ").any(|k| k == name)).map(|(_, said)| said)).unwrap_or(text)
}

/// Where the tooltip switch (`State::tooltips`) is kept for the helpers
/// below while the panel is drawn: in egui's memory for the frame, set at
/// the top of [`show`]. The helpers are called from a hundred places with
/// the `Ui` alone, and passing the state to every one of them would be a
/// second argument at each call for one bool that every call reads alike.
/// https://docs.rs/egui/latest/egui/util/id_type_map/struct.IdTypeMap.html
fn tooltips_id() -> egui::Id {
    egui::Id::new("brickloft tooltips on")
}

/// Whether tooltips are switched on (they are, unless the panel was told otherwise).
fn tooltips_on(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(tooltips_id())).unwrap_or(true)
}

/// `response`, explaining itself with `text` when the pointer rests on it,
/// if tooltips are on. For a control alone on its line, or one of several
/// on a line that each say something different.
/// https://docs.rs/egui/latest/egui/struct.Response.html#method.on_hover_text
pub(crate) fn told(response: egui::Response, text: &str) -> egui::Response {
    if tooltips_on(&response.ctx) { response.on_hover_text(text) } else { response }
}

/// The small "?" set after a setting, to show that it has an explanation
/// (with tooltips switched off, nothing). Hovering over a control alone
/// gave no sign that there was anything to read, so each has the mark.
fn mark(ui: &mut Ui) -> Option<egui::Response> {
    tooltips_on(ui.ctx()).then(|| ui.add(egui::Label::new(egui::RichText::new("?").weak()).sense(egui::Sense::hover())))
}

/// A "?" that explains a whole line of controls, each of which says
/// something of its own when the pointer rests on it (see [`told`]).
pub(crate) fn hint(ui: &mut Ui, text: &str) {
    if let Some(mark) = mark(ui) {
        mark.on_hover_text(text);
    }
}

/// A line of the panel that explains itself: whatever `add` lays out (a
/// control with its label, or a label and a control and a button), then
/// a "?", and the explanation when the pointer rests anywhere on the line.
///
/// Anywhere on the line, and not on the control alone, because the label
/// is where a player looks first. egui's widgets do not agree on whether
/// their label is part of them: a ComboBox's label is in its response, a
/// tick box's text is part of the box, and a Slider's `.text` is a label
/// laid after the slider and left out of what `add` returns (egui 0.34,
/// `Slider::add_contents`), so a slider explained on its response alone
/// said nothing over its name. A hover-only area over the line's rectangle,
/// made after the controls, covers all of them: egui counts a widget that
/// senses hover alone as hovered when it lies over the clickable widget
/// under the pointer (egui's `interaction::interact`), and it takes no
/// clicks or drags from them.
/// https://docs.rs/egui/latest/egui/struct.Ui.html#method.interact
pub(crate) fn helped<R>(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let line = ui.horizontal(|ui| {
        let inner = add(ui);
        mark(ui);
        inner
    });
    explain_line(ui, &line.response, text);
    line.inner
}

/// The hover-only area over a line that says what the line is for (see
/// [`helped`]). Returned for the test that the label is covered.
fn explain_line(ui: &mut Ui, line: &egui::Response, text: &str) -> Option<egui::Response> {
    tooltips_on(ui.ctx()).then(|| ui.interact(line.rect, line.id.with("explained"), egui::Sense::hover()).on_hover_text(text))
}

/// A seed to type, the word Seed, an Another button that takes the next
/// one, and what the seed is for. Returns whether Another was pressed,
/// for a caller whose colours go with the seed. (Written out six times
/// before, once for each thing that has a seed.)
fn seed_row(ui: &mut Ui, seed: &mut u64, text: &str) -> bool {
    helped(ui, text, |ui| {
        ui.add(egui::DragValue::new(seed).speed(1.0));
        ui.label("Seed");
        let another = ui.button("Another").clicked();
        if another {
            *seed = seed.wrapping_add(1);
        }
        another
    })
}

/// The order a drop-down shows its entries in, as positions in `names`:
/// alphabetical, with an entry called Random and then one called None
/// first (docs/plan/README.md, "Interface"). The first `kept` entries go
/// before even those, in their own order: an entry that is Random by
/// another name ("The seed picks", "As its size has it"). Case is not
/// counted, so the Texture list's "none" is pinned as None is; an accent
/// sorts after z, which no list yet puts beside a plain letter.
///
/// The order shown and no more: each entry still sets the value it always
/// set, so the numbers in a save, the core's lists and what MCP reads are
/// all as they were. A list whose order means something (sizes from small
/// to large, every 1 to 8 rings) does not come here.
pub(crate) fn in_order(names: &[&str], kept: usize) -> Vec<usize> {
    let kept = kept.min(names.len());
    let pinned = |name: &str| match name.to_lowercase().as_str() {
        "random" => 0,
        "none" => 1,
        _ => 2,
    };
    let mut order: Vec<usize> = (kept..names.len()).collect();
    // (stable, so two names alike but for case keep the order they came in)
    order.sort_by_cached_key(|&n| (pinned(names[n]), names[n].to_lowercase()));
    (0..kept).chain(order).collect()
}

/// The Colours list of a kind's named sets, with "Your own" shown for
/// colours that are none of them. Puts the set chosen in `paint`, and
/// returns which it was, if one was. (A plant's and a piece of furniture's.)
fn named_sets(ui: &mut Ui, paint: &mut crate::paint::Paint, sets: &[Vec<crate::paint::Rgba>], names: &[&str], text: &str) -> Option<usize> {
    let now = sets.iter().position(|set| paint.mode == Mode::Pattern && paint.colours == *set);
    let mut choice = now;
    helped(ui, text, |ui| {
        ComboBox::from_label("Colours").selected_text(now.map_or("Your own", |n| names[n])).show_ui(ui, |ui| {
            for n in in_order(names, 0) {
                ui.selectable_value(&mut choice, Some(n), names[n]);
            }
        })
        .response
    });
    let n = choice.filter(|_| choice != now)?;
    (paint.mode, paint.colours) = (Mode::Pattern, sets[n].to_vec());
    Some(n)
}

/// The names of the three axes, as the panel's lists and buttons have them.
const AXES: [&str; 3] = ["X", "Y", "Z"];

/// Saved forms: a folder to choose, its forms to open, and a name to save under.
fn saved_forms(ui: &mut Ui, state: &mut State) {
    told(ui.label("Saved forms"), help("saved_forms"));
    let before = state.folder.clone();
    helped(ui, help("saved_folder"), |ui| {
        // (in alphabetical order already: see `store::folders`)
        ComboBox::from_label("Folder").selected_text(state.folder.as_str()).show_ui(ui, |ui| {
            for folder in state.folders.clone() {
                ui.selectable_value(&mut state.folder, folder.clone(), folder);
            }
        })
            .response
    });
    // a page keeps its saves in the browser, where there is no folder to show
    #[cfg(not(target_arch = "wasm32"))]
    if helped(ui, help("go_to_folder"), |ui| ui.button("Go to folder")).clicked() {
        state.store_note = crate::store::show_folder(&state.folder).unwrap_or_else(|e| format!("Not opened: {e}"));
    }
    if state.folder != before {
        state.list_saved();
    }

    // The folder's forms. Each can be opened in place of the form being
    // edited, added to the workspace beside it, or dragged onto the view,
    // which adds it too.
    let mut open: Option<(String, bool)> = None;
    let mut delete: Option<String> = None;
    if state.forms.is_empty() {
        ui.label("Nothing saved here yet.");
    }
    for name in &state.forms {
        ui.horizontal(|ui| {
            let id = egui::Id::new(("arcs saved form", &state.folder, name));
            ui.dnd_drag_source(id, Dragged { folder: state.folder.clone(), name: name.clone() }, |ui| {
                told(ui.label(format!(":: {name}")), help("saved_drag"));
            });
            if told(ui.small_button("Open"), help("saved_open")).clicked() {
                open = Some((name.clone(), false));
            }
            if told(ui.small_button("Add"), help("saved_add")).clicked() {
                open = Some((name.clone(), true));
            }
            if told(ui.small_button("Delete"), help("saved_delete")).clicked() {
                delete = Some(name.clone());
            }
        });
    }
    if let Some(name) = delete {
        state.deleting = Some((state.folder.clone(), name));
    }
    if let Some((name, add)) = open {
        let folder = state.folder.clone();
        open_saved(state, &folder, &name, add);
    }

    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut state.save_name).hint_text("name").desired_width(110.0));
        if helped(ui, help("saved_save"), |ui| ui.button("Save")).clicked() {
            // (every brick, those of plants still waiting to be built among them)
            state.build_owed_now();
            state.store_note = crate::store::save(&state.folder, &state.save_name, &state.painted_whole(), &state.forms()).unwrap_or_else(|e| format!("Not saved: {e}"));
            state.list_saved();
        }
    });
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut state.new_folder).hint_text("new folder").desired_width(110.0));
        if ui.button("Add folder").clicked() {
            match crate::store::add_folder(&state.new_folder) {
                Ok(folder) => {
                    state.folder = folder;
                    state.new_folder.clear();
                    state.store_note.clear();
                }
                Err(e) => state.store_note = format!("No folder added: {e}"),
            }
            state.list_saved();
        }
    });
    if !state.store_note.is_empty() {
        ui.label(state.store_note.as_str());
    }
}

/// What the player asked for with a button this frame.
#[derive(Default)]
pub struct Asked {
    pub report: bool,
    /// turn the grid of an arch standing at an angle to it, to line the arch up
    pub line_up: bool,
    /// delete every saved report
    pub clear_reports: bool,
    /// save a picture of the window
    pub screenshot: bool,
    /// start recording the window as a GIF, or stop
    pub gif: bool,
    /// put the workspace on the clipboard as a .brz file
    pub copy: bool,
    /// search for the best fit near the current settings
    pub best: bool,
    /// turn the form a quarter turn about this axis
    pub turn: Option<usize>,
    /// put the form back on the world's grid
    pub level: bool,
    /// a brick from the palette let go of over the view: which, and where in the panel's points
    pub place: Option<(u16, egui::Pos2)>,
    /// a brick from the palette carried over the view and not yet let go: which, and where
    pub carrying: Option<(u16, egui::Pos2)>,
}


/// How wide the progress bar over the view is, in points.
const BAR_WIDE: f32 = 280.0;

/// The bar of the longest job under way (see `jobs`), once it has run a
/// quarter of a second, with its Cancel button where it can be stopped.
///
/// At the top right of the view, under the bar of bricks, where the bar
/// of the search for the best fit was: over the view, so that coming and
/// going it moves nothing in the panel, and clear of the notices, which
/// are at the top middle. A bar whose amount is not known has a block
/// that goes back and forth across it.
fn job_bar(ui: &mut Ui, state: &mut State) {
    let jobs = state.jobs();
    let Some(job) = crate::jobs::shown(&jobs, crate::now_ms()) else { return };
    let (told, fraction, cancel) = (job.told(), job.progress.fraction(), job.cancel);
    let mut cancelled = false;
    egui::Area::new(egui::Id::new("job progress")).anchor(egui::Align2::RIGHT_TOP, [-12.0, state.view_top + 12.0]).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                match fraction {
                    Some(done) => {
                        ui.add(egui::ProgressBar::new(done).desired_width(BAR_WIDE).text(told));
                    }
                    None => {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(BAR_WIDE, ui.spacing().interact_size.y), egui::Sense::hover());
                        let visuals = ui.visuals();
                        let painter = ui.painter();
                        painter.rect_filled(rect, rect.height() / 2.0, visuals.extreme_bg_color);
                        let from = rect.left() + crate::jobs::sweep(ui.input(|i| i.time)) * rect.width();
                        let block = egui::Rect::from_min_max(egui::pos2(from, rect.top()), egui::pos2(from + rect.width() / 4.0, rect.bottom()));
                        painter.rect_filled(block, rect.height() / 2.0, visuals.selection.bg_fill);
                        painter.text(rect.left_center() + egui::vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, told, egui::TextStyle::Button.resolve(ui.style()), visuals.text_color());
                    }
                }
                if cancel.is_some() && helped(ui, help("job_cancel"), |ui| ui.button("Cancel")).clicked() {
                    cancelled = true;
                }
            });
        });
    });
    // (what was put back is said over the view, as is why nothing was: the job may have ended as the button was pressed)
    if let (true, Some(what)) = (cancelled, cancel) {
        state.toast = Some((state.cancel(what).unwrap_or_else(|why| why), None));
    }
}

/// "Most cells in one form", under "Sliders go up to": the most cells a
/// form may span at its brick size, which the user may set to anything
/// (the user, 2026-11-19: "so the user can just enter anything and accept
/// the consequences"). A box to type in and drag, and not a slider, whose
/// ends would be a limit of their own. Kept on this computer (see
/// `settings`) once it is set: when a number typed is entered, or a drag
/// of it ends, and not at each step of the drag.
fn most_cells(ui: &mut Ui, state: &mut State) {
    let before = state.most_cells;
    let response = helped(ui, help("most_cells"), |ui| {
        ui.label("Most cells in one form");
        // (from 1000, below which a form is a few bricks; to the most an `i64` holds, where the computer's memory stops it first: see `brickloft_core::spec::check_size`;
        // shown with its thousands marked, and read back with or without them)
        ui.add(egui::DragValue::new(&mut state.most_cells).range(1000..=i64::MAX).speed(10_000.0).custom_formatter(|n, _| brickloft_core::spec::grouped(n as i64)).custom_parser(|text| text.replace([',', '_', ' '], "").parse::<f64>().ok()))
    });
    if std::mem::take(&mut state.show_most_cells) {
        response.scroll_to_me(Some(egui::Align::Center));
        response.request_focus();
    }
    ui.label(egui::RichText::new("Large values can take a lot of memory and time: about 3 bytes a cell.").weak());
    if (response.changed() && !response.dragged()) || response.drag_stopped() || (before != state.most_cells && response.lost_focus()) {
        if let Err(e) = crate::settings::remember("most_cells", &state.most_cells.to_string()) {
            eprintln!("brickloft editor: \"Most cells in one form\" holds until the program closes but was not kept for next time: {e}. Check that the folder can be written to.");
        }
    }
}

/// The popup for a build that failed (see `State::settle_failure`): what
/// failed, why with its numbers, and what to do, with a button to the
/// setting where raising the limit is the fix.
fn failure(ui: &mut Ui, state: &mut State) {
    let Some(failure) = state.failure.clone() else { return };
    egui::Window::new(failure.title.as_str()).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
        ui.set_max_width(440.0);
        ui.label(failure.why.as_str());
        ui.add_space(4.0);
        ui.label(failure.what_to_do.as_str());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            // Enter or Escape does as well as OK
            let keyed = ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape));
            if ui.button("OK").clicked() || keyed {
                state.failure = None;
            }
            if failure.settings && ui.button("Go to Most cells in one form").clicked() {
                state.failure = None;
                state.show_most_cells = true;
            }
        });
    });
}

/// Draw the panel.
pub fn show(ui: &mut Ui, state: &mut State) -> Asked {
    let mut asked = Asked::default();
    ui.ctx().data_mut(|data| data.insert_temp(tooltips_id(), state.tooltips));
    // something that went wrong and has to be read, over the middle of the view
    if let Some((title, alert)) = state.alert.clone() {
        egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
            ui.set_max_width(420.0);
            ui.label(alert);
            // Enter or Escape does as well as the button
            let keyed = ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape));
            if ui.button("OK").clicked() || keyed {
                state.alert = None;
            }
        });
    }
    failure(ui, state);
    // A saved form about to be deleted. A file once deleted is not brought
    // back by Ctrl+Z, so it is asked about first. Enter says yes and Escape
    // says no, as the two buttons do.
    if let Some((folder, name)) = state.deleting.clone() {
        egui::Window::new("Delete saved form").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
            ui.set_max_width(420.0);
            ui.label(format!("Delete \"{name}\" from the folder \"{folder}\"? It cannot be brought back."));
            ui.horizontal(|ui| {
                if ui.button("Delete").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    state.store_note = match crate::store::delete(&folder, &name) {
                        Ok(()) => format!("Deleted {name}"),
                        Err(e) => format!("Not deleted: {e}"),
                    };
                    state.deleting = None;
                    state.list_saved();
                }
                if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    state.deleting = None;
                }
            });
        });
    }
    // Something done that needs no answer, said at the top of the view for
    // a few seconds and then faded away. A notice that has to be closed
    // (above) is kept for what went wrong.
    if let Some((text, since)) = state.toast.as_mut() {
        const SHOWN: f64 = 2.5;
        const FADE: f64 = 0.8;
        let now = ui.input(|i| i.time);
        let age = now - *since.get_or_insert(now);
        if age > SHOWN + FADE {
            state.toast = None;
        } else {
            let text = text.clone();
            // (under the bar of bricks to place, which it would otherwise cover)
            egui::Area::new(egui::Id::new("toast")).anchor(egui::Align2::CENTER_TOP, [0.0, state.view_top + 16.0]).interactable(false).show(ui.ctx(), |ui| {
                ui.set_opacity((1.0 - (age - SHOWN) / FADE).clamp(0.0, 1.0) as f32);
                egui::Frame::popup(ui.style()).show(ui, |ui| ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend)));
            });
        }
    }
    job_bar(ui, state);
    let panel = egui::Panel::left("settings").show_inside(ui, |ui| {
      egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading("Brickloft");
        ui.label("Drag the coloured dots to reshape the form. Drag the form itself, or one of its arrows, to move it. Dragged into another form, it goes in and the two are joined; Ctrl + drag sets it down on top of or beside it instead. On grass, Alt + click shapes the ground (see its brush below).");
        ui.label("View: right-drag looks around (right over backwards if you like), middle-click turns to face what the cursor is on, W A S D fly, Space or E rises, Q sinks, and Shift held flies faster.");
        ui.separator();

        // settings of the view, not of any one form: above everything that changes with the form
        helped(ui, help("show_parts"), |ui| {
            ui.label("Show");
            ui.checkbox(&mut state.show_ruler, "Rulers");
            ui.checkbox(&mut state.show_rings, "Rings");
            ui.checkbox(&mut state.show_arrows, "Arrows");
            ui.checkbox(&mut state.show_dots, "Dots");
        });
        // A setting of the panel itself, under the view's: the one place
        // that lists what is shown. Kept on this computer (see `settings`),
        // and not in a save, which may be opened by someone who wants them.
        if helped(ui, help("tooltips"), |ui| ui.checkbox(&mut state.tooltips, "Tooltips")).changed() {
            if let Err(e) = crate::settings::remember("tooltips", if state.tooltips { "on" } else { "off" }) {
                eprintln!("brickloft editor: the tooltip switch holds until the program closes but was not kept for next time: {e}. Check that the folder can be written to.");
            }
        }
        // a web page cannot listen for connections: see `mcp`
        if cfg!(not(target_arch = "wasm32")) {
            helped(ui, help("claude_on"), |ui| ui.checkbox(&mut state.claude_on, "Let Claude drive the editor"));
            if !state.claude_note.is_empty() {
                ui.label(state.claude_note.as_str());
            }
            if state.claude_on {
                // the command that tells Claude Code where the editor is, to copy
                let mut command = format!("claude mcp add --transport http brickloft {}", crate::claude_address(state.claude_port));
                helped(ui, help("claude_command"), |ui| ui.add(egui::TextEdit::singleline(&mut command).desired_width(190.0)));
            }
        }
        ui.separator();

        let before = state.form;
        // Bricks placed from the palette are a form the list does not
        // offer (the user, 2026-11-18): the first brick dropped on a grid
        // makes one, and a click on one of its bricks edits it. While one
        // is edited the list is not shown, because choosing another form
        // there would make this one that form and drop its bricks; another
        // form is edited by clicking it or added with Add to this grid.
        if state.is_bricks() {
            helped(ui, help("placed_bricks"), |ui| ui.label("Placed bricks"));
        } else {
            helped(ui, help("form"), |ui| {
                ComboBox::from_label("Form").selected_text(state.form.name()).show_ui(ui, |ui| {
                    // (not Imported: a mesh is opened by dropping or pasting its file, and its form is then editable like any other)
                    for n in in_order(&Menu::OFFERED.map(Menu::name), 0) {
                        ui.selectable_value(&mut state.form, Menu::OFFERED[n], Menu::OFFERED[n].name());
                    }
                })
                .response
            });
        }
        helped(ui, help("import_file"), |ui| ui.label("Drop or paste a .glb, .obj or .ply file to build it."));
        // (the palette itself is in the bar over the view: see `palette`)
        crate::palette::missing(ui, state);
        if state.form != before {
            // (the form it was, for what its colours become: see `state::own_paint`, which MCP's tools go by too)
            let was = brickloft_core::spec::Spec { form: state.form_for(before), ..state.spec.clone() };
            state.preset();
            if let Some(paint) = crate::state::own_paint(Some(&was), &state.full_spec(), &state.paint) {
                state.paint = paint;
            }
        }
        // Placed bricks have no texture and no paint of the form's: each is
        // its own colour, set in the Bricks section with the bricks picked.
        // Nor have they a usual size to go back to, or sliders, or a
        // longest brick: each is a brick of the game at its own size.
        let fitted = state.form != Menu::Bricks;
        if fitted && helped(ui, help("reset_form"), |ui| ui.button("Reset this form")).clicked() {
            state.reset();
        }
        // Said here as well as with the figures further down, which are
        // off the bottom of a short window: a form that cannot be built
        // keeps showing the last one that could, and a slider that seems
        // to do nothing is the only sign of it up here.
        if let Some(problem) = &state.problem {
            ui.colored_label(Color32::from_rgb(255, 120, 100), format!("Not built: {problem}"));
        }
        if fitted {
            helped(ui, help("sliders_go_up_to"), |ui| {
                ui.label("Sliders go up to");
                // (to what the core builds, 25,000, which the user chose as the ceiling in place of none, 2026-11-18; it starts at 1000, `state::USUAL_MAX_SIZE`)
                ui.add(egui::DragValue::new(&mut state.max_size).range(20.0..=brickloft_core::spec::MAX_SPAN).speed(1.0));
            });
            most_cells(ui, state);
            helped(ui, help("longest_brick"), |ui| {
                ui.label("Longest brick");
                ui.add(egui::DragValue::new(&mut state.spec.max_ext).range(1..=4000).speed(1.0));
            });
        }
        // One limit for every slider that sets a size. Each had its own (a
        // depth to 64 beside a radius to 60), so the limit shown was not the
        // limit met. The sliders are logarithmic, since a slider that reaches
        // 1000 in even steps cannot be set to 3.
        let largest = state.max_size;
        if fitted {
            texture(ui, state, largest);
        } else {
            crate::palette::bricks(ui, state);
        }
        ui.separator();
        workspace(ui, state);
        ui.separator();
        if fitted {
            colours(ui, state);
            ui.separator();
        }

        let arch_feet = state.has_rise();
        let conic = state.conic();
        if state.form == Menu::Plant {
            tree(ui, state, largest);
        }
        if state.form == Menu::Landscape {
            landscape(ui, state, largest);
        }
        if state.form == Menu::Furniture {
            furniture(ui, state, largest);
        }
        if state.form == Menu::Maze {
            maze(ui, state, largest);
        }
        if state.form == Menu::Pillar {
            pillar(ui, state, largest);
        }
        if state.form == Menu::Imported {
            crate::import::panel::show(ui, state, largest);
        }
        let unblended = state.unblended();
        // (whether this arch may stand on legs, asked of the form as it is built: see `brickloft_core::spec::legs_refused`)
        let legs_refused = (state.form == Menu::Arch).then(|| brickloft_core::spec::legs_refused(&state.full_spec())).flatten();
        // (and whether it may stand on columns: a filled arch of brick may not, a window may; see `brickloft_core::spec::no_columns`)
        let no_columns = (state.form == Menu::Arch).then(|| brickloft_core::spec::no_columns(&state.full_spec())).flatten();
        let fallback = state.fallback_note().map(str::to_string);
        let s = &mut state.spec;
        let is_curve = state.form.curve();
        match state.form {
            Menu::Arch if arch_feet || conic => {
                // said where it applies: the cause is not to be guessed from the bricks
                let (a, b) = (s.points[0], s.points[s.points.len() - 1]);
                if a.x != b.x && a.y != b.y {
                    ui.colored_label(Color32::from_rgb(255, 200, 90), help("arch_askew"));
                    asked.line_up = helped(ui, help("line_up"), |ui| ui.button("Turn its grid to line it up")).clicked();
                }
                let mut to = state.arch;
                helped(ui, help("arch_kind"), |ui| {
                    ComboBox::from_label("Arch").selected_text(ARCHES[state.arch].0).show_ui(ui, |ui| {
                        for i in in_order(&ARCHES.map(|(name, _)| name), 0) {
                            ui.selectable_value(&mut to, i, ARCHES[i].0);
                        }
                    })
                        .response
                });
                // (to or from a Conic, the control point comes or goes: see `State::set_arch`)
                if to != state.arch {
                    crate::state::retype_arch(s, state.arch, to);
                    state.arch = to;
                }
                if ARCHES[state.arch].1 == brickloft_core::curves::ArchType::Conic && s.points.len() == 3 {
                    s.weights.resize(3, 1.0);
                    helped(ui, help("conic_weight"), |ui| ui.add(Slider::new(&mut s.weights[1], 0.1..=8.0).logarithmic(true).text("Weight of the middle dot")));
                } else {
                    let mut natural = s.rise.is_none();
                    helped(ui, help("natural_height"), |ui| ui.checkbox(&mut natural, "Natural height (drag the top dot to set your own)"));
                    if natural {
                        s.rise = None;
                    }
                }
                arch_legs(ui, s, legs_refused, no_columns, fallback.as_deref());
            }
            Menu::Arch => {
                if s.points.len() == 3 {
                    ui.label("The arc through its three points.");
                    helped(ui, help("whole_circle"), |ui| ui.checkbox(&mut s.closed, "Whole circle"));
                } else {
                    ui.label(format!("The curve through its {} points.", s.points.len()));
                }
            }
            Menu::Spline => {
                let mode = |pulled: bool| SPLINES[pulled as usize].0;
                helped(ui, help("spline_curve"), |ui| {
                    ComboBox::from_label("Curve").selected_text(mode(state.pulled)).show_ui(ui, |ui| {
                        for i in in_order(&SPLINES.map(|(name, _)| name), 0) {
                            ui.selectable_value(&mut state.pulled, i == 1, SPLINES[i].0);
                        }
                    })
                    .response
                });
                // (a Bézier curve's pull at each dot, and no Closed: the user, 2026-11-18)
                if state.pulled {
                    ui.label("Pull of each point (higher draws the curve closer):");
                    s.weights.resize(s.points.len(), 1.0);
                    for (i, w) in s.weights.iter_mut().enumerate() {
                        helped(ui, help("bezier_pull"), |ui| ui.add(Slider::new(w, 0.1..=8.0).logarithmic(true).text(format!("point {}", i + 1))));
                    }
                } else {
                    helped(ui, help("closed_loop"), |ui| ui.checkbox(&mut s.closed, "Closed loop"));
                }
            }
            Menu::Circle => {
                helped(ui, help("facing"), |ui| {
                    let facings = ["X", "Y", "Z (flat)"];
                    ComboBox::from_label("Facing").selected_text(facings[s.plane.min(2)]).show_ui(ui, |ui| {
                        for i in in_order(&facings, 0) {
                            ui.selectable_value(&mut s.plane, i, facings[i]);
                        }
                    })
                        .response
                });
                // Within its plane, into an ellipse. There was a third
                // slider, across the plane, for the depth of a round
                // tube. It did what Thickness does and did it worse: the
                // tube it deepened kept the round ends of the thinner
                // tube and gained flat sides between them. A tube's size
                // is its Thickness, and one control says so.
                ui.label("Stretch:");
                for (axis, name) in AXES.iter().enumerate().filter(|(axis, _)| *axis != s.plane.min(2)) {
                    helped(ui, help("stretch_circle"), |ui| ui.add(Slider::new(&mut s.stretch[axis], 0.25..=1000.0).logarithmic(true).text(*name)));
                }
                // (none across its plane: a change of Facing would otherwise leave the stretch it had within the old plane across the new one)
                s.stretch[s.plane.min(2)] = 1.0;
            }
            Menu::Cube => {
                // Its three lengths in microbricks, as it is built. The
                // form keeps half a side and a stretch along each axis
                // (see `brickloft_core::spec::Form::Cube`), and a slider
                // for each of those would be four sliders for three
                // lengths, none of them in the units a wall is measured in.
                let snapped = s.snapped();
                if let Some(&middle) = snapped.points.first() {
                    let sides = brickloft_core::spec::cube_sides(&snapped, middle);
                    for (axis, (low, high)) in sides.into_iter().enumerate() {
                        let before = high - low;
                        let mut size = before;
                        helped(ui, help("cube_size"), |ui| ui.add(Slider::new(&mut size, 1.0..=(2.0 * largest).max(1.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text(format!("Size along {}", AXES[axis]))));
                        if size != before && size.is_finite() {
                            // about its middle, which stays where it is
                            s.radius = snapped.radius;
                            s.stretch[axis] = size.round().clamp(1.0, 2.0 * brickloft_core::spec::MAX_SPAN) / 2.0 / snapped.radius;
                        }
                    }
                }
            }
            Menu::Sphere => {
                ui.label("Stretch:");
                for (axis, name) in AXES.iter().enumerate() {
                    helped(ui, help("stretch"), |ui| ui.add(Slider::new(&mut s.stretch[axis], 0.25..=1000.0).logarithmic(true).text(*name)));
                }
                helped(ui, help("sphere_keep"), |ui| {
                    let cuts = [(Cut::Whole, "Whole"), (Cut::Dome, "Dome"), (Cut::Segment, "Segment")];
                    ComboBox::from_label("Keep").selected_text(cuts[state.cut as usize].1).show_ui(ui, |ui| {
                        for n in in_order(&cuts.map(|(_, name)| name), 0) {
                            ui.selectable_value(&mut state.cut, cuts[n].0, cuts[n].1);
                        }
                    })
                        .response
                });
                if state.cut == Cut::Segment {
                    helped(ui, help("segment_from"), |ui| ui.add(Slider::new(&mut state.segment.0, -largest..=largest).step_by(0.5).text("from height")));
                    helped(ui, help("segment_to"), |ui| ui.add(Slider::new(&mut state.segment.1, -largest..=largest).step_by(0.5).text("to height")));
                }
            }
            // (a pyramid's and a circle's sizes follow; a revolve is its profile's dots, and a form laid out has its own controls above)
            Menu::Revolve | Menu::Pyramid | Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Maze | Menu::Pillar | Menu::Imported | Menu::Bricks => {}
        }
        if state.form == Menu::Pyramid {
            ui.label("Stretch:");
            for (axis, name) in ["X", "Y"].iter().enumerate() {
                helped(ui, help("stretch"), |ui| ui.add(Slider::new(&mut s.stretch[axis], 0.25..=1000.0).logarithmic(true).text(*name)));
            }
            let mut height = s.rise.unwrap_or(s.radius);
            helped(ui, help("pyramid_height"), |ui| ui.add(Slider::new(&mut height, 1.0..=largest).logarithmic(true).step_by(1.0).text("Height")));
            // left alone it is as tall as it is wide to one side
            if height != s.rise.unwrap_or(s.radius) {
                s.rise = Some(height);
            }
        }
        if state.form.one_radius() {
            // A size beyond the slider's reach (set by Ctrl + scroll, or
            // before the reach was lowered) is left as it is: the slider
            // would otherwise put it back to its own top value every frame.
            let name = if state.form == Menu::Pyramid { "Half its base" } else { "Radius" };
            helped(ui, help("radius"), |ui| ui.add(Slider::new(&mut s.radius, 0.5..=largest).logarithmic(true).step_by(0.5).clamping(egui::SliderClamping::Never).text(name)));
        }

        ui.separator();
        // Fill means different things to a curve and to a solid, so say which
        match state.form {
            Menu::Sphere => {
                helped(ui, help("solid_sphere"), |ui| ui.checkbox(&mut s.fill, "Solid (untick for a hollow shell)"));
            }
            Menu::Revolve => {
                helped(ui, help("solid_revolve"), |ui| ui.checkbox(&mut s.fill, "Solid (untick for a shell along the profile)"));
            }
            Menu::Pyramid => {
                helped(ui, help("solid_pyramid"), |ui| ui.checkbox(&mut s.fill, "Solid (untick for a hollow tent)"));
            }
            // (no round tube: see `brickloft_core::spec::Form::Cube`)
            // A glazed box is a hollow glass box whatever Solid says (the
            // user's decision, 2026-11-18; see `brickloft_core::glass::cube`),
            // so the tick is greyed and a line says why. It keeps its value
            // for when the glass is taken off.
            Menu::Cube => {
                let glazed = brickloft_core::glass::glazed(s);
                helped(ui, help("solid_cube"), |ui| ui.add_enabled(!glazed, egui::Checkbox::new(&mut s.fill, "Solid (untick for a hollow box or a frame)")));
                if glazed {
                    told(ui.label("Glazed, a box is hollow whatever Solid says."), help("glass_box_hollow"));
                }
            }
            // a tree is neither filled nor hollow, and has no wall; a maze is all wall; nor is furniture, whose boards have a thickness of their own
            // (a mesh's filling and its wall are with its other settings: see `import::panel`)
            // (nor a pillar, whose parts are solid stone)
            Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Maze | Menu::Pillar | Menu::Imported | Menu::Bricks => {}
            Menu::Arch | Menu::Circle | Menu::Spline => {
                helped(ui, help("fill_curve"), |ui| ui.checkbox(&mut s.fill, "Fill the area the curve encloses"));
                helped(ui, help("round_tube"), |ui| ui.checkbox(&mut s.tube, "Round tube instead of a flat band"));
            }
        }
        if is_curve && s.tube {
            // how a round section is built: see `brickloft_core::fit_stack`
            ui.horizontal(|ui| {
                told(ui.radio_value(&mut s.protrude, false, "Rounded"), help("tube_rounded"));
                told(ui.radio_value(&mut s.protrude, true, "Protruded"), help("tube_protruded"));
                hint(ui, help("tube_section"));
            });
        }
        // (a pyramid's wall is measured straight up, and only a hollow one has any; nor has a solid cube unless it is glazed, which makes it a hollow glass box, nor any tree)
        let wall = match state.form {
            Menu::Sphere | Menu::Revolve | Menu::Maze => Some("Wall thickness"),
            Menu::Pyramid => (!s.fill).then_some("Wall thickness"),
            Menu::Cube => (!s.fill || brickloft_core::glass::glazed(s)).then_some("Wall thickness"),
            Menu::Arch | Menu::Circle | Menu::Spline => Some("Thickness"),
            Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Pillar | Menu::Imported | Menu::Bricks => None,
        };
        if let Some(wall) = wall {
            helped(ui, help("thickness"), |ui| ui.add(Slider::new(&mut s.thick, 0.5..=largest).logarithmic(true).step_by(0.5).text(wall)));
        }
        // (a cube's depth is one of its three lengths)
        if is_curve {
            // (a round window is at least 3 deep, so that its pane is set into its frame on both faces: see `brickloft_core::glass::LEAST_WINDOW`)
            let round_window = state.form == Menu::Circle && brickloft_core::glass::glazed(s);
            let least = if round_window { brickloft_core::glass::LEAST_WINDOW } else { 1 };
            helped(ui, help("depth"), |ui| ui.add(Slider::new(&mut s.depth, least..=(largest as i32).max(least)).logarithmic(true).text("Depth")));
            if round_window && s.depth < least {
                told(ui.label(format!("A round window is at least {least} deep.")), help("glass_window_depth"));
            }
        }
        // (a lawn's added points, the only ones there are, are touches of a brush, each with a range of its own: see `landscape`)
        let brushed = state.form == Menu::Landscape;
        if !s.pulls.is_empty() && brushed {
            if ui.button(format!("Undo the last touch ({})", s.pulls.len())).clicked() {
                s.pulls.pop();
                state.touched = None;
            }
            if ui.button("Smooth it all away").clicked() {
                s.pulls.clear();
                state.touched = None;
            }
        }
        // (Other forms once took added points too, with a slider for their
        // reach and a button to take the last off. They were removed from
        // every form but grass, because they gave bad results on them.)
        // Only for a form that has been joined: moving or reshaping it into
        // another is what joins one, and a slider for a blend with nothing to blend into would be
        // one more control that does nothing.
        if let Some(blend) = &mut s.blend {
            helped(ui, help("blend"), |ui| ui.add(Slider::new(blend, 0.0..=brickloft_core::blend::MAX_BLEND).step_by(0.5).text("Blend")));
            helped(ui, help("carve"), |ui| ui.checkbox(&mut s.carve, "Cut out of what it joins"));
            if let Some(why) = unblended {
                ui.label(why);
            }
        }
        if fitted {
            helped(ui, help("neighbouring_dots_follow"), |ui| ui.add(Slider::new(&mut state.follow, 0.0..=1.0).step_by(0.05).text("Neighbouring dots follow")));
        }
        ui.label("Sizes are in microbricks. Half steps are single game units.");
        if is_curve && s.tube && s.thick < 3.0 {
            ui.label("A round tube this thin is, in bricks, a square bar: there is no room for a rounder cross-section under 3 microbricks.");
        }
        helped(ui, help("quarter_turn"), |ui| {
            ui.label("Quarter turn");
            for (axis, name) in AXES.iter().enumerate() {
                if ui.button(*name).clicked() {
                    asked.turn = Some(axis);
                }
            }
        });
        if crate::state::on_own_grid(s) {
            helped(ui, help("grid_at_an_angle"), |ui| {
                ui.label("Its grid is at an angle.");
                if ui.button("Level the grid").clicked() {
                    asked.level = true;
                }
            });
        }
        // (not a tree, which is no one's mirror image, nor a maze, which would then have two ways through; they can still be flipped)
        // (nor furniture: a bookcase's carcass is its own mirror image already, and its books are not meant to be)
        // (nor a mesh: it is fitted from its triangles, and half of it mirrored would be another mesh)
        if !state.form.laid_out() {
            helped(ui, help("mirror"), |ui| {
                ui.label("Mirror");
                for (axis, name) in AXES.iter().enumerate() {
                    ui.checkbox(&mut s.mirror[axis], *name);
                }
            });
        }
        // (There was a second tickbox here, to make the bricks of a form that
        // was already symmetric mirror images of each other. It did nothing
        // that could be seen on most forms and was not understood, and a
        // mirrored form has its bricks made mirror images in any case.)
        // (placed bricks are turned one by one, and a flip would make bricks the game has not got)
        if fitted {
            helped(ui, help("flip"), |ui| {
                ui.label("Flip");
                for (axis, name) in AXES.into_iter().enumerate() {
                    ui.checkbox(&mut s.flip[axis], name);
                }
            });
        }

        // (There were Add point and Remove point buttons here, for the dots a
        // form is drawn through. They went when Alt + click and Alt +
        // right-click added and removed points on any form; that is grass's
        // brush alone now.)

        ui.separator();
        // (placed bricks have theirs in the Bricks section, with the mode it limits)
        if fitted {
            lock_choice(ui, state, "Dots move");
        }
        helped(ui, help("floor_below_form"), |ui| ui.add(Slider::new(&mut state.floor_gap, 0.0..=40.0).step_by(1.0).text("Floor below form")));
        if fitted {
        helped(ui, help("snap_half_microbricks"), |ui| ui.checkbox(&mut state.fine_snap, "Snap dots to half microbricks"));
        asked.best = helped(ui, help("snap_best_fit"), |ui| ui.button("Snap to best fit nearby"))
            .clicked();
        helped(ui, help("snap_after_every_drag"), |ui| ui.checkbox(&mut state.auto_best, "Do that after every drag"));
        if !state.best_note.is_empty() {
            ui.label(state.best_note.as_str());
        }
        }

        ui.separator();
        let s = &mut state.spec;
        if fitted {
        ui.label("Detail");
        let size_name = |g: i32| if g == 0 { "Automatic".to_string() } else { format!("{g} microbrick{}", if g == 1 { "" } else { "s" }) };
        helped(ui, help("brick_size"), |ui| {
            ComboBox::from_label("Brick size").selected_text(size_name(s.grain)).show_ui(ui, |ui| {
                // (Automatic, then from small to large: the order by name too while every size is one digit, and kept by number so that a size of 10 or 12 would not come between 1 and 2)
                ui.selectable_value(&mut s.grain, 0, size_name(0));
                for g in brickloft_core::spec::GRAINS {
                    ui.selectable_value(&mut s.grain, g, size_name(g));
                }
            })
            .response
        });
        if s.grain == 0 {
            helped(ui, help("brick_budget"), |ui| ui.add(Slider::new(&mut s.budget, 100..=30000).logarithmic(true).text("Brick budget")));
        }
        if is_curve && !s.tube {
            helped(ui, help("simplify"), |ui| ui.add(Slider::new(&mut s.simplify, 0.0..=1.5).text("Simplify")));
        }
        helped(ui, help("ramps_and_corners"), |ui| ui.checkbox(&mut s.wedges, "Use ramps and corner pieces"));
        }

        ui.separator();
        // (counted once a build, not once a frame: see `State::brick_tally`)
        ui.label(state.brick_tally().to_string());
        let built = &state.built;
        if built.grain > 1 {
            ui.label(format!("Brick size {} microbricks", built.grain));
        }
        if state.spec.mosaic.is_some() && state.spec.grain == 0 {
            // (a pattern is not kept within the budget: see `brickloft_core::spec::build_as`)
            ui.label("A pattern is laid at single microbricks, whatever the brick budget: its detail is its bricks. Make the form larger for more detail, or set Brick size for less.");
        } else if brickloft_core::glass::glazed(&state.full_spec()) {
            // (nor is glass, at any brick size: see `brickloft_core::glass`)
            ui.label("Glass is laid at single microbricks, whatever the brick budget or size: its bars are one or two microbricks wide.");
        } else if state.spec.grain == 0 && built.bricks.len() > state.spec.budget {
            ui.label("Over budget: larger bricks would be too coarse for the form's thinnest part. Thicken it, shrink it, or raise Simplify.");
        }
        if built.solid > 0.0 {
            told(ui.label(format!("Discrepancy: {:.2}% of the form's volume ({:.1} of {:.0} microbricks)", 100.0 * built.error / built.solid, built.error, built.solid)), help("discrepancy"));
        }
        ui.label(format!("Fitted in {:.0} ms", state.build_ms));
        if let Some(problem) = &state.problem {
            ui.colored_label(Color32::from_rgb(255, 120, 100), format!("Not built: {problem}"));
        }
        // (a form slow to build is built behind the window: what is on screen is a moment old)
        if state.fitting() {
            ui.label("Fitting the change...");
        }

        ui.separator();
        ui.separator();
        saved_forms(ui, state);

        ui.separator();
        ui.horizontal(|ui| {
            asked.report = helped(ui, help("save_report"), |ui| ui.button("Save report"))
                .clicked();
            // a page's reports go to the clipboard: there are no files to clear
            if cfg!(not(target_arch = "wasm32")) {
                asked.clear_reports = helped(ui, help("clear_reports"), |ui| ui.button("Clear reports")).clicked();
            }
        });
        // a web page cannot put a file on the clipboard (see `brz`), nor
        // write one to disk
        if cfg!(not(target_arch = "wasm32")) {
            asked.screenshot = helped(ui, help("save_screenshot"), |ui| ui.button("Save screenshot"))
                .clicked();
            // (a recording of the window, and how large and how often its pictures are: see `gif`)
            #[cfg(not(target_arch = "wasm32"))]
            ui.horizontal(|ui| {
                let recording = state.gif.recording();
                asked.gif = helped(ui, help("record_gif"), |ui| ui.button(if recording { "Stop recording" } else { "Record GIF" })).clicked();
                // a recording under way keeps the size and rate it began with
                ui.add_enabled_ui(!recording, |ui| {
                    // (each in the order of its sizes or its rates, which are weighed against each other, and not by name)
                    let size = ComboBox::from_id_salt("gif size").width(80.0).selected_text(crate::gif::SIZES[state.gif.size].0).show_ui(ui, |ui| {
                        for (which, (name, _)) in crate::gif::SIZES.iter().enumerate() {
                            ui.selectable_value(&mut state.gif.size, which, *name);
                        }
                    })
                        .response;
                    told(size, help("gif_size"));
                    let rate = ComboBox::from_id_salt("gif rate").width(90.0).selected_text(crate::gif::RATES[state.gif.rate].0).show_ui(ui, |ui| {
                        for (which, (name, _)) in crate::gif::RATES.iter().enumerate() {
                            ui.selectable_value(&mut state.gif.rate, which, *name);
                        }
                    })
                        .response;
                    told(rate, help("gif_rate"));
                });
            });
            asked.copy = helped(ui, help("copy_to_clipboard"), |ui| ui.add_enabled(state.problem.is_none() && !state.built.bricks.is_empty(), egui::Button::new("Copy to Clipboard")))
                .clicked();
        }
        if !state.report_note.is_empty() {
            ui.label(state.report_note.as_str());
        }
      });
    });
    state.panel_right = panel.response.rect.right();
    // The bricks to place, across the top of what is left of the window,
    // over the view, whatever form is edited (see `palette`).
    let bar = egui::Panel::top("bricks to place").show_inside(ui, |ui| crate::palette::show(ui, state));
    state.view_top = bar.response.rect.bottom();
    dropped_form(ui, state);
    asked.place = crate::palette::dropped(ui, state);
    // (after the drop, which takes what was carried when it is let go)
    asked.carrying = crate::palette::carried(ui, state);
    asked
}

/// The plane a dragged dot, or a dragged brick, keeps to, named `label`.
/// One control for both: the drag of a form's dot and of a placed brick
/// go by the same lock (`State::lock`).
pub(crate) fn lock_choice(ui: &mut Ui, state: &mut State, label: &str) {
    let lock_name = |l: Lock| match l {
        Lock::Free => "Facing the camera",
        Lock::Axis(0) => "Keep X (move in Y and Z)",
        Lock::Axis(1) => "Keep Y (move in X and Z)",
        Lock::Axis(_) => "Keep Z (move in X and Y)",
    };
    helped(ui, help("dots_move"), |ui| {
        ComboBox::from_label(label).selected_text(lock_name(state.lock)).show_ui(ui, |ui| {
            let locks = [Lock::Free, Lock::Axis(0), Lock::Axis(1), Lock::Axis(2)];
            for n in in_order(&locks.map(lock_name), 0) {
                ui.selectable_value(&mut state.lock, locks[n], lock_name(locks[n]));
            }
        })
        .response
    });
}

/// The workspace's forms: which is being edited, and adding and removing them.
fn workspace(ui: &mut Ui, state: &mut State) {
    told(ui.label("Workspace"), help("workspace"));
    let tilted = |spec: &brickloft_core::spec::Spec| if crate::state::on_own_grid(spec) { ", at an angle" } else { "" };
    ui.label(format!("> {} (editing) on grid {}{}", state.form.name(), state.spec.on_grid + 1, tilted(&state.spec)));
    let mut switch = None;
    for (k, item) in state.others.iter().enumerate() {
        let label = format!(" {} {} on grid {}{}", if item.picked { "+" } else { " " }, item.name(), item.spec.on_grid + 1, tilted(&item.spec));
        if told(ui.selectable_label(false, label), help("workspace_form")).clicked() {
            switch = Some(k);
        }
    }
    if let Some(k) = switch {
        // with Ctrl, picked to be copied along with the one being edited
        if ui.input(|i| i.modifiers.ctrl || i.modifiers.command) {
            state.toggle_pick(k);
        } else {
            state.activate(k);
        }
    }
    ui.label("Shift + click a form to pick it as well as the one being edited (it is marked +), and again to let it go; Ctrl+A picks all. Ctrl+C copies the form being edited and any marked +. Ctrl+V pastes what was copied onto this grid. Ctrl+D duplicates the form being edited. Delete or Ctrl+X removes it.");
    ui.horizontal(|ui| {
        if told(ui.button("Add to this grid"), help("add_to_this_grid")).clicked() {
            state.add_cube();
        }
        if told(ui.button("New grid"), help("new_grid")).clicked() {
            state.add_grid();
        }
        // (greyed for a form alone on its grid, or with all of it picked: it has its own already)
        if told(ui.add_enabled(state.shares_grid(), egui::Button::new("Own grid")), help("own_grid")).on_disabled_hover_text("This form has its grid to itself already.").clicked() {
            state.own_grid();
        }
    });
    // (a second row: the grid buttons and these on one row widened the panel, which moved the brick bar along with it)
    ui.horizontal(|ui| {
        if told(ui.button("Duplicate"), help("duplicate_form")).clicked() {
            state.add_copy();
        }
        if told(ui.add_enabled(!state.others.is_empty(), egui::Button::new("Remove")), help("remove_form")).clicked() {
            state.remove_active();
        }
        hint(ui, help("workspace_buttons"));
    });
}

/// How the form's faces are laid: one texture in place of plain brick, or
/// none. The patterns of `brickloft_core::pattern`, under the name a
/// player looks for them by. (Not Materials, as it was called for a day:
/// in the game a material is what the paint can gives a brick, plastic or
/// glass or metal, which this is not.)
///
/// It stands under the settings every form shares, in a box of its own
/// colour. It was a list called Pattern among a form's own sliders, below
/// its thickness, where it was passed over: what a wall or a floor is made
/// of is asked before how thick it is, and a list that changes the whole
/// look of a form was drawn like any slider beside it.
///
/// For a curve or a cube, which have a flat face to lay it on (a round
/// tube too: see `brickloft_core::spec::pattern_flat_faces`; a cube is its
/// largest face pushed through its shortest length). And glass, which is
/// not a pattern but a frame with panes in it, for the forms it is laid
/// on: a sphere (whose list holds nothing else), an arch and a cube (see
/// `brickloft_core::glass`).
fn texture(ui: &mut Ui, state: &mut State, largest: f64) {
    // A maze has the same list for what its walls are made of: the
    // patterns that can be wrapped along a wall (see
    // `brickloft_core::maze::walls`), and one more, hedge, which is not a
    // pattern at all but is chosen in the same breath.
    let walls = state.form == Menu::Maze;
    // (and an arch has it too: the same hedge, grown over the arch's own band)
    let arch = state.form == Menu::Arch;
    let ball = state.form == Menu::Sphere;
    if !(state.form.curve() || state.form == Menu::Cube || walls || ball) {
        return;
    }
    // A warm tint laid over whichever theme the panel is in, and the
    // name in a stronger one of the same: a fixed colour would be right
    // in the dark theme or the light one and not both.
    let dark = ui.visuals().dark_mode;
    let (fill, ink) = if dark { (egui::Color32::from_rgba_unmultiplied(214, 150, 70, 26), egui::Color32::from_rgb(236, 184, 112)) } else { (egui::Color32::from_rgba_unmultiplied(190, 120, 40, 30), egui::Color32::from_rgb(138, 82, 20)) };
    egui::Frame::group(ui.style()).fill(fill).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // (why the glass was set to what is built, where it could not be built as chosen, and what a stained form is drawn in: asked before the spec is borrowed)
        let glass_note = state.glass_note().map(str::to_string);
        // Asked of the form as it is built, and not of `state.spec`, whose
        // form is never set: it is the arch every spec starts as, and the
        // form built is put in by `State::full_spec`. Asked of that arch, a
        // filled circle had no face and a glass box was no box, so neither
        // was offered a Subject (the user, 2026-11-20), and a dome's corners
        // and a box's floor were never told either. One spec cloned a
        // frame, where the core asked of the editor's spec would need the
        // editor's menu.
        let as_built = state.full_spec();
        let subject_used = brickloft_core::glass::subject_used(&as_built);
        let pictures = brickloft_core::glass::takes_pictures(&as_built);
        let pictures_room = brickloft_core::glass::picture_fits(&as_built);
        // (whether the glazed form is a band, a greenhouse or a curved wall, and how its coloured pieces are laid out now)
        let band = brickloft_core::glass::band(&as_built);
        let pattern_used = brickloft_core::glass::pattern_used(&as_built);
        let built_as = as_built.form;
        let glass_was = state.spec.glass;
        let s = &mut state.spec;
    // One pattern in place of solid brick, or none: see
    // `brickloft_core::pattern`. One list and not a tickbox for
    // each, since a form has one pattern at most. 0 is none, 1
    // the stepping stones, and 2 onwards the styles of mosaic.
    let styles = &brickloft_core::pattern::STYLES;
    // (past the styles, and for a maze or an arch alone)
    let hedge = styles.len() + 2;
    // (the last, for the forms glass is laid on: see `brickloft_core::glass::suits`)
    let glassy = styles.len() + 3;
    let glazes = arch || state.form == Menu::Cube || ball || state.form == Menu::Circle || state.form == Menu::Spline;
    let named = |choice: usize| match choice {
        0 => "none",
        1 => "stepping stones",
        n if n == hedge => "hedge",
        n if n == glassy => "glass",
        _ => styles[(choice - 2).min(styles.len() - 1)].name,
    };
    // What of the list a form may have: a maze no stepping stones, no rug
    // and no glass; a sphere none or glass; and nothing else a hedge, or
    // glass but an arch or a cube.
    let offered = |choice: usize| {
        if walls {
            choice != 1 && named(choice) != "rug" && choice != glassy
        } else if ball {
            choice == 0 || choice == glassy
        } else {
            (choice != hedge || arch) && (choice != glassy || glazes)
        }
    };
    // the sets of colours a choice comes in, which for a maze have the floor and the way through among them
    let sets = |choice: usize| if walls { crate::paint::maze_palettes(named(choice)) } else { crate::paint::palettes(named(choice)) };
    let before = if s.glass.is_some() && glazes { glassy } else if (walls && s.maze.hedge) || (arch && s.hedge) { hedge } else if s.stones.is_some() { 1 } else { s.mosaic.map_or(0, |laid| 2 + laid.style.min(styles.len() - 1)) };
    // (a maze given a rug or stones from outside has plain walls: see `brickloft_core::maze::walls::wrapped`)
    let before = if offered(before) { before } else { 0 };
    let mut choice = before;
    let about = if walls { help("maze_texture") } else { help("pattern") };
    helped(ui, about, |ui| {
        ComboBox::from_label(egui::RichText::new("Texture").strong().color(ink)).selected_text(named(choice)).show_ui(ui, |ui| {
            let listed: Vec<usize> = (0..styles.len() + 4).filter(|n| offered(*n)).collect();
            let names: Vec<&str> = listed.iter().map(|n| named(*n)).collect();
            for at in in_order(&names, 0) {
                ui.selectable_value(&mut choice, listed[at], names[at]);
            }
        })
        .response
    });
    // Why the glass is not as chosen, under the list, where it shows
    // whether the glass is still there (a picture set to coloured pieces)
    // or was taken off (a spline that cannot be glazed, now none): see
    // `State::glass_note`.
    if let Some(note) = &glass_note {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("glass_subject"));
    }
    // The form takes the new texture, after going back to how it was
    // before the one it leaves, and the new texture's colours: see
    // `State::set_texture`, which MCP's choice of colours goes by too.
    if choice != before {
        let to = match choice {
            0 => Texture::None,
            1 => Texture::Stones,
            n if n == hedge => Texture::Hedge,
            n if n == glassy => Texture::Glass,
            n => Texture::Mosaic(n - 2),
        };
        state.set_texture(to);
    }
    let s = &mut state.spec;
    // another pattern, in the next of its sets of colours
    let mut another = None;
    if (walls && s.maze.hedge) || (arch && s.hedge) {
        if arch {
            told(ui.label("A hedge is at least 6 thick and 6 deep."), help("arch_hedge"));
        }
        // the hedge's own settings, as the Plant form has them for a hedge (see `tree`)
        helped(ui, for_kind(help("tree_fullness"), brickloft_core::tree::Kind::Hedge), |ui| ui.add(Slider::new(&mut s.tree.fullness, 0..=100).suffix("%").text("Density")));
        helped(ui, for_kind(help("tree_bend"), brickloft_core::tree::Kind::Hedge), |ui| ui.add(Slider::new(&mut s.tree.bend, 0..=100).suffix("%").text("Looseness")));
        helped(ui, for_kind(help("tree_extras"), brickloft_core::tree::Kind::Hedge), |ui| ui.checkbox(&mut s.tree.extras, "Berries"));
        if seed_row(ui, &mut s.tree.seed, help("tree_seed")) {
            another = Some(s.tree.seed);
        }
    }
    if let Some(laid) = s.stones.as_mut().filter(|_| !walls) {
        helped(ui, help("stone_size"), |ui| ui.add(Slider::new(&mut laid.size, brickloft_core::pattern::LEAST_STONE..=largest.min(100.0)).logarithmic(true).step_by(0.5).text("Stone size")));
        helped(ui, help("stone_gap"), |ui| ui.add(Slider::new(&mut laid.gap, brickloft_core::pattern::LEAST_GAP..=8.0).step_by(0.5).text("Gap")));
        helped(ui, help("stone_uneven"), |ui| ui.add(Slider::new(&mut laid.uneven, 0.0..=1.0).step_by(0.05).text("Uneven")));
        if seed_row(ui, &mut laid.seed, help("pattern_seed")) {
            another = Some(laid.seed);
        }
    }
    // (how many corners a dome's windows have at its size, which may be fewer than asked: asked of the form as it was built)
    // (asked of the form as built, as above, and as it is after this frame's choice: the spec edited, given the form it is built as)
    let now = brickloft_core::spec::Spec { form: built_as, tube: s.tube && state.form != Menu::Cube, ..s.clone() };
    let used = brickloft_core::glass::corners_used(&now);
    // (a box glazed as one window is at least 3 through, as a round window is deep, and so is each wall of a glass box: said where its sizes ask for less, since it is built so)
    let held = state.form == Menu::Cube && brickloft_core::glass::held_deeper(&now);
    // (whether the box is a glass box, which has a floor to make solid, or one window, which has none)
    let boxed = state.form == Menu::Cube && brickloft_core::glass::glass_box(&now);
    if let Some(glass) = s.glass.as_mut().filter(|_| choice == glassy) {
        use brickloft_core::glass::stained::{LEAST_COLOURS, LEAST_LEAD, LEAST_PIECE, MOST_BORDER, MOST_COLOURS, MOST_LEAD, MOST_PIECE, PICTURES};
        use brickloft_core::glass::{Direction, Kind, Pattern, Subject, CURVED_FRAME, LEAST_FRAME, LEAST_PANE, LEAST_WINDOW, MOST_FRAME, MOST_PANE, PICTURE_FROM, SUBJECTS};
        if held {
            let what = if boxed { "A glazed wall" } else { "A window" };
            told(ui.label(format!("{what} is at least {LEAST_WINDOW} thick.")), help("glass_window_depth"));
        }
        // Plain or Stained Glass: a kind of the Glass texture and not a
        // texture of its own, as the user asked (2026-11-19). Every form
        // glass is laid on takes both, a sphere's stained glass being its
        // plain panes coloured.
        let kind_name = |kind: Kind| if kind == Kind::Stained { "Stained Glass" } else { "Plain" };
        helped(ui, help("glass_kind"), |ui| {
            ComboBox::from_label("Kind").selected_text(kind_name(glass.kind)).show_ui(ui, |ui| {
                ui.selectable_value(&mut glass.kind, Kind::Plain, kind_name(Kind::Plain));
                ui.selectable_value(&mut glass.kind, Kind::Stained, kind_name(Kind::Stained));
            })
            .response
        });
        // Chosen now, a band starts striped along its curve (the user,
        // 2026-11-19: greenhouses and bands "start as Geometric, Striped,
        // Along"); see `brickloft_core::glass::stained_start`.
        if glass.stained() && glass_was.is_some_and(|g| !g.stained()) && band {
            (glass.subject, glass.pattern, glass.direction) = (Subject::Geometric, Pattern::Striped, Direction::Along);
        }
        let stained = glass.stained();
        // The plain kind's panes and bars; a stained dome keeps them, since
        // it is the plain dome's frame and panes with each pane coloured.
        // A stained form of any other kind is laid by its pieces and its
        // lead, below, and these would change nothing there.
        if !stained || ball {
            // (a dome's panes are as tall as they are wide, so it has the width alone)
            helped(ui, help("glass_width"), |ui| ui.add(Slider::new(&mut glass.width, LEAST_PANE..=MOST_PANE).text("Pane width")));
            if !ball {
                helped(ui, help("glass_height"), |ui| ui.add(Slider::new(&mut glass.height, LEAST_PANE..=MOST_PANE).text("Pane height")));
            }
            helped(ui, help("glass_post"), |ui| ui.add(Slider::new(&mut glass.post, LEAST_FRAME..=MOST_FRAME).text("Post width")));
            helped(ui, help("glass_rail"), |ui| ui.add(Slider::new(&mut glass.rail, LEAST_FRAME..=MOST_FRAME).text("Rail width")));
            // Said where it applies, since there the slider moves and the bar
            // does not: a bar at an angle to the grid is 2 at the least (a
            // dome's posts, an arch's rails, a circle's both).
            let curved = (ball && glass.post < CURVED_FRAME) || (arch && glass.rail < CURVED_FRAME) || (state.form == Menu::Circle && glass.post.min(glass.rail) < CURVED_FRAME);
            if curved {
                ui.label(format!("A bar at an angle to the grid is at least {CURVED_FRAME} wide."));
            }
        }
        if stained {
            // What the glass shows: offered only on a form with a flat face
            // for a picture. On a dome, a band or a ring it is coloured
            // pieces whatever is asked, so the line says so in its place.
            if pictures {
                let named = |subject: Subject| match subject {
                    Subject::Any => "Any (from the seed)",
                    Subject::Floral => "Floral",
                    Subject::Geometric => "Geometric",
                };
                helped(ui, help("glass_subject"), |ui| {
                    ComboBox::from_label("Subject").selected_text(named(glass.subject)).show_ui(ui, |ui| {
                        // (alphabetical, as every list is to be, with Any first: it is the usual, and not a subject of its own)
                        for (subject, _) in SUBJECTS {
                            ui.selectable_value(&mut glass.subject, subject, named(subject));
                        }
                    })
                    .response
                });
                // (what Any drew, or that the face is too small for a picture yet: not a fallback, since nothing in particular was asked for)
                if glass.subject == Subject::Any {
                    match subject_used {
                        Some(used) if pictures_room => ui.label(format!("The seed chose {}.", named(used))),
                        _ => ui.label(format!("Coloured pieces: a picture needs a face {PICTURE_FROM} across.")),
                    };
                }
            } else {
                let what = if ball { "Each pane is one colour, in the plain dome's frame." } else if s.fill { "Coloured pieces: this form has no flat face for a picture." } else { "Coloured pieces: a picture would cut across the curve." };
                told(ui.label(what), help("glass_subject"));
            }
            // How coloured pieces are laid out, under Geometric (the user,
            // 2026-11-19): random, or in stripes. Shown as what is built;
            // chosen while Any is asked, it makes the subject Geometric, as
            // otherwise the choice would change nothing.
            if subject_used == Some(Subject::Geometric) {
                let named = |pattern: Pattern| if pattern == Pattern::Striped { "Striped" } else { "Random" };
                let mut pattern = pattern_used;
                helped(ui, help("glass_pattern"), |ui| {
                    ComboBox::from_label("Pattern").selected_text(named(pattern)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut pattern, Pattern::Random, named(Pattern::Random));
                        ui.selectable_value(&mut pattern, Pattern::Striped, named(Pattern::Striped));
                    })
                    .response
                });
                if pattern != pattern_used {
                    (glass.subject, glass.pattern) = (Subject::Geometric, pattern);
                }
                // Which way the stripes run: along or across a band's curve,
                // or upright, level or diagonal on a flat window. A dome's
                // stripes are rings by height, and have no direction; and a
                // curve has no diagonal (the user, 2026-11-19).
                if pattern == Pattern::Striped && !ball {
                    let named = |direction: Direction| match (direction, band) {
                        (Direction::Along, true) => "Along the curve",
                        (Direction::Across, true) => "Across the curve",
                        (Direction::Along, false) => "Upright",
                        (Direction::Across, false) => "Level",
                        (Direction::Diagonal, _) => "Diagonal",
                    };
                    helped(ui, help("glass_direction"), |ui| {
                        ComboBox::from_label("Direction").selected_text(named(glass.direction)).show_ui(ui, |ui| {
                            for direction in [Direction::Along, Direction::Across, Direction::Diagonal].into_iter().filter(|d| !band || *d != Direction::Diagonal) {
                                ui.selectable_value(&mut glass.direction, direction, named(direction));
                            }
                        })
                        .response
                    });
                }
            }
            let picture = subject_used.is_some_and(|used| PICTURES.contains(&used));
            if !ball {
                helped(ui, help("glass_piece"), |ui| ui.add(Slider::new(&mut glass.piece, LEAST_PIECE..=MOST_PIECE).text("Piece size")));
                helped(ui, help("glass_lead"), |ui| ui.add(Slider::new(&mut glass.lead, LEAST_LEAD..=MOST_LEAD).text("Lead width")));
            }
            // (a picture draws each part in the colour of what it is, so the count is for coloured pieces alone; the border for a picture alone)
            if !picture {
                helped(ui, help("glass_colours"), |ui| ui.add(Slider::new(&mut glass.colours, LEAST_COLOURS..=MOST_COLOURS).text("Colours")));
            } else {
                helped(ui, help("glass_border"), |ui| ui.add(Slider::new(&mut glass.border, 0..=MOST_BORDER).text("Border")));
            }
            if seed_row(ui, &mut glass.seed, help("glass_seed")) {
                another = Some(glass.seed);
            }
        }
        if ball {
            // A most: a smaller dome has windows of fewer corners, and the
            // line under it says how many. The slider steps 3, 5, 6, 8, the
            // user's choice (2026-11-18): it runs over the place in
            // `CORNERS` and shows the number there, so it moves as any
            // slider does and never stops on 4 or 7.
            use brickloft_core::glass::CORNERS;
            let mut step = CORNERS.iter().position(|&c| c == brickloft_core::glass::corners(glass.corners)).unwrap_or(0);
            let slider = Slider::new(&mut step, 0..=CORNERS.len() - 1)
                .custom_formatter(|n, _| CORNERS.get(n as usize).map_or(String::new(), |c| c.to_string()))
                .custom_parser(|typed| typed.trim().parse::<i32>().ok().and_then(|c| CORNERS.iter().position(|&o| o == c)).map(|n| n as f64))
                .text("Corners per window");
            if helped(ui, help("glass_corners"), |ui| ui.add(slider)).changed() {
                glass.corners = CORNERS[step];
            }
            if let Some(used) = used.filter(|used| *used != glass.corners) {
                ui.label(format!("{used} corners at this size."));
            }
        }
        // (How the frame is built: Blocks, the one way that is built. The
        // Frame list offered Poles as well, which were built as blocks; it
        // is gone until poles are built (the user, 2026-11-20), since a list
        // of one choice chooses nothing. A save or MCP asking for poles is
        // set to blocks with a note: see `brickloft_core::glass::settle`.)
        // (How see-through the panes are is the alpha of their colour, the
        // second, below; the Transparency slider that was here is gone, as
        // the user asked when colours were given an alpha, 2026-11-18.)
        // (a box glazed as one window has no floor, so there the tick is greyed and keeps its value for when the box is large enough)
        if state.form == Menu::Cube {
            helped(ui, help("glass_floor"), |ui| ui.add_enabled(boxed, egui::Checkbox::new(&mut glass.floor, "Solid floor")));
        }
    }
    if let Some(laid) = s.mosaic.as_mut().filter(|_| choice >= 2 && choice != hedge && choice != glassy) {
        // (each style shows the settings it has a use for)
        let style = named(choice);
        let masonry = matches!(style, "bricks" | "cobblestone");
        if style == "planks" || masonry {
            helped(ui, help("pattern_size"), |ui| ui.add(Slider::new(&mut laid.size, 1..=8).text("Size")));
        }
        if masonry {
            // how unlike one another the pieces are, each way (see `brickloft_core::pattern::Masonry`)
            helped(ui, help("pattern_uneven_along"), |ui| ui.add(Slider::new(&mut laid.uneven[0], 0..=100).suffix("%").text("Uneven along")));
            helped(ui, help("pattern_uneven_across"), |ui| ui.add(Slider::new(&mut laid.uneven[1], 0..=100).suffix("%").text("Uneven across")));
            helped(ui, help("pattern_mortar"), |ui| ui.checkbox(&mut laid.mortar, "Mortar between"));
        }
        // The depth each of these styles has, off unless asked for (see
        // `brickloft_core::pattern::Mosaic::bevel` and `sunk`). Each is
        // offered only where it would do something: sunk mortar needs
        // mortar, and grooves boards three microbricks broad or more.
        if style == "cobblestone" && laid.mortar {
            helped(ui, help("pattern_sunk"), |ui| ui.checkbox(&mut laid.sunk, "Mortar sunk"));
        }
        if style == "planks" && laid.size >= 3 {
            helped(ui, help("pattern_grooved"), |ui| ui.checkbox(&mut laid.bevel, "Grooved"));
        }
        if style == "bricks" {
            // (not on a maze's walls, where either would take a cell off the wall's face)
            if !walls {
                // Flat, bevelled, or flat with the mortar sunk: one choice, since the last two cut the same top cell of a brick.
                let named = |bevel: bool, sunk: bool| if sunk { "Mortar sunk" } else if bevel { "Bevelled" } else { "Flat" };
                let mut choice = (laid.bevel && !laid.sunk, laid.sunk && laid.mortar);
                helped(ui, help("pattern_bevel"), |ui| {
                    ComboBox::from_label("Tops").selected_text(named(choice.0, choice.1)).show_ui(ui, |ui| {
                        // (in alphabetical order, as every list is to be; Mortar sunk only where there is mortar)
                        ui.selectable_value(&mut choice, (true, false), "Bevelled");
                        ui.selectable_value(&mut choice, (false, false), "Flat");
                        if laid.mortar {
                            ui.selectable_value(&mut choice, (false, true), "Mortar sunk");
                        }
                    })
                    .response
                });
                (laid.bevel, laid.sunk) = choice;
            }
            // below nothing, every course is moved along by an amount of its own
            let mut uneven = laid.stagger < 0;
            if helped(ui, help("pattern_stagger_uneven"), |ui| ui.checkbox(&mut uneven, "Uneven stagger")).changed() {
                laid.stagger = if uneven { -1 } else { 50 };
            }
            if !uneven {
                helped(ui, help("pattern_stagger"), |ui| ui.add(Slider::new(&mut laid.stagger, 0..=50).suffix("%").text("Stagger")));
            }
            helped(ui, help("pattern_upright"), |ui| ui.checkbox(&mut laid.upright, "Courses upright"));
        }
        if matches!(style, "medallions" | "rug") && !walls {
            helped(ui, help("pattern_border"), |ui| ui.add(Slider::new(&mut laid.border, 0..=6).text("Border")));
        }
        if seed_row(ui, &mut laid.seed, help("pattern_seed")) {
            another = Some(laid.seed);
        }
    }
    // Glass of another kind comes in that kind's colours, as a texture does
    // (plain glass's frame and pane, stained glass's lead and eight
    // glasses), unless the colours are the player's own: the last kind's
    // colours, in none of its sets.
    let kind_now = s.glass.filter(|_| choice == glassy).map(|g| g.kind);
    let kind_was = glass_was.filter(|_| before == glassy).map(|g| g.kind);
    if let Some((now, was)) = kind_now.zip(kind_was).filter(|(now, was)| now != was) {
        let name = |kind: brickloft_core::glass::Kind| if kind == brickloft_core::glass::Kind::Stained { "stained glass" } else { "glass" };
        let own = state.paint.mode == Mode::Pattern && !crate::paint::palettes(name(was)).iter().any(|set| state.paint.colours == *set);
        if !own {
            (state.paint.mode, state.paint.colours) = (Mode::Pattern, crate::paint::palette(name(now)));
        }
    }
    if let Some(seed) = another {
        // (stained glass's sets, not plain glass's, for a stained form)
        let sets = if choice == glassy && kind_now == Some(brickloft_core::glass::Kind::Stained) { crate::paint::palettes("stained glass") } else { sets(choice) };
        state.paint.colours = sets[seed as usize % sets.len()].clone();
    }
    });
}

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
fn arch_legs(ui: &mut Ui, s: &mut brickloft_core::spec::Spec, refused: Option<&'static str>, no_columns: Option<&'static str>, fallback: Option<&str>) {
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

/// What the panel calls an order. (A `match` and not a list indexed by
/// the order's number, so that an order added to the core does not build
/// until it has a name.)
fn order_title(order: brickloft_core::pillar::Order) -> &'static str {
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
fn pillar(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::pillar::{note, Order, Pillar, MOST_COUNT, ORDERS, SPACING};
    let fallback = state.fallback_note().map(str::to_string);
    let s = &mut state.spec;
    s.pillar = s.pillar.clamped();
    let titled = order_title;
    let d = 2.0 * s.radius;
    helped(ui, help("pillar_order"), |ui| {
        ComboBox::from_label("Order").selected_text(titled(s.pillar.order)).show_ui(ui, |ui| {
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
        helped(ui, help("pillar_square"), |ui| ui.checkbox(&mut s.pillar.square, "Square (a pilaster)"));
    }
    if matches!(order, Order::Doric | Order::Ionic | Order::Corinthian) {
        helped(ui, help("pillar_fluted"), |ui| ui.checkbox(&mut s.pillar.fluted, "Fluted"));
    }
    if order == Order::Doric {
        helped(ui, help("pillar_base"), |ui| ui.checkbox(&mut s.pillar.base, "Base (Roman Doric)"));
    }
    if order == Order::Corinthian {
        helped(ui, help("pillar_composite"), |ui| ui.checkbox(&mut s.pillar.composite, "Composite (Ionic scrolls over the leaves)"));
    }
    if order == Order::Clustered {
        helped(ui, help("pillar_shafts"), |ui| {
            ComboBox::from_label("Shafts").selected_text(s.pillar.shafts.to_string()).show_ui(ui, |ui| {
                for shafts in [4, 8] {
                    ui.selectable_value(&mut s.pillar.shafts, shafts, shafts.to_string());
                }
            })
            .response
        });
        if s.pillar.shafts == 8 && s.radius < 12.0 {
            told(ui.label("Eight shafts need 24 across; it has four."), help("pillar_shafts"));
        }
    }
    helped(ui, help("pillar_pedestal"), |ui| ui.checkbox(&mut s.pillar.pedestal, "Pedestal"));
    helped(ui, help("pillar_entablature"), |ui| ui.checkbox(&mut s.pillar.entablature, "Entablature"));
    helped(ui, help("pillar_count"), |ui| ui.add(Slider::new(&mut s.pillar.count, 1..=MOST_COUNT).text("Pillars in a row")));
    if s.pillar.count > 1 {
        helped(ui, help("pillar_spacing"), |ui| ui.add(Slider::new(&mut s.pillar.spacing, SPACING.0..=SPACING.1).step_by(0.25).text("Spacing (diameters)")));
    }
    if let Some(note) = note(&s.pillar, 2.0 * s.radius).or(fallback) {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("pillar_thin"));
    }
}

fn maze(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::maze::{Kind, KINDS, LEAST_PASSAGE, MOST_DIVISIONS, MOST_FLOOR, MOST_GROW, RINGS};
    let s = &mut state.spec;
    s.maze = s.maze.clamped();
    // (a `match` and not a list indexed by the kind's number, so that a kind added to the core does not build until it has a name)
    let titled = |kind: Kind| match kind {
        Kind::Theta => "Theta (rings)",
        Kind::Grid => "Grid (squares)",
    };
    helped(ui, help("maze_kind"), |ui| {
        ComboBox::from_label("Kind").selected_text(titled(s.maze.kind)).show_ui(ui, |ui| {
            for n in in_order(&KINDS.map(|(kind, _)| titled(kind)), 0) {
                ui.selectable_value(&mut s.maze.kind, KINDS[n].0, titled(KINDS[n].0));
            }
        })
        .response
    });
    // The form keeps its radius and how many rings it has, and a corridor
    // is the one divided by the other (a grid's room is half a corridor to
    // each side of the middle, so it has half a ring less). The sliders
    // are the two a builder thinks in, the number of rings and how wide a
    // corridor is: changing either keeps the other and moves the radius.
    // The dot on the rim drags the radius, which widens every corridor.
    let across = |rings: i32| if s.maze.kind == Kind::Grid { rings as f64 - 0.5 } else { rings as f64 };
    let mut gap = (s.radius / across(s.maze.rings) * 2.0).round() / 2.0;
    // (Walls are built no thicker than the rings leave room for, see
    // `brickloft_core::maze::Layout::new`: the setting is brought to what
    // is built, so that the slider does not sit at a thickness the maze
    // does not have.)
    if s.thick > (gap - LEAST_PASSAGE).floor().max(1.0) {
        s.thick = (gap - LEAST_PASSAGE).floor().max(1.0);
    }
    let mut rings = s.maze.rings;
    let ringed = helped(ui, help("maze_rings"), |ui| ui.add(Slider::new(&mut rings, RINGS.0..=RINGS.1).text("Rings"))).changed();
    let least = s.thick.round().max(1.0) + LEAST_PASSAGE;
    let gapped = helped(ui, help("maze_gap"), |ui| ui.add(Slider::new(&mut gap, least..=largest.max(least)).logarithmic(true).step_by(0.5).clamping(egui::SliderClamping::Never).text("Ring gap (corridor and wall)"))).changed();
    if ringed || gapped {
        s.maze.rings = rings;
        s.radius = (gap.max(least) * across(rings)).min(brickloft_core::spec::MAX_SPAN);
    }
    if s.maze.kind == Kind::Theta {
        helped(ui, help("maze_divisions"), |ui| ui.add(Slider::new(&mut s.maze.divisions, 1..=MOST_DIVISIONS).logarithmic(true).text("Cells in the first ring")));
        let grown = |grow: i32| match grow {
            0 => "to keep cells square".to_string(),
            1 => "every ring".to_string(),
            n => format!("every {n} rings"),
        };
        helped(ui, help("maze_grow"), |ui| {
            ComboBox::from_label("Cells double").selected_text(grown(s.maze.grow)).show_ui(ui, |ui| {
                // (by how many rings, and not by name, where "every 8 rings" would come before "every ring": square cells, which set their own count, first)
                for grow in 0..=MOST_GROW {
                    ui.selectable_value(&mut s.maze.grow, grow, grown(grow));
                }
            })
            .response
        });
    }
    let mut height = brickloft_core::maze::walls::height_of(&s.maze, s.rise);
    if helped(ui, help("maze_height"), |ui| ui.add(Slider::new(&mut height, 1.0..=largest.max(1.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text("Wall height"))).changed() {
        s.rise = Some(height);
    }
    helped(ui, help("maze_entrance"), |ui| ui.add(Slider::new(&mut s.maze.entrance, 0..=359).suffix("°").text("Way in, round the rim")));
    helped(ui, help("maze_floor"), |ui| ui.add(Slider::new(&mut s.maze.floor, 0..=MOST_FLOOR).text("Floor thickness (0 for none)")));
    helped(ui, help("maze_solution"), |ui| ui.checkbox(&mut s.maze.solution, "Mark the way through"));
    // (a hedge maze's alone: see `brickloft_core::maze::Maze::path`)
    if s.maze.hedge && helped(ui, help("maze_path"), |ui| ui.checkbox(&mut s.maze.path, "Stepping-stone footpath")).changed() && s.maze.path {
        // (colours of a hedge maze from before the path had eight, and the stones took the hedge's: given the stones' own)
        if state.paint.mode == crate::paint::Mode::Pattern && state.paint.colours.len() == crate::paint::USUAL_COLOURS {
            state.paint.colours.extend(crate::paint::path_colours());
        }
    }
    seed_row(ui, &mut state.spec.maze.seed, help("maze_seed"));
}

/// What a kind of plant is called in the panel's list.
///
/// A `match` on the kind and not a list in the order of
/// `brickloft_core::tree::Kind`, which it was: a kind put anywhere but at
/// the end of that enum moved every later name onto the wrong plant, and
/// nothing said so. Now a kind added there does not build until it has a
/// name here.
fn plant_title(kind: brickloft_core::tree::Kind) -> &'static str {
    use brickloft_core::tree::Kind;
    match kind {
        Kind::Pine => "Pine tree",
        Kind::Palm => "Palm tree",
        Kind::Oak => "Oak tree",
        Kind::Beech => "Beech tree",
        Kind::Boxwood => "Boxwood bush",
        Kind::Hedge => "Hedge",
        Kind::Peony => "Peony",
        Kind::Sunflower => "Sunflower",
        Kind::Tulip => "Tulip",
        Kind::Hydrangea => "Hydrangea",
        Kind::Petunia => "Petunias",
        Kind::Reeds => "Reeds",
        Kind::Birch => "Birch tree",
        Kind::Willow => "Willow tree",
        Kind::DatePalm => "Date palm",
        Kind::ScotsPine => "Scots pine",
        Kind::Cypress => "Cypress",
        Kind::Yucca => "Yucca",
        Kind::Daisy => "Daisies",
        Kind::Daffodil => "Daffodils",
        Kind::Bed => "Bed of mixed flowers",
        Kind::Cherry => "Cherry blossom tree",
        Kind::Flower => "Single flower",
        Kind::Potted => "Potted plant",
        Kind::Basket => "Hanging basket",
        Kind::WindowBox => "Window box",
        Kind::Trellis => "Trellis",
        Kind::Saguaro => "Saguaro",
        Kind::OrganPipe => "Organ pipe cactus",
        Kind::Barrel => "Barrel cactus",
        Kind::Candelabra => "Candelabra euphorbia",
        Kind::PricklyPear => "Prickly pear",
        Kind::Agave => "Agave",
        Kind::Aloe => "Aloe",
        Kind::FlyAgaric => "Fly agaric",
        Kind::Porcini => "Porcini",
        Kind::Chanterelle => "Chanterelle",
        Kind::Bracket => "Bracket fungus",
        Kind::Vine => "Climbing vine",
        Kind::Kapok => "Kapok tree",
        Kind::Banana => "Banana",
        Kind::TreeFern => "Tree fern",
        Kind::Bamboo => "Bamboo",
        Kind::Monstera => "Monstera",
        Kind::ElephantEar => "Elephant ear",
        Kind::BirdOfParadise => "Bird of paradise",
        Kind::Heliconia => "Heliconia",
        Kind::Hibiscus => "Hibiscus",
        Kind::Orchid => "Orchid",
        Kind::Liana => "Liana",
    }
}

/// The controls of a tree: its kind, its size, the three settings each
/// kind has under its own names, and which tree of the kind it is.
fn tree(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::tree::{Category, Kind, Tree, KINDS, LEAST_HEIGHT, LEAST_SPREAD};
    let before = state.spec.tree.kind;
    let mut kind = before;
    // Two lists: the category, then the kinds in it, each alphabetical
    // (the user, 2026-11-18). A category with no kinds yet is left out of
    // the first, as Fungi was until phase 8 brought them: an empty list to
    // choose from would offer nothing. A change of category takes the
    // kind last used in it, or the first of its list.
    let was = before.plant().category;
    let mut category = was;
    let categories: Vec<Category> = Category::ALL.into_iter().filter(|c| c.kinds().next().is_some()).collect();
    helped(ui, help("tree_category"), |ui| {
        ComboBox::from_label("Category").selected_text(was.title()).show_ui(ui, |ui| {
            for n in in_order(&categories.iter().map(|c| c.title()).collect::<Vec<_>>(), 0) {
                ui.selectable_value(&mut category, categories[n], categories[n].title());
            }
        })
        .response
    });
    let kinds: Vec<Kind> = category.kinds().collect();
    let titles: Vec<&str> = kinds.iter().map(|k| plant_title(*k)).collect();
    if category != was {
        kind = kind_in(&state.last_plants, category);
    }
    helped(ui, help("tree_kind"), |ui| {
        ComboBox::from_label("Kind").selected_text(plant_title(kind)).show_ui(ui, |ui| {
            for n in in_order(&titles, 0) {
                ui.selectable_value(&mut kind, kinds[n], titles[n]);
            }
        })
        .response
    });
    if kind != before {
        state.last_plants.retain(|k| *k != before);
        state.last_plants.push(before);
        state.usual_tree(kind);
    }
    let named = KINDS[kind as usize].1;
    if kind == Kind::Flower {
        // which flower, before its colours: a flower still in the colours the last one starts in takes those this one starts in
        use brickloft_core::tree::FLOWERS;
        let titled = |flower: brickloft_core::tree::Flower| match flower {
            brickloft_core::tree::Flower::Rose => "Rose",
            brickloft_core::tree::Flower::WaterLily => "Water lily",
            brickloft_core::tree::Flower::Gerbera => "Gerbera",
        };
        let was = state.spec.tree.bloom.flower;
        let mut flower = was;
        helped(ui, help("bloom_flower"), |ui| {
            ComboBox::from_label("Flower").selected_text(titled(flower)).show_ui(ui, |ui| {
                for n in in_order(&FLOWERS.map(|(f, _)| titled(f)), 0) {
                    ui.selectable_value(&mut flower, FLOWERS[n].0, titled(FLOWERS[n].0));
                }
            })
            .response
        });
        if flower != was {
            state.spec.tree.bloom.flower = flower;
            let sets = crate::paint::palettes(named);
            if state.paint.mode == Mode::Pattern && state.paint.colours == sets[crate::paint::flower_set(was)] {
                state.paint.colours = sets[crate::paint::flower_set(flower)].to_vec();
                state.scene += 1;
            }
        }
    }
    // which of the kind's sets of colours, if it is in one of them
    let (sets, names) = (crate::paint::palettes(named), crate::paint::tree_palette_names(named));
    if named_sets(ui, &mut state.paint, &sets, names, help("tree_colours")).is_some() {
        // (the view is drawn again: the colour controls further down look
        // for a change made in them, and this one was made before they
        // looked, so a tree stayed in its old colours until something
        // else changed)
        state.scene += 1;
    }
    let s = &mut state.spec;
    // (first of the plant's own settings, since it moves the ones under it)
    plant_size(ui, s, largest);
    let mut height = s.rise.unwrap_or(Tree::usual_size(kind).0);
    if helped(ui, help("tree_height"), |ui| ui.add(Slider::new(&mut height, Tree::least_height(kind)..=largest.max(LEAST_HEIGHT)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text("Height"))).changed() {
        s.rise = Some(height);
    }
    // (the climbing vine is in Potted beside the trellis, and is grown as a plant is, with a plant's controls)
    if kind.plant().category == Category::Potted && kind != Kind::Vine {
        return pot(ui, state, largest);
    }
    let spread = match kind {
        Kind::Palm => "Frond length",
        Kind::Sunflower => "Half the head's width",
        Kind::Peony | Kind::Flower => "Half the bloom's width",
        Kind::Hedge | Kind::Reeds => "Half its thickness",
        Kind::DatePalm => "Frond length",
        Kind::Daisy | Kind::Daffodil => "Half the flower's width",
        Kind::Bed => "How far the bed reaches",
        Kind::Tulip => "Half the cup's width",
        Kind::Pine | Kind::Oak | Kind::Beech | Kind::Boxwood | Kind::Hydrangea | Kind::Petunia | Kind::Birch | Kind::Willow | Kind::ScotsPine | Kind::Cypress | Kind::Yucca | Kind::Cherry => "Spread",
        Kind::Saguaro => "How far its arms reach",
        Kind::OrganPipe | Kind::Candelabra | Kind::PricklyPear | Kind::Vine => "Spread",
        Kind::Barrel | Kind::Agave | Kind::Aloe => "Half its width",
        Kind::FlyAgaric | Kind::Porcini | Kind::Chanterelle => "How widely they spread",
        Kind::Bracket => "How far a shelf reaches",
        Kind::Kapok | Kind::Banana | Kind::TreeFern | Kind::Bamboo | Kind::Monstera | Kind::ElephantEar | Kind::BirdOfParadise | Kind::Heliconia | Kind::Hibiscus => "Spread",
        Kind::Orchid => "How far it stands out from its trunk",
        Kind::Liana => "How far its stems hang out",
        Kind::Potted | Kind::Basket | Kind::WindowBox | Kind::Trellis => unreachable!("a plant in a pot has its own controls: see `pot`"),
    };
    helped(ui, for_kind(help("tree_spread"), kind), |ui| ui.add(Slider::new(&mut s.radius, Tree::least_spread(kind)..=largest.max(LEAST_SPREAD)).logarithmic(true).step_by(0.5).clamping(egui::SliderClamping::Never).text(spread)));
    // (see `brz::stuff_of`)
    // (a mushroom has no leaves: its tick says what it makes passable, the user, 2026-11-19)
    let fungus = kind.plant().category == Category::Fungi;
    if fungus && kind != Kind::Bracket {
        // the troop takes the room its caps need, so the dot is how widely they scatter and not a box they must fit
        ui.label("The dot sets how widely they spread; a troop too many for it spreads wider.");
    }
    if fungus {
        helped(ui, help("mushrooms_passable"), |ui| ui.checkbox(&mut s.tube, "Mushroom caps can be walked through"));
    } else {
        helped(ui, help("leaves_passable"), |ui| ui.checkbox(&mut s.tube, "Leaves can be walked through in the game"));
    }
    if Tree::lies_along(kind) {
        // (its length is its line's: there is no slider for it, which once tied it to the thickness)
        ui.label("Drag its dots to lengthen or bend it.");
        if s.points.len() > 2 {
            helped(ui, help("closed_loop"), |ui| ui.checkbox(&mut s.closed, "Closed loop"));
        }
        // (straight from dot to dot, with a corner at each: for a hedge round a square bed)
        helped(ui, help("sharp_corners"), |ui| ui.checkbox(&mut s.protrude, "Sharp corners at its dots"));
    }
    let (fullness, count, bend) = match kind {
        Kind::Pine => ("Fullness", "Tiers of boughs", "Droop"),
        Kind::Palm => ("Leaflet length", "Fronds", "Lean"),
        Kind::Oak => ("Foliage", "Main limbs", "Gnarl"),
        Kind::Boxwood => ("Density", "Stems", "Looseness"),
        Kind::Beech => ("Foliage", "Main limbs", "Crookedness"),
        Kind::Hedge => ("Density", "Plants along it", "Looseness"),
        Kind::Peony => ("Petals and leaves", "Stems in the clump", "How open the bloom is"),
        Kind::Hydrangea => ("Leaves", "Flower heads", "Looseness"),
        Kind::Petunia => ("Leaves", "Flowers", "How far it trails"),
        Kind::Reeds => ("Leaves", "Stems", "Sway"),
        Kind::Birch => ("Foliage", "Main limbs", "Crookedness"),
        Kind::Cherry => ("Blossom", "Main limbs", "Crookedness"),
        Kind::Willow => ("Foliage and curtains", "Main limbs", "Crookedness"),
        Kind::DatePalm => ("Leaflet length", "Fronds", "Lean"),
        Kind::ScotsPine => ("Needles", "Main limbs", "Crookedness"),
        Kind::Cypress => ("Density", "", "Looseness"),
        Kind::Yucca => ("Blade width", "Blades", "Bend of the blades"),
        Kind::Daisy | Kind::Daffodil => ("Leaves", "Flowers in the clump", "Unused"),
        Kind::Bed => ("Leaves", "Flowers", "Unevenness"),
        Kind::Sunflower => ("Petal and leaf size", "Flowers in the clump", "Nod of the head"),
        Kind::Tulip => ("Leaf size", "Flowers in the clump", "How open the cup is"),
        Kind::Flower => ("Petals", "", "How open it is"),
        Kind::Saguaro => ("Spines", "Arms", "Droop of the arms"),
        Kind::OrganPipe => ("Spines", "Stems", "Splay"),
        Kind::Barrel => ("Spine length", "Ribs", "Lean"),
        Kind::Candelabra => ("Crown density", "Branches", "How far the branches run out"),
        Kind::PricklyPear => ("Pad size", "Pads", "Sprawl"),
        Kind::Agave => ("Leaf width", "Leaves", "Recurve of the leaves"),
        Kind::Aloe => ("Leaf width", "Leaves", "Spread of the leaves"),
        // (no stage: each mushroom of a troop has its own, see `tree::fungus`; and the porcini's net is gone, too fine to see)
        Kind::FlyAgaric => ("Warts", "How many", ""),
        Kind::Porcini => ("", "How many", ""),
        Kind::Chanterelle => ("Depth of the false gills", "How many", "Waviness of the margin"),
        Kind::Bracket => ("Thickness", "Tiers", "Wavy edges"),
        Kind::Vine => ("Leaves", "Stems from its foot", "How far its stems wander"),
        Kind::Kapok => ("Foliage", "Main limbs", "Crookedness"),
        Kind::Banana => ("Leaf width", "Leaves", "How torn the leaves are"),
        Kind::TreeFern => ("Leaflet length", "Fronds", "How far the fronds arch over"),
        Kind::Bamboo => ("Leaves", "Canes", "Lean of the canes"),
        Kind::Monstera => ("Leaf size", "Leaves", "How deeply the leaves are split"),
        Kind::ElephantEar => ("Leaf size", "Leaves", "How far the leaves hang"),
        Kind::BirdOfParadise => ("Leaf width", "Leaves", "How far the fan opens"),
        Kind::Heliconia => ("Leaf width", "Shoots", "Hanging flowers (over half)"),
        Kind::Hibiscus => ("Leaves", "Flowers", "Looseness"),
        Kind::Orchid => ("Leaf length", "Flowers", "How far the spray arches over"),
        Kind::Liana => ("Leaves", "Hanging stems", "How far the stems hang"),
        Kind::Potted | Kind::Basket | Kind::WindowBox | Kind::Trellis => unreachable!("a plant in a pot has its own controls: see `pot`"),
    };
    let (least, most) = Tree::count_range(kind);
    // (a cypress or a single flower has nothing to count)
    if least < most {
        helped(ui, for_kind(help("tree_count"), kind), |ui| ui.add(Slider::new(&mut s.tree.count, least..=most).text(count)));
    }
    // (a kind with nothing for one to do has no slider for it: a fly agaric's and a porcini's stage, a porcini's fullness)
    if !fullness.is_empty() {
        helped(ui, for_kind(help("tree_fullness"), kind), |ui| ui.add(Slider::new(&mut s.tree.fullness, 0..=100).suffix("%").text(fullness)));
    }
    if !bend.is_empty() {
        helped(ui, for_kind(help("tree_bend"), kind), |ui| ui.add(Slider::new(&mut s.tree.bend, 0..=100).suffix("%").text(bend)));
    }
    // (the trees alone: see `Tree::has_trunk`)
    if Tree::has_trunk(kind) {
        let (least, most) = brickloft_core::tree::GIRTH;
        helped(ui, help("tree_girth"), |ui| ui.add(Slider::new(&mut s.tree.girth, least..=most).suffix("%").text("Trunk width")));
    }
    match kind {
        Kind::Palm => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "Coconuts"));
        }
        Kind::Pine => {
            // a Christmas tree's decorations
            helped(ui, help("pine_star"), |ui| ui.checkbox(&mut s.tree.extras, "Star"));
            helped(ui, help("pine_baubles"), |ui| ui.add(Slider::new(&mut s.tree.baubles, 0..=100).suffix("%").text("Baubles")));
            helped(ui, help("pine_tinsel"), |ui| ui.checkbox(&mut s.tree.tinsel, "Tinsel"));
            if s.tree.tinsel {
                helped(ui, help("pine_hang"), |ui| ui.add(Slider::new(&mut s.tree.hang, brickloft_core::tree::HANG.0..=brickloft_core::tree::HANG.1).suffix("%").text("How far out the tinsel hangs")));
            }
            helped(ui, help("pine_lights"), |ui| {
                ui.label("Lights");
                for (n, name) in ["None", "Lights", "Candles"].into_iter().enumerate() {
                    ui.selectable_value(&mut s.tree.lights, n as u8, name);
                }
            });
            if s.tree.lights > 0 {
                helped(ui, help("pine_shine"), |ui| ui.checkbox(&mut s.tree.shine, "Lights shine in the game"));
            }
        }
        Kind::Cherry => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "Bare (no blossom)"));
            helped(ui, help("cherry_petals"), |ui| ui.checkbox(&mut s.closed, "Fallen petals on the ground"));
        }
        Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow | Kind::ScotsPine | Kind::Kapok => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "Bare (no leaves)"));
        }
        Kind::Banana => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "A bunch of bananas"));
        }
        // (the rest of the jungle's have nothing to tick: a bird of paradise and a heliconia always flower, and a heliconia's bend is how its flowers hang)
        Kind::TreeFern | Kind::Bamboo | Kind::Monstera | Kind::ElephantEar | Kind::BirdOfParadise | Kind::Heliconia | Kind::Hibiscus | Kind::Orchid | Kind::Liana => {}
        Kind::Boxwood | Kind::Hedge => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "Berries"));
        }
        Kind::Reeds => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "Feathery plumes (common reed)"));
        }
        Kind::DatePalm => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "Dates"));
        }
        Kind::Yucca | Kind::Aloe => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "In flower"));
            // the user's Trunk setting (2026-11-18): a Joshua tree or a quiver tree
            helped(ui, for_kind(help("tree_trunk"), kind), |ui| ui.add(Slider::new(&mut s.tree.trunk, 0..=100).suffix("%").text("Trunk")));
        }
        Kind::Saguaro | Kind::PricklyPear => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "Flowers and fruit"));
        }
        Kind::OrganPipe | Kind::Barrel => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "In flower"));
        }
        Kind::Candelabra => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "Flowers and capsules"));
        }
        Kind::Agave => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "In flower, on its mast"));
        }
        Kind::FlyAgaric | Kind::Porcini | Kind::Chanterelle => {}
        Kind::Bracket => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "On a stump of its own"));
        }
        Kind::Vine => {
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, "Small flowers"));
            use brickloft_core::tree::{Climb, CLIMBS};
            let titled = |climb: Climb| match climb {
                Climb::Wall => "A wall",
                Climb::Post => "A post",
            };
            let names = CLIMBS.map(|c| titled(c.0));
            let mut climb = s.tree.climb;
            helped(ui, help("vine_climb"), |ui| {
                ComboBox::from_label("Climbs").selected_text(titled(climb)).show_ui(ui, |ui| {
                    for n in in_order(&names, 0) {
                        ui.selectable_value(&mut climb, CLIMBS[n].0, names[n]);
                    }
                })
                .response
            });
            s.tree.climb = climb;
        }
        Kind::Flower => {
            use brickloft_core::tree::Flower;
            let bloom = &mut s.tree.bloom;
            // (grown into the bloom itself: the form's quarter turns cannot lay it at a slant, and turning its grid turns the grid's other forms)
            helped(ui, help("bloom_tilt"), |ui| ui.add(Slider::new(&mut bloom.tilt, 0..=brickloft_core::tree::MOST_TILT).suffix("°").text("Tilt")));
            helped(ui, help("bloom_turn"), |ui| ui.add(Slider::new(&mut bloom.turn, 0..=359).suffix("°").text("Turn")));
            let cup = match bloom.flower {
                Flower::Rose | Flower::WaterLily => "Sepals under it",
                Flower::Gerbera => "Green bracts under it",
            };
            helped(ui, for_kind(help("tree_extras"), kind), |ui| ui.checkbox(&mut s.tree.extras, cup));
            helped(ui, help("bloom_stem"), |ui| ui.checkbox(&mut bloom.stem, "A short length of stem"));
            helped(ui, help("bloom_fallen"), |ui| ui.checkbox(&mut bloom.fallen, "Fallen petals beside it"));
        }
        Kind::Peony | Kind::Sunflower | Kind::Tulip | Kind::Hydrangea | Kind::Petunia | Kind::Cypress | Kind::Daisy | Kind::Daffodil | Kind::Bed | Kind::Potted | Kind::Basket | Kind::WindowBox | Kind::Trellis => {}
    }
    seed_row(ui, &mut s.tree.seed, help("tree_seed"));
}

/// The Size slider at the top of a plant's settings: the whole plant
/// made larger or smaller at once, every length it has rewritten in step
/// (Height, Spread or Width and Depth, a hedge's line, a trellis's slats),
/// so the sliders under it show the new values. Ratios and counts are
/// left alone. See `brickloft_core::tree::size` for why it is no hidden
/// multiplier, as the user decided (2026-11-19).
///
/// It reads as a percentage of the height the kind starts at: 100% is
/// the plant as it was first made, 200% twice that, whatever Width or
/// Spread has been set to beside it. Two other designs were weighed. A
/// slider that sat at 100% and sprang back after each drag shows a number
/// that means nothing once it is let go. The plant's height in
/// microbricks is what the Height slider under it shows already, and two
/// sliders of one number would read as one setting twice.
///
/// A drag scales from the plant as it was when the drag began, kept in
/// egui's memory for the drag's length, so the values do not creep by
/// rounding frame on frame, and one held at its limit comes back as the
/// drag returns. A setting held at its limit is said under it, for as
/// long as the plant is as that change left it: the slider itself shows
/// the size built, since it is read from the height.
fn plant_size(ui: &mut Ui, s: &mut brickloft_core::spec::Spec, largest: f64) {
    use brickloft_core::tree::{resized, size_of, Held};
    let id = ui.make_persistent_id("plant_size");
    let mut size = size_of(s);
    let response = helped(ui, help("tree_size"), |ui| ui.add(Slider::new(&mut size, 5.0..=1000.0).logarithmic(true).max_decimals(0).suffix("%").clamping(egui::SliderClamping::Never).text("Size")));
    let began: Option<brickloft_core::spec::Spec> = ui.data(|d| d.get_temp(id));
    if !response.dragged() && began.is_some() {
        ui.data_mut(|d| d.remove::<brickloft_core::spec::Spec>(id));
    }
    if response.changed() && size.is_finite() && size > 0.0 {
        // (from the plant as the drag found it, or as it is for a number typed)
        let from = match began.filter(|b| response.dragged() && b.tree.kind == s.tree.kind) {
            Some(from) => from,
            None => {
                if response.dragged() {
                    ui.data_mut(|d| d.insert_temp(id, s.clone()));
                }
                s.clone()
            }
        };
        let (made, held) = resized(&from, size / size_of(&from), largest);
        (s.rise, s.radius, s.stretch, s.tree.pot.slats) = (made.rise, made.radius, made.stretch, made.tree.pot.slats);
        s.points = made.points;
        ui.data_mut(|d| d.insert_temp(id.with("held"), (held, s.rise, s.radius)));
    }
    // what the last change of Size held at a limit, said while the plant is as it left it
    let held: Option<(Vec<Held>, Option<f64>, f64)> = ui.data(|d| d.get_temp(id.with("held")));
    for h in held.filter(|(_, rise, radius)| (*rise, *radius) == (s.rise, s.radius)).map_or(Vec::new(), |h| h.0) {
        told(ui.label(size_held(&h)), help("tree_size"));
    }
}

/// What the panel says of a setting the Size slider held at its limit.
fn size_held(h: &brickloft_core::tree::Held) -> String {
    let (limit, why) = if h.least { ("least", "") } else if h.sliders { ("most", ", as far as Sliders go up to") } else { ("most", "") };
    format!("{} stayed at its {limit}, {}{why}, so the plant is no longer in its own proportions.", h.setting, h.at)
}

/// The kind a change to `category` chooses: the one last used in it
/// (`last` holds the kinds chosen, the latest last), or the first of its
/// list, which is alphabetical.
fn kind_in(last: &[brickloft_core::tree::Kind], category: brickloft_core::tree::Category) -> brickloft_core::tree::Kind {
    let kinds: Vec<brickloft_core::tree::Kind> = category.kinds().collect();
    let titles: Vec<&str> = kinds.iter().map(|k| plant_title(*k)).collect();
    last.iter().rev().copied().find(|k| k.plant().category == category).unwrap_or(kinds[in_order(&titles, 0)[0]])
}

/// The controls of a plant in a pot (the Potted category): its box, the
/// pot and the plant in it, or a trellis's lattice and climber. They were
/// a piece of furniture's settings until 2026-11-18, and read as they did
/// there; the plant may now be None, for a bare pot.
fn pot(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::furniture::{CLIMBERS, PLANTS};
    use brickloft_core::tree::{Kind, BARE, MOST_POT_HEIGHT, MOST_SLATS};
    let s = &mut state.spec;
    let kind = s.tree.kind;
    // (its height is the slider `tree` draws above this, which every plant
    // has: a second one here, also called Height and setting the same
    // thing, was shown twice for every plant in a pot until 2026-11-19)
    // (its depth is the form's radius, as a hedge's thickness is, and its
    // width a stretch of it; a hanging basket's are its two widths, its bowl
    // as wide each way as its box, so they are called so)
    let basket = kind == Kind::Basket;
    let (across, front) = if basket { ("Width, side to side", "Width, front to back") } else { ("Width", "Depth") };
    let mut deep = 2.0 * s.radius;
    if helped(ui, help("pot_depth"), |ui| ui.add(Slider::new(&mut deep, 2.0..=largest.max(2.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text(front))).changed() {
        let wide = 2.0 * s.radius * s.stretch.x;
        s.radius = (deep / 2.0).max(1.0);
        s.stretch.x = wide / (2.0 * s.radius);
    }
    let mut wide = (2.0 * s.radius * s.stretch.x).round();
    if helped(ui, help("pot_width"), |ui| ui.add(Slider::new(&mut wide, 2.0..=largest.max(2.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text(across))).changed() {
        s.stretch.x = wide / (2.0 * s.radius);
    }
    // (a box too small for its kind is built as something plainer, which is said: see `brickloft_core::tree::too_small`)
    let sides = [(2.0 * s.radius * s.stretch.x).round(), (2.0 * s.radius).round(), s.rise.unwrap_or(brickloft_core::tree::Tree::usual_size(kind).0).round()];
    if let Some(why) = brickloft_core::tree::too_small(kind, sides) {
        told(ui.label(why), help("pot_width"));
    }
    // (what is built: each setting left to the seed as the seed picks it, shown beside Random)
    let built = s.tree.pot.picked(kind, s.tree.seed, s.wedges);
    let p = &mut s.tree.pot;
    // A drop-down of `names`, the first the seed's pick, setting `value`
    // to its place. Random shows what the seed picked beside it ("Random:
    // Diamond"), so the list says what was built: it said Random alone,
    // and Another, which changes the pick, seemed to change nothing in it.
    // A choice that is built as another (a diamond lattice with sloped
    // bricks off) shows the one built, and a line under it says why.
    let listed = |ui: &mut Ui, label: &str, about: &str, names: &[&str], value: &mut i32, built: i32| {
        let mut at = (*value).clamp(0, names.len() as i32 - 1) as usize;
        let built = (1..names.len() as i32).contains(&built).then_some(built as usize);
        let shown = match built {
            Some(b) if at == 0 => format!("{}: {}", names[0], names[b]),
            Some(b) => names[b].to_string(),
            None => names[at].to_string(),
        };
        helped(ui, about, |ui| {
            ComboBox::from_label(label).selected_text(shown).show_ui(ui, |ui| {
                for n in in_order(names, 0) {
                    ui.selectable_value(&mut at, n, names[n]);
                }
            })
            .response
        });
        *value = at as i32;
    };
    if kind == Kind::Trellis {
        listed(ui, "Lattice", help("pot_lattice"), &["Random", "Square", "Diamond", "Arched"], &mut p.lattice, built.lattice);
        // (a diamond lattice is laid in sloped bricks: with them off it is built square, which the list shows, and this says why; the choice is kept for when they are on)
        if p.lattice == 2 && built.lattice == 1 {
            told(ui.label("A diamond lattice is laid in sloped bricks, and Use ramps and corner pieces is off: it is built square."), help("pot_lattice"));
        }
        helped(ui, help("pot_slats"), |ui| ui.add(Slider::new(&mut p.slats, 0..=MOST_SLATS).custom_formatter(|n, _| if n == 0.0 { "as its width has it".into() } else { format!("{n}") }).text("Microbricks between slats")));
        let climbers: Vec<&str> = std::iter::once("Random").chain(CLIMBERS).collect();
        listed(ui, "Climber", help("pot_climber"), &climbers, &mut p.climber, built.climber);
        helped(ui, help("pot_cover"), |ui| ui.add(Slider::new(&mut p.cover, 0..=100).suffix("%").text("Coverage")));
    } else {
        if kind == Kind::Potted {
            listed(ui, "Pot", help("pot_shape"), &["Random", "Terracotta", "Glazed", "Square planter", "Tall planter"], &mut p.shape, built.shape);
        }
        // (None, a bare pot, is kept as `BARE` and listed after Random: one place past the plants)
        let plants: Vec<&str> = ["Random"].into_iter().chain(PLANTS.iter().map(|p| p.1)).chain(["None"]).collect();
        let mut at = if p.plant == BARE { plants.len() as i32 - 1 } else { p.plant };
        listed(ui, "Plant", help("pot_plant"), &plants, &mut at, built.plant);
        p.plant = if at == plants.len() as i32 - 1 { BARE } else { at };
        if kind != Kind::Basket {
            helped(ui, help("pot_height"), |ui| ui.add(Slider::new(&mut p.height, 0..=MOST_POT_HEIGHT).text("Pot height, in tenths of the whole")));
        }
    }
    // (see `brz::stuff_of`)
    helped(ui, help("leaves_passable"), |ui| ui.checkbox(&mut s.tube, "Leaves can be walked through in the game"));
    let seed_before = s.tree.seed;
    seed_row(ui, &mut s.tree.seed, help("tree_seed"));
    if kind == Kind::Trellis && s.tree.seed != seed_before {
        another_trellis(state);
    }
}

/// A trellis of the seed it has just been given, by Another or typed:
/// its own settings as the seed gives them (see
/// `brickloft_core::tree::Pot::another_trellis`), and its colours too,
/// unless they are the player's own, as furniture's go with its seed.
/// The lists and sliders read the settings each frame, so they show the
/// new trellis at once. Its colours are any of the pots' named sets, and
/// not only the one the last seed picked as furniture's are, because a
/// trellis starts in the first set and not in its seed's.
fn another_trellis(state: &mut State) {
    let s = &mut state.spec;
    s.tree.pot = s.tree.pot.another_trellis(s.tree.seed);
    let sets = crate::paint::palettes("trellis");
    let named = state.paint.mode == Mode::Pattern && sets.iter().any(|set| state.paint.colours == *set);
    if let (true, Some(piece)) = (named, s.tree.pot.furniture(s.tree.kind, s.tree.seed, s.tube)) {
        state.paint.colours = crate::paint::furniture_paint(&piece);
        state.scene += 1;
    }
}

/// The controls of a lawn: its colours, its blades, its water and ground,
/// the brush, and Randomize. Its settings are its own
/// (`brickloft_core::grass::Grass`); they were a plant's, kept in fields
/// meant for other things, until the lawn became the Landscape form.
fn landscape(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::grass::{LEAST_HEIGHT, LEAST_SLOPE, MOST_CLIFFS, MOST_SLOPE, MOST_WATER, USUAL_SIZE};
    // How its ground is dressed (the user, 2026-11-20): blades, or the
    // game's studded plates and ramps on the stud grid. A drop-down of its
    // own at the top, since it changes what much of the panel under it
    // means. Only the two the user has asked for; the hybrids are read
    // from a save or the MCP and drawn as such, and shown here by name.
    let was = state.spec.grass.style;
    let mut style = was;
    helped(ui, help("grass_style"), |ui| {
        ComboBox::from_label("Style").selected_text(style.title()).show_ui(ui, |ui| {
            for each in brickloft_core::grass::style::OFFERED {
                ui.selectable_value(&mut style, each, each.title());
            }
        })
    });
    if style != was {
        state.spec.grass.style = style;
        // (onto the world's studs, so that its plates line up with studded bricks beside it: see `state::on_studs`)
        state.place = state.on_studs(state.place);
        state.scene += 1;
    }
    if let Some(note) = state.studs_note() {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("grass_style"));
    }
    // (No list of the ground's colour sets: the Climate list sets them,
    // further down, with the plants, as the user asked, 2026-11-20. The
    // colours are still changed by hand in the palette.)
    // (why the ground is not as deep as the brush dug it, said under Max depth: see `State::depth_note`)
    let held = state.depth_note();
    let s = &mut state.spec;
    // (the blades' own controls only where there are blades: Studded plates has none, and its plants are set by Randomize)
    let bladed = s.grass.style.bladed();
    let mut height = s.rise.unwrap_or(USUAL_SIZE.0);
    if bladed && helped(ui, help("grass_blades"), |ui| ui.add(Slider::new(&mut height, LEAST_HEIGHT..=largest.max(LEAST_HEIGHT)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text("Blade length"))).changed() {
        s.rise = Some(height);
    }
    // (No reach to each side: a landscape is the area inside its dots, the
    // user, 2026-11-19, who found that lowering the ground grew it past
    // what the reach said, and the reach no use to set by hand. How curvy
    // its edge is, in place of the ticks for a closed outline and sharp
    // corners, which said nothing of a landscape that it is not always.)
    let g = &mut s.grass;
    helped(ui, help("grass_curvy"), |ui| ui.add(Slider::new(&mut g.curvy, 0..=100).suffix("%").text("Curviness")));
    helped(ui, help("grass_water"), |ui| ui.add(Slider::new(&mut g.water, 0..=MOST_WATER).text("Water stands this far below it")));
    // (a pond is a hollow pushed down deeper than the water stands: see `brickloft_core::grass`)
    helped(ui, help("grass_reeds"), |ui| ui.add(Slider::new(&mut g.reeds, 0..=10).text("Reeds round the water")));
    helped(ui, help("grass_levels"), |ui| ui.checkbox(&mut g.raised, "Raised ponds, with streams and waterfalls"));
    helped(ui, help("grass_cliffs"), |ui| ui.add(Slider::new(&mut g.cliffs, 0..=MOST_CLIFFS).text("Cliffs")));
    // (the user, 2026-11-19: a mound was an even staircase; rough, its flanks are terraces and lumps, see `brickloft_core::grass::roughened`)
    helped(ui, help("grass_rough"), |ui| ui.add(Slider::new(&mut g.rough, 0..=100).suffix("%").text("Roughness")));
    // (the user's request of 2026-11-18: a landscape's edge sloped down to the ground, so that it does not hover; the slider only while it slopes, as it means nothing otherwise)
    // (the user, 2026-11-19: a floating island, its underside of rock in place of the slope at its edge, and floating on purpose)
    helped(ui, help("grass_island"), |ui| ui.checkbox(&mut g.island, "Floating island"));
    if g.island {
        let (least, most, _) = brickloft_core::grass::PROTRUDE;
        helped(ui, help("grass_protrude"), |ui| ui.add(Slider::new(&mut g.protrude, least..=most).suffix("%").text("Protrusion")));
    } else {
        helped(ui, help("grass_edge"), |ui| ui.checkbox(&mut g.edge, "Slope down to the ground at the edges"));
        if g.edge {
            // (to near vertical, on a scale that gives the gentle grades their room: above 100%, 45 degrees, a player cannot walk up it)
            helped(ui, help("grass_slope"), |ui| ui.add(Slider::new(&mut g.slope, LEAST_SLOPE..=MOST_SLOPE).logarithmic(true).suffix("%").text("Edge slope")));
        }
    }
    // (the user, 2026-11-19: digging grows the landscape outward by its bank, and this holds how far)
    let (least, most, _) = brickloft_core::grass::DEPTH;
    helped(ui, help("grass_depth"), |ui| ui.add(Slider::new(&mut g.depth, least..=most).text("Max depth")));
    if let Some(note) = &held {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("grass_depth"));
    }
    brush(ui, &mut state.brush, &mut state.touched, s, largest);
    let g = &mut s.grass;
    // (see `brz::stuff_of`)
    helped(ui, help("grass_frozen"), |ui| ui.checkbox(&mut g.frozen, "Frozen pond (ice to stand on)"));
    if bladed {
        helped(ui, help("grass_passable"), |ui| ui.checkbox(&mut g.passable, "Blades can be walked through in the game"));
    }
    ui.label("Drag its yellow dots to lay it out: they are its edge.");
    let g = &mut s.grass;
    if bladed {
        helped(ui, help("grass_thick"), |ui| ui.add(Slider::new(&mut g.thick, 0..=100).suffix("%").text("How thick it grows")));
        helped(ui, help("grass_lean"), |ui| ui.add(Slider::new(&mut g.lean, 0..=100).suffix("%").text("Lean")));
    }
    seed_row(ui, &mut g.seed, help("grass_seed"));
    // A landscape from one press: beside the seed's Another, which goes
    // on meaning other blades on the same ground. Each press is the next
    // landscape, so pressing again is how to see another. How thickly it
    // plants and which landscape it made are saved with the lawn.
    // What it plants (the user, 2026-11-19): a climate, each with its own
    // kinds, and how thickly each group grows, in place of one Foliage
    // density, which a lawn saved with one gives all four.
    let was = state.spec.grass.climate;
    let mut climate = was;
    helped(ui, help("grass_climate"), |ui| {
        ComboBox::from_label("Climate").selected_text(climate.title()).show_ui(ui, |ui| {
            for (each, _) in brickloft_core::grass::land::CLIMATES {
                ui.selectable_value(&mut climate, each, each.title());
            }
        })
    });
    if climate != was {
        state.set_climate(climate);
    }
    if let Some((_, note)) = state.climate_note.as_ref().filter(|(said, _)| *said == state.spec.grass.climate) {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("grass_climate"));
    }
    let g = &mut state.spec.grass;
    helped(ui, help("grass_foliage"), |ui| ui.add(Slider::new(&mut g.foliage, 0..=100).suffix("%").text("Trees")));
    helped(ui, help("grass_bushes"), |ui| ui.add(Slider::new(&mut g.bushes, 0..=100).suffix("%").text("Bushes")));
    helped(ui, help("grass_flowers"), |ui| ui.add(Slider::new(&mut g.flowers, 0..=100).suffix("%").text("Flowers")));
    helped(ui, help("grass_fungi"), |ui| ui.add(Slider::new(&mut g.fungi, 0..=100).suffix("%").text("Fungi")));
    // (the user, 2026-11-19: wider rivers and larger ponds. River width widens the streams of raised ponds at once, and Randomize's river when it next makes one)
    let g = &mut state.spec.grass;
    let (least, most, _) = brickloft_core::grass::RIVER;
    helped(ui, help("grass_river"), |ui| ui.add(Slider::new(&mut g.river, least..=most).suffix("%").text("River width")));
    // (a plated style's rivers a stud wide at the least: a narrower width asked for is set to it, and why is said under the slider)
    if let Some(note) = crate::state::plates_river(g) {
        state.river_note = Some((state.spec.grass.river, note));
    }
    if let Some(note) = state.river_note().map(str::to_string) {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("grass_river"));
    }
    let g = &mut state.spec.grass;
    helped(ui, help("grass_pond"), |ui| ui.add(Slider::new(&mut g.pond, least..=most).suffix("%").text("Pond size")));
    // (the user, 2026-11-19: one tick for every plant the landscape sets, apart from each Plant form's own; the plants already set follow it)
    if helped(ui, help("grass_soft"), |ui| ui.checkbox(&mut g.soft, "Leaves can be walked through in the game")).changed() {
        state.soften_plants();
    }
    let mut pressed = false;
    ui.horizontal(|ui| {
        pressed = helped(ui, help("grass_randomize"), |ui| ui.button("Randomize")).clicked();
        if state.spec.grass.landscape > 0 {
            ui.label(format!("Landscape {}", state.spec.grass.landscape));
        }
        let waiting = state.owed();
        if waiting > 0 {
            ui.label(format!("({waiting} plants still to build)"));
        }
    });
    if pressed {
        match state.randomize_lawn(state.spec.grass.landscape + 1, state.spec.grass.foliage) {
            Ok(made) => {
                let fall = made.fall.map_or("no room for a waterfall".to_string(), |tall| format!("a waterfall {tall} high, facing {} degrees", state.spec.grass.facing));
                state.toast = Some((format!("Landscape {}: {} ponds, {fall}, {} plants", made.seed, made.ponds, made.plants.len()), None));
            }
            Err(why) => state.toast = Some((why, None)),
        }
    }
}

/// The controls of a piece of furniture: its kind, its colours, its
/// three sizes, and the settings of its kind.
fn furniture(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::furniture::{settings, Field, Kind, GROUPS, KINDS, LEAST_BAY, LEAST_SPACING, MOST_BOARD, MOST_PLINTH, MOST_SHELVES};
    let titled = |kind: Kind| GROUPS.iter().flat_map(|group| group.1.iter()).find(|k| k.0 == kind).map_or("", |k| k.1);
    let before = state.spec.furniture.kind;
    let mut kind = before;
    // (in groups, each under its name: twenty kinds in one run were a list to read through)
    // (The groups in alphabetical order, and the kinds of each group: the
    // user asked on 2026-11-18 that every drop-down be alphabetical, the
    // furniture's groups among them.)
    let groups: Vec<&str> = GROUPS.iter().map(|g| g.0).collect();
    helped(ui, help("furniture_kind"), |ui| {
        ComboBox::from_label("Kind").selected_text(titled(kind)).height(420.0).show_ui(ui, |ui| {
            for (group, kinds) in in_order(&groups, 0).into_iter().map(|g| GROUPS[g]) {
                ui.label(egui::RichText::new(group).weak());
                let names: Vec<&str> = kinds.iter().map(|(_, name)| *name).collect();
                for n in in_order(&names, 0) {
                    ui.selectable_value(&mut kind, kinds[n].0, kinds[n].1);
                }
            }
        })
        .response
    });
    if kind != before {
        state.usual_furniture(kind);
    }
    let named = KINDS[kind as usize].1;
    // (whether it is still in the colours its seed picked: if so, another seed picks again, below)
    let seed_before = state.spec.furniture.seed;
    let picked_before = state.paint.mode == Mode::Pattern && state.paint.colours == crate::paint::furniture_paint(&state.spec.furniture);
    let colours = state.spec.furniture.colours();
    let (sets, names) = (crate::paint::palettes(colours), crate::paint::furniture_palette_names(colours));
    if named_sets(ui, &mut state.paint, &sets, names, help("furniture_colours")).is_some() {
        // (drawn again now: see the same lines of `tree`)
        state.scene += 1;
    }
    // (why a setting was set to what is built, where it could not be built as chosen: see `State::settle_orders`)
    let fallback = state.fallback_note().map(str::to_string);
    let s = &mut state.spec;
    // Its three sizes in microbricks, as a cube's are shown and for a
    // cube's reason (see `Menu::Cube` above). The width and the depth change
    // about its middle. The height changes at its top: a bookcase stands
    // on a floor, and made taller about its middle it would sink into it.
    let snapped = s.snapped();
    if let Some(&middle) = snapped.points.first() {
        let sides = brickloft_core::spec::cube_sides(&snapped, middle);
        for (axis, name) in [(0, "Width"), (1, "Depth"), (2, "Height")] {
            let (low, high) = sides[axis];
            let before = high - low;
            let mut size = before;
            helped(ui, help("furniture_size"), |ui| ui.add(Slider::new(&mut size, 1.0..=(2.0 * largest).max(1.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text(name)));
            if size != before && size.is_finite() {
                let size = size.round().clamp(1.0, 2.0 * brickloft_core::spec::MAX_SPAN);
                s.radius = snapped.radius;
                s.stretch[axis] = size / 2.0 / snapped.radius;
                if axis == 2 {
                    s.points[0] = middle;
                    s.points[0].z = low + size / 2.0;
                }
            }
        }
    }
    let f = &mut s.furniture;
    if kind == Kind::Bookcase {
        helped(ui, help("furniture_board"), |ui| ui.add(Slider::new(&mut f.board, 1..=MOST_BOARD).text("Board thickness")));
        // (0 is no number at all: as many as the height has room for)
        helped(ui, help("furniture_shelves"), |ui| ui.add(Slider::new(&mut f.shelves, 0..=MOST_SHELVES).custom_formatter(|n, _| if n == 0.0 { "by spacing".into() } else { format!("{n}") }).text("Shelves")));
        if f.shelves == 0 {
            helped(ui, help("furniture_spacing"), |ui| ui.add(Slider::new(&mut f.spacing, LEAST_SPACING..=(largest as i32).clamp(LEAST_SPACING + 1, brickloft_core::furniture::MOST_SPACING)).logarithmic(true).text("Shelf spacing")));
        }
        let mut divided = f.bay > 0;
        if helped(ui, help("furniture_divided"), |ui| ui.checkbox(&mut divided, "Uprights where it is wide")).changed() {
            f.bay = if divided { brickloft_core::furniture::Furniture::of(kind).bay } else { 0 };
        }
        if f.bay > 0 {
            helped(ui, help("furniture_bay"), |ui| ui.add(Slider::new(&mut f.bay, LEAST_BAY..=(largest as i32).clamp(LEAST_BAY + 1, brickloft_core::furniture::MOST_BAY)).logarithmic(true).text("Widest bay")));
        }
        helped(ui, help("furniture_plinth"), |ui| ui.add(Slider::new(&mut f.plinth, 0..=MOST_PLINTH).text("Plinth height")));
        helped(ui, help("furniture_back"), |ui| ui.checkbox(&mut f.back, "Back panel"));
        helped(ui, help("furniture_moulding"), |ui| ui.checkbox(&mut f.moulding, "Cornice and skirting"));
        helped(ui, help("furniture_books"), |ui| ui.add(Slider::new(&mut f.books, 0..=100).suffix("%").text("Books")));
    }
    // The settings of its kind, which the furniture itself lists (see
    // `brickloft_core::furniture::settings`): each kind has two or three,
    // under its own names, and one list of them serves this panel and the
    // text another program sends.
    for setting in settings(kind) {
        match setting.field {
            Field::Count => {
                helped(ui, for_name(help("furniture_count"), named), |ui| ui.add(Slider::new(&mut f.count, 0..=setting.most).custom_formatter(|n, _| if n == 0.0 { "by its size".into() } else { format!("{n}") }).text(setting.label)));
            }
            Field::Choice | Field::Second => {
                let (value, text) = if setting.field == Field::Choice { (&mut f.choice, help("furniture_choice")) } else { (&mut f.second, help("furniture_second")) };
                // The first choice is the seed's pick, Random by whatever
                // name, and stays first. The rest are by name, but for a
                // number of things (a bed's one or two pillows), which count up.
                let counted = matches!((kind, setting.field), (Kind::Bed, Field::Second));
                let order: Vec<usize> = if counted { (0..setting.choices.len()).collect() } else { in_order(setting.choices, 1) };
                helped(ui, for_name(text, named), |ui| {
                    ComboBox::from_label(setting.label).selected_text(setting.choices[(*value).clamp(0, setting.most) as usize]).show_ui(ui, |ui| {
                        for n in order {
                            ui.selectable_value(value, n as i32, setting.choices[n]);
                        }
                    })
                    .response
                });
            }
            Field::Extra => {
                helped(ui, for_name(help("furniture_extra"), named), |ui| ui.checkbox(&mut f.extra, setting.label));
            }
            Field::Shine => {
                helped(ui, help("furniture_shine"), |ui| ui.checkbox(&mut f.shine, setting.label));
            }
            Field::Span => {
                helped(ui, for_name(help("furniture_span"), named), |ui| ui.add(Slider::new(&mut f.span, brickloft_core::furniture::LEAST_SPAN..=setting.most).text(setting.label)));
            }
            Field::Bevel => {
                helped(ui, for_name(help("furniture_bevel"), named), |ui| ui.checkbox(&mut f.bevel, setting.label));
                // (said under the tick it unticked)
                if let Some(note) = &fallback {
                    told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("ramps_and_corners"));
                }
            }
        }
    }
    seed_row(ui, &mut f.seed, for_name(help("furniture_seed"), named));
    // The colours the seed picked go with it when the seed is changed.
    // Colours a player has chosen or made their own are left alone.
    if picked_before && state.spec.furniture.seed != seed_before {
        state.paint.colours = crate::paint::furniture_paint(&state.spec.furniture).to_vec();
        state.scene += 1;
    }
    if kind != Kind::Bookcase && helped(ui, help("furniture_match"), |ui| ui.button("Make all the furniture match this")).clicked() {
        state.match_furniture();
    }
}

/// The brush grass's ground is shaped with, and the touch last made with it.
///
/// A touch is a point added to the form, so it is undone, saved and
/// copied as any added point is. A brush dragged over the ground, as in
/// a game with terrain, was the other way to do it, and was not taken:
/// the ground it leaves would have to be kept as a grid of heights in
/// the form, where everything a form keeps now is a few numbers a person
/// can read and change, and a stroke would be hundreds of them. Touches
/// with a wide range do what strokes do, one at a time.
fn brush(ui: &mut Ui, brush: &mut crate::state::Brush, touched: &mut Option<usize>, s: &mut brickloft_core::spec::Spec, largest: f64) {
    use crate::state::{Action, Brush, SHARP};
    ui.label("Shape the ground: Alt + click on the grass and, with the button still down, drag up to raise the ground there or down to lower it. Then hold Ctrl as well to paint a stroke of touches at that height as you move. The settings here are for touches still to be made. Drag a touch's orange dot up or down to change it, and Alt + right-click takes it off.");
    let named = |action: Action| match action {
        Action::Elevation => "Elevation",
        Action::Flatten => "Flatten",
    };
    // the touch being changed, if there is one: the sliders show it, and change it and the brush together
    let touch = touched.filter(|i| *i < s.pulls.len());
    if let Some(i) = touch {
        let by = s.pulls[i].1;
        (brush.range, brush.action, brush.sharp) = (if by.x > 0.0 { by.x } else { brush.range }, if Brush::flattens(by) { Action::Flatten } else { Action::Elevation }, by.y >= SHARP);
    }
    let was = *brush;
    helped(ui, help("grass_action"), |ui| {
        ComboBox::from_label("Brush").selected_text(named(brush.action)).show_ui(ui, |ui| {
            let actions = [Action::Elevation, Action::Flatten];
            for n in in_order(&actions.map(named), 0) {
                ui.selectable_value(&mut brush.action, actions[n], named(actions[n]));
            }
        })
        .response
    });
    helped(ui, help("grass_range"), |ui| ui.add(Slider::new(&mut brush.range, brickloft_core::tree::LEAST_RANGE..=largest.min(200.0)).logarithmic(true).step_by(1.0).text("Range")));
    // A touch already made has its height or level here. A new one has
    // none to set: Elevation's is how far the mouse is dragged, and
    // Flatten's the height of the ground where it is clicked. (There was
    // an Intensity slider for the pushes up and down, set before the
    // click. With one Elevation mode the drag says how far, and which
    // way, so the slider went.)
    let mut level = touch.map_or(0.0, |i| s.pulls[i].1.z);
    if touch.is_some() {
        let most = largest.min(100.0);
        match brush.action {
            Action::Flatten => helped(ui, help("grass_level"), |ui| ui.add(Slider::new(&mut level, 0.0..=most).step_by(0.5).text("Level"))),
            Action::Elevation => helped(ui, help("grass_height"), |ui| ui.add(Slider::new(&mut level, -most..=most).step_by(0.5).text("Height"))),
        };
    }
    // (A sharp edge is what makes a cliff under a level top: the easing
    // brush is steepest half way out, `pi * height / (2 * range)`, which
    // passes 45 degrees only where the height is two thirds of the range.)
    helped(ui, help("grass_sharp"), |ui| ui.checkbox(&mut brush.sharp, "Sharp edge (a table or a pit with steep sides)"));
    if let Some(i) = touch {
        let was_level = s.pulls[i].1.z;
        if *brush != was || level != was_level {
            // (made a flattening touch, it flattens to the height it had raised the ground to, or to the floor if it had lowered it)
            s.pulls[i].1 = brush.touch(if brush.action == Action::Flatten { level.max(0.0) } else { level });
        }
        ui.horizontal(|ui| {
            ui.label(format!("Changing touch {} of {}.", i + 1, s.pulls.len()));
            if ui.button("Next").clicked() {
                *touched = Some((i + 1) % s.pulls.len());
            }
            if ui.button("Done").clicked() {
                *touched = None;
            }
        });
    } else if !s.pulls.is_empty() && ui.button("Change a touch already made").clicked() {
        *touched = Some(s.pulls.len() - 1);
    }
}

/// One colour of a form: a button that opens the colour wheel when
/// clicked, and a menu to copy the colour or paste one when right-clicked.
///
/// The wheel edits the alpha too, as a blend and no more (egui's
/// `Alpha::OnlyBlend`): the user asked for colours with alpha, 2026-11-18,
/// and the game has see-through glass and no additive colour, which
/// `BlendOrAdditive` would offer. It edits an `Hsva` made from the colour
/// and not egui's `Color32`, which holds the colour multiplied by its
/// alpha: at an alpha of 0 the colour would be lost, and at 51, a pane's,
/// each part kept to a fifth of its steps. The colour is written back only
/// when the wheel changes it, so drawing the button does not round it
/// afresh each frame; and the `Hsva` it was last changed to is kept, so
/// that a grey keeps the hue it was dragged from, as egui's own buttons
/// keep it in their cache.
/// https://docs.rs/egui/latest/egui/widgets/color_picker/enum.Alpha.html
///
/// The menu has an id of its own. egui gives the wheel the id of the
/// button with "popup" added, and a context menu takes the same one by
/// default (`Popup::default_response_id`, egui 0.34), so the two were one
/// pop-up to egui: the menu, not opened by a right click, closed it again
/// in the frame the wheel opened, and the wheel shut as soon as it was
/// clicked open (the user, 2026-11-18).
/// https://docs.rs/egui/latest/egui/containers/popup/struct.Popup.html#method.id
pub(crate) fn colour_button(ui: &mut Ui, colour: &mut crate::paint::Rgba) -> egui::Response {
    use egui::ecolor::Hsva;
    use egui::widgets::color_picker::{color_edit_button_hsva, Alpha};
    let copied = egui::Id::new("copied colour");
    let last = egui::Id::new("colour last edited");
    let kept: Option<(crate::paint::Rgba, Hsva)> = ui.data(|data| data.get_temp(last));
    let mut hsva = kept.filter(|k| k.0 == *colour).map_or_else(|| Hsva::from_srgba_unmultiplied(*colour), |k| k.1);
    let button = color_edit_button_hsva(ui, &mut hsva, Alpha::OnlyBlend);
    if button.changed() {
        *colour = hsva.to_srgba_unmultiplied();
        ui.data_mut(|data| data.insert_temp(last, (*colour, hsva)));
    }
    egui::Popup::context_menu(&button).id(button.id.with("copy or paste")).show(|ui| {
        if ui.button("Copy colour").clicked() {
            ui.data_mut(|data| data.insert_temp(copied, *colour));
            ui.close();
        }
        let held: Option<crate::paint::Rgba> = ui.data(|data| data.get_temp(copied));
        if ui.add_enabled(held.is_some(), egui::Button::new("Paste colour")).clicked() {
            *colour = held.unwrap_or(*colour);
            ui.close();
        }
    });
    button
}

/// How the form being edited is coloured.
fn colours(ui: &mut Ui, state: &mut State) {
    let before = state.paint.clone();
    // (a plant's colours go up it: see below)
    let plant = state.form == Menu::Plant;
    let paint = &mut state.paint;
    let name = MODES.iter().find(|m| m.0 == paint.mode).map_or("", |m| m.1);
    helped(ui, help("colour_mode"), |ui| {
        ComboBox::from_label("Colour").selected_text(name).show_ui(ui, |ui| {
            for n in in_order(&MODES.map(|(_, name)| name), 0) {
                ui.selectable_value(&mut paint.mode, MODES[n].0, MODES[n].1);
            }
        })
            .response
    });
    {
        // one colour for a solid; up to four to blend or stripe between; one for each feature of a pattern
        let most = match paint.mode {
            Mode::Solid => 1,
            Mode::Pattern => crate::paint::MOST_COLOURS,
            _ => 4,
        };
        // (A form that had a pattern's eight colours and is set to blend or stripes keeps the first four: the rest would be blended through and could not be seen or changed here.)
        // (One colour shows the first and keeps the rest, for when the form is set back.)
        if most > 1 {
            paint.colours.truncate(most);
        }
        // A colour is made the same as another by copying one and pasting
        // it on the other, from the menu a right click on either opens.
        // The copied colour is kept in the panel's own memory and not on
        // the system clipboard, which holds the last prefab copied.
        ui.horizontal_wrapped(|ui| {
            for colour in paint.colours.iter_mut().take(most) {
                colour_button(ui, colour);
            }
            if most > 1 && paint.colours.len() < most && told(ui.small_button("+"), help("colour_more")).clicked() {
                paint.colours.push(crate::paint::opaque([230, 230, 230]));
            }
            if most > 1 && paint.colours.len() > 2 && told(ui.small_button("-"), help("colour_fewer")).clicked() {
                paint.colours.pop();
            }
            hint(ui, help("colours"));
        });
        // Only for a blend or stripes, which run some way: a pattern's
        // colours are its parts', and the list was shown for them too,
        // where it did nothing. A plant's blend or stripes run up it, the
        // one way that suits a thing that grows, so it has no list either.
        if plant {
            paint.axis = 2;
        }
        if matches!(paint.mode, Mode::Blend | Mode::Stripes) && !plant {
            helped(ui, help("colour_runs_along"), |ui| {
                let axes = ["X", "Y", "Z (up)"];
                ComboBox::from_label("Runs along").selected_text(axes[paint.axis.min(2)]).show_ui(ui, |ui| {
                    for i in in_order(&axes, 0) {
                        ui.selectable_value(&mut paint.axis, i, axes[i]);
                    }
                })
                    .response
            });
        }
        if paint.mode == Mode::Stripes {
            helped(ui, help("stripe_width"), |ui| ui.add(Slider::new(&mut paint.width, 1..=24).text("Stripe width")));
        }
        ui.label("Each brick is one colour.");
}
    if state.paint != before {
        state.scene += 1;
    }
}

/// A saved form being dragged from the list.
#[derive(Clone)]
struct Dragged {
    folder: String,
    name: String,
}

/// Open a save: its forms added to the workspace, as a paste adds them, or
/// put in place of the whole workspace.
fn open_saved(state: &mut State, folder: &str, name: &str, add: bool) {
    state.store_note = match crate::store::load(folder, name) {
        Ok(forms) if add => {
            state.record();
            state.paste(forms);
            format!("Added {name} to the workspace")
        }
        Ok(forms) => {
            state.open(forms);
            state.save_name = name.to_string();
            format!("Opened {name}")
        }
        Err(e) => format!("Could not open {name}: {e}"),
    };
}

/// If a saved form was let go of over the view this frame, add it to the workspace.
fn dropped_form(ui: &mut Ui, state: &mut State) {
    let (released, pointer) = ui.input(|i| (i.pointer.any_released(), i.pointer.interact_pos()));
    if !released {
        return;
    }
    // taken whether or not it lands on the view, so that it is not left
    // hanging on the pointer; and only if it is a saved form.
    // `take_payload` empties the one slot egui has for what is carried
    // before it looks at its type, so taken blind it threw away a brick
    // carried from the palette, which this runs before: no brick dropped
    // on the view was ever placed (the user, 2026-11-18).
    // https://docs.rs/egui/0.34.3/egui/struct.DragAndDrop.html#method.take_payload
    if !egui::DragAndDrop::has_payload_of_type::<Dragged>(ui.ctx()) {
        return;
    }
    if let Some(dragged) = egui::DragAndDrop::take_payload::<Dragged>(ui.ctx()) {
        if pointer.is_some_and(|p| p.x > state.panel_right) {
            open_saved(state, &dragged.folder, &dragged.name, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_plants_settings_are_explained_for_the_kind_it_is() {
        use brickloft_core::tree::{Kind, KINDS};
        // each kind has a line of its own for what every plant has, and is told nothing of another kind
        // (but the plants in pots, which have settings of their own: see `pot`)
        // (and the climbing vine, which is in Potted but grown as a plant is, with a plant's settings)
        for (kind, name) in KINDS.into_iter().filter(|(kind, _)| kind.plant().category != brickloft_core::tree::Category::Potted || *kind == Kind::Vine) {
            for about in [help("tree_count"), help("tree_fullness"), help("tree_bend"), help("tree_spread")] {
                let said = for_kind(about, kind);
                assert!(said != about && !said.contains('\n') && !said.contains(": "), "{name}: {said:?}");
            }
        }
        assert_eq!(for_kind(help("tree_count"), Kind::Pine), "How many tiers of boughs the tree has.");
        assert_eq!(for_kind(help("tree_count"), Kind::ScotsPine), "How many main limbs leave its stem.");
        assert_eq!(for_kind(help("tree_bend"), Kind::DatePalm), "How far its trunk leans.");
        // an extra only for the kinds that have one, each its own
        assert!(for_kind(help("tree_extras"), Kind::Palm).contains("coconuts") && for_kind(help("tree_extras"), Kind::Cherry).contains("blossom"));
        // every name in the lists is a kind, so that none is written for a plant that is not there
        for about in [help("tree_count"), help("tree_fullness"), help("tree_bend"), help("tree_spread"), help("tree_extras")] {
            for line in about.lines() {
                let (kinds, _) = line.split_once(": ").expect("a line without its kinds");
                assert!(kinds.split(", ").all(|k| KINDS.iter().any(|(_, name)| *name == k)), "{kinds}");
            }
        }
    }

    #[test]
    fn a_pieces_settings_are_explained_for_the_kind_it_is() {
        use brickloft_core::furniture::{settings, Field, KINDS};
        // Each setting a kind has, and its seed, which every kind has, has a
        // line of its own in the explanation for it. (The coffee table had
        // no seed line, and its seed explained every kind's.)
        for (kind, name) in KINDS {
            let mut about = vec![("furniture_seed", help("furniture_seed"))];
            for setting in settings(kind) {
                let key = match setting.field {
                    Field::Count => "furniture_count",
                    Field::Choice => "furniture_choice",
                    Field::Second => "furniture_second",
                    Field::Extra => "furniture_extra",
                    Field::Span => "furniture_span",
                    Field::Bevel => "furniture_bevel",
                    // (one sentence for every kind that has them)
                    Field::Shine => continue,
                };
                about.push((key, help(key)));
            }
            for (key, text) in about {
                let said = for_name(text, name);
                assert!(said != text && !said.contains('\n'), "{key} has no line for {name}: {said:?}");
            }
        }
        // and every name in those lines is a kind
        for key in ["furniture_seed", "furniture_count", "furniture_choice", "furniture_second", "furniture_extra", "furniture_span", "furniture_bevel"] {
            for line in help(key).lines() {
                let (kinds, _) = line.split_once(": ").expect("a line without its kinds");
                assert!(kinds.split(", ").all(|k| KINDS.iter().any(|(_, name)| *name == k)), "{key}: {kinds}");
            }
        }
    }

    /// The Plant form's two lists (the user, 2026-11-18): the categories
    /// with kinds, by name; each one's kinds by name; and a change of
    /// category takes the kind last used there, or the first of the list.
    #[test]
    fn the_plant_categories_and_their_kinds_are_listed_by_name() {
        use brickloft_core::tree::{Category, Kind};
        let with_kinds: Vec<&str> = Category::ALL.into_iter().filter(|c| c.kinds().next().is_some()).map(Category::title).collect();
        let listed: Vec<&str> = in_order(&with_kinds, 0).into_iter().map(|n| with_kinds[n]).collect();
        // (Fungi is listed since phase 8 brought it kinds: it was left out while it had none)
        assert_eq!(listed, ["Bush", "Cacti & succulents", "Flower", "Fungi", "Potted", "Tree"]);
        let potted: Vec<&str> = Category::Potted.kinds().map(plant_title).collect();
        let listed: Vec<&str> = in_order(&potted, 0).into_iter().map(|n| potted[n]).collect();
        assert_eq!(listed, ["Climbing vine", "Hanging basket", "Potted plant", "Trellis", "Window box"]);
        let fungi: Vec<&str> = Category::Fungi.kinds().map(plant_title).collect();
        let listed: Vec<&str> = in_order(&fungi, 0).into_iter().map(|n| fungi[n]).collect();
        assert_eq!(listed, ["Bracket fungus", "Chanterelle", "Fly agaric", "Porcini"]);
        assert_eq!(Category::Succulent.kinds().count(), 8, "the nine the user chose, the yucca among them, less the echeveria (2026-11-19)");
        assert_eq!((kind_in(&[], Category::Tree), kind_in(&[], Category::Bush), kind_in(&[], Category::Succulent), kind_in(&[], Category::Fungi)), (Kind::Bamboo, Kind::Boxwood, Kind::Agave, Kind::Bracket));
        assert_eq!(kind_in(&[Kind::Oak, Kind::Tulip, Kind::Willow, Kind::Daisy], Category::Tree), Kind::Willow);
        assert_eq!(kind_in(&[Kind::Oak, Kind::Tulip, Kind::Willow, Kind::Daisy], Category::Flower), Kind::Daisy);
    }

    #[test]
    fn every_plant_maze_and_flower_has_the_name_it_had() {
        // (the names were lists in the order of the core's enums: the same names, now by kind)
        use brickloft_core::tree::KINDS;
        let names: Vec<&str> = KINDS.iter().map(|(kind, _)| plant_title(*kind)).collect();
        assert_eq!(names, ["Pine tree", "Palm tree", "Oak tree", "Beech tree", "Boxwood bush", "Hedge", "Peony", "Sunflower", "Tulip", "Hydrangea", "Petunias", "Reeds", "Birch tree", "Willow tree", "Date palm", "Scots pine", "Cypress", "Yucca", "Daisies", "Daffodils", "Bed of mixed flowers", "Cherry blossom tree", "Single flower", "Potted plant", "Hanging basket", "Window box", "Trellis", "Saguaro", "Organ pipe cactus", "Barrel cactus", "Candelabra euphorbia", "Prickly pear", "Agave", "Aloe", "Fly agaric", "Porcini", "Chanterelle", "Bracket fungus", "Climbing vine", "Kapok tree", "Banana", "Tree fern", "Bamboo", "Monstera", "Elephant ear", "Bird of paradise", "Heliconia", "Hibiscus", "Orchid", "Liana"]);
        assert!(KINDS.iter().enumerate().all(|(n, (kind, _))| *kind as usize == n), "the kinds are not listed in the order of their numbers");
    }

    #[test]
    // (the windowless way of running egui that this test uses has newer names in egui; the old ones are what the version three_d carries still has in common with them)
    #[allow(deprecated)]
    fn the_panel_draws_every_pattern_on_every_curve_without_panicking() {
        // the panel drawn with no window, as it is every frame, for each form with each pattern chosen
        let styles = brickloft_core::pattern::STYLES.len();
        for form in Menu::OFFERED.into_iter().filter(|form| form.curve()) {
            for choice in 0..styles + 2 {
                let mut state = State::new();
                state.form = form;
                state.preset();
                state.refresh(|| 0.0);
                state.spec.stones = (choice == 1).then_some(brickloft_core::pattern::Stones { size: 10.0, gap: 1.5, uneven: 0.5, seed: 1 });
                state.spec.mosaic = (choice >= 2).then(|| brickloft_core::pattern::Mosaic { style: choice - 2, size: 2, bevel: false, border: 0, seed: 1, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] });
                if choice != 0 {
                    state.paint.mode = Mode::Pattern;
                    state.paint.colours = crate::paint::palette(if choice == 1 { "stepping stones" } else { brickloft_core::pattern::STYLES[choice - 2].name }).to_vec();
                }
                let context = egui::Context::default();
                for _ in 0..3 {
                    state.refresh(|| 0.0);
                    let _ = context.run(egui::RawInput::default(), |context| {
                        egui::SidePanel::left("panel").show(context, |ui| {
                            show(ui, &mut state);
                        });
                    });
                    let _ = state.painted();
                }
            }
        }
    }

    #[test]
    #[allow(deprecated)]
    fn the_panel_draws_a_maze_of_every_texture_without_panicking() {
        // as above, for a maze of each kind with each thing its walls may be made of: none, each pattern, and hedge
        let styles = brickloft_core::pattern::STYLES.len();
        for kind in brickloft_core::maze::KINDS {
            for choice in (0..styles + 3).filter(|choice| *choice != 1) {
                let mut state = State::new();
                state.form = Menu::Maze;
                state.preset();
                // (small, so that the hedge is quick)
                (state.spec.radius, state.spec.thick, state.spec.rise) = (60.0, 6.0, Some(14.0));
                state.spec.maze = brickloft_core::maze::Maze { kind: kind.0, rings: 3, hedge: choice == styles + 2, floor: 1, solution: true, ..state.spec.maze };
                state.spec.mosaic = (2..styles + 2).contains(&choice).then(|| brickloft_core::pattern::Mosaic { style: choice - 2, size: 2, bevel: false, border: 0, seed: 1, mortar: true, sunk: false, stagger: 50, upright: false, uneven: [0; 2] });
                state.paint.colours = crate::paint::maze_palettes(crate::paint::maze_texture(&state.spec))[0].clone();
                let context = egui::Context::default();
                for _ in 0..3 {
                    state.refresh(|| 0.0);
                    assert_eq!(state.problem, None, "{} with texture {choice}", kind.1);
                    let _ = context.run(egui::RawInput::default(), |context| {
                        egui::SidePanel::left("panel").show(context, |ui| {
                            show(ui, &mut state);
                        });
                    });
                    let _ = state.painted();
                }
                // every colour number the maze's bricks have is one of its colours, and the way through has the last of the walls' (of a hedge's, before its footpath's eight)
                let most = *state.built.shades.iter().max().unwrap() as usize;
                let way = state.paint.colours.len() - 1 - if state.spec.maze.hedge { 8 } else { 0 };
                assert_eq!(most, way, "{} with texture {choice}: the way through is colour {most} of {}", kind.1, state.paint.colours.len());
            }
        }
    }


    #[test]
    fn drop_downs_list_random_and_none_first_and_the_rest_by_name() {
        fn shown<'a>(names: &[&'a str], kept: usize) -> Vec<&'a str> {
            in_order(names, kept).into_iter().map(|n| names[n]).collect()
        }
        assert_eq!(shown(&["Whole", "Dome", "Segment"], 0), ["Dome", "Segment", "Whole"]);
        // (case is not counted, so the Texture list's "none" is pinned as None is)
        assert_eq!(shown(&["none", "stepping stones", "medallions", "rug", "planks", "bricks", "cobblestone", "hedge"], 0), ["none", "bricks", "cobblestone", "hedge", "medallions", "planks", "rug", "stepping stones"]);
        assert_eq!(shown(&["Zed", "None", "alpha", "Random", "Beta"], 0), ["Random", "None", "alpha", "Beta", "Zed"]);
        // a furniture setting's first choice is the seed's pick, Random by another name, and stays first
        assert_eq!(shown(&["Random", "Knobs", "Bars", "None"], 1), ["Random", "None", "Bars", "Knobs"]);
        assert_eq!(shown(&["The seed picks", "Ivy", "Clematis", "Climbing rose", "Wisteria", "A bare trellis"], 1), ["The seed picks", "A bare trellis", "Clematis", "Climbing rose", "Ivy", "Wisteria"]);
        // every entry once, whatever is kept, and an empty list is no trouble
        for kept in 0..6 {
            let mut order = in_order(&["b", "a", "None", "c", "Random"], kept);
            order.sort();
            assert_eq!(order, [0, 1, 2, 3, 4]);
        }
        assert!(in_order(&[], 3).is_empty());
    }

    #[test]
    // (the windowless way of running egui, as in the tests below)
    #[allow(deprecated)]
    fn a_line_explains_itself_over_its_label_as_well_as_its_control() {
        // A slider with a name, laid out as the panel lays one out, and the
        // pointer then put on the name. The slider alone does not count as
        // hovered there, so an explanation hung on it said nothing over the
        // name (the bug). The area over the whole line does.
        let context = egui::Context::default();
        let mut value = 5.0;
        let mut pointer = None;
        let mut seen = None;
        for _ in 0..4 {
            let mut input = egui::RawInput::default();
            if let Some(at) = pointer {
                input.events.push(egui::Event::PointerMoved(at));
            }
            let _ = context.run(input, |context| {
                egui::SidePanel::left("panel").show(context, |ui| {
                    let line = ui.horizontal(|ui| {
                        let slider = ui.add(Slider::new(&mut value, 0.0..=10.0).text("A long name for the slider"));
                        mark(ui);
                        slider
                    });
                    let explained = explain_line(ui, &line.response, "what it does").expect("tooltips are on unless switched off");
                    seen = Some((line.inner.rect, line.inner.hovered(), explained.hovered()));
                });
            });
            // On the name, the last thing in the slider's rectangle. (egui
            // widens the slider's rectangle to take in its name, but not its
            // hovering: `Slider::ui` joins the response of the line round
            // the slider, which does not count as hovered under the name.)
            let (slider, _, _) = seen.unwrap();
            pointer = Some(egui::pos2(slider.right() - 20.0, slider.center().y));
        }
        let (_, slider_hovered, line_hovered) = seen.unwrap();
        assert!(!slider_hovered, "the slider now counts its name as its own: the area over the line may no longer be needed");
        assert!(line_hovered, "the pointer on a slider's name is not seen by the line's explanation");
    }

    #[test]
    #[allow(deprecated)]
    fn with_tooltips_off_there_is_no_mark_and_nothing_is_explained() {
        let context = egui::Context::default();
        let mut state = State::new();
        for on in [true, false] {
            state.tooltips = on;
            let _ = context.run(egui::RawInput::default(), |context| {
                egui::SidePanel::left("panel").show(context, |ui| {
                    show(ui, &mut state);
                    assert_eq!(tooltips_on(ui.ctx()), on);
                    assert_eq!(mark(ui).is_some(), on);
                    let line = ui.horizontal(|ui| ui.label("a setting"));
                    assert_eq!(explain_line(ui, &line.response, "what it does").is_some(), on);
                });
            });
        }
    }

    #[test]
    // (the windowless way of running egui, as in the tests above)
    #[allow(deprecated)]
    fn a_colour_button_opens_its_wheel_on_a_click_and_its_menu_on_a_right_click() {
        // A colour button clicked, and some frames after; then the same for
        // a right click. The wheel shut in the frame it opened (the bug),
        // because the copy-and-paste menu shared its pop-up's id.
        for (button, opened) in [(egui::PointerButton::Primary, "the colour wheel"), (egui::PointerButton::Secondary, "the copy-and-paste menu")] {
            let context = egui::Context::default();
            // (wholly clear, which a colour multiplied by its alpha would lose: drawing the button and opening it changes nothing of it)
            let mut colour = [10, 20, 30, 0];
            let mut at = None;
            let mut open = Vec::new();
            for frame in 0..8 {
                let mut input = egui::RawInput::default();
                if let Some(rect) = at {
                    let pos = egui::Rect::center(&rect);
                    input.events.push(egui::Event::PointerMoved(pos));
                    if frame == 3 || frame == 4 {
                        input.events.push(egui::Event::PointerButton { pos, button, pressed: frame == 3, modifiers: Default::default() });
                    }
                }
                let _ = context.run(input, |context| {
                    egui::SidePanel::left("panel").show(context, |ui| at = Some(colour_button(ui, &mut colour).rect));
                });
                open.push(egui::Popup::is_any_open(&context));
            }
            assert_eq!(open, [false, false, false, false, true, true, true, true], "{opened} did not open, or did not stay open");
            assert_eq!(colour, [10, 20, 30, 0], "{opened} changed the colour");
        }
    }

    /// "Sliders go up to" starts at 1000 and takes any number from 20 to
    /// what the core builds (25,000, the user's ceiling, 2026-11-18): it
    /// was held to 1000, so an oak at the top of its height slider was 1000
    /// tall at the most. The dots are dragged as far as the sliders go.
    #[test]
    #[allow(deprecated)]
    fn sliders_go_up_to_any_size_the_core_builds() {
        let context = egui::Context::default();
        let mut state = State::new();
        assert_eq!(state.max_size, 1000.0);
        for (asked, kept) in [(20_000.0, 20_000.0), (2000.0, 2000.0), (40_000.0, brickloft_core::spec::MAX_SPAN), (5.0, 20.0)] {
            state.max_size = asked;
            let _ = context.run(egui::RawInput::default(), |context| {
                egui::SidePanel::left("panel").show(context, |ui| show(ui, &mut state));
            });
            assert_eq!(state.max_size, kept, "asked for {asked}");
        }
        state.max_size = 3000.0;
        assert_eq!(state.handle_limit(), 3000.0);
        state.max_size = brickloft_core::spec::MAX_SPAN;
        assert_eq!(state.handle_limit(), brickloft_core::spec::MAX_SPAN / 2.0);
    }

    /// Every piece of text the panel drew in a frame, one string.
    fn drawn_text(output: &egui::FullOutput) -> String {
        fn of(shape: &egui::Shape, into: &mut String) {
            match shape {
                egui::Shape::Text(text) => {
                    into.push_str(text.galley.text());
                    into.push('\n');
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| of(s, into)),
                _ => {}
            }
        }
        let mut into = String::new();
        output.shapes.iter().for_each(|clipped| of(&clipped.shape, &mut into));
        into
    }

    /// The panel drawn for a few frames with no window, and what it said in the last.
    #[allow(deprecated)]
    fn panel_text(state: &mut State) -> String {
        let context = egui::Context::default();
        let mut said = String::new();
        for _ in 0..3 {
            state.refresh(|| 0.0);
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 20000.0))), ..Default::default() };
            let output = context.run(input, |context| {
                egui::SidePanel::left("panel").show(context, |ui| {
                    show(ui, state);
                });
            });
            said = drawn_text(&output);
        }
        said
    }

    /// The user, 2026-11-20: "The filled circle needs to support 'Subject'
    /// for Stained Glass. The Cube should also support it." The core
    /// offered it there, but the panel asked the core of the spec it edits,
    /// whose form is never set (it is the arch every spec starts as; the
    /// form built is put in by `State::full_spec`): to the core a filled
    /// circle was a filled arch of one point, with no face, and a glass box
    /// an arch, with none either.
    #[test]
    fn the_panel_offers_a_subject_on_a_stained_filled_circle_and_a_glass_box() {
        use brickloft_core::glass::{Glass, Kind};
        let mut circle = State::new();
        circle.form = Menu::Circle;
        circle.preset();
        (circle.spec.radius, circle.spec.depth, circle.spec.fill) = (16.0, 3, true);
        circle.spec.glass = Some(Glass { kind: Kind::Stained, ..Glass::USUAL });
        let said = panel_text(&mut circle);
        assert!(said.contains("Subject"), "no Subject on a filled circle:\n{said}");
        let mut cube = State::new();
        cube.form = Menu::Cube;
        cube.preset();
        cube.spec.radius = 16.5;
        cube.spec.glass = Some(Glass { kind: Kind::Stained, ..Glass::USUAL });
        let said = panel_text(&mut cube);
        assert!(said.contains("Subject"), "no Subject on a glass box:\n{said}");
        // (and the glass box's Solid floor is offered, as it was not: asked of the arch, the box was never a glass box)
        assert!(brickloft_core::glass::glass_box(&cube.full_spec()));
    }

    /// A tube arch takes legs (the user, 2026-11-20: "It can still apply,
    /// with straight round tubes to the ground"), and says in place of the
    /// plinth, impost and column that its legs are tubes.
    #[test]
    fn a_tube_arch_offers_legs_and_says_its_legs_are_tubes() {
        let mut state = State::new();
        state.form = Menu::Arch;
        state.preset();
        state.spec.tube = true;
        state.spec.legs = Some(brickloft_core::spec::Legs::default());
        let said = panel_text(&mut state);
        assert!(said.contains("legs are tubes") && !said.contains("Plinth") && !said.contains("Impost"), "{said}");
        assert_eq!(brickloft_core::spec::legs_refused(&state.full_spec()), None);
    }

    /// The user, 2026-11-20: "I'm not seeing any pillar type options for
    /// the Arch anymore? The dropdown has disappeared." A filled arch of
    /// brick has no columns, and the list went without a word: it says why
    /// in its place now. A window, a filled arch of glass, has the list.
    #[test]
    fn a_filled_arch_says_why_it_has_no_columns_and_a_window_offers_them() {
        let mut state = State::new();
        state.form = Menu::Arch;
        state.preset();
        (state.spec.thick, state.spec.depth, state.spec.fill) = (8.0, 8, true);
        state.spec.legs = Some(brickloft_core::spec::Legs::default());
        let said = panel_text(&mut state);
        assert!(said.contains("untick Fill") && !said.contains("Column
"), "a filled arch:
{said}");
        state.set_texture(Texture::Glass);
        let said = panel_text(&mut state);
        assert!(said.contains("Column") && !said.contains("untick Fill"), "a window:
{said}");
    }

    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn every_explanation_asked_for_is_written_and_every_one_written_is_used() {
        let written: BTreeMap<String, String> = serde_json::from_str(include_str!("help.json")).expect("help.json is not a list of names and sentences");
        // the names this file asks for: whatever follows `help("`, up to the next quote
        // (in this file, in the one that lays out a mesh's settings, and in the palette's, which use the same explanations)
        let asked: BTreeSet<&str> = concat!(include_str!("panel.rs"), include_str!("import/panel.rs"), include_str!("palette.rs")).split("help(\"").skip(1).filter_map(|rest| rest.split('"').next()).filter(|name| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')).collect();
        assert!(asked.len() > 50, "only {} names were found: the search for them is broken", asked.len());
        for name in &asked {
            assert!(written.get(*name).is_some_and(|text| !text.trim().is_empty()), "help.json has no explanation named {name}");
        }
        for name in written.keys() {
            assert!(asked.contains(name.as_str()), "help.json has an explanation named {name} that no control asks for");
        }
        assert_eq!(super::help("form"), written["form"]);
    }
}
