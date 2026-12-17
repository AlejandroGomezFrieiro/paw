-- What the parts of `paw.frontend` read of `paw`: the typed global, the
-- parts of the modules in Lua that they call, one field of the kernel's
-- tables read alone, and the small helpers that every gesture uses.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local motion = require("paw.motion")
local type types = require("paw.types")
local type KeymapModule = require("paw.keymap")
local type objects = require("paw.objects")
local type EditModule = require("paw.edit")
local type RenderModule = require("paw.render")
local type RollClipsModule = require("paw.roll_clips")

local type Region = EditModule.Region

--- A candidate of a prompt (paw/views/cmdline.lua).
local record Candidate
  label: string
  desc: string
end

--- A prompt being typed (`paw.views.cmdline.state`).
local record Prompt
  prompt: string
  before: string
  after: string
  selected: boolean
  matches: {Candidate}
  first: integer
  total: integer
  match: integer
  note: string
  note_level: string
  anchored: boolean
  history: string
  ghost: string
end

local record Message
  text: string
  level: string
  time: number
end

--- A hint of the keys that may follow (`paw.keymap.hints`).
local type Hint = KeymapModule.Hint

--- A value that this module passes on or copies, and never reads.
local record Value
end

local record RangeChoice
  name: string
  label: string
end

--- A point of a gesture: a beat and a height (a fraction, or a pitch).
local type gestures = require("paw.gestures")
local type Point = gestures.Point

--- A clip of the piano roll as a gesture reaches it (paw/roll_clips.tl):
--- its id, its handle, how far it starts after the clip named, its start
--- and its length; with `notes` (by their places in the clip) and
--- `places` once its chosen notes are taken.
local record Portion is RollClipsModule.Portion
  notes: {integer: types.Note}
  places: {integer}
end

--- The devices view of paw/views/devices.lua: its rows, and the one the keyboard is on.
local record RowDevice
  index: integer
  param_info: {types.ParamInfo}
end
local record DeviceRow
  device: RowDevice
  param: types.ParamInfo
end
local record DevicePanel
  row: integer
  rows: function(self: DevicePanel): {DeviceRow}
  show: function(self: DevicePanel, device: integer, key?: string): integer
end
--- A choice of an input, an output or an audio device (paw/audio.lua).
local record Choice
  group: string
  label: string
  checked: boolean
end
local record InputOf
  input: string
end
local record Audio
  levels: function(): {number}
  level: function(part: InputOf, levels?: {number}): number
  load: function(cpu?: number): number
  summary: function(): string
  label: function(part: types.Part): string
  choices: function(part: integer): {Choice}
  choose: function(part: integer, choice: Choice)
  engine_choices: function(): {Choice}
  choose_engine: function(choice: Choice)
end
local record AddOptions
  query: string
end
local record Fx
  card_params: function(device: types.Device): {types.ParamInfo}
  add: function(part: objects.Part, kind: string, opts: AddOptions): objects.Device
end
--- An output pair of a device (`paw.routes.outputs`).
local record Output
  pair: integer
  name: string
  target: integer
  target_name: string
end
local record Source
  id: integer
  name: string
end
local record Routes
  sidechain_text: function(device: types.Device): string
  reaching: function(part: integer): {integer: boolean}
  peers: function(part: integer): {integer}
  outputs: function(device: integer): {Output}
  set_output: function(device: integer, pair: integer, target: integer)
  spread: function(device: integer)
  sidechain_sources: function(device: integer): {Source}
  set_sidechain: function(device: integer, part: integer, pre?: boolean)
end
local record Stretch
  badge: function(clip: types.Clip): string
  repeats: function(clip: types.Clip): {number}
  file_seconds: function(clip: types.Clip, beats: number, at?: number): number
  sounding: function(clip: types.Clip, notes: {types.Note}, limit?: integer): {types.Note}
  lead: function(clip: types.Clip): number
  move_content: function(id: integer, by: number)
  to: function(id: integer, length: number)
  fit: function(id: integer, from: number, to: number)
  reset: function(id: integer)
  warp_add: function(id: integer, beat: number)
  warp_move: function(id: integer, index: integer, beat: number)
  warp_remove: function(id: integer, index: integer)
