-- Tests of the score as lines to edit (`notation.staves`): moving between
-- staves, every edit going to the staff under the cursor as an ordinary
-- MIDI edit of its clip, selections and operators over several staves in
-- one undo step, Ex over staves, scores of a group or a selection, and
-- the pages to check, read only. Driven with real keys. Loaded by tests/suite.lua.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local paw = require("paw")
local api = paw.api
local keymap = paw.keymap

--- Four quarters a bar from `pitch` up the C major scale, for `bars` bars.
local function line(pitch, bars)
  local out, scale = {}, { 0, 2, 4, 5 }
  for b = 0, bars - 1 do
    for k = 0, 3 do
      out[#out + 1] = T.note(pitch + scale[k + 1], b * 4 + k, 1)
    end
  end
  return out
end

local keys = T.keys

--- A score of four instruments in three groups: flutes and a clarinet
--- (Woodwinds), a piano on a grand staff, a cello (Strings). Opened on the
--- first flute, the full score shown.
local function quartet()
  fresh()
  local view = T.extension("notation")
  local parts, clips = {}, {}
  local specs = {
    { "Flute 1", line(72, 4) },
    { "Flute 2", line(67, 4) },
    { "Clarinet", line(60, 4) },
    {
      "Piano",
      (function()
        local notes = line(72, 4)
        for _, n in ipairs(line(48, 4)) do
          notes[#notes + 1] = n
        end
        return notes
      end)(),
    },
    { "Violoncello", line(48, 4) },
  }
  for _, spec in ipairs(specs) do
    local t = paw.add_part({ name = spec[1] })
    t:add_device("synth")
    parts[spec[1]] = t
    clips[spec[1]] = t:add_clip({ start = 0, length = 16, name = spec[1], notes = spec[2] })
  end
  paw.groups.make({ parts["Flute 1"], parts["Flute 2"], parts["Clarinet"] }, "Woodwinds")
  paw.groups.make({ parts["Violoncello"] }, "Strings")
  paw.flush()
  api.undo_checkpoint()
  keymap.set_mode("n")
  view:edit(clips["Flute 1"])
  view.value, view.dots = 1, 0
  paw.commands.exec("score all")
  api.undo_checkpoint()
  return view, clips, parts
end

--- The part of the staff under the cursor.
local function active(view) return api.part_get(view:clip():get().part).name end

local function names(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    out[#out + 1] = paw.music.name(n.pitch) .. "@" .. n.start
  end
  return table.concat(out, " ")
end

local function count(clip) return #clip:notes() end

test(
  "a score's staves are lines: Ctrl-j Ctrl-k, ]] [[, ]s [s, [{ ]} move the cursor between them, with counts",
  function()
    local view = quartet()
    local F = view:frame()
    eq(#F.layout.staves, 6, "flutes, clarinet, the piano's two, the cello")
    eq(active(view), "Flute 1", "the open clip's staff is the active one")
    keys("<C-j>")
    eq(active(view), "Flute 2", "Ctrl-j: the staff below")
    keys("2<C-j>")
    eq(active(view) .. " " .. view:frame().base, "Piano 3", "a count: two staves on, the piano's upper staff")
    keys("<C-j>")
    eq(active(view) .. " " .. view:cursor_staff(), "Piano 2", "a grand staff's two are two staves: its lower one")
    keys("<C-k><C-k>")
    eq(active(view), "Clarinet", "Ctrl-k up into the instrument above")
    keys("]]")
    eq(active(view), "Piano", "]]: the next instrument")
    keys("]]")
    eq(active(view), "Violoncello", "a grand staff is one instrument")
    keys("3[[")
    eq(active(view), "Flute 2", "[[ with a count")
    keys("]s")
    eq(active(view), "Clarinet", "]s: the next in the group")
    keys("]s")
    eq(active(view), "Clarinet", "and not out of it")
    keys("[{")
    eq(active(view), "Flute 1", "[{: the group's first")
    keys("]}")
    eq(active(view), "Clarinet", "]}: its last")
    keys("]}")
    eq(active(view), "Piano", "again: the last of the group after")
    local text = table.concat(api.ui_snapshot(140, 60), "\n")
    T.ok(
      text:find("Piano", 1, true) and text:find("the full score, staff 4 of 6", 1, true),
      "the title names the active part and its staff"
    )
    T.ok(text:find("▶", 1, true), "a mark at the active staff's start")
  end
)

test("every edit in a score goes to the staff under the cursor, as an ordinary MIDI edit of its clip", function()
  local view, clips = quartet()
  local before = {}
  for name, clip in pairs(clips) do
    before[name] = names(clip)
  end
  keys("2]]")
  eq(active(view), "Clarinet", "on the clarinet")
  view:set(nil, 0)
  keys("x")
  eq(count(clips["Clarinet"]), 15, "x deleted one of the clarinet's notes")
  for _, name in ipairs({ "Flute 1", "Flute 2", "Piano", "Violoncello" }) do
    eq(names(clips[name]), before[name], name .. " is untouched")
  end
  keys("u")
  eq(names(clips["Clarinet"]), before["Clarinet"], "one undo puts it back")
  -- Entering notes by letter on the cello's staff.
  keys("]]]]")
  eq(active(view), "Violoncello", "on the cello, past the piano")
  view:set(nil, 12)
  keys("icdef<Esc>")
  local found = {}
  for _, n in ipairs(clips["Violoncello"]:notes()) do
    if n.start >= 12 then found[#found + 1] = paw.music.name(n.pitch) end
  end
  eq(table.concat(found, " "), "C3 D3 E3 F3", "the letters wrote the cello's MIDI, in its octave")
  eq(names(clips["Flute 1"]), before["Flute 1"], "the flute's clip is untouched")
  -- A popover on the active staff.
  keys("[[")
  view:set(nil, 0)
  paw.commands.exec("notation.dyn f")
  api.undo_checkpoint()
  local marks = (clips["Piano"]:get().meta.notation or {}).marks or {}
  eq(#marks, 1, "the dynamic is kept with the piano's clip")
  eq(((clips["Violoncello"]:get().meta.notation or {}).marks or {})[1], nil, "and not the cello's")
end)

test("a repeat written on one instrument is on the page of the score, and off on another takes it away", function()
  local view, clips = quartet()
  view:activate(clips["Violoncello"].id)
  view:set(nil, 2)
  keys("<localleader>b:|<CR>")
  eq(view:frame().layout.measures[1].barline, ":|", "the cello's repeat is the score's")
  view:activate(clips["Flute 1"].id)
  keys("<localleader>boff<CR>")
  eq(view:frame().layout.measures[1].barline, nil, "taken away from the flute's staff")
  eq(T.last_message(), "taken away: the end repeat of bar 1", "and named")
  keys("u")
  eq(view:frame().layout.measures[1].barline, ":|", "one undo brings it back")
end)

test("a key or a barline written on one staff of the score replaces the one of another staff", function()
  local view, clips = quartet()
  local function bar() return view:frame().layout.measures[2] end
  for _, name in ipairs({ "Flute 1", "Violoncello" }) do
    view:activate(clips[name].id)
    view:set(nil, 6)
    local flute = name == "Flute 1"
    keys("<localleader>k" .. (flute and "D" or "Eb") .. "<CR><localleader>b" .. (flute and "||" or ":|") .. "<CR>")
  end
  eq(bar().fifths, -3, "the key written last")
  eq(bar().barline, ":|", "the barline written last")
  view:activate(clips["Flute 1"].id)
  view:set(nil, 6)
  keys("<localleader>koff<CR>")
  eq(bar().fifths, 0, "off on any staff takes it away")
end)

--- The quartet with keys typed at bar 2 while only the clip of `name` holds
--- that bar: its sign is then in that clip alone, as in older projects.
local function signed(name, typed)
  local view, clips, parts = quartet()
  for other, clip in pairs(clips) do
    if other ~= name then clip.length = 4 end
  end
  view:edit(clips[name])
  keys(":2<CR>" .. typed)
  for _, clip in pairs(clips) do
    clip.length = 16
  end
  T.after(function() view.parts = nil end)
  return view, clips, parts
end

--- Each row: the instrument that has the sign and the keys of it, the part
--- that is shown, the keys at bar 2, and the key, barline and message after.
for _, case in ipairs({
  { "Violoncello", "<localleader>b:|<CR>", "Flute 1", "l<localleader>boff<CR>", 0, nil },
  { "Flute 1", "l<localleader>b:|<CR>", "Violoncello", "l<localleader>b||<CR>", 0, "||" },
  { "Flute 1", "<localleader>kD<CR>", "Violoncello", "<localleader>kEb<CR>", -3, nil },
  { "Violoncello", "<localleader>kD<CR>", "Flute 1", "<localleader>koff<CR>", 0, nil },
}) do
  test("a part view changes the sign of " .. case[1] .. ": " .. case[4], function()
    local view, clips = signed(case[1], case[2])
    view:edit(clips[case[3]])
    paw.commands.exec("part " .. case[3])
    keys(":2<CR>" .. case[4])
    local bar = view:frame().layout.measures[2]
    eq(bar.fifths or 0, case[5], "the key of the page")
    eq(bar.barline, case[6], "the barline of the page")
  end)
end

test("a key and a barline in a subproject go to its clips, not to those of the song", function()
  T.fresh()
  local view = T.extension("notation")
  local function long(pitch) return { start = 0, length = 8, notes = { T.note(pitch, 0, 4), T.note(pitch, 4, 4) } } end
  local flute = paw.add_part({ name = "Flute" }):add_clip(long(72))
  flute.length = 16
  local row = paw.add_part({ name = "Row" }).id
  local sub = paw.api.nest_add({ name = "Sub", length = 32 })
  paw.api.clip_add(row, { nest = sub, start = 8 })
  local inner = {}
  for i, pitch in ipairs({ 60, 64 }) do
    inner[i] = paw.part(paw.api.part_add({ name = "Inner " .. i, nest = sub })):add_clip(long(pitch))
  end
  paw.flush()
  paw.cursor.set_part(row)
  paw.cursor.set_beat(8)
  keys("znn")
  view:edit(inner[1])
  view:set(nil, 0)
  keys("<localleader>b:|<CR><localleader>kEb<CR>")
  eq(T.last_message(), "Eb major from bar 1 (3 flats)", "the bar as the page numbers it")
  local function signs(clip)
    local out = {}
    for i, m in ipairs(view.score_of(clip:get()).measures) do
      if m.key or m.barline then
        out[#out + 1] = i .. " " .. tostring(m.key and m.key.name) .. " " .. tostring(m.barline)
      end
    end
    return table.concat(out, ", ")
  end
  eq(
    { signs(inner[1]), signs(inner[2]), signs(flute) },
    { "1 Eb major :|", "1 Eb major :|", "" },
    "the signs of each clip"
  )
  eq(view:layout().measures[1].fifths, -3, "the key of the page")
  eq(paw.api.project_get().key, nil, "the project's key is the song's")
end)

test("the score follows the key and the time signatures of the song, and a preview is made once", function()
  local view, clips = quartet()
  local parts = require("notation.parts")
  local first = view:frame().layout
  paw.harmony.set_key("D")
  eq(view:frame().layout.fifths, 2, "the key of the song")
  paw.tempo.set_signature(2, 3, 4)
  eq(view:frame().layout.measures[2].length, 3, "a signature from bar 2")
  paw.harmony.set_key("C")
  paw.tempo.set_signature(2, 4, 4)
  eq(view:frame().layout.fifths, 0, "the key taken back")
  view:activate(clips["Violoncello"].id)
  view:set(nil, 4)
  view:frame()
  local made, was = 0, parts.score_layout
  T.after(function() parts.score_layout = was end)
  parts.score_layout = function(...)
    made = made + 1
    return was(...)
  end
  keys("<localleader>b")
  for _, key in ipairs({ "|", "|", "<CR>", "u" }) do
    keys(key)
    view:frame()
  end
  eq(made, 1, "one score made for the preview, the write and the undo")
  eq(#first.measures, #view:frame().layout.measures, "the score as before")
end)

test("an edit in a score of twelve staves reads the notes of its own clip alone", function()
  T.fresh()
  local view = T.extension("notation")
  local model = require("notation.model")
  local clip
  for i = 1, 12 do
    clip = paw.add_part({ name = "Violin " .. i }):add_clip({ start = 0, length = 8, notes = { T.note(72, 0, 4) } })
  end
  paw.flush()
  view:edit(clip)
  keys(":score all<CR>")
  view:frame()
  local read, was = 0, model.transcription
  T.after(function()
    model.transcription = was
    view.parts = nil
  end)
  model.transcription = function(...)
    read = read + 1
    return was(...)
  end
  view:set(35, 4)
  keys("i=4c<Esc>")
  view:frame()
  eq(read, 1, "a note")
  keys("<localleader>kEb<CR>")
  view:frame()
  eq(read, 1, "and a key in every part")
end)

test("a barline before the first bar of a clip says where it went", function()
  local view, clips = quartet()
  clips["Violoncello"].start = 16
  view:edit(clips["Violoncello"])
  view:set(nil, 0)
  keys("<localleader>b||<CR>")
  eq(T.last_message(), "a double barline at the end of bar 4, before this clip", "what is said")
  eq(view.score_of(clips["Flute 1"]:get()).measures[4].barline, "||", "the clip that holds bar 4")
end)

test("a key stays in the score when the part that it was written on is deleted", function()
  local view, clips, parts = signed("Violoncello", "<localleader>kD<CR>")
  view:edit(clips["Flute 1"])
  keys(":2<CR><localleader>kEb<CR>")
  parts["Flute 1"]:remove()
  paw.flush()
  view:edit(clips["Violoncello"])
  eq(view:layout().measures[2].fifths, -3, "the cello alone")
  paw.commands.exec("score all")
  eq(view:frame().layout.measures[2].fifths, -3, "the score")
end)

for _, case in ipairs({
  { ":3<CR><localleader>boff<CR>", 2 },
  { ":1,4notation.bar off<CR>", 3 },
}) do
  test("off takes a sign from a clip that does not hold the first bar: " .. case[1], function()
    local view, clips, parts = quartet()
    clips["Violoncello"].length = 8
    parts["Violoncello"]:add_clip({ start = 8, length = 8, notes = line(48, 2) })
    paw.flush()
    view:activate(clips["Flute 1"].id)
    keys(":" .. case[2] .. "<CR>l<localleader>b:|<CR>")
    eq(view:frame().layout.measures[case[2]].barline, ":|", "the end repeat")
    keys(case[1])
    eq(view:frame().layout.measures[case[2]].barline, nil, "taken away")
    eq(T.last_message(), "taken away: the end repeat of bar " .. case[2], "and named")
    eq(view.score_of(clips["Violoncello"]:get()).measures[2].barline, nil, "from the first clip of the cello")
  end)
end

test("two players share a staff with a clef change where only one has a clip", function()
  local view, clips = quartet()
  clips["Flute 2"].length = 8
  paw.commands.exec("staff.condense on")
  T.after(function() view.parts = nil end)
  view:activate(clips["Flute 1"].id)
  view:set(nil, 8)
  keys("<localleader>Calto<CR>")
  eq(#view:frame().layout.staves, 5, "the flutes still share a staff")
  eq(view:frame().layout.measures[3].clef_change[1], "alto", "which changes clef at bar 3")
end)

test("trim takes the empty bars from the end of every staff of the score", function()
  local view, clips = quartet()
  clips["Violoncello"].length = 32
  clips["Flute 1"].length = 24
  view:set(nil, 22)
  keys("<localleader>b||<CR>")
  local before = #view:frame().layout.measures
  paw.commands.exec("notation.trim")
  local after = #view:frame().layout.measures
  eq({ before, after }, { 8, 6 }, "the bars of the score, up to the flute's barline")
  eq(clips["Violoncello"]:get().length, 24, "the longest staff is trimmed")
end)

test("a clef change on a condensed staff is for both players", function()
  local view, clips = quartet()
  paw.commands.exec("staff.condense on")
  T.after(function() view.parts = nil end)
  view:set(nil, 4)
  keys("<localleader>Calto<CR>")
  eq(#view:frame().layout.staves, 5, "the flutes still share a staff")
  eq(view:frame().layout.measures[2].clef_change[1], "alto", "which changes clef at bar 2")
  keys("u")
  for _, name in ipairs({ "Flute 1", "Flute 2" }) do
    eq(view.score_of(clips[name]:get()).measures[2].clef, nil, name .. ": one undo takes it back")
  end
end)

test("Ctrl-j in insert mode goes on entering in the instrument below, and one undo takes both back", function()
  local view, clips = quartet()
  local flutes = names(clips["Flute 1"]) .. " / " .. names(clips["Flute 2"])
  view:set(nil, 0)
  keys("i=1a<Left><C-j>g<Esc>")
  eq(names(clips["Flute 1"]):sub(1, 9), "A4@0 C5@4", "the letter before it")
  eq(names(clips["Flute 2"]):sub(1, 9), "G4@0 G4@4", "the letter after it")
  keys("u")
  eq(names(clips["Flute 1"]) .. " / " .. names(clips["Flute 2"]), flutes, "both back")
end)

test(
  "a block over staves (Ctrl-v, Ctrl-j) deletes, moves and transposes on each staff's clip, one undo step",
  function()
    local view, clips = quartet()
    local before = {}
    for name, clip in pairs(clips) do
      before[name] = names(clip)
    end
    view:set(nil, 0)
    -- Bar 1 of the two flutes and the clarinet.
    keys("<C-v><C-j><C-j>3l")
    local sel = paw.selection.extent()
    T.ok(sel and sel.kind == "block", "a block")
    keys("x")
    eq(
      count(clips["Flute 1"]) .. " " .. count(clips["Flute 2"]) .. " " .. count(clips["Clarinet"]),
      "12 12 12",
      "bar 1 gone from each"
    )
    eq(names(clips["Piano"]), before["Piano"], "the piano is outside the block")
    keys("u")
    for _, name in ipairs({ "Flute 1", "Flute 2", "Clarinet" }) do
      eq(names(clips[name]), before[name], name .. ": one undo for the three")
    end
    -- V over staves takes them whole.
    keys("gg")
    view:set(nil, 0)
    keys("V2]]d")
    eq(
      count(clips["Flute 1"]) + count(clips["Flute 2"]) + count(clips["Clarinet"]),
      0,
      "V and 2]]: the woodwinds' staves whole"
    )
    keys("u")
    eq(names(clips["Clarinet"]), before["Clarinet"], "undone in one step")
    -- An operator on a block: up a step of the key on both flutes.
    view:activate(clips["Flute 1"].id)
    view:set(nil, 0)
    keys("<C-v><C-j>3lgU")
    eq(names(clips["Flute 1"]):sub(1, 7), "D5@0 E5", "the first flute a step up")
    eq(names(clips["Flute 2"]):sub(1, 7), "A4@0 B4", "the second too")
    eq(names(clips["Clarinet"]), before["Clarinet"], "the clarinet is outside it")
  end
)

test("a passage yanked from one staff pastes into another instrument's", function()
  local view, clips = quartet()
  view:set(nil, 4)
  keys("yib")
  keys("4]]")
  eq(active(view), "Violoncello", "on the cello")
  view:set(nil, 8)
  keys("P")
  local found = {}
  for _, n in ipairs(clips["Violoncello"]:notes()) do
    if n.start >= 8 and n.start < 12 then found[#found + 1] = paw.music.name(n.pitch) end
  end
  eq(table.concat(found, " "), "C5 D5 E5 F5", "the flute's bar in the cello's clip")
  eq(count(clips["Flute 1"]), 16, "and still in the flute's")
end)

test("Ex in a score: staves by number, by group, before or after the bars", function()
  local _, clips = quartet()
  local before = {}
  for name, clip in pairs(clips) do
    before[name] = names(clip)
  end
  paw.commands.exec("2 s3 d")
  api.undo_checkpoint()
  eq(count(clips["Clarinet"]), 12, ":2 s3 d deletes bar 2 of the third staff")
  eq(names(clips["Flute 1"]), before["Flute 1"], "and nothing else")
  keys("u")
  paw.commands.exec("s1,s2 1 d")
  api.undo_checkpoint()
  eq(
    count(clips["Flute 1"]) .. " " .. count(clips["Flute 2"]) .. " " .. count(clips["Clarinet"]),
    "12 12 16",
    "staves first, then bars"
  )
  keys("u")
  paw.commands.exec("1 Woodwinds notation.transpose 12")
  api.undo_checkpoint()
  eq(names(clips["Clarinet"]):sub(1, 6), "C5@0 D", "a group by name: the clarinet an octave up")
  eq(names(clips["Flute 2"]):sub(1, 6), "G5@0 A", "and the flutes")
  eq(names(clips["Violoncello"]), before["Violoncello"], "the strings are not woodwinds")
  keys("u")
  eq(names(clips["Flute 1"]), before["Flute 1"], "one undo for the group")
  paw.commands.exec("s1,s2 g/c5/d")
  api.undo_checkpoint()
  eq(
    count(clips["Flute 1"]) .. " " .. count(clips["Flute 2"]) .. " " .. count(clips["Clarinet"]),
    "12 12 16",
    ":s1,s2 g/c5/d: the C5s of the two flutes"
  )
  keys("u")
  paw.commands.exec("5 s3 d")
  api.undo_checkpoint()
  eq(count(clips["Clarinet"]), 16, "a bar past the clip's end holds nothing")
end)

test(
  ":score shows a group's score, or the arrange view's selected parts; a click on a staff makes it active",
  function()
    local view, clips, parts = quartet()
    paw.commands.exec("score Strings")
    eq(#view:frame().layout.staves, 1, "the strings' score: the cello alone")
    eq(active(view), "Violoncello", "and its staff active")
    paw.commands.exec("score all")
    -- The parts of a selection in the arrange view.
    paw.ui.focus("arrange")
    paw.cursor.set_part(parts["Clarinet"])
    keys("V")
    paw.cursor.set_part(parts["Piano"])
    paw.commands.exec("score selection")
    keymap.set_mode("n")
    eq(#view:frame().layout.units, 2, "the clarinet and the piano")
    paw.commands.exec("score all")
    -- A click on another staff in the terminal.
    view:activate(clips["Flute 1"].id)
    api.ui_snapshot(140, 60)
    local g = view.geometry
    local sys = g.systems[1]
    local placed = sys.measures[2]
    local y = sys.rows[6].above(4)
    view:on_mouse({ kind = "down", button = "left", x = placed.x + 2, y = y })
    eq(active(view), "Violoncello", "a click on the cello's staff")
  end
)

test("the pages to check before export are read only, and say so", function()
  local view, clips = quartet()
  paw.commands.exec("score.check")
  api.undo_checkpoint()
  view:set(nil, 0)
  keys("x")
  eq(count(clips["Flute 1"]), 16, "x deletes nothing")
  T.ok((paw.ui.message and paw.ui.message.text or ""):find("to check before export", 1, true), "and says why")
  paw.commands.exec("notation.bar ||")
  eq(view:frame().layout.measures[1].barline, nil, "a barline is not written")
  keys("zp")
  keys("x")
  eq(count(clips["Flute 1"]), 15, "zp back to editing")
end)

for _, case in ipairs({
  -- The key, and what `c` `d` `e` `f` typed in the part sound. A letter
  -- is the written key's (in D major for a part in B flat, `c` is C
  -- sharp), and the MIDI sounds that far below.
  { "Bb", "B3 C4 D4 E4" },
  { "A", "A3 B3 C4 D4" },
  { "F", "F3 G3 A3 B3" },
  { "Eb", "E3 F3 G3 A3" },
}) do
  local key, sounds = case[1], case[2]
  test(
    "a part in "
      .. key
      .. " is edited as written: the letters typed are written so, and its MIDI sounds at concert pitch",
    function()
      local view, clips = quartet()
      local clip = clips["Clarinet"]
      view:activate(clip.id)
      paw.commands.exec("staff.transpose " .. key)
      paw.commands.exec("part Clarinet")
      api.undo_checkpoint()
      eq(active(view), "Clarinet", "the shown part is the one edited")
      -- Bar 3 emptied, then the letters typed there from the part's C4.
      paw.commands.exec("3 s. d")
      api.undo_checkpoint()
      eq(#clip:notes(), 12, "bar 3 emptied")
      view:set(35 - view:frame().dstep, 8)
      keys("icdef<Esc>")
      local found = {}
      for _, n in ipairs(clip:notes()) do
        if n.start >= 8 and n.start < 12 then found[#found + 1] = paw.music.name(n.pitch) end
      end
      eq(table.concat(found, " "), sounds, "the clip's MIDI at concert pitch")
      local model = require("notation.model")
      local written = {}
      for _, m in ipairs(view:frame().layout.measures) do
        if m.number == 3 then
          -- On whichever staff: a low part may be on a grand staff.
          for _, evs in ipairs(m.staves) do
            for _, ev in ipairs(evs) do
              for _, n in ipairs(ev.notes or {}) do
                written[#written + 1] = model.name(n):sub(1, 1)
              end
            end
          end
        end
      end
      eq(table.concat(written, " "), "C D E F", "written in the part as typed")
      keys("u")
      eq(#clip:notes(), 12, "one undo takes the letters back")
      paw.commands.exec("staff.transpose off")
    end
  )
end

test(
  "a condensed staff: voice 2 is the second player, an edit where they play a2 is made for both, :score.split parts them",
  function()
    local view, clips = quartet()
    -- The flutes play the same in bar 4.
    local f2 = clips["Flute 2"]
    local notes = {}
    for _, n in ipairs(f2:notes()) do
      if n.start < 12 then
        notes[#notes + 1] = { pitch = n.pitch, start = n.start, length = n.length, velocity = 80 }
      end
    end
    for _, n in ipairs(line(72, 4)) do
      if n.start >= 12 then notes[#notes + 1] = n end
    end
    f2:set_notes(notes)
    api.undo_checkpoint()
    paw.commands.exec("staff.condense on")
    api.undo_checkpoint()
    local F = view:frame()
    eq(#F.layout.staves, 5, "the flutes share a staff")
    eq(F.layout.units[1].condensed[4], "a2", "bar 4 is a2")
    eq(active(view), "Flute 1", "voice 1 is the first flute")
    keys("]v")
    eq(active(view), "Flute 2", "]v: voice 2, the second flute")
    keys("[v")
    eq(active(view), "Flute 1", "and back")
    view:set(42, 12)
    keys("x")
    eq(
      count(clips["Flute 1"]) .. " " .. count(clips["Flute 2"]),
      "15 15",
      "x in an a2 bar: the note gone from both players"
    )
    keys("u")
    eq(count(clips["Flute 1"]) .. " " .. count(clips["Flute 2"]), "16 16", "one undo for both")
    view:set(42, 12)
    paw.commands.exec("score.split")
    api.undo_checkpoint()
    eq(view:frame().layout.units[1].condensed[4], "div.", "split: two voices, though the same")
    view:set(42, 12)
    keys("x")
    eq(count(clips["Flute 1"]) .. " " .. count(clips["Flute 2"]), "15 16", "an edit there is the first player's alone")
    paw.commands.exec("staff.condense off")
  end
)

test(":help notation-scores finds the score's section, and :help :score the command", function()
  T.extension("notation")
  local tag = paw.help.lookup("notation-scores")
  eq(
    tag and (tag.source.name .. " " .. tag.name),
    "notation/doc/reference.md notation-scores",
    "the reference's section"
  )
  eq(paw.help.lookup(":score") ~= nil, true, "the command")
end)

test(
  "a staff is every clip of its part: pasted clips in a row, a gap as rests, the cursor and edits going to the clip there",
  function()
    fresh()
    local view = T.extension("notation")
    local violin = paw.add_part({ name = "Violin" })
    violin:add_device("synth")
    -- Four one-bar clips, as pasted in the arrange view, the fourth after a bar of nothing.
    local clips = {}
    for i, at in ipairs({ 0, 4, 8, 16 }) do
      clips[i] = violin:add_clip({ start = at, length = 4, name = "v" .. i, notes = line(72 + 2 * (i - 1), 1) })
    end
    local cello = paw.add_part({ name = "Violoncello" })
    cello:add_clip({ start = 0, length = 20, name = "vc", notes = line(48, 5) })
    paw.flush()
    api.undo_checkpoint()
    keymap.set_mode("n")
    view:edit(clips[1])
    view:choose(1)
    paw.commands.exec("score all")
    api.undo_checkpoint()
    local F = view:frame()
    eq(#F.layout.units[1].clips, 4, "the violin's staff shows its four clips")
    local model = require("notation.model")
    local function bar(i)
      local out = {}
      for _, ev in ipairs(F.layout.measures[i].staves[1]) do
        for _, n in ipairs(ev.notes or {}) do
          out[#out + 1] = model.name(n)
        end
      end
      return table.concat(out, " ")
    end
    eq(bar(1), "C5 D5 E5 F5", "bar 1 from the first clip")
    eq(bar(3), "E5 F#5 G#5 A5", "bar 3 from the third")
    eq(bar(4), "", "bar 4, where no clip plays, rests")
    eq(bar(5), "F#5 G#5 Bb5 B5", "bar 5 from the fourth")
    -- The cursor goes on from clip to clip.
    view:set(nil, 3)
    keys("l")
    eq(view.clip_id, clips[2].id, "l past the first clip's end: into the second")
    keys("h")
    eq(view.clip_id .. "@" .. view.beat, clips[1].id .. "@3", "h back from the second clip's start: into the first")
    keys("l")
    eq(view.clip_id .. "@" .. view.beat, clips[2].id .. "@0", "l on again into the second")
    keys("k")
    keys("x")
    eq(#clips[2]:notes() .. " " .. #clips[1]:notes(), "3 4", "x there deletes in the second clip")
    keys("u")
    keys("W")
    eq(view.clip_id, clips[3].id, "W into the third")
    keys("B")
    eq(view.clip_id, clips[2].id, "B back into the second")
    -- In the gap: what is entered goes into the clip before, which grows.
    view:activate(clips[3].id)
    view:set(nil, 4)
    keys("ic<Esc>")
    T.ok(clips[3]:get().length > 4, "the third clip grows into the gap")
    eq(#clips[3]:notes(), 5, "with the note entered there")
    keys("u")
    -- The part and MusicXML export are made of every clip.
    local P = require("notation.parts")
    local part = P.part_layout(violin.id)
    local notes = 0
    for _, m in ipairs(part.measures) do
      for _, evs in ipairs(m.staves) do
        for _, ev in ipairs(evs) do
          notes = notes + #(ev.notes or {})
        end
      end
    end
    eq(notes, 16, "the violin's part has the four clips' sixteen notes")
    local path = T.scratch .. "/pasted.musicxml"
    P.musicxml(path)
    local file = require("notation.musicxml").read(path)
    local written = 0
    for _, m in ipairs(file.parts[1].score.measures) do
      for _, entry in ipairs(m.voices or {}) do
        for _, ev in ipairs(entry.events) do
          if ev.kind == "chord" then written = written + #ev.notes end
        end
      end
    end
    eq(written, 16, "and so has its MusicXML")
  end
)
