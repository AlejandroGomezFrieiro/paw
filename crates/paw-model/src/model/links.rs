//! Linked clips: MIDI clips that are instances of one definition of notes,
//! a [`NotesDef`] in the project's `linked_notes`. Each instance links it
//! with a [`Linked<NotesDef>`](super::linked::Linked) in `Clip::link`.
//!
//! The definition holds the notes and the controller moves. Each instance
//! holds the same notes (the very same runs behind `Arc`) and equal
//! controller moves, so each reader of a clip finds its notes in the clip,
//! and the sync compiles them one time. An edit of the notes of an instance
//! is an edit of its definition: after the edit, [`Links::settle`] gives the
//! definition the changed notes and gives them to each other instance, in
//! the same edit and so in the same undo step. What one instance plays in
//! its own way is the stack of its clip (`Clip::stack`).
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use super::ids::DefId;
use super::linked::{Defs, Linkable, Linked};
use super::{Clip, ClipContent, Control, Id, Notes, Part, Project};

/// The notes and the controller moves that the instances of a link play.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotesDef {
    pub id: DefId<NotesDef>,
    /// The name of the link: letters, digits, `-` and `_`, the name of its
    /// file in the project folder.
    pub name: String,
    pub notes: Notes,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<Control>,
}

/// An instance has nothing of its own in its link: its overrides are the
/// stack of its clip, which a clip of no link has too.
impl Linkable for NotesDef {
    type Overrides = ();

    fn id(&self) -> DefId<Self> {
        self.id
    }
}

impl NotesDef {
    /// The definition `id`, named `name`, of what the MIDI clip `clip`
    /// holds; `None` for a clip of another kind.
    pub(crate) fn of_clip(id: DefId<Self>, name: String, clip: &Clip) -> Option<Self> {
        match &clip.content {
            ClipContent::Midi { notes, controls } => {
                Some(Self { id, name, notes: notes.clone(), controls: controls.clone() })
            }
            _ => None,
        }
    }

    /// A MIDI clip's content of these notes and controller moves.
    fn content(&self) -> ClipContent {
        ClipContent::Midi { notes: self.notes.clone(), controls: self.controls.clone() }
    }

    /// Whether `clip` holds this, unchanged: its notes are the same runs,
    /// not only equal notes, so that the instances go on sharing them.
    fn held_by(&self, clip: &Clip) -> bool {
        match &clip.content {
            ClipContent::Midi { notes, controls } => self.notes.same_runs(notes) && self.controls == *controls,
            _ => true,
        }
    }

    /// Whether `clip` holds notes and controller moves equal to these.
    fn equals(&self, clip: &Clip) -> bool {
        match &clip.content {
            ClipContent::Midi { notes, controls } => self.notes == *notes && self.controls == *controls,
            _ => false,
        }
    }
}

/// The serde form of `Clip::link`: the number of the definition.
pub(super) mod link_id {
    use serde::{Deserialize, Deserializer, Serializer};

    use super::{DefId, Linked, NotesDef};

    #[expect(clippy::ref_option, reason = "the signature that serde's `with` asks for")]
    pub(crate) fn serialize<S: Serializer>(link: &Option<Linked<NotesDef>>, s: S) -> Result<S::Ok, S::Error> {
        match link {
            Some(link) => s.serialize_some(&link.of.get()),
            None => s.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Linked<NotesDef>>, D::Error> {
        Ok(Option::<u64>::deserialize(d)?.map(|of| Linked::new(DefId::new(of))))
    }
}

/// Every clip of a part, on the timeline and off it (cues).
fn clips_of(part: &Part) -> impl Iterator<Item = &Arc<Clip>> {
    part.clips.iter().chain(part.cues.iter())
}

/// The definition that `clip` is an instance of, when it is one.
fn def_of(clip: &Clip) -> Option<DefId<NotesDef>> {
    clip.link.as_ref().map(|link| link.of)
}

/// The definitions that the clips of `parts` are instances of.
fn linked_by<'a>(parts: impl IntoIterator<Item = &'a Part>) -> HashSet<DefId<NotesDef>> {
    parts.into_iter().flat_map(clips_of).filter_map(|c| def_of(c)).collect()
}

/// The definitions of linked notes before an edit.
pub struct Links(Defs<NotesDef>);

impl Links {
    pub fn before(project: &Project) -> Self {
        Self(project.linked_notes.clone())
    }

