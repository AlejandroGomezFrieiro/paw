local M = {}

local function lines_of(command)
  local out = {}
  local pipe = assert(io.popen(command))
  for line in pipe:lines() do
    out[#out + 1] = line
  end
  pipe:close()
  return out
end

local function quote(text) return "'" .. text:gsub("'", "'\\''") .. "'" end

local function replace_prefix(text, prefix, with)
  if text:sub(1, #prefix) == prefix then return with .. text:sub(#prefix + 1) end
  return text
end

--- The Lua of each `.tl` module under `root`, made as crates/paw-core/build.rs
--- makes it, by its path relative to `root`,
--- and the errors as sorted `file:line:col: message` lines.
function M.compile(root, types, lenient)
  local tl = dofile(root .. "/tl.lua")
  tl.path = table.concat({
    types .. "/?.lua",
    types .. "/?/init.lua",
    root .. "/?.lua",
    root .. "/?/init.lua",
  }, ";")
  local env = assert(tl.new_env({
    defaults = { feat_lax = "off", feat_arity = "on", gen_target = "5.1", gen_compat = "off" },
    predefined_modules = { "paw" },
  }))
  local modules = lines_of("find " .. quote(root) .. " -name '*.tl' | sort")
  local results = {}
  for _, path in ipairs(modules) do
    results[path] = tl.check_file(path, env)
  end
  local errors = {}
  for path, result in pairs(env.loaded) do
    local shown = replace_prefix(replace_prefix(path, root, "runtime/lua"), types, "runtime/types")
    for _, list in ipairs({ "syntax_errors", "type_errors" }) do
      for _, e in ipairs(result[list] or {}) do
        errors[#errors + 1] = string.format("%s:%d:%d: %s", shown, e.y, e.x, e.msg)
      end
    end
  end
  table.sort(errors)
  local compiled = {}
  local syntax = false
  for _, result in pairs(env.loaded) do
    if #(result.syntax_errors or {}) > 0 then syntax = true end
  end
  if #errors == 0 or (lenient and not syntax) then
    for _, path in ipairs(modules) do
      compiled[path:sub(#root + 2)] = tl.generate(results[path].ast, "5.1")
    end
  end
  return compiled, errors
end

if ... == "module" then return M end

local out = assert(arg and arg[1], "usage: luajit tools/dev-runtime.lua <out>")
local lenient = os.getenv("PAW_TEAL_STALE_DECLARATIONS") ~= nil
local compiled, errors = M.compile("runtime/lua", "runtime/types", lenient)
if #errors > 0 then
  io.stderr:write("the runtime's Teal has errors:\n", table.concat(errors, "\n"), "\n")
  if not lenient or next(compiled) == nil then
    io.stderr:write("a declaration of runtime/types that is out of date stops the runtime: run tools/apidoc.sh regen\n")
    os.exit(1)
  end
end
for rel, code in pairs(compiled) do
  local file = assert(io.open(out .. "/lua/" .. rel:gsub("%.tl$", ".lua"), "wb"))
  file:write(code)
  file:close()
end
