//! The plugin as a host sees it: made through its entry, an instrument
//! loaded with preset-load, notes sent as MIDI 2.0 packets with their
//! attribute, key names, the state, and paw's `describe`.

use clap_sys::events::*;
use clap_sys::ext::log::{CLAP_EXT_LOG, clap_host_log};
use clap_sys::ext::note_name::*;
use clap_sys::ext::note_ports::*;
use clap_sys::ext::preset_load::*;
use clap_sys::ext::state::*;
use clap_sys::factory::plugin_factory::*;
use clap_sys::factory::preset_discovery::CLAP_PRESET_DISCOVERY_LOCATION_FILE;
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::*;
use clap_sys::stream::*;
use clap_sys::version::CLAP_VERSION;
use clap_sys::audio_buffer::clap_audio_buffer;
use paw_sampler::plugin::{PAW_EXT_CALL, clap_entry, paw_plugin_call};
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::{null, null_mut};

unsafe extern "C" fn no_extension(_: *const clap_host, _: *const c_char) -> *const c_void {
    null()
}
unsafe extern "C" fn nothing(_: *const clap_host) {}

static HOST: clap_host = clap_host {
    clap_version: CLAP_VERSION,
    host_data: null_mut(),
    name: c"test".as_ptr(),
    vendor: c"".as_ptr(),
    url: c"".as_ptr(),
    version: c"0".as_ptr(),
    get_extension: Some(no_extension),
    request_restart: Some(nothing),
    request_process: Some(nothing),
    request_callback: Some(nothing),
};

/// A host that keeps what the plugin logs, in the `Vec<String>` that its
/// `host_data` points at.
fn logging_host(heard: &mut Vec<String>) -> clap_host {
    unsafe extern "C" fn log(host: *const clap_host, _: i32, message: *const c_char) {
        unsafe { (*((*host).host_data as *mut Vec<String>)).push(CStr::from_ptr(message).to_string_lossy().into_owned()) };
    }
    static LOG: clap_host_log = clap_host_log { log: Some(log) };
    unsafe extern "C" fn extension(_: *const clap_host, id: *const c_char) -> *const c_void {
        if unsafe { CStr::from_ptr(id) } == CLAP_EXT_LOG { &LOG as *const _ as *const c_void } else { null() }
    }
    clap_host { host_data: heard as *mut Vec<String> as *mut c_void, get_extension: Some(extension), ..HOST }
}

struct Plugin(*const clap_plugin);

impl Plugin {
    fn new() -> Plugin {
        Plugin::with_host(&HOST)
    }

    fn with_host(host: &clap_host) -> Plugin {
        unsafe {
            assert!(clap_entry.init.unwrap()(c"".as_ptr()));
            let factory = clap_entry.get_factory.unwrap()(CLAP_PLUGIN_FACTORY_ID.as_ptr()) as *const clap_plugin_factory;
            assert_eq!((*factory).get_plugin_count.unwrap()(factory), 1);
            let desc = (*factory).get_plugin_descriptor.unwrap()(factory, 0);
            assert_eq!(CStr::from_ptr((*desc).id), c"dev.paw.sampler");
            let plugin = (*factory).create_plugin.unwrap()(factory, host, (*desc).id);
            assert!((*plugin).init.unwrap()(plugin));
            Plugin(plugin)
        }
    }

    fn ext<T>(&self, id: &CStr) -> &T {
        unsafe { &*((*self.0).get_extension.unwrap()(self.0, id.as_ptr()) as *const T) }
    }

    fn load(&self, path: &std::path::Path) -> bool {
        let ext: &clap_plugin_preset_load = self.ext(CLAP_EXT_PRESET_LOAD);
        let path = CString::new(path.to_str().unwrap()).unwrap();
        unsafe { ext.from_location.unwrap()(self.0, CLAP_PRESET_DISCOVERY_LOCATION_FILE, path.as_ptr(), null()) }
    }

