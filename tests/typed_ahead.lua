local T = ...
local test, eq = T.test, T.eq
local paw = require("paw")
local api = paw.api

--- A song with the part A, two notes in its first two bars, and the part
--- B. `<F5>` adds a clip to B. The handler of `clip.added` stands for
--- slow work at the end of that turn: the terminal sends `typed` while it
--- runs, and then the handler asks a question, as the question of a frozen
--- part does: `ask(answer)` asks it, a prompt when not given. Gives part
--- A, the answers that the question got, and the function that takes the
--- handler and the key away.
local function busy_turn(typed, ask)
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
  local function answer(text) answers[#answers + 1] = text end
  ask = ask or function() paw.ui.input({ prompt = "B changed: keep it? (y/n) " }, answer) end
  local handler = paw.on("clip.added", function()
    if #typed > 0 then api.input_send(paw.keymap.parse(typed)) end
    ask(answer)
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

test("a menu, a picker or a pager that a busy turn opens shows after the keys typed while it ran", function()
  for _, case in ipairs({
    {
      what = "a menu",
      ask = function(answer)
        paw.ui.menu({ { label = "Keep", run = function() answer("keep") end } })
      end,
      shown = function() return paw.ui.menu_open() end,
    },
    {
      what = "a picker",
      ask = function(answer) paw.pick({ title = "Keep B?", items = { "keep" }, on_choose = answer }) end,
      shown = function() return paw.ui.float ~= nil and paw.ui.float.name == "pick" end,
    },
    {
      what = "a pager",
      ask = function() paw.ui.page("B changed", { "B has a new clip" }) end,
      shown = function() return paw.ui.float ~= nil and paw.ui.float.name == "pager" end,
      chosen = {},
    },
  }) do
    local a, answers, remove = busy_turn(":t1 1,1d<CR>", case.ask)
    T.input("<F5>")
    eq(notes_of(a), 1, case.what .. ": the command typed ahead ran")
    eq(case.shown(), true, case.what .. ": it shows after the keys")
    T.input("<CR>")
    eq(answers, case.chosen or { "keep" }, case.what .. ": the key typed after it chooses")
    eq(paw.ui.float, nil, case.what .. ": the key typed after it closes it")
    remove()
  end
end)

test("`:` in a pager opens the command line, and the keys typed after it never reach the view below", function()
  local a = busy_turn("")
  T.keys(":messages<CR>")
  eq(paw.ui.float and paw.ui.float.name, "pager", "the pager of messages opens")
  T.input(":t1 1,1d<CR>", { one_turn = true })
  eq(paw.ui.float, nil, "`:` closes the pager")
  eq(notes_of(a), 1, "the command typed after `:` ran")
  eq(paw.ui.focused, "arrange", "the arrange view has the keys again")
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

test("a question of one key: another key closes it, says so and runs as itself, and . repeats that key", function()
  local function ask(answer)
    paw.ui.ask(
      "B changed: keep it?",
      { { key = "y", does = "keeps it" }, { key = "n", does = "drops it" } },
      function(key) answer(tostring(key)) end
    )
  end
  local a, answers, remove = busy_turn("", ask)
  T.input("<F5>")
  eq((paw.ui.prompt() or {}).prompt, "B changed: keep it? y keeps it, n drops it", "the question names each key")
  T.input(":t1 1,1d<CR>")
  eq(answers, { "nil" }, "a command closes the question with no answer")
  eq(T.said("the question is closed: B changed: keep it?"), true, "and says so")
  eq(notes_of(a), 1, "the command ran")
  remove()
  a, answers = busy_turn("", ask)
  local function pitch() return a:clips()[1]:notes()[1].pitch end
  T.input("<F5>")
  T.input("+")
  eq(pitch(), 61, "+ closes the question and moves the notes of the clip at the cursor up")
  T.input(".")
  eq(pitch(), 62, ". does + again")
  T.input("<F5>")
  T.input("N")
  eq(answers, { "nil", "n" }, "+ closed the question, and N answers the next as n")
  eq(pitch(), 62, "and does nothing else")
end)

test(
  "the key that closes a plan changes nothing and runs no command, but : opens the command line",
  function()
    local out = T.scratch .. "/plan-keys.mid"
    local plans = {
      marks = {
        float = "textbuf.plan",
        closed = "^the plan is closed, and nothing changed: write paw://marks$",
        open = function()
          paw.marks.add(8, { letter = "a" })
          paw.flush()
          T.keys(":e paw://marks<CR>gg<C-a>:w<CR>")
        end,
        changed = function() return paw.marks.get("a").beat ~= 8 end,
      },
      export = {
        float = "export.plan",
        closed = "^the plan is closed, and nothing changed: Export .*/plan%-keys%.mid$",
        open = function()
          T.write_file(out, "old")
          T.keys(":export " .. out .. "<CR>")
        end,
        changed = function() return T.read_file(out) ~= "old" end,
      },
    }
    for _, case in ipairs({
      { plan = "marks", typed = ":lua typed_after_plan = true<CR>", changed = false, closed = true },
      { plan = "export", typed = ":lua typed_after_plan = true<CR>", changed = false, closed = true },
      { plan = "export", typed = "x", changed = false, closed = true },
      { plan = "export", typed = "l", changed = false, closed = true },
      { plan = "export", typed = "N", changed = false, closed = true },
      { plan = "export", typed = "Y", changed = true },
    }) do
      local what = case.plan .. ", then " .. case.typed
      local plan = plans[case.plan]
      local a = T.start({
        parts = {
          { name = "A", clips = { { start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } } } },
        },
      })[1]
      rawset(_G, "typed_after_plan", nil)
      T.after(function() rawset(_G, "typed_after_plan", nil) end)
      plan.open()
      eq(paw.ui.focused, plan.float, what .. ": the plan opens")
      local mark, tick = T.message_mark(), paw.cursor.tick
      T.input(case.typed, { one_turn = true })
      local said = false
      for _, m in ipairs(T.messages_since(mark)) do
        said = said or m.text:match(plan.closed) ~= nil
      end
      eq(paw.ui.focused ~= plan.float, true, what .. ": the key closes the plan")
      eq(plan.changed(), case.changed, what .. ": the plan is done only by y")
      eq(said, case.closed == true, what .. ": a key of its own says that the plan is closed")
      eq(#a:clips(), 1, what .. ": the key deletes nothing in the song")
      eq(paw.cursor.tick, tick, what .. ": the key moves nothing")
      if case.typed:sub(1, 1) == ":" then
        eq(rawget(_G, "typed_after_plan"), true, what .. ": the typed command ran")
      end
    end
  end
)

test("a picker that its own key opens late takes no key typed while that key ran", function()
  T.start()
  rawset(_G, "typed_while_it_ran", nil)
  T.after(function() rawset(_G, "typed_while_it_ran", nil) end)
  local chosen = {}
  paw.keymap.set("<F6>", function()
    api.input_send(paw.keymap.parse(":lua typed_while_it_ran = true<CR>"))
    paw.pick({
      title = "Singer",
      items = { "Alto", "Tenor" },
      on_choose = function(item) chosen[#chosen + 1] = item end,
    })
  end, { mode = "n" })
  T.after(function() paw.keymap.del("<F6>", { mode = "n" }) end)
  T.input("<F6>")
  eq(rawget(_G, "typed_while_it_ran"), true, "the keys typed while the key ran run as themselves")
  eq(paw.ui.float and paw.ui.float.name, "pick", "the picker shows after them")
  T.input("<CR>")
  eq(chosen, { "Alto" }, "the key typed after it shows chooses, with no filter from the keys before")
end)
