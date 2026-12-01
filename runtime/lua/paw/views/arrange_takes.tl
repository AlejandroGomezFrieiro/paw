local api = require("paw.api")
local axis = require("paw.axis")
local part_draw = require("paw.views.arrange_part")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type roles = require("paw.roles.arrange")
local type RolesModule = require("paw.roles")
local type DrawModule = require("paw.draw")
local type Buf = contracts.Buf
local type Axis = axis.Axis

local draw = paw.draw
local util = paw.util

--- The stretch `{ from, to }` of columns that a thing takes.
local type Span = {integer, integer}

--- One part of a clip that the view shows (cut at the time folds and at
--- the scope's edges): the clip, which piece it is (`k`), where the clip
--- would start were the stretch of the view even (`v`), the beats where
--- it is cut (`from`, `to`) and the columns it takes (`x0`, `x1`).
local record Piece
  clip: types.Clip
  k: integer
  v: number
  from: number
  to: number
  x0: integer
  x1: integer
end

--- A take lane dragged across with the pointer: from column `x0` to `x1`
--- of the view.
local record Dragged
  id: integer
  take: integer
  x0: number
  x1: number
end

--- What the view gives to draw the row of take `take` of part `id`, `h`
--- lines from line `y`. `pieces` cuts clips as the part's row cuts them.
--- `cursor_beat` is where the edit cursor is, when it is on this part.
local record Input
  headers: Buf
  timeline: Buf
  plane: RolesModule.Plane
  axis: Axis
  id: integer
  index: integer
  take: integer
  y: integer
  h: integer
  lines: {roles.BeatLine}
  beats: boolean
  pieces: function(clips: {types.Clip}): {Piece}
  dragged: Dragged
  cursor_beat: number
end

local record M
  type Span = Span
  type Piece = Piece
  type Dragged = Dragged
  type Input = Input
  head_lines: function(
    take: integer, plays: integer, of: integer, head: boolean, width: integer, rows: integer
  ): {string}
  draw: function(input: Input): {Span}, {Span}
end

--- The text of the head of a take lane, one entry for each line it has:
--- the take, with the play mark in place of the arrow when it is the take
--- that plays under the cursor, and then how many of the `of` pieces that
--- have this take play it, in the longest of "1 of 3 pieces", "1 of 3" and
--- "1/3" that fits in `width` columns.
function M.head_lines(
  take: integer, plays: integer, of: integer, head: boolean, width: integer, rows: integer
): {string}
  local room = math.max(1, width - 3)
  local lines: {string} = {util.fit((head and draw.g.play or "↳") .. " take " .. take, room)}
  if rows > 1 then
    local count = plays .. " of " .. of
    for _, text in ipairs({count .. (of == 1 and " piece" or " pieces"), count, plays .. "/" .. of}) do
      lines[2] = text
      if api.str_width(text) <= room then
        break
      end
    end
    lines[2] = util.fit(lines[2], room)
  end
  return lines
end

--- The clips of the part in view that have take `take`.
local function clips_with(input: Input): {types.Clip}
  local ax = input.axis
  local tw = input.timeline.width
  local clips: {types.Clip} = {}
  for _, clip in ipairs(api.clip_list(input.id, ax.scroll - ax:beats(1), ax:beat_of(tw) + ax:beats(1))) do
    local takes = paw.takes.of(clip)
    if takes and takes.list[input.take] then
      clips[#clips + 1] = clip
    end
  end
  return clips
end

--- How many of `clips` play take `k`, and whether the clip at `beat` does.
local function plays_of(clips: {types.Clip}, k: integer, beat: number): integer, boolean
  local plays, under = 0, false
  for _, clip in ipairs(clips) do
    local takes = paw.takes.of(clip)
    if takes.active == k then
      plays = plays + 1
      if beat and beat >= clip.start and beat < clip.start + clip.length then
        under = true
      end
    end
  end
  return plays, under
end

--- The head of the lane: its ground, its stripe, its take and its count.
local function draw_head(input: Input, clips: {types.Clip}, hue: DrawModule.Hue)
  local headers, y, h = input.headers, input.y, input.h
  headers:fill(0, y, headers.width, h, " ", "PartHeader")
  for line = y, y + h - 1 do
    headers:text(0, line, "▏", hue.fg)
  end
  local plays, head = plays_of(clips, input.take, input.cursor_beat)
  local lines = M.head_lines(input.take, plays, #clips, head, headers.width, h)
  for i, text in ipairs(lines) do
    headers:text(2, y + i - 1, text, "PartInfo")
  end
end

--- One take lane: take `input.take` of every clip of the part that has
--- that many, over the clip's own stretch of time, lit where it is the one
--- that plays and faint where it is not: its name on the first row, and
--- its waveform or its notes on the rows under it. The head says the take
--- and how many pieces play it. To look at: comping here is `:take 2` over
--- a selection, or a drag across the lane, with the mouse in the terminal
--- or the window. Returns the columns its names take, for the playhead to
--- keep their letters, and the columns its clips take, for the playhead to
--- keep what their bodies show.
function M.draw(input: Input): {Span}, {Span}
  local y, k, h = input.y, input.take, input.h
  local ax = input.axis
  local hw, tw = input.headers.width, input.timeline.width
  local part = api.part_get(input.id)
  local hue = draw.part_hue(part, input.index)
  local colour = draw.part_colour(part, input.index)
  local names, covered: {Span}, {Span} = {}, {}
  local clips = clips_with(input)
  draw_head(input, clips, hue)
  local ground: roles.BeatsProps = {
    from = ax.left,
    per = ax.zoom,
    style = "TakeLane",
    tone = "take",
    lines = input.lines,
    beats = input.beats or nil,
  }
  input.plane:mark("beats", ax.left, y, ax:beats(tw), h, ground)
  for _, s in ipairs(input.pieces(clips)) do
    local clip = s.clip
    local takes = paw.takes.of(clip)
    local entry = takes.list[k]
    local x0, x1 = s.x0, s.x1
    local on = takes.active == k
    local label = (on and (draw.g.play .. " ") or "") .. (entry.name or ("take " .. k))
    local cut_in, cut_out = part_draw.cuts(clip, s.from, s.to)
    local row_of = paw.frontend.take_rows(clip)
    local props: roles.ClipProps = {
      key = "take:" .. clip.id .. ":" .. k .. (s.k > 1 and (":" .. s.k) or ""),
      id = clip.id,
      take = k,
      active = on or nil,
      name = entry.name,
      label = label,
      color = colour,
      midi = not part_draw.waves(clip),
      length = clip.length,
      per = ax.zoom,
      phase = ax:phase_at(s.v),
      cut_in = cut_in,
      cut_out = cut_out,
      content = row_of and row_of[k] and row_of[k].key,
      title_style = on and hue.title or "TakeLaneName",
      body_style = on and hue.body or "TakeLane",
    }
    part_draw.take_body(props, clip, k, props.content, colour, on, ax)
    input.plane:mark("clip", s.v, y, clip.length, h, props)
    local at = x1 - x0 > 2 and 1 or 0
    names[#names + 1] = {x0 + at, math.min(x1, x0 + at + api.str_width(label))}
    covered[#covered + 1] = {x0, x1}
  end
  local comp = input.dragged
  if comp and comp.id == input.id and comp.take == k then
    local x0 = math.floor(math.min(comp.x0, comp.x1)) - hw
    local x1 = math.floor(math.max(comp.x0, comp.x1)) - hw
    input.timeline:fill(math.max(0, x0), y, math.max(0, x1 - math.max(0, x0) + 1), h, nil, "Visual")
  end
  return names, covered
end

return M
