local api = require("paw.api")
local command = require("paw.command")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local util = require("paw.util")
local messages = require("paw.messages")
local type types = require("paw.types")

local type Context = command.Context
local type Result = command.Result

--- A portable copy of the project (`:pack`): one new folder that holds
--- the project with its edits that are not saved, and every part, chain,
--- MIDI clip, subproject and sound file that it reads from outside its
--- folder. The work is in the kernel (crates/paw-core/src/session/pack.rs):
--- a job writes a staged folder, opens it again with nothing outside it
--- in reach, and only then gives it the name of the destination. The
--- open project, its undo history and its folder do not change.
local record M
  start: function(dest: string): boolean
end

--- A size in bytes, in the largest unit that keeps a number of 1 or more.
local function size(bytes: number): string
  if bytes < 1e6 then
    return string.format("%.1f kB", bytes / 1e3)
  elseif bytes < 1e9 then
    return string.format("%.1f MB", bytes / 1e6)
  end
  return string.format("%.1f GB", bytes / 1e9)
end

local function plural(n: integer, word: string): string
  return string.format("%d %s%s", n, word, n == 1 and "" or "s")
end

local function name_of(path: string): string
  return tostring(path):match("([^/]+)/*$") or tostring(path)
end

--- The folder of `path`, as the message line shows it.
local function folder_of(path: string): string
  return util.tilde(tostring(path):match("^(.*)/[^/]+/*$") or "/")
end

