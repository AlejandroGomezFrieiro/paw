//! A build without the feature `native` runs no helper program: ffmpeg
//! cannot be run.

use std::collections::HashSet;

use anyhow::Result;

use crate::host::NotInBuild;

pub(super) fn encoders(_program: &str) -> Result<HashSet<String>, String> {
    Err(NotInBuild::HelperPrograms.to_string())
}

pub(super) fn run(
    _program: &str,
    _args: &[String],
    _seconds: f64,
    _progress: &dyn Fn(f64),
    _cancelled: &dyn Fn() -> bool,
) -> Result<()> {
    Err(NotInBuild::HelperPrograms.into())
}
