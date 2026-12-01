-- The writes of files: no code of the runtime or of an extension writes,
-- renames or removes a file with Lua's own `io.open(.., "w")`,
-- `io.open(.., "a")`, `os.rename` or `os.remove`. The kernel's functions do
-- that (`paw.api.fs_create`, `fs_move`, `fs_copy`, `fs_trash`, `fs_remove`,
-- `sound_write`, `midi2_write` and the others): they claim each path that
-- they change, so that paw does not ask about its own file as a change from
-- outside. The allow-list gives each file that writes only outside a
-- project folder (a cache, the state folder, a temporary file). Tests are
-- not checked.
local zoom = dofile("tools/lint/zoom.lua")

local M = {}

M.allowed = "tools/lint/write-allowed.txt"
M.ok = function() return "Lua writes files only through the kernel, or outside a project folder" end
M.what = 'a write of a file by Lua (`io.open(.., "w")`, `io.open(.., "a")`, `os.rename`, `os.remove`)'
M.fix = "Write through the kernel (paw.util.write_file, paw.api.fs_create, fs_move, fs_copy, fs_trash, fs_remove, sound_write),"
  .. " which claims the path, or name a file that never reaches a project folder in "
  .. M.allowed
  .. " with its reason"

M.wants = zoom.code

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

return M
