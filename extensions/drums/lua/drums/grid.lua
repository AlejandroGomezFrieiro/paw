-- The drum grid: a clip of a drum part shown through its drum map, one row
-- per piece with its name, one column per step, each hit drawn as tall as
-- it is hard. It is a piano roll whose rows are the pieces of the kit, and
-- takes the same grammar: motions, counts, operators, text objects, visual
-- mode, registers and `.`.
--
-- One view for every frontend: the terminal draws it in cells, a window the
-- same layout in its own font, with the toolbar's buttons as buttons. Steps
-- and hits are roles (`step`, `hit`) and every part a hit region, so the
-- pointer does the same in both (see `view.gestures`):
--
--   toolbar   play the clip round and round, or stop; the step (straight and
--             triplet); the clip's length in bars
--   ruler     a click moves the playhead there
--   names     a click chooses the row and plays the piece
--   steps     a click puts a hit in, or takes it out (the right button takes
--             it out); a drag along the row paints hits, or from a hit erases
--             them, as one edit
--   velocity  how hard each hit of the cursor's row is: click or drag
local api = paw.api
local util = paw.util
local drums = require("drums")
local E = require("drums.edit")
local cells_of = require("drums.cells").of

local CW = 3 -- columns a step takes: a separator, then the hit
local LANE = 2 -- the velocity lane's rows, under the pieces
local EPS = 1e-6

local view = {
  clip_id = nil,
  row = 1, -- cursor row, a place in `rows()`
  tick = 0, -- cursor, a tick of the song: the start of a cell, or the end of the clip
  step = nil, -- beats a column is; paw.opt.drums_step until changed
  first = 1, -- the row at the top of the screen
  scroll = 0, -- the cell at the left edge
  drag = nil, -- what a drag of the pointer is about to do
  title = "Drum grid",
}

--- Where play starts from this view: the cursor, as a beat of the song.
function view:play_beat()
  if self:clip() then return paw.timegrid.beat(self.tick) end
end

function view:clip()
  if self.clip_id and pcall(api.clip_get, self.clip_id) then return paw.clip(self.clip_id) end
  self.clip_id = nil
end

function view:part_id()
  local clip = self:clip()
  return clip and api.clip_get(clip.id).part
end

--- The rows the open clip is shown with.
function view:rows()
  local clip = self:clip()
  if not clip then return {} end
  return drums.rows(self:part_id(), clip)
end

function view:step_size() return self.step or paw.opt.drums_step end

--- The cells of the open clip on the song's grid of the step (`drums.cells`).
function view:cells()
  local clip = self:clip()
  if clip then return cells_of(clip.start, clip.length, self:step_size()) end
end

--- The cursor as a beat of the clip.
function view:beat()
  local clip = self:clip()
  return clip and paw.timegrid.beat(self.tick - paw.timegrid.tick(clip.start)) or 0
end

--- The piece under the cursor: `{ note, name }`.
function view:piece() return self:rows()[self.row] end

--- Open a clip of a drum part in the grid, with the cursor on its first hit.
function view:edit(clip)
  if type(clip) == "number" then clip = paw.clip(clip) end
  if clip.kind ~= "midi" then return paw.notify("only MIDI clips open in the drum grid", "warn") end
  self.clip_id, self.scroll, self.first, self.drag = clip.id, 0, 1, nil
  self.row, self.tick = 1, paw.timegrid.tick(clip.start)
  local rows = drums.rows(clip:get().part, clip)
  local first = clip:notes()[1]
  if first then
    local cells = self:cells()
    for i, row in ipairs(rows) do
      if row.note == first.pitch then
        self.row, self.tick = i, cells:start(cells:at(first.start))
      end
    end
  end
  paw.ui.edit("drums")
end

--- How a hit of some velocity is drawn: a bar as tall as it is hard.
function view.glyph(velocity) return paw.draw.g.eighths[util.clamp(math.ceil(velocity / 127 * 8), 1, 8)] end

