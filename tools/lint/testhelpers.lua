--- A helper of the Lua tests has one home: tests/suite.lua or
--- tests/tools/helpers.lua, which give it to each test file as a field of
--- `T`. The rule refuses a function that two test files write the same way:
--- a change of that helper then needs an edit in each copy, and the copies
--- drift apart.
---
--- The rule reads each function at the top of a test file (`local function
--- name(`, at the start of a line, to its `end` at the start of a line).
--- Two functions are the same when their text is the same after the
--- numbers are left out and each run of white space is one space: a copy
--- with another default size is still a copy. A fixture of one file (its
--- `song()`) has other text in each file, so it stays local.
local M = {}

M.ok = function(count) return string.format("%d test files, no helper written in two of them", count) end

function M.wants(path)
  if path:match("^tests/[^/]+%.lua$") then return path ~= "tests/suite.lua" end
  return path:match("^extensions/[^/]+/tests[^/]*%.lua$") ~= nil
end

--- Whether the text of a function is one call of a helper of `T` with the
--- values of one file (`local function start() return T.start({ engine =
--- true }) end`): a setting of that file, not a copy of a helper.
function M.is_setting(key)
  local call = key:match("^local function [%w_]+%([^)]*%) return (T%.[%w_]+%b()) end ?$")
  return call ~= nil and not call:find("function", 1, true)
end

--- The functions at the top of a Lua text: a list of `{ name, line, key }`,
--- where `key` is the text that the comparison uses.
function M.functions(text)
  local out = {}
  local lines = {}
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    lines[#lines + 1] = line
  end
  local i = 1
  while i <= #lines do
    local name = lines[i]:match("^local function ([%w_]+)%(")
    if name then
      local first, body = i, { lines[i] }
      local one_line = lines[i]:match("%send%s*$") ~= nil and not lines[i]:match("^local function [%w_]+%(.-%)%s*$")
      if not one_line then
        repeat
          i = i + 1
          body[#body + 1] = lines[i] or ""
        until i >= #lines or (lines[i] or ""):match("^end")
      end
      local key = table.concat(body, "\n"):gsub("%-%-[^\n]*", ""):gsub("%d+%.?%d*", "0"):gsub("%s+", " ")
      if not M.is_setting(key) then out[#out + 1] = { name = name, line = first, key = key } end
    end
    i = i + 1
  end
  return out
end

--- The problems of the test files in `ctx`: one line for each function
--- that more than one file writes the same way, with the files.
function M.check(ctx, mode)
  if mode then return nil end
  local by_key, order = {}, {}
  for _, path in ipairs(ctx.files) do
    for _, fn in ipairs(M.functions(ctx.read(path))) do
      local seen = by_key[fn.key]
      if not seen then
        seen = { name = fn.name, places = {} }
        by_key[fn.key] = seen
        order[#order + 1] = fn.key
      end
      seen.places[#seen.places + 1] = path .. ":" .. fn.line
    end
  end
  local problems = {}
  for _, key in ipairs(order) do
    local seen = by_key[key]
    if #seen.places > 1 then
      problems[#problems + 1] = string.format(
        "%s: the helper `%s` is written the same way in %d test files: give it one home in"
          .. " tests/tools/helpers.lua and call it as a field of T",
        table.concat(seen.places, ", "),
        seen.name,
        #seen.places
      )
    end
  end
  table.sort(problems)
  return problems, #ctx.files
end

return M
