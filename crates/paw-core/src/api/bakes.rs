//! `paw.api`: the queue of bakes, as `paw.bakes` shows it.

use std::rc::Rc;

use super::LuaResult;
use super::typed::Data;
use crate::bake::BakeJob;
use crate::model::Id;
use crate::session::{BakeRow, FreezeState, RenderAsk, RenderBaked};

functions! {
    /// Each bake that paw makes or keeps: what it makes, its state
    /// (`running`, `waiting`, `held`, `failed`, `ready`), why it is wanted
    /// (`playing`, `visible`, `export`, `background`), how far it is, why
    /// it failed, and the key of its job. The ones at work come first.
    fn bakes_list(_, sh) -> Vec<BakeRow> { Ok(sh.session.borrow().bakes_list()) }
    /// Let the bakes that wait for the first edit start now. Returns how
    /// many waited.
    fn bakes_run(_, sh) -> usize { Ok(sh.session.borrow_mut().bakes_run()) }
    /// Forget the bakes that failed, so that paw makes them again.
    /// Returns how many failed.
    fn bakes_retry(_, sh) -> usize { Ok(sh.session.borrow_mut().bakes_retry()) }
    /// The key of a bake's job, `{ op, version, params, inputs, output }`,
    /// as 64 hexadecimal digits: the same job always has the same key.
    fn bake_key(_, _, job: Data<BakeJob>) -> String { Ok(job.0.input_key().to_string()) }
    /// Render a part, or a block of a subproject, as a freeze plays it,
    /// in the background as a bake. The part or block plays live
    /// meanwhile. The event `bake.rendered` comes when the file is in
    /// the media folder, with the key that this returns. The same
    /// render asked again is the same bake, and a render kept in the
    /// bake cache ends at once. `kept` says so.
    fn bake_render(_, sh, ask: Data<RenderAsk>) -> RenderBaked { sh.session.borrow_mut().bake_render(&ask.0).lua() }
    /// Stop the render of the bake with key `key`: its file is not put in
    /// place. Returns false when no such render waits.
    fn bake_render_cancel(_, sh, key: String) -> bool { sh.session.borrow_mut().bake_render_cancel(&key).lua() }
    /// Wait for the render of the bake with key `key` and return its file,
    /// for a script. A key never waits on it.
    fn bake_render_wait(_, sh, key: String) -> String {
        let file = sh.session.borrow_mut().bake_render_wait(&key).lua()?;
        Ok(file.display().to_string())
    }
    /// Play the file of the bake with key `key` in place of what it
    /// rendered: a clip on the lane `Freeze` of the part, as one edit.
    /// Returns "frozen"; "changed" when what it renders changed while it
    /// baked, and nothing is swapped; "gone" when the part or block is
    /// gone.
    fn freeze_apply(_, sh, key: String) -> &'static str { Ok(sh.session.borrow_mut().freeze_apply(&key).lua()?.word()) }
    /// Take away the freeze of part `part`, or of block `block`: it plays
    /// live again, as one edit. Returns the name of what was frozen.
    fn freeze_remove(_, sh, part: Option<Id>, block: Option<Id>) -> String {
        sh.session.borrow_mut().freeze_remove(part, block).lua()
    }
    /// How part or block `id` plays when it is not live: "frozen", or
    /// "held" for a part whose sound is in a frozen part that it feeds.
    /// Nil when it plays live.
    fn freeze_played(_, sh, id: Id) -> Option<&'static str> { Ok(sh.session.borrow().freeze_played(id)) }
    /// The parts inside subprojects whose freeze rests: they play live,
    /// because the blocks play them at other places in the song than when
    /// the file was made.
    fn freeze_resting(_, sh) -> Vec<Id> { Ok(sh.session.borrow().freeze_resting()) }
    /// What the freeze of part `part`, or of block `block`, was made
    /// from (`key`), what it would be made from now (`now`), and the
    /// groups that differ (`changed`). Nil when it is not frozen.
    fn freeze_state(_, sh, part: Option<Id>, block: Option<Id>) -> Option<FreezeState> {
        sh.session.borrow().freeze_state(part, block).lua()
    }
    /// The names of the subprojects that have a frozen block that is
    /// stale: what it plays changed since it was frozen.
    fn freeze_stale(_, sh) -> Rc<Vec<String>> { Ok(sh.session.borrow().freeze_stale()) }
}
