//! `paw.api`: the chain of an owner and linked racks (`model/chain.rs`,
//! `model/racks.rs`). `paw.chain` (paw/chain.tl) is the typed module over
//! these. Each function of a chain takes its owner's handle
//! (`{ part = id }`), as `paw.chain.of` gives it.

#![expect(
    clippy::too_many_lines,
    reason = "debt: pay down"
)]

use std::rc::Rc;

use mlua::{Lua, Table, Value as LuaValue};
use serde::Deserialize;
use serde_json::json;

use crate::model::Id;
use crate::model::chain::KindSpec;
use crate::model::chain::edit::KeyFrom;
use crate::model::ids::{DefId, NodeId};
use crate::model::owner::OwnerRef;
use crate::session::{Place, WrapOpts};

use super::{LuaResult, Shared, changes, from_lua, options, to_lua};

/// The owner that a handle names.
fn owner_of(lua: &Lua, value: LuaValue) -> mlua::Result<OwnerRef> {
    from_lua(lua, value).map_err(|_| mlua::Error::runtime("the owner of a chain is { part = id }"))
}

/// A place as Lua gives it: an `index` counts from 1.
fn place(lua: &Lua, value: LuaValue) -> mlua::Result<Place> {
    let mut place: Place = from_lua(lua, value)?;
    place.index = place.index.map(|i| i.saturating_sub(1));
    Ok(place)
}

fn node(id: Id) -> NodeId {
    NodeId::new(id)
}

/// What `chain_modulator_add` takes.
#[derive(Default, Deserialize, schemars::JsonSchema)]
struct ModulatorOpts {
    name: Option<String>,
    /// The values of its kind, as `chain_set(owner, id, "values", ...)` takes them.
    #[schemars(extend("x-teal" = "Meta"))]
    values: Option<serde_json::Map<String, serde_json::Value>>,
}

/// What `chain_branch_add` takes.
#[derive(Default, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "ChainBranchOptions")]
struct BranchOpts {
    name: Option<String>,
    /// From 1; the end when not given.
    index: Option<usize>,
}

/// The records that the doc lines of this area name (`types.Chain`).
pub(super) fn named_types(generator: &mut schemars::SchemaGenerator) {
    generator.subschema_for::<OwnerRef>();
    generator.subschema_for::<crate::model::chain::Chain>();
    generator.subschema_for::<KindSpec>();
    generator.subschema_for::<WrapOpts>();
    generator.subschema_for::<Place>();
    generator.subschema_for::<BranchOpts>();
    generator.subschema_for::<ModulatorOpts>();
    generator.subschema_for::<crate::session::ChainMeters>();
    generator.subschema_for::<crate::model::racks::RackDef>();
}

