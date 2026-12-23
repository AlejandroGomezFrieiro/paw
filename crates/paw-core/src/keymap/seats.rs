//! What each seat typed, and the keys that the kernel takes for it with
//! no call into Lua.
//!
//! At the end of each turn, Lua says whether the kernel can take the keys
//! of each seat in which Lua ran ([`Native`]): the seat is in normal or
//! visual mode with nothing half typed in Lua, and the focused view is the
//! arrange view, whose rows the kernel reads in the row map of its window
//! (`crate::rows`), or the piano roll, whose rows of pitch it reads in the
//! pitch map of its window. The kernel then takes a count, the keys of a
//! binding that waits for more keys, a binding that runs a built-in action,
//! and in normal mode an operator with the motion or the text object after
//! it. In visual mode, `Esc` stops visual mode, and an operator or a text
//! object goes to Lua, which finds the selection. Each
//! other key goes to Lua, which goes on from the keys that wait in the
//! kernel ([`Seats::take_typing`]). After a key that goes to Lua, the
//! shape is gone until Lua gives it again at the end of the turn: the key
//! can change what the next keys of the same turn mean.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Action, Binding, HeadScopes, RowAt, BindingId, Bindings, Done, Edit, Grammar, Mode, Operator, RegisterCommand, Registers, Target};
use crate::session::{LastPaste, RippleMode};
use crate::closing::Closing;
use crate::view_state::{SeatId, WindowId};

/// What Lua alone knows of the focused view of a seat, when the kernel
/// can take its keys. The rows, the parts, the master, the subproject and
/// the time of the window are in its row map (`crate::rows`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Native {
    /// The scopes of the bindings, from the most specific
    /// (`paw.keymap.scopes`). In the arrange view (no `roll`) the scope of
    /// the cursor's row is not in it: the kernel puts it first at each key
    /// (`RowAt`), so a move that the kernel takes changes it.
    pub scopes: Vec<String>,
    /// The time after the first key of a binding that waits when the keys
    /// that can follow show (`paw.opt.hint_delay`), in milliseconds.
    pub hint_delay: f64,
    /// A key that only waits draws the whole screen, not only its lines.
    #[serde(default)]
    pub wait_draws_all: bool,
    /// The name of the view: its jump list takes the jumps of the
    /// built-in actions.
    pub view: String,
    /// The window whose scope the view shows: the places of its jump list
    /// keep the scope, and a scroll by bars scrolls it.
    pub window: WindowId,
    /// `paw.opt.ripple`: what a stretch of time that goes or comes pushes
    /// along.
    #[serde(default)]
    pub ripple: RippleMode,
    /// `paw.opt.clip_length`: the length of the clip that `c` makes on a
    /// region with no length, in beats.
    #[serde(default)]
    pub clip_length: f64,
    /// The view is the piano roll: the kernel runs its motions, the
    /// operators `d` and `y` with the motions of the roll and the note
    /// objects, and `x`, `p` and `P`. It gives each other key of a binding
    /// to Lua.
    #[serde(default)]
    pub roll: Option<super::RollNative>,
    /// The window shows a surface (`paw.surface`): the kernel runs the
    /// actions over its boxes (`box.*`, `surface.scroll`), and gives each
    /// other key of a binding to Lua.
    #[serde(default)]
    pub surface: bool,
    /// The view is a text buffer: the kernel runs its motions, the edits
    /// of normal mode and `dd`, `yy`. It gives each other key of a binding
    /// to Lua.
    #[serde(default)]
    pub text: Option<TextNative>,
    /// The view is the mixer: the kernel runs its motions along a strip
    /// and to the next column, and gives each other key to Lua.
    #[serde(default)]
    pub mixer: Option<MixerNative>,
    /// The grid cell that holds the cursor of the arrange view: a range of
    /// time in visual mode ends at its end.
    #[serde(default)]
    pub cell: Option<super::TimeCell>,
}

/// What the kernel needs of a window that shows a text buffer.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TextNative {
    /// The buffer that the window shows.
    pub buffer: crate::textbuf::BufferId,
}

