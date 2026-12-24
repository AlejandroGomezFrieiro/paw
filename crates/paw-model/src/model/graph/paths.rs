//! The paths that name the nodes of other parts in a text of a part graph
//! (ADR 0077): `@"Drums"` names the head of the part Drums, `@"Drums/Kick"`
//! the head of its child part Kick, `@"Bass#s1"` the first send of Bass,
//! `@"Bass#42"` the node 42 of Bass, and `@"Master"` the master of the root
//! part. The model keeps ids, and the texts keep paths, so a rename changes
//! the paths at the next save.

use std::collections::HashMap;
use std::fmt;

use super::routes::MAX_PRODUCERS;
use super::{MAX_LANE_STRIPS, MAX_SENDS, Made, lane_strip_id, made_of, midi_out_id, owner_of, producer_id, send_id};
use crate::model::ids::NodeId;
use crate::model::{Id, Project};

/// The local id of the MIDI output node of a part.
const MIDI_OUT: &str = "midi";

/// The names of the parts of one place, and how a path names each node.
#[derive(Debug, Default)]
pub struct PartPaths {
    names: HashMap<Id, String>,
    counts: HashMap<String, usize>,
    parents: HashMap<Id, Id>,
    /// The names of the lanes of each part, which a path can also name.
    lanes: HashMap<Id, Vec<String>>,
}

/// Why a path names no node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathError {
    /// No part and no lane has the path.
    Nothing(String),
    /// Two parts have the name of the path.
    TwoParts(String),
    /// A child part and a lane of the parent have the path.
    PartAndLane(String),
    /// The path names a lane of another part.
    Lane(String),
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nothing(path) => write!(f, "no part or lane \"{path}\""),
            Self::TwoParts(path) => write!(f, "two parts are called \"{path}\": write the id after the name, as @\"{path}#12\""),
            Self::PartAndLane(path) => write!(f, "\"{path}\" names a part and a lane: rename one of them"),
            Self::Lane(path) => write!(f, "\"{path}\" is a lane of another part, and a wire from it is not kept yet"),
        }
    }
}

impl PartPaths {
    /// The paths of each part of the project, of each place.
    pub fn of(project: &Project) -> Self {
        Self::from_parts(project.all_parts().map(|part| (part.id(), part.name.clone(), part.parent)))
    }

    /// The paths of the parts of the place of part `id`: the parts of its
    /// subproject, or of the song, and the root part of the place. A wire
    /// does not cross the edge of a subproject.
    pub fn of_place(project: &Project, id: Id) -> Self {
        let nest = project.part(id).and_then(|part| part.nest);
        let root = project.root_of(id);
        let parts = project.place_parts(nest).chain(project.part(root));
        let mut paths = Self::from_parts(parts.map(|part| (part.id(), part.name.clone(), part.parent)));
        for part in project.place_parts(nest) {
            paths.lanes.insert(part.id(), part.clip_lanes().map(|lane| lane.name.clone()).collect());
        }
        paths
    }

    /// The paths of the parts `parts`: each by its id, its name and its
    /// parent.
    pub fn from_parts(parts: impl IntoIterator<Item = (Id, String, Option<Id>)>) -> Self {
        let mut paths = Self::default();
        for (id, name, parent) in parts {
            *paths.counts.entry(name.clone()).or_default() += 1;
            paths.names.insert(id, name);
            if let Some(parent) = parent {
                paths.parents.insert(id, parent);
            }
        }
        paths
    }

