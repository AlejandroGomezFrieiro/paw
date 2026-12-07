--- What the kernel can do with the keys of the seat until the next turn of
--- Lua (crates/paw-core/src/keymap/seats.rs). At the end of each turn,
--- this module gives the kernel the shape of the focused view when the
--- kernel can take its keys: then a count, the keys of a mapping that
--- waits for more keys, a mapping to a built-in action (`j`, `k`, `gg`,
--- `G`, `w`, `b` in the arrange view) and an operator with the motion
--- after it (`dd`, `yj`) run with no call into Lua.
--- Each other key goes to Lua, which goes on from the keys that wait in
--- the kernel (`paw.keymap.dispatch`).
---
--- It also puts the places that the built-in actions jumped from on the
--- jump list, and takes what the commands of the kernel left to Lua
--- (`paw.keymap.take_done`).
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

--- The shape of the focused view for the built-in actions, or nil when
--- the kernel cannot run them there.
function M.shape(): types.Native
  if not plain_arrange() then
    return nil
  end
  local status = paw.statusline
  local focused = paw.ui.focused
  return {
    scopes = keymap.scopes(),
    rows = paw.groups.rows(),
    parts = paw.scope.parts(),
    master = songmaster.id(),
    hint_delay = opt.hint_delay,
    nest = paw.marks and paw.marks.timeline(),
    wait_draws_all = status and (status.winbar(focused, true) or status.winbar(focused, false)) and true or false,
  }
end

--- Put the places that the built-in actions jumped from on the jump list.
local function take_jumps()
  for _, from in ipairs(api.keymap_jumps_take()) do
    keymap.push_jump({part = from.part, beat = timegrid.beat(from.tick)})
  end
end

--- The end of a turn of Lua: the jumps of the kernel, and what the kernel
--- can do with the next keys of the seat.
function M.turn()
  take_jumps()
  keymap.take_done()
  api.keymap_native(keymap.kernel_may_take() and M.shape() or nil)
end

return M
