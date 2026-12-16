//! The subcommands that work on a file: `paw clip cat`, and the verbs of
//! `paw chain`, which run in a kernel with no terminal.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::args::{self, ChainCommand};
use crate::{ChainJob, Purpose, Start};

/// `paw clip cat <file.midi2>`: a MIDI 2.0 clip file as text, one note or
/// controller move to a line, for `git diff` (as its textconv) and reading.
pub(crate) fn clip_cat(file: &std::path::Path) -> Result<()> {
    let bytes = std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    let clip = paw_core::clipfile::decode(&bytes).with_context(|| file.display().to_string())?;
    print!("{}", paw_core::clipfile::text(&clip));
    Ok(())
}

/// What a verb of `paw chain` that needs the kernel works on.
#[derive(Default)]
struct Tool {
    verb: &'static str,
    file: Option<PathBuf>,
    project: Option<PathBuf>,
    part: Option<String>,
    check: bool,
    force: bool,
    dry_run: bool,
}

impl args::ChainFile {
    /// The verb `verb` on this file, in the part of a project if it names one.
    fn tool(self, verb: &'static str) -> (Tool, args::ChainKernel) {
        (Tool { verb, file: Some(self.file), project: self.project, part: self.part, ..Tool::default() }, self.kernel)
    }
}

/// What `paw.chain_cli` reads: the verb, the text of its file, and its
/// options.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[expect(clippy::struct_excessive_bools, reason = "four options of the command line that are apart, as paw.chain_cli reads them")]
pub(crate) struct ChainRequest {
    verb: &'static str,
    text: String,
    file: String,
    part: Option<String>,
    json: bool,
    check: bool,
    force: bool,
    dry_run: bool,
}

/// The start of a verb of `paw chain`: the options of the kernel, and the
/// job that it does after the start.
pub(crate) fn chain_tool(command: ChainCommand) -> Result<Start> {
    let read = |file: &Path| -> Result<String> {
        if file == Path::new("-") {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)?;
            Ok(text)
        } else {
            std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))
        }
    };
    let (tool, kernel) = match command {
        ChainCommand::Schema(schema) => return Ok(Start::Kernel(Box::new(schema.run), Purpose::Chain(ChainJob::Schema))),
        ChainCommand::Print(c) => {
            (Tool { verb: "print", project: Some(c.project), part: Some(c.part), ..Tool::default() }, c.kernel)
        }
        ChainCommand::Check(c) => c.tool("check"),
        ChainCommand::Lint(c) => c.tool("lint"),
        ChainCommand::Test(c) => c.tool("test"),
        ChainCommand::Fmt(c) => (Tool { verb: "fmt", file: Some(c.file), check: c.check, ..Tool::default() }, c.kernel),
        ChainCommand::Apply(c) => {
            let tool = Tool {
                verb: "apply",
                file: Some(c.file),
                project: Some(c.project),
                part: Some(c.part),
                force: c.force,
                dry_run: c.dry_run,
                ..Tool::default()
            };
            (tool, c.kernel)
        }
    };
    let Tool { verb, file, project, part, check, force, dry_run } = tool;
    let text = file.as_deref().map(read).transpose()?.unwrap_or_default();
    let request = ChainRequest {
        verb,
        text,
        file: file.as_deref().map_or_else(String::new, |file| file.display().to_string()),
        part,
        json: kernel.json,
        check,
        force,
        dry_run,
    };
    let run = args::Run {
        project,
        clean: kernel.clean,
        no_plugins: kernel.no_plugins,
        config: kernel.config,
        ..args::Run::default()
    };
    Ok(Start::Kernel(Box::new(run), Purpose::Chain(ChainJob::Tool(request))))
}
