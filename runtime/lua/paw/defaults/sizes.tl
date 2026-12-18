--- The default commands and keys: sizes. paw/defaults.tl loads it.
--- Every size is an option, so a configuration can set it: `part_height`
--- and `header_width` ("auto" fits them to the screen), and for a panel
--- beside the arrange view `<name>_width`, for one above or below it
--- `<name>_height` (0 shares the space): `devices_width`, `mixer_height`,
--- `pianoroll_height`.
local type LayoutModule = require("paw.layout")
local type Arrange = require("paw.views.arrange")
local type Context = paw.command.Context
local util = paw.util
local command, map = paw.command, paw.keymap.set

local type Node = LayoutModule.Node

paw.option.define("devices_width", 36)
paw.option.define("mixer_height", 12)
paw.option.define("pianoroll_height", 0)

--- A view's place in the layout: its node (or the split that it shares
--- with the windows beside it), and whether it sits in a row beside others
--- (it has a width) or in the column (a height).
local function layout_node(name: string): Node, boolean
  local function find(node: Node, in_row: boolean): Node, boolean
    if node.view == name or node.holds == name then
      return node, in_row
    end
    for _, child in ipairs(node) do
      local found, row = find(child, node.dir == "h")
      if found then
        return found, row
      end
    end
  end
  return find(paw.ui.layout, false)
end

paw.on(
  paw.option.changed,
  function(e: paw.option.Changed)
    local name, what = tostring(e.name):match("^(.+)_(%a+)$")
    if what ~= "width" and what ~= "height" then
      return
    end
    local node, in_row = layout_node(name)
    if not node or in_row ~= (what == "width") then
      return
    end
    local value = tonumber(e.value) or 0
    node.size = value > 0 and math.floor(value) or nil
  end,
  {names = {"*_width", "*_height"}}
)

--- How many columns or rows a view has on screen now.
local function drawn_size(name: string, what: string): integer
  for _, rect in ipairs(paw.ui.arrange()) do
    if rect.name == name then
      return what == "width" and rect.w or rect.h
    end
  end
end

--- Change a size option by `by`, starting from what is drawn when it is 0.
local function resize(option: string, by: number, view: string, what: string, least?: number)
  local now = tonumber(paw.opt[option]) or 0
  if now <= 0 then
    now = view and drawn_size(view, what) or 0
  end
  local size = math.max(least or 1, now + by)
  paw.opt[option] = size
  paw.notify(string.format("%s %d", option, math.floor(size)))
end

--- Whether the arrange view is the only window: then the size keys size
--- its parts and headers, as there is no window to share with.
local function arrange_alone(): boolean
  local wins = paw.layout.focusable_windows()
  return paw.ui.focused == "arrange" and #wins == 1 and wins[1].view == "arrange"
end

command(
  "view.height",
  function(ctx: Context)
    local by = (tonumber(ctx.args[1]) or 1) * (ctx.count or 1)
    local name = paw.ui.focused
    local node, in_row = layout_node(name)
    if name ~= "arrange" and node and not in_row then
      return resize(name .. "_height", by, name, "height", 3)
    end
    if paw.layout.resize(nil, "height", math.floor(by), true) then
      return
    end
    paw.notify("no window above or below to share the height with · `z+` makes the rows taller", "warn")
  end,
  {desc = "A taller window, or a taller panel: `view.height 2`, `view.height -1`"}
)
command(
  "view.width",
  function(ctx: Context)
    local by = (tonumber(ctx.args[1]) or 2) * (ctx.count or 1)
    local name = paw.ui.focused
    local node, in_row = layout_node(name)
    if name ~= "arrange" and node and in_row then
      return resize(name .. "_width", by, name, "width", 12)
    end
    if not arrange_alone() and paw.layout.resize(nil, "width", math.floor(by), true) then
      return
    end
    local now = tonumber(paw.opt.header_width)
    local g = (paw.ui.views:get("arrange") as Arrange).geometry
    if not now then
      now = g and g.hw - g.layout.column.width + g.layout.column.from_header or 24
    end
    paw.opt.header_width = math.floor(util.clamp(now + by, 8, 60))
    paw.notify("header width " .. tostring(paw.opt.header_width))
  end,
  {desc = "A wider side panel, or part header in the arrange view: `view.width 4`, `view.width -2`"}
)
command("view.equal", function() paw.layout.equalize() end, {desc = "Windows of equal size", key = "<C-w>="})
command(
  "view.maximize",
  function()
    if paw.layout.maximize() then
      paw.notify(paw.ui.focused .. " fills the screen; `<C-w>_` again puts the others back")
    end
  end,
  {
    desc = "Give the focused window the whole tab, or put the others back",
    key = {"<C-w>_", "<C-w>|"},
    hint = "Give the window the whole tab, or put the others back",
  }
)
map("<C-^>", function() paw.layout.alternate() end, {desc = "Show what this window showed before, as `:b #` does"})
map("<C-w>+", "view.height 1", {desc = "Taller window"})
map("<C-w>-", "view.height -1", {desc = "Shorter window"})

--- The vertical zoom keys (paw/vzoom.tl): the keys of the graphical
--- window, the key that works in every terminal, the command and its text.
--- The terminals herdr and ghostty keep Ctrl with = - 0 for their own
--- font zoom.
local record ZoomKey
  window: {string}
  terminal: string
  command: string
  desc: string
end

local nx = {"n", "x"}
local taller = "Taller rows: parts (a selection or a count: those parts), the lane at the cursor, piano roll keys"
local shorter = "Shorter rows: parts (a selection or a count: those parts), the lane at the cursor, piano roll keys"
local fit = "Rows as tall as the options say: parts fit the window again, one row per piano roll key"
local zoom_keys: {ZoomKey} = {
  {window = {"<C-=>", "<C-+>"}, terminal = "z+", command = "vzoom 1", desc = taller},
  {window = {"<C-->"}, terminal = "z-", command = "vzoom -1", desc = shorter},
  {window = {"<C-0>"}, terminal = "z=", command = "vzoom fit", desc = fit},
}
for _, k in ipairs(zoom_keys) do
  for _, lhs in ipairs(k.window) do
    map(
      lhs,
      k.command,
      {
        mode = nx,
        desc = k.desc .. " (a key of the graphical window; `" .. k.terminal .. "` works in every terminal)",
      }
    )
  end
  map(k.terminal, k.command, {mode = nx, desc = k.desc})
end
map("<C-w><lt>", "view.width -2", {desc = "Narrower window; with the arrange view alone, part headers"})
map("<C-w>>", "view.width 2", {desc = "Wider window; with the arrange view alone, part headers"})
