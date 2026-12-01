-- The names of the selection: no code of the runtime, of an extension or of
-- a test reads the selection through the names that `paw.selection` took
-- over: `keymap.selection()`, `last_selection`, `with_selection`,
-- `keymap.visual` and `last_visual`. A selection is a set of members
-- (`paw.selection.get`, `span`, `extent`, `last`, `with`), and the keymap
-- holds none of it. The test of this rule writes the old names, so the
-- rule skips it.
local zoom = dofile("tools/lint/zoom.lua")

local M = {}

M.allowed = "tools/lint/selection-allowed.txt"
M.ok = function() return "the selection is read through paw.selection only" end
M.what =
  "an old name of the selection (`keymap.selection()`, `last_selection`, `with_selection`, `keymap.visual`, `last_visual`)"
M.fix =
  "Use paw.selection: get() for the open set, span(set) or extent() for its region, last() for '<,'> and gv, with() to run with a set"

--- The old names, as Lua patterns.
local OLD = {
  "keymap%(?%)?%.selection%s*%(",
  "last_selection%s*%(",
  "with_selection%s*%(",
  "keymap%(?%)?%.visual%f[^%w_]",
  "last_visual%f[^%w_]",
}

function M.wants(path)
  if path == "tests/lint.lua" then return false end
  if zoom.code(path) then return true end
  return path:match("%.lua$") ~= nil and (path:match("^tests/") ~= nil or path:match("^extensions/") ~= nil)
end

--- The lines of a text that use an old name. What follows `--` on a line
--- is a comment, and is left out.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local code = line:gsub("%-%-.*$", "")
    for _, pattern in ipairs(OLD) do
      for _ in code:gmatch(pattern) do
        out[#out + 1] = n
      end
    end
  end
  return out
end

return M
