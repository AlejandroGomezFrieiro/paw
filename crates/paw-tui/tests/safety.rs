//! A take survives what ends it badly: a disk that will take no more, and the
//! program being killed in the middle of it.

#![expect(clippy::unwrap_used, reason = "test code: a failed unwrap is a failed test")]

use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use paw_test_support::{Scratch, scratch_in, sealed_command};

fn scratch(name: &str) -> Scratch {
    scratch_in(Path::new(env!("CARGO_TARGET_TMPDIR")), &format!("safety-{name}"))
}

/// `paw --no-plugins <args> -l <script> <dir>`, sealed in `dir`.
fn paw(dir: &Path, script: &str, args: &[&Path]) -> Command {
    paw_plugins(dir, script, args, false)
}

/// The same, with plugins found as the program finds them, if `plugins`.
fn paw_plugins(dir: &Path, script: &str, args: &[&Path], plugins: bool) -> Command {
    let file = dir.join(format!("script-{}.lua", script.len()));
    std::fs::write(&file, script).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut command = sealed_command(env!("CARGO_BIN_EXE_paw"), dir);
    command.current_dir(&root);
    if !plugins {
        command.arg("--no-plugins");
    }
    command.args(args).arg("-l").arg(&file).arg(dir);
    command
}

const RECORD: &str = r#"
local api = paw.api
local dir = ...
api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
local mic = paw.add_part({ name = "mic" })
mic.input, mic.armed = "1", true
paw.project.save(dir .. "/song")
"#;

#[test]
fn a_disk_that_fills_up_stops_the_take_and_keeps_it() {
    let dir = scratch("full");
    let script = format!(
        r#"{RECORD}
paw.transport.record()
-- The take stops by itself, and its clip comes after.
while paw.transport.playing or paw.api.transport_get().closing > 0 do paw.wait(100) end
paw.flush()
local clips = mic:clips()
print("playing", tostring(paw.transport.playing))
print("clips", #clips)
print("beats", clips[1] and clips[1].length or 0)
for _, m in ipairs(paw.ui.messages()) do print("message", m.text) end
"#
    );
    let mut command = paw(&dir, &script, &[&[Path::new("--clean")], STEPPED.map(Path::new).as_slice()].concat());
    // Files may grow to 600 kB: about three seconds of a mono take.
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        command.pre_exec(|| {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            let limit = libc::rlimit {
                rlim_cur: 600_000,
                rlim_max: 600_000,
            };
            libc::setrlimit(libc::RLIMIT_FSIZE, &raw const limit);
            Ok(())
        });
    }
    let out = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("playing\tfalse"),
        "the transport stopped:\n{stdout}"
    );
    assert!(stdout.contains("clips\t1"), "the take is a clip:\n{stdout}");
    let beats: f64 = stdout
        .lines()
        .find_map(|l| l.strip_prefix("beats\t"))
        .and_then(|b| b.parse().ok())
        .unwrap();
    // 600 kB of 4-byte mono samples at 48 kHz is 3.1 s, 6.2 beats at 120 bpm.
    assert!(
        (beats - 6.25).abs() < 0.1,
        "with what fitted on the disk: {beats} beats"
    );
    assert!(
        stdout.contains("recording stopped") && stdout.contains("too large"),
        "the user is told why:\n{stdout}"
    );
}

/// A `.clap` whose loading runs `body` (C) first: a library that kills or
/// stalls whatever loads it.
fn bad_plugin(dir: &Path, name: &str, body: &str) -> PathBuf {
    let source = dir.join(format!("{name}.c"));
    std::fs::write(
        &source,
        format!(
            "#include <fcntl.h>\n#include <signal.h>\n#include <unistd.h>\n__attribute__((constructor)) static void load(void) {{ {body} }}\n"
        ),
    )
    .unwrap();
    let out = dir.join("clap").join(format!("{name}.clap"));
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    let status = Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .arg(&out)
        .arg(&source)
        .status()
        .expect("a C compiler");
    assert!(status.success());
    out
}

