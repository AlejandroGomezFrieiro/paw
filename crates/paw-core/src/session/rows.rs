//! The rows of the views: what a view draws of a stretch of time, as small
//! values for each frame, without whole clips or parts (`arrange_rows`).

use std::cell::RefCell;
use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap, FxHasher};

use crate::model::NestId;

use super::*;

/// A part's row of the arrange view between two beats: the fields of the
/// part that its head and its color need, and a stamp of its clips there.
/// The view keeps the cells of a row while its stamp is the same, and
/// reads the clips of a row (`clip_list`) only to draw it.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "ArrangeRow")]
pub(crate) struct ArrangeRow<'a> {
    part: Id,
    /// A number that changes when a clip comes into the stretch or goes
    /// out of it, or when a clip there changes in a field that
    /// `clip_list` gives.
    stamp: u64,
    color: Option<&'a str>,
    master: bool,
    /// The place of the part among all parts, from 1, as `part_get` gives it.
    index: Option<usize>,
    armed: bool,
    /// True when the part has an audio input.
    input: bool,
}

/// A writer that only adds the bytes to a hash.
struct HashWriter<'a>(&'a mut FxHasher);

impl std::io::Write for HashWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Whether `clip_list` tells of a clip more than the clip holds: a clip
/// that plays a sound (its file is there or not, how its stretch is made,
/// and the tempo that bends it: an audio clip, or a clip of an extension's
/// kind with a sound) or a MIDI clip that reads a clip file.
fn reads_file(clip: &Clip) -> bool {
    !matches!(clip.content, ClipContent::Midi { .. } | ClipContent::Nest { .. }) || clip.source.is_some()
}

/// The hash of each clip of each row that the last `arrange_rows` gave, by
/// part, with the clip it was made from. The project changes a clip that
/// is shared through `Arc::make_mut`, which makes a new `Arc`, and the kept
/// `Arc` keeps its address from being used again: the same `Arc` is the
/// same clip.
#[derive(Default)]
pub(super) struct RowHashes(RefCell<FxHashMap<Id, Vec<ClipHash>>>);

/// A clip and its hash as `clip_list` gives it.
type ClipHash = (Arc<Clip>, u64);

impl Session {
    /// The hash of `clip` of `part` as `clip_list` gives it.
    fn clip_hash(&self, clip: &Clip, part: Id) -> Result<u64> {
        let mut hash = FxHasher::default();
        serde_json::to_writer(HashWriter(&mut hash), &self.listed_view(clip, part))?;
        Ok(hash.finish())
    }

    /// The stamp of the clips of `part` in the stretch `from` to `to`. A
    /// clip that `row_hashes` holds from the frame before gives its kept
    /// hash, unless it reads a file.
    fn row_stamp(&self, part: &Part, id: Id, from: f64, to: f64) -> Result<u64> {
        let mut kept = self.row_hashes.0.borrow_mut();
        let was = kept.remove(&id).unwrap_or_default();
        let mut now = Vec::new();
        let mut hash = FxHasher::default();
        for (i, clip) in Self::clips_in(part, Some((from, to))).into_iter().enumerate() {
            let same = was
                .get(i)
                .filter(|(old, _)| Arc::ptr_eq(old, clip))
                .or_else(|| was.iter().find(|(old, _)| Arc::ptr_eq(old, clip)))
                .map(|(_, h)| *h);
            let one = match same {
                Some(h) if !reads_file(clip) => h,
                _ => self.clip_hash(clip, id)?,
            };
            self.doc.project.link_name(clip).hash(&mut hash);
            one.hash(&mut hash);
            now.push((Arc::clone(clip), one));
        }
        kept.insert(id, now);
        Ok(hash.finish() >> 11)
    }

    /// The rows of `parts` in the arrange view between the beats `from`
    /// and `to`, in the order of `parts`. A row has the clips that overlap
    /// the stretch, in timeline order.
    pub(crate) fn arrange_rows(&self, parts: &[Id], from: f64, to: f64) -> Result<Vec<ArrangeRow<'_>>> {
        let project = &self.doc.project;
        self.row_hashes.0.borrow_mut().retain(|id, _| parts.contains(id));
        parts
            .iter()
            .map(|&id| {
                let part = project.part(id).with_context(|| format!("no part {id}"))?;
                Ok(ArrangeRow {
                    part: id,
                    stamp: self.row_stamp(part, id, from, to)?,
                    color: part.color.as_deref(),
                    master: id == project.master.id(),
                    index: project.parts.iter().position(|p| p.id() == id).map(|i| i + 1),
                    armed: part.armed(),
                    input: part.input().is_some(),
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
