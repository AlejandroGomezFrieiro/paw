//! A portable copy of the open project (`:pack`): one folder that opens
//! and plays on another machine. The turn makes a copy of the project as
//! it is now, with its edits that are not saved, and applies the rules of
//! `:collect` to the copy: what the project reads from outside its folder
//! (parts, chains, MIDI clip files, subprojects) becomes the copy's own.
//! A job then copies the sound files and writes the copy into a staged
//! folder beside the destination, checks it, and renames it
//! (`session/pack/work.rs`).
//!
//! The open project, its undo history and its folder do not change. A
//! destination that is there is refused, and a failure or a cancel
//! leaves nothing at the destination. Plugins are never copied: the plan
//! names them, with the files that are missing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Serialize;

use super::Session;
use super::folder::tidy;
use super::media::{derived_files, files};
use crate::clock::{Agenda, ScheduleTime};
use crate::doorbell::Woken;
use crate::events::{KernelEvent as E, PackEnded, PackProgress};
use crate::jobs::Handle;
use crate::model::Project;

mod work;
pub(crate) use work::{Disk, RealDisk};
use work::{Order, Progress, Source, folder_of_project};

#[cfg(test)]
mod tests;

/// How often a running pack reports how far it is.
const PROGRESS: Duration = Duration::from_millis(250);

/// A thing that the project reads from outside its folder: its name in
/// the project and where it is.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct PackLink {
    pub name: String,
    pub path: PathBuf,
}

/// A device that a copy cannot hold: a plugin of this machine, or a
/// device of an extension. The other machine needs it installed.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct PackNeed {
    /// The part that has the device.
    pub part: String,
    pub name: String,
    pub kind: String,
}

/// What a pack of the open project copies and what it cannot
/// (`paw.api.project_pack_plan`).
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct PackPlan {
    /// The parts read from a part folder outside the project.
    pub parts: Vec<PackLink>,
    /// The chains of devices read from a chain file outside the project.
    pub chains: Vec<PackLink>,
    /// The clips read from a MIDI clip file outside the project.
    pub clips: Vec<PackLink>,
    /// The subprojects that refer to a project folder.
    pub nests: Vec<PackLink>,
    /// The sound files from outside the project's folder.
    pub outside: Vec<PathBuf>,
    /// How many sound files the copy holds, and their bytes.
    pub files: usize,
    pub bytes: u64,
    /// The files that are not there: the copy is not complete without
    /// them.
    pub missing: Vec<PathBuf>,
    /// The names of the parts that the copy does not hold, because the
    /// project is open without them (`project_left_out`).
    pub left_out: Vec<String>,
    /// The plugins and the devices of extensions that the copy names
    /// and does not hold.
    pub needs: Vec<PackNeed>,
    /// The bytes free where the copy goes, when the plan has a
    /// destination.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub free: Option<u64>,
}

/// The pack that runs, and how the last one ended.
#[derive(Default)]
pub(super) struct Packs {
    running: Option<Running>,
    last: Option<PackEnded>,
    /// Where a pack writes: the disk, or the disk of a test.
    disk: Option<Arc<dyn Disk>>,
}

struct Running {
    dest: PathBuf,
    staging: PathBuf,
    progress: Arc<Progress>,
    cancel: Arc<AtomicBool>,
    work: Handle<PackEnded>,
    /// The bytes last reported in a `project.pack_progress` event, and when.
    reported: (u64, ScheduleTime),
}

/// The copy of the project that a pack writes, with what it reads from
/// outside made its own, and the plan of it.
struct Planned {
    project: Project,
    plan: PackPlan,
    sources: Vec<Source>,
    missing: BTreeSet<PathBuf>,
}

impl Session {
    /// What a pack of the open project into `dest` copies and what it
    /// cannot. Nothing changes.
    pub(crate) fn project_pack_plan(&mut self, dest: Option<&Path>) -> PackPlan {
        let mut plan = self.pack_planned().plan;
        plan.free = dest.and_then(|d| crate::safe::free_space(&crate::safe::folder_of(&absolute(d))));
        plan
    }

