//! The commit: the files of a layout written into the folder on the disk,
//! each in full beside its place and then renamed over it.

use super::*;

/// What a save did to the files.
#[derive(Debug, Default)]
pub(crate) struct Committed {
    /// Paths in the folder that were written, `project.toml` last, but
    /// for the places of the files in `moved`.
    pub written: Vec<PathBuf>,
    /// Files moved in the folder, as a renamed part's are: (from, to).
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// Files now in `unused/`: those that the project does not use any
    /// more, and those that the session did not know and the save wrote
    /// over.
    pub unused: Vec<PathBuf>,
    /// Files written over that had changed outside paw since it last read
    /// or wrote them ([`ChangedOutside::WriteOver`]).
    pub over: Vec<PathBuf>,
}

/// What a commit does with a file that it would write over and that
/// changed outside paw since paw last read or wrote it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ChangedOutside {
    /// Write no file at all, and say why.
    #[default]
    Refuse,
    WriteOver,
}

/// Why a save that would write over `files` writes nothing, and the ways
/// out: `:w!` for a save of the files of one buffer, else `:wa!`.
fn refusal(files: &[PathBuf], scope: CommitScope<'_>) -> String {
    let over = if scope.only.is_some() { ":w!" } else { ":wa!" };
    let it = if files.len() == 1 { "it" } else { "them" };
    let names = crate::session::media::listed(files.iter().map(|rel| rel.display().to_string()));
    format!("nothing is saved: {names} changed outside paw. `{over}` writes over {it}, `:e!` reads {it} (your changes go)")
}

/// Which files of a folder a commit writes and moves.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CommitScope<'a> {
    /// The files of the layout that the commit writes, by their path in the
    /// folder: `None` for each file. With a set, no file moves to `unused/`.
    pub only: Option<&'a BTreeSet<PathBuf>>,
    /// The files of the folder that the session knows: the files that its
    /// open read and the files that its saves wrote. `None` for each file
    /// that paw manages in the folder.
    pub known: Option<&'a KnownFiles>,
    pub outside: ChangedOutside,
}

impl CommitScope<'_> {
    fn writes(&self, rel: &Path) -> bool {
        self.only.is_none_or(|only| only.contains(rel))
    }

    fn knows(&self, rel: &Path) -> bool {
        self.known.is_none_or(|known| known.contains_key(rel))
    }

    /// Whether the file `rel`, which holds `bytes` now, changed since the
    /// session last read or wrote it. A file that it does not know did not:
    /// a save keeps that one in `unused/`.
    fn changed_outside(&self, rel: &Path, bytes: &[u8]) -> bool {
        self.known.and_then(|known| known.get(rel)).is_some_and(|held| *held != Contents::of(bytes))
    }
}

/// Every file under the folders paw writes, by its path in the folder.
pub(super) fn managed_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = managed_folders().map(PathBuf::from).collect();
    while let Some(rel) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(dir.join(&rel)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = rel.join(entry.file_name());
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(t) if t.is_symlink() && in_section_root(section_path(&path)) => {}
                Ok(_) => {
                    if is_paws(&path) {
                        out.push(path);
                    }
                }
                Err(_) => {}
            }
        }
    }
    for name in top_managed_files() {
        if dir.join(name).is_file() {
            out.push(name.into());
        }
    }
    out.sort();
    out
}

/// Whether paw wrote the file at `rel` in a managed folder: not a
/// temporary file of a save cut short, and not a file in a section folder
/// of the song or of a nest whose name paw cannot keep, which
/// `read_sections` leaves where it is. `managed_files` also leaves out a
/// symbolic link in a section folder: the user made it, so a save never
/// moves it.
pub(super) fn is_paws(rel: &Path) -> bool {
    if rel.to_string_lossy().ends_with(TMP_SUFFIX) {
        return false;
    }
    let section = section_path(rel);
    !in_section_root(section) || section.to_str().is_some_and(|text| RelPath::parse(text).is_ok())
}

/// The path of `rel` below its place: below `nests/<name>/` for a file of a
/// nest, and `rel` itself for a file of the song.
fn section_path(rel: &Path) -> &Path {
    match rel.strip_prefix(NESTS_DIR) {
        Ok(in_nests) => {
            let mut below_the_nest = in_nests.components();
            below_the_nest.next();
            below_the_nest.as_path()
        }
        Err(_) => rel,
    }
}

fn in_section_root(rel: &Path) -> bool {
    rel.components().next().is_some_and(|c| SECTION_ROOTS.iter().any(|r| c.as_os_str() == *r))
}

