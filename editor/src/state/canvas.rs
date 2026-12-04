//! The Canvas's picture (`brickloft_core::canvas`): a picture from a
//! file, and the generator's jobs, for the panel and MCP alike. The
//! picture is the form's (its `spec.picture`), and its colours are given
//! to the form's paint when it comes (see [`State::give_picture`]).

use super::*;
use brickloft_core::canvas::faces::{self, Face};
use brickloft_core::canvas::picture::{Need, Source};
// (read and generated pictures, which a browser page has none of)
#[cfg(not(target_arch = "wasm32"))]
use brickloft_core::canvas::picture;
use std::sync::Arc;

/// What the generator is doing, and has said, for the panel and MCP.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct Generation {
    /// the job running, if any
    pub job: Option<crate::generator::Job>,
    /// what is known of the service; `None` until asked
    pub link: Option<crate::generator::Link>,
    /// the last job's end, if it did not give a picture: its sentence
    pub said: Option<String>,
    /// since when the form being edited has needed its picture extended or
    /// made simpler, and for what face (so a drag is waited out)
    pub need: Option<([i32; 2], std::time::Instant)>,
    /// the faces a picture was asked for automatically and failed for, so
    /// that a failure is not asked again every second
    pub tried: Vec<[i32; 2]>,
    /// the face the job running draws for, in per-face mode; `None` for
    /// the form's own picture
    pub for_face: Option<Face>,
    /// the Install running, if any
    pub install: Option<crate::generator::Job>,
    /// whether the Install offer is open, and its CUDA box
    pub offer_open: bool,
    pub install_cuda: bool,
}

/// The colours a Canvas with a picture takes: the frame's, and one colour
/// for its face, the mean of the picture, opaque. Each brick of the face
/// is drawn in its own colour from the picture
/// (`brickloft_core::spec::Built::colours`), and its clearness is the
/// Canvas's Transparency (see `painting::pane_alpha`), so the face's colour
/// here is what a brick shows only where the picture gives it none.
/// `None` for a form with no Canvas, or no picture yet. For the panel and
/// MCP alike.
pub fn picture_colours(spec: &Spec) -> Option<Vec<crate::paint::Rgba>> {
    spec.canvas?;
    let source = spec.picture.drawable()?;
    let frame = crate::paint::palette("canvas").first().copied().unwrap_or(crate::paint::opaque([52, 52, 56]));
    let light = source.light();
    let mean: [f32; 3] = std::array::from_fn(|k| light.iter().map(|c| c[k] as f64).sum::<f64>() as f32 / light.len().max(1) as f32);
    Some(vec![frame, crate::paint::opaque(mean.map(brickloft_core::canvas::pixels::encode))])
}

/// A picture file being read behind the window (see
/// [`State::drop_picture`]): its name, the answer to come, and its bar.
#[cfg(not(target_arch = "wasm32"))]
pub struct Picturing {
    pub file: String,
    /// the face it is for, in per-face mode (see [`State::picture_target`])
    face: Option<Face>,
    answer: std::sync::mpsc::Receiver<Result<Source, String>>,
    pub progress: Arc<Progress>,
    pub began_ms: f64,
}

/// A path's file name, for what is said of it.
#[cfg(not(target_arch = "wasm32"))]
fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string())
}

/// A picture file at `path` (named `name`) read for a Canvas whose face is
/// `face`: read, decoded, shrunk to what is kept (`picture::KEPT`) and
/// kept as a PNG, then its least size across for that face found, which
/// is kept with it. The reading is three fifths of the bar.
#[cfg(not(target_arch = "wasm32"))]
fn read_picture(path: &std::path::Path, name: &str, face: [i32; 2]) -> Result<Source, String> {
    use brickloft_core::progress::{part, Stage};
    let source = part(0.0, 0.6, Stage::Reading, || {
        let size = std::fs::metadata(path).map_err(|e| format!("{name} cannot be read: {e}"))?.len();
        if size > crate::image_file::MOST_FILE {
            return Err(format!("{name} is {size} bytes, more than a picture is read at"));
        }
        let bytes = std::fs::read(path).map_err(|e| format!("{name} cannot be read: {e}"))?;
        crate::image_file::source(&bytes, face, None, None).map_err(|why| format!("{name} cannot be used: {why}"))
    })?;
    part(0.6, 1.0, Stage::Measuring, || picture::least_across(&source, face, brickloft_core::par::Threads::available()));
    Ok(source)
}

