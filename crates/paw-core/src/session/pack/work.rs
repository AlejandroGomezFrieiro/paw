//! The work of a pack, on a thread of its own: copy the sound files into
//! a staged folder, write the files of the project there, open the staged
//! folder again with nothing outside it in reach, and give the staged
//! folder the name of the destination. A failure or a cancel at any step
//! removes the staged folder, which only this work wrote, and leaves the
//! destination as it was.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::events::{PackEnded, PackStage, PackState};
use crate::media::hash::Incremental;
use crate::media::{MediaRecord, MediaTable, Probe};
use crate::model::{Project, SourceHash};
use crate::session::folder::{self, Home, MEDIA_DIR, MEDIA_FILE, SaveFolder, layout, read_from, tidy};
use crate::session::media::{files, map_files};
use crate::session::project_files::{DiskFiles, ProjectFiles};

/// The bytes that one step of a copy moves.
const CHUNK: usize = 1 << 20;

/// A sound file that the pack copies.
pub(super) struct Source {
    pub path: PathBuf,
    pub size: u64,
    /// The probe of the file when the session knows it already.
    pub probe: Option<Probe>,
}

/// What the job takes: a copy of the project, made the project's own.
pub(super) struct Order {
    /// The project with every reference to a folder or file outside
    /// made its own, its sound files by their absolute paths.
    pub project: Project,
    pub transport: Value,
    pub screen: Option<Value>,
    pub home: Home,
    /// The folder of the open project, when it has one: a file inside
    /// it keeps its path in the copy.
    pub folder: Option<PathBuf>,
    /// The files to copy: the files inside `folder` first.
    pub sources: Vec<Source>,
    /// The files that are not there. The copy names them as the project
    /// does, and they make the copy incomplete.
    pub missing: BTreeSet<PathBuf>,
    /// The names of the parts that the project was opened without.
    pub left_out: Vec<String>,
    pub staging: PathBuf,
    pub dest: PathBuf,
}

/// How far the job is. The job writes it, and the turn reads it.
#[derive(Default)]
pub(super) struct Progress {
    stage: AtomicU8,
    pub files: AtomicUsize,
    pub bytes: AtomicU64,
    pub of_files: usize,
    pub of_bytes: u64,
}

impl Progress {
    pub(super) fn new(of_files: usize, of_bytes: u64) -> Self {
        Self { of_files, of_bytes, ..Self::default() }
    }

    fn set(&self, stage: PackStage) {
        let at = match stage {
            PackStage::Copying => 0,
            PackStage::Writing => 1,
            PackStage::Checking => 2,
        };
        self.stage.store(at, Ordering::Relaxed);
    }

    pub(super) fn stage(&self) -> PackStage {
        match self.stage.load(Ordering::Relaxed) {
            0 => PackStage::Copying,
            1 => PackStage::Writing,
            _ => PackStage::Checking,
        }
    }
}

/// Where the job writes. The disk, or a disk of a test that fills up.
pub(crate) trait Disk: Send + Sync {
    /// Copy `from` to the new file `to`, and give the hash of its bytes.
    /// `step` gets the count of each piece of bytes copied, and its error
    /// stops the copy.
    fn copy(&self, from: &Path, to: &Path, step: &mut dyn FnMut(u64) -> io::Result<()>) -> io::Result<SourceHash>;

    /// Write `bytes` to the new file `path`.
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;
}

/// The disk of the machine.
pub(crate) struct RealDisk;

impl Disk for RealDisk {
    fn copy(&self, from: &Path, to: &Path, step: &mut dyn FnMut(u64) -> io::Result<()>) -> io::Result<SourceHash> {
        let mut input = std::fs::File::open(from)?;
        let mut output = std::fs::File::create_new(to)?;
        let mut hash = Incremental::new();
        let mut buffer = vec![0; CHUNK];
        loop {
            let n = input.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            output.write_all(&buffer[..n])?;
            hash.update(&buffer[..n]);
            step(n as u64)?;
        }
        output.sync_all()?;
        Ok(hash.finish().into())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut file = std::fs::File::create_new(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }
}

/// The files of the staged folder, and nothing outside it: the reader
/// finds no file that the copy left behind.
struct Confined<'a> {
    root: &'a Path,
}

impl Confined<'_> {
    fn reaches(&self, path: &Path) -> bool {
        tidy(path).starts_with(self.root)
    }
}

impl ProjectFiles for Confined<'_> {
    fn read(&self, path: &Path) -> io::Result<Cow<'_, [u8]>> {
        if !self.reaches(path) {
            return Err(io::Error::new(io::ErrorKind::NotFound, format!("{} is outside the copy", path.display())));
        }
        DiskFiles.read(path)
    }

    fn exists(&self, path: &Path) -> bool {
        self.reaches(path) && DiskFiles.exists(path)
    }

    fn files_under(&self, folder: &Path) -> Vec<PathBuf> {
        if self.reaches(folder) { DiskFiles.files_under(folder) } else { Vec::new() }
    }
}

