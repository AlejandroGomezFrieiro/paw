-- What the formats of other programs' projects share: the list of what did
-- not carry over, finding the plugins and devices of a file among those
-- installed, gain in decibels, tempo maps in seconds, the state of a VST3
-- plugin, and registering a format. REAPER (interop.rpp) and DAWproject
-- (interop.dawproject) are made with it; a new format can be too.
--
--   local interop = require("interop")
--   local report = interop.report.new("Not carried over from song.xyz:")
--   report:add("Plugins", "Reverb (not installed here)")
--   interop.find_plugin({ format = "vst3", id = class, name = "Reverb", vendor = "Acme" })
--   interop.register({ name = "xyz", desc = "XYZ projects", extensions = { "xyz" }, module = "myext.xyz" })
--
-- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local reports = require("interop.report")
local type types = require("paw.types")
local type formats = require("paw.formats")
local type zip = require("paw.zip")
local type rpp_format = require("interop.rpp.format")

local api = paw.api

local record M
  --- What an import or an export of a format takes. `merge` and the words
  --- of the command line come from `paw.formats`; each format reads the
  --- fields it knows and leaves the others.
  record Options
    --- Add to the current project (import).
    merge: boolean
    --- Where the file was read from (import) or is written to (export).
    path: string
    --- The folder of the file (rpp): media paths are relative to it.
    dir: string
    --- The name of the file, for the title of the report (export).
    name: string
    --- A device kind for MIDI parts left without an instrument (rpp import).
    instrument: string
    --- Where the audio of a DAWproject file goes (import).
    media_dir: string
    --- False: refer to audio files where they are (DAWproject export).
    embed: boolean
    --- True: a part whose instrument only paw has is written as the audio
    --- of what it plays (export).
    bounce: boolean
    --- The seed of the GUIDs and the time stamp of the file (rpp export).
    seed: integer
    timestamp: integer
    --- The version of paw that wrote the file (DAWproject export).
    version: string
    --- How far the work is, as `paw.formats` gives it (export).
    progress: function(share?: number, what?: string)
  end

  --- What an import or an export gives: `report`, what it made, and what
  --- `said` adds for `paw.formats`.
  record Result
    report: reports.Report
    --- Import: the new parts, and the counts of clips and plugins.
    parts: {integer}
    clips: integer
    devices: integer
    --- Import of an rpp file: the tempo the project plays at.
    tempo: number
    --- Export of an rpp file: the document written.
    doc: rpp_format.Node
    --- Export of a DAWproject file: the files of the archive.
    files: {zip.Entry}
    --- What `paw.formats` says, and each thing that did not carry over.
    said: string
    losses: {formats.Loss}
  end

  --- What `register` takes: a format of `paw.formats` whose `module` has
  --- `import` and `export`. `import = false` or `export = false` leaves
  --- that side out.
  record Spec
    name: string
    desc: string
    extensions: {string}
    project: boolean
    detect: function(path: string): boolean
    module: string
    import: boolean
    export: boolean
  end

  --- A mark or a region of the song (the project's `marks` and
  --- `regions`, as `paw.marks` and `paw.regions` give them), in beats; a
  --- region has a length. A mark may have a note, a letter, a kind and a
  --- held time in seconds.
  record Marker
    id: integer
    beat: number
    name: string
    color: string
    length: number
    note: string
    letter: string
    kind: string
    seconds: number
  end

  --- A device that an import could not make, kept in the meta of its
  --- part (`rpp_placeholders`, `dawproject_placeholders`) so that an
  --- export writes it back at its place among the devices of the part.
  interface Held
    --- Its place among the devices of the part, from 1.
    position: integer
  end

  --- An entry of the devices of a part as an export writes them: a device
  --- of the part, or a device that an import kept.
  record ChainEntry
    device: integer
    holder: Held
  end

  --- A part as an export writes it: the part, its clips, the audio that
  --- stands for them when it is bounced, and its instrument when only paw
  --- has it.
  record Written
    part: types.Part
    clips: {types.Clip}
    bounced: boolean
    instrument: integer
  end

  --- The audio that an export renders, for the blocks of subprojects and
  --- the parts that it bounces: the folder of
  --- the files rendered for it, and the names that its files took.
  record Blocks
    dir: string
    --- The folder is a temporary one, which `remove` takes away.
    temporary: boolean
    taken: {string: boolean}
    audio: function(self: Blocks, clip: types.Clip, report: reports.Report, label: string): types.Clip
    part: function(self: Blocks, t: types.Part, report: reports.Report, bounce: boolean): M.Written
    remove: function(self: Blocks)
  end

  --- The module of a format (`spec.module`).
  record Module
    import: function(path: string, opts?: Options): Result
    export: function(path: string, opts?: Options): Result
  end

  report: reports
  tempo_from_seconds: function(
    tempos: {types.TempoSecondsPoint}, signatures?: {types.SigSecondsPoint}
  ): types.TempoMapInSeconds
  vst3_split: function(raw: string): string, string
  vst3_join: function(component: string, controller: string): string