-- A step of a row, `CW` cells: its line on the left (`line`, "bar" or
-- "beat"), its shade (`dark` every other beat, so that a bar reads at a
-- glance), and a dot where a hit could go.
paw.ui.role("step", {
  props = { line = "bar | beat", dark = "boolean" },
  cells = function(buf, p)
    local g = paw.draw.g
    buf:fill(0, 0, buf.width, 1, " ", p.dark and "RollRowBlack" or "RollRow")
    if p.line == "bar" then
      buf:text(0, 0, g.bar, "RollBar")
    elseif p.line == "beat" then
      buf:text(0, 0, g.beat, "RollBeat")
    end
    buf:text(1, 0, g.dot, "Faint")
  end,
})

-- A step with a hit: a step whose dot is a bar as tall as the hit is hard
-- (`velocity`), in the part's colour (`style`; `color` for a window), with
-- a dot after it when it starts after the start of its cell (`off`).
paw.ui.role("hit", {
  props = {
    velocity = "number 1..127",
    off = "boolean",
    line = "bar | beat",
    dark = "boolean",
    style = "highlight group",
    color = "#rrggbb",
  },
  cells = function(buf, p)
    local g = paw.draw.g
    buf:fill(0, 0, buf.width, 1, " ", p.dark and "RollRowBlack" or "RollRow")
    if p.line == "bar" then
      buf:text(0, 0, g.bar, "RollBar")
    elseif p.line == "beat" then
      buf:text(0, 0, g.beat, "RollBeat")
    end
    local glyph = view.glyph(p.velocity)
    buf:text(1, 0, glyph .. (p.off and g.dot or glyph), p.style)
  end,
})

--- The toolbar: play or stop, the steps, the clip's length.
local function toolbar(buf, y, clip, step)
  local x = 1
  local function button(text, on, action)
    local w = api.str_width(text) + 2
    if x + w > buf.width then return end
    buf:mark(
      "button",
      x,
      y,
      w,
      1,
      { text = " " .. text .. " ", on = on, style = "PartInfo", on_style = "TitleBarFocus", hit = action }
    )
    x = x + w + 1
  end
  local playing = api.transport_get().playing
  button(playing and "■ stop" or "▶ play", playing, { kind = "tool", play = true })
  x = x + 1
  for _, s in ipairs({
    { 1, "1/4" },
    { 1 / 2, "1/8" },
    { 1 / 4, "1/16" },
    { 1 / 8, "1/32" },
    { 1 / 3, "1/8T" },
    { 1 / 6, "1/16T" },
  }) do
    button(s[2], math.abs(step - s[1]) < EPS, { kind = "tool", step = s[1] })
  end
  x = x + 1
  local bars = clip.length / paw.time.bar()
  button("−", false, { kind = "tool", bars = -1 })
  local said = string.format(bars % 1 < EPS and "%d bar%s" or "%.2f bars", bars, bars == 1 and "" or "s")
  if x + #said <= buf.width then
    buf:mark("label", x, y, api.str_width(said), 1, { text = said, style = "PartInfo", tone = "text" })
    x = x + api.str_width(said) + 1
  end
  button("+", false, { kind = "tool", bars = 1 })
end

