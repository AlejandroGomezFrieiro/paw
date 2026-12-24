use super::super::read::read_with;
use super::super::tests::{corpus_dir, corpus_files, linked_song, send_and_mute_lanes};
use super::*;
use crate::session::project_files::MemoryFiles;

type Files = BTreeMap<PathBuf, Arc<[u8]>>;

/// How the test breaks a file of a part.
#[derive(Clone, Copy, Debug)]
enum Break {
    CutPart,
    CutChain,
    NoChain,
}

const BREAKS: [Break; 3] = [Break::CutPart, Break::CutChain, Break::NoChain];

impl Break {
    fn of(self, files: &mut Files, folder: &Path) {
        let cut = |files: &mut Files, name: &str| {
            let file = files.get_mut(&folder.join(name)).expect("a file of the part");
            *file = Arc::from(&file[..file.len() / 2]);
        };
        match self {
            Self::CutPart => cut(files, PART_FILE),
            Self::CutChain => {
                let file = files.get_mut(&folder.join(CHAIN_FILE)).expect("the chain of the part");
                *file = [&file[..], b"@@\n"].concat().into();
            }
            Self::NoChain => {
                files.remove(&folder.join(CHAIN_FILE));
            }
        }
    }
}

/// The folders of the parts of a song.
fn part_folders(files: &Files) -> BTreeSet<PathBuf> {
    files.keys().filter(|file| file.starts_with(PARTS_DIR)).map(|file| file.iter().take(2).collect()).collect()
}

fn open_without(files: &Files, dir: &Path) -> Read {
    let fs = MemoryFiles::new(dir, files.clone());
    read_with(&fs, &Home::default(), dir, &dir.join(PROJECT_FILE), BrokenPart::LeaveOut).expect("the rest opens")
}

/// The files that a save of `read` writes.
fn saved(read: &Read, dir: &Path) -> Files {
    let home = Home::default();
    let folder = SaveFolder::on_disk(dir, &home).with_left_out(&read.left_out);
    let layout = layout(&read.project, &read.transport, read.screen.as_ref(), &folder).expect("a save");
    layout.files.into_iter().map(|(path, bytes)| (path, Arc::from(bytes))).collect()
}

/// Break the parts `folders` of a song, open it without them and save it:
/// each file of the rest has the bytes that it had, or is one that the save
/// leaves where it is.
fn check_same_files(name: &str, whole: &Files, folders: &[&PathBuf], how: Break) {
    let dir = Path::new("/song");
    let mut files = whole.clone();
    for folder in folders {
        how.of(&mut files, folder);
    }
    let read = open_without(&files, dir);
    let what = format!("{name} without {folders:?} ({how:?})");
    assert_eq!(read.left_out.list.len(), folders.len(), "{what}: the parts left out");
    assert_eq!(read.problems, Vec::<String>::new(), "{what}");
    let saved = saved(&read, dir);
    for (path, bytes) in whole.iter().filter(|(path, _)| !folders.iter().any(|folder| path.starts_with(folder))) {
        if path.file_name().is_some_and(|name| name == MEDIA_FILE || name == ".gitattributes") {
            continue;
        }
        if !saved.contains_key(path) && read.left_out.holds(path) {
            continue;
        }
        let got = saved.get(path).map(|bytes| String::from_utf8_lossy(bytes));
        assert_eq!(got, Some(String::from_utf8_lossy(bytes)), "{what}: {}", path.display());
    }
}

/// The songs of the corpus have each kind of link between parts: groups,
/// VCAs, sends, side-chains, output pairs and subprojects.
#[test]
fn a_save_without_a_part_or_two_writes_each_other_file_as_it_was() {
    let mut songs: Vec<(String, Files)> = std::fs::read_dir(corpus_dir(""))
        .expect("the corpus")
        .map(|entry| entry.expect("a song").file_name().to_string_lossy().into_owned())
        .map(|song| (song.clone(), corpus_files(&corpus_dir(&song))))
        .collect();
    let dir = Path::new("/song");
    songs.push(("links".into(), super::super::tests::files_of(&linked_song(), dir)));
    songs.push(("lanes of a send".into(), super::super::tests::files_of(&send_and_mute_lanes(), dir)));
    for (name, files) in &songs {
        let read = open_without(files, dir);
        let whole: Files = files.iter().map(|(path, bytes)| (path.clone(), bytes.clone())).chain(saved(&read, dir)).collect();
        let folders = part_folders(files);
        for (at, folder) in folders.iter().enumerate() {
            for how in BREAKS {
                check_same_files(name, &whole, &[folder], how);
            }
            for other in folders.iter().skip(at + 1) {
                check_same_files(name, &whole, &[folder, other], Break::CutPart);
            }
        }
    }
}

/// A route that makes a loop goes into a part from outside, whose file paw
/// does not write: the file of the part that it comes from holds the wire.
#[test]
fn a_kept_route_into_an_outside_part_is_in_the_file_of_its_source() {
    let mut project = Project::default();
    for (id, name) in [(10, "Bass"), (20, "Choir")] {
        let mut part = Part::new(id);
        part.name = name.into();
        part.source = (name == "Choir").then(|| "/library/parts/Choir".into());
        project.parts.push(Arc::new(part));
    }
    let routes = [
        (KeptLinks { sends: vec![KeptSend { index: 0, level: -7.0, pre: false, to: Some(20) }], ..KeptLinks::default() }, "#s1 -> @\"Choir\""),
        (KeptLinks { loop_output: Some(20), ..KeptLinks::default() }, "#10 -> @\"Choir\""),
    ];
    for (links, wire) in routes {
        let ends = KeptEnds { parts: BTreeMap::from([(10, links)]), ..KeptEnds::default() };
        let left_out = LeftOutParts { list: Vec::new(), kept: Kept::new(&project, ends, &[], Vec::new(), []) };
        let paths = chain_file::Paths::of(&project, &left_out);
        let text = chain_file::write(project.part(10).expect("Bass"), &paths, &[], true);
        assert!(text.lines().any(|line| line == wire), "{wire}:\n{text}");
    }
}
