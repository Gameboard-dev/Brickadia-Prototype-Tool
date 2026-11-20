//! The Imported form: a mesh opened, dropped or pasted, read behind the window.

use super::*;

/// Read the mesh file at `path` and keep it in the imports folder.
pub(super) fn read_mesh(path: &str) -> Result<OpenedMesh, brickloft_core::mesh::MeshError> {
    let (name, up, made) = crate::import::adopt(std::path::Path::new(path))?;
    let smooth = if made { brickloft_core::mesh::form::USUAL_SMOOTH } else { 0 };
    Ok((crate::import::open(&name, up, smooth)?, name, up, made))
}

impl State {
    /// Open the mesh file at `path` (see `crate::import`). With `add`, or
    /// if the form being edited is not an Imported one, it is added to
    /// the workspace as a new form; otherwise it takes the place of the
    /// mesh of the form being edited, which keeps its size and settings.
    ///
    /// A file that cannot be read changes nothing, and why is said where
    /// a form's problem is said if the form is an Imported one, and in a
    /// notice otherwise.
    pub fn open_mesh(&mut self, path: &str, add: bool) {
        // (a path copied from a file manager comes in quotation marks)
        let opened = read_mesh(path.trim().trim_matches('"'));
        self.take_mesh(opened, add);
    }

    /// The second half of [`State::open_mesh`]: the mesh read, made a form.
    pub(super) fn take_mesh(&mut self, opened: Result<OpenedMesh, brickloft_core::mesh::MeshError>, add: bool) {
        let (mesh, name, up, made) = match opened {
            Ok(opened) => opened,
            Err(why) if self.form == Menu::Imported && !add => return self.problem = Some(why.to_string()),
            Err(why) => return self.alert = Some(("Cannot open the mesh", why.to_string())),
        };
        self.toast = Some((format!("Opened a mesh of {} triangles{}", mesh.triangles(), if mesh.coloured() { ", with its colours" } else { "" }), None));
        // A mesh that looks made by a network from a picture trails scraps of ground and stray lumps, loose or on a
        // thread: it starts with pieces under a quarter of its length dropped. (Of its length as it is opened: the
        // setting is in microbricks, and is there to be changed.) Any other mesh starts with everything kept.
        let loose = if made { (USUAL_MESH_RADIUS / 2.0) as i32 } else { 0 };
        // (and with its surface smoothed, which takes off the bumps such a mesh is drawn with: see `brickloft_core::mesh::smooth`)
        let smooth = if made { brickloft_core::mesh::form::USUAL_SMOOTH } else { 0 };
        let import = brickloft_core::mesh::Import { name, up, smooth, mesh: Some(mesh), ..self.spec.import.clone() };
        if add || self.form != Menu::Imported {
            // As the editor starts a form, with a brick size chosen to keep within a budget. But with bricks priced at
            // nothing: a price buys a third fewer bricks for twice the discrepancy on a mesh (docs/algorithm.md, 7.13),
            // and closeness comes first.
            let mut spec = Spec { form: Form::Imported, radius: USUAL_MESH_RADIUS, fill: true, simplify: 0.0, grain: 0, import: brickloft_core::mesh::Import { fitter: Default::default(), loose, colours: brickloft_core::mesh::form::USUAL_COLOURS, ..import }, ..Spec::default() };
            spec.points = usual_points(Menu::Imported, half_height(Menu::Imported, &spec)).0;
            self.add_form(spec);
        } else {
            self.spec.import = brickloft_core::mesh::Import { loose: if made { loose.max(import.loose) } else { import.loose }, ..import };
            // (built behind the window, like any change to a mesh)
            self.build_ms = 4.0 * SLOW_BUILD_MS;
            self.built_from = None;
        }
        self.paint = crate::import::paint_of(&self.spec).unwrap_or_default();
        self.problem = None;
        self.scene += 1;
    }

    /// A file dropped on the window or pasted with Ctrl+V, whichever form
    /// is being edited: a prefab's forms are pasted, a mesh is opened as a
    /// new Imported form, and any other file is refused with a notice.
    /// (There is no pane for opening a file: these two gestures are the
    /// way in, so they take both kinds.)
    #[cfg(not(target_arch = "wasm32"))]
    pub fn take_file(&mut self, path: &std::path::Path) {
        let kind = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        match kind.as_str() {
            "brz" => match crate::brz::read_any_file(path) {
                Ok((forms, None)) => {
                    self.record();
                    let count = forms.len();
                    self.paste(forms);
                    self.toast = Some((format!("Pasted {count} form{}", if count == 1 { "" } else { "s" }), None));
                }
                // A prefab made in the game: its bricks as Bricks forms, and
                // what was left out named, shown in the panel and kept in
                // the list of missing bricks (see `missing`).
                Ok((forms, Some(pasted))) => {
                    self.record();
                    self.paste(forms);
                    let mut said = pasted.message();
                    self.left_out = pasted.left_out.clone();
                    if !pasted.left_out.is_empty() {
                        let names: Vec<String> = pasted.left_out.iter().map(|l| l.0.clone()).collect();
                        #[cfg(not(target_arch = "wasm32"))]
                        match crate::missing::add(&names) {
                            Ok(()) => said.push_str(" Their names are kept in missing-bricks.txt."),
                            Err(why) => said.push_str(&format!(" Their names could not be kept: {why}.")),
                        }
                    }
                    if pasted.left_out.is_empty() && pasted.components == 0 && pasted.other_grids == 0 {
                        self.toast = Some((said, None));
                    } else {
                        self.alert = Some(("Pasted, with bricks left out", said));
                    }
                }
                Err(why) => self.alert = Some(("Cannot paste", why)),
            },
            "glb" | "obj" | "ply" => self.drop_mesh(path),
            _ => self.alert = Some(("Cannot open the file", format!("{} is not a prefab (.brz) or a mesh (.glb, .obj or .ply)", path.display()))),
        }
    }

