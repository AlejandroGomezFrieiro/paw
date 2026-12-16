//! What a MIDI clip with a modifier stack plays: the result of its stack
//! (`model/modifiers.rs`), kept by the [`ChainKey`] after each entry.
//!
//! Copies with the same notes and the same stack have the same keys, so
//! they share one result, and the compiled events of that result
//! (`clips.rs`, by the result's runs). A change of entry 3 keeps the keys
//! of entries 1 and 2: evaluation starts from the result after entry 2.
//!
//! An entry of an extension kind is a job for the kernel, which runs it in
//! Lua after the sync (`kernel/reactor.rs`, step 4b). Until its result is
//! kept, the entry passes its input through, and the results after it are
//! not kept. When the result comes, each clip that waits for it is ready:
//! the next sync compiles it again.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::model::modifiers::{ChainKey, ExternJob, Midi, ModKind, ModKinds, Modifier, Progress, Skipped, evaluate};
use crate::model::{Clip, Control, Id, Notes, Part, Stack};

/// Each entry of `entries` in `range` that cannot run, with why: what an
/// evaluation of them reports, with no notes to run on.
fn skips(kinds: &ModKinds, entries: &[Modifier], mut range: Range<usize>) -> Vec<(usize, Skipped)> {
    let mut skipped = Vec::new();
    if range.is_empty() {
        return skipped;
    }
    let key = Midi::default().source_key();
    while let Progress::Needs(job) = evaluate(kinds, entries, range, key, Midi::default(), &mut skipped) {
        range = job.rest;
    }
    skipped
}

/// An entry of an extension kind that waits for the kernel to run it.
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    pub job: ExternJob,
    /// The clips that play its result, each with its name and the place of
    /// the entry, for a message.
    pub clips: Vec<(Id, String, usize)>,
    /// It did not fit in the time of a turn, and waits for the next.
    pub stale: bool,
}

/// What [`Results::read`] gives: the result, its key, and each entry that
/// passed its input through, by its place, with why.
#[derive(Debug)]
pub(crate) struct Reading {
    pub result: Midi,
    pub key: ChainKey,
    pub passed: Vec<(usize, String)>,
    /// True when an entry of an extension kind has not run yet and passed
    /// its input through: the same key gives another result when its job
    /// ends.
    pub provisional: bool,
}

/// Counts of the events after which a stack can give another result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Generations {
    /// Goes up when a job of an extension kind ends: a provisional result
    /// (see [`Reading::provisional`]) can change under the same key.
    pub finished: u64,
    /// Goes up when a definition of a kind comes or goes: the keys of the
    /// entries of that kind change.
    pub restacked: u64,
}

/// The results of stacks, by the key after each entry that is on.
#[derive(Default)]
pub(crate) struct Results {
    /// Each result, and whether a sync asked for it since the last sweep.
    entries: FxHashMap<ChainKey, (Arc<Midi>, bool)>,
    /// How many entries there were after the last sweep.
    swept: usize,
    /// The jobs that wait, in the order the syncs found them, one for each
    /// key.
    waiting: Vec<Waiting>,
    /// The clips to compile again at the next sync: their stacks have a new
    /// result, or a kind of their stacks changed.
    ready: FxHashSet<Id>,
    /// See [`Generations`].
    generations: Generations,
}

