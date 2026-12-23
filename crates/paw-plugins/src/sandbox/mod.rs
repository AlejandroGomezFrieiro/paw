//! Plugins in processes of their own.
//!
//! A plugin is other people's code. Loaded into this process, one that
//! crashes takes the session with it, and one that hangs freezes it. So each
//! plugin instance runs in a helper process (this same program, started as
//! `plugin-host`), and the session holds a stand-in for it:
//!
//! ```text
//!  the DAW                                   plugin-host (one per instance)
//!   audio thread ── shared memory, futex ──▶ audio thread: the plugin's process()
//!   main thread  ── socket ────────────────▶ main thread: parameters, state, editor
//! ```
//!
//! Audio crosses in a block of shared memory. The DAW's audio thread writes
//! a block's input there, wakes the helper and waits for the answer, but
//! never longer than about a block lasts: a plugin that is late costs its
//! own part a block of sound, not everyone a dropout, and one that has died
//! costs nothing more. An instrument that is late or gone is silent; an
//! effect is passed through. The events of blocks a late helper did not
//! take are not lost: they reach it at the start of the next it takes.
//!
//! Everything else crosses a socket, each request with a time limit, so a
//! plugin that hangs while it is created, or saving its state, is reported
//! and ended instead of freezing the program.
//!
//! The DAW gives the helper the [`PluginSource`](crate::PluginSource) of
//! the plugin: the file and the id that its scan found. The helper makes
//! the plugin from it with the code of its format, with no scan and no
//! read of the plugin cache: only the DAW writes the cache. The helper
//! opens the editor in a window of its own, so plugin windows work exactly
//! as they do in-process.
//!
//! Tests ask a running plugin through `paw.api.device_call`:
//! `sandbox.pid` gives its helper's process, `sandbox.late` the blocks it
//! did not answer in time, and `sandbox.hang` and `sandbox.deadline` make
//! it and the plugins of its kind made after it stop answering, and a
//! render give up on them soon ([`KindTest`]). A device that is still
//! loading takes `sandbox.hold`, `sandbox.release`, `sandbox.hang` and
//! `sandbox.deadline` in the session, which passes the last two to
//! [`DeviceFactory::start`] as a `StartTest`.

#![expect(clippy::unwrap_used, reason = "debt: pay down")]

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Result, bail};
use paw_engine::device::{DeviceFactory, DeviceInfo};

mod controller;
mod device;
mod factory;
mod serve;
mod shm;
mod watch;
mod wire;

use factory::RemoteFactory;
pub use serve::{serve, serve_with};


/// How the helper is started: this program and its first arguments.
static HOST: OnceLock<Vec<String>> = OnceLock::new();

/// Events a block may carry each way.
const EVENTS: usize = 1024;
/// Parameter moves a block may carry to the plugin.
const PARAMS: usize = 256;
/// Parameter changes the plugin reports that may wait to be read.
const CHANGES: usize = 1024;
const MAGIC: u32 = 0x4441_5750;
/// The longest reason a helper can give for stopping.
const REASON: usize = 1024;
/// Bytes of state lanes' messages a block may carry to the plugin.
const MESSAGES: usize = 16384;
/// The call that asks the helper's controller to prepare a message
/// ([`Controller::prepare`]): its data is the method, a zero byte, the
/// request's own data.
const PREPARE: &str = "sandbox.prepare";

/// How long a plugin may take over each kind of request before it is
/// taken to have hung.
const STATE_LIMIT: Duration = Duration::from_secs(30);
const QUICK_LIMIT: Duration = Duration::from_secs(10);
/// How long the main thread waits for the answer to a question
/// ([`Controller::question`]). A plugin that takes longer is slow, not
/// hung: it plays on.
const QUESTION_LIMIT: Duration = Duration::from_secs(2);
/// A plugin that answers no block for this long while it is asked for them
/// (on the wall clock, or in the sound time of the blocks it was late for)
/// is taken to have hung: it is ended and reported, and can be restarted.
const STALL_LIMIT: Duration = Duration::from_secs(2);
/// The longest a render waits for one block. A plugin that takes longer is
/// treated as stopped for the rest of the render, which goes on without it.
const OFFLINE_LIMIT: Duration = Duration::from_secs(20);

/// For tests, in a helper: its audio thread stops answering blocks (it
/// sleeps instead), until `sandbox.hang 0`. Set by `sandbox.hang`, or at
/// the helper's start when its kind hangs ([`KindTest`]).
static TEST_HANG: AtomicBool = AtomicBool::new(false);