    /// A mesh dropped or pasted: opened as a mesh. It becomes the mesh
    /// of the form being edited if that is an Imported form still waiting
    /// for its file, and a new form otherwise.
    ///
    /// The file is read on another thread, with a progress bar: a 10 MB
    /// file took a quarter of a second, so the largest that is read, 400
    /// MB, would take about ten. It is waited for here for as long as
    /// [`State::patience_ms`] says, so that a small file opens in the
    /// frame it was dropped in, and is otherwise made a form once it has
    /// been read ([`State::poll_opening`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn drop_mesh(&mut self, path: &std::path::Path) {
        let waiting = self.form == Menu::Imported && self.spec.import.name.is_empty();
        let (answer_to, answer) = std::sync::mpsc::channel();
        let progress = Progress::new();
        progress.set_stage(brickloft_core::progress::Stage::Reading);
        let (theirs, at) = (progress.clone(), path.display().to_string());
        std::thread::spawn(move || {
            if let Ok(read) = brickloft_core::progress::run(&theirs, || read_mesh(&at)) {
                let _ = answer_to.send(read);
            }
        });
        let file = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
        let opening = Opening { file, add: !waiting, answer, progress, began_ms: crate::now_ms() };
        match opening.answer.recv_timeout(std::time::Duration::from_secs_f64(self.patience_ms.max(0.0) / 1000.0)) {
            Ok(read) => self.take_mesh(read, opening.add),
            Err(_) => self.opening = Some(opening),
        }
    }

    /// Do `work` on another thread, as a job named `name` whose Cancel is
    /// `cancel`: something a button writes out, whose answer is what to
    /// tell the player. Returns that answer if it came within
    /// [`State::patience_ms`], as it does for all but large forms;
    /// otherwise it is given by [`State::poll_chores`] when it comes.
    ///
    /// For a report, which builds the form again and measures it: nine
    /// tenths of a second for a tree three times its usual size, all of it
    /// with the window held. And for a copy to the clipboard, which writes
    /// a prefab of every brick: 80 milliseconds for 150,000 bricks, so a
    /// third of a second for a large landscape with its plants. A chore
    /// cancelled stops at its next piece of shared-out work, or, for a
    /// copy, before the clipboard is touched (see `brz::copy`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn chore(&mut self, name: String, cancel: crate::jobs::Cancel, work: impl FnOnce() -> String + Send + 'static) -> Option<String> {
        let (answer_to, answer) = std::sync::mpsc::channel();
        let progress = Progress::new();
        let theirs = progress.clone();
        std::thread::spawn(move || {
            if let Ok(said) = brickloft_core::progress::run(&theirs, work) {
                let _ = answer_to.send(said);
            }
        });
        match answer.recv_timeout(std::time::Duration::from_secs_f64(self.patience_ms.max(0.0) / 1000.0)) {
            Ok(said) => Some(said),
            Err(_) => {
                self.chores.push(Chore { name, began_ms: crate::now_ms(), progress, answer, cancel });
                None
            }
        }
    }

    /// What there is to say of the chores done since the last frame, each
    /// with its kind. Called once a frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll_chores(&mut self) -> Vec<(crate::jobs::Cancel, String)> {
        let mut done = Vec::new();
        self.chores.retain(|chore| match chore.answer.try_recv() {
            Ok(said) => {
                done.push((chore.cancel, said));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                done.push((chore.cancel, format!("{} came to grief and did nothing", chore.name)));
                false
            }
        });
        done
    }

    /// Make a form of a mesh file read behind the window, once it has
    /// been. Returns whether one was. Called once a frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll_opening(&mut self) -> bool {
        let Some(opening) = self.opening.take() else { return false };
        match opening.answer.try_recv() {
            Ok(read) => {
                self.take_mesh(read, opening.add);
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.opening = Some(opening);
                false
            }
            // (its thread came to grief: said as a file that could not be read)
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.alert = Some(("Cannot open the mesh", format!("{} could not be read", opening.file)));
                false
            }
        }
    }

    /// Make the form an Imported one as it starts out: filled, at its
    /// usual size, with no bricks until a file is opened for it. A mesh
    /// already opened in this form before another form was chosen is kept.
    pub(super) fn usual_import(&mut self) {
        usual_sizes(Menu::Imported, &mut self.spec, |_| false);
        let s = &mut self.spec;
        s.stretch = DVec3::ONE;
        // (bricks priced at nothing: see `open_mesh`)
        (s.stones, s.mosaic, s.simplify) = (None, None, 0.0);
        (self.built, self.bounds) = (Built::default(), None);
        self.build_ms = 4.0 * SLOW_BUILD_MS;
        self.built_from = None;
        if let Some(paint) = usual_paint(Menu::Imported, &self.spec) {
            self.paint = paint;
        }
    }
}