/// The window of the mixer whose keys the kernel takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct MixerNative {
    pub window: WindowId,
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
    #[cfg(test)]
    pub(crate) fn counting(count: u32) -> Self {
        Self { count: Some(count), ..Self::default() }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.count.is_none() && self.operator.is_none() && self.register.is_none() && !self.naming_register
    }

    /// The keys that wait, as the rows along the bottom show them: the
    /// register, the operator with its count, the count, then the keys of
    /// the binding (`"a2d3`).
    pub(crate) fn shown(&self) -> String {
        let count = |count: Option<u32>| count.map(|n| n.to_string()).unwrap_or_default();
        let register = self.register.as_ref().map(|name| format!("\"{name}")).unwrap_or_default();
        let naming = if self.naming_register { "\"" } else { "" };
        let operator = self.operator.as_ref().map(|operator| format!("{}{}", count(operator.count), operator.keys.concat())).unwrap_or_default();
        format!("{register}{naming}{operator}{}{}", count(self.count), self.keys.concat())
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
    /// view or the piano roll. The keys still wait, as for [`Fed::Runs`].
    Edits { edit: Edit, binding: Rc<Binding> },
    /// Lua takes the key, after the keys that wait in the kernel.
    Lua,
}

const ESCAPES: [&str; 2] = ["<Esc>", "<C-c>"];

/// True for a key typed with Alt, such as `<A-:>` or `<C-A-x>`. When
/// nothing takes it, Lua types it as `<Esc>` and the key (`M.dispatch` in
/// paw/keymap.tl), as a terminal sends the two typed fast as one.
pub(crate) fn has_alt(key: &str) -> bool {
    key.strip_prefix('<').is_some_and(|key| key.strip_prefix("C-").unwrap_or(key).starts_with("A-"))
}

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
    native: HashMap<SeatId, Rc<Native>>,
    /// The seats whose last shape from Lua was the piano roll. It stays
    /// while Lua takes the keys of the seat, as `windows` does.
    in_roll: HashSet<SeatId>,
    /// The window of the last view that gave each seat a shape. It stays
    /// while Lua takes the keys of the seat, for example while a float
    /// is open.
    windows: HashMap<SeatId, WindowId>,
    typing: HashMap<SeatId, Typing>,
    done: HashMap<SeatId, Vec<Done>>,
    registers: HashMap<SeatId, Registers>,
    pasted: HashMap<SeatId, LastPaste>,
}

impl Seats {
    /// Take the key `key` of `seat` at `now` (milliseconds of the
    /// schedule clock) in the mode `mode` of the seat with `bindings`, or
    /// give it to Lua. In the arrange view the scope of the cursor's row
    /// `row` comes before the scopes that Lua gave.
    pub(crate) fn feed(&mut self, bindings: &Bindings, heads: &HeadScopes, seat: SeatId, typed: Typed<'_>, row: Option<RowAt>) -> Fed {
        let fed = {
            let Some(native) = self.native.get(&seat) else { return Fed::Lua };
            let recording = self.registers.get(&seat).is_some_and(|registers| registers.recording().is_some());
            let typing = self.typing.entry(seat).or_default();
            let row = row.and_then(|row| row.scope(heads, native.window));
            let scopes: Vec<&str> = row.into_iter().chain(native.scopes.iter().map(String::as_str)).collect();
            step(typing, native, bindings, Key { typed, recording, scopes: &scopes })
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
            Some(native) => {
                self.windows.insert(seat, native.window);
                if native.roll.is_some() {
                    self.in_roll.insert(seat);
                } else {
                    self.in_roll.remove(&seat);
                }
                self.native.insert(seat, Rc::new(native))
            }
            None => {
                self.in_roll.remove(&seat);
                self.native.remove(&seat)
            }
        };
    }

    /// The grid of `seat` changed in the kernel (a zoom): the cell that Lua
    /// read for the cursor is stale until Lua gives the shape again.
    pub(crate) fn forget_cell(&mut self, seat: SeatId) {
        if let Some(native) = self.native.get_mut(&seat) {
            Rc::make_mut(native).cell = None;
        }
    }

