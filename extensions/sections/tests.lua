-- Tests for the sections extension; run by tests/suite.lua.
local T = ...
local test, eq, near = T.test, T.eq, T.near
local paw = require("paw")
local api = paw.api

local function load()
  if not paw.ext.loaded.sections then paw.ext.load("extensions/sections") end
  return require("sections")
end

local keys = T.keys

--- Where a part's clips are, in time order: "a@0+8 b@8+8".
local function layout(t)
  local list = api.clip_list(t.id)
  table.sort(list, function(a, b)
    if a.start ~= b.start then return a.start < b.start end
    return a.name < b.name
  end)
  for i, c in ipairs(list) do
    list[i] = string.format("%s@%g+%g", c.name, c.start, c.length)
  end
  return table.concat(list, " ")
end

--- The sections as "Intro@0 Verse@8".
local function names(S)
  local out = {}
  for i, s in ipairs(S.list()) do
    out[i] = s.name .. "@" .. s.start
  end
  return table.concat(out, " ")
end

--- A lane's points as "0:-60 16:0".
local function points(lane)
  local out = {}
  for i, p in ipairs(api.lane_points(lane.id)) do
    out[i] = string.format("%g:%g", p[1], p[2])
  end
  return table.concat(out, " ")
end

--- A song of four sections of two bars (Intro, Verse, Chorus, Outro). Part
--- A has a clip per section named after it; part B one long pad from beat 4
--- to 28 whose note at each beat is pitch 60 + beats into the pad; part A
--- has volume automation.
local function song()
  T.fresh()
  local S = load()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.focus("arrange")
  local a = paw.add_part({ name = "A" })
  local b = paw.add_part({ name = "B" })
  for i, name in ipairs({ "i", "v", "c", "o" }) do
    a:add_clip({ name = name, start = (i - 1) * 8, length = 8, notes = { { pitch = 50 + i, start = 0, length = 1 } } })
  end
  local notes = {}
  for beat = 0, 23 do
    notes[#notes + 1] = { pitch = 60 + beat, start = beat, length = 1 }
  end
  b:add_clip({ name = "pad", start = 4, length = 24, notes = notes })
  local lane = a:automate("volume")
  lane:set_points({ { 0, -60 }, { 16, 0 }, { 24, -6 } })
  for i, name in ipairs({ "Intro", "Verse", "Chorus", "Outro" }) do
    S.add(name, (i - 1) * 8)
  end
  paw.cursor.set_part(a)
  paw.cursor.set_beat(0)
  paw.opt.grid, paw.opt.ripple = 1, "off"
  api.undo_checkpoint()
  paw.flush()
  return S, a, b, lane
end

--- The first note of the clip of a part that starts at a beat.
local function first_note(t, start)
  for _, c in ipairs(t:clips()) do
    if math.abs(c.start - start) < 1e-9 then
      local list = c:notes()
      table.sort(list, function(x, y) return x.start < y.start end)
      return list[1] and string.format("%d@%g", list[1].pitch, list[1].start)
    end
  end
end

test("sections: stored in the project, through undo, save and load", function()
  local S = song()
  eq(names(S), "Intro@0 Verse@8 Chorus@16 Outro@24", "added in order")
  local regions = {}
  for _, r in ipairs(paw.regions.list()) do
    regions[#regions + 1] = string.format("%s@%g+%g", r.name, r.beat, r.length)
  end
  eq(table.concat(regions, " "), "Intro@0+8 Verse@8+8 Chorus@16+8 Outro@24+8", "each section is a region")
  eq(S.list()[4].finish, 32, "the last section runs to the end of the project")
  eq(S.at(10).name, "Verse", "the section a beat lies in")
  eq(S.find("cho").name, "Chorus", "found by the start of a name")
  local changes = 0
  local handle = paw.on("sections.changed", function() changes = changes + 1 end)
  S.rename("Verse", "Verse 1")
  S.remove("Outro")
  api.undo_checkpoint()
  paw.flush()
  eq(names(S), "Intro@0 Verse 1@8 Chorus@16", "renamed and removed")
  eq(S.list()[3].finish, 32, "Chorus now runs to the end")
  eq(changes, 1, "one event for one change")
  paw.undo()
  paw.flush()
  eq(names(S), "Intro@0 Verse@8 Chorus@16 Outro@24", "undone")
  eq(changes, 2, "undo reports the change too")
  paw.redo()
  paw.flush()
  eq(names(S), "Intro@0 Verse 1@8 Chorus@16", "redone")
  T.fails(function() S.add("Again", 8) end, "starts there already", "two sections at a beat")
  local path = T.scratch .. "/sections"
  paw.project.save(path)
  paw.project.new()
  paw.flush()
  eq(names(S), "", "a new project has none")
  paw.project.load(path)
  paw.flush()
  eq(names(S), "Intro@0 Verse 1@8 Chorus@16", "loaded back")
  eq(changes, 5, "new and load report the change")
  paw.off(handle)
end)

test("sections: ]] and [[ move between starts, alone and after operators", function()
  local S, a, b = song()
  keys("]]")
  eq(paw.cursor.beat, 8, "]] goes to the next section")
  keys("2]]")
  eq(paw.cursor.beat, 24, "2]] goes two on")
  keys("]]")
  eq(paw.cursor.beat, 32, "past the last section, to the end of the project")
  paw.cursor.set_beat(20)
  keys("[[")
  eq(paw.cursor.beat, 16, "[[ goes to the start of this section")
  keys("[[")
  eq(paw.cursor.beat, 8, "and again to the one before")
  paw.cursor.set_beat(10)
  keys("d]]")
  eq(layout(a), "i@0+8 v@8+2 c@16+8 o@24+8", "d]] deletes up to the next section, on the cursor's part")
  eq(layout(b), "pad@4+24", "and nowhere else")
  paw.undo()
  paw.cursor.set_beat(12)
  keys("v[[d")
  eq(layout(a), "i@0+8 v@13+3 c@16+8 o@24+8", "v[[ selects back to the section start, and the cursor's cell too")
  eq(#S.list(), 4, "deleting time leaves the markers")
end)

test("sections: is and as with operators and in visual mode", function()
  local S, a, b = song()
  paw.cursor.set_beat(10)
  keys("dis")
  eq(layout(a), "i@0+8 c@16+8 o@24+8", "dis empties the section on part A")
  eq(layout(b), "pad@4+4 pad@16+12", "and on part B, cutting the pad at its edges")
  paw.undo()
  paw.cursor.set_beat(10)
  keys("yis")
  local value = paw.keymap.getreg()
  eq(value.kind .. " " .. value.length .. " " .. #value.rows, "range 8 2", "yis yanks the section on every part")
  paw.cursor.set_beat(10)
  keys("glis")
  eq(paw.transport.loop_start .. "-" .. paw.transport.loop_end, "8-16", "glis loops the section")
  eq(paw.transport.loop_enabled, true, "and turns looping on")
  paw.cursor.set_beat(18)
  paw.keymap.feed("vis")
  local sel = paw.selection.extent()
  eq(string.format("%d-%d %g-%g", sel.r0, sel.r1, sel.c0, sel.c1), "1-2 16-24", "vis selects the section on every part")
  paw.keymap.feed("<Esc>")
  paw.cursor.set_beat(2)
  keys("d2is")
  eq(layout(a), "c@16+8 o@24+8", "d2is takes two sections")
  paw.undo()
  -- A pickup: a section starting half way through a bar.
  paw.regions.set(S.find("Verse").id, { length = 6 })
  paw.regions.set(S.find("Chorus").id, { beat = 14, length = 10 })
  api.undo_checkpoint()
  paw.cursor.set_beat(15)
  keys("das")
  eq(layout(a), "i@0+8 v@8+4 o@24+8", "das widens the section to whole bars")
end)

test("sections: moving a section past its neighbour, on every part, as one undo step", function()
  local S, a, b, lane = song()
  local cutoff = b:add_device("synth"):automate("cutoff")
  cutoff:set_points({ { 8, 300 }, { 16, 3000 } })
  api.undo_checkpoint()
  paw.cursor.set_beat(9)
  keys("<localleader>SL")
  eq(points(cutoff), "8:300 8:3000 16:3000 16:300 24:3000", "a device parameter's automation moves too")
  eq(names(S), "Intro@0 Chorus@8 Verse@16 Outro@24", "the markers swap")
  eq(layout(a), "i@0+8 c@8+8 v@16+8 o@24+8", "part A's clips swap")
  eq(layout(b), "pad@4+4 pad@8+8 pad@16+8 pad@24+4", "part B's pad is cut at the edges and its pieces swap")
  eq(first_note(b, 8), "72@0", "the chorus's notes moved with it")
  eq(first_note(b, 16), "64@0", "and the verse's")
  eq(points(lane), "0:-60 8:-30 8:0 16:-6 16:-30 24:0 24:-6", "the automation moves with its section")
  near(api.lane_value_at(lane.id, 12), -3, 1e-9, "the chorus sounds as it did")
  eq(paw.cursor.beat, 16, "the cursor goes with the section")
  eq(paw.ui.message.text, "moved Verse after Chorus, now bars 5 to 6: 2 clips on 2 parts and 1 region", "the message")
  paw.undo()
  eq(names(S), "Intro@0 Verse@8 Chorus@16 Outro@24", "one undo puts the markers back")
  eq(layout(a) .. " | " .. layout(b), "i@0+8 v@8+8 c@16+8 o@24+8 | pad@4+24", "and every clip")
  eq(points(lane), "0:-60 16:0 24:-6", "and the automation")
  paw.cursor.set_beat(24)
  keys("<localleader>SH")
  eq(names(S), "Intro@0 Verse@8 Outro@16 Chorus@24", "\\SH moves it earlier")
  eq(layout(a), "i@0+8 v@8+8 o@16+8 c@24+8", "with its clips")
  paw.undo()
  paw.cursor.set_beat(0)
  keys("2<localleader>SL")
  eq(names(S), "Verse@0 Chorus@8 Intro@16 Outro@24", "a count moves it further")
  keys(".")
  eq(names(S), "Verse@0 Chorus@8 Outro@16 Intro@24", ". does it again")
end)

test("sections: duplicate, delete closing the gap, insert elsewhere", function()
  local S, a, b, lane = song()
  paw.cursor.set_beat(17)
  keys("<localleader>S&")
  eq(names(S), "Intro@0 Verse@8 Chorus@16 Chorus@24 Outro@32", "duplicated after itself")
  eq(layout(a), "i@0+8 v@8+8 c@16+8 c@24+8 o@32+8", "on part A")
  eq(layout(b), "pad@4+20 pad@24+8 pad@32+4", "and part B, cut only where the time changes")
  eq(first_note(b, 24), "72@0", "the copy has the notes")
  eq(points(lane), "0:-60 16:0 24:-6 24:0 32:-6", "and the automation")
  eq(paw.ui.message.text, "repeated Chorus after itself, bars 7 to 8: 2 clips on 2 parts and 1 region", "the message")
  paw.undo()
  eq(layout(a) .. " | " .. layout(b), "i@0+8 v@8+8 c@16+8 o@24+8 | pad@4+24", "one undo")

  paw.cursor.set_beat(9)
  paw.marks.add(10, { name = "fill" })
  paw.regions.add(10, 2, "Break")
  api.project_set({ key = "C major", key_changes = { { beat = 12, key = "A minor" }, { beat = 16, key = "C major" } } })
  api.undo_checkpoint()
  keys("<localleader>Sd")
  eq(names(S), "Intro@0 Chorus@8 Outro@16", "delete closes the gap")
  eq(layout(a), "i@0+8 c@8+8 o@16+8", "on part A")
  eq(layout(b), "pad@4+4 pad@8+12", "and part B")
  eq(points(lane), "0:-60 8:-30 8:0 16:-6", "the automation closes up too")
  eq(
    paw.ui.message.text,
    'deleted Verse, bars 3 to 4, with 1 mark, 1 region and 1 key change, into register ": 2 clips on 2 parts, and the song after it moved 2 bars earlier',
    "the message"
  )
  -- Put it back before the Outro: the register brings clips, automation and marker.
  paw.cursor.set_beat(17)
  keys("<localleader>SP")
  eq(names(S), "Intro@0 Chorus@8 Verse@16 Outro@24", "\\SP inserts it before this section")
  eq(layout(a), "i@0+8 c@8+8 v@16+8 o@24+8", "on part A")
  eq(layout(b), "pad@4+4 pad@8+8 pad@16+8 pad@24+4", "and part B")
  eq(first_note(b, 16), "64@0", "with the verse's notes")
  eq(
    paw.ui.message.text,
    "put Verse before Outro: 2 clips on 2 parts. The register holds no tempo, meter or key yet.",
    "the message says what the register does not hold"
  )
  paw.undo()
  paw.undo()
  eq(names(S), "Intro@0 Verse@8 Chorus@16 Outro@24", "both undone")

  -- A copy of the Intro after the Outro, chosen by name.
  paw.cursor.set_beat(25)
  keys(":section.copy Intro after=true<CR>")
  eq(names(S), "Intro@0 Verse@8 Chorus@16 Outro@24 Intro@32", "a copy inserted after the outro")
  eq(layout(a), "i@0+8 v@8+8 c@16+8 o@24+8 i@32+8", "with its clip")
  eq(layout(b), "pad@4+24 pad@36+4", "the copy holds the part of the pad that was in the intro")
end)

test("sections: a copy of a section keeps a note whole across an inner edge of a comp", function()
  local _, a = song()
  local clip = a:clips()[1]
  clip:set_notes({ { pitch = 60, start = 1, length = 2 } })
  paw.takes.new(clip.id)
  clip:set_notes({ { pitch = 72, start = 0, length = 8 } })
  paw.takes.comp(a.id, 1, 0, 2)
  api.undo_checkpoint()
  paw.cursor.set_beat(1)
  keys("<localleader>S&")
  for _, start in ipairs({ 0, 8 }) do
    for _, c in ipairs(a:clips()) do
      if c.start == start then
        local n = paw.notes.as_played(c:notes(), c:get())[1]
        eq(
          n.pitch .. "@" .. n.start .. "+" .. n.length,
          "60@1+2",
          "the note of take 1 plays whole in the piece at " .. start
        )
      end
    end
  end
end)

test("sections: a move of a section cuts a stretched audio clip where its sound is", function()
  local S, a = song()
  local file = T.steady_wav(T.scratch .. "/sections-stretched.wav", 3, 0.25)
  local c = paw.add_part({ name = "C" })
  local clip = c:add_clip({ file = file, start = 4, length = 8, name = "s" })
  clip.stretch = 2
  api.undo_checkpoint()
  paw.cursor.set_part(a)
  paw.cursor.set_beat(9)
  keys("<localleader>SL")
  eq(names(S), "Intro@0 Chorus@8 Verse@16 Outro@24", "the verse moves after the chorus")
  eq(layout(c), "s@4+4 s@16+4", "the clip is cut at the edge of the verse and its piece moves")
  for _, piece in ipairs(c:clips()) do
    if piece.start == 16 then
      near(piece.offset, 1, 1e-9, "four beats at half speed: the piece plays from second 1 of its file")
      eq(piece.stretch, 2, "and keeps its stretch")
    end
  end
end)

test("sections: commands and keys to add, rename, remove and go to", function()
  local S = song()
  paw.cursor.set_beat(28)
  keys("<localleader>SaBridge<CR>")
  eq(names(S), "Intro@0 Verse@8 Chorus@16 Outro@24 Bridge@28", "\\Sa asks for a name")
  eq(S.find("Outro").finish, 28, "the section that held the cursor ends there")
  eq(paw.ui.message.text, "added the section Bridge, bar 8", "the message")
  keys("<localleader>Sr<C-u>Middle 8<CR>")
  eq(S.current().name, "Middle 8", "\\Sr renames the section at the cursor")
  keys("<localleader>Sx")
  eq(names(S), "Intro@0 Verse@8 Chorus@16 Outro@24", "\\Sx removes the section")
  eq(
    paw.ui.message.text,
    "removed the section Middle 8: Outro runs to bar 8 now, and the clips stay",
    "the section before runs on"
  )
  paw.cmd("section.add", { "Solo", at = 4 })
  eq(S.at(5).name, "Solo", "section.add at=")
  paw.cmd("section.goto", { "chorus" })
  eq(paw.cursor.beat, 16, "section.goto by name")
  -- First as it is without the picker, which is put back at the end.
  local real_pick = paw.pick
  paw.pick = nil
  paw.cursor.set_beat(0)
  keys("<localleader>Ss")
  keys("Out<Tab><CR>")
  eq(paw.cursor.beat, 24, "without a picker, ,Ss asks for a name with completion")
  keys("<C-o>")
  eq(paw.cursor.beat, 0, "and <C-o> comes back")
  -- With a picker, the list goes there.
  local seen
  paw.pick = function(opts) seen = opts end
  local ok, err = pcall(function()
    keys("<localleader>Ss")
    eq(seen and seen.title, "Go to section", "the picker is used when there is one")
    eq(#seen.items, 5, "with every section")
    eq(seen.items[3].start, 8, "each with its start")
    seen.on_choose(seen.items[3])
    eq(paw.cursor.beat, 8, "choosing jumps there")
  end)
  paw.pick = nil
  if not ok then error(err, 0) end
  paw.cmd("section.list")
  local screen = table.concat(api.ui_snapshot(100, 30), "\n")
  eq(screen:find("Chorus", 1, true) ~= nil, true, "section.list shows them")
  paw.keymap.feed("q")
  paw.ui.close()
  paw.pick = real_pick
end)

--- The song of a bridge in small: Intro and Breakdown of 4 bars in 4/4 at
--- 100 bpm and in C major, a Bridge of 4 bars in 6/8 at 78 bpm and in A
--- minor with a mark, and an Outro. Part A has a clip in each section,
--- part B one in the Bridge. The cursor is in the Bridge.
local function bridge_song()
  T.fresh()
  local S = load()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.focus("arrange")
  local a = paw.add_part({ name = "A" })
  local b = paw.add_part({ name = "B" })
  for _, c in ipairs({ { "i", 0, 16 }, { "k", 16, 16 }, { "g", 32, 12 }, { "o", 44, 16 } }) do
    a:add_clip({ name = c[1], start = c[2], length = c[3], notes = { { pitch = 60, start = 0, length = 1 } } })
  end
  b:add_clip({ name = "h", start = 32, length = 12, notes = { { pitch = 64, start = 0, length = 1 } } })
  paw.project.tempo = 100
  paw.tempo.set(32, 78)
  paw.tempo.set(44, 100)
  -- Bar 9 is beat 32; in 6/8 a bar is 3 beats, so bar 13 is beat 44.
  paw.tempo.set_signature(9, 6, 8)
  paw.tempo.set_signature(13, 4, 4)
  paw.harmony.set_key("C major")
  api.project_set({ key_changes = { { beat = 32, key = "A minor" }, { beat = 44, key = "C major" } } })
  paw.marks.add(35, { name = "riff" })
  for _, name in ipairs({ "Intro", "Breakdown", "Bridge", "Outro" }) do
    S.add(name, ({ Intro = 0, Breakdown = 16, Bridge = 32, Outro = 44 })[name])
  end
  paw.cursor.set_part(a)
  paw.cursor.set_beat(33)
  paw.opt.grid, paw.opt.ripple = 1, "off"
  api.undo_checkpoint()
  paw.flush()
  return S, a, b
end

--- The time axis and what is on it: sections, clips of part A, tempo,
--- meter, keys and marks.
local function timeline(S, a)
  local out = { names(S), layout(a) }
  for _, p in ipairs(paw.tempo.points()) do
    out[#out + 1] = string.format("%g@%g", p.bpm, p.beat)
  end
  for _, p in ipairs(paw.tempo.signatures()) do
    out[#out + 1] = string.format("%d/%d@%g", p.num, p.den, p.beat)
  end
  for _, k in ipairs(paw.harmony.key_changes()) do
    out[#out + 1] = k.key .. "@" .. k.beat
  end
  for _, m in ipairs(paw.marks.list()) do
    out[#out + 1] = m.name .. "@" .. m.beat
  end
  return table.concat(out, " | ")
end

test(
  "sections: \\SH moves the bridge before the breakdown with its tempo, meter, key, mark and region, in one undo step",
  function()
    local S, a = bridge_song()
    local before = timeline(S, a)
    keys("<localleader>SH")
    eq(
      timeline(S, a),
      "Intro@0 Bridge@16 Breakdown@28 Outro@44 | i@0+16 g@16+12 k@28+16 o@44+16 | 100@0 | 78@16 | 100@28"
        .. " | 4/4@0 | 6/8@16 | 4/4@28 | A minor@16 | C major@28 | riff@19",
      "the bridge plays at bar 5 as it played at bar 9"
    )
    eq(
      paw.ui.message.text,
      "moved Bridge before Breakdown, now bars 5 to 8: 2 clips on 2 parts, 1 mark and 1 region, with 78 bpm, 6/8 and A minor",
      "the message names what moved and what it brings"
    )
    keys("u")
    eq(timeline(S, a), before, "one u puts it all back")
    eq(paw.ui.message.text, "undid move section Bridge", "u names the step by the command")
  end
)

test("sections: a delete counts the length of the section in bars of its own meter", function()
  bridge_song()
  paw.cursor.set_beat(17)
  keys("<localleader>Sd")
  eq(
    paw.ui.message.text:match("the song after it moved (.*) earlier$"),
    "4 bars",
    "4 bars of 4/4, not counted in the 6/8 bars that come to its place: " .. paw.ui.message.text
  )
end)

test("sections: a move counts the clips whose data of extensions does not go with the pieces cut from them", function()
  bridge_song()
  local long = paw.add_part({ name = "Score" }):add_clip({ start = 0, length = 60 })
  api.clip_set(long.id, "meta", { score = { marks = 1 } })
  keys(":section.move Bridge before=Breakdown<CR>")
  eq(
    paw.ui.message.text:match("What extensions store.*"),
    "What extensions store on 1 clip, such as the marks of a score, did not go to the pieces cut from it",
    paw.ui.message.text
  )
end)

test("sections: a region that crosses an edge of a move stops it with a message that names the region", function()
  local S, a = bridge_song()
  paw.regions.add(40, 8, "Build")
  api.undo_checkpoint()
  local before = timeline(S, a)
  keys(":section.move Bridge before=Breakdown<CR>")
  eq(
    paw.ui.message.text,
    "cannot move Bridge: the region Build (bars 11 to 13) crosses its end. Move Build with :region.set, or move only the clips and lanes with :section.move!",
    "the refusal names the region and the ways on"
  )
  eq(timeline(S, a), before, "nothing changes")
end)

test(
  "sections: section.move! moves the clips and lanes of a section, and the tempo, meter, key and regions stay",
  function()
    local S, a = bridge_song()
    keys(":section.move! Bridge before=Breakdown<CR>")
    eq(
      paw.ui.message.text,
      "moved the clips and lanes of Bridge before Breakdown: 2 clips on 2 parts. The tempo, meter, key, marks and regions do not move",
      "the message says what stays"
    )
    eq(
      timeline(S, a),
      "Intro@0 Breakdown@16 Bridge@32 Outro@44 | i@0+16 g@16+12 k@28+16 o@44+16 | 100@0 | 78@32 | 100@44"
        .. " | 4/4@0 | 6/8@32 | 4/4@44 | A minor@32 | C major@44 | riff@35",
      "the clips moved, and the time axis stays"
    )
  end
)

test("sections: a project with the old list of sections gets regions for them once, beside its own regions", function()
  T.fresh()
  local S = load()
  paw.opt.section_level = 2
  paw.add_part({ name = "A" }):add_clip({ start = 0, length = 32 })
  paw.regions.add(0, 32, "Song")
  api.project_set("meta", { sections = { { name = "Verse", start = 8 }, { name = "Intro", start = 0 } } })
  api.undo_checkpoint()
  local path = T.scratch .. "/old-sections"
  paw.project.save(path)
  paw.project.load(path)
  paw.flush()
  eq(names(S), "Intro@0 Verse@8", "the old sections are regions inside Song")
  eq(S.find("Verse").finish, 32, "the last runs to the end of the project")
  eq(api.project_get().meta.sections, nil, "and the old list is gone")
  eq(paw.ui.message.text, "sections: the 2 sections of the old list are regions now (:w keeps them)", "the message")
  keys("u")
  eq(api.project_get().meta.sections, nil, "u does not bring the old list back")
  local regions = {}
  for _, r in ipairs(paw.regions.list()) do
    regions[#regions + 1] = string.format("%s@%g+%g", r.name, r.beat, r.length)
  end
  table.sort(regions)
  eq(table.concat(regions, " "), "Intro@0+8 Song@0+32 Verse@8+24", "and the regions stay")
end)

test("sections: the old list makes no second region where a region of its name starts", function()
  T.fresh()
  load()
  paw.add_part({ name = "A" }):add_clip({ start = 0, length = 34 })
  paw.regions.add(16, 16, "Outro")
  api.project_set("meta", { sections = { { name = "Outro", start = 16 } } })
  local path = T.scratch .. "/old-outro"
  paw.project.save(path)
  paw.project.load(path)
  paw.flush()
  local outros = 0
  for _, r in ipairs(paw.regions.list()) do
    if r.name == "Outro" then outros = outros + 1 end
  end
  eq(outros, 1, "one Outro, though the old list ran it to the end of the song")
end)

test("sections: a move refuses to put bars with no key where a key is, and says how to go on", function()
  local S = song()
  api.project_set({ key_changes = { { beat = 16, key = "A minor" } } })
  api.undo_checkpoint()
  local before = names(S)
  keys(":section.move Intro after=Chorus<CR>")
  eq(
    paw.ui.message.text,
    "cannot move Intro: bars 1 to 2 have no key. Set the key of the song first (:key at bar 1)",
    "the refusal names the bars"
  )
  eq(names(S), before, "nothing moves")
end)

test("sections: with section_level 2, the regions inside a region over the song are the sections", function()
  local S = song()
  paw.opt.section_level = 2
  paw.regions.add(0, 32, "Song")
  api.undo_checkpoint()
  eq(names(S), "Intro@0 Verse@8 Chorus@16 Outro@24", "the regions inside Song")
  paw.opt.section_level = 1
  eq(names(S), "Song@0", "and at level 1, Song")
end)

test("sections: the list in a window of its own goes to, renames and adds sections", function()
  local S = song()
  paw.canvas.open_view("sections")
  local cell = { w = 10, h = 20 }
  local painted = paw.canvas.paint("sections", 600, 200, { cell = cell, fresh = true })
  local text = {}
  for _, op in ipairs(painted.ops) do
    if op[1] == "m" then text[#text + 1] = op[6] end
  end
  text = table.concat(text, " ")
  eq(text:find("Verse", 1, true) ~= nil and text:find("Outro", 1, true) ~= nil, true, "it lists them: " .. text)
  for _, key in ipairs({ "j", "<CR>" }) do
    paw.canvas.key("sections", key)
  end
  eq(paw.cursor.beat, 8, "Enter goes to the Verse")
  eq(paw.canvas.open_views.sections ~= nil, true, "and the window stays open")
  -- A click on a row chooses it, a second goes there.
  local click = { kind = "down", x = 15, y = 2 * cell.h + 5, button = "left" }
  paw.canvas.pointer("sections", click)
  eq(paw.cursor.beat, 8, "one click chooses the Chorus")
  paw.canvas.pointer("sections", click)
  eq(paw.cursor.beat, 16, "a second goes there")
  for _, key in ipairs({ "r", "<C-u>", "H", "o", "o", "k", "<CR>" }) do
    paw.canvas.key("sections", key)
  end
  eq(names(S), "Intro@0 Verse@8 Hook@16 Outro@24", "r renames the one chosen")
  paw.cursor.set_beat(4)
  for _, key in ipairs({ "a", "P", "i", "c", "k", "<CR>" }) do
    paw.canvas.key("sections", key)
  end
  eq(names(S), "Intro@0 Pick@4 Verse@8 Hook@16 Outro@24", "a adds one at the cursor")
  paw.canvas.key("sections", "q")
  eq(paw.canvas.open_views.sections, nil, "q closes the window")
end, { tier = "window" })
