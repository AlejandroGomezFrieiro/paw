//! The kinds of file and folder in a project folder: the name of each
//! one, in two tables. The layout, the commit and the read name a file
//! only through the constants here, so a new kind of file is one row in
//! [`FILES`] and its constant.

use std::path::{Path, PathBuf};

use crate::model::sections::SECTION_ROOTS;

/// The file that makes a folder a project.
pub(crate) const PROJECT_FILE: &str = "project.toml";
/// The project file as it was before the last save that changed it.
pub(crate) const BACKUP_FILE: &str = "project.toml.bak";
/// The `meta` of the song, or of a nest in its folder.
pub(crate) const META_FILE: &str = "meta.json";
/// The definitions of the linked racks of the song.
pub(crate) const RACKS_FILE: &str = "racks.json";
/// The tabs and windows that the project opens with.
pub(crate) const SCREEN_FILE: &str = "screen.json";
/// What each file that the clips use is (`session/media.rs`).
pub(crate) const MEDIA_FILE: &str = "media.json";
/// The attributes of git for the files of the folder.
pub(crate) const GITATTRIBUTES_FILE: &str = ".gitattributes";
/// The file that makes a folder a nest.
pub(crate) const NEST_FILE: &str = "nest.toml";
/// The part of a part folder, without its mix and its lanes.
pub(crate) const PART_FILE: &str = "part.json";
/// The part graph of a part folder (`folder/chain_file.rs`).
pub(crate) const CHAIN_FILE: &str = "devices.chain";
/// The devices of a part folder of before, and of a chain file outside
/// the project.
pub(crate) const DEVICES_FILE: &str = "devices.json";
/// A lane of a part folder, in its own folder.
pub(crate) const LANE_FILE: &str = "lane.json";
/// A take of a clip lane and its clips, in its own folder.
pub(crate) const TAKE_FILE: &str = "take.json";

/// The extension of a MIDI 2.0 clip file (`crate::clipfile`).
pub(crate) const CLIP_EXT: &str = "midi2";
/// The extension of the state of a plugin, as the plugin gives it.
pub(crate) const STATE_EXT: &str = "state";
/// The end of the name of the edit list of an audio clip.
pub(crate) const EDITS_SUFFIX: &str = ".edits.json";
/// The end of the name of the signals of a custom clip.
pub(crate) const SIGNALS_SUFFIX: &str = ".signals.json";
/// The end of the name of a file that a save writes before it renames
/// the file to its place.
pub(crate) const TMP_SUFFIX: &str = ".paw-tmp";

/// The folder of the parts of the song or of a nest.
pub(crate) const PARTS_DIR: &str = "parts";
/// The folder of the master part of the song or of a nest.
pub(crate) const MASTER_DIR: &str = "master";
/// The folder of the nests that the song plays.
pub(crate) const NESTS_DIR: &str = "nests";
/// The folder of the linked definitions, a folder for each kind.
pub(crate) const LINKED_DIR: &str = "linked";
/// The folder in [`LINKED_DIR`] of the definitions of linked clips: one
/// file of notes for each definition, named after it.
pub(crate) const LINKED_NOTES_DIR: &str = "notes";
/// The folder of the files that the project does not use any more.
pub(crate) const UNUSED_DIR: &str = "unused";
/// The folder of the sound files of the project.
pub(crate) const MEDIA_DIR: &str = "media";
/// The folder of the lanes of a part folder.
pub(crate) const LANES_DIR: &str = "lanes";
/// The folder of the takes of a lane folder.
pub(crate) const TAKES_DIR: &str = "takes";
/// The folder of the clip files of the cues of a part folder.
pub(crate) const CUES_DIR: &str = "clips";

/// The version of the format of the folder.
pub(super) const VERSION: u32 = 2;
/// The text of [`GITATTRIBUTES_FILE`].
pub(super) const GITATTRIBUTES: &str = "*.midi2 diff=paw-midi2\n";

/// How a row of [`FILES`] matches the name of a file.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Name {
    /// The whole name.
    Exact(&'static str),
    /// The extension.
    Ext(&'static str),
    /// The end of the name.
    Suffix(&'static str),
    /// Every name.
    Any,
}

/// Where in the folder a row of [`FILES`] matches a file.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Place {
    /// In each folder.
    Anywhere,
    /// A file of the clip of a part folder: in its cue folder, or in the
    /// folder of a take but not the `take.json`.
    ClipData,
    /// In a folder that holds part folders ([`FolderKind::holds_parts`]).
    PartTree,
}

/// A kind of file in a project folder.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FileKind {
    pub name: Name,
    pub place: Place,
    /// The word that the list of the files of the project
    /// (`paw.project.files`) gives a file of the kind.
    pub what: &'static str,
    /// Whether the file is at the top of the folder, and a save moves it
    /// to `unused/` when the project does not write it any more.
    pub managed: bool,
}

