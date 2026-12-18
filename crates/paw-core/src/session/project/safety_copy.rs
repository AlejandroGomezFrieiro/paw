//! The file of a safety copy: the project as a project file holds it, and
//! a note about the copy first. A list of the copies reads only the note.
//!
//! The layout: `{"recovery":<note>,"version":1,"project":...,"transport":...,"take":...}`.
//! A copy written before the note came first has the same entries in
//! another order. [`read_note`] reads both.
//!
//! A session keeps three generations of each copy ([`Generations`]):
//! `<name>.json` is the newest, `<name>.1.json` and `<name>.2.json` the
//! two before it. [`list`] gives each group of generations once.

use std::collections::BTreeMap;
use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::FILE_VERSION;
use crate::session::Transport;
use crate::model::Project;

/// The first bytes of a safety copy that has its note first.
const HEAD: &[u8] = b"{\"recovery\":";

/// What a safety copy tells about itself: the project that it is a copy
/// of, when and by which session it was written.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(rename = "RecoveryNote")]
pub(crate) struct RecoveryNote {
    /// The file of the project. None for a project that has no file yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    /// The name of the project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// When the copy was written, in seconds since 1970.
    pub time: u64,
    /// The process of the session that wrote the copy. A copy whose process
    /// is gone was left by a session that ended badly.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// The token of the session that wrote the copy. A process id
    /// alone does not tell: the ids repeat after a reboot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// When the process `pid` started, in clock ticks after the boot: a process that
    /// runs with the same id but started at another time is another one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<u64>,
    /// Why the copy was written, when it is not the timer of the session:
    /// the message of a panic, or the tool that wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What tells the safety copies of this session from those of every other
/// session, also from those of a session that had the same process id
/// before a reboot: the process id and 64 random bits. Copies of this
/// session have it in their names and in their notes.
pub(crate) fn session_token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(|| {
        let mut random = std::collections::hash_map::RandomState::new().build_hasher();
        random.write_u32(std::process::id());
        format!("{}-{:016x}", std::process::id(), random.finish())
    })
}

/// When the process `pid` started, in clock ticks after the boot, as
/// `/proc/<pid>/stat` gives it. `None` when no such process runs.
pub(crate) fn process_started(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let fields = &stat[stat.rfind(')')? + 1..];
    fields.split_whitespace().nth(19)?.parse().ok()
}

/// A safety copy as it is written. The order of the fields is the order
/// in the file: the note must be first.
#[derive(Serialize)]
struct Written<'a> {
    recovery: &'a RecoveryNote,
    version: u32,
    project: &'a Project,
    transport: &'a Transport,
    take: &'a Value,
}

/// The bytes of a safety copy of `project`. `take` is the take that was
/// recorded when the copy was made, or null.
pub(in crate::session) fn bytes(
    note: &RecoveryNote,
    project: &Project,
    transport: &Transport,
    take: &Value,
) -> Result<Vec<u8>> {
    let written = Written { recovery: note, version: FILE_VERSION, project, transport, take };
    Ok(serde_json::to_vec(&written)?)
}

/// The note of the safety copy at `path`, or `None` for a file that is not
/// a safety copy. A copy with its note first is read only up to the end of
/// the note, so that a list of large copies stays quick.
pub(crate) fn read_note(path: &Path) -> Result<Option<RecoveryNote>> {
    let open = || File::open(path).with_context(|| format!("reading {}", path.display()));
    let mut reader = BufReader::new(open()?);
    let mut head = [0; HEAD.len()];
    if reader.read_exact(&mut head).is_ok() && head == HEAD {
        let note = serde_json::Deserializer::from_reader(reader).into_iter::<RecoveryNote>().next();
        return match note {
            Some(note) => Ok(Some(note.with_context(|| format!("reading the note of {}", path.display()))?)),
            None => Ok(None),
        };
    }
    #[derive(Deserialize)]
    struct Older {
        recovery: Option<RecoveryNote>,
    }
    let older: Older = serde_json::from_reader(BufReader::new(open()?))
        .with_context(|| format!("parsing {}", path.display()))?;
    Ok(older.recovery)
}

/// The files of one safety copy and the two copies before it, newest
/// first: `song.json`, `song.1.json`, `song.2.json`. Each name ends in
/// `.json`, and a name of a generation has no other dot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Generations([PathBuf; 3]);

