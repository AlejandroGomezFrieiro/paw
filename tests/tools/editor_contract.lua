--- The contract that each editor of notes, hits and points keeps. A test
--- file loads it with `dofile("tests/tools/editor_contract.lua")(T)`. Each
--- check registers one test under the name it is given, which runs the rows
--- of that editor. Each row starts from a new project.
---
--- `sets(name, rows)`: a set of items apart. A row is
--- `{ what, open, first, second, first_said, second_said, act, state, after }`:
--- `open()` makes the fixture and opens the editor, `first` and `second` put
--- the cursor on an item (keys, or a function), `v` then `m` on the first
--- says `first_said`, `m` on the second says `second_said`, `act` changes
--- each member and the state is then `after`, and one `u` gives the state of
--- before `act` back.
---
--- `song_lines(name, rows)`: the cursor of an editor steps by the lines of the
--- song, not of the clip. A row is `{ what, open, from, keys, want }`:
--- `open()` gives a function that reads the tick of the cursor, `from` puts
--- the cursor there (a beat, or a function), and after `keys` the cursor is
--- at the beat `want`.
---
--- `open_in_place(name, rows)`: Enter on a clip opens its editor in the window of
--- the arrange view, `<C-^>` gives the arrange view back, and with the option
--- `editor_open` set to `split` the editor opens below it, `<C-w>p` goes to the
--- arrange view and `<C-w>c` closes the editor. A row is
--- `{ what, open, view, key }`: `open()` puts the cursor of the arrange view
--- on the clip, and `key` opens the editor in place of Enter. A row may
--- give `after()`, run when the editor is closed.

--- The text of the last message.
local function said() return paw.ui.messages()[#paw.ui.messages()].text end

--- The views of the windows of the tab, and the view that has the keys.
local function shown()
  local out = {}
  for _, w in ipairs(paw.layout.focusable_windows()) do
    out[#out + 1] = w.view
  end
  return table.concat(out, " ") .. " · " .. tostring(paw.ui.focused)
end

return function(T)
  local eq = T.eq
  local function put(place)
    if type(place) == "function" then
      place()
    elseif place then
      T.keys(place)
    end
  end

  local function sets(name, rows)
    T.test(name, function()
      for _, row in ipairs(rows) do
        row.open()
        put(row.first)
        T.keys("vm")
        eq(said(), row.first_said, row.what .. ": v then m on an item makes a set of it")
        put(row.second)
        T.keys("m")
        eq(said(), row.second_said, row.what .. ": m adds a second item")
        local before = row.state()
        T.keys(row.act)
        eq(row.state(), row.after, row.what .. ": " .. row.act .. " acts on each member and not on the items between")
        T.keys("u")
        eq(row.state(), before, row.what .. ": one u takes it back")
      end
    end)
  end

  local function song_lines(name, rows)
    T.test(name, function()
      for _, row in ipairs(rows) do
        local tick = row.open()
        put(row.from)
        T.keys(row.keys)
        eq(tick(), paw.timegrid.tick(row.want), row.what)
        if row.check then row.check() end
      end
    end)
  end

  local function open_in_place(name, rows)
    T.test(name, function()
      local editor_open = paw.opt.editor_open
      T.after(function() paw.opt.editor_open = editor_open end)
      for _, row in ipairs(rows) do
        local view, key = row.view, row.key or "<CR>"
        row.open()
        T.keys(key)
        eq(shown(), view .. " · " .. view, row.what .. ": Enter opens the editor in the window of the arrange view")
        T.keys("<C-^>")
        eq(shown(), "arrange · arrange", row.what .. ": Ctrl-^ shows the arrange view again")
        paw.opt.editor_open = "split"
        T.keys(key)
        eq(shown(), "arrange " .. view .. " · " .. view, row.what .. ": with editor_open split it opens below")
        T.keys("<C-w>p")
        eq(shown(), "arrange " .. view .. " · arrange", row.what .. ": Ctrl-w p goes to the arrange view")
        T.keys("<C-w>p<C-w>c")
        eq(shown(), "arrange · arrange", row.what .. ": Ctrl-w c closes it")
        paw.opt.editor_open = editor_open
        if row.check then row.check() end
      end
    end)
  end

  return { sets = sets, song_lines = song_lines, open_in_place = open_in_place, said = said, shown = shown }
end
