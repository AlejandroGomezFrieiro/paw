//! `paw.api.tempo_*`: the tempo map for Lua. The conversions are called for
//! every clip and line a view draws, so they read the project's map in
//! place: a binary search, no copying.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use mlua::{Lua, MultiValue, Table, Value as LuaValue};
use paw_types::{SigPoint, TempoMap, TempoPoint};
use serde::Deserialize;

use super::{LuaResult, Named, Shared, from_lua, guard};
use crate::model::{Clip, ClipContent, Id, Nest, Project};
use crate::model::freeze::inner_timing;
use crate::model::nest::Timing;

#[derive(Deserialize)]
struct TempoIn {
    beat: f64,
    bpm: f64,
    #[serde(default)]
    ramp: bool,
}

#[derive(Deserialize)]
struct SigIn {
    beat: f64,
    num: u32,
    den: u32,
}

/// Register the function `N` of the project's map, with its guard. Use it
/// through `reader!`, which makes `N`.
fn reader<N, A, R>(
    lua: &Lua,
    api: &Table,
    shared: &Rc<Shared>,
    f: impl Fn(&Lua, &TempoMap, A) -> mlua::Result<R> + 'static,
) -> mlua::Result<()>
where
    N: Named + 'static,
    A: mlua::FromLuaMulti + 'static,
    R: mlua::IntoLuaMulti,
{
    let sh = shared.clone();
    api.set(
        N::NAME.trim_start_matches("paw.api."),
        lua.create_function(guard::<N, A, R, _>(move |lua, args: A| {
            let session = sh.session.borrow();
            f(lua, session.doc.project.tempo_map(), args)
        }))?,
    )
}

/// `reader!(lua, api, shared, "tempo_bbt", |lua, map, beat: f64| ...)`.
macro_rules! reader {
    ($lua:expr, $api:expr, $shared:expr, $name:literal, $f:expr $(,)?) => {{
        named!(Name, $name);
        reader::<Name, _, _>($lua, $api, $shared, $f)
    }};
}

/// `nest_reader!(lua, api, shared, "nest_tempo_at", |lua, time, beat: f64| ...)`.
macro_rules! nest_reader {
    ($lua:expr, $api:expr, $shared:expr, $name:literal, $f:expr $(,)?) => {{
        named!(Name, $name);
        nest_reader::<Name, _, _>($lua, $api, $shared, $f)
    }};
}

