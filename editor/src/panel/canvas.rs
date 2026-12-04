//! The Canvas's controls (see `brickloft_core::canvas`), under the
//! Texture list when Canvas is chosen: the picture's prompt, its presets
//! and seed, Generate and Cancel with the progress bar, the generator's
//! state, a picture file dropped or pasted, the note of a face too small
//! for all its picture's shapes, Block size (Pixels) or Detail
//! (Geometrize), and Transparency. In a file of its
//! own, as each form's controls are.

use super::*;
// (the generator's controls, which a browser page has none of)
#[cfg(not(target_arch = "wasm32"))]
use brickloft_core::canvas::picture::{Need, MOST_PROMPT, PRESETS};

/// The Canvas's settings table, for its controls' labels, ranges and help.
const C: &brickloft_core::canvas::CanvasTable = &brickloft_core::canvas::Canvas::TABLE;

/// How wide the prompt's box is, in points: with its label and "?" a
/// little under the panel's own width, so that the line never widens it.
#[cfg(not(target_arch = "wasm32"))]
const PROMPT_WIDE: f32 = 190.0;

pub(super) fn canvas(ui: &mut Ui, state: &mut State) {
    if !state.is_canvas() {
        return;
    }
    style(ui, state);
    per_face(ui, state);
    generated(ui, state);
    // (a picture also comes by being dropped or pasted on the editor, as a mesh does; or named over MCP)
    let to = state.picture_target();
    let had = match to {
        Some(face) => state.spec.face_pictures.iter().any(|(f, p)| *f == face && p.drawable().is_some_and(|s| s.made_from.is_none())),
        None => state.spec.picture.drawable().is_some_and(|s| s.made_from.is_none()),
    };
    let what = match (to, had) {
        (Some(face), _) => format!("Drop or paste a PNG or JPG on the editor to give the {} face its own picture.", face.name()),
        (None, true) => "Drop or paste another PNG or JPG on the editor to change the picture.".to_string(),
        (None, false) => "Or drop or paste a PNG or JPG file on the editor: it is laid on the Canvas, and saved with the form.".to_string(),
    };
    told(ui.label(what), help("canvas_picture_file"));
    #[cfg(target_arch = "wasm32")]
    ui.label("The browser page cannot read a picture file: use the desktop editor.");
    // (a face smaller than its picture keeps all its shapes at: built coarser, and said, once the size is known)
    if let Some(notice) = brickloft_core::canvas::picture_notice(&state.full_spec()) {
        note_line(ui, notice, help("canvas_picture_file"));
    }
    let pictured = state.spec.picture.drawable().is_some() || state.spec.face_pictures.iter().any(|(_, p)| p.drawable().is_some());
    let Some(canvas) = state.spec.canvas.as_mut() else { return };
    // (Block size and Detail change the pieces, so the Canvas is built again as they move; with no picture there is
    // nothing for them to keep. Each style's own: Pixels' blocks, Geometrize's shapes)
    if pictured {
        match canvas.style {
            brickloft_core::canvas::Style::Pixels => slider(ui, &mut canvas.block, &C.block),
            brickloft_core::canvas::Style::Geometrize => slider(ui, &mut canvas.detail, &C.detail),
        };
    }
    // (Transparency changes no brick, only the colour each is drawn and written in: nothing is built again, see `state::unbuilt`)
    slider(ui, &mut canvas.transparency, &C.transparency);
}

/// How the picture is laid: Style, and the Shapes of Geometrize, offered
/// only when Geometrize is chosen (the user, 2026-11-24: "the algorithm
/// type ... can be chosen from a dropdown when Geometrize is selected").
fn style(ui: &mut Ui, state: &mut State) {
    use brickloft_core::canvas::{Style, SHAPES, STYLES};
    let Some(canvas) = state.spec.canvas.as_mut() else { return };
    let named = |style: Style| match style {
        Style::Pixels => "Pixels",
        Style::Geometrize => "Geometrize",
    };
    helped(ui, C.style.help, |ui| {
        ComboBox::from_label(C.style.label).selected_text(named(canvas.style)).show_ui(ui, |ui| {
            for (style, _) in STYLES {
                ui.selectable_value(&mut canvas.style, style, named(style));
            }
        })
        .response
    });
    if canvas.style == Style::Geometrize {
        helped(ui, C.shapes.help, |ui| {
            ComboBox::from_label(C.shapes.label).selected_text(canvas.shapes.label()).show_ui(ui, |ui| {
                for (shapes, _) in SHAPES {
                    ui.selectable_value(&mut canvas.shapes, shapes, shapes.label());
                }
            })
            .response
        });
    }
}

/// A face's name as the panel lists it: "Front".
fn titled(face: brickloft_core::canvas::faces::Face) -> String {
    let name = face.name();
    name[..1].to_ascii_uppercase() + &name[1..]
}