end

local type Options = M.Options
local type Result = M.Result

--- Lists of what did not carry over, by group (`new`, `add`, `count`,
--- `empty`, `lines`, `data`): see interop/report.tl.
M.report = reports

--- The first line of an error, as text.
function M.first_line(err: string): string
  return (tostring(err):gsub("\n.*", ""))
end

--- The devices of the part `t`, with the devices that an import kept in
--- its meta under `key` at their places. `keep` leaves out the kept
--- devices that it gives false for.
function M.chain_entries(t: types.Part, key: string, keep?: function(holder: M.Held): boolean): {M.ChainEntry}
  local entries: {M.ChainEntry} = {}
  for _, device in ipairs(t.devices) do
    entries[#entries + 1] = {device = device}
  end
  local holders: {M.Held} = {}
  local kept = (t.meta or {})[key] as {M.Held}
  for _, holder in ipairs(kept or {}) do
    if not keep or keep(holder) then
      holders[#holders + 1] = holder
    end
  end
  table.sort(holders, function(x: M.Held, y: M.Held): boolean return (x.position or 0) < (y.position or 0) end)
  for _, holder in ipairs(holders) do
    table.insert(entries, math.max(1, math.min(holder.position or #entries + 1, #entries + 1)), {holder = holder})
  end
  return entries
end

--- Keep the devices that an import could not make in the meta of the
--- part `part`, under `key`. Nothing changes when there are none.
function M.keep_placeholders(part: integer, key: string, holders: {M.Held})
  if #holders == 0 then
    return
  end
  local meta = api.part_get(part).meta or {}
  meta[key] = holders
  api.part_set(part, {meta = meta})
end

-- Decibels from a gain as `paw.dsp.db` makes them (the same arithmetic,
-- so the same numbers): a gain under 6.3e-8 is silence, -144 dB.
local LN10_20 = math.log(10) / 20

--- A gain as decibels, kept from -120 to 24 (what a fader takes).
function M.db(gain?: number): number
  local g: number = math.abs(gain or 0)
  local db = g < 6.3e-8 and -144 or math.log(g) / LN10_20
  return paw.util.clamp(db, -120, 24)
end

--- A gain in decibels as an amplitude: silence at -120 dB and below.
function M.amp(db: number): number
  if db <= -120 then
    return 0
  end
  return 10 ^ (db / 20)
end

--- What a MIDI clip gives a file of another program: what it plays,
--- through its modifier stacks (`paw.api.clip_played`). Another program
--- does not know the modifiers of paw, so `report` counts each clip whose
--- stacks change its notes, and lists each modifier that passed its notes
--- through. `label` names the clip in the report.
function M.played(clip: types.Clip, report: reports.Report, label: string): types.Played
  local played = api.clip_played(clip.id)
  if played.changes then
    report:count("Modifier stacks (written as the notes they play)", label)
  end
  for _, why in ipairs(played.waits) do
    report:add("Modifiers written without their change", label .. ": " .. why)
  end
  return played
end

local type Blocks = M.Blocks

local blocks_meta: metatable<Blocks> = {__index = M.Blocks}

--- The audio of an export to the file `path`: each block of a subproject
--- that is not frozen, and each part that is bounced, is rendered into the folder `<name>-audio` beside
--- the file. With no `path`, into a temporary folder that `remove` takes
--- away, for a file that holds a copy of each rendered file.
function M.blocks(path?: string): Blocks
  local stem = path and (path:match("^(.*)%.[^./]*$") or path)
  return setmetatable({dir = stem and stem .. "-audio", taken = {}} as Blocks, blocks_meta)
end

--- A file name of the folder of `self` for `name` that no block took yet.
local function block_file(self: Blocks, name: string): string
  local base = name:gsub("[^%w%-_ ]", "_")
  local file = base .. ".wav"
  local n = 1
  while self.taken[file] do
    n = n + 1
    file = string.format("%s %d.wav", base, n)
  end
  self.taken[file] = true
  return self.dir .. "/" .. file
end

--- Make the folder of the rendered files when it is not there. Gives why
--- it could not.
local function ensure_folder(self: Blocks): string
  if not self.dir then
    self.dir = api.fs_tmpname()
    self.temporary = true
    api.fs_remove(self.dir)
  end
  local made, why = paw.fs.ensure_dir(self.dir)
  return not made and (why or "its folder cannot be made") or nil
end

--- The path of a rendered file as a report shows it.
local function shown_path(self: Blocks, path: string): string
  return self.temporary and path:match("[^/]+$") or path:match("[^/]+/[^/]+$") or path
end

--- An audio clip of the rendered file `path` in the place of `clip`.
local function audio_clip(clip: types.Clip, path: string): types.Clip
  return {
    id = clip.id,
    kind = "audio",
    name = clip.name,
    start = clip.start,
    length = clip.length,
    muted = clip.muted,
    file = path,
    offset = 0,
    gain = 0,
    stretch = 1,
  }
end

--- What a block of a subproject (a clip of the kind `nest`) gives the
--- file of another program: an audio clip at its place, which plays what
--- the block plays into its part. A frozen block gives nil, because its
--- freeze is an audio clip of the part, which the writer writes. Another
--- block is rendered, as its freeze renders it. `report` says which, or
--- why the block is not written.
function M.Blocks:audio(clip: types.Clip, report: reports.Report, label: string): types.Clip
  local name = (api.nest_get as function(integer, string): string)(clip.nest, "name") or clip.name or "subproject"
  if api.freeze_played(clip.id) == "frozen" then
    report:add("Subprojects (written as the audio of their freeze)", label, {part = clip.part, clip = clip.id})
    return nil
  end
  local why = ensure_folder(self)
  local path: string
  if not why then
    path = block_file(self, name)
    local ok, err = pcall(
      paw.render.render, path, {block = clip.id, start = clip.start, ["end"] = clip.start + clip.length, tail = 0}
    ) as (boolean, string)
    why = not ok and M.first_line(err) or nil
  end
  if why then
    report:add(
      "Subprojects not written (they play nothing in the file)",
      label .. ": " .. why,
      {part = clip.part, clip = clip.id}
    )
    return nil
  end
  report:add(
    "Subprojects (written as audio)", label .. ": " .. shown_path(self, path), {part = clip.part, clip = clip.id}
  )
  return audio_clip(clip, path)
end

--- Whether the plugin or device `d` exists only in paw: its own devices,
--- those that Lua makes, and the plugins that come with it.
local function only_in_paw(d: types.Device): boolean
  return d.kind:find("^%l+%d*:") == nil or d.kind:find("^lua:") ~= nil or d.kind:find("^clap:dev%.paw%.") ~= nil
end

--- The state of a plugin that names its instrument file.
local record NamedState
  instrument: string
end

--- The instrument file that the plugin `d` names in its saved state, or nil.
local function instrument_file(d: types.Device): string
  local ok, state = pcall(
    function(): NamedState return paw.json.decode(paw.bytes.unbase64(api.device_state(d.id))) as NamedState end
  ) as (boolean, NamedState)
  local file = ok and type(state) == "table" and state.instrument
  return type(file) == "string" and file or nil
end

--- The first instrument of the part `t` that plays, when only paw has it.
local function paw_instrument(t: types.Part): types.Device
  for _, id in ipairs(t.devices) do
    local d = api.device_get(id)
    local info = api.device_find({kind = d.kind})
    if not d.bypass and info and info.category == "instrument" then
      return only_in_paw(d) and d or nil
    end
  end
  return nil
end

--- Why one sound file cannot stand for the part `t`, or nil: a render of
--- it has the sound of the parts that play into it, which the export writes
--- too, and has no sound of the outputs that go to other parts.
local function not_alone(t: types.Part): string
  for _, id in ipairs(t.devices) do
    if next(api.device_get(id).outputs or {}) then
      return "its instrument plays into other parts too"
    end
  end
  local output_of = api.part_get as function(id: integer, key: string): integer
  for _, id in ipairs(api.part_list()) do
    if id ~= t.id and output_of(id, "output") == t.id then
      return "other parts play into it"
    end
  end
  return nil
end

--- `t` with `audio` in place of its clips and its devices.
local function as_audio(t: types.Part, audio: types.Clip, instrument: integer): M.Written
  local bare = api.part_get(t.id)
  bare.devices, bare.meta = {}, {}
  return {part = bare, clips = {audio}, bounced = true, instrument = instrument}
end

--- The seconds that a bounced part sounds after its last clip.
local BOUNCE_TAIL = 2

--- Render the part `t` alone after its devices and before its fader, from
--- its first clip to its last, as one audio clip. Nil and why when it
--- cannot.
local function bounce_part(self: Blocks, t: types.Part, clips: {types.Clip}): types.Clip, string
  local mixed = not_alone(t)
  if mixed then
    return nil, mixed
  end
  local from, to = math.huge, 0.0
  for _, clip in ipairs(clips) do
    from, to = math.min(from, clip.start), math.max(to, clip.start + clip.length)
  end
  local why = ensure_folder(self)
  if why then
    return nil, why
  end
  local path = block_file(self, t.name)
  local ok, err = pcall(
    paw.render.render, path, {freeze = t.id, start = from, ["end"] = to, tail = BOUNCE_TAIL, bits = 32, master = false}
  ) as (boolean, string)
  if not ok then
    return nil, M.first_line(err)
  end
  local stop = api.tempo_beat(api.tempo_seconds(to) + BOUNCE_TAIL)
  return audio_clip({id = clips[1].id, name = t.name, start = from, length = stop - from, muted = false}, path)
end

--- The part `t` as an export writes it. A part whose instrument only paw
--- has is silent in another program: `report` names it with its instrument
--- file, and with `bounce`, one audio clip of what it plays stands for its
--- clips and its devices. Its fader, pan, mute and sends stay. The file of
--- a frozen part stands for it in the same way: with its clips and its
--- devices beside the file, it would play twice.
function M.Blocks:part(t: types.Part, report: reports.Report, bounce: boolean): M.Written
  local clips = api.clip_list(t.id)
  local frozen = api.freeze_state(t.id, nil)
  if frozen then
    local live: {types.Clip} = {}
    local file: types.Clip
    for _, clip in ipairs(clips) do
      if clip.kind == "audio" and clip.file == frozen.file then
        file = clip
      else
        live[#live + 1] = clip
      end
    end
    if file and not not_alone(t) then
      report:add("Frozen parts (written as the audio of their freeze)", t.name, {part = t.id})
      return as_audio(t, file, nil)
    end
    clips = live
  end
  local d = #clips > 0 and paw_instrument(t) or nil
  if not d then
    return {part = t, clips = clips}
  end
  local file = instrument_file(d)
  local label = t.name .. ": " .. (d.name ~= "" and d.name or d.kind)
  if file then
    label = label .. " (" .. paw.util.tilde(file) .. ")"
  end
  local at: reports.At = {part = t.id, device = d.id}
  local why: string
  if bounce then
    local audio: types.Clip
    audio, why = bounce_part(self, t, clips)
    if audio then
      report:add("Instruments that only paw has (written as audio)", label .. ": " .. shown_path(self, audio.file), at)
      return as_audio(t, audio, d.id)
    end
    label = label .. ": " .. why
  end
  local group = why and "Instruments that could not be written as audio (they play nothing in the file)"
    or "Instruments (only paw has it, bounce=true writes its sound)"
  report:add(group, label, at)
  return {part = t, clips = clips, instrument = d.id}
end

--- Remove the temporary folder of the rendered files, when `self` made one.
function M.Blocks:remove()
  if self.temporary then
    api.fs_remove(self.dir)
  end
end

--- The marks and the regions of the song, in order of time, without the marks that
--- an extension keeps.
function M.markers(): {M.Marker}
  local p = api.project_get()
  local out: {M.Marker} = {}
  for _, m in ipairs(paw.marks.list({nest = 0})) do
    out[#out + 1] = {
      id = m.id,
      beat = m.beat,
      name = m.name or "",
      color = m.color,
      note = m.note,
      letter = m.letter,
      kind = m.kind,
      seconds = m.seconds,
    }
  end
  for _, r in ipairs(p.regions) do
    out[#out + 1] = {id = r.id, beat = r.beat, name = r.name or "", color = r.color, length = r.length}
  end
  table.sort(
    out,
    function(a: M.Marker, b: M.Marker): boolean
      if a.beat ~= b.beat then
        return a.beat < b.beat
      end
      return a.id < b.id
    end
  )
  return out
end

--- Add marks and regions after those of the project, with new ids: a
--- marker of the file as a mark, a region as a region.
function M.add_markers(list: {M.Marker})
  local p = api.project_get()
  local top = 0
  for _, m in ipairs(p.marks) do
    top = math.max(top, m.id)
  end
  for _, r in ipairs(p.regions) do
    top = math.max(top, r.id)
  end
  for i, m in ipairs(list) do
    local name = m.name ~= "" and m.name or nil
    if m.length then
      p.regions[#p.regions + 1] = {id = top + i, beat = m.beat, length = m.length, name = name, color = m.color}
    else
      p.marks[#p.marks + 1] = {id = top + i, beat = m.beat, name = name, color = m.color, note = m.note, kind = m.kind}
    end
  end
  api.project_set({marks = p.marks, regions = p.regions} as types.ProjectChanges)
end

--- The kind of device installed here that is `kind`, or nil.
function M.installed(kind: string): types.DeviceType
  return api.device_find({kind = kind})
end

--- The plugin installed here that a file names: by its own id (a VST3
--- class id in either case, a CLAP id), else by name and vendor, else by
--- name in any case; `query` is `{ format, id, name, vendor }`.
function M.find_plugin(query: types.DeviceQuery): types.DeviceType
  return api.device_find(query)
end

--- The kinds of device by kind, each looked up the first time it is met:
--- `types[kind]` is its entry of `paw.api.device_types`, or nil when it is
--- not installed here.
function M.device_types(): {string: types.DeviceType}
  -- The kinds that are not installed, so that each is looked up once.
  local missing: {string: boolean} = {}
  local meta: metatable<{string: types.DeviceType}> = {
    __index = function(t: {string: types.DeviceType}, kind: string): types.DeviceType
      if missing[kind] then
        return nil
      end
      local v = api.device_find({kind = kind})
      if v then
        rawset(t, kind, v)
      else
        missing[kind] = true
      end
      return v
    end,
  }
  return setmetatable({}, meta)
end

--- A tempo map from points in seconds: see `paw.api.tempo_from_seconds`.
M.tempo_from_seconds = api.tempo_from_seconds

--- The parts of a VST3 plugin's state as paw keeps it, and back
--- (`paw.bytes.vst3_split`, `vst3_join`).
M.vst3_split, M.vst3_join = paw.bytes.vst3_split, paw.bytes.vst3_join

--- What an import or an export says (`paw.formats`): `said`, and what did
--- not carry over (`losses`, those of `result.report`), with the rest of
--- `result`.
function M.said(result: Result, text: string): Result
  result.said = text
  if result.report and not result.report:empty() then
    result.losses = result.report:losses()
  end
  return result
end

--- The words of a command line as options: `embed=false` typed on a
--- command line is a word, and so the boolean false.
local function words(args: {string | integer: formats.Arg}): Options
  local out: {string: formats.Arg} = {}
  for k, v in pairs(args or {}) do
    if k is string then
      if v == "false" then
        v = false
      elseif v == "true" then
        v = true
      end
      out[k] = v
    end
  end
  -- The words are the user's: each format reads the fields it knows.
  return out as Options
end

--- Register a format whose module (`spec.module`) has `import(path,
--- opts)` and `export(path, opts)` that return `{ report, ... }`: `import`
--- says how many parts, clips and plugins came in, `export` that the file
--- was written. `opts.merge` and `opts.args` are as `paw.formats` gives them.
function M.register(spec: M.Spec): string
  local function module(): M.Module
    return (require as function(string): M.Module)(spec.module)
  end
  local f: formats.Format = {
    name = spec.name,
    desc = spec.desc,
    extensions = spec.extensions,
    project = spec.project,
    detect = spec.detect,
  }
  if spec.import ~= false then
    f.import = function(path: string, opts: formats.Options): formats.Result
      local o = words(opts.args)
      if opts.merge ~= nil then
        o.merge = opts.merge
      end
      local result = module().import(path, o)
      return M.said(
        result,
        string.format(
          "%s %s: %d parts, %d clips, %d plugins",
          opts.merge and "imported" or "opened",
          paw.util.tilde(path),
          #result.parts,
          result.clips,
          result.devices
        )
      ) as formats.Said
    end
  end
  if spec.export ~= false then
    f.export = function(path: string, opts: formats.Options): formats.Result
      local o = words(opts.args)
      o.progress = opts.progress
      return M.said(module().export(path, o), "wrote " .. paw.util.tilde(path)) as formats.Said
    end
  end
  return paw.formats.register(f)
end

return M
