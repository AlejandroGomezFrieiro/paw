local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local CLIENT = 77

--- Let the one-shot timers of the last change fire (a hint, a message, a
--- safety copy after `ms`, 10 seconds if not given), and give what still
--- waits for the clock.
local function after_rest(ms)
  T.advance(ms or 10000)
  return api.pending()
end

--- A frontend that watches the state and the scenes, as the window does.
--- Gives the count of its pushes, by name.
local function watching()
  local pushed = {}
  local push = api.rpc_push
  api.rpc_push = function(client, name, payload)
    if client ~= CLIENT then return push(client, name, payload) end
    pushed[name] = (pushed[name] or 0) + 1
    return true
  end
  T.after(function()
    paw.remote.methods["scene.unwatch"](CLIENT)
    paw.remote.methods["frontend.unwatch"](CLIENT)
    api.rpc_push = push
    require("paw.seats").enter(0)
  end)
  paw.remote.methods["frontend.watch"](CLIENT, { seat = "instance", interval = 33 })
  paw.remote.methods["scene.watch"](CLIENT, { cell = { 8, 16 }, live = true })
  paw.remote.methods["scene.area"](CLIENT, "1", 400, 300)
  require("paw.seats").enter(0)
  return pushed
end

local function song()
  return T.start({ parts = { { name = "A", clips = { { name = "a", start = 0, length = 4 } } }, { name = "B" } } })
end

test("an idle paw waits for no timer in each view", function()
  local names = {}
  for name in pairs(paw.ui.views:entries()) do
    names[#names + 1] = name
  end
  table.sort(names)
  T.after(function() paw.ui.float = nil end)
  local shown = 0
  for _, name in ipairs(names) do
    song()
    if not pcall(paw.ui.show, name) then pcall(paw.ui.open, name) end
    if pcall(api.ui_snapshot, 120, 40) then
      shown = shown + 1
      eq(after_rest().next_ms, nil, name .. ": nothing waits for the clock")
    end
    paw.ui.float = nil
  end
  eq(shown > 20, true, "the views were drawn: " .. shown)
end)

test("a safety copy waits only for a change that no copy holds", function()
  local was = paw.opt.autosave
  T.after(function() paw.opt.autosave = was end)
  local dir = T.scratch .. "/idle-copies"
  local old_dir = paw.autosave.dir
  paw.autosave.dir = dir
  T.after(function() paw.autosave.dir = old_dir end)
  song()
  paw.opt.autosave = 60
  eq(after_rest(61000).next_ms, nil, "the first copy is written: nothing waits")
  local copies = #api.read_dir(dir)
  eq(copies > 0, true, "the first safety copy was written")
  T.keys("dd")
  T.advance(59000)
  eq(#api.read_dir(dir), copies, "the change waits 60 seconds for its safety copy")
  eq(after_rest(2000).next_ms, nil, "the copy is written: nothing waits")
  eq(#api.read_dir(dir) > copies, true, "the copy of the change was written")
  copies = #api.read_dir(dir)
  paw.add_part({ name = "C" })
  T.advance(30000)
  paw.add_part({ name = "D" })
  T.advance(20000)
  paw.add_part({ name = "E" })
  T.advance(11000)
  eq(#api.read_dir(dir) > copies, true, "edits that go on do not put off the copy of the first")
  eq(after_rest().next_ms, nil, "that copy holds the edits after it: nothing waits")
end)

test("a frontend that watches is sent what moves only while something moves", function()
  song()
  local pushed = watching()
  eq(after_rest().next_ms, nil, "nothing moves: nothing waits")
  local rested = { pushed["scene.live"], pushed["frontend.state"] }
  after_rest()
  eq({ pushed["scene.live"], pushed["frontend.state"] }, rested, "nothing is pushed while nothing moves")
  T.after(paw.transport.stop)
  paw.transport.play()
  T.advance(200)
  eq((pushed["scene.live"] or 0) > (rested[1] or 0), true, "the song plays: the playhead moves in the frontend")
  paw.transport.stop()
  eq(after_rest().next_ms, nil, "the song stopped and the meters fell: nothing waits")
end)