    /// Gives the plugin a saved state, as a host does when it opens a project.
    fn load_state(&self, saved: Vec<u8>) -> bool {
        unsafe extern "C" fn read(s: *const clap_istream, buffer: *mut c_void, size: u64) -> i64 {
            unsafe {
                let (data, at) = &mut *((*s).ctx as *mut (Vec<u8>, usize));
                let n = (data.len() - *at).min(size as usize);
                std::ptr::copy_nonoverlapping(data[*at..].as_ptr(), buffer as *mut u8, n);
                *at += n;
                n as i64
            }
        }
        let mut source = (saved, 0usize);
        let input = clap_istream { ctx: &mut source as *mut _ as *mut c_void, read: Some(read) };
        let state: &clap_plugin_state = self.ext(CLAP_EXT_STATE);
        unsafe { state.load.unwrap()(self.0, &input) }
    }

    fn call(&self, method: &CStr) -> (bool, String) {
        self.call_with(method, b"")
    }

    fn call_with(&self, method: &CStr, data: &[u8]) -> (bool, String) {
        unsafe extern "C" fn write(out: *mut c_void, data: *const u8, size: usize) {
            unsafe { (*(out as *mut Vec<u8>)).extend_from_slice(std::slice::from_raw_parts(data, size)) };
        }
        let ext: &paw_plugin_call = self.ext(PAW_EXT_CALL);
        let mut out = Vec::<u8>::new();
        let ok = unsafe { ext.call.unwrap()(self.0, method.as_ptr(), data.as_ptr(), data.len(), &mut out as *mut _ as *mut c_void, Some(write)) };
        (ok, String::from_utf8(out).unwrap())
    }

    /// Processes one block with these MIDI 2.0 packets (frame, two words).
    fn process(&self, frames: usize, packets: &[(u32, u32, u32)]) -> Vec<f32> {
        let mut events: Vec<clap_event_midi2> = packets
            .iter()
            .map(|&(time, w0, w1)| clap_event_midi2 {
                header: clap_event_header {
                    size: std::mem::size_of::<clap_event_midi2>() as u32,
                    time,
                    space_id: CLAP_CORE_EVENT_SPACE_ID,
                    type_: CLAP_EVENT_MIDI2,
                    flags: 0,
                },
                port_index: 0,
                data: [w0, w1, 0, 0],
            })
            .collect();
        unsafe extern "C" fn size(list: *const clap_input_events) -> u32 {
            unsafe { (*((*list).ctx as *const Vec<clap_event_midi2>)).len() as u32 }
        }
        unsafe extern "C" fn get(list: *const clap_input_events, i: u32) -> *const clap_event_header {
            unsafe { &(&*((*list).ctx as *const Vec<clap_event_midi2>))[i as usize].header }
        }
        let input = clap_input_events { ctx: &mut events as *mut _ as *mut c_void, size: Some(size), get: Some(get) };
        let (mut left, mut right) = (vec![0.0f32; frames], vec![0.0f32; frames]);
        let mut channels = [left.as_mut_ptr(), right.as_mut_ptr()];
        let mut out = clap_audio_buffer {
            data32: channels.as_mut_ptr(),
            data64: null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let process = clap_process {
            steady_time: -1,
            frames_count: frames as u32,
            transport: null(),
            audio_inputs: null(),
            audio_outputs: &mut out,
            audio_inputs_count: 0,
            audio_outputs_count: 1,
            in_events: &input,
            out_events: null(),
        };
        unsafe { assert_eq!((*self.0).process.unwrap()(self.0, &process), CLAP_PROCESS_CONTINUE) };
        left
    }
}

impl Drop for Plugin {
    fn drop(&mut self) {
        unsafe {
            (*self.0).deactivate.unwrap()(self.0);
            (*self.0).destroy.unwrap()(self.0);
        }
    }
}

fn fixtures(test: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("paw-sampler-clap-{}-{test}", std::process::id()));
    paw_sampler::fixtures::write(&dir).unwrap();
    dir
}

