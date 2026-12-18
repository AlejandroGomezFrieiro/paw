//! `paw.api`: the flat, plain-data interface between the kernel and Lua.
//!
//! Every function here takes and returns numbers, strings and tables, never
//! live objects. The friendly objects in `require("paw")` are Lua wrappers over these, and the
//! RPC socket exposes the same functions to other processes.

#![expect(clippy::borrow_as_ptr, reason = "debt: pay down")]
#![expect(clippy::allow_attributes, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::float_cmp, reason = "debt: pay down"))]

use std::cell::Cell;
use std::marker::PhantomData;
use std::panic::AssertUnwindSafe;
use std::rc::Rc;

use mlua::{FromLuaMulti, Lua, MultiValue, Table};

use crate::watchdog;

mod lua_types;
mod shared;

use lua_types::{cell, changes, field_to_lua, options, patch};
pub(crate) use lua_types::{LiveAttr, LuaResult, LuaText, as_ms, from_lua, lua_integer, millis, to_lua, wide_integer};
pub(crate) use shared::{Env, Inbox, Seats, Shared};

// --- The guard of each function -----------------------------------------------
//
// Each function of `paw.api` is made with `guarded!`. Then a wrong argument
// gives an error that names the function ("bad argument #1 to
// `paw.api.clip_get`"), and a panic in the function gives a Lua error and
// not the end of the program. tests/api_boundary.lua checks both for each
// function.

/// The name of a function of `paw.api`, as its errors give it. `guarded!`
/// makes one type for each function, so that the conversion of the
/// arguments knows the name and stays on the fast path of mlua.
pub(crate) trait Named {
    const NAME: &'static str;
    /// [`Named::NAME`] at a fixed place, for the stall report of the
    /// watchdog ([`watchdog::kernel_call`]).
    const PLACE: &'static &'static str;
}

/// The arguments of the function `N`: a conversion that fails names it.
pub(crate) struct Args<N, A>(A, PhantomData<N>);

impl<N: Named, A: FromLuaMulti> FromLuaMulti for Args<N, A> {
    fn from_lua_multi(values: MultiValue, lua: &Lua) -> mlua::Result<Self> {
        A::from_lua_args(values, 1, Some(N::NAME), lua).map(|args| Self(args, PhantomData))
    }

    fn from_lua_args(values: MultiValue, i: usize, _to: Option<&str>, lua: &Lua) -> mlua::Result<Self> {
        A::from_lua_args(values, i, Some(N::NAME), lua).map(|args| Self(args, PhantomData))
    }

    unsafe fn from_stack_args(
        nargs: std::ffi::c_int,
        i: usize,
        _to: Option<&str>,
        lua: &mlua::state::RawLua,
    ) -> mlua::Result<Self> {
        // SAFETY: the caller keeps the contract of `from_stack_args` (the
        // `nargs` values are on the stack of `lua`), and this passes it on
        // unchanged.
        unsafe { A::from_stack_args(nargs, i, Some(N::NAME), lua) }.map(|args| Self(args, PhantomData))
    }
}

thread_local! {
    /// How many functions of `paw.api` run now on this thread, one inside
    /// another. The panic hooks of the program read it (`in_call`).
    static CALLS: Cell<u32> = const { Cell::new(0) };
    /// Set by `end_program`: the guards let its panic go on.
    static ENDING: Cell<bool> = const { Cell::new(false) };
    /// Set by `lua_code`: the guard of the function that called it lets its
    /// panic go on, once.
    static PASSING: Cell<bool> = const { Cell::new(false) };
}

/// True while a function of `paw.api` runs on this thread. A panic there
/// becomes a Lua error and the program goes on, so a panic hook must not
/// restore the terminal or write a safety copy.
pub fn in_call() -> bool {
    CALLS.get() > 0
}

/// One count of `CALLS`, for as long as a function of `paw.api` runs, also
/// when it panics.
struct Call;

impl Call {
    fn enter() -> Self {
        CALLS.set(CALLS.get() + 1);
        Self
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        CALLS.set(CALLS.get().saturating_sub(1));
    }
}

/// The count of `CALLS` put aside while Lua code that a function of
/// `paw.api` calls runs, and put back at each exit.
struct Outside(u32);

