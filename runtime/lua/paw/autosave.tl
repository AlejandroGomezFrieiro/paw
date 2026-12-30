--- @internal
--- Safety copies. Plugins run inside this program, and one that crashes
--- takes the session with it, so every so often the project is written to
--- a file of its own, beside nothing the user saved. Each session writes
--- its own files (their names end in its session token: the process id
--- and random bits, as ids repeat after a reboot) and removes only those,
--- when the project is saved or closed with nothing unsaved. A copy
--- left behind by a session that ended badly is offered again at the next
--- start.
---
--- A copy that is opened again stays on the disk until the project is
--- saved or thrown away with `:q!`, so that a second crash before the next
--- copy loses nothing.
---
--- The kernel captures the project on the turn of the timer and writes the
--- copy in the background. It keeps the two copies before it
--- (`<name>.1.json`, `<name>.2.json`), and a list of the copies reads only
--- the note at the start of each file.
---
---   paw.opt.autosave = 60     -- seconds from a change to its copy; 0 turns them off
---   :recover                  -- list what was left behind, and open one
local api = require("paw.api")
local turn = require("paw.turn")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local messages = require("paw.messages")
local options = require("paw.options")
local timers = require("paw.timers")
local fs = require("paw.fs")
local left_out = require("paw.left_out")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")

--- What `:recover` lists: a copy, a backup or a take. `path` is the
--- project's file (nil when it was never saved), or the take's name.
--- `older` holds the older copies of the same session, newest first.
local record Choice
  file: string
  older: {string}
  path: string
  name: string
  time: number
  as_path: string
  take: boolean
  --- True for a copy older than the last save of its project file: the
  --- start does not offer it, and `:recover` lists it as older.
  stale: boolean
  --- True for the project in `file` without its parts that cannot be read.
  without: boolean
end

--- A file that can stand in for a project that does not open.
local record Alternative
  file: string
  path: string
  kind: string
  time: number
  as_path: string
end

--- An orphaned take in the `media` folder of the project.
local record Take
  file: string
  name: string
end

--- A line of the picker of `:recover`.
local record Item
  text: string
  file: string
  older: {string}
  as_path: string
  take: boolean
  offline: boolean
  without: boolean
end

--- A project that would not open, and what can replace it.
local record Offered
  path: string
  --- The name of the project, for a message: its folder or file.
  name: string
  --- The first line of the reason.
  error: string
  list: {Alternative}
  --- The parts that cannot be read, when the rest of the project opens
  --- without them.
  broken: {types.LeftOut}
end

--- How `recover` opens a copy.
local record RecoverOptions
  as_path: string
  older: {string}
  plugins_offline: boolean
  offline: {integer}
  force: boolean
end

local record M
  type Choice = Choice
  type Alternative = Alternative
  type Take = Take
  type Offered = Offered

  --- Where the copies go.
  dir: string
  --- The project that would not open, while `:recover` offers its stand-ins.
  offered: Offered
  --- Set by `:q!` and by the window's "discard": the unsaved work is not wanted.
  discard: boolean
  --- Whether the process `pid` runs and, when `started` is given, started
  --- then: an id can belong to another process now. A test puts a fake in
  --- its place.
  alive: function(pid: integer, started?: integer): boolean
  --- Wait until the copies that the kernel writes are on the disk.
  wait: function()
end

local env = api.env()
M.dir = env.state_dir .. "/recovery"

local project_text = api.project_get as function(key: string): string
local project_edits = api.project_get as function(key: string): integer

local copied: integer
local timer: integer
local source: string
local refused = false

local function autosave_on(): boolean
  return (tonumber(options.opt.autosave) or 0) > 0
end

--- Whether a take records, or stopped and is not clips yet. A take can be
--- open and have nothing to lose: `api.project_backup_takes` tells that.
local function take_open(): boolean
  local state = api.transport_get()
  return state.take ~= nil or state.closing > 0
end