/// `script` in a program that finds the CLAP plugins of `dir`, and no others.
fn with_plugins_of(dir: &Path, script: &str) -> Command {
    let mut command = paw_plugins(dir, script, &[Path::new("--clean")], true);
    command.env_remove("PAW_TEST_PLUGINS");
    command.env("CLAP_PATH", dir.join("clap")).env("VST3_PATH", dir.join("none")).env("LV2_PATH", dir.join("none"));
    command
}

const MESSAGES: &str = r#"
paw.flush()
for _, m in ipairs(paw.ui.messages()) do print("message", m.text) end
"#;

#[test]
fn plugin_files_that_failed_are_skipped_until_rescanned() {
    let dir = scratch("scan");
    std::fs::create_dir_all(dir.join("clap")).unwrap();
    std::fs::write(
        dir.join("clap/notalibrary.clap"),
        b"this is not a shared library",
    )
    .unwrap();
    bad_plugin(&dir, "killed", "kill(getpid(), SIGKILL);");
    let run = |script: &str| {
        let out = with_plugins_of(&dir, script).output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "{stdout}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        stdout
    };
    let first = run(MESSAGES);
    assert!(
        !first.contains("skipped"),
        "the first start looks into both:\n{first}"
    );
    let second = run(MESSAGES);
    assert!(
        second.contains("skipped 2 plugin files")
            && second.contains("killed.clap")
            && second.contains("notalibrary.clap"),
        "the second start says what it skipped, in one line:\n{second}"
    );
    // Asked, it looks again: and finds them failing again.
    let rescan = format!(
        "{MESSAGES}\nlocal notes = {{}}\npaw.on('plugins.rescanned', function(e) notes = e.notes end)\npaw.api.plugins_rescan('killed')\npaw.api.settle()\nprint('notes', #notes)\nfor _, n in ipairs(notes) do print('note', n) end"
    );
    let third = run(&rescan);
    assert!(
        third.contains(
            "note\tskipped 1 plugin file that failed when looked into before (notalibrary.clap)"
        ),
        "only the named one is looked into again:\n{third}"
    );
    assert!(
        third.contains("crashed while it was looked into"),
        "and it crashes again:\n{third}"
    );
}

#[test]
fn a_plugin_file_being_scanned_when_the_program_is_killed_is_skipped_next_time() {
    let dir = scratch("scan-killed");
    let loading = dir.join("loading");
    let fifo = std::ffi::CString::new(loading.to_str().unwrap()).unwrap();
    // SAFETY: `fifo` is a string that ends in a zero byte.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0, "a fifo");
    bad_plugin(
        &dir,
        "stalls",
        &format!("int fd = open(\"{}\", O_WRONLY); write(fd, \"x\", 1); close(fd); sleep(6);", loading.display()),
    );
    let mut child = with_plugins_of(&dir, MESSAGES).stdout(Stdio::null()).spawn().unwrap();
    assert_eq!(std::fs::read(&loading).unwrap(), b"x", "the plugin file is being looked into");
    child.kill().unwrap();
    child.wait().unwrap();

    let out = with_plugins_of(&dir, MESSAGES).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("skipped 1 plugin file") && stdout.contains("stalls.clap"),
        "the second start skips it and says so:\n{stdout}"
    );
}

#[test]
fn a_panic_in_the_program_keeps_a_safety_copy() {
    let dir = scratch("panic");
    let script = r#"
paw.add_part({ name = "Unsaved idea" })
paw.flush()
paw.api.test_panic("a bug in the program")
"#;
    let out = paw(&dir, script, &[Path::new("--clean")]).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "the program ends");
    assert!(
        stderr.contains("a bug in the program"),
        "with the panic's message:\n{stderr}"
    );
    assert!(
        stderr.contains("`:recover` opens it"),
        "and where the copy is:\n{stderr}"
    );
    let recovery = dir.join("xdg/state/paw/recovery");
    let copies: Vec<_> = std::fs::read_dir(&recovery).unwrap().flatten().collect();
    assert_eq!(copies.len(), 1, "one copy in {}", recovery.display());
    let text = std::fs::read_to_string(copies[0].path()).unwrap();
    assert!(
        text.contains("Unsaved idea"),
        "the copy has the unsaved work"
    );

    // The next start offers it, and it opens.
    let check = r#"
