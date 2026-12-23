//! `paw.api`: devices and plugins.

use std::collections::BTreeMap;
use std::path::Path;

use paw_engine::device::{AskedNote, SilentNote};
use serde::Serialize;

use crate::events::RescanProgress;
use crate::model::Id;
use crate::session::{DeviceOpts, DevicePatch, DeviceQuery, DeviceSnapshot, DeviceType, ParamView, PresetLoad, SilentNotes};

use super::typed::{Bytes, Data, Many, Raw};
use super::{LuaResult, field_to_lua, from_lua, patch, to_lua};

/// What `plugins_add_dir` found: the device kinds, and notes on the files
/// that paw cannot use.
#[derive(Serialize, schemars::JsonSchema)]
struct PluginDir {
    kinds: Vec<String>,
    notes: Vec<String>,
}

/// A device that refused the data of `device_post`, and why.
#[derive(Serialize, schemars::JsonSchema)]
struct DeviceRefusal {
    device: Id,
    error: String,
}

/// What a plugin calls its keys, by pitch.
#[derive(Serialize)]
#[serde(transparent)]
struct NoteNames(BTreeMap<u8, String>);

impl schemars::JsonSchema for NoteNames {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "NoteNames".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "x-teal": "{integer: string}" })
    }
}

/// Whether `key` names an entry of `device_get` that the project keeps,
/// which the engine does not change.
fn is_project_entry(key: &str) -> bool {
    matches!(key, "id" | "kind" | "part" | "index" | "bypass" | "offline" | "meta" | "overrides")
}

