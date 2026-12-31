-- The listings of the project that are edited as text (paw/textbuf.tl):
--
--   paw://parts             a part a line: name, volume, pan, flags, output, group, colour, devices
--   paw://sends              a send a line: from, to, level, before or after the fader
--   paw://marks              a mark or region a line: where, name, letter, part, kind, hold, note, where it ends
--
-- Each kind reads the project into lines of fields two spaces apart, reads
-- a line back into fields, and turns what changed into the steps of a
-- plan. A line reads back as the same fields it was written from, so a
-- line left alone is no change, whatever the project rounds.
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type MarksModule = require("paw.marks")
local type util = require("paw.util")
local api = paw.api
local tb = paw.textbuf
local quote, unquote, cells = tb.quote, tb.unquote, tb.cells

local type TextContext = contracts.TextContext
local type PlanState = contracts.PlanState
local type PlanStep = contracts.PlanStep
local type Value = string | number | boolean

--- The name of a part (`paw.api.part_get` with a key).
local part_field = api.part_get as function(id: integer, key: string): string

--- Set one field of a part, or empty it with nil, as `paw.api.part_set`
--- with a key does.
local function part_set(id: integer, key: string, value: Value)
  if value == nil then
    api.part_set(id, key, nil)
  else
    api.part_set(id, {[key] = value} as types.PartChanges)
  end
end

--- A part, as a line of `paw://parts` reads it.
local record PartItem is contracts.TextItem
  id: integer
  part: types.Part
end

--- What a line of `paw://parts` says.
local record PartFields
  name: string
  vol: number
  pan: number
  mute: boolean
  solo: boolean
  armed: boolean
  head: boolean
  devices: {string}
  out: string
  group: string
  color: string
end

--- A send, as a line of `paw://sends` reads it.
local record SendItem is contracts.TextItem
  id: string
  from: types.Part
  send: types.Send
end

--- What a line of `paw://sends` says.
local record SendFields
  from: string
  to: string
  level: number
  pre: boolean
end

--- A mark or a region, as a line of `paw://marks` reads it.
local record MarkItem is contracts.TextItem
  id: integer
  mark: MarksModule.Mark
  region: types.Region
end

--- What a line of `paw://marks` says.
local record MarkFields
  beat: number
  name: string
  letter: string
  finish: number
  color: string
  part: integer
  note: string
  kind: string
  seconds: number
  hold: boolean
end

local function arrow(): string
  return paw.opt.ascii and "->" or "→"
end
local function chain(): string
  return paw.opt.ascii and ">" or "▸"
end

local function fmt(v: number): string
  local text = string.format("%.1f", v)
  if text == "-0.0" then
    text = "0.0"
  end
  return text
end

local function db_text(v: number): string
  return v <= -119.95 and "-inf" or fmt(v)
end

local function parse_db(given: string, what: string): number
  local text = given:gsub("%s*[dD][bB]$", "")
  if text == "-inf" or text == "-∞" then
    return -120
  end
  local v = tonumber(text)
  if not v then
    error(what .. " is in dB, like " .. what .. " -6", 0)
  end
  if v < -120 or v > 24 then
    error(what .. " is from -inf to +24 dB", 0)
  end
  return v
end

local function pan_text(p: number): string
  local n = math.floor(math.abs(p) * 100 + 0.5)
  if n == 0 then
    return "C"
  end
  return (p < 0 and "L" or "R") .. tostring(n)
end

local function parse_pan(text: string): number
  local up = text:upper()
  if up == "C" or up == "CENTRE" or up == "CENTER" or up == "0" then
    return 0
  end
  local side, n = up:match("^([LR])%s*(%d+%.?%d*)$")
  local v: number
  if side then
    v = tonumber(n) * (side == "L" and -1 or 1)
  else
    v = tonumber(text)
  end
  if not v then
    error("pan is C, L and a percentage or R and one: pan L30", 0)
  end
  if math.abs(v) > 100 then
    error("pan goes as far as L100 and R100", 0)
  end
  return v / 100
end

--- A part's name, or nil for one that is gone.
local function part_name(id: integer): string
  if id == nil then
    return nil
  end
  local ok, t = pcall(api.part_get, id)
  return ok and t.name or nil
end

-- paw://parts -------------------------------------------------------------------------

local PART_FIELDS = "the name first, then vol, pan, flags (M S R), out, group, in, color and " .. chain() .. " devices"

