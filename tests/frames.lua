-- Frames: when the screen is drawn while the song plays, and how much of
-- it (paw/ui.tl). Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local function binary() return assert(os.getenv("PAW_TEST_BIN"), "tests/tools/env.sh sets PAW_TEST_BIN") .. "/paw" end

test("frames: paw.opt.fps set in init.lua is the ceiling of the frame rate", function()
  local dir = T.scratch .. "/fps-config"
  os.execute("mkdir -p '" .. dir .. "/state'")
  T.write_file(dir .. "/init.lua", "paw.opt.fps = 12\n")
  T.write_file(dir .. "/show.lua", "print('FRAME_MS ' .. paw.ui.frame_ms())\n")
  local pipe = io.popen(
    string.format(
      "XDG_STATE_HOME='%s/state' XDG_DATA_HOME='%s/state' XDG_CACHE_HOME='%s/state' '%s' --config '%s' --no-plugins --no-listen --audio null -l '%s/show.lua' 2>&1",
      dir,
      dir,
      dir,
      binary(),
      dir,
      dir
    )
  )
  local out = pipe:read("*a")
  pipe:close()
  local ms = tonumber(out:match("FRAME_MS ([%d%.]+)"))
  eq(ms and math.floor(ms + 0.5), 83, "1000 / 12 ms between frames, from init.lua: " .. out)
end)

test("frames: :set fps changes the frame rate at once", function()
  local was = paw.opt.fps
  T.after(function() paw.opt.fps = was end)
  paw.commands.exec("set fps=20")
  eq(paw.ui.frame_ms(), 50, "20 frames a second at most")
end)

--- Draw the screen whole at `at`, move the playhead to `to`, draw only the
--- live parts again, and check that each row is the row drawn whole there.
local function same_as_whole(at, to, what)
  local W, H = 120, 40
  paw.transport.position = at
  paw.flush()
  local first = api.ui_frame_snapshot(W, H)
  eq(first.live > 0, true, "the playhead, the meters and the status line are live parts")
  paw.transport.position = to
  local moved = api.ui_frame_snapshot(W, H, true)
  eq(moved ~= nil, true, what .. ": drawn by its live parts only")
  local whole = api.ui_frame_snapshot(W, H)
  local differ = false
  for row = 1, H do
    differ = differ or first.cells[row] ~= whole.cells[row]
  end
  eq(differ, true, what .. ": the playhead moved")
  for row = 1, H do
    eq(
      moved.cells[row],
      whole.cells[row],
      what .. ", row " .. row .. ":\n" .. moved.text[row] .. "\n" .. whole.text[row]
    )
  end
  return moved
end

--- Check that each row of the frame `moved` is the row of `whole`.
local function rows_same(moved, whole, h, what)
  for row = 1, h do
    eq(
      moved.cells[row],
      whole.cells[row],
      what .. ", row " .. row .. ":\n" .. moved.text[row] .. "\n" .. whole.text[row]
    )
  end
end

test("frames: the frame of a move of the cursor alone is the frame drawn whole, at two sizes", function()
  for _, size in ipairs({ { 120, 40 }, { 90, 20, lanes = true }, { 100, 24, takes = true } }) do
    local w, h = size[1], size[2]
    local parts = {}
    for i = 1, 40 do
      parts[i] = { name = "P" .. i, clips = { { name = "c" .. i, start = i % 8, length = 3 } } }
    end
    parts[1].clips[2] = { name = "far", start = 400, length = 2 }
    local made = T.start({ parts = parts })
    if size.lanes then
      api.lane_add(made[1].id, { target = "volume", points = { { 0, -6 }, { 2, 0 }, { 6, -20 } } })
      api.lane_add(made[1].id, { target = "pan" })
      paw.lanes.open(made[1].id, true)
    end
    if size.takes then
      local clip = api.clip_list(made[2].id)[1]
      paw.takes.new(clip.id)
      paw.takes.new(clip.id)
      paw.takes.show_lanes(made[2].id, true)
    end
    for _, keys in ipairs({ "j", "l", "w", "e", "3h", "k", "b", "^", "0", "3j" }) do
      api.ui_frame_snapshot(w, h)
      T.keys(keys)
      local moved = api.ui_move_snapshot(w, h)
      local what = w .. "x" .. h .. (size.lanes and " lanes " or size.takes and " takes " or " ") .. keys
      eq(moved ~= nil, true, what .. ": drawn as a move")
      rows_same(moved, api.ui_frame_snapshot(w, h), h, what)
    end
    -- A move that scrolls the window is drawn whole: down past the last
    -- row in sight, and to the far clip.
    for _, keys in ipairs({ "G", "gg", "$" }) do
      api.ui_frame_snapshot(w, h)
      T.keys(keys)
      eq(api.ui_move_snapshot(w, h), nil, w .. "x" .. h .. " " .. keys .. ": the window scrolls, drawn whole")
    end
  end
end)

