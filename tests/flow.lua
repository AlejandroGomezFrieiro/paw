-- Working from the keyboard: the keys picker, command-line completion, exact
-- values, sizes, undo labels, automation lanes as rows, and limits on
-- runaway Lua.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local pick = paw.pick

local function lacks(text, part, what)
  if text:find(part, 1, true) then
    error(string.format("%s: %q should not be in\n%s", what or "text", part, text), 2)
  end
end

local start = T.start

-- The keys picker -------------------------------------------------------------

test("a key has a screen form in Vim notation beside the docs' form that :help finds", function()
  local rows = {
    { "<A-h>", "<A-h>", "Alt-h" },
    { "<M-k>", "<A-k>", "Alt-k" },
    { "<leader>at", "<Space>at", "Space at" },
    { "<c-w>o", "<C-w>o", "Ctrl-w o" },
    { "<C-w><lt>", "<C-w><", "Ctrl-w <" },
    { "<Enter>", "<CR>", "Enter" },
    { "<BS>", "<BS>", "Backspace" },
    { "<S-Tab>", "<S-Tab>", "Shift-Tab" },
    { "gg", "gg", "gg" },
    { "<leader><Space>", "<Space><Space>", "Space Space" },
  }
  for _, row in ipairs(rows) do
    eq({ paw.keymap.human(row[1]), paw.keymap.spoken(row[1]) }, { row[2], row[3] }, row[1])
  end
end)

