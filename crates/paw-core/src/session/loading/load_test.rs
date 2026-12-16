//! The test commands of a device that loads, which the session answers
//! itself: `sandbox.hold`, `sandbox.release`, `sandbox.hang` and
//! `sandbox.deadline`. The tests of the loads use them to hold a load at a
//! known point, so the kernel needs them in each build.

use anyhow::Result;
use paw_engine::device::{StartTest, test_deadline};

use super::Load;
use crate::model::Id;
use crate::session::Session;

/// What a test asked of one device while it loads (`sandbox.hold`,
/// `sandbox.hang`, `sandbox.deadline`).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::session) struct LoadTest {
    /// Kept back when it is made, until `sandbox.release`: it stays a
    /// stand-in, and is no work in flight for [`Session::work`].
    held: bool,
    /// Given to the factory when the device starts.
    start: StartTest,
}

impl LoadTest {
    /// Whether the test holds the device back.
    pub(super) fn held(&self) -> bool {
        self.held
    }

    /// What the factory is given when the device starts.
    pub(super) fn start(&self) -> StartTest {
        self.start
    }
}

impl Session {
    /// A test command for a device that is loading, which the session
    /// answers itself: none for another device or command. `sandbox.hold`
    /// keeps the device back when it is made, until `sandbox.release`.
    /// `sandbox.hang` and `sandbox.deadline <ms>` are for a device that has
    /// not started yet (it starts in the next turn): it is not made, and
    /// it is given up on after the deadline.
    pub(in crate::session) fn load_test(&mut self, id: Id, method: &str, data: &[u8]) -> Option<Result<Vec<u8>>> {
        const COMMANDS: [&str; 4] = ["sandbox.hold", "sandbox.release", "sandbox.hang", "sandbox.deadline"];
        if !self.loads.loading(id) || !COMMANDS.contains(&method) {
            return None;
        }
        let queued = matches!(self.loads.devices.get(&id), Some(Load::Queued));
        let test = self.loads.tests.entry(id).or_default();
        let answer = match method {
            "sandbox.hold" => {
                test.held = true;
                Ok(())
            }
            "sandbox.release" => {
                test.held = false;
                Ok(())
            }
            "sandbox.hang" | "sandbox.deadline" if !queued => {
                Err(anyhow::anyhow!("{method}: the device is being made already"))
            }
            "sandbox.hang" => {
                test.start.hang = data != b"0";
                Ok(())
            }
            _ => test_deadline(data).map(|deadline| test.start.deadline = deadline),
        };
        Some(answer.map(|()| Vec::new()))
    }
}
