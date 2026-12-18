//! A frame of the animation of a view over a window of its surface, as
//! Lua gave it (`paw._kernel.animate`): the layer that the window draws
//! over its surface, and the strikes of the calls over their budget.

use mlua::{Lua, LuaSerdeExt, Value as LuaValue};
use paw_scene::surface::{Lowered, Surface};

use crate::grid::{Rect, Style};
use crate::messages::Level;
use crate::surfaces::{Outcome, Stop, SurfaceKey, Verdict};

use super::Shared;

/// How a call of an animation went, as Lua measured it.
#[derive(serde::Deserialize)]
struct Frame {
    outcome: Outcome,
    #[serde(default)]
    error: Option<String>,
}

/// Take the frame `value` of the animation of `view` in the window `key`
/// of `area`, called at `at` ms, or the error of its call. A layer that
/// the window draws asks a frame of a move. A layer that is not a surface
/// is a failed call. A stop says why and draws the whole screen.
pub(crate) fn animated(lua: &Lua, sh: &Shared, key: SurfaceKey, view: &str, area: Rect, value: mlua::Result<LuaValue>, at: f64) {
    let not_one = || Frame { outcome: Outcome::Failed, error: Some("the frame is not one".into()) };
    let (mut frame, layer) = match value {
        Ok(LuaValue::Table(table)) => {
            let frame = lua.from_value::<Frame>(LuaValue::Table(table.clone()));
            let layer = table.get::<LuaValue>("layer").ok().filter(|layer| !layer.is_nil());
            (frame.unwrap_or_else(|_| not_one()), layer)
        }
        Ok(_) => (not_one(), None),
        Err(error) => (Frame { outcome: Outcome::Failed, error: Some(crate::kernel::told(&error)) }, None),
    };
    let mut cells = None;
    if frame.outcome == Outcome::Drew {
        let surface = layer.and_then(|layer| lua.from_value::<Surface>(layer).ok());
        match surface {
            Some(surface) => {
                let size = [f32::from(u16::try_from(area.w).unwrap_or(0)), f32::from(u16::try_from(area.h).unwrap_or(0))];
                let highlights = sh.screen.highlights.borrow();
                cells = Some(Lowered::new(&surface, size).cells([0.0, 0.0], Style::default(), &|group| highlights.get(group)));
            }
            None => frame = Frame { outcome: Outcome::Failed, error: Some("the layer is not a surface".into()) },
        }
    }
    let verdict = sh.surfaces.borrow_mut().judge(view, frame.outcome, at);
    match verdict {
        Verdict::Draw => {
            if let Some(cells) = cells {
                sh.surfaces.borrow_mut().put_layer(key, cells);
                super::ask_redraw(sh, super::Redraw::Move);
            }
        }
        Verdict::Skip => {}
        Verdict::Stop(stop) => {
            let why = match stop {
                Stop::Strikes => "three frames of thirty ran over paw.opt.animate_ms".to_owned(),
                Stop::Long => "a frame ran over four times paw.opt.animate_ms".to_owned(),
                Stop::Failed => frame.error.unwrap_or_else(|| "a frame failed".to_owned()),
            };
            sh.messages.borrow_mut().push(format!("the animation of {view} stopped: {why}"), Level::Warn, sh.clock.now());
            super::ask_redraw(sh, super::Redraw::Whole);
        }
    }
}
