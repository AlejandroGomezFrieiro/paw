//! Where a plugin is and which plugin of its file it is: what a process
//! needs to make the plugin without a scan and without the plugin cache.

use std::path::PathBuf;
use std::rc::Rc;

use paw_engine::{DeviceFactory, DeviceFormat, DeviceInfo};
use serde::{Deserialize, Serialize};

use crate::{PluginDirs, clap, lv2, vst3};

/// One plugin, as the scan of the program found it. The program gives it
/// to the helper of the plugin, which makes the plugin from it alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "format", rename_all = "lowercase")]
pub(crate) enum PluginSource {
    /// A CLAP library and the id of the plugin in it.
    Clap { library: PathBuf, id: String },
    /// A VST3 bundle and the class id of the plugin in it (32 hex digits).
    /// The vendor and the name find the presets of the plugin.
    Vst3 { bundle: PathBuf, class: String, vendor: String, name: String },
    /// An LV2 plugin by its URI, and the folders that the lilv world reads.
    Lv2 { uri: String, folders: Vec<PathBuf> },
}

impl std::fmt::Display for PluginSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Clap { library: file, .. } | Self::Vst3 { bundle: file, .. } => write!(f, "{}", file.display()),
            Self::Lv2 { uri, .. } => write!(f, "{uri}"),
        }
    }
}

impl PluginSource {
    /// The factory that makes the plugin in this process, as `info`. `dirs`
    /// gives the folders of the libraries and presets that the plugin needs.
    /// `None` when the id is not one that the format can use.
    pub(crate) fn factory(&self, info: DeviceInfo, dirs: &PluginDirs) -> Option<Rc<dyn DeviceFactory>> {
        match self {
            Self::Clap { library, .. } => clap::factory(info, library, dirs),
            Self::Vst3 { bundle, .. } => vst3::factory(info, bundle, dirs),
            Self::Lv2 { uri, folders } => Some(lv2::factory(info, uri, folders.as_slice().into(), dirs)),
        }
    }

    /// Whether the file of the plugin is on the disk. lilv finds an LV2
    /// plugin by its URI, so an LV2 source is always there.
    pub(crate) fn is_there(&self) -> bool {
        match self {
            Self::Clap { library: file, .. } | Self::Vst3 { bundle: file, .. } => file.exists(),
            Self::Lv2 { .. } => true,
        }
    }

    /// The description of the plugin that a helper makes it as, under
    /// `kind`: the fields that the factory of its format reads.
    pub(crate) fn helper_info(&self, kind: &str) -> DeviceInfo {
        let base = DeviceInfo { kind: kind.into(), name: kind.into(), ..DeviceInfo::default() };
        match self {
            Self::Clap { id, .. } => DeviceInfo { format: DeviceFormat::Clap, id: id.clone(), ..base },
            Self::Vst3 { class, vendor, name, .. } => DeviceInfo {
                format: DeviceFormat::Vst3,
                id: class.clone(),
                vendor: vendor.clone(),
                name: name.clone(),
                ..base
            },
            Self::Lv2 { uri, .. } => DeviceInfo { format: DeviceFormat::Lv2, id: uri.clone(), ..base },
        }
    }
}
