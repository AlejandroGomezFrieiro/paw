-- The grid of time: no code of the runtime or of an extension does grid
-- arithmetic of its own. It does not read `opt.grid` or `opt.note_grid`,
-- round to a grid (`util.round(x, grid)`) or divide by one (`/ grid`). The
-- grid module (runtime/lua/paw/timegrid.tl) does that, with lines that start
-- again at each bar and follow the meter, the swing, the folds and the
-- scope, in whole ticks. The options (runtime/lua/paw/options.tl) and the
-- status line, which shows the setting, read the options too. Code that
-- needs a step in beats calls `paw.timegrid.step()`.
local zoom = dofile("tools/lint/zoom.lua")

local M = {}

M.allowed = "tools/lint/grid-allowed.txt"
M.ok = function() return "the grid of time is in one module" end
M.what = "grid arithmetic (`opt.grid`, `opt.note_grid`, `util.round(.., grid)`, `/ grid`)"
M.fix = "Ask the grid of time (paw.timegrid: window, next, prev, floor, nearest, steps, step) so that"
  .. " the move stops on the lines that the grid draws"

local OWN = {
  ["runtime/lua/paw/timegrid.tl"] = true,
  ["runtime/lua/paw/options.tl"] = true,
  ["runtime/lua/paw/statusline.tl"] = true,
}

function M.wants(path) return zoom.code(path) and not OWN[path] end

--- The uses of grid arithmetic in a text: the line of each. `opt.grid` and
--- `opt.note_grid` (`paw.opt.grid` too), `util.round(...)` with a name that
--- ends in `grid` in its arguments, and `/` before such a name (`/ grid`,
--- `/ s.grid`, `/ (note_grid)`). `paw.timegrid` is the module, not a grid.
--- What follows `--` on a line is a comment, and is left out.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local code = line:gsub("%-%-.*$", "")
    for _ in code:gmatch("opt%.grid%f[^%w_]") do
      out[#out + 1] = n
    end
    for _ in code:gmatch("opt%.note_grid%f[^%w_]") do
      out[#out + 1] = n
    end
    for args in code:gmatch("util%.round(%b())") do
      if args:match("[%w_]*grid%f[^%w_%.]") then out[#out + 1] = n end
    end
    for _ in code:gmatch("/%s*%(?%s*[%w_%.]-grid%f[^%w_%.]") do
      out[#out + 1] = n
    end
  end
  return out
end

return M
