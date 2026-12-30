local events = require("paw.events")
local graph_of = require("paw.graph")
local util = require("paw.util")
local lanes = require("paw.lanes")
local producers = require("paw.producers")
local note_data = require("paw.note_data")
local timegrid = require("paw.timegrid")
local api = require("paw.api")
local type types = require("paw.types")
local type objects = require("paw.objects")
local type contracts = require("paw.contracts")

local type Control = contracts.ProducerControl
local type Phoneme = contracts.Phoneme
local type Field = note_data.Field

--- The singer of a clip (`clip`, on the part `part`), by the name that
--- the editors show (`name`), with the key of the `meta` of a note that
--- keeps its controls (`meta`). It is one of these:
--- - A producer node of the part that reads the lane of the clip
---   (`node`, `producer`), with the lane that its store wire feeds
---   (`store`, nil when none) and its kind (`spec`, nil when the producer
---   is not defined: it is absent).
--- - The singer of the kind of the part (`kind`).
local record Singer
  part: integer
  clip: types.Clip
  name: string
  meta: string
  lane: integer
  node: integer
  producer: string
  store: integer
  spec: contracts.ProducerKind
  kind: contracts.SingerKind
end

--- `paw.editor.controls`: the reader of the controls of a singer for the
--- editors of notes. A clip that a producer node of its part reads is
--- sung by that producer (`controls` of `paw.producers.define`). Else the
--- kind of its part can sing it (`singer` of a kind of part). The notes
--- keep the values of the controls in their `meta`, under the key of the
--- singer. A curve is a lane of the note, a value, a record, a choice or
--- a parameter a field of the note line, and the phonemes are the phoneme
--- row. The editors know no singer by its name: they read the schema
--- here. While a producer is not defined (absent), its data shows and
--- does not change.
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

--- The name of the voice that `kind` gives part `part`: the title of the
--- kind when it gives none, and the title with the error when it fails.
local function voice_name(kind: contracts.SingerKind, title: string, part: integer): string
  if not kind.name then
    return title
  end
  local ok, voice = pcall(kind.name, part) as (boolean, string)
  if not ok then
    return string.format("%s (the voice failed: %s)", title, tostring(voice):match("[^\n]*"))
  end
  return (voice and voice ~= "") and voice or title
end

--- The singers of the kinds of part by the id and the take of a clip,
--- while `events.stamp()` stays the same: false for a clip that no kind
--- sings.
local kind_singers: {string: Singer | boolean} = {}
local kind_singers_stamp = -1
local kind_reads = 0

--- Read the singer that the kind of the part of clip `c` gives, or nil.
--- A kind that is not loaded gives none.
local function read_kind_singer(c: types.Clip): Singer
  kind_reads = kind_reads + 1
  local spec = paw.part_kinds.spec(c.part)
  local kind = spec and spec.singer
  if not kind then
    return nil
  end
  local name = voice_name(kind, spec.title, c.part)
  return {part = c.part, clip = c, name = name, meta = kind.meta or spec.name, kind = kind}
end

--- The singer that the kind of the part of clip `c` gives, read once for
--- each change of the project.
local function kind_singer(c: types.Clip): Singer
  local now = events.stamp()
  if now ~= kind_singers_stamp then
    kind_singers, kind_singers_stamp = {}, now
  end
  local key = c.id .. ":" .. c.take
  local found = kind_singers[key]
  if found == nil then
    found = read_kind_singer(c) or false
    kind_singers[key] = found
  end
  return found ~= false and found as Singer or nil
end

--- How many times `singer` read the kind of the part of a clip and the
--- name of its voice, since paw started.
function M.kind_reads(): integer
  return kind_reads
end

--- The singer of clip `c`, or nil: the first producer node of its part
--- that reads its lane, else the singer of the kind of its part.
function M.singer(c: types.Clip): Singer
  if not (c and c.take) then
    return nil
  end
  local w = wiring(c)
  if not w then
    return kind_singer(c)
  end
  local spec = producers.get(w.producer)
  return {
    part = w.part,
    clip = c,
    name = w.producer,
    lane = w.lane,
    node = w.node,
    producer = w.producer,
    store = w.store,
    spec = spec,
    meta = spec and spec.meta or w.producer,
  }
end

