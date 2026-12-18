-- The status line: what `paw.statusline` builds from its sections (the
-- mode first, the project's name on the right, a segment dropped when the
-- screen is too narrow for it). See paw/statusline.tl for how to change it.
-- The kernel draws it on the terminal's screen (`view:bar`): its clock
-- moves as the song plays with no call into Lua.
local type contracts = require("paw.contracts")
local type StatuslineModule = require("paw.statusline")

local record Status is contracts.View
  grid_text: function(grid: number): string
  segments: function(width: integer): StatuslineModule.Segments
  bar: function(self: Status, width: integer): string
  live_stamp: function(self: Status, width: integer): string
end
local view: Status = {focusable = false, still = true}

--- A grid in beats as a note value: 1 is `1/4`, 0.25 is `1/16`.
function view.grid_text(grid: number): string
  return paw.statusline.grid_text(grid)
end

--- The segments for a screen `width` wide, as `{ left = {...}, right = {...} }`.
function view.segments(width: integer): StatuslineModule.Segments
  return paw.statusline.segments(width)
end

--- Describe the line to the kernel, which draws it.
function view:bar(width: integer): string
  paw.statusline.describe(width)
  return "status"
end

function view:render(buf: contracts.Buf, _ctx: contracts.RenderContext)
  paw.statusline.draw(buf)
end

--- What the line is described from between whole frames: the kernel
--- describes it again only when this changes (`paw.statusline.stamp`).
function view:live_stamp(width: integer): string
  return paw.statusline.stamp(width)
end

paw.ui.view("status", view)
return view
