//! The entries of extension kinds of modifier that the sync collects
//! (`sync/stacks.rs`): the kernel gives them to Lua after the sync, with no
//! borrow of the session, and keeps what Lua gives back (step 4b of a
//! turn, `kernel/reactor.rs`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Session;
use crate::model::modifiers::{Columns, Midi, ModKind};
use crate::model::{Id, Note, Project};
use crate::sync::Mapper;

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
            .mirror.map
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
        let waiting = self.engine.mirror.map.stacks().waiting();
        (waiting.len(), waiting.iter().filter(|w| w.stale).count())
    }

    /// Keep what Lua did with the jobs of [`Self::modifier_jobs`], in the
    /// same order. A job that failed passes its input through, and says why
    /// for each clip that plays it. Each clip that waits for a result that
    /// came is compiled again at the next sync. Gives how many jobs ran.
    pub(crate) fn modifier_jobs_done(&mut self, done: Vec<JobDone>) -> usize {
        let jobs: Vec<_> = self.engine.mirror.map.stacks().waiting().iter().map(|w| w.job.clone()).collect();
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
            if let Some(waiting) = self.engine.mirror.map.stacks_mut().finish(&job.key, result)
                && let Some(why) = error
            {
                for (_, name, at) in &waiting.clips {
                    self.doc.warnings.push(format!("{name}: modifier {at}: {}: {why}", job.entry.kind));
                }
            }
        }
        self.engine.mirror.map.stacks_mut().mark_stale();
        if ran > 0 {
            self.doc.dirty = true;
        }
        ran
    }

    /// Render the first `count` entries of the stack of the clip `id`
    /// ([`Document::clip_render`](super::Document::clip_render)), with the
    /// kept result of each entry of an extension kind.
    pub(crate) fn clip_render(&mut self, id: Id, count: Option<usize>) -> anyhow::Result<super::document::Rendered> {
        let stacks = self.engine.mirror.map.stacks();
        self.doc.clip_render(id, count, &|key| stacks.kept(key))
    }

    /// After the sync of an offline render of `project` with `map`: how
    /// many entries of extension kinds the render plays unchanged, those
    /// with no result yet and those of kinds that no loaded extension
    /// defines, as messages.
    pub(crate) fn unchanged(&self, project: &Project, map: &Mapper) -> Vec<String> {
        let waiting: usize = map.stacks().waiting().iter().map(|w| w.clips.len()).sum();
        let kinds = &self.doc.kinds.modifiers;
        let undefined = project
            .all_parts()
            .flat_map(|part| part.clips.iter())
            .flat_map(|clip| clip.stack.0.iter())
            .filter(|m| m.is_on() && kinds.get(&m.kind).is_none())
            .count();
        let plays = |n: usize, one: &str, more: &str| {
            let (s, why) = if n == 1 { ("", one) } else { ("s", more) };
            format!("the render plays {n} modifier{s} unchanged: {why}")
        };
        let mut out = Vec::new();
        if waiting > 0 {
            out.push(plays(waiting, "it has not run yet", "they have not run yet"));
        }
        if undefined > 0 {
            out.push(plays(undefined, "no loaded extension defines its kind", "no loaded extension defines their kinds"));
        }
        out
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
        self.engine.mirror.map.stacks_mut().restack(kind, clips);
        self.doc.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::{BackendChoice, BackendOptions};
    use serde_json::json;

    use super::*;
    use crate::session::ClipOpts;
    use crate::session::document::PartOpts;

    /// A session on the null backend with the extension kind `octaver` and
    /// a clip (C4) whose stack holds it, synced: one job waits.
    fn waiting() -> Session {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        let mut session = Session::new(&backend, Registry::with_builtins()).unwrap();
        session.doc.kinds.put("modifier", "octaver", Some(json!({ "title": "Octaver" })), Some("octaves".into())).unwrap();
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        let opts: ClipOpts = serde_json::from_value(json!({
            "name": "riff",
            "length": 4.0,
            "notes": [{ "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 100 }],
            "modifiers": [{ "kind": "octaver" }],
        }))
        .unwrap();
        session.doc.clip_add(part, opts, None, |_| Ok(0.0)).unwrap();
        session.flush();
        session
    }

    /// The input of the one job that waits, with each pitch `by` up.
    fn up(session: &Session, by: f64) -> JobDone {
        let mut notes = session.modifier_jobs().remove(0).notes;
        notes.pitch.iter_mut().for_each(|p| *p += by);
        JobDone { ran: true, notes: Some(notes), error: None }
    }

    #[test]
    fn a_job_that_did_not_run_stays_stale_with_no_result_and_no_warning_and_runs_in_the_next_turn() {
        let mut session = waiting();
        assert_eq!(session.modifier_jobs_count(), (1, 0));
        let key = session.engine.mirror.map.stacks().waiting()[0].job.key;

        assert_eq!(session.modifier_jobs_done(vec![JobDone::default()]), 0, "a job that the turn cut short did not run");
        assert_eq!(session.modifier_jobs_count(), (1, 1), "it waits, stale, for the next turn");
        assert!(session.engine.mirror.map.stacks().kept(&key).is_none(), "no result is kept for it");
        assert!(session.doc.warnings.is_empty(), "it is not a failure: {:?}", session.doc.warnings);

        let done = up(&session, 12.0);
        assert_eq!(session.modifier_jobs_done(vec![done]), 1);
        assert_eq!(session.modifier_jobs_count(), (0, 0));
        let kept = session.engine.mirror.map.stacks().kept(&key).unwrap();
        assert_eq!(kept.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), [72], "the result of its run in the next turn");
    }
}
