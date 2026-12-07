--- @internal
-- Vertical zoom: how tall the rows of a view are, as `zi` and `zo` zoom
-- in time. `z+` makes the rows of the view under the cursor taller, `z-`
-- shorter, `z=` gives back the height the options say. `<C-=>`, `<C-->`
-- and `<C-0>` do the same in the graphical window, as herdr and ghostty
-- keep these keys for their font zoom.
--
--   paw.vzoom.step(1)                 -- taller: the focused view's rows
--   paw.vzoom.step(-1, { count = 2 }) -- in the arrange view: two parts only
--   paw.vzoom.fit()                   -- as the options say
--   paw.vzoom.key_rows()              -- the piano roll's rows per key
--
-- What changes by view: the arrange view, the rows of every part (on a
-- selection or with a count, of those parts only), or of the automation
-- lanes when the cursor is on one; the piano roll, the rows of each key
-- (1 to 3). An extension's view adds its own with `paw.vzoom.define`.
--
-- The zoom is view state: the kernel keeps the zoom of each window of
-- each seat (`paw.api.view_zoom`), and this module reads and writes it
-- through the copy of paw/view_state.tl. A split starts with the zoom of
-- the window it comes from, a change is never an undo step, and the
-- project's screen (`screen.json`) keeps it. `paw.opt.part_height` stays the height of a
-- window that was not zoomed.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local commands = require("paw.commands")
local type contracts = require("paw.contracts")
local selection = require("paw.selection")
local events = require("paw.events")
local view_state = require("paw.view_state")
local type partial = require("paw.partial")
local type KeymapModule = require("paw.keymap")

local type Window = contracts.Window
local type types = require("paw.types")
local type VZoom = types.VZoom
local type registry = require("paw.registry")

-- The parts of the modules that this one reads.
local record Layout
  current: function(): Window
  bound: function(name: string): Window
end
local record Ui
  focused: string
  drawing_win: Window
  views: registry.Registry<contracts.View>
end
local record Groups
  rows: function(): {integer}
end
local record Cursor
  row: function(): integer
  lane_id: function(): integer
end
local record Opt
  part_height: integer | string
end
local record Paw is partial.Paw
  keymap: KeymapModule
  layout: Layout
  ui: Ui
  groups: Groups
  cursor: Cursor
  opt: Opt
end
local paw = (_G as {string: Paw}).paw

--- How a step is asked for: the `count` typed before the key (in the
--- arrange view, the parts from the cursor that change) and the `view`
--- (by default the focused one).
local record StepOptions
  count: integer
  view: string
end

--- What a view does on a vertical zoom: `step(by, opts)` makes its rows
--- `by` taller (shorter when negative), `fit(opts)` gives back the height
--- the options say. Each returns what it did, for the message line.
local record Zoomer
  step: function(by: integer, opts: StepOptions): string
  fit: function(opts: StepOptions): string
end

local record M
  type Zoomer = Zoomer
  type StepOptions = StepOptions
  --- The most rows of a part, of a lane and of a key.
  max_part: integer
  max_lane: integer
  max_key: integer
end
M.max_part, M.max_lane, M.max_key = 12, 8, 3

local zoomers: {string: Zoomer} = {}

local function clamp(v: integer, lo: integer, hi: integer): integer
  return math.max(lo, math.min(hi, v))
end

--- The window of `view` whose zoom is meant: the one being drawn, else
--- the one whose state the view's table holds (paw/layout.tl): the window
--- under the pointer during a gesture, else the one that had the keys
--- last. Else the focused window.
function M.window(view: string): Window
  local w = paw.ui.drawing_win
  if w and w.view == view then
    return w
  end
  return paw.layout.bound(view) or paw.layout.current()
end

--- The rows that the field `field` of the zoom of the window of `view`
--- gives, or nil.
local function zoom_rows(view: string, field: view_state.ZoomRows): integer
  local w = M.window(view)
  return w and view_state.zoom_rows(w.id, field)
end

