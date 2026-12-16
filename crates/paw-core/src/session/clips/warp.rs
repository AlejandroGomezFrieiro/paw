//! The warp markers of an audio clip: each pins a moment of the clip's file
//! to a beat of the song.

use std::sync::Arc;

use anyhow::{Result, bail};

use crate::model::{Clip, ClipContent, Id, WarpMarker};
use crate::session::Session;
use crate::session::stretching::not_audio;
use crate::warp;

impl Session {
    /// Put a warp marker on audio clip `id` at `beat`, pinning the moment of
    /// its file that plays there; nothing moves. Returns its index among
    /// the clip's markers (one already there is found again).
    pub(crate) fn warp_add(&mut self, id: Id, beat: f64) -> Result<usize> {
        let clip = self.audio_clip_ref(id)?;
        if !beat.is_finite() || beat < clip.start - 1e-9 || beat > clip.start + clip.length + 1e-9 {
            bail!("a warp marker goes inside its clip");
        }
        let map = self.doc.project.tempo_map().clone();
        let source = warp::source_at(&clip, &map, beat);
        if source < 0.0 {
            bail!("the clip plays nothing of its file there");
        }
        if let Some(i) = clip.warp.iter().position(|m| (m.source - source).abs() < 1e-6) {
            return Ok(i);
        }
        let target = warp::Warp::new(
            clip.warp.iter().map(|m| (m.source, m.target)).collect(),
            1.0,
            1.0,
        )
        .forward(source);
        let index = clip.warp.partition_point(|m| m.source < source);
        self.doc.edit(|p| {
            let c = p.clip_in(id)?;
            c.warp.insert(index, WarpMarker { source, target });
            Ok(())
        })?;
        Ok(index)
    }

    /// Move warp marker `index` of clip `id` to play at `beat`, stretching
    /// the sound between it and its neighbours and nowhere else: the clip's
    /// start and end are pinned with markers of their own when no marker is
    /// between them and it. It goes no further than a stretch of a quarter
    /// to four times on either side allows. Returns its index, which
    /// pinning may have changed.
    #[expect(clippy::float_cmp, reason = "the marker that moved is found again by the exact source that it was given")]
    pub(crate) fn warp_move(&mut self, id: Id, index: usize, beat: f64) -> Result<usize> {
        let clip = self.audio_clip_ref(id)?;
        let Some(&marker) = clip.warp.get(index) else {
            bail!("clip {id} has no warp marker {}", index + 1);
        };
        if !beat.is_finite() {
            bail!("a beat is a number");
        }
        let map = self.doc.project.tempo_map().clone();
        let Some(&ClipContent::Audio { offset, .. }) = clip.playable() else {
            unreachable!("an audio clip")
        };
        let end = warp::source_at(&clip, &map, clip.start + clip.length);
        let mut markers = clip.warp.clone();
        let unstretched = warp::Warp::new(markers.iter().map(|m| (m.source, m.target)).collect(), 1.0, 1.0);
        let pin = |markers: &mut Vec<WarpMarker>, source: f64| {
            let at = markers.partition_point(|m| m.source < source);
            markers.insert(
                at,
                WarpMarker {
                    source,
                    target: unstretched.forward(source),
                },
            );
        };
        if offset < marker.source - 1e-6 && !markers.iter().any(|m| m.source >= offset - 1e-9 && m.source < marker.source) {
            pin(&mut markers, offset);
        }
        if end > marker.source + 1e-6 && !markers.iter().any(|m| m.source > marker.source && m.source <= end + 1e-9) {
            pin(&mut markers, end);
        }
        let index = markers
            .iter()
            .position(|m| m.source == marker.source)
            .expect("the marker moved is there");
        let pinned = Clip {
            warp: markers.clone(),
            ..(*clip).clone()
        };
        let (lo, hi) = warp::target_range(&markers, index, clip.stretch.0);
        let target = warp::target_for(&pinned, &map, beat).clamp(lo, hi);
        markers[index].target = target;
        self.doc.edit(|p| {
            p.clip_in(id)?.warp = markers;
            Ok(())
        })?;
        Ok(index)
    }

    /// Take warp marker `index` off clip `id`: the sound between its
    /// neighbours is stretched evenly again.
    pub(crate) fn warp_remove(&mut self, id: Id, index: usize) -> Result<()> {
        let clip = self.audio_clip_ref(id)?;
        if index >= clip.warp.len() {
            bail!("clip {id} has no warp marker {}", index + 1);
        }
        self.doc.edit(|p| {
            p.clip_in(id)?.warp.remove(index);
            Ok(())
        })
    }

    fn audio_clip_ref(&self, id: Id) -> Result<Arc<Clip>> {
        let clip = super::clip_of(&self.doc.project, id)?;
        if !matches!(clip.playable(), Some(ClipContent::Audio { .. })) {
            return Err(not_audio(clip, "have warp markers"));
        }
        Ok(clip.clone())
    }
}
