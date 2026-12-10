--- The commands and the keys of the boxes of a surface (`paw.surface`).
--- The kernel runs a key of the scope `surface` with no call into Lua
--- (crates/paw-core/src/keymap/boxes.rs). A command runs here when Lua
--- has the key, or when it is typed on the command line, and it asks the
--- kernel all the same: one rule for each motion. Loaded by
--- paw/defaults.lua.
local api = require("paw.api")
local commands = require("paw.commands")
local layout = require("paw.layout")
local surface = require("paw.surface")
local type Context = commands.Context
local type KeymapModule = require("paw.keymap")

local keymap = paw.keymap

--- The arguments that the actions over boxes take.
local ARGS = {"kind", "link", "before", "beat", "by", "across", "page"}

--- The command line of `ctx` as the kernel reads it.
local function line_of(ctx: Context): string
  local words = {ctx.name}
  for _, name in ipairs(ARGS) do
    local value = ctx.args[name]
    if value ~= nil then
      words[#words + 1] = name .. "=" .. tostring(value)
    end
  end
  return table.concat(words, " ")
end

--- Run the action of `ctx` in the window that has the keyboard. Before
--- the first frame of the window, its surface is made first.
local function act(ctx: Context): commands.Result
  local win = layout.current()
  if not (win and win.view and surface.shows(win.view)) then
    error("the window shows no surface", 0)
  end
  local acted = api.surface_act(win.id, line_of(ctx), ctx.count)
  if not acted.ran then
    surface.ready(win)
    acted = api.surface_act(win.id, line_of(ctx), ctx.count)
  end
  if not acted.ran then
    return
  end
  if acted.says then
    paw.notify(acted.says)
  end
end

local ACTIONS: {{string, string}} = {
  {"box.next", "Next box"},
  {"box.prev", "Previous box"},
  {"box.down", "Box below"},
  {"box.up", "Box above"},
  {"box.right", "Box to the right"},
  {"box.left", "Box to the left"},
  {"box.first", "First box, or box N"},
  {"box.last", "Last box, or box N"},
  {"box.line_start", "First box of the row"},
  {"box.line_end", "Last box of the row"},
  {"box.follow", "Along a link"},
  {"box.back", "Back along a link"},
  {"box.path_start", "Back along the links to the start"},
  {"box.path_end", "Along the links to the end"},
  {"box.at", "The box at a beat on the row: box.at beat=4"},
  {"box.info", "Say what the box is"},
  {"surface.clear", "Clear the selection and the hover of the surface"},
  {"surface.scroll", "Scroll the surface: by=rows, across=columns, page=pages"},
}
for _, action in ipairs(ACTIONS) do
  commands.define(action[1], act, {desc = action[2]})
end

--- The keys of the scope `surface`: the motions first, then the rest.
local MOTIONS: {{string, string, string}} = {
  {"j", "box.down", "Box below"},
  {"k", "box.up", "Box above"},
  {"h", "box.left", "Box to the left"},
  {"l", "box.right", "Box to the right"},
  {"w", "box.next", "Next box"},
  {"b", "box.prev", "Previous box"},
  {"0", "box.line_start", "First box of the row"},
  {"$", "box.line_end", "Last box of the row"},
  {"^", "box.path_start", "Back along the links to the start"},
  {"e", "box.path_end", "Along the links to the end"},
  {"gg", "box.first", "First box, or box N"},
  {"G", "box.last", "Last box, or box N"},
}
local KEYS: {{string, string, string}} = {
  {"<Esc>", "surface.clear", "Clear the selection and the hover"},
  {"<C-e>", "surface.scroll by=1", "Scroll down a row"},
  {"<C-y>", "surface.scroll by=-1", "Scroll up a row"},
  {"<C-d>", "surface.scroll page=0.5", "Scroll down half a page"},
  {"<C-u>", "surface.scroll page=-0.5", "Scroll up half a page"},
}
for _, key in ipairs(MOTIONS) do
  keymap.set(key[1], key[2], {view = "surface", desc = key[3], motion = true, mode = {"n", "x"} as {KeymapModule.Mode}})
end
for _, key in ipairs(KEYS) do
  keymap.set(key[1], key[2], {view = "surface", desc = key[3]})
end
keymap.set("K", "box.info", {view = "surface", desc = "Say what the box is", role = "describe"})
