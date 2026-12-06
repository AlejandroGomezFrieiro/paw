--- Tests of the stack panel (paw/views/stack.tl): the modifiers of a MIDI
--- clip, or of a MIDI lane, as rows that the keys change, each change one
--- undo step; and `:clip.recipe` (paw/views/stack_recipe.tl), the same
--- stack as text. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

--- The lines of the text buffer that has the keys.
local function lines()
  local out = {}
  for i, l in ipairs(paw.textbuf.buf().state.text.lines) do
    out[i] = l.text
  end
  return out
end

local W, H = 120, 24

--- The last message, as the command line shows it.
local function said() return paw.ui.messages[#paw.ui.messages].text end

--- A part with a clip `riff` of four beats (C4 D4 E4 F4, velocity 100) that
--- plays with transpose 3 and quantize 1/16 at 60 %; the cursor on the clip
--- in the arrange view. Gives the part and the clip.
local function riff()
  T.fresh()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.focus("arrange")
  paw.ui.views:get("stack").row = 1
  T.after(function()
    paw.keymap.feed("<Esc><Esc>")
    paw.ui.hide("stack")
    paw.ui.views:get("stack").pin = nil
    paw.ui.focus("arrange")
  end)
  local t = paw.add_part({ name = "Keys" })
  local notes = {}
  for i, pitch in ipairs({ 60, 62, 64, 65 }) do
    notes[i] = { pitch = pitch, start = i - 1, length = 1, velocity = 100 }
  end
  local clip = t:add_clip({ name = "riff", start = 0, length = 4, notes = notes })
  api.clip_set(clip.id, {
    modifiers = {
      { kind = "transpose", params = { semitones = 3 } },
      { kind = "quantize", params = { strength = 0.6, grid = 0.25 } },
    },
  })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  api.undo_checkpoint()
  return t, clip
end

--- The modifiers of the clip lane `lane`, as a list (empty for none).
local function lane_stack(t, lane)
  for _, l in ipairs(paw.lanes.clip_lanes(t.id)) do
    if l.id == lane.id then return l.modifiers or {} end
  end
end

--- The stack of a clip in the words of its recipe, one entry on each line.
local function recipe(clip) return api.modifier_recipe(api.clip_get(clip.id).modifiers or {}) end

--- Put the cursor of the panel on row `n`.
local function row(n) keys(n .. "G") end

test(
  "the stack panel: <Space>cs shows and hides it, + ] c gcc x change entries as one undo step each, and K describes one",
  function()
    local start_options = paw.option.snapshot()
    do
      riff()
      keys("<Space>cs")
      eq({ paw.ui.visible("stack"), paw.ui.focused }, { true, "stack" }, "the panel has the keys")
      T.expect_screen("clip", W, H, { styles = false })
      T.expect_screen("clip_80", 80, H, { styles = false })
      keys("<C-w>p<Space>cs")
      eq(paw.ui.visible("stack"), false, "the panel is hidden")
    end
    do
      paw.option.restore(start_options)
      local _, clip = riff()
      keys("<Space>cs")
      row(3)
      keys("+")
      eq(recipe(clip):match("quantize[^\n]*"), "quantize strength=61% grid=1/16", "+ raises the strength")
      eq(said(), "riff: quantize strength 61%", "the message")
      keys("]")
      eq(recipe(clip):match("quantize[^\n]*"), "quantize strength=61% grid=1/8", "] doubles the grid")
      keys("uu")
      eq(recipe(clip):match("quantize[^\n]*"), "quantize strength=60% grid=1/16", "two undo steps")
    end
    do
      paw.option.restore(start_options)
      local _, clip = riff()
      keys("<Space>cs")
      row(5)
      keys("c<C-u>1/8t<CR>")
      eq(recipe(clip):match("quantize[^\n]*"), "quantize strength=60% grid=1/8t", "a triplet")
      keys("c<C-u>fast<CR>")
      eq(said(), "grid: `fast` is not a number", "the message says why")
      eq(recipe(clip):match("quantize[^\n]*"), "quantize strength=60% grid=1/8t", "the value stays")
    end
    do
      paw.option.restore(start_options)
      local _, clip = riff()
      keys("<Space>cs")
      row(1)
      keys("gcc")
      eq(recipe(clip):match("^[^\n]*"), "off transpose semitones=3", "gcc turns it off")
      keys("~")
      eq(recipe(clip):match("^[^\n]*"), "transpose semitones=3", "~ turns it on")
      row(4)
      keys("x")
      eq(recipe(clip):match("quantize[^\n]*"), "quantize grid=1/16", "x puts the strength at its default")
      row(1)
      keys("x")
      eq(recipe(clip), "quantize grid=1/16\n", "x on a heading removes the entry")
      eq(said(), "riff: removed modifier 1 (transpose)", "the message")
    end
    do
      paw.option.restore(start_options)
      riff()
      keys("<Space>cs")
      row(3)
      keys("K")
      eq(T.hover_text():find("Modifier 2 of riff", 1, true) ~= nil, true, "the entry")
      eq(T.hover_text():find("grid", 1, true) ~= nil, true, "its values")
    end
  end
)

test(
  "the stack panel: a adds, Alt-j moves, dd and p cut and put back, and \\a, <Space>ca and <Space>cA render",
  function()
    local start_options = paw.option.snapshot()
    do
      local _, clip = riff()
      keys("<Space>cs")
      row(1)
      keys("a")
      keys("velocity<CR>")
      eq(said(), "riff: added velocity as modifier 2", "the message")
      eq(api.clip_get(clip.id).modifiers[2].kind, "velocity", "after the entry")
      keys("<A-j>")
      eq(api.clip_get(clip.id).modifiers[3].kind, "velocity", "Alt-j moves it down")
      keys("<A-k>")
      eq(api.clip_get(clip.id).modifiers[2].kind, "velocity", "the cursor stays on it: Alt-k moves it up again")
      keys("<A-j>")
      keys("dd")
      eq(#api.clip_get(clip.id).modifiers, 2, "dd cuts it")
      keys("ggp")
      eq(api.clip_get(clip.id).modifiers[2].kind, "velocity", "p puts it after the first entry")
    end
    do
      paw.option.restore(start_options)
      local _, clip = riff()
      keys("<Space>cs")
      row(1)
      keys("\\a")
      eq(recipe(clip), "quantize strength=60% grid=1/16\n", "the first entry is rendered")
      local pitches = {}
      for i, n in ipairs(api.clip_notes(clip.id)) do
        pitches[i] = n.pitch
      end
      eq(table.concat(pitches, " "), "63 65 67 68", "into the notes")
      keys("u")
      eq(#api.clip_get(clip.id).modifiers, 2, "one undo step")
    end
    do
      paw.option.restore(start_options)
      local _, clip = riff()
      keys("<Space>ca")
      keys("velocity<CR>")
      eq(api.clip_get(clip.id).modifiers[3].kind, "velocity", "at the end")
      keys("<Space>cA")
      eq(#(api.clip_get(clip.id).modifiers or {}), 0, "the stack is rendered")
    end
  end
)

--- Give the part `t` a second MIDI lane, Lead, so that its lanes show as
--- rows, and put the cursor on the row of its first lane. Gives that lane.
local function on_lane_row(t)
  local project = api.undo_project()
  for _, p in ipairs(project.parts) do
    if p.id == t.id then
      local most = 0
      for _, q in ipairs(project.parts) do
        for _, lane in ipairs(q.lanes) do
          most = math.max(most, lane.id, lane.active or 0)
        end
      end
      local copy = api.json_decode(api.json_encode(p.lanes[1]))
      copy.id, copy.name, copy.active = most + 1, "Lead", most + 2
      copy.takes = { { id = most + 2, name = "1" } }
      p.lanes[#p.lanes + 1] = copy
    end
  end
  api.project_replace(project)
  paw.flush()
  api.undo_checkpoint()
  paw.ui.focus("arrange")
  keys("za")
  T.after(function() paw.lanes.open(t.id, false) end)
  local lane = paw.lanes.clip_lanes(t.id)[1]
  keys("j")
  eq(paw.cursor.source(), lane.id, "the cursor is on the lane row")
  return lane
end

test("the stack panel shows a lane's stack on its row, and the part row off a clip with one lane", function()
  local start_options = paw.option.snapshot()
  do
    local t, clip = riff()
    local lane = on_lane_row(t)
    keys("<Space>ca")
    keys("velocity<CR>")
    eq(lane_stack(t, lane)[1].kind, "velocity", "the lane has the entry")
    eq(#api.clip_get(clip.id).modifiers, 2, "the clip keeps its own")
    keys("<Space>cs")
    keys("2G+")
    eq(said(), "the lane Notes: velocity add 1", "the message names the lane")
    T.expect_screen("lane", W, H, { styles = false })
    keys("\\a")
    eq(
      said(),
      "a lane stack does not render: render the stack of each clip of the lane",
      "a lane stack does not render"
    )
    keys("uu")
    eq(#lane_stack(t, lane), 0, "two undo steps")
  end
  do
    paw.option.restore(start_options)
    local t, clip = riff()
    local lane = paw.lanes.clip_lanes(t.id)[1]
    paw.cursor.set_beat(8)
    eq(paw.cursor.clip(), nil, "the cursor is on no clip")
    keys("<Space>ca")
    keys("velocity<CR>")
    eq(lane_stack(t, lane)[1].kind, "velocity", "the lane has the entry")
    eq(#api.clip_get(clip.id).modifiers, 2, "the clip keeps its own")
    keys("<Space>cs")
    T.expect_screen("one-lane", W, H, { styles = false })
    keys("<Esc>u")
    eq(#lane_stack(t, lane), 0, "one undo step")
  end
end)

test(
  ":clip.recipe edits the stack as text, :w sets it as one undo step, and a line that does not read changes nothing",
  function()
    local start_options = paw.option.snapshot()
    do
      local _, clip = riff()
      keys(":clip.recipe<CR>")
      eq(lines(), { "transpose semitones=3", "quantize strength=60% grid=1/16" }, "the recipe")
      keys("ggIoff <Esc>")
      keys("Govelocity scale=80%<Esc>")
      keys(":w<CR>")
      eq(
        recipe(clip),
        "off transpose semitones=3\nquantize strength=60% grid=1/16\nvelocity scale=80%\n",
        "the stack of the text"
      )
      eq(said(), "riff: 3 modifiers from the recipe", "the message")
      api.undo()
      eq(recipe(clip), "transpose semitones=3\nquantize strength=60% grid=1/16\n", "one undo step")
    end
    do
      paw.option.restore(start_options)
      local _, clip = riff()
      keys(":clip.recipe<CR>")
      keys("Goquantize strength=2<Esc>")
      keys(":w<CR>")
      eq(recipe(clip), "transpose semitones=3\nquantize strength=60% grid=1/16\n", "the stack stays")
      local list = paw.qf.current()
      eq(#list.entries, 1, "one error")
      eq(list.entries[1].location.selector.line, 3, "on line 3")
      keys(":e!<CR>")
    end
  end
)
