//! Helper processes and sockets in a build without the feature `native`:
//! each call that would start a process or open a socket fails, and there
//! is nothing to read or to wait for.

use std::path::PathBuf;

use anyhow::Result;
use serde_json::Value;

use super::Wake;
use crate::host::NotInBuild;

/// The options of a helper process, which no call reads: no process starts.
pub(crate) type SpawnOpts = serde::de::IgnoredAny;

/// No process and no socket.
#[derive(Default)]
pub(crate) struct Io;

impl Io {
    /// Nothing writes, so `wake` is never called.
    pub(crate) fn on_output(&mut self, _wake: Wake) {}

    pub(crate) fn spawn(&mut self, _argv: &[String], _opts: SpawnOpts) -> Result<u64> {
        Err(NotInBuild::HelperPrograms.into())
    }

    pub(crate) fn arrived(&mut self) -> Vec<u64> {
        Vec::new()
    }

    pub(crate) fn awaited(&mut self) -> usize {
        0
    }

    pub(crate) fn working(&mut self) -> usize {
        0
    }

    pub(crate) fn read_output(&mut self, _id: u64, _max: usize) -> Result<Option<Vec<u8>>> {
        Err(NotInBuild::HelperPrograms.into())
    }

    pub(crate) fn write_input(&mut self, _id: u64, _data: &[u8]) -> Result<()> {
        Err(NotInBuild::HelperPrograms.into())
    }

    pub(crate) fn close_input(&mut self, _id: u64) -> Result<()> {
        Err(NotInBuild::HelperPrograms.into())
    }

    pub(crate) fn status(&mut self, _id: u64) -> Result<Value> {
        Err(NotInBuild::HelperPrograms.into())
    }

    pub(crate) fn stop(&mut self, _id: u64) -> Result<()> {
        Err(NotInBuild::HelperPrograms.into())
    }

    pub(crate) fn kill(&mut self, _id: u64) {}

    pub(crate) fn listen(&mut self, _path: PathBuf) -> Result<u64> {
        Err(NotInBuild::Sockets.into())
    }

    pub(crate) fn connect(&mut self, _path: PathBuf) -> Result<u64> {
        Err(NotInBuild::Sockets.into())
    }

    pub(crate) fn accept(&mut self, _id: u64) -> Result<Option<u64>> {
        Err(NotInBuild::Sockets.into())
    }

    pub(crate) fn read(&mut self, _id: u64, _max: usize) -> Result<Option<Vec<u8>>> {
        Err(NotInBuild::Sockets.into())
    }

    pub(crate) fn write(&mut self, _id: u64, _data: &[u8]) -> Result<()> {
        Err(NotInBuild::Sockets.into())
    }

    pub(crate) fn close(&mut self, _id: u64) {}
}
