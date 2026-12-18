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

/// What [`Session::test_state_restore`] did.
#[derive(Default)]
pub(crate) struct Restored {
    /// The plugin folders that it took away, for the record of Lua
    /// (`paw.plugins.dirs`).
    pub(crate) removed: Vec<PathBuf>,
    /// The kinds that did not come back, in words.
    pub(crate) errors: Vec<String>,
}

impl Restored {
    fn failed<T>(&mut self, result: Result<T>) {
        if let Err(e) = result {
            self.errors.push(format!("{e:#}"));
        }
    }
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
    /// `mark`. Each kind comes back even when an earlier kind fails, and
    /// the engine starts again last.
    pub(crate) fn test_state_restore(&mut self, mark: &TestMark) -> Restored {
        let now = self.test_state();
        let differs = |kind: &str| now.get(kind) != mark.labels.get(kind);
        let mut out = Restored::default();
        if differs("midi") || differs("engine") {
            self.set_test_ports(mark.test_ports.clone());
        }
        if differs("midi") {
            for name in self.midi.own_ports() {
                if !mark.own_ports.contains(&name) {
                    out.failed(self.midi_close_port(&name));
                }
            }
        }
        if differs("held") {
            for part in self.held() {
                if !mark.held.contains(&part) {
                    out.failed(self.hold(part, None));
                }
            }
        }
        if differs("plugins") {
            for folder in self.plugin_folders() {
                if !mark.plugin_folders.contains(&folder) {
                    self.host.registry.remove_dir(&folder, &[]);
                    out.removed.push(folder);
                }
            }
            let added: Vec<String> = self.plugin_kinds().difference(&mark.plugin_kinds).cloned().collect();
            for kind in &added {
                self.host.registry.unregister(kind);
            }
        }
        if differs("engine") {
            self.set_midi_without_audio(mark.without_audio);
            out.failed(self.engine_restart(&mark.engine));
        }
        out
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

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;
    use paw_engine::device::{DeviceFactory, DeviceInfo, Instance};

    use super::*;
    use crate::document::PartOpts;

    /// A kind of plugin device that the registry lists and that makes no device.
    struct Plugin(DeviceInfo);

    impl DeviceFactory for Plugin {
        fn info(&self) -> &DeviceInfo {
            &self.0
        }
        fn create(&self, _sample_rate: f32, _max_block: usize) -> anyhow::Result<Instance> {
            anyhow::bail!("a plugin of the test makes no device")
        }
    }

    /// A session on the null backend that looks for plugins in the folders of `dirs`.
    fn session(dirs: &Rc<RefCell<Vec<PathBuf>>>) -> Session {
        let mut registry = Registry::with_builtins();
        let read = Rc::clone(dirs);
        registry.set_plugin_dirs(Rc::new(move || vec![("clap".into(), read.borrow().clone())]));
        let removed = Rc::clone(dirs);
        registry.set_remove_dir(Rc::new(move |dir| removed.borrow_mut().retain(|d| d != dir)));
        Session::for_test(BackendChoice::Null, registry)
    }

    #[test]
    fn each_kind_that_a_test_changed_comes_back_to_the_mark_in_one_restore() {
        let dirs = Rc::default();
        let mut session = session(&dirs);
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        let before = session.test_state();
        let mark = session.test_state_mark();

        session.set_test_ports(vec!["zz keys".into()]);
        session.hold(part, Some("held.wav".into())).unwrap();
        dirs.borrow_mut().push("/plugins of the test".into());
        let info = DeviceInfo { kind: "clap:zz".into(), format: DeviceFormat::Clap, ..Default::default() };
        session.host.registry.register(Rc::new(Plugin(info)));
        let other = BackendOptions { sample_rate: Some(44100), ..session.engine.backend.clone() };
        session.engine_restart(&other).unwrap();
        let changed = session.test_state();
        for kind in ["engine", "midi", "held", "plugins"] {
            assert_ne!(changed[kind], before[kind], "the test changed the {kind}");
        }

        let done = session.test_state_restore(&mark);
        assert!(done.errors.is_empty(), "{:?}", done.errors);
        assert_eq!(done.removed, [PathBuf::from("/plugins of the test")], "the folder for the record of Lua");
        assert_eq!(session.test_state(), before);
    }
}
