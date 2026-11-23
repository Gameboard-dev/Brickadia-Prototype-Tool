//! Stained glass drawn from a picture (`brickloft_core::glass::pictorial`):
//! a picture from a file, and the generator's jobs, for the panel and MCP
//! alike. The picture is the form's (its `spec.picture`), and its colours
//! are given to the form's paint when it comes (see [`State::give_picture`]).

use super::*;
use brickloft_core::glass::pictorial::{self, Need, Source};
use brickloft_core::glass::Subject;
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
}

/// The colours a form drawn from a picture takes: stained glass's lead,
/// for its frame, and one colour for its glass, the mean of the picture,
/// as clear as stained glass starts (see `crate::paint::STAINED_ALPHA`).
/// Each brick of the glass is drawn in its own colour from the picture
/// (`brickloft_core::spec::Built::tints`), and takes only its clearness
/// from this second colour, so that one alpha makes the whole picture
/// clearer or more solid. `None` for a form not drawn from a picture, or
/// with none yet. For the panel and MCP alike.
pub fn picture_colours(spec: &Spec) -> Option<Vec<crate::paint::Rgba>> {
    spec.glass.filter(|g| g.subject.from_picture())?;
    let source = spec.picture.drawable()?;
    let lead = crate::paint::palette("stained glass").first().copied().unwrap_or(crate::paint::opaque([52, 52, 56]));
    let light = source.light();
    let mean: [f32; 3] = std::array::from_fn(|k| light.iter().map(|c| c[k] as f64).sum::<f64>() as f32 / light.len().max(1) as f32);
    let [r, g, b] = mean.map(brickloft_core::glass::pixels::encode);
    Some(vec![lead, [r, g, b, crate::paint::STAINED_ALPHA]])
}

/// A picture file being read behind the window (see
/// [`State::drop_picture`]): its name, the answer to come, and its bar.
#[cfg(not(target_arch = "wasm32"))]
pub struct Picturing {
    pub file: String,
    answer: std::sync::mpsc::Receiver<Result<Source, String>>,
    pub progress: Arc<Progress>,
    pub began_ms: f64,
}

/// A path's file name, for what is said of it.
#[cfg(not(target_arch = "wasm32"))]
fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string())
}

/// A picture file at `path` (named `name`) read for a window whose face is
/// `face`: read, decoded, shrunk to what is kept (`pictorial::KEPT`) and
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
    part(0.6, 1.0, Stage::Measuring, || pictorial::least_across(&source, face, brickloft_core::par::Threads::available()));
    Ok(source)
}

/// How long a window must keep a size that needs a new picture before the
/// generator is asked for one: a drag of its dots passes through many.
#[cfg(not(target_arch = "wasm32"))]
const SETTLE: std::time::Duration = std::time::Duration::from_millis(1500);

impl State {
    /// Whether the form being edited is stained glass asked to be drawn
    /// from a picture, and which subject.
    pub fn pictorial_subject(&self) -> Option<Subject> {
        self.spec.glass.filter(|g| g.stained() && g.subject.from_picture()).map(|g| g.subject)
    }

    /// Give the form being edited `source` as its picture, its subject
    /// `subject`, and its colours the lead and the picture's glass (see
    /// [`picture_colours`]). Undoable.
    pub fn give_picture(&mut self, source: Source, subject: Subject) {
        self.record();
        self.spec.picture.source = Some(Arc::new(source));
        if let Some(glass) = self.spec.glass.as_mut() {
            glass.subject = subject;
        }
        self.follow_picture_colours();
    }

    /// Set the form's colours to its picture's (see [`picture_colours`]):
    /// after a new picture.
    pub fn follow_picture_colours(&mut self) {
        if let Some(colours) = picture_colours(&self.spec) {
            (self.paint.mode, self.paint.colours) = (crate::paint::Mode::Pattern, colours);
        }
    }

    /// The face of the form being edited that a picture named `name` would
    /// cover: a stained window with a flat face takes a picture; any other
    /// form says why not.
    #[cfg(not(target_arch = "wasm32"))]
    fn picture_face(&self, name: &str) -> Result<[i32; 2], String> {
        let full = self.full_spec();
        let stained = full.glass.is_some_and(|g| g.stained()) && brickloft_core::glass::takes_pictures(&full);
        if !stained {
            return Err(format!("{name} is a picture, which goes in a stained-glass window: choose a filled circle, arch or box, set its Texture to Glass, Kind to Stained Glass, and drop the picture on it again."));
        }
        brickloft_core::glass::face_box(&full).ok_or_else(|| "this form has no flat face for a picture".into())
    }

