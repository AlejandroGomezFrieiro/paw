-- `paw.formats`: the files of other programs that paw opens, brings in and
-- writes, each a format that one call registers, from the core, an
-- extension or a configuration:
--
--   paw.formats.register({
--     name = "rpp", desc = "REAPER projects", extensions = { "rpp" },
--     project = true,                          -- a whole project: `:e` and `:w` use it too
--     detect = function(path) return ... end,  -- optional: else by the extension
--     import = function(path, opts) ... end,   -- optional: opts.merge, opts.args
--     export = function(path, opts) ... end,   -- optional: opts.args
--   })
--
-- `:import song.rpp` brings the file in (`opts.merge` is true: its parts
-- are added to the project), `:open song.rpp` and `:edit song.rpp` open it
-- in place of the project (`opts.merge` false), `:export song.rpp` writes
-- the project to it, and so does `:write song.rpp` for a format that is a
-- `project`. `opts.args` holds the words of the command after the path
-- (`instrument=synth` is `args.instrument`). A side can be left out: a
-- format that is read only, or written only.
--
-- `import` and `export` return what to say: text, or `{ said, losses }`,
-- where `losses` is a list of `paw.formats.Loss`, each one thing that did
-- not carry over. They go in the quickfix list ("what song.rpp leaves
-- out", or "what paw leaves out of song.rpp" for an import), the errors
-- first, and the message counts them. An error is said as the error.
-- `paw.formats.list()` gives the formats, `:help formats` lists them.
-- `report_losses` puts a list of losses in the quickfix list for a writer
-- that is not a format, as the `:export` of sound does.
--
-- An extension in Teal gives its format the type `paw.formats.Format`, so
-- the checker checks its fields.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.

local api = require("paw.api")
local messages = require("paw.messages")
local options = require("paw.options")
local registry = require("paw.registry")

local record M
  --- A word of a command line after the path: `key=value` words by their
  --- key (`true` and `false` as booleans), the others by their place.
  type Arg = string | boolean | number

  --- What `import` and `export` of a format take: `merge` (import only)
  --- is true for `:import`, false for `:open` and `:edit`; `args` holds
  --- the words of the command after the path. `progress(share, what)`
  --- shows on the status row how far the work is: `share` from 0 to 1
  --- (or nil), and `what` (optional) after the name of the file, such as
  --- `"part 3 of 12"`.
  record Options
    merge: boolean
    args: {string | integer: Arg}
    progress: function(share?: number, what?: string)
  end

  --- How much a loss changes the file: `error` (a part or a clip plays
  --- nothing or sounds different in the file), `warning` (a device, a
  --- lane or a setting that changes the sound is not written) or `info`
  --- (it is written in another form).
  enum LossLevel
    "error"
    "warning"
    "info"
  end

  --- One thing that a file leaves out: its `level`, the `group` of things
  --- of its kind, `what` it is and `why`, and where it is in the project:
  --- its `part`, `device`, `clip` or sound `file`.
  record Loss
    level: LossLevel
    group: string
    what: string
    why: string
    part: integer
    device: integer
    clip: integer
    file: string
  end

  --- What `import` and `export` return when they say more than text: what
  --- they did, and each thing that did not carry over (put in the
  --- quickfix list).
  record Said
    said: string
    losses: {Loss}
  end

  --- What `import` and `export` return: what to say (text, or a `Said`),
  --- false to say nothing, or nil to say what paw says by default.
  type Result = string | Said | boolean

  --- The side of a format: it reads files, or writes them.
  enum Side
    "import"
    "export"
  end

  --- A format of files, as `register` takes it.
  record Format
    --- The name of the format: `rpp`.
    name: string
    --- What the files are, for the list of `:help formats`.
    desc: string
    --- The endings of its files: `{ "rpp" }`.
    extensions: {string}
    --- True when a file holds a whole project: then `:w song.rpp` writes one too.
    project: boolean
    --- Optional: true when each other format of the same ending goes before it.
    last: boolean
    --- Optional: true when the file is of this format, whatever its ending.
    detect: function(path: string): boolean
    --- Optional: read the file.
    import: function(path: string, opts: Options): Result
    --- Optional: write the project to the file.
    export: function(path: string, opts: Options): Result
  end

  --- The formats, by name, with the extension that registered each one.
  registry: registry.Registry<Format>

  --- Put `losses` in a list that the user can go through, with the title
  --- `title`: the quickfix list (`paw.qf` sets it).
  show_losses: function(title: string, losses: {Loss})
end

local type Format = M.Format
local type Options = M.Options

local function lower(list: {string}): {string}
  local out: {string} = {}
  for i, e in ipairs(list or {}) do
    out[i] = (tostring(e):lower():gsub("^%.", ""))
  end
  return out
end

-- `paw.help` (paw/help.tl) makes its page of the formats again when
-- they change.
local record Help
  dirty: boolean
end

local function help_changed()
  if paw.help then
    (paw.help as Help).dirty = true
  end
end

M.registry = registry.new("formats", "file formats", {changed = help_changed})

--- Register a format of files (see the top of paw/formats.tl). A format
--- of the same name is replaced. `owner` is the extension that it goes
--- away with, by default the one that registers it. Returns the name.
function M.register(spec: Format, owner?: string): string
  assert(type(spec) == "table" and type(spec.name) == "string" and spec.name ~= "", "a format has a name")
  assert(spec.import or spec.export, "a format reads files (`import`), writes them (`export`), or both")
  local f: Format = {
    name = spec.name,
    desc = spec.desc,
    extensions = lower(spec.extensions),
    project = spec.project,
    last = spec.last,
    detect = spec.detect,
    import = spec.import,
    export = spec.export,
  }
  M.registry:put(spec.name, f, owner)
  return spec.name
end

--- Take a format away again.
function M.unregister(name: string)
  M.registry:remove(name)
end

--- The format of a name, or nil.
function M.get(name: string): Format
  return M.registry:get(name)
end

--- The formats, by name: `{ name, desc, extensions, project, import, export }` each.
function M.list(): {Format}
  local out: {Format} = {}
  for _, f in pairs(M.registry:entries()) do
    out[#out + 1] = f
  end
  table.sort(out, function(a: Format, b: Format): boolean return a.name < b.name end)
  return out
end

--- The format that takes `path` for `side` ("import" or "export"): one
--- whose `detect` says yes, else one of the file's extension. Nil when
--- none does.
function M.for_path(path: string, side: M.Side): Format
  if type(path) ~= "string" or path == "" then
    return nil
  end
  local ext = (path:match("%.([^./]+)$") or ""):lower()
  local by_ext: Format
  for _, f in ipairs(M.list()) do
    if f[side] then
      if f.detect then
        local ok, yes = pcall(f.detect, path)
        if ok and yes then
          return f
        end
      end
      if not by_ext or (by_ext.last and not f.last) then
        for _, e in ipairs(f.extensions) do
          if e == ext then
            by_ext = f
          end
        end
      end
    end
  end
  return by_ext
end

--- The extensions of the files that a side takes, for lists and completion.
function M.extensions(side: M.Side): {string}
  local out: {string} = {}
  local seen: {string: boolean} = {}
  for _, f in ipairs(M.list()) do
    if f[side] then
      for _, e in ipairs(f.extensions) do
        if not seen[e] then
          seen[e], out[#out + 1] = true, e
        end
      end
    end
  end
  table.sort(out)
  return out
end

--- The path at the start of a command line and the `key=value` words at
--- its end: `song.rpp instrument=synth` is `"song.rpp", { instrument = "synth" }`.
function M.split_args(line: string): string, {string: M.Arg}
  local path = tostring(line or "")
  local args: {string: M.Arg} = {}
  while true do
    local rest, key, value = path:match("^(.-)%s+([%w_]+)=(%S*)%s*$")
    if not rest then
      break
    end
    args[key] = value == "true" and true or value == "false" and false or value
    path = rest
  end
  return (path:gsub("^%s+", ""):gsub("%s+$", "")), args
end

local RANK: {M.LossLevel: integer} = {error = 1, warning = 2, info = 3}

--- `losses` sorted by level, the errors first, each level in the order
--- that they came.
function M.sorted(losses: {M.Loss}): {M.Loss}
  local order: {M.Loss: integer} = {}
  local out: {M.Loss} = {}
  for i, loss in ipairs(losses) do
    order[loss], out[i] = i, loss
  end
  table.sort(
    out,
    function(a: M.Loss, b: M.Loss): boolean
      local ra, rb = RANK[a.level] or 2, RANK[b.level] or 2
      if ra ~= rb then
        return ra < rb
      end
      return order[a] < order[b]
    end
  )
  return out
end

--- A loss in words: `Drums: utau is not written (REAPER has no such plugin)`.
function M.loss_text(loss: M.Loss): string
  if loss.why and loss.why ~= "" then
    return loss.what .. ": " .. loss.why
  end
  return loss.what
end

--- What a message adds for `losses`: the count of each level and the
--- first of the most serious level, as `:copen lists what it leaves out:
--- 1 error, 2 warnings (Drums: utau is not written)`. Nil when there are none.
function M.loss_words(losses: {M.Loss}): string
  if not losses or #losses == 0 then
    return nil
  end
  local counts: {M.LossLevel: integer} = {}
  for _, loss in ipairs(losses) do
    counts[loss.level] = (counts[loss.level] or 0) + 1
  end
  local words: {string} = {}
  for _, level in ipairs({"error", "warning", "info"} as {M.LossLevel}) do
    local n = counts[level]
    if n then
      local noun = level == "info" and (n == 1 and "note" or "notes") or (n == 1 and level or level .. "s")
      words[#words + 1] = n .. " " .. noun
    end
  end
  local first = M.sorted(losses)[1]
  return string.format(":copen lists what it leaves out: %s (%s)", table.concat(words, ", "), M.loss_text(first))
end

--- Put `losses` in the quickfix list of what `file` leaves out, and give
--- the words that the message adds for them (nil when there are none).
function M.report_losses(file: string, losses: {M.Loss}): string
  if not losses or #losses == 0 then
    return nil
  end
  if M.show_losses then
    M.show_losses("what " .. file .. " leaves out", M.sorted(losses))
  end
  return M.loss_words(losses)
end

--- The level of a message that tells of `losses`: `warn` when one of
--- them is an error or a warning, else nil.
function M.loss_level(losses: {M.Loss}): string
  for _, loss in ipairs(losses or {}) do
    if loss.level ~= "info" then
      return "warn"
    end
  end
  return nil
end

--- Say what a side of a format did: its text, and its losses in the
--- quickfix list.
local function say(side: M.Side, path: string, result: M.Result, default: string): M.Result
  if result is string then
    paw.notify(result)
    return result
  end
  local said: M.Said = result is M.Said and result or {}
  local name = path:match("[^/]+$") or path
  local losses = said.losses
  local words: string
  if side == "export" then
    words = M.report_losses(name, losses)
  elseif losses and #losses > 0 then
    if M.show_losses then
      M.show_losses("what paw leaves out of " .. name, M.sorted(losses))
    end
    words = M.loss_words(losses)
  end
  if words then
    paw.notify((said.said or default) .. "; " .. words, M.loss_level(said.losses))
  else
    paw.notify(said.said or default)
  end
  return said
end

--- The processor time in ms that the reader or the writer of a file gets:
--- the user asked for the file, and a big song takes more than the limit of
--- a callback (`paw.opt.lua_limit`). A format that loops is still stopped.
local file_limit = options.define("format_limit", 300000, {min = 0})

local function run(f: Format, side: M.Side, path: string, opts: Options): M.Result
  opts.args = opts.args or {}
  local doing = (side == "import" and "reading " or "writing ") .. (path:match("[^/]+$") or path) .. "…"
  opts.progress = function(share?: number, what?: string)
    api.progress(what and doing .. " " .. what or doing, share)
  end
  local function show_doing()
    api.progress(doing)
  end
  local function work(): M.Result
    return f[side](path, opts)
  end
  local ok, result = pcall(paw.limit.long, file_limit:get(), show_doing, work)
  if not ok then
    paw.notify(
      (side == "import" and "could not read " or "could not write ")
        .. path
        .. ": "
        .. messages.reason(tostring(result)),
      "error"
    )
    return nil
  end
  if result == false then
    return nil
  end
  return say(side, path, result, (side == "import" and "read " or "wrote ") .. path)
end

--- Bring a file in with its format: `opts.merge` adds to the project,
--- else it opens in place of the project. Says what it did; returns what
--- the format returned, or nil when it could not.
function M.import(path: string, opts?: Options): M.Result
  local f = M.for_path(path, "import")
  if not f then
    paw.notify("no format reads " .. path .. ": `:help formats` lists them", "warn")
    return nil
  end
  return run(f, "import", path, opts or {})
end

--- Write the project with the format of a file. Says what it did.
function M.export(path: string, opts?: Options): M.Result
  local f = M.for_path(path, "export")
  if not f then
    paw.notify("no format writes " .. path .. ": `:help formats` lists them", "warn")
    return nil
  end
  return run(f, "export", path, opts or {})
end

--- The page of `:help formats`, in Markdown: what each format reads and
--- writes, and how to add one.
function M.help_text(): string
  local lines = {
    "# File formats",
    "",
    "paw opens, brings in and writes the files of other programs in these formats.",
    "The ending of the file selects the format.",
    "",
    "- `:import file` adds what the file holds to the project.",
    "- `:open file` and `:edit file` open the file in place of the project.",
    "- `:export file` writes the project to the file. `:write file` does too, for a format of whole projects.",
    "",
    "| Format | Files | Reads | Writes |",
    "| --- | --- | --- | --- |",
  }
  for _, f in ipairs(M.list()) do
    local ext: {string} = {}
    for i, e in ipairs(f.extensions) do
      ext[i] = "`." .. e .. "`"
    end
    lines[#lines + 1] = string.format(
      "| %s (%s) | %s | %s | %s |",
      f.desc or f.name,
      f.name,
      table.concat(ext, " "),
      f.import and "yes" or "no",
      f.export and (f.project and "yes, also with `:write`" or "yes") or "no"
    )
  end
  lines[#lines + 1] = ""
  lines[#lines + 1] = "An extension or your configuration adds a format with `paw.formats.register`. See"
  lines[#lines + 1] = "[Write an importer or exporter](../how-to/write-an-importer-or-exporter.md)."
  return table.concat(lines, "\n") .. "\n"
end

return M