/// Why the work stopped early.
enum Stop {
    Cancelled,
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for Stop {
    fn from(err: anyhow::Error) -> Self {
        Self::Failed(err)
    }
}

/// The job: run the order to its end. It never changes a file outside
/// the staged folder, and the destination only by the last rename.
pub(super) fn run(order: Order, disk: &dyn Disk, progress: &Progress, cancel: &AtomicBool) -> PackEnded {
    let mut ended = PackEnded {
        path: order.dest.clone(),
        state: PackState::Done,
        error: None,
        files: 0,
        bytes: 0,
        missing: order.missing.iter().cloned().collect(),
        left_out: order.left_out.clone(),
    };
    match stage_and_publish(&order, disk, progress, cancel) {
        Ok(()) => {
            ended.files = progress.files.load(Ordering::Relaxed);
            ended.bytes = progress.bytes.load(Ordering::Relaxed);
        }
        Err(stop) => {
            discard(&order.staging);
            match stop {
                Stop::Cancelled => ended.state = PackState::Cancelled,
                Stop::Failed(err) => {
                    ended.state = PackState::Failed;
                    ended.error = Some(format!("{err:#}"));
                }
            }
        }
    }
    ended
}

fn stage_and_publish(order: &Order, disk: &dyn Disk, progress: &Progress, cancel: &AtomicBool) -> Result<(), Stop> {
    std::fs::create_dir(&order.staging).with_context(|| format!("creating {}", order.staging.display()))?;
    let mut project = order.project.clone();
    let records = copy_sources(order, &mut project, disk, progress, cancel)?;
    progress.set(PackStage::Writing);
    let written = write_project(order, &project, &records, disk)?;
    if cancel.load(Ordering::Relaxed) {
        return Err(Stop::Cancelled);
    }
    progress.set(PackStage::Checking);
    check(&order.staging, &order.home, &written, &records, &order.missing)
        .context("the copy did not open as the project")?;
    if cancel.load(Ordering::Relaxed) {
        return Err(Stop::Cancelled);
    }
    publish(&order.staging, &order.dest)?;
    crate::safe::sync_dir(&crate::safe::folder_of(&order.dest));
    Ok(())
}

/// Copy each source into the staged folder, once for each content, and
/// point the clips of `project` at the copies by their path in it.
/// Gives the record of each copy by that path.
/// Remove the staged folder of a pack that stopped. The job made the folder
/// and each file in it, so no file of the user goes.
pub(super) fn discard(staging: &Path) {
    let _ = std::fs::remove_dir_all(staging);
}

fn copy_sources(
    order: &Order,
    project: &mut Project,
    disk: &dyn Disk,
    progress: &Progress,
    cancel: &AtomicBool,
) -> Result<MediaTable, Stop> {
    let mut taken: BTreeSet<PathBuf> = BTreeSet::new();
    let mut by_hash: HashMap<SourceHash, PathBuf> = HashMap::new();
    let mut copies: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut records = MediaTable::default();
    for source in &order.sources {
        if cancel.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        let rel = place_of(&source.path, order.folder.as_deref(), &taken);
        let target = order.staging.join(&rel);
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let mut step = |n: u64| {
            progress.bytes.fetch_add(n, Ordering::Relaxed);
            if cancel.load(Ordering::Relaxed) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
            }
            Ok(())
        };
        let hash = match disk.copy(&source.path, &target, &mut step) {
            Ok(hash) => hash,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => return Err(Stop::Cancelled),
            Err(err) => {
                return Err(Stop::Failed(
                    anyhow::Error::new(err).context(format!("copying {} into the copy", source.path.display())),
                ));
            }
        };
        progress.files.fetch_add(1, Ordering::Relaxed);
        if let Some(first) = by_hash.get(&hash) {
            std::fs::remove_file(&target).with_context(|| format!("removing the second copy {}", target.display()))?;
            copies.insert(source.path.clone(), first.clone());
            continue;
        }
        taken.insert(rel.clone());
        by_hash.insert(hash, rel.clone());
        copies.insert(source.path.clone(), rel.clone());
        let probe = source.probe.clone().unwrap_or_else(|| Probe::of_file(&target));
        records.insert(rel, MediaRecord { hash, size: source.size, probe });
    }
    map_files(project, |file| copies.get(file).cloned());
    Ok(records)
}

