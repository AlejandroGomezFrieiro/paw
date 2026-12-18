//! The marks that a sound file carries.
//!
//! A render writes the marks of the song that fall in its time:
//!
//! - A WAV gets a `cue ` chunk with a cue point for each mark and each
//!   region, and a `LIST` chunk of `adtl` with a `labl` (the name) and a
//!   `note` (the note) for each point, and an `ltxt` (the length) for
//!   each region.
//! - A FLAC, MP3, Ogg Vorbis or Opus file gets a chapter for each mark of
//!   the kind `chapter`: Vorbis comments `CHAPTERxx` in a FLAC, and
//!   through ffmpeg ID3 `CHAP` frames in an MP3 and `CHAPTERxx` comments in
//!   Ogg and Opus.
//!
//! An import reads the cue points of a WAV back ([`read_cues`]).
//!
//! No crate of paw writes or reads these chunks: `hound` writes only the
//! sound, and `symphonia` does not read cue points. The chunks are a few
//! records of fixed size, appended after the sound as `tags.rs` appends
//! its `INFO` chunk.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use serde::Serialize;

use crate::model::Project;

/// The kind of mark that becomes a chapter.
const CHAPTER: &str = "chapter";

/// The most cue points that [`read_cues`] gives: an import makes a mark of
/// each, in one undo step.
pub(crate) const MAX_CUES: usize = 1000;

/// `x` rounded to a whole number, and held from 0 to `u32::MAX`.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the value is whole and in the range of u32 first")]
fn whole(x: f64) -> u32 {
    let x = x.round();
    if x.is_nan() || x <= 0.0 {
        0
    } else if x >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        x as u32
    }
}

/// A mark in a file, in seconds from the start of the file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FileMark {
    pub seconds: f64,
    /// The name of the mark, else its letter.
    pub name: Option<String>,
    pub note: Option<String>,
    pub chapter: bool,
}

/// A region in a file, in seconds from the start of the file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FileRegion {
    pub seconds: f64,
    pub length: f64,
    pub name: Option<String>,
}

/// A chapter: where it starts and ends, in seconds, and its title.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Chapter {
    pub start: f64,
    pub end: f64,
    pub title: String,
}

/// The marks and the regions of the song in the time of one file.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FileMarks {
    pub marks: Vec<FileMark>,
    pub regions: Vec<FileRegion>,
    /// The length of the file in seconds: a chapter ends at the next one or here.
    pub seconds: f64,
}

impl FileMarks {
    /// The marks and the regions of the song of `project` that a file of
    /// `seconds` seconds from beat `start` holds. A region that goes past
    /// the end of the file ends there.
    pub(crate) fn of(project: &Project, start: f64, seconds: f64) -> Self {
        let map = project.tempo_map();
        let at = |beat: f64| map.seconds_between(start, beat);
        let inside = |s: f64| (0.0..seconds).contains(&s);
        let mut marks: Vec<FileMark> = project
            .markings
            .marks
            .iter()
            .map(|m| FileMark {
                seconds: at(m.beat),
                name: m.name.clone().or_else(|| m.letter.map(String::from)),
                note: m.note.clone(),
                chapter: m.kind.as_deref() == Some(CHAPTER),
            })
            .filter(|m| inside(m.seconds))
            .collect();
        marks.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
        let mut regions: Vec<FileRegion> = project
            .markings
            .regions
            .iter()
            .map(|r| {
                let from = at(r.beat);
                FileRegion { seconds: from, length: (at(r.beat + r.length) - from).min(seconds - from), name: r.name.clone() }
            })
            .filter(|r| inside(r.seconds))
            .collect();
        regions.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
        Self { marks, regions, seconds }
    }

