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

--- A delay of Bass in the rack Duck, in the inspector with the cursor on
--- the rack.
local function inspector_rack()
  local part = paw.part("Bass")
  local delay = part:add_device("delay")
  local chain = paw.chain.of({ part = part.id })
  local rack = paw.chain.wrap(chain, { delay.id }, "chain").id
  paw.chain.set(chain, rack, { name = "Duck" })
  api.undo_checkpoint()
  paw.cursor.set_part(part.id)
  paw.ui.show("devices")
  paw.ui.views:get("devices"):go(rack)
  paw.ui.focus("inspector")
end

--- A delay of Bass in a layer, in the inspector with the cursor on its
--- branch.
local function inspector_branch()
  local part = paw.part("Bass")
  local delay = part:add_device("delay")
  local chain = paw.chain.of({ part = part.id })
  local layer = paw.chain.wrap(chain, { delay.id }, "layer")
  paw.chain.set(chain, layer.id, { name = "Wide" })
  api.undo_checkpoint()
  paw.cursor.set_part(part.id)
  paw.ui.show("devices")
  paw.ui.views:get("devices"):go(paw.chain.find(api.chain_get({ part = part.id }), layer.id).split.branches[1].id)
  paw.ui.focus("inspector")
end

local ROWS = {
  { "gcc on a branch in the inspector", inspector_branch, "gcc", "bypassed branch 1 of Wide" },
  { "gcc on a device in the inspector", inspector_devices(false), "gcc", "bypassed Synth on Bass" },
  { "gcc on a rack in the inspector", inspector_rack, "gcc", "bypassed Duck" },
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
