-- Working with devices the way one does all day: adding them by hand,
-- presets, favourites, wet/dry, controller learn. `paw.fx`.
local api = require("paw.api")
local gestures = require("paw.gestures")
local messages = require("paw.messages")
local songmaster = require("paw.songmaster")
local objects = require("paw.objects")
local options = require("paw.options")
local fs = require("paw.fs")
local params = require("paw.params")
local presets_module = require("paw.device_presets")
local kernel = require("paw.events.kernel")
local type types = require("paw.types")
local type commands = require("paw.commands")
local type InspectorView = require("paw.views.inspector")
local type contracts = require("paw.contracts")

local type Device = objects.Device
local type Part = objects.Part
local type Context = commands.Context

--- A device, or its id.
local type DeviceRef = integer | Device

local record M
  --- A preset of a device: the user's (`user`, with its file in `path`),
  --- a built-in device's (`params`), or one of the plugin's own (`id`).
  record Preset
    name: string
    path: string
    user: boolean
    factory: boolean
    category: string
    params: {string: number | string}
    id: string
  end
  --- A kind of device that can be added, as the device picker lists it:
  --- its type, whether it is a favourite, when it was used last (1 for
  --- the last), and the extension that it came with.
  record DeviceInfo
    kind: string
    name: string
    category: string
    format: string
    vendor: string
    params: {types.ParamInfo}
    favourite: boolean
    recent: integer
    from: string
    --- Why the plugin file of this name did not load, for a line of the
    --- device picker that no device can be made from. Nil for a device.
    failed: string
  end
  --- The parameter last moved, in a plugin's own window or here.
  record Touched
    device: integer
    param: string
    id: string
    from: string
  end
  --- What is kept about kinds of device across sessions.
  record Library
    favourites: {string: boolean}
    recent: {string}
    picks: {string: string}
  end
  --- What `add` and `added` take besides the part and the kind.
  record AddOptions
    index: integer
    query: string
  end

  --- The keys of the parameters that the host adds to every device.
  host_params: {string: boolean}
  --- The parameter last moved, in a plugin's own window or here.
  last_touched: Touched
  --- The built-in devices' presets, by kind.
  factory: {string: {presets_module.Preset}}
  --- How many presets the window's menu shows around the one loaded.
  menu_size: integer
  --- Learn a controller for a parameter (paw/learn.tl sets it).
  learn: function(device: integer, param: string)

  place: function(part: Part, kind: string, opts?: AddOptions): Device
  added: function(device: Device, kind: string, opts?: AddOptions): Device
  load: function(device: DeviceRef, preset: string | Preset): Preset
  default_preset: function(kind: string): string
  set_default: function(kind: string, name?: string)
  note_used: function(kind: string, query?: string)
  target: function(): Device
  select: function(id: integer)
end

local type Preset = M.Preset
local type DeviceInfo = M.DeviceInfo

--- What a device keeps in `meta` for this module.
local record DeviceMeta
  preset: string
  shown: {string}
end

options.define("editor_on_add", true)

local function inspector(): InspectorView
  return paw.ui.views:get("inspector") as InspectorView
end

--- The meta of a device as this module reads it: a table, empty if none.
local function meta_of(meta: types.Meta): DeviceMeta
  if meta is {string: any} then
    return meta as DeviceMeta
  end
  return {}
end

--- True if a person uses paw: a terminal UI is attached, or a graphical
--- frontend asked for the state recently. Scripts (`-l`) and a kernel that
--- nobody looks at do not count.
function M.interactive(): boolean
  if api.ui_attached() then
    return true
  end
  local polled = paw.frontend.polled
  return polled ~= nil and api.now() - polled < 5000
end

--- Add a device as a person does, from the device picker, the "Add a device"
--- box of the window or `:device.add`. It works as `part:add_device`. Then
--- a plugin with a window shows its window (`paw.opt.editor_on_add`), as
--- REAPER does. Some instruments make no sound until their window opens one time.
function M.add(part: Part, kind: string, opts?: M.AddOptions): Device
  local device = M.place(part, kind, opts)
  M.added(device, kind, opts)
  return device
end

--- The first half of `add`: the device on the part, set to the preset new
--- ones start from. What the device picker tries out before it is chosen.
function M.place(part: Part, kind: string, opts?: M.AddOptions): Device
  local device = part:add_device(kind, nil, {index = opts and opts.index})
  local default = M.default_preset(kind)
  if default then
    local ok, err = pcall(M.load, device, default) as (boolean, string)
    if not ok then
      paw.notify("the default preset `" .. default .. "` did not load: " .. tostring(err):match("^[^\n]*"), "warn")
    end
  end
  return device
end

--- The second half of `add`, once the device is there: remembered as used,
--- its window shown.
function M.added(device: Device, kind: string, opts?: M.AddOptions): Device
  M.note_used(kind, opts and opts.query)
  if options.opt.editor_on_add and M.interactive() and device.editor == "closed" then
    local ok, err = pcall(api.device_editor, device.id, true)
    if not ok then
      paw.notify(tostring(err):match("^[^\n]*"), "warn")
    end
  end
  paw.emit("device.added_by_hand", {id = device.id, kind = kind})
  return device
