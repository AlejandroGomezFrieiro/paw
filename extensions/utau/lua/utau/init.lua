-- Singing synthesis: vocal parts sung by paw-utau-engine.
--
-- A vocal part is a part with a `utau` device. Its MIDI clips are the
-- engine's parts, their notes carry lyrics and note properties in
-- `note.meta` (see utau.payload), the device's automation lanes are the
-- singing curves, and the device's `meta.utau` holds the singer and the rest
-- of the part's voice. All of it is ordinary project data: saved, loaded and
-- undone like any edit. This module mirrors it to the engine, and gives the
-- device the audio that comes back.
local api = paw.api
local proto = require("utau.proto")
local payload = require("utau.payload")
local engine = require("utau.engine")
local voices = require("utau.voices")
local sung = require("utau.sung")

local M = {
  engine = engine,
  voices = voices,
  -- The kind of the device that sings (devices/utau.lua).
  DEVICE = voices.DEVICE,
  singers = {}, -- SingerList from the engine
  renderers = {}, -- RendererList: { renderers, resamplers, wavtools }
  phonemizers = {},
  layouts = {}, -- part id -> { seq, phrases = { { hash, start, stop, state } } }
  received = {}, -- part id -> hash -> quality of the audio the device has
  --- clip id -> { seq, notes = { [note index] = { phonemes } }, fallback = { [note index] = true } }:
  --- `fallback` holds the notes whose own phonemizer the engine does not know.
  phonemes = {},
  -- clip id -> note key -> the phonemes that the phonemizer sings with no
  -- override, as `{ phoneme, tick }` with ticks of paw from the note start
  own = {},
  pitch = {}, -- clip id -> { step, ticks = { [tick] = cents } }
  progress = nil, -- the engine's last Progress
  log = {}, -- the engine's log lines, newest last
}

M.CURVES = { "pitd", "dyn", "tenc", "brec", "genc", "voic", "shfc", "grwc", "xsy" }
-- Parameters of the device for curves of the renderer's own; which
-- expression each draws is `device.meta.utau.curves[slot]` (see utau.renderer).
M.EXTRA = { "x1", "x2", "x3", "x4", "x5", "x6", "x7", "x8" }
local TICKS = proto.TICKS

local seq = 0
local sent = nil -- the snapshot the engine last received
local expected = {} -- part id -> seq of the last change sent for it
-- The engine answers a change with a layout at once, before it has worked
-- out the new phonemes: that layout still lists the old phrases, all sung.
-- So notes sent are remembered until their phonemes come back, and the
-- part's layout is only believed when it arrived after them.
local resent = {} -- clip id -> { seq, at, part }: notes the engine has yet to phonemize
local fresh_after = {} -- part id -> the arrival a layout must come after
local arrivals = 0 -- layouts and phonemes from the engine, counted in order
-- How long to wait for phonemes that never come (ms), should the engine
-- find nothing to do for notes that were sent again.
local PHONEMIZE_GRACE = 5000
local dirty = false

-- Reading the project ----------------------------------------------------------

local round = paw.util.round

--- The `utau` device of a part, as a device id, or nil. It reads only
--- the kind of each device: the whole table of a plugin lists each of its
--- parameters, and a song has many of them.
function M.device_of(part_id)
  for _, id in ipairs(api.part_get(part_id, "devices")) do
    local kind = api.device_get(id, "kind")
    if kind == voices.DEVICE or kind == voices.OLD_DEVICE then return id end
  end
end

--- The part of a `part.*` or `lane.*` event, or of a `device.*` event when
--- `device` is true, or nil when the event names none. A device event
--- without a part (`device.added_by_hand`) names the device: its part
--- comes from the project.
function M.event_part(event, device)
  if not event then return nil end
  if event.part or not device then return event.part or event.id end
  local ok, part = pcall(api.device_get, event.id, "part")
  return ok and part or nil
end

--- Whether an edit of the part `part_id` (and of its clip `clip_id`) can
--- change what the engine sings: the part is a vocal part, or was one when
--- the engine last heard, or the clip was on one. An edit that names no
--- part can.
function M.concerns(part_id, clip_id)
  if not part_id or (clip_id and M.sent_vpart(clip_id)) then return true end
  local key = tostring(part_id)
  for _, t in ipairs(sent and sent.parts or {}) do
    if t.id == key then return true end
  end
  local ok, device = pcall(M.device_of, part_id)
  return ok and device ~= nil
end

