//! A rescan of the plugin files (`paw.api.plugins_rescan`). A job reads
//! the files on a thread ([`PluginRescan::look`]), and the loop goes on:
//! a plugin file can take a minute to read. When the job ends, the turn
//! registers the plugins again and tells `plugins.rescanned`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use paw_engine::PluginRescan;

use super::Session;
use crate::clock::{Agenda, ScheduleTime};
use crate::doorbell::Woken;
use crate::events::{KernelEvent as E, RescanProgress, Rescanned};
use crate::jobs::{Handle, Mode};

/// How often a running rescan reports how far it is.
const PROGRESS: Duration = Duration::from_millis(250);

/// The rescan that runs.
#[derive(Default)]
pub(super) struct Rescans {
    running: Option<Running>,
}

struct Running {
    name: Option<String>,
    of_files: usize,
    done: Arc<AtomicUsize>,
    work: Handle<Box<dyn PluginRescan>>,
    /// The files last reported in a `plugins.rescan_progress` event, and when.
    reported: (usize, ScheduleTime),
}

impl Running {
    fn status(&self) -> RescanProgress {
        RescanProgress { name: self.name.clone(), files: self.done.load(Ordering::Relaxed), of_files: self.of_files }
    }
}

impl Session {
    /// Start to read the plugin files again: every one, or those whose
    /// file or plugin names hold `name`. Gives how far it is, or `None`
    /// when this program hosts no plugins. A rescan with no file to read
    /// ends at once. `plugins.rescanned` tells the end.
    ///
    /// # Errors
    ///
    /// A rescan runs already, or its thread cannot start.
    pub(crate) fn plugins_rescan(&mut self, name: Option<&str>) -> Result<Option<RescanProgress>> {
        if self.rescans.running.is_some() {
            bail!("the plugin files are read already: wait for the end");
        }
        let Some(mut rescan) = self.host.registry.rescan(name) else { return Ok(None) };
        let name = name.map(str::to_string);
        let of_files = rescan.files();
        if of_files == 0 {
            self.rescan_end(name.clone(), rescan);
            return Ok(Some(RescanProgress { name, files: 0, of_files }));
        }
        let done = Arc::new(AtomicUsize::new(0));
        let counter = done.clone();
        let work = self
            .jobs()
            .submit(Woken::RESCANS, "rescan", move || {
                rescan.look(&counter);
                rescan
            })
            .context("starting the thread that reads the plugin files")?;
        let running = Running { name, of_files, done, work, reported: (0, self.clock.now) };
        let status = running.status();
        self.rescans.running = Some(running);
        Ok(Some(status))
    }

    /// How far the rescan that runs is, or `None`.
    pub(crate) fn plugins_rescan_status(&self) -> Option<RescanProgress> {
        self.rescans.running.as_ref().map(Running::status)
    }

    /// Take in the end of the rescan, or report how far it is. Gives true
    /// when it ended.
    pub(super) fn poll_rescans(&mut self) -> bool {
        let now = self.clock.now;
        let Some(running) = &mut self.rescans.running else { return false };
        if !running.work.is_done() {
            let files = running.done.load(Ordering::Relaxed);
            if files != running.reported.0 && now - running.reported.1 >= PROGRESS {
                running.reported = (files, now);
                let status = running.status();
                self.doc.emit(E::RescanProgress(status));
            }
            return false;
        }
        let Some(running) = self.rescans.running.take() else { return false };
        match running.work.take() {
            Some(Ok(rescan)) => self.rescan_end(running.name, rescan),
            _ => {
                let notes = vec!["the thread that read the plugin files stopped: `:plugins.rescan` tries again".into()];
                self.doc.emit(E::Rescanned(Rescanned { name: running.name, notes }));
            }
        }
        true
    }

    pub(super) fn rescans_agenda(&self) -> Agenda {
        let Some(running) = &self.rescans.running else { return Agenda::default() };
        if self.clock.jobs.mode() == Mode::Stepped {
            return Agenda { ready: true, ..Agenda::default() };
        }
        Agenda { in_flight: 1, next_due: Some(running.reported.1 + PROGRESS), ..Agenda::default() }
    }

    /// Register the plugins again with what `rescan` read, and tell the end.
    fn rescan_end(&mut self, name: Option<String>, rescan: Box<dyn PluginRescan>) {
        let notes = rescan.register(&mut self.host.registry);
        self.doc.emit(E::Rescanned(Rescanned { name, notes }));
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;

    use super::*;
    use crate::doorbell::Waiter;

    /// A rescan of `files` files that each note why paw cannot use them.
    struct Fake {
        files: usize,
        read: usize,
    }

    impl PluginRescan for Fake {
        fn files(&self) -> usize {
            self.files
        }
        fn look(&mut self, done: &AtomicUsize) {
            self.read = self.files;
            done.store(self.files, Ordering::Relaxed);
        }
        fn register(self: Box<Self>, _: &mut Registry) -> Vec<String> {
            (0..self.read).map(|i| format!("/plugins/{i}.clap: not a library")).collect()
        }
    }

    fn session(files: usize) -> (Session, Waiter) {
        let mut registry = Registry::with_builtins();
        registry.set_rescan(Rc::new(move |_| Box::new(Fake { files, read: 0 })));
        let mut session = Session::for_test(BackendChoice::Step, registry);
        let waiter = Waiter::new().unwrap();
        session.set_doorbell(waiter.doorbell().clone(), Mode::Stepped);
        (session, waiter)
    }

    fn rescanned(session: &Session) -> Vec<Vec<String>> {
        session.doc.events.iter().filter_map(|e| match &e.event { E::Rescanned(r) => Some(r.notes.clone()), _ => None }).collect()
    }

    #[test]
    fn a_rescan_reads_the_files_in_a_job_and_registers_them_when_the_job_ends() {
        let (mut session, _waiter) = session(2);
        let started = session.plugins_rescan(None).unwrap().expect("plugins");
        assert_eq!((started.files, started.of_files), (0, 2), "the call returns before the files are read");
        assert!(session.plugins_rescan_status().is_some(), "the rescan runs");
        assert!(session.plugins_rescan(None).is_err(), "a second rescan waits for the first");
        assert!(rescanned(&session).is_empty(), "no end yet");
        session.jobs().run_queued();
        assert!(session.poll_rescans(), "the poll takes the end in");
        assert!(session.plugins_rescan_status().is_none(), "nothing runs");
        assert_eq!(rescanned(&session), [["/plugins/0.clap: not a library", "/plugins/1.clap: not a library"]]);
    }

    #[test]
    fn a_rescan_with_no_file_to_read_ends_in_the_call() {
        let (mut session, _waiter) = session(0);
        session.plugins_rescan(Some("surge")).unwrap().expect("plugins");
        assert!(session.plugins_rescan_status().is_none());
        assert_eq!(rescanned(&session), [Vec::<String>::new()]);
    }
}
