//! The rows of the views: what a view draws of a stretch of time, as small
//! values for each frame, without whole clips or parts (`arrange_rows`).

use std::hash::Hasher;

use crate::model::NestId;

use super::*;

/// A clip on a part's row of the arrange view: where it is and what it
/// is. `clip_get` gives its other fields.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "RowClip")]
pub(crate) struct RowClip<'a> {
    id: Id,
    start: f64,
    length: f64,
    name: &'a str,
    #[schemars(extend("x-teal" = "ClipKind"))]
    kind: &'a str,
    muted: bool,
}

/// A part's row of the arrange view between two beats: the fields of the
/// part that its head and its color need, and its clips there.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "ArrangeRow")]
pub(crate) struct ArrangeRow<'a> {
    part: Id,
    /// A number that changes when a clip of `clips` changes in a field
    /// that `clip_list` gives, or when a clip comes into the stretch or
    /// goes out of it.
    stamp: u64,
    color: Option<&'a str>,
    master: bool,
    /// The place of the part among all parts, from 1, as `part_get` gives it.
    index: Option<usize>,
    armed: bool,
    /// True when the part has an audio input.
    input: bool,
    clips: Vec<RowClip<'a>>,
}

/// A writer that only adds the bytes to a hash.
struct HashWriter<'a>(&'a mut std::collections::hash_map::DefaultHasher);

impl std::io::Write for HashWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Session {
    /// The rows of `parts` in the arrange view between the beats `from`
    /// and `to`, in the order of `parts`. A row has the clips that overlap
    /// the stretch, in timeline order.
    pub(crate) fn arrange_rows(&self, parts: &[Id], from: f64, to: f64) -> Result<Vec<ArrangeRow<'_>>> {
        let project = &self.doc.project;
        parts
            .iter()
            .map(|&id| {
                let part = project.part(id).with_context(|| format!("no part {id}"))?;
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                let mut clips = Vec::new();
                for clip in Self::clips_in(part, Some((from, to))) {
                    serde_json::to_writer(HashWriter(&mut hash), &self.listed_view(clip, id))?;
                    clips.push(RowClip {
                        id: clip.id,
                        start: clip.start,
                        length: clip.length,
                        name: &clip.name,
                        kind: clip.content.kind(),
                        muted: clip.muted,
                    });
                }
                Ok(ArrangeRow {
                    part: id,
                    stamp: hash.finish() >> 11,
                    color: part.color.as_deref(),
                    master: id == project.master.id(),
                    index: project.parts.iter().position(|p| p.id() == id).map(|i| i + 1),
                    armed: part.armed(),
                    input: part.input().is_some(),
                    clips,
                })
            })
            .collect()
    }

    /// The subproject that the first block on `part` plays whole (its
    /// mix, not one part of it), in timeline order, or `None`.
    pub(crate) fn nest_returned(&self, part: Id) -> Result<Option<NestId>> {
        let part = self.doc.project.part(part).with_context(|| format!("no part {part}"))?;
        Ok(part
            .clips
            .iter()
            .filter_map(|clip| match clip.content {
                ClipContent::Nest { nest, play: NestPlay::Master, .. } => Some((clip.start, nest)),
                _ => None,
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, nest)| nest))
    }
}
