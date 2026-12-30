-- The tests that depend on time or on the machine. The rule refuses a new
-- test that sleeps, reads the clock or checks a speed, and a read of the
-- home folder, the user name or a path in /home, in a test file.
--
-- tools/lint/testlint-allowed.txt holds one line `<file>#<pattern> <count>
-- <reason>` for each use that is there today. A count that goes up fails:
-- rewrite the test (docs/how-to/run-the-tests.md, "Write a test that does
-- not depend on time"). A count that goes down also fails, until its line
-- is made smaller, so the list only gets shorter. A read of the machine has
-- no allow-list: each one fails. The rule also checks the clocks of the
-- product code: only the files of `M.real_time` read the wall clock
-- (`api.real_ms()`), and a budget reader there does not read the schedule
-- clock (`api.now()`). And each quarantined Rust test
-- (`#[ignore = "quarantine: <the fix>"]`) has its line in
-- tests/quarantine.txt, and each Rust line there its ignore. The window
-- (crates/paw-gui) is paused: the rule skips it until that work starts
-- again.
local M = {}

-- What counts ---------------------------------------------------------------------

--- The patterns, by the name that the allow-list uses. `find` is a plain
--- string, `match` a Lua pattern. `lessons` patterns apply to the lessons of
--- the tutor only. `machine` patterns read the machine: no count of them
--- is allowed.
M.lua_patterns = {
  { name = "api.sleep(", find = "api.sleep(" },
  { name = "api.wait(", find = "api.wait(" },
  { name = "paw.wait(", find = "paw.wait(" },
  { name = "api.now()", find = "api.now()" },
  { name = "api.real_ms(", find = "api.real_ms(" },
  { name = "os.clock(", find = "os.clock(" },
  { name = "cpu_ms(", find = "cpu_ms(" },
  { name = "T.quick(", find = "T.quick(" },
  { name = ":meter(", find = ":meter(" },
  { name = "wait=N", match = "wait%s*=%s*%d", lessons = true },
  { name = 'os.getenv("HOME")', find = 'os.getenv("HOME")', machine = true },
  { name = 'os.getenv("USER")', find = 'os.getenv("USER")', machine = true },
  { name = 'os.getenv("LOGNAME")', find = 'os.getenv("LOGNAME")', machine = true },
  { name = "/etc/passwd", find = "/etc/passwd", machine = true },
  { name = "/home/", match = "[\"']/home/", machine = true },
}
M.rust_patterns = {
  { name = "thread::sleep", find = "thread::sleep" },
  { name = "Instant::now", find = "Instant::now" },
  { name = "cpu_percent", find = "cpu_percent" },
  { name = "quiet(Duration", match = "quiet%(.*Duration" },
  { name = 'var("HOME")', match = 'var_?o?s?%("HOME"%)', machine = true },
  { name = 'var("USER")', match = 'var_?o?s?%("USER"%)', machine = true },
  { name = 'var("LOGNAME")', match = 'var_?o?s?%("LOGNAME"%)', machine = true },
  { name = "home_dir(", find = "home_dir(", machine = true },
  { name = "/etc/passwd", find = "/etc/passwd", machine = true },
  { name = "/home/", find = '"/home/', machine = true },
}

--- The names of the `machine` patterns.
M.machine = {}
for _, p in ipairs(M.lua_patterns) do
  if p.machine then M.machine[p.name] = true end
end
for _, p in ipairs(M.rust_patterns) do
  if p.machine then M.machine[p.name] = true end
end

local LESSONS = "^extensions/tutor/lua/tutor/lessons/"

local function is_lua_test(path)
  if path:match("^tests/[^/]+%.lua$") then return path ~= "tests/suite.lua" end
  if path:match("^extensions/[^/]+/tests[^/]*%.lua$") then return true end
  return path:find(LESSONS) ~= nil and path:match("%.lua$") ~= nil
end

local function is_rust(path)
  return path:match("%.rs$") ~= nil
    and not path:find("/target/", 1, true)
    and path:sub(1, 15) ~= "crates/paw-gui/"
    and (path:match("^crates/") ~= nil or path:match("^extensions/") ~= nil)
end

local function is_product(path)
  if not (path:match("^runtime/lua/") or path:match("^extensions/")) then return false end
  if not (path:match("%.lua$") or path:match("%.tl$")) then return false end
  return not (path:match("/tests[^/]*%.lua$") or path:find(LESSONS))
end

function M.wants(path) return is_lua_test(path) or is_rust(path) or is_product(path) end

--- The files that the rule reads in `files`: the Lua tests (not the
--- runner, tests/suite.lua, whose waits are the helpers of all tests), the
--- lessons of the tutor, and the Rust files: the tests that are in a
--- `tests` folder and the `#[cfg(test)]` modules of the other files.
function M.files(files)
  local lua, rust = {}, {}
  for _, path in ipairs(files) do
    if is_lua_test(path) then lua[#lua + 1] = path end
    if is_rust(path) then rust[#rust + 1] = path end
  end
  return lua, rust
end

local function count_line(counts, line, patterns, lessons)
  for _, p in ipairs(patterns) do
    if lessons or not p.lessons then
      local start, n = 1, 0
      while true do
        local at, stop
        if p.find then
          at, stop = line:find(p.find, start, true)
        else
          at, stop = line:find(p.match, start)
        end
        if not at then break end
        n, start = n + 1, stop + 1
      end
      if n > 0 then counts[p.name] = (counts[p.name] or 0) + n end
    end
  end
end

--- The uses of each pattern in the text of a Lua file. Comments do not
--- count.
function M.count_lua(text, lessons)
  local counts = {}
  for line in (text .. "\n"):gmatch("(.-)\n") do
    if not line:match("^%s*%-%-") then count_line(counts, line, M.lua_patterns, lessons) end
  end
  return counts
end

--- The uses of each pattern in the test code of a Rust file: the whole
--- file when it is in a `tests` folder or is a `tests.rs` module, else
--- the items marked `#[cfg(test)]`, to the brace that closes each.
--- Comments do not count.
function M.count_rust(text, whole)
  local counts = {}
  local inside, depth, opened = whole, 0, false
  for line in (text .. "\n"):gmatch("(.-)\n") do
    if not inside and line:match("^%s*#%[cfg%(test%)%]") then
      inside, depth, opened = true, 0, false
    end
    if inside then
      if not line:match("^%s*//") then count_line(counts, line, M.rust_patterns, false) end
      if not whole then
        -- The item ends at the brace that closes its first brace, or at
        -- its `;` when it has no body (`mod tests;`, a `use`).
        local _, open = line:gsub("{", "")
        local _, close = line:gsub("}", "")
        depth = depth + open - close
        opened = opened or open > 0
        local bodiless = not opened and line:match(";%s*$")
        if (opened and depth <= 0) or bodiless then inside = false end
      end
    end
  end
  return counts
end

--- The names of the counts of tests that hold several old tests in
--- sequence: three or more `do ... end` blocks at the top of the body of a
--- test, or a call of `option.restore` in it (the runner restores the
--- options after each test, so a restore in a test puts a seam between two
--- old tests). A test is judged by its lines and its time with the same
--- rules guarded, not by the count of tests.
M.bundle = { ["do blocks in a test"] = true, ["option.restore in a test"] = true }

M.BUNDLE_MESSAGE = "a test holds several old tests in sequence; delete each body whose rule is guarded elsewhere,"
  .. " make it a table row, or keep it as its own test"

--- The tokens of Lua source that decide its blocks: names and keywords,
--- and the punctuation `(`, `)`, `.`, `:`. Strings, long strings and
--- comments give no token.
local function tokens(text)
  local out, i, n = {}, 1, #text
  while i <= n do
    local c = text:sub(i, i)
    local long = text:match("^%[(=*)%[", i)
    if text:sub(i, i + 1) == "--" then
      local level = text:match("^%-%-%[(=*)%[", i)
      if level then
        local _, stop = text:find("]" .. level .. "]", i, true)
        i = (stop or n) + 1
      else
        i = (text:find("\n", i, true) or n) + 1
      end
    elseif long then
      local _, stop = text:find("]" .. long .. "]", i, true)
      i = (stop or n) + 1
    elseif c == '"' or c == "'" then
      local j = i + 1
      while j <= n do
        local d = text:sub(j, j)
        if d == "\\" then
          j = j + 2
        elseif d == c then
          break
        else
          j = j + 1
        end
      end
      out[#out + 1] = "<string>"
      i = j + 1
    elseif c:match("[%a_]") then
      local word = text:match("^[%w_]+", i)
      out[#out + 1] = word
      i = i + #word
    elseif c:match("[%(%)%.:]") then
      out[#out + 1] = c
      i = i + 1
    else
      i = i + 1
    end
  end
  return out
end

local OPENS = { ["function"] = true, ["if"] = true, ["do"] = true, ["repeat"] = true }
local CLOSES = { ["end"] = true, ["until"] = true }

--- The number of tests in the Lua source `text` that hold three or more
--- `do ... end` blocks at the top of their body, and the number that call
--- `option.restore`. A test is the function given to `test(` or `last(`
--- (`T.test`, `T.last`, or a local name of them).
function M.count_bundles(text)
  local list = tokens(text)
  local depth, pending, body, loop, parens = 0, false, nil, false, 0
  local blocks, restores, tests = 0, 0, 0
  local found = { blocks = 0, restores = 0 }
  for k, token in ipairs(list) do
    if (token == "test" or token == "last") and list[k + 1] == "(" and list[k - 1] ~= "function" and not body then
      pending, parens = true, 0
    elseif pending and token == "(" then
      parens = parens + 1
    elseif pending and token == ")" then
      parens = parens - 1
      if parens == 0 then pending = false end
    end
    if body and depth == body then
      if token == "while" or token == "for" then
        loop = true
      elseif token == "do" then
        if loop then
          loop = false
        else
          blocks = blocks + 1
        end
      end
    end
    if body and token == "restore" and list[k - 1] == "." and list[k - 2] == "option" then restores = restores + 1 end
    if OPENS[token] then
      depth = depth + 1
      if token == "function" and pending and not body then
        body, pending, blocks, restores, loop = depth, false, 0, 0, false
      end
    elseif CLOSES[token] then
      if body and depth == body then
        tests = tests + 1
        if blocks >= 3 then found.blocks = found.blocks + 1 end
        if restores > 0 then found.restores = found.restores + 1 end
        body = nil
      end
      depth = depth - 1
    end
  end
  return found.blocks, found.restores, tests
end

--- The counts of today: `{ [file] = { [pattern] = count } }`, files
--- relative to the root.
function M.counts(ctx)
  local out = {}
  local lua, rust = M.files(ctx.files)
  for _, file in ipairs(lua) do
    local text = ctx.read(file)
    local counts = M.count_lua(text, file:find(LESSONS) ~= nil)
    local blocks, restores = M.count_bundles(text)
    if blocks > 0 then counts["do blocks in a test"] = blocks end
    if restores > 0 then counts["option.restore in a test"] = restores end
    if next(counts) then out[file] = counts end
  end
  for _, file in ipairs(rust) do
    local counts = M.count_rust(ctx.read(file), file:find("/tests/") ~= nil or file:find("/tests%.rs$") ~= nil)
    if next(counts) then out[file] = counts end
  end
  return out
end

-- The allow-list ------------------------------------------------------------------

--- The lines of the allow-list for `counts`, sorted.
function M.format(counts)
  local out = {}
  local files = {}
  for file in pairs(counts) do
    files[#files + 1] = file
  end
  table.sort(files)
  for _, file in ipairs(files) do
    local patterns = {}
    for pattern in pairs(counts[file]) do
      if not M.machine[pattern] then patterns[#patterns + 1] = pattern end
    end
    table.sort(patterns)
    for _, pattern in ipairs(patterns) do
      out[#out + 1] = string.format("%s#%s %d", file, pattern, counts[file][pattern])
    end
  end
  return out
end

M.ALLOWED = "tools/lint/testlint-allowed.txt"

-- The clocks of the product code ------------------------------------------------------

--- The product files that read the wall clock, `api.real_ms()`. Each one
--- measures a budget of work or waits for another thread or process. Every
--- other product file reads only the schedule clock, `api.now()`, which a
--- test steps (`paw --clock manual`). A file with `budget = true` reads only
--- the wall clock: a read of `api.now()` there is a budget on the schedule
--- clock, which does not move in a test, so its loop never ends.
M.real_time = {
  ["extensions/doctor/lua/doctor/init.lua"] = {},
  ["extensions/doctor/lua/doctor/report.lua"] = { budget = true },
  ["extensions/notation/lua/notation/bench.lua"] = { budget = true },
  ["extensions/notation/lua/notation/page.lua"] = { budget = true },
  ["extensions/plugstate/lua/plugstate/tone3000_api.tl"] = {},
  ["extensions/plugstate/lua/plugstate/tone3000_auth.tl"] = {},
  ["extensions/utau/lua/utau/engine.lua"] = {},
  ["extensions/utau/lua/utau/init.lua"] = {},
  ["extensions/vinput/lua/vinput/run.lua"] = {},
  ["runtime/lua/paw/defaults/project.tl"] = {},
  ["runtime/lua/paw/derived.tl"] = {},
  ["runtime/lua/paw/grep.tl"] = {},
  ["runtime/lua/paw/help.tl"] = {},
  ["runtime/lua/paw/limit.tl"] = { budget = true },
  ["runtime/lua/paw/lsp/init.tl"] = {},
  ["runtime/lua/paw/modifier_kinds.tl"] = { budget = true },
  ["runtime/lua/paw/pick/sources.tl"] = { budget = true },
  ["runtime/lua/paw/profile.tl"] = { budget = true },
  ["runtime/lua/paw/slices.tl"] = { budget = true },
}

--- The problems of the clocks in the text of one product file.
local function clock_problems(file, text)
  local now, real = 0, 0
  for line in (text .. "\n"):gmatch("(.-)\n") do
    if not line:match("^%s*%-%-") then
      local _, n = line:gsub("api%.now%(%)", "")
      local _, r = line:gsub("api%.real_ms%(", "")
      now, real = now + n, real + r
    end
  end
  local listed = M.real_time[file]
  if real > 0 and not listed then
    return string.format(
      "%s: %d of `api.real_ms()`, the wall clock. A delay or a throttle reads `api.now()`;"
        .. " a budget of work goes in the list `real_time` of tools/lint/testlint.lua",
      file,
      real
    )
  elseif now > 0 and listed and listed.budget then
    return string.format(
      "%s: %d of `api.now()` in a budget reader. A budget of work reads `api.real_ms()`:"
        .. " the schedule clock does not move in a test",
      file,
      now
    )
  end
end

--- The problems of the clocks of the product code in `ctx`.
function M.check_clocks(ctx)
  local problems = {}
  for _, file in ipairs(ctx.files) do
    local problem = is_product(file) and clock_problems(file, ctx.read(file))
    if problem then problems[#problems + 1] = problem end
  end
  return problems
end

-- Quarantined Rust tests ------------------------------------------------------------

M.QUARANTINE = "tests/quarantine.txt"

--- The problems of the quarantined Rust tests in `ctx`: a test with
--- `#[ignore = "quarantine: <the fix>"]` has a line in tests/quarantine.txt,
--- and a Rust line there (`<binary id> <test name>`, as nextest prints it,
--- a tab, the fix) names a test with such an ignore. The Lua runner reads
--- the Lua lines.
function M.check_quarantine(ctx)
  local listed = {}
  for line in ctx.read(M.QUARANTINE):gmatch("[^\n]+") do
    local test = line:match("^paw[%w_-]*[%w_:-]* ([%w_:]+)\t")
    if test then listed[test:match("([%w_]+)$")] = test end
  end
  local _, rust = M.files(ctx.files)
  local ignored, problems = {}, {}
  for _, file in ipairs(rust) do
    local text = ctx.read(file)
    for fix, rest in text:gmatch('#%[ignore%s*=%s*"quarantine:%s*(.-)"%]([^\n]*\n[^\n]*\n[^\n]*)') do
      local name = rest:match("fn%s+([%w_]+)")
      if name then
        ignored[name] = true
        if fix == "" then
          problems[#problems + 1] = string.format("%s: the quarantined test %s names no fix in its ignore", file, name)
        end
        if not listed[name] then
          problems[#problems + 1] = string.format(
            "%s: the quarantined test %s has no line in %s (its binary id and name, a tab, the fix)",
            file,
            name,
            M.QUARANTINE
          )
        end
      end
    end
  end
  for name, test in pairs(listed) do
    if not ignored[name] then
      problems[#problems + 1] = string.format(
        '%s: the Rust test %s has no #[ignore = "quarantine: <the fix>"]: give it one, or remove its line',
        M.QUARANTINE,
        test
      )
    end
  end
  return problems
end

--- The problems of the tests in `ctx` (a list of lines, empty when the
--- counts and the allow-list agree), or with `mode` "counts" the lines of
--- the allow-list of today.
function M.check(ctx, mode)
  local counts = M.counts(ctx)
  if mode == "counts" then return M.format(counts) end
  if mode then return nil end
  local allowed, err = ctx.allowed(M.ALLOWED, true)
  if not allowed then return { err } end
  local problems = {}
  local function key(file, pattern) return file .. "#" .. pattern end
  -- More than the list allows: a new sleep, clock read or speed check. A
  -- read of the machine is never allowed.
  for file, patterns in pairs(counts) do
    for pattern, n in pairs(patterns) do
      local entry = allowed[key(file, pattern)]
      local limit = entry and entry.count or 0
      if M.machine[pattern] then
        problems[#problems + 1] = string.format(
          "%s: %d of `%s`. A test reads nothing of the machine: take a folder from T.scratch or T.home(),"
            .. " or seal the command (the skills lua-testing and rust-testing, part Self-contained)",
          file,
          n,
          pattern
        )
      elseif n > limit and M.bundle[pattern] then
        problems[#problems + 1] =
          string.format("%s: %d of `%s`, %d allowed: %s", file, n, pattern, limit, M.BUNDLE_MESSAGE)
      elseif n > limit then
        problems[#problems + 1] = string.format(
          "%s: %d of `%s`, %d allowed. A test does not sleep, read the clock or check a speed:"
            .. " wait for a state, or measure in bench/ (docs/how-to/run-the-tests.md)",
          file,
          n,
          pattern,
          limit
        )
      end
    end
  end
  -- Fewer than the list allows: the list gets shorter with the code.
  for entry_key, entry in pairs(allowed) do
    local file, pattern = entry_key:match("^(.-)#(.*)$")
    if not file then
      problems[#problems + 1] = string.format("%s:%d: not `<file>#<pattern> <count> <reason>`", M.ALLOWED, entry.line)
    else
      local n = counts[file] and counts[file][pattern] or 0
      if M.machine[pattern] then
        problems[#problems + 1] =
          string.format("%s: `%s` reads the machine and has no place in %s", file, pattern, M.ALLOWED)
      elseif n < entry.count then
        problems[#problems + 1] = n == 0
            and string.format(
              "%s: no `%s` now: remove the line `%s#%s %d` from %s",
              file,
              pattern,
              file,
              pattern,
              entry.count,
              M.ALLOWED
            )
          or string.format(
            "%s: %d of `%s` now: make the line `%s#%s %d` in %s",
            file,
            n,
            pattern,
            file,
            pattern,
            n,
            M.ALLOWED
          )
      end
    end
  end
  for _, problem in ipairs(M.check_clocks(ctx)) do
    problems[#problems + 1] = problem
  end
  for _, problem in ipairs(M.check_quarantine(ctx)) do
    problems[#problems + 1] = problem
  end
  table.sort(problems)
  return problems
end

M.ok = function()
  return "no test reads the machine, or depends on time beyond "
    .. M.ALLOWED
    .. ", and each clock read of the product is on its clock"
end

return M
