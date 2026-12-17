-- The folders of paw: Lua reads them only from `paw.api.env()` (`data_dir`,
-- `state_dir`, `cache_dir`), which the kernel resolves once from the XDG
-- variables and `--clean` (ADR 0197). A read of an `XDG_*` variable in
-- runtime/ or extensions/ finds a folder that can differ from the kernel's.
-- The allow-list gives each read that is not a folder of paw, with its reason.
local zoom = dofile("tools/lint/zoom.lua")

local M = {}

M.allowed = "tools/lint/xdg-allowed.txt"
M.ok = function() return "Lua reads the folders of paw from paw.api.env()" end
M.what = 'a read of an XDG variable (`os.getenv("XDG_...")`)'
M.fix = "Read the folders of paw from paw.api.env() (data_dir, state_dir, cache_dir)."
  .. " If the variable is not a folder of paw, give the file a line in tools/lint/xdg-allowed.txt with the reason"

M.wants = zoom.code

--- The reads of an XDG variable in a text: the line of each. What follows
--- `--` on a line is a comment, and is left out.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local code = line:gsub("%-%-.*$", "")
    for _ in code:gmatch("getenv%(%s*[\"']XDG_") do
      out[#out + 1] = n
    end
  end
  return out
end

return M
