//! The side panel: every setting of the form that is not a handle in the view.

use crate::paint::{Mode, MODES};
use crate::state::{Cut, Lock, Menu, State, Texture, ARCHES, SPLINES};
use three_d::egui::{self, Color32, ComboBox, Slider, Ui};

mod arch;
mod canvas;
mod furniture;
mod landscape;
mod maze;
mod pillar;
mod plant;
mod rotunda;
mod texture;
#[cfg(not(target_arch = "wasm32"))]
mod world;
use arch::arch_legs;
use canvas::canvas;
use furniture::furniture;
use landscape::landscape;
use maze::maze;
use pillar::pillar;
use plant::tree;
use texture::texture;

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

/// The colour of a note that says why a setting is not what was asked
/// (the user's rule: a setting that falls back says what was built and
/// why, and its control is set to it). Written once, so that every note
/// looks the same.
const NOTE_COLOUR: Color32 = Color32::from_rgb(255, 200, 90);

/// A note under a setting that fell back, saying what was built and why,
/// explained by the setting's help when the pointer rests on it.
pub(crate) fn note_line(ui: &mut Ui, text: impl Into<egui::RichText>, help: &str) -> egui::Response {
    told(ui.colored_label(NOTE_COLOUR, text), help)
}

/// A whole-number setting of a settings table (see `brickloft_core::settings`)
/// as a slider: its range, unit, scale, label and help all from its
/// [`Field`](brickloft_core::settings::Field), so that none is written a
/// second time here.
pub(crate) fn slider(ui: &mut Ui, value: &mut i32, field: &brickloft_core::settings::Field) -> egui::Response {
    helped(ui, field.help, |ui| ui.add(Slider::new(value, field.low as i32..=field.high as i32).logarithmic(field.log).suffix(field.unit).text(field.label)))
}

/// A decimal setting of a settings table as a slider, in steps of its field's `step`.
pub(crate) fn decimal(ui: &mut Ui, value: &mut f64, field: &brickloft_core::settings::Field) -> egui::Response {
    helped(ui, field.help, |ui| ui.add(Slider::new(value, field.low..=field.high).step_by(field.step).logarithmic(field.log).suffix(field.unit).text(field.label)))
}

/// A pair of whole numbers of a settings table, `[along, across]`, as two
/// sliders labelled "{label} along" and "{label} across", with the one
/// help. Returns whether either changed.
pub(crate) fn pair(ui: &mut Ui, value: &mut [i32; 2], field: &brickloft_core::settings::Field) -> bool {
    let mut changed = false;
    for (v, way) in value.iter_mut().zip(["along", "across"]) {
        changed |= helped(ui, field.help, |ui| ui.add(Slider::new(v, field.low as i32..=field.high as i32).logarithmic(field.log).suffix(field.unit).text(format!("{} {way}", field.label)))).changed();
    }
    changed
}

/// Settings of a table that are ranges (`brickloft_core::settings::Kind::Range`),
/// as a grid: a header row with the columns Min and Max, then a row for
/// each, its label (with its help on hover) and a number to drag or type in
/// each column (the user, 2026-11-23: "each min/max pair is in its own
/// 'row' with min and max being one column cell each and column headers
/// 'min' and 'max'"). A Min dragged over its Max takes the Max with it,
/// and a Max under its Min the Min, so that the least is never over the
/// most. Returns whether any changed. `id` tells this grid from any other.
pub(crate) fn ranges(ui: &mut Ui, id: &str, rows: &mut [(&mut [i32; 2], &brickloft_core::settings::Field)]) -> bool {
    let mut changed = false;
    egui::Grid::new(id).num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
        ui.label("");
        ui.strong("Min");
        ui.strong("Max");
        ui.end_row();
        for (value, field) in rows.iter_mut() {
            let label = ui.label(field.label);
            explain_line(ui, &label, field.help);
            let range = field.low as i32..=field.high as i32;
            let mut least = ui.add(egui::DragValue::new(&mut value[0]).range(range.clone()).suffix(field.unit)).on_hover_text(field.help);
            let mut most = ui.add(egui::DragValue::new(&mut value[1]).range(range).suffix(field.unit)).on_hover_text(field.help);
            // (the other held to the one moved)
            if least.changed() && value[0] > value[1] {
                value[1] = value[0];
                most.mark_changed();
            } else if most.changed() && value[1] < value[0] {
                value[0] = value[1];
                least.mark_changed();
            }
            changed |= least.changed() || most.changed();
            ui.end_row();
        }
    });
    changed
}

