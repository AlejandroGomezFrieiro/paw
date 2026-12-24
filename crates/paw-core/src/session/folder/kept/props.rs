//! Property test of a song whose parts are left out of some saves: the
//! links between the parts are true when the files are put right. Some of
//! the parts are in folders of another song.

use proptest::collection::vec;
use proptest::prelude::*;

use super::super::read::read_with;
use super::super::tests::files_of;
use super::*;
use crate::model::Send;
use crate::session::project_files::ProjectFiles;

/// The files of the two songs, by their full path.
#[derive(Clone, Debug, Default, PartialEq)]
struct Files(BTreeMap<PathBuf, Arc<[u8]>>);

impl Files {
    fn of(project: &Project, dir: &str) -> Self {
        Self(files_of(project, Path::new(dir)).into_iter().map(|(path, bytes)| (Path::new(dir).join(path), bytes)).collect())
    }

    /// The folder of the part `id` of the song in `dir`.
    fn folder_of(&self, id: Id, dir: &str) -> Option<PathBuf> {
        let is_part = |bytes: &[u8]| serde_json::from_slice::<Value>(bytes).is_ok_and(|part| part["id"] == json!(id));
        let file = self.0.iter().find(|(path, bytes)| path.starts_with(dir) && path.ends_with(PART_FILE) && is_part(bytes));
        file.and_then(|(path, _)| path.parent()).map(Path::to_path_buf)
    }
}

impl ProjectFiles for Files {
    fn read(&self, path: &Path) -> std::io::Result<std::borrow::Cow<'_, [u8]>> {
        self.0.get(&tidy(path)).map(|bytes| std::borrow::Cow::Borrowed(&**bytes)).ok_or_else(|| std::io::ErrorKind::NotFound.into())
    }

    fn exists(&self, path: &Path) -> bool {
        self.0.contains_key(&tidy(path))
    }

    fn files_under(&self, folder: &Path) -> Vec<PathBuf> {
        self.0.keys().filter(|path| path.starts_with(tidy(folder))).cloned().collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Group,
    Send,
    Output,
    Key,
    Pair,
}

/// A link of the first part to the second one. The level of a send tells it
/// from another send between the same parts.
type Link = (Kind, Id, Id, u32);

#[derive(Clone, Debug)]
enum Edit {
    Rename(usize, usize),
    Add(usize),
    Delete(usize),
    Link(Kind, usize, usize),
    Unlink(Kind, usize),
    SaveAndOpen,
}

/// Few names, so that parts take the names of others.
const NAMES: [&str; 5] = ["Bass", "Strings", "Verb", "Kit", "Choir"];
/// The parts at the start. The first ones are left out.
const PARTS: [Id; 6] = [10, 20, 30, 40, 50, 60];

fn link() -> impl Strategy<Value = (Kind, usize, usize)> {
    let kind = prop_oneof![Just(Kind::Group), Just(Kind::Send), Just(Kind::Send), Just(Kind::Output), Just(Kind::Key), Just(Kind::Pair)];
    (kind, 0..12usize, 0..12usize)
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        3 => (0..12usize, 0..NAMES.len()).prop_map(|(part, name)| Edit::Rename(part, name)),
        2 => (0..NAMES.len()).prop_map(Edit::Add),
        1 => (0..12usize).prop_map(Edit::Delete),
        4 => link().prop_map(|(kind, from, to)| Edit::Link(kind, from, to)),
        1 => (0..12usize, any::<bool>()).prop_map(|(part, group)| Edit::Unlink(if group { Kind::Group } else { Kind::Output }, part)),
        3 => Just(Edit::SaveAndOpen),
    ]
}

/// A project with a new device in a new part `id`.
fn add_part(project: &mut Project, id: Id, name: &str) {
    let mut part = Part::new(id);
    part.name = name.into();
    let device = json!({ "id": id + 1, "kind": "synth", "name": "synth", "params": {}, "bypass": false });
    part.devices_mut().expect("a head").push(serde_json::from_value(device).expect("a device"));
    project.parts.push(Arc::new(part));
}

