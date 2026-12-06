--- Derived lanes: a producer node and its store wire in the text of a part
--- graph (`:e paw://part/<name>/devices`, `:w`), `:lane.derive`,
--- `:lane.render` and `:lane.detach` with real keys and one `u` each, the
--- stale mark of the head `script` and of `K`, and each form of
--- `paw.render` of a thing of the project. Loaded by tests/suite.lua with
--- its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local tb = paw.textbuf

local function last_message() return paw.ui.messages()[#paw.ui.messages()].text end

--- Define the producer `test.up` of tier kernel: each note of its input
--- an octave up, one work step for each note.
local function define_up()
  paw.producers.define("test.up", {
    tier = "kernel",
    ports = { { port = "in", type = "midi" }, { port = "out", out = true, type = "midi" } },
    run = function(run)
      local out = {}
      for i, n in ipairs(run.input.notes) do
        out[i] = { start = n.start, length = n.length, pitch = n.pitch + 12, velocity = n.velocity }
        run:step()
      end
      return { notes = out }
    end,
  })
  T.after(function() paw.producers.remove("test.up") end)
end

--- The pitches of a clip, as it plays them.
local function pitches(id)
  local out = {}
  for i, n in ipairs(api.clip_notes(id)) do
    out[i] = n.pitch
  end
  table.sort(out)
  return table.concat(out, " ")
end

--- The names of the clip lanes of a part.
local function lane_names(part)
  local out = {}
  for i, l in ipairs(paw.lanes.clip_lanes(part)) do
    out[i] = l.name
  end
  return table.concat(out, " ")
end

--- The part Keys with the clip A (C4, D4) on its lane Notes. With
--- `wired`, the producer `#p1 test.up` reads Notes and keeps its result in
--- the lane Voicing. The undo history starts here.
local function keys_part(wired)
  T.start()
  for _, buf in ipairs(paw.layout.buffers_list()) do
    if buf.type == "textbuf" then paw.layout.buf_delete(buf) end
  end
  define_up()
  local part = paw.add_part({ name = "Keys" })
  local clip = part:add_clip({
    name = "A",
    start = 0,
    length = 4,
    notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 1, length = 1 } },
  })
  paw.flush()
  if wired then
    local text = api.part_graph_text(part.id) .. 'producer test.up #p1\n"Notes" -> #p1\n#p1 => "Voicing"\n'
    local applied = api.part_graph_apply(part.id, text)
    eq(applied.refused, false, "the producer applies: " .. applied.message)
  end
  paw.flush()
  api.undo_checkpoint()
  return part, clip
end

--- The id of the clip lane `name` of a part.
local function lane_id(part, name)
  for _, l in ipairs(paw.lanes.clip_lanes(part)) do
    if l.name == name then return l.id end
  end
end

--- Show the lanes of the part, and put the cursor on the row of lane `name`.
local function to_lane(part, name)
  paw.ui.focus("arrange")
  if not paw.lanes.is_open(part.id) then T.keys(":lane.show<CR>") end
  local want = lane_id(part, name)
  T.keys("gg")
  for _ = 1, 4 do
    if paw.cursor.source() == want then break end
    T.keys("j")
  end
  eq(paw.cursor.source(), want, "the cursor is on the row of " .. name)
end

--- The clip on the lane Voicing of a part.
local function voicing_clip(part) return paw.lane_derive.clips(part.id, lane_id(part, "Voicing"))[1] end

