--- @internal
-- Changes made outside paw to the files of the open project: a `git
-- checkout`, another editor, a second program. The kernel watches the
-- folders and reports a burst of changes as one `files.changed`. paw acts
-- on them when you come back to it (the focus of the terminal or the
-- window, or after the next key where the terminal does not report it),
-- as `opt.on_external_change` says:
--
--   "ask"     (the default) ask on the command line: reload them, or keep
--             paw's version, which the next save writes over them. A save
--             before the answer writes nothing (`folder::commit`). A key
--             that is no answer decides nothing: paw asks again when it
--             gets the focus, or when another file changes
--   "reload"  read them again, as one undo step, when the project has no
--             change that is not saved; else ask
--   "keep"    keep paw's version, and say so once: a save writes over them
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local messages = require("paw.messages")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local options = require("paw.options")
local type UiModule = require("paw.ui")

local opt = options.opt

local record M
end

-- One field of the project: the call with no key builds the whole view.
local project_field = api.project_get as function(key: string): boolean

options.define(
  "on_external_change", "ask", {type = "string", values = {"ask", "reload", "keep"}}
) -- when a file of the project changes outside paw: "ask", "reload" or "keep"

--- The changed files as a short list for a message.
local function names(paths: {string}): string
  local out: {string} = {}
  for i, p in ipairs(paths) do
    if i > 3 then
      out[#out + 1] = string.format("%d more", #paths - 3)
      break
    end
    out[#out + 1] = p
  end
  return table.concat(out, ", ")
end

local function count(paths: {string}): string
  return string.format("%d file%s", #paths, #paths == 1 and "" or "s")
end

--- Read the changed files again, as one undo step.
function M.reload()
  local paths = api.project_changed_files()
  local ok, err = pcall(api.project_reload) as (boolean, string)
  if not ok then
    local reason = messages.reason(err)
    paw.notify("could not read the project again: " .. reason, "error")
    return
  end
  api.undo_label("read again from the disk")
  paw.notify(string.format("read again: %s changed outside paw (%s); `u` goes back", count(paths), names(paths)))
end

--- The changed files by what the next save of the whole project does with
--- them once paw's version is kept.
local record Fates
  write: {string}
  unused: {string}
  leave: {string}
end

local function fates(): Fates
  local out: Fates = {write = {}, unused = {}, leave = {}}
  for _, file in ipairs(api.project_changes()) do
    local list = file.save == "write" and out.write or file.save == "unused" and out.unused or out.leave
    list[#list + 1] = file.path
  end
  return out
end

--- What the next save does, in words. The files have their names only when
--- it does not do the same with all of them.
local function fate_words(of: Fates): string
  local groups: {{string, {string}, string}} = {
    {"writes over ", of.write, ""},
    {"moves ", of.unused, " to unused/"},
    {"leaves ", of.leave, " alone"},
  }
  local all = #of.write + #of.unused + #of.leave
  local said: {string} = {}
  for _, group in ipairs(groups) do
    local paths = group[2]
    if #paths > 0 then
      said[#said + 1] = group[1] .. (#paths == all and "them" or names(paths)) .. group[3]
    end
  end
  return table.concat(said, ", ")
end

--- Keep paw's version of the project.
function M.keep()
  local paths = api.project_changed_files()
  local next_save = fate_words(fates())
  api.project_keep_changes()
  paw.notify(
    string.format(
      "kept paw's version: %s changed outside paw (%s); the next save %s, `:e!` reads them",
      count(paths),
      names(paths),
      next_save
    )
  )
end

local asking = false

--- The changed files that the last question named and that did not change
--- since: paw does not ask about them again until it gets the focus.
local asked: {string: boolean} = {}

--- Say that the question got no answer, and what that means.
local function undecided()
  local paths = api.project_changed_files()
  if #paths == 0 then
    return
  end
  local of = fates()
  local ways = "`:e!` reads them"
  if #of.write > 0 then
    ways = ways .. ", `:wa!` writes paw's version" .. (#of.write < #paths and " over " .. names(of.write) or "")
  end
  if #of.unused > 0 then
    ways = ways .. ", a save moves " .. (#of.unused < #paths and names(of.unused) or "them") .. " to unused/"
  end
  paw.notify(
    string.format(
      "nothing is decided: %s changed outside paw (%s). No save writes over them: %s. paw asks again when you come back to it",
      count(paths),
      names(paths),
      ways
    ),
    "warn"
  )
end

--- True if paw asks now what to do with the changes.
function M.asking(): boolean
  return asking
end

--- Act on the changes as the option says: called when paw gets the focus,
--- or after the next key.
function M.act()
  local news = false
  for _, path in ipairs(api.project_changed_files()) do
    news = news or not asked[path]
  end
  if not news or asking then
    return
  end
  local how = opt.on_external_change
  if how == "keep" then
    M.keep()
    return
  end
  if how == "reload" and not project_field("modified") then
    M.reload()
    return
  end
  asking = true
  paw.ui.ask(
    function(): string
      paw.flush()
      local left = api.project_changed_files()
      asked = {}
      for _, path in ipairs(left) do
        asked[path] = true
      end
      asking = #left > 0
      return asking and string.format("%s changed outside paw (%s): read again?", count(left), names(left)) or nil
    end,
    {{key = "y", does = "reads it"}, {key = "n", does = "keeps paw's"}},
    function(key: string)
      asking = false
      if key == "y" then
        M.reload()
      elseif key == "n" then
        M.keep()
      else
        undecided()
      end
    end
  )
end

--- Say which changed files a save wrote over, and ask no more about them.
local function written_over(saved: kernel.Saved)
  local over = saved.over or {}
  if #over == 0 then
    return
  end
  local gone: {string: boolean} = {}
  for _, path in ipairs(over) do
    gone[path] = true
  end
  local left = false
  for _, path in ipairs(api.project_changed_files()) do
    left = left or not gone[path]
  end
  if not left then
    api.project_keep_changes()
  end
  paw.notify(string.format("the save wrote over %s changed outside paw (%s)", count(over), names(over)), "warn")
end

-- Coming back to paw is the focus that the terminal (mode 1004) or the
-- window reports. A terminal that does not report it has the next key.
events.on(
  kernel.files_changed,
  function(changed: kernel.FilesChanged)
    for _, path in ipairs(changed.paths) do
      asked[path] = nil
    end
    paw.keymap.on_next_key(M.act)
  end
)
events.on(kernel.project_saved, written_over)
events.on(
  paw.ui.desktop_focus,
  function(event: UiModule.DesktopFocus)
    if event.focused then
      if not asking then
        asked = {}
      end
      M.act()
    end
  end
)

return M