--- Change the zoom of the window of `view`: `change` changes a copy of it
--- and gives what it did, and the window keeps the copy.
local function change(view: string, edit: function(z: VZoom): string): string
  local w = M.window(view)
  if not w then
    error("no window to zoom in", 0)
  end
  local z = view_state.zoom(w.id) or {}
  local said = edit(z)
  view_state.set_zoom(w.id, z)
  return said
end

--- Rows per part in the arrange view's window, or nil for the option's.
function M.part_rows(): integer
  return zoom_rows("arrange", "part_rows")
end

--- The rows of a part of its own in the arrange view's window, or nil.
function M.rows_of(id: integer): integer
  local w = M.window("arrange")
  return w and view_state.zoom_part(w.id, id)
end

--- Whether some parts of the arrange view's window have rows of their own.
function M.any_own(): boolean
  local w = M.window("arrange")
  return w ~= nil and view_state.zoom_has_parts(w.id)
end

--- Rows per automation lane shown as a row in the arrange view: 2 at no zoom.
function M.lane_rows(): integer
  return zoom_rows("arrange", "lane_rows") or 2
end

--- Rows per key in the window `win` of the piano roll, else in the window
--- of the piano roll that acts: 1 at no zoom, and in a window that is not
--- in the layout (no `id`).
function M.key_rows(win?: Window): integer
  win = win or M.window("pianoroll")
  return win and win.id and view_state.zoom_rows(win.id, "key_rows") or 1
end

--- Add the vertical zoom of a view: `zoomer.step(by, opts)` and
--- `zoomer.fit(opts)`, each returning what it did. nil removes it.
---   paw.vzoom.define("notation", { step = function(by) ... return "staff size 5" end,
---     fit = function() ... return "staff size as the option says" end })
function M.define(view: string, zoomer: Zoomer)
  zoomers[view] = zoomer
end

local function run(fn: function(): string)
  local said = fn()
  api.ui_redraw()
  if said then
    paw.notify(said)
  end
end

--- Make the rows of a view `by` taller (shorter when negative): the
--- focused view's, or `opts.view`'s.
function M.step(by: integer, opts?: StepOptions)
  opts = opts or {}
  local view = opts.view or paw.ui.focused
  local z = zoomers[view]
  if not z then
    return paw.notify("the " .. tostring(view) .. " view has no vertical zoom", "warn")
  end
  run(function(): string return z.step(by, opts) end)
end

--- Give back the rows the options say: the focused view's, or `opts.view`'s.
function M.fit(opts?: StepOptions)
  opts = opts or {}
  local view = opts.view or paw.ui.focused
  local z = zoomers[view]
  if not z then
    return paw.notify("the " .. tostring(view) .. " view has no vertical zoom", "warn")
  end
  run(function(): string return z.fit(opts) end)
end

-- The arrange view -------------------------------------------------------------------------