impl Results {
    /// What `clip` plays of its `notes` and `controls`: `None` when no
    /// entry of its stack and of `lane`, the stack of its lane, is on (it
    /// plays them as they are), else the result of its stack and then of
    /// the stack of its lane. An entry that cannot run passes its input
    /// through and puts its reason in `warnings`, once, when it runs.
    pub(super) fn played(
        &mut self,
        clip: &Clip,
        lane: &Stack,
        notes: &Notes,
        controls: &[Control],
        kinds: &ModKinds,
        warnings: &mut Vec<String>,
    ) -> Option<Arc<Midi>> {
        if !clip.stack.changes() && !lane.changes() {
            return None;
        }
        let entries: Cow<'_, [Modifier]> = if lane.is_empty() {
            Cow::Borrowed(&clip.stack.0)
        } else {
            Cow::Owned([clip.stack.0.as_slice(), &lane.0].concat())
        };
        let source = Midi { notes: notes.clone(), controls: controls.into() };
        let first = source.source_key();
        // The key after each entry that is on, with its place.
        let mut keys = Vec::with_capacity(entries.len());
        let mut key = first;
        for (at, entry) in entries.iter().enumerate().filter(|(_, m)| m.is_on()) {
            key = key.then(entry, kinds);
            keys.push((at, key));
        }
        // Start after the last entry whose result is kept.
        let kept = keys.iter().rposition(|(_, k)| self.entries.contains_key(k));
        let (mut input, mut key, rest) = match kept {
            Some(i) => (self.take(&keys[i].1), keys[i].1, &keys[i + 1..]),
            None => (Arc::new(source), first, &keys[..]),
        };
        let mut skipped = Vec::new();
        let mut provisional = false;
        for &(at, after) in rest {
            let result = match evaluate(kinds, &entries, at..at + 1, key, Midi::clone(&input), &mut skipped) {
                Progress::Done { result, .. } => result,
                Progress::Needs(job) => {
                    provisional = true;
                    let input = job.input.clone();
                    self.wait(job, (clip.id, clip.name.clone(), at + 1));
                    input
                }
            };
            input = Arc::new(result);
            if !provisional {
                self.entries.insert(after, (input.clone(), true));
            }
            key = after;
        }
        let own = clip.stack.0.len();
        for (at, why) in skipped {
            match at.checked_sub(own) {
                Some(on_lane) => warnings.push(format!("{}: lane modifier {}: {why}", clip.name, on_lane + 1)),
                None => warnings.push(format!("{}: modifier {}: {why}", clip.name, at + 1)),
            }
        }
        Some(input)
    }

    /// Put `job` in the jobs that wait, once for its key, with the clip
    /// that plays its result.
    fn wait(&mut self, job: ExternJob, clip: (Id, String, usize)) {
        match self.waiting.iter_mut().find(|w| w.job.key == job.key) {
            Some(w) if w.clips.iter().any(|c| c.0 == clip.0) => {}
            Some(w) => w.clips.push(clip),
            None => self.waiting.push(Waiting { job, clips: vec![clip], stale: false }),
        }
    }

    /// The kept result of `key`, marked as asked for.
    fn take(&mut self, key: &ChainKey) -> Arc<Midi> {
        let (result, asked) = self.entries.get_mut(key).expect("a kept key");
        *asked = true;
        result.clone()
    }

    /// The kept result of `key`, if a sync kept it.
    pub(crate) fn kept(&self, key: &ChainKey) -> Option<Arc<Midi>> {
        self.entries.get(key).map(|(result, _)| result.clone())
    }

    /// The result of the first `count` entries of `entries` over `source`,
    /// read from the kept results and the built-in kinds. It keeps
    /// nothing and starts no job, so a reader of a clip (`session/played.rs`)
    /// gets the result that the sync made, or the same result again.
    pub(crate) fn read(&self, kinds: &ModKinds, entries: &[Modifier], count: usize, source: Midi) -> Reading {
        let count = count.min(entries.len());
        let first = source.source_key();
        let mut keys = Vec::with_capacity(count);
        let mut key = first;
        for (at, entry) in entries[..count].iter().enumerate().filter(|(_, m)| m.is_on()) {
            key = key.then(entry, kinds);
            keys.push((at, key));
        }
        let kept = keys.iter().rev().find_map(|&(at, k)| self.kept(&k).map(|result| (at, k, result)));
        let (mut input, mut key, mut range) = match kept {
            Some((at, k, result)) => (Midi::clone(&result), k, at + 1..count),
            None => (source, first, 0..count),
        };
        let mut skipped = skips(kinds, entries, 0..range.start);
        let mut not_run = Vec::new();
        loop {
            match evaluate(kinds, entries, range, key, input, &mut skipped) {
                Progress::Done { key, result } => {
                    let provisional = !not_run.is_empty();
                    let mut passed: Vec<(usize, String)> =
                        skipped.into_iter().map(|(at, why)| (at, why.to_string())).chain(not_run).collect();
                    passed.sort_by_key(|(at, _)| *at);
                    return Reading { result, key, passed, provisional };
                }
                Progress::Needs(job) => {
                    input = match self.kept(&job.key) {
                        Some(result) => Midi::clone(&result),
                        None => {
                            not_run.push((job.rest.start - 1, format!("`{}` has not run yet", job.entry.kind)));
                            job.input
                        }
                    };
                    (key, range) = (job.key, job.rest);
                }
            }
        }
    }

    /// A copy with the kept results only, for an offline render.
    pub(super) fn kept_only(&self) -> Self {
        Self { entries: self.entries.clone(), swept: self.swept, ..Self::default() }
    }

    /// The jobs that wait, in their order.
    pub(crate) fn waiting(&self) -> &[Waiting] {
        &self.waiting
    }

    /// Mark each job that waits as stale: it did not fit in this turn.
    pub(crate) fn mark_stale(&mut self) {
        self.waiting.iter_mut().for_each(|w| w.stale = true);
    }

    /// Keep `result` after the job of `key`, and make ready each clip that
    /// waits for it. Gives the job, or `None` when no job of `key` waits
    /// (a kind changed while it ran).
    pub(crate) fn finish(&mut self, key: &ChainKey, result: Midi) -> Option<Waiting> {
        let at = self.waiting.iter().position(|w| w.job.key == *key)?;
        let done = self.waiting.remove(at);
        self.entries.insert(*key, (Arc::new(result), true));
        self.ready.extend(done.clips.iter().map(|c| c.0));
        self.generations.finished += 1;
        Some(done)
    }

    /// Make ready each clip of `clips`, and drop the jobs of `kind`: a
    /// definition of it came or went, so the keys of its entries changed.
    pub(crate) fn restack(&mut self, kind: &ModKind, clips: impl IntoIterator<Item = Id>) {
        self.waiting.retain(|w| w.job.entry.kind != *kind);
        self.ready.extend(clips);
        self.generations.restacked += 1;
    }

    /// The counts of the events after which a stack can give another
    /// result, so that a reader of results knows when to read again.
    pub(crate) fn generations(&self) -> Generations {
        self.generations
    }

    /// True when the next sync compiles `clip` again.
    pub(super) fn is_ready(&self, clip: Id) -> bool {
        self.ready.contains(&clip)
    }

    /// True when a clip of `part`, on the timeline or off it, is ready.
    pub(super) fn restacks(&self, part: &Part) -> bool {
        !self.ready.is_empty() && part.clips.iter().chain(part.cues.iter()).any(|c| self.ready.contains(&c.id))
    }

    /// The end of a sync: each ready clip is compiled again now.
    pub(super) fn synced(&mut self) {
        self.ready.clear();
    }

    /// Forget the results that no sync asked for since the last sweep,
    /// once there are as many again as after it.
    pub(super) fn sweep(&mut self) {
        if self.entries.len() > 2 * self.swept + 64 {
            self.entries.retain(|_, (_, asked)| std::mem::take(asked));
            self.swept = self.entries.len();
        }
    }
}
