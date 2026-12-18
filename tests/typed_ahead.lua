local T = ...
local test, eq = T.test, T.eq
local paw = require("paw")
local api = paw.api

--- A song with the part A, two notes in its first two bars, and the part
--- B. `<F5>` adds a clip to B. The handler of `clip.added` stands for
--- slow work at the end of that turn: the terminal sends `typed` while it
--- runs, and then the handler asks a question, as the question of a frozen
--- part does. Gives part A, the answers that the question got, and the
--- function that takes the handler and the key away.
local function busy_turn(typed)
  local parts = T.start({
    parts = {
      {
        name = "A",
        clips = {
          {
            start = 0,
            length = 8,
            notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 4, length = 1 } },
          },
        },
      },
      { name = "B" },
    },
  })
  local answers = {}
  local handler = paw.on("clip.added", function()
    if #typed > 0 then api.input_send(paw.keymap.parse(typed)) end
    paw.ui.input({ prompt = "B changed: keep it? (y/n) " }, function(text) answers[#answers + 1] = text end)
  end)
  paw.keymap.set("<F5>", function() parts[2]:add_clip({ start = 0, length = 4 }) end, { mode = "n" })
  local function remove()
    if not handler then return end
    paw.off(handler)
    paw.keymap.del("<F5>", { mode = "n" })
    handler = nil
  end
  T.after(remove)
  return parts[1], answers, remove
end

local function notes_of(part)
  local count = 0
  for _, clip in ipairs(part:clips()) do
    count = count + #clip:notes()
  end
  return count
end

test("a question that a busy turn asks opens after the keys typed while it ran, which run in their order", function()
  for _, case in ipairs({
    { typed = "", after = "", notes = 2, what = "no keys typed ahead: the question opens at once" },
    { typed = ":t1 1,1d<CR>", after = "", notes = 1, what = "a whole command typed while the turn runs" },
    { typed = ":t1 1,", after = "1d<CR>", notes = 1, what = "a command line that the turn cuts in two" },
  }) do
    local a, answers, remove = busy_turn(case.typed)
    T.input("<F5>")
    if case.after ~= "" then T.input(case.after, { one_turn = true }) end
    eq(notes_of(a), case.notes, case.what .. ": the command ran")
    eq((paw.ui.prompt() or {}).prompt, "B changed: keep it? (y/n) ", case.what .. ": the question shows after the keys")
    T.input("y<CR>")
    eq(answers, { "y" }, case.what .. ": only the key typed after the question answers it")
    remove()
  end
end)

test("a paste that nothing takes says so", function()
  T.start()
  api.message_clear()
  T.input({ { kind = "paste", text = "zz" } })
  local said = paw.ui.messages()
  eq(said[#said].text, "nothing here takes pasted text: paste into the command line or a text in insert mode", "said")
end)

test(
  "each command typed ahead ends its own turn: its message shows and its undo step closes before the next runs",
  function()
    local parts = T.start({
      parts = {
        {
          name = "A",
          clips = {
            {
              start = 0,
              length = 8,
              notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 4, length = 1 } },
            },
          },
        },
      },
    })
    local calls = T.input(":t1 1,1d<CR>:t1 2,2d<CR>", { one_turn = true })
    eq(calls.close_turn, 2, "a turn ends after each command, and a frame shows its message")
    eq(notes_of(parts[1]), 0, "both commands ran")
    T.input("u")
    eq(notes_of(parts[1]), 1, "u undoes the second command alone")
  end
)
