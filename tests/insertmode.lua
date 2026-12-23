-- Tests of insert mode in the arrange view (paw/insert.tl): `i`, then one
-- key for each kind of thing to insert at the cursor. Loaded by
-- tests/suite.lua with its helpers.
local T = ...
local eq, keys = T.eq, T.keys
local api = paw.api

--- A fresh project with one part, the cursor on it at `beat`, in the
--- arrange view in normal mode; put back as it was after the test.
local function part_at(beat)
  T.fresh()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.focus("arrange")
  paw.opt.clip_length, paw.opt.grid = 4, 1
  local part = paw.add_part({ name = "Keys" })
  paw.cursor.set_part(part)
  paw.cursor.set_beat(beat)
  api.undo_checkpoint()
  T.after(function()
    paw.keymap.feed("<Esc><Esc>")
    paw.ui.hide("pianoroll")
    paw.ui.focus("arrange")
  end)
  return part
end

local function spans(part)
  local out = {}
  for _, c in ipairs(part:clips()) do
    out[#out + 1] = c.start .. "+" .. c.length
  end
  table.sort(out)
  return table.concat(out, " ")
end

T.test("insert mode: i m m Escape lays two clips from the cursor, and u takes both back", function()
  local part = part_at(8)
  keys("i")
  eq(paw.keymap.mode, "i", "i starts insert mode in the arrange view")
  keys("m")
  keys("m")
  keys("<Esc>")
  eq(spans(part), "12+4 8+4", "each m a clip at the cursor, which steps past it")
  eq(paw.cursor.beat, 16, "the cursor after the last one")
  eq(paw.keymap.mode, "n", "Escape ends insert mode")
  keys("u")
  eq(spans(part), "", "one undo step for all that insert mode made")
end)

T.test(
  "insert mode: a prompt opened from insert mode, or over such a prompt, keeps the insert, and one u takes all of it back",
  function()
    local part = part_at(8)
    local edges = {}
    local handler = paw.on(paw.keymap.mode_changed, function(e) edges[#edges + 1] = e.insert or "-" end)
    paw.keymap.set("<F2>", function()
      local clip = part:clips()[1]
      paw.ui.input({ prompt = "Name: " }, function(text) api.clip_set(clip.id, { name = text }) end)
    end, { mode = "i", view = "arrange" })
    T.after(function()
      paw.off(handler)
      paw.keymap.del("<F2>", { mode = "i", view = "arrange" })
    end)
    keys("im<F2>")
    eq(paw.keymap.mode, "c", "the prompt has the keys")
    keys("Bass<CR>")
    eq(paw.keymap.mode, "i", "Enter goes back to insert mode")
    keys("m<F2>Lead<Esc>")
    eq(paw.keymap.mode, "i", "Esc cancels the prompt and stays in insert mode")
    keys("<Esc>")
    eq(edges, { "begin", "hold", "resume", "hold", "resume", "end" }, "one insert, held by each prompt")
    eq(part:clip_at(8).name, "Bass", "the name typed")
    eq(spans(part), "12+4 8+4", "two clips")
    keys("u")
    eq(spans(part), "", "one u takes back the clips and the name")
    paw.keymap.set("<F3>", function()
      paw.ui.input({ prompt = "First: " }, function() end)
      paw.ui.input({ prompt = "Second: " }, function(text) api.clip_set(part:clips()[1].id, { name = text }) end)
    end, { mode = "i", view = "arrange" })
    T.after(function() paw.keymap.del("<F3>", { mode = "i", view = "arrange" }) end)
    keys("im<F3>")
    eq(paw.ui.prompt().prompt, "Second: ", "a prompt over a prompt has the keys")
    keys("Bass<CR>")
    eq(paw.keymap.mode, "i", "it goes back to insert mode")
    keys("<Esc>u")
    eq(spans(part), "", "one u takes back the clip and the name")
  end
)

T.test("insert mode: a count makes as many, and a clip in the way is refused", function()
  local part = part_at(0)
  part:add_clip({ start = 12, length = 4 })
  keys("i3m<Esc>")
  eq(spans(part), "0+4 12+4 4+4 8+4", "3m makes three clips one after the other")
  paw.cursor.set_beat(13)
  keys("im<Esc>")
  eq(#part:clips(), 4, "no clip where one is: insert mode moves nothing")
  eq(paw.ui.messages()[#paw.ui.messages()].text:find("a clip is there already", 1, true) ~= nil, true, "it says why")
  paw.cursor.set_beat(0)
  keys("i6<Right><Esc>")
  eq(paw.cursor.beat, 6, "a count before an arrow moves as many grid steps")
end)

T.test("insert mode: r makes a region and ' a mark at the cursor", function()
  part_at(4)
  keys("ir'<Esc>")
  local regions, marks = paw.regions.list(), paw.marks.list()
  eq(#regions .. " " .. #marks, "1 1", "a region and a mark")
  eq(regions[1].beat .. "+" .. tostring(regions[1].length), "4+4", "the region at the cursor, a clip's length long")
  eq(marks[1].beat, 8, "the mark where the region ends")
end)

T.test(
  "insert mode: an item with no length leaves the cursor on it, and a count of them goes on by the grid",
  function()
    for _, row in ipairs({
      { "ia<Esc>", 4, "4", "one point" },
      { "ia<CR>", 4, "4", "one point, then Enter" },
      { "i3a<Esc>", 6, "4 5 6", "three points" },
      { "i3a<BS><Esc>", 6, "4 5", "Backspace takes the last one back, where it was" },
      { "ia<Right>a<Esc>", 5, "4 5", "an arrow goes on" },
      { "iaa<Esc>", 5, "4 5", "the same key again goes on by a grid step" },
      { "iaa<BS><Esc>", 5, "4", "Backspace takes back the second one alone" },
      { "iaa<BS><BS><Esc>", 4, "", "and then the first" },
    }) do
      local part = part_at(4)
      keys(row[1])
      local at = {}
      for i, point in ipairs(part:automate("volume"):points()) do
        at[i] = string.format("%g", point[1])
      end
      eq(table.concat(at, " "), row[3], row[4])
      eq(paw.cursor.beat, row[2], row[4] .. ": the cursor")
    end
    local first = part_at(4)
    local second = paw.add_part({ name = "Bass" })
    keys("ia<Down>a<Esc>")
    eq(
      first:automate("volume"):points()[1][1] .. " " .. second:automate("volume"):points()[1][1],
      "4 4",
      "a point on each part, at one time"
    )
    part_at(4)
    keys("i'<Esc>")
    eq(paw.marks.list()[1].beat .. " " .. paw.cursor.beat, "4 4", "a mark")
  end
)

T.test("insert mode: a mark or a point that is there stays, and only what was inserted is taken back", function()
  local part = part_at(4)
  local volume = part:automate("volume")
  local function there()
    local out = {}
    for _, mark in ipairs(paw.marks.list()) do
      out[#out + 1] = mark.beat .. " " .. mark.name
    end
    for _, point in ipairs(volume:points()) do
      out[#out + 1] = string.format("%g %g", point[1], point[2])
    end
    return table.concat(out, ", ")
  end
  volume:add(4, -6)
  volume:add(8, -6)
  paw.marks.set(4, { name = "Chorus" })
  api.undo_checkpoint()
  local before = "4 Chorus, 4 -6, 8 -6"
  for _, row in ipairs({
    { "i'", before, "a mark is there already (Chorus at 2.1.00)" },
    { "<BS>", before, "nothing inserted" },
    { "a", before, "a point is there already (-6 at 2.1.00)" },
    { "<BS>", before, "nothing inserted" },
    { "<Right>''", "4 Chorus, 5 Mark 2, 6 Mark 3, 4 -6, 8 -6", "inserted the mark Mark 3 at 2.3.00" },
    { "a", "4 Chorus, 5 Mark 2, 6 Mark 3, 4 -6, 6 -6, 8 -6", "inserted a volume point (-6) at 2.3.00" },
    { "<BS><BS>", "4 Chorus, 5 Mark 2, 4 -6, 8 -6", "took back the mark Mark 3" },
    { "<Esc>u", before, nil },
  }) do
    keys(row[1])
    eq(there(), row[2], row[1])
    if row[3] then
      local said = paw.ui.messages()[#paw.ui.messages()].text
      eq(said:sub(1, #row[3]), row[3], row[1] .. " says so")
    end
  end
end)

T.test("insert mode: Enter with nothing inserted enters notes here, as i did", function()
  local part = part_at(4)
  keys("i<CR>")
  eq(paw.ui.focused .. paw.keymap.mode, "pianorolli", "the piano roll, in insert mode")
  eq(spans(part), "4+4", "on a new clip at the cursor")
  keys("4l<Esc>")
  eq(#part:clips()[1]:notes(), 1, "the note drawn")
  keys("u")
  eq(spans(part), "", "the clip and its note are one undo step")
end)

T.test("insert mode: an extension's key and kind of clip come and go with it", function()
  part_at(0)
  local dir = T.scratch .. "/insertext"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(
    dir .. "/init.lua",
    [[
    paw.kinds.define("clip", "cue", {
      title = "Cue clip", insert = "c",
      serialize = function(d) return { text = d.text } end,
      deserialize = function(s) return { text = s.text } end,
      create = function() return { text = "go" } end,
    })
    paw.insert.add("M", { kind = "midi", desc = "A two-bar clip", length = "2 bars" })
  ]]
  )
  T.write_file(dir .. "/manifest.lua", 'return { name = "insertext", version = "0.1.0" }')
  local before = table.concat(paw.opt.insertkeys, ",")
  T.after(function()
    if paw.ext.loaded.insertext then paw.ext.unload("insertext") end
  end)
  assert(paw.ext.load(dir).ok, "the extension loads")
  local part = paw.cursor.part()
  keys("iMc<Esc>")
  eq(spans(part), "0+8 8+4", "M a two-bar clip, c a cue clip after it")
  eq(part:clips()[2].kind, "cue", "of the kind")
  local insert_keys = table.concat(paw.opt.insertkeys, ",")
  eq(
    insert_keys:find("M", 1, true) ~= nil and insert_keys:find("c", 1, true) ~= nil,
    true,
    "both keys work: " .. insert_keys
  )
  paw.ext.unload("insertext")
  eq(tostring(paw.insert.get("M")) .. " " .. tostring(paw.insert.get("c")), "nil nil", "both go with it")
  eq(table.concat(paw.opt.insertkeys, ","), before, "and out of paw.opt.insertkeys")
end)

local function edges_of()
  local edges = {}
  local handler = paw.on(paw.keymap.mode_changed, function(e) edges[#edges + 1] = e.insert or "-" end)
  T.after(function() paw.off(handler) end)
  return edges
end

T.test(
  "insert mode: Ctrl-o runs one command, a motion, an operator, a command line or Esc, and the insert goes on as one step",
  function()
    local cases = {
      { "im<C-o>3lm<Esc>", "15+4 8+4", "a motion: the second clip at the cursor that the motion left" },
      {
        "im<Left><C-o>xm<Esc>",
        "8+4",
        "an operator: x deleted the clip that m made, then m made one",
        false,
      },
      { "im<C-o>:cursor.right<CR>m<Esc>", "13+4 8+4", "a command line: the command moved the cursor", false },
      { "im<C-o><Esc>m<Esc>", "12+4 8+4", "Esc cancels only the command" },
    }
    for _, case in ipairs(cases) do
      local part = part_at(8)
      local edges = edges_of()
      keys(case[1])
      eq(spans(part), case[2], case[3])
      if case[4] ~= false then
        eq(edges, { "begin", "hold", "resume", "end" }, case[1] .. ": one insert, no end before the last Esc")
      end
      keys("u")
      eq(spans(part), "", case[1] .. ": one u takes back the insert and what the command did")
    end
    part_at(8)
    keys("im<C-o>")
    eq(paw.keymap.mode, "n", "normal mode for one command")
    eq(paw.keymap.inserting(), true, "the insert is held")
    keys("l")
    eq(paw.keymap.mode, "i", "insert mode again")
    keys("<Esc>")
  end
)

T.test("insert mode: Ctrl-o then a key that changes the focus ends the insert", function()
  part_at(8)
  local edges = edges_of()
  keys("im<C-o>")
  paw.ui.focus("mixer")
  keys("l")
  eq(paw.keymap.mode, "n", "normal mode stays")
  eq(paw.keymap.inserting(), false, "no insert is held")
  eq(edges[#edges], "end", "the insert ended")
end)

T.test("leaving insert mode says how many notes were written", function()
  T.start({ engine = true, hide = { "pianoroll", "mixer", "devices" } })
  local t = paw.add_part({ name = "Keys" })
  local clip = t:add_clip({ start = 0, length = 4 })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  api.undo_checkpoint()
  paw.ui.views:get("pianoroll"):edit(clip)
  paw.ui.focus("pianoroll")
  paw.keymap.feed("i")
  paw.keymap.feed("l")
  paw.keymap.feed("<CR>")
  paw.keymap.feed("l")
  paw.keymap.feed("<Esc>")
  eq(#clip:notes(), 2, "two notes were drawn")
  eq(paw.ui.messages()[#paw.ui.messages()].text, "added 2 notes to midi", "and Escape says so")
  paw.keymap.feed("i")
  paw.keymap.feed("<C-u>")
  paw.keymap.feed("<Esc>")
  eq(paw.ui.messages()[#paw.ui.messages()].text, "added 2 notes to midi", "an insert that wrote nothing says nothing")
end)

T.test("in insert mode a message goes beside the key line instead of hiding it", function()
  T.fresh()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.keybar.set("arrange", "i", { { "zq", "test key" }, { "<Esc>", "done" } })
  paw.keymap.set_mode("i")
  paw.notify("a message long enough to be seen beside the keys of insert mode, as the notation view says them")
  local rows = api.ui_snapshot(100, 30)
  local last = rows[#rows]
  eq(last:find("test key", 1, true) ~= nil, true, "the keys stay: " .. last)
  eq(last:find("a message long", 1, true) ~= nil, true, "and the message is there: " .. last)
  paw.keymap.set_mode("n")
  paw.ui.keybar.set("arrange", "i", nil)
  paw.ui.message = nil
  rows = api.ui_snapshot(100, 30)
  eq(rows[#rows]:find("a message long", 1, true), nil, "gone with the message")
end)
