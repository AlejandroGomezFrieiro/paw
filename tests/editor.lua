local T = ...
local test, eq, fails = T.test, T.eq, T.fails
local L = paw.layout
local TPQ = paw.timegrid.TPQ

local function start() return T.start({ reset = T.restore_layout }) end

--- Define the editor `name` for the test, and take it away after.
local function define(name, spec)
  local e = paw.editor.define(name, spec)
  T.after(function() paw.editor.editors:remove(name) end)
  return e
end

--- A second note editor: a list of the notes of its clip, with a cursor
--- of a pitch and a tick, as a view of placement view.
local function note_list()
  local view = {
    title = "Notes",
    focusable = true,
    pitch = 60,
    tick = 0,
    window_state = { "clip_id", "pitch", "tick" },
  }
  function view:clip() return self.clip_id and paw.clip(self.clip_id) or nil end
  function view:beat() return self.tick / TPQ end
  function view:set(pitch, beat)
    if pitch then self.pitch = pitch end
    if beat then self.tick = math.floor(beat * TPQ + 0.5) end
  end
  function view:edit(clip)
    self.clip_id, self.tick = clip.id, 0
    paw.ui.edit("notelist")
  end
  function view:render(buf)
    local clip = self:clip()
    buf:text(0, 0, clip and ("notes of " .. clip.name) or "no clip")
    for i, n in ipairs(clip and clip:notes() or {}) do
      buf:text(0, i, paw.music.name(n.pitch) .. " at " .. n.start)
    end
  end
  paw.ui.view("notelist", view)
  define("notelist", { kinds = { "midi" }, placement = "view", view = "notelist", title = "Note list" })
  T.after(function()
    paw.ui.views:remove("notelist")
    paw.ui.locators.notelist = nil
  end)
  paw.keymap.set(
    "]d",
    function(ctx) paw.diagnostic.jump(1, ctx.count) end,
    { view = "notelist", desc = "Next diagnostic" }
  )
  T.after(function() paw.keymap.del("]d", { view = "notelist" }) end)
  return view
end

local function riff()
  local part = paw.add_part({ name = "Keys" })
  local clip = part:add_clip({
    start = 4,
    length = 8,
    name = "riff",
    notes = {
      { pitch = 60, start = 0, length = 1 },
      { pitch = 64, start = 1, length = 1 },
      { pitch = 67, start = 5, length = 1 },
    },
  })
  paw.cursor.set_part(part)
  paw.cursor.set_beat(4)
  return part, clip
end