fn tmp_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(TMP_SUFFIX);
    PathBuf::from(name)
}

/// Run `f` on each item, on [`FILE_THREADS`](super::FILE_THREADS) threads: flushes to the disk that
/// wait on each other less when they are asked for together.
fn in_parallel<T: Sync>(
    items: &[T],
    f: impl Fn(&T) -> std::io::Result<()> + Sync,
) -> std::io::Result<()> {
    let threads = super::FILE_THREADS;
    if items.len() < 8 {
        return items.iter().try_for_each(&f);
    }
    let chunk = items.len().div_ceil(threads);
    std::thread::scope(|s| {
        let f = &f;
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|chunk| s.spawn(move || chunk.iter().try_for_each(f)))
            .collect();
        handles.into_iter().try_for_each(|h| {
            h.join()
                .unwrap_or_else(|_| Err(std::io::Error::other("a writer stopped")))
        })
    })
}

/// Flush directories' entries (the renames in them) to the disk.
fn sync_dirs(dirs: &BTreeSet<PathBuf>) {
    let list: Vec<&PathBuf> = dirs.iter().collect();
    let _ = in_parallel(&list, |d| {
        crate::safe::sync_dir(d);
        Ok(())
    });
}

/// A place in `unused/` for `rel` that nothing has yet.
pub(crate) fn unused_place(dir: &Path, rel: &Path) -> PathBuf {
    let base = Path::new(UNUSED_DIR).join(rel);
    let mut place = base.clone();
    let mut n = 2;
    while dir.join(&place).exists() {
        let stem = base
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = base
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        place = base.with_file_name(format!("{stem}-{n}{ext}"));
        n += 1;
    }
    place
}

/// A step of a commit, in the order that [`Plan::steps`] gives. The
/// steps after a crash leave a folder in which each file that a file
/// names is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Keep a file that the session does not know, and that the save
    /// writes over with other bytes, in `unused/`: a second name of it,
    /// or a copy. The file stays at its path until the [`Step::Put`] of
    /// the path renames over it.
    Aside(PathBuf),
    /// Rename the file written beside the path over it. Before the
    /// project file, keep the old one as `project.toml.bak`.
    Put(PathBuf),
    /// Remove the old name of a file that went to another path with the
    /// same bytes (a renamed part): a file at the new path holds them.
    Drop(PathBuf),
    /// Move a file that the session knows and that the project does not
    /// use any more to `unused/`.
    Unused(PathBuf),
}

/// What a file written beside its place holds.
enum Source<'a> {
    Bytes(&'a [u8]),
    /// The bytes of a file that the project does not use any more, at
    /// this path in the folder: a second name of it, or a copy.
    SameAs(PathBuf),
}

/// The plan of a commit: the files to write beside their places, then the
/// steps. Each file goes in place after the files that it names
/// ([`Layout::naming_depth`]), the project file last. Files leave their
/// places only after the project file is in its place.
pub(crate) struct Plan<'a> {
    dir: &'a Path,
    beside: Vec<(PathBuf, Source<'a>)>,
    pub steps: Vec<Step>,
    moved: Vec<(PathBuf, PathBuf)>,
    leaving: Vec<PathBuf>,
    /// Files that a step writes over and that changed outside paw.
    outside: Vec<PathBuf>,
}

