-- The time limit of Lua callbacks, on the processor clock of the kernel
-- thread, and their budget, on the wall clock: each test here is live (it
-- spins in Lua to pass a limit), and runs on the wall clock
-- (tests/suite.lua, "Time in the tests"). The other tests
-- of the limits are in tests/flow.lua.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local start = T.start

-- A time limit on runaway Lua ---------------------------------------------------

test("time spent waiting in the kernel does not count against a callback", function()
  start()
  local limit = paw.opt.lua_limit
  paw.opt.lua_limit = 150
  local before, reached = #paw.ui.messages(), false
  paw.defer(function()
    paw.api.wait(400)
    paw.api.sleep(400)
    -- Enough work afterwards for the clock to be looked at again.
    local x = 0
    for i = 1, 400000 do
      x = x + i % 3
    end
    paw.limit.unhurried(function()
      local till = paw.api.now() + 300
      while paw.api.now() < till do
      end
    end)
    for i = 1, 400000 do
      x = x + i % 3
    end
    reached = true
  end)
  T.settle()
  paw.opt.lua_limit = limit
  eq(reached, true, "the callback ran to its end")
  for i = before + 1, #paw.ui.messages() do
    eq(paw.ui.messages()[i].level ~= "error", true, "no error")
  end
end, { live = "it spins in Lua to pass a limit of time" })

