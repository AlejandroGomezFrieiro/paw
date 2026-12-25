//! The name of the sound file of a take, `<stem>-take<number>.wav`: how a
//! take is named, and which parts and lanes a file name can be from.

use serde::Serialize;

use crate::document::check_clip_part;
use crate::model::arm::Records;
use crate::model::{ClipLane, Id, LaneId, Part, Project};
use crate::session::folder::file_name;

/// The most bytes of a name in a file name. A disk takes 255 bytes, and
/// the number of the take and the words after it need the rest.
const LONGEST: usize = 200;

/// The lane that paw gives a part for its sound. A take of it has the name
/// of the part only.
const PLAIN_LANE: &str = "Audio";

fn shortened(name: &str) -> String {
    let mut safe = file_name(name);
    let mut end = safe.len().min(LONGEST);
    while !safe.is_char_boundary(end) {
        end -= 1;
    }
    safe.truncate(end);
    safe
}

/// The stem of the files of the takes of `lane` of `part`.
pub(super) fn take_stem(part: &Part, lane: &ClipLane) -> String {
    if lane.name == PLAIN_LANE { shortened(&part.name) } else { shortened(&lane.label(part)) }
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
    /// The audio lane that the file name tells. Nil when it tells only the
    /// name of a part with no lane for sound.
    pub(crate) lane: Option<LaneId>,
    /// The name of the part.
    pub(crate) name: String,
    /// `Part/Lane`, when the file name has the name of the lane.
    pub(crate) lane_label: Option<String>,
    /// The part is inside a subproject.
    pub(crate) nested: bool,
}

/// Each part, in the order of the project, whose takes get files with the
/// name of `file`. A part is there one time.
pub(crate) fn take_owners(project: &Project, file: &str) -> Vec<TakeOwner> {
    let Some(stem) = stem_in(file) else { return Vec::new() };
    let owner = |part: &Part| {
        check_clip_part(project, part.id()).ok()?;
        let lane = part
            .recording_lanes()
            .filter(|lane| lane.records() == Some(Records::Audio))
            .find(|lane| take_stem(part, lane) == stem);
        if lane.is_none() && shortened(&part.name) != stem {
            return None;
        }
        Some(TakeOwner {
            part: part.id(),
            lane: lane.map(|lane| lane.id),
            name: part.name.clone(),
            lane_label: lane.filter(|lane| lane.name != PLAIN_LANE).map(|lane| lane.label(part)),
            nested: part.nest.is_some(),
        })
    };
    project.parts.iter().filter_map(|part| owner(part)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Document, PartOpts};

    fn project(names: &[&str]) -> Document {
        let mut doc = Document::default();
        for name in names {
            doc.part_add(PartOpts { name: Some((*name).to_string()), ..PartOpts::default() }).unwrap();
        }
        doc
    }

    /// The stem that the writer makes of each name of a part is the stem
    /// that the reader finds in the file of its take.
    #[test]
    fn a_take_file_is_from_the_parts_whose_names_give_its_name() {
        let long = "é".repeat(150);
        let cut = format!("{}-take1.wav", "é".repeat(100));
        let rows: [(&[&str], &str, &[&str]); 13] = [
            (&["Lead Vox"], "Lead-Vox-take1.wav", &["Lead Vox"]),
            (&["Voz Ñandú"], "Voz-Ñandú-take12.wav", &["Voz Ñandú"]),
            (&["AC/DC"], "AC-DC-take1.wav", &["AC/DC"]),
            (&["???"], "----take1.wav", &["???"]),
            (&["..."], "unnamed-take1.wav", &["..."]),
            (&[&long], &cut, &[&long]),
            (&["Lead Vox", "Lead-Vox"], "Lead-Vox-take1-2.wav", &["Lead Vox", "Lead-Vox"]),
            (&["Solo-take1", "Solo"], "Solo-take1-take2.wav", &["Solo-take1"]),
            (&["Lead Vox"], "Lead-Vox-take1-recovered.wav", &["Lead Vox"]),
            (&["Lead Vox"], "Lead-Vox-take1-2-recovered-3.wav", &["Lead Vox"]),
            (&["Lead Vox"], "Lead-Vox-recovered.wav", &[]),
            (&["Lead Vox"], "Lead-Vox-takes.wav", &[]),
            (&["Voice"], "Lead-Vox-take1.wav", &[]),
        ];
        for (names, file, want) in rows {
            let doc = project(names);
            let got: Vec<String> = take_owners(&doc.project, file).into_iter().map(|o| o.name).collect();
            assert_eq!(got, want, "{file} with the parts {names:?}");
        }
    }
}