    /// After an edit: a definition that the edit did not change takes the
    /// notes of its first instance that the edit changed (the first on the
    /// first part), and each instance then holds the notes of its
    /// definition. A definition with no instance left goes.
    ///
    /// A definition is unchanged when the project still holds the same
    /// `Arc` as before the edit. So an edit that replaces each definition
    /// with a new `Arc`, also of equal notes, makes each definition
    /// changed, and no instance gives its notes to it.
    pub fn settle(&self, project: &mut Project) {
        if project.linked_notes.is_empty() && self.0.is_empty() {
            return;
        }
        let mut edited = HashMap::new();
        for clip in project.all_parts().flat_map(|part| clips_of(part)) {
            let Some(of) = def_of(clip) else { continue };
            if edited.contains_key(&of) {
                continue;
            }
            let Some(def) = project.linked_notes.get(of) else { continue };
            let untouched = self.0.get(of).is_some_and(|was| Arc::ptr_eq(was, def));
            if untouched
                && !def.held_by(clip)
                && let Some(now) = NotesDef::of_clip(of, def.name.clone(), clip)
            {
                edited.insert(of, now);
            }
        }
        for (_, def) in edited {
            project.linked_notes.replace(def);
        }
        project.resolve_links();
        let used = linked_by(project.all_parts().map(|part| &**part));
        if project.linked_notes.iter().any(|def| !used.contains(&def.id)) {
            project.linked_notes.retain(|def| used.contains(&def.id));
        }
    }
}

impl Project {
    /// Give each instance that does not hold the notes of its definition
    /// those notes. Only the parts and the clips that change are copied, so
    /// that the undo history goes on sharing the others.
    pub fn resolve_links(&mut self) {
        if self.linked_notes.is_empty() {
            return;
        }
        let defs = self.linked_notes.clone();
        let wanted = |clip: &Clip| -> Option<Arc<NotesDef>> {
            let def = defs.get(def_of(clip)?)?;
            (!def.held_by(clip)).then(|| Arc::clone(def))
        };
        let parts = self.parts.iter_mut().chain(std::iter::once(&mut self.master));
        for part in parts {
            if !clips_of(part).any(|clip| wanted(clip).is_some()) {
                continue;
            }
            let part = Arc::make_mut(part);
            for list in [&mut part.clips, &mut part.cues] {
                for index in 0..list.len() {
                    let Some(def) = wanted(&list[index]) else { continue };
                    if let Some(clip) = list.get_mut(index) {
                        Arc::make_mut(clip).content = def.content();
                    }
                }
            }
        }
    }

    /// The name of the link of `clip`, when it is linked.
    pub fn link_name(&self, clip: &Clip) -> Option<&str> {
        self.linked_notes.get(def_of(clip)?).map(|def| def.name.as_str())
    }

    /// The definitions that the clips of `parts` are instances of.
    pub(crate) fn notes_linked_by<'a>(&self, parts: impl IntoIterator<Item = &'a Part>) -> Defs<NotesDef> {
        let used = linked_by(parts);
        let mut out = Defs::default();
        for def in self.linked_notes.iter().filter(|def| used.contains(&def.id)) {
            out.push((**def).clone());
        }
        out
    }

    /// How many clips are instances of the definition `id`.
    pub fn link_count(&self, id: DefId<NotesDef>) -> usize {
        self.all_parts().flat_map(|part| clips_of(part)).filter(|clip| def_of(clip) == Some(id)).count()
    }

    /// Clip `id`, and the other clips that play the same notes: those of its
    /// link.
    pub fn clips_with_the_notes_of(&self, id: Id) -> Vec<Id> {
        let of = self.clip(id).and_then(|clip| def_of(clip));
        if of.is_none() {
            return vec![id];
        }
        self.all_parts().flat_map(|part| clips_of(part)).filter(|clip| def_of(clip) == of).map(|clip| clip.id).collect()
    }

    /// A name for a new definition, made from `stem` (a clip's name):
    /// letters, digits, `-` and `_`, as a file name takes them, and no other
    /// definition's name in any case (`riff`, `riff-2`, ...).
    pub(crate) fn new_link_name(&self, stem: &str) -> String {
        let safe: String = stem
            .trim()
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
            .collect();
        let stem = if safe.is_empty() { "link".to_string() } else { safe };
        free_name(&stem, &self.def_names())
    }

    /// The names of the definitions, in lower case.
    fn def_names(&self) -> HashSet<String> {
        self.linked_notes.iter().map(|def| def.name.to_lowercase()).collect()
    }

