//! `chain` with the schema of the example host of chain-syntax: no host
//! runs.

use std::path::{Path, PathBuf};
use std::process::Command;

fn schema() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../chain-syntax/tests/fixtures/schema.json")
}

/// Run `chain <args> --schema <the example schema>` in `dir`: the exit code
/// and what it printed.
fn chain(dir: &Path, args: &[&str]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_chain"))
        .current_dir(dir)
        .env_remove("CHAIN_SCHEMA")
        .args(args)
        .arg("--schema")
        .arg(schema())
        .output()
        .expect("chain runs");
    (output.status.code().expect("an exit code"), String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
fn check_lint_and_fmt_give_the_diagnostics_as_lines_or_json() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("bad.chain"), "chain 1\ncompressor ratio=loud\n").unwrap();
    std::fs::write(dir.path().join("lint.chain"), "chain 1\ncompressor   ratio=4\n").unwrap();
    std::fs::write(dir.path().join("good.chain"), "chain 1\ncompressor ratio=3\n").unwrap();
    let check = |args: &[&str]| chain(dir.path(), args);

    let (code, out) = check(&["check", "bad.chain"]);
    assert_eq!((code, out.lines().next().unwrap_or("")), (1, "bad.chain:2:12: error E203: `ratio` takes a number, not `loud`"));
    assert_eq!(check(&["check", "good.chain"]), (0, String::new()));

    let (code, out) = check(&["lint", "lint.chain", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    let first = &json["diagnostics"][0];
    assert_eq!((code, first["code"].as_str(), first["line"].as_u64(), first["column"].as_u64()), (0, Some("L004"), Some(2), Some(14)), "{out}");
    assert_eq!(first["fix"]["title"], "Remove the field", "{out}");

    assert_eq!(check(&["fmt", "lint.chain", "--check"]), (1, "lint.chain: not formatted\n".into()));
    assert_eq!(check(&["fmt", "lint.chain"]), (0, "chain 1\ncompressor\n".into()));
    assert_eq!(check(&["fmt", "good.chain", "--check", "--json"]).0, 0);
}

#[test]
fn with_no_schema_chain_says_how_to_give_one() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.chain"), "chain 1\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_chain"))
        .current_dir(dir.path())
        .env_remove("CHAIN_SCHEMA")
        .args(["check", "a.chain"])
        .output()
        .expect("chain runs");
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "chain: chain needs the schema of a host: give --schema FILE, --schema-command PROGRAM, or set $CHAIN_SCHEMA\n"
    );
}