--- A ruler row with a mark on the beat of the cursor, as an extension
--- can give it.
local function cursor_row()
  paw.ruler.row("frames_cursor", {
    after = "bars",
    marks = function(ctx) return { { beat = ctx.cursor, label = "v" } } end,
  })
  T.after(function() paw.ruler.remove("frames_cursor") end)
end

--- Enter a subproject that part A plays at beat 4, with two parts.
local function inside()
  local nest = api.nest_add({ name = "Bridge", length = 16 })
  for _, name in ipairs({ "Piano", "Bass" }) do
    api.clip_add(api.part_add({ name = name, nest = nest }), { start = 2, length = 4 })
  end
  api.clip_add(paw.cursor.part_id(), { nest = nest, start = 6 })
  paw.flush()
  paw.cursor.set_beat(7)
  T.keys("znn")
end

test("frames: a move of the cursor on the frame on the screen is the frame drawn whole", function()
  local cases = {
    { "inside a subproject", "jw", 2, inside },
    { "an edit", "ddj", 1 },
    { "an undo", "ddkuj", 2 },
    {
      "the song plays",
      "jl",
      2,
      function()
        paw.transport.play()
        T.after(paw.transport.stop)
        T.advance(1500)
      end,
    },
    { "a ruler row of the cursor", "lw", 2, cursor_row },
  }
  for _, case in ipairs(cases) do
    local what, keys, moves, setup = case[1], case[2], case[3], case[4]
    T.start({
      parts = { { name = "A", clips = { { name = "a", start = 1, length = 3 } } }, { name = "B" }, { name = "C" } },
    })
    if setup then setup() end
    local before = api.ui_frames().moved
    T.input(keys)
    eq(api.ui_frames().moved - before, moves, what .. ": the motions drew moves")
    local screen = api.ui_screen_snapshot()
    local w, h = api.ui_size()
    local whole = api.ui_frame_snapshot(w, h)
    eq(screen.live, whole.live, what .. ": the live parts of the frame")
    rows_same(screen, whole, h, what .. " " .. keys)
  end
end)

--- Count the draws of the playhead while a test runs: the part is drawn
--- again only when it is not kept.
local function count_playhead_draws()
  local role = paw.roles.registry:get("playhead")
  local cells, count = role.cells, { n = 0 }
  role.cells = function(...)
    count.n = count.n + 1
    return cells(...)
  end
  T.after(function() role.cells = cells end)
  return count
end

--- Draw live frames with the playhead at each place of `list`, each checked
--- against the frame drawn whole there, and give how many times the
--- playhead was drawn by the live frames.
local function live_run(list, what, count)
  local W, H = 120, 40
  local drawn = 0
  for _, at in ipairs(list) do
    paw.transport.position = at
    local before = count.n
    local moved = api.ui_frame_snapshot(W, H, true)
    drawn = drawn + count.n - before
    eq(moved ~= nil, true, what .. " at " .. at .. ": drawn by its live parts only")
    local whole = api.ui_frame_snapshot(W, H)
    for row = 1, H do
      eq(
        moved.cells[row],
        whole.cells[row],
        what .. " at " .. at .. ", row " .. row .. ":\n" .. moved.text[row] .. "\n" .. whole.text[row]
      )
    end
  end
  return drawn
end

test(
  "frames: a playhead that stays in its column keeps its cells, and each column it crosses is the frame drawn whole",
  function()
    T.fresh()
    T.tone("Lead", 8)
    T.tone("Bass", 4)
    paw.ui.views:get("arrange").kernel_paints = false
    T.after(function() paw.ui.views:get("arrange").kernel_paints = true end)
    paw.transport.position = 1.1
    paw.flush()
    api.ui_frame_snapshot(120, 40)
    local count = count_playhead_draws()
    eq(live_run({ 1.101, 1.102, 1.103, 1.104 }, "the same column", count), 0, "the playhead is kept in its column")
    eq(
      live_run({ 1.3, 2, 7.9, 8.4, 0, 0.2 }, "other columns", count) > 0,
      true,
      "the playhead is drawn in a new column"
    )
    eq(live_run({ 0.201, 0.202, 0.203 }, "the same column again", count), 0, "kept again")
  end
)

