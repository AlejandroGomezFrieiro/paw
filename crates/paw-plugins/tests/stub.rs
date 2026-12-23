//! A CLAP plugin of the tests' own (examples/stub_clap.rs), found in a
//! directory added while the program runs, given notes with attributes as
//! MIDI 2.0, asked what it calls its keys, and told when a render is offline.

#![expect(clippy::unwrap_used, reason = "test code: a failed unwrap is a failed test")]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]

use paw_engine::{Event, EventBuf, Instance, Io, ProcessCtx, Registry};
use paw_plugins::PluginDirs;
use paw_types::{Attr, EventKind};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tempfile::TempDir;

/// The library of the example `name`. `cargo test` builds the examples
/// beside the tests.
fn built(name: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let built = exe
        .parent()
        .and_then(|deps| deps.parent())
        .unwrap()
        .join(format!("examples/lib{name}.so"));
    assert!(
        built.exists(),
        "{} is built by `cargo test`",
        built.display()
    );
    built
}

/// A directory holding the stub, as `stub.clap`.
fn stub_dir() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(built("stub_clap"), dir.path().join("stub.clap")).unwrap();
    dir
}

/// JUCE asks the display for its settings while a plugin is made. With no
/// settings manager the X server answers with an error, and Xlib's own handler
/// then ends the process.
#[test]
fn an_x_error_of_a_plugin_with_no_editor_open_does_not_end_the_process() {
    type Handler = unsafe extern "C" fn(*mut std::ffi::c_void, *mut std::ffi::c_void) -> i32;
    type SetHandler = unsafe extern "C" fn(Option<Handler>) -> Option<Handler>;
    let dir = stub_dir();

    let mut registry = Registry::default();
    paw_plugins::add_dir(&mut registry, None, &mut PluginDirs::default(), dir.path());
    let _instance = registry.get("clap:dev.paw.stub").unwrap().create(48000.0, 256).unwrap();

    // SAFETY: Xlib's own initializers have no requirement.
    let xlib = unsafe { libloading::Library::new("libX11.so.6") }.expect("the dev shell brings libX11");
    // SAFETY: `XSetErrorHandler` has this signature by the Xlib ABI, and gives the handler before.
    // The handler that paw sets reads neither pointer.
    let answer = unsafe {
        let set: libloading::Symbol<SetHandler> = xlib.get(b"XSetErrorHandler\0").unwrap();
        let handler = set(None).expect("Xlib always has a handler");
        handler(std::ptr::null_mut(), std::ptr::null_mut())
    };
    assert_eq!(answer, 0);
}

#[test]
fn a_plugin_in_an_added_directory_takes_the_attribute_and_names_its_keys() {
    let dir = stub_dir();
    let mut registry = Registry::default();
    let kind = "clap:dev.paw.stub";
    assert!(registry.get(kind).is_none());
    // No usual folders: only the added one is searched.
    let mut dirs = PluginDirs::default();
    let (kinds, notes) = paw_plugins::add_dir(&mut registry, None, &mut dirs, dir.path());
    assert_eq!(
        kinds,
        [kind],
        "found only after the directory was added ({notes:?})"
    );
    assert!(registry.get(kind).is_some());

    let mut instance = registry.get(kind).unwrap().create(48000.0, 256).unwrap();
    let mut events = EventBuf::with_capacity(16);
    let attr = Attr {
        kind: 0x11,
        data: 0xA000,
    };
    events.push(Event {
        frame: 0,
        kind: EventKind::NoteOn {
            key: 60,
            vel: 1.0,
            ch: 0,
            attr,
        },
    });
    let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
    let ctx = ProcessCtx::at(48000.0, 120.0, 4, 4, true);
    instance.device.process(
        &ctx,
        &mut Io {
            left: &mut left,
            right: &mut right,
            events: &mut events,
            sidechain: None,
            outputs: &mut [],
        },
    );
    // The plugin prefers MIDI 2.0: the note-on came as a packet with the
    // attribute's type in its first word and its data in its second.
    // SAFETY: the stub plugin is a library of this workspace that runs no code when it loads.
    let lib = unsafe { libloading::Library::new(dir.path().join("stub.clap")).unwrap() };
    let last: libloading::Symbol<unsafe extern "C" fn(*mut u32) -> u32> =
        // SAFETY: `stub_clap_last` has this signature in the stub plugin.
        unsafe { lib.get(b"stub_clap_last\0").unwrap() };
    let mut words = [0u32; 2];
    // SAFETY: `words` is two words, as `stub_clap_last` needs.
    assert_eq!(unsafe { last(words.as_mut_ptr()) }, 1);
    assert_eq!(words, [0x4090_3c11, 0xffff_a000]);
    assert_eq!(
        left[100],
        0x11 as f32 / 256.0,
        "it plays the articulation it was given"
    );
    assert_eq!(right[100], 0xA as f32 / 16.0);
    assert!(!instance.device.resting(), "a plugin with a note sounding works");

    // Let go of the note: the plugin says it sleeps, and may be left to.
    events.clear();
    events.push(Event {
        frame: 0,
        kind: EventKind::NoteOff { key: 60, ch: 0 },
    });
    let mut io = Io {
        left: &mut left,
        right: &mut right,
        events: &mut events,
        sidechain: None,
        outputs: &mut [],
    };
    instance.device.process(&ctx, &mut io);
    assert!(instance.device.resting(), "the plugin said it sleeps");
    instance.device.set_param(0, 0.5);
    assert!(!instance.device.resting(), "a parameter to deliver wakes it");
    instance.device.process(&ctx, &mut io);
    assert!(instance.device.resting(), "asleep again");

    // A state it takes on only in its next block wakes it: asleep, it
    // would never take it.
    let state: libloading::Symbol<extern "C" fn() -> u32> =
        // SAFETY: `stub_clap_state` has this signature in the stub plugin.
        unsafe { lib.get(b"stub_clap_state\0").unwrap() };
    let controller = instance.controller.as_mut().unwrap();
    controller.load_state(&7u32.to_le_bytes()).unwrap();
    assert_eq!(state(), 0, "not taken on yet");
    assert!(!instance.device.resting(), "a state to take on wakes it");
    instance.device.process(&ctx, &mut io);
    assert_eq!(state(), 7, "taken on in the block it was woken for");
    assert_eq!(
        instance.controller.as_mut().unwrap().save_state().unwrap(),
        Some(7u32.to_le_bytes().to_vec())
    );
    assert!(instance.device.resting(), "and asleep again");

    let names = instance
        .controller
        .as_mut()
        .unwrap()
        .call("note-names", &[])
        .unwrap();
    let names: serde_json::Value = serde_json::from_slice(&names).unwrap();
    assert_eq!(
        names,
        serde_json::json!({ "24": "Sustain", "26": "Staccato" })
    );
}

