//! `paw.api`: the kinds of each family, as `paw.kinds` puts them.

use std::rc::Rc;

use mlua::{Lua, Table, Value as LuaValue};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use super::{LuaResult, Shared, from_lua, to_lua};
use crate::model::Stack;
use crate::model::modifiers::{Builtin, Columns, ModImpl, ModKind, Modifier, Placed, QuantizeOptions, chords, quantize, recipe, run};

/// An entry of a stack in a few characters (`q16`) and in words
/// (`quantize 1/16 60%`), as `paw.api.modifier_words` gives it.
#[derive(Serialize, JsonSchema)]
struct ModifierWords {
    short: String,
    long: String,
}

/// The entries of modifier kinds of extensions that wait to run
/// (`paw.api.modifier_jobs`): all of them, and those that did not fit in
/// the time of a turn.
#[derive(Serialize, JsonSchema)]
struct ModifierJobs {
    waiting: usize,
    stale: usize,
}

/// The records that the doc lines of this area name (`types.ModifierJobs`).
pub(super) fn named_types(generator: &mut schemars::SchemaGenerator) {
    generator.subschema_for::<ModifierWords>();
    generator.subschema_for::<ModifierJobs>();
    generator.subschema_for::<Columns>();
    generator.subschema_for::<Placed>();
    generator.subschema_for::<paw_types::stream::StreamType>();
}