pub(super) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        // --- the chain of an owner ---

        /// The chain of an owner's devices, or nil when it has none (its
        /// devices play in series, in the order of `part.devices`).
        /// @param owner types.ChainOwner
        /// @return types.Chain
        fn chain_get(lua, sh, owner => LuaValue) {
            let owner = owner_of(lua, owner)?;
            let session = sh.session.borrow();
            let t = session.doc.project.owner(owner).ok_or_else(|| mlua::Error::runtime(format!("no {owner}")))?;
            match &t.chain() {
                Some(chain) => to_lua(lua, &**chain),
                None => Ok(LuaValue::Nil),
            }
        }
        /// The names of the kinds of split: the built-in kinds first, then the
        /// kinds that extensions defined.
        /// @return {string}
        fn chain_kinds(_, sh, () => ()) { Ok(sh.session.borrow().doc.chain_kinds()) }
        /// Let a chain have a split of a new kind, of the extension `by` (the
        /// user's when nil): `spec` gives the fewest (`min`) and the most
        /// (`max`) branches, and how many a new split gets (`first`).
        /// @param spec types.SplitKindSpec
        /// @return nil
        fn chain_kind_define(lua, sh, (name, spec, by) => (String, LuaValue, Option<String>)) {
            let spec: KindSpec = from_lua(lua, spec)?;
            sh.session.borrow_mut().doc.chain_kind_define(&name, spec, by.as_deref()).lua()
        }
        /// Take away the kinds of split that the extension `by` defined, as
        /// it unloads: a split of such a kind stays, absent, with its values.
        /// Gives how many kinds went.
        /// @return integer
        fn chain_kinds_unload(_, sh, by => String) { Ok(sh.session.borrow_mut().doc.chain_kinds_unload(&by)) }
        /// Wrap nodes (devices or splits in a row of one branch) in a new split
        /// of `kind`, as one undo step. They go into its first branch. Gives
        /// the split's id.
        /// @param owner types.ChainOwner
        /// @param opts? types.ChainWrapOptions
        /// @return integer
        fn chain_wrap(lua, sh, (owner, nodes, kind, opts) => (LuaValue, Vec<Id>, String, LuaValue)) {
            let owner = owner_of(lua, owner)?;
            let opts: WrapOpts = options(lua, opts)?;
            let nodes: Vec<NodeId> = nodes.into_iter().map(node).collect();
            sh.session.borrow_mut().doc.chain_wrap(owner, &nodes, &kind, opts).map(NodeId::get).lua()
        }
        /// Put a new empty split of `kind` at a place as `chain_move` takes
        /// it (the end of the chain when nil), as one undo step. Gives the
        /// split's id.
        /// @param owner types.ChainOwner
        /// @param to? types.ChainPlace
        /// @param opts? types.ChainWrapOptions
        /// @return integer
        fn chain_split_add(lua, sh, (owner, kind, to, opts) => (LuaValue, String, LuaValue, LuaValue)) {
            let owner = owner_of(lua, owner)?;
            let to = match to {
                LuaValue::Nil => None,
                to => Some(place(lua, to)?),
            };
            let opts: WrapOpts = options(lua, opts)?;
            sh.session.borrow_mut().doc.chain_split_add(owner, &kind, to.as_ref(), opts).map(NodeId::get).lua()
        }
        /// Take a split away, as one undo step. With `keep` (a branch of it),
        /// that branch takes its place and the devices of the others leave the
        /// owner; without, its branches go in its place one after the other.
        /// Gives how many devices left the owner.
        /// @param owner types.ChainOwner
        /// @return integer
        fn chain_unwrap(lua, sh, (owner, split, keep) => (LuaValue, Id, Option<Id>)) {
            let owner = owner_of(lua, owner)?;
            sh.session.borrow_mut().doc.chain_unwrap(owner, node(split), keep.map(node)).lua()
        }
        /// Add an empty branch to a split, as one undo step: `{ name =, index = }`
        /// (from 1; the end when not given). Gives its id.
        /// @param owner types.ChainOwner
        /// @param opts? types.ChainBranchOptions
        /// @return integer
        fn chain_branch_add(lua, sh, (owner, split, opts) => (LuaValue, Id, LuaValue)) {
            let owner = owner_of(lua, owner)?;
            let opts: BranchOpts = options(lua, opts)?;
            let index = opts.index.map(|i| i.saturating_sub(1));
            sh.session.borrow_mut().doc.chain_branch_add(owner, node(split), opts.name, index).map(NodeId::get).lua()
        }
        /// Move a node in its chain, as one undo step: `{ before = id }`,
        /// `{ after = id }` or `{ branch = id, index = n }` (from 1).
        /// @param owner types.ChainOwner
        /// @param to types.ChainPlace
        /// @return nil
        fn chain_move(lua, sh, (owner, id, to) => (LuaValue, Id, LuaValue)) {
            let owner = owner_of(lua, owner)?;
            let to = place(lua, to)?;
            sh.session.borrow_mut().doc.chain_move(owner, node(id), &to).lua()
        }
        /// Remove a split or a branch with its devices, a macro with its links,
        /// or a device, as one undo step.
        /// @param owner types.ChainOwner
        /// @return nil
        fn chain_remove(lua, sh, (owner, id) => (LuaValue, Id)) {
            let owner = owner_of(lua, owner)?;
            sh.session.borrow_mut().doc.chain_remove(owner, node(id)).lua()
        }
        /// Change a split (`name`, `mix`, `gain`, `kind`, `values`), a branch
        /// (`name`, `gain`, `pan`, `mute`, `solo`, `zone`) or a macro (`name`,
        /// `value`): a table of the entries to change, or one `key` and its
        /// value. One undo step.
        /// @type function(owner: types.ChainOwner, id: integer, patch: types.ChainPatch)
        /// @type function(owner: types.ChainOwner, id: integer, key: string, value: nil)
        fn chain_set(lua, sh, (owner, id, key, value) => (LuaValue, Id, LuaValue, LuaValue)) {
            let owner = owner_of(lua, owner)?;
            let mut session = sh.session.borrow_mut();
            let changes = changes(lua, key, value)?
                .into_iter()
                .map(|(key, value)| Ok((key, from_lua::<serde_json::Value>(lua, value)?)))
                .collect::<mlua::Result<Vec<_>>>()?;
            for (key, value) in changes {
                session.doc.chain_set(owner, node(id), &key, value).lua()?;
            }
            Ok(())
        }
        /// Add a macro to a split, or (nil) to the root of the chain, as one
        /// undo step. Gives its id.
        /// @param owner types.ChainOwner
        /// @param split integer
        /// @return integer
        fn chain_macro_add(lua, sh, (owner, split, name) => (LuaValue, Option<Id>, String)) {
            let owner = owner_of(lua, owner)?;
            sh.session.borrow_mut().doc.chain_macro_add(owner, split.map(node), &name).map(NodeId::get).lua()
        }
        /// Add a modulator of `kind` to a split, or (nil) to the root of the
        /// chain, as one undo step: `lfo`, `follower`, `midi`, `random`, or
        /// the kind of an extension. `opts` gives its `name` and `values`.
        /// Gives its id.
        /// @param owner types.ChainOwner
        /// @param split integer
        /// @param opts? types.ModulatorOpts
        /// @return integer
        fn chain_modulator_add(lua, sh, (owner, split, kind, opts) => (LuaValue, Option<Id>, String, LuaValue)) {
            let owner = owner_of(lua, owner)?;
            let opts: ModulatorOpts = options(lua, opts)?;
            let values = opts.values.unwrap_or_default();
            let name = opts.name.unwrap_or_default();
            sh.session.borrow_mut().doc.chain_modulator_add(owner, split.map(node), &kind, &name, values).map(NodeId::get).lua()
        }
        /// Write the links of macros, LFOs and random sources to the parameter
        /// `param` of `device` into its automation lane from beat `from` to
        /// beat `to`, and remove them, as one undo step: each link to the
        /// parameter, or only the link of `source`. The links add to what the
        /// lane plays, and their sum stays in the range of the parameter, as
        /// while the song plays. A follower and a MIDI source move with what
        /// plays, so they are refused, and so is a lane that is off.
        /// @param owner types.ChainOwner
        /// @param source? integer
        /// @return nil
        fn chain_mod_bake(lua, sh, (owner, device, param, from, to, source) => (LuaValue, Id, String, f64, f64, Option<Id>)) {
            let owner = owner_of(lua, owner)?;
            let mut session = sh.session.borrow_mut();
            session.mod_bake(owner, device.into(), &param, (from, to), source.map(node)).lua()
        }
        /// Link a macro or a modulator to a parameter of a device in its
        /// split, with a depth from -1 to 1; no depth removes the link. One
        /// undo step.
        /// @param owner types.ChainOwner
        /// @return nil
        fn chain_link(lua, sh, (owner, source, device, param, depth) => (LuaValue, Id, Id, String, Option<f64>)) {
            let owner = owner_of(lua, owner)?;
            sh.session.borrow_mut().doc.chain_link(owner, node(source), device.into(), &param, depth).lua()
        }
        /// Let a device take its key from a node of its chain that comes before
        /// it, from `"in"` (the input of the chain), or (nil) from no node of
        /// the chain. One undo step.
        /// @param owner types.ChainOwner
        /// @param from integer | string
        /// @return nil
        fn chain_tap(lua, sh, (owner, device, from) => (LuaValue, Id, LuaValue)) {
            let owner = owner_of(lua, owner)?;
            let from = match from {
                LuaValue::Nil => None,
                LuaValue::String(s) if s.to_str()? == "in" => Some(KeyFrom::Input),
                other => Some(KeyFrom::Node(node(from_lua::<Id>(lua, other)?))),
            };
            sh.session.borrow_mut().doc.chain_tap(owner, device.into(), from).lua()
        }

        /// The nodes of its chain that a device can take its key from, in the
        /// order that the signal leaves them: with no chain, the devices
        /// before it. `"in"`, the input of the chain, is one too and is not
        /// in the list. Empty for a device that the owner does not have.
        /// @param owner types.ChainOwner
        /// @return {integer}
        fn chain_tap_sources(lua, sh, (owner, device) => (LuaValue, Id)) {
            let owner = owner_of(lua, owner)?;
            let session = sh.session.borrow();
            let t = session.doc.project.owner(owner).ok_or_else(|| mlua::Error::runtime(format!("no {owner}")))?;
            if !t.devices().iter().any(|d| d.id == device) {
                return Ok(Vec::new());
            }
            Ok(match &t.chain() {
                Some(chain) => chain.tap_sources(device.into()).into_iter().map(NodeId::get).collect::<Vec<u64>>(),
                None => t.devices().iter().map(|d| d.id).take_while(|&d| d != device).collect(),
            })
        }

        // --- linked racks ---

        /// Make a split the first instance of a new linked rack named `name`.
        /// Gives the id of the rack's definition.
        /// @param owner types.ChainOwner
        /// @return integer
        fn rack_define(lua, sh, (owner, split, name) => (LuaValue, Id, Option<String>)) {
            let owner = owner_of(lua, owner)?;
            sh.session.borrow_mut().doc.rack_define(owner, node(split), name.as_deref().unwrap_or("")).map(DefId::get).lua()
        }
        /// Put a new instance of a linked rack in a chain, at a place as
        /// `chain_move` takes it. Gives the instance's id.
        /// @param owner types.ChainOwner
        /// @param to types.ChainPlace
        /// @return integer
        fn rack_place(lua, sh, (owner, rack, to) => (LuaValue, Id, LuaValue)) {
            let owner = owner_of(lua, owner)?;
            let to = place(lua, to)?;
            sh.session.borrow_mut().doc.rack_place(owner, DefId::new(rack), &to).map(NodeId::get).lua()
        }
        /// Change the definition of a linked rack to what the instance `split` is
        /// now: each other instance follows it, and keeps its overrides.
        /// @param owner types.ChainOwner
        /// @return nil
        fn rack_apply(lua, sh, (owner, split) => (LuaValue, Id)) {
            let owner = owner_of(lua, owner)?;
            sh.session.borrow_mut().doc.rack_apply(owner, node(split)).lua()
        }
        /// Give an instance each value of its definition. Gives how many
        /// overrides went.
        /// @param owner types.ChainOwner
        /// @return integer
        fn rack_reset(lua, sh, (owner, split) => (LuaValue, Id)) {
            let owner = owner_of(lua, owner)?;
            sh.session.borrow_mut().doc.rack_reset(owner, node(split)).lua()
        }
        /// Turn an instance into a copy that follows no definition.
        /// @param owner types.ChainOwner
        /// @return nil
        fn rack_unlink(lua, sh, (owner, split) => (LuaValue, Id)) {
            let owner = owner_of(lua, owner)?;
            sh.session.borrow_mut().doc.rack_unlink(owner, node(split)).lua()
        }
        /// Change a value of a definition, by its key (`"#<id>.gain"` for a
        /// split, branch or macro, `"#<id>.<param>"` for a parameter of a
        /// device, with an id of the definition), in each instance that does
        /// not override it.
        /// @param value number | boolean | types.Meta
        /// @return nil
        fn rack_set(lua, sh, (rack, key, value) => (Id, String, LuaValue)) {
            let value: serde_json::Value = from_lua(lua, value)?;
            sh.session.borrow_mut().doc.rack_set(DefId::new(rack), &key, value).lua()
        }
        /// The definition of a linked rack as a text of the chain language,
        /// version 1: its devices as the inserts of a part, with the ids of
        /// the definition.
        /// @return string
        fn rack_text(_, sh, rack => Id) { sh.session.borrow().rack_text(DefId::new(rack)).lua() }
        /// Replace the devices of the definition of a linked rack with the devices of a text of
        /// version 1, as a rack template holds them, as one undo step. Each
        /// instance follows it and keeps the values that it overrides. A
        /// device in the place of a device of the same kind in the rack
        /// keeps that device's overrides. A text with an error changes
        /// nothing.
        /// @return nil
        fn rack_redefine(_, sh, (rack, text) => (Id, String)) {
            sh.session.borrow_mut().rack_redefine(DefId::new(rack), &text).lua()
        }
        /// The keys of the values that an instance overrides, as `rack_set`
        /// takes them (`"#<id>.gain"`, with the ids of the definition).
        /// @param owner types.ChainOwner
        /// @return {string}
        fn rack_overrides(lua, sh, (owner, split) => (LuaValue, Id)) {
            let owner = owner_of(lua, owner)?;
            let keys = sh.session.borrow().doc.project.rack_overrides(owner, node(split)).lua()?;
            Ok(keys.iter().map(ToString::to_string).collect::<Vec<_>>())
        }
        /// The meters of the chain of an owner, as the engine measured them
        /// last: `latency`, the latency of the chain in ms; `peaks`, the peak
        /// of the output of each device, split and branch by its id, linear
        /// and falling as a part's meter falls; `time`, the nanoseconds each
        /// device has run since the engine was made; `loudness`, the
        /// short-term loudness of the output of each device, split and
        /// branch in LUFS (K-weighted, over about the last 3 seconds that
        /// played; -70 is silence); `loudness_in` and
        /// `loudness_out`, the same for what goes into the chain and what
        /// comes out of it; `loudness_seconds`, the seconds of sound behind
        /// them (up to 3, and 3 once a whole window played); `measured`,
        /// whether a watcher watches the part (`meter_watch_set`): the
        /// loudness is measured only then.
        /// @param owner types.ChainOwner
        /// @return types.ChainMeters
        fn chain_meters(lua, sh, owner => LuaValue) {
            let owner = owner_of(lua, owner)?;
            let meters = sh.session.borrow().chain_meters(owner).ok_or_else(|| mlua::Error::runtime(format!("no {owner}")))?;
            to_lua(lua, &meters)
        }
        /// Say which part the watcher `who` watches the costly meters of: the
        /// loudness of its chain and of its devices. nil watches none. The
        /// engine measures a part only while a watcher watches it, so a part
        /// that nothing shows costs nothing. The same call again changes
        /// nothing. `who` is a name of the caller's, such as
        /// `devices:0:3` for a window: one part for each name. The kernel
        /// ends the watch of a part that the project no longer has.
        /// @param who string
        /// @param part? integer
        /// @return nil
        fn meter_watch_set(_, sh, (who, part) => (String, Option<Id>)) {
            sh.session.borrow_mut().meter_watch_set(&who, part).lua()
        }
        /// End the watch of each watcher whose name starts with `prefix`, such
        /// as `devices:2:` for the windows of seat 2, but the watchers named
        /// in `keep`. The kernel ends every watch when another project
        /// opens: say each one again on `project.loaded`.
        /// @param prefix string
        /// @param keep? {string}
        /// @return nil
        fn meter_watch_clear(_, sh, (prefix, keep) => (String, Option<Vec<String>>)) {
            sh.session.borrow_mut().meter_watch_clear(&prefix, &keep.unwrap_or_default());
            Ok(())
        }
        /// The part that each watcher watches, by the name of the watcher.
        /// @return {string: integer}
        fn meter_watches(_, sh, () => ()) { Ok(sh.session.borrow().meter_watches().clone()) }
        /// The definitions of the linked racks of the project.
        /// @return {types.RackDef}
        fn rack_list(lua, sh, () => ()) {
            let session = sh.session.borrow();
            let list: Vec<_> = session
                .doc
                .project
                .racks
                .iter()
                .map(|r| json!({ "id": r.id, "name": r.name, "split": r.split }))
                .collect();
            to_lua(lua, &list)
        }

        // --- the text of a chain ---

        /// The chain of an owner as a text of the chain language (version 1,
        /// the inserts of its strip), with its `rev` in the header.
        /// @param owner types.ChainOwner
        /// @return string
        fn chain_text(lua, sh, owner => LuaValue) {
            let owner = owner_of(lua, owner)?;
            sh.session.borrow().chain_text(owner).lua()
        }
        /// Check and lint a text with paw's schema: its version, its
        /// diagnostics, and its nodes for the lints of extensions (none when
        /// it has an error). A text of version 2 is a part graph: with
        /// `opts.part`, the lint checks its lanes and the ends in other parts
        /// against that part.
        /// @param text string
        /// @param opts? types.ChainLintOptions
        /// @return types.ChainLinted
        fn chain_lint(lua, sh, (text, opts) => (String, LuaValue)) {
            let opts: crate::chain_text::ChainLintOptions = options(lua, opts)?;
            let linted = sh.session.borrow().chain_lint(&text, opts).lua()?;
            to_lua(lua, &linted)
        }
        /// A text in its one layout, with the fields in the order of paw's
        /// schema and no field at its default; nil and the diagnostics when
        /// the text has an error.
        /// @param text string
        /// @return string, {types.ChainDiagnostic}
        fn chain_format(lua, sh, text => String) {
            let schema = sh.session.borrow().chain_schema();
            match chain_syntax::format_with(&text, &schema) {
                Ok(formatted) => Ok((LuaValue::String(lua.create_string(&formatted)?), LuaValue::Nil)),
                Err(found) => Ok((LuaValue::Nil, to_lua(lua, &crate::chain_text::diagnostics(&text, &found))?)),
            }
        }
        /// Apply a text to the chain of an owner as one undo step, and say
        /// what changed. A text with an error changes nothing. A text whose
        /// `rev` is not the chain now changes nothing unless `opts.force`.
        /// `opts.dry_run` says what would change and changes nothing.
        /// @param owner types.ChainOwner
        /// @param text string
        /// @param opts? types.ChainApplyOptions
        /// @return types.ChainApplied
        fn chain_apply(lua, sh, (owner, text, opts) => (LuaValue, String, LuaValue)) {
            let owner = owner_of(lua, owner)?;
            let opts: crate::chain_text::ChainApplyOptions = options(lua, opts)?;
            let applied = sh.session.borrow_mut().chain_apply(owner, &text, opts).lua()?;
            to_lua(lua, &applied)
        }

        // --- the text of a part graph ---

        /// The part graph of a part as a text of the chain language (version
        /// 2): the file of the part, then the wires that leave it and its
        /// default output.
        /// @param part integer
        /// @return string
        fn part_graph_text(_, sh, part => Id) {
            sh.session.borrow().part_graph_text(part).lua()
        }
        /// What the text of the part graph of a part can name outside the
        /// part, as the JSON of a chain context (`chain_context: 2`): the
        /// lanes of the part, and the heads and sends of the other parts.
        /// @param part integer
        /// @return string
        fn part_graph_context(_, sh, part => Id) {
            let context = sh.session.borrow().part_graph_context(part).lua()?;
            Ok(context.to_json())
        }
        /// Apply a text to the part graph of a part as one undo step, and say
        /// what changed. Each wire is kept in the part of its `to` end, and a
        /// wire equal to the default output is not kept. A text with an
        /// error changes nothing, and neither does a text whose `rev` is not
        /// the part graph now, unless `opts.force`. `opts.dry_run` says what
        /// would change and changes nothing.
        /// @param part integer
        /// @param text string
        /// @param opts? types.GraphApplyOptions
        /// @return types.GraphApplied
        fn part_graph_apply(lua, sh, (part, text, opts) => (Id, String, LuaValue)) {
            let opts: crate::chain_text::GraphApplyOptions = options(lua, opts)?;
            let applied = sh.session.borrow_mut().part_graph_apply(part, &text, opts).lua()?;
            to_lua(lua, &applied)
        }
    }
    Ok(())
}