test("frames: the playhead is redrawn only when the column that holds it changes", function()
  local playhead = paw.roles.registry:get("playhead")
  local buf = paw.ui.Buf.root(40, 6)
  local function stamp(at) return playhead.stamp(buf, { at = at, from = 0, per = 2, lo = 0, hi = 100 }) end
  eq(stamp(1.0), stamp(1.4), "the same column")
  eq(stamp(1.0) ~= stamp(1.6), true, "the next column")
  eq(stamp(19) ~= stamp(19.5), true, "the last two columns of the buffer")
  eq(stamp(25), stamp(26), "a beat past the edge of the buffer is not shown")
end)

test("frames: what is drawn over a live part stays over it", function()
  T.fresh()
  T.tone("Lead", 16)
  paw.ui.view(
    "frames_probe",
    { still = true, render = function(_, buf) buf:fill(0, 0, buf.width, buf.height, "#", "Normal") end }
  )
  T.after(function()
    paw.ui.close()
    paw.ui.views:remove("frames_probe")
  end)
  paw.ui.open("frames_probe", { width = 60, height = 20 })
  local moved = same_as_whole(2, 6, "under a float")
  eq(table.concat(moved.text, "\n"):find("####", 1, true) ~= nil, true, "the float shows")
  local count = count_playhead_draws()
  eq(
    live_run({ 6.001, 6.002, 6.003 }, "under a float, in its column", count),
    0,
    "the playhead is kept under the float"
  )
end)

