-- Plugins that load apart from the main loop, plugins that are not installed
-- or set offline, and an audio device that goes away and comes back.
local T = ...
local test, eq, fails, fresh, render = T.test, T.eq, T.fails, T.fresh, T.render
local api = paw.api

--- A plugin that runs in a helper process, or nil where there is none.
local function sandboxed_limiter()
  if os.getenv("PAW_PLUGIN_SANDBOX") == "0" then return nil end
  for _, format in ipairs({ "clap", "lv2", "vst3" }) do
    local kind = T.plugin_kind(format, "Limiter Stereo$")
    if kind then return kind end
  end
end

--- Run `fn` with plugins made apart, as the program does when it has a UI.
local function apart(fn)
  local was = api.load_apart(true)
  local ok, err = xpcall(fn, debug.traceback)
  api.load_apart(was)
  if not ok then error(err, 0) end
  return err
end

--- Make the plugin of a device that has not started to load hang while it
--- is made, until the session gives up on it: at once, as a test does not
--- wait for the limit of a real plugin.
local function hang_while_made(fx)
  api.device_call(fx.id, "sandbox.hang")
  api.device_call(fx.id, "sandbox.deadline", "1")
end

--- The saved state of every device in a project folder, by kind.
local function saved_states(path)
  local out = {}
  for _, part in ipairs(api.project_read(path).parts) do
    for _, device in ipairs(part.devices) do
      out[#out + 1] = device.state or false
    end
  end
  return out
end

--- A project with a limiter whose output is turned all the way down, saved;
--- returns its path, the kind, the parameter, and the state as saved.
local function saved_limiter(kind, name)
  fresh()
  local t = T.tone("tone", 2)
  local fx = t:add_device(kind)
  local gain
  for _, p in ipairs(fx:get().param_info) do
    if p.key == "output_gain" or p.key == "g_out" then gain = p end
  end
  fx:set(gain.key, gain.min)
  -- The plugin takes the value with its next block; its saved state after.
  -- A wait of schedule time does not run the plugin's blocks (they run on
  -- the wall clock): wait for a block of the device itself.
  T.next_block(1, fx.id)
  local path = paw.project.save(T.scratch .. "/" .. name)
  return path, gain, saved_states(path)[2]
end

