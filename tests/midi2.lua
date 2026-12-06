-- MIDI 2.0 on the way out: the form a route sends in where the port takes
-- no MIDI 2.0 (its wire form is tested in crates/paw-types/src/midi_form.rs),
-- and the editor for controller moves, in the piano roll's strip and in the
-- event list.
local T = ...
local test, eq, near, fails, fresh = T.test, T.eq, T.near, T.fails, T.fresh
local api = paw.api

local A = paw.frontend.act

test("a MIDI output's form is checked, saved, undone and copied with the part", function()
  fresh()
  local t = paw.add_part({ name = "Hardware" })
  fails(function() t.midi_output = { port = "Synth", form = "midi3" } end, "unknown variant", "a form there is not")
  fails(function() t.midi_output = { port = "Synth", form = "mpe", members = 16 } end, "1 to 15", "a zone too wide")
  t.midi_output = { port = "Synth", channel = 2 }
  eq(t.midi_output.form, nil, "auto unless said: MIDI 2.0 where the port takes it, else plain")
  api.undo_checkpoint()
  t.midi_output = { port = "Synth", form = "mpe", members = 7 }
  api.undo_checkpoint()
  eq(paw.routes.midi_out_text(t:get()), "Synth · MPE", "said in words")
  paw.undo()
  eq(t.midi_output.form, nil, "undo takes the form back")
  paw.redo()
  eq(t.midi_output.form .. " " .. t.midi_output.members, "mpe 7", "redo brings it again")
  local path = T.scratch .. "/midi2.json"
  paw.project.save(path)
  paw.project.load(path)
  eq(paw.part("Hardware").midi_output.form, "mpe", "saved and loaded")
  eq(paw.part("Hardware"):duplicate().midi_output.members, 7, "a copy sends as the original does")
  -- Choosing another port keeps the form.
  paw.routes.set_midi_out(paw.part("Hardware").id, "Other", 3)
  eq(paw.part("Hardware").midi_output.form, "mpe", "the form stays with the route")
  fails(function() paw.routes.set_midi_out(paw.part("Hardware").id, "Other", 3, "loud") end, "auto, plain, mpe or cc14")
end)

