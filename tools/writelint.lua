-- The check of the writes of files: no code of the runtime or of an
-- extension writes, renames or removes a file with Lua's own `io.open(..,
-- "w")`, `io.open(.., "a")`, `os.rename` or `os.remove`. The kernel's
-- functions do that (`paw.api.fs_create`, `fs_move`, `fs_copy`,
-- `fs_trash`, `fs_remove`, `sound_write`, `midi2_write` and the others):
-- they claim each path that they change, so that paw does not ask about
-- its own file as a change from outside. It reads text only, so plain
-- LuaJIT runs it (the pre-commit hook and the flake's `zoomlint` check),
-- and so does paw (the suite's tests/writelint.lua).
--
--   luajit tools/writelint.lua          check the code against the allow-list
--   luajit tools/writelint.lua counts   print the uses of today, in the format of the allow-list
--
-- tools/writelint-allowed.txt holds one line `<file> <count> <reason>` for
-- each file that keeps such a write with a reason: it writes only outside
-- a project folder (a cache, the state folder, a temporary file). It works
-- as the list of tools/zoomlint.lua: a count that goes up fails, and a
-- count that goes down fails until its line is made smaller. Tests are
-- not checked.
local zoomlint = dofile("tools/zoomlint.lua")

local M = {}

M.ALLOWED = "tools/writelint-allowed.txt"

--- The writes in a text: the line of each. `os.rename(` and `os.remove(`,
--- and `io.open(` whose second argument is a mode that writes (`"w"`,
--- `"a"`, `"wb"`, `"a+"` and so on). What follows `--` on a line is a
--- comment, and is left out.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local code = line:gsub("%-%-.*$", "")
    for _ in code:gmatch("os%.rename%s*%(") do
      out[#out + 1] = n
    end
    for _ in code:gmatch("os%.remove%s*%(") do
      out[#out + 1] = n
    end
    for args in code:gmatch("io%.open%s*(%b())") do
      if args:match(",%s*[\"'][wa]") then out[#out + 1] = n end
    end
  end
  return out
end

local WRITES = {
  allowed = M.ALLOWED,
  own = {},
  uses = M.uses,
  what = 'a write of a file by Lua (`io.open(.., "w")`, `io.open(.., "a")`, `os.rename`, `os.remove`)',
  fix = "Write through the kernel (paw.util.write_file, paw.api.fs_create, fs_move, fs_copy, fs_trash, fs_remove, sound_write),"
    .. " which claims the path, or name a file that never reaches a project folder in "
    .. M.ALLOWED
    .. " with its reason",
}

--- The problems under `root`: each a line of text. Empty when all is well.
function M.check(root) return zoomlint.scan(root, WRITES) end

--- The uses of today, as lines of the allow-list (with no reason).
function M.counts(root) return zoomlint.scan_counts(root, WRITES) end

if arg and arg[0] and arg[0]:match("writelint%.lua$") and not paw then
  if arg[1] == "counts" then
    print(table.concat(M.counts("."), "\n"))
    os.exit(0)
  end
  local problems = M.check(".")
  if #problems > 0 then
    io.stderr:write(table.concat(problems, "\n") .. "\n")
    os.exit(1)
  end
  print("writelint: Lua writes files only through the kernel, or outside a project folder")
end

return M