test("? opens a picker of the keys of the view, filters as you type, ranks a key first, and Enter runs it", function()
  start()
  paw.keymap.feed("?")
  local state = pick.state()
  eq(state and state.title, "Keys · arrange", "the title names the view")
  local text = table.concat(state.matches, "\n")
  T.contains(text, "<A-h>", "a key of the arrange view, in Vim notation")
  T.contains(text, "<C-w>o", "a global key")
  T.contains(text, "arrange", "a tag says where a key works")
  T.contains(text, "global", "and for global ones")
  T.contains(text, "operator", "operators are marked")
  paw.keymap.feed("<Esc>")
  paw.keymap.feed("?gg")
  local first = pick.state().matches[1]
  eq(first:match("^gg ") ~= nil, true, "a match on the key ranks first: " .. first)
  paw.keymap.feed("<Esc>")
  local ran
  paw.keymap.set("gQ", function() ran = true end, { view = "arrange", desc = "zz flow mapping" })
  T.after(function() paw.keymap.del("gQ", { view = "arrange" }) end)
  paw.keymap.feed("?zz flow")
  eq(#pick.state().matches, 1, "typing filters to one match")
  paw.keymap.feed("<CR>")
  eq(ran, true, "Enter ran the mapping")
  eq(pick.state(), nil, "and closed the picker")
end)

test(":help all lists every key in one page", function()
  start()
  paw.cmd("help", { "all" })
  eq(paw.ui.float and paw.ui.float.name, "help", "the long list")
  local keys = {}
  for _, line in ipairs(paw.ui.views:get("help").lines) do
    keys[#keys + 1] = line.key or ""
  end
  T.contains(table.concat(keys, "\n"), "<C-w>o", "with keys in Vim notation")
  paw.ui.close()
end)

test("the commands picker shows each command's key and ranks names first", function()
  start()
  paw.pick("commands")
  local lines = pick.state().matches
  local undo
  for _, line in ipairs(lines) do
    if line:match("^undo ") then undo = line end
  end
  paw.keymap.feed("<Esc>")
  eq(undo ~= nil and undo:find(" u ", 1, true) ~= nil, true, "undo shows its key u: " .. tostring(undo))
  paw.command("zz_aaa", function() end, { desc = "mentions mute in passing" })
  paw.pick("commands", { query = "mute" })
  local first = pick.state().matches[1]
  paw.keymap.feed("<Esc>")
  eq(first:match("^%S*mute") ~= nil, true, "a command named mute first: " .. first)
end)

-- Command-line completion -----------------------------------------------------

local function prompt() return require("paw.views.cmdline").state() end

test(
  "the command line lists at most ten commands it could be, with what they do, and Tab moves through them",
  function()
    start()
    paw.keymap.feed(":part.mu")
    local state = prompt()
    eq(state.matches[1] and state.matches[1].label, "part.mute", "the command that starts with it first")
    eq(state.match, 0, "none chosen yet")
    T.contains(T.screen(100, 30), "Toggle mute", "the description is shown")
    paw.keymap.feed("<Tab>")
    eq(prompt().before, "part.mute", "Tab puts the first one in the line")
    T.contains(T.screen(100, 30), "▶", "and marks it")
    paw.keymap.feed("<Esc>")
    eq(prompt(), nil, "Esc closes the prompt")
    lacks(T.screen(100, 30), "Toggle mute", "and the list with it")
    paw.keymap.feed(":part.")
    eq(prompt().total > 10, true, "more than ten part commands")
    local rows = 0
    for line in T.screen(100, 30):gmatch("[^\n]+") do
      if line:find("Toggle mute", 1, true) or line:find("Toggle solo", 1, true) or line:find("part%.") then
        rows = rows + 1
      end
    end
    eq(rows <= 11, true, "no more than ten rows of candidates and the prompt: " .. rows)
    paw.keymap.feed("<Tab><Tab><S-Tab>")
    eq(prompt().match, 1, "Tab twice, Shift-Tab once")
    paw.keymap.feed("<Esc>")
  end
)

test("arguments complete as the command says, and Tab then Enter runs the command", function()
  start()
  paw.add_part({ name = "Lead Guitar" })
  paw.add_part({ name = "Reverb" })
  local t = paw.add_part({ name = "Vox" })
  paw.cursor.set_part(t)
  paw.command("zz_raw", function() end, { raw = true, complete = "parts" })
  T.write_file(T.scratch .. "/flowfile.wav", "")
  local cases = {
    { "send Rev", "send Reverb", "a part for send" },
    { "send Lead", 'send "Lead Guitar"', "a part name with a space is quoted" },
    { "zz_raw Lead", "zz_raw Lead Guitar", "a command that takes its text whole needs no quotes" },
    { "send Reverb ", nil, "the level after the part is not completed" },
    { "device.add dela", "device.add delay", "a device kind" },
    { "set zoo", "set zoom", "an option" },
    { "view.toggle mix", "view.toggle mixer", "a view" },
    { "open " .. T.scratch .. "/flowf", "open " .. T.scratch .. "/flowfile.wav", "a file" },
  }
  for _, case in ipairs(cases) do
    local list = paw.commands.complete(case[1])
    eq(list[1] and list[1].text, case[2], case[3])
  end
  local found
  for _, c in ipairs(paw.commands.complete("import " .. T.scratch:match("^(.*/)"))) do
    if c.label:match("/$") then found = true end
  end
  eq(found, true, "directories end in /")
  paw.keymap.feed(":send Rev<Tab><CR>")
  eq(#t:get().sends, 1, "Tab then Enter runs it")
end)

test(":set shows, sets and flips options", function()
  start()
  local zoom = paw.opt.zoom
  paw.keymap.feed(":set zoom 7<CR>")
  eq(paw.opt.zoom, 7, "set name value")
  paw.cmd("set", { zoom = 3 })
  eq(paw.opt.zoom, 3, "set name=value")
  local follow = paw.opt.follow
  paw.keymap.feed(":set follow!<CR>")
  eq(paw.opt.follow, not follow, "! flips")
  paw.opt.follow, paw.opt.zoom = follow, zoom
end)

-- Exact values ----------------------------------------------------------------

test("grv and grp take a typed value in its unit, or a step from the one there is", function()
  start()
  local t = paw.add_part({ name = "Vox", volume = -8 })
  paw.cursor.set_part(t)
  for _, case in ipairs({
    { "grv-6.5", "volume", -6.5, "-6.5 is -6.5 dB, as a musician reads it" },
    { "grv=-6", "volume", -6, "=-6 sets it too" },
    { "grv+=2", "volume", -4, "+=2 steps up" },
    { "grv+2", "volume", 2, "+2 is +2 dB" },
    { "grv3 dB", "volume", 3, "a plain number, with its unit" },
    { "grvloud", "volume", 3, "text that is not a value changes nothing" },
    { "grp+=50", "pan", 0.5, "+=50 steps right" },
    { "grp-20", "pan", -0.2, "-20 is 20% left" },
    { "grpC", "pan", 0, "C is the centre" },
  }) do
    T.keys(case[1] .. "<CR>")
    T.near(t[case[2]], case[3], 1e-9, case[1] .. ": " .. case[4])
  end
end)

test("c and = in the device panel ask for the parameter's value in its unit", function()
  start()
  local t = paw.add_part({ name = "S" })
  t:add_device("synth")
  paw.cursor.set_part(t)
  paw.ui.focus("inspector")
  local panel = paw.ui.views:get("inspector")
  local cutoff
  for i, row in ipairs(panel:rows()) do
    if row.param and row.param.key == "cutoff" then
      panel.row, cutoff = i, row
    end
  end
  T.keys("c800<CR>")
  eq(api.device_get(cutoff.device.id).params.cutoff, 800, "cutoff 800 Hz")
  T.keys("c+=200<CR>")
  eq(api.device_get(cutoff.device.id).params.cutoff, 1000, "+=200 steps")
  for i, row in ipairs(panel:rows()) do
    if row.param and #row.param.choices > 0 then
      panel.row, cutoff = i, row
    end
  end
  if cutoff.param.choices[2] then
    T.keys("c" .. cutoff.param.choices[2] .. "<CR>")
    eq(api.device_get(cutoff.device.id).params[cutoff.param.key], 1, "a choice by its name")
  end
  paw.ui.hide("devices")
  paw.ui.focus("arrange")
end)

test("a number below the range of its row stays in the unit of the row", function()
  start()
  local d = paw.add_part({ name = "S" }):add_device("reverb")
  local read = require("paw.defaults.common").param_reader(d.id, api.device_param(d.id, "decay"), "ms")
  local value, why = read("5")
  eq({ value, why }, { 0.005, nil }, "5 on a row of ms is 5 ms, not 5 s")
end)

-- Sizes -----------------------------------------------------------------------

test("Ctrl-w < > + change the sizes of the panels, which are options", function()
  start()
  local hw, dw = paw.opt.header_width, paw.opt.devices_width
  paw.opt.header_width = 24
  paw.keymap.feed("<C-w>>")
  eq(paw.opt.header_width, 26, "the header in the arrange view")
  paw.ui.focus("devices")
  paw.keymap.feed("<C-w><lt>")
  eq(paw.opt.devices_width, dw - 2, "the device panel")
  local rects = paw.ui.arrange(120, 30)
  local width
  for _, r in ipairs(rects) do
    if r.name == "devices" then width = r.w end
  end
  eq(width, dw - 2, "and it is drawn so")
  paw.opt.devices_width = 50
  for _, r in ipairs(paw.ui.arrange(120, 30)) do
    if r.name == "devices" then width = r.w end
  end
  eq(width, 50, "setting the option sets the size")
  paw.ui.focus("mixer")
  paw.keymap.feed("<C-w>+")
  eq(paw.opt.mixer_height, 13, "a panel below grows taller")
  paw.opt.header_width, paw.opt.devices_width, paw.opt.mixer_height = hw, dw, 12
  paw.ui.hide("mixer")
  paw.ui.hide("devices")
  paw.ui.focus("arrange")
end)

-- Undo steps with names ---------------------------------------------------------

local function current_label()
  local current = api.undo_current()
  for _, s in ipairs(api.undo_tree().states) do
    if s.id == current then return s.label end
  end
end

test("an undo step is named by the key, the command or the choice that made it, and u and Ctrl-r say it", function()
  start()
  local t = paw.add_part({ name = "Lead" })
  t:add_clip({ start = 0, length = 4, name = "c" })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  api.undo_checkpoint()
  --- Each row: the keys, the label of the step, what `u` and `Ctrl-r` say
  --- (the label that the action gave, else the words of the change), and
  --- what the row shows.
  local cases = {
    { "x", "delete the clip c", "delete the clip c", "the clip that the key deletes" },
    { "dw", "Delete", "removed the clip c (0 notes)", "an operator's step is named by what it changed" },
    { "grv-1<CR>", "Set Lead volume", "Lead volume -1.0 dB (was 0.0 dB)", "a value typed at a prompt" },
    {
      "asynth<CR>",
      "add Synth to Lead",
      "add Synth to Lead",
      "a device chosen in the picker names the device and the part",
    },
    { "grCteal<CR>", "color of Lead", "color of Lead", "grC names the part" },
    { "M", "Mute the part", "Lead muted", "a key with no prompt" },
  }
  for _, case in ipairs(cases) do
    T.input(case[1])
    api.undo_checkpoint()
    eq(current_label(), case[2], case[4])
    T.input("u")
    eq(paw.ui.message and paw.ui.message.text, "undid " .. case[3], "u says what it undid: " .. case[4])
    T.input("<C-r>")
    eq(paw.ui.message and paw.ui.message.text, "redid " .. case[3], "Ctrl-r says what it redid: " .. case[4])
    T.input("u")
  end
  paw.cmd("part.volume", { -3 })
  api.undo_checkpoint()
  eq(current_label(), "Lead volume -3.0 dB", "a command that sets a value names the part and the new value")
end)

-- After an error ----------------------------------------------------------------

test("after an error the key line says how to read it, until it is read", function()
  start()
  paw.notify("something broke\nwith details", "error")
  local last = T.screen(120, 30):match("([^\n]*)$")
  T.contains(last, "something broke", "the error itself")
  T.contains(last, "<Space>fl or :messages shows it all", "and how to see it whole")
  paw.ui.message = nil
  last = T.screen(120, 30):match("([^\n]*)$")
  T.contains(last, "<Space>fl last error", "once it has gone, the key line still says so")
  paw.cmd("messages")
  local text = T.screen(120, 30)
  paw.ui.close()
  T.contains(text, "with details", ":messages shows the whole of it, newest at the bottom")
  paw.ui.message = nil
  last = T.screen(120, 30):match("([^\n]*)$")
  lacks(last, "last error", "read, it is no longer mentioned")
end)

-- Automation lanes as rows ------------------------------------------------------

local function lane_setup()
  start()
  paw.lanes.open(1, false)
  for _, id in ipairs(api.part_list()) do
    paw.lanes.open(id, false)
  end
  local t = paw.add_part({ name = "Lead", volume = -6 })
  t:add_device("synth")
  local other = paw.add_part({ name = "Other" })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  paw.opt.grid = 1
  return t, other
end

test(
  "Space al chooses what to automate and shows its lane as a row under the part, drawn at 80 columns without spilling",
  function()
    local t = lane_setup()
    paw.keymap.feed("<leader>al")
    local state = pick.state()
    eq(state and state.title, "Automate on Lead", "the lane picker")
    local text = table.concat(state.matches, "\n")
    T.contains(text, "Volume", "volume")
    T.contains(text, "Pan", "pan")
    T.contains(text, "Synth › cutoff", "a device's parameter")
    paw.keymap.feed("cutoff<CR>")
    local lane = paw.cursor.lane_id()
    eq(lane ~= nil, true, "the cursor is on the new lane's row")
    eq(api.lane_get(lane).param, "cutoff", "a cutoff lane")
    eq(paw.lanes.is_open(t), true, "the part's lanes are open")
    local rows = paw.groups.rows({ lanes = true })
    eq(#rows, 3, "two parts and one lane row")
    eq(rows[2].lane, lane, "the lane is a row under its part")
    eq(paw.cursor.line(), 2, "the cursor's row among them")
    eq(paw.cursor.row(), 1, "and its part's row among parts")
    local text2 = T.screen(120, 30)
    T.contains(text2, "↳ Synth › cutoff", "the lane header names the parameter")
    T.contains(text2, "read", "and says the lane is read")
    local t = lane_setup()
    t:automate("volume"):set_points({ { 0, -20 }, { 4, 0 } })
    paw.lanes.open(t)
    local text = T.screen(80, 24)
    T.contains(text, "↳ Volume", "the lane row")
    for line in text:gmatch("[^\n]+") do
      eq(api.str_width(line) <= 80, true, "a line fits: " .. line)
    end
  end
)

test(
  "on a lane row A adds a point at the curve's value, + - c change it, x removes it, and a selection moves points together",
  function()
    local t = lane_setup()
    local lane = t:automate("volume")
    paw.lanes.open(t)
    paw.cursor.set_part(t.id, lane.id)
    T.keys("A")
    eq(T.points_text(lane.id), "0:-6", "the part's volume, with no points yet")
    T.keys("4lA")
    eq(T.points_text(lane.id), "0:-6 4:-6", "the curve's value there")
    T.keys("+")
    eq(T.points_text(lane.id), "0:-6 4:-5", "+ raises the point under the cursor a dB")
    T.keys("3-")
    eq(T.points_text(lane.id), "0:-6 4:-8", "a count")
    T.keys("c=-20<CR>")
    eq(T.points_text(lane.id), "0:-6 4:-20", "c takes a typed value")
    T.keys("b")
    eq(paw.cursor.beat, 0, "b goes to the previous point")
    T.keys("w")
    eq(paw.cursor.beat, 4, "w to the next")
    T.keys("x")
    eq(T.points_text(lane.id), "0:-6", "x removes the point")
    eq(#t:clips(), 0, "and no clip was touched")
    T.keys("<leader>at")
    eq(api.lane_get(lane.id).enabled, false, "Space at bypasses the lane the cursor is on")
    T.contains(T.screen(120, 30), "bypass", "the header says so")
    local t = lane_setup()
    local lane = t:automate("volume")
    lane:set_points({ { 0, -6 }, { 1, -3 }, { 2, 0 }, { 6, -10 } })
    api.undo_checkpoint()
    paw.lanes.open(t)
    paw.cursor.set_part(t.id, lane.id)
    T.keys("vllx")
    eq(T.points_text(lane.id), "6:-10", "x removes the points in the stretch selected, the cursor's beat included")
    paw.undo()
    paw.cursor.set_part(t.id, lane.id)
    paw.cursor.set_beat(0)
    T.keys("vllL")
    eq(T.points_text(lane.id), "1:-6 2:-3 3:0 6:-10", "L moves the three points of the stretch a grid step later")
  end
)

test("j and k walk lane rows; Space aa opens and closes them", function()
  local t, other = lane_setup()
  local lane = t:automate("volume")
  t:automate("pan")
  T.keys("<leader>aa")
  eq(paw.lanes.is_open(t), true, "Space aa opens them")
  T.keys("j")
  eq(paw.cursor.lane_id(), lane.id, "j goes onto the first lane")
  T.keys("jj")
  eq(paw.cursor.part_id(), other.id, "and past the lanes to the next part")
  eq(paw.cursor.lane_id(), nil, "on the part itself")
  T.keys("k")
  eq(paw.cursor.lane_id() ~= nil, true, "k comes back onto a lane")
  paw.cursor.set_part(t)
  T.keys("<leader>aa")
  eq(paw.lanes.is_open(t), false, "Space aa again closes them")
  eq(#paw.groups.rows({ lanes = true }), 2, "only the parts are rows")
end)

-- Fades ------------------------------------------------------------

test("Space cf asks for the clip's fades", function()
  start()
  local t = paw.add_part({ name = "Audio" })
  local clip = t:add_clip({ start = 0, file = "tests/fixtures/tone-mono-8k.wav" })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  clip.length = 4
  T.keys("<leader>cf1 0.5<CR>")
  eq(clip.fade_in .. "/" .. clip.fade_out, "1/0.5", "in and out")
  T.keys("<leader>cf0.25<CR>")
  eq(clip.fade_in .. "/" .. clip.fade_out, "0.25/0.25", "one length for both")
end)

-- A time limit on runaway Lua ---------------------------------------------------

--- An endless loop, as an extension's code is.
local function endless()
  return paw.limit.untrusted(loadstring("return function() local x = 0 while true do x = x + 1 end end")())
end

local function last_error()
  for i = #paw.ui.messages(), 1, -1 do
    if paw.ui.messages()[i].level == "error" then return paw.ui.messages()[i].text end
  end
  return ""
end

test("a key, a command and a timer that never return are stopped with an error that names them", function()
  start()
  local limit = paw.opt.lua_limit
  paw.opt.lua_limit = 100
  T.after(function() paw.opt.lua_limit = limit end)
  T.expect_error("the key gZ %(zz runaway%) ran for more than")
  T.expect_error("the command `zz_forever` ran for more than")
  T.expect_error("a timer ran for more than")
  paw.keymap.set("gZ", endless(), { view = "arrange", desc = "zz runaway" })
  T.after(function() paw.keymap.del("gZ", { view = "arrange" }) end)
  T.input("gZ")
  T.contains(last_error(), "the key gZ (zz runaway) ran for more than 0.1 s", "the error names the key")
  T.input("j")
  eq(paw.keymap.mode, "n", "keys work again afterwards")
  paw.command("zz_forever", endless(), { desc = "never ends" })
  paw.defer(function() paw.commands.run("zz_forever") end)
  T.settle()
  T.contains(last_error(), "the command `zz_forever` ran for more than", "a command")
  paw.defer(endless())
  T.settle()
  T.contains(last_error(), "a timer ran for more than", "a timer")
  T.read_errors()
end)

test("work of the kernel inside a callback takes none of its time limit", function()
  start()
  local part = paw.add_part({ name = "Long" })
  part:add_clip({ start = 0, length = 128, name = "long" }):add_note({ pitch = 60, start = 0, length = 128 })
  for _, kind in ipairs({ "synth", "chorus", "delay" }) do
    api.device_add(part.id, kind)
  end
  T.settle()
  T.after(api.transport_stop)
  api.transport_play()
  local cases = {
    {
      "a measure of 128 beats of the mix, a job that the callback waits for",
      function() return api.measure({ start = 0, ["end"] = 128 }) end,
    },
    {
      "4000 blocks of the engine in the turns that the callback asks for",
      function() return api.wait_blocks(4000) end,
    },
    {
      "160 timers of Lua work in the turns that the callback asks for, each with a limit of its own",
      function()
        local ran = 0
        for i = 1, 160 do
          paw.defer(function()
            local sum = 0
            for n = 1, 20000 do
              sum = sum + #tostring(n)
            end
            ran = ran + (sum > 0 and 1 or 0)
          end, i)
        end
        T.advance(200)
        return ran == 160 or nil
      end,
    },
  }
  for _, case in ipairs(cases) do
    local grant
    paw.defer(function()
      local deadline = api.limit_deadline()
      local done = case[2]()
      grant = api.limit_deadline() - deadline
      eq(done ~= nil, true, case[1] .. " runs to its end")
    end)
    T.settle()
    eq(grant > 0, true, case[1] .. ": the deadline moved on")
  end
end)

test("the limit reaches into compiled code, so extensions are compiled", function()
  eq(api.limit_async, true, "this build's LuaJIT looks for hooks in compiled loops")
  local hot =
    paw.limit.untrusted(loadstring("return function(n) local x = 0 for i = 1, n do x = x + i end return x end")())
  local traces = 0
  local function count() traces = traces + 1 end
  jit.attach(count, "trace")
  hot(100000)
  jit.attach(count)
  eq(traces > 0, true, "a loop in untrusted code was compiled")
end)

--- Make `n` short-lived tables and strings. Gives the largest heap in kB
--- seen while it ran.
local function make_garbage(n)
  local ring, peak = {}, 0
  for i = 1, n do
    ring[i % 512] = { i, tostring(i) }
    if i % 4096 == 0 then peak = math.max(peak, collectgarbage("count")) end
  end
  return peak, #ring
end

--- Map `gZ` in the arrange view to `fn` until the test ends.
local function map_gz(fn, desc)
  paw.keymap.set("gZ", fn, { view = "arrange", desc = desc })
  T.after(function() paw.keymap.del("gZ", { view = "arrange" }) end)
end

test("a script and a key that make ten times the heap in garbage keep the heap near what is live", function()
  start({ opts = { lua_limit = 600000 } })
  T.settle()
  collectgarbage("collect")
  local live = collectgarbage("count")
  local peaks = { make_garbage(4000000) }
  map_gz(function() peaks[2] = make_garbage(4000000) end, "zz garbage")
  T.input("gZ")
  local peak = math.max(peaks[1], peaks[2])
  eq(
    peak < 3 * live + 8192,
    true,
    string.format("the heap at its peak, %d kB, is under three times the %d kB that is live", peak, live)
  )
end)

test("a turn over the soft size shrinks the heap in slices, once for data that stays live", function()
  start({ opts = { lua_limit = 600000 } })
  T.settle()
  local collector = require("paw.collector")
  local soft, kept = collector.soft_kb, collector.kept_kb
  T.after(function()
    collector.soft_kb, collector.kept_kb = soft, kept
  end)
  collectgarbage("collect")
  collector.soft_kb, collector.kept_kb = collectgarbage("count") + 4096, 0
  map_gz(function() make_garbage(4000000) end, "zz garbage")
  local shrinks = collector.shrinks
  T.input("gZ")
  T.advance_until(function() return collector.shrinks > shrinks end, "the collector shrinks the heap", 60000)
  eq(collectgarbage("count") <= collector.soft_kb, true, "the heap after the slices is under the soft size")
  collector.soft_kb = collectgarbage("count") / 2
  shrinks = collector.shrinks
  T.input("jjj")
  T.advance(1000)
  eq(collector.shrinks, shrinks, "live data over the soft size starts no slices after each turn")
end)

--- The pause and the step multiplier of the collector now.
local function pace()
  local pause = collectgarbage("setpause", 200)
  collectgarbage("setpause", pause)
  local stepmul = collectgarbage("setstepmul", 200)
  collectgarbage("setstepmul", stepmul)
  return { pause, stepmul }
end

test("the collector takes a faster pace from a turn over the soft size to a turn under half of it", function()
  start()
  local collector = require("paw.collector")
  local soft, kept = collector.soft_kb, collector.kept_kb
  T.after(function()
    collector.soft_kb, collector.kept_kb = soft, kept
    collector.turn()
  end)
  collectgarbage("collect")
  local heap = collectgarbage("count")
  local rows = {
    { 0.5, { 100, 400 }, "a heap over the soft size" },
    { 1.5, { 100, 400 }, "a heap between half the soft size and the soft size" },
    { 4, { 200, 200 }, "a heap under half the soft size" },
  }
  for _, row in ipairs(rows) do
    collector.soft_kb, collector.kept_kb = heap * row[1], heap
    T.input("j")
    eq(pace(), row[2], row[3])
  end
end)

test("a key that stops or slows the collector is refused, and the collector runs on", function()
  start()
  T.expect_error("paw keeps the")
  local cases = {
    { "stop", nil, "paw keeps the Lua collector running" },
    { "setpause", 1000, "paw keeps the pause of the Lua collector at 400 or less" },
    { "setstepmul", 10, "paw keeps the step multiplier of the Lua collector at 100 or more" },
  }
  for _, case in ipairs(cases) do
    map_gz(function() collectgarbage(case[1], case[2]) end, "zz " .. case[1])
    T.input("gZ")
    T.contains(last_error(), case[3], case[1] .. " " .. tostring(case[2]) .. " is refused")
    eq(collectgarbage("isrunning"), true, "the collector runs after " .. case[1])
  end
  eq(collectgarbage("setpause", 400) <= 400, true, "a pause of 400 is let through")
  collectgarbage("setpause", 200)
  T.read_errors()
end)

test("a measurement of what Lua allocates that fails leaves the collector running", function()
  start()
  local collector = require("paw.collector")
  local rows = {
    { function() error("the code fails") end, "the code fails", "the error of the code" },
    {
      function()
        collector.measure(function() end)
      end,
      "a measurement of the Lua heap is open",
      "a measure inside a measure",
    },
  }
  for _, row in ipairs(rows) do
    T.fails(function() collector.measure(row[1]) end, row[2], row[3])
    eq(collectgarbage("isrunning"), true, "the collector runs after " .. row[3])
  end
end)

test("the end of a turn ends a measurement of what Lua allocates that grew past its hold", function()
  start()
  local collector = require("paw.collector")
  local hold = collector.hold_kb
  T.after(function() collector.hold_kb = hold end)
  collector.hold_kb = 1024
  local kb = collector.measure(function()
    make_garbage(100000)
    api.step()
  end)
  eq(kb, nil, "the end of the turn inside it ended the measurement")
  eq(collectgarbage("isrunning"), true, "the collector runs after the turn")
  local messages = paw.ui.messages()
  T.contains(messages[#messages].text, "a measurement of the Lua heap grew by 1 MB and ended", "the warning")
end)

-- The cap of the Lua heap -------------------------------------------------------

local MiB = 1024 * 1024
--- Live data of a test, which its end lets go.
local held = {}

--- Cap the Lua heap at twice what is live now and 12 MiB (about 34 MiB),
--- so that the garbage of a few keys and a save stays under it. Gives the
--- cap in MiB.
local function cap_heap()
  collectgarbage("collect")
  paw.opt.lua_memory = math.ceil(2 * collectgarbage("count") / 1024) + 12
  return paw.opt.lua_memory
end

--- Give the cap of the Lua heap and the time limit back when the test
--- ends.
local function uncap_heap_after()
  local cap, limit = paw.opt.lua_memory, paw.opt.lua_limit
  T.after(function()
    held.data = nil
    collectgarbage("collect")
    paw.opt.lua_memory, paw.opt.lua_limit = cap, limit
  end)
end

--- Fill the Lua heap with live data as large as the cap: it is full.
local function fill_heap() held.data = string.rep("x", cap_heap() * MiB) end

--- The message of a full Lua heap.
local FULL = "the Lua heap is full"

--- Whether a message of the list has `text`.
local function said(text)
  for _, message in ipairs(paw.ui.messages()) do
    if message.text:find(text, 1, true) then return true end
  end
  return false
end

--- How many messages say that the Lua heap is full, and whether the
--- command row shows one now.
local function said_full()
  local said = 0
  for _, message in ipairs(paw.ui.messages()) do
    if message.text:find(FULL, 1, true) then said = said + 1 end
  end
  local shown = api.message_shown()
  return said, shown ~= nil and shown.text:find(FULL, 1, true) ~= nil
end

test("a key that takes the Lua heap past its cap is stopped, and then j moves and :w saves", function()
  start({ parts = { { name = "A" }, { name = "B" } } })
  uncap_heap_after()
  T.expect_error("took the Lua heap past")
  local rows = {
    {
      "a loop that keeps what it makes",
      function()
        local keep = {}
        for i = 1, 65536 do
          keep[i] = string.rep("x", 2048) .. i
        end
        return #keep
      end,
    },
    {
      "one call of C that makes a string as large as the cap",
      function() return #string.rep("x", paw.opt.lua_memory * MiB) end,
    },
  }
  for _, limit in ipairs({ paw.opt.lua_limit, 0 }) do
    paw.opt.lua_limit = limit
    for _, row in ipairs(rows) do
      local name = row[1] .. ", lua_limit " .. limit
      local cap = cap_heap()
      local made
      map_gz(function() made = row[2]() end, "zz hungry")
      paw.cursor.set_part(paw.parts()[1])
      local live = api.lua_heap()
      T.input("gZ")
      eq(
        api.lua_heap() < live + 4 * MiB,
        true,
        name .. ": the frame after the stop has the room that the cap gave the key"
      )
      eq(made, nil, name .. ": the code after the allocation does not run")
      T.contains(
        last_error(),
        "the key gZ (zz hungry) took the Lua heap past " .. cap .. " MiB, and was stopped",
        name .. ": the error names the key and the cap"
      )
      eq(api.limit_deadline(), nil, name .. ": no deadline stays")
      T.input("j")
      eq(paw.cursor.index(), 2, name .. ": j moves")
    end
    local path = T.scratch .. "/heap-cap-" .. limit
    T.input(":w " .. path .. "<CR>")
    eq(api.project_get().path, path .. "/project.toml", "lua_limit " .. limit .. ": then :w saves")
  end
  eq(said_full(), 0, "garbage is not live data: the heap is not full")
  T.read_errors()
end)

test("two stops at the cap in one key leave no deadline, and the next key says the heap is full", function()
  start({ parts = { { name = "A" }, { name = "B" } } })
  uncap_heap_after()
  map_gz(function()
    held.data = {}
    for _ = 1, 2 do
      pcall(function()
        while true do
          held.data[#held.data + 1] = string.rep("x", MiB) .. #held.data
        end
      end)
    end
  end, "zz greedy")
  for _, limit in ipairs({ 2000, 0 }) do
    paw.opt.lua_limit = limit
    local name = "lua_limit " .. limit
    cap_heap()
    paw.cursor.set_part(paw.parts()[1])
    T.input("gZ")
    eq(said("the key gZ (zz greedy) took the Lua heap past"), true, name .. ": the first stop names the key")
    eq(api.limit_deadline(), nil, name .. ": no deadline stays")
    api.message_clear()
    T.input("j")
    eq(paw.cursor.index(), 1, name .. ": j does not run")
    eq(select(2, said_full()), true, name .. ": the command row says that the heap is full")
    held.data = nil
    collectgarbage("collect")
  end
end)

test("a heap that passed its cap outside a callback stops the next callback before it runs", function()
  start()
  uncap_heap_after()
  fill_heap()
  local ran = false
  paw.defer(function() ran = true end)
  T.settle()
  eq(ran, false, "the callback does not run")
  eq(said_full(), 1, "paw says that the heap is full")
end)

test("a full Lua heap: the screen runs no Lua, :w saves, and each other key says so again", function()
  start({ parts = { { name = "A" }, { name = "B" } } })
  uncap_heap_after()
  paw.cursor.set_part(paw.parts()[1])
  fill_heap()
  local before = api.kernel_calls()
  T.input("j")
  eq(paw.cursor.index(), 1, "j does not run")
  api.message_clear()
  T.input("j")
  eq(select(2, said_full()), true, "the command row says again that the heap is full")
  eq(said_full(), 1, "one message in the list")
  local path = T.scratch .. "/heap-full"
  local cycles = paw.limit.cycles
  T.input(":w " .. path .. "<CR>")
  eq(api.project_get().path, path .. "/project.toml", ":w saves")
  eq(paw.limit.cycles - cycles, #(":w " .. path) + 1, "one full cycle of the collector for each key")
  local calls = api.kernel_calls()
  eq(
    { calls.render - before.render, calls.render_live - before.render_live, calls.status - before.status },
    { 0, 0, 0 },
    "no frame and no status component runs Lua"
  )
  held.data = nil
  collectgarbage("collect")
  T.input("j")
  eq(paw.cursor.index(), 2, "with the data gone, j moves")
end)

test("a full Lua heap: the timers of a view do not show the message again, and :w keeps its message", function()
  start()
  uncap_heap_after()
  T.input(":files " .. T.scratch .. "<CR>")
  T.after(function() paw.ui.close() end)
  fill_heap()
  T.input(":w " .. T.scratch .. "/heap-files<CR>")
  local said = said_full()
  T.advance(1000)
  T.contains(api.message_shown().text, "saved", "the message of :w stays while the timers of the view tick")
  eq(said_full(), said, "and no message of a full heap comes")
end)

test("a full Lua heap: a key that :step.learn waits for is refused with the message, and :w saves", function()
  start()
  uncap_heap_after()
  paw.step.learn(paw.step.actions()[1])
  fill_heap()
  api.message_clear()
  T.input("x")
  eq(
    paw.step.learning ~= nil and select(2, said_full()),
    true,
    "the key is refused, and the row says that the heap is full"
  )
  T.input(":")
  eq(paw.step.learning, nil, ":step.learn ends at :")
  local path = T.scratch .. "/heap-learn"
  T.input("w " .. path .. "<CR>")
  eq(api.project_get().path, path .. "/project.toml", ":w saves")
end)

test("a full Lua heap: : closes an open menu, and :w saves", function()
  start()
  uncap_heap_after()
  require("paw.menu").open({ { label = "zz", run = function() end } })
  fill_heap()
  T.input(":")
  eq(paw.ui.menu_open(), false, "the menu closes at :")
  local path = T.scratch .. "/heap-menu"
  T.input("w " .. path .. "<CR>")
  eq(api.project_get().path, path .. "/project.toml", ":w saves")
end)

test("a full Lua heap: a paste outside the command line says so, and a paste goes into it", function()
  start()
  uncap_heap_after()
  fill_heap()
  T.input("j")
  api.message_clear()
  T.input({ { kind = "paste", text = "zz" } })
  eq(select(2, said_full()), true, "the row says that the heap is full")
  local path = T.scratch .. "/heap-paste"
  T.input({ ":w ", { kind = "paste", text = path }, "<CR>" })
  eq(api.project_get().path, path .. "/project.toml", ":w saves the pasted path")
end)

--- The keys of `paw.timers.waiting` that wait for a tick of the scene.
local function scene_ticks()
  local keys = {}
  for key, fn in pairs(paw.timers.waiting:entries()) do
    if debug.getinfo(fn, "S").source:find("paw/scene", 1, true) then keys[#keys + 1] = key end
  end
  return keys
end

test("a timer that a full Lua heap refuses waits, and the scene ticks again under the cap", function()
  start()
  uncap_heap_after()
  api.ui_listening(true)
  T.after(function() api.ui_listening(false) end)
  paw.remote.methods["scene.watch"](77, { cell = { 8, 16 } })
  T.after(function() paw.remote.methods["scene.unwatch"](77) end)
  local first = scene_ticks()
  eq(#first, 1, "the scene waits for its tick")
  fill_heap()
  T.settle()
  T.advance(3000)
  eq(scene_ticks(), first, "the tick waits while the heap is full")
  held.data = nil
  collectgarbage("collect")
  T.settle()
  local next = scene_ticks()
  eq(#next == 1 and next[1] ~= first[1], true, "the scene ticks at once, and waits for its next tick")
end)

--- Each row: where the cursor is (`@` the arrange view, a pitch the piano
--- roll), the keys, and what `u` says after them. A row with `notes` has
--- them in place of the three notes of the clip.
for _, case in ipairs({
  { at = "@0", keys = "12+", said = "moved 3 notes of riff up 12 semitones" },
  { at = "@0", keys = "}", said = "velocity of 3 notes of riff +10" },
  { at = "62@1", keys = "+", said = "moved 1 note of riff up 1 semitone" },
  { at = "62@1", keys = "x", said = "removed 1 note of riff" },
  { at = "60@0", notes = " 60 0.1+1\n 62 1.2+0.5\n", keys = "=ie", said = "Snap notes to the grid" },
}) do
  test(
    "u names the change of a key with its count and value, else the key: " .. case.keys .. " at " .. case.at,
    function()
      T.start()
      local notes = case.notes or " 60 0+1\n 62 1+1\n 64 2+1\n"
      T.fixture("part Bass\n clip riff 0+4\n" .. notes .. " cursor " .. case.at)
      api.undo_checkpoint()
      T.keys(case.keys)
      api.undo_checkpoint()
      T.keys("u")
      eq(paw.ui.message.text, "undid " .. case.said, case.keys .. " at " .. case.at)
    end
  )
end

for _, case in ipairs({
  { keys = "+", said = "Bass volume +1.0 dB", what = "+ says the new volume" },
  { keys = "3+", said = "Bass volume +3.0 dB", what = "a count adds that many dB" },
  { keys = "-", said = "Bass volume -1.0 dB", what = "- says the new volume" },
  { keys = "<C-a>", said = "Bass volume +1.0 dB", what = "Ctrl-a says the new volume" },
  { keys = "<C-x>", said = "Bass volume -1.0 dB", what = "Ctrl-x says the new volume" },
  { keys = "}", said = "Bass pan +0.10", what = "} says the new pan" },
  { keys = "2{", said = "Bass pan -0.20", what = "{ with a count says the new pan" },
  { keys = "Vj+", said = "2 parts volume up 1 dB", what = "+ on two parts says the change" },
  { keys = "Vj}", said = "2 parts pan right 0.1", what = "} on two parts says the change" },
}) do
  test("the value key says what it set, and u says the same words: " .. case.what, function()
    T.start({ parts = { { name = "Bass" }, { name = "Keys" } }, cursor = { part = 1, beat = 0 } })
    api.undo_checkpoint()
    T.input(case.keys)
    eq(paw.ui.message.text, case.said, case.what)
    if case.keys:find("V", 1, true) then T.input("<Esc>") end
    api.undo_checkpoint()
    T.input("u")
    eq(paw.ui.message.text, "undid " .. case.said, case.what .. ": u uses the same words")
  end)
end