/// How long a Canvas must keep a size that needs a new picture before the
/// generator is asked for one: a drag of its dots passes through many.
#[cfg(not(target_arch = "wasm32"))]
const SETTLE: std::time::Duration = std::time::Duration::from_millis(1500);

/// What is said where a picture is given to a form with no Canvas, or
/// asked for one: what to choose, in the panel's words.
#[cfg(not(target_arch = "wasm32"))]
const NO_CANVAS: &str = "choose a box, a filled arch or a circle, set its Texture to Canvas";

impl State {
    /// Whether the form being edited is a Canvas.
    pub fn is_canvas(&self) -> bool {
        self.spec.canvas.is_some()
    }

    /// The faces of the form being edited that carry a canvas now
    /// ([`faces::faces`]), for the panel's list and MCP: worked out afresh
    /// each time, so that a face that appears or goes as the form is
    /// resized is listed or not at once.
    pub fn canvas_faces(&self) -> Vec<Face> {
        faces::faces(&self.full_spec())
    }

    /// Where a picture given now goes: with one picture a face
    /// (`Canvas::per_face`), the face picked in the panel or by MCP while it
    /// is there, or else the first listed; and `None`, the form's own
    /// picture, otherwise or where the form has no face now.
    pub fn picture_target(&self) -> Option<Face> {
        if !self.spec.canvas.is_some_and(|c| c.per_face) {
            return None;
        }
        let listed = self.canvas_faces();
        self.canvas_face.filter(|f| listed.contains(f)).or(listed.first().copied())
    }

    /// Give the form being edited, a Canvas, `source` as the picture of
    /// [`State::picture_target`]: its own, with its colours the frame's and
    /// the picture's (see [`picture_colours`]), or the face's. Undoable.
    pub fn give_picture(&mut self, source: Source) {
        let to = self.picture_target();
        self.give_picture_to(to, source);
    }

    /// Give `source` to the face `face` of the form being edited (its own
    /// picture, replacing any it had and kept while the face is gone), or
    /// with `None` to the form. Undoable.
    pub fn give_picture_to(&mut self, face: Option<Face>, source: Source) {
        self.record();
        match face {
            Some(face) => {
                self.spec.face_pictures.retain(|(f, _)| *f != face);
                self.spec.face_pictures.push((face, brickloft_core::canvas::picture::Picture { source: Some(Arc::new(source)), ..Default::default() }));
            }
            None => {
                self.spec.picture.source = Some(Arc::new(source));
                self.follow_picture_colours();
            }
        }
    }

    /// Take the face `face`'s own picture away, so that it shows the
    /// form's again. Undoable. Whether it had one.
    pub fn forget_face_picture(&mut self, face: Face) -> bool {
        if !self.spec.face_pictures.iter().any(|(f, _)| *f == face) {
            return false;
        }
        self.record();
        self.spec.face_pictures.retain(|(f, _)| *f != face);
        true
    }

    /// What a picture given to `face` (or the form, `None`) is said to be.
    /// (Said only where a file is read, which a browser page cannot do.)
    #[cfg(not(target_arch = "wasm32"))]
    fn picture_of_words(face: Option<Face>) -> String {
        face.map_or_else(|| "the Canvas's picture".to_string(), |f| format!("the picture of the Canvas's {} face", f.name()))
    }

    /// Set the form's colours to its picture's (see [`picture_colours`]):
    /// after a new picture.
    pub fn follow_picture_colours(&mut self) {
        if let Some(colours) = picture_colours(&self.spec) {
            (self.paint.mode, self.paint.colours) = (crate::paint::Mode::Pattern, colours);
        }
    }

    /// The face of the form being edited that a picture named `name` would
    /// cover: a Canvas with a flat face takes a picture; any other form
    /// says why not.
    /// With one picture a face, it is the size of the face `to`.
    #[cfg(not(target_arch = "wasm32"))]
    fn picture_face(&self, name: &str, to: Option<Face>) -> Result<[i32; 2], String> {
        let full = self.full_spec();
        let size = match to {
            Some(face) => faces::size_of(&full, face),
            None => brickloft_core::canvas::face_box(&full),
        };
        size.ok_or_else(|| format!("{name} is a picture, which is laid on a Canvas: {NO_CANVAS}, and drop the picture on it again."))
    }

