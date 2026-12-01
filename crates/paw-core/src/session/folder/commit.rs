//! The commit: the files of a layout written into the folder on the disk,
//! each in full beside its place and then renamed over it.

use super::*;

/// What a save did to the files.
#[derive(Debug, Default)]
pub(crate) struct Committed {
    /// Paths in the folder that were written, `project.toml` last.
    pub written: Vec<PathBuf>,
    /// Those that were the same already.
    pub unchanged: usize,
    /// Files moved in the folder, as a renamed part's are: (from, to).
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// Files the project does not use any more, now in `unused/`.
    pub unused: Vec<PathBuf>,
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
fn is_paws(rel: &Path) -> bool {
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

/// Run `f` on each item, on up to eight threads: flushes to the disk that
/// wait on each other less when they are asked for together.
fn in_parallel<T: Sync>(
    items: &[T],
    f: impl Fn(&T) -> std::io::Result<()> + Sync,
) -> std::io::Result<()> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8);
    if items.len() < 8 || threads < 2 {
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

/// Write the files of `layout` into `dir` that are not there already as
/// they are, the project file last, each written in full beside its place
/// and then renamed over it, so a crash leaves each file old or new. Files
/// paw wrote that the project does not use any more go to `unused/`, or are
/// moved to where a file of the same bytes is wanted (a renamed part).
/// The project file is renamed last, so that it is never newer than what
/// it names, and the one before is kept as `project.toml.bak`, from which
/// `:recover` puts a damaged one right. A folder that the moves leave
/// empty is removed.
pub(crate) fn commit(dir: &Path, layout: &Layout, only: Option<&BTreeSet<PathBuf>>, own: &OwnWrites) -> Result<Committed> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut done = Committed::default();
    let before = managed_files(dir);
    let leaving: Vec<PathBuf> = if only.is_some() {
        Vec::new()
    } else {
        before
            .iter()
            .filter(|p| !layout.files.contains_key(*p))
            .cloned()
            .collect()
    };
    let mut by_bytes: HashMap<Vec<u8>, Vec<PathBuf>> = HashMap::new();
    for rel in &leaving {
        if let Ok(bytes) = std::fs::read(dir.join(rel)) {
            by_bytes.entry(bytes).or_default().push(rel.clone());
        }
    }
    let mut staged = Vec::new();
    let mut gone = BTreeSet::new();
    let wanted = |rel: &PathBuf| only.is_none_or(|o| o.contains(rel));
    for (rel, bytes) in layout.files.iter().filter(|(rel, _)| wanted(rel)) {
        let path = dir.join(rel);
        if std::fs::read(&path).is_ok_and(|old| &old == bytes) {
            done.unchanged += 1;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        if !path.exists()
            && let Some(from) = by_bytes.get_mut(bytes).and_then(|list| list.pop())
        {
            own.rename(&dir.join(&from), &path)
                .with_context(|| format!("moving {} to {}", from.display(), rel.display()))?;
            gone.insert(from.clone());
            done.moved.push((from, rel.clone()));
            continue;
        }
        staged.push((rel.clone(), bytes));
    }
    in_parallel(&staged, |(rel, bytes)| {
        use std::io::Write;
        let tmp = own.begin(tmp_of(&dir.join(rel)));
        let mut file = tmp.create()?;
        file.write_all(bytes)?;
        file.sync_all()
    })
    .context("writing the project's files")?;
    let mut staged: Vec<PathBuf> = staged.into_iter().map(|(rel, _)| rel).collect();
    staged.sort_by_key(|rel| rel.as_os_str() == PROJECT_FILE);
    let mut touched_dirs = BTreeSet::new();
    for rel in &staged {
        let path = dir.join(rel);
        if rel.as_os_str() == PROJECT_FILE && path.is_file() {
            let bak = backup_of(dir);
            let _ = own.remove(&bak);
            if own.hard_link(&path, &bak).is_err() {
                let _ = own.copy(&path, &bak);
            }
        }
        own.rename(&tmp_of(&path), &path)
            .with_context(|| format!("writing {}", path.display()))?;
        done.written.push(rel.clone());
        touched_dirs.extend(path.parent().map(Path::to_path_buf));
    }
    for (_, to) in &done.moved {
        touched_dirs.extend(dir.join(to).parent().map(Path::to_path_buf));
    }
    for rel in leaving.iter().filter(|r| !gone.contains(*r)) {
        let place = unused_place(dir, rel);
        if let Some(parent) = dir.join(&place).parent() {
            std::fs::create_dir_all(parent)?;
        }
        own.rename(&dir.join(rel), &dir.join(&place))
            .with_context(|| format!("moving {} to {}", rel.display(), place.display()))?;
        done.unused.push(rel.clone());
        touched_dirs.extend(dir.join(&place).parent().map(Path::to_path_buf));
    }
    for rel in leaving.iter() {
        let mut parent = rel.parent();
        while let Some(p) = parent.filter(|p| !p.as_os_str().is_empty()) {
            if own.remove_dir(&dir.join(p)).is_err() {
                break;
            }
            parent = p.parent();
        }
    }
    if dir.join(GITATTRIBUTES_FILE).metadata().is_err() {
        own.write(&dir.join(GITATTRIBUTES_FILE), GITATTRIBUTES.as_bytes())?;
        done.written.push(GITATTRIBUTES_FILE.into());
    }
    touched_dirs.insert(dir.to_path_buf());
    sync_dirs(&touched_dirs);
    Ok(done)
}

/// The files that a save of a folder of before writes in each part folder,
/// whatever it is asked to write: a wire into a part is in the
/// `devices.chain` of that part, so one part alone in the new form loses the
/// outputs and sends that the other parts give it. Empty when each part
/// folder on the disk has its `devices.chain`.
fn converted_files(dir: &Path, layout: &Layout) -> Vec<PathBuf> {
    let new_form = |rel: &PathBuf| {
        !rel.ends_with(CHAIN_FILE) || dir.join(rel).exists() || !dir.join(rel.with_file_name(PART_FILE)).exists()
    };
    if layout.files.keys().all(new_form) {
        return Vec::new();
    }
    layout.files.keys().filter(|rel| rel.ends_with(CHAIN_FILE) || rel.ends_with(PART_FILE)).cloned().collect()
}

/// The files of `layout` that a save of `paths` (paths in the folder `dir`)
/// writes: those, each file not on the disk yet that a file written names
/// (the project file names all, a `part.json` the files in its folder),
/// and the files that a folder of before needs ([`converted_files`]).
pub(crate) fn files_to_save(dir: &Path, layout: &Layout, paths: &[PathBuf]) -> BTreeSet<PathBuf> {
    let mut only: BTreeSet<PathBuf> = paths.iter().cloned().collect();
    loop {
        let more: Vec<PathBuf> = layout
            .files
            .keys()
            .filter(|rel| !only.contains(*rel) && !dir.join(rel).exists())
            .filter(|rel| {
                only.iter().any(|o| {
                    o.as_os_str() == PROJECT_FILE
                        || (o.file_name().is_some_and(|n| n == PART_FILE) && o.parent().is_some_and(|f| rel.starts_with(f)))
                })
            })
            .cloned()
            .collect();
        if more.is_empty() {
            break;
        }
        only.extend(more);
    }
    only.extend(converted_files(dir, layout));
    only
}

/// Whether each file of `layout` is on the disk in the folder `dir` with
/// its bytes.
pub(crate) fn is_on_disk(dir: &Path, layout: &Layout) -> bool {
    layout.files.iter().all(|(rel, bytes)| std::fs::read(dir.join(rel)).is_ok_and(|old| &old == bytes))
}