end

-- Every device has two parameters of the host's after its own: `fx_wet`, the
-- share of its output in percent (the rest is its input, held back by its
-- latency), and `fx_gain`, its output gain in dB. They are set, automated and
-- saved like any other parameter.
M.host_params = {fx_wet = true, fx_gain = true}

local function id_of(device: DeviceRef): integer
  if device is Device then
    return device.id
  end
  return device
end

local function as_device(device: DeviceRef): Device
  if device is Device then
    return device
  end
  return objects.device(device)
end

--- How much of a device's effect is heard, in percent.
function M.set_wet(device: DeviceRef, percent: number)
  api.device_set_param(id_of(device), "fx_wet", percent)
end

--- A device's own gain after its effect, in dB.
function M.set_gain(device: DeviceRef, db: number)
  api.device_set_param(id_of(device), "fx_gain", db)
end

-- A plugin may have a thousand parameters; the window's card shows sixteen.
-- The ones the user chose to show are kept with the device (`meta.shown`,
-- saved in the project) and come first, then the one last touched, then the
-- rest in the plugin's order.

paw.on(
  kernel.param_touched,
  function(e: kernel.ParamTouched)
    M.last_touched = {device = e.device, param = e.param, id = e.id, from = e.from}
    if e.from == "editor" then
      inspector():show(e.device, e.param)
    end
  end
)

local function shown_of(d: types.Device): {string}
  local shown = meta_of(d.meta).shown
  return shown is {string} and shown or {}
end

--- The keys of the parameters the user chose to show for a device.
function M.shown(device: DeviceRef): {string}
  return shown_of(api.device_get(id_of(device)))
end

--- Set the keys of the parameters that a device's card shows first.
local function set_shown(d: types.Device, list: {string})
  local meta = meta_of(d.meta)
  meta.shown = list
  api.device_set(d.id, {meta = meta as types.Meta})
end

