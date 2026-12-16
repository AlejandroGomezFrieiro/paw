//! What the hosts of devices that run apart from the program share: a
//! helper process that looks into a file (a plugin file, the script of a
//! Lua device) with a time limit, and the stamp that tells when a file
//! must be looked into again. The plugin host and the host of Lua devices
//! cannot see each other, and both see the engine.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, UNIX_EPOCH};

use serde::de::DeserializeOwned;

/// What a helper printed, and how it ended.
#[derive(Debug)]
pub struct Answer {
    pub status: ExitStatus,
    pub text: String,
}

impl Answer {
    /// The last line of the text that reads as a `T`: a helper prints its
    /// answer last, and the plugins in it print what they like before it.
    pub fn last<T: DeserializeOwned>(&self) -> Option<T> {
        self.text.lines().rev().find_map(|line| serde_json::from_str(line).ok())
    }
}

/// Why a helper gave no [`Answer`].
#[derive(Debug, thiserror::Error)]
pub enum HelperError {
    /// It could not be started, or not ended.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// It printed for longer than the limit, and was ended.
    #[error("it did not answer for {} seconds", .0.as_secs())]
    Hung(Duration),
}

/// Run `command` as a helper with no input, and give what it prints on its
/// standard output, which ends when it ends. A helper that prints for longer
/// than `limit` is killed. Its standard error is thrown away.
///
/// # Errors
///
/// See [`HelperError`].
pub fn ask(command: &mut Command, limit: Duration) -> Result<Answer, HelperError> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut out = child.stdout.take().expect("the helper's output is piped");
    let (printed, text) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = out.read_to_end(&mut bytes);
        printed.send(read.map(|_| String::from_utf8_lossy(&bytes).into_owned())).ok();
    });
    match text.recv_timeout(limit) {
        Ok(text) => {
            let text = text?;
            Ok(Answer { status: child.wait()?, text })
        }
        Err(RecvTimeoutError::Timeout) => {
            end(&mut child)?;
            Err(HelperError::Hung(limit))
        }
        Err(RecvTimeoutError::Disconnected) => Ok(Answer { status: child.wait()?, text: String::new() }),
    }
}

fn end(child: &mut Child) -> std::io::Result<()> {
    child.kill()?;
    child.wait()?;
    Ok(())
}

/// When a file was last changed, and its size: the file is looked into
/// again when either changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileStamp {
    /// The time since the epoch.
    pub modified: Duration,
    pub len: u64,
}

impl FileStamp {
    /// The stamp of the file at `path`, or `None` when it cannot be read.
    /// A file system with no times gives a time of zero.
    pub fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        let modified = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .unwrap_or_default();
        Some(Self { modified, len: meta.len() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.arg("-c").arg(script);
        command
    }

    #[test]
    fn the_answer_is_the_last_line_that_reads_as_one() {
        let printed = "echo '[0]'; echo 'plugin: hello'; echo '[1, 2]'; echo noise; exit 3";
        let answer = ask(&mut shell(printed), Duration::from_secs(60)).expect("the helper ran");
        assert_eq!(answer.last::<Vec<u32>>(), Some(vec![1, 2]));
        assert_eq!(answer.status.code(), Some(3));
    }

    #[test]
    fn a_helper_that_does_not_end_in_its_time_is_ended() {
        let hung = ask(&mut shell("exec sleep 1000"), Duration::ZERO);
        assert!(matches!(hung, Err(HelperError::Hung(_))), "{hung:?}");
    }
}
