--- The audio clip view: the sound of one audio clip along time, close. It
--- is the editor of audio clips (`paw.editor`): `Enter` on an audio clip
--- opens it in the window, and `zw` goes up to the arrange view.
---
--- The view lays out the title, the ruler, the bands, the scale and the
--- line of facts, and the kernel draws the band of fades, the band of
--- slices and the two-sided waveform (`paw.api.wave_paint`). The view
--- moves the time cursor of the arrange view: the clip commands of the
--- arrange view (`clip.split`, the fades, the gain) act at the cursor of
--- the view as they do there.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local axis = require("paw.axis")
local editor = require("paw.editor")
local events = require("paw.events")
local timegrid = require("paw.timegrid")
local util = require("paw.util")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type types = require("paw.types")

local type Buf = contracts.Buf

--- The columns of a beat at the nearest zoom and at the farthest.
local ZOOM_MAX = 4096
local ZOOM_MIN = 1 / 64

--- The largest zoom of the amplitude.
local AMP_MAX = 64

--- The width of the column of the scale, and the least width of a window
--- that shows it.
local SCALE = 5
local SCALE_FROM = 40

--- The least rows of a window that shows the bands of fades and slices.
local BANDS_FROM = 14

--- What the hand holds: the clip, one of its edges, or its sound.
local enum Handle
  "clip"
  "start"
  "end"
  "sound"
end

--- The hand: what it holds, the point where it took hold, its group of
--- undo steps, and the clip as it was, which `<C-u>` gives back.
local record Hand
  handle: Handle
  clip: integer
  point: integer
  group: integer
  start: number
  length: number
  offset: number
end

--- What the last draw laid out: the size of the window, where the time
--- of the window starts on the screen and how wide it is, the line of
--- the body and its rows, and the axis of the clip's beats.
local record Frame
  w: integer
  h: integer
  x: integer
  tw: integer
  body: integer
  rows: integer
  axis: axis.Axis
end

local record AudioClip is contracts.NoteEditor
  --- The beat of the clip (0 is its start) at the left edge of the time.
  scroll: number
  --- The columns of a beat, or nil until the window fits the clip.
  zoom: number
  --- How many times taller the wave draws, from 1 to 64.
  amp: integer
  hand: Hand
  --- The tick where visual mode started: the range goes from it to the
  --- block of the cursor. It counts only in visual mode.
  anchor: integer
  frame: Frame
  time_grid: function(self: AudioClip): timegrid.Grid
end

local view: AudioClip = {
  timed = true,
  title = "Audio clip",
  focusable = true,
  scroll = 0,
  amp = 1,
  pitch = 60,
  tick = 0,
  window_state = {"clip_id", "scroll", "zoom", "amp", "tick", "hand", "anchor"},
  window_fresh = {"frame"},
}

--- The view in the window with the keys.
local function here(): AudioClip
  return (paw.ui.instance("audioclip") or view) as AudioClip
end

function view:clip(): objects.Clip
  if self.clip_id and pcall(api.clip_get, self.clip_id) then
    return paw.clip(self.clip_id)
  end
  self.clip_id = nil
end

--- The beat of the cursor in the clip: 0 is its start.
function view:beat(): number
  local clip = self:clip()
  return clip and timegrid.beat(paw.cursor.tick) - clip.start or 0
end

--- The ticks of the song where the clip starts and ends.
local function ticks_of(clip: objects.Clip): integer, integer
  local from = timegrid.tick(clip.start)
  return from, from + timegrid.tick(clip.length)
end

--- The grid of the window: the grid of the time views at the zoom of the
--- window, down to 1/4096 of a beat, with the clip as its scope, so that
--- its start and its end are lines.
function view:time_grid(): timegrid.Grid
  local clip = self:clip()
  local from, to: integer, integer = 0, 0
  if clip then
    from, to = ticks_of(clip)
  end
  return timegrid.window({zoom = self.zoom or 1, finest = timegrid.FINEST_SOUND, scope = {from = from, to = to}})
end

