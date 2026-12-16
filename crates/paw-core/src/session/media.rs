//! Where a project's sound files are, and finding them when they have moved.
//!
//! In memory every audio clip names its file by an absolute path. A saved
//! project names files inside its own directory tree by a path relative to
//! the project file, and files elsewhere by their absolute path, so that a
//! project folder can be moved or copied whole. On opening, a file that is
//! not where the project says is looked for: relative to the project, then
//! by name in the project's directory tree and in directories where other
//! missing files turned up. What is still missing stays in the project,
//! offline and silent, under the path it was saved with.
//!
//! What a file is, is the hash of its bytes (`crate::media`). A project
//! folder keeps the hash, size and header of each file in `media.json`.
//! Opening checks each file against this machine's index with one `stat`
//! and hashes the others in the background: nothing that plays waits for
//! a hash. A missing file is found again by its name or its size, and only
//! a file with the same hash is taken for it. A file that changed on the
//! disk is followed, and the user is told once.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use crate::events::{KernelEvent as E, MediaMissing};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::Serialize;

use super::Session;
use super::files_watch::{OwnFile, OwnWrites};
use super::folder::{MEDIA_DIR, MEDIA_FILE, PROJECT_FILE};
use crate::clock::Agenda;
use crate::media::hash::Hashing;
use crate::media::{Changed, MediaTable, Sources};
use crate::model::{Clip, ClipContent, Project, SourceHash};

mod files;
mod finder;

pub(crate) use files::{derived_files, files, for_file, map_files, part_files};
use files::{project_dir, sources_of, tidy};
use finder::{Finder, Found};

/// A file that the clips of the project play (`paw.api.media_list`).
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct MediaFile {
    pub path: PathBuf,
    /// The file is not there.
    pub missing: bool,
    /// The file is in the folder of the project or in a folder in it.
    pub inside: bool,
    /// The file plays from the disk, not from memory (a long file).
    pub on_disk: bool,
    /// `b3:` and the BLAKE3 hash of its bytes; nil until paw has read it.
    pub hash: Option<String>,
    /// Its size in bytes; nil until paw has read it.
    pub size: Option<u64>,
}

/// What `media_search` and `media_relink` did: files found, the paths
/// still missing, and (relink) how many clips now play the new file.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct MediaFound {
    pub found: usize,
    pub missing: Vec<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clips: Option<usize>,
}

/// What `media_collect` did: files copied into `dir`, files that play a
/// copy of the same bytes already there, files missing.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct MediaCollected {
    pub copied: usize,
    pub same: usize,
    pub missing: Vec<PathBuf>,
    pub dir: PathBuf,
}

