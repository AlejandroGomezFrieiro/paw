--- The surfaces of views. A view that a description cannot give (the
--- staff of a score, the cards of a graph) draws a surface: nodes of a
--- scene, with a box for each thing that the cursor or the pointer can
--- reach. paw keeps the last surface of each window, scrolls it and draws
--- it, so the view runs only when its data changes.
---
--- A view gives its surface in one of two ways. A maker, the field
--- `surface` of the view, gives the surface of one window:
---
--- ```lua
--- paw.ui.view("cards", {
---   surface = function(self, ctx)
---     return { size = { ctx.width, 4 }, root = { "a" }, nodes = { ... }, boxes = { ... } }
---   end,
--- })
--- ```
---
--- paw calls the maker when the size of the window changes, and after
--- `paw.surface.changed(view)`. Or the view gives one surface for each of
--- its windows with `paw.surface.set(view, surface)`.
---
--- When a maker fails, or a surface is wrong, the window keeps the last
--- good surface, with the error over it.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local events = require("paw.events")
local limit = require("paw.limit")
local options = require("paw.options")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type partial = require("paw.partial")
local type UiModule = require("paw.ui")
local type LayoutModule = require("paw.layout")

local record Paw is partial.Paw
  ui: UiModule
  layout: LayoutModule
end
local paw = (_G as {string: Paw}).paw

local record M
  cpu_ms: function(): number
end

--- Give the view `view` the surface `surface` in each of its windows. A
--- surface that paw cannot keep is an error, and the windows keep the
--- last good surface.
function M.set(view: string, surface: types.Surface)
  local ok, err = pcall(api.surface_set, view, surface) as (boolean, string)
  if not ok then
    error((tostring(err):match("^[^\n]*"):gsub("^runtime error: ", "")), 2)
  end
end

--- Make the surface of the window `win` now, at the size of the window,
--- when paw has none of that size: an action over the boxes that Lua
--- runs before the first frame of the window then finds them. A maker
--- must not call it, and must not call `view:go`: paw refuses with an
--- error, and the window shows it.
function M.ready(win: contracts.Window)
  local place = paw.ui.arrange().nodes[win as LayoutModule.Node]
  if place and win.view then
    api.surface_make(win.id, win.view, place.w, place.h)
  end
end

--- The maker of the view `view` makes the surface of each of its windows
--- again before the next frame.
function M.changed(view: string)
  api.surface_changed(view)
end

--- Take the surfaces of the view `view` away.
function M.forget(view: string)
  api.surface_forget(view)
end

--- The maker of the view `view`, if it has one.
local function maker(view: contracts.View): function(self: contracts.View, ctx: contracts.SurfaceContext): types.Surface
  if not view then
    return nil
  end
  local surface = view.surface
  if surface is boolean then
    return nil
  end
  return surface
end

--- True when the view `name` shows a surface: it has a maker, or a
--- surface that `set` gave.
function M.shows(name: string): boolean
  return maker(paw.ui.views:get(name) as contracts.View) ~= nil or api.surface_pushed(name)
end

--- The window of the number `id`, if a tab shows it.
local function window_of(id: integer): contracts.Window
  for _, win in ipairs(paw.layout.windows()) do
    if win.id == id then
      return win
    end
  end
  return nil
end

--- The surface that the maker of the view `name` gives the window
--- `window` of `width` by `height` cells (`paw._kernel.surface`), or the
--- error of the maker as a string. One value: the call of the kernel
--- keeps no value after a nil. A view with a state for each window reads
--- the state of that window.
--- @internal
function M.make(name: string, window: integer, width: integer, height: integer): types.Surface | string
  local view = paw.ui.views:get(name) as contracts.View
  local make = maker(view)
  if not make then
    return "the view " .. name .. " has no maker of a surface"
  end
  local ctx: contracts.SurfaceContext = {window = window, width = width, height = height}
  local function call(): types.Surface
    return make(view, ctx)
  end
  local win = window_of(window)
  local ok, result = pcall(
    function(): types.Surface
      if win then
        return paw.layout.within(win as LayoutModule.Node, call)
      end
      return call()
    end
  ) as (boolean, types.Surface | string)
  if not ok then
    return tostring(result)
  end
  if result == nil then
    return "the maker gave no surface"
  end
  return result
