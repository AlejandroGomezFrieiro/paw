//! The files that a project's clips use, and the paths that a project file
//! names them by.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::model::{Clip, ClipContent, Part, Project, Sound};

/// The files of a clip's other audio takes (`Clip::takes`; the take that
/// plays is the clip's own file).
fn take_files(clip: &Clip) -> impl Iterator<Item = PathBuf> + '_ {
    clip.takes
        .as_deref()
        .into_iter()
        .flat_map(|takes| &takes.list)
        .filter_map(|take| match &take.content {
            Some(ClipContent::Audio { file, .. }) => Some(file.clone()),
            _ => None,
        })
}

/// Change the files of a clip's other takes for which `f` gives a new one.
fn map_take_files(clip: &mut Clip, f: &mut impl FnMut(&Path) -> Option<PathBuf>) {
    let Some(takes) = clip.takes.as_mut() else { return };
    let news: Vec<Option<PathBuf>> = takes
        .list
        .iter()
        .map(|take| match &take.content {
            Some(ClipContent::Audio { file, .. }) => f(file),
            _ => None,
        })
        .collect();
    if news.iter().all(Option::is_none) {
        return;
    }
    for (take, new) in std::sync::Arc::make_mut(takes).list.iter_mut().zip(news) {
        if let (Some(ClipContent::Audio { file, .. }), Some(new)) = (&mut take.content, new) {
            *file = new;
        }
    }
}

/// The files of a custom clip: each of its media, and the file of its sound
/// when that is audio. Derived media are the second of each pair.
fn custom_files(clip: &Clip) -> Vec<(PathBuf, bool)> {
    let ClipContent::Custom(custom) = &clip.content else {
        return Vec::new();
    };
    let mut out: Vec<(PathBuf, bool)> = custom
        .media
        .iter()
        .map(|m| (m.path.clone(), m.derived))
        .collect();
    if let Some(ClipContent::Audio { file, .. }) = custom.sound.as_ref().map(Sound::content) {
        out.push((file.clone(), false));
    }
    out
}

/// Change the files of a custom clip (see [`custom_files`]) for which `f`
/// gives a new one.
fn map_custom_files(clip: &mut Clip, f: &mut impl FnMut(&Path) -> Option<PathBuf>) {
    let ClipContent::Custom(custom) = &mut clip.content else {
        return;
    };
    let custom = &mut **custom;
    for media in &mut custom.media {
        if let Some(new) = f(&media.path) {
            media.path = new;
        }
    }
    let new_sound = match custom.sound.as_ref().map(Sound::content) {
        Some(ClipContent::Audio { file, offset, gain, edits }) => f(file).map(|file| {
            ClipContent::Audio { file, offset: *offset, gain: *gain, edits: edits.clone() }
        }),
        _ => None,
    };
    if let Some(sound) = new_sound.and_then(|c| Sound::try_from(c).ok()) {
        custom.sound = Some(sound);
    }
}

/// Change the file of every audio clip, and of every other take of one,
/// for which `f` gives a new one.
/// Returns how many clips changed.
pub(crate) fn map_files(
    project: &mut Project,
    mut f: impl FnMut(&Path) -> Option<PathBuf>,
) -> usize {
    let mut changed = 0;
    for part in project
        .parts
        .iter_mut()
        .chain(std::iter::once(&mut project.master))
    {
        let new: Vec<(Option<PathBuf>, bool)> = part
            .clips
            .iter()
            .map(|c| {
                let own = match &c.content {
                    ClipContent::Audio { file, .. } => f(file),
                    _ => None,
                };
                let others = take_files(c).any(|file| f(&file).is_some())
                    || custom_files(c).iter().any(|(file, _)| f(file).is_some());
                (own, others)
            })
            .collect();
        if new.iter().all(|(own, others)| own.is_none() && !others) {
            continue;
        }
        let part = Arc::make_mut(part);
        for (clip, (path, others)) in part.clips.iter_mut().zip(new) {
            if path.is_none() && !others {
                continue;
            }
            let clip = Arc::make_mut(clip);
            if others {
                map_take_files(clip, &mut f);
                map_custom_files(clip, &mut f);
            }
            if let Some(path) = path
                && let ClipContent::Audio { file, .. } = &mut clip.content
            {
                *file = path;
            }
            changed += 1;
        }
    }
    changed
}

