//! Why a device that is made apart from the main loop did not start: the
//! engine gives it, and the kernel tells it in its events and its views.

use serde::Serialize;

/// The step of a load that a device was in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum LoadStep {
    /// The make of the plugin.
    Make,
    /// The load of its saved state.
    State,
}

/// Why a device made apart did not start, as a kind with its fields: the
/// messages, the problems list and the memory of failed loads read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LoadCause {
    /// It made no progress for the limit, in `step`.
    Hung { step: LoadStep },
    /// Its process ended: by a `signal`, or with the exit `code`.
    Crashed {
        #[serde(skip_serializing_if = "Option::is_none")]
        signal: Option<i32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        code: Option<i32>,
    },
    /// The plugin refused, in its own `words`.
    Refused { words: String },
    /// The library or the plugin of the kind is not there.
    NotFound,
    /// The answers of its process made no sense, or the host failed.
    Broken { words: String },
}
