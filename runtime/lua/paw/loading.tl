--- @internal
-- Plugins offline: opening a project without them, setting one device
-- offline, and remembering the plugins that could not be loaded.
--
--   paw.open("song", { plugins_offline = true })   -- every plugin offline
--   :edit song offline                                  -- the same
--   :plugins.online                                     -- bring them all up
--   :device.offline                                     -- the selected device, on or off
--   :plugins.restart                                    -- restart each device that failed or stopped
--   device:set_offline(true)
--
-- After an open and after `:plugins.restart`, the loads are counted:
-- `progress()` gives how many are done of all for the status line, and
-- one message says the result when the last load ends. Each open starts
-- the count again, a restart while loads run joins their count, and the
-- count ends with no message when the devices that load go.
--
-- A plugin that could not be loaded when a project was opened (it hung or
-- crashed) is remembered in the project's state directory, and
-- the next time the project is opened it is opened offline, with a message
-- saying so, until it loads again.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local fs = require("paw.fs")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local songmaster = require("paw.songmaster")
local type types = require("paw.types")
local type objects = require("paw.objects")

--- A device that could not be loaded, as the project remembers it.
local record Stopped
  kind: string
  name: string
  reason: string
  --- The kind of the cause of the failed load (`hung`, `crashed`).
  cause: string
end

--- What is remembered of a project's plugins: `stopped` maps device ids
--- (as strings) to what is known of the device.
local record Memory
  stopped: {string: Stopped}
end

--- A device that could not be loaded last time, as a list item.
local record Suggested
  id: integer
  kind: string
  name: string
  reason: string
end

--- How a project is opened: every plugin offline, or the devices (by id)
--- that are, and `all_online` to ignore what is remembered.
local record OpenOptions
  plugins_offline: boolean
  offline: {integer}
  all_online: boolean
end

--- The inspector (paw/views/inspector.tl), as far as this module calls it.
local record Inspector
  selected: function(self: Inspector): objects.Device
end

--- The loads since the queue was last empty: how many ended (`done`, of
--- them `stopped` did not load), how many still wait or load (`left`), and
--- for what the message at the end is (`after`), with its start time.
local record Progress
  done: integer
  stopped: integer
  left: integer
  after: string
  began: number
  --- The devices that stopped in this count, by id.
  stopped_ids: {integer: boolean}
end

local record M
  type Stopped = Stopped
  type Progress = Progress
  type Memory = Memory
  type Suggested = Suggested
  type OpenOptions = OpenOptions
end

local env = api.env()

-- One field of the project: the call with no key builds the whole view
-- (every clip is counted), and the handlers of device events run once for
-- each device.
local project_field = api.project_get as function(key: string): string | boolean
--- `device_get(id, "status")` and `part_get(id, "devices")`: one entry,
--- which Teal does not see.
local status_of = api.device_get as function(id: integer, key: string): string
local devices_of = api.part_get as function(id: integer, key: string): {integer}

--- The directory the program keeps things about a project in, outside the
--- project file: one per project file.
function M.project_dir(path: string): string
  local hash = 5381
  for i = 1, #path do
    hash = (hash * 33 + path:byte(i)) % 4294967296
  end
  local name = path:match("([^/]+)%.[^./]*$") or path:match("([^/]+)$") or "project"
  local safe = name:gsub("[^%w%-_]", "_")
  return string.format("%s/projects/%s-%08x", env.state_dir, safe, hash)
end

local function memory_file(path: string): string
  return M.project_dir(path) .. "/plugins.json"
end

--- What is remembered of a project's plugins: `stopped` maps device ids
--- (as strings) to `{ kind, name, reason, cause }`.
function M.memory(path?: string): Memory
  local file = path and io.open(memory_file(path), "rb")
  if not file then
    return {stopped = {}}
  end
  local text = file:read("*a")
  file:close()
  local ok, decoded = pcall(api.json_decode, text) as (boolean, Memory)
  if not ok or type(decoded) ~= "table" then
    return {stopped = {}}
  end
  local data = decoded
  data.stopped = type(data.stopped) == "table" and data.stopped or {}
  return data
end

local function remember(path: string, data: Memory)
  local ok, why = fs.write_json(memory_file(path), data)
  if not ok then
    api.log("the memory of the project is not kept: " .. why, "warn")
  end
end

--- The causes of a failed load that cost the next open time or a process,
--- with the same plugin: the memory keeps a device only for these. A plugin
--- that refuses says why at once, and the cause is often a file or a
--- license that the user can fix outside paw. A load that a fault of paw
--- broke, or whose plugin is not installed, says nothing of the plugin.
local REMEMBERED: {string: boolean} = {hung = true, crashed = true}