#[expect(clippy::too_many_lines, reason = "one registration for each Lua function of the table, in a list")]
pub(crate) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    // @return number
    reader!(lua, api, shared, "tempo_seconds", |_, m, beat: f64| {
        Ok(m.seconds(beat))
    })?;
    // @return number
    reader!(lua, api, shared, "tempo_beat", |_, m, seconds: f64| {
        Ok(m.beat(seconds))
    })?;
    // @return number
    reader!(lua, api, shared, "tempo_at", |_, m, beat: f64| {
        Ok(m.tempo(beat))
    })?;
    // @return integer, integer
    reader!(lua, api, shared, "tempo_signature", |_, m, beat: f64| {
        Ok(m.signature(beat))
    })?;
    // Bars count from 0 here; `paw.tempo` and `paw.time` count from 1.
    // @return integer
    reader!(lua, api, shared, "tempo_bar_of", |_, m, beat: f64| {
        Ok(m.bar_of(beat))
    })?;
    // @return number
    reader!(lua, api, shared, "tempo_bar_start", |_, m, bar: i64| {
        Ok(m.bar_start(bar))
    })?;
    // @return number
    reader!(lua, api, shared, "tempo_bar_length", |_, m, beat: f64| {
        Ok(m.bar_length(beat))
    })?;
    // @return integer, integer
    reader!(lua, api, shared, "tempo_bar_signature", |_, m, bar: i64| {
        Ok(m.bar_signature(bar))
    })?;
    // @return boolean
    reader!(lua, api, shared, "tempo_is_bar_line", |_, m, beat: f64| {
        Ok(m.is_bar_line(beat))
    })?;
    // @return integer, integer, number
    reader!(lua, api, shared, "tempo_bbt", |_, m, beat: f64| {
        Ok(m.bbt(beat))
    })?;
    // @return number
    reader!(
        lua,
        api,
        shared,
        "tempo_from_bbt",
        |_, m, (bar, beat, fraction): (i64, u32, Option<f64>)| {
            Ok(m.from_bbt(bar, beat, fraction.unwrap_or(0.0)))
        },
    )?;
    // The bar and beat lines from one beat to another: { beat, bar, index }
    // each, `index` 0 on a bar line. At most `limit` of them (default 10000).
    // @return {types.TempoLine}
    reader!(
        lua,
        api,
        shared,
        "tempo_lines",
        |lua, m, (from, to, limit): (f64, f64, Option<usize>)| lines(lua, m, from, to, limit),
    )?;
    // Every point: `{ tempos = { { beat, bpm, ramp } }, signatures = { { beat, num, den, bar } } }`.
    // @return types.TempoPoints
    reader!(lua, api, shared, "tempo_points", |lua, m, ()| points(lua, m))?;

    // Whether the subproject at the end of `path` counts its own time. The
    // path has the blocks from the song inwards, as `scope_path` gives it.
    // True with its own tempo, false with only its own meter or inside a
    // subproject with its own tempo, nil when it follows the song's tempo
    // and meter (the song's map from the block's start is its time then).
    // The `nest_tempo_*` functions give its map.
    // @return boolean
    nest_reader!(lua, api, shared, "nest_own_tempo", |_, t, ()| Ok(t.own_tempo))?;
    // The `tempo_*` conversions in the own map of the subproject at the
    // end of `path`, in its beats: `nest_tempo_bbt(path, beat)`.
    // @return number
    nest_reader!(lua, api, shared, "nest_tempo_seconds", |_, t, beat: f64| {
        Ok(t.map.seconds(beat))
    })?;
    // @return number
    nest_reader!(lua, api, shared, "nest_tempo_at", |_, t, beat: f64| {
        Ok(t.map.tempo(beat))
    })?;
    // @return integer, integer
    nest_reader!(lua, api, shared, "nest_tempo_signature", |_, t, beat: f64| {
        Ok(t.map.signature(beat))
    })?;
    // @return integer
    nest_reader!(lua, api, shared, "nest_tempo_bar_of", |_, t, beat: f64| {
        Ok(t.map.bar_of(beat))
    })?;
    // @return number
    nest_reader!(lua, api, shared, "nest_tempo_bar_start", |_, t, bar: i64| {
        Ok(t.map.bar_start(bar))
    })?;
    // @return number
    nest_reader!(lua, api, shared, "nest_tempo_bar_length", |_, t, beat: f64| {
        Ok(t.map.bar_length(beat))
    })?;
    // @return boolean
    nest_reader!(lua, api, shared, "nest_tempo_is_bar_line", |_, t, beat: f64| {
        Ok(t.map.is_bar_line(beat))
    })?;
    // @return integer, integer, number
    nest_reader!(lua, api, shared, "nest_tempo_bbt", |_, t, beat: f64| {
        Ok(t.map.bbt(beat))
    })?;
    // @return number
    nest_reader!(
        lua,
        api,
        shared,
        "nest_tempo_from_bbt",
        |_, t, (bar, beat, fraction): (i64, u32, Option<f64>)| {
            Ok(t.map.from_bbt(bar, beat, fraction.unwrap_or(0.0)))
        },
    )?;
    // @return types.TempoPoints
    nest_reader!(lua, api, shared, "nest_tempo_points", |lua, t, ()| points(lua, &t.map))?;

    let sh = shared.clone();
    // @return nil
    api.set(
        "tempo_set",
        lua.create_function(guarded!("tempo_set", move |_, (beat, bpm, ramp): (f64, f64, Option<bool>)| {
            sh.session.borrow_mut().doc.tempo_set(beat, bpm, ramp).lua()
        }))?,
    )?;
    let sh = shared.clone();
    // @return nil
    api.set(
        "tempo_remove",
        lua.create_function(guarded!("tempo_remove", move |_, beat: f64| sh.session.borrow_mut().doc.tempo_remove(beat).lua()))?,
    )?;
    let sh = shared.clone();
    // @return nil
    api.set(
        "signature_set",
        lua.create_function(guarded!("signature_set", move |_, (beat, num, den): (f64, u32, u32)| {
            sh.session.borrow_mut().doc.signature_set(beat, num, den).lua()
        }))?,
    )?;
    let sh = shared.clone();
    // @return nil
    api.set(
        "signature_remove",
        lua.create_function(guarded!("signature_remove", move |_, beat: f64| {
            sh.session.borrow_mut().doc.signature_remove(beat).lua()
        }))?,
    )?;
    // Replace the whole map: `tempo_set_points({ { beat, bpm, ramp } }, { { beat, num, den } })`.
    // @param tempos {types.TempoPoint}
    // @param sigs {types.SigPoint}
    // @return nil
    let sh = shared.clone();
    api.set(
        "tempo_set_points",
        lua.create_function(guarded!("tempo_set_points", move |lua, (tempos, sigs): (LuaValue, LuaValue)| {
            let tempos: Vec<TempoIn> = from_lua(lua, tempos)?;
            let sigs: Vec<SigIn> = from_lua(lua, sigs)?;
            let tempos = tempos
                .into_iter()
                .map(|p| TempoPoint {
                    beat: p.beat,
                    bpm: p.bpm,
                    ramp: p.ramp,
                })
                .collect();
            let sigs = sigs
                .into_iter()
                .map(|p| SigPoint {
                    beat: p.beat,
                    num: p.num,
                    den: p.den,
                })
                .collect();
            sh.session.borrow_mut().doc.tempo_set_points(tempos, sigs).lua()
        }))?,
    )?;
    Ok(())
}

