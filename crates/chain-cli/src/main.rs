//! `chain`: check, lint and format files of the chain language against
//! the schema of a host, with no host running.

mod report;

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use anyhow::{Context as _, Result, bail};
use chain_syntax::Schema;
use clap::{Args, Parser, Subcommand};

use report::Report;

/// Check, lint and format files of the chain language.
#[derive(Parser, Debug)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    verb: Verb,
}

#[derive(Subcommand, Debug)]
enum Verb {
    /// Print each error of a file: a line that does not parse, or a kind,
    /// a parameter or a value that the schema does not take
    Check(File),
    /// Print each error, warning and hint of a file, with the lints
    Lint(File),
    /// Print a file in its one layout
    Fmt(Fmt),
}

/// The options of every verb.
#[derive(Args, Debug)]
struct Common {
    /// The schema of the host: a JSON file. The default is the file that
    /// $CHAIN_SCHEMA names
    #[arg(long, value_name = "FILE", conflicts_with = "schema_command")]
    schema: Option<PathBuf>,
    /// The schema of the host: a program and its arguments in one word,
    /// which print it as JSON, such as `--schema-command "paw chain schema"`
    #[arg(long, value_name = "COMMAND")]
    schema_command: Option<String>,
    /// Give the result as JSON
    #[arg(long)]
    json: bool,
}

/// `chain check|lint FILE`: `-` reads the standard input.
#[derive(Args, Debug)]
struct File {
    file: PathBuf,
    #[command(flatten)]
    common: Common,
}

/// `chain fmt FILE [--check]`.
#[derive(Args, Debug)]
struct Fmt {
    file: PathBuf,
    /// Print nothing, and fail when the file is not in its layout
    #[arg(long)]
    check: bool,
    #[command(flatten)]
    common: Common,
}

fn read(file: &Path) -> Result<String> {
    if file == Path::new("-") {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text)?;
        return Ok(text);
    }
    std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))
}

fn schema(common: &Common) -> Result<Schema> {
    let text = match (&common.schema, &common.schema_command) {
        (Some(path), _) => std::fs::read_to_string(path).with_context(|| format!("cannot read the schema file {}", path.display()))?,
        (None, Some(command)) => run(&command.split_whitespace().map(str::to_owned).collect::<Vec<_>>())?,
        (None, None) => match std::env::var_os("CHAIN_SCHEMA") {
            Some(path) => std::fs::read_to_string(&path).with_context(|| format!("cannot read the schema file {}", path.to_string_lossy()))?,
            None => bail!("chain needs the schema of a host: give --schema FILE, --schema-command PROGRAM, or set $CHAIN_SCHEMA"),
        },
    };
    Schema::from_json(&text).map_err(|error| anyhow::anyhow!("the schema: {error}"))
}

/// What a program prints on its standard output.
fn run(words: &[String]) -> Result<String> {
    let shown = words.join(" ");
    let (program, arguments) = words.split_first().context("the schema command is empty")?;
    let output = Command::new(program).args(arguments).output().with_context(|| format!("cannot run the schema command `{shown}`"))?;
    if !output.status.success() {
        bail!("the schema command `{shown}` failed ({}): {}", output.status, String::from_utf8_lossy(&output.stderr).trim());
    }
    String::from_utf8(output.stdout).with_context(|| format!("the schema command `{shown}` printed text that is not UTF-8"))
}

fn main() -> ExitCode {
    match run_verb(Cli::parse().verb) {
        Ok((out, code)) => {
            print!("{out}");
            ExitCode::from(code)
        }
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "chain: {error:#}");
            ExitCode::from(2)
        }
    }
}

/// The text to print and the exit code of a verb.
fn run_verb(verb: Verb) -> Result<(String, u8)> {
    match verb {
        Verb::Check(file) => {
            let (text, schema) = (read(&file.file)?, schema(&file.common)?);
            let parsed = chain_syntax::check_text(&text, &schema, None);
            let errors: Vec<_> = parsed.diagnostics.into_iter().filter(chain_syntax::Diagnostic::is_error).collect();
            Ok(Report::new(&file.file, &text, &errors).print(file.common.json, |d| d.is_error()))
        }
        Verb::Lint(file) => {
            let (text, schema) = (read(&file.file)?, schema(&file.common)?);
            let parsed = chain_syntax::lint_text(&text, &schema, None);
            Ok(Report::new(&file.file, &text, &parsed.diagnostics).print(file.common.json, |d| d.severity() != chain_syntax::Severity::Hint))
        }
        Verb::Fmt(fmt) => {
            let (text, schema) = (read(&fmt.file)?, schema(&fmt.common)?);
            match chain_syntax::format_with(&text, &schema) {
                Err(found) => Ok(Report::new(&fmt.file, &text, &found).print(fmt.common.json, |_| true)),
                Ok(formatted) => Ok(report::formatted(&fmt.file, &text, &formatted, fmt.check, fmt.common.json)),
            }
        }
    }
}
