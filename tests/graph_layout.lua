local T = ...
local test, eq = T.test, T.eq
local layout = require("paw.graph_layout")

--- The text of a layout: each card as its name, each wire cell and label.
local function text(nodes, wires, opts)
  local laid = layout.lay(nodes, wires, opts)
  local names = {}
  for _, node in ipairs(nodes) do
    names[node.id] = node.name
  end
  local rows = {}
  for y = 0, laid.height - 1 do
    local cells = {}
    for x = 0, laid.width do
      local cell = laid.cells[y] and laid.cells[y][x]
      cells[x] = cell and cell.glyph or " "
    end
    rows[y] = cells
  end
  for _, label in ipairs(laid.labels) do
    local x = label.x
    for ch in label.text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
      rows[label.row][x] = ch
      x = x + 1
    end
  end
  for id, at in pairs(laid.nodes) do
    local x = at.x
    for ch in names[id]:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
      rows[at.row][x] = ch
      x = x + 1
    end
  end
  local out = {}
  for y = 0, laid.height - 1 do
    out[#out + 1] = (table.concat(rows[y], "", 0, laid.width):gsub("%s+$", ""))
  end
  return table.concat(out, "\n")
end

local function node(id, name, rank, sink)
  return { id = id, name = name, width = 6, height = 1, rank = rank, sink = sink }
end

local function wire(from, to, label)
  return { from = from, to = to, kind = "audio", default = not label, label = label, id = label and from * 100 }
end

test("the layout joins wires on rails, passes columns on rows of their own, and puts sends on their wires", function()
  local cases = {
    {
      "two parts that play into one bus join on one rail before the bus",
      { node(1, "Kick", 1), node(2, "Snare", 2), node(3, "Drums", 3), node(9, "Master", 9, true) },
      { wire(1, 3), wire(2, 3), wire(3, 9) },
      {
        "Kick   ──┐",
        "         ├─▶ Drums  ────▶ Master",
        "Snare  ──┘",
      },
    },
    {
      "a long wire passes a column on its own row, and the bus takes a free row",
      { node(1, "Kick", 1), node(2, "Bass", 2), node(3, "Drums", 3), node(9, "Master", 9, true) },
      { wire(1, 3), wire(2, 9), wire(3, 9) },
      {
        "Kick   ────▶ Drums  ──┐",
        "                      ├─▶ Master",
        "Bass   ───────────────┘",
      },
    },
    {
      "two sends into one bus ride on their wires with their labels",
      { node(1, "Bass", 1), node(2, "Vocal", 2), node(3, "Reverb", 3), node(9, "Master", 9, true) },
      { wire(1, 9), wire(1, 3, "◇-9"), wire(2, 9), wire(2, 3, "◇-12"), wire(3, 9) },
      {
        "Bass   ──┬───────────────────┐",
        "         └─◇-9──┐            │",
        "Vocal  ──┬──────│────────────┼─▶ Master",
        "         └─◇-12─┴─▶ Reverb ──┘",
      },
    },
  }
  for _, case in ipairs(cases) do
    eq(text(case[2], case[3]), table.concat(case[4], "\n"), case[1])
  end
end)