impl<'a> Plan<'a> {
    /// The plan to write `layout` into the folder `dir` as it is on the
    /// disk now.
    pub(crate) fn new(dir: &'a Path, layout: &'a Layout, scope: CommitScope<'_>) -> Self {
        let before = managed_files(dir);
        let leaving: Vec<PathBuf> = if scope.only.is_some() {
            Vec::new()
        } else {
            before.iter().filter(|p| !layout.files.contains_key(*p) && scope.knows(p)).cloned().collect()
        };
        let mut by_bytes: HashMap<Vec<u8>, Vec<PathBuf>> = HashMap::new();
        for rel in &leaving {
            if let Ok(bytes) = std::fs::read(dir.join(rel)) {
                by_bytes.entry(bytes).or_default().push(rel.clone());
            }
        }
        let mut plan = Self { dir, beside: Vec::new(), steps: Vec::new(), moved: Vec::new(), leaving, outside: Vec::new() };
        let mut puts = Vec::new();
        for (rel, bytes) in layout.files.iter().filter(|(rel, _)| scope.writes(rel)) {
            let path = dir.join(rel);
            let old = std::fs::read(&path).ok();
            if old.as_deref() == Some(bytes.as_slice()) {
                continue;
            }
            if old.as_deref().is_some_and(|old| scope.changed_outside(rel, old)) {
                plan.outside.push(rel.clone());
            }
            if old.is_some() && !scope.knows(rel) {
                plan.steps.push(Step::Aside(rel.clone()));
            }
            let same = if old.is_none() { by_bytes.get_mut(bytes).and_then(Vec::pop) } else { None };
            let source = match same {
                Some(from) => {
                    plan.moved.push((from.clone(), rel.clone()));
                    Source::SameAs(from)
                }
                None => Source::Bytes(bytes),
            };
            plan.beside.push((rel.clone(), source));
            puts.push(rel.clone());
        }
        if dir.join(GITATTRIBUTES_FILE).metadata().is_err() {
            plan.beside.push((GITATTRIBUTES_FILE.into(), Source::Bytes(GITATTRIBUTES.as_bytes())));
            puts.push(GITATTRIBUTES_FILE.into());
        }
        let mut depths = HashMap::new();
        puts.sort_by_cached_key(|rel| (rel.as_os_str() == PROJECT_FILE, std::cmp::Reverse(layout.naming_depth(rel, &mut depths))));
        plan.steps.extend(puts.into_iter().map(Step::Put));
        plan.steps.extend(plan.moved.iter().map(|(from, _)| Step::Drop(from.clone())));
        let gone: BTreeSet<&PathBuf> = plan.moved.iter().map(|(from, _)| from).collect();
        let unused: Vec<Step> = plan.leaving.iter().filter(|rel| !gone.contains(rel)).cloned().map(Step::Unused).collect();
        plan.steps.extend(unused);
        plan
    }

    /// Write each file beside its place, in full, and flush it to the disk:
    /// a file of the same bytes gets a second name there, or a copy. The
    /// folders of the places are made first.
    pub(crate) fn write_beside(&self, own: &OwnWrites) -> Result<()> {
        for (rel, _) in &self.beside {
            if let Some(parent) = self.dir.join(rel).parent() {
                std::fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
            }
        }
        in_parallel(&self.beside, |(rel, source)| {
            use std::io::Write;
            let tmp = tmp_of(&self.dir.join(rel));
            match source {
                Source::Bytes(bytes) => {
                    let claim = own.begin(tmp);
                    let mut file = claim.create()?;
                    file.write_all(bytes)?;
                    file.sync_all()
                }
                Source::SameAs(from) => {
                    let from = self.dir.join(from);
                    let _ = own.remove(&tmp);
                    if own.hard_link(&from, &tmp).is_err() {
                        own.copy(&from, &tmp)?;
                        std::fs::File::open(&tmp)?.sync_all()?;
                    }
                    Ok(())
                }
            }
        })
        .context("writing the project's files")
    }

    /// What the commit did before its steps.
    pub(crate) fn committed(&self) -> Committed {
        Committed { moved: self.moved.clone(), over: self.outside.clone(), ..Committed::default() }
    }

    /// Do `step`, and note it in `done`.
    pub(crate) fn run(&self, step: &Step, own: &OwnWrites, done: &mut Committed) -> Result<()> {
        let dir = self.dir;
        match step {
            Step::Aside(rel) => done.unused.push(keep_in_unused(dir, rel, own)?),
            Step::Unused(rel) => done.unused.push(move_to_unused(dir, rel, own)?),
            Step::Put(rel) => {
                let path = dir.join(rel);
                if rel.as_os_str() == PROJECT_FILE && path.is_file() {
                    let bak = backup_of(dir);
                    let _ = own.remove(&bak);
                    if own.hard_link(&path, &bak).is_err() {
                        let _ = own.copy(&path, &bak);
                    }
                }
                own.rename(&tmp_of(&path), &path).with_context(|| format!("writing {}", path.display()))?;
                if !self.moved.iter().any(|(_, to)| to == rel) {
                    done.written.push(rel.clone());
                }
            }
            Step::Drop(rel) => own.remove(&dir.join(rel)).with_context(|| format!("moving {}", rel.display()))?,
        }
        Ok(())
    }

