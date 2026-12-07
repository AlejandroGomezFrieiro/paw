//! What each seat typed, and the keys that the kernel takes for it with
//! no call into Lua.
//!
//! At the end of each turn, Lua says whether the kernel can take the keys
//! of a seat ([`Native`]): the seat is in normal or visual mode with
//! nothing half typed in Lua, and the focused view has the shape that the
//! built-in actions need. The kernel then takes a count, the keys of a
//! binding that waits for more keys, a binding that runs a built-in action,
//! and in normal mode an operator with the motion or the text object after
//! it. In visual mode, `Esc` stops visual mode, and an operator or a text
//! object goes to Lua, which finds the selection. Each
//! other key goes to Lua, which goes on from the keys that wait in the
//! kernel ([`Seats::take_typing`]). After a key that goes to Lua, the
//! shape is gone until Lua gives it again at the end of the turn: the key
//! can change what the next keys of the same turn mean.

use std::collections::HashMap;
use std::rc::Rc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Action, Binding, BindingId, Bindings, Done, Edit, Grammar, Mode, RegisterCommand, Registers, Target};
use crate::model::Id;
use crate::session::{InPlace, LastPaste, WindowTime};
use crate::view_state::{SeatId, WindowId};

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
    /// The subproject of the timeline of the view, none for the song: the
    /// automatic marks of an operator go on it.
    #[serde(default)]
    pub nest: Option<Id>,
    /// The name of the view: its jump list takes the jumps of the
    /// built-in actions.
    pub view: String,
    /// The window whose scope the view shows: the places of its jump list
    /// keep the scope, and a scroll by bars scrolls it.
    pub window: WindowId,
    /// `paw.opt.ripple`: a stretch of time that goes or comes pushes what
    /// follows along.
    #[serde(default)]
    pub ripple: bool,
    /// `paw.opt.clip_length`: the length of the clip that `c` makes on a
    /// region with no length, in beats.
    #[serde(default)]
    pub clip_length: f64,
    /// How the timeline of the view counts time (`paw.time.window`). A
    /// scroll by bars runs in Lua when the window counts in a time of its
    /// own or folds time.
    #[serde(default)]
    pub time: WindowTime,
    /// The blocks of the return rows open in place (`za`): the view shows
    /// the parts of their subprojects later than their beats.
    #[serde(default)]
    pub places: Vec<InPlace>,
}

/// An operator that waits for its motion or text object: the mode `o`.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Waiting {
    /// The number of the binding of the operator.
    pub id: BindingId,
    /// The keys of the operator.
    pub keys: Vec<String>,
    /// The count typed before the operator.
    pub count: Option<u32>,
    #[serde(skip)]
    #[schemars(skip)]
    binding: Rc<Binding>,
}

/// A binding that waits for one more key, which it takes as a name (`q`
/// and `@` take the name of a register). Lua does not need it: the keys
/// of the binding are in `Typing::keys`, and Lua goes on from them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Naming {
    command: RegisterCommand,
    binding: Rc<Binding>,
}

/// The keys that a seat typed and that wait in the kernel: a register, a
/// count, then the keys of a binding that waits for more keys.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Typing {
    /// The keys of the binding so far.
    pub keys: Vec<String>,
    /// The count typed first, or after the operator.
    pub count: Option<u32>,
    /// The register that `"` named for the command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub register: Option<String>,
    /// `"` waits for the name of a register.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub naming_register: bool,
    /// The binding of the keys waits for the key that names its register.
    #[serde(skip)]
    #[schemars(skip)]
    pub naming: Option<Naming>,
    /// When the keys that can follow show, on the schedule clock in
    /// milliseconds.
    pub hint_at: Option<f64>,
    /// The operator that waits for a motion or a text object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operator: Option<Waiting>,
    /// The keys joined, and the key that the lookup tries after them.
    #[serde(skip)]
    #[schemars(skip)]
    joined: String,
}

