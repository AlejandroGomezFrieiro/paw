//! The vertical zoom of each window: how tall the rows of its view are.
//! `paw.vzoom` reads and writes it, and keeps the rules of each view.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::Id;

use super::WindowId;

/// The rows of one part in the vertical zoom of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct PartRows {
    pub part: Id,
    pub rows: u32,
}

/// The vertical zoom of a window. A field that is none is as the options
/// say.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct VZoom {
    /// The rows of each part in the arrange view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_rows: Option<u32>,
    /// The parts with rows of their own in the arrange view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<PartRows>>,
    /// The rows of each automation lane in the arrange view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane_rows: Option<u32>,
    /// The rows of each key in the piano roll.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_rows: Option<u32>,
}

impl VZoom {
    /// True if each field is as the options say.
    fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

/// The vertical zooms of the windows of one seat. A window with no entry
/// has its rows as the options say.
#[derive(Clone, Debug, Default)]
pub(super) struct Zooms(HashMap<WindowId, VZoom>);

impl Zooms {
    pub(super) fn get(&self, window: WindowId) -> Option<&VZoom> {
        self.0.get(&window)
    }

    /// Give `window` the zoom `zoom`. Gives whether the zoom changed.
    pub(super) fn set(&mut self, window: WindowId, zoom: VZoom) -> bool {
        if zoom.is_unset() {
            return self.0.remove(&window).is_some();
        }
        if self.0.get(&window) == Some(&zoom) {
            return false;
        }
        self.0.insert(window, zoom);
        true
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

/// The horizontal zoom of a seat: the columns of each beat of the arrange
/// view (`paw.opt.zoom`). It is always in [`BeatColumns::MIN`] to
/// [`BeatColumns::MAX`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BeatColumns(f64);

impl BeatColumns {
    /// The columns of a beat before a change.
    pub(crate) const DEFAULT: f64 = 2.0;
    pub(crate) const MIN: f64 = 0.125;
    pub(crate) const MAX: f64 = 64.0;

    /// `per_beat` columns of a beat, within the range. A value that is no
    /// number gives the default.
    pub(crate) fn new(per_beat: f64) -> Self {
        if per_beat.is_nan() {
            return Self::default();
        }
        Self(per_beat.clamp(Self::MIN, Self::MAX))
    }

    pub(crate) fn per_beat(self) -> f64 {
        self.0
    }

    /// The zoom `by` times wider, within the range (`zoom by=2`).
    pub(crate) fn times(self, by: f64) -> Self {
        Self::new(self.0 * by)
    }
}

impl Default for BeatColumns {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}
