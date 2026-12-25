//! The name of the sound file of a take, `<stem>-take<number>.wav`: how a
//! take is named, and which parts and lanes a file name can be from.

use serde::Serialize;

use crate::document::check_clip_part;
use crate::model::arm::Records;
use crate::model::{ClipLane, Id, LaneId, Part, Project};
use crate::session::folder::file_name;

/// The most bytes of a name in a file name that paw makes. A disk takes
/// 255 bytes, and the number of the take and the words after it need the
/// rest.
const LONGEST: usize = 200;

/// The lane that paw gives a part for its sound. A take of it has the name
/// of the part only.
const PLAIN_LANE: &str = "Audio";

fn cut(mut name: String, most: usize) -> String {
    let mut end = name.len().min(most);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name.truncate(end);
    name
}

/// The stem of the takes of `lane` of `part`, with no limit on its length.
fn whole_stem(part: &Part, lane: &ClipLane) -> String {
    if lane.name == PLAIN_LANE { file_name(&part.name) } else { file_name(&lane.label(part)) }
}

/// The stem of the files of the takes of `lane` of `part`. A long name is
/// cut before the name of the lane, so that two lanes keep two stems.
pub(super) fn take_stem(part: &Part, lane: &ClipLane) -> String {
    let whole = whole_stem(part, lane);
    if whole.len() <= LONGEST || lane.name == PLAIN_LANE {
        return cut(whole, LONGEST);
    }
    let tail = file_name(&format!("x/{}", lane.name)).split_off(1);
    let head = whole.strip_suffix(&tail).unwrap_or(&whole).to_string();
    cut(cut(head, LONGEST.saturating_sub(tail.len())) + &tail, LONGEST)
}

/// The stem in the name of a take file. After the number of the take, a
/// name can have the number of a second file and the word of a copy.
fn stem_in(file: &str) -> Option<&str> {
    let (stem, rest) = file.strip_suffix(".wav")?.rsplit_once("-take")?;
    let number = |word: &str| !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit());
    let mut words = rest.split('-');
    let take = words.next().is_some_and(number);
    (take && words.all(|word| number(word) || word == "recovered")).then_some(stem)
}

/// A part that can have recorded a take file.
#[derive(Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub(crate) struct TakeOwner {
    pub(crate) part: Id,
    /// The audio lane whose takes get a file of this name. Nil when no
    /// audio lane does, and only the name of the part gives the file name.
    pub(crate) lane: Option<LaneId>,
    /// The name of the part.
    pub(crate) name: String,
    /// `Part/Lane`, when the file name has the name of the lane.
    pub(crate) lane_label: Option<String>,
    /// The name of the subproject that the part is inside. Nil for a part
    /// of the song.
    pub(crate) subproject: Option<String>,
    /// The place of the part among the parts of the song, or of its
    /// subproject, from 1, as `:t3` counts.
    pub(crate) number: usize,
}

