local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

local function members()
  local sel = paw.selection.get()
  return sel and #sel.members or 0
end

test("v then m chooses the clip, and m adds the next one, with a message", function()
  local t = T.three_clips()
  local state = api.undo_current()
  keys("vm")
  eq(T.last_message(), "added a: 1 clip", "m on the cursor's clip makes a set of it")
  eq(paw.selection.get().family, "objects", "a set of things")
  keys("wm")
  eq(T.last_message(), "added b: 2 clips", "m adds the clip under the cursor")
  keys("m")
  eq(T.last_message(), "took out b: 1 clip", "m again takes it out")
  keys("m")
  eq(api.undo_current(), state, "a key that only changes the set makes no undo step")
  eq(T.screen(120, 40):find("VISUAL", 1, true) ~= nil, true, "the mode is VISUAL")
  keys("d")
  eq(T.layout(t), "c@8+4", "d deletes every clip of the set")
  keys("u")
  eq(
    T.last_message(),
    "undid removed the clip a (4 notes), removed the clip b (4 notes)",
    "in one undo step named by what it removed"
  )
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "which one u takes back")
end)

test("Backspace, comma and the member keys say what they did", function()
  T.three_clips()
  keys("vmwmwm")
  eq(members(), 3, "three clips")
  keys("[m")
  eq(T.last_message(), "b 2/3", "[m goes to the member before")
  eq(paw.cursor.beat, 4, "and puts the cursor on it")
  keys("]m")
  eq(T.last_message(), "c 3/3", "]m goes to the next member")
  keys("<BS>")
  eq(T.last_message(), "took out c: 2 clips left", "Backspace takes out the primary member")
  keys(",")
  eq(T.last_message(), "kept the primary: b", "comma keeps only the primary member")
  eq(members(), 1, "one clip is left")
  keys("<BS>")
  eq(paw.keymap.mode, "n", "Backspace on the last member ends visual mode")
end)

test("gv after comma gives back the whole set that comma cut", function()
  T.three_clips()
  keys("vmwmwm,")
  eq(members(), 1, "comma keeps one clip")
  keys("gv")
  eq(T.last_message(), "3 clips again", "gv in visual mode gives back the three clips")
  eq(members(), 3, "")
  keys("gv")
  eq(members(), 1, "and gv again the kept clip")
end)