local function parse_part(text: string): PartFields, string
  local list = cells(text)
  if #list == 0 then
    return nil, "an empty line"
  end
  local f: PartFields = {
    name = unquote(list[1].text),
    vol = 0,
    pan = 0,
    mute = false,
    solo = false,
    armed = false,
    head = false,
    devices = {},
  }
  if f.name == "" then
    return nil, "a part needs a name"
  end
  for i = 2, #list do
    local cell = list[i].text
    local key, value = cell:match("^(%S+)%s+(.+)$")
    -- `▸` is three bytes: it cannot go in a set of characters.
    local rest = cell:match("^▸%s*(.*)$") or cell:match("^>%s*(.*)$")
    if rest then
      for part in (rest .. ","):gmatch("%s*(.-)%s*,") do
        if part ~= "" then
          f.devices[#f.devices + 1] = part
        end
      end
    elseif key == "vol" then
      f.vol = parse_db(value, "vol")
    elseif key == "pan" then
      f.pan = parse_pan(value)
    elseif key == "out" then
      f.out = unquote(value)
      if f.out:lower() == "master" then
        f.out = nil
      end
    elseif key == "in" then
      f.group = unquote(value)
    elseif key == "color" or key == "colour" then
      if value:lower() ~= "none" then
        if not value:match("^#%x%x%x%x%x%x$") then
          return nil, "a colour is #rrggbb, like color #ff9e64"
        end
        f.color = value:lower()
      end
    elseif cell == "group" then
      f.head = true
    elseif cell:match("^[MSRmsr%-]+$") and #cell <= 3 then
      local up = cell:upper()
      f.mute, f.solo, f.armed = up:find("M") ~= nil, up:find("S") ~= nil, up:find("R") ~= nil
    else
      return nil, "`" .. cell .. "` is not a field: " .. PART_FIELDS
    end
  end
  return f
end

local function device_names(t: types.Part): {string}
  local out: {string} = {}
  for i, id in ipairs(t.devices) do
    local ok, d = pcall(api.device_get, id)
    out[i] = ok and d.name or "?"
  end
  return out
end

--- What a device's name or kind names, of the devices there are: its kind.
local function device_kind(name: string): string
  local lower = name:lower()
  local known = paw.device_types()
  for _, info in ipairs(known) do
    if info.kind:lower() == lower then
      return info.kind
    end
  end
  for _, info in ipairs(known) do
    if (info.name or ""):lower() == lower then
      return info.kind
    end
  end
end

--- The parts of a plan's lines by name, to resolve `out` and `in`.
local function resolver(lines: {contracts.TextLine<PartFields>}, what: string): function(
  name: string, row: integer
): contracts.TextLine<PartFields>
  local by_name: {string: {contracts.TextLine<PartFields>}} = {}
  for _, e in ipairs(lines) do
    local key = e.fields.name
    by_name[key] = by_name[key] or {}
    table.insert(by_name[key], e)
  end
  return function(name: string, row: integer): contracts.TextLine<PartFields>
    local list = by_name[name]
    -- A narrowed window lists its scope's parts: the others are named as they are.
    if not list and paw.scope.limits_parts() then
      for _, id in ipairs(api.part_list()) do
        if part_field(id, "name") == name and not paw.scope.contains(id) then
          list = list or {}
          list[#list + 1] = {id = id, fields = {name = name, head = paw.groups.is_group(id) or nil}}
        end
      end
    end
    if not list then
      error(string.format("line %d: no part `%s` in the list for %s", row, name, what), 0)
    end
    if #list > 1 then
      error(string.format("line %d: %d parts are called `%s`: name them apart first", row, #list, name), 0)
    end
    return list[1]
  end
end

--- The part that a line is, or that its step made.
local function id_of(id: integer | string, row: integer, st: PlanState): integer
  if id ~= nil then
    return id as integer
  end
  return st.made[row] as integer
end

local parts_kind: contracts.TextKind<PartItem, PartFields> = {
  title = function(): string return "Parts" end,
  dry_run = true,
  keywords = {vol = true, pan = true, out = true, ["in"] = true, color = true, group = true},
  hint = "edit the parts and `:w` · `dd` deletes, `yyp` copies one with its devices, `cw` renames, <C-a> on a number, <CR> its devices",
  style = function(cell: string, i: integer): string
    if i == 1 then
      return "PartName"
    end
    if cell:match("^[MSR%-]+$") and #cell <= 3 then
      return cell:find("M") and "Mute" or cell:find("S") and "Solo" or cell:find("R") and "Armed" or "Faint"
    end
    if cell:match("^▸") or cell:match("^>") then
      return "DeviceName"
    end
  end,
  read = function(): {PartItem}, string
    local out: {PartItem} = {}
    -- In a narrowed window, the parts of its scope: the others are left as they are.
    for i, id in ipairs(paw.scope.parts()) do
      out[i] = {id = id, part = api.part_get(id)}
    end
    return out
  end,
  format = function(item: PartItem): {string}
    local t = item.part
    local group = paw.groups.of(t.id)
    -- A member sounding through its group says so with `in` alone.
    local out = t.output and t.output ~= group and part_name(t.output)
    local names = device_names(t)
    return {
      quote(t.name),
      "vol " .. db_text(t.volume),
      "pan " .. pan_text(t.pan),
      (t.mute and "M" or "-") .. (t.solo and "S" or "-") .. (t.armed and "R" or "-"),
      out and "out " .. quote(out) or "",
      paw.groups.is_group(t.id) and "group" or "",
      group and "in " .. quote(part_name(group)) or "",
      t.color and "color " .. t.color or "",
      #names > 0 and chain() .. " " .. table.concat(names, ", ") or "",
    }
  end,
  parse = parse_part,
  open = function(_: TextContext, line: contracts.TextLine<PartFields>)
    if not line.id then
      return paw.notify("a new part has no part graph yet: `:w` makes it first", "warn")
    end
    tb.open(require("paw.graph_text").address(line.id as integer), {here = true})
  end,
  plan = function(ch: contracts.TextChanges<PartFields>): {PlanStep}, string
    local steps: {PlanStep} = {}
    local resolve = resolver(ch.lines, "`out` or `in`")
    local function step(text: string, run?: function(st: PlanState), quiet?: boolean)
      steps[#steps + 1] = {text = text, run = run, quiet = quiet}
    end

    -- What the lines name must be there when the plan is applied.
    for _, e in ipairs(ch.lines) do
      local f = e.fields
      if f.out then
        resolve(f.out, e.row)
      end
      if f.group then
        local g = resolve(f.group, e.row)
        if not g.fields.head then
          error(string.format("line %d: `%s` is not a group: give its line `group`", e.row, f.group), 0)
        end
        if g == e then
          error(string.format("line %d: a group cannot be inside itself", e.row), 0)
        end
      end
      if e.base and not tb.same(f.devices as util.Data, e.base.devices as util.Data) then
        error(
          string.format(
            "line %d: a part's devices are edited in paw://part/<name>/devices (Enter on its line)", e.row
          ),
          0
        )
      end
      if not e.base then
        for _, name in ipairs(f.devices) do
          if not device_kind(name) then
            error(string.format("line %d: no device `%s`", e.row, name), 0)
          end
        end
      end
    end
    for _, e in ipairs(ch.lines) do
      if e.base and e.base.head and not e.fields.head then
        for _, m in ipairs(ch.lines) do
          if m.fields.group == e.fields.name then
            error(string.format("line %d: `%s` still has parts in it (line %d)", e.row, e.fields.name, m.row), 0)
          end
        end
      end
    end

    for _, d in ipairs(ch.deleted) do
      local t = api.part_get(d.id as integer)
      step(
        string.format(
          "delete %s (%s, %s)", quote(t.name), paw.util.amount(#t.devices, "device"), paw.util.amount(#t.clips, "clip")
        ),
        function() api.part_remove(d.id as integer) end
      )
    end

    -- What is set on a part from its line, but `out` and `in`, which wait
    -- until every part is made.
    local function set_fields(e: contracts.TextChange<PartFields>, keys: {string})
      local f = e.fields
      local texts: {{string, function(st: PlanState)}} = {}
      local function run_set(key: string, value: Value): function(st: PlanState)
        return function(st: PlanState) part_set(id_of(e.id, e.row, st), key, value) end
      end
      local function flag(key: string): boolean
        return key == "mute" and f.mute or key == "solo" and f.solo or key == "armed" and f.armed
      end
      for _, key in ipairs(keys) do
        if key == "name" then
          texts[#texts + 1] = {
            string.format("rename %s → %s", quote(e.base.name), quote(f.name)), run_set("name", f.name)
          }
        elseif key == "vol" then
          texts[#texts + 1] = {
            string.format(
              "%s: volume %s → %s dB", quote(f.name), e.base and db_text(e.base.vol) or "0.0", db_text(f.vol)
            ),
            run_set("volume", f.vol),
          }
        elseif key == "pan" then
          texts[#texts + 1] = {
            string.format("%s: pan %s → %s", quote(f.name), e.base and pan_text(e.base.pan) or "C", pan_text(f.pan)),
            run_set("pan", f.pan),
          }
        elseif key == "mute" or key == "solo" or key == "armed" then
          local word = key == "armed" and "armed" or key
          texts[#texts + 1] = {
            string.format("%s: %s %s", quote(f.name), word, flag(key) and "on" or "off"), run_set(key, flag(key))
          }
        elseif key == "color" then
          texts[#texts + 1] = {
            string.format("%s: colour %s", quote(f.name), f.color or "none"), run_set("color", f.color)
          }
        elseif key == "head" then
          texts[#texts + 1] = {
            string.format("%s: %s", quote(f.name), f.head and "becomes a group" or "is a group no more"),
            function(st: PlanState)
              local id = id_of(e.id, e.row, st)
              api.node_set(paw.graph.head(id), {role = f.head and "bus" or "strip"})
            end,
          }
        end
      end
      for _, pair in ipairs(texts) do
        step(pair[1], pair[2])
      end
    end

    for _, e in ipairs(ch.changed) do
      set_fields(e, e.keys)
    end

    -- Copies and new parts, where their lines are.
    local made: {contracts.TextLine<PartFields>} = {}
    for _, e in ipairs(ch.lines) do
      if e.copy_of then
        local t = api.part_get(e.copy_of as integer)
        made[#made + 1] = e
        step(
          string.format(
            "copy %s as %s (%s, %s)",
            quote(t.name),
            quote(e.fields.name),
            paw.util.amount(#t.devices, "device"),
            paw.util.amount(#t.clips, "clip")
          ),
          function(st: PlanState)
            local snap = paw.part(e.copy_of as integer):snapshot()
            -- The parts the original's further output pairs play into stay the original's.
            for _, device in ipairs(snap.devices) do
              device.outputs = nil
            end
            -- The copy is what its line says: where it plays and which group
            -- it is in are set with the others' below.
            snap.name, snap.volume, snap.pan, snap.color = e.fields.name, e.fields.vol, e.fields.pan, e.fields.color
            snap.mute, snap.output = e.fields.mute, nil
            local part = paw.restore_part(snap)
            st.made[e.row] = part.id
            if e.fields.solo then
              api.part_set(part.id, {solo = true})
            end
            if e.fields.armed then
              api.part_set(part.id, {armed = true})
            end
            api.node_set(paw.graph.head(part.id), {role = e.fields.head and "bus" or "strip"})
            api.part_set(part.id, "parent", nil)
          end
        )
      elseif not e.id then
        local f = e.fields
        local kinds: {string} = {}
        for _, name in ipairs(f.devices) do
          kinds[#kinds + 1] = device_kind(name)
        end
        step(
          string.format("add %s%s", quote(f.name), #kinds > 0 and " with " .. table.concat(kinds, ", ") or ""),
          function(st: PlanState)
            local part = paw.add_part({name = f.name, volume = f.vol, pan = f.pan, color = f.color})
            st.made[e.row] = part.id
            local flags: {string: boolean} = {mute = f.mute, solo = f.solo, armed = f.armed}
            for key, value in pairs(flags) do
              if value then
                part_set(part.id, key, true)
              end
            end
            if f.head then
              api.node_set(paw.graph.head(part.id), {role = "bus"})
            end
            for _, kind in ipairs(kinds) do
              part:add_device(kind)
            end
          end
        )
      end
    end

    -- Outputs and groups, now that every part is there.
    for _, e in ipairs(ch.lines) do
      local f, base = e.fields, e.base
      local new = not base or e.copy_of ~= nil
      if new and f.group or (base and not e.copy_of and f.group ~= base.group) then
        local g = f.group and resolve(f.group, e.row)
        step(
          f.group and string.format("%s: into the group %s", quote(f.name), quote(f.group))
            or string.format("%s: out of the group %s", quote(f.name), quote(base.group)),
          function(st: PlanState)
            local id = id_of(e.id, e.row, st)
            if g then
              paw.groups.add(id, id_of(g.id, g.row, st))
            else
              paw.groups.remove(id, true)
            end
          end
        )
      end
      if new and f.out or (base and not e.copy_of and f.out ~= base.out) then
        local o = f.out and resolve(f.out, e.row)
        step(
          string.format("%s: output → %s", quote(f.name), f.out and quote(f.out) or "master"),
          function(st: PlanState)
            local id = id_of(e.id, e.row, st)
            local to = o and id_of(o.id, o.row, st)
            if not to and f.group then
              local g = resolve(f.group, e.row)
              to = id_of(g.id, g.row, st)
            end
            part_set(id, "output", to)
          end
        )
      end
    end

    -- The order of the lines, if it is not the order the parts are in.
    if ch.moved or #made > 0 or #ch.added > 0 then
      for _, e in ipairs(ch.moves) do
        step(string.format("move %s from %d to %d", quote(e.fields.name), e.from, e.place))
      end
      step(
        "order the parts as the lines are",
        function(st: PlanState)
          -- In a narrowed window, its parts keep the place in the list they had.
          local i = 0
          local first = paw.scope.limits_parts() and paw.scope.parts()[1]
          for k, id in ipairs(first and api.part_list() or {}) do
            if id == first then
              i = k - 1
            end
          end
          for _, e in ipairs(ch.lines) do
            local id = id_of(e.id, e.row, st)
            if id then
              i = i + 1
              api.part_move(id, i)
            end
          end
        end,
        true
      )
    end
    return steps
  end,
}
tb.kind("parts", parts_kind)

-- paw://sends --------------------------------------------------------------------------------

local function parse_send(text: string): SendFields, string
  local list = cells(text)
  if #list == 0 then
    return nil, "an empty line"
  end
  local f: SendFields = {from = unquote(list[1].text), level = 0, pre = false}
  for i = 2, #list do
    local cell = list[i].text
    local to = cell:match("^→%s*(.+)$") or cell:match("^%->%s*(.+)$") or cell:match("^to%s+(.+)$")
    if to then
      f.to = unquote(to)
    elseif cell == "pre" or cell == "post" then
      f.pre = cell == "pre"
    elseif cell:match("^[%-%+%d%.]") then
      f.level = parse_db(cell, "a send's level")
    else
      return nil,
        "`"
          .. cell
          .. "` is not a field: the part it is from, "
          .. arrow()
          .. " the part it goes to, the level in dB, pre or post"
    end
  end
  if not f.to then
    return nil, "a send goes somewhere: " .. arrow() .. " and a part's name"
  end
  return f
end

--- A part of the project by its name, or an error that says what is wrong.
local function project_part(name: string, row: integer): integer
  if name:lower() == "master" then
    error(string.format("line %d: a send goes to a part, not the master", row), 0)
  end
  local found: {integer} = {}
  for _, id in ipairs(api.part_list()) do
    if part_field(id, "name") == name then
      found[#found + 1] = id
    end
  end
  if #found == 0 then
    error(string.format("line %d: no part `%s`", row, name), 0)
  end
  if #found > 1 then
    error(string.format("line %d: %d parts are called `%s`: name them apart first", row, #found, name), 0)
  end
  return found[1]
end

local function send_text(f: SendFields): string
  return quote(f.from) .. " " .. arrow() .. " " .. quote(f.to)
end

local sends_kind: contracts.TextKind<SendItem, SendFields> = {
  title = function(): string return "Sends" end,
  keywords = {},
  hint = "edit the sends and `:w` · `yyp` and change the target to add one, `dd` removes, <C-a> and <C-x> on the level",
  style = function(cell: string, i: integer): string
    if i == 1 then
      return "PartName"
    end
    if cell:match("^→") or cell:match("^%->") then
      return "PartRoute"
    end
    if cell == "pre" then
      return "Accent"
    end
    if cell == "post" then
      return "Faint"
    end
  end,
  read = function(): {SendItem}, string
    local out: {SendItem} = {}
    for _, id in ipairs(api.part_list()) do
      local t = api.part_get(id)
      local seen: {string: integer} = {}
      for _, s in ipairs(t.sends or {}) do
        local key = tostring(id) .. ">" .. tostring(s.target)
        seen[key] = (seen[key] or 0) + 1
        out[#out + 1] = {id = key .. (seen[key] > 1 and "#" .. tostring(seen[key]) or ""), from = t, send = s}
      end
    end
    return out
  end,
  format = function(item: SendItem): {string}
    local s = item.send
    return {
      quote(item.from.name),
      arrow() .. " " .. quote(part_name(s.target) or "?"),
      db_text(s.level) .. " dB",
      s.pre and "pre" or "post",
    }
  end,
  parse = parse_send,
  plan = function(ch: contracts.TextChanges<SendFields>): {PlanStep}, string
    local steps: {PlanStep} = {}
    -- The sends each part the plan touches ends with, from the lines.
    local touched: {integer: {types.Send}} = {}
    local order: {integer} = {}
    local function touch(id: integer)
      if not touched[id] then
        touched[id] = {}
        order[#order + 1] = id
      end
    end
    for _, d in ipairs(ch.deleted) do
      touch(project_part(d.base.from, d.row or 0))
      steps[#steps + 1] = {text = "remove the send " .. send_text(d.base)}
    end
    for _, e in ipairs(ch.changed) do
      touch(project_part(e.base.from, e.row))
      touch(project_part(e.fields.from, e.row))
      local f, b = e.fields, e.base
      if f.from ~= b.from or f.to ~= b.to then
        steps[#steps + 1] = {text = "move the send " .. send_text(b) .. " to " .. send_text(f)}
      end
      if f.level ~= b.level then
        steps[#steps + 1] = {text = string.format("%s: %s → %s dB", send_text(f), db_text(b.level), db_text(f.level))}
      end
      if f.pre ~= b.pre then
        steps[#steps + 1] = {text = send_text(f) .. ": " .. (f.pre and "before the fader" or "after the fader")}
      end
    end
    for _, e in ipairs(ch.lines) do
      local from = project_part(e.fields.from, e.row)
      project_part(e.fields.to, e.row)
      if not e.base or e.copy_of then
        touch(from)
        steps[#steps + 1] = {
          text = string.format(
            "add a send %s at %s dB%s",
            send_text(e.fields),
            db_text(e.fields.level),
            e.fields.pre and ", before the fader" or ""
          ),
        }
      end
    end
    for _, e in ipairs(ch.lines) do
      local from = project_part(e.fields.from, e.row)
      if touched[from] then
        table.insert(
          touched[from], {target = project_part(e.fields.to, e.row), level = e.fields.level, pre = e.fields.pre or nil}
        )
      end
    end
    for _, id in ipairs(order) do
      local sends = touched[id]
      for _, s in ipairs(sends) do
        if s.target == id then
          error("a part cannot send to itself: " .. part_name(id), 0)
        end
      end
      steps[#steps + 1] = {
        text = "the sends of " .. quote(part_name(id)),
        quiet = true,
        run = function()
          -- The list the project gives is marked as one, so that it stays a
          -- list when it is empty.
          local list = api.part_get(id).sends
          for i = #list, 1, -1 do
            list[i] = nil
          end
          for i, send in ipairs(sends) do
            list[i] = send
          end
          api.part_set(id, {sends = list})
        end,
      }
    end
    return steps
  end,
}
tb.kind("sends", sends_kind)

-- paw://marks ---------------------------------------------------------------------------------

--- `bar.beat`, with hundredths of a beat when it is not on one.
local function position_text(beat: number): string
  local bar, b, frac = api.tempo_bbt(beat)
  local part = math.floor(frac * 100 + 0.5)
  if part >= 100 then
    part = 99
  end
  if part == 0 then
    return string.format("%d.%d", bar + 1, b + 1)
  end
  return string.format("%d.%d.%02d", bar + 1, b + 1, part)
end

local function parse_position(text: string): number
  local bar, beat, part = text:match("^(%d+)%.?(%d*)%.?(%d*)$")
  if not bar or tonumber(bar) < 1 then
    error("a position is bar.beat, like 5.1, or bar.beat.hundredths", 0)
  end
  local at = paw.time.bar_start(math.tointeger(tonumber(bar)))
  local _, den = api.tempo_signature(at)
  local unit = 4 / (den or 4)
  return at + ((tonumber(beat) or 1) - 1 + (tonumber(part) or 0) / 100) * unit
end

local function part_text(id: integer): string
  local ok, part = pcall(api.part_get, id)
  if ok and part then
    return quote(part.name)
  end
  return tostring(id)
end

local function parse_mark_part(text: string): integer
  local name = unquote(text)
  for _, id in ipairs(api.part_list({nest = paw.marks.timeline()})) do
    if api.part_get(id).name == name then
      return id
    end
  end
  local id = tonumber(name)
  if id and id == math.floor(id) then
    return math.floor(id)
  end
  error("no part `" .. name .. "`", 0)
end

local FIELD_WORDS = "where it is, the name, 'a, part, note, kind, hold, to and where a region ends, color"

--- The fields of one cell after the place, put on `f`; nil and why when it is not one.
--- The note of a mark as a cell: in quotes when it has a space, on one line.
local function note_text(note: string): string
  local text = note:gsub("\n", " ")
  if text:find("%s") then
    return '"' .. (text:gsub('"', '\\"')) .. '"'
  end
  return quote(text)
end

local function parse_field(f: MarkFields, cell: string, named: boolean): boolean, boolean, string
  local word, rest = cell:match("^(%a+)%s+(.+)$")
  local letter = cell:match("^'(%a)$")
  if letter then
    f.letter = letter
  elseif word == "to" then
    local ok, finish = pcall(parse_position, rest)
    if not ok then
      return nil, false, tostring(finish)
    end
    f.finish = finish
  elseif word == "color" or word == "colour" then
    if not rest:match("^#%x%x%x%x%x%x$") and rest:lower() ~= "none" then
      return nil, false, "a color is #rrggbb"
    end
    f.color = rest:lower() ~= "none" and rest:lower() or nil
  elseif word == "part" then
    local ok, id = pcall(parse_mark_part, rest)
    if not ok then
      return nil, false, tostring(id)
    end
    f.part = id
  elseif word == "note" then
    f.note = unquote(rest)
  elseif word == "kind" then
    f.kind = rest
  elseif word == "hold" or cell == "hold" then
    if rest then
      local seconds, why = paw.marks.held_seconds(rest)
      if not seconds then
        return nil, false, why
      end
      f.seconds = seconds
    else
      f.hold = true
    end
  elseif not named then
    f.name = unquote(cell)
    return true, true
  else
    return nil, false, "`" .. cell .. "` is not a field: " .. FIELD_WORDS
  end
  return true, false
end

local function parse_mark(text: string): MarkFields, string
  local list = cells(text)
  if #list == 0 then
    return nil, "an empty line"
  end
  local ok, beat = pcall(parse_position, list[1].text)
  if not ok then
    return nil, tostring(beat)
  end
  local f: MarkFields = {beat = beat, name = ""}
  local named = false
  for i = 2, #list do
    local fine, took, why = parse_field(f, list[i].text, named)
    if not fine then
      return nil, why
    end
    named = named or took
  end
  if f.finish then
    if f.finish <= f.beat + 1e-9 then
      return nil, "a region ends after it starts"
    end
    if f.letter or f.part or f.note or f.kind or f.seconds or f.hold then
      return nil, "a region has a name, an end and a color: the letter, part, note, kind and hold are of a mark"
    end
    if paw.marks.timeline() then
      return nil, "a region is of the song: `to` works in the song"
    end
  end
  return f
end

local function mark_text(f: MarkFields): string
  local name = f.name ~= "" and quote(f.name) or (f.letter and "'" .. f.letter) or nil
  local where = f.finish and ("(" .. position_text(f.beat) .. " to " .. position_text(f.finish) .. ")")
    or ("at " .. position_text(f.beat))
  return (f.finish and "region " or "mark ") .. (name and name .. " " or "") .. where
end

local function mark_fields(f: MarkFields): MarksModule.Fields
  return {
    name = f.name ~= "" and f.name or false,
    letter = f.letter or false,
    part = f.part or false,
    note = f.note or false,
    kind = f.kind or false,
    color = f.color or false,
    seconds = f.seconds or (f.hold and true) or false,
  }
end

--- The fields of a changed line of mark `id`, after the move of the mark
--- to its place when the place changed. The text shows a place to the
--- hundredth and a held time to the millisecond or the frame, so a place
--- or a held time that the line did not change stays exact. `places` has the
--- new places of the changed lines: when both ends of a span move, the one
--- that is ahead goes first, so that they never cross.
local function kept_exact(id: integer, base: MarkFields, f: MarkFields, places: {integer: number}): MarksModule.Fields
  if f.beat ~= base.beat then
    local pair = paw.marks.get(id).pair
    local other = pair and paw.marks.get(pair)
    local place = other and places[pair]
    if place and (base.beat < other.beat) == (f.beat > base.beat) then
      paw.marks.move(pair, place)
    end
    paw.marks.move(id, f.beat)
  end
  local fields = mark_fields(f)
  if f.seconds and f.seconds == base.seconds then
    fields.seconds = nil
  end
  return fields
end

local function beat_of(item: MarkItem): number
  return item.mark and item.mark.beat or item.region.beat
end

local marks_kind: contracts.TextKind<MarkItem, MarkFields> = {
  title = function(): string return paw.marks.timeline() and "Marks" or "Marks and regions" end,
  keywords = {to = true, color = true, part = true, note = true, kind = true, hold = true},
  first_style = "Mark",
  hint = "edit the marks and `:w` · `o` and `5.1  Chorus` adds one, `'a` gives a letter, `to 9.1` makes a region · Enter goes there",
  style = function(cell: string, i: integer): string
    if i == 1 then
      return "Mark"
    end
    if cell:match("^'%a$") then
      return "MarkLetter"
    end
  end,
  read = function(): {MarkItem}, string
    local out: {MarkItem} = {}
    for _, m in ipairs(paw.marks.list()) do
      out[#out + 1] = {id = m.id, mark = m}
    end
    if not paw.marks.timeline() then
      for _, r in ipairs(paw.regions.list()) do
        out[#out + 1] = {id = r.id, region = r}
      end
    end
    table.sort(
      out,
      function(a: MarkItem, b: MarkItem): boolean
        local x, y = beat_of(a), beat_of(b)
        if math.abs(x - y) > 1e-9 then
          return x < y
        end
        return a.id < b.id
      end
    )
    return out
  end,
  format = function(item: MarkItem): {string}
    local r = item.region
    if r then
      return {
        position_text(r.beat),
        r.name ~= "" and quote(r.name) or "",
        "to " .. position_text(r.beat + r.length),
        r.color and "color " .. r.color or "",
      }
    end
    local m = item.mark
    return {
      position_text(m.beat),
      m.name and quote(m.name) or "",
      m.letter and "'" .. m.letter or "",
      m.part and "part " .. part_text(m.part) or "",
      m.kind and "kind " .. m.kind or "",
      m.seconds and "hold " .. paw.marks.held_text(m.seconds) or "",
      m.note and "note " .. note_text(m.note) or "",
      m.color and "color " .. m.color or "",
    }
  end,
  parse = parse_mark,
  open = function(_: TextContext, _: contracts.TextLine<MarkFields>, text: string)
    local f = parse_mark(text)
    if not f then
      return
    end
    paw.cursor.set_beat(f.beat)
    paw.notify(mark_text(f))
  end,
  plan = function(ch: contracts.TextChanges<MarkFields>): {PlanStep}, string
    local steps: {PlanStep} = {}
    local function remove(id: integer, base: MarkFields)
      if base.finish then
        paw.regions.remove(id)
      else
        paw.marks.remove(id)
      end
    end
    for _, d in ipairs(ch.deleted) do
      steps[#steps + 1] = {
        text = "delete the " .. mark_text(d.base), run = function() remove(d.id as integer, d.base) end
      }
    end
    local function add(f: MarkFields)
      if f.finish then
        paw.regions.add(f.beat, f.finish - f.beat, f.name, {color = f.color})
      else
        paw.marks.add(f.beat, mark_fields(f))
      end
    end
    local places: {integer: number} = {}
    for _, e in ipairs(ch.changed) do
      if not (e.base.finish or e.fields.finish) then
        places[e.id as integer] = e.fields.beat
      end
    end
    for _, e in ipairs(ch.changed) do
      local f = e.fields
      steps[#steps + 1] = {
        text = "change the " .. mark_text(e.base) .. " to " .. mark_text(f),
        run = function()
          local id = e.id as integer
          if (e.base.finish == nil) ~= (f.finish == nil) then
            remove(id, e.base)
            add(f)
          elseif f.finish then
            paw.regions.set(id, {beat = f.beat, name = f.name, length = f.finish - f.beat, color = f.color or false})
          else
            paw.marks.update(id, kept_exact(id, e.base, f, places))
          end
        end,
      }
    end
    for _, e in ipairs(ch.lines) do
      if not e.base or e.copy_of then
        local f = e.fields
        steps[#steps + 1] = {text = "add the " .. mark_text(f), run = function() add(f) end}
      end
    end
    return steps
  end,
}
tb.kind("marks", marks_kind)
