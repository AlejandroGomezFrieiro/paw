local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

local HEADS = {}
for _, glyph in ipairs({ "█", "▄", "▀" }) do
  HEADS[glyph] = true
end

local function chars(s)
  local out = {}
  for ch in s:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    out[#out + 1] = ch
  end
  return out
end

--- A score of `count` parts of two bars, each with a high and a low note,
--- shown alone; `words` gives the first part verses of lyrics, and each
--- part's cursor gets a dynamic.
local function score(count, words)
  T.start()
  local view = T.extension("notation")
  view.value, view.dots, view.voice, view.triplets, view.tuplet = 1, 0, 1, false, nil
  T.after(function() view.parts = nil end)
  local clips = {}
  for i = 1, count do
    local notes = {}
    for k, pitch in ipairs({ 84, 76, 62, 57, 72, 74, 76, 77 }) do
      notes[k] = T.note(pitch - (i % 3) * 2, k - 1, 1)
    end
    clips[i] = paw.add_part({ name = "Part " .. i }):add_clip({ start = 0, length = 8, notes = notes })
  end
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clips[1])
  view:set(nil, 0)
  if words then
    keys(":notation.lyric ab cd ef gh ij kl<CR>")
    view:set(nil, 0)
    keys(":notation.lyric verse=2 mn op qr st uv wx<CR>")
    view:set(nil, 0)
  end
  keys(":score all<CR>:only<CR>")
  if words then
    keys(":notation.dyn p<CR>")
    view:set(nil, 2)
    keys(":notation.dyn f<CR>")
  end
  return view
end

--- The notation window.
local function window()
  for _, r in ipairs(paw.ui.rects) do
    if r.name == "notation" then return r end
  end
end

--- The staff of the cursor in the system that shows the cursor's bar.
local function staff_of_cursor(view)
  local F = view:frame()
  local beat = view:follow_beat() + F.off
  for _, sys in ipairs(view.geometry.systems) do
    for _, placed in ipairs(sys.measures) do
      local m = placed.m
      if beat >= m.start and beat <= m.start + m.length then
        local s = #sys.bands == 1 and 1 or F.base + view:cursor_staff()
        return sys, s, sys.bands[s]
      end
    end
  end
end

