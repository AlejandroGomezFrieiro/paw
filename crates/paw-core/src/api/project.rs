//! `paw.api`: the project: open, save, its files and its entries.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;


use crate::events::{PackEnded, PackProgress};
use crate::model::{Id, Project};
use crate::session::folder::{ChangedOutside, LeftOut, Orphan};
use crate::session::{BackupQueued, ChangedFile, PackPlan, Generations, OpenOpts, ProjectFileView, ProjectPatch, RecoveryNote, SafetyCopyListing, TakeOwner, TakesToCopy, list_safety_copies, recovery_note, take_owners};

use super::typed::{Bytes, Data, Many, Raw, hand_value};
use super::{LuaResult, field_to_lua, patch, to_lua};

hand_value!(
    /// A whole project as `undo_project` gives it, for `project_replace`.
    ProjectValue,
    "ProjectData"
);

hand_value!(
    /// The tabs and windows that a project keeps. paw/layout.tl writes and
    /// reads them; the kernel only keeps them.
    Screen,
    "ProjectScreen"
);

/// The open options of a function that opens a project: all defaults
/// when they are left out.
fn open_options(opts: Option<Data<OpenOpts>>) -> OpenOpts {
    opts.map(|o| o.0).unwrap_or_default()
}

/// What a save does with a file that changed outside paw, by the argument
/// `over` of the save.
fn changed_outside(over: Option<bool>) -> ChangedOutside {
    if over == Some(true) { ChangedOutside::WriteOver } else { ChangedOutside::Refuse }
}

