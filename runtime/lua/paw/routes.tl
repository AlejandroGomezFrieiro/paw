-- Routes between parts besides outputs and sends: side-chains, which a
-- device on one part takes from another, and the further output pairs of
-- a device with several (a drum plugin with a pair per drum).
--
--   comp:set_sidechain(kick)                -- the bass's compressor listens to the kick
--   comp:set_sidechain(kick, { pre = true }) -- before the kick's fader, pan and mute
--   kit:set_output(2, kick_part)           -- the kit's second pair plays there
--   paw.routes.spread(kit)                  -- a part for each pair
--   paw.routes.feeds(a, b)                  -- whether a's sound reaches b
--   :device.sidechain Kick                  -- the devices view's device
--   :device.output 2 Kick   :device.spread
local api = require("paw.api")
local messages = require("paw.messages")
local objects = require("paw.objects")
local type types = require("paw.types")
local type commands = require("paw.commands")

local type Part = objects.Part
local type Device = objects.Device

--- The part of `paw.fx` (paw/fx.lua, not in Teal yet) that the commands call.
local record Fx
  target: function(): Device
end

local function fx(): Fx
  return paw.fx as Fx
end

local record M
  --- A part that a device can listen to: its id and its name.
  record Source
    id: integer
    name: string
  end
  --- An output pair of a device: its number, its name, and the part that
  --- it plays into, with that part's name.
  record Output
    pair: integer
    name: string
    target: integer
    target_name: string
  end
  --- What a MIDI output sends where the port takes no MIDI 2.0, by the
  --- name `part.midi_output.form` has for it, in words.
  midi_out_forms: {string: string}
  --- The names of `midi_out_forms`, in the order a menu shows them.
  midi_out_form_order: {types.MidiOutForm}
end

--- A part by itself, its id, or its name.
local type PartRef = integer | string | Part

--- Where each part's sound goes next, by id: its output (the master, 0,
--- without one), its sends, where its devices' further output pairs play,
--- and the parts of the devices that listen to it.
local function edges(): {integer: {integer}}
  local out: {integer: {integer}} = {}
  for _, id in ipairs(api.part_list({all = true})) do
    out[id] = out[id] or {}
  end
  for _, id in ipairs(api.part_list({all = true})) do
    local t = api.part_get(id)
    table.insert(out[id], t.output or 0)
    for _, send in ipairs(t.sends or {}) do
      table.insert(out[id], send.target)
    end
    for _, to in ipairs(t.pairs_into or {}) do
      table.insert(out[id], to)
    end
    for _, source in ipairs(t.listens or {}) do
      if out[source] then
        table.insert(out[source], id)
      end
    end
  end
  return out
end