test("a :w of a producer and its store wire in the part graph makes the derived lane as one undo step", function()
  local part = keys_part(false)
  T.keys(":e paw://part/Keys/devices<CR>")
  T.keys('Goproducer test.up #p1<CR>"Notes" -> #p1<CR>#p1 => "Voicing"<Esc>:w<CR>')
  eq(last_message(), "Keys: producer #p1 test.up; new lane Voicing, which #p1 test.up feeds", "the message")
  eq(lane_names(part.id), "Notes Voicing", "the store wire made the lane")
  local text = table.concat(
    (function()
      local out = {}
      for i, l in ipairs(tb.buf().state.text.lines) do
        out[i] = l.text
      end
      return out
    end)(),
    "\n"
  )
  for _, line in ipairs({ "producer test.up #p1", '"Notes" -> #p1', '#p1 => "Voicing"' }) do
    eq(text:find("\n" .. line .. "\n", 1, true) ~= nil, true, "the text reads back " .. line)
  end
  paw.ui.focus("arrange")
  T.keys("u")
  eq(lane_names(part.id), "Notes", "one u takes the producer and its lane away")
end)

test(
  "a derived lane is stale until :lane.derive, fresh after it, stale when its source changes, and u undoes a re-derive",
  function()
    local part, source = keys_part(true)
    local voicing = lane_id(part, "Voicing")
    to_lane(part, "Voicing")
    eq(paw.lane_derive.bake(part.id, voicing), "stale", "nothing is derived yet")
    T.keys(":lane.derive<CR>")
    T.settle()
    eq(last_message(), "Voicing: derived again, a new take on each clip; the old takes stay", "the message")
    eq(paw.lane_derive.bake(part.id, voicing), "fresh", "derived")
    local made = voicing_clip(part)
    eq(pitches(made.id), "72 74", "the producer made the notes an octave up")
    T.keys("k")
    T.expect_screen("derived-80", 80, 24, { rows = { 1, 8 } })
    T.expect_screen("derived-120", 120, 40, { rows = { 1, 8 } })
    T.keys("j")
    api.clip_add_notes(source.id, { { pitch = 64, start = 2, length = 1 } })
    paw.flush()
    api.undo_checkpoint()
    eq(paw.lane_derive.bake(part.id, voicing), "stale", "an edit of the source makes the lane stale")
    eq(pitches(made.id), "72 74", "nothing derives by itself")
    T.keys("K")
    eq(T.hover_text():find("stale: a source changed", 1, true) ~= nil, true, "K says the lane is stale")
    T.keys("<Esc>:lane.derive<CR>")
    T.settle()
    eq(pitches(made.id), "72 74 76", "a re-derive makes it again")
    eq(#api.clip_get(made.id).takes.list, 2, "and keeps the old derived take")
    eq(paw.lane_derive.bake(part.id, voicing), "fresh", "fresh again")
    T.keys("u")
    eq(#api.clip_get(made.id).takes.list, 1, "one u takes the re-derive away")
    eq(paw.lane_derive.bake(part.id, voicing), "stale", "and the lane is stale again")
  end
)

test(
  ":lane.render makes a source take that keeps where it came from, and an edit of a derived take names it",
  function()
    local part = keys_part(true)
    to_lane(part, "Voicing")
    T.keys(":lane.derive<CR>")
    T.settle()
    local made = voicing_clip(part)
    local ok, err = pcall(api.clip_add_notes, made.id, { { pitch = 50, start = 3, length = 1 } })
    eq(ok, false, "an edit of a derived take is refused")
    eq(
      tostring(err):find(":lane.render makes a source take of it", 1, true) ~= nil,
      true,
      "the refusal names :lane.render"
    )
    eq(tostring(err):find(":lane.detach", 1, true) ~= nil, true, "and :lane.detach")
    T.fails(
      function() api.clip_take_remove(made.id, 1) end,
      "the only take of a derived lane: use :lane.detach",
      "the only take of a derived clip stays"
    )
    T.keys(":lane.render<CR>")
    eq(last_message(), "take 2 of A: a source take, made from the derived take, which you can edit", "the message")
    local takes = api.clip_get(made.id).takes
    eq({ takes.active, #takes.list }, { 2, 2 }, "the source take plays, and the derived take stays")
    eq(takes.list[2].provenance, nil, "the new take is a source take")
    eq(takes.list[2].rendered.producer, "test.up", "it keeps where it came from")
    api.undo_checkpoint()
    api.clip_add_notes(made.id, { { pitch = 50, start = 3, length = 1 } })
    eq(pitches(made.id), "50 72 74", "a source take can be edited")
    api.undo_checkpoint()
    api.undo()
    T.keys("u")
    eq(#api.clip_get(made.id).takes.list, 1, "one u takes the render away")
  end
)

test(":lane.detach cuts the provenance of a derived lane as one undo step, and says so of a source lane", function()
  local part = keys_part(true)
  local voicing = lane_id(part, "Voicing")
  to_lane(part, "Voicing")
  T.keys(":lane.derive<CR>")
  T.settle()
  T.keys(":lane.detach<CR>")
  eq(
    last_message(),
    "Voicing is a source lane: #p1 test.up no longer feeds it, 1 take is a source take now",
    "the message"
  )
  eq(paw.lane_derive.wire(part.id, voicing), nil, "the store wire is gone")
  eq(paw.lane_derive.bake(part.id, voicing), nil, "the lane is not derived")
  local made = voicing_clip(part)
  api.undo_checkpoint()
  api.clip_add_notes(made.id, { { pitch = 50, start = 3, length = 1 } })
  eq(pitches(made.id), "50 72 74", "its take can be edited")
  api.undo_checkpoint()
  api.undo()
  T.keys("u")
  eq(paw.lane_derive.wire(part.id, voicing) ~= nil, true, "one u gives the store wire back")
  eq(paw.lane_derive.bake(part.id, voicing), "fresh", "and the derived take")
  to_lane(part, "Notes")
  T.keys(":lane.detach<CR>")
  eq(
    last_message():find("the lane Notes has no provenance", 1, true) ~= nil,
    true,
    "a source lane has nothing to detach"
  )
end)

test(
  "paw.render of a derived take, a stack, a lane and a node makes source takes that keep where they came from",
  function()
    local part, source = keys_part(true)
    local voicing = lane_id(part, "Voicing")
    local _, lane_made = paw.render({ lane = voicing })
    eq(lane_made.lane, voicing, "a lane renders its store wire")
    T.settle()
    local made = voicing_clip(part)
    local takes = api.clip_get(made.id).takes
    eq({ takes.active, #takes.list, takes.list[2].rendered.producer }, { 2, 2, "test.up" }, "a source take of the lane")
    api.clip_take_select(made.id, 1)
    T.fails(
      function() paw.render({ clip = made.id, take = 2 }) end,
      "take 2 of the clip is a source take",
      "a source take is not rendered"
    )
    eq(api.clip_get(made.id).takes.active, 1, "and a refused render leaves the derived take playing")
    local _, clip_made = paw.render({ clip = made.id, take = 1 })
    eq(api.clip_get(made.id).takes.list[clip_made.take].rendered.producer, "test.up", "a derived take renders")
    api.clip_set(source.id, { modifiers = { { kind = "transpose", params = { semitones = 12 } } } })
    local _, stack_made = paw.render({ clip = source.id, stack = 1 })
    local entry = api.clip_get(source.id).takes.list[stack_made.take]
    eq({ entry.rendered.producer, entry.rendered.params.count }, { "modifiers", 1 }, "a stack renders")
    local text = api.part_graph_text(part.id) .. 'producer test.up #p2\n"Notes" -> #p2\n'
    eq(api.part_graph_apply(part.id, text).refused, false, "a producer with no store wire")
    local _, node_made = paw.render({ part = part.id, node = "p2" })
    T.settle()
    eq(lane_names(part.id), "Notes Voicing p2 render", "a node renders into a new lane")
    local rendered = paw.lane_derive.clips(part.id, node_made.lane)[1]
    eq(api.clip_get(rendered.id).takes.list[2].rendered.producer, "test.up", "its clips keep where they came from")
    T.fails(function() paw.render({ part = part.id }) end, "paw.render takes a path", "a source with no form")
  end
)
