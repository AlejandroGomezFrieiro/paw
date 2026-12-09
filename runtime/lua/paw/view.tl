local api = require("paw.api")
local registry = require("paw.registry")
local type types = require("paw.types")

--- The descriptions of views and the marks of their layers, as data that
--- the kernel keeps and draws from. The kernel checks each value and
--- refuses a wrong one with a message, which this module gives at the line
--- of the caller. The values that an extension gives go at its unload.
local record M
end

--- The revision that a call of the kernel gave, or its error at the line
--- of the caller of this module.
local function checked(ok: boolean, result: integer | string): integer
  if not ok then
    local message = tostring(result):match("^[^\n]*"):gsub("^runtime error: ", "")
    error((message:gsub("^bad argument #%d+ to `[^`]*`: deserialize error: ", "")), 3)
  end
  return result as integer
end

--- The extension whose code calls, or nil for the core and the user.
local function owner(): string
  return registry.owner and registry.owner()
end

--- Describe the view `name`: the source of its rows, its columns, the
--- layers that draw over the rows, and the parts of its status line. A
--- new description takes the place of the old one, and keeps the columns
--- that extensions added. The description of an extension goes at its
--- unload, and the view shows the description that it took the place of. Gives the revision of the description, a number
--- that goes up with each change. A wrong description is an error that
--- says what is wrong.
---
--- ```lua
--- paw.view.define("arrange", {
---   rows = "parts",
---   columns = {
---     { field = "name", flex = 1 },
---     { widget = "timeline", lane = "clips", flex = 4 },
---   },
---   layers = { "grid", "clips", "cursor" },
---   status = { "mode", "position" },
--- })
--- ```
function M.define(name: string, description: types.ViewDescription): integer
  local revision = checked(pcall(api.view_define, name, description, owner()))
  return revision
end

--- Add columns to the view `name`. Each column goes `after` or `before`
--- the column with that name (its `name`, else its field or the name of
--- its widget), or at the end. Gives the revision of the description.
---
--- ```lua
--- paw.view.extend("arrange", { columns = { { field = "meta.lyrics", after = "name", width = 8 } } })
--- ```
function M.extend(name: string, extension: types.ViewExtension): integer
  local revision = checked(pcall(api.view_extend, name, extension, owner()))
  return revision
end

--- The description of the view `name`, with the columns of its
--- extensions, and its revision. Nil when the view has no description.
function M.get(name: string): types.ViewDescription, integer
  return api.view_get(name)
end

--- Take the view `name` away, with the columns of its extensions and the
--- marks of its layers. Gives whether the view was there.
function M.remove(name: string): boolean
  return api.view_remove(name)
end

--- Give the marks of the layer `layer` on the view `view`: each mark is
--- on a part, a clip, or a time from `from` to `to` in beats, with a text
--- and a highlight group. The new marks take the place of the old ones of
--- that layer, and nil takes the layer away. The marks draw in the layer
--- `marks` of the view: a layer with a higher `priority` draws over one
--- with a lower one. Gives the revision of the marks, or nil when nil
--- took the layer away.
---
--- In the arrange view, a mark on a clip goes on the first line of the
--- clip, a mark on a part on the first line of its head, before the name,
--- and a mark on a time down the timeline from the first part to the
--- master. `place` puts the text at the first cell (`start`), at the last
--- cell (`end`), or colors each cell (`over`). The text shows whole or
--- not at all: only when the cells of the clip, the head or the time hold
--- it, and a clip keeps 2 more cells of its own. The kernel draws the marks
--- on each frame, with no call to Lua, also when the cursor moves.
---
--- ```lua
--- paw.view.set_marks("arrange", "diagnostics", {
---   priority = 30,
---   marks = { { clip = id, text = "E", style = "DiagnosticError", place = "end" } },
--- })
--- ```
function M.set_marks(view: string, layer: string, marks?: types.MarkLayer): integer
  if marks == nil then
    if api.view_marks_remove(view, layer) then
      api.ui_redraw()
    end
    return nil
  end
  local revision = checked(pcall(api.view_marks_set, view, layer, marks, owner()))
  api.ui_redraw()
  return revision
end

--- The marks of the layer `layer` on the view `view`, and their revision.
--- Nil when the layer has no marks.
function M.marks(view: string, layer: string): types.MarkLayer, integer
  return api.view_marks(view, layer)
end

return M