--- Every part reachable from `start` along `next`, as a set of ids.
local function walk(next_of: {integer: {integer}}, start: integer): {integer: boolean}
  local seen: {integer: boolean} = {}
  local stack: {integer} = {start}
  while #stack > 0 do
    for _, id in ipairs(next_of[table.remove(stack)] or {}) do
      if not seen[id] then
        seen[id] = true
        stack[#stack + 1] = id
      end
    end
  end
  return seen
end

--- The parts a part's sound reaches, directly or through others, as a set
--- of ids: by outputs, sends and side-chains.
function M.reached(from: integer): {integer: boolean}
  return walk(edges(), from)
end

--- The parts a part may route to: those of its place, the song or its
--- subproject (the parts of a subproject route only to each other).
function M.peers(part: integer): {integer}
  local ok, t = pcall(api.part_get, part)
  return api.part_list({nest = ok and t.nest or nil})
end

--- The parts whose sound reaches a part, as a set of ids.
function M.reaching(into: integer): {integer: boolean}
  local back: {integer: {integer}} = {}
  for from, list in pairs(edges()) do
    for _, to in ipairs(list) do
      back[to] = back[to] or {}
      table.insert(back[to], from)
    end
  end
  return walk(back, into)
end

--- True if the sound of `from` goes to `into`.
function M.feeds(from: integer, into: integer): boolean
  return M.reached(from)[into] == true
end

--- The parts that a device can listen to, `{ id, name }` each, in the
--- order of the part list. Its own part, the master and the parts that
--- its part feeds are not in the list.
function M.sidechain_sources(device: integer): {M.Source}
  local part = api.device_get(device).part
  local reached = M.reached(part)
  local out: {M.Source} = {}
  for _, id in ipairs(api.part_list({all = true})) do
    if id ~= part and not reached[id] then
      out[#out + 1] = {id = id, name = api.part_get(id).name}
    end
  end
  return out
end

--- What a device listens to, as text: a node of its chain (`@in`, `@3 EQ`),
--- or the name of the part, with `pre` when it takes the sound before the
--- fader. Nil if it listens to nothing.
function M.sidechain_text(d: types.Device): string
  return paw.chain.key_text(d)
end

--- Let a device listen to a node of its chain: `"in"` for the input of the
--- chain, a node's id, or nil for no node.
function M.set_tap(device: integer, from: integer | string)
  local d = api.device_get(device)
  paw.chain.tap(paw.chain.of({part = d.part}), device, from)
end

--- A part by itself, its id, or its name (the first whose name holds it);
--- nil for "none", "" or nil. Errors when there is no such part.
local function part_of(part: PartRef): integer | Part
  if not (part is string) then
    return part
  end
  if part == "" or part:lower() == "none" then
    return nil
  end
  local found = objects.part(part)
  if not found then
    for _, id in ipairs(api.part_list({all = true})) do
      if api.part_get(id).name:lower():find(part:lower(), 1, true) then
        return objects.part(id)
      end
    end
    error("no part `" .. part .. "`", 0)
  end
  return found
end

--- Set a device's side-chain by a part, a part's id or name ("none" or
--- nil for none), and `pre`. Errors say why it cannot be.
function M.set_sidechain(device: integer, part?: PartRef, pre?: boolean)
  objects.device(device):set_sidechain(part_of(part), {pre = pre})
end

--- The output pairs of a device: `{ pair, name, target, target_name }`
--- each, the main pair (pair 1, on its own part) first. Empty for a
--- device with one pair.
function M.outputs(device: integer): {M.Output}
  local d = api.device_get(device)
  local out: {M.Output} = {}
  for pair, name in ipairs(d.ports and d.ports.outputs or {}) do
    local target = pair > 1 and (d.outputs or {})[tostring(pair)] or nil
    local ok, t = pcall(api.part_get, target or d.part)
    out[pair] = {pair = pair, name = name, target = target, target_name = target and ok and t.name or nil}
  end
  return out
end

--- Play a device's output pair `pair` (2 and on) into a part (a part, its
--- id or name; nil or "none" for nowhere). Errors say why it cannot be.
function M.set_output(device: integer, pair: integer | string, part?: PartRef)
  local number = math.floor(tonumber(pair) or 0)
  if number < 2 then
    error("output pairs from 2 on can be routed; the first plays on the device's part", 0)
  end
  local outputs: {string: integer} = {}
  for key, to in pairs(api.device_get(device).outputs or {}) do
    outputs[tostring(key)] = to
  end
  local target = part_of(part)
  if target is Part then
    outputs[tostring(number)] = target.id
  else
    outputs[tostring(number)] = target
  end
  if next(outputs) == nil then
    api.device_set(device, "outputs", nil)
  else
    api.device_set(device, {outputs = outputs as {integer | string: integer}})
  end
end

--- Make a part for each output pair of a device that plays nowhere yet,
--- with the name of the pair, and send the pair there. paw puts the new
--- parts and the part of the device in a group (or in the group of the
--- part of the device). The part of the device cannot be the group,
--- because its pairs feed the new parts, which would then feed it again.
--- Returns the new parts.
function M.spread(device: integer): {Part}
  local d = api.device_get(device)
  local made: {Part} = {}
  local part = objects.part(d.part)
  local at = part.index
  for _, out in ipairs(M.outputs(device)) do
    if out.pair > 1 and not out.target then
      at = at + 1
      local t = objects.add_part({name = out.name, index = at})
      M.set_output(device, out.pair, t)
      made[#made + 1] = t
    end
  end
  if #made == 0 then
    return made
  end
  local group = paw.groups.of(part)
  if group then
    for _, t in ipairs(made) do
      paw.groups.add(t, group)
    end
  else
    local members: {Part} = {part}
    for _, t in ipairs(made) do
      members[#members + 1] = t
    end
    paw.groups.make(members, part.name .. " outputs")
  end
  return made
end

M.midi_out_forms = {
  auto = "MIDI 2.0 where the port takes it, else plain MIDI 1.0",
  plain = "plain MIDI 1.0",
  mpe = "MPE: a channel to each note, with its own bend",
  cc14 = "MIDI 1.0 with 14-bit controllers",
}
M.midi_out_form_order = {"auto", "plain", "mpe", "cc14"}

--- Where a part sends MIDI, as text: `Synth · channel 2 · MPE`, or "no MIDI output".
function M.midi_out_text(t: types.Part): string
  local out = t.midi_output
  if not out then
    return "no MIDI output"
  end
  local form: string
  if out.form and out.form ~= "auto" then
    form = out.form == "cc14" and "14-bit" or (out.form as string):upper()
  end
  return out.port .. (out.channel and " · channel " .. out.channel or "") .. (form and " · " .. form or "")
end

--- Send the MIDI of a part to the port named `name` (or some of its
--- name, "none" for none). `channel` is 1 to 16, or nil for the channel of
--- each message. `form` applies where the port does not accept MIDI 2.0
--- (a key of `M.midi_out_forms`, nil keeps the current form). MPE uses
--- `members` channels (nil for 15).
function M.set_midi_out(part: integer, name: string, channel?: integer, form?: string, members?: integer)
  if name == "none" or name == "" then
    return api.part_set(part, "midi_output", nil)
  end
  local was: types.MidiOutput = api.part_get(part).midi_output or {}
  form = form or was.form as string
  if form ~= nil and not M.midi_out_forms[form] then
    error("a MIDI output's form is auto, plain, mpe or cc14", 0)
  end
  members = members or (form == "mpe" and was.members or nil)
  local port = name
  for _, p in ipairs(paw.midi.outputs()) do
    if p.name == name then
      port = p.name
      break
    end
    if p.name:lower():find(name:lower(), 1, true) and port == name then
      port = p.name
    end
  end
  api.part_set(
    part,
    {
      midi_output = {port = port, channel = channel, form = form as types.MidiOutForm, members = members},
    }
  )
end

--- The words of a command from the `from`th on, joined by spaces.
local function words_of(args: commands.Args, from?: integer): string
  local words: {string} = {}
  for i = from or 1, #args do
    words[#words + 1] = tostring(args[i])
  end
  return table.concat(words, " ")
end

local function warn(err: string)
  paw.notify(messages.reason(err), "warn")
end

--- A choice of the key of a device: a node of its chain (`tap`), a part
--- (`id`), or none.
local record KeyChoice
  name: string
  tap: integer | string
  id: integer
end

--- A part that an output pair can play into; no `id` for nowhere.
local record PartChoice
  id: integer
  name: string
end

local function device_sidechain(ctx: commands.Context)
  local device = fx().target()
  if not device then
    return
  end
  local pre_arg = ctx.args.pre
  local pre = pre_arg ~= nil and pre_arg ~= "0" and pre_arg ~= "false"
  local function hears(from: integer): boolean
    for _, id in ipairs(paw.chain.tap_sources({part = device:get().part}, device.id)) do
      if id == from then
        return true
      end
    end
    return false
  end
  local function set_tap(from: integer | string)
    if from is integer and not hears(from) then
      local source = paw.chain.tap_text({part = device:get().part}, from)
      local text = "%s cannot take its key from %s: it comes later in the signal, or holds the device"
      return warn(string.format(text, device.name, source))
    end
    local ok, err = pcall(M.set_tap, device.id, from) as (boolean, string)
    if not ok then
      return warn(err)
    end
  end
  local function set(part: integer | string)
    local none = part == nil or (part is string and part:lower() == "none")
    if none and device:get().tap then
      set_tap(nil)
      return paw.notify(device.name .. " listens to its own input")
    end
    local ok, err = pcall(M.set_sidechain, device.id, part, pre) as (boolean, string)
    if not ok then
      return warn(err)
    end
    local text = M.sidechain_text(device:get())
    paw.notify(text and device.name .. " listens to " .. text or device.name .. " listens to its own input")
  end
  local name = words_of(ctx.args)
  local tap = name:match("^@(%w+)$")
  if tap then
    return set_tap(tap == "in" and "in" or math.tointeger(tonumber(tap)) or tap)
  end
  if name ~= "" then
    return set(name)
  end
  local h: types.ChainOwner = {part = device:get().part}
  local items: {KeyChoice} = {{name = "None: its own input"}, {tap = "in", name = "@in  the input of the chain"}}
  for _, from in ipairs(paw.chain.tap_sources(h, device.id)) do
    items[#items + 1] = {tap = from, name = paw.chain.tap_text(h, from)}
  end
  for _, source in ipairs(M.sidechain_sources(device.id)) do
    items[#items + 1] = {id = source.id, name = source.name}
  end
  paw.pick(
    {
      title = "Key of " .. device.name,
      items = items,
      format = function(t: KeyChoice): string return t.name end,
      on_choose = function(t: KeyChoice)
        if t.tap then
          return set_tap(t.tap)
        end
        set(t.id)
      end,
    }
  )
end

local function device_output(ctx: commands.Context)
  local device = fx().target()
  if not device then
    return
  end
  local outputs = M.outputs(device.id)
  if #outputs < 2 then
    return paw.notify(device.name .. " has one output pair", "warn")
  end
  local function set(pair: integer, part: integer | string)
    local ok, err = pcall(M.set_output, device.id, pair, part) as (boolean, string)
    if not ok then
      return warn(err)
    end
    local out = M.outputs(device.id)[pair]
    paw.notify(string.format("%s %s → %s", device.name, out.name, out.target_name or "not heard"))
  end
  local function choose_part(pair: integer)
    local items: {PartChoice} = {{name = "Nowhere: not heard"}}
    local reaching = M.reaching(device:get().part)
    for _, id in ipairs(M.peers(device:get().part)) do
      if id ~= device:get().part and not reaching[id] then
        items[#items + 1] = {id = id, name = api.part_get(id).name}
      end
    end
    paw.pick(
      {
        title = outputs[pair].name .. " of " .. device.name .. " into",
        items = items,
        format = function(t: PartChoice): string return t.name end,
        on_choose = function(t: PartChoice) set(pair, t.id) end,
      }
    )
  end
  local pair = math.tointeger(tonumber(ctx.args[1]))
  if pair then
    local name = words_of(ctx.args, 2)
    if name == "" then
      return choose_part(pair)
    end
    return set(pair, name)
  end
  local items: {M.Output} = {}
  for i = 2, #outputs do
    items[#items + 1] = outputs[i]
  end
  paw.pick(
    {
      title = "Outputs of " .. device.name,
      items = items,
      format = function(o: M.Output): string
        return string.format("%-3d %-24s → %s", o.pair, o.name, o.target_name or "not heard")
      end,
      on_choose = function(o: M.Output) choose_part(o.pair) end,
    }
  )
end

local function device_spread()
  local device = fx().target()
  if not device then
    return
  end
  local ok, made = pcall(M.spread, device.id)
  if not ok then
    return warn(made as string)
  end
  paw.notify(
    #made == 0 and "every output pair of " .. device.name .. " already plays somewhere"
      or string.format("%d output pairs of %s on parts of their own", #made, device.name)
  )
end

local function part_midi_out(ctx: commands.Context)
  local part = paw.cursor.part()
  if not part then
    return paw.notify("no part here", "warn")
  end
  local words: {string} = {}
  for _, word in ipairs(ctx.args) do
    words[#words + 1] = tostring(word)
  end
  local form: string
  local channel: integer
  for _ = 1, 2 do
    local last = words[#words]
    if #words > 1 and M.midi_out_forms[last] then
      form = table.remove(words)
    elseif #words > 1 and tonumber(last) then
      channel = math.tointeger(tonumber(table.remove(words)))
    end
  end
  local name = table.concat(words, " ")
  if name == "" then
    paw.commands.exec("part.input")
    return
  end
  local members = math.tointeger(tonumber(ctx.args.members))
  local ok, err = pcall(M.set_midi_out, part.id, name, channel, form, members) as (boolean, string)
  if not ok then
    return warn(err)
  end
  paw.notify(part.name .. " → " .. M.midi_out_text(part:get()))
end

--- Define the commands for sends and sidechains. The runtime calls this once at start.
function M.setup()
  local command = paw.command

  command(
    "device.sidechain",
    device_sidechain,
    {
      desc = "Let the device listen to a key: a node of its chain (`device.sidechain @in`, `device.sidechain @3`) "
        .. "or another part (`device.sidechain Kick`, `device.sidechain Kick pre=1` before its fader); "
        .. "`device.sidechain none`; alone, choose from a list",
      complete = {"parts"},
    }
  )

  command(
    "device.output",
    device_output,
    {
      desc = "Play one of the device's further output pairs into a part: `device.output 2 Kick`, "
        .. "`device.output 2 none`; alone, choose from a list",
    }
  )

  command(
    "device.spread",
    device_spread,
    {
      desc = "Spread the device's output pairs over new parts, named after them and grouped with its part",
    }
  )

  paw.keymap.set("O", "device.output", {view = "inspector", desc = "Route the device's further output pairs"})

  command(
    "part.midi_out",
    part_midi_out,
    {
      desc = "Send what the part plays to a MIDI port: `part.midi_out Synth 2` (channel 2), "
        .. "`part.midi_out Synth` (each message's own channel), `part.midi_out Synth mpe` (a channel to each note, "
        .. "where the port takes no MIDI 2.0; or `plain`, `cc14`, `auto`), `part.midi_out none`; alone, the input list",
      complete = function(): {string}
        local words: {string} = {"none"}
        for _, port in ipairs(paw.midi.outputs()) do
          words[#words + 1] = port.name
        end
        return words
      end,
    }
  )
end

return M