function view:render(buf, ctx)
  local w, h = buf.width, buf.height
  local clip = self:clip()
  local g = paw.draw.g
  buf:fill(0, 0, w, h, " ", "Normal")
  if not clip then
    paw.ui.titlebar(buf, { name = "Drum grid", focused = ctx.focused })
    buf:text(2, 2, "No clip open. Put the cursor on a clip of a drum part and press", "Empty")
    buf:text(67, 2, "<CR>", "EmptyKey")
    buf:text(2, 4, ":drums.part", "EmptyKey")
    buf:text(15, 4, "makes a drum part;", "Empty")
    buf:text(35, 4, ":drums.map", "EmptyKey")
    buf:text(46, 4, "makes any part one.", "Empty")
    return
  end
  local c = clip:get()
  local part = api.part_get(c.part)
  local hue = paw.draw.part_hue(part)
  local colour = paw.draw.part_colour(part)
  local rows = self:rows()
  local step = self:step_size()
  local info = drums.info(c.part)
  self.row = util.clamp(self.row, 1, math.max(1, #rows))

  -- The names on the left: as wide as the longest, within reason.
  local namew = 6
  for _, row in ipairs(rows) do
    namew = math.max(namew, api.str_width(row.name) + 2)
  end
  namew = math.min(namew, 16)
  -- Under the title the toolbar, then the ruler; under the pieces the
  -- velocity lane. The toolbar and the lane are there when every piece has
  -- a row besides, or the grid is tall enough to give them one anyway.
  local tools = (h - 3 >= #rows or h >= 24) and 1 or 0
  local head = 2 + tools
  local lane = (h - head - LANE >= #rows or h >= 30) and LANE or 0
  local body = h - head - lane
  local cells = math.max(1, math.floor((w - namew) / CW))
  local grid = self:cells()
  local total = math.max(1, grid:count())

  -- Keep the cursor on screen.
  local cur = grid:place(self.tick)
  self.tick = grid:start(cur)
  if cur < self.scroll then self.scroll = cur end
  if cur >= self.scroll + cells then self.scroll = cur - cells + 1 end
  self.scroll = math.max(0, self.scroll)
  if self.row < self.first then self.first = self.row end
  if self.row >= self.first + body then self.first = self.row - body + 1 end
  self.first = math.max(1, self.first)
  self.geometry = { namew = namew, cells = cells, body = body, lane = lane, head = head }

  -- Title: the clip in its part's colour, the piece and place under the cursor, the step.
  local piece = rows[self.row]
  local under = piece and E.hit(clip, piece.note, grid:span(cur))
  local status = string.format(
    "step %s  vel %d%s  %s",
    E.step_label(step),
    under and under.velocity or paw.opt.drums_velocity,
    under and "" or " new",
    info and info.map or ""
  )
  paw.ui.titlebar(buf, {
    pill = { c.name, hue.pill },
    name = part.name,
    focused = ctx.focused,
    context = string.format("%s  %s", piece and piece.name or "-", paw.time.format(paw.timegrid.beat(self.tick))),
    right = status,
  })
  if tools > 0 then toolbar(buf, 1, clip, step) end

  -- The ruler: bars as the project counts them, beats between as ticks, as in the roll.
  local ry = head - 1
  buf:fill(0, ry, w, 1, " ", "Ruler")
  buf:hit(
    namew,
    ry,
    math.min(cells, total - self.scroll) * CW,
    1,
    { kind = "ruler", hint = "click to move the playhead here" }
  )
  for i = 0, cells - 1 do
    local cell = self.scroll + i
    if cell >= total then break end
    local cx = namew + i * CW
    local line = grid:line(cell)
    if line == "bar" then
      buf:text(cx, ry, tostring(paw.time.bar_of(paw.timegrid.beat(grid:start(cell)))), "RulerBar")
    elseif line == "beat" then
      buf:text(cx, ry, g.tick, "RulerTick")
    end
  end

  -- The rows: name, then a cell per step. A drag of the pointer shows what
  -- it is about to do before it is done.
  local hits = E.hits(clip, grid, self.scroll, math.min(total, self.scroll + cells))
  local chosen = ctx.focused and paw.selection.get()
  local selection = chosen and {}
  if chosen then
    for i, m in ipairs(chosen.members) do
      selection[i] = m.region
    end
  end
  local drag = self.drag
  for r = 0, body - 1 do
    local index = self.first + r
    local row = rows[index]
    local y = head + r
    if not row then break end
    local on_row = index == self.row
    buf:fill(0, y, namew, 1, " ", on_row and "PartHeaderSel" or "PartHeader")
    buf:text(1, y, row.name, row.extra and "Faint" or on_row and hue.fg or nil)
    buf:hit(0, y, namew, 1, { kind = "name", row = index, hint = row.name .. ": click to hear it" })
    for i = 0, cells - 1 do
      local cell = self.scroll + i
      local cx = namew + i * CW
      if cell >= total then
        buf:fill(cx, y, w - cx, 1, " ", "RollOutside")
        break
      end
      local pos = grid:beat(grid:start(cell))
      local line = grid:line(cell)
      local dark = math.floor(grid:start(cell) / paw.timegrid.TPQ) % 2 == 1
      local hit = hits[row.note] and hits[row.note][cell]
      local velocity, off = hit and hit.velocity, hit and hit.off
      if drag and drag.row == index and drag.cells and drag.cells[cell] ~= nil then
        velocity, off = drag.cells[cell] and paw.opt.drums_velocity or nil, false
      end
      local action = { kind = "cell", row = index, cell = cell }
      if velocity then
        buf:mark(
          "hit",
          cx,
          y,
          CW,
          1,
          { velocity = velocity, off = off, line = line, dark = dark, style = hue.fg, color = colour, hit = action }
        )
      else
        buf:mark("step", cx, y, CW, 1, { line = line, dark = dark, hit = action })
      end
      for _, region in ipairs(selection or {}) do
        local in_time = region.kind == "line" or (pos >= region.c0 - EPS and pos < region.c1 - EPS)
        local in_rows = region.kind == "char" or (index >= region.r0 and index <= region.r1)
        if in_time and in_rows then buf:fill(cx + 1, y, CW - 1, 1, nil, "Visual") end
      end
      if on_row and cell == cur and not selection then
        buf:fill(cx + 1, y, CW - 1, 1, nil, velocity and "NoteCursor" or "RollCursor")
      end
    end
  end

  if lane > 0 then
    local first = math.min(self.scroll, total)
    local last = math.min(total, self.scroll + cells)
    local under_place
    for place, n in ipairs(clip:notes()) do
      if piece and n.pitch == piece.note and grid:at(n.start) == cur then under_place = place end
    end
    local portion =
      { id = clip.id, clip = clip, offset = 0, start = c.start, length = c.length, part = c.part, name = c.name }
    paw.editor.lanes.paint(buf, {
      placed = { { index = 1, lane = { kind = "velocity" }, top = 0, rows = lane } },
      top = h - lane,
      names = namew + 1,
      focus = 0,
      focused = false,
      shared = {
        clip = clip,
        info = c,
        portions = { portion },
        x = function(beat) return (grid:at(beat) - self.scroll) * CW end,
        from = grid:beat(grid:start(first)),
        to = grid:beat(grid:start(last)),
        width = (last - first) * CW,
        cursor = self:beat(),
        under_place = under_place,
        under_portion = under_place and portion or nil,
        hue = hue,
        lines = {},
        pitch = piece and piece.note or -1,
      },
    })
    if drag and drag.values then
      local strip = buf:sub(namew + 1, h - lane, w, lane)
      for cell, v in pairs(drag.values) do
        local i = cell - self.scroll
        if i >= 0 and i < cells then
          strip:fill(i * CW, 0, 1, lane, " ", "VelocityLane")
          paw.editor.velocity.bar(strip, i * CW, lane, v / 127 * lane * 8, "Bright")
        end
      end
    end
  end

  local t = api.transport_get()
  local at = paw.time.local_beat(t.position) - c.start
  if at >= 0 and at < c.length then
    local i = grid:at(at) - self.scroll
    if i >= 0 and i < cells then
      local cx = namew + i * CW
      local cap, style = paw.draw.playhead_cap()
      buf:text(cx, ry, cap, style)
      for r = 0, math.min(body, #rows - self.first + 1) - 1 do
        buf:fill(cx, head + r, 1, 1, nil, "PlayheadShade")
      end
    end
  end
end

-- Moving --------------------------------------------------------------------

--- Put the cursor on the cell at `place` of `cells`, or after the last.
function view:set_place(place, cells)
  cells = cells or self:cells()
  if cells then self.tick = cells:start(util.clamp(place, 0, cells:count())) end
end

--- Put the cursor on row `row` and in the cell that holds `beat`, a beat
--- of the clip: a cell view keeps its cursor on a line.
function view:set(row, beat)
  if not self:clip() then return end
  if row then self.row = util.clamp(row, 1, math.max(1, #self:rows())) end
  if beat then
    local cells = self:cells()
    self:set_place(cells:at(beat), cells)
  end
  api.ui_redraw()
end

--- `dsteps` cells later (earlier when negative) and `drows` rows down.
--- The place after the last cell is allowed, so that a selection can reach
--- the end of the clip.
function view:move(dsteps, drows)
  local cells = self:cells()
  if not cells then return end
  self:set_place(cells:place(self.tick) + dsteps, cells)
  self:set(self.row + drows, nil)
end

--- The cell of the next (`dir` 1) or previous (-1) hit on the cursor's row.
function view:to_hit(dir, count)
  local piece, clip = self:piece(), self:clip()
  if not (piece and clip) then return end
  local cells = self:cells()
  local places = {}
  for _, n in ipairs(clip:notes({ low = piece.note, high = piece.note })) do
    places[#places + 1] = cells:at(n.start)
  end
  local at = cells:place(self.tick)
  for _ = 1, count or 1 do
    local found
    for i = dir > 0 and 1 or #places, dir > 0 and #places or 1, dir do
      if (places[i] - at) * dir > 0 then
        found = places[i]
        break
      end
    end
    if not found then break end
    at = found
  end
  self:set_place(at, cells)
  api.ui_redraw()
end

--- To the bar line of the song `n` bars later (earlier when negative):
--- from inside a bar, the first step back goes to its start.
function view:to_bar(n)
  local cells = self:cells()
  if not cells then return end
  local t = self.tick
  for _ = 1, math.abs(n) do
    local start, after = cells.grid:bar(n > 0 and t or t - 1)
    t = n > 0 and after or start
  end
  self:set_place(cells:place(util.clamp(t, cells.lo, cells.hi)), cells)
  api.ui_redraw()
end

-- Changing ------------------------------------------------------------------

--- Put a hit in at the cursor or take it out; a new hit is heard.
function view:toggle()
  local cells, piece = self:cells(), self:piece()
  if not (cells and piece) then return end
  local beat, width = cells:span(cells:place(self.tick))
  if E.set(self:clip(), piece.note, beat, width, nil, paw.opt.drums_velocity) then self:hear() end
end

function view:hear(note)
  local part, piece = self:part_id(), self:piece()
  if part and (note or piece) then drums.hear(part, note or piece.note) end
end

--- Harder (`by` > 0) or softer: the hit under the cursor.
function view:velocity(by)
  local cells, piece = self:cells(), self:piece()
  if not (cells and piece) then return end
  local beat, width = cells:span(cells:place(self.tick))
  local v = E.velocity(self:clip(), piece.note, beat, width, by)
  if v then paw.notify(piece.name .. " velocity " .. v) end
end

--- What `K` shows before the part: the hit under the cursor, and what the
--- other extensions say of its note.
function view:describe()
  local cells, piece = self:cells(), self:piece()
  if not (cells and piece) then return nil end
  local clip = self:clip()
  local beat, width = cells:span(cells:place(self.tick))
  local note = E.hit(clip, piece.note, beat, width)
  if not note then return nil end
  local c = clip:get()
  local lines = {
    { text = "Hit  " .. piece.name .. "  " .. paw.music.name(note.pitch), style = "Title" },
    string.format("  at %s, velocity %d", paw.time.format(c.start + note.start), note.velocity),
  }
  local portion =
    { id = clip.id, clip = clip, part = c.part, name = c.name, offset = 0, start = c.start, length = c.length }
  for _, line in ipairs(paw.editor.described(note, portion)) do
    lines[#lines + 1] = line
  end
  lines[#lines + 1] = ""
  return lines
end

--- The cell of the cursor, from its start up to its end, in beats of the
--- clip.
function view:cell()
  local cells = self:cells()
  local beat, width = cells:span(cells:place(self.tick))
  return beat, beat + width
end

function view:set_step(step)
  local beat = self:beat()
  self.step = step
  self:set(nil, beat)
  paw.notify("step " .. E.step_label(step))
end

-- What modal editing works on: rows are the pieces, counted downwards.
view.grid = {
  get = function() return view.row, view:beat() end,
  set = function(row, col) view:set(row, col) end,
  step = function() return view:step_size() end,
  label = function() return E.step_label(view:step_size()) end,
  offset = function() return 0 end,
  -- The cell under the cursor: a selection takes it in, as Vim's takes in
  -- the character under the cursor.
  cell = function(col)
    local cells = view:cells()
    return cells and cells:beat(cells:finish(cells:at(col))) or col
  end,
  -- Pieces by name: `/snare` goes to the snare's row.
  search = function(text)
    local wanted, out = text:lower(), {}
    for i, row in ipairs(view:rows()) do
      if row.name:lower():find(wanted, 1, true) then out[#out + 1] = { row = i, col = view:beat() } end
    end
    return out
  end,
}

paw.ex.view("drums", {
  song = function(col)
    local clip = view:clip()
    return (clip and clip.start or 0) + col
  end,
  part = function() return view:part_id() end,
  go = function(beat)
    local clip = view:clip()
    if clip then view:set(nil, util.clamp(beat - clip.start, 0, clip.length)) end
  end,
})

-- The pointer -----------------------------------------------------------------

--- Play the clip round and round from its start, or stop.
local function play_clip(clip)
  local t = paw.transport
  if api.transport_get().playing then return t.stop() end
  local from, to = paw.time.song_beat(clip.start), paw.time.song_beat(clip.start + clip.length)
  t.loop_start, t.loop_end, t.loop_enabled = from, to, true
  t.seek(from)
  t.play()
end

--- The place of the cell whose column is under the pointer, on the clip
--- or nil.
local function cell_at(self, x)
  local g, cells = self.geometry, self:cells()
  if not (g and cells) then return nil end
  local cell = self.scroll + math.floor((x - g.namew) / CW)
  if cell >= 0 and cell < cells:count() then return cell end
end

--- How hard a hit is for a point of the velocity lane `rect`: as hard as
--- can be at its top, half as hard half way down.
local function velocity_at(rect, y) return drums.clamp_velocity((rect.y + rect.h - y) / rect.h * 127) end

--- Apply what a drag collected, as one edit: the cells of a row painted
--- (true) or erased (false), or the velocities of the cursor's row.
local function finish(self, drag)
  local clip, cells = self:clip(), self:cells()
  if not (clip and drag) then return end
  if drag.cells then
    local piece = self:rows()[drag.row]
    if not piece then return end
    local add, remove, existing = {}, {}, {}
    for index, n in ipairs(clip:notes()) do
      if n.pitch == piece.note then
        local cell = cells:at(n.start)
        existing[cell] = true
        if drag.cells[cell] == false then remove[#remove + 1] = index end
      end
    end
    for cell, on in pairs(drag.cells) do
      if on and not existing[cell] then
        local start, width = cells:span(cell)
        add[#add + 1] = { pitch = piece.note, start = start, length = width, velocity = paw.opt.drums_velocity }
      end
    end
    if #add > 0 or #remove > 0 then clip:edit_notes({ add = add, remove = remove }) end
  elseif drag.values then
    local piece = self:rows()[self.row]
    if not piece then return end
    local set = {}
    for index, n in ipairs(clip:notes()) do
      local v = n.pitch == piece.note and drag.values[cells:at(n.start)]
      if v and v ~= n.velocity then set[#set + 1] = { index = index, velocity = v } end
    end
    if #set > 0 then clip:edit_notes({ set = set }) end
  end
end

--- Hold the pointer for a drag that collects cells (`collect(drag, cell,
--- d)` for each crossed), applied when it is let go.
local function hold(self, e, drag, collect)
  self.drag = drag
  paw.mouse.grab(e, {
    drag = function(d)
      local at = cell_at(self, d.x)
      if not at then return end
      -- Every cell crossed since the last move, so a quick stroke leaves no gaps.
      for k = math.min(drag.last, at), math.max(drag.last, at) do
        collect(drag, k, d)
      end
      drag.last = at
    end,
    up = function()
      self.drag = nil
      finish(self, drag)
    end,
    cancel = function() self.drag = nil end,
  })
end

-- What the pointer does on each part of the grid, from a terminal in cells
-- or a window in fractions of one alike (paw/roles.tl). The wheel is left to
-- `on_mouse`.
view.gestures = {
  tool = function(self, e)
    if e.kind ~= "down" or e.button ~= "left" then return false end
    local clip, h = self:clip(), e.hit
    if not clip then return end
    if h.play then
      play_clip(clip)
    elseif h.step then
      self:set_step(h.step)
    elseif h.bars then
      local bars = clip.length / paw.time.bar()
      E.set_bars(clip, h.bars > 0 and math.floor(bars + EPS) + 1 or math.max(1, math.ceil(bars - EPS) - 1))
    end
  end,
  ruler = function(self, e)
    if e.kind ~= "down" then return false end
    local cell = cell_at(self, e.x)
    if cell then paw.transport.seek(paw.time.song_beat(paw.timegrid.beat(self:cells():start(cell)))) end
  end,
  name = function(self, e)
    if e.kind ~= "down" then return false end
    self.row = e.hit.row
    self:hear()
  end,
  cell = function(self, e)
    if e.kind ~= "down" or (e.button ~= "left" and e.button ~= "right") then return false end
    local clip, piece = self:clip(), self:rows()[e.hit.row]
    if not (clip and piece) then return end
    local cells, cell = self:cells(), e.hit.cell
    self.row = e.hit.row
    self:set_place(cell, cells)
    local paint = e.button == "left" and E.hit(clip, piece.note, cells:span(cell)) == nil
    if paint then self:hear() end
    hold(self, e, { row = e.hit.row, cells = { [cell] = paint }, last = cell }, function(drag, k)
      drag.cells[k] = paint
      self:set_place(k, cells)
    end)
  end,
  lane = function(self, e)
    if e.kind ~= "down" or e.button ~= "left" then return false end
    local cell = cell_at(self, e.x)
    if not cell then return end
    local rect = e.rect
    self:set_place(cell)
    hold(
      self,
      e,
      { values = { [cell] = velocity_at(rect, e.y) }, last = cell },
      function(drag, k, d) drag.values[k] = velocity_at(rect, d.y) end
    )
  end,
}

--- The wheel scrolls the rows.
function view:on_mouse(event)
  if not self:clip() then return end
  if event.kind == "scroll_up" then self.first = math.max(1, self.first - 2) end
  if event.kind == "scroll_down" then self.first = self.first + 2 end
end

--- The row of the grid that shows `pitch`, or nil.
local function row_of(pitch)
  for i, row in ipairs(view:rows()) do
    if row.note == pitch then return i end
  end
end

--- A hit of the grid in a set: a note of the open clip, by its id.
paw.selection.kind("hit", {
  view = "drums",
  noun = "hit",
  plural = "hits",
  at = function()
    local clip, piece = view:clip(), view:piece()
    if not (clip and piece) then return nil end
    local c0, c1 = view:cell()
    for _, n in ipairs(clip:notes({ from = c0 - EPS, to = c1 })) do
      if n.pitch == piece.note and n.start >= c0 - EPS and n.start < c1 - EPS then
        return { kind = "hit", id = n.id, owner = clip.id }
      end
    end
  end,
  regions = function(refs)
    local clip, cells = view:clip(), view:cells()
    local out = {}
    if not (clip and cells) then return out end
    local wanted = {}
    for i, ref in ipairs(refs) do
      if ref.owner == clip.id then wanted[ref.id] = i end
    end
    for _, n in ipairs(clip:notes()) do
      local i, row = wanted[n.id], row_of(n.pitch)
      if i and row then
        local beat, width = cells:span(cells:at(n.start))
        out[i] = { view = "drums", kind = "block", r0 = row, r1 = row, c0 = beat, c1 = beat + width, made = "object" }
      end
    end
    return out
  end,
  inside = function(region)
    local clip = view:clip()
    local out = {}
    if not clip then return out end
    for _, n in ipairs((E.notes(clip, view:rows(), region))) do
      out[#out + 1] = { kind = "hit", id = n.id, owner = clip.id }
    end
    return out
  end,
  name = function(_, region)
    local row = region and view:rows()[region.r0]
    return (row and row.name or "the hit") .. " at " .. paw.time.format(region and region.c0 or 0)
  end,
  go = function(_, region)
    if region then view:set(region.r0, region.c0) end
  end,
})

view.timed = true
paw.ui.view("drums", view)
paw.ui.dock("drums", { side = "bottom", hidden = true })

return view