functions! {
    /// The project as a table. With `key`, only that entry of the table:
    /// this is quicker (`edits`, which goes up with each change, is asked
    /// for on each key and each edit).
    /// @type function(): types.Project
    fn project_get(lua, sh, key: Option<String>) -> Raw {
        let session = sh.session.borrow();
        let view = session.project_view();
        match key {
            Some(key) => field_to_lua(lua, |lua| view.field(&key, lua)),
            None => to_lua(lua, &view),
        }
        .map(Raw)
    }
    /// Change the project: a table of the entries to change, as
    /// `project_get` gives them (`{ name = "Song", tempo = 96 }`), or one
    /// `key` and its value. Only the key form clears an entry (`nil`).
    /// @type function(patch: types.ProjectChanges)
    /// @type function(key: string, value: nil)
    fn project_set(lua, sh, key: Raw, value: Raw) -> () {
        let changes: ProjectPatch = patch(lua, key.0, value.0)?;
        sh.session.borrow_mut().project_patch(changes).lua()
    }
    /// Put the open project aside, with its undo history, and open an empty
    /// project. `project_unshelve` brings the first project back exactly as it
    /// was. For checks that need their own parts (extensions/doctor).
    fn project_shelve(_, sh) -> () { sh.session.borrow_mut().project_shelve().lua() }
    /// Bring back the project that `project_shelve` put aside.
    fn project_unshelve(_, sh) -> () { sh.session.borrow_mut().project_unshelve().lua() }
    /// True while a project is put aside.
    fn project_shelved(_, sh) -> bool { Ok(sh.session.borrow().project_shelved()) }
    /// Open an empty project. With `path`, the project has that folder,
    /// which is not there yet: a save with no path makes it.
    fn project_new(_, sh, path: Option<String>) -> () {
        let path = path.map(std::path::absolute).transpose().map_err(mlua::Error::external)?;
        sh.session.borrow_mut().project_new_at(path);
        Ok(())
    }
    /// Count the project as it is now as saved, for a script that wrote
    /// what it holds somewhere itself (a clip opened alone, written
    /// back to its file).
    fn project_mark_saved(_, sh) -> () {
        sh.session.borrow_mut().mark_saved();
        Ok(())
    }
    /// Count the project as changed, so that it asks to be saved, with
    /// no undo step: for data that the next save writes and undo does
    /// not keep (`:workspace.save!` in the project's screen).
    fn project_mark_changed(_, sh) -> () {
        sh.session.borrow_mut().mark_changed();
        Ok(())
    }
    /// Open a project. `opts.plugins_offline` opens it with all plugins
    /// offline. `opts.offline` is a list of devices (by id) to open offline.
    /// `opts.without_broken` opens it without the parts that cannot be read
    /// (`project_broken_parts`): their folders and places stay in the project.
    fn project_load(_, sh, path: String, opts: Option<Data<OpenOpts>>) -> () {
        let _outside = crate::watchdog::outside();
        let mut session = sh.session.borrow_mut();
        session.set_open_opts(open_options(opts));
        let loaded = session.project_load(path.as_ref());
        session.set_open_opts(OpenOpts::default());
        loaded.lua()
    }
    /// The parts of the song in the project folder `path` that cannot be
    /// read, when the rest of the project opens without them
    /// (`project_load` with `without_broken`). Empty when each part can be
    /// read, and when something else stops the open.
    fn project_broken_parts(_, sh, path: String) -> Vec<LeftOut> {
        let _outside = crate::watchdog::outside();
        Ok(sh.session.borrow().project_broken_parts(path.as_ref()))
    }
    /// The parts of the open project that are left out of it now, because
    /// their files cannot be read (`project_load` with `without_broken`). A
    /// save keeps their files, their places and what the other parts send to
    /// them. Empty when the project has each of its parts.
    fn project_left_out(_, sh) -> Vec<LeftOut> { Ok(sh.session.borrow().project_left_out()) }
    /// The routes and groups of the files that the open project is without,
    /// because they make a loop: a sentence for each, with both ends, the
    /// loop and what to do. A save keeps them in the files.
    fn project_routes_left_out(_, sh) -> Vec<String> { Ok(sh.session.borrow().project_routes_left_out()) }
    /// Write the project as it is now to a different file: a safety copy.
    /// The path of the project and its modified flag do not change. The
    /// file keeps `note` under `recovery`, first in the file.
    fn project_backup(_, sh, path: String, note: Data<RecoveryNote>) -> () {
        sh.session.borrow_mut().project_backup(Path::new(&path), &note.0).lua()
    }
    /// Capture the project now, with the states of its plugins (read again
    /// only when the project changed since the last read) and what the open
    /// takes recorded, and write it in the background as the safety copy
    /// `path`, with `note` first in the file. The copy before it becomes
    /// `<name>.1.json`, and the one before that `<name>.2.json`. A capture
    /// that comes while a copy is written waits, and a later one takes its
    /// place. `queued` is false, and nothing is written, when a copy that
    /// this session did not write has one of these names. Also gives the
    /// time of the capture. A copy that fails sends `safety_copy.failed`.
    fn project_backup_queue(_, sh, path: String, note: Data<RecoveryNote>) -> BackupQueued {
        Ok(sh.session.borrow_mut().project_backup_queue(Path::new(&path), note.0))
    }
    /// Remove each safety copy that `project_backup_queue` wrote in this
    /// session, with its older copies. A copy that is still written is not
    /// kept.
    fn project_backup_forget(_, sh) -> () {
        sh.session.borrow_mut().project_backup_forget();
        Ok(())
    }
    /// Wait until the safety copies that `project_backup_queue` writes are
    /// on the disk.
    fn project_backup_wait(_, sh) -> () {
        let _outside = crate::watchdog::outside();
        sh.session.borrow_mut().project_backup_wait();
        Ok(())
    }
    /// True when the last safety copy that `project_backup_queue` wrote
    /// failed, until one is written. A copy is then due again, also with no
    /// new edit.
    fn project_backup_failing(_, sh) -> bool {
        Ok(sh.session.borrow().project_backup_failing())
    }
    /// What the takes that record, or that stopped and are not clips yet,
    /// have for a copy of `project_backup_queue`.
    fn project_backup_takes(_, sh) -> TakesToCopy {
        Ok(sh.session.borrow_mut().takes_to_copy())
    }
    /// The files of the takes that the safety copy of the open project
    /// names and that could not become clips: a copy of an older paw, or a
    /// file that could not be read.
    fn project_takes_left(_, sh) -> Vec<PathBuf> {
        Ok(sh.session.borrow().takes_left().to_vec())
    }
    /// The parts that can have recorded the take file `file` (a name, no
    /// folder): those whose takes get files with that name, in the order of
    /// the project. Empty when the name is of no take, or of no part now.
    fn project_take_owners(_, sh, file: String) -> Vec<TakeOwner> {
        Ok(take_owners(&sh.session.borrow().doc.project, &file))
    }
    /// The safety copies in the folder `dir`, each with its note and its
    /// older copies, and the files whose note cannot be read. Reads only
    /// the note of each file.
    fn project_backup_list(_, _sh, dir: String) -> SafetyCopyListing {
        Ok(list_safety_copies(Path::new(&dir)))
    }
    /// Remove the safety copy `path` and the other copies of its group (the
    /// newer and the older ones).
    fn project_backup_remove(_, _sh, path: String) -> () {
        Generations::containing(Path::new(&path)).0.remove();
        Ok(())
    }
    /// The note of the safety copy at `path`, as `project_backup` wrote it,
    /// without the rest of the file. Nil for a file that is not a safety
    /// copy. An error for a file that cannot be read.
    fn project_backup_note(_, _sh, path: String) -> Option<RecoveryNote> {
        recovery_note(Path::new(&path)).lua()
    }
    /// When the process `pid` started, in clock ticks after the boot. Nil
    /// when no such process runs. With the process id, it tells whether the
    /// session that wrote a safety copy still runs.
    fn process_started(_, _sh, pid: u32) -> Option<u64> {
        Ok(crate::session::process_started(pid))
    }
    /// Open a file written by `project_backup` as the project it was a
    /// copy of: under that project's own file name, and as changed.
    /// `opts`: `as_path` opens it under that file name instead (for a
    /// `.bak`, which has no note), and what `project_load` takes. Returns
    /// the note of the copy.
    fn project_recover(_, sh, path: String, opts: Option<Data<OpenOpts>>) -> RecoveryNote {
        let opts = open_options(opts);
        let as_path = opts.as_path.clone();
        let mut session = sh.session.borrow_mut();
        session.set_open_opts(opts);
        let recovered = session.project_recover(Path::new(&path), as_path.as_deref());
        session.set_open_opts(OpenOpts::default());
        recovered.lua()
    }
    /// The files of a project kept in a folder, with what each holds and
    /// if it differs from the disk (see `:ls`).
    fn project_files(_, sh) -> Vec<ProjectFileView> { sh.session.borrow_mut().project_files().lua() }
    /// The files in the folders of the parts, the subprojects and the
    /// links of a project kept in a folder that no file of the project
    /// names, so that the open did not read them: the files of a save
    /// that stopped, or files that another program put there. A save
    /// leaves them where they are. `lane_adopt` reads a lane folder of
    /// them into its part.
    fn project_orphans(_, sh) -> Vec<Orphan> { Ok(sh.session.borrow().project_orphans()) }
    /// Read a lane folder that `project_orphans` lists for the part `part`
    /// (its path in the project folder) into the part, as one undo step:
    /// its lane, its takes and their clips. After an undo, the list has the
    /// folder again.
    fn lane_adopt(_, sh, part: Id, folder: String) -> () {
        sh.session.borrow_mut().lane_adopt(part, Path::new(&folder)).lua()
    }
    /// Read a project folder (`song` or `song/project.toml`) without
    /// opening it, in the form that `undo_project` gives. `files` holds
    /// the files that paw writes in the folder, by their path in it, for
    /// a version that is not on the disk, such as a revision of git. paw
    /// reads the media from the disk. See extensions/projdiff.
    fn project_read(_, sh, path: String, files: Option<HashMap<String, Bytes>>) -> Project {
        let files = files.map(|files| {
            files
                .into_iter()
                .map(|(rel, bytes)| (PathBuf::from(rel), Arc::from(bytes.0)))
                .collect()
        });
        sh.session.borrow().project_read(Path::new(&path), files).lua()
    }
    /// Whether `rel`, a path in a project folder, is one of the files that
    /// paw writes there (`project_read` takes these from `files`).
    fn project_file_managed(_, _, rel: String) -> bool {
        Ok(crate::session::folder::is_managed(Path::new(&rel)))
    }
    /// The bytes of a file that the project keeps for an extension or for
    /// the template store, by its path in the project folder:
    /// `ext/<name>/...` holds the files of the extension `name`, and
    /// `templates/<kind>/...` the project's templates. nil when the
    /// project has no such file.
    fn section_get(_, sh, path: String) -> Option<Bytes> {
        let path = section_path(&path)?;
        Ok(sh.session.borrow().doc.section(&path).map(|bytes| Bytes(bytes.to_vec())))
    }
    /// The paths of the files that the project keeps under the folder
    /// `folder` (`ext/<name>` or `templates/<kind>`), in order.
    fn section_list(_, sh, folder: String) -> Vec<String> { Ok(sh.session.borrow().doc.section_paths(&folder)) }
    /// Keep `bytes` as the file `path` of the project (see `section_get`),
    /// or take the file away with nil, as one undo step. paw writes it at
    /// the next save, and keeps it as it is when the extension that wrote
    /// it is not loaded. It refuses a path that is the folder of another
    /// file, or that has a file as its folder.
    fn section_set(_, sh, path: String, bytes: Option<Bytes>) -> () {
        let path = section_path(&path)?;
        sh.session.borrow_mut().doc.section_set(path, bytes.map(|b| b.0)).lua()
    }
    /// Save only these files of a project kept in a folder, by their path
    /// in it. Returns the paths written. As `project_save`, it fails when a
    /// file changed outside paw, unless `over` is true.
    fn project_save_files(_, sh, paths: Vec<String>, over: Option<bool>) -> Vec<PathBuf> {
        let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        sh.session.borrow_mut().project_save_files(&paths, changed_outside(over)).lua()
    }
    /// Make every clip that refers to a MIDI clip file outside the
    /// project the project's own. Returns how many.
    fn clip_collect(_, sh) -> usize { Ok(sh.session.borrow_mut().clip_collect()) }
    /// What a portable copy of the project (`project_pack`) copies and
    /// what it cannot: the parts, chains, MIDI clip files and subprojects
    /// that it reads from outside its folder, the sound files and their
    /// bytes, the files that are missing, and the plugins it names. With
    /// `dir`, also the bytes free where the copy goes. Nothing changes.
    fn project_pack_plan(_, sh, dir: Option<String>) -> PackPlan {
        Ok(sh.session.borrow_mut().project_pack_plan(dir.as_deref().map(Path::new)))
    }
    /// Start to write a portable copy of the project, with the edits that
    /// are not saved, into the new folder `dir`, in the background. The
    /// copy holds its own parts, chains, MIDI clips, subprojects and sound
    /// files. It is checked before it takes the name `dir`. The project,
    /// its undo history and its folder do not change. The event
    /// `project.packed` tells the end. Returns the plan, as
    /// `project_pack_plan` gives it. Refuses a folder that is there, a
    /// pack that runs, and a disk with less room than the copy needs.
    fn project_pack(_, sh, dir: String) -> PackPlan {
        sh.session.borrow_mut().project_pack(Path::new(&dir)).lua()
    }
    /// How far the pack that runs is, or nil.
    fn project_pack_status(_, sh) -> Option<PackProgress> {
        Ok(sh.session.borrow().project_pack_status())
    }
    /// How the last pack ended, or nil.
    fn project_pack_last(_, sh) -> Option<PackEnded> {
        Ok(sh.session.borrow().project_pack_last())
    }
    /// Stop the pack that runs: nothing goes to its folder. Returns false
    /// when no pack runs.
    fn project_pack_cancel(_, sh) -> bool {
        Ok(sh.session.borrow_mut().project_pack_cancel())
    }
    /// Make every part read from a folder outside the project, and every
    /// chain of devices read from a file outside it, the project's own.
    /// Returns how many parts and how many chains.
    fn part_collect(_, sh) -> Many<(usize, usize)> {
        let (parts, chains) = sh.session.borrow_mut().doc.part_collect();
        Ok(Many((parts, chains)))
    }
    /// Add the part of a part folder outside the project (a folder with
    /// a `part.json`) at `index` (from 1; the end when nil). The project
    /// refers to the folder until the part's first edit, other than of its
    /// output, its sends and its group. Returns its id.
    fn part_import_folder(_, sh, folder: String, index: Option<usize>) -> Id {
        sh.session.borrow_mut().part_import_folder(Path::new(&folder), index).lua()
    }
    /// Give a part the devices of a chain file (a `devices.json`). With
    /// `refer`, the part refers to the file until the chain's first edit.
    /// Returns how many devices.
    fn part_chain_file(_, sh, part: Id, file: String, refer: Option<bool>) -> usize {
        sh.session.borrow_mut().part_chain_file(part, Path::new(&file), refer.unwrap_or(true)).lua()
    }
    /// Write a part's devices as a chain file: `file` (a `devices.json`)
    /// and the `.state` files of the plugins beside it. Returns the files.
    fn chain_write(_, sh, part: Id, file: String) -> Vec<PathBuf> {
        sh.session.borrow_mut().chain_write(part, Path::new(&file)).lua()
    }
    /// The files of the open project that changed outside paw and are not
    /// acted on yet: paths in its folder, or full paths outside it.
    fn project_changed_files(_, sh) -> Vec<PathBuf> { Ok(sh.session.borrow().changed_files()) }
    /// The files of `project_changed_files`, each with what the next `:w`
    /// does with it after `project_keep_changes`: it writes over the file
    /// (`write`), moves it to `unused/` because the project does not use it
    /// any more (`unused`), or does nothing with it (`leave`), as with a
    /// file of a part that is left out.
    fn project_changes(_, sh) -> Vec<ChangedFile> { sh.session.borrow_mut().changed_files_with_fates().lua() }
    /// Keep the project as paw has it: forget the changes made outside, so
    /// that the next save writes over the files of `project_changed_files`.
    /// With `all`, the next save writes over all the files of the project
    /// folder as they are now, for a caller that took what is on the disk
    /// into the project (a merge).
    fn project_keep_changes(_, sh, all: Option<bool>) -> () {
        sh.session.borrow_mut().keep_changed_files(all == Some(true));
        Ok(())
    }
    /// Read a project kept in a folder again, as one undo step.
    fn project_reload(_, sh) -> () { sh.session.borrow_mut().project_reload().lua() }
    /// Put a whole project, in the form that `undo_project` gives, in
    /// place of the open one, as one edit. Its path and its undo
    /// history stay, and the parts that did not change keep running.
    /// See extensions/projdiff.
    fn project_replace(_, sh, project: Data<ProjectValue>) -> () {
        sh.session.borrow_mut().project_replace(project.0.0).lua()
    }
    /// Save the project, to `path` when one is given. Returns the file
    /// that it was saved to. When the save would write over a file that
    /// changed outside paw since paw last read or wrote it, it fails and
    /// writes nothing. With `over`, it writes over the file.
    fn project_save(_, sh, path: Option<String>, over: Option<bool>) -> String {
        let _outside = crate::watchdog::outside();
        let saved = sh.session.borrow_mut().project_save(path.as_deref().map(AsRef::as_ref), changed_outside(over)).lua()?;
        Ok(saved.to_string_lossy().into_owned())
    }
    /// The tabs and windows that the project file keeps, as plain data,
    /// or nil. They are not part of the song: setting them is not an
    /// edit, and the next save writes them (paw/layout.tl).
    fn project_screen(_, sh) -> Option<Screen> { Ok(sh.session.borrow().opened.screen.clone().map(Screen)) }
    /// Keep the tabs and windows that the next save writes, as
    /// `project_screen` gives them.
    fn project_screen_set(_, sh, value: Option<Data<Screen>>) -> () {
        sh.session.borrow_mut().opened.screen = value.map(|v| v.0.0);
        Ok(())
    }
}

/// The path of a section, or the error that says why `text` is not one.
fn section_path(text: &str) -> mlua::Result<crate::model::sections::RelPath> {
    crate::model::sections::RelPath::parse(text).map_err(|e| mlua::Error::runtime(e.to_string()))
}
