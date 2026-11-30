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

local function last_message() return paw.ui.messages[#paw.ui.messages].text end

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

test("the part graph of a part shows its file, then the wires that leave it and its default output", function()
  local bass = mix()
  T.keys(":e paw://part/Bass/devices<CR>")
  local eq_id = bass:devices()[1].id
  eq(lines(), {
    'chain 2 "Bass"',
    "strip #" .. bass.id,
    "  eq #" .. eq_id,
    "send #s1 level=-9dB",
    "#" .. bass.id .. " -> #s1",
    '#s1 -> @"Reverb"',
    "#" .. bass.id .. ' -> @"Master"',
  }, "the text of Bass")
end)

test("a :w of the part graph applies the text as one undo step and says what changed", function()
  local bass, _, drums = mix()
  T.keys(":e paw://part/Bass/devices<CR>")
  T.keys("/level<CR>f9r6")
  T.keys("/Master<CR>cwDrums<Esc>")
  T.keys(":w<CR>")
  eq(last_message(), "Bass: send To Reverb -9 dB to -6 dB; output Master to Drums", "the message")
  eq(api.part_get(bass.id).sends[1].level, -6, "the level of the send")
  eq(api.part_get(bass.id).output, drums.id, "the output of Bass")
  eq(tb.buf().state.text:modified(), false, "the buffer is read again")
  T.keys("Go<Esc>:w<CR>")
  eq(last_message(), "Bass: no change", "a text equal to the graph changes nothing")
  paw.undo()
  eq(api.part_get(bass.id).sends[1].level, -9, "one undo gives the level back")
  eq(api.part_get(bass.id).output ~= drums.id, true, "and the output")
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

test("Enter on a part in paw://parts opens its part graph, and - goes back up", function()
  mix()
  T.keys(":e paw://parts<CR>")
  T.keys("<CR>")
  eq(tb.buf().name, "paw://part/Bass/devices", "Enter opens the part graph of Bass")
  T.keys("-")
  eq(tb.buf().name, "paw://parts", "- goes up to the parts")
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
