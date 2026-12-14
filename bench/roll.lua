--- The keys of the piano roll on a large clip, against the budgets of its
--- design: a motion 15 ms, an edit of one note 30 ms with its undo step,
--- an operator over 1 000 notes 60 ms, and `:%quantize` over the clip
--- 60 ms. A pair of edits (`+` then `-`, `x` then `u`) keeps the clip the
--- same for the next run: its budget is
--- twice that of one edit.
---   paw --clean --no-plugins -l bench/roll.lua [notes] [reps]
--- A clip of `notes` notes (default 10 000), four a beat on a scale, with
--- the roll alone in a screen of 120 by 40. Each key is one turn as the
--- user makes it: the key, the sync, the undo step and one frame. Prints
--- one JSON line for each key, with the median, the smallest and the
--- largest processor time of the kernel thread over `reps` runs.
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local count, reps = ...
count, reps = tonumber(count) or 10000, tonumber(reps) or 25

local part = paw.add_part({ name = "Keys" })
part:add_device("synth")
local notes, scale = {}, { 0, 2, 4, 5, 7, 9, 11, 12 }
for i = 1, count do
  notes[i] = { pitch = 60 + scale[(i - 1) % #scale + 1], start = (i - 1) / 4, length = 0.25, velocity = 90 }
end
local clip = part:add_clip({ name = "long", start = 0, length = count / 4, notes = notes })
paw.flush()
api.undo_checkpoint()

local roll = paw.ui.views:get("pianoroll")
roll:edit(clip)
paw.ui.focus("pianoroll")
paw.keymap.feed("<C-w>o")
roll:set(60, 0)
api.ui_snapshot(120, 40)

--- One turn of `keys`: the keys, the sync, the undo step and a frame.
local function turn(keys)
  if type(keys) == "function" then
    keys()
  else
    paw.keymap.feed(keys)
  end
  paw.flush()
  api.undo_checkpoint()
  api.ui_snapshot(120, 40)
end

--- The processor time of the turns `keys` (a list of keys, or of
--- functions that act as one turn), `reps` times, after
--- `before` each time.
local function measure(name, keys, budget, before)
  local times = {}
  for i = 1, reps do
    if before then before() end
    local t = B.cpu_ms()
    for _, k in ipairs(keys) do
      turn(k)
    end
    times[i] = B.cpu_ms() - t
  end
  table.sort(times)
  B.emit({
    bench = "roll",
    key = name,
    notes = count,
    reps = reps,
    budget_ms = budget,
    cpu_ms_median = times[math.ceil(#times / 2)],
    cpu_ms_min = times[1],
    cpu_ms_max = times[#times],
    load = B.load(),
  })
end

local middle = count / 8
local function at_middle() roll:set(60, middle) end

measure("j", { "j" }, 15, at_middle)
measure("l", { "l" }, 15, at_middle)
measure("w", { "w" }, 15, at_middle)
measure("999l", { "999l" }, 15, at_middle)
measure("+ then -", { "+", "-" }, 60, at_middle)
measure("x then u", { "x", "u" }, 60, at_middle)
measure("v62W> (about 1 000 notes)", { "v62W>" }, 60, at_middle)
measure(":%quantize 1/32 (every note, on the grid already)", { ":%quantize 1/32<CR>" }, 60, at_middle)

--- Grab mode on 200 notes from the middle (visual `A` holds them so):
--- `l` moves the end of each held note, and Lua paints the frame of the
--- roll while notes are held. Each run starts a new grab on the clip as it
--- was: `<Esc>` writes the run before, and `u` takes it back.
local function grab_200()
  if paw.keymap.mode == "i" then
    turn("<Esc>")
    turn("u")
  end
  roll:set(60, middle)
  local held = {}
  for _, n in ipairs(paw.roll_clips.notes({ from = middle, to = middle + 60 })) do
    if #held < 200 then held[#held + 1] = n end
  end
  paw.roll_draw.grab_next(held, "end")
  turn(function() paw.keymap.set_mode("i") end)
end
measure("grab 200 notes: l", { "l" }, 30, grab_200)
turn("<Esc>")
turn("u")

--- A stack of three entries on the clip (transpose, quantize, velocity):
--- an edit with its sync, what the clip plays in a screen of 32 beats
--- beside its ink, and a motion on a screen with the ghosts of the roll.
--- The quantize to 1/2 moves half of the notes, so half of them show a
--- ghost, and the velocity gives each note a tick in the velocity lane.
api.clip_set(clip.id, {
  modifiers = {
    { kind = "transpose", params = { semitones = 2 } },
    { kind = "quantize", params = { strength = 0.5, grid = 0.5 } },
    { kind = "velocity", params = { add = -10 } },
  },
})
paw.flush()
api.undo_checkpoint()
local function screen_played() paw.modifiers.played(api.clip_get(clip.id), { from = middle, to = middle + 32 }) end
measure("a stack of 3 entries: + then -", { "+", "-" }, 60, at_middle)
measure("a stack of 3 entries: what a screen of 32 beats plays", { screen_played }, 15, at_middle)
measure("a stack of 3 entries: j on a screen with ghosts", { "j" }, 15, at_middle)
measure("a stack of 3 entries: l on a screen with ghosts", { "l" }, 15, at_middle)
api.clip_set(clip.id, { modifiers = {} })
paw.flush()
api.undo_checkpoint()

--- A set of 1 000 notes in visual mode, which the pointer or `m` makes: a
--- motion, `)m` to the next member, and a change of each member and back.
--- `places` is how many times the keys and the frame of one turn place the
--- notes of the set (`paw.selection.kind` `regions`): a count that does
--- not change with the load of the machine.
local note_kind = paw.selection.kinds.note
local regions, places = note_kind.regions, 0
note_kind.regions = function(refs)
  places = places + 1
  return regions(refs)
end
local function a_set()
  paw.keymap.feed("<Esc><Esc>")
  local refs = {}
  for _, n in ipairs(roll:ordered()) do
    if n.start >= middle and #refs < 1000 then refs[#refs + 1] = { kind = "note", id = n.id, owner = clip.id } end
  end
  roll:set(60, middle)
  paw.frontend.choose("note", refs)
  api.ui_snapshot(120, 40)
  places = 0
end
local function with_places(name, keys, budget)
  measure(name, keys, budget, a_set)
  B.emit({ bench = "roll", key = name, notes = count, places_per_rep = places })
end
with_places("a set of 1 000 notes: l", { "l" }, 15)
with_places("a set of 1 000 notes: )m", { ")m" }, 60)
with_places("a set of 1 000 notes: Ctrl-a then u", { "<C-a>", "u" }, 60)
--- `.` in visual mode does the last change of a set (`Ctrl-a` on the set)
--- on the set that is open: one turn, as a pair of edits with `u`.
local function a_set_after_a_change()
  a_set()
  turn("<C-a>")
  a_set()
end
measure("a set of 1 000 notes: . then u", { ".", "u" }, 60, a_set_after_a_change)
B.emit({ bench = "roll", key = "a set of 1 000 notes: . then u", notes = count, places_per_rep = places })
--- `.` in normal mode after the same change: it makes a set of the note
--- under the cursor and does the change on it.
local function normal_after_a_change()
  a_set_after_a_change()
  paw.keymap.feed("<Esc><Esc>")
  roll:set(60, middle)
  api.ui_snapshot(120, 40)
  places = 0
end
measure("after a change of 1 000 notes: . in normal mode then u", { ".", "u" }, 60, normal_after_a_change)
B.emit({
  bench = "roll",
  key = "after a change of 1 000 notes: . in normal mode then u",
  notes = count,
  places_per_rep = places,
})

--- A drag of the note at the cursor and the 999 others of the set, 16
--- columns to the right in two steps with a frame at each, let go, then
--- `u`: the pointer reads the notes of the set once for the gesture.
--- `notes_moved` counts the places of the clip whose start changed: 0
--- when the drag moved nothing.
local function drag_set()
  local rect
  for _, r in ipairs(paw.ui.rects) do
    if r.name == "pianoroll" then rect = r end
  end
  local times, moved = {}, 0
  for i = 1, reps do
    a_set()
    local first
    for _, n in ipairs(roll:ordered()) do
      if n.start >= middle then
        first = n
        break
      end
    end
    roll:set(first.pitch, first.start)
    api.ui_snapshot(120, 40)
    local g = roll.geometry
    local x = rect.x + g.keys + g.axis:x_of(first.start)
    local y = rect.y + g.head + (g.map.index[first.pitch] - g.first) * g.per
    local function m(kind, at) paw.ui.mouse({ kind = kind, x = at, y = y, button = "left", mods = "" }) end
    paw.mouse.forget()
    local before = {}
    for k, n in ipairs(clip:notes()) do
      before[k] = n.start
    end
    local t = B.cpu_ms()
    m("down", x)
    m("drag", x + 8)
    api.ui_snapshot(120, 40)
    m("drag", x + 16)
    api.ui_snapshot(120, 40)
    m("up", x + 16)
    paw.flush()
    api.undo_checkpoint()
    api.ui_snapshot(120, 40)
    local after = clip:notes()
    turn("u")
    times[i] = B.cpu_ms() - t
    moved = 0
    for k, n in ipairs(after) do
      if n.start ~= before[k] then moved = moved + 1 end
    end
  end
  table.sort(times)
  B.emit({
    bench = "roll",
    key = "a set of 1 000 notes: a drag of 16 columns, then u",
    notes = count,
    reps = reps,
    budget_ms = 120,
    cpu_ms_median = times[math.ceil(#times / 2)],
    cpu_ms_min = times[1],
    cpu_ms_max = times[#times],
    notes_moved = moved,
    load = B.load(),
  })
end
drag_set()
note_kind.regions = regions
paw.keymap.feed("<Esc><Esc>")

--- Eight lanes under the notes: velocity, five controllers with a move
--- each beat, the pitch wheel and the pressure. The keys move in the
--- velocity lane and in the last controller lane, which the curve editor
--- drives.
local controls = {}
for beat = 0, count / 4 - 1 do
  for _, number in ipairs({ 1, 7, 10, 11, 74 }) do
    controls[#controls + 1] = { start = beat, type = "cc", number = number, value = (beat % 8) / 8 }
  end
  controls[#controls + 1] = { start = beat, type = "bend", value = 0.5 }
  controls[#controls + 1] = { start = beat, type = "pressure", value = (beat % 4) / 4 }
end
clip:set_controls(controls)
paw.flush()
api.undo_checkpoint()
roll:edit(clip)
local lanes = roll:lanes(clip)
--- The note at the middle of the clip or after it: the keys before moved
--- some notes (`v62W>`).
local function middle_note()
  for _, n in ipairs(roll:ordered()) do
    if n.start >= middle then return n end
  end
end
local function in_lane(index)
  return function()
    local n = middle_note()
    roll:set(n.pitch, n.start)
    paw.editor.lanes.focus(lanes, index)
  end
end
measure("8 lanes: l in the velocity lane", { "l" }, 15, in_lane(1))
measure("8 lanes: + then - in the velocity lane", { "+", "-" }, 60, in_lane(1))
measure("8 lanes: l in a controller lane", { "l" }, 15, in_lane(6))
measure("8 lanes: Ctrl-w j", { "<C-w>j" }, 15, in_lane(1))
measure("8 lanes: + then - in a controller lane", { "+", "-" }, 60, in_lane(6))

--- Each note with a bend of its own from its middle, and the pitch bend
--- lane of the note: `w` from move to move and to the next note, and `+`
--- then `-` on a move.
for _, n in ipairs(clip:notes()) do
  controls[#controls + 1] = { start = n.start + n.length / 2, type = "bend", key = n.pitch, value = 1 / 48 }
end
table.sort(controls, function(a, b) return a.start < b.start end)
clip:set_controls(controls)
paw.flush()
api.undo_checkpoint()
measure("8 lanes and a bend on each note: l in a controller lane", { "l" }, 15, in_lane(6))
measure("8 lanes and a bend on each note: + then - in a controller lane", { "+", "-" }, 60, in_lane(6))
local function on_note()
  local n = middle_note()
  roll:set(n.pitch, n.start)
  paw.editor.lanes.focus(lanes, 0)
end
measure("a bend on each note: + then - on a note, which carries its bend", { "+", "-" }, 60, on_note)
measure("a bend on each note: ] then [ on a note (its velocity)", { "]", "[" }, 60, on_note)
local pitch = paw.editor.lanes.add(lanes, { kind = "pitch" })
measure("note lane: w in the pitch bend lane", { "w" }, 15, in_lane(pitch))
measure("note lane: w, + then - on a move of the note", { "w", "+", "-" }, 75, in_lane(pitch))

--- A clip of 2 000 notes with a bend on each note, once with a controller
--- move each beat (few CC) and once with CC1 each 1/64 beat (dense CC, 64
--- moves in each beat). A frame draws every note of the screen and reads
--- the bend of each, so the two frames must cost the same. The count is
--- the moves that the search for the bends of a note looks at, summed over
--- the notes of a frame: it does not change with the load of the machine.
--- It is read from the calls that the draw makes, so the same file gives
--- the number of an older build.
local dense_notes = math.min(count, 2000)
local scanned = 0
local note_data = require("paw.note_data")
local clip_moves = require("paw.clip_moves")
local function look_at(list, note)
  local finish = note.start + note.length - 1e-9
  local first = 0
  for _, c in ipairs(list) do
    local start = c.start or c.c.start
    if start >= note.start - 1e-9 and start < finish then first = first + 1 end
  end
  return first
end
local old_own, old_bends = note_data.own, clip_moves.own_bends
function note_data.own(controls, note, owner_of)
  scanned = scanned + look_at(controls, note)
  return old_own(controls, note, owner_of)
end
if old_bends then
  function clip_moves.own_bends(moves, note)
    scanned = scanned
      + look_at(clip_moves.subset(moves, "own bends", function(c) return c.type == "bend" and c.key ~= nil end), note)
    return old_bends(moves, note)
  end
end

local function density_row(name, per_beat)
  local dense_clip = part:add_clip({ name = name, start = 0, length = dense_notes / 4, notes = {} })
  local list, moves = {}, {}
  for i = 1, dense_notes do
    list[i] = { pitch = 60 + scale[(i - 1) % #scale + 1], start = (i - 1) / 4, length = 0.25, velocity = 90 }
  end
  dense_clip:set_notes(list)
  for i, n in ipairs(list) do
    moves[#moves + 1] = { start = n.start + n.length / 2, type = "bend", key = n.pitch, value = 1 / 48 }
  end
  for step = 0, dense_notes / 4 * per_beat - 1 do
    moves[#moves + 1] = { start = step / per_beat, type = "cc", number = 1, value = (step % 128) / 128 }
  end
  table.sort(moves, function(a, b) return a.start < b.start end)
  dense_clip:set_controls(moves)
  paw.flush()
  api.undo_checkpoint()
  roll:edit(dense_clip)
  roll:set(60, dense_notes / 8)
  api.ui_snapshot(120, 40)
  scanned = 0
  api.ui_snapshot(120, 40)
  local frame_scan = scanned
  local times = {}
  for i = 1, reps do
    local t = B.cpu_ms()
    for _ = 1, 4 do
      paw.keymap.feed("l")
      paw.flush()
      api.ui_snapshot(120, 40)
    end
    times[i] = (B.cpu_ms() - t) / 4
    paw.keymap.feed("<Esc>")
    roll:set(60, dense_notes / 8)
  end
  table.sort(times)
  B.emit({
    bench = "roll",
    key = name,
    notes = dense_notes,
    moves = #moves,
    reps = reps,
    moves_scanned_per_frame = frame_scan,
    cpu_ms_median = times[math.ceil(#times / 2)],
    cpu_ms_min = times[1],
    cpu_ms_max = times[#times],
    load = B.load(),
  })
end
density_row("a bend on each note, CC1 each beat: l and a frame", 1)
density_row("a bend on each note, CC1 each 1/64 beat: l and a frame", 64)
note_data.own, clip_moves.own_bends = old_own, old_bends
roll:edit(clip)

--- Four takes of the clip, with no moves: `)t` then `(t` change the take
--- that plays, and `\c` then `u` comp the bar at the cursor from the take
--- of the ghosts and undo it.
paw.editor.lanes.remove(lanes, pitch)
clip:set_controls({})
for k = 2, 4 do
  paw.takes.new(clip.id)
  for i, n in ipairs(notes) do
    n.pitch = 60 + scale[(i + k - 1) % #scale + 1]
  end
  clip:set_notes(notes)
end
paw.flush()
api.undo_checkpoint()
roll:edit(clip)
local function with_ghosts()
  roll:edit(clip)
  roll:set(60, middle)
  roll.ghost_take = 2
end
measure("4 takes: )t then (t", { ")t", "(t" }, 60, with_ghosts)
measure("4 takes: \\c (the bar at the cursor) then u", { "\\c", "u" }, 120, with_ghosts)

--- The same clip in the arrange view: `)t` there is `:take next`, the
--- code path of the takes before the piano roll had keys for them.
local function in_arrange()
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(middle)
end
measure("4 takes: arrange )t then (t", { ")t", "(t" }, 60, in_arrange)

--- The copy of the clip that a yank or a move keeps (`Clip:snapshot`):
--- the notes of the clip and of each of its takes, read into Lua.
local times = {}
for i = 1, reps do
  local t = B.cpu_ms()
  clip:snapshot()
  times[i] = B.cpu_ms() - t
end
table.sort(times)
B.emit({
  bench = "roll",
  key = "4 takes: the snapshot of the clip (a yank)",
  notes = count,
  reps = reps,
  budget_ms = 60,
  cpu_ms_median = times[math.ceil(#times / 2)],
  cpu_ms_min = times[1],
  cpu_ms_max = times[#times],
  load = B.load(),
})

--- A sung clip: the clip of `count` notes on the lane that a producer
--- reads, and the curve lane of the producer with the keys, over a note
--- with 500 points of its own pitch bend. `w` steps along the points,
--- `+` `-` change one, and each turn draws a frame. The count of reads is how many times the roll
--- read the part graph and the lanes of the part for the singer in a
--- turn: a draw reads them once at most, whatever the number of points.
dofile("tests/fixtures/stub_singer.lua")()
local voice = paw.add_part({ name = "Voice" })
local sung = voice:add_clip({ name = "sung", start = 0, length = count / 4, notes = notes })
paw.flush()
api.part_graph_apply(voice.id, api.part_graph_text(voice.id) .. 'producer voice #p1\n"Notes" -> #p1\n#p1 => "Sung"\n')
local held
for _, n in ipairs(sung:notes()) do
  if n.start >= middle then
    held = n
    break
  end
end
local points = {}
for i = 0, 499 do
  points[#points + 1] =
    { start = held.start + held.length * i / 500, type = "bend", key = held.pitch, value = (i % 16) / 64 }
end
sung:set_controls(points)
paw.flush()
api.undo_checkpoint()
roll:edit(sung)
local sung_lanes = roll:lanes(sung)
local curve = paw.editor.lanes.add(sung_lanes, { kind = "producer", number = 1 })
local singer_controls = require("paw.editor.controls")
local function sung_row(name, keys, budget)
  local times, reads = {}, {}
  for i = 1, reps do
    roll:set(held.pitch, held.start)
    paw.editor.lanes.focus(sung_lanes, curve)
    api.ui_snapshot(120, 40)
    local before = singer_controls.reads()
    local t = B.cpu_ms()
    for _, k in ipairs(keys) do
      turn(k)
    end
    times[i] = B.cpu_ms() - t
    reads[i] = singer_controls.reads() - before
  end
  table.sort(times)
  table.sort(reads)
  B.emit({
    bench = "roll",
    key = name,
    notes = count,
    points = #points,
    reps = reps,
    budget_ms = budget,
    singer_reads_max = reads[#reads],
    cpu_ms_median = times[math.ceil(#times / 2)],
    cpu_ms_min = times[1],
    cpu_ms_max = times[#times],
    load = B.load(),
  })
end
sung_row("a sung clip, a note with 500 points: w on a producer curve lane", { "w" }, 15)
sung_row("a sung clip, a note with 500 points: + then - on a producer curve lane", { "w", "+", "-" }, 75)
os.exit(0)
