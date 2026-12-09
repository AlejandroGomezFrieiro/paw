--- The description of the mixer for the painter of the kernel
--- (`paw.api.mixer_paint`): a strip and its meters for the head of each
--- part, and the glyphs and the colors that the strips draw with. A user
--- who defines the view `mixer` again without the widgets `strip` and
--- `meter` gets the strips that Lua draws (paw/views/mixer_strip.tl).
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local view = require("paw.view")
local draw = require("paw.draw")
local theme = require("paw.theme")
local options = require("paw.options")
local events = require("paw.events")
local type types = require("paw.types")

--- The glyphs that the painter of the mixer reads.
local GLYPHS: {string} = {
  "h",
  "tl",
  "tr",
  "more",
  "strip_sep",
  "closed",
  "out",
  "dot",
  "send",
  "send_in",
  "bypass",
  "mark",
  "fader_rail",
  "zero",
  "fader",
  "v",
  "full",
  "peak",
  "upper",
  "pan_rail",
  "pan_mark",
  "ellipsis",
}

--- The mixer as data: a strip and its meters for each part, and the
--- glyphs and the colors of the strips.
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
    columns = {{widget = "strip"}, {widget = "meter"}},
    layers = {"strip", "strip_foot"},
    glyphs = glyphs,
    hues = theme.hues,
    ascii = options.opt.ascii == true,
  }
end

local description = describe()
view.define("mixer", description)

events.on(options.changed, function() view.define("mixer", describe()) end, {names = {"ascii"}})

return description
