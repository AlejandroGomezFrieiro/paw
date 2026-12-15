//! The sound files of the project as the session holds them.

use crate::clock::ScheduleTime;
use crate::media::Sources;
use crate::sync::AudioCache;

/// The decoded audio of the project's files, what each file is, and the
/// times when the session looks after them.
pub(crate) struct Sounds {
    /// The decoded audio that the engine plays, which `session/keep.rs`
    /// trims.
    pub(super) audio: AudioCache,
    /// What each of the project's files is: its hash, size and header
    /// (`media.json`), learned in the background (session/media.rs).
    pub(crate) sources: Sources,
    /// Checkpoints counted for [`Session::trim_audio_now_and_then`](super::Session::trim_audio_now_and_then).
    pub(super) trims: u32,
    /// When files played from the disk were last read ahead of the playhead.
    pub(super) read_ahead_at: ScheduleTime,
}

impl Sounds {
    /// No sound yet. `bakes` bakes run on threads at once.
    pub(crate) fn new(bakes: usize) -> Self {
        Self { audio: AudioCache::new(bakes), sources: Sources::default(), trims: 0, read_ahead_at: ScheduleTime::ZERO }
    }
}
