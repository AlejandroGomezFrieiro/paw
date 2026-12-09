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
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type partial = require("paw.partial")
local type UiModule = require("paw.ui")

local record Paw is partial.Paw
  ui: UiModule
end
local paw = (_G as {string: Paw}).paw

local record M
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

--- The surface that the maker of the view `name` gives the window
--- `window` of `width` by `height` cells (`paw._kernel.surface`), or the
--- error of the maker as a string. One value: the call of the kernel
--- keeps no value after a nil.
--- @internal
function M.make(name: string, window: integer, width: integer, height: integer): types.Surface | string
  local view = paw.ui.views:get(name) as contracts.View
  local make = maker(view)
  if not make then
    return "the view " .. name .. " has no maker of a surface"
  end
  local ok, result = pcall(make, view, {window = window, width = width, height = height})
    as (boolean, types.Surface | string)
  if not ok then
    return tostring(result)
  end
  if result == nil then
    return "the maker gave no surface"
  end
  return result
end

local record WinEvent
  win: integer
end
local win_closed: events.Event<WinEvent> = events.event("win.closed")
events.on(win_closed, function(e: WinEvent) api.surface_window_closed(e.win) end)

return M
