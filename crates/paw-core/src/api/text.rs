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

/// What `text_find` looks for, and how it reads the text.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TextQuery {
    /// The words to find. A run of spaces in them matches any run of
    /// spaces in the text.
    pub words: String,
    /// Upper and lower case ASCII letters are the same.
    pub fold: bool,
    /// How the text is read: as it is written, line by line (`lines`, the
    /// default), with each line going on into the next (`joined`), or as
    /// its page shows the Markdown (`markdown`).
    pub read: TextReading,
    /// Give each place where the words are, not only the first of a line.
    pub each: bool,
}

/// How `text_find` reads a text.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum TextReading {
    /// As it is written: no words match across the end of a line.
    #[default]
    Lines,
    /// Each line goes on into the next, as the rows of one paragraph do.
    Joined,
    /// As its page shows the Markdown: the marks of code, bold and italic,
    /// the targets of links, the backslash of an escape, HTML comments and
    /// the fences of code blocks are not there, and the lines of one
    /// paragraph go on into each other.
    Markdown,
}

/// A line that holds the words.
#[derive(Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub(crate) struct TextFound {
    /// The place, from 1, in the order that the caller gave them.
    pub place: usize,
    /// The line, from 1, where the words start.
    pub line: usize,
    /// The byte of the line where the words start, from 0.
    pub col: usize,
    /// The text of the line.
    pub text: String,
}

/// The text that a search compares with the words, and for each of its
/// bytes the line (from 0) and the byte of the line that it comes from.
#[derive(Default)]
struct View {
    text: String,
    from: Vec<(usize, usize)>,
}

impl View {
    /// Add the character `c` that the byte `col` of the line `line` gives.
    /// A run of spaces becomes one space.
    fn push(&mut self, c: char, line: usize, col: usize, fold: bool) {
        let c = if c.is_whitespace() { ' ' } else if fold { c.to_ascii_lowercase() } else { c };
        if c == ' ' && (self.text.is_empty() || self.text.ends_with(' ')) {
            return;
        }
        self.from.extend(std::iter::repeat_n((line, col), c.len_utf8()));
        self.text.push(c);
    }

    /// The end of a line: a space when the next line goes on from it, else
    /// a break that no words match across.
    fn end_line(&mut self, line: usize, col: usize, goes_on: bool) {
        if goes_on {
            self.push(' ', line, col, false);
        } else {
            while self.text.ends_with(' ') {
                self.text.pop();
                self.from.pop();
            }
            self.from.push((line, col));
            self.text.push('\n');
        }
    }
}

/// True when the line starts a block of its own in Markdown, so that the
/// line before it does not go on into it.
fn starts_block(line: &str) -> bool {
    let line = line.trim_start();
    let numbered = line.find(|c: char| !c.is_ascii_digit()).is_some_and(|i| {
        i > 0 && matches!(line[i..].chars().next(), Some('.' | ')'))
    });
    line.is_empty()
        || numbered
        || ["#", "|", "```", "~~~", "- ", "* ", "+ ", "> "].iter().any(|mark| line.starts_with(mark))
}

/// Where the target of a link that opens at the byte `open` (`[`) is:
/// the byte of its `]` and the byte after its `)` or second `]`.
fn link_target(line: &str, open: usize) -> Option<(usize, usize)> {
    let close = open + line[open..].find(']')?;
    let rest = &line[close + 1..];
    let end = match rest.chars().next()? {
        '(' => rest.find(')')?,
        '[' => rest.find(']')?,
        _ => return None,
    };
    Some((close, close + 2 + end))
}

