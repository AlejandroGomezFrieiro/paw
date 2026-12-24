-- The default commands and keys: project and program. Loaded by paw/defaults.tl;
-- like it, it uses nothing but the public `paw` module.
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type AudioModule = require("paw.audio")
local type Context = paw.command.Context
local type Result = paw.command.Result
local type CommandArg = contracts.CommandArg
local type Candidates = {string | contracts.CompleteCandidate}
local api = paw.api
local messages = require("paw.messages")
local command = paw.command
local cursor, transport = paw.cursor, paw.transport
local keymap = paw.keymap
local common = require("paw.defaults.common")
local opening = require("paw.opening")
local left_out = require("paw.left_out")
local kernel = require("paw.events.kernel")
local qf = require("paw.qf")
local address = require("paw.address")
local need_part, plain_folder = common.need_part, opening.plain_folder
local util = require("paw.util")

--- A text field of the project (`paw.api.project_get`).
local project_text = api.project_get as function(key: string): string

--- The named words of a command, for a format of files.
local function named_args(ctx: Context): {string: CommandArg}
  local args: {string: CommandArg} = {}
  for k, v in pairs(ctx.args as {string | integer: CommandArg}) do
    if k is string then
      args[k] = v
    end
  end
  return args
end

-- The status line: the subprojects with a frozen block that is stale. It
-- looks again only after a change to the project.
paw.status.component(
  "frozen",
  {
    rank = 5,
    key = function(): string | number return (api.project_get as function(key: string): integer)("edits") end,
    fn = function(): contracts.StatusText
      local stale = paw.freeze_block.stale()
      if #stale == 0 then
        return nil
      end
      return {{"stale: " .. table.concat(stale, ", "), "StatusWarn"}}
    end,
  }
)

