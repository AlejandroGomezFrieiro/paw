//! Lossy formats (MP3, Ogg Vorbis, Opus), made by `ffmpeg` when it is
//! installed. No encoder for them is linked into the program: a render of
//! one of these writes a WAV first, and this module has ffmpeg turn it into
//! the file asked for. The render's own thread starts it and takes its
//! reports; ffmpeg itself runs as a task on the kernel's I/O runtime, so the
//! main loop never waits for it (`runner`). A build without the feature
//! `native` runs no helper program, and so writes none of these formats.

use std::path::Path;

use anyhow::{Context, Result, bail};

use super::files_watch::OwnFile;
use super::file_marks::{Chapter, chapter_comments};
use super::tags::{self, Cover, Tags};

#[cfg(feature = "native")]
#[path = "encode/ffmpeg.rs"]
mod runner;
#[cfg(not(feature = "native"))]
#[path = "encode/none.rs"]
mod runner;

/// A lossy format ffmpeg can make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lossy {
    Mp3,
    Vorbis,
    Opus,
}

/// How good a lossy file should be, in words that mean the same in every format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quality {
    Low,
    Medium,
    High,
    Best,
}

impl Quality {
    pub(super) fn parse(word: &str) -> Result<Self> {
        Ok(match word.to_ascii_lowercase().as_str() {
            "low" => Quality::Low,
            "medium" => Quality::Medium,
            "high" => Quality::High,
            "best" => Quality::Best,
            _ => bail!("quality is low, medium, high or best, not `{word}`"),
        })
    }
}

impl Lossy {
    fn encoder(self) -> &'static str {
        match self {
            Lossy::Mp3 => "libmp3lame",
            Lossy::Vorbis => "libvorbis",
            Lossy::Opus => "libopus",
        }
    }

    fn muxer(self) -> &'static str {
        match self {
            Lossy::Mp3 => "mp3",
            Lossy::Vorbis => "ogg",
            Lossy::Opus => "opus",
        }
    }

    /// The encoder's settings for a quality, or for a bitrate in kbit/s.
    fn settings(self, quality: Quality, bitrate: Option<u32>) -> Vec<String> {
        let pair = |flag: &str, value: String| vec![flag.to_owned(), value];
        if let Some(kbit) = bitrate {
            return pair("-b:a", format!("{kbit}k"));
        }
        match (self, quality) {
            // LAME's variable bitrate: about 115, 165 and 190 kbit/s.
            (Lossy::Mp3, Quality::Low) => pair("-q:a", "6".into()),
            (Lossy::Mp3, Quality::Medium) => pair("-q:a", "4".into()),
            (Lossy::Mp3, Quality::High) => pair("-q:a", "2".into()),
            (Lossy::Mp3, Quality::Best) => pair("-b:a", "320k".into()),
            (Lossy::Vorbis, Quality::Low) => pair("-q:a", "3".into()),
            (Lossy::Vorbis, Quality::Medium) => pair("-q:a", "5".into()),
            (Lossy::Vorbis, Quality::High) => pair("-q:a", "7".into()),
            (Lossy::Vorbis, Quality::Best) => pair("-q:a", "9".into()),
            (Lossy::Opus, Quality::Low) => pair("-b:a", "64k".into()),
            (Lossy::Opus, Quality::Medium) => pair("-b:a", "96k".into()),
            (Lossy::Opus, Quality::High) => pair("-b:a", "128k".into()),
            (Lossy::Opus, Quality::Best) => pair("-b:a", "192k".into()),
        }
    }

    /// The sample rate to ask ffmpeg for when it is not the one rendered at.
    fn rate(self, rendered: u32) -> Option<u32> {
        match self {
            Lossy::Opus => Some(48000).filter(|r| *r != rendered),
            Lossy::Mp3 if rendered > 48000 => Some(48000),
            _ => None,
        }
    }
}

/// What to run: `ffmpeg` on the PATH unless told where it is.
pub(super) fn program(ffmpeg: Option<&str>) -> &str {
    ffmpeg.filter(|p| !p.is_empty()).unwrap_or("ffmpeg")
}

/// Why `format` cannot be written on this machine, or nothing.
pub(super) fn unavailable(format: Lossy, ffmpeg: Option<&str>) -> Option<String> {
    let program = program(ffmpeg);
    match runner::encoders(program) {
        Err(why) => Some(format!("it needs ffmpeg, and {why}")),
        Ok(set) if !set.contains(format.encoder()) => Some(format!(
            "this ffmpeg ({program}) was built without the {} encoder",
            format.encoder()
        )),
        Ok(_) => None,
    }
}

/// What one encode needs.
pub(super) struct Job<'a> {
    pub format: Lossy,
    pub program: &'a str,
    pub input: &'a Path,
    pub output: &'a Path,
    /// The WAV's sample rate, and its length in seconds.
    pub rate: u32,
    pub seconds: f64,
    pub tags: &'a Tags,
    pub cover: Option<&'a Cover>,
    pub chapters: &'a [Chapter],
    /// Files this writes for ffmpeg to read, and the caller removes: the
    /// tags (a cover can be larger than one command-line argument may be),
    /// and for MP3 the cover.
    pub metadata: &'a OwnFile,
    pub cover_file: &'a OwnFile,
    pub quality: Quality,
    /// kbit/s, instead of the quality's.
    pub bitrate: Option<u32>,
}