--- Show a parameter first on the card of the device. The device keeps this setting.
function M.show_param(device: DeviceRef, key: string)
  local d = api.device_get(id_of(device))
  local list: {string} = {key}
  for _, k in ipairs(shown_of(d)) do
    if k ~= key then
      list[#list + 1] = k
    end
  end
  set_shown(d, list)
end

--- Take a parameter off the device's card in the window.
function M.hide_param(device: DeviceRef, key: string)
  local d = api.device_get(id_of(device))
  local list: {string} = {}
  for _, k in ipairs(shown_of(d)) do
    if k ~= key then
      list[#list + 1] = k
    end
  end
  set_shown(d, #list > 0 and list or nil)
end

--- A device's own parameters in the order its card shows them: the ones
--- chosen, the one last touched, then the rest. `d` is `api.device_get`'s.
function M.card_params(d: types.Device): {types.ParamInfo}
  local by_key: {string: types.ParamInfo} = {}
  local out: {types.ParamInfo} = {}
  local seen: {string: boolean} = {}
  for _, p in ipairs(d.param_info) do
    if not M.host_params[p.key] then
      by_key[p.key] = p
    end
  end
  local function add(key: string)
    if by_key[key] and not seen[key] then
      seen[key] = true
      out[#out + 1] = by_key[key]
    end
  end
  for _, key in ipairs(shown_of(d)) do
    add(key)
  end
  local last = M.last_touched
  if last and last.device == d.id then
    add(last.param)
  end
  for _, p in ipairs(d.param_info) do
    add(p.key)
  end
  return out
end

--- Put the inspector's row on one parameter of a device.
function M.focus_param(id: integer, key: string)
  inspector():show(id, key)
end

--- Show the parameter `p` first on the card of the device `d`, as one
--- undo step with a name that says so.
local function show_first(d: types.Device, p: types.ParamInfo)
  if M.host_params[p.key] or shown_of(d)[1] == p.key then
    return
  end
  api.undo_label(nil)
  api.undo_label("show " .. p.name .. " first on the card of " .. d.name)
  M.show_param(d.id, p.key)
end

--- A row of the parameter finder: a parameter of a device of the part.
local record ParamRow
  device: types.Device
  param: types.ParamInfo
end

--- The devices of the part of `device`, `device` first.
local function part_devices(device: Device): {types.Device}
  local first = device:get()
  local out: {types.Device} = {first}
  local part = device:part()
  for _, other in ipairs(part and part:devices() or {}) do
    if other.id ~= first.id then
      out[#out + 1] = other:get()
    end
  end
  return out
end

--- Where the cursor of the inspector is, for a find that matched nothing:
--- "Gain of Compressor", or the name of the device on a row of no parameter.
local function cursor_place(): string
  local _, row = inspector():selected()
  if not (row and row.device) then
    return "its row"
  end
  if row.param then
    return row.param.name .. " of " .. row.device.name
  end
  return row.device.name
end

--- Find a parameter of a device of the part: type a part of its name.
--- The parameters of `device` (else the device of the inspector) come
--- first, and each line names its device. `Enter` selects it in the
--- inspector and changes nothing. `Ctrl-s` also shows it first on the card
--- of the window. `Enter` with no match says where the cursor stays.
function M.pick_param(device?: Device)
  device = device or M.target()
  if not device then
    return
  end
  local devices = part_devices(device)
  local items: {ParamRow} = {}
  local shown: {integer: {string: boolean}} = {}
  for _, d in ipairs(devices) do
    shown[d.id] = {}
    for _, k in ipairs(shown_of(d)) do
      shown[d.id][k] = true
    end
    for _, p in ipairs(d.param_info) do
      items[#items + 1] = {device = d, param = p}
    end
  end
  local part = device:part()
  paw.pick(
    {
      title = "Parameters · " .. (part and part:get().name or devices[1].name),
      items = items,
      format = function(row: ParamRow): string
        local p, d = row.param, row.device
        return string.format(
          "%s %-34s %-16s %s", shown[d.id][p.key] and "●" or " ", p.name, d.name, params.format(p, d.params[p.key])
        )
      end,
      on_choose = function(row: ParamRow) M.focus_param(row.device.id, row.param.key) end,
      on_no_match = function(query: string)
        paw.notify(string.format('no parameter matches "%s": the cursor stays on %s', query, cursor_place()), "warn")
      end,
      actions = {
        ["<C-s>"] = {
          desc = "show it first on the card",
          fn = function(row: ParamRow)
            if row then
              show_first(row.device, row.param)
              M.focus_param(row.device.id, row.param.key)
            end
          end,
        },
        ["<C-x>"] = {
          desc = "stop showing it first",
          fn = function(row: ParamRow)
            if row then
              M.hide_param(row.device.id, row.param.key)
            end
          end,
        },
      },
    }
  )
end

-- A user preset is a JSON file, `<data dir>/presets/<kind>/<name>.json`, of
-- the device as `Device:snapshot()` gives it plus its name: the plugin's
-- state (base64) and every parameter's value. It loads into the same kind
-- of device in any project. Factory presets are the plugin's own (CLAP
-- preset discovery, `.vstpreset` files, LV2 presets) or, for built-in
-- devices, the tables in `paw/device_presets.tl` (also `paw.params.presets`).

M.factory = presets_module.by_kind
M.menu_size = 16

--- Where presets are kept: `paw.opt.presets_dir`, or `presets` in the data directory.
function M.presets_dir(): string
  local dir = options.opt.presets_dir as string
  if dir and dir ~= "" then
    return dir
  end
  return api.env().data_dir .. "/presets"
end

local function safe(text: string): string
  return (tostring(text):gsub('[/\\:%*%?"<>|%c]', "_"))
end

local function preset_name(name: string): string
  local text = tostring(name or ""):gsub("^%s+", ""):gsub("%s+$", "")
  if text == "" then
    error("a preset needs a name", 3)
  end
  return text
end

local function kind_dir(kind: string): string
  return M.presets_dir() .. "/" .. safe(kind)
end

--- A preset file as `save` writes it.
local record PresetFile
  version: integer
  name: string
  kind: string
  state: string
  params: {string: number}
  overrides: {string: number}
end

local function read_json<T>(path: string): T
  local data = fs.read_json(path)
  if type(data) == "table" then
    return data as T
  end
  return nil
end

local function write_json<T>(path: string, data: T)
  local ok, why = fs.write_json(path, data)
  if not ok then
    error("cannot write " .. why, 3)
  end
end

--- The user's presets for a kind of device, by name: `{ name, path }`.
function M.user_presets(kind: string): {Preset}
  local out: {Preset} = {}
  for _, entry in ipairs(api.read_dir(kind_dir(kind))) do
    if not entry.is_dir and entry.name:match("%.json$") then
      local data = read_json(kind_dir(kind) .. "/" .. entry.name) as PresetFile
      if data and data.kind == kind then
        out[#out + 1] = {
          name = data.name or entry.name:gsub("%.json$", ""),
          path = kind_dir(kind) .. "/" .. entry.name,
          user = true,
        }
      end
    end
  end
  table.sort(out, function(a: Preset, b: Preset): boolean return a.name:lower() < b.name:lower() end)
  return out
end

--- The device's own presets: a plugin's, or a built-in device's from
--- `paw.fx.factory`. `{ name, category, id }`, in the order the plugin gives.
function M.factory_presets(device: DeviceRef): {Preset}
  local d = as_device(device):get()
  if d.format == "builtin" or M.factory[d.kind] then
    local out: {Preset} = {}
    for i, p in ipairs(M.factory[d.kind] or {}) do
      out[i] = {name = p.name, params = p.params, category = ""}
    end
    return out
  end
  local ok, answer = pcall(api.device_call, d.id, "presets", "")
  if not ok then
    return {}
  end
  return api.json_decode(answer) as {Preset} or {}
end

--- Every preset of the device: the user's first, then the factory's.
function M.presets(device: DeviceRef): {Preset}
  local dev = as_device(device)
  local out: {Preset} = {}
  for _, p in ipairs(M.user_presets(dev.kind)) do
    out[#out + 1] = p
  end
  for _, p in ipairs(M.factory_presets(dev)) do
    p.factory = true
    out[#out + 1] = p
  end
  return out
end

--- Save the device as it is now as a user preset. Returns the file's path.
function M.save(device: DeviceRef, name: string): string
  local dev = as_device(device)
  name = preset_name(name)
  local snap = dev:snapshot()
  local path = kind_dir(snap.kind) .. "/" .. safe(name) .. ".json"
  local d = dev:get()
  local file: PresetFile = {
    version = 1,
    name = name,
    kind = snap.kind,
    state = snap.state,
    params = d.params,
    overrides = snap.state and d.overrides or nil,
  }
  write_json(path, file)
  local meta = meta_of(dev:get().meta)
  meta.preset = name
  api.device_set(dev.id, {meta = meta as types.Meta})
  return path
end

--- Delete a preset of a kind of device, by name.
function M.delete(kind: string, name: string)
  local path = kind_dir(kind) .. "/" .. safe(preset_name(name)) .. ".json"
  local ok, err = os.remove(path)
  if not ok then
    error(err, 2)
  end
  if M.default_preset(kind) == name then
    M.set_default(kind, nil)
  end
end

--- Find a preset of the device by name, or take the one given.
local function find(device: Device, preset: string | Preset): Preset
  if preset is Preset then
    return preset
  end
  for _, p in ipairs(M.presets(device)) do
    if p.name == preset then
      return p
    end
  end
  local wanted = tostring(preset):lower()
  for _, p in ipairs(M.presets(device)) do
    if p.name:lower():find(wanted, 1, true) then
      return p
    end
  end
end

--- The values of a built-in device's preset, over what the project set:
--- the preset sets what it names, and the rest stay where they are.
local function builtin_values(d: types.Device, p: Preset): {string: number}
  local by_key: {string: types.ParamInfo} = {}
  local values: {string: number} = {}
  for _, info in ipairs(d.param_info) do
    by_key[info.key] = info
  end
  for key, value in pairs(d.overrides or {}) do
    values[key] = value
  end
  for key, value in pairs(p.params) do
    local info = by_key[key]
    if not info then
      error("preset `" .. p.name .. "` sets `" .. key .. "`, which " .. d.kind .. " does not have", 3)
    end
    values[key] = params.preset_value(info, value)
  end
  return values
end

--- Load a preset into the device by name (the user's first), or one from
--- `paw.fx.presets(device)`. One undo step.
function M.load(device: DeviceRef, preset: string | Preset): Preset
  local dev = as_device(device)
  local p = find(dev, preset)
  if not p then
    error("no preset `" .. tostring(preset) .. "` for " .. dev:get().name, 2)
  end
  local d = dev:get()
  if p.user then
    local data = read_json(p.path) as PresetFile
    if not data then
      error("cannot read " .. p.path, 2)
    end
    api.device_load(
      d.id, {name = p.name, state = data.state, params = data.state and (data.overrides or {}) or data.params or {}}
    )
  elseif p.params then
    api.device_load(d.id, {name = p.name, params = builtin_values(d, p)})
  else
    api.device_load(d.id, {name = p.name, factory = p.id})
  end
  api.undo_label("preset " .. p.name)
  paw.emit("preset.loaded", {id = d.id, name = p.name})
  return p
end

--- The name of the preset the device was last set to, if any.
function M.current(device: DeviceRef): string
  local preset = meta_of(as_device(device):get().meta).preset
  return preset is string and preset or nil
end

--- Load the next (`step` 1) or previous (-1) preset of the device's list.
function M.step(device: DeviceRef, step: integer): Preset
  local dev = as_device(device)
  local list = M.presets(dev)
  if #list == 0 then
    error(dev:get().name .. " has no presets", 2)
  end
  local now = M.current(dev)
  local at = 0
  for i, p in ipairs(list) do
    if p.name == now then
      at = i
    end
  end
  local index = at == 0 and (step > 0 and 1 or #list) or ((at - 1 + step) % #list) + 1
  return M.load(dev, list[index])
end

local function defaults_path(): string
  return M.presets_dir() .. "/defaults.json"
end

--- The preset new instances of a kind start from, if the user marked one.
function M.default_preset(kind: string): string
  local all = read_json(defaults_path()) as {string: string}
  return all and all[kind] or nil
end

--- Mark the preset that new instances of `kind` start from, or none.
function M.set_default(kind: string, name?: string)
  local all = read_json(defaults_path()) as {string: string} or {}
  all[kind] = name
  write_json(defaults_path(), all)
end

-- Favourites, the devices used last, and what was chosen for what was typed
-- are kept in `<state dir>/devices.json`. Typed words starting with `@`
-- filter: `@instrument` `@effect`, `@clap` `@lv2` `@vst3` `@builtin`, `@fav`,
-- or the start of a vendor's name (`@surge`).

local library: M.Library

local function library_path(): string
  return api.env().state_dir .. "/devices.json"
end

--- What is kept about kinds of device across sessions (`favourites`), read once.
function M.library(): M.Library
  if not library then
    library = read_json(library_path()) as M.Library or {}
    library.favourites = type(library.favourites) == "table" and library.favourites or {}
    library.recent = type(library.recent) == "table" and library.recent or {}
    library.picks = type(library.picks) == "table" and library.picks or {}
  end
  return library
end

local function save_library()
  write_json(library_path(), M.library())
end

--- Forget what was read, for tests that change the file underneath.
function M.reload_library()
  library = nil
end

--- True if a kind of device is a favorite.
function M.is_favourite(kind: string): boolean
  return M.library().favourites[kind] == true
end

--- Make a kind of device a favorite, or not. Returns true if it is a favorite now.
function M.toggle_favourite(kind: string): boolean
  local fav = M.library().favourites
  fav[kind] = not fav[kind] or nil
  save_library()
  return fav[kind] == true
end

--- Note that a device was chosen, after `query` was typed if anything.
function M.note_used(kind: string, query?: string)
  local lib = M.library()
  local recent: {string} = {kind}
  for _, k in ipairs(lib.recent) do
    if k ~= kind and #recent < 20 then
      recent[#recent + 1] = k
    end
  end
  lib.recent = recent
  local typed = query and query:lower():gsub("^%s+", ""):gsub("%s+$", "")
  if typed and typed ~= "" then
    lib.picks[typed] = kind
  end
  save_library()
end

local function group(info: DeviceInfo): integer
  return info.favourite and 0 or info.recent and 1 or 2
end

--- Every device that can be added: favourites first, then the ones used
--- last, newest first, then the rest (the kind `wanted` first, see
--- `preferred`; built-in ones first, by name).
function M.device_list(wanted?: string): {DeviceInfo}
  local lib = M.library()
  local recency: {string: integer} = {}
  for i, kind in ipairs(lib.recent) do
    recency[kind] = i
  end
  local out = paw.device_types() as {DeviceInfo}
  for _, info in ipairs(out) do
    info.favourite = lib.favourites[info.kind] == true
    info.recent = recency[info.kind]
  end
  table.sort(
    out,
    function(a: DeviceInfo, b: DeviceInfo): boolean
      if group(a) ~= group(b) then
        return group(a) < group(b)
      end
      if a.recent and b.recent and a.recent ~= b.recent then
        return a.recent < b.recent
      end
      if wanted and group(a) == 2 and (a.category == wanted) ~= (b.category == wanted) then
        return a.category == wanted
      end
      if (a.format == "builtin") ~= (b.format == "builtin") then
        return a.format == "builtin"
      end
      return a.name:lower() < b.name:lower()
    end
  )
  return out
end

--- The line that lists a device: a star for a favorite, then its name and
--- vendor. Then the extension that it came with, if any, its format, and
--- if it is an instrument or an effect.
function M.device_line(info: DeviceInfo): string
  if info.failed then
    return string.format("✗ %-28s %s did not load: %s", info.name, info.format, info.failed)
  end
  return string.format(
    "%s %-28s %-14s %s%s %s",
    info.favourite and "★" or " ",
    info.name,
    info.vendor ~= "" and info.vendor or "—",
    info.from and ("[" .. info.from .. "] ") or "",
    info.format,
    info.category
  )
end

--- Whether a device passes one `@` filter word.
local function passes(info: DeviceInfo, tag: string): boolean
  if tag == "" then
    return true
  end
  local function starts(text: string): boolean
    return text ~= nil and text:lower():sub(1, #tag) == tag
  end
  if tag == "fav" or tag == "favourite" or tag == "favorite" then
    return info.favourite
  end
  if starts(info.format) or starts(info.category) or starts(info.from) then
    return true
  end
  if tag == "instr" or tag == "inst" then
    return info.category == "instrument"
  end
  if tag == "fx" then
    return info.category == "effect"
  end
  for word in (info.vendor or ""):gmatch("%S+") do
    if starts(word) then
      return true
    end
  end
  return false
end

--- The kind of device that a part probably needs next. "instrument" is
--- for a part that makes sound from MIDI and has no instrument yet.
--- "effect" is for the other parts (a part with an instrument, the
--- master, a part of audio).
function M.preferred(part_id: integer): string
  if not part_id or songmaster.is(part_id) then
    return "effect"
  end
  local part = objects.part(part_id)
  if not part then
    return "effect"
  end
  local category: {string: string} = {}
  for _, info in ipairs(paw.device_types()) do
    category[info.kind] = info.category
  end
  for _, device in ipairs(part:devices()) do
    if category[device:get().kind] == "instrument" then
      return "effect"
    end
  end
  for _, clip in ipairs(api.clip_list(part_id)) do
    if clip.kind ~= "midi" then
      return "effect"
    end
  end
  return "instrument"
end

--- How well the typed text `typed` matches the name of an item in the
--- device picker. The picker adds it to the match of the whole line, so a
--- match in the name counts for more than a match that needs the rest of
--- the line. The whole name, or its start, counts for the most. Gives 0
--- when the name doesn't match.
function M.name_rank(name: string, typed: string): number
  local in_name = paw.pick.match(typed, name)
  if not in_name then
    return 0
  end
  local score = 1000 + in_name
  name, typed = name:lower(), typed:lower()
  if name == typed then
    score = score + 5000
  elseif name:sub(1, #typed) == typed then
    score = score + 2000
  end
  return score
end

--- How well a device matches the typed text, or nil when it does not match.
--- The `@` words filter. The other words must match the whole line, and
--- `name_rank` weighs the name. The device selected last time for the same
--- words comes first. A device of the category `wanted` (see `preferred`)
--- comes before the others.
function M.rank(info: DeviceInfo, query: string, line?: string, wanted?: string): number
  local words: {string} = {}
  for word in query:gmatch("%S+") do
    local tag = word:match("^@(.*)$")
    if tag then
      if not passes(info, tag:lower()) then
        return nil
      end
    else
      words[#words + 1] = word
    end
  end
  local rest = table.concat(words, " ")
  -- A plugin that did not load shows only to who asks for it, below each device.
  if info.failed then
    local matched = rest ~= "" and paw.pick.match(rest, info.name)
    return matched and matched - 1000000 or nil
  end
  local score: number = 0
  if rest ~= "" then
    local matched = paw.pick.match(rest, line or M.device_line(info))
    if not matched then
      return nil
    end
    score = matched + M.name_rank(info.name, rest)
  end
  if info.favourite then
    score = score + 10
  end
  if wanted and info.category == wanted then
    score = score + 5
  end
  local q = query:lower():gsub("^%s+", ""):gsub("%s+$", "")
  if q ~= "" and M.library().picks[q] == info.kind then
    score = score + 100000
  end
  return score
end

local record Scored
  info: DeviceInfo
  score: number
end

--- The devices that match `query`, best first, at most `limit`. The "Add a
--- device" box of the window shows this list.
function M.search(query?: string, limit?: integer, wanted?: string): {DeviceInfo}
  local out: {Scored} = {}
  for _, info in ipairs(M.device_list(wanted)) do
    local score = M.rank(info, query or "", nil, wanted)
    if score then
      out[#out + 1] = {info = info, score = score}
    end
  end
  if query and query:match("%S") then
    table.sort(
      out,
      function(a: Scored, b: Scored): boolean
        if a.score ~= b.score then
          return a.score > b.score
        end
        return #a.info.name < #b.info.name
      end
    )
  end
  local list: {DeviceInfo} = {}
  for i = 1, math.min(limit or 40, #out) do
    list[i] = out[i].info
  end
  return list
end

--- The device the preset commands act on: the one selected in the inspector
--- (its row stays where it was when another view has the keys).
function M.target(): Device
  local device = inspector():selected()
  if not device then
    paw.notify("no device here: add one with `a` in the devices view", "warn")
  end
  return device
end

--- A line of the preset picker.
local function preset_line(p: Preset, current: string, default: string): string
  local mark = p.name == default and "★" or " "
  local now = p.name == current and "●" or " "
  local source = p.user and "user" or "factory"
  local category = p.category and p.category ~= "" and "  " .. p.category or ""
  return string.format("%s%s %-32s %s%s", now, mark, p.name, source, category)
end

--- Choose a preset of the device in a picker and load it.
function M.pick(which?: DeviceRef)
  local device = which and as_device(which) or M.target()
  if not device then
    return
  end
  local d = device:get()
  local list = M.presets(device)
  local current, default = M.current(device), M.default_preset(d.kind)
  local spec: contracts.PickSource<Preset> = {
    title = "Presets · " .. d.name,
    items = list,
    empty = "No presets for " .. d.name .. " yet. `:preset.save <name>` keeps how it is now.",
    format = function(p: Preset): string return preset_line(p, current, default) end,
    on_choose = function(p: Preset)
      local ok, err = pcall(M.load, device, p) as (boolean, string)
      if not ok then
        return paw.notify(messages.reason(err), "error")
      end
      paw.notify(d.name .. ": " .. p.name)
    end,
    audition_key = "presets",
    audition = function(p: Preset): contracts.Hearing<Preset>
      paw.audition.try(function() M.load(device, p) end)
      return {
        label = p.name .. " · " .. paw.audition.through(d.part),
        keep = function() paw.notify(d.name .. ": " .. p.name) end,
      }
    end,
    actions = {
      ["<C-s>"] = {
        desc = "default for new ones",
        fn = function(p: Preset)
          if not p then
            return
          end
          M.set_default(d.kind, p.name)
          paw.notify(p.name .. " is what new " .. d.name .. " devices start from")
        end,
      },
    },
    preview = function(p: Preset): {string | contracts.PageLine}
      local lines: {string | contracts.PageLine} = {
        {text = p.name, style = "Title"},
        "",
        p.user and ("user preset  " .. p.path) or "factory preset",
      }
      if p.category and p.category ~= "" then
        lines[#lines + 1] = "in " .. p.category
      end
      if p.name == default then
        lines[#lines + 1] = "new " .. d.name .. " devices start from it"
      end
      return lines
    end,
  }
  paw.pick(spec)
end

--- The words of a command joined by spaces, or nil for none.
local function words_of(ctx: Context): string
  if ctx.args[1] == nil then
    return nil
  end
  local words: {string} = {}
  for _, word in ipairs(ctx.args) do
    words[#words + 1] = tostring(word)
  end
  return table.concat(words, " ")
end

local type DeviceAction = function(device: Device, ctx: Context)

local function with_device(fn: DeviceAction): function(ctx: Context)
  return function(ctx: Context)
    local device = M.target()
    if not device then
      return
    end
    local ok, err = pcall(fn, device, ctx) as (boolean, string)
    if not ok then
      paw.notify(messages.reason(err), "error")
    end
  end
end

local function preset_save(device: Device, ctx: Context)
  local function save(name: string)
    if not name or name == "" then
      return
    end
    local ok, path = pcall(M.save, device, name)
    if not ok then
      return paw.notify(messages.reason(path), "error")
    end
    paw.notify("saved the preset “" .. name .. "” (" .. path .. ")")
  end
  local name = words_of(ctx)
  if name then
    return save(name)
  end
  paw.ui.input({prompt = "Preset name: ", text = M.current(device) or ""}, save)
end

local function preset_default(device: Device, ctx: Context)
  local kind = device.kind
  local name = words_of(ctx) or M.current(device)
  if name == "none" then
    M.set_default(kind, nil)
    return paw.notify("new " .. device:get().name .. " devices start as the plugin makes them")
  end
  if not name then
    name = "Default"
    M.save(device, name)
  end
  M.set_default(kind, name)
  paw.notify("new " .. device:get().name .. " devices start from “" .. name .. "”")
end

local function param_last(ctx: Context)
  local last = M.last_touched
  if not (last and pcall(api.device_get, last.device)) then
    return paw.notify("no parameter touched yet: move one in a plugin's window, or here", "warn")
  end
  local d = api.device_get(last.device)
  paw.cursor.set_part(d.part)
  paw.ui.focus("inspector")
  M.focus_param(last.device, last.param)
  local what = ctx.args[1]
  if what == "automate" then
    objects.device(last.device):automate(last.param)
    paw.notify("automating " .. d.name .. " · " .. last.param)
  elseif what == "learn" and M.learn then
    M.learn(last.device, last.param)
  elseif what == "show" then
    M.show_param(last.device, last.param)
  end
end

--- A part by name, by its place in the list, or by id.
local function part_named(text: string): Part
  local n = math.tointeger(tonumber(text))
  local rows = paw.groups.rows()
  if n and rows[n] then
    return objects.part(rows[n])
  end
  return objects.part(text)
end

local function to_part(copy: boolean): function(ctx: Context)
  return function(ctx: Context)
    local device = M.target()
    if not device then
      return
    end
    local name = words_of(ctx) or ""
    local part = name ~= "" and part_named(name) or nil
    if not part then
      return paw.notify("usage: device." .. (copy and "copy_to" or "move_to") .. " <part name or number>", "warn")
    end
    if copy then
      objects.restore_device(device:snapshot(), part)
    else
      device:move(#part:devices() + 1, part)
    end
    paw.notify(device:get().name .. (copy and " copied to " or " moved to ") .. part.name)
  end
end

--- Where each line of the card's preset menu goes: a place in the list of
--- presets, or "all" for the picker.
local menu_map: {integer: integer | string} = {}

--- The gestures of the window's device card: the same, for the device clicked.
local function setup_gestures()
  local A = gestures.act
  function A.drop_device(id: integer, part: integer, copy?: boolean)
    local device = objects.device(id)
    local d = device:get()
    local target = objects.part(part)
    if copy then
      objects.restore_device(device:snapshot(), target)
    elseif d.part ~= part then
      device:move(#target:devices() + 1, target)
    end
  end
  function A.place_device(id: integer, index: integer, copy?: boolean)
    local device = objects.device(id)
    local d = device:get()
    if copy then
      objects.restore_device(device:snapshot(), d.part, index)
    else
      device:move(d.index < index and index - 1 or index)
    end
  end
  function A.preset_step(id: integer, step: integer)
    local ok, err = pcall(M.step, id, step) as (boolean, string)
    if not ok then
      paw.notify(messages.reason(err), "warn")
    end
  end
  function A.preset_menu(id: integer): {string}
    local device = objects.device(id)
    local current, default = M.current(device), M.default_preset(device.kind)
    local list = M.presets(device)
    local at = 1
    for i, p in ipairs(list) do
      if p.name == current then
        at = i
      end
    end
    local first = math.max(1, math.min(at - math.floor(M.menu_size / 2), #list - M.menu_size + 1))
    local out: {string} = {}
    menu_map = {}
    for i, p in ipairs(list) do
      if p.user or (i >= first and i < first + M.menu_size) then
        out[#out + 1] = (p.name == current and "● " or "")
          .. p.name
          .. (p.user and "" or "  · factory")
          .. (p.name == default and "  ★" or "")
        menu_map[#out] = i
      end
    end
    if #out < #list then
      out[#out + 1] = "All " .. #list .. " presets…"
      menu_map[#out] = "all"
    end
    return out
  end
  function A.preset_choose(id: integer, index: integer)
    local at = menu_map[index] or index
    if at == "all" then
      M.select(id)
      return M.pick(id)
    end
    local p = M.presets(id)[at as integer]
    if not p then
      return
    end
    local ok, err = pcall(M.load, id, p) as (boolean, string)
    if not ok then
      paw.notify(messages.reason(err), "error")
    end
  end
  function A.search_devices(query: string): {gestures.DeviceFound}
    local out: {gestures.DeviceFound} = {}
    for i, info in ipairs(M.search(query, 40, M.preferred(paw.cursor.part_id()))) do
      out[i] = {
        kind = info.kind,
        line = (info.favourite and "★ " or "")
          .. info.name
          .. (info.vendor ~= "" and "  · " .. info.vendor or "")
          .. "  · "
          .. info.format
          .. " "
          .. info.category,
      }
    end
    return out
  end
  function A.toggle_favourite(kind: string): boolean
    return M.toggle_favourite(kind)
  end
  function A.device_command(id: integer, line: string)
    M.select(id)
    paw.commands.exec(line)
  end
end

--- Define the commands for devices. The runtime calls this once at start.
function M.setup()
  local command = paw.command
  command(
    "preset",
    with_device(
      function(device: Device, ctx: Context)
        local name = words_of(ctx)
        if not name then
          return M.pick(device)
        end
        local p = M.load(device, name)
        paw.notify(device:get().name .. ": " .. p.name)
      end
    ),
    {
      desc = "Load a preset into the device: `preset Soft pad`; with no name, choose in a picker (yours first, then the factory's)",
    }
  )
  command(
    "preset.save",
    with_device(preset_save),
    {desc = "Save the device as it is now as a preset of yours: `preset.save Warm`"}
  )
  command(
    "preset.next",
    with_device(
      function(device: Device, ctx: Context)
        local p = M.step(device, ctx.count or 1)
        paw.notify(device:get().name .. ": " .. p.name)
      end
    ),
    {desc = "Load the device's next preset"}
  )
  command(
    "preset.prev",
    with_device(
      function(device: Device, ctx: Context)
        local p = M.step(device, -(ctx.count or 1))
        paw.notify(device:get().name .. ": " .. p.name)
      end
    ),
    {desc = "Load the device's previous preset"}
  )
  command(
    "preset.default",
    with_device(preset_default),
    {desc = "New devices of this kind start from this preset (or the one named); `preset.default none` stops that"}
  )
  command(
    "preset.delete",
    with_device(
      function(device: Device, ctx: Context)
        local name = words_of(ctx) or M.current(device)
        if not name then
          return paw.notify("usage: preset.delete <name>", "warn")
        end
        M.delete(device.kind, name)
        paw.notify("deleted the preset “" .. name .. "”")
      end
    ),
    {desc = "Delete one of your presets of this device: `preset.delete Warm`"}
  )

  command(
    "param",
    with_device(function(device: Device) M.pick_param(device) end),
    {
      desc = "Find a parameter of the device by name and select it; `Ctrl-s` in the list also shows it first on its card",
    }
  )
  command(
    "param.last",
    param_last,
    {
      desc = "Go to the parameter last touched; `param.last automate`, `param.last learn` or `param.last show` act on it",
    }
  )

  paw.keymap.set("f", "param", {view = "inspector", desc = "Find a parameter by name"})
  paw.keymap.set("t", "param.last", {view = "inspector", desc = "The parameter last touched"})

  command(
    "device.copy_to",
    to_part(true),
    {desc = "Copy the device, with its state, to the end of another part: `device.copy_to Bass`, `device.copy_to 3`"}
  )
  command(
    "device.move_to", to_part(false), {desc = "Move the device to the end of another part: `device.move_to Bass`"}
  )
  setup_gestures()
end

--- Put the cursor of the devices view, and so the inspector, on a device
--- of the cursor part.
function M.select(id: integer)
  inspector():show(id)
end

return M