    /// Start a pack of the open project into the new folder `dest`, and
    /// give its plan. The job ends with `project.packed`.
    ///
    /// # Errors
    ///
    /// A pack runs already, `dest` is there, its folder is not, it is in
    /// the project's folder, or the disk has less room than the copy needs.
    pub(crate) fn project_pack(&mut self, dest: &Path) -> Result<PackPlan> {
        if self.packs.running.is_some() {
            bail!("a pack runs already: `Esc` stops it");
        }
        let dest = check_dest(dest, self.opened.path.as_deref())?;
        self.capture_states();
        let Planned { mut project, plan, sources, missing } = self.pack_planned();
        let parent = crate::safe::folder_of(&dest);
        if let Some(free) = crate::safe::free_space(&parent)
            && free < plan.bytes
        {
            bail!("the copy needs {} and {} has {} free", size(plan.bytes), parent.display(), size(free));
        }
        for part in project.parts.iter_mut().chain(std::iter::once(&mut project.master)) {
            self.keep_param_ids(part);
        }
        let staging = staging_beside(&dest);
        let order = Order {
            project,
            transport: serde_json::to_value(&self.transport)?,
            screen: self.opened.screen.clone(),
            home: self.places.home.clone(),
            folder: self.opened.path.as_deref().map(folder_of_project),
            sources,
            missing,
            left_out: plan.left_out.clone(),
            staging: staging.clone(),
            dest: dest.clone(),
        };
        let progress = Arc::new(Progress::new(plan.files, plan.bytes));
        let cancel = Arc::new(AtomicBool::new(false));
        let disk = self.packs.disk.clone().unwrap_or_else(|| Arc::new(RealDisk));
        let (job_progress, job_cancel) = (progress.clone(), cancel.clone());
        let work = self
            .jobs()
            .submit(Woken::PACKS, "pack", move || work::run(order, &*disk, &job_progress, &job_cancel))
            .context("starting the thread of the pack")?;
        self.packs.running = Some(Running { dest, staging, progress, cancel, work, reported: (0, self.clock.now) });
        Ok(plan)
    }

    /// How far the pack that runs is, or nil.
    pub(crate) fn project_pack_status(&self) -> Option<PackProgress> {
        self.packs.running.as_ref().map(Running::status)
    }

    /// How the last pack ended, or nil.
    pub(crate) fn project_pack_last(&self) -> Option<PackEnded> {
        self.packs.last.clone()
    }

    /// Stop the pack that runs: it removes its staged folder and ends
    /// as cancelled. Gives false when no pack runs.
    pub(crate) fn project_pack_cancel(&mut self) -> bool {
        let Some(running) = &self.packs.running else { return false };
        running.cancel.store(true, Ordering::Relaxed);
        true
    }

    /// Take in the end of the pack, or report how far it is. Gives true
    /// when it ended.
    pub(super) fn poll_packs(&mut self) -> bool {
        let now = self.clock.now;
        let Some(running) = &mut self.packs.running else { return false };
        if !running.work.is_done() {
            let bytes = running.progress.bytes.load(Ordering::Relaxed);
            if bytes != running.reported.0 && now - running.reported.1 >= PROGRESS {
                running.reported = (bytes, now);
                let status = running.status();
                self.doc.emit(E::PackProgress(status));
            }
            return false;
        }
        let Some(running) = self.packs.running.take() else { return false };
        let ended = match running.work.take() {
            Some(Ok(ended)) => ended,
            _ => {
                work::discard(&running.staging);
                PackEnded {
                    path: running.dest,
                    state: crate::events::PackState::Failed,
                    error: Some("the thread of the pack stopped".into()),
                    files: 0,
                    bytes: 0,
                    missing: Vec::new(),
                    left_out: Vec::new(),
                }
            }
        };
        self.packs.last = Some(ended.clone());
        self.doc.emit(E::PackEnded(ended));
        true
    }

    pub(super) fn packs_agenda(&self) -> Agenda {
        let Some(running) = &self.packs.running else { return Agenda::default() };
        if self.clock.jobs.mode() == crate::jobs::Mode::Stepped {
            return Agenda { ready: true, ..Agenda::default() };
        }
        Agenda { in_flight: 1, next_due: Some(running.reported.1 + PROGRESS), ..Agenda::default() }
    }

    #[cfg(test)]
    pub(super) fn set_pack_disk(&mut self, disk: Arc<dyn Disk>) {
        self.packs.disk = Some(disk);
    }

