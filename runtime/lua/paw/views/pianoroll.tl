-- The piano roll: edit the notes of a MIDI clip, or of several at once (see
-- `paw.roll_clips`), with other parts' notes shown behind them.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua. The module
-- gives the view's type, the record `PianoRoll`, and its other types: a
-- module that reads the roll names them with
-- `local type Roll = require("paw.views.pianoroll")` (`Roll.PianoRoll`,
-- `Roll.Layer`) and takes the view from `paw.ui.views:get("pianoroll")`. The modules that draw on
-- the roll or act on it (paw/roll_draw.tl, paw/frontend.tl) name this one's
-- types, so this one declares only the part of them that it calls.
local api = require("paw.api")
local axis = require("paw.axis")
local cursor_focus = require("paw.cursor_focus")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local options = require("paw.options")
local registry = require("paw.registry")
local util = require("paw.util")
local music = require("paw.music")
local statusline = require("paw.statusline")
local clips = require("paw.roll_clips")
local roll_rows = require("paw.roll_rows")
local roll_window = require("paw.roll_window")
local lanes = require("paw.editor.lanes")
local editor = require("paw.editor")
local timegrid = require("paw.timegrid")
local motion = require("paw.motion")
local native = require("paw.keymap.native")
local note_data = require("paw.note_data")
local type clip_moves = require("paw.clip_moves")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local selections = require("paw.selection")
local described = require("paw.view")
local objects = require("paw.objects")
local type DrawModule = require("paw.draw")
local type EditModule = require("paw.edit")
local type MouseModule = require("paw.mouse")
local type RulerModule = require("paw.ruler")
local ruler = require("paw.ruler")
local marks = require("paw.extmarks")

local type Buf = contracts.Buf
local BufClass = require("paw.buf")
local type Portion = clips.Portion
local opt = options.opt

local KEYS = 5 -- columns for the note names on the left
--- The lines of notes that the lanes under them leave at least.
local LANE_ROOM = 8
--- The beats on each side of the cursor that `w` and `b` read first: a
--- long clip gives no copy of all its notes for each key.
local NEAR = 32
local EPS = 1e-9

-- Types ---------------------------------------------------------------------------

--- Where a window of the roll draws its parts, as its last settle laid
--- them out: the rows of pitch shown (`rows`) and the grid's lines
--- (`lines`), the lines of a row (`per`), the zoom, the columns of the
--- keyboard (`keys`), the rows above the notes (`head`) and of the lanes
--- under the notes (`vel`, each lane in `lanes`, paw/editor/lanes.tl), the
--- beats shown (`span`), the time axis that places the beats (`axis`,
--- paw/axis.tl) and the map of the pitches to the rows (`map`,
--- paw/roll_window.tl). The pointer reads it to find what is under it.
local record Geometry
  map: roll_window.Map
  rows: integer
  lines: integer
  per: integer
  zoom: number
  keys: integer
  head: integer
  vel: integer
  lanes: {lanes.Placed}
  span: number
  axis: axis.Axis
end

--- What a layer of the roll gets (`view.layer`, and the layers of every
--- note editor, `paw.editor.layer`): `contracts.NoteLayer`, and the hues
--- of the part (`hue`).
local record Layer is contracts.NoteLayer
  hue: DrawModule.Hue
end

--- A switch that a module adds to the row of tools (`view:tool`).
local type Tool = contracts.NoteTool

local record ToolEntry
  name: string
  fn: function(): Tool
end

--- A button of the row of tools: `name` names it for the pointer
--- (paw/views/pianoroll_mouse.tl), `menu` opens a menu, `act` is a
--- module's switch.
local record ToolButton
  name: string
  text: string
  tip: string
  on: boolean
  menu: boolean
  act: string
end

--- A scope of mappings whose keys come before the roll's while `active()`.
local record KeyScope
  name: string
  order: number
  active: function(): boolean
end

--- An entry that a module adds to one of the roll's lists (`view.rows`,
--- `view.band`, `view.describer`, `view.entering`): its name, and where it
--- goes among the others.
local interface Provided
  name: string
  order: number
end

--- A row of the ruler that the roll shows after its own rows while
--- `active(clip)` (`view.ruler_row`).
local record RulerRowEntry is Provided
  active: function(clip: objects.Clip): boolean
end

--- A layer of the roll: `paint(layer)` draws it, from back to front by `order`.
local record LayerEntry is Provided
  paint: function(layer: Layer)
end

--- What a module says about a row of the keyboard (`view.rows`): `label`
--- (and its `style`) on the keyboard edge instead of the pitch, `shade` the
--- style of the row.
local record RowLook
  label: string
  style: string
  shade: string
end
local record RowProvider is Provided
  fn: function(pitch: integer, part: integer): RowLook
end

--- What a band's `paint` gets besides its row: the clip and its fields,
--- the beats that show, the zoom and width, the lines of the ruler and the
--- column of a beat.
local record BandContext
  clip: objects.Clip
  data: types.Clip
  from: number
  to: number
  zoom: number
  width: integer
  lines: {DrawModule.RulerLine}
  x: function(beat: number): integer
end

--- A row of its own above the ruler (`view.band`): shown while
--- `active(clip)`, `title` on the keyboard edge, `paint(buf, ctx)` in it.
local record Band is Provided
  title: string
  active: function(clip: objects.Clip): boolean
  paint: function(buf: Buf, ctx: BandContext)
end

--- The lines `K` adds for a note (`view.describer`). With `articulation`
--- they say the note's articulation, in place of its attribute's words.
local record Described is {string | contracts.PageLine}
  articulation: boolean
  --- Words after the pitch on the title line, as `(sounds E1)`.
  heading: string
end
local record Describer is Provided
  fn: function(note: types.Note, portion: Portion): Described
end

--- A change of a note the roll is about to enter (`view.entering`).
local record Enterer is Provided
  fn: function(note: objects.NoteInput, clip: objects.Clip)
end

--- A line of pitch over the rows that a module adds (`view.pitch_line`).
local record PitchLiner is Provided
  fn: function(c: types.Clip, from: number, to: number): types.RollPitchLine
end