/// "a.wav, b.wav and 3 more": names for a message.
fn some_names(files: &[PathBuf]) -> String {
    listed(files.iter().map(|f| {
        f.file_name().map_or_else(
            || f.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    }))
}

/// The first three of `names`, and how many more there are.
pub(super) fn listed(names: impl ExactSizeIterator<Item = String>) -> String {
    let more = names.len().saturating_sub(3);
    let names: Vec<String> = names.take(3).collect();
    if more > 0 {
        format!("{} and {more} more", names.join(", "))
    } else {
        names.join(", ")
    }
}


impl Session {
    /// Keep bakes (waveform overviews, `peaks.rs`) in `store` between
    /// runs, or nowhere.
    pub(crate) fn set_bakes(&mut self, store: Option<crate::bake::Store>) {
        self.sounds.audio.bakes = store;
    }

    /// The bake cache, when there is one.
    pub(crate) fn bakes_mut(&mut self) -> Option<&mut crate::bake::Store> {
        self.sounds.audio.bakes.as_mut()
    }

    /// Play long files from the disk instead of memory: the decoded sound
    /// of a file larger than `megabytes` is kept in `dir` and read as it is
    /// played (`paw_engine::samples`). With `megabytes` at 0, or no `dir`,
    /// every file is held in memory. Files loaded already stay where they are.
    pub(crate) fn set_media_store(&mut self, dir: Option<PathBuf>, megabytes: f64) {
        let store = dir
            .filter(|_| megabytes.is_finite() && megabytes > 0.0)
            .map(|dir| paw_engine::DiskStore {
                dir,
                limit: (megabytes * 1_048_576.0) as u64,
            });
        let same = match (&store, &self.sounds.audio.store) {
            (Some(a), Some(b)) => a.dir == b.dir && a.limit == b.limit,
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.sounds.audio.store = store;
            // What is loaded next is held as the new setting says; what
            // plays now plays on from where it is.
            self.sounds.audio.forget_loaded();
        }
    }

    /// Where long files' decoded sound is kept, and past what size in megabytes.
    pub(crate) fn media_store(&self) -> Option<(PathBuf, f64)> {
        let store = self.sounds.audio.store.as_ref()?;
        Some((store.dir.clone(), store.limit as f64 / 1_048_576.0))
    }

    /// Bring in from the disk what the song is about to play of the files
    /// that are played from there, so that the audio thread does not have
    /// to wait for it: the next seconds from `beat`, and from the loop's
    /// start when the loop is on.
    pub(super) fn read_ahead_from(&mut self, beat: f64) {
        self.sounds.read_ahead_at = self.clock.now;
        if self.sounds.audio.store.is_none() {
            return;
        }
        const AHEAD: f64 = 8.0;
        let rate = self.engine.handle.sample_rate as u32;
        let map = self.doc.project.tempo_map();
        let now = map.seconds(beat);
        let mut windows = vec![(now, now + AHEAD)];
        let t = &self.transport;
        if t.loop_enabled && t.loop_end > t.loop_start {
            let start = map.seconds(t.loop_start);
            windows.push((start, start + AHEAD));
        }
        for clip in self.doc.project.all_parts().flat_map(|t| &t.clips) {
            let ClipContent::Audio { file, offset, .. } = &clip.content else {
                continue;
            };
            let Some(data) = self.sounds.audio.playing(file, rate).filter(|d| d.on_disk()) else {
                continue;
            };
            let (begins, ends) = (
                map.seconds(clip.start),
                map.seconds(clip.start + clip.length),
            );
            for (from, to) in &windows {
                let (from, to) = (from.max(begins), to.min(ends));
                if to > from {
                    data.advise(offset + from - begins, offset + to - begins);
                }
            }
        }
    }

    /// [`read_ahead_from`](Self::read_ahead_from) the playhead, a few times
    /// a second of schedule time while the song plays. Called every turn.
    pub(crate) fn read_ahead(&mut self) {
        if self.play.playing && self.clock.now - self.sounds.read_ahead_at >= super::upkeep::READ_AHEAD {
            self.read_ahead_from(self.position());
        }
    }

    /// When the song that plays is next read ahead of the playhead.
    pub(super) fn read_ahead_agenda(&self) -> Agenda {
        let next_due = self.play.playing.then(|| self.sounds.read_ahead_at + super::upkeep::READ_AHEAD);
        Agenda { next_due, ..Agenda::default() }
    }

    /// Take what the hash worker learned. Gives true when it learned a
    /// file: the news that it rings for.
    pub(super) fn poll_hashes(&mut self) -> bool {
        let Some(changed) = self.sounds.sources.poll() else {
            return false;
        };
        if !changed.is_empty() {
            self.doc.undo.touched = true;
            self.tell_changed(changed);
            self.flush();
        }
        true
    }

    /// Make the paths of a project just read from `path` absolute, and look
    /// for files that are not where it says. Reports what is missing once.
    /// Returns whether a file was found somewhere else or holds other bytes
    /// than the project recorded: the project then differs from its file.
    pub(super) fn find_media(&mut self, project: &mut Project, path: &Path) -> bool {
        let dir = project_dir(path);
        map_files(project, |file| {
            file.is_relative().then(|| tidy(&dir.join(file)))
        });
        self.sounds.audio.upkeep.stale.clear();
        let recorded = self.recorded_media(path);
        self.sounds.sources.open(recorded);
        let mut finder = Finder::default();
        let found = finder.relink(project, std::slice::from_ref(&dir), &mut self.sounds.sources);
        self.report_media(&found);
        let used = sources_of(project);
        let changed = self.sounds.sources.check(used.iter().map(PathBuf::as_path));
        let told = !changed.is_empty();
        self.tell_changed_in(project, changed);
        !found.moved.is_empty() || told
    }

    /// The media table that the project at `path` recorded: its folder's
    /// `media.json`, by absolute paths. Empty for a project in one file.
    fn recorded_media(&mut self, path: &Path) -> MediaTable {
        if path.file_name().is_none_or(|n| n != PROJECT_FILE) {
            return MediaTable::default();
        }
        let dir = project_dir(path);
        let file = dir.join(MEDIA_FILE);
        let Ok(bytes) = std::fs::read(&file) else {
            return MediaTable::default();
        };
        match MediaTable::from_json(&bytes) {
            Ok(table) => table.renamed(|p| Some(self.places.home.resolve(p, &dir))),
            Err(e) => {
                self.doc.warnings.push(format!(
                    "{}: {e}; paw learns what each file is again",
                    file.display()
                ));
                MediaTable::default()
            }
        }
    }

    /// Tell once of each file that holds other bytes than the project
    /// recorded, and make its clips play the new file (see
    /// [`play_new_files`](Self::play_new_files)).
    pub(super) fn tell_changed(&mut self, changed: Vec<Changed>) {
        if changed.is_empty() {
            return;
        }
        let project = self.doc.project.clone();
        self.tell_changed_in(&project, changed);
    }

    /// [`tell_changed`](Self::tell_changed) for `project`, which may not be
    /// the open one yet (a project being opened). A file that the watch
    /// read again already plays its new bytes: it is not told of nor read
    /// again a second time, only its stale bakes are noted.
    fn tell_changed_in(&mut self, project: &Project, changed: Vec<Changed>) {
        if changed.is_empty() {
            return;
        }
        self.note_stale(project, &changed);
        let paths: Vec<PathBuf> = changed
            .into_iter()
            .map(|Changed { path, .. }| path)
            .filter(|path| !self.files_watch.take_read_again(path))
            .collect();
        for path in &paths {
            self.doc.warnings.push(format!(
                "{} changed since the project was saved: its clips play the new file",
                some_names(std::slice::from_ref(path))
            ));
        }
        if !paths.is_empty() {
            self.play_new_files(&paths);
        }
    }

    /// Make the clips and the frozen parts that play one of `files` play
    /// it as it is on the disk now: what was worked out from the old bytes
    /// (the decoded sound, its waveform, the versions of its stretched
    /// clips) is made again, and the next flush builds them again.
    pub(super) fn play_new_files(&mut self, files: &[PathBuf]) {
        for path in files {
            self.sounds.audio.forget(path);
        }
        let plays_one = |clip: &Arc<Clip>| {
            matches!(clip.playable(), Some(ClipContent::Audio { file, .. }) if files.contains(file))
        };
        self.engine.mirror.forget(|synced| super::editing::build_again(synced, plays_one));
        self.engine.mirror.map.replay_files(files);
        self.doc.dirty = true;
    }

    /// Give the background hashing the files that the project uses and
    /// nothing knows yet (an import, a recording). Called every turn; the
    /// upkeep takes what it learned (`poll_hashes`).
    pub(crate) fn poll_media(&mut self) {
        // A stretched clip waits for the hash of its file: its file goes
        // to the worker now, not at the next look for new files.
        self.sounds.sources.notice(self.sounds.audio.upkeep.unhashed.iter().map(PathBuf::as_path));
        if self.sounds.sources.due(self.clock.now) {
            let used = sources_of(&self.doc.project);
            self.sounds.sources.notice(used.iter().map(PathBuf::as_path));
        }
    }

    /// The `media.json` of the project for its folder `dir`: a record of
    /// each file the project uses, under the path the clips name it by in
    /// the folder. A file with no record yet is hashed now: a save names
    /// every file that is there by its hash.
    pub(super) fn media_for_folder(&mut self, dir: &Path) -> MediaTable {
        let used = sources_of(&self.doc.project);
        let changed = self.sounds.sources.complete(used.iter().map(PathBuf::as_path));
        self.sounds.sources.tell_later(changed);
        let dir = tidy(dir);
        self.sounds.sources.table().renamed(|path| {
            used.contains(path).then(|| {
                tidy(path)
                    .strip_prefix(&dir)
                    .ok()
                    .filter(|rel| !rel.as_os_str().is_empty())
                    .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
            })
        })
    }

    /// Say what was found and what is missing, in one message each.
    fn report_media(&mut self, found: &Found) {
        if !found.moved.is_empty() {
            let files: Vec<PathBuf> = found.moved.iter().map(|m| m.0.clone()).collect();
            self.doc.warnings.push(format!(
                "found {} moved media file{} ({}); save to keep the new place",
                files.len(),
                if files.len() == 1 { "" } else { "s" },
                some_names(&files)
            ));
        }
        self.report_refused(found);
        if !found.missing.is_empty() {
            self.doc.warnings.push(format!(
                "{} media file{} missing ({}): {} clips are offline; :media.relink finds them",
                found.missing.len(),
                if found.missing.len() == 1 {
                    " is"
                } else {
                    "s are"
                },
                some_names(&found.missing),
                if found.missing.len() == 1 {
                    "its"
                } else {
                    "their"
                },
            ));
        }
        if !found.missing.is_empty() || !found.moved.is_empty() {
            let missing = MediaMissing { files: found.missing.clone(), found: found.moved.len() };
            self.doc.emit(E::MediaMissing(missing));
        }
    }

    /// One message for each file that a search did not take because it
    /// holds other bytes than the missing file did.
    fn report_refused(&mut self, found: &Found) {
        for (missing, other) in &found.refused {
            self.doc.warnings.push(other_sound(missing, other));
        }
    }

    /// Files the project's clips play that are not there, once each.
    pub(crate) fn media_missing(&self) -> Vec<PathBuf> {
        let derived = derived_files(&self.doc.project);
        files(&self.doc.project)
            .into_iter()
            .filter(|f| !f.is_file() && !derived.contains(f))
            .collect()
    }

    /// How many times the pages of the loaded sound `file` were given back.
    pub(crate) fn media_releases(&self, file: &Path) -> u64 {
        self.sounds.audio.releases(file)
    }

    /// Every file the project's clips play.
    pub(crate) fn media_list(&self) -> Vec<MediaFile> {
        let dir = self.opened.path.as_deref().map(|p| tidy(&project_dir(p)));
        files(&self.doc.project)
            .into_iter()
            .map(|path| {
                let record = self.sounds.sources.record(&path);
                MediaFile {
                    missing: !path.is_file(),
                    inside: dir.as_ref().is_some_and(|d| tidy(&path).starts_with(d)),
                    on_disk: self.sounds.audio.on_disk(&path).unwrap_or(false),
                    hash: record.map(|r| r.hash.to_string()),
                    size: record.map(|r| r.size),
                    path,
                }
            })
            .collect()
    }

    /// Point the clips that play `from` at `to`, and look beside `to` for
    /// the other missing files. One undo step. A file with other bytes than
    /// `from` had is refused unless `anyway`: it becomes a new source.
    pub(crate) fn media_relink(&mut self, from: &Path, to: &Path, anyway: bool) -> Result<MediaFound> {
        let to = std::path::absolute(to).unwrap_or_else(|_| to.to_path_buf());
        if !to.is_file() {
            bail!("{} is not a file", to.display());
        }
        self.sounds.audio.length(&to)?;
        if !files(&self.doc.project).contains(from) {
            bail!("no clip plays {}", from.display());
        }
        if !anyway
            && let Some(record) = self.sounds.sources.record(from).cloned()
            && !self.sounds.sources.is(&to, &record)
        {
            bail!("{}", other_sound(from, &to));
        }
        let clips = self.doc.edit(|p| Ok(map_files(p, |f| (f == from).then(|| to.clone()))))?;
        let dir = to.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut result = self.media_search(&dir)?;
        result.clips = Some(clips);
        Ok(result)
    }

    /// Look for every missing file in a directory tree, and point the clips
    /// at what is found. One undo step.
    pub(crate) fn media_search(&mut self, dir: &Path) -> Result<MediaFound> {
        if !dir.is_dir() {
            bail!("{} is not a directory", dir.display());
        }
        let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
        let mut finder = Finder::searching(dir.clone());
        let mut project = self.doc.project.clone();
        let found = finder.relink(&mut project, &[dir], &mut self.sounds.sources);
        self.report_refused(&found);
        if !found.moved.is_empty() {
            let moved: HashMap<PathBuf, PathBuf> = found.moved.iter().cloned().collect();
            self.doc.edit(|p| Ok(map_files(p, |f| moved.get(f).cloned())))?;
        }
        Ok(MediaFound { found: found.moved.len(), missing: found.missing, clips: None })
    }

    /// Copy every file the project plays from outside its directory tree
    /// into `media` beside the project file, and point the clips at the
    /// copies. The originals stay. A file with the same bytes as one the
    /// project has in its folder already, or as one copied before it, is
    /// not copied again: its clips play that one. One undo step.
    pub(crate) fn media_collect(&mut self) -> Result<MediaCollected> {
        let path = self.opened.path.clone().context(
            "the project has no file yet: save it first, so that its files have somewhere to go",
        )?;
        let dir = tidy(&project_dir(&path));
        let media = dir.join(MEDIA_DIR);
        let mut copies: HashMap<PathBuf, PathBuf> = HashMap::new();
        let mut missing = Vec::new();
        let used = sources_of(&self.doc.project);
        let (inside, outside): (Vec<&PathBuf>, Vec<&PathBuf>) =
            used.iter().partition(|f| tidy(f).starts_with(&dir));
        // The project's own files, by their bytes.
        let mut have: HashMap<SourceHash, PathBuf> = HashMap::new();
        for file in inside {
            if let Ok(hash) = self.sounds.sources.hash_now(file) {
                have.entry(hash).or_insert_with(|| file.clone());
            }
        }
        let mut same = 0;
        for file in outside {
            if !file.is_file() {
                missing.push(file.clone());
                continue;
            }
            let hash = self
                .sounds.sources
                .hash_now(file)
                .with_context(|| format!("reading {}", file.display()))?;
            if let Some(copy) = have.get(&hash) {
                copies.insert(file.clone(), copy.clone());
                same += 1;
                continue;
            }
            let copy = copy_into(file, &media, &mut self.sounds.sources, self.files_watch.own())?;
            have.insert(hash, copy.clone());
            copies.insert(file.clone(), copy);
        }
        if !copies.is_empty() {
            self.doc.edit(|p| Ok(map_files(p, |f| copies.get(f).cloned())))?;
        }
        Ok(MediaCollected { copied: copies.len() - same, same, missing, dir: media })
    }

    /// Copy every file that `project` (not the session's) plays into
    /// `media` of the new project folder `dir`, and point its clips at the
    /// copies by their path in `dir`. Files with the same bytes are copied
    /// once. A file that is not there keeps its path. Returns the
    /// `media.json` of the folder and the files that are missing.
    pub(super) fn media_gather(&mut self, project: &mut Project, dir: &Path) -> Result<(MediaTable, Vec<PathBuf>)> {
        let media = dir.join(MEDIA_DIR);
        let mut copies: HashMap<PathBuf, PathBuf> = HashMap::new();
        let mut by_hash: HashMap<SourceHash, PathBuf> = HashMap::new();
        let mut missing = Vec::new();
        for file in sources_of(project) {
            if !file.is_file() {
                missing.push(file);
                continue;
            }
            let hash = self
                .sounds.sources
                .hash_now(&file)
                .with_context(|| format!("reading {}", file.display()))?;
            let copy = match by_hash.get(&hash) {
                Some(copy) => copy.clone(),
                None => copy_into(&file, &media, &mut self.sounds.sources, self.files_watch.own())?,
            };
            by_hash.insert(hash, copy.clone());
            copies.insert(file, copy);
        }
        map_files(project, |f| copies.get(f).map(|c| c.strip_prefix(dir).unwrap_or(c).to_path_buf()));
        // The copies were hashed as they were written: the table names them.
        let copied: HashSet<&PathBuf> = copies.values().collect();
        let table = self
            .sounds.sources
            .table()
            .renamed(|path| copied.contains(&path.to_path_buf()).then(|| path.strip_prefix(dir).unwrap_or(path).to_path_buf()));
        Ok((table, missing))
    }

    /// Copy a file into `media` beside the project, for importing with
    /// `paw.opt.copy_imports` on. Gives the copy, or the file itself when it
    /// is in the project's tree already or the project has no file.
    pub(crate) fn media_adopt(&mut self, file: &Path) -> Result<PathBuf> {
        let Some(path) = self.opened.path.clone() else {
            return Ok(file.to_path_buf());
        };
        let file = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
        let dir = tidy(&project_dir(&path));
        if tidy(&file).starts_with(&dir) {
            return Ok(file);
        }
        copy_into(&file, &dir.join(MEDIA_DIR), &mut self.sounds.sources, self.files_watch.own())
    }
}


/// The message for a file that holds other bytes than `missing` did.
fn other_sound(missing: &Path, other: &Path) -> String {
    if missing.file_name() == other.file_name() {
        format!("{} has the same name but other sound", other.display())
    } else {
        format!(
            "{} has other sound than {} had",
            other.display(),
            some_names(&[missing.to_path_buf()])
        )
    }
}

/// Copy `file` into `dir` under its own name, or with a number added when a
/// different file has that name there already. A file with the same bytes
/// there already is used. The name of a new copy comes from `own`, which
/// claims it; the copy is hashed as it is written, beside its place, and
/// renamed there whole, so that a full disk leaves no half file.
fn copy_into(file: &Path, dir: &Path, sources: &mut Sources, own: &OwnWrites) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let name = file.file_name().context("a file to copy needs a name")?.to_string_lossy().into_owned();
    let (stem, ext) = paw_types::names::split_ext(&name);
    let size = std::fs::metadata(file)?.len();
    let same = (1..)
        .map(|n| if n == 1 { dir.join(&name) } else { dir.join(format!("{stem}-{n}{ext}")) })
        .map_while(|target| std::fs::metadata(&target).ok().map(|meta| (target, meta.len())))
        .find(|(target, len)| *len == size && same_bytes(file, target, sources));
    if let Some((target, _)) = same {
        return Ok(target);
    }
    let claim = own.new_file(dir, &name);
    let target = claim.path().to_path_buf();
    let tmp = own.begin(dir.join(format!(".{name}.part")));
    let hash = copy_hashing(file, &tmp)
        .with_context(|| format!("copying {} to {}", file.display(), dir.display()))?;
    claim.rename_from(&tmp).with_context(|| format!("writing {}", target.display()))?;
    sources.wrote(&target, hash);
    Ok(target)
}

/// Copy `from` to `to`, hashing the bytes as they pass.
fn copy_hashing(from: &Path, to: &OwnFile) -> std::io::Result<SourceHash> {
    let mut source = std::fs::File::open(from)?;
    let mut out = Hashing::new(to.create()?);
    std::io::copy(&mut source, &mut out)?;
    let (file, hash) = out.finish();
    file.sync_all()?;
    Ok(hash.into())
}

fn same_bytes(a: &Path, b: &Path, sources: &mut Sources) -> bool {
    match (sources.hash_now(a), sources.hash_now(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

