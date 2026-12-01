local api = require("paw.api")
local draw = require("paw.draw")
local lanes = require("paw.editor.lanes")
local type contracts = require("paw.contracts")
local type types = require("paw.types")

local type Buf = contracts.Buf
local type Lane = contracts.EditorLane
local type Context = lanes.Context

--- The velocity lane of the editors of notes (`paw.editor.lanes`): one bar
--- for each note at the column of its start, as tall as the note plays
--- hard. Each editor that shows notes on a time axis gets it: the piano
--- roll and the drum grid. The keys of the lane are the editor's own.
local record M
  bar: function(buf: Buf, x: integer, rows: integer, level: number, style: string)
end

--- A bar from the bottom of `rows` rows of `buf` in column `x`, `level`
--- eighths of a row high.
function M.bar(buf: Buf, x: integer, rows: integer, level: number, style: string)
  local eighths = draw.g.eighths
  for row = 0, rows - 1 do
    local amount = level - (rows - 1 - row) * 8
    if amount >= 1 then
      buf:text(x, row, eighths[math.min(8, math.floor(amount))], style)
    end
  end
end

--- The tallest bar of a column, and its color.
local record Tallest
  level: number
  style: string
end

--- The velocities of the chosen notes as "v75-85" (one value when they
--- agree), or nil when none is chosen.
local function chosen_range(chosen: {types.Note}): string
  local low, high: integer, integer = nil, nil
  for _, note in ipairs(chosen or {}) do
    low = math.min(low or note.velocity, note.velocity)
    high = math.max(high or note.velocity, note.velocity)
  end
  if not low then
    return nil
  end
  return low == high and "v" .. low or string.format("v%d-%d", low, high)
end

--- Draw the lane. Where several notes start in one column (a chord), the
--- tallest bar shows, and the bar of the note under the cursor is drawn in
--- front of it, brighter. Gives the velocities of the chosen notes, else
--- the velocity of the note under the cursor.
local function paint(ctx: Context): string
  local rows = ctx.rows
  local tallest: {integer: Tallest} = {}
  local front_x: integer
  local under: types.Note
  local members: {integer: boolean} = {}
  for _, note in ipairs(ctx.chosen or {}) do
    members[note.id] = true
  end
  local front: {integer: number} = {}
  for i, portion in ipairs(ctx.portions) do
    local fg = i == 1 and ctx.hue.fg or draw.part_hue(api.part_get(portion.part)).fg
    local all, places = portion.clip:notes({from = ctx.from - portion.offset, to = ctx.to - portion.offset})
    for k, note in ipairs(all) do
      if not ctx.pitch or note.pitch == ctx.pitch then
        local x = ctx.x(note.start + portion.offset)
        local level = note.velocity / 127 * rows * 8
        if not tallest[x] or tallest[x].level < level then
          tallest[x] = {level = level, style = fg}
        end
        if i == 1 and members[note.id] then
          front[x] = math.max(front[x] or 0, level)
        end
        if ctx.under_portion and ctx.under_portion.id == portion.id and places[k] == ctx.under_place then
          front_x, under = x, note
        end
      end
    end
  end
  for x, t in pairs(tallest) do
    M.bar(ctx.buf, x, rows, t.level, t.style)
  end
  for x, level in pairs(front) do
    M.bar(ctx.buf, x, rows, level, "Visual")
  end
  if under then
    M.bar(ctx.buf, front_x, rows, under.velocity / 127 * rows * 8, "Bright")
  end
  return chosen_range(ctx.chosen) or (under and "v" .. under.velocity or nil)
end

lanes.define(
  {
    name = "velocity",
    label = function(): string return "Velocity" end,
    short = function(): string return "vel" end,
    used = function(): {Lane} return {{kind = "velocity"}} end,
    draw = paint,
    scope = "pianoroll.lane.velocity",
  }
)

return M
