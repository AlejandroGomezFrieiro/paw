use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use paw_engine::Registry;
use paw_engine::backend::BackendChoice;

use super::*;
use crate::document::{ClipOpts, PartOpts};
use crate::events::PackState;
use crate::model::SourceHash;
use crate::session::project_files::{DiskFiles, ProjectFiles};

fn session(home: &Path) -> Session {
    let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
    session.places.dirs.data = Some(home.join("data"));
    session.places.dirs.cache = Some(home.join("cache"));
    session
}

fn tone(path: &Path, step: f32) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut w = paw_engine::wav::Writer::create(path, 48_000, paw_engine::wav::WavFormat::Int16).unwrap();
    for i in 0..4800 {
        let s = 0.5 * (i as f32 * step).sin();
        w.write(s).unwrap();
        w.write(s).unwrap();
    }
    w.finish().unwrap();
}

/// A song saved in `home/song` with clips of four files: one in its own
/// folder, two outside with the same name and other bytes, and one
/// outside with the bytes of the first.
fn song(home: &Path) -> Session {
    let mut session = session(home);
    let files = [
        home.join("song/stems/kick.wav"),
        home.join("a/loop.wav"),
        home.join("b/loop.wav"),
        home.join("c/kick-again.wav"),
    ];
    tone(&files[0], 0.05);
    tone(&files[1], 0.07);
    tone(&files[2], 0.09);
    std::fs::create_dir_all(home.join("c")).unwrap();
    std::fs::copy(&files[0], &files[3]).unwrap();
    let part = session.doc.part_add(PartOpts::default()).unwrap();
    for (at, file) in files.iter().enumerate() {
        let opts = ClipOpts { file: Some(file.clone()), start: at as f64 * 4.0, ..ClipOpts::default() };
        session.clip_add(part, opts).unwrap();
    }
    session.project_save(Some(&home.join("song")), Default::default()).unwrap();
    session
}

/// The files under `dir` with their bytes.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    DiskFiles.files_under(dir).into_iter().map(|f| (f.clone(), std::fs::read(&f).unwrap())).collect()
}

/// What a pack must leave as it was: the model, the undo history, whether
/// it has edits that are not saved, and the files of the project's folder.
#[derive(Debug, PartialEq)]
struct Kept {
    project: serde_json::Value,
    state: crate::history::StateId,
    modified: bool,
    folder: BTreeMap<PathBuf, Vec<u8>>,
}

fn kept(session: &Session, home: &Path) -> Kept {
    Kept {
        project: serde_json::to_value(&session.doc.project).unwrap(),
        state: session.doc.undo.history.current(),
        modified: session.doc.undo.touched || !session.doc.undo.history.at_saved(),
        folder: tree(&home.join("song")),
    }
}

fn finish(session: &mut Session) -> PackEnded {
    if let Some(running) = &session.packs.running {
        (running.work.end_wait())();
    }
    assert!(session.poll_packs(), "the pack ended");
    session.project_pack_last().expect("the end of the pack")
}

/// The names of the files of a folder, with no staged folder beside it.
fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    out.sort();
    out
}

#[test]
fn a_pack_opens_alone_with_one_copy_of_each_sound() {
    let home = tempfile::tempdir().unwrap();
    let mut session = song(home.path());
    session.doc.part_add(PartOpts::default()).unwrap();
    let before = kept(&session, home.path());
    let dest = home.path().join("out/song-pack");
    std::fs::create_dir_all(home.path().join("out")).unwrap();

    let plan = session.project_pack(&dest).unwrap();
    assert_eq!((plan.files, plan.outside.len(), plan.missing.len()), (4, 3, 0), "{plan:?}");
    let ended = finish(&mut session);

    assert_eq!((ended.state, ended.error.as_deref(), ended.files), (PackState::Done, None, 4));
    assert_eq!(kept(&session, home.path()), before, "the song, its history and its folder are as they were");
    assert_eq!(names(&home.path().join("out")), ["song-pack"], "no staged folder is left");
    let mut media = names(&dest.join("media"));
    media.sort();
    assert_eq!(media, ["loop-2.wav", "loop.wav"], "one copy of each sound, and no two names alike");
    assert!(dest.join("stems/kick.wav").is_file(), "a file of the song's folder keeps its path");
    for gone in ["song", "a", "b", "c"] {
        std::fs::rename(home.path().join(gone), home.path().join(format!("{gone}-away"))).unwrap();
    }
    let mut other = self::session(home.path());
    other.project_load(&dest).unwrap();
    assert_eq!(other.media_missing(), Vec::<PathBuf>::new(), "the copy plays only its own files");
    assert_eq!(other.doc.project.parts.len(), 2, "the part that was not saved is in the copy");
}

