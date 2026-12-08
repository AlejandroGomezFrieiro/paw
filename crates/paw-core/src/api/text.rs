//! `paw.api`: the hash of files and texts, and a search of the lines of
//! texts and files. Help compares the hash of each page with the index of
//! the pages that paw ships (paw/help.tl), and `:helpgrep` searches the
//! source of the pages here.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::typed::Data;
use crate::media::hash;

/// A text that `text_find` searches: the file at `path`, else `text`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TextPlace {
    pub path: Option<String>,
    pub text: Option<String>,
}

/// What `text_find` looks for, and how it compares.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TextQuery {
    /// The words to find, as they are written.
    pub words: String,
    /// Upper and lower case ASCII letters are the same.
    pub fold: bool,
    /// The characters of a line that the search steps over, as if they
    /// were not there: `` "`*" `` for the marks of Markdown.
    pub skip: String,
}

/// A line that holds the words.
#[derive(Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub(crate) struct TextFound {
    /// The place, from 1, in the order that the caller gave them.
    pub place: usize,
    /// The line, from 1.
    pub line: usize,
    /// The byte of the line where the words start, from 0.
    pub col: usize,
    /// The text of the line.
    pub text: String,
}

/// The words of a [`TextQuery`], made ready to compare with each line.
struct Finder {
    words: String,
    fold: bool,
    skip: Vec<char>,
}

impl Finder {
    fn new(query: &TextQuery) -> Self {
        let words = if query.fold { query.words.to_ascii_lowercase() } else { query.words.clone() };
        Self { words, fold: query.fold, skip: query.skip.chars().collect() }
    }

    /// The byte of `line` where the words start, or `None`.
    fn find(&self, line: &str) -> Option<usize> {
        if self.words.is_empty() {
            return None;
        }
        if !self.fold && self.skip.is_empty() {
            return line.find(&self.words);
        }
        let mut seen = String::with_capacity(line.len());
        let mut starts = Vec::with_capacity(line.len());
        for (at, c) in line.char_indices() {
            if self.skip.contains(&c) {
                continue;
            }
            let c = if self.fold { c.to_ascii_lowercase() } else { c };
            starts.extend(std::iter::repeat_n(at, c.len_utf8()));
            seen.push(c);
        }
        seen.find(&self.words).map(|i| starts[i])
    }
}

/// Each line of `text` that holds the words, as `(line, col, text)`.
fn lines_found<'t>(finder: &'t Finder, text: &'t str) -> impl Iterator<Item = (usize, usize, &'t str)> + 't {
    text.lines()
        .enumerate()
        .filter_map(|(i, line)| finder.find(line).map(|col| (i + 1, col, line)))
}

/// Each line of the places that holds the words, in the order of the
/// places and then of the lines. A file that cannot be read has none.
fn text_find(places: &[TextPlace], query: &TextQuery) -> Vec<TextFound> {
    let finder = Finder::new(query);
    let mut out = Vec::new();
    for (i, place) in places.iter().enumerate() {
        let read = place.path.as_deref().and_then(|path| std::fs::read_to_string(path).ok());
        let Some(text) = read.as_deref().or(place.text.as_deref()) else { continue };
        out.extend(lines_found(&finder, text).map(|(line, col, text)| TextFound {
            place: i + 1,
            line,
            col,
            text: text.to_owned(),
        }));
    }
    out
}

functions! {
    /// The BLAKE3 hash of the bytes of each file of `paths`, in hex, by
    /// its path. A file that cannot be read has none.
    fn files_hash(_, _sh, paths: Vec<String>) -> HashMap<String, String> {
        Ok(paths
            .into_iter()
            .filter_map(|path| {
                let found = hash::file(Path::new(&path)).ok()?;
                Some((path, found.to_hex().to_string()))
            })
            .collect())
    }
    /// The BLAKE3 hash of the bytes of `text`, in hex, as `files_hash`
    /// gives it for a file of the same bytes.
    fn text_hash(_, _sh, text: String) -> String { Ok(hash::bytes(text.as_bytes()).to_hex().to_string()) }
    /// Each line of `places` that holds `query.words`: the files and the
    /// texts in the order given, and the lines of each in their order. A
    /// file that cannot be read has no line.
    fn text_find(_, _sh, places: Data<Vec<TextPlace>>, query: Data<TextQuery>) -> Vec<TextFound> {
        Ok(text_find(&places.0, &query.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(words: &str, fold: bool, skip: &str) -> TextQuery {
        TextQuery { words: words.into(), fold, skip: skip.into() }
    }

    fn text(text: &str) -> TextPlace {
        TextPlace { path: None, text: Some(text.into()) }
    }

    #[test]
    fn a_search_gives_the_line_and_the_byte_where_the_words_start() {
        let rows = [
            ("plain", "a b\nsee the key\n", query("the key", false, ""), Some((2, 4))),
            ("case counts", "The Key\n", query("the key", false, ""), None),
            ("case folded", "x The Key\n", query("the key", true, ""), Some((1, 2))),
            ("marks stepped over", "use `gU` makes\n", query("gU makes", false, "`*"), Some((1, 5))),
            ("bold stepped over", "a **b** c\n", query("b c", false, "`*"), Some((1, 4))),
            ("after a wide letter", "é `x` y\n", query("x y", false, "`"), Some((1, 4))),
            ("a line end of Windows", "one\r\ntwo\r\n", query("two", false, ""), Some((2, 0))),
            ("no words", "abc\n", query("", false, ""), None),
        ];
        for (name, body, query, want) in rows {
            let found = text_find(&[text(body)], &query);
            let got = found.first().map(|f| (f.line, f.col));
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn a_search_gives_each_line_of_each_place_in_order_and_skips_a_file_it_cannot_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("page.md");
        std::fs::write(&file, "x\nfind me\n").unwrap();
        let places = [
            text("find\nfind it"),
            TextPlace { path: Some(dir.path().join("gone.md").display().to_string()), text: None },
            TextPlace { path: Some(file.display().to_string()), text: None },
        ];
        let found: Vec<(usize, usize, String)> =
            text_find(&places, &query("find", false, "")).into_iter().map(|f| (f.place, f.line, f.text)).collect();
        assert_eq!(
            found,
            [(1, 1, "find".into()), (1, 2, "find it".into()), (3, 2, "find me".into())]
        );
    }
}
