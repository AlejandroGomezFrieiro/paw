-- The time axis: no code of the runtime or of an extension turns beats into
-- columns, or columns into beats, by its own `* zoom` or `/ zoom`. The time
-- axis (runtime/lua/paw/axis.tl) does that, with one rule for each row, the
-- ruler, the playhead and the mouse, so that all of them agree on the
-- column of a beat. The allow-list gives each file that keeps such a use
-- with a reason (pixels, not cells; the spacing of a score). Tests are not
-- checked: a test finds a cell as it likes.
local M = {}

M.allowed = "tools/lint/zoom-allowed.txt"
M.ok = function() return "every beat goes to a column through the time axis" end
M.what = "`* zoom` or `/ zoom`"
M.fix = "Put the beat on the time axis (paw.axis: x_of, beat_of, range, cells, beats) so that it takes"
  .. " the column that the ruler gives it"

--- True for a Lua or Teal file of the runtime or of an extension that is
--- not a test of an extension and not vendored code. Other rules reuse it.
function M.code(path)
  if not (path:match("^runtime/lua/") or path:match("^extensions/")) then return false end
  if not (path:match("%.lua$") or path:match("%.tl$")) then return false end
  if path:match("^extensions/[^/]+/tests[^/]*%.lua$") or path:match("^extensions/[^/]+/tests/") then return false end
  return path ~= "runtime/lua/tl.lua" and path:sub(1, #"runtime/lua/compat53/") ~= "runtime/lua/compat53/"
end

function M.wants(path) return M.code(path) and path ~= "runtime/lua/paw/axis.tl" end

--- The uses of `* zoom` and `/ zoom` in a text: the line of each. A name
--- counts when its last part is `zoom` or ends in `_zoom` (`paw.opt.zoom`,
--- `g.zoom`, `note_zoom`); `vzoom` (the rows of a part) does not. What
--- follows `--` on a line is a comment, and is left out.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local code = line:gsub("%-%-.*$", "")
    for name in code:gmatch("[*/]%s*%(?%s*([%w_%.]+)") do
      if name == "zoom" or name:match("[%._]zoom$") then out[#out + 1] = n end
    end
  end
  return out
end

return M
