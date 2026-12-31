-- Notation for paw: a MIDI clip shown as staff notation, to read and to
-- edit, in the terminal and in a window of the graphical frontend.
-- See README.md beside this file.
local view = require("notation")
require("notation.marks")
require("notation.tab")
require("notation.tui")
require("notation.gui")
require("notation.keys")
require("notation.step")
require("notation.roll")
require("notation.write")
require("notation.sign_write")
require("notation.sign_keys")
require("notation.popover")
require("notation.files")
require("notation.search")
require("notation.part_keys")
require("notation.staves_buffer")
-- Last: it takes in every key of the view for the score's staves.
require("notation.staves")

-- Where three or more windows share the room, the staves take half of it at most.
view.share = { most = 1 / 2 }
-- Each window of the notation has its own clip or score, cursor, zoom and
-- scroll: one score twice, or the notation beside the roll of its clip.
view.window_state = {
  "clip_id",
  "gone",
  "cache",
  "parts",
  "beat",
  "step",
  "first",
  "zoom",
  "galley",
  "page",
  "space",
  "geometry",
  "caret_cell",
  "cell_hover",
  "chord",
  "last",
  "gui_scroll",
  "gui_hscroll",
  "gui_heads",
  "gui_measures",
  "gui_buttons",
}
view.window_fresh = { "cache", "geometry", "caret_cell", "cell_hover", "chord", "last" }
view.timed = true
paw.marks.kinds:put("score", { sign = "♪", desc = "a sign of the score", owner = "notation" })
paw.ui.view("notation", view)
paw.ui.dock("notation", { side = "bottom", hidden = true })
-- Staves need rows: the panel takes twice the share of the arrange view.
local function weigh(node)
  for _, child in ipairs(node) do
    if child.view == "notation" then child.weight = 2 end
    weigh(child)
  end
end
weigh(paw.ui.layout)