--- The parts a step in the arrange view changes on their own: those of
--- the selection (it ends), or `count` from the cursor's; nil for all.
local function chosen_parts(opts: StepOptions): {integer}
  local rows = paw.groups.rows()
  local first, last: integer, integer
  if paw.keymap.mode == "x" then
    local r = selection.extent()
    paw.keymap.set_mode("n")
    if r then
      first, last = math.floor(r.r0), math.floor(r.r1)
    end
  elseif opts.count and opts.count > 0 then
    first = paw.cursor.row() or 1
    last = first + opts.count - 1
  end
  if not first then
    return nil
  end
  local out: {integer} = {}
  for i = math.max(1, math.min(first, last)), math.min(#rows, math.max(first, last)) do
    out[#out + 1] = rows[i]
  end
  return out
end

--- Rows per part now in the arrange view: the window's, the option's,
--- else what "auto" gave the last time it was drawn.
local function part_rows_now(): integer
  local now = M.part_rows() or math.tointeger(paw.opt.part_height)
  if not now then
    local g = (paw.ui.views:get("arrange") as contracts.ArrangeView).geometry
    now = g and g.th or 3
  end
  return now
end

local function set_own(z: VZoom, id: integer, rows: integer)
  z.parts = z.parts or {}
  for _, t in ipairs(z.parts) do
    if t.part == id then
      t.rows = rows
      return
    end
  end
  z.parts[#z.parts + 1] = {part = id, rows = rows}
end

local function drop_own(z: VZoom, ids: {integer})
  local gone: {integer: boolean} = {}
  for _, id in ipairs(ids) do
    gone[id] = true
  end
  local kept: {types.PartRows} = {}
  for _, t in ipairs(z.parts or {}) do
    if not gone[t.part] then
      kept[#kept + 1] = t
    end
  end
  z.parts = #kept > 0 and kept or nil
end

local function parts_word(n: integer): string
  return n == 1 and "1 part" or (n .. " parts")
end

M.define(
  "arrange",
  {
    step = function(by: integer, opts: StepOptions): string
      local ids = chosen_parts(opts)
      local base = part_rows_now()
      return change(
        "arrange",
        function(z: VZoom): string
          if not ids and paw.cursor.lane_id() then
            z.lane_rows = clamp((z.lane_rows or 2) + by, 2, M.max_lane)
            return "lane height " .. z.lane_rows
          end
          if ids then
            local now = base
            for _, id in ipairs(ids) do
              now = clamp((M.rows_of(id) or base) + by, 1, M.max_part)
              set_own(z, id, now)
            end
            return string.format("part height %d: %s", now, parts_word(#ids))
          end
          z.part_rows = clamp(base + by, 1, M.max_part)
          for _, t in ipairs(z.parts or {}) do
            t.rows = clamp(t.rows + by, 1, M.max_part)
          end
          return "part height " .. z.part_rows
        end
      )
    end,
    fit = function(opts: StepOptions): string
      local ids = chosen_parts(opts)
      local on_lane = paw.cursor.lane_id() ~= nil
      return change(
        "arrange",
        function(z: VZoom): string
          if ids then
            drop_own(z, ids)
            return "part height as the others: " .. parts_word(#ids)
          end
          if on_lane and z.lane_rows then
            z.lane_rows = nil
            return "lane height 2"
          end
          z.part_rows, z.parts, z.lane_rows = nil, nil, nil
          local auto = math.tointeger(paw.opt.part_height)
          return auto and ("part height " .. auto) or "part height fits the parts to the window"
        end
      )
    end,
  }
)

-- The piano roll ---------------------------------------------------------------------------

local function per_key(n: integer): string
  return string.format("piano roll: %d row%s per key", n, n == 1 and "" or "s")
end

M.define(
  "pianoroll",
  {
    step = function(by: integer, opts: StepOptions): string
      return change(
        "pianoroll",
        function(z: VZoom): string
          local n = clamp((z.key_rows or 1) + by * math.max(1, opts.count or 1), 1, M.max_key)
          z.key_rows = n > 1 and n or nil
          return per_key(n)
        end
      )
    end,
    fit = function(): string
      return change("pianoroll", function(z: VZoom): string z.key_rows = nil; return per_key(1) end)
    end,
  }
)

local record WinEvent
  win: integer
end
local win_closed: events.Event<WinEvent> = events.event("win.closed")
--- The kernel forgets the zoom of a window that closed for good.
events.on(win_closed, function(e: WinEvent) view_state.set_zoom(e.win, nil) end)

-- Commands ---------------------------------------------------------------------------------

commands.define(
  "vzoom",
  function(ctx: contracts.CommandContext): contracts.CommandResult
    local word = ctx.args[1] and tostring(ctx.args[1])
    if word == "fit" then
      M.fit({count = ctx.count})
      return
    end
    local by = math.tointeger(tonumber(word or "1"))
    if not by then
      error("vzoom takes a number of rows or `fit`: `vzoom 1`, `vzoom -1`, `vzoom fit`", 0)
    end
    M.step(by, {count = ctx.count})
  end,
  {
    label = "Vertical zoom",
    desc = "Taller or shorter rows in the focused view (parts, lanes, piano roll keys), or back to the options' height: `vzoom 1`, `vzoom -1`, `vzoom fit`",
  }
)

return M
