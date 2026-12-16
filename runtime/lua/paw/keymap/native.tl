--- What the kernel can do with the keys of the seat until the next turn of
--- Lua (crates/paw-core/src/keymap/seats.rs). At the end of each turn,
--- this module gives the kernel the shape of the focused view when the
--- kernel can take its keys: then a count, the keys of a mapping that
--- waits for more keys, a mapping to a built-in action (`j`, `k`, `gg`,
--- `G`, `w`, `b`, `<C-o>`, `<C-i>`, `zl`, `zh`, `zi`, `zo` in the arrange
--- view, `h`, `j`, `k`, `l`, `J`, `K` in the piano roll), an operator with
--- the motion or the text object after it in the arrange view (`dd`,
--- `yj`, `dw`, `cic`; `d` and `y` on the range of visual mode), the operators
--- `d` and `y` with a motion of the piano roll (`dd`, `3dd`, `dj`, `yl`), the edits `x`, `p` and `P` of
--- both views, `+`, `-`, `[` and `]` on a note of the piano roll, and `u`
--- and `Ctrl-r`, and the actions over the boxes of a window that shows a
--- surface (`box.*`, `surface.scroll`; paw/defaults/surface.tl) run with
--- no call into Lua. In a text buffer, so do its
--- motions (`w`, `b`, `e`, `j`, `k`), the edits of normal mode (`x`, `X`,
--- `J`, `~`, `p`, `P`, `u`, `<C-r>`, `<C-a>`, `<C-x>`) and `dd`, `yy`.
--- Each other key goes to Lua, which goes on from the keys that wait in
--- the kernel (`paw.keymap.dispatch`). The kernel puts the places that
--- the built-in actions jump from on the jump list of the view.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local keymap = require("paw.keymap")
local motion = require("paw.motion")
local options = require("paw.options")
local type types = require("paw.types")
local type partial = require("paw.partial")
local type CursorModule = require("paw.cursor")
local type ScopeModule = require("paw.scope")
local type StatuslineModule = require("paw.statusline")
local type UiModule = require("paw.ui")
local layout = require("paw.layout")
local surface = require("paw.surface")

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
--- the keyboard, with no float, no hover and no grab, and no part that a
--- pinned window gives in place of the cursor. The kernel reads the rows,
--- the folds of time, the blocks and the time of the scope of its window
--- from the row map. While the window folds time, has a closed block or
--- shows a scope with an end in time, it moves the cursor and gives the
--- operators, the edits and visual mode to Lua.
local function plain_arrange(): boolean
  local ui = paw.ui
  if ui.focused ~= "arrange" or ui.float or ui.hovered or ui.grabber then
    return false
  end
  return not (paw.cursor.lens and paw.cursor.lens())
end

--- The window that has the keyboard when it shows a surface, with no
--- float, no hover and no grab: the kernel runs the actions over its
--- boxes.
local function surface_window(): integer
  local ui = paw.ui
  local name = ui.focused
  if not name or ui.float or ui.hovered or ui.grabber or not surface.shows(name) then
    return nil
  end
  local win = layout.current()
  return win and win.view == name and win.id or nil
end

--- The grid cell that holds the cursor, as the arrange view's grid gives it
--- to a range of time in visual mode (`grid.cell`): the kernel ends the
--- range at the end of the cell of its later end.
local function cursor_cell(): types.TimeCell
  local at = paw.cursor.tick
  local _, to = motion.cell(at)
  return {at = at, to = to}
end

--- The shape of the focused view for the built-in actions, or nil when
--- the kernel cannot run them there.
function M.shape(): types.Native
  local boxes = surface_window()
  if boxes then
    return {
      scopes = keymap.scopes(),
      hint_delay = opt.hint_delay,
      view = paw.ui.focused,
      window = boxes,
      surface = true,
    }
  end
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
    cell = win and cursor_cell() or nil,
    ripple = opt.ripple as types.RippleMode,
    clip_length = opt.clip_length,
  }
end

--- The end of a turn of Lua: what the kernel can do with the next keys of
--- the seat.
function M.turn()
  api.keymap_native(keymap.kernel_may_take() and M.shape() or nil)
end

return M