    /// The window of the last view that gave `seat` a shape: the window
    /// of its arrange view, also while Lua takes its keys.
    pub(crate) fn window(&self, seat: SeatId) -> Option<WindowId> {
        self.windows.get(&seat).copied()
    }

    /// What Lua said the kernel can do with the keys of `seat`.
    pub(crate) fn native(&self, seat: SeatId) -> Option<&Native> {
        self.native.get(&seat).map(Rc::as_ref)
    }

    /// The last view that gave `seat` a shape is the piano roll, also while
    /// Lua takes the keys of the seat.
    pub(crate) fn in_roll(&self, seat: SeatId) -> bool {
        self.in_roll.contains(&seat)
    }

    /// The same as [`Seats::native`], shared: a key that runs a built-in
    /// edit holds it while it borrows the keymap again.
    pub(crate) fn native_shared(&self, seat: SeatId) -> Option<Rc<Native>> {
        self.native.get(&seat).cloned()
    }

    /// The keys that `seat` typed and that wait in the kernel.
    #[cfg(test)]
    pub(crate) fn set_typing(&mut self, seat: SeatId, typing: Typing) {
        self.typing.insert(seat, typing);
    }

    pub(crate) fn typing(&self, seat: SeatId) -> Option<&Typing> {
        self.typing.get(&seat).filter(|typing| !typing.is_empty())
    }