impl Generations {
    /// The generations whose newest is `newest`.
    pub(crate) fn of(newest: &Path) -> Self {
        let stem = newest.with_extension("");
        let older = |n: u8| {
            let mut name = stem.clone().into_os_string();
            name.push(format!(".{n}.json"));
            PathBuf::from(name)
        };
        Self([newest.to_path_buf(), older(1), older(2)])
    }

    /// The generations that `file` is one of, and its place in them (0 is
    /// the newest).
    pub(crate) fn containing(file: &Path) -> (Self, usize) {
        let stem = file.with_extension("");
        let place = match stem.extension().and_then(|n| n.to_str()) {
            Some("1") => 1,
            Some("2") => 2,
            _ => return (Self::of(file), 0),
        };
        (Self::of(&stem.with_extension("json")), place)
    }

    /// The newest file, the name of the group.
    pub(crate) fn newest(&self) -> &Path {
        &self.0[0]
    }

    /// Each file, newest first.
    pub(crate) fn files(&self) -> &[PathBuf; 3] {
        &self.0
    }

    /// Make `staged` the newest copy, and each copy one generation older.
    /// The oldest goes. Each step is one rename, so a stop between two
    /// steps leaves each copy that was there under one of the names.
    pub(crate) fn publish(&self, staged: &Path) -> std::io::Result<()> {
        let [newest, first, second] = &self.0;
        for (from, to) in [(first, second), (newest, first)] {
            match std::fs::rename(from, to) {
                Err(err) if err.kind() != std::io::ErrorKind::NotFound => return Err(err),
                _ => {}
            }
        }
        std::fs::rename(staged, newest)
    }

    /// Make the renames of [`Generations::publish`] last through a power
    /// loss. It needs no lock: a forget only removes files.
    pub(crate) fn sync(&self) {
        crate::safe::sync_dir(&crate::safe::folder_of(self.newest()));
    }

    /// Remove each generation. A file that is not there is no error.
    pub(crate) fn remove(&self) {
        for file in &self.0 {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// A group of generations in a folder of safety copies, as [`list`] gives it.
#[derive(Debug, Clone, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "SafetyCopy")]
pub(crate) struct Listed {
    /// The newest copy of the group whose note can be read.
    pub file: PathBuf,
    /// The note of `file`.
    pub note: RecoveryNote,
    /// The older copies of the group whose notes can be read, newest first.
    pub older: Vec<PathBuf>,
}

/// The safety copies of a folder: each group once, and the files whose
/// note cannot be read.
#[derive(Debug, Default, Clone, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "SafetyCopies")]
pub(crate) struct Listing {
    pub copies: Vec<Listed>,
    pub broken: Vec<PathBuf>,
}

/// The safety copies in `dir`, grouped by their generations, in the order
/// of their names. Reads only the note of each file. A file that is not a
/// safety copy is left out. A folder that is not there has none.
pub(crate) fn list(dir: &Path) -> Listing {
    let mut groups: BTreeMap<PathBuf, [Option<PathBuf>; 3]> = BTreeMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") || entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let (generations, place) = Generations::containing(&path);
        groups.entry(generations.newest().to_path_buf()).or_default()[place] = Some(path);
    }
    let mut listing = Listing::default();
    for files in groups.into_values() {
        let mut found: Option<Listed> = None;
        for file in files.into_iter().flatten() {
            match read_note(&file) {
                Ok(Some(note)) => match &mut found {
                    Some(listed) => listed.older.push(file),
                    None => found = Some(Listed { file, note, older: Vec::new() }),
                },
                Ok(None) => {}
                Err(_) => listing.broken.push(file),
            }
        }
        listing.copies.extend(found);
    }
    listing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note() -> RecoveryNote {
        RecoveryNote {
            path: Some(PathBuf::from("/songs/a \"quoted\" name.json")),
            name: Some("a \"quoted\" name".into()),
            time: 1_700_000_000,
            pid: Some(4242),
            session: Some("4242-00000000000000ff".into()),
            started: Some(99),
            why: None,
        }
    }

    #[test]
    fn a_session_is_told_by_its_token_and_the_start_of_its_process() {
        let pid = std::process::id();
        assert!(session_token().starts_with(&format!("{pid}-")));
        assert_eq!(session_token(), session_token(), "one token for the whole session");
        assert!(process_started(pid).is_some(), "this process runs");
    }

    #[test]
    fn a_note_with_quotes_is_read_back_from_the_head_of_the_copy() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("copy.json");
        let mut project = Project::default();
        project.name = "\"recovery\":{\"pid\":1}".into();
        let bytes = bytes(&note(), &project, &Transport::default(), &Value::Null).unwrap();
        assert!(bytes.starts_with(HEAD), "the note is first: {}", String::from_utf8_lossy(&bytes[..40]));
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(read_note(&path).unwrap(), Some(note()));
    }

    #[test]
    fn the_note_is_read_without_the_rest_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cut.json");
        let bytes = bytes(&note(), &Project::default(), &Transport::default(), &Value::Null).unwrap();
        let end = bytes.windows(10).position(|w| w == b"\"version\":").unwrap();
        std::fs::write(&path, &bytes[..end + 3]).unwrap();
        assert_eq!(read_note(&path).unwrap(), Some(note()), "a copy cut short after its note");
    }

