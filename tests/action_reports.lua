-- Each action that changes the project says what it changed: its own
-- message, or the words of its undo step when it gave none. A key goes
-- through the input of the kernel, which opens the report of its turn.

local T = ...
local test, eq = T.test, T.eq
local paw = require("paw")
local api = paw.api

--- A key of the test that changes the volume of Bass and says nothing.
local function silent_volume()
  paw.keymap.set("<F9>", function() api.part_set(paw.part("Bass").id, { volume = -6 }) end, { desc = "test" })
  T.after(function() paw.keymap.del("<F9>") end)
end

--- Synth and Delay on Bass, in the inspector with the cursor on the first
--- device, bypassed or not.
local function inspector_devices(bypass)
  return function()
    local part = paw.part("Bass")
    for _, kind in ipairs({ "synth", "delay" }) do
      part:add_device(kind).bypass = bypass
    end
    api.undo_checkpoint()
    paw.ui.show("devices")
    paw.ui.focus("inspector")
    paw.ui.views:get("inspector").row = 1
  end
end

local ROWS = {
  { "gcG over the devices in the inspector", inspector_devices(false), "gcG", "bypassed Synth, Delay on Bass" },
  { "gcG over bypassed devices", inspector_devices(true), "gcG", "Synth, Delay on Bass play again" },
  { "<A-j> on a part", nil, "<A-j>", "Bass moved down to row 2 of 3" },
  { "<A-k> on the first part", nil, "<A-k>", "Bass is on row 1 of 3 already" },
  { "an action with no message", silent_volume, "<F9>", "Bass volume -6.0 dB (was 0.0 dB)" },
}

test("each key that changes the project gives a message of its own", function()
  for _, row in ipairs(ROWS) do
    local what, setup, keys, want = row[1], row[2], row[3], row[4]
    T.start({ parts = { { name = "Bass" }, { name = "Drums" }, { name = "Keys" } } })
    T.keys("gg")
    if setup then setup() end
    T.input(keys)
    eq(api.message_shown() and api.message_shown().text, want, what)
  end
end)

test("an edit that an edit.before handler refuses says so in place of what the key changed", function()
  T.start({ parts = { { name = "Bass" } } })
  T.keys("gg")
  silent_volume()
  local id = paw.on("edit.before", function() return false, "the volume stays" end)
  T.after(function() paw.off(id) end)
  T.input("<F9>")
  eq(paw.part("Bass").volume, 0, "the volume is as the key found it")
  eq(api.message_shown().text, "not done: the volume stays", "the refusal is the report")
  local row = T.screen(80, 6):match("[^\n]*\n?$")
  eq(
    row:find("not done: the volume stays", 1, true) ~= nil and row:find("(+", 1, true) == nil,
    true,
    "the row: " .. row
  )
end)

test("u says once what one action did to the notes, with the total over the clips", function()
  local riff = { { pitch = 60, start = 0, length = 1 }, { pitch = 64, start = 1, length = 1 } }
  local rows = {
    { "ggVG12<C-a>", "undid moved 4 notes up 12 semitones in 2 clips" },
    { "xp", "undid added 1 note and removed 1 in a" },
  }
  for _, row in ipairs(rows) do
    local clips =
      { { name = "a", start = 0, length = 4, notes = riff }, { name = "b", start = 8, length = 4, notes = riff } }
    T.start({ parts = { { name = "A", clips = clips } } })
    local made = paw.part("A"):clips()
    paw.ui.show("pianoroll")
    paw.ui.focus("pianoroll")
    paw.roll_clips.open({ made[1].id, made[2].id })
    api.undo_checkpoint()
    T.keys(row[1])
    T.keys("u")
    eq(T.last_message(), row[2], row[1])
  end
end)

test("an insert and its u name the notes it added, changed and removed, as one total over the clips", function()
  local riff = { { pitch = 60, start = 0, length = 3 }, { pitch = 60, start = 4, length = 1 } }
  local two =
    { { name = "a", start = 0, length = 8, notes = riff }, { name = "b", start = 8, length = 8, notes = riff } }
  local alone = { { name = "a", start = 0, length = 8, notes = riff } }
  local rows = {
    { alone, "cc=4c<Esc><Esc>", "change: changed 1 note and removed 1 in a" },
    { alone, "cc<CR><Esc>", "change: changed 1 note and removed 1 in a" },
    { two, "cc=4c<Esc><Esc>", "change: changed 1 note and removed 3 in 2 clips" },
  }
  for _, row in ipairs(rows) do
    local clips, keys, words = row[1], row[2], row[3]
    T.start({ parts = { { name = "A", clips = clips } } })
    local ids = {}
    for _, clip in ipairs(paw.part("A"):clips()) do
      ids[#ids + 1] = clip.id
    end
    paw.ui.show("pianoroll")
    paw.ui.focus("pianoroll")
    paw.roll_clips.open(ids)
    api.undo_checkpoint()
    T.keys(keys)
    eq(T.last_message(), words, keys)
    T.keys("u")
    eq(T.last_message(), "undid " .. words, keys .. " u")
  end
end)
