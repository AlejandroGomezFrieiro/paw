//! The state of the session that a script can change outside the project:
//! the audio engine, the MIDI ports, the parts held on a file and the
//! plugins. The Lua suite marks it at its start, finds the test that
//! changed it, and puts it back after each part (`paw.api.test_state`).
//! A new state of this kind gets its row in [`Session::test_state`] and
//! in [`Session::test_state_restore`], beside the code that owns it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use paw_engine::DeviceFormat;

use super::*;

/// The state of the session at the mark, and its words by kind.
pub(crate) struct TestMark {
    labels: BTreeMap<&'static str, String>,
    engine: BackendOptions,
    without_audio: bool,
    test_ports: Vec<String>,
    own_ports: BTreeSet<String>,
    held: BTreeSet<Id>,
    plugin_folders: BTreeSet<PathBuf>,
    plugin_kinds: BTreeSet<String>,
}

impl Session {
    /// The state of each kind in words: two readings are the same state
    /// when their words are the same.
    pub(crate) fn test_state(&self) -> BTreeMap<&'static str, String> {
        let info = &self.engine.stream.info;
        let midi = if self.midi.is_open() { " with MIDI" } else { "" };
        let engine = format!("{} {} Hz {} frames{midi}", info.backend.as_str(), info.sample_rate, info.buffer_size);
        let ports: Vec<String> = self
            .midi
            .test_ports()
            .iter()
            .cloned()
            .chain(self.midi.own_ports().into_iter().map(|name| name + " (own)"))
            .collect();
        let held: Vec<String> = self.held().iter().map(ToString::to_string).collect();
        let plugins = format!("{} kinds, {} folders", self.plugin_kinds().len(), self.plugin_folders().len());
        BTreeMap::from([
            ("engine", engine),
            ("midi", format!("ports {{{}}}", ports.join(", "))),
            ("held", format!("parts {{{}}}", held.join(", "))),
            ("plugins", plugins),
        ])
    }

    /// The state now, to put back with [`Self::test_state_restore`].
    pub(crate) fn test_state_mark(&self) -> TestMark {
        TestMark {
            labels: self.test_state(),
            engine: self.engine.backend.clone(),
            without_audio: self.midi.without_audio(),
            test_ports: self.midi.test_ports().to_vec(),
            own_ports: self.midi.own_ports().into_iter().collect(),
            held: self.held().into_iter().collect(),
            plugin_folders: self.plugin_folders(),
            plugin_kinds: self.plugin_kinds(),
        }
    }

    /// Put back each kind of state whose words differ from those of
    /// `mark`. Gives the plugin folders that it took away, for the record
    /// of Lua (`paw.plugins.dirs`).
    ///
    /// # Errors
    ///
    /// The engine does not start again, or a port does not close.
    pub(crate) fn test_state_restore(&mut self, mark: &TestMark) -> Result<Vec<PathBuf>> {
        let now = self.test_state();
        let differs = |kind: &str| now.get(kind) != mark.labels.get(kind);
        if differs("engine") {
            self.set_test_ports(mark.test_ports.clone());
            self.set_midi_without_audio(mark.without_audio);
            self.engine_restart(&mark.engine)?;
        }
        if differs("midi") {
            self.set_test_ports(mark.test_ports.clone());
            for name in self.midi.own_ports() {
                if !mark.own_ports.contains(&name) {
                    self.midi_close_port(&name)?;
                }
            }
        }
        if differs("held") {
            for part in self.held() {
                if !mark.held.contains(&part) {
                    self.hold(part, None)?;
                }
            }
        }
        let mut removed = Vec::new();
        if differs("plugins") {
            for folder in self.plugin_folders() {
                if !mark.plugin_folders.contains(&folder) {
                    self.host.registry.remove_dir(&folder, &[]);
                    removed.push(folder);
                }
            }
            let added: Vec<String> = self.plugin_kinds().difference(&mark.plugin_kinds).cloned().collect();
            for kind in &added {
                self.host.registry.unregister(kind);
            }
        }
        Ok(removed)
    }

    /// The folders where paw looks for plugins, of each format.
    fn plugin_folders(&self) -> BTreeSet<PathBuf> {
        let dirs = self.host.registry.plugin_dirs().unwrap_or_default();
        dirs.into_iter().flat_map(|(_, folders)| folders).collect()
    }

    /// The kinds of device that a plugin gives.
    fn plugin_kinds(&self) -> BTreeSet<String> {
        let plugin = |format| matches!(format, DeviceFormat::Clap | DeviceFormat::Lv2 | DeviceFormat::Vst3);
        self.host.registry.iter().map(|f| f.info()).filter(|i| plugin(i.format)).map(|i| i.kind.clone()).collect()
    }
}
