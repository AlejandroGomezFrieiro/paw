//! Hearing something before choosing it, without the project or its undo
//! history keeping any trace: what the pickers do as their selection moves.
//!
//! Two things make that up. A trial is a stretch of edits that are made
//! and heard as any others, then either thrown away, the project put back
//! exactly as it was, or kept as one undo step: a preset tried on a device,
//! an instrument tried on a part. The preview is a sound file heard on
//! its own over everything else ([`paw_engine::preview`]), at a level of
//! its own, decoded in a job of the session so that a long file holds
//! nothing up.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::path::Path;
use std::sync::Arc;

use crate::doorbell::Woken;

use anyhow::{Result, bail};
use paw_engine::{AudioData, Msg, Preview};
use serde_json::Value;

mod listen;
pub(super) use listen::Audition;
use listen::Polled;

use super::Session;
use crate::clock::Agenda;
use crate::model::Id;

impl Session {
    // --- trials --------------------------------------------------------------

    /// Start a trial: edits from here on are made and heard, and
    /// [`trial_end`](Self::trial_end) keeps them as one undo step or puts
    /// the project back as it was. Edits made before it close their step.
    pub(crate) fn trial_begin(&mut self) -> Result<()> {
        if self.audition.in_trial() {
            bail!("a trial is under way already");
        }
        self.flush();
        self.checkpoint();
        self.audition.begin_trial();
        Ok(())
    }

    /// Whether a trial is under way.
    pub(crate) fn trial_active(&self) -> bool {
        self.audition.in_trial()
    }

    /// End the trial: keep its edits, which become the next undo step, or
    /// put the project back exactly as it was before it. True when there
    /// was one.
    pub(crate) fn trial_end(&mut self, keep: bool) -> bool {
        let Some(loaded) = self.audition.end_trial() else {
            return false;
        };
        if keep || !self.doc.undo.touched {
            return true;
        }
        // The step before holds the project as it was, but plugins keep
        // their state to themselves until asked: take what they hold now,
        // except where the trial loaded a preset.
        let mut back = self.doc.undo.checkpoint.clone();
        let before: std::collections::HashMap<Id, &Option<String>> = self
            .doc.undo.checkpoint
            .all_parts()
            .flat_map(|t| t.devices())
            .map(|d| (d.id, &d.state))
            .collect();
        for part in self.doc.project.all_parts() {
            for device in part.devices() {
                // Only what differs is copied, so that what did not change
                // is the same to the engine and left alone.
                if !loaded.contains(&device.id)
                    && before.get(&device.id).is_some_and(|s| **s != device.state)
                    && let Some(old) = back.device_mut(device.id)
                {
                    old.state = device.state.clone();
                }
            }
        }
        self.doc.project = back;
        self.files_there.forget();
        self.doc.undo.touched = false;
        self.doc.dirty = true;
        self.doc.undo.restoring = true;
        self.doc.undo.edits += 1;
        self.doc.undo.sweep = Default::default();
        self.doc.undo.history.clear_labels();
        true
    }

    /// A preset is about to be loaded into a device: during a trial its
    /// state before the first is the one to come back to.
    pub(super) fn trial_loads(&mut self, id: Id) -> bool {
        self.audition.trial_loads(id)
    }

    // --- the preview ---------------------------------------------------------

    /// Hear a sound file on its own, from its start, in place of whatever
    /// was heard. It is decoded apart; [`preview_view`](Self::preview_view)
    /// says when it plays.
    pub(crate) fn preview_play(&mut self, file: &Path) -> Result<()> {
        if !file.is_file() {
            bail!("{} is not a file", file.display());
        }
        self.preview_stop();
        let id = self.audition.next_id();
        let rate = self.engine.handle.sample_rate as u32;
        // A file the project plays is decoded already.
        match self.sounds.audio.playing(file, rate) {
            Some(data) => {
                let data = data.clone();
                self.preview_send(id, &data);
                self.audition.playing(file.to_path_buf(), id, data, self.clock.now);
            }
            None => {
                let (path, store) = (file.to_path_buf(), self.sounds.audio.store.clone());
                let read = self.jobs().submit(Woken::PREVIEW, "preview", move || AudioData::load_with(&path, store.as_ref()))?;
                self.audition.loading(file.to_path_buf(), id, read);
            }
        }
        Ok(())
    }

    /// Send `data` to the engine to hear it on its own as preview `id`.
    fn preview_send(&mut self, id: u32, data: &Arc<AudioData>) {
        data.advise(0.0, 4.0);
        let voice = Preview::new(data.clone(), self.engine.handle.sample_rate, self.audition.gain(), id);
        self.engine.handle.send(Msg::SetPreview(Some(Box::new(voice))));
    }

    /// Stop the sound file heard on its own, fading it out.
    pub(crate) fn preview_stop(&mut self) {
        if self.audition.stop() {
            self.engine.handle.send(Msg::SetPreview(None));
        }
    }

    /// The level of the sound file heard on its own, in dB.
    pub(crate) fn preview_set_level(&mut self, db: f64) {
        self.audition.set_level(db);
        self.engine.handle.send(Msg::SetPreviewGain(self.audition.gain()));
    }

    /// Take up a file decoded since the last look, and ask for what is
    /// played next to be read in from the disk. Called from `idle`. Gives
    /// true when the file came in, or could not be read: the news that
    /// the thread that reads it rings for.
    pub(super) fn poll_preview(&mut self) -> bool {
        match self.audition.poll(self.engine.handle.shared.preview()) {
            Polled::Nothing => false,
            Polled::Failed => true,
            Polled::Read(id, data) => {
                self.preview_send(id, &data);
                self.audition.read_plays(data, self.clock.now);
                true
            }
        }
    }

    /// What the file heard on its own leaves for the loop: the thread that
    /// reads it is in flight, and while the engine plays it the loop looks
    /// now and then to ask for what comes next to be read in.
    pub(super) fn preview_agenda(&self) -> Agenda {
        self.audition.agenda(self.engine.handle.shared.preview())
    }

    /// What is heard on its own: `{ file, state, position, length,
    /// outline, error, level }`, with `state` "loading", "playing",
    /// "ended" or "failed", the times in seconds and the outline the
    /// loudest sample of each of 256 stretches of the file. Null when
    /// nothing is.
    pub(crate) fn preview_view(&self) -> Value {
        self.audition.view(self.engine.handle.shared.preview(), self.clock.now)
    }
}
