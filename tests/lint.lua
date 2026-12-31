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

test("lint: the runner loads each rule of its list", function() eq(#lint.load(), #lint.RULES, "the rules loaded") end)

test("lint: the counts of a rule are lines of its allow-list", function()
  local root = tree("counts", {
    ["extensions/ext/lua/old.lua"] = "local x = b * gui.zoom\nlocal y = b / zoom\n",
  })
  local result = lint.run(root, lint.find_files(root), lint.load({ "zoom" }), "counts")[1]
  eq(result.problems, { "extensions/ext/lua/old.lua 2" }, "the counts")
end)

--- The rules on small trees: what the case shows, the rule, the name of
--- the tree, its files, and the problems that the rule finds.
local sleep, wait = "api." .. "sleep(", "paw." .. "wait("
local thread_sleep = "thread::" .. "sleep("
local now, real = "api." .. "now()", "api." .. "real_ms()"
local ignore = '#[ignore = "quarantine: the fix of the race"]'
local home, user, var = "os.getenv(" .. '"HOME")', "os.getenv(" .. '"USER")', "var_os(" .. '"HOME")'
local machine = ". A test reads nothing of the machine: take a folder from T.scratch or T.home(),"
  .. " or seal the command (the skills lua-testing and rust-testing, part Self-contained)"
local LAYERS_TREE = {
  ["tools/lint/layers.txt"] = "[low]\npaw.low\npaw.old\n[high]\npaw.high\n",
  ["tools/lint/layers-allowed.txt"] = "# a comment\npaw.old>paw.high 2 a reason\n",
  ["runtime/lua/paw/high.tl"] = "local M = {}\nreturn M\n",
  ["runtime/lua/paw/low.tl"] = 'local type H = require("paw.high")\npaw.high.open()\n-- paw.high.close()\n'
    .. 'local s = "paw.high.draw"\npaw.high.open((paw.high as H).mode)\n',
  ["runtime/lua/paw/old.lua"] = 'local high = require("paw.high")\n',
  ["runtime/lua/paw/new.lua"] = "return {}\n",
}
local REASON_TREE = {
  ["tools/lint/zoom-allowed.txt"] = "# a comment\nextensions/ext/lua/old.lua 1\n",
  ["extensions/ext/lua/old.lua"] = "local x = b * gui.zoom\n",
}
local BUNDLE = "a test holds several old tests in sequence; delete each body whose rule is guarded elsewhere,"
  .. " make it a table row, or keep it as its own test"
local RULE_CASES = {
  {
    "listkeys: a hint or a page that names a list key on `)` fails; a call, a pattern and `()` do not",
    "listkeys",
    "listkeys",
    {
      ["extensions/ext/lua/view.lua"] = 'local a = f(g("x")) .. s:match("(%a)")\nlocal hint = { ")c", "change" }\n',
      ["extensions/ext/README.md"] = "See (a page). `]c` `[c` go to the next change, and `()` is a head.\n`(c` goes back.\n",
    },
    "extensions/ext/README.md:2: 1 use of a key of a list that starts with `(` or `)`, 0 allowed."
      .. " Write the key of a list as `]x` `[x`, as in Vim\n"
      .. "extensions/ext/lua/view.lua:2: 1 use of a key of a list that starts with `(` or `)`, 0 allowed."
      .. " Write the key of a list as `]x` `[x`, as in Vim",
  },
  {
    "notetime: a new command that changes notes fails until its author says what it tells their written time",
    "notetime",
    "notetime",
    {
      ["tools/lint/notetime-allowed.txt"] = "runtime/lua/paw/a.tl 1 a new note\n",
      ["runtime/lua/paw/a.tl"] = "clip:set_note(1, change)\napi.clip_set_notes(id, notes)\n-- clip:set_note(1)\n",
    },
    "runtime/lua/paw/a.tl:1: 2 uses of calls that change notes, 1 allowed. Where a call changes a start or a length,"
      .. " first `paw.written.settle(clip)`, then give the note the `meta` of `paw.written` (plays, goes, ends, put,"
      .. " played, moved). Then count the call in the allow-list, with what it tells",
  },
  {
    "signs: a file that names a row of the table of signs fails; a short name, a kind of mark and a comment do not",
    "signs",
    "signs",
    {
      ["tools/lint/signs-allowed.txt"] = "extensions/notation/lua/notation/score.lua 1 a setting\n",
      ["extensions/notation/lua/notation/signs.tl"] = 'signs.rows({ { name = "tenuto" }, { name = "slur" } })\n'
        .. 'dynamic("sfz", "a sudden accent")\ndynamic("mp", "soft")\n',
      ["extensions/notation/lua/notation/cells.lua"] = 'local a = kind == "slur" or value == "mp"\n'
        .. 'if ev.art.tenuto then a = b end -- "tenuto"\n',
      ["extensions/notation/lua/notation/keys.lua"] = 'nmap("gz", put("sfz"))\n',
      ["extensions/notation/lua/notation/score.lua"] = 'local SETTINGS = { "tenuto" }\n',
      ["extensions/other/lua/a.lua"] = 'local x = "tenuto"\n',
    },
    "extensions/notation/lua/notation/cells.lua:2: names the sign `tenuto`. Put what differs in a field of its row in"
      .. " extensions/notation/lua/notation/signs.tl\n"
      .. "extensions/notation/lua/notation/keys.lua:1: names the sign `sfz`. Put what differs in a field of its row in"
      .. " extensions/notation/lua/notation/signs.tl",
  },
  { "a rule that is not named is not run", "write", "reason", REASON_TREE, "" },
  {
    "an allow-list line with no reason fails",
    "zoom",
    "reason",
    REASON_TREE,
    "tools/lint/zoom-allowed.txt:2: not `<key> <count> <reason>`: extensions/ext/lua/old.lua 1",
  },
  {
    "a key twice in an allow-list fails",
    "zoom",
    "twice",
    {
      ["tools/lint/zoom-allowed.txt"] = "extensions/ext/lua/old.lua 1 pixels\nextensions/ext/lua/old.lua 2 more pixels\n",
      ["extensions/ext/lua/old.lua"] = "local x = b * gui.zoom\n",
    },
    "tools/lint/zoom-allowed.txt:2: `extensions/ext/lua/old.lua` is also on line 1",
  },
  {
    "testlint: a test that reads the home folder or the user name fails, and the allow-list cannot let it pass",
    "testlint",
    "testlint-machine",
    {
      ["tools/lint/testlint-allowed.txt"] = "tests/a.lua#" .. user .. " 1 a reason\n",
      ["tests/a.lua"] = "local h = " .. home .. "\nlocal p = '/" .. "home/me/x.wav'\n",
      ["crates/x/tests/b.rs"] = "let h = std::env::" .. var .. ";\n",
    },
    table.concat({
      "crates/x/tests/b.rs: 1 of `var(" .. '"HOME")`' .. machine,
      "tests/a.lua: 1 of `/" .. "home/`" .. machine,
      "tests/a.lua: 1 of `" .. home .. "`" .. machine,
      "tests/a.lua: `" .. user .. "` reads the machine and has no place in tools/lint/testlint-allowed.txt",
    }, "\n"),
  },
  {
    "layers: a new upward reference fails, and a smaller count asks for a smaller line",
    "layers",
    "layers",
    LAYERS_TREE,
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
  },
  {
    "layers: a name that the start-up list puts in paw, or that a step of it copies, reads the module of the entry",
    "layers",
    "layers-startup",
    {
      ["tools/lint/layers.txt"] = "[low]\npaw.low\n[high]\npaw.high\n[boot]\npaw\n",
      ["tools/lint/layers-allowed.txt"] = "",
      ["runtime/lua/paw/high.tl"] = "local M = {}\nreturn M\n",
      ["runtime/lua/paw/low.tl"] = "paw.shown.open()\npaw.copied.go()\n",
      ["runtime/lua/paw/init.tl"] = 'local STARTUP = { { "paw.high", as = "shown" } }\n'
        .. 'local COPY = { name = "copy", call = function() paw.copied = paw.high end }\n',
    },
    "runtime/lua/paw/low.tl:1: paw.low (layer low, tools/lint/layers.txt:2) reads 2 names of paw.high"
      .. " (layer high, tools/lint/layers.txt:4), 0 allowed: paw.copied.go, paw.shown.open."
      .. " Give paw.low what it needs through an event or a callback."
      .. " If paw.low belongs higher, move tools/lint/layers.txt:2."
      .. " If the names moved here from another module, move their count to the line"
      .. " `paw.low>paw.high 2 ...` of tools/lint/layers-allowed.txt",
  },
  {
    "part: the word counts in any case and inside names, and its other senses do not",
    "part",
    "part",
    {
      ["docs/page.md"] = table.concat({
        "local t = paw.add_track() -- a Track",
        "let id: TrackId = TRACK_ID;",
        "#[track_caller] a pitch tracker, tracking, untracked, heaptrack, keytrack",
      }, "\n"),
      ["docs/old.md"] = "a track of a MIDI file\n",
      ["docs/data.xyz"] = "a track\n",
      ["runtime/lua/tl.lua"] = "a track\n",
      ["tools/lint/part-allowed.txt"] = "# a comment\ndocs/old.md 2 a track of a MIDI file\n",
    },
    table.concat({
      'docs/page.md:1: 4 uses of the word "track", 0 allowed. Call the container a part. If the word means a track'
        .. " of a MIDI file or of another program, give the file a line in tools/lint/part-allowed.txt with the reason",
      "tools/lint/part-allowed.txt:2: 1 now: make the line `docs/old.md 1 ...`",
    }, "\n"),
  },
  {
    "zoom: a new use fails, and a smaller count asks for a smaller line",
    "zoom",
    "zoom",
    {
      ["tools/lint/zoom-allowed.txt"] = "# a comment\nextensions/ext/lua/old.lua 2 pixels\n",
      ["runtime/lua/paw/view.tl"] = "local x = (b - s) * paw.opt.zoom\n-- x / zoom\nlocal y = r * vzoom\nlocal b = x / (g.note_zoom)\n",
      ["extensions/ext/lua/old.lua"] = "local x = b * gui.zoom\n",
      ["extensions/ext/tests.lua"] = "local x = b * zoom\n",
      ["runtime/lua/paw/axis.tl"] = "local x = b * zoom\n",
    },
    table.concat({
      "runtime/lua/paw/view.tl:1: 2 uses of `* zoom` or `/ zoom`, 0 allowed. Put the beat on the time axis"
        .. " (paw.axis: x_of, beat_of, range, cells, beats) so that it takes the column that the ruler gives it",
      "tools/lint/zoom-allowed.txt:2: 1 now: make the line `extensions/ext/lua/old.lua 1 ...`",
    }, "\n"),
  },
  {
    "zoom: a line of the allow-list for a file that is gone fails",
    "zoom",
    "zoom-gone",
    { ["tools/lint/zoom-allowed.txt"] = "extensions/ext/lua/gone.lua 1 pixels\n" },
    "tools/lint/zoom-allowed.txt:1: extensions/ext/lua/gone.lua is gone: remove the line",
  },
  {
    "grid: each kind of grid arithmetic counts, outside the files that own the grid",
    "grid",
    "grid",
    {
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
    },
    table.concat({
      "runtime/lua/paw/view.tl:1: 4 uses of grid arithmetic (`opt.grid`, `opt.note_grid`, `util.round(.., grid)`,"
        .. " `/ grid`), 0 allowed. Ask the grid of time (paw.timegrid: window, next, prev, floor, nearest, steps,"
        .. " step) so that the move stops on the lines that the grid draws",
      "tools/lint/grid-allowed.txt:2: 1 now: make the line `extensions/ext/lua/old.lua 1 ...`",
    }, "\n"),
  },
  {
    "write: io.open to write, os.rename and os.remove count, and reading does not",
    "write",
    "write",
    {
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
    },
    table.concat({
      'runtime/lua/paw/save.tl:1: 4 uses of a write of a file by Lua (`io.open(.., "w")`, `io.open(.., "a")`,'
        .. " `os.rename`, `os.remove`), 0 allowed. Write through the kernel (paw.util.write_file, paw.api.fs_create, fs_move,"
        .. " fs_copy, fs_trash, fs_remove, sound_write), which claims the path, or name a file that never reaches a"
        .. " project folder in tools/lint/write-allowed.txt with its reason",
      "tools/lint/write-allowed.txt:2: 1 now: make the line `extensions/ext/lua/cache.lua 1 ...`",
    }, "\n"),
  },
  {
    "privatepath: a use counts in code outside the piano roll, and not in a comment",
    "privatepath",
    "privatepath",
    {
      ["runtime/lua/paw/status.tl"] = table.concat({
        'local roll = paw.ui.views:get("pianoroll")',
        "local type Roll = require('paw.views.pianoroll')",
        'local strip = require("paw.views.pianoroll_strip")',
        '-- paw.ui.views:get("pianoroll") in a comment',
      }, "\n"),
      ["runtime/lua/paw/views/pianoroll.tl"] = 'local roll = paw.ui.views:get("pianoroll")\n',
      ["runtime/lua/paw/roll_keys.tl"] = 'local roll = paw.ui.views:get("pianoroll")\n',
    },
    "runtime/lua/paw/status.tl:1: 2 uses of the piano roll's own view or module, 0 allowed. Reach the note editor"
      .. " through paw.editor (current, focused, view, open, layer). If the code is a feature of the piano roll alone,"
      .. " give the file a line in tools/lint/privatepath-allowed.txt with the reason",
  },
  {
    "xdg: a read of an XDG variable counts in runtime and extension code, and not in a comment or a test",
    "xdg",
    "xdg",
    {
      ["runtime/lua/paw/cache.tl"] = table.concat({
        'local home = os.getenv("XDG_CACHE_HOME")',
        "local data = os.getenv('XDG_DATA_HOME') or os.getenv(\"HOME\")",
        '-- os.getenv("XDG_STATE_HOME") in a comment',
      }, "\n"),
      ["extensions/ext/tests.lua"] = 'local home = os.getenv("XDG_CACHE_HOME")\n',
    },
    'runtime/lua/paw/cache.tl:1: 2 uses of a read of an XDG variable (`os.getenv("XDG_...")`), 0 allowed.'
      .. " Read the folders of paw from paw.api.env() (data_dir, state_dir, cache_dir). If the variable is not a"
      .. " folder of paw, give the file a line in tools/lint/xdg-allowed.txt with the reason",
  },
  {
    "internal: an extension that requires or reads a module with the tag @internal fails; its tests and comments do not",
    "internal",
    "internal",
    {
      ["runtime/lua/paw/inner.tl"] = "-- The kernel's own.\n-- @internal\nreturn {}\n",
      ["runtime/lua/paw/open.tl"] = "-- A public module.\nreturn {}\n",
      ["extensions/ext/lua/ext/init.lua"] = 'local a = require("paw.open")\nlocal b = paw.inner.x -- paw.inner\n',
      ["extensions/ext/tests.lua"] = 'local b = require("paw.inner")\n',
    },
    "extensions/ext/lua/ext/init.lua:2: the extension uses the internal module paw.inner: use its public form",
  },
  {
    "testhelpers: a helper written the same way in two test files fails, also with other numbers;"
      .. " a fixture of one file and a call of a helper of T with a file's values do not",
    "testhelpers",
    "testhelpers",
    {
      ["tests/a.lua"] = "local T = ...\nlocal function shot(w)\n  return api.ui_snapshot(w or 100, 30)\nend\n"
        .. "local function song() return T.start({ engine = true }) end\n"
        .. "local function start() return T.start({ tempo = 90 }) end\n",
      ["tests/b.lua"] = "local T = ...\nlocal function shot(w)\n  return api.ui_snapshot(w or 120, 40) -- a size\nend\n"
        .. "local function song() return T.start({ tempo = 120 }) end\n"
        .. "local function start() return T.start({ tempo = 120 }) end\n",
      ["extensions/ext/tests_x.lua"] = "local function shot(w) return w end\n",
      ["tests/suite.lua"] = "local function shot(w)\n  return api.ui_snapshot(w or 100, 30)\nend\n",
    },
    "tests/a.lua:2, tests/b.lua:2: the helper `shot` is written the same way in 2 test files: give it one home in"
      .. " tests/tools/helpers.lua and call it as a field of T",
  },
  {
    "testlint: a new api.sleep in a test file fails, and a smaller count asks for a smaller line",
    "testlint",
    "testlint",
    {
      ["tools/lint/testlint-allowed.txt"] = "# a comment\ntests/old.lua#" .. wait .. " 2 a live test\n",
      ["tests/old.lua"] = wait .. "5)\n-- " .. wait .. "5) in a comment\n",
      ["tests/new.lua"] = "local api = paw.api\n" .. sleep .. "10)\n",
    },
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
  },
  {
    "testlint: a Rust test module in a file of its own counts as a whole file of tests",
    "testlint",
    "testlint-module",
    {
      ["tools/lint/testlint-allowed.txt"] = "",
      ["crates/x/src/song/tests.rs"] = "use super::*;\n\nfn wait() {\n    std::" .. thread_sleep .. "d);\n}\n",
      ["crates/x/src/song/other.rs"] = "fn wait() {\n    std::" .. thread_sleep .. "d);\n}\n",
    },
    "crates/x/src/song/tests.rs: 1 of `thread::sleep`, 0 allowed. A test does not sleep, read the clock or check a speed:"
      .. " wait for a state, or measure in bench/ (docs/how-to/run-the-tests.md)",
  },
  {
    "testlint: the wall clock in a product file outside the list fails, and so does the schedule clock in a budget reader",
    "testlint",
    "testlint-clocks",
    {
      ["tools/lint/testlint-allowed.txt"] = "",
      ["runtime/lua/paw/mouse.tl"] = "local t = " .. real .. "\nlocal u = " .. now .. "\n",
      ["runtime/lua/paw/limit.tl"] = "local d = " .. now .. " + 5\nlocal e = " .. real .. "\n",
      ["runtime/lua/paw/help.tl"] = "local d = " .. now .. "\nlocal e = " .. real .. "\n",
    },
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
  },
  {
    "testlint: a quarantined Rust test and its line in the quarantine list go together",
    "testlint",
    "testlint-quarantine",
    {
      ["tools/lint/testlint-allowed.txt"] = "",
      ["crates/paw-core/tests/it.rs"] = "#[test]\n"
        .. ignore
        .. "\nfn a_listed_test() {}\n\n#[test]\n"
        .. ignore
        .. "\nfn a_test_with_no_line() {}\n",
      ["tests/quarantine.txt"] = "# a comment\na Lua test\tthe fix\npaw-core::it a_listed_test\tthe fix of the race\n"
        .. "paw-core::it model::a_test_with_no_ignore\tthe fix\n",
    },
    table.concat({
      "crates/paw-core/tests/it.rs: the quarantined test a_test_with_no_line has no line in tests/quarantine.txt"
        .. " (its binary id and name, a tab, the fix)",
      "tests/quarantine.txt: the Rust test model::a_test_with_no_ignore has no "
        .. '#[ignore = "quarantine: <the fix>"]: give it one, or remove its line',
    }, "\n"),
  },
  {
    "testlint: a test that holds old tests in do blocks or between restores of the options fails",
    "testlint",
    "testlint-bundle",
    {
      ["tools/lint/testlint-allowed.txt"] = "",
      ["tests/blocks.lua"] = "local T = ...\nT.test('three', function()\n  do a() end\n  do b() end\n  do c() end\nend)\n"
        .. "T.test('loops', function()\n  for i = 1, 2 do a() end\n  while b() do end\n  do c() end\n  do d() end\nend)\n"
        .. "T.test('by name', body)\nlocal function helper()\n  do a() end\n  do b() end\n  do c() end\nend\n",
      ["tests/restore.lua"] = "local T = ...\nT.test('two', function()\n  a()\n  paw.option.restore(start)\n  b()\nend)\n",
    },
    table.concat({
      "tests/blocks.lua: 1 of `do blocks in a test`, 0 allowed: " .. BUNDLE,
      "tests/restore.lua: 1 of `option.restore in a test`, 0 allowed: " .. BUNDLE,
    }, "\n"),
  },
}

test("each rule of the lint finds its problems in a small tree, and only those", function()
  for _, case in ipairs(RULE_CASES) do
    local what, rule, name, files, want = case[1], case[2], case[3], case[4], case[5]
    eq(problems(tree(name, files), rule), want, what)
  end
end)

test("layers: the graph for other tools has one edge on each line", function()
  local root = tree("layers-graph", LAYERS_TREE)
  local result = lint.run(root, lint.find_files(root), lint.load({ "layers" }), "graph")[1]
  eq(
    result.problems,
    "paw.low paw.high 2 paw=3,type=1 low high up runtime/lua/paw/low.tl:1\n"
      .. "paw.old paw.high 1 require=1 low high up runtime/lua/paw/old.lua:1\n",
    "one edge on each line"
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