end

local NO_LIMIT = "paw.surface.animate: no time limit holds an animation: paw.opt.lua_limit is 0"

--- What `paw.surface.animate` takes.
local record AnimateOptions
  --- The most calls a second; 0 stops the animation. paw calls the view
  --- at most `paw.opt.fps` times a second.
  fps: number
end

--- How one call of an animation went (`paw._kernel.animate`): the
--- outcome, the layer that it gave, and its error.
local record AnimateFrame
  outcome: string
  layer: types.Surface
  error: string
end

--- The processor clock in ms that a frame of an animation is measured
--- with.
M.cpu_ms = api.cpu_ms

--- Call `animate(self, ctx)` of the view `view` at most `opts.fps` times a
--- second, for each window of it on the screen. Each call gives the nodes
--- of a layer that paw draws over the surface. A call has
--- `paw.opt.animate_ms` of processor time. A call over it draws nothing,
--- and three such calls in thirty stop the animation. A call over four
--- times the budget, or an error, stops it at once. `fps` 0 stops it. With
--- `paw.opt.lua_limit` at 0 nothing can stop a call that runs away, so the
--- function refuses, and a frame at that time stops the animation.
function M.animate(view: string, opts: AnimateOptions): boolean, string
  local fps = opts and opts.fps or 0
  if fps > 0 and (options.opt.lua_limit as number) <= 0 then
    return false, NO_LIMIT
  end
  api.surface_animate(view, fps)
  return true
end

--- The keys of the nodes of a layer at the top: each node that no node
--- names as a kid.
local function tops(nodes: {types.SceneNode}): {string}
  local kids: {string: boolean} = {}
  for _, node in ipairs(nodes) do
    for _, kid in ipairs(node.kids or {}) do
      kids[kid] = true
    end
  end
  local root: {string} = {}
  for _, node in ipairs(nodes) do
    if not kids[node.k] then
      root[#root + 1] = node.k
    end
  end
  return root
end

--- One call of the animation of the view `name` for the window `window`
--- of `width` by `height` cells at `t` ms of the schedule clock
--- (`paw._kernel.animate`), measured on `M.cpu_ms`.
--- @internal
function M.frame(name: string, window: integer, width: integer, height: integer, t: number): AnimateFrame
  local view = paw.ui.views:get(name) as contracts.View
  if not (view and view.animate) then
    return {outcome = "failed", error = "the view " .. name .. " has no animate"}
  end
  if (options.opt.lua_limit as number) <= 0 then
    return {outcome = "failed", error = "no time limit holds the animation: paw.opt.lua_limit is 0"}
  end
  local budget = options.opt.animate_ms as number
  local ctx: contracts.SurfaceContext = {window = window, width = width, height = height, t = t}
  local start = M.cpu_ms()
  local function call(): {types.SceneNode}
    return limit.within(budget * 4, name .. ".animate", function(): {types.SceneNode} return view:animate(ctx) end)
  end
  local ok, nodes = pcall(call) as (boolean, {types.SceneNode} | string)
  local ms = M.cpu_ms() - start
  if not ok then
    local long = budget > 0 and ms > budget * 4
    return {outcome = long and "long" or "failed", error = tostring(nodes)}
  end
  if budget > 0 and ms > budget then
    return {outcome = ms > budget * 4 and "long" or "over"}
  end
  local list = (nodes or {}) as {types.SceneNode}
  local layer: types.Surface = {
    size = {width, height},
    root = tops(list),
    nodes = list,
    viewport = {0, 0, width, height},
    boxes = {},
  }
  return {outcome = "drew", layer = layer}
end

local record WinEvent
  win: integer
end
local win_closed: events.Event<WinEvent> = events.event("win.closed")
events.on(win_closed, function(e: WinEvent) api.surface_window_closed(e.win) end)

return M