--- Whether `s` is a producer that is not defined: its data shows, and
--- does not change.
function M.absent(s: Singer): boolean
  return s.spec == nil and s.kind == nil
end

--- What `K` and a refused key say of a producer that is not defined.
function M.absent_text(s: Singer): string
  return string.format("absent: the producer %s is not loaded, and its data on the notes does not change", s.producer)
end

--- How many notes the singer of clip `c` sings at a time, or nil for no
--- limit.
function M.voices(c: types.Clip): integer
  local s = M.singer(c)
  return s and s.kind and s.kind.voices
end

--- The controls of the singer of kind `kind` (each kind when nil).
function M.controls(s: Singer, kind?: contracts.ProducerControlKind): {Control}
  local out: {Control} = {}
  local all = s and (s.spec and s.spec.controls or s.kind and s.kind.controls)
  for _, c in ipairs(all or {}) do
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
function M.with(s: Singer, note: types.Note, key: string, value: number | boolean | string | types.Meta): types.Meta
  local meta, mine = copies(s, note)
  mine[key] = value
  return meta_with(s, meta, mine)
end

--- The phonemes that the singer sings for the lyric of `note`, and true
--- while they are not ready: in the context of its phrase (`of`), else
--- for the lyric alone (`split`).
function M.split(s: Singer, note: types.Note): {Phoneme}, boolean
  local control = M.controls(s, "phonemes")[1]
  if not (control and note.lyric and note.lyric ~= "") then
    return {}
  end
  if control.of then
    local ok, list, waits = pcall(control.of, note, s.clip) as (boolean, {Phoneme}, boolean)
    return ok and list or {}, ok and waits or nil
  end
  local ok, list = pcall(control.split, note.lyric) as (boolean, {Phoneme})
  return ok and list or {}
end

--- The phonemes of `note`, and true while they are not ready: the ones
--- the note keeps (after an edit), else the ones that the singer sings
--- for its lyric.
function M.phonemes(s: Singer, note: types.Note): {Phoneme}, boolean
  local kept = M.data(s, note).phonemes
  if type(kept) == "table" then
    local out: {Phoneme} = {}
    for i, p in ipairs(kept as {types.Meta}) do
      out[i] = {phoneme = tostring(p.phoneme), tick = math.tointeger(tonumber(p.tick)) or 0}
    end
    return out
  end
  return M.split(s, note)
end

--- The name that the editors show for the phoneme `name` of `note`.
function M.phoneme_name(s: Singer, note: types.Note, name: string): string
  local control = M.controls(s, "phonemes")[1]
  if not (control and control.short) then
    return name
  end
  local ok, short = pcall(control.short, name, note, s.clip) as (boolean, string)
  return ok and short or name
end

