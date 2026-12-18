--- The default commands and keys: views. paw/defaults.tl loads it.
local type Arrange = require("paw.views.arrange")
local type PianoRollModule = require("paw.views.pianoroll")
local type Context = paw.command.Context
local api = paw.api
local util = paw.util
local command = paw.command
local cursor = paw.cursor

local type PianoRoll = PianoRollModule.PianoRoll

local function piano_roll(): PianoRoll
  return paw.ui.views:get("pianoroll") as PianoRoll
end

command("view.next", function() paw.ui.focus_next(1) end, {desc = "Focus the next view"})
command("view.prev", function() paw.ui.focus_next(-1) end, {desc = "Focus the previous view"})
command(
  "view.toggle",
  function(ctx: Context) paw.ui.toggle(tostring(ctx.args[1])) end,
  {desc = "Show or hide a view: `view.toggle mixer`", complete = {"views"}}
)
command(
  "roll.toggle",
  function()
    if paw.ui.visible("pianoroll") then
      return paw.ui.toggle("pianoroll")
    end
    local roll = piano_roll()
    if roll:clip() then
      return paw.ui.toggle("pianoroll")
    end
    local clip = cursor.clip()
    if not clip then
      return paw.notify("no clip under the cursor to open in the piano roll", "warn")
    end
    roll:edit(clip)
    if clip.kind == "midi" and not paw.ui.visible("pianoroll") then
      paw.ui.show("pianoroll")
    end
  end,
  {
    desc = "Show or hide the piano roll; with no clip open, it opens on the clip under the cursor",
    key = "<leader>vp",
    hint = "Show or hide the piano roll, on the clip under the cursor",
  }
)
command(
  "view.focus",
  function(ctx: Context) paw.ui.focus(tostring(ctx.args[1])) end,
  {desc = "Focus a view by name", complete = {"views"}}
)
command(
  "view.close",
  function()
    if paw.ui.float then
      return paw.ui.close()
    end
    paw.ui.hide(paw.ui.focused)
  end,
  {desc = "Close the focused panel; the keyboard goes to the window before"}
)
command(
  "view.window",
  function(ctx: Context)
    local name = ctx.args[1] and tostring(ctx.args[1]) or (paw.ui.float and paw.ui.float.name) or paw.ui.focused
    if not paw.ui.views:get(name) then
      return paw.notify("no view `" .. name .. "`", "warn")
    end
    paw.canvas.open_view(name)
  end,
  {
    desc = "Open a view in a window of its own, in the graphical frontend: `view.window undotree`; the focused one without a name",
    complete = {"views"},
  }
)
command(
  "view.dock",
  function(ctx: Context)
    local name = ctx.args[1] and tostring(ctx.args[1]) or paw.ui.focused
    if not paw.canvas.open_views[name] then
      return paw.notify("`" .. tostring(name) .. "` is not in a window of its own", "warn")
    end
    paw.canvas.dock(name)
  end,
  {
    desc = "Put a view in a window of its own back in the main window, as a pane: `view.dock notation`; the focused one without a name",
    key = "<C-w>d",
    hint = "Put a view in a window of its own back in the main window, as a pane",
    complete = {"views"},
  }
)
command(
  "view.open",
  function(ctx: Context)
    local name = tostring(ctx.args[1] or "")
    local view = paw.ui.views:get(name)
    if not view then
      return paw.notify("no view `" .. name .. "`", "warn")
    end
    if paw.canvas.open_views[name] then
      return paw.canvas.focus(name)
    end
    if paw.layout.homes[name] or paw.layout.find(paw.ui.layout, name) then
      return paw.ui.focus(name)
    end
    local made, why = paw.layout.split({view = name})
    if not made then
      paw.notify(why, "warn")
    end
  end,
  {
    desc = "Show a view docked: where it docks, else in a window split from this one: `view.open undotree`",
    complete = {"views"},
  }
)
command("view.only", function() paw.layout.only() end, {desc = "Close every window but this one, as `:only`"})
command(
  "zoom",
  function(ctx: Context)
    local name = paw.ui.focused == "pianoroll" and "note_zoom" or "zoom"
    local arrange = paw.ui.views:get("arrange") as Arrange
    local roll = piano_roll()
    local zoom = paw.option.spec("zoom")
    local by = tonumber(ctx.args.by)
    if name == "note_zoom" and (ctx.args.by or tonumber(ctx.args[1])) then
      roll:set_note_zoom(ctx.args.by and roll:note_zoom() * by or tonumber(ctx.args[1]))
    elseif ctx.args.by then
      paw.opt[name] = util.clamp(tonumber(paw.opt[name]) * by, zoom.min, zoom.max)
    elseif tonumber(ctx.args[1]) then
      paw.opt[name] = tonumber(ctx.args[1])
    elseif ctx.args[1] == "fit" and name == "zoom" and arrange.geometry then
      local length = api.project_get().length or 0
      paw.opt.zoom = util.clamp(arrange.geometry.layout.tw / (length + paw.time.bar()), zoom.min, zoom.max)
      arrange.scroll = 0
    end
  end,
  {desc = "Set columns per beat, or scale them, or show the whole song: `zoom 4`, `zoom by=2`, `zoom fit`"}
)
command(
  "scroll",
  function(ctx: Context)
    local arrange = paw.ui.views:get("arrange") as Arrange
    arrange:scroll_by((tonumber(ctx.args.by) or 1) * (ctx.count or 1))
  end,
  {desc = "Scroll the arrange view by bars and leave the cursor where it is: `scroll by=-2`"}
)
--- `z[` `z]` on the grid "auto": the density halves or doubles, from 1
--- to 16 columns. Gives the message when it cannot go further.
local function scale_density(name: string, by: number): string
  local key = name .. "_density"
  local density = (paw.opt[key] as number) / by
  if density < 1 then
    return "the grid is as fine as the zoom shows: `zi` zooms in"
  elseif density > 16 then
    return "the grid is as coarse as auto goes: `zo` zooms out"
  end
  paw.opt[key] = density