/// The song that the folders of the parts from outside are in. Its parts
/// have links of their own, which are not links of another song.
fn library(names: &[usize]) -> Files {
    let mut project = Project::default();
    PARTS.iter().zip(names).for_each(|(id, name)| add_part(&mut project, *id, NAMES[*name]));
    for (from, to) in PARTS.iter().zip(&PARTS[1..]) {
        put_link(&mut project, (Kind::Send, *from, *to, 77));
    }
    put_link(&mut project, (Kind::Output, 10, 30, 0));
    put_link(&mut project, (Kind::Group, 40, 60, 0));
    Files::of(&project, LIBRARY)
}

/// Whether `project` is one that the session can make: an edit of a device
/// makes a part from outside the project's own.
fn is_sound(project: &Project) -> bool {
    if project.parts.iter().any(|part| part.source.is_some() && part.devices().iter().any(|d| d.sidechain.is_some() || !d.outputs.is_empty())) {
        return false;
    }
    let is_in_itself = |part: &Arc<Part>| {
        let mut groups = std::iter::successors(part.parent, |group| project.part(*group)?.parent).take(project.parts.len() + 1);
        groups.any(|group| group == part.id())
    };
    project.validate().is_ok() && !project.parts.iter().any(is_in_itself)
}

/// `project` with the change `change`, or as it is when the session refuses
/// the change. An output into the default output of a part is no link.
fn changed(project: &Project, change: impl FnOnce(&mut Project)) -> Project {
    let mut after = project.clone();
    change(&mut after);
    let routes = Routes::of(&after);
    let default = |part: &Arc<Part>| Some((part.id(), after.default_output(part.id()))).filter(|(id, to)| routes.output_wire(*id) == Some(*to));
    let by_default: Vec<(Id, Id)> = after.song_parts().filter_map(default).collect();
    by_default.into_iter().for_each(|(id, to)| after.set_output(id, Some(to)));
    if is_sound(&after) { after } else { project.clone() }
}

