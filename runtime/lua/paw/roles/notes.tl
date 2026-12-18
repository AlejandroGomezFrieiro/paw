-- The roles of views that show notes on a plane of beats and pitches (the
-- piano roll, paw/views/pianoroll.tl): notes, the keyboard beside them,
-- the playhead and scroll bars, each drawn in cells as the terminal always
-- drew it and painted by a window as what it is, where it is between cells
-- (crates/paw-gui/src/roles.rs).
local api = require("paw.api")
local util = require("paw.util")
local options = require("paw.options")
local roles = require("paw.roles")
local axis = require("paw.axis")
local type contracts = require("paw.contracts")

local type Buf = contracts.Buf
local draw = paw.draw
local role = roles.define

--- A note: a bar of `style` (the terminal's) with a mark at its start and,
--- when it is four cells or longer, its `label` (its name, or the
--- articulation it carries). A window paints it in `color` (its part's),
--- fainter the softer its `velocity`, lit when `selected`, outlined when
--- the keyboard's cursor is on it (`cursor`); `pending` for a note being
--- drawn in insert mode, not yet written; `ghost` for where a drag will
--- put one, which a terminal draws without the mark. `bend` is the note's
--- own pitch bend at its end, in semitones, from `bend_at` (0 to 1) of its
--- length: a terminal ends the note with an arrow up or down, a window
--- draws the line the pitch takes. A note on rows taller than one (the
--- piano roll's vertical zoom) fills them, its mark on the first. A note
--- that starts in the second half of its first cell (`late`) has a half
--- block as its mark, so that a start off the grid shows. A note that the
--- modifier stack of its clip drops (`dropped`) ends with a cross.
role(
  "note",
  {
    props = {
      label = "string",
      style = "highlight group",
      color = "#rrggbb",
      velocity = "number 0..127",
      selected = "boolean",
      cursor = "boolean",
      pending = "boolean",
      ghost = "boolean",
      bend = "semitones",
      bend_at = "number 0..1",
      late = "boolean",
      dropped = "boolean",
    },
    cells = function(buf: Buf, p: contracts.NoteMark)
      local w = buf.width
      buf:fill(0, 0, w, math.max(1, buf.height), " ", p.style)
      if p.ghost then
        if w >= 4 and p.label then
          buf:text(1, 0, util.cut(p.label, w - 1), p.style)
        end
        return
      end
      buf:text(0, 0, p.late and draw.g.late_start or draw.g.clip_start)
      local bent = p.bend and p.bend ~= 0 and w >= 2
      local marked = bent or p.dropped
      if w >= 4 and p.label then
        buf:text(1, 0, util.cut(p.label, w - (marked and 2 or 1)))
      end
      if bent then
        local up = p.bend > 0
        buf:text(w - 1, 0, options.opt.ascii and (up and "/" or "\\") or (up and "↗" or "↘"))
      end
      if p.dropped then
        buf:text(w - 1, 0, options.opt.ascii and "x" or "✕")
      end
    end,
  } as contracts.Role<contracts.NoteMark>
)

--- One row of the keyboard: the key of `pitch`, its name and its label
--- on the first row of the key, a dot when it sounds.
local function key_row(
  buf: Buf,
  p: contracts.KeyboardMark,
  row: integer,
  pitch: integer,
  names: {integer: string},
  labels: {integer: {integer | string}},
  sounds: {integer: boolean}
)
  local w, per = buf.width, math.max(1, p.per or 1)
  -- A key's names and marks on its first row, the line between E and
  -- F (B and C) under its last.
  local first, last = row % per == 0, row % per == per - 1
  draw.piano_key(buf, row, pitch, pitch == p.cursor, w, names[pitch], {label = first, line = last})
  local look = labels[pitch]
  if first and look and pitch ~= p.cursor then
    buf:text(0, row, util.fit(look[2], w - 1) .. " ", (look[3] or "PianoWhite") as string)
  end
  if first and sounds[pitch] then
    buf:text(w - 1, row, "•", "PianoCursor")
  end
end

--- The keyboard down the left of a roll, `per` rows a pitch (1 when not
--- given) from `top` down:
--- white and black keys, the C of each octave named, the row of the
--- keyboard's cursor (`cursor`) lit and named, `names` (`{ pitch, name }`
--- each: what the instrument calls a key) and `labels` (`{ pitch, label,
--- style }`: what a module says of a row) written on them, a dot on the
--- keys `sounding` at the cursor. With `rows` (`{ pitch, count }` each,
--- from the top), the rows that show when some are folded: a row of
--- `count` above 1 is a gap row of that many hidden pitches.
role(
  "keyboard",
  {
    props = {
      top = "pitch of the first row",
      rows = "list of { pitch, count }",
      per = "rows of a pitch",
      cursor = "pitch",
      names = "list of { pitch, name }",
      labels = "list of { pitch, label, style }",
      sounding = "list of pitches",
    },
    cells = function(buf: Buf, p: contracts.KeyboardMark)
      local names: {integer: string} = {}
      local labels: {integer: {integer | string}} = {}
      local sounds: {integer: boolean} = {}
      for _, n in ipairs(p.names or {}) do
        names[n[1] as integer] = n[2] as string
      end
      for _, l in ipairs(p.labels or {}) do
        labels[l[1] as integer] = l
      end
      for _, pitch in ipairs(p.sounding or {}) do
        sounds[pitch] = true
      end
      local w, per = buf.width, math.max(1, p.per or 1)
      for row = 0, buf.height - 1 do
        local entry = p.rows and p.rows[math.floor(row / per) + 1]
        local pitch = entry and entry[1] or p.top - math.floor(row / per)
        if pitch < 0 or (p.rows and not entry) then
          break
        end
        if entry and entry[2] > 1 then
          buf:fill(0, row, w, 1, " ", "PianoBlack")
          buf:text(0, row, draw.g.gap .. entry[2], "PianoC")
        else
          key_row(buf, p, row, pitch, names, labels, sounds)
        end
      end
    end,
  } as contracts.Role<contracts.KeyboardMark>
)

--- The column of `buf` that the playhead `p` is in, or nil when it is
--- not shown: the cell that holds the beat (paw/axis.tl), after the
--- folds of the view (`jumps`).
local function playhead_column(buf: Buf, p: contracts.PlayheadMark): integer
  local at = p.at
  if p.jumps and #p.jumps > 0 then
    at = api.fold_view(p.jumps, p.at)
  end
  local x = axis.cell((at - p.from) * p.per)
  if x < 0 or x >= buf.width or p.at < p.lo or p.at > p.hi then
    return nil
  end
  return x
end

--- The playhead over a stretch of time (a roll's ruler and grid): a line
--- in the cell that holds the song's beat `at`, with a cap on the
--- first row, where the stretch (`from`, the song's beat at its left edge,
--- `per` columns a beat) shows it, between `lo` and `hi`. Bound to
--- `position`, a window moves it with `scene.live`, with no new scene.
--- With `spans` (`{ y, h, style, glyph }` each, rows of the rectangle),
--- a terminal draws the line only there, in each one's style (`glyph`
--- false keeps the character under it), and a window draws it whole.
--- `spans_at(x)`, a function, gives the spans at another column `x`: a
--- terminal moves the playhead by itself as the song plays. With `jumps`
--- (`{ from, to, width }` each, in order: the time folds of the view, each
--- drawn `width` beats wide), `from` is a place in the view's beats, and
--- the playhead waits on a fold's column while the song plays through it.
--- `cap` false places the cap with the spans, for a view whose ruler has
--- a label at the playhead's column (paw/views/arrange.tl). `recording`
--- draws each piece in its red form (`paw.draw.playhead_style`).
role(
  "playhead",
  {
    props = {
      at = "beat",
      from = "beat at the left edge",
      per = "columns a beat",
      lo = "beat",
      hi = "beat",
      spans = "list",
      jumps = "list",
      cap = "boolean",
      recording = "boolean",
    },
    bound = {"at"},
    cells = function(buf: Buf, p: contracts.PlayheadMark)
      local g = draw.g
      local x = playhead_column(buf, p)
      if not x then
        return
      end
      local spans = p.spans_at and p.spans_at(x) or p.spans
      local style_of = draw.playhead_style
      if spans then
        for _, s in ipairs(spans) do
          local glyph: string = nil
          if s[4] ~= false then
            glyph = (s[4] or g.playhead) as string
          end
          buf:fill(x, s[1], 1, s[2], glyph, style_of(s[3], p.recording))
        end
      else
        buf:fill(x, 1, 1, buf.height - 1, g.playhead, style_of("Playhead", p.recording))
      end
      if p.cap ~= false then
        local cap, style = draw.playhead_cap(p.recording)
        buf:text(x, 0, cap, style)
      end
    end,
    stamp = function(buf: Buf, p: contracts.PlayheadMark): string return tostring(playhead_column(buf, p)) end,
  } as contracts.Role<contracts.PlayheadMark>
)

--- A scroll bar along a side of what scrolls: `axis` "x" (along the
--- bottom) or "y" (down the right), its thumb over `from` to `from + span`
--- of `total`. A thin bar of eighth blocks in cells.
role(
  "scrollbar",
  {
    props = {axis = "x | y", from = "number", span = "number", total = "number"},
    cells = function(buf: Buf, p: contracts.ScrollbarMark)
      local long = p.axis == "x" and buf.width or buf.height
      local total = math.max(p.total or 1, p.span or 1, 1e-9)
      local n = math.max(1, math.floor((p.span or total) / total * long + 0.5))
      local a = util.clamp(math.floor((p.from or 0) / total * long + 0.5), 0, math.max(0, long - n))
      if p.axis == "x" then
        buf:fill(a, 0, n, 1, options.opt.ascii and "_" or "▁", "ScrollThumb")
      else
        buf:fill(0, a, 1, n, options.opt.ascii and "|" or "▕", "ScrollThumb")
      end
    end,
  } as contracts.Role<contracts.ScrollbarMark>
)
