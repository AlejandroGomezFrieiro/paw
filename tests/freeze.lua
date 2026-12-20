local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

local start = T.start

local function synth(name)
  local t = paw.add_part({ name = name })
  t:add_device("synth", { attack = 0.001, release = 0.05 })
  t:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 2 } } })
  paw.flush()
  api.undo_checkpoint()
  return t
end

local function freezes()
  local out = {}
  for _, row in ipairs(api.bakes_list()) do
    if row.what:find("^freezing ") then out[#out + 1] = row end
  end
  return out
end

local function label()
  local current = api.undo_current()
  for _, state in ipairs(api.undo_tree().states) do
    if state.id == current then return state.label end
  end
end

test(
  ":freeze returns at once, the part plays live while it bakes, a second :freeze is the same bake, and the swap is one step that u undoes",
  function()
    start()
    local t = synth("Keys")
    paw.cursor.set_part(t)
    keys(":freeze<CR>")
    eq(paw.freeze.state(t), nil, "the key did not wait: the part plays live")
    eq(#freezes(), 1, "the freeze is a bake of its own")
    keys(":freeze<CR>")
    eq(#freezes(), 1, "a second :freeze while it bakes is the same bake")
    eq(paw.freeze.describe(t), "freezing: it plays live until the file is ready", "K says it bakes")
    T.until_(function() return paw.freeze.state(t) == "frozen" end, "the file to play")
    eq(label(), "freeze Keys", "the swap is one undo step")
    eq(#t:clips(), 2, "the file is a clip of its own, on the lane Freeze")
    paw.cursor.set_beat(1)
    eq(paw.cursor.clip().kind, "midi", "the clip under the cursor is the part's own, not the sound of the freeze")
    keys("u")
    eq(paw.freeze.state(t), nil, "u plays the part live again")
    eq(#t:clips(), 1, "u takes the clip of the file away")
    keys("<C-r>")
    eq(paw.freeze.state(t), "frozen", "<C-r> plays the file again")
    local lane
    for _, l in ipairs(api.part_get(t.id).lanes) do
      if l.name == "Freeze" then lane = l.id end
    end
    api.lane_set(lane, { mute = true })
    paw.flush()
    eq(paw.freeze.state(t), nil, "a muted lane Freeze plays the part live")
  end
)

test(":unfreeze while the freeze bakes cancels it, and a part removed then drops it with no message", function()
  start()
  local t = synth("Pad")
  paw.cursor.set_part(t)
  keys(":freeze<CR>:unfreeze<CR>")
  eq(paw.ui.messages()[#paw.ui.messages()].text, "the freeze of Pad is cancelled", "said")
  T.settle()
  eq(paw.freeze.state(t), nil, "nothing is frozen")
  local removed = synth("Keys")
  paw.cursor.set_part(removed)
  keys(":freeze<CR>")
  local count = #paw.ui.messages()
  api.part_remove(removed.id)
  paw.flush()
  T.settle()
  eq(#paw.ui.messages(), count, "a part removed while its freeze bakes drops it with nothing said")
  eq(#freezes(), 0, "nothing bakes")
end)

test("a part that cannot be frozen any more when its bake ends says why, and nothing is frozen", function()
  start()
  local kick = synth("Kick")
  synth("Snare")
  paw.ui.focus("arrange")
  paw.cursor.set_part(kick)
  keys("V<Down>:group.sum Drums<CR>")
  local drums = paw.part("Drums")
  paw.cursor.set_part(drums)
  keys(":group.bus<CR>")
  api.undo_checkpoint()
  keys(":freeze<CR>")
  keys("u")
  T.settle()
  eq(
    paw.ui.messages()[#paw.ui.messages()].text,
    "could not freeze Drums: the freeze cannot be put in place: Drums is a folder, which plays nothing of its own: freeze the parts in it, or give it a bus with `:group.bus` first",
    "said why"
  )
  eq(paw.freeze.state(drums), nil, "nothing is frozen")
  eq(#drums:clips(), 0, "no frozen clip lands on the folder")
  eq(#freezes(), 0, "nothing bakes")
end)

test("a freeze of the same content again is kept in the bake cache under the key of its job", function()
  start()
  local t = synth("Lead")
  paw.freeze.freeze(t, { wait = true })
  api.undo_checkpoint()
  paw.freeze.unfreeze(t)
  api.undo_checkpoint()
  local made = api.bake_render({ part = t.id })
  eq(made.kept, true, "the same job finds its file kept")
  api.bake_render_cancel(made.key)
  T.settle()
end)

test("a project that opens with a stale freeze bakes nothing, and an edit bakes nothing either", function()
  start()
  local t = synth("Bass")
  paw.freeze.freeze(t, { wait = true })
  api.undo_checkpoint()
  t:clips()[2]:set_notes({ { pitch = 64, start = 0, length = 1 } })
  paw.flush()
  api.undo_checkpoint()
  local dir = T.scratch .. "/stale-freeze"
  os.execute("rm -rf '" .. dir .. "' && mkdir -p '" .. dir .. "'")
  paw.cmd("write", { dir .. "/song" })
  paw.project.new()
  paw.open(dir .. "/song")
  T.settle()
  local bass = api.part_list()[1]
  eq(paw.freeze.state(bass), "frozen", "it opens frozen")
  eq(paw.freeze.describe(bass), "frozen, stale: Bass changed since: clips", "K says it is stale")
  eq(#freezes(), 0, "no freeze bakes at open")
  api.part_set(bass, { volume = -3 })
  paw.flush()
  T.settle()
  eq(#freezes(), 0, "nothing bakes again by itself after an edit")
end)

local function said(text)
  for _, m in ipairs(paw.ui.messages()) do
    if m.text == text then return true end
  end
  return false
end

local function freeze_lanes(id)
  local n = 0
  for _, l in ipairs(api.part_get(id).lanes) do
    if l.name == "Freeze" then n = n + 1 end
  end
  return n
end

test(
  "an edit while a freeze bakes is not hidden: the file that arrives is not swapped in, and the freeze bakes again",
  function()
    start()
    local t = synth("Keys")
    paw.cursor.set_part(t)
    keys(":freeze<CR>")
    t:clips()[1]:set_notes({ { pitch = 67, start = 0, length = 1 } })
    paw.flush()
    T.until_(function() return paw.freeze.state(t) == "frozen" end, "the file of the edit to play")
    eq(said("Keys changed while it baked: freezing again"), true, "said")
    eq(paw.api.freeze_state(t.id).changed, {}, "the file that plays has the edit")
  end
)

test("another project opened while a freeze bakes gets nothing of it", function()
  start()
  local other = T.scratch .. "/other-project"
  os.execute("rm -rf '" .. other .. "' && mkdir -p '" .. other .. "'")
  synth("Keys")
  paw.cmd("write", { other .. "/song" })
  paw.project.new()
  local t = synth("Keys")
  paw.cursor.set_part(t)
  keys(":freeze<CR>")
  paw.open(other .. "/song")
  T.settle()
  local keys_part = api.part_list()[1]
  eq(#api.part_get(keys_part).clips, 1, "no clip of the file")
  eq(freeze_lanes(keys_part), 0, "no lane Freeze")
  eq(#freezes(), 0, "nothing bakes")
  local media = io.popen("ls '" .. other .. "/song/media' 2>/dev/null"):read("*a")
  eq(media, "", "no file in its media folder")
  eq(said("frozen: Keys · its devices rest; `:unfreeze` plays them again"), false, "nothing is frozen")
end)

local function lane_names(part)
  local names = {}
  for _, l in ipairs(paw.lanes.all(part.id)) do
    names[#names + 1] = l.name .. ":" .. l.kind
  end
  return table.concat(names, " ")
end

test("a part with a lane of its own named Freeze freezes on a lane of another name, found by its clip", function()
  start()
  local t = synth("Keys")
  api.lane_add(t.id, { target = "pan", name = "Freeze", points = { { 0, 0.5 } } })
  paw.flush()
  local before = lane_names(t)
  api.undo_checkpoint()
  paw.cursor.set_part(t)
  keys(":freeze<CR>")
  T.until_(function() return paw.freeze.state(t) == "frozen" end, "the file to play")
  eq(lane_names(t), "Notes:midi Freeze 2:audio Freeze:curve", "the freeze is on a lane of a free name")
  eq(paw.freeze.describe(t), "frozen, up to date", "K describes it")
  keys(":unfreeze<CR>")
  eq(paw.freeze.state(t), nil, ":unfreeze plays the part live")
  eq(lane_names(t), before, ":unfreeze takes away its lane only")
  eq(#t:clips(), 1, "the clip of the user stays")
  keys("u")
  eq(paw.freeze.state(t), "frozen", "u brings the freeze back")
  eq(lane_names(t), "Notes:midi Freeze 2:audio Freeze:curve", "with its lane")
end)

test("yit on a frozen part and P on another part put the clip only, not the freeze or its lane", function()
  start()
  local pad = synth("Str Pad")
  local strings = synth("Hi Strings")
  paw.freeze.freeze(pad, { wait = true })
  api.undo_checkpoint()
  paw.cursor.set_part(pad)
  paw.cursor.set_beat(0)
  keys("yitjP")
  eq(paw.freeze.state(pad), "frozen", "the yanked part stays frozen")
  eq(paw.freeze.state(strings), nil, "the other part is not frozen")
  eq(freeze_lanes(strings.id), 0, "and has no lane Freeze")
  local kinds = {}
  for _, c in ipairs(strings:clips()) do
    kinds[c:get().kind] = true
  end
  eq(kinds, { midi = true }, "it has the clip of the notes, and no clip of a file")
  eq(label(), "Paste at the cursor, or parts above", "P put the clip")
end)

--- Map `<F9>` to `fn` until the test ends: a key of the user that edits.
local function key_edits(fn)
  paw.keymap.set("<F9>", fn, { desc = "test" })
  T.after(function() paw.keymap.del("<F9>") end)
end

--- A frozen part Str Pad, and its clip of notes.
local function frozen_pad()
  start()
  local pad = synth("Str Pad")
  paw.freeze.freeze(pad, { wait = true })
  api.undo_checkpoint()
  for _, c in ipairs(pad:clips()) do
    if c:get().kind == "midi" then return pad, c end
  end
end

local function asks() return T.screen(120, 40):find("Str Pad is frozen: unfreeze it", 1, true) ~= nil end

test("an edit of a frozen part that leaves what it plays as it was asks nothing", function()
  local _, clip = frozen_pad()
  key_edits(function() api.clip_set(clip.id, "name", "renamed") end)
  T.input("<F9>")
  T.settle()
  eq(paw.ui.prompt(), nil, "no question")
  key_edits(function() clip:set_notes({ { pitch = 70, start = 0, length = 1 } }) end)
  T.input("<F9>")
  eq(asks(), true, "an edit of what it plays asks")
  keys("<Esc>")
end)

test("a change of a frozen part that the program makes asks nothing and names the command", function()
  local pad, clip = frozen_pad()
  local id
  id = paw.on("part.changed", function()
    paw.off(id)
    clip:set_notes({ { pitch = 72, start = 0, length = 1 } })
  end)
  T.after(function() paw.off(id) end)
  key_edits(function() api.part_set(pad.id, { volume = -3 }) end)
  T.input("<F9>")
  T.settle()
  eq(paw.ui.prompt(), nil, "the change of a handler asks nothing")
  eq(api.message_shown().text, "Str Pad volume -3.0 dB (was 0.0 dB)", "the key keeps its report")
  local said = {}
  for _, m in ipairs(api.messages()) do
    said[#said + 1] = m.text
  end
  eq(
    table.concat(said, "\n"):find("Str Pad is frozen: a change of its clips plays after :unfreeze Str Pad", 1, true)
      ~= nil,
    true,
    "the handler's change is told in :messages"
  )
end)

test("notes that step input writes on a frozen part from the pad of the MIDI controller ask", function()
  api.midi_test_ports({ "Test Keys" })
  local _, clip = frozen_pad()
  local roll = paw.ui.views:get("pianoroll")
  local pad = { port = "Test Keys", note = 36 }
  paw.step.bind(pad, "finish")
  T.after(function()
    paw.keymap.feed("<Esc><Esc>")
    paw.step.unbind(pad)
    roll:set_step(nil)
    api.midi_test_ports({})
    paw.ui.hide("pianoroll")
    paw.ui.focus("arrange")
  end)
  paw.ui.show("pianoroll")
  paw.ui.focus("pianoroll")
  roll:edit(clip)
  roll:set(64, 0)
  T.typed("I")
  for _, pitch in ipairs({ 64, 36 }) do
    paw.midi.inject({ type = "note_on", pitch = pitch, velocity = 100, port = "Test Keys" })
    paw.midi.inject({ type = "note_off", pitch = pitch, port = "Test Keys" })
    T.settle()
  end
  eq(#clip:notes(), 2, "the pad of finish wrote the note of the key")
  eq(asks(), true, "the pad of the controller is the user's")
  keys("<Esc>")
end)
