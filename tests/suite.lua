-- The runner of the end-to-end tests, and their helpers: `paw --clean -l
-- tests/suite.lua [words]` runs every test (those whose name holds the
-- words). Each test drives the public `paw` module and checks what comes
-- out, including rendered audio.
local paw = require("paw")
-- The tests run only in the test environment of tests/tools/env.sh: a scratch
-- home and no plugin of the machine. A plugin of the machine can be a yabridge
-- bridge, which starts wine in the owner's prefix.
if os.getenv("PAW_TEST_ENV") ~= "1" then
  io.stderr:write("run the suite with tests/tools/suite.sh, or paw by hand with tests/tools/run.sh\n")
  os.exit(1)
end
local api = paw.api
io.stdout:setvbuf("line")

-- The settings of the run --------------------------------------------------
--
-- The harness of cargo nextest (tests/harness) and tests/tools/suite.sh give
-- them in the environment:
--
--   PAW_TEST_PART     run only this part (see "A part" below): a file of
--                     tests/, or `extensions/<name>/`, or several parts
--                     with a space between them. The harness runs each
--                     part, or each group of small parts, in a paw of its
--                     own. Not set: every part.
--   PAW_TEST_TIERS    the tiers of tests that run besides the default
--                     tests: `window`, `release`, several with a space
--                     between them, or `all`. Not set: no tier runs.
--   PAW_TEST_LIST     print one line `part<tab><part>` for each part that
--                     has a test of the words, and run no test.
--   PAW_TEST_REPEAT   run the tests N times, and stop after the first run
--                     that fails (to find a flaky test).
--   PAW_TEST_SHUFFLE  a seed: run the parts, and the tests in each part, in
--                     an order that the seed gives. The same seed gives the
--                     same order.
--   PAW_TEST_FIXTURE  a folder that holds test files in place of the
--                     checkout's (for the tests of this runner, in
--                     tests/runner.lua): its `*.lua` files, its own
--                     `quarantine.txt`, and `declarations.txt` in place of
--                     runtime/types/paw/api.d.tl.
local only_parts
if os.getenv("PAW_TEST_PART") then
  only_parts = {}
  for part in os.getenv("PAW_TEST_PART"):gmatch("%S+") do
    only_parts[#only_parts + 1] = part
    only_parts[part] = true
  end
end
local list_parts = os.getenv("PAW_TEST_LIST") == "1"
local TIERS = { "window", "release" }
local tiers_on = {}
for tier in (os.getenv("PAW_TEST_TIERS") or ""):gmatch("[^%s,]+") do
  if tier == "all" then
    for _, name in ipairs(TIERS) do
      tiers_on[name] = true
    end
  elseif tier == "window" or tier == "release" then
    tiers_on[tier] = true
  else
    error("PAW_TEST_TIERS names the tier " .. tier .. ": the tiers are window, release and all", 0)
  end
end
local rounds = tonumber(os.getenv("PAW_TEST_REPEAT") or "") or 1
local shuffle_seed = tonumber(os.getenv("PAW_TEST_SHUFFLE") or "")
local fixture = os.getenv("PAW_TEST_FIXTURE")

-- A fault of the run itself: the run stops before the first test, and
-- the harness shows the line that starts with FAIL.
local function refuse(name, why)
  print("FAIL  " .. name .. "\n      " .. why:gsub("\n", "\n      ") .. "\n\n1 failed")
  api.quit(1)
end

-- The binary against the runtime --------------------------------------------
--
-- With PAW_TEST_BIN, the binary can come from an older commit than the
-- runtime. Then the runtime calls functions of the kernel that the binary
-- does not have, and the tests fail with Lua errors far from the cause. The
-- stamp of the kernel API is the list of its functions in
-- runtime/types/paw/api.d.tl, which tools/apidoc.lua writes from a binary of
-- the same commit (and its check fails when the list is out of date). Each
-- function that the list declares must be in the binary. A newer binary
-- with more functions passes: the runtime does not call them.
local function missing_api(path)
  local file = io.open(path)
  if not file then return {} end
  local missing = {}
  for line in file:lines() do
    local name = line:match("^   ([%w_]+): function")
    if name and api[name] == nil then missing[#missing + 1] = name end
  end
  file:close()
  return missing
end

local missing = missing_api(fixture and (fixture .. "/declarations.txt") or "runtime/types/paw/api.d.tl")
if #missing > 0 then
  refuse(
    "the binary has the kernel API of the runtime",
    string.format(
      "the paw binary is older than the runtime: it has no paw.api.%s%s.\n"
        .. "Build paw from this commit, or give PAW_TEST_BIN a binary of this commit.",
      table.concat(missing, ", paw.api.", 1, math.min(#missing, 5)),
      #missing > 5 and string.format(" (%d functions in all)", #missing) or ""
    )
  )
  return
end

-- The quarantine list ----------------------------------------------------------
--
-- tests/quarantine.txt: one line for each flaky test, the full name of the
-- test, a tab, and the fix that it waits for. A failure of a listed test is
-- reported as "quarantined" and does not fail the run. A listed test that
-- passes is reported too, so that its line can go when the fix is merged.
-- A Rust test in the list is ignored in its source; the Lua runner only
-- reads its line.
local quarantine_path = fixture and (fixture .. "/quarantine.txt") or "tests/quarantine.txt"

--- The quarantined tests, by name, with the fix that each waits for. Nil
--- and a message for a line with no fix.
local function read_quarantine(path)
  local file = io.open(path)
  if not file then return {} end
  local list, number = {}, 0
  for line in file:lines() do
    number = number + 1
    if line:match("%S") and not line:match("^#") then
      local name, fix = line:match("^([^\t]+)\t%s*(.-)%s*$")
      if not name or fix == "" then
        file:close()
        return nil, string.format("%s:%d has no tab and fix after the name of the test: %s", path, number, line)
      end
      list[name] = fix
    end
  end
  file:close()
  return list
end

local quarantined, quarantine_error = read_quarantine(quarantine_path)
if not quarantined then
  refuse("each quarantined test names its fix", quarantine_error)
  return
end

local tmp = os.getenv("TMPDIR") or "/tmp"
-- A name of this run (T.scratch_id): the seconds and the microseconds of
-- its start, digits and one dash only. A test that needs a name that
-- outlives the run (a file in the trash) takes it, and never parses the
-- folder of the run. The name of the part keeps apart the folders of
-- parts that start at once.
local scratch_id = os.time() .. "-" .. math.floor(api.real_ms() * 1000)
local scratch = tmp .. "/paw-test-" .. (only_parts and (only_parts[1]:gsub("%W", "-") .. "-") or "") .. scratch_id
os.execute("mkdir -p '" .. scratch .. "'")

-- Every file of the checkout outside `target/` and `.git`: at the end,
-- one that is new is a file a test left behind (a clip file named by a
-- clip's id was once written into the current directory).
local function checkout_files()
  -- .claude holds the worktrees of other checkouts, whose own suites write
  -- into them while this one runs.
  local out, pipe =
    {},
    io.popen(
      "find . -path ./target -prune -o -path ./.git -prune -o -path ./.claude -prune -o -type f -print 2>/dev/null"
    )
  if not pipe then return nil end
  for line in pipe:lines() do
    out[line] = true
  end
  pipe:close()
  return out
end
local files_before = checkout_files()

local tests, failed = {}, 0
-- The part and the file whose tests are being collected (see "A part"
-- below): each test keeps them, so that the leak check names the part that
-- leaves state behind.
local loading, loading_file
-- `opts.live` marks a test that needs real time, and says why: it runs in a
-- second paw on the wall clock (see "Time in the tests"). `opts.tier` puts
-- a test in a tier that the default run skips: "window" or "release"
-- (PAW_TEST_TIERS above).
local function tier_of(name, opts)
  local tier = opts and opts.tier
  if tier ~= nil and tier ~= "window" and tier ~= "release" then
    error('the test "' .. name .. '" has the tier ' .. tostring(tier) .. ": the tiers are window and release", 3)
  end
  return tier
end
local function test(name, fn, opts)
  tests[#tests + 1] =
    { name = name, fn = fn, part = loading, file = loading_file, live = opts and opts.live, tier = tier_of(name, opts) }
end
-- Tests that run after all the others: those that load every extension.
local lasts = {}
local function last(name, fn, opts)
  lasts[#lasts + 1] = {
    name = name,
    fn = fn,
    part = loading,
    file = loading_file,
    live = opts and opts.live,
    tier = tier_of(name, opts),
    last = true,
  }
end
-- What a test asks to have undone when it ends, passed or failed, so that
-- a failure does not leave a setting behind for the tests after it.
local cleanups = {}
local function after(fn) cleanups[#cleanups + 1] = fn end

-- The errors that reached the message line --------------------------------
--
-- paw.try reports an error as a message and does not raise it: an event
-- handler, a timer, a job and each key go through it. So the runner wraps
-- paw.try and keeps each error that it reports while a test runs. A test
-- fails when one of them is not an error that it expects
-- (`T.expect_error`), and when an error that it expects does not come.
-- The modules look up `paw.try` at each call, so the wrapper sees all of them.
local reported, expected = {}, {}
local paw_try = paw.try

-- Where an error that paw.try caught comes from, in words.
local function origin(fn, ...)
  if fn == paw.limit.named then return (...) end -- "a handler of `render.before`", "the job x"
  if fn == paw.keymap.dispatch then return "the key " .. tostring((...)) end
  if type(fn) ~= "function" then return tostring(fn) end
  local info = debug.getinfo(fn, "S")
  return info.short_src .. ":" .. info.linedefined
end

function paw.try(fn, ...)
  local result = { paw_try(fn, ...) }
  if not result[1] then
    -- The text as the message line shows it: paw.try has just said it, or
    -- the kernel for a stop of the cap of the Lua heap.
    local said = paw.ui.messages()[#paw.ui.messages()]
    reported[#reported + 1] =
      { text = said and said.text or tostring(result[2]), from = origin(fn, ...), whole = tostring(result[2]) }
  end
  return unpack(result, 1, table.maxn(result))
end

--- Say that the test gives an error that reaches the message line, and
--- that matches `pattern` (a Lua pattern). It can come any number of
--- times; the test fails if it does not come at all.
local function expect_error(pattern) expected[#expected + 1] = { pattern = pattern, seen = false } end

-- The errors of the test that it did not expect, and the expected errors
-- that did not come, in words. Empties both lists for the next test.
local function unexpected_errors()
  local words = {}
  for _, r in ipairs(reported) do
    local known = false
    for _, e in ipairs(expected) do
      if r.text:find(e.pattern) then
        e.seen, known = true, true
      end
    end
    if not known then
      words[#words + 1] = "an error reached the message line: "
        .. r.text
        .. " (from "
        .. r.from
        .. ")\n  "
        .. r.whole:gsub("\n", "\n  ")
    end
  end
  for _, e in ipairs(expected) do
    if not e.seen then words[#words + 1] = "no error matched the expected " .. string.format("%q", e.pattern) end
  end
  reported, expected = {}, {}
  return words
end

-- Two tables are equal when they hold the same values: paw.inspect sorts
-- the keys, so equal tables give the same text.
local function same(got, want)
  if type(got) == "table" and type(want) == "table" then return paw.inspect(got) == paw.inspect(want) end
  return got == want
end

local function eq(got, want, what)
  if not same(got, want) then
    error(string.format("%s: got %s, want %s", what or "value", paw.inspect(got), paw.inspect(want)), 2)
  end
end

local function near(got, want, tolerance, what)
  if math.abs(got - want) > tolerance then
    error(string.format("%s: got %s, want %s ± %s", what or "value", got, want, tolerance), 2)
  end
end

local function fails(fn, pattern, what)
  local ok, err = pcall(fn)
  if ok then error((what or "call") .. " should have failed", 2) end
  if pattern and not tostring(err):find(pattern) then
    error(string.format("%s: error %q does not mention %q", what or "call", tostring(err), pattern), 2)
  end
end

-- Time in the tests ------------------------------------------------------------
--
-- The suite runs paw with `--clock manual --audio step`
-- (tests/tools/suite.sh): schedule time (`api.now()`, the timers, the
-- settle delays) moves only when a test lets it pass with `T.advance`, so a
-- test steps each timer in its order and does not race it (`api.clock()`
-- says which clock runs). The audio engine runs on the stepped backend: it plays a block only when the
-- clock gets to its end, so the sound, the meters and the playhead are one time with the
-- clock, and a test that reads a meter after `T.next_block(n)` reads the
-- same value in each run. The jobs of the session (bakes, hashes,
-- measurements, renders) wait for the next turn and then run to their
-- end in order, so a settle does not wait on the wall clock for them.
-- Plugin loads, the threads of a plugin and helper processes still take
-- wall time: a wait for them is a wait for their bell (`api.settle`), and
-- the one limit of wall time is the stall guard. A test that needs real time is live (`T.live`), and
-- runs in a second paw on the wall clock and the null backend.
local MANUAL = api.clock() == "manual"

-- The stall guard: the wall time that one wait may take. It shows a fault,
-- not a speed.
local STALL_MS = 30000

--- Whether the engine plays only as the clock moves. A test can start it
--- on another backend (the `test` device), which plays on the wall clock.
local function stepped() return MANUAL and api.engine_get().backend == "step" end

--- Whether the engine plays: the song plays or records, a take is being
--- closed, or a sound file plays. It changes the state as it plays: on the
--- stepped backend as the clock moves, else on the wall clock by itself.
local function engine_plays()
  local t = api.transport_get()
  local preview = api.preview_get()
  return t.playing
    or t.recording
    or (t.closing or 0) > 0
    or (preview ~= nil and (preview.state == "playing" or preview.state == "loading"))
end

local function stalled(what, level)
  error(string.format("stalled: %s after %d ms of wall time", what, STALL_MS), level + 1)
end

-- The schedule time that one test may take on the manual clock, ten
-- minutes: each wait of `T` has its own limit, and this one stops a test
-- that waits again and again without end. It is measured on the clock,
-- not on the wall.
local TEST_CLOCK_MS = 600000
-- The clock when the test that runs began (nil between tests).
local test_began

--- Turn the loop until nothing is ready and no work is in flight: the
--- timers that are due fired, the jobs of the session ran, and the plugin
--- loads ended (`api.settle`, which waits for their bells, and fails after
--- 30 seconds of wall time). No schedule time passes, and idle work (the
--- collector) is not waited for. Gives what `api.pending()`
--- gives then.
local function settle()
  if MANUAL and test_began and api.now() - test_began > TEST_CLOCK_MS then
    error(string.format("the test ran more than %d ms of the clock", TEST_CLOCK_MS), 2)
  end
  return api.settle()
end

--- The time of one audio block in whole milliseconds, rounded up: the
--- clock moves in whole milliseconds (`api.wait`).
local function block_ms()
  local e = api.engine_get()
  return math.ceil((e.buffer_size or 512) * 1000 / (e.sample_rate or 48000))
end

--- Let a backend that plays on the wall clock run `n` blocks, as far as
--- it runs: an engine with no device, for example one that was unplugged,
--- runs none. It waits at most four times the time of the blocks, at least
--- 250 ms, and does not fail. True when the engine ran them. After an
--- engine ran none, it looks only briefly (50 ms) until the engine runs a
--- block again: a restarted engine counts its blocks from the start.
local stopped_at
local function catch_up_on_the_wall(n)
  local start = api.blocks()
  if not start then return false end
  local full = api.real_ms() + math.max(250, 4 * n * block_ms())
  local guard = start == stopped_at and api.real_ms() + 50 or full
  while (api.blocks() or 0) < start + n + 1 do
    -- The engine runs: give it all of its time.
    if (api.blocks() or 0) ~= start then guard = full end
    if api.real_ms() > guard then
      stopped_at = api.blocks()
      return false
    end
    api.sleep(1)
  end
  stopped_at = nil
  return true
end

--- Let `ms` milliseconds of schedule time pass: each timer and settle
--- delay that is due in that time fires in its order, the stepped engine
--- plays the blocks of that time, and then the kernel settles. An engine
--- on the wall clock first runs one block, or the blocks of `ms` while it
--- plays, so the clock does not go past the sound. On the wall clock (a
--- live test) it waits `ms`.
local function advance(ms)
  if MANUAL and ms > 0 and not stepped() then
    catch_up_on_the_wall(engine_plays() and math.ceil(ms / block_ms()) or 1)
  end
  api.wait(ms)
  if MANUAL then settle() end
end

-- In a test on the manual clock, `paw.wait(ms)` is `T.advance(ms)`: the
-- time passes at once, and the kernel settles after it.
if MANUAL then paw.wait = advance end

--- Let the engine play one block, and settle. On the stepped backend the
--- clock moves to the end of the block; else the clock moves by the time
--- of a block, as far as the engine catches up on the wall clock.
local function one_block()
  if stepped() then
    api.wait_blocks(1)
    settle()
  else
    advance(block_ms())
  end
end

--- Let the engine play `n` (1 if not given) whole blocks after this call,
--- so that what was sent to it before is in effect: a parameter, a note,
--- a change to a part. Changes not yet sent are sent first. With
--- `device`, count the blocks that this device ran: a device that sleeps
--- through silence does not count them. On the stepped backend it plays
--- exactly `n` blocks (and the clock moves by their time), or, with
--- `device`, as many as the device needs, up to the blocks of the stall
--- guard. An engine on the wall clock runs on its own: then it waits for
--- the blocks, and the stall guard is the limit.
local function next_block(n, device)
  n = n or 1
  paw.flush()
  local start = api.blocks(device)
  if start == nil then error("the engine has no device " .. tostring(device), 2) end
  if stepped() then
    if not device then
      api.wait_blocks(n)
      return
    end
    for _ = 1, math.ceil(STALL_MS / block_ms()) do
      if api.blocks(device) >= start + n then return end
      api.wait_blocks(1)
    end
    error(string.format("the device %s ran %d of %d blocks", device, api.blocks(device) - start, n), 2)
  end
  -- The block under way may have started before the change came: the
  -- next one to finish does not count.
  local want = start + n + 1
  local guard = api.real_ms() + STALL_MS
  while (api.blocks(device) or 0) < want do
    if api.real_ms() > guard then
      stalled(
        string.format(
          "the engine ran %d of %d blocks%s",
          (api.blocks(device) or 0) - start,
          want - start,
          device and (" of device " .. device) or ""
        ),
        2
      )
    end
    api.sleep(1)
  end
end

-- The audio blocks that the engine plays before a wait says that nothing is
-- left to do, about two seconds of sound: a change that it takes in, a
-- device that falls asleep or a meter that falls shows after some blocks.
local ENGINE_BLOCKS = 200

--- Settle, then let the engine play up to ENGINE_BLOCKS blocks, until
--- `cond()` holds. Gives the value of `cond()`, or false when nothing is
--- left to do and it is still false, or nil when the kernel is not quiet
--- (a helper process works, or the engine plays).
local function quiet(cond)
  for _ = 1, ENGINE_BLOCKS do
    local p = settle()
    local value = cond()
    if value then return value end
    if not p.quiet then return nil end
    if stepped() then
      one_block()
    elseif not catch_up_on_the_wall(1) then
      -- An engine that runs no blocks changes nothing more.
      break
    end
  end
  local p = settle()
  local value = cond()
  if value then return value end
  if not p.quiet then return nil end
  return false
end

--- Wait until `cond()` gives a value that is not false or nil, and give
--- that value. The kernel settles, and the engine plays block by block
--- while the condition waits for it (a meter, the playhead, a device that
--- sleeps): then the clock keeps step with the sound. A plugin that owes
--- its state after a request gets blocks until it shows it, and while a
--- thread of a plugin's own works (`plugins_busy`), the engine waits for
--- it. When nothing is left to do and `cond()` is still false, it fails: a timer that waits
--- for the clock is not work left (`T.advance_until` moves the clock to
--- it). While the song plays, it fails after 30 seconds of the song. A
--- live test waits on the wall clock for at most `ms` milliseconds (30
--- seconds if not given).
local function until_(cond, what, ms)
  what = what or "the condition"
  if not MANUAL then
    ms = ms or STALL_MS
    local deadline = api.now() + ms
    while true do
      local value = cond()
      if value then return value end
      if api.now() > deadline then error(string.format("waited %d ms in vain for %s", ms, what), 2) end
      paw.wait(5)
    end
  end
  local guard = api.real_ms() + STALL_MS
  local limit = api.now() + STALL_MS
  while true do
    local value = quiet(cond)
    if value then return value end
    if value == false then error("nothing is left to do, and " .. what .. " is false", 2) end
    if api.real_ms() > guard then stalled(what, 2) end
    if api.now() > limit then error(string.format("%s is false after %d ms of the song", what, STALL_MS), 2) end
    local p = api.pending()
    if p.plugins_busy == 0 and (engine_plays() or p.plugins_owe > 0) then
      one_block()
    else
      -- A plugin's own thread works (a model that loads): its result
      -- comes in a later block, so the engine waits for the thread.
      api.sleep(1)
    end
  end
end

--- Let schedule time pass, from one due timer or delay to the next, until
--- `cond()` gives a value that is not false or nil, and give that value.
--- With no timer due, or while the engine plays, the clock moves by one
--- audio block at most: so a state that a time or the meters make comes
--- too. While a helper process owes an answer (`helpers_busy`), or a
--- thread of a plugin's own works (`plugins_busy`), the clock does not
--- move: the wait is for them, with the stall guard. Fails
--- when `ms` milliseconds of schedule time passed.
local function advance_until(cond, what, ms)
  what = what or "the condition"
  if not MANUAL then return until_(cond, what, ms) end
  local limit = api.now() + ms
  -- The stall guard of a wait for a helper process.
  local guard
  while true do
    local p = settle()
    local value = cond()
    if value then return value end
    local left = limit - api.now()
    -- The clock has a resolution of 1 us: a rest of less cannot move it.
    if left < 0.001 then error(string.format("%s is false after %g ms", what, ms), 2) end
    if p.plugins_busy > 0 or (p.helpers_busy > 0 and not engine_plays()) then
      -- A helper process that owes an answer, or works until it ends, and
      -- a plugin's own thread work on the wall clock: the clock waits for
      -- them, so that a time limit on the clock does not run out first.
      guard = guard or api.real_ms() + STALL_MS
      if api.real_ms() > guard then stalled(what .. ": a helper process or a plugin's thread does not finish", 2) end
      api.sleep(1)
    elseif not p.quiet or not p.next_ms then
      guard = nil
      one_block()
    else
      guard = nil
      advance(math.min(math.max(1, math.ceil(p.next_ms)), left))
    end
  end
end

--- Wait until no meter of the engine shows a level: the master's and each
--- part's is zero: a level under the floor of the meters (-60 dB) still
--- falls, and each fall is a new state for a connection. A meter falls as the
--- engine plays its blocks, so the sound of a test before can still show
--- when the next test draws a meter or waits for the engine to rest. A loud
--- meter falls for longer than one wait of `until_` plays: the clock moves
--- block by block, for at most five seconds. Then put out the peaks that the
--- screen holds for two seconds of the clock, and the clip lights.
local function until_meters_at_rest()
  local ids = api.part_list({ all = true })
  ids[#ids + 1] = 0
  advance_until(function()
    for _, id in ipairs(ids) do
      if math.max(api.part_peak(id)) > 0 then return false end
    end
    return true
  end, "the meters of the engine at rest", 5000)
  for _, id in ipairs(ids) do
    paw.draw.clear_peak(id)
  end
end

--- Run `fn` with the meter of each part reading `left` and `right`, and
--- its peak the same: the meters that Lua draws stand still while `fn` runs.
local function metered(left, right, fn)
  local meter, peak = api.part_meter, api.part_peak
  api.part_meter = function() return left, right end
  api.part_peak = api.part_meter
  local ok, err = pcall(fn)
  api.part_meter, api.part_peak = meter, peak
  if not ok then error(err, 0) end
end

--- The level of the meter of `thing` (a part, or another thing with
--- `:meter()`) after the blocks that the engine played last: left and
--- right peaks, as linear gain. On the manual clock the engine must be on
--- the stepped backend, so that the level is the same in each run: play
--- with `T.next_block(n)`, `T.advance(ms)` or `T.until_beat`, then read it.
--- A live test reads it on the wall clock.
local function meter(thing)
  if MANUAL and not stepped() then
    error("a meter is read on the stepped backend (or in a live test), not on " .. api.engine_get().backend, 2)
  end
  return thing:meter()
end

--- The peak level of `part` once the engine ran one more block
--- (`next_block`): the left side, or the right with `side` 2. A test reads
--- a level only after a block, never after a time: in a wait,
--- `T.until_(function() return T.level(t) > 0.01 end, what)`.
local function level(part, side)
  next_block(1)
  return (select(side or 1, meter(part)))
end

--- Let the song play until the playhead, after it went round the loop
--- `rounds` times (0 if not given), is at `beat` or past it. A test that
--- plays or records waits for the playhead, not for a time: the clock
--- moves block by block with the sound. Fails after `ms` milliseconds of
--- the song (30 seconds if not given).
local function until_beat(beat, rounds, ms)
  local before, wraps = paw.transport.position, 0
  advance_until(function()
    local now = paw.transport.position
    if now < before then wraps = wraps + 1 end
    before = now
    return wraps >= (rounds or 0) and now >= beat
  end, string.format("the playhead at beat %g after %d times round the loop", beat, rounds or 0), ms or STALL_MS)
end

--- Run `fn`, and give for each device of `...` whether it made sound then:
--- true or false, in the same order. A device at rest sleeps through
--- silence (`paw.opt.device_sleep`) and wakes for a note or a sound. So
--- each device falls asleep first, `fn` runs, and after a few blocks the
--- devices that ran blocks of their own are the ones that sound. No meter
--- is read: a live meter depends on the blocks that ran in a time.
local function wakes(fn, ...)
  local devices = { ... }
  if not paw.opt.device_sleep then error("T.wakes needs paw.opt.device_sleep", 2) end
  local function ran()
    local counts = {}
    for i, device in ipairs(devices) do
      counts[i] = api.blocks(device.id)
    end
    return counts
  end
  until_(function()
    local before = ran()
    next_block(3)
    local after = ran()
    for i = 1, #devices do
      if after[i] ~= before[i] then return false end
    end
    return true
  end, "the devices to fall asleep")
  local before = ran()
  fn()
  next_block(3)
  local after, sounded = ran(), {}
  for i = 1, #devices do
    sounded[i] = after[i] > before[i]
  end
  return unpack(sounded, 1, #devices)
end

--- Wait until each take that stopped is clips in the project, and the
--- handlers of their events have run. A stop ends a take at once, and its
--- clips come when the engine has let go of it (`transport.recorded`).
local function until_recorded()
  until_(function() return (api.transport_get().closing or 0) == 0 end, "the takes that stopped to become clips")
  paw.flush()
end

--- Stop the song, and wait until the take that it ends is clips.
local function stop()
  paw.transport.stop()
  until_recorded()
end

--- The default start layout again, in normal mode with no float: one tab,
--- the arrange view alone, with the keyboard.
local function restore_layout()
  paw.keymap.feed("<Esc><Esc>")
  while paw.ui.float do
    paw.ui.close()
  end
  paw.ui.start_layout = nil
  require("paw.layout").restore({ { layout = require("paw.layout").default_tree() } })
  paw.ui.focus("arrange")
end

local function fresh()
  -- Keys half typed, a selection, insert or command line mode, and the
  -- floats an earlier test left open would take this test's first keys.
  local K = paw.keymap
  if K.mode ~= "n" or K.visual or K.pending() ~= "" then K.feed("<Esc><Esc>") end
  while paw.ui.float do
    paw.ui.close()
  end
  paw.ui.hover_close()
  paw.project.new()
  paw.transport.loop_enabled = false
  -- The automatic marks (`'<`, `'[`), the jump list and the places of the
  -- edits belong to the keymap, not to the project: a new project has none.
  paw.keymap.shada_set_project({})
  -- The windows and tabs an earlier test opened would share the screen
  -- with this one's: each test starts from the default start layout.
  local L = require("paw.layout")
  -- A hidden window counts: a panel that an earlier test revealed and hid
  -- again stays in the tree, and it changes how the next test docks it.
  local start = L.default_tree()
  if
    #paw.ui.tabs > 1
    or #L.windows(paw.ui.layout) ~= 1
    or L.windows(paw.ui.layout)[1].view ~= "arrange"
    or #L.windows(paw.ui.layout, true) ~= #L.windows(start, true)
    or paw.ui.start_layout ~= nil
  then
    paw.ui.start_layout = nil
    L.restore({ { layout = start } })
  end
  -- A window narrowed to a group or a region shows the whole song again.
  for _, w in ipairs(L.windows(paw.ui.layout)) do
    if w.scope and paw.scope then paw.scope.restore(nil, w) end
    require("paw.view_state").set_roll_folds(w.id, nil)
    w.note_zoom, w.alt, w.lanes = nil, nil, nil
  end
  -- The views that an earlier test popped out into windows of their own
  -- (a tuner, a meter) go back: the start layout has no such window.
  for _, w in ipairs(paw.canvas.windows()) do
    paw.canvas.close(w.name)
  end
  paw.ui.close()
  paw.ui.focus("arrange")
  -- `<C-w>p` goes to the window before: a new test has none.
  L.tab().prev = nil
  -- The quickfix lists of an earlier test address its project: a new
  -- project starts with none.
  local qf = paw.qf.stack()
  qf.lists, qf.at = {}, 0
  -- An error of an earlier test would stay named on the key line.
  require("paw.views.cmdline").read_errors()
  paw.flush()
  -- A key that went to a menu leaves its command open until the next key,
  -- and the end of that command keeps it for `.`. The change that `.` does
  -- again belongs to the session: a test that types `.` must not do the
  -- change of the test before.
  K.feed("<Esc>")
  api.change_set(nil)
  if stepped() then until_meters_at_rest() end
end

--- `fresh()`, then `<Esc><Esc>` as a person types it in the arrange view:
--- what most tests that type keys start from. With `spec`, the session is in
--- the state that the project builder describes (tests/tools/project.lua).
local build_project
local function start(spec)
  fresh()
  paw.keymap.feed("<Esc><Esc>")
  if spec then return build_project(spec) end
end

local function highest_id(value)
  local top = 0
  if type(value) ~= "table" then return top end
  if type(value.id) == "number" then top = value.id end
  for _, inner in pairs(value) do
    top = math.max(top, highest_id(inner))
  end
  return top
end

--- Give the master part of the open project the id `id`, as a project file
--- can: for a test that no code names the master by the id 0. With no `id`
--- it takes an id above each id of the project, so the result does not
--- depend on the ids that earlier tests used. An `id` that the project
--- uses already is an error. Gives the id.
local function move_master(id)
  api.undo_checkpoint()
  local project = api.undo_project()
  local top = highest_id(project)
  if id and id <= top and id ~= project.master.id then
    error("move_master: the project uses the id " .. id .. " already", 2)
  end
  id = id or top + 1
  project.master.id = id
  api.project_replace(project)
  paw.flush()
  return id
end

--- The text of the screen, `w` columns by `h` rows (120 by 40 if not
--- given), one line for each row.
local function screen(w, h) return table.concat(api.ui_snapshot(w or 120, h or 40), "\n") end

--- What the float of `K` says (`paw.ui.hover`): its title, then its lines,
--- one a row. Empty when no hover is open.
local function hover_text()
  local hover = paw.ui.hovered
  if not hover then return "" end
  local out = { hover.title }
  for _, line in ipairs(hover.lines) do
    out[#out + 1] = line.text
  end
  return table.concat(out, "\n")
end

local renders = 0
--- Render offline to a file under `T.scratch`. A plugin that took a
--- request (a model, a preset of its own) shows its new state only after
--- its next blocks, and a render plays the state the project keeps: wait
--- for those blocks first.
local function render(opts)
  if MANUAL then
    until_(function() return api.pending().plugins_owe == 0 end, "the plugins to show the state of their requests")
  end
  renders = renders + 1
  return paw.render(scratch .. "/render" .. renders .. ".wav", opts)
end

--- A part with a synth holding one note for `beats`.
local function tone(name, beats, pitch)
  local part = paw.add_part({ name = name })
  part:add_device("synth", { attack = 0.001, release = 0.01 })
  part:add_clip({ start = 0, length = beats, notes = { { pitch = pitch or "A3", start = 0, length = beats } } })
  return part
end

--- Peak of each channel of a WAV file written by `paw.render` at 16 bits,
--- optionally only between two times in seconds.
local function channel_peaks(info, from, to)
  local file = assert(io.open(info.path, "rb"))
  local data = file:read("*a")
  file:close()
  local at = data:find("data", 1, true) + 8
  local first = at + math.floor((from or 0) * info.sample_rate) * 4
  local last = to and math.min(#data - 1, at + math.floor(to * info.sample_rate) * 4) or #data - 1
  local peaks = { 0, 0 }
  local ch = 1
  for i = first, last - 1, 2 do
    local lo, hi = data:byte(i, i + 1)
    local v = lo + hi * 256
    if v >= 32768 then v = v - 65536 end
    peaks[ch] = math.max(peaks[ch], math.abs(v) / 32768)
    ch = 3 - ch
  end
  return peaks[1], peaks[2]
end

--- Frequency of the left channel of a WAV file written by `paw.render` at 16
--- bits, between two times in seconds, from its rising zero crossings.
local function frequency(info, from, to)
  local file = assert(io.open(info.path, "rb"))
  local data = file:read("*a")
  file:close()
  local at = data:find("data", 1, true) + 8
  local first = at + math.floor(from * info.sample_rate) * 4
  local last = math.min(#data - 1, at + math.floor(to * info.sample_rate) * 4)
  local rises, before = 0, 0
  for i = first, last - 1, 4 do
    local lo, hi = data:byte(i, i + 1)
    local v = lo + hi * 256
    if v >= 32768 then v = v - 65536 end
    if before < 0 and v >= 0 then rises = rises + 1 end
    before = v
  end
  return rises / (to - from)
end

local function read_file(path)
  local file = assert(io.open(path, "rb"))
  local data = file:read("*a")
  file:close()
  return data
end

--- Write `data` to the file at `path`, and make its folder first.
local function write_file(path, data)
  local folder = path:match("^(.*)/[^/]*$")
  if folder then os.execute("mkdir -p '" .. folder:gsub("'", "'\\''") .. "'") end
  local file = assert(io.open(path, "wb"))
  file:write(data)
  file:close()
end

--- The text of each file under the folder `dir`, in the order of their
--- paths: what a save wrote in a project folder, for a test that looks
--- for a field in it.
local function folder_text(dir)
  local out = {}
  local function walk(at)
    local entries = paw.api.read_dir(at)
    table.sort(entries, function(a, b) return a.name < b.name end)
    for _, e in ipairs(entries) do
      local path = at .. "/" .. e.name
      if e.is_dir then
        walk(path)
      else
        out[#out + 1] = read_file(path) or ""
      end
    end
  end
  walk(dir)
  return table.concat(out, "\n")
end

--- Write the project now to `path` as a JSON copy, as a safety copy holds
--- it, for a test that changes its text and opens it with
--- `paw.api.project_recover`. An edit not yet in an undo step becomes one.
--- Gives `path`.
local function json_copy(path)
  paw.api.undo_checkpoint()
  write_file(path, paw.api.project_file_text({ version = 1, project = paw.api.undo_project() }))
  return path
end

-- Helpers of the modal editing tests ------------------------------------------

--- A part with a synth and three clips of four beats, a note on every beat.
local function three_clips()
  fresh()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.focus("arrange")
  local t = paw.add_part({ name = "T" })
  t:add_device("synth", { cutoff = 900 })
  for i, name in ipairs({ "a", "b", "c" }) do
    local notes = {}
    for beat = 0, 3 do
      notes[#notes + 1] = { pitch = 60 + beat, start = beat, length = 1 }
    end
    t:add_clip({ name = name, start = (i - 1) * 4, length = 4, notes = notes })
  end
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  paw.opt.grid, paw.opt.note_grid, paw.opt.ripple = 1, 0.25, "off"
  api.undo_checkpoint()
  return t
end

--- Where a part's clips are: "a@0+4 b@4+4".
local function layout(t)
  local out = {}
  for _, c in ipairs(api.clip_list(t.id)) do
    out[#out + 1] = string.format("%s@%g+%g%s", c.name, c.start, c.length, c.muted and "m" or "")
  end
  return table.concat(out, " ")
end

--- A clip's notes: "60@0+1 61@1+1".
local function melody(clip)
  local notes = clip:notes()
  table.sort(notes, function(a, b)
    if a.start ~= b.start then return a.start < b.start end
    return a.pitch < b.pitch
  end)
  for i, n in ipairs(notes) do
    notes[i] = string.format("%d@%g+%g", n.pitch, n.start, n.length)
  end
  return table.concat(notes, " ")
end

--- The notes of the piano roll as a window that paints them is sent them:
--- the scene's `note` roles, in drawing order.
local function roll_notes()
  api.scene_forget(0)
  api.scene_roles(0, { "note" })
  paw.ui.render_scene("pianoroll", 120, 40, { w = 8, h = 16 })
  local patch = api.json_decode(api.scene_end(0, "roll_notes"))
  api.scene_forget(0)
  local out = {}
  for _, n in ipairs(patch.set) do
    if n.role == "note" then out[#out + 1] = n end
  end
  return out
end

--- Type keys as one undo step, sent on to the engine.
local function keys(text)
  paw.keymap.feed(text)
  paw.flush()
  api.undo_checkpoint()
end

--- Type keys through the input of the kernel, as the terminal sends them
--- (`api.input_keys`). `text` is keys, or a list of keys and events of the
--- mouse (`{ kind = "down", button = "right", x = 3, y = 4 }`), pastes
--- (`{ kind = "paste", text = "a b" }`) or new sizes of the terminal
--- (`{ kind = "resize", width = 120, height = 18 }`). First the
--- turn of the test ends: its edits, its events and the shape of the view
--- that the kernel takes keys in. Then the frame that waits is drawn, then
--- one turn for each input and the frame that the turn asks for. With
--- `opts.one_turn`, all inputs come in one turn, as inputs that come at
--- once. Gives how many times the kernel called each entry point of the
--- runtime in the turns of the inputs, and how many change events Lua
--- took: `T.input("x").key` is 1.
local function input(text, opts)
  local inputs = {}
  for _, item in ipairs(type(text) == "table" and text or { text }) do
    if type(item) == "string" then
      for _, key in ipairs(paw.keymap.parse(item)) do
        inputs[#inputs + 1] = key
      end
    else
      inputs[#inputs + 1] = item
    end
  end
  return api.input_keys(inputs, opts and opts.one_turn or nil)
end

-- The home folder of a test. env.sh gives the run a scratch HOME, and a test
-- reads no home folder of its own accord: a test of `~` takes a folder of its
-- own with T.home, so that what it expects does not depend on the run.
local ffi = require("ffi")
pcall(ffi.cdef, "int setenv(const char *name, const char *value, int overwrite);")
local run_home, homes = os.getenv("HOME"), 0

--- Make HOME `dir` (else a new folder under T.scratch) until the test ends,
--- and give the folder.
local function home(dir)
  if not dir then
    homes = homes + 1
    dir = scratch .. "/home-" .. homes
  end
  os.execute("mkdir -p '" .. dir .. "'")
  ffi.C.setenv("HOME", dir, 1)
  after(function() ffi.C.setenv("HOME", run_home, 1) end)
  return dir
end

-- The tests ------------------------------------------------------------------
--
-- This file is the runner and the helpers; the tests are in files of their
-- own: those of the runtime in `tests/<area>.lua`, those of an extension
-- beside it in `extensions/<name>/tests.lua` and `tests_<part>.lua`. The
-- runner loads each such file, in the order of their names. Each is a
-- function of one table, the helpers above:
--
--   local T = ...
--   T.test("the widget counts", function() T.fresh() T.eq(1 + 1, 2, "sum") end)

--- Write a 16-bit WAV file from one list of samples per channel, each from
--- -1 to 1. With no `right`, the right channel is a copy of `left`; with
--- `right` false, the file has one channel.
local function write_wav(path, left, right, rate)
  local mono = right == false
  right, rate = right or left, rate or 48000
  local channels = mono and 1 or 2
  local function u16(v) return string.char(v % 256, math.floor(v / 256) % 256) end
  local function u32(v) return u16(v % 65536) .. u16(math.floor(v / 65536)) end
  local function sample(v)
    local s = math.floor(v * 32767 + 0.5)
    return u16(s < 0 and s + 65536 or s)
  end
  local data = {}
  for i = 1, #left do
    data[#data + 1] = sample(left[i])
    if not mono then data[#data + 1] = sample(right[i]) end
  end
  data = table.concat(data)
  write_file(
    path,
    "RIFF"
      .. u32(36 + #data)
      .. "WAVEfmt "
      .. u32(16)
      .. u16(1)
      .. u16(channels)
      .. u32(rate)
      .. u32(rate * 2 * channels)
      .. u16(2 * channels)
      .. u16(16)
      .. "data"
      .. u32(#data)
      .. data
  )
  return path
end

--- Write a 16-bit WAV file of `seconds` at 48 kHz, both channels at one
--- `level` from 0 to 1. Fast for long files, which paw decodes apart from
--- the kernel. The file is written beside `path` and moved there, so that
--- paw never reads half of it.
local function steady_wav(path, seconds, level)
  local function u32(v)
    return string.char(v % 256, math.floor(v / 256) % 256, math.floor(v / 65536) % 256, math.floor(v / 16777216))
  end
  local s = math.floor(level * 32767 + 0.5)
  local frame = string.char(s % 256, math.floor(s / 256)):rep(2)
  local data = frame:rep(seconds * 48000)
  write_file(
    path .. ".part",
    "RIFF"
      .. u32(36 + #data)
      .. "WAVEfmt "
      .. u32(16)
      .. "\1\0\2\0"
      .. u32(48000)
      .. u32(192000)
      .. "\4\0\16\0"
      .. "data"
      .. u32(#data)
      .. data
  )
  os.rename(path .. ".part", path)
  return path
end

--- The left channel of a 16-bit stereo render, as numbers from -1 to 1:
--- every frame, or `count` frames from the frame `from`.
local function samples(info, from, count)
  local data = read_file(info.path)
  local at = data:find("data", 1, true) + 8 + (from or 0) * 4
  local last = count and math.min(#data - 3, at + (count - 1) * 4) or #data - 3
  local out = {}
  for i = at, last, 4 do
    local lo, hi = data:byte(i, i + 1)
    local v = lo + hi * 256
    out[#out + 1] = (v >= 32768 and v - 65536 or v) / 32768
  end
  return out
end

-- The set of visual mode, as the pointer and the keys choose it ------------------

--- The ids of the clips of the set of the arrange view, in order.
local function chosen_clips()
  local sel = paw.ui.focused == "arrange" and paw.selection.get()
  local out = {}
  for id in pairs(sel and sel.kind == "clip" and paw.selection.ids(sel) or {}) do
    out[#out + 1] = id
  end
  table.sort(out)
  return out
end

--- Every note of the set of the roll as `{ clip, place }`, by clip and place.
local function chosen_refs()
  local by_clip = paw.ui.focused == "pianoroll" and paw.selection.notes(paw.selection.get()) or {}
  local out = {}
  for clip, ids in pairs(by_clip) do
    for place, n in ipairs(api.clip_notes(clip)) do
      if ids[n.id] then out[#out + 1] = { clip, place } end
    end
  end
  table.sort(out, function(a, b) return a[1] < b[1] or (a[1] == b[1] and a[2] < b[2]) end)
  return out
end

--- The places of the notes of `clip` in the set of the roll, in order.
local function chosen_notes(clip)
  local out = {}
  for _, ref in ipairs(chosen_refs()) do
    if ref[1] == clip then out[#out + 1] = ref[2] end
  end
  return out
end

local T = {
  chosen_clips = chosen_clips,
  chosen_refs = chosen_refs,
  chosen_notes = chosen_notes,
  test = test,
  last = last,
  after = after,
  eq = eq,
  near = near,
  fails = fails,
  expect_error = expect_error,
  take_errors = unexpected_errors,
  fresh = fresh,
  restore_layout = restore_layout,
  start = start,
  move_master = move_master,
  screen = screen,
  hover_text = hover_text,
  render = render,
  tone = tone,
  until_ = until_,
  settle = settle,
  advance = advance,
  advance_until = advance_until,
  until_meters_at_rest = until_meters_at_rest,
  metered = metered,
  manual = MANUAL,
  next_block = next_block,
  stepped = stepped,
  meter = meter,
  level = level,
  until_beat = until_beat,
  wakes = wakes,
  until_recorded = until_recorded,
  stop = stop,
  scratch = scratch,
  scratch_id = scratch_id,
  home = home,
  read_file = read_file,
  write_wav = write_wav,
  steady_wav = steady_wav,
  samples = samples,
  write_file = write_file,
  json_copy = json_copy,
  folder_text = folder_text,
  frequency = frequency,
  channel_peaks = channel_peaks,
  three_clips = three_clips,
  layout = layout,
  melody = melody,
  keys = keys,
  input = input,
  roll_notes = roll_notes,
}
-- T.expect_screen and the check of unused golden files (tests/tools/golden.lua).
local golden_unused = dofile("tests/tools/golden.lua")(T)
build_project = dofile("tests/tools/project.lua")(T)

-- Text fixtures ------------------------------------------------------------------
--
-- `T.check_keys(fixture, keys, expected, what)` makes the project of
-- `fixture` after `T.start()`, types `keys` with `T.keys`, and compares the
-- project with `expected`. A failure prints the project as a fixture, ready
-- to paste. `T.fixture(text)` only makes the project (and gives its parts
-- by name), and `T.fixture_text()` gives the project as a fixture.
-- tests/tools/fixture.lua holds them.
--
-- A fixture is a small project in a Lua string, one item on each line.
-- The indent is for the eye; `--` starts a comment:
--
--   part Lead            -- a part (with a synth), named Lead
--     clip a 0+4          -- a MIDI clip named a, at beat 0, 4 beats long
--       60 0+0.5          -- a note: pitch 60, at beat 0 of the clip, half a beat
--       64 0.5+0.5 *      -- `*`: the note is chosen (selected)
--       cursor 64@0.5     -- the piano roll is open on this clip, with its
--                         -- cursor at pitch 64, beat 0.5 of the roll
--     cursor @2           -- or: the arrange view, its cursor on this part at beat 2
--   mode x v              -- the mode, when it is not normal (expected side only)
--
-- The project that a check prints has its clips and notes in the order they
-- start (the lower pitch first), the cursor of the view that has the focus,
-- and `*` on the notes that the pointer or a selection of visual mode chose.
dofile("tests/tools/fixture.lua")(T)
dofile("tests/tools/helpers.lua")(T)
local files = {}
local function lua_files(dir, pattern)
  local found = {}
  for _, entry in ipairs(api.read_dir(dir)) do
    if not entry.is_dir and entry.name:match(pattern) and entry.name ~= "suite.lua" then
      found[#found + 1] = dir .. "/" .. entry.name
    end
  end
  table.sort(found)
  for _, path in ipairs(found) do
    files[#files + 1] = path
  end
end
if fixture then
  lua_files(fixture, "%.lua$")
else
  lua_files("tests", "%.lua$")
  local extensions = {}
  for _, entry in ipairs(api.read_dir("extensions")) do
    if entry.is_dir then extensions[#extensions + 1] = entry.name end
  end
  table.sort(extensions)
  for _, name in ipairs(extensions) do
    lua_files("extensions/" .. name, "^tests[%w_]*%.lua$")
  end
end
-- A part is a file of tests/, or all the test files of one extension: a
-- file of an extension can use what an earlier file of it set up
-- (tests_tone3000_auth.lua). The leak check runs after each part, and the
-- harness runs whole parts. tests/harness/src/lib.rs (`parts_in`) lists the
-- parts by the same rule.
local function part_of(path) return path:match("^(extensions/[^/]+/)") or path end
--- The parts of the suite, in their order: tests/runner.lua compares
--- them with the parts that the harness lists.
function T.parts()
  local out, seen = {}, {}
  for _, path in ipairs(files) do
    local part = part_of(path)
    if not seen[part] then
      seen[part] = true
      out[#out + 1] = part
    end
  end
  return out
end
local parts_found = {}
for _, path in ipairs(files) do
  local part = part_of(path)
  if not only_parts or only_parts[part] then
    parts_found[part] = true
    loading, loading_file = part, path
    assert(loadfile(path))(T)
  end
end
loading, loading_file = nil, nil
for _, part in ipairs(only_parts or {}) do
  if not parts_found[part] then
    refuse("the part has test files", "PAW_TEST_PART names " .. part .. ", and no test file is in that part")
    return
  end
end
for _, t in ipairs(lasts) do
  tests[#tests + 1] = t
end

-- The leak check ---------------------------------------------------------------
--
-- After the tests of a part ran, the runner compares what a test can leave
-- behind with how it was at the start of the run: the event handlers,
-- timers, key mappings and query fields that the code of a test file made,
-- the query fields of the core that a test removed, and the loaded
-- extensions. The runner puts each of them back, so that the next part
-- starts as it does in the full suite, whatever ran before it. A handler,
-- timer or key mapping of test code that is still there, and an extension
-- that the runner cannot unload, fail "<part> leaves no state behind".
-- The runner also compares the state of the kernel that no registry holds
-- (`kernel` below). Any change of it is a leak, whatever code made it, and
-- the message names the first test that left it.
-- `tests/leaks-allowed.txt` lists the leaks that are known, one
-- "<part> <kind>" on each line: the list only gets shorter.

local kinds = { "hooks", "timers", "keys", "query_fields", "extensions", "engine", "midi", "step", "held", "plugins" }
local watched = { hooks = true, timers = true, keys = true, query_fields = true }
-- The registries where a test also must not remove an entry that is not
-- its own: an entry of the core that goes changes each test after it.
local core_kept = { query_fields = true }

-- Whether a function's source is a test file: a file of tests/ or of an
-- extension, or a file of the fixture folder (tests/runner.lua).
local function of_tests(fn)
  if type(fn) ~= "function" then return false end
  local source = debug.getinfo(fn, "S").source
  return source:match("^@tests/") ~= nil
    or source:match("^@extensions/[^/]+/tests[%w_]*%.lua$") ~= nil
    or (fixture ~= nil and source:sub(2, #fixture + 2) == fixture .. "/")
end

-- Whether an entry of a registry is a test's: a function of a test file,
-- or a table with one among its fields (a key mapping, an event handler).
local function made_by_tests(value)
  if of_tests(value) then return true end
  if type(value) ~= "table" then return false end
  for _, v in pairs(value) do
    if of_tests(v) then return true end
  end
  return false
end

local registries = {}
for _, reg in ipairs(paw.registry.all()) do
  if watched[reg.kind] then registries[reg.kind] = reg end
end

-- Put `value` back at `key` of `reg` (nil removes the entry there).
local function put_back(reg, key, value)
  reg:remove(key)
  if value ~= nil and reg:get(key) ~= value then reg:put(key, value) end
end

local plugin_formats = { clap = true, lv2 = true, vst3 = true }

-- The kinds of plugin devices, as a set.
local function plugin_kinds()
  local out = {}
  for _, info in ipairs(api.device_types()) do
    if plugin_formats[info.format] then out[info.kind] = true end
  end
  return out
end

-- State of the kernel that a test can change with the API, outside the
-- registries. `read` gives a label in words, which the check compares, and
-- the value that `put` takes to put it back. `put` runs in the order of the
-- list: an engine restart also empties the MIDI test ports. A state with
-- `each_part` is read only at the end of each part, because the read is
-- slow: then the message names no test.
local kernel = {
  {
    -- The audio backend and its settings (`api.engine_restart`).
    kind = "engine",
    read = function()
      local e = api.engine_get()
      local label = string.format("%s %g Hz %d frames", e.backend, e.sample_rate, e.buffer_size)
      return label .. (e.midi and " with MIDI" or ""), e
    end,
    put = function(e)
      api.engine_restart({
        backend = e.backend,
        sample_rate = e.sample_rate,
        buffer_size = e.buffer_size,
        midi = e.midi,
      })
    end,
  },
  {
    -- The MIDI inputs: the test ports on the null backend
    -- (`api.midi_test_ports`), and the ports of the program's own
    -- (`paw.midi.open_port`), which are marked "own".
    kind = "midi",
    read = function()
      local names, tests, own = {}, {}, {}
      for _, port in ipairs(api.midi_inputs()) do
        if port.own then
          own[port.name] = true
          names[#names + 1] = port.name .. " (own)"
        else
          tests[#tests + 1] = port.name
          names[#names + 1] = port.name
        end
      end
      return "ports {" .. table.concat(names, ", ") .. "}", { tests = tests, own = own }
    end,
    put = function(ports)
      api.midi_test_ports(ports.tests)
      for _, port in ipairs(api.midi_inputs()) do
        if port.own and not ports.own[port.name] then api.midi_close_port(port.name) end
      end
    end,
  },
  {
    -- The step input controls that Lua bound and no file saved.
    kind = "step",
    read = function()
      local sources = {}
      for _, b in ipairs(paw.step.bindings()) do
        if not b.saved then sources[#sources + 1] = paw.step.source_text(b.source) end
      end
      table.sort(sources)
      return "controls {" .. table.concat(sources, ", ") .. "}", sources
    end,
    put = function(sources)
      local keep = {}
      for _, text in ipairs(sources) do
        keep[text] = true
      end
      for _, b in ipairs(paw.step.bindings()) do
        if not b.saved and not keep[paw.step.source_text(b.source)] then paw.step.unbind(b.source) end
      end
    end,
  },
  {
    -- The parts that the engine plays from a file (`api.engine_hold`).
    kind = "held",
    read = function()
      local ids = api.engine_held()
      return "parts {" .. table.concat(ids, ", ") .. "}", ids
    end,
    put = function(ids)
      local keep = {}
      for _, id in ipairs(ids) do
        keep[id] = true
      end
      for _, id in ipairs(api.engine_held()) do
        if not keep[id] then pcall(api.engine_hold, id, nil) end
      end
    end,
  },
  {
    -- The plugin folders that Lua added (`api.plugins_add_dir`) and the
    -- plugin kinds. The list of all kinds is slow with many plugins.
    kind = "plugins",
    each_part = true,
    read = function()
      local dirs = api.plugins_dirs()
      if not dirs then return "no plugins", nil end
      local kinds, count = plugin_kinds(), 0
      for _ in pairs(kinds) do
        count = count + 1
      end
      return string.format("%d kinds, %d folders", count, #dirs.clap), { kinds = kinds, folders = dirs.clap }
    end,
    put = function(was)
      if not was then return end
      local known = {}
      for _, dir in ipairs(was.folders) do
        known[dir] = true
      end
      for _, dir in ipairs(api.plugins_dirs().clap) do
        if not known[dir] then
          paw.plugins.remove_dir(dir)
          api.plugins_remove_dir(dir, {})
        end
      end
      local added = {}
      for kind in pairs(plugin_kinds()) do
        if not was.kinds[kind] then added[#added + 1] = kind end
      end
      -- No folder holds them: only the kinds go.
      if #added > 0 then api.plugins_remove_dir("", added) end
    end,
  },
}

-- The entries of the watched registries, by kind and key, the loaded
-- extensions, and the state of the kernel, by kind.
local function fingerprint()
  local out = { extensions = {}, kernel = {} }
  for name in pairs(paw.ext.loaded) do
    out.extensions[name] = true
  end
  for kind, reg in pairs(registries) do
    out[kind] = reg:entries()
  end
  for _, state in ipairs(kernel) do
    local label, value = state.read()
    out.kernel[state.kind] = { label = label, value = value }
  end
  return out
end

-- What the tests changed since `base`, by kind, in words.
local function differences(base, now)
  local out = {}
  for kind, reg in pairs(registries) do
    local words = {}
    local function label(key, value) return reg:label(key, value) or tostring(key) end
    for key, value in pairs(now[kind]) do
      if value ~= base[kind][key] and made_by_tests(value) then
        words[#words + 1] = (base[kind][key] and "~" or "+") .. label(key, value)
      end
    end
    for key, value in pairs(base[kind]) do
      if now[kind][key] == nil and (made_by_tests(value) or core_kept[kind]) then
        words[#words + 1] = "-" .. label(key, value)
      end
    end
    if #words > 0 then
      table.sort(words)
      if #words > 6 then words = { table.concat(words, ", ", 1, 6) .. " and " .. (#words - 6) .. " more" } end
      out[kind] = table.concat(words, ", ")
    end
  end
  local changed = {}
  for name in pairs(now.extensions) do
    if not base.extensions[name] then changed[#changed + 1] = "+" .. name end
  end
  for name in pairs(base.extensions) do
    if not now.extensions[name] then changed[#changed + 1] = "-" .. name end
  end
  table.sort(changed)
  if #changed > 0 then out.extensions = table.concat(changed, ", ") end
  for _, state in ipairs(kernel) do
    local was, is = base.kernel[state.kind].label, now.kernel[state.kind].label
    if was ~= is then out[state.kind] = was .. " -> " .. is end
  end
  return out
end

-- Unload the extensions that the tests loaded since `base`. An extension
-- that another requires goes after it. Its unload also removes the plugin
-- folders that it added.
local function unload_new_extensions(base)
  local left = true
  while left do
    left = false
    for name in pairs(paw.ext.loaded) do
      if not base.extensions[name] and pcall(paw.ext.unload, name, { force = true }) and not paw.ext.loaded[name] then
        left = true
      end
    end
  end
end

-- Put back what the tests changed since `base`: the entries that test code
-- made, the extensions (those loaded since are unloaded), and the state of
-- the kernel.
local function reset(base, now)
  for _, state in ipairs(kernel) do
    if base.kernel[state.kind].label ~= state.read() then pcall(state.put, base.kernel[state.kind].value) end
  end
  for kind, reg in pairs(registries) do
    for key, value in pairs(now[kind]) do
      if value ~= base[kind][key] and made_by_tests(value) then pcall(put_back, reg, key, base[kind][key]) end
    end
    if core_kept[kind] then
      for key, value in pairs(base[kind]) do
        if now[kind][key] == nil then pcall(reg.put, reg, key, value) end
      end
    end
  end
  unload_new_extensions(base)
end

local allowed, allowed_path = {}, "tests/leaks-allowed.txt"
do
  local file = io.open(allowed_path)
  if file then
    for line in file:lines() do
      local path, kind = line:match("^([^#%s]%S*)%s+(%S+)")
      if path then allowed[path .. " " .. kind] = true end
    end
    file:close()
  end
end

-- Run ------------------------------------------------------------------------

-- The words of `suite.sh only`, one on each line: a test runs when its name
-- holds one of them.
local words = {}
for word in ((...) or ""):gmatch("[^\n]+") do
  words[#words + 1] = word
end
local function wanted(name)
  if #words == 0 then return true end
  for _, word in ipairs(words) do
    if name:find(word, 1, true) then return true end
  end
  return false
end
-- The list of the harness: the parts that `only` runs, in both passes.
if list_parts then
  local listed = {}
  for _, t in ipairs(tests) do
    if wanted(t.name) and not listed[t.part] then
      listed[t.part] = true
      print("part\t" .. t.part)
    end
  end
  api.quit(0)
  return
end
-- The live pass (PAW_TEST_LIVE=1, on the wall clock) runs the live tests
-- only. The pass on the manual clock runs the others.
local live_pass = os.getenv("PAW_TEST_LIVE") == "1"
if live_pass and MANUAL then
  error("PAW_TEST_LIVE=1 runs the live tests on the wall clock: start paw without --clock manual")
end
local function in_pass(t)
  if t.tier and not tiers_on[t.tier] then return false end
  if live_pass then return t.live ~= nil end
  return not (MANUAL and t.live)
end
local selected, whole, live_left, tier_left = {}, {}, 0, {}
for _, t in ipairs(tests) do
  if in_pass(t) and wanted(t.name) then
    selected[#selected + 1] = t
    whole[t.part] = (whole[t.part] or 0) + 1
  elseif t.tier and not tiers_on[t.tier] and wanted(t.name) then
    if not live_pass then tier_left[t.tier] = (tier_left[t.tier] or 0) + 1 end
  elseif t.live and wanted(t.name) then
    live_left = live_left + 1
  end
end
-- The pass on the manual clock says how many live tests it left to the
-- live pass: the harness starts the live pass only when there are some.
if MANUAL then print("live tests: " .. live_left) end
for _, tier in ipairs(TIERS) do
  if tier_left[tier] then
    print(string.format("tier %s: %d tests skipped (tests/tools/suite.sh --tier %s)", tier, tier_left[tier], tier))
  elseif tiers_on[tier] then
    print("tier " .. tier .. ": runs")
  end
end

-- The order of a shuffled run. The parts move as wholes, so that the leak
-- check after each part stays true, and the tests of each part move inside
-- it. The tests of `T.last` stay after all the others. The random numbers
-- come from the seed only (the "minimal standard" generator of Park and
-- Miller, exact in the doubles of LuaJIT), so a seed gives the same order
-- with each binary.
local function shuffled(list, seed)
  local state = seed % 2147483646 + 1
  local function below(n)
    state = state * 16807 % 2147483647
    return state % n + 1
  end
  local groups, group_of, lasts_run = {}, {}, {}
  for _, t in ipairs(list) do
    if t.last then
      lasts_run[#lasts_run + 1] = t
    else
      if not group_of[t.part] then
        group_of[t.part] = {}
        groups[#groups + 1] = group_of[t.part]
      end
      table.insert(group_of[t.part], t)
    end
  end
  local function shuffle(items)
    for i = #items, 2, -1 do
      local j = below(i)
      items[i], items[j] = items[j], items[i]
    end
  end
  shuffle(groups)
  local out = {}
  for _, group in ipairs(groups) do
    shuffle(group)
    for _, t in ipairs(group) do
      out[#out + 1] = t
    end
  end
  shuffle(lasts_run)
  for _, t in ipairs(lasts_run) do
    out[#out + 1] = t
  end
  return out
end
if shuffle_seed then
  print("shuffle seed " .. shuffle_seed)
  selected = shuffled(selected, shuffle_seed)
end

-- Only a part whose every test ran is checked: a filter that leaves out
-- the test that puts a setting back must not fail.
local in_part = {}
for _, t in ipairs(tests) do
  if in_pass(t) then in_part[t.part] = (in_part[t.part] or 0) + 1 end
end

-- The options as the run started. The runner gives them back after each
-- test, so a test never sees what an earlier test set: the leak check does
-- not need to look at them.
-- Each window that the screen keeps is drawn too, and a test fails when
-- one drew other cells with the same stamp (paw/ui.tl). It is set
-- before the snapshot of the options, so each test gets it back.
paw.opt.check_stamps = true
-- A position with a fraction of a tick is an error, not rounded
-- (paw/timegrid.tl): the motions must give whole ticks.
paw.timegrid.strict = true
paw.opt.termpalette = false
--- The tests run on a fixed grid of a beat and of a sixteenth, as they
--- did before the grid followed the zoom: a test of the `auto` grid sets it.
paw.opt.grid, paw.opt.note_grid = 1, 0.25
if not live_pass then paw.opt.stall_ms = 0 end
if MANUAL then paw.opt.lua_limit = 30000 end
local start_options = paw.option.snapshot()
local base = fingerprint()
local leaked = {}
-- The first test of the part that left each kind of kernel state changed,
-- by kind. A test that puts the state back clears its entry.
local left_by = {}
local function note_kernel(t)
  for _, state in ipairs(kernel) do
    if not state.each_part then
      if state.read() == base.kernel[state.kind].label then
        left_by[state.kind] = nil
      elseif not left_by[state.kind] then
        left_by[state.kind] = t.name
      end
    end
  end
end
-- The results ------------------------------------------------------------------
--
-- Each result is a line of the output, which the harness (tests/harness) and
-- tests/tools/suite.sh read: "ok", "skip", "FAIL" or "quarantined", then the
-- name of the test, and the error on the lines after it.
local function report(status, name, detail, ms)
  local indented = detail and ("\n      " .. tostring(detail):gsub("\n", "\n      ")) or ""
  local took = ms and string.format(" [%d ms]", ms) or ""
  if status == "ok" then
    print("ok    " .. name .. (detail and (" (" .. detail .. ")") or "") .. took)
  elseif status == "skip" then
    print("skip  " .. name .. " (" .. detail .. ")" .. took)
  elseif status == "quarantined" then
    print("quarantined  " .. name .. " (waits for: " .. quarantined[name] .. ")" .. took .. indented)
  else
    failed = failed + 1
    print("FAIL  " .. name .. took .. indented)
  end
end

--- In a group of parts in one paw, the next part starts with the meters
--- at rest and no held peak, as in a paw of its own. `fresh` does the same
--- for each test.
local function meters_of_a_new_paw()
  if stepped() then pcall(until_meters_at_rest) end
end

local function check(part)
  unload_new_extensions(base)
  local now = fingerprint()
  local found = differences(base, now)
  for kind, name in pairs(left_by) do
    if found[kind] then found[kind] = found[kind] .. ' (test "' .. name .. '")' end
  end
  left_by = {}
  reset(base, now)
  -- The runner unloads the extensions that the tests loaded: only one that
  -- it cannot unload, or one that a test unloaded, is a leak.
  found.extensions = differences(base, fingerprint()).extensions
  if whole[part] ~= in_part[part] then return end
  local news = {}
  for _, kind in ipairs(kinds) do
    if found[kind] then
      leaked[part .. " " .. kind] = true
      if not allowed[part .. " " .. kind] then news[#news + 1] = kind .. " " .. found[kind] end
    end
  end
  local name = part .. " leaves no state behind"
  if #news > 0 then
    report("FAIL", name, "changed: " .. table.concat(news, "; "))
  else
    report("ok", name)
  end
end

--- The windows that drew other cells with the same stamp while `fn` ran.
local function stamps_kept(fn)
  local misses = paw.ui.stamp_misses
  for i = #misses, 1, -1 do
    misses[i] = nil
  end
  local skipped = fn()
  if #misses > 0 then error(table.concat(misses, "\n"), 0) end
  return skipped
end

-- Whether a test drew at a size of its own (`api.ui_snapshot`,
-- `api.ui_frame_snapshot`, `api.ui_move_snapshot`). The windows keep that
-- size, so the next draw at the size of the terminal makes `win.resized`,
-- which costs a Lua turn in a test that counts them.
local snapshot_size
for _, name in ipairs({ "ui_snapshot", "ui_frame_snapshot", "ui_move_snapshot" }) do
  local draw = api[name]
  api[name] = function(width, height, ...)
    local w, h = api.ui_size()
    if width ~= nil and (width ~= w or (height ~= nil and height ~= h)) then snapshot_size = true end
    return draw(width, height, ...)
  end
end

-- The wakes that workers missed before the test that runs.
local missed_wakes = api.pending().missed_wakes

local memlog_path = os.getenv("PAW_TEST_MEMLOG")

local function status_kb(field)
  local file = io.open("/proc/self/status")
  if not file then return 0 end
  local text = file:read("*a")
  file:close()
  return tonumber(text:match(field .. ":%s*(%d+)")) or 0
end

--- With PAW_TEST_MEMLOG, one line for each test in that file: the part,
--- the Lua heap in kB, the resident memory and its peak in kB, the name,
--- with PAW_TEST_MEMLOG_LIVE the heap after a full cycle, the data memory
--- (VmData, what the limit PAW_TEST_MEMORY counts) and the peak of the
--- address space (VmPeak, an upper bound of the data peak), all in kB.
local function memlog(t)
  if not memlog_path then return end
  local file = io.open(memlog_path, "a")
  if not file then return end
  local heap = collectgarbage("count")
  local live = heap
  if os.getenv("PAW_TEST_MEMLOG_LIVE") then
    collectgarbage("collect")
    live = collectgarbage("count")
  end
  file:write(
    string.format(
      "%s\t%d\t%d\t%d\t%s\t%d\t%d\t%d\n",
      t.part,
      heap,
      status_kb("VmRSS"),
      status_kb("VmHWM"),
      t.name,
      live,
      status_kb("VmData"),
      status_kb("VmPeak")
    )
  )
  file:close()
end

-- Run one test, and report its result.
local function run(t)
  -- An error that came between two tests is of no test.
  reported, expected = {}, {}
  -- The messages of the tests before go. The list keeps the last 500
  -- (paw/messages.tl): once it is full, a test that counts the messages
  -- that came (`#paw.ui.messages()` before and after) sees none. And the
  -- message on the command line would go off it while this test draws.
  api.messages_forget()
  test_began = api.now()
  local wall_began = api.real_ms()
  local ok, err = xpcall(stamps_kept, debug.traceback, t.fn)
  test_began = nil
  require("paw.collector").settle()
  memlog(t)
  for j = #cleanups, 1, -1 do
    pcall(cleanups[j])
    cleanups[j] = nil
  end
  paw.option.restore(start_options)
  -- A test that builds the state with no connection that watches it, or
  -- that draws a mixer column, leaves the options that they read heard: the next test would count a Lua
  -- turn for each change of them. A connection forgets them when it stops.
  paw.frontend.forget_reads()
  require("paw.views.mixer_strip").forget_reads()
  if snapshot_size then
    snapshot_size = nil
    api.ui_snapshot(api.ui_size())
    require("paw.collector").settle()
  end
  note_kernel(t)
  -- A test that skips did not reach what it expects; a test that failed
  -- also names the errors, which can be why.
  local errors = unexpected_errors()
  -- A worker that did not ring the loop when its work ended: a bug, which
  -- the safety tick hid (the log of `:messages` names its kind). The step
  -- judges a ring that was late when the test ended.
  api.step()
  local missed = api.pending().missed_wakes
  if missed > missed_wakes then
    errors[#errors + 1] =
      string.format("%d missed wakes: a worker did not ring when its work ended", missed - missed_wakes)
    missed_wakes = missed
  end
  errors = table.concat(errors, "\n")
  local ms = math.floor(api.real_ms() - wall_began + 0.5)
  if ok and type(err) ~= "string" and errors ~= "" then
    ok, err = false, errors
  elseif not ok and errors ~= "" then
    err = tostring(err) .. "\n" .. errors
  end
  if ok and type(err) == "string" then
    report("skip", t.name, err, ms)
  elseif ok and quarantined[t.name] then
    report("ok", t.name, "quarantined, and it passed: its line can go when the fix is merged", ms)
  elseif ok then
    report("ok", t.name, nil, ms)
  elseif quarantined[t.name] then
    report("quarantined", t.name, err, ms)
  else
    report("FAIL", t.name, err, ms)
  end
end

--- Load the test files of the parts of `list` again, in their order, and
--- give each test of `list` its new function. A round of `repeat` then
--- starts each file as the first round did: a file keeps a module or a
--- handler of its own at its top, which the leak check of the round before
--- took away.
local function reload(list)
  local wanted = {}
  for _, t in ipairs(list) do
    wanted[t.part] = true
  end
  local kept_tests, kept_lasts = tests, lasts
  tests, lasts = {}, {}
  for _, path in ipairs(files) do
    if wanted[part_of(path)] then
      loading, loading_file = part_of(path), path
      assert(loadfile(path))(T)
    end
  end
  loading, loading_file = nil, nil
  local fresh = {}
  for _, group in ipairs({ tests, lasts }) do
    for _, t in ipairs(group) do
      fresh[t.file .. "\0" .. t.name] = t.fn
    end
  end
  tests, lasts = kept_tests, kept_lasts
  for _, t in ipairs(list) do
    t.fn = fresh[t.file .. "\0" .. t.name] or t.fn
  end
end

for round = 1, rounds do
  local failed_before = failed
  if round > 1 then
    reload(selected)
    -- What the files made as they loaded is part of the start again.
    base = fingerprint()
  end
  for i, t in ipairs(selected) do
    run(t)
    local next_test = selected[i + 1]
    if not next_test or next_test.part ~= t.part then check(t.part) end
    if next_test and next_test.part ~= t.part then meters_of_a_new_paw() end
  end
  if rounds > 1 and failed > failed_before then
    print(string.format("\nrepeat: run %d of %d failed", round, rounds))
    break
  end
end
-- An entry of the allow-list whose part ran whole, its live tests too, and
-- leaked nothing of that kind is out of date: the list only gets shorter.
local has_live = {}
for _, t in ipairs(tests) do
  if t.live then has_live[t.part] = true end
end
local stale = {}
for entry in pairs(allowed) do
  local part = entry:match("^(%S+)")
  if whole[part] and whole[part] == in_part[part] and not has_live[part] and not leaked[entry] then
    stale[#stale + 1] = entry
  end
end
table.sort(stale)
if #stale > 0 then
  report(
    "FAIL",
    "the leak allow-list holds no leak that is gone",
    "remove from " .. allowed_path .. ": " .. table.concat(stale, ", ")
  )
end
failed = failed + golden_unused()
os.execute("rm -rf '" .. scratch .. "'")
local left = {}
for path in pairs(files_before and checkout_files() or {}) do
  -- Code and pages that a person writes while the suite runs, and the golden
  -- screens that PAW_BLESS=1 writes, are not left behind by a test.
  if
    not files_before[path]
    and not path:match("%.rs$")
    and not path:match("%.lua$")
    and not path:match("%.md$")
    and not path:match("/screens/[^/]+/[^/]+%.txt$")
  then
    left[#left + 1] = path
  end
end
table.sort(left)
if #left > 0 then
  report("FAIL", "the tests leave no new files in the checkout", "left: " .. table.concat(left, ", "))
end
print(failed == 0 and "\nall passed" or ("\n" .. failed .. " failed"))
api.quit(failed == 0 and 0 or 1)