/// The modes that the stub tells (`stub.render`): the render mode of its
/// first block, and the render mode that it has now.
fn render_modes(instance: &mut Instance) -> String {
    let controller = instance.controller.as_mut().unwrap();
    String::from_utf8(controller.call("stub.render", &[]).unwrap()).unwrap()
}

#[test]
fn a_plugin_set_offline_renders_offline_until_it_is_set_back() {
    let dir = stub_dir();
    let mut registry = Registry::default();
    let mut dirs = PluginDirs::default();
    paw_plugins::add_dir(&mut registry, None, &mut dirs, dir.path());
    let mut instance = registry
        .get("clap:dev.paw.stub")
        .unwrap()
        .create(48000.0, 256)
        .unwrap();
    assert_eq!(render_modes(&mut instance), "no-block none");

    instance.controller.as_mut().unwrap().set_offline(true);
    let mut events = EventBuf::with_capacity(4);
    let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
    let ctx = ProcessCtx::at(48000.0, 120.0, 4, 4, true);
    instance.device.process(
        &ctx,
        &mut Io {
            left: &mut left,
            right: &mut right,
            events: &mut events,
            sidechain: None,
            outputs: &mut [],
        },
    );
    assert_eq!(
        render_modes(&mut instance),
        "offline offline",
        "clap.render set(OFFLINE) came before the first block"
    );

    instance.controller.as_mut().unwrap().set_offline(false);
    assert_eq!(render_modes(&mut instance), "offline realtime");
}

#[test]
fn a_parameter_that_the_plugin_says_it_takes_a_modulation_of_gets_the_amount_as_a_modulation() {
    use paw_engine::device::Change;
    let dir = stub_dir();
    let mut registry = Registry::default();
    let mut dirs = PluginDirs::default();
    let (kinds, notes) = paw_plugins::add_dir(&mut registry, None, &mut dirs, dir.path());
    assert_eq!(kinds, ["clap:dev.paw.stub"], "the stub is found ({notes:?})");
    let Instance { mut device, controller } = registry.get(&kinds[0]).unwrap().create(48000.0, 256).unwrap();
    let mut controller = controller.unwrap();
    let ctx = ProcessCtx::at(48000.0, 120.0, 4, 4, false);
    let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
    let mut events = EventBuf::with_capacity(4);
    let mut block = |device: &mut Box<dyn paw_engine::Device>| {
        device.process(
            &ctx,
            &mut Io { left: &mut left, right: &mut right, events: &mut events, sidechain: None, outputs: &mut [] },
        );
    };
    block(&mut device);
    controller.take_changes();
    assert!(device.modulate(0, 5.0), "the plugin's one parameter takes a modulation");
    assert!(!device.modulate(1, 5.0), "a parameter that the plugin does not have does not");
    block(&mut device);
    let told: Vec<(usize, f64)> = controller.take_changes().iter().map(|c: &Change| (c.index, c.value)).collect();
    assert_eq!(told, [(0, 5.0)], "the plugin got the amount 5");
}

