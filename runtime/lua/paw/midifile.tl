-- `paw.midifile`: Standard MIDI Files, read and written.
--
--   :open song.mid                 -- a new project from it (asks nothing: see below)
--   :import song.mid               -- into this one: new parts below the cursor's, at the cursor
--   :import song.mid tempo=yes     -- and its tempo map from the cursor on
--   :export song.mid               -- the project; `:export clip riff.mid` the clip at the cursor (paw/export.tl)
--
--   local file = paw.midifile.read("song.mid")    -- what is in it, in ticks
--   paw.midifile.open("song.mid")   paw.midifile.import("song.mid", { start = 16, tempo = true })
--   paw.midifile.export("out.mid", { clips = { clip.id } })
--   paw.midifile.parse(bytes)   paw.midifile.encode(file)   -- bytes and back
--
-- A file opens as a project of its own: one part for each of the file's
-- tracks that has notes (a format 0 file, whose one track holds every
-- channel, is split by channel), one clip on each, spanning its bars, with
-- the controller moves, pitch bend, pressure and program changes as the
-- clip's controls; the tempo map, time signatures, key signatures (key
-- changes) and marks are the project's, each lyric goes on the note at
-- its tick, or on the next note (`note.lyric`; the opening message names
-- each lyric moved or dropped), a
-- note's MIDI 2.0 attribute (an articulation) comes back from the
-- sequencer-specific event this program writes it as (below), and a
-- part that plays on channel 10 alone gets the built-in drum kit. The
-- project has no file: saving it asks for a name and never writes over the
-- .mid. What could not be kept (sysex and the like) is
-- counted in `skipped` and said when the file is opened.
--
-- The reader and the writer (`parse`, `encode`) need nothing of the
-- program, so extensions read MIDI files with them too (extensions/interop).
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local type types = require("paw.types")
local type objects = require("paw.objects")
local type formats = require("paw.formats")
local type Attr = types.NoteAttr
local api = require("paw.api")
local kernel = require("paw.events.kernel")
local util = require("paw.util")
local note_lists = require("paw.notes")

