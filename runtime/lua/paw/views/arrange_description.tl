local view = require("paw.view")
local type types = require("paw.types")

--- The arrange view as data: a row for each part, with its number, its
--- color, its name, its states, its volume and its clips along time.
local description: types.ViewDescription = {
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
}

view.define("arrange", description)

return description