--- The lines of a plan: what the copy takes in, what it cannot, and
--- what it needs.
function M.lines(plan: types.PackPlan): {string}
  local out: {string} = {}
  local function links(word: string, list: {types.PackLink})
    for _, link in ipairs(list) do
      out[#out + 1] = string.format("%s %s from %s", word, link.name, util.tilde(link.path))
    end
  end
  out[#out + 1] = string.format("%s, %s", plural(plan.files, "sound file"), size(plan.bytes))
    .. (plan.free and string.format(" (%s free there)", size(plan.free)) or "")
  links("part", plan.parts)
  links("chain of", plan.chains)
  links("MIDI clip", plan.clips)
  links("subproject", plan.nests)
  for _, path in ipairs(plan.outside) do
    out[#out + 1] = string.format("sound file %s from %s", name_of(path), folder_of(path))
  end
  for _, path in ipairs(plan.missing) do
    out[#out + 1] = string.format("missing %s in %s: the copy is not complete", name_of(path), folder_of(path))
  end
  for _, name in ipairs(plan.left_out) do
    out[#out + 1] = string.format("left out %s: its files cannot be read", name)
  end
  for _, need in ipairs(plan.needs) do
    out[#out + 1] = string.format("needs %s on %s: install it on the other machine", need.name, need.part)
  end
  return out
end

--- How many things the project reads from outside its folder.
local function outside_count(plan: types.PackPlan): integer
  return #plan.parts + #plan.chains + #plan.clips + #plan.nests + #plan.outside
end

--- One line of the picker of `M.ask`: a line of the plan, or a choice.
local record Line
  text: string
  write: boolean
end

--- Show what a pack into `dest` copies and what it cannot, in a picker:
--- `<CR>` on its first line writes the copy, `<Esc>` writes nothing.
function M.ask(dest: string)
  local full = util.expand_path(dest)
  local plan = api.project_pack_plan(full)
  local items: {Line} = {{text = "Write the copy into " .. util.tilde(full), write = true}}
  for _, line in ipairs(M.lines(plan)) do
    items[#items + 1] = {text = "  " .. line, write = false}
  end
  items[#items + 1] = {text = "Cancel", write = false}
  paw.pick.open(
    {
      title = "Pack " .. name_of(full),
      items = items,
      format = function(item: Line): string return item.text end,
      on_choose = function(item: Line)
        if item.write then
          M.start(full)
        end
      end,
    }
  )
end

--- Start a pack into `dest` with no question. Says why when it cannot.
--- Returns true when it started.
function M.start(dest: string): boolean
  local ok, err = pcall(api.project_pack, util.expand_path(dest)) as (boolean, string)
  if not ok then
    paw.notify("could not pack: " .. messages.reason(err), "error")
    return false
  end
  paw.notify("packing into " .. util.tilde(util.expand_path(dest)) .. ": <Esc> stops it")
  return true
end

--- What the status line shows while a pack runs, or nil.
function M.status(width: integer): string
  local job = api.project_pack_status()
  if not job then
    return nil
  end
  local pct = job.of_bytes > 0 and math.floor(100 * job.bytes / job.of_bytes) or 0
  local doing = job.stage == "copying" and string.format("%d/%d %d%%", job.files, job.of_files, pct) or job.stage
  if width >= 100 then
    return string.format("packing %s %s · <Esc> stops it", name_of(job.path), doing)
  end
  return "packing " .. doing
end

--- What the end of a pack says, and how loud.
local function ended_message(e: kernel.PackEnded): string, string
  local where = util.tilde(e.path)
  if e.state == "cancelled" then
    return "stopped the pack: nothing is in " .. where, "info"
  elseif e.state == "failed" then
    return "could not pack into " .. where .. ": " .. tostring(e.error), "error"
  end
  local text = string.format("packed into %s: %s, %s", where, plural(e.files, "sound file"), size(e.bytes))
  local lacks: {string} = {}
  if #e.left_out > 0 then
    lacks[1] = table.concat(e.left_out, ", ") .. " left out"
  end
  if #e.missing > 0 then
    lacks[#lacks + 1] = plural(#e.missing, "file") .. " missing"
  end
  if #lacks > 0 then
    return string.format("%s; %s, so the copy is not complete", text, table.concat(lacks, " and ")), "warn"
  end
  return text, "info"
end

events.on(
  kernel.project_packed,
  function(e: kernel.PackEnded) local text, level = ended_message(e); paw.notify(text, level); api.ui_redraw() end
)
events.on(kernel.project_pack_progress, function() api.ui_redraw() end)

--- The payload of `escape` (paw/keymap.tl): a listener that stopped
--- something sets `cancelled`.
local record Escaped
  cancelled: boolean
end

local escape: events.Event<Escaped> = events.event("escape")
events.on(
  escape,
  function(e: Escaped)
    if api.project_pack_cancel() then
      e.cancelled = true
    end
  end
)

--- The count that the last save warned of, by project folder: a save warns
--- again only when it changes.
local warned: {string: integer} = {}

--- What a save of `saved` says of the files that the project reads from
--- outside its folder, or nil: once, and again when their count changes.
function M.outside_note(saved: string): string
  local n = outside_count(api.project_pack_plan())
  if n == (warned[saved] or 0) then
    return nil
  end
  warned[saved] = n
  if n == 0 then
    return nil
  end
  return string.format(
    "%s %s outside the project's folder: `:collect` brings %s in, `:pack` writes a copy that holds %s",
    plural(n, "file"),
    n == 1 and "is" or "are",
    n == 1 and "it" or "them",
    n == 1 and "it" or "them"
  )
end

command.define(
  "pack",
  function(ctx: Context): Result
    local dest = ctx.args[1] and tostring(ctx.args[1])
    if dest then
      return M.ask(dest)
    end
    local project = api.project_get().path
    local name = project and name_of((project:gsub("/project%.toml$", ""))) or "song"
    paw.pick.file(
      {
        title = "Pack the project into a new folder in",
        directory = true,
        on_choose = function(dir: string) M.ask(dir:gsub("/+$", "") .. "/" .. name .. "-pack") end,
      }
    )
  end,
  {
    desc = "Write a copy of the project that holds every file it uses into a new folder: `pack ~/out/song`; alone, choose the folder",
    paths = "dirs",
  }
)

return M
