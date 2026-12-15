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
-- program. The build compiles the Teal files that paw ships (`M.build`), and
-- a load takes their Lua from the folders of `built_dirs`, so the kernel
-- loads the compiler only for a file that paw does not ship. A load does
-- not check the types: it checks the file alone,
-- without the declarations of the runtime, so the type environment of a
-- check is not made and not kept. A file with type errors loads, and
-- `paw.lang.check` and `:checkhealth teal` give its errors. The Lua of an
-- `is` depends on its type, so a file whose `is` names a type of another
-- module is compiled with the types.
--
-- This module is written in Teal too: the build compiles it to Lua, so it
-- does not need itself to load.
local api = require("paw.api")
local fs = require("paw.fs")
local util = require("paw.util")
local limit = require("paw.limit")
local registry = require("paw.registry")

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
--- from the Lua that the build made, and the files of `compiled` that a
--- load compiled with the types of the runtime.
local record Stats
  compiled: integer
  cached: integer
  built: integer
  typed: integer
end

--- What `check` found: a place in a file, the message, and its kind,
--- "error" or "warning".
local record Problem
  file: string
  line: integer
  col: integer
  msg: string
  kind: string
end

--- What `check` takes besides the files. `loader`: check as a load finds
--- modules, along `package.path` and in the runtime built into the
--- program, in place of tlconfig.lua. `compare`: also report each file
--- outside the runtime (which the build compiles with the types) whose Lua
--- at load differs from its Lua with the types, or that a load compiles
--- with the types.
local record CheckOptions
  root: string
  include: {string}
  loader: boolean
  compare: boolean
end

--- The Teal configuration of a source tree (tlconfig.lua).
local record Config
  include_dir: {string}
  global_env_def: string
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
  type Config = Config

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
--- files taken from the Lua that the build made, and files compiled with the
--- types.
M.stats = {compiled = 0, cached = 0, built = 0, typed = 0}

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

-- The parts of Teal's compiler (runtime/lua/tl.lua) that this module uses.
-- The compiler is a Lua file with no declarations of its own here.
local record Opaque
end
local record Operator
  op: string
end
local record TealType
  typename: string
  resolved: TealType
  types: {TealType}
end
local record Node
  kind: string
  op: Operator
  e2: Node
  casttype: TealType
  typename: string
  y: integer
end
local record TealEnv
  modules: {string: Opaque}
  loaded: {string: CheckResult}
end
local record TealError
  filename: string
  y: integer
  x: integer
  msg: string
end
local record EnvDefaults
  feat_lax: string
  feat_arity: string
  gen_target: string
  gen_compat: string
end
local record EnvOptions
  defaults: EnvDefaults
  predefined_modules: {string}
end
local record CheckResult
  ast: Node
  syntax_errors: {TealError}
  type_errors: {TealError}
  warnings: {TealError}
end
local record File
  read: function(File, string): string
  close: function(File)
end
local type Search = function(string, boolean): string, File
local record TL
  path: string
  generate: function(Node, string): string, string
  new_env: function(EnvOptions): TealEnv, string
  check_file: function(string, TealEnv): CheckResult, string
  check_string: function(string, TealEnv, string): CheckResult
  search_module: Search
end

local tl: TL -- the compiler, loaded the first time a `.tl` file is not in the cache

local function teal(): TL
  tl = tl or (require as function(string): TL)("tl")
  return tl
end

-- Lua 5.1 as LuaJIT runs it, without the compatibility code for 5.3.
local GEN_TARGET = "5.1"

--- The version of runtime/lua/tl.lua and of what this file asks of it: a
--- change of the Lua that a compile of a file alone makes changes it. The
--- key of the cache adds the hash of the types of the runtime, which a
--- compile with the types reads.
local TEAL_VERSION = "0.24.8/3"

--- A new environment. `lax` is "on" for a file checked alone, whose modules
--- are not found.
local function new_env(compiler: TL, lax: string, predefined?: {string}): TealEnv
  return assert(
    compiler.new_env(
      {
        defaults = {feat_lax = lax, feat_arity = "on", gen_target = GEN_TARGET, gen_compat = "off"},
        predefined_modules = predefined,
      }
    )
  )
end

