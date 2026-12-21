local T = ...
local eq, melody = T.eq, T.melody
local api = paw.api
local roll = paw.ui.views:get("pianoroll")

local test = T.test_after(T.close_roll)

--- A part with a clip of two C4 notes, on beats 0 and 2, open in the piano
--- roll with the cursor on the first one.
local function two_notes()
  T.start()
  local part = paw.add_part({ name = "Keys" })
  local clip = part:add_clip({ name = "line", start = 0, length = 4 })
  clip:add_notes({ { pitch = 60, start = 0, length = 1 }, { pitch = 60, start = 2, length = 1 } })
  api.undo_checkpoint()
  paw.ui.show("pianoroll")
  roll:edit(clip)
  paw.ui.focus("pianoroll")
  roll:set(60, 0)
  return clip
end

--- A snippet that writes a D a beat long at the cursor, a key that opens
--- a picker whose choice writes an E there and names no line, and a key
--- that writes an F and that `.` cannot repeat.
local function prompts()
  paw.snippet.add({
    name = "repeatd",
    desc = "a D here",
    expand = function(ctx) return { notes = { { pitch = ctx.pitch + 2, start = ctx.at, length = 1 } } } end,
  })
  paw.keymap.set("gQ", function()
    paw.pick({
      title = "Test",
      items = { "e" },
      on_choose = function() paw.clip(roll:clip().id):add_note({ pitch = 64, start = roll:beat(), length = 1 }) end,
    })
  end, { view = "pianoroll", desc = "Write an E from a picker" })
  paw.keymap.set(
    "gW",
    function() paw.clip(roll:clip().id):add_note({ pitch = 65, start = roll:beat(), length = 1 }) end,
    { view = "pianoroll", desc = "Write an F once", cannot_repeat = true }
  )
  T.after(function()
    paw.snippet.remove("repeatd")
    paw.keymap.del("gQ", { view = "pianoroll" })
    paw.keymap.del("gW", { view = "pianoroll" })
  end)
end

--- Rows of keys typed at the first note (`first`), then at the second
--- note (`then_keys`): the notes after them, the message, and whether one
--- `u` takes the keys at the second note back.
local REPEATS = {
  {
    first = "<C-s>repeatd<CR>",
    then_keys = ".",
    want = "60@0+1 62@0+1 60@2+1 62@2+1",
    undo = "60@0+1 62@0+1 60@2+1",
  },
  { first = "xu", then_keys = ".", want = "60@0+1", undo = "60@0+1 60@2+1" },
  {
    first = "gQ<CR>",
    then_keys = ".",
    want = "60@0+1 64@0+1 60@2+1",
    said = ". cannot repeat the last change (Write an E from a picker)",
  },
  {
    first = "gW",
    then_keys = ".",
    want = "60@0+1 65@0+1 60@2+1",
    said = ". cannot repeat the last change (Write an F once)",
  },
}

test("dot repeats the line that a float named, a change after u, and says when it cannot repeat", function()
  prompts()
  for i, row in ipairs(REPEATS) do
    local clip = two_notes()
    T.input(row.first)
    roll:set(60, 2)
    T.input(row.then_keys)
    local what = "row " .. i .. ": " .. row.first .. " then " .. row.then_keys
    eq(melody(clip), row.want, what)
    if row.said then eq(T.last_message(), row.said, what .. ": the message") end
    if row.undo then
      T.input("u")
      eq(melody(clip), row.undo, what .. ": one u takes the repeat back")
    end
  end
end)

test("dot after a project opens has nothing of the project before to repeat", function()
  local dir = T.scratch .. "/dot-reopen"
  local clip = two_notes()
  api.project_save(dir)
  T.input("x")
  eq(melody(clip), "60@2+1", "x is the last change")
  api.project_save()
  api.project_load(dir)
  paw.flush()
  T.input(".")
  eq(T.last_message(), "nothing to repeat yet", "dot says so")
  local after = paw.project.get()
  eq(after.modified, false, "dot changes nothing")
end)
