--- The audio clip view as data for the painter of the kernel
--- (`paw.api.wave_paint`): the bands over the waveform and the glyphs that
--- it is drawn with.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local view = require("paw.view")
local draw = require("paw.draw")
local theme = require("paw.theme")
local options = require("paw.options")
local events = require("paw.events")
local type types = require("paw.types")

--- The options whose change the description shows.
local SHOWN: {string} = {"ascii"}

--- The audio clip view as data: the sound of one clip along time, with a
--- band of fades and a band of slices over a two-sided waveform.
local function describe(): types.ViewDescription
  local ascii = options.opt.ascii == true
  local sets = ascii and draw.glyphs.ascii or draw.glyphs.unicode
  return {
    rows = "wave",
    columns = {
      {widget = "timeline", lane = "wave", flex = 1},
    },
    layers = {"grid", "wave", "selection", "cursor", "playhead"},
    bands = {"ruler", "fades", "slices", "info"},
    status = {"mode", "position", "time", "tempo", "grid", "cpu"},
    glyphs = {
      eighths = table.concat(sets.eighths),
      fade_flat = ascii and "-" or "▔",
      slice = ascii and "v" or "▾",
      outside = ascii and "-" or "╌",
      zero = ascii and "_" or "▁",
    },
    hues = theme.hues,
    ascii = ascii,
  }
end

local description = describe()
view.define("audioclip", description)

events.on(options.changed, function() view.define("audioclip", describe()) end, {names = SHOWN})

return description