    /// Link the clips of a part that comes from another project by the
    /// names of their links (clip id, link name), as
    /// [`Project::link_by_names`] does. A name that a definition of this
    /// project has joins that definition when the clip holds its notes, and
    /// else becomes a new name (`riff-2`), so that the clips keep their own
    /// notes.
    pub fn link_imported(&mut self, names: &[(Id, String)]) -> Vec<String> {
        let mut taken = self.def_names();
        taken.extend(names.iter().map(|(_, name)| name.to_lowercase()));
        let mut given: HashMap<&str, Given> = HashMap::new();
        let mut renamed = Vec::new();
        let mut joined = Vec::new();
        for (clip, name) in names {
            let Some(found) = self.clip(*clip) else { continue };
            let here = self.linked_notes.iter().find(|def| def.name.to_lowercase() == name.to_lowercase());
            let decision = given.entry(name).or_insert_with(|| match here {
                None => Given::Name(name.clone()),
                Some(def) if def.equals(found) => Given::Join(def.id),
                Some(_) => {
                    let fresh = free_name(name, &taken);
                    taken.insert(fresh.to_lowercase());
                    Given::Name(fresh)
                }
            });
            match decision {
                Given::Join(of) => joined.push((*clip, *of)),
                Given::Name(name) => renamed.push((*clip, name.clone())),
            }
        }
        for (clip, of) in joined {
            if let Some(clip) = self.clip_mut(clip) {
                clip.link = Some(Linked::new(of));
            }
        }
        self.link_by_names(&renamed)
    }

    /// Link the clips that a project folder names by the names of their
    /// links (clip id, link name): each name becomes a definition with a
    /// new id, of the notes of its first MIDI clip. Gives a line for each
    /// clip that loses data: a clip of another kind loses its link, and a
    /// clip whose notes differ from the definition's plays the
    /// definition's.
    pub fn link_by_names(&mut self, names: &[(Id, String)]) -> Vec<String> {
        let mut problems = Vec::new();
        let mut next = self.max_id() + 1;
        let mut ids: HashMap<&str, DefId<NotesDef>> = HashMap::new();
        for (clip, name) in names {
            let Some(found) = self.clip(*clip) else { continue };
            if !matches!(found.content, ClipContent::Midi { .. }) {
                problems.push(format!("clip {} is not a MIDI clip: it leaves the link {name}", found.name));
                continue;
            }
            let of = *ids.entry(name).or_insert_with(|| {
                let of = DefId::new(next);
                next += 1;
                of
            });
            match self.linked_notes.get(of) {
                None => {
                    if let Some(def) = NotesDef::of_clip(of, name.clone(), found) {
                        self.linked_notes.push(def);
                    }
                }
                Some(def) if !def.equals(found) => problems.push(format!(
                    "clip {} had other notes than the link {name}: it plays those of the link",
                    found.name
                )),
                Some(_) => {}
            }
            if let Some(clip) = self.clip_mut(*clip) {
                clip.link = Some(Linked::new(of));
            }
        }
        self.resolve_links();
        problems
    }

    /// Each linked clip is a MIDI clip that names a definition of the
    /// project and holds its notes, and each definition has a name of its
    /// own that can be a file name.
    pub(super) fn check_links(&self) -> Result<()> {
        let mut names = HashSet::new();
        for def in self.linked_notes.iter() {
            if !is_link_name(&def.name) {
                bail!("the link {} has the name {:?}: use letters, digits, - and _", def.id, def.name);
            }
            if !names.insert(def.name.to_lowercase()) {
                bail!("two links have the name {}", def.name);
            }
        }
        for clip in self.all_parts().flat_map(|part| clips_of(part)) {
            let Some(of) = def_of(clip) else { continue };
            let Some(def) = self.linked_notes.get(of) else {
                bail!("clip {} is linked to {of}, which the project does not have", clip.id);
            };
            if !matches!(clip.content, ClipContent::Midi { .. }) {
                bail!("clip {} is linked to {}, but only MIDI clips can be linked", clip.id, def.name);
            }
            if !def.equals(clip) {
                bail!("clip {} is linked to {}, but its notes differ from the link's", clip.id, def.name);
            }
        }
        Ok(())
    }
}

/// What a link name of a part from another project becomes here.
enum Given {
    /// The definition of this project of the same name and notes.
    Join(DefId<NotesDef>),
    /// The name of a new definition.
    Name(String),
}

/// `stem`, or `stem-2`, `stem-3`, ... : the first that is not in `taken`
/// (names in lower case).
fn free_name(stem: &str, taken: &HashSet<String>) -> String {
    let mut name = stem.to_string();
    let mut n = 2;
    while taken.contains(&name.to_lowercase()) {
        name = format!("{stem}-{n}");
        n += 1;
    }
    name
}

