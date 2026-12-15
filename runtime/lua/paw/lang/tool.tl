--- The Teal side of the tool process of the Teal compiler (`paw lang`,
--- crates/paw-core/src/lang_tool.rs). It runs in a bare Lua state of its own
--- process, never in the Lua state of paw: the compiler and its type
--- environment stay out of the kernel's heap. `paw.lang` asks it for the Lua
--- of a file, for the Lua of the shipped files at build time, and for the
--- problems of a check, through `paw.api.lang_tool`.
---
--- A compile at load does not check the types: it checks the file alone,
--- without the declarations of the runtime, so the type environment of a
--- check is not made. The Lua of an `is` depends on its type, so a file
--- whose `is` names a type of another module is compiled with the types.
local type types = require("paw.types")

--- The parts of Teal's compiler (runtime/lua/tl.lua) that this module uses.
--- The compiler is a Lua file with no declarations of its own here.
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

--- The text of a file of the runtime built into the program, by its path
--- under `runtime` (`paw.api.runtime_file` in paw), or nil.
local type RuntimeFile = function(string): string

--- The Teal configuration of a source tree (tlconfig.lua).
local record Config
  include_dir: {string}
  global_env_def: string
end

local record M
end

local tl = (require as function(string): TL)("tl")

--- Lua 5.1 as LuaJIT runs it, without the compatibility code for 5.3.
local GEN_TARGET = "5.1"

local function read(path: string): string
  local file = io.open(path, "rb")
  if not file then
    return nil
  end
  local text = file:read("*a")
  file:close()
  return text
end

--- A new environment. `lax` is "on" for a file checked alone, whose modules
--- are not found.
local function new_env(lax: string, predefined?: {string}): TealEnv
  return assert(
    tl.new_env(
      {
        defaults = {feat_lax = lax, feat_arity = "on", gen_target = GEN_TARGET, gen_compat = "off"},
        predefined_modules = predefined,
      }
    )
  )
end

