local api = require("paw.api")
local draw = require("paw.draw")
local options = require("paw.options")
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
--- Where the modifier stack plays a note at another place or velocity, a
--- tick marks the velocity that plays.
local record M
  bar: function(buf: Buf, x: integer, rows: integer, level: number, style: string)
  tick: function(buf: Buf, x: integer, rows: integer, level: number, style: string)
  chosen_range: function(chosen: {types.Note}): string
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

--- The glyph of a tick.
local function tick_glyph(): string
  return options.opt.ascii and "-" or "▔"
end

--- A tick in column `x` of `rows` rows of `buf`, on the row that holds
--- the top of a bar `level` eighths of a row high.
function M.tick(buf: Buf, x: integer, rows: integer, level: number, style: string)
  local row = math.max(0, rows - math.max(1, math.ceil(level / 8)))
  buf:text(x, row, tick_glyph(), style)
end

--- The tallest bar of a column, and its color.
local record Tallest
  level: number
  style: string
end

--- The velocities of the chosen notes as "v75-85" (one value when they
--- agree), or nil when none is chosen.
function M.chosen_range(chosen: {types.Note}): string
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

--- The velocity that the note `note` plays at in its own place, from the
--- notes that play where the stack changes them (`ctx.played`), or nil.
local function plays_at(played: {types.RollChange}, note: types.Note): integer
  for _, change in ipairs(played) do
    if change.at_ink and change.note.id == note.id then
      return change.note.velocity
    end
  end
end

--- Draw the lane. Where several notes start in one column (a chord), the
--- tallest bar shows, and the bar of the note under the cursor is drawn in
--- front of it, brighter. Where the modifier stack plays a note at another
--- place or velocity, a tick marks the velocity that plays, in the column
--- where it plays. Gives the velocities of the chosen notes, else the
--- velocity of the note under the cursor, and the one that plays.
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
  local ticks: {integer: number} = {}
  local under_played: {types.RollChange} = {}
  for i, portion in ipairs(ctx.portions) do
    local fg = i == 1 and ctx.hue.fg or draw.part_hue(api.part_get(portion.part)).fg
    local all, places = portion.clip:notes({from = ctx.from - portion.offset, to = ctx.to - portion.offset})
    local played = ctx.played and ctx.played(portion) or {}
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
          front_x, under, under_played = x, note, played
        end
      end
    end
    for _, change in ipairs(played) do
      local n = change.note
      if not ctx.pitch or n.pitch == ctx.pitch then
        local x = ctx.x(n.start + portion.offset)
        ticks[x] = math.max(ticks[x] or 0, n.velocity / 127 * rows * 8)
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
  for x, level in pairs(ticks) do
    M.tick(ctx.buf, x, rows, level, "Bright")
  end
  local plays = under and plays_at(under_played, under)
  local here = under and "v" .. under.velocity .. (plays and tick_glyph() .. plays or "")
  return M.chosen_range(ctx.chosen) or here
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
