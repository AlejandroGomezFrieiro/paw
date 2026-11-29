//! The kept-job runner: a bake whose result the bake cache keeps under the
//! key of its job, with its provenance ([`Provenance`]).
//!
//! A bake asks [`find`] first. When the result is kept, the bake gives it
//! and makes nothing. Otherwise the bake makes the result into the writer
//! that [`find`] gives, and [`keep`] puts the entry in place whole. A cache
//! that cannot be written costs only time: the bake makes the result in
//! memory.
//!
//! [`Provenance`]: super::Provenance

use super::key::{BakeJob, EntryKey};
use super::scheduler::Task;
use super::store::{Entry, EntryWriter, Store, Write};

/// What [`find`] found for a job.
pub(crate) enum Found {
    /// The result is kept: its entry.
    Kept(Entry),
    /// Make the result: into the files of this writer, or in memory when
    /// there is none.
    Make(Option<EntryWriter>),
}

/// The entry of `job` made by `tool` in `store`. `None` for a job that is
/// not known yet (a source with no hash) or with no cache.
pub(crate) fn entry(store: Option<&Store>, job: Option<&BakeJob>, tool: &str) -> Option<EntryKey> {
    store.and(job).map(|job| EntryKey::new(job, tool))
}

/// Whether the result of `job` is kept in `store`: one `stat`, for the
/// kernel thread. The bake checks the entry whole when it runs.
pub(crate) fn is_kept(store: Option<&Store>, job: Option<&BakeJob>, tool: &str) -> bool {
    store.zip(entry(store, job, tool)).is_some_and(|(store, key)| store.has(&key))
}

/// The kept result of `job` made by `tool`, or where to make it. The task
/// learns the entry, so that the cache keeps it while the project wants it.
pub(crate) fn find(store: Option<&Store>, job: Option<&BakeJob>, tool: &str, task: &Task) -> Found {
    let (Some(store), Some(job)) = (store, job) else {
        return Found::Make(None);
    };
    let key = EntryKey::new(job, tool);
    task.entry(key.id());
    if let Some(entry) = store.open(&key) {
        return Found::Kept(entry);
    }
    match store.writer(job, &key) {
        Ok(Write::Make(writer)) => Found::Make(Some(writer)),
        Ok(Write::Done(entry)) => Found::Kept(entry),
        Ok(Write::Busy) | Err(_) => Found::Make(None),
    }
}

/// Put the entry that `writer` holds in place, with its provenance. A cache
/// that cannot be written only costs time in the next run.
pub(crate) fn keep(writer: EntryWriter) {
    let _ = writer.commit();
}
