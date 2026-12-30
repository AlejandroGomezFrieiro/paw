local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")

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
      needs[s] = { high = pick(4), low = pick(4), text = pick(3), words = pick(3), dynamics = pick(2) == 0, stems = 0 }
    end
    local margin, staff = 1 + pick(3), 1 + pick(#needs)
    local bands = rows.bands(needs, margin, 5, #needs == 2)
    local band, height = bands[staff], 1 + pick(60)
    local line = band.top + band.above
    local from = rows.scroll({
      bands = bands,
      lines = 5,
      total = bands[#bands].top + bands[#bands].height,
      height = height,
      first = staff,
      last = math.min(#needs, staff + pick(2)),
      staff = staff,
      cursor = line,
      foot = line,
      from = pick(300),
      context = pick(2) == 0,
    })
    local what = string.format("seed %d case %d: %d rows from %d", seed, case, height, from)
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