    /// After the steps: remove each folder that the moves left empty, and
    /// flush the folders that the steps changed to the disk.
    pub(crate) fn finish(&self, own: &OwnWrites, done: &Committed) {
        let dir = self.dir;
        let mut touched_dirs: BTreeSet<PathBuf> = done.written.iter().filter_map(|rel| dir.join(rel).parent().map(Path::to_path_buf)).collect();
        touched_dirs.extend(done.moved.iter().filter_map(|(_, to)| dir.join(to).parent().map(Path::to_path_buf)));
        touched_dirs.extend(done.unused.iter().filter_map(|rel| dir.join(UNUSED_DIR).join(rel).parent().map(Path::to_path_buf)));
        for rel in self.leaving.iter().chain(done.unused.iter()) {
            let mut parent = rel.parent();
            while let Some(p) = parent.filter(|p| !p.as_os_str().is_empty()) {
                if own.remove_dir(&dir.join(p)).is_err() {
                    break;
                }
                parent = p.parent();
            }
        }
        touched_dirs.insert(dir.to_path_buf());
        sync_dirs(&touched_dirs);
    }
}

/// Write the files of `layout` into `dir` that are not there already as
/// they are, as [`Plan`] gives the steps: each written in full beside its
/// place and then renamed over it, so a crash leaves each file old or new,
/// and a file on the disk never names a file that is not there. The
/// project file before is kept as `project.toml.bak`, from which
/// `:recover` puts a damaged one right. A file that the session does not
/// know and that the save writes over gets a second name in `unused/`
/// first, and stays at its path until the new file is renamed over it. After the
/// project file, the old names of the files that a renamed part moved go,
/// and the files that the session knows and that the project does not use
/// any more go to `unused/`. A file that it does not know stays where it
/// is. A folder that the moves leave empty is removed.
///
/// # Errors
///
/// A write that fails, and a file that changed outside paw unless
/// `scope.outside` writes over it: then no file is written.
pub(crate) fn commit(dir: &Path, layout: &Layout, scope: CommitScope<'_>, own: &OwnWrites) -> Result<Committed> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut plan = Plan::new(dir, layout, scope);
    plan.outside.retain(|rel| !own.is_own(&dir.join(rel)));
    if scope.outside == ChangedOutside::Refuse && !plan.outside.is_empty() {
        bail!(refusal(&plan.outside, scope));
    }
    plan.write_beside(own)?;
    let mut done = plan.committed();
    for step in &plan.steps {
        plan.run(step, own, &mut done)?;
    }
    plan.finish(own, &done);
    Ok(done)
}

/// Give the file `rel` of the folder `dir` a second name in `unused/`, or
/// a copy there, and leave it at its path. Gives `rel`.
fn keep_in_unused(dir: &Path, rel: &Path, own: &OwnWrites) -> Result<PathBuf> {
    let place = unused_place(dir, rel);
    let to = dir.join(&place);
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let from = dir.join(rel);
    if own.hard_link(&from, &to).is_err() {
        own.copy(&from, &to).with_context(|| format!("keeping {} as {}", rel.display(), place.display()))?;
        std::fs::File::open(&to)?.sync_all()?;
    }
    Ok(rel.to_path_buf())
}

/// Move the file at `rel` in the folder `dir` to its place in `unused/`.
/// Gives `rel`.
fn move_to_unused(dir: &Path, rel: &Path, own: &OwnWrites) -> Result<PathBuf> {
    let place = unused_place(dir, rel);
    if let Some(parent) = dir.join(&place).parent() {
        std::fs::create_dir_all(parent)?;
    }
    own.rename(&dir.join(rel), &dir.join(&place))
        .with_context(|| format!("moving {} to {}", rel.display(), place.display()))?;
    Ok(rel.to_path_buf())
}

/// The files of `layout` that a save of `paths` (paths in the folder `dir`)
/// writes: a closed set. It holds `paths`, each new file (a file that is
/// not on the disk) that a file of the set names, and for each new file of
/// the set that no file of the set names, one file that names it, up to
/// `project.toml` ([`Layout::parents`]). So a file of the project on the
/// disk names each file that the save writes. The files that tell what
/// changed since a part was left out are written together
/// ([`files_of_since`]), and so are the files with another name of a part
/// from outside ([`files_of_new_names`]).
pub(crate) fn files_to_save(dir: &Path, layout: &Layout, paths: &[PathBuf]) -> BTreeSet<PathBuf> {
    let new: BTreeSet<&Path> = layout.files.keys().map(PathBuf::as_path).filter(|rel| !dir.join(rel).exists()).collect();
    let mut new_children: HashMap<PathBuf, Vec<&Path>> = HashMap::new();
    for rel in &new {
        for parent in layout.parents(rel) {
            new_children.entry(parent).or_default().push(rel);
        }
    }
    let mut queue: Vec<PathBuf> = paths.iter().cloned().chain(files_of_since(dir, layout)).chain(files_of_new_names(dir, layout)).collect();
    let mut only: BTreeSet<PathBuf> = queue.iter().cloned().collect();
    while let Some(rel) = queue.pop() {
        let children: Vec<PathBuf> = new_children.get(&rel).into_iter().flatten().map(|child| child.to_path_buf()).collect();
        let parents = if new.contains(rel.as_path()) { layout.parents(&rel) } else { Vec::new() };
        let named = parents.iter().any(|parent| only.contains(parent));
        let parent = parents.into_iter().filter(|parent| !named && layout.files.contains_key(parent)).take(1);
        for more in children.into_iter().chain(parent) {
            if only.insert(more.clone()) {
                queue.push(more);
            }
        }
    }
    only
}

