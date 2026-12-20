--- Tests of the part graph of a part as chain text (paw/graph_text.tl):
--- `:e paw://part/<name>/devices`, `:w` as one undo step with its message,
--- a text that changes nothing and fills the quickfix list, Enter from the
--- parts, and `:checkhealth parts`. Loaded by tests/suite.lua with its
--- helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local tb = paw.textbuf

--- Type `keys` (`:w` when not given) and answer `y` to the plan that
--- opens. Gives the changes that the plan lists, joined by "; ".
local function write(keys)
  T.keys(keys or ":w<CR>")
  if paw.ui.focused ~= "textbuf.plan" then return nil end
  local said = {}
  for _, step in ipairs(paw.ui.views:get("textbuf.plan").shown) do
    said[#said + 1] = step.text
  end
  T.keys("y")
  return table.concat(said, "; ")
end

--- Bass with an EQ and a send of -9 dB into Reverb, and the bus Drums.
local function mix()
  T.start()
  for _, buf in ipairs(paw.layout.buffers_list()) do
    if buf.type == "textbuf" then paw.layout.buf_delete(buf) end
  end
  local bass = paw.add_part({ name = "Bass" })
  local reverb = paw.add_part({ name = "Reverb" })
  local drums = paw.add_part({ name = "Drums" })
  api.node_set(drums.id, { role = "bus" })
  bass:add_device("eq")
  bass:send(reverb, -9)
  paw.flush()
  api.undo_checkpoint()
  return bass, reverb, drums
end

test(
  "the part graph of a part shows its file, the wires that leave it and its default output, and :w applies it as one undo step",
  function()
    local bass, _, drums = mix()
    T.keys(":e paw://part/Bass/devices<CR>")
    local eq_id = bass:devices()[1].id
    local header = T.buffer_lines()[1]
    eq(header:match('^chain 2 "Bass" rev="?%x+"?$') ~= nil, true, header)
    eq(T.buffer_lines(), {
      header,
      "strip #" .. bass.id,
      "  eq #" .. eq_id,
      "send #s1 level=-9dB",
      "#" .. bass.id .. " -> #s1",
      '#s1 -> @"Reverb"',
      "#" .. bass.id .. ' -> @"Master"',
    }, "the text of Bass")
    T.keys("/level<CR>f9r6")
    T.keys("/Master<CR>cwDrums<Esc>")
    eq(write(), "send To Reverb -9 dB to -6 dB; output Master to Drums", "the plan names each change")
    eq(T.last_message(), "paw://part/Bass/devices written: 2 changes, one undo step", "the message")
    eq(api.part_get(bass.id).sends[1].level, -6, "the level of the send")
    eq(api.part_get(bass.id).output, drums.id, "the output of Bass")
    eq(tb.buf().state.text:modified(), false, "the buffer is read again")
    eq(write("Go<Esc>:w<CR>"), nil, "a text equal to the graph opens no plan")
    eq(T.last_message(), "nothing to change: paw://part/Bass/devices read again", "and changes nothing")
    paw.ui.focus("arrange")
    T.keys("u")
    eq(api.part_get(bass.id).sends[1].level, -9, "one u in another window gives the level back")
    eq(api.part_get(bass.id).output ~= drums.id, true, "and the output")
  end
)

test(
  "deleting the out2 field of a device in the part graph plays that pair on its own part again, and u gives the route back",
  function()
    local bass, reverb = mix()
    local kit = bass:add_device("drums")
    paw.graph.connect(string.format('@"Bass#%d.out2"', kit.id), "Reverb")
    paw.flush()
    api.undo_checkpoint()
    T.keys(":e paw://part/Bass/devices<CR>")
    eq(
      T.buffer_lines()[4],
      string.format('  drums #%d out2=@"Reverb"', kit.id),
      "the pair is a field of the device line"
    )
    eq(write("/out2<CR>dW:w<CR>"), string.format("#%d out2 plays into no part", kit.id), "the plan")
    eq(next(api.device_get(kit.id).outputs), nil, "no pair is routed away from the part")
    paw.ui.focus("arrange")
    T.keys("u")
    eq(api.device_get(kit.id).outputs["2"], reverb.id, "one u gives the route back")
  end
)

test("a :w of a part graph that changed since its print is refused, and :w! applies it", function()
  local bass, _, drums = mix()
  T.keys(":e paw://part/Bass/devices<CR>")
  T.keys("/level<CR>f9r6")
  api.node_set(drums.id, { role = "bus" })
  bass:send(drums, -3)
  paw.flush()
  T.keys(":w<CR>")
  eq(
    T.last_message(),
    "paw://part/Bass/devices changed in the project since it was read: `:e!` reads it again (your changes go), `:w!` applies them over it",
    "the refusal"
  )
  eq(#api.part_get(bass.id).sends, 2, "the sends are as they were")
  eq(api.part_get(bass.id).sends[1].level, -9, "no level changed")
  write(":w!<CR>")
  eq(api.part_get(bass.id).sends[1].level, -6, ":w! applies the text over the change")
end)

test(
  "Enter on a part in paw://parts opens its graph and - goes back; of two parts with one name, the second opens by name and id, and :w changes it",
  function()
    local _, _, drums = mix()
    local first = paw.add_part({ name = "Kick" })
    local second = paw.add_part({ name = "Kick" })
    paw.flush()
    api.undo_checkpoint()
    T.keys(":e paw://parts<CR>")
    T.keys("<CR>")
    eq(tb.buf().name, "paw://part/Bass/devices", "Enter opens the part graph of Bass")
    T.keys("-")
    eq(tb.buf().name, "paw://parts", "- goes up to the parts")
    T.keys("/Kick<CR>n<CR>")
    eq(tb.buf().name, "paw://part/Kick%23" .. second.id .. "/devices", "the address names the second Kick by its id")
    eq(write("/Master<CR>cwDrums<Esc>:w<CR>"), "output Master to Drums", "the plan")
    eq(api.part_get(first.id).output ~= drums.id, true, "the first Kick plays into the master")
    eq(api.part_get(second.id).output, drums.id, "the second plays into Drums")
  end
)

test("a text without the wire of a lane or of a send changes nothing and says what to do", function()
  local bass = mix()
  bass:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
  paw.flush()
  api.undo_checkpoint()
  T.keys(":e paw://part/Bass/devices<CR>")
  local before = table.concat(T.buffer_lines(), "\n")
  T.keys('/"Notes" -><CR>dd:w<CR>')
  eq(
    T.last_message():find('the lane "Notes" plays into the head, and its text cannot make it silent yet', 1, true)
      ~= nil,
    true,
    "a lane: " .. T.last_message()
  )
  eq(
    T.last_message():find("mute the lane or move its clips to another part", 1, true) ~= nil,
    true,
    "how to make it silent"
  )
  T.keys(":e!<CR>")
  T.keys("/-> #s1<CR>dd:w<CR>")
  eq(
    T.last_message():find("the send `#s1` takes the sound of the head", 1, true) ~= nil,
    true,
    "a send: " .. T.last_message()
  )
  T.keys(":e!<CR>")
  eq(table.concat(T.buffer_lines(), "\n"), before, "nothing changed")
end)

test("a text with an error changes nothing, and the quickfix list has its line", function()
  local bass = mix()
  T.keys(":e paw://part/Bass/devices<CR>")
  local before = table.concat(T.buffer_lines(), "\n")
  T.keys("/level<CR>f9r6")
  T.keys("/Master<CR>cwDrumz<Esc>")
  T.keys(":w<CR>")
  eq(T.last_message(), 'paw://part/Bass/devices:7: no part or lane "Drumz"; nothing changed', "the message")
  eq(api.part_get(bass.id).sends[1].level, -9, "the level is as before")
  local list = paw.qf.current()
  eq(#list.entries, 1, "one error in the quickfix list")
  eq(list.entries[1].location.uri, "paw://part/Bass/devices", "in the buffer")
  eq(list.entries[1].location.selector.line, 7, "at its line")
  T.keys(":e!<CR>")
  eq(table.concat(T.buffer_lines(), "\n"), before, "the graph is as before")
end)

test("checkhealth parts names a wire of a part's file that names no part, and the file keeps it", function()
  T.start()
  local bass = paw.add_part({ name = "Bass" })
  bass:add_device("eq")
  local dir = T.scratch .. "/graph_text_unresolved"
  T.keys(":w " .. dir .. "<CR>")
  local file = dir .. "/parts/Bass/devices.chain"
  local text = T.read_file(file)
  local head = text:match("strip (#%d+)")
  T.write_file(file, text .. '@"Nobody" -> ' .. head .. "\n")
  T.keys(":e! " .. dir .. "<CR>")
  local items = paw.health.run("parts").items
  eq(#items, 1, "one item")
  eq(items[1].level, "warn", "a warning")
  eq(items[1].text, 'Bass: @"Nobody" -> ' .. head .. " names no part of the project and plays nothing", "the wire")
  T.keys(":e paw://part/Bass/devices<CR>")
  eq(T.buffer_lines()[#T.buffer_lines()], '@"Nobody" -> ' .. head, "the buffer shows it")
  T.keys(":wa<CR>")
  eq(T.read_file(file):find('@"Nobody" -> ' .. head, 1, true) ~= nil, true, "a save keeps it in the file")
end)

test(
  "key=@ in the text of a part is a tap of its chain and one undo step, and a key from a part is a field and not a comment",
  function()
    local bass = mix()
    local kick = paw.add_part({ name = "Kick" })
    local eq_id = bass:devices()[1].id
    local comp = bass:add_device("compressor")
    paw.flush()
    api.undo_checkpoint()
    T.keys(":e paw://part/Bass/devices<CR>")
    eq(
      write("/compressor<CR>A key=@" .. eq_id .. "<Esc>:w<CR>"),
      "#" .. comp.id .. " takes its key from @" .. eq_id,
      "the plan"
    )
    eq(paw.routes.sidechain_text(api.device_get(comp.id)), "@" .. eq_id .. " EQ", "the key of the compressor")
    eq(
      table.concat(T.buffer_lines(), "\n"):find("compressor #" .. comp.id .. " key=@" .. eq_id, 1, true) ~= nil,
      true,
      "the text gives it back"
    )
    eq(write(":%s/key=@[0-9]*/key=@in/<CR>:w<CR>"), "#" .. comp.id .. " takes its key from @in", "a tap of the input")
    paw.ui.focus("arrange")
    T.keys("u")
    eq(paw.routes.sidechain_text(api.device_get(comp.id)), "@" .. eq_id .. " EQ", "one u takes back the last apply")
    comp:set_sidechain(kick)
    paw.flush()
    T.keys(":e paw://part/Bass/devices<CR>")
    eq(
      table.concat(T.buffer_lines(), "\n"):find('key=@"Kick"', 1, true) ~= nil,
      true,
      "a key from a part is a field, not a comment"
    )
    eq(table.concat(T.buffer_lines(), "\n"):find("-- key", 1, true) == nil, true, "and the text has no key comment")
  end
)

test(":chain.link in the text of a part graph links the rack of the line at the cursor to another part", function()
  local rows = {
    { what = "on the line of the rack", find = "/Glue<CR>" },
    { what = "on the line of a device in the rack", find = "/limiter<CR>" },
  }
  for _, row in ipairs(rows) do
    T.start()
    paw.opt.templates_dir = T.scratch .. "/graph-text-racks"
    T.after(function() paw.opt.templates_dir = "" end)
    local guitar = paw.add_part({ name = "Guitar" })
    guitar:add_device("eq")
    local h = paw.chain.of({ part = guitar.id })
    local inside = { guitar:add_device("compressor").id, guitar:add_device("limiter").id }
    local rack = paw.chain.wrap(h, inside, "chain").id
    paw.chain.set(h, rack, { name = "Glue" })
    local bass = paw.add_part({ name = "Bass" })
    paw.flush()
    api.undo_checkpoint()
    T.keys(":e paw://part/Guitar/devices<CR>" .. row.find .. ":chain.link Bass<CR>")
    eq(
      T.last_message():find("linked rack “Glue” added to “Bass”", 1, true) ~= nil,
      true,
      row.what .. ": " .. T.last_message()
    )
    eq(#api.part_get(bass.id).devices, 2, row.what .. ": the devices of the rack are on Bass")
    paw.ui.focus("arrange")
    T.keys("u")
    eq(#api.part_get(bass.id).devices, 0, row.what .. ": one u takes them away")
  end
end)

test(
  "the plan of a text that removes a device names the lane that goes with it, and n leaves the project as it was",
  function()
    local bass = mix()
    local eq_id = api.part_get(bass.id).devices[1]
    local lane = api.lane_add(bass.id, { target = "param", device = eq_id, param = "b1_freq" })
    local points = {}
    for beat = 0, 11 do
      points[#points + 1] = { beat, 0.5 }
    end
    api.lane_set_points(lane, points)
    paw.flush()
    api.undo_checkpoint()
    local step = api.undo_current()
    T.keys(":e paw://part/Bass/devices<CR>")
    T.keys("/eq #<CR>dd/b1_freq<CR>dd:w<CR>")
    eq(paw.ui.focused, "textbuf.plan", "the plan opens")
    local said = {}
    for _, line in ipairs(paw.ui.views:get("textbuf.plan").shown) do
      said[#said + 1] = line.text
    end
    eq(
      said[#said - 1] .. "|" .. said[#said],
      'This also deletes:|  the lane "eq b1_freq" (12 points)',
      table.concat(said, "|")
    )
    T.keys("n")
    eq(#api.lane_points(lane), 12, "n: the lane is there with its points")
    eq(api.undo_current(), step, "and the dry run made no undo step")
    eq(write(), table.concat(said, "; "), "y applies the same plan")
    eq(api.part_get(bass.id).devices[1], nil, "the EQ went")
    paw.ui.focus("arrange")
    T.keys("u")
    eq(#api.lane_points(lane), 12, "one u brings back the lane")
  end
)

test("a dry run that a key leaves open closes at the end of the turn: its edits go, and a warning says so", function()
  local bass = mix()
  paw.keymap.set("<F9>", function()
    api.dry_run_begin()
    api.part_set(bass.id, { volume = -12 })
  end, { desc = "test" })
  T.after(function() paw.keymap.del("<F9>") end)
  local step = api.undo_current()
  T.input("<F9>")
  T.settle()
  eq(api.part_get(bass.id).volume, 0, "the volume is put back")
  eq(api.undo_current(), step, "no undo step")
  eq(T.message(), "a dry run was left open at the end of the turn: its edits are put back", "the warning")
end)