/// A MIDI 2.0 note-on: group 0, channel 0, velocity, attribute type and data.
fn note_on(key: u8, vel: u16, attr_type: u8, attr: u16) -> (u32, u32) {
    (0x4090_0000 | (key as u32) << 8 | attr_type as u32, (vel as u32) << 16 | attr as u32)
}

fn note_off(key: u8) -> (u32, u32) {
    (0x4080_0000 | (key as u32) << 8, 0)
}

fn crossings(x: &[f32]) -> usize {
    x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

#[test]
fn notes_arrive_as_midi2_with_their_attribute() {
    let dir = fixtures("midi2");
    let p = Plugin::new();
    let ports: &clap_plugin_note_ports = p.ext(CLAP_EXT_NOTE_PORTS);
    let mut info: clap_note_port_info = unsafe { std::mem::zeroed() };
    unsafe { assert!(ports.get.unwrap()(p.0, 0, true, &mut info)) };
    assert_eq!(info.preferred_dialect, CLAP_NOTE_DIALECT_MIDI2);
    assert_eq!(info.supported_dialects & CLAP_NOTE_DIALECT_CLAP, 0, "CLAP notes would lose the attribute");

    assert!(p.load(&dir.join("ks.sfz")));
    unsafe { assert!((*p.0).activate.unwrap()(p.0, 48000.0, 1, 4800)) };
    // A second of staccato (11.0) by attribute: 660 Hz.
    let (w0, w1) = note_on(69, 0xC000, 0x11, 0x0000);
    let x = p.process(4800, &[(0, w0, w1)]);
    let heard = crossings(&x[480..]) as f64 / (4320.0 / 48000.0);
    assert!((heard - 660.0).abs() < 25.0, "staccato by attribute: {heard} Hz");
    let (w0, w1) = note_off(69);
    p.process(4800, &[(0, w0, w1)]);
    // Without an attribute: the default, 440 Hz.
    let (w0, w1) = note_on(69, 0xC000, 0, 0);
    let x = p.process(4800, &[(0, w0, w1)]);
    let heard = crossings(&x[480..]) as f64 / (4320.0 / 48000.0);
    assert!((heard - 440.0).abs() < 25.0, "the default: {heard} Hz");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn keyswitches_are_named_and_described() {
    let dir = fixtures("names");
    let p = Plugin::new();
    assert!(p.load(&dir.join("ks.sfz")));
    let names: &clap_plugin_note_name = p.ext(CLAP_EXT_NOTE_NAME);
    unsafe {
        assert_eq!(names.count.unwrap()(p.0), 2);
        let mut n: clap_note_name = std::mem::zeroed();
        assert!(names.get.unwrap()(p.0, 1, &mut n));
        assert_eq!((n.key, CStr::from_ptr(n.name.as_ptr()).to_str().unwrap()), (25, "Staccato"));
    }
    let (ok, json) = p.call(c"describe");
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["format"], "sfz");
    assert_eq!(v["range"], serde_json::json!([48, 96]));
    assert_eq!(v["keyswitches"], serde_json::json!([{ "pitch": 24, "name": "Sustain" }, { "pitch": 25, "name": "Staccato" }]));
    assert_eq!(v["articulations"][1]["m2"], "11.0");
    assert_eq!(v["articulations"][0]["default"], true);
    assert_eq!(v["params"][0]["key"], "gain");
    let (ok, why) = p.call(c"frobnicate");
    assert!(!ok && why.contains("frobnicate"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_state_keeps_the_instrument_and_the_parameters() {
    let dir = fixtures("state");
    let p = Plugin::new();
    assert!(p.load(&dir.join("rr.dspreset")));
    let state: &clap_plugin_state = p.ext(CLAP_EXT_STATE);
    unsafe extern "C" fn write(s: *const clap_ostream, data: *const c_void, size: u64) -> i64 {
        unsafe { (*((*s).ctx as *mut Vec<u8>)).extend_from_slice(std::slice::from_raw_parts(data as *const u8, size as usize)) };
        size as i64
    }
    let mut saved = Vec::<u8>::new();
    let out = clap_ostream { ctx: &mut saved as *mut _ as *mut c_void, write: Some(write) };
    unsafe { assert!(state.save.unwrap()(p.0, &out)) };
    let text = String::from_utf8(saved.clone()).unwrap();
    assert!(text.contains("rr.dspreset") && text.contains("\"polyphony\":128"), "{text}");

    let q = Plugin::new();
    assert!(q.load_state(saved));
    let (_, json) = q.call(c"describe");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!((v["format"].as_str(), v["round_robin"].as_u64()), (Some("dspreset"), Some(3)));
    std::fs::remove_dir_all(&dir).unwrap();
}

fn answer(p: &Plugin, method: &CStr) -> serde_json::Value {
    let (ok, json) = p.call(method);
    assert!(ok, "{json}");
    serde_json::from_str(&json).unwrap()
}

/// An instrument of two regions, each with a sample, and one of them in an
/// `#include`.
fn two_samples(dir: &std::path::Path) -> std::path::PathBuf {
    std::fs::write(dir.join("low.sfzh"), "<region> sample=a440.wav lokey=0 hikey=59\n").unwrap();
    let main = dir.join("two.sfz");
    std::fs::write(&main, "#include \"low.sfzh\"\n<region> sample=e660.wav lokey=60 hikey=127\n").unwrap();
    main
}

#[test]
fn an_instrument_plays_without_the_files_that_are_gone_and_tells_which() {
    let dir = fixtures("gone");
    let main = two_samples(&dir);
    std::fs::remove_file(dir.join("e660.wav")).unwrap();
    let p = Plugin::new();
    assert!(p.load(&main), "one missing sample does not stop the rest");
    let told = answer(&p, c"missing-files");
    assert_eq!((told["count"].as_u64(), told["file"].as_str()), (Some(1), dir.join("e660.wav").to_str()));
    assert!(told["why"].as_str().unwrap().contains("e660.wav: No such file"), "{told}");
    assert_eq!(answer(&p, c"describe")["range"], serde_json::json!([0, 59]), "the other region plays");

    std::fs::remove_file(dir.join("low.sfzh")).unwrap();
    assert!(p.load(&main));
    assert_eq!(answer(&p, c"missing-files")["count"], 2, "an #include that is gone counts");

    assert!(p.load(&dir.join("rr.sfz")));
    assert_eq!(answer(&p, c"missing-files"), serde_json::Value::Null, "an instrument with all its files");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_plugin_tells_the_notes_that_it_then_does_not_sound() {
    let dir = fixtures("silent");
    let sfz = "<group> seq_length=2 seq_position=1\n<region> sample=a440.wav key=35\n<region> sample=a440.wav key=60\n\
               <group> seq_length=2 seq_position=2\n<region> sample=a440.wav key=60\n";
    std::fs::write(dir.join("gap.sfz"), sfz).unwrap();
    let p = Plugin::new();
    assert!(p.load(&dir.join("gap.sfz")));
    let keys = [35, 60, 57, 35, 60, 35];
    let asked: Vec<_> = keys.iter().map(|key| serde_json::json!({ "key": key, "velocity": 0.8, "channel": 0 })).collect();
    let (ok, told) = p.call_with(c"silent-notes", serde_json::to_string(&asked).unwrap().as_bytes());
    assert!(ok, "{told}");
    let told: Vec<serde_json::Value> = serde_json::from_str(&told).unwrap();
    let silent: Vec<usize> = told
        .iter()
        .filter(|t| t["silent"] == "always" || t["silent"] == "turn")
        .map(|t| t["note"].as_u64().unwrap() as usize)
        .collect();

    unsafe { assert!((*p.0).activate.unwrap()(p.0, 48000.0, 1, 4800)) };
    let mut unheard = Vec::new();
    for (place, key) in keys.into_iter().enumerate() {
        let (w0, w1) = note_on(key, 0xCCCC, 0, 0);
        let sound = p.process(256, &[(0, w0, w1)]);
        if sound.iter().all(|s| s.abs() < 1e-6) {
            unheard.push(place);
        }
        let (w0, w1) = note_off(key);
        while p.process(256, &[(0, w0, w1)]).iter().any(|s| *s != 0.0) {}
    }
    assert_eq!(unheard, [2, 3], "what the plugin does not sound");
    assert_eq!(silent, unheard, "what it told: {told:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Starts a look for changed files, and waits for what it finds.
fn look(p: &Plugin) -> serde_json::Value {
    assert_eq!(answer(p, c"refresh"), true);
    ended(p)
}

/// What the look that runs finds.
fn ended(p: &Plugin) -> serde_json::Value {
    loop {
        let told = answer(p, c"refreshed");
        if told["looks"] != true {
            return told;
        }
        std::thread::yield_now();
    }
}

#[test]
fn refresh_reads_the_instrument_again_only_when_one_of_its_files_changed() {
    let dir = fixtures("refresh");
    let main = two_samples(&dir);
    let e660 = dir.join("e660.wav");
    let away = dir.join("away.wav");
    let p = Plugin::new();
    assert!(p.load(&main));
    let range = || answer(&p, c"describe")["range"].clone();
    let refreshed = || {
        let told = look(&p);
        (told["changed"].as_u64(), told["file"].as_str().map(str::to_string), told["error"].is_string())
    };
    let named = |file: &std::path::Path| file.to_str().map(str::to_string);
    assert_eq!(look(&p), serde_json::Value::Null, "nothing changed");

    std::fs::rename(&e660, &away).unwrap();
    assert_eq!(refreshed(), (Some(1), named(&e660), false), "a sample went away");
    assert_eq!(range(), serde_json::json!([0, 59]));
    std::fs::rename(&away, &e660).unwrap();
    assert_eq!(refreshed(), (Some(1), named(&e660), false), "and came back");
    assert_eq!(range(), serde_json::json!([0, 127]));

    let samples = answer(&p, c"describe")["memory"].as_u64();
    std::fs::copy(dir.join("late.wav"), &e660).unwrap();
    assert_eq!(refreshed(), (Some(1), named(&e660), false), "another sound under the same name");
    assert_ne!(answer(&p, c"describe")["memory"].as_u64(), samples, "the new sound is in memory");

    std::fs::write(dir.join("low.sfzh"), "<region> sample=a440.wav lokey=40 hikey=59\n").unwrap();
    assert_eq!(refreshed(), (Some(1), named(&dir.join("low.sfzh")), false), "an #include");
    assert_eq!(range(), serde_json::json!([40, 127]));

    std::fs::remove_file(&main).unwrap();
    assert_eq!(refreshed(), (Some(1), named(&main), true), "the instrument itself is gone");
    assert_eq!(range(), serde_json::json!([40, 127]), "what played plays on");
    assert_eq!(look(&p), serde_json::Value::Null, "told once");
    two_samples(&dir);
    assert!(!refreshed().2, "back again");
    assert_eq!(range(), serde_json::json!([0, 127]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_look_waits_for_the_disk_beside_the_notes_and_cuts_none() {
    let dir = fixtures("slow");
    let main = dir.join("loop.sfz");
    let sample = dir.join("loop.wav");
    let sound = std::fs::read(&sample).unwrap();
    let p = Plugin::new();
    assert!(p.load(&main));
    unsafe { assert!((*p.0).activate.unwrap()(p.0, 48000.0, 1, 4800)) };
    let (w0, w1) = note_on(69, 0xC000, 0, 0);
    let loud = |x: Vec<f32>| x[480..].iter().fold(0.0f32, |m, v| m.max(v.abs())) > 0.1;
    assert!(loud(p.process(4800, &[(0, w0, w1)])));

    // A read of a pipe waits until someone writes into it.
    std::fs::remove_file(&sample).unwrap();
    assert!(std::process::Command::new("mkfifo").arg(&sample).status().unwrap().success());
    assert_eq!(answer(&p, c"refresh"), true);
    assert_eq!(answer(&p, c"refreshed")["looks"], true, "the look waits for the disk");
    assert_eq!(answer(&p, c"refresh"), true, "a second call starts no other look");
    assert!(loud(p.process(4800, &[])), "the note sounds beside the look");
    std::fs::write(&sample, &sound).unwrap();
    assert_eq!(ended(&p)["changed"], 1);
    assert_eq!(answer(&p, c"refreshed"), serde_json::Value::Null, "told once");
    assert!(loud(p.process(4800, &[])), "the note goes on after the read");
    let (w0, w1) = note_off(69);
    p.process(4800, &[(0, w0, w1)]);
    let (w0, w1) = note_on(69, 0xC000, 0, 0);
    assert!(loud(p.process(4800, &[(0, w0, w1)])), "a new note plays the new program");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_instrument_that_changed_often_under_held_notes_says_that_it_waits_for_one_to_end() {
    let dir = fixtures("often");
    let main = dir.join("loop.sfz");
    let text = std::fs::read_to_string(&main).unwrap();
    let p = Plugin::new();
    assert!(p.load(&main));
    unsafe { assert!((*p.0).activate.unwrap()(p.0, 48000.0, 1, 4800)) };
    let mut size = text.len();
    let mut waits = || {
        size += 1;
        std::fs::write(&main, format!("{text:<size$}")).unwrap();
        let told = look(&p);
        assert_eq!((told["changed"].as_u64(), told["error"].is_null()), (Some(1), true), "{told}");
        told["waits"] == true
    };
    let held: Vec<bool> = (0..4)
        .map(|_| {
            let (w0, w1) = note_on(69, 0xC000, 0, 0);
            p.process(480, &[(0, w0, w1)]);
            waits()
        })
        .collect();
    assert_eq!(held, [false, false, false, true], "the fifth program has no room");
    let (w0, w1) = note_off(69);
    p.process(48000, &[(0, w0, w1)]);
    p.process(480, &[]);
    assert!(!waits(), "the notes ended");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_sample_that_is_half_written_leaves_the_sound_from_before() {
    let dir = fixtures("half");
    let main = two_samples(&dir);
    let sample = dir.join("e660.wav");
    let whole = std::fs::read(&sample).unwrap();
    let p = Plugin::new();
    assert!(p.load(&main));
    let memory = || answer(&p, c"describe")["memory"].as_u64();
    let before = memory();
    let why = |size: usize| {
        std::fs::write(&sample, &whole[..size]).unwrap();
        let told = look(&p);
        assert_eq!(told["changed"], 1, "{size} bytes: {told}");
        told["kept"]["why"].as_str().map(str::to_string)
    };
    assert!(why(20).is_some_and(|why| why.contains("e660.wav: ")), "it does not decode");
    assert_eq!(why(30000), Some(format!("{}: shorter than its header says", sample.display())));
    assert_eq!((memory(), answer(&p, c"missing-files")), (before, serde_json::Value::Null));
    let warnings = answer(&p, c"describe")["warnings"].to_string();
    assert!(warnings.contains("its sound from before plays"), "{warnings}");
    assert_eq!(why(whole.len()), None, "the whole file plays");
    assert_eq!(answer(&p, c"describe")["warnings"], serde_json::json!([]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_instrument_is_reported_and_kept() {
    let p = Plugin::new();
    assert!(!p.load(std::path::Path::new("/nowhere/strings.sfz")));
    let (_, json) = p.call(c"describe");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["path"], "/nowhere/strings.sfz");
    assert!(v["error"].as_str().unwrap().contains("strings.sfz"));
}

#[test]
fn a_state_whose_instrument_is_missing_is_refused_with_the_path_in_the_log() {
    let mut heard = Vec::new();
    let host = logging_host(&mut heard);
    let p = Plugin::with_host(&host);
    let state = br#"{"version":1,"instrument":"/nowhere/Tuba.sfz","params":{}}"#.to_vec();
    assert!(!p.load_state(state), "the state is refused");
    let (_, json) = p.call(c"describe");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["path"], "/nowhere/Tuba.sfz", "the path is kept");
    drop(p);
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].starts_with("cannot read its instrument /nowhere/Tuba.sfz: "), "{heard:?}");
}