--- True when the next copy has work: the project has changes that no
--- copy holds, an open take recorded something that no copy holds, or the
--- last copy failed.
local function copy_due(): boolean
  local unsaved = paw.project.unsaved()
  local takes = api.project_backup_takes()
  if unsaved and project_edits("edits") ~= copied or takes.due then
    return true
  end
  return (unsaved or takes.held) and api.project_backup_failing()
end

--- The file this session's copy of the project goes in: one per project
--- file, or per session for a project that has no file yet. The name ends
--- in the session token, so two sessions never share a file.
function M.file(): string
  local path = project_text("path")
  if not path then
    return string.format("%s/untitled-%s.json", M.dir, env.session)
  end
  local hash = 5381
  for i = 1, #path do
    hash = (hash * 33 + path:byte(i)) % 4294967296
  end
  local name = path:match("([^/]+)%.[^./]*$") or path:match("([^/]+)$") or "project"
  return string.format("%s/%s-%08x-%s.json", M.dir, (name:gsub("[^%w%-_]", "_")), hash, env.session)
end

--- Write a copy now, if the project changed or an open take recorded
--- something after the last copy, or the last copy failed (or with `force`, as when a take starts). Returns the
--- file, or nil.
function M.copy(force?: boolean): string
  if not force and not copy_due() then
    return nil
  end
  -- Something being tried in a picker is not work to keep: the next copy has it if it stays.
  if not force and api.trial_active() then
    return nil
  end
  local p = api.project_get()
  local file = M.file()
  local queued = api.project_backup_queue(
    file, {path = p.path, name = p.name, time = os.time(), pid = env.pid, session = env.session, started = env.started}
  )
  if not queued.queued then
    if not refused then
      paw.notify("a safety copy of another session is in the way, so none is written: " .. file, "error")
    end
    refused = true
    return nil
  end
  copied = p.edits
  return file
end

function M.wait()
  api.project_backup_wait()
end

local function forget_own()
  api.project_backup_forget()
end

local function retire_source()
  if source then
    api.project_backup_remove(source)
  end
  source = nil
end

function M.alive(pid: integer, started?: integer): boolean
  local now = api.process_started(pid)
  return now ~= nil and (started == nil or now == started)
end

--- Whether a session that ended wrote the copy of `note`: not this
--- session, and not one that still runs. A copy with this process id and
--- another token is of a session before a reboot.
local function ended(note: types.RecoveryNote): boolean
  if note.pid == nil or note.session == env.session then
    return false
  end
  return note.pid == env.pid or not M.alive(note.pid, note.started)
end

--- Whether the open project was recovered from a copy of the group of
--- `copy`.
local function is_source(copy: types.SafetyCopy): boolean
  if copy.file == source then
    return true
  end
  for _, older in ipairs(copy.older) do
    if older == source then
      return true
    end
  end
  return false
end

--- True when the project file `path` was saved after `time` (seconds
--- since 1970): a copy of that time holds older work than the file.
local function saved_after(path: string, time: number): boolean
  local stat = path and api.fs_stat(path)
  return stat ~= nil and stat.mtime ~= nil and time ~= nil and math.floor(stat.mtime) > time
end

--- The copies left by sessions that are gone, newest first: the newest
--- copy of each session. The copies of the project that is open now are
--- not among them.
function M.left_behind(): {Choice}
  local out: {Choice} = {}
  for _, copy in ipairs(api.project_backup_list(M.dir).copies) do
    local note = copy.note
    if not is_source(copy) and ended(note) then
      out[#out + 1] = {
        file = copy.file,
        older = copy.older,
        time = note.time or 0,
        path = note.path,
        name = note.name or (copy.file:match("([^/]+)$")),
        stale = saved_after(note.path, note.time),
      }
    end
  end
  table.sort(
    out,
    function(a: Choice, b: Choice): boolean
      if a.time ~= b.time then
        return a.time > b.time
      end
      return a.file < b.file
    end
  )
  return out
end

--- The safety copy that the open project was recovered from, which paw
--- keeps until the project is saved or thrown away. Nil if there is none.
function M.source(): string
  return source