--- The names of the phonemes that a typed text gives for `note`, apart by
--- spaces or commas, as the singer names them. The text can be that of the
--- note line (`phonemes_text`).
function M.typed_phonemes(s: Singer, note: types.Note, text: string): {string}
  local control = M.controls(s, "phonemes")[1]
  local out: {string} = {}
  for word in (text:gsub("^ph%s+", ""):gsub("%b()%s*$", "")):gmatch("[^%s,]+") do
    out[#out + 1] = word
    if control and control.full then
      local ok, full = pcall(control.full, word, note, s.clip) as (boolean, string)
      out[#out] = ok and full or word
    end
  end
  return out
end

--- How far phoneme `p` of `note` starts from the note, in milliseconds
--- at the tempo of the song there, rounded.
function M.phoneme_ms(s: Singer, note: types.Note, p: Phoneme): integer
  if p.tick == 0 then
    return 0
  end
  local at = (s.clip and s.clip.start or 0) + note.start
  local seconds = api.tempo_seconds(at + timegrid.beat(p.tick)) - api.tempo_seconds(at)
  return math.floor(seconds * 1000 + 0.5)
end

local function ms_text(ms: integer): string
  return string.format("%d ms %s", math.abs(ms), ms < 0 and "early" or "late")
end

--- The phonemes of `note` as the note line shows them: `ph k u (k 42 ms
--- early)`. Empty when it has none.
function M.phonemes_text(s: Singer, note: types.Note, list: {Phoneme}): string
  if #list == 0 then
    return ""
  end
  local names, moved: {string}, {string} = {}, {}
  for i, p in ipairs(list) do
    names[i] = M.phoneme_name(s, note, p.phoneme)
    if p.tick ~= 0 then
      moved[#moved + 1] = names[i] .. " " .. ms_text(M.phoneme_ms(s, note, p))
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
    same = same and own[i].phoneme == p.phoneme and own[i].tick == p.tick
  end
  if same then
    mine.phonemes = nil
  else
    local kept: {types.Meta} = {}
    for i, p in ipairs(list) do
      kept[i] = {phoneme = p.phoneme, tick = p.tick}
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
  local function changed(note: types.Note, values: types.Meta, switch: boolean): types.Meta
    local now: types.Meta = {}
    for k, v in pairs(get(note)) do
      now[k] = v
    end
    for k, v in pairs(values) do
      now[k] = v
    end
    if switch ~= nil then
      now[c.toggle] = switch or nil
    end
    return M.with(s, note, c.key, now)
  end
  local function on(note: types.Note): boolean
    return c.toggle ~= nil and get(note)[c.toggle] == true
  end
  return {
    key = c.key,
    label = string.format(
      "%s: %s, or name=value, apart by commas", label_of(c), c.toggle and "on or off" or table.concat(names, ", ")
    ),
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
      local values: types.Meta = {}
      local switch: boolean = nil
      for word in text:gmatch("[^%s,]+") do
        local name, value = word:match("^(%w+)=(.+)$")
        local number = value and tonumber((value:gsub("[%a%%]+$", "")))
        if c.toggle and (word == "on" or word == "off") then
          switch = word == "on"
        elseif name and c.fields[name] and number then
          values[name] = number
        else
          return nil,
            string.format(
              "%s takes %sname=value, with a name of %s",
              label_of(c),
              c.toggle and "on, off or " or "",
              table.concat(names, ", ")
            )
        end
      end
      return {meta = changed(note, values, switch)}
    end,
    toggle = c.toggle
      and function(note: types.Note): objects.NoteChangeInput
        return {meta = changed(note, {}, not on(note))}
      end or nil,
  }
end

--- The field of the note line for the phonemes: what the note keeps, or
--- what the producer sings for its lyric. `c` types them, apart by spaces
--- or commas.
local function phonemes_field(s: Singer): Field
  return {
    key = "phonemes",
    label = "the phonemes of the lyric, apart by spaces or commas: k,u",
    text = function(note: types.Note): string return M.phonemes_text(s, note, (M.phonemes(s, note))) end,
    parse = function(text: string, note: types.Note): objects.NoteChangeInput, string
      local list: {Phoneme} = {}
      local was = M.phonemes(s, note)
      for _, word in ipairs(M.typed_phonemes(s, note, text)) do
        list[#list + 1] = {phoneme = word, tick = was[#list + 1] and was[#list + 1].tick or 0}
      end
      if #list == 0 then
        return {meta = M.keep_phonemes(s, note, (M.split(s, note)))}
      end
      return {meta = M.keep_phonemes(s, note, list)}
    end,
  }
end

--- The names of `names` that the typed `text` means for a control of
--- kind `choice`: the name that it is, else what the control finds
--- (`find`), else each name that holds it in any case.
local function choices_meant(s: Singer, c: Control, names: {string}, text: string): {string}
  for _, name in ipairs(names) do
    if name == text then
      return {name}
    end
  end
  if c.find then
    local ok, found = pcall(c.find, s.part, text) as (boolean, {string})
    if ok and found then
      return found
    end
  end
  local out: {string} = {}
  local want = text:lower()
  for _, name in ipairs(names) do
    if name:lower():find(want, 1, true) then
      out[#out + 1] = name
    end
  end
  return out
end

--- A field of the note line for a control of kind `choice`: one of the
--- names that `choices(part)` gives, or none (the part's own).
local function choice_field(s: Singer, c: Control): Field
  local function names(): {string}
    local ok, list = pcall(c.choices, s.part) as (boolean, {string})
    return ok and list or {}
  end
  local function get(note: types.Note): string
    local v = M.data(s, note)[c.key]
    return v is string and v or nil
  end
  return {
    key = c.key,
    label = string.format("%s: a name of %s, or none", label_of(c), table.concat(names(), ", ")),
    text = function(note: types.Note): string return label_of(c) .. " " .. (get(note) or "none") end,
    parse = function(text: string, note: types.Note): objects.NoteChangeInput, string
      text = text:match("^%s*(.-)%s*$")
      if text == "" or text == "none" then
        return {meta = M.with(s, note, c.key, nil)}
      end
      local found = choices_meant(s, c, names(), text)
      if #found == 1 then
        return {meta = M.with(s, note, c.key, found[1])}
      end
      if #found > 1 then
        return nil, string.format("`%s` names %d: %s: give more of the name", text, #found, table.concat(found, ", "))
      end
      return nil, string.format("%s is one of %s, or none", label_of(c), table.concat(names(), ", "))
    end,
    step = function(note: types.Note, by: integer): objects.NoteChangeInput
      local list = names()
      local at = 0
      for i, name in ipairs(list) do
        if name == get(note) then
          at = i
        end
      end
      local next_at = (at + by) % (#list + 1)
      return {meta = M.with(s, note, c.key, list[next_at])}
    end,
  }
end

--- The first device of part `part` that has the parameter `name`, or nil.
function M.param_device(part_id: integer, name: string): integer
  local ok, part = pcall(api.part_get, part_id) as (boolean, types.Part)
  for _, id in ipairs(ok and part.devices or {}) do
    local found, info = pcall(api.device_param, id, name) as (boolean, types.ParamInfo)
    if found and info then
      return id
    end
  end
  return nil
end

--- The value of the parameter `name` of device `device` at beat `beat` of
--- the song: the lane that moves it, else the value of the device.
local function param_at(s: Singer, device: integer, name: string, beat: number): number
  local ok, list = pcall(api.lane_list, s.part) as (boolean, {types.Lane})
  for _, l in ipairs(ok and list or {}) do
    if l.target == "param" and l.device == device and l.param == name then
      return api.lane_value_at(l.id, beat)
    end
  end
  return api.device_param(device, name).value
end

--- A field of the note line for a control of kind `param`: the value of
--- the parameter of a device of the part at the start of the note. Its
--- lane changes it, not the note line.
local function param_field(s: Singer, c: Control): Field
  local name = c.param or c.key
  return {
    key = c.key,
    label = string.format("%s: the parameter %s of a device of the part", label_of(c), name),
    readonly = string.format("%s is a parameter of a device: its lane changes it", label_of(c)),
    text = function(note: types.Note): string
      local device = M.param_device(s.part, name)
      if not device then
        return label_of(c) .. " none"
      end
      local value = param_at(s, device, name, s.clip.start + note.start)
      return label_of(c) .. " " .. api.device_param_text(device, name, value)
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

--- How each kind of control that has a field of the note line makes it.
local field_makers: {contracts.ProducerControlKind: function(Singer, Control): Field} = {
  phonemes = function(s: Singer): Field return phonemes_field(s) end,
  value = value_field,
  record = record_field,
  choice = choice_field,
  param = param_field,
}

--- The fields of the note line that the singer's controls add: a field
--- for each value and record, and the phonemes. An absent producer shows
--- what the notes keep, and nothing changes it.
function M.fields(s: Singer): {Field}
  if not s then
    return {}
  end
  if M.absent(s) then
    return absent_fields(s)
  end
  local out: {Field} = {}
  for _, c in ipairs(M.controls(s)) do
    local make = field_makers[c.kind]
    if make then
      out[#out + 1] = make(s, c)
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
  return s ~= nil and (M.absent(s) or #M.controls(s, "phonemes") > 0)
end

--- The title of the singer for the header of an editor:
--- `singer: voice`, with `, absent` when it is not defined.
function M.title(s: Singer): string
  return "singer: " .. s.name .. (M.absent(s) and ", absent" or "")
end

--- The phrases of the clip of the singer of a kind of part and their
--- states. Empty for a producer, and for a singer that fails.
function M.phrases(s: Singer): {contracts.SungPhrase}
  if not (s and s.kind and s.kind.phrases) then
    return {}
  end
  local ok, list = pcall(s.kind.phrases, s.clip) as (boolean, {contracts.SungPhrase})
  return ok and list or {}
end

--- The singer of the kind of part `part` says that the states of its
--- phrases changed: the roll draws its ruler row `sung` again.
function M.changed(_part: integer)
  api.ui_redraw()
end

return M
