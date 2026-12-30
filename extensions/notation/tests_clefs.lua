-- Tests of clef changes (notation/layout.lua, parts.lua, engrave.lua,
-- tui.lua): a reader of the page, who has only the ink, reads each note at
-- the pitch that plays. Loaded by tests/suite.lua.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")

--- The clef signs of the music font: the line or space that each names, by
--- its place in the staff, as a step (C4 is 35), and how it moves.
local SIGNS = {
  gClef = { names = 39 },
  gClef8vb = { names = 32 },
  fClef = { names = 31 },
  fClef8vb = { names = 24 },
  cClef = { names = 35 },
}
local NATURAL = { [0] = 0, 2, 4, 5, 7, 9, 11 }
local SHARPS = { [0] = "", "F", "FC", "FCG", "FCGD" }
local LETTERS = "CDEFGAB"

--- Notes that fill bars of 4/4 evenly: a list of MIDI pitches for each bar.
local function bars(list)
  local out = {}
  for b, pitches in ipairs(list) do
    for k, pitch in ipairs(pitches) do
      out[#out + 1] = T.note(pitch, (b - 1) * 4 + (k - 1) * 4 / #pitches, 4 / #pitches)
    end
  end
  return out
end

--- Twelve bars that go round `list`, with the bars of `rests` empty.
local function twelve(list, rests)
  local out = {}
  for b = 1, 12 do
    out[b] = rests and rests[b] and {} or list[(b - 1) % #list + 1]
  end
  return bars(out)
end

--- Clef changes typed as a user types them: `\C` and the clef, at bars.
local function clefs(view, clip, changes)
  view:edit(clip)
  for _, change in ipairs(changes) do
    keys(":" .. change[1] .. "<CR>" .. (change[3] or "") .. "<localleader>C" .. change[2] .. "<CR>")
  end
end

--- A score in G major whose instruments change clef at different bars: two
--- flutes that change together, a clarinet in B flat, a piano whose left
--- hand changes, and a cello.
local function score()
  T.fresh()
  local view = T.extension("notation")
  paw.harmony.set_key("G major")
  T.after(function() paw.harmony.set_key(nil) end)
  local piano = twelve({ { 72, 74 }, { 76, 78 } })
  for _, n in ipairs(twelve({ { 48, 50 }, { 52, 54, 55, 57 } })) do
    piano[#piano + 1] = n
  end
  local clips = {}
  for _, spec in ipairs({
    { "Flute 1", twelve({ { 67, 69, 71, 72 }, { 74, 76 } }) },
    { "Flute 2", twelve({ { 67, 69, 71, 72 }, { 71, 72 } }) },
    { "Clarinet in Bb", twelve({ { 60, 62, 64, 66 } }, { [5] = true, [6] = true, [7] = true }) },
    { "Piano", piano },
    { "Violoncello", twelve({ { 49, 50 }, { 59, 57, 55, 54 } }) },
  }) do
    local part = paw.add_part({ name = spec[1] })
    clips[spec[1]] = part:add_clip({ start = 0, length = 48, name = spec[1], notes = spec[2] })
  end
  paw.flush()
  for _, flute in ipairs({ "Flute 1", "Flute 2" }) do
    clefs(view, clips[flute], { { 6, "alto" }, { 8, "treble" } })
  end
  clefs(view, clips["Clarinet in Bb"], { { 6, "bass" }, { 9, "treble" } })
  clefs(view, clips["Piano"], { { 3, "treble", "<C-j>" }, { 5, "bass", "<C-j>" } })
  -- The cello alone says that the key is D major from bar 9.
  view:edit(clips["Violoncello"])
  keys(":9<CR><localleader>kD<CR>")
  clefs(view, clips["Violoncello"], { { 2, "tenor" }, { 4, "bass" }, { 7, "treble" }, { 10, "bass" } })
  return view, clips, require("notation.parts")
end

--- The clefs that glyphs of `ops` draw, by staff: the step of the bottom
--- line that each gives.
local function drawn_clefs(st, sys, ops, staves)
  local by_point = {}
  for name, sign in pairs(SIGNS) do
    by_point[st.font.glyphs[name].cp] = sign
  end
  local out = {}
  for _, op in ipairs(ops) do
    local sign = op[1] == "g" and by_point[op[5]]
    for staff = 1, sign and staves or 0 do
      local pos = (require("notation.engrave").y_of(st, sys, staff, 0) - sys.y - op[3]) / (st.sp / 2)
      if pos > -1 and pos < 9 then out[staff] = sign.names - math.floor(pos + 0.5) end
    end
  end
  return out
end

--- Read a layout from its ink alone, as a player does: the pitch of each
--- head from its place on the staff, the last clef drawn before it, the
--- key signature and the signs before the heads of its bar. `source` is the
--- clip of a head that names none. Gives what is read wrong, and how many
--- clefs are drawn that are not the first ones.
local function read(layout, semis, source)
  local engrave = require("notation.engrave")
  local st = engrave.style({
    space = 10,
    cell = { w = 1, h = 1 },
    ink = "#000000",
    paper = "#ffffff",
    accent = "#000000",
  })
  local eng = engrave.systems(layout, st, { width = 700, cache = { generation = 0 } })
  local wrong, changes, before = {}, 0, nil
  for _, sys in ipairs(eng.systems) do
    local bottom = drawn_clefs(st, sys, (engrave.system_ink(st, layout, sys, eng)).ops, #layout.staves)
    before = before or paw.util.merge({}, bottom)
    for staff, step in pairs(bottom) do
      if step ~= before[staff] then changes = changes + 1 end
    end
    for k, placed in ipairs(sys.measures) do
      if k > 1 then
        for staff, step in pairs(drawn_clefs(st, sys, engrave.change_ink(st, layout, sys, placed).ops, #layout.staves)) do
          bottom[staff], changes = step, changes + 1
        end
      end
      local signs, altered = {}, {}
      for k, evs in ipairs(placed.m.staves) do
        for _, ev in ipairs(evs) do
          for _, n in ipairs(ev.notes or {}) do
            signs[k .. n.id] = n.acc
          end
        end
      end
      for _, head in ipairs(engrave.measure(eng.cache, st, layout, sys, placed).heads) do
        local pos = (engrave.y_of(st, sys, head.staff, 0) - sys.y - head.y) / (st.sp / 2)
        local step = bottom[head.staff] + math.floor(pos + 0.5)
        local letter = step % 7
        local sharp = SHARPS[placed.m.fifths]:find(LETTERS:sub(letter + 1, letter + 1), 1, true) and 1 or 0
        local place = head.staff .. ":" .. step
        altered[place] = signs[head.staff .. head.id] or altered[place]
        local reads = math.floor(step / 7) * 12 + NATURAL[letter] + (altered[place] or sharp) - semis
        local clip = paw.clip(head.clip or source)
        local plays
        for _, n in ipairs(clip:notes()) do
          if "n" .. n.id == head.id:match("n%d+$") then plays = n.pitch end
        end
        if reads ~= plays then
          wrong[#wrong + 1] = string.format("staff %d beat %g reads %d, plays %d", head.staff, head.start, reads, plays)
        end
      end
    end
  end
  return table.concat(wrong, "; "), changes
end

for _, case in ipairs({
  {
    "a clip",
    function(view, clips)
      view:edit(clips["Violoncello"])
      return view:layout(), clips["Violoncello"].id
    end,
  },
  { "the score", function(_, _, P) return P.score_layout() end },
  { "the condensed score", function(_, _, P) return P.score_layout({ condensed = true }) end },
  {
    "the condensed score where one flute alone changes",
    function(view, clips, P)
      clefs(view, clips["Flute 2"], { { 10, "alto" } })
      return P.score_layout({ condensed = true })
    end,
  },
  { "the cello's part", function(_, clips, P) return P.part_layout(clips["Violoncello"]:part().id) end },
  {
    "a transposed part with a cue",
    function(view, clips, P)
      view:edit(clips["Clarinet in Bb"])
      paw.commands.exec("part Clarinet")
      paw.commands.exec("5,7staff.cue Violoncello")
      return P.part_layout(clips["Clarinet in Bb"]:part().id), clips["Violoncello"].id
    end,
    semis = 2,
  },
}) do
  test("clef changes: each note of " .. case[1] .. " reads at the pitch that plays", function()
    local view, clips, P = score()
    local layout, source = case[2](view, clips, P)
    local wrong, changes = read(layout, case.semis or 0, source)
    eq(wrong, "", "no note reads wrong")
    eq(changes > 0, true, "a clef changes on the page")
  end)
end

test("clef changes: in the first bar of a part's second clip, the bars before keep their clef", function()
  T.start()
  local view = T.extension("notation")
  local part = paw.add_part({ name = "Violoncello" })
  part:add_clip({ start = 0, length = 8, name = "one", notes = bars({ { 48, 50 }, { 52, 53 } }) })
  local second = part:add_clip({ start = 8, length = 8, name = "two", notes = bars({ { 59, 57 }, { 48, 50 } }) })
  paw.flush()
  view:edit(second)
  keys("<localleader>Ctenor<CR>")
  local layout = require("notation.parts").score_layout()
  local model = require("notation.model")
  local clef = {}
  for i, m in ipairs(layout.measures) do
    clef[i] = m.clefs[1]
  end
  eq(table.concat(clef, " "), "bass bass tenor tenor", "the clefs of the bars")
  eq(model.text(layout), "h C3 h D3 | h E3 h F3 | h B3 h A3 | h C3 h D3", "the notes as they were")
end)

--- A flute over a cello that goes to the tenor clef in bar 2, in cells.
test("clef changes: a score in cells draws the change on the staff that has it", function()
  T.start()
  local view = T.extension("notation")
  local clips = {}
  for _, spec in ipairs({ { "Flute", { { 72, 74 }, { 76, 77 } } }, { "Violoncello", { { 48, 50 }, { 59, 57 } } } }) do
    clips[#clips + 1] =
      paw.add_part({ name = spec[1] }):add_clip({ start = 0, length = 8, name = spec[1], notes = bars(spec[2]) })
  end
  paw.flush()
  clefs(view, clips[2], { { 2, "tenor" } })
  paw.commands.exec("score all")
  paw.commands.exec("only")
  T.expect_screen("clef-change-in-a-score", 60, 24, { rows = { 1, 17 }, styles = false })
end)

--- The left hand goes to the treble clef in bar 2, in a panel for one staff.
test("clef changes: a low panel draws the change of the staff it shows", function()
  T.start()
  local view = T.extension("notation")
  local notes = bars({ { 48, 50 }, { 60, 62 } })
  for _, n in ipairs(bars({ { 72, 74 }, { 76, 77 } })) do
    notes[#notes + 1] = n
  end
  local clip = paw.add_part({ name = "Piano" }):add_clip({ start = 0, length = 8, name = "piano", notes = notes })
  paw.flush()
  clefs(view, clip, { { 2, "treble", "<C-j>" } })
  paw.commands.exec("only")
  T.expect_screen("clef-change-in-a-low-panel", 70, 16, { rows = { 1, 14 }, styles = false })
end)