--- The lanes under the notes, which paw/views/pianoroll_lanes.tl sets:
--- `draw` draws them after the notes (with `painted`, only the lanes of
--- `left`, the places of those that the kernel did not draw), `kernel`
--- gives them to the painter of the kernel, `moved` gives what they show
--- of the cursor after a move of the cursor alone, `scopes` gives the scopes of keys of
--- the lane that has the focus, `describe` what `K` says there, and `grid`
--- the grid that the keys of a selection use there (nil: the roll's own).
local record LaneHost
  draw: function(
    view: PianoRoll, buf: Buf, layer: Layer, lines: {DrawModule.RulerLine}, painted: boolean, left: {integer}
  )
  kernel: function(
    view: PianoRoll,
    clip: objects.Clip,
    placed: {lanes.Placed},
    names: integer,
    focused: boolean,
    x: integer,
    top: integer,
    width: integer,
    tw: integer
  ): {types.RollLane}, string
  moved: function(
    view: PianoRoll, clip: objects.Clip, placed: {lanes.Placed}, focused: boolean, tw: integer
  ): {types.RollLaneMoved}
  scopes: function(view: PianoRoll): {string}
  describe: function(view: PianoRoll): contracts.Description
  grid: function(view: PianoRoll): contracts.Grid
end

--- How a window of the roll shows the modifier stack of its clips
--- (`\m`): the notes alone, the notes with what plays behind them as
--- ghosts, or only what plays, which the roll does not edit.
local enum Look
  "notes"
  "notes+played"
  "played"
end

--- The modifier stacks of the clips edited, which
--- paw/views/pianoroll_stack.tl sets. `look` gives the look of the window,
--- and `label` what the header says of the stacks after the name of the
--- clip (nil with no stack). `dropped` gives the ids of the notes of a
--- portion that the stacks drop, and `velocities` the changes that the stacks
--- make in what a portion plays (`paw.api.clip_plays`: a note that plays at
--- another start or velocity, or that an entry made; nil when the look shows
--- no result). The kernel's pitch map gives the
--- pitches of what plays, for the folds. `describe` gives what `K` says of a note that plays at the
--- cursor, nil when it says nothing. `legend` is true while the line
--- under the lanes shows, and `draw_legend` draws that line in `buf`;
--- `legend_entries` gives its entries for the painter of the kernel.
--- `ink` gives the entries of the stack of a portion that the roll edits
--- as its notes.
local record StackHost
  look: function(view: PianoRoll): Look
  ink: function(view: PianoRoll, portion: Portion): integer
  legend_entries: function(view: PianoRoll, width: integer): {types.RollLegendEntry}
  label: function(view: PianoRoll, c: types.Clip): string
  dropped: function(view: PianoRoll, portion: Portion): {integer: boolean}
  velocities: function(view: PianoRoll, portion: Portion): {types.RollChange}
  describe: function(view: PianoRoll, beat: number): contracts.Description
  legend: function(view: PianoRoll): boolean
  draw_legend: function(view: PianoRoll, buf: Buf)
end

--- A gesture of the pointer under way on the roll (`paw.mouse.grab`):
--- what it draws over the notes (`roll`) and over the strip under them
--- (`strip`, the lanes), and the last drag (`d`).
local record Grab is MouseModule.Handlers
  roll: function(layer: Layer)
  strip: function(view: PianoRoll, buf: Buf)
  d: contracts.MouseEvent
end

local type NoteMark = contracts.NoteMark

--- What the pointer finds on a note, the start in the roll's beats.
local record NoteHit is contracts.HitAction
  place: integer
  pitch: integer
  start: number
  length: number
end

--- A button of the row of tools, as the pointer finds it.
local record ToolHit is contracts.HitAction
  name: string
  act: string
  tip: string
end

--- A chip that a layer marks: a click calls `paw.frontend.act[act](clip, arg)`.
local type ActHit = contracts.ActHit

local record ScrollHit is contracts.HitAction
  axis: string
end

--- The props of the roles that the roll marks besides its notes
--- (paw/roles/widgets.tl, paw/roles/notes.tl). paw.contracts gives the
--- ones that other views mark too.
local type ButtonMark = contracts.ButtonMark
local type KeyboardMark = contracts.KeyboardMark
local type PlayheadMark = contracts.PlayheadMark
local type ScrollbarMark = contracts.ScrollbarMark

--- How a window of the roll is laid out for a draw: the sizes of its
--- parts (as `Geometry`), whether its tools are in the title row, the row
--- of the chord symbols, the bands, the columns of the grid (`tw`) and of
--- the scroll bar, the grid of time, where the active clip starts in
--- ticks of the song (`origin`), and the stretch the clips cover.
local record Frame
  w: integer
  h: integer
  --- The clip that the layout is for.
  clip: integer
  geometry: Geometry
  tools: integer
  titled: boolean
  ruler: contracts.RulerContext
  places: {RulerModule.Place}
  ruler_lines: integer
  bands: {Band}
  bar: integer
  tw: integer
  time: timegrid.Grid
  origin: integer
  lo: number
  hi: number
  --- The rows of the legend of the stack under the lanes: 0 or 1.
  legend: integer
  --- The lanes that the frame placed and the pixels of its seat, as `lanes_key` gives them.
  lanes_key: string
end

--- A grid the row of tools offers: its name and its step in beats.
local type GridChoice = {string | number}

--- The piano roll: the view, and what each window of it keeps (the active
--- clip, the cursor's `pitch` and `tick`, the pitch at the top, the scroll
--- in beats, the note length, the clips edited with the active one).
--- The cursor is a tick of the song (`tick`, with `want`). The scroll and
--- the other beats count from the start of the active clip.
local record PianoRoll is contracts.NoteEditor, clips.Window
  -- Each window's own (`window_state`).
  --- The tick of the song that the last move of time asked for. A move by
  --- rows goes back to it when the stretch of the clips kept the cursor
  --- from it, as Vim's `curswant` does.
  want: integer
  pitch: integer
  top: integer
  seen_jump: integer
  --- Where the opening put the cursor and the view (`stands`): empty until
  --- the first draw, nil once the window has moved from there.
  opened: string
  --- The count of `compass_news` that the window has heard.
  heard: integer
  geometry: Geometry
  length: number
  --- Fit the time and the rows to the clips at the next draw: at open and
  --- on `zx`.
  fit_next: boolean
  --- The row of tools shows in the terminal too (`\T`).
  tools_shown: boolean
  --- The rows of the window's ruler (nil: by its height).
  rulerrows: {string}
  --- The layout of the window that its last settle made, which its
  --- draw reads (`view:settle`).
  frame: Frame
  --- The take that shows behind the notes as ghosts (`\t`), or nil.
  ghost_take: integer
  --- The look that `\m` chose, or nil for the look that the stacks of
  --- the clip give (paw/views/pianoroll_stack.tl).
  look: Look
  --- The painter of the kernel draws the keys, the grid and the notes
  --- when it can (`paw.api.roll_paint`). Only the parity tests turn it off.
  kernel_paints: boolean
  --- Why the painter declined the window in its last frame, or nil.
  kernel_declined: string
  --- The layout of the last whole frame, while a move of the cursor alone
  --- can draw it again (`view:moved`).
  moves: Frame

  -- What modules add.
  tools: {ToolEntry}
  key_scopes: {KeyScope}
  layers: {LayerEntry}
  ruler_rows: {RulerRowEntry}
  row_providers: {RowProvider}
  bands: {Band}
  describers: {Describer}
  enterers: {Enterer}
  pitch_liners: {PitchLiner}
  grids: {GridChoice}
  lane_host: LaneHost
  stack_host: StackHost

  clip: function(self: PianoRoll): objects.Clip
  play_beat: function(self: PianoRoll): number
  portions: function(self: PianoRoll): {Portion}
  note_at: function(self: PianoRoll, pitch: integer, beat: number): types.Note, integer, Portion
  toolbar_rows: function(h: integer, w: integer): integer
  tools_in_title: function(w: integer): boolean
  keys_width: function(w: integer): integer
  tool: function(self: PianoRoll, name: string, fn: function(): Tool)
  toolbar: function(self: PianoRoll): {Tool}
  key_scope: function(self: PianoRoll, name: string, order: number, active: function(): boolean)
  layer: function(name: string, order: number, paint: function(layer: Layer))
  ruler_row: function(name: string, order: number, active: function(clip: objects.Clip): boolean)
  rows: function(name: string, fn: function(pitch: integer, part: integer): RowLook)
  band: function(name: string, order: number, spec: Band)
  describer: function(name: string, fn: function(note: types.Note, portion: Portion): Described)
  --- What the describers say of a note, for `K` in each view that shows
  --- notes.
  described: function(note: types.Note, portion: Portion): Described
  entering: function(name: string, fn: function(note: objects.NoteInput, clip: objects.Clip))
  pitch_line: function(name: string, fn: function(c: types.Clip, from: number, to: number): types.RollPitchLine)
  row_look: function(pitch: integer, part: integer): RowLook
  active_bands: function(clip: objects.Clip): {Band}
  new_note: function(clip: objects.Clip, note: objects.NoteInput): objects.NoteInput
  draw_tools: function(self: PianoRoll, buf: Buf, clip: objects.Clip, ctx: contracts.RenderContext)
  title_tools: function(self: PianoRoll, buf: Buf, measure?: boolean): integer
  lanes: function(self: PianoRoll, clip: objects.Clip): contracts.EditorLanes
  audition: function(self: PianoRoll, pitch?: integer)
  span: function(self: PianoRoll): number, number
  origin: function(self: PianoRoll): integer
  beat: function(self: PianoRoll): number
  time_grid: function(self: PianoRoll): timegrid.Grid
  grid_step: function(self: PianoRoll, at?: number): number
  set_tick: function(self: PianoRoll, at: integer)
  move_time: function(self: PianoRoll, dir: integer, count?: integer)
  move_pitch: function(self: PianoRoll, dpitch: integer)
  move_row: function(self: PianoRoll, drow: integer)
  fold: function(self: PianoRoll, how: string)
  toggle_tools: function(self: PianoRoll)
  set_rulerrows: function(self: PianoRoll, rows: {string}): boolean, string
  note_zoom: function(self: PianoRoll): number
  set_note_zoom: function(self: PianoRoll, zoom: number)
  to_pitch: function(self: PianoRoll, pitch: integer)
  set: function(self: PianoRoll, pitch?: integer, beat?: number)
  ordered: function(self: PianoRoll): {clips.Note}
  to_note: function(self: PianoRoll, dir: integer, count?: integer)
  to_note_end: function(self: PianoRoll, count?: integer)
  to_bar: function(self: PianoRoll, n: integer)
  to_edge: function(self: PianoRoll, dir: integer)
  to_extreme: function(self: PianoRoll, dir: integer)
  paste: function(self: PianoRoll, value: EditModule.Yanked, before?: boolean, count?: integer)
  step_length: function(self: PianoRoll): number
  set_step: function(self: PianoRoll, length?: number)
  toggle_note: function(self: PianoRoll)
  change: function(self: PianoRoll, fn: function(note: types.Note)): boolean
  --- What the header says of the takes of the clips edited, and of the take
  --- at the cursor (paw/views/pianoroll_takes.tl); nil when they have none.
  takes_label: function(self: PianoRoll, c: types.Clip): string, string
  --- What the header says of the producer that sings the clip
  --- (paw/views/pianoroll_singer.tl); nil when none does.
  singer_label: function(self: PianoRoll, c: types.Clip): string
  --- The edges of the takes and of the pieces of the comp that the roll
  --- edits, as ticks of the song in order: objects of `w` `b` `e`, as
  --- notes are (paw/views/pianoroll_takes.tl).
  edges: function(self: PianoRoll): {integer}
  --- What the layer of the takes shows behind the notes for the painter
  --- of the kernel: the take of the ghosts and the clips that show it,
  --- and the lines over a derived take, on a grid `width` columns wide and
  --- `lines` lines tall (paw/views/pianoroll_takes.tl). Nil for each one
  --- that does not show.
  takes_shown: function(
    self: PianoRoll, first: Portion, width: integer, lines: integer
  ): types.RollGhostTake, types.RollNotice
end

--- The module: the roll's types, the event it sends, and the view.
local record M
  type PianoRoll = PianoRoll
  type Geometry = Geometry
  type Layer = Layer
  type Tool = Tool
  type RowLook = RowLook
  type Band = Band
  type BandContext = BandContext
  type Described = Described
  type LaneHost = LaneHost
  type StackHost = StackHost
  type Look = Look
  type Grab = Grab
  type NoteMark = NoteMark
  type NoteHit = NoteHit
  type ToolHit = ToolHit
  type ActHit = ActHit
  type GridChoice = GridChoice
  --- The view, as `paw.ui.views:get("pianoroll")` gives it.
  view: PianoRoll
end

-- What this module reads of the modules that draw on the roll and act on
-- it: they name this module's types, so it cannot name theirs.
paw.roll_clips = clips

local view: PianoRoll = {
  timed = true,
  pitch = 60, -- cursor row
  tick = 0,
  want = 0,
  top = 72, -- pitch of the first row
  scroll = 0, -- beat at the left edge
  -- Each window of the roll has its own clip, cursor and scroll: two
  -- windows show two clips, or one clip twice. Each window has an instance
  -- (paw/layout.tl), and each seat its own instances. The kernel keeps the
  -- fields of `window_kept` (paw/roll_window.tl) for each window and seat.
  -- `edited` and `context_shown` are the state of paw/roll_clips.tl: the
  -- clips edited with the active one, and the toggles of the parts shown
  -- behind them.
  window_state = {
    "clip_id",
    "pitch",
    "tick",
    "want",
    "top",
    "scroll",
    "seen_jump",
    "opened",
    "heard",
    "geometry",
    "frame",
    "length",
    "edited",
    "context_shown",
    "fit_next",
    "tools_shown",
    "rulerrows",
    "ghost_take",
    "look",
  },
  window_fresh = {"geometry", "frame"},
  window_kept = roll_window.kept,
}

-- The clip -------------------------------------------------------------------------

local project_field = api.project_get as function(key: string): integer

--- The last answer of `exists`: the clip, the count of the project's edits
--- then, and whether the clip was there. A read of a clip scans all its
--- moves, and the keys of the roll ask many times in one turn.
local record Seen
  id: integer
  edits: integer
  there: boolean
end
local seen: Seen = {}

--- True if the clip `id` is there (not undone or deleted).
local function exists(id: integer): boolean
  if not id then
    return false
  end
  local edits = project_field("edits")
  if seen.id ~= id or seen.edits ~= edits then
    seen = {id = id, edits = edits, there = pcall(objects.read_clip, id)}
  end
  return seen.there
end

events.on(kernel.project_loaded, function() seen = {} end)

function view:clip(): objects.Clip
  if exists(self.clip_id) then
    local handle = paw.clip(self.clip_id)
    local reason = clips.locked_reason(self.clip_id)
    return reason and handle:locked(reason) or handle
  end
  self.clip_id = nil
end

--- Where play starts from this view: the cursor, as a beat of the window.
function view:play_beat(): number
  if self:clip() then
    return timegrid.beat(self.tick)
  end
end

--- The clips being edited, the active one first: `{ id, clip, offset, ... }`
--- each (see `paw.roll_clips.portions`).
function view:portions(): {Portion}
  return clips.portions()
end

--- The pitch of the first note of `clip`, or nil when it has none. It
--- reads the notes from the start of the clip, in windows that double,
--- so a long clip is not read whole.
local function first_pitch(clip: objects.Clip, info: types.Clip): integer
  if info.note_count == 0 then
    return nil
  end
  local to = 1.0
  while to < 2 * info.length + 1 do
    local notes = api.clip_notes(clip.id, {from = 0, to = to})
    if notes[1] then
      return notes[1].pitch
    end
    to = to * 2
  end
  local notes = clip:notes()
  return notes[1] and notes[1].pitch or nil
end

--- The row that `clip` opens on: its first note. An empty clip opens on
--- the middle of the keys its instrument plays (`paw.harmony.start_key`).
--- With none known it opens on C4, or the middle of the range of its part
--- (`paw.harmony.range`) when C4 is outside it.
local function first_row(clip: objects.Clip): integer
  local info = clip:get()
  local pitch = first_pitch(clip, info)
  if pitch then
    return pitch
  end
  local start = paw.harmony.start_key(info.part)
  if start then
    return start
  end
  local range = paw.harmony.range(info.part)
  if range.low <= 60 and 60 <= range.high then
    return 60
  end
  return math.floor((range.low + range.high) / 2)
end

--- Counts the times a source of `paw.harmony.compasses` learned something:
--- a sampler or a map that loads after a roll opened.
local compass_news = 0

events.on(events.event("harmony.compass_changed"), function() compass_news = compass_news + 1 end)

--- Where the cursor and the view of the window are, to tell whether they
--- are still where the opening put them.
local function stands(self: PianoRoll): string
  local g = self.geometry
  return string.format("%s %s %s %s %s %s", self.pitch, self.tick, self.top, self.scroll, self:note_zoom(), g and g.per)
end

--- Put the cursor on the row that `clip` opens on. The first draw then
--- notes where the opening put the cursor and the view (`opened`).
local function take_row(self: PianoRoll, clip: objects.Clip)
  self.pitch = first_row(clip)
  self.top = nil
  self.opened = ""
  self.heard = compass_news
end

--- An empty clip that opened before its instrument told its keys moves to
--- their row when they come, if the cursor and the view are still where the
--- opening put them. A window that moved stays.
local function follow_compass(self: PianoRoll)
  if self.heard == compass_news then
    return
  end
  self.heard = compass_news
  local clip = self:clip()
  if not (clip and self.opened and (self.opened == "" or self.opened == stands(self))) then
    self.opened = nil
    return
  end
  if not first_pitch(clip, clip:get()) then
    local row = first_row(clip)
    if row ~= self.pitch then
      self.pitch, self.top, self.opened = row, nil, ""
    end
  end
end

--- Open `clip` in this window: the cursor at the tick of the arrange
--- cursor when it is in the clip, else at its start
--- (`paw.editor.start_tick`), on the row of `first_row`.
local function open(self: PianoRoll, clip: objects.Clip)
  self.clip_id, self.scroll = clip.id, 0
  self.tick = editor.start_tick(clip)
  self.want = self.tick
  self.fit_next = true
  clips.only()
  take_row(self, clip)
end

--- Open a MIDI clip in the piano roll, alone: in the current window or
--- beside it, as `paw.opt.editor_open` says (`paw.ui.edit`).
function view:edit(clip: objects.Clip)
  if not paw.clip_kinds.can(clip.kind, "notes") then
    local article = clip.kind:match("^[aeiou]") and "an" or "a"
    return paw.notify(
      string.format("%s is %s %s clip: no editor for kind %s", clip.name, article, clip.kind, clip.kind), "warn"
    )
  end
  open(self, clip)
  paw.ui.edit("pianoroll")
  events.emit(editor.opened, {editor = "pianoroll", clip = clip.id})
end

--- Open the clip a window's name gives (`:e roll://riff`, `:vs roll://7`):
--- by its name, its number or its address.
function view:open_target(target: string): boolean, string
  local clip = paw.layout.clip_named(target)
  if not clip then
    return false, "no clip `" .. tostring(target) .. "`"
  end
  if not paw.clip_kinds.can(clip.kind, "notes") then
    return false, "only MIDI clips open in the piano roll"
  end
  open(self, clip)
  events.emit(editor.opened, {editor = "pianoroll", clip = clip.id})
end

--- What a saved layout keeps of the window: the number of its clip, if
--- the clip is there (not undone or deleted).
function view:window_target(): string | integer
  if exists(self.clip_id) then
    return self.clip_id
  end
end

--- Shown beside a view that has a clip open (the notation view), the roll
--- takes that clip, as the arrange view's clip is taken: the window that
--- had the keyboard says which.
function view:on_show()
  local other = paw.ui.views:get(paw.ui.focused) as PianoRoll
  if not other or other == self or type(other.clip) ~= "function" then
    return
  end
  local clip = other:clip()
  if not clip or clip.kind ~= "midi" or clip.id == self.clip_id then
    return
  end
  self.clip_id, self.scroll = clip.id, 0
  self.tick = timegrid.tick(clip.start)
  self.want = self.tick
  take_row(self, clip)
  clips.only()
end

--- The window of the roll that draws, or whose state the view holds.
--- The lanes of the window under the notes (paw/editor/lanes.tl): the
--- window's own, or the lanes of `clip` when no window draws.
function view:lanes(clip: objects.Clip): contracts.EditorLanes
  local win = roll_window.window()
  if win then
    return lanes.of(win, clip)
  end
  return {list = lanes.defaults(clip), focus = 0}
end

--- The columns per beat of the window: its own after a fit or a zoom,
--- else `paw.opt.note_zoom`.
--- The time this view shows, for windows bound in time (`timebind`): the
--- project's beat at the left edge, columns per beat, and beats shown.
--- The roll counts beats from the active clip's start.
function view:time_axis(_ctx?: contracts.RenderContext): number, number, number
  local clip = self:clip()
  if not clip then
    return nil
  end
  return clip:get().start + self.scroll, roll_window.zoom(), self.geometry and self.geometry.span
end

function view:set_time_axis(left: number, zoom: number, _ctx?: contracts.RenderContext)
  local clip = self:clip()
  if not clip then
    return
  end
  -- As far left as the earliest clip edited starts, as the roll scrolls.
  local lo = clips.span()
  self.scroll = math.max(math.min(0, math.floor(lo or 0)), left - clip.start)
  if zoom and roll_window.zoom() ~= zoom then
    self:set_note_zoom(zoom)
  end
end

--- The note under the cursor in any of the clips edited, the active one's
--- first: the note (its start in the roll's beats), its place among its
--- clip's notes, and its part.
function view:note_at(pitch: integer, beat: number): types.Note, integer, Portion
  if not self:clip() or pitch < 0 or pitch > 127 then
    return
  end
  return clips.note_at(pitch, beat)
end

-- Its parts' sizes -------------------------------------------------------------------

--- Whether a panel `h` rows tall has a row of tools under its title.
--- (A panel `w` wide enough has them in its title row instead.)
function view.toolbar_rows(h: integer, w: integer): integer
  return not view.tools_in_title(w) and h >= 20 and 1 or 0
end

--- Whether a panel `w` columns wide has its tools in its title row.
function view.tools_in_title(w: integer): boolean
  return (w or 0) >= 140
end

--- Columns for the keyboard on the left of a panel `w` wide.
function view.keys_width(w: integer): integer
  return (w or 0) >= 100 and 8 or KEYS
end

-- What modules add -------------------------------------------------------------------

--- Remove the entry `name` of `list`.
local function drop<T>(list: {T}, name: string, name_of: function(T): string)
  for i = #list, 1, -1 do
    if name_of(list[i]) == name then
      table.remove(list, i)
    end
  end
end

-- Switches a module adds to the piano roll's row of tools: `fn()` returns
-- `{ label, on, tip, act }` (`act` names the `paw.frontend.act` function a
-- click calls, given the clip), or nil to show none for now.
view.tools = {}

function view:tool(name: string, fn: function(): Tool)
  drop(self.tools, name, function(t: ToolEntry): string return t.name end)
  if fn then
    self.tools[#self.tools + 1] = {name = name, fn = fn}
  end
end

function view:toolbar(): {Tool}
  local out: {Tool} = {}
  for _, tool in ipairs(self.tools) do
    local ok, t = pcall(tool.fn) as (boolean, Tool)
    if ok and t is Tool then
      out[#out + 1] = t
    end
  end
  return out
end

-- Keys that hold for a while: a module whose state takes keys of its own
-- (a suggestion showing, a snippet being filled in) names a scope of
-- mappings and says when it is on; while it is, its keys come before the
-- piano roll's, earlier entries first (`paw.keymap` looks here through
-- `subscope`).
--
--   paw.ui.views:get("pianoroll"):key_scope("pianoroll.complete", 50, function() return shown ~= nil end)
view.key_scopes = {}

function view:key_scope(name: string, order: number, active: function(): boolean)
  drop(self.key_scopes, name, function(s: KeyScope): string return s.name end)
  if not active then
    return
  end
  self.key_scopes[#self.key_scopes + 1] = {name = name, order = order, active = active}
  table.sort(self.key_scopes, function(a: KeyScope, b: KeyScope): boolean return a.order < b.order end)
end

function view:mode_name(): string, string
  if paw.roll_draw.stepping() then
    return "STEP"
  end
  if paw.roll_draw.grabbing() then
    return "GRAB", "GRB"
  end
end

--- The scope of the keys of the kind of the part of the active clip:
--- `pianoroll.kind.<name>`, or nil.
local function kind_scope(self: PianoRoll): string
  local clip = self:clip()
  local kind = clip and paw.part_kinds.of(clip:get().part)
  return kind and "pianoroll.kind." .. kind or nil
end

function view:subscope(): string | {string}
  local self = self as PianoRoll
  local out: {string} = self.lane_host and self.lane_host.scopes(self) or {}
  out[#out + 1] = kind_scope(self)
  for _, scope in ipairs(view.key_scopes) do
    local ok, on = pcall(scope.active) as (boolean, boolean)
    if ok and on then
      out[#out + 1] = scope.name
    end
  end
  return #out > 0 and out or nil
end

-- The layers and providers of the roll (`view.layer`, `view.rows`,
-- `view.band`, `view.describer`, `view.entering`) are entries of one
-- registry, keyed by the list and the name. The registry knows the
-- extension that put each one: its unload takes them away, and
-- `:extensions` lists them. A list is made again from the registry when an
-- entry of it changes.
local lists: {string: {Provided}} = {}

--- The list that the key of an entry is in, and the entry's name.
local function split_key(key: string): string, string
  return key:match("^(%S+) (.*)$")
end

local providers: registry.Registry<Provided>
providers = registry.new(
  "roll",
  "piano roll layers and providers",
  {
    label = function(key: string): string local list, name = split_key(key); return name .. " (" .. list .. ")" end,
    changed = function(key: string)
      local which = split_key(key)
      local list = lists[which]
      for i = #list, 1, -1 do
        list[i] = nil
      end
      for k, entry in pairs(providers:entries()) do
        if split_key(k) == which then
          list[#list + 1] = entry
        end
      end
      table.sort(
        list,
        function(a: Provided, b: Provided): boolean
          if (a.order or 0) ~= (b.order or 0) then
            return (a.order or 0) < (b.order or 0)
          end
          return a.name < b.name
        end
      )
      api.ui_redraw()
    end,
  }
)

--- Put `entry` in `list` as `name` (nil removes it), in the order of `order`.
local function provide<T is Provided>(list: {T}, name: string, entry: T)
  local which: string
  for key, known in pairs(lists) do
    if known == list as {Provided} then
      which = key
    end
  end
  if entry then
    entry.name = name
    providers:put(which .. " " .. name, entry)
  else
    providers:remove(which .. " " .. name)
  end
end

-- Layers that modules draw over the roll, from back to front by `order`:
-- other parts' notes ("context", 10), the notes of the clips edited
-- ("notes", 20), diagnostics 30, the notes insert mode is drawing
-- ("draw", 35), a snippet's marks 40, suggestions 50; the
-- selection and the cursor last of all.
view.layers = {}
lists.layers = view.layers as {Provided}

--- Show the row `name` of the ruler (`paw.ruler.row`) after the roll's
--- own rows while `active(clip)` is true for the active clip, by
--- `order` among such rows (nil removes it).
view.ruler_rows = {}
lists.ruler_rows = view.ruler_rows as {Provided}

function view.ruler_row(name: string, order: number, active: function(clip: objects.Clip): boolean)
  provide(view.ruler_rows, name, active and {order = order, active = active} as RulerRowEntry)
end

--- Draw `paint(p)` as a layer of the roll, replacing one of the same name
--- (nil removes it). `p` holds `roll` and `ruler` (cell buffers), `plane`
--- (the roll as a plane of beats along and pitches up, see `buf:plane`:
--- what is marked there a window paints where it is, between cells),
--- `clip` (the active one), `data` (its fields), `parts` (every clip
--- edited, see `paw.roll_clips`), `x(beat)` (a column of the roll) and
--- `axis` (the roll's time axis, paw/axis.tl, which gives it),
--- `row(pitch)` (its first row, nil when off screen), `scroll`, `from`
--- and `to` (the beats that show), `zoom`, `top`, `rows` (the pitches
--- shown), `per` (the rows of a pitch: the window's vertical zoom),
--- `width`, `focused` and `hue`. Beats are the roll's: the active clip's. Both frontends show
--- what a layer draws. A chip that does something is a hit region,
--- `p.roll:hit(x, y, w, 1, { kind = "act", act = name, arg = arg, tip = text })`:
--- a click calls `paw.frontend.act[name](clip, arg)`, and `tip` is what the
--- pointer over it says. A failing layer is skipped.
function view.layer(name: string, order: number, paint: function(layer: Layer))
  provide(view.layers, name, paint and {order = order, paint = paint} as LayerEntry)
end

local function paint_layers(p: Layer, skip?: {string: boolean})
  local shared = editor.layer_list()
  local i = 1
  local function shared_until(order: number)
    while shared[i] and shared[i].order <= order do
      local layer = shared[i]
      i = i + 1
      local ok, err = pcall(layer.paint, p as contracts.NoteLayer) as (boolean, string)
      if not ok then
        api.log("piano roll layer " .. layer.name .. ": " .. tostring(err), "warn")
      end
    end
  end
  for _, layer in ipairs(view.layers) do
    shared_until((layer.order or 0) - 1e-9)
    if not (skip and skip[layer.name]) then
      local ok, err = pcall(layer.paint, p) as (boolean, string)
      if not ok then
        api.log("piano roll layer " .. layer.name .. ": " .. tostring(err), "warn")
      end
    end
  end
  shared_until(math.huge)
end

-- What modules say about rows and notes, for an instrument whose keys mean
-- more than pitches (keyswitches, a playable range, drum pieces):
--
--   view.rows(name, fn)      fn(pitch, part) -> { label, style, shade } or nil:
--                            `label` (and its `style`) on the keyboard edge
--                            instead of the pitch, `shade` the row's style
--   view.band(name, order, spec)  a row of its own above the ruler while
--                            `spec.active(clip)`: `spec.title` on the
--                            keyboard edge, `spec.paint(buf, L)` in it
--   view.describer(name, fn) fn(note, part) -> lines `K` adds for a note;
--                            with `articulation = true` in the table they
--                            say the note's articulation for the roll
--   view.entering(name, fn)  fn(note, clip) changes a note the roll is
--                            about to enter (keys, insert mode, the mouse)
--   view.pitch_line(name, fn) fn(clip, from, to) -> a line of pitch over the
--                            rows from the beat `from` to `to`, or nil
-- The first provider with something to say about a row wins. nil removes one.
view.row_providers, view.bands, view.describers, view.enterers = {}, {}, {}, {}
view.pitch_liners = {}
lists.rows, lists.bands = view.row_providers as {Provided}, view.bands as {Provided}
lists.describers, lists.enterers = view.describers as {Provided}, view.enterers as {Provided}
lists.pitch_lines = view.pitch_liners as {Provided}

function view.rows(name: string, fn: function(pitch: integer, part: integer): RowLook)
  provide(view.row_providers, name, fn and {fn = fn} as RowProvider)
end

function view.band(name: string, order: number, spec: Band)
  -- A copy, with the order given here.
  local band: Band = spec and {title = spec.title, active = spec.active, paint = spec.paint, order = order}
  provide(view.bands, name, band)
end

function view.describer(name: string, fn: function(note: types.Note, portion: Portion): Described)
  provide(view.describers, name, fn and {fn = fn} as Describer)
end

function view.described(note: types.Note, portion: Portion): Described
  local all: Described = {}
  for _, d in ipairs(view.describers) do
    local ok, got = pcall(d.fn, note, portion) as (boolean, Described)
    if ok and got is Described then
      all.articulation = all.articulation or got.articulation == true
      if got.heading then
        all.heading = (all.heading or "") .. " " .. got.heading
      end
      for _, line in ipairs(got) do
        all[#all + 1] = line
      end
    end
  end
  return all
end

--- The lines that the describers of the piano roll (`describer`) give for
--- a note, for `K` in another view that shows notes. `portion` is the clip
--- of the note as a note editor has it (`contracts.NotePortion`).
function editor.described(note: types.Note, portion: contracts.NotePortion): contracts.Description
  return view.described(note, portion as Portion) as contracts.Description
end

function view.entering(name: string, fn: function(note: objects.NoteInput, clip: objects.Clip))
  provide(view.enterers, name, fn and {fn = fn} as Enterer)
end

function view.pitch_line(name: string, fn: function(c: types.Clip, from: number, to: number): types.RollPitchLine)
  provide(view.pitch_liners, name, fn and {fn = fn} as PitchLiner)
end

--- The lines of pitch that the modules give over the beats `from` to `to`
--- of the clip `c`.
local function pitch_lines(c: types.Clip, from: number, to: number): {types.RollPitchLine}
  local out: {types.RollPitchLine} = {}
  for _, p in ipairs(view.pitch_liners) do
    local ok, line = pcall(p.fn, c, from, to) as (boolean, types.RollPitchLine)
    if ok and line and #line.points > 0 then
      out[#out + 1] = line
    end
  end
  return out
end

--- What the modules say about a row of a part, or nil.
function view.row_look(pitch: integer, part: integer): RowLook
  for _, p in ipairs(view.row_providers) do
    local ok, look = pcall(p.fn, pitch, part) as (boolean, RowLook)
    if ok and look then
      return look
    end
  end
end

--- The bands shown over a clip.
function view.active_bands(clip: objects.Clip): {Band}
  local out: {Band} = {}
  for _, band in ipairs(view.bands) do
    local ok, on = pcall(band.active, clip) as (boolean, boolean)
    if ok and on then
      out[#out + 1] = band
    end
  end
  return out
end

--- A note about to be entered in `clip`, as the modules want it.
function view.new_note(clip: objects.Clip, note: objects.NoteInput): objects.NoteInput
  for _, e in ipairs(view.enterers) do
    local ok, err = pcall(e.fn, note, clip) as (boolean, string)
    if not ok then
      api.log("piano roll entering " .. e.name .. ": " .. tostring(err), "warn")
    end
  end
  return note
end

-- The layers of the roll's own ---------------------------------------------------------

--- The lines of pitch that the modules give (`view.pitch_line`): in each
--- column from the first point of a line to its last, on the row of the
--- pitch of the point before the end of the column, as the painter of the
--- kernel draws them (`PitchLine` in crates/paw-core/src/painter/roll.rs).
view.layer(
  "pitch lines",
  31,
  function(L: Layer)
    local glyph = opt.ascii and "~" or "╌"
    for _, line in ipairs(pitch_lines(L.data, L.from, L.to)) do
      local points = line.points
      local at, pitch = 1, nil as number
      for x = math.max(0, L.x(points[1][1])), math.min(L.width - 1, L.x(points[#points][1])) do
        local _, until_beat = L.axis:cell_span(x)
        while points[at] and points[at][1] < until_beat - 1e-9 do
          pitch, at = points[at][2], at + 1
        end
        local row = pitch and L.row(math.floor(pitch + 0.5))
        if row then
          L.roll:fill(x, row, 1, L.per, glyph, line.style)
        end
      end
    end
  end
)

-- Other parts' notes, behind the clips' own: each a dashed line on a
-- faint shade of its part's colour, without a name; the clips' own notes
-- are solid and named.
view.layer(
  "context",
  10,
  function(L: Layer)
    local notes = clips.context()
    if #notes == 0 then
      return
    end
    local glyph = described.get("pianoroll").glyphs.context
    for _, n in ipairs(notes) do
      local row = L.row(n.pitch)
      if row and n.start < L.to and n.start + n.length > L.from then
        local x0, x1 = L.axis:range(n.start, n.start + n.length)
        L.roll:fill(x0, row, x1 - x0, L.per, glyph, paw.draw.hue(n.color).body)
      end
    end
  end
)

-- The notes of the clips being edited: each a note on the roll's plane,
-- and what the pointer finds there. The look `played` shows what plays in
-- their place (paw/views/pianoroll_stack.tl).
view.layer(
  "notes",
  20,
  function(L: Layer)
    local host = view.stack_host
    if host and host.look(view) == "played" then
      return
    end
    local set = paw.ui.focused == "pianoroll" and selections.get()
    local named = selections.notes(set)
    local first = set and set.kind == "note" and #set.members > 1 and set.members[set.primary].ref
    for _, portion in ipairs(clips.editable_portions(L.portions)) do
      local colour = paw.draw.part_colour(api.part_get(portion.part))
      local hue = portion == L.portions[1] and L.hue or paw.draw.hue(colour)
      local shown, places = portion.clip:notes(
        {
          from = L.from - portion.offset,
          to = L.to - portion.offset,
          low = L.low,
          high = L.top,
        }
      )
      -- The notes insert mode's pencil holds show where it has them; each
      -- note's own bend shows on it.
      local held = paw.roll_draw.hidden(portion.id) or {}
      local moves = #shown > 0 and paw.roll_draw.moves_of(portion.clip) or nil
      local ids: {integer: boolean} = named and named[portion.id] or {}
      local dropped = host and #shown > 0 and host.dropped(view, portion) or {}
      for k, note in ipairs(shown) do
        if not held[note.id] then
          local place, start = places[k], note.start + portion.offset
          local at_cursor = L.under_portion and L.under_portion.id == portion.id and place == L.under_place
          local member = ids[note.id]
            and (first and first.owner == portion.id and first.id == note.id and "primary" or "member") or nil
          local style = at_cursor and "NoteCursor"
            or member == "primary" and "VisualPrimary"
            or member and "Visual"
            or paw.draw.note_style(hue, note.velocity)
          -- Long enough notes say which they are, or the articulation
          -- (MIDI 2.0 attribute) they carry.
          local tag = note.attr and paw.attr.tag(note.attr)
          local bend, bend_at: number, number
          if moves then
            bend, bend_at = paw.roll_draw.bend_of(moves, note)
          end
          local at = L.axis:exact(start)
          local hit: NoteHit = {
            kind = "note",
            clip = portion.id,
            place = place,
            pitch = note.pitch,
            start = start,
            length = note.length,
          }
          local mark: NoteMark = {
            label = tag or (note.lyric ~= nil and note.lyric ~= "" and note.lyric) or music.name(note.pitch),
            style = style,
            color = colour,
            velocity = note.velocity,
            selected = member and true or nil,
            member = member,
            cursor = at_cursor or nil,
            key = "note:" .. portion.id .. ":" .. place,
            bend = bend,
            bend_at = bend_at,
            late = at - axis.cell(at) >= 0.5 or nil,
            dropped = dropped[note.id],
            hit = hit,
          }
          L.plane:mark("note", start, L.rank(note.pitch), note.length, 1, mark)
        end
      end
    end
  end
)

--- True if `list` holds `name`.
local function has(list: {string}, name: string): boolean
  for _, v in ipairs(list or {}) do
    if v == name then
      return true
    end
  end
  return false
end

ruler.row("chords", {priority = 5, hidden = true, glyphs = {}, styles = {}})

marks.namespace(
  "roll.chords",
  {
    sight = false,
    priority = 5,
    glyphs = {sign = "▏"},
    styles = {chord = "RulerChord", edge = "RulerChordEdge"},
    source = function(ctx: contracts.RulerContext): {contracts.RulerMark}
      local out: {contracts.RulerMark} = {}
      if ctx.view ~= "pianoroll" or not opt.chords then
        return out
      end
      local own_row = has(ctx.rows, "chords")
      for _, c in ipairs(paw.harmony.chords(ctx.left, ctx.right, true)) do
        local label = paw.harmony.label(c)
        if label ~= "" then
          out[#out + 1] = {
            beat = c.at,
            label = label,
            sign = own_row and ctx.glyphs.sign or nil,
            style = own_row and ctx.styles.edge or ctx.styles.chord,
            label_style = ctx.styles.chord,
            row = own_row and "chords" or nil,
            over = not own_row and "bars" or nil,
          }
        end
      end
      return out
    end,
  }
)

marks.namespace(
  "roll.clips",
  {
    sight = false,
    priority = 15,
    glyphs = {start = "[", stop = "]"},
    styles = {edge = "RulerChordEdge"},
    source = function(ctx: contracts.RulerContext): {contracts.RulerMark}
      local out: {contracts.RulerMark} = {}
      if ctx.view ~= "pianoroll" then
        return out
      end
      for _, portion in ipairs(clips.portions()) do
        local c = portion.clip:get()
        out[#out + 1] = {beat = c.start, sign = ctx.glyphs.start, style = ctx.styles.edge}
        out[#out + 1] = {beat = c.start + c.length, sign = ctx.glyphs.stop, style = ctx.styles.edge, edge = true}
      end
      return out
    end,
  }
)

-- The row of tools -------------------------------------------------------------------

-- The grids the row of tools offers, as `:grid` takes them.
view.grids = {
  {"1/1", 4},
  {"1/2", 2},
  {"1/4", 1},
  {"1/8", 0.5},
  {"1/16", 0.25},
  {"1/32", 0.125},
  {"1/8 triplet", 1 / 3},
  {"1/16 triplet", 1 / 6},
}

--- The tools the pointer reaches without keys, in order: `{ name, text,
--- tip, on, menu, act }` each (`menu` for one that opens a menu).
local function tool_list(self: PianoRoll, titled: boolean): {ToolButton}
  local grid_text = statusline.grid_text
  local list: {ToolButton} = {
    {
      name = "parts",
      text = "Parts",
      tip = "the parts whose notes show behind these, and the clips edited together (also :roll.parts)",
    },
    {
      name = "grid",
      text = "Grid " .. timegrid.label_of(self:time_grid(), self.tick),
      menu = true,
      tip = "the grid notes snap to and the lines it draws (also :grid)",
    },
    {
      name = "snap",
      text = "Snap",
      on = opt.snap,
      tip = "snap to the grid: notes land on it (Shift while dragging leaves it)",
    },
    {
      name = "length",
      text = "Note " .. grid_text(self:step_length()),
      menu = true,
      tip = "the length a click gives a note; drawing a note sets it",
    },
    {
      name = "quantize",
      text = "Quantize",
      tip = "the chosen notes, or all of them, start on the grid (also :notes.quantize)",
    },
    {
      name = "step",
      text = "Step",
      on = paw.roll_draw.stepping(),
      tip = "step input (I): notes played on a MIDI keyboard go in at the cursor, one undo step; Esc writes them",
    },
    {
      name = "list",
      text = "List",
      tip = "the event list: every note and controller move of the clip, a row each (also E)",
    },
  }
  for _, t in ipairs(self:toolbar()) do
    list[#list + 1] = {name = "layer", act = t.act, text = t.label, on = t.on, tip = t.tip}
  end
  list[#list + 1] = {
    name = "zoom_out", text = "-", tip = "zoom out in time (Ctrl and the wheel zoom where the pointer is)"
  }
  list[#list + 1] = {name = "zoom_in", text = "+", tip = "zoom in in time"}
  if titled then
    list[#list + 1] = {
      name = "window",
      text = "Window",
      tip = "the piano roll in a window of its own, in a graphical frontend (also :view.window)",
    }
    list[#list + 1] = {name = "close", text = "x", tip = "close the piano roll"}
  end
  return list
end

--- The tools as buttons on a row of `buf` from column `x`; each a button
--- whose hit region names it (paw/views/pianoroll_mouse.tl). Returns the
--- columns they take; with `measure`, draws nothing.
local function place_tools(buf: Buf, list: {ToolButton}, x: integer, measure?: boolean): integer
  local from = x
  local caret = opt.ascii and "v" or "▾"
  for _, t in ipairs(list) do
    local text = " " .. t.text .. (t.menu and " " .. caret or "") .. " "
    local w = api.str_width(text)
    if x + w > buf.width then
      break
    end
    if not measure then
      local hit: ToolHit = {kind = "tool", name = t.name, act = t.act, tip = t.tip}
      local mark: ButtonMark = {
        text = text,
        on = t.on or nil,
        menu = t.menu or nil,
        style = "PartInfo",
        on_style = "TitleBarFocus",
        label = t.text,
        hit = hit,
      }
      buf:mark("button", x, 0, w, 1, mark)
    end
    x = x + w + 1
  end
  return x - from
end

--- The set of visual mode, or what insert mode is doing: said where the
--- tools are, as `3 notes 3/3 · 5.1.00 – 5.3.00`.
local function said_now(clip: objects.Clip, ctx: contracts.RenderContext): string
  if ctx.focused and paw.keymap.mode == "i" then
    return paw.roll_draw.status()
  end
  local set = ctx.focused and selections.get()
  local span = selections.span(set)
  if not span then
    return ""
  end
  local start = clip:get().start
  return selections.chip(set)
    .. " · "
    .. paw.time.format(start + span.c0)
    .. " – "
    .. paw.time.format(start + span.c1)
end

--- The tools under the title, on a row of their own (`buf`), where the
--- panel is not wide enough for them in its title: then what the pointer
--- has chosen, or what insert mode is doing.
function view.draw_tools(self: PianoRoll, buf: Buf, clip: objects.Clip, ctx: contracts.RenderContext)
  buf:fill(0, 0, buf.width, 1, " ", "Ruler")
  local x = 1 + place_tools(buf, tool_list(self, false), 1)
  local said = said_now(clip, ctx)
  if said and said ~= "" and buf.width - x > 6 then
    buf:text(x + 1, 0, util.fit(said, buf.width - x - 2), "RulerChordEdge")
  end
end

--- The tools at the right end of the title row (`buf`, the row): the
--- columns they take, from the right edge; with `measure`, draws nothing.
function view.title_tools(self: PianoRoll, buf: Buf, measure?: boolean): integer
  local list = tool_list(self, true)
  local w = place_tools(buf, list, 0, true)
  local x = math.max(0, buf.width - w)
  if not measure then
    place_tools(buf, list, x)
  end
  return w
end

-- Drawing -----------------------------------------------------------------------------

--- What the kernel's frame keeps of the lanes of a window: the lanes
--- placed (`paw.editor.lanes.key`) and whether the seat that draws shows
--- pixels under the cells, which the kept frame has drawn or not drawn.
local function lanes_key(self: PianoRoll, clip: objects.Clip): string
  return lanes.key(self:lanes(clip)) .. (paw.ui.can_picture(true) and " pixels" or "")
end

--- The rows of the ruler of a window `h` rows tall on `clip`: its own
--- (`rulerrows`), else the bars, and the chords on a row of their own at
--- 30 rows or more when `paw.opt.chords` asks for them. Then each row of
--- `view.ruler_row` that is active for the clip.
local function ruler_rows(self: PianoRoll, h: integer, clip: objects.Clip): {string}
  local own = self.rulerrows or ((h >= 30 and opt.chords) and {"bars", "chords"} or {"bars"})
  local out: {string} = {}
  for i, name in ipairs(own) do
    out[i] = name
  end
  for _, row in ipairs(view.ruler_rows) do
    local ok, on = pcall(row.active, clip) as (boolean, boolean)
    if ok and on and not has(out, row.name) then
      out[#out + 1] = row.name
    end
  end
  return out
end

--- The time of the ruler of the roll, in beats of the song: the rows of
--- the window, and its marks for the roll alone.
local function ruler_time(self: PianoRoll, h: integer, clip: objects.Clip): contracts.RulerContext
  local ctx = paw.ruler.time()
  ctx.here = function(beat: number): number return beat end
  ctx.from, ctx.to = nil, nil
  ctx.rows = ruler_rows(self, h, clip)
  ctx.view = "pianoroll"
  ctx.cursor = timegrid.beat(self.tick)
  return ctx
end

--- Whether the window shows the row of tools: in a graphical window, and
--- in the terminal after `\T`.
local function tools_shown(self: PianoRoll): boolean
  return self.tools_shown or paw.ui.scene_drawing or false
end

--- The sizes of the parts of a roll `w` by `h` that shows `clip`.
local function frame_of(self: PianoRoll, w: integer, h: integer, clip: objects.Clip): Frame
  local lo, hi = clips.span()
  local shown = tools_shown(self)
  local titled = shown and view.tools_in_title(w)
  local tools = shown and view.toolbar_rows(h, w) or 0
  local keys = view.keys_width(w)
  local bands = h >= 12 and view.active_bands(clip) or {}
  local time = ruler_time(self, h, clip)
  local places, ruler_lines = paw.ruler.places(time)
  ruler_lines = math.max(1, ruler_lines)
  local head = 1 + tools + ruler_lines + #bands
  -- A wide roll has a scroll bar through the pitches in a column of its own.
  local bar = titled and 1 or 0
  -- The grid's lines, and the keys on them: a key is `per` lines tall
  -- with the window's vertical zoom (paw/vzoom.tl).
  local per = roll_window.per()
  local legend = h >= 12 and self.stack_host and self.stack_host.legend(self) and 1 or 0
  local placed = lanes.place(self:lanes(clip), h, h - head - LANE_ROOM - legend)
  local vel = lanes.rows(placed)
  local grid_h, tw = h - head - vel - legend, w - keys - bar
  return {
    w = w,
    h = h,
    clip = clip.id,
    geometry = {
      rows = math.max(1, math.floor(grid_h / per)),
      lines = grid_h,
      per = per,
      zoom = roll_window.zoom(),
      keys = keys,
      head = head,
      vel = vel,
      lanes = placed,
    },
    tools = tools,
    titled = titled,
    ruler = time,
    places = places,
    ruler_lines = ruler_lines,
    bands = bands,
    bar = bar,
    tw = tw,
    time = view:time_grid(),
    origin = timegrid.tick(clip:get().start),
    lo = lo,
    hi = hi,
    legend = legend,
    lanes_key = lanes_key(self, clip),
  }
end

--- True when a layout cannot show one row of pitch or one column of the
--- grid. A larger window shows the part of the grid that fits.
local function too_small(f: Frame): boolean
  return f.tw < 1 or f.geometry.lines < f.geometry.per
end

--- The pitches with a note in the clips edited, and with a note of what
--- they play when the look shows it (the kernel's pitch map).
local function used_pitches(): {integer: boolean}
  return roll_window.used(roll_window.window())
end

--- The map of the pitches of the window to its rows (paw/roll_window.tl):
--- `shown` rows on screen, the row of `top` at the top where it can be,
--- and the row of `cursor` on screen.
local function map_of(shown: integer, top?: integer, cursor?: integer): roll_window.Map
  return roll_window.map(roll_window.window(), shown, top, cursor)
end

--- The cells for each beat that fit `beats` in `width` columns: the
--- largest of 16, 8, 4, 2 and 1.
local function fit_zoom(width: integer, beats: number): number
  for _, zoom in ipairs({16, 8, 4, 2}) do
    if zoom * beats <= width then
      return zoom
    end
  end
  return 1
end

--- At open and on `zx` (`fit_next`): the zoom that shows the clips whole,
--- and the folds of the window that fit their notes in its rows, with
--- the top row over the highest note (paw/roll_window.tl, `fit`).
local function fit(self: PianoRoll, f: Frame)
  if not self.fit_next then
    return
  end
  self.fit_next = nil
  local g = f.geometry
  g.zoom = fit_zoom(f.tw, f.hi - math.min(0, f.lo))
  local folds, top = roll_window.fit(used_pitches(), g.rows)
  local win = roll_window.window()
  if win then
    roll_window.set_folds(win, folds)
    roll_window.set_zoom(win, g.zoom)
  end
  self.top = top or self.top
end

--- The rows and the time of a layout from the state of the window as it
--- is: the map at the window's top row with the cursor's row on screen,
--- the beats shown and the time axis at the scroll. It writes only `f`.
local function lay_rows(self: PianoRoll, f: Frame)
  local g = f.geometry
  g.map = map_of(g.rows, self.top, self.pitch)
  g.span = axis.new(self.scroll, g.zoom):beats(f.tw)
  g.axis = axis.new(self.scroll, g.zoom)
end

--- Keep the cursor on screen: on a row that shows, with the rows of the
--- layout's map, and, unless another window leads this one's time
--- (`timebind`), in the beats shown.
local function keep_cursor(self: PianoRoll, f: Frame, ctx: contracts.RenderContext)
  local g = f.geometry
  local span, zoom, map = g.span, g.zoom, g.map
  self.pitch = map:open(self.pitch)
  self.top = map:top()
  local jumped = paw.keymap.jump_serial() ~= self.seen_jump
  self.seen_jump = paw.keymap.jump_serial()
  if not ctx.follower then
    local beat = timegrid.beat(self.tick - f.origin)
    local _, cell_end = motion.cell(self.tick, f.time)
    local width = timegrid.beat(cell_end - self.tick)
    local to = paw.draw.jump_scroll(axis.new(self.scroll, zoom), beat, span, jumped)
    if to then
      self.scroll = math.floor(to)
    elseif beat < self.scroll then
      self.scroll = math.floor(beat)
    elseif beat >= self.scroll + span - width then
      self.scroll = math.ceil(beat - span + 1)
    end
  end
  self.scroll = math.max(math.min(0, math.floor(f.lo)), self.scroll)
  g.axis = axis.new(self.scroll, zoom)
end

--- Lay out a window of the roll `w` by `h` before its draw: a fit that
--- waits (`fit_next`), and the cursor kept on screen. The one step of a
--- draw that changes the window's state. The draw reads the layout
--- (`self.frame`) and changes nothing.
function view:settle(w: integer, h: integer, ctx: contracts.RenderContext)
  local self = self as PianoRoll
  local clip = self:clip()
  if not clip then
    self.frame = nil
    return
  end
  local f = frame_of(self, w, h, clip)
  self.frame = f
  if too_small(f) then
    return
  end
  follow_compass(self)
  fit(self, f)
  lay_rows(self, f)
  keep_cursor(self, f, ctx or {})
  self.geometry = f.geometry
  if self.opened == "" then
    self.opened = stands(self)
  end
end

--- The layout that the window's settle made for a draw in `buf`, else
--- one made now from the state as it is, which it does not change.
local function laid_out(self: PianoRoll, buf: Buf, clip: objects.Clip): Frame
  local f = self.frame
  if f and f.w == buf.width and f.h == buf.height and f.clip == clip.id then
    return f
  end
  f = frame_of(self, buf.width, buf.height, clip)
  if not too_small(f) then
    lay_rows(self, f)
  end
  return f
end

--- The header, one row: the part and the clip (and how many more clips
--- are edited), the folds of the window, and on the right the note at the
--- cursor (its pitch, its place and its velocity) and the grid. In insert
--- mode, what the keys enter. The tools go at the right of the row in a
--- wide graphical window, and on a row of their own under it with `\T`.
local function draw_title(
  self: PianoRoll, buf: Buf, f: Frame, clip: objects.Clip, c: types.Clip, ctx: contracts.RenderContext
)
  local w = f.w
  local part_name = (api.part_get as function(integer, string): string)(c.part, "name")
  local portions = #clips.ids()
  local beat = timegrid.beat(self.tick)
  local note = self:note_at(self.pitch, timegrid.beat(self.tick - f.origin))
  local sung = note and note.lyric ~= nil and note.lyric ~= "" and note.lyric .. " " or ""
  local right = string.format(
    "%s%s %s%s · %s",
    sung,
    music.name(self.pitch),
    paw.time.format(beat),
    note and " v" .. note.velocity or "",
    timegrid.label_of(self:time_grid(), self.tick)
  )
  local takes, take_here: string, string
  if self.takes_label then
    takes, take_here = self:takes_label(c)
  end
  if take_here then
    right = string.format(
      "%s%s %s%s · %s · %s",
      sung,
      music.name(self.pitch),
      paw.time.format(beat),
      note and " v" .. note.velocity or "",
      take_here,
      timegrid.label_of(self:time_grid(), self.tick)
    )
  end
  local title_row = buf:sub(0, 0, w, 1)
  local reserve = f.titled and self:title_tools(title_row, true) or 0
  if f.titled then
    right = said_now(clip, ctx)
  end
  local win = roll_window.window()
  local stack = self.stack_host and self.stack_host.label(self, c)
  paw.ui.titlebar(
    buf,
    {
      focused = ctx.focused,
      name = (editor.in_place(win) and editor.path(clip, win) or string.format("%s › %s", part_name, c.name))
        .. (stack and " " .. stack or "")
        .. (portions > 1 and not takes and string.format(" +%d", portions - 1) or "")
        .. (takes and " · " .. takes or "")
        .. (self.singer_label and self:singer_label(c) and " · " .. self:singer_label(c) or ""),
      context = roll_rows.label(roll_window.folds(win), f.geometry.map.rows),
      right = right ~= "" and right or nil,
      reserve = reserve,
    }
  )
  if ctx.focused and paw.keymap.mode == "i" and not f.titled then
    local text = " " .. paw.roll_draw.label() .. " "
    buf:text(math.max(0, w - api.str_width(text) - 1), 0, text, "RulerInsert")
  end
  if f.titled then
    self:title_tools(title_row)
  end
  if f.tools > 0 then
    self:draw_tools(buf:sub(0, 1, w, 1), clip, ctx)
  end
end

--- The rows over the grid: the ruler of the roll, drawn by the
--- compositor of the arrange view (paw/ruler.tl) on the beats of the
--- song, with the bars, the chords (on their own row or over the bars) and
--- the edges of the clips; then the bands. Returns the lines of the bars
--- and the beats, for the rows below.
local function draw_ruler(
  self: PianoRoll, buf: Buf, f: Frame, clip: objects.Clip, c: types.Clip
): {DrawModule.RulerLine}
  local g = f.geometry
  local w, head, keys, tw, span = f.w, g.head, g.keys, f.tw, g.span
  local top = 1 + f.tools
  local song = axis.new(c.start + self.scroll, g.zoom)
  local ctx = f.ruler
  ctx.axis, ctx.left, ctx.right = song, song.scroll, song.scroll + span
  buf:fill(0, top, w, f.ruler_lines, " ", "Ruler")
  buf:hit(0, top, w, f.ruler_lines, {kind = "ruler"})
  local win = roll_window.window()
  local comp = paw.ruler.compose(f.places, ctx, tw, "pianoroll", win and win.id or 0)
  paw.ruler.paint(buf:sub(keys, top, tw, f.ruler_lines), buf:sub(0, top, keys, f.ruler_lines), comp)
  for _, place in ipairs(f.places) do
    if place.row.name == "chords" then
      local key = paw.harmony.key(c.start + self.scroll, true)
      local name = (key.name:gsub(" major", ""):gsub(" minor", "m"))
      local label = #name + 4 <= keys - 1 and "key " .. name or name
      buf:text(0, top + place.y, label:sub(1, keys - 1), "RulerChordEdge")
    end
  end
  local lines: {DrawModule.RulerLine} = {}
  for _, line in ipairs(paw.draw.grid_lines(song, ctx.right)) do
    lines[#lines + 1] = {x = line.x, bar = line.bar ~= nil}
  end
  local bands = f.bands
  for i, band in ipairs(bands) do
    local y = head - 1 - #bands + i
    buf:fill(0, y, w, 1, " ", "Ruler")
    buf:text(0, y, util.fit(band.title or band.name, keys - 1), "RulerChordEdge")
    local ok, err = pcall(
      band.paint,
      buf:sub(keys, y, tw, 1),
      {
        clip = clip,
        data = c,
        from = self.scroll,
        to = self.scroll + span,
        zoom = g.axis.zoom,
        width = tw,
        lines = lines,
        x = function(beat: number): integer return g.axis:x_of(beat) end,
      } as BandContext
    ) as (boolean, string)
    if not ok then
      api.log("piano roll band " .. band.name .. ": " .. tostring(err), "warn")
    end
  end
  return lines
end

--- The lines of the grid between the beats, when zoomed in far enough to
--- see them: the lines of `paw.timegrid`, which start again at each bar
--- of the song and follow its meter and swing. They are the same on every
--- row: one line of text, drawn row by row. Nil when they do not show.
local function steps_line(f: Frame): string
  local g = f.geometry
  local ax, tw = g.axis, f.tw
  if not (ax:cells(1) >= 8 and timegrid.step_of(f.time) < 1) then
    return nil
  end
  local cells: {string} = {}
  for i = 1, tw do
    cells[i] = " "
  end
  local from = f.origin + timegrid.tick(ax.scroll)
  for _, t in ipairs(f.time:lines(from, from + timegrid.tick(g.span))) do
    local x = ax:x_of(timegrid.beat(t - f.origin))
    if x >= 0 and x < tw then
      cells[x + 1] = paw.draw.g.step
    end
  end
  return table.concat(cells)
end

--- The grid's rows, the lines of the beats and bars on them, and the
--- keyboard down the left: what the part's instrument calls its keys (a
--- drum, a keyswitch) is written on them, and the pitches `sounding` at the
--- cursor are lit.
local function draw_rows(
  self: PianoRoll, buf: Buf, roll: Buf, f: Frame, c: types.Clip, lines: {DrawModule.RulerLine}, sounding: {integer}
)
  local g = f.geometry
  local tw, per = f.tw, g.per
  local glyphs = paw.draw.g
  local steps = steps_line(f)
  local key_names = paw.plugins.key_names(c.part)
  local start_x, end_x = g.axis:x_of(f.lo), g.axis:x_of(f.hi)
  local names, labels: {{integer | string}}, {{integer | string}} = {}, {}
  local map, shown = g.map, {}
  for row = 0, g.rows * per - 1 do
    local entry = map:row(row // per)
    if not entry then
      break
    end
    if row % per == 0 then
      shown[#shown + 1] = {entry.pitch, entry.count}
    end
    local pitch = entry.pitch
    local black = music.is_black(pitch)
    local look = view.row_look(pitch, c.part) or {}
    if row % per == 0 and key_names[pitch] then
      names[#names + 1] = {pitch, key_names[pitch]}
    end
    if row % per == 0 and look.label then
      labels[#labels + 1] = {pitch, look.label, look.style}
    end
    roll:fill(0, row, tw, 1, " ", look.shade or (black and "RollRowBlack" or "RollRow"))
    if entry.count > 1 then
      roll:fill(0, row, tw, 1, " ", "RollOutside")
      for x = 0, tw - 1, 2 do
        roll:text(x, row, glyphs.gap, "RollOutside")
      end
    elseif steps then
      roll:text(0, row, steps, black and "RollStepBlack" or "RollStep")
    end
    local row_lines: {DrawModule.RulerLine} = entry.count > 1 and {} or lines
    for _, line in ipairs(row_lines) do
      roll:text(line.x, row, line.bar and glyphs.bar or glyphs.beat, line.bar and "RollBar" or "RollBeat")
    end
    -- Before and past the clips, the grid goes on, shaded.
    local outside = black and "RollOutsideBlack" or "RollOutside"
    if start_x > 0 then
      roll:fill(0, row, math.min(tw, start_x), 1, nil, outside)
    end
    if end_x < tw then
      roll:fill(math.max(0, end_x), row, tw, 1, nil, outside)
    end
  end
  local keyboard: KeyboardMark = {
    top = map:top(),
    rows = map:folded() and shown or nil,
    per = per,
    cursor = self.pitch,
    names = names,
    labels = labels,
    sounding = sounding,
    hit = {kind = "keys"},
  }
  buf:mark("keyboard", 0, g.head, g.keys, g.lines, keyboard)
end

--- The playhead is a thin line on the beat's left edge, under the notes,
--- with a cap on the ruler: one that starts where it stands is drawn
--- whole, from where it starts. A window moves it as the song plays, at
--- the tempo of the roll where the playhead is now.
local function draw_playhead(self: PianoRoll, buf: Buf, f: Frame, c: types.Clip)
  local g = f.geometry
  local t = api.transport_get()
  local song = paw.time.song_beat
  local here = paw.time.local_beat(t.position)
  local cells = g.axis:cells(here - c.start - self.scroll)
  local per = g.axis:cells(1 / 64) / (song(here + 1 / 64) - t.position)
  local playhead: PlayheadMark = {
    at = t.position,
    recording = t.recording or nil,
    from = t.position - cells / per,
    per = per,
    lo = song(c.start + f.lo),
    hi = song(c.start + f.hi),
    bind = "position",
  }
  buf:mark("playhead", g.keys, 1 + f.tools, f.tw, g.lines + g.head - 1 - f.tools, playhead)
end

--- The style of the roll's cursor: hollow without the keys, else the
--- color of the insert mode, of a cursor off the grid, or the plain one.
local function cursor_style(focused: boolean, inserting: boolean, off: boolean): string
  return cursor_focus.style(focused, inserting and "InsertCursor" or off and "CursorOff" or "RollCursor")
end

--- The cursor's cells: its first column, how many, and whether it is off
--- the grid. On the grid, the cells of its grid cell, up to the next line.
--- Off the grid, the one column that holds it, so that it never covers
--- two cells of the ruler.
local function cursor_cells(self: PianoRoll, f: Frame): integer, integer, boolean
  local ax, beat = f.geometry.axis, timegrid.beat(self.tick - f.origin)
  if motion.off(self.tick, f.time) then
    return ax:x_of(beat), 1, true
  end
  local _, to = motion.cell(self.tick, f.time)
  local x0, x1 = ax:range(beat, timegrid.beat(to - f.origin))
  return x0, x1 - x0, false
end

--- The selection of visual mode (a stretch of time, a block, or whole
--- pitches), and the cursor: on a note on the grid, the note shows it,
--- unless a selection or insert mode is under way. Off the grid, the
--- cursor is one column in `CursorOff`, over a note too.
local function draw_cursor(self: PianoRoll, roll: Buf, f: Frame, ctx: contracts.RenderContext, under_place: integer)
  local g = f.geometry
  local rows, per, ax, tw = g.rows, g.per, g.axis, f.tw
  local set = ctx.focused and selections.get()
  -- A selection of notes shows on the notes themselves.
  for i, member in ipairs(set and set.family == "ranges" and set.members or {}) do
    local selection = member.region
    local x0 = math.max(0, ax:x_of(selection.c0))
    local x1 = math.min(tw, ax:x_of(selection.c1))
    local y0 = math.max(0, g.map:offset(math.floor(selection.r1)))
    local y1 = math.min(rows - 1, g.map:offset(math.floor(selection.r0)))
    if selection.kind == "line" then
      x0, x1 = 0, tw
    elseif selection.kind == "char" then
      y0, y1 = 0, rows - 1
    end
    if x1 > x0 and y1 >= y0 then
      roll:mark(
        "selection",
        x0,
        y0 * per,
        x1 - x0,
        (y1 - y0 + 1) * per,
        {member = #set.members > 1 and i == set.primary and "primary" or "member"} as contracts.SelectionProps
      )
    end
  end
  local inserting = ctx.focused and paw.keymap.mode == "i"
  local cx, cw, off = cursor_cells(self, f)
  local style = cursor_style(ctx.focused, inserting, off)
  if not under_place or set or inserting or off then
    roll:fill(cx, g.map:cursor_line(self.pitch), cw, per, nil, style)
  end
end

--- Where the view is among the pitches, down its right side.
local function draw_scrollbar(buf: Buf, f: Frame)
  local g = f.geometry
  local x = g.keys + f.tw
  buf:fill(x, g.head, 1, g.lines, " ", "RollRowBlack")
  local hit: ScrollHit = {kind = "scrollbar", axis = "y"}
  local from, span, total = g.map:bar()
  local bar: ScrollbarMark = {axis = "y", from = from, span = span, total = total, hit = hit}
  buf:mark("scrollbar", x, g.head, 1, g.lines, bar)
end

--- The roll with no clip open: how to open one.
local function draw_empty(buf: Buf, ctx: contracts.RenderContext)
  paw.ui.titlebar(buf, {name = "Piano roll", focused = ctx.focused})
  buf:text(2, 2, "No clip open.", "Empty")
  local lead = "Put the cursor on a MIDI clip in the arrange view and press "
  buf:text(2, 3, lead, "Empty")
  buf:text(2 + #lead, 3, "<CR>", "EmptyKey")
end

--- Lines of text in the middle of the area `x, y, w, h` of `buf`, cut to
--- its width.
local function centered(buf: Buf, x: integer, y: integer, w: integer, h: integer, lines: {string})
  local top = y + math.max(0, (h - #lines) // 2)
  for i, line in ipairs(lines) do
    local text = util.fit(line, w)
    buf:text(x + math.max(0, (w - api.str_width(text)) // 2), top + i - 1, text, "Empty")
  end
end

--- The note grid of the window for the kernel, from its time grid `g`
--- (made now when not given): nil for a grid of frames or of seconds,
--- which Lua walks.
local function native_grid(g?: timegrid.Grid): types.RollGrid
  g = g or view:time_grid()
  local s = g.setting
  if s.kind == "note" then
    return {step = {num = s.num, den = s.den}, swing = g.swing, meter = g.meter as {types.GridMeter}}
  elseif s.kind == "bar" then
    return {bars = s.bars or 1, meter = g.meter as {types.GridMeter}}
  end
end

--- The layers that the painter of the kernel draws: the notes, and
--- behind them the notes of other parts, what the stacks play and the
--- takes.
local KERNEL_LAYERS: {string: boolean} = {
  context = true, stack = true, takes = true, notes = true, ["pitch lines"] = true
}

--- Why the painter of the kernel cannot draw the window of `f`, or nil.
local function kernel_decline(self: PianoRoll, f: Frame, time: types.RollGrid): string
  if f.geometry.vel > 0 and not self.lane_host then
    return "lanes under the grid"
  end
  if paw.roll_draw.active() then
    return "notes being drawn"
  end
  if #view.row_providers > 0 then
    return "rows that a module names"
  end
  if not time then
    return "a grid of frames or seconds"
  end
end

--- Where the cursor and the ranges of visual mode are, for the painter
--- of the kernel (`draw_cursor`). The note under the cursor shows it; the
--- cells of the cursor show too in a selection, in insert mode and off
--- the grid.
local function kernel_cursor(self: PianoRoll, f: Frame, ctx: contracts.RenderContext, start: number): types.RollCursorAt
  local g = f.geometry
  local rows, per, ax, tw = g.rows, g.per, g.axis, f.tw
  local set = ctx.focused and selections.get()
  local ranges: {types.RangeFill} = {}
  for i, member in ipairs(set and set.family == "ranges" and set.members or {}) do
    local selection = member.region
    local x0 = math.max(0, ax:x_of(selection.c0))
    local x1 = math.min(tw, ax:x_of(selection.c1))
    local y0 = math.max(0, g.map:offset(math.floor(selection.r1)))
    local y1 = math.min(rows - 1, g.map:offset(math.floor(selection.r0)))
    if selection.kind == "line" then
      x0, x1 = 0, tw
    elseif selection.kind == "char" then
      y0, y1 = 0, rows - 1
    end
    if x1 > x0 and y1 >= y0 then
      local primary = #set.members > 1 and i == set.primary
      ranges[#ranges + 1] = {
        x = x0,
        y = y0 * per,
        w = x1 - x0,
        h = (y1 - y0 + 1) * per,
        style = primary and "VisualPrimary" or "Visual",
      }
    end
  end
  local _, under_place, under_portion = self:note_at(self.pitch, timegrid.beat(self.tick - f.origin))
  local inserting = ctx.focused and paw.keymap.mode == "i"
  local cx, cw, off = cursor_cells(self, f)
  return {
    pitch = self.pitch,
    beat = timegrid.beat(self.tick) - start,
    line = g.map:cursor_line(self.pitch),
    x = cx,
    w = cw,
    style = cursor_style(ctx.focused, inserting, off),
    shown = not under_place or (set and true or false) or inserting or off,
    note = under_place and {clip = under_portion.id, place = under_place} or nil,
    ranges = ranges,
  }
end

--- The notes of the selection of visual mode, for the painter of the
--- kernel (the layer `notes`).
local function kernel_chosen(): {types.ChosenNote}
  local set = paw.ui.focused == "pianoroll" and selections.get()
  local first = set and set.kind == "note" and #set.members > 1 and set.members[set.primary].ref
  local chosen: {types.ChosenNote} = {}
  for clip, ids in pairs(selections.notes(set) or {}) do
    for id in pairs(ids) do
      chosen[#chosen + 1] = {clip = clip, id = id, primary = first and first.owner == clip and first.id == id or nil}
    end
  end
  return chosen
end

--- Let the painter of the kernel draw the keys, the grid and the notes of
--- the window, the cursor over them and the playhead (`paw.api.roll_paint`).
--- Gives the notes that it drew, for their hits; nil when the view draws
--- the window, with the reason in `kernel_declined`.
local function kernel_roll(
  self: PianoRoll, buf: Buf, f: Frame, clip: objects.Clip, c: types.Clip, ctx: contracts.RenderContext, at_beat: number
): {types.NoteDrawn}, {integer}
  self.kernel_declined = nil
  local win = roll_window.window()
  if not (self.kernel_paints and win) or paw.ui.scene_drawing then
    return nil
  end
  local portions = clips.portions()
  local time = native_grid()
  local declined = kernel_decline(self, f, time)
  if declined then
    self.kernel_declined = declined
    return nil
  end
  local g = f.geometry
  local b = buf
  local names: {types.KeyName} = {}
  for pitch, name in pairs(paw.plugins.key_names(c.part)) do
    names[#names + 1] = {pitch = pitch, name = name}
  end
  local host = view.stack_host
  local look = host and host.look(self) or "notes"
  local list: {types.RollPortion} = {}
  for i, portion in ipairs(portions) do
    list[i] = {
      clip = portion.id,
      offset = portion.offset,
      ink = look ~= "notes" and host.ink(self, portion) or nil,
      locked = portion.locked and true or nil,
    }
  end
  local ghost_take, notice: types.RollGhostTake, types.RollNotice
  if self.takes_shown then
    ghost_take, notice = self:takes_shown(portions[1], f.tw, g.rows * g.per)
  end
  local legend: types.RollLegend
  if f.legend > 0 then
    legend = {place = {x = b.x, y = b.y + f.h - 1, w = f.w, h = 1}, entries = host.legend_entries(self, f.w)}
  end
  local shown_lanes: {types.RollLane}
  if self.lane_host then
    local why: string
    shown_lanes, why = self.lane_host.kernel(
      self, clip, g.lanes or {}, g.keys, ctx.focused, b.x, b.y + g.head + g.lines, buf.width, f.tw
    )
    if why then
      self.kernel_declined = why
      return nil
    end
  end
  local cursor = kernel_cursor(self, f, ctx, c.start)
  local painted = api.roll_paint(
    {
      window = win.id,
      grid = {x = b.x + g.keys, y = b.y + g.head, w = f.tw, h = g.lines},
      keys = g.keys,
      ruler = b.y + 1 + f.tools,
      clip = {x = b.cx, y = b.cy, w = b.cw, h = b.ch},
      per = g.per,
      zoom = g.zoom,
      scroll = self.scroll,
      start = c.start,
      place = paw.time.window(),
      lo = f.lo,
      hi = f.hi,
      top = g.map:top(),
      rows = g.rows,
      time = time,
      portions = list,
      chosen = kernel_chosen(),
      cursor = cursor,
      names = names,
      sounding = (clips.sounding(at_beat, true)),
      context = clips.context_ask(),
      lanes = shown_lanes,
      stack = look ~= "notes" and look as types.RollStackLook or nil,
      legend = legend,
      ghost_take = ghost_take,
      notice = notice,
      lines = pitch_lines(c, self.scroll, self.scroll + g.span),
    },
    paw.ui.live_drawing()
  )
  if painted.declined then
    self.kernel_declined = painted.declined
    return nil
  end
  paw.ui.kernel_live(painted.live)
  return painted.notes, painted.lanes_left or {}
end

--- Draw the roll of the active clip, part by part, as the layout `f`
--- places it. It reads the state of the window and changes none of it.
local function draw_roll(self: PianoRoll, buf: Buf, clip: objects.Clip, ctx: contracts.RenderContext, f: Frame)
  local c = clip:get()
  local g = f.geometry
  if too_small(f) then
    paw.ui.titlebar(buf, {name = c.name, focused = ctx.focused})
    centered(
      buf,
      0,
      1,
      f.w,
      f.h - 1,
      {
        string.format("The piano roll needs %d by %d.", f.w - f.tw + 1, g.head + g.vel + g.per),
        string.format("This window is %d by %d.", f.w, f.h),
        "<C-w>o makes it the only window.",
      }
    )
    return
  end
  local at_beat = timegrid.beat(self.tick - f.origin)
  draw_title(self, buf, f, clip, c, ctx)
  local lines = draw_ruler(self, buf, f, clip, c)
  local roll = buf:sub(g.keys, g.head, f.tw, g.lines)
  local drawn, lanes_left = kernel_roll(self, buf, f, clip, c, ctx, at_beat)
  if not drawn then
    draw_rows(self, buf, roll, f, c, lines, (clips.sounding(at_beat)))
    draw_playhead(self, buf, f, c)
  end

  -- The grid as a plane: beats along from the left edge, a row a pitch
  -- down from the top. What the layers mark on it a window paints where
  -- it is; a press on its empty part is on the grid.
  local plane = buf:plane(
    g.keys,
    g.head,
    f.tw,
    g.lines,
    {
      key = "roll",
      hit = {kind = "grid"},
      x = {domain = "beat", from = self.scroll, per = g.zoom},
      y = {domain = "pitch", from = g.map:rank(g.map:top()) + 1, per = -g.per},
    }
  )

  -- The layers, back to front. Only what is on screen crosses over from the core.
  local _, under_place, under_portion = self:note_at(self.pitch, at_beat)
  local scroll, rows, per, map = self.scroll, g.rows, g.per, g.map
  local ax = g.axis
  local L: Layer = {
    roll = roll,
    ruler = buf:sub(g.keys, 1 + f.tools, f.tw, 1),
    plane = plane,
    clip = clip,
    data = c,
    scroll = scroll,
    from = scroll,
    to = scroll + g.span,
    top = map:top(),
    low = map:low(),
    rows = rows,
    per = per,
    zoom = ax.zoom,
    axis = ax,
    width = f.tw,
    focused = ctx.focused,
    portions = clips.portions(),
    hue = paw.draw.hue(paw.draw.colour_of(c.part)),
    under_place = under_place,
    under_portion = under_portion,
    x = function(beat: number): integer return ax:x_of(beat) end,
    row = function(pitch: integer): integer return map:line(pitch) end,
    rank = function(pitch: integer): number return map:rank(pitch) end,
  }
  local writes = BufClass.writes
  if drawn then
    buf:hit(0, g.head, g.keys, g.lines, {kind = "keys"})
    for _, n in ipairs(drawn) do
      local hit: NoteHit = {
        kind = "note", clip = n.clip, place = n.place, pitch = n.pitch, start = n.start, length = n.length
      }
      plane:hit(n.start, map:rank(n.pitch), n.length, 1, hit)
    end
    paint_layers(L, KERNEL_LAYERS)
  else
    paint_layers(L)
  end

  if self.lane_host then
    self.lane_host.draw(self, buf, L, lines, drawn ~= nil, lanes_left)
  end
  if f.legend > 0 and not drawn then
    self.stack_host.draw_legend(self, buf:sub(0, f.h - 1, f.w, 1))
  end
  if not drawn then
    draw_cursor(self, roll, f, ctx, under_place)
  end
  if #L.portions == 1 and c.note_count == 0 then
    local cursor_y = map:cursor_line(self.pitch)
    local above = cursor_y >= g.lines - cursor_y - g.per
    local hint_y = math.floor(util.clamp(above and 0 or cursor_y + g.per, 0, g.lines))
    local height = math.floor(util.clamp(above and cursor_y or g.lines - hint_y, 0, g.lines - hint_y))
    centered(
      roll,
      0,
      hint_y,
      f.tw,
      height,
      {
        "No notes yet. i draws a note at the cursor,",
        "I enters notes from a MIDI keyboard, p pastes.",
      }
    )
  end
  self.moves = drawn and BufClass.writes == writes and paw.keymap.mode == "n" and f or nil
  if f.bar > 0 then
    draw_scrollbar(buf, f)
  end
end

function view:render(buf: Buf, ctx: contracts.RenderContext)
  local self = self as PianoRoll
  buf:fill(0, 0, buf.width, buf.height, " ", "Normal")
  local clip = self:clip()
  if clip then
    draw_roll(self, buf, clip, ctx, laid_out(self, buf, clip))
  else
    draw_empty(buf, ctx)
  end
end

--- Draw a move of the cursor alone on the frame drawn last
--- (`contracts.View.moved`): the title, the ruler, and the keys, the grid
--- and the cursor that the kernel paints (`paw.api.roll_moved`). False
--- when the window must be drawn whole: the kernel did not paint it, a
--- layer drew on it, or the window scrolls.
function view:moved(buf: Buf, ctx: contracts.RenderContext): boolean
  local self = self as PianoRoll
  local f = self.moves
  self.moves = nil
  local clip = self:clip()
  local win = roll_window.window()
  if not (f and clip and win and f.clip == clip.id and f.w == buf.width and f.h == buf.height) then
    return false
  end
  if lanes_key(self, clip) ~= f.lanes_key then
    return false
  end
  local scroll, top = self.scroll, self.top
  lay_rows(self, f)
  keep_cursor(self, f, ctx)
  if self.scroll ~= scroll or self.top ~= top then
    return false
  end
  local c = clip:get()
  draw_title(self, buf, f, clip, c, ctx)
  draw_ruler(self, buf, f, clip, c)
  local cursor = kernel_cursor(self, f, ctx, c.start)
  local painted = api.roll_moved(
    win.id,
    {
      cursor = cursor,
      sounding = clips.sounding(timegrid.beat(self.tick - f.origin), true),
      lanes = self.lane_host and self.lane_host.moved(self, clip, f.geometry.lanes or {}, ctx.focused, f.tw),
    }
  )
  if painted.declined then
    return false
  end
  self.moves = f
  return true
end

--- What a window of the roll shows besides what events announce (the
--- screen keeps the window while it is the same): its clip, its cursor,
--- its scroll, and whether a jump or another window moves its time.
function view:stamp(ctx: contracts.RenderContext): string
  local self = self as PianoRoll
  return table.concat(
    {
      tostring(self.clip_id),
      self.pitch,
      self.tick,
      tostring(self.top),
      self.scroll,
      tostring(self.length),
      tostring(self.fit_next),
      tostring(roll_window.zoom()),
      tostring(self.seen_jump == paw.keymap.jump_serial()),
      tostring(ctx.follower),
    } as {string | number},
    " "
  )
end

-- The cursor ---------------------------------------------------------------------------

--- Where the active clip starts, in ticks of the song: 0 with no clip.
function view:origin(): integer
  local clip = self:clip()
  return clip and timegrid.tick(clip:get().start) or 0
end

--- The cursor in the roll's beats: from the start of the active clip.
function view:beat(): number
  return timegrid.beat(self.tick - self:origin())
end

--- The grid of the roll's time: the setting of the note editors
--- (`paw.opt.note_grid`), with the meter and the swing of the song. Its
--- lines start again at each bar of the song. The folds and the scope of
--- the arrange view are not the roll's.
function view:time_grid(): timegrid.Grid
  return roll_window.grid()
end

--- The step of the roll's grid in beats, at beat `at` of the song.
function view:grid_step(at?: number): number
  return roll_window.step(nil, at)
end

--- Play the pitch under the cursor on the part of the clip it is in.
function view:audition(pitch?: integer)
  local portion = clips.target(self:beat())
  if portion then
    portion.clip:part():play_note(pitch or self.pitch, opt.velocity, 180)
  end
end

--- How far the cursor can go: the stretch of the clips edited.
function view:span(): number, number
  return clips.span()
end

--- Move the cursor by `by` units of `over` (rows, lines, pitches or
--- ticks), up or later when `by` is above 0, by the one rule of the kernel
--- (`paw.api.roll_move`) that the keys of the kernel run too. The cursor
--- stays in the stretch of the clips edited, which one step past the last
--- note ends, so that a selection can reach it. With `sound`, a new pitch
--- sounds. False when the kernel cannot move it: no clip is open, or the
--- move goes over lines of a grid of seconds or frames. In normal mode the
--- move asks for the frame of the move alone (`view:moved`), as a key of
--- the kernel does, and in the other modes the whole frame.
local function step(over: types.RollUnit, by: integer, sound: boolean): boolean
  local win = roll_window.window()
  local span: types.RollSpan
  if #paw.scope.levels(win) > 0 then
    local from, to = clips.span()
    span = {from = from, to = to}
  end
  local ask: types.RollMove = {
    step = {over = over, by = by},
    grid = native_grid(),
    span = span,
    velocity = sound and opt.velocity or nil,
  }
  if not api.roll_move(paw.layout.kept_window("pianoroll"), ask) then
    return false
  end
  if paw.keymap.mode == "n" then
    api.ui_moved()
  else
    api.ui_redraw()
  end
  return true
end

--- Put the cursor at the tick `at` of the song, in the stretch of the
--- clips edited. `want` becomes `at`, also when the stretch stops the
--- cursor before it (paw/motion.tl, rule 3).
function view:set_tick(at: integer)
  if self:clip() then
    step("ticks", timegrid.checked(at, "pianoroll.set_tick") - self.tick, false)
  end
end

--- Put the cursor at the tick `tick` of the song and on `pitch`, where
--- another window of the clip has its cursor (`paw.opt.editor_follow`).
function view:take_cursor(tick: integer, pitch: integer)
  self.tick, self.want = tick, tick
  self.pitch = pitch or self.pitch
end

--- A grid motion (`h`, `l`): `count` lines of the roll's grid later
--- (`dir` 1) or earlier (-1). From off the grid, the first step goes to
--- the line next to the cursor. Lua walks a grid of seconds or frames.
function view:move_time(dir: integer, count?: integer)
  if self:clip() and not step("lines", dir * (count or 1), false) then
    self:set_tick(motion.grid(dir, count or 1, self.tick, self:time_grid()))
  end
end

--- A move by rows to `pitch`: the cursor goes back to the tick that the
--- last move of time asked for, as far as the stretch of the clips lets
--- it (paw/motion.tl, rule 3).
function view:to_pitch(pitch: integer)
  step("pitches", pitch - self.pitch, false)
end

--- A move by rows (`j`, `k`): `dpitch` semitones up, or down. A new
--- pitch sounds.
function view:move_pitch(dpitch: integer)
  step("pitches", dpitch, true)
end

--- A move by rows over the folds of the window (`j`, `k`): `drow` rows
--- up, or down. A gap row is one row. A new pitch sounds.
function view:move_row(drow: integer)
  step("rows", drow, true)
end

view.kernel_paints = true

--- What the kernel needs of the focused window of the roll to run its
--- motions (paw/keymap/native.tl): nil while a float, a hover or a grab
--- is on, out of normal mode, with no clip open, or in a window with a
--- scope, whose clips and time Lua alone knows.
local function native_roll(): types.RollNative
  local ui = paw.ui
  if ui.focused ~= "pianoroll" or ui.overlaid() or paw.keymap.mode ~= "n" then
    return nil
  end
  local win = roll_window.window()
  if not (win and view.clip_id) or #paw.scope.levels(win) > 0 then
    return nil
  end
  local g = view:time_grid()
  return {
    grid = native_grid(g),
    velocity = opt.velocity,
    step = timegrid.step_of(g),
    custom_refusal = clips.custom_refusal(),
  }
end
native.roll = native_roll
native.roll_window = function(): integer return roll_window.window().id end

--- Fold the rows of pitch of the window (paw/roll_rows.tl), or fit them
--- and the time to the notes: `how` is "fit" (`zx`, with the time),
--- "close" (`zM`), "open" (`zR`), "toggle" (`za`) or "scale" (`zK`). A
--- fold is view state, never an undo step. Says what it did.
function view:fold(how: string)
  local win = roll_window.window()
  if not self:clip() or not win then
    paw.notify("no clip open in the piano roll", "warn")
    return
  end
  local used = used_pitches()
  local said: string
  if how == "fit" then
    self.fit_next, self.scroll, said = true, 0, "fit the time and the rows to the notes"
  elseif how == "close" then
    if next(used) == nil then
      paw.notify("zM hides the empty rows, and this clip has no notes", "warn")
      return
    end
    roll_window.set_folds(win, roll_rows.close_all(used))
    said = "hid every empty row"
  elseif how == "open" then
    roll_window.set_folds(win, nil)
    said = "opened every row"
  elseif how == "scale" then
    local key = paw.harmony.key(timegrid.beat(self.tick), true)
    roll_window.set_folds(win, roll_rows.scale(used, key.root, key.steps))
    said = "the rows of " .. key.name .. " and the rows with notes"
  else
    local folds, what = roll_rows.toggle(roll_window.folds(win), used, self.pitch)
    if not folds then
      paw.notify(what, "warn")
      return
    end
    roll_window.set_folds(win, folds)
    said = what
  end
  api.ui_redraw()
  paw.notify(said)
end

--- The columns per beat of the window: its own after a fit or a zoom,
--- else `paw.opt.note_zoom`.
function view:note_zoom(): number
  return roll_window.zoom()
end

--- Set the columns per beat of the window (`zoom` in the roll, the wheel
--- with Ctrl). Without a window, `paw.opt.note_zoom`.
function view:set_note_zoom(zoom: number)
  roll_window.set_zoom(nil, zoom)
  api.ui_redraw()
end

--- Show or hide the row of tools in the terminal (`\T`).
function view:toggle_tools()
  self.tools_shown = not self.tools_shown or nil
  api.ui_redraw()
  paw.notify(self.tools_shown and "the row of tools shows" or "the row of tools is hidden")
end

--- Set the rows of the window's ruler, from the top (`:roll.rulerrows`).
--- An empty list gives back the rows by the height of the window. Each
--- window keeps its own rows, and a change is not an undo step. Gives
--- false and why when a name is not a row of the ruler.
function view:set_rulerrows(rows: {string}): boolean, string
  for _, name in ipairs(rows) do
    if not ruler.rows:get(name) then
      return false, "the ruler has no row `" .. name .. "`"
    end
  end
  self.rulerrows = #rows > 0 and rows or nil
  api.ui_redraw()
  return true
end

--- Put the cursor somewhere without sounding the pitch; nil leaves that
--- part of it where it is. `beat` is in the roll's beats, and the cursor
--- can sit right at the end of the clips, where a selection or a deletion
--- may need to reach.
function view:set(pitch?: integer, beat?: number)
  if not self:clip() then
    return
  end
  if pitch then
    self.pitch = math.floor(util.clamp(pitch, 0, 127))
  end
  if beat then
    self:set_tick(self:origin() + timegrid.tick(beat))
  end
  api.ui_redraw()
end

--- The notes of the clips edited in the order they start, lower pitches
--- first within a chord, their starts in the roll's beats.
function view:ordered(): {clips.Note}
  if not self:clip() then
    return {}
  end
  -- One clip's are in the order the core keeps them in.
  return clips.notes()
end

--- The tick of the song of a beat of the roll.
local function song_tick(self: PianoRoll, beat: number): integer
  return self:origin() + timegrid.tick(beat)
end

--- The first of `n` places in order whose `tick_of` is after `at`, or
--- `n + 1`: a binary search, so that a motion on a long clip stays fast.
local function first_after(n: integer, tick_of: function(integer): integer, at: integer): integer
  local lo, hi = 1, n + 1
  while lo < hi do
    local mid = (lo + hi) // 2
    if tick_of(mid) > at then
      hi = mid
    else
      lo = mid + 1
    end
  end
  return lo
end

--- The edges of the takes and of the pieces of the comp (`self:edges()`).
local function edges_of(self: PianoRoll): {integer}
  return self.edges and self:edges() or {}
end

--- The first of `edges` (ticks in order) after `at` (`dir` 1) or before it
--- (-1), or nil.
local function edge_from(edges: {integer}, dir: integer, at: integer): integer
  if dir > 0 then
    for _, e in ipairs(edges) do
      if e > at then
        return e
      end
    end
  else
    for i = #edges, 1, -1 do
      if edges[i] < at then
        return edges[i]
      end
    end
  end
end

local note_motion: function(self: PianoRoll, dir: integer, count?: integer)

--- Go to the exact start of the next (`dir` 1) or previous (-1) note,
--- wherever its pitch is (paw/motion.tl, rule 2). In a chord, the lowest
--- pitch going on, the highest going back. An edge of a take or of a piece
--- of the comp is an object too: the cursor stops there on its row.
function view:to_note(dir: integer, count?: integer)
  if not self:clip() then
    return
  end
  local edges = edges_of(self)
  if #edges == 0 then
    return note_motion(self, dir, count)
  end
  for _ = 1, count or 1 do
    local from, pitch = self.tick, self.pitch
    local edge = edge_from(edges, dir, from)
    note_motion(self, dir, 1)
    local moved = self.tick
    if edge and ((moved - from) * dir <= 0 or (edge - moved) * dir < 0) then
      self.pitch = pitch
      self:set_tick(edge)
    end
  end
end

note_motion = function(self: PianoRoll, dir: integer, count?: integer)
  local function search(notes: {clips.Note}): integer, integer, integer
    local at, steps = self.tick, 0
    local function start(i: integer): integer
      return song_tick(self, notes[i].start)
    end
    local found: integer
    for _ = 1, count or 1 do
      local i = dir > 0 and first_after(#notes, start, at) or first_after(#notes, start, at - 1) - 1
      if i < 1 or i > #notes then
        break
      end
      found, at, steps = i, start(i), steps + 1
    end
    return found, at, steps
  end
  local here = timegrid.beat(self.tick) - self:clip().start
  local near = clips.notes(dir > 0 and {from = here, to = here + NEAR} or {from = here - NEAR, to = here + EPS})
  local notes = near
  local found, at, steps = search(near)
  if steps < (count or 1) then
    notes = self:ordered()
    found, at = search(notes)
  end
  if not found then
    -- Past the last note there is the end of the clips; before the first, their start.
    if dir > 0 then
      self:to_edge(-1)
    else
      self:set(nil, (self:span()))
    end
    return
  end
  self.pitch = notes[found].pitch
  self:set_tick(at)
end

--- Go to the last cell of the note under the cursor, or else of the next
--- one to end: the line before its end, or its start when it is shorter
--- than a step. Tells the keymap where the note ends (`paw.keymap.reach`).
function view:to_note_end(count?: integer)
  local notes = self:ordered()
  local lasts: {integer} = {}
  for i, n in ipairs(notes) do
    local finish = song_tick(self, n.start + n.length)
    lasts[i] = math.max(song_tick(self, n.start), motion.grid(-1, 1, finish, self:time_grid()))
  end
  local of_note: {integer: boolean} = {}
  for _, last in ipairs(lasts) do
    of_note[last] = true
  end
  local edge_last: {integer: integer} = {}
  for _, e in ipairs(edges_of(self)) do
    local last = motion.grid(-1, 1, e, self:time_grid())
    edge_last[last] = e
    lasts[#lasts + 1] = last
  end
  local to = motion.object(lasts, 1, count, self.tick)
  local edge = to and not of_note[to] and edge_last[to]
  if edge then
    self:set_tick(to)
    paw.keymap.reach = {at = self:beat(), to = timegrid.beat(edge - self:origin())}
    return
  end
  local staying = not to
  if staying then
    to = self.tick
  end
  local finish: number
  for i, n in ipairs(notes) do
    if lasts[i] == to and (not staying or n.pitch == self.pitch) then
      if not finish and not staying then
        self.pitch = n.pitch
      end
      finish = math.max(finish or 0, n.start + n.length)
    end
  end
  if not finish then
    return
  end
  self:set_tick(to)
  paw.keymap.reach = {at = self:beat(), to = finish}
end

--- Go `n` bars on, or back with a negative `n`, to where a bar starts.
function view:to_bar(n: integer)
  if not self:clip() then
    return
  end
  local at = timegrid.beat(self.tick)
  local bar = paw.time.bar_of(at)
  local to = n > 0 and bar + n or bar + n + (paw.tempo.is_bar_line(at) and 0 or 1)
  self:set_tick(timegrid.tick(paw.time.bar_start(math.max(1, to))))
end

--- Go to the first note (`dir` 1) or to the end of the clips (-1).
function view:to_edge(dir: integer)
  if not self:clip() then
    return
  end
  local lo, hi = self:span()
  if dir < 0 then
    return self:set(nil, hi)
  end
  local first = self:ordered()[1]
  if first then
    self:set(first.pitch, first.start)
  else
    self:set(nil, lo)
  end
end

--- Go to the pitch of the highest (`dir` 1) or lowest (-1) note: a move
--- by rows.
function view:to_extreme(dir: integer)
  local best: integer
  for _, n in ipairs(self:ordered()) do
    if not best or (n.pitch - best) * dir > 0 then
      best = n.pitch
    end
  end
  if best then
    self:to_pitch(best)
  end
end

-- Editing ------------------------------------------------------------------------------

--- Paste yanked notes `count` times one after another: after the note under
--- the cursor, or right at the cursor with `before`, or where the last paste
--- ended when nothing changed since. Notes yanked from clips that are edited
--- now go back into them; the rest go into the clip at the cursor. The rule
--- and the place of the last paste are the kernel's (`paw.api.roll_paste`).
function view:paste(value: EditModule.Yanked, before?: boolean, count?: integer)
  if not self:clip() then
    return
  end
  local spot: types.RollPasteSpot = {
    clips = paw.edit.roll.clips(clips.portions() as EditModule.Target),
    beat = self:beat(),
    pitch = self.pitch,
    step = self:grid_step(),
  }
  local pasted = api.roll_paste(value as types.Meta, before or false, count or 1, spot)
  if pasted.refused then
    error(pasted.refused, 0)
  end
  if pasted.beat then
    self:set(nil, pasted.beat)
  end
  for _, said in ipairs(pasted.said) do
    paw.notify(said.text, said.warn and "warn" or nil)
  end
end

-- The note length: what a click gives a note, and the step of step input.

--- How long a new note is: the note length, or a grid step when it is unset.
function view:step_length(): number
  return self.length or self:grid_step()
end

function view:set_step(length?: number)
  self.length = length
  api.ui_redraw()
end

--- The grid of the lane that has the focus, when it has one of its own
--- (a controller's curve): its rows are values and its columns beats of
--- the clip, as in the rows of pitch, so that one region has one scale.
local function lane_grid(): contracts.Grid
  return view.lane_host and view.lane_host.grid(view)
end

-- What modal editing works on: rows are pitches, which count upwards.
view.grid = {
  down = -1,
  get = function(): number, number
    local lane = lane_grid()
    if lane then
      return lane.get()
    end
    return view.pitch, view:beat()
  end,
  set = function(row: number, col: number)
    local lane = lane_grid()
    if lane then
      return lane.set(row, col)
    end
    view:set(row as integer, col)
  end,
  step = function(): number local lane = lane_grid(); return lane and lane.step() or view:grid_step() end,
  cell = function(col: number): number
    if lane_grid() then
      return col
    end
    local origin = view:origin()
    local _, to = motion.cell(origin + timegrid.tick(view.grid.stands(col)), view:time_grid())
    return timegrid.beat(to - origin)
  end,
  stands = function(col: number): number
    if lane_grid() then
      return col
    end
    return api.roll_stands(paw.edit.roll.clips(clips.portions() as EditModule.Target), col)
  end,
  offset = function(): integer
    if lane_grid() then
      return 0
    end
    return motion.offset(view.tick, view:time_grid())
  end,
  label = function(): string return timegrid.label_of(view:time_grid(), view.tick) end,
  time = true,
  origin = function(): number return timegrid.beat(view:origin()) end,
  part = function(): integer local clip = view:clip(); return clip and clip:part().id end,
  -- A selection takes in the note under its far end, as Vim's takes in the
  -- character under the cursor.
  extent = function(row: number, col: number): number
    if lane_grid() then
      return nil
    end
    local note = view:note_at(row as integer, col)
    if note then
      return note.start + note.length
    end
  end,
  --- Notes by the name of their pitch: `c` finds every C and C sharp, `c4`
  --- one key. A key with its octave that no note has is the row of that
  --- key, at the beat of the cursor.
  search = function(text: string): {contracts.GridHit}
    local hits: {contracts.GridHit} = {}
    for _, n in ipairs(view:ordered()) do
      if util.find_name(text, music.name(n.pitch)) == 1 then
        hits[#hits + 1] = {row = n.pitch, col = n.start}
      end
    end
    local key = #hits == 0 and music.pitch_word((text:gsub("^%^", ""):gsub("%$$", "")))
    if key and key.pitch then
      paw.notify(string.format("no note is %s: the cursor goes to its row", music.name(key.pitch)))
      hits[1] = {row = key.pitch, col = view:beat()}
    end
    return hits
  end,
}

--- Add a note at the cursor, or remove the one that is there.
function view:toggle_note()
  if not self:clip() then
    return
  end
  local beat = self:beat()
  local _, place, portion = self:note_at(self.pitch, beat)
  if place then
    portion.clip:remove_note(place)
  else
    portion = clips.target(beat)
    local start = timegrid.beat(self.tick - timegrid.tick(portion.start))
    portion.clip:add_note(view.new_note(portion.clip, {pitch = self.pitch, start = start, length = self:step_length()}))
    self:audition()
  end
end

--- The lines that `K` says of a note's own bend, the key's name and the
--- chord that the note starts in.
local function describe_more(lines: contracts.Description, note: types.Note, portion: Portion)
  -- The note as its own clip has it: its start in that clip's beats.
  local own = note
  if portion.offset ~= 0 then
    own = {
      start = note.start - portion.offset,
      length = note.length,
      pitch = note.pitch,
      velocity = note.velocity,
      id = note.id,
      meta = note.meta,
      attr = note.attr,
    }
  end
  local bend = note_data.bend_text(clip_moves.own_bends(paw.roll_draw.moves_of(portion.clip), own))
  if bend then
    lines[#lines + 1] = "  pitch bend " .. bend
  end
  local key = paw.plugins.key_names(portion.part)[note.pitch]
  if key then
    lines[#lines + 1] = "  the instrument calls this key " .. key
  end
  -- The chord the note starts in, as paw.harmony reads it. After an edit,
  -- the reading is made again in slices: until then, K says so.
  if not paw.harmony.fresh() then
    lines[#lines + 1] = "  the chord here: reading"
  else
    local chord = paw.harmony.at(portion.clip:get().start + own.start, true)
    if chord then
      lines[#lines + 1] = "  the chord here: " .. chord.name
    end
  end
end

--- Where a note starts, in bars, and how far after the line of the roll's
--- grid before it: "starts at 2.2.40, +.15 beat after 2.2.25".
local function start_text(self: PianoRoll, start: integer): string
  local offset = motion.offset(start, self:time_grid())
  local at = "  starts at " .. paw.time.format(timegrid.beat(start))
  if offset == 0 then
    return at .. ", on the grid"
  end
  return string.format(
    "%s, %s %s after %s",
    at,
    statusline.offset_text(offset),
    offset <= timegrid.TPQ and "beat" or "beats",
    paw.time.format(timegrid.beat(start - offset))
  )
end

--- How long a note is, as a note value and in beats, and how hard it is
--- played: "1/8 note, 0.5 beats long, velocity 64".
local function length_text(note: types.Note): string
  local value = timegrid.note_text(note.length)
  local beats = note_data.beats(note.length)
  local long = value:find("^1/") and value .. " note, " .. beats or beats
  return string.format("  %s long, velocity %d", long, note.velocity)
end

--- What `K` shows before the part: the note under the cursor.
function view:describe(): contracts.Description
  local self = self as PianoRoll
  local lane = self.lane_host and self.lane_host.describe(self)
  if lane then
    return lane
  end
  local played = self.stack_host and self.stack_host.describe(self, self:beat())
  if played then
    return played
  end
  local note, _, portion = self:note_at(self.pitch, self:beat())
  if not note then
    return nil
  end
  -- A describer that says the articulation (an articulation map's name for
  -- it) says it instead of the attribute's plain words.
  local more = view.described(note, portion)
  local title = "Note  " .. music.name(note.pitch) .. (more.heading or "")
  local lines: contracts.Description = {
    {text = title, style = "Title"},
    start_text(self, self:origin() + timegrid.tick(note.start)),
    length_text(note),
  }
  local attr = not more.articulation and note.attr and paw.attr.describe(note.attr)
  if attr then
    lines[#lines + 1] = "  articulation: " .. attr.text
  end
  describe_more(lines, note, portion)
  for _, line in ipairs(more) do
    lines[#lines + 1] = line
  end
  lines[#lines + 1] = ""
  return lines
end

--- Change the note under the cursor with `fn(note)`, the note's start in
--- its own clip's beats, which it does not leave. Returns whether there was one.
function view:change(fn: function(note: types.Note)): boolean
  if not self:clip() or self.pitch < 0 or self.pitch > 127 then
    return false
  end
  local note, place, portion = clips.note_in(self.pitch, self:beat())
  if not place then
    return false
  end
  fn(note)
  portion.clip:set_note(
    place,
    {
      start = note.start,
      length = note.length,
      pitch = note.pitch,
      velocity = note.velocity,
      meta = note.meta or {},
      attr = note.attr or false,
    }
  )
  return true
end

-- Its title row has buttons of its own (`view.title_tools`): a graphical
-- frontend shows it rather than a title of its own over it (paw/panes.tl).
view.titled = true
-- What moves on its own as the song plays is the playhead: a frontend that
-- paints it with the live values needs no new scene of the roll for it.
view.live_roles = {"playhead"}
paw.ui.view("pianoroll", view)
--- The note that a member of a selection of notes names: by its clip
--- (`owner`) and its id, with its start in the beats of the roll.
local function note_of(ref: contracts.ObjectRef): clips.Note
  for _, n in ipairs(view:ordered()) do
    if n.id == ref.id and n.clip == ref.owner then
      return n
    end
  end
end

selections.kind(
  "note",
  {
    view = "pianoroll",
    noun = "note",
    plural = "notes",
    at = function(): contracts.ObjectRef
      local n, _, portion = view:note_at(view.pitch, view:beat())
      return n and portion and {kind = "note", id = n.id, owner = portion.id}
    end,
    regions = function(refs: {contracts.ObjectRef}): {contracts.Region}
      local wanted: {string: integer} = {}
      for i, ref in ipairs(refs) do
        wanted[ref.owner .. ":" .. ref.id] = i
      end
      local out: {contracts.Region} = {}
      for _, n in ipairs(view:ordered()) do
        local i = wanted[n.clip .. ":" .. n.id]
        if i then
          out[i] = {
            view = "pianoroll",
            kind = "block",
            r0 = n.pitch,
            r1 = n.pitch,
            c0 = n.start,
            c1 = n.start + math.max(n.length, 0),
            made = "object",
          }
        end
      end
      return out
    end,
    inside = function(region: contracts.Region): {contracts.ObjectRef}
      local low, high = math.min(region.r0, region.r1), math.max(region.r0, region.r1)
      local any_pitch, any_time = region.kind == "char", region.kind == "line" or not region.c0
      local out: {contracts.ObjectRef} = {}
      for _, n in ipairs(view:ordered()) do
        if
          (any_pitch or (n.pitch >= low and n.pitch <= high))
          and (any_time or (n.start >= region.c0 - 1e-9 and n.start < region.c1 - 1e-9))
        then
          out[#out + 1] = {kind = "note", id = n.id, owner = n.clip}
        end
      end
      return out
    end,
    origin = function(): integer return view:clip() and view:origin() or 0 end,
    note_grid = true,
    stamp = function(): string
      local out: {string} = {tostring(clips.active())}
      for _, id in ipairs(clips.ids()) do
        local c = api.clip_get(id)
        out[#out + 1] = id .. "@" .. c.start .. ":" .. tostring(c.stamp)
      end
      return table.concat(out, " ")
    end,
    name = function(ref: contracts.ObjectRef, region?: contracts.Region): string
      if region then
        return music.name(math.floor(region.r0))
      end
      local n = note_of(ref)
      return n and music.name(n.pitch) or "the note"
    end,
    go = function(ref: contracts.ObjectRef, region?: contracts.Region)
      if region then
        return view:set(math.floor(region.r0), region.c0)
      end
      local n = note_of(ref)
      if n then
        view:set(n.pitch, n.start)
      end
    end,
  }
)

editor.define(
  "pianoroll", {kinds = {"midi"}, placement = "view", view = "pianoroll", default = true, title = "Piano roll"}
)
M.view = view
return M
