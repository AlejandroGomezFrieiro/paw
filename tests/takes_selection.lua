local T = ...
local api = paw.api
local eq = T.eq

local TPQ = paw.timegrid.TPQ

local function notes(pitch)
  local out = {}
  for i = 0, 7 do
    out[i + 1] = { pitch = pitch, start = i, length = 1 }
  end
  return out
end

--- Parts "A" and "B", each with a clip of eight beats that has two takes
--- (take 1 pitch 60, take 2 pitch 72, which plays), and a part "C" with a
--- clip without takes, in that order. The cursor is on the first beat of A.
local function parts_with_takes()
  T.start()
  paw.opt.zoom, paw.opt.grid = 1, 1
  local made = {}
  for _, name in ipairs({ "A", "B" }) do
    local part = paw.add_part({ name = name })
    local clip = part:add_clip({ name = name, start = 0, length = 8, notes = notes(60) })
    paw.takes.new(clip.id)
    clip:set_notes(notes(72))
    made[#made + 1] = part
  end
  local plain = paw.add_part({ name = "C" })
  plain:add_clip({ name = "C", start = 0, length = 8, notes = notes(60) })
  paw.ui.focus("arrange")
  paw.cursor.set_part(made[1])
  paw.cursor.set_tick(0)
  api.undo_checkpoint()
  return made[1], made[2], plain
end

local function clip_of(part) return part:clips()[1] end
local function takes_of(part) return (paw.takes.count(clip_of(part).id)) end
local function message() return paw.ui.messages[#paw.ui.messages].text end

--- The keys that select the clips of A, B and C by the kind of selection.
local selections = {
  { "linewise", "Vjj" },
  { "charwise", "vjjl" },
  { "blockwise", "<C-v>jjl" },
}

for _, case in ipairs(selections) do
  T.test(
    case[1] .. " selection across parts: :take.keep keeps the playing take of each clip with takes, as one undo step",
    function()
      local a, b, c = parts_with_takes()
      T.keys(case[2])
      T.keys(":take.keep<CR>")
      eq(paw.keymap.mode, "n", "visual mode ends")
      eq({ takes_of(a), takes_of(b) }, { 1, 1 }, "the clips are clips again")
      eq(clip_of(a):notes()[1].pitch, 72, "the playing take stays")
      eq(clip_of(c):notes()[1].pitch, 60, "the clip without takes is as it was")
      eq(message(), "kept the playing take of 2 clips", "the message counts the clips")
      T.keys("u")
      eq({ takes_of(a), takes_of(b) }, { 2, 2 }, "one u brings the takes of both back")
    end
  )
end

T.test(
  "]t [t, :take, :take.remove and :take.list over a selection act on each clip with takes as one undo step",
  function()
    local start_options = paw.option.snapshot()
    do
      local a, b = parts_with_takes()
      T.keys("Vjj]t")
      eq(paw.keymap.mode, "n", "visual mode ends")
      eq({ clip_of(a):notes()[1].pitch, clip_of(b):notes()[1].pitch }, { 60, 60 }, "both play take 1")
      eq(message(), "played the next take of 2 clips", "the message counts the clips")
      T.keys("u")
      eq({ clip_of(a):notes()[1].pitch, clip_of(b):notes()[1].pitch }, { 72, 72 }, "one u undoes both")
      paw.cursor.set_part(a)
      T.keys("Vjj[t")
      eq({ clip_of(a):notes()[1].pitch, clip_of(b):notes()[1].pitch }, { 60, 60 }, "[t steps back round")
    end
    do
      paw.option.restore(start_options)
      local a, b = parts_with_takes()
      api.clip_take_new(clip_of(b).id, "b3", "b4")
      T.keys("Vjj:take 3<CR>")
      eq(message(), "1 clip has no take 3", "the clips without take 3 are counted")
      eq(select(2, paw.takes.count(clip_of(b).id)), 3, "B plays its third take")
      eq(select(2, paw.takes.count(clip_of(a).id)), 2, "A plays as it did")
    end
    do
      paw.option.restore(start_options)
      local a, b = parts_with_takes()
      T.keys("Vjj:take.remove<CR>")
      eq({ takes_of(a), takes_of(b) }, { 1, 1 }, "one take is left in each")
      eq(clip_of(a):notes()[1].pitch, 60, "the other take plays")
      eq(message(), "threw away the playing take of 2 clips", "the message counts the clips")
      T.keys("u")
      eq({ takes_of(a), takes_of(b) }, { 2, 2 }, "one u brings both back")
    end
    do
      paw.option.restore(start_options)
      local a, b = parts_with_takes()
      T.keys("Vjj:take.list<CR>")
      T.until_(function() return paw.ui.float ~= nil end, "the list of takes opens")
      T.keys("<CR>")
      eq(paw.keymap.mode, "n", "visual mode ends")
      eq(
        { clip_of(a):notes()[1].pitch, clip_of(b):notes()[1].pitch },
        { 60, 60 },
        "the first take of the list plays in both"
      )
      eq(message(), "take 1 plays in 2 clips", "the message counts the clips")
    end
  end
)

T.test(
  "a selection over two parts or from a take lane reaches every clip with takes, and one with none says so",
  function()
    local start_options = paw.option.snapshot()
    do
      local a, b = parts_with_takes()
      paw.cursor.set_tick(2 * TPQ)
      T.keys("vjl")
      local sel = paw.selection.extent()
      local from, to = sel.c0, sel.c1
      T.keys(":take 1<CR>")
      eq(paw.keymap.mode, "n", "visual mode ends")
      for _, part in ipairs({ a, b }) do
        local out = {}
        for _, c in ipairs(part:clips()) do
          out[#out + 1] = c.start .. ":" .. c:notes()[1].pitch
        end
        eq(
          table.concat(out, " "),
          "0:72 " .. from .. ":60 " .. to .. ":72",
          "take 1 plays over the stretch on " .. part.name
        )
      end
      eq(
        message(),
        string.format("take 1 plays from %s to %s on 2 parts", paw.time.format(from), paw.time.format(to)),
        "the message says where"
      )
      T.keys("u")
      eq({ #a:clips(), #b:clips() }, { 1, 1 }, "one u undoes the comp on both parts")
    end
    do
      paw.option.restore(start_options)
      local a, b = parts_with_takes()
      T.keys("zaj")
      eq(paw.cursor.take(), 1, "the cursor is on a take lane")
      T.keys("vj:take.keep<CR>")
      eq(message(), "kept the playing take of 2 clips", "both clips are kept")
      eq({ takes_of(a), takes_of(b) }, { 1, 1 }, "the clips are clips again")
      T.keys("u")
      eq({ takes_of(a), takes_of(b) }, { 2, 2 }, "one u undoes it")
    end
    do
      paw.option.restore(start_options)
      local _, _, c = parts_with_takes()
      paw.cursor.set_part(c)
      T.keys("V:take.keep<CR>")
      eq(paw.keymap.mode, "n", "visual mode ends")
      eq(
        message(),
        "no clip in the selection has takes: record with the loop on, or `:take.new`",
        "the message says why"
      )
    end
  end
)