pub(super) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        // --- kinds ---
        /// The kind `name` of `family` is now `spec`, put by the extension
        /// `owner` (nil for the core). A nil `spec` takes the kind away.
        /// `paw.kinds` calls it each time the entry on top of a kind changes.
        /// @type function(family: string, name: string, spec: types.KindSpec, owner?: string)
        fn kinds_put(lua, sh, (family, name, spec, owner) => (String, String, LuaValue, Option<String>)) {
            let spec: Option<Value> = if spec.is_nil() { None } else { Some(from_lua(lua, spec)?) };
            let mut session = sh.session.borrow_mut();
            session.doc.kinds.put(&family, &name, spec, owner).lua()?;
            if family == "modifier" {
                let kind: ModKind = name.parse().map_err(anyhow::Error::from).lua()?;
                session.modifier_kind_changed(&kind);
            }
            Ok(())
        }
        /// The kinds of `family` (of every family when nil), each with its
        /// owner and the schema of its data.
        /// @return {types.KindInfo}
        fn kinds_list(lua, sh, family => Option<String>) {
            to_lua(lua, &sh.session.borrow().doc.kinds.list(family.as_deref()).lua()?)
        }
        // --- modifiers ---
        /// The entry `entry` of a modifier stack in words, when its kind is
        /// built in: `short` for the label of a clip (`q16`), `long` for `K`
        /// and `:clip.stack` (`quantize 1/16 60%`). Nil for a kind of an
        /// extension, or for values that the kind doesn't take.
        /// @type function(entry: types.Modifier): types.ModifierWords
        fn modifier_words(lua, sh, entry => LuaValue) {
            let entry: Modifier = from_lua(lua, entry)?;
            let session = sh.session.borrow();
            let Some(ModImpl::Builtin(which)) = session.doc.kinds.modifiers.get(&entry.kind) else {
                return Ok(LuaValue::Nil);
            };
            match Builtin::read(*which, &entry.params) {
                Ok(builtin) => to_lua(lua, &ModifierWords { short: builtin.short(), long: builtin.long() }),
                Err(_) => Ok(LuaValue::Nil),
            }
        }
        /// The entries `entries` of a stack as the text of a recipe, which
        /// `:clip.recipe` edits: one line for each entry, top to bottom, as
        /// `quantize strength=60% grid=1/16`, with `off` before the kind of
        /// an entry that is off.
        /// @type function(entries: {types.Modifier}): string
        fn modifier_recipe(lua, sh, entries => LuaValue) {
            let stack: Stack = if entries.is_nil() { Stack::default() } else { from_lua(lua, entries)? };
            Ok(recipe::print(&stack, &sh.session.borrow().doc.kinds.modifiers))
        }
        /// Read the text of a recipe: its entries, each checked as
        /// `clip_set` checks a stack, or the lines that do not read, each
        /// with why. It changes nothing.
        /// @type function(text: string): types.RecipeRead
        fn modifier_recipe_read(lua, sh, text => String) {
            let read = recipe::read(&text, &sh.session.borrow().doc.kinds.modifiers);
            to_lua(lua, &recipe::Recipe::of(read))
        }
        /// Run the built-in modifier kind `kind` with `params` over notes
        /// given as columns: `start`, `length`, `pitch` and `velocity`, one
        /// number for each note. Gives the notes after it as columns, with
        /// `from`: for each note, the place of the note that it comes from.
        /// `paw.notes.quantize`, `humanize` and `arpeggiate` call it, so that
        /// a key and a stack move the notes by one rule.
        /// @type function(kind: string, params: types.Meta, columns: types.ModifierColumns): types.ModifierColumns
        fn modifier_run(lua, sh, (kind, params, columns) => (String, LuaValue, LuaValue)) {
            let kind: ModKind = kind.parse().map_err(anyhow::Error::from).lua()?;
            let params: Value = if params.is_nil() { Value::Null } else { from_lua(lua, params)? };
            let columns: Columns = from_lua(lua, columns)?;
            let Some(ModImpl::Builtin(which)) = sh.session.borrow().doc.kinds.modifiers.get(&kind).cloned() else {
                return Err(mlua::Error::runtime(format!("`{kind}` is not a built-in kind of modifier")));
            };
            to_lua(lua, &run(which, &params, &columns).map_err(anyhow::Error::from).lua()?)
        }
        /// The entries of modifier kinds of extensions that wait to run:
        /// `waiting` in all, and `stale`, those that didn't fit in the time
        /// of the turn before and run in the next.
        /// @type function(): types.ModifierJobs
        fn modifier_jobs(lua, sh, () => ()) {
            let (waiting, stale) = sh.session.borrow().modifier_jobs_count();
            to_lua(lua, &ModifierJobs { waiting, stale })
        }
        /// Quantize notes given as columns of `start` and `length`, by the
        /// rule of the `quantize` modifier: `opts` has its values (`grid`,
        /// `strength`, `swing`, `lengths`), `offset` (beats to add to a start
        /// to find its place on the grid) and `within` (the length of the
        /// clip that the notes stay inside). `lines`, the lines of the song's
        /// grid in beats and in order, takes the place of `grid` and `swing`.
        /// An `offset` column gives each note its own offset. Gives the new
        /// starts and lengths.
        /// @type function(columns: types.PlacedColumns, opts?: types.Meta): types.PlacedColumns
        fn notes_quantize(lua, _sh, (columns, opts) => (LuaValue, LuaValue)) {
            let placed: Placed = from_lua(lua, columns)?;
            let opts: QuantizeOptions = if opts.is_nil() { QuantizeOptions::default() } else { from_lua(lua, opts)? };
            to_lua(lua, &quantize(&placed, opts).map_err(anyhow::Error::from).lua()?)
        }
        /// The chords of notes that start at `starts`, by the rule of the
        /// `arpeggiate` modifier: the notes that start within `together`
        /// beats of the first note of a chord. Each chord is a list of places
        /// in `starts`, from 1, in order of start.
        /// @type function(starts: {number}, together: number): {{integer}}
        fn notes_chords(lua, _sh, (starts, together) => (Vec<f64>, f64)) {
            let places: Vec<Vec<usize>> =
                chords(&starts, together).into_iter().map(|chord| chord.into_iter().map(|i| i + 1).collect()).collect();
            to_lua(lua, &places)
        }
        /// Check a stream type `{ base, props }` against its stream kind. The
        /// error names a property that the kind does not take.
        /// @type function(ty: types.StreamType)
        fn stream_check(lua, sh, ty => LuaValue) {
            let ty: paw_types::stream::StreamType = from_lua(lua, ty)?;
            sh.session.borrow().doc.kinds.check_stream(&ty).lua()
        }
    }
    Ok(())
}