/// The view of Markdown as its page shows it (see [`TextReading::Markdown`]).
fn markdown_view(text: &str, fold: bool) -> View {
    let mut view = View::default();
    let lines: Vec<&str> = text.lines().collect();
    let (mut fence, mut comment) = (false, false);
    for (n, line) in lines.iter().enumerate() {
        let is_fence = !comment && ["```", "~~~"].iter().any(|mark| line.trim_start().starts_with(mark));
        if is_fence {
            fence = !fence;
        } else if fence {
            for (col, c) in line.char_indices() {
                view.push(c, n, col, fold);
            }
        } else {
            markdown_line(line, n, fold, &mut comment, &mut view);
        }
        let next = lines.get(n + 1).copied().unwrap_or("");
        let heading = line.trim_start().starts_with('#') || line.trim_start().starts_with('|');
        let goes_on = !fence && !is_fence && !heading && !line.trim().is_empty() && !starts_block(next);
        view.end_line(n, line.len(), goes_on);
    }
    view
}

/// Add one line of Markdown outside a block of code to `view`.
fn markdown_line(line: &str, n: usize, fold: bool, comment: &mut bool, view: &mut View) {
    let alnum = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut targets: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        if *comment {
            let Some(end) = rest.find("-->") else { return };
            *comment = false;
            i += end + 3;
            continue;
        }
        if let Some(&(close, end)) = targets.last()
            && i == close
        {
            targets.pop();
            i = end;
            continue;
        }
        let c = rest.chars().next().unwrap_or_default();
        match c {
            '<' if rest.starts_with("<!--") => {
                *comment = true;
                i += 4;
            }
            '`' => {
                let ticks = rest.len() - rest.trim_start_matches('`').len();
                let fence = &rest[..ticks];
                let body = &rest[ticks..];
                match body.find(fence) {
                    Some(end) => {
                        for (col, c) in body[..end].char_indices() {
                            view.push(c, n, i + ticks + col, fold);
                        }
                        i += ticks + end + ticks;
                    }
                    None => i += ticks,
                }
            }
            '\\' if rest[1..].starts_with(|c: char| c.is_ascii_punctuation()) => {
                view.push(rest[1..].chars().next().unwrap_or_default(), n, i + 1, fold);
                i += 2;
            }
            '*' => i += 1,
            '_' if !(alnum(line[..i].chars().next_back()) && alnum(rest[1..].chars().next())) => i += 1,
            '!' if rest[1..].starts_with('[') => i += 1,
            '[' => {
                if let Some(target) = link_target(line, i) {
                    targets.push(target);
                } else {
                    view.push(c, n, i, fold);
                }
                i += 1;
            }
            _ => {
                view.push(c, n, i, fold);
                i += c.len_utf8();
            }
        }
    }
}

/// The view of a text as it is written: each line ends with a break, or
/// goes on into the next with `join` ([`TextReading::Joined`]).
fn plain_view(text: &str, fold: bool, join: bool) -> View {
    let mut view = View::default();
    for (n, line) in text.lines().enumerate() {
        for (col, c) in line.char_indices() {
            view.push(c, n, col, fold);
        }
        view.end_line(n, line.len(), join);
    }
    view
}

/// The words of a [`TextQuery`], ready to compare with a [`View`].
struct Finder<'q> {
    words: String,
    query: &'q TextQuery,
}

impl<'q> Finder<'q> {
    fn new(query: &'q TextQuery) -> Self {
        let words = query.words.split_whitespace().collect::<Vec<_>>().join(" ");
        let words = if query.fold { words.to_ascii_lowercase() } else { words };
        Self { words, query }
    }

    /// Each place of `text` that holds the words, as `(line, col)` from 1
    /// and 0: the first of each line, or each one with `each`.
    fn find(&self, text: &str) -> Vec<(usize, usize)> {
        if self.words.is_empty() {
            return Vec::new();
        }
        let fold = self.query.fold;
        let view = match self.query.read {
            TextReading::Markdown => markdown_view(text, fold),
            TextReading::Joined => plain_view(text, fold, true),
            TextReading::Lines => plain_view(text, fold, false),
        };
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (at, _) in view.text.match_indices(&self.words) {
            let (line, col) = view.from[at];
            if self.query.each || out.last().is_none_or(|&(last, _)| last != line + 1) {
                out.push((line + 1, col));
            }
        }
        out
    }
}

