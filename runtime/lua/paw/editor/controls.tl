local events = require("paw.events")
local graph_of = require("paw.graph")
local util = require("paw.util")
local lanes = require("paw.lanes")
local producers = require("paw.producers")
local note_data = require("paw.note_data")
local type types = require("paw.types")
local type objects = require("paw.objects")
local type contracts = require("paw.contracts")

local type Control = contracts.ProducerControl
local type Phoneme = contracts.Phoneme
local type Field = note_data.Field

--- The producer that sings a clip: the producer node of its part that
--- reads the lane of the clip (`node`, `producer`), the lane that its
--- store wire feeds (`store`, nil when none), the kind (`spec`, nil when
--- the producer is not defined: it is absent) and the key of the `meta`
--- of a note that keeps its controls (`meta`).
local record Singer
  part: integer
  lane: integer
  node: integer
  producer: string
  store: integer
  spec: contracts.ProducerKind
  meta: string
end

--- `paw.editor.controls`: the reader of the controls of a producer
--- (`controls` of `paw.producers.define`) for the editors of notes. A clip
--- that a producer node of its part reads is sung by that producer. Its
--- notes keep the values of the controls in their `meta`, under the key of
--- the producer. A curve is a lane of the note, a value or a record a field
--- of the note line, and the phonemes are the phoneme row. The editors
--- know no producer: they read the schema here. While the producer is not
--- defined (absent), its data shows and does not change.
---   local singer = paw.editor.controls.singer(clip)
---   paw.editor.controls.fields(singer)          -- the fields of the note line
---   paw.editor.controls.phonemes(singer, note)  -- the phonemes of a note
local record M
  type Singer = Singer
end

--- The clip lane of part `part` that holds the take `take`, or nil.
local function lane_of(part: integer, take: integer): integer
  for _, l in ipairs(lanes.clip_lanes(part)) do
    for _, t in ipairs(l.takes or {}) do
      if t.id == take then
        return l.id
      end
    end
  end
  return nil
end

--- The wires of a sung clip, as the part graph gives them: everything of
--- a `Singer` but the kind, which `paw.producers` can change at any time.
local record Wiring
  part: integer
  lane: integer
  node: integer
  producer: string
  store: integer
end

--- The wiring of each clip by its id and take, while `events.stamp()`
--- stays the same: false for a clip that no producer sings.
local wirings: {string: Wiring | boolean} = {}
local wirings_stamp = -1
local reads = 0

--- Read the wiring of clip `c` from the part graph and the lanes of its part.
local function read_wiring(c: types.Clip): Wiring
  reads = reads + 1
  local graph = graph_of.of(c.part)
  local lane = graph and lane_of(c.part, c.take)
  if not lane then
    return nil
  end
  local node: integer
  local store: {integer: integer} = {}
  for _, w in ipairs(graph.wires) do
    if w.store then
      store[w.from.node] = w.to.lane
    elseif w.from.lane == lane and w.to.node and not node then
      node = w.to.node
    end
  end
  for _, n in ipairs(node and graph.nodes or {}) do
    if n.id == node and n.producer then
      return {part = c.part, lane = lane, node = node, producer = n.producer, store = store[node]}
    end
  end
  return nil
end

--- The wiring of clip `c`, read once for each change of the project.
local function wiring(c: types.Clip): Wiring
  local now = events.stamp()
  if now ~= wirings_stamp then
    wirings, wirings_stamp = {}, now
  end
  local key = c.id .. ":" .. c.take
  local found = wirings[key]
  if found == nil then
    found = read_wiring(c) or false
    wirings[key] = found
  end
  return found ~= false and found as Wiring or nil
end

--- How many times `singer` read the part graph and the lanes of a part,
--- since paw started. A draw reads them once at most, for each clip.
function M.reads(): integer
  return reads
end

--- The producer that sings clip `c`, or nil: the first producer node of
--- its part that reads its lane.
function M.singer(c: types.Clip): Singer
  if not (c and c.take) then
    return nil
  end
  local w = wiring(c)
  if not w then
    return nil
  end
  local spec = producers.get(w.producer)
  return {
    part = w.part,
    lane = w.lane,
    node = w.node,
    producer = w.producer,
    store = w.store,
    spec = spec,
    meta = spec and spec.meta or w.producer,
  }
end

--- What `K` and a refused key say of a producer that is not defined.
function M.absent_text(s: Singer): string
  return string.format("absent: the producer %s is not loaded, and its data on the notes does not change", s.producer)
end

