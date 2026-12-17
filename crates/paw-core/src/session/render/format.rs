//! The kinds of file that a render writes, by the name of the file.

use std::path::Path;

use anyhow::{Result, bail};

use crate::session::encode::{self, Lossy};

/// A kind of file a render can write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Wav,
    Flac,
    /// The lossy formats are made by ffmpeg from a WAV: see [`encode`].
    Mp3,
    Vorbis,
    Opus,
}

impl Format {
    /// Every format that can be written, with its extensions.
    pub(crate) const ALL: &'static [(Format, &'static str, &'static [&'static str])] = &[
        (Format::Wav, "WAV", &["wav", "wave"]),
        (Format::Flac, "FLAC", &["flac"]),
        (Format::Mp3, "MP3", &["mp3"]),
        (Format::Vorbis, "Ogg Vorbis", &["ogg", "oga"]),
        (Format::Opus, "Opus", &["opus"]),
    ];

    pub(crate) fn name(self) -> &'static str {
        Self::ALL.iter().find(|f| f.0 == self).map_or("?", |f| f.1)
    }

    /// The sample sizes the format holds.
    pub(super) fn bits(self) -> &'static [u16] {
        match self {
            Format::Wav => &[16, 24, 32],
            Format::Flac => &[16, 24],
            _ => &[],
        }
    }

    /// The lossy format this is, when it is one.
    pub(super) fn lossy(self) -> Option<Lossy> {
        match self {
            Format::Mp3 => Some(Lossy::Mp3),
            Format::Vorbis => Some(Lossy::Vorbis),
            Format::Opus => Some(Lossy::Opus),
            _ => None,
        }
    }
}

/// Formats people ask for that cannot be written, and why.
const UNWRITABLE: &[(&str, &str)] = &[
    ("m4a", "AAC"),
    ("aac", "AAC"),
    ("aif", "AIFF"),
    ("aiff", "AIFF"),
    ("wma", "WMA"),
];

/// "WAV (.wav) or FLAC (.flac)": what can be written with nothing else
/// installed, for messages.
pub(crate) fn writable() -> String {
    let names: Vec<String> = Format::ALL
        .iter()
        .filter(|(format, ..)| format.lossy().is_none())
        .map(|(_, name, ext)| format!("{name} (.{})", ext[0]))
        .collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// The format a file name asks for, or why it cannot be written. The lossy
/// formats need ffmpeg: `ffmpeg` is where it is, when not on the PATH.
pub(crate) fn format_of(path: &Path, ffmpeg: Option<&str>) -> Result<Format> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let Some(ext) = ext else {
        bail!(
            "{} has no extension to say what to write: render to {}",
            path.display(),
            writable()
        );
    };
    if let Some((format, ..)) = Format::ALL
        .iter()
        .find(|(_, _, exts)| exts.contains(&ext.as_str()))
    {
        if let Some(why) = format.lossy().and_then(|l| encode::unavailable(l, ffmpeg)) {
            bail!(
                "cannot render {}: {} {why}; render to {}, which need nothing",
                path.display(),
                format.name(),
                writable()
            );
        }
        return Ok(*format);
    }
    match UNWRITABLE.iter().find(|(e, _)| *e == ext) {
        Some((_, name)) => bail!(
            "cannot render {}: {name} needs an encoder this program does not have; render to {}",
            path.display(),
            writable()
        ),
        None => bail!(
            "cannot render {}: .{ext} is not a format this program writes; render to {}",
            path.display(),
            writable()
        ),
    }
}

/// The formats, for `paw.api.render_formats()`: `{ { name, extensions, bits,
/// lossy, available, why } }`; `why` says what a format that is not
/// available needs.
pub(crate) fn formats(ffmpeg: Option<&str>) -> Vec<RenderFormat> {
    Format::ALL
        .iter()
        .map(|(format, name, exts)| {
            let why = format.lossy().and_then(|l| encode::unavailable(l, ffmpeg));
            RenderFormat {
                name,
                extensions: exts,
                bits: format.bits(),
                lossy: format.lossy().is_some(),
                available: why.is_none(),
                why,
            }
        })
        .collect()
}

/// A format that a render can write (`paw.api.render_formats`): `why`
/// says what one that is not `available` needs.
#[derive(serde::Serialize, schemars::JsonSchema)]
pub(crate) struct RenderFormat {
    name: &'static str,
    extensions: &'static [&'static str],
    bits: &'static [u16],
    lossy: bool,
    available: bool,
    why: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_that_cannot_be_written_is_refused_by_name() {
        assert_eq!(format_of(Path::new("mix.WAV"), None).unwrap(), Format::Wav);
        assert_eq!(format_of(Path::new("mix.flac"), None).unwrap(), Format::Flac);
        let err = format_of(Path::new("mix.m4a"), None).unwrap_err().to_string();
        assert!(err.contains("AAC") && err.contains(".wav"), "{err}");
        let err = format_of(Path::new("mix.mp3"), Some("/no/such/ffmpeg")).unwrap_err().to_string();
        assert!(err.contains("MP3") && err.contains("ffmpeg") && err.contains(".wav"), "{err}");
        let err = format_of(Path::new("mix.xyz"), None).unwrap_err().to_string();
        assert!(err.contains(".xyz") && err.contains("WAV"), "{err}");
        let err = format_of(Path::new("mix"), None).unwrap_err().to_string();
        assert!(err.contains("no extension"), "{err}");
    }
}