impl Outside {
    fn enter() -> Self {
        Self(CALLS.replace(0))
    }
}

impl Drop for Outside {
    fn drop(&mut self) {
        CALLS.set(self.0);
    }
}

/// Run Lua code that a function of `paw.api` calls (`events_deliver`): a
/// bug in it is not one of that function. Its panic reaches the panic
/// hooks as one outside `paw.api` (paw writes a safety copy), and the
/// guard of the function lets it go on.
pub(crate) fn lua_code<R>(f: impl FnOnce() -> R) -> R {
    let outside = Outside::enter();
    let result = std::panic::catch_unwind(AssertUnwindSafe(f));
    drop(outside);
    result.unwrap_or_else(|panic| {
        PASSING.set(true);
        std::panic::resume_unwind(panic)
    })
}

/// Panic as a bug outside `paw.api` does: the guards do not catch it, and
/// the program ends with a safety copy (`paw.api.test_panic`).
fn end_program(why: &str) -> ! {
    ENDING.set(true);
    CALLS.set(0);
    panic!("{why}");
}

/// The error of a function of `paw.api` that panicked.
fn bug(name: &str, panic: &(dyn std::any::Any + Send)) -> mlua::Error {
    let why = panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message");
    mlua::Error::runtime(format!("{name} stopped on a bug in paw: {why}"))
}

/// The body of the function `N` of `paw.api`, with its guard. Use it through
/// `guarded!`, which makes `N`.
pub(crate) fn guard<N, A, R, F>(f: F) -> impl Fn(&Lua, Args<N, A>) -> mlua::Result<R> + 'static
where
    N: Named + 'static,
    A: FromLuaMulti + 'static,
    F: Fn(&Lua, A) -> mlua::Result<R> + 'static,
{
    move |lua, Args(args, _)| {
        let call = Call::enter();
        let place = watchdog::kernel_call(N::PLACE);
        let result = std::panic::catch_unwind(AssertUnwindSafe(|| f(lua, args)));
        drop(place);
        drop(call);
        result.unwrap_or_else(|panic| {
            if ENDING.get() || PASSING.replace(false) {
                std::panic::resume_unwind(panic);
            }
            Err(bug(N::NAME, &*panic))
        })
    }
}

/// `named!(Name, "clip_get")`: the type `Name`, [`Named`] as
/// `paw.api.clip_get`.
macro_rules! named {
    ($type:ident, $name:expr) => {
        struct $type;
        impl $crate::api::Named for $type {
            const NAME: &'static str = concat!("paw.api.", $name);
            const PLACE: &'static &'static str = &concat!("paw.api.", $name);
        }
    };
}
pub(crate) use named;

/// `guarded!("clip_get", |lua, id: Id| ...)`: the function `paw.api.clip_get`
/// with its guard, for `lua.create_function`.
macro_rules! guarded {
    ($name:expr, $f:expr) => {{
        $crate::api::named!(Name, $name);
        $crate::api::guard::<Name, _, _, _>($f)
    }};
}
pub(crate) use guarded;

