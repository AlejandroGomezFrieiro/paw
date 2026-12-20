//! paw installed outside its source tree: the program finds the files that
//! come with it in the layout of the package (`bin/paw` and `share/paw`).

use std::path::Path;

use paw_test_support::{scratch_in, sealed_command};

/// A copy of the program in `prefix/bin`: a hard link where the file system
/// allows one, else a copy of the file.
fn install(prefix: &Path) -> std::path::PathBuf {
    let bin = prefix.join("bin");
    std::fs::create_dir_all(&bin).expect("the bin folder");
    let paw = bin.join("paw");
    if std::fs::hard_link(env!("CARGO_BIN_EXE_paw"), &paw).is_err() {
        std::fs::copy(env!("CARGO_BIN_EXE_paw"), &paw).expect("the program is copied");
    }
    paw
}

#[test]
fn a_paw_in_another_folder_loads_the_extensions_in_its_share_folder() {
    let dir = scratch_in(Path::new(env!("CARGO_TARGET_TMPDIR")), "install-layout");
    let prefix = dir.join("prefix");
    let hello = prefix.join("share/paw/extensions/hello");
    std::fs::create_dir_all(&hello).expect("the folder of the extension");
    std::fs::write(hello.join("manifest.lua"), "return { name = 'hello', version = '1.0.0' }\n").expect("the manifest");
    std::fs::write(hello.join("init.lua"), "paw.command('hello.say', function() end, { desc = 'Say hello' })\n").expect("the code of the extension");
    let script = dir.join("load.lua");
    let out = dir.join("out.txt");
    std::fs::write(
        &script,
        "local entry, err = paw.ext.load_bundled('hello')\n\
         local f = io.open(..., 'w')\n\
         f:write(table.concat(paw.ext.bundled(), ','), ' ', tostring(entry and entry.name or err))\n\
         f:close()\n",
    )
    .expect("the script");

    let program = install(&prefix);
    let mut paw = sealed_command(program.to_str().expect("a path in UTF-8"), &dir);
    paw.env_remove("PAW_HOME").current_dir(&dir);
    paw.args(["--clean", "--no-plugins", "--audio", "null", "-l"]).arg(&script).arg(&out);
    let status = paw.status().expect("paw runs");

    assert!(status.success(), "paw ends well");
    assert_eq!(std::fs::read_to_string(&out).expect("the script wrote its result"), "hello hello", "the bundled extensions and the one loaded");
}

#[test]
fn a_paw_with_no_share_folder_runs_the_doctor_that_is_built_into_it() {
    let dir = scratch_in(Path::new(env!("CARGO_TARGET_TMPDIR")), "install-doctor");
    let program = install(&dir.join("prefix"));
    let mut paw = sealed_command(program.to_str().expect("a path in UTF-8"), &dir);
    paw.env_remove("PAW_HOME").current_dir(&dir);
    paw.args(["doctor", "--clean", "--no-plugins", "--audio", "null", "--only", "system"]);
    let out = paw.output().expect("paw runs");

    let report = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "the doctor ends well: {}", String::from_utf8_lossy(&out.stderr));
    assert!(report.contains("The sound system"), "the report has the check that was asked for: {report}");
}

#[test]
fn paw_doctor_with_no_option_of_a_device_says_that_it_opened_no_sound_device() {
    let dir = scratch_in(Path::new(env!("CARGO_TARGET_TMPDIR")), "doctor-no-device");
    let no_alsa = dir.join("alsa.conf");
    std::fs::write(&no_alsa, "").expect("an empty ALSA configuration");
    let mut paw = sealed_command(env!("CARGO_BIN_EXE_paw"), &dir);
    paw.env("ALSA_CONFIG_PATH", &no_alsa).env("JACK_NO_START_SERVER", "1");
    paw.args(["doctor", "--clean", "--no-plugins", "--only", "system"]);
    let out = paw.output().expect("paw runs");

    let report = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "the doctor ends well: {}", String::from_utf8_lossy(&out.stderr));
    assert!(
        report.contains("paw doctor opened no sound device, because no option asked for one"),
        "the check of the sound system says why it opened no device: {report}"
    );
}
