--- What the kernel can do with the keys of the seat until the next turn of
--- Lua (crates/paw-core/src/keymap/seats.rs). At the end of each turn,
--- this module gives the kernel the shape of the focused view when the
--- kernel can take its keys: then a count, the keys of a mapping that
--- waits for more keys, a mapping to a built-in action (`j`, `k`, `gg`,
--- `G`, `w`, `b`, `<C-o>`, `<C-i>`, `zl`, `zh`, `zi`, `zo` in the arrange
--- view, `h`, `j`, `k`, `l`, `J`, `K` in the piano roll), an operator with
--- the motion or the text object after it in the arrange view (`dd`,
--- `yj`, `dw`, `cic`), the operators `d` and `y` with a motion of the
--- piano roll (`dd`, `3dd`, `dj`, `yl`), the edits `x`, `p` and `P` of
--- both views, `+`, `-`, `[` and `]` on a note of the piano roll, and `u`
--- and `Ctrl-r` run with no call into Lua. In a text buffer, so do its
--- motions (`w`, `b`, `e`, `j`, `k`), the edits of normal mode (`x`, `X`,
--- `J`, `~`, `p`, `P`, `u`, `<C-r>`, `<C-a>`, `<C-x>`) and `dd`, `yy`.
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

local record M
  --- The roll of the focused window when the kernel can take its keys:
  --- the lines of its grid near the cursor and the velocity of a pitch
  --- that sounds (paw/views/pianoroll.tl sets it). Nil when it cannot.
  roll: function(): types.RollNative
  --- The window of that roll.
  roll_window: function(): integer
  --- The window of the mixer with the keyboard when the kernel can take
  --- its motions (paw/mixer_rows.tl sets it). Nil when it cannot.
  mixer: function(): integer
  --- Tell the kernel the scopes of the keys of the heads of the arrange
  --- view in the window `window`, when they changed (paw/heads.tl sets
  --- it): the kernel puts the scope of the cursor's row first.
  head_scopes: function(window: integer)
  --- The text buffer of the focused window and the window, when the
  --- kernel can take its keys (paw/textbuf.tl sets it). Nil when it cannot.
  text: function(): integer, integer
end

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
  local roll: types.RollNative
  if not win and M.roll then
    roll = M.roll()
  end
  local text, text_window: integer, integer
  if not (win or roll) and M.text then
    text, text_window = M.text()
  end
  local mixer: types.MixerNative
  local rows = not (win or roll or text) and M.mixer and M.mixer() and paw.scope.window()
  if rows then
    mixer = {window = M.mixer()}
  end
  if not (win or roll or text or mixer) then
    return nil
  end
  if win and M.head_scopes then
    M.head_scopes(win.id)
  end
  local status = paw.statusline
  local focused = paw.ui.focused
  return {
    roll = roll,
    text = text and {buffer = text} or nil,
    scopes = win and keymap.view_scopes() or keymap.scopes(),
    hint_delay = opt.hint_delay,
    wait_draws_all = status and (status.winbar(focused, true) or status.winbar(focused, false)) and true or false,
    view = focused,
    window = win and win.id or text_window or rows and rows.id or M.roll_window(),
    mixer = mixer,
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
