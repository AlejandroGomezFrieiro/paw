-- The time limit on Lua wraps no function of the kernel: no code of
-- runtime/lua/paw/limit.tl puts a wrapper in the place of a function of
-- `paw.api` (`api.render = ...`, `api[name] = ...`, a cast of `api` to a
-- table that can take a wrapper), and none calls `unhurried` on one. The
-- kernel holds the deadline back for its own work (`watchdog::outside`), and
-- a wait costs no processor time, so a list of the functions that wait
-- grows out of date with each new one.
local M = {}

M.FILE = "runtime/lua/paw/limit.tl"

M.ok = function() return "the time limit wraps no function of paw.api" end

function M.wants(path) return path == M.FILE end

--- The patterns of a wrapper, each with the words of its problem.
local WRAPS = {
  { "api%s*%.%s*[%w_]+%s*=[^=]", "puts a value in the place of a function of paw.api" },
  { "api%s*%b[]%s*=[^=]", "puts a value in the place of a function of paw.api" },
  { "api%s+as%s", "casts paw.api to a table that can take a wrapper" },
  { "unhurried%s*%(%s*api%s*[%.%[]", "calls unhurried on a function of paw.api" },
}

--- The problems of the text of limit.tl: one line for each wrapper, as
--- `<path>:<line>: <message>`. What follows `--` on a line is a comment.
function M.check_text(path, text)
  local problems = {}
  local number = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    number = number + 1
    local code = line:gsub("%-%-.*$", "")
    for _, wrap in ipairs(WRAPS) do
      if code:match(wrap[1]) then
        problems[#problems + 1] = string.format(
          "%s:%d: the time limit %s: the kernel holds the deadline back for its own work (watchdog::outside), and a wait costs no time",
          path,
          number,
          wrap[2]
        )
      end
    end
  end
  return problems
end

function M.check(ctx, mode)
  if mode then return nil end
  local problems = {}
  for _, path in ipairs(ctx.files) do
    for _, problem in ipairs(M.check_text(path, ctx.read(path))) do
      problems[#problems + 1] = problem
    end
  end
  if #ctx.files == 0 then problems[1] = "no " .. M.FILE .. ": run it at the top of the tree" end
  return problems
end

return M
