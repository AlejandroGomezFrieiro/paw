--- The check of the names of the selection: no code of the runtime, of an
--- extension or of a test reads the selection through the names that
--- `paw.selection` took over: `keymap.selection()`, `last_selection`,
--- `with_selection`, `keymap.visual` and `last_visual`. A selection is a
--- set of members (`paw.selection.get`, `span`, `extent`, `last`, `with`),
--- and the keymap holds none of it. It reads text only, so plain LuaJIT
--- runs it (the pre-commit hook), and so does paw (the suite's
--- tests/selectionlint.lua).
---
---   luajit tools/selectionlint.lua     check the code
local zoomlint = dofile("tools/zoomlint.lua")

local M = {}

--- The old names, as Lua patterns.
M.OLD = {
  "keymap%(?%)?%.selection%s*%(",
  "last_selection%s*%(",
  "with_selection%s*%(",
  "keymap%(?%)?%.visual%f[^%w_]",
  "last_visual%f[^%w_]",
}

--- The lines of a text that use an old name. What follows `--` on a line
--- is a comment, and is left out.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local code = line:gsub("%-%-.*$", "")
    for _, pattern in ipairs(M.OLD) do
      for _ in code:gmatch(pattern) do
        out[#out + 1] = n
      end
    end
  end
  return out
end

--- The files to check under `root`: the runtime, the extensions and their
--- tests, and the tests of paw.
local function files(root)
  local out = zoomlint.files(root, {})
  local pipe = assert(io.popen("cd '" .. root .. "' && find tests extensions -type f -name '*.lua' 2>/dev/null | sort"))
  local seen = {}
  for _, path in ipairs(out) do
    seen[path] = true
  end
  for path in pipe:lines() do
    if not seen[path] and path ~= "tests/selectionlint.lua" then out[#out + 1] = path end
  end
  pipe:close()
  return out
end

local OLD_NAMES = {
  allowed = "tools/selectionlint-allowed.txt",
  files = files,
  uses = M.uses,
  what = "an old name of the selection (`keymap.selection()`, `last_selection`, `with_selection`, `keymap.visual`, `last_visual`)",
  fix = "Use paw.selection: get() for the open set, span(set) or extent() for its region, last() for '<,'> and gv, with() to run with a set",
}

--- The problems under `root`: each a line of text. Empty when all is well.
function M.check(root) return zoomlint.scan(root, OLD_NAMES) end

if arg and arg[0] and arg[0]:match("selectionlint%.lua$") and not paw then
  local problems = M.check(".")
  if #problems > 0 then
    io.stderr:write(table.concat(problems, "\n") .. "\n")
    os.exit(1)
  end
  print("selectionlint: the selection is read through paw.selection only")
end

return M
