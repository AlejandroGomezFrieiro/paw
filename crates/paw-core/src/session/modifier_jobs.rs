//! The entries of extension kinds of modifier that the sync collects
//! (`sync/stacks.rs`): the kernel gives them to Lua after the sync, with no
//! borrow of the session, and keeps what Lua gives back (step 4b of a
//! turn, `kernel/reactor.rs`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Session;
use crate::model::modifiers::{Columns, Midi, ModKind};
use crate::model::{Id, Note};

/// A job as Lua takes it: the entry and its input notes as columns.
#[derive(Serialize)]
pub(crate) struct JobIn {
    kind: String,
    params: Value,
    version: u32,
    notes: Columns,
}

/// What Lua did with a job: the notes after it, or why it failed. A job
/// that did not run waits for the next turn.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct JobDone {
    #[serde(default)]
    ran: bool,
    #[serde(default)]
    notes: Option<Columns>,
    #[serde(default)]
    error: Option<String>,
}

impl JobDone {
    /// A job that ran and failed: Lua could not run it.
    pub(crate) fn failed(why: String) -> Self {
        Self { ran: true, notes: None, error: Some(why) }
    }
}

impl Session {
    /// The jobs that wait, in their order.
    pub(crate) fn modifier_jobs(&self) -> Vec<JobIn> {
        self.engine
            .map
            .stacks()
            .waiting()
            .iter()
            .map(|w| JobIn {
                kind: w.job.entry.kind.to_string(),
                params: Value::clone(&w.job.entry.params),
                version: w.job.entry.version.get(),
                notes: Columns::of(w.job.input.notes.iter()),
            })
            .collect()
    }

    /// The jobs that wait, and how many of them did not fit in a turn.
    pub(crate) fn modifier_jobs_count(&self) -> (usize, usize) {
        let waiting = self.engine.map.stacks().waiting();
        (waiting.len(), waiting.iter().filter(|w| w.stale).count())
    }

    /// Keep what Lua did with the jobs of [`Self::modifier_jobs`], in the
    /// same order. A job that failed passes its input through, and says why
    /// for each clip that plays it. Each clip that waits for a result that
    /// came is compiled again at the next sync. Gives how many jobs ran.
    pub(crate) fn modifier_jobs_done(&mut self, done: Vec<JobDone>) -> usize {
        let jobs: Vec<_> = self.engine.map.stacks().waiting().iter().map(|w| w.job.clone()).collect();
        let mut ran = 0;
        for (job, done) in jobs.into_iter().zip(done) {
            if !done.ran {
                continue;
            }
            ran += 1;
            let (result, error) = match done.notes.map(|columns| columns.notes(&job.input.notes.iter().cloned().collect::<Vec<_>>())) {
                Some(Ok(mut notes)) => {
                    notes.sort_by(|a: &Note, b: &Note| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
                    (Midi { notes: notes.into(), controls: job.input.controls.clone() }, None)
                }
                Some(Err(why)) => (job.input.clone(), Some(why)),
                None => (job.input.clone(), Some(done.error.unwrap_or_else(|| "it gave no notes".to_owned()))),
            };
            if let Some(waiting) = self.engine.map.stacks_mut().finish(&job.key, result)
                && let Some(why) = error
            {
                for (_, name, at) in &waiting.clips {
                    self.doc.warnings.push(format!("{name}: modifier {at}: {}: {why}", job.entry.kind));
                }
            }
        }
        self.engine.map.stacks_mut().mark_stale();
        if ran > 0 {
            self.doc.dirty = true;
        }
        ran
    }

    /// Render the first `count` entries of the stack of the clip `id`
    /// ([`Document::clip_render`](super::Document::clip_render)), with the
    /// kept result of each entry of an extension kind.
    pub(crate) fn clip_render(&mut self, id: Id, count: Option<usize>) -> anyhow::Result<super::document::Rendered> {
        let stacks = self.engine.map.stacks();
        self.doc.clip_render(id, count, &|key| stacks.kept(key))
    }

    /// A definition of the modifier kind `kind` came or went: each clip
    /// whose stack holds it plays again by the kind on top now.
    pub(crate) fn modifier_kind_changed(&mut self, kind: &ModKind) {
        let clips: Vec<_> = self
            .doc
            .project
            .all_parts()
            .flat_map(|part| part.clips.iter().chain(part.cues.iter()))
            .filter(|clip| clip.stack.0.iter().any(|m| m.kind == *kind))
            .map(|clip| clip.id)
            .collect();
        self.engine.map.stacks_mut().restack(kind, clips);
        self.doc.dirty = true;
    }
}