const fn kind(name: Name, place: Place, what: &'static str) -> FileKind {
    FileKind { name, place, what, managed: false }
}

const fn top(name: &'static str, what: &'static str) -> FileKind {
    FileKind { name: Name::Exact(name), place: Place::Anywhere, what, managed: true }
}

/// Each kind of file of a project folder. The first row that matches a
/// file gives its kind, and a file that no row matches is `meta`.
pub(crate) const FILES: [FileKind; 20] = [
    kind(Name::Ext(CLIP_EXT), Place::Anywhere, "clip"),
    kind(Name::Ext(STATE_EXT), Place::Anywhere, "state"),
    kind(Name::Exact(NEST_FILE), Place::Anywhere, "nest"),
    top(PROJECT_FILE, "project"),
    kind(Name::Ext("toml"), Place::Anywhere, "project"),
    kind(Name::Suffix(EDITS_SUFFIX), Place::Anywhere, "edits"),
    kind(Name::Suffix(SIGNALS_SUFFIX), Place::Anywhere, "signals"),
    kind(Name::Any, Place::ClipData, "data"),
    top(META_FILE, "meta"),
    kind(Name::Exact(PART_FILE), Place::PartTree, "part"),
    kind(Name::Exact(CHAIN_FILE), Place::PartTree, "devices"),
    kind(Name::Exact(DEVICES_FILE), Place::PartTree, "devices"),
    kind(Name::Exact(LANE_FILE), Place::PartTree, "lane"),
    kind(Name::Exact(TAKE_FILE), Place::PartTree, "take"),
    kind(Name::Any, Place::PartTree, "automation"),
    top(SCREEN_FILE, "screen"),
    top(MEDIA_FILE, "media"),
    top(RACKS_FILE, "meta"),
    kind(Name::Exact(GITATTRIBUTES_FILE), Place::Anywhere, "meta"),
    kind(Name::Exact(BACKUP_FILE), Place::Anywhere, "meta"),
];

/// A folder of a project folder.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FolderKind {
    pub name: &'static str,
    /// Whether the folder is at the top and paw writes each file in it,
    /// so that a save moves a file that it does not write any more to
    /// `unused/`.
    pub managed: bool,
    /// Whether the folder is at the top and holds part folders, also of
    /// nests.
    pub holds_parts: bool,
}

const fn folder(name: &'static str, managed: bool, holds_parts: bool) -> FolderKind {
    FolderKind { name, managed, holds_parts }
}

/// Each folder of a project folder.
pub(crate) const FOLDERS: [FolderKind; 12] = [
    folder(PARTS_DIR, true, true),
    folder(MASTER_DIR, true, true),
    folder(NESTS_DIR, true, true),
    folder(LINKED_DIR, true, false),
    folder(SECTION_ROOTS[0], true, false),
    folder(SECTION_ROOTS[1], true, false),
    folder(UNUSED_DIR, false, true),
    folder(MEDIA_DIR, false, false),
    folder(LANES_DIR, false, false),
    folder(TAKES_DIR, false, false),
    folder(CUES_DIR, false, false),
    folder(LINKED_NOTES_DIR, false, false),
];

impl Name {
    fn matches(self, rel: &Path) -> bool {
        match self {
            Self::Exact(name) => rel.file_name().is_some_and(|n| n == name),
            Self::Ext(ext) => rel.extension().is_some_and(|e| e == ext),
            Self::Suffix(end) => rel.to_string_lossy().ends_with(end),
            Self::Any => true,
        }
    }
}

impl Place {
    fn matches(self, rel: &Path) -> bool {
        match self {
            Self::Anywhere => true,
            Self::ClipData => is_clip_data(rel),
            Self::PartTree => FOLDERS.iter().any(|f| f.holds_parts && rel.starts_with(f.name)),
        }
    }
}

impl FileKind {
    /// The kind of the file at `rel`, a path in a project folder.
    pub(crate) fn of(rel: &Path) -> Option<&'static Self> {
        FILES.iter().find(|kind| kind.name.matches(rel) && kind.place.matches(rel))
    }
}

/// The word that the list of the files of the project gives the file at
/// `rel`, by [`FILES`].
pub(crate) fn what_of(rel: &Path) -> &'static str {
    FileKind::of(rel).map_or("meta", |kind| kind.what)
}