--- Every vocal part as `{ part = id, device = id }`, in part order.
function M.vocal_parts()
  local out = {}
  for _, id in ipairs(api.part_list()) do
    local device = M.device_of(id)
    if device then out[#out + 1] = { part = id, device = device } end
  end
  return out
end

--- A vocal part's voice settings: `singer`, `phonemizer`, `renderer`,
--- `resampler`, `wavtool`, `options`.
function M.config(part_id)
  local device = M.device_of(part_id)
  local meta = device and api.device_get(device, "meta") or {}
  return type(meta.utau) == "table" and meta.utau or {}
end

--- Whether a vocal part is frozen: sung to audio on a part of its own
--- (see utau.freeze), and no longer sung by the engine.
function M.frozen(part_id) return M.config(part_id).frozen ~= nil end

--- Change a vocal part's voice settings; `nil` values are left alone, and
--- `false` clears one. A new singer resets the others to its defaults.
function M.configure(part_id, changes)
  local device = M.device_of(part_id)
  if not device then error("part " .. tostring(part_id) .. " is not a vocal part", 2) end
  local meta = api.device_get(device, "meta") or {}
  local config = type(meta.utau) == "table" and meta.utau or {}
  if changes.singer and changes.singer ~= config.singer then
    -- A new singer starts from its own defaults, as in OpenUtau.
    config.phonemizer, config.renderer, config.resampler, config.wavtool, config.voice_color = nil, nil, nil, nil, nil
  end
  for key, value in pairs(changes) do
    if value == false then
      config[key] = nil
    else
      config[key] = value
    end
  end
  meta.utau = config
  api.device_set(device, "meta", meta)
end

local function value_at(points, beat)
  if #points == 0 then return nil end
  if beat <= points[1][1] then return points[1][2] end
  for i = 2, #points do
    local a, b = points[i - 1], points[i]
    if beat < b[1] then
      if b[1] <= a[1] then return b[2] end
      return a[2] + (b[2] - a[2]) * (beat - a[1]) / (b[1] - a[1])
    end
  end
  return points[#points][2]
end

--- The curves a device's lanes and parameters give one clip, as knots in
--- the clip's ticks: abbr -> { { tick, value }, ... }.
local function curves_for(clip, sources, extra)
  local out = {}
  local length = clip.length
  local list = {}
  for i, abbr in ipairs(M.CURVES) do
    list[i] = { abbr = abbr, key = abbr }
  end
  for _, x in ipairs(extra or {}) do
    list[#list + 1] = x
  end
  for _, item in ipairs(list) do
    local abbr = item.abbr
    local source = sources[item.key]
    if
      item.default
      and source
      and source.value
      and not source.points
      and math.abs(source.value - item.default) < 1e-9
    then
      source = nil
    end
    local knots = {}
    if source and source.points then
      local points = source.points
      knots[1] = { 0, value_at(points, clip.start), 1, 0 }
      for _, p in ipairs(points) do
        local beat = p[1] - clip.start
        if beat > 0 and beat < length then knots[#knots + 1] = { beat * TICKS, p[2], 1, 0 } end
      end
      knots[#knots + 1] = { length * TICKS, value_at(points, clip.start + length), 1, 0 }
    elseif source and source.value then
      knots[1] = { 0, source.value, 1, 0 }
    end
    out[abbr] = knots
  end
  return out, list
end

--- Where each curve of a vocal part comes from: an enabled lane on the
--- device's parameter, or the parameter's own value when that is not the default.
local function curve_sources(part_id, device_id, extra)
  local sources = {}
  local params = api.device_get(device_id, "params")
  local mapped = {}
  for _, x in ipairs(extra or {}) do
    mapped[x.key] = true
  end
  for _, info in ipairs(api.device_get(device_id, "param_info")) do
    local value = params[info.key]
    if value and (mapped[info.key] or math.abs(value - info.default) > 1e-9) then
      sources[info.key] = { value = value }
    end
  end
  for _, lane in ipairs(api.lane_list(part_id)) do
    if lane.target == "param" and lane.device == device_id and lane.enabled and lane.point_count > 0 then
      sources[lane.param] = { points = api.lane_points(lane.id) }
    end
  end
  return sources
end

--- The renderer's own curves a vocal part draws, as
--- `{ { key = slot, abbr, default }, ... }`, in slot order.
function M.extra_curves(part_id)
  local out = {}
  local map = M.config(part_id).curves
  if type(map) ~= "table" then return out end
  for _, slot in ipairs(M.EXTRA) do
    local c = map[slot]
    if type(c) == "table" and type(c.abbr) == "string" then
      out[#out + 1] = { key = slot, abbr = c.abbr, default = tonumber(c.default) or 0 }
    end
  end
  return out
end

--- The project's tempo map as the engine takes it: steps of tempo, with a
--- ramp as steps of a quarter beat that each last exactly as long as the
--- ramp's stretch does. And its signatures, and a key that changes with
--- either.
function M.tempo_map()
  local tempos, sigs, key = {}, {}, {}
  local points = paw.tempo.points()
  local function add(beat, bpm)
    local tick = math.floor(beat * proto.TICKS + 0.5)
    tempos[#tempos + 1] = { tick = tick, bpm = bpm, sec = paw.tempo.beats_to_seconds(beat) }
    key[#key + 1] = tick .. ":" .. bpm
  end
  for i, p in ipairs(points) do
    local next_point = points[i + 1]
    if p.ramp and next_point then
      local beat, step = p.beat, 0.25
      while beat < next_point.beat - 1e-9 and #tempos < 20000 do
        local to = math.min(beat + step, next_point.beat)
        add(beat, (to - beat) * 60 / paw.tempo.seconds_between(beat, to))
        beat = to
      end
    else
      add(p.beat, p.bpm)
    end
  end
  for _, s in ipairs(paw.tempo.signatures()) do
    sigs[#sigs + 1] = { tick = math.floor(s.beat * proto.TICKS + 0.5), num = s.num, den = s.den, bar = s.bar - 1 }
    key[#key + 1] = s.beat .. "@" .. s.num .. "/" .. s.den
  end
  return tempos, sigs, table.concat(key, " ")
end

--- The key of a note in the clip as the engine has it: its start in
--- ticks of OpenUtau and its pitch.
function M.note_key(pos, tone) return pos .. ":" .. tone end

--- The phonemizer that sings a note of the part with the voice `config`
--- and the note's properties `props`: the note's own (`po`), else the
--- part's, else the singer's. An id, or "".
function M.note_phonemizer(config, props)
  if type(props.po) == "string" and props.po ~= "" then return props.po end
  if config.phonemizer and config.phonemizer ~= "" then return config.phonemizer end
  local singer = config.singer and M.find_singer(config.singer)
  return singer and singer.phonemizer or ""
end

--- The note `note` of the part with `config` as utau.sung reads it: its
--- place, its lyric, and how its phonemizer reads the lyric.
local function sung_note(config, note)
  local id = M.note_phonemizer(config, payload.props(note))
  return {
    start = note.start,
    length = note.length,
    lyric = note.lyric,
    mode = sung.mode(id, M.phonemizers),
    apart = sung.apart(id, M.phonemizers),
  }
end

--- The tick of the clip where the engine ends the note `index` of `list`,
--- in ticks of OpenUtau. A note that goes on in the next one ends where the
--- next one starts, as OpenUtau holds a vowel only over notes that touch. A
--- rest of more than `rest` beats is silent, and nothing goes on after it.
local function stop_tick(list, lyrics, index, rest)
  local note, after = list[index], list[index + 1]
  local stop = note.start + note.length
  local touches = after
    and after.start > note.start
    and not sung.breaks(after.start - stop, rest)
    and sung.continues(lyrics[index + 1])
  return round((touches and after.start or stop) * TICKS)
end

--- The properties that the engine reads for a note: `ph` comes from the
--- phonemes that the piano roll keeps (`phonemes`), when there are some.
local function sung_props(props, own)
  if type(props.phonemes) ~= "table" then return props end
  local out = {}
  for k, v in pairs(props) do
    out[k] = v
  end
  out.phonemes = nil
  out.ph = sung.overrides(props.phonemes, own or {})
  return out
end

--- The whole project as the engine sees it.
function M.snapshot()
  local tempos, sigs, key = M.tempo_map()
  local snap = {
    tempos = tempos,
    sigs = sigs,
    parts = {},
    vparts = {},
    tempo = key,
  }
  local default_lyric = paw.opt.utau_default_lyric
  for _, vocal in ipairs(M.vocal_parts()) do
    if M.frozen(vocal.part) then goto next_part end
    local id = tostring(vocal.part)
    local config = M.config(vocal.part)
    local options = {}
    for key, value in pairs(type(config.options) == "table" and config.options or {}) do
      options[key] = value
    end
    if config.voice_color then options.subbank = config.voice_color end
    local guess = (config.phonemizer or "") == "" and {} or nil
    snap.parts[#snap.parts + 1] = {
      id = id,
      name = api.part_get(vocal.part, "name"),
      muted = api.part_get(vocal.part, "mute"),
      config = {
        singer = config.singer,
        phonemizer = config.phonemizer,
        renderer = config.renderer,
        resampler = config.resampler,
        wavtool = config.wavtool,
        options = options,
      },
    }
    local extra = M.extra_curves(vocal.part)
    local sources = curve_sources(vocal.part, vocal.device, extra)
    for _, clip in ipairs(api.clip_list(vocal.part)) do
      if clip.kind == "midi" then
        local vpart = {
          id = tostring(clip.id),
          clip = clip.id,
          part = id,
          name = clip.name,
          muted = clip.muted,
          pos = round(clip.start * TICKS),
          dur = math.max(1, round(clip.length * TICKS)),
          notes = {},
          curves = {},
          ids = {},
        }
        local list = api.clip_notes(clip.id)
        local read = {}
        for index, note in ipairs(list) do
          read[index] = sung_note(config, note)
        end
        local lyrics, pieces = sung.lyrics(read, paw.opt.phrase_rest, default_lyric)
        if guess then
          for _, lyric in pairs(lyrics) do
            if not sung.continues(lyric) and lyric ~= "R" and lyric ~= "r" then guess[#guess + 1] = lyric end
          end
        end
        local own = M.own[clip.id] or {}
        for index, note in ipairs(list) do
          local lyric = lyrics[index]
          if note.start >= 0 and note.start < clip.length and lyric ~= "R" and lyric ~= "r" then
            local pos = round(note.start * TICKS)
            local stop = math.min(stop_tick(list, lyrics, index, paw.opt.phrase_rest), vpart.dur)
            local key = M.note_key(pos, note.pitch)
            local props = sung_props(payload.props(note), own[key])
            vpart.ids[key] = index
            vpart.notes[#vpart.notes + 1] = {
              id = index,
              pos = pos,
              dur = math.max(1, stop - pos),
              tone = note.pitch,
              offsets = props.ph,
              payload = payload.encode(index, lyric, props, pieces[index]),
            }
          end
        end
        local curves, list = curves_for(clip, sources, extra)
        for _, item in ipairs(list) do
          vpart.curves[#vpart.curves + 1] = { id = item.abbr, abbr = item.abbr, knots = curves[item.abbr] }
        end
        snap.vparts[#snap.vparts + 1] = vpart
      end
    end
    local language = guess and sung.latin_language(guess)
    if language then options.language = language:lower() end
    ::next_part::
  end
  return snap
end

-- Sending it -------------------------------------------------------------------

local function key_of(list, fn)
  local pieces = {}
  for i, item in ipairs(list) do
    pieces[i] = fn(item)
  end
  return table.concat(pieces, "\0")
end

local function note_key(n) return n.id .. ":" .. n.pos .. ":" .. n.dur .. ":" .. n.tone .. ":" .. n.payload end

local function curve_key(c)
  return key_of(c.knots, function(k) return string.format("%.6f/%.6f", k[1], k[2]) end)
end

local function config_key(c)
  local options = {}
  for k, v in pairs(c.options) do
    options[#options + 1] = k .. "=" .. tostring(v)
  end
  table.sort(options)
  return table.concat({
    c.singer or "",
    c.phonemizer or "",
    c.renderer or "",
    c.resampler or "",
    c.wavtool or "",
    table.concat(options, ","),
  }, "\0")
end

local function part_key(t) return table.concat({ t.name, tostring(t.muted), config_key(t.config) }, "\0") end

local function vpart_key(p) return table.concat({ p.part, p.pos, p.dur, p.name, tostring(p.muted) }, "\0") end

local function index(list)
  local out = {}
  for _, item in ipairs(list) do
    out[item.id] = item
  end
  return out
end

local function touch(part) expected[part] = seq end

local forget_render_errors, forget_sung_errors

local function await_phonemes(vpart)
  resent[vpart.clip] = #vpart.notes > 0 and { seq = seq, at = api.now(), part = vpart.part } or nil
  forget_render_errors(vpart.clip)
end

--- Send the whole project.
local function send_full(snap)
  seq = seq + 1
  for _, t in ipairs(snap.parts) do
    touch(t.id)
  end
  resent, fresh_after = {}, {}
  for _, p in ipairs(snap.vparts) do
    await_phonemes(p)
  end
  engine.send(proto.encode.sync_project({
    seq = seq,
    tempos = snap.tempos,
    sigs = snap.sigs,
    parts = snap.parts,
    vparts = snap.vparts,
  }))
  sent = snap
end

--- Send what changed since the engine last heard. Nothing when nothing did.
local function send_delta(snap)
  local d = {
    remove_parts = {},
    upsert_parts = {},
    remove_vparts = {},
    upsert_vparts = {},
    remove_notes = {},
    upsert_notes = {},
    curves = {},
  }
  local any = false
  local old_parts, new_parts = index(sent.parts), index(snap.parts)
  local old_vparts, new_vparts = index(sent.vparts), index(snap.vparts)
  seq = seq + 1
  if snap.tempo ~= sent.tempo then
    d.tempos, d.sigs, any = snap.tempos, snap.sigs, true
    for _, t in ipairs(snap.parts) do
      touch(t.id)
    end
  end
  for id in pairs(old_parts) do
    if not new_parts[id] then
      d.remove_parts[#d.remove_parts + 1] = id
      any = true
    end
  end
  local voices = {}
  for _, t in ipairs(snap.parts) do
    local old = old_parts[t.id]
    if not old or part_key(old) ~= part_key(t) then
      d.upsert_parts[#d.upsert_parts + 1] = t
      touch(t.id)
      any = true
    end
    if old and config_key(old.config) ~= config_key(t.config) then voices[t.id] = true end
  end
  for id, p in pairs(old_vparts) do
    if not new_vparts[id] then resent[p.clip] = nil end
    if not new_vparts[id] and new_parts[p.part] then
      d.remove_vparts[#d.remove_vparts + 1] = id
      touch(p.part)
      any = true
    end
  end
  for _, p in ipairs(snap.vparts) do
    local old = old_vparts[p.id]
    if not old or vpart_key(old) ~= vpart_key(p) then
      d.upsert_vparts[#d.upsert_vparts + 1] = p
      touch(p.part)
      any = true
    end
    -- The engine only phonemizes notes again for a new voice when they
    -- change, so the notes of a part with a new voice are sent again.
    if not old or voices[p.part] or key_of(old.notes, note_key) ~= key_of(p.notes, note_key) then
      -- Note ids are positions in the clip, so a changed part is sent whole.
      if old and #old.notes > 0 then
        local ids = {}
        for i, n in ipairs(old.notes) do
          ids[i] = n.id
        end
        d.remove_notes[#d.remove_notes + 1] = { vpart = p.id, ids = ids }
      end
      d.upsert_notes[#d.upsert_notes + 1] = { vpart = p.id, notes = p.notes }
      await_phonemes(p)
      touch(p.part)
      any = true
    end
    local changed = {}
    local old_curves = old and index(old.curves) or {}
    for _, c in ipairs(p.curves) do
      local before = old_curves[c.abbr]
      if (before and curve_key(before) or "") ~= curve_key(c) then changed[#changed + 1] = c end
    end
    -- A curve no longer drawn (a renderer curve taken off) is cleared.
    local now_curves = index(p.curves)
    for abbr, c in pairs(old_curves) do
      if not now_curves[abbr] and #c.knots > 0 then changed[#changed + 1] = { id = abbr, abbr = abbr, knots = {} } end
    end
    if #changed > 0 then
      d.curves[#d.curves + 1] = { vpart = p.id, curves = changed }
      touch(p.part)
      any = true
    end
  end
  if not any then
    seq = seq - 1
    return false
  end
  d.seq = seq
  engine.send(proto.encode.apply_delta(d))
  sent = snap
  return true
end

--- Give every vocal device a voice of its own. A device keeps its voice,
--- and of two with one voice (a part and its copy) the older device keeps
--- it: only the others get a number that no device has. Voices outlive
--- parts and projects, so one that is handed out again starts empty.
function M.assign_voices()
  local vocals, owner = M.vocal_parts(), {}
  local function voice_of(vocal) return voices.voice_of(vocal.device) end
  for _, vocal in ipairs(vocals) do
    local voice = voice_of(vocal)
    if voice and (not owner[voice] or vocal.device < owner[voice]) then owner[voice] = vocal.device end
  end
  local free = 1
  for _, vocal in ipairs(vocals) do
    if owner[voice_of(vocal)] ~= vocal.device then
      while owner[free] do
        free = free + 1
      end
      owner[free] = vocal.device
      api.device_set_param(vocal.device, "voice", free)
      voices.clear(vocal.device)
      M.received[tostring(vocal.part)] = nil
    end
  end
end

local put_waiting
--- The audio of phrases whose part had no vocal device when it came, by
--- part key and hash: `{ message, raw }`. It goes to the device when the
--- device comes.
local waiting_audio = {}

--- Empty the voices of every vocal part, for a project that was just loaded.
function M.clear_voices()
  M.layouts, M.received, M.phonemes, M.pitch, M.own = {}, {}, {}, {}, {}
  waiting_audio = {}
  M.assign_voices()
  for _, vocal in ipairs(M.vocal_parts()) do
    voices.clear(vocal.device)
  end
end

--- Bring the engine up to date with the project now. Starts the engine when
--- there is a vocal part to sing.
local function sync_engine()
  M.assign_voices()
  put_waiting()
  if #M.vocal_parts() == 0 and engine.state == "off" then return end
  if engine.state == "off" then engine.start() end
  if not engine.connected() or engine.state == "failed" then return end
  local snap = M.snapshot()
  if not sent then
    send_full(snap)
  else
    send_delta(snap)
  end
end

local problems_due = false

--- Publish what the notes cannot sing (utau.problems) at the end of this
--- turn, once, however many phonemes the engine sent in it.
function M.refresh_problems()
  if problems_due then return end
  problems_due = true
  paw.defer(function()
    if not problems_due then return end
    problems_due = false
    require("utau.problems").refresh()
  end, 0)
end

--- Bring the engine up to date with the project now, and publish what the
--- notes cannot sing (utau.problems).
function M.sync()
  dirty = false
  sync_engine()
  problems_due = false
  require("utau.problems").refresh()
end

--- Sync at the end of this turn, once, however many edits it made.
function M.schedule()
  if dirty then return end
  dirty = true
  paw.defer(function()
    if dirty then M.sync() end
  end, 0)
end

function M.send_transport()
  local t = api.transport_get()
  local sec = paw.tempo.beats_to_seconds(t.position)
  engine.send(proto.encode.transport(t.playing, sec, paw.tempo.beats_to_seconds(paw.cursor.beat)))
end

engine.on_connect = function()
  sent = nil
  engine.send(proto.encode.render_policy({
    draft = paw.opt.utau_drafts,
    final_delay_ms = paw.opt.utau_final_delay,
  }))
  engine.send(proto.encode.request_singers(false))
  M.sync()
  M.send_transport()
end

-- What comes back ----------------------------------------------------------------

local function vocal_device(part_key_str)
  local id = tonumber(part_key_str)
  return id and pcall(api.part_get, id, "id") and M.device_of(id)
end

local function put(device, message, raw)
  voices.put(device, message.hash, message.start, message.rate, message.channels, message.quality, raw)
end

--- The first line of a message of the engine: the rest (a trace, the
--- paths of a library) goes to the log of paw only.
local function first_line(text) return (tostring(text):match("^[^\n]*")) end

--- Which clips a layout keeps: those still in it, and
--- old ones under a phrase that is being rendered, until it arrives.
local function retained(layout, have)
  local keep, current = {}, {}
  for _, p in ipairs(layout.phrases) do
    current[p.hash] = p
    if have[p.hash] and p.state ~= proto.state.error then keep[#keep + 1] = p.hash end
  end
  for hash, clip in pairs(have) do
    if not current[hash] and clip.start then
      for _, p in ipairs(layout.phrases) do
        local busy = p.state == proto.state.pending or p.state == proto.state.rendering
        if busy and p.start < clip.stop and p.stop > clip.start then
          keep[#keep + 1] = hash
          break
        end
      end
    end
  end
  return keep
end

--- Whether the engine speaks protocol 1.`minor` or a later one.
local function engine_has(minor)
  local version = engine.info and engine.info.version
  if not version then return false end
  local _, has = proto.version_parts(version)
  return has >= minor
end

--- Keep the audio of a phrase as received from the device of its part.
local function receive(device, part_key, m, raw)
  local have = M.received[part_key] or {}
  M.received[part_key] = have
  local old = have[m.hash]
  if old and old.quality > m.quality then return end
  put(device, m, raw)
  local silent = m.quality >= 1 and voices.is_silent(raw)
  have[m.hash] = { quality = m.quality, start = m.start, stop = m.start + m.frames / m.rate, silent = silent }
  if silent or old and old.silent then M.refresh_problems() end
end

--- The hashes of the phrases of the last layout of the part `part_key`,
--- as a set, or nil before its first layout.
local function layout_hashes(part_key)
  local layout = M.layouts[part_key]
  if not layout then return nil end
  local set = {}
  for _, p in ipairs(layout.phrases) do
    set[p.hash] = true
  end
  return set
end

--- Forget the waiting audio of the part `part_key` whose phrase is not in
--- its last layout: an edit made that version of the phrase old.
local function drop_old_waiting(part_key)
  local list, current = waiting_audio[part_key], layout_hashes(part_key)
  if not (list and current) then return end
  for hash in pairs(list) do
    if not current[hash] then list[hash] = nil end
  end
end

--- Put the audio that waits for the device of a part, when it is there,
--- for the phrases that the last layout of the part still has.
function put_waiting()
  for part_key, list in pairs(waiting_audio) do
    local device = vocal_device(part_key)
    if device then
      drop_old_waiting(part_key)
      waiting_audio[part_key] = nil
      for _, kept in pairs(list) do
        receive(device, part_key, kept.message, kept.raw)
      end
      api.ui_redraw()
    elseif not tonumber(part_key) or not pcall(api.part_get, tonumber(part_key), "id") then
      waiting_audio[part_key] = nil
    end
  end
end

--- The hashes of the final phrases of the layout of the part `part_key`
--- whose audio the extension does not have.
function M.missing_audio(part_key)
  local layout = M.layouts[part_key]
  local have = M.received[part_key] or {}
  local waiting = waiting_audio[part_key] or {}
  local out = {}
  for _, p in ipairs(layout and layout.phrases or {}) do
    if p.state == proto.state.final and not have[p.hash] and not waiting[p.hash] then out[#out + 1] = p.hash end
  end
  return out
end

--- Ask the engine for the audio of the final phrases of the part
--- `part_key` that the extension does not have. Gives the count asked for.
function M.want_audio(part_key)
  local hashes = M.missing_audio(part_key)
  if #hashes > 0 and engine_has(1) then engine.send(proto.encode.audio_wanted(part_key, hashes)) end
  return #hashes
end

engine.handlers.PhraseLayout = function(m)
  arrivals = arrivals + 1
  m.arrival = arrivals
  M.layouts[m.part] = m
  local part_id = tonumber(m.part)
  if part_id then paw.editor.controls.changed(part_id) end
  forget_sung_errors(m)
  local device = vocal_device(m.part)
  local have = M.received[m.part] or {}
  local keep = retained(m, have)
  local kept = {}
  for _, hash in ipairs(keep) do
    kept[hash] = have[hash]
  end
  M.received[m.part] = kept
  if device then voices.keep(device, keep) end
  drop_old_waiting(m.part)
  put_waiting()
  M.want_audio(m.part)
  api.ui_redraw()
end

engine.handlers.PhraseAudio = function(m, frame)
  if m.purpose == 1 and M.on_audition then return M.on_audition(m, frame.raw) end
  if m.purpose ~= 0 then return end
  local device = vocal_device(m.part)
  if not device then
    local list = waiting_audio[m.part] or {}
    waiting_audio[m.part] = list
    local old = list[m.hash]
    if not (old and old.message.quality > m.quality) then list[m.hash] = { message = m, raw = frame.raw } end
    return
  end
  receive(device, m.part, m, frame.raw)
  api.ui_redraw()
end

--- The phrases of the last layout of the part `part_key` whose final audio
--- is only silence.
local function silent_phrases(part_key)
  local layout, have, out = M.layouts[part_key], M.received[part_key] or {}, {}
  for _, p in ipairs(layout and layout.phrases or {}) do
    if have[p.hash] and have[p.hash].silent then out[#out + 1] = p end
  end
  return out
end

--- The seconds of the song where the note `note` of the vpart `vpart`
--- starts and ends.
local function note_seconds(vpart, note)
  local from = (vpart.pos + note.pos) / TICKS
  return paw.tempo.beats_to_seconds(from), paw.tempo.beats_to_seconds(from + note.dur / TICKS)
end

--- The phrase of `phrases` that sings a note from `start` to `stop`
--- seconds: the one that holds most of it. A phrase can start before its
--- first note (a consonant), over the end of the note before, and also a
--- little after its first note.
local function phrase_of(phrases, start, stop)
  local best, most = nil, 0
  for _, p in ipairs(phrases) do
    local held = math.min(p.stop, stop) - math.max(p.start, start)
    if held > most then
      best, most = p, held
    end
  end
  return best
end

--- The places of the first note of each phrase of `clip` whose audio is
--- only silence.
function M.silent_notes(clip)
  local vpart = M.sent_vpart(clip)
  local silent, out = {}, {}
  for _, p in ipairs(vpart and silent_phrases(vpart.part) or {}) do
    silent[p] = true
  end
  if not next(silent) then return out end
  for _, n in ipairs(vpart.notes) do
    local phrase = phrase_of(M.layouts[vpart.part].phrases, note_seconds(vpart, n))
    if phrase and silent[phrase] then
      out[#out + 1] = n.id
      silent[phrase] = nil
    end
  end
  return out
end

--- Whether the engine works on the phonemes of `clip`: it received notes
--- of the clip and has not sent their phonemes back.
function M.phonemizing(clip) return resent[clip] ~= nil end

--- The vpart of `clip` that the engine last received, or nil.
function M.sent_vpart(clip)
  if not sent then return nil end
  if not sent.by_clip then
    sent.by_clip = {}
    for _, vpart in ipairs(sent.vparts) do
      sent.by_clip[vpart.clip] = vpart
    end
  end
  return sent.by_clip[clip]
end

--- Keep the phonemes that the phonemizer sings with no override, from the
--- phonemes `notes` of `clip` that the engine sang with the overrides of
--- the vpart it last received. Returns whether a note has such phonemes
--- for the first time: a note that moved has a new key, and the offsets of
--- its kept phonemes are sent only after this.
local function keep_own(clip, notes)
  local vpart = M.sent_vpart(clip)
  if not vpart then return false end
  local own = M.own[clip] or {}
  local fresh = {}
  local learned = false
  for _, n in ipairs(vpart.notes) do
    local key = M.note_key(n.pos, n.tone)
    local offsets = {}
    for _, o in ipairs(n.offsets or {}) do
      offsets[o.index + 1] = o
    end
    local list = {}
    for k, p in ipairs(notes[n.id] or {}) do
      local o = offsets[k] or {}
      local was = own[key] and own[key][k]
      local name = o.phoneme and was and was.phoneme or (p.phoneme ~= "" and p.phoneme or p.alias)
      list[k] = { phoneme = name, tick = sung.ticks(p.start - n.pos - (o.offset or 0)) }
    end
    fresh[key] = list
    learned = learned or own[key] == nil
  end
  M.own[clip] = fresh
  return learned
end

--- Whether `list` is how OpenUtau says that a phonemizer refused a note:
--- one phoneme with this name, in error.
local function is_refusal(list) return #list == 1 and list[1].phoneme == "error" and (list[1].flags or 0) % 2 == 1 end

engine.handlers.Phonemes = function(m)
  local clip = tonumber(m.vpart)
  if not clip then return end
  local notes, refused = {}, {}
  for _, n in ipairs(m.notes) do
    notes[n.id] = n.phonemes
    if is_refusal(n.phonemes) then refused[n.id] = "it gives no reason" end
  end
  for _, r in ipairs(m.refused or {}) do
    refused[r.id] = first_line(r.reason)
  end
  local fallback = {}
  for _, id in ipairs(m.fallback or {}) do
    fallback[id] = true
  end
  M.phonemes[clip] = { seq = m.seq, notes = notes, fallback = fallback, refused = refused }
  local waiting = resent[clip]
  if not (waiting and m.seq < waiting.seq) and keep_own(clip, notes) then M.schedule() end
  if waiting and m.seq >= waiting.seq then
    -- The phrases made from these come in a layout after this.
    arrivals = arrivals + 1
    fresh_after[waiting.part] = arrivals
    resent[clip] = nil
  end
  M.refresh_problems()
  api.ui_redraw()
end

engine.handlers.RenderedPitch = function(m)
  local clip = tonumber(m.vpart)
  if not clip then return end
  local entry = M.pitch[clip]
  if not entry or entry.step ~= m.step then
    entry = { step = m.step, ticks = {} }
    M.pitch[clip] = entry
  end
  for i, cents in ipairs(m.cents) do
    local tick = m.start + (i - 1) * m.step
    entry.ticks[tick] = cents >= 0 and cents or nil
  end
  api.ui_redraw()
end

--- The singer a name or part of one means: an exact id or name first.
function M.find_singer(query)
  query = tostring(query):lower()
  for _, s in ipairs(M.singers) do
    if s.id:lower() == query or s.name:lower() == query then return s end
  end
  for _, s in ipairs(M.singers) do
    if (s.name .. " " .. s.id):lower():find(query, 1, true) then return s end
  end
end

--- The phonemizer that sings the part `part_id` when its notes have none
--- of their own: the part's, else the singer's. An id, or "".
function M.phonemizer_of(part_id) return M.note_phonemizer(M.config(part_id), {}) end

--- The phonemizers that the engine lists that `query` names (see
--- `sung.find`): of several, those of the family that sings the part
--- `part_id` now.
function M.find_phonemizers(query, part_id)
  local prefer = part_id and M.device_of(part_id) and M.phonemizer_of(part_id)
  return sung.find(query, M.phonemizers, prefer)
end

--- Give a vocal part the singer a name means, now or, before the engine
--- has listed its singers, as soon as it has.
function M.choose_singer(part_id, query)
  if #M.singers == 0 then
    M.pending_singers[part_id] = query
    if engine.state == "off" then M.sync() end
    return nil
  end
  local s = M.find_singer(query)
  if s then M.configure(part_id, { singer = s.id }) end
  return s
end
M.pending_singers = {}

engine.handlers.SingerList = function(m)
  M.singers = m
  for part, query in pairs(M.pending_singers) do
    M.pending_singers[part] = nil
    if pcall(api.part_get, part, "id") and M.device_of(part) then
      local s = M.choose_singer(part, query)
      if not s then paw.notify("utau: no singer matches `" .. query .. "`", "warn") end
    end
  end
end
engine.handlers.RendererList = function(m) M.renderers = m end
engine.handlers.PhonemizerList = function(m) M.phonemizers = m end
engine.handlers.Progress = function(m) M.progress = m end

-- The errors that the engine logged since the last message told them. A
-- failed render has a message of its own (handlers.Error), and since
-- protocol 1.2 a refused note has one too (handlers.Phonemes).
local logged_errors = { count = 0 }

--- Whether a line of the engine's log is an error. The line of the CUDA
--- detector on a machine with no CUDA GPU is not: DiffSinger then sings on
--- the processor.
local function is_error(m)
  if (m.level or 0) < proto.log_level.error then return false end
  return not tostring(m.message):find("%[CUDA DETECTOR%] libcuda%.so not found")
end

engine.handlers.Log = function(m)
  M.log[#M.log + 1] = m
  if #M.log > 500 then table.remove(M.log, 1) end
  if not is_error(m) or m.source == "render" then return end
  api.log("utau engine: " .. tostring(m.message), "error")
  if engine_has(2) and tostring(m.message):find("^phonemizer error ") then return end
  logged_errors.count, logged_errors.last = logged_errors.count + 1, first_line(m.message)
  if logged_errors.count > 1 then return end
  paw.defer(function()
    local count = logged_errors.count
    paw.notify(
      string.format(
        "utau: the engine logged %d %s, the last: %s (:utau.status lists them)",
        count,
        count == 1 and "error" or "errors",
        tostring(logged_errors.last)
      ),
      "warn"
    )
    logged_errors.count = 0
  end, 0)
end

--- Whether the engine said that the machine has no CUDA GPU, so that
--- DiffSinger renders on the processor.
function M.no_cuda()
  for _, line in ipairs(M.log) do
    if tostring(line.message):find("^%[CUDA DETECTOR%] libcuda%.so not found") then return true end
  end
  return false
end

--- The first lines of the errors of the engine's log, newest last, at most `limit`.
function M.log_errors(limit)
  local out = {}
  for i = #M.log, 1, -1 do
    if #out >= limit then break end
    if is_error(M.log[i]) then table.insert(out, 1, first_line(M.log[i].message)) end
  end
  return out
end

--- The phonemizer that a test of the voicebank chose for each part with no
--- phonemizer, by part id: the engine sings the part with it.
M.chosen = {}

engine.handlers.PhonemizerChosen = function(m)
  local part_id = tonumber(m.part)
  if not (part_id and pcall(api.part_get, part_id, "id")) or M.chosen[part_id] == m.phonemizer then return end
  M.chosen[part_id] = m.phonemizer
  local singer = M.config(part_id).singer
  local found = singer and M.find_singer(singer)
  paw.notify(
    string.format(
      "utau: %s: %s has no phonemizer of its own, and the lyrics are English. "
        .. "It sings with %s (%d of %d test phonemes in the voicebank). :utau.phonemizer changes it.",
      api.part_get(part_id, "name"),
      found and found.name or singer or "the voicebank",
      (sung.display_name(m.phonemizer, M.phonemizers):gsub(" [Pp]honemizer$", "")),
      m.matched,
      m.total
    )
  )
end

local tell_failure

--- The diagnostics of the notes that did not render, by clip: the
--- namespace of `paw.diagnostic` and what each clip has.
M.RENDER = "utau.render"
local render_errors = {}

--- What a failed request of OpenUtau's says, by the name of its class.
local FAILURES = {
  CutOffBeforeOffsetError = "ends before it starts (cutoff before offset)",
  CutOffExceedDurationError = "ends after the end of its sound file (cutoff past its end)",
}

--- A place in the song as a message names it: `86.2`.
local function bar_text(beat) return (paw.time.format(beat):gsub("%.00$", "")) end

--- Forget the notes of `clip` that did not render: its notes went to the
--- engine again.
function forget_render_errors(clip)
  if not render_errors[clip] then return end
  render_errors[clip] = nil
  paw.diagnostic.reset(M.RENDER, clip)
end

--- Forget the notes that did not render of the phrases that `layout` gives
--- as sung now (after `gR`), and of the phrases that it has not any more.
function forget_sung_errors(layout)
  local failed = {}
  for _, p in ipairs(layout.phrases) do
    if p.state ~= proto.state.final then failed[p.start or 0] = true end
  end
  for clip, list in pairs(render_errors) do
    local ok, info = pcall(api.clip_get, clip)
    if ok and tostring(info.part) == layout.part then
      local kept = {}
      for _, entry in ipairs(list) do
        if failed[entry.phrase] then kept[#kept + 1] = entry end
      end
      if #kept == 0 then
        forget_render_errors(clip)
      elseif #kept < #list then
        render_errors[clip] = kept
        paw.diagnostic.set(M.RENDER, clip, kept)
      end
    end
  end
end

--- The words of a failed render of a note: the alias, what is wrong with
--- it and the line of `oto.ini` that gives it. A failure that is not of
--- one request (no `kind`) gives the alias and the engine's message.
local function failure_words(m, part_id)
  if (m.kind or "") == "" then return string.format("the alias `%s`, %s", tostring(m.alias), tostring(m.message)) end
  local singer = M.config(part_id).singer
  local found = singer and M.find_singer(singer)
  local bank = (found and found.name or singer or "the voicebank")
    .. ((m.oto_set or "") ~= "" and ("/" .. m.oto_set) or "")
  local line = (m.oto_line or 0) > 0 and ("oto.ini line " .. m.oto_line .. " of ") or "oto.ini of "
  return string.format(
    "the alias `%s` %s, %s%s",
    tostring(m.alias),
    FAILURES[m.kind] or ("cannot be sung (" .. tostring(m.kind) .. ")"),
    line,
    bank
  )
end

--- The failures of this turn that are not told yet, by part id, in the
--- order they came: the words of each, and whether a note failed.
local untold = {}

--- Tell the failures of this turn: one message for each part. One failure
--- is told whole; more give their count and the first.
local function tell_failures()
  local parts = untold
  untold = {}
  for part_id, list in pairs(parts) do
    local ok, name = pcall(api.part_get, part_id, "name")
    name = ok and name or tostring(part_id)
    local first = list[1]
    if #list == 1 then
      local advice = first.note and ". Change the lyric, or fix the line in the voicebank" or ""
      paw.notify(string.format("utau: %s, %s%s", name, first.words, advice), "warn")
    else
      paw.notify(
        string.format("utau: %s: %d phrases cannot be sung. The first: %s. ]q lists them", name, #list, first.words),
        "warn"
      )
    end
  end
end

--- Keep the words of a failure of the part `part_id` to tell at the end
--- of this turn. `note` is true when a request of a note failed, which a
--- change of the lyric or of the voicebank fixes.
function tell_failure(part_id, words, note)
  if next(untold) == nil then paw.defer(tell_failures, 0) end
  local list = untold[part_id] or {}
  untold[part_id] = list
  list[#list + 1] = { words = words, note = note }
end

--- The failures of the phrases of each part, by part id, as a render
--- names them: the words of each, with its bar, by the start of its phrase
--- in seconds, as the layout of the part gives it.
local phrase_failures = {}

--- Keep `words`, the failure of the phrase of part `part_id` that starts at
--- `start` seconds, for the next render.
local function keep_failure(part_id, start, words)
  local list = phrase_failures[part_id] or {}
  phrase_failures[part_id] = list
  list[start or 0] = words
end

--- Say where a phrase did not render. A failure that names a note gives
--- its bar, its lyric and its alias (and for a failed request, the line of
--- `oto.ini`), and puts the note in the quickfix list; another failure
--- names the bars of the phrase.
local function render_failed(m)
  local part_id, clip = tonumber(m.part), tonumber(m.vpart)
  if not (part_id and pcall(api.part_get, part_id, "id")) then
    return paw.notify("utau: " .. tostring(m.message), "warn")
  end
  local ok, info = pcall(api.clip_get, clip)
  local note = ok and (m.note or 0) > 0 and api.clip_notes(clip)[m.note]
  if not note then
    local from, to = paw.time.to_beat(m.start or 0), paw.time.to_beat(m.stop or 0)
    local words = string.format("bars %s to %s: %s", bar_text(from), bar_text(to), tostring(m.message))
    keep_failure(part_id, m.start, words)
    return tell_failure(part_id, words)
  end
  local lyric = "`" .. (note.lyric ~= nil and note.lyric ~= "" and note.lyric or tostring(m.lyric)) .. "`"
  local words = lyric .. ": " .. failure_words(m, part_id)
  local where = string.format("bar %s, %s", bar_text(info.start + note.start), words)
  keep_failure(part_id, m.start, where)
  local list = render_errors[clip] or {}
  render_errors[clip] = list
  local entry =
    { notes = { m.note }, severity = "error", rule = "render", source = "utau", message = words, phrase = m.start or 0 }
  for i, old in ipairs(list) do
    if old.notes[1] == m.note then
      if old.message == words then return end
      table.remove(list, i)
      break
    end
  end
  list[#list + 1] = entry
  paw.diagnostic.set(M.RENDER, clip, list)
  tell_failure(part_id, where, (m.kind or "") ~= "")
end

engine.handlers.Error = function(m)
  if m.code == proto.error_code.render_failed and (m.part or "") ~= "" then return render_failed(m) end
  local level = m.fatal and "error" or "warn"
  if m.code ~= proto.error_code.config_adjusted then paw.notify("utau: " .. tostring(m.message), level) end
  -- The engine lost track of something: start over from the whole project.
  if m.code == proto.error_code.invalid_state and not m.fatal then
    sent = nil
    M.schedule()
  end
end

-- Waiting ------------------------------------------------------------------------

--- Pump the engine until `fn()` is true or `seconds` pass. Returns whether
--- it became true. For scripts and offline renders; the UI pumps on a timer.
function M.wait(fn, seconds)
  local deadline = api.real_ms() + (seconds or 60) * 1000
  while true do
    if dirty then M.sync() end
    engine.pump()
    if fn() then return true end
    if engine.state == "failed" or engine.state == "missing" then return false end
    if api.real_ms() > deadline then return false end
    api.sleep(10)
  end
end

--- Whether a part has notes and the engine found nothing it can sing in
--- them: every note's phonemes are missing from the voicebank. Until the
--- phonemes are in, a layout without phrases only means it is not done.
function M.unsingable(part_key_str)
  for _, vpart in ipairs(sent and sent.vparts or {}) do
    if vpart.part == part_key_str and #vpart.notes > 0 then
      local got = M.phonemes[vpart.clip]
      if not got then return false end
      for _, n in ipairs(vpart.notes) do
        local list = got.notes[n.id]
        if not list or #list == 0 then return false end
        for _, p in ipairs(list) do
          if p.flags % 2 == 0 then return false end
        end
      end
    end
  end
  return true
end

--- Whether a vocal part's final audio is all with its device.
function M.rendered(part_id)
  local key = tostring(part_id)
  local wanted = expected[key]
  -- Without a singer a part is silent, and that is final too; a frozen
  -- one plays its audio.
  if M.frozen(part_id) or not wanted or not M.config(part_id).singer then return true end
  local layout = M.layouts[key]
  if not layout or layout.seq < wanted then return false end
  if layout.arrival <= (fresh_after[key] or 0) then return false end
  for _, waiting in pairs(resent) do
    if waiting.part == key and api.now() - waiting.at < PHONEMIZE_GRACE then return false end
  end
  if #layout.phrases == 0 and not M.unsingable(key) then return false end
  local have = M.received[key] or {}
  for _, p in ipairs(layout.phrases) do
    if p.state ~= proto.state.error then
      if p.state ~= proto.state.final then return false end
      if not have[p.hash] or have[p.hash].quality < 1 then return false end
    end
  end
  return true
end

local function has_notes(part_id)
  for _, clip in ipairs(api.clip_list(part_id)) do
    if clip.kind == "midi" and (clip.note_count or 0) > 0 then return true end
  end
  return false
end

--- Wait until every vocal part is sung at final quality. Returns whether
--- that happened, and why not.
function M.finish(seconds)
  local parts = {}
  for _, vocal in ipairs(M.vocal_parts()) do
    if has_notes(vocal.part) and not M.frozen(vocal.part) then parts[#parts + 1] = vocal.part end
  end
  if #parts == 0 then return true end
  M.sync()
  if engine.state == "missing" or engine.state == "failed" then return false, engine.reason end
  local done = M.wait(function()
    if not engine.connected() or engine.state ~= "ready" then return false end
    if dirty or not sent then M.sync() end
    for _, part in ipairs(parts) do
      if not M.rendered(part) then return false end
    end
    return true
  end, seconds)
  if done then return true end
  return false, engine.reason or "timed out waiting for the engine"
end

--- Whether part `id`, or a group that holds it, is one of `parts`.
local function inside(id, parts)
  local at = id
  while at do
    for _, p in ipairs(parts) do
      if p == at then return true end
    end
    at = paw.groups.of(at)
  end
  return false
end

--- Whether a clip of part `id` with notes plays between the beats `from`
--- and `to` (no `to`: to the end of the song).
local function notes_between(id, from, to)
  for _, clip in ipairs(api.clip_list(id)) do
    local plays = clip.kind == "midi" and (clip.note_count or 0) > 0
    if plays and clip.start + clip.length > from and (not to or clip.start < to) then return true end
  end
  return false
end

--- Whether a render of `span` hears part `id`: the part is in it (a span
--- with no parts has all the parts that are not muted), and a clip of the
--- part plays notes in its time.
local function in_span(id, span)
  if not span then return has_notes(id) end
  if span.parts and #span.parts > 0 then
    if not inside(id, span.parts) then return false end
  elseif api.part_get(id, "mute") then
    return false
  end
  return notes_between(id, span.start or 0, span["end"])
end

--- The vocal parts with notes in `span` that a render needs the singing
--- of: all of them without a span.
local function parts_to_sing(span)
  local parts = {}
  for _, vocal in ipairs(M.vocal_parts()) do
    if not M.frozen(vocal.part) and in_span(vocal.part, span) then parts[#parts + 1] = vocal.part end
  end
  return parts
end

--- What the singing of a render can do when it stalls.
M.REMEDY = ":utau.restart starts the singing engine again"

--- The fewest milliseconds between two starts of the engine after a
--- stall: an export of stems waits once for each file.
M.RESTART_EVERY = 300000

local restarted_at

--- A render waited a minute and the engine sang nothing (`paw.render`
--- asks once in each wait): start the engine again, at most once in
--- `M.RESTART_EVERY`, and give the words of what was done, and true when
--- it started again. Nil when the engine is not up, so there is nothing
--- to start again.
function M.stalled(span)
  if engine.state ~= "ready" or #parts_to_sing(span) == 0 then return nil end
  local now = api.now()
  if restarted_at and now - restarted_at < M.RESTART_EVERY then
    local ago = math.floor((now - restarted_at) / 1000)
    local words = "utau: the singing engine makes no progress, and paw started it again %d s ago,"
      .. " so it does not start it again (%s)"
    return words:format(ago, M.REMEDY), false
  end
  restarted_at = now
  engine.stop()
  M.sync()
  return "utau: the singing engine made no progress for a minute, so paw started it again (" .. M.REMEDY .. ")", true
end

--- The time of `span` in seconds of the song, with its tail: the song
--- plays on in the tail. No end is the end of the song.
local function seconds_of(span)
  if not span then return 0, math.huge end
  local from = paw.tempo.beats_to_seconds(span.start or 0)
  local to = span["end"] and paw.tempo.beats_to_seconds(span["end"]) + math.max(0, span.tail or 0)
  return from, to or math.huge
end

--- The phrases of part `part` that the engine failed and that `span` hears,
--- and whether the engine failed every phrase of the part. Forgets the kept
--- failures of the phrases that are not in error any more.
local function failed_in(part, layout, span)
  local from, to = seconds_of(span)
  local heard, count, kept = {}, 0, {}
  local words = phrase_failures[part] or {}
  local phrases = layout and layout.phrases or {}
  for _, p in ipairs(phrases) do
    if p.state == proto.state.error then
      count = count + 1
      kept[p.start] = words[p.start]
      if p.start < to and p.stop > from then heard[#heard + 1] = p end
    end
  end
  phrase_failures[part] = next(kept) and kept or nil
  table.sort(heard, function(a, b) return a.start < b.start end)
  return heard, count > 0 and count == #phrases
end

--- The notes of part `part` that the phonemizer refused and that `span`
--- hears, in the order of the song: the second where each starts, and its
--- bar, its lyric and the reason as words.
local function refused_in(part, span)
  local from, to = seconds_of(span)
  local key, out = tostring(part), {}
  for _, vpart in ipairs(sent and sent.vparts or {}) do
    local got = vpart.part == key and not vpart.muted and not resent[vpart.clip] and M.phonemes[vpart.clip]
    for _, n in ipairs(got and next(got.refused or {}) and vpart.notes or {}) do
      local reason = got.refused[n.id]
      local start, stop = note_seconds(vpart, n)
      if reason and start < to and stop > from then
        local note = (api.clip_notes(vpart.clip) or {})[n.id]
        local lyric = note and note.lyric ~= nil and note.lyric ~= "" and note.lyric or "a"
        local bar = bar_text((vpart.pos + n.pos) / TICKS)
        out[#out + 1] =
          { at = start, words = string.format("bar %s, `%s`: the phonemizer refuses it (%s)", bar, lyric, reason) }
      end
    end
  end
  table.sort(out, function(a, b) return a.at < b.at end)
  return out
end

--- Why a render cannot sing the notes `refused` (`refused_in`).
local function why_refused(refused)
  local which = #refused == 1 and "1 note cannot be sung, " or (#refused .. " notes cannot be sung, the first at ")
  return which .. refused[1].words
end

--- Why a render cannot sing part `part`, of whose phrases it hears the
--- `heard` that failed: the first failure that the engine told, with its
--- bar, its lyric and its alias.
local function why_failed(part, heard)
  local which = #heard == 1 and "1 phrase cannot be sung" or (#heard .. " phrases cannot be sung")
  for _, p in ipairs(heard) do
    local words = (phrase_failures[part] or {})[p.start]
    if words then return which .. ", the first at " .. words end
  end
  return which
end

--- What a render still waits for, as a provider of `paw.render.provide`
--- gives it: each vocal part that is not sung at final quality, with the
--- count of its phrases that are not ready. Each part fails when the
--- engine is not there or failed, and when the engine failed a phrase or
--- the phonemizer refused a note of it that the render hears: once the
--- other phrases are sung, or at once when all failed. It does not wait: it lets the engine answer, and asks again.
function M.pending(span)
  local parts = parts_to_sing(span)
  if #parts == 0 then return {} end
  if dirty or not sent then M.sync() end
  engine.pump()
  local out = {}
  for _, part in ipairs(parts) do
    local name = api.part_get(part).name
    local layout = M.layouts[tostring(part)]
    local heard, all_failed = failed_in(part, layout, span)
    if engine.state == "missing" or engine.state == "failed" then
      out[#out + 1] =
        { part = part, what = name, state = "failed", why = engine.reason or ("the engine is " .. engine.state) }
    elseif #heard > 0 and (all_failed or M.rendered(part)) then
      out[#out + 1] = { part = part, what = name, state = "failed", why = why_failed(part, heard) }
    elseif M.rendered(part) then
      local refused = refused_in(part, span)
      if #refused > 0 then
        out[#out + 1] = { part = part, what = name, state = "failed", why = why_refused(refused) }
      end
    else
      local have = M.received[tostring(part)] or {}
      local left = 0
      for _, p in ipairs(layout and layout.phrases or {}) do
        if p.state ~= proto.state.error and (p.state ~= proto.state.final or not have[p.hash]) then left = left + 1 end
      end
      local what = left > 0 and string.format("%s: %d %s", name, left, left == 1 and "phrase" or "phrases") or name
      out[#out + 1] = { part = part, what = what, state = "working" }
    end
  end
  return out
end

--- Start what a render needs, as a provider of `paw.render.provide`: send
--- the parts to the engine, and ask it to sing again each part whose final
--- phrases have no audio, as `gR` does.
function M.ensure(span)
  local parts = parts_to_sing(span)
  if #parts == 0 then return end
  M.sync()
  if engine.state ~= "ready" then return end
  for _, part in ipairs(parts) do
    local key = tostring(part)
    if engine_has(1) then
      M.want_audio(key)
    else
      local layout = M.layouts[key]
      local have = M.received[key] or {}
      for _, p in ipairs(layout and layout.phrases or {}) do
        if p.state == proto.state.final and not have[p.hash] then
          engine.send(proto.encode.invalidate(key, ""))
          break
        end
      end
    end
  end
end

--- Why a phrase that the engine sang is silent. The engine fails a phrase
--- that comes as silence and asks for sound.
M.SILENT = "silent by the `dyn` curve or the volume of the notes"

--- The render state of a vocal part: "off", "missing", "starting",
--- "rendering", "ready", or "failed" when a phrase or a note of it cannot
--- be sung; a count of phrases by state, with those that the user made
--- silent as `silent` and not as `final`; and what the user must know
--- about that state, or nil.
function M.status(part_id)
  if M.frozen(part_id) then return "frozen", {} end
  if engine.state ~= "ready" then return engine.state, {} end
  local key = tostring(part_id)
  local counts, have = {}, M.received[key] or {}
  local layout = M.layouts[key]
  for _, p in ipairs(layout and layout.phrases or {}) do
    local silent = p.state == proto.state.final and have[p.hash] and have[p.hash].silent
    local name = silent and "silent" or proto.state_name[p.state] or "?"
    counts[name] = (counts[name] or 0) + 1
  end
  if not M.rendered(part_id) then return "rendering", counts end
  local refused = refused_in(part_id)
  if #refused > 0 then return "failed", counts, why_refused(refused) end
  if counts.error then return "failed", counts, why_failed(part_id, (failed_in(part_id, layout))) end
  if counts.silent then return "ready", counts, M.SILENT end
  return "ready", counts
end

--- Sing the part `part_id` again from the start, with no audio of before.
function M.sing_again(part_id) return engine.send(proto.encode.invalidate(tostring(part_id), "")) end

return M