/// `tempo_lines` of a map: at most `limit` lines (default 10000).
fn lines(lua: &Lua, m: &TempoMap, from: f64, to: f64, limit: Option<usize>) -> mlua::Result<Table> {
    let list = lua.create_table()?;
    let limit = limit.unwrap_or(10_000);
    if limit == 0 {
        return Ok(list);
    }
    let mut n = 0;
    let mut result = Ok(());
    m.lines(from, to, |line| {
        n += 1;
        result = (|| {
            let t = lua.create_table_with_capacity(0, 3)?;
            t.raw_set("beat", line.beat)?;
            t.raw_set("bar", line.bar + 1)?;
            t.raw_set("index", line.index)?;
            list.raw_set(n, t)
        })();
        n < limit && result.is_ok()
    });
    result.map(|_| list)
}

/// `tempo_points` of a map.
fn points(lua: &Lua, m: &TempoMap) -> mlua::Result<Table> {
    let out = lua.create_table()?;
    let tempos = lua.create_table()?;
    for (i, p) in m.tempos().enumerate() {
        let t = lua.create_table()?;
        t.raw_set("beat", p.beat)?;
        t.raw_set("bpm", p.bpm)?;
        t.raw_set("ramp", p.ramp)?;
        tempos.raw_set(i + 1, t)?;
    }
    let sigs = lua.create_table()?;
    for (i, p) in m.signatures().enumerate() {
        let t = lua.create_table()?;
        t.raw_set("beat", p.beat)?;
        t.raw_set("num", p.num)?;
        t.raw_set("den", p.den)?;
        t.raw_set("bar", m.bar_of(p.beat) + 1)?;
        sigs.raw_set(i + 1, t)?;
    }
    out.raw_set("tempos", tempos)?;
    out.raw_set("signatures", sigs)?;
    Ok(out)
}

/// Register a function of the own time of a subproject: its first argument
/// is the path of blocks to it, the others go to `f`. Nil when a block is
/// gone or the subproject follows the song's tempo and meter.
fn nest_reader<N, A, R>(
    lua: &Lua,
    api: &Table,
    shared: &Rc<Shared>,
    f: impl Fn(&Lua, &NestTime, A) -> mlua::Result<R> + 'static,
) -> mlua::Result<()>
where
    N: Named + 'static,
    A: mlua::FromLuaMulti + 'static,
    R: mlua::IntoLuaMulti,
{
    let sh = shared.clone();
    api.set(
        N::NAME.trim_start_matches("paw.api."),
        lua.create_function(guard::<N, (Vec<Id>, A), MultiValue, _>(move |lua, (path, args): (Vec<Id>, A)| {
            let Some(time) = NestTime::of(&sh.session.borrow().doc.project, &path) else {
                return Ok(MultiValue::from_vec(vec![LuaValue::Nil]));
            };
            f(lua, &time, args)?.into_lua_multi(lua)
        }))?,
    )
}