/// The files at the top of a project folder that a save moves to
/// `unused/` when the project does not write them any more.
pub(super) fn top_managed_files() -> impl Iterator<Item = &'static str> {
    FILES.iter().filter(|kind| kind.managed).filter_map(|kind| match kind.name {
        Name::Exact(name) => Some(name),
        _ => None,
    })
}

/// The folders at the top of a project folder that paw writes each file
/// of.
pub(super) fn managed_folders() -> impl Iterator<Item = &'static str> {
    FOLDERS.iter().filter(|folder| folder.managed).map(|folder| folder.name)
}

/// Whether a path names a project kept as a folder: a folder, its
/// `project.toml`, or a name with no extension that is not a file yet.
/// Anything else is a project in one JSON file.
pub(crate) fn is_folder_path(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == PROJECT_FILE)
        || path.is_dir()
        || (!path.exists() && path.extension().is_none())
}

/// Whether `rel`, a path in a project folder, is one of the files that paw
/// writes there: the files at the top that it manages, and everything
/// under the folders that it manages (`parts/`, `master/`, the sections).
pub(crate) fn is_managed(rel: &Path) -> bool {
    top_managed_files().any(|f| rel.as_os_str() == f)
        || rel
            .components()
            .next()
            .is_some_and(|c| managed_folders().any(|d| c.as_os_str() == d))
}

/// The project file as it was before the last save that changed it.
pub(crate) fn backup_of(dir: &Path) -> PathBuf {
    dir.join(BACKUP_FILE)
}

/// The `project.toml` of a project folder named by itself or by that file.
pub(crate) fn project_file(path: &Path) -> PathBuf {
    if path.file_name().is_some_and(|n| n == PROJECT_FILE) {
        path.to_path_buf()
    } else {
        path.join(PROJECT_FILE)
    }
}

/// Whether `rel` is a file of a clip's own in a part folder: in its
/// `clips/` (the cues), or in the folder of a take, but not the take's
/// `take.json`.
pub(super) fn is_clip_data(rel: &Path) -> bool {
    let parent = rel.parent();
    parent.and_then(Path::file_name).is_some_and(|n| n == CUES_DIR)
        || (parent.and_then(Path::parent).and_then(Path::file_name).is_some_and(|n| n == TAKES_DIR)
            && rel.file_name().is_some_and(|n| n != TAKE_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_row_that_matches_a_file_gives_its_kind() {
        let cases = [
            ("project.toml", "project"),
            ("ext/tool/settings.toml", "project"),
            ("nests/Bridge/nest.toml", "nest"),
            ("unused/nests/Bridge/nest.toml", "nest"),
            ("meta.json", "meta"),
            ("nests/Bridge/meta.json", "meta"),
            ("nests/Bridge/ext/tool/meta.json", "meta"),
            ("racks.json", "meta"),
            ("screen.json", "screen"),
            ("media.json", "media"),
            ("parts/Keys/part.json", "part"),
            ("master/devices.chain", "devices"),
            ("parts/Keys/devices.json", "devices"),
            ("parts/Keys/lanes/Notes/lane.json", "lane"),
            ("parts/Keys/lanes/Notes/takes/1/take.json", "take"),
            ("parts/Keys/lanes/Notes/takes/1/riff.midi2", "clip"),
            ("linked/notes/melody.midi2", "clip"),
            ("parts/Keys/1-synth.state", "state"),
            ("parts/Keys/1-synth.preset", "automation"),
            ("parts/Keys/racks.json", "automation"),
            ("parts/Keys/clips/meta.json", "data"),
            ("parts/Keys/lanes/Notes/takes/1/verse.lyrics.lrc", "data"),
            ("parts/Keys/lanes/Notes/takes/1/riff.edits.json", "edits"),
            ("parts/Keys/lanes/Notes/takes/1/riff.signals.json", "signals"),
            ("ext/tool/data.bin", "meta"),
        ];
        for (path, what) in cases {
            assert_eq!(what_of(Path::new(path)), what, "{path}");
        }
    }

    #[test]
    fn a_save_moves_only_the_files_of_paw_to_unused() {
        let managed = ["project.toml", "meta.json", "racks.json", "screen.json", "media.json", "parts/Keys/part.json", "nests/Bridge/nest.toml", "linked/notes/a.midi2", "ext/tool/a", "templates/kind/a"];
        let left = [".gitattributes", "project.toml.bak", "media/take.wav", "unused/parts/Keys/part.json", "notes.txt", "Keys/part.json"];
        for path in managed {
            assert!(is_managed(Path::new(path)), "{path} is paw's");
        }
        for path in left {
            assert!(!is_managed(Path::new(path)), "{path} is not paw's");
        }
    }
}
