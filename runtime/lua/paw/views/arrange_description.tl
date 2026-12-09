local view = require("paw.view")
local draw = require("paw.draw")
local theme = require("paw.theme")
local options = require("paw.options")
local events = require("paw.events")
local type types = require("paw.types")

--- The glyphs that the painter of the kernel draws the rows with.
local GLYPHS: {string} = {
  "stripe",
  "stripe_sel",
  "meter_off",
  "chain",
  "out",
  "send",
  "ellipsis",
  "bar",
  "beat",
  "scope_end",
  "clip_start",
  "step",
  "tick",
  "muted",
  "link",
  "full",
  "upper",
  "lower",
  "peak",
  "notes",
  "wave",
  "silent",
  "play",
  "overview",
  "send_in",
  "nest",
  "places",
  "nest_guide",
  "nest_close",
  "tl",
  "tr",
  "bl",
  "br",
  "h",
  "v",
  "closed",
  "dot",
  "meter_full",
  "meter_half",
  "playhead",
  "cap",
}

--- The options whose change the description shows.
local SHOWN: {string} = {"ascii", "wave_scale"}

--- The arrange view as data: a row for each part, with its number, its
--- color, its name, its states, its volume and its clips along time, and
--- the glyphs and the colors of its rows.
local function describe(): types.ViewDescription
  local chosen = options.opt.ascii and draw.glyphs.ascii or draw.glyphs.unicode
  local set = chosen as {string: string}
  local glyphs: {string: string} = {}
  for _, name in ipairs(GLYPHS) do
    glyphs[name] = set[name]
  end
  glyphs.eighths = table.concat(chosen.eighths)
  return {
    rows = "parts",
    columns = {
      {field = "index", width = 3, align = "right"},
      {widget = "stripe"},
      {field = "name", flex = 1},
      {widget = "chips", items = {"automation", "mute", "solo", "armed", "input"}},
      {field = "volume", width = 5, format = "%.1f", align = "right"},
      {widget = "timeline", lane = "clips", flex = 4},
    },
    layers = {"grid", "clips", "selection", "cursor", "playhead", "marks"},
    status = {"mode", "position", "time", "tempo", "grid", "cpu"},
    glyphs = glyphs,
    hues = theme.hues,
    ascii = options.opt.ascii == true,
    wave_scale = options.opt.wave_scale as types.WaveScale,
  }
end

local description = describe()
view.define("arrange", description)

events.on(options.changed, function() view.define("arrange", describe()) end, {names = SHOWN})

return description