--- A screen of one view in which nothing moves, so that the kernel draws
--- each live part itself: the status line and the command line. The work
--- in slices that a new project starts is over. The status line holds only
--- values that the kernel formats, and one component that runs at a whole
--- frame.
local function still_screen()
  T.fresh()
  T.advance(paw.opt.hint_delay + 1)
  paw.statusline.setup({ sections = { a = { "mode" }, c = { "transport", "clock", "tempo" }, x = {} } })
  paw.ui.view("frames_still", { still = true, render = function(_, buf) buf:text(0, 0, "still") end })
  local L = require("paw.layout")
  T.after(function()
    paw.transport.stop()
    paw.statusline.reset()
    L.restore({ { layout = L.default_tree() } })
    paw.ui.views:remove("frames_still")
  end)
  L.restore({ { layout = "frames_still" } })
  T.advance_until(function() return #paw.slices.running() == 0 end, "the work in slices of the new project", 1000)
end

--- Play the song, and draw the first frame of the new layout: the windows
--- that it gave a new size hear so in a turn of their own.
local function play_settled()
  paw.transport.play()
  api.ui_ticks(1)
  T.settle()
end

test("frames: while the song plays, the frames of a screen that the kernel draws call no Lua", function()
  still_screen()
  play_settled()
  local before = api.ui_frames()
  local calls = api.ui_ticks(30)
  local after = api.ui_frames()
  eq(
    { calls.render_live, calls.timer, calls.render, calls.status },
    { 0, 0, 0, 0 },
    "no frame of Lua, no timer and no status component asked again"
  )
  eq(after.live - before.live, 30, "30 frames of the live parts")
  eq(
    after.live - before.live - (after.unchanged - before.unchanged) > 0,
    true,
    "the playhead's place moves on the line"
  )
end)

--- The screen of `still_screen` with the view `name` in place of the
--- still view, over a part of 64 beats.
local function view_screen(name)
  still_screen()
  T.tone("Lead", 64)
  require("paw.layout").restore({ { layout = name } })
  paw.flush()
  T.advance_until(function() return #paw.slices.running() == 0 end, "the work in slices of the new part", 1000)
end

for _, name in ipairs({ "arrange", "mixer" }) do
  test(
    "frames: the kernel moves the playhead and the meters of a window of the " .. name .. " view with no call of Lua",
    function()
      view_screen(name)
      local cases = {
        { "the playhead", play_settled },
        {
          "a meter that falls after the song stops",
          function()
            paw.transport.stop()
            api.ui_ticks(1)
          end,
        },
      }
      for _, case in ipairs(cases) do
        case[2]()
        T.advance_until(function() return #paw.slices.running() == 0 end, "the work in slices after " .. case[1], 1000)
        local before = api.ui_frames()
        local calls = api.ui_ticks(30)
        local after = api.ui_frames()
        eq(
          { calls.render_live, calls.render, calls.timer, calls.status },
          { 0, 0, 0, 0 },
          case[1] .. ": no call of Lua"
        )
        eq(after.live - before.live > 0, true, case[1] .. ": frames that change cells")
      end
    end
  )
end

test(
  "frames: while the song plays at 256 colors, a frame of the playhead and the meters makes no style again",
  function()
    view_screen("arrange")
    paw.opt.termcolors = 256
    play_settled()
    local calls = api.ui_ticks(30)
    eq(
      { calls.render, calls.styles_made },
      { 0, 0 },
      "no whole frame, and each style of a group is the one made before"
    )
  end
)

for _, case in ipairs({
  { from = "nofollow", to = "follow", scrolls = true },
  { from = "follow", to = "nofollow", scrolls = false },
}) do
  local what = ":set " .. case.to .. " while the song plays"
  test("frames: " .. what .. " takes effect in the next frames of the arrange view", function()
    view_screen("arrange")
    T.keys(":set " .. case.from .. "<CR>")
    play_settled()
    local view = paw.ui.views:get("arrange")
    local edge = view.scroll + view.geometry.span
    paw.transport.position = edge - 1
    api.ui_ticks(1)
    T.keys(":set " .. case.to .. "<CR>")
    api.ui_ticks(120)
    eq(paw.transport.position > edge + 1, true, what .. ": the playhead passed the edge of the window")
    eq(view.scroll > 0, case.scrolls, what .. ": the window scrolled")
    local before = api.ui_frames()
    local calls = api.ui_ticks(30)
    local after = api.ui_frames()
    eq({ after.live - before.live, calls.render }, { 30, 0 }, what .. ": then 30 frames of the live parts only")
  end)
end

test(
  "frames: while the song plays, a view that Lua draws each frame describes no bar again until its stamp changes",
  function()
    still_screen()
    paw.statusline.setup({
      sections = { a = { "mode" }, c = { "transport", "clock" }, x = {} },
      tabline = { always = true },
    })
    paw.ui.view("frames_moving", {
      live_roles = {},
      moving = function() return false end,
      render = function(_, buf)
        paw.ui.live(buf, function(part) part:text(0, 0, tostring(paw.transport.position)) end)
      end,
    })
    local L = require("paw.layout")
    T.after(function() paw.ui.views:remove("frames_moving") end)
    L.restore({ { layout = "frames_moving" } })
    local described = { status = 0, command = 0, tabs = 0 }
    local pending
    local wrapped = { status = "status_set", command = "cmdrow_set", tabs = "tabrow_set" }
    for bar, name in pairs(wrapped) do
      local real = api[name]
      api[name] = function(row, ...)
        described[bar] = described[bar] + 1
        return real(row, ...)
      end
      T.after(function() api[name] = real end)
    end
    local real_held = api.keys_held
    api.keys_held = function(keys)
      pending = keys
      return real_held(keys)
    end
    T.after(function() api.keys_held = real_held end)
    play_settled()
    --- The bars described in `n` frames of what moves, less those of the
    --- whole frames among them.
    local function ticks(n)
      local full = api.ui_frames().full
      described = { status = 0, command = 0, tabs = 0 }
      local calls = api.ui_ticks(n)
      local whole = api.ui_frames().full - full
      for bar in pairs(described) do
        described[bar] = described[bar] - whole
      end
      return calls
    end
    local calls = ticks(30)
    eq(calls.render_live, 30, "each frame of what moves asks Lua")
    eq(described, { status = 0, command = 0, tabs = 0 }, "no bar is described again on a frame of what moves")
    T.keys("g")
    ticks(30)
    eq(pending, "g", "the rows are described with the key that waits in Lua")
    ticks(30)
    eq(described, { status = 0, command = 0, tabs = 0 }, "and then not again")
    T.keys("<Esc>")
  end
)

test("frames: a component of the status line or the tab line runs as its update says while the song plays", function()
  local calls = { events = 0, stopped = 0, every = 0 }
  local updates = { events = "events", stopped = "stopped", every = { every = 100 } }
  for name, update in pairs(updates) do
    paw.status.component("frames_" .. name, {
      update = update,
      fn = function()
        calls[name] = calls[name] + 1
        return name
      end,
    })
  end
  T.after(function()
    paw.statusline.reset()
    for name in pairs(updates) do
      paw.status.components:remove("frames_" .. name)
    end
  end)
  local three = { "frames_events", "frames_stopped", "frames_every" }
  local rows = {
    { "the status line", { sections = { a = three } } },
    { "the tab line", { sections = { a = {} }, tabline = { always = true, sections = { z = three } } } },
  }
  for _, row in ipairs(rows) do
    local where, config = row[1], row[2]
    still_screen()
    paw.statusline.setup(config)
    play_settled()
    calls = { events = 0, stopped = 0, every = 0 }
    api.ui_ticks(30)
    eq(calls.events, 1, where .. ", events: the whole frame before the frames of what moves")
    eq(calls.stopped, 0, where .. ", stopped: never while the song plays")
    eq(
      calls.every >= 4,
      true,
      where .. ", every 100 ms: asked again in the frames of half a second, " .. calls.every .. " times"
    )
    paw.transport.stop()
  end
end)

test("frames: a status line component with an update that is not possible is refused", function()
  local rows = {
    { "never", "update is" },
    { { every = math.huge }, "every is a number of milliseconds from 1 to 86400000, not inf" },
    { { every = 0 }, "not 0" },
    { { every = -5 }, "not %-5" },
    { { every = "often" }, "not often" },
  }
  for _, row in ipairs(rows) do
    T.fails(function()
      paw.status.component("frames_wrong", { update = row[1], fn = function() return "x" end })
    end, row[2], "update " .. paw.inspect(row[1]))
  end
  eq(paw.status.components:get("frames_wrong"), nil, "none is added")
end)

test("frames: a status line component with an option that is gone says what to give in its place", function()
  T.after(function() paw.status.components:remove("frames_old") end)
  paw.status.component("frames_old", { still = true, fn = function() return "x" end })
  eq(
    paw.ui.message.text,
    'paw.status.component("frames_old"): `still` is gone, give `update = "events"` (the default) in its place',
    "the message"
  )
  eq(paw.ui.message.level, "warn", "a warning")
end)

test("frames: a meter is drawn again exactly when a cell of it changes", function()
  -- The terminal keeps a meter's cells while what it shows stays the same
  -- (paw.draw.meter_shown): a level that falls by less than a cell.
  local function cells(draw_it)
    local out = {}
    draw_it({
      text = function(_, x, _, s, style)
        out[x + 1] = s .. "/" .. tostring(style)
        return 1
      end,
    })
    return table.concat(out, " ")
  end
  local draw = paw.draw
  local width = 16
  local last_cells, last_shown
  for step = 0, 400 do
    local peak = 10 ^ (-step / 400 * 3.2) -- 0 dB down to -64 dB
    local hold = step % 50 == 0 and 1 or 10 ^ (-step / 800)
    local now_cells = cells(function(b) draw.meter(b, 0, 0, width, peak, hold) end)
      .. "|"
      .. cells(function(b) draw.stereo_meter(b, 0, 0, width, peak, peak * 0.7) end)
    local now_shown = draw.meter_shown(width, peak, hold) .. "|" .. draw.stereo_meter_shown(width, peak, peak * 0.7)
    if last_cells then eq(now_shown ~= last_shown, now_cells ~= last_cells, "step " .. step .. ": " .. now_shown) end
    last_cells, last_shown = now_cells, now_shown
  end
end)

test("frames: after an audition with the song stopped, the frames go on until the meter it lit is at rest", function()
  T.fresh()
  local t = T.tone("Lead", 4)
  local before = api.ui_frames().live
  t:play_note("A3", 100, 180)
  api.ui_ticks(600)
  local ticks = api.ui_frames().live - before
  eq(ticks > 0 and ticks < 600, true, "frames of what moves, then none: " .. ticks)
  eq(paw.ui.active(), false, "nothing moves")
  local W, H = 120, 40
  local last = api.ui_frame_snapshot(W, H)
  local lives = 0
  local function live_frame()
    local frame = api.ui_frame_snapshot(W, H, true)
    if frame then
      last, lives = frame, lives + 1
    end
  end
  t:play_note("A3", 100, 180)
  T.advance_until(function()
    live_frame()
    return not paw.ui.active()
  end, "the meter that the second audition lit to fall to rest", 5000)
  live_frame()
  eq(lives > 1, true, "frames of the live parts while the meter falls")
  local whole = api.ui_frame_snapshot(W, H)
  for row = 1, H do
    eq(last.cells[row], whole.cells[row], "row " .. row .. ": the last frame of the live parts is the meter at rest")
  end
end)

test("frames: a view that does not say what moves in it is drawn whole", function()
  T.fresh()
  paw.ui.view("frames_moving", { render = function(_, buf) buf:text(0, 0, tostring(paw.transport.position)) end })
  T.after(function()
    paw.ui.close()
    paw.ui.views:remove("frames_moving")
  end)
  paw.ui.open("frames_moving", { width = 30, height = 6 })
  api.ui_frame_snapshot(120, 40)
  eq(api.ui_frame_snapshot(120, 40, true), nil, "no frame of the live parts only")
end)

test("frames: a part that listens to its input keeps the meters moving while the song is stopped", function()
  T.fresh()
  local gtr = paw.add_part({ name = "Guitar" })
  gtr.input = "1"
  gtr.armed = true
  -- Past the moment that any key keeps the screen live.
  T.advance(2001)
  eq(api.transport_get().playing, false, "the song is stopped")
  eq(paw.ui.active(), true, "an armed input is live")
  gtr.armed = false
  gtr.monitor = true
  eq(paw.ui.active(), true, "a monitored input is live")
  gtr.monitor = false
  T.advance_until(function() return not paw.ui.active() end, "the frames to end with no input listened to", 5000)
end)

test("frames: a row of the timeline the cursor is not on shows each change to its clips and colours", function()
  -- Such a row puts back the cells it drew last when nothing it is drawn
  -- from changed (paw/views/arrange.tl): each change must still show.
  T.fresh()
  local W, H = 120, 40
  local one, two = paw.add_part({ name = "one" }), paw.add_part({ name = "two" })
  one:add_clip({ name = "first", start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
  two:add_clip({ name = "second", start = 0, length = 4, notes = { { pitch = 64, start = 0, length = 1 } } })
  paw.flush()
  paw.keymap.feed("<Esc>gg")
  local function frame() return api.ui_frame_snapshot(W, H) end
  --- The screen's row that shows `text`.
  local function row_with(drawn, text)
    for i, line in ipairs(drawn.text) do
      if line:find(text, 1, true) then return i end
    end
  end
  frame()
  eq(row_with(frame(), "second") ~= nil, true, "the other part's clip is drawn")
  two:clips()[1].name = "renamed"
  local drawn = frame()
  local row = row_with(drawn, "renamed")
  eq(row ~= nil, true, "a new name shows")
  local was = paw.opt.termcolors
  T.after(function() paw.opt.termcolors = was end)
  paw.opt.termcolors = paw.draw.depth() == "24bit" and "256" or "true"
  eq(frame().cells[row] ~= drawn.cells[row], true, "new colours show")
end)

--- The arrange view above a piano roll on a clip of a part with a tone,
--- the mixer below, and the roll with the keys. The windows are kept and
--- put back, not checked.
local function roll_between_others()
  T.fresh()
  local was = paw.opt.check_stamps
  T.after(function() paw.opt.check_stamps = was end)
  paw.opt.check_stamps = false
  local part = T.tone("Lead", 8)
  paw.ui.toggle("mixer")
  T.after(function()
    local L = require("paw.layout")
    L.restore({ { layout = L.default_tree() } })
  end)
  paw.keymap.set_mode("n")
  paw.ui.views:get("pianoroll"):edit(part:clips()[1])
  paw.ui.focus("pianoroll")
  paw.flush()
  -- The meters of a test before are at rest: frames are the same. An
  -- audition of a test before (a move in the piano roll) leaves the
  -- master's meter falling in the engine's blocks, which run on the wall
  -- clock: wait for the blocks first, then let the screen's hold fall.
  T.until_meters_at_rest()
  T.advance_until(function() return not paw.ui.active() end, "nothing that moves", 5000)
end

local small_windows = { { 120, 19 }, { 120, 18 }, { 120, 16 }, { 120, 13 } }

for _, size in ipairs(small_windows) do
  local W, H = size[1], size[2]
  test(
    string.format(
      "frames: at %dx%d with the mixer a live frame of the arrange window shows what a whole frame shows",
      W,
      H
    ),
    function()
      T.fresh()
      T.tone("Lead", 8)
      paw.ui.toggle("mixer")
      T.after(function()
        local L = require("paw.layout")
        L.restore({ { layout = L.default_tree() } })
      end)
      paw.flush()
      T.until_meters_at_rest()
      paw.transport.position = 1
      api.ui_frame_snapshot(W, H)
      paw.transport.position = 3
      local moved = api.ui_frame_snapshot(W, H, true)
      local whole = api.ui_frame_snapshot(W, H)
      eq(moved ~= nil, true, "drawn by its live parts only")
      for row = 1, H do
        eq(moved.cells[row], whole.cells[row], "row " .. row .. ":\n" .. moved.text[row] .. "\n" .. whole.text[row])
      end
    end
  )
end

local layout_heights = { 40, 12, 8, 6, 5, 4, 3, 2, 1 }

test("arrange: the master row never covers the ruler or a part row, at any height", function()
  T.fresh()
  T.tone("Lead", 8)
  T.tone("Bass", 8)
  local view = paw.ui.views:get("arrange")
  for _, h in ipairs(layout_heights) do
    local L = view:layout(120, h)
    local first = L.rows and L.rows[1]
    local last = L.rows and L.rows[#L.rows]
    local what = "height " .. h
    eq(L.master.y >= L.ruler_rows or L.master.h == 0, true, what .. ": the master is under the ruler")
    eq(L.master.y + L.master.h <= math.max(h, L.master.y), true, what .. ": the master ends in the window")
    if first then
      eq(last.y + last.h <= L.master.y or L.master.h == 0, true, what .. ": the last part ends above the master")
    end
  end
end)

test("frames: a key that only waits for the next draws the status and command lines, not the views", function()
  T.start()
  T.tone("Lead", 8)
  local W, H = 120, 40
  local function whole() return api.ui_redraws() - api.ui_line_redraws() end
  -- Each row: the keys, then whether the views stay as they were.
  local rows = {
    { "d", true, "an operator before its motion" },
    { "<Esc>", true, "Escape after it" },
    { "3", true, "a count" },
    { '"a', true, "a register" },
    { "<Esc>l", false, "a motion" },
    { "dd", false, "an operator with its motion" },
  }
  for _, row in ipairs(rows) do
    local keys, lines_only, what = row[1], row[2], row[3]
    api.ui_frame_snapshot(W, H)
    paw.flush()
    local before = whole()
    T.keys(keys)
    eq(whole() == before, lines_only, what .. ": no whole frame")
    if lines_only then
      local live = api.ui_frame_snapshot(W, H, true)
      local drawn = api.ui_frame_snapshot(W, H)
      for y = 1, H do
        eq(live.cells[y], drawn.cells[y], what .. ", row " .. y .. ":\n" .. live.text[y] .. "\n" .. drawn.text[y])
      end
    end
  end
  T.keys("u")
  -- A key of the terminal comes in through the kernel's `key`, which asks
  -- for the whole screen unless the keymap drew only the lines.
  paw.flush()
  local before = whole()
  T.input("d")
  eq(whole(), before, "a key of the terminal that only waits")
  T.input("<Esc>l")
  eq(whole() > before, true, "a key of the terminal that moves")
  -- The counts at the left of open lanes count parts after an operator,
  -- and the list of the keys that can follow goes away with Escape.
  local id = paw.parts()[1].id
  T.after(function() paw.lanes.open(id, false) end)
  paw.lanes.open(id)
  paw.flush()
  before = whole()
  T.keys("d")
  eq(whole() > before, true, "with lanes open, an operator draws the views")
  T.keys("<Esc>")
  paw.lanes.open(id, false)
  paw.opt.hint_delay = 0
  T.keys("d")
  before = whole()
  T.keys("<Esc>")
  eq(whole() > before, true, "Escape takes the list of keys off the views")
end)

test(
  "frames: of three windows, a key asks only the window that changed to draw, also when one follows its time",
  function()
    roll_between_others()
    T.input("j")
    local calls = T.input("j")
    eq(calls.render, 1, "one frame")
    eq(
      calls.render_view,
      1,
      "the piano roll draws, the arrange view and the mixer keep their cells, and the kernel draws the status line and the command line"
    )
    local L = require("paw.layout")
    for _, win in ipairs(L.windows(paw.ui.layout)) do
      if win.view == "arrange" or win.view == "pianoroll" then L.set_option(win, "timebind", true) end
    end
    T.input("j")
    calls = T.input("j")
    eq(calls.render_view, 1, "the piano roll draws, and the arrange view that follows its time keeps its cells")
  end
)

test("frames: a key in a box over three windows draws only that box", function()
  local rows = {
    {
      "a float",
      function()
        local lines = {}
        for i = 1, 80 do
          lines[i] = "line " .. i
        end
        paw.ui.page("Lines", lines, { width = 40, height = 12 })
      end,
      "j",
    },
    {
      "a menu over a menu",
      function()
        local run = function() end
        paw.ui.menu({
          { label = "Colour", items = { { label = "Coral", run = run }, { label = "Teal", run = run } } },
          { label = "Mute", run = run },
        }, { x = 30, y = 10 })
        T.input("l")
      end,
      "j",
    },
  }
  --- The kernel calls of the second press of `key`. The first press draws
  --- each window once with the box open and keeps its cells, so the second
  --- shows what one key in the box costs.
  local function second_press(key)
    T.input(key)
    return T.input(key)
  end
  T.after(function() T.keys("<Esc><Esc>") end)
  for _, row in ipairs(rows) do
    local what, open, key = row[1], row[2], row[3]
    roll_between_others()
    open()
    local calls = second_press(key)
    eq(
      calls.render_view,
      1,
      what .. ": the box with the keys draws, and the kernel keeps the windows and boxes under it"
    )
    T.keys("<Esc><Esc>")
  end
end)

test("frames: a kept window and its playhead show what a frame drawn whole shows", function()
  roll_between_others()
  local W, H = 120, 40
  paw.transport.position = 1
  api.ui_frame_snapshot(W, H)
  api.ui_frame_snapshot(W, H)
  T.keys("l")
  local kept = api.ui_frame_snapshot(W, H)
  -- The playheads of the kept windows move in a live frame, over the
  -- cells that were under them.
  paw.transport.position = 5
  local moved = api.ui_frame_snapshot(W, H, true)
  eq(moved ~= nil, true, "drawn by its live parts only")
  -- Frames drawn whole: the check draws each window.
  paw.opt.check_stamps = true
  local whole = api.ui_frame_snapshot(W, H)
  paw.transport.position = 1
  local whole_before = api.ui_frame_snapshot(W, H)
  for row = 1, H do
    eq(
      kept.cells[row],
      whole_before.cells[row],
      "kept, row " .. row .. ":\n" .. kept.text[row] .. "\n" .. whole_before.text[row]
    )
    eq(moved.cells[row], whole.cells[row], "moved, row " .. row .. ":\n" .. moved.text[row] .. "\n" .. whole.text[row])
  end
end)

test("frames: paw.opt.check_stamps fails when a stamp misses what its view draws", function()
  roll_between_others()
  paw.opt.check_stamps = true
  local arrange = paw.ui.views:get("arrange")
  local render = rawget(arrange, "render")
  local label = "before"
  arrange.render = function(self, buf, ctx)
    render(self, buf, ctx)
    buf:text(0, 1, label)
  end
  T.after(function() arrange.render = render end)
  api.ui_frame_snapshot(120, 40)
  api.ui_frame_snapshot(120, 40)
  label = "after"
  api.ui_frame_snapshot(120, 40)
  local misses = paw.ui.stamp_misses
  eq(#misses, 1, "one window drew another label with the same stamp")
  eq(misses[1]:find("the view arrange drew other cells with the same stamp", 1, true) ~= nil, true, misses[1])
  -- The miss is this test's purpose: the runner does not fail it.
  misses[1] = nil
end)

test("frames: a key draws the frame that its changes asked for, else the whole frame", function()
  local function forward() paw.cursor.move_tick(paw.cursor.tick + paw.timegrid.TPQ) end
  for _, case in ipairs({
    { "<F5>", function() end, { 1, 0 }, "a key whose changes asked for no frame" },
    { "<F6>", forward, { 0, 1 }, "a key that only moves the cursor" },
    {
      "<F7>",
      function()
        forward()
        api.ui_redraw()
      end,
      { 1, 0 },
      "a key that moves the cursor and asks for the whole frame",
    },
  }) do
    local keys, fn, want, what = case[1], case[2], case[3], case[4]
    T.start({ parts = { { name = "A" }, { name = "B" } } })
    paw.keymap.set(keys, fn, { mode = "n" })
    T.after(function() paw.keymap.del(keys, { mode = "n" }) end)
    T.input({})
    local before = api.ui_frames().moved
    local calls = T.input(keys)
    eq({ calls.render, api.ui_frames().moved - before }, want, what .. ": whole frames and frames of a move")
  end
end)

test("frames: a command of the control socket asks for the whole frame", function()
  T.start()
  local ran = 0
  paw.command("frames.private", function() ran = ran + 1 end)
  T.after(function() paw.commands.remove("frames.private") end)
  T.input({})
  paw._kernel.rpc("cmd", { "frames.private" })
  eq({ ran, api.ui_whole_asked() }, { 1, true }, "the command ran, and a whole frame waits")
end)

--- The row of the screen shown last that holds `text`, or nil.
local function shown_row(text)
  for _, line in ipairs(api.ui_screen_snapshot().text) do
    if line:find(text, 1, true) then return line end
  end
end

test("frames: a format that writes a file shows its progress on the status row while it writes", function()
  T.start()
  T.after(function() paw.formats.unregister("zz_progress") end)
  local path = T.scratch .. "/song.zzprogress"
  local row, frames
  paw.formats.register({
    name = "zz_progress",
    extensions = { "zzprogress" },
    export = function(to, opts)
      local before = api.ui_frames().live
      opts.progress(0.5, "part 1 of 2")
      row, frames = shown_row("writing song.zzprogress…"), api.ui_frames().live - before
      T.write_file(to, "song")
      return "wrote " .. to
    end,
  })
  T.input(":export! " .. path .. "<CR>")
  eq(T.read_file(path), "song", "the writer ran")
  eq(
    row and row:match("writing song%.zzprogress… part 1 of 2%s+50%%") ~= nil,
    true,
    "the line with its share: " .. tostring(row)
  )
  eq(frames, 1, "one frame of the live parts showed it during the write")
  eq(shown_row("writing song.zzprogress"), nil, "the line is gone after the write")
end)
