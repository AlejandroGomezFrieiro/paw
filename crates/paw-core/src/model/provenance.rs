//! The provenance of a derived take: how a producer made it, and from what
//! (ADR 0025; the record is on a take of a clip, [`super::takes::ClipTake`]).
//!
//! A derived take keeps what its producer made and is never edited
//! (ADR 0074). Its freshness is computed and never stored: the take is
//! stale when the hash of its inputs now differs from the hash that the
//! record keeps, and absent when no producer of its kind is defined. So a
//! merge of files or a missing extension never leaves a wrong mark in a
//! file.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Result, bail};
use paw_types::kinds::{KindId, ProducerFamily, Version};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Clip, ClipContent, Id, Part, Project};
use crate::media::SourceHash;

/// How a producer made a derived take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "TakeProvenance")]
pub(crate) struct Provenance {
    /// The kind of the producer (`paw.producers.define`).
    #[schemars(with = "String")]
    pub(crate) producer: KindId<ProducerFamily>,
    /// The version of the producer that made the take, from 1.
    #[serde(default)]
    #[schemars(with = "u32")]
    pub(crate) version: Version,
    /// The values that the producer was given, as it reads them.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    #[schemars(extend("x-teal" = "Meta"))]
    pub(crate) params: Map<String, Value>,
    /// The clips whose content the producer read, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) inputs: Vec<Id>,
    /// The hash of the content of the inputs when the producer read them
    /// ([`inputs_hash`]): `b3:` and 64 hexadecimal digits.
    #[schemars(with = "String")]
    pub(crate) source: SourceHash,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) seed: Option<u64>,
}

/// Whether a derived take is what its producer makes now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "TakeFreshness")]
pub(crate) enum Freshness {
    /// The inputs have the hash that the producer read.
    Fresh,
    /// An input changed or is gone since the producer read it.
    Stale,
    /// No producer of the kind is defined: the take keeps and plays what
    /// it holds (`ProducerFamily::ABSENT` is `Keep`).
    Absent,
}

impl Provenance {
    /// The freshness of the take in `project`, where `defined` tells if a
    /// producer of its kind is defined. An absent producer comes first: no
    /// one can make the take again.
    pub(crate) fn freshness(&self, project: &Project, defined: bool) -> Freshness {
        if !defined {
            Freshness::Absent
        } else if inputs_hash(project, &self.inputs) == Some(self.source) {
            Freshness::Fresh
        } else {
            Freshness::Stale
        }
    }
}

/// The hash of the content of the clips `inputs` of `project`, in order:
/// what [`Provenance::source`] keeps. `None` when a clip is not there.
pub(crate) fn inputs_hash(project: &Project, inputs: &[Id]) -> Option<SourceHash> {
    let mut hasher = blake3::Hasher::new();
    for id in inputs {
        hash_content(&mut hasher, &project.clip(*id)?.content);
    }
    Some(hasher.finalize().into())
}

/// Add what a content plays to `hasher`. The id of a note is left out: a
/// load or a copy gives new ids to the same notes.
pub(crate) fn hash_content(hasher: &mut blake3::Hasher, content: &ClipContent) {
    hasher.update(content.kind().as_bytes());
    hasher.update(&[0]);
    match content {
        ClipContent::Midi { notes, controls } => {
            hasher.update(&(notes.len() as u64).to_le_bytes());
            for note in notes {
                hasher.update(&note.start.to_bits().to_le_bytes());
                hasher.update(&note.length.to_bits().to_le_bytes());
                hasher.update(&[note.pitch, note.velocity.0]);
                let attr = serde_json::to_vec(&(note.attr, &note.lyric, &note.meta)).unwrap_or_default();
                hasher.update(&(attr.len() as u64).to_le_bytes());
                hasher.update(&attr);
            }
            hasher.update(&serde_json::to_vec(controls).unwrap_or_default());
        }
        other => {
            hasher.update(&serde_json::to_vec(other).unwrap_or_default());
        }
    }
}

/// Whether two contents play the same: the same runs of notes, or the
/// same hash.
fn same_content(a: &ClipContent, b: &ClipContent) -> bool {
    if let (ClipContent::Midi { notes: x, controls: cx }, ClipContent::Midi { notes: y, controls: cy }) = (a, b)
        && x.same_runs(y)
        && cx == cy
    {
        return true;
    }
    let hash = |content: &ClipContent| {
        let mut hasher = blake3::Hasher::new();
        hash_content(&mut hasher, content);
        hasher.finalize()
    };
    hash(a) == hash(b)
}

/// The provenance of the take that `clip` plays, if a producer made it.
pub(crate) fn playing(clip: &Clip) -> Option<(&str, &Provenance)> {
    let takes = clip.takes.as_deref()?;
    let take = takes.list.get(takes.active)?;
    Some((&take.name, take.provenance.as_ref()?))
}