    /// The chapters: each mark of the kind `chapter`, to the next one or
    /// to the end of the file. A chapter with no name is "Chapter n".
    pub(crate) fn chapters(&self) -> Vec<Chapter> {
        let starts: Vec<&FileMark> = self.marks.iter().filter(|m| m.chapter).collect();
        starts
            .iter()
            .enumerate()
            .map(|(i, m)| Chapter {
                start: m.seconds,
                end: starts.get(i + 1).map_or(self.seconds, |next| next.seconds),
                title: m.name.clone().unwrap_or_else(|| format!("Chapter {}", i + 1)),
            })
            .collect()
    }

    /// The `cue ` chunk and the `LIST` chunk of `adtl` of a WAV at `rate`,
    /// or nothing when there is no mark and no region. The points of the
    /// marks come first, then the points of the regions, numbered from 1.
    /// The `adtl` has each `labl` first, then each `note`, then each
    /// `ltxt`: ffmpeg reads no `labl` after a `note` or an `ltxt`.
    ///
    /// # Errors
    ///
    /// A list of points too large for a WAV.
    pub(crate) fn wav_chunks(&self, rate: u32) -> Result<Vec<u8>> {
        let points = self.marks.len() + self.regions.len();
        if points == 0 {
            return Ok(Vec::new());
        }
        let sample = |seconds: f64| whole(seconds * f64::from(rate));
        let mut cue = u32::try_from(points).context("too many cue points for a WAV")?.to_le_bytes().to_vec();
        let (mut labels, mut notes, mut lengths) = (Vec::new(), Vec::new(), Vec::new());
        let text = |out: &mut Vec<u8>, kind: &[u8; 4], id: u32, text: &str| {
            let mut body = id.to_le_bytes().to_vec();
            body.extend(text.as_bytes());
            body.push(0);
            push_chunk(out, kind, &body)
        };
        let names = self.marks.iter().map(|m| (m.seconds, m.name.as_deref(), m.note.as_deref(), None));
        let spans = self.regions.iter().map(|r| (r.seconds, r.name.as_deref(), None, Some(r.length)));
        for (id, (seconds, name, note, length)) in (1u32..).zip(names.chain(spans)) {
            let offset = sample(seconds);
            cue.extend(id.to_le_bytes());
            cue.extend(offset.to_le_bytes());
            cue.extend(b"data");
            cue.extend([0; 8]);
            cue.extend(offset.to_le_bytes());
            if let Some(name) = name {
                text(&mut labels, b"labl", id, name)?;
            }
            if let Some(note) = note {
                text(&mut notes, b"note", id, note)?;
            }
            if let Some(length) = length {
                let mut body = id.to_le_bytes().to_vec();
                body.extend(sample(length).to_le_bytes());
                body.extend(b"rgn ");
                body.extend([0; 8]);
                push_chunk(&mut lengths, b"ltxt", &body)?;
            }
        }
        let mut out = Vec::new();
        push_chunk(&mut out, b"cue ", &cue)?;
        let adtl = [b"adtl".as_slice(), &labels, &notes, &lengths].concat();
        if adtl.len() > 4 {
            push_chunk(&mut out, b"LIST", &adtl)?;
        }
        Ok(out)
    }
}

/// The chapters as Vorbis comments: `CHAPTER001=00:01:02.500` and
/// `CHAPTER001NAME=Intro` for each, numbered from 1.
pub(crate) fn chapter_comments(chapters: &[Chapter]) -> Vec<(String, String)> {
    let mut out = Vec::with_capacity(chapters.len() * 2);
    for (n, chapter) in (1..).zip(chapters) {
        let millis = u64::from(whole(chapter.start * 1000.0));
        let time = format!("{:02}:{:02}:{:02}.{:03}", millis / 3_600_000, millis / 60_000 % 60, millis / 1000 % 60, millis % 1000);
        out.push((format!("CHAPTER{n:03}"), time));
        out.push((format!("CHAPTER{n:03}NAME"), chapter.title.clone()));
    }
    out
}