    /// These paths for a text from when the parts `names` had the names
    /// given with their ids: a name there is the name of that part alone.
    #[must_use]
    pub fn renamed<'a>(&self, names: impl IntoIterator<Item = (Id, &'a str)>) -> Self {
        let was: HashMap<Id, &str> = names.into_iter().collect();
        let mut parts: HashMap<Id, String> = self.names.clone();
        parts.retain(|id, name| was.contains_key(id) || !was.values().any(|then| then == name));
        parts.extend(was.iter().map(|(id, name)| (*id, (*name).to_owned())));
        Self::from_parts(parts.into_iter().map(|(id, name)| (id, name, self.parents.get(&id).copied())))
    }

    /// The parts of these paths, in no order.
    pub fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.names.keys().copied()
    }

    /// The name of part `id`, if it is a part of these paths.
    pub fn name(&self, id: Id) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }

    /// Node `node` is a node of a part of these paths.
    pub fn knows(&self, node: NodeId) -> bool {
        self.names.contains_key(&owner_of(node))
    }

    /// The name `name` alone names one part in a path.
    pub fn names_alone(&self, name: &str) -> bool {
        self.counts.get(name) == Some(&1) && !name.contains('#') && !name.contains('/')
    }

    /// The path of node `node` of another part.
    pub fn path(&self, node: NodeId) -> String {
        let owner = owner_of(node);
        match self.names.get(&owner) {
            Some(name) if node.get() == owner && self.names_alone(name) => name.clone(),
            _ => self.path_with_id(node),
        }
    }

    /// The path of node `node` of another part with a local id, which a
    /// port can follow: `Name#s1`, `Name#12`.
    pub fn path_with_id(&self, node: NodeId) -> String {
        let owner = owner_of(node);
        let Some(name) = self.names.get(&owner) else {
            return format!("#{}", node.get());
        };
        match made_of(node) {
            Some(made) if self.names_alone(name) => format!("{name}#{}", made_word(made)),
            _ => format!("{name}#{}", node.get()),
        }
    }

    /// The node that path `path` names, and the port or parameter after
    /// its local id: `Bass#s1`, `Drums/Kick`, `Rhythm.gain` is not a path
    /// with a port (a port follows a local id only).
    ///
    /// # Errors
    ///
    /// A [`PathError`] for a path that names no node of a part, or two.
    pub fn node(&self, path: &str) -> Result<(NodeId, Option<String>), PathError> {
        let (path, port) = match path.rsplit_once('#') {
            Some((name, local)) => match local.split_once('.') {
                Some((local, port)) => (format!("{name}#{local}"), Some(port.to_owned())),
                None => (path.to_owned(), None),
            },
            None => (path.to_owned(), None),
        };
        self.node_of(&path).map(|node| (node, port))
    }

    fn node_of(&self, path: &str) -> Result<NodeId, PathError> {
        let (name, local) = match path.rsplit_once('#') {
            Some((name, local)) if local_word(local).is_some() => (name, Some(local)),
            _ => (path, None),
        };
        if let Some(number) = local.and_then(|local| local.parse::<u64>().ok()) {
            let node = NodeId::new(number);
            return match self.names.get(&owner_of(node)) {
                Some(owner) if owner == name => Ok(node),
                _ => Err(PathError::Nothing(path.to_owned())),
            };
        }
        let owner = self.part(name)?;
        Ok(match local.and_then(local_word) {
            Some(Local::Made(Made::Send(index))) => send_id(owner, index),
            Some(Local::Made(Made::MidiOut)) => midi_out_id(owner),
            Some(Local::Made(Made::Producer(index))) => producer_id(owner, index),
            Some(Local::Made(Made::LaneStrip(index))) => lane_strip_id(owner, index),
            _ => NodeId::new(owner),
        })
    }

    /// The part that `name` names: a name of one part, or the names of a
    /// part and its ancestors with `/` between them.
    fn part(&self, name: &str) -> Result<Id, PathError> {
        let mut by_name = self.names.iter().filter(|(_, n)| n.as_str() == name).map(|(id, _)| *id);
        if let Some(found) = by_name.next() {
            return match by_name.next() {
                Some(_) => Err(PathError::TwoParts(name.to_owned())),
                None => Ok(found),
            };
        }
        let Some((parent, child)) = name.rsplit_once('/') else {
            return Err(PathError::Nothing(name.to_owned()));
        };
        let parent = self.part(parent).map_err(|_| PathError::Nothing(name.to_owned()))?;
        let mut children = self
            .names
            .iter()
            .filter(|(id, n)| n.as_str() == child && self.parents.get(id) == Some(&parent))
            .map(|(id, _)| *id);
        let lane = self.lanes.get(&parent).is_some_and(|lanes| lanes.iter().any(|lane| lane == child));
        match (children.next(), children.next(), lane) {
            (Some(_), _, true) => Err(PathError::PartAndLane(name.to_owned())),
            (Some(_), Some(_), false) => Err(PathError::TwoParts(name.to_owned())),
            (Some(found), None, false) => Ok(found),
            (None, _, true) => Err(PathError::Lane(name.to_owned())),
            (None, _, false) => Err(PathError::Nothing(name.to_owned())),
        }
    }
}