impl Job<'_> {
    /// The cover in the file's comments (Ogg Vorbis and Opus), where MP3
    /// has it as a picture of its own.
    fn cover_in_comments(&self) -> Option<&Cover> {
        self.cover.filter(|_| self.format != Lossy::Mp3)
    }

    fn has_metadata(&self) -> bool {
        self.tags.has_text() || self.cover_in_comments().is_some() || !self.chapters.is_empty()
    }

    /// The text of the metadata file. ffmpeg writes the chapters of its
    /// metadata file into an MP3 (ID3 `CHAP`) and an Opus file
    /// (`CHAPTERxx` comments), but not into Ogg Vorbis: there they go as
    /// `CHAPTERxx` comments of the file.
    fn metadata_text(&self) -> String {
        if self.format == Lossy::Vorbis {
            tags::ffmetadata(self.tags, self.cover_in_comments(), &chapter_comments(self.chapters), &[])
        } else {
            tags::ffmetadata(self.tags, self.cover_in_comments(), &[], self.chapters)
        }
    }

    /// Write the files `args` names.
    fn prepare(&self) -> Result<()> {
        if self.has_metadata() {
            self.metadata
                .write(self.metadata_text().as_bytes())
                .with_context(|| format!("writing {}", self.metadata.path().display()))?;
        }
        if let (Some(cover), Lossy::Mp3) = (self.cover, self.format) {
            self.cover_file
                .write(&cover.data)
                .with_context(|| format!("writing {}", self.cover_file.path().display()))?;
        }
        Ok(())
    }

    fn args(&self) -> Vec<String> {
        let mut args: Vec<String> = [
            "-hide_banner", "-nostdin", "-nostats", "-loglevel", "error", "-progress", "pipe:1", "-y", "-i",
        ]
        .map(str::to_owned)
        .into();
        args.push(self.input.display().to_string());
        // The inputs after the sound: the tags, then MP3's cover.
        let mut inputs = 1;
        if self.has_metadata() {
            args.extend(["-f", "ffmetadata", "-i"].map(str::to_owned));
            args.push(self.metadata.path().display().to_string());
            inputs += 1;
        }
        let mp3_cover = self.cover.filter(|_| self.format == Lossy::Mp3);
        if mp3_cover.is_some() {
            args.push("-i".to_owned());
            args.push(self.cover_file.path().display().to_string());
        }
        args.extend(["-map", "0:a"].map(str::to_owned));
        if mp3_cover.is_some() {
            args.extend(["-map".to_owned(), format!("{inputs}:v")]);
        }
        if self.has_metadata() {
            args.extend(["-map_metadata", "1", "-map_chapters", "1"].map(str::to_owned));
        }
        args.extend(["-c:a", self.format.encoder()].map(str::to_owned));
        if mp3_cover.is_some() {
            args.extend(
                [
                    "-c:v", "copy", "-disposition:v:0", "attached_pic", "-id3v2_version", "3",
                    "-metadata:s:v", "title=Cover", "-metadata:s:v", "comment=Cover (front)",
                ]
                .map(str::to_owned),
            );
        }
        args.extend(self.format.settings(self.quality, self.bitrate));
        if let Some(rate) = self.format.rate(self.rate) {
            args.extend(["-ar".to_owned(), rate.to_string()]);
        }
        args.extend(["-f", self.format.muxer()].map(str::to_owned));
        args.push(self.output.display().to_string());
        args
    }
}

/// Run the encode and wait for it, reporting how far it is (0 to 1) to
/// `progress` and giving up, with ffmpeg stopped, when `cancelled` says so.
pub(super) fn run(job: &Job, progress: &dyn Fn(f64), cancelled: &dyn Fn() -> bool) -> Result<()> {
    job.prepare()?;
    runner::run(job.program, &job.args(), job.seconds, progress, cancelled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualities_map_to_each_encoders_settings() {
        assert_eq!(Lossy::Mp3.settings(Quality::High, None), ["-q:a", "2"]);
        assert_eq!(Lossy::Mp3.settings(Quality::Best, None), ["-b:a", "320k"]);
        assert_eq!(Lossy::Vorbis.settings(Quality::Low, None), ["-q:a", "3"]);
        assert_eq!(Lossy::Opus.settings(Quality::Medium, None), ["-b:a", "96k"]);
        assert_eq!(Lossy::Opus.settings(Quality::Low, Some(160)), ["-b:a", "160k"]);
        assert!(Quality::parse("loud").is_err());
        assert_eq!(Quality::parse("High").unwrap(), Quality::High);
    }

    #[test]
    fn opus_and_fast_mp3_ask_for_a_rate_they_can_hold() {
        assert_eq!(Lossy::Opus.rate(44100), Some(48000));
        assert_eq!(Lossy::Opus.rate(48000), None);
        assert_eq!(Lossy::Mp3.rate(96000), Some(48000));
        assert_eq!(Lossy::Mp3.rate(44100), None);
        assert_eq!(Lossy::Vorbis.rate(96000), None);
    }
}