local list = paw.autosave.left_behind()
print("left", #list)
paw.commands.exec("recover 1")
print("part", paw.parts()[1].name)
"#;
    let out = paw(&dir, check, &[Path::new("--clean")]).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("left\t1") && stdout.contains("part\tUnsaved idea"),
        "{stdout}"
    );
}

#[test]
fn a_take_cut_off_by_a_kill_comes_back_from_the_safety_copy_and_after_the_folder_moved() {
    let dir = scratch("killed");
    std::fs::create_dir_all(dir.join("proj")).unwrap();
    let script = r#"
local dir = ...
paw.api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
local mic = paw.add_part({ name = "mic" })
mic.input, mic.armed = "1", true
paw.project.save(dir .. "/proj/song")
paw.opt.autosave = 60
"#;
    crash(&dir, &format!("{script}{TAKE_ON_DISK}"));
    let copied = Command::new("cp").arg("-a").arg(dir.join("proj")).arg(dir.join("moved")).status().unwrap();
    assert!(copied.success());
    let beats = |stdout: &str| -> f64 {
        stdout.lines().find_map(|l| l.strip_prefix("beats\t")).and_then(|b| b.parse().ok()).unwrap()
    };
    let run = |script: &str, song: &Path| {
        let out = paw(&dir, script, &[STEPPED.map(Path::new).as_slice(), &[song]].concat()).output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(out.status.success(), "{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
        stdout
    };

    let in_place = run(
        r#"
local dir = ...
paw.flush()
for _, m in ipairs(paw.ui.messages()) do print("message", m.text) end
print("orphans", #paw.autosave.orphan_takes())
for i, c in ipairs(paw.autosave.choices()) do
  if not c.take and c.path == dir .. "/proj/song/project.toml" then
    paw.commands.exec("recover " .. i)
    break
  end
end
local clips = paw.parts()[1]:clips()
print("part", paw.parts()[1].name, #clips)
print("beats", clips[1] and clips[1].length or 0)
"#,
        &dir.join("proj/song"),
    );
    assert!(in_place.contains("orphans\t1"), "the take file is offered:\n{in_place}");
    assert!(in_place.contains("recorded take in media/"), "and named on opening:\n{in_place}");
    assert!(in_place.contains("part\tmic\t1"), "the safety copy puts it back on its part:\n{in_place}");
    assert!(
        (2.0..=7.5).contains(&beats(&in_place)),
        "the header held a second when the program was killed, and is at most two seconds behind:\n{in_place}"
    );

    let moved = run(
        r#"
paw.flush()
local takes = paw.autosave.orphan_takes()
print("orphans", #takes)
if takes[1] then paw.autosave.import_take(takes[1].file) end
local mic = paw.parts()[1]
print("part", mic.name, #mic:clips())
print("beats", mic:clips()[1] and mic:clips()[1].length or 0)
"#,
        &dir.join("moved/song"),
    );
    assert!(moved.contains("orphans\t1"), "the take is offered in the moved folder:\n{moved}");
    assert!(moved.contains("part\tmic\t1"), "and lands on its part:\n{moved}");
    assert!((2.0..=7.5).contains(&beats(&moved)), "with what was recorded:\n{moved}");
}

/// The manual clock and the stepped audio backend: the program moves time
/// only when a script waits.
const STEPPED: [&str; 4] = ["--clock", "manual", "--audio", "step"];

/// Run `script` with the manual clock and the stepped audio backend until it
/// prints `ready`, then kill the program, as a crash would end it. Gives the
/// lines it printed.
fn crash(dir: &Path, script: &str) -> String {
    let stepped = STEPPED.map(Path::new);
    let mut command = paw(dir, script, &stepped);
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = command.spawn().unwrap();
    let mut out = String::new();
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let line = line.unwrap();
        if line == "ready" {
            break;
        }
        out.push_str(&line);
        out.push('\n');
    }
    child.kill().unwrap();
    child.wait().unwrap();
    out
}

/// Record until the header of the take file counts a second of sound, then
/// print `ready` and wait for the kill of [`crash`].
const TAKE_ON_DISK: &str = r#"
local files
paw.on("transport.record", function(e) files = e.files end)
paw.transport.record()
paw.flush()
local function counted()
  local handle = io.open(files[1], "rb")
  local b1, b2, b3, b4 = handle:read(44):byte(41, 44)
  handle:close()
  return b1 + b2 * 256 + b3 * 65536 + b4 * 16777216
end
while counted() < 48000 * 4 do paw.wait(100) end
print("ready")
io.stdout:flush()
io.read()
"#;

/// A script's lines that start with `key` and a tab, without them.
fn printed<'a>(out: &'a str, key: &str) -> Vec<&'a str> {
    out.lines().filter_map(|l| l.strip_prefix(key)?.strip_prefix('\t')).collect()
}

const OPENED: &str = r#"
local names = {}
for _, p in ipairs(paw.parts()) do
  local clip = p:clips()[1]
  names[#names + 1] = p.name .. ":" .. (clip and string.format("%.1f", clip.length) or "-")
end
print("parts", table.concat(names, ","))
"#;

const RECOVER: &str = r#"
paw.flush()
for _, m in ipairs(paw.ui.messages()) do print("message", m.text) end
print("picker", paw.ui.float and paw.ui.float.title or "none")
print("left", #paw.autosave.left_behind())
paw.api.input_keys(paw.keymap.parse(":" .. RECOVER .. "<CR>"))
paw.flush()
"#;

fn recover(how: &str, then: &str) -> String {
    format!("{}\n{OPENED}\n{then}", RECOVER.replace("RECOVER", &format!("{how:?}")))
}

#[test]
fn a_recovered_copy_and_its_take_come_back_again_after_a_second_crash() {
    let dir = scratch("second-crash");
    std::fs::create_dir_all(dir.join("proj")).unwrap();
    let first = r#"
local dir = ...
paw.api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
local mic = paw.add_part({ name = "mic" })
mic.input, mic.armed = "1", true
paw.project.save(dir .. "/proj/song")
paw.add_part({ name = "Unsaved idea" })
paw.api.undo_checkpoint()
"#;
    crash(&dir, &format!("{first}{TAKE_ON_DISK}"));
    let second = crash(&dir, &recover("recover 1", "print('ready') io.stdout:flush() io.read()"));
    assert!(
        printed(&second, "message").iter().any(|m| m.starts_with("song, ") && m.contains("was left unsaved")),
        "the start names the copy that was left:\n{second}"
    );
    assert_eq!(printed(&second, "picker"), ["none"], "a script gets no picker, so its own keys act:\n{second}");
    let parts = printed(&second, "parts");
    assert!(
        parts.len() == 1 && parts[0].starts_with("mic:") && !parts[0].starts_with("mic:-") && parts[0].ends_with(",Unsaved idea:-"),
        "the copy opens with the take on its part:\n{second}"
    );

    let third = run_to_end(
        &dir,
        &recover("recover 1 offline", "paw.commands.exec('w') paw.flush()"),
    );
    assert_eq!(printed(&third, "left"), ["1"], "the second crash left the same copy, and only it:\n{third}");
    assert_eq!(printed(&third, "parts"), parts, "which opens again with the same edits and take:\n{third}");
    assert_eq!(copies(&dir), 0, "a save removes the copy that the project came from");
}

/// Record notes on a part of a saved project with no other change: one that
/// ends, and one that is held.
const NOTES: &str = r#"
local dir = ...
paw.api.engine_restart({ test_midi = { "Keys A" } })
local keys = paw.add_part({ name = "keys" })
keys.midi_input, keys.armed = { port = "Keys A" }, true
paw.project.save(dir .. "/song")
paw.opt.autosave = 2
paw.transport.record()
local function send(event)
  event.port, event.channel = "Keys A", 1
  paw.midi.inject(event)
end
paw.wait(500)
send({ type = "note_on", pitch = 60, velocity = 100 })
paw.wait(500)
send({ type = "note_off", pitch = 60 })
send({ type = "note_on", pitch = 64, velocity = 100 })
"#;

const NOTES_OPENED: &str = r#"
for _, clip in ipairs(paw.parts()[1]:clips()) do
  for _, note in ipairs(paw.api.clip_notes(clip.id)) do
    print("note", string.format("%d from %.1f, %s", note.pitch, clip.start + note.start, note.length > 0.4 and "long" or "short"))
  end
end
"#;

#[test]
fn a_take_of_notes_comes_back_however_the_program_ended() {
    let killed = scratch("notes-killed");
    crash(&killed, &format!("{NOTES}paw.wait(2100) paw.autosave.wait() print('ready') io.stdout:flush() io.read()"));

    let panicked = scratch("notes-panic");
    let script = format!("{NOTES}paw.wait(500) paw.api.test_panic('a bug')");
    let out = paw(&panicked, &script, &STEPPED.map(Path::new)).output().unwrap();
    assert!(!out.status.success(), "the program ends");

    let left = scratch("notes-quit");
    let file = left.join("take.lua");
    std::fs::write(&file, format!("{NOTES}paw.wait(500)").replace("...", &format!("{:?}", left.to_str().unwrap()))).unwrap();
    run_keys(&left, &format!("<Esc>:lua dofile('{}')<CR>:q<CR>", file.display()));

    for (what, dir) in [("a kill", &killed), ("a panic", &panicked), (":q", &left)] {
        let out = run_to_end(dir, &recover("recover 1", NOTES_OPENED));
        assert_eq!(printed(&out, "note"), ["60 from 1.0, long", "64 from 2.0, long"], "after {what}:\n{out}");
    }
}

#[test]
fn a_quit_during_a_take_leaves_a_copy_only_of_notes_that_q_does_not_throw_away() {
    let start = NOTES.split("paw.wait(500)").next().unwrap();
    let rows = [(":q", NOTES, 1), (":q!", NOTES, 0), (":q", start, 0)];
    for (i, (quit, script, want)) in rows.into_iter().enumerate() {
        let dir = scratch(&format!("take-quit-{i}"));
        let script = script.replace("...", &format!("{:?}", dir.to_str().unwrap()));
        let file = dir.join("take.lua");
        std::fs::write(&file, format!("{script}paw.wait(5000)\nio.stdout:write('take\\t', paw.api.transport_get().take, '\\n')")).unwrap();
        let out = run_keys(&dir, &format!("<Esc>:lua dofile('{}')<CR>{quit}<CR>", file.display()));
        assert_eq!(printed(&out, "take"), ["1"], "row {i}: the take records:\n{out}");
        let list = "print('left', #paw.autosave.left_behind())";
        assert_eq!(printed(&run_to_end(&dir, list), "left"), [want.to_string()], "row {i}: {quit}");
    }
}

#[test]
fn a_kill_while_a_copy_is_written_leaves_the_copy_before_it() {
    let dir = scratch("killed-in-copy");
    let blocked = r#"
paw.wait(2100)
paw.autosave.wait()
local file = paw.autosave.file()
send({ type = "note_on", pitch = 67, velocity = 100 })
paw.wait(100)
os.execute("mkfifo '" .. file .. ".tmp'")
print("queued", paw.autosave.copy())
print("file", file)
print("ready")
io.stdout:flush()
io.read()
"#;
    let out = crash(&dir, &format!("{NOTES}{blocked}"));
    let file = PathBuf::from(printed(&out, "file")[0]);
    assert_eq!(printed(&out, "queued"), [file.to_str().unwrap()], "a copy with the third note is written:\n{out}");
    let whole = std::fs::read(&file).unwrap();
    let part = file.with_file_name(format!("{}.tmp", file.file_name().unwrap().to_str().unwrap()));
    std::fs::remove_file(&part).unwrap();
    std::fs::write(&part, &whole[..whole.len() / 2]).unwrap();
    let out = run_to_end(&dir, &recover("recover 1", NOTES_OPENED));
    assert_eq!(printed(&out, "left"), ["1"], "{out}");
    assert_eq!(printed(&out, "note"), ["60 from 1.0, long", "64 from 2.0, long"], "the notes of the copy before it:\n{out}");
}

#[test]
fn a_recovered_project_that_was_never_saved_comes_back_again_until_quit_without_it() {
    let dir = scratch("second-crash-untitled");
    let first = r#"
paw.add_part({ name = "Idea" })
paw.api.undo_checkpoint()
paw.autosave.copy()
paw.autosave.wait()
print("ready")
io.stdout:flush()
io.read()
"#;
    crash(&dir, first);
    let second = crash(&dir, &recover("recover 1", "print('ready') io.stdout:flush() io.read()"));
    assert_eq!(printed(&second, "parts"), ["Idea:-"], "the copy opens:\n{second}");
    let third = run_keys(
        &dir,
        concat!(
            "<Esc>",
            r":lua io.stdout:write('left\t' .. #paw.autosave.left_behind() .. '\n')<CR>",
            ":recover 1<CR>",
            r":lua io.stdout:write('parts\t' .. paw.parts()[1].name .. ':-\n')<CR>",
            ":q!<CR>",
        ),
    );
    assert_eq!(printed(&third, "left"), ["1"], "the second crash left the same copy:\n{third}");
    assert_eq!(printed(&third, "parts"), ["Idea:-"], "which opens again:\n{third}");
    assert_eq!(copies(&dir), 0, ":q! throws the copy away");
}

#[test]
fn a_session_that_ends_while_its_copy_is_written_leaves_the_whole_copy() {
    let dir = scratch("end-during-copy");
    let script = r#"
paw.add_part({ name = "Written at the end" })
paw.api.undo_checkpoint()
print("queued", paw.autosave.copy() ~= nil)
"#;
    let out = run_to_end(&dir, script);
    assert_eq!(printed(&out, "queued"), ["true"], "the copy waits for its job when the script ends:\n{out}");
    let recovery = dir.join("xdg/state/paw/recovery");
    let names: Vec<String> =
        std::fs::read_dir(&recovery).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(names.len() == 1 && names[0].ends_with(".json"), "one copy and no file half written: {names:?}");
    let text = std::fs::read_to_string(recovery.join(&names[0])).unwrap();
    assert!(text.starts_with("{\"recovery\":") && text.contains("Written at the end"), "the whole copy");
}

/// Start the program with no script and type `keys`, as a person does at the
/// start: `Esc` first closes the list of copies to recover. Gives what it printed.
fn run_keys(dir: &Path, keys: &str) -> String {
    let out = sealed_command(env!("CARGO_BIN_EXE_paw"), dir)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["--headless", "--no-plugins"])
        .args(STEPPED)
        .args(["--keys", keys])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
    stdout
}

/// Run `script` with the manual clock until it ends, and give what it printed.
fn run_to_end(dir: &Path, script: &str) -> String {
    let stepped = STEPPED.map(Path::new);
    let out = paw(dir, script, &stepped).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
    stdout
}

/// How many safety copies the folder of the sessions in `dir` holds.
fn copies(dir: &Path) -> usize {
    std::fs::read_dir(dir.join("xdg/state/paw/recovery")).map_or(0, |entries| entries.count())
}
