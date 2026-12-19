//! The offline span of a measurement of the mix.
//!
//! A measurement plays the project as a render does ([`Session::render`]):
//! the same private engine, brought to its first frame on its thread by
//! the same [`render::Span`], which waits for the threads of its plugins.
//! The caller plays the span on a thread of its own and reads the output
//! and the part meters as it goes. The turn of the session serves what
//! the thread asks ([`Session::spans_poll`]).

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::Result;
use paw_engine::{Engine, EngineHandle, PartSlot};

use super::render::{self, SpanStart, Waits, Work};
use super::{RenderOpts, Session};
use crate::doorbell::Woken;
use crate::model::Id;

pub(crate) struct Offline {
    pub engine: Engine,
    pub handle: EngineHandle,
    /// The thread side of the span: it plays the engine through.
    pub span: render::Span,
    /// The main side of the span, which the turn of the session also
    /// serves: it holds the devices of the engine. Keep it on the main
    /// thread, alive until the engine is dropped.
    pub waits: Rc<RefCell<Waits>>,
    /// Every part's slot in the engine, the master included.
    pub slots: Vec<(Id, PartSlot)>,
    /// Beat the span starts at, and the tempo.
    pub start: f64,
    pub tempo: f64,
}

impl Session {
    /// Build the span of a measurement of the project from `opts.start` to
    /// `opts.end` plus `opts.tail` seconds, of the parts of `opts.parts`
    /// (all of them when it is empty), as a render of them hears it. Waits
    /// first for the loads of plugins, as a render does.
    pub(crate) fn offline(&mut self, opts: &RenderOpts) -> Result<Offline> {
        self.await_loads(super::deadline::LOAD_WAIT)?;
        self.capture_states();
        let mut project = self.doc.project.clone();
        self.leave_out_failed(&mut project);
        let tempo = project.tempo;
        let (project, sample_rate, frames) = self.span_project(project, opts, Work::Measure, &|_, _| Ok(()))?;
        let SpanStart { engine, handle, span, waits, slots, unchanged } =
            self.start_span(&project, opts, (sample_rate, frames), Woken::MEASURES)?;
        self.doc.warnings.extend(unchanged);
        let waits = Rc::new(RefCell::new(waits));
        self.spans.add(&waits);
        Ok(Offline { engine, handle, span, waits, slots, start: opts.start, tempo })
    }
}