--- Why the staff of the cursor is not on the screen, or nil.
local function hidden(view, w, h)
  local lines = chars(T.screen(w, h):gsub("\n", "\1"))
  local text = {}
  for row in (table.concat(lines) .. "\1"):gmatch("([^\1]*)\1") do
    text[#text + 1] = chars(row)
  end
  local rect = window()
  local sys, s, band = staff_of_cursor(view)
  if not sys then return "no system shows the cursor's bar" end
  local rows = rect.h - 1
  local top, bottom = sys.top + band.top, sys.top + band.top + band.height
  if band.height <= rows and (top < view.geometry.first or bottom > rect.h) then
    return string.format("staff %d is in rows %d to %d of %d", s, top, bottom - 1, rows)
  end
  if band.height < rows then
    local placed = sys.measures[1]
    local row = text[rect.y + sys.header + 1] or {}
    if sys.header < 1 or sys.header >= rect.h or row[rect.x + placed.x + 1] ~= tostring(placed.m.number):sub(1, 1) then
      return string.format("the bar number %d is not in row %d", placed.m.number, sys.header)
    end
  end
  for pos = 0, 8, 2 do
    local y = sys.rows[s].above(pos)
    local edge = (text[rect.y + y + 1] or {})[rect.x + 3]
    if y < 1 or y >= rect.h or not edge then
      return string.format("line %d of staff %d is in row %d of %d", pos / 2 + 1, s, y, rows)
    end
  end
end

local MOVES = { "<C-j>", "<C-k>", "]]", "[[", "]}", "[{", "G", "gg", "l", "w", "30<C-j>", "30<C-k>", "]f", "[f" }

for _, count in ipairs({ 1, 4, 18, 25 }) do
  test(
    "notation in cells: after every motion the staff of the cursor is on the screen, " .. count .. " staves",
    function()
      local view = score(count)
      local seed = 1070 + count
      local state = seed
      for _, size in ipairs({ { 80, 24 }, { 120, 40 }, { 60, 16 } }) do
        local w, h = size[1], size[2]
        T.screen(w, h)
        for step = 1, 24 do
          state = (state * 75 + 74) % 65537
          local move = MOVES[state % #MOVES + 1]
          keys(move)
          local why = hidden(view, w, h)
          eq(why, nil, string.format("seed %d, %dx%d, step %d, %s: %s", seed, w, h, step, move, tostring(why)))
        end
      end
    end
  )
end

--- What covers a note head or a syllable of a staff that is wholly on the
--- screen, or nil.
local function covered(view, w, h)
  local text = {}
  for row in (T.screen(w, h) .. "\n"):gmatch("([^\n]*)\n") do
    text[#text + 1] = chars(row)
  end
  local model = require("notation.model")
  local lyrics = require("notation.lyrics")
  local rect = window()
  local F = view:frame()
  local shown = lyrics.of(F.layout).shown
  local function at(x, y) return (text[rect.y + y + 1] or {})[rect.x + x + 1] or "" end
  local seen = 0
  for _, sys in ipairs(view.geometry.systems) do
    for s, band in ipairs(sys.bands) do
      local top = sys.top + band.top
      if top >= view.geometry.first and top + band.height <= rect.h then
        for _, placed in ipairs(sys.measures) do
          local m = placed.m
          for _, ev in ipairs(m.staves[s]) do
            local x = placed.x + math.floor(model.x_of(m, ev.start) + 0.5)
            for _, n in ipairs(ev.notes or {}) do
              local y = sys.rows[s].above(n.pos)
              seen = seen + 1
              if not HEADS[at(x, y)] then return string.format("a head of staff %d, row %d: %q", s, y, at(x, y)) end
            end
            for verse, syllable in pairs(shown[ev] or {}) do
              local y, found = top + band.words + verse - 1, ""
              for i = 1, #syllable.text do
                found = found .. at(x + i - 1, y)
              end
              seen = seen + 1
              if found ~= syllable.text then
                return string.format("the syllable %s of staff %d, row %d: %q", syllable.text, s, y, found)
              end
              local around = at(x - 1, y) .. at(x + #syllable.text, y)
              if around:find("%a") then return "the syllable " .. syllable.text .. " touches another: " .. around end
            end
          end
        end
      end
    end
  end
  if seen == 0 then return "no staff is wholly on the screen" end
end

for _, size in ipairs({ { 80, 24 }, { 120, 40 } }) do
  local w, h = size[1], size[2]
  test("notation in cells: no sign covers a syllable or a note at " .. w .. "x" .. h, function()
    local view = score(4, true)
    for _, staff in ipairs({ 1, 2, 3, 4 }) do
      local why = covered(view, w, h)
      eq(why, nil, "at staff " .. staff .. ": " .. tostring(why))
      keys("<C-j>")
    end
  end)

  test("notation in cells: a low panel scrolls to the last staff at " .. w .. "x" .. h, function()
    score(4, true)
    keys("30<C-j>")
    T.expect_screen("last-of-four-staves-" .. h, w, h, { rows = { 1, h - 2 }, styles = false })
    keys("30<C-k>")
    T.expect_screen("first-of-four-staves-" .. h, w, h, { rows = { 1, h - 2 }, styles = false })
  end)
end

test("notation in cells: the scroll keeps the cursor's staff, or its lines in a panel lower than a staff", function()
  local _, rows = T.extension("notation", "notation.rows")
  local seed = 1070
  local state = seed
  local function pick(n)
    state = (state * 75 + 74) % 65537
    return state % n
  end
  for case = 1, 2000 do
    local needs = {}
    for s = 1, 1 + pick(25) do
      needs[s] = {
        high = pick(4),
        low = pick(4),
        text = pick(3),
        words = pick(3),
        dynamics = pick(2) == 0,
        stems = 0,
        over = pick(3) == 0 and { "above octave" } or {},
        under = pick(3) == 0 and { "below pedal" } or {},
      }
    end
    local margin, staff = 1 + pick(3), 1 + pick(#needs)
    local bands = rows.bands(needs, margin, 5, #needs == 2)
    local band, height = bands[staff], 1 + pick(60)
    local line = band.top + band.above
    needs.last, needs.context = math.min(#needs, staff + pick(2)), pick(2) == 0
    if bands[needs.last].top + bands[needs.last].height - band.top > height then needs.last = staff end
    local from = rows.scroll({
      bands = bands,
      lines = 5,
      total = bands[#bands].top + bands[#bands].height,
      height = height,
      first = staff,
      last = needs.last,
      staff = staff,
      cursor = line,
      foot = line,
      from = pick(300),
      context = needs.context,
    })
    local what = string.format("seed %d case %d: %d rows from %d", seed, case, height, from)
    local above, below = bands[math.max(1, staff - 1)], bands[math.min(#needs, needs.last + 1)]
    if needs.context then
      local last = bands[needs.last]
      local bottom, end_below = last.top + last.height, below.top + below.height
      local under = end_below - band.top <= height
      local over = bottom - above.top <= height
      if end_below - above.top <= height then
        under, over = true, true
      elseif under then
        over = false
      end
      if under then eq(end_below <= from + height, true, what .. " lost the staff below") end
      if over then eq(above.top >= from, true, what .. " lost the staff above") end
    end
    if band.height <= height then
      eq(band.top >= from and band.top + band.height <= from + height, true, what .. " cut the staff")
    elseif height >= 5 then
      eq(line >= from and line + 5 <= from + height, true, what .. " cut its lines")
    else
      eq(line >= from and line < from + height, true, what .. " lost the cursor")
    end
  end
end)

test("notation in cells: a click on a staff that is wholly in sight does not scroll", function()
  local view = score(4)
  paw.opt.mouse = true
  paw.mouse.forget()
  T.screen(120, 40)
  local sys = view.geometry.systems[1]
  local rect = window()
  local before, lowest = sys.top, nil
  for k, band in ipairs(sys.bands) do
    if sys.top + band.top + band.height <= rect.h then lowest = k end
  end
  eq(lowest < #sys.bands, true, "staves are left below the panel")
  local function press(kind, x, y) paw.ui.mouse({ kind = kind, x = x, y = y, button = "left", mods = "" }) end
  local y = rect.y + sys.rows[lowest].above(4)
  press("down", rect.x + sys.measures[1].x + 1, y)
  press("up", rect.x + sys.measures[1].x + 1, y)
  paw.mouse.forget()
  T.screen(120, 40)
  eq(view:frame().base + view:cursor_staff(), lowest, "the cursor is on the staff clicked")
  eq(view.geometry.systems[1].top, before, "and the staff did not move under the pointer")
end)

test(
  "notation in cells: a tempo too long for its bar keeps its metronome mark and leaves the next bar number",
  function()
    T.start()
    local view = T.extension("notation")
    local notes = {}
    for k = 1, 16 do
      notes[k] = T.note(72, (k - 1) / 1, 1)
    end
    local clip = paw.add_part({ name = "Lead" }):add_clip({ start = 0, length = 16, notes = notes })
    paw.flush()
    paw.keymap.set_mode("n")
    view:edit(clip)
    view:set(nil, 0)
    keys(":notation.tempo Andante cantabile con molto sentimento e sempre poco rubato q=66<CR>:only<CR>")
    T.expect_screen("long-tempo", 80, 24, { rows = { 2, 6 }, styles = false })
  end
)

test("notation in cells: each bar number is in its bar, and each sign shows its text or a sign of the cut", function()
  local _, rows = T.extension("notation", "notation.rows")
  local seed = 1070
  local state = seed
  local function pick(n)
    state = (state * 75 + 74) % 65537
    return state % n
  end
  local TEXT = { "Allegro q=120", "rit.", "q=66", "Andante cantabile q=66" }
  local NAMES = { "A", "Development", "Introduction to the second theme" }
  for case = 1, 400 do
    local free, mx, number = 0, 3, 8 + pick(100)
    local bars = {}
    for i = 1, 7 do
      local signs = {}
      if pick(3) == 0 then signs[#signs + 1] = { kind = "rehearsal", text = NAMES[1 + pick(#NAMES)], at = 0 } end
      if pick(4) == 0 then signs[#signs + 1] = { kind = "ending", text = "┌1.", at = 0 } end
      for _ = 1, pick(3) do
        if pick(2) == 0 then
          signs[#signs + 1] = { kind = "tempo", text = TEXT[1 + pick(#TEXT)], at = mx + pick(30) }
        end
      end
      local head = { number = tostring(number + i - 1), gap = pick(2) * 2, signs = signs, cut = "…" }
      bars[i] = { head = head, width = math.max(rows.header_width(head), 8 + pick(30)) }
    end
    for i = 1, 6 do
      local head, after_it = bars[i].head, bars[i + 1]
      local signs = head.signs
      local bx = mx + bars[i].width
      head.mx, head.bx, head.free = mx, bx, free
      head.limit = bx
      if #after_it.head.signs == 0 and after_it.head.gap == 0 then
        head.limit = bx + 1 + after_it.width - #after_it.head.number - 1
      end
      local placed
      placed, free = rows.header(head)
      local what = string.format("seed %d case %d bar %d", seed, case, number)
      local k = 0
      local after = head.free
      for _, p in ipairs(placed) do
        eq(p.x >= after, true, what .. ": " .. p.text .. " covers the text before it")
        after = p.x + api.str_width(p.text)
        if p.kind == "number" then
          eq(p.x >= mx and after <= bx, true, what .. " is not in its bar")
        else
          k = k + 1
          local sign = signs[k]
          local shows = p.text == sign.text or p.text == "[" .. sign.text .. "]" or p.text:find("…", 1, true)
          eq(shows ~= nil and shows ~= false, true, what .. ": " .. sign.text .. " is shown as " .. p.text)
          local mark = sign.text:match("%S*=%S+$")
          if mark then eq(p.text:find(mark, 1, true) ~= nil, true, what .. ": no " .. mark .. " in " .. p.text) end
          eq(after <= head.limit, true, what .. ": " .. p.text .. " passes its limit")
        end
      end
      eq(k, #signs, what .. ": every sign is there")
      eq(placed[1].kind, "number", what .. " is drawn")
      mx, number = bx + 1, number + 1
    end
  end
end)

test("notation in cells: a crowded row of bar numbers cuts its signs, and K gives them in full", function()
  T.start()
  local view = T.extension("notation")
  view.value, view.dots, view.voice, view.triplets, view.tuplet = 1, 0, 1, false, nil
  local notes = {}
  for k = 1, 8 do
    notes[k] = T.note(72, (k - 1) * 4, 4)
  end
  local clip = paw.add_part({ name = "A" }):add_clip({ start = 0, length = 32, notes = notes })
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  view:set(nil, 0)
  keys(":only<CR>:notation.tempo Andante cantabile q=66<CR>")
  view:set(nil, 0)
  keys("W:notation.tempo Allegro q=120<CR>:notation.rehearsal Introduction to the second theme<CR>")
  keys("W:notation.rehearsal Development<CR>:notation.tempo Presto q=200<CR>")
  T.expect_screen("crowded-row", 80, 24, { rows = { 2, 6 }, styles = false })
  keys("BK")
  local text = T.hover_text()
  keys("<Esc>")
  eq(text:find("rehearsal mark [Introduction to the second theme]", 1, true) ~= nil, true, text)
  eq(text:find("tempo Allegro ♩=120", 1, true) ~= nil, true, text)
end)

test("notation in cells: a sign runs only into a bar that has no sign of its own", function()
  T.start()
  local view, rows = T.extension("notation", "notation.rows")
  view.value, view.dots, view.voice, view.triplets, view.tuplet = 1, 0, 1, false, nil
  local seed = 1070
  local state = seed
  local function pick(n)
    state = (state * 75 + 74) % 65537
    return state % n
  end
  local notes = {}
  for k = 1, 24 do
    notes[k] = T.note(72, (k - 1) * 4, 4)
  end
  local clip = paw.add_part({ name = "A" }):add_clip({ start = 0, length = 96, notes = notes })
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  view:set(nil, 0)
  keys(":only<CR>")
  local NAMES = { "A", "Introduction to the second theme" }
  local TEMPOS = { "Andante cantabile con moto q=66", "q=90" }
  local METERS = { "3/4", "12/8", "4/4" }
  keys(":notation.tempo " .. TEMPOS[1] .. "<CR>")
  keys("W:notation.meter 3/4<CR>")
  for _ = 2, 12 do
    keys("W")
    if pick(4) == 0 then keys(":notation.meter " .. METERS[1 + pick(#METERS)] .. "<CR>") end
    if pick(5) == 0 then keys(":notation.rehearsal " .. NAMES[1 + pick(#NAMES)] .. "<CR>") end
    if pick(5) == 0 then keys(":notation.tempo " .. TEMPOS[1 + pick(#TEMPOS)] .. "<CR>") end
  end
  local header, drawn = rows.header, {}
  T.after(function() rows.header = header end)
  rows.header = function(o)
    local placed, free = header(o)
    drawn[#drawn + 1] = { head = o, placed = placed }
    return placed, free
  end
  local function signed(measures, i)
    local m, before = measures[i], measures[i - 1]
    if m.rehearsal or m.volta or m.repeat_start or (before and before.meter ~= m.meter) then return true end
    for _, mk in ipairs(m.marks or {}) do
      if mk.kind == "tempo" then return true end
    end
    return false
  end
  local checked = 0
  for _, size in ipairs({ { 80, 24 }, { 120, 40 }, { 60, 16 } }) do
    view.first = 1
    view:set(nil, 0)
    for step = 1, 14 do
      drawn = {}
      T.screen(size[1], size[2])
      local measures = view:frame().layout.measures
      for _, sys in ipairs(view.geometry.systems) do
        for k, at in ipairs(sys.measures) do
          local d = table.remove(drawn, 1)
          local i = at.m.index
          local what = string.format("seed %d %dx%d step %d bar %d", seed, size[1], size[2], step, i)
          for _, p in ipairs(d.placed) do
            local stop = p.x + api.str_width(p.text)
            if p.kind == "number" then
              eq(p.x >= d.head.mx and stop <= d.head.bx, true, what .. ": the number is not in its bar")
            else
              for j = k + 1, #sys.measures do
                if stop > sys.measures[j].x then
                  eq(
                    signed(measures, sys.measures[j].m.index),
                    false,
                    what .. ": " .. p.text .. " is over a signed bar"
                  )
                  checked = checked + 1
                end
              end
            end
          end
        end
      end
      keys("W")
    end
  end
  eq(checked > 0, true, "no sign ran on: the case tests nothing")
end)

test("notation in cells: the kept rows follow each edit, undo, panel size and view", function()
  T.start()
  local view = T.extension("notation")
  view.value, view.dots, view.voice, view.triplets, view.tuplet = 4, 0, 1, false, nil
  local clips = {}
  for i = 1, 3 do
    local notes = {}
    for k = 1, 16 do
      notes[k] = T.note(72, k - 1, 1)
    end
    clips[i] = paw.add_part({ name = "P" .. i }):add_clip({ start = 0, length = 16, notes = notes })
  end
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clips[1])
  view:set(nil, 0)
  keys(":only<CR>")
  local size = { 80, 24 }
  local function shown() return (T.screen(size[1], size[2]):gsub("\n[^\n]*NORMAL.*", "")) end
  local function fresh(what)
    local kept = shown()
    view.cache = nil
    eq(kept, shown(), what)
    return kept
  end
  local before = fresh("at the start")
  local function changes(what, input)
    keys(input)
    local after = shown()
    eq(after ~= before, true, what .. " changed nothing")
    before = fresh(what)
  end
  changes("a rehearsal mark", ":notation.rehearsal Intro<CR>")
  changes("a lyric", ":notation.lyric Coda<CR>")
  changes("a high note", "i<C-k><C-k>c<Esc>")
  changes("an undo", "u")
  changes("a meter", "W:notation.meter 3/4<CR>")
  changes("another undo", "u")
  size = { 120, 40 }
  changes("a larger panel", "")
  size = { 80, 24 }
  changes("the first size", "")
  changes("a score of all parts", ":score all<CR>")
  changes("the next bar", "W")
  changes("ascii", ":set ascii<CR>")
  T.after(function() paw.opt.ascii = false end)
end)
