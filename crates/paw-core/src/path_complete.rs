//! The candidates of a path typed in the command line. The kernel reads
//! the folder, keeps the last one that it read, and builds each candidate
//! in Rust, so a folder of many thousand entries costs no Lua table for
//! each entry.

use std::time::SystemTime;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cmdline::Match;
use crate::dir_listing::{Detail, ListedEntry, list_dir, name_starts_with};

/// What a completion of a path asks for. `dir` is the folder to read.
/// `typed_dir` is the folder as the user typed it (`~/songs/`), which
/// starts each candidate. `stem` is the start of the name. `extensions`
/// keep only the files with those endings (ASCII case ignored), and none
/// of them keeps every file.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[schemars(rename = "PathQuery")]
pub(crate) struct PathQuery {
    pub dir: String,
    pub typed_dir: String,
    pub stem: String,
    #[serde(default)]
    pub extensions: Option<Vec<String>>,
}

/// What `cmdline_matches_path` asks for: the paths of `query`, between
/// the matches `first` and `last`, each path after `head`.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[schemars(rename = "PathMatches")]
pub(crate) struct PathMatches {
    pub query: PathQuery,
    pub head: String,
    pub quote: bool,
    pub first: Vec<Match>,
    pub last: Vec<Match>,
}

/// A candidate: the text that the user typed so far with the name, and
/// `ends` for a folder, whose text ends with `/`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "PathCandidate")]
pub(crate) struct PathCandidate {
    pub text: String,
    pub ends: bool,
}

/// The entries of the folder that the last completion read.
struct Read {
    dir: String,
    mtime: SystemTime,
    stem: String,
    entries: Vec<ListedEntry>,
}

/// The source of the folders of path completion. It keeps the last folder
/// that it read. A longer stem in the same folder, while the folder does
/// not change, filters the kept entries and reads nothing.
#[derive(Default)]
pub(crate) struct PathListing {
    last: Option<Read>,
}

/// The ending of a file name after its last dot, in lower case, or none.
fn ending(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((_, ending)) if !ending.is_empty() => ending,
        _ => "",
    }
}

fn kept_by_extension(name: &str, extensions: &[String]) -> bool {
    let ending = ending(name);
    extensions.iter().any(|wanted| wanted.eq_ignore_ascii_case(ending))
}

impl PathListing {
    /// The candidates of `query`, folders first, each group by text.
    pub(crate) fn candidates(&mut self, query: &PathQuery) -> Vec<PathCandidate> {
        let mtime = std::fs::metadata(&query.dir).and_then(|m| m.modified()).ok();
        self.candidates_with(query, mtime, |dir, stem| list_dir(dir, stem, Detail::Type))
    }

    fn candidates_with(
        &mut self,
        query: &PathQuery,
        mtime: Option<SystemTime>,
        read: impl FnOnce(&str, &str) -> Vec<ListedEntry>,
    ) -> Vec<PathCandidate> {
        let entries = self.entries_of(query, mtime, read);
        let hidden_too = query.stem.starts_with('.');
        let mut out: Vec<PathCandidate> = entries
            .iter()
            .filter(|e| hidden_too || !e.name.starts_with('.'))
            .filter(|e| e.is_dir || query.extensions.as_ref().is_none_or(|x| kept_by_extension(&e.name, x)))
            .map(|e| {
                let text = format!("{}{}{}", query.typed_dir, e.name, if e.is_dir { "/" } else { "" });
                PathCandidate { text, ends: e.is_dir }
            })
            .collect();
        out.sort_by(|a, b| b.ends.cmp(&a.ends).then_with(|| a.text.cmp(&b.text)));
        out
    }

    /// The entries of `query.dir` that start with the stem: the kept ones
    /// filtered again when they hold them, else a new read.
    fn entries_of(
        &mut self,
        query: &PathQuery,
        mtime: Option<SystemTime>,
        read: impl FnOnce(&str, &str) -> Vec<ListedEntry>,
    ) -> &[ListedEntry] {
        let holds = |last: &Read| {
            last.dir == query.dir
                && mtime == Some(last.mtime)
                && name_starts_with(query.stem.as_ref(), &last.stem)
        };
        match (self.last.take(), mtime) {
            (Some(mut last), Some(_)) if holds(&last) => {
                last.entries.retain(|e| name_starts_with(e.name.as_ref(), &query.stem));
                last.stem.clone_from(&query.stem);
                self.last.insert(last).entries.as_slice()
            }
            (_, Some(mtime)) => {
                let entries = read(&query.dir, &query.stem);
                let last = Read { dir: query.dir.clone(), mtime, stem: query.stem.clone(), entries };
                self.last.insert(last).entries.as_slice()
            }
            (_, None) => &[],
        }
    }
}

