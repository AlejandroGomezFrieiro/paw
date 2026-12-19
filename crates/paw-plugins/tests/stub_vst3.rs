//! A VST3 plugin of the tests' own (examples/stub_vst3.rs) that calls the
//! host from a thread of its own, as a plugin behind yabridge does: it
//! loads, plays, and its edits reach the host, which does the work on the
//! main thread.

#![expect(clippy::unwrap_used, reason = "test code: a failed unwrap is a failed test")]

use paw_engine::device::Change;
use paw_engine::{Event, EventBuf, HiddenParams, Instance, Io, ProcessCtx, Registry};
use paw_types::{Ctl, EventKind};
use paw_plugins::PluginDirs;
use tempfile::TempDir;

/// A directory holding the stub as the bundle `stub.vst3`. `cargo test`
/// builds the examples beside the tests. The add of the directory makes
/// the test's thread the main thread; the stub calls the host from its own
/// thread as the host gives it the component handler.
fn stub_dir() -> TempDir {
    let exe = std::env::current_exe().unwrap();
    let built = exe
        .parent()
        .and_then(|deps| deps.parent())
        .unwrap()
        .join("examples/libstub_vst3.so");
    assert!(built.exists(), "{} is built by `cargo test`", built.display());
    let dir = tempfile::tempdir().unwrap();
    let library = library_of(&dir);
    std::fs::create_dir_all(library.parent().unwrap()).unwrap();
    std::fs::copy(&built, library).unwrap();
    dir
}

/// The library of the bundle in `dir`.
fn library_of(dir: &TempDir) -> std::path::PathBuf {
    dir.path()
        .join(format!("stub.vst3/Contents/{}-linux/stub.so", std::env::consts::ARCH))
}

/// Play one block of the instance, and check that it puts out `level`.
fn plays(instance: &mut Instance, level: f32, what: &str) {
    let left = block(instance, &[]);
    assert!((left[63] - level).abs() < 1e-6, "{what}: {} is not {level}", left[63]);
}

/// Play one block of 64 frames of the instance with `events`, and give
/// what it puts out.
fn block(instance: &mut Instance, events: &[Event]) -> Vec<f32> {
    let mut buf = EventBuf::with_capacity(4);
    for &event in events {
        buf.push(event);
    }
    let events = &mut buf;
    let (mut left, mut right) = (vec![0.0; 64], vec![0.0; 64]);
    instance.device.process(
        &ProcessCtx::at(48000.0, 120.0, 4, 4, false),
        &mut Io {
            left: &mut left,
            right: &mut right,
            events,
            sidechain: None,
            outputs: &mut [],
        },
    );
    assert_eq!(left, right, "the stub plays one level on both channels");
    left
}

/// What a plugin told: the index, the value, whether it is an edit and
/// whether it came in a gesture.
fn told(changes: Vec<Change>) -> Vec<(usize, f64, bool, bool)> {
    changes.into_iter().map(|c| (c.index, c.value, c.edit, c.gesture)).collect()
}

#[test]
fn a_plugin_that_calls_the_host_from_its_own_thread_is_served_on_the_main_thread() {
    let dir = stub_dir();
    let mut registry = Registry::default();
    let mut dirs = PluginDirs::default();
    let (kinds, notes) = paw_plugins::add_dir(&mut registry, None, &mut dirs, dir.path());
    assert_eq!(kinds, ["vst3:Paw Stub", "vst3:Paw Stub MIDI"], "{notes:?}");
    let mut instance = registry.get("vst3:Paw Stub").unwrap().create(48000.0, 64).unwrap();
    plays(&mut instance, 0.5, "the level it starts with");
    let controller = instance.controller.as_mut().unwrap();
    assert_eq!(
        told(controller.take_changes()),
        [(0, 0.5, false, false)],
        "what it tells as it loads is the echo of its state"
    );

    // SAFETY: the stub plugin is a library of this workspace that runs no code when it loads.
    let lib = unsafe { libloading::Library::new(library_of(&dir)).unwrap() };
    // SAFETY: the stub exports these functions with these types.
    let (move_both, foreign_calls) = unsafe {
        (
            lib.get::<unsafe extern "C" fn(f64, f64)>(b"stub_vst3_move\0").unwrap(),
            lib.get::<unsafe extern "C" fn() -> u32>(b"stub_vst3_foreign_calls\0").unwrap(),
        )
    };
    // SAFETY: the stub's functions take and give plain numbers.
    unsafe { move_both(0.75, 0.25) };
    let controller = instance.controller.as_mut().unwrap();
    assert_eq!(
        told(controller.take_changes()),
        [(0, 0.75, true, true), (1, 0.25, true, false)],
        "the level from its gesture, the tone from its restart"
    );
    plays(&mut instance, 0.75, "the processor has the edit of the level");
    // SAFETY: as above.
    assert_eq!(unsafe { foreign_calls() }, 0, "the host called the controller on the main thread only");
}

