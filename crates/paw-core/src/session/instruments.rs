//! What the instruments of the parts tell of notes: the one rule of which
//! device a part is asked by, for a render and for the editors (ADR 0273).

use std::sync::Arc;

use anyhow::{Context, Result};
use paw_engine::device::{AskedNote, SilentNote};

use super::render::scope;
use super::Session;
use super::device_view::DeviceStatus;
use crate::model::{DeviceInst, Id, Part};
use crate::sync::Mapper;

/// What an instrument tells an editor of notes.
#[derive(Debug, PartialEq)]
pub(crate) enum SilentNotes {
    /// The notes that it is not sure to sound.
    Told(Vec<SilentNote>),
    /// It tells nothing of any note.
    Nothing,
    /// It cannot be asked now: it loads, or the question would stop its
    /// sound.
    Later,
}

impl Session {
    /// The device of `part` whose word on a note is the truth for the sound
    /// of the part: the first device that plays, when it is the only
    /// instrument that plays and the devices are in one row. None for a
    /// part that plays a file.
    pub(super) fn sounding_instrument(&self, part: &Part, mapper: &Mapper) -> Option<Id> {
        if part.chain().is_some() || mapper.plays_a_file(part.id()) {
            return None;
        }
        let is_instrument = |device: &&Arc<DeviceInst>| {
            self.host.registry.get(&device.kind).is_some_and(|factory| factory.info().category == paw_engine::Category::Instrument)
        };
        let mut playing = part.devices().iter().filter(|device| scope::plays(device));
        let first = playing.next().filter(is_instrument)?;
        (!playing.any(|device| is_instrument(&device))).then_some(first.id)
    }

    /// The device that a part is asked by about its notes
    /// ([`sounding_instrument`](Self::sounding_instrument)).
    pub(crate) fn part_instrument(&mut self, part: Id) -> Result<Option<Id>> {
        self.flush();
        let part = self.doc.project.part(part).with_context(|| format!("no part {part}"))?;
        Ok(self.sounding_instrument(part, self.engine.mirror.map()))
    }

    /// What device `id` tells of `notes`. A device that a question keeps
    /// from its blocks is not asked while the song plays.
    pub(crate) fn device_silent_notes(&mut self, id: Id, notes: &[AskedNote]) -> Result<SilentNotes> {
        if matches!(self.device_status(id)?, DeviceStatus::Loading) {
            return Ok(SilentNotes::Later);
        }
        let playing = self.play.playing;
        let Some(controller) = self.host.live.get_mut(&id).and_then(|live| live.controller.as_mut()) else { return Ok(SilentNotes::Nothing) };
        if playing && controller.question_holds_audio() {
            return Ok(SilentNotes::Later);
        }
        Ok(controller.silent_notes(notes).map_or(SilentNotes::Nothing, SilentNotes::Told))
    }
}