#[test]
fn a_destination_that_is_there_is_refused() {
    let home = tempfile::tempdir().unwrap();
    let mut session = song(home.path());
    let empty = home.path().join("empty");
    let full = home.path().join("full");
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("notes.txt"), b"mine").unwrap();
    let inside = home.path().join("song/copy");
    let before = kept(&session, home.path());
    for (dest, why) in [(&empty, "is there already"), (&full, "is there already"), (&inside, "project's own folder")] {
        let err = session.project_pack(dest).unwrap_err().to_string();
        assert!(err.contains(why), "{}: {err}", dest.display());
    }
    assert_eq!(names(&empty), Vec::<String>::new());
    assert_eq!(tree(&full), BTreeMap::from([(full.join("notes.txt"), b"mine".to_vec())]));
    assert_eq!(kept(&session, home.path()), before);
    assert!(session.project_pack_status().is_none(), "no pack runs");
}

/// A disk that fills up: at the first copy, or at the first file of the
/// project after the copies.
struct Full {
    copies: bool,
}

impl Disk for Full {
    fn copy(&self, from: &Path, to: &Path, step: &mut dyn FnMut(u64) -> io::Result<()>) -> io::Result<SourceHash> {
        if !self.copies {
            return Err(io::Error::from(io::ErrorKind::StorageFull));
        }
        RealDisk.copy(from, to, step)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        std::fs::write(path, &bytes[..bytes.len() / 2])?;
        Err(io::Error::from(io::ErrorKind::StorageFull))
    }
}

/// A disk whose copies hold one wrong byte.
struct Bitrot;

impl Disk for Bitrot {
    fn copy(&self, from: &Path, to: &Path, step: &mut dyn FnMut(u64) -> io::Result<()>) -> io::Result<SourceHash> {
        let hash = RealDisk.copy(from, to, step)?;
        let mut bytes = std::fs::read(to)?;
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        std::fs::write(to, bytes)?;
        Ok(hash)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        RealDisk.write(path, bytes)
    }
}

#[test]
fn a_failed_pack_leaves_nothing_beside_the_destination() {
    let disks: [(&str, Arc<dyn Disk>, &str); 3] = [
        ("full at the first copy", Arc::new(Full { copies: false }), "no storage space"),
        ("full at the first file of the project", Arc::new(Full { copies: true }), "no storage space"),
        ("a wrong byte in a copy", Arc::new(Bitrot), "other bytes than its source"),
    ];
    for (case, disk, why) in disks {
        let home = tempfile::tempdir().unwrap();
        let mut session = song(home.path());
        let before = kept(&session, home.path());
        session.set_pack_disk(disk);
        let dest = home.path().join("out/pack");
        std::fs::create_dir_all(home.path().join("out")).unwrap();
        session.project_pack(&dest).unwrap();
        let ended = finish(&mut session);
        let error = ended.error.unwrap_or_default().to_lowercase();
        assert_eq!(ended.state, PackState::Failed, "{case}");
        assert!(error.contains(why), "{case}: {error}");
        assert_eq!(names(&home.path().join("out")), Vec::<String>::new(), "{case}: nothing is left");
        assert_eq!(kept(&session, home.path()), before, "{case}");
    }
}

/// A disk whose copies wait until the test lets each one go.
struct Gated(Mutex<Receiver<()>>);

impl Disk for Gated {
    fn copy(&self, from: &Path, to: &Path, step: &mut dyn FnMut(u64) -> io::Result<()>) -> io::Result<SourceHash> {
        self.0.lock().unwrap().recv().map_err(io::Error::other)?;
        RealDisk.copy(from, to, step)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        RealDisk.write(path, bytes)
    }
}

#[test]
fn a_cancelled_pack_leaves_nothing_beside_the_destination() {
    let home = tempfile::tempdir().unwrap();
    let mut session = song(home.path());
    let before = kept(&session, home.path());
    let (gate, open): (Sender<()>, Receiver<()>) = channel();
    session.set_pack_disk(Arc::new(Gated(Mutex::new(open))));
    let dest = home.path().join("out/pack");
    std::fs::create_dir_all(home.path().join("out")).unwrap();
    session.project_pack(&dest).unwrap();
    let status = session.project_pack_status().expect("the pack runs");
    assert_eq!((status.stage, status.files, status.of_files), (crate::events::PackStage::Copying, 0, 4));
    assert!(session.project_pack(&home.path().join("out/other")).is_err(), "one pack at a time");

    assert!(session.project_pack_cancel());
    gate.send(()).unwrap();
    let ended = finish(&mut session);

    assert_eq!(ended.state, PackState::Cancelled);
    assert_eq!(names(&home.path().join("out")), Vec::<String>::new());
    assert_eq!(kept(&session, home.path()), before);
    assert!(!session.project_pack_cancel(), "nothing runs now");
}

#[test]
fn a_missing_file_makes_the_copy_incomplete() {
    let home = tempfile::tempdir().unwrap();
    let mut session = song(home.path());
    std::fs::remove_file(home.path().join("b/loop.wav")).unwrap();
    let dest = home.path().join("pack");
    let plan = session.project_pack(&dest).unwrap();
    let ended = finish(&mut session);
    assert_eq!(plan.missing, [home.path().join("b/loop.wav")]);
    assert_eq!((ended.state, ended.missing), (PackState::Done, vec![home.path().join("b/loop.wav")]));
}