/// The parts that the bytes of a `project.toml` or a `nest.toml` list.
fn parts_listed(bytes: &[u8]) -> Vec<PartListEntry> {
    #[derive(Default, serde::Deserialize)]
    struct Head {
        #[serde(default)]
        parts: Vec<PartListEntry>,
    }
    let head: Option<Head> = std::str::from_utf8(bytes).ok().and_then(|text| toml::from_str(text).ok());
    head.unwrap_or_default().parts
}

/// `project.toml` when what it tells of the parts left out ([`Since`]) is
/// not as on the disk in the folder `dir`, and with it the files of each
/// part that is back: `project.toml` alone tells which names these files
/// have, so the two change in one save.
fn files_of_since(dir: &Path, layout: &Layout) -> Vec<PathBuf> {
    let since_in = |bytes: &[u8]| -> BTreeMap<String, Since> {
        let since = |entry| match entry {
            PartListEntry::Since { folder, since } | PartListEntry::Outside { folder, since: Some(since), .. } => Some((folder, since)),
            PartListEntry::Name(_) | PartListEntry::Outside { .. } => None,
        };
        parts_listed(bytes).into_iter().filter_map(since).collect()
    };
    let Some(now) = layout.files.get(Path::new(PROJECT_FILE)) else { return Vec::new() };
    let there = since_in(&std::fs::read(dir.join(PROJECT_FILE)).unwrap_or_default());
    let now = since_in(now);
    if now == there {
        return Vec::new();
    }
    let back = there.keys().filter(|folder| !now.contains_key(*folder)).map(|folder| Path::new(PARTS_DIR).join(folder));
    let files = back.flat_map(|folder| [folder.join(PART_FILE), folder.join(CHAIN_FILE)]).filter(|file| layout.files.contains_key(file));
    std::iter::once(PathBuf::from(PROJECT_FILE)).chain(files).collect()
}

/// Each list of parts that gives a part from outside another name than the
/// same list on the disk in the folder `dir`, and with them the files whose
/// wires have the old name: the list tells which name these wires have.
fn files_of_new_names(dir: &Path, layout: &Layout) -> Vec<PathBuf> {
    let on_disk = |rel: &Path| std::fs::read(dir.join(rel)).unwrap_or_default();
    let names_in = |bytes: &[u8]| -> BTreeMap<crate::model::Id, String> {
        let name = |entry| match entry {
            PartListEntry::Outside { id, links, .. } => Some((id, links.name?)),
            PartListEntry::Name(_) | PartListEntry::Since { .. } => None,
        };
        parts_listed(bytes).into_iter().filter_map(name).collect()
    };
    let (mut files, mut old_names) = (Vec::new(), Vec::new());
    for (rel, bytes) in layout.files.iter().filter(|(rel, _)| rel.ends_with(PROJECT_FILE) || rel.ends_with(NEST_FILE)) {
        let now = names_in(bytes);
        let mut old = names_in(&on_disk(rel));
        old.retain(|id, name| now.get(id).is_some_and(|now| now != name));
        if !old.is_empty() {
            files.push(rel.clone());
            old_names.extend(old.into_values());
        }
    }
    if old_names.is_empty() {
        return files;
    }
    let has_old_name = |rel: &Path| {
        let bytes = on_disk(rel);
        let text = String::from_utf8_lossy(&bytes);
        old_names.iter().any(|name| text.contains(name))
    };
    files.extend(layout.files.keys().filter(|rel| rel.ends_with(CHAIN_FILE) && has_old_name(rel)).cloned());
    files
}

/// Whether each file of `layout` is on the disk in the folder `dir` with
/// its bytes.
pub(crate) fn is_on_disk(dir: &Path, layout: &Layout) -> bool {
    layout.files.iter().all(|(rel, bytes)| std::fs::read(dir.join(rel)).is_ok_and(|old| &old == bytes))
}
