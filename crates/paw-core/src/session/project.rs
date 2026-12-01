//! Opening and saving the project, and the project file. The project's
//! own fields are in `session/document/project.rs`.

use crate::events::{KernelEvent as E, Loaded, Saved};
use super::*;
use super::opened::Shelf;

mod as_folder;

impl Session {
    /// The project's fields as a table ([`Document::project_view`]).
    pub(crate) fn project_view(&self) -> ProjectView<'_> {
        self.doc.project_view(self.opened.path.as_deref())
    }

    /// Make the changes of `patch` to the project, in the order of their
    /// keys ([`Document::project_set`]).
    pub(crate) fn project_patch(&mut self, patch: ProjectPatch) -> Result<()> {
        for change in patch.changes()? {
            self.doc.project_set(change)?;
        }
        Ok(())
    }

    /// Put `project` (in the form that `undo_project` gives) in place of
    /// the open project's parts, clips and settings, as one edit. The path
    /// and the undo history stay. For a tool that changes the whole project
    /// at once, such as a merge (extensions/projdiff).
    pub(crate) fn project_replace(&mut self, project: Value) -> Result<()> {
        let mut project: Project = serde_json::from_value(project).context("not a project")?;
        let problems = project.take_route_problems();
        let project = self.in_place(project).context("the project cannot be opened")?;
        self.doc.edit(|p| {
            *p = project;
            Ok(())
        })?;
        self.doc.warnings.extend(problems);
        Ok(())
    }




    /// Put the open project aside, history and all, and open an empty
    /// scratch project in its place, for something that needs parts and
    /// clips of its own (a hardware check) without touching the user's work.
    /// [`project_unshelve`](Self::project_unshelve) puts it back exactly as
    /// it was, undo tree included.
    pub(crate) fn project_shelve(&mut self) -> Result<()> {
        if self.opened.shelf.is_some() {
            bail!("a project is put aside already");
        }
        // A take that closes belongs to this project: it ends here, before
        // the history goes with the project (`put_project` would end it
        // into the scratch project's history).
        self.stop();
        self.finish_takes_now();
        self.capture_states();
        self.checkpoint();
        self.doc.undo.history.set_current_snapshot(self.doc.undo.checkpoint.clone());
        let fresh = Project::default();
        let limits = (self.doc.undo.history.limit(), self.doc.undo.history.byte_limit());
        let history = std::mem::replace(&mut self.doc.undo.history, new_history(fresh.clone(), history::now(), limits));
        self.opened.shelf = Some(Shelf {
            project: self.doc.project.clone(),
            history,
            touched: self.doc.undo.touched,
            transport: self.transport.clone(),
            position: self.position(),
            path: self.opened.path.clone(),
            lazy: self.undo_file_swap(Default::default()),
            bakes_open: self.settle_gate(),
        });
        self.replace_project(fresh, Transport::default(), None);
        Ok(())
    }

    /// Whether a project is put aside by [`project_shelve`](Self::project_shelve).
    pub(crate) fn project_shelved(&self) -> bool {
        self.opened.shelf.is_some()
    }

    /// Close the scratch project and bring back the one put aside.
    pub(crate) fn project_unshelve(&mut self) -> Result<()> {
        let Some(shelf) = self.opened.shelf.take() else {
            bail!("no project is put aside");
        };
        // The scratch project's takes end in it, before its history goes: a
        // take that closed later would be an undo step of the project that
        // comes back, made from the scratch project's parts.
        self.stop();
        self.finish_takes_now();
        let limits = (self.doc.undo.history.limit(), self.doc.undo.history.byte_limit());
        self.doc.undo.history = shelf.history;
        self.undo_file_swap(shelf.lazy);
        self.doc.undo.history.set_limits(limits.0, limits.1);
        self.put_project(shelf.project, shelf.transport, shelf.path, Some(shelf.touched));
        if shelf.bakes_open {
            self.open_bakes();
        }
        self.seek(shelf.position);
        Ok(())
    }

    /// Replace the project, dropping the undo history.
    pub(super) fn replace_project(
        &mut self,
        project: Project,
        transport: Transport,
        path: Option<PathBuf>,
    ) {
        self.put_project(project, transport, path, None);
    }

    /// Make `project` the open one. With `touched`, the undo history is
    /// already in place and kept; without, it starts again from the project.
    pub(super) fn put_project(
        &mut self,
        mut project: Project,
        transport: Transport,
        path: Option<PathBuf>,
        touched: Option<bool>,
    ) {
        project.refresh_tempo();
        project.resolve_links();
        self.apply_open_opts(&mut project);
        // Another project: a trial of this one's is over with it, and so
        // are the files that played its parts. A held id could name a
        // part of the new project.
        self.audition.trial = None;
        self.engine.mirror.map.held_files.clear();
        self.stop();
        // A take that closes belongs to this project, not the next one.
        self.finish_takes_now();
        self.seek(0.0);
        self.doc.next_id = self.doc.next_id.max(project.max_id() + 1);
        self.doc.project = project;
        self.doc.fit_all_lanes();
        self.meter_watch_clear("", &[]);
        self.files_there.forget();
        self.doc.undo.checkpoint = self.doc.project.clone();
        if touched.is_none() {
            self.doc.undo.history.reset(self.doc.project.clone(), history::now());
            // Its states from an undo file went with it.
            self.undo_file_swap(Default::default());
        }
        self.doc.undo.touched = touched.unwrap_or(false);
        // Another project is a change: what Lua keeps by the count of edits
        // (paw/groups.tl, paw/scope.tl) reads the new project at once, not at
        // the end of the turn when `project.loaded` is sent.
        self.doc.undo.edits += 1;
        self.close_bakes();
        self.freezes_forget();
        self.clip_jobs_forget();
        self.doc.dirty = true;
        self.doc.undo.restoring = true;
        // The count-in is the user's, not the project's.
        let (count_in, pre_roll, pre_roll_seconds) = (
            self.transport.count_in,
            self.transport.pre_roll,
            self.transport.pre_roll_seconds,
        );
        self.transport = Transport {
            count_in,
            pre_roll,
            pre_roll_seconds,
            ..transport
        };
        self.opened.path = path;
        // Another project opens with its own screen, if it keeps one.
        self.opened.screen = None;
        self.send_transport();
        self.flush();
        self.cue_reset();
        // The old project's audio is not needed for undo any more.
        self.trim_audio();
        self.watch_project_files();
        self.doc.emit(E::ProjectLoaded(Loaded { path: self.opened.path.clone() }));
    }

    pub(crate) fn project_new(&mut self) {
        self.replace_project(Project::default(), Transport::default(), None);
    }

    /// Start the undo history again from the project as it is now, which
    /// counts as unchanged: for a project put together by a script from a
    /// file that is not a project, such as a MIDI file, which then opens as
    /// a project file does instead of as edits of an empty one.
    /// Count the project as it is now as saved, without writing it.
    pub(crate) fn mark_saved(&mut self) {
        self.checkpoint();
        self.doc.undo.history.mark_saved(false);
    }

    /// Count the project as changed, so that it asks to be saved, with no
    /// undo step: for data that a save writes and undo does not keep, such
    /// as the workspaces of the project's screen.
    pub(crate) fn mark_changed(&mut self) {
        self.doc.undo.touched = true;
        self.doc.undo.edits += 1;
    }

    pub(crate) fn project_load(&mut self, path: &Path) -> Result<()> {
        if folder::is_folder_path(path) {
            return self.project_load_folder(path);
        }
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let mut file: ProjectFile =
            serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        if file.version > FILE_VERSION {
            bail!("{} was saved by a newer version", path.display());
        }
        let mut doubled = folder::old_meta::convert(&mut file.project);
        doubled.extend(file.project.take_route_problems());
        doubled.extend(file.project.take_double_letters());
        file.project
            .validate()
            .with_context(|| format!("{} cannot be loaded", path.display()))?;
        let moved = self.find_media(&mut file.project, path);
        self.replace_project(file.project, file.transport, Some(path.to_path_buf()));
        self.doc.warnings.extend(doubled);
        self.opened.screen = file.screen;
        // Files found elsewhere are a change the file does not have yet.
        self.doc.undo.touched |= moved;
        Ok(())
    }

    /// Write the project as it is now to `path`, without making that the
    /// project's file or counting it as saved: a safety copy. `note` goes
    /// into the file as `recovery`, for whoever finds it later.
    pub(crate) fn project_backup(&mut self, path: &Path, note: Value) -> Result<()> {
        self.capture_states();
        let file = json!({
            "version": FILE_VERSION,
            "project": self.doc.project,
            "transport": self.transport,
            "take": self.take_in_progress(),
            "recovery": note,
        });
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        self.files_watch.own.write_file(path, serde_json::to_string(&file)?.as_bytes(), false)?;
        Ok(())
    }

    /// Open a safety copy as the project it was a copy of: with that
    /// project's file name (none if it never had one), and as changed since
    /// it was last saved. Returns the note the copy was written with.
    /// With `as_path`, the copy opens under that file name instead (for a
    /// `.bak` or any other copy that has no note).
    pub(crate) fn project_recover(&mut self, path: &Path, as_path: Option<&Path>) -> Result<Value> {
        if path.file_name().and_then(|n| n.to_str()) == Some(&format!("{}.bak", folder::PROJECT_FILE)) {
            return self.project_recover_folder(path);
        }
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let mut value: Value =
            serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        let note = value
            .as_object_mut()
            .and_then(|o| o.remove("recovery"))
            .unwrap_or(Value::Null);
        let take = value
            .as_object_mut()
            .and_then(|o| o.remove("take"))
            .unwrap_or(Value::Null);
        let mut file: ProjectFile =
            serde_json::from_value(value).with_context(|| format!("parsing {}", path.display()))?;
        if file.version > FILE_VERSION {
            bail!("{} was saved by a newer version", path.display());
        }
        let mut doubled = folder::old_meta::convert(&mut file.project);
        doubled.extend(file.project.take_route_problems());
        doubled.extend(file.project.take_double_letters());
        file.project
            .validate()
            .with_context(|| format!("{} cannot be recovered", path.display()))?;
        let original = as_path
            .map(Path::to_path_buf)
            .or_else(|| note["path"].as_str().map(PathBuf::from));
        // A `.bak` names files relative to the project, as the project does;
        // and either may have moved with the project's folder.
        if let Some(original) = &original {
            self.find_media(&mut file.project, original);
        }
        self.replace_project(file.project, file.transport, original);
        self.doc.warnings.extend(doubled);
        self.restore_take(&take);
        // It differs from what is on disk, if anything is.
        self.doc.undo.touched = true;
        self.doc.undo.edits += 1;
        self.count_as_opening();
        Ok(note)
    }

    /// The project as a file at `path` holds it: media named as from
    /// there, and the devices' own ids of the parameters it names.
    pub(super) fn file_project(&self, path: &Path) -> Project {
        let mut project = media::for_file(&self.doc.project, path);
        let parts = project
            .parts
            .iter_mut()
            .chain(std::iter::once(&mut project.master));
        for part in parts {
            self.keep_param_ids(part);
        }
        project
    }

    /// Note in each device of a part that is about to be written the
    /// device's own id of each parameter key that it or its lanes use (see
    /// `DeviceInst::param_ids`), for every place a chain is written.
    pub(crate) fn keep_param_ids(&self, part: &mut Arc<Part>) {
        let mut found = Vec::new();
        for (at, d) in part.devices().iter().enumerate() {
            let Some(live) = self.host.live.get(&d.id) else { continue };
            let lanes: Vec<String> = part
                .targeted_lanes()
                .filter_map(|(_, target)| match target {
                    Target::Param { device, param } if device == d.id => Some(param),
                    _ => None,
                })
                .collect();
            let mut ids = d.param_ids.clone();
            for key in d.params.keys().chain(&lanes) {
                let Some(p) = live.params.iter().find(|p| &p.key == key) else { continue };
                if !p.id.is_empty() && p.id != p.key {
                    ids.insert(key.clone(), p.id.clone());
                }
            }
            if ids != d.param_ids {
                found.push((at, ids));
            }
        }
        if found.is_empty() {
            return;
        }
        let part = Arc::make_mut(part);
        for (at, ids) in found {
            Arc::make_mut(&mut part.devices_in_place_mut()[at]).param_ids = ids;
        }
    }

    pub(crate) fn project_save(&mut self, path: Option<&Path>) -> Result<PathBuf> {
        // An empty path would save into the current folder.
        if path.is_some_and(|path| path.as_os_str().is_empty()) {
            bail!("a project needs a path to save to, not an empty one");
        }
        let path = path
            .map(Path::to_path_buf)
            .or_else(|| self.opened.path.clone())
            .context("the project has no file yet: give a path")?;
        if folder::is_folder_path(&path) {
            return self.project_save_folder(&path, None).map(|(path, _)| path);
        }
        self.adopt_recordings(&path)?;
        self.capture_states();
        // What is saved is everything up to here and nothing after: an edit
        // made later in the same turn is a change that is not saved.
        self.checkpoint();
        // A project that was never named takes its file's name.
        let named = (self.doc.project.name == Project::default().name)
            .then(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .flatten()
            .filter(|name| !name.is_empty());
        let mut project = self.file_project(&path);
        if let Some(name) = &named {
            project.name = name.clone();
        }
        let file = ProjectFile {
            version: FILE_VERSION,
            project,
            transport: self.transport.clone(),
            screen: self.opened.screen.clone(),
        };
        let text = serde_json::to_string_pretty(&file)?;
        // Write beside the target, flush it and rename, so a crash cannot
        // leave half a file; what was there before is kept as `.bak`.
        self.files_watch.own.write_file(&path, text.as_bytes(), true)?;
        self.opened.path = Some(path.clone());
        if let Some(name) = named {
            // Not an edit to undo: the saved state is the named one.
            self.doc.project.name = name.clone();
            self.doc.undo.checkpoint.name = name;
            self.doc.undo.history.set_current_snapshot(self.doc.undo.checkpoint.clone());
            self.doc.dirty = true;
        }
        self.doc.undo.history.mark_saved(false);
        self.remember_for_panic();
        let saved = Saved { path: path.clone(), written: None, unused: None, moved: None };
        self.doc.emit(E::ProjectSaved(saved));
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::panic::AssertUnwindSafe;

    use paw_engine::Registry;
    use paw_engine::backend::{BackendChoice, BackendOptions};
    use serde_json::json;

    use super::*;
    use crate::bake::scheduler::Gate;
    use crate::session::Delivery;
    use crate::session::document::PartOpts;

    fn gate_open(session: &RefCell<Session>) -> bool {
        let mut session = session.borrow_mut();
        session.open_bakes_after_an_edit();
        session.sounds.audio.renders.gate() == Gate::Open
    }

    fn edit(session: &RefCell<Session>) {
        session.borrow_mut().doc.part_add(PartOpts::default()).unwrap();
    }

    fn take(session: &RefCell<Session>) -> usize {
        session.borrow_mut().take_events().len()
    }

    fn opened() -> RefCell<Session> {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        let session = RefCell::new(Session::new(&backend, Registry::with_builtins()).unwrap());
        session.borrow_mut().project_new();
        session
    }

    /// The changes made while the events of an opening are delivered are
    /// the opening's, whatever path delivered them; the others are the
    /// user's.
    #[test]
    fn the_changes_of_the_delivery_of_an_opening_do_not_open_the_gate() {
        let session = opened();
        let outer = Delivery::begin(&session);
        take(&session);
        edit(&session);
        let inner = Delivery::begin(&session);
        take(&session);
        edit(&session);
        drop(inner);
        assert!(!gate_open(&session), "a delivery inside the delivery is part of it");
        edit(&session);
        drop(outer);
        assert!(!gate_open(&session), "every fix of the handlers is the opening's");
        edit(&session);
        assert!(gate_open(&session), "after the delivery, an edit is the user's");

        let session = opened();
        edit(&session);
        assert!(!gate_open(&session), "the gate waits for the delivery of the opening");
        drop((Delivery::begin(&session), take(&session)));
        assert!(gate_open(&session), "an edit before the events are taken is the user's");

        let session = opened();
        let delivery = Delivery::begin(&session);
        take(&session);
        assert_eq!(session.borrow_mut().bakes_run(), 0);
        drop(delivery);
        assert!(gate_open(&session), ":bakes run during the opening opens the gate");

        let delivery = Delivery::begin(&session);
        assert_eq!(take(&session), 0);
        session.borrow_mut().project_new();
        take(&session);
        edit(&session);
        drop(delivery);
        assert!(!gate_open(&session), "a project opened inside a delivery: its fixes are the opening's");

        let session = opened();
        take(&session);
        edit(&session);
        drop(Delivery::begin(&session));
        assert!(!gate_open(&session), "events taken outside a delivery leave no mark");
    }

    /// A panic inside a delivery ends it, so the next opening ends too.
    #[test]
    fn a_panic_inside_a_delivery_ends_it() {
        let session = opened();
        let panicked = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let _delivery = Delivery::begin(&session);
            panic!("a bug in a handler");
        }));
        assert!(panicked.is_err());
        assert_eq!(session.borrow().sounds.audio.upkeep.delivery_depth, 0);
    }

    /// A project in one JSON file, or a safety copy, that an older paw
    /// wrote with the kind and the group of a part in `meta`, and markers
    /// in the `meta` of the song and of a nest: each open moves them into
    /// their fields.
    #[test]
    fn an_old_project_in_one_file_and_its_safety_copy_open_with_the_fields() {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        let new = || Session::new(&backend, Registry::with_builtins()).unwrap();
        let mut session = new();
        let group = session.doc.part_add(PartOpts::default()).unwrap();
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        let meta = json!({ "meta": { "kind": "vocal", "group": group } });
        session.part_patch(part, serde_json::from_value(meta).unwrap()).unwrap();
        let markers = json!({ "markers": [{ "id": 2, "beat": 4.0, "name": "key A minor" }, { "id": 3, "beat": 8.0, "name": "Drop" }] });
        session.project_patch(serde_json::from_value(json!({ "meta": markers })).unwrap()).unwrap();
        let nest_markers = json!({ "markers": [{ "id": 1, "beat": 0.0, "length": 4.0, "name": "Lift" }] });
        let nest = session.doc.nest_add(serde_json::from_value(json!({ "meta": nest_markers })).unwrap()).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let copy = dir.join("song.recovery.json");
        session.project_backup(&copy, json!({})).unwrap();
        let mut text: Value = serde_json::from_str(&std::fs::read_to_string(&copy).unwrap()).unwrap();
        let object = text.as_object_mut().unwrap();
        object.remove("take");
        object.remove("recovery");
        let file = dir.join("song.json");
        std::fs::write(&file, text.to_string()).unwrap();
        let fields = |session: &Session| {
            let read = session.doc.project.parts.iter().find(|p| p.id() == part).unwrap();
            (read.kind.as_ref().map(ToString::to_string), read.parent, read.meta.len())
        };
        let markings = |session: &Session| {
            let p = &session.doc.project;
            let song = &p.markings;
            let regions = &p.nests[&nest].markings.regions;
            (song.key_changes.len(), song.marks.iter().map(|m| m.id).collect::<Vec<_>>(), regions.len(), p.meta.len())
        };
        let mut opened = new();
        opened.project_load(&file).unwrap();
        assert_eq!(fields(&opened), (Some("vocal".into()), Some(group), 0), "a project in one file");
        assert_eq!(markings(&opened), (1, vec![3], 1, 0), "its markers in one file");
        let mut recovered = new();
        recovered.project_recover(&copy, None).unwrap();
        assert_eq!(fields(&recovered), (Some("vocal".into()), Some(group), 0), "a safety copy");
        assert_eq!(markings(&recovered), (1, vec![3], 1, 0), "its markers in a safety copy");
    }

    fn null_session() -> Session {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        Session::new(&backend, Registry::with_builtins()).unwrap()
    }

    /// The patch of `project_set` that `value` gives.
    fn patch(value: Value) -> crate::session::ProjectPatch {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_change_of_the_marks_is_one_undo_step_and_a_letter_twice_is_refused() {
        let mut session = null_session();
        let marks = json!([{ "id": 1, "beat": 4.0, "letter": "a" }, { "id": 2, "beat": 8.0, "name": "Hit", "kind": "sync" }]);
        session.project_patch(patch(json!({ "marks": marks, "regions": [{ "id": 3, "beat": 0.0, "length": 8.0 }] }))).unwrap();
        session.checkpoint();
        session.project_patch(patch(json!({ "key_changes": [{ "beat": 4.0, "key": "D minor" }] }))).unwrap();
        session.checkpoint();
        assert_eq!(session.doc.project.markings.marks.len(), 2);

        let twice = json!([{ "id": 1, "beat": 4.0, "letter": "a" }, { "id": 2, "beat": 8.0, "letter": "a" }]);
        let refused = session.project_patch(patch(json!({ "marks": twice })));

        assert!(refused.unwrap_err().to_string().contains("two marks with the letter a"));
        assert_eq!(session.doc.project.markings.marks[1].letter, None, "a refused change changes nothing");
        assert!(session.undo());
        assert!(session.doc.project.markings.key_changes.is_empty(), "undo takes back the key change");
        assert_eq!(session.doc.project.markings.regions.len(), 1, "and only it");
        assert!(session.undo());
        assert!(session.doc.project.markings.marks.is_empty() && session.doc.project.markings.regions.is_empty());
    }

    #[test]
    fn a_tempo_change_moves_a_held_mark_to_its_time_and_keeps_the_beat_of_the_others() {
        let mut session = null_session();
        let marks = json!([{ "id": 1, "beat": 0.0, "seconds": 10.0 }, { "id": 2, "beat": 8.0 }]);
        session.project_patch(patch(json!({ "marks": marks }))).unwrap();
        let beats = |session: &Session| session.doc.project.markings.marks.iter().map(|m| m.beat).collect::<Vec<_>>();
        assert_eq!(beats(&session), [20.0, 8.0], "10 seconds at 120 bpm is beat 20");

        session.project_patch(patch(json!({ "tempo": 60.0 }))).unwrap();

        assert_eq!(beats(&session), [10.0, 8.0], "10 seconds at 60 bpm is beat 10");
        assert_eq!(session.doc.project.markings.marks[0].seconds, Some(10.0));
    }
}
