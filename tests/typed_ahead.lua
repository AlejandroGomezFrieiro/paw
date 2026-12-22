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

test("the key that closes a plan changes nothing and runs no command, but : opens the command line", function()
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
    if case.typed:sub(1, 1) == ":" then eq(rawget(_G, "typed_after_plan"), true, what .. ": the typed command ran") end
  end
end)

--- Type `keys` in two pieces: a turn takes the first `count` of them. The
--- others come while the last of those runs (`late`), as the terminal sends
--- them to a busy paw, else after that turn. A listener of `key.pre` sends
--- them, and then it is gone, so the kernel can take them.
local function type_in_two(keys, count, late)
  local first, rest = {}, {}
  for i, key in ipairs(keys) do
    local piece = i <= count and first or rest
    piece[#piece + 1] = key
  end
  if late then
    local taken, listener = 0, nil
    listener = paw.on("key.pre", function()
      taken = taken + 1
      if taken == count then
        paw.off(listener)
        api.input_send(rest)
      end
    end)
  end
  T.input(first, { one_turn = true })
  T.input(late and {} or rest, { one_turn = true })
end

--- The names of the parts, with the cursor on the part in brackets, and
--- the count of the notes of the first part.
local function parts_and_cursor()
  local words = {}
  for i, part in ipairs(paw.parts()) do
    local name = part.name
    words[i] = part.id == paw.cursor.part().id and "[" .. name .. "]" or name
  end
  return table.concat(words, " ") .. ", " .. notes_of(paw.parts()[1]) .. " notes"
end

local two_notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 4, length = 1 } }
for _, case in ipairs({
  { opens = "the command line", keys = ":t1 1,1d<CR>", want = "[A] Bass Lead, 1 notes" },
  { opens = "the prompt of a search", keys = "/Lead<CR>", want = "A Bass [Lead], 2 notes" },
  { opens = "a picker", keys = "<leader>ftLead<CR>", want = "A Bass [Lead], 2 notes" },
  { opens = "a float", keys = "?jj<Esc>", want = "[A] Bass Lead, 2 notes" },
}) do
  test("keys that come in two pieces act in the order typed: a key that opens " .. case.opens, function()
    local keys = paw.keymap.parse(case.keys)
    for count = 1, #keys - 1 do
      for _, late in ipairs({ true, false }) do
        T.start({
          parts = {
            { name = "A", clips = { { start = 0, length = 8, notes = two_notes } } },
            { name = "Bass" },
            { name = "Lead" },
          },
        })
        type_in_two(keys, count, late)
        local when = late and "while it runs" or "after its turn"
        eq(parts_and_cursor(), case.want, case.keys .. ", the keys after key " .. count .. " come " .. when)
      end
    end
  end)
end

