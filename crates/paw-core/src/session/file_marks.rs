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
#![expect(clippy::cast_possible_truncation, reason = "a WAV keeps sizes and sample offsets in 32 bits")]
#![expect(clippy::cast_sign_loss, reason = "the times are from 0 up")]

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;

use crate::model::Project;

/// The kind of mark that becomes a chapter.
const CHAPTER: &str = "chapter";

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
    pub(crate) fn wav_chunks(&self, rate: u32) -> Vec<u8> {
        let points = self.marks.len() + self.regions.len();
        if points == 0 {
            return Vec::new();
        }
        let sample = |seconds: f64| (seconds * f64::from(rate)).round() as u32;
        let mut cue = (points as u32).to_le_bytes().to_vec();
        let (mut labels, mut notes, mut lengths) = (Vec::new(), Vec::new(), Vec::new());
        let text = |out: &mut Vec<u8>, kind: &[u8; 4], id: u32, text: &str| {
            let mut body = id.to_le_bytes().to_vec();
            body.extend(text.as_bytes());
            body.push(0);
            push_chunk(out, kind, &body);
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
                text(&mut labels, b"labl", id, name);
            }
            if let Some(note) = note {
                text(&mut notes, b"note", id, note);
            }
            if let Some(length) = length {
                let mut body = id.to_le_bytes().to_vec();
                body.extend(sample(length).to_le_bytes());
                body.extend(b"rgn ");
                body.extend([0; 8]);
                push_chunk(&mut lengths, b"ltxt", &body);
            }
        }
        let mut out = Vec::new();
        push_chunk(&mut out, b"cue ", &cue);
        let adtl = [b"adtl".as_slice(), &labels, &notes, &lengths].concat();
        if adtl.len() > 4 {
            push_chunk(&mut out, b"LIST", &adtl);
        }
        out
    }
}

/// The chapters as Vorbis comments: `CHAPTER001=00:01:02.500` and
/// `CHAPTER001NAME=Intro` for each, numbered from 1.
pub(crate) fn chapter_comments(chapters: &[Chapter]) -> Vec<(String, String)> {
    let mut out = Vec::with_capacity(chapters.len() * 2);
    for (n, chapter) in (1..).zip(chapters) {
        let millis = (chapter.start * 1000.0).round() as u64;
        let time = format!("{:02}:{:02}:{:02}.{:03}", millis / 3_600_000, millis / 60_000 % 60, millis / 1000 % 60, millis % 1000);
        out.push((format!("CHAPTER{n:03}"), time));
        out.push((format!("CHAPTER{n:03}NAME"), chapter.title.clone()));
    }
    out
}

/// The chapters as sections of a metadata file of ffmpeg (`-f
/// ffmetadata`), in milliseconds. `escape` makes a text safe in the file.
pub(crate) fn ffmetadata_chapters(chapters: &[Chapter], escape: impl Fn(&str) -> String) -> String {
    let millis = |seconds: f64| (seconds * 1000.0).round() as u64;
    chapters
        .iter()
        .map(|c| format!("[CHAPTER]\nTIMEBASE=1/1000\nSTART={}\nEND={}\ntitle={}\n", millis(c.start), millis(c.end), escape(&c.title)))
        .collect()
}

/// Append a RIFF chunk: its id, its size and its body, with a pad byte
/// after a body of an odd size.
fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], body: &[u8]) {
    out.extend(id);
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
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

/// The cue points of the WAV file `path`, in the order of their time.
/// A file that is not a WAV has none.
pub(crate) fn read_cues(path: &Path) -> Result<Vec<CuePoint>> {
    let file = File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let length = file.metadata()?.len();
    let mut reader = BufReader::new(file);
    let mut head = [0u8; 12];
    if reader.read_exact(&mut head).is_err() || &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return Ok(Vec::new());
    }
    let mut rate = None;
    let mut points: Vec<(u32, u32)> = Vec::new();
    let mut labels: Vec<(u32, &'static str, String)> = Vec::new();
    let mut at = 12u64;
    while at + 8 <= length {
        let mut chunk = [0u8; 8];
        reader.seek(SeekFrom::Start(at))?;
        reader.read_exact(&mut chunk)?;
        let size = u64::from(le32(&chunk[4..]));
        let id = &chunk[..4];
        let wanted = matches!(id, b"fmt " | b"cue " | b"LIST");
        if wanted && size <= length - at - 8 {
            let mut body = vec![0u8; size as usize];
            reader.read_exact(&mut body)?;
            match id {
                b"fmt " if body.len() >= 8 => rate = Some(le32(&body[4..])),
                b"cue " => points = cue_points(&body),
                _ if body.starts_with(b"adtl") => labels.extend(adtl_texts(&body[4..])),
                _ => {}
            }
        }
        at += 8 + size + size % 2;
    }
    let Some(rate) = rate.filter(|r| *r > 0) else {
        return Ok(Vec::new());
    };
    let text = |id: u32, kind: &str| labels.iter().find(|(i, k, _)| *i == id && *k == kind).map(|(.., t)| t.clone());
    let mut out: Vec<CuePoint> = points
        .into_iter()
        .map(|(id, offset)| CuePoint { seconds: f64::from(offset) / f64::from(rate), name: text(id, "labl"), note: text(id, "note") })
        .collect();
    out.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    Ok(out)
}

fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// The id and the sample offset of each point of a `cue ` chunk.
fn cue_points(body: &[u8]) -> Vec<(u32, u32)> {
    body.get(4..).unwrap_or_default().chunks_exact(24).map(|p| (le32(p), le32(&p[20..]))).collect()
}

/// The `labl` and `note` texts of the body of a `LIST` of `adtl`, by the
/// id of their point.
fn adtl_texts(mut body: &[u8]) -> Vec<(u32, &'static str, String)> {
    let mut out = Vec::new();
    while body.len() >= 8 {
        let size = le32(&body[4..]) as usize;
        let Some(data) = body.get(8..8 + size) else { break };
        let kind = match &body[..4] {
            b"labl" => Some("labl"),
            b"note" => Some("note"),
            _ => None,
        };
        if let Some(kind) = kind.filter(|_| data.len() >= 4) {
            let text = String::from_utf8_lossy(&data[4..]).trim_end_matches('\0').to_owned();
            if !text.is_empty() {
                out.push((le32(data), kind, text));
            }
        }
        body = body.get(8 + size + size % 2..).unwrap_or_default();
    }
    out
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

    #[test]
    fn the_cue_points_of_a_wav_are_read_back_with_their_labels_and_notes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cues.wav");
        let mut w = paw_engine::wav::Writer::with_channels(&path, 8000, paw_engine::wav::WavFormat::Int16, 1).unwrap();
        for _ in 0..8000 * 20 {
            w.write(0.0).unwrap();
        }
        w.finish().unwrap();
        let marks = FileMarks::of(&project(), 0.0, 20.0);
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.extend(marks.wav_chunks(8000));
        let riff = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&riff.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        let cues = read_cues(&path).unwrap();
        let read: Vec<(f64, Option<&str>, Option<&str>)> = cues.iter().map(|c| (c.seconds, c.name.as_deref(), c.note.as_deref())).collect();
        assert_eq!(
            read,
            [(0.0, Some("Intro"), None), (1.0, Some("Verse"), None), (2.0, Some("a"), Some("door slam")), (4.0, None, None)],
            "each mark and the region, by time"
        );
        let text = dir.path().join("notes.txt");
        std::fs::write(&text, "RIFF but not a WAV").unwrap();
        assert!(read_cues(&text).unwrap().is_empty(), "a file that is no WAV has no cue points");
    }
}
