//! A state given to the stub CLAP plugin (examples/stub_clap.rs) while one
//! of its blocks is under way. The plugin takes a state on at the start of
//! a block, as Surge XT does: the block under way does not take it, and the
//! host reads the plugin's values back only after the next block.
//! (the host read them after the block under way, found the old
//! values, and never read them again.)

#![expect(
    clippy::unwrap_used,
    reason = "test code: a failed unwrap is a failed test"
)]

use paw_engine::device::{Controller, Device, Instance};
use paw_engine::{EventBuf, Io, ProcessCtx, Registry};
use paw_plugins::PluginDirs;
use tempfile::TempDir;

/// A directory holding the stub, as `stub.clap`. `cargo test` builds the
/// examples beside the tests.
fn stub_dir() -> TempDir {
    let exe = std::env::current_exe().unwrap();
    let built = exe
        .parent()
        .and_then(|deps| deps.parent())
        .unwrap()
        .join("examples/libstub_clap.so");
    assert!(
        built.exists(),
        "{} is built by `cargo test`",
        built.display()
    );
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(&built, dir.path().join("stub.clap")).unwrap();
    dir
}

/// The stub, made in a directory of its own.
fn made(dir: &TempDir) -> (Box<dyn Device>, Box<dyn Controller>) {
    let mut registry = Registry::default();
    let mut dirs = PluginDirs::default();
    let (kinds, notes) = paw_plugins::add_dir(&mut registry, None, &mut dirs, dir.path());
    assert_eq!(
        kinds,
        ["clap:dev.paw.stub"],
        "the stub is found ({notes:?})"
    );
    let Instance { device, controller } = registry
        .get(&kinds[0])
        .unwrap()
        .create(48000.0, 256)
        .unwrap();
    (device, controller.unwrap())
}

/// One block of the stub, with silence in and no events.
fn run_block(device: &mut dyn Device) {
    let ctx = ProcessCtx::at(48000.0, 120.0, 4, 4, false);
    let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
    let mut events = EventBuf::with_capacity(4);
    device.process(
        &ctx,
        &mut Io {
            left: &mut left,
            right: &mut right,
            events: &mut events,
            sidechain: None,
            outputs: &mut [],
        },
    );
}

/// What the controller told: index, value, edit and gesture.
fn told(controller: &mut dyn Controller) -> Vec<(usize, f64, bool, bool)> {
    controller.take_changes().iter().map(|c| (c.index, c.value, c.edit, c.gesture)).collect()
}

#[test]
fn a_gesture_held_over_blocks_is_held_until_it_ends_and_a_mark_of_the_state_is_taken_once() {
    let dir = stub_dir();
    let (mut device, mut controller) = made(&dir);
    run_block(&mut *device);
    let _ = controller.take_changes();

    controller.call("stub.grab", b"9").unwrap();
    run_block(&mut *device);
    assert_eq!(told(&mut *controller), [(0, 9.0, true, true)], "a value inside the gesture");
    assert!(controller.gesture_held(), "the gesture is open after its block");

    controller.call("stub.let_go", b"1").unwrap();
    run_block(&mut *device);
    assert!(!controller.gesture_held(), "the end of the gesture");

    controller.set_value(0, 5.0);
    controller.call("stub.tell", b"5").unwrap();
    run_block(&mut *device);
    assert_eq!(told(&mut *controller), [(0, 5.0, false, false)], "the echo of the host's set");

    assert!(!controller.take_dirty());
    controller.call("stub.dirty", b"3").unwrap();
    assert!(controller.take_dirty(), "the plugin marked its state");
    assert!(!controller.take_dirty(), "the mark is taken once");
}

#[test]
fn a_plugin_stops_on_the_audio_thread_and_is_deactivated_on_the_main_thread() {
    let dir = stub_dir();
    let (mut device, mut controller) = made(&dir);
    run_block(&mut *device);

    controller.call("stub.restart", b"1").unwrap();
    controller.idle();

    let heard = |controller: &mut dyn Controller, method| String::from_utf8(controller.call(method, b"").unwrap()).unwrap();
    assert_eq!(heard(&mut *controller, "stub.stopped"), "audio main");
    assert_eq!(heard(&mut *controller, "stub.thread"), "main", "the calls after the restart");
}

#[test]
fn a_state_given_while_a_block_runs_is_read_back_after_the_next_block() {
    let dir = stub_dir();
    let (mut device, mut controller) = made(&dir);
    // SAFETY: the stub plugin is a library of this workspace that runs no code when it loads.
    let lib = unsafe { libloading::Library::new(dir.path().join("stub.clap")).unwrap() };
    let held: libloading::Symbol<extern "C" fn() -> bool> =
        // SAFETY: `stub_clap_held` has this signature in the stub plugin.
        unsafe { lib.get(b"stub_clap_held\0").unwrap() };
    let release: libloading::Symbol<extern "C" fn()> =
        // SAFETY: `stub_clap_release` has this signature in the stub plugin.
        unsafe { lib.get(b"stub_clap_release\0").unwrap() };

    let mut block = move || run_block(&mut *device);
    // The plugin tells nothing of a state it takes on: only a read of its
    // values finds it.
    controller.call("stub.quiet", b"1").unwrap();
    // The first block and read only record where the values stand.
    block();
    assert_eq!(controller.take_changes(), []);

    // The state comes while a block that already looked for one waits.
    controller.call("stub.hold", b"1").unwrap();
    std::thread::scope(|scope| {
        let under_way = scope.spawn(&mut block);
        while !held() {
            std::thread::yield_now();
        }
        controller.load_state(&7u32.to_le_bytes()).unwrap();
        release();
        under_way.join().unwrap();
    });
    assert_eq!(
        controller.take_changes(),
        [],
        "the block under way did not take the state on"
    );

    block();
    assert_eq!(
        told(&mut *controller),
        [(0, 7.0, false, false)],
        "after the next block, the state's value is read back as its echo"
    );
}

#[test]
fn a_state_that_the_plugin_refuses_gives_the_words_that_it_logged() {
    let dir = stub_dir();
    let (_device, mut controller) = made(&dir);
    let refused = controller.load_state(&u32::MAX.to_le_bytes()).unwrap_err();
    assert_eq!(refused.to_string(), "stub: this state is refused");
    let short = controller.load_state(&[1]).unwrap_err();
    assert_eq!(short.to_string(), "the plugin rejected the saved state", "no log, the words of the host");
}
