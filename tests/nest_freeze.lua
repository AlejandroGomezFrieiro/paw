local T = ...
local api = paw.api
local test, eq, keys = T.test, T.eq, T.keys

local nests = dofile("tests/tools/nest_song.lua")(T)
local ffi = require("ffi")

local said = T.message

--- A note on each of sixteen beats, and a delay that rings on after them
--- and hears the tempo.
local function melody(part)
  local notes = {}
  for beat = 0, 15 do
    notes[beat + 1] = { pitch = 48 + beat, start = beat, length = 0.5 }
  end
  api.clip_add(part, { start = 0, length = 16, notes = notes })
  paw.part(part):add_device("synth", { attack = 0.001, release = 0.3 })
  paw.part(part):add_device("delay", { mix = 0.4, feedback = 0.5 })
end

local function sound() return T.render({ start = 0, tail = 1, bits = 16 }) end

--- The two renders sound, and no sample of 16 bits differs by more than
--- the rounding of the last bit.
local function same(before, after, what)
  local a, b = T.wav_data(before), T.wav_data(after)
  eq(#a, #b, what .. ": the length")
  eq(T.channel_peaks(before) > 0.05, true, what .. ": it sounds")
  local x, y = ffi.cast("const int16_t*", a), ffi.cast("const int16_t*", b)
  local most = 0
  for i = 0, #a / 2 - 1 do
    most = math.max(most, math.abs(x[i] - y[i]))
  end
  eq(most <= 1, true, ("%s: the samples differ by up to %d"):format(what, most))
end

--- The block `block` of the song again at the beat `start`.
local function again(block, start, length)
  local clip = api.clip_get(block)
  local id = api.clip_add(clip.part, { nest = clip.nest, start = start })
  api.clip_set(id, "length", length)
  return id
end

--- A part named `name` beside `part`, in its subproject.
local function beside(part, name) return api.part_add({ name = name, nest = api.part_get(part).nest }) end

--- Make the song of `case`, with `case.add` run on its blocks and its
--- innermost part, and go to that part with the keys. `case.add` can give
--- another part to freeze.
local function inside(case)
  local blocks, part = nests.song({ song = case.song, nests = case.nests, engine = true })
  melody(part)
  part = case.add and case.add(blocks, part) or part
  paw.flush()
  paw.cursor.set_beat(case.at[1])
  for _ = 2, #case.at do
    keys("znn")
  end
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  api.undo_checkpoint()
  return part, blocks
end

--- Freeze the part `part` by its name: the cursor can be on a block.
local function freeze(part)
  keys(":freeze " .. api.part_get(part).name .. "<CR>")
  T.settle()
end

local ONE = { { start = 16 } }
local OWN = { { start = 16, tempo = { { 0, 60 } } } }

--- Two blocks that each play the first 16 beats, at the beats 16 and 48.
local function twice(blocks)
  api.clip_set(blocks[1], "length", 16)
  again(blocks[1], 48, 16)
end

local AT = { 18, 2 }
local sounds = {
  { name = "two places with two tempos", song = { { 40, 60 } }, nests = ONE, at = AT, add = twice },
  {
    name = "two places with two meters",
    nests = ONE,
    at = AT,
    add = function(blocks)
      twice(blocks)
      paw.tempo.set_signature(13, 3, 4)
    end,
  },
  { name = "two places at the same time", nests = OWN, at = AT, add = function(blocks) again(blocks[1], 24, 32) end },
  {
    name = "a short block from beat 3.25 on",
    nests = { { start = 16, offset = 3.25 } },
    at = AT,
    add = function(blocks) api.clip_set(blocks[1], "length", 5.5) end,
  },
  {
    name = "a send",
    nests = ONE,
    at = AT,
    add = function(_, part)
      local room = beside(part, "Room")
      paw.part(room):add_device("delay", { mix = 1 })
      api.part_set(part, "sends", { { target = room, level = -6 } })
    end,
  },
  {
    name = "a group with its member",
    nests = ONE,
    at = AT,
    add = function(_, part)
      local bus = beside(part, "Bus")
      paw.part(bus):add_device("delay", { mix = 0.3 })
      api.part_set(part, "output", bus)
      return bus
    end,
  },
  {
    name = "one place live and one in a frozen block",
    nests = ONE,
    at = AT,
    add = function(blocks)
      twice(blocks)
      paw.flush()
      paw.freeze.freeze_block(blocks[1], { wait = true })
    end,
  },
}
for _, case in ipairs(nests.cases) do
  sounds[#sounds + 1] = case
end

for _, case in ipairs(sounds) do
  test("a frozen part in a subproject sounds as before the freeze: " .. case.name, function()
    local part = inside(case)
    local before = sound()
    freeze(part)
    eq(paw.freeze.state(part), "frozen", said())
    eq(paw.freeze.describe(part), "frozen, up to date")
    same(before, sound(), "frozen")
    keys("u")
    eq(paw.freeze.state(part), nil, "u plays it live")
    eq(T.wav_data(sound()) == T.wav_data(before), true, "u: sample for sample")
    keys("<C-r>")
    eq(paw.freeze.state(part), "frozen", "<C-r>")
    keys(":unfreeze " .. api.part_get(part).name .. "<CR>")
    eq(paw.freeze.state(part), nil, ":unfreeze plays it live")
    eq(T.wav_data(sound()) == T.wav_data(before), true, ":unfreeze: sample for sample")
  end)
end

--- A part that `part` sends to, to freeze.
local function send_into(_, part)
  local bus = beside(part, "Bus")
  paw.part(bus):add_device("delay", { mix = 0.9 })
  api.part_set(part, "sends", { { target = bus, level = -6 } })
  return bus
end

--- A part that ducks `part`.
local function side_chain(_, part)
  local kick = beside(part, "Kick")
  melody(kick)
  local duck = paw.part(part):add_device("compressor", { threshold = -40, ratio = 8 })
  duck:set_sidechain(paw.part(kick), { pre = false })
end

local EDGE =
  "%s cannot be frozen in a subproject: %s, and the file would not have it. Freeze the block of the subproject instead"
local refused = {
  {
    name = "a send into it",
    said = EDGE:format("Bus", "Inner 1 sends to Bus"),
    add = send_into,
  },
  {
    name = "a send out of a member of a group",
    said = EDGE:format("Bus", "Inner 1 sends to Room"),
    add = function(_, part)
      local bus, room = beside(part, "Bus"), beside(part, "Room")
      paw.part(room):add_device("delay", { mix = 1 })
      api.part_set(part, "output", bus)
      api.part_set(part, "sends", { { target = room, level = -6 } })
      return bus
    end,
  },
  {
    name = "a block on it",
    said = EDGE:format("Inner 1", "Inner 1 plays a block"),
    add = function(_, part)
      local nest = api.nest_add({ name = "Deep", length = 16 })
      melody(api.part_add({ name = "Deep part", nest = nest }))
      api.clip_add(part, { nest = nest, start = 2 })
    end,
  },
  {
    name = "a side-chain",
    said = EDGE:format("Inner 1", "a device of Inner 1 listens to Kick as its side-chain"),
    add = side_chain,
  },
  {
    name = "a device with a further output",
    said = EDGE:format("Inner 1", "a device of Inner 1 plays into Snare too"),
    add = function(_, part) paw.part(part):add_device("drums"):set_output(2, paw.part(beside(part, "Snare"))) end,
  },
  {
    name = "no block that plays it",
    silent = true,
    said = "no block plays Inner 1: put a block of Sub 1 in the song first",
    add = function(blocks) api.clip_set(blocks[1], "muted", true) end,
  },
  {
    name = "only a frozen block that plays it",
    said = "each block that plays Inner 1 is frozen, with its sound: unfreeze a block first",
    add = function(blocks)
      paw.flush()
      paw.freeze.freeze_block(blocks[1], { wait = true })
    end,
  },
  {
    name = "the devices of its row",
    said = "Inner 1 plays through the devices of Inner 1: freeze Inner 1 instead",
    add = function(blocks, part)
      for _, device in ipairs(api.part_get(part).devices) do
        api.device_remove(device)
      end
      paw.flush()
      paw.cursor.set_part(api.clip_get(blocks[1]).part)
      paw.cursor.set_beat(16)
      keys(":nest.outputs stems<CR>")
      for _, id in ipairs(api.part_list()) do
        if api.part_get(id).name == "Inner 1" then
          paw.part(id):add_device("synth", {})
          paw.cursor.set_part(id)
        end
      end
    end,
  },
}

for _, case in ipairs(refused) do
  test("a freeze in a subproject that would lose sound is refused and says why: " .. case.name, function()
    local part = inside({ nests = ONE, at = AT, add = case.add })
    local before = sound()
    T.expect_error("")
    freeze(part)
    eq(said(), case.said)
    eq(paw.freeze.state(part), nil, "it plays live")
    if not case.silent then eq(T.channel_peaks(before) > 0.05, true, "the song sounds") end
    eq(T.wav_data(sound()) == T.wav_data(before), true, "nothing changed")
  end)
end

--- The messages since `mark` that say a part plays live.
local function told_since(mark)
  local told = {}
  for _, message in ipairs(T.messages_since(mark)) do
    if message.text:find("plays live: ", 1, true) then told[#told + 1] = message.text end
  end
  return told
end

local LIVE = "Inner 1 plays live: its place in the song changed since its freeze (%s). `:freeze` renders it again"
--- Freeze a part of a subproject with stem rows, and then do what the
--- message says. Gives the message, and the renders before and after.
local function by_the_message(add)
  local part, blocks = inside({ nests = ONE, at = AT, add = add })
  local row = api.clip_get(blocks[1]).part
  local function on(id)
    paw.cursor.set_part(id)
    paw.cursor.set_beat(18)
  end
  keys("zw")
  on(row)
  keys(":nest.outputs stems<CR>")
  local function render() return T.render({ start = 0, ["end"] = 80, tail = 0, bits = 16 }) end
  local before = render()
  local stem
  for _, id in ipairs(api.part_list()) do
    if api.part_get(id).name == api.part_get(part).name then stem = id end
  end
  on(stem)
  keys("znn")
  T.expect_error("")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  freeze(part)
  local message = said()
  keys("zw")
  on(stem)
  keys(":nest.outputs master<CR>")
  on(row)
  keys(":freeze<CR>")
  T.settle()
  eq(said(), "frozen: the block of Sub 1 · its devices rest; `:unfreeze` plays them again")
  return message, before, render()
end

local STEMS = "%s cannot be frozen in a subproject: %s, and the file would not have it. "
  .. "Give the subproject one row with `:nest.outputs master` in the song, then freeze its block"
local stems = {
  {
    name = "a side-chain",
    said = STEMS:format("Inner 1", "a device of Inner 1 listens to Kick as its side-chain"),
    add = side_chain,
  },
  { name = "a send", said = STEMS:format("Bus", "Inner 1 sends to Bus"), add = send_into },
}

for _, case in ipairs(stems) do
  test("the refusal of a freeze under stem rows says what keeps the sound: " .. case.name, function()
    local message, before, after = by_the_message(case.add)
    eq(message, case.said)
    same(before, after, "after the message is done")
  end)
end

local moved = {
  { name = "a block is muted", changed = "blocks", edit = "~" },
  { name = "a block is removed", changed = "blocks", edit = "dic" },
  { name = "a block is put in another place", changed = "blocks", edit = "yic0p" },
  { name = "the bars of a block move with !", changed = "blocks", edit = ":5,8m! 12<CR>" },
  {
    name = "bars with a tempo move before a block with !",
    changed = "tempo, blocks",
    edit = ":tempo 90 at 17<CR>:17,18m! 1<CR>",
  },
  { name = "the tempo of the song", changed = "tempo", edit = ":tempo 90<CR>" },
  { name = "a subproject gets its own tempo", changed = "tempo, blocks", edit = ":nest.time own<CR>:tempo 70<CR>" },
}

for _, row in ipairs(moved) do
  test("a frozen part whose place in the song changes plays live and says so: " .. row.name, function()
    local part, blocks = inside({ nests = ONE, at = AT, add = twice })
    freeze(part)
    keys("zw")
    paw.cursor.set_part(api.clip_get(blocks[1]).part)
    paw.cursor.set_beat(48)
    local mark, start = T.message_mark(), api.undo_current()
    keys(row.edit)
    paw.flush()
    eq(told_since(mark), { LIVE:format(row.changed) }, "told one time")
    eq(paw.freeze.state(part), nil, "it plays live")
    local live = sound()
    paw.freeze.unfreeze(part)
    paw.flush()
    same(live, sound(), "live, with no sound of the file")
    keys("u")
    while paw.freeze.state(part) == nil and api.undo_current() > start do
      keys("u")
    end
    eq(paw.freeze.state(part), "frozen", "u puts the place back, and the file plays")
  end)
end

test(":freeze of a part whose freeze rests renders it at its new place", function()
  local part, blocks = inside({ nests = ONE, at = AT, add = twice })
  freeze(part)
  api.clip_set(blocks[1], "start", 20)
  paw.flush()
  local live = sound()
  freeze(part)
  eq(paw.freeze.state(part), "frozen", "it plays the new file")
  same(live, sound(), "frozen again")
  eq(#api.clip_list(part), 2, "the old file is not beside it")
  api.clip_set(blocks[1], "start", 24)
  paw.flush()
  keys(":unfreeze Inner 1<CR>")
  eq(#api.clip_list(part), 1, ":unfreeze takes a freeze that rests away")
end)

--- Save the song, run `change` on its folder, and open it again. Gives the
--- part inside the subproject.
local function saved(name, change)
  local dir = T.scratch .. "/" .. name
  os.execute("rm -rf '" .. dir .. "'")
  paw.project.save(dir)
  if change then change(dir) end
  paw.project.new()
  paw.open(dir)
  T.settle()
  for _, id in ipairs(api.part_list({ all = true })) do
    if api.part_get(id).name == "Inner 1" then return id end
  end
end

test("a song with a frozen part in a subproject opens again with the same sound", function()
  local part = inside({ nests = OWN, at = AT })
  freeze(part)
  local before = sound()
  part = saved("nest-freeze")
  eq(paw.freeze.describe(part), "frozen, up to date")
  eq(T.wav_data(sound()) == T.wav_data(before), true, "sample for sample")
end)

test(
  "a freeze in a subproject that has no places in the song plays live, and paw says so when the song opens",
  function()
    local part = inside({ nests = OWN, at = AT })
    local before = sound()
    freeze(part)
    local mark = T.message_mark()
    part = saved("nest-freeze-old", function(dir)
      os.execute("grep -rl places '" .. dir .. "' > '" .. T.scratch .. "/files'")
      for file in T.read_file(T.scratch .. "/files"):gmatch("[^\n]+") do
        T.write_file(file, (T.read_file(file):gsub('"places"', '"was"'):gsub('"blocks": *"%x+",?', "")))
      end
    end)
    local why = "its frozen file was not made for its place in the song. `:freeze` renders it again"
    eq(told_since(mark), { "Inner 1 plays live: " .. why }, "told one time")
    eq(paw.freeze.state(part), nil, "it plays live")
    same(before, sound(), "it is not silent")
    eq(paw.freeze.describe(part), "live: " .. why, "K")
  end
)

test("a block that is frozen over a frozen part has its sound one time", function()
  local part, blocks = inside({ nests = ONE, at = AT })
  local before = sound()
  freeze(part)
  keys("zw")
  paw.cursor.set_part(api.clip_get(blocks[1]).part)
  paw.cursor.set_beat(18)
  keys(":freeze<CR>")
  T.settle()
  eq(said(), "frozen: the block of Sub 1 · its devices rest; `:unfreeze` plays them again")
  eq(paw.freeze.describe(part), nil, "the part has nothing to play")
  T.near(T.channel_peaks(sound()), T.channel_peaks(before), 1e-3, "one time")
  keys(":unfreeze<CR>")
  eq(paw.freeze.state(part), "frozen", "the file of the part plays again")
  same(before, sound(), "after")
end)

--- Freeze the part inside the subproject of `inside`, and `more` others
--- beside it. Gives the block, and a mark in the messages.
local function frozen_many(more)
  local part, blocks = inside({ nests = ONE, at = AT })
  local parts = { part }
  for i = 1, more do
    parts[i + 1] = beside(part, "More " .. i)
    api.clip_add(parts[i + 1], { start = 0, length = 4, notes = {} })
  end
  for _, id in ipairs(parts) do
    paw.freeze.freeze(id, { wait = true })
  end
  paw.flush()
  return blocks[1], T.message_mark()
end

local named = {
  { more = 1, names = "Inner 1 in Sub 1 and More 1 in Sub 1" },
  { more = 2, names = "Inner 1 in Sub 1, More 1 in Sub 1 and More 2 in Sub 1" },
  { more = 4, names = "Inner 1 in Sub 1, More 1 in Sub 1, More 2 in Sub 1 and 2 more" },
}
for _, row in ipairs(named) do
  test("paw names at most three of the parts whose freeze rests, out of " .. row.more + 1, function()
    local block, mark = frozen_many(row.more)
    api.clip_set(block, "start", 20)
    paw.flush()
    local told = T.messages_since(mark)
    local why = " play live: their place in the song is not that of their frozen files. `:freeze` renders each again"
    eq(told[#told].text, row.names .. why)
  end)
end

test(":unfreeze takes the freeze of a part away that no block plays any more", function()
  local part, blocks = inside({ nests = ONE, at = AT })
  freeze(part)
  api.clip_remove(blocks[1])
  paw.flush()
  keys(":unfreeze Inner 1<CR>")
  eq(said(), "unfrozen: Inner 1")
  eq(#api.clip_list(part), 1, "the clip of the file is gone")
  keys("u")
  eq(#api.clip_list(part), 2, "u brings it back")
end)

test("a frozen part that leaves its subproject plays live and says why", function()
  local part, blocks = inside({ nests = ONE, at = AT })
  freeze(part)
  keys("zw")
  paw.cursor.set_part(api.clip_get(blocks[1]).part)
  paw.cursor.set_beat(18)
  local mark = T.message_mark()
  keys(":nest.promote<CR>")
  paw.flush()
  eq(told_since(mark), {
    "Inner 1 plays live: its frozen file was made in a subproject. `:freeze` renders it again",
  })
end)