impl Typing {
    pub(crate) fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.count.is_none() && self.operator.is_none() && self.register.is_none() && !self.naming_register
    }

    /// The keys as the undo step names them: the operator with its count,
    /// the count, the keys that waited and the last key.
    pub(crate) fn typed(&self, last: &str) -> String {
        self.keys_typed(last).concat()
    }

    /// Each key of the command, `last` at the end, as `.` types them again.
    pub(crate) fn keys_typed(&self, last: &str) -> Vec<String> {
        let digits = |count: Option<u32>| count.map(|n| n.to_string().chars().map(String::from).collect::<Vec<_>>()).unwrap_or_default();
        let mut keys = Vec::new();
        if let Some(register) = &self.register {
            keys.extend(["\"".to_owned(), register.clone()]);
        }
        if let Some(operator) = &self.operator {
            keys.extend(digits(operator.count));
            keys.extend(operator.keys.iter().cloned());
        }
        keys.extend(digits(self.count));
        keys.extend(self.keys.iter().cloned());
        keys.push(last.to_owned());
        keys
    }

    /// The count of the operator times the count of its motion, or none
    /// with neither.
    pub(crate) fn times(&self) -> Option<u32> {
        let operator = self.operator.as_ref().and_then(|operator| operator.count);
        match (operator, self.count) {
            (None, None) => None,
            (a, b) => Some(a.unwrap_or(1).saturating_mul(b.unwrap_or(1))),
        }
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
    /// `Esc` with no key that waits, in visual mode: visual mode stops.
    Escapes,
    /// The keys make a binding that runs a built-in action. The keys
    /// before it and the count still wait: [`Seats::ran`] takes them when
    /// the action runs, [`Seats::give_to_lua`] leaves them to Lua when it cannot.
    Runs { action: Action, binding: Rc<Binding> },
    /// The keys finish an operator: `target` gives its region. The keys
    /// still wait, as for [`Fed::Runs`].
    Operates { operator: Rc<Binding>, target: Target },
    /// The keys make a command of the registers: `q` or `@` with the key
    /// `name` that names a register, `q` that ends a recording, or `.`.
    /// The keys still wait, as for [`Fed::Runs`].
    Register { command: RegisterCommand, binding: Rc<Binding>, name: Option<String> },
    /// The keys make a binding that runs a built-in edit of the arrange
    /// view. The keys still wait, as for [`Fed::Runs`].
    Edits { edit: Edit, binding: Rc<Binding> },
    /// Lua takes the key, after the keys that wait in the kernel.
    Lua,
}

const ESCAPES: [&str; 2] = ["<Esc>", "<C-c>"];

/// True for a key that names a register after `"`: a letter, a digit,
/// `_` or `"`.
fn names_register(key: &str) -> bool {
    key.len() == 1 && key.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'"')
}

/// A digit of a count: any digit after the first, and a first digit that
/// is not `0` (`0` is a motion).
fn count_digit(key: &str, counting: bool) -> Option<u32> {
    let digit = key.parse::<u32>().ok().filter(|_| key.len() == 1)?;
    (counting || digit != 0).then_some(digit)
}

/// The per-seat state of the keymap: the shape that Lua gave, the keys
/// that wait, what the commands of the kernel left to Lua, the registers,
/// and where the last paste went.
#[derive(Debug, Default)]
pub(crate) struct Seats {
    native: HashMap<SeatId, Native>,
    typing: HashMap<SeatId, Typing>,
    done: HashMap<SeatId, Vec<Done>>,
    registers: HashMap<SeatId, Registers>,
    pasted: HashMap<SeatId, LastPaste>,
}