    /// Whether keys of `seat` wait in the kernel and their hint is due at
    /// `now`: the frame shows the keys that can follow.
    pub(crate) fn hint_due(&self, seat: SeatId, now: f64) -> bool {
        self.typing(seat).and_then(|typing| typing.hint_at).is_some_and(|at| now >= at)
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

    /// True when the commands of `seat` left something to Lua.
    pub(crate) fn has_done(&self, seat: SeatId) -> bool {
        self.done.get(&seat).is_some_and(|done| !done.is_empty())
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
}

impl Closing for Seats {
    /// Forget what the seat typed, what Lua said of it, its window, its
    /// registers and its last paste.
    fn close_seat(&mut self, seat: SeatId) {
        self.pasted.remove(&seat);
        self.native.remove(&seat);
        self.in_roll.remove(&seat);
        self.windows.remove(&seat);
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

/// A key that a seat typed, whether a macro records, and the scopes of
/// the lookup, from the most specific.
#[derive(Clone, Copy, Debug)]
struct Key<'a> {
    typed: Typed<'a>,
    recording: bool,
    scopes: &'a [&'a str],
}

/// What the kernel does with `typed` when `typing` waits for the name of a
/// register. An Alt key names none: Lua types it as `<Esc>` and the key.
fn name(typing: &mut Typing, native: &Native, typed: Typed, draws_all: bool) -> Fed {
    let Typed { key, now, .. } = typed;
    if has_alt(key) {
        return Fed::Lua;
    }
    if let Some(naming) = &typing.naming {
        return Fed::Register { command: naming.command, binding: Rc::clone(&naming.binding), name: Some(key.to_owned()) };
    }
    if !names_register(key) {
        *typing = Typing::default();
        return Fed::Dropped { draws_all };
    }
    typing.naming_register = false;
    typing.register = Some(key.to_owned());
    Fed::Waits { hint: start_hint(typing, now, native.hint_delay), draws_all }
}

/// What the kernel does with `key` after the keys of `typing`, in the view
/// that `native` describes.
fn step(typing: &mut Typing, native: &Native, bindings: &Bindings, typed: Key) -> Fed {
    let Key { typed: Typed { key, now, mode: seat_mode }, recording, scopes } = typed;
    let draws_all = native.wait_draws_all || typing.hint_at.is_some_and(|at| now >= at);
    if ESCAPES.contains(&key) {
        if typing.is_empty() {
            let escapes = seat_mode == Mode::Visual && !bindings.held(seat_mode, scopes, key);
            return if escapes { Fed::Escapes } else { Fed::Lua };
        }
        *typing = Typing::default();
        return Fed::Dropped { draws_all };
    }
    if typing.naming_register || typing.naming.is_some() {
        return name(typing, native, typed.typed, draws_all);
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
    let found = bindings.lookup(mode, scopes, &typing.joined);
    let roll = native.roll.is_some();
    let text = native.text.is_some();
    let fed = match (found.exact, found.longer) {
        (Some(_), false) if text && seat_mode != Mode::Normal => Fed::Lua,
        (Some(binding), false) if mode == Mode::Operator => {
            typing.operator.as_ref().map_or(Fed::Lua, |operator| target(&operator.binding, binding))
        }
        (Some(binding), false) if native.surface => match binding.action() {
            Some(action @ Action::Box(_)) => Fed::Runs { action, binding: Rc::clone(binding) },
            _ => Fed::Lua,
        },
        (Some(binding), false) if native.mixer.is_some() => match binding.action() {
            Some(action @ Action::Mixer(_)) => Fed::Runs { action, binding: Rc::clone(binding) },
            _ => Fed::Lua,
        },
        (Some(binding), false) if roll && !takes_in_roll(binding, mode) => {
            match binding.action() {
                Some(action @ Action::Roll(_)) => Fed::Runs { action, binding: Rc::clone(binding) },
                _ => Fed::Lua,
            }
        }
        (Some(binding), false) if text && !takes_in_text(binding) => Fed::Lua,
        (Some(binding), false) if mode == Mode::Visual && binding.grammar == Grammar::Operator && binding.operator().is_some_and(Operator::takes_visual_range) => {
            Fed::Operates { operator: Rc::clone(binding), target: Target::Visual }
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

/// True when the kernel takes `binding` in the piano roll in the mode
/// `mode` as it does in the arrange view: an operator and a built-in edit
/// (`x`, `p`, `P`) in normal mode, and a command of the registers (`q`,
/// `@`, `.`). The kernel runs `d` and `y` on notes, and gives each other
/// operator its region in Lua.
fn takes_in_roll(binding: &Binding, mode: Mode) -> bool {
    let normal = mode == Mode::Normal && (binding.grammar == Grammar::Operator || binding.edit().is_some());
    normal || binding.register_command().is_some()
}

/// True when the kernel takes `binding` in a text buffer in normal mode:
/// a motion of the text, an edit of normal mode, the operators `d` and
/// `y`, and a command of the registers (`q`, `@`, `.`).
fn takes_in_text(binding: &Binding) -> bool {
    let operator = binding.text_operator().is_some_and(|operator| !operator.opens_insert());
    matches!(binding.action(), Some(Action::Text(_))) || matches!(binding.edit(), Some(Edit::Text(_))) || operator || binding.register_command().is_some()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting(count: Option<u32>, keys: &[&str]) -> Waiting {
        Waiting { id: 0, keys: keys.iter().map(|key| (*key).to_owned()).collect(), count, binding: Rc::new(Binding::default()) }
    }

    #[test]
    fn the_keys_that_wait_read_in_the_order_that_they_were_typed() {
        let typing = |register: Option<&str>, naming: bool, operator: Option<Waiting>, count: Option<u32>, keys: &[&str]| Typing {
            register: register.map(str::to_owned),
            naming_register: naming,
            operator,
            count,
            keys: keys.iter().map(|key| (*key).to_owned()).collect(),
            ..Typing::default()
        };
        let rows = [
            ("a count, an operator, a count", typing(None, false, Some(waiting(Some(2), &["d"])), Some(3), &[]), "2d3"),
            ("a register first", typing(Some("a"), false, Some(waiting(Some(2), &["d"])), Some(3), &[]), "\"a2d3"),
            ("a register that is being named", typing(None, true, None, None, &[]), "\""),
            ("a key that waits", typing(None, false, None, None, &["g"]), "g"),
            ("two keys that wait", typing(None, false, None, None, &["g", "t"]), "gt"),
            ("a named key", typing(None, false, None, None, &["<Space>"]), "<Space>"),
            ("an operator, then a count", typing(None, false, Some(waiting(None, &["d"])), Some(2), &[]), "d2"),
            ("a key that is not ASCII", typing(None, false, None, Some(4), &["é"]), "4é"),
        ];
        for (what, typing, want) in rows {
            assert_eq!(typing.shown(), want, "{what}");
        }
    }
}