end

command(
  "grid",
  function(ctx: Context)
    local note = paw.ui.focused == "pianoroll"
    local name = note and "note_grid" or "grid"
    local text = ctx.args[1]
    if ctx.args.by and paw.opt[name] == "auto" then
      local why = scale_density(name, tonumber(ctx.args.by))
      if why then
        return paw.notify(why, "warn")
      end
    elseif ctx.args.by then
      local by = tonumber(ctx.args.by)
      local d, t = tostring(paw.opt[name]):match("^1/(%d+)(t?)$")
      local den = d and tonumber(d) / by
      if den and den >= 1 and den % 1 == 0 then
        paw.opt[name] = "1/" .. den .. t
      else
        local step = note and paw.editor.step() or paw.timegrid.step()
        paw.opt[name] = util.clamp(step * by, 1 / 32, 16)
      end
    elseif text then
      local value: string | number = tonumber(text) or tostring(text)
      local ok, why = paw.option.check(name, value)
      if not ok then
        return paw.notify(why, "error")
      end
      paw.opt[name] = value
    end
    local grid = note and paw.editor.grid() or paw.timegrid.window({bare = true})
    paw.notify("grid " .. paw.timegrid.label_of(grid, paw.cursor.tick))
  end,
  {
    desc = "Set the grid: beats, a note value, bar, auto, frame or a time, or scale it: `grid 1/8t`, `grid bar`, `grid by=2`; on auto, `by` scales the least columns of a cell",
  }
)

--- The default workspaces (paw/workspace.tl): a layout for each task, which
--- `<Space>w` and a letter go to. `init.lua` can change them or add more
--- through `paw.layouts`, and `:workspace.save` keeps your own.
paw.layouts.record = {dir = "v", "arrange", "mixer"}
paw.layouts.edit = {dir = "v", "arrange", "roll"}
paw.layouts.mix = {dir = "v", "mixer", "devices"}
