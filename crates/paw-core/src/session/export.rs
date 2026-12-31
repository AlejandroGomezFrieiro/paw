//! A subproject and a project folder of its own, both ways (`nest.md`
//! 3.6, 4.3).
//!
//! Out: `:export project <folder>/` writes the scope of a window as a
//! project folder: the whole song, a subproject or a view. The model makes
//! the project of a subproject or a view (`model/nest/standalone.rs`); this
//! module writes it with its media copied in. The song does not change, and
//! the session's project file stays the same.
//!
//! In: `:import <folder>` makes a project folder a subproject that refers
//! to the folder (`model/nest/adopt.rs`); the first edit of it, or
//! `:nest.own`, makes it the song's own copy.

use super::*;
use crate::model::{NestId, Standalone};

use super::folder::{CommitScope, MEDIA_FILE, PROJECT_FILE, SaveFolder, commit, layout, read_nested};
use super::project_files::DiskFiles;

/// What [`Session::scope_export`] takes: a view, as `paw.scope` gives it.
#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ScopeExportOptions")]
pub(crate) struct ExportOpts {
    /// The project's name.
    pub name: String,
    /// The parts of the view, in their order: of one place.
    pub parts: Vec<Id>,
    /// The time of the view, in the beats of that place.
    pub from: f64,
    pub to: f64,
}

/// What an export wrote, for the Lua side and its message.
#[derive(Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "NestExported")]
pub(crate) struct Exported {
    /// The `project.toml` of the new folder.
    pub path: PathBuf,
    /// Its parts, without the master and the parts of subprojects.
    pub parts: usize,
    /// The media files copied into its `media/`.
    pub media: usize,
    /// The files its clips play that are not there.
    pub missing: Vec<PathBuf>,
    /// The routes cut at the edge of a view, in words.
    pub changes: Vec<String>,
}

impl Session {
    /// Write subproject `nest` as a project folder at `dir` (see the module).
    pub(crate) fn nest_export(&mut self, nest: NestId, dir: &Path) -> Result<Exported> {
        let dir = Self::new_folder(dir)?;
        self.capture_states();
        let made = self.project_with_times().nest_standalone(nest)?;
        self.write_standalone(made, &dir)
    }

    /// Write the view `opts` as a project folder at `dir` (see the module).
    pub(crate) fn scope_export(&mut self, opts: ExportOpts, dir: &Path) -> Result<Exported> {
        let name = opts.name.trim();
        if name.is_empty() {
            bail!("a project needs a name");
        }
        let dir = Self::new_folder(dir)?;
        self.capture_states();
        let made = self.project_with_times().view_standalone(name, &opts.parts, opts.from, opts.to)?;
        self.write_standalone(made, &dir)
    }

    /// Write the whole song as a project folder at `dir` (see the module):
    /// a copy of the project with its media copied in.
    pub(crate) fn song_export(&mut self, dir: &Path) -> Result<Exported> {
        let dir = Self::new_folder(dir)?;
        self.capture_states();
        let made = Standalone { project: self.project_with_times(), changes: Vec::new() };
        self.write_standalone(made, &dir)
    }

    /// The project with where the keys of `meta` hold times, also when no
    /// edit kept them in it yet.
    fn project_with_times(&self) -> Project {
        let mut project = self.doc.project.clone();
        project.meta_times = self.doc.meta_times();
        project
    }

    /// `dir` as an absolute path, when it is not there or is empty: an
    /// export never writes over files.
    fn new_folder(dir: &Path) -> Result<PathBuf> {
        if dir.as_os_str().is_empty() {
            bail!("an export needs a folder to write to");
        }
        let dir = folder::tidy(&std::path::absolute(dir)?);
        if dir.is_file() {
            bail!("{} is a file: give a folder", dir.display());
        }
        let full = std::fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_some());
        if full {
            bail!("{} has files in it already: give a new or empty folder", dir.display());
        }
        Ok(dir)
    }

    /// Write `made` into the new folder `dir`: its media copied into
    /// `media/`, then its files as a save writes them.
    fn write_standalone(&mut self, made: Standalone, dir: &Path) -> Result<Exported> {
        let Standalone { mut project, changes } = made;
        for part in project.parts.iter_mut().chain(std::iter::once(&mut project.master)) {
            self.keep_param_ids(part);
        }
        let (media, missing) = self.media_gather(&mut project, dir)?;
        let transport = serde_json::to_value(Transport::default())?;
        let mut files = layout(&project, &transport, None, &SaveFolder::new(dir, &self.places.home))?;
        if !media.is_empty() {
            files.files.insert(MEDIA_FILE.into(), media.to_json());
        }
        commit(dir, &files, CommitScope::default(), self.files_watch.own())?;
        Ok(Exported {
            path: dir.join(PROJECT_FILE),
            parts: project.song_parts().count(),
            media: media.len(),
            missing,
            changes,
        })
    }
}

impl Session {
    /// Make the project folder `dir` a subproject of the song that refers
    /// to the folder (see the module). Nothing places it yet: the caller
    /// places it in the same undo step. Returns its id.
    pub(crate) fn nest_import(&mut self, dir: &Path) -> Result<NestId> {
        let dir = folder::tidy(&std::path::absolute(dir)?);
        let dir = if dir.file_name().is_some_and(|n| n == PROJECT_FILE) {
            crate::session::folder::dir_of(&dir)
        } else {
            dir
        };
        if !dir.join(PROJECT_FILE).is_file() {
            bail!("{} is not a project folder: it has no {PROJECT_FILE}", dir.display());
        }
        let read = read_nested(&DiskFiles, &self.places.home, &dir, 0)?;
        let name = match read.project.name.trim() {
            "" => dir.file_name().map_or_else(|| "Subproject".into(), |n| n.to_string_lossy().into_owned()),
            name => name.to_string(),
        };
        let id = NestId(self.doc.new_id());
        let mut candidate = self.doc.project.clone();
        candidate.adopt(read.project, id, &name, &dir);
        let doubled = candidate.take_double_letters();
        self.doc.fit_candidate(&mut candidate);
        candidate.validate()?;
        self.doc.edit(|p| {
            *p = candidate;
            Ok(())
        })?;
        self.doc.next_id = self.doc.next_id.max(self.doc.project.max_id() + 1);
        self.doc.warnings.extend(read.problems);
        self.doc.warnings.extend(doubled);
        Ok(id)
    }

    /// Make subproject `nest`, which refers to a project folder, the
    /// song's own copy now, with the subprojects that came with it: each
    /// keeps the folder in `origin`. One undo step. Returns the folder.
    pub(crate) fn nest_own(&mut self, nest: NestId) -> Result<PathBuf> {
        let p = &self.doc.project;
        let name = &p.nest(nest).with_context(|| format!("no subproject {nest}"))?.name;
        let Some((top, group)) = p.references().into_iter().find(|(_, g)| g.contains(&nest)) else {
            bail!("{name} is the song's own already: it refers to no folder");
        };
        let source = p.nest(top).and_then(|n| n.source.clone()).unwrap_or_default();
        self.doc.edit(|p| {
            p.own_reference(&group);
            Ok(())
        })?;
        Ok(source)
    }
}