/// Each line of the places that holds the words, in the order of the
/// places and then of the lines. A file that cannot be read has none.
fn text_find(places: &[TextPlace], query: &TextQuery) -> Vec<TextFound> {
    let finder = Finder::new(query);
    let mut out = Vec::new();
    for (i, place) in places.iter().enumerate() {
        let read = place.path.as_deref().and_then(|path| std::fs::read_to_string(path).ok());
        let Some(text) = read.as_deref().or(place.text.as_deref()) else { continue };
        let lines: Vec<&str> = text.lines().collect();
        out.extend(finder.find(text).into_iter().map(|(line, col)| TextFound {
            place: i + 1,
            line,
            col,
            text: lines.get(line - 1).copied().unwrap_or_default().to_owned(),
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

    fn query(words: &str) -> TextQuery {
        TextQuery { words: words.into(), ..TextQuery::default() }
    }

    fn markdown(words: &str) -> TextQuery {
        TextQuery { read: TextReading::Markdown, ..query(words) }
    }

    fn text(text: &str) -> TextPlace {
        TextPlace { path: None, text: Some(text.into()) }
    }

    #[test]
    fn a_search_gives_the_line_and_the_byte_where_the_words_start() {
        type Row = (&'static str, &'static str, TextQuery, &'static [(usize, usize)]);
        let rows: [Row; 20] = [
            ("plain", "a b\nsee the key\n", query("the key"), &[(2, 4)]),
            ("case counts", "The Key\n", query("the key"), &[]),
            ("case folded", "x The Key\n", TextQuery { fold: true, ..query("the key") }, &[(1, 2)]),
            ("spaces", "the   key\n", query("the key"), &[(1, 0)]),
            ("after a wide letter", "é x y\n", query("x y"), &[(1, 3)]),
            ("a line end of Windows", "one\r\ntwo\r\n", query("two"), &[(2, 0)]),
            ("no words", "abc\n", query(""), &[]),
            ("the first of a line", "a a\na\n", query("a"), &[(1, 0), (2, 0)]),
            ("each", "a a\na\n", TextQuery { each: true, ..query("a") }, &[(1, 0), (1, 2), (2, 0)]),
            ("joined lines", "the\n  key\n", TextQuery { read: TextReading::Joined, ..query("the key") }, &[(1, 0)]),
            ("marks of code", "use `gU` makes\n", markdown("gU makes"), &[(1, 5)]),
            ("bold", "a **b** c\n", markdown("b c"), &[(1, 4)]),
            ("italic", "an _odd_ word, a_b\n", markdown("odd word, a_b"), &[(1, 4)]),
            ("link text", "see [the page](a.md) now\n", markdown("the page now"), &[(1, 5)]),
            ("link target", "see [x](zebra.md)\n", markdown("zebra"), &[]),
            ("escape", "a \\_b\\_ c\n", markdown("_b_ c"), &[(1, 3)]),
            ("comment of many lines", "a\n<!-- x\nzebra\n--> b\n", markdown("zebra"), &[]),
            ("a paragraph goes on", "the zebra\nfish swims\n", markdown("zebra fish"), &[(1, 4)]),
            ("a heading does not", "# zebra\nfish\n", markdown("zebra fish"), &[]),
            ("the fence of code", "```zebra\nzebra\n```\n", markdown("zebra"), &[(2, 0)]),
        ];
        for (name, body, query, want) in rows {
            let got: Vec<(usize, usize)> = text_find(&[text(body)], &query).iter().map(|f| (f.line, f.col)).collect();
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
            text_find(&places, &query("find")).into_iter().map(|f| (f.place, f.line, f.text)).collect();
        assert_eq!(
            found,
            [(1, 1, "find".into()), (1, 2, "find it".into()), (3, 2, "find me".into())]
        );
    }
}
