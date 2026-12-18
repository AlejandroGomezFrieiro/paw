-- `paw.audio`: which audio devices are open, and what each part takes in.
--
--   paw.audio.devices()                         -- { outputs = {...}, inputs = {...}, output, input }
--   paw.audio.use({ output = "UR22", input = "UR22", buffer = 128 })
--   paw.audio.levels()                          -- each input channel's level, 0 to 1
--   paw.audio.choices(part)                    -- what a part's input can be, for a menu or a picker
--   paw.audio.choose(part, choice)             -- take one of them
--
-- The lists and what each choice means live here, so that the terminal and
-- the window offer the same and mean the same by it.
local api = require("paw.api")
local objects = require("paw.objects")
local reads = require("paw.reads")
local routes = require("paw.routes")
local type types = require("paw.types")

local type Part = objects.Part

local record M
  --- What a choice of a part's input sets. A field that is nil does not
  --- change; `false` clears it.
  record InputValue
    input: string
    midi_port: string | boolean
    midi_channel: integer | boolean
    midi_out: string | boolean
    midi_out_channel: integer | boolean
    midi_out_form: types.MidiOutForm
  end
  --- A choice of a part's input: its heading (`group`), its text,
  --- whether it is the current one, and what it sets.
  record InputChoice
    group: string
    label: string
    checked: boolean
    value: InputValue
  end
  --- A choice of the audio devices, as `InputChoice` is of an input.
  record EngineChoice
    group: string
    label: string
    checked: boolean
    value: types.AudioUseOptions
  end

  --- Every device the system offers: `outputs` and `inputs`, each a list of
  --- `{ name, id, channels, sample_rate, min_block, max_block }`, and the
  --- names of the `output` and `input` that are open.
  devices: function(): types.AudioDevices
  --- The level of each of the input device's channels, as linear gain.
  levels: function(): {number}
  --- Block sizes offered where the device is chosen.
  blocks: {integer}
  --- The name of a device, made short enough for a part header. The name
  --- of the maker goes when a model number follows it, and a number at the
  --- end also goes.
  ---   "Steinberg UR22mkII 0" → "UR22mkII", "Bose NC 700 HP" → "Bose NC 700 HP"
  short: function(name?: string): string
  --- The input device's short name, or nil when there is none.
  device: function(): string
end

--- A part, or its id.
local type PartRef = integer | Part

--- Whether the engine (or a list of its devices) has no sound device: the
--- null backend, or the stepped backend of the tests.
local function no_device(backend: string): boolean
  return backend == "null" or backend == "step"
end

M.devices = api.audio_devices

--- Open other devices. `output` and `input` are a name or a part of a name
--- (`"default"` for the default of the system). `buffer` is in frames (0
--- for the value of the device). `rate` is in Hz (0 for the value of the
--- device). `backend` is the sound system (`"auto"`, `"pipewire"`, `"alsa"`,
--- `"jack"`). The values that you do not give do not change. The choice is
--- for this computer, and paw keeps it for the next run. A name that
--- matches nothing is an error.
function M.use(opts?: types.AudioUseOptions)
  api.audio_use(opts or {})
end

M.levels = api.input_levels
M.blocks = {32, 64, 128, 256, 512, 1024, 2048}
M.short = api.device_short
M.device = api.input_device_short

--- What a part takes in, in a few words: `UR22mkII · 1/2` for audio,
--- `MIDI · Keystation · ch 1` for MIDI from one port. Nil for a part that
--- takes nothing in particular: no audio, and MIDI from everywhere. The
--- head of the part names it so.
function M.label(t: types.Part): string
  return api.part_input_label(t.id)
end

--- The level of the sound at the audio input of a part, 0 to 1. The part
--- does not have to be armed or monitored. 0 for a part without
--- an audio input.
function M.level(t: types.Part): number
  reads.note("level")
  if not t.input then
    return 0
  end
  return api.input_level(t.input)
end

--- The engine's load as shown: its average, when that was taken, and the
--- value last given out.
local record Load
  average: number
  at: number
  shown: number