/// What a test asks of a helper from its start. It goes as one word of the
/// helper's arguments, so that the plugin's environment does not hold it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct HelperTest {
    /// The audio thread does not answer blocks ([`TEST_HANG`]).
    blocks_hang: bool,
    /// The helper waits until it is ended, before it makes the plugin.
    start_hangs: bool,
}

impl HelperTest {
    const WORDS: [(&str, Self); 4] = [
        ("-", Self { blocks_hang: false, start_hangs: false }),
        ("hang", Self { blocks_hang: true, start_hangs: false }),
        ("wait", Self { blocks_hang: false, start_hangs: true }),
        ("wait+hang", Self { blocks_hang: true, start_hangs: true }),
    ];

    fn word(self) -> &'static str {
        Self::WORDS.iter().find(|(_, test)| *test == self).map_or("-", |(word, _)| word)
    }

    fn parse(word: &str) -> Result<Self> {
        match Self::WORDS.iter().find(|(known, _)| *known == word) {
            Some((_, test)) => Ok(*test),
            None => bail!("not a test of a helper: {word:?}"),
        }
    }
}

/// For tests, in the DAW: what `sandbox.hang` and `sandbox.deadline` on a
/// running plugin asked of the plugins of its kind that are made from now
/// on, a render's own among them. A plugin of another kind never meets it.
#[derive(Clone, Copy, Debug, Default)]
struct KindTest {
    /// Their helpers stop answering blocks, as the plugin's did.
    hang: bool,
    /// A render waits this long for one of their blocks, in place of
    /// [`OFFLINE_LIMIT`].
    deadline: Option<Duration>,
}

/// The [`KindTest`] of each kind that a test changed, by kind.
static KIND_TESTS: Mutex<BTreeMap<String, KindTest>> = Mutex::new(BTreeMap::new());

fn kind_test(kind: &str) -> KindTest {
    KIND_TESTS
        .lock()
        .unwrap()
        .get(kind)
        .copied()
        .unwrap_or_default()
}

/// Change what the tests ask of the plugins of `kind`; a kind asked for
/// nothing more is forgotten.
fn set_kind_test(kind: &str, change: impl FnOnce(&mut KindTest)) {
    let mut tests = KIND_TESTS.lock().unwrap();
    let test = tests.entry(kind.to_string()).or_default();
    change(test);
    if !test.hang && test.deadline.is_none() {
        tests.remove(kind);
    }
}

/// Say how to start the helper: the program and the arguments that put it
/// in `plugin-host` mode. Until this is called plugins are hosted in-process,
/// which is what tests of the hosting code itself want.
pub fn set_host_command(argv: Vec<String>) {
    let _ = HOST.set(argv);
}

/// Whether plugins get processes of their own: the helper is known, and
/// `PAW_PLUGIN_SANDBOX=0` has not turned it off.
pub fn enabled() -> bool {
    HOST.get().is_some() && std::env::var("PAW_PLUGIN_SANDBOX").as_deref() != Ok("0")
}

pub(crate) fn host_command() -> Option<&'static Vec<String>> {
    if enabled() { HOST.get() } else { None }
}

/// The factory of the plugin `info` at `source`: one that makes it in a
/// helper when plugins get processes of their own, else one that makes it
/// in this process. `None` when the format cannot use the id of `source`.
pub(crate) fn plugin_factory(
    info: DeviceInfo,
    source: crate::PluginSource,
    dirs: &crate::PluginDirs,
) -> Option<Rc<dyn DeviceFactory>> {
    if !enabled() {
        return source.factory(info, dirs);
    }
    Some(Rc::new(RemoteFactory {
        info,
        argv: None,
        env: Vec::new(),
        source: Some(source),
    }))
}

/// A factory that makes each device in a helper started with `argv` (this
/// program and the arguments that put it in `plugin-host` mode), whether or
/// not plugins get helpers: for devices that must never run in this
/// process. `env` is added to the helper's environment.
pub fn remote(
    info: DeviceInfo,
    argv: Vec<String>,
    env: Vec<(String, String)>,
) -> Rc<dyn DeviceFactory> {
    Rc::new(RemoteFactory {
        info,
        argv: Some(argv),
        env,
        source: None,
    })
}


#[cfg(test)]
mod tests {
    use super::HelperTest;

    #[test]
    fn the_helper_reads_each_test_from_the_word_the_daw_gives_it() {
        for blocks_hang in [false, true] {
            for start_hangs in [false, true] {
                let test = HelperTest { blocks_hang, start_hangs };
                assert_eq!(HelperTest::parse(test.word()).ok(), Some(test), "{test:?}");
            }
        }
        let Err(error) = HelperTest::parse("1") else { panic!("an unknown word was read") };
        assert_eq!(error.to_string(), "not a test of a helper: \"1\"");
    }
}