/// The match of the command line for `candidate`: the line `head` before
/// the path, and the path in quotes when `quote` and it holds a space.
pub(crate) fn match_of(head: &str, quote: bool, candidate: PathCandidate) -> Match {
    let shown = if quote && candidate.text.contains(' ') { format!("\"{}\"", candidate.text) } else { candidate.text };
    Match {
        text: format!("{head}{shown}"),
        desc: candidate.ends.then(|| "directory".to_owned()),
        label: shown,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use super::*;

    fn entry(name: &str, is_dir: bool) -> ListedEntry {
        ListedEntry { name: name.to_owned(), is_dir, mtime: None }
    }

    fn query(stem: &str, extensions: Option<&[&str]>) -> PathQuery {
        PathQuery {
            dir: "/songs".to_owned(),
            typed_dir: "/songs/".to_owned(),
            stem: stem.to_owned(),
            extensions: extensions.map(|x| x.iter().map(|e| (*e).to_owned()).collect()),
        }
    }

    type Row = (&'static str, Option<&'static [&'static str]>, &'static [&'static str]);

    fn names(candidates: Vec<PathCandidate>) -> Vec<String> {
        candidates.into_iter().map(|c| c.text.trim_start_matches("/songs/").to_owned()).collect()
    }

    fn folder() -> Vec<ListedEntry> {
        vec![
            entry(".hidden.wav", false),
            entry("ab", true),
            entry("ab.c", true),
            entry("Song.WAV", false),
            entry("Songs", true),
            entry("notes.txt", false),
            entry("noext", false),
            entry("solo.mid", false),
        ]
    }

    #[test]
    fn candidates_are_folders_then_files_hidden_ones_only_after_a_dot_and_filtered_by_ending() {
        let at = SystemTime::UNIX_EPOCH;
        let rows: [Row; 5] = [
            ("", None, &["Songs/", "ab.c/", "ab/", "Song.WAV", "noext", "notes.txt", "solo.mid"]),
            (".", None, &[".hidden.wav"]),
            ("so", Some(&["wav", "mid"]), &["Songs/", "Song.WAV", "solo.mid"]),
            ("", Some(&[]), &["Songs/", "ab.c/", "ab/"]),
            ("no", Some(&["txt"]), &["notes.txt"]),
        ];
        for (stem, extensions, want) in rows {
            let all = folder();
            let got = PathListing::default().candidates_with(&query(stem, extensions), Some(at), |_, _| {
                all.into_iter().filter(|e| name_starts_with(e.name.as_ref(), stem)).collect()
            });
            assert_eq!(names(got), want, "stem {stem:?}, endings {extensions:?}");
        }
    }

    #[test]
    fn a_folder_is_read_again_only_when_the_stem_does_not_grow_or_the_folder_changed() {
        let at = SystemTime::UNIX_EPOCH;
        let reads = Cell::new(0);
        let mut listing = PathListing::default();
        let mut ask = |stem: &str, mtime: SystemTime| {
            let all = folder();
            names(listing.candidates_with(&query(stem, None), Some(mtime), |_, prefix| {
                reads.set(reads.get() + 1);
                all.into_iter().filter(|e| name_starts_with(e.name.as_ref(), prefix)).collect()
            }))
        };
        assert_eq!(ask("s", at), ["Songs/", "Song.WAV", "solo.mid"]);
        assert_eq!(ask("so", at), ["Songs/", "Song.WAV", "solo.mid"]);
        assert_eq!(ask("sol", at), ["solo.mid"]);
        assert_eq!(reads.get(), 1, "a longer stem filters what is kept");
        assert_eq!(ask("so", at), ["Songs/", "Song.WAV", "solo.mid"]);
        assert_eq!(reads.get(), 2, "a shorter stem reads again");
        assert_eq!(ask("so", at + Duration::from_secs(1)), ["Songs/", "Song.WAV", "solo.mid"]);
        assert_eq!(reads.get(), 3, "a folder that changed reads again");
    }

    #[test]
    fn a_folder_with_no_time_gives_no_candidates_and_is_not_kept() {
        let mut listing = PathListing::default();
        assert!(listing.candidates_with(&query("", None), None, |_, _| unreachable!()).is_empty());
        assert!(listing.last.is_none());
    }

    #[test]
    fn a_match_quotes_a_path_with_a_space_unless_the_command_takes_its_text_whole() {
        let folder = PathCandidate { text: "/my songs/".to_owned(), ends: true };
        let quoted = match_of("e ", true, folder.clone());
        assert_eq!((quoted.text.as_str(), quoted.label.as_str()), ("e \"/my songs/\"", "\"/my songs/\""));
        assert_eq!(quoted.desc.as_deref(), Some("directory"));
        let whole = match_of("e ", false, folder);
        assert_eq!(whole.text, "e /my songs/");
        let file = match_of("e ", true, PathCandidate { text: "/a.wav".to_owned(), ends: false });
        assert_eq!((file.text.as_str(), file.desc), ("e /a.wav", None));
    }

    #[test]
    fn a_folder_that_changed_on_the_disk_is_read_again_by_its_own_time() {
        let dir = tempfile::tempdir().unwrap();
        let folder = std::fs::File::open(dir.path()).unwrap();
        let set_time = |seconds: u64| folder.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)).unwrap();
        let path = dir.path().to_str().unwrap();
        let ask = |listing: &mut PathListing, stem: &str| {
            let query = PathQuery { dir: path.to_owned(), typed_dir: String::new(), stem: stem.to_owned(), extensions: None };
            listing.candidates(&query).into_iter().map(|c| c.text).collect::<Vec<_>>()
        };
        let mut listing = PathListing::default();
        std::fs::write(dir.path().join("take1.wav"), "").unwrap();
        set_time(1000);
        assert_eq!(ask(&mut listing, "t"), ["take1.wav"]);
        std::fs::write(dir.path().join("take2.wav"), "").unwrap();
        set_time(1000);
        assert_eq!(ask(&mut listing, "ta"), ["take1.wav"], "the same time keeps what was read");
        set_time(2000);
        assert_eq!(ask(&mut listing, "tak"), ["take1.wav", "take2.wav"], "a new time reads the folder again");
    }
}