--- Put the cursor of the song at `tick` on the part of the clip: the
--- view and the arrange view share it.
function view:take_cursor(tick: integer, _pitch?: integer)
  local clip = self:clip()
  if clip then
    paw.cursor.set_part(clip:part().id)
  end
  paw.cursor.set_tick(tick)
  self.tick = paw.cursor.tick
end

function view:set(_pitch: integer, beat: number)
  local clip = self:clip()
  self:take_cursor(timegrid.tick((clip and clip.start or 0) + beat), self.pitch)
end

--- Show `clip` from its start to its end, with the cursor where
--- `paw.editor.start_tick` puts it.
local function open(self: AudioClip, clip: objects.Clip)
  self.clip_id, self.scroll, self.zoom, self.amp, self.hand = clip.id, 0, nil, 1, nil
  self:take_cursor(editor.start_tick(clip), self.pitch)
end

--- Open an audio clip in the view, in the current window or beside it
--- (`paw.opt.editor_open`).
function view:edit(clip: objects.Clip)
  if clip.kind ~= "audio" then
    return paw.notify(clip.name .. " is not an audio clip: the audio clip view shows audio clips", "warn")
  end
  open(self, clip)
  paw.ui.edit("audioclip")
  events.emit(editor.opened, {editor = "audioclip", clip = clip.id})
end

--- Open the clip that a window's name gives (`:e audio://loop`).
function view:open_target(target: string): boolean, string
  local clip = paw.layout.clip_named(target)
  if not clip then
    return false, "no clip `" .. tostring(target) .. "`"
  end
  if clip.kind ~= "audio" then
    return false, "only audio clips open in the audio clip view"
  end
  open(self, clip)
  events.emit(editor.opened, {editor = "audioclip", clip = clip.id})
  return true
end

function view:window_target(): string | integer
  if self:clip() then
    return self.clip_id
  end
end

--- The zoom that shows all of `clip` in `tw` columns: the largest power of
--- two of the columns of a beat that does.
local function fit_zoom(clip: objects.Clip, tw: integer): number
  local zoom: number = ZOOM_MAX
  while zoom > ZOOM_MIN and axis.new(0, zoom):cells(clip.length) > tw do
    zoom = zoom / 2
  end
  return zoom
end

--- The rows of a window `h` rows high: the ruler, the bands, the body
--- (an even count, so that the line of zero is between two rows) and the
--- line of facts.
local function rows_of(h: integer, ruler: integer): integer, integer, integer
  local bands = h >= BANDS_FROM and 2 or 0
  local room = h - 1 - ruler - bands - 1
  return bands, math.max(0, room - room % 2), 1 + ruler
end

--- Keep the cursor in sight: scroll the window by pages of a half.
function view:settle(width: integer, _height: integer, _ctx?: contracts.RenderContext)
  local clip = self:clip()
  if not clip then
    return
  end
  local under = paw.cursor.clip()
  if
    not self.hand and under and under.id ~= clip.id and under.kind == "audio" and under:part().id == clip:part().id
  then
    self.scroll = self.scroll + clip.start - under.start
    self.clip_id = under.id
    clip = under
  end
  local tw = width - (width >= SCALE_FROM and SCALE or 0)
  self.zoom = self.zoom or fit_zoom(clip, tw)
  self.tick = paw.cursor.tick
  local ax = axis.new(self.scroll, self.zoom)
  local x = ax:x_of(self:beat())
  if x < 0 or x >= tw then
    self.scroll = self:beat() - ax:beats(tw / 4)
  end
end

--- The cells of the cursor block: from the point to the next line of the
--- grid, at least one column.
local function cursor_columns(self: AudioClip, ax: axis.Axis, clip: objects.Clip): types.WaveColumns
  local g = self:time_grid()
  local point = paw.cursor.tick
  local x = ax:x_of(timegrid.beat(point) - clip.start)
  local to = ax:x_of(timegrid.beat(g:next(point)) - clip.start)
  return {x = x, w = math.max(1, to - x)}
end

--- The range of visual mode in ticks of the song: from the anchor to the
--- right edge of the block of the cursor, or the other way. Nil outside
--- visual mode.
local function range_of(self: AudioClip): integer, integer
  if not (self.anchor and paw.keymap.mode == "x") then
    return nil
  end
  local point = paw.cursor.tick
  local from, to = math.min(self.anchor, point), math.max(self.anchor, point)
  return from, self:time_grid():next(to)