/// A yes-or-no setting of a settings table as a tick, its label and help from its field.
pub(crate) fn tick(ui: &mut Ui, value: &mut bool, field: &brickloft_core::settings::Field) -> egui::Response {
    helped(ui, field.help, |ui| ui.checkbox(value, field.label))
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
    /// write a report, of this kind (chosen in the prompt Save report opens)
    pub report: Option<crate::send::Report>,
    /// turn the grid of an arch standing at an angle to it, to line the arch up
    pub line_up: bool,
    /// set an arch's two feet at one height (see `State::level_feet`)
    pub level_feet: bool,
    /// raise or lower an arch on legs to this Pillar height (see `State::set_arch_pillar_height`)
    pub pillar_height: Option<f64>,
    /// delete every saved report
    pub clear_reports: bool,
    /// save a picture of the window
    pub screenshot: bool,
    /// start recording the window as a GIF, or stop
    pub gif: bool,
    /// put the workspace on the clipboard as a .brz file
    pub copy: bool,
    /// save what Copy would copy as a world of this name in the game's
    /// worlds folder, replacing one there if true, every brick raised by
    /// the game units given (the Z offset: see `panel::world`)
    pub world: Option<(String, bool, i32)>,
    /// search for the best fit near the current settings
    pub best: bool,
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

/// "Longest recording", under Record GIF: the longest a recording may be,
/// in minutes, and under it how large its file may grow, which is scaled
/// with it (`gif::Limits::of_minutes`; the user, 2026-11-20: "maximum
/// length in minutes configurable with a slider"). Kept on this computer
/// as "Most cells in one form" is; a recording under way keeps its own.
#[cfg(not(target_arch = "wasm32"))]
fn longest_recording(ui: &mut Ui, state: &mut State) {
    let [low, high] = crate::gif::LONGEST_MINUTES;
    let mut minutes = state.gif.longest();
    let response = ui.add_enabled_ui(!state.gif.recording(), |ui| helped(ui, help("longest_recording"), |ui| {
        ui.label("Longest recording");
        ui.add(egui::Slider::new(&mut minutes, low..=high).step_by(0.5).suffix(" min"))
    })).inner;
    if minutes != state.gif.longest() {
        state.gif.set_longest(minutes);
    }
    ui.label(egui::RichText::new(format!("Stops by itself at {}.", state.gif.limits().said())).weak());
    if (response.changed() && !response.dragged()) || response.drag_stopped() {
        if let Err(e) = crate::settings::remember(crate::gif::LONGEST_KEPT_AS, &state.gif.longest().to_string()) {
            eprintln!("brickloft editor: \"Longest recording\" holds until the program closes but was not kept for next time: {e}. Check that the folder can be written to.");
        }
    }
}

/// "Most plant bricks", under "Most cells in one form": the most bricks a
/// landscape's plants may be, which the user may set to anything (the
/// user, 2026-11-22: "Can you let the user set any arbitrary value for the
/// maximum number of plant bricks (the cap) even to a ridiculous value").
/// A box to type in and drag, as "Most cells in one form" is, from 1; it
/// starts at what this computer's memory and card allow (`memory`), and
/// over that a line says it may run out of memory, and nothing stops it.
/// Read at the next Randomize or planting; kept on this computer once it
/// is set, as "Most cells in one form" is; `--most-plant-bricks` given at
/// launch sets it for that run in place of the kept value.
fn most_plant_bricks(ui: &mut Ui, state: &mut State) {
    // (an `i64`, as "Most cells in one form" is: shown with its thousands marked and read back with or without them)
    let mut most = state.most_plant_bricks.0.min(i64::MAX as f64) as i64;
    let before = most;
    let response = helped(ui, help("most_plant_bricks"), |ui| {
        ui.label("Most plant bricks");
        ui.add(egui::DragValue::new(&mut most).range(1..=i64::MAX).speed(10_000.0).custom_formatter(|n, _| brickloft_core::spec::grouped(n as i64)).custom_parser(|text| text.replace([',', '_', ' '], "").parse::<f64>().ok()))
    });
    if most != before {
        state.set_most_plant_bricks(most as f64);
    }
    if most as f64 > state.plant_bricks_own {
        ui.colored_label(Color32::from_rgb(255, 170, 60), format!("Over the {} this computer's memory allows: planting this many may run out of memory.", brickloft_core::spec::grouped(state.plant_bricks_own as i64)));
    }
    let launch = if state.plant_bricks_by_launch { " Set by --most-plant-bricks at launch, in place of the kept value." } else { "" };
    ui.label(egui::RichText::new(format!("For the next Randomize.{launch}")).weak());
    if (response.changed() && !response.dragged()) || response.drag_stopped() || (before != most && response.lost_focus()) {
        if let Err(e) = crate::settings::remember(crate::state::PLANT_BRICKS_KEPT_AS, &most.to_string()) {
            eprintln!("brickloft editor: \"Most plant bricks\" holds until the program closes but was not kept for next time: {e}. Check that the folder can be written to.");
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

/// Where the prompt Save report opens keeps the report chosen in it,
/// while it is open: in egui's memory, as the prompt is all that reads it.
fn report_prompt_id() -> egui::Id {
    egui::Id::new("report prompt")
}

/// The prompt Save report opens: which report, Settings only (every
/// setting's value, nothing built, no limit on the form's size) or Cell by
/// cell (the form built and compared with its bricks), then Save or
/// Cancel. Enter saves and Escape cancels, as the two buttons do.
fn report_prompt(ui: &mut Ui, asked: &mut Asked) {
    use crate::send::REPORTS;
    let id = report_prompt_id();
    let Some(mut kind) = ui.ctx().data(|data| data.get_temp::<crate::send::Report>(id)) else { return };
    let mut done = false;
    egui::Window::new("Save report").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
        ui.set_max_width(420.0);
        helped(ui, help("report_kind"), |ui| {
            ComboBox::from_label("Report").selected_text(REPORTS.iter().find(|r| r.0 == kind).map_or("", |r| r.1)).show_ui(ui, |ui| {
                for (each, name) in REPORTS {
                    ui.selectable_value(&mut kind, each, name);
                }
            });
        });
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                (asked.report, done) = (Some(kind), true);
            }
            if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                done = true;
            }
        });
    });
    ui.ctx().data_mut(|data| {
        if done {
            data.remove::<crate::send::Report>(id);
        } else {
            data.insert_temp(id, kind);
        }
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
    report_prompt(ui, &mut asked);
    #[cfg(not(target_arch = "wasm32"))]
    world::taken(ui, &mut asked);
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
        // Drawing nothing while the window is not the one in use (see
        // `rest`), kept on this computer as the tooltip switch is. Not in a
        // browser page, which the browser holds back in a tab not shown.
        if cfg!(not(target_arch = "wasm32")) && helped(ui, help("rest_in_background"), |ui| ui.checkbox(&mut state.rest_in_background, "Rest in the background")).changed() {
            if let Err(e) = crate::settings::remember("rest_in_background", if state.rest_in_background { "on" } else { "off" }) {
                eprintln!("brickloft editor: \"Rest in the background\" holds until the program closes but was not kept for next time: {e}. Check that the folder can be written to.");
            }
        }
        // which renderer draws the view, and why (see `render::choose`)
        if !state.renderer_line.is_empty() {
            ui.label(egui::RichText::new(state.renderer_line.as_str()).weak());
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
            most_plant_bricks(ui, state);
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
        // (where the arch stands, which its spec does not hold: set in `lib.rs`, see `State::set_arch_pillar_height`)
        let pillar_height = state.arch_pillar_height();
        let s = &mut state.spec;
        let is_curve = state.form.curve();
        match state.form {
            Menu::Arch if arch_feet || conic => {
                // said where it applies: the cause is not to be guessed from the bricks
                let (a, b) = (s.points[0], s.points[s.points.len() - 1]);
                if a.x != b.x && a.y != b.y {
                    ui.colored_label(NOTE_COLOUR, help("arch_askew"));
                    asked.line_up = helped(ui, help("line_up"), |ui| ui.button("Turn its grid to line it up")).clicked();
                }
                // (greyed where the feet are level already, saying so)
                asked.level_feet = helped(ui, help("level_feet"), |ui| ui.add_enabled(a.z != b.z, egui::Button::new("Level feet")).on_disabled_hover_text(help("level_feet_level"))).clicked();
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
                arch_legs(ui, s, legs_refused, no_columns, fallback.as_deref(), (pillar_height, largest, &mut asked.pillar_height));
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
                // (stretched past round: an ellipsoid, or a vault with straight walls; see `brickloft_core::rotunda`)
                rotunda::elongate(ui, s);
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
            // (deeper, filled, a round window is a round greenhouse, with a roof to choose: see `brickloft_core::rotunda::round_house`)
            if round_window {
                let as_built = brickloft_core::spec::Spec { form: brickloft_core::spec::Form::Circle, ..s.clone() };
                rotunda::roof(ui, s, &as_built);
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
        // (the Quarter turn buttons were replaced by Brickadia's keys, the user, 2026-11-21: see `state::turning`)
        helped(ui, help("quarter_turn"), |ui| ui.label("Turn: R, Numpad 7 and 9; hold R to stand it"));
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
        // (counted once a build, not once a frame: see `State::brick_tally`)
        ui.label(state.brick_tally().to_string());
        // (built in bricks larger than a microbrick, and why: see `State::size_note`)
        if let Some(note) = state.size_note() {
            note_line(ui, note, help("brick_size"));
        }
        let built = &state.built;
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
            if helped(ui, help("save_report"), |ui| ui.button("Save report")).clicked() {
                ui.ctx().data_mut(|data| data.insert_temp(report_prompt_id(), crate::send::Report::default()));
                // (the prompt is drawn from the next frame: see `report_prompt`)
                ui.ctx().request_repaint();
            }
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
            #[cfg(not(target_arch = "wasm32"))]
            longest_recording(ui, state);
            // (a world is the same bricks as the prefab, for builds too large for the game to paste: see `world`)
            let can = state.problem.is_none() && !state.built.bricks.is_empty();
            ui.horizontal(|ui| {
                asked.copy = helped(ui, help("copy_to_clipboard"), |ui| ui.add_enabled(can, egui::Button::new("Copy to Clipboard"))).clicked();
                #[cfg(not(target_arch = "wasm32"))]
                world::button(ui, state, &mut asked, can);
            });
            #[cfg(not(target_arch = "wasm32"))]
            world::name_box(ui, state);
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
    // (and the group of a pasted prefab's parts, which move together: see `state::group`)
    let tilted = |spec: &brickloft_core::spec::Spec| {
        let grid = if spec.grid == crate::state::APART { ", level, apart" } else if crate::state::on_own_grid(spec) { ", at an angle" } else { "" };
        if spec.group == 0 { grid.to_string() } else { format!("{grid}, group {}", spec.group) }
    };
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
///
/// Beside it is the eyedropper's icon (the user, 2026-11-22): clicked, the
/// next click on a brick in the view gives this colour that brick's (see
/// `eyedropper`). The colour given is taken here, in the frame after the
/// click, and the button's response is marked changed, as the wheel's is.
pub(crate) fn colour_button(ui: &mut Ui, colour: &mut crate::paint::Rgba) -> egui::Response {
    use egui::ecolor::Hsva;
    use egui::widgets::color_picker::{color_edit_button_hsva, Alpha};
    let copied = egui::Id::new("copied colour");
    let last = egui::Id::new("colour last edited");
    let kept: Option<(crate::paint::Rgba, Hsva)> = ui.data(|data| data.get_temp(last));
    let mut hsva = kept.filter(|k| k.0 == *colour).map_or_else(|| Hsva::from_srgba_unmultiplied(*colour), |k| k.1);
    let mut button = color_edit_button_hsva(ui, &mut hsva, Alpha::OnlyBlend);
    if button.changed() {
        *colour = hsva.to_srgba_unmultiplied();
        ui.data_mut(|data| data.insert_temp(last, (*colour, hsva)));
    }
    let dropper = button.id.with("eyedropper");
    if let Some(picked) = crate::eyedropper::take(ui.ctx(), dropper) {
        *colour = picked;
        button.mark_changed();
    }
    crate::eyedropper::button(ui, dropper, help("eyedropper"));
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
mod tests;
