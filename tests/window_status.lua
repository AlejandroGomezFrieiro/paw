-- What the window's status bar is told: the key bar, the quickfix count,
-- the command line's candidates, a part's sends, and how a render's peak is
-- worded. The window only draws these; the terminal shows the same.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local api = paw.api

local function modal() return paw.frontend.state(-1).modal end

local function calm()
  fresh()
  paw.keymap.feed("<Esc><Esc>")
  while paw.ui.float do
    paw.ui.close()
  end
  paw.ui.message = nil
  paw.ui.focus("arrange")
end

test("the window is told the quickfix count, a part's sends, and a render's signed peak", function()
  local start_options = paw.option.snapshot()
  do
    calm()
    eq(modal().qf, nil, "nothing without entries")
    paw.qf.set({
      { text = "one", level = "error" },
      { text = "two", level = "warning" },
      { text = "three", level = "warning" },
    }, { title = "Mine" })
    local qf = modal().qf
    eq(qf.text, "qf E1 W2", "as the terminal says it")
    eq(qf.level, 2, "an error colours it")
  end
  do
    paw.option.restore(start_options)
    fresh()
    local a, b = paw.add_part({ name = "a" }), paw.add_part({ name = "Reverb" })
    api.part_set(a.id, "sends", { { target = b.id, level = -6 } })
    paw.flush()
    local sends = paw.frontend.state(-1).parts[1].sends
    eq(#sends, 1, "one send")
    eq(sends[1].name .. " " .. sends[1].level, "Reverb -6", "where to and how loud")
  end
  do
    paw.option.restore(start_options)
    calm()
    paw.emit("render.done", { path = "/x/loud.wav", seconds = 3, peak = 2.04 })
    eq(paw.ui.message.text:find("peak +6.2 dB", 1, true) ~= nil, true, "the plus sign: " .. paw.ui.message.text)
    eq(paw.ui.message.level, "warn", "a warning")
    paw.emit("render.done", { path = "/x/soft.wav", seconds = 3, peak = 0.5 })
    eq(paw.ui.message.text:find("peak -6.0 dB", 1, true) ~= nil, true, "the minus sign: " .. paw.ui.message.text)
    eq(paw.ui.message.level, "info", "not a warning")
  end
end)

test("the window is told the keys, the candidates ten at a time with descriptions, and an Ex line's range", function()
  local start_options = paw.option.snapshot()
  do
    calm()
    local keys = modal().keys
    eq(keys ~= nil and #keys > 3, true, "keys are listed")
    eq(
      keys[1].key .. " " .. keys[1].desc,
      paw.ui.keybar.entries()[1][1] .. " " .. paw.ui.keybar.entries()[1][2],
      "the first as the terminal shows it"
    )
    paw.ui.focus("mixer")
    local mixer = modal().keys
    eq(mixer[1].desc, paw.ui.keybar.entries()[1][2], "the mixer's own")
    eq(mixer[1].desc ~= keys[1].desc, true, "not the arrange view's")
    paw.notify("something happened")
    eq(modal().keys, nil, "a message has the line")
    eq(modal().message.time ~= nil, true, "and says when it was made")
    paw.ui.message = nil
    paw.keymap.feed("g")
    eq(modal().keys, nil, "a half-typed command lists what follows instead")
    paw.keymap.feed("<Esc>")
  end
  do
    paw.option.restore(start_options)
    calm()
    paw.keymap.feed(":tem")
    local list = modal().prompt.matches
    eq(list ~= nil and #list.items > 0, true, "something to complete to")
    eq(list.chosen, 0, "none chosen yet")
    eq(list.items[1].label:match("^template") ~= nil, true, "the first is template, in the order of the names")
    eq(type(list.items[1].desc), "string", "with its description")
    paw.keymap.feed("<Tab>")
    eq(modal().prompt.matches.chosen, 1, "Tab chooses the first")
    paw.keymap.feed("<Esc>")
    eq(modal().prompt, nil, "shut")
  end
  do
    paw.option.restore(start_options)
    calm()
    paw.keymap.feed(":")
    paw.keymap.feed("<Tab>")
    for _ = 1, 14 do
      paw.keymap.feed("<Tab>")
    end
    local list = modal().prompt.matches
    eq(#list.items, 10, "ten shown")
    eq(list.total > 10, true, "of more")
    eq(list.chosen >= 1 and list.chosen <= 10, true, "the chosen one is among them")
    paw.keymap.feed("<Esc>")
  end
  do
    paw.option.restore(start_options)
    fresh()
    paw.keymap.feed("<Esc><Esc>")
    paw.ui.focus("arrange")
    local t = paw.add_part({ name = "Drums" })
    t:add_clip({
      start = 0,
      length = 8,
      notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 1, length = 1 } },
    })
    paw.flush()
    paw.keymap.feed(":t/Drums/ 1,2")
    local state = modal()
    eq(state.prompt.note ~= nil and state.prompt.note ~= "", true, "words for the right end of the line")
    eq(state.ex.from ~= nil and state.ex.to > state.ex.from, true, "the stretch of time")
    eq(state.ex.parts[1], t.id, "the part")
    paw.keymap.feed("<Esc>")
    eq(modal().ex, nil, "gone with the line")
    paw.keymap.feed(":%s/c4/d4/gc<CR>")
    eq(modal().prompt.prompt:find("y/n/a/q/l", 1, true) ~= nil, true, "the question shows as the prompt")
    eq(#modal().ex.clips > 0, true, "the clips that match")
    paw.keymap.feed("q")
  end
end)
