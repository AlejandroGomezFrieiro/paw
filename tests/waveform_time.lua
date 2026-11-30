--- Tests of where an audio clip's waveform is drawn: the first sample of a
--- sound is at the pixel, and in the cell, of its time on the ruler, for a
--- clip with an offset into its file, a clip that starts inside a cell, a
--- stretched clip and a clip under a tempo change, zoomed in and out.
--- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local W, H = 160, 30
local CELL = { w = 10, h = 20 }
local RATE = 48000
local CLICK = 24100

--- A mono 16-bit file of four seconds at 48 kHz, silent but for a click
--- of 24 samples at full scale from frame `CLICK`.
local function click_file()
  local silent, loud = string.char(0, 0), string.char(0xff, 0x7f)
  local parts = {}
  for i = 0, RATE * 4 - 1 do
    parts[i + 1] = (i >= CLICK and i < CLICK + 24) and loud or silent
  end
  local data = table.concat(parts)
  local function u16(v) return string.char(v % 256, math.floor(v / 256) % 256) end
  local function u32(v) return u16(v % 65536) .. u16(math.floor(v / 65536)) end
  local path = T.scratch .. "/click.wav"
  T.write_file(
    path,
    "RIFF"
      .. u32(36 + #data)
      .. "WAVEfmt "
      .. u32(16)
      .. u16(1)
      .. u16(1)
      .. u32(RATE)
      .. u32(RATE * 2)
      .. u16(2)
      .. u16(16)
      .. "data"
      .. u32(#data)
      .. data
  )
  return path
end

local function strip(key)
  for _, s in ipairs(paw.ui.rects.surfaces or {}) do
    if s.key == key then return s end
  end
end

--- The leftmost column of pixels of the strip `s`, from its left edge, in
--- which its waveform leaves the middle line: where a path first goes
--- more than a pixel above it.
local function first_pixel(s)
  local cw, ch = s.cell.w, s.cell.h
  local ops = paw.canvas.draw(s.draw, {
    w = s.whole_w * cw,
    h = s.whole_h * ch,
    cell = s.cell,
    view = { x = s.left * cw, y = s.top * ch, w = s.w * cw, h = s.h * ch },
  })
  local line = s.whole_h * ch / 2 - 1
  local first
  for _, op in ipairs(ops) do
    if op[1] == "p" then
      local px, py
      for cmd, x, y in op[2]:gmatch("([ML]) (%-?[%d.]+) (%-?[%d.]+)") do
        x, y = tonumber(x), tonumber(y)
        if y < line then
          local from = (cmd == "L" and py and py >= line) and px + (x - px) * (py - line) / (py - y) or x
          first = math.min(first or from, from)
        end
        px, py = x, y
      end
    end
  end
  return first and math.floor(first)
end

local RIGHT = { ["▐"] = true, ["▗"] = true, ["▝"] = true }
local WAVE = { ["─"] = true, ["▀"] = true, ["▌"] = true, ["▖"] = true, ["▘"] = true }
for _, ch in ipairs({ "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█", "▐", "▗", "▝" }) do
  WAVE[ch] = true
end

local function chars(text)
  local out = {}
  for ch in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    out[#out + 1] = ch
  end
  return out
end

--- The first column of the timeline (from 0) in which the rows of the part
--- `name` under its first show a block of a waveform, and a block there.
local function first_cell(name)
  local lines = api.ui_snapshot(W, H)
  local at
  for x, ch in ipairs(chars(lines[1])) do
    if ch == "│" then
      at = x
      break
    end
  end
  for y, line in ipairs(lines) do
    if line:find(name, 1, true) then
      local best, block
      for r = y + 1, math.min(#lines, y + paw.opt.part_height - 1) do
        for x, ch in ipairs(chars(lines[r])) do
          if x > at and WAVE[ch] then
            if not best or x < best then
              best, block = x, ch
            end
            break
          end
        end
      end
      return best and best - at - 1, block
    end
  end
end

--- The cases: where the clip starts, its offset into the file in seconds,
--- its stretch and the mode of its stretch, a change of tempo inside it,
--- and the zoom. `seconds` is the time of the click from the song's start,
--- worked out by hand at 120 beats a minute. Each mode of stretch keeps an
--- onset at its time to the sample.
local CASES = {
  { what = "an offset into the file", start = 1, offset = 0.1, zoom = 8, seconds = 0.5 + CLICK / RATE - 0.1 },
  {
    what = "a sound that starts in the right half of a cell",
    start = 1,
    offset = 0.07,
    zoom = 8,
    seconds = 0.5 + CLICK / RATE - 0.07,
  },
  {
    what = "a start inside a cell",
    start = 1.05,
    offset = 0.0137,
    zoom = 8,
    seconds = 0.525 + CLICK / RATE - 0.0137,
  },
  {
    what = "a clip stretched in the percussive mode",
    start = 1.05,
    offset = 0.0137,
    zoom = 8,
    stretch = 1.5,
    mode = "percussive",
    seconds = 0.525 + (CLICK / RATE - 0.0137) * 1.5,
  },
  {
    what = "a clip stretched in the tonal mode",
    start = 1.05,
    offset = 0.0137,
    zoom = 8,
    stretch = 1.5,
    mode = "tonal",
    seconds = 0.525 + (CLICK / RATE - 0.0137) * 1.5,
  },
  {
    what = "a clip stretched in the auto mode",
    start = 1.05,
    offset = 0.0137,
    zoom = 8,
    stretch = 1.5,
    mode = "auto",
    seconds = 0.525 + (CLICK / RATE - 0.0137) * 1.5,
  },
  { what = "zoomed out", start = 1.05, offset = 0.0137, zoom = 0.25, seconds = 0.525 + CLICK / RATE - 0.0137 },
  {
    what = "a looped clip",
    start = 1,
    offset = 0.1,
    zoom = 8,
    loop = 2,
    length = 4,
    seconds = 0.5 + CLICK / RATE - 0.1,
  },
  {
    what = "a change of tempo inside the clip",
    start = 1.05,
    offset = 0.0137,
    zoom = 8,
    tempo = { at = 1.25, bpm = 60 },
    seconds = 0.525 + CLICK / RATE - 0.0137,
  },
}

--- The beat of the click: at 120 beats a minute, and at the case's tempo
--- after its change.
local function beat_of(case)
  local change = case.tempo
  if not change or case.seconds <= change.at / 2 then return case.seconds * 2 end
  return change.at + (case.seconds - change.at / 2) * change.bpm / 60
end

--- Run `fn(case, clip, cells)` for each case's clip, on a part of its own
--- in a new project: `cells` is where its click is, in cells from the
--- left edge of the timeline. With `takes`, the clip has two takes, shown
--- as lanes with `zt`, and both play the file. Take 2 plays now and is the
--- clip itself, and take 1 has a lane under the part.
local function each_case(fn, takes)
  local file = click_file()
  for _, case in ipairs(CASES) do
    T.fresh()
    paw.project.tempo = 120
    if case.tempo then paw.tempo.set(case.tempo.at, case.tempo.bpm) end
    local part = paw.add_part({ name = "drums" })
    paw.cursor.set_part(part)
    paw.opt.zoom, paw.opt.part_height = case.zoom, 4
    paw.ui.views:get("arrange").scroll = 0
    local clip = part:add_clip({
      start = case.start,
      file = file,
      offset = case.offset,
      loop = case.loop and true or nil,
      loop_length = case.loop,
      length = case.length,
    })
    if case.stretch then
      api.clip_set(clip.id, "stretch_mode", case.mode)
      paw.stretch.set(clip.id, case.stretch)
      T.advance_until(function() return not api.clip_get(clip.id).stretching end, "the stretch to be made", 60000)
    end
    if takes then
      paw.takes.new(clip.id)
      paw.flush()
      T.keys("zt")
    end
    fn(case, clip, beat_of(case) * case.zoom)
  end
end

test("an audio clip's sound starts at the pixel of its time in the picture under its cells", function()
  T.after(function()
    paw.opt.zoom, paw.opt.part_height = 2, "auto"
    api.ui_caps_set({ graphics = false, cell = { w = 0, h = 0 } })
  end)
  api.ui_caps_set({ graphics = true, cell = CELL, under = true })
  each_case(function(case, clip, cells)
    api.ui_snapshot(W, H)
    local box = math.floor(case.start * case.zoom)
    eq(first_pixel(strip("arrange:wave:" .. clip.id)), math.floor((cells - box) * CELL.w), case.what)
  end)
end)

test("an audio clip's sound starts in the half cell of its time in the cells", function()
  T.after(function()
    paw.opt.zoom, paw.opt.part_height = 2, "auto"
  end)
  each_case(function(case, _, cells)
    local column, block = first_cell("drums")
    eq(column, math.floor(cells), case.what)
    eq(RIGHT[block] == true, cells % 1 >= 0.5, case.what .. ": only the right half of the cell, " .. tostring(block))
  end)
end)

test("a take lane's sound starts at the pixel of its time in the picture under its cells", function()
  T.after(function()
    paw.opt.zoom, paw.opt.part_height = 2, "auto"
    api.ui_caps_set({ graphics = false, cell = { w = 0, h = 0 } })
  end)
  api.ui_caps_set({ graphics = true, cell = CELL, under = true })
  each_case(function(case, clip, cells)
    api.ui_snapshot(W, H)
    local box = math.floor(case.start * case.zoom)
    eq(first_pixel(strip("arrange:take:" .. clip.id .. ":1")), math.floor((cells - box) * CELL.w), case.what)
  end, true)
end)

test("a take lane's sound starts in the half cell of its time in the cells", function()
  T.after(function()
    paw.opt.zoom, paw.opt.part_height = 2, "auto"
  end)
  each_case(function(case, _, cells)
    local column, block = first_cell("↳ take 1")
    eq(column, math.floor(cells), case.what)
    eq(RIGHT[block] == true, cells % 1 >= 0.5, case.what .. ": only the right half of the cell, " .. tostring(block))
  end, true)
end)

test("the lane of the take that plays starts its sound at the pixel of its time", function()
  T.after(function()
    paw.opt.zoom, paw.opt.part_height = 2, "auto"
    api.ui_caps_set({ graphics = false, cell = { w = 0, h = 0 } })
  end)
  api.ui_caps_set({ graphics = true, cell = CELL, under = true })
  each_case(function(case, clip, cells)
    api.ui_snapshot(W, H)
    local box = math.floor(case.start * case.zoom)
    eq(first_pixel(strip("arrange:take:" .. clip.id .. ":2")), math.floor((cells - box) * CELL.w), case.what)
  end, true)
end)

--- A clip of four beats at 120 beats a minute with two takes of the click file.
--- Take 1 does not play, and `opts` are more options of the clip.
local function two_take_clip(opts)
  T.fresh()
  paw.project.tempo = 120
  local part = paw.add_part({ name = "drums" })
  opts.start, opts.length, opts.file, opts.offset = 0, 4, click_file(), 0
  local clip = part:add_clip(opts)
  paw.takes.new(clip.id)
  paw.flush()
  return clip
end

test("a looped take whose repeat starts before its file starts the repeat silent", function()
  local clip = two_take_clip({ loop = true, loop_length = 2, loop_start = -0.5 })
  local peaks = paw.takes.peaks(clip, 1, 8, 0, 4)
  local loud = {}
  for i, p in ipairs(peaks) do
    loud[i] = p[2] > 0.5
  end
  eq(loud, { false, false, true, false, false, false, true, false }, "the click is 0.25 s later than in its file")
end)

test("a redraw of a take lane under a tempo change makes a few peak calls, not one for each point", function()
  local clip = two_take_clip({})
  paw.tempo.set(1, 60)
  local calls, real = 0, api.media_peaks
  api.media_peaks = function(...)
    calls = calls + 1
    return real(...)
  end
  T.after(function() api.media_peaks = real end)
  local peaks = paw.takes.peaks(clip, 1, 200, 0, 4)
  api.media_peaks = real
  eq(#peaks, 200, "a point each")
  eq(calls <= 12, true, "peak calls: " .. calls)
end)

test("the repeat of a looped take has the resolution of the window that is drawn", function()
  local clip = two_take_clip({ loop = true, loop_length = 2 })
  local counts, real = {}, api.media_peaks
  api.media_peaks = function(file, offset, seconds, count)
    counts[#counts + 1] = count
    return real(file, offset, seconds, count)
  end
  T.after(function() api.media_peaks = real end)
  paw.takes.peaks(clip, 1, 8, 0, 4)
  paw.takes.peaks(clip, 1, 8, 0, 1)
  api.media_peaks = real
  eq(counts, { 4, 16 }, "points of the repeat for the whole clip, then for one beat of it")
end)