test(
  "editor: a spec is checked and an unknown field is refused with its name; each kind has a default, and paw.opt.editors overrides it",
  function()
    start()
    local cases = {
      { { kinds = { "midi" }, placement = "view", view = "x", colour = "red" }, "unknown field `colour`" },
      { { placement = "view", view = "x" }, "kinds" },
      { { kinds = { "midi" }, placement = "window", view = "x" }, "placement" },
      { { kinds = { "midi" }, placement = "view" }, "`view`" },
      { { kinds = { "midi" }, placement = "tool" }, "program" },
      { { kinds = { "midi" }, placement = "view", view = "x", live = 1 }, "`live`" },
      { { kinds = { "midi" }, placement = "program", program = { name = "p", argv = { "p" } } }, "exchange" },
      { { kinds = { "midi" }, placement = "view", view = "x", default = true }, "pianoroll" },
    }
    for _, case in ipairs(cases) do
      fails(function() paw.editor.define("broken", case[1]) end, case[2], case[2])
    end
    eq(paw.editor.get("broken"), nil, "no broken editor is kept")
    note_list()
    eq(paw.editor.default("midi").name, "pianoroll", "the piano roll is the default of MIDI clips")
    local names = {}
    for _, e in ipairs(paw.editor.list("midi")) do
      names[#names + 1] = e.name
    end
    eq(table.concat(names, " "), "eventlist notelist pianoroll", "the editors of MIDI clips")
    paw.opt.editors = { midi = "notelist" }
    eq(paw.editor.default("midi").name, "notelist", "the option chooses another")
    local _, clip = riff()
    T.keys("<CR>")
    eq(paw.ui.focused, "notelist", "Enter on a clip opens the editor that the option chooses")
    local subject = paw.editor.current()
    eq(
      subject.editor .. " " .. tostring(subject.clip == clip.id) .. " " .. subject.cursor.pitch,
      "notelist true 60",
      "the subject of the focused editor"
    )
    eq(subject.owner, clip:get().part, "the part that owns the clip")
  end
)

test(
  "editor: :editor opens the clip in a named editor, its picker lists the editors, and a tool or program editor is refused in words",
  function()
    start()
    note_list()
    local _, clip = riff()
    T.keys(":editor notelist<CR>")
    eq(paw.ui.focused, "notelist", ":editor notelist opens the note list")
    eq(paw.ui.views:get("notelist").clip_id, clip.id, "on the clip under the cursor")
    eq(paw.ui.message.text, "riff in Note list", "and says so")
    T.keys(":editor<CR>")
    eq(paw.ui.float and paw.ui.float.title, "Editors of midi clips", "without a name, a picker")
    T.keys("piano<CR>")
    eq(paw.ui.focused, "pianoroll", "the editor chosen in the picker opens")
    eq(paw.ui.views:get("pianoroll").clip_id, clip.id, "on the clip of the editor before")
    T.keys(":editor nothing<CR>")
    eq(paw.ui.message.text, "no editor nothing: `:editor` lists those of midi clips", "an unknown name is said")
    define("drawtool", {
      kinds = { "midi" },
      placement = "tool",
      title = "Draw tool",
      live = 1,
      program = { name = "drawtool", argv = { "drawtool", "{socket}" } },
    })
    define("outside", {
      kinds = { "midi" },
      placement = "program",
      title = "Outside",
      exchange = "midi",
      returns = "take",
      program = { name = "outside", argv = { "outside", "{file}" } },
    })
    T.keys(":editor drawtool<CR>")
    eq(paw.ui.message.text, "Draw tool: this paw cannot host a tool view yet", "a tool editor")
    T.keys(":editor outside<CR>")
    eq(paw.ui.message.text, "Outside: this paw cannot run an outside program as an editor yet", "a program editor")
    eq(paw.ui.focused, "pianoroll", "and the window stays")
  end
)

test("editor: a second note editor gets Ex ranges and diagnostics with real keys", function()
  start()
  local view = note_list()
  local part, clip = riff()
  local other =
    part:add_clip({ start = 20, length = 4, name = "other", notes = { { pitch = 48, start = 0, length = 1 } } })
  T.keys(":editor notelist<CR>")
  eq(paw.ui.focused, "notelist", "the note list has the keys")
  T.keys(":%d<CR>")
  eq(#clip:notes(), 0, ":%d deletes the notes of its clip")
  eq(#other:notes(), 1, "and of no other clip")
  T.keys("u")
  eq(#clip:notes(), 3, "one undo step")
  T.keys(":.d<CR>")
  eq(#clip:notes(), 1, ":.d deletes the notes of the cursor's bar")
  eq(clip:notes()[1].pitch, 67, "and keeps the note of the next bar")
  T.keys("u")
  paw.diagnostic.set("lint", clip, {
    { notes = { 3 }, severity = "error", rule = "range", message = "G4 is out of range" },
  })
  paw.diagnostic.set("lint", other, { { notes = { 1 }, severity = "warning", rule = "range", message = "low" } })
  T.after(function() paw.diagnostic.reset("lint") end)
  T.keys("]d")
  eq(view.pitch .. " " .. view:beat(), "67 5", "]d goes to the note of the diagnostic")
  local status = {}
  for _, piece in ipairs(paw.diagnostic.status() or {}) do
    status[#status + 1] = piece[1]
  end
  eq(table.concat(status), "E1", "the status line counts the diagnostics of its clip alone")
end)

--- The state of the view `name` in its window that shows the clip, read
--- through the window: each window of an editor keeps its own cursor.
local function shown(name) return paw.ui.instance_of(L.find(paw.ui.layout, name)) end

test(
  "editor: <Space>ve shows the clip of the roll in the event list in the same window, and Ctrl-^ goes back",
  function()
    start()
    local _, clip = riff()
    T.keys("<CR>w")
    local roll = paw.ui.views:get("pianoroll")
    eq(roll.tick, 5 * TPQ, "w in the roll goes to the second note")
    T.keys("<leader>ve")
    eq(paw.ui.float and paw.ui.float.title, "Editors of midi clips", "<Space>ve lists the editors of the clip's kind")
    T.keys("eventlist<CR>")
    eq(paw.ui.focused, "eventlist", "the event list takes the window")
    eq(#L.windows(), 1, "in place of the roll")
    local list = shown("eventlist")
    eq(list.clip_id, clip.id, "on the clip of the roll")
    eq(list.row .. " " .. list.pitch .. " " .. list.tick, "2 64 " .. 5 * TPQ, "with the cursor on the note of the roll")
    eq(paw.ui.message.text, "riff in Event list", "and says so")
    T.keys("<leader>ve")
    T.keys("pianoroll<CR>")
    eq(paw.ui.focused, "pianoroll", "<Space>ve in the list goes back to the roll")
    T.keys("<C-^>")
    eq(paw.ui.focused, "eventlist", "Ctrl-^ shows the editor before again")
  end
)

test("editor: Enter opens the roll at the arrange tick, and zw gives the arrange cursor the roll's tick", function()
  start()
  local part, clip = riff()
  paw.cursor.set_beat(9)
  T.keys("<CR>")
  local roll = paw.ui.views:get("pianoroll")
  eq(paw.ui.focused, "pianoroll", "Enter opens the roll in place")
  eq(roll.tick, 9 * TPQ, "at the tick of the arrange cursor")
  eq(paw.ui.message.text, "Song › Keys › riff · `zw` goes up", "Enter says the path and the way up")
  T.keys("b")
  eq(roll.tick, 5 * TPQ, "b goes to the note before")
  T.advance(2100)
  T.keys("<Esc><Esc>")
  eq(
    paw.ui.message.text:find("zw goes up to the arrange view", 1, true) ~= nil,
    true,
    "a second Esc tells the way up: " .. paw.ui.message.text
  )
  T.keys("zw")
  eq(paw.ui.focused, "arrange", "zw gives the window back to the arrange view")
  eq(#L.windows(), 1, "in the same window")
  eq(paw.cursor.tick, 5 * TPQ, "the arrange cursor takes the tick of the roll")
  eq(paw.cursor.part_id(), part.id, "on the part of the clip")
  eq(roll.clip_id, clip.id, "the roll keeps its clip")
end)

test("editor: zw in the arrange view does nothing, and zW in the roll goes up too", function()
  start()
  riff()
  T.keys("zw")
  eq(paw.ui.focused, "arrange", "zw with no editor does nothing")
  T.keys("<CR>")
  T.keys("zW")
  eq(paw.ui.focused, "arrange", "zW goes up to the arrange view too")
end)

test(
  "editor: zw in a roll beside the arrange view gives the keys to the arrange view, at the time of the roll",
  function()
    start()
    local part = riff()
    local other = paw.add_part({ name = "Bass" })
    paw.opt.editor_open = "split"
    T.keys("<CR>w")
    eq(paw.ui.focused, "pianoroll", "the roll has the keys")
    paw.cursor.set_part(other)
    T.keys("zw")
    eq(paw.ui.focused, "arrange", "zw gives the keys to the arrange view")
    eq(#L.windows(), 2, "the roll stays in its window")
    eq(paw.cursor.tick, 5 * TPQ, "the arrange cursor takes the tick of the roll")
    eq(paw.cursor.part_id(), part.id, "on the part of the clip")
    T.keys("<C-w>p")
    eq(paw.ui.focused, "pianoroll", "Ctrl-w p goes back to the roll")
  end
)

test("editor: a jump in time moves the cursor of the editor, in a clip that starts late too", function()
  for _, row in ipairs({
    { ":2.2<CR>", 5, "a place" },
    { ":2<CR>", 4, "a bar" },
    { "@2|", 4, "a bar of the song" },
    { "'a", 5, "a mark" },
  }) do
    for view, open in pairs({ eventlist = "<CR>EG", pianoroll = "<CR>$" }) do
      start()
      riff()
      paw.marks.set(5, { letter = "a" })
      T.keys(open)
      T.keys(row[1])
      eq(paw.ui.focused .. " " .. shown(view).tick, view .. " " .. row[2] * TPQ, row[3])
    end
  end
end)

test("editor: ]z and [z open the next and the clip before on the lane, and say where", function()
  start()
  local part = riff()
  part:add_clip({ start = 16, length = 4, name = "tail", notes = { { pitch = 62, start = 1, length = 1 } } })
  T.keys("<CR>]z")
  local roll = paw.ui.views:get("pianoroll")
  eq(paw.clip(roll.clip_id).name, "tail", "]z opens the next clip")
  eq(roll.tick, 16 * TPQ, "at its start")
  eq(paw.ui.message.text, "tail · clip 2 of 2 on Keys", "and says where")
  T.keys("]z")
  eq(paw.ui.message.text, "no clip after tail on Keys", "]z at the last clip says so")
  T.keys("[z")
  eq(paw.clip(roll.clip_id).name, "riff", "[z goes back")
  T.keys("zw")
  eq(paw.cursor.tick, 4 * TPQ, "zw after ]z [z gives the arrange cursor the place in the clip it shows")
end)

test(
  "editor: E in the roll shows the event list in its window, K names its cells, and the list changes a cell as one undo step",
  function()
    start()
    local _, clip = riff()
    T.keys("<CR>E")
    eq(paw.ui.focused, "eventlist", "E shows the list")
    eq(#L.windows(), 1, "in the window of the roll")
    T.keys("K")
    local text = T.hover_text()
    eq(text:find("Length  1", 1, true) ~= nil, true, "K names each cell of the row, the length too: " .. text)
    eq(text:find("Which   C4", 1, true) ~= nil, true, "and the pitch")
    paw.ui.close()
    T.keys("lll")
    T.keys("<CR>")
    T.keys("<C-u>99<CR>")
    local function velocity_of_c4()
      for _, n in ipairs(clip:notes()) do
        if n.pitch == 60 then return n.velocity end
      end
    end
    eq(velocity_of_c4(), 99, "Enter types the cell under the cursor")
    eq(paw.ui.message.text, "value 99", "and says so")
    T.keys("u")
    eq(velocity_of_c4(), 100, "one u puts it back")
    T.keys("x")
    eq(#clip:notes(), 2, "x deletes the row")
    eq(paw.ui.message.text, "note deleted", "and says so")
    T.keys("u")
    eq(#clip:notes(), 3, "one u brings the row back")
    T.keys("a<CR>")
    eq(#clip:controls(), 1, "a adds a move")
    eq(paw.ui.message.text, "added cc 1", "and says so")
    T.keys("u")
    eq(#clip:controls(), 0, "one u takes the move away")
  end
)

test("editor: no column of the event list cuts a value, and a narrow window leaves out the length", function()
  start()
  local part = paw.add_part({ name = "Keys" })
  local clip = part:add_clip({
    start = 3996,
    length = 4,
    name = "far",
    notes = { { pitch = 1, start = 0, length = 1 }, { pitch = 64, start = 2, length = 0.5 } },
  })
  clip:set_controls({
    { start = 0.5, type = "bend", key = 1, value = 1 / 48 },
    { start = 1, type = "program", program = 5, bank = 128 },
  })
  paw.cursor.set_part(part)
  paw.cursor.set_beat(3996)
  T.keys("<CR><C-w>v<leader>veventlist<CR>")
  eq(paw.ui.focused, "eventlist", "the list has the keys")
  T.expect_screen("eventlist-narrow-80", 80, 24, { rows = { 1, 6 }, cols = { 41, 80 } })
  T.expect_screen("eventlist-wide-120", 120, 24, { rows = { 1, 6 }, cols = { 61, 120 } })
end)

test("editor: a move of the roll that the kernel runs moves the list on its clip", function()
  start()
  riff()
  T.keys("<CR><C-w>v<leader>veventlist<CR><C-w>w")
  T.input("<Esc><Esc>")
  eq(T.input("ll").key, 0, "the kernel runs l")
  local list = shown("eventlist")
  eq(list.row .. " " .. list.pitch, "2 64", "the list follows the roll")
end)

test("editor: a key that does not move the cursor moves no other window of the clip", function()
  start()
  riff()
  T.keys("<CR><C-w>v<leader>veventlist<CR><C-w>w")
  eq(paw.ui.focused, "pianoroll", "the roll has the keys")
  local list = paw.ui.views:get("eventlist")
  local take_cursor = list.take_cursor
  local calls = 0
  list.take_cursor = function(...)
    calls = calls + 1
    return take_cursor(...)
  end
  T.after(function() list.take_cursor = take_cursor end)
  T.keys("l")
  eq(calls, 1, "l to an empty cell moves the list to the next row")
  T.keys("<Esc><Esc><Esc>")
  eq(calls, 1, "keys that leave the cursor where it is move nothing")
end)

test("editor: two windows of one clip, the cursor of the window with the keys moves the other's", function()
  start()
  riff()
  T.keys("<CR><C-w>v<leader>veventlist<CR>")
  eq(#L.windows(), 2, "the roll and the list side by side")
  T.keys("j")
  local roll = shown("pianoroll")
  eq(roll.pitch .. " " .. roll.tick, "64 " .. 5 * TPQ, "j in the list moves the roll to its row")
  T.keys("<C-w>w")
  eq(paw.ui.focused, "pianoroll", "Ctrl-w w goes to the roll")
  T.keys("w")
  local list = shown("eventlist")
  eq(list.row .. " " .. list.pitch, "3 67", "w in the roll moves the list to the note")
  paw.opt.editor_follow = false
  T.keys("b")
  eq(list.row, 3, "with editor_follow off, the list stays")
end)
