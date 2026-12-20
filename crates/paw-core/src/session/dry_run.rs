//! A dry run of the session: edits that are made, worded and then put back
//! (ADR 0235). While a run is open, no `flush` reaches the engine and no
//! undo step closes, so the engine and the undo tree never see its edits.
//! The end does not put back the counter of new ids (`next_id`) or the
//! revisions of the parts that the painters read: a run uses ids that no
//! later edit gets, and no revision changes, because no `flush` ran. A device that the run adds is
//! not loaded. A turn that ends with a run open closes it, with a warning.

use anyhow::{Result, bail};

use super::Session;
use super::step_words::StepWords;
use crate::document::DryMark;

/// The open dry run, if any: what its end puts back.
#[derive(Default)]
pub(crate) struct DryRun {
    open: Option<DryMark>,
}

/// What a dry run changed: its words, and what it deleted of the data
/// inside the parts (see [`StepWords::losses`]).
#[derive(Debug, Default, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub(crate) struct DryRunWords {
    /// Each change, in words: `removed Synth from Lead and its lane "synth cutoff" (12 points)`.
    pub changes: Vec<String>,
    /// Each lane and clip that the run deleted: `the lane "synth cutoff" (12 points)`.
    pub losses: Vec<String>,
}

impl Session {
    /// A dry run is open: the edits of now are put back at its end.
    pub(crate) fn dry_running(&self) -> bool {
        self.dry_run.open.is_some()
    }

    /// Open a dry run. A run is never inside another.
    pub(crate) fn dry_run_begin(&mut self) -> Result<()> {
        if self.dry_running() {
            bail!("a dry run is open already");
        }
        self.dry_run.open = Some(self.doc.dry_run_begin());
        Ok(())
    }

    /// Close the dry run: put the project back, and give what the run
    /// changed. With no run open, nothing changed.
    pub(crate) fn dry_run_end(&mut self) -> DryRunWords {
        let Some(mark) = self.dry_run.open.take() else { return DryRunWords::default() };
        let made = self.doc.dry_run_end(mark);
        DryRunWords { changes: StepWords::of(&self.doc.project, &made).phrases().to_vec(), losses: StepWords::losses(&self.doc.project, &made) }
    }

    /// Close a dry run that the turn left open, a bug of the code that
    /// opened it: the project is put back. True when one was open.
    pub(crate) fn dry_run_close_left(&mut self) -> bool {
        let open = self.dry_running();
        if open {
            self.dry_run_end();
        }
        open
    }

    /// Run `edit` in a dry run: its result, and what it changed.
    pub(crate) fn dry_run<R>(&mut self, edit: impl FnOnce(&mut Self) -> Result<R>) -> Result<(R, DryRunWords)> {
        self.dry_run_begin()?;
        let result = edit(self);
        let words = self.dry_run_end();
        Ok((result?, words))
    }
}