command(
  "undo",
  function(ctx: Context)
    local undone: {string} = {}
    for _ = 1, ctx.count or 1 do
      api.undo_checkpoint()
      local name = api.step_title()
      if not paw.undo() then
        if #undone == 0 then
          return paw.notify("nothing to undo")
        end
        break
      end
      undone[#undone + 1] = name
    end
    paw.notify("undid " .. table.concat(undone, ", "))
  end,
  {desc = "Undo, saying what was undone"}
)
command(
  "redo",
  function(ctx: Context)
    local redone: {string} = {}
    for _ = 1, ctx.count or 1 do
      if not paw.redo() then
        if #redone == 0 then
          return paw.notify("nothing to redo")
        end
        break
      end
      redone[#redone + 1] = api.step_title()
    end
    paw.notify("redid " .. table.concat(redone, ", "))
  end,
  {desc = "Redo, saying what was redone"}
)
--- The files of a project kept in a folder that the buffer of the current
--- window shows: a clip's file in a note editor, a chain's files in the
--- devices view; nil for the whole project. With each, the files that it
--- needs to be found: its part's `part.json`, `lane.json` and `take.json`
--- files, and `project.toml`. Second, each file of the project.
local function buffer_files(): {string}, {types.ProjectFile}
  local win = paw.layout.current()
  local files = api.project_files()
  if #files == 0 or not win then
    return nil
  end
  local want: function(f: types.ProjectFile): boolean
  local note = paw.editor.of_view(win.view) and paw.ui.instance_of(win) as contracts.NoteEditor
  if note and note:clip() then
    local id = note:clip().id
    want = function(f: types.ProjectFile): boolean return f.clip == id end
  elseif win.view == "devices" and cursor.part_id() then
    local id = cursor.part_id()
    want = function(f: types.ProjectFile): boolean
      return f.part == id and (f.what == "devices" or f.what == "state")
    end
  else
    return nil
  end
  local out: {string} = {}
  local parts: {integer: boolean} = {}
  for _, f in ipairs(files) do
    if want(f) then
      out[#out + 1] = f.path
      if f.part then
        parts[f.part] = true
      end
    end
  end
  local of_part: {string: boolean} = {part = true, lane = true, take = true}
  for _, f in ipairs(files) do
    if (of_part[f.what] and parts[f.part]) or f.what == "project" then
      out[#out + 1] = f.path
    end
  end
  return out, files
end

--- Paths as a short list for a message: the names of the files.
local function file_names(list: {string}): string
  local names: {string} = {}
  for i, path in ipairs(list) do
    if i > 4 then
      names[#names + 1] = string.format("%d more", #list - 4)
      break
    end
    names[#names + 1] = path:match("([^/]+)$") or path
  end
  return table.concat(names, ", ")
end

--- The names of the parts that have a file of `files` (as
--- `api.project_files` gives them) that differs from the disk, but for the
--- paths in `written`, in the order of the files.
local function unsaved_parts(files: {types.ProjectFile}, written?: {string}): {string}
  local done: {string: boolean} = {}
  for _, path in ipairs(written or {}) do
    done[path] = true
  end
  local seen: {integer: boolean} = {}
  local names: {string} = {}
  for _, f in ipairs(files) do
    if f.modified and f.part and not seen[f.part] and not done[f.path] then
      seen[f.part] = true
      names[#names + 1] = api.part_get(f.part).name
    end
  end
  return names
end

--- The parts in `names` as the subject of "changes that are not saved":
--- `Horns has`, or `3 parts have`, with the first three names when
--- `listed`.
local function parts_unsaved(names: {string}, listed: boolean): string
  if #names == 1 then
    return names[1] .. " has changes that are not saved"
  end
  local list = ""
  if listed then
    local shown = table.concat(names, ", ", 1, math.min(#names, 3))
    list = #names > 3 and string.format(" (%s and %d more)", shown, #names - 3) or " (" .. shown .. ")"
  end
  return string.format("%d parts have changes that are not saved%s", #names, list)
end

--- What a write of some files says: `text`, and the parts that still have
--- changes that are not saved: those of `files` (each file of the project
--- before the write) that the write did not write.
local function after_write(text: string, files: {types.ProjectFile}, written: {string}): string
  local names = unsaved_parts(files, written)
  if #names == 0 then
    return text
  end
  return text .. "; " .. parts_unsaved(names, false) .. ": `:wa` saves " .. (#names == 1 and "it" or "them")
end

--- The note of the files that a save reads from outside its folder, by
--- the path saved, until the `project.saved` event of the save comes.
local outside_notes: {string: string} = {}

--- What a save says of the files that it moved to `unused/`: the project
--- no longer reads them, and paw does not delete them.
local function unused_text(count: integer): string
  return (count == 1 and "1 file" or string.format("%d files", count))
    .. " that the project no longer uses went to unused/"
end

--- Save the project (`paw.left_out.save`) and say what the save wrote,
--- then, once, the files that it reads from outside its folder.
local function save(path?: string, over?: boolean)
  local message, saved = left_out.save(path, over)
  paw.notify(message)
  local outside = paw.media.pack.outside_note(saved)
  if outside then
    outside_notes[saved] = outside
    paw.notify(outside, "warn")
  end
end

--- A save that moved files to `unused/` says so with the path that it
--- saved, after the message of the command that saved, so that one message
--- tells both. The note of the files outside the folder comes again after
--- it.
paw.on(
  kernel.project_saved,
  function(e: kernel.Saved)
    local outside = outside_notes[e.path]
    outside_notes[e.path] = nil
    local count = e.unused and #e.unused or 0
    if count == 0 then
      return
    end
    paw.notify(left_out.saved(e.path) .. "; " .. unused_text(count))
    if outside then
      paw.notify(outside, "warn")
    end
  end
)

--- What the Problems list says of files that no file of the project
--- names: a lane folder that `:cfix` reads into its part, or other files
--- that a save leaves where they are.
local function orphan_text(orphan: types.Orphan): string
  if orphan.part then
    return string.format(
      "%s: %s holds a lane that part.json does not name (%d files): `:cfix` reads it into the part",
      api.part_get(orphan.part).name,
      orphan.path,
      orphan.files
    )
  end
  local files = orphan.files == 1 and "1 file" or string.format("%d files", orphan.files)
  return string.format("%s: %s that no file of the project names, which a save leaves there", orphan.path, files)
end

--- Whether the open found files that no file of the project names: then an
--- edit or an undo can change the list.
local has_orphans = false

qf.source(
  "orphans",
  function(): {qf.Item}
    local out: {qf.Item} = {}
    for _, orphan in ipairs(api.project_orphans()) do
      local part = orphan.part
      out[#out + 1] = {
        address = part and address.part(part) or address.project(),
        level = "warning",
        text = orphan_text(orphan),
        fix = part
          and {
            title = "Read " .. orphan.path .. " into the part",
            apply = function() api.lane_adopt(part, orphan.path); qf.changed("orphans") end,
          },
      }
    end
    return out
  end
)
--- At the open, say the files that no file of the project names: a save
--- leaves them where they are, and `:cfix` reads a lane folder in.
paw.on(
  kernel.project_loaded,
  function()
    qf.changed("orphans")
    local orphans = api.project_orphans()
    has_orphans = #orphans > 0
    if #orphans == 1 then
      paw.notify(orphan_text(orphans[1]), "warn")
    elseif #orphans > 1 then
      paw.notify(
        string.format("%d places hold files that no file of the project names: `:copen` lists them", #orphans), "warn"
      )
    end
  end
)
--- An undo of a `:cfix` puts its lane folder back in the list.
paw.on(
  kernel.changes,
  function()
    if has_orphans then
      qf.changed("orphans")
    end
  end
)

--- Say why nothing was written. Gives false.
local function not_written(why: string, level: string): boolean
  paw.notify(why, level)
  return false
end

--- Save the project, or write the file `ctx.args[1]`. With `bang`, a file
--- of another program that is there is replaced with no plan first, and
--- files of the project that changed outside paw are written over. Gives
--- false when it wrote nothing; a save that fails raises.
local function write(ctx: Context, bang: boolean): boolean
  local path = ctx.args[1] and tostring(ctx.args[1]) or nil
  -- In a project kept in a folder, `:w` writes the files of this window's
  -- buffer (and those that it needs to be found); `:wa` writes them all.
  if not path and not project_text("path") and paw.midifile.document then
    local ok, written = pcall(paw.midifile.write_clip) as (boolean, string)
    if not ok then
      return not_written(messages.reason(written), "error")
    end
    paw.notify("wrote " .. written)
    return true
  end
  local doc = opening.chain_document
  if not path and not project_text("path") and doc then
    local ok, err = pcall(api.chain_write, doc.part, doc.path) as (boolean, string)
    if not ok then
      return not_written(messages.reason(err), "error")
    end
    api.project_mark_saved()
    paw.notify("wrote " .. doc.path)
    return true
  end
  local files, all: {string}, {types.ProjectFile} = nil, nil
  if not path then
    files, all = buffer_files()
  end
  if files then
    local ok, written = pcall(api.project_save_files, files, bang) as (boolean, {string})
    if not ok then
      return not_written(messages.reason(written as string), "error")
    end
    if #written == 0 then
      paw.notify(after_write("nothing to write: " .. file_names(files) .. " are as on the disk", all, written))
      return true
    end
    paw.notify(after_write("wrote " .. file_names(written), all, written))
    return true
  end
  -- A relative name goes beside the project, or to the folder `:cd` set.
  if path then
    path = paw.files.project_path(path)
  end
  -- A project that has no file yet is asked where it goes, when there is
  -- somebody to ask.
  if not path and not project_text("path") and paw.fx.interactive() then
    paw.frontend.save_as()
    return true
  end
  local format = path and paw.formats.for_path(path, "export")
  if format and format.project then
    local args = named_args(ctx) as {string | integer: paw.formats.Arg}
    if not bang and io.open(path) ~= nil then
      local words: {string} = {path:find("%s") and ('"' .. path .. '"') or path}
      for k, v in pairs(args) do
        words[#words + 1] = tostring(k) .. "=" .. tostring(v)
      end
      paw.commands.exec("export " .. table.concat(words, " "))
      return true
    end
    paw.formats.export(path, {args = args})
    return true
  elseif format then
    return not_written(
      "a project is not saved as " .. (format.desc or format.name) .. ": `:export " .. path .. "` writes one", "warn"
    )
  end
  -- A project is a folder: one that holds other files and no project is
  -- not taken over.
  local folder = (path or project_text("path") or ""):gsub("%.[jJ][sS][oO][nN]$", "")
  if folder ~= "" and paw.files.is_dir(folder) and not paw.project.is_folder(folder) and #api.read_dir(folder) > 0 then
    return not_written(
      folder
        .. " has files and is not a project: `:w "
        .. folder:gsub("/+$", "")
        .. "/song` makes a project folder in it",
      "warn"
    )
  end
  local own = (project_text("path") or ""):gsub("/project%.toml$", ""):gsub("%.[jJ][sS][oO][nN]$", ""):gsub("/+$", "")
  local there = folder:gsub("/+$", "")
  if path and not bang and there ~= own and paw.files.is_dir(there) and paw.project.is_folder(there) then
    return not_written(there .. " is another project: `:w! " .. there .. "` replaces it", "warn")
  end
  save(path, bang)
  return true
end
command(
  "write",
  function(ctx: Context) write(ctx, false) end,
  {
    desc = "Save the project as a folder: `write song`. A file of another program by its ending (`write song.rpp`); over a file that is there, the plan of `:export` first",
    hint = "Save the project",
    complete = {"projects"},
  }
)
command(
  "write!",
  function(ctx: Context) write(ctx, true) end,
  {
    desc = "Save as `write` does, and replace files that changed outside paw, another project, or a file of another program with no plan: `write! song.rpp`",
    complete = {"projects"},
  }
)
--- Save every file of the project; with `over`, also over the files that
--- changed outside paw.
local function write_all(over: boolean)
  if not project_text("path") and paw.fx.interactive() then
    return paw.frontend.save_as()
  end
  save(nil, over)
end
command("wall", function() write_all(false) end, {desc = "Save every file of the project"})
command.alias("wa", "wall")
command(
  "wall!",
  function() write_all(true) end,
  {desc = "Save every file of the project, also over files that changed outside paw"}
)
command.alias("wa!", "wall!")
command(
  "saveas",
  function() paw.frontend.save_as() end,
  {desc = "Save the project under a name chosen from a list of directories"}
)
--- The address that the words of `:edit` give: an address takes no
--- `offline` or `online`, so a name with spaces in it needs no quotes
--- (`:e paw://part/Pad Warm/devices`).
local function address_words(ctx: Context): string
  local words: {string} = {}
  for i, given in ipairs(ctx.args) do
    words[i] = tostring(given)
  end
  return table.concat(words, " ")
end
--- How `:edit` completes: a file or a project, then `offline` or `online`.
local edit_complete: {string | contracts.CompleteFn} = {
  "openable",
  function(): Candidates return {"offline", "online"} end,
}
command.define(
  "edit",
  function(ctx: Context): Result
    -- Alone, as in Vim, it opens the project's own file again: `:e!` goes
    -- back to the saved project and throws away what changed since.
    if not ctx.args[1] then
      local path = project_text("path")
      if not path then
        return paw.notify("the project has no file yet: `:e song` opens one, `:w song` saves this one", "warn")
      end
      if not paw.project.guard("edit") then
        return
      end
      paw.open(path)
      return paw.notify("opened " .. path .. " again as it was saved")
    end
    local path = tostring(ctx.args[1])
    local how: string
    if path:match("^paw://") then
      path = address_words(ctx)
    else
      how = ctx.args[2] and tostring(ctx.args[2])
    end
    if how and how ~= "offline" and how ~= "online" then
      return paw.notify("usage: edit <project> [offline|online]", "warn")
    end
    -- A folder is listed as a buffer to edit (`paw.files`), unless it is a project.
    if plain_folder(path) then
      paw.files.open(path, {here = true})
      return
    end
    -- A buffer's name, a view's or an address (`paw://parts`) shows it here;
    -- only a file's path asks about the project.
    local view, buf, target = paw.layout.resolve(path)
    local win = view and not how and paw.layout.current()
    if win then
      paw.layout.show_in(win, view, buf and not buf.single and buf.id or nil, target)
      return
    end
    path = paw.files.path(path)
    if
      paw.formats.for_path(path, "import")
      or paw.midifile.is_clip_file(path)
      or paw.is_audio_file(path)
      or paw.is_chain_file(path)
    then
      local args = named_args(ctx) as contracts.CommandArgs
      args[1] = path
      return paw.commands.run("open", args)
    end
    if not paw.project.guard("edit") then
      return
    end
    paw.open(path, {plugins_offline = how == "offline", all_online = how == "online"})
  end,
  {
    desc = "Open a project: `edit song`; alone, the project's file again (`edit!` goes back to it as saved); `edit song offline` with every plugin offline, `online` with none held back; a MIDI or sound file as `open` does",
    complete = edit_complete as contracts.Complete,
  }
)
command(
  "new",
  function()
    if paw.project.guard("new") then
      paw.project.new()
    end
  end,
  {desc = "Start an empty project, unless there is unsaved work"}
)

--- An example or a practice project that comes with paw: its name and its file.
local record Example
  name: string
  path: string
end

--- The example and practice projects that come with paw, by name:
--- `{ name, path }` for each `.lua` file under `examples/` (not the
--- configuration) of the first source tree or package that has them.
local function examples(): {Example}
  for _, root in ipairs(paw.help.roots()) do
    local out: {Example} = {}
    local function walk(dir: string, prefix: string)
      for _, entry in ipairs(api.read_dir(dir)) do
        local name = entry.name
        if entry.is_dir and name ~= "config" then
          walk(dir .. "/" .. name, prefix .. name .. "/")
        elseif not entry.is_dir and name:match("%.lua$") then
          out[#out + 1] = {
            name = (prefix .. name:gsub("%.lua$", "")):gsub("^tutorials/", ""), path = dir .. "/" .. name
          }
        end
      end
    end
    walk(root .. "/examples", "")
    if #out > 0 then
      table.sort(out, function(a: Example, b: Example): boolean return a.name < b.name end)
      return out
    end
  end
  return {}
end
command(
  "example",
  function(ctx: Context)
    local list = examples()
    if #list == 0 then
      return paw.notify("no examples found: start paw in its source tree, or set PAW_HOME to it", "warn")
    end
    local word = ctx.args[1] and tostring(ctx.args[1]) or ""
    local found: Example
    for _, e in ipairs(list) do
      if e.name == word then
        found = e
      end
    end
    -- A part of the name is enough when only one example has it.
    if not found and word ~= "" then
      local some: {Example} = {}
      for _, e in ipairs(list) do
        if e.name:find(word, 1, true) then
          some[#some + 1] = e
        end
      end
      if #some == 1 then
        found = some[1]
      end
    end
    if not found then
      local names: {string} = {}
      for i, e in ipairs(list) do
        names[i] = e.name
      end
      return paw.notify(
        (word == "" and "which example? " or "no single example `" .. word .. "`: ") .. table.concat(names, ", "),
        "warn"
      )
    end
    if not paw.project.guard("example") then
      return
    end
    paw.project.new()
    dofile(found.path)
    -- The example is where its history starts: `u` does not take it apart.
    api.undo_reset()
    paw.notify("opened the example " .. found.name .. ": `:w song` saves it as your own")
  end,
  {
    desc = "Open an example or a practice project that comes with paw: `example demo-song`, `example make-music/2-midi-keyboard`",
    complete = function(): Candidates
      local out: Candidates = {}
      for _, e in ipairs(examples()) do
        out[#out + 1] = {text = e.name, desc = e.path}
      end
      return out
    end,
  }
)
-- `:export`, `:export.cancel` and `:export.tags` are in paw/export.tl.
-- `:bounce` renders parts into the project as a new audio part
-- (paw/bounce.tl): the parts of a range (`:t2,t4bounce`), else of the
-- selection, else of the cursor. A range of time (`:5,8bounce`,
-- `:'<,'>bounce`) bounces that time only.
command(
  "bounce",
  function(ctx: Context)
    local range = ctx.range or {}
    local parts = range.parts or common.chosen_parts()
    if #parts == 0 then
      return paw.notify("no part to bounce", "warn")
    end
    local bounced = paw.bounce.parts(
      parts,
      {
        tap = ctx.args.tap as types.RenderTap,
        tail = tonumber(ctx.args.tail),
        missing = ctx.args.missing as types.RenderMissing,
        start = range.from,
        ["end"] = range.to,
      }
    )
    if not bounced then
      return paw.notify("nothing on the part to bounce", "warn")
    end
    if keymap.mode == "x" then
      keymap.set_mode("n")
    end
    cursor.set_part(bounced)
    local who = #parts == 1 and (api.part_get as function(integer, string): string)(parts[1], "name")
      or (#parts .. " parts")
    if not range.from then
      return paw.notify(string.format("bounced to “%s”; %s muted · u undoes it", bounced.name, who))
    end
    -- A range of time: only its clips went quiet, so the message says which.
    local when = paw.ex.describe({from = range.from, to = range.to, bars = range.bars})
    local those = when:match("^bars? ") and (when:match("^bars ") and "those bars" or "that bar") or "that time"
    paw.notify(
      string.format("bounced %s of %s to “%s”; %s of %s muted · u undoes it", when, who, bounced.name, those, who)
    )
  end,
  {
    range = true,
    label = "Bounce to audio",
    desc = "Render the part, or the parts of a range or the selection, to a new audio part below, and mute them: "
      .. "`:bounce`, `:t2,t4bounce`, `:5,8bounce` (mutes only bars 5 to 8), `:bounce tap=pre` (the fader stays live), "
      .. "`:bounce missing=skip` (without a plugin or a file that is missing)",
    complete = function(): Candidates return {"tap=post", "tap=pre", "tail=", "missing=stop", "missing=skip"} end,
  }
)
command(
  "lane.write",
  function(ctx: Context)
    local word = ctx.args[1]
    local on: boolean
    if word == nil then
      on = not transport.write
    else
      on = word == true or word == "on"
    end
    transport.write = on
    paw.notify(
      on and "moving a fader or a parameter while playing now writes automation" or "automation writing is off"
    )
  end,
  {desc = "Write automation by moving things while the song plays, on every part: `lane.write`, `lane.write off`"}
)
-- How a part treats its automation: see `paw.lanes.modes`.
command(
  "automation",
  function(ctx: Context)
    local range = ctx.range
    local named = range and range.parts
    if range and (not named or range.from and not range.selection) then
      return paw.notify("`automation` takes parts: `:t2,t4 automation`", "error")
    end
    local part = named and paw.part(named[1]) or not named and need_part()
    if not part then
      return
    end
    local mode = ctx.args[1] and tostring(ctx.args[1]):lower() as types.AutoMode
    if not mode then
      -- Without a word: the next mode in turn.
      local modes = paw.lanes.modes
      for i, name in ipairs(modes) do
        if name == part.automation then
          mode = modes[i % #modes + 1]
        end
      end
    end
    if not paw.lanes.mode_text[mode] then
      return paw.notify("automation: " .. table.concat(paw.lanes.modes, ", "), "warn")
    end
    local every = ctx.args[2] == "all"
    local ids = every and api.part_list() or named or {part.id}
    for _, id in ipairs(ids) do
      if not every or not (paw.vca.is_vca(id) or paw.groups.is_folder(id)) then
        api.part_set(id, {automation = mode})
      end
    end
    local who = every and "every part" or #ids > 1 and util.amount(#ids, "part") or part.name
    paw.notify(string.format("%s: automation %s (%s)", who, mode, paw.lanes.mode_text[mode]))
  end,
  {
    range = true,
    label = "Automation mode",
    desc = "How the part, or the parts of a range, treat automation: `automation touch`, `:t2,t3 automation off`, "
      .. "`automation read all`; read, touch, latch, write or off",
    complete = function(): Candidates return paw.lanes.modes as Candidates end,
  }
)
command(
  "engine",
  function(ctx: Context)
    local wanted = ctx.args.threads ~= nil and tonumber(ctx.args.threads) or nil
    if ctx.args.threads ~= nil and not wanted then
      return paw.notify("engine: threads=N, a number, or 0 for as many as the machine has", "warn")
    end
    if wanted then
      paw.opt.threads = wanted as integer
    end
    if ctx.args[1] or ctx.args.rate or ctx.args.buffer then
      api.engine_restart(
        {
          backend = ctx.args[1] and tostring(ctx.args[1]),
          sample_rate = ctx.args.rate as integer,
          buffer_size = ctx.args.buffer as integer,
        }
      )
    end
    -- The audio thread takes the new threads at its next block, and the main
    -- loop does not wait for it: until then the count asked is said beside
    -- the count that runs.
    local e = api.engine_get()
    local asked = wanted and wanted > 0 and e.threads ~= wanted and string.format(" (%d asked)", wanted as integer)
      or ""
    paw.notify(
      string.format(
        "%s: %s, %d Hz, %d %s%s, %d xruns",
        e.backend,
        e.device,
        e.sample_rate,
        e.threads,
        e.threads == 1 and "thread" or "threads",
        asked,
        e.xruns
      )
    )
  end,
  {
    desc = "Show the audio engine, restart it, or set its threads: `engine pipewire rate=48000 buffer=256`, `engine threads=4`",
  }
)
command(
  "engine.status",
  function()
    local e = api.engine_get()
    paw.notify(
      string.format(
        "%s %s: cpu %d%%, %d xruns, %d late plugin blocks, %d MIDI events dropped, %d recorded frames lost, %d devices stopped",
        e.backend,
        e.device,
        math.floor((e.cpu or 0) * 100 + 0.5),
        e.xruns,
        e.late_blocks,
        e.midi_dropped,
        e.record_dropped,
        e.devices_stopped
      )
    )
  end,
  {
    desc = "What has gone wrong while playing: xruns, late plugin blocks, dropped MIDI, lost recorded frames, stopped devices",
  }
)
-- The audio devices: a picker, and a command for each.
local engine_groups: {string: string} = {
  info = "", output = "output", input = "input", block = "block", rate = "rate", backend = "system"
}
command(
  "audio",
  function()
    local choices = paw.audio.engine_choices()
    local spec: contracts.PickSource<AudioModule.EngineChoice> = {
      title = "Audio devices",
      items = choices,
      format = function(item: AudioModule.EngineChoice): string
        if item.group == "info" then
          return item.label
        end
        return string.format("%s %-7s %s", item.checked and "●" or " ", engine_groups[item.group], item.label)
      end,
      on_choose = function(item: AudioModule.EngineChoice) paw.audio.choose_engine(item) end,
    }
    paw.pick(spec)
  end,
  {desc = "Choose the audio output, input, block size, sample rate and sound system from a list"}
)
local function device_names(which: string): function(): Candidates
  return function(): Candidates
    local ok, list = pcall(paw.audio.devices) as (boolean, types.AudioDevices)
    local words: Candidates = {"default"}
    local found = ok and (which == "outputs" and list.outputs or list.inputs) or {}
    for _, d in ipairs(found) do
      words[#words + 1] = d.name
    end
    return words
  end
end
for _, which in ipairs({"output", "input"}) do
  command(
    "audio." .. which,
    function(ctx: Context)
      if not ctx.args[1] then
        local e = api.engine_get()
        return paw.notify("audio." .. which .. ": " .. (which == "output" and e.device or e.input_device))
      end
      local chosen = table.concat(ctx.args as {string}, " ")
      local choice: AudioModule.EngineChoice = {value = which == "output" and {output = chosen} or {input = chosen}}
      paw.audio.choose_engine(choice)
    end,
    {
      desc = "Open the " .. which .. " device by name or part of it, or `default`: `audio." .. which .. " UR22`",
      complete = device_names(which .. "s"),
    }
  )
end
command(
  "audio.buffer",
  function(ctx: Context)
    local frames = tonumber(ctx.args[1])
    if not frames then
      return paw.notify("audio.buffer: " .. paw.audio.timing())
    end
    paw.audio.choose_engine({value = {buffer = math.floor(frames)}})
  end,
  {desc = "Frames per audio callback, or 0 for the device's own: `audio.buffer 128`"}
)
command(
  "audio.rate",
  function(ctx: Context)
    local rate = tonumber(ctx.args[1])
    if not rate then
      return paw.notify("audio.rate: " .. paw.audio.timing())
    end
    paw.audio.choose_engine({value = {rate = math.floor(rate)}})
  end,
  {desc = "The sample rate in Hz, or 0 for the device's own: `audio.rate 48000`"}
)
command(
  "audio.system",
  function(ctx: Context)
    if not ctx.args[1] then
      return paw.notify("audio.system: " .. api.engine_get().backend)
    end
    paw.audio.choose_engine({value = {backend = tostring(ctx.args[1])}})
  end,
  {
    desc = "The sound system, as `:audio` lists them: `audio.system pipewire`, `audio.system auto`",
    complete = function(): Candidates return (paw.audio.devices().backends or {}) as Candidates end,
  }
)
-- Parts that do not feed each other are processed side by side.
paw.on(
  paw.option.changed,
  function(e: paw.option.Changed)
    if e.name == "threads" then
      api.engine_set_threads(e.value as integer)
    end
    if e.name == "device_sleep" then
      api.engine_set_sleep(e.value as boolean)
    end
    if e.name == "quality" then
      api.engine_set_quality(e.value as string)
    end
    if e.name == "strip_meter" then
      api.engine_set_strip_meter(e.value as string)
    end
  end,
  {names = {"threads", "device_sleep", "quality", "strip_meter"}}
)
command(
  "quit",
  function()
    if paw.project.unsaved() then
      local names = unsaved_parts(api.project_files())
      if #names > 0 then
        local them = #names == 1 and "it" or "them"
        return paw.notify(
          parts_unsaved(names, true) .. ": `:wa` saves " .. them .. ", `:q!` quits without " .. them, "error"
        )
      end
      return paw.notify("the project has unsaved work: `:w` saves it, `:q!` quits without it", "error")
    end
    api.quit(0)
  end,
  {desc = "Quit, unless there are unsaved changes"}
)
command("quit!", function() paw.autosave.discard = true; api.quit(0) end, {desc = "Quit without saving"})
--- A command that saves the project, then runs `leave`. A project with no
--- file asks for a name first and leaves only after it is saved. When
--- nothing is saved, paw does not leave. With `over`, the save writes over
--- files that changed outside paw.
local function save_then(leave: string, over: boolean): function(ctx: Context)
  return function(ctx: Context)
    if ctx.args[1] then
      if not write(ctx, over) then
        return
      end
    elseif not project_text("path") and paw.fx.interactive() then
      return paw.frontend.save_as(function() paw.commands.run(leave) end)
    else
      write_all(over)
    end
    paw.commands.run(leave)
  end
end
command(
  "wq",
  paw.limit.reserve(save_then("q", false)),
  {desc = "Save the project and close the window; in the last one, quit", key = "ZZ", hint = "Save and quit"}
)
command.alias("x", "wq")
command(
  "wq!",
  paw.limit.reserve(save_then("q", true)),
  {desc = "Save as `:wa!` does and close the window; in the last one, quit"}
)
command.alias("x!", "wq!")
command("wqa", paw.limit.reserve(save_then("quit", false)), {desc = "Save the project and quit"})
command("wqa!", paw.limit.reserve(save_then("quit", true)), {desc = "Save as `:wa!` does and quit"})
command.alias("wqall", "wqa")
command.alias("xa", "wqa")
command.alias("xall", "wqa")
command.alias("wqall!", "wqa!")
command.alias("xa!", "wqa!")
command.alias("xall!", "wqa!")
command.alias("qa", "quit")
command.alias("qall", "quit")
command.alias("qa!", "quit!")
command.alias("qall!", "quit!")
command(
  "reload",
  function() api.reload(); paw.defer(function() paw.notify("reloaded") end) end,
  {desc = "Reload the Lua runtime, your configuration and extensions"}
)
command(
  "lua",
  function(ctx: Context)
    local code = tostring(ctx.args[1] or "")
    local chunk = load("return " .. code, "=lua") or assert(load(code, "=lua"))
    -- Asked for by hand: a minute, not the two seconds a callback gets.
    paw.limit.untrusted(chunk)
    paw.limit.extend(60000)
    local results = {chunk()}
    if #results > 0 then
      local shown: {string} = {}
      for i, v in ipairs(results) do
        shown[i] = paw.inspect(v)
      end
      paw.notify(table.concat(shown, ", "))
    end
  end,
  {desc = "Run Lua: `lua paw.project.tempo = 90`, `lua paw.parts()`", raw = true}
)
--- An error of a file that `:luafile` runs, on one line: "line 3: x",
--- without the path that Lua puts first and may cut.
local function luafile_reason(err: string): string
  local first = tostring(err):match("^[^\n]*")
  local line, why = first:match("^.-:(%d+): (.*)$")
  return line and ("line " .. line .. ": " .. why) or first
end
command(
  "luafile",
  function(ctx: Context)
    local given = tostring(ctx.args[1] or ""):match("^%s*(.-)%s*$")
    if given == "" then
      return paw.notify("which file? `:luafile ~/tools/fade.lua`", "warn")
    end
    local path = paw.files.path(given)
    local found = io.open(path)
    if not found then
      return paw.notify(
        string.format("no file %s: a relative name is in %s, as :pwd shows", path, paw.files.here()), "warn"
      )
    end
    found:close()
    local chunk, why = loadfile(path)
    if not chunk then
      return paw.notify("cannot run " .. given .. ", " .. luafile_reason(why), "warn")
    end
    paw.limit.untrusted(chunk)
    paw.limit.extend(60000)
    local ok, err = pcall(chunk) as (boolean, string)
    if not ok then
      return paw.notify(given .. " stopped at " .. luafile_reason(err), "error")
    end
    paw.notify("ran " .. given)
  end,
  {desc = "Run a file of Lua, as Vim's `:luafile`: `luafile ~/tools/fade.lua`", raw = true, complete = "files"}
)
command(
  "tempo.list",
  function(): Result
    local lines = paw.tempo.describe()
    if #lines == 1 then
      paw.notify(lines[1])
    else
      paw.ui.page("Tempo and time signature", lines as {string | contracts.PageLine})
    end
    return lines as Result
  end,
  {desc = "List the tempo and time signature changes, one on each line"}
)
command(
  "messages",
  function()
    local styles: {string: string} = {info = "Normal", warn = "Warn", error = "Error"}
    local lines: {string | contracts.PageLine} = {}
    for _, m in ipairs(paw.ui.messages()) do
      lines[#lines + 1] = {text = m.text, style = styles[m.level as string]}
    end
    if #lines == 0 then
      lines[1] = {text = "No messages yet.", style = "Dim"}
    end
    paw.ui.page("Messages", lines, {bottom = true})
  end,
  {desc = "Show every message so far, the newest at the bottom"}
)
command(
  "commands",
  function()
    local lines: {string | contracts.PageLine} = {}
    for _, spec in ipairs(paw.commands.list()) do
      lines[#lines + 1] = string.format("%-22s %s", spec.name, spec.desc)
    end
    paw.ui.page("Commands", lines)
  end,
  {desc = "List every command"}
)
command(
  "ext.load",
  function(ctx: Context)
    local name = tostring(ctx.args[1] or "")
    if name == "" then
      return paw.notify("which extension? `:ext.load notation`; `:extensions` lists the loaded ones", "warn")
    end
    if paw.ext.loaded[name] then
      return paw.notify(name .. " is loaded already")
    end
    local entry: contracts.ExtEntry
    local err: string
    if paw.ext.lazy.waiting[name] then
      entry = paw.ext.lazy.load(name, ":ext.load")
    else
      entry, err = paw.ext.load_bundled(name, ":ext.load")
    end
    if not entry then
      return paw.notify(err, "warn")
    end
    if entry.ok then
      paw.notify(name .. " loaded for this session: `paw.ext.use` in init.lua keeps it")
    end
  end,
  {
    desc = "Load a bundled extension now: `ext.load notation`",
    complete = function(): Candidates
      local out: Candidates = {}
      local seen: {string: boolean} = {}
      for _, w in ipairs(paw.ext.lazy.list()) do
        out[#out + 1], seen[w.name] = w.name, true
      end
      for _, name in ipairs(paw.ext.bundled()) do
        if not paw.ext.loaded[name] and not seen[name] then
          out[#out + 1] = name
        end
      end
      return out
    end,
  }
)
local function loaded_names(): Candidates
  local out: Candidates = {}
  for _, e in ipairs(paw.ext.list()) do
    out[#out + 1] = e.name
  end
  return out
end
local function unload(ctx: Context, force: boolean)
  local name = tostring(ctx.args[1] or "")
  local ok, err = paw.ext.unload(name, {force = force})
  if not ok then
    return paw.notify(err, "warn")
  end
  paw.notify(name .. " unloaded: what it registered is gone" .. (ok is string and "; " .. ok or ""))
end
command(
  "ext.unload",
  function(ctx: Context) unload(ctx, false) end,
  {
    desc = "Take a loaded extension away, with everything it registered: `ext.unload notation`; refused while its devices are on parts",
    complete = loaded_names,
  }
)
command(
  "ext.unload!",
  function(ctx: Context) unload(ctx, true) end,
  {
    desc = "Take a loaded extension away even while its devices are on parts, where they stay until removed",
    complete = loaded_names,
  }
)

--- An extension as `:extensions` lists it: loaded, or waiting for its first use.
local record Listed
  name: string
  path: string
  manifest: contracts.Manifest
  ok: boolean
  error: string
  loaded_by: string
  waits: boolean
end

command(
  "extensions",
  function()
    local lines: {string | contracts.PageLine} = {}
    -- The page is 100 columns wide at most, with its border and margin.
    local width = math.min(100, (api.ui_size())) - 6
    --- A row of a group: its title, then its items wrapped under each other.
    local function group_rows(title: string, items: {string})
      local line = string.format("  %-22s ", title)
      for i, item in ipairs(items) do
        if i > 1 and #line + #item > width then
          lines[#lines + 1] = {text = line, style = "Dim"}
          line = string.rep(" ", 25)
        end
        line = line .. item .. "  "
      end
      lines[#lines + 1] = {text = line, style = "Dim"}
    end
    local function head(name: string, version: string, status: string, style: string)
      lines[#lines + 1] = {
        text = string.format("%-24s %s", name .. (version and " " .. version or ""), status), style = style
      }
    end
    -- The loaded ones and those that wait for their first use
    -- (paw/lazy.tl), by name.
    local all: {Listed} = {}
    for _, e in ipairs(paw.ext.list()) do
      all[#all + 1] = {
        name = e.name, path = e.path, manifest = e.manifest, ok = e.ok, error = e.error, loaded_by = e.loaded_by
      }
    end
    for _, w in ipairs(paw.ext.lazy.list()) do
      if not paw.ext.loaded[w.name] then
        all[#all + 1] = {name = w.name, path = w.path, manifest = w.manifest, waits = true}
      end
    end
    table.sort(all, function(a: Listed, b: Listed): boolean return a.name < b.name end)
    for _, e in ipairs(all) do
      local version = e.manifest and e.manifest.version
      if e.waits then
        head(e.name, version, "waits for its first use", "Title")
      elseif e.ok then
        head(
          e.name,
          version,
          "loaded " .. (e.loaded_by == "at start" and "at start" or "by " .. tostring(e.loaded_by)),
          "Title"
        )
      else
        head(e.name, version, "FAILED: " .. tostring(e.error), "Error")
      end
      if e.manifest and e.manifest.description then
        lines[#lines + 1] = "  " .. e.manifest.description
      end
      group_rows("folder", {e.path})
      if e.waits then
        group_rows("loads on", paw.ext.lazy.describe(e.name))
      else
        for _, group in ipairs(paw.ext.provides(e.name)) do
          group_rows(group.title, group.items)
        end
      end
    end
    if #lines == 0 then
      lines[1] = "No extensions loaded. They live in " .. api.env().config_dir .. "/extensions"
    end
    paw.ui.page("Extensions", lines)
  end,
  {
    desc = "List the extensions: those loaded, with what loaded each and what it registered, and those that wait for their first use",
  }
)

for _, name in ipairs({"open", "edit", "new", "example"}) do
  paw.project.allow_discard(name)
end

for alias, target in pairs(
  {w = "write", ["w!"] = "write!", e = "edit", q = "quit", ["q!"] = "quit!", u = "undo"} as {string: string}
) do
  command.alias(alias, target)
end

--- The part of `paw.state` (paw/init.tl, kept by the kernel) that the command line keeps.
local record PawState
  last_cmdline: string
end

--- What `:cmdline` gets when a key runs it: the mode of the key.
local record CmdlineContext is contracts.CommandContext
  mode: string
end

command(
  "cmdline",
  function(ctx: CmdlineContext)
    -- From a selection, the command is for it, as `:` in Vim's visual mode.
    local from_visual = ctx.mode == "x" and paw.selection.extent() ~= nil
    if from_visual then
      keymap.set_mode("n")
    end
    paw.ui.input(
      {
        prompt = ":",
        text = ctx.args.text and tostring(ctx.args.text) or (from_visual and "'<,'>" or nil),
        history = "cmdline",
        -- Command names, then what each command says its arguments are.
        complete = function(text: string): {string | paw.command.Entry} return paw.commands.complete(text) end,
        -- A typed path: the kernel puts its candidates in the prompt.
        fill = function(text: string) return paw.commands.complete_prompt(text) end,
        -- What the line would act on, shown as it is typed: paw/ex.tl.
        preview = function(text: string): string, string return paw.ex.preview(text) end,
        still = true,
        ex = not paw.ex.own_addresses(),
      },
      function(line: string)
        -- A number alone is a bar to go to, as it is a line in an editor.
        if line:match("^%s*%d+%s*$") then
          paw.commands.run("cursor.bar", {tonumber(line)} as contracts.CommandArgs)
          paw.ex.follow("time")
          return
        end
        if line:match("^%s*%d+%.%d[%d.]*%s*$") or line:match("^%s*[+-][%d./]+t?m?s?%s*$") then
          paw.commands.run("cursor.place", {line} as contracts.CommandArgs)
          paw.ex.follow("time")
          return
        end
        if line:match("%S") then
          -- The trail of the log: each command line typed.
          api.log(":" .. line)
          (paw.state as PawState).last_cmdline = line
          paw.commands.used(line:match("^%s*:?(%S+)"))
        end
        -- What the line changes is one undo step, named by the line, not by
        -- the `:` that opened it.
        api.undo_label(nil)
        api.undo_label(":" .. line:match("^%s*:?(.-)%s*$"))
        paw.commands.exec(line)
      end
    )
  end,
  {desc = "Type a command", key = ":", mode = {"n", "x"}, opens = true}
)

--- The command line, a save and a quit run while the Lua heap is over its
--- cap, in its reserve (`paw.limit.reserve`).
for _, name in ipairs({"cmdline", "write", "write!", "wall", "wall!", "quit", "quit!"}) do
  paw.limit.reserve(paw.commands.get(name).run)
end
