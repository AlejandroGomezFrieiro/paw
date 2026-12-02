//! `paw.api`: what a frame of the screen reads while the song plays.

use schemars::JsonSchema;
use serde::Serialize;

functions! {
    /// What moves by itself while the song plays, read once for a frame: the
    /// transport (`playing`, `position`, `counting` and `take`, nil while
    /// nothing records) and the engine (`cpu`, `xruns` and `block`).
    fn live_frame(_, sh) -> LiveFrame {
        let session = sh.session.borrow();
        let (playing, position, counting, take) = session.playhead();
        let (cpu, xruns, block) = session.engine_load();
        Ok(LiveFrame { playing, position, counting, take, cpu, xruns, block })
    }
}

/// The values of one frame of what moves (`paw.api.live_frame`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct LiveFrame {
    pub playing: bool,
    pub position: f64,
    pub counting: u32,
    pub take: Option<u32>,
    pub cpu: f32,
    pub xruns: u32,
    pub block: u32,
}