/// Defines `api.<name>` for each entry, with its guard. Inside a body, `$sh`
/// is the shared state. The `///` comment of an entry is its text in the
/// reference (`paw.api.api_reference`).
macro_rules! define {
    ($lua:ident, $api:ident, $shared:ident; $($(#[doc = $doc:literal])* fn $name:ident($l:pat_param, $sh:ident, $args:pat_param => $ty:ty) $body:block)*) => {
        $({
            let $sh = $shared.clone();
            $api.set(
                stringify!($name),
                $lua.create_function(guarded!(stringify!($name), move |$l, $args: $ty| $body))?,
            )?;
            $crate::api::reference::note($lua, $crate::api::reference::Untyped {
                area: module_path!(),
                name: stringify!($name),
                doc: &[$($doc),*],
                args: stringify!($args),
                types: stringify!($ty),
            });
        })*
    };
}

/// The typed functions of one area of `paw.api`. Each is
///
/// ```text
/// /// What it does, for the reference.
/// fn name(lua, sh, a: A, b: Option<B>) -> R { body }
/// fn name(lua, sh, a: A) -> R = expression;
/// fn name(lua, sh, a: A) -> R = { statements } expression;
/// ```
///
/// `lua` is the Lua state and `sh` the shared state (`_` when the body
/// does not use it). Each argument converts from Lua by its type: a
/// table that serde reads is [`typed::Data`]. The body gives
/// `mlua::Result<R>`, and serde gives `R` to Lua ([`typed::Returns`]; two
/// values are [`typed::Many`]). The form with `=` gives a value that
/// borrows from a temporary of the expression, such as a view of the
/// session: the conversion runs before the temporary goes. Its statements
/// in braces run first, as a flush of the session before a view of it.
///
/// It makes `install`, which defines each function with its guard, and
/// `signatures`, which describes each from its types and its doc comment
/// for tools/apidoc.lua (`paw.api.api_functions`).
macro_rules! functions {
    (@munch [$($done:tt)*]
        $(#[doc = $doc:literal])*
        fn $name:ident($l:pat_param, $sh:pat_param $(, $arg:ident: $aty:ty)* $(,)?) -> $ret:ty = { $($pre:tt)* } $body:expr;
        $($rest:tt)*
    ) => {
        $crate::api::functions!(@munch [$($done)* { $name [$($doc)*] ($l) ($sh) [$($arg: $aty),*] ($ret) [$($pre)*] ($body) }] $($rest)*);
    };
    (@munch [$($done:tt)*]
        $(#[doc = $doc:literal])*
        fn $name:ident($l:pat_param, $sh:pat_param $(, $arg:ident: $aty:ty)* $(,)?) -> $ret:ty = $body:expr;
        $($rest:tt)*
    ) => {
        $crate::api::functions!(@munch [$($done)* { $name [$($doc)*] ($l) ($sh) [$($arg: $aty),*] ($ret) [] ($body) }] $($rest)*);
    };
    (@munch [$($done:tt)*]
        $(#[doc = $doc:literal])*
        fn $name:ident($l:pat_param, $sh:pat_param $(, $arg:ident: $aty:ty)* $(,)?) -> $ret:ty $body:block
        $($rest:tt)*
    ) => {
        $crate::api::functions!(@munch [$($done)* { $name [$($doc)*] ($l) ($sh) [$($arg: $aty),*] ($ret) [] ($body) }] $($rest)*);
    };
    (@munch [$({ $name:ident [$($doc:literal)*] ($l:pat_param) ($sh:pat_param) [$($arg:ident: $aty:ty),*] ($ret:ty) [$($pre:tt)*] $body:tt })*]) => {
        pub(super) fn install(
            lua: &mlua::Lua,
            api: &mlua::Table,
            shared: &std::rc::Rc<$crate::api::Shared>,
        ) -> mlua::Result<()> {
            $({
                let $sh = shared.clone();
                api.set(
                    stringify!($name),
                    lua.create_function($crate::api::guarded!(
                        stringify!($name),
                        move |__lua: &mlua::Lua, ($($arg,)*): ($($aty,)*)| {
                            let $l = __lua;
                            $($pre)*
                            $crate::api::typed::give::<$ret>(__lua, $body)
                        }
                    ))?,
                )?;
            })*
            Ok(())
        }

        pub(super) fn signatures(generator: &mut schemars::SchemaGenerator) -> Vec<$crate::api::typed::Signature> {
            vec![$($crate::api::typed::Signature {
                area: module_path!(),
                name: stringify!($name),
                doc: $crate::api::typed::Signature::doc(&[$($doc),*]),
                params: vec![$($crate::api::typed::Param {
                    name: stringify!($arg),
                    rust: stringify!($aty),
                    schema: generator.subschema_for::<$aty>(),
                }),*],
                returns: <$ret as $crate::api::typed::Returns>::schemas(generator),
            }),*]
        }
    };
    (@munch [$($done:tt)*] $($bad:tt)*) => {
        compile_error!(concat!("functions!: not a typed function of paw.api: ", stringify!($($bad)*)));
    };
    ($($entries:tt)*) => {
        $crate::api::functions!(@munch [] $($entries)*);
    };
}
pub(crate) use functions;

/// The typed functions of `paw.api` (`functions!`), as tools/apidoc.lua
/// reads them, with each type that they name in `generator`.
pub(crate) fn signatures(generator: &mut schemars::SchemaGenerator) -> Vec<typed::Signature> {
    let areas: &[fn(&mut schemars::SchemaGenerator) -> Vec<typed::Signature>] = &[
        arrange::signatures,
        automation::signatures,
        bakes::signatures,
        bars::signatures,
        calls::signatures,
        clips::signatures,
        cmdline::signatures,
        devices::signatures,
        ex::signatures,
        folds::signatures,
        frame::signatures,
        graph::signatures,
        harmony::signatures,
        jumps::signatures,
        keymap::signatures,
        live::signatures,
        messages::signatures,
        frontend::signatures,
        midi::signatures,
        mixer::signatures,
        painter::signatures,
        parts::signatures,
        pick::signatures,
        project::signatures,
        registers::signatures,
        roll::signatures,
        roll_paint::signatures,
        wave_paint::signatures,
        rows::signatures,
        ruler::signatures,
        scope::signatures,
        text::signatures,
        textbuf::signatures,
        transport::signatures,
        undo::signatures,
        view_state::signatures,
        views::signatures,
        surface::signatures,
        zoom::signatures,
        lang::signatures,
    ];
    areas.iter().flat_map(|area| area(generator)).collect()
}

/// The records that the doc lines of the functions of `define!` name
/// (`/// @return types.EngineInfo`), in `generator`: each area lists the
/// Rust types of its own functions.
pub(crate) fn named_types(generator: &mut schemars::SchemaGenerator) {
    let areas: &[fn(&mut schemars::SchemaGenerator)] = &[
        chain::named_types,
        engine::named_types,
        fs::named_types,
        kinds::named_types,
        luadev::named_types,
        processes::named_types,
        screen::named_types,
        system::named_types,
        timers::named_types,
        crate::measure::named_types,
    ];
    for area in areas {
        area(generator);
    }
}

/// The version of the scripting interface, `paw.api.version`: the minor
/// number goes up with additions, the major with anything taken away or
/// changed, so that an extension can say which it needs (`requires`).
pub(crate) const API_VERSION: &str = "1.0.0";

// One file for each area of the API, each with an `install` that defines
// its functions with `define!` or `functions!`. tools/apidoc.lua reads the
// `///` comments over each `fn` of `define!`: keep the one-line form.
mod project;
mod graph;
mod parts;
mod devices;
mod clips;
mod harmony;
mod bakes;
mod kind_data;
mod automation;
mod transport;
mod midi;
mod engine;
mod undo;
mod views;
mod surface;
mod pointer;
mod animate;
mod painter;
mod mixer;
mod frame;
mod view_state;
mod pick;
mod cmdline;
mod ex;
mod textbuf;
mod scope;
mod zoom;
mod lang;
mod folds;
mod jumps;
mod keymap;
mod registers;
mod roll;
mod roll_paint;
mod wave_paint;
mod rows;
mod ruler;
mod scroll;
mod arrange;
mod screen;
mod timers;
mod live;
mod processes;
mod formats;
mod calls;
mod bars;
mod messages;
mod frontend;
mod chain;
mod kinds;
mod system;
mod text;
mod typed;
pub(crate) mod reference;
pub(crate) mod fs;
mod luadev;
pub(crate) mod tempo;
mod toml;

pub(crate) use screen::{Redraw, ask_redraw, render, render_live};
pub(crate) use screen::{draw_view, give_twins};
pub(crate) use rows::row_map as row_map_of;
pub(crate) use timers::{Fire, Timers, due_timers, held_timers_ready, hold_timer, release_held_timers, start_timer};
pub(crate) use keymap::{Operate, Operation, edit, escape_visual, operate, row_at, run_action};
pub(crate) use screen::Screen;
pub(crate) use typed::Signature;
pub(crate) use pointer::{MouseTaken, SurfaceMouseIn, surface_mouse};
pub(crate) use animate::animated;
pub(crate) use surface::tell_cursors as tell_surface_cursors;
pub(crate) use calls::{Entry, REFUSED_REQUEST, call_kernel, cmdline_entry, try_call_kernel};
pub(crate) use bars::{bars_frame, live_frame, move_frame};
pub(crate) use scroll::scroll_frame;
pub(crate) use surface::{move_frame as surface_move_frame, run_keyed as surface_key};

/// Build the `paw.api` table and make it available as `require("paw.api")`.
pub(crate) fn install(lua: &Lua, shared: &Rc<Shared>) -> mlua::Result<()> {
    let api = lua.create_table()?;
    api.set("limit_async", watchdog::ASYNC)?;
    api.set("version", API_VERSION)?;

    project::install(lua, &api, shared)?;
    parts::install(lua, &api, shared)?;
    graph::install(lua, &api, shared)?;
    devices::install(lua, &api, shared)?;
    chain::install(lua, &api, shared)?;
    clips::install(lua, &api, shared)?;
    harmony::install(lua, &api, shared)?;
    bakes::install(lua, &api, shared)?;
    automation::install(lua, &api, shared)?;
    transport::install(lua, &api, shared)?;
    live::install(lua, &api, shared)?;
    midi::install(lua, &api, shared)?;
    engine::install(lua, &api, shared)?;
    undo::install(lua, &api, shared)?;
    views::install(lua, &api, shared)?;
    surface::install(lua, &api, shared)?;
    painter::install(lua, &api, shared)?;
    roll_paint::install(lua, &api, shared)?;
    wave_paint::install(lua, &api, shared)?;
    mixer::install(lua, &api, shared)?;
    frame::install(lua, &api, shared)?;
    view_state::install(lua, &api, shared)?;
    pick::install(lua, &api, shared)?;
    cmdline::install(lua, &api, shared)?;
    ex::install(lua, &api, shared)?;
    scope::install(lua, &api, shared)?;
    zoom::install(lua, &api, shared)?;
    lang::install(lua, &api, shared)?;
    folds::install(lua, &api, shared)?;
    jumps::install(lua, &api, shared)?;
    keymap::install(lua, &api, shared)?;
    registers::install(lua, &api, shared)?;
    roll::install(lua, &api, shared)?;
    rows::install(lua, &api, shared)?;
    ruler::install(lua, &api, shared)?;
    arrange::install(lua, &api, shared)?;
    screen::install(lua, &api, shared)?;
    timers::install(lua, &api, shared)?;
    processes::install(lua, &api, shared)?;
    formats::install(lua, &api, shared)?;
    kinds::install(lua, &api, shared)?;
    system::install(lua, &api, shared)?;
    text::install(lua, &api, shared)?;
    textbuf::install(lua, &api, shared)?;
    calls::install(lua, &api, shared)?;
    bars::install(lua, &api, shared)?;
    messages::install(lua, &api, shared)?;
    frontend::install(lua, &api, shared)?;

    crate::measure::install(lua, &api, shared)?;
    tempo::install(lua, &api, shared)?;
    luadev::install(lua, &api, shared)?;
    let files = {
        let session = shared.session.borrow();
        std::rc::Rc::new(fs::Files::new(session.own_writes(), &session.places.dirs))
    };
    fs::install(lua, &api, &files)?;
    crate::scene::install(lua, &api, shared)?;

    let loaded: Table = lua.globals().get::<Table>("package")?.get("loaded")?;
    loaded.set("paw.api", api)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panic in Lua code that a function of `paw.api` calls is outside
    /// `paw.api` for the panic hooks, and goes on past the function's guard.
    #[test]
    fn a_panic_in_lua_code_goes_on_past_the_guard() {
        let lua = Lua::new();
        let seen = Rc::new(Cell::new(None));
        let inside = seen.clone();
        let deliver = lua
            .create_function(guarded!("test_deliver", move |_, ()| {
                lua_code(|| -> mlua::Result<()> {
                    inside.set(Some(in_call()));
                    panic!("a bug in a handler")
                })
            }))
            .unwrap();
        let ended = std::panic::catch_unwind(AssertUnwindSafe(|| deliver.call::<()>(())));
        assert!(ended.is_err(), "the panic goes on");
        assert_eq!(seen.get(), Some(false), "the panic hooks see no function of paw.api");
        assert!(!in_call() && !PASSING.get());
    }
}
