--- What the kernel can do with the keys of the seat until the next turn of
--- Lua (crates/paw-core/src/keymap/seats.rs). At the end of each turn,
--- this module gives the kernel the shape of the focused view when the
--- kernel can take its keys: then a count, the keys of a mapping that
--- waits for more keys, a mapping to a built-in action (`j`, `k`, `gg`,
--- `G`, `w`, `b`, `<C-o>`, `<C-i>`, `zl`, `zh`, `zi`, `zo` in the arrange
--- view), an operator with the motion or the text object after it (`dd`,
--- `yj`, `dw`, `cic`) and the edits `x`, `p` and `P` run with no call into
--- Lua.
--- Each other key goes to Lua, which goes on from the keys that wait in
--- the kernel (`paw.keymap.dispatch`). The kernel puts the places that
--- the built-in actions jump from on the jump list of the view.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local keymap = require("paw.keymap")
local options = require("paw.options")
local timegrid = require("paw.timegrid")
local type types = require("paw.types")
local type partial = require("paw.partial")
local type CursorModule = require("paw.cursor")
local type ScopeModule = require("paw.scope")
local type StatuslineModule = require("paw.statusline")
local type UiModule = require("paw.ui")

local record Paw is partial.Paw
  cursor: CursorModule
  scope: ScopeModule
  statusline: StatuslineModule
  ui: UiModule
end
local paw = (_G as {string: Paw}).paw

local opt = options.opt

local M = {}

--- True when the kernel can take the keys of the arrange view: it has
--- the keyboard, with no float, no hover and no grab, no bound of time and
--- no part that a pinned window gives in place of the cursor. The kernel
--- reads the rows, the folds of time and the blocks of its window from the
--- row map. While the window folds time or has a closed block, it moves
--- the cursor and gives the operators, the edits and visual mode to Lua.
local function plain_arrange(): boolean
  local ui = paw.ui
  if ui.focused ~= "arrange" or ui.float or ui.hovered or ui.grabber then
    return false
  end
  if timegrid.bounds and timegrid.bounds() then
    return false
  end
  return not (paw.cursor.lens and paw.cursor.lens())
end

--- The shape of the focused view for the built-in actions, or nil when
--- the kernel cannot run them there.
function M.shape(): types.Native
  local win = plain_arrange() and paw.scope.window()
  if not win then
    return nil
  end
  local status = paw.statusline
  local focused = paw.ui.focused
  return {
    scopes = keymap.scopes(),
    hint_delay = opt.hint_delay,
    wait_draws_all = status and (status.winbar(focused, true) or status.winbar(focused, false)) and true or false,
    view = focused,
    window = win.id,
    ripple = opt.ripple,
    clip_length = opt.clip_length,
  }
end

--- The end of a turn of Lua: what the kernel can do with the next keys of
--- the seat.
function M.turn()
  api.keymap_native(keymap.kernel_may_take() and M.shape() or nil)
end

return M