test("the terminal and the window choose the form a part's MIDI output sends in", function()
  fresh()
  local t = paw.add_part({ name = "Hardware" })
  paw.cursor.set_part(t)
  paw.commands.exec("part.midi_out Some synth 5 mpe")
  eq(
    t.midi_output.port .. " " .. t.midi_output.channel .. " " .. t.midi_output.form,
    "Some synth 5 mpe",
    ":part.midi_out takes a form after the port and channel"
  )
  paw.commands.exec("part.midi_out Some synth cc14")
  eq(t.midi_output.form .. " " .. tostring(t.midi_output.channel), "cc14 nil", "or alone")
  local menu = paw.frontend.input_menu(t.id)
  local labels, checked = {}, nil
  for i, entry in ipairs(menu.midi_out_form) do
    labels[i] = entry.label
    if entry.checked then checked = i end
  end
  eq(#labels, 4, "the window's input menu lists the forms")
  eq(labels[checked], "MIDI 1.0 with 14-bit controllers", "the one chosen is checked")
  A.choose_input(t.id, "midi_out_form", 3)
  eq(t.midi_output.form, "mpe", "choosing one sets it")
  eq(t.midi_output.port, "Some synth", "and keeps the port")
  A.choose_input(t.id, "midi_out_channel", 4)
  eq(t.midi_output.form .. " " .. t.midi_output.channel, "mpe 3", "choosing a channel keeps the form")
  A.choose_input(t.id, "midi_out_form", 1)
  eq(t.midi_output.form, nil, "and back to MIDI 2.0 where the port takes it, which goes unsaid")
end)

-- The editor for controller moves.

local function starts(list)
  local out = {}
  for i, m in ipairs(list) do
    out[i] = string.format("%g", m.start)
  end
  return table.concat(out, " ")
end

--- The moves of `clip` whose places are `places`.
local function picked(clip, places)
  local all, out = clip:controls(), {}
  for i, place in ipairs(places) do
    out[i] = all[place]
  end
  return out
end

local function moves_clip()
  fresh()
  paw.project.tempo = 120
  paw.opt.note_grid, paw.opt.snap = 0.25, true
  local t = paw.add_part({ name = "Keys" })
  local clip = t:add_clip({ start = 0, length = 8, notes = { { pitch = "C4", start = 0, length = 1 } } })
  clip:set_controls({
    { start = 0, type = "cc", number = 1, value = 0.2 },
    { start = 1, type = "cc", number = 1, value = 0.4 },
    { start = 2, type = "cc", number = 1, value = 0.6 },
    { start = 3, type = "cc", number = 1, value = 0.8 },
    { start = 1, type = "bend", value = 0.5 },
    { start = 1.5, type = "cc", number = 74, value = 0.9 },
  })
  return clip
end

test("controller moves in the strip are chosen with a click or a box, moved, and taken away", function()
  local clip = moves_clip()
  local id = clip.id
  eq(
    A.select_controls(id, "cc", 1, 0.5, 0, 2.5, 1, "only"),
    2,
    "a box over two beats chooses the modulation moves there"
  )
  eq(starts(picked(clip, paw.controls.chosen(id))), "1 2", "and not the wheel or another controller in it")
  eq(A.select_controls(id, "cc", 1, 0, 0.5, 8, 1, "only"), 2, "a box can take only the high ones")
  eq(starts(picked(clip, paw.controls.chosen(id))), "2 3", "those above the middle")
  local first = paw.controls.chosen(id)[1]
  A.select_controls(id, "cc", 1, 0, 0, 0.1, 1, "add")
  eq(#paw.controls.chosen(id), 3, "Shift adds to them")
  A.select_control(id, first, "toggle")
  eq(starts(picked(clip, paw.controls.chosen(id))), "0 3", "Ctrl takes one out")
  -- Dragged a beat and a bit later and a tenth up: the first lands on the grid.
  local stamp = api.clip_get(id).control_stamp
  A.move_controls(id, 1.1, 0.1)
  eq(api.clip_get(id).control_stamp ~= stamp, true, "the clip says its moves changed, for the window to fetch them")
  local moved = picked(clip, paw.controls.chosen(id))
  eq(starts(moved), "1 4", "moved on, still the chosen ones")
  near(moved[1].value, 0.3, 1e-9, "and up")
  near(moved[2].value, 0.9, 1e-9, "both of them")
  A.move_controls(id, 0, 5)
  near(picked(clip, paw.controls.chosen(id))[2].value, 1, 1e-9, "no higher than the top")
  api.undo_checkpoint()
  eq(A.remove_chosen_controls(id), 2, "Delete takes the chosen away")
  api.undo_checkpoint()
  local left = {}
  for _, m in ipairs(clip:controls()) do
    left[#left + 1] = m.type .. (m.number or "") .. "@" .. m.start
  end
  eq(table.concat(left, " "), "cc1@1 bend@1 cc74@1.5 cc1@2", "the rest stay")
  paw.undo()
  eq(#clip:controls(), 6, "undo brings them back")
  eq(#paw.controls.chosen(id), 0, "and an edit made otherwise lets go of the chosen")
  -- The piano roll's x takes chosen moves away too.
  paw.ui.views:get("pianoroll"):edit(clip)
  A.select_all_controls(id, "bend")
  eq(#paw.controls.chosen(id), 1, "every move of the strip's kind")
  paw.keymap.feed("x")
  eq(#clip:controls(), 5, "x in the piano roll deletes the chosen moves")
  eq(#clip:notes(), 1, "and not the note under the cursor")
end)

test("a line of controller moves replaces those between its ends, a move to each grid step", function()
  local clip = moves_clip()
  local id = clip.id
  eq(A.line_controls(id, "cc", 1, 2, 1, 1, 0), 5, "from beat 1 to 2 in quarter beats, either way round")
  local line = {}
  for _, m in ipairs(clip:controls()) do
    if m.type == "cc" and m.number == 1 then line[#line + 1] = string.format("%g=%g", m.start, m.value) end
  end
  eq(table.concat(line, " "), "0=0.2 1=0 1.25=0.25 1.5=0.5 1.75=0.75 2=1 3=0.8", "a ramp, the moves outside it kept")
  eq(#paw.controls.chosen(id), 5, "the line is then chosen, to move it")
  -- The wheel rests in the middle of the strip.
  A.line_controls(id, "bend", nil, 4, 0.5, 5, 1, true)
  local bends = {}
  for _, m in ipairs(clip:controls()) do
    if m.type == "bend" and m.start >= 4 then bends[#bends + 1] = m end
  end
  eq(#bends, 33, "off the grid, a move to each 32nd of a beat")
  near(bends[1].value, 0, 1e-9, "from rest")
  near(bends[#bends].value, 1, 1e-9, "to the top")
  paw.ui.views:get("pianoroll"):edit(clip)
  paw.commands.exec("controls.line cc 7 0 127")
  local volume = {}
  for _, m in ipairs(clip:controls()) do
    if m.type == "cc" and m.number == 7 then volume[#volume + 1] = m end
  end
  eq(#volume, 32, ":controls.line draws across the whole clip without a selection")
  near(volume[#volume].value, 1, 1e-9, "up to 127")
end)

test("the event list shows every note and move in time order and changes each cell in place", function()
  fresh()
  paw.project.tempo = 120
  local t = paw.add_part({ name = "Keys" })
  local clip = t:add_clip({
    start = 4,
    length = 4,
    notes = {
      { pitch = "C4", start = 0, length = 1, velocity = 100 },
      { pitch = "E4", start = 1, length = 0.5, velocity = 90 },
    },
  })
  clip:set_controls({
    { start = 0.5, type = "cc", number = 74, value = 0.5 },
    { start = 1, type = "bend", key = "E4", value = 1 / 48 },
  })
  local id = clip.id
  local function table_of()
    local out = {}
    for i, row in ipairs(paw.controls.rows(id)) do
      local c = paw.controls.cells(id, row)
      out[i] = table.concat({ c.time, c.kind, c.which, c.value, c.length }, "|")
    end
    return out
  end
  local rows = table_of()
  eq(rows[1], "2.1.00|note|C4|100|1", "a note: where, what, how hard, how long")
  eq(rows[2], "2.1.50|cc|74|63.5|", "a controller in seven-bit steps, finer ones as decimals")
  eq(rows[3], "2.2.00|note|E4|90|0.5", "notes before moves at the same time")
  eq(rows[4], "2.2.00|bend|E4|+100 cents|", "a note's own bend in cents")
  local function row(n) return paw.controls.rows(id)[n] end
  paw.controls.edit(id, row(2), "value", "100")
  near(clip:controls()[1].value, 100 / 127, 1e-9, "a value typed in")
  paw.controls.edit(id, row(4), "value", "-200 cents")
  near(clip:controls()[2].value, -2 / 48, 1e-9, "a bend in cents")
  paw.controls.edit(id, row(1), "which", "D4")
  eq(clip:notes()[1].pitch, 62, "a note's pitch by name")
  paw.controls.edit(id, row(1), "time", "2.3.50")
  near(clip:notes()[2].start, 2.5, 1e-9, "a time as bar.beat.hundredths moves the note")
  eq(table_of()[1], "2.1.50|cc|74|100|", "the list is in time order again")
  fails(function() paw.controls.edit(id, row(1), "kind", "bend") end, "kind stays", "a row's kind")
  fails(function() paw.controls.edit(id, row(1), "time", "12.1") end, "outside the clip", "a time past the clip")
  fails(
    function() paw.controls.edit(id, row(1), "value", "loud") end,
    "a value is a number",
    "a value that is no number"
  )
  paw.controls.remove_row(id, row(1))
  eq(#clip:controls(), 1, "a move taken away")
  paw.controls.add(id, 3, "cc", 11)
  local all = table_of()
  eq(all[#all], "2.4.00|cc|11|0|", "a move added")
end)

test(
  "the event list shows the roll's clip in its window, its keys change a cell, and the window opens it alone",
  function()
    fresh()
    local t = paw.add_part({ name = "Keys" })
    local clip =
      t:add_clip({ start = 0, length = 4, notes = { { pitch = "C4", start = 0, length = 1, velocity = 100 } } })
    clip:set_controls({ { start = 1, type = "cc", number = 1, value = 0 } })
    paw.ui.views:get("pianoroll"):edit(clip)
    paw.keymap.feed("E")
    eq(paw.ui.focused, "eventlist", "E in the piano roll lists its clip's events")
    paw.keymap.feed("jlll<CR><C-u>64<CR>")
    near(clip:controls()[1].value, 64 / 127, 1e-9, "Enter asks for the cell's text, and sets it")
    paw.keymap.feed("kx")
    eq(#clip:notes(), 0, "x deletes the row under the cursor")
    paw.keymap.feed("q")
    eq(paw.ui.focused, "pianoroll", "q shows the roll again")
    A.open_event_list(clip.id)
    local open = false
    for _, w in ipairs(paw.canvas.windows()) do
      open = open or w.name == "eventlist"
    end
    eq(open, true, "the window's piano roll opens it in a window of its own")
    paw.canvas.close("eventlist")
  end
)
