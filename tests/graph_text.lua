--- Tests of the part graph of a part as chain text (paw/graph_text.tl):
--- `:e paw://part/<name>/devices`, `:w` as one undo step with its message,
--- a text that changes nothing and fills the quickfix list, Enter from the
--- parts, and `:checkhealth parts`. Loaded by tests/suite.lua with its
--- helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local tb = paw.textbuf

local function lines()
  local out = {}
  for i, l in ipairs(tb.buf().state.text.lines) do
    out[i] = l.text
  end
  return out
end

local function last_message() return paw.ui.messages()[#paw.ui.messages()].text end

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
    local header = lines()[1]
    eq(header:match('^chain 2 "Bass" rev="?%x+"?$') ~= nil, true, header)
    eq(lines(), {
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
    T.keys(":w<CR>")
    eq(last_message(), "Bass: send To Reverb -9 dB to -6 dB; output Master to Drums", "the message")
    eq(api.part_get(bass.id).sends[1].level, -6, "the level of the send")
    eq(api.part_get(bass.id).output, drums.id, "the output of Bass")
    eq(tb.buf().state.text:modified(), false, "the buffer is read again")
    T.keys("Go<Esc>:w<CR>")
    eq(last_message(), "Bass: no change", "a text equal to the graph changes nothing")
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
    eq(lines()[3], string.format('  drums #%d out2=@"Reverb"', kit.id), "the pair is a field of the device line")
    T.keys("/out2<CR>dW:w<CR>")
    eq(last_message(), string.format("Bass: #%d out2 plays into no part", kit.id), "the message")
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
    last_message(),
    "paw://part/Bass/devices changed in the project since it was read: `:e!` reads it again (your changes go), `:w!` applies them over it",
    "the refusal"
  )
  eq(#api.part_get(bass.id).sends, 2, "the sends are as they were")
  eq(api.part_get(bass.id).sends[1].level, -9, "no level changed")
  T.keys(":w!<CR>")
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
    T.keys("/Master<CR>cwDrums<Esc>:w<CR>")
    eq(last_message(), "Kick: output Master to Drums", "the message")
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
  local before = table.concat(lines(), "\n")
  T.keys('/"Notes" -><CR>dd:w<CR>')
  eq(
    last_message():find('the lane "Notes" plays into the head, and its text cannot make it silent yet', 1, true) ~= nil,
    true,
    "a lane: " .. last_message()
  )
  eq(
    last_message():find("mute the lane or move its clips to another part", 1, true) ~= nil,
    true,
    "how to make it silent"
  )
  T.keys(":e!<CR>")
  T.keys("/-> #s1<CR>dd:w<CR>")
  eq(
    last_message():find("the send `#s1` takes the sound of the head", 1, true) ~= nil,
    true,
    "a send: " .. last_message()
  )
  T.keys(":e!<CR>")
  eq(table.concat(lines(), "\n"), before, "nothing changed")
end)

test("a text with an error changes nothing, and the quickfix list has its line", function()
  local bass = mix()
  T.keys(":e paw://part/Bass/devices<CR>")
  local before = table.concat(lines(), "\n")
  T.keys("/level<CR>f9r6")
  T.keys("/Master<CR>cwDrumz<Esc>")
  T.keys(":w<CR>")
  eq(last_message(), 'paw://part/Bass/devices:7: no part or lane "Drumz"; nothing changed', "the message")
  eq(api.part_get(bass.id).sends[1].level, -9, "the level is as before")
  local list = paw.qf.current()
  eq(#list.entries, 1, "one error in the quickfix list")
  eq(list.entries[1].location.uri, "paw://part/Bass/devices", "in the buffer")
  eq(list.entries[1].location.selector.line, 7, "at its line")
  T.keys(":e!<CR>")
  eq(table.concat(lines(), "\n"), before, "the graph is as before")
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
  eq(lines()[#lines()], '@"Nobody" -> ' .. head, "the buffer shows it")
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
    T.keys("/compressor<CR>A key=@" .. eq_id .. "<Esc>:w<CR>")
    eq(last_message(), "Bass: #" .. comp.id .. " takes its key from @" .. eq_id, "the message")
    eq(paw.routes.sidechain_text(api.device_get(comp.id)), "@" .. eq_id .. " EQ", "the key of the compressor")
    eq(
      table.concat(lines(), "\n"):find("compressor #" .. comp.id .. " key=@" .. eq_id, 1, true) ~= nil,
      true,
      "the text gives it back"
    )
    T.keys(":%s/key=@[0-9]*/key=@in/<CR>:w<CR>")
    eq(last_message(), "Bass: #" .. comp.id .. " takes its key from @in", "a tap of the input")
    paw.ui.focus("arrange")
    T.keys("u")
    eq(paw.routes.sidechain_text(api.device_get(comp.id)), "@" .. eq_id .. " EQ", "one u takes back the last apply")
    comp:set_sidechain(kick)
    paw.flush()
    T.keys(":e paw://part/Bass/devices<CR>")
    eq(
      table.concat(lines(), "\n"):find('key=@"Kick"', 1, true) ~= nil,
      true,
      "a key from a part is a field, not a comment"
    )
    eq(table.concat(lines(), "\n"):find("-- key", 1, true) == nil, true, "and the text has no key comment")
  end
)