end

--- The columns of the range of visual mode, or nil.
local function visual_columns(self: AudioClip, ax: axis.Axis, clip: objects.Clip): types.WaveColumns
  local from, to = range_of(self)
  if not from then
    return nil
  end
  local x = ax:x_of(timegrid.beat(from) - clip.start)
  return {x = x, w = math.max(1, ax:x_of(timegrid.beat(to) - clip.start) - x)}
end

--- The level of `value` (0 to 1) in decibels, with `digits` after the
--- point, for the scale and `K`.
local function db(value: number, digits?: integer): string
  if value <= 1e-5 then
    return "-inf"
  end
  return string.format("%." .. (digits or 1) .. "f", 20 * math.log(value, 10))
end

--- The column of the scale: the level of full scale at the top and the
--- bottom, half of it at the quarters, and the line of zero.
local function draw_scale(self: AudioClip, buf: Buf, body: integer, rows: integer)
  local full = 1 / self.amp
  local marks: {{integer, string}} = {
    {0, db(full, 0)},
    {rows // 4, db(full / 2, 0)},
    {rows // 2 - 1, "-inf"},
    {rows - rows // 4 - 1, db(full / 2, 0)},
    {rows - 1, db(full, 0)},
  }
  for _, mark in ipairs(marks) do
    buf:text(0, body + mark[1], util.fit(mark[2], SCALE - 1), "Comment")
  end
end

--- The facts at the cursor: the peak and the level of the sound in the
--- cell of the cursor, the gain, the fades and the slice.
local function facts(self: AudioClip, clip: objects.Clip, ax: axis.Axis, cut: boolean): string
  local beat = self:beat()
  local from = ax:beat_of(ax:x_of(beat))
  local peaks = api.clip_peaks(clip.id, 1, from, from + ax:beats(1))
  local p = peaks[1] or {0, 0, 0}
  local peak = math.max(math.abs(p[1]), math.abs(p[2]))
  local parts: {string} = {
    string.format("peak %s dB", db(peak)),
    string.format("rms %s dB", db(p[3])),
    string.format("gain %+.1f dB", clip.gain),
  }
  if clip.fade_in > 0 or clip.fade_out > 0 then
    parts[#parts + 1] = string.format("fade in %g, out %g", clip.fade_in, clip.fade_out)
  end
  if self.amp > 1 then
    parts[#parts + 1] = string.format("amplitude ×%d%s", self.amp, cut and " (cut)" or "")
  end
  return table.concat(parts, " · ")
end

--- The words of the hand for the title.
local HELD: {Handle: string} = {clip = "the clip", start = "the start", ["end"] = "the end", sound = "the sound"}

--- The title: the path of the clip, and the place of the cursor and the
--- grid, or what the hand holds.
local function draw_title(self: AudioClip, buf: Buf, clip: objects.Clip, ctx: contracts.RenderContext)
  local win = ctx and ctx.win
  local name = editor.in_place(win) and editor.path(clip, win)
    or string.format("%s › %s", clip:part().name, clip.name)
  local right = string.format(
    "%s · %s", paw.time.format(timegrid.beat(paw.cursor.tick)), timegrid.label_of(self:time_grid(), paw.cursor.tick)
  )
  if self.hand then
    right = string.format("GRAB %s at %s", HELD[self.hand.handle], paw.time.format(timegrid.beat(paw.cursor.tick)))
  end
  paw.ui.titlebar(buf, {focused = ctx and ctx.focused, name = name, right = right})
end

--- The ruler of the window: the compositor of the arrange view on the
--- beats of the song, over the columns of time. Gives its lines.
local function draw_ruler(buf: Buf, clip: objects.Clip, f: Frame, win: integer): integer
  local ctx = paw.ruler.time()
  ctx.here = function(beat: number): number return beat end
  ctx.from, ctx.to = nil, nil
  ctx.rows = {"bars"}
  ctx.view = "audioclip"
  ctx.cursor = timegrid.beat(paw.cursor.tick)
  local song = axis.new(clip.start + f.axis.scroll, f.axis.zoom)
  ctx.axis, ctx.left, ctx.right = song, song.scroll, song.scroll + song:beats(f.tw)
  local places, lines = paw.ruler.places(ctx)
  lines = math.max(1, lines)
  buf:fill(0, 1, f.w, lines, " ", "Ruler")
  local comp = paw.ruler.compose(places, ctx, f.tw, "audioclip", win)
  paw.ruler.paint(buf:sub(f.x, 1, f.tw, lines), buf:sub(0, 1, f.x, lines), comp)
  return lines
end

local function draw_empty(buf: Buf, ctx: contracts.RenderContext)
  paw.ui.titlebar(buf, {focused = ctx and ctx.focused, name = "Audio clip"})
  buf:text(1, 2, "No audio clip. Put the cursor on an audio clip in the arrange view and press <CR>.", "Comment")
end

function view:render(buf: Buf, ctx: contracts.RenderContext)
  local self = self as AudioClip
  buf:fill(0, 0, buf.width, buf.height, " ", "Normal")
  local clip = self:clip()
  if not clip then
    self.frame = nil
    return draw_empty(buf, ctx)
  end
  local w, h = buf.width, buf.height
  local x = w >= SCALE_FROM and SCALE or 0
  local f: Frame = {w = w, h = h, x = x, tw = w - x, axis = axis.new(self.scroll, self.zoom or fit_zoom(clip, w - x))}
  draw_title(self, buf, clip, ctx)
  local win = ctx and ctx.win and ctx.win.id or 0
  local lines = draw_ruler(buf, clip, f, win)
  local bands, rows, top = rows_of(h, lines)
  f.body, f.rows = top + bands, rows
  self.frame = f
  local fades = bands > 0 and buf.y + top or nil
  local marked = bands > 0 and buf.y + top + 1 or nil
  if bands > 0 then
    buf:text(0, top, util.fit("fade", x), "Comment")
    buf:text(0, top + 1, util.fit("hits", x), "Comment")
  end
  if x > 0 and rows >= 4 then
    draw_scale(self, buf, f.body, rows)
  end
  local painted = api.wave_paint(
    {
      id = clip.id,
      x = buf.x + x,
      width = f.tw,
      fades = fades,
      slices = marked,
      body = buf.y + f.body,
      rows = rows,
      clip = {x = buf.cx, y = buf.cy, w = buf.cw, h = buf.ch},
      left = self.scroll,
      zoom = f.axis.zoom,
      amp = self.amp,
      shape = paw.opt.waveform as types.WaveShape,
      whole = self.hand ~= nil,
      cursor = cursor_columns(self, f.axis, clip),
      visual = visual_columns(self, f.axis, clip),
    }
  )
  if painted.declined then
    buf:text(x + 1, f.body, painted.declined, "Comment")
  end
  buf:text(1, h - 1, util.fit(facts(self, clip, f.axis, painted.cut), w - 2), "Comment")
end

--- What a window shows besides what events announce: its clip, the
--- cursor, its scroll, its zooms and the hand.
function view:stamp(_ctx: contracts.RenderContext): string
  local self = self as AudioClip
  return table.concat(
    {
      tostring(self.clip_id),
      paw.cursor.tick,
      self.scroll,
      tostring(self.zoom),
      self.amp,
      self.hand and self.hand.handle or "",
      range_of(self) and tostring(self.anchor) or "",
    } as {string | number},
    " "
  )
end

--- The last line of the grid before the end of the clip: the cursor block
--- there ends at the end.
local function last_line(self: AudioClip, clip: objects.Clip): integer
  local from, to = ticks_of(clip)
  return math.max(from, self:time_grid():prev(to))
end

--- The beats of the song from the start of the song to `tick`, in seconds.
local function seconds(tick: integer): number
  return paw.time.to_seconds(timegrid.beat(tick))
end

--- What a move of the hand from its point to `to` does to the held
--- thing: the patch of the clip, or the reason that it stops.
local function hand_patch(hand: Hand, clip: objects.Clip, to: integer): types.ClipChanges, string
  local by = to - hand.point
  local start, length = timegrid.tick(clip.start), timegrid.tick(clip.length)
  if hand.handle == "clip" then
    if start + by < 0 then
      return nil, clip.name .. " does not move before the start of the song"
    end
    return {start = timegrid.beat(start + by)}
  elseif hand.handle == "start" then
    local offset = clip.offset + seconds(to) - seconds(start)
    if offset < 0 then
      return nil, clip.name .. " has no sound before " .. paw.time.at_text(clip.start)
    elseif to >= start + length then
      return nil, clip.name .. " is one step long at least"
    end
    return {start = timegrid.beat(to), length = timegrid.beat(start + length - to), offset = offset}
  elseif hand.handle == "end" then
    local room = api.clip_source_length(clip.id)
    if to <= start then
      return nil, clip.name .. " is one step long at least"
    elseif timegrid.beat(to - start) > room + 1e-9 then
      return nil, clip.name .. " has no sound after " .. paw.time.at_text(clip.start + room)
    end
    return {length = timegrid.beat(to - start)}
  end
  local offset = clip.offset - (seconds(to) - seconds(hand.point))
  local room = api.clip_source_length(clip.id) - clip.length
  if offset < 0 or (by < 0 and timegrid.beat(-by) > room + 1e-9) then
    return nil, clip.name .. " has no more sound on that side"
  end
  return {offset = offset}
end

--- Move what the hand holds with its point to `to`, in the undo step of
--- the hand. The point moves with it.
local function hand_to(self: AudioClip, clip: objects.Clip, to: integer)
  local hand = self.hand
  local patch, stop = hand_patch(hand, clip, to)
  if not patch then
    return paw.notify(stop, "warn")
  end
  api.undo_group_join(hand.group)
  api.clip_set(clip.id, patch)
  if patch.offset then
    local by = timegrid.beat(to - hand.point)
    api.clip_move_times(clip.id, hand.handle == "start" and -by or by)
  end
  api.undo_label("grab " .. clip.name)
  hand.point = to
  paw.cursor.set_tick(to)
end

--- Go to `to`, a tick of the song: the cursor moves, or the hand moves
--- what it holds. Nothing for a motion that stays.
local function go(to: integer)
  local self = here()
  local clip = self:clip()
  if not (clip and to) or to == paw.cursor.tick then
    return
  end
  if self.hand then
    return hand_to(self, clip, to)
  end
  paw.cursor.move_tick(to)
  self.tick = paw.cursor.tick
end

--- `count` lines of the grid after the cursor (`dir` 1) or before it,
--- inside the clip: the block of the last line ends at the end.
local function grid_motion(dir: integer, count: integer)
  local self = here()
  local clip = self:clip()
  if not clip then
    return
  end
  local to = paw.motion.grid(dir, count, paw.cursor.tick, self:time_grid())
  go(math.min(to, last_line(self, clip)))
end

--- The places of the slices of the clip, in ticks of the song: the start
--- of each with `ends` false, else the end of each, in order. Nil while
--- the onsets of its file are measured.
local function slice_ticks(clip: objects.Clip, ends: boolean): {integer}
  local found = api.clip_slices(clip.id)
  if found.measuring then
    return nil
  end
  local out: {integer} = {}
  for _, slice in ipairs(found.slices) do
    out[#out + 1] = timegrid.tick(clip.start + (ends and slice.to or slice.from))
  end
  return out
end

--- The `count`th place of `places` after `from` (`dir` 1) or before it,
--- or the farthest one there is, or nil when there is none.
local function nth_place(places: {integer}, from: integer, dir: integer, count: integer): integer
  local found: integer = nil
  local first, last, step = 1, #places, 1
  if dir < 0 then
    first, last, step = #places, 1, -1
  end
  for i = first, last, step do
    local at = places[i]
    if (dir > 0 and at > from) or (dir < 0 and at < from) then
      found, count = at, count - 1
      if count == 0 then
        break
      end
    end
  end
  return found
end

--- `w` `b` `e`: `count` starts of slices after the cursor (`dir` 1) or
--- before it, or ends of slices after it with `ends`, inside the clip.
local function slice_motion(dir: integer, ends: boolean, count: integer)
  local self = here()
  local clip = self:clip()
  if not clip then
    return
  end
  local places = slice_ticks(clip, ends)
  if not places then
    return paw.notify("the slices of " .. clip.name .. " are being measured", "warn")
  end
  local to = nth_place(places, paw.cursor.tick, dir, count)
  if to then
    go(math.min(to, last_line(self, clip)))
  end
end

--- `^`: the start of the first slice: the first sound of the clip.
local function first_slice()
  local self = here()
  local clip = self:clip()
  if not clip then
    return
  end
  local places = slice_ticks(clip, false)
  if not places then
    return paw.notify("the slices of " .. clip.name .. " are being measured", "warn")
  end
  if places[1] then
    go(math.min(places[1], last_line(self, clip)))
  end
end

--- Hold `handle` in the hand: the cursor goes to its edge.
local function hold(handle: Handle)
  local self = here()
  local clip = self:clip()
  if not clip then
    return paw.notify("no clip in this window", "warn")
  end
  local from, to = ticks_of(clip)
  local point = handle == "start" and from or handle == "end" and to or paw.cursor.tick
  if self.hand then
    self.hand.handle, self.hand.point = handle, point
  else
    local ok, group = pcall(api.undo_group_open) as (boolean, integer | string)
    if not ok then
      return paw.notify("the hand cannot hold " .. clip.name .. ": " .. tostring(group), "warn")
    end
    self.hand = {
      handle = handle,
      clip = clip.id,
      point = point,
      group = group as integer,
      start = clip.start,
      length = clip.length,
      offset = clip.offset,
    }
  end
  paw.cursor.set_tick(point)
  paw.notify(
    string.format("holds %s of %s: a motion moves it, <Esc> keeps it, <C-u> puts it back", HELD[handle], clip.name)
  )
  api.ui_redraw()
end

--- What the hand did, in words, for its one undo step.
local function hand_words(hand: Hand, clip: objects.Clip): string
  if hand.handle == "clip" then
    return string.format("moved %s %s → %s", clip.name, paw.time.at_text(hand.start), paw.time.at_text(clip.start))
  elseif hand.handle == "start" then
    return string.format("%s starts at %s", clip.name, paw.time.at_text(clip.start))
  elseif hand.handle == "end" then
    return string.format("%s ends at %s", clip.name, paw.time.at_text(clip.start + clip.length))
  end
  return string.format("slipped the sound of %s by %+.3f s", clip.name, hand.offset - clip.offset)
end

--- Let go: the hand's moves stay as one undo step, which says what it did.
local function let_go()
  local self = here()
  local hand = self.hand
  self.hand = nil
  api.undo_group_close(hand.group)
  local clip = paw.clip(hand.clip)
  local same = clip.start == hand.start and clip.length == hand.length and clip.offset == hand.offset
  paw.notify(same and "grab: nothing changed" or hand_words(hand, clip))
  api.ui_redraw()
end

--- Put back what the hand moved. The hand still holds it.
local function put_back()
  local self = here()
  local hand = self.hand
  api.undo_group_join(hand.group)
  api.clip_set(hand.clip, {start = hand.start, length = hand.length, offset = hand.offset})
  local clip = paw.clip(hand.clip)
  local from, to = ticks_of(clip)
  hand.point = hand.handle == "start" and from or hand.handle == "end" and to or hand.point
  paw.cursor.set_tick(hand.point)
  paw.notify("put " .. clip.name .. " back")
  api.ui_redraw()
end

--- Zoom the time by `factor` about the point: the column of the point
--- stays where it is.
local function zoom_by(factor: number)
  local self = here()
  local clip = self:clip()
  if not (clip and self.zoom) then
    return
  end
  local zoom = math.max(ZOOM_MIN, math.min(ZOOM_MAX, self.zoom * factor))
  if zoom == self.zoom then
    return paw.notify(factor > 1 and "the nearest zoom" or "the farthest zoom", "warn")
  end
  local beat = self:beat()
  local x = axis.new(self.scroll, self.zoom):x_of(beat)
  self.zoom = zoom
  self.scroll = beat - axis.new(0, zoom):beats(x)
  api.ui_redraw()
end

--- Zoom the amplitude: `by` 1 doubles it, -1 halves it, 0 gives back ×1.
local function amp_by(by: integer)
  local self = here()
  local amp = by == 0 and 1 or math.max(1, math.min(AMP_MAX, by > 0 and self.amp * 2 or self.amp // 2))
  if amp == self.amp and by ~= 0 then
    return paw.notify(string.format("the amplitude is at ×%d, the %s", amp, by > 0 and "most" or "least"), "warn")
  end
  self.amp = amp
  paw.notify(string.format("amplitude ×%d", amp))
  api.ui_redraw()
end

--- Split the clip under the cursor at `tick`, when the tick is inside it.
local function split_at(tick: integer)
  paw.cursor.set_tick(tick)
  paw.commands.run("clip.split")
end

--- Change the gain of the range of visual mode by `by` dB: split the clip at
--- the edges of the range, and change the gain of the piece between them.
local function range_gain(self: AudioClip, by: number)
  local from, to = range_of(self)
  local start, finish = ticks_of(self:clip())
  split_at(math.min(to, finish))
  split_at(math.max(from, start))
  self.anchor = nil
  paw.keymap.set_mode("n")
  paw.commands.run("clip.gain.by", {tostring(by)})
end

--- True when the hand holds the clip: an edit waits until it lets go,
--- so that the moves of the hand stay one undo step. Says so.
local function held(): boolean
  local hand = here().hand
  if hand then
    paw.notify("the hand holds " .. paw.clip(hand.clip).name .. ": <Esc> lets go first, <C-u> puts it back", "warn")
  end
  return hand ~= nil
end

--- A key that runs the command `name` with the word `word`, unless the
--- hand holds the clip.
local function free(name: string, word?: string): contracts.KeyFn
  return function()
    if not held() then
      paw.commands.run(name, word and {word} or nil)
    end
  end
end

--- Change the gain of the clip by the count in dB, or of the range
--- of visual mode.
local function gain(sign: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    if held() then
      return
    end
    local self = here()
    local by = sign * (ctx.count or 1)
    if range_of(self) then
      return range_gain(self, by)
    end
    paw.commands.run("clip.gain.by", {tostring(by)})
  end
end

--- Start visual mode at the point, or leave it.
local function visual()
  local self = here()
  if paw.keymap.mode == "x" then
    self.anchor = nil
    return paw.keymap.set_mode("n")
  end
  self.anchor = paw.cursor.tick
  paw.keymap.set_mode("x")
end

--- A motion to the tick that `to` gives, in the view's clip.
local function edge(to: function(clip: objects.Clip): integer): contracts.KeyFn
  return function()
    local self = here()
    local clip = self:clip()
    if clip then
      go(to(clip))
    end
  end
end

--- `0` and `$`: the cursor goes to the start or to the last line of the
--- clip, and the hand holds that edge.
local function edge_or_hold(handle: Handle): contracts.KeyFn
  local move = edge(
    function(clip: objects.Clip): integer
      local from = ticks_of(clip)
      return handle == "start" and from or last_line(here(), clip)
    end
  )
  return function(ctx: contracts.KeyContext)
    if here().hand then
      return hold(handle)
    end
    move(ctx)
  end
end

local map = paw.keymap.set
local motion: paw.keymap.MapOptions = {motion = true, mode = {"n", "x"}}

local function amap(lhs: string, rhs: contracts.KeyFn | string, desc: string, opts?: paw.keymap.MapOptions)
  local o: paw.keymap.MapOptions = {}
  for k, v in pairs((opts or {}) as {string: string | boolean}) do
    (o as {string: string | boolean})[k] = v
  end
  o.view, o.desc = "audioclip", desc
  map(lhs, rhs, o)
end

amap("h", function(ctx: contracts.KeyContext) grid_motion(-1, ctx.count or 1) end, "One line of the grid back", motion)
amap("l", function(ctx: contracts.KeyContext) grid_motion(1, ctx.count or 1) end, "One line of the grid on", motion)
amap(
  "<Left>", function(ctx: contracts.KeyContext) grid_motion(-1, ctx.count or 1) end, "One line of the grid back", motion
)
amap(
  "<Right>", function(ctx: contracts.KeyContext) grid_motion(1, ctx.count or 1) end, "One line of the grid on", motion
)
amap(
  "w",
  function(ctx: contracts.KeyContext) slice_motion(1, false, ctx.count or 1) end,
  "The start of the next slice",
  motion
)
amap(
  "b",
  function(ctx: contracts.KeyContext) slice_motion(-1, false, ctx.count or 1) end,
  "The start of the slice before",
  motion
)
amap(
  "e",
  function(ctx: contracts.KeyContext) slice_motion(1, true, ctx.count or 1) end,
  "The end of the next slice",
  motion
)
amap("^", first_slice, "The start of the first slice: the first sound of the clip", motion)
amap("0", edge_or_hold("start"), "The start of the clip; with the hand, hold the start", motion)
amap("$", edge_or_hold("end"), "The last line of the clip; with the hand, hold the end", motion)
amap("zi", function(ctx: contracts.KeyContext) zoom_by(2 ^ (ctx.count or 1)) end, "Zoom in on the time")
amap("zo", function(ctx: contracts.KeyContext) zoom_by(0.5 ^ (ctx.count or 1)) end, "Zoom out of the time")
amap("z+", function() amp_by(1) end, "Make the wave twice as tall, up to ×64")
amap("z-", function() amp_by(-1) end, "Make the wave half as tall, down to ×1")
amap("z=", function() amp_by(0) end, "The wave at its true height")
amap("+", gain(1), "Raise the gain of the clip 1 dB", {role = "main+", mode = {"n", "x"}})
amap("<C-a>", gain(1), "Raise the gain of the clip 1 dB", {role = "main+", mode = {"n", "x"}})
amap("-", gain(-1), "Lower the gain of the clip 1 dB", {role = "main-", mode = {"n", "x"}})
amap("<C-x>", gain(-1), "Lower the gain of the clip 1 dB", {role = "main-", mode = {"n", "x"}})
amap("S", free("clip.split"), "Split the clip at the point")
amap("v", visual, "Select a range of time from the point: + - change its gain", {mode = {"n", "x"}})
amap("<localleader>fi", free("clip.fade.cursor", "in"), "Fade in from the start to the point")
amap("<localleader>fo", free("clip.fade.cursor", "out"), "Fade out from the point to the end")
amap("i", function() hold("clip") end, "Hold the clip at the point: a motion moves it")
amap(
  "s",
  function()
    if not here().hand then
      return paw.notify("s holds the sound while the hand holds the clip: press i first", "warn")
    end
    hold("sound")
  end,
  "With the hand, hold the sound: a motion slips it in the clip"
)
amap(
  "<Esc>",
  function()
    if here().hand then
      return let_go()
    end
    paw.keymap.escape_hint()
  end,
  "Let go of what the hand holds, as one undo step",
  {cannot_repeat = true}
)
amap(
  "<C-u>",
  function()
    if not here().hand then
      return paw.notify("<C-u> puts back what the hand moved: press i first", "warn")
    end
    put_back()
  end,
  "Put back what the hand moved"
)

paw.ui.keybar.set(
  "audioclip",
  "n",
  {
    {"l", "grid"},
    {"w", "slice"},
    {"zi", "zoom"},
    {"z+", "taller"},
    {"+", "gain"},
    {"S", "split"},
    {"i", "grab"},
    {"zw", "up"},
  }
)

--- What `K` says: the place of the point, the sound in its column, the
--- gain and the fades of the clip.
function view:describe(): contracts.Description
  local self = self as AudioClip
  local clip = self:clip()
  if not clip then
    return nil
  end
  local f = self.frame
  local ax = f and f.axis or axis.new(self.scroll, self.zoom or 1)
  return {
    {text = clip.name, style = "Title"},
    "  at      " .. paw.time.format(timegrid.beat(paw.cursor.tick)),
    "  grid    " .. timegrid.label_of(self:time_grid(), paw.cursor.tick),
    "  " .. facts(self, clip, ax, false),
  }
end

paw.ui.view("audioclip", view)
editor.define(
  "audioclip", {kinds = {"audio"}, placement = "view", view = "audioclip", default = true, title = "Audio clip"}
)

return view