    #[test]
    fn older_copies_and_other_files_are_read_by_their_whole_text() {
        let dir = tempfile::tempdir().unwrap();
        let rows: [(&str, Option<RecoveryNote>); 3] = [
            (
                r#"{"project":{"name":"x"},"recovery":{"name":"a \"quoted\" name","path":"/songs/a \"quoted\" name.json","pid":4242,"time":1700000000},"version":1}"#,
                Some(RecoveryNote { session: None, started: None, ..note() }),
            ),
            (
                r#"{"project":{},"recovery":{"panic":"a bug","pid":7,"time":3},"version":1}"#,
                Some(RecoveryNote { time: 3, pid: Some(7), ..RecoveryNote::default() }),
            ),
            (r#"{"version":1,"project":{}}"#, None),
        ];
        for (i, (text, want)) in rows.into_iter().enumerate() {
            let path = dir.path().join(format!("{i}.json"));
            std::fs::write(&path, text).unwrap();
            assert_eq!(read_note(&path).unwrap(), want, "{text}");
        }
    }

    #[test]
    fn a_file_that_is_not_json_gives_an_error_that_names_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.json");
        std::fs::write(&path, "{ broken").unwrap();
        let Err(error) = read_note(&path) else { panic!("a broken file gave a note") };
        assert!(format!("{error:#}").contains("broken.json"), "{error:#}");
    }

    fn write_copy(path: &Path, note: &RecoveryNote) {
        std::fs::write(path, bytes(note, &Project::default(), &Transport::default(), &Value::Null).unwrap()).unwrap();
    }

    #[test]
    fn a_list_gives_each_session_once_with_its_newest_copy_that_can_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let timed = |time| RecoveryNote { time, ..note() };
        write_copy(&at("song-1-aa.json"), &timed(3));
        write_copy(&at("song-1-aa.1.json"), &timed(2));
        write_copy(&at("song-1-aa.2.json"), &timed(1));
        std::fs::write(at("song-2-bb.json"), "{ cut short").unwrap();
        write_copy(&at("song-2-bb.1.json"), &timed(5));
        std::fs::write(at("song-2-bb.json.tmp"), "a write that a stop cut").unwrap();
        std::fs::write(at("legacy.json"), r#"{"project":{},"recovery":{"pid":7,"time":4},"version":1}"#).unwrap();
        std::fs::write(at("notes.json"), r#"{"not":"a copy"}"#).unwrap();
        let listing = list(dir.path());
        let copies: Vec<(PathBuf, u64, Vec<PathBuf>)> =
            listing.copies.into_iter().map(|c| (c.file, c.note.time, c.older)).collect();
        assert_eq!(
            copies,
            [
                (at("legacy.json"), 4, vec![]),
                (at("song-1-aa.json"), 3, vec![at("song-1-aa.1.json"), at("song-1-aa.2.json")]),
                (at("song-2-bb.1.json"), 5, vec![]),
            ]
        );
        assert_eq!(listing.broken, [at("song-2-bb.json")], "the corrupt newest copy");
        assert_eq!(list(&at("not there")), Listing::default());
    }

    #[test]
    fn the_generations_of_a_copy_are_found_from_any_of_them() {
        let newest = Path::new("/r/untitled-12-ab.json");
        let generations = Generations::of(newest);
        assert_eq!(
            generations.files(),
            &[newest.to_path_buf(), PathBuf::from("/r/untitled-12-ab.1.json"), PathBuf::from("/r/untitled-12-ab.2.json")]
        );
        for (place, file) in generations.files().iter().enumerate() {
            assert_eq!(Generations::containing(file), (generations.clone(), place), "{}", file.display());
        }
        assert_eq!(Generations::containing(Path::new("/r/a.3.json")).1, 0, "only two older copies");
    }
}
