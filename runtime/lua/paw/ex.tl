-- Ex: command lines over time and parts, as Vim's are over lines.
--
-- A line may start with a range of parts, then a range of time, then the
-- command (docs/reference/ex.md says it for people):
--
--   :5,8d          bars 5 to 8 of every part         :t2,t4 mute    parts 2 to 4
--   :5.3,6.1y      from beat 3 of bar 5 to beat 1 of bar 6, both beats taken in
--   :%s/c4/d4/g    every C4 of the song               :t/Drums/ solo  parts whose name holds Drums
--   :.,.+3>        from the cursor's bar, 4 bars      :t* volume -=3  every part 3 dB down
--   :'a,'bd        from mark a up to mark b           :'<,'>s/vel>100/vel=90/
--   :t2 5,8d       bars 5 to 8 of part 2 alone       :t'<,'>         the parts of the selection
--
-- A time range alone covers every part, or the clips the focused view
-- edits (the piano roll's); a part range alone covers whole parts; both
-- together, that time on those parts.
--
-- Patterns (`:s`, `:g`, `:v`) match notes, clips or parts by their fields:
-- `c4` `c#4` `c` (any octave) `60`, `vel>100`, `len<1/8`, `beat=1`,
-- `name:Verse`, `part:Bass`; terms side by side must all hold, `c4|e4`
-- is either, `!c4` is not. The deepest field named says what is matched:
-- `name:Verse c4` matches the C4s of clips named Verse. A replacement sets
-- fields (`d4`, `+12`, `vel=90`, `vel-10`, `len*2`, `name:Chorus`), and an
-- empty one removes what matched.
--
-- Extensions add fields with `paw.ex.field` and say how a view of theirs
-- reads time with `paw.ex.view`; a command made with `range = true` gets
-- the range as `ctx.range` and the things in it from `paw.ex.items`.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local messages = require("paw.messages")
local consts = require("paw.types.consts")
local registry = require("paw.registry")
local draw = require("paw.draw")
local util = require("paw.util")
local commands = require("paw.commands")
local options = require("paw.options")
local music = require("paw.music")
local transform = require("paw.notes")
local timegrid = require("paw.timegrid")
local selection = require("paw.selection")
local described = require("paw.view")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type KeymapModule = require("paw.keymap")
local type objects = require("paw.objects")
local type QfModule = require("paw.qf")
local type EditModule = require("paw.edit")
local type UiModule = require("paw.ui")
local editor = require("paw.editor")
local written = require("paw.written")
local render = require("paw.render")

local EPS = consts.RANGE_EPS

--- A note stands for a range at most this far from where it plays (beats).
local BESIDE = 0.25
local NEAR = 1e-6 -- how near a bar line a beat may be and still count as on it

local type Range = contracts.CommandRange
local type Item = contracts.ExItem
local type Level = contracts.ExLevel
local type Field = contracts.ExField
local type Change = contracts.ExChange
local type ExValue = contracts.ExValue
local type ExView = contracts.ExView
local type Result = contracts.CommandResult
local type PitchWord = music.PitchWord
local type Yanked = EditModule.Yanked
local type ClipSnapshot = objects.ClipSnapshot

--- What an Ex command gets besides what any command gets: the address
--- that `:g` or `:cdo` runs it at (`target`), how many `>` were typed
--- (`steps`), the register that the line names (`register`), and for
--- `&&`, to keep the flags of the last `:s`.
local record Context is contracts.CommandContext
  target: string
  steps: integer
  register: string
  keep_flags: boolean
end

--- A pattern read (`paw.ex.pattern`): its text, the level it matches,
--- the parts of names it looks for, and its test.
local record Pattern
  text: string
  level: Level
  names: {string: string}
  test: function(item: Item): boolean
end

--- A value a replacement sets: text, a number, or a pitch (`d4`, `c`).
local type SetValue = string | number | PitchWord

--- One change a replacement makes: the field, how (`=`, `+`, `-`, `*`,
--- `:` for the part matched) and the value.
local record Set
  field: string
  op: string
  value: SetValue
end

--- An item and what a replacement makes of it (false: it goes).
local record Chosen
  item: Item
  change: Change | boolean
end

--- An item and its change, for `paw.ex.apply`.
local record Changed
  item: Item
  change: Change
end

--- A match the views show while a line is typed: the item and its change.
local record Mark
  item: Item
  change: Change | boolean
end

--- What the views show while a line is typed (`paw.ex.shown`): the
--- stretch of time, the parts (a set), the matches, the notes lit by
--- clip and by note id (or place), how many matches each clip holds, and
--- the one that `:s///c` asks about.
local record Shown
  from: number
  to: number
  parts: {integer: boolean}
  matches: {Item}
  notes: {integer: {integer: Mark}}
  clips: {integer: integer}
  current: Item
end

--- What `paw.ex.field` takes besides the name: a field without its name.
local type FieldSpec = Field

-- What this module reads of the modules that are still in Lua.

local type NoteLayer = contracts.NoteLayer

--- The arrange view (paw/views/arrange.tl), and what a layer of it gets.
local type Arrange = contracts.ArrangeView
local type ArrangeLayer = contracts.ArrangeLayer
local type CmdlineView = require("paw.views.cmdline")

local opt = options.opt

local function keymap(): KeymapModule
  return paw.keymap
end
local function ui(): UiModule
  return paw.ui
end
local function cmdline(): CmdlineView
  return require("paw.views.cmdline")
end

local record M
  type Context = Context
  type Pattern = Pattern
  type Set = Set
  type Chosen = Chosen
  type Changed = Changed
  type Shown = Shown
  --- How each view reads ranges, by its name, with the extension that
  --- told it (`paw.ex.view`).
  views: registry.Registry<ExView>
  --- The fields of patterns, by name, with the extension that added each
  --- one (`paw.ex.field`).
  fields: registry.Registry<Field>
  selection_range: function(): Range
  split: function(rest: string): string, string, integer
  command: function(rest: string): types.ExCommand
  own_addresses: function(): boolean
  mark: function(state: Shown, item: Item, change: Change | boolean)
end

options.define("gdefault", false) -- `:s` changes every match without `g`, and only the first of each bar with it

local fail = util.fail

-- Views ----------------------------------------------------------------------------
--
-- How a view's own beats (its grid's columns) map to beats of the song, and
-- which clips it edits: `paw.ex.view(name, { song = function(col) ... end,
-- col = function(beat) ... end, clips = function() return ids end,
-- part = function() return id end })`. A view not named here counts in
-- beats of the song. A view of several clips may also say: `clips_at(s, i)`,
-- the clips an address of its own at `i` names and where it ends (the
-- notation view's staves, `s4`), which a range then holds as `clips`;
-- `selection(region, r)`, what a selection of its grid is as a range (its
-- `pitches`, its `clips`); `each_clip(r, run)`, how a command of its own
-- is run on a range of its clips, `run(r)` for each.

M.views = registry.new("ex_views", "views of ranges")

--- Tell how a view of your own maps its columns to the beats of the song,
--- and which clips it edits, for ranges. See `docs/reference/lua-commands.md`.
function M.view(name: string, spec: ExView)
  M.views:put(name, spec)
end

M.view(
  "arrange",
  {
    part = function(): integer return paw.cursor.part_id() end,
    go = function(beat: number) paw.cursor.set_beat(beat) end,
  }
)

--- Where the clip of the focused note editor starts in the song, and the
--- clip, or 0 and nil.
local function editor_clip(): number, objects.Clip
  local v = editor.focused()
  local clip = v and v:clip()
  return clip and clip.start or 0, clip
end

--- How a note editor reads ranges: its columns count from the start of
--- its clip, and it edits its clip and the clips edited with it.
local NOTE_EDITOR: ExView = {
  song = function(col: number): number return editor_clip() + col end,
  col = function(beat: number): number return beat - editor_clip() end,
  clips = function(): {integer}
    local _, clip = editor_clip()
    return clip and editor.clips(editor.focused()) or nil
  end,
  part = function(): integer local _, clip = editor_clip(); return clip and clip:part().id or nil end,
  go = function(beat: number)
    local start, clip = editor_clip()
    if clip then
      editor.focused():set(nil, beat - start)
    end
  end,
}

--- How the view `name` reads ranges: its own adapter (`paw.ex.view`),
--- else that of a note editor when it is one, else none.
local function adapter_of(name: string): ExView
  return M.views:get(name) or (editor.of_view(name) and NOTE_EDITOR) or {}
end

local function adapter(): ExView
  return adapter_of(ui().focused)
end

local function song_of(col: number): number
  local a = adapter()
  return a.song and a.song(col) or col
end

--- The beat of the song the focused view's cursor is on.
local function cursor_beat(): number
  local start, clip = editor_clip()
  if clip then
    return start + editor.focused():beat()
  end
  local view = ui().views:get(ui().focused)
  local g = view and view.grid
  if not g then
    return paw.cursor.beat
  end
  local _, col = g.get()
  return song_of(col)
end

--- The part the focused view is about: the cursor's, or the clip's it edits.
local function cursor_part(): integer
  local a = adapter()
  return (a.part and a.part()) or paw.cursor.part_id()
end

--- The clips the focused view edits: those a range names of them (`r.clips`,
--- the notation view's staves), else the view's own; nil when it is about
--- the whole song.
local function view_clips(r?: Range): {integer}
  if r and r.clips then
    return r.clips
  end
  local a = adapter()
  return a.clips and a.clips() or nil
end

--- The parts a range can name: those of the scope of a narrowed window
--- (`paw.scope`); `t1` is the first of them.
local function scoped(): {integer}
  return paw.scope.parts()
end

-- Addresses of time --------------------------------------------------------------

--- A span of time an address names: a bar (`bar` its number), a beat, or
--- a point (a mark).
local record Span
  from: number
  to: number
  unit: string
  bar: integer
end

--- Where the song's last clip ends: the Ex line asks for it as each key
--- of a range is typed.
local function song_end(): number
  return (api.project_get as function(string): number)("length")
end

--- The last bar: of the scope's time in a scope with time (`paw.scope`),
--- else the last bar with a clip in it.
local function last_bar(): integer
  local from, to = paw.scope.span()
  if from then
    return paw.time.bar_of(math.max(from, to - NEAR))
  end
  return math.max(1, paw.time.bar_of(math.max(0, song_end() - NEAR)))
end

--- `%`: the time of the scope (`paw.scope`), else the whole song.
local function whole_range(): Range
  local from, to = paw.scope.span()
  if from then
    return {from = from, to = to, whole = true}
  end
  return {from = 0, to = paw.time.bar_start(last_bar() + 1), whole = true}
end

--- Bar `n` as the user types it: in a scope with time, its own bars
--- (`paw.scope.bar_offset`), from 1 at its start.
local function bar_span(n: integer): Span
  local song = n + paw.scope.bar_offset()
  return {from = paw.time.bar_start(song), to = paw.time.bar_start(song + 1), unit = "bar", bar = n}
end

--- The bar a beat is in, as the user types it.
local function typed_bar(beat: number): integer
  return paw.time.bar_of(beat) - paw.scope.bar_offset()
end

--- The bar of the cursor, as the user types it: on a note that plays beside
--- a barline, the bar that the note is written in.
local function cursor_bar(): integer
  local beat = cursor_beat()
  local start, clip = editor_clip()
  local g = clip and (editor.focused() as contracts.View).grid
  if g and g.stands then
    beat = start + g.stands(beat - start)
  end
  return typed_bar(beat)
end

--- The length of one beat of the signature at a place (an eighth in 6/8).
local function beat_length(at: number): number
  local num = paw.time.signature_at(at)
  return paw.time.bar(at) / (num or 4)
end

local function beat_span(bar: integer, beat: integer, text: string): Span
  local song = bar + paw.scope.bar_offset()
  local start = paw.time.bar_start(song)
  local len = beat_length(start)
  local from = start + (beat - 1) * len
  if beat < 1 or from >= paw.time.bar_start(song + 1) - EPS then
    fail("`%s`: bar %d has no beat %d", text, bar, beat)
  end
  return {from = from, to = from + len, unit = "beat"}
end

--- The beat of the mark of letter `name` in the timeline of the window
--- (paw/marks.tl).
local function mark_beat(name: string): number
  local m = paw.marks.get(name)
  if not m or m.letter ~= name then
    fail("`'%s`: mark %s is not set (`m%s` sets it)", name, name, name)
  end
  if m.nest ~= paw.marks.timeline() then
    fail("`'%s`: mark %s is in another timeline", name, name)
  end
  return m.beat
end

--- An address moved by its offsets: by bars, or by beats after a beat.
local function offset_by(span: Span, offsets: {types.ExOffset}, line: string): Span
  for _, offset in ipairs(offsets) do
    local n = math.tointeger(offset.by)
    if span.unit == "bar" then
      if span.bar + n < 1 then
        fail("`%s`: before the first bar", line:sub(math.tointeger(offset.from), math.tointeger(offset.to)))
      end
      span = bar_span(span.bar + n)
    elseif span.unit == "beat" then
      local len = span.to - span.from
      span = {from = span.from + n * len, to = span.to + n * len, unit = "beat"}
      if span.from < -EPS then
        fail("`%s`: before the start of the song", line:sub(math.tointeger(offset.from), math.tointeger(offset.to)))
      end
    else
      local at = math.max(0, span.from + n * paw.time.bar(span.from))
      span = {from = at, to = at, unit = "point"}
    end
  end
  return span
end

--- The span of time that an address names (crates/paw-core/src/ex.rs
--- reads its syntax): a bar, a beat, or a point (a mark).
local function address(a: types.ExAddress, line: string): Span
  local offset = a.song and paw.scope.bar_offset() or 0
  local span: Span
  if a.kind == "beat" then
    span = beat_span(math.tointeger(a.bar) - offset, math.tointeger(a.beat), a.text)
  elseif a.kind == "bar" then
    span = bar_span(math.tointeger(a.bar) - offset)
  elseif a.kind == "cursor" then
    span = bar_span(cursor_bar())
  elseif a.kind == "last" then
    span = bar_span(typed_bar(paw.time.bar_start(last_bar())))
  elseif a.name == "<" or a.name == ">" then
    local r = M.selection_range()
    local at = a.name == "<" and r.from or r.to
    if not at then
      fail("`'%s`: the selection is of whole parts, with no time", a.name)
    end
    span = {from = at, to = at, unit = "point"}
  else
    local at = mark_beat(a.name)
    span = {from = at, to = at, unit = "point"}
  end
  return offset_by(span, a.offsets, line)
end

-- Ranges ---------------------------------------------------------------------------
--
-- A range is a table: `from` and `to` (beats of the song, `to` not
-- included) and `bars` (the first and last bar they touch, as typed: in a scope with time, its own bars) for time;
-- `parts` (ids) for parts; `selection` and `region` for `'<,'>`, with
-- `pitches` ({ low, high }) when the selection was of some pitches in the
-- piano roll, and `clip_ids` (a set) when it was of clips chosen one by
-- one; `items` (see below) for the matches `:g` hands a command; `single`
-- for one plain number, a count to commands without a range; `text`, as typed.

local function finish_range(r: Range): Range
  if r.from then
    r.bars = {typed_bar(r.from), typed_bar(math.max(r.from, r.to - NEAR))}
  end
  return r
end

--- The stretch of time that the open selection covers, in beats of the
--- song, or nil and why. It is the range `selection` of `paw.render`.
function M.selected_stretch(): number, number | string
  local region = selection.extent()
  if not (region and region.c0 and region.c1 and region.c1 > region.c0) then
    return nil, "nothing is selected: select a stretch of time first"
  end
  local spec = adapter_of(region.view or ui().focused)
  local from, to = region.c0, region.c1
  if spec.song then
    from, to = spec.song(from), spec.song(to)
  end
  return paw.time.song_beat(from), paw.time.song_beat(to)
end

render.ranges.selection = M.selected_stretch

--- The last selection of the focused view as a range of the time of the
--- window (`paw.time.song_beat` gives the song's beats).
function M.selection_range(): Range
  local set = selection.last()
  if not set then
    fail("no selection made in this view yet for '<,'>")
  end
  local region = selection.span(set)
  local view = region.view or ui().focused
  local spec = adapter_of(view)
  local r: Range = {selection = set, region = region, view = view}
  local song = spec.song or function(c: number): number return c end
  if view == "arrange" then
    local rows = paw.groups.rows()
    r.parts = {}
    for row = math.max(1, math.tointeger(region.r0)), math.tointeger(region.r1) do
      if rows[row] then
        r.parts[#r.parts + 1] = rows[row]
      end
    end
    if set.family == "objects" and set.kind == "clip" then
      r.clip_ids = selection.ids(set)
    end
    if region.kind ~= "line" then
      r.from, r.to = region.c0, region.c1
    end
  else
    if region.kind ~= "line" then
      r.from, r.to = song(region.c0), song(region.c1)
    end
    -- Rows are pitches in the views that have clips of notes.
    if spec.clips and region.kind ~= "char" then
      r.pitches = {math.tointeger(region.r0), math.tointeger(region.r1)}
    end
    if spec.selection then
      spec.selection(region, r)
    end
  end
  return finish_range(r)
end

--- The place of a part in the parts of the scope, from 1.
local function part_index(p: types.ExPart): integer
  local list = scoped()
  local n: integer
  if p.kind == "number" then
    n = math.tointeger(p.number)
  elseif p.kind == "cursor" then
    local id = cursor_part()
    for k, other in ipairs(list) do
      if other == id then
        n = k
      end
    end
    if not n then
      fail("`t.`: the cursor is on no part")
    end
  else
    n = #list
  end
  n = n + math.tointeger(p.by)
  if n < 1 or n > #list then
    fail("`t%s`: there %s %s", p.text, #list == 1 and "is" or "are", util.amount(#list, "part"))
  end
  return n
end

--- The ids of the parts that a range of parts names.
local function part_range(p: types.ExParts): {integer}
  if p.kind == "all" then
    return scoped()
  end
  if p.kind == "named" then
    local out: {integer} = {}
    for _, id in ipairs(scoped()) do
      if util.find_name(p.name, api.part_get(id).name) then
        out[#out + 1] = id
      end
    end
    if #out == 0 then
      fail("`t/%s/`: no part's name holds `%s`", p.name, p.name)
    end
    return out
  end
  if p.kind == "selection" then
    local r = M.selection_range()
    local out = r.parts
    if not out then
      -- In a view of clips: the parts of the clips it edits.
      out = {}
      local seen: {integer: boolean} = {}
      for _, id in ipairs(view_clips() or {}) do
        local t = api.clip_get(id).part
        if not seen[t] then
          seen[t], out[#out + 1] = true, t
        end
      end
    end
    return out
  end
  local a = part_index(p.first)
  local b = p.last and part_index(p.last) or a
  if b < a then
    fail("`%s`: a range of parts goes from the first to the last", p.text)
  end
  local list, out: {integer}, {integer} = scoped(), {}
  for n = a, b do
    out[#out + 1] = list[n]
  end
  return out
end

--- The time that a range of time names.
local function time_range(t: types.ExTime, count: integer, line: string): Range
  if t.kind == "whole" then
    return whole_range()
  end
  if t.kind == "selection" then
    return M.selection_range()
  end
  local a = address(t.first, line)
  local b = t.second and address(t.second, line) or a
  local from = a.from
  local to = b.unit == "point" and b.from or b.to
  if not t.second and a.unit == "point" then
    -- A mark alone stands for the bar it is in, as a line in Vim.
    local bar = bar_span(typed_bar(a.from))
    from, to = bar.from, bar.to
  end
  if to < from - EPS or b.from < a.from - EPS then
    fail("`%s`: a range goes from the first to the last", t.text)
  end
  if to - from < EPS then
    fail("`%s`: that range is empty", t.text)
  end
  return {from = from, to = to, single = count ~= nil}
end

--- The syntax of the range at `at` of a line (paw.api.ex_range), with
--- `parts` false after a view's own addresses.
local function range_syntax(line: string, at: integer, parts: boolean): types.ExRange
  local syntax, err = api.ex_range(line, at, parts)
  if err then
    error(err, 0)
  end
  return syntax
end

--- The focused view reads addresses of its own in a range (`clips_at`):
--- Lua completes a command line there.
function M.own_addresses(): boolean
  return adapter().clips_at ~= nil
end

--- The range at the start of a line and the rest of the line.
local function read_range(line: string): Range, string
  local i = line:match("^%s*()") as integer
  -- The view's own clips by an address of its own (the notation
  -- view's staves), before or after the time: `:s4 5,8>`, `:5,8 s4 >`.
  local own = adapter().clips_at
  local clips: {integer}
  local j = i
  if own then
    clips, j = own(line, i)
  end
  local syntax = range_syntax(line, j, not clips)
  local parts = syntax and syntax.parts and part_range(syntax.parts)
  local time = syntax and syntax.time and time_range(syntax.time, syntax.count, line)
  local e = syntax and syntax.stop as integer or j
  if time and not parts and not clips and own then
    local after = line:match("^%s*()", e) as integer
    local found, e2 = own(line, after)
    if found then
      clips, e = found, e2
    end
  end
  if not parts and not time and not clips then
    return nil, line
  end
  local r: Range = time or {}
  if parts then
    -- A selection's own parts give way to parts named outright.
    r.parts, r.part_range, r.single = parts, true, nil
  end
  if clips then
    r.clips, r.parts, r.single = clips, nil, nil
  end
  local finish = time and e or parts and syntax.parts_stop as integer or j
  r.text = line:sub(i, finish - 1):match("^(.-)%s*$")
  return finish_range(r), line:sub(finish)
end

--- Split a range from the start of a command line. Returns the range and
--- the rest. The range is nil when there is no range. When the range names
--- nothing, the third value is an error message, and there is no rest.
function M.range(line: string): Range, string, string
  local r: Range
  local rest: string
  local ok, err = pcall(function() r, rest = read_range(line) end) as (boolean, string)
  if not ok then
    return nil, nil, err
  end
  return r, rest
end

--- What a range covers, in words: "bars 5 to 8 on 2 parts".
function M.describe(r: Range): string
  local portions: {string} = {}
  if r.from then
    local a, b = r.bars[1], r.bars[2]
    if math.abs(bar_span(a).from - r.from) < EPS and math.abs(bar_span(b).to - r.to) < EPS then
      portions[1] = a == b and "bar " .. a or string.format("bars %d–%d", a, b)
    else
      portions[1] = paw.time.format(r.from) .. "–" .. paw.time.format(r.to)
    end
  end
  if r.parts then
    if #r.parts == 1 then
      portions[#portions + 1] = (r.from and "on " or "") .. api.part_get(r.parts[1]).name
    else
      portions[#portions + 1] = (r.from and "on " or "") .. util.amount(#r.parts, "part")
    end
  end
  if r.items then
    portions[#portions + 1] = util.amount(#r.items, "match")
  end
  return table.concat(portions, " ")
end

-- Items: what a range holds -------------------------------------------------------
--
-- An item is a note, a clip or a part: `{ kind, part = id, clip = <clip
-- as paw.api gives it>, note = <note>, place = <its place in the clip>,
-- at = <beat of the song> }`, the fields a kind has.

local LEVEL: {Level: integer} = {part = 1, clip = 2, note = 3}

local function scope_clips(r: Range): {types.Clip}
  local out: {types.Clip} = {}
  -- A range of time asks the kernel only for the clips that meet it.
  local from: number = r.from and r.from - EPS
  local to: number = r.to
  local function add_part(id: integer)
    for _, c in ipairs(api.clip_list(id, from, to)) do
      out[#out + 1] = c
    end
  end
  if r.parts then
    for _, id in ipairs(r.parts) do
      add_part(id)
    end
  else
    local ids = view_clips(r)
    if ids then
      for _, id in ipairs(ids) do
        if id > 0 then
          out[#out + 1] = api.clip_get(id)
        end
      end
    else
      for _, id in ipairs(scoped()) do
        add_part(id)
      end
    end
  end
  if r.clip_ids then
    local kept: {types.Clip} = {}
    for _, c in ipairs(out) do
      if r.clip_ids[c.id] then
        kept[#kept + 1] = c
      end
    end
    out = kept
  end
  return out
end

local function inside(r: Range, at: number): boolean
  return not r.from or (at >= r.from - EPS and at < r.to - EPS)
end

--- Whether clip `c` plays in the time of range `r`. A note that sounds
--- starts inside its clip, so a clip outside the time has no note that
--- starts in it: only a note that a trim of the clip hides.
local function meets(r: Range, c: types.Clip): boolean
  return not r.from or (c.start < r.to and c.start + c.length > r.from - EPS)
end

--- The notes of a MIDI clip that can start in the range `r`, and the place
--- of each in the clip (nil: the places are the indices). The kernel gives
--- only the notes that sound in the range or beside it, so a scope of a few
--- bars does not read every note of the song. The caller keeps those that
--- start in the range with `inside`.
local function notes_near(c: types.Clip, r: Range): {types.Note}, {integer}
  if not r.from then
    return api.clip_notes(c.id), nil
  end
  local range: types.NoteRange = {from = r.from - c.start - BESIDE, to = r.to - c.start + BESIDE}
  return api.clip_notes(c.id, range)
end

--- Where note `n` of clip `c` is in the song for the range `r`: near an edge
--- of the range, where it stands on the page (`paw.written.stands`).
local function place_in(r: Range, c: types.Clip, n: types.Note): number
  local at = c.start + n.start
  if r.from and (math.abs(at - r.from) < BESIDE or math.abs(at - r.to) < BESIDE) then
    return c.start + (written.stands(n))
  end
  return at
end

local function by_place(a: Item, b: Item): boolean
  if math.abs(a.at - b.at) > EPS then
    return a.at < b.at
  end
  if a.note and b.note and a.note.pitch ~= b.note.pitch then
    return a.note.pitch < b.note.pitch
  end
  return (a.order or 0) < (b.order or 0)
end

-- Sort `items` by `by_place`, as a merge sort in Lua. LuaJIT's
-- `table.sort` calls a Lua comparator from C, and the JIT cannot compile
-- that call: a range of thousands of notes spent more time there than
-- in the comparisons. The sort is stable.
local function sort_by_place(items: {Item})
  local n = #items
  local from, into: {Item}, {Item} = items, {}
  local width = 1
  while width < n do
    -- Merge each two runs of `width` items of `from` into one of `into`.
    for lo = 1, n, 2 * width do
      local mid, hi = math.min(lo + width, n + 1), math.min(lo + 2 * width, n + 1)
      local a, b = lo, mid
      for k = lo, hi - 1 do
        if b < hi and (a >= mid or by_place(from[b], from[a])) then
          into[k], b = from[b], b + 1
        else
          into[k], a = from[a], a + 1
        end
      end
    end
    from, into = into, from
    width = 2 * width
  end
  if from ~= items then
    for k = 1, n do
      items[k] = from[k]
    end
  end
end

--- The notes, clips or parts (`kind`) a range holds, in the order they
--- come in the song.
function M.items(r: Range, kind: Level): {Item}
  if r.items then
    local out: {Item} = {}
    for _, item in ipairs(r.items) do
      if item.kind == kind then
        out[#out + 1] = item
      end
    end
    return out
  end
  local out: {Item} = {}
  if kind == "part" then
    local ids = r.parts or (view_clips() and {cursor_part()}) or scoped()
    for i, id in ipairs(ids) do
      out[i] = {kind = "part", part = id, at = 0, order = i}
    end
    return out
  end
  local order: {integer: integer} = {}
  for i, id in ipairs(api.part_list({all = true})) do
    order[id] = i
  end
  for _, c in ipairs(scope_clips(r)) do
    if kind == "clip" then
      if inside(r, c.start) then
        out[#out + 1] = {kind = "clip", part = c.part, clip = c, at = c.start, order = order[c.part]}
      end
    elseif c.kind == "midi" and c.note_count > 0 and meets(r, c) then
      local notes, places = notes_near(c, r)
      for i, n in ipairs(notes) do
        local at = place_in(r, c, n)
        local pitch_ok = not r.pitches or (n.pitch >= r.pitches[1] and n.pitch <= r.pitches[2])
        if pitch_ok and inside(r, at) then
          out[#out + 1] = {
            kind = "note",
            part = c.part,
            clip = c,
            note = n,
            place = places and places[i] or i,
            at = at,
            order = order[c.part],
          }
        end
      end
    end
  end
  sort_by_place(out)
  return out
end

--- The address of an item, for the quickfix list and for going to it.
function M.address_of(item: Item): string
  if item.kind == "note" then
    return paw.address.note(item.clip.id, item.note.id)
  end
  if item.kind == "clip" then
    return paw.address.clip(item.clip.id)
  end
  return paw.address.part(item.part)
end

--- The item an address names, or nil.
function M.item_of(uri: string): Item
  local p = paw.address.parse(uri)
  if not p then
    return nil
  end
  if p.kind == "note" then
    local n, place = paw.address.find_note(p.clip, p.note)
    if not n then
      return nil
    end
    local c = api.clip_get(p.clip)
    return {kind = "note", part = c.part, clip = c, note = n, place = place, at = c.start + n.start}
  elseif p.kind == "clip" then
    local ok, c = pcall(api.clip_get, p.clip)
    return ok and {kind = "clip", part = c.part, clip = c, at = c.start} or nil
  elseif p.kind == "part" and p.part then
    return {kind = "part", part = p.part, at = 0}
  end
end

--- Put the cursor on an item, in the view that shows it.
function M.show(item: Item)
  paw.qf.go({location = {uri = M.address_of(item)}})
end

--- An item in a few words: "C4 vel 100 at 5.1.00 in Verse".
function M.label(item: Item): string
  if item.kind == "note" then
    local n = item.note
    return string.format(
      "%s vel %d len %g at %s in %s",
      music.name(n.pitch),
      n.velocity,
      n.length,
      paw.time.format(item.at),
      item.clip.name
    )
  elseif item.kind == "clip" then
    return string.format("clip %s at %s on %s", item.clip.name, paw.time.format(item.at), api.part_get(item.part).name)
  end
  return "part " .. api.part_get(item.part).name
end

-- Fields and patterns --------------------------------------------------------------
--
-- A field: `paw.ex.field(name, { level = "note" | "clip" | "part", type =
-- "number" | "beats" | "pitch" | "text", get = function(item) return value
-- end, set = function(item, value, change) ... end, min, max, desc })`.
-- `set` writes what changes into `change`, a table of the fields `paw.api`
-- keeps for that kind of thing (a note's `velocity`, a clip's `name`);
-- without it the field can be matched but not set. A field of a shallower
-- level is read from the clip or part of a deeper item.

M.fields = registry.new("ex_fields", "fields of :s and :g")

--- A field that `:s` and `:g` patterns can name (`lyric:la`): `level`
--- (note, clip or part), `type`, `get(item)`, `set(item, value, change)`.
function M.field(name: string, spec: FieldSpec)
  assert(name is string and name:match("^[%a_][%w_]*$"), "a field's name is a word")
  assert(LEVEL[spec.level], "a field's level is note, clip or part")
  M.fields:put(name:lower(), util.merge(spec as {string: util.Data}, {name = name:lower()}) as Field)
end

M.field(
  "pitch",
  {
    level = "note",
    type = "pitch",
    min = 0,
    max = 127,
    desc = "the note's key: `c4`, `c#4`, `bb3`, `c` in any octave, `60`",
    get = function(item: Item): ExValue return item.note.pitch end,
    set = function(_: Item, value: ExValue, change: Change) change.pitch = value as integer end,
  }
)
M.field(
  "vel",
  {
    level = "note",
    type = "number",
    min = 1,
    max = 127,
    desc = "velocity, 1 to 127",
    get = function(item: Item): ExValue return item.note.velocity end,
    set = function(_: Item, value: ExValue, change: Change) change.velocity = math.floor(value as number + 0.5) end,
  }
)
M.field(
  "len",
  {
    level = "note",
    type = "beats",
    min = 1 / 64,
    desc = "length in beats, or as a note value: `1/8`",
    get = function(item: Item): ExValue return item.note.length end,
    set = function(_: Item, value: ExValue, change: Change) change.length = value as number end,
  }
)
M.field(
  "attr",
  {
    level = "note",
    type = "text",
    desc = "the note's articulation as an M2-123 code (`11.A`, `10.2.3`), `none` for none",
    get = function(item: Item): ExValue
      local a = item.note.attr
      if not a then
        return "none"
      end
      return paw.attr.m2(a) as string or string.format("%X:%04X", a.type, a.data or 0)
    end,
    set = function(_: Item, value: ExValue, change: Change)
      if value == "none" or value == "" then
        change.attr = false
        return
      end
      local ok, attr = pcall(paw.attr.m2, value as string)
      if not ok then
        fail("`attr=%s`: %s", value, messages.reason(tostring(attr)))
      end
      change.attr = attr as types.NoteAttr
    end,
  }
)
M.field(
  "beat",
  {
    level = "note",
    type = "number",
    desc = "where in its bar the note starts: 1 is the downbeat, 2.5 the and of 2",
    get = function(item: Item): ExValue
      local start = paw.time.bar_floor(item.at)
      return (item.at - start) / beat_length(start) + 1
    end,
  }
)
M.field(
  "name",
  {
    level = "clip",
    type = "text",
    desc = "the clip's name",
    get = function(item: Item): ExValue return item.clip.name end,
    set = function(_: Item, value: ExValue, change: Change) change.name = value as string end,
  }
)
M.field(
  "part",
  {
    level = "part",
    type = "text",
    desc = "the part's name",
    get = function(item: Item): ExValue return api.part_get(item.part).name end,
    set = function(_: Item, value: ExValue, change: Change) change.name = value as string end,
  }
)

local pitch_word = music.pitch_word

local function field_names(): string
  local out: {string} = {}
  for name in pairs(M.fields:entries()) do
    out[#out + 1] = name
  end
  table.sort(out)
  return table.concat(out, ", ")
end

--- A value as a field of type `kind` reads it: text, a pitch, or a number.
local function value_of(kind: contracts.ExFieldType, text: string, term: string): SetValue
  if kind == "text" then
    return text
  end
  if kind == "pitch" then
    local p = pitch_word(text)
    if not p then
      fail("`%s`: `%s` is not a pitch (`c4`, `c#`, `60`)", term, text)
    end
    return p
  end
  local n = tonumber(text)
  local a, b = text:match("^(%d+)/(%d+)$")
  if not n and a and kind == "beats" and tonumber(b) > 0 then
    n = 4 * tonumber(a) / tonumber(b)
  end
  if not n then
    fail("`%s`: `%s` is not a number", term, text)
  end
  return n
end

local MATCH_OPS = {"<=", ">=", "!=", "=", "<", ">", ":"}

local function compare(op: string, a: number, b: number): boolean
  if op == "=" or op == ":" then
    return math.abs(a - b) < 1e-6
  end
  if op == "!=" then
    return math.abs(a - b) >= 1e-6
  end
  if op == "<" then
    return a < b - 1e-6
  end
  if op == "<=" then
    return a <= b + 1e-6
  end
  if op == ">" then
    return a > b + 1e-6
  end
  return a >= b - 1e-6
end

--- One alternative of a term: what it tests, the level and field it
--- names, and for text its operator and value.
local record Alternative
  level: Level
  field: string
  op: string
  value: string
  test: function(item: Item): boolean
end

--- One alternative of a term: `*`, a pitch, or a field compared with a value.
local function alternative(text: string, term: string): Alternative
  if text == "*" then
    return {test = function(): boolean return true end}
  end
  local name, rest = text:match("^([%a_][%w_]*)(.*)$")
  local spec = name and M.fields:get(name:lower())
  if spec then
    for _, op in ipairs(MATCH_OPS) do
      if rest:sub(1, #op) == op then
        local value = value_of(spec.type, rest:sub(#op + 1), term)
        local get = spec.get
        if spec.type == "text" then
          if op ~= ":" and op ~= "=" and op ~= "!=" then
            fail("`%s`: text is matched with `:` (holds) or `=`", term)
          end
          local want = (value as string):lower()
          local read = op == ":" and value as string
          return {
            level = spec.level,
            field = spec.name,
            op = op,
            value = value as string,
            test = function(item: Item): boolean
              local got = tostring(get(item) or ""):lower()
              if read then
                return util.find_name(read, got) ~= nil
              end
              return (got == want) == (op == "=")
            end,
          }
        elseif spec.type == "pitch" then
          local p = value as PitchWord
          if p.class then
            if op ~= "=" and op ~= ":" and op ~= "!=" then
              fail("`%s`: compare with a pitch in an octave, such as `c4`", term)
            end
            return {
              level = spec.level,
              field = spec.name,
              test = function(item: Item): boolean return ((get(item) as number) % 12 == p.class) == (op ~= "!=") end,
            }
          end
          return {
            level = spec.level,
            field = spec.name,
            test = function(item: Item): boolean return compare(op, get(item) as number, p.pitch) end,
          }
        end
        return {
          level = spec.level,
          field = spec.name,
          test = function(item: Item): boolean
            local got = get(item)
            return got ~= nil and compare(op, got as number, value as number)
          end,
        }
      end
    end
    fail("`%s`: `%s` needs a comparison and a value, such as `%s>100` or `%s=1`", term, name, name, name)
  end
  local p = pitch_word(text)
  if p then
    local get = M.fields:get("pitch").get
    if p.class then
      return {
        level = "note",
        field = "pitch",
        test = function(item: Item): boolean return (get(item) as number) % 12 == p.class end,
      }
    end
    return {level = "note", field = "pitch", test = function(item: Item): boolean return get(item) == p.pitch end}
  end
  fail("`%s`: not a pitch, `*` or a field compared with a value (fields: %s)", term, field_names())
end

--- What the things in the focused view are, when a pattern does not say.
local function default_level(): Level
  return view_clips() and "note" or "clip"
end

--- Read a pattern: `{ text, level, test(item), names = { substrings of names
--- it looks for } }`.
function M.pattern(text: string): Pattern
  local terms: {function(Item): boolean} = {}
  local level: Level
  local names: {string: string} = {}
  for word in text:gmatch("%S+") do
    local negated = word:sub(1, 1) == "!" and #word > 1
    local body = negated and word:sub(2) or word
    local alts: {Alternative} = {}
    for portion in (body .. "|"):gmatch("([^|]*)|") do
      if portion == "" then
        fail("`%s`: an empty alternative", word)
      end
      local alt = alternative(portion, word)
      alts[#alts + 1] = alt
      if alt.level and (not level or LEVEL[alt.level] > LEVEL[level]) then
        level = alt.level
      end
      if alt.field == "name" and not negated and alt.op == ":" then
        names.name = alt.value
      end
      if alt.field == "part" and not negated and alt.op == ":" then
        names.part = alt.value
      end
    end
    terms[#terms + 1] = function(item: Item): boolean
      for _, alt in ipairs(alts) do
        if alt.test(item) then
          return not negated
        end
      end
      return negated
    end
  end
  level = level or default_level()
  return {
    text = text,
    level = level,
    names = names,
    test = function(item: Item): boolean
      for _, t in ipairs(terms) do
        if not t(item) then
          return false
        end
      end
      return true
    end,
  }
end

local SET_OPS = {"=", "+", "-", "*", ":"}

--- Read a replacement for what `pattern` matches: a list of changes, or
--- an empty list, which removes what matched.
function M.replacement(text: string, pattern: Pattern): {Set}
  local out: {Set} = {}
  for word in text:gmatch("%S+") do
    local set: Set
    local p = pitch_word(word)
    local by = word:match("^[%+%-]%d+$")
    if p then
      set = {field = "pitch", op = "=", value = p}
    elseif by then
      set = {field = "pitch", op = "+", value = tonumber(by)}
    else
      local name, rest = word:match("^([%a_][%w_]*)(.*)$")
      local spec = name and M.fields:get(name:lower())
      if not spec then
        fail("`%s`: not a pitch, `+12`, or a field to set (fields: %s)", word, field_names())
      end
      for _, op in ipairs(SET_OPS) do
        if rest:sub(1, #op) == op then
          set = {field = spec.name, op = op, value = rest:sub(#op + 1)}
          break
        end
      end
      if not set then
        fail("`%s`: set a field with `=`, `+`, `-` or `*`: `%s=1`", word, name)
      end
      if not spec.set then
        fail("`%s`: `%s` can be matched but not set", word, spec.name)
      end
      if spec.type == "text" then
        if set.op ~= "=" and set.op ~= ":" then
          fail("`%s`: text is set with `=` (all of it) or `:` (the part matched)", word)
        end
      else
        if set.op == ":" then
          set.op = "="
        end
        -- A pitch is set to a pitch, and moved by a number of semitones.
        local kind: contracts.ExFieldType = (spec.type == "pitch" and set.op ~= "=") and "number" or spec.type
        set.value = value_of(kind, set.value as string, word)
      end
    end
    local spec = M.fields:get(set.field)
    if spec.level ~= pattern.level then
      fail("`%s` sets %ss, but the pattern matches %ss", word, spec.level, pattern.level)
    end
    out[#out + 1] = set
  end
  return out
end

--- What a replacement makes of one item: the fields that change, as
--- `paw.api` keeps them.
function M.change(item: Item, sets: {Set}, pattern: Pattern): Change
  local change: Change = {}
  for _, set in ipairs(sets) do
    local spec = M.fields:get(set.field)
    local now = spec.get(item)
    local value: ExValue
    if spec.type == "text" then
      value = set.value as string
      local portion = set.op == ":" and pattern.names[set.field]
      if portion and portion ~= "" then
        local a, b = util.find_name(portion, tostring(now))
        if a then
          value = tostring(now):sub(1, a - 1) .. (set.value as string) .. tostring(now):sub(b + 1)
        end
      end
    elseif spec.type == "pitch" and set.op == "=" then
      local p = set.value as PitchWord
      local n = now as number
      value = p.pitch or (n - n % 12 + p.class)
    elseif set.op == "=" then
      value = set.value as number
    elseif set.op == "+" then
      value = now as number + set.value as number
    elseif set.op == "-" then
      value = now as number - set.value as number
    else
      value = now as number * set.value as number
    end
    if value is number then
      if spec.min then
        value = math.max(spec.min, value)
      end
      if spec.max then
        value = math.min(spec.max, value as number)
      end
    end
    spec.set(item, value, change)
  end
  return change
end

-- Changing items -------------------------------------------------------------------

--- The edit of the notes of one clip: what changes and what goes.
local record ClipEdit
  set: {objects.NoteChangeInput}
  remove: {integer}
end

--- The clips whose notes need `Clip:edit_notes` in `apply`: a note goes,
--- or gets data of an extension or an attribute, or the clip goes.
local function clips_to_edit(changes: {Changed}, remove: {Item}): {integer: boolean}
  local edited: {integer: boolean} = {}
  for _, item in ipairs(remove) do
    if item.kind ~= "part" then
      edited[item.clip.id] = true
    end
  end
  for _, c in ipairs(changes) do
    if c.item.kind == "note" and (c.change.meta ~= nil or c.change.attr ~= nil or c.change.lyric ~= nil) then
      edited[c.item.clip.id] = true
    end
  end
  return edited
end

--- The changes of notes of the clips that are not in `edited`, as the
--- columns of `paw.api.notes_set`: a list for each field that a change
--- sets, with the note's own value where its change keeps it. Nil when
--- there is none.
local function note_columns(changes: {Changed}, edited: {integer: boolean}): types.NoteColumns
  local start, length, pitch, velocity = false, false, false, false
  for _, c in ipairs(changes) do
    local ch = c.change
    if c.item.kind == "note" and not edited[c.item.clip.id] then
      start, length = start or ch.start ~= nil, length or ch.length ~= nil
      pitch, velocity = pitch or ch.pitch ~= nil, velocity or ch.velocity ~= nil
    end
  end
  if not (start or length or pitch or velocity) then
    return nil
  end
  local columns: types.NoteColumns = {
    clip = {},
    place = {},
    start = start and {} or nil,
    length = length and {} or nil,
    pitch = pitch and {} or nil,
    velocity = velocity and {} or nil,
  }
  local n = 0
  for _, c in ipairs(changes) do
    local item, ch = c.item, c.change
    if item.kind == "note" and not edited[item.clip.id] then
      n = n + 1
      local note = item.note
      columns.clip[n], columns.place[n] = item.clip.id, item.place
      if start then
        columns.start[n] = ch.start or note.start
      end
      if length then
        columns.length[n] = ch.length or note.length
      end
      if pitch then
        columns.pitch[n] = ch.pitch or note.pitch
      end
      if velocity then
        columns.velocity[n] = ch.velocity or note.velocity
      end
    end
  end
  return columns
end

--- Make the changes `{ item, change }` and remove the items in `remove`.
--- The changes of notes go to the kernel in one call, as columns: no
--- table for each note. A clip whose notes go, or get data or an
--- attribute, gets one edit of its own.
function M.apply(changes?: {Changed}, remove?: {Item})
  changes, remove = changes or {}, remove or {}
  local edited = clips_to_edit(changes, remove)
  local columns = note_columns(changes, edited)
  local per_clip: {integer: ClipEdit} = {}
  local order: {integer} = {}
  local function clip_edit(item: Item): ClipEdit
    local id = item.clip.id
    if not per_clip[id] then
      per_clip[id] = {set = {}, remove = {}}
      order[#order + 1] = id
    end
    return per_clip[id]
  end
  for _, c in ipairs(changes) do
    local item, ch = c.item, c.change
    if item.kind == "note" then
      if edited[item.clip.id] then
        -- Only the fields that change: the kernel keeps the others.
        local e = clip_edit(item)
        e.set[#e.set + 1] = {
          index = item.place,
          start = ch.start,
          length = ch.length,
          pitch = ch.pitch,
          velocity = ch.velocity,
          lyric = ch.lyric,
          meta = ch.meta,
          attr = ch.attr,
        }
      end
    elseif item.kind == "clip" then
      api.clip_set(item.clip.id, {name = ch.name, start = ch.start, muted = ch.muted})
    else
      api.part_set(item.part, {name = ch.name})
    end
  end
  local parts: {integer} = {}
  for _, item in ipairs(remove) do
    if item.kind == "note" then
      local e = clip_edit(item)
      e.remove[#e.remove + 1] = item.place
    elseif item.kind == "clip" then
      if pcall(api.clip_get, item.clip.id) then
        api.clip_remove(item.clip.id)
      end
    else
      parts[#parts + 1] = item.part
    end
  end
  if columns then
    api.notes_set(columns)
  end
  for _, id in ipairs(order) do
    local e = per_clip[id]
    if pcall(api.clip_get, id) then
      paw.clip(id):edit_notes({set = e.set, remove = e.remove})
    end
  end
  for _, id in ipairs(parts) do
    api.part_remove(id)
  end
end

--- Notes as a register value, as the piano roll yanks them.
local function notes_value(items: {Item}): Yanked
  local first, finish, top = math.huge, 0.0, 0
  for _, item in ipairs(items) do
    first = math.min(first, item.at)
  end
  local notes: {EditModule.YankedNote} = {}
  for i, item in ipairs(items) do
    local n = item.note
    notes[i] = {
      start = item.at - first,
      length = n.length,
      pitch = n.pitch,
      velocity = n.velocity,
      lyric = n.lyric,
      meta = n.meta,
      attr = n.attr,
    }
    finish = math.max(finish, item.at - first + n.length)
    top = math.max(top, n.pitch)
  end
  return {kind = "notes", shape = "char", top = top, length = finish, notes = notes}
end

--- Clips as a register value: each whole, rows by part.
local function clips_value(items: {Item}): Yanked
  local first, finish = math.huge, 0.0
  for _, item in ipairs(items) do
    first = math.min(first, item.at)
  end
  local rows: {{ClipSnapshot}} = {}
  local row_of: {integer: integer} = {}
  for _, item in ipairs(items) do
    local row = row_of[item.part]
    if not row then
      rows[#rows + 1] = {}
      row = #rows
      row_of[item.part] = row
    end
    local snap = paw.clip(item.clip.id):snapshot()
    snap.start = snap.start - first
    finish = math.max(finish, snap.start + snap.length)
    rows[row][#rows[row] + 1] = snap
  end
  return {kind = "range", length = finish, rows = rows}
end

local function parts_value(ids: {integer}): Yanked
  local parts: {objects.PartSnapshot} = {}
  for i, id in ipairs(ids) do
    parts[i] = paw.part(id):snapshot()
  end
  return {kind = "parts", parts = parts}
end

-- Commands -------------------------------------------------------------------------

--- The range a command works on: the one typed, the entry `:cdo` is on,
--- or the command's own default: "." the cursor's bar, "%" the whole
--- song, "part" the cursor's part.
local function range_of(ctx: Context, default: string): Range
  if ctx.range then
    return ctx.range
  end
  if ctx.target then
    local item = M.item_of(ctx.target)
    if not item then
      fail("what `%s` named is gone", ctx.target)
    end
    return {items = {item}}
  end
  local r: Range
  if default == "%" then
    r = whole_range()
  elseif default == "part" then
    local id = cursor_part()
    if not id then
      fail("no part here")
    end
    r = {parts = {id}}
  else
    local span = bar_span(cursor_bar())
    r = {from = span.from, to = span.to}
  end
  return finish_range(r)
end

--- Whether a range is about the notes of the clips the focused view edits.
local function in_view_clips(r: Range): boolean
  return not r.parts and not r.items and view_clips(r) ~= nil
end

local function bang(ctx: Context): boolean
  return (ctx.name or ""):sub(-1) == "!"
end

--- The ripple of a command with `!`: of the whole timeline when
--- `paw.opt.ripple` is "all", else of the parts of the range.
local function bang_ripple(): types.RippleMode
  return paw.edit.arrange.ripple_mode() == "all" and "all" or "parts"
end

local function arg_text(ctx: Context): string
  return tostring(ctx.args[1] or ""):match("^%s*(.-)%s*$")
end

local function register_of(ctx: Context): string
  if ctx.register then
    return ctx.register
  end
  local name = arg_text(ctx)
  if name == "" then
    return nil
  end
  if not name:match("^[%a%d\"_%-]$") then
    fail("`%s`: a register is one letter", name)
  end
  return name
end

local function whole_parts(r: Range): boolean
  return r.parts and not r.from
end

local function time_parts(r: Range): {integer}
  return r.parts or scoped()
end

--- Put a value in a register as `d` and `y` do.
local function keep(value: Yanked, ctx: Context, yank: boolean)
  keymap().setreg(value, register_of(ctx), yank)
end

local function remove_items(items: {Item}, ctx: Context, yank_only: boolean)
  local by: {Level: {Item}} = {note = {}, clip = {}, part = {}}
  for _, item in ipairs(items) do
    by[item.kind][#by[item.kind] + 1] = item
  end
  local kind: Level = #by.note > 0 and "note" or #by.clip > 0 and "clip" or "part"
  local list = by[kind]
  if #list == 0 then
    return paw.notify("nothing there", "warn")
  end
  local value: Yanked
  if kind == "note" then
    value = notes_value(list)
  elseif kind == "clip" then
    value = clips_value(list)
  else
    local ids: {integer} = {}
    for i, item in ipairs(list) do
      ids[i] = item.part
    end
    value = parts_value(ids)
  end
  keep(value, ctx, yank_only)
  if not yank_only then
    M.apply(nil, list)
  end
  paw.notify(string.format("%s %s", yank_only and "yanked" or "deleted", util.amount(#list, kind)))
end

--- The notes `items`, each with its written place known
--- (`paw.written.settle`).
local function settled(items: {Item}): {Item}
  local anew: {integer: {types.Note}} = {}
  local seen: {integer: boolean} = {}
  for _, item in ipairs(items) do
    local id = item.clip.id
    if not seen[id] then
      seen[id] = true
      anew[id] = written.settle(id) and api.clip_notes(id) or nil
    end
    if anew[id] then
      item.note.meta = anew[id][item.place].meta
    end
  end
  return items
end

--- Notes whose clips start them at or after `from` move by `by` beats.
local function ripple_notes(clips: {integer}, from: number, by: number)
  for _, id in ipairs(clips) do
    written.settle(id)
    local c = api.clip_get(id)
    local set: {objects.NoteChangeInput} = {}
    local notes = api.clip_notes(id)
    for place, n in ipairs(notes) do
      if c.start + n.start >= from - EPS then
        local start = math.max(0, n.start + by)
        set[#set + 1] = {index = place, start = start, meta = written.goes(n, start - n.start, start)}
      end
    end
    if #set > 0 then
      paw.clip(id):edit_notes({set = set})
    end
  end
end

--- What a range with `!` on named parts says: the way to edit the music
--- without its time.
local TIME_STAYS = ". The tempo, meter, key, marks and regions do not move"

--- Every part of the timeline that the window shows: of the song, or of the
--- subproject.
local function timeline_parts(): {integer}
  local nest = paw.scope.nest()
  return api.part_list({nest = nest and nest.id or nil})
end

--- Whether `!` takes the time itself with the music of `r`: the range names
--- no part and covers every part of the timeline.
local function takes_time(r: Range): boolean
  return not r.part_range and #time_parts(r) == #timeline_parts()
end

--- How long a region is, in bars when it starts and ends on bar lines.
local function region_length(beat: number, length: number): string
  local finish = beat + length
  local first, last = paw.time.bar_of(beat + EPS), paw.time.bar_of(finish + EPS)
  local whole = math.abs(paw.time.bar_start(first) - beat) < EPS and math.abs(paw.time.bar_start(last) - finish) < EPS
  return whole and util.amount(last - first, "bar") or util.amount(length, "beat")
end

--- The regions of the timeline that the window shows that are not as long
--- as they were in `before`, as the end of a message: ". Verse is 3 bars
--- now".
local function resized_words(before: {types.Region}): string
  local was: {integer: number} = {}
  for _, region in ipairs(before) do
    was[region.id] = region.length
  end
  local out: {string} = {}
  for _, region in ipairs(paw.regions.list()) do
    if was[region.id] and math.abs(was[region.id] - region.length) > EPS then
      out[#out + 1] = (region.name ~= "" and region.name or "a region")
        .. " is "
        .. region_length(region.beat, region.length)
    end
  end
  return #out > 0 and ". " .. util.listed(out, 3) .. " now" or ""
end

--- Take the time of `r` out of its parts and close the gap. Gives the end
--- of the message.
local function close_time(r: Range): string
  local parts = time_parts(r)
  local time_goes = takes_time(r) or bang_ripple() == "all"
  local regions_before = paw.regions.list()
  for _, id in ipairs(parts) do
    paw.edit.arrange.clear(id, r.from, r.to)
    paw.edit.arrange.ripple(id, r.to, r.from - r.to)
  end
  if time_goes then
    paw.edit.arrange.ripple_timeline(parts, r.to, r.from - r.to, "all")
  end
  return time_goes and resized_words(regions_before) or TIME_STAYS
end

local function delete_or_yank(ctx: Context, yank_only: boolean)
  local r = range_of(ctx, ".")
  if r.items then
    return remove_items(r.items, ctx, yank_only)
  end
  if whole_parts(r) then
    keep(parts_value(r.parts), ctx, yank_only)
    if not yank_only then
      for _, id in ipairs(r.parts) do
        api.part_remove(id)
      end
    end
    return paw.notify(string.format("%s %s", yank_only and "yanked" or "deleted", util.amount(#r.parts, "part")))
  end
  if in_view_clips(r) then
    local items = M.items(r, "note")
    if #items == 0 then
      return paw.notify("no notes in " .. M.describe(r), "warn")
    end
    remove_items(items, ctx, yank_only)
    if bang(ctx) and not yank_only then
      ripple_notes(view_clips(r), r.to, r.from - r.to)
    end
    return
  end
  local rows: {{ClipSnapshot}} = {}
  local parts = time_parts(r)
  for i, id in ipairs(parts) do
    rows[i] = paw.edit.arrange.copy(id, r.from, r.to)
  end
  keep({kind = "range", length = r.to - r.from, rows = rows}, ctx, yank_only)
  if yank_only then
    return paw.notify("yanked " .. M.describe(r))
  end
  if bang(ctx) then
    local words = M.describe(r)
    return paw.notify("took out " .. words .. close_time(r))
  end
  for _, id in ipairs(parts) do
    paw.edit.arrange.clear(id, r.from, r.to)
  end
  paw.notify("emptied " .. M.describe(r))
end

--- The place `co` and `m` take things to: an address's start.
local function destination(text: string, name: string): number
  if text == "" then
    fail("`%s` needs a place to go to: `:5,8%s 17`", name, name)
  end
  local syntax = api.ex_range(text, 1, false)
  local t = syntax and syntax.time
  if not t or t.kind ~= "span" or t.second or text:sub(syntax.stop as integer):match("%S") then
    fail("`%s`: not a place in the song (a bar, `5.3`, `'a`, `$`)", text)
  end
  return address(t.first, text).from
end

--- The notes of one clip that `co` or `m` takes: their new places, or new
--- notes, and how long the clip must be.
local record Moving
  set: {objects.NoteChangeInput}
  add: {objects.NoteInput}
  clip: types.Clip
  finish: number
end

--- The plan that puts the time of `r` in front of what starts at `at`. A
--- move changes the length of a region that an edge cuts.
local function plan_to(r: Range, at: number, move: boolean): types.RearrangePlan
  local piece = {from = r.from, to = r.to}
  if not move then
    return {from = at, to = at, pieces = {piece}}
  end
  if at < r.from then
    return {from = at, to = r.to, pieces = {piece, {from = at, to = r.from}}, taken = piece}
  end
  return {from = r.from, to = at, pieces = {{from = r.to, to = at}, piece}, taken = piece}
end

--- Move or copy the time of `r` to `at` and make room for it there: the
--- music of the parts with their automation, and the time itself when the
--- range takes it (`takes_time`).
local function place_time(ctx: Context, r: Range, at: number, move: boolean)
  local words = M.describe(r)
  if move and (math.abs(at - r.from) < EPS or math.abs(at - r.to) < EPS) then
    return paw.notify("nothing moved: the place is at the edge of " .. words)
  end
  local time_goes = takes_time(r)
  local others_move = not move and not time_goes and bang_ripple() == "all"
  local parts = time_parts(r)
  local plan = plan_to(r, at, move)
  plan.carry = time_goes and "all" or "parts"
  plan.parts = not time_goes and parts or nil
  local regions_before = paw.regions.list()
  local report, refused = paw.time.rearrange(plan)
  if refused then
    fail(
      "cannot %s %s: %s. To take only the clips and the automation, name the parts: `:t* %s%s %s`",
      move and "move" or "copy",
      words,
      refused,
      r.text or ".",
      ctx.name,
      arg_text(ctx)
    )
  end
  local rest = time_goes and resized_words(regions_before) or TIME_STAYS
  if others_move then
    paw.edit.arrange.ripple_timeline(parts, at, r.to - r.from, "all")
    rest = ". The rest of the song made room" .. resized_words(regions_before)
  end
  for _, piece in ipairs(report.pieces) do
    if math.abs(piece.from - r.from) < EPS then
      local place = M.describe(finish_range({from = piece.at, to = piece.at + r.to - r.from}))
      paw.notify(string.format("%s %s, now %s: %s%s", move and "moved" or "copied", words, place, piece.words, rest))
    end
  end
end

local function copy_or_move(ctx: Context, move: boolean)
  local r = range_of(ctx, ".")
  local name = move and "m" or "co"
  if r.items then
    fail("`%s` takes a range of time or parts, not the matches of :g", name)
  end
  local text = arg_text(ctx)
  if whole_parts(r) then
    -- Whole parts go below part N (`0` for the top).
    local n = math.tointeger(tonumber((text:gsub("^t", ""))))
    if text == "$" or text == "t$" then
      n = #scoped()
    end
    if not n then
      fail("`%s`: parts go below a part's number: `:t2 %s 5`, `0` for the top", text, name)
    end
    -- In a narrowed window N counts its parts: below the Nth of them. The
    -- place counts among the parts of the song, or of the subproject.
    local place = timeline_parts()
    local seen = scoped()
    if #seen < #place and n > 0 then
      local id = seen[math.min(n, #seen)]
      for k, other in ipairs(place) do
        if other == id then
          n = k
        end
      end
    end
    local snaps: {objects.PartSnapshot} = {}
    for i, id in ipairs(r.parts) do
      snaps[i] = paw.part(id):snapshot()
    end
    if move then
      local list, below = place, 0
      for _, id in ipairs(r.parts) do
        for k = 1, math.min(n, #list) do
          if list[k] == id then
            below = below + 1
          end
        end
      end
      for _, id in ipairs(r.parts) do
        api.part_remove(id)
      end
      n = n - below
    end
    for i, snap in ipairs(snaps) do
      paw.restore_part(snap, n + i)
    end
    return paw.notify(string.format("%s %s", move and "moved" or "copied", util.amount(#snaps, "part")))
  end
  local at = destination(text, name)
  if move and at > r.from + EPS and at < r.to - EPS then
    fail("`%s`: the place is inside the range moved", text)
  end
  if in_view_clips(r) then
    local items = settled(M.items(r, "note"))
    local delta = at - r.from
    local late = 0.0
    for _, item in ipairs(items) do
      if math.abs(item.at - r.from) < EPS then
        late = (written.stands(item.note)) - written.place(item.note)
        break
      end
    end
    local per: {integer: Moving} = {}
    for _, item in ipairs(items) do
      local n = item.note
      local start = n.start + delta
      if start < -EPS then
        fail("`%s`: before the start of clip %s; notes stay in their own clip", text, item.clip.name)
      end
      per[item.clip.id] = per[item.clip.id] or {set = {}, add = {}, clip = item.clip, finish = item.clip.length}
      local e = per[item.clip.id]
      if move then
        e.set[#e.set + 1] = {index = item.place, start = start, meta = written.goes(n, delta + late, start)}
      else
        e.add[#e.add + 1] = {
          start = start,
          length = n.length,
          pitch = n.pitch,
          velocity = n.velocity,
          lyric = n.lyric,
          meta = written.goes(n, delta + late, start),
          attr = n.attr,
        }
      end
      e.finish = math.max(e.finish, start + n.length)
    end
    for _, id in ipairs(util.sorted_ids(per)) do
      local e = per[id]
      if e.finish > e.clip.length + EPS then
        api.clip_set(id, {length = e.finish})
      end
      paw.clip(id):edit_notes({set = e.set, add = e.add})
    end
    return paw.notify(
      string.format("%s %s to %s", move and "moved" or "copied", util.amount(#items, "note"), paw.time.format(at))
    )
  end
  if bang(ctx) then
    return place_time(ctx, r, at, move)
  end
  for _, id in ipairs(time_parts(r)) do
    local snaps = paw.edit.arrange.copy(id, r.from, r.to)
    if move then
      paw.edit.arrange.clear(id, r.from, r.to)
    end
    paw.edit.arrange.clear(id, at, at + r.to - r.from)
    for _, snap in ipairs(snaps) do
      snap.start = at + snap.start
      paw.restore_clip(snap, id)
    end
  end
  paw.notify(string.format("%s %s to %s", move and "moved" or "copied", M.describe(r), paw.time.format(at)))
end

--- The words for range `r` in a message: `bars 20–21`, else `the range`.
local function range_words(r: Range): string
  local words = M.describe(r)
  return words ~= "" and words or "the range"
end

local function shift(ctx: Context, dir: integer)
  local r = range_of(ctx, ".")
  local times = tonumber(arg_text(ctx)) or (arg_text(ctx) == "" and 1 or nil)
  if not times then
    fail("`%s`: how many steps, a number", arg_text(ctx))
  end
  local steps = (ctx.steps or 1) * times * dir
  local items: {Item}
  if r.items then
    items = M.items(r, "note")
    if #items == 0 then
      items = M.items(r, "clip")
    end
  elseif in_view_clips(r) then
    items = M.items(r, "note")
  else
    items = M.items(r, "clip")
  end
  if #items == 0 then
    return paw.notify("nothing starts in " .. range_words(r), "warn")
  end
  if items[1].kind == "note" then
    settled(items)
  end
  local changes: {Changed} = {}
  for i, item in ipairs(items) do
    if item.kind == "note" then
      local start = math.max(0, item.note.start + steps * editor.step())
      local meta = written.goes(item.note, start - item.note.start, start)
      changes[i] = {item = item, change = {start = start, meta = meta ~= item.note.meta and meta or nil}}
    else
      changes[i] = {item = item, change = {start = math.max(0, item.clip.start + steps * timegrid.step())}}
    end
  end
  M.apply(changes)
  paw.notify(string.format("moved %s %s", util.amount(#items, items[1].kind), dir > 0 and "later" or "earlier"))
end

--- Say that range `r` holds no note: a warning, because nothing is
--- wrong and nothing changes.
local function no_notes(r: Range)
  paw.notify("no notes in " .. range_words(r), "warn")
end

--- The notes a note command works on: the matches, or those in the range.
--- Nil, with a warning, when there are none.
local function notes_in(ctx: Context): {Item}
  local r = range_of(ctx, ".")
  local items = M.items(r, "note")
  if #items == 0 then
    no_notes(r)
    return nil
  end
  return items
end

--- The notes of a range as the kernel finds them (`paw.api.note_span`):
--- the parts or the clips that `M.items` reads, its time and its pitches.
local function note_selection(r: Range): types.NoteSelection
  local chosen: types.NoteSelection = {from = r.from, to = r.to}
  if r.parts then
    chosen.parts = r.parts
  else
    local ids = view_clips(r)
    if ids then
      chosen.clips = ids
    else
      chosen.parts = scoped()
    end
  end
  if r.clip_ids then
    chosen.only = util.sorted_ids(r.clip_ids)
  end
  if r.pitches then
    chosen.low, chosen.high = r.pitches[1], r.pitches[2]
  end
  return chosen
end

--- The parts a part command works on: those named, or those of the matches.
local function parts_in(ctx: Context, name: string): {integer}
  local r = range_of(ctx, "part")
  if r.items then
    local out: {integer} = {}
    local seen: {integer: boolean} = {}
    for _, item in ipairs(r.items) do
      if not seen[item.part] then
        seen[item.part], out[#out + 1] = true, item.part
      end
    end
    return paw.groups.sounding(out)
  end
  if not r.parts then
    fail("`%s` takes parts: `:t2,t4 %s`", name, name)
  end
  return paw.groups.sounding(r.parts)
end

--- Set a field of the parts a command works on: `read` makes the patch
--- of each from the part as it is.
local function set_parts(ctx: Context, name: string, read: function(types.Part): types.PartChanges): {integer}
  local ids = parts_in(ctx, name)
  for _, id in ipairs(ids) do
    api.part_set(id, read(api.part_get(id)))
  end
  return ids
end

--- What muting or soloing came to: `muted 3 parts`, and those that were
--- so already, so that doing it twice does not say it did it twice.
local function said(word: string, changed: integer, total: integer, what: string): string
  if changed == total then
    return word .. " " .. util.amount(total, what)
  end
  if changed == 0 then
    return util.amount(total, what) .. (total == 1 and " was " or " were ") .. word .. " already"
  end
  return string.format(
    "%s %s (%d %s already)", word, util.amount(changed, what), total - changed, total - changed == 1 and "was" or "were"
  )
end

local function mute_or_solo(ctx: Context, field: string, on: boolean)
  local r = range_of(ctx, "part")
  local word = field == "mute" and (on == false and "unmuted" or "muted") or (on == false and "unsoloed" or "soloed")
  local toggle = bang(ctx)
  local function value(now: boolean): boolean
    if toggle then
      return not now
    end
    return on
  end
  local function set(get: function(integer): boolean, put: function(integer, boolean), ids: {integer}): integer
    local changed = 0
    for _, id in ipairs(ids) do
      local now = get(id)
      if value(now) ~= now then
        changed = changed + 1
      end
      put(id, value(now))
    end
    return changed
  end
  local function part_flag(id: integer): boolean
    local t = api.part_get(id)
    if field == "mute" then
      return t.mute
    end
    return t.solo
  end
  local function set_part(id: integer, to: boolean)
    if field == "mute" then
      api.part_set(id, {mute = to})
    else
      api.part_set(id, {solo = to})
    end
  end
  -- A stretch of time mutes the clips in it.
  if r.items or r.from then
    local clips = M.items(r, "clip")
    if #clips == 0 then
      if r.items then
        local ids = parts_in(ctx, field)
        return paw.notify(said(word, set(part_flag, set_part, ids), #ids, "part"))
      end
      return paw.notify("no clips in " .. M.describe(r), "warn")
    end
    if field ~= "mute" then
      fail("clips are muted, not soloed: `solo` takes parts")
    end
    local ids: {integer} = {}
    for i, item in ipairs(clips) do
      ids[i] = item.clip.id
    end
    local changed = set(
      function(id: integer): boolean return api.clip_get(id).muted end,
      function(id: integer, to: boolean) api.clip_set(id, {muted = to}) end,
      ids
    )
    return paw.notify(said(word, changed, #clips, "clip"))
  end
  local ids = parts_in(ctx, field)
  paw.notify(said(word, set(part_flag, set_part, ids), #ids, "part"))
end

local function number_arg(ctx: Context, name: string, example: string): string
  local text = arg_text(ctx)
  if text == "" then
    fail("`%s` needs a value: %s", name, example)
  end
  return text
end

local function grid_arg(text: string): number
  if text == "" then
    return editor.step()
  end
  local a, b = text:match("^(%d+)/(%d+)$")
  local n = a and 4 * tonumber(a) / tonumber(b) or tonumber(text)
  if not n or n <= 0 then
    fail("`%s`: a grid is beats (`0.25`) or a note value (`1/16`)", text)
  end
  return n
end

--- The last pattern, and the last substitution: { pattern, replacement, flags }.
local record Last
  pattern: string
  sub: {string}
end
local last: Last = {}

--- Read `/pattern/replacement/flags` (any delimiter that is not a letter,
--- a digit or a space; `\` before it keeps it in). Missing ends are empty.
local function delimited(text: string, portions: integer): {string}, string
  text = text:match("^%s*(.*)$")
  local delim = text:sub(1, 1)
  if delim == "" then
    return nil
  end
  if delim:match("[%w%s\"|]") then
    fail("`%s`: a pattern goes between two `/`", text)
  end
  local out, cur: {string}, {string} = {}, {}
  local i = 2
  while i <= #text do
    local ch = text:sub(i, i)
    if ch == "\\" and text:sub(i + 1, i + 1) == delim then
      cur[#cur + 1], i = delim, i + 2
    elseif ch == delim and #out < portions - 1 then
      out[#out + 1], cur, i = table.concat(cur), {}, i + 1
    else
      cur[#cur + 1], i = ch, i + 1
    end
  end
  out[#out + 1] = table.concat(cur)
  return out, delim
end

local function pattern_text(text: string): string
  text = text:match("^%s*(.-)%s*$")
  if text == "" then
    if not last.pattern then
      fail("no pattern yet to use again")
    end
    return last.pattern
  end
  last.pattern = text
  return text
end

--- What a substitution would do: the matches, the ones it changes, and
--- for each its change (false to remove it).
function M.substitution(r: Range, pattern: Pattern, replacement: {Set}, flags: string): {Item}, {Chosen}
  local items: {Item} = {}
  for _, item in ipairs(M.items(r, pattern.level)) do
    if pattern.test(item) then
      items[#items + 1] = item
    end
  end
  local all = flags:find("g") ~= nil
  if opt.gdefault then
    all = not all
  end
  local chosen: {Chosen} = {}
  local seen: {integer: boolean} = {}
  for _, item in ipairs(items) do
    -- As in Vim, without `g` only the first match of each line changes,
    -- and a line here is a bar.
    local key = item.kind == "part" and item.part or paw.time.bar_of(item.at)
    if all or not seen[key] then
      seen[key] = true
      local change: Change | boolean = false
      if #replacement > 0 then
        change = M.change(item, replacement, pattern)
      end
      chosen[#chosen + 1] = {item = item, change = change}
    end
  end
  return items, chosen
end

local function substitute_args(ctx: Context): string, string, string
  local text = arg_text(ctx)
  if text == "" then
    if not last.sub then
      fail("no substitution yet to do again")
    end
    return last.sub[1], last.sub[2], ctx.keep_flags and last.sub[3] or ""
  end
  local portions = delimited(text, 3)
  local pat = pattern_text(portions[1])
  local rep, flags = portions[2] or "", portions[3] or ""
  local bad = flags:match("[^gcni&%s]")
  if bad then
    fail("`%s`: not a flag of :s (g every match, c confirm each, n only count)", bad)
  end
  if flags:find("&") then
    flags = flags:gsub("&", "") .. (last.sub and last.sub[3] or "")
  end
  return pat, rep, flags
end

--- Split the chosen into the changes to make and the items to remove.
local function split_chosen(chosen: {Chosen}): {Changed}, {Item}
  local changes: {Changed} = {}
  local removed: {Item} = {}
  for _, c in ipairs(chosen) do
    local change = c.change
    if change is Change then
      changes[#changes + 1] = {item = c.item, change = change}
    else
      removed[#removed + 1] = c.item
    end
  end
  return changes, removed
end

local confirm: function(chosen: {Chosen}, rep: string, line: string)

local function substitute(ctx: Context)
  local pat, rep, flags = substitute_args(ctx)
  last.sub = {pat, rep, flags}
  local pattern = M.pattern(pat)
  local replacement = M.replacement(rep, pattern)
  local r = range_of(ctx, ".")
  local items, chosen = M.substitution(r, pattern, replacement, flags)
  if #items == 0 then
    return paw.notify(
      string.format(
        "no %s match `%s` in %s", pattern.level .. "s", pat, M.describe(r) ~= "" and M.describe(r) or "the range"
      ),
      "warn"
    )
  end
  if flags:find("n") then
    return paw.notify(string.format("%s match", util.amount(#items, pattern.level)))
  end
  if flags:find("c") then
    return confirm(chosen, rep, ctx.line or (":s/" .. pat .. "/" .. rep .. "/" .. flags))
  end
  local changes, removed = split_chosen(chosen)
  M.apply(changes, removed)
  local word = #changes > 0 and "changed " or "removed "
  paw.notify(
    word
      .. util.amount(#chosen, pattern.level)
      .. (#chosen < #items and string.format(" of %d that match (g for all)", #items) or "")
  )
end

--- Run keys at each place: `go()` puts the cursor there first.
local function at_each(places: {function()}, keys: string)
  if keys == "" then
    fail("`normal` needs keys to type: `:5,8normal x`")
  end
  local failed: string
  for _, go in ipairs(places) do
    keymap().set_mode("n")
    go()
    local ok, err = pcall(keymap().normal, keys) as (boolean, string)
    if not ok then
      failed = failed or tostring(err)
    end
  end
  keymap().set_mode("n")
  if failed then
    paw.notify(failed, "error")
  end
end

local function normal(ctx: Context): Result
  local keys = tostring(ctx.args[1] or "")
  keys = keys:match("^%s?(.*)$")
  if not ctx.range and not ctx.target then
    keymap().normal(keys)
    return
  end
  local r = range_of(ctx, ".")
  local set = r.selection
  if set and (#set.members > 1 or set.family == "objects") then
    if keys == "" then
      fail("`normal` needs keys to type: `:'<,'>normal x`")
    end
    keymap().at_members(set, keymap().parse(keys), "typed `" .. keys .. "`")
    return
  end
  local places: {function()} = {}
  if r.items then
    for i, item in ipairs(r.items) do
      -- By address: what an earlier run moved or removed is found or skipped.
      local uri = M.address_of(item)
      places[i] = function()
        if M.item_of(uri) then
          M.show(M.item_of(uri))
        end
      end
    end
  elseif whole_parts(r) then
    for i, id in ipairs(r.parts) do
      places[i] = function() ui().focus("arrange"); paw.cursor.set_part(id) end
    end
  else
    -- Where the range starts, then every bar line inside it.
    local bars: {number} = {r.from}
    for _, bar in ipairs(paw.time.bars(r.from + NEAR, r.to - NEAR)) do
      bars[#bars + 1] = bar.beat
    end
    local parts: {integer | boolean} = in_view_clips(r) and {false} or r.parts or {paw.cursor.part_id()}
    local a = adapter()
    for _, id in ipairs(parts) do
      for _, beat in ipairs(bars) do
        places[#places + 1] = function()
          if id is integer then
            paw.cursor.set_part(id)
          end
          if a.go then
            a.go(beat)
          else
            paw.cursor.set_beat(beat)
          end
        end
      end
    end
  end
  at_each(places, keys)
end

--- Run a command on every match of a pattern, or put the matches in the
--- quickfix list when there is no command.
local function global(ctx: Context, invert: boolean): Result
  local portions = delimited(arg_text(ctx), 2)
  if not portions then
    fail("`g` needs a pattern: `:g/vel<20/d`")
  end
  local pat = pattern_text(portions[1])
  local pattern = M.pattern(pat)
  local r = range_of(ctx, "%")
  local matches: {Item} = {}
  for _, item in ipairs(M.items(r, pattern.level)) do
    if pattern.test(item) ~= invert then
      matches[#matches + 1] = item
    end
  end
  local cmd = (portions[2] or ""):match("^%s*(.-)%s*$")
  local title = string.format(":%s/%s/", invert and "v" or "g", pat)
  -- Vim's `:g/pat/p` prints the lines: here the list of them is the print.
  local prints: {string: boolean} = {
    [""] = true, p = true, print = true, ["#"] = true, nu = true, number = true, l = true, list = true
  }
  if prints[cmd] then
    local entries: {QfModule.Item} = {}
    for i, item in ipairs(matches) do
      entries[i] = {address = M.address_of(item), text = M.label(item), source = "ex"}
    end
    paw.qf.set(entries, {title = title})
    paw.notify(
      string.format(
        "%s in the quickfix list: )q goes through them, :cdo runs a command on each",
        util.amount(#matches, pattern.level)
      )
    )
    return
  end
  if #matches == 0 then
    paw.notify(string.format("no %ss match `%s`", pattern.level, pat), "warn")
    return
  end
  local _, rest = M.range(cmd)
  local name, args, steps = M.split(rest or cmd)
  local spec = name and commands.get(name)
  if spec and spec.items then
    local c: Context = {range = {items = matches}, steps = steps, line = ctx.line}
    return commands.run(name, {args}, c)
  end
  -- Any other command runs once at each match, the cursor on it.
  for _, item in ipairs(matches) do
    local uri = M.address_of(item)
    local now = M.item_of(uri)
    if now then
      M.show(now)
      local c: Context = {target = uri}
      commands.exec(cmd, c)
    end
  end
end

--- What `ex` takes besides the names and the function.
local record ExOptions
  items: boolean
  previews: boolean
  desc: string
  label: string
  adjust: {contracts.AdjustParam}
end

--- Define an Ex command: a command that takes a range, as `:5,8d`.
--- `opts.items` says it also works on the matches `:g` hands it.
--- `opts.previews` says the command line hears a line of this command as it
--- is typed (`M.preview`): the kernel asks Lua for a preview only then.
local function ex(names: {string}, run: function(Context): Result, opts: ExOptions)
  for i, name in ipairs(names) do
    if i == 1 then
      commands.define(name, run, {desc = opts.desc, label = opts.label, range = true, raw = true, adjust = opts.adjust})
    else
      commands.alias(name, names[1])
    end
    local spec = commands.get(name)
    spec.ex, spec.items = true, opts.items
    spec.previews = i == 1 and opts.previews or nil
    commands.specs:put(name, spec)
  end
end

ex(
  {"d", "d!"},
  function(ctx: Context): Result delete_or_yank(ctx, false) end,
  {
    items = true,
    desc = "Delete what a range holds into a register: `:5,8d`, `:t2 d` whole parts, `:5,8d!` taking the time out",
    label = "Delete",
  }
)
ex(
  {"y"},
  function(ctx: Context): Result delete_or_yank(ctx, true) end,
  {items = true, desc = "Yank what a range holds: `:5,8y`, `:5,8y a` into register a", label = "Yank"}
)
ex(
  {"co", "co!"},
  function(ctx: Context): Result copy_or_move(ctx, false) end,
  {desc = "Copy a range to a place: `:5,8co 17` over what is there, `co!` making room", label = "Copy"}
)
ex(
  {"m", "m!"},
  function(ctx: Context): Result copy_or_move(ctx, true) end,
  {desc = "Move a range to a place: `:5,8m 17`, `m!` closing the gap and making room", label = "Move"}
)
ex(
  {">"},
  function(ctx: Context): Result shift(ctx, 1) end,
  {
    items = true,
    desc = "Move the clips (or the piano roll's notes) of a range a grid step later: `:5,8>`, `:5,8>>` two",
    label = "Move later",
  }
)
ex(
  {"<"},
  function(ctx: Context): Result shift(ctx, -1) end,
  {items = true, desc = "Move the clips (or notes) of a range a grid step earlier", label = "Move earlier"}
)
ex(
  {"j"},
  function(ctx: Context): Result
    local r = range_of(ctx, ".")
    if r.items or in_view_clips(r) or whole_parts(r) then
      fail("`j` joins the clips of a stretch of time: `:5,8j`")
    end
    local joined = 0
    for _, id in ipairs(time_parts(r)) do
      if paw.edit.arrange.join(id, r.from, r.to) then
        joined = joined + 1
      end
    end
    paw.notify(joined == 0 and "nothing to join" or "joined clips on " .. util.amount(joined, "part"))
  end,
  {desc = "Join the MIDI clips of a range into one on each part: `:5,8j`", label = "Join clips"}
)
ex(
  {"mute", "mute!"},
  function(ctx: Context): Result mute_or_solo(ctx, "mute", true) end,
  {
    items = true,
    desc = "Mute parts (`:t2,t4 mute`) or the clips of a stretch of time (`:5,8 mute`); `mute!` switches",
    label = "Mute",
  }
)
ex(
  {"unmute"},
  function(ctx: Context): Result mute_or_solo(ctx, "mute", false) end,
  {items = true, desc = "Unmute parts or clips: `:t* unmute`", label = "Unmute"}
)
ex(
  {"solo", "solo!"},
  function(ctx: Context): Result mute_or_solo(ctx, "solo", true) end,
  {items = true, desc = "Solo parts: `:t/Drums/ solo`; `solo!` switches", label = "Solo"}
)
ex(
  {"unsolo"},
  function(ctx: Context): Result mute_or_solo(ctx, "solo", false) end,
  {items = true, desc = "Unsolo parts: `:t* unsolo`", label = "Unsolo"}
)
--- What a command that sets a value of parts says: the name and the
--- new value of one part, `Strings volume -6.0 dB`; of more, the value
--- when they share it, `pan L80 on 3 parts`, or else their count.
local function set_words(ids: {integer}, what: string, shown: function(t: types.Part): string): string
  local values: {string: boolean} = {}
  local first: string
  for _, id in ipairs(ids) do
    local value = shown(api.part_get(id) as types.Part)
    first = first or value
    values[value] = true
  end
  if #ids == 1 then
    return string.format("%s %s %s", (api.part_get(ids[1]) as types.Part).name, what, first)
  end
  local one = next(values)
  if one and next(values, one) == nil then
    return string.format("%s %s on %s", what, first, util.amount(#ids, "part"))
  end
  return what .. " of " .. util.amount(#ids, "part")
end

--- Say `words` of a change of the fader or the pan of the parts `ids`, and
--- that a lane sets the value when one does.
local function say_fader(ids: {integer}, target: string, words: string)
  local note = paw.lanes.fader_note(ids, target)
  if note then
    paw.notify(words .. ", " .. note, "warn")
  else
    paw.notify(words)
  end
end

ex(
  {"volume"},
  function(ctx: Context): Result
    local text = number_arg(ctx, "volume", "`:t* volume -6` to -6 dB, `-=3` 3 dB down")
    local read = cmdline().read_value
    local ids = set_parts(
      ctx,
      "volume",
      function(t: types.Part): types.PartChanges
        local v = read(text, t.volume)
        if not v then
          fail("`%s`: not a volume: `-6`, `+=2`, `-=3`", text)
        end
        return {volume = util.clamp(v, -150, 24)}
      end
    )
    say_fader(
      ids,
      "volume",
      set_words(ids, "volume", function(t: types.Part): string return draw.db_text(t.volume) .. " dB" end)
    )
  end,
  {items = true, desc = "Set the volume of parts: `:t* volume -6` sets -6 dB, `-=3` steps down 3 dB", label = "Volume"}
)
ex(
  {"pan"},
  function(ctx: Context): Result
    local text = number_arg(ctx, "pan", "`:t2 pan -0.5` half left, `+=0.1` a step right")
    local number = tonumber(text:match("([%d.]+)$"))
    if number and number > 1 then
      if number > 100 then
        fail("`%s`: a pan is from -1 (left) to 1 (right), or from -100 to 100", text)
      end
      text = text:gsub("[%d.]+$", tostring(number / 100))
    end
    local read = cmdline().read_value
    local ids = set_parts(
      ctx,
      "pan",
      function(t: types.Part): types.PartChanges
        local v = read(text, t.pan)
        if not v then
          fail("`%s`: not a pan: `-0.5`, `+=0.1`, `0`", text)
        end
        return {pan = util.clamp(v, -1, 1)}
      end
    )
    say_fader(ids, "pan", set_words(ids, "pan", function(t: types.Part): string return draw.pan_text(t.pan) end))
  end,
  {
    items = true,
    desc = "Pan parts, -1 left to 1 right, or -100 to 100: `:t2 pan -0.5`, `:pan -80`, `+=0.1` a step right",
    label = "Pan",
  }
)
--- The lines of grid `g` from the line at or before beat `first` to the
--- second line after beat `final`: each line that a note from `first` to
--- `final` can snap to.
local function lines_between(g: timegrid.Grid, first: number, final: number): {number}
  local lines: {number} = {}
  local t = g:floor(timegrid.tick(math.max(0, first)))
  local stop = g:next(g:next(g:floor(timegrid.tick(math.max(0, final)))))
  while true do
    lines[#lines + 1] = timegrid.beat(t)
    local after = g:next(t)
    if t >= stop or after <= t then
      return lines
    end
    t = after
  end
end

--- Snap the notes `items` as `snap_notes` does, and give how many moved. A
--- note that keeps a written place keeps it (`paw.written`).
local function snap_items(items: {Item}, g: timegrid.Grid, strength: number): integer
  local starts, offsets: {number}, {number} = {}, {}
  for i, item in ipairs(items) do
    starts[i], offsets[i] = item.note.start, item.at - item.note.start
  end
  local changes: {Changed} = {}
  for i, start in ipairs(transform.snap_all(starts, offsets, {time_grid = g, strength = strength})) do
    local item = items[i]
    if start ~= item.note.start then
      local meta = written.plays(item.note, start)
      changes[#changes + 1] = {item = item, change = {start = start, meta = meta ~= item.note.meta and meta or nil}}
    end
  end
  M.apply(changes)
  return #changes
end

--- Snap the notes of range `r` to the lines of grid `g`, `strength` of the
--- way (0 to 1), as one edit. On the song's grid, so that clips that start
--- off it still line up. Gives the count of the notes and of those that
--- moved. A range of matches has its notes in Lua already. Any other range
--- has them found and moved in the kernel, with no table for each note:
--- there can be thousands. Nil, with a warning, when the range holds no note.
local function snap_notes(r: Range, g: timegrid.Grid, strength: number): integer, integer
  if r.items then
    local items = settled(M.items(r, "note"))
    if #items == 0 then
      no_notes(r)
      return nil
    end
    commands.about(util.amount(#items, "note"))
    return #items, snap_items(items, g, strength)
  end
  local chosen = note_selection(r)
  local span = api.note_span(chosen)
  if span.count == 0 then
    no_notes(r)
    return nil
  end
  commands.about(util.amount(span.count, "note"))
  for _, id in ipairs(span.unsettled) do
    written.settle(id)
  end
  local lines = lines_between(g, span.first, span.last)
  return span.count, api.notes_snap(chosen, {lines = lines, strength = strength})
end

ex(
  {"quantize"},
  function(ctx: Context): Result
    local params = commands.params(ctx)
    local grid = grid_arg(params.grid ~= nil and tostring(params.grid) or "")
    local given = params.strength
    local strength: number = 100
    if given is number then
      strength = given
    elseif given ~= nil then
      fail("`strength` is from 0 to 100, not `%s`", tostring(given))
    end
    if strength < 0 or strength > 100 then
      fail("`strength` is from 0 to 100, not `%g`", strength)
    end
    local time_grid = timegrid.window({note = true, bare = true, setting = grid})
    local count, moved = snap_notes(range_of(ctx, "."), time_grid, strength / 100)
    if not count then
      return
    end
    if moved == 0 then
      return paw.notify(
        string.format("%s on the grid of %s already", util.amount(count, "note"), util.amount(grid, "beat"))
      )
    end
    paw.notify(
      string.format(
        "snapped %s to %s%s",
        util.amount(count, "note"),
        util.amount(grid, "beat"),
        strength < 100 and string.format(" at %g%%", strength) or ""
      )
    )
  end,
  {
    items = true,
    desc = "Snap the notes of a range to the grid: `:%quantize`, `:5,8quantize 1/16`, `:quantize 1/16 strength=50` moves them half way",
    label = "Quantize",
    adjust = {
      {name = "grid", values = {"1/4", "1/8", "1/16", "1/32", "1/12", "1/24"}},
      {name = "strength", min = 0, max = 100, step = 5, default = 100},
    },
  }
)
ex(
  {"transpose"},
  function(ctx: Context): Result
    local given = commands.params(ctx).semitones
    local by = math.tointeger(tonumber((tostring(given == nil and "" or given):gsub("^%+", ""))))
    if not by then
      fail("`transpose` needs semitones: `:5,8transpose 12`, `-3`")
    end
    local items = notes_in(ctx)
    if not items then
      return
    end
    commands.about(util.amount(#items, "note"))
    local changes: {Changed} = {}
    for i, item in ipairs(items) do
      changes[i] = {item = item, change = {pitch = math.tointeger(util.clamp(item.note.pitch + by, 0, 127))}}
    end
    M.apply(changes)
    paw.notify(string.format("moved %s by %d", util.amount(#items, "note"), by))
  end,
  {
    items = true,
    desc = "Move the notes of a range up or down: `:5,8transpose 12`, `:%transpose -3`",
    label = "Transpose",
    adjust = {{name = "semitones", min = -127, max = 127, step = 1}},
  }
)
ex(
  {"s"},
  function(ctx: Context): Result substitute(ctx) end,
  {
    items = true,
    previews = true,
    desc = "Change what matches a pattern: `:%s/c4/d4/g`, `:s/vel>100/vel=90/`, `:%s/name:Verse/name:Chorus/`; flags g c n",
    label = "Substitute",
  }
)
ex(
  {"&", "&&"},
  function(ctx: Context): Result ctx.args = {""}; ctx.keep_flags = ctx.name == "&&"; substitute(ctx) end,
  {items = true, desc = "Do the last :s again on a range; `&&` with its flags", label = "Substitute again"}
)
ex(
  {"g", "g!"},
  function(ctx: Context): Result return global(ctx, bang(ctx)) end,
  {
    previews = true,
    desc = "Run a command on every match: `:g/vel<20/d`, `:g/name:Verse/mute`; no command puts them in the quickfix list",
    label = "Global",
  }
)
ex(
  {"v"},
  function(ctx: Context): Result return global(ctx, true) end,
  {previews = true, desc = "Run a command on every thing that does not match: `:v/c/d`", label = "Global, not matching"}
)
-- `normal` alone types keys; with a range, at each bar, part, clip or note of it.
ex(
  {"normal"},
  normal,
  {
    items = true,
    desc = "Type keys: `normal 3j dd`; with a range at each bar of it, `:t* normal gc` at each part, `:g/c4/normal x` at each match",
  }
)

-- Running a line -------------------------------------------------------------------

--- Split what follows a range into the command's name, the text after it,
--- and how many times a `>` or `<` was typed (paw.api.ex_command).
function M.split(rest: string): string, string, integer
  local command = M.command(rest)
  if command then
    return command.name, command.args, command.steps and math.tointeger(command.steps)
  end
end

--- The command at the start of what follows a range: its name, its `!`,
--- the steps of `>` or `<`, its text and the register that the text names.
--- Nil when no name starts there.
function M.command(rest: string): types.ExCommand
  local command, err = api.ex_command(rest)
  if err then
    error(err, 0)
  end
  return command
end

--- True when the focused view has a time cursor that a jump moves: the
--- arrange view, an editor of notes, or a view with a `go` of its own
--- (`paw.ex.view`).
function M.has_cursor(): boolean
  return adapter().go ~= nil
end

--- The beat of the song where the time cursor of the focused view is, else
--- that of the cursor of the song.
function M.at(): number
  return M.has_cursor() and cursor_beat() or paw.cursor.beat
end

--- The part that the focused view is about: that of the clip that it
--- edits, else that of the cursor.
function M.part(): integer
  return cursor_part()
end

--- Move the time cursor of the focused view to a beat of the song: its own
--- cursor when it has one (`has_cursor`), else the cursor of the song.
--- Each command and key that goes to a place in time uses it.
function M.to(beat: number)
  local a = adapter()
  if a.go then
    a.go(beat)
  else
    paw.cursor.set_beat(beat)
  end
end

--- What a jump of the command line moves: the part of the cursor, or
--- its time.
local enum Moved
  "part"
  "time"
end

--- After a jump of the command line (`:t8` to a part, `:89` to a bar),
--- give the keyboard to a window that shows what moved, as Vim's `:5`
--- moves the cursor of the window that has the keyboard. A panel (the
--- devices, the inspector) shows neither, so the arrange view gets the
--- keyboard for a part, and the window with time for a time
--- (`paw.layout.time_window`).
function M.follow(moved: Moved)
  local focused = ui().focused
  if moved == "part" then
    if focused ~= "arrange" and focused ~= "mixer" and ui().visible("arrange") then
      ui().focus("arrange")
    end
    return
  end
  local view = ui().views:get(focused)
  if (view and view.time_axis) or M.has_cursor() then
    return
  end
  local win = paw.layout.time_window()
  if win then
    paw.layout.enter(win)
  end
end

--- Move to where a range starts, as `:5` does in Vim.
function M.go(r: Range)
  keymap().push_jump()
  if r.parts then
    paw.cursor.set_part(r.parts[1])
    if r.part_range then
      M.follow("part")
    end
  end
  if r.from then
    M.to(r.from)
    M.follow("time")
  end
end

--- A copy of a context with a field or two more (a shallow copy: the
--- fields that the one who runs the line gave stay as they are).
local function with(ctx: Context, extra: Context): Context
  return util.merge(ctx as {string: util.Data}, extra as {string: util.Data}) as Context
end

--- Run a command line, as typed after `:`, with a range in front if it
--- has one. A line with a range, or an Ex command, is one undo step named
--- after the line (a line typed after `:` always is).
function M.exec(line: string, ctx?: Context): Result
  ctx = ctx or {}
  local range, rest, err = M.range(line)
  if err then
    error(err, 0)
  end
  if not rest:match("%S") then
    if range then
      M.go(range)
    end
    return
  end
  local command = M.command(rest)
  if not command then
    error("`" .. rest:match("^%s*(.-)%s*$") .. "`: not a command", 0)
  end
  local name = command.name
  local spec = commands.get(name)
  if not spec then
    spec = commands.main(name)
    if not spec then
      error(commands.unknown(name), 0)
    end
    name = spec.name
  end
  local text = line:match("^%s*:?(.-)%s*$")
  if spec.ex and (range or name ~= "normal") then
    api.undo_label(":" .. text)
    local steps = command.steps and math.tointeger(command.steps)
    return commands.run(
      name, {command.args}, with(ctx, {range = range, steps = steps, line = ":" .. text, register = command.register})
    )
  end
  local _, parsed = commands.parse(name .. " " .. command.args)
  local stray = commands.stray(spec, parsed)
  if stray then
    paw.notify(stray, "warn")
    return
  end
  if not range then
    return commands.run(name, parsed, ctx)
  end
  -- A number right before a command that takes no range is its count.
  if range.single and not spec.range then
    return commands.run(name, parsed, with(ctx, {count = range.bars[1]}))
  end
  api.undo_label(":" .. text)
  ctx.range = range
  if spec.range then
    local function run(r: Range): Result
      local c = with(ctx, {range = r})
      if r.selection then
        return selection.with(r.selection, function(): Result return commands.run(name, parsed, c) end)
      end
      return commands.run(name, parsed, c)
    end
    -- A view of several clips runs its own commands on each in its own way.
    local each = adapter().each_clip
    if range.clips and each and not spec.whole then
      return each(range, run)
    end
    return run(range)
  end

  if range.selection and not range.part_range then
    return selection.with(range.selection, function(): Result return commands.run(name, parsed, ctx) end)
  end
  if whole_parts(range) then
    -- Any command at each part, the cursor on it, as `:g` runs one at each match.
    for _, id in ipairs(range.parts) do
      paw.cursor.set_part(id)
      commands.run(name, parsed, with(ctx, {target = paw.address.part(id)}))
    end
    return
  end
  error("`" .. name .. "` takes no range of bars", 0)
end

-- Confirming each change (`:s///c`) -----------------------------------------------

local view_state: Shown -- what the views show while a line is typed: see M.preview

--- Give the arrange view the marks of what `view_state` shows: the parts of
--- the range in the heads, and the clips that match (or hold notes that
--- do) lit, with how many at their end. Then draw again.
local function show_state()
  local s = view_state
  local marks: {types.ViewMark} = {}
  for id in pairs(s and s.parts or {}) do
    marks[#marks + 1] = {part = id, text = "▌", style = "ExCurrent"}
  end
  for id, n in pairs(s and s.clips or {}) do
    local current = s.current and s.current.clip and s.current.clip.id == id
    local style = current and "ExCurrent" or "ExMatch"
    marks[#marks + 1] = {clip = id, style = style, place = "over"}
    if s.notes[id] then
      marks[#marks + 1] = {clip = id, text = tostring(n), style = style, place = "end"}
    end
  end
  table.sort(
    marks,
    function(a: types.ViewMark, b: types.ViewMark): boolean
      return (a.part or a.clip) < (b.part or b.clip)
        or ((a.part or a.clip) == (b.part or b.clip) and a.text == nil and b.text ~= nil)
    end
  )
  described.set_marks("arrange", "ex", #marks > 0 and {priority = 45, marks = marks} or nil)
  api.ui_redraw()
end

confirm = function(chosen: {Chosen}, rep: string, line: string)
  local accepted: {Chosen} = {}
  local i = 0
  local function done()
    view_state = nil
    api.undo_label(line)
    local changes, removed = split_chosen(accepted)
    M.apply(changes, removed)
    paw.notify(string.format("changed %d of %d", #accepted, #chosen))
    show_state()
  end
  local ask: function()
  ask = function()
    i = i + 1
    if i > #chosen then
      return done()
    end
    local c = chosen[i]
    view_state = view_state or {matches = {}, notes = {}, clips = {}}
    view_state.current = c.item
    show_state()
    M.show(c.item)
    local what = rep == "" and "remove" or "replace with " .. rep
    cmdline().ask_key(
      string.format("%s: %s (%d of %d)? y/n/a/q/l ", M.label(c.item), what, i, #chosen),
      function(key: string)
        if key == "y" then
          accepted[#accepted + 1] = c
          ask()
        elseif key == "n" then
          ask()
        elseif key == "a" then
          for k = i, #chosen do
            accepted[#accepted + 1] = chosen[k]
          end
          done()
        elseif key == "l" then
          accepted[#accepted + 1] = c
          done()
        elseif key == "q" or key == "<Esc>" or key == "<C-c>" then
          done()
        else
          i = i - 1
          ask()
        end
      end
    )
  end
  -- The matches stay lit while each is asked about.
  view_state = {matches = {}, notes = {}, clips = {}}
  for _, c in ipairs(chosen) do
    M.mark(view_state, c.item, c.change)
  end
  ask()
end

-- Live preview ---------------------------------------------------------------------
--
-- While a line is typed, the views show what it would act on, as Neovim's
-- `inccommand` does: the stretch of time on the rulers, the parts in the
-- headers, the matches lit, and what a replacement would make of them as
-- ghosts in the piano roll. Nothing changes until Enter.

--- Remember an item for the views: lit, and with its change as a ghost.
function M.mark(state: Shown, item: Item, change: Change | boolean)
  state.matches[#state.matches + 1] = item
  if item.kind == "note" then
    state.notes[item.clip.id] = state.notes[item.clip.id] or {}
    state.notes[item.clip.id][item.note.id or item.place] = {item = item, change = change}
    state.clips[item.clip.id] = (state.clips[item.clip.id] or 0) + 1
  elseif item.kind == "clip" then
    state.clips[item.clip.id] = (state.clips[item.clip.id] or 0) + 1
  else
    state.parts = state.parts or {}
    state.parts[item.part] = true
  end
end

local function preview_of(text: string): string, string
  local r, rest, err = M.range(text)
  if err then
    return err, "error"
  end
  local state: Shown = {matches = {}, notes = {}, clips = {}}
  if r then
    state.from, state.to = r.from, r.to
    if r.parts then
      state.parts = {}
      for _, id in ipairs(r.parts) do
        state.parts[id] = true
      end
    end
  end
  view_state = state
  local ok, name, args = pcall(M.split, rest)
  if not ok or not name then
    return r and M.describe(r) or nil
  end
  local base = name:gsub("!$", "")
  local spec = commands.get(base)
  if spec and spec.previews then
    local portions = delimited(args or "", base == "s" and 3 or 2)
    if not portions or (portions[1] == "" and not last.pattern) then
      return r and M.describe(r) or nil
    end
    local pattern = M.pattern(portions[1] ~= "" and portions[1] or last.pattern)
    local range = r or range_of({}, base == "s" and "." or "%")
    if not r then
      state.from, state.to = range.from, range.to
    end
    if base == "s" then
      local replacement = portions[2] and M.replacement(portions[2], pattern) or nil
      local items, chosen = M.substitution(range, pattern, replacement or {}, portions[3] or "")
      for _, c in ipairs(chosen) do
        M.mark(state, c.item, replacement and c.change)
      end
      local words = string.format("%s match", util.amount(#items, pattern.level))
      if replacement and #chosen < #items then
        words = words .. string.format(", %d change (g: all)", #chosen)
      end
      if replacement and #replacement == 0 and portions[3] then
        words = words .. ", removed"
      end
      return words
    end
    local invert = base == "v" or name == "g!"
    local n = 0
    for _, item in ipairs(M.items(range, pattern.level)) do
      if pattern.test(item) ~= invert then
        n = n + 1
        M.mark(state, item, nil)
      end
    end
    return string.format("%s %s", util.amount(n, pattern.level), invert and "do not match" or "match")
  end
  if r then
    return M.describe(r)
  end
end

--- Show what a line typed so far would do: called by the command line as
--- it changes, and with nil when it closes. Returns a few words for the
--- command line, and "error" when they say what is wrong.
function M.preview(text?: string): string, string
  -- The views change only when a range or a match was on them or is now:
  -- a command name alone leaves the frame as it is.
  local function lit(): boolean
    local s = view_state
    return s ~= nil and (s.from ~= nil or s.parts ~= nil or #s.matches > 0)
  end
  local had = lit()
  view_state = nil
  if text then
    local ok, words, level = pcall(preview_of, text)
    if not ok then
      words, level = tostring(words), "error"
    end
    if level == "error" then
      view_state = nil
    end
    -- A range typed up to its comma (`:t2,`, `:5,`) is not finished yet,
    -- not wrong: it says nothing until there is more, and Enter says why.
    if level == "error" and text:match("[,;]t?%s*$") then
      words, level = nil, nil
    end
    if had or lit() then
      show_state()
    end
    return words, level
  end
  show_state()
end

--- What the views show now, for frontends and tests: `{ from, to, parts,
--- matches, notes, clips, current }`, or nil.
function M.shown(): Shown
  return view_state
end

--- A note editor: the range on its ruler, matches lit, replacements as ghosts.
local function paint_notes(p: NoteLayer)
  local s = view_state
  if not s then
    return
  end
  local offset0 = p.clip and p.clip.start or 0
  if s.from then
    local x0, x1 = p.x(s.from - offset0), p.x(s.to - offset0)
    local from = math.max(0, x0)
    local w = math.min(p.ruler.width, x1) - from
    if w > 0 then
      p.ruler:fill(from, 0, w, 1, nil, "ExRange")
    end
  end
  for _, portion in ipairs(p.portions or {{id = p.clip.id, offset = 0}}) do
    local marks = s.notes[portion.id]
    if marks then
      local offset = portion.offset or 0
      for key, m in pairs(marks) do
        local n = m.item.note
        local cur = s.current
        local current = cur and cur.kind == "note" and cur.clip.id == portion.id and (cur.note.id or cur.place) == key
        local x0, x1 = p.x(n.start + offset), p.x(n.start + n.length + offset)
        local row = p.row(n.pitch)
        if row then
          p.roll:fill(x0, row, math.max(1, x1 - x0), 1, nil, current and "ExCurrent" or "ExMatch")
        end
        local c = m.change
        if c is Change and (c.pitch or c.length or c.start) then
          local start, len = c.start or n.start, c.length or n.length
          local grow = p.row(c.pitch or n.pitch)
          if grow then
            local g0, g1 = p.x(start + offset), p.x(start + len + offset)
            p.roll:fill(g0, grow, math.max(1, g1 - g0), 1, opt.ascii and ":" or "░", "ExGhost")
          end
        end
      end
    end
  end
end

editor.layer("ex", 45, paint_notes)

-- The arrange view: the range on the ruler, its parts marked in the
-- headers, clips that match (or hold notes that do) lit with how many.
(paw.ui.views:get("arrange") as Arrange).layers.ex = function(_: Arrange, layer: ArrangeLayer)
  local s = view_state
  if not (s and s.from) then
    return
  end
  local x0, x1 = layer.x(s.from), layer.x(s.to)
  local from = math.max(0, x0)
  local w = math.min(layer.ruler.width, x1) - from
  if w > 0 then
    layer.ruler:fill(from, 0, w, 1, nil, "ExRange")
  end
end
-- Completion of ranges ---------------------------------------------------------------

--- What could finish a range being typed: marks after `'`, parts after
--- `t/`. Nil when the line is not in the middle of one.
function M.complete_range(line: string): {commands.Entry}
  local before = line:match("^(.-)'%a?$")
  if before and not before:find("%s") then
    local out: {commands.Entry} = {{text = before .. "'<,'>", label = "'<,'>", desc = "the last selection"}}
    local names: {string} = {}
    for _, m in ipairs(paw.marks.list()) do
      if m.letter then
        names[#names + 1] = m.letter
      end
    end
    table.sort(names)
    for _, name in ipairs(names) do
      local ok, at = pcall(mark_beat, name)
      out[#out + 1] = {
        text = before .. "'" .. name, label = "'" .. name, desc = ok and "mark at " .. paw.time.format(at) or "mark"
      }
    end
    local typed = line:match("'(%a)$")
    if typed then
      local kept: {commands.Entry} = {}
      for _, c in ipairs(out) do
        if c.label:sub(2, 2) == typed then
          kept[#kept + 1] = c
        end
      end
      out = kept
    end
    return out
  end
  local stem = line:match("^%s*t/([^/]*)$")
  if stem then
    local out: {commands.Entry} = {}
    for i, id in ipairs(scoped()) do
      local name = api.part_get(id).name
      if util.find_name(stem, name) then
        local pattern = util.escape_name(name)
        local found = 0
        for _, other in ipairs(scoped()) do
          if util.find_name(pattern, api.part_get(other).name) then
            found = found + 1
          end
        end
        if found > 1 then
          pattern = "^" .. pattern .. "$"
        end
        out[#out + 1] = {text = "t/" .. pattern .. "/ ", label = "t/" .. name .. "/", desc = "part " .. i}
      end
    end
    return out
  end
end

--- Field names as they are typed in a pattern: `:%s/ve` offers `vel`.
function M.complete_pattern(line: string): {commands.Entry}
  local head, word = line:match("^(.-[/%s|!])([%a_]+)$")
  if not head or not line:find("[sgv]!?/") then
    return nil
  end
  local out: {commands.Entry} = {}
  for name, spec in pairs(M.fields:entries()) do
    if name:sub(1, #word) == word:lower() and name ~= word:lower() then
      out[#out + 1] = {text = head .. name, label = name, desc = spec.desc}
    end
  end
  table.sort(out, function(a: commands.Entry, b: commands.Entry): boolean return a.label < b.label end)
  return #out > 0 and out or nil
end

--- `:t Bass`: go to the part with that name, as `:t25` goes to the 25th.
--- The name follows the rule of every command that takes a part
--- (paw/part_names.tl).
commands.define(
  "t",
  function(ctx: Context): Result
    local name = tostring(ctx.args[1] or ""):match("^%s*(.-)%s*$")
    if name:match("^%d+$") then
      return M.exec("t" .. name)
    end
    if name == "" then
      fail("`:t` takes a part: `:t25`, `:t Bass`, or `:t/Bass/` for each part that holds Bass")
    end
    local id, why = require("paw.part_names").find(name)
    if not id then
      fail(why)
    end
    M.go({parts = {id}, part_range = true} as Range)
  end,
  {
    desc = "Go to a part by its name, as `:t25` goes to part 25: `t Bass`, `t Lead Vox`",
    raw = true,
    complete = {"parts"},
  }
)

return M