#[test]
fn a_plugin_played_by_midi_only_counts_the_parameters_that_it_hides() {
    let dir = stub_dir();
    let mut registry = Registry::default();
    paw_plugins::add_dir(&mut registry, None, &mut PluginDirs::default(), dir.path());
    let instance = registry.get("vst3:Paw Stub MIDI").unwrap().create(48000.0, 64).unwrap();
    let controller = instance.controller.as_ref().unwrap();
    assert_eq!(controller.params(), [], "no parameter of its own to show");
    assert_eq!(
        controller.hidden_params(),
        Some(&HiddenParams { midi_controllers: 2080, flagged: vec!["Bypass".into()] }),
        "one MIDI controller parameter for each channel and controller, and the bypass that it hides"
    );
}

#[test]
fn a_midi_controller_moves_the_parameter_of_its_channel_at_its_frame() {
    let dir = stub_dir();
    let mut registry = Registry::default();
    paw_plugins::add_dir(&mut registry, None, &mut PluginDirs::default(), dir.path());
    let mut instance = registry.get("vst3:Paw Stub MIDI").unwrap().create(48000.0, 64).unwrap();
    let modulation = |frame, ch, value| Event { frame, kind: EventKind::Control { ctl: Ctl::Cc(1), value, ch } };
    let left = block(&mut instance, &[modulation(8, 0, 0.25), modulation(32, 1, 0.75)]);
    assert_eq!(
        (left[31], left[32], left[63]),
        (0.5, 0.75, 0.75),
        "the stub plays the modulation of the second channel, from its frame; the first channel's moves another parameter"
    );
}

#[test]
fn a_gesture_whose_end_a_full_queue_lost_is_not_held() {
    let dir = stub_dir();
    let mut registry = Registry::default();
    paw_plugins::add_dir(&mut registry, None, &mut PluginDirs::default(), dir.path());
    let mut instance = registry.get("vst3:Paw Stub").unwrap().create(48000.0, 64).unwrap();
    // SAFETY: the stub plugin is a library of this workspace that runs no code when it loads.
    let lib = unsafe { libloading::Library::new(library_of(&dir)).unwrap() };
    // SAFETY: the stub exports this function with this type.
    let long_gesture = unsafe { lib.get::<unsafe extern "C" fn(u32)>(b"stub_vst3_long_gesture\0").unwrap() };
    let controller = instance.controller.as_mut().unwrap();

    // SAFETY: the stub's function takes a plain number.
    unsafe { long_gesture(2000) };
    controller.take_changes();

    assert!(!controller.gesture_held(), "the end of the gesture is lost, and nothing is held");
}

#[test]
fn a_restart_for_a_new_latency_new_buses_or_a_reload_activates_the_plugin_again() {
    let dir = stub_dir();
    let mut registry = Registry::default();
    paw_plugins::add_dir(&mut registry, None, &mut PluginDirs::default(), dir.path());
    let mut instance = registry.get("vst3:Paw Stub").unwrap().create(48000.0, 64).unwrap();
    // SAFETY: the stub plugin is a library of this workspace that runs no code when it loads.
    let lib = unsafe { libloading::Library::new(library_of(&dir)).unwrap() };
    // SAFETY: the stub exports these functions with these types.
    let (restart, activations) = unsafe {
        (
            lib.get::<unsafe extern "C" fn(i32, u32)>(b"stub_vst3_restart\0").unwrap(),
            lib.get::<unsafe extern "C" fn() -> u32>(b"stub_vst3_activations\0").unwrap(),
        )
    };
    let controller = instance.controller.as_mut().unwrap();
    controller.take_changes();
    // SAFETY: the stub's functions take and give plain numbers.
    let mut activated = unsafe { activations() };
    let rows = [
        ("kParamValuesChanged", 1 << 2, 0, 0, 0),
        ("kLatencyChanged", 1 << 3, 64, 1, 64),
        ("kReloadComponent", 1 << 0, 64, 1, 64),
        ("kIoChanged", 1 << 1, 32, 1, 32),
    ];
    for (name, flags, latency, more, told) in rows {
        // SAFETY: as above.
        unsafe { restart(flags, latency) };
        controller.take_changes();
        // SAFETY: as above.
        let now = unsafe { activations() };
        assert_eq!((now - activated, controller.latency()), (more, told), "{name}: activations and the latency");
        activated = now;
    }
}

#[test]
fn a_mark_of_the_state_from_the_plugins_thread_is_taken_once() {
    let dir = stub_dir();
    let mut registry = Registry::default();
    paw_plugins::add_dir(&mut registry, None, &mut PluginDirs::default(), dir.path());
    let mut instance = registry.get("vst3:Paw Stub").unwrap().create(48000.0, 64).unwrap();
    // SAFETY: the stub plugin is a library of this workspace that runs no code when it loads.
    let lib = unsafe { libloading::Library::new(library_of(&dir)).unwrap() };
    // SAFETY: the stub exports this function with this type.
    let dirty = unsafe { lib.get::<unsafe extern "C" fn()>(b"stub_vst3_dirty\0").unwrap() };
    let controller = instance.controller.as_mut().unwrap();
    assert!(!controller.take_dirty(), "no mark before the plugin marks");

    // SAFETY: the stub's function takes nothing.
    unsafe { dirty() };

    assert_eq!([controller.take_dirty(), controller.take_dirty()], [true, false], "the mark, then none");
}