test("a plugin added with loading apart is there at once and comes in when made", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  return apart(function()
    fresh()
    local t = T.tone("tone", 2)
    local ready = {}
    local handler = paw.on("device.ready", function(e) ready[#ready + 1] = e end)
    local fx = t:add_device(kind)
    -- Slow to make: the test holds it back, and the program does not wait for it.
    api.device_call(fx.id, "sandbox.hold")
    T.settle()
    eq(fx:get().status, "loading", "adding it returns while the plugin is made")
    paw.cursor.set_part(t)
    local devices = paw.frontend.state(-1).devices
    eq(devices[#devices].status, "loading", "and the frontend's state says so")
    eq(#ready, 0, "it is not ready while it is held")
    api.device_call(fx.id, "sandbox.release")
    T.until_(function() return #ready > 0 end, "the plugin to be made")
    paw.off(handler)
    eq(ready[1].id, fx.id, "device.ready names it")
    local d = fx:get()
    eq(d.status, "running", "running now")
    eq(#d.param_info > 10, true, "with its parameters")
  end)
end)

test("six plugins that load at the same time are all made", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  return apart(function()
    fresh()
    local t = paw.add_part()
    local list = {}
    for i = 1, 6 do
      list[i] = t:add_device(kind)
      api.device_call(list[i].id, "sandbox.hold")
    end
    T.settle()
    for i, fx in ipairs(list) do
      eq(fx:get().status, "loading", "plugin " .. i .. " loads while the others do")
    end
    for _, fx in ipairs(list) do
      api.device_call(fx.id, "sandbox.release")
    end
    T.until_(function()
      for _, fx in ipairs(list) do
        if fx:get().status ~= "running" then return false end
      end
      return true
    end, "the six plugins to be made")
  end)
end)

test("a plugin that hangs while it is made fails to load and keeps its saved state", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path, gain, state = saved_limiter(kind, "hang")
  eq(type(state), "string", "the plugin has a saved state")
  local with_plugin = render({ tail = 0.2 }).peak
  return apart(function()
    local stopped = {}
    local handler = paw.on("device.stopped", function(e) stopped[#stopped + 1] = e end)
    fresh()
    paw.project.load(path)
    local fx = paw.parts()[1]:devices()[2]
    hang_while_made(fx)
    eq(fx:get().status, "loading", "opening does not wait for the plugin")
    -- Saving now writes back what the file had, not an empty state.
    local during = paw.project.save(T.scratch .. "/hang-during")
    eq(saved_states(during)[2], state, "saved while loading: the state is kept")
    T.until_(function() return #stopped > 0 end, "the plugin that hangs to be given up on")
    paw.off(handler)
    eq(stopped[1].device, fx.id, "device.stopped names it")
    eq(stopped[1].loading, true, "while it was loading")
    eq(stopped[1].reason:find("did nothing for", 1, true) ~= nil, true, "and says why: " .. stopped[1].reason)
    eq(stopped[1].cause, { kind = "hung", step = "make" }, "the cause: it hung while it was made")
    local d = fx:get()
    eq({ d.status, d.missing, d.why }, { "failed", false, stopped[1].reason }, "the device failed and says why")
    local after = paw.project.save(T.scratch .. "/hang-after")
    eq(saved_states(after)[2], state, "saved when stopped: the state is kept")
    fails(function() render({ tail = 0.2 }) end, "Limiter Stereo on tone did not load", "a render stops without it")
    -- Once the plugin behaves, a restart brings it in with its state.
    fx:restart()
    eq(fx:get().status ~= "failed", true, "restarting starts it again")
    T.until_(function() return fx:get().status == "running" end, "the plugin to be made again")
    eq(fx.params[gain.key], gain.min, "with what the project had of it")
    eq(render({ tail = 0.2 }).peak, with_plugin, "a render has it in it again")
    eq(saved_states(paw.project.save(T.scratch .. "/hang-restarted"))[2] ~= nil, true, "it saves a state again")
  end)
end)

test("rendering waits for plugins that are still loading", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path = saved_limiter(kind, "render-wait")
  local quiet = render({ tail = 0.2 }).peak
  return apart(function()
    fresh()
    paw.project.load(path)
    local fx = paw.parts()[1]:devices()[2]
    -- Slow to make: held until the render starts.
    api.device_call(fx.id, "sandbox.hold")
    T.settle()
    eq(fx:get().status, "loading", "loading when the render starts")
    local done = {}
    local handler = paw.on("render.done", function(e) done[#done + 1] = e end)
    T.after(function() paw.off(handler) end)
    paw.render(T.scratch .. "/held.wav", { tail = 0.2, background = true })
    T.settle()
    local status = paw.render.status()
    eq(
      { status.stage, status.needs.met, status.needs.total },
      { "preparing", 0, 1 },
      "the render waits for its copy of the held plugin"
    )
    eq(#done, 0, "and plays nothing yet")
    api.device_call(fx.id, "sandbox.release")
    T.until_(function() return #done > 0 end, "the render to end")
    eq(done[1].peak <= quiet + 1e-6, true, "the render has the plugin in it")
  end)
end)

test("a render that waits for a plugin to load stops when it is cancelled, and the next one starts", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path = saved_limiter(kind, "render-stop")
  local kinds = {
    {
      "an export",
      function() paw.render(T.scratch .. "/stopped.wav", { tail = 0.2, background = true }) end,
      paw.render.cancel,
    },
    { "a freeze", function() T.keys("/tone<CR>:freeze<CR>") end, function() T.keys(":unfreeze<CR>") end },
  }
  return apart(function()
    for _, row in ipairs(kinds) do
      local what, begin, stop = row[1], row[2], row[3]
      fresh()
      paw.project.load(path)
      paw.ui.focus("arrange")
      local fx = paw.parts()[1]:devices()[2]
      api.device_call(fx.id, "sandbox.hold")
      T.settle()
      begin()
      T.until_(function()
        local status = paw.render.status()
        return status and status.stage == "preparing"
      end, what .. " to wait for the plugin")
      stop()
      T.until_(function() return paw.render.status() == nil end, what .. " to stop while the plugin still loads")
      local done = {}
      local handler = paw.on("render.done", function(e) done[#done + 1] = e.path:match("[^/]+$") end)
      paw.render(T.scratch .. "/next.wav", { tail = 0.2, background = true })
      api.device_call(fx.id, "sandbox.release")
      T.until_(function() return #done > 0 end, "the next render to end")
      paw.off(handler)
      eq(done, { "next.wav" }, "only the render after " .. what .. " wrote a file")
    end
  end)
end)

-- Plugins that are not installed ----------------------------------------------

--- Write a JSON copy of a project holding one part with `devices`, and
--- return its path.
local function project_with(name, devices)
  fresh()
  local t = paw.add_part({ name = "Keys" })
  for _, d in ipairs(devices) do
    t:add_device(d.kind, d.params)
  end
  return T.json_copy(T.scratch .. "/" .. name .. ".json")
end

--- Change a project file's text, and return it.
local function rewrite(path, from, to)
  local text = T.read_file(path)
  local changed = text:gsub(from, to)
  T.write_file(path, changed)
  return changed
end

test("a plugin that is not installed is kept as it was: named, passed over, saved unchanged", function()
  local path = project_with("missing", { { kind = "gain", params = { gain = -6 } } })
  -- As if it were a plugin, with a state and a name, that this machine lacks.
  rewrite(path, '"kind": "gain"', '"kind": "clap:com.example.gone", "name": "Gone Synth", "state": "AAEC"')
  rewrite(path, '"gain": %-6%.0', '"cutoff": 0.25')
  local before = api.json_decode(T.read_file(path)).project.parts[1].devices[1]
  fresh()
  api.project_recover(path)
  local device = paw.parts()[1]:devices()[1]
  local d = device:get()
  eq(d.status, "missing", "the device is marked missing")
  eq(d.name, "Gone Synth", "with the plugin's name")
  eq(d.kind, "clap:com.example.gone", "and its id")
  eq(d.params.cutoff, 0.25, "it holds its parameter values")
  fails(function() device:restart() end, "not installed", "restarting a plugin that is not there")
  paw.cursor.set_part(paw.parts()[1])
  T.keys("<Space>dd")
  T.keys("ge")
  eq(
    T.message(),
    "Gone Synth is not loaded: the plugin is not installed on this machine",
    "ge says why it has no window"
  )
  local devices = paw.frontend.state(-1).devices
  eq(devices[1].status, "missing", "the frontend's state says so")
  local saved = paw.project.save(T.scratch .. "/missing-saved")
  local after = api.project_read(saved).parts[1].devices[1]
  eq(after.state, before.state, "its state is written back unchanged")
  eq(after.name, before.name, "and its name")
  eq(after.params.cutoff, 0.25, "and its parameters")
end)

--- Change the text of the device files of the parts of a project folder.
local function rewrite_devices(project, from, to)
  for _, entry in ipairs(api.read_dir(project .. "/parts")) do
    local file = project .. "/parts/" .. entry.name .. "/devices.chain"
    if entry.is_dir and io.open(file) then rewrite(file, from, to) end
  end
end

test("the same warning of many devices that are not installed comes as one line", function()
  local gain = { kind = "gain", params = { gain = -6 } }
  local path = project_with("missing-three", { gain, gain, gain })
  rewrite(path, '"kind": "gain"', '"kind": "clap:com.example.gone", "name": "Gone Synth"')
  fresh()
  local before = #paw.ui.messages()
  api.project_recover(path)
  paw.flush()
  local said = {}
  for i = before + 1, #paw.ui.messages() do
    local text = paw.ui.messages()[i].text
    if text:find("Gone Synth", 1, true) then said[#said + 1] = text end
  end
  eq(said, { "`Gone Synth` is not installed. It is passed over, and kept with its saved state (3 times)" }, "one line")
end)

test("a plugin whose file is installed and refuses to load says so, not that it is not installed", function()
  local dir = T.scratch .. "/refusing"
  local library = dir .. "/Broken.vst3/Contents/x86_64-linux"
  os.execute("mkdir -p '" .. library .. "'")
  T.write_file(library .. "/Broken.so", "not a library")
  paw.plugins.add_dir(dir, "refusing")
  T.after(function() paw.plugins.remove_dir(dir) end)
  local path = project_with("refusing", { { kind = "gain" } })
  rewrite(path, '"kind": "gain"', '"kind": "vst3:Broken", "name": "Broken"')
  fresh()
  api.project_recover(path)
  local d = paw.parts()[1]:devices()[1]:get()
  eq(d.status, "missing", "the registry has no such kind")
  eq(
    tostring(d.why):match("^its plugin file Broken%.vst3 is installed and refuses to load: "),
    "its plugin file Broken.vst3 is installed and refuses to load: ",
    tostring(d.why)
  )
  paw.cursor.set_part(paw.parts()[1])
  T.keys("<Space>dd")
  T.keys("ge")
  eq(
    T.message():match("^Broken is not loaded: its plugin file Broken%.vst3 is installed and refuses to load"),
    "Broken is not loaded: its plugin file Broken.vst3 is installed and refuses to load",
    T.message()
  )
end)

test("a plugin that was missing is the real plugin again when it is found", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path, gain, state = saved_limiter(kind, "found-again")
  local project = path:match("^(.*)/[^/]+$")
  local quiet = render({ tail = 0.2 }).peak
  local real = kind:gsub("%p", "%%%0")
  rewrite_devices(project, real, "clap:com.example.not-here")
  fresh()
  paw.project.load(path)
  eq(paw.parts()[1]:devices()[2]:get().status, "missing", "missing while it is not found")
  local dry = render({ tail = 0.2, missing = "skip" }).peak
  eq(dry > quiet * 5, true, "and passed over")
  paw.project.save(path)
  eq(saved_states(path)[2], state, "saved unchanged")
  -- Installed again (here: named again), the next open finds it.
  rewrite_devices(project, "clap:com%.example%.not%-here", (kind:gsub("%%", "%%%%")))
  fresh()
  paw.project.load(path)
  local fx = paw.parts()[1]:devices()[2]
  eq(fx:get().status, "running", "the real plugin runs")
  eq(fx.params[gain.key], gain.min, "with its parameter")
  eq(render({ tail = 0.2 }).peak <= quiet + 1e-6, true, "and its sound")
end)

-- Offline devices --------------------------------------------------------------

test("a device set offline is not made, is passed over, keeps its state, and comes back", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path, gain, state = saved_limiter(kind, "offline")
  local quiet = render({ tail = 0.2 }).peak
  local fx = paw.parts()[1]:devices()[2]
  local pid = tonumber((select(2, pcall(api.device_call, fx.id, "sandbox.pid"))))
  fx:set_offline(true)
  local d = fx:get()
  eq(d.status, "offline", "offline")
  eq(d.offline, true, "and says so")
  eq(d.params[gain.key], gain.min, "it keeps its parameter values")
  if pid then
    eq(
      os.execute("kill -0 " .. pid .. " 2>/dev/null") ~= 0 and os.execute("kill -0 " .. pid .. " 2>/dev/null") ~= true,
      true,
      "its helper is gone"
    )
  end
  fails(function() api.device_call(fx.id, "sandbox.pid") end, nil, "no process to ask")
  eq(render({ tail = 0.2 }).peak > quiet * 5, true, "the sound passes it by, in a render too")
  paw.project.save(path)
  local file = api.project_read(path)
  eq(file.parts[1].devices[2].offline, true, "the flag is saved")
  eq(file.parts[1].devices[2].state, state, "with the state unchanged")
  fresh()
  paw.project.load(path)
  fx = paw.parts()[1]:devices()[2]
  eq(fx:get().status, "offline", "and is offline when opened")
  fx:set_offline(false)
  eq(fx:get().status, "running", "set online, it runs")
  eq(fx.params[gain.key], gain.min, "with its parameter")
  eq(render({ tail = 0.2 }).peak <= quiet + 1e-6, true, "and its state")
  paw.undo()
  eq(fx:get().status, "offline", "undo sets it offline again")
end)

test("a project opens with every plugin offline, and they come up together or one by one", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path, gain = saved_limiter(kind, "all-offline")
  paw.parts()[1]:add_device(kind)
  paw.project.save(path)
  fresh()
  paw.open(path, { plugins_offline = true })
  local devices = paw.parts()[1]:devices()
  eq(devices[1]:get().status, "running", "a built-in device is not a plugin")
  eq(devices[2]:get().status .. " " .. devices[3]:get().status, "offline offline", "every plugin is offline")
  eq(paw.project.modified, false, "the project is as it was opened")
  -- One at a time, as the device panel's `o` does.
  paw.frontend.act.toggle_offline(devices[3].id)
  eq(devices[3]:get().status, "running", "one comes up")
  paw.commands.exec("plugins.online")
  eq(devices[2]:get().status, "running", "and the rest with :plugins.online")
  eq(devices[2].params[gain.key], gain.min, "with its parameter")
  fresh()
  paw.commands.exec("edit " .. path .. " offline")
  eq(paw.parts()[1]:devices()[2]:get().status, "offline", ":edit <path> offline does the same")
end)

test("a safety copy can be recovered with its plugins offline, again after a second crash", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path = saved_limiter(kind, "recover-offline")
  local copy = T.scratch .. "/recover-offline-copy.json"
  api.project_backup(copy, { path = path, time = 1, pid = 999999999 })
  for _, when in ipairs({ "first", "after a crash before the next copy" }) do
    fresh()
    paw.autosave.recover(copy, { plugins_offline = true })
    eq(paw.parts()[1]:devices()[2]:get().status, "offline", when .. ": recovered with the plugin offline")
  end
end)

test("a plugin that could not be loaded is opened offline next time, until it loads", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path, gain = saved_limiter(kind, "remembered")
  return apart(function()
    fresh()
    paw.open(path)
    local fx = paw.parts()[1]:devices()[2]
    hang_while_made(fx)
    T.until_(function() return fx:get().status == "failed" end, "the plugin that hangs to fail to load")
    eq(#paw.loading.suggested(path), 1, "and is remembered")
    eq(io.open(paw.loading.project_dir(path) .. "/plugins.json") ~= nil, true, "in the project's state directory")
    eq(api.project_read(path).parts[1].devices[2].offline, nil, "not in the project")
    fresh()
    paw.open(path)
    fx = paw.parts()[1]:devices()[2]
    eq(fx:get().status, "offline", "the next open has it offline")
    paw.commands.exec("plugins.online")
    T.until_(function() return fx:get().status == "running" end, "the plugin brought up to load")
    eq(fx.params[gain.key], gain.min, "with its parameter")
    eq(#paw.loading.suggested(path), 0, "and is no longer remembered")
    fresh()
    paw.open(path)
    eq(paw.parts()[1]:devices()[2]:get().status ~= "offline", true, "so the next open loads it")
  end)
end)

test("a plugin whose file is gone fails to load as not found, apart or at once, and is not remembered", function()
  local built = os.getenv("PAW_TEST_STUB")
  if not sandboxed_limiter() or not built or not io.open(built) then return "skipped: test plugins not found" end
  fresh()
  local dir = T.scratch .. "/gone-stub"
  os.execute("mkdir -p '" .. dir .. "' && cp '" .. built .. "' '" .. dir .. "/stub.clap'")
  paw.plugins.add_dir(dir, "stubs")
  T.after(function() paw.plugins.remove_dir(dir) end)
  paw.add_part({ name = "Stub" }):add_device("clap:dev.paw.stub")
  local path = paw.project.save(T.scratch .. "/gone-stub-project")
  os.remove(dir .. "/stub.clap")
  local ways = { apart = apart, ["at once"] = function(fn) return fn() end }
  for way, run in pairs(ways) do
    run(function()
      fresh()
      paw.open(path)
      local fx = paw.parts()[1]:devices()[1]
      T.until_(function() return fx:get().status == "failed" end, way .. ": the plugin with no file to fail to load")
      eq(fx:get().cause, { kind = "not_found" }, way .. ": the cause, its file is not there")
      eq(#paw.loading.suggested(path), 0, way .. ": not remembered as a plugin that fails")
    end)
  end
end)

--- A saved project with the stub plugin on the part Strings, whose state
--- file holds a state that the stub refuses: the path of the project, the
--- state file, and the state that the stub took. Nil when the test plugins
--- or the sandbox are not there.
local function refusing_stub_project(name)
  local built = os.getenv("PAW_TEST_STUB")
  if not sandboxed_limiter() or not built or not io.open(built) then return nil end
  fresh()
  local dir = T.scratch .. "/" .. name .. "-plugin"
  os.execute("mkdir -p '" .. dir .. "' && cp '" .. built .. "' '" .. dir .. "/stub.clap'")
  paw.plugins.add_dir(dir, "stubs")
  T.after(function() paw.plugins.remove_dir(dir) end)
  paw.add_part({ name = "Strings" }):add_device("clap:dev.paw.stub")
  local path = paw.project.save(T.scratch .. "/" .. name)
  local folder = path:match("^(.*)/[^/]+$")
  local state = folder
    .. "/parts/Strings/"
    .. T.read_file(folder .. "/parts/Strings/devices.chain"):match('state="([^"]+)"')
  local kept = T.read_file(state)
  T.write_file(state, "\255\255\255\255")
  return path, state, kept
end

--- Open the project at `path` with plugins made apart, and wait for its
--- first device to end its load with `status`: the device.
local function opened_until(path, status)
  fresh()
  paw.open(path)
  local fx = paw.parts()[1]:devices()[1]
  T.until_(function() return fx:get().status == status end, "the stub to be " .. status)
  return fx
end

test("a plugin that refuses its saved state at open is in the problems list with its words", function()
  local path = refusing_stub_project("refused-words")
  if not path then return "skipped: test plugins not found" end
  apart(function()
    opened_until(path, "failed")
    eq(
      paw.qf.fed("plugins")[1].text,
      "Stub on Strings did not load: could not restore its state: stub: this state is refused; "
        .. ":device.restart tries again",
      "the words of the plugin and the fix"
    )
  end)
end)

test("a plugin whose process dies as it loads is in the problems list, with where its output is", function()
  local path, state = refusing_stub_project("dies-at-load")
  if not path then return "skipped: test plugins not found" end
  apart(function()
    T.write_file(state, "\254\255\255\255")
    local fx = opened_until(path, "failed")
    eq(fx:get().cause, { kind = "crashed", code = 3 }, "the cause")
    eq(
      paw.qf.fed("plugins")[1].text,
      "Stub on Strings did not load: its process ended with code 3; :log shows what it printed, :device.restart tries again"
    )
  end)
end)

test("a plugin that refused its saved state is not held offline: the next open tries it again", function()
  local path, state, kept = refusing_stub_project("refused-again")
  if not path then return "skipped: test plugins not found" end
  apart(function()
    eq(opened_until(path, "failed"):get().cause.kind, "refused", "the stub refuses")
    eq(#paw.loading.suggested(path), 0, "not remembered")
    T.write_file(state, kept)
    opened_until(path, "running")
  end)
end)

--- A saved project with a limiter on each of two parts: its path.
local function two_limiters(kind, name)
  fresh()
  T.tone("one", 2):add_device(kind)
  T.tone("two", 2):add_device(kind)
  return paw.project.save(T.scratch .. "/" .. name)
end

--- The text of the messages after the `n` first ones.
local function said_after(n)
  local out = {}
  for i = n + 1, #paw.ui.messages() do
    out[#out + 1] = paw.ui.messages()[i].text
  end
  return out
end

test(":plugins.restart restarts the devices that did not load, and says when they run", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path = two_limiters(kind, "restart")
  return apart(function()
    fresh()
    paw.open(path, { all_online = true })
    local devices = { paw.parts()[1]:devices()[2], paw.parts()[2]:devices()[2] }
    for _, fx in ipairs(devices) do
      hang_while_made(fx)
    end
    T.until_(
      function() return devices[1]:get().status == "failed" and devices[2]:get().status == "failed" end,
      "both plugins to fail to load"
    )
    local before = #paw.ui.messages()
    T.keys(":plugins.restart<CR>")
    eq(said_after(before), { "restarting 2 stopped devices: they load in the background" }, "the first message")
    T.until_(
      function() return devices[1]:get().status == "running" and devices[2]:get().status == "running" end,
      "both plugins to run"
    )
    eq(said_after(before)[2], "2 devices are running again", "one message at the end")
    before = #paw.ui.messages()
    T.keys(":plugins.restart<CR>")
    eq(said_after(before), { "no device has stopped" }, "with none stopped")
  end)
end)

test("the status line counts the loads after an open, and one message ends them", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path = two_limiters(kind, "progress")
  return apart(function()
    fresh()
    paw.open(path, { all_online = true })
    local devices = { paw.parts()[1]:devices()[2], paw.parts()[2]:devices()[2] }
    for _, fx in ipairs(devices) do
      api.device_call(fx.id, "sandbox.hold")
    end
    T.settle()
    local before = #paw.ui.messages()
    api.device_call(devices[1].id, "sandbox.release")
    T.until_(function() return devices[1]:get().status == "running" end, "the first plugin to be made")
    eq(T.screen():find("loading 1/2", 1, true) ~= nil, true, "the status line shows the loads")
    api.device_call(devices[2].id, "sandbox.release")
    T.until_(function() return devices[2]:get().status == "running" end, "the second plugin to be made")
    eq(said_after(before), { "2 devices are ready (0 s)" }, "one message when the last load ends")
    eq(T.screen():find("loading", 1, true), nil, "and the count is gone")
  end)
end)

test("the count of the loads ends when their devices go: another project, or the last one removed", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path = two_limiters(kind, "dropped")
  fresh()
  local empty = paw.project.save(T.scratch .. "/dropped-empty")
  local function held_open()
    paw.open(path, { all_online = true })
    local devices = { paw.parts()[1]:devices()[2], paw.parts()[2]:devices()[2] }
    for _, fx in ipairs(devices) do
      api.device_call(fx.id, "sandbox.hold")
    end
    T.settle()
    return devices
  end
  return apart(function()
    fresh()
    held_open()
    T.contains(T.screen(), "loading 0/2", "the loads of the first project")
    T.keys(":edit " .. empty .. "<CR>")
    eq(T.screen():find("loading", 1, true), nil, "a project with no load has no count")
    local devices = held_open()
    api.device_call(devices[1].id, "sandbox.release")
    T.until_(function() return devices[1]:get().status == "running" end, "the first plugin to be made")
    T.contains(T.screen(), "loading 1/2", "one of two")
    local before = #paw.ui.messages()
    paw.ui.focus("arrange")
    paw.cursor.set_part(paw.parts()[2])
    T.keys("<Space>ddwx")
    eq(#paw.parts()[2]:devices(), 1, "x removes the plugin that loads")
    eq(T.screen():find("loading", 1, true), nil, "and the count ends")
    eq(table.concat(said_after(before), "\n"):find("ready", 1, true), nil, "with no message")
  end)
end)

test("a restart while the loads of an open run joins their count and their message", function()
  local kind = sandboxed_limiter()
  if not kind then return "skipped: test plugins not found" end
  local path = two_limiters(kind, "joined")
  return apart(function()
    fresh()
    paw.open(path, { all_online = true })
    local devices = { paw.parts()[1]:devices()[2], paw.parts()[2]:devices()[2] }
    hang_while_made(devices[1])
    api.device_call(devices[2].id, "sandbox.hold")
    T.until_(function() return devices[1]:get().status == "failed" end, "the first plugin to fail to load")
    local before = #paw.ui.messages()
    T.keys(":plugins.restart<CR>")
    eq(said_after(before), { "restarting 1 stopped device: it loads in the background" }, "the restart")
    T.until_(function() return devices[1]:get().status == "running" end, "the restarted plugin to run")
    T.contains(T.screen(), "loading 1/2", "counted once, with the loads of the open")
    api.device_call(devices[2].id, "sandbox.release")
    T.until_(function() return devices[2]:get().status == "running" end, "the second plugin to be made")
    eq(said_after(before)[2]:match("^2 devices are ready %("), "2 devices are ready (", "the message of the open")
  end)
end)

-- The audio device going away ---------------------------------------------------

--- Run `fn` on the `test` backend, whose device can be unplugged, and put
--- the backend that ran before back afterwards.
local function on_test_device(fn)
  local backend = api.engine_get().backend
  api.audio_test_device({ present = true, fail_after = 0, back_after = 0 })
  api.audio_watch({ period = 100 })
  api.engine_restart({
    backend = "test",
    sample_rate = 44100,
    buffer_size = 256,
    test_input = { frequency = 440, level = -12, channels = 2 },
  })
  local events = { lost = {}, restored = {} }
  local handlers = {
    paw.on("audio.lost", function(e) events.lost[#events.lost + 1] = e end),
    paw.on("audio.restored", function(e) events.restored[#events.restored + 1] = e end),
  }
  local ok, err = xpcall(fn, debug.traceback, events)
  for _, h in ipairs(handlers) do
    paw.off(h)
  end
  paw.opt.audio_reconnect = true
  api.audio_watch({ period = 3000 })
  api.audio_test_device({ present = true, fail_after = 0, back_after = 0 })
  api.engine_restart({ backend = backend })
  if not ok then error(err, 0) end
  return err
end

test("a lost audio device stops the transport, keeps the take, and is opened again when it is back", function()
  return on_test_device(function(events)
    fresh()
    local t = paw.add_part({ name = "Gtr" })
    t.input = "1/2"
    t.armed = true
    paw.transport.record()
    T.advance_until(function() return paw.transport.position > 0.5 end, "half a beat of the take", 5000)
    eq(paw.transport.playing, true, "recording")
    api.audio_test_device({ fail_after = 1 }) -- unplugged at the next block
    T.advance_until(function() return #events.lost > 0 end, "the loss to be told", 5000)
    eq(events.lost[1].device:find("test device") ~= nil, true, "naming the device: " .. events.lost[1].device)
    eq(events.lost[1].recording, true, "and that a take was being made")
    eq(paw.transport.playing, false, "the transport has stopped")
    T.until_recorded()
    eq(#t:clips(), 1, "the take is kept")
    eq(t:clips()[1].length > 0, true, "with what was recorded")
    local e = api.engine_get()
    eq(e.backend, "null", "the program goes on without sound")
    eq(e.lost and e.lost.device, events.lost[1].device, "and says what it waits for")
    eq(paw.audio.summary():find("lost") ~= nil, true, "the engine summary says so: " .. paw.audio.summary())
    -- Work goes on.
    t.volume = -3
    paw.project.save(T.scratch .. "/lost")
    eq(render({ tail = 0 }).frames > 0, true, "rendering works")
    -- Past the looks for it (each 100 ms), while it is gone.
    T.advance(400)
    eq(#events.restored, 0, "not reopened while it is gone")
    eq(paw.reconnect.reconnect(), false, ":audio.reconnect says it is not back")
    api.audio_test_device({ present = true })
    T.advance_until(function() return #events.restored > 0 end, "the device to be found again when it is back", 5000)
    e = api.engine_get()
    eq(e.backend .. " " .. e.device, "test test device", "the device is open again")
    eq(
      e.sample_rate .. " " .. e.buffer_size .. " " .. e.input_channels,
      "44100 256 2",
      "with the same rate, block and input"
    )
    eq(e.lost, nil, "nothing is waited for")
    eq(t.input, "1/2", "the part keeps its input")
    paw.transport.play()
    T.advance_until(function() return paw.transport.position > 0 end, "the song to play on the device", 5000)
    T.stop()
  end)
end)

test("with automatic reopening off, a device that is back is opened by :audio.reconnect", function()
  return on_test_device(function(events)
    fresh()
    paw.opt.audio_reconnect = false
    api.audio_test_device({ fail_after = 1 })
    T.advance_until(function() return #events.lost > 0 end, "the loss to be told", 5000)
    eq(events.lost[1].auto, false, "and not to be reopened by itself")
    api.audio_test_device({ present = true })
    -- Past the looks for it (each 100 ms), while it is back.
    T.advance(500)
    eq(#events.restored, 0, "back, but not reopened")
    paw.commands.exec("audio.reconnect")
    T.until_(function() return #events.restored > 0 end, ":audio.reconnect to reopen it")
    eq(api.engine_get().backend, "test", "the device is open")
  end)
end)

test("a MIDI input that goes away and comes back is told of, and its parts take it again", function()
  fresh()
  local t = paw.add_part({ name = "Keys" })
  t:add_device("synth", { attack = 0.001, release = 0.01 })
  t.midi_input = { port = "Keys A" }
  t.armed = true
  -- Only the test's own ports: the machine's real ones may come and go
  -- meanwhile, as other programs open and close theirs.
  local seen, ours = {}, { ["Keys A"] = true, Pads = true }
  local function note(word)
    return function(e)
      if ours[e.port] then seen[#seen + 1] = word .. " " .. e.port .. " " .. table.concat(e.parts, ",") end
    end
  end
  -- Both ports there first, whatever an earlier test left.
  -- The ports are looked at each 200 ms of the clock: past a look, both
  -- are there, whatever an earlier test left.
  api.midi_test_ports({ "Keys A", "Pads" })
  T.advance(300)
  local handlers = { paw.on("midi.lost", note("lost")), paw.on("midi.returned", note("back")) }
  api.midi_test_ports({ "Pads" })
  T.advance_until(function() return #seen >= 1 end, "the port's going to be told", 1000)
  api.midi_test_ports({ "Pads", "Keys A" })
  T.advance_until(function() return #seen >= 2 end, "the port's coming back to be told", 1000)
  -- Past more looks: told once each, no more come.
  T.advance(500)
  for _, h in ipairs(handlers) do
    paw.off(h)
  end
  eq(table.concat(seen, "; "), "lost Keys A Keys; back Keys A Keys", "the port's going and coming back, with its part")
  eq(t.midi_input.port, "Keys A", "the part still chooses it")
  api.midi_test_ports({})
  T.advance(300)
end)

-- Choosing the device ------------------------------------------------------------

test(":audio offers the sample rate and the sound system beside the devices and block sizes", function()
  local groups = {}
  for _, choice in ipairs(paw.audio.engine_choices()) do
    groups[choice.group] = (groups[choice.group] or 0) + 1
  end
  eq(
    groups.rate ~= nil and groups.backend ~= nil and groups.block ~= nil,
    true,
    "rate, sound system and block size are offered"
  )
  local menu = paw.frontend.engine_menu()
  eq(#menu.rate, groups.rate, "the window's menu has the rates")
  eq(#menu.backend, groups.backend, "and the sound systems")
  fails(
    function() paw.audio.use({ backend = "no-such-system" }) end,
    "auto",
    "an unknown sound system, refused with the list"
  )
  paw.audio.use({ rate = 44100 })
  eq(api.engine_get().sample_rate, 44100, "a rate is chosen")
  local checked
  for _, choice in ipairs(paw.audio.engine_choices()) do
    if choice.group == "rate" and choice.checked then checked = choice.value.rate end
  end
  eq(checked, 44100, "and shown as chosen")
  paw.audio.use({ rate = 48000 })
end)
