//! The script of `paw doctor`: the doctor extension in the folder of what
//! comes with paw, else the copy that is built into the program, as the
//! runtime is.

use std::path::PathBuf;

use anyhow::Result;
use include_dir::{Dir, include_dir};
use paw_core::Kernel;

use crate::host::bundle_dir;

/// The modules of the doctor extension, built into the program.
static MODULES: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../extensions/doctor/lua");

/// The script that `paw doctor` runs, built into the program.
const SHELL: &str = include_str!("../../../extensions/doctor/shell.lua");

/// The name of the built-in script in a message.
const SHELL_NAME: &str = "doctor/shell.lua";

/// Where the script of `paw doctor` comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Script {
    /// `extensions/doctor/shell.lua` in the folder of what comes with
    /// paw ([`bundle_dir`]): an edit of the extension shows at once.
    File(PathBuf),
    /// The copy in the program, for a program with no such folder.
    BuiltIn,
}

impl Script {
    /// The file in the folder of what comes with paw, else the copy in the
    /// program.
    pub(crate) fn find() -> Self {
        bundle_dir()
            .map(|root| root.join("extensions/doctor/shell.lua"))
            .filter(|path| path.is_file())
            .map_or(Self::BuiltIn, Self::File)
    }

    /// The name of the script, for `arg[0]` and the log.
    pub(crate) fn name(&self) -> String {
        match self {
            Self::File(path) => path.to_string_lossy().into_owned(),
            Self::BuiltIn => SHELL_NAME.to_owned(),
        }
    }

    /// Run the script with its arguments, as `paw -l` runs one.
    pub(crate) fn run(&self, kernel: &mut Kernel, args: Vec<String>) -> Result<()> {
        match self {
            Self::File(path) => kernel.run_file(path, args),
            Self::BuiltIn => {
                for (module, source, chunk) in built_in_modules() {
                    kernel.eval(
                        "local module, source, chunk = ...\npackage.preload[module] = assert(loadstring(source, chunk))",
                        &[module.as_str(), source, chunk.as_str()],
                    )?;
                }
                kernel.run_source(&format!("={SHELL_NAME}"), SHELL, args)
            }
        }
    }
}

/// Each built-in module: its name for `require`, its source, and its
/// chunk name for messages.
fn built_in_modules() -> Vec<(String, &'static str, String)> {
    let mut modules = Vec::new();
    let mut folders = vec![&MODULES];
    while let Some(folder) = folders.pop() {
        folders.extend(folder.dirs());
        for file in folder.files() {
            let path = file.path();
            let (Some(source), Some("lua")) = (file.contents_utf8(), path.extension().and_then(|e| e.to_str())) else {
                continue;
            };
            let module = path.with_extension("").to_string_lossy().replace('/', ".");
            let module = module.strip_suffix(".init").map_or_else(|| module.clone(), str::to_owned);
            modules.push((module, source, format!("={}", path.display())));
        }
    }
    modules
}