    /// A picture file read from `path` (named over MCP), waited for.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_picture(&mut self, path: &std::path::Path) -> Result<String, String> {
        let name = file_name(path);
        let face = self.picture_face(&name)?;
        let source = read_picture(path, &name, face)?;
        self.give_picture(source, Subject::Image);
        Ok(format!("{name} is the window's picture"))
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
    /// it as a PNG, and the size check (`pictorial::least_across`). All of
    /// it is done here, the size check for the window's face too, so that
    /// the build that follows finds it kept.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn drop_picture(&mut self, path: &std::path::Path) {
        let name = file_name(path);
        let face = match self.picture_face(&name) {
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
        let picturing = Picturing { file: name, answer, progress, began_ms: crate::now_ms() };
        match picturing.answer.recv_timeout(std::time::Duration::from_secs_f64(self.patience_ms.max(0.0) / 1000.0)) {
            Ok(read) => self.take_read_picture(read, &picturing.file),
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
            Ok(read) => self.take_read_picture(read, &picturing.file),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.picturing = Some(picturing);
                return false;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.alert = Some(("Cannot use the picture", format!("{} could not be read", picturing.file))),
        }
        true
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn take_read_picture(&mut self, read: Result<Source, String>, name: &str) {
        match read {
            Ok(source) => {
                self.give_picture(source, Subject::Image);
                self.toast = Some((format!("{name} is the window's picture"), None));
            }
            Err(why) => self.alert = Some(("Cannot use the picture", why)),
        }
    }

    /// Ask the generator for a picture for the form being edited: a new
    /// one from its prompt and seed, or its picture extended or made
    /// simpler. Refused, saying why, while one is being made, without a
    /// prompt, or on a window too small for a picture.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn generate(&mut self, purpose: crate::generator::Purpose) -> Result<(), String> {
        use crate::generator::{Ask, Job, Purpose};
        if self.generation.job.is_some() {
            return Err("A picture is being made already: wait for it, or press Cancel.".into());
        }
        let full = self.full_spec();
        if !full.glass.is_some_and(|g| g.stained()) {
            return Err("Only stained glass is drawn from a picture: set the Texture to Glass and Kind to Stained Glass.".into());
        }
        let Some(face) = brickloft_core::glass::face_box(&full) else { return Err("This form has no flat face for a picture: choose a filled circle, arch or box.".into()) };
        if face[0].min(face[1]) < pictorial::LEAST {
            return Err(format!("The window is {} by {} microbricks, too small for a picture to read. Make it at least {} across each way.", face[0], face[1], pictorial::LEAST));
        }
        let picture = &self.spec.picture;
        let (prompt, seed) = match (purpose, picture.source.as_ref().and_then(|s| s.made_from.clone())) {
            // (a picture extended or made simpler keeps what it was made from, so it is the same subject)
            (Purpose::Extend | Purpose::Simpler, Some(made)) => made,
            _ => (picture.prompt.trim().to_string(), picture.seed),
        };
        if prompt.is_empty() {
            return Err("Type what the window should show in Prompt (or choose a preset), then press Generate.".into());
        }
        // (the picture asked at the window's own shape, filling it: see `pictorial::full_prompt`)
        let shape = brickloft_core::glass::picture_shape(&full);
        let ask = match purpose {
            Purpose::Extend => {
                let source = picture.drawable().ok_or("There is no picture to extend.")?;
                // (the new picture: the window's shape now, in the cells the old one was made for, the old whole in its middle)
                let span = pictorial::extended(source, face);
                Ask { purpose, prompt, seed, design: source.design, span, shape, from: Some((source.png.clone(), source.span)) }
            }
            _ => Ask { purpose, prompt, seed, design: face, span: face, shape, from: None },
        };
        self.generation.said = None;
        self.generation.job = Some(Job::start(ask));
        Ok(())
    }

