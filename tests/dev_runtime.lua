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
      string.format("rm -rf '%s' && mkdir -p '%s/runtime/lua' '%s/runtime/types' '%s/out/lua'", root, root, root, root)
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

test(
  "dev-runtime: a stale declaration stops the strict compile, the switch makes the Lua, and a syntax error stops both",
  function()
    if not sh("command -v luajit > /dev/null") then return "no luajit on the PATH" end
    local cases = {
      { "strict", STALE, false, false, "invalid key 'newname'" },
      { "lenient", STALE, true, true, "invalid key 'newname'" },
      { "syntax", "local x =\n", true, false, nil },
    }
    for _, case in ipairs(cases) do
      local name, source, lenient, made, said = case[1], case[2], case[3], case[4], case[5]
      local root = scratch_runtime(name, source)
      local ok, log = compile(root, lenient)
      eq(ok, made, name .. ": the compile goes on only when the Lua is made")
      if said then eq(log:find(said, 1, true) ~= nil, true, name .. ": the error names the missing key") end
      eq(sh("test -e '" .. root .. "/out/lua/probe.lua'"), made, name .. ": the Lua is made")
    end
  end
)