--- The controls of the singer of kind `kind` (each kind when nil).
function M.controls(s: Singer, kind?: contracts.ProducerControlKind): {Control}
  local out: {Control} = {}
  for _, c in ipairs(s and s.spec and s.spec.controls or {}) do
    if kind == nil or c.kind == kind then
      out[#out + 1] = c
    end
  end
  return out
end

--- The values of the controls that `note` keeps for the singer.
function M.data(s: Singer, note: types.Note): types.Meta
  local meta = note.meta and note.meta[s.meta]
  return type(meta) == "table" and meta as types.Meta or {}
end

--- A copy of the `meta` of `note`, and a copy of the values that it keeps
--- for the singer, to change and give to `meta_with`.
local function copies(s: Singer, note: types.Note): types.Meta, types.Meta
  local meta: types.Meta = {}
  for k, v in pairs(note.meta or {}) do
    meta[k] = v
  end
  local mine: types.Meta = {}
  for k, v in pairs(M.data(s, note)) do
    mine[k] = v
  end
  return meta, mine
end

--- `meta` with `mine` as the values of the singer, or with none when
--- `mine` is empty.
local function meta_with(s: Singer, meta: types.Meta, mine: types.Meta): types.Meta
  meta[s.meta] = next(mine) and mine or nil
  return meta
end

--- The `meta` of `note` with the control `key` of the singer set to
--- `value` (nil takes it away), for a change of the note.
function M.with(s: Singer, note: types.Note, key: string, value: number | boolean | types.Meta): types.Meta
  local meta, mine = copies(s, note)
  mine[key] = value
  return meta_with(s, meta, mine)
end

--- The phonemes that the producer sings for the lyric of `note`.
function M.split(s: Singer, note: types.Note): {Phoneme}
  local control = M.controls(s, "phonemes")[1]
  if not (control and note.lyric and note.lyric ~= "") then
    return {}
  end
  local ok, list = pcall(control.split, note.lyric) as (boolean, {Phoneme})
  return ok and list or {}
end

--- The phonemes of `note`: the ones the note keeps (after an edit), else
--- the ones that the producer sings for its lyric.
function M.phonemes(s: Singer, note: types.Note): {Phoneme}
  local kept = M.data(s, note).phonemes
  if type(kept) == "table" then
    local out: {Phoneme} = {}
    for i, p in ipairs(kept as {types.Meta}) do
      out[i] = {phoneme = tostring(p.phoneme), ms = tonumber(p.ms) or 0}
    end
    return out
  end
  return M.split(s, note)
end

local function ms_text(ms: number): string
  return string.format("%g ms %s", math.abs(ms), ms < 0 and "early" or "late")
end

--- The phonemes of a note as the note line shows them: `ph k u (k 40 ms
--- early)`. Empty when it has none.
function M.phonemes_text(list: {Phoneme}): string
  if #list == 0 then
    return ""
  end
  local names, moved: {string}, {string} = {}, {}
  for i, p in ipairs(list) do
    names[i] = p.phoneme
    if p.ms ~= 0 then
      moved[#moved + 1] = p.phoneme .. " " .. ms_text(p.ms)
    end
  end
  local text = "ph " .. table.concat(names, " ")
  if #moved > 0 then
    text = text .. " (" .. table.concat(moved, ", ") .. ")"
  end
  return text
end

--- The `meta` change that keeps `list` as the phonemes of `note`: nil
--- (the producer's own) when it is what the producer sings.
function M.keep_phonemes(s: Singer, note: types.Note, list: {Phoneme}): types.Meta
  local meta, mine = copies(s, note)
  local own = M.split(s, note)
  local same = #own == #list
  for i, p in ipairs(list) do
    same = same and own[i].phoneme == p.phoneme and own[i].ms == p.ms
  end
  if same then
    mine.phonemes = nil
  else
    local kept: {types.Meta} = {}
    for i, p in ipairs(list) do
      kept[i] = {phoneme = p.phoneme, ms = p.ms}
    end
    mine.phonemes = kept
  end
  return meta_with(s, meta, mine)
end

local function label_of(c: Control): string
  return c.label or c.key
end

local function number_text(v: number): string
  return string.format("%g", v)
end

--- A field of the note line for a control of kind `value`.
local function value_field(s: Singer, c: Control): Field
  local low, high = c.range and c.range[1], c.range and c.range[2]
  local function get(note: types.Note): number
    return tonumber(M.data(s, note)[c.key]) or c.default or 0
  end
  local function clamp(v: number): number
    return util.clamp(v, low or -math.huge, high or math.huge)
  end
  return {
    key = c.key,
    label = string.format("%s, a number%s", label_of(c), low and string.format(" from %g to %g", low, high) or ""),
    text = function(note: types.Note): string
      return label_of(c) .. " " .. number_text(get(note)) .. (c.unit and c.unit ~= "" and " " .. c.unit or "")
    end,
    parse = function(text: string, note: types.Note): objects.NoteChangeInput, string
      local v = tonumber((text:gsub("%s*" .. (c.unit or "") .. "%s*$", "")))
      if not v then
        return nil, string.format("%s is a number", label_of(c))
      end
      return {meta = M.with(s, note, c.key, clamp(v))}
    end,
    step = function(note: types.Note, by: integer): objects.NoteChangeInput
      return {meta = M.with(s, note, c.key, clamp(get(note) + by * (c.step or 1)))}
    end,
  }
end

--- A field of the note line for a control of kind `record`: its switch,
--- then each value by name.
local function record_field(s: Singer, c: Control): Field
  local function get(note: types.Note): types.Meta
    local v = M.data(s, note)[c.key]
    return type(v) == "table" and v as types.Meta or {}
  end
  local names: {string} = {}
  for name in pairs(c.fields) do
    names[#names + 1] = name
  end
  table.sort(names)
  local function changed(note: types.Note, field: string, value: number | boolean): types.Meta
    local now: types.Meta = {}
    for k, v in pairs(get(note)) do
      now[k] = v
    end
    now[field] = value
    return M.with(s, note, c.key, now)
  end
  local function on(note: types.Note): boolean
    return c.toggle ~= nil and get(note)[c.toggle] == true
  end
  return {
    key = c.key,
    label = string.format("%s: %s, or name=value", label_of(c), c.toggle and "on or off" or table.concat(names, ", ")),
    text = function(note: types.Note): string
      local parts: {string} = {label_of(c)}
      if c.toggle then
        parts[#parts + 1] = on(note) and "on" or "off"
      end
      local values = get(note)
      for _, name in ipairs(names) do
        if values[name] ~= nil then
          parts[#parts + 1] = tostring(values[name]) .. (c.fields[name] or "")
        end
      end
      return table.concat(parts, " ")
    end,
    parse = function(text: string, note: types.Note): objects.NoteChangeInput, string
      text = text:match("^%s*(.-)%s*$")
      if c.toggle and (text == "on" or text == "off") then
        return {meta = changed(note, c.toggle, text == "on" or nil)}
      end
      local name, value = text:match("^(%w+)%s*=%s*(.-)$")
      local number = value and tonumber((value:gsub("%a+$", "")))
      if not (name and c.fields[name] and number) then
        return nil,
          string.format(
            "%s takes %sname=value, with a name of %s",
            label_of(c),
            c.toggle and "on, off or " or "",
            table.concat(names, ", ")
          )
      end
      return {meta = changed(note, name, number)}
    end,
    toggle = c.toggle
      and function(note: types.Note): objects.NoteChangeInput
        return {meta = changed(note, c.toggle, not on(note) or nil)}
      end or nil,
  }
end

--- The field of the note line for the phonemes: what the note keeps, or
--- what the producer sings for its lyric. `c` types them, apart by spaces.
local function phonemes_field(s: Singer): Field
  return {
    key = "phonemes",
    label = "the phonemes of the lyric, apart by spaces: k u",
    text = function(note: types.Note): string return M.phonemes_text(M.phonemes(s, note)) end,
    parse = function(text: string, note: types.Note): objects.NoteChangeInput, string
      local list: {Phoneme} = {}
      local was = M.phonemes(s, note)
      for word in (text:gsub("^ph%s+", "")):gmatch("%S+") do
        list[#list + 1] = {phoneme = word, ms = was[#list + 1] and was[#list + 1].ms or 0}
      end
      if #list == 0 then
        return {meta = M.keep_phonemes(s, note, M.split(s, note))}
      end
      return {meta = M.keep_phonemes(s, note, list)}
    end,
  }
end

--- The fields of an absent producer: each value that the notes keep, by
--- name, which no key changes.
local function absent_fields(s: Singer): {Field}
  local why = M.absent_text(s)
  return {
    {
      key = s.producer,
      label = "the data of the producer " .. s.producer,
      readonly = why,
      text = function(note: types.Note): string
        local data = M.data(s, note)
        local names: {string} = {}
        for k in pairs(data) do
          names[#names + 1] = k
        end
        table.sort(names)
        local out: {string} = {}
        for _, k in ipairs(names) do
          local v = data[k]
          out[#out + 1] = type(v) == "table" and k or (k .. " " .. tostring(v))
        end
        return #out > 0 and ("absent: " .. table.concat(out, " ")) or "absent"
      end,
    },
  }
end

--- The fields of the note line that the singer's controls add: a field
--- for each value and record, and the phonemes. An absent producer shows
--- what the notes keep, and nothing changes it.
function M.fields(s: Singer): {Field}
  if not s then
    return {}
  end
  if not s.spec then
    return absent_fields(s)
  end
  local out: {Field} = {}
  for _, c in ipairs(M.controls(s)) do
    if c.kind == "phonemes" then
      out[#out + 1] = phonemes_field(s)
    elseif c.kind == "value" then
      out[#out + 1] = value_field(s, c)
    elseif c.kind == "record" then
      out[#out + 1] = record_field(s, c)
    end
  end
  return out
end

--- The curve control `n` of the singer (in the order of its curves), or nil.
function M.curve(s: Singer, n: integer): Control
  return M.controls(s, "curve")[n]
end

--- Whether the singer has a phoneme row: a producer with `phonemes`, or
--- an absent one.
function M.has_phonemes(s: Singer): boolean
  return s ~= nil and (s.spec == nil or #M.controls(s, "phonemes") > 0)
end

--- The title of the singer for the header of an editor:
--- `singer: voice`, with `, absent` when it is not defined.
function M.title(s: Singer): string
  return "singer: " .. s.producer .. (s.spec and "" or ", absent")
end

return M