-- Where a check finds a module: along `package.path` (an extension's own
-- modules, the user's), then in the runtime built into the program, which
-- has the declarations of runtime/types. In the order of `tl`: declarations
-- (`.d.tl`) first, then `.tl`, then Lua (which has no types).
local function search(name: string, all: boolean): string, File
  local slashed = name:gsub("%.", "/")
  local function built(file: string): string, File
    local text = api.runtime_file(file)
    if not text then
      return nil
    end
    local f: File = {read = function(): string return text end, close = function() end}
    return "runtime/" .. file, f
  end
  for _, kind in ipairs(all and {".d.tl", ".tl", ".lua"} or {".tl"}) do
    for template in package.path:gmatch("[^;]+") do
      local file = template:gsub("%.lua$", kind):gsub("%?", slashed)
      local f = io.open(file, "rb")
      if f then
        return file, f as File
      end
    end
    local dir = kind == ".d.tl" and "types/" or "lua/"
    local file, f = built(dir .. slashed .. kind)
    if not file then
      file, f = built(dir .. slashed .. "/init" .. kind)
    end
    if file then
      return file, f
    end
  end
  return nil
end

--- The module search of a file checked alone: it finds no module.
local function nowhere(): string, File
  return nil
end

--- Run `fn` with `finder` as the compiler's way to find modules.
local function searching<T>(compiler: TL, finder: Search, fn: function(): T): T
  local saved = compiler.search_module
  compiler.search_module = finder
  local ok, got = pcall(fn)
  compiler.search_module = saved
  if not ok then
    error(got, 0)
  end
  return got as T
end

local function at(e: TealError): string
  return string.format("%d:%d: %s", e.y, e.x, e.msg)
end

--- Whether a file checked alone cannot know `t`: a name of a type of
--- another module.
local function foreign(t: TealType): boolean
  if t.typename == "nominal" then
    return t.resolved == nil
  end
  for _, member in ipairs(t.types or {}) do
    if foreign(member) then
      return true
    end
  end
  return false
end

--- The line of the first `is` under `node` whose type is from another
--- module, or nil. The Lua of such an `is` depends on what the type is: a
--- function, an enum, a record with `where`.
local function foreign_is(node: Node, seen: {Node: boolean}): integer
  seen[node] = true
  if node.kind == "op" and node.op.op == "is" and foreign(node.e2.casttype) then
    return node.y
  end
  for _, child in pairs(node as {string: Node}) do
    if type(child) == "table" and child.typename == nil and not seen[child] then
      local line = foreign_is(child, seen)
      if line then
        return line
      end
    end
  end
end

--- The Lua of a Teal file checked alone, without the types of the runtime,
--- or the error of its syntax. `foreign` is the line of the first `is` that
--- needs the types of another module.
local record Alone
  code: string
  err: string
  foreign: integer
end

local function alone(compiler: TL, source: string, path: string): Alone
  local result = searching(
    compiler, nowhere, function(): CheckResult return compiler.check_string(source, new_env(compiler, "on"), path) end
  )
  if #result.syntax_errors > 0 then
    return {err = at(result.syntax_errors[1])}
  end
  local code, err = compiler.generate(result.ast, GEN_TARGET)
  return {code = code, err = err, foreign = foreign_is(result.ast, {})}
end

--- The Lua of a Teal file checked with the global `paw` and the modules a
--- load finds. The environment goes when the compile ends.
local function with_types(compiler: TL, source: string, path: string): string, string
  local result = searching(
    compiler,
    search,
    function(): CheckResult return compiler.check_string(source, new_env(compiler, "off", {"paw"}), path) end
  )
  if #result.syntax_errors > 0 then
    return nil, at(result.syntax_errors[1])
  end
  return compiler.generate(result.ast, GEN_TARGET)
end

M.add(
  "tl",
  {
    name = "teal",
    version = TEAL_VERSION .. "/" .. tostring(api.env().teal_types),
    built_version = TEAL_VERSION,
    compile = function(source: string, path: string): string, string
      local compiler = teal()
      return limit.unhurried(
        function(): (string, string)
          local lua = alone(compiler, source, path)
          if not lua.foreign then
            return lua.code, lua.err
          end
          M.stats.typed = M.stats.typed + 1
          return with_types(compiler, source, path)
        end
      )
    end,
  }
)

--- Compile the Teal file `file` alone, as a load compiles it, into the
--- folder `out`. Gives nil, or the error as "line:col: message".
local function build_file(compiler: TL, spec: Spec, file: string, out: string): string
  local source = fs.read(file)
  if not source then
    return "1:1: cannot open the file"
  end
  local lua = alone(compiler, source, file)
  if lua.err then
    return lua.err
  end
  if lua.foreign then
    return lua.foreign .. ":1: this `is` names a type of another module, so a load compiles the file with the types"
  end
  local ok, why = util.write_file(out .. "/" .. built_name(spec, source), lua.code)
  if not ok then
    return "1:1: " .. tostring(why)
  end
end

--- Compile the Teal `files` that paw ships into the folder `dir`, for
--- `built_dirs`: each file alone, as a load compiles it, to
--- `<dir>/tl/<key>.lua`. A syntax error is a problem, and so is a file that
--- a load compiles with the types (an `is` that names a type of another
--- module). Returns the count of files written and the problems.
function M.build(files: {string}, dir: string): integer, {Problem}
  local compiler = teal()
  local spec = M.compilers:get("tl")
  local out = dir .. "/tl"
  os.execute("mkdir -p " .. util.shell_quote(out))
  local problems: {Problem} = {}
  for _, file in ipairs(files) do
    local err = build_file(compiler, spec, file, out)
    if err then
      local line, col, msg = err:match("^(%d+):(%d+): (.*)$")
      problems[#problems + 1] = {
        file = file,
        line = math.tointeger(tonumber(line)) or 1,
        col = math.tointeger(tonumber(col)) or 1,
        msg = msg or err,
        kind = "error",
      }
    end
  end
  return #files - #problems, problems
end

--- Whether `file` is in `runtime/lua/<dir>`: a module of the runtime,
--- which the build compiles with the types.
local function in_runtime(file: string, dir: string): boolean
  return (file:find("^runtime/lua/" .. dir) or file:find("/runtime/lua/" .. dir, 1, true)) ~= nil
end

-- Whether `problem` is the shadow of the global `paw` in a module of the
-- runtime. These modules take the global through `partial.Paw`, because a
-- declaration cannot name the global: the check does not count it.
local function takes_global(problem: Problem): boolean
  return problem.kind == "warning"
    and problem.msg == "variable shadows previous declaration of 'paw'"
    and in_runtime(problem.file, "paw/")
end

--- The Teal configuration of the source tree (tlconfig.lua): the
--- directories with declarations and modules (`include_dir`), and the file
--- that declares the global names (`global_env_def`).
function M.tlconfig(root?: string): Config
  local chunk = loadfile((root or ".") .. "/tlconfig.lua")
  local ok, config = pcall(chunk or function(): Config return {} end)
  return ok and config is Config and config or {}
end

--- The problems of the Lua that a load makes of `file`, against `typed`,
--- the Lua of its check.
local function compare(compiler: TL, file: string, typed: string): {Problem}
  local source = fs.read(file)
  if not source then
    return {}
  end
  local lua = alone(compiler, source, file)
  local out: {Problem} = {}
  if lua.foreign then
    out[#out + 1] = {
      file = file,
      line = lua.foreign,
      col = 1,
      msg = "a load compiles this file with the types: this `is` names a type of another module",
      kind = "error",
    }
  end
  if lua.code ~= typed then
    out[#out + 1] = {
      file = file,
      line = 1,
      col = 1,
      msg = "the Lua that a load makes differs from the Lua with the types",
      kind = "error",
    }
  end
  return out
end

--- The directories of modules for a check of the source tree: those of
--- tlconfig.lua, then `include`, as a `package.path`.
local function tree_path(config: Config, include: {string}): string
  local path: {string} = {}
  for _, list in ipairs({config.include_dir or {}, include or {}}) do
    for _, dir in ipairs(list) do
      path[#path + 1] = dir .. "/?.lua"
      path[#path + 1] = dir .. "/?/init.lua"
    end
  end
  return table.concat(path, ";")
end

--- Check the types of `.tl` files, as `tl check` does with the source
--- tree's tlconfig.lua, or as a load finds modules with `opts.loader`.
--- `opts.include` adds directories to look for modules in. Returns a list
--- of `{ file, line, col, msg, kind }`, kind "error" or "warning", sorted
--- by file and line: empty when all is well. The type environment goes
--- when the check ends.
function M.check(files: {string}, opts?: CheckOptions): {Problem}
  opts = opts or {}
  local compiler = teal()
  local config: Config = opts.loader and {global_env_def = "paw"} or M.tlconfig(opts.root)
  local saved = compiler.path
  compiler.path = tree_path(config, opts.include)
  local out: {Problem} = {}
  local seen: {string: boolean} = {}
  local function add(item: Problem)
    -- A module two files require is checked once, and said once.
    local id = item.file .. ":" .. item.line .. ":" .. item.col .. ":" .. item.msg
    if not seen[id] and not takes_global(item) then
      seen[id] = true
      out[#out + 1] = item
    end
  end
  local function each_file(): boolean
    local env = new_env(compiler, "off", config.global_env_def and {config.global_env_def} or nil)
    for _, file in ipairs(files) do
      local result, why = compiler.check_file(file, env)
      if not result then
        add({file = file, line = 1, col = 1, msg = tostring(why), kind = "error"})
      else
        for _, list in ipairs(
          {{result.syntax_errors, "error"}, {result.type_errors, "error"}, {result.warnings, "warning"}}
        ) do
          for _, e in ipairs(list[1] or {}) do
            add({file = e.filename or file, line = e.y, col = e.x, msg = e.msg, kind = list[2]})
          end
        end
        if opts.compare and #result.syntax_errors == 0 and not in_runtime(file, "") then
          local typed = compiler.generate(result.ast, GEN_TARGET)
          for _, item in ipairs(compare(compiler, file, typed)) do
            add(item)
          end
        end
      end
    end
    return true
  end
  -- On an error, `done` is its message.
  local ok, done = pcall(
    function(): boolean
      if opts.loader then
        return searching(compiler, search, each_file)
      end
      return each_file()
    end
  )
  compiler.path = saved
  if not ok then
    out[#out + 1] = {file = files[1] or "?", line = 1, col = 1, msg = tostring(done), kind = "error"}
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