/// Letters, digits, `-` and `_`, and at least one of them.
fn is_link_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A project with one part of three clips: two instances of the link
    /// `riff`, and a plain copy of them. Built from the defaults, so that a
    /// new field of a part or a project does not change it.
    fn project() -> Project {
        let notes = json!([{ "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 100 }]);
        let clip = |id: u64| -> Arc<Clip> {
            let value = json!({ "id": id, "name": "riff", "start": id as f64 * 4.0, "length": 4.0,
                "muted": false, "content": { "kind": "midi", "notes": notes } });
            Arc::new(serde_json::from_value(value).expect("a clip"))
        };
        let mut part = Part::new(1);
        part.clips = vec![clip(2), clip(3), clip(4)].into();
        let mut p = Project::default();
        p.parts.push(Arc::new(part));
        let problems = p.link_by_names(&[(2, "riff".into()), (3, "riff".into())]);
        assert!(problems.is_empty(), "{problems:?}");
        p
    }

    fn pitches(p: &Project, clip: Id) -> Vec<u8> {
        match &p.clip(clip).expect("the clip").content {
            ClipContent::Midi { notes, .. } => notes.iter().map(|n| n.pitch).collect(),
            _ => Vec::new(),
        }
    }

    fn set_pitch(p: &mut Project, clip: Id, pitch: u8) {
        if let ClipContent::Midi { notes, .. } = &mut p.clip_mut(clip).expect("the clip").content {
            notes[0].pitch = pitch;
        }
    }

    #[test]
    fn an_edit_of_one_instance_changes_the_definition_and_each_instance() {
        let mut p = project();
        let links = Links::before(&p);
        set_pitch(&mut p, 3, 62);
        links.settle(&mut p);
        assert_eq!((pitches(&p, 2), pitches(&p, 3), pitches(&p, 4)), (vec![62], vec![62], vec![60]));
        let def = p.linked_notes.iter().next().expect("the definition");
        assert_eq!(def.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), [62]);
    }

    #[test]
    fn an_edit_of_the_definition_changes_each_instance_and_a_definition_of_no_instance_goes() {
        let mut p = project();
        let links = Links::before(&p);
        let mut def = (**p.linked_notes.iter().next().expect("the definition")).clone();
        def.notes[0].pitch = 64;
        p.linked_notes.replace(def);
        links.settle(&mut p);
        assert_eq!((pitches(&p, 2), pitches(&p, 3)), (vec![64], vec![64]));
        let links = Links::before(&p);
        for id in [2, 3] {
            p.clip_mut(id).expect("the clip").link = None;
        }
        links.settle(&mut p);
        assert!(p.linked_notes.is_empty(), "no clip links the definition");
    }

    #[test]
    fn a_clip_that_names_a_link_of_other_notes_plays_the_links_and_says_so() {
        let mut p = project();
        set_pitch(&mut p, 4, 67);
        p.linked_notes = Defs::default();
        let problems = p.link_by_names(&[(2, "riff".into()), (4, "riff".into())]);
        assert_eq!(problems, ["clip riff had other notes than the link riff: it plays those of the link"]);
        assert_eq!(pitches(&p, 4), [60]);
    }

    /// A clip from another project that names `riff` joins the definition
    /// `riff` when it holds its notes, and else keeps its notes in a link
    /// of a new name.
    #[test]
    fn a_link_name_from_another_project_joins_the_definition_of_the_same_notes_or_takes_a_new_name() {
        for (pitch, link, plays) in [(60, "riff", 60), (67, "riff-2", 67)] {
            let mut p = project();
            set_pitch(&mut p, 4, pitch);
            let problems = p.link_imported(&[(4, "riff".into())]);
            assert!(problems.is_empty(), "{problems:?}");
            let clip = p.clip(4).expect("the clip");
            assert_eq!(p.link_name(clip), Some(link), "the link of a clip of pitch {pitch}");
            assert_eq!(pitches(&p, 4), [plays], "the clip of pitch {pitch} keeps its notes");
            p.validate().expect("a valid project");
        }
    }

    /// A clip that names a definition that the project does not have, a
    /// linked clip whose notes differ from its definition, and a link name
    /// that cannot be a file name are refused.
    #[test]
    fn validate_refuses_a_link_to_no_definition_or_to_other_notes() {
        let mut p = project();
        p.clip_mut(4).expect("the clip").link = Some(Linked::new(DefId::new(999)));
        let error = format!("{:#}", p.validate().expect_err("refused"));
        assert_eq!(error, "clip 4 is linked to 999, which the project does not have");
        let mut p = project();
        set_pitch(&mut p, 3, 62);
        let error = format!("{:#}", p.validate().expect_err("refused"));
        assert!(error.contains("clip 3 is linked to riff, but its notes differ"), "{error}");
        let mut p = project();
        let mut def = (**p.linked_notes.iter().next().expect("the definition")).clone();
        def.name = "a b".into();
        p.linked_notes.replace(def);
        assert!(p.validate().is_err());
    }
}
