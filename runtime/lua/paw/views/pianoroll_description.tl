local view = require("paw.view")
local draw = require("paw.draw")
local theme = require("paw.theme")
local options = require("paw.options")
local events = require("paw.events")
local type types = require("paw.types")

--- The glyphs that the painter of the kernel draws the roll with.
local GLYPHS: {string} = {
  "bar",
  "beat",
  "step",
  "gap",
  "clip_start",
  "late_start",
  "ellipsis",
  "playhead",
  "cap",
}

--- The options whose change the description shows.
local SHOWN: {string} = {"ascii"}

--- The piano roll as data: a row for each pitch, with the keys of a
--- keyboard at the left and the notes along time, the rows over and under
--- them, and the glyphs that it is drawn with.
local function describe(): types.ViewDescription
  local ascii = options.opt.ascii == true
  local sets = ascii and draw.glyphs.ascii or draw.glyphs.unicode
  local set = sets as {string: string}
  local glyphs: {string: string} = {}
  for _, name in ipairs(GLYPHS) do
    glyphs[name] = set[name]
  end
  glyphs.key_line = ascii and "_" or "▁"
  glyphs.context = ascii and "-" or "╌"
  glyphs.ghost = ascii and ":" or "░"
  glyphs.take = ascii and "-" or "┄"
  glyphs.derived = ascii and "#" or "░"
  glyphs.bend_up = ascii and "/" or "↗"
  glyphs.bend_down = ascii and "\\" or "↘"
  glyphs.dropped = ascii and "x" or "✕"
  glyphs.tick = ascii and "-" or "▔"
  glyphs.pitch_line = ascii and "~" or "╌"
  glyphs.eighths = table.concat(sets.eighths)
  return {
    rows = "pitches",
    columns = {
      {widget = "keys", width = 5},
      {widget = "timeline", lane = "notes", flex = 1},
    },
    layers = {"grid", "context", "stack", "takes", "notes", "selection", "cursor", "playhead", "marks"},
    bands = {"ruler", "comp", "velocity", "controller", "program", "takes", "phonemes", "legend"},
    status = {"mode", "position", "time", "tempo", "grid", "cpu"},
    glyphs = glyphs,
    hues = theme.hues,
    ascii = ascii,
  }
end

local description = describe()
view.define("pianoroll", description)

events.on(options.changed, function() view.define("pianoroll", describe()) end, {names = SHOWN})

return description