/// One picture per face, and the faces the form has now, listed afresh
/// each frame so that a face that appears or goes as the form is resized
/// is shown or not at once (the user, 2026-11-24: "update the UI live
/// whenever additional faces (flat surfaces) appear, or old faces
/// disappear or become too thin"). The face picked is where Generate, a
/// dropped or pasted file and MCP put a picture; a face's own picture is
/// kept while the face is gone, and said so.
fn per_face(ui: &mut Ui, state: &mut State) {
    let Some(canvas) = state.spec.canvas.as_mut() else { return };
    tick(ui, &mut canvas.per_face, &C.per_face);
    if !canvas.per_face {
        return;
    }
    let full = state.full_spec();
    let listed = brickloft_core::canvas::faces::faces(&full);
    let picked = state.picture_target();
    if listed.is_empty() {
        note_line(ui, "No face has room for a canvas now: make the form larger.", C.per_face.help);
    }
    for &face in &listed {
        let own = state.spec.face_pictures.iter().any(|(f, p)| *f == face && p.drawable().is_some());
        let size = brickloft_core::canvas::faces::size_of(&full, face).map_or_else(String::new, |s| format!(" ({} by {})", s[0], s[1]));
        let text = format!("{}{size}: {}", titled(face), if own { "its own picture" } else { "the form's picture" });
        if helped(ui, C.per_face.help, |ui| ui.selectable_label(picked == Some(face), text)).clicked() {
            state.canvas_face = Some(face);
        }
    }
    if let Some(face) = picked.filter(|f| state.spec.face_pictures.iter().any(|(g, _)| g == f)) {
        if helped(ui, C.per_face.help, |ui| ui.button(format!("Show the form's picture on the {} face", face.name()))).clicked() {
            state.forget_face_picture(face);
        }
    }
    let kept: Vec<&str> = state.spec.face_pictures.iter().filter(|(f, _)| !listed.contains(f)).map(|(f, _)| f.name()).collect();
    if !kept.is_empty() {
        ui.label(format!("Kept for faces with no room now: {}. Each shows again when its face has room.", kept.join(", ")));
    }
}

/// The picture's prompt, seed and Generate, and what the generator has
/// said.
fn generated(ui: &mut Ui, state: &mut State) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = state;
        note_line(ui, "The browser page has no generator: pictures are generated by a service on your own computer, which the desktop editor speaks to. A saved picture opens here as it was.", help("canvas_prompt"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use crate::generator::{Link, Purpose};
        // (asked when the Canvas's controls are first shown, and on Check again: never polled)
        if state.generation.link.is_none() {
            state.check_generator();
        }
        let running = state.generation.job.is_some();
        let picture = &mut state.spec.picture;
        let mut prompt = picture.prompt.clone();
        // (a set width, as the panel's other text boxes have: a box as wide as the line's room left none for the
        // "?" after it, which then reached past the panel; the panel grew to hold it, the box took the new room the
        // next frame, and the panel grew to the screen's edge, the user's "the side pane on the left grows and
        // fills the screen", 2026-11-23)
        helped(ui, help("canvas_prompt"), |ui| {
            ui.horizontal(|ui| {
                ui.label("Prompt");
                ui.add_enabled(!running, egui::TextEdit::singleline(&mut prompt).char_limit(MOST_PROMPT).hint_text("a peacock with its tail spread").desired_width(PROMPT_WIDE))
            })
            .inner
        });
        let mut preset: Option<&str> = None;
        helped(ui, help("canvas_prompt_preset"), |ui| {
            ComboBox::from_label("Preset").selected_text(PRESETS.iter().find(|p| p.1 == prompt).map_or("(your own)", |p| p.0)).show_ui(ui, |ui| {
                for (name, words) in PRESETS {
                    if ui.selectable_label(prompt == words, name).clicked() {
                        preset = Some(words);
                    }
                }
            })
            .response
        });
        if let Some(words) = preset {
            prompt = words.to_string();
        }
        if prompt != picture.prompt {
            picture.prompt = prompt;
        }
        let mut seed = picture.seed as u64;
        if seed_row(ui, &mut seed, help("canvas_prompt_seed")) || seed != picture.seed as u64 {
            picture.seed = seed.min(u32::MAX as u64) as u32;
        }
        // (a picture's job or an Install: one bar, its stage and the time left, and Cancel)
        if let Some(job) = state.generation.job.as_ref().or(state.generation.install.as_ref()) {
            ui.add(egui::ProgressBar::new(job.share).text(job.text()));
            if helped(ui, help("canvas_generate"), |ui| ui.button("Cancel")).clicked() {
                state.cancel_generation();
            }
        } else {
            let installable = state.generation.link.as_ref().and_then(|l| l.status()).is_some_and(|s| s.installable());
            ui.horizontal(|ui| {
                if helped(ui, help("canvas_generate"), |ui| ui.button("Generate")).clicked() {
                    state.check_generator();
                    if let Err(why) = state.generate(Purpose::New) {
                        state.generation.said = Some(why);
                    }
                }
                if installable && helped(ui, help("canvas_generate"), |ui| ui.button("Install…")).clicked() {
                    state.offer_install();
                }
                if !state.generation.link.as_ref().is_some_and(|l| l.usable()) && helped(ui, help("canvas_generator_check"), |ui| ui.button("Check again")).clicked() {
                    state.check_generator();
                    state.generation.tried.clear();
                }
            });
        }
        if let Some(link) = state.generation.link.as_ref() {
            match link.note() {
                Some(note) => drop(note_line(ui, note, help("canvas_generator_check"))),
                None if !matches!(link, Link::Unchecked) => drop(ui.label(link.sentence())),
                None => {}
            }
        }
        install_offer(ui, state);
        if let Some(said) = &state.generation.said {
            note_line(ui, said.as_str(), help("canvas_generate"));
        }
        // What the Canvas needs of its generated picture at its size, and
        // what is done: asked of the generator when it is there, said
        // either way.
        let ready = state.generation.link.as_ref().and_then(|l| l.status()).is_some_and(|s| s.ready());
        match state.picture_need() {
            Some((face, Need::Extend)) => {
                let doing = if ready { "The generator is asked to extend it in its own style once the Canvas keeps its size a moment." } else { "Start the generator to extend it in its own style; until then the picture's edge is drawn on outwards." };
                note_line(ui, format!("The Canvas ({} by {}) reaches past the picture and its margin. {doing}", face[0], face[1]), help("canvas_generate"));
            }
            Some((face, Need::Simpler)) => {
                let doing = if ready { "The generator is asked for a simpler picture once the Canvas keeps its size a moment." } else { "Start the generator for a simpler picture; until then this one is drawn smaller, its smallest parts as single pieces." };
                note_line(ui, format!("The Canvas ({} by {}) is well below the size its picture was made for. {doing}", face[0], face[1]), help("canvas_generate"));
            }
            _ => {}
        }
        // (with one picture a face, a face's own picture is a picture too: the line said "No picture yet" over a box
        // whose six faces each had one, canvas106's per-face panel)
        let per_face = state.spec.canvas.is_some_and(|c| c.per_face);
        let pictured = state.spec.picture.drawable().is_some() || (per_face && state.spec.face_pictures.iter().any(|(_, p)| p.drawable().is_some()));
        if !pictured && !running {
            ui.label("No picture yet: the Canvas is blank until one is generated or a file is dropped on it.");
        }
    }
}

