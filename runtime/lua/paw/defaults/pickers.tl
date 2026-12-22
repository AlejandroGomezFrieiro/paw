--- The default commands and keys: pickers. paw/defaults.tl loads it.
--- `paw.pick` chooses from a list by typing a few letters of what is
--- wanted. Every source in `paw.pick.sources` has a command,
--- `:pick <name>`, and the built-in ones a command of their own and a key
--- under `<leader>f`.
local kernel = require("paw.events.kernel")
local messages = require("paw.messages")
local type types = require("paw.types")
local type Context = paw.command.Context
local api = paw.api
local command = paw.command

command(
  "pick",
  function(ctx: Context)
    local name = ctx.args[1] and tostring(ctx.args[1]) or "pickers"
    if name == "resume" then
      paw.pick.resume()
      return
    end
    if not paw.pick.sources:get(name) then
      return paw.notify("no picker `" .. name .. "`; `:pick` lists them", "warn")
    end
    paw.pick(name, {query = ctx.args.query and tostring(ctx.args.query) or nil})
  end,
  {
    desc = "Choose from a list: `pick parts`, `pick devices query=reverb`; with no name, every picker",
    complete = {"pickers"},
  }
)
command(
  "pick.resume",
  function() paw.pick.resume() end,
  {
    desc = "Open the last picker again, with what was typed",
    key = "<leader>f.",
    hint = "The last picker again",
  }
)

--- A picker with its command `pick.<name>`, its key and its text. The
--- letter after `f` is the one the same thing has elsewhere on the leader
--- where it has one: `fc` clips (`<leader>c`), `fd` the part's devices
--- (`<leader>d`), `fr` regions (`<leader>r`), `ft` parts (`<leader>t`).
--- Adding a device is the devices' (`<leader>d`), and opening a recent
--- project the project's (`<leader>p`).
local record PickKey
  name: string
  key: string
  desc: string
end

local pick_keys: {PickKey} = {
  {name = "files", key = "<leader>ff", desc = "Open a project or import audio from here"},
  {name = "grep", key = "<leader>fg", desc = "Find any text in the project"},
  {name = "keys", key = "<leader>fk", desc = "Find a key mapping for this view"},
  {name = "clips", key = "<leader>fc", desc = "Go to a clip"},
  {name = "regions", key = "<leader>fr", desc = "Go to a region"},
  {name = "scopes", key = "<leader>fz", desc = "Enter a scope, or go up to a level"},
  {name = "marks", key = "<leader>f'", desc = "Go to a mark"},
  {name = "parts", key = "<leader>ft", desc = "Go to a part"},
  {name = "part_devices", key = "<leader>fd", desc = "Show a device of the part"},
  {name = "notes", key = "<leader>fn", desc = "Find a note by pitch, lyric or articulation"},
  {name = "help", key = "<leader>fh", desc = "Go to a help tag"},
  {name = "options", key = "<leader>fo", desc = "Set an option"},
  {name = "extensions", key = "<leader>fe", desc = "Extensions, loaded or not"},
  {name = "symbols", key = "<leader>fs", desc = "Find a function of the Lua API"},
  {name = "presets", key = "<leader>fP", desc = "Load a preset into the device"},
  {name = "quickfix", key = "<leader>fq", desc = "The entries of the quickfix list"},
  {name = "media", key = "<leader>fa", desc = "Sound files the project uses"},
  {name = "undo", key = "<leader>fu", desc = "Go to a state of the undo history"},
  {name = "registers", key = '<leader>f"', desc = "Paste a register or play a macro"},
  {name = "commands", key = "<leader>f:", desc = "Run a command"},
  {name = "messages", key = "<leader>fl", desc = "Earlier messages: the log"},
  {name = "pickers", key = "<leader>fp", desc = "Every picker"},
  {name = "devices", key = "<leader>da", desc = "Add a device or plugin to the part"},
}
for _, entry in ipairs(pick_keys) do
  command(
    "pick." .. entry.name,
    function(ctx: Context)
      local words: {string} = {}
      for i, value in ipairs(ctx.args) do
        words[i] = tostring(value)
      end
      paw.pick(entry.name, {query = ctx.args[1] and table.concat(words, " ") or nil})
    end,
    {desc = entry.desc .. ", in a picker", key = entry.key, hint = entry.desc, opens = true}
  )
end
do
  local add_by_name = paw.commands.get("device.add")
  command(
    "device.add",
    function(ctx: Context)
      if ctx.args[1] then
        add_by_name.run(ctx)
        return
      end
      paw.pick("devices")
    end,
    {
      desc = add_by_name.desc .. "; with no name, choose in a picker",
      complete = add_by_name.complete,
      needs = add_by_name.needs,
      opens = true,
    }
  )
end

local function part_name(id: integer): string
  local ok, part = pcall(api.part_get, id)
  return ok and part.name or "a part"
end

paw.on(
  kernel.device_stopped,
  function(event: kernel.DeviceTrouble)
    local part = part_name(event.part)
    if event.loading then
      return paw.notify(
        string.format(
          "%s on %s could not be loaded: %s. It is passed over and keeps its saved state; `:device.restart` tries again.",
          event.name,
          part,
          event.reason
        ),
        "error"
      )
    end
    paw.notify(
      string.format(
        "%s on %s stopped working: %s. The part plays on without it; `:device.restart` starts it again.",
        event.name,
        part,
        event.reason
      ),
      "error"
    )
  end
)
command(
  "plugins.rescan",
  function(ctx: Context)
    local name = ctx.args[1] and tostring(ctx.args[1]) or nil
    local ok, started = pcall(api.plugins_rescan, name) as (boolean, types.RescanProgress)
    if not ok then
      return paw.notify(messages.reason(tostring(started)), "warn")
    elseif not started then
      return paw.notify("plugins are not loaded in this session", "warn")
    elseif api.plugins_rescan_status() then
      paw.notify(string.format("reading %d plugin files again: paw goes on meanwhile", started.of_files))
    end
  end,
  {
    desc = "Look into plugin files again, including ones skipped because they failed: `plugins.rescan`, `plugins.rescan surge`",
  }
)
paw.on(kernel.plugins_rescan_progress, function() api.ui_redraw() end)
paw.on(
  kernel.plugins_rescanned,
  function(event: kernel.Rescanned)
    local notes = event.notes
    for _, note in ipairs(notes) do
      paw.api.log("plugin scan: " .. note)
    end
    paw.emit(paw.plugins.scanned, {notes = notes, name = event.name})
    local what = event.name and ("plugin files matching “" .. event.name .. "”") or "every plugin file"
    if #notes == 0 then
      return paw.notify("read " .. what .. " again")
    end
    paw.notify(
      string.format("read %s again: %d could not be used, first %s; `:copen` lists them", what, #notes, notes[1]),
      "warn"
    )
  end
)
paw.on(
  kernel.device_invalid,
  function(event: kernel.DeviceTrouble)
    paw.notify(
      string.format(
        "%s on %s put out invalid numbers (NaN or infinity); its output is replaced by silence",
        event.name,
        part_name(event.part)
      ),
      "error"
    )
  end
)
