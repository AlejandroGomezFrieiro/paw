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
local songmaster = require("paw.songmaster")
local timegrid = require("paw.timegrid")
local type types = require("paw.types")
local type partial = require("paw.partial")
local type CursorModule = require("paw.cursor")
local type FoldsModule = require("paw.folds")
local type GroupsModule = require("paw.groups")
local type LanesModule = require("paw.lanes")
local type LayoutModule = require("paw.layout")
local type MarksModule = require("paw.marks")
local type ObjectsModule = require("paw.objects")
local type ScopeModule = require("paw.scope")
local type StatuslineModule = require("paw.statusline")
local type UiModule = require("paw.ui")

local record Paw is partial.Paw
  cursor: CursorModule
  folds: FoldsModule
  groups: GroupsModule
  lanes: LanesModule
  layout: LayoutModule
  marks: MarksModule
  time: ObjectsModule.Time
  scope: ScopeModule
  statusline: StatuslineModule
  ui: UiModule
end
local paw = (_G as {string: Paw}).paw

local opt = options.opt

local M = {}

--- True when the kernel can take the keys of the arrange view: it alone
--- on the screen, with the keyboard, each row a part, no fold, no bound
--- of time and no part that a pinned window gives in place of the cursor.
local function plain_arrange(): boolean
  local ui = paw.ui
  if ui.focused ~= "arrange" or ui.float or ui.hovered or ui.grabber or #paw.layout.windows() ~= 1 then
    return false
  end
  if paw.lanes.any_open() or #paw.folds.list() > 0 then
    return false
  end
  if timegrid.bounds and timegrid.bounds() then
    return false
  end
  return not (paw.cursor.lens and paw.cursor.lens())
end

--- How the window counts time (`paw.time.window`), and whether it folds
--- time: then a scroll by bars runs in Lua.
local function window_time(): types.WindowTime
  local time = paw.time.window()
  time.folds = #paw.folds.time_spans() > 0
  return time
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
  local rows = paw.groups.rows()
  return {
    scopes = keymap.scopes(),
    rows = rows,
    parts = paw.scope.parts(),
    master = songmaster.id(),
    hint_delay = opt.hint_delay,
    nest = paw.marks and paw.marks.timeline(),
    wait_draws_all = status and (status.winbar(focused, true) or status.winbar(focused, false)) and true or false,
    view = focused,
    window = win.id,
    ripple = opt.ripple,
    clip_length = opt.clip_length,
    time = window_time(),
    places = paw.cursor.places and paw.cursor.places(rows) or {},
  }
end

--- The end of a turn of Lua: what the kernel can do with the next keys of
--- the seat.
function M.turn()
  api.keymap_native(keymap.kernel_may_take() and M.shape() or nil)
end

return M
