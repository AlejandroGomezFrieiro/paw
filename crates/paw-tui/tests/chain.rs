//! `paw chain`: the schema of paw for other tools, and the verbs that
//! check, lint, format, print and apply a text of the chain language.

mod sealed;

use std::path::{Path, PathBuf};
use std::process::Command;

/// A folder of this test's own under the target folder.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("chain-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir
}

/// Run `paw chain <args> --clean --no-plugins` in `dir`: the exit code and
/// what it printed.
fn chain(dir: &Path, args: &[&str]) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_paw"));
    sealed::seal(&mut command, dir).current_dir(dir).arg("chain").args(args).args(["--clean", "--no-plugins"]);
    let output = command.output().expect("paw runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let code = output.status.code().unwrap_or_else(|| panic!("paw chain {args:?} ends with a signal: {stderr}"));
    (code, String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
fn paw_chain_schema_prints_the_schema_of_paw_as_json() {
    let dir = scratch("schema");
    let (code, stdout) = chain(&dir, &["schema"]);
    assert_eq!(code, 0, "paw chain schema fails");
    let schema = chain_syntax::Schema::from_json(&stdout).expect("the output is a chain schema");
    assert_eq!(schema.host, "paw");
    assert!(schema.device("compressor").is_some(), "a built-in device is in the schema");
    assert!(schema.split("band").is_some(), "a kind of split is in the schema");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_lint_and_fmt_of_a_file_give_the_diagnostics_as_lines_or_json() {
    let dir = scratch("file");
    std::fs::write(dir.join("bad.chain"), "chain 1\ncompressor ratio=loud\n").unwrap();
    std::fs::write(dir.join("lint.chain"), "chain 1\ncompressor   ratio=2\n").unwrap();
    std::fs::write(dir.join("good.chain"), "chain 1\ncompressor ratio=3\n").unwrap();

    let (code, out) = chain(&dir, &["check", "bad.chain"]);
    assert_eq!((code, out.lines().next().unwrap_or("")), (1, "bad.chain:2:12: error E203: `ratio` takes a number, not `loud`"));
    assert_eq!(chain(&dir, &["check", "good.chain"]), (0, String::new()), "a good file");

    let (code, out) = chain(&dir, &["lint", "lint.chain", "--json"]);
    assert_eq!(code, 0, "a hint does not fail the lint: {out}");
    let json: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    let first = &json["diagnostics"][0];
    assert_eq!((first["code"].as_str(), first["line"].as_u64(), first["column"].as_u64()), (Some("L004"), Some(2), Some(14)), "{out}");
    assert_eq!(first["fix"]["edits"][0]["text"], "", "the fix takes the field away: {out}");

    assert_eq!(chain(&dir, &["fmt", "lint.chain", "--check"]), (1, "lint.chain: not formatted\n".into()));
    assert_eq!(chain(&dir, &["fmt", "lint.chain"]), (0, "chain 1\ncompressor\n".into()), "the formatter leaves out a default");
    assert_eq!(chain(&dir, &["fmt", "good.chain", "--check"]), (0, String::new()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn print_and_apply_work_on_a_part_of_a_project_and_refuse_a_stale_rev() {
    let dir = scratch("project");
    let script = dir.join("make.lua");
    std::fs::write(&script, "local t = paw.add_part({ name = 'Vox' })\nt:add_device('compressor')\npaw.api.project_save(...)\n").unwrap();
    let mut make = Command::new(env!("CARGO_BIN_EXE_paw"));
    sealed::seal(&mut make, &dir).args(["--clean", "--no-plugins", "-l"]).arg(&script).arg(dir.join("song"));
    assert!(make.status().expect("paw runs").success(), "the project is made");

    let (code, printed) = chain(&dir, &["print", "song", "Vox"]);
    assert_eq!(code, 0, "print: {printed}");
    let (header, body) = printed.split_once('\n').unwrap();
    assert!(header.starts_with("chain 1 \"Vox\" rev="), "the header: {header}");
    let id = body.trim().strip_prefix("compressor #").expect("the compressor and its id").to_owned();

    std::fs::write(dir.join("six.chain"), printed.replace(&format!("#{id}"), &format!("#{id} ratio=6"))).unwrap();
    std::fs::write(dir.join("eight.chain"), printed.replace(&format!("#{id}"), &format!("#{id} ratio=8"))).unwrap();
    let change = |ratio| format!("changed #{id} ratio 2 to {ratio}");
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "six.chain", "--dry-run"]), (0, format!("would apply: {}\n", change(6))));
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "six.chain"]), (0, format!("applied: {}\n", change(6))), "saved in the project");

    let (code, out) = chain(&dir, &["apply", "song", "Vox", "eight.chain", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert_eq!((code, &json["stale"], &json["applied"]), (1, &serde_json::Value::Bool(true), &serde_json::Value::Bool(false)), "{out}");
    let (code, out) = chain(&dir, &["apply", "song", "Vox", "eight.chain", "--force"]);
    assert_eq!((code, out), (0, format!("applied: changed #{id} ratio 6 to 8\n")), "--force applies over the newer chain");
    assert_eq!(chain(&dir, &["print", "song", "Nobody"]), (1, "the project has no part \"Nobody\"\n".into()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_renders_a_test_signal_through_the_chain_and_says_each_check() {
    let dir = scratch("test");
    let checks = "checks\n  latency <= 1ms\n  gain pink -20dB = -6dB +- 0.5dB\n  peak <= -1dB\n  gain pink -20dB = 0dB +- 0.5dB\n";
    std::fs::write(dir.join("half.chain"), format!("chain 1\ngain gain=-6dB\n{checks}")).unwrap();

    let (code, out) = chain(&dir, &["test", "half.chain"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(code, 1, "a check fails: {out}");
    assert!(lines[0].starts_with("half.chain:4: pass latency <= 1ms (measured 0.00ms)"), "{out}");
    assert!(lines[1].starts_with("half.chain:5: pass gain pink -20dB = -6dB +- 0.5dB"), "{out}");
    assert!(lines[2].starts_with("half.chain:6: pass peak <= -1dB"), "{out}");
    assert!(lines[3].starts_with("half.chain:7: FAIL gain pink -20dB = 0dB +- 0.5dB"), "{out}");
    assert_eq!(lines[4], "1 of 4 checks fail");
    let _ = std::fs::remove_dir_all(&dir);
}
