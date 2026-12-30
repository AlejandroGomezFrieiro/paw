-- Exports: the words of `:export` turned into a plan of renders, the plan
-- float, the queue that renders the plan one file at a time, and the
-- message at the end. `paw.render` (paw/render.tl) renders each file. The
-- same grammar writes MIDI files (`.mid`, and `.midi2` for one clip), and
-- `:export project <folder>/` writes what the window shows as a project
-- folder (paw/nest.tl). Another ending, such as `.rpp`, goes to its format
-- (paw/formats.tl).
--
--   paw.export.plan("stems format=flac")               -- the plan: what would be written
--   paw.export.plan("bridge.wav", paw.ex.range("17,32"))
--   paw.export.run(plan)                                -- write it, in the background
--   paw.export.last()                                   -- what the last export wrote
--
-- The grammar is `:[parts] [time] export[!] [preset] [target] [word=value ...]`.
-- The range gives what is heard (parts) and when (time). `each=` makes one
-- render for each group, part, region or clip. The target names the files,
-- with fields such as `{group}`.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local fs = require("paw.fs")
local songmaster = require("paw.songmaster")
local commands = require("paw.commands")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local options = require("paw.options")
local address = require("paw.address")
local qf = require("paw.qf")
local formats = require("paw.formats")
local render = require("paw.render")
local silences = require("paw.silences")
local store = require("paw.store")
local templates = require("paw.templates")
local families = require("paw.kinds")
local util = require("paw.util")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type RegionsModule = require("paw.regions")

local type Range = contracts.CommandRange
local type Args = commands.Args

