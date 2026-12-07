//! What each seat typed, and the keys that the kernel takes for it with
//! no call into Lua.
//!
//! At the end of each turn, Lua says whether the kernel can take the keys
//! of a seat ([`Native`]): the seat is in normal mode with nothing half
//! typed in Lua, and the focused view has the shape that the built-in
//! actions need. The kernel then takes a count, the keys of a binding that
//! waits for more keys, and a binding that runs a built-in action. Each
//! other key goes to Lua, which goes on from the keys that wait in the
//! kernel ([`Seats::take_typing`]). After a key that goes to Lua, the
//! shape is gone until Lua gives it again at the end of the turn: the key
//! can change what the next keys of the same turn mean.

use std::collections::HashMap;
use std::rc::Rc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Action, Binding, Bindings, Mode};
use crate::model::Id;
use crate::view_state::{Cursor, SeatId};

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
    /// The keys joined, and the key that the lookup tries after them.
    #[serde(skip)]
    #[schemars(skip)]
    joined: String,
}

impl Typing {
    pub(crate) fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.count.is_none()
    }

    /// The keys as the undo step names them: the count, the keys that
    /// waited and the last key.
    pub(crate) fn typed(&self, last: &str) -> String {
        let count = self.count.map(|n| n.to_string()).unwrap_or_default();
        format!("{count}{}{last}", self.joined)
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
    /// The keys make a binding that runs a built-in action. The keys
    /// before it and the count still wait: [`Seats::ran`] takes them when
    /// the action runs, [`Seats::give_to_lua`] leaves them to Lua when it cannot.
    Runs { action: Action, binding: Rc<Binding> },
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

/// The per-seat state of the keymap: the shape that Lua gave, the keys
/// that wait, and the jumps that Lua has not put on its list.
#[derive(Debug, Default)]
pub(crate) struct Seats {
    native: HashMap<SeatId, Native>,
    typing: HashMap<SeatId, Typing>,
    jumps: HashMap<SeatId, Vec<Cursor>>,
}

impl Seats {
    /// Take the key `key` of `seat` at `now` (milliseconds of the
    /// schedule clock) with `bindings`, or give it to Lua.
    pub(crate) fn feed(&mut self, bindings: &Bindings, seat: SeatId, key: &str, now: f64) -> Fed {
        let fed = {
            let Some(native) = self.native.get(&seat) else { return Fed::Lua };
            let typing = self.typing.entry(seat).or_default();
            step(typing, native, bindings, key, now)
        };
        if fed == Fed::Lua {
            self.give_to_lua(seat);
        }
        fed
    }

    /// A key of `seat` goes to Lua: the kernel takes no key of the seat
    /// until Lua gives the shape again at the end of the turn.
    pub(crate) fn give_to_lua(&mut self, seat: SeatId) {
        self.native.remove(&seat);
    }

    /// The built-in action of the last key of `seat` ran: take the keys
    /// that waited before it.
    pub(crate) fn ran(&mut self, seat: SeatId) -> Typing {
        self.typing.remove(&seat).unwrap_or_default()
    }

    /// Lua says what the kernel can do with the keys of `seat` until the
    /// next turn of Lua: take them in a view (`native`), or none.
    pub(crate) fn set_native(&mut self, seat: SeatId, native: Option<Native>) {
        match native {
            Some(native) => self.native.insert(seat, native),
            None => self.native.remove(&seat),
        };
    }

    /// What Lua said the kernel can do with the keys of `seat`.
    pub(crate) fn native(&self, seat: SeatId) -> Option<&Native> {
        self.native.get(&seat)
    }

    /// The keys that `seat` typed and that wait in the kernel.
    pub(crate) fn typing(&self, seat: SeatId) -> Option<&Typing> {
        self.typing.get(&seat).filter(|typing| !typing.is_empty())
    }

    /// Take the keys that `seat` typed and that wait in the kernel: Lua
    /// goes on from them.
    pub(crate) fn take_typing(&mut self, seat: SeatId) -> Option<Typing> {
        self.typing.remove(&seat).filter(|typing| !typing.is_empty())
    }

    /// A built-in action of `seat` jumps from `from`: the place goes on the
    /// jump list of Lua at the end of the turn.
    pub(crate) fn jumped(&mut self, seat: SeatId, from: Cursor) {
        self.jumps.entry(seat).or_default().push(from);
    }

    /// Take the places that the built-in actions of `seat` jumped from, oldest first.
    pub(crate) fn take_jumps(&mut self, seat: SeatId) -> Vec<Cursor> {
        self.jumps.remove(&seat).unwrap_or_default()
    }

    /// Forget what a seat that closed typed and what Lua said of it.
    pub(crate) fn close(&mut self, seat: SeatId) {
        self.native.remove(&seat);
        self.typing.remove(&seat);
        self.jumps.remove(&seat);
    }
}

/// What the kernel does with `key` after the keys of `typing`, in the view
/// that `native` describes.
fn step(typing: &mut Typing, native: &Native, bindings: &Bindings, key: &str, now: f64) -> Fed {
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
            return Fed::Waits { hint: start_hint(typing, now, native.hint_delay), draws_all };
        }
        if key == "\"" {
            return Fed::Lua;
        }
    }
    let before = typing.joined.len();
    typing.joined.push_str(key);
    let found = bindings.lookup(Mode::Normal, &native.scopes, &typing.joined);
    let fed = match (found.exact, found.longer) {
        (Some(binding), false) => match binding.action() {
            Some(action) => Fed::Runs { action, binding: Rc::clone(binding) },
            None => Fed::Lua,
        },
        (None, true) => {
            typing.keys.push(key.to_owned());
            return Fed::Waits { hint: start_hint(typing, now, native.hint_delay), draws_all };
        }
        _ => Fed::Lua,
    };
    typing.joined.truncate(before);
    fed
}

/// Start the time of the hint of `typing`, unless it runs: gives the wait
/// until it shows.
fn start_hint(typing: &mut Typing, now: f64, delay: f64) -> Option<f64> {
    if typing.hint_at.is_some() {
        return None;
    }
    typing.hint_at = Some(now + delay);
    Some(delay)
}