/// The path in the copy of the source `path`: its own path in the
/// project's folder, or a name in `media/` that no other copy has.
fn place_of(path: &Path, folder: Option<&Path>, taken: &BTreeSet<PathBuf>) -> PathBuf {
    if let Some(rel) = folder.and_then(|dir| tidy(path).strip_prefix(dir).ok().map(Path::to_path_buf))
        && !taken.contains(&rel)
    {
        return rel;
    }
    let name = path.file_name().map_or_else(|| "sound".into(), |n| n.to_string_lossy().into_owned());
    let (stem, ext) = paw_types::names::split_ext(&name);
    let free = |candidate: &str| {
        let rel = Path::new(MEDIA_DIR).join(candidate);
        taken.iter().any(|t| t.as_os_str().eq_ignore_ascii_case(rel.as_os_str()))
    };
    let name = paw_types::names::free(free, stem, ext, paw_types::names::Scheme::Dash);
    Path::new(MEDIA_DIR).join(name)
}

/// Write the files of `project` into the staged folder. Gives them by
/// their path in it.
fn write_project(order: &Order, project: &Project, records: &MediaTable, disk: &dyn Disk) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut laid = layout(project, &order.transport, order.screen.as_ref(), &SaveFolder::new(&order.staging, &order.home))?;
    if !records.is_empty() {
        laid.files.insert(MEDIA_FILE.into(), records.to_json());
    }
    for (rel, bytes) in &laid.files {
        let path = order.staging.join(rel);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        disk.write(&path, bytes).with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(laid.files)
}

/// Open the staged folder again with only its own files in reach, and
/// check it: every file it names is in it (or is one of `missing`), each
/// copy has the bytes of its source, and the project it holds writes the
/// same files again.
fn check(
    staging: &Path,
    home: &Home,
    written: &BTreeMap<PathBuf, Vec<u8>>,
    records: &MediaTable,
    missing: &BTreeSet<PathBuf>,
) -> Result<()> {
    let read = read_from(&Confined { root: staging }, home, staging)?;
    let project = &read.project;
    for part in project.all_parts() {
        if let Some(outside) = part.source.as_ref().or(part.chain_source.as_ref()) {
            bail!("the part {} still reads {}", part.name, outside.display());
        }
        for clip in part.clips.iter().chain(&part.cues) {
            if let Some(source) = clip.source.as_ref().filter(|s| !missing.contains(*s)) {
                bail!("the clip {} still reads {}", clip.name, source.display());
            }
        }
    }
    if let Some(nest) = project.nests.values().find(|n| n.source.is_some()) {
        bail!("the subproject {} still refers to a folder outside the copy", nest.name);
    }
    for file in files(project) {
        let path = if file.is_relative() { staging.join(&file) } else { file.clone() };
        let inside = tidy(&path).starts_with(staging);
        if inside && !path.is_file() {
            bail!("the copy has no {}", file.display());
        }
        if !inside && !missing.contains(&file) {
            bail!("the copy still plays {}, outside it", file.display());
        }
    }
    for (rel, record) in records.iter() {
        let hash = crate::media::hash::source(&staging.join(rel)).with_context(|| format!("reading {}", rel.display()))?;
        if hash != record.hash {
            bail!("{} holds other bytes than its source", rel.display());
        }
    }
    let again = layout(project, &read.transport, read.screen.as_ref(), &SaveFolder::new(staging, home))?;
    let ours = |files: &BTreeMap<PathBuf, Vec<u8>>| -> BTreeMap<PathBuf, Vec<u8>> {
        files.iter().filter(|(rel, _)| rel.as_path() != Path::new(MEDIA_FILE)).map(|(r, b)| (r.clone(), b.clone())).collect()
    };
    let (want, got) = (ours(written), ours(&again.files));
    if let Some(rel) = want.keys().chain(got.keys()).find(|rel| want.get(*rel) != got.get(*rel)) {
        bail!("{} does not read back as it was written", rel.display());
    }
    Ok(())
}

/// Give the staged folder the name `dest`, never over a file or a folder
/// that is there.
fn publish(staging: &Path, dest: &Path) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        match renameat_with(CWD, staging, CWD, dest, RenameFlags::NOREPLACE) {
            Ok(()) => return Ok(()),
            Err(rustix::io::Errno::EXIST) => bail!("{} is there now: paw writes over nothing", dest.display()),
            Err(rustix::io::Errno::INVAL | rustix::io::Errno::NOSYS) => {}
            Err(err) => return Err(io::Error::from(err)).with_context(|| format!("naming the copy {}", dest.display())),
        }
    }
    if std::fs::symlink_metadata(dest).is_ok() {
        bail!("{} is there now: paw writes over nothing", dest.display());
    }
    std::fs::rename(staging, dest).with_context(|| format!("naming the copy {}", dest.display()))
}

/// The folder of the project file `path`.
pub(super) fn folder_of_project(path: &Path) -> PathBuf {
    tidy(&folder::dir_of(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())))
}