--- The devices of the project at `path` that could not be loaded last time,
--- as a list of `{ id, kind, name, reason }`.
function M.suggested(path: string): {Suggested}
  local out: {Suggested} = {}
  for id, entry in pairs(M.memory(path).stopped) do
    if REMEMBERED[entry.cause] then
      out[#out + 1] = {id = math.tointeger(tonumber(id)), kind = entry.kind, name = entry.name, reason = entry.reason}
    end
  end
  table.sort(out, function(a: Suggested, b: Suggested): boolean return a.id < b.id end)
  return out
end

events.on(
  kernel.device_stopped,
  function(event: kernel.DeviceTrouble)
    local path = project_field("path") as string
    if not event.loading or not path or not (event.cause and REMEMBERED[event.cause.kind]) then
      return
    end
    local data = M.memory(path)
    local ok, device = pcall(api.device_get, event.device) as (boolean, types.Device)
    data.stopped[tostring(event.device)] = {
      kind = ok and device.kind or nil,
      name = event.name,
      reason = event.reason,
      cause = event.cause.kind as string,
    }
    remember(path, data)
  end
)

local function no_progress(): Progress
  return {done = 0, stopped = 0, left = 0, stopped_ids = {}}
end

local progress = no_progress()

--- The loads that are counted now.
function M.progress(): Progress
  return progress
end

local function plural(count: integer, one: string, more: string): string
  return string.format("%d %s", count, count == 1 and one or more)
end

--- The one message at the end of the loads after an open or a restart.
local function said_at_end(p: Progress): string
  local ready = p.done - p.stopped
  if p.after == "restart" then
    if p.stopped == 0 then
      return plural(ready, "device is", "devices are") .. " running again"
    end
    return string.format(
      "%s running again, %d stopped again: :copen lists why", plural(ready, "device is", "devices are"), p.stopped
    )
  end
  if p.stopped == 0 then
    return string.format(
      "%s ready (%d s)", plural(ready, "device is", "devices are"), math.floor((api.now() - p.began) / 1000 + 0.5)
    )
  end
  return string.format(
    "%s ready, %d stopped: :plugins.restart tries them again, :copen lists why",
    plural(ready, "device is", "devices are"),
    p.stopped
  )
end

--- Count the load of `device` that ended, with `left` loads after it.
local function load_ended(device: integer, left: integer, stopped: boolean)
  progress.done = progress.done + 1
  if stopped then
    progress.stopped = progress.stopped + 1
    progress.stopped_ids[device] = true
  end
  progress.left = left
  if left > 0 then
    return
  end
  if progress.after then
    paw.notify(said_at_end(progress), progress.stopped > 0 and "warn" or "info")
  end
  progress = no_progress()
end

--- Every device of the project, with its part.
local function each_device(fn: function(device: objects.Device))
  for _, part in ipairs(paw.parts()) do
    for _, device in ipairs(part:devices()) do
      fn(device)
    end
  end
  for _, device in ipairs(paw.master:devices()) do
    fn(device)
  end
end

--- The ids of the devices of the project whose status is in `wanted`.
local function devices_in(wanted: {string: boolean}): {integer}
  local out: {integer} = {}
  local function look(part: integer)
    for _, id in ipairs(devices_of(part, "devices")) do
      if wanted[status_of(id, "status")] then
        out[#out + 1] = id
      end
    end
  end
  for _, part in ipairs(paw.parts()) do
    look(part.id)
  end
  look(songmaster.id())
  return out
end

--- Count the loads from now on, for the message `after` an open or a
--- restart. With no load, the count is empty.
local function count_loads(after: string)
  local left = #devices_in({loading = true})
  progress = no_progress()
  if left > 0 then
    progress = {done = 0, stopped = 0, left = left, after = after, began = api.now(), stopped_ids = {}}
  end
end

events.on(kernel.project_loaded, function() count_loads("open") end)

--- Loads with no answer (their devices went) end the count without a
--- message: the project that they were for can be gone.
local function loads_dropped(event: kernel.LoadsDropped)
  if progress.left == 0 then
    return
  end
  progress.left = event.left
  if event.left == 0 then
    progress = no_progress()
  end
end

events.on(kernel.device_loads_dropped, loads_dropped)

events.on(
  kernel.device_stopped,
  function(event: kernel.DeviceTrouble)
    if event.loading and event.left then
      load_ended(event.device, event.left, true)
    end
  end
)

-- One that loads is no longer suggested offline.
events.on(
  kernel.device_ready,
  function(event: kernel.DeviceReady)
    load_ended(event.id, event.left, false)
    local path = project_field("path") as string
    if not path then
      return
    end
    local data = M.memory(path)
    if data.stopped[tostring(event.id)] then
      data.stopped[tostring(event.id)] = nil
      remember(path, data)
    end
  end
)

--- Open a project, offline as `opts` says (`plugins_offline`, or
--- `offline`, a list of device ids), and with the devices that could not
--- be loaded last time offline as well.
function M.open(path: string, opts?: OpenOptions)
  opts = opts or {}
  local offline: {integer} = {}
  for _, id in ipairs(opts.offline or {}) do
    offline[#offline + 1] = id
  end
  local held: {Suggested} = {}
  if not opts.plugins_offline and not opts.all_online then
    for _, entry in ipairs(M.suggested(path)) do
      offline[#offline + 1] = entry.id
      held[#held + 1] = entry
    end
  end
  api.project_load(path, {plugins_offline = opts.plugins_offline or false, offline = #offline > 0 and offline or nil})
  -- Only those that are there, and the same plugin, count.
  local names: {string} = {}
  for _, entry in ipairs(held) do
    local ok, device = pcall(api.device_get, entry.id) as (boolean, types.Device)
    if ok and device.kind == entry.kind and device.offline then
      names[#names + 1] = entry.name
    end
  end
  if opts.plugins_offline then
    paw.notify(
      "opened with every plugin offline: `:plugins.online` brings them up, `o` in the devices view one at a time"
    )
  elseif #names > 0 then
    paw.notify(
      string.format(
        "%s could not be loaded last time and %s offline: `:plugins.online` tries again",
        table.concat(names, ", "),
        #names == 1 and "is" or "are"
      ),
      "warn"
    )
  end
end

--- Bring every offline device up. Returns how many.
function M.online(): integer
  local count = 0
  each_device(
    function(device: objects.Device)
      if device.offline then
        device:set_offline(false)
        count = count + 1
      end
    end
  )
  return count
end

-- What runs code from outside paw, in a process of its own: plugins, and
-- devices written in Lua (`paw.luadev`).
local PLUGIN_FORMATS: {string: boolean} = {clap = true, lv2 = true, vst3 = true, lua = true}

--- Set every plugin offline, devices written in Lua too. Returns how many.
function M.offline(): integer
  local count = 0
  each_device(
    function(device: objects.Device)
      local d = device:get()
      if not d.offline and PLUGIN_FORMATS[d.format] then
        device:set_offline(true)
        count = count + 1
      end
    end
  )
  return count
end

paw.command(
  "plugins.online",
  function()
    local count = M.online()
    paw.notify(
      count == 0 and "no device is offline" or string.format("%d device%s coming up", count, count == 1 and "" or "s")
    )
  end,
  {desc = "Bring every offline device up"}
)

local NOT_RUNNING: {string: boolean} = {failed = true, stopped = true}

--- Restart each device whose load failed or that stopped. Returns how
--- many. They load in the background, and one message says the result
--- when the last ends. While the loads of an open run, the devices join
--- their count and their message.
function M.restart(): integer
  local devices = devices_in(NOT_RUNNING)
  for _, id in ipairs(devices) do
    api.device_restart(id)
  end
  if #devices == 0 then
    return 0
  end
  if progress.left > 0 then
    for _, id in ipairs(devices) do
      if progress.stopped_ids[id] then
        progress.stopped_ids[id] = nil
        progress.stopped = progress.stopped - 1
        progress.done = progress.done - 1
      end
    end
    progress.left = #devices_in({loading = true})
  else
    count_loads("restart")
  end
  return #devices
end

paw.command(
  "plugins.restart",
  function()
    local count = M.restart()
    if count == 0 then
      paw.notify("no device has stopped")
    elseif progress.left > 0 then
      paw.notify(
        string.format(
          "restarting %s: %s in the background",
          plural(count, "stopped device", "stopped devices"),
          count == 1 and "it loads" or "they load"
        )
      )
    else
      local stopped = #devices_in(NOT_RUNNING)
      paw.notify(
        said_at_end({done = count, stopped = stopped, left = 0, after = "restart"}), stopped > 0 and "warn" or "info"
      )
    end
  end,
  {desc = "Restart each device whose plugin did not load or stopped"}
)

paw.command(
  "plugins.offline",
  function()
    local count = M.offline()
    paw.notify(string.format("%d plugin%s offline", count, count == 1 and "" or "s"))
  end,
  {desc = "Set every plugin offline, devices written in Lua too: not run, passed over, kept with its state"}
)

--- Set one device offline, or back online.
function M.toggle(device: objects.Device)
  local on = not device.offline
  device:set_offline(on)
  paw.notify(string.format("%s is %s", device:get().name, on and "offline" or "coming up"))
end

paw.command(
  "device.offline",
  function()
    local panel = paw.ui.views:get("inspector") as Inspector
    local device = panel and panel:selected()
    if not device then
      paw.notify("select a device in the devices view first", "warn")
      return
    end
    M.toggle(device)
  end,
  {desc = "Set the selected device offline (not run, kept with its state), or back online"}
)

return M
