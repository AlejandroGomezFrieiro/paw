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

/// Write `text` to the file `name` in `dir`.
fn write(dir: &Path, name: &str, text: impl AsRef<[u8]>) {
    std::fs::write(dir.join(name), text).expect("a file of the test");
}

/// Run `paw chain <args> --no-plugins` in `dir`: the exit code, what it
/// printed and what it printed to the standard error.
fn run(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_paw"));
    sealed::seal(&mut command, dir).current_dir(dir).arg("chain").args(args).arg("--no-plugins");
    let output = command.output().expect("paw runs");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let code = output.status.code().unwrap_or_else(|| panic!("paw chain {args:?} ends with a signal: {stderr}"));
    (code, String::from_utf8_lossy(&output.stdout).into_owned(), stderr)
}

/// Run `paw chain <args> --clean --no-plugins` in `dir`: the exit code and
/// what it printed.
fn chain(dir: &Path, args: &[&str]) -> (i32, String) {
    let (code, stdout, _) = run(dir, &[args, &["--clean"]].concat());
    (code, stdout)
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
    write(&dir, "bad.chain", "chain 1\ncompressor ratio=loud\n");
    write(&dir, "lint.chain", "chain 1\ncompressor   ratio=2\n");
    write(&dir, "good.chain", "chain 1\ncompressor ratio=3\n");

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

/// A project folder `song` in `dir`, as paw saves it: the part Vox with a
/// compressor and a send of -9 dB into the part Verb.
fn song(dir: &Path) {
    let script = dir.join("make.lua");
    let make_song = "local vox = paw.add_part({ name = 'Vox' })\nvox:add_device('compressor')\n\
                     local verb = paw.add_part({ name = 'Verb' })\nvox.sends = { { target = verb.id, level = -9 } }\n\
                     paw.api.project_save(...)\n";
    std::fs::write(&script, make_song).expect("the script is written");
    let mut make = Command::new(env!("CARGO_BIN_EXE_paw"));
    sealed::seal(&mut make, dir).args(["--clean", "--no-plugins", "-l"]).arg(&script).arg(dir.join("song"));
    assert!(make.status().expect("paw runs").success(), "the project is made");
}

/// `text` with the `rev` of its header taken out, so that two prints compare
/// by what they say.
fn without_rev(text: &str) -> String {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let header = first.split(" rev=").next().unwrap_or(first);
    format!("{header}\n{rest}")
}

/// Each file under `dir` with its bytes.
fn files(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                out.insert(path.clone(), std::fs::read(&path).expect("a file"));
            }
        }
    }
    out
}