end

--- Open a copy that a session left, as the project that it is a copy of.
--- `opts.as_path` opens it under that file name (a `.bak`, which paw keeps).
--- `opts.plugins_offline` opens it with all plugins offline, if a plugin
--- possibly stopped the session. When the copy does not open, the copies
--- in `opts.older` are tried in turn, and paw says which one opened. The
--- copy stays on the disk until the project is saved or thrown away.
function M.recover(file: string, opts?: RecoverOptions)
  opts = opts or {}
  if not paw.project.guard("recover", opts.force) then
    return
  end
  local open = {as_path = opts.as_path, plugins_offline = opts.plugins_offline, offline = opts.offline}
  local ok, note = pcall(api.project_recover, file, open) as (boolean, types.RecoveryNote)
  local opened = file
  local failed = (not ok) and tostring(note) or nil
  for _, older in ipairs(opts.older or {}) do
    if ok then
      break
    end
    ok, note = pcall(api.project_recover, older, open) as (boolean, types.RecoveryNote)
    opened = older
  end
  if not ok then
    error(failed, 0)
  end
  turn.flush()
  copied = nil
  M.offered = nil
  source = not opts.as_path and ended(note) and opened or nil
  local what = project_text("path") or "an unsaved project"
  if opened ~= file then
    paw.notify(
      string.format(
        "the newest safety copy of %s cannot be opened (%s); the one before it is open: save it to keep it",
        what,
        (failed:gsub("^[^:]*:%d+: ", ""))
      ),
      "warn"
    )
    return
  end
  paw.notify("recovered " .. what .. ": save it to keep it")
end

--- Open the file `path`, which ends in `.json`. paw keeps a project as a
--- folder, so the folder of the same name without `.json` opens through
--- `open` when it is a project. Else the file opens as a copy of a
--- project, as `:recover` opens one, and paw says why when it cannot.
function M.open_json(path: string, open: function(folder: string))
  local folder = path:gsub("%.[jJ][sS][oO][nN]$", "")
  if paw.project.is_folder(folder) then
    open(folder)
    return
  end
  local ok, err = pcall(M.recover, path) as (boolean, string)
  if not ok then
    paw.notify("could not open " .. path .. ": " .. messages.reason(err), "error")
  end
end

local function readable(file: string): boolean
  local handle = io.open(file)
  if handle then
    handle:close()
  end
  return handle ~= nil
end