/// The chapters as sections of a metadata file of ffmpeg (`-f
/// ffmetadata`), in milliseconds. `escape` makes a text safe in the file.
pub(crate) fn ffmetadata_chapters(chapters: &[Chapter], escape: impl Fn(&str) -> String) -> String {
    let millis = |seconds: f64| whole(seconds * 1000.0);
    chapters
        .iter()
        .map(|c| format!("[CHAPTER]\nTIMEBASE=1/1000\nSTART={}\nEND={}\ntitle={}\n", millis(c.start), millis(c.end), escape(&c.title)))
        .collect()
}

/// Append a RIFF chunk: its id, its size and its body, with a pad byte
/// after a body of an odd size.
///
/// # Errors
///
/// A body of 4 GiB or more, which a RIFF chunk cannot hold.
pub(crate) fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], body: &[u8]) -> Result<()> {
    let size = u32::try_from(body.len()).map_err(|_| anyhow!("a chunk of {} bytes is too large for a WAV", body.len()))?;
    out.extend(id);
    out.extend(size.to_le_bytes());
    out.extend(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    Ok(())
}

/// A cue point of a sound file: its time in seconds from the start of the
/// file, and its label and note when the file has them.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct CuePoint {
    pub seconds: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The cue points of a sound file, at most [`MAX_CUES`] of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct Cues {
    /// The first points, in the order of their time.
    pub points: Vec<CuePoint>,
    /// How many points the file has after the first [`MAX_CUES`].
    pub left_out: usize,
    /// The most points that paw reads of a file.
    pub limit: usize,
}

/// A text of a cue point in a `LIST` of `adtl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Text {
    Label,
    Note,
}

/// The cue points of the WAV file `path`, in the order of their time: the
/// first [`MAX_CUES`] of them. A file that is not a WAV has none. A chunk
/// whose size goes past the end of the file is not read.
///
/// # Errors
///
/// A file that cannot be read.
pub(crate) fn read_cues(path: &Path) -> Result<Cues> {
    let file = File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let length = file.metadata()?.len();
    let mut reader = BufReader::new(file);
    let mut head = [0u8; 12];
    let none = Cues { limit: MAX_CUES, ..Cues::default() };
    if reader.read_exact(&mut head).is_err() || &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return Ok(none);
    }
    let mut rate = None;
    let mut points: Vec<(u32, u32)> = Vec::new();
    let mut texts: HashMap<(u32, Text), String> = HashMap::new();
    let mut at = 12u64;
    while at + 8 <= length {
        let mut chunk = [0u8; 8];
        reader.seek(SeekFrom::Start(at))?;
        reader.read_exact(&mut chunk)?;
        let size = u64::from(le32(&chunk[4..]));
        let id = &chunk[..4];
        let wanted = matches!(id, b"fmt " | b"cue " | b"LIST");
        if wanted && size <= length - at - 8 {
            let mut body = vec![0u8; usize::try_from(size)?];
            reader.read_exact(&mut body)?;
            match id {
                b"fmt " if body.len() >= 8 => rate = Some(le32(&body[4..])),
                b"cue " => points = cue_points(&body),
                _ if body.starts_with(b"adtl") => adtl_texts(&body[4..], &mut texts),
                _ => {}
            }
        }
        at += 8 + size + size % 2;
    }
    let Some(rate) = rate.filter(|r| *r > 0) else {
        return Ok(none);
    };
    let mut points: Vec<CuePoint> = points
        .into_iter()
        .map(|(id, offset)| CuePoint {
            seconds: f64::from(offset) / f64::from(rate),
            name: texts.get(&(id, Text::Label)).cloned(),
            note: texts.get(&(id, Text::Note)).cloned(),
        })
        .collect();
    points.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    let left_out = points.len().saturating_sub(MAX_CUES);
    points.truncate(MAX_CUES);
    Ok(Cues { points, left_out, limit: MAX_CUES })
}

fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// The id and the sample offset of each point of a `cue ` chunk.
fn cue_points(body: &[u8]) -> Vec<(u32, u32)> {
    body.get(4..).unwrap_or_default().as_chunks::<24>().0.iter().map(|p| (le32(p), le32(&p[20..]))).collect()
}