end
local record Controls
  select: function(clip: integer, place: integer, mode: string)
  select_box: function(
    clip: integer, kind: string, number: integer, beat0: number, low: number, beat1: number, high: number, mode?: string
  ): integer
  clear: function(clip: integer)
  move: function(clip: integer, dbeat: number, dfraction: number, free: boolean, grid?: number): integer
  remove: function(clip: integer): integer
  line: function(
    clip: integer,
    kind: string,
    number: integer,
    beat0: number,
    f0: number,
    beat1: number,
    f1: number,
    free: boolean,
    grid?: number
  ): integer
end
local record MixerRowInfo
  kind: string
  index: integer
  field: string
end
local record MixerRows
  current: function(): MixerRowInfo, integer
end
local record Menu
  shown: function(): Value, integer
end
local record Cmdline
  state: function(): Prompt
end
local record Files
  here: function(): string
  project_path: function(name: string): string
end
local record PartKinds
  describe: function(part: integer): string
end
local record ImportOptions
  part: integer
  start: number
end
--- The modules in Lua that the gestures call, typed as far as they call
--- them: the same table as the global `paw`. A module leaves this record
--- when it is written in Teal.
local record LuaParts
  audio: Audio
  fx: Fx
  routes: Routes
  stretch: Stretch
  controls: Controls
  files: Files
  part_kinds: PartKinds
  is_audio_file: function(path: string): boolean
  import_audio: function(path: string, opts: ImportOptions): objects.Clip
end

-- One field of the kernel's tables, read alone: quicker than the whole
-- table where the state is made, which runs for every frame.
local part_text = api.part_get as function(id: integer, key: string): string
local part_flag = api.part_get as function(id: integer, key: string): boolean
local part_number = api.part_get as function(id: integer, key: string): number
local project_text = api.project_get as function(key: string): string

local function render_module(): RenderModule
  return require("paw.render")
end

-- The pointer on the grid of time (paw/motion.tl): an edge goes to the
-- nearest line, a press to the line of its cell, and a whole thing moves
-- by lines; each exact with the option `snap` off.
local snap = function(beat: number): number return motion.pointer_edge(beat) end
local press = function(beat: number): number return motion.pointer_press(beat) end
local relative = motion.pointer_by

--- A beat at the nearest step of `grid` beats (the step of the note
--- editor's grid), not before 0.
local function note_snap(beat: number, grid: number): number
  return math.max(0, math.floor(beat / grid + 0.5) * grid)
end

--- Give the arrange view the keyboard, unless a window is open over it.
local function to_arrange()
  if paw.keymap.mode == "x" then
    paw.keymap.set_mode("n")
  end
  if not paw.ui.float and paw.ui.focused ~= "arrange" then
    paw.ui.focus("arrange")
  end
end

local function by_beat(a: Point, b: Point): boolean
  return a[1] < b[1]
end

--- The inspector, as these modules read it.
local function devices(): DevicePanel
  return paw.ui.views:get("inspector") as DevicePanel
end

local record Host
  type Candidate = Candidate
  type Prompt = Prompt
  type Message = Message
  type Hint = Hint
  type Value = Value
  type RangeChoice = RangeChoice
  type Point = Point
  type Portion = Portion
  type Choice = Choice
  type MixerRows = MixerRows
  type Menu = Menu
  type Cmdline = Cmdline
  type Region = Region
  --- The modules in Lua that the gestures call (`LuaParts`).
  lua: LuaParts
  part_text: function(id: integer, key: string): string
  part_flag: function(id: integer, key: string): boolean
  part_number: function(id: integer, key: string): number
  project_text: function(key: string): string
  render_module: function(): RenderModule
  snap: function(beat: number): number
  press: function(beat: number): number
  relative: function(beat: number, dbeat: number, free?: boolean): number
  note_snap: function(beat: number, grid: number): number
  to_arrange: function()
  by_beat: function(a: Point, b: Point): boolean
  devices: function(): DevicePanel
end

Host.lua = paw as LuaParts
Host.part_text = part_text
Host.part_flag = part_flag
Host.part_number = part_number
Host.project_text = project_text
Host.render_module = render_module
Host.snap = snap
Host.press = press
Host.relative = relative
Host.note_snap = note_snap
Host.to_arrange = to_arrange
Host.by_beat = by_beat
Host.devices = devices

return Host
