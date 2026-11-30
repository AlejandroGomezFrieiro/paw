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

T.test("insert mode: a prompt opened from insert mode keeps the insert, and one u takes all of it back", function()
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
end)

T.test("insert mode: a prompt opened over a prompt that holds the insert keeps it too", function()
  local part = part_at(8)
  paw.keymap.set("<F3>", function()
    paw.ui.input({ prompt = "First: " }, function() end)
    paw.ui.input({ prompt = "Second: " }, function(text) api.clip_set(part:clips()[1].id, { name = text }) end)
  end, { mode = "i", view = "arrange" })
  T.after(function() paw.keymap.del("<F3>", { mode = "i", view = "arrange" }) end)
  keys("im<F3>")
  eq(paw.ui.prompt().prompt, "Second: ", "the second prompt has the keys")
  keys("Bass<CR>")
  eq(paw.keymap.mode, "i", "it goes back to insert mode")
  keys("<Esc>u")
  eq(spans(part), "", "one u takes back the clip and the name")
end)

T.test("insert mode: a count makes as many, and a clip in the way is refused", function()
  local part = part_at(0)
  part:add_clip({ start = 12, length = 4 })
  keys("i3m<Esc>")
  eq(spans(part), "0+4 12+4 4+4 8+4", "3m makes three clips one after the other")
  paw.cursor.set_beat(13)
  keys("im<Esc>")
  eq(#part:clips(), 4, "no clip where one is: insert mode moves nothing")
  eq(paw.ui.messages[#paw.ui.messages].text:find("a clip is there already", 1, true) ~= nil, true, "it says why")
end)

T.test("insert mode: r makes a region and ' a mark at the cursor", function()
  part_at(4)
  keys("ir'<Esc>")
  local regions, marks = paw.regions.list(), paw.marks.list()
  eq(#regions .. " " .. #marks, "1 1", "a region and a mark")
  eq(regions[1].beat .. "+" .. tostring(regions[1].length), "4+4", "the region at the cursor, a clip's length long")
  eq(marks[1].beat, 8, "the mark where the region ends")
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

T.test("insert mode: Ctrl-o then a motion moves the cursor and the insert goes on", function()
  local part = part_at(8)
  local edges = edges_of()
  keys("im<C-o>")
  eq(paw.keymap.mode, "n", "normal mode for one command")
  eq(paw.keymap.inserting(), true, "the insert is held")
  keys("3l")
  eq(paw.keymap.mode, "i", "insert mode again")
  keys("m<Esc>")
  eq(spans(part), "15+4 8+4", "the second clip at the cursor that the motion left")
  eq(edges, { "begin", "hold", "resume", "end" }, "one insert: no end before the Esc")
  keys("u")
  eq(spans(part), "", "one u takes back the insert and what the command did")
end)

T.test("insert mode: Ctrl-o then an operator joins the insert, and one u takes back both", function()
  local part = part_at(8)
  keys("im<Left><C-o>x")
  eq(paw.keymap.mode, "i", "insert mode again after the operator")
  eq(spans(part), "", "x deleted the clip that m made")
  keys("m<Esc>")
  eq(spans(part), "8+4", "the insert goes on")
  keys("u")
  eq(spans(part), "", "one u")
  eq(#part:clips(), 0, "no clip is left")
end)

T.test("insert mode: Ctrl-o then a command line command, then insert again as one step", function()
  local part = part_at(8)
  keys("im<C-o>:cursor.right<CR>")
  eq(paw.keymap.mode, "i", "the insert resumes after the command line")
  keys("m<Esc>")
  eq(spans(part), "13+4 8+4", "the command moved the cursor, then the clip went there")
  keys("u")
  eq(spans(part), "", "one u")
end)

T.test("insert mode: Esc after Ctrl-o cancels only the command and the insert goes on", function()
  local part = part_at(8)
  local edges = edges_of()
  keys("im<C-o>")
  keys("<Esc>")
  eq(paw.keymap.mode, "i", "back in insert mode")
  keys("m<Esc>")
  eq(spans(part), "12+4 8+4", "both clips are there")
  eq(edges, { "begin", "hold", "resume", "end" }, "the insert stayed open")
  keys("u")
  eq(spans(part), "", "one u")
end)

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