/// The Install offer: what is downloaded, from where, its size, and the
/// CUDA runtime ticked where an NVIDIA card has the memory; nothing is
/// downloaded until Install is pressed in it.
#[cfg(not(target_arch = "wasm32"))]
fn install_offer(ui: &mut Ui, state: &mut State) {
    use crate::generator::{seconds, size, Device};
    if !state.generation.offer_open {
        return;
    }
    let Some(status) = state.generation.link.as_ref().and_then(|l| l.status()).cloned() else {
        state.generation.offer_open = false;
        return;
    };
    let mut open = true;
    let (mut install, mut later) = (false, false);
    egui::Window::new("Install the picture generator").collapsible(false).resizable(false).open(&mut open).show(ui.ctx(), |ui| {
        ui.label(format!("The generator draws the Canvas's pictures on this computer with the model ERNIE-Image-Turbo (Apache-2.0), run by stable-diffusion.cpp (MIT). Install downloads them from their pinned releases on GitHub and Hugging Face, checks every file's SHA-256 against the list built into the generator, and keeps them in {}.", crate::generator::folder()));
        let card = status.gpu.clone().unwrap_or_else(|| "graphics card".into());
        if let Some(cuda) = status.pack("cuda").filter(|_| status.offer.contains(&"cuda")) {
            ui.checkbox(&mut state.generation.install_cuda, format!("CUDA runtime for the {card} ({}): pictures about twice as quick as through Vulkan", size(cuda.download)));
        }
        let names: Vec<&str> = status.offer.iter().copied().filter(|p| *p != "cuda" || state.generation.install_cuda).collect();
        ui.label(match (status.device, names.contains(&"cuda")) {
            (_, true) => format!("Pictures will be drawn on the {card} through CUDA."),
            (Device::Vulkan, false) => format!("Pictures will be drawn on the {card} through Vulkan."),
            (Device::Cpu, _) => format!("No graphics card here can hold the model, so pictures will be drawn on the processor: about {} each, at most {} pixels across.", seconds(status.seconds), status.most_side),
            _ => "Pictures will be drawn on the processor if no graphics card can hold the model.".into(),
        });
        let (download, disk) = status.sizes(&names);
        let free = status.disk_free.map_or_else(String::new, |f| format!("; {} free there", size(f)));
        ui.label(format!("In all: {} to download, {} on disk{free}.", size(download), size(disk)));
        if status.disk_free.is_some_and(|f| f < disk) {
            note_line(ui, format!("The disk has too little free space for the files, so Install would stop part of the way. Free {} on it, then press Install.", size(disk)), help("canvas_generate"));
        }
        ui.horizontal(|ui| {
            install = ui.button("Install").clicked();
            later = ui.button("Not now").clicked();
        });
    });
    if install {
        if let Err(why) = state.install_generator() {
            state.generation.said = Some(why);
        }
    }
    if !open || later {
        state.generation.offer_open = false;
    }
}