local record M
  -- The shape of a file, in ticks, as `parse` gives it and `encode` takes it.

  --- A note: where it starts and how long it is in ticks, its key, its
  --- velocity (as in the file: 1 to 127), its channel (from 0), the lyric
  --- it starts and its MIDI 2.0 attribute.
  record Note
    tick: number
    length: number
    pitch: integer
    velocity: number
    channel: integer
    lyric: string
    attr: Attr
  end

  --- A control: a controller move (`cc`, with `number`), a pitch bend (0
  --- to 16383, 8192 in the middle), a pressure (with `key` for one
  --- note's) or a program change (with `program`).
  record Control
    tick: number
    type: types.ControlType
    value: number
    channel: integer
    number: integer
    key: integer
    program: integer
  end

  --- Text at a tick: a lyric or a marker.
  record Text
    tick: number
    text: string
    cue: boolean
  end

  --- Something at a tick.
  interface Ticked
    tick: number
  end

  --- A tempo from a tick on.
  record Tempo is Ticked
    tick: number
    bpm: number
  end

  --- A time signature from a tick on.
  record Signature is Ticked
    tick: number
    num: integer
    den: integer
  end

  --- A key signature from a tick on: the sharps (above 0) or flats
  --- (below 0) of the key, and whether it is minor.
  record KeySignature is Ticked
    tick: number
    sharps: integer
    minor: boolean
  end

  --- A track of a file.
  record Track
    name: string
    instrument: string
    length: integer
    notes: {Note}
    controls: {Control}
    lyrics: {Text}
  end

  --- A Standard MIDI File: its format (0, 1 or 2), the ticks of a beat,
  --- its length in ticks, whether it is timed in frames of SMPTE time
  --- code, its tracks, its tempo map and markers, and what was left out
  --- of it, counted by what it is.
  record File
    format: integer
    ppq: number
    length: integer
    smpte: boolean
    tracks: {Track}
    tempos: {Tempo}
    signatures: {Signature}
    keys: {KeySignature}
    markers: {Text}
    skipped: {string: integer}
  end

  --- The data for one part of the project: its name, its channel, whether
  --- it is a drum kit's (channel 10 alone), and its notes and controls.
  record Part
    name: string
    channel: integer
    drums: boolean
    notes: {Note}
    controls: {Control}
  end

  -- A clip is in beats, as the project keeps it (types.Note, types.Control,
  -- types.ClipOptions).

  --- What a note of a clip keeps for this module in its `meta`: its
  --- channel (from 1; nil for channel 1) and its lyric.
  record NoteMeta
    channel: integer
  end

  --- The clip file open alone: its path and its clip, and `opening` while
  --- its project loads.
  record Document
    path: string
    clip: integer
    opening: boolean
  end

  --- What the last export could not keep: the counts of note times and
  --- values rounded, moves and keys left out, and each loss of the file
  --- (`losses`, the counts among them).
  record Lost
    times: integer
    values: integer
    dropped: integer
    keys: integer
    losses: {formats.Loss}
  end

  --- What `import` takes: where (`start`, in beats; the cursor by
  --- default), the part (an object or an id) for one clip of it all, and
  --- whether to bring the tempo map in.
  record ImportOptions
    start: number
    part: objects.Part | integer
    tempo: boolean
  end

  --- What `export` writes: the parts (objects or ids), or the clips
  --- (ids), and the notes and moves that start from beat `from` up to
  --- beat `to` of the song (all of them when not given). Each clip gives
  --- what it plays, through its modifier stacks; with `source`, its notes
  --- as they are kept.
  record ExportOptions
    parts: {objects.Part | integer}
    clips: {integer}
    from: number
    to: number
    source: boolean
  end

  --- What `open` gives: the parts made, the notes, and what was left out.
  record Opened
    parts: {objects.Part}
    notes: integer
    skipped: string
  end

  --- What `import` gives: the parts and clips made, the notes, and what
  --- was left out.
  record Imported
    parts: {objects.Part}
    clips: {objects.Clip}
    notes: integer
    skipped: string
  end

  extensions: {string}
  document: Document
  last_export: Lost
end

local type Note = M.Note
local type Control = M.Control
local type Track = M.Track
local type File = M.File
local type Part = M.Part

local record Device
  kind: string
  name: string
end
local type TempoPoint = types.TempoPoint
local type SignaturePoint = types.SigPoint
M.extensions = {"mid", "midi", "smf", "kar"}

--- True if a path names a MIDI 2.0 clip file (`.midi2`), from its ending.
function M.is_clip_file(path: string): boolean
  return (tostring(path):match("%.([^./]+)$") or ""):lower() == "midi2"
end

-- The clip file open alone, if one is: `{ path, clip }` (see `open_clip`).
M.document = nil

--- Open a MIDI 2.0 clip file alone, as a new project with no file: one
--- part that plays it on the default instrument, the clip, and the piano
--- roll on it. `:w` writes the clip back to its file. Returns the clip.
function M.open_clip(path: string): objects.Clip, types.Midi2Clip
  local read = api.midi2_read(path)
  local name: string = (path:match("([^/]+)$") or path):gsub("%.[^.]+$", "")
  api.project_new()
  api.project_set({name = name})
  local part = paw.add_part({name = name})
  part:add_device("synth")
  local clip = part:add_clip(
    {
      name = name,
      start = 0,
      length = read.length > 0 and read.length or nil,
      notes = read.notes as {objects.NoteInput},
      controls = read.controls,
    }
  )
  api.undo_reset()
  M.document = {path = path, clip = clip.id as integer}
  paw.cursor.set_part(part)
  paw.cursor.beat = 0
  -- `project_new` above says `project.loaded` later: this clip stays open.
  M.document.opening = true
  pcall(paw.editor.open, clip)
  return clip, read
end

--- Write the clip open alone back to its file. Returns its path.
function M.write_clip(): string
  local doc = M.document
  local clip = api.clip_get(doc.clip)
  api.midi2_write(
    doc.path, {notes = api.clip_notes(doc.clip), controls = api.clip_controls(doc.clip), length = clip.length}
  )
  api.project_mark_saved()
  return doc.path
end

paw.on(
  kernel.project_loaded,
  function()
    if M.document and M.document.opening then
      M.document.opening = nil
    else
      M.document = nil
    end
  end
)

--- Bring a MIDI 2.0 clip file in as a clip that refers to it, on a part at
--- a beat. The first edit makes it the project's own. Returns the clip.
function M.import_clip(path: string, part: objects.Part, start: number): objects.Clip
  return part:add_clip({file = path, start = start})
end

--- True if a path names a MIDI file, from its file ending.
function M.is_midi_file(path: string): boolean
  local ext = (tostring(path):match("%.([^./]+)$") or ""):lower()
  for _, known in ipairs(M.extensions) do
    if ext == known then
      return true
    end
  end
  return false
end

-- Reading ----------------------------------------------------------------------

local function be(data: string, pos: integer, n: integer): integer
  local v = 0
  for i = 0, n - 1 do
    v = v * 256 + (data:byte(pos + i) or 0)
  end
  return v
end

--- A variable-length number at `p`, and where what follows starts; nil
--- when it runs past `stop`.
local function vlq(data: string, p: integer, stop: integer): integer, integer
  local v = 0
  for _ = 1, 4 do
    if p >= stop then
      return nil
    end
    local b = data:byte(p)
    p = p + 1
    v = v * 128 + b % 128
    if b < 128 then
      return v, p
    end
  end
  return nil
end

--- Text as UTF-8: files say nothing of their encoding, and most that are
--- not UTF-8 are Latin-1.
local function utf8_text(s: string): string
  local i, n = 1, #s
  while i <= n do
    local c = s:byte(i)
    local extra: integer = c < 0x80 and 0
      or (c >= 0xC2 and c < 0xE0) and 1
      or (c >= 0xE0 and c < 0xF0) and 2
      or (c >= 0xF0 and c < 0xF5) and 3
      or nil
    if not extra then
      break
    end
    for k = 1, extra do
      local d = s:byte(i + k)
      if not d or d < 0x80 or d >= 0xC0 then
        extra = nil
        break
      end
    end
    if not extra then
      break
    end
    i = i + 1 + extra
  end
  if i > n then
    return (s:gsub("%z", ""))
  end
  return (
    s:gsub("%z", ""):gsub(
      "[\128-\255]",
      function(ch: string): string local b = ch:byte(); return string.char(0xC0 + math.floor(b / 64), 0x80 + b % 64) end
    )
  )
end

--- Pair note-ons with note-offs, first on with first off on each key and
--- channel, so a note struck again before it was let go ends where the file
--- ends it. A note with no length gets a sixty-fourth of a beat; one never
--- let go is held to `end_tick`. Returns the notes in start order.
local record Event
  tick: integer
  on: boolean
  channel: integer
  pitch: integer
  velocity: integer
  attr: Attr
end

local function pair(events: {Event}, end_tick: integer, ppq: number, count: function(string)): {Note}
  local held: {integer: {Note}} = {}
  local notes: {Note} = {}
  for _, e in ipairs(events) do
    local key = e.channel * 128 + e.pitch
    if e.on then
      local list = held[key] or {}
      held[key] = list
      local note: Note = {tick = e.tick, pitch = e.pitch, velocity = e.velocity, channel = e.channel, attr = e.attr}
      list[#list + 1] = note
      notes[#notes + 1] = note
    else
      local list = held[key]
      local note = list and table.remove(list, 1)
      if note then
        note.length = e.tick - note.tick
      end
    end
  end
  for _, note in ipairs(notes) do
    if not note.length then
      note.length = math.max(0, end_tick - note.tick)
      count("notes without an end (held to the end)")
    end
    if note.length <= 0 then
      note.length = math.max(1, ppq / 16)
    end
  end
  table.sort(
    notes,
    function(a: Note, b: Note): boolean
      if a.tick ~= b.tick then
        return a.tick < b.tick
      end
      return a.pitch < b.pitch
    end
  )
  return notes
end

--- Put each lyric on the note at its tick: the first there that has none
--- yet and is not a drum's (channel 10), or else the next such note. The
--- report names each lyric that went on a later note, and each that found
--- no note.
local function attach_lyrics(track: Track, ppq: number, count: function(string))
  local i = 1
  for _, lyric in ipairs(track.lyrics) do
    local text = lyric.text:gsub("^%s+", ""):gsub("%s+$", "")
    while track.notes[i] and track.notes[i].tick < lyric.tick do
      i = i + 1
    end
    local k = i
    while text ~= "" and track.notes[k] and (track.notes[k].lyric or track.notes[k].channel == 9) do
      k = k + 1
    end
    local note = text ~= "" and track.notes[k]
    local beat = string.format("%g", lyric.tick / ppq + 1)
    if note then
      note.lyric = text
      if note.tick ~= lyric.tick then
        count(
          string.format("lyric \"%s\" of beat %s moved to the next note, at beat %g", text, beat, note.tick / ppq + 1)
        )
      end
    elseif text ~= "" then
      count(string.format("lyric \"%s\" of beat %s dropped: no note at or after it", text, beat))
    end
  end
end

-- A note's attribute has no place in a MIDI 1.0 file. It is kept in a
-- sequencer-specific event (FF 7F) just before the note-on, at its tick:
-- the id for private use (7D), "pawa", then the type and the two bytes of
-- data. Other programs pass over it.
local ATTR_MARK = "\125pawa"

local function attr_meta(attr: Attr): string
  return ATTR_MARK .. string.char(attr.type % 256, math.floor((attr.data or 0) / 256) % 256, (attr.data or 0) % 256)
end

local function meta_attr(body: string): Attr
  if #body ~= #ATTR_MARK + 3 or body:sub(1, #ATTR_MARK) ~= ATTR_MARK then
    return nil
  end
  local kind, hi, lo = body:byte(#ATTR_MARK + 1, #ATTR_MARK + 3)
  return kind > 0 and {type = kind, data = hi * 256 + lo} or nil
end

local META_SKIPPED: {integer: string} = {
  [0x01] = "text events",
  [0x02] = "copyright notices",
  [0x08] = "program names",
  [0x09] = "device names",
  [0x20] = "channel prefixes",
  [0x21] = "port numbers",
  [0x54] = "SMPTE offsets",
  [0x7F] = "sequencer-specific events",
}

--- The events of one `MTrk` chunk, from `p` up to `stop`, with ticks
--- counted from `offset`.
local function parse_track(
  data: string, p: integer, stop: integer, offset: integer, file: File, count: function(string)
): Track
  local track: Track = {notes = {}, controls = {}, lyrics = {}}
  local tick = offset
  local running: integer
  local events: {Event} = {}
  -- An attribute read, for the next note to start at its tick.
  local record Mark
    tick: integer
    value: Attr
  end
  local attr: Mark
  while p < stop do
    local delta: integer
    delta, p = vlq(data, p, stop)
    if not delta then
      count("a track cut short")
      break
    end
    tick = tick + delta
    local status = p < stop and data:byte(p) or nil
    if not status then
      count("a track cut short")
      break
    end
    if status >= 0x80 then
      p = p + 1
    else
      status = running
    end
    if not status then
      count("a track cut short")
      break
    end
    if status == 0xFF then
      local kind = data:byte(p) or 0
      local len: integer
      len, p = vlq(data, p + 1, stop)
      if not len then
        count("a track cut short")
        break
      end
      local body = data:sub(p, math.min(p + len, stop) - 1)
      p = p + len
      if kind == 0x2F then
        break
      elseif kind == 0x51 and len == 3 then
        if file.smpte then
          count("tempo changes (the file is timed in frames)")
        else
          file.tempos[#file.tempos + 1] = {tick = tick, bpm = 60000000 / math.max(1, be(body, 1, 3))}
        end
      elseif kind == 0x58 and len >= 2 then
        file.signatures[#file.signatures + 1] = {
          tick = tick, num = math.max(1, body:byte(1)), den = math.floor(2 ^ math.min(6, body:byte(2)))
        }
      elseif kind == 0x59 and len >= 2 then
        local sharps = body:byte(1)
        file.keys[#file.keys + 1] = {
          tick = tick, sharps = sharps > 127 and sharps - 256 or sharps, minor = body:byte(2) == 1
        }
      elseif kind == 0x03 then
        track.name = track.name or utf8_text(body)
      elseif kind == 0x04 then
        track.instrument = track.instrument or utf8_text(body)
      elseif kind == 0x05 then
        track.lyrics[#track.lyrics + 1] = {tick = tick, text = utf8_text(body)}
      elseif kind == 0x06 or kind == 0x07 then
        file.markers[#file.markers + 1] = {tick = tick, text = utf8_text(body), cue = kind == 0x07 or nil}
      elseif kind == 0x7F and meta_attr(body) then
        attr = {tick = tick, value = meta_attr(body)}
      else
        count(META_SKIPPED[kind] or "other meta events")
      end
    elseif status == 0xF0 or status == 0xF7 then
      local len: integer
      len, p = vlq(data, p, stop)
      if not len then
        count("a track cut short")
        break
      end
      p = p + len
      count("sysex")
    elseif status > 0xF0 then
      -- System messages have no place in a file; nothing after one can be trusted.
      count("a track cut short")
      break
    else
      running = status
      local kind, channel = math.floor(status / 16), status % 16
      local two = kind ~= 12 and kind ~= 13
      local d1, d2 = data:byte(p) or 0, two and data:byte(p + 1) or 0
      p = p + (two and 2 or 1)
      if p > stop then
        count("a track cut short")
        break
      end
      d1, d2 = d1 % 128, d2 % 128
      if kind == 9 and d2 > 0 then
        events[#events + 1] = {
          tick = tick,
          on = true,
          channel = channel,
          pitch = d1,
          velocity = d2,
          attr = attr and attr.tick == tick and attr.value or nil,
        }
        attr = nil
      elseif kind == 8 or kind == 9 then
        events[#events + 1] = {tick = tick, channel = channel, pitch = d1}
      elseif kind == 11 then
        track.controls[#track.controls + 1] = {tick = tick, type = "cc", number = d1, value = d2, channel = channel}
      elseif kind == 14 then
        track.controls[#track.controls + 1] = {tick = tick, type = "bend", value = d1 + d2 * 128, channel = channel}
      elseif kind == 13 then
        track.controls[#track.controls + 1] = {tick = tick, type = "pressure", value = d1, channel = channel}
      elseif kind == 10 then
        track.controls[#track.controls + 1] = {tick = tick, type = "pressure", key = d1, value = d2, channel = channel}
      elseif kind == 12 then
        track.controls[#track.controls + 1] = {tick = tick, type = "program", program = d1, channel = channel}
      end
    end
  end
  track.length = tick
  track.notes = pair(events, tick, file.ppq, count)
  attach_lyrics(track, file.ppq, count)
  track.lyrics = nil
  return track
end

--- Sort by tick, keeping the last of several at one tick.
local function settle<T is M.Ticked>(list: {T}): {T}
  local order: {T: integer} = {}
  for i, item in ipairs(list) do
    order[item] = i
  end
  table.sort(
    list,
    function(a: T, b: T): boolean
      if a.tick ~= b.tick then
        return a.tick < b.tick
      end
      return order[a] < order[b]
    end
  )
  local out: {T} = {}
  for _, item in ipairs(list) do
    if out[#out] and out[#out].tick == item.tick then
      out[#out] = item
    else
      out[#out + 1] = item
    end
  end
  return out
end

--- Read the bytes of a Standard MIDI File. Returns, in ticks (`ppq` for
--- each beat) from the start:
---
---   { format, ppq, length,
---     tracks = { { name, instrument, length,
---                  notes = { { tick, length, pitch, velocity, channel, lyric, attr } },
---                  controls = { { tick, type, value, channel, number, key, program } } } },
---     tempos = { { tick, bpm } }, signatures = { { tick, num, den } },
---     markers = { { tick, text, cue } }, skipped = { [what] = count } }
---
--- Channels count from 0. The `type` of a control is "cc" (with `number`),
--- "bend", "pressure" or "program" (with `program`). A bend goes from 0 to
--- 16383, with 8192 in the middle. A pressure has `key` for the pressure of
--- one note.
---
--- Values are as in the file. paw reads format 2 files (independent
--- patterns) as one track after the other. paw reads a file timed in frames
--- of SMPTE time code at 120 beats a minute, because its seconds are then
--- correct. Returns nil and a reason when it is not a MIDI file.
function M.parse(data: string): File, string
  -- A RIFF MIDI file (.rmi) holds a plain one.
  if data:sub(1, 4) == "RIFF" and data:sub(9, 12) == "RMID" then
    local at = data:find("MThd", 13, true)
    if at then
      data = data:sub(at)
    end
  end
  if #data < 14 or data:sub(1, 4) ~= "MThd" then
    return nil, "not a MIDI file"
  end
  local header = be(data, 5, 4)
  local format, ntracks, division = be(data, 9, 2), be(data, 11, 2), be(data, 13, 2)
  if format > 2 then
    return nil, "not a MIDI file of a format known (it says " .. format .. ")"
  end
  local file: File = {
    format = format, tracks = {}, tempos = {}, signatures = {}, keys = {}, markers = {}, skipped = {}, length = 0
  }
  local function count(what: string)
    file.skipped[what] = (file.skipped[what] or 0) + 1
  end
  if division >= 32768 then
    local fps: number = 256 - math.floor(division / 256)
    if fps == 29 then
      fps = 29.97
    end
    file.smpte, file.ppq = true, fps * (division % 256) / 2
  else
    file.ppq = division
  end
  if file.ppq <= 0 then
    return nil, "the file says a beat has no ticks"
  end
  local pos, offset = 9 + header, 0
  while pos + 8 <= #data + 1 do
    local id, size = data:sub(pos, pos + 3), be(data, pos + 4, 4)
    local stop = math.min(pos + 8 + size, #data + 1)
    if id == "MTrk" then
      local track = parse_track(data, pos + 8, stop, offset, file, count)
      file.tracks[#file.tracks + 1] = track
      file.length = math.max(file.length, track.length)
      if format == 2 then
        offset = track.length
      end
    end
    pos = pos + 8 + size
  end
  if #file.tracks == 0 and ntracks > 0 then
    return nil, "the MIDI file has no tracks in it"
  end
  if #file.tracks < ntracks then
    count("tracks missing from the end of the file")
  end
  if file.smpte then
    file.tempos = {{tick = 0, bpm = 120}}
  end
  file.tempos, file.signatures = settle(file.tempos), settle(file.signatures)
  file.keys = settle(file.keys)
  table.sort(file.markers, function(a: M.Text, b: M.Text): boolean return a.tick < b.tick end)
  return file
end

--- Read a MIDI file from disk: as `parse`, or nil and a reason.
function M.read(path: string): File, string
  local f, err = io.open(path, "rb")
  if not f then
    return nil, (tostring(err):gsub("^[^:]*: ", ""))
  end
  local data = f:read("*a")
  f:close()
  return M.parse(data)
end

-- Writing ----------------------------------------------------------------------

local function write_vlq(x: number): string
  local n = math.max(0, math.floor(x + 0.5))
  local bytes = {string.char(n % 128)}
  n = math.floor(n / 128)
  while n > 0 do
    table.insert(bytes, 1, string.char(128 + n % 128))
    n = math.floor(n / 128)
  end
  return table.concat(bytes)
end

local function u32(n: integer): string
  return string.char(math.floor(n / 16777216) % 256, math.floor(n / 65536) % 256, math.floor(n / 256) % 256, n % 256)
end

local function clamp7(v: number): integer
  return math.max(0, math.min(127, math.floor(v + 0.5)))
end

local function meta(kind: integer, body: string): string
  return "\255" .. string.char(kind) .. write_vlq(#body) .. body
end

--- One track's chunk. At a tick: tempo and other meta events first, then
--- notes let go, then controls, then lyrics and the notes they start.
local record Out
  tick: integer
  rank: integer
  bytes: string
  status: integer
  order: integer
end

local function encode_track(track: Track, conductor: File): string
  local events: {Out} = {}
  local function add(tick: number, rank: integer, bytes: string, status?: integer)
    events[#events + 1] = {tick = math.floor(tick + 0.5), rank = rank, bytes = bytes, status = status, order = #events}
  end
  if track.name and track.name ~= "" then
    add(0, 0, meta(0x03, track.name))
  end
  if conductor then
    for _, t in ipairs(conductor.tempos or {}) do
      local us = math.floor(60000000 / t.bpm + 0.5)
      add(t.tick, 0, meta(0x51, string.char(math.floor(us / 65536) % 256, math.floor(us / 256) % 256, us % 256)))
    end
    for _, s in ipairs(conductor.signatures or {}) do
      local power = math.floor(math.log(s.den) / math.log(2) + 0.5)
      add(s.tick, 0, meta(0x58, string.char(s.num, power, 24, 8)))
    end
    for _, k in ipairs(conductor.keys or {}) do
      add(k.tick, 0, meta(0x59, string.char(k.sharps % 256, k.minor and 1 or 0)))
    end
    for _, m in ipairs(conductor.markers or {}) do
      add(m.tick, 0, meta(m.cue and 0x07 or 0x06, m.text))
    end
  end
  for _, n in ipairs(track.notes or {}) do
    local ch = n.channel or 0
    add(n.tick + n.length, 1, string.char(n.pitch, 0), 0x80 + ch)
    if n.lyric then
      add(n.tick, 3, meta(0x05, n.lyric))
    end
    if n.attr and (n.attr.type or 0) > 0 then
      add(n.tick, 3, meta(0x7F, attr_meta(n.attr)))
    end
    add(n.tick, 3, string.char(n.pitch, clamp7(n.velocity)), 0x90 + ch)
  end
  for _, c in ipairs(track.controls or {}) do
    local ch = c.channel or 0
    if c.type == "cc" then
      add(c.tick, 2, string.char(c.number, clamp7(c.value)), 0xB0 + ch)
    elseif c.type == "bend" then
      local v: integer = math.max(0, math.min(16383, math.floor(c.value + 0.5)))
      add(c.tick, 2, string.char(v % 128, math.floor(v / 128)), 0xE0 + ch)
    elseif c.type == "pressure" and c.key then
      add(c.tick, 2, string.char(c.key, clamp7(c.value)), 0xA0 + ch)
    elseif c.type == "pressure" then
      add(c.tick, 2, string.char(clamp7(c.value)), 0xD0 + ch)
    elseif c.type == "program" then
      add(c.tick, 2, string.char(c.program), 0xC0 + ch)
    end
  end
  table.sort(
    events,
    function(a: Out, b: Out): boolean
      if a.tick ~= b.tick then
        return a.tick < b.tick
      end
      if a.rank ~= b.rank then
        return a.rank < b.rank
      end
      return a.order < b.order
    end
  )
  local body: {string} = {}
  local tick = 0
  local running: integer
  for _, e in ipairs(events) do
    local status = ""
    -- Running status: a channel message like the one before leaves out its status byte.
    if e.status and e.status ~= running then
      status = string.char(e.status)
    end
    running = e.status
    body[#body + 1] = write_vlq(e.tick - tick) .. status .. e.bytes
    tick = e.tick
  end
  body[#body + 1] = "\0\255\47\0"
  local chunk = table.concat(body)
  return "MTrk" .. u32(#chunk) .. chunk
end

--- The bytes of a Standard MIDI File from the shape that `parse` returns
--- (`format` 0 or 1, `ppq`, `tracks`, and `tempos`, `signatures`, `keys`
--- and `markers`, which go in the first track). Ticks can be fractions. paw
--- rounds them.
function M.encode(file: File): string
  local tracks: {Track} = file.tracks or {}
  if #tracks == 0 then
    tracks = {{}}
  end
  local format = file.format or (#tracks > 1 and 1 or 0)
  if format == 0 and #tracks > 1 then
    error("a format 0 file has one track", 2)
  end
  local ppq = math.floor((file.ppq or 960) + 0.5)
  local out = {
    "MThd", u32(6), string.char(0, format, math.floor(#tracks / 256), #tracks % 256, math.floor(ppq / 256), ppq % 256)
  }
  for i, track in ipairs(tracks) do
    out[#out + 1] = encode_track(track, i == 1 and file or nil)
  end
  return table.concat(out)
end

-- From a file to tracks and clips -----------------------------------------------

--- The data for one part: { name, channel, drums, notes, controls }, in
--- ticks. paw splits the one track of a format 0 file by channel. Each
--- other track with notes is one part. With `merge`, all is one part.
function M.parts(file: File, merge?: boolean): {Part}
  local parts: {Part} = {}
  local function part(name: string, notes: {Note}, controls: {Control})
    local channels: {integer: integer} = {}
    for _, n in ipairs(notes) do
      channels[n.channel] = (channels[n.channel] or 0) + 1
    end
    local main, most, only = 0, -1, true
    for ch, n in pairs(channels) do
      if n > most or (n == most and ch < main) then
        main, most = ch, n
      end
    end
    for ch in pairs(channels) do
      if ch ~= main then
        only = false
      end
    end
    parts[#parts + 1] = {
      name = (name and name ~= "") and name or ("Channel " .. (main + 1)),
      channel = main,
      drums = only and main == 9,
      notes = notes,
      controls = controls,
    }
  end
  if merge then
    local notes: {Note} = {}
    local controls: {Control} = {}
    local name: string
    for _, track in ipairs(file.tracks) do
      for _, n in ipairs(track.notes) do
        notes[#notes + 1] = n
      end
      for _, c in ipairs(track.controls) do
        controls[#controls + 1] = c
      end
      if #track.notes > 0 then
        name = name or track.name
      end
    end
    table.sort(
      notes,
      function(a: Note, b: Note): boolean
        if a.tick ~= b.tick then
          return a.tick < b.tick
        end
        return a.pitch < b.pitch
      end
    )
    table.sort(controls, function(a: Control, b: Control): boolean return a.tick < b.tick end)
    if #notes > 0 or #controls > 0 then
      part(name, notes, controls)
    end
    return parts
  end
  for _, track in ipairs(file.tracks) do
    if file.format == 0 then
      local record Channel
        notes: {Note}
        controls: {Control}
      end
      local by: {integer: Channel} = {}
      local order: {integer} = {}
      for _, n in ipairs(track.notes) do
        if not by[n.channel] then
          by[n.channel] = {notes = {}, controls = {}}
          order[#order + 1] = n.channel
        end
        table.insert(by[n.channel].notes, n)
      end
      table.sort(order)
      for _, c in ipairs(track.controls) do
        if by[c.channel] then
          table.insert(by[c.channel].controls, c)
        else
          file.skipped["controls on channels with no notes"] = (
            file.skipped["controls on channels with no notes"] or 0
          ) + 1
        end
      end
      for _, ch in ipairs(order) do
        part(#order == 1 and track.name or nil, by[ch].notes, by[ch].controls)
      end
    elseif #track.notes > 0 then
      part(track.name, track.notes, track.controls)
    elseif #track.controls > 0 then
      file.skipped["controls on tracks with no notes"] = (
        file.skipped["controls on tracks with no notes"] or 0
      ) + #track.controls
    end
  end
  return parts
end

--- The bar a beat of the file is in, by the file's own time signatures:
--- its start and end in beats.
local record Segment
  beat: number
  len: number
end

local function bar_of(file: File, beat: number): number, number
  local segs: {Segment} = {}
  for _, s in ipairs(file.signatures) do
    segs[#segs + 1] = {beat = s.tick / file.ppq, len = s.num * 4 / s.den}
  end
  if not segs[1] or segs[1].beat > 0 then
    table.insert(segs, 1, {beat = 0, len = 4})
  end
  local i = 1
  while segs[i + 1] and segs[i + 1].beat <= beat + 1e-9 do
    i = i + 1
  end
  local seg = segs[i]
  local start = seg.beat + math.floor((beat - seg.beat) / seg.len + 1e-9) * seg.len
  local stop = start + seg.len
  if segs[i + 1] and segs[i + 1].beat < stop then
    stop = segs[i + 1].beat
  end
  return start, stop
end

--- A clip (as `part:add_clip` takes it) from a part, its file beats moved
--- by `at`: whole bars of the file from the first event to the last.
local function clip_of(file: File, part: Part, at: number): objects.ClipInput
  local ppq = file.ppq
  local first, last: number, number = math.huge, 0
  for _, n in ipairs(part.notes) do
    first, last = math.min(first, n.tick), math.max(last, n.tick + n.length)
  end
  for _, c in ipairs(part.controls) do
    first, last = math.min(first, c.tick), math.max(last, c.tick)
  end
  local from = bar_of(file, first / ppq)
  local _, to = bar_of(file, math.max(first / ppq, last / ppq - 1e-6))
  local notes: {types.Note} = {}
  local controls: {types.Control} = {}
  for i, n in ipairs(part.notes) do
    local note_meta: types.Meta
    if n.channel ~= 0 then
      note_meta = {channel = n.channel + 1}
    end
    notes[i] = {
      start = n.tick / ppq - from,
      length = n.length / ppq,
      pitch = n.pitch,
      velocity = math.max(1, math.min(127, math.floor(n.velocity))),
      meta = note_meta,
      lyric = n.lyric,
      attr = n.attr,
    }
  end
  for i, c in ipairs(part.controls) do
    local control: types.Control = {start = c.tick / ppq - from, type = c.type}
    if c.type == "cc" then
      control.number, control.value = c.number, c.value / 127
    elseif c.type == "bend" then
      control.value = math.max(-1, math.min(1, (c.value - 8192) / 8192))
    elseif c.type == "pressure" then
      control.key, control.value = c.key, c.value / 127
    else
      control.program, control.value = c.program, 0
    end
    controls[i] = control
  end
  return {
    start = at + from, length = to - from, name = part.name, notes = notes as {objects.NoteInput}, controls = controls
  }
end

local function stem(path: string): string
  return ((path:match("([^/]+)$") or path):gsub("%.[^.]+$", ""))
end

--- The file's tempo map in beats from `at`, as `paw.tempo.set_points` takes it.
local function tempo_map(file: File, at: number): {TempoPoint}, {SignaturePoint}
  local tempos: {TempoPoint} = {}
  local signatures: {SignaturePoint} = {}
  for _, t in ipairs(file.tempos) do
    tempos[#tempos + 1] = {beat = at + t.tick / file.ppq, bpm = math.max(1, math.min(960, t.bpm))}
  end
  for _, s in ipairs(file.signatures) do
    signatures[#signatures + 1] = {beat = at + s.tick / file.ppq, num = s.num, den = s.den}
  end
  return tempos, signatures
end

--- The tempo map with the file's from `at` on, the project's before.
local function put_tempo_map(file: File, at: number)
  local tempos, signatures = tempo_map(file, at)
  local keep_t: {TempoPoint} = {}
  local keep_s: {SignaturePoint} = {}
  for _, t in ipairs(paw.tempo.points()) do
    if t.beat < at - 1e-9 then
      keep_t[#keep_t + 1] = {beat = t.beat, bpm = t.bpm, ramp = t.ramp}
    end
  end
  for _, s in ipairs(paw.tempo.signatures()) do
    if s.beat < at - 1e-9 then
      keep_s[#keep_s + 1] = {beat = s.beat, num = s.num, den = s.den}
    end
  end
  -- The tempo and signature in force where the file starts carry on when it names none there.
  if not tempos[1] or tempos[1].beat > at + 1e-9 then
    table.insert(tempos, 1, {beat = at, bpm = paw.tempo.at(at) as number})
  end
  if not signatures[1] or signatures[1].beat > at + 1e-9 then
    local num, den = paw.tempo.signature_at(at) as (integer, integer)
    if at == 0 or #keep_s == 0 then
      num, den = 4, 4
    end
    table.insert(signatures, 1, {beat = at, num = num, den = den})
  end
  for _, t in ipairs(tempos) do
    keep_t[#keep_t + 1] = t
  end
  for _, s in ipairs(signatures) do
    keep_s[#keep_s + 1] = s
  end
  paw.tempo.set_points(keep_t, keep_s)
end

--- Add the parts of a file as parts below `index` (nil: at the end), each
--- with its clip at `at`. Returns the parts.
local function add_parts(file: File, data: {Part}, at: number, index: integer): {objects.Part}
  local made: {objects.Part} = {}
  for i, d in ipairs(data) do
    local part = paw.add_part({name = d.name, index = index and index + i or nil})
    if d.drums then
      part:add_device("drums")
    end
    part:add_clip(clip_of(file, d, at))
    made[#made + 1] = part
  end
  return made
end

--- The names of the keys by their sharps (above 0) or flats (below 0), from
--- 7 flats to 7 sharps.
local MAJOR_BY_SHARPS = {"Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#"}
local MINOR_BY_SHARPS = {"Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#", "G#", "D#", "A#"}
local TONIC_PITCH_CLASS: {string: integer} = {C = 0, D = 2, E = 4, F = 5, G = 7, A = 9, B = 11}

local function key_name_of(sig: M.KeySignature): string
  local index = math.max(-7, math.min(7, sig.sharps)) + 8
  return (sig.minor and MINOR_BY_SHARPS or MAJOR_BY_SHARPS)[index] .. (sig.minor and " minor" or " major")
end

--- The sharps and the minor flag of a key named `"D minor"` or `"Bb"`, or
--- nil when it is not a major or minor key. A name that `key_name_of`
--- makes gives back its own signature. Another spelling gets the nearest
--- signature: a flat name has flats (or none), a sharp name has sharps.
local function key_signature_of(name: string): integer, boolean
  local letter, accidental, scale = name:match("^%s*([A-Ga-g])([#b]?)%s*(%a*)%s*$")
  scale = scale and scale:lower()
  local minor = scale == "minor" or scale == "aeolian" or scale == "min" or scale == "m"
  if not letter or not (minor or scale == "" or scale == "major" or scale == "ionian" or scale == "maj") then
    return nil
  end
  local tonic = letter:upper() .. accidental
  for index, known in ipairs(minor and MINOR_BY_SHARPS or MAJOR_BY_SHARPS) do
    if known == tonic then
      return index - 8, minor
    end
  end
  local pitch_class = TONIC_PITCH_CLASS[letter:upper()] + (accidental == "#" and 1 or accidental == "b" and -1 or 0)
  local major = (pitch_class + (minor and 3 or 0)) % 12
  local sharps = (major * 7) % 12
  local flats = sharps - 12
  local first, second = sharps, flats
  if accidental == "b" then
    first, second = flats, sharps
  end
  if first >= -7 and first <= 7 then
    return first, minor
  end
  return second, minor
end

local function add_markers(file: File, at: number)
  for _, m in ipairs(file.markers) do
    if m.text ~= "" then
      paw.marks.set(at + m.tick / file.ppq, {name = m.text, kind = m.cue and "cue" or false})
    end
  end
end

--- The key signatures of a file as key changes of the project, from beat
--- `at`. A key change at the same beat is replaced.
local function add_keys(file: File, at: number)
  if #file.keys == 0 then
    return
  end
  local given = api.project_get as function(string): {types.KeyChange}
  local list: {types.KeyChange} = {}
  for _, k in ipairs(given("key_changes") or {}) do
    local replaced = false
    for _, sig in ipairs(file.keys) do
      replaced = replaced or math.abs(k.beat - (at + sig.tick / file.ppq)) <= 1e-6
    end
    if not replaced then
      list[#list + 1] = k
    end
  end
  for _, sig in ipairs(file.keys) do
    list[#list + 1] = {beat = at + sig.tick / file.ppq, key = key_name_of(sig)}
  end
  api.project_set({key_changes = list} as types.ProjectChanges)
end

--- What was left out of a file, as one line, or nil.
function M.skipped_text(file: File): string
  local list: {string} = {}
  for what, n in pairs(file.skipped) do
    list[#list + 1] = n .. " " .. what
  end
  table.sort(list)
  return #list > 0 and table.concat(list, ", ") or nil
end

local function notes_in(parts: {Part}): integer
  local n = 0
  for _, part in ipairs(parts) do
    n = n + #part.notes
  end
  return n
end

--- Open a MIDI file as a new project with no file (see the top of this
--- file). Returns { parts, notes, skipped }. If paw cannot read the file,
--- it raises an error, and the open project does not change.
function M.open(path: string): M.Opened
  local file, why = M.read(path)
  if not file then
    error(why, 0)
  end
  local data = M.parts(file)
  -- A file cut short or damaged reads as one with nothing in it: the
  -- project open stays open.
  if #data == 0 then
    error("there are no notes in it", 0)
  end
  api.project_new()
  api.project_set({name = stem(path)})
  put_tempo_map(file, 0)
  local parts = add_parts(file, data, 0, nil)
  add_markers(file, 0)
  add_keys(file, 0)
  -- It opens as a project file does: nothing to undo, nothing changed yet.
  api.undo_reset()
  if parts[1] then
    paw.cursor.set_part(parts[1])
  end
  return {parts = parts, notes = notes_in(data), skipped = M.skipped_text(file)}
end

--- Import a MIDI file into the project. Its parts go on new parts below
--- the part of the cursor, at the cursor (or `opts.start`). With
--- `opts.part`, all of it goes as one clip on that part. The tempo map
--- does not change, unless `opts.tempo`. Then the tempo map of the file
--- applies from its start. paw adds the markers of the file as marks (a cue point as `kind=cue`). Returns
--- { parts, clips, notes, skipped }.
function M.import(path: string, opts?: M.ImportOptions): M.Imported
  opts = opts or {}
  local file, why = M.read(path)
  if not file then
    error(why, 0)
  end
  local at = opts.start or paw.cursor.beat
  local given = opts.part
  local part: objects.Part = given is integer and paw.part(given) or given as objects.Part
  local data = M.parts(file, part ~= nil)
  if #data == 0 then
    error("there are no notes in it", 0)
  end
  if opts.tempo then
    put_tempo_map(file, at)
  end
  local parts: {objects.Part} = {}
  local clips: {objects.Clip} = {}
  if part then
    local clip = clip_of(file, data[1], at)
    clip.name = stem(path)
    clips[1] = part:add_clip(clip)
    parts[1] = part
  else
    parts = add_parts(file, data, at, paw.cursor.index() as integer)
    for _, t in ipairs(parts) do
      clips[#clips + 1] = t:clips()[1]
    end
  end
  add_markers(file, at)
  add_keys(file, at)
  if parts[1] then
    paw.cursor.set_part(parts[1])
  end
  return {parts = parts, clips = clips, notes = notes_in(data), skipped = M.skipped_text(file)}
end

-- From the project to a file ---------------------------------------------------

local EXPORT_PPQ = 960

--- The kinds of device that say they are a drum machine (the feature
--- `drum-machine` of CLAP): a part that plays one sends on channel 10.
local function drum_machines(): {string: boolean}
  local out: {string: boolean} = {}
  for _, info in ipairs(api.device_types()) do
    for _, feature in ipairs(info.features or {}) do
      if feature == "drum-machine" then
        out[info.kind] = true
      end
    end
  end
  return out
end

--- True when the notes of a part are drums: its instrument is a drum
--- machine, or the part is a drum part by its drum map or its name
--- (`paw.api.harmony_is_drums`).
local function is_drum_part(part: objects.Part, drums: {string: boolean}): boolean
  for _, device in ipairs(part:devices() as {Device}) do
    if drums[device.kind] then
      return true
    end
  end
  return api.harmony_is_drums(part.id as integer)
end

--- The channels other than the channel of drums (10), from 0.
local OTHER_CHANNELS: {integer} = {0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15}

--- A place where an export takes the clips of a part: the blocks of
--- subprojects that lead to it from the part of the export (none for that
--- part itself), the stretch of time that it plays, from `from` up to
--- `to`, and the clips to take (`only`, every clip when nil).
local record Place
  path: {integer}
  from: number
  to: number
  only: {integer: boolean}
end

--- A part as the file has it: its name there, and each place where it
--- plays.
local record Voice
  part: objects.Part
  name: string
  places: {Place}
end

--- The beat of the file of beat `beat` of the parts at `place`.
local function file_beat(place: Place, beat: number): number
  if #place.path == 0 then
    return beat
  end
  local path: {integer} = {table.unpack(place.path)}
  path[#path + 1] = 0
  return api.block_song_beat(path, beat)
end

--- True when beat `at` of the file is in the time of `place`.
local function in_time(at: number, place: Place): boolean
  return at >= place.from - 1e-9 and at < place.to - 1e-9
end

--- The voices of `part` at `place`: the part, and after it each part of
--- the subprojects that its blocks play, named after both (`Toll: Bell`).
--- A part that several blocks play is one voice with a place for each.
local function add_voices(out: {Voice}, part: objects.Part, name: string, place: Place)
  local voice: Voice
  for _, v in ipairs(out) do
    if v.part.id == part.id and v.name == name then
      voice = v
    end
  end
  if not voice then
    voice = {part = part, name = name, places = {}}
    out[#out + 1] = voice
  end
  voice.places[#voice.places + 1] = place
  for _, clip in ipairs(part:clips()) do
    local c = clip:get() as types.Clip
    if c.kind == "nest" and not c.muted and (not place.only or place.only[c.id]) then
      local path: {integer} = {table.unpack(place.path)}
      path[#path + 1] = c.id
      local inner: Place = {
        path = path,
        from = math.max(place.from, file_beat(place, c.start)),
        to = math.min(place.to, file_beat(place, c.start + c.length)),
      }
      local play = c.play
      local plays = play is types.NestPart and play.part or nil
      for _, id in ipairs(inner.from < inner.to and api.part_list({nest = c.nest}) or {}) do
        if not plays or plays == id then
          local held = paw.part(id)
          add_voices(out, held, name .. ": " .. held.name as string, inner)
        end
      end
    end
  end
end

--- True when a voice gives the export MIDI clips.
local function plays_midi(voice: Voice): boolean
  for _, place in ipairs(voice.places) do
    for _, clip in ipairs(voice.part:clips()) do
      local c = clip:get() as types.Clip
      if c.kind == "midi" and not c.muted and (not place.only or place.only[c.id]) then
        return true
      end
    end
  end
  return false
end

--- The channel of the part of each voice that gives the export MIDI
--- clips, from 0: 9 (channel 10) for drums, and for each other part the
--- next of the other channels, in the order of the voices. Gives the
--- parts that share a channel, after the first 15 parts that are not
--- drums.
local function channel_plan(voices: {Voice}): {integer: integer}, {objects.Part}
  local drums = drum_machines()
  local channels: {integer: integer} = {}
  local shared: {objects.Part} = {}
  local n = 0
  for _, voice in ipairs(voices) do
    local part = voice.part
    local id = part.id as integer
    if is_drum_part(part, drums) then
      channels[id] = 9
    elseif not channels[id] and plays_midi(voice) then
      n = n + 1
      channels[id] = OTHER_CHANNELS[(n - 1) % #OTHER_CHANNELS + 1]
      if n > #OTHER_CHANNELS then
        shared[#shared + 1] = part
      end
    end
  end
  return channels, shared
end

--- The tempo map in ticks; a ramp is written as a step every sixteenth.
local function export_tempos(to: number): {M.Tempo}
  local points = paw.tempo.points()
  local out: {M.Tempo} = {}
  for i, t in ipairs(points) do
    out[#out + 1] = {tick = t.beat * EXPORT_PPQ, bpm = t.bpm}
    local nxt = points[i + 1]
    if t.ramp and nxt then
      for beat = t.beat + 0.25, nxt.beat - 1e-9, 0.25 do
        out[#out + 1] = {tick = beat * EXPORT_PPQ, bpm = paw.tempo.at(beat) as number}
      end
    elseif t.ramp then
      for beat = t.beat + 0.25, math.max(t.beat, to) - 1e-9, 0.25 do
        out[#out + 1] = {tick = beat * EXPORT_PPQ, bpm = paw.tempo.at(beat) as number}
      end
    end
  end
  return out
end

--- One track of the file from clips of a part (all its MIDI clips when
--- `clips` is nil): what sounds of them, where it sounds.
--- Whether a time in ticks or a value falls between the steps of MIDI 1.0.
local function between(x: number): boolean
  return math.abs(x - math.floor(x + 0.5)) > 1e-6
end

--- The notes and moves that a MIDI clip gives an export: what it plays,
--- through its modifier stacks, or with `source` its notes as kept. Each
--- modifier that passes its notes through goes into `lost.losses`.
local function clip_content(
  clip: objects.Clip, c: types.Clip, source: boolean, lost: M.Lost
): {types.Note}, {types.Control}
  if source then
    return api.clip_notes(c.id), c.control_count > 0 and api.clip_controls(c.id) or {}
  end
  local played = clip:played() as types.Played
  for _, why in ipairs(played.waits) do
    lost.losses[#lost.losses + 1] = {
      level = "warning",
      group = "Modifiers written without their change",
      what = c.name,
      why = why .. ", written without it",
      part = c.part,
      clip = c.id,
    }
  end
  return played.notes, played.controls
end

--- A controller move of a clip as a MIDI 1.0 file keeps it at `tick`,
--- or nil for one that the file has no form for: a note's own bend or
--- controller, an RPN or an NRPN (a note's pressure has one).
local function control_of(k: types.Control, tick: number, channel: integer): Control
  local plain = not k.key or k.type == "pressure"
  if not plain or not (k.type == "cc" or k.type == "bend" or k.type == "pressure" or k.type == "program") then
    return nil
  end
  local raw: Control = {
    tick = tick, type = k.type, channel = channel, key = k.key, number = k.number, program = k.program
  }
  if k.type == "cc" or k.type == "pressure" then
    raw.value = k.value * 127
  elseif k.type == "bend" then
    raw.value = 8192 + k.value * 8192
  end
  return raw
end

--- The notes and controllers of `part` in a MIDI file, with what the
--- attribute map of the part sends its instrument: the keys that the
--- map strikes or holds (keyswitches), its controllers and programs, and
--- each note on the beat and the channel that its articulation gives.
--- Then the file plays the articulations on an instrument that does not
--- read the attribute of a note. The controllers that the map chases go
--- again at each change of articulation, at their last value in
--- `controls`: on the tick of the keyswitch and before it in the file, as
--- they do when the song plays. `channel` (from 0) is the channel of the
--- part in the file. An event that a delay moves before the start
--- of the file starts at its start. It moves the notes in place, adds the
--- controllers to `controls`, and gives the notes with each keyswitch
--- before the notes that start with it. A part with no map gives its
--- notes as they are.
function M.keyswitched(part: objects.Part, notes: {Note}, controls: {Control}, channel: integer): {Note}
  if #notes == 0 then
    return notes
  end
  local given: {types.Note} = {}
  for i, n in ipairs(notes) do
    given[i] = {
      start = n.tick / EXPORT_PPQ,
      length = n.length / EXPORT_PPQ,
      pitch = n.pitch,
      velocity = math.floor(n.velocity + 0.5),
      attr = n.attr,
    }
  end
  local moves: {types.Control} = {}
  for _, k in ipairs(controls) do
    if k.type == "cc" and not k.key then
      moves[#moves + 1] = {start = k.tick / EXPORT_PPQ, type = "cc", number = k.number, value = k.value / 127}
    end
  end
  local sent = api.part_attr_sent(part.id as integer, given, moves)
  local function tick_of(beat: number): number
    return math.max(0, beat * EXPORT_PPQ)
  end
  local function on(c: integer): integer
    return c == 0 and channel or c
  end
  for i, n in ipairs(sent.notes) do
    local note = notes[i]
    note.tick = tick_of(n.start)
    note.length = tick_of(n.start + n.length) - note.tick
    if n.channel ~= 0 then
      note.channel = n.channel
    end
  end
  local all: {Note} = {}
  for _, k in ipairs(sent.keys) do
    all[#all + 1] = {
      tick = tick_of(k.start),
      length = tick_of(k.start + k.length) - tick_of(k.start),
      pitch = k.pitch,
      velocity = k.velocity,
      channel = on(k.channel),
    }
  end
  for _, n in ipairs(notes) do
    all[#all + 1] = n
  end
  for _, k in ipairs(sent.controls) do
    controls[#controls + 1] = control_of(k as types.Control, tick_of(k.start), on(k.channel))
  end
  return all
end

--- Add to `out` the notes and moves of a MIDI clip at `place`.
--- `channel` (from 0) is the channel of its part. Gives the beat of the
--- file where its last note ends, and the later of `held` and its last
--- program before the start of `place`.
local function add_clip(
  out: Track, clip: objects.Clip, place: Place, channel: integer, source: boolean, lost: M.Lost, held?: Control
): number, Control
  local last: number = 0
  local c = clip:get() as types.Clip
  local notes, controls = clip_content(clip, c, source, lost)
  for _, n in ipairs(note_lists.as_played(notes, c)) do
    local start = file_beat(place, c.start + n.start)
    if in_time(start, place) then
      local length = math.min(file_beat(place, c.start + n.start + n.length), place.to) - start
      local note_meta = (n.meta or {}) as M.NoteMeta
      out.notes[#out.notes + 1] = {
        tick = start * EXPORT_PPQ,
        length = length * EXPORT_PPQ,
        pitch = n.pitch,
        velocity = n.velocity,
        channel = tonumber(note_meta.channel) and note_meta.channel - 1 or channel,
        lyric = n.lyric,
        attr = n.attr,
      }
      last = math.max(last, start + length)
      if between(start * EXPORT_PPQ) or between(length * EXPORT_PPQ) then
        lost.times = lost.times + 1
      end
    end
  end
  for _, k in ipairs(controls) do
    local in_range = not k.key or (k.key >= 0 and k.key <= 127)
    local start = file_beat(place, c.start + k.start)
    local plays = in_range and k.start >= -1e-9 and k.start < c.length - 1e-9
    if plays and k.type == "program" and start < place.from - 1e-9 then
      local before = control_of(k, start * EXPORT_PPQ, channel)
      if before and not (held and held.tick > before.tick) then
        held = before
      end
    elseif plays and in_time(start, place) then
      local raw = control_of(k, start * EXPORT_PPQ, channel)
      if raw then
        out.controls[#out.controls + 1] = raw
        if raw.value and between(raw.value) then
          lost.values = lost.values + 1
        end
      else
        lost.dropped = lost.dropped + 1
      end
    end
  end
  return last, held
end

--- Put the program `held`, which a clip sent before the start of `place`,
--- at that start, unless the controllers of `out` from the place `first` on
--- have a program there: a part keeps its program until the next one.
local function hold_program(out: Track, held: Control, place: Place, first: integer)
  local tick = place.from * EXPORT_PPQ
  for i = first, #out.controls do
    local k = out.controls[i]
    if k.type == "program" and math.abs(k.tick - tick) < 1 then
      return
    end
  end
  held.tick = tick
  table.insert(out.controls, first, held)
end

--- What a voice writes, the beat where its last note ends, and how many
--- notes it has without the keyswitches.
local function export_voice(voice: Voice, channel: integer, source: boolean, lost: M.Lost): Track, number, integer
  local out: Track = {name = voice.name, notes = {}, controls = {}}
  local last: number = 0
  for _, place in ipairs(voice.places) do
    local held: Control
    local first, notes = #out.controls + 1, #out.notes
    for _, clip in ipairs(voice.part:clips()) do
      local c = clip:get() as types.Clip
      if c.kind == "midi" and not c.muted and (not place.only or place.only[c.id]) then
        local ends: number
        ends, held = add_clip(out, clip, place, channel, source, lost, held)
        last = math.max(last, ends)
      end
    end
    if held and #out.notes > notes then
      hold_program(out, held, place, first)
    end
  end
  local played = #out.notes
  if not source then
    out.notes = M.keyswitched(voice.part, out.notes, out.controls, channel)
  end
  return out, last, played
end

--- Add to `lost.losses` what MIDI 1.0 rounded or left out in the last
--- export: MIDI 1.0 has 960 ticks to a beat here, values of 7 bits (14
--- for the pitch bend), no controllers of one note but its pressure, and
--- keys that are major or minor only.
local function rounding_losses(lost: M.Lost)
  local function add(level: formats.LossLevel, n: integer, one: string, many: string, why: string)
    if n > 0 then
      lost.losses[#lost.losses + 1] = {
        level = level, group = "MIDI 1.0", what = string.format("%d %s", n, n == 1 and one or many), why = why
      }
    end
  end
  add("info", lost.times, "note time", "note times", "rounded to a tick (960 to a beat)")
  add("info", lost.values, "controller value", "controller values", "rounded to 7 bits")
  add(
    "warning",
    lost.dropped,
    "move of a controller of one note or of an RPN/NRPN",
    "moves of controllers of one note or of RPN/NRPN",
    "MIDI 1.0 has no event for it"
  )
  add("warning", lost.keys, "key change", "key changes", "a key signature is major or minor only")
end

--- The keys that the song writes, in order of time: at the start and at
--- each beat where a written key starts or ends (the key of the project,
--- a key change, the start or the end of a region with a key), the key
--- that paw gives there (`paw.harmony.key`). Each key is spelled as it
--- was written. A key that paw only reads from the notes is not written.
local function written_keys(): {types.KeyChange}
  local p = api.project_get()
  local given = api.project_get as function(string): {types.KeyChange}
  local changes = given("key_changes") or {}
  local regions: {types.Region} = {}
  local cut: {number: boolean} = {[0] = true}
  for _, k in ipairs(changes) do
    cut[k.beat] = true
  end
  for _, r in ipairs(p.regions or {}) do
    if r.key then
      regions[#regions + 1] = r
      cut[r.beat], cut[r.beat + r.length] = true, true
    end
  end
  local beats: {number} = {}
  for beat in pairs(cut) do
    beats[#beats + 1] = beat
  end
  table.sort(beats)
  local harmony = paw.harmony
  local function spelled(beat: number): string
    local key = harmony.key(beat)
    local written: {string} = {p.key}
    for _, k in ipairs(changes) do
      if k.beat <= beat + 1e-9 then
        written[#written + 1] = k.key
      end
    end
    for _, r in ipairs(regions) do
      if r.beat <= beat + 1e-9 and beat < r.beat + r.length - 1e-9 then
        written[#written + 1] = r.key
      end
    end
    for i = #written, 1, -1 do
      local ok, k = pcall(harmony.parse_key, written[i])
      if ok and k.root == key.root and k.scale == key.scale then
        return written[i]
      end
    end
    return nil
  end
  local keys: {types.KeyChange} = {}
  for _, beat in ipairs(beats) do
    local key = spelled(beat)
    local last = keys[#keys]
    if key and (not last or last.key ~= key) then
      keys[#keys + 1] = {beat = beat, key = key}
    end
  end
  return keys
end

--- The marks of the song (a mark of `kind=cue` as a cue point), and the
--- start of each region (a section of the song) with its name, in order
--- of time.
local function song_markers(): {M.Text}
  local out: {M.Text} = {}
  for _, m in ipairs(paw.marks.list({nest = 0}) as {types.Mark}) do
    local text = m.name or m.letter
    if text then
      out[#out + 1] = {tick = m.beat * EXPORT_PPQ, text = text, cue = m.kind == "cue" or nil}
    end
  end
  for _, r in ipairs(api.project_get().regions or {}) do
    if r.name and r.name ~= "" then
      out[#out + 1] = {tick = r.beat * EXPORT_PPQ, text = r.name}
    end
  end
  table.sort(out, function(a: M.Text, b: M.Text): boolean return a.tick < b.tick end)
  return out
end

--- Add to `losses` the devices of a part that the file has: a MIDI file
--- holds notes, and no sound.
local function left_out_devices(voice: Voice, losses: {formats.Loss})
  local part = voice.part
  local names: {string} = {}
  for _, device in ipairs(part:devices() as {Device}) do
    names[#names + 1] = device.name or device.kind
  end
  if #names > 0 then
    losses[#losses + 1] = {
      level = "info",
      group = "Devices (a MIDI file holds notes, and no sound)",
      what = voice.name .. ": " .. table.concat(names, ", "),
      why = "not written, a MIDI file holds no sound",
      part = part.id as integer,
    }
  end
end

--- Add to `losses` the audio clips of a voice in the time of the export:
--- a MIDI file has no place for them.
local function left_out_audio(voice: Voice, losses: {formats.Loss})
  local seen: {integer: boolean} = {}
  local count = 0
  for _, place in ipairs(voice.places) do
    for _, clip in ipairs(voice.part:clips()) do
      local c = clip:get() as types.Clip
      local inside = file_beat(place, c.start) < place.to and file_beat(place, c.start + c.length) > place.from
      if inside and not c.muted and c.kind == "audio" and not seen[c.id] then
        seen[c.id], count = true, count + 1
      end
    end
  end
  if count > 0 then
    losses[#losses + 1] = {
      level = "warning",
      group = "Audio (a MIDI file holds notes only)",
      what = string.format("%s: %d audio clip%s", voice.name, count, count == 1 and "" or "s"),
      why = "not written, a MIDI file holds notes only",
      part = voice.part.id as integer,
    }
  end
end

--- Write a format 1 MIDI file with the tempo map, time signatures, the
--- keys of the song (`written_keys`), and the marks and the starts of the
--- regions of the song (a mark of `kind=cue` as a cue point). Each part
--- plays on a channel of its own, and drums on channel 10. It contains
--- the whole project, `opts.parts` (parts or ids), or only `opts.clips`
--- (ids), with one track of the file for each part that has notes or
--- moves. A block of a subproject gives each part inside it,
--- named after both (`Toll: Bell`), at the time where the song plays it.
--- `opts.from` and `opts.to` keep the notes and moves
--- that start in that time, at their place in the song. Each part with
--- an attribute map gets the keyswitches, controllers and programs that
--- the map sends its instrument, as `paw.midifile.keyswitched` writes
--- them, unless `opts.source` asks for the notes as they are kept.
--- Returns the number of notes written, without the keyswitches.
function M.export(path: string, opts?: M.ExportOptions): integer
  opts = opts or {}
  local parts: {objects.Part} = {}
  local only: {integer: boolean}
  if opts.clips then
    only = {}
    local seen: {integer: boolean} = {}
    for _, id in ipairs(opts.clips) do
      only[id] = true
      local part = paw.clip(id):part()
      local part_id = part.id as integer
      if not seen[part_id] then
        seen[part_id] = true
        parts[#parts + 1] = part
      end
    end
  elseif opts.parts then
    for _, t in ipairs(opts.parts) do
      parts[#parts + 1] = t is integer and paw.part(t) or t as objects.Part
    end
  else
    parts = paw.parts()
  end
  local file: File = {
    format = 1, ppq = EXPORT_PPQ, tracks = {{name = api.project_get().name}}, signatures = {}, keys = {}, markers = {}
  }
  local notes = 0
  local last: number = 0
  local lost: M.Lost = {times = 0, values = 0, dropped = 0, keys = 0, losses = {}}
  M.last_export = lost
  local voices: {Voice} = {}
  for _, part in ipairs(parts) do
    local whole: Place = {path = {}, from = opts.from or -math.huge, to = opts.to or math.huge, only = only}
    add_voices(voices, part, part.name as string, whole)
  end
  local channels, shared = channel_plan(voices)
  for _, voice in ipairs(voices) do
    local channel = channels[voice.part.id as integer] or 0
    local t, ends, played = export_voice(voice, channel, opts.source, lost)
    if #t.notes > 0 or #t.controls > 0 then
      file.tracks[#file.tracks + 1] = t
      notes, last = notes + played, math.max(last, ends)
      left_out_devices(voice, lost.losses)
    end
    if not only then
      left_out_audio(voice, lost.losses)
    end
  end
  for _, part in ipairs(shared) do
    lost.losses[#lost.losses + 1] = {
      level = "info",
      group = "Parts that share a channel (a MIDI file has 16)",
      what = string.format("%s: channel %d", part.name as string, channels[part.id as integer] + 1),
      why = "shared with another part, a MIDI file has 16 channels",
      part = part.id as integer,
    }
  end
  file.tempos = export_tempos(last)
  for _, s in ipairs(paw.tempo.signatures()) do
    file.signatures[#file.signatures + 1] = {tick = s.beat * EXPORT_PPQ, num = s.num, den = s.den}
  end
  for _, k in ipairs(written_keys()) do
    local sharps, minor = key_signature_of(k.key)
    if sharps then
      file.keys[#file.keys + 1] = {tick = k.beat * EXPORT_PPQ, sharps = sharps, minor = minor}
    else
      lost.keys = lost.keys + 1
    end
  end
  file.markers = song_markers()
  rounding_losses(lost)
  local ok, err = util.write_file(path, M.encode(file))
  if not ok then
    error(err, 0)
  end
  return notes
end

return M
