//! The keys that the kernel takes with no call into Lua.
//!
//! After each turn, Lua says whether the kernel can take the keys of a
//! seat ([`Native`]): the seat is in normal mode with nothing half typed in
//! Lua, and the focused view has the shape that the built-in actions need.
//! The kernel then takes a count, the keys of a binding that waits for
//! more keys, and a binding that runs a built-in action. Each other key
//! goes to Lua, which goes on from the keys that wait in the kernel
//! ([`Keymap::take_typing`]).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Action, Binding, Keymap, Mode};
use crate::model::Id;
use crate::view_state::SeatId;

/// What Lua says of the focused view of a seat, when the kernel can take
/// its keys.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
pub(crate) struct Native {
    /// The scopes of the bindings, from the most specific (`paw.keymap.scopes`).
    pub scopes: Vec<String>,
    /// The parts on the rows of the view, from the top: what `j` and `k`
    /// move over.
    pub rows: Vec<Id>,
    /// The parts of the scope of the window, in order: what `gg` and `G`
    /// count.
    pub parts: Vec<Id>,
    /// The part on the row after the last row (the master), if `j` can
    /// reach it.
    #[serde(default)]
    pub master: Option<Id>,
    /// The time after the first key of a binding that waits when the keys
    /// that can follow show (`paw.opt.hint_delay`), in milliseconds.
    pub hint_delay: f64,
    /// A key that only waits draws the whole screen, not only its lines.
    #[serde(default)]
    pub wait_draws_all: bool,
}

/// The keys that a seat typed and that wait in the kernel: a count, then
/// the keys of a binding that waits for more keys.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Typing {
    /// The keys of the binding so far.
    pub keys: Vec<String>,
    /// The count typed first.
    pub count: Option<u32>,
    /// When the keys that can follow show, on the schedule clock in
    /// milliseconds.
    pub hint_at: Option<f64>,
}

impl Typing {
    pub(crate) fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.count.is_none()
    }
}

/// What the kernel did with a key.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Fed {
    /// The key waits for more keys. `hint` is set when the keys that can
    /// follow show after that many milliseconds. `draws_all`: the frame of
    /// the key is the whole screen, not only the lines that show the keys.
    Waits { hint: Option<f64>, draws_all: bool },
    /// The key dropped the keys that waited (`Esc`).
    Dropped { draws_all: bool },
    /// The keys make a binding that runs a built-in action. `before` are
    /// the keys of the binding that waited before this key.
    Runs { action: Action, binding: Box<Binding>, count: Option<u32>, before: Vec<String> },
    /// Lua takes the key, after the keys that wait in the kernel.
    Lua,
}

const ESCAPES: [&str; 2] = ["<Esc>", "<C-c>"];

/// A digit of a count: any digit after the first, and a first digit that
/// is not `0` (`0` is a motion).
fn count_digit(key: &str, counting: bool) -> Option<u32> {
    let digit = key.parse::<u32>().ok().filter(|_| key.len() == 1)?;
    (counting || digit != 0).then_some(digit)
}

impl Keymap {
    /// Take the key `key` of `seat` at `now` (milliseconds of the
    /// schedule clock), or give it to Lua.
    pub(crate) fn feed(&mut self, seat: SeatId, key: &str, now: f64) -> Fed {
        let Some(native) = self.native.get(&seat) else { return Fed::Lua };
        let hint_delay = native.hint_delay;
        let typing = self.typing.entry(seat).or_default();
        let draws_all = native.wait_draws_all || typing.hint_at.is_some_and(|at| now >= at);
        if ESCAPES.contains(&key) {
            if typing.is_empty() {
                return Fed::Lua;
            }
            *typing = Typing::default();
            return Fed::Dropped { draws_all };
        }
        if typing.keys.is_empty() {
            if let Some(digit) = count_digit(key, typing.count.is_some()) {
                typing.count = Some(typing.count.unwrap_or(0).saturating_mul(10).saturating_add(digit));
                return Fed::Waits { hint: Self::hint(typing, now, hint_delay), draws_all };
            }
            if key == "\"" {
                return Fed::Lua;
            }
        }
        let before = typing.keys.clone();
        let mut keys = before.concat();
        keys.push_str(key);
        let native = &self.native[&seat];
        let found = self.lookup(Mode::Normal, &native.scopes, &keys);
        let ran = found.exact.and_then(|binding| Some((binding.action()?, Box::new(binding.clone()))));
        match (found.exact.is_some(), found.longer) {
            (true, false) => match ran {
                Some((action, binding)) => {
                    let count = self.typing.remove(&seat).and_then(|typing| typing.count);
                    Fed::Runs { action, binding, count, before }
                }
                None => Fed::Lua,
            },
            (false, true) => {
                let typing = self.typing.entry(seat).or_default();
                typing.keys.push(key.to_owned());
                Fed::Waits { hint: Self::hint(typing, now, hint_delay), draws_all }
            }
            _ => Fed::Lua,
        }
    }

    /// Start the time of the hint of `typing`, unless it runs: gives the
    /// wait until it shows.
    fn hint(typing: &mut Typing, now: f64, delay: f64) -> Option<f64> {
        if typing.hint_at.is_some() {
            return None;
        }
        typing.hint_at = Some(now + delay);
        Some(delay)
    }

    /// A built-in action of the binding of `seat` cannot apply: the keys
    /// `before` and the count wait again, and Lua takes the last key.
    pub(crate) fn give_back(&mut self, seat: SeatId, before: Vec<String>, count: Option<u32>) {
        let typing = self.typing.entry(seat).or_default();
        typing.keys = before;
        typing.count = count;
    }
}
