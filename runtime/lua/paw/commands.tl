-- Commands: everything a user can do has a name. Key mappings, the command
-- line and the RPC socket all run commands by that name.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local events = require("paw.events")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local options = require("paw.options")
local util = require("paw.util")
local registry = require("paw.registry")
local command_registry = require("paw.command")

-- The command registry and its types are in paw/command.tl, a lower
-- module. This module runs the commands and completes command lines.
local type Arg = command_registry.Arg
local type Args = command_registry.Args
local type Range = command_registry.Range
local type Context = command_registry.Context
local type Result = command_registry.Result
local type Item = command_registry.Item
local type Info = command_registry.Info
local type Candidate = contracts.CompleteCandidate

--- What a function of `complete` gives: candidates, and `ranked = true`
--- when they are in their order already.
local record Candidates is {string | Candidate}
  ranked: boolean
end

local type Completer = command_registry.Completer
local type CompleteFn = contracts.CompleteFn
local type Spec = command_registry.Spec
local type Options = command_registry.Options

local type Entry = command_registry.Entry

local record M
  type Arg = Arg
  type Args = Args
  type Range = Range
  type Context = Context
  type Result = Result
  type Item = Item
  type Info = Info
  type Candidate = Candidate
  type Candidates = Candidates
  type Spec = Spec
  type Options = Options
  type Entry = Entry
  type Completer = Completer

  --- The commands by name, with the extension that defined each one.
  --- `paw.command` and `alias` put one, and `specs:remove(name)` takes
  --- one away.
  specs: registry.Registry<Spec>
  --- The functions of the command registry (paw/command.tl), here too.
  define: function<C is Context>(name: string, run: function(C): (Result), opts?: Options)
  alias: function(alias: string, target: string)
  get: function(name: string): Spec
  list: function(): {Spec}
  owner: function(): string
  line_handlers: {function(string, Context): boolean}
  --- The completers by name, with the extension that added each one.
  --- `paw.commands.completers:put(name, fn)` adds one.
  completers: registry.Registry<Completer>
end

local type ExModule = require("paw.ex")
--- The payload of `command.pre` and `command.post`.
local record Ran
  name: string
  command: string
  args: Args
end
local command_pre: events.Event<Ran> = events.event("command.pre")
local command_post: events.Event<Ran> = events.event("command.post")
--- The part of `paw.state` (paw/init.tl, kept by the kernel) that this module keeps.
local record State
  command_uses: {string: integer}
end
local function kept_state(): State
  return paw.state as State
end
-- paw/ui.tl names this module's types (through paw/layout.tl), so this
-- one declares only the part of it that it reads.

M.specs = command_registry.specs
local specs = M.specs

--- The last command that can be adjusted, as it ran: what `adjust` runs
--- again. `before` is the undo state that it started from.
local record Adjustable
  name: string
  args: Args
  ctx: Context
  before: integer
  line: string
  about: string
end
local last: Adjustable
local about: string -- what the command that runs says it worked on
local running = 0 -- how many commands run inside each other
local unadjustable = false -- the command that runs says that this run has no parameters

M.define = command_registry.define
M.owner = command_registry.owner

--- What an undo step made by a command is called: its `label`, or the
--- start of its description, before any example or alternative.
function M.label(spec: Spec): string
  if spec.label then
    return spec.label
  end
  local text = spec.desc or ""
  text = text:match("^[^\n]*"):gsub(":? `.*$", ""):gsub(":.*$", ""):gsub(";.*$", ""):gsub(", or .*$", "")
  text = text:gsub("%s+$", "")
  return text ~= "" and text or spec.name
end

M.alias = command_registry.alias
M.get = command_registry.get

--- Count a use of a command selected by name (typed, or selected in a
--- picker). Pickers then show the commands used most first. paw keeps the
--- count in `paw.state`.
function M.used(name: string)
  local spec = specs:get(name)
  name = spec and spec.alias_of or name
  if not specs:get(name) then
    return
  end
  local state = kept_state()
  local uses = state.command_uses or {}
  uses[name] = math.min((uses[name] or 0) + 1, 1000)
  state.command_uses = uses
end

--- The number of times that `used` counted a command.
function M.uses(name: string): integer
  local uses = kept_state().command_uses
  return uses and uses[name] or 0
end

