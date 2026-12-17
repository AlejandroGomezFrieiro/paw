//! What the saved types share for serde: the test that leaves a field out
//! of a file when it has its default value, and the newtypes whose
//! `Default` is not the default of the number in them.
//!
//! A field that is left out when it is default reads back as its default:
//! the field has `#[serde(default, skip_serializing_if = "is_default")]`.

use serde::{Deserialize, Serialize};

/// Whether `value` is the default of its type: the files leave it out.
pub fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// A factor that is 1 by default: the stretch of a clip, the mix of a
/// split. The files write it as a plain number.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Factor(pub f64);

impl Default for Factor {
    fn default() -> Self {
        Factor(1.0)
    }
}
