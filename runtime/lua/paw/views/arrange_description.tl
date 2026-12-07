local view = require("paw.view")
local draw = require("paw.draw")
local theme = require("paw.theme")
local options = require("paw.options")
local events = require("paw.events")
local type types = require("paw.types")

--- The glyphs that the painter of the kernel draws the rows with.
local GLYPHS: {string} = {"stripe", "stripe_sel", "meter_off", "chain", "out", "send", "ellipsis"}

--- The arrange view as data: a row for each part, with its number, its
--- color, its name, its states, its volume and its clips along time, and
--- the glyphs and the colors of its rows.
local function describe(): types.ViewDescription
  local set = (options.opt.ascii and draw.glyphs.ascii or draw.glyphs.unicode) as {string: string}
  local glyphs: {string: string} = {}
  for _, name in ipairs(GLYPHS) do
    glyphs[name] = set[name]
  end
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
  }
end

local description = describe()
view.define("arrange", description)

events.on(
  options.changed,
  function(event: options.Changed)
    if event.name == "ascii" then
      view.define("arrange", describe())
    end
  end,
  {names = {"ascii"}}
)

return description