test("m keeps the order of the kernel's set when two things start at one place", function()
  T.three_clips()
  local cursor
  local at = { a = 1, x = 1, b = 2, c = 3, z = 0 }
  local ids = { a = 1, x = 2, b = 3, c = 4, z = 5 }
  paw.selection.kind("splice-test", {
    view = "arrange",
    noun = "thing",
    plural = "things",
    at = function() return { kind = "splice-test", id = ids[cursor], owner = 0 } end,
    regions = function(refs)
      local out = {}
      for i, ref in ipairs(refs) do
        for name, id in pairs(ids) do
          if id == ref.id then
            out[i] = { view = "arrange", kind = "block", r0 = 0, r1 = 0, c0 = at[name], c1 = at[name] + 1 }
          end
        end
      end
      return out
    end,
    name = function(ref) return "thing " .. ref.id end,
  })
  T.after(function() paw.selection.kinds["splice-test"] = nil end)
  local function ref(name) return { kind = "splice-test", id = ids[name], owner = 0 } end
  paw.selection.set(paw.selection.objects("splice-test", { ref("a"), ref("x"), ref("b"), ref("c") }))
  local function both()
    local lua, kernel = {}, {}
    for _, m in ipairs(paw.selection.get().members) do
      lua[#lua + 1] = m.ref.id
    end
    local set = api.selection_open({ window = paw.layout.current().id })
    for _, m in ipairs(set.members) do
      kernel[#kernel + 1] = m.ref.id
    end
    return table.concat(lua, " ") .. " | " .. table.concat(kernel, " ")
  end
  cursor = "z"
  paw.selection.toggle()
  eq(both(), "5 1 2 3 4 | 5 1 2 3 4", "m adds a thing in the order that both keep")
  cursor = "x"
  paw.selection.toggle()
  eq(both(), "5 1 3 4 | 5 1 3 4", "m takes out the thing at the cursor in both")
end)

test("K describes the set and its primary member", function()
  T.three_clips()
  keys("vmwmK")
  local text = T.hover_text()
  eq(text:find("The selection", 1, true) ~= nil, true, "a float of the selection")
  eq(text:find("2 clips", 1, true) ~= nil, true, "with the count")
end)

test("m keeps a range, v starts another, and one operator acts on both", function()
  T.fresh()
  keys("<Esc><Esc>")
  paw.ui.focus("arrange")
  local a = paw.add_part({ name = "A" })
  local b = paw.add_part({ name = "B" })
  local c = paw.add_part({ name = "C" })
  paw.cursor.set_part(a)
  keys("Vm")
  eq(T.last_message(), "kept the range: 1 range", "m keeps the range that grows")
  keys("jjV")
  eq(members(), 2, "V starts a second range")
  keys("gc")
  eq(tostring(a.mute) .. tostring(b.mute) .. tostring(c.mute), "truefalsetrue", "gc mutes the parts of both ranges")
  keys("u")
  eq(tostring(a.mute) .. tostring(c.mute), "falsefalse", "one u takes back both")
end)

test("gv selects the last set again and says what is gone", function()
  local t = T.three_clips()
  keys("vmwm<Esc>")
  eq(paw.keymap.mode, "n", "Esc ends visual mode")
  keys("gv")
  eq(T.last_message(), "2 clips again", "gv gives back the set")
  eq(members(), 2, "with its clips")
  keys("<Esc>")
  paw.clip(api.clip_list(t.id)[2].id):remove()
  keys("gv")
  eq(T.last_message(), "1 of 2 clips again: 1 is gone", "and says when a clip is gone")
end)

test("the windows of one clip share its set while editor_follow is on", function()
  local t = T.three_clips()
  T.after(function() paw.opt.editor_follow = true end)
  for _, follow in ipairs({ true, false }) do
    paw.opt.editor_follow = follow
    keys("<Esc><Esc>")
    paw.ui.focus("arrange")
    paw.cursor.set_part(t)
    paw.cursor.set_beat(0)
    keys("<CR>")
    eq(paw.ui.focused, "pianoroll", "the roll edits the clip")
    keys("<C-w>v")
    keys("vmwm<Esc><C-w>w")
    keys("gv")
    eq(members(), follow and 2 or 0, "the other window has the set: " .. tostring(follow))
    keys("<Esc><C-w>o")
  end
end)

test("y, d and p on a set of two ranges in the arrange view keep every piece", function()
  local t = T.three_clips()
  keys("vemwwve")
  eq(members(), 2, "two ranges: clip a and clip c")
  keys("y")
  eq(T.last_message(), "yanked 2 ranges", "y says the count")
  local reg = paw.keymap.getreg()
  eq(reg.kind .. " " .. #reg.pieces, "pieces 2", "one register value with a piece for each range")
  eq(reg.pieces[2].beat, 8, "each with its offset from the first")
  keys("p")
  eq(T.last_message(), "pasted 2 pieces over 12 beats", "p in normal mode puts every piece")
  eq(T.layout(t), "a@0+4 a@4+4 c@8+4 c@12+4", "after the clip at the cursor, with the gap between them")
  keys("u")
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "one u takes the pieces back")
  keys("gvd")
  eq(T.layout(t), "b@4+4", "d deletes both ranges")
  eq(#paw.keymap.getreg().pieces, 2, "and keeps both in the register")
  keys("u")
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "one u takes both back")
  paw.cursor.set_beat(4)
  keys("vemwve")
  keys("p")
  eq(T.layout(t), "a@0+4 a@4+4 c@8+4", "p puts piece 1 into member 1 and piece 2 into member 2")
  eq(#paw.keymap.getreg().pieces, 2, "and what it replaced goes to the register as pieces")
  keys("u")
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "one u takes it back")
  paw.cursor.set_beat(0)
  keys("vey")
  paw.cursor.set_beat(4)
  keys("vemwve")
  keys("p")
  eq(T.layout(t), "a@0+4 a@4+4 a@8+4", "a register of one piece goes into each member")
  keys("u")
  paw.cursor.set_beat(0)
  keys("vemwvemwve")
  keys("y")
  keys("vemwve")
  keys("p")
  eq(T.last_message(), "the register has 3 pieces and the selection 2", "other counts refuse")
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "and change nothing")
end)

test("y, d and p on a set of two ranges in the piano roll keep every piece", function()
  local t = T.three_clips()
  keys("<CR>")
  local clip = paw.clip(api.clip_list(t.id)[1].id)
  keys("vemwwve")
  eq(members(), 2, "two ranges: notes 60 and 62")
  keys("y")
  eq(T.last_message(), "yanked 2 ranges", "y says the count")
  eq(#paw.keymap.getreg().pieces, 2, "a piece for each range")
  keys("gvd")
  eq(T.melody(clip), "61@1+1 63@3+1", "d deletes both ranges")
  eq(#paw.keymap.getreg().pieces, 2, "and keeps both in the register")
  keys("u")
  eq(T.melody(clip), "60@0+1 61@1+1 62@2+1 63@3+1", "one u takes both back")
  keys("0p")
  eq(T.last_message(), "pasted 2 pieces over 3 beats", "p in normal mode puts every piece")
  eq(
    T.melody(clip),
    "60@0+1 60@1+1 61@1+1 62@2+1 62@3+1 63@3+1",
    "after the note at the cursor, with the gap between them"
  )
  keys("u")
  eq(T.melody(clip), "60@0+1 61@1+1 62@2+1 63@3+1", "one u takes the pieces back")
end)

test("an operator without each reads the set, and the old fields of a region stop it", function()
  T.three_clips()
  local got
  paw.keymap.operator("g!", function(sel) got = sel.r0 end, { view = "arrange", desc = "Old" })
  T.after(function()
    for _, mode in ipairs({ "n", "x", "o" }) do
      paw.keymap.del("g!", { view = "arrange", mode = mode })
    end
  end)
  T.expect_error("operator got a selection: pass each = true or read sel.members")
  keys("g!ic")
  eq(got, nil, "the read stops the operator")
end)

test("a click on a clip makes a set of it in visual mode, and the keys of a set act on it", function()
  local t = T.three_clips()
  local act = paw.frontend.act
  local ids = {}
  for i, c in ipairs(api.clip_list(t.id)) do
    ids[i] = c.id
  end
  act.select_clip(ids[1], 0)
  eq(paw.keymap.mode, "x", "a plain click opens visual mode")
  eq(members(), 1, "with a set of the clip")
  keys("wwm")
  eq(T.last_message(), "added c: 2 clips", "m adds to the set that the click made")
  act.select_clip(ids[2], 4, "toggle")
  eq(paw.frontend.selection().chip, "3 clips 2/3", "Ctrl and a click adds, and the clip clicked is primary")
  T.expect_screen("clips-80", 80, 24, { rows = { 1, 6 } })
  T.expect_screen("clips-120", 120, 40, { rows = { 1, 6 } })
  keys("d")
  eq(T.layout(t), "", "d deletes the clips that the pointer and the keys chose")
  keys("u")
  act.select(t.id, 20)
  eq(paw.keymap.mode, "n", "a click on an empty lane ends visual mode")
end)

test("a click on a note makes a set of it, and the notes that the pointer chooses are note ids", function()
  local t = T.three_clips()
  keys("<CR>")
  local clip = api.clip_list(t.id)[1].id
  local act = paw.frontend.act
  act.select_note(clip, 1, "only")
  eq(paw.keymap.mode, "x", "a plain click opens visual mode")
  act.select_note(clip, 3, "add")
  eq(paw.frontend.selection().chip, "2 notes 2/2", "Shift and a click adds a note")
  T.expect_screen("notes-80", 80, 24, { rows = { 1, 12 } })
  T.expect_screen("notes-120", 120, 40, { rows = { 1, 12 } })
  act.drag_notes(clip, 3, 1, 0)
  api.undo_checkpoint()
  eq(T.melody(paw.clip(clip)), "60@1+1 61@1+1 62@3+1 63@3+1", "a drag moves both")
  eq(members(), 2, "and the set keeps both: the ids stay")
  keys("<C-a>")
  eq(T.melody(paw.clip(clip)), "61@1+1 61@1+1 63@3+1 63@3+1", "a key acts on the notes that the drag moved")
end)

test("in the piano roll m chooses notes, and d deletes them as one step", function()
  local t = T.three_clips()
  keys("<CR>")
  eq(paw.ui.focused, "pianoroll", "the roll edits clip a")
  keys("vm")
  eq(T.last_message():match("^added .*: 1 note$") ~= nil, true, "m makes a set of the note: " .. T.last_message())
  keys("wm")
  eq(T.last_message():match(": 2 notes$") ~= nil, true, "and adds the next one: " .. T.last_message())
  keys("d")
  local clip = paw.clip(api.clip_list(t.id)[1].id)
  eq(T.melody(clip), "62@2+1 63@3+1", "d deletes both notes")
  keys("u")
  eq(T.last_message(), "undid removed 2 notes of a", "in one undo step named by what it removed")
  eq(T.melody(clip), "60@0+1 61@1+1 62@2+1 63@3+1", "which one u takes back")
end)

test("a set of notes follows a note that an edit of its clip moves, and its undo", function()
  local t = T.three_clips()
  keys("<CR>")
  local clip = api.clip_list(t.id)[1].id
  local act = paw.frontend.act
  act.select_note(clip, 1, "only")
  act.select_note(clip, 3, "add")
  eq(paw.frontend.selection().at.c0, 2, "the primary member is the note at beat 2")
  api.clip_note_set(clip, 3, { start = 3.5 })
  paw.flush()
  api.undo_checkpoint()
  eq(paw.frontend.selection().at.c0, 3.5, "an edit of the clip moves it, and the set places it again")
  paw.undo()
  eq(paw.frontend.selection().at.c0, 2, "the undo puts it back, and the set places it again")
end)

test("a key on a set of notes that changes nothing places its notes at most once", function()
  T.three_clips()
  keys("<CR>vmwm")
  local kind = paw.selection.kinds.note
  local regions, count = kind.regions, 0
  kind.regions = function(refs)
    count = count + 1
    return regions(refs)
  end
  T.after(function() kind.regions = regions end)
  keys("K")
  T.screen(120, 40)
  eq(count <= 1, true, "a key that changes nothing, and its paint, place the set once: " .. count)
end)

--- The members of the set: the pitches of a set of notes, or the beats of
--- each range ("0-4 4-8").
local function set_text()
  local sel = paw.selection.get()
  if not sel then return "" end
  local out = {}
  for _, m in ipairs(sel.members) do
    if sel.family == "objects" and sel.kind == "note" then
      out[#out + 1] = tostring(math.floor(m.region.r0))
    else
      out[#out + 1] = string.format("%g-%g", m.region.c0, m.region.c1)
    end
  end
  return table.concat(out, " ")
end

--- Three clips, and the piano roll open on the first: notes 60 to 63, one a beat.
local function in_roll()
  local t = T.three_clips()
  keys("<CR>")
  return t
end

test("g/ and g! keep the notes of the set that a query finds or does not, and Tab completes a field", function()
  in_roll()
  keys("v4m")
  eq(set_text(), "60 61 62 63", "four notes")
  keys("g/pit<Tab>>=62<CR>")
  eq(T.last_message(), "kept 2 of 4 notes (pitch>=62)", "a test alone is a test of the notes, and Tab gave pitch")
  eq(set_text(), "62 63", "the two high notes stay")
  eq(paw.keymap.mode, "x", "in visual mode")
  T.expect_screen("keep-80", 80, 24, { rows = { 1, 12 } })
  T.expect_screen("keep-120", 120, 40, { rows = { 1, 12 } })
  keys("gv")
  eq(T.last_message(), "4 notes again", "gv in visual mode gives back the set before the keep")
  eq(set_text(), "60 61 62 63", "")
  keys("gv")
  eq(set_text(), "62 63", "and gv again the kept set")
  keys("g!pitch=63<CR>")
  eq(T.last_message(), "kept 1 of 2 notes (not pitch=63)", "g! keeps those that do not match")
  eq(set_text(), "62", "")
  keys("g/pitch>90<CR>")
  eq(T.last_message(), "no note matches pitch>90: the selection stays", "a query that keeps nothing")
  eq(set_text(), "62", "leaves the set as it was")
  eq(paw.keymap.mode, "x", "and visual mode")
end)

test("s selects the notes in each range that a query finds, all of them with nothing typed", function()
  in_roll()
  keys("v15l")
  eq(set_text(), "0-4", "a range of four beats")
  keys("spitch<=61<CR>")
  eq(T.last_message(), "selected 2 notes in 1 range", "the notes of the range that match")
  eq(set_text(), "60 61", "a set of notes")
  eq(paw.selection.get().family, "objects", "of things")
  keys("<Esc>0v7l")
  keys("s<CR>")
  eq(T.last_message(), "selected 2 notes in 1 range", "nothing typed takes every note of the range")
  eq(set_text(), "60 61", "")
end)

test("s on a set of clips takes the notes of the clips into the piano roll", function()
  T.three_clips()
  keys("vmwm")
  keys("spit<Tab>>=62<CR>")
  eq(
    T.last_message(),
    "selected 4 notes in 2 clips",
    "the notes in each clip that match, and Tab gave a field of a note"
  )
  eq(paw.ui.focused, "pianoroll", "in the piano roll, which edits both clips")
  eq(#T.chosen_refs(), 4, "")
end)

test("Alt-s splits a range at the bar lines, a count gives bars, and a meter change moves the lines", function()
  T.three_clips()
  keys("v11l")
  eq(set_text(), "0-12", "three bars")
  keys("<A-s>")
  eq(T.last_message(), "split into 3 ranges of 1 bar", "")
  eq(set_text(), "0-4 4-8 8-12", "one range a bar")
  T.expect_screen("split-80", 80, 24, { rows = { 1, 8 } })
  T.expect_screen("split-120", 120, 40, { rows = { 1, 8 } })
  keys("gv")
  eq(set_text(), "0-12", "gv in visual mode gives back the range before the split")
  keys("gv")
  keys("<Esc>0v11l2<A-s>")
  eq(T.last_message(), "split into 2 ranges of 2 bars", "")
  eq(set_text(), "0-8 8-12", "two bars, then the bar that is left")
  keys("<Esc>")
  api.signature_set(4, 3, 4)
  paw.flush()
  keys("0v11l<A-s>")
  eq(set_text(), "0-4 4-7 7-10 10-12", "bars of three beats after the change")
end)

test("Alt-S splits by a note value on the swing, and a pattern keeps notes by their order", function()
  in_roll()
  keys("v3l<A-S>1/8<CR>")
  eq(T.last_message(), "split into 2 ranges of 1/8", "")
  eq(set_text(), "0-0.5 0.5-1", "two eighths")
  keys("<Esc>")
  paw.opt.swing = 75
  keys("0v3l<A-S>1/8<CR>")
  eq(set_text(), "0-0.75 0.75-1", "the swing moves the second line")
  paw.opt.swing = 50
  keys("<Esc>0v15l<A-S>x...<CR>")
  eq(T.last_message(), "split into 4 ranges by x...", "on the grid of the window, from each bar line")
  eq(set_text(), "0-0.25 1-1.25 2-2.25 3-3.25", "")
  keys("<Esc>0v4m<A-S>x.<CR>")
  eq(T.last_message(), "kept 2 of 4 notes by x.", "a pattern keeps notes by their order")
  eq(set_text(), "60 62", "")
  keys("<A-S>bar<CR>")
  eq(T.last_message(), "split works on ranges; press s first to take the notes", "other splits refuse on notes")
  eq(set_text(), "60 62", "and the set stays")
end)

test("the commands of a set: keep, keep!, split, primary and '<,'>select", function()
  in_roll()
  keys("v4m:selection.keep pitch>60<CR>")
  eq(set_text(), "61 62 63", "selection.keep")
  keys(":selection.keep! pitch=62<CR>")
  eq(set_text(), "61 63", "selection.keep!")
  keys(":selection.primary<CR>")
  eq(T.last_message(), "kept the primary: D#4", "selection.primary")
  eq(set_text(), "63", "")
  keys("<Esc>0v15l:selection.split bar<CR>")
  eq(set_text(), "0-4", "selection.split: one bar")
  eq(T.last_message(), "split into 1 range of 1 bar", "one range, one word")
  keys(":selection.split 0bar<CR>")
  eq(T.last_message(), "`0bar`: a piece needs a length above 0", "a split into nothing refuses")
  eq(set_text(), "0-4", "and the set stays")
  keys(":select pitch=60|63<CR>")
  eq(T.last_message(), "selected 2 notes in 1 range", "'<,'>select selects in the set")
  eq(set_text(), "60 63", "")
end)
