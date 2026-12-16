//! `paw lang`: the tool process of the Teal compiler (`paw_core::lang_tool`).
//! A running paw starts `paw lang request` for each compile and check; a
//! person runs `paw lang check` and `paw lang compile`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use paw_core::lang_tool::{self, LangAnswer, LangProblemKind, LangRequest, LangVerb};

use crate::args::{LangCheck, LangCommand};

/// Run a command of `paw lang` under the bounds of the tool process, and
/// give its exit code. A process without the bounds runs itself again with
/// them: the bounds must hold from the start of the process.
pub(crate) fn run(command: LangCommand, config_dir: &Path) -> Result<i32> {
    if !lang_tool::bounded() {
        return again_bounded();
    }
    match command {
        LangCommand::Request => {
            lang_tool::serve_stdio()?;
            Ok(0)
        }
        LangCommand::Check(check) => check_files(&check, config_dir),
        LangCommand::Compile { file } => compile_file(&file, config_dir),
    }
}

/// Run this command line again in a process with the bounds of the tool
/// process, and give its exit code.
fn again_bounded() -> Result<i32> {
    let program = std::env::current_exe().context("the path of paw")?;
    let status = lang_tool::bounded_command(&program)
        .args(std::env::args_os().skip(1))
        .status()
        .context("paw lang with its bounds")?;
    if let Some(code) = status.code() {
        return Ok(code);
    }
    crate::host::say(&lang_tool::failure(status, &[]));
    Ok(1)
}

/// A request with the search path of a paw that loads a file: the user's
/// modules, the runtime on disk (`PAW_RUNTIME`), the `include` folders and
/// the current folder.
fn request(verb: LangVerb, config_dir: &Path, include: &[PathBuf]) -> LangRequest {
    let runtime = std::env::var_os("PAW_RUNTIME").map(|dir| PathBuf::from(dir).join("lua"));
    let dirs = std::iter::once(config_dir.join("lua")).chain(runtime).chain(include.iter().cloned());
    let mut path: Vec<String> = dirs
        .flat_map(|dir| [format!("{}/?.lua", dir.display()), format!("{}/?/init.lua", dir.display())])
        .collect();
    path.extend(["./?.lua".to_string(), "./?/init.lua".to_string()]);
    LangRequest {
        verb,
        path: path.join(";"),
        file: None,
        source: None,
        files: Vec::new(),
        root: None,
        include: include.iter().map(|dir| dir.display().to_string()).collect(),
        loader: false,
        compare: false,
    }
}

/// `paw lang check`: each problem on a line; exit code 1 when there is one.
fn check_files(check: &LangCheck, config_dir: &Path) -> Result<i32> {
    let mut asked = request(LangVerb::Check, config_dir, &check.include);
    asked.files = check.files.iter().map(|file| file.display().to_string()).collect();
    asked.loader = !check.tlconfig;
    asked.compare = check.compare;
    let answer = lang_tool::serve(&asked).map_err(anyhow::Error::msg)?;
    for problem in &answer.problems {
        let kind = match problem.kind {
            LangProblemKind::Error => "error",
            LangProblemKind::Warning => "warning",
        };
        println!("{}:{}:{}: {kind}: {}", problem.file, problem.line, problem.col, problem.msg);
    }
    Ok(i32::from(!answer.problems.is_empty()))
}

/// `paw lang compile`: the Lua on the standard output, or the error with
/// the file and its line; exit code 1 then.
fn compile_file(file: &Path, config_dir: &Path) -> Result<i32> {
    let mut asked = request(LangVerb::Compile, config_dir, &[]);
    asked.source = Some(std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?);
    asked.file = Some(file.display().to_string());
    match lang_tool::serve(&asked).map_err(anyhow::Error::msg)? {
        LangAnswer { code: Some(code), .. } => {
            print!("{code}");
            Ok(0)
        }
        LangAnswer { error, .. } => {
            crate::host::say(&format!("{}: {}", file.display(), error.unwrap_or_else(|| "does not compile".to_string())));
            Ok(1)
        }
    }
}