test("a picker that a slow key opens takes the keys typed while that key ran", function()
  T.start()
  local chosen = {}
  paw.keymap.set("<F6>", function()
    api.input_send(paw.keymap.parse("ten<CR>"))
    paw.pick({
      title = "Singer",
      items = { "Alto", "Tenor" },
      on_choose = function(item) chosen[#chosen + 1] = item end,
    })
  end, { mode = "n" })
  T.after(function() paw.keymap.del("<F6>", { mode = "n" }) end)
  T.input("<F6>")
  T.input({}, { one_turn = true })
  eq(chosen, { "Tenor" }, "the keys filter the picker and choose, and none acts on the song")
end)

test("a question of an event handler or a timer inside a key waits for the keys typed ahead", function()
  local question = "B changed: keep it? (y/n) "
  local function ask()
    paw.ui.input({ prompt = question }, function() end)
  end
  local run
  paw.keymap.set("<F6>", function()
    api.input_send(paw.keymap.parse(":t1 1,1d<CR>"))
    run()
  end, { mode = "n" })
  T.after(function() paw.keymap.del("<F6>", { mode = "n" }) end)
  for _, case in ipairs({
    {
      what = "a handler that the key calls with paw.flush",
      run = function()
        local handler = paw.on("clip.added", ask)
        paw.parts()[2]:add_clip({ start = 0, length = 4 })
        paw.flush()
        paw.off(handler)
      end,
    },
    {
      what = "a handler of an event that the key sends",
      run = function()
        local handler = paw.on("probe.asked", ask)
        paw.emit("probe.asked", {})
        paw.off(handler)
      end,
    },
    {
      what = "a timer that fires in a turn inside the key",
      run = function()
        paw.defer(ask)
        api.step()
      end,
    },
  }) do
    T.start({
      parts = { { name = "A", clips = { { start = 0, length = 8, notes = two_notes } } }, { name = "B" } },
    })
    run = case.run
    T.input("<F6>")
    T.input({}, { one_turn = true })
    eq(notes_of(paw.parts()[1]), 1, case.what .. ": the command typed ahead ran")
    eq((paw.ui.prompt() or {}).prompt, question, case.what .. ": the question shows after it")
    T.input("<Esc>")
  end
end)

test("a key typed before a plan showed never confirms it: the plan waits for a key typed after it", function()
  for _, case in ipairs({
    { key = "<CR>", late = true, when = "Enter, typed while the command runs" },
    { key = "y", late = false, when = "y, typed before the command runs" },
  }) do
    T.start({ parts = { { name = "A", clips = { { start = 0, length = 8, notes = two_notes } } } } })
    local out = T.scratch .. "/plan-unseen.mid"
    T.write_file(out, "old")
    local keys = paw.keymap.parse(":export " .. out .. "<CR>" .. case.key)
    type_in_two(keys, case.late and #keys - 1 or #keys, case.late)
    eq(paw.ui.focused, "export.plan", case.when .. ": the plan stays open")
    eq(T.read_file(out), "old", case.when .. ": nothing is written")
    T.input(case.key)
    eq(paw.ui.focused, "arrange", case.when .. ": the same key typed after the plan showed closes it")
    eq(T.read_file(out):sub(1, 4), "MThd", case.when .. ": and does the plan")
  end
end)

--- A modal view of an extension that `<F6>` opens and `<CR>` closes with
--- what was typed in it. With `named`, that text is a filter, as in the
--- picker of singers; without it, each letter is a command.
local function chooser(chosen, named)
  local view = { modal = true, filter = "" }
  if named then
    function view:named() return self.filter ~= "" end
  end
  function view:on_key(key)
    if key == "<CR>" then
      chosen[#chosen + 1] = "[" .. self.filter .. "]"
      paw.ui.close()
    else
      self.filter = self.filter .. key
    end
  end
  function view:render() end
  paw.ui.view("probe_chooser", view)
  return function()
    view.filter = ""
    paw.ui.open("probe_chooser")
  end
end

test("Enter typed before a picker showed chooses only what typed text names", function()
  local chosen = {}
  local opens = {
    ["paw.pick"] = {
      open = function()
        paw.pick({
          title = "Singer",
          items = { "Alto", "Tenor" },
          on_choose = function(item) chosen[#chosen + 1] = item end,
        })
      end,
      first = "Alto",
      named = "Tenor",
    },
    ["a view of an extension"] = { open = chooser(chosen, true), first = "[]", named = "[ten]" },
  }
  for name, case in pairs(opens) do
    T.start()
    paw.keymap.set("<F6>", case.open, { mode = "n" })
    paw.keymap.set("<F7>", function() paw.keymap.normal("<F6><CR>") end, { mode = "n" })
    T.after(function()
      paw.keymap.del("<F6>", { mode = "n" })
      paw.keymap.del("<F7>", { mode = "n" })
    end)
    T.input("<F6><CR>", { one_turn = true })
    eq({ chosen, paw.ui.float ~= nil }, { {}, true }, name .. ": an unseen Enter chooses nothing, and it stays open")
    T.input("<CR>")
    eq(chosen, { case.first }, name .. ": Enter after it showed chooses")
    T.input("<F6>ten<CR>", { one_turn = true })
    eq(chosen, { case.first, case.named }, name .. ": Enter after a filter typed at once chooses what the filter names")
    T.input("<F7>")
    eq(chosen, { case.first, case.named, case.first }, name .. ": the Enter of a mapping chooses")
    paw.keymap.feed("<F6><CR>")
    eq(#chosen, 4, name .. ": the Enter of a script chooses")
    chosen[1], chosen[2], chosen[3], chosen[4] = nil, nil, nil, nil
  end
end)

test("letters typed before a float showed name no choice where each letter is a command", function()
  T.start()
  local chosen = {}
  paw.keymap.set("<F6>", chooser(chosen, false), { mode = "n" })
  T.after(function() paw.keymap.del("<F6>", { mode = "n" }) end)
  T.input("<F6>jj<CR>", { one_turn = true })
  eq({ chosen, paw.ui.float ~= nil }, { {}, true }, "Enter chooses nothing, and the float stays open")
  T.input("<CR>")
  eq(chosen, { "[jj]" }, "Enter after it showed chooses what the letters moved to")
end)

test("a key that is no motion after an operator drops it, and the keys after it never run on the song", function()
  for _, case in ipairs({
    { keys = "d:t1 1,1d<CR>", want = "[A] B, 1 notes" },
    { keys = "2d:t1 1,1d<CR>", want = "[A] B, 1 notes" },
    { keys = "d/xC<CR>" },
    { keys = "2y/xC<CR>" },
    { keys = "d/B<CR>", want = "A [B], 2 notes" },
    { keys = "d?xx<Esc><Esc>" },
    { keys = "d<leader>ftB<CR>", want = "A [B], 2 notes" },
    { keys = "dq/x<Esc><Esc>" },
    { keys = "dx" },
    { keys = "dp" },
    { keys = "du" },
    { keys = "do" },
  }) do
    for _, one_turn in ipairs({ true, false }) do
      T.start({
        parts = { { name = "A", clips = { { start = 0, length = 8, notes = two_notes } } }, { name = "B" } },
      })
      T.input(case.keys, { one_turn = one_turn })
      T.input({}, { one_turn = true })
      eq(parts_and_cursor(), case.want or "[A] B, 2 notes", case.keys .. (one_turn and " in one turn" or ", slowly"))
      eq(paw.keymap.mode, "n", case.keys .. ": no operator waits")
    end
  end
end)

--- The float or the prompt that has the keys, in words.
local function keys_go_to()
  local float, prompt = paw.ui.float, paw.ui.prompt()
  return float and "the float " .. float.name or prompt and "the prompt " .. prompt.prompt or "the view"
end

test("each key that opens a prompt or a float opens it after an operator too", function()
  local after_operator, keys = {}, {}
  paw.keymap.each(function(map, mode, scope)
    if mode == "o" then after_operator[map.keys[1]] = true end
    if mode == "n" and #map.keys == 1 and not map.operator and not map.motion then
      if scope == "global" or scope == "arrange" or scope == "pianoroll" then keys[#keys + 1] = map end
    end
  end)
  table.sort(keys, function(a, b) return a.scope .. a.lhs < b.scope .. b.lhs end)
  local function press(map, before)
    T.start({ parts = { { name = "A", clips = { { start = 0, length = 8, notes = two_notes } } }, { name = "B" } } })
    if map.scope == "pianoroll" then T.keys(":e roll<CR>") end
    paw.keymap.normal(before .. map.lhs)
    local where = keys_go_to()
    T.keys("<Esc><Esc>")
    return where
  end
  local opened = 0
  for _, map in ipairs(keys) do
    local alone = press(map, "")
    if alone ~= "the view" and not after_operator[map.keys[1]] then
      opened = opened + 1
      eq(press(map, "d"), alone, map.scope .. ": d" .. map.lhs)
    end
  end
  eq(opened >= 5, true, "keys that open something: " .. opened)
end)