impl Seats {
    /// Take the key `key` of `seat` at `now` (milliseconds of the
    /// schedule clock) in the mode `mode` of the seat with `bindings`, or
    /// give it to Lua.
    pub(crate) fn feed(&mut self, bindings: &Bindings, seat: SeatId, typed: Typed<'_>) -> Fed {
        let fed = {
            let Some(native) = self.native.get(&seat) else { return Fed::Lua };
            let recording = self.registers.get(&seat).is_some_and(|registers| registers.recording().is_some());
            let typing = self.typing.entry(seat).or_default();
            step(typing, native, bindings, Key { typed, recording })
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

    /// Take the parts `gone` out of the rows of `seat`, in the order that
    /// stays, so that the next key of the turn finds the rows of the view
    /// after a command of the kernel removed them.
    pub(crate) fn forget_parts(&mut self, seat: SeatId, gone: &[Id]) {
        if let Some(native) = self.native.get_mut(&seat) {
            native.rows.retain(|part| !gone.contains(part));
            native.parts.retain(|part| !gone.contains(part));
        }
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

    /// A command of `seat` that the kernel ran leaves `done` to Lua.
    pub(crate) fn done(&mut self, seat: SeatId, done: Done) {
        self.done.entry(seat).or_default().push(done);
    }

    /// Take what the commands of `seat` left to Lua, oldest first.
    pub(crate) fn take_done(&mut self, seat: SeatId) -> Vec<Done> {
        self.done.remove(&seat).unwrap_or_default()
    }

    /// The registers of `seat`.
    pub(crate) fn registers(&mut self, seat: SeatId) -> &mut Registers {
        self.registers.entry(seat).or_default()
    }

    /// Where the last paste of a stretch of time of `seat` went.
    pub(crate) fn last_paste(&self, seat: SeatId) -> Option<LastPaste> {
        self.pasted.get(&seat).copied()
    }

    /// Keep where the last paste of a stretch of time of `seat` went.
    pub(crate) fn pasted(&mut self, seat: SeatId, last: Option<LastPaste>) {
        match last {
            Some(last) => self.pasted.insert(seat, last),
            None => self.pasted.remove(&seat),
        };
    }

    /// Forget what a seat that closed typed, what Lua said of it, its
    /// registers and its last paste.
    pub(crate) fn close(&mut self, seat: SeatId) {
        self.pasted.remove(&seat);
        self.native.remove(&seat);
        self.typing.remove(&seat);
        self.done.remove(&seat);
        self.registers.remove(&seat);
    }
}

/// A key that a seat typed, when, and the mode of the seat.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Typed<'a> {
    pub key: &'a str,
    /// Milliseconds of the schedule clock.
    pub now: f64,
    /// [`Mode::Normal`] or [`Mode::Visual`]: Lua gives no shape in another mode.
    pub mode: Mode,
}

/// A key that a seat typed, and whether a macro records.
#[derive(Clone, Copy, Debug)]
struct Key<'a> {
    typed: Typed<'a>,
    recording: bool,
}

/// True when a scope of `native` more specific than the view maps `key`
/// in `mode`: a key that holds keys for a while (a suggestion that shows)
/// takes it before visual mode stops (`held` in paw/keymap.tl).
fn held(native: &Native, bindings: &Bindings, mode: Mode, key: &str) -> bool {
    let inner = native.scopes.len().saturating_sub(2);
    bindings.lookup(mode, &native.scopes[..inner], key).exact.is_some()
}

/// What the kernel does with `key` after the keys of `typing`, in the view
/// that `native` describes.
fn step(typing: &mut Typing, native: &Native, bindings: &Bindings, typed: Key) -> Fed {
    let Key { typed: Typed { key, now, mode: seat_mode }, recording } = typed;
    let draws_all = native.wait_draws_all || typing.hint_at.is_some_and(|at| now >= at);
    if ESCAPES.contains(&key) {
        if typing.is_empty() {
            let escapes = seat_mode == Mode::Visual && !held(native, bindings, seat_mode, key);
            return if escapes { Fed::Escapes } else { Fed::Lua };
        }
        *typing = Typing::default();
        return Fed::Dropped { draws_all };
    }
    if typing.naming_register {
        typing.naming_register = false;
        if !names_register(key) {
            *typing = Typing::default();
            return Fed::Dropped { draws_all };
        }
        typing.register = Some(key.to_owned());
        return Fed::Waits { hint: start_hint(typing, now, native.hint_delay), draws_all };
    }
    if let Some(naming) = &typing.naming {
        return Fed::Register { command: naming.command, binding: Rc::clone(&naming.binding), name: Some(key.to_owned()) };
    }
    if typing.keys.is_empty() {
        if let Some(digit) = count_digit(key, typing.count.is_some()) {
            typing.count = Some(typing.count.unwrap_or(0).saturating_mul(10).saturating_add(digit));
            return Fed::Waits { hint: start_hint(typing, now, native.hint_delay), draws_all };
        }
        if key == "\"" {
            if typing.operator.is_some() || typing.register.is_some() {
                return Fed::Lua;
            }
            typing.naming_register = true;
            return Fed::Waits { hint: start_hint(typing, now, native.hint_delay), draws_all };
        }
        if let Some(operator) = typing.operator.as_ref().filter(|operator| operator.keys.last().is_some_and(|last| last == key)) {
            return Fed::Operates { operator: Rc::clone(&operator.binding), target: Target::Rows };
        }
    }
    let mode = if typing.operator.is_some() { Mode::Operator } else { seat_mode };
    let before = typing.joined.len();
    typing.joined.push_str(key);
    let found = bindings.lookup(mode, &native.scopes, &typing.joined);
    let fed = match (found.exact, found.longer) {
        (Some(binding), false) if mode == Mode::Operator => {
            typing.operator.as_ref().map_or(Fed::Lua, |operator| target(&operator.binding, binding))
        }
        (Some(binding), false) if mode == Mode::Visual => {
            binding.action().map_or(Fed::Lua, |action| Fed::Runs { action, binding: Rc::clone(binding) })
        }
        (Some(binding), false) if binding.grammar == Grammar::Operator => {
            let mut keys = std::mem::take(&mut typing.keys);
            keys.push(key.to_owned());
            typing.operator = Some(Waiting { id: binding.id, keys, count: typing.count.take(), binding: Rc::clone(binding) });
            typing.joined.clear();
            return Fed::Waits { hint: start_hint(typing, now, native.hint_delay), draws_all };
        }
        (Some(binding), false) => match (binding.action(), binding.register_command()) {
            _ if let Some(edit) = binding.edit() => Fed::Edits { edit, binding: Rc::clone(binding) },
            (Some(action), _) => Fed::Runs { action, binding: Rc::clone(binding) },
            (None, Some(RegisterCommand::Record)) if recording => {
                Fed::Register { command: RegisterCommand::Record, binding: Rc::clone(binding), name: None }
            }
            (None, Some(command)) if command.takes_name() => {
                typing.keys.push(key.to_owned());
                typing.naming = Some(Naming { command, binding: Rc::clone(binding) });
                typing.joined.clear();
                return Fed::Waits { hint: start_hint(typing, now, native.hint_delay), draws_all };
            }
            (None, Some(command)) => Fed::Register { command, binding: Rc::clone(binding), name: None },
            (None, None) => Fed::Lua,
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

/// What a binding of the mode `o` does after the operator that waits: a
/// built-in motion gives the region in the kernel, any other motion or
/// text object gives it in Lua, and another key is for Lua.
fn target(operator: &Rc<Binding>, binding: &Rc<Binding>) -> Fed {
    let operator = |target| Fed::Operates { operator: Rc::clone(operator), target };
    match (binding.grammar, binding.action()) {
        (Grammar::Motion, Some(action)) => operator(Target::Motion(action, Rc::clone(binding))),
        (Grammar::Object, _) if let Some(object) = binding.object() => operator(Target::Object(object, Rc::clone(binding))),
        (Grammar::Motion | Grammar::Object, _) => operator(Target::Lua(Rc::clone(binding))),
        _ => Fed::Lua,
    }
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
