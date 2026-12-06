-- The text lints of tools/lint.lua: each rule of tools/lint/ with small
-- inputs, through the runner. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local lint = dofile("tools/lint.lua")

local function tree(name, files)
  local root = T.scratch .. "/lint-" .. name
  os.execute("rm -rf '" .. root .. "'")
  for path, text in pairs(files) do
    os.execute("mkdir -p '" .. (root .. "/" .. path):match("^(.*)/[^/]*$") .. "'")
    T.write_file(root .. "/" .. path, text)
  end
  return root
end

local function problems(root, rule) return table.concat(lint.check(root, rule), "\n") end

test("lint: the tree of paw passes every rule, and each rule has a test here", function()
  local rules = lint.load()
  local results = lint.run(".", lint.tracked("."), rules)
  for _, result in ipairs(results) do
    eq(table.concat(result.problems, "\n"), "", "the problems of " .. result.rule.name)
  end
  eq(#rules, #lint.RULES, "the runner loads each rule")
end)

test("lint: a rule that is not named is not run, and an allow-list line with no reason fails", function()
  local root = tree("reason", {
    ["tools/lint/zoom-allowed.txt"] = "# a comment\nextensions/ext/lua/old.lua 1\n",
    ["extensions/ext/lua/old.lua"] = "local x = b * gui.zoom\n",
  })
  eq(problems(root, "write"), "", "another rule finds nothing")
  eq(
    problems(root, "zoom"),
    "tools/lint/zoom-allowed.txt:2: not `<key> <count> <reason>`: extensions/ext/lua/old.lua 1",
    "the line with no reason"
  )
end)

test("lint: a key twice in an allow-list fails", function()
  local root = tree("twice", {
    ["tools/lint/zoom-allowed.txt"] = "extensions/ext/lua/old.lua 1 pixels\nextensions/ext/lua/old.lua 2 more pixels\n",
    ["extensions/ext/lua/old.lua"] = "local x = b * gui.zoom\n",
  })
  eq(
    problems(root, "zoom"),
    "tools/lint/zoom-allowed.txt:2: `extensions/ext/lua/old.lua` is also on line 1",
    "the problem"
  )
end)

test("lint: the counts of a rule are lines of its allow-list", function()
  local root = tree("counts", {
    ["extensions/ext/lua/old.lua"] = "local x = b * gui.zoom\nlocal y = b / zoom\n",
  })
  local result = lint.run(root, lint.find_files(root), lint.load({ "zoom" }), "counts")[1]
  eq(result.problems, { "extensions/ext/lua/old.lua 2" }, "the counts")
end)

test("part: the word counts in any case and inside names, and its other senses do not", function()
  local root = tree("part", {
    ["docs/page.md"] = table.concat({
      "local t = paw.add_track() -- a Track",
      "let id: TrackId = TRACK_ID;",
      "#[track_caller] a pitch tracker, tracking, untracked, heaptrack, keytrack",
    }, "\n"),
    ["docs/old.md"] = "a track of a MIDI file\n",
    ["docs/data.xyz"] = "a track\n",
    ["runtime/lua/tl.lua"] = "a track\n",
    ["tools/lint/part-allowed.txt"] = "# a comment\ndocs/old.md 2 a track of a MIDI file\n",
  })
  eq(
    problems(root, "part"),
    table.concat({
      'docs/page.md:1: 4 uses of the word "track", 0 allowed. Call the container a part. If the word means a track'
        .. " of a MIDI file or of another program, give the file a line in tools/lint/part-allowed.txt with the reason",
      "tools/lint/part-allowed.txt:2: 1 now: make the line `docs/old.md 1 ...`",
    }, "\n"),
    "the problems"
  )
end)

test("zoom: a new use fails, and a smaller count asks for a smaller line", function()
  local root = tree("zoom", {
    ["tools/lint/zoom-allowed.txt"] = "# a comment\nextensions/ext/lua/old.lua 2 pixels\n",
    ["runtime/lua/paw/view.tl"] = "local x = (b - s) * paw.opt.zoom\n-- x / zoom\nlocal y = r * vzoom\nlocal b = x / (g.note_zoom)\n",
    ["extensions/ext/lua/old.lua"] = "local x = b * gui.zoom\n",
    ["extensions/ext/tests.lua"] = "local x = b * zoom\n",
    ["runtime/lua/paw/axis.tl"] = "local x = b * zoom\n",
  })
  eq(
    problems(root, "zoom"),
    table.concat({
      "runtime/lua/paw/view.tl:1: 2 uses of `* zoom` or `/ zoom`, 0 allowed. Put the beat on the time axis"
        .. " (paw.axis: x_of, beat_of, range, cells, beats) so that it takes the column that the ruler gives it",
      "tools/lint/zoom-allowed.txt:2: 1 now: make the line `extensions/ext/lua/old.lua 1 ...`",
    }, "\n"),
    "the problems"
  )
end)

test("zoom: a line of the allow-list for a file that is gone fails", function()
  local root = tree("zoom-gone", { ["tools/lint/zoom-allowed.txt"] = "extensions/ext/lua/gone.lua 1 pixels\n" })
  eq(
    problems(root, "zoom"),
    "tools/lint/zoom-allowed.txt:1: extensions/ext/lua/gone.lua is gone: remove the line",
    "the problems"
  )
end)

test("grid: each kind of grid arithmetic counts, outside the files that own the grid", function()
  local root = tree("grid", {
    ["tools/lint/grid-allowed.txt"] = "# a comment\nextensions/ext/lua/old.lua 2 its own grid\n",
    ["runtime/lua/paw/view.tl"] = table.concat({
      "local step = paw.opt.grid",
      "local b = util.round(beat, s.grid)",
      "local n = x / (note_grid) -- x / grid",
      "local y = options.opt.note_grid",
      "local z = x / paw.timegrid.step()",
    }, "\n"),
    ["extensions/ext/lua/old.lua"] = "local k = beat / grid\n",
    ["extensions/ext/tests.lua"] = "local k = beat / grid\n",
    ["runtime/lua/paw/timegrid.tl"] = "local k = beat / grid\n",
  })
  eq(
    problems(root, "grid"),
    table.concat({
      "runtime/lua/paw/view.tl:1: 4 uses of grid arithmetic (`opt.grid`, `opt.note_grid`, `util.round(.., grid)`,"
        .. " `/ grid`), 0 allowed. Ask the grid of time (paw.timegrid: window, next, prev, floor, nearest, steps,"
        .. " step) so that the move stops on the lines that the grid draws",
      "tools/lint/grid-allowed.txt:2: 1 now: make the line `extensions/ext/lua/old.lua 1 ...`",
    }, "\n"),
    "the problems"
  )
end)

test("write: io.open to write, os.rename and os.remove count, and reading does not", function()
  local root = tree("write", {
    ["tools/lint/write-allowed.txt"] = "# a comment\nextensions/ext/lua/cache.lua 2 the cache\n",
    ["runtime/lua/paw/save.tl"] = table.concat({
      'local f = io.open(path, "wb")',
      "os.rename(tmp, path)",
      "os.remove(path) -- os.remove(other)",
      'local g = io.open(path, "a")',
      'local r = io.open(path, "rb")',
      "local h = io.open(path)",
    }, "\n"),
    ["extensions/ext/lua/cache.lua"] = "os.remove(old)\n",
    ["extensions/ext/tests.lua"] = "os.remove(old)\n",
  })
  eq(
    problems(root, "write"),
    table.concat({
      'runtime/lua/paw/save.tl:1: 4 uses of a write of a file by Lua (`io.open(.., "w")`, `io.open(.., "a")`,'
        .. " `os.rename`, `os.remove`), 0 allowed. Write through the kernel (paw.util.write_file, paw.api.fs_create, fs_move,"
        .. " fs_copy, fs_trash, fs_remove, sound_write), which claims the path, or name a file that never reaches a"
        .. " project folder in tools/lint/write-allowed.txt with its reason",
      "tools/lint/write-allowed.txt:2: 1 now: make the line `extensions/ext/lua/cache.lua 1 ...`",
    }, "\n"),
    "the problems"
  )
end)

test("selection: the old names count, in code and tests, and comments and new names do not", function()
  local root = tree("selection", {
    ["runtime/lua/paw/old.tl"] = table.concat({
      "local r = paw.keymap.selection()",
      "local l = keymap().last_selection()",
      "keymap.with_selection(r, fn) -- keymap.visual",
      "local v = keymap.visual",
      "local s = paw.selection.extent()",
      "keymap.visual_start('v')",
    }, "\n"),
    ["tests/old.lua"] = "local x = paw.keymap.last_visual\n",
    ["tests/lint.lua"] = "local x = paw.keymap.last_visual\n",
  })
  local rule = lint.load({ "selection" })[1]
  eq(rule.uses(T.read_file(root .. "/runtime/lua/paw/old.tl")), { 1, 2, 3, 4 }, "the lines of the old names")
  local found = lint.check(root, "selection")
  eq(#found, 2, "one problem for each file, and none for the test of the rules")
  eq(found[1]:match("^[^:]+"), "runtime/lua/paw/old.tl", "the first file")
  eq(found[2]:match("^[^:]+"), "tests/old.lua", "the second file")
end)

test("privatepath: a use counts in code outside the piano roll, and not in a comment", function()
  local root = tree("privatepath", {
    ["runtime/lua/paw/status.tl"] = table.concat({
      'local roll = paw.ui.views:get("pianoroll")',
      "local type Roll = require('paw.views.pianoroll')",
      'local strip = require("paw.views.pianoroll_strip")',
      '-- paw.ui.views:get("pianoroll") in a comment',
    }, "\n"),
    ["runtime/lua/paw/views/pianoroll.tl"] = 'local roll = paw.ui.views:get("pianoroll")\n',
    ["runtime/lua/paw/roll_keys.tl"] = 'local roll = paw.ui.views:get("pianoroll")\n',
  })
  eq(
    problems(root, "privatepath"),
    "runtime/lua/paw/status.tl:1: 2 uses of the piano roll's own view or module, 0 allowed. Reach the note editor"
      .. " through paw.editor (current, focused, view, open, layer). If the code is a feature of the piano roll alone,"
      .. " give the file a line in tools/lint/privatepath-allowed.txt with the reason",
    "the problems"
  )
end)

test("chaindeps: a chain crate that names a paw crate in any form of dependency fails", function()
  local root = tree("chaindeps", {
    ["crates/chain-x/Cargo.toml"] = table.concat({
      "[package]",
      'name = "chain-x"',
      'description = "a crate that paw uses"',
      "[dependencies]",
      'serde = { version = "1" } # not paw-core',
      "paw-core.workspace = true",
      'core = { package = "paw-core", path = "../paw-core" }',
      "[dev-dependencies.paw-engine]",
      "[target.'cfg(unix)'.build-dependencies]",
      'helper = { path = "../paw-y" }',
    }, "\n"),
    ["crates/paw-y/Cargo.toml"] = '[dependencies]\nchain-x = { path = "../chain-x" }\n',
  })
  local lines = {}
  for _, problem in ipairs(lint.check(root, "chaindeps")) do
    lines[#lines + 1] = problem:match("^([^ ]+)") .. " " .. problem:match("`([^`]+)`")
  end
  eq(lines, {
    "crates/chain-x/Cargo.toml:6: paw-core",
    "crates/chain-x/Cargo.toml:7: core",
    "crates/chain-x/Cargo.toml:8: paw-engine",
    "crates/chain-x/Cargo.toml:10: helper",
  }, "the problems, and none for a paw crate that uses a chain crate")
  local result = lint.run(root, lint.find_files(root), lint.load({ "chaindeps" }))[1]
  eq(result.extra, 1, "the number of chain crates that it read")
  local empty = tree("chaindeps-none", { ["crates/paw-y/Cargo.toml"] = "[dependencies]\n" })
  eq(
    problems(empty, "chaindeps"),
    "no crate crates/chain-*: run it at the top of the tree",
    "a tree with no chain crate"
  )
end)

test("limitwrap: a wrapper of a paw.api function in limit.tl fails, and a call or a comment does not", function()
  local root = tree("limitwrap", {
    ["runtime/lua/paw/limit.tl"] = table.concat({
      'local api = require("paw.api")',
      "api.render = function() end -- api.wait = x",
      "local kernel = api as {string:Fn}",
      'api["measure"] = wrap(api.measure)',
      "local x = M.unhurried(api.wait, 5)",
      "if api.limit_deadline() == deadline then api.limit_watch(nil) end",
    }, "\n"),
    ["runtime/lua/paw/other.tl"] = "api.render = wrap(api.render)\n",
  })
  local lines = {}
  for _, problem in ipairs(lint.check(root, "limitwrap")) do
    lines[#lines + 1] = problem:match("^([^ ]+)")
  end
  eq(lines, {
    "runtime/lua/paw/limit.tl:2:",
    "runtime/lua/paw/limit.tl:3:",
    "runtime/lua/paw/limit.tl:4:",
    "runtime/lua/paw/limit.tl:5:",
  }, "each wrapper in limit.tl, and nothing in another file")
  eq(
    problems(tree("limitwrap-none", {}), "limitwrap"),
    "no runtime/lua/paw/limit.tl: run it at the top of the tree",
    "a tree with no limit.tl"
  )
end)

test("testlint: a new api.sleep in a test file fails, and a smaller count asks for a smaller line", function()
  local sleep, wait = "api." .. "sleep(", "paw." .. "wait("
  local root = tree("testlint", {
    ["tools/lint/testlint-allowed.txt"] = "# a comment\ntests/old.lua#" .. wait .. " 2 a live test\n",
    ["tests/old.lua"] = wait .. "5)\n-- " .. wait .. "5) in a comment\n",
    ["tests/new.lua"] = "local api = paw.api\n" .. sleep .. "10)\n",
  })
  eq(
    problems(root, "testlint"),
    table.concat({
      "tests/new.lua: 1 of `"
        .. sleep
        .. "`, 0 allowed. A test does not sleep, read the clock or check a speed:"
        .. " wait for a state, or measure in bench/ (docs/how-to/run-the-tests.md)",
      "tests/old.lua: 1 of `"
        .. wait
        .. "` now: make the line `tests/old.lua#"
        .. wait
        .. " 1` in tools/lint/testlint-allowed.txt",
    }, "\n"),
    "the problems"
  )
end)

test("testlint: a test that holds old tests in do blocks or between restores of the options fails", function()
  local message = "a test holds several old tests in sequence; delete each body whose rule is guarded elsewhere,"
    .. " make it a table row, or keep it as its own test"
  local root = tree("testlint-bundle", {
    ["tools/lint/testlint-allowed.txt"] = "",
    ["tests/blocks.lua"] = "local T = ...\nT.test('three', function()\n  do a() end\n  do b() end\n  do c() end\nend)\n"
      .. "T.test('loops', function()\n  for i = 1, 2 do a() end\n  while b() do end\n  do c() end\n  do d() end\nend)\n"
      .. "T.test('by name', body)\nlocal function helper()\n  do a() end\n  do b() end\n  do c() end\nend\n",
    ["tests/restore.lua"] = "local T = ...\nT.test('two', function()\n  a()\n  paw.option.restore(start)\n  b()\nend)\n",
  })
  eq(
    problems(root, "testlint"),
    table.concat({
      "tests/blocks.lua: 1 of `do blocks in a test`, 0 allowed: " .. message,
      "tests/restore.lua: 1 of `option.restore in a test`, 0 allowed: " .. message,
    }, "\n"),
    "the problems"
  )
end)

test(
  "testlint: a test that reads the home folder or the user name fails, and the allow-list cannot let it pass",
  function()
    local home, user, var = "os.getenv(" .. '"HOME")', "os.getenv(" .. '"USER")', "var_os(" .. '"HOME")'
    local root = tree("testlint-machine", {
      ["tools/lint/testlint-allowed.txt"] = "tests/a.lua#" .. user .. " 1 a reason\n",
      ["tests/a.lua"] = "local h = " .. home .. "\nlocal p = '/" .. "home/me/x.wav'\n",
      ["crates/x/tests/b.rs"] = "let h = std::env::" .. var .. ";\n",
    })
    local why = ". A test reads nothing of the machine: take a folder from T.scratch or T.home(),"
      .. " or seal the command (the skills lua-testing and rust-testing, part Self-contained)"
    eq(
      problems(root, "testlint"),
      table.concat({
        "crates/x/tests/b.rs: 1 of `var(" .. '"HOME")`' .. why,
        "tests/a.lua: 1 of `/" .. "home/`" .. why,
        "tests/a.lua: 1 of `" .. home .. "`" .. why,
        "tests/a.lua: `" .. user .. "` reads the machine and has no place in tools/lint/testlint-allowed.txt",
      }, "\n"),
      "the problems"
    )
  end
)

test("testlint: a Rust test module in a file of its own counts as a whole file of tests", function()
  local sleep = "thread::" .. "sleep("
  local root = tree("testlint-module", {
    ["tools/lint/testlint-allowed.txt"] = "",
    ["crates/x/src/song/tests.rs"] = "use super::*;\n\nfn wait() {\n    std::" .. sleep .. "d);\n}\n",
    ["crates/x/src/song/other.rs"] = "fn wait() {\n    std::" .. sleep .. "d);\n}\n",
  })
  eq(
    problems(root, "testlint"),
    "crates/x/src/song/tests.rs: 1 of `thread::sleep`, 0 allowed. A test does not sleep, read the clock or check a speed:"
      .. " wait for a state, or measure in bench/ (docs/how-to/run-the-tests.md)",
    "the problems"
  )
end)

test(
  "testlint: the wall clock in a product file outside the list fails, and so does the schedule clock in a budget reader",
  function()
    local now, real = "api." .. "now()", "api." .. "real_ms()"
    local root = tree("testlint-clocks", {
      ["tools/lint/testlint-allowed.txt"] = "",
      ["runtime/lua/paw/mouse.tl"] = "local t = " .. real .. "\nlocal u = " .. now .. "\n",
      ["runtime/lua/paw/limit.tl"] = "local d = " .. now .. " + 5\nlocal e = " .. real .. "\n",
      ["runtime/lua/paw/help.tl"] = "local d = " .. now .. "\nlocal e = " .. real .. "\n",
    })
    eq(
      problems(root, "testlint"),
      table.concat({
        "runtime/lua/paw/limit.tl: 1 of `"
          .. now
          .. "` in a budget reader. A budget of work reads `"
          .. real
          .. "`:"
          .. " the schedule clock does not move in a test",
        "runtime/lua/paw/mouse.tl: 1 of `"
          .. real
          .. "`, the wall clock. A delay or a throttle reads `"
          .. now
          .. "`;"
          .. " a budget of work goes in the list `real_time` of tools/lint/testlint.lua",
      }, "\n"),
      "the problems"
    )
  end
)

test("testlint: a quarantined Rust test and its line in the quarantine list go together", function()
  local ignore = '#[ignore = "quarantine: the fix of the race"]'
  local root = tree("testlint-quarantine", {
    ["tools/lint/testlint-allowed.txt"] = "",
    ["crates/paw-core/tests/it.rs"] = "#[test]\n"
      .. ignore
      .. "\nfn a_listed_test() {}\n\n#[test]\n"
      .. ignore
      .. "\nfn a_test_with_no_line() {}\n",
    ["tests/quarantine.txt"] = "# a comment\na Lua test\tthe fix\npaw-core::it a_listed_test\tthe fix of the race\n"
      .. "paw-core::it model::a_test_with_no_ignore\tthe fix\n",
  })
  eq(
    problems(root, "testlint"),
    table.concat({
      "crates/paw-core/tests/it.rs: the quarantined test a_test_with_no_line has no line in tests/quarantine.txt"
        .. " (its binary id and name, a tab, the fix)",
      "tests/quarantine.txt: the Rust test model::a_test_with_no_ignore has no "
        .. '#[ignore = "quarantine: <the fix>"]: give it one, or remove its line',
    }, "\n"),
    "the problems"
  )
end)

test("layers: a new upward reference fails, and a smaller count asks for a smaller line", function()
  local root = tree("layers", {
    ["tools/lint/layers.txt"] = "[low]\npaw.low\npaw.old\n[high]\npaw.high\n",
    ["tools/lint/layers-allowed.txt"] = "# a comment\npaw.old>paw.high 2 a reason\n",
    ["runtime/lua/paw/high.tl"] = "local M = {}\nreturn M\n",
    ["runtime/lua/paw/low.tl"] = 'local type H = require("paw.high")\npaw.high.open()\n-- paw.high.close()\n'
      .. 'local s = "paw.high.draw"\npaw.high.open((paw.high as H).mode)\n',
    ["runtime/lua/paw/old.lua"] = 'local high = require("paw.high")\n',
    ["runtime/lua/paw/new.lua"] = "return {}\n",
  })
  eq(
    problems(root, "layers"),
    table.concat({
      "runtime/lua/paw/low.tl:1: paw.low (layer low, tools/lint/layers.txt:2) reads 2 names of paw.high"
        .. " (layer high, tools/lint/layers.txt:5), 0 allowed: paw.high.mode, paw.high.open."
        .. " Give paw.low what it needs through an event or a callback."
        .. " If paw.low belongs higher, move tools/lint/layers.txt:2."
        .. " If the names moved here from another module, move their count to the line"
        .. " `paw.low>paw.high 2 ...` of tools/lint/layers-allowed.txt",
      "runtime/lua/paw/new.lua: paw.new has no layer: add the line `paw.new` under the right `[layer]`"
        .. " of tools/lint/layers.txt",
      "tools/lint/layers-allowed.txt:2: 1 now: make the line `paw.old>paw.high 1 ...`",
    }, "\n"),
    "the problems"
  )
  local result = lint.run(root, lint.find_files(root), lint.load({ "layers" }), "graph")[1]
  eq(
    result.problems,
    "paw.low paw.high 2 paw=3,type=1 low high up runtime/lua/paw/low.tl:1\n"
      .. "paw.old paw.high 1 require=1 low high up runtime/lua/paw/old.lua:1\n",
    "the graph for other tools: one edge on each line"
  )
end)