--- Where a check finds a module: along `package.path` (an extension's own
--- modules, the user's), then in the runtime built into the program, which
--- has the declarations of runtime/types. In the order of `tl`:
--- declarations (`.d.tl`) first, then `.tl`, then Lua (which has no types).
local function finder(runtime_file: RuntimeFile): Search
  local function built(file: string): string, File
    local text = runtime_file(file)
    if not text then
      return nil
    end
    local f: File = {read = function(): string return text end, close = function() end}
    return "runtime/" .. file, f
  end
  return function(name: string, all: boolean): string, File
    local slashed = name:gsub("%.", "/")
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
end

--- The module search of a file checked alone: it finds no module.
local function nowhere(): string, File
  return nil
end

--- Run `fn` with `search` as the compiler's way to find modules.
local function searching<T>(search: Search, fn: function(): T): T
  local saved = tl.search_module
  tl.search_module = search
  local ok, got = pcall(fn)
  tl.search_module = saved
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

local function alone(source: string, path: string): Alone
  local result = searching(nowhere, function(): CheckResult return tl.check_string(source, new_env("on"), path) end)
  if #result.syntax_errors > 0 then
    return {err = at(result.syntax_errors[1])}
  end
  local code, err = tl.generate(result.ast, GEN_TARGET)
  return {code = code, err = err, foreign = foreign_is(result.ast, {})}
end

--- The Lua of a Teal file checked with the global `paw` and the modules a
--- load finds. The environment goes when the compile ends.
local function with_types(search: Search, source: string, path: string): string, string
  local result = searching(
    search, function(): CheckResult return tl.check_string(source, new_env("off", {"paw"}), path) end
  )
  if #result.syntax_errors > 0 then
    return nil, at(result.syntax_errors[1])
  end
  return tl.generate(result.ast, GEN_TARGET)
end

--- The Lua of one file as a load needs it: alone, or with the types when
--- an `is` names a type of another module.
local function compile(request: types.LangRequest, search: Search): types.LangAnswer
  local lua = alone(request.source, request.file)
  if not lua.foreign then
    return {code = lua.code, error = lua.err}
  end
  local code, err = with_types(search, request.source, request.file)
  return {code = code, error = err, typed = true}
end

--- A problem of `file` from an error as "line:col: message".
local function problem_at(file: string, err: string): types.LangProblem
  local line, col, msg = err:match("^(%d+):(%d+): (.*)$")
  return {
    file = file,
    line = math.tointeger(tonumber(line)) or 1,
    col = math.tointeger(tonumber(col)) or 1,
    msg = msg or err,
    kind = "error",
  }
end

--- The Lua of each shipped file, each compiled alone, as a load compiles
--- it. A syntax error is a problem, and so is a file that a load compiles
--- with the types (an `is` that names a type of another module).
local function build(request: types.LangRequest): types.LangAnswer
  local answer: types.LangAnswer = {built = {}, problems = {}}
  for _, file in ipairs(request.files) do
    local source = read(file)
    local lua = source and alone(source, file)
    if not lua then
      table.insert(answer.problems, problem_at(file, "1:1: cannot open the file"))
    elseif lua.err then
      table.insert(answer.problems, problem_at(file, lua.err))
    elseif lua.foreign then
      table.insert(
        answer.problems,
        problem_at(
          file,
          lua.foreign .. ":1: this `is` names a type of another module, so a load compiles the file with the types"
        )
      )
    else
      table.insert(answer.built, {file = file, code = lua.code})
    end
  end
  return answer
end

--- Whether `file` is in `runtime/lua/<dir>`: a module of the runtime,
--- which the build compiles with the types.
local function in_runtime(file: string, dir: string): boolean
  return (file:find("^runtime/lua/" .. dir) or file:find("/runtime/lua/" .. dir, 1, true)) ~= nil
end

--- Whether `problem` is the shadow of the global `paw` in a module of the
--- runtime. These modules take the global through `partial.Paw`, because a
--- declaration cannot name the global: the check does not count it.
local function takes_global(problem: types.LangProblem): boolean
  return problem.kind == "warning"
    and problem.msg == "variable shadows previous declaration of 'paw'"
    and in_runtime(problem.file, "paw/")
end

--- The Teal configuration of the source tree in `root` (tlconfig.lua): the
--- directories with declarations and modules (`include_dir`), and the file
--- that declares the global names (`global_env_def`).
local function tlconfig(root: string): Config
  local chunk = loadfile((root or ".") .. "/tlconfig.lua")
  local ok, config = pcall(chunk or function(): Config return {} end)
  return ok and config is Config and config or {}
end

--- The problems of the Lua that a load makes of `file`, against `typed`,
--- the Lua of its check.
local function compare(file: string, typed: string): {types.LangProblem}
  local source = read(file)
  if not source then
    return {}
  end
  local lua = alone(source, file)
  local out: {types.LangProblem} = {}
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

--- The problems of the files of a check, as `tl check` finds them with
--- the source tree's tlconfig.lua, or as a load finds modules with
--- `loader`, sorted by file and line.
local function check(request: types.LangRequest, search: Search): types.LangAnswer
  local files = request.files
  local config: Config = request.loader and {global_env_def = "paw"} or tlconfig(request.root)
  tl.path = tree_path(config, request.include)
  local out: {types.LangProblem} = {}
  local seen: {string: boolean} = {}
  local function add(item: types.LangProblem)
    local id = item.file .. ":" .. item.line .. ":" .. item.col .. ":" .. item.msg
    if not seen[id] and not takes_global(item) then
      seen[id] = true
      out[#out + 1] = item
    end
  end
  local function each_file(): boolean
    local env = new_env("off", config.global_env_def and {config.global_env_def} or nil)
    for _, file in ipairs(files) do
      local result, why = tl.check_file(file, env)
      if not result then
        add({file = file, line = 1, col = 1, msg = tostring(why), kind = "error"})
      else
        for _, list in ipairs(
          {{result.syntax_errors, "error"}, {result.type_errors, "error"}, {result.warnings, "warning"}}
        ) do
          for _, e in ipairs(list[1] as {TealError} or {}) do
            add(
              {file = e.filename or file, line = e.y, col = e.x, msg = e.msg, kind = list[2] as types.LangProblemKind}
            )
          end
        end
        if request.compare and #result.syntax_errors == 0 and not in_runtime(file, "") then
          local typed = tl.generate(result.ast, GEN_TARGET)
          for _, item in ipairs(compare(file, typed)) do
            add(item)
          end
        end
      end
    end
    return true
  end
  local ok, done = pcall(
    function(): boolean
      if request.loader then
        return searching(search, each_file)
      end
      return each_file()
    end
  )
  if not ok then
    out[#out + 1] = {file = files[1] or "?", line = 1, col = 1, msg = tostring(done), kind = "error"}
  end
  table.sort(
    out,
    function(a: types.LangProblem, b: types.LangProblem): boolean
      if a.file ~= b.file then
        return a.file < b.file
      end
      return a.line < b.line
    end
  )
  return {problems = out}
end

--- Answer one request of paw (`paw.api.lang_tool`). `runtime_file` gives
--- the files of the runtime built into the program.
function M.serve(request: types.LangRequest, runtime_file: RuntimeFile): types.LangAnswer
  local search = finder(runtime_file)
  if request.verb == "compile" then
    return compile(request, search)
  elseif request.verb == "build" then
    return build(request)
  end
  return check(request, search)
end

return M