    /// Stop the picture being made, if one is.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn cancel_generation(&mut self) -> bool {
        match &self.generation.job {
            Some(job) => {
                job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    /// Ask the service whether it is there, now (the panel's Check again,
    /// and when the Generated subject is first shown): a refused
    /// connection on the loopback answers at once.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn check_generator(&mut self) {
        self.generation.link = Some(crate::generator::health());
    }

    /// Once a frame: take what the generator's job has said, and give a
    /// finished picture to the form it was for; and where the window has
    /// needed its picture extended or made simpler for a moment and the
    /// generator is ready, ask for it. Whether the form changed.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll_generation(&mut self) -> bool {
        use crate::generator::{Link, Purpose, Update};
        let mut changed = false;
        if let Some(job) = self.generation.job.as_mut() {
            let mut end = None;
            while let Ok(update) = job.updates.try_recv() {
                match update {
                    Update::Progress(stage, share) => (job.stage, job.share) = (stage, share),
                    other => end = Some(other),
                }
            }
            if let Some(end) = end {
                let job = self.generation.job.take().expect("a job");
                match end {
                    Update::Done(png) => changed = self.finish_generation(&job.ask, &png),
                    Update::Failed(why) => {
                        if job.ask.purpose != Purpose::New {
                            self.generation.tried.push(job.ask.design);
                        }
                        self.generation.said = Some(why);
                    }
                    Update::Cancelled => self.generation.said = Some("Cancelled: the window keeps the picture it had.".into()),
                    Update::Progress(..) => {}
                }
            }
        }
        // (a window stretched past its picture's margin, or shrunk well below it: asked for once it has kept its size a moment)
        let need = self.picture_need();
        match need {
            Some((face, Need::Extend | Need::Simpler)) if self.generation.job.is_none() && !self.generation.tried.contains(&face) => {
                let since = match self.generation.need {
                    Some((f, t)) if f == face => t,
                    _ => {
                        self.generation.need = Some((face, std::time::Instant::now()));
                        return changed;
                    }
                };
                if since.elapsed() >= SETTLE && matches!(self.generation.link, Some(Link::Ready(_))) {
                    let purpose = if need.is_some_and(|n| n.1 == Need::Simpler) { Purpose::Simpler } else { Purpose::Extend };
                    if let Err(why) = self.generate(purpose) {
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
    /// a Generated window with a picture.
    pub fn picture_need(&self) -> Option<([i32; 2], Need)> {
        if self.pictorial_subject() != Some(Subject::Generated) {
            return None;
        }
        let full = self.full_spec();
        let face = brickloft_core::glass::face_box(&full)?;
        Some((face, brickloft_core::glass::picture_view(&full)?.need))
    }

    /// Give a finished picture to the form being edited, if it is still a
    /// Generated window (the player may have moved to another form: the
    /// picture then goes to the first form drawn from that prompt).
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
        if self.pictorial_subject() == Some(Subject::Generated) {
            self.give_picture(source, Subject::Generated);
            // (the next picture asked for is another: the seed moves on, as trellis.md 3.4 has it)
            if ask.purpose == Purpose::New {
                self.spec.picture.seed = self.spec.picture.seed.wrapping_add(1);
            }
            self.toast = Some(("The picture is in the window".into(), None));
            return true;
        }
        self.generation.said = Some("The picture was made, but the form it was for is no longer being edited: select it and press Generate again.".into());
        false
    }

    /// What MCP's `get_workspace` says of the form's picture.
    pub fn picture_summary(&self) -> Option<serde_json::Value> {
        let subject = self.pictorial_subject()?;
        let picture = &self.spec.picture;
        let source = picture.source.as_deref();
        let need = self.picture_need().map(|(_, n)| match n {
            Need::Nothing => "nothing",
            Need::Extend => "extend",
            Need::Simpler => "simpler",
        });
        #[cfg(not(target_arch = "wasm32"))]
        let generation = match &self.generation.job {
            Some(job) => serde_json::json!({ "state": "running", "stage": job.stage, "share": (job.share * 100.0).round() / 100.0 }),
            None => serde_json::json!({ "state": "idle", "said": self.generation.said, "generator": self.generation.link.as_ref().map(|l| l.sentence()) }),
        };
        #[cfg(target_arch = "wasm32")]
        let generation = serde_json::json!({ "state": "unavailable", "said": "The browser build has no generator." });
        Some(serde_json::json!({
            "subject": if subject == Subject::Generated { "generated" } else { "image" },
            "prompt": picture.prompt,
            "seed": picture.seed,
            "picture": source.map(|s| serde_json::json!({ "pixels": [s.image.w, s.image.h], "made_for": s.design, "span": s.span, "made_from": s.made_from.as_ref().map(|(p, seed)| serde_json::json!({ "prompt": p, "seed": seed })) })),
            "needs": need,
            "keeps_all_shapes_from": brickloft_core::glass::picture_needs(&self.full_spec()),
            "coarser_because": brickloft_core::glass::picture_notice(&self.full_spec()),
            "generation": generation,
        }))
    }
}