/// The refusal of an edit of the derived take `take` of clip `clip`.
pub(crate) fn refusal(clip: &Clip, take: &str, made: &Provenance) -> anyhow::Error {
    let clip = if clip.name.is_empty() { format!("clip {}", clip.id) } else { format!("clip {}", clip.name) };
    anyhow::anyhow!(
        "{clip} plays the derived take {take}, which the producer {} made: a derived take is kept, not edited. \
         Edit the clips that the producer read and derive it again, :lane.render makes a source take of it, \
         or :lane.detach cuts its provenance",
        made.producer
    )
}

/// Refuse an edit that changed `before` into `after` when it changed the
/// content of a derived take that a clip plays, from any caller: the clip
/// played the same derived take before, and plays other content now.
/// A move, a choice of another take, a new take and a removal are not
/// edits of the content. Only the parts that the edit changed are read.
pub(crate) fn refuse_kept_edits(before: &Project, after: &Project) -> Result<()> {
    let old_parts: HashMap<Id, &Arc<Part>> = before.all_parts().map(|p| (p.id, p)).collect();
    let changed = after.all_parts().filter(|p| old_parts.get(&p.id).is_none_or(|old| !Arc::ptr_eq(old, p)));
    for part in changed {
        for clip in part.clips.iter().chain(&part.cues) {
            let Some((take, made)) = playing(clip) else { continue };
            let Some(old) = before.clip(clip.id) else { continue };
            if Arc::ptr_eq(old, clip) || playing(old).is_none_or(|(_, was)| was != made) {
                continue;
            }
            if !same_content(&old.content, &clip.content) {
                bail!(refusal(clip, take, made));
            }
        }
    }
    Ok(())
}

/// The derived takes of `clip`: the provenance of each, and the content
/// that the take holds, as the clip would play it.
pub(crate) fn derived_contents(clip: &Clip) -> Result<Vec<(&Provenance, String, ClipContent)>> {
    let Some(takes) = clip.takes.as_deref() else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for (i, take) in takes.list.iter().enumerate() {
        if let Some(made) = &take.provenance {
            out.push((made, take.name.clone(), clip.take_content(i)?));
        }
    }
    Ok(out)
}

/// Refuse a list of takes for `clip` that gives a derived take of the clip
/// other content: each entry of `new` that keeps the provenance of a
/// derived take of the clip must hold the same content.
pub(crate) fn refuse_new_contents<'a>(
    clip: &Clip,
    new: impl IntoIterator<Item = (Option<&'a Provenance>, &'a ClipContent)>,
) -> Result<()> {
    let old = derived_contents(clip)?;
    for (made, content) in new {
        let Some(made) = made else { continue };
        if let Some((_, name, kept)) = old.iter().find(|(was, _, _)| *was == made)
            && !same_content(kept, content)
        {
            bail!(refusal(clip, name, made));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Note, Notes, Velocity};

    fn midi(pitches: &[u8]) -> ClipContent {
        let mut notes = Notes::new();
        notes.assign(
            pitches
                .iter()
                .enumerate()
                .map(|(i, &pitch)| Note {
                    start: i as f64,
                    length: 1.0,
                    pitch,
                    velocity: Velocity(100),
                    meta: Map::new(),
                    lyric: None,
                    id: 0,
                    attr: None,
                })
                .collect(),
        );
        ClipContent::Midi { notes, controls: Vec::new() }
    }

    #[test]
    fn a_record_reads_back_from_its_text_and_refuses_an_unknown_field() {
        let text = r#"{"producer":"voice.sing","version":2,"params":{"style":"soft"},"inputs":[4],"source":"b3:0000000000000000000000000000000000000000000000000000000000000000","seed":7}"#;
        let made: Provenance = serde_json::from_str(text).unwrap();
        assert_eq!(made.producer.as_str(), "voice.sing");
        assert_eq!((made.version.get(), made.inputs.clone(), made.seed), (2, vec![4], Some(7)), "the version, inputs and seed");
        assert_eq!(made.params.get("style"), Some(&Value::from("soft")), "the params");
        assert_eq!(serde_json::to_string(&made).unwrap(), text, "the same text back");
        let error = serde_json::from_str::<Provenance>(&text.replace("\"seed\"", "\"stamp\"")).unwrap_err();
        assert!(error.to_string().contains("unknown field `stamp`"), "{error}");
    }

    #[test]
    fn the_hash_of_notes_leaves_out_their_ids_and_sees_a_pitch() {
        let hash = |content: &ClipContent| {
            let mut hasher = blake3::Hasher::new();
            hash_content(&mut hasher, content);
            hasher.finalize()
        };
        let plain = midi(&[60, 62]);
        let mut named = midi(&[60, 62]);
        if let ClipContent::Midi { notes, .. } = &mut named {
            notes[0].id = 41;
        }
        assert_eq!(hash(&plain), hash(&named), "new ids, the same notes");
        assert_ne!(hash(&plain), hash(&midi(&[60, 63])), "another pitch");
        assert!(same_content(&plain, &named), "they play the same");
    }
}
