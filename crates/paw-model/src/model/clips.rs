//! A part's clips, kept in runs that copies of the part share
//! ([`Runs`]). A part of 5000 clips costs a pointer for each run, not for
//! each clip, when an edit of one clip copies the part.

use std::mem::size_of;
use std::sync::Arc;

use super::Clip;
use super::runs::Runs;

/// How many clips a run is made with.
const RUN: usize = 32;

pub type Clips = Runs<Arc<Clip>, RUN>;

impl Clips {
    /// About how many bytes the list of runs holds, and the clips that
    /// `before` does not share.
    pub fn weight_over(&self, before: Option<&Clips>) -> usize {
        let fresh = match before {
            Some(before) => self.changed(before).1.len(),
            None => self.len(),
        };
        self.list_weight() + fresh * size_of::<Arc<Clip>>()
    }
}