--- The `stall:` warnings written since message `from`, only those of the
--- callback `name` when it is given: with a stall limit of 20 ms, a frame
--- of what moves that the machine paused is named too.
local function stalls_since(from, name)
  local out = {}
  for i = from + 1, #paw.ui.messages() do
    local text = paw.ui.messages()[i].text
    if text:match("^stall: ") and (not name or text:find("stall: " .. name, 1, true)) then
      out[#out + 1] = paw.ui.messages()[i]
    end
  end
  return out
end

test("a key that waits in the kernel past paw.opt.stall_ms is named once, until stall_ms is 0", function()
  start()
  paw.keymap.set("gS", function() paw.api.sleep(400) end, { view = "arrange", desc = "zz stall" })
  T.after(function() paw.keymap.del("gS", { view = "arrange" }) end)
  paw.opt.stall_ms = 20
  local before = #paw.ui.messages()
  T.input("gS")
  local stalls = stalls_since(before, "the key gS")
  local seen = {}
  for _, m in ipairs(stalls_since(before)) do
    seen[#seen + 1] = m.text
  end
  eq(#stalls, 1, "one warning for the key; all: " .. table.concat(seen, " || "))
  eq(stalls[1].level, "warn", "a warning")
  T.contains(stalls[1].text, "stall: the key gS (zz stall) waited ", "it names the key")
  T.contains(stalls[1].text, " s in paw.api.sleep and used no processor time", "it names the function of the kernel")
  paw.opt.stall_ms = 0
  before = #paw.ui.messages()
  T.input("gS")
  eq(#stalls_since(before), 0, "paw.opt.stall_ms = 0 turns the report off")
  T.read_errors()
end, { live = "a stall is a time on the wall" })

test(":lua asked for by hand gets far longer than a callback", function()
  start()
  local limit = paw.opt.lua_limit
  paw.opt.lua_limit = 100
  local before = #paw.ui.messages()
  paw.defer(
    function()
      paw.commands.run(
        "lua",
        { "(function() local t = paw.api.now() + 300 while paw.api.now() < t do end return 'done' end)()" }
      )
    end
  )
  T.settle()
  paw.opt.lua_limit = limit
  eq(paw.ui.messages()[#paw.ui.messages()].text, '"done"', "it ran to the end")
  for i = before + 1, #paw.ui.messages() do
    eq(paw.ui.messages()[i].level ~= "error", true, "no error")
  end
end, { live = "it spins in Lua to pass a limit of time" })

-- A budget for each callback, and long work in slices ---------------------------

--- Wait `ms` milliseconds without returning, as slow code does.
local function busy(ms)
  local till = api.now() + ms
  while api.now() < till do
  end
end

--- Whether the frame that the terminal was shown last holds `text`.
local function shows(text)
  for _, line in ipairs(api.ui_screen_snapshot().text) do
    if line:find(text, 1, true) then return true end
  end
  return false
end

--- Write a file with a format whose writer is `export`, from a timer, as
--- `:w` does with `paw.opt.lua_limit` 100 and `paw.opt.format_limit` 5000.
--- A whole frame is drawn first: the live paw draws none until it has
--- input, and the writer reads the frame shown last.
local function write_with(export)
  start()
  local limit, file_limit = paw.opt.lua_limit, paw.opt.format_limit
  paw.opt.lua_limit, paw.opt.format_limit = 100, 5000
  T.after(function()
    paw.opt.lua_limit, paw.opt.format_limit = limit, file_limit
    paw.formats.unregister("zz_slow")
  end)
  local path = T.scratch .. "/song.zzslow"
  paw.formats.register({ name = "zz_slow", extensions = { "zzslow" }, export = export })
  T.input({})
  paw.defer(function() paw.commands.exec("export! " .. path) end)
  T.settle()
  return path
end

test(
  "a file that the user writes in a format gets more time than a callback, with a line on the status row past the limit",
  function()
    local path = write_with(function(to)
      repeat
        busy(10)
      until shows("writing song.zzslow…")
      T.write_file(to, "song")
      return "wrote " .. to
    end)
    eq(paw.ui.message.text, "wrote " .. path, "the writer ran past lua_limit, and the status row said that it writes")
  end,
  { live = "it spins in Lua to pass a limit of time" }
)

test("a loop under a shorter limit inside a writer of a file is stopped by that limit", function()
  local stopped, shown
  write_with(function(to)
    local ok, err = pcall(paw.limit.within, 20, "a clip kind", function()
      while true do
        busy(10)
      end
    end)
    stopped, shown = not ok and tostring(err), shows("writing song.zzslow")
    T.write_file(to, "song")
    return "wrote " .. to
  end)
  eq(
    stopped and stopped:find("a clip kind ran for more than 0.02 s", 1, true) ~= nil,
    true,
    "the inner limit stopped it: " .. tostring(stopped)
  )
  eq(shown, false, "before the deadline of the write, which has the line")
end, { live = "it spins in Lua to pass a limit of time" })

test("a writer of a file that loops is stopped after paw.opt.format_limit", function()
  start()
  local limit, file_limit = paw.opt.lua_limit, paw.opt.format_limit
  paw.opt.lua_limit, paw.opt.format_limit = 100, 300
  T.after(function()
    paw.opt.lua_limit, paw.opt.format_limit = limit, file_limit
    paw.formats.unregister("zz_loop")
  end)
  local path = T.scratch .. "/song.zzloop"
  local spins = 0
  paw.formats.register({
    name = "zz_loop",
    extensions = { "zzloop" },
    export = function()
      while true do
        busy(10)
        spins = spins + 1
      end
    end,
  })
  paw.defer(function() paw.commands.run("export", { path }) end)
  T.settle()
  local said = paw.ui.message
  eq(said.level, "error", "the save failed: " .. said.text)
  eq(said.text:sub(1, #("could not write " .. path)), "could not write " .. path, "and the message names the file")
  eq(said.text:find("stopped", 1, true) ~= nil, true, "and says that paw stopped it: " .. said.text)
  eq(api.fs_exists(path), false, "no file is written")
  eq(spins >= 25, true, "it ran past lua_limit, to format_limit: " .. spins .. " spins of 10 ms")
end, { live = "it spins in Lua to pass a limit of time" })

--- The `slow:` warnings written since message `from` that match `part`
--- (on a loaded machine, other callbacks can be slow too).
local function slow_since(from, part)
  local out = {}
  for i = from + 1, #paw.ui.messages() do
    local m = paw.ui.messages()[i]
    if m.text:match("^slow: ") and m.text:find(part) then out[#out + 1] = m end
  end
  return out
end

local function with_budget(ms)
  local was = paw.opt.budget_ms
  paw.opt.budget_ms = ms
  T.after(function() paw.opt.budget_ms = was end)
end

test("a key over paw.opt.budget_ms is named once in :messages, with its time", function()
  start()
  with_budget(5)
  paw.keymap.set("gY", function() busy(20) end, { view = "arrange", desc = "zz slow key" })
  paw.keymap.set("gV", function() busy(1) end, { view = "arrange", desc = "zz quick key" })
  T.after(function()
    paw.keymap.del("gY", { view = "arrange" })
    paw.keymap.del("gV", { view = "arrange" })
  end)
  local before = #paw.ui.messages()
  paw.keymap.feed("gY")
  local slow = slow_since(before, "zz ")
  eq(#slow, 1, "one warning")
  eq(slow[1].level, "warn", "a warning")
  T.contains(slow[1].text, "slow: the key gY (zz slow key) ", "it names the keys")
  local ms = tonumber(slow[1].text:match(" (%d+) ms %(budget 5 ms%)$"))
  eq(ms ~= nil and ms >= 20, true, "it gives the time and the budget: " .. slow[1].text)
  paw.keymap.feed("gY")
  eq(#slow_since(before, "zz "), 1, "a second press writes nothing more")
  paw.opt.budget_ms = 60000
  paw.keymap.feed("gV")
  eq(#slow_since(before, "zz "), 1, "a key under the budget writes nothing")
  T.read_errors()
end, { live = "it spins in Lua to pass a limit of time" })

test("the budget names a slow timer and a slow event handler", function()
  start()
  with_budget(5)
  local id = paw.on("zz.slow_event", function() busy(20) end)
  T.after(function() paw.off(id) end)
  local before = #paw.ui.messages()
  paw.emit("zz.slow_event", {})
  paw.defer(function() busy(20) end)
  T.settle()
  local handler, timer = slow_since(before, "zz.slow_event"), slow_since(before, "live_limits.lua:")
  eq(#handler, 1, "one warning for the event handler")
  T.contains(handler[1].text, "slow: a handler of `zz.slow_event` ", "it names the event")
  eq(#timer, 1, "one warning for the timer")
  T.contains(timer[1].text, "slow: a timer (tests/live_limits.lua:", "named by where its function is")
  eq(#slow_since(before, "^slow: a timer %d"), 0, "and none for the call around it")
  T.read_errors()
end, { live = "it spins in Lua to pass a limit of time" })

test("a long job runs in slices of at most its time, and a key comes in between", function()
  start()
  local spent, slices, given = 0, 0, {}
  local seen
  paw.keymap.set("gV", function() seen = paw.slices.job("zz job").slices end, { view = "arrange", desc = "zz look" })
  T.after(function() paw.keymap.del("gV", { view = "arrange" }) end)
  paw.slices("zz job", function(ms)
    given[#given + 1] = ms
    spent, slices = spent + ms, slices + 1
    if slices == 2 then paw.defer(function() paw.keymap.feed("gV") end, 0) end
    return spent >= 50
  end)
  T.advance_until(function() return paw.slices.job("zz job") == nil end, "the job to end", 1000)
  for _, ms in ipairs(given) do
    eq(ms, 4, "each slice gets 4 ms")
  end
  eq(slices, 13, "50 ms of work in slices of 4 ms")
  eq(seen, 2, "the key ran between the second slice and the third")
  for _, job in ipairs(paw.slices.running()) do
    eq(job.name ~= "zz job", true, "the job is gone when it is over")
  end
end)