/// What a local id of a text names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Local {
    Made(Made),
    Number(u64),
}

/// The local id of a made node: `s1` for the first send, `midi`.
pub fn made_word(made: Made) -> String {
    match made {
        Made::Send(index) => format!("s{}", index + 1),
        Made::MidiOut => MIDI_OUT.to_owned(),
        Made::Producer(index) => format!("p{}", index + 1),
        Made::LaneStrip(index) => format!("l{}", index + 1),
    }
}

/// What the local id `word` names.
pub fn local_word(word: &str) -> Option<Local> {
    if word == MIDI_OUT {
        return Some(Local::Made(Made::MidiOut));
    }
    if let Some(place) = word.strip_prefix('s') {
        let place: usize = place.parse().ok()?;
        return place.checked_sub(1).filter(|index| *index < MAX_SENDS).map(|index| Local::Made(Made::Send(index)));
    }
    if let Some(place) = word.strip_prefix('p') {
        let place: usize = place.parse().ok()?;
        return place.checked_sub(1).filter(|index| *index < MAX_PRODUCERS).map(|index| Local::Made(Made::Producer(index)));
    }
    if let Some(place) = word.strip_prefix('l') {
        let place: usize = place.parse().ok()?;
        return place.checked_sub(1).filter(|index| *index < MAX_LANE_STRIPS).map(|index| Local::Made(Made::LaneStrip(index)));
    }
    word.parse().ok().map(Local::Number)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> PartPaths {
        let mut paths = PartPaths::from_parts([
            (0, "Master".to_owned(), None),
            (3, "Drums".to_owned(), None),
            (4, "Kick".to_owned(), Some(3)),
            (5, "Bass".to_owned(), None),
            (6, "Pad".to_owned(), None),
            (7, "Pad".to_owned(), None),
        ]);
        paths.lanes.insert(5, vec!["Notes".to_owned()]);
        paths.lanes.insert(3, vec!["Kick".to_owned(), "Loop".to_owned()]);
        paths
    }

    /// The node and the port that a path names, or why it names none.
    type Found = Result<(u64, Option<String>), String>;

    #[test]
    fn each_row_of_the_table_of_paths_names_its_node_or_says_why_not() {
        let paths = paths();
        let node = |path: &str| paths.node(path).map(|(node, port)| (node.get(), port)).map_err(|e| e.to_string());
        let cases: [(&str, Found); 10] = [
            ("Drums", Ok((3, None))),
            ("Master", Ok((0, None))),
            ("Bass#s1", Ok((send_id(5, 0).get(), None))),
            ("Bass#5", Ok((5, None))),
            ("Bass#s2.pre", Ok((send_id(5, 1).get(), Some("pre".into())))),
            ("Drumz", Err("no part or lane \"Drumz\"".into())),
            ("Pad", Err("two parts are called \"Pad\": write the id after the name, as @\"Pad#12\"".into())),
            ("Pad#7", Ok((7, None))),
            ("Drums/Kick", Err("\"Drums/Kick\" names a part and a lane: rename one of them".into())),
            ("Drums/Loop", Err("\"Drums/Loop\" is a lane of another part, and a wire from it is not kept yet".into())),
        ];
        for (path, want) in cases {
            assert_eq!(node(path), want, "the path {path}");
        }
    }

    #[test]
    fn a_child_path_names_the_child_part_when_the_parent_has_no_lane_of_its_name() {
        let mut paths = paths();
        paths.lanes.insert(3, Vec::new());
        assert_eq!(paths.node("Drums/Kick").map(|(node, _)| node.get()), Ok(4));
        assert_eq!(paths.node("Bass#6").map(|(node, _)| node.get()), Err(PathError::Nothing("Bass#6".into())), "node 6 is of Pad");
    }
}