--- The files that can replace the project file `path` when paw cannot open
--- it. These are its newest safety copy and its `.bak` (the file before
--- the last save), in that order.
function M.alternatives(path: string): {Alternative}
  local out: {Alternative} = {}
  if paw.project.is_folder(path) or (paw.files and paw.files.is_dir(path)) then
    path = paw.files.path(fs.project_folder(tostring(path))) .. "/project.toml"
  end
  for _, copy in ipairs(api.project_backup_list(M.dir).copies) do
    local time, file = copy.note.time or 0, copy.file
    if
      copy.note.path == path and (not out[1] or time > out[1].time or (time == out[1].time and file < out[1].file))
    then
      out[1] = {file = file, path = path, kind = "safety copy", time = time}
    end
  end
  if readable(path .. ".bak") then
    out[#out + 1] = {file = path .. ".bak", path = path, kind = "backup", as_path = path, time = 0}
  end
  return out
end

--- What `:recover` can open in place of the project that would not open:
--- `it without Cellos`, `its backup`.
function M.instead(offered: Offered): string
  local ways: {string} = {}
  if #offered.broken > 0 then
    ways[1] = "it without " .. left_out.names(offered.broken)
  end
  if #offered.list > 0 then
    ways[#ways + 1] = #offered.list == 1 and "its " .. offered.list[1].kind or "its backup or safety copy"
  end
  return table.concat(ways, ", or ")
end

--- Offer what can stand in for a project that would not open, if there is
--- anything: the project without its parts that cannot be read, then its
--- copies. `:recover` lists them first. Returns how many there are.
function M.offer(path: string, err: string): integer
  local alternatives = M.alternatives(path)
  local broken = api.project_broken_parts(path)
  if #alternatives == 0 and #broken == 0 then
    return 0
  end
  local name = (path:gsub("/+$", ""):gsub("/project%.toml$", ""):match("[^/]+$")) or path
  M.offered = {path = path, name = name, error = err, list = alternatives, broken = broken}
  -- What can be done first: the reason is long, and a narrow line cuts it.
  paw.notify(
    string.format("%s will not open; `:recover` opens %s instead (%s)", name, M.instead(M.offered), err), "error"
  )
  return #alternatives + (#broken > 0 and 1 or 0)
end

--- Open the project that would not open without its parts that cannot be
--- read. False when no such project is offered.
function M.open_without(opts?: RecoverOptions): boolean
  local offered = M.offered
  if not offered or #offered.broken == 0 then
    return false
  end
  opts = opts or {}
  if paw.project.guard("recover", opts.force) then
    paw.project.load(offered.path, {without_broken = true, plugins_offline = opts.plugins_offline})
  end
  return true
end

local type Load = function(path: string, opts?: types.OpenOptions)

-- Opening a project that fails to parse names what can be opened instead,
-- however it is opened (`paw.project.load`, `paw.open`, `:edit`).
local function guarded(open: Load): Load
  return function(path: string, opts?: types.OpenOptions)
    local ok, err = pcall(open, path, opts) as (boolean, string)
    if ok then
      M.offered = nil
      return
    end
    local reason = messages.reason(err)
    if M.offer(tostring(path), reason:match("^[^\n]*")) > 0 then
      error(reason .. "\n(`:recover` opens " .. M.instead(M.offered) .. ")", 0)
    end
    error(reason, 0)
  end
end
rawset(paw.project as {string: Load}, "load", guarded(paw.project.load))
api.project_load = guarded(api.project_load)

--- Wait `paw.opt.autosave` seconds for the next copy, when a copy is due
--- and none waits. While a take is open, a timer always waits: what is
--- played sends no event. Else no timer waits while the copies are
--- current, so a project with no change costs no turn.
local function arm()
  if timer or not autosave_on() or not (take_open() or copy_due()) then
    return
  end
  timer = timers.defer(
    function() timer = nil; messages.try(M.copy); arm() end, (tonumber(options.opt.autosave) or 0) * 1000
  )
end

local function restart()
  if timer then
    timers.cancel(timer)
  end
  timer = nil
  arm()
end

events.on(options.changed, function() restart() end, {names = {"autosave"}})
events.on(kernel.changes, function() arm() end)

--- The takes of `takes` that no clip of the project uses, each name once.
local function unused(takes: {Take}): {Take}
  local seen: {string: boolean} = {}
  for _, id in ipairs(api.part_list({all = true})) do
    for _, clip in ipairs(api.part_get(id).clips) do
      local file = api.clip_get(clip).file
      if file then
        seen[file:match("([^/]+)$")] = true
      end
    end
  end
  local out: {Take} = {}
  for _, take in ipairs(takes) do
    if not seen[take.name] then
      seen[take.name] = true
      out[#out + 1] = take
    end
  end
  return out
end

--- Recorded takes in the `media` directory of the project at `path`,
--- written after the last save of the project.
local function newer_takes(path: string): {Take}
  local parent = path:match("^(.*)/[^/]*$") or "."
  local dir = parent .. "/media"
  local saved = 0.0
  for _, entry in ipairs(api.read_dir(parent)) do
    if parent .. "/" .. entry.name == path then
      saved = entry.mtime or 0
    end
  end
  local out: {Take} = {}
  for _, entry in ipairs(api.read_dir(dir)) do
    if not entry.is_dir and entry.name:match("%-take%d+[%-%d]*%.wav$") and (entry.mtime or 0) > saved then
      out[#out + 1] = {file = dir .. "/" .. entry.name, name = entry.name}
    end
  end
  out = unused(out)
  if #out == 0 then
    return out
  end
  -- Projects that share the directory share `media`: a take another one
  -- uses is that one's.
  local others: {string} = {}
  for _, entry in ipairs(api.read_dir(parent)) do
    local file = parent .. "/" .. entry.name
    if not entry.is_dir and file ~= path and entry.name:match("%.json$") then
      others[#others + 1] = fs.read(file)
    end
  end
  local kept: {Take} = {}
  for _, take in ipairs(out) do
    local elsewhere = false
    for _, text in ipairs(others) do
      if text and text:find(take.name, 1, true) then
        elsewhere = true
        break
      end
    end
    if not elsewhere then
      kept[#kept + 1] = take
    end
  end
  return kept
end

--- Recorded takes that no clip uses: those that the safety copy of the
--- project names and that could not become clips, and those that a session
--- which stopped during or after a take, without a save, left in the
--- `media` directory of a saved project. A take that you undid before a
--- save is not one of them.
function M.orphan_takes(): {Take}
  local takes: {Take} = {}
  for _, file in ipairs(api.project_takes_left()) do
    if api.fs_stat(file) then
      takes[#takes + 1] = {file = file, name = file:match("([^/]+)$")}
    end
  end
  local path = project_text("path")
  for _, take in ipairs(path and newer_takes(path) or {}) do
    takes[#takes + 1] = take
  end
  return unused(takes)
end

--- A saved project needs no copy: this session's copies go, and so does
--- the copy that the project was recovered from. A take that is open is not
--- in the saved project, so a new copy holds it at once.
local function saved()
  forget_own()
  retire_source()
  copied = project_edits("edits")
  if autosave_on() and api.project_backup_takes().held then
    messages.try(M.copy, true)
  end
end
events.on(kernel.project_saved, saved)

--- A project that another replaced needs no copy either. The copy that it
--- was recovered from stays, and is offered again at the next start. A
--- project that would not open is not offered once another one opens.
local function loaded()
  forget_own()
  copied, source = nil, nil
  M.offered = nil
  arm()
  local takes = M.orphan_takes()
  if #takes > 0 then
    paw.notify(
      string.format(
        "%d recorded take%s%s %s not in the project: `:recover` to bring %s in",
        #takes,
        #takes == 1 and "" or "s",
        project_text("path") and " in media/" or "",
        #takes == 1 and "is" or "are",
        #takes == 1 and "it" or "them"
      ),
      "warn"
    )
  end
end
events.on(kernel.project_loaded, loaded)

--- The files of a take are in a safety copy from the moment it begins, and
--- the notes from the next copy after they are played. A disk that will
--- soon be full is mentioned before it is.
local function recording(e: kernel.Record)
  if autosave_on() and e.files and #e.files > 0 then
    messages.try(M.copy, true)
  end
  arm()
  local rate = tonumber(e.bytes_per_second) or 0
  if rate > 0 and e.free then
    local minutes = e.free / rate / 60
    if minutes < (tonumber(options.opt.record_warn_minutes) or 30) then
      paw.notify(
        string.format(
          "the disk has room for %d minute%s of recording (%.1f GB free)",
          math.floor(minutes),
          math.floor(minutes) == 1 and "" or "s",
          e.free / 1e9
        ),
        "warn"
      )
    end
  end
end
events.on(kernel.transport_record, recording)

--- A copy that could not be written leaves the copies before it as they
--- were. The kernel sends the failure once, until a copy is written again.
local function failed(e: kernel.SafetyCopyFailed)
  paw.notify("the safety copy was not written, and the copy before it is kept: " .. e.error, "error")
  arm()
end
events.on(kernel.safety_copy_failed, failed)

--- At the end of the session: `:q!` throws the copies away, and so does a
--- project with nothing unsaved and no open take that recorded something. A
--- session that ends with unsaved work in another way, such as its window
--- being closed, keeps the latest copy.
local function exiting()
  if M.discard then
    forget_own()
    retire_source()
  elseif not paw.project.unsaved() and not api.project_backup_takes().held then
    forget_own()
  elseif autosave_on() then
    messages.try(M.copy)
  end
  M.wait()
end
events.on(events.exit, exiting)

--- The name of a part, or `Part/Lane`, as a message has it. When another
--- part of `owners` has the same, the number of the part tells them apart,
--- with its subproject for a part in one.
local function called(owner: types.TakeOwner, owners: {types.TakeOwner}): string
  local label = owner.lane_label or owner.name
  for _, other in ipairs(owners) do
    if other.part ~= owner.part and (other.lane_label or other.name) == label then
      local of = owner.subproject and string.format(" of the subproject %s", owner.subproject) or ""
      return string.format("“%s” (part %d%s)", label, owner.number, of)
    end
  end
  return string.format("“%s”", label)
end

--- What the message of an import says of the part that got the take.
--- `owners` are who can have recorded the file, and `made` is the name of
--- the part that got it when there is none.
local function taken_by(owners: {types.TakeOwner}, made: string): string
  local first = owners[1]
  if not first then
    return string.format("on the new part “%s”, because no part now gives this file name", made)
  end
  local on = string.format("on %s %s", first.lane_label and "lane" or "part", called(first, owners))
  if #owners == 1 then
    return on
  end
  local names: {string} = {}
  local seen: {integer: boolean} = {}
  local many = "parts"
  for i, owner in ipairs(owners) do
    names[i] = called(owner, owners)
    if seen[owner.part] then
      many = "lanes"
    end
    seen[owner.part] = true
  end
  return string.format("%s, one of %d %s that give this file name (%s)", on, #owners, many, table.concat(names, ", "))
end

--- Import an orphaned take. It goes to the first of those that the kernel
--- says the name of the file is from, which is a lane when one gives the
--- name. It goes on a new part when there is none. A take file
--- does not hold the beat where it began, so it goes at beat 0.
function M.import_take(file: string): objects.Clip
  local name = file:match("([^/]+)$")
  local owners = api.project_take_owners(name)
  local owner = owners[1]
  local clip = paw.import_audio(file, {start = 0, part = owner and owner.part, lane = owner and owner.lane})
  paw.notify(
    string.format(
      "imported the take %s: %.1f beats %s. It is at the start of the %s, because paw does not know where it began",
      name,
      clip.length,
      taken_by(owners, clip:part().name),
      owner and owner.subproject and "subproject" or "song"
    )
  )
  return clip
end

--- Everything `:recover` offers: the stand-ins for a project that would not
--- open, then the copies left by sessions that ended badly, then the takes.
function M.choices(): {Choice}
  local list: {Choice} = {}
  local offered = M.offered and M.offered.list or {}
  if M.offered and #M.offered.broken > 0 then
    list[1] = {
      file = M.offered.path,
      without = true,
      time = 0,
      path = M.offered.path,
      name = "the project without " .. left_out.names(M.offered.broken),
    }
  end
  for _, item in ipairs(offered) do
    list[#list + 1] = {
      file = item.file,
      as_path = item.as_path,
      time = item.time,
      path = item.path,
      name = item.kind == "backup" and "backup (before the last save)" or "safety copy",
    }
  end
  for _, item in ipairs(M.left_behind()) do
    if not (offered[1] and item.file == offered[1].file) then
      list[#list + 1] = item
    end
  end
  for _, item in ipairs(M.orphan_takes()) do
    list[#list + 1] = {file = item.file, take = true, time = 0, name = "take not in the project", path = item.name}
  end
  return list
end

--- The lines of the picker for `list`: each copy and each take once.
local function items_of(list: {Choice}): {Item}
  local items: {Item} = {}
  for i, item in ipairs(list) do
    local where = "(never saved)"
    if item.path then
      local shown = item.take and item.path or fs.project_folder(item.path)
      where = (shown:match("[^/]+$") or shown) .. "  (" .. (shown:match("^(.*)/[^/]*$") or ".") .. ")"
    end
    local text = string.format(
      "%d  %s%s  %s%s",
      i,
      item.time > 0 and (os.date("%Y-%m-%d %H:%M", math.floor(item.time)) .. "  ") or "",
      item.name,
      where,
      item.stale and "  (older than the saved project)" or ""
    )
    items[#items + 1] = {
      text = text,
      file = item.file,
      older = item.older,
      as_path = item.as_path,
      take = item.take,
      without = item.without,
    }
  end
  return items
end

local function choose(item: Item, force: boolean)
  if item.take then
    M.import_take(item.file)
    return
  end
  if item.without then
    M.open_without({plugins_offline = item.offline or false, force = force})
    return
  end
  M.recover(
    item.file, {as_path = item.as_path, older = item.older, plugins_offline = item.offline or false, force = force}
  )
end

--- Show `list` to choose from: in the picker, or on a page without it.
--- Esc closes the picker and leaves each file where it is.
local function show(list: {Choice}, force: boolean)
  local items = items_of(list)
  if paw.pick then
    paw.pick(
      {
        title = "Recover",
        items = items,
        on_choose = function(item: Item) choose(item, force) end,
        actions = {
          ["<C-o>"] = {
            desc = "open with the plugins offline",
            fn = function(item: Item)
              if item then
                item.offline = not item.take
                choose(item, force)
              end
            end,
          },
        },
      }
    )
    return
  end
  local lines = {
    "Unsaved work and takes that can be brought back. `:recover 1` opens the first, `:recover 1 offline` with every plugin offline.",
    "",
  }
  for i, item in ipairs(items) do
    lines[i + 2] = item.text
  end
  paw.ui.page("Recover", lines)
end

paw.command(
  "recover",
  function(ctx: contracts.CommandContext)
    local force = paw.project.discarding()
    local list = M.choices()
    if #list == 0 then
      paw.notify("nothing was left behind to recover")
      return
    end
    local which = tonumber(ctx.args[1])
    if not which then
      show(list, force)
      return
    end
    local item = list[math.floor(which)]
    if not item then
      paw.notify("there are " .. #list .. " to choose from", "warn")
      return
    end
    if item.take then
      M.import_take(item.file)
      return
    end
    if item.without then
      M.open_without({plugins_offline = ctx.args[2] == "offline", force = force})
      return
    end
    M.recover(
      item.file, {as_path = item.as_path, older = item.older, plugins_offline = ctx.args[2] == "offline", force = force}
    )
  end,
  {
    desc = "Open a project that a session which ended badly left unsaved: `recover`, `recover 1`, `recover 1 offline` (plugins offline)",
  }
)
paw.project.allow_discard("recover")

--- Offer the copies that sessions which ended badly left: a message with
--- the newest and, with `pick`, the picker of them. A copy older than the
--- last save of its project is not offered: `:recover` still lists it.
--- Says how many copies cannot be read, and keeps them. Returns how many
--- can be offered.
function M.ask(pick: boolean): integer
  local broken = api.project_backup_list(M.dir).broken
  if #broken > 0 then
    local count = #broken == 1 and "1 safety copy cannot be read"
      or string.format("%d safety copies cannot be read", #broken)
    paw.notify(count .. ": " .. M.dir, "warn")
  end
  local list: {Choice} = {}
  for _, item in ipairs(M.left_behind()) do
    if not item.stale then
      list[#list + 1] = item
    end
  end
  if #list == 0 then
    return 0
  end
  local newest = list[1]
  paw.notify(
    string.format(
      "%s, %s, was left unsaved by a session that ended badly%s: `:recover` opens it",
      newest.name,
      os.date("%Y-%m-%d %H:%M", math.floor(newest.time)),
      #list > 1 and string.format(" (and %d more)", #list - 1) or ""
    ),
    "warn"
  )
  if pick then
    show(list, false)
  end
  return #list
end

events.on(
  events.startup,
  function()
    restart()
    if autosave_on() then
      M.ask(env.terminal)
    end
  end
)

return M