/// How a new build of a plugin takes the place of the file that paw loaded.
#[derive(Clone, Copy, Debug)]
enum Replace {
    /// Written over the bytes of the same file, with a new time. The write
    /// does not cut the file first, as `cp` does: a cut drops the pages
    /// that the loader relocated, and the process of the test then crashes
    /// at its end.
    InPlace,
    /// Written beside it and renamed over it, as an installer does.
    ByRename,
}

fn replace(file: &Path, new_build: &Path, how: Replace) {
    let bytes = std::fs::read(new_build).unwrap();
    match how {
        Replace::InPlace => {
            let mut file = std::fs::File::options().write(true).open(file).unwrap();
            file.write_all(&bytes).unwrap();
            file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(86_400)).unwrap();
        }
        Replace::ByRename => {
            let beside = file.with_extension("new");
            std::fs::write(&beside, bytes).unwrap();
            std::fs::rename(beside, file).unwrap();
        }
    }
}

/// Why paw takes nothing from the library `file`, which changed after paw
/// loaded it.
fn changed_on_disk(file: &Path) -> String {
    format!(
        "{} changed on disk after paw loaded it: restart paw to load the new file. \
         A plugin that runs in paw's own process loads its file only once",
        file.display()
    )
}

#[test]
fn a_plugin_file_replaced_while_it_is_loaded_makes_no_new_plugin_and_says_why() {
    let arch = std::env::consts::ARCH;
    let vst3_library = format!("stub.vst3/Contents/{arch}-linux/stub.so");
    let rows = [
        ("stub_clap", "stub.clap", "clap:dev.paw.stub", Replace::InPlace),
        ("stub_clap", "stub.clap", "clap:dev.paw.stub", Replace::ByRename),
        ("stub_vst3", vst3_library.as_str(), "vst3:Paw Stub", Replace::ByRename),
    ];
    for (example, file, kind, how) in rows {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::copy(built(example), &file).unwrap();
        let mut registry = Registry::default();
        let (kinds, notes) = paw_plugins::add_dir(&mut registry, None, &mut PluginDirs::default(), dir.path());
        assert!(kinds.iter().any(|k| k == kind), "{kind} is found: {notes:?}");
        let factory = registry.get(kind).unwrap();
        drop(factory.create(48000.0, 64).unwrap());

        replace(&file, &built(example), how);
        let Err(error) = factory.create(48000.0, 64) else {
            panic!("{kind}, replaced {how:?}: a plugin came from the library of the old file");
        };
        assert_eq!(format!("{error:#}"), changed_on_disk(&file), "{kind}, replaced {how:?}");
    }
}

/// Look for plugins in `dir` alone: the notes of the scan.
fn notes_of(dir: &Path) -> Vec<String> {
    paw_plugins::add_dir(&mut Registry::default(), None, &mut PluginDirs::default(), dir).1
}

/// Load `file` as an attachment: the reason when it does not load.
fn attach(file: &Path) -> Vec<String> {
    paw_plugins::attach::add(file).err().iter().map(|err| format!("{:#}", err.root_cause())).collect()
}

#[test]
fn a_link_to_a_library_that_changed_in_place_while_it_is_loaded_is_refused() {
    type Load = fn(&Path) -> Vec<String>;
    let in_bundle = format!("stub.vst3/Contents/{}-linux/stub.so", std::env::consts::ARCH);
    let folder: Load = |file| notes_of(file.parent().unwrap());
    let rows: [(&str, &str, &str, Load); 3] = [
        ("stub_clap", "stub.clap", "stub.clap", folder),
        ("stub_vst3", "stub.vst3", &in_bundle, folder),
        ("stub_clap", "attachment.so", "attachment.so", attach),
    ];
    for (example, linked, library, load) in rows {
        let (dir, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let file = dir.path().join(library);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::copy(built(example), &file).unwrap();
        assert_eq!(load(&dir.path().join(linked)), [""; 0], "{linked} loads");

        replace(&file, &built(example), Replace::InPlace);
        let link = other.path().join(linked);
        std::os::unix::fs::symlink(dir.path().join(linked), &link).unwrap();
        let refused = load(&link);
        let why = changed_on_disk(&other.path().join(library));
        assert!(refused.len() == 1 && refused[0].ends_with(&why), "{linked}: {refused:?}, not {why}");
    }
}