fn put_link(project: &mut Project, (kind, from, to, tag): Link) {
    if from == to {
        return;
    }
    let device = from + 1;
    match kind {
        Kind::Group => project.part_mut(from).expect("a part").parent = Some(to),
        Kind::Output => project.set_output(from, Some(to)),
        Kind::Send => {
            let mut sends = project.sends(from);
            sends.push(Send { target: to, level: -f64::from(tag), pre: false });
            project.set_sends(from, &sends);
        }
        Kind::Key => project.device_mut(device).expect("a device").sidechain = Some(to),
        Kind::Pair => {
            project.device_mut(device).expect("a device").outputs.insert(2, to);
        }
    }
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a small whole number")]
fn tag_of(send: &Send) -> u32 {
    -send.level as u32
}

fn links(project: &Project) -> BTreeSet<Link> {
    let routes = Routes::of(project);
    let of_part = |part: &Arc<Part>| {
        let id = part.id();
        let one = |kind, to: Option<Id>| to.map(|to| (kind, id, to, 0));
        let sends: Vec<Link> = routes.sends(part).into_iter().map(|send| (Kind::Send, id, send.target, tag_of(&send))).collect();
        let devices: Vec<Link> = part
            .devices()
            .iter()
            .flat_map(|d| one(Kind::Key, d.sidechain).into_iter().chain(d.outputs.values().map(move |to| (Kind::Pair, id, *to, 0))))
            .collect();
        one(Kind::Group, part.parent).into_iter().chain(one(Kind::Output, routes.output_wire(id))).chain(sends).chain(devices)
    };
    project.song_parts().flat_map(of_part).collect()
}

/// A song on the disk, some parts of which cannot be read.
struct Song {
    files: Files,
    /// The files of the broken parts as they were, by the folder.
    whole: BTreeMap<PathBuf, Files>,
    read: Read,
}

const DIR: &str = "/song";
const LIBRARY: &str = "/library";

fn open(files: &Files, broken: BrokenPart) -> Read {
    let dir = Path::new(DIR);
    read_with(files, &Home::default(), dir, &dir.join(PROJECT_FILE), broken).expect("the song opens")
}

impl Song {
    /// The song `project` without its first `out` parts, and the files of
    /// `library`. The folder of a part from outside is away, or cut short.
    fn without(project: &Project, library: Files, out: usize, cuts_part: bool) -> Self {
        let mut files = library;
        files.0.extend(Files::of(project, DIR).0);
        let mut whole = BTreeMap::new();
        for id in PARTS.iter().take(out) {
            let source = project.part(*id).and_then(|part| part.source.clone());
            let folder = source.clone().or_else(|| files.folder_of(*id, DIR)).expect("the folder of the part");
            let there: BTreeMap<PathBuf, Arc<[u8]>> = files.0.iter().filter(|(path, _)| path.starts_with(&folder)).map(|(path, bytes)| (path.clone(), bytes.clone())).collect();
            whole.insert(folder.clone(), Files(there));
            let (name, text): (_, &[u8]) = if cuts_part { (PART_FILE, b"{") } else { (CHAIN_FILE, b"chain 2 \"\"\n@@\n") };
            if cuts_part && source.is_some() {
                files.0.retain(|path, _| !path.starts_with(&folder));
            } else {
                files.0.insert(folder.join(name), Arc::from(text));
            }
        }
        let read = open(&files, BrokenPart::LeaveOut);
        Self { files, whole, read }
    }

    fn save(&mut self) {
        let home = Home::default();
        let folder = SaveFolder::new(Path::new(DIR), &home).with_left_out(&self.read.left_out);
        let layout = layout(&self.read.project, &self.read.transport, None, &folder).expect("a save");
        let is_broken = |path: &Path| self.whole.keys().any(|folder| path.starts_with(folder));
        self.files.0.retain(|path, _| is_broken(path) || path.starts_with(LIBRARY));
        self.files.0.extend(layout.files.into_iter().map(|(path, bytes)| (Path::new(DIR).join(path), Arc::from(bytes))));
    }

    fn open(&mut self) {
        let broken = if self.whole.is_empty() { BrokenPart::Refuse } else { BrokenPart::LeaveOut };
        self.read = open(&self.files, broken);
    }

    /// Take from `kept`, the links that wait in the files, each one that the
    /// user replaced since the last open, whose links are `before`.
    fn forget_replaced(&self, before: &BTreeSet<Link>, kept: &mut BTreeSet<Link>) {
        let project = &self.read.project;
        let routes = Routes::of(project);
        let to = |kind: Kind, part: Id| before.iter().find(|link| link.0 == kind && link.1 == part).map(|link| link.2);
        kept.retain(|(kind, from, target, _)| {
            let Some(part) = project.part(*from) else { return true };
            let group = to(Kind::Group, *from);
            let is_moved = part.parent != group && (part.parent.is_some() || group.is_none_or(|group| project.part(group).is_some()));
            match kind {
                Kind::Group => part.parent.is_none(),
                Kind::Output => !is_moved && routes.output_wire(*from) == to(Kind::Output, *from),
                Kind::Send => project.sends(*from).iter().all(|send| send.target != *target),
                Kind::Key => project.device(from + 1).is_some_and(|device| device.sidechain.is_none()),
                Kind::Pair => project.device(from + 1).is_some_and(|device| device.outputs.is_empty()),
            }
        });
    }
}

/// The edits of the user while the parts are out. `kept` are the links that
/// wait in the files after the first open, and the result has those that are
/// true after the edits. An output into a part that is out can be what keeps
/// a send of its part out of a loop, so an open can leave out such a send.
fn edit_song(song: &mut Song, edits: Vec<Edit>, mut kept: BTreeSet<Link>) -> BTreeSet<Link> {
    let mut before = links(&song.read.project);
    for (tag, edit) in (100..).zip(edits) {
        let new_id = 1_000_000 + 10 * Id::from(tag);
        let project = &song.read.project;
        let ids: Vec<Id> = project.song_parts().map(|part| part.id()).collect();
        let id = |at: usize| ids[at % ids.len()];
        song.read.project = match edit {
            Edit::SaveAndOpen => {
                song.forget_replaced(&before, &mut kept);
                let at_save = links(project);
                song.save();
                song.open();
                let now = links(&song.read.project);
                kept.extend(at_save.difference(&now));
                before = now;
                continue;
            }
            Edit::Rename(part, name) => changed(project, |p| {
                let part = p.part_mut(id(part)).expect("a part");
                (part.name, part.source) = (NAMES[name].into(), None);
            }),
            Edit::Add(name) => changed(project, |p| add_part(p, new_id, NAMES[name])),
            Edit::Delete(_) if ids.len() < 3 => continue,
            Edit::Delete(part) => {
                let mut document = crate::session::Document::new(0.0);
                document.project = project.clone();
                document.part_remove(id(part)).expect("a part of the song");
                if !is_sound(&document.project) {
                    continue;
                }
                kept.retain(|(_, from, to, _)| ![from, to].contains(&&id(part)));
                document.project
            }
            Edit::Link(kind, from, to) => changed(project, |p| put_link(p, (kind, id(from), id(to), tag))),
            Edit::Unlink(Kind::Group, part) => changed(project, |p| p.part_mut(id(part)).expect("a part").parent = None),
            Edit::Unlink(_, part) => changed(project, |p| p.set_output(id(part), None)),
        };
    }
    song.forget_replaced(&before, &mut kept);
    kept
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    /// One or two parts are left out, and the user renames, adds, deletes,
    /// groups and routes the other parts, saves and opens the song. Then the
    /// parts come back, one after the other. The song opens. It has each link
    /// of the user, and each link from before that the user did not replace,
    /// between the same parts. A link from before that makes a loop is named
    /// and left out, at each open, and is there when the user takes the new
    /// routes back. A part from outside has its links as the others have.
    #[test]
    fn the_links_of_a_part_that_comes_back_are_true_after_each_edit(
        names in vec(0..NAMES.len(), PARTS.len()),
        outside in vec(any::<bool>(), PARTS.len()),
        first in vec(link(), 4..14),
        out in 1..3usize,
        cuts_part in any::<bool>(),
        edits in vec(edit(), 0..14),
    ) {
        let mut project = Project::default();
        PARTS.iter().zip(&names).for_each(|(id, name)| add_part(&mut project, *id, NAMES[*name]));
        let library = library(&names);
        for (id, _) in PARTS.iter().zip(&outside).filter(|(_, is_outside)| **is_outside) {
            project.part_mut(*id).expect("a part").source = library.folder_of(*id, LIBRARY);
        }
        for (tag, (kind, from, to)) in (1..).zip(first) {
            let id = |at: usize| PARTS[at % PARTS.len()];
            project = changed(&project, |p| put_link(p, (kind, id(from), id(to), tag)));
        }
        let at_start = links(&project);
        let mut song = Song::without(&project, library, out, cuts_part);
        let waiting = at_start.difference(&links(&song.read.project)).copied().collect();
        let kept = edit_song(&mut song, edits, waiting);
        let of_user = links(&song.read.project);
        song.save();

        while let Some((folder, files)) = song.whole.pop_first() {
            song.files.0.retain(|path, _| !path.starts_with(&folder));
            song.files.0.extend(files.0);
            song.open();
            song.save();
        }
        for again in [false, true] {
            song.open();
            prop_assert!(is_sound(&song.read.project), "again: {again}");
            let now = links(&song.read.project);
            prop_assert_eq!(of_user.difference(&now).collect::<Vec<_>>(), Vec::<&Link>::new(), "a link of the user is lost");
            let wanted: BTreeSet<Link> = of_user.union(&kept).copied().collect();
            prop_assert_eq!(now.difference(&wanted).collect::<Vec<_>>(), Vec::<&Link>::new(), "a link that is not true");
            let left_out = wanted.difference(&now).count();
            prop_assert_eq!(song.read.problems.len(), left_out, "each link left out is named: {:?}", &song.read.problems);
            let files = song.files.clone();
            song.save();
            prop_assert_eq!(&files, &song.files, "a save with no edit");
        }

        for (kind, from, to, tag) in of_user.difference(&at_start) {
            match kind {
                Kind::Group => song.read.project.part_mut(*from).expect("a part").parent = None,
                Kind::Output => song.read.project.set_output(*from, Some(song.read.project.default_output(*from))),
                Kind::Key => song.read.project.device_mut(from + 1).expect("a device").sidechain = None,
                Kind::Pair => song.read.project.device_mut(from + 1).expect("a device").outputs.clear(),
                Kind::Send => {
                    let mut sends = song.read.project.sends(*from);
                    sends.retain(|send| send.target != *to || tag_of(send) != *tag);
                    song.read.project.set_sends(*from, &sends);
                }
            }
        }
        let is_there = |project: &Project, id: Id| id == project.master.id() || project.part(id).is_some();
        for (_, from, to, _) in at_start.difference(&kept).filter(|link| link.0 == Kind::Output) {
            if !is_there(&song.read.project, *to) {
                return Ok(());
            }
            if is_there(&song.read.project, *from) {
                song.read.project.set_output(*from, Some(*to));
            }
        }
        song.save();
        song.open();
        prop_assert_eq!(&song.read.problems, &Vec::<String>::new());
        let now = links(&song.read.project);
        prop_assert_eq!(kept.difference(&now).collect::<Vec<_>>(), Vec::<&Link>::new(), "a link from before does not come back");
    }
}

/// `PARTS` with the links `first`, without the first `out` parts; then the
/// edits `edits`, and the files of the parts put right.
fn put_right(first: &[(Kind, Id, Id)], out: usize, edits: impl FnOnce(&mut Project)) -> Song {
    let mut project = Project::default();
    PARTS.iter().for_each(|id| add_part(&mut project, *id, &format!("Part {id}")));
    for (tag, (kind, from, to)) in (1..).zip(first) {
        put_link(&mut project, (*kind, *from, *to, tag));
    }
    let mut song = Song::without(&project, Files::default(), out, true);
    edits(&mut song.read.project);
    song.save();
    std::mem::take(&mut song.whole).into_values().for_each(|files| song.files.0.extend(files.0));
    song.open();
    song
}

/// The output of 10 into 40 goes back in after its group was tried. Then 10
/// does not feed the group, and the group makes no loop.
#[test]
fn a_group_comes_back_when_the_output_of_the_part_does() {
    let first = [(Kind::Send, 30, 60), (Kind::Output, 10, 40), (Kind::Group, 10, 30), (Kind::Group, 60, 10)];
    let into_30 = |project: &mut Project| put_link(project, (Kind::Group, 40, 30, 0));
    let mut song = put_right(&first, 2, into_30);
    song.save();
    song.read.project.part_mut(40).unwrap().parent = None;
    song.save();
    song.open();
    assert_eq!(song.read.problems, Vec::<String>::new());
    assert_eq!(links(&song.read.project), BTreeSet::from([(Kind::Send, 30, 60, 1), (Kind::Output, 10, 40, 0), (Kind::Group, 10, 30, 0), (Kind::Group, 60, 10, 0)]));
}

/// While 10 was out, the user added a send. The side-chain or the output
/// pair of 10 makes a loop with it. The open leaves it out and the files keep
/// it, until the send goes.
#[test]
fn a_side_chain_and_an_output_pair_that_make_a_loop_wait_in_the_files() {
    let cases = [
        (
            [(Kind::Key, 10, 20), (Kind::Output, 10, 30)],
            (30, 20),
            "the side-chain from Part 20 into Part 10 is left out, because it makes a loop: Part 20 > Part 10 > Part 30 > Part 20.",
        ),
        (
            [(Kind::Pair, 10, 20), (Kind::Group, 30, 10)],
            (20, 30),
            "the output pair 2 of a device from Part 10 to Part 20 is left out, because it makes a loop: Part 10 > Part 20 > Part 30 > Part 10.",
        ),
    ];
    for (first, (from, to), said) in cases {
        let mut song = put_right(&first, 1, |project| put_link(project, (Kind::Send, from, to, 5)));
        for time in ["the return", "the next open"] {
            let [problem] = &song.read.problems[..] else { panic!("{time}: {:?}", song.read.problems) };
            assert!(problem.starts_with(said), "{time}: {problem}");
            assert!(links(&song.read.project).contains(&(Kind::Send, from, to, 5)), "{time}: the route of the user stays");
            song.read.left_out = std::mem::take(&mut song.read.left_out).without_parts_of(&song.read.project);
            song.save();
            song.open();
        }
        song.read.project.set_sends(from, &[]);
        song.save();
        song.open();
        assert_eq!(song.read.problems, Vec::<String>::new());
        assert_eq!(links(&song.read.project), first.map(|(kind, from, to)| (kind, from, to, 0)).into());
    }
}