    /// The copy of the open project for a pack, and its plan.
    fn pack_planned(&self) -> Planned {
        let mut project = self.doc.project.clone();
        let mut plan = PackPlan {
            parts: links(project.parts.iter().filter_map(|t| Some((t.name.clone(), t.source.clone()?)))),
            chains: links(project.parts.iter().filter_map(|t| Some((t.name.clone(), t.chain_source.clone()?)))),
            clips: links(
                project
                    .all_parts()
                    .flat_map(|t| t.clips.iter().chain(&t.cues))
                    .filter_map(|c| Some((c.name.clone(), c.source.clone()?))),
            ),
            nests: Vec::new(),
            outside: Vec::new(),
            files: 0,
            bytes: 0,
            missing: Vec::new(),
            left_out: self.project_left_out().into_iter().map(|part| part.name).collect(),
            needs: self.pack_needs(&project),
            free: None,
        };
        project.collect_parts();
        project.collect_clips(Path::is_file);
        let names: Vec<(PathBuf, String)> = project.nests.values().filter_map(|n| Some((n.source.clone()?, n.name.clone()))).collect();
        for folder in project.collect_nests() {
            let name = names.iter().find(|(f, _)| *f == folder).map(|(_, n)| n.clone()).unwrap_or_default();
            plan.nests.push(PackLink { name, path: folder });
        }
        let folder = self.opened.path.as_deref().map(folder_of_project);
        let inside = |file: &Path| folder.as_ref().is_some_and(|dir| tidy(file).starts_with(dir));
        let derived = derived_files(&project);
        let mut missing = BTreeSet::new();
        let (mut first, mut later) = (Vec::new(), Vec::new());
        for file in files(&project) {
            let Ok(meta) = std::fs::metadata(&file).map(|m| m.is_file().then_some(m.len())) else {
                if !derived.contains(&file) {
                    missing.insert(file);
                }
                continue;
            };
            let Some(size) = meta else {
                missing.insert(file);
                continue;
            };
            let probe = self.sounds.sources.record(&file).map(|r| r.probe.clone());
            plan.bytes += size;
            if inside(&file) {
                first.push(Source { path: file, size, probe });
            } else {
                plan.outside.push(file.clone());
                later.push(Source { path: file, size, probe });
            }
        }
        first.extend(later);
        missing.extend(unread_clips(&project));
        plan.files = first.len();
        plan.missing = missing.iter().cloned().collect();
        Planned { project, plan, sources: first, missing }
    }

    /// The plugins and devices of extensions of `project`, by part.
    fn pack_needs(&self, project: &Project) -> Vec<PackNeed> {
        let mut needs = Vec::new();
        for part in project.all_parts() {
            for device in part.devices().iter() {
                let travels = !["clap:", "vst3:", "lv2:", "lua:"].iter().any(|p| device.kind.starts_with(p));
                if travels {
                    continue;
                }
                let name = device.name.clone().unwrap_or_else(|| device.kind.clone());
                needs.push(PackNeed { part: part.name.clone(), name, kind: device.kind.clone() });
            }
        }
        needs
    }
}

impl Running {
    fn status(&self) -> PackProgress {
        PackProgress {
            path: self.dest.clone(),
            stage: self.progress.stage(),
            files: self.progress.files.load(Ordering::Relaxed),
            of_files: self.progress.of_files,
            bytes: self.progress.bytes.load(Ordering::Relaxed),
            of_bytes: self.progress.of_bytes,
        }
    }
}

/// The MIDI clip files that the clips of `project` still read, after
/// [`Project::collect_clips`]: the files that are not there.
fn unread_clips(project: &Project) -> impl Iterator<Item = PathBuf> + '_ {
    project
        .all_parts()
        .flat_map(|t| t.clips.iter().chain(&t.cues))
        .filter_map(|c| c.source.clone())
}

fn links(found: impl Iterator<Item = (String, PathBuf)>) -> Vec<PackLink> {
    found.map(|(name, path)| PackLink { name, path }).collect()
}

fn absolute(path: &Path) -> PathBuf {
    tidy(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

/// `dest` as an absolute path, when a pack can go there: a new folder in
/// a folder that is there, outside the folder of the open project.
fn check_dest(dest: &Path, project: Option<&Path>) -> Result<PathBuf> {
    if dest.as_os_str().is_empty() {
        bail!("a pack needs a new folder to write to");
    }
    let dest = absolute(dest);
    if std::fs::symlink_metadata(&dest).is_ok() {
        bail!("{} is there already: a pack goes into a new folder and writes over nothing", dest.display());
    }
    let parent = crate::safe::folder_of(&dest);
    if !parent.is_dir() {
        bail!("{} is not a folder", parent.display());
    }
    if let Some(folder) = project.map(folder_of_project)
        && dest.starts_with(&folder)
    {
        bail!("{} is in the project's own folder: give a folder outside it", dest.display());
    }
    Ok(dest)
}

/// The staged folder of a pack into `dest`: a hidden folder beside it
/// that is not there yet, on the same disk, so that one rename makes it
/// the destination.
fn staging_beside(dest: &Path) -> PathBuf {
    let name = dest.file_name().map_or_else(|| "pack".into(), |n| n.to_string_lossy().into_owned());
    let parent = crate::safe::folder_of(dest);
    (1..)
        .map(|n| parent.join(format!(".{name}.pack-{}-{n}", std::process::id())))
        .find(|path| std::fs::symlink_metadata(path).is_err())
        .unwrap_or_else(|| parent.join(format!(".{name}.pack")))
}

/// `bytes` in the largest unit that keeps a number of at least 1.
fn size(bytes: u64) -> String {
    #[expect(clippy::cast_precision_loss, reason = "a size in a message, to one decimal")]
    let value = bytes as f64;
    match bytes {
        0..1_000_000 => format!("{:.1} kB", value / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", value / 1e6),
        _ => format!("{:.1} GB", value / 1e9),
    }
}