functions! {
    /// Each kind of device installed.
    fn device_types(_, sh) -> Vec<DeviceType<'_>> = Ok(sh.session.borrow().device_types());
    /// paw's schema of the chain language, as JSON text: each kind of
    /// device that paw has now (with the plugins and the Lua devices of
    /// the extensions), and each kind of split and modulator. It is what
    /// `paw chain schema` prints, for a language server or another tool.
    fn chain_schema(_, sh) -> String { Ok(crate::chain_schema::json(&sh.session.borrow())) }
    /// The kind of device installed that answers `query`, `{ kind, format,
    /// id, name, vendor }` (each optional), as an entry of `device_types`;
    /// nil when none does. It looks by `kind` (an old name too), else by
    /// the plugin's own `id` (a CLAP id, a VST3 class id in either case,
    /// an LV2 URI), else by `name` with the `vendor` (a kind without a
    /// vendor answers any), else by `name` in any case; `format` ("clap",
    /// "vst3", "lv2", "builtin") keeps to one format. The list of all
    /// kinds is not made, so it is quick with many plugins.
    /// `device_find_all` gives all that answer.
    /// @type function(query: types.DeviceQuery): types.DeviceType
    fn device_find(lua, sh, query: Data<DeviceQuery>) -> Raw {
        let session = sh.session.borrow();
        let found = session.device_find(&query.0);
        if query.0.all {
            to_lua(lua, &found).map(Raw)
        } else {
            super::to_lua(lua, &found.into_iter().next()).map(Raw)
        }
    }
    /// Each kind of device installed that answers `query` (see
    /// `device_find`): all that answer the first test that finds one.
    fn device_find_all(_, sh, query: Data<DeviceQuery>) -> Vec<DeviceType<'_>> = Ok(sh.session.borrow().device_find(&query.0));
    /// A device. Its parameters are those of the instance that the engine
    /// runs, so paw brings the engine up to date first: right after an
    /// undo the device would otherwise read as missing. With `key`, only
    /// that entry of the table. paw still reads the whole device, but makes
    /// only that entry into Lua, where the whole table lists each parameter
    /// twice. An entry that the project keeps (`kind`, `part`, `meta`) does
    /// not bring the engine up to date, so it is much quicker. The entry
    /// `status` is read without the rest of the device.
    /// @type function(id: integer): types.Device
    fn device_get(lua, sh, id: Id, key: Option<String>) -> Raw {
        if !key.as_deref().is_some_and(is_project_entry) {
            sh.session.borrow_mut().flush();
        }
        let session = sh.session.borrow();
        match key.as_deref() {
            Some("status") => to_lua(lua, &session.device_status(id).lua()?),
            Some(key) => {
                let view = session.device_view(id).lua()?;
                field_to_lua(lua, |lua| view.field(key, lua))
            }
            None => to_lua(lua, &session.device_view(id).lua()?),
        }
        .map(Raw)
    }
    /// The device as plain data, as `paw.restore_device` takes it: its
    /// kind, the state of its plugin or else its parameters, and where it
    /// listens and plays (`Device:snapshot`).
    fn device_snapshot(_, sh, id: Id) -> DeviceSnapshot {
        sh.session.borrow_mut().device_snapshot(id).lua()
    }
    /// Add a device of `kind` to a part, and give its id.
    fn device_add(_, sh, part: Id, kind: String, opts: Option<Data<DeviceOpts>>) -> Id {
        let _outside = crate::watchdog::outside();
        sh.session.borrow_mut().device_add(part, &kind, opts.map(|o| o.0).unwrap_or_default()).lua()
    }
    /// Take a device away.
    fn device_remove(_, sh, id: Id) -> () { sh.session.borrow_mut().doc.device_remove(id).lua() }
    /// Move a device to place `index` (from 1) in the chain of `part`.
    fn device_move(_, sh, id: Id, part: Id, index: usize) -> () {
        sh.session.borrow_mut().doc.device_move(id, part, index.saturating_sub(1)).lua()
    }
    /// Change a device: a table of the entries to change, as `device_get`
    /// gives them, or one `key` and its value. Only the key form clears
    /// an entry (`nil`).
    /// @type function(id: integer, patch: types.DeviceChanges)
    /// @type function(id: integer, key: string, value: nil)
    fn device_set(lua, sh, id: Id, key: Raw, value: Raw) -> () {
        let changes: DevicePatch = patch(lua, key.0, value.0)?;
        let mut session = sh.session.borrow_mut();
        session.check_pairs(id, changes.pairs()).lua()?;
        session.doc.device_patch(id, changes).lua()
    }
    /// Set a parameter of a device, named by its key, the device's own id for
    /// it or its name. The value is a number, or text as the device reads it
    /// ("440 Hz", "Saw").
    /// @type function(id: integer, name: string, value: number | string)
    fn device_set_param(lua, sh, id: Id, name: String, value: Raw) -> () {
        let mut session = sh.session.borrow_mut();
        let value = match value.0 {
            mlua::Value::String(text) => session.param_parse(id, &name, &text.to_str()?).lua()?,
            other => from_lua::<f64>(lua, other)?,
        };
        session.device_set_param(id, &name, value).lua()
    }
    /// One parameter of a device, named by its key, the device's own id for it
    /// or its name: its entry of `param_info`, with `value` (now) and `text`
    /// (that value as the device writes it).
    fn device_param(_, sh, id: Id, name: String) -> ParamView<'_> = {
        let now = {
            let mut session = sh.session.borrow_mut();
            session.flush();
            session.device_param(id, &name).lua()?
        };
    } sh.session.borrow().param_view(id, now).lua();
    /// A value of a parameter as text, as the device writes it ("440 Hz").
    /// Without a value, the value now.
    fn device_param_text(_, sh, id: Id, name: String, value: Option<f64>) -> String {
        let mut session = sh.session.borrow_mut();
        session.flush();
        let value = match value {
            Some(value) => value,
            None => session.device_param(id, &name).lua()?.value,
        };
        session.param_text(id, &name, value).lua()
    }
    /// The value that a text stands for, for a parameter, as the device reads it.
    /// An error when the device cannot read the text.
    fn device_param_parse(_, sh, id: Id, name: String, text: String) -> f64 {
        let mut session = sh.session.borrow_mut();
        session.flush();
        session.param_parse(id, &name, &text).lua()
    }
    /// Load a preset into a device, as one undo step:
    /// `{ name =, state =, params =, factory =, call = }`. `call = { method =,
    /// data = }` is a `device_call` that changes the state of the plugin
    /// (`property.set` of an LV2 plugin). The state after it is kept.
    fn device_load(_, sh, id: Id, load: Option<Data<PresetLoad>>) -> () {
        sh.session.borrow_mut().device_load(id, load.map(|l| l.0).unwrap_or_default()).lua()
    }
    /// The state of a plugin. Give it as `state` when you add a copy of the device.
    fn device_state(_, sh, id: Id) -> Option<String> { sh.session.borrow_mut().device_state(id).lua() }
    /// Show or hide the window of a plugin. With no second argument, toggle it.
    fn device_editor(_, sh, id: Id, open: Option<bool>) -> bool {
        let _outside = crate::watchdog::outside();
        sh.session.borrow_mut().device_editor(id, open).lua()
    }
    /// Start again a device that stopped (a plugin that crashed).
    fn device_restart(_, sh, id: Id) -> () {
        let _outside = crate::watchdog::outside();
        sh.session.borrow_mut().device_restart(id).lua()
    }
    /// Start to read the plugin files again (all, or those that `name`
    /// matches), on a thread: paw goes on while it reads them. The scan
    /// includes the files that failed before. Returns how far it is
    /// (`{ files, of_files }`), or nil without plugins. `plugins.rescan_progress`
    /// tells how far it is, and `plugins.rescanned` its end, with notes on the
    /// files that paw cannot use. A scan with no file to read ends before
    /// the call returns.
    fn plugins_rescan(_, sh, name: Option<String>) -> Option<RescanProgress> {
        sh.session.borrow_mut().plugins_rescan(name.as_deref()).lua()
    }
    /// How far the scan of the plugin files that runs is, or nil.
    fn plugins_rescan_status(_, sh) -> Option<RescanProgress> {
        Ok(sh.session.borrow().plugins_rescan_status())
    }
    /// Find CLAP and VST3 plugins in one more directory from now on (the
    /// directory of an extension), and register the plugins in it. Returns
    /// `{ kinds, notes }`: the device kinds found there and the files that paw
    /// cannot use. Returns nil where paw cannot find plugins.
    fn plugins_add_dir(_, sh, dir: String) -> Option<PluginDir> {
        let found = sh.session.borrow_mut().host.registry.add_dir(Path::new(&dir));
        Ok(found.map(|(kinds, notes)| PluginDir { kinds, notes }))
    }
    /// The folders where paw looks for plugins, for each format, in the order
    /// that paw looks in them: `{ clap = {...}, lv2 = {...}, vst3 = {...} }`.
    /// They include the folders that `plugins_add_dir` added. Returns nil where
    /// paw cannot find plugins.
    fn plugins_dirs(_, sh) -> Option<BTreeMap<String, Vec<String>>> {
        let dirs = sh.session.borrow().host.registry.plugin_dirs();
        Ok(dirs.map(|dirs| {
            dirs.into_iter()
                .map(|(format, folders)| (format, folders.iter().map(|f| f.to_string_lossy().into_owned()).collect()))
                .collect()
        }))
    }
    /// Load an attachment: a native library that an extension ships, which
    /// paw offers each CLAP plugin that it makes from now on (see
    /// `crates/paw-plugins/include/paw_attach.h`). Returns the name of the
    /// attachment.
    fn plugins_attach(_, sh, path: String) -> String {
        sh.session.borrow_mut().host.registry.attach(Path::new(&path)).lua()
    }
    /// Stop to find plugins in a directory added with `plugins_add_dir`, and
    /// make no more devices of `kinds`, the kinds found there. Devices that
    /// exist continue to work.
    fn plugins_remove_dir(_, sh, dir: String, kinds: Vec<String>) -> () {
        sh.session.borrow_mut().host.registry.remove_dir(Path::new(&dir), &kinds);
        Ok(())
    }
    /// What a plugin calls its keys, `{ [pitch] = name }` (CLAP `note-name`).
    fn device_note_names(_, sh, id: Id) -> NoteNames { Ok(NoteNames(sh.session.borrow_mut().device_note_names(id))) }
    /// Add devices that fail on purpose (`test.panic`, `test.nan`). Tests use
    /// them to see what a bad device does to the other devices.
    fn test_devices(_, sh) -> () {
        paw_engine::guard::register_test_devices(&mut sh.session.borrow_mut().host.registry);
        Ok(())
    }
    /// Panic, as a bug in the program does. Tests use it to see what paw
    /// keeps. The panic ends the program, as a bug outside `paw.api`
    /// does, and paw writes a safety copy. With `inside`, it is a bug in
    /// this function: the call gives an error, and the program goes on.
    fn test_panic(_, _, why: String, inside: Option<bool>) -> () {
        if why.is_empty() {
            Ok(())
        } else if inside == Some(true) {
            panic!("{why}");
        } else {
            super::end_program(&why)
        }
    }
    /// Make plugins apart from the main loop (true), or wait for each as
    /// it is added (false, what scripts start with). Returns what it was.
    fn load_apart(_, sh, on: bool) -> bool { Ok(sh.session.borrow_mut().set_load_apart(on)) }
    /// A request to a device that accepts data from scripts. Bytes in, bytes out.
    fn device_call(_, sh, id: Id, method: String, data: Option<Bytes>) -> Bytes {
        let data = data.map(|d| d.0).unwrap_or_default();
        sh.session.borrow_mut().device_call(id, &method, &data).lua().map(Bytes)
    }
    /// The device that knows which notes of a part give no sound: the first
    /// device of the part that plays, when it is the only instrument there.
    /// Nil when the part has no such device, when its devices are in
    /// branches, and when it plays a file, as a frozen part does. A render
    /// asks the same device.
    fn part_instrument(_, sh, part: Id) -> Option<Id> { sh.session.borrow_mut().part_instrument(part).lua() }
    /// The notes of `notes` that a device does not sound, or does not sound
    /// each time, with the reason. The notes play in their order from a
    /// fresh start. Nil when the device tells nothing about notes. The
    /// second value is true when the device cannot be asked now, because it
    /// still loads or because the question would stop its sound: ask a
    /// device in Lua again when the song stops.
    fn device_silent_notes(_, sh, id: Id, notes: Data<Vec<AskedNote>>) -> Many<(Option<Vec<SilentNote>>, bool)> {
        let told = sh.session.borrow_mut().device_silent_notes(id, &notes.0).lua()?;
        let later = told == SilentNotes::Later;
        Ok(Many((if let SilentNotes::Told(silent) = told { Some(silent) } else { None }, later)))
    }
    /// Say that a device plays something else with no edit of the project,
    /// for example because it read a file again. The next render of a part
    /// is not compared with the one before, which it would else name as a
    /// part that plays at random.
    fn device_sound_changed(_, sh, id: Id) -> () { sh.session.borrow_mut().device_sound_changed(id).lua() }
    /// Data for all devices of a kind, now and in the future (also the devices
    /// of a render). nil removes the topic. Returns `{ { device, error } }` for
    /// the devices that refused it.
    fn device_post(_, sh, kind: String, topic: String, data: Option<Bytes>) -> Vec<DeviceRefusal> {
        let data = data.map(|d| d.0);
        let refused = sh.session.borrow_mut().device_post(&kind, &topic, data.as_deref());
        Ok(refused.into_iter().map(|(device, error)| DeviceRefusal { device, error }).collect())
    }
    /// Devices of `old`, a kind that was renamed, are made as `new`.
    fn device_alias(_, sh, old: String, new: String) -> () {
        sh.session.borrow_mut().host.registry.alias(&old, &new);
        Ok(())
    }
}