/// Every file the project's clips use, once each: the takes that are not
/// playing included, and the media and the audio sound of custom clips.
pub(crate) fn files(project: &Project) -> BTreeSet<PathBuf> {
    project.all_parts().flat_map(|part| part_files(part)).collect()
}

/// The files that the clips of one part use, as [`files`] gives them for
/// the whole project. A file can come more than once.
pub(crate) fn part_files(part: &Part) -> impl Iterator<Item = PathBuf> + '_ {
    part.clips
        .iter()
        .flat_map(|c| {
            let own = match &c.content {
                ClipContent::Audio { file, .. } => Some(file.clone()),
                _ => None,
            };
            own.into_iter()
                .chain(take_files(c))
                .chain(custom_files(c).into_iter().map(|(file, _)| file))
        })
}

/// The files of custom clips that a kind makes from other files: it makes
/// them again when they are not there, so they are never missing and never
/// collected.
pub(crate) fn derived_files(project: &Project) -> BTreeSet<PathBuf> {
    project
        .all_parts()
        .flat_map(|t| &t.clips)
        .flat_map(|c| custom_files(c))
        .filter_map(|(file, derived)| derived.then_some(file))
        .collect()
}

/// The directory a project file is in, as an absolute path.
pub(super) fn project_dir(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    path.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// `path` without `.` and `..` steps, so that prefixes compare as they should.
pub(super) fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// The project as it is written to `path`: files inside the project's
/// directory tree by a path relative to it, others as they are.
pub(crate) fn for_file(project: &Project, path: &Path) -> Project {
    let dir = tidy(&project_dir(path));
    let mut out = project.clone();
    map_files(&mut out, |file| {
        let file = tidy(file);
        file.strip_prefix(&dir)
            .ok()
            .filter(|rel| !rel.as_os_str().is_empty())
            .map(Path::to_path_buf)
    });
    out
}


/// The files of a project that are sources: every file it plays, without
/// those that a kind of clip makes again when they are not there.
pub(super) fn sources_of(project: &Project) -> BTreeSet<PathBuf> {
    let derived = derived_files(project);
    files(project)
        .into_iter()
        .filter(|f| !derived.contains(f))
        .collect()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_inside_the_project_are_written_relative() {
        let mut p = Project::default();
        Arc::make_mut(&mut p.master).clips = vec![
            Arc::new(clip(1, "/songs/a/media/x.wav")),
            Arc::new(clip(2, "/elsewhere/y.wav")),
            Arc::new(clip(3, "/songs/a/../a/z.wav")),
        ]
        .into();
        let out = for_file(&p, Path::new("/songs/a/song.json"));
        let got: Vec<PathBuf> = out
            .master
            .clips
            .iter()
            .map(|c| match &c.content {
                ClipContent::Audio { file, .. } => file.clone(),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(
            got,
            [
                PathBuf::from("media/x.wav"),
                PathBuf::from("/elsewhere/y.wav"),
                PathBuf::from("z.wav")
            ]
        );
    }

    #[test]
    fn a_custom_clips_media_are_handled_like_sound_files() {
        let content = serde_json::json!({
            "kind": "custom", "type": "video", "data": { "json": "{}" },
            "media": [
                { "role": "source", "path": "/songs/a/media/film.mp4" },
                { "role": "proxy", "path": "/cache/video-3f9a.flac", "derived": true },
            ],
            "sound": { "kind": "audio", "file": "/elsewhere/mix.wav", "offset": 0.0, "gain": 0.0 },
        });
        let mut c = clip(1, "");
        c.content = serde_json::from_value(content).unwrap();
        let mut p = Project::default();
        Arc::make_mut(&mut p.master).clips = vec![Arc::new(c)].into();
        assert_eq!(files(&p).len(), 3);
        assert_eq!(derived_files(&p), BTreeSet::from([PathBuf::from("/cache/video-3f9a.flac")]));
        let out = for_file(&p, Path::new("/songs/a/project.toml"));
        let got: Vec<PathBuf> = files(&out).into_iter().collect();
        assert!(got.contains(&PathBuf::from("media/film.mp4")), "{got:?}");
        assert!(got.contains(&PathBuf::from("/elsewhere/mix.wav")), "{got:?}");
    }

    fn clip(id: u64, file: &str) -> crate::model::Clip {
        let audio = ClipContent::Audio { file: file.into(), offset: 0.0, gain: 0.0, edits: Vec::new() };
        crate::model::Clip { length: 1.0, ..crate::model::Clip::new(id, audio) }
    }
}