/// Who can have recorded `file`: each audio lane whose takes get files
/// with that name, then each other part whose name gives the name. Each
/// group is in the order of the project. A master is never one.
pub(crate) fn take_owners(project: &Project, file: &str) -> Vec<TakeOwner> {
    let Some(stem) = stem_in(file) else { return Vec::new() };
    let owner = |part: &Part, number: usize, lane: Option<&ClipLane>| TakeOwner {
        part: part.id(),
        lane: lane.map(|lane| lane.id),
        name: part.name.clone(),
        lane_label: lane.filter(|lane| lane.name != PLAIN_LANE).map(|lane| lane.label(part)),
        subproject: part.nest.and_then(|nest| project.nests.get(&nest)).map(|nest| nest.name.clone()),
        number,
    };
    let mut by_lane = Vec::new();
    let mut by_name = Vec::new();
    for part in project.parts.iter().filter(|part| check_clip_part(project, part.id()).is_ok()) {
        let Some(at) = project.place_parts(part.nest).position(|other| other.id() == part.id()) else { continue };
        let before = by_lane.len();
        let lanes = part.recording_lanes().filter(|lane| lane.records() == Some(Records::Audio));
        by_lane.extend(
            lanes.filter(|lane| take_stem(part, lane) == stem || whole_stem(part, lane) == stem).map(|lane| owner(part, at + 1, Some(lane))),
        );
        let whole = file_name(&part.name);
        if by_lane.len() == before && (whole == stem || cut(whole, LONGEST) == stem) {
            by_name.push(owner(part, at + 1, None));
        }
    }
    by_lane.append(&mut by_name);
    by_lane
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TakeId;
    use crate::session::{Document, NestOpts, PartOpts};

    /// A project with a part for each of `parts`: its name, then the name
    /// of each of its lanes for sound, with `|` between them.
    fn project(parts: &[&str]) -> Document {
        let mut doc = Document::default();
        for spec in parts {
            let mut words = spec.split('|');
            let name = words.next().map(str::to_string);
            let id = doc.part_add(PartOpts { name, ..PartOpts::default() }).unwrap();
            for (n, lane_name) in words.enumerate() {
                let number = 1000 + 2 * (id * 10 + n as u64);
                let mut lane = ClipLane::new(LaneId::new(number), TakeId::new(number + 1), Records::Audio.kind());
                lane.name = lane_name.to_string();
                doc.project.part_mut(id).unwrap().add_clip_lane(lane);
            }
        }
        doc
    }

    /// The number and the name, or `Part/Lane`, of each owner of `file`.
    fn owners(parts: &[&str], file: &str) -> Vec<String> {
        let doc = project(parts);
        let found = take_owners(&doc.project, file).into_iter();
        found.map(|o| format!("{} {}", o.number, o.lane_label.unwrap_or(o.name))).collect()
    }

    /// The stem that the writer makes of each name of a part is the stem
    /// that the reader finds in the file of its take.
    #[test]
    fn a_take_file_is_from_the_parts_whose_names_give_its_name() {
        let long = "é".repeat(150);
        let cut_file = format!("{}-take1.wav", "é".repeat(100));
        let uncut = "a".repeat(210);
        let uncut_file = format!("{uncut}-take1.wav");
        let uncut_lane_file = format!("{uncut}-Overhead-take1.wav");
        let uncut_owner = format!("1 {uncut}");
        let uncut_lane_owner = format!("1 {uncut}/Overhead");
        let uncut_spec = format!("{uncut}|Audio|Overhead");
        let long_spec = format!("{long}|Audio|Overhead");
        let long_lane_file = format!("{}-Overhead-take1.wav", "é".repeat(95));
        let long_owner = format!("1 {long}");
        let long_lane_owner = format!("1 {long}/Overhead");
        let rows: [(&[&str], &str, &[&str]); 21] = [
            (&["Lead Vox"], "Lead-Vox-take1.wav", &["1 Lead Vox"]),
            (&["Voz Ñandú"], "Voz-Ñandú-take12.wav", &["1 Voz Ñandú"]),
            (&["AC/DC"], "AC-DC-take1.wav", &["1 AC/DC"]),
            (&["???"], "----take1.wav", &["1 ???"]),
            (&["..."], "unnamed-take1.wav", &["1 ..."]),
            (&[&long], &cut_file, &[&long_owner]),
            (&["Lead Vox", "Lead-Vox"], "Lead-Vox-take1-2.wav", &["1 Lead Vox", "2 Lead-Vox"]),
            (&["Solo-take1", "Solo"], "Solo-take1-take2.wav", &["1 Solo-take1"]),
            (&["Lead Vox"], "Lead-Vox-take1-recovered.wav", &["1 Lead Vox"]),
            (&["Lead Vox"], "Lead-Vox-take1-2-recovered-3.wav", &["1 Lead Vox"]),
            (&["Lead Vox"], "Lead-Vox-recovered.wav", &[]),
            (&["Lead Vox"], "Lead-Vox-takes.wav", &[]),
            (&["Voice"], "Lead-Vox-take1.wav", &[]),
            (&["Keys", "Keys|Audio"], "Keys-take1.wav", &["2 Keys", "1 Keys"]),
            (&["Keys", "Keys"], "Keys-take1.wav", &["1 Keys", "2 Keys"]),
            (&["Drums|Mic 1|Mic-1"], "Drums-Mic-1-take1.wav", &["1 Drums/Mic 1", "1 Drums/Mic-1"]),
            (&[&uncut_spec], &uncut_file, &[&uncut_owner]),
            (&[&uncut_spec], &uncut_lane_file, &[&uncut_lane_owner]),
            (&[&uncut], &uncut_file, &[&uncut_owner]),
            (&[&long_spec], &cut_file, &[&long_owner]),
            (&[&long_spec], &long_lane_file, &[&long_lane_owner]),
        ];
        for (parts, file, want) in rows {
            assert_eq!(owners(parts, file), want, "{file} with the parts {parts:?}");
        }
    }

    #[test]
    fn a_part_of_a_subproject_has_its_number_there_and_no_master_is_an_owner() {
        let mut doc = project(&["Intro", "Pad"]);
        let nest = doc.nest_add(NestOpts { name: Some("Ballad".into()), ..NestOpts::default() }).unwrap();
        doc.part_add(PartOpts { name: Some("Pad".into()), nest: Some(nest), ..PartOpts::default() }).unwrap();
        let found: Vec<_> = take_owners(&doc.project, "Pad-take1.wav").into_iter().map(|o| (o.number, o.subproject)).collect();
        assert_eq!(found, [(2, None), (1, Some("Ballad".to_string()))], "the number and the place of each Pad");
        let master = doc.project.nests[&nest].master;
        let name = doc.project.part(master).unwrap().name.clone();
        assert_eq!(take_owners(&doc.project, &format!("{}-take1.wav", file_name(&name))), [], "the master {name}");
    }
}