/// Add the `labl` and `note` texts of the body of a `LIST` of `adtl` to
/// `texts`, by the id of their point. The first text of a point counts.
fn adtl_texts(mut body: &[u8], texts: &mut HashMap<(u32, Text), String>) {
    while body.len() >= 8 {
        let size = usize::try_from(le32(&body[4..])).unwrap_or(usize::MAX);
        let Some(data) = size.checked_add(8).and_then(|end| body.get(8..end)) else { break };
        let kind = match &body[..4] {
            b"labl" => Some(Text::Label),
            b"note" => Some(Text::Note),
            _ => None,
        };
        if let Some(kind) = kind.filter(|_| data.len() >= 4) {
            let text = String::from_utf8_lossy(&data[4..]).split('\0').next().unwrap_or_default().to_owned();
            if !text.is_empty() {
                texts.entry((le32(data), kind)).or_insert(text);
            }
        }
        body = body.get(8 + size + size % 2..).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Mark, Region};

    fn project() -> Project {
        let mut p = Project::default();
        p.markings.marks = vec![
            Mark { name: Some("Intro".into()), kind: Some("chapter".into()), ..Mark::new(1, 0.0) },
            Mark { note: Some("door slam".into()), letter: Some("a".to_owned().try_into().unwrap()), ..Mark::new(2, 4.0) },
            Mark { kind: Some("chapter".into()), ..Mark::new(3, 8.0) },
            Mark { name: Some("Late".into()), ..Mark::new(4, 40.0) },
        ];
        p.markings.regions = vec![Region { id: 5, beat: 2.0, length: 100.0, name: Some("Verse".into()), color: None, key: None }];
        p
    }

    #[test]
    fn a_file_holds_the_marks_and_regions_in_its_time_from_its_start() {
        let marks = FileMarks::of(&project(), 2.0, 10.0);
        let times: Vec<f64> = marks.marks.iter().map(|m| m.seconds).collect();
        assert_eq!(times, [1.0, 3.0], "120 bpm: beats 4 and 8 from beat 2; beat 0 is before and beat 40 after");
        assert_eq!(marks.marks[0].name.as_deref(), Some("a"), "a mark with no name has its letter");
        assert_eq!(marks.regions, [FileRegion { seconds: 0.0, length: 10.0, name: Some("Verse".into()) }], "a region ends at the end of the file");
        assert_eq!(
            marks.chapters(),
            [Chapter { start: 3.0, end: 10.0, title: "Chapter 1".into() }],
            "a chapter with no name has a number, and the last ends with the file"
        );
    }

    #[test]
    fn chapters_are_vorbis_comments_and_sections_of_the_metadata_of_ffmpeg() {
        let chapters = [
            Chapter { start: 0.0, end: 62.5, title: "Intro".into() },
            Chapter { start: 62.5, end: 3725.25, title: "Part = 2".into() },
        ];
        let comments = chapter_comments(&chapters);
        assert_eq!(comments[2], ("CHAPTER002".to_owned(), "00:01:02.500".to_owned()));
        assert_eq!(comments[3], ("CHAPTER002NAME".to_owned(), "Part = 2".to_owned()));
        let text = crate::session::tags::ffmetadata(&crate::session::tags::Tags::default(), None, &[], &chapters);
        assert!(text.ends_with("[CHAPTER]\nTIMEBASE=1/1000\nSTART=62500\nEND=3725250\ntitle=Part \\= 2\n"), "{text}");
    }

    /// A WAV of `frames` frames of silence at 8000 Hz, then `after`.
    fn wav(frames: usize, after: &[u8]) -> Vec<u8> {
        let mut body = b"WAVE".to_vec();
        let fmt = [1u16.to_le_bytes(), 1u16.to_le_bytes()].concat();
        let fmt = [fmt, 8000u32.to_le_bytes().to_vec(), 16000u32.to_le_bytes().to_vec(), 2u16.to_le_bytes().to_vec(), 16u16.to_le_bytes().to_vec()].concat();
        push_chunk(&mut body, b"fmt ", &fmt).unwrap();
        push_chunk(&mut body, b"data", &vec![0; frames * 2]).unwrap();
        body.extend(after);
        let mut out = b"RIFF".to_vec();
        out.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
        out.extend(body);
        out
    }

    /// A `cue ` chunk with a point of each id at its sample offset.
    fn cue_chunk(points: &[(u32, u32)]) -> Vec<u8> {
        let mut body = u32::try_from(points.len()).unwrap().to_le_bytes().to_vec();
        for (id, offset) in points {
            body.extend([id.to_le_bytes(), offset.to_le_bytes(), *b"data", [0; 4], [0; 4], offset.to_le_bytes()].concat());
        }
        let mut out = Vec::new();
        push_chunk(&mut out, b"cue ", &body).unwrap();
        out
    }

    fn read(bytes: &[u8]) -> Cues {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cues.wav");
        std::fs::write(&path, bytes).unwrap();
        read_cues(&path).unwrap()
    }

    /// A cue point as its time, its label and its note.
    type Point<'a> = (f64, Option<&'a str>, Option<&'a str>);

    fn summary(cues: &Cues) -> Vec<Point<'_>> {
        cues.points.iter().map(|c| (c.seconds, c.name.as_deref(), c.note.as_deref())).collect()
    }

    #[test]
    fn the_cue_points_of_a_wav_are_read_back_with_their_labels_and_notes() {
        let marks = FileMarks::of(&project(), 0.0, 20.0);
        let cues = read(&wav(8000 * 20, &marks.wav_chunks(8000).unwrap()));
        assert_eq!(
            summary(&cues),
            [(0.0, Some("Intro"), None), (1.0, Some("Verse"), None), (2.0, Some("a"), Some("door slam")), (4.0, None, None)],
            "each mark and the region, by time"
        );
        assert!(read(b"RIFF but not a WAV").points.is_empty(), "a file that is no WAV has no cue points");
    }

    #[test]
    fn a_wav_with_bad_chunks_gives_the_cue_points_that_it_can_read() {
        let mut odd = Vec::new();
        push_chunk(&mut odd, b"junk", b"abc").unwrap();
        let mut adtl = b"adtl".to_vec();
        push_chunk(&mut adtl, b"labl", &[1u32.to_le_bytes().as_slice(), b"Hit\0rest\0"].concat()).unwrap();
        let mut label = Vec::new();
        push_chunk(&mut label, b"LIST", &adtl).unwrap();
        let mut past_end = b"LIST".to_vec();
        past_end.extend(u32::MAX.to_le_bytes());
        past_end.extend(b"adtl");
        let cases: [(&str, Vec<u8>, Vec<Point>); 3] = [
            ("an odd chunk and its pad byte before the cue chunk", [odd, cue_chunk(&[(1, 4000)])].concat(), vec![(0.5, None, None)]),
            ("a label ends at its first zero byte", [cue_chunk(&[(1, 4000)]), label].concat(), vec![(0.5, Some("Hit"), None)]),
            ("a chunk whose size goes past the end of the file is not read", [cue_chunk(&[(1, 4000)]), past_end].concat(), vec![(0.5, None, None)]),
        ];
        for (what, after, want) in cases {
            assert_eq!(summary(&read(&wav(16000, &after))), want, "{what}");
        }
    }

    #[test]
    fn a_wav_gives_at_most_the_limit_of_cue_points_and_counts_the_rest() {
        let points: Vec<(u32, u32)> = (0..u32::try_from(MAX_CUES).unwrap() + 5).rev().map(|i| (i + 1, i)).collect();
        let cues = read(&wav(16, &cue_chunk(&points)));
        assert_eq!((cues.points.len(), cues.left_out, cues.limit), (1000, 5, 1000));
        assert_eq!(cues.points.last().map(|c| c.seconds), Some(999.0 / 8000.0), "the first points in time");
    }
}
