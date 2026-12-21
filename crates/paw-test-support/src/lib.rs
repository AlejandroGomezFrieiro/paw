//! Helpers that the tests of several crates share: scratch folders, the
//! sealed environment of a paw that a test starts, a pseudo-terminal, and
//! the helpers of a test that reads a terminal, and a model of a terminal
//! that shows images. Only a dev-dependency of other crates.

pub mod close;
pub mod kitty;
#[cfg(unix)]
pub mod pty;
pub mod sealed;
pub mod terminal;

use std::ffi::OsStr;
use std::ops::Deref;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

/// An empty folder that its owner deletes when it drops, also after a
/// panic. It derefs to its path.
#[derive(Debug)]
pub struct Scratch(TempDir);

impl Scratch {
    pub fn path(&self) -> &Path {
        self.0.path()
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        self.0.path()
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        self.0.path()
    }
}

impl AsRef<OsStr> for Scratch {
    fn as_ref(&self) -> &OsStr {
        self.0.path().as_os_str()
    }
}

/// A new folder for a test, named `paw-<name>-` and a suffix, in the
/// temporary folder. The path is short: a Unix socket's must fit in 108
/// bytes.
pub fn scratch(name: &str) -> Scratch {
    let dir = tempfile::Builder::new().prefix(&format!("paw-{name}-")).tempdir().expect("a scratch folder");
    Scratch(dir)
}

/// The same, under `base` (for example `env!("CARGO_TARGET_TMPDIR")`).
pub fn scratch_in(base: &Path, name: &str) -> Scratch {
    let base = base.canonicalize().expect("the base of the scratch folders exists");
    let dir = tempfile::Builder::new().prefix(&format!("paw-{name}-")).tempdir_in(base).expect("a scratch folder");
    Scratch(dir)
}

/// `program` with everything it keeps in `dir` (see [`sealed::seal`]).
pub fn sealed_command(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    sealed::seal(&mut command, dir);
    command
}

/// The settings of a property test: the default count of cases, and the
/// seed of the normal run (the bytes of "paw_prop") unless
/// `PROPTEST_RNG_SEED` gives one. A failure prints its seed and the shrunk
/// case.
///
/// The nightly tier gives a new seed and more cases:
///
/// ```text
/// PROPTEST_CASES=10000 PROPTEST_RNG_SEED=<n> cargo nextest run -p paw-core -E 'test(/::props::/)'
/// ```
///
/// A case that fails is shrunk and written to
/// `proptest-regressions/<module path>.txt` beside `src/`. Commit that
/// file: each run tries its cases first.
pub fn proptest_config() -> proptest::test_runner::Config {
    let mut config = proptest::test_runner::Config::default();
    if config.rng_seed == proptest::test_runner::RngSeed::Random {
        config.rng_seed = proptest::test_runner::RngSeed::Fixed(0x7061_775f_7072_6f70);
    }
    config
}

/// Ask a running paw `code` through `eval` until `done` holds of the
/// answer, and give that answer. Between two questions paw takes a turn of
/// its loop (`paw.api.wait(20)`), on its own clock: the manual clock moves
/// 20 ms. The stall guard of the test runner ends a wait that never ends.
pub fn ask_until<T>(mut eval: impl FnMut(&str) -> T, code: &str, done: impl Fn(&T) -> bool) -> T {
    loop {
        let answer = eval(code);
        if done(&answer) {
            return answer;
        }
        eval("paw.api.wait(20)");
    }
}