/// The own time of the subproject at the end of a path of blocks: its map,
/// and where its beats are in the song.
pub(crate) struct NestTime {
    pub(crate) map: TempoMap,
    pub(crate) timing: Timing,
    own_tempo: bool,
}

/// What a [`NestTime`] was made from: each block of the path with its
/// subproject, and the song's map. A change of one makes a new
/// [`NestTime`].
struct NestTimeKey {
    blocks: Vec<(Arc<Clip>, Arc<Nest>)>,
    song: Arc<TempoMap>,
}

impl NestTimeKey {
    /// None for an empty path, and when a block of it is gone.
    fn of(p: &Project, path: &[Id]) -> Option<Self> {
        let block = |&id: &Id| {
            let clip = p.clip(id)?;
            let ClipContent::Nest { nest, .. } = &clip.content else { return None };
            Some((clip.clone(), p.nest(*nest)?.clone()))
        };
        let blocks: Vec<_> = path.iter().map(block).collect::<Option<_>>()?;
        (!blocks.is_empty()).then(|| Self { blocks, song: p.tempo_map().clone() })
    }

    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.song, &other.song)
            && self.blocks.len() == other.blocks.len()
            && self.blocks.iter().zip(&other.blocks).all(|(a, b)| Arc::ptr_eq(&a.0, &b.0) && Arc::ptr_eq(&a.1, &b.1))
    }
}

thread_local! {
    /// The last [`NestTime`] made, by what it was made from. The window asks
    /// for it at each line that it draws. It holds no Lua value: a Lua
    /// value here would be freed by the garbage collector of Lua, whose
    /// finalizers LuaJIT runs at any time, also when a trace exits.
    static LAST: RefCell<Option<(NestTimeKey, Rc<NestTime>)>> = const { RefCell::new(None) };
}

impl NestTime {
    /// The own time of the subproject at the end of `path`, or None when
    /// it follows the song.
    pub(crate) fn of(p: &Project, path: &[Id]) -> Option<Rc<NestTime>> {
        let key = NestTimeKey::of(p, path)?;
        if let Some(time) = LAST.with_borrow(|last| last.as_ref().filter(|(was, _)| was.same(&key)).map(|(_, t)| t.clone())) {
            return Some(time);
        }
        let timing = inner_timing(p, path).ok()??;
        let held = &key.blocks.last()?.1;
        let map = held.map_at(p.tempo_map(), &timing)?;
        let time = Rc::new(NestTime { map, timing, own_tempo: held.has_own_tempo() });
        LAST.set(Some((key, time.clone())));
        Some(time)
    }
}

/// `paw.api.tempo_from_seconds`.
pub(crate) fn from_seconds(lua: &Lua, tempos: &Table, sigs: Option<&Table>) -> mlua::Result<Table> {
    let mut points = Vec::new();
    for p in tempos.sequence_values::<Table>() {
        let p = p?;
        points.push((p.get::<Option<f64>>("seconds")?.unwrap_or(0.0), p.get::<f64>("bpm")?, p.get::<Option<bool>>("ramp")?.unwrap_or(false)));
    }
    let mut signatures = Vec::new();
    if let Some(sigs) = sigs {
        for p in sigs.sequence_values::<Table>() {
            let p = p?;
            signatures.push((p.get::<Option<f64>>("seconds")?.unwrap_or(0.0), p.get::<u32>("num")?, p.get::<u32>("den")?));
        }
    }
    let map = std::rc::Rc::new(TempoMap::from_seconds(&points, &signatures));
    let out = lua.create_table()?;
    let list = lua.create_table()?;
    for p in map.tempos() {
        let t = lua.create_table()?;
        t.set("beat", p.beat)?;
        t.set("bpm", p.bpm)?;
        t.set("ramp", p.ramp)?;
        list.push(t)?;
    }
    out.set("tempos", list)?;
    let list = lua.create_table()?;
    for p in map.signatures() {
        let t = lua.create_table()?;
        t.set("beat", p.beat)?;
        t.set("num", p.num)?;
        t.set("den", p.den)?;
        list.push(t)?;
    }
    out.set("signatures", list)?;
    let m = map.clone();
    out.set("beat", lua.create_function(move |_, seconds: f64| Ok(m.beat(seconds)))?)?;
    out.set("seconds", lua.create_function(move |_, beat: f64| Ok(map.seconds(beat)))?)?;
    Ok(out)
}