end
local shown_load: Load = {shown = 0}

--- How busy the engine is, 0 to 1, as the status line and all frontends
--- show it. It is the load of its blocks, averaged over about one second,
--- in steps of 2.5%. It changes only when the average leaves the step that
--- shows. The load of one block changes all the time, more on a busy
--- computer. If paw showed each change, the terminal would draw it again,
--- and each window would draw a frame for it. `cpu` is the load that the
--- caller read (`api.engine_get().cpu`), if the caller has it.
function M.load(cpu?: number): number
  cpu = cpu or api.engine_get().cpu or 0
  local now = api.now()
  if shown_load.at then
    shown_load.average = shown_load.average + (cpu - shown_load.average) * (
      1 - math.exp(-math.max(0, now - shown_load.at) / 1000)
    )
  else
    shown_load.average = cpu
  end
  shown_load.at = now
  if math.abs(shown_load.average - shown_load.shown) > 0.025 then
    shown_load.shown = math.floor(shown_load.average * 40 + 0.5) / 40
  end
  return shown_load.shown
end

local function id_of(part: PartRef): integer
  if part is Part then
    return part.id
  end
  return part
end

--- All the possible inputs of a part, in order, under three headings
--- (`group`). "audio" is none, each channel of the input device, and each
--- pair of adjacent channels. "midi" is all ports, or one. "channel" is
--- all MIDI channels, or one. Each is `{ group, label, checked, value }`.
--- Give it to `M.choose`. A saved choice that is not available now is also
--- in the list, marked as not found. So you can see it and change it.
function M.choices(part: PartRef): {M.InputChoice}
  local t = api.part_get(id_of(part))
  local out: {M.InputChoice} = {}
  local function add(group: string, label: string, value: M.InputValue, checked: boolean)
    out[#out + 1] = {group = group, label = label, value = value, checked = checked and true or false}
  end
  local device = M.device()
  local n = api.engine_get().input_channels
  add("audio", "No audio input", {input = "none"}, t.input == nil)
  local listed: {string: boolean} = {}
  for ch = 1, n do
    listed[tostring(ch)] = true
    add("audio", device .. " · " .. ch, {input = tostring(ch)}, t.input == tostring(ch))
  end
  for ch = 1, n - 1 do
    local spec = ch .. "/" .. ch + 1
    listed[spec] = true
    add("audio", device .. " · " .. spec, {input = spec}, t.input == spec)
  end
  if t.input and not listed[t.input] then
    add(
      "audio", (device or "input") .. " · " .. t.input .. " (the device has no such channel)", {input = t.input}, true
    )
  end

  local midi: types.MidiInput = t.midi_input or {}
  add("midi", "All MIDI ports", {midi_port = false}, not midi.port)
  local seen = false
  for _, port in ipairs(paw.midi.inputs()) do
    seen = seen or port.name == midi.port
    add("midi", port.name, {midi_port = port.name}, port.name == midi.port)
  end
  if midi.port and not seen then
    add("midi", midi.port .. " (not connected)", {midi_port = midi.port}, true)
  end
  add("channel", "Every channel", {midi_channel = false}, not midi.channel)
  for ch = 1, 16 do
    add("channel", "Channel " .. ch, {midi_channel = ch}, midi.channel == ch)
  end

  local sent: types.MidiOutput = t.midi_output or {}
  add("midi_out", "None", {midi_out = false}, not sent.port)
  local found = false
  for _, port in ipairs(paw.midi.outputs()) do
    found = found or port.name == sent.port
    add("midi_out", port.name, {midi_out = port.name}, port.name == sent.port)
  end
  if sent.port and not found then
    add("midi_out", sent.port .. " (not connected)", {midi_out = sent.port}, true)
  end
  add("midi_out_channel", "Each message's own", {midi_out_channel = false}, not sent.channel)
  for ch = 1, 16 do
    add("midi_out_channel", "Channel " .. ch, {midi_out_channel = ch}, sent.channel == ch)
  end
  for _, form in ipairs(routes.midi_out_form_order) do
    local label = routes.midi_out_forms[form]
    add("midi_out_form", label:sub(1, 1):upper() .. label:sub(2), {midi_out_form = form}, (sent.form or "auto") == form)
  end
  return out
end

--- Who takes an input of a part, for a message: the part's name, or
--- `Part/Lane` when the part has two or more lanes of that kind (`kind`
--- is "audio" or "midi"), as the input goes to the first of them.
function M.owner(part: Part, kind: string): string
  local first: types.ClipLane
  local n = 0
  for _, lane in ipairs(paw.lanes.clip_lanes(part.id)) do
    if lane.kind == kind then
      first, n = first or lane, n + 1
    end
  end
  return n >= 2 and (part.name .. "/" .. first.name) or part.name
end

--- A port or a channel that a choice sets: `false` for none, nil for no change.
local function chosen<T>(value: T | boolean, was: T): T
  if value == nil then
    return was
  end
  if value == false then
    return nil
  end
  return value as T
end

--- Use a choice from `M.choices` (or its `value`). A part hears a MIDI
--- port or channel only when it has no audio input. So a MIDI choice
--- removes the audio input.
function M.choose(part: PartRef, choice: M.InputChoice)
  local id = id_of(part)
  local value = choice.value or choice as M.InputValue
  if value.input then
    api.part_set(id, {input = value.input})
  end
  if value.midi_port ~= nil or value.midi_channel ~= nil then
    local midi: types.MidiInput = api.part_get(id).midi_input or {}
    local port = chosen(value.midi_port, midi.port)
    local channel = chosen(value.midi_channel, midi.channel)
    api.part_set(id, {input = "none"})
    if port or channel then
      api.part_set(id, {midi_input = {port = port, channel = channel}})
    else
      api.part_set(id, "midi_input", nil)
    end
  end
  if value.midi_out ~= nil or value.midi_out_channel ~= nil or value.midi_out_form ~= nil then
    local sent: types.MidiOutput = api.part_get(id).midi_output or {}
    local port = chosen(value.midi_out, sent.port)
    local channel = chosen(value.midi_out_channel, sent.channel)
    local form = value.midi_out_form or sent.form
    if port then
      api.part_set(id, {midi_output = {port = port, channel = channel, form = form, members = sent.members}})
    else
      api.part_set(id, "midi_output", nil)
    end
  end
end

--- The engine in a few words, for the transport bar: `pipewire · UR22mkII · 48 kHz`.
function M.summary(): string
  local e = api.engine_get()
  if e.lost then
    return "lost: " .. (M.short(e.lost.device) or e.lost.device) .. " · no sound"
  end
  local parts: {string} = {e.backend}
  local out = M.short(e.device)
  if not no_device(e.backend) and out then
    parts[#parts + 1] = out
  end
  parts[#parts + 1] = string.format("%g kHz", e.sample_rate / 1000)
  return table.concat(parts, " · ")
end

--- Sample rate, block size and latencies in one line.
function M.timing(): string
  local e = api.engine_get()
  local block = e.block > 0 and e.block or e.buffer_size
  local parts: {string} = {string.format("%g kHz", e.sample_rate / 1000)}
  parts[#parts + 1] = block > 0 and (block .. " frames") or "block set by the device"
  if not no_device(e.backend) then
    parts[#parts + 1] = string.format("in %.1f ms", e.input_latency)
    parts[#parts + 1] = string.format("out %.1f ms", e.output_latency)
  end
  return table.concat(parts, " · ")
end

--- The choices of the devices, under the headings (`group`) "output",
--- "input", "block", "rate" and "backend" (the sound system). Each is
--- `{ group, label, checked, value }` for `M.choose_engine`. The `info`
--- lines are data that you cannot select.
function M.engine_choices(): {M.EngineChoice}
  local list = M.devices()
  local out: {M.EngineChoice} = {}
  local function add(group: string, label: string, value?: types.AudioUseOptions, checked?: boolean)
    out[#out + 1] = {group = group, label = label, value = value, checked = checked and true or false}
  end
  add("info", list.backend .. " · " .. M.timing())
  add("output", "System default", {output = "default"}, list.output_id == "" and not no_device(list.backend))
  for _, d in ipairs(list.outputs) do
    add(
      "output",
      string.format("%s  (%d ch)", d.name, d.channels),
      {output = d.name},
      d.name == list.output and list.output_id ~= ""
    )
  end
  add("input", "System default", {input = "default"}, list.input_id == "" and not no_device(list.backend))
  for _, d in ipairs(list.inputs) do
    add("input", string.format("%s  (%d ch)", d.name, d.channels), {input = d.name}, d.name == list.input)
  end
  local e = api.engine_get()
  add("block", "Device's own", {buffer = 0}, list.buffer_size == 0)
  for _, frames in ipairs(M.blocks) do
    add(
      "block",
      string.format("%d frames (%.1f ms)", frames, frames * 1000 / e.sample_rate),
      {buffer = frames},
      list.buffer_size == frames
    )
  end
  for _, rate in ipairs(list.rates or {}) do
    add("rate", string.format("%g kHz", rate / 1000), {rate = rate}, list.sample_rate == rate)
  end
  for _, name in ipairs(list.backends or {}) do
    add("backend", name == "auto" and "Automatic (the first that works)" or name, {backend = name}, name == e.backend)
  end
  return out
end

--- Take a choice from `M.engine_choices` (or its `value`).
function M.choose_engine(choice: M.EngineChoice)
  local value = choice.value or choice as types.AudioUseOptions
  if not value or next(value as {string: integer | string}) == nil then
    return
  end
  M.use(value)
  local e = api.engine_get()
  paw.notify(string.format("audio: %s → %s, %s", e.input_device, e.device, M.timing()))
end

local group_names: {string: string} = {
  audio = "audio",
  midi = "MIDI",
  channel = "MIDI channel",
  midi_out = "MIDI out",
  midi_out_channel = "out channel",
  midi_out_form = "out form",
}

--- An item of the picker of a part's inputs: to monitor, or a choice.
local record InputItem
  label: string
  monitor: boolean
  choice: M.InputChoice
end

--- A picker of the inputs of a part (`I` on a part): monitoring first,
--- then each choice of `M.choices`. With `groups` (`{ "midi", "channel" }`),
--- only those choices: the MIDI input, as step input opens it.
function M.pick(which: PartRef, groups?: {string})
  local only: {string: boolean}
  if groups then
    only = {}
    for _, g in ipairs(groups) do
      only[g] = true
    end
  end
  local part: Part
  if which is Part then
    part = which
  else
    part = objects.part(which)
  end
  local items: {InputItem} = {}
  local t = part:get()
  if not only then
    items[1] = {label = (t.monitor and "● " or "○ ") .. "Monitor: hear the input without arming", monitor = true}
  end
  for _, choice in ipairs(M.choices(part)) do
    if not only or only[choice.group] then
      items[#items + 1] = {label = choice.label, choice = choice}
    end
  end
  paw.pick(
    {
      title = "Input of " .. t.name,
      items = items,
      format = function(item: InputItem): string
        if item.monitor then
          return item.label
        end
        local choice = item.choice
        return string.format("%s %-13s %s", choice.checked and "●" or " ", group_names[choice.group], choice.label)
      end,
      on_choose = function(item: InputItem)
        if item.monitor then
          part.monitor = not part.monitor
          return paw.notify(part.name .. (part.monitor and ": monitoring its input" or ": not monitoring"))
        end
        local choice = item.choice
        M.choose(part, choice)
        if choice.group:find("^midi_out") then
          return paw.notify(part.name .. " → " .. routes.midi_out_text(part:get()))
        end
        local kind = choice.group == "audio" and "audio" or "midi"
        paw.notify(M.owner(part, kind) .. " ← " .. (M.label(part:get()) or "MIDI from every port"))
      end,
    }
  )
end

return M