M.list = command_registry.list

--- What a bare extension name (`:notation`) stands for: its `.open` or
--- `.show` command, where it has one.
function M.main(name: string): Spec
  for _, main in ipairs({".open", ".show"}) do
    if specs:get(name .. main) then
      return specs:get(name .. main)
    end
  end
end

--- What to say about a name that is no command: the commands that start
--- with it, if there are any.
function M.unknown(name: string): string
  name = tostring(name)
  local ext = paw.ext
  local stem = name:match("^[^.]+")
  if ext and stem and not ext.loaded[stem] then
    for _, bundled in ipairs(ext.bundled()) do
      if bundled == stem then
        return stem
          .. " is a bundled extension that isn't loaded: `:ext.load "
          .. stem
          .. "` loads it now, `paw.ext.use` in init.lua keeps it"
      end
    end
  end
  local near: {string} = {}
  for _, other in ipairs(M.list()) do
    if #near < 5 and #name >= 2 and other.name:sub(1, #name) == name then
      near[#near + 1] = ":" .. other.name
    end
  end
  return "no command `"
    .. name
    .. "`"
    .. (
      #near > 0 and ": did you mean " .. table.concat(near, ", ") .. "?"
      or ": `" .. (paw.keymap.hint_key("<leader>f:") as string) .. "` or `:` and <Tab> find one"
    )
end

--- Give `c` what `needs` asks for: the part at the cursor, and the clip
--- of `c.clip_id` or at the cursor, of a kind that can do `needs.clip`
--- when it is a word. Gives the message that says what is missing, or nil.
local function supply(needs: contracts.CommandNeeds, c: Context): string
  if needs.part then
    c.part = paw.cursor.part()
    if not c.part then
      return "no part selected"
    end
  end
  if needs.clip then
    c.clip = c.clip_id and paw.clip(c.clip_id) or paw.cursor.clip()
    if not c.clip then
      return "no clip under the cursor"
    end
    local word = needs.clip
    if word is string and not paw.clip_kinds.can(c.clip.kind, word) then
      return paw.clip_kinds.refusal(word)
    end
  end
end

--- Run a command. `args` is a table of arguments. `ctx` adds fields such as `count`.
--- A command that needs what is not there (`opts.needs`) does not run,
--- and the message says what is missing.
function M.run<C is Context>(name: string, args?: Args, ctx?: C): Result
  local spec = specs:get(name)
  if not spec and name is string then
    spec = M.main(name)
    if spec then
      name = spec.name
    end
  end
  if not spec then
    error(M.unknown(name), 0)
  end
  local c: Context = ctx or {}
  c.args, c.name = args or {}, name
  -- Names the undo step this command makes, as its description says it;
  -- the outermost command (or the key that ran it) wins.
  api.undo_label(M.label(spec))
  -- `name` is what was typed, which may be an alias; `command` is the
  -- command it stands for, which is what a listener usually cares about.
  local command = spec.alias_of or name
  -- An outermost command that can be adjusted remembers where it started,
  -- if nothing else changed the project in this turn before it.
  local before: integer
  if running == 0 and spec.adjust then
    about = nil
    unadjustable = false
    if not api.undo_pending() then
      before = api.undo_current()
    end
  end
  local refused = paw.limit.refused(spec.run as function)
  if refused then
    error(refused, 0)
  end
  local missing = spec.needs and supply(spec.needs, c)
  if missing then
    paw.notify(missing, "warn")
    return nil
  end
  events.emit(command_pre, {name = name, command = command, args = c.args})
  running = running + 1
  local ok, result = pcall(paw.limit.named, "the command `" .. name .. "`", spec.run, c) as (boolean, Result)
  running = running - 1
  if not ok then
    error(result, 0)
  end
  if before and api.undo_pending() and not unadjustable then
    last = {
      name = name,
      args = util.merge(c.args as {string: Arg}, {}) as Args,
      ctx = c,
      before = before,
      line = c.line,
      about = about,
    }
  end
  events.emit(command_post, {name = name, command = command, args = c.args})
  return result
end

local function convert(text: string): Arg
  if text == "true" then
    return true
  end
  if text == "false" then
    return false
  end
  return tonumber(text) or text
end

--- Split a command line into a name and arguments:
---   `part.add Bass volume=-6` -> "part.add", { "Bass", volume = -6 }
--- Quotes keep spaces together: `part.add "Lead Guitar"`, `name="Lead Guitar"`.
function M.parse(line: string): string, Args
  local name, rest = line:match("^%s*(%S+)%s*(.-)%s*$")
  if not name then
    return nil
  end
  local spec = specs:get(name)
  if spec and spec.raw then
    return name, {rest}
  end
  local args: Args = {}
  for _, word in ipairs(api.ex_words(rest)) do
    local value: Arg = word.value
    if not word.quoted then
      value = convert(word.value)
    end
    if word.key then
      args[word.key] = value
    else
      args[#args + 1] = value
    end
  end
  return name, args
end

--- The warning for a word of `args` that the command of `spec` does not
--- read, by its `args`, or nil. A command with no `args` reads any word.
function M.stray(spec: Spec, args: Args): string
  if not spec.args or spec.raw then
    return nil
  end
  local named: {string: boolean} = {}
  local positional, more = 0, false
  for word in spec.args:gsub("[%[%]]", " "):gmatch("%S+") do
    local key = word:match("^([%a_][%w_]*)=")
    if key then
      named[key] = true
    elseif word == "..." then
      more = true
    else
      positional = positional + 1
    end
  end
  local stray: {string} = {}
  for i = positional + 1, more and 0 or #args do
    stray[#stray + 1] = tostring(args[i])
  end
  for key, value in pairs(args as {string: Arg}) do
    if type(key) == "string" and not named[key] then
      stray[#stray + 1] = key .. "=" .. tostring(value)
    end
  end
  if #stray == 0 then
    return nil
  end
  table.sort(stray)
  return string.format(
    "%s does not read %s: it takes %s; nothing changed", spec.name, table.concat(stray, " "), spec.args
  )
end

-- Adjusting ---------------------------------------------------------------------
--
-- A command lists in `adjust` the parameters that the user can change after
-- it ran (`paw.command("quantize", fn, { adjust = { { name = "grid" } } })`).
-- `:adjust grid=1/8` then runs the last such command again with them: paw
-- puts the project back as it was before the command, runs the command with
-- its first parameters and the new ones, and the result takes the place of
-- the command's undo step.

--- The parameters that a command's arguments hold: the named ones, and the
--- positional ones by the order of the command's `adjust`. A command with
--- `raw` gets its text (`text`), which holds the same words.
local function read_params(spec: Spec, args: Args, text?: boolean): {string: Arg}
  local out: {string: Arg} = {}
  local names = spec.adjust or {}
  local n = 0
  local function positional(value: Arg)
    n = n + 1
    if names[n] then
      out[names[n].name] = value
    end
  end
  if text then
    for word in tostring(args[1] or ""):gmatch("%S+") do
      local key, value = word:match("^([%a_][%w_]*)=(.*)$")
      if key then
        out[key] = convert(value)
      else
        positional(convert(word))
      end
    end
  else
    for i = 1, #args do
      positional(args[i])
    end
    for key, value in pairs(args as {string: Arg}) do
      if type(key) == "string" then
        out[key] = value
      end
    end
  end
  return out
end

--- The arguments that make `params` again: as `name=value` in the text of
--- a command with `raw`, else named.
local function write_params(spec: Spec, params: {string: Arg}): Args
  local args: Args = {}
  if spec.raw then
    local parts: {string} = {}
    for _, p in ipairs(spec.adjust) do
      if params[p.name] ~= nil then
        parts[#parts + 1] = p.name .. "=" .. tostring(params[p.name])
      end
    end
    args[1] = table.concat(parts, " ")
    return args
  end
  for key, value in pairs(params) do
    args[key] = value
  end
  return args
end

--- The parameters of the command that runs: what the user gave, by the
--- names that its `adjust` lists. A parameter not given is not in the table.
---   local p = paw.commands.params(ctx)  -- `:quantize 1/16 strength=50`: { grid = "1/16", strength = 50 }
function M.params(ctx: Context): {string: Arg}
  local spec = specs:get(ctx.name)
  if not spec then
    return {}
  end
  return read_params(spec, ctx.args, spec.raw)
end

--- The line that runs a command with arguments, as typed after `:`.
local function line_of(spec: Spec, name: string, args: Args, prefix: string): string
  local text: string
  if spec.raw then
    text = tostring(args[1] or "")
  else
    local parts: {string} = {}
    for _, p in ipairs(spec.adjust) do
      if args[p.name] ~= nil then
        parts[#parts + 1] = p.name .. "=" .. tostring(args[p.name])
      end
    end
    text = table.concat(parts, " ")
  end
  return prefix .. name .. (text ~= "" and " " .. text or "")
end

--- The reason why a value is not one that a parameter takes, or nil.
local function check_param(command: string, p: contracts.AdjustParam, value: Arg): string
  if not (p.min or p.max) then
    return nil
  end
  if not (value is number) then
    return string.format("`%s` of `%s` is a number, not `%s`", p.name, command, tostring(value))
  end
  if (p.min and value < p.min) or (p.max and value > p.max) then
    local limits = p.min and p.max and string.format("%g to %g", p.min, p.max)
      or (p.min and "at least " .. p.min or "at most " .. p.max)
    return string.format("`%s` of `%s` is %s, not %s", p.name, command, limits, tostring(value))
  end
  return nil
end

--- The line `adjust a=1 b=2` that holds the parameters of the last
--- command that can be adjusted, as they are now; nil when no command ran
--- that can be adjusted. `<leader>.` puts it on the command line.
function M.adjusting(): string
  local spec = last and specs:get(last.name)
  if not (last and spec and spec.adjust) then
    return nil
  end
  local params = read_params(spec, last.args, spec.raw)
  local parts: {string} = {}
  for _, p in ipairs(spec.adjust) do
    local value = params[p.name]
    if value == nil then
      value = p.default
    end
    if value ~= nil then
      parts[#parts + 1] = p.name .. "=" .. tostring(value)
    end
  end
  return "adjust " .. table.concat(parts, " ")
end

--- A command that can be adjusted says the range it changed, as the panel
--- of `<leader>.` shows it (`Quantize · 48 notes`). Call it from the handler.
---   paw.commands.about("48 notes")
function M.about(text: string)
  about = text
end

--- A command that can be adjusted calls this from its handler when the form
--- that runs has no parameters to change (`clip.warp` has them for `onsets`
--- only). `<leader>.` does not open for this run.
---   paw.commands.not_adjustable()
function M.not_adjustable()
  unadjustable = true
end

--- What the panel of `<leader>.` shows: the title, the parameters of the
--- last command that can be adjusted, and their values now. Nil when there
--- is no such command.
function M.panel(): contracts.AdjustPanel
  local spec = last and specs:get(last.name)
  if not (last and spec and spec.adjust) then
    return nil
  end
  local params = read_params(spec, last.args, spec.raw)
  local values: {string: Arg} = {}
  for _, p in ipairs(spec.adjust) do
    local value = params[p.name]
    if value == nil then
      value = p.default
    end
    values[p.name] = value
  end
  local label = M.label(spec) or last.name
  return {
    title = last.about and label .. " · " .. last.about or label,
    params = spec.adjust,
    values = values,
  }
end

local function names_of(spec: Spec): string
  local names: {string} = {}
  for _, p in ipairs(spec.adjust) do
    names[#names + 1] = p.name
  end
  return table.concat(names, ", ")
end

--- Run the last command that has `adjust` again with other parameters, in
--- place of its undo step: `paw.commands.adjust({ grid = "1/8" })`, or
--- positional ones, by the order of its `adjust`. The project goes back to
--- before the command, the command runs again with its first parameters
--- and these laid over them, and the undo step is the new result. It
--- works only on the last change: after `undo`, or another change, it says so.
function M.adjust(given: Args)
  local spec = last and specs:get(last.name)
  local args: Args
  local line: string
  if last and spec and spec.adjust then
    local params = read_params(spec, last.args, spec.raw)
    local by_name: {string: contracts.AdjustParam} = {}
    for _, p in ipairs(spec.adjust) do
      by_name[p.name] = p
    end
    for key, value in pairs(read_params(spec, given, false)) do
      local p = by_name[key]
      if not p then
        error(string.format("`%s` has no parameter `%s`: it has %s", last.name, key, names_of(spec)), 0)
      end
      local why = check_param(last.name, p, value)
      if why then
        error(why, 0)
      end
      params[key] = value
    end
    args = write_params(spec, params)
    -- The range that the line had stays in front of the command.
    local at = last.line and last.line:find(last.name, 1, true)
    local prefix = at and last.line:sub(1, at - 1):gsub("^:", "") or ""
    line = ":" .. line_of(spec, last.name, args, prefix)
  else
    last = nil
  end
  local start = api.undo_adjust(last and last.before, line)
  if start.status == "old" then
    paw.notify("adjust works on the last change", "warn")
    return
  elseif start.status == "kept" then
    paw.notify("the last change was saved or named, so it cannot change: undo it, then run the command again", "warn")
    return
  elseif start.status == "other" or not last then
    if start.label then
      paw.notify("the last change (" .. start.label:gsub("^:", "") .. ") has nothing to adjust", "warn")
    else
      paw.notify("there is no change to adjust", "warn")
    end
    return
  end
  local ctx = util.merge(last.ctx as {string: util.Data}, {}) as Context
  local name, before, shown = last.name, last.before, last.line
  local ok, err = pcall(M.run, name, args, ctx) as (boolean, string)
  if not ok then
    api.undo_adjust_cancel()
    error(err, 0)
  end
  -- The adjusted command is the one that `.` repeats and the next `adjust` changes.
  last = {name = name, args = args, ctx = ctx, before = before, line = shown, about = about}
  local keys: {string} = {":"}
  for _, key in ipairs(paw.keymap.parse(line:sub(2))) do
    keys[#keys + 1] = key == "<" and "<lt>" or key
  end
  keys[#keys + 1] = "<CR>"
  paw.keymap.repeat_as(keys)
end

--- What `:adjust` suggests: the names of the parameters of the last
--- command, and the values of one.
local function complete_adjust(_: string, info: Info): {Candidate}
  local out: {Candidate} = {}
  local spec = last and specs:get(last.name)
  if not (last and spec and spec.adjust) then
    return out
  end
  local params = read_params(spec, last.args, spec.raw)
  local name = info.word:match("^([%a_][%w_]*)=")
  for _, p in ipairs(spec.adjust) do
    local now = params[p.name]
    if now == nil then
      now = p.default
    end
    if not name then
      out[#out + 1] = {text = p.name .. "=", desc = now ~= nil and "now " .. tostring(now) or nil}
    elseif p.name == name then
      local seen: {string: boolean} = {}
      local values: {string} = {now ~= nil and tostring(now) or ""}
      for _, v in ipairs(p.values or {}) do
        values[#values + 1] = v
      end
      for _, v in ipairs(values) do
        if v ~= "" and not seen[v] then
          seen[v] = true
          out[#out + 1] = {text = name .. "=" .. v}
        end
      end
    end
  end
  return out
end

-- Ranges ----------------------------------------------------------------------
--
-- A command line may start with a range, as in Vim: of time (`:5,8`, `%`,
-- `.`, `$`, `'a,'b`, `'<,'>`) and of parts (`:t2,t4`, `t*`, `t/Drums/`).
-- `paw.ex` (runtime/lua/paw/ex.tl) reads them, runs its own commands on
-- them (`:5,8d`, `:%s/c4/d4/`, `:g/vel<20/d`), and gives the range to a
-- command defined with `range = true` as `ctx.range`: `{ bars = { first,
-- last }, from, to }` for time, `from` and `to` in beats of the song, the
-- end not included; `parts` (ids) for parts; `{ selection, region }` for
-- `'<,'>` (the set and its span), while `paw.selection.get()` returns that
-- set. A
-- number right before a command without a range is its count: `:3snippet arp`.

--- Split a range from the start of a command line. Returns the range and
--- the rest. The range is nil when there is no range. When the range names
--- nothing, the third value is an error message, and there is no rest.
function M.range(line: string): Range, string, string
  return paw.ex.range(line)
end

--- Functions that may take a whole line before it is read as a command:
--- `fn(line, ctx)` returns true when it ran it. A text buffer takes `:w`,
--- `:s/a/b/` and its ranges of lines this way (paw/textbuf.tl).
M.line_handlers = {}

--- Run a command line, as typed after `:`, with a range in front if it has one.
function M.exec(line: string, ctx?: Context): Result...
  for _, handler in ipairs(M.line_handlers) do
    if handler(line, ctx) then
      return
    end
  end
  return paw.ex.exec(line, ctx as ExModule.Context)
end

-- Completion ------------------------------------------------------------------
--
-- A command says what its arguments are with `complete` in its options:
--
--   complete = "parts"                      -- every argument is a part's name
--   complete = { "parts", "devices" }       -- the first a part, the second a device
--   complete = function(text, info) return { "on", "off" } end
--
-- A name is one of `paw.commands.completers` (a registry) below; a function gets the
-- text after the command's name and `info` with `word` (the word being
-- typed), `index` (which argument it is, from 1) and `words` (those before
-- it), and returns candidates: strings, or `{ text = ..., desc = ... }`.
-- A function's candidates complete the whole text after the name when they
-- start with it, else the word being typed; a completer's, the word.

local function item(text: string, desc?: string): Item
  return {text = text, desc = desc}
end

local function starts(text: string, stem: string): boolean
  return text:sub(1, #stem):lower() == stem:lower()
end

--- What the path completers give each other: the endings that they keep.
--- `extensions` gives the endings, or is nil to keep every file. An empty
--- list keeps folders only.
local record PathKind
  extensions: function(): {string}
end

local function sound_endings(): {string}
  local endings = {"wav", "wave", "aif", "aiff", "flac", "mp3", "ogg", "oga"}
  for _, e in ipairs(paw.formats.extensions("import")) do
    endings[#endings + 1] = e
  end
  return endings
end

local function project_endings(): {string}
  local endings = {"json"}
  for _, f in ipairs(paw.formats.list()) do
    if f.project then
      for _, e in ipairs(f.extensions) do
        endings[#endings + 1] = e
      end
    end
  end
  return endings
end

local sound_kind: PathKind = {extensions = sound_endings}

local path_kinds: {string: PathKind} = {
  files = {},
  audio_files = sound_kind,
  importable = sound_kind,
  exportable = {extensions = function(): {string} return paw.formats.extensions("export") end},
  projects = {extensions = project_endings},
  dirs = {extensions = function(): {string} return {} end},
  openable = {
    extensions = function(): {string}
      local endings = sound_endings()
      endings[#endings + 1] = "json"
      return endings
    end,
  },
}

--- What to ask the kernel (`api.path_candidates`) for the path `word`:
--- relative names are in the folder that `:cd` set, or beside the project.
local function path_query(word: string, kind: PathKind): types.PathQuery
  local home = os.getenv("HOME") or ""
  local typed_dir, stem = word:match("^(.*/)([^/]*)$")
  typed_dir, stem = typed_dir or "", stem or word
  local here = paw.files and paw.files.here() or "."
  local dir = typed_dir == "" and here or typed_dir:gsub("^~/", home .. "/")
  if dir:sub(1, 1) ~= "/" then
    dir = here .. "/" .. dir
  end
  return {dir = dir, typed_dir = typed_dir, stem = stem, extensions = kind.extensions and kind.extensions()}
end

--- `..` and `~` are folders to go to: they take a slash.
local function is_dot_folder(query: types.PathQuery): boolean
  return query.typed_dir == "" and (query.stem == ".." or query.stem == "~")
end

--- Files and directories that start with what is typed, directories ending
--- in `/`, from the kernel: it reads each folder once while a path is
--- typed.
local function files(word: string, kind: PathKind): {Item}
  local query = path_query(word, kind)
  if is_dot_folder(query) then
    return {item(query.stem .. "/", "directory")}
  end
  local out: {Item} = {}
  for i, candidate in ipairs(api.path_candidates(query)) do
    out[i] = item(candidate.text, candidate.ends and "directory" or nil)
  end
  return out
end

local function by_text(out: {Item}): {Item}
  table.sort(out, function(a: Item, b: Item): boolean return a.text < b.text end)
  return out
end

M.completers = command_registry.completers
local builtin: {string: Completer} = {
  commands = function(): {Item}
    local out: {Item} = {}
    for _, spec in ipairs(M.list()) do
      out[#out + 1] = item(spec.name, spec.desc)
    end
    return out
  end,
  parts = function(): {Item}
    local out: {Item} = {}
    for _, id in ipairs(api.part_list()) do
      out[#out + 1] = item(api.part_get(id).name, "part")
    end
    out[#out + 1] = item("master", "the master part")
    return out
  end,
  devices = function(): {Item}
    local out: {Item} = {}
    for _, info in ipairs(paw.device_types()) do
      out[#out + 1] = item(info.kind, info.name ~= info.kind and info.name or info.format)
    end
    return by_text(out)
  end,
  part_devices = function(): {Item}
    local out: {Item} = {}
    local part = paw.cursor.part()
    for _, device in ipairs(part and part:devices() or {}) do
      local d = device:get()
      out[#out + 1] = item(d.kind, d.name)
    end
    return out
  end,
  options = function(): {Item}
    local out: {Item} = {}
    for _, o in ipairs(options.list()) do
      out[#out + 1] = item(o.name, "now " .. options.show(options.opt[o.name]))
    end
    return out
  end,
  views = function(): {Item}
    local out: {Item} = {}
    for name, view in pairs(paw.ui.views:entries()) do
      if view.focusable ~= false then
        out[#out + 1] = item(name)
      end
    end
    return by_text(out)
  end,
  pickers = function(): {Item}
    local out: {Item} = {}
    for name, source in pairs(paw.pick.sources:entries()) do
      out[#out + 1] = item(name, source is contracts.PickInfo and source.desc or nil)
    end
    return by_text(out)
  end,
  files = function(word: string): {Item} return files(word, path_kinds.files) end,
  -- Sound files, and the files of the formats that read (paw/formats.tl).
  audio_files = function(word: string): {Item} return files(word, path_kinds.audio_files) end,
  -- What `import` takes: sound files and the files of the formats that read.
  importable = function(word: string): {Item} return files(word, path_kinds.importable) end,
  -- What `export` writes: the files of the formats that write.
  exportable = function(word: string): {Item} return files(word, path_kinds.exportable) end,
  -- Projects, and the files of formats that hold whole projects.
  projects = function(word: string): {Item} return files(word, path_kinds.projects) end,
  dirs = function(word: string): {Item} return files(word, path_kinds.dirs) end,
  -- What `edit` opens: projects, the files of the formats that read (as
  -- projects) and sound files.
  openable = function(word: string): {Item} return files(word, path_kinds.openable) end,
}
for name, fn in pairs(builtin) do
  M.completers:put(name, fn)
end

--- The words before the one being typed, that word, and the words before as a list.
local function split_arguments(rest: string): string, string, {string}
  local before, word = rest:match("^(.-)(%S*)$")
  local words_before: {string} = {}
  for w in before:gmatch("%S+") do
    words_before[#words_before + 1] = w
  end
  return before, word, words_before
end

--- What a completion of a typed path leaves to the kernel: it makes the
--- candidates of `query`, and the prompt gets `first`, then those, then
--- `last` (`api.cmdline_matches_path`).
local record PathWant
  query: types.PathQuery
  head: string
  quote: boolean
  first: {Entry}
  last: {Entry}
end

--- Candidates from one completer (a name, a list of names by position, or
--- a function), as items. The last result is the name of the path
--- completer that completes the word too (`paths`), or nil.
local function candidates(spec: Spec, rest: string, info: Info): {Item}, boolean, boolean, string
  local how = spec.complete
  if how is {string} then
    how = how[info.index]
  end
  if how is string then
    local fn = M.completers:get(how)
    if path_kinds[how] and fn == builtin[how] then
      return {}, true, false, how
    end
    return fn and fn(info.word, info) or {}, true
  end
  if not how then
    return {}, false, false, info.index == 1 and spec.paths or nil
  end
  local ok, got = pcall(how as CompleteFn, rest, info)
  if not ok or not (got is {string | Candidate}) then
    return {}
  end
  local list = got as Candidates
  local out: {Item} = {}
  for i, c in ipairs(list) do
    out[i] = c is Candidate and item(tostring(c.text or c[1]), c.desc) or item(tostring(c))
  end
  -- A completer that ranks what it gives (`ranked = true`) is taken in its order, all of it.
  return out, false, list.ranked, info.index == 1 and spec.paths or nil
end

--- The candidates for `line`, with `range_text` the range typed in front of
--- it. With `deferred`, the candidates of a typed path are not made: the
--- second result says what to ask the kernel for.
local function complete_line(line: string, range_text: string, deferred?: boolean): {Entry}, PathWant
  local special = paw.ex.complete_range(line) or paw.ex.complete_pattern(line)
  if special then
    return special
  end
  -- A range in front stays as it is; what follows it is completed.
  local range, after = M.range(line)
  if range and after ~= line then
    local head = line:sub(1, #line - #after)
    local out = complete_line(after, head)
    for _, entry in ipairs(out) do
      entry.text = head .. entry.text
    end
    return out
  end
  local out: {Entry} = {}
  local name, sep, rest = line:match("^(%S+)(%s+)(.*)$")
  if not name then
    -- The command's name: the kernel's rule (paw.api.ex_complete_names).
    for _, entry in ipairs(api.ex_complete_names(line)) do
      out[#out + 1] = {text = entry.text, label = entry.label, desc = entry.desc}
    end
    return out
  end
  local spec = specs:get(name)
  if not spec or not (spec.complete or spec.paths) then
    return out
  end
  local before, word, words_before = split_arguments(rest)
  local info: Info = {word = word, index = #words_before + 1, words = words_before, line = line, range = range_text}
  local head = name .. sep
  local whole, part, inside: {Entry}, {Entry}, {Entry} = {}, {}, {}
  local list, by_word, ranked, paths = candidates(spec, rest, info)
  local query: types.PathQuery
  if paths then
    query = path_query(word, path_kinds[paths])
    if is_dot_folder(query) then
      list[#list + 1] = item(query.stem .. "/", "directory")
      paths = nil
    end
  end
  for _, c in ipairs(list) do
    local text = c.text
    if ranked or (not by_word and starts(text, rest)) then
      whole[#whole + 1] = {text = head .. text, label = text, desc = c.desc}
    else
      -- A name with a space in it is quoted, unless the command takes its
      -- text whole.
      local shown = (not spec.raw and text:find(" ")) and '"' .. text .. '"' or text
      local entry: Entry = {text = head .. before .. shown, label = shown, desc = c.desc}
      if starts(text, word) then
        part[#part + 1] = entry
      elseif word ~= "" and text:lower():find(word:lower(), 1, true) then
        inside[#inside + 1] = entry
      end
    end
  end
  -- What starts with the typed text, then what only holds it.
  local first: {Entry} = {}
  for _, entries in ipairs({whole, part}) do
    for _, entry in ipairs(entries) do
      first[#first + 1] = entry
    end
  end
  if paths and deferred then
    local by_name = by_word or before ~= ""
    return first,
      {
        query = query,
        head = by_name and head .. before or head,
        quote = by_name and not spec.raw,
        first = first,
        last = inside,
      }
  end
  if paths then
    for _, candidate in ipairs(api.path_candidates(query)) do
      first[#first + 1] = {
        text = head .. before .. candidate.text,
        label = candidate.text,
        desc = candidate.ends and "directory" or nil,
      }
    end
  end
  for _, entry in ipairs(inside) do
    first[#first + 1] = entry
  end
  return first
end

--- What could finish a command line: a list of `{ text, label, desc }` with
--- `text` the whole line it would become and `label` the part shown.
---   paw.commands.complete("part.co")   --> { { text = "part.color", label = "part.color", desc = ... } }
function M.complete(line: string): {Entry}
  return (complete_line(line, nil))
end

--- Put the candidates for `line` in the prompt that is open. The kernel
--- makes the candidates of a typed path, so a folder of many entries makes
--- no Lua table for each.
function M.complete_prompt(line: string)
  local entries, want = complete_line(line, nil, true)
  if want then
    api.cmdline_matches_path(
      {
        query = want.query,
        head = want.head,
        quote = want.quote,
        first = want.first as {types.PromptMatch},
        last = want.last as {types.PromptMatch},
      }
    )
  else
    api.cmdline_matches_set(entries as {types.PromptMatch})
  end
end

M.define(
  "adjust",
  function(ctx: Context): Result M.adjust(ctx.args) end,
  {
    desc = "Do the last command again with other parameters, in place of its undo step: `:adjust grid=1/8`, `:adjust 7`",
    label = "Adjust",
    complete = complete_adjust,
  }
)

-- A module below this one in the layers runs a command through the
-- command registry (paw/command.tl).
command_registry.run = M.run as function(string, ?Args, ?Context): Result
command_registry.exec = M.exec

return M
