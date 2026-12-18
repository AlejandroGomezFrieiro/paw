-- The runner of the tests (tests/suite.lua) on test files of a fixture: a
-- second paw runs the runner on a folder with test files, a quarantine list
-- and a list of the kernel API of its own (PAW_TEST_FIXTURE), and the test
-- reads what it printed and the files that it wrote.
local T = ...
local test, eq = T.test, T.eq
local ffi = require("ffi")

pcall(ffi.cdef, "long readlink(const char *path, char *buf, size_t size);")

-- The paw that runs this suite: the child runs the same binary.
local function this_paw()
  local buf = ffi.new("char[4096]")
  local n = tonumber(ffi.C.readlink("/proc/self/exe", buf, 4096))
  assert(n > 0, "the path of the paw binary")
  return ffi.string(buf, n)
end

local runs = 0

--- Run the runner on a fixture folder that holds `files` (name -> text),
--- with `env` (name -> value) in its environment, and `words` (the words of
--- `only`, one on each line) if given. In a value of `env`, `<dir>` is the
--- fixture folder. Gives what it printed, and whether it passed.
local function run_fixture(files, env, words)
  runs = runs + 1
  local dir = T.scratch .. "/runner-" .. runs
  os.execute("mkdir -p '" .. dir .. "/home'")
  for name, text in pairs(files) do
    os.execute("mkdir -p '" .. (dir .. "/" .. name):match("^(.*)/[^/]*$") .. "'")
    T.write_file(dir .. "/" .. name, text)
  end
  -- The child gets folders of its own, and none of the settings of this run.
  local vars = {
    "env -u PAW_TEST_PART -u PAW_TEST_LIST -u PAW_TEST_LIVE -u PAW_TEST_REPEAT -u PAW_TEST_SHUFFLE -u PAW_TEST_TIERS -u PAW_BLESS",
    "PAW_TEST_FIXTURE='" .. dir .. "'",
    "HOME='" .. dir .. "/home'",
  }
  for _, name in ipairs({ "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME" }) do
    vars[#vars + 1] = name .. "='" .. dir .. "/" .. name:lower() .. "'"
  end
  for name, value in pairs(env or {}) do
    vars[#vars + 1] = name .. "='" .. value:gsub("<dir>", dir) .. "'"
  end
  local pipe = io.popen(
    table.concat(vars, " ")
      .. " '"
      .. this_paw()
      .. "' --clean --no-plugins --audio null --clock manual -l tests/suite.lua"
      .. (words and (" '" .. words .. "'") or "")
      .. ' 2>&1; echo "exit $?"'
  )
  -- LuaJIT's close of a pipe does not give the code of the process: the
  -- shell prints it on the last line.
  local printed = pipe:read("*a")
  pipe:close()
  local code = printed:match("\nexit (%d+)\n$")
  return printed, code == "0"
end

-- A fixture file: a test that passes, a test that skips, a test that always
-- fails, and a quarantined test that passes.
local FOUR = [[
local T = ...
T.test("a test that passes", function() end)
T.test("a test that skips", function() return "no such tool here" end)
T.test("a test that always fails", function() error("the flaky thing") end)
T.test("a quarantined test that passes", function() end)
]]

test("a failure of a quarantined test is reported, and the run does not fail", function()
  local printed, passed = run_fixture({
    ["four.lua"] = FOUR,
    ["quarantine.txt"] = "# the list\na test that always fails\tthe fix of the flaky thing\n"
      .. "a quarantined test that passes\tanother fix\n",
  })
  eq(
    printed:find("quarantined  a test that always fails (waits for: the fix of the flaky thing)", 1, true) ~= nil,
    true,
    printed
  )
  eq(printed:find("ok    a quarantined test that passes (quarantined, and it passed", 1, true) ~= nil, true, printed)
  eq(printed:match("\n([^\n]*)\nexit %d+\n$"), "all passed", "the last line")
  eq(passed, true, "the run passes")
end)

test("a line of the quarantine list with no fix fails the run, and names the line", function()
  local printed, passed = run_fixture({
    ["four.lua"] = FOUR,
    ["quarantine.txt"] = "# the list\na test that always fails\tthe fix\na test that skips\t \n",
  })
  eq(
    printed:find("quarantine.txt:3 has no tab and fix after the name of the test: a test that skips", 1, true) ~= nil,
    true,
    printed
  )
  eq(passed, false, "the run fails")
end)

test("a binary that lacks a function of the runtime's kernel API fails at the start", function()
  local printed, passed = run_fixture({
    ["four.lua"] = FOUR,
    ["declarations.txt"] = "local record api\n   version_of_tomorrow: function(opts: {})\n   part_add: function()\nend\n",
  })
  eq(
    printed:find("the paw binary is older than the runtime: it has no paw.api.version_of_tomorrow.", 1, true) ~= nil,
    true,
    printed
  )
  eq(printed:find("a test that passes", 1, true), nil, "no test ran")
  eq(passed, false, "the run fails")
end)

-- Two parts: the harness of cargo nextest runs each one in a paw of its own.
local TWO_PARTS = {
  ["a.lua"] = 'local T = ...\nT.test("a test of part a", function() end)\n'
    .. 'T.test("a live test of part a", function() end, { live = "it needs the wall clock" })\n',
  ["b.lua"] = 'local T = ...\nT.test("a test of part b", function() end)\n',
}

test("PAW_TEST_PART runs the tests of one part, and names the live tests it leaves", function()
  local printed, passed = run_fixture(TWO_PARTS, { PAW_TEST_PART = "<dir>/a.lua" })
  eq(passed, true, printed)
  eq(printed:find("ok    a test of part a", 1, true) ~= nil, true, printed)
  eq(printed:find("part b", 1, true), nil, "the test of the other part: " .. printed)
  eq(printed:match("live tests: %d+"), "live tests: 1", "the live tests for the live pass")
end)

test("PAW_TEST_PART with several parts runs each of them in one paw, with the leak check of each", function()
  local files = {
    ["a.lua"] = TWO_PARTS["a.lua"],
    ["b.lua"] = TWO_PARTS["b.lua"],
    ["c.lua"] = 'local T = ...\nT.test("a test of part c", function() end)\n',
  }
  local printed, passed = run_fixture(files, { PAW_TEST_PART = "<dir>/a.lua <dir>/c.lua" })
  eq(passed, true, printed)
  for _, line in ipairs({ "ok    a test of part a", "ok    a test of part c" }) do
    eq(printed:find(line, 1, true) ~= nil, true, line .. " in: " .. printed)
  end
  local checked = {}
  for part in printed:gmatch("ok    [^\n]*/(%a)%.lua leaves no state behind") do
    checked[#checked + 1] = part
  end
  eq(checked, { "a", "c" }, "the parts that the leak check names")
  eq(printed:find("part b", 1, true), nil, "the test of the part that is not named: " .. printed)
end)

test("a test with a tier is skipped and counted by default, and runs when its tier is on", function()
  local files = {
    ["a.lua"] = 'local T = ...\nT.test("a default test", function() end)\n'
      .. 'T.test("a test of the window", function() end, { tier = "window" })\n'
      .. 'T.test("a test before a release", function() end, { tier = "release" })\n',
  }
  local printed, passed = run_fixture(files)
  eq(passed, true, printed)
  eq(printed:find("a test of the window", 1, true), nil, "the window test in the default run: " .. printed)
  for _, line in ipairs({
    "ok    a default test",
    "tier window: 1 tests skipped (tests/tools/suite.sh --tier window)",
    "tier release: 1 tests skipped (tests/tools/suite.sh --tier release)",
  }) do
    eq(printed:find(line, 1, true) ~= nil, true, line .. " in: " .. printed)
  end
  printed, passed = run_fixture(files, { PAW_TEST_TIERS = "window" })
  eq(passed, true, printed)
  eq(printed:find("ok    a test of the window", 1, true) ~= nil, true, "the window test with its tier on: " .. printed)
  eq(printed:find("a test before a release", 1, true), nil, "the release test with only the window tier: " .. printed)
  printed, passed = run_fixture(files, { PAW_TEST_TIERS = "all" })
  eq(printed:find("ok    a test before a release", 1, true) ~= nil, true, "the release test with all: " .. printed)
  printed, passed = run_fixture(files, { PAW_TEST_TIERS = "nightly" })
  eq(passed, false, "an unknown tier")
  eq(printed:find("PAW_TEST_TIERS names the tier nightly", 1, true) ~= nil, true, printed)
  printed, passed = run_fixture({ ["a.lua"] = 'local T = ...\nT.test("x", function() end, { tier = "gui" })\n' })
  eq(passed, false, "a test with an unknown tier")
  eq(printed:find('the test "x" has the tier gui', 1, true) ~= nil, true, printed)
end)

test("a part with no test file fails the run, and names the part", function()
  local printed, passed = run_fixture(TWO_PARTS, { PAW_TEST_PART = "<dir>/a.lua <dir>/c.lua" })
  eq(passed, false, "the run fails")
  eq(printed:find("c.lua, and no test file is in that part", 1, true) ~= nil, true, printed)
end)

test("each test gives its wall time in milliseconds", function()
  local printed = run_fixture(TWO_PARTS, { PAW_TEST_PART = "<dir>/b.lua" })
  eq(printed:match("ok    a test of part b %[%d+ ms%]\n") ~= nil, true, printed)
end)

test("the list gives each part that has a test of the words, and runs no test", function()
  local printed, passed = run_fixture(TWO_PARTS, { PAW_TEST_LIST = "1" }, "live test\nnothing")
  eq(passed, true, printed)
  local parts = {}
  for part in printed:gmatch("part\t[^\n]*/([^/\n]+)\n") do
    parts[#parts + 1] = part
  end
  eq(parts, { "a.lua" }, "the parts: " .. printed)
  eq(printed:find("ok    ", 1, true), nil, "no test ran")
end)

test("repeat stops at the first run that fails, and names it", function()
  local printed, passed = run_fixture({
    -- The count is global: each run loads the file again.
    ["second.lua"] = 'local T = ...\nT.test("a test that fails on its second run", function()\n'
      .. '  _G.runs = (_G.runs or 0) + 1\n  assert(_G.runs < 2, "the second run")\nend)\n',
  }, { PAW_TEST_REPEAT = "20" })
  eq(printed:find("repeat: run 2 of 20 failed", 1, true) ~= nil, true, printed)
  eq(passed, false, "the run fails")
end)

test("each run of repeat loads the test files again", function()
  local printed, passed = run_fixture({
    -- What the file keeps at its top, as a test file keeps the module of
    -- its extension, starts again with each run.
    ["fresh.lua"] = 'local T = ...\nlocal used = false\nT.test("a test that needs a fresh file", function()\n'
      .. '  assert(not used, "the file of an earlier run")\n  used = true\nend)\n',
  }, { PAW_TEST_REPEAT = "3" })
  eq(passed, true, printed)
end)

test("a shuffle prints its seed, and the same seed gives the same order", function()
  local names = {}
  for i = 1, 6 do
    names[i] = string.format('T.test("test %d", function() end)', i)
  end
  local files = {
    ["a.lua"] = "local T = ...\n" .. table.concat(names, "\n", 1, 3),
    ["b.lua"] = "local T = ...\n" .. table.concat(names, "\n", 4, 6),
  }
  local function order(printed)
    local out = {}
    for n in printed:gmatch("\nok    test (%d)") do
      out[#out + 1] = n
    end
    return table.concat(out, " ")
  end
  local first = run_fixture(files, { PAW_TEST_SHUFFLE = "7" })
  local again = run_fixture(files, { PAW_TEST_SHUFFLE = "7" })
  eq(first:match("shuffle seed %d+"), "shuffle seed 7", "the seed")
  eq(order(first), order(again), "the order of the same seed")
  eq(order(first) ~= "1 2 3 4 5 6", true, "the order is shuffled: " .. order(first))
end)

test(
  "the leak check names a key, a hook, a timer and a MIDI port that a test file leaves, and puts them back",
  function()
    local printed, passed = run_fixture({
      ["leak.lua"] = [[
local T = ...
T.test("a test that leaves state", function()
  paw.keymap.set("gZ", function() end, { desc = "zz leaked key" })
  paw.on("zz.leaked", function() end)
  paw.defer(function() end, 60000)
  paw.api.midi_test_ports({ "zz port" })
end)
]],
      ["next.lua"] = [[
local T = ...
T.test("the next file starts with the ports of the start", function()
  T.eq(#paw.api.midi_inputs(), 0, "the ports")
end)
]],
    })
    eq(passed, false, "the run fails")
    local changed = printed:match("leak%.lua leaves no state behind\n%s*changed: ([^\n]*)") or ""
    for _, kind in ipairs({ "keys", "hooks", "timers" }) do
      eq(changed:find(kind .. " ", 1, true) ~= nil, true, kind .. " in: " .. printed)
    end
    eq(
      changed:find('midi ports {} -> ports {zz port} (test "a test that leaves state")', 1, true) ~= nil,
      true,
      printed
    )
    eq(printed:find("ok    the next file starts with the ports of the start", 1, true) ~= nil, true, printed)
  end
)

test("a frame that a test draws at a size of its own is not a timer in the key of the next test", function()
  local printed, passed = run_fixture({
    ["size.lua"] = [[
local T = ...
local api = paw.api
local sizes = { "ui_snapshot", "ui_frame_snapshot", "ui_move_snapshot" }
for _, name in ipairs(sizes) do
  T.test("a frame of " .. name .. " at a small size", function()
    T.start({ parts = { { name = "a" } } })
    if name == "ui_move_snapshot" then api.ui_frame_snapshot(60, 20) end
    api[name](60, 20)
  end)
  T.test("a key after " .. name .. " runs no timer", function()
    T.start({ parts = { { name = "a" }, { name = "b" } } })
    T.eq(T.input("j").timer, 0, "timers in the turn of the key")
  end)
end
]],
  })
  eq(passed, true, "the run passes: " .. printed)
end)

test("an extension that a test loads, and its plugin folder, are not a leak", function()
  local printed, passed = run_fixture({
    ["zzext/manifest.lua"] = 'return { name = "zzext", version = "0.1.0", description = "a fixture", requires = { paw = "^1.0" } }\n',
    ["zzext/init.lua"] = "paw.plugins.add_dir(paw.ext.loaded.zzext.path)\n",
    ["loads.lua"] = [[
local T = ...
T.test("a test that loads an extension with a plugin folder", function()
  local source = debug.getinfo(1, "S").source:sub(2)
  paw.ext.load(source:match("^(.*)/[^/]*$") .. "/zzext")
  T.eq(paw.ext.loaded.zzext ~= nil, true, "the extension is loaded")
end)
]],
  })
  eq(passed, true, printed)
  eq(printed:find("leaves no state behind", 1, true) ~= nil, true, printed)
end)

-- The harness of nextest (tests/harness) gives each paw of a run its path.
local harness = os.getenv("PAW_TEST_HARNESS")

--- Run the harness binary with `args`, after the shell text `env`. Gives
--- what it printed (with its errors) and its exit code on the last line.
local function run_harness(env, args)
  local pipe = io.popen(env .. " '" .. harness .. "' " .. args .. ' 2>&1; echo "exit $?"')
  local printed = pipe:read("*a")
  pipe:close()
  return printed
end

test("the harness of the suite refuses to start inside a run of the suite", function()
  if not harness then return "the run did not start from the harness of nextest" end
  eq(
    run_harness("PAW_TEST_IN_SUITE=1", "--list"),
    "the Lua suite does not start inside a run of the Lua suite (PAW_TEST_IN_SUITE is set)\nexit 2\n",
    "what it printed"
  )
end)

test("the harness lists the parts of the runner", function()
  if not harness then return "the run did not start from the harness of nextest" end
  -- With no words, the list reads the folders and starts no paw.
  local function listed(groups)
    local printed =
      run_harness("env -u PAW_TEST_IN_SUITE -u PAW_TEST_WORDS PAW_TEST_GROUPS=" .. groups, "--list --format terse")
    local parts = {}
    for test in printed:gmatch("([^\n]+): test\n") do
      for part in test:gmatch("%S+") do
        parts[#parts + 1] = part
      end
    end
    return parts
  end
  eq(listed(0), T.parts(), "the parts of the harness and of tests/suite.lua")
  local in_groups, parts = listed(1), T.parts()
  table.sort(in_groups)
  table.sort(parts)
  eq(in_groups, parts, "each part once in the tests of a run in groups")
end)

test("run.sh and suite.sh refuse to start inside a paw of their own, and start no paw", function()
  -- The refusals come before env.sh: no paw starts, so the test makes no process.
  local flood_limit = '$(( $(ps -u "$(id -u)" -L --no-headers | wc -l) + 1000 ))'
  for _, row in ipairs({
    {
      "PAW_TEST_UNDER_RUN=1 tests/tools/run.sh --version",
      "run.sh: paw does not start inside a paw that run.sh started",
    },
    {
      "bash -c 'ulimit -u " .. flood_limit .. " && PAW_TEST_IN_SUITE=1 tests/tools/suite.sh only x'",
      "suite.sh: the suite does not start inside a run of the suite",
    },
  }) do
    local pipe = io.popen(row[1] .. [[ 2>&1; echo "exit $?"]])
    local printed = pipe:read("*a")
    pipe:close()
    eq(printed, row[2] .. "\nexit 2\n", row[1])
  end
end)

test("each run has the terminal, the language and the time zone of every machine, and no display", function()
  local want = {
    TERM = "xterm-256color",
    COLORTERM = "truecolor",
    LANG = "C.UTF-8",
    LC_ALL = "C.UTF-8",
    TZ = "UTC",
  }
  for name, value in pairs(want) do
    eq(os.getenv(name), value, name)
  end
  for _, name in ipairs({ "NO_COLOR", "DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY" }) do
    eq(os.getenv(name), nil, name)
  end
end)

test(
  "the tests on the clock of the tests have 30 s of processor time for each call of Lua, and a loop stops",
  function()
    if not T.manual then return "the live pass runs on the wall clock" end
    eq(paw.opt.lua_limit, 30000, "paw.opt.lua_limit")
    T.fresh()
    local kind = {
      serialize = function(data) return data end,
      deserialize = function(stored) return stored end,
      create = function() return { scenes = 1 } end,
      compile = function()
        return { sound = { kind = "midi", notes = { { start = 0, length = 1, pitch = 60 } } }, length = 1 }
      end,
    }
    paw.kinds.define("clip", "runaway", kind)
    T.after(function() paw.kinds.remove("clip", "runaway") end)
    local clip = paw.clip_kinds.add(paw.add_part({ name = "Loop" }), "runaway", {})
    kind.compile = function()
      while true do
      end
    end
    paw.kinds.define("clip", "runaway", kind)
    T.fails(function() clip:set_data({ scenes = 2 }) end, "ran for more than 0.05 s", "a compile that does not return")
  end
)
