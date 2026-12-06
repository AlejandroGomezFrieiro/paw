-- Nested regions (paw/regions.tl): a region inside another's time is its
-- child. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

local function said() return paw.ui.message and paw.ui.message.text or "" end

local start = T.start

--- Intro (bars 1-4), Chorus 2 (5-12) with Verse A (5-8) and Verse B
--- (9-12), Outro (13-16), and a mark Hit in Verse B. 4/4: a bar is 4 beats.
local function song()
  local add = paw.regions.add
  local r = {
    intro = add(0, 16, "Intro"),
    verse_a = add(16, 16, "Verse A"),
    chorus = add(16, 32, "Chorus 2"),
    verse_b = add(32, 16, "Verse B"),
    outro = add(48, 16, "Outro"),
    hit = paw.marks.add(40, { name = "Hit" }),
  }
  api.undo_checkpoint()
  return r
end

local function starts(...)
  local out = {}
  for i, name in ipairs({ ... }) do
    out[i] = tostring((paw.regions.find(name) or paw.marks.get(name)).beat)
  end
  return table.concat(out, " ")
end

test(
  "moving a region takes what is inside it and its key changes, a shorter one says what left it, and :region.remove moves them up",
  function()
    local start_options = paw.option.snapshot()
    do
      start()
      song()
      keys(":region.move Chorus 2 +2<CR>")
      eq(
        starts("Chorus 2", "Verse A", "Verse B", "Hit", "Intro"),
        "24 24 40 48 0",
        "two bars later, with what is inside"
      )
      keys("u")
      eq(starts("Chorus 2", "Verse A", "Verse B", "Hit"), "16 16 32 40", "one undo step puts them all back")
      keys(":region.move! Chorus 2 +2<CR>")
      eq(starts("Chorus 2", "Verse A", "Verse B"), "24 16 32", "the bang moves the region alone")
    end
    do
      paw.option.restore(start_options)
      start()
      song()
      api.project_set({ key_changes = { { beat = 0, key = "C major" }, { beat = 20, key = "D minor" } } })
      api.undo_checkpoint()
      local function key_beats()
        local out = {}
        for _, k in ipairs(api.project_get("key_changes")) do
          out[#out + 1] = k.key .. "@" .. k.beat
        end
        return table.concat(out, " ")
      end
      keys(":region.move Chorus 2 +2<CR>")
      eq(
        key_beats(),
        "C major@0 D minor@28",
        "the key change in the chorus goes two bars later, the one before it stays"
      )
      eq(
        said(),
        "moved the region “Chorus 2” at 7.1.00, with 3 marks and regions, and 1 key change inside",
        "the message"
      )
      keys("u")
      eq(key_beats(), "C major@0 D minor@20", "one u puts it back")
      keys(":region.move! Chorus 2 +2<CR>")
      eq(key_beats(), "C major@0 D minor@20", "the bang leaves the key changes")
    end
    do
      paw.option.restore(start_options)
      start()
      local r = song()
      keys(":region.set id=" .. r.chorus.id .. " length=24<CR>")
      eq(said(), "Verse B is no longer inside Chorus 2", "the message")
      eq(paw.regions.parent(r.verse_b.id), nil, "it is at the top level now")
    end
    do
      paw.option.restore(start_options)
      start()
      local r = song()
      keys(":region.remove Chorus 2<CR>")
      eq(paw.regions.depth(r.verse_a.id), 1, "Verse A is at the top level")
      keys("u")
      keys(":region.remove! Chorus 2<CR>")
      eq(
        #paw.regions.list() .. " " .. tostring(paw.marks.get("Hit") ~= nil),
        "2 true",
        "Intro and Outro stay, and the mark"
      )
    end
  end
)

--- How many times paw made the tree of regions.
local function trees_made()
  for _, s in ipairs(require("paw.derived").stats()) do
    if s.name == "regions.tree" then return s.made end
  end
end

test(
  "regions nest by time, overlapping ones are siblings, and the tree is made again only after a change of a region",
  function()
    local start_options = paw.option.snapshot()
    do
      start()
      local r = song()
      eq(#paw.regions.tree(), 3, "three regions at the top")
      eq(paw.regions.parent(r.verse_a.id).name, "Chorus 2", "the region made first still goes inside the larger one")
      local bass = paw.add_part({ name = "Bass" })
      bass:add_clip({ start = 16, length = 4 })
      bass:add_clip({ start = 36, length = 4 })
      paw.cursor.set_part(bass)
      api.undo_checkpoint()
      paw.cursor.set_beat(17)
      keys("dar")
      eq(#bass:clips(), 1, "dar: the innermost region, Verse A")
      keys("u")
      keys("d2ar")
      eq(#bass:clips(), 0, "d2ar: the region around it, Chorus 2")
      keys("u")
      keys("]r")
      eq(paw.cursor.beat, 32, "]r from Verse A: Verse B, at the same level")
      keys("[r")
      eq(paw.cursor.beat, 16, "[r: Verse A again")
      paw.cursor.set_beat(4)
      keys("2]r")
      eq(paw.cursor.beat, 48, "2]r from the Intro: the Outro, two regions on at the top level")
      keys("<Space>fr")
      local lines = paw.pick.state().matches
      eq(
        lines[2]:match("^Chorus 2") ~= nil and lines[3]:match("^  Verse A") ~= nil,
        true,
        "the list indents a region under the one around it:\n" .. table.concat(lines, "\n")
      )
      keys("<Esc>")
    end
    do
      paw.option.restore(start_options)
      start()
      paw.regions.add(0, 36, "Intro")
      local pre = paw.regions.add(24, 24, "Pre")
      eq(paw.regions.parent(pre.id), nil, "Pre is not inside the Intro")
      eq(paw.regions.around(30).name, "Pre", "where both are, the later one")
    end
    do
      paw.option.restore(start_options)
      start()
      song()
      local clip = paw.add_part({ name = "Bass" }):add_clip({ start = 0, length = 4 })
      api.undo_checkpoint()
      eq(#paw.regions.tree(), 3, "three regions at the top")
      local made = trees_made()
      clip:add_note({ pitch = 40, start = 0, length = 1 })
      api.undo_checkpoint()
      -- The events of the edit come, as at the end of a key.
      paw.flush()
      eq(#paw.regions.tree(), 3, "the same tree after a note edit")
      eq(trees_made(), made, "a note edit does not make the tree again")
      paw.regions.add(64, 16, "Coda")
      api.undo_checkpoint()
      eq(#paw.regions.tree(), 4, "a new region is in the tree")
      eq(trees_made(), made + 1, "made again once")
      keys("u")
      eq(#paw.regions.tree(), 3, "u takes the region away")
      eq(trees_made(), made + 1, "u gives back the tree of before without a make")
    end
  end
)

test(
  "a region scope's children are its regions, :export regions names files by path, and a named region leaves no selection",
  function()
    local start_options = paw.option.snapshot()
    do
      start()
      song()
      paw.regions.add(64, 16, "Chorus 3")
      local verse = paw.regions.add(64, 8, "Verse A")
      paw.add_part({ name = "Bass" })
      keys(":narrow Chorus 3<CR>")
      local names = {}
      for i, s in ipairs(paw.scope.children()) do
        names[i] = s.name
      end
      eq(table.concat(names, ", "), "Verse A", "the regions one level inside")
      keys(":narrow Verse A<CR>")
      eq(
        paw.scope.current().id .. " " .. paw.scope.breadcrumb(),
        verse.id .. " Song › Chorus 3 › Verse A",
        "the Verse A of Chorus 3"
      )
      keys(":widen!<CR>")
    end
    do
      paw.option.restore(start_options)
      start()
      T.tone("tone", 64)
      paw.project.tempo = 480
      song()
      paw.regions.add(48, 8, "Verse A")
      eq(paw.regions.find("Outro/Verse A").beat, 48, "a path of names finds a region when names repeat")
      local function planned(level)
        local out = {}
        for i, r in ipairs(paw.export.plan("regions level=" .. level).renders) do
          out[i] = r.file:match("[^/]+$")
        end
        return table.concat(out, ", ")
      end
      eq(
        planned("leaves"),
        "01 Intro.wav, 02 Chorus 2 - Verse A.wav, 03 Chorus 2 - Verse B.wav, 04 Outro - Verse A.wav",
        "the regions with none inside, named by their path"
      )
      eq(planned(1), "01 Intro.wav, 02 Chorus 2.wav, 03 Outro.wav", "level=1: the top level")
    end
    do
      paw.option.restore(start_options)
      start()
      local part = paw.add_part({ name = "Keys" })
      paw.cursor.set_part(part)
      paw.cursor.set_beat(16)
      api.undo_checkpoint()
      keys("v15l<Space>rn")
      keys("Bridge<CR>")
      eq(starts("Bridge") .. " " .. paw.keymap.mode, "16 n", "the region, and normal mode")
      eq(paw.selection.get(), nil, "no selection stays open")
      keys("40|v")
      local sel = paw.selection.extent()
      eq(sel.c0 .. "-" .. sel.c1, "156-157", "v starts a new selection at the cursor")
    end
  end
)
