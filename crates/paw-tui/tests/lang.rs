//! `paw lang`: the tool process of the Teal compiler, as a person runs it.

use std::path::Path;

use paw_test_support::{scratch_in, sealed_command};

/// Run `paw lang <args>` in `dir`: the exit code, what it printed and
/// what it printed to the standard error.
fn lang(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let mut command = sealed_command(env!("CARGO_BIN_EXE_paw"), dir);
    command.current_dir(dir).arg("lang").args(args);
    let output = command.output().expect("paw runs");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let code = output.status.code().unwrap_or_else(|| panic!("paw lang {args:?} ends with a signal: {stderr}"));
    (code, String::from_utf8_lossy(&output.stdout).into_owned(), stderr)
}

/// `paw lang check` prints each type error with its file and line, and
/// `paw lang compile` prints the Lua, or the syntax error with its line.
#[test]
fn paw_lang_names_the_file_and_the_line_of_each_error_of_a_teal_file() {
    let dir = scratch_in(Path::new(env!("CARGO_TARGET_TMPDIR")), "lang-check");
    std::fs::write(dir.join("wrong.tl"), "local n: integer = paw.music.name(60)\nreturn n\n").unwrap();
    std::fs::write(dir.join("right.tl"), "local n: integer = 1\nreturn n\n").unwrap();
    std::fs::write(dir.join("broken.tl"), "local x = 1\nlocal function (\n").unwrap();

    let (code, out, _) = lang(&dir, &["check", "wrong.tl"]);
    assert_eq!(code, 1, "a file with an error");
    assert_eq!(out, "wrong.tl:1:34: error: in local declaration: n: got string, expected integer\n");
    assert_eq!(lang(&dir, &["check", "right.tl"]).0, 0, "a file with no error");

    let (code, out, _) = lang(&dir, &["compile", "right.tl"]);
    assert_eq!((code, out.trim()), (0, "local n = 1\nreturn n"));
    let (code, _, err) = lang(&dir, &["compile", "broken.tl"]);
    assert_eq!(code, 1);
    assert!(err.starts_with("paw: broken.tl: 2:"), "{err}");
}