--- What `channels=` takes: two channels, one, or one when both sides are
--- equal (the kernel's `render::Channels`).
local type Channels = types.RenderChannels

--- What `each=` takes: one render for each of these.
local enum Each
  "group"
  "part"
  "region"
  "clip"
end

--- A preset: a name for a set of export words. `target` names the files,
--- relative to the renders folder; `words` are the other words. A preset
--- with items in its list is a list of exports, each the words of one
--- `:export` as text (`{ "mix format=flac", "stems" }`): one plan, one
--- confirm and one queue for all of them.
local record Preset is {string}
  desc: string
  target: string
  words: {string: string}
end

--- What a preset holds, under `data` in its file
--- (`templates/export/<name>.json` of the template store): the words of
--- `:export` as text (`"stems format=flac"`), a list of such texts, or a
--- table with `target` and `words`.
local type PresetValue = string | Preset

--- Where a preset comes from: a layer of the template store. The nearer
--- layer wins.
local type Source = store.Layer

--- A preset found by its name, and where it comes from. `text` holds a
--- preset that is the words of `:export` as text; `preset` the others.
local record Found
  name: string
  source: Source
  --- Where it comes from, in a word: `project`, `user`, the name of an
  --- extension, or `paw`.
  origin: string
  text: string
  preset: Preset
  --- Why the file of the preset cannot be used, when it cannot. Then `text`
  --- and `preset` are nil. Only `inspect` gives such a preset.
  broken: string
end

--- The gain of a set of files that play at the same time with
--- `normalize=` or `loudness=`: paw renders their mix first, and its gain
--- goes to each file of the set, so the files still add up to the mix.
local record GainSet
  --- The parts of all the files of the set. The files have the same
  --- time, tap and words.
  parts: {integer}
  --- The gain in dB, when the mix is rendered.
  gain: number
end

--- One file of a plan, and what paw renders into it.
local record Render
  --- The file, a full path.
  file: string
  --- The parts that it holds, or nil for the mix.
  parts: {integer}
  --- What it holds, in words: the names of the parts.
  holds: string
  --- Where it starts and ends, in beats of the song. No start: the start
  --- of the song. No end: the end of the last clip.
  from: number
  to: number
  --- When, in words: "song", "bars 17-32", a region's name.
  when: string
  tap: types.RenderTap
  --- `own` when the stem plays without the returns that are files of
  --- their own, or holds one return alone (`returns=own`).
  returns: types.RenderReturns
  channels: Channels
  --- The title of a lossy file of one stem: the name of the stem.
  title: string
  --- True when the file is there and is not in the renders folder.
  replaces: boolean
  --- The words of the file: tail, bits, tags and the others.
  options: render.Options
  --- The set whose mix gives the gain of this file, or nil.
  set: GainSet
end

--- A plan of files to write. `paw.export.run` writes it.
local record Plan
  renders: {Render}
  --- What the plan leaves out, and why: "Gtr 2, muted".
  left_out: {string}
  --- What the user should know: "the master has a compressor: ...".
  notes: {string}
  --- True when the plan is to be shown before paw writes it: more than one
  --- file, or a file outside the renders folder that is there.
  confirm: boolean
  --- True with `wait=true`: render in the foreground.
  wait: boolean
  --- The `:export!` line that `y` runs, for a file that paw writes with
  --- no render (a MIDI file, a file of another program). Nil for sound.
  again: string
end

--- A file that an export could not write, and why.
local record Failure
  file: string
  error: string
end

--- What the last export did: `paw.export.last()`.
local record Last
  plan: Plan
  --- How many files it was to write.
  total: integer
  --- What each file came to, in the order of the plan.
  results: {types.RenderResult}
  failed: {Failure}
  cancelled: boolean
  --- The message that paw gave at the end.
  message: string
end

local record M
  type Plan = Plan
  type Render = Render
  type Preset = Preset
  type PresetValue = PresetValue
  type Found = Found
  type Source = Source
  type Last = Last
  type Channels = Channels
  type Each = Each
  --- The words that `:export` takes, for its completion: `{ key, values, what }`.
  words: {{string | {string}}}
  is_dynamics: function(device: types.Device): boolean
  find: function(name: string, after?: Source): Found
  preset_names: function(): {string}
  plan_args: function(args: commands.Args, range?: contracts.CommandRange): Plan
  plan: function(words?: string, range?: contracts.CommandRange): Plan
  run: function(plan: Plan)
  cancel: function(): boolean
  last: function(): Last
  running: function(): boolean
  lines: function(plan: Plan): {string}
  confirm: function(plan: Plan)
  again: function(): boolean
  pick: function(range?: string)
end

--- paw's own presets, the bundled layer of the store: mix, review,
--- stems, parts, regions and project.
local BUILTIN: {string: Preset} = {
  mix = {desc = "the song, through the master", target = "{project}.wav", words = {}},
  review = {
    desc = "an MP3 to listen to or send",
    target = "{project}.mp3",
    words = {format = "mp3", quality = "high", loudness = "-14"},
  },
  stems = {
    desc = "one file for each group, before the master",
    target = "stems/{group}.wav",
    words = {each = "group", tap = "groups", channels = "auto"},
  },
  parts = {
    desc = "one file for each part, for a mixing engineer",
    target = "parts/{part}.wav",
    words = {each = "part", tap = "post", channels = "auto"},
  },
  regions = {desc = "one file for each region", target = "regions/{n} {region}.wav", words = {each = "region"}},
  project = {
    desc = "what the window shows, as a project folder",
    target = "{project}-export/",
    words = {format = "project"},
  },
}

families.core("template", "export")
templates.define("export", {title = "export preset", ending = "json"} as contracts.TemplateKind<PresetValue>)

--- The text of the file of a preset: its value under `data`, in paw's
--- form of a template.
local function preset_file(name: string, value: PresetValue): string
  return templates.encode("export", name, value as templates.Data)
end

for name, preset in pairs(BUILTIN) do
  store.provide("export", name .. ".json", preset_file(name, preset))
end

M.words = {
  {"each=", {"group", "part", "region", "clip", "region,group"}, "one file for each"},
  {"tap=", {"master", "groups", "post", "pre"}, "where in the sound the render listens"},
  {"returns=", {"in", "own"}, "own: a file for each return, and the other files without them"},
  {"channels=", {"stereo", "mono", "auto"}, "auto: mono when both sides are equal"},
  {"in=", {"loop"}, "the loop, or a region by name"},
  {"format=", {"wav", "flac", "mp3", "ogg", "opus", "project"}, "the format, when the target has no ending"},
  {"tail=", {"0", "1", "2", "4"}, "seconds after the end"},
  {"settle=", {"5", "30", "60"}, "seconds to wait for a plugin that is still busy"},
  {"missing=", {"stop", "skip"}, "skip: export without a plugin that does not load or a sound that is not ready"},
  {"rate=", {"44100", "48000", "96000"}, "sample rate"},
  {"bits=", {"16", "24", "32"}, "sample size; 32 is float"},
  {"dither=", {"true"}, "dither at 16 or 24 bits"},
  {"marks=", {"true", "false"}, "cue points in a WAV; false: no chapters in the other formats"},
  {"quality=", {"low", "medium", "high", "best"}, "of an MP3, Ogg or Opus file"},
  {"bitrate=", {"128", "192", "256", "320"}, "kbit/s of an MP3, Ogg or Opus file"},
  {"normalize=", {"-1", "-0.3"}, "peak level in dB"},
  {"loudness=", {"-14", "-16", "-23"}, "integrated loudness in LUFS"},
  {"level=", {"1", "2", "leaves"}, "with each=region: the regions of a level"},
  {"wait=", {"true"}, "export in the foreground"},
  {"notes=", {"played", "source"}, "of a MIDI file: what plays, or the notes as kept"},
}

-- The kinds of the built-in devices that change their level by the level that they hear.
local DYNAMICS: {string: boolean} = {compressor = true, limiter = true, gate = true}

--- True for a device that changes its level by the level that it hears: a
--- compressor, a limiter or a gate, built in or a plugin with such a name.
--- Such a device on a group or on the master that several files of an
--- export pass makes each file louder than its share of the mix. Replace
--- it to name other devices.
function M.is_dynamics(device: types.Device): boolean
  if DYNAMICS[device.kind] then
    return true
  end
  local name = ((device.plugin and device.plugin.name) or device.name or ""):lower()
  return name:find("compress", 1, true) ~= nil
    or name:find("limit", 1, true) ~= nil
    or name:find("gate", 1, true) ~= nil
    or name:find("dynamic", 1, true) ~= nil
end

-- The words ----------------------------------------------------------------------------

--- Each word that `:export` knows, by its name.
local KNOWN: {string: boolean} = {}
for _, w in ipairs(M.words) do
  KNOWN[(w[1] as string):sub(1, -2)] = true
end
for _, tag in ipairs(render.tag_names) do
  KNOWN[tag] = true
end

-- The values of `tap=`.
local TAPS: {string: boolean} = {pre = true, post = true, groups = true, master = true}

--- The formats paw writes sound in, by their endings.
local function sound_endings(): {string: boolean}
  local out: {string: boolean} = {}
  for _, f in ipairs(api.render_formats()) do
    for _, e in ipairs(f.extensions) do
      out[e] = true
    end
  end
  return out
end

--- A word of the command line as text, or nil.
local function text_of(v: commands.Arg): string
  if v == nil then
    return nil
  end
  return tostring(v)
end

--- The ending of a file name, in lower case, or nil.
local function ending(name: string): string
  local e = name:match("%.([%w]+)$")
  return e and e:lower()
end

--- True when a word is the target of another format than sound (a MIDI
--- file, a project of another program): `paw.formats` writes it.
local function other_format(word: string): boolean
  local e = ending(word)
  return e ~= nil and not sound_endings()[e] and paw.formats.for_path(word, "export") ~= nil
end

--- The kinds of MIDI file that `:export` writes, by the ending of the
--- target: a Standard MIDI file, or a MIDI 2 clip file as the project
--- keeps a clip.
local enum MidiKind
  "smf"
  "midi2"
end

--- The kind of MIDI file that a target names, or nil.
local function midi_kind(word: string): MidiKind
  local e = word and ending(word)
  if e == "midi2" then
    return "midi2"
  end
  for _, x in ipairs(paw.midifile.extensions) do
    if e == x then
      return "smf"
    end
  end
  return nil
end

--- What a line of `:export` writes: sound files, MIDI files, a project
--- folder, or a file of another program.
local enum Kind
  "sound"
  "midi"
  "project"
  "other"
end

--- Each kind of export in words, for a message.
local KIND_WORDS: {Kind: string} = {
  sound = "sound files",
  midi = "MIDI",
  project = "a project folder",
  other = "a file of another program",
}

--- The target that the words of `:export` name, after `expand`: the word
--- after a preset or `clip`, else the first word. Nil when there is none.
local function typed_target(args: Args, found: Found): string
  local first = text_of(args[1])
  if (found and found.preset) or first == "clip" then
    return text_of(args[2])
  end
  return first
end

--- What the words of `:export` write, after `expand`: `format=project`
--- writes a project folder, else the ending of the target says it.
local function kind_of(args: Args, found: Found): Kind
  local preset = found and found.preset
  local format = args["format"] ~= nil and tostring(args["format"]) or (preset and preset.words and preset.words.format)
  if format == "project" then
    return "project"
  end
  local target = typed_target(args, found) or (preset and preset.target)
  if target and midi_kind(target) then
    return "midi"
  elseif target and other_format(target) then
    return "other"
  end
  return "sound"
end

--- The words of a command as text again: `stems format=flac`. A word with
--- a space in it is in quotes.
local function unparse(args: Args): string
  local function quoted(v: commands.Arg): string
    local text = tostring(v)
    return text:find("%s") and ('"' .. text .. '"') or text
  end
  local out: {string} = {}
  for _, v in ipairs(args) do
    out[#out + 1] = quoted(v)
  end
  local keys: {string} = {}
  for k in pairs(args as {string | integer: commands.Arg}) do
    if k is string then
      keys[#keys + 1] = k
    end
  end
  table.sort(keys)
  for _, k in ipairs(keys) do
    out[#out + 1] = k .. "=" .. quoted(args[k])
  end
  return table.concat(out, " ")
end

-- The parts ---------------------------------------------------------------------------

--- The name of a part.
local function name_of(id: integer): string
  return api.part_get(id).name
end

--- True when a part or a part inside it has clips.
local function sounds(id: integer): boolean
  if #api.clip_list(id) > 0 then
    return true
  end
  for _, member in ipairs(paw.groups.members(id)) do
    if sounds(member) then
      return true
    end
  end
  return false
end

--- The part that the output of `id` goes into in place of its group: nil
--- for a part that plays into its group, or into the master.
local function plays_into(id: integer): integer
  local out = api.part_get(id).output
  if out == nil or out == paw.groups.of(id) or songmaster.is(out) then
    return nil
  end
  return out
end

--- True when the sound of the part `id` cannot reach a file of `tap`: the
--- group or the part that it plays into, at any depth, is muted.
local function muted_on_the_way(id: integer, tap: types.RenderTap): boolean
  if tap == "pre" or tap == "post" then
    return false
  end
  local seen: {integer: boolean} = {}
  local at = plays_into(id) or paw.groups.of(id)
  while at and not seen[at] do
    seen[at] = true
    if api.part_get(at).mute then
      return true
    end
    at = plays_into(at) or paw.groups.of(at)
  end
  return false
end

--- The names of the parts with clips that a render of `id` at `tap` holds:
--- the part, or the parts inside the group that no mute keeps out.
local function holds_of(id: integer, tap: types.RenderTap): {string}
  if not paw.groups.is_group(id) then
    return {name_of(id)}
  end
  local out: {string} = {}
  for _, other in ipairs(api.part_list()) do
    if
      other ~= id
      and paw.scope.contains(other, id)
      and #api.clip_list(other) > 0
      and not api.part_get(other).mute
      and not muted_on_the_way(other, tap)
    then
      out[#out + 1] = name_of(other)
    end
  end
  return out
end

--- True when a group in `set` holds the part `id`.
local function inside(id: integer, set: {integer: boolean}): boolean
  local parent = paw.groups.of(id)
  while parent do
    if set[parent] then
      return true
    end
    parent = paw.groups.of(parent)
  end
  return false
end

--- The parts of a range without those that a group of the range holds:
--- `t/Drums/` names the group Drums and the part Drums 2 inside it, and
--- renders the group.
local function outermost(ids: {integer}): {integer}
  local set: {integer: boolean} = {}
  for _, id in ipairs(ids) do
    set[id] = true
  end
  local out: {integer} = {}
  for _, id in ipairs(ids) do
    if not inside(id, set) then
      out[#out + 1] = id
    end
  end
  return out
end

--- The parts that send to the part `id`.
local function senders_of(id: integer): {integer}
  local out: {integer} = {}
  for _, other in ipairs(api.part_list()) do
    for _, s in ipairs(api.part_get(other).sends or {}) do
      if s.target == id then
        out[#out + 1] = other
        break
      end
    end
  end
  return out
end

--- True when a part with clips plays into the part `id` through its
--- output, at any depth.
local function fed_with_clips(id: integer): boolean
  for _, other in ipairs(api.part_list()) do
    if api.part_get(other).output == id and (#api.clip_list(other) > 0 or fed_with_clips(other)) then
      return true
    end
  end
  return false
end

--- True for a return: a part that a send reaches, with no clips in it or
--- in a part that plays into it. The kernel's `returns=own` takes the
--- same parts.
local function is_return(id: integer): boolean
  return #api.clip_list(id) == 0 and #senders_of(id) > 0 and not fed_with_clips(id)
end

--- A unit that a render holds: a part, or a group with its parts. `holds`
--- names what a return holds: the parts that send to it.
local record Unit
  id: integer
  name: string
  holds: {string}
  --- The parts that the render solos: the part and the parts of the top
  --- level that play into it. Nil for the part alone.
  parts: {integer}
end

--- The units of the returns of `ids`, for `returns=own`. Muted returns are
--- left out and named in `left_out`.
local function return_units(ids: {integer}, left_out: {string}): {Unit}
  local out: {Unit} = {}
  for _, id in ipairs(ids) do
    if is_return(id) then
      if api.part_get(id).mute then
        left_out[#left_out + 1] = name_of(id) .. ", muted"
      else
        local senders: {string} = {}
        for _, from in ipairs(senders_of(id)) do
          senders[#senders + 1] = name_of(from)
        end
        out[#out + 1] = {
          id = id, name = name_of(id), holds = {name_of(id) .. " (from " .. table.concat(senders, ", ") .. ")"}
        }
      end
    end
  end
  return out
end

--- Whether part `id` plays a frozen file that is stale: what it froze
--- changed since.
local function stale_freeze(id: integer): boolean
  if api.freeze_played(id) ~= "frozen" then
    return false
  end
  local state = api.freeze_state(id, nil)
  return state ~= nil and state.key ~= nil and #state.changed > 0
end

--- The loss of a part that plays a stale frozen file.
local function stale_loss(id: integer, level: formats.LossLevel): formats.Loss
  return {
    level = level,
    group = "frozen parts",
    what = name_of(id) .. " is frozen and its file is stale",
    why = ":freeze renders it again, :unfreeze plays the clips",
    part = id,
  }
end

--- The parts of the range, with the parts inside each group of it that
--- are not groups.
local function inner_parts(given: {integer}): {integer}
  local ids: {integer} = {}
  for _, id in ipairs(given) do
    if paw.groups.is_group(id) then
      for _, other in ipairs(api.part_list()) do
        if paw.scope.contains(other, id) and other ~= id and not paw.groups.is_group(other) then
          ids[#ids + 1] = other
        end
      end
    else
      ids[#ids + 1] = id
    end
  end
  return ids
end

--- The part of the top level of `scope` that holds `id`, or nil when `id`
--- is outside the scope.
local function top_of(id: integer, scope: integer): integer
  local at = id
  while at do
    local parent = paw.groups.of(at)
    if parent == scope then
      return at
    end
    at = parent
  end
  return nil
end

--- The part of the top level of `scope` whose file holds the sound of the
--- part `id` of the top level: `id` itself, or the part that its output
--- reaches, at any depth.
local function home_of(id: integer, scope: integer): integer
  local at = id
  local seen: {integer: boolean} = {[id] = true}
  while true do
    local into = plays_into(at)
    local top = into and top_of(into, scope)
    if not top or seen[top] then
      return at
    end
    seen[top] = true
    at = top
  end
end

--- The parts of the top level of `scope` that make a file each, and for
--- each of them the parts of the top level that play into it.
local function top_level(scope: integer): {integer}, {integer: {integer}}
  local ids: {integer} = {}
  local joined: {integer: {integer}} = {}
  for _, id in ipairs(paw.scope.parts()) do
    if paw.groups.of(id) == scope then
      local home = home_of(id, scope)
      if home == id then
        ids[#ids + 1] = id
      else
        joined[home] = joined[home] or {}
        table.insert(joined[home], id)
      end
    end
  end
  return ids, joined
end

--- True when one of `parts` that is not muted sounds.
local function any_sounds(parts: {integer}): boolean
  for i, id in ipairs(parts) do
    if sounds(id) and (i == 1 or not api.part_get(id).mute) then
      return true
    end
  end
  return false
end

--- The units of the range or of the scope, for `each=group` or `each=part`.
--- Muted parts and VCAs are left out, the muted ones named in `left_out`.
--- With `own_returns`, each return is a unit of its own after the others.
local function units(kind: Each, given: {integer}, left_out: {string}, own_returns: boolean): {Unit}
  local ids: {integer} = {}
  local joined: {integer: {integer}} = {}
  if given then
    ids = kind == "part" and inner_parts(given) or given
  elseif kind == "part" then
    for _, id in ipairs(paw.scope.parts()) do
      if not paw.groups.is_group(id) or #api.clip_list(id) > 0 then
        ids[#ids + 1] = id
      end
    end
  else
    ids, joined = top_level(paw.scope.group())
  end
  local out: {Unit} = {}
  for _, id in ipairs(ids) do
    local parts = {id}
    for _, other in ipairs(joined[id] or {}) do
      parts[#parts + 1] = other
    end
    if paw.vca.is_vca(id) or not any_sounds(parts) then
      -- A VCA and a part with nothing to play make no file.
    elseif api.part_get(id).mute then
      left_out[#left_out + 1] = name_of(id) .. ", muted"
      for i = 2, #parts do
        left_out[#left_out + 1] = name_of(parts[i]) .. ", plays into " .. name_of(id)
      end
    else
      out[#out + 1] = {id = id, name = name_of(id), parts = #parts > 1 and parts or nil}
    end
  end
  if own_returns then
    for _, u in ipairs(return_units(given and inner_parts(given) or paw.scope.parts(), left_out)) do
      out[#out + 1] = u
    end
  end
  return out
end

-- The time -----------------------------------------------------------------------------

--- A stretch of time of a render, in beats of the song, with its name.
local record Span
  from: number
  to: number
  when: string
  --- The fields of the name that the stretch gives: `{region}`.
  region: string
end

--- The words for a range of bars: "bars 17-32", "bar 5".
local function bars_text(r: Range): string
  local b = r.bars
  if not b then
    return "the selection"
  end
  if b[1] == b[2] then
    return "bar " .. b[1]
  end
  return string.format("bars %d-%d", b[1], b[2])
end

--- The path of a region by its node: "Chorus 2 - Verse A".
local function region_path(node: RegionsModule.Node): string
  local parts: {string} = {}
  while node do
    table.insert(parts, 1, paw.regions.label(node.region))
    node = node.parent
  end
  return table.concat(parts, " - ")
end

--- When the plan plays: the Ex range, or `in=`, or the song.
local function span_of(range: Range, word: string): Span
  local timed = range and range.from and not range.whole
  if word and timed then
    error("in= and a range of time say the same: give one", 0)
  end
  if timed then
    return {from = paw.time.song_beat(range.from), to = paw.time.song_beat(range.to), when = bars_text(range)}
  end
  if word and word ~= "song" then
    local resolve = render.ranges[word]
    if not resolve then
      error(string.format("in=%s: no loop or region of that name", word), 0)
    end
    local from, to = resolve()
    if not from then
      error(to as string, 0)
    end
    local region = paw.regions.find(word)
    return {
      from = from,
      to = to as number,
      when = word,
      region = region and paw.regions.label(region) or word,
    }
  end
  return {when = "song"}
end

--- The same stretch in beats of the time of the window: a MIDI file
--- counts from there.
local function in_window(span: Span): Span
  return {
    from = span.from and paw.time.local_beat(span.from),
    to = span.to and paw.time.local_beat(span.to),
    when = span.when,
    region = span.region,
  }
end

--- The regions to render one by one, inside the span when it has an end.
local function region_spans(level: string, span: Span): {Span}
  local depth = level and math.tointeger(tonumber(level))
  if level and level ~= "leaves" and not (depth and depth >= 1) then
    error("level= is a level from 1, or leaves", 0)
  end
  local out: {Span} = {}
  for _, node in ipairs(paw.regions.walk()) do
    local r = node.region
    local start, finish = r.beat, r.beat + r.length
    local at_level = not level or node.depth == depth or (level == "leaves" and #node.children == 0)
    local overlaps = not span.to or (finish > (span.from or 0) and start < span.to)
    if at_level and overlaps then
      local path = region_path(node)
      out[#out + 1] = {from = start, to = finish, when = path, region = path}
    end
  end
  if #out == 0 then
    error(
      level and "there are no regions at that level" or "there are no regions to export: `:region name` makes one", 0
    )
  end
  return out
end

-- The names ----------------------------------------------------------------------------

--- The fields of a file name, and what each holds for one render.
local FIELDS: {string: boolean} = {
  project = true,
  part = true,
  group = true,
  parts = true,
  region = true,
  n = true,
  date = true,
}

--- The fields that tell the files of one kind of `each=` apart.
local NAMED: {Each: {string}} = {
  group = {"{group}", "{part}"},
  part = {"{part}", "{group}"},
  region = {"{region}"},
  clip = {"{n}"},
}

--- True when a target names the files of one kind of `each=` apart.
local function names_kind(target: string, kind: Each): boolean
  for _, field in ipairs(NAMED[kind]) do
    if target:find(field, 1, true) then
      return true
    end
  end
  return false
end

--- The field that `each=` adds to a target that has none.
local ADDED: {Each: string} = {group = "{group}", part = "{part}", region = "{n} {region}", clip = "{part} {n}"}

--- A name that is safe in a file name: no folder separator and no control
--- character.
local function safe(text: string): string
  return (text:gsub("[/\\%c]", "_"))
end

--- The name of the project, or "render" before it has one.
local function project_name(): string
  local name = api.project_get().name
  return (name and name ~= "") and name or "render"
end

--- The target with its fields filled in.
local function fill(target: string, values: {string: string}): string
  return (
    target:gsub(
      "{(%w+)}",
      function(field: string): string
        if not FIELDS[field] then
          error(
            string.format(
              "{%s}: not a field of a name; use {project} {part} {group} {parts} {region} {n} {date}", field
            ),
            0
          )
        end
        return safe(values[field] or "")
      end
    )
  )
end

--- True when `path` is in the renders folder, which paw owns.
local function in_renders(path: string): boolean
  local dir = render.renders_dir()
  return dir ~= nil and path:sub(1, #dir + 1) == dir .. "/"
end

--- Where a target goes: a name that the user typed without a folder, and
--- each name of a preset, go into the renders folder; a path with a folder
--- goes there.
local function place(target: string, typed: boolean): string
  if typed and (target:find("/", 1, true) or target:sub(1, 1) == "~") then
    return paw.files.path(target)
  end
  local dir = render.renders_dir()
  if not dir then
    return paw.files.path(target)
  end
  return dir .. "/" .. target
end

-- The plan -----------------------------------------------------------------------------

--- An item of `each=`: a render's parts, or its time, and the fields of
--- its name.
local record Item
  unit: Unit
  span: Span
end

--- The items of one kind of `each=`.
local function items_of(
  kind: Each, given: {integer}, span: Span, level: string, left_out: {string}, own_returns: boolean
): {Item}
  local out: {Item} = {}
  if kind == "group" or kind == "part" then
    for _, u in ipairs(units(kind, given, left_out, own_returns)) do
      out[#out + 1] = {unit = u}
    end
  elseif kind == "region" then
    for _, s in ipairs(region_spans(level, span)) do
      out[#out + 1] = {span = s}
    end
  else
    -- Each clip of the parts, inside the span, plays alone on its part.
    local parts = given or paw.scope.parts()
    for _, id in ipairs(parts) do
      for _, c in ipairs(api.clip_list(id)) do
        local from, to = paw.time.song_beat(c.start), paw.time.song_beat(c.start + c.length)
        local inside_span = not span.to or (to > (span.from or 0) and from < span.to)
        if inside_span and not c.muted then
          out[#out + 1] = {
            unit = {id = id, name = name_of(id)},
            span = {from = from, to = to, when = c.name ~= "" and c.name or "clip " .. c.id},
          }
        end
      end
    end
  end
  return out
end

--- The words of `each=`, in order: `each=region,group`.
local function each_list(word: string): {Each}
  if not word then
    return {}
  end
  local out: {Each} = {}
  for part in word:gmatch("[^,%s]+") do
    if not ADDED[part as Each] then
      error(string.format("each=%s: use group, part, region or clip, or two joined: each=region,group", part), 0)
    end
    out[#out + 1] = part as Each
  end
  if #out > 2 then
    error("each= joins two at most: each=region,group", 0)
  end
  return out
end

--- The devices of a part that change the level by the level they hear, by name.
local function dynamics_of(id: integer): {string}
  local out: {string} = {}
  for _, d in ipairs(api.part_get(id).devices or {}) do
    local device = api.device_get(d)
    if device and not device.bypass and M.is_dynamics(device) then
      out[#out + 1] = device.name or device.kind
    end
  end
  return out
end

--- A note for each group or master that several renders of the plan pass
--- and that has a compressor or the like on it: there, the stems differ
--- from the mix.
local function dynamics_notes(renders: {Render}): {string}
  local passes: {integer: integer} = {}
  local order: {integer} = {}
  local function pass(id: integer)
    if not passes[id] then
      order[#order + 1] = id
    end
    passes[id] = (passes[id] or 0) + 1
  end
  for _, r in ipairs(renders) do
    if r.parts and (r.tap == "groups" or r.tap == "master") then
      local seen: {integer: boolean} = {}
      for _, id in ipairs(r.parts) do
        local parent = paw.groups.of(id)
        while parent do
          if not seen[parent] then
            seen[parent] = true
            pass(parent)
          end
          parent = paw.groups.of(parent)
        end
      end
      if r.tap == "master" then
        pass(songmaster.id())
      end
    end
  end
  local notes: {string} = {}
  for _, id in ipairs(order) do
    local found = passes[id] > 1 and dynamics_of(id) or {}
    if #found > 0 then
      local where = songmaster.is(id) and "the master" or name_of(id)
      notes[#notes + 1] = string.format(
        "%s has %s: it hears each file alone, so each file is louder than its share of the mix%s",
        where,
        table.concat(found, ", "),
        songmaster.is(id) and "; tap=groups takes each file before the master" or ""
      )
    end
  end
  return notes
end

--- The parts that play in the files of `renders`: the parts of each, all
--- that is in their groups, and what the tap lets them pass, such as a
--- group, a return or the master.
local function played_in(renders: {Render}): {integer: boolean}
  local plays: {integer: boolean} = {}
  local function pass(id: integer, tap: types.RenderTap)
    if not id or plays[id] then
      return
    end
    plays[id] = true
    if tap == "pre" or tap == "post" then
      return
    end
    local part = api.part_get(id)
    pass(paw.groups.of(id), tap)
    pass(part.output, tap)
    for _, send in ipairs(part.sends or {}) do
      pass(send.target, tap)
    end
  end
  for _, r in ipairs(renders) do
    for _, id in ipairs(api.part_list()) do
      local given = not r.parts
      for _, part in ipairs(r.parts or {}) do
        given = given or part == id or paw.groups.is_group(part) and paw.scope.contains(id, part)
      end
      if given then
        pass(id, r.tap)
      end
    end
    if r.tap == "master" then
      plays[songmaster.id()] = true
    end
  end
  return plays
end

--- A note that names the plugins that play in the files of a plan of
--- stems, with their parts: a built-in device plays the same in each
--- render, but a plugin can play at random, and then the files differ a
--- little from the mix. The plugins of a part that sounded different in
--- two renders of the same time (`paw.render.sounded_different`) are named apart.
--- Nil with no plugin.
local function plugins_note(renders: {Render}): string
  local plays = played_in(renders)
  local parts_of: {string: {string}} = {}
  local order: {string} = {}
  local random: {string} = {}
  for _, id in ipairs(api.part_list()) do
    local part = api.part_get(id)
    if plays[id] and not part.mute then
      for _, d in ipairs(part.devices or {}) do
        local device = api.device_get(d)
        if device and device.plugin and not device.bypass then
          local name = device.plugin.name or device.name or device.kind
          if not parts_of[name] then
            parts_of[name] = {}
            order[#order + 1] = name
          end
          table.insert(parts_of[name], part.name)
          if render.sounded_different(id, d, device.kind) then
            random[#random + 1] = name .. " (" .. part.name .. ")"
          end
        end
      end
    end
  end
  if #order == 0 then
    return nil
  end
  local each: {string} = {}
  for _, name in ipairs(order) do
    each[#each + 1] = name .. " (" .. table.concat(parts_of[name], ", ") .. ")"
  end
  local played = #random > 0
    and (". These sounded different in two renders of the same time: " .. table.concat(random, ", ")) or ""
  return string.format(
    "plugins in the files: %s%s. A plugin can play at random: then two renders differ a little, and the files add up to the mix only nearly",
    table.concat(each, ", "),
    played
  )
end

-- The presets ---------------------------------------------------------------------------

--- The file of a preset read back: its value, or an error that names
--- the file.
local function preset_value(t: store.Template): PresetValue
  local where = (t.path or ("paw's " .. t.file))
  local ok, data = pcall(templates.read, templates.entry(t)) as (boolean, PresetValue)
  if not ok then
    error(tostring(data), 0)
  end
  if data is string or data is Preset then
    return data
  end
  error(string.format("%s is not a preset: it holds the words of `:export` under \"data\"", where), 0)
end

--- The preset of a name: the one of the nearest layer of the store (the
--- project, the user, an extension, then paw). With `after`, only the
--- layers after that one: a preset of the project named `stems` can say
--- `"stems format=flac"`, and that `stems` is the one under it. Nil when
--- no preset has the name.
function M.find(name: string, after?: Source): Found
  if not name then
    return nil
  end
  local t = store.find("export", name, "json", after)
  if not t then
    return nil
  end
  local value = preset_value(t)
  local found: Found = {name = name, source = t.layer, origin = t.origin}
  if value is string then
    found.text = value
  else
    found.preset = value
  end
  return found
end

--- Like `M.find`, but a file that cannot be used gives a preset with
--- `broken` set, so that a list can show it with the other presets.
local function inspect(name: string, after?: Source): Found
  local ok, found = pcall(M.find, name, after) as (boolean, Found)
  if ok then
    return found
  end
  local t = store.find("export", name, "json", after)
  local message = tostring(found)
  local from, to = message:find(t.path or "", 1, true)
  if from then
    message = message:sub(1, from - 1) .. t.kind .. "/" .. t.file .. message:sub(to + 1)
  end
  return {name = name, source = t.layer, origin = t.origin, broken = message}
end

--- The names of the presets, in order.
function M.preset_names(): {string}
  local seen: {string: boolean} = {}
  local out: {string} = {}
  for _, t in ipairs(store.list("export", "json")) do
    if not seen[t.name] then
      seen[t.name] = true
      out[#out + 1] = t.name
    end
  end
  table.sort(out)
  return out
end

--- True when a preset is a list of exports.
local function is_list(found: Found): boolean
  return found ~= nil and found.preset ~= nil and #found.preset > 0
end

--- The words of `:export` with each preset that is text put in its place,
--- and the preset that is left at their start (a table or a list), or nil.
--- `:export mine out/` with `mine = "stems format=flac"` is `:export stems
--- out/ format=flac`: a target typed after the name takes the place of the
--- preset's target, and a word typed after it wins. `after` holds, for
--- each name put in place, the place of its preset, so that the same name
--- in its words is a preset of a later place.
local function expand(args: Args, after: {string: Source}): Args, Found
  local first = text_of(args[1])
  local found = first and M.find(first, after[first])
  if not (found and found.text) then
    return args, found
  end
  after[found.name] = found.source
  local _, inner = commands.parse("export " .. found.text)
  local out: Args = {}
  for _, words in ipairs({inner, args}) do
    for k, v in pairs(words as {string | integer: commands.Arg}) do
      if k is string then
        out[k] = v
      end
    end
  end
  -- The first word of the preset's words: another preset, `clip`, or a target.
  local head = text_of(inner[1])
  local named = head ~= nil and (head == "clip" or M.find(head, after[head]) ~= nil)
  local positional: {commands.Arg} = {}
  if named then
    positional[1] = inner[1]
  end
  local target = args[2]
  if target == nil then
    target = inner[named and 2 or 1]
  end
  positional[#positional + 1] = target
  -- More words than a target: they stay, for the message of `read_words`.
  for i = (named and 3 or 2), #inner do
    positional[#positional + 1] = inner[i]
  end
  for i = 3, #args do
    positional[#positional + 1] = args[i]
  end
  for i, v in ipairs(positional) do
    out[i] = v
  end
  return expand(out, after)
end

--- The words of `:export`, after `expand`: the preset's, then the words
--- typed, which win. Gives the preset, the target that the user typed,
--- and the words.
local function read_words(args: Args, found: Found): Preset, string, {string: string}
  local preset = found and found.preset
  if args[3] ~= nil then
    error("`" .. tostring(args[3]) .. "`: one target only; words take a value: tail=2", 0)
  end
  -- `./stems` is a path, `stems` the preset.
  if preset == nil and args[2] ~= nil then
    error(
      string.format(
        "`%s`: no preset of that name; the presets are %s", text_of(args[1]), table.concat(M.preset_names(), ", ")
      ),
      0
    )
  end
  local typed = typed_target(args, found)
  local words: {string: string} = {}
  for k, v in pairs(preset and preset.words or {}) do
    words[k] = v
  end
  for k, v in pairs(args as {string | integer: commands.Arg}) do
    if k is string then
      if not KNOWN[k] then
        error(string.format("%s=: not a word of :export; <Tab> after :export lists them", k), 0)
      end
      words[k] = v == true and "true" or tostring(v)
    end
  end
  return preset, typed, words
end

--- The parts of the range without the muted ones, which go into
--- `left_out`; nil with no range.
local function heard(range: Range, left_out: {string}): {integer}
  if not (range and range.parts) then
    return nil
  end
  local given: {integer} = {}
  for _, id in ipairs(outermost(range.parts)) do
    if api.part_get(id).mute then
      left_out[#left_out + 1] = name_of(id) .. ", muted"
    else
      given[#given + 1] = id
    end
  end
  if #given == 0 then
    error(string.format("%s holds only muted parts: nothing to export", range.text or "the range"), 0)
  end
  return given
end

--- The parts of the mix of a window narrowed to the group `scope`, as the
--- window plays it: the soloed parts of the group, or the group. A soloed
--- part outside the group goes into `left_out`: the mix of the group does
--- not play it.
local function heard_in(scope: integer, left_out: {string}): {integer}
  local soloed: {integer} = {}
  local whole = false
  for _, id in ipairs(api.part_list()) do
    if api.part_get(id).solo then
      if id == scope then
        whole = true
      elseif paw.scope.contains(id, scope) then
        soloed[#soloed + 1] = id
      elseif not inside(scope, {[id] = true}) then
        left_out[#left_out + 1] = string.format("%s, soloed outside %s", name_of(id), name_of(scope))
      end
    end
  end
  if whole or #soloed == 0 then
    return {scope}
  end
  return heard({parts = soloed, text = "the solo in " .. name_of(scope)}, left_out)
end

--- True when `each=` makes renders of single parts or groups.
local function per_part(kinds: {Each}): boolean
  for _, kind in ipairs(kinds) do
    if kind ~= "region" then
      return true
    end
  end
  return false
end

--- The items of the plan: one for each item of `each=`, or for each pair
--- of two joined (`each=region,group`), with the number of each in its set.
local function items_and_numbers(
  kinds: {Each}, given: {integer}, span: Span, level: string, left_out: {string}, own_returns: boolean
): {Item}, {integer}
  local items: {Item} = {{}}
  local nth: {integer} = {1}
  for depth, kind in ipairs(kinds) do
    local list = items_of(kind, given, span, level, left_out, own_returns)
    local joined: {Item} = {}
    local numbers: {integer} = {}
    for i, outer in ipairs(items) do
      for k, inner in ipairs(list) do
        joined[#joined + 1] = {unit = inner.unit or outer.unit, span = inner.span or outer.span}
        -- `{n}` counts the items of the first kind.
        numbers[#numbers + 1] = depth == 1 and k or nth[i]
      end
    end
    items, nth = joined, numbers
  end
  if #items == 0 then
    error(
      #left_out > 0 and ("nothing to export: " .. table.concat(left_out, "; "))
        or "nothing to export: no group or part here has clips",
      0
    )
  end
  return items, nth
end

--- The target of the files, with the fields that `each=` needs and its
--- ending: the target typed, the preset's, or the default. Gives the
--- target and its ending.
local function target_of(
  typed: string, preset: Preset, given: {integer}, words: {string: string}, kinds: {Each}
): string, string
  local target = typed or (preset and preset.target) or (given and "{parts}.wav" or "{project}.wav")
  local format = words.format and words.format:lower()
  local endings = sound_endings()
  if format and not endings[format] then
    error("format=" .. format .. ": paw writes sound as wav, flac, mp3, ogg or opus", 0)
  end
  local folder = target:sub(-1) == "/"
  local ext = not folder and ending(target)
  if ext and typed and format and format ~= ext then
    error(string.format("%s and format=%s say two formats: give one", target, format), 0)
  end
  if ext and not endings[ext] then
    -- The kernel names a format that it knows and does not write (AAC).
    local why = api.render_check(target, options.opt.ffmpeg)
    error(why or string.format("%s: paw writes sound as .wav, .flac, .mp3, .ogg or .opus", target), 0)
  end
  -- The ending of a preset's target gives way to format=.
  local stem = ext and target:sub(1, -#ext - 2) or target
  ext = format or ext or "wav"
  -- With each= and a target without its field, paw adds the field.
  local added: {string} = {}
  for _, kind in ipairs(kinds) do
    if not names_kind(stem, kind) then
      added[#added + 1] = ADDED[kind]
    end
  end
  if #added > 0 then
    stem = stem .. ((folder or stem == "") and "" or " ") .. table.concat(added, " - ")
  end
  -- A format that needs an encoder that paw does not have is refused
  -- before anything is rendered.
  local why = api.render_check(project_name() .. "." .. ext, options.opt.ffmpeg)
  if why then
    error(why, 0)
  end
  return stem .. "." .. ext, ext
end

-- The values of a word that is on or off, such as `marks=`.
local ON_OFF: {string: boolean} = {["true"] = true, ["false"] = false}

--- The options of `paw.render` that the words give, the same for each file.
local function file_options(words: {string: string}): render.Options
  local tags: {string: string} = {}
  for _, key in ipairs(render.tag_names) do
    if words[key] and words[key] ~= "true" then
      tags[key] = words[key]
    end
  end
  return {
    tail = tonumber(words.tail) or 2,
    settle = tonumber(words.settle),
    missing = words.missing as types.RenderMissing,
    rate = tonumber(words.rate) as integer,
    bits = tonumber(words.bits) as integer,
    dither = words.dither == "true" or nil,
    marks = ON_OFF[words.marks],
    quality = words.quality,
    bitrate = tonumber(words.bitrate) as integer,
    normalize = tonumber(words.normalize),
    loudness = tonumber(words.loudness),
    tags = next(tags) ~= nil and tags as types.RenderTags or nil,
  }
end

--- The names of parts, joined with `+`.
local function joined_names(ids: {integer}): string
  local names: {string} = {}
  for _, id in ipairs(ids) do
    names[#names + 1] = name_of(id)
  end
  return table.concat(names, "+")
end

--- With `normalize=` or `loudness=`, the files that play at the same time
--- (the stems of one stretch of time) get one gain, from their mix, so
--- that they still add up to it. A file alone keeps its own gain. Gives
--- how many sets there are.
local function gain_sets(renders: {Render}): integer
  local by: {string: {Render}} = {}
  local order: {string} = {}
  for _, r in ipairs(renders) do
    local levels = r.options.normalize ~= nil or r.options.loudness ~= nil
    if r.parts and levels then
      local key = tostring(r.from) .. ":" .. tostring(r.to) .. ":" .. r.tap
      if not by[key] then
        by[key] = {}
        order[#order + 1] = key
      end
      table.insert(by[key], r)
    end
  end
  local sets = 0
  for _, key in ipairs(order) do
    local list = by[key]
    if #list > 1 then
      local set: GainSet = {parts = {}}
      for _, r in ipairs(list) do
        for _, id in ipairs(r.parts) do
          set.parts[#set.parts + 1] = id
        end
        r.set = set
      end
      sets = sets + 1
    end
  end
  return sets
end

--- The note of a plan with sets of one gain: which words set the level.
local function gain_note(words: {string: string}): string
  local given: {string} = {}
  for _, key in ipairs({"normalize", "loudness"}) do
    if words[key] then
      given[#given + 1] = key .. "=" .. words[key]
    end
  end
  return table.concat(given, " and ") .. ": one gain from the mix for the files that play together"
end

--- The plan of sound files of the words of `:export`, after `expand`, and
--- a range.
local function sound_plan(args: Args, found: Found, range: Range): Plan
  local preset, typed, words = read_words(args, found)
  local left_out: {string} = {}
  -- WHAT, WHEN, WHERE in the signal, HOW the file is, HOW MANY files.
  local given = heard(range, left_out)
  local span = span_of(range, words["in"])
  local tap = (words.tap or "master") as types.RenderTap
  if not TAPS[tap] then
    error("tap=" .. tostring(tap) .. ": use pre, post, groups or master", 0)
  end
  local kinds = each_list(words.each)
  local scope = paw.scope.group()
  if not given and scope and not per_part(kinds) then
    given = heard_in(scope, left_out)
  end
  if (tap == "pre" or tap == "post") and not given and not per_part(kinds) then
    error("tap=" .. tap .. " is the sound of parts: give them, as in :t2export tap=" .. tap .. ", or each=part", 0)
  end
  local channels = (words.channels or "stereo") as Channels
  if channels ~= "stereo" and channels ~= "mono" and channels ~= "auto" then
    error("channels=" .. tostring(channels) .. ": use stereo, mono or auto", 0)
  end
  local returns = (words.returns or "in") as types.RenderReturns
  if returns ~= "in" and returns ~= "own" then
    error("returns=" .. tostring(returns) .. ": use in or own", 0)
  end
  if returns == "own" and (tap == "pre" or tap == "post") then
    error("returns=own: tap=" .. tap .. " hears no returns, use tap=groups or tap=master", 0)
  end
  local items, nth = items_and_numbers(kinds, given, span, words.level, left_out, returns == "own")
  local target, ext = target_of(typed, preset, given, words, kinds)
  local options_of_files = file_options(words)

  -- One render for each item, with its file.
  local renders: {Render} = {}
  local used: {string: integer} = {}
  local date = os.date("%Y-%m-%d") as string
  local parts_name = given and joined_names(given) or project_name()
  for i, item in ipairs(items) do
    local parts = item.unit and (item.unit.parts or {item.unit.id}) or given
    local s = item.span or span
    local unit_name = item.unit and item.unit.name or parts_name
    local fields = {
      project = project_name(),
      part = unit_name,
      group = unit_name,
      parts = parts_name,
      region = s.region or s.when,
      n = string.format("%02d", nth[i]),
      date = date,
    }
    local file = place(fill(target, fields), typed ~= nil)
    -- Two files of one name get a number each.
    used[file] = (used[file] or 0) + 1
    if used[file] > 1 then
      file = file:sub(1, -#ext - 2) .. " " .. used[file] .. "." .. ext
    end
    local holds: {string} = item.unit and item.unit.holds or {}
    if not (item.unit and item.unit.holds) then
      for _, id in ipairs(parts or {}) do
        if #parts == 1 or paw.groups.is_group(id) or #api.clip_list(id) > 0 or is_return(id) then
          for _, n in ipairs(holds_of(id, tap)) do
            holds[#holds + 1] = n
          end
        end
      end
    end
    renders[i] = {
      file = file,
      parts = parts,
      holds = parts and table.concat(holds, ", ") or "the mix",
      from = s.from,
      to = s.to,
      when = s.when,
      -- The mix is always heard through the master (tap=groups leaves out its devices).
      tap = (parts or tap == "groups") and tap or "master",
      returns = parts and returns ~= "in" and returns or nil,
      channels = channels,
      title = item.unit and item.unit.name or nil,
      replaces = io.open(file) ~= nil and not in_renders(file),
      options = options_of_files,
    }
  end
  local confirm = #renders > 1
  for _, r in ipairs(renders) do
    confirm = confirm or r.replaces
  end
  local notes = #renders > 1 and dynamics_notes(renders) or {}
  local plugins = #renders > 1 and plugins_note(renders)
  if plugins then
    notes[#notes + 1] = plugins
  end
  if gain_sets(renders) > 0 then
    notes[#notes + 1] = gain_note(words)
  end
  for _, id in ipairs(given and inner_parts(given) or api.part_list()) do
    if stale_freeze(id) then
      notes[#notes + 1] = formats.loss_text(stale_loss(id, "warning"))
    end
  end
  return {renders = renders, left_out = left_out, notes = notes, confirm = confirm, wait = words.wait == "true"}
end

--- One plan of the plans of a list of exports: their files in order, two
--- files of one name with a number each, and what each leaves out and
--- notes, once.
local function joined(plans: {Plan}): Plan
  local out: Plan = {renders = {}, left_out = {}, notes = {}, confirm = false, wait = false}
  local used: {string: integer} = {}
  local seen: {string: boolean} = {}
  for _, plan in ipairs(plans) do
    for _, r in ipairs(plan.renders) do
      used[r.file] = (used[r.file] or 0) + 1
      if used[r.file] > 1 then
        local stem, ext = r.file:match("^(.*)(%.[^./]+)$")
        r.file = (stem or r.file) .. " " .. used[r.file] .. (ext or "")
      end
      out.renders[#out.renders + 1] = r
      out.confirm = out.confirm or r.replaces
    end
    for _, list in ipairs({"left_out", "notes"}) do
      for _, text in ipairs((plan as {string: {string}})[list]) do
        if not seen[text] then
          seen[text] = true
          table.insert((out as {string: {string}})[list], text)
        end
      end
    end
    out.wait = out.wait or plan.wait
  end
  out.confirm = out.confirm or #out.renders > 1
  return out
end

--- The plan of a preset that is a list of exports: one plan of all their
--- files. The words typed after the name go to each export.
local function list_plan(found: Found, args: Args, range: Range): Plan
  if args[2] ~= nil then
    error(string.format("%s is a list of exports: it takes words, not a target", found.name), 0)
  end
  local plans: {Plan} = {}
  for _, line in ipairs(found.preset) do
    if not (line is string) then
      error(
        string.format(
          "%s: each export of a list is the words of :export as text, such as \"stems format=flac\"", found.name
        ),
        0
      )
    end
    local _, item = commands.parse("export " .. line)
    for k, v in pairs(args as {string | integer: commands.Arg}) do
      if k is string then
        item[k] = v
      end
    end
    local words, inner = expand(item, {[found.name] = found.source})
    if is_list(inner) or kind_of(words, inner) ~= "sound" then
      error(string.format("%s: a list of exports holds sound files; `%s` is not one", found.name, line), 0)
    end
    plans[#plans + 1] = sound_plan(words, inner, range)
  end
  return joined(plans)
end

--- The plan of the words of `:export`, as `commands.parse` gives them, and
--- a range. See `M.plan`.
function M.plan_args(args: Args, range?: Range): Plan
  local words, found = expand(args, {})
  if is_list(found) then
    return list_plan(found, words, range)
  end
  local kind = kind_of(words, found)
  if kind ~= "sound" then
    error(string.format("export %s writes %s, which has no plan of files", unparse(args), KIND_WORDS[kind]), 0)
  end
  return sound_plan(words, found, range)
end

--- The plan of an export: the words as typed after `:export`, and the
--- range of parts and time before it (`paw.ex.range("t2,t4 17,32")`, or
--- nil for the song). Gives `{ renders, left_out, notes, confirm }`.
--- Each render has its `file`, `parts` (nil for the mix), `from`, `to`,
--- `when`, `tap` and `channels`. A plan that cannot be is an error with a
--- clear message.
function M.plan(words?: string, range?: Range): Plan
  local _, args = commands.parse("export " .. (words or ""))
  return M.plan_args(args, range)
end

-- The queue ----------------------------------------------------------------------------

--- A file of the queue, with the plan that it comes from. A step that
--- `measures` a set renders the mix of the set for its gain, and paw
--- removes its file after.
local record Step
  plan: Plan
  render: Render
  measures: GainSet
end

--- The export that runs: its first plan, the files of the queue (an export
--- started while it runs adds its own), the one that renders now, and what
--- the renders came to so far. Nil when no export runs.
local record Job
  plan: Plan
  queue: {Step}
  index: integer
  results: {types.RenderResult}
  --- The render of the plan that made each of `results`.
  made: {Render}
  failed: {Failure}
  cancelled: boolean
  --- When the export started, in ms of `api.now()`.
  started: number
end
local job: Job
local last: Last

--- The options of `paw.render` for one render of a plan. A file of a set
--- takes the gain of the mix of the set in place of its own levels.
local function render_options(r: Render): render.Options
  local opts: render.Options = {}
  for k, v in pairs(r.options as {string: util.Data}) do
    (opts as {string: util.Data})[k] = v
  end
  opts.start, opts["end"] = r.from, r.to
  opts.parts, opts.tap, opts.channels, opts.returns = r.parts, r.tap, r.channels, r.returns
  if r.set then
    opts.normalize, opts.loudness, opts.gain = nil, nil, r.set.gain
  end
  -- A lossy file of one stem has its name as its title, unless the words say another.
  local e = ending(r.file)
  if r.title and e ~= "wav" and e ~= "flac" then
    local tags = util.merge({title = r.title} as {string: string}, (opts.tags or {}) as {string: string})
    opts.tags = tags as types.RenderTags
  end
  return opts
end

--- What the status line says while paw renders the mix of a set.
local MEASURING = "the mix, for the gain of its files"

--- The render of the mix of a set, with the time and tap of a file of the
--- set: its parts together, in a WAV file that paw removes when it has
--- the gain. It keeps the words that change the sound (the tail, the rate
--- and the levels), and not those of the file (its format, quality and
--- tags).
local function mix_of(set: GainSet, r: Render): Render
  local o = r.options
  return {
    file = place(".mix for the gain.wav", false),
    parts = set.parts,
    from = r.from,
    to = r.to,
    tap = r.tap,
    channels = "stereo",
    options = {tail = o.tail, rate = o.rate, normalize = o.normalize, loudness = o.loudness, bits = 32},
  }
end

--- The steps of a plan: its files in order, each set of one gain after the
--- render of its mix.
local function steps_of(plan: Plan): {Step}
  local steps: {Step} = {}
  local measured: {GainSet: boolean} = {}
  for _, r in ipairs(plan.renders) do
    if r.set and not measured[r.set] then
      measured[r.set] = true
      steps[#steps + 1] = {plan = plan, render = mix_of(r.set, r), measures = r.set}
    end
    steps[#steps + 1] = {plan = plan, render = r}
  end
  return steps
end

--- Render one file of a plan, in the folder that its name gives, which
--- paw makes when it is not there.
local function write(file: string, opts: render.Options): types.RenderResult
  local made, why = fs.ensure_dir(util.dirname(file))
  if not made then
    error(why, 0)
  end
  return render.render(file, opts)
end

--- "1:42": a length in minutes and seconds.
local function length(seconds: number): string
  local s = math.floor(seconds + 0.5)
  return string.format("%d:%02d", s // 60, s % 60)
end

--- A path as the user sees it: from the folder of the project.
local function shown(path: string): string
  local dir = render.renders_dir()
  local project = dir and (dir:match("^(.*)/renders$") or dir)
  if project and path:sub(1, #project + 1) == project .. "/" then
    return path:sub(#project + 2)
  end
  return path
end

--- Whether `why`, a line of what a render left out, tells of one of the
--- needs of `skipped`: the losses name those already.
local function said_of_skipped(why: string, skipped: {types.SkippedNeed}): boolean
  for _, need in ipairs(skipped or {}) do
    if why:sub(1, #need.what) == need.what then
      return true
    end
  end
  return false
end

--- The level in dB under which a part has no sound in a file.
local SILENT_DB = -100.0

--- The file of `path` as a message of an export of `renders` names it: its
--- name, or its path when another file of the export has that name.
local function file_label(path: string, renders: {Render}): string
  local name = path:match("([^/]+)$") or path
  for _, r in ipairs(renders) do
    if r.file ~= path and r.file:match("([^/]+)$") == name then
      return shown(path)
    end
  end
  return name
end

--- What the files of `results` leave out: each need that a render played
--- without (`missing=skip`), each part that plays clips and has no sound,
--- and each part that the files heard play a stale frozen file.
local function losses_of(results: {types.RenderResult}, renders: {Render}): {formats.Loss}
  local out: {formats.Loss} = {}
  local seen: {string: boolean} = {}
  local told: {string: formats.Loss} = {}
  local files: {formats.Loss: {string}} = {}
  local function about(key: string, path: string, loss: formats.Loss)
    if not told[key] then
      told[key], files[loss] = loss, {}
      out[#out + 1] = loss
    end
    local list = files[told[key]]
    local file = file_label(path, renders)
    if list[#list] ~= file then
      list[#list + 1] = file
    end
  end
  local without: {integer: boolean} = {}
  local function skipped(path: string, need: types.SkippedNeed, lost: string)
    local key = need.what .. "\0" .. need.why
    if need.part and not need.plays then
      without[need.part] = true
    end
    about(
      key,
      path,
      {
        level = "error",
        group = "needs",
        what = need.what,
        why = need.why .. (need.plays and ": the file plays the rest" or ": the file plays without " .. lost),
        part = need.part,
        device = need.device,
        file = need.file,
      }
    )
  end
  for _, r in ipairs(results) do
    for _, p in ipairs(render.skipped_by_providers(r.path)) do
      skipped(r.path, {what = p.what, why = p.why or "it failed", part = p.part}, "that sound")
    end
    for _, need in ipairs(r.skipped or {}) do
      skipped(r.path, need, "it")
    end
  end
  for _, r in ipairs(results) do
    for _, why in ipairs(r.left_out or {}) do
      if not said_of_skipped(why, r.skipped) and not seen[why] then
        seen[why] = true
        out[#out + 1] = {level = "warning", group = "devices", what = shown(r.path), why = why}
      end
    end
  end
  local stale: {integer: boolean} = {}
  for _, r in ipairs(results) do
    for _, p in ipairs(r.parts or {}) do
      if p.heard and (stale[p.id] or stale_freeze(p.id)) then
        stale[p.id] = true
        about("stale " .. p.id, r.path, stale_loss(p.id, p.peak <= SILENT_DB and "error" or "warning"))
      end
    end
  end
  for _, r in ipairs(results) do
    for _, silence in ipairs(silences.of(r.parts)) do
      local id = silence.part
      local key = id .. silence.words .. silence.cause
      if not without[id] and not stale[id] then
        about(
          key,
          r.path,
          {
            level = silence.whole and "error" or "warning",
            group = "silent parts",
            what = name_of(id),
            why = silence.words .. (silence.whole and " in the file" or "") .. silence.cause,
            part = id,
          }
        )
      end
    end
  end
  if #renders > 1 then
    for _, loss in ipairs(out) do
      if files[loss] then
        loss.what = util.listed(files[loss], 2) .. ": " .. loss.what
      end
    end
  end
  return out
end

--- The names of the parts whose sound is in the file `result` of the render
--- `made`, from what the render heard of each part. A group counts when it
--- has clips of its own or plays a frozen file. None for a render of the
--- whole song.
local function parts_in_file(result: types.RenderResult, made: Render): {string}
  if not made.parts then
    return {}
  end
  if made.returns == "own" and #made.parts == 1 and is_return(made.parts[1]) then
    return {name_of(made.parts[1])}
  end
  local sounds_in: {integer: boolean} = {}
  for _, p in ipairs(result.parts or {}) do
    sounds_in[p.id] = p.heard
      and p.peak > SILENT_DB
      and (not paw.groups.is_group(p.id) or p.clips > 0 or api.freeze_played(p.id) == "frozen")
  end
  local out: {string} = {}
  for _, id in ipairs(api.part_list()) do
    if sounds_in[id] and not paw.vca.is_vca(id) and not songmaster.is(id) and not muted_on_the_way(id, made.tap) then
      out[#out + 1] = name_of(id)
    end
  end
  return out
end

--- The files of `results` as the title of their list names them: the
--- file, or the folder of several.
local function shown_files(results: {types.RenderResult}): string
  if #results == 1 then
    return shown(results[1].path)
  end
  local dir = results[1] and shown(results[1].path):match("^(.*)/[^/]+$")
  return string.format("the %d files%s", #results, dir and (" in " .. dir) or "")
end

--- The message at the end of an export: what it wrote, how long, how
--- loud, and the words of what its files leave out (`lost`).
local function summary(done: Last, made: {Render}, all: {Render}, lost: string): string, string
  local results, n = done.results, #done.results
  local peak = 0.0
  local shortest, longest = math.huge, 0.0
  --- The files that clip, by the advice that fits them.
  local advice: {string} = {}
  local clipped: {string: {integer}} = {}
  for i, r in ipairs(results) do
    peak = math.max(peak, r.peak or 0)
    local words = render.clip_words(r, made[i].tap)
    if words ~= "" then
      if not clipped[words] then
        advice[#advice + 1], clipped[words] = words, {}
      end
      table.insert(clipped[words], i)
    end
    shortest, longest = math.min(shortest, r.seconds), math.max(longest, r.seconds)
  end
  local clips = ""
  for _, words in ipairs(advice) do
    local first = clipped[words][1]
    local subject: string
    if #all > 1 then
      local files: {string} = {}
      for _, i in ipairs(clipped[words]) do
        files[#files + 1] = file_label(results[i].path, all)
      end
      subject = util.listed(files, 2) .. (#files == 1 and " clips" or " clip")
    end
    clips = clips .. render.clip_words(results[first], made[first].tap, subject)
  end
  local db = 20 * math.log10(math.max(peak, 1e-6))
  local how: string
  if n == 1 then
    local r = results[1]
    local lufs = done.plan.renders[1].options.loudness and r.loudness and string.format(", %.1f LUFS", r.loudness) or ""
    local names = parts_in_file(r, made[1])
    local holds = #names > 0 and string.format(" with %s: %s", util.amount(#names, "part"), util.listed(names, 4)) or ""
    how = string.format("wrote %s%s (%s%s, peak %+.1f dB)", shown(r.path), holds, length(r.seconds), lufs, db)
  elseif n > 1 then
    local dir = shown(results[1].path):match("^(.*)/[^/]+$") or "."
    for _, r in ipairs(results) do
      if (shown(r.path):match("^(.*)/[^/]+$") or ".") ~= dir then
        dir = nil
        break
      end
    end
    local each = length(shortest) == length(longest) and (length(longest) .. " each")
      or (length(shortest) .. " to " .. length(longest))
    how = string.format("wrote %d files%s (%s, peak %+.1f dB)", n, dir and (" to " .. dir) or "", each, db)
  end
  local level = "info"
  if how and clips ~= "" then
    how, level = how .. clips, "warn"
  end
  if how and lost then
    how, level = how .. "; " .. lost, "warn"
  end
  local parts: {string} = {}
  for _, f in ipairs(done.failed) do
    parts[#parts + 1] = file_label(f.file, all) .. ": " .. f.error
    level = "error"
  end
  if done.cancelled then
    parts[#parts + 1] = string.format("export cancelled; %d of %d files written", n, done.total)
    level = "info"
  elseif #parts > 0 then
    parts[#parts + 1] = string.format("%d file%s written", n, n == 1 and "" or "s")
  end
  -- A failure or a cancel says what happened in place of the files.
  if #parts > 0 then
    return table.concat(parts, "; "), level
  end
  return how or "nothing exported", level
end

--- End the export that runs: say what it wrote, and keep it for `M.last`.
local function finish()
  local done = job
  job, render.batch = nil, nil
  --- The renders of each file of the queue, of each export in it.
  local all: {Render} = {}
  for _, step in ipairs(done.queue) do
    if not step.measures then
      all[#all + 1] = step.render
    end
  end
  local total = #all
  last = {
    plan = done.plan,
    total = total,
    results = done.results,
    failed = done.failed,
    cancelled = done.cancelled,
  }
  local said = not done.cancelled and #done.failed == 0
  local lost = said and formats.report_losses(shown_files(done.results), losses_of(done.results, all)) or nil
  local text, level = summary(last, done.made, all, lost)
  last.message = text
  paw.notify(text, level)
  api.ui_redraw()
end

--- The files that the queue of `j` writes, and the files that it wrote:
--- the mixes that only measure a gain are not counted.
local function files_of(j: Job): integer, integer
  local total, done = 0, 0
  for i, step in ipairs(j.queue) do
    if not step.measures then
      total = total + 1
      if i < j.index then
        done = done + 1
      end
    end
  end
  return total, done
end

--- Say which file of an export of many files starts now, and the time
--- that the export still needs at the speed of the files before it.
local function tell_file(step: Step)
  local total, done = files_of(job)
  if total < 2 or step.measures then
    return
  end
  local elapsed = (api.now() - job.started) / 1000
  local left = ""
  if done > 0 and elapsed >= 1 then
    left = ", about " .. length(elapsed / done * (total - done)) .. " left"
  end
  paw.notify(
    string.format("exporting %d of %d: %s%s · <Esc> asks to stop", done + 1, total, shown(step.render.file), left)
  )
end

--- Start the next render of the export that runs, or end it.
local function start_next()
  if not job then
    return
  end
  if job.cancelled then
    return finish()
  end
  job.index = job.index + 1
  local step = job.queue[job.index]
  if not step then
    return finish()
  end
  local r = step.render
  if r.set and not r.set.gain then
    job.failed[#job.failed + 1] = {file = r.file, error = "no gain: the mix of its set was not rendered"}
    return start_next()
  end
  local total, done = files_of(job)
  render.batch = {index = done + 1, total = total, label = step.measures and MEASURING or nil, file = r.file}
  tell_file(step)
  local opts = render_options(r)
  opts.background, opts.quiet = true, true
  local ok, err = pcall(write, r.file, opts) as (boolean, string)
  if not ok then
    job.failed[#job.failed + 1] = {file = r.file, error = tostring(err)}
    return start_next()
  end
end

--- What a render of the queue came to: the file of a mix gives the gain
--- of its set and goes; the others are results.
local function took(step: Step, info: types.RenderResult)
  if step.measures then
    step.measures.gain = info.gain
    os.remove(info.path)
  else
    job.results[#job.results + 1] = info
    job.made[#job.results] = step.render
  end
end

--- True when the render of `path` is the one of the export that runs.
local function ours(path: string): boolean
  local step = job and job.queue[job.index]
  return step ~= nil and step.render.file == path
end

events.on(
  kernel.render_done,
  function(info: types.RenderResult)
    if ours(info.path) then
      took(job.queue[job.index], info)
      start_next()
    end
  end
)
--- Put the needs that stopped the render of a file in the quickfix list:
--- each device that did not load, at its address, and each sound that
--- was not ready.
local function list_needs(e: kernel.RenderEnd)
  local entries: {qf.Item} = {}
  for _, need in ipairs(e.needs) do
    local where = need.device and address.device(need.device)
      or need.part and address.part(need.part)
      or address.render(need.file or e.path)
    entries[#entries + 1] = {address = where, text = need.what .. ": " .. need.why, level = "error"}
  end
  qf.set(entries, {title = "what " .. shown(e.path) .. " needs", source = "export"})
end

events.on(
  kernel.render_failed,
  function(e: kernel.RenderEnd)
    if ours(e.path) then
      job.failed[#job.failed + 1] = {file = e.path, error = tostring(e.error)}
      if e.needs and #e.needs > 0 then
        list_needs(e)
      end
      start_next()
    end
  end
)
events.on(
  kernel.render_cancelled,
  function(e: kernel.RenderEnd)
    if ours(e.path) then
      job.cancelled = true
      finish()
    end
  end
)

--- Write the files of a plan, one render at a time, on the render thread:
--- the status line shows how far it is, and one message at the end says
--- what it wrote. A plan with `wait` renders in the foreground. When an
--- export runs, the files of this one wait after it.
function M.run(plan: Plan)
  if #plan.renders == 0 then
    error("nothing to export", 0)
  end
  local steps = steps_of(plan)
  if job then
    for _, step in ipairs(steps) do
      job.queue[#job.queue + 1] = step
    end
    if render.batch then
      render.batch.total = files_of(job)
    end
    return
  end
  job = {plan = plan, queue = steps, index = 0, results = {}, made = {}, failed = {}, started = api.now()}
  if not plan.wait then
    if #plan.renders == 1 then
      local without = #plan.left_out > 0 and " without " .. table.concat(plan.left_out, "; ") or ""
      paw.notify("exporting " .. shown(plan.renders[1].file) .. without .. " · <Esc> asks to stop")
    end
    return start_next()
  end
  for i, step in ipairs(steps) do
    local r = step.render
    render.batch = {index = i, total = #steps, label = step.measures and MEASURING or nil, file = r.file}
    local ok, info = pcall(write, r.file, render_options(r)) as (boolean, types.RenderResult)
    if ok then
      took(step, info)
    else
      job.failed[#job.failed + 1] = {file = r.file, error = tostring(info)}
    end
  end
  finish()
end

--- Stop the export that runs, and the files that wait after it. Returns
--- true if an export ran.
function M.cancel(): boolean
  if not job then
    return false
  end
  job.cancelled = true
  -- The kernel says when the render stops; with none running, it ends now.
  if not render.cancel_asked_for() and job then
    finish()
  end
  return true
end

--- The payload of the event `escape`: a listener that ended something sets
--- `cancelled`.
local record Escaped
  cancelled: boolean
end

--- What `<Esc>` can stop, and the question before it.
local record Stop
  --- What it is, for the messages: "the render", "the export" or "the
  --- renders".
  noun: string
  --- Whether `noun` is one thing, and not some.
  one: boolean
  question: string
  --- What `y` does, after the key.
  stops: string
  --- Whether a render that the question is about still runs or waits.
  runs: function(): boolean
  stop: function()
end

--- The export that runs, as `<Esc>` stops it. Nil with none.
local function export_to_stop(): Stop
  if not job or job.cancelled then
    return nil
  end
  local asked = job
  local total, done = files_of(job)
  local one = total < 2
  return {
    noun = "the export",
    one = true,
    question = one and "Stop the export of " .. shown(job.plan.renders[1].file) .. "?"
      or string.format("%d of %d files are written, and they stay. Stop the export?", done, total),
    stops = one and "stops it with no file written" or "stops it",
    runs = function(): boolean return asked == job end,
    stop = M.cancel as function(),
  }
end

--- The renders in the background that are no export, as `<Esc>` stops
--- them: the ones that the user asked for. Nil with none.
local function renders_to_stop(): Stop
  local paths = render.asked_for()
  if job or #paths == 0 then
    return nil
  end
  local first = paths[1]:match("[^/]*$")
  local one = #paths == 1
  local asked: {string: boolean} = {}
  for _, path in ipairs(paths) do
    asked[path] = true
  end
  return {
    noun = one and "the render" or "the renders",
    one = one,
    question = one and "Stop the render of " .. first .. "?"
      or string.format("%d renders run or wait, first %s. Stop them?", #paths, first),
    stops = one and "stops it with no file written" or "stops them",
    runs = function(): boolean
      for _, path in ipairs(render.asked_for()) do
        if asked[path] then
          return true
        end
      end
      return false
    end,
    stop = render.cancel_asked_for as function(),
  }
end

local function last_message(): integer
  local list = paw.ui.messages()
  return #list > 0 and list[#list].serial or 0
end

--- Ask before a render stops: a hand that types `<Esc>` before each
--- command must not lose it. The question shows at once or not at all:
--- after keys typed as fast as `<Esc>:w` it would come back, and take a key
--- that the user meant for the song. A question that did not show, or that
--- such a key closed, says that the render goes on.
local function ask_to_stop(what: Stop)
  local at_once, showed = true, false
  local before = last_message()
  local function goes_on()
    paw.notify(what.noun .. (what.one and " goes" or " go") .. " on: <Esc> asks to stop")
  end
  paw.ui.ask(
    function(): string
      if at_once then
        showed = true
        return what.question
      end
      if showed and what.runs() and last_message() == before then
        goes_on()
      end
      return nil
    end,
    {{key = "y", does = what.stops}, {key = "n", does = what.one and "lets it go on" or "lets them go on"}},
    function(answer: string)
      if not what.runs() then
        paw.notify(what.noun .. " ended already")
      elseif answer == "y" then
        what.stop()
      else
        goes_on()
      end
    end
  )
  at_once = false
  if not showed then
    goes_on()
  end
end

--- `<Esc>` in normal mode while an export or a render in the background
--- runs: ask before it stops. `:export.cancel` stops it at once. While the
--- question shows, `<Esc>` goes to it, so a closed question asks again on
--- the next one.
local escape: events.Event<Escaped> = events.event("escape")
events.on(
  escape,
  function(escaped: Escaped)
    local what = export_to_stop() or renders_to_stop()
    if what and paw.keymap.mode ~= "c" then
      escaped.cancelled = true
      ask_to_stop(what)
    end
  end
)

--- What the last export did: `{ plan, results, failed, cancelled, message }`.
--- `results` holds what `paw.render` gives for each file written. Nil
--- before the first export ends.
function M.last(): Last
  return last
end

--- True while an export runs.
function M.running(): boolean
  return job ~= nil
end

-- The plan float -------------------------------------------------------------------------

local FOOTER = "y or <CR>: export · n or <Esc>: back · j k: scroll · another key closes it"

--- The float that shows a plan before paw writes it.
local record Confirm is contracts.View
  scroll: integer
  lines: {string}
  plan: Plan
  title: string
end
local confirm: Confirm = {modal = true, focusable = true, window = false, scroll = 0, lines = {}}
paw.seats.fields(
  "export.plan",
  confirm as {string: util.Data},
  {"scroll", "lines", "plan", "title"},
  {scroll = 0, lines = {}} as {string: util.Data}
)

function confirm:render(canvas: contracts.Buf, _: contracts.RenderContext)
  local h = canvas.height - 1
  self.scroll = math.tointeger(util.clamp(self.scroll, 0, math.max(0, #self.lines - h)))
  for row = 0, h - 1 do
    local at = row + 1 + self.scroll
    local line = self.lines[at]
    if line then
      -- The heads of the columns, the files, then what is left out and the notes.
      local style = at == 1 and "Dim" or (line:match("^left out") or line:match("^note")) and "Warn" or "Normal"
      canvas:text(1, row, util.fit(line, canvas.width - 2), style)
    end
  end
  canvas:fill(0, canvas.height - 1, canvas.width, 1, " ", "FloatFooter")
  canvas:text(1, canvas.height - 1, FOOTER, "FloatFooter")
end

function confirm:on_key(key: string): boolean
  paw.ui.plan_key(
    key,
    {
      what = self.title,
      apply = function()
        local plan = self.plan
        self.plan, self.lines = nil, {}
        paw.ui.close()
        if plan and plan.again then
          commands.exec(plan.again)
        elseif plan then
          M.run(plan)
        end
      end,
      back = function() self.plan, self.lines = nil, {}; paw.ui.close() end,
      scroll = function(rows: integer) self.scroll = self.scroll + rows end,
    }
  )
  return true
end

paw.ui.view("export.plan", confirm)

local PLAN_WIDTH = 120
local PLAN_TEXT_WIDTH = PLAN_WIDTH - 4
local FILE_MIN_WIDTH = 24

--- `path` cut from its start, with an ellipsis, to fit `width` columns: the
--- end of a path names the file.
local function elide_start(path: string, width: integer): string
  if api.str_width(path) <= width then
    return path
  end
  local chars: {string} = {}
  for ch in path:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    chars[#chars + 1] = ch
  end
  local used, first = 1, #chars + 1
  while first > 1 and used + api.str_width(chars[first - 1]) <= width do
    first = first - 1
    used = used + api.str_width(chars[first])
  end
  return "…" .. table.concat(chars, "", first)
end

--- The lines of a plan, as the float shows them: one for each file, with
--- what it holds, when, where it listens and its channels; then what it
--- leaves out, and the notes.
function M.lines(plan: Plan): {string}
  local rows: {{string}} = {{"file", "holds", "when", "tap", "channels"}}
  for _, r in ipairs(plan.renders) do
    rows[#rows + 1] = {
      shown(r.file) .. (r.replaces and " (replaces it)" or ""),
      r.holds,
      r.when,
      (r.tap or "") as string,
      (r.channels or "") as string,
    }
  end
  local others = 0
  for c = 2, 5 do
    local widest = 0
    for _, row in ipairs(rows) do
      widest = math.max(widest, api.str_width(row[c]))
    end
    others = others + widest + 2
  end
  local file_width = math.max(FILE_MIN_WIDTH, PLAN_TEXT_WIDTH - others)
  for _, row in ipairs(rows) do
    row[1] = elide_start(row[1], file_width)
  end
  -- Each column as wide as its widest text; the last one as it is.
  local widths: {integer} = {}
  for _, row in ipairs(rows) do
    for c = 1, #row - 1 do
      widths[c] = math.max(widths[c] or 0, api.str_width(row[c]))
    end
  end
  local out: {string} = {}
  for _, row in ipairs(rows) do
    local parts: {string} = {}
    for c, text in ipairs(row) do
      parts[c] = c < #row and (text .. string.rep(" ", widths[c] - api.str_width(text))) or text
    end
    out[#out + 1] = table.concat(parts, "  ")
  end
  if #plan.left_out > 0 then
    out[#out + 1] = "left out: " .. table.concat(plan.left_out, "; ")
  end
  for _, note in ipairs(plan.notes) do
    out[#out + 1] = "note: " .. note
  end
  return out
end

--- Show a plan in a float; `y` writes it.
function M.confirm(plan: Plan)
  local lines = M.lines(plan)
  local w = api.str_width(FOOTER) + 4
  for _, line in ipairs(lines) do
    w = math.max(w, api.str_width(line) + 4)
  end
  local n = #plan.renders
  local title = n == 1 and ("Export " .. shown(plan.renders[1].file)) or string.format("Export %d files", n)
  confirm.plan, confirm.lines, confirm.scroll, confirm.title = plan, lines, 0, title
  paw.ui.open(
    "export.plan",
    {
      title = title,
      width = math.min(w, PLAN_WIDTH),
      height = math.min(#lines + 3, 30),
    }
  )
end

--- The `:export!` line of `args` over `range`: what `y` in a plan runs.
local function bang_line(range: Range, args: Args): string
  return (range and range.text or "") .. "export! " .. unparse(args)
end

--- Show the plan of a write of `files` (what each holds is `holds`) that
--- replaces a file outside the renders folder, as a sound file does: `y`
--- runs `line`, the same export with `!`. True when it shows the plan.
local function confirm_replace(files: {string}, holds: string, when: string, line: string): boolean
  local renders: {Render} = {}
  local replaces = false
  for i, file in ipairs(files) do
    local there = io.open(file) ~= nil and not in_renders(file)
    replaces = replaces or there
    renders[i] = {file = file, holds = holds, when = when, replaces = there}
  end
  if replaces then
    M.confirm({renders = renders, left_out = {}, notes = {}, confirm = true, wait = false, again = line})
  end
  return replaces
end

-- MIDI files ---------------------------------------------------------------------------

--- The words that a MIDI file takes. The others are for sound.
local MIDI_WORDS: {string: boolean} = {each = true, ["in"] = true, notes = true}

--- One MIDI file of an export: its path, and the parts or the clips it holds.
local record MidiFile
  file: string
  parts: {integer}
  clips: {integer}
end

--- The parts that a MIDI export reads: those of the range, or those that
--- the window shows, with the parts inside each group, in order.
local function midi_parts(range: Range): {integer}
  local out: {integer} = {}
  local seen: {integer: boolean} = {}
  local function add(id: integer)
    if not seen[id] and not paw.groups.is_group(id) and not paw.vca.is_vca(id) then
      seen[id] = true
      out[#out + 1] = id
    end
  end
  for _, id in ipairs(range and range.parts or paw.scope.parts()) do
    if paw.groups.is_group(id) then
      for _, other in ipairs(api.part_list()) do
        if other ~= id and paw.scope.contains(other, id) then
          add(other)
        end
      end
    end
    add(id)
  end
  return out
end

--- A MIDI clip of a part, by their ids.
local record PartClip
  part: integer
  clip: integer
end

--- The MIDI clips of `parts` that play in the span.
local function midi_clips(parts: {integer}, span: Span): {PartClip}
  local out: {PartClip} = {}
  for _, id in ipairs(parts) do
    for _, c in ipairs(api.clip_list(id)) do
      local inside_span = not span.to or (c.start + c.length > (span.from or 0) and c.start < span.to)
      if c.kind == "midi" and not c.muted and inside_span then
        out[#out + 1] = {part = id, clip = c.id}
      end
    end
  end
  return out
end

--- The MIDI clip at the cursor, by id, or an error.
local function clip_at_cursor(): integer
  local c = paw.cursor.clip()
  local clip = c and api.clip_get(c.id as integer)
  if not clip or clip.kind ~= "midi" then
    error("no MIDI clip at the cursor: put the cursor on one", 0)
  end
  return clip.id
end

--- The words of a MIDI export, which are `each=`, `in=` and `notes=`. A word
--- of sound is refused by name.
local function midi_words(args: Args, target: string): {string: string}
  local words: {string: string} = {}
  for k, v in pairs(args as {string | integer: commands.Arg}) do
    if k is string then
      if not KNOWN[k] then
        error(string.format("%s=: not a word of :export; <Tab> after :export lists them", k), 0)
      end
      if not MIDI_WORDS[k] then
        error(string.format("%s= is for sound; %s is MIDI", k, target), 0)
      end
      words[k] = tostring(v)
    end
  end
  return words
end

--- What the files of a MIDI export hold: one file, or one for each part
--- or clip with `each=`. Gives the files without their paths, and the
--- name of each for `{part}`.
local function midi_items(clip_word: boolean, each: Each, range: Range, span: Span): {MidiFile}, {string}
  local items: {MidiFile} = {}
  local names: {string} = {}
  if clip_word then
    local id = clip_at_cursor()
    return {{clips = {id}}}, {name_of(api.clip_get(id).part)}
  end
  local parts = midi_parts(range)
  local clips = midi_clips(parts, span)
  if each == "clip" then
    for i, c in ipairs(clips) do
      items[i], names[i] = {clips = {c.clip}}, name_of(c.part)
    end
  elseif each == "part" then
    local with_clips: {integer: boolean} = {}
    for _, c in ipairs(clips) do
      with_clips[c.part] = true
    end
    for _, id in ipairs(parts) do
      if with_clips[id] then
        items[#items + 1] = {parts = {id}}
        names[#items] = name_of(id)
      end
    end
  elseif #clips > 0 then
    items[1], names[1] = {parts = parts}, range and range.parts and joined_names(parts) or project_name()
  end
  return items, names
end

--- The files of a MIDI export, with their paths from the target and its
--- fields, and the time that they hold.
local function midi_files(
  target: string, kind: MidiKind, clip_word: boolean, args: Args, range: Range
): {MidiFile}, Span, boolean
  local words = midi_words(args, target)
  if words.notes and words.notes ~= "played" and words.notes ~= "source" then
    error(string.format("notes=%s: a MIDI file takes notes=played or notes=source", words.notes), 0)
  end
  local kinds = each_list(words.each)
  local each = kinds[1]
  if #kinds > 1 or (each and each ~= "part" and each ~= "clip") then
    error(string.format("each=%s: a MIDI file takes each=part or each=clip", words.each), 0)
  end
  if clip_word and (each or range) then
    error("`clip` is the clip at the cursor: for the clips of a range, type :'<,'>export each=clip " .. target, 0)
  end
  local span = in_window(span_of(range, words["in"]))
  local items, names = midi_items(clip_word, each, range, span)
  if #items == 0 then
    error("nothing to export: no part here has a MIDI clip", 0)
  end
  if kind == "midi2" and not items[1].clips then
    error(target .. " holds one clip: `:export clip " .. target .. "`, or each=clip for each clip of a range", 0)
  end
  -- With each= and a target without its field, paw adds the field.
  local ext = ending(target)
  local stem = target:sub(1, -#ext - 2)
  if each and not names_kind(stem, each) then
    stem = stem .. " " .. ADDED[each]
  end
  local date = os.date("%Y-%m-%d") as string
  local used: {string: integer} = {}
  for i, item in ipairs(items) do
    local fields = {
      project = project_name(),
      part = names[i],
      group = names[i],
      parts = names[i],
      region = span.region or span.when,
      n = string.format("%02d", i),
      date = date,
    }
    local file = place(fill(stem, fields) .. "." .. ext, true)
    -- Two files of one name get a number each.
    used[file] = (used[file] or 0) + 1
    if used[file] > 1 then
      file = file:sub(1, -#ext - 2) .. " " .. used[file] .. "." .. ext
    end
    item.file = file
  end
  return items, span, words.notes == "source"
end

--- Write the MIDI 2 clip file `file` of the clip `id`: what it plays, or
--- with `source` its notes as kept. Each modifier that passes its notes
--- through goes into `losses`. Gives the count of notes.
local function midi2_export(file: string, id: integer, source: boolean, losses: {formats.Loss}): integer
  local c = api.clip_get(id)
  local notes, controls: {types.Note}, {types.Control}
  if source then
    notes, controls = api.clip_notes(id), api.clip_controls(id)
  else
    local played = api.clip_played(id)
    notes, controls = played.notes, played.controls
    for _, why in ipairs(played.waits) do
      losses[#losses + 1] = {
        level = "warning",
        group = "Modifiers written without their change",
        what = c.name,
        why = why .. ", written without it",
        part = c.part,
        clip = c.id,
      }
    end
  end
  api.midi2_write(file, {notes = notes, controls = controls, length = c.length})
  return #notes
end

--- Write the MIDI files of the words of `:export`: Standard MIDI files of
--- type 1 with one part for each part, or MIDI 2 clip files. A file
--- outside the renders folder that is there is replaced after the plan
--- or with `!`.
local function midi_export(args: Args, range: Range, bang: boolean, found: Found): commands.Result
  local first = text_of(args[1])
  local clip_word = first == "clip"
  if found and found.preset then
    error(string.format("%s is a preset of sound files; %s is MIDI", first, text_of(args[2])), 0)
  end
  local target = text_of(args[clip_word and 2 or 1])
  local extra = args[clip_word and 3 or 2]
  if extra ~= nil then
    error("`" .. tostring(extra) .. "`: one target only; words take a value: each=part", 0)
  end
  local kind = midi_kind(target)
  local files, span, source = midi_files(target, kind, clip_word, args, range)
  if not bang then
    local paths: {string} = {}
    for i, f in ipairs(files) do
      paths[i] = f.file
    end
    if confirm_replace(
      paths, kind == "midi2" and "MIDI 2 clip" or "MIDI", range and range.text or "song", bang_line(range, args)
    ) then
      return
    end
  end
  local notes = 0
  local losses: {formats.Loss} = {}
  for _, f in ipairs(files) do
    local made, why = fs.ensure_dir(util.dirname(f.file))
    if not made then
      error(why, 0)
    end
    if kind == "midi2" then
      notes = notes + midi2_export(f.file, f.clips[1], source, losses)
    else
      notes = notes + paw.midifile.export(
        f.file, {parts = f.parts, clips = f.clips, from = span.from, to = span.to, source = source}
      )
      for _, loss in ipairs(paw.midifile.last_export.losses) do
        losses[#losses + 1] = loss
      end
    end
  end
  local where = #files == 1 and shown(files[1].file)
    or string.format("%d files in %s", #files, shown(files[1].file:match("^(.*)/[^/]+$") or "."))
  local words = formats.report_losses(#files == 1 and (files[1].file:match("[^/]+$") or files[1].file) or where, losses)
  paw.notify(
    string.format("exported %d note%s to %s%s", notes, notes == 1 and "" or "s", where, words and "; " .. words or ""),
    formats.loss_level(losses)
  )
end

-- Project folders ----------------------------------------------------------------------

--- `:export project <folder>/` (the preset `project`, or `format=project`):
--- what the window shows (the song, a view or a subproject) as a project
--- folder of its own (`paw.nest.write`). With no folder, the preset's
--- target names it, in the renders folder.
local function project_export(args: Args, found: Found, range: Range): commands.Result
  if range then
    error(
      "a range does not go with export project: it writes what the window shows; show a part first, for example with `znar` on a region",
      0
    )
  end
  local preset = found and found.preset
  local folder = text_of(args[preset and 2 or 1])
  for k in pairs(args as {string | integer: commands.Arg}) do
    if (k is string and k ~= "format") or (k is integer and k > (preset and 2 or 1)) then
      error("export project takes a folder only: `:export project ~/lib/Ballad/`", 0)
    end
  end
  if not folder and preset and preset.target then
    folder = place(fill(preset.target, {project = project_name(), date = os.date("%Y-%m-%d") as string}), false)
  end
  if not folder or folder == "" then
    error("export project needs a folder: `:export project ~/lib/Ballad/`", 0)
  end
  paw.notify(paw.nest.write(folder))
end

-- The command ----------------------------------------------------------------------------

--- The last `:export` line, which `<leader>ee` runs again, and its words,
--- which `:export.preset` saves.
local last_line: string
local last_args: Args

--- Run `:export` again as it was last typed. Returns false when there was none.
function M.again(): boolean
  if not last_line then
    return false
  end
  commands.exec(last_line)
  return true
end

local function export(ctx: commands.Context, bang: boolean): commands.Result
  local range = ctx.range
  local args, found = expand(ctx.args, {})
  local kind: Kind = is_list(found) and "sound" or kind_of(args, found)
  if kind == "project" then
    return project_export(args, found, range)
  end
  last_args = ctx.args
  last_line = (range and range.text or "") .. "export" .. (bang and "! " or " ") .. unparse(ctx.args)
  if kind == "midi" then
    return midi_export(args, range, bang, found)
  end
  local first = text_of(args[1])
  if first == "clip" then
    error("`clip` is for MIDI files: `:export clip riff.mid`; for sound files, each=clip", 0)
  end
  -- A file of another program (a project of REAPER): its format writes it.
  if kind == "other" then
    local target = typed_target(args, found)
    if range then
      error(target .. " holds the whole project: a range is for sound and MIDI files", 0)
    end
    local path = paw.files.path(target)
    if not bang and confirm_replace({path}, "the project", "song", bang_line(range, args)) then
      return
    end
    return paw.formats.export(path, {args = args as {string | integer: commands.Arg}}) as commands.Result
  end
  local plan = M.plan_args(ctx.args, range)
  if plan.confirm and not bang then
    return M.confirm(plan)
  end
  M.run(plan)
end

--- Complete the words of `:export`: the presets (`project` is one),
--- `clip` and the files of other programs, a file after `clip` and a
--- folder after `project`, then the words and their values.
local function complete(rest: string): {string}
  local before, word = rest:match("^(.-)(%S*)$")
  local out: {string} = {}
  local key = word:match("^(%w+)=")
  local first = before:match("^(%S+)%s+$")
  if first == "project" then
    local dirs = commands.completers:get("dirs")
    for _, item in ipairs(dirs and dirs(word) or {}) do
      out[#out + 1] = before .. item.text
    end
    return out
  end
  if (before == "" or first == "clip") and not key then
    if before == "" then
      for _, name in ipairs(M.preset_names()) do
        out[#out + 1] = name
      end
      out[#out + 1] = "clip"
    end
    local files = commands.completers:get("exportable")
    for _, item in ipairs(files and files(word) or {}) do
      out[#out + 1] = before .. item.text
    end
  end
  for _, w in ipairs(M.words) do
    local name = w[1] as string
    if key and name == key .. "=" then
      for _, v in ipairs(w[2] as {string}) do
        out[#out + 1] = before .. name .. v
      end
    elseif not key then
      out[#out + 1] = before .. name
    end
  end
  return out
end

for _, bang in ipairs({"", "!"}) do
  commands.define(
    "export" .. bang,
    function(ctx: commands.Context): commands.Result return export(ctx, bang == "!") end,
    {
      desc = bang == ""
        and "Export the song or a part of it to sound files, MIDI files or a file of another program by its ending, or as a project folder: `export`, `export song.flac`, `export stems`, `:17,32export bridge.wav`, `:t/Drums/export drums.wav`, `export song.mid`, `export clip riff.mid`, `export project ~/lib/Ballad/`" or "Export and replace files without the plan first: `export! stems`",
      range = true,
      complete = complete,
    }
  )
end

commands.define(
  "export.cancel",
  function(): commands.Result
    if not M.cancel() and not render.cancel() then
      paw.notify("nothing is being exported")
    end
  end,
  {desc = "Stop the export that runs, and the files that wait after it; it leaves no file of the render that runs"}
)

commands.define(
  "export.tags",
  function(ctx: commands.Context): commands.Result
    local set: {string: string} = {}
    for _, key in ipairs(render.tag_names) do
      if ctx.args[key] ~= nil and ctx.args[key] ~= true then
        set[key] = ctx.args[key] as string
      end
    end
    local tags = render.tags(next(set) ~= nil and set as types.RenderTags or nil) as {string: string}
    local words: {string} = {}
    for _, key in ipairs(render.tag_names) do
      if tags[key] then
        words[#words + 1] = key .. "=" .. tostring(tags[key])
      end
    end
    paw.notify(
      #words > 0 and ("exported files are tagged " .. table.concat(words, ", "))
        or "no tags: set some with `export.tags artist=Me album=First`"
    )
  end,
  {
    desc = "Show or set the tags of the project's exported files: `export.tags artist=Me album=\"First one\" track=3 "
      .. "year=2026 genre=Ambient comment=\"a note\" cover=cover.png`; an empty value takes one out",
  }
)

-- Presets of the project ---------------------------------------------------------------

--- A preset in a few words: its words, its list, or what it is for.
local function describe(found: Found): string
  if found.broken then
    return "BROKEN: " .. found.broken
  elseif found.text then
    return found.text
  elseif is_list(found) then
    local lines: {string} = {}
    for i, line in ipairs(found.preset) do
      lines[i] = tostring(line)
    end
    return table.concat(lines, "; ")
  end
  return found.preset.desc or unparse(found.preset.words as Args)
end

--- True when a text can be the name of a preset: one word of letters,
--- digits, `-` and `_`, so that it is never a file, and not `clip`.
local function preset_name_ok(name: string): boolean
  return name:match("^[%w_%-]+$") ~= nil and name ~= "clip"
end

--- Save the words of the last `:export` as a preset of the project, as
--- one undo step. `replace` replaces a preset of the project of that name.
--- The presets that are text in those words are put in place, so that a
--- preset never names itself.
local function save_preset(name: string, replace: boolean)
  if not preset_name_ok(name) then
    error(string.format("`%s`: the name of a preset is one word of letters, digits, - and _", name), 0)
  end
  if not last_args then
    error("no export yet: `:export.preset " .. name .. "` saves the words of the last :export", 0)
  end
  local mine = store.find("export", name, "json")
  if mine and mine.layer == "project" and not replace then
    error(string.format("the project has a preset %s: `:export.preset! %s` replaces it", name, name), 0)
  end
  local words, found = expand(last_args, {})
  if is_list(found) and found.name == name and found.source == "project" then
    error(string.format("the last export was the preset %s itself: nothing to save", name), 0)
  end
  -- `wait=` is how a script runs an export, not a word of the files.
  local kept: Args = {}
  for k, v in pairs(words as {string | integer: commands.Arg}) do
    if k ~= "wait" then
      (kept as {string | integer: commands.Arg})[k] = v
    end
  end
  local text = unparse(kept)
  store.write("export", name .. ".json", preset_file(name, text))
  local under = inspect(name, "project")
  paw.notify(
    string.format("%s the preset %s in the project: %s", replace and "replaced" or "saved", name, text)
      .. (under and string.format("; it comes before the %s preset %s", under.origin, name) or "")
  )
end

--- The presets in the order that a list shows them: those of the project,
--- then the user's, then those of the extensions, then paw's, each by
--- name. Also gives the width of the longest name.
local function presets_in_order(): {Found}, integer
  local found: {Found} = {}
  local width = 0
  for _, name in ipairs(M.preset_names()) do
    found[#found + 1] = inspect(name)
    width = math.max(width, api.str_width(name))
  end
  local order: {Source: integer} = {}
  for i, layer in ipairs(store.layers) do
    order[layer] = i
  end
  table.sort(
    found,
    function(a: Found, b: Found): boolean
      if a.source ~= b.source then
        return order[a.source] < order[b.source]
      elseif a.origin ~= b.origin then
        return a.origin < b.origin
      end
      return a.name < b.name
    end
  )
  return found, width
end

--- The line of a preset in a list: its name, where it comes from, and its
--- words, and the preset of the same name that it hides.
local function preset_row(f: Found, width: integer): string
  local under = inspect(f.name, f.source)
  return string.format(
    "%s%s  %-8s  %s%s",
    f.name,
    string.rep(" ", width - api.str_width(f.name)),
    f.origin,
    describe(f),
    under and string.format(" (before the %s one)", under.origin) or ""
  )
end

--- The rows that a line takes in a page of `width` columns: the rows after
--- the first are indented by two.
local function rows_of(text: string, width: integer): integer
  local cells = api.str_width(text)
  if cells <= width then
    return 1
  end
  return 1 + math.ceil((cells - width) / (width - 2))
end

--- Show the presets in a float, with where each comes from.
local function show_presets()
  local found, width = presets_in_order()
  local lines: {string | contracts.PageLine} = {
    {text = string.format("%-" .. width .. "s  %-8s  %s", "preset", "from", "words"), style = "Dim"},
  }
  local footer = "The first one found wins: the project, then the user, then the extensions, then paw."
  local widest = api.str_width(footer)
  for _, f in ipairs(found) do
    local row = preset_row(f, width)
    lines[#lines + 1] = row
    widest = math.max(widest, api.str_width(row))
  end
  lines[#lines + 1] = {text = footer, style = "Dim"}
  local box = math.min(math.max(widest, 64) + 4, 120)
  local inner = math.min(box, (api.ui_size())) - 4
  local rows = 0
  for _, line in ipairs(lines) do
    rows = rows + rows_of(line is string and line or line.text, inner)
  end
  paw.ui.page("Export presets", lines, {width = box, height = rows + 2})
end

for _, bang in ipairs({"", "!"}) do
  commands.define(
    "export.preset" .. bang,
    function(ctx: commands.Context): commands.Result
      local name = text_of(ctx.args[1])
      if not name then
        return show_presets()
      end
      save_preset(name, bang == "!")
    end,
    {
      desc = bang == ""
        and "Save the words of the last export as a preset of the project: `export.preset mine`; alone, list the presets and where each comes from" or "Save the words of the last export as a preset of the project, and replace the one of that name: `export.preset! mine`",
      complete = function(): {string} return M.preset_names() end,
    }
  )
end

-- The picker of presets ------------------------------------------------------------------

--- An item of the picker of presets.
local record PresetItem
  name: string
  text: string
end

--- `paw.pick` (paw/pick.tl), the part of it that this module calls.
local record Pick
  metamethod __call: function<T>(self: Pick, spec: contracts.PickSource<T>)
end

--- Pick a preset from a list: the preview shows its plan, and Enter exports
--- it as `:export <name>` does. `range` is the Ex range of the export, such
--- as `'<,'>`, or nil for the song.
function M.pick(range?: string)
  local items: {PresetItem} = {}
  local found, width = presets_in_order()
  for _, f in ipairs(found) do
    items[#items + 1] = {name = f.name, text = preset_row(f, width)}
  end
  local ex_range = range and paw.ex.range(range)
  local pick = (paw as {string: Pick}).pick
  pick(
    {
      title = "Export presets",
      items = items,
      primary = function(item: PresetItem): string return item.name end,
      preview = function(item: PresetItem): {string}
        local ok, plan = pcall(M.plan, item.name, ex_range) as (boolean, Plan)
        if not ok then
          -- A preset of MIDI, or of a project folder, has no plan of sound files.
          return {tostring(plan)}
        end
        return M.lines(plan)
      end,
      on_choose = function(item: PresetItem) commands.exec((range or "") .. "export " .. item.name) end,
    } as contracts.PickSource<PresetItem>
  )
end

return M
