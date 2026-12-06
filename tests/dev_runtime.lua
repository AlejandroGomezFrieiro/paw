-- tools/dev-runtime.lua on a small scratch runtime: a kept declaration that
-- lacks a name that a Teal module uses stops the strict compile, and the
-- switch that `tools/apidoc.sh regen` sets lets the Lua be made.
local T = ...
local test, eq = T.test, T.eq

local function sh(command)
  local code = os.execute(command)
  return code == 0 or code == true
end

local function scratch_runtime(name, module_source)
  local root = T.scratch .. "/" .. name
  local checkout = os.getenv("PAW_ROOT")
  assert(
    sh(
      string.format(
        "rm -rf '%s' && mkdir -p '%s/runtime/lua' '%s/runtime/types' '%s/out/lua'",
        root,
        root,
        root,
        root,
        root
      )
    )
  )
  assert(sh(string.format("ln -s '%s/runtime/lua/tl.lua' '%s/runtime/lua/tl.lua'", checkout, root)))
  T.write_file(root .. "/runtime/types/paw.d.tl", "global record paw\nend\n")
  T.write_file(root .. "/runtime/types/dep.d.tl", "local record dep\n   old: number\nend\nreturn dep\n")
  T.write_file(root .. "/runtime/lua/probe.tl", module_source)
  return root
end

local function compile(root, lenient)
  local log = root .. "/log.txt"
  local command = string.format(
    "cd '%s' && %sluajit '%s/tools/dev-runtime.lua' '%s/out' > '%s' 2>&1",
    root,
    lenient and "PAW_TEAL_STALE_DECLARATIONS=1 " or "",
    os.getenv("PAW_ROOT"),
    root,
    log
  )
  return sh(command), T.read_file(log)
end

local STALE = 'local dep = require("dep")\nlocal record M\n   n: number\nend\nreturn { n = dep.newname } as M\n'

test("dev-runtime: a declaration that lacks a name of the source stops the compile", function()
  if not sh("command -v luajit > /dev/null") then return "no luajit on the PATH" end
  local root = scratch_runtime("strict", STALE)
  local ok, log = compile(root, false)
  eq(ok, false, "the compile fails")
  eq(log:find("invalid key 'newname'", 1, true) ~= nil, true, "the error names the missing key")
  eq(sh("test -e '" .. root .. "/out/lua/probe.lua'"), false, "no Lua is made")
end)

test("dev-runtime: the stale-declarations switch makes the Lua and reports the error", function()
  if not sh("command -v luajit > /dev/null") then return "no luajit on the PATH" end
  local root = scratch_runtime("lenient", STALE)
  local ok, log = compile(root, true)
  eq(ok, true, "the compile goes on")
  eq(log:find("invalid key 'newname'", 1, true) ~= nil, true, "the error is still said")
  eq(sh("test -e '" .. root .. "/out/lua/probe.lua'"), true, "the Lua is made")
end)

test("dev-runtime: a syntax error stops the compile also with the switch", function()
  if not sh("command -v luajit > /dev/null") then return "no luajit on the PATH" end
  local root = scratch_runtime("syntax", "local x =\n")
  local ok = compile(root, true)
  eq(ok, false, "the compile fails")
  eq(sh("test -e '" .. root .. "/out/lua/probe.lua'"), false, "no Lua is made")
end)