    /// A picture file read from `path` (named over MCP), waited for, for
    /// the face `face` (by its name) where one is named, and otherwise as
    /// [`State::picture_target`] says.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_picture(&mut self, path: &std::path::Path, face: Option<&str>) -> Result<String, String> {
        let name = file_name(path);
        let to = self.face_asked(face)?;
        // (the face named is picked, in the panel too, as the player picks one there)
        self.canvas_face = to.or(self.canvas_face);
        let size = self.picture_face(&name, to)?;
        let source = read_picture(path, &name, size)?;
        self.give_picture_to(to, source);
        Ok(format!("{name} is {}", Self::picture_of_words(to)))
    }

    /// The face named `name` over MCP, which must be one the form has now
    /// with one picture a face on; or [`State::picture_target`] where none
    /// is named.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn face_asked(&self, name: Option<&str>) -> Result<Option<Face>, String> {
        let Some(name) = name else { return Ok(self.picture_target()) };
        let face = Face::named(name).ok_or_else(|| format!("face is one of front, back, left, right, top or bottom, not {name:?}"))?;
        if !self.spec.canvas.is_some_and(|c| c.per_face) {
            return Err("A face's own picture needs one picture per face: set the Canvas's per_face to 1 (One picture per face in the panel), then name the face again.".into());
        }
        let listed = self.canvas_faces();
        if !listed.contains(&face) {
            let names: Vec<&str> = listed.iter().map(|f| f.name()).collect();
            return Err(format!("the form has no {} face with a canvas now (it is too small there, or not a flat face); its faces are: {}", face.name(), names.join(", ")));
        }
        Ok(Some(face))
    }

    /// A picture file dropped or pasted on the window: read behind the
    /// window, as a job with its bar, and made the picture of the form
    /// being edited once it has been ([`State::poll_picturing`]). A small
    /// file is waited for as long as [`State::patience_ms`] says, so that it
    /// shows in the frame it was dropped in.
    ///
    /// Read in the frame, a photograph of 3000 by 3000 pixels held the
    /// window still for over a second with nothing shown (the user,
    /// 2026-11-23: "the loading bar disappeared for a long moment before it
    /// did"): 340 ms to decode, 180 to shrink to what is kept, 110 to keep
    /// it as a PNG, and the size check (`picture::least_across`). All of
    /// it is done here, the size check for the Canvas's face too, so that
    /// the build that follows finds it kept.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn drop_picture(&mut self, path: &std::path::Path) {
        let name = file_name(path);
        let to = self.picture_target();
        let face = match self.picture_face(&name, to) {
            Ok(face) => face,
            Err(why) => return self.alert = Some(("Cannot use the picture", why)),
        };
        let (answer_to, answer) = std::sync::mpsc::channel();
        let progress = Progress::new();
        progress.set_stage(brickloft_core::progress::Stage::Reading);
        let (theirs, at, named) = (progress.clone(), path.to_path_buf(), name.clone());
        std::thread::spawn(move || {
            if let Ok(read) = brickloft_core::progress::run(&theirs, || read_picture(&at, &named, face)) {
                let _ = answer_to.send(read);
            }
        });
        let picturing = Picturing { file: name, face: to, answer, progress, began_ms: crate::now_ms() };
        match picturing.answer.recv_timeout(std::time::Duration::from_secs_f64(self.patience_ms.max(0.0) / 1000.0)) {
            Ok(read) => self.take_read_picture(read, &picturing.file, to),
            Err(_) => self.picturing = Some(picturing),
        }
    }

    /// Make a picture file read behind the window the picture of the form
    /// being edited, once it has been. Returns whether it was. Called once
    /// a frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll_picturing(&mut self) -> bool {
        let Some(picturing) = self.picturing.take() else { return false };
        match picturing.answer.try_recv() {
            Ok(read) => self.take_read_picture(read, &picturing.file, picturing.face),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.picturing = Some(picturing);
                return false;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.alert = Some(("Cannot use the picture", format!("{} could not be read", picturing.file))),
        }
        true
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn take_read_picture(&mut self, read: Result<Source, String>, name: &str, to: Option<Face>) {
        match read {
            Ok(source) => {
                self.give_picture_to(to, source);
                self.toast = Some((format!("{name} is {}", Self::picture_of_words(to)), None));
            }
            Err(why) => self.alert = Some(("Cannot use the picture", why)),
        }
    }

    /// Ask the generator for a picture for the form being edited: a new
    /// one from its prompt and seed, or its picture extended or made
    /// simpler. Refused, saying why, while one is being made, without a
    /// prompt, or on a Canvas too small for a picture.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn generate(&mut self, purpose: crate::generator::Purpose) -> Result<(), String> {
        let to = self.picture_target();
        self.generate_for(purpose, to)
    }

    /// [`State::generate`] for the face `to` (`None`, the form's own
    /// picture): its size, and the picture it has for Extend. The prompt
    /// and seed are the form's.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn generate_for(&mut self, purpose: crate::generator::Purpose, to: Option<Face>) -> Result<(), String> {
        use crate::generator::{Ask, Job, Purpose};
        if self.generation.job.is_some() {
            return Err("A picture is being made already: wait for it, or press Cancel.".into());
        }
        if self.generation.install.is_some() {
            return Err("The generator is being installed: wait for the Install to finish, then press Generate.".into());
        }
        // (a generator known not to draw here says why at once, rather than being started to say it)
        if let Some(note) = self.generation.link.as_ref().filter(|l| !l.usable() && !matches!(l, crate::generator::Link::Unchecked)).and_then(|l| l.note()) {
            return Err(note);
        }
        let full = self.full_spec();
        let size = match to {
            Some(f) => faces::size_of(&full, f),
            None => brickloft_core::canvas::face_box(&full),
        };
        let Some(face) = size else { return Err(format!("A picture is laid on a Canvas: {NO_CANVAS}, then press Generate.")) };
        if face[0].min(face[1]) < picture::LEAST {
            let which = to.map_or_else(|| "The Canvas".to_string(), |f| format!("The Canvas's {} face", f.name()));
            return Err(format!("{which} is {} by {} microbricks, too small for a picture to read. Make it at least {} across each way.", face[0], face[1], picture::LEAST));
        }
        let picture = to.map_or(&self.spec.picture, |f| faces::picture_of(&self.spec, f));
        let made = self.spec.picture.source.as_ref().and_then(|s| s.made_from.clone());
        let (prompt, seed) = match (purpose, picture.source.as_ref().and_then(|s| s.made_from.clone()).or(made)) {
            // (a picture extended or made simpler keeps what it was made from, so it is the same subject)
            (Purpose::Extend | Purpose::Simpler, Some(made)) => made,
            _ => (self.spec.picture.prompt.trim().to_string(), self.spec.picture.seed),
        };
        if prompt.is_empty() {
            return Err("Type what the Canvas should show in Prompt (or choose a preset), then press Generate.".into());
        }
        // (the picture asked at the face's own shape, filling it: see `picture::full_prompt`)
        let shape = brickloft_core::canvas::picture_shape(&full);
        let ask = match purpose {
            Purpose::Extend => {
                let source = picture.drawable().ok_or("There is no picture to extend.")?;
                // (the new picture: the face's shape now, in the cells the old one was made for, the old whole in its middle)
                let span = picture::extended(source, face);
                Ask { purpose, prompt, seed, design: source.design, span, shape, from: Some((source.png.clone(), source.span)) }
            }
            _ => Ask { purpose, prompt, seed, design: face, span: face, shape, from: None },
        };
        self.generation.said = None;
        self.generation.for_face = to;
        self.generation.job = Some(Job::start(ask));
        Ok(())
    }

    /// Stop the picture being made, if one is.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn cancel_generation(&mut self) -> bool {
        match self.generation.job.as_ref().or(self.generation.install.as_ref()) {
            Some(job) => {
                job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    /// Install the generator's packs offered, with CUDA only if ticked:
    /// the offer's Install button. Refused while a picture or an Install runs.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn install_generator(&mut self) -> Result<(), String> {
        if self.generation.job.is_some() || self.generation.install.is_some() {
            return Err("The generator is busy: wait for it to finish, then press Install.".into());
        }
        let Some(status) = self.generation.link.as_ref().and_then(|l| l.status()) else { return Err("The generator has not answered yet: press Generate first, which starts it.".into()) };
        let packs: Vec<String> = status.offer.iter().filter(|p| **p != "cuda" || self.generation.install_cuda).map(|p| p.to_string()).collect();
        if packs.is_empty() {
            return Err(status.note().unwrap_or_else(|| "There is nothing to install.".into()));
        }
        self.generation.said = None;
        self.generation.offer_open = false;
        self.generation.install = Some(crate::generator::Job::install(packs));
        Ok(())
    }

    /// Open the Install offer, its CUDA box ticked where it is offered.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn offer_install(&mut self) {
        self.generation.install_cuda = self.generation.link.as_ref().and_then(|l| l.status()).is_some_and(|s| s.offer.contains(&"cuda"));
        self.generation.offer_open = true;
    }

    /// Ask the service whether it is there, now (the panel's Check again,
    /// and when the Canvas's controls are first shown): a refused
    /// connection on the loopback answers at once.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn check_generator(&mut self) {
        self.generation.link = Some(crate::generator::health());
    }

    /// Once a frame: take what the generator's job has said, and give a
    /// finished picture to the form it was for; and where the Canvas has
    /// needed its picture extended or made simpler for a moment and the
    /// generator is ready, ask for it. Whether the form changed.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll_generation(&mut self) -> bool {
        use crate::generator::{Job, Purpose, Update};
        let mut changed = false;
        // (the picture's job and the Install's alike: progress kept on the job, what the service said kept as the link,
        // and the end taken once)
        let take = |slot: &mut Option<Job>, link: &mut Option<crate::generator::Link>| -> Option<(Job, Update)> {
            let job = slot.as_mut()?;
            let mut end = None;
            while let Ok(update) = job.updates.try_recv() {
                match update {
                    Update::Progress(stage, share, eta) => (job.stage, job.share, job.eta) = (stage, share, eta),
                    Update::Link(l) => *link = Some(l),
                    other => end = Some(other),
                }
            }
            end.map(|e| (slot.take().expect("a job"), e))
        };
        if let Some((job, end)) = take(&mut self.generation.job, &mut self.generation.link) {
            let ask = job.ask.expect("a picture's job has its request");
            match end {
                Update::Done(png) => changed = self.finish_generation(&ask, &png),
                Update::Failed(why) => {
                    if ask.purpose != Purpose::New {
                        self.generation.tried.push(ask.design);
                    }
                    self.generation.said = Some(why);
                }
                Update::Cancelled => self.generation.said = Some("Cancelled: the Canvas keeps the picture it had.".into()),
                _ => {}
            }
        }
        if let Some((_, end)) = take(&mut self.generation.install, &mut self.generation.link) {
            self.generation.said = Some(match end {
                Update::Installed => "The generator is installed and its files checked: press Generate for a picture.".into(),
                Update::Failed(why) => why,
                _ => "Install cancelled: the files already downloaded and checked are kept, and Install goes on from them.".into(),
            });
        }
        // (a Canvas stretched past its picture's margin, or shrunk well below it: asked for once it has kept its size a moment)
        let need = self.picture_need();
        match need {
            Some((face, Need::Extend | Need::Simpler)) if self.generation.job.is_none() && self.generation.install.is_none() && !self.generation.tried.contains(&face) => {
                let since = match self.generation.need {
                    Some((f, t)) if f == face => t,
                    _ => {
                        self.generation.need = Some((face, std::time::Instant::now()));
                        return changed;
                    }
                };
                // (only where the generator is running and ready: a Canvas resized never starts it, or its 10 GB model)
                if since.elapsed() >= SETTLE && self.generation.link.as_ref().and_then(|l| l.status()).is_some_and(|s| s.ready()) {
                    let purpose = if need.is_some_and(|n| n.1 == Need::Simpler) { Purpose::Simpler } else { Purpose::Extend };
                    // (the form's own picture: what it needs is measured on it, see `picture_need`)
                    if let Err(why) = self.generate_for(purpose, None) {
                        self.generation.said = Some(why);
                        self.generation.tried.push(face);
                    }
                    self.generation.need = None;
                }
            }
            _ => self.generation.need = None,
        }
        changed
    }

    /// The face of the form being edited and what its picture needs, for
    /// a Canvas with a generated picture. A picture from a file is not
    /// asked of the generator again: it is the player's, and covers the
    /// face from its middle whatever its size.
    pub fn picture_need(&self) -> Option<([i32; 2], Need)> {
        if !self.is_canvas() || self.spec.picture.drawable().is_none_or(|s| s.made_from.is_none()) {
            return None;
        }
        let full = self.full_spec();
        let face = brickloft_core::canvas::face_box(&full)?;
        Some((face, brickloft_core::canvas::picture_view(&full)?.need))
    }

    /// Give a finished picture to the form being edited, if it is still a
    /// Canvas (the player may have moved to another form).
    #[cfg(not(target_arch = "wasm32"))]
    fn finish_generation(&mut self, ask: &crate::generator::Ask, png: &[u8]) -> bool {
        use crate::generator::Purpose;
        let made_from = Some((ask.prompt.clone(), ask.seed));
        let source = match crate::image_file::source(png, ask.design, Some(ask.span), made_from) {
            Ok(s) => s,
            Err(why) => {
                self.generation.said = Some(format!("The generator's picture could not be read ({why}). Press Generate to try again."));
                return false;
            }
        };
        if self.is_canvas() {
            // (to the face it was asked for, kept even if the face has gone meanwhile, as a face's picture is)
            let to = self.generation.for_face.take();
            self.give_picture_to(to, source);
            // (the next picture asked for is another: the seed moves on, as trellis.md 3.4 has it)
            if ask.purpose == Purpose::New {
                self.spec.picture.seed = self.spec.picture.seed.wrapping_add(1);
            }
            self.toast = Some((to.map_or_else(|| "The picture is on the Canvas".to_string(), |f| format!("The picture is on the Canvas's {} face", f.name())), None));
            return true;
        }
        self.generation.said = Some("The picture was made, but the form it was for is no longer being edited: select it and press Generate again.".into());
        false
    }

    /// What MCP's `get_workspace` says of the form's picture.
    pub fn picture_summary(&self) -> Option<serde_json::Value> {
        let canvas = self.spec.canvas?;
        let picture = &self.spec.picture;
        let source = picture.source.as_deref();
        let need = self.picture_need().map(|(_, n)| match n {
            Need::Nothing => "nothing",
            Need::Extend => "extend",
            Need::Simpler => "simpler",
        });
        #[cfg(not(target_arch = "wasm32"))]
        let generation = match self.generation.job.as_ref().or(self.generation.install.as_ref()) {
            Some(job) => serde_json::json!({ "state": if job.ask.is_some() { "running" } else { "installing" }, "stage": job.stage, "share": (job.share * 100.0).round() / 100.0, "eta_seconds": job.eta.map(|e| e.round()) }),
            None => serde_json::json!({ "state": "idle", "said": self.generation.said, "generator": self.generation.link.as_ref().map(|l| l.sentence()) }),
        };
        #[cfg(target_arch = "wasm32")]
        let generation = serde_json::json!({ "state": "unavailable", "said": "The browser build has no generator." });
        // (the faces with a canvas now, each with its size and whose picture it shows; and the faces' own pictures kept
        // for faces the form does not have now)
        let full = self.full_spec();
        let listed = faces::faces(&full);
        let described = |p: &brickloft_core::canvas::picture::Picture| p.source.as_deref().map(|s| serde_json::json!({ "pixels": [s.image.w, s.image.h], "made_for": s.design, "made_from": s.made_from.as_ref().map(|(p, seed)| serde_json::json!({ "prompt": p, "seed": seed })) }));
        let faces: Vec<serde_json::Value> = listed
            .iter()
            .map(|&f| {
                let own = self.spec.face_pictures.iter().find(|(g, _)| *g == f).map(|(_, p)| p);
                serde_json::json!({ "face": f.name(), "size": faces::size_of(&full, f), "picture": if canvas.per_face { own.and_then(described) } else { None }, "shows": if canvas.per_face && own.is_some() { "its own" } else { "the form's" } })
            })
            .collect();
        let kept: Vec<&str> = self.spec.face_pictures.iter().filter(|(f, _)| !listed.contains(f)).map(|(f, _)| f.name()).collect();
        let style = brickloft_core::canvas::STYLES.iter().find(|s| s.0 == canvas.style).map_or("", |s| s.1);
        let shapes = brickloft_core::canvas::SHAPES.iter().find(|s| s.0 == canvas.shapes).map_or("", |s| s.1);
        Some(serde_json::json!({
            "style": style,
            "shapes": shapes,
            "detail": canvas.detail,
            "block": canvas.block,
            "transparency": canvas.transparency,
            "per_face": canvas.per_face,
            "faces": faces,
            "picked_face": self.picture_target().map(|f| f.name()),
            "kept_for_faces_gone": kept,
            "prompt": picture.prompt,
            "seed": picture.seed,
            // (a picture from the generator says what it was made from; one from a file, null)
            "picture": source.map(|s| serde_json::json!({ "pixels": [s.image.w, s.image.h], "made_for": s.design, "span": s.span, "made_from": s.made_from.as_ref().map(|(p, seed)| serde_json::json!({ "prompt": p, "seed": seed })) })),
            "needs": need,
            "keeps_all_shapes_from": brickloft_core::canvas::picture_needs(&self.full_spec()),
            "coarser_because": brickloft_core::canvas::picture_notice(&self.full_spec()),
            "generation": generation,
        }))
    }
}
