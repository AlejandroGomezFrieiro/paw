-- Languages that compile to Lua. A configuration, an extension or a module
-- on the `require` path may be written in one of them: paw compiles the file
-- when it loads it, and keeps the Lua it made in its cache, by the file's
-- content, so the next start does not compile it again.
--
--   paw.lang.add("fnl", { name = "fennel", command = "fennel --compile %s" })
--   require("mine.util")        -- finds lua/mine/util.fnl as well as util.lua
--
-- Teal (`.tl`, https://teal-language.org) is one entry of the registry, the
-- one that comes with paw: its compiler (runtime/lua/tl.lua) is in the
-- program, and it runs in a process of its own (`paw lang`, paw/lang/tool.tl),
-- never in this Lua state: `require("tl")` here is an error. The build
-- compiles the Teal files that paw ships (`M.build`), and a load takes their
-- Lua from the folders of `built_dirs`. A file that paw does not ship waits
-- for the tool process at its first load, and then comes from the cache. A
-- load does not check the types, so a file with type errors loads, and
-- `paw.lang.check` and `:checkhealth teal` give its errors.
--
-- This module is written in Teal too: the build compiles it to Lua, so it
-- does not need itself to load.
local api = require("paw.api")
local fs = require("paw.fs")
local util = require("paw.util")
local registry = require("paw.registry")
local type types = require("paw.types")

--- A language: `compile(source, path)` gives the Lua of a file's text, or
--- nil and an error. Or `command` is a shell command that writes the Lua,
--- with `%s` for the file. `name` names it in errors, and `version` goes
--- into the cache's key. `built_version` goes into the key of the Lua that
--- the build made (`M.build`): without it, a load does not look in
--- `built_dirs`.
local record Spec
  name: string
  version: string
  built_version: string
  compile: function(string, string): string, string
  command: string
end

--- Files compiled in this run, files taken from the cache, files taken
--- from the Lua that the build made, the files of `compiled` that a
--- load compiled with the types of the runtime, and the tool processes of
--- the Teal compiler that paw started.
local record Stats
  compiled: integer
  cached: integer
  built: integer
  typed: integer
  processes: integer
end

--- What `check` found: a place in a file, the message, and its kind,
--- "error" or "warning".
local type Problem = types.LangProblem

--- What `check` takes besides the files. `loader`: check as a load finds
--- modules, along `package.path` and in the runtime built into the
--- program, in place of tlconfig.lua. `compare`: also report each file
--- outside the runtime (which the build compiles with the types) whose Lua
--- at load differs from its Lua with the types, or that a load compiles
--- with the types. `batch`: the most files that one tool process checks
--- (`CHECK_BATCH` when absent).
local record CheckOptions
  batch: integer
  root: string
  include: {string}
  loader: boolean
  compare: boolean
end

-- Lua 5.1's function that Teal's library leaves out.
local record Lua51
  loadstring: function(string, ?string): function, string
end
local loadstring = (_G as Lua51).loadstring

local record M
  type Spec = Spec
  type Stats = Stats
  type Problem = Problem
  type CheckOptions = CheckOptions

  compilers: registry.Registry<Spec>
  stats: Stats
  loaded: {string: boolean}
  built_dirs: {string}
end

--- The languages by the extension of their files, without the dot: each
--- `{ name, version, compile, command }`, with the extension that added
--- each one. `paw.lang.add` adds one.
M.compilers = registry.new("languages", "languages")

--- Add a language whose files end in `.<ext>`. `spec.compile(source, path)`
--- returns the Lua for the text of a file, or nil and an error. Or
--- `spec.command` is a shell command that writes the Lua to its output,
--- with `%s` for the file. `spec.name` names the language in errors, and
--- `spec.version` goes into the cache's key: change it when the compiler
--- changes what it makes.
---   paw.lang.add("fnl", { name = "fennel", command = "fennel --compile %s", version = "1.5" })
function M.add(ext: string, spec: Spec)
  assert(
    ext is string and ext:match("^[%w_]+$") and ext ~= "lua",
    "paw.lang.add: an extension such as \"tl\", without the dot"
  )
  assert(spec is Spec and (spec.compile ~= nil or spec.command ~= nil), "paw.lang.add: give compile or command")
  M.compilers:put(ext, spec)
end

--- The extension of `path` when a registered language has it, else nil.
function M.of(path: string): string
  local ext = tostring(path):match("%.([%w_]+)$")
  return ext and M.compilers:get(ext) and ext or nil
end

--- The extensions a source file may have: "lua" first, then each
--- registered one, sorted.
function M.extensions(): {string}
  local out: {string} = {}
  for ext in pairs(M.compilers:entries()) do
    out[#out + 1] = ext
  end
  table.sort(out)
  table.insert(out, 1, "lua")
  return out
end

--- The directory the compiled Lua is kept in: `$XDG_CACHE_HOME/paw/lang`.
function M.cache_dir(): string
  local base = os.getenv("XDG_CACHE_HOME")
  if not base or base == "" then
    base = (os.getenv("HOME") or os.getenv("TMPDIR") or "/tmp") .. "/.cache"
  end
  return base .. "/paw/lang"
end

-- The cache's key for a text: two CRC-32s (of the text and of the text
-- backwards) and the length. A file is found by what it contains, so a copy
-- or a file moved back and forth compiles once.
local function key(text: string): string
  return string.format("%08x%08x-%x", api.crc32(text), api.crc32(text:reverse()), #text)
end

--- The folders of Lua that the build of paw made from the files that it
--- ships, read only: `$PAW_LANG_BUILT`, a list with `:` between folders.
--- A folder holds `<ext>/<key>.lua`, by the contents of each file, as
--- `M.build` writes it.
M.built_dirs = {}
for dir in (os.getenv("PAW_LANG_BUILT") or ""):gmatch("[^:]+") do
  M.built_dirs[#M.built_dirs + 1] = dir
end

--- The name of the file of `source` in a folder of `built_dirs`.
local function built_name(spec: Spec, source: string): string
  return key(spec.name .. " " .. spec.built_version .. "\0" .. source) .. ".lua"
end

--- The Lua that the build made of `source`, or nil.
local function built_lua(ext: string, spec: Spec, source: string): string
  if not spec.built_version then
    return nil
  end
  local name = built_name(spec, source)
  for _, dir in ipairs(M.built_dirs) do
    local code = fs.read(dir .. "/" .. ext .. "/" .. name)
    if code then
      return code
    end
  end
end

local made: {string: boolean} = {} -- cache directories made in this run

--- Statistics of this run: files compiled, files taken from the cache,
--- files taken from the Lua that the build made, files compiled with the
--- types, and the tool processes of the Teal compiler.
M.stats = {compiled = 0, cached = 0, built = 0, typed = 0, processes = 0}

--- The files in a registered language that paw loaded in this run, by
--- path. `:checkhealth teal` checks the types of the files in Teal.
M.loaded = {}

--- The Lua of a file in a registered language: from the Lua that the build
--- made, from the cache, or compiled. `source` is the file's text when it
--- is read already. Returns the Lua, or nil and an error that names the
--- file.
function M.compile(path: string, source?: string): string, string
  local ext = M.of(path)
  if not ext then
    return nil, path .. ": no language for this kind of file"
  end
  local spec = M.compilers:get(ext)
  source = source or fs.read(path)
  if not source then
    return nil, "cannot open " .. path
  end
  M.loaded[path] = true
  local code = built_lua(ext, spec, source)
  if code then
    M.stats.built = M.stats.built + 1
    return code
  end
  local dir = M.cache_dir() .. "/" .. ext
  local tag = (spec.name or ext) .. " " .. tostring(spec.version or spec.command or "")
  local cached = dir .. "/" .. key(tag .. "\0" .. source) .. ".lua"
  code = fs.read(cached)
  if code then
    M.stats.cached = M.stats.cached + 1
    return code
  end
  local err: string
  if spec.compile then
    local ok, got, why = pcall(spec.compile, source, path)
    if ok then
      code, err = got, why
    else
      err = got
    end
  else
    local pipe = io.popen(spec.command:gsub("%%s", (util.shell_quote(path):gsub("%%", "%%%%"))) .. " 2>&1")
    local out = pipe and pipe:read("*a") or ""
    local ok = pipe and pipe:close()
    if ok then
      code = out
    else
      err = out
    end
  end
  if not code then
    return nil, path .. ": " .. tostring(err or "does not compile")
  end
  M.stats.compiled = M.stats.compiled + 1
  if not made[dir] then
    os.execute("mkdir -p " .. util.shell_quote(dir))
    made[dir] = true
  end
  -- Written beside, then moved: two programs that start together never
  -- read half a file.
  local tmp = cached .. "." .. api.env().pid
  local file = io.open(tmp, "wb")
  if file then
    file:write(code)
    file:close()
    os.rename(tmp, cached)
  end
  return code
end

--- The first file that is there of `base` with each extension of
--- `paw.lang.extensions()`: `find("init")` gives init.lua, or init.tl when
--- there is no init.lua. Nil when there is none.
function M.find(base: string): string
  for _, ext in ipairs(M.extensions()) do
    local f = io.open(base .. "." .. ext, "r")
    if f then
      f:close()
      return base .. "." .. ext
    end
  end
end

--- Load a file of Lua or of a registered language as a function, as
--- `loadfile` does. Its errors and `debug.getinfo` name the file itself, so
--- an extension written in another language owns what it registers.
function M.loadfile(path: string): function, string
  if not M.of(path) then
    return loadfile(path)
  end
  local code, err = M.compile(path)
  if not code then
    return nil, err
  end
  return loadstring(code, "@" .. path)
end

--- The file of module `name` in a registered language along `path` (by
--- default `package.path`): each `?.lua` template with the language's
--- extension. Nil and the files it tried when there is none.
function M.searchpath(name: string, path?: string): string, string
  local tried: {string} = {}
  local slashed = name:gsub("%.", "/")
  for template in (path or package.path):gmatch("[^;]+") do
    if template:match("%.lua$") then
      for ext in pairs(M.compilers:entries()) do
        local file = template:gsub("%.lua$", "." .. ext):gsub("%?", slashed)
        local f = io.open(file, "r")
        if f then
          f:close()
          return file
        end
        tried[#tried + 1] = "\n\tno file '" .. file .. "'"
      end
    end
  end
  return nil, table.concat(tried)
end

-- `require`: after Lua's own searchers and the modules built into the
-- program, so finding those costs nothing more.
local function searcher(name: string): function | string
  local file, tried = M.searchpath(name)
  if not file then
    return tried
  end
  local chunk, err = M.loadfile(file)
  if not chunk then
    error(err, 0)
  end
  return chunk
end
table.insert(package.loaders as {function(string): (function | string)}, searcher)

-- Teal -----------------------------------------------------------------------------

--- The version of runtime/lua/tl.lua and of what paw/lang/tool.tl asks of
--- it: a change of the Lua that a compile of a file alone makes changes it.
--- The key of the cache adds the hash of the types of the runtime, which a
--- compile with the types reads.
local TEAL_VERSION = "0.24.8/3"

--- Ask the tool process of the Teal compiler for `request`, with the search
--- path of this state. Gives its answer, or nil and a message.
local function teal_tool(request: types.LangRequest): types.LangAnswer, string
  request.path = package.path
  M.stats.processes = M.stats.processes + 1
  return api.lang_tool(request)
end

M.add(
  "tl",
  {
    name = "teal",
    version = TEAL_VERSION .. "/" .. tostring(api.env().teal_types),
    built_version = TEAL_VERSION,
    compile = function(source: string, path: string): string, string
      local answer, err = teal_tool({verb = "compile", file = path, source = source})
      if not answer then
        return nil, err
      end
      if answer.typed then
        M.stats.typed = M.stats.typed + 1
      end
      return answer.code, answer.error
    end,
  }
)

--- A problem of the whole run, on the first of `files`: the tool process
--- failed.
local function failed(files: {string}, err: string): {Problem}
  return {{file = files[1] or "?", line = 1, col = 1, msg = err, kind = "error"}}
end

--- Compile the Teal `files` that paw ships into the folder `dir`, for
--- `built_dirs`: each file alone, as a load compiles it, to
--- `<dir>/tl/<key>.lua`. A syntax error is a problem, and so is a file that
--- a load compiles with the types (an `is` that names a type of another
--- module). Returns the count of files written and the problems.
function M.build(files: {string}, dir: string): integer, {Problem}
  local answer, err = teal_tool({verb = "build", files = files})
  if not answer then
    return 0, failed(files, err)
  end
  local spec = M.compilers:get("tl")
  local out = dir .. "/tl"
  os.execute("mkdir -p " .. util.shell_quote(out))
  local problems = answer.problems
  local written = 0
  for _, built in ipairs(answer.built) do
    local ok, why = util.write_file(out .. "/" .. built_name(spec, (fs.read(built.file))), built.code)
    if ok then
      written = written + 1
    else
      problems[#problems + 1] = {file = built.file, line = 1, col = 1, msg = tostring(why), kind = "error"}
    end
  end
  return written, problems
end

--- The most files that one tool process checks. A process has a bound of
--- processor time, and the cost of a check grows with the files, so a long
--- list goes in batches, each in its own process.
local CHECK_BATCH = 64

--- Check the types of `.tl` files, as `tl check` does with the source
--- tree's tlconfig.lua, or as a load finds modules with `opts.loader`.
--- `opts.include` adds directories to look for modules in. Returns a list
--- of `{ file, line, col, msg, kind }`, kind "error" or "warning", sorted
--- by file and line: empty when all is well. The check runs in tool
--- processes of the Teal compiler, one for each `opts.batch` files. A
--- batch finds the types of the other files along the search path, so the
--- result is the same as one check of all the files.
function M.check(files: {string}, opts?: CheckOptions): {Problem}
  opts = opts or {}
  local size = opts.batch or CHECK_BATCH
  local out: {Problem} = {}
  local seen: {string: boolean} = {}
  for first = 1, math.max(#files, 1), size do
    local part: {string} = {}
    for i = first, math.min(first + size - 1, #files) do
      part[#part + 1] = files[i]
    end
    local answer, err = teal_tool(
      {
        verb = "check",
        files = part,
        root = opts.root,
        include = opts.include or {},
        loader = opts.loader,
        compare = opts.compare,
      }
    )
    if not answer then
      return failed(part, err)
    end
    for _, item in ipairs(answer.problems) do
      local id = item.file .. ":" .. item.line .. ":" .. item.col .. ":" .. item.msg
      if not seen[id] then
        seen[id] = true
        out[#out + 1] = item
      end
    end
  end
  table.sort(
    out,
    function(a: Problem, b: Problem): boolean
      if a.file ~= b.file then
        return a.file < b.file
      end
      return a.line < b.line
    end
  )
  return out
end

return M
