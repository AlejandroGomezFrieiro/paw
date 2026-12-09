--- The looks of the built-in kinds of clip in the arrange view: a MIDI
--- clip's notes as a small piano roll, an audio clip's waveform, the notes
--- of a block of a subproject in a frame. Each built-in kind is defined
--- here with its `look`, by `paw.kinds.define("clip", ...)`, as an
--- extension defines its own kind: the arrange view draws every clip by
--- `paw.clip_kinds.look`, through one path.
--- Nothing here knows where the view scrolls: each look gets the time
--- axis (paw/axis.tl) and how far into its first cell its clip begins
--- (`phase`), so that what it draws is under the ruler's beats.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local axis = require("paw.axis")
local kinds = require("paw.kinds")
local kernel = require("paw.events.kernel")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type DrawModule = require("paw.draw")
local type Buf = contracts.Buf
local type Clip = types.Clip
local type Axis = axis.Axis
local type Context = contracts.ClipLookContext
local type Look = contracts.ClipLook

local draw = paw.draw

local record M
  places_text: function(nest: integer): string
  picture: function(box: Buf, picture: types.PaintedPicture, ax: Axis)
end

--- Small piano rolls and waveforms drawn inside clips. A waveform is kept
--- until the project changes. A piano roll is kept by what it is drawn
--- from (the stamp of the clip's notes, its length and its loop): an edit
--- elsewhere (a part deleted and put back, a fader) draws it again from
--- what is kept. They are forgotten when there are too many.
local KEEP = 4096

--- A store of values made by a key, emptied when it holds KEEP: `n` is
--- how many it holds.
local record Kept<T>
  values: {string: T}
  n: integer
end

local function kept_store<T>(): Kept<T>
  return {values = {}, n = 0}
end

--- What `kept` holds for `key`, or `make()` kept there.
local function keep<T>(kept: Kept<T>, key: string, make: function(): T): T
  local v = kept.values[key]
  if v == nil then
    v = make()
    if kept.n >= KEEP then
      kept.values, kept.n = {}, 0
    end
    kept.values[key], kept.n = v, kept.n + 1
  end
  return v
end

--- What a clip's preview was drawn from, and what it drew: rows of text,
--- and the runs of a waveform's rows.
local record Preview
  width: integer
  rows: integer
  zoom: number
  phase: number
  scale: number | string
  ascii: boolean
  stamp: integer
  length: number
  loop: boolean
  loop_start: number
  loop_length: number
  out: {string}
  runs: {{DrawModule.WaveRun}}
end

local previews: {integer: Preview} = {}
local waves: Kept<{types.Peak}> = kept_store()
local rolls: Kept<{string}> = kept_store()

paw.on(kernel.changed, function() previews, waves = {}, kept_store() end)

--- ` ×2` after the name of a subproject that the song plays in more
--- places than one; else nothing.
function M.places_text(nest: integer): string
  local n = paw.nest.places(nest)
  return n > 1 and (" " .. draw.g.places .. n) or ""
end

--- A waveform as `n` { min, max, rms } across a box `width` cells wide, in
--- which the clip begins `phase` of a cell into the first cell, kept: for
--- `paw.plot.wave` and its twin in cells. Each point is the sound that
--- starts under it, so that the sound is under the ruler's beat
--- (paw/axis.tl) to the point. `id` names the sound that `of(n, from, to)`
--- gives for the clip's beats `from` to `to`.
local function wave_in(
  id: string,
  of: function(n: integer, from: number, to: number): {types.Peak},
  n: integer,
  width: integer,
  phase: number,
  ax: Axis
): {types.Peak}
  if n < 1 or width < 1 then
    return {}
  end
  local from, to = ax:beats(-phase), ax:beats(width - phase)
  return keep(
    waves, string.format("%s:%d:%.17g:%.17g", id, n, from, to), function(): {types.Peak} return of(n, from, to) end
  )
end

--- An audio clip's waveform across a box, as `wave_in` gives it. Nothing for
--- a missing file.
local function wave_peaks(clip: Clip, n: integer, width: integer, phase: number, ax: Axis): {types.Peak}
  local function of(m: integer, from: number, to: number): {types.Peak}
    local ok, peaks = pcall(api.clip_peaks, clip.id, m, from, to)
    return ok and peaks or {}
  end
  return wave_in(tostring(clip.id), of, n, width, phase, ax)
end

--- Whether a clip's kept preview was drawn from what it would be drawn
--- from now. A waveform does not depend on the `notes`.
local function still_fits(
  kept: Preview, clip: Clip, width: integer, rows: integer, ax: Axis, phase: number, notes: boolean
): boolean
  if not (kept.width == width and kept.rows == rows and kept.zoom == ax.zoom and kept.phase == phase) then
    return false
  end
  if not (kept.scale == paw.opt.wave_scale and kept.ascii == paw.opt.ascii) then
    return false
  end
  if not notes then
    return true
  end
  return kept.stamp == clip.stamp
    and kept.length == clip.length
    and kept.loop == clip.loop
    and kept.loop_start == clip.loop_start
    and kept.loop_length == clip.loop_length
end

--- The rows of a clip's preview: its `notes` as a small piano roll, else
--- its waveform, on the axis `ax`, the clip `phase` of a cell into its
--- first column.
local function preview(
  clip: Clip, width: integer, rows: integer, ax: Axis, phase: number, notes: boolean
): {string}, {{DrawModule.WaveRun}}
  local scale, ascii = paw.opt.wave_scale, paw.opt.ascii
  local kept = previews[clip.id]
  if kept and still_fits(kept, clip, width, rows, ax, phase, notes) then
    return kept.out, kept.runs
  end
  local key = string.format(
    "%d:%d:%d:%.17g:%.17g:%s%s", clip.id, width, rows, ax.zoom, phase, tostring(scale), ascii and "a" or ""
  )
  local out: {string}
  local runs: {{DrawModule.WaveRun}}
  if notes then
    local roll = string.format(
      "%s:%s:%.17g:%s:%.17g:%s",
      key,
      tostring(clip.stamp),
      clip.length,
      tostring(clip.loop),
      clip.loop_start or 0,
      tostring(clip.loop_length)
    )
    out = rolls.values[roll]
    if out == nil then
      out = keep(
        rolls,
        roll,
        function(): {string}
          local sounding = paw.stretch.sounding(clip, api.clip_notes(clip.id)) as {types.Note}
          return draw.miniroll(sounding, width, rows, ax, phase)
        end
      )
    end
  else
    out, runs = draw.waveform(wave_peaks(clip, width * 2, width, phase, ax), rows, true)
  end
  previews[clip.id] = {
    width = width,
    rows = rows,
    zoom = ax.zoom,
    phase = phase,
    scale = scale,
    ascii = ascii,
    stamp = clip.stamp,
    length = clip.length,
    loop = clip.loop,
    loop_start = clip.loop_start,
    loop_length = clip.loop_length,
    out = out,
    runs = runs,
  }
  return out, runs
end

--- A waveform in the rows of `box` under its first: in pixels under the
--- cells where the terminal shows them, else in cells. `peaks(n)` gives it
--- at `n` points across the whole box (`wave_in`). `key` names the
--- picture, so that scrolling moves pieces already made.
local function waveform(box: Buf, key: string, colour: string, peaks: function(n: integer): {types.Peak})
  local cw, height = box.width, box.height
  local body = box:sub(0, 1, cw, height - 1)
  local pictured = body:strip(
    0,
    0,
    cw,
    height - 1,
    {
      key = key,
      under = true,
      draw = function(g: contracts.Painter, px: contracts.StripPixels)
        paw.plot.wave(g, px, {peaks = peaks, color = colour})
      end,
    }
  )
  if not pictured then
    paw.plot.wave_cells(body, {peaks = peaks})
  end
end

--- The colour that the cells draw a body of the colour `colour` in
--- (`paw.draw.hue`'s body): fainter for a clip that is muted or a take that
--- does not play.
local function faded(colour: string, faint: boolean): string
  return draw.mix(require("paw.theme").palette.bg, colour, faint and 0.30 or 0.75)
end

--- The colour of the body of the box of `ctx`, as `faded` gives it.
local function body_colour(ctx: Context): string
  return faded(ctx.color, ctx.faint)
end

--- Rows of text in a body, from its row 1.
local function rows_in(box: Buf, rows: {string})
  for row, text in ipairs(rows) do
    box:text(0, row, text)
  end
end

--- A MIDI clip's notes as a small piano roll.
local function notes_body(box: Buf, ctx: Context)
  if box.height < 2 then
    return
  end
  rows_in(box, (preview(ctx.clip, box.width, box.height - 1, ctx.axis, ctx.phase, true)))
end

--- An audio clip's waveform, the whole clip's.
local function wave_body(box: Buf, ctx: Context)
  local clip = ctx.clip
  local function peaks(n: integer): {types.Peak}
    return wave_peaks(clip, n, box.width, ctx.phase, ctx.axis)
  end
  waveform(box, "arrange:wave:" .. clip.id, body_colour(ctx), peaks)
end

--- A block of a subproject: what it plays, as a small piano roll of the
--- notes of its subproject's parts.
local function nest_body(box: Buf, ctx: Context)
  local cw, height = box.width, box.height
  local key = string.format(
    "%s:%d:%d:%.17g:%.17g", paw.nest.content_key(ctx.clip), cw, height - 1, ctx.axis.zoom, ctx.phase
  )
  local rows = rolls.values[key]
  if rows == nil then
    rows = keep(
      rolls,
      key,
      function(): {string} return draw.miniroll(paw.nest.notes(ctx.clip), cw, height - 1, ctx.axis, ctx.phase) end
    )
  end
  rows_in(box, rows)
end

--- A take's waveform, on its take lane.
local function take_wave_body(box: Buf, ctx: Context)
  if box.height < 2 then
    return
  end
  local clip, take, ax, phase = ctx.clip, ctx.take, ctx.axis, ctx.phase
  local function sound(m: integer, from: number, to: number): {types.Peak}
    return paw.takes.peaks(clip, take, m, from, to)
  end
  local function peaks(n: integer): {types.Peak}
    return wave_in(ctx.content, sound, n, box.width, phase, ax)
  end
  waveform(box, "arrange:take:" .. clip.id .. ":" .. take, body_colour(ctx), peaks)
end

--- The waveform of a box that the painter of the kernel drew, on the
--- cells of `box`, as `wave_body` and `take_wave_body` draw it: in pixels
--- under the cells where the terminal shows them, else in cells.
function M.picture(box: Buf, picture: types.PaintedPicture, ax: Axis)
  local clip, take, width, phase = picture.clip, picture.take, picture.w, picture.phase
  local colour = faded(picture.colour, picture.faint)
  local function peaks(n: integer): {types.Peak}
    if not take then
      return wave_peaks({id = clip} as Clip, n, width, phase, ax)
    end
    local function sound(m: integer, from: number, to: number): {types.Peak}
      return paw.takes.peaks(clip, take, m, from, to)
    end
    return wave_in(string.format("%d:%d", clip, take), sound, n, width, phase, ax)
  end
  local key = take and string.format("arrange:take:%d:%d", clip, take) or "arrange:wave:" .. clip
  waveform(box, key, colour, peaks)
end

--- A take's notes as a small piano roll, on its take lane.
local function take_notes_body(box: Buf, ctx: Context)
  if box.height < 2 then
    return
  end
  local clip, take, ax, phase, rows = ctx.clip, ctx.take, ctx.axis, ctx.phase, box.height - 1
  local key = string.format("%s:%d:%d:%.17g:%.17g", ctx.content, box.width, rows, ax.zoom, phase)
  local out = rolls.values[key]
  if out == nil then
    out = keep(
      rolls,
      key,
      function(): {string}
        local notes = paw.takes.content(clip, take).notes
        return draw.miniroll(paw.stretch.sounding(clip, notes) as {types.Note}, box.width, rows, ax, phase)
      end
    )
  end
  rows_in(box, out)
end

--- The controller moves of a MIDI clip as the `clip` role's `moves`: in
--- each of its columns on the axis, the clip `phase` of a cell into the
--- first, the height (0 to 1) of the controller that moves most often,
--- where the column's middle is, and false before its first move. Kept by
--- the clip's controls, its length, its loop, the zoom and the phase. Nil
--- for a clip without controller moves.
local curves: Kept<{number | boolean}> = kept_store()

--- A controller move as `paw.stretch.sounding` takes a note: it reads a
--- length, and a move has none. `height` is its value from 0 to 1.
local record Move
  start: number
  length: number
  height: number
end

local function moves(clip: Clip, ax: Axis, phase: number): {number | boolean}
  if (clip.control_count or 0) == 0 then
    return nil
  end
  local key = string.format(
    "%d:%s:%.17g:%s:%.17g:%.17g:%.17g:%.17g",
    clip.id,
    tostring(clip.control_stamp),
    clip.length,
    tostring(clip.loop),
    clip.loop_start or 0,
    clip.loop_length or 0,
    ax.zoom,
    phase
  )
  return keep(
    curves,
    key,
    function(): {number | boolean}
      local by: {string: {Move}} = {}
      local most: string
      for _, c in ipairs(api.clip_controls(clip.id)) do
        if c.type ~= "program" then
          local name = c.type .. ":" .. tostring(c.number or c.index or 0) .. ":" .. tostring(c.key)
          local list = by[name] or {}
          by[name] = list
          list[#list + 1] = {start = c.start, length = 0, height = c.type == "bend" and (c.value + 1) / 2 or c.value}
          if not most or #list > #by[most] then
            most = name
          end
        end
      end
      local list = most and paw.stretch.sounding(clip, by[most]) as {Move} or {}
      table.sort(list, function(a: Move, b: Move): boolean return a.start < b.start end)
      local out: {number | boolean} = {}
      local after = 1
      local height: number | boolean = false
      for x = 0, math.max(1, axis.cell(phase + ax:cells(clip.length))) - 1 do
        local middle = ax:beats(x + 0.5 - phase)
        while list[after] and list[after].start <= middle do
          height = list[after].height
          after = after + 1
        end
        out[x + 1] = height
      end
      return out
    end
  )
end

--- What every look gives on a take lane: the take's notes, when the view
--- knows what the take plays.
local function take_look(ctx: Context, body: function(box: Buf, ctx: Context)): Look
  if not ctx.content then
    return {}
  end
  return {body = body}
end

--- The look of a MIDI clip: its notes, and the moves of its busiest
--- controller.
local function midi_look(_: contracts.ClipHandle, ctx: Context): Look
  local clip = ctx.clip
  if ctx.take then
    return take_look(ctx, take_notes_body)
  end
  if ctx.overview then
    if clip.note_count == 0 then
      return {}
    end
    return {line = (preview(clip, ctx.width, 1, ctx.axis, ctx.phase, true))[1]}
  end
  return {body = clip.note_count > 0 and notes_body or nil, moves = moves(clip, ctx.axis, ctx.phase)}
end

--- The look of an audio clip: its waveform.
local function audio_look(_: contracts.ClipHandle, ctx: Context): Look
  if ctx.take then
    return take_look(ctx, take_wave_body)
  end
  if ctx.overview then
    return {line = (preview(ctx.clip, ctx.width, 1, ctx.axis, ctx.phase, false))[1]}
  end
  return {body = wave_body}
end

--- The look of a block of a subproject: in a frame, its name after `⧉`
--- (after `⧉` and the letter of its kind for a kind of subproject:
--- `⧉D Groove`), with ` ×2` when the song plays it in two places, and
--- the notes that it plays.
local function nest_look(_: contracts.ClipHandle, ctx: Context): Look
  if ctx.take then
    return take_look(ctx, take_notes_body)
  end
  if ctx.overview then
    return {}
  end
  local clip = ctx.clip
  local letter = paw.nest.letter(clip.nest)
  local mark = letter and (draw.g.nest:gsub("%s+$", "") .. letter .. " ") or draw.g.nest
  return {label = mark .. ctx.label .. M.places_text(clip.nest), frame = true, body = nest_body}
end

--- The look of a curve clip: its name alone, and the notes of a take on
--- a take lane.
local function curve_look(_: contracts.ClipHandle, ctx: Context): Look
  if ctx.take then
    return take_look(ctx, take_notes_body)
  end
  return {}
end

--- The built-in kinds, each with its look. They keep no data of their
--- own: the kernel keeps their content.
local BUILT_IN: {string: contracts.ClipKind<boolean>} = {
  midi = {look = midi_look, keep_look = true},
  audio = {look = audio_look, wave = true},
  nest = {look = nest_look},
  curve = {look = curve_look},
}
for _, name in ipairs({"midi", "audio", "nest", "curve"}) do
  kinds.define("clip", name, BUILT_IN[name])
end

return M