#[test]
fn print_gives_the_part_graph_of_a_part_and_apply_writes_an_edit_of_it_to_the_project_folder() {
    let dir = scratch("project");
    song(&dir);

    let (code, printed) = chain(&dir, &["print", "song", "Vox"]);
    assert_eq!(code, 0, "print: {printed}");
    let graph = "chain 2 \"Vox\"\nstrip #1\n  compressor #2\nsend #s1 level=-9dB\n#1 -> #s1\n#s1 -> @\"Verb\"\n#1 -> @\"Master\"\n";
    assert_eq!(without_rev(&printed), graph, "the part graph of Vox");

    write(&dir, "six.chain", printed.replace("level=-9dB", "level=-6dB"));
    let before = files(&dir.join("song"));
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "six.chain", "--dry-run"]), (0, "Vox: would change send To Verb -9 dB to -6 dB\n".into()));
    assert_eq!(files(&dir.join("song")), before, "a dry run changes nothing on disk");
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "six.chain"]), (0, "Vox: send To Verb -9 dB to -6 dB\n".into()), "saved in the project");
    let saved = files(&dir.join("song"));
    let sends: Vec<String> = saved
        .iter()
        .filter(|(path, _)| path.ends_with("devices.chain"))
        .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
        .filter(|text| text.contains("send "))
        .collect();
    assert_eq!(sends.len(), 1, "one devices.chain has the send: {sends:?}");
    assert!(sends[0].contains("level=-6dB"), "devices.chain keeps the new level: {}", sends[0]);
    let (code, after) = chain(&dir, &["print", "song", "Vox"]);
    assert_eq!((code, without_rev(&after)), (0, without_rev(&printed.replace("level=-9dB", "level=-6dB"))), "the part graph after the apply");
    write(&dir, "inserts.chain", "chain 1\ncompressor #2 ratio=6\n");
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "inserts.chain"]), (0, "applied: changed #2 ratio 2 to 6\n".into()), "a text of version 1 changes the inserts only");
    assert_eq!(chain(&dir, &["print", "song", "Nobody"]), (1, "the project has no part \"Nobody\"\n".into()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn apply_of_a_text_printed_before_a_change_is_refused_and_changes_no_byte_and_force_applies_it() {
    let dir = scratch("stale");
    song(&dir);
    let (_, printed) = chain(&dir, &["print", "song", "Vox"]);
    write(&dir, "six.chain", printed.replace("level=-9dB", "level=-6dB"));
    write(&dir, "three.chain", printed.replace("level=-9dB", "level=-3dB"));
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "six.chain"]), (0, "Vox: send To Verb -9 dB to -6 dB\n".into()));
    let before = files(&dir.join("song"));
    let stale = "Vox changed since this text was printed: print it again with `paw chain print Vox`, or apply with --force; nothing changed\n";
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "three.chain"]), (1, stale.into()), "a stale text is refused");
    assert_eq!(files(&dir.join("song")), before, "a stale apply changes no byte");
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "three.chain", "--force"]), (0, "Vox: send To Verb -6 dB to -3 dB\n".into()), "force applies it");
    let (_, again) = chain(&dir, &["print", "song", "Vox"]);
    write(&dir, "same.chain", again);
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "same.chain"]), (0, "Vox: no change\n".into()), "a print and an apply with no change between");
    write(&dir, "hand.chain", "chain 2 \"Vox\"\nstrip #1\n  compressor #2\nsend #s1 level=-9dB\n#1 -> #s1\n#s1 -> @\"Verb\"\n#1 -> @\"Master\"\n");
    assert_eq!(chain(&dir, &["apply", "song", "Vox", "hand.chain"]), (0, "Vox: send To Verb -3 dB to -9 dB\n".into()), "a text with no rev applies");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn apply_and_test_refuse_a_part_graph_with_an_error_say_its_line_and_code_and_change_nothing_on_disk() {
    let dir = scratch("refuse");
    song(&dir);
    let (_, printed) = chain(&dir, &["print", "song", "Vox"]);
    let bad = printed.replace("#s1 -> @\"Verb\"", "#s1 -> @\"Nobody\"");
    let line = bad.lines().position(|line| line.contains("Nobody")).expect("the bad line") + 1;
    write(&dir, "bad.chain", &bad);
    let before = files(&dir.join("song"));

    let error = format!("bad.chain:{line}:1: error E210: no part or lane \"Nobody\"\n");
    let (code, out) = chain(&dir, &["apply", "song", "Vox", "bad.chain"]);
    assert_eq!(code, 1, "the apply is refused: {out}");
    assert!(out.contains(&error), "the error names its line and its code: {out}");
    assert!(out.ends_with("nothing changed\n"), "{out}");
    assert_eq!(files(&dir.join("song")), before, "a refused apply changes nothing on disk");

    let (code, out) = chain(&dir, &["check", "bad.chain", "--project", "song", "--part", "Vox"]);
    assert_eq!(code, 1, "the check fails: {out}");
    assert!(out.contains(&error), "the check of the routes names the line and the code: {out}");
    assert_eq!(chain(&dir, &["check", "bad.chain"]).0, 0, "with no project, the path to another part is only a warning");

    let (code, out) = chain(&dir, &["test", "bad.chain", "--project", "song", "--part", "Vox"]);
    assert_eq!(code, 1, "the test fails: {out}");
    assert!(out.contains(&error), "the test names the line and the code of the error: {out}");
    assert!(out.ends_with("the text has an error: no check ran\n"), "{out}");
    assert_eq!(files(&dir.join("song")), before, "a test changes nothing on disk");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_renders_the_inserts_of_the_head_of_a_part_graph_with_the_bypass_of_each_device() {
    let dir = scratch("graph-test");
    song(&dir);
    let (_, printed) = chain(&dir, &["print", "song", "Vox"]);
    write(&dir, "vox.chain", format!("{printed}checks\n  gain pink -20dB = 0dB +- 6dB\n"));
    let (code, out) = chain(&dir, &["test", "vox.chain", "--project", "song", "--part", "Vox"]);
    assert_eq!(code, 0, "the part graph of a project passes its checks in that project: {out}");

    let half = "chain 2 \"Half\"\nstrip #1\n  gain gain=-6dB\n  gain gain=-6dB bypass=on\n#1 -> @\"Master\"\n\
                checks\n  gain pink -20dB = -6dB +- 0.5dB\n";
    write(&dir, "half.chain", half);
    let (code, out) = chain(&dir, &["test", "half.chain"]);
    assert_eq!(code, 0, "the second gain is bypassed: {out}");
    assert!(out.starts_with("half.chain:7: pass gain pink -20dB = -6dB +- 0.5dB"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_renders_a_test_signal_through_the_chain_and_says_each_check() {
    let dir = scratch("test");
    let checks = "checks\n  latency <= 1ms\n  gain pink -20dB = -6dB +- 0.5dB\n  peak <= -1dB\n  gain pink -20dB = 0dB +- 0.5dB\n";
    write(&dir, "half.chain", format!("chain 1\ngain gain=-6dB\n{checks}"));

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

#[test]
fn a_lint_of_an_extension_that_fails_stops_check_and_lint_with_one_line_and_no_traceback() {
    let dir = scratch("broken-lint");
    std::fs::create_dir_all(dir.join("config")).expect("a config folder");
    write(&dir.join("config"), "init.lua", "paw.chain.lint.add('X009', function() error('the lint is broken', 0) end)\n");
    write(&dir, "good.chain", "chain 1\ncompressor ratio=3\n");
    for verb in ["check", "lint"] {
        let (code, stdout, stderr) = run(&dir, &[verb, "good.chain", "--config", "config"]);
        assert_eq!((code, stdout.as_str()), (1, "good.chain: error: the lint X009 failed: the lint is broken\n"), "{verb}: {stderr}");
        assert!(!stderr.contains("traceback"), "{verb} prints no traceback: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_text_with_no_header_or_an_unknown_version_is_an_error_with_its_line_and_code_and_apply_refuses_it() {
    let dir = scratch("headers");
    song(&dir);
    write(&dir, "none.chain", "compressor ratio=3\n");
    write(&dir, "three.chain", "chain 3\ncompressor ratio=3\n");
    let before = files(&dir.join("song"));
    for file in ["none.chain", "three.chain"] {
        let (code, out) = chain(&dir, &["check", file]);
        assert_eq!(code, 1, "{file}: {out}");
        assert!(out.starts_with(&format!("{file}:1:")) && out.contains(": error E"), "{file}: the line and the code: {out}");
        let (code, out) = chain(&dir, &["apply", "song", "Vox", file]);
        assert_eq!(code, 1, "{file}: the apply is refused: {out}");
        assert!(out.starts_with(&format!("{file}:1:")), "{file}: {out}");
    }
    assert_eq!(files(&dir.join("song")), before, "a refused apply changes nothing on disk");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_text_of_version_1_with_a_part_is_checked_and_tested_as_the_inserts_of_a_strip() {
    let dir = scratch("version-1-part");
    song(&dir);
    write(&dir, "half.chain", "chain 1\ngain gain=-6dB\nchecks\n  gain pink -20dB = -6dB +- 0.5dB\n");
    assert_eq!(chain(&dir, &["check", "half.chain", "--project", "song", "--part", "Vox"]), (0, String::new()), "no route to check");
    let (code, out) = chain(&dir, &["test", "half.chain", "--project", "song", "--part", "Vox"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("half.chain:4: pass gain pink -20dB = -6dB +- 0.5dB"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
