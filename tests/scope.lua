-- Tests of narrowing to a group (paw.scope), freezing parts, groups and
-- blocks of subprojects (paw.freeze, paw.freeze_block,
-- crates/paw-core/src/freeze.rs), bounces (paw.bounce) and stems by group
-- (paw.export). Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, near, fails, fresh = T.test, T.eq, T.near, T.fails, T.fresh
local api = paw.api
local ffi = require("ffi")
local L = paw.layout

local W, H = 160, 48

local initial = L.capture()

local function reset()
  paw.keymap.feed("<Esc><Esc>")
  while paw.ui.float do
    paw.ui.close()
  end
  L.restore(initial)
  paw.opt.scope_rest = "play"
  paw.ui.focus("arrange")
end

local function start() return T.start({ engine = true, setup = reset }) end

local keys = T.keys

local function screen() return table.concat(api.ui_snapshot(W, H), "\n") end

local function names(ids)
  local out = {}
  for i, id in ipairs(ids) do
    out[i] = api.part_get(id).name
  end
  return table.concat(out, " ")
end

--- A part with a synth playing a few notes.
local function synth(name, pitch)
  local t = paw.add_part({ name = name })
  t:add_device("synth", { attack = 0.001, release = 0.05 })
  t:add_clip({
    start = 0,
    length = 4,
    notes = {
      { pitch = pitch, start = 0, length = 1 },
      { pitch = pitch + 4, start = 1, length = 1 },
      { pitch = pitch + 7, start = 2, length = 2 },
    },
  })
  return t
end

--- Orchestra holding Strings (Violins, Cellos) and Brass (Horns); Drums
--- outside it.
local function orchestra()
  local violins, cellos, horns = synth("Violins", 72), synth("Cellos", 48), synth("Horns", 60)
  local drums = synth("Drums", 36)
  local strings = paw.groups.make({ violins, cellos }, "Strings")
  local brass = paw.groups.make({ horns }, "Brass")
  local orch = paw.groups.make({ strings, brass }, "Orchestra")
  paw.flush()
  api.undo_checkpoint()
  return {
    violins = violins,
    cellos = cellos,
    horns = horns,
    drums = drums,
    strings = strings,
    brass = brass,
    orchestra = orch,
  }
end

--- The samples of a 32-bit float WAV file written by `paw.render`.
local function samples(path)
  local data = T.read_file(path)
  local at = data:find("data", 1, true)
  local n = (#data - (at + 7)) / 4
  local buf = ffi.new("float[?]", n)
  ffi.copy(buf, data:sub(at + 8), n * 4)
  return buf, n
end

--- The largest difference between two float WAV files, sample by sample,
--- and the larger file's peak.
local function difference(a, b)
  local x, n = samples(a.path)
  local y, m = samples(b.path)
  local worst, peak = 0, 0
  for i = 0, math.min(n, m) - 1 do
    worst = math.max(worst, math.abs(x[i] - y[i]))
    peak = math.max(peak, math.abs(x[i]))
  end
  return worst, peak, n, m
end

local renders = 0
local function render(opts)
  renders = renders + 1
  return paw.render(T.scratch .. "/scope" .. renders .. ".wav", paw.util.merge({ bits = 32, tail = 1 }, opts or {}))
end

-- Narrowing ---------------------------------------------------------------------------

test("narrowing to a group shows its parts alone in this window, and widening comes back", function()
  start()
  local o = orchestra()
  paw.cursor.set_part(o.drums)
  paw.scope.narrow("Strings")
  eq(#paw.ui.tabs, 1, "in this window: no tab of its own")
  eq(L.tab_title(paw.ui.tabs[1]), "Strings", "the tab is named after its window's scope")
  eq(names(paw.groups.rows()), "Strings Violins Cellos", "the arrange view's rows")
  eq(paw.cursor.part_id(), o.strings.id, "the cursor came inside")
  -- The message line can still name a part of an earlier test.
  paw.ui.message = nil
  local text = screen()
  eq(
    text:find("Violins", 1, true) ~= nil and text:find("Horns", 1, true) == nil and text:find("Drums", 1, true) == nil,
    true,
    "drawn: only the strings:\n" .. text
  )
  eq(text:find("Strings 1.1", 1, true) ~= nil, true, "the window bar says so\n" .. text)
  -- The rest of the program sees the scope too.
  local items = paw.pick.sources:get("parts").items()
  eq(#items, 3, "the part picker lists its parts")
  eq(names(paw.scope.parts()), "Strings Violins Cellos", "paw.scope.parts")
  paw.ui.show("mixer")
  eq(screen():find("Horns", 1, true), nil, "the mixer shows the scope of the arrange window")
  paw.ui.hide("mixer")
  -- Motions stay inside.
  keys("G")
  eq(paw.cursor.part_id(), o.cellos.id, "G: the last part of the scope")
  keys("gg")
  eq(paw.cursor.part_id(), o.strings.id, "gg: the first")
  -- Folding the group itself does not empty the window.
  paw.groups.fold(o.strings.id, true)
  eq(names(paw.groups.rows()), "Strings Violins Cellos", "the scope's own fold is open in it")
  paw.groups.fold(o.strings.id, false)
  -- Back out.
  eq(paw.scope.widen(), true, "widened")
  eq(paw.scope.current(), nil, "no scope")
  eq(#paw.groups.rows(), 7, "every part again")
  reset()
end)

test("a group's scope works out its parts again after a change of the group, not after an edit of a note", function()
  start()
  local o = orchestra()
  -- The list of parts as text, open in no window: it reads its lines again
  -- in the events of each edit.
  keys(":vs paw://parts<CR>:q<CR>")
  T.after(function() keys(":bd paw://parts<CR>") end)
  paw.scope.narrow("Strings")
  eq(names(paw.scope.parts()), "Strings Violins Cellos", "the strings")
  local function made()
    for _, s in ipairs(require("paw.derived").stats()) do
      if s.name == "scope.parts" then return s.made end
    end
  end
  local before = made()
  o.violins:clips()[1]:add_note({ pitch = 79, start = 3, length = 1 })
  api.undo_checkpoint()
  -- The events of the edit come, as at the end of a key.
  paw.flush()
  eq(names(paw.scope.parts()), "Strings Violins Cellos", "the same parts after a note edit")
  eq(made(), before, "a note edit does not work them out again")
  -- Out of the group in place: only the marks of the part change.
  paw.groups.remove(o.cellos, true)
  api.undo_checkpoint()
  paw.flush()
  eq(names(paw.scope.parts()), "Strings Violins", "a part taken out of the group is outside")
  reset()
end)

test("zn takes a motion: znag, znn, ]z [z beside, zw up, zW to the song, <C-o> back into a scope", function()
  start()
  local o = orchestra()
  paw.cursor.set_part(o.violins)
  keys("znag")
  eq(paw.scope.breadcrumb(), "Song › Strings", "znag: the group at the cursor")
  keys("]z")
  eq(paw.scope.breadcrumb(), "Song › Brass", "]z: the next group of the same parent")
  keys("[z")
  eq(paw.scope.breadcrumb(), "Song › Strings", "[z: back")
  paw.cursor.set_part(o.violins)
  keys("znn")
  eq(paw.scope.breadcrumb(), "Song › Strings › Violins", "znn: the innermost not entered yet, the part")
  keys("]z")
  eq(paw.scope.breadcrumb(), "Song › Strings › Cellos", "]z: the next part of the parent")
  keys("zw")
  eq(paw.scope.breadcrumb(), "Song › Strings", "zw: up one level")
  keys("zW")
  eq(paw.scope.current(), nil, "zW: the song")
  eq(#paw.groups.rows(), 7, "every part")
  keys("<C-o>")
  eq(paw.scope.breadcrumb(), "Song › Strings", "<C-o> comes back into the scope")
  keys("<C-i>")
  eq(paw.scope.current(), nil, "<C-i> goes forward again")
  keys("ggVjzn")
  eq(names(paw.scope.parts()), "Orchestra Strings", "{Visual}zn: the selected parts")
  reset()
end)

test("a split shows the song beside a scope; an edit in one shows in the other; the project keeps both", function()
  start()
  local o = orchestra()
  local song = L.current()
  paw.cursor.set_part(o.violins)
  keys("<Space>zv")
  local strings = L.current()
  eq(strings ~= song, true, "a new window")
  eq(paw.scope.current(song), nil, "the first shows the song")
  eq(paw.scope.breadcrumb(paw.scope.current(strings)), "Song › Strings", "the new one the group at the cursor")
  o.cellos.name = "Basses"
  paw.flush()
  local text = screen()
  eq(select(2, text:gsub("Basses", "")) >= 2, true, "the rename shows in both windows:\n" .. text)
  eq(text:find("Drums", 1, true) ~= nil, true, "the song's window still has the drums")
  -- The graphical window gets each window's scope through the same scene.
  local function scene(win)
    paw.ui.render_scene("arrange", 100, 30, { w = 8, h = 16 }, win)
    local patch = api.scene_end(0, "scope" .. win.id) or ""
    api.scene_forget(0)
    return patch
  end
  eq(scene(song):find("Drums", 1, true) ~= nil, true, "the song's scene has the drums")
  eq(scene(strings):find("Drums", 1, true), nil, "the scope's scene has not")
  keys("<C-w>h")
  eq(paw.scope.current(), nil, "the song's window in front")
  eq(#paw.scope.parts(), 7, "and what the program reads is the song")
  keys("<C-w>l")
  -- The project keeps each window's scope.
  local path = T.scratch .. "/scope-split"
  keys(":w " .. path .. "<CR>")
  L.restore(initial)
  keys(":e " .. path .. "<CR>")
  local shown = {}
  for _, win in ipairs(L.windows(paw.ui.tabs[1].layout)) do
    local scope = win.view == "arrange" and paw.scope.current(win)
    if win.view == "arrange" then shown[#shown + 1] = scope and paw.scope.breadcrumb(scope) or "Song" end
  end
  eq(table.concat(shown, ", "), "Song, Song › Strings", "opened again: the song beside the strings")
  keys("<Space>zt")
  eq(#paw.ui.tabs, 2, "<Space>zt: a tab")
  reset()
end)

test("a part added in a scope goes into its group; one undo tree", function()
  start()
  local o = orchestra()
  paw.scope.narrow("Strings")
  local violas = paw.add_part({ name = "Violas" })
  T.settle()
  eq(paw.groups.of(violas.id), o.strings.id, "the new part is in Strings")
  eq(names(paw.groups.rows()), "Strings Violins Cellos Violas", "and in sight")
  api.undo_checkpoint()
  o.violins.name = "First violins"
  api.undo_checkpoint()
  paw.scope.widen()
  paw.undo()
  eq(o.violins.name, "Violins", "the rename made in the scope is undone from outside it")
  paw.undo()
  eq(pcall(api.part_get, violas.id), false, "and so is the part added there")
  reset()
end)

test("in a scope Ex ranges, :g, :s and paw://parts see only its parts, and writing it leaves the rest alone", function()
  local start_options = paw.option.snapshot()
  do
    start()
    local o = orchestra()
    paw.scope.narrow("Strings")
    local function range(text) return names(paw.ex.range(text).parts) end
    eq(range("t*"), "Strings Violins Cellos", "t*")
    eq(range("t2"), "Violins", "t2 is the scope's second part")
    eq(range("t$"), "Cellos", "t$ its last")
    eq(range("t/o/"), "Violins Cellos", "t/o/ searches the scope's names")
    local _, _, err = paw.ex.range("t5")
    eq(tostring(err):find("3 parts", 1, true) ~= nil, true, "t5 is past its end: " .. tostring(err))
    keys(":%s/c3/d3/<CR>")
    paw.flush()
    local function first(t) return t:clips()[1]:notes()[1].pitch end
    eq(first(o.cellos), 50, ":%s changed the scope's notes")
    eq(first(o.drums), 36, "and not the rest's")
    keys(":g/c4/d<CR>")
    eq(#o.horns:clips()[1]:notes(), 3, ":g finds nothing in the scope to delete: the horns' C4 is outside it")
    keys(":g/c5/d<CR>")
    eq(#o.violins:clips()[1]:notes(), 2, ":g/c5/d deletes the violins' C5")
    reset()
  end
  do
    paw.option.restore(start_options)
    start()
    local o = orchestra()
    -- A buffer an earlier test read is forgotten, so that this one reads afresh.
    local function forget()
      for _, buf in ipairs(L.buffers_list()) do
        if buf.type == "textbuf" then L.buf_delete(buf) end
      end
    end
    forget()
    T.after(forget)
    -- One read wide is read again in the narrowed window.
    keys(":e paw://parts<CR>")
    keys(":b arrange<CR>")
    paw.scope.narrow("Strings")
    keys(":e paw://parts<CR>")
    local lines = {}
    for i, l in ipairs(paw.textbuf.buf().state.text.lines) do
      lines[i] = l.text
    end
    local text = table.concat(lines, "\n")
    eq(text:find("Violins", 1, true) ~= nil and text:find("Horns", 1, true) == nil, true, "only the strings: " .. text)
    -- Rename the cellos and write: the rest keeps its parts and their order.
    keys("G0")
    keys('cw"Basses"<Esc>')
    keys(":w<CR>")
    keys("y")
    eq(o.cellos.name, "Basses", "renamed")
    eq(names(api.part_list()), "Orchestra Strings Violins Basses Brass Horns Drums", "the rest as it was")
    reset()
  end
end)

-- Scopes of time ---------------------------------------------------------------------------

local function said() return paw.ui.message and paw.ui.message.text or "" end

--- The orchestra, a long drum clip, and a region Bridge over bars 17-24
--- in 6/8 (the song is in 4/4 before and after). Returns its beats too.
local function bridge()
  local o = orchestra()
  o.drums:add_clip({ start = 40, length = 80, notes = { { pitch = 36, start = 0, length = 1 } } })
  keys(":timesig 6/8 at 17<CR>")
  keys(":timesig 4/4 at 25<CR>")
  local from, to = paw.time.bar_start(17), paw.time.bar_start(25)
  paw.regions.add(from, to - from, "Bridge")
  paw.flush()
  return o, from, to
end

-- The ruler of a scope: the window bar in its left cells (the scope's
-- path and the cursor's place in its bars and the song's), the scope's
-- bars on the bar row and the song's under them with `@`, no region row
-- for the region that is the scope, and a hard end: `┃` down every row,
-- nothing after it, and what the ruler says there.
test(
  "a region scope: its time from bar 1 in its meter, the cursor and loop kept in it, the window bar, its end, and K",
  function()
    do
      start()
      local o, from, to = bridge()
      eq(to - from, 24, "eight bars of 6/8")
      local edits = api.project_get().edits
      paw.cursor.set_part(o.drums)
      paw.cursor.set_beat(from + 1)
      keys("znar")
      eq(paw.scope.current().kind, "region", "znar: a scope of the region")
      eq(#paw.groups.rows(), 7, "every part")
      eq(paw.cursor.beat, from, "the cursor came into its time")
      local t = api.transport_get()
      eq(t.loop_enabled and t.loop_start == from and t.loop_end == to, true, "the loop is the region")
      local text = screen()
      eq(text:find("Bridge 1.1 @17.1", 1, true) ~= nil, true, "the status line: the path, and both places")
      eq(text:find("cur 1.1 @17.1", 1, true) ~= nil, true, "the window bar: the place in its bars and the song's")
      eq(text:find("loop 1%D+8%D") ~= nil, true, "the status line's loop in its bars")
      eq(paw.ruler.bar_number(18), 2, "the song's bar 18 is its bar 2")
      -- Motions stop at its edges.
      keys("$")
      eq(paw.cursor.beat, to, "$: the drums' clip ends after it; the cursor stops at its end")
      keys("0")
      eq(paw.cursor.beat, from, "0: its start")
      keys("20W")
      eq(paw.cursor.beat, to, "W stops at its end")
      -- Bars typed are its own.
      keys("3|")
      eq(paw.cursor.beat, paw.time.bar_start(19), "3| is the song's bar 19")
      eq(screen():find("Bridge 3.1 @19.1", 1, true) ~= nil, true, "and the status line says both\n" .. screen())
      keys(":2<CR>")
      eq(paw.cursor.beat, paw.time.bar_start(18), ":2 is the song's bar 18")
      eq(api.project_get().edits, edits, "nothing in the project changed")
      paw.regions.add(to, 8, "Outro")
      keys("]z")
      eq(paw.scope.breadcrumb(), "Song › Outro", "]z: the next region")
      keys("[z")
      eq(paw.scope.breadcrumb(), "Song › Bridge", "[z: the region before")
      keys("zw")
      eq(paw.scope.current(), nil, "zw: the song")
      eq(api.transport_get().loop_enabled, false, "the loop as it was")
      keys("0")
      eq(paw.cursor.beat, 0, "the cursor goes anywhere again")
      reset()
    end
    do
      start()
      paw.opt.zoom = 1
      local parts = {}
      for _, name in ipairs({ "Kick", "Snare", "Bass" }) do
        local t = paw.add_part({ name = name })
        t:add_clip({ name = name, start = 0, length = 96 })
        parts[#parts + 1] = t
      end
      paw.groups.make({ parts[1], parts[2] }, "Drums")
      paw.regions.add(0, 32, "Intro")
      paw.regions.add(32, 32, "Verse")
      paw.regions.add(64, 32, "Chorus")
      paw.flush()
      api.undo_checkpoint()
      paw.ui.views:get("arrange").scroll = 0
      paw.cursor.set_part(parts[3])
      paw.cursor.set_beat(32)
      keys(":narrow Verse<CR>")
      api.transport_seek(36)
      T.after(function() api.transport_seek(0) end)
      T.expect_screen("region_scope", 100, 30, { styles = false, rows = { 1, 28 } })
      eq(screen():find("Verse 1.1 @9.1", 1, true) ~= nil, true, "the status line: the path, and both places")
      keys("zw")
      reset()
    end
    do
      start()
      local o, from = bridge()
      paw.cursor.set_part(o.violins)
      paw.cursor.set_beat(from + 1)
      keys("znar")
      keys("K")
      local text = T.hover_text()
      eq(
        text:find("Scope  Bridge\n  Song › Bridge · bars 1-8 (song @17-24) · 6/8 · 7 parts\n", 1, true) ~= nil,
        true,
        text
      )
      eq(text:find("Part  Violins", 1, true) ~= nil, true, "then the part")
      reset()
    end
  end
)

test(
  "a region scope follows its region when it gets longer, u takes it back, and znn and ]z go to regions inside and beside",
  function()
    do
      start()
      local o, from, to = bridge()
      paw.cursor.set_part(o.violins)
      paw.cursor.set_beat(from + 1)
      keys("znar")
      local a, b = paw.scope.span()
      eq(a == from and b == to, true, "the bridge's time")
      paw.regions.set(paw.regions.find("Bridge").id, { length = to - from + 6 })
      a, b = paw.scope.span()
      eq(a == from and b == to + 6, true, "the window shows the longer region at once")
      keys("u")
      a, b = paw.scope.span()
      eq(a == from and b == to, true, "u: the bridge's time again")
      reset()
    end
    do
      start()
      orchestra()
      paw.regions.add(0, 16, "Chorus")
      paw.regions.add(0, 8, "Verse A")
      paw.regions.add(8, 8, "Verse B")
      paw.regions.add(16, 8, "Outro")
      paw.flush()
      paw.cursor.set_beat(2)
      keys("znar")
      eq(paw.scope.breadcrumb(), "Song › Verse A", "znar: the innermost region at the cursor")
      keys("zW")
      keys(":narrow Chorus<CR>")
      keys("znn")
      eq(paw.scope.breadcrumb(), "Song › Chorus › Verse A", "znn in a region: the region inside it")
      keys("]z")
      eq(paw.scope.breadcrumb(), "Song › Chorus › Verse B", "]z: its sibling")
      keys("]z")
      eq(paw.scope.breadcrumb(), "Song › Chorus › Verse B", "not the Outro, which is not inside Chorus")
      reset()
    end
  end
)

-- Views in a scope ------------------------------------------------------------------------

--- A clip on a part from one bar of the song to another, with a note in
--- each of its bars a little after the bar's start.
local function clip_over(part, first, last)
  local start = paw.time.bar_start(first)
  local notes = {}
  for bar = first, last - 1 do
    notes[#notes + 1] = { pitch = 60 + bar, start = paw.time.bar_start(bar) - start + 0.1, length = 0.5 }
  end
  return part:add_clip({ start = start, length = paw.time.bar_start(last) - start, notes = notes })
end

--- The line of the screen that holds a text.
local function line_with(text, what)
  for line in (text .. "\n"):gmatch("(.-)\n") do
    if line:find(what, 1, true) then return line end
  end
  return ""
end

test(
  "a scope inside a scope shows what both show; dar, :%quantize and @19 work in Song › Bridge › Strings",
  function()
    do
      start()
      local o, from, to = bridge()
      keys(":narrow Bridge<CR>")
      keys(":narrow Strings<CR>")
      eq(paw.scope.breadcrumb(), "Song › Bridge › Strings", "its path")
      eq(names(paw.groups.rows()), "Strings Violins Cellos", "the strings")
      local a, b = paw.scope.span()
      eq(a == from and b == to, true, "in the bridge's time")
      eq(paw.scope.contains(o.drums), false, "not the drums")
      eq(screen():find("Song › Bridge › Strings", 1, true) ~= nil, true, "the status line")
      keys(":narrow Brass<CR>")
      eq(said():find("no part of Brass is in Strings", 1, true) ~= nil, true, "an empty scope is refused: " .. said())
      keys("zw")
      eq(paw.scope.breadcrumb(), "Song › Bridge", "zw: up one level")
      eq(#paw.groups.rows(), 7, "every part again")
      keys(":narrow Strings<CR>")
      keys(":widen!<CR>")
      eq(paw.scope.current(), nil, ":widen! goes up to the song")
      reset()
    end
    do
      start()
      local o, from = bridge()
      local inside = clip_over(o.violins, 18, 20)
      local before = clip_over(o.violins, 2, 3)
      local horns = clip_over(o.horns, 18, 20)
      paw.flush()
      api.undo_checkpoint()
      keys(":narrow Bridge<CR>")
      keys(":narrow Strings<CR>")
      paw.cursor.set_part(o.violins)
      paw.cursor.set_beat(from + 2)
      -- The part column: the scope's parts from 1.
      local text = screen()
      -- The part's own row, not the window bar that names the scope.
      local first
      for line in text:gmatch("[^\n]+") do
        if line:find("Strings", 1, true) and not line:find("›", 1, true) then
          first = line
          break
        end
      end
      eq(first ~= nil and first:match("^%s*1%s") ~= nil, true, "row 1: " .. tostring(first))
      eq(line_with(text, "Cellos"):find("3", 1, true) ~= nil, true, "Cellos is row 3: " .. line_with(text, "Cellos"))
      keys("vie")
      local sel = paw.selection.extent()
      eq(
        table.concat({ sel.r0, sel.r1, sel.c0, sel.c1 }, " "),
        table.concat({ 1, 3, from, paw.time.bar_start(25) }, " "),
        "vie: the scope's three rows in its time"
      )
      keys("<Esc>")
      paw.cursor.set_beat(from + 2)
      keys("dar")
      local function has(t, clip)
        for _, c in ipairs(api.clip_list(t.id)) do
          if c.id == clip.id then return true end
        end
        return false
      end
      eq(has(o.violins, inside), false, "the violins' clip in the region is gone")
      eq(has(o.violins, before), true, "the one before the region stays")
      eq(has(o.horns, horns), true, "the horns are not in the scope: their clip stays")
      keys("u")
      eq(has(o.violins, inside), true, "u: back")
      reset()
    end
    do
      start()
      local o, from, to = bridge()
      local clip = clip_over(o.cellos, 15, 27)
      -- A long note before the bridge that sounds into it: not in its time.
      api.clip_note_add(clip.id, { pitch = 50, start = from - clip.start - 2.9, length = 8 })
      paw.flush()
      keys(":narrow Bridge<CR>")
      keys(":%quantize 1/4<CR>")
      for _, n in ipairs(api.clip_notes(clip.id)) do
        local at = clip.start + n.start
        local snapped = math.abs(n.start - math.floor(n.start + 0.5)) < 1e-6
        eq(snapped, at >= from and at < to, "only the notes in bars 17-24 of the song snap: " .. n.pitch)
      end
      keys(":tempo 96 at @19<CR>")
      local point = paw.tempo.point_at(paw.time.bar_start(19))
      eq(point.beat .. " " .. point.bpm, paw.time.bar_start(19) .. " 96", ":tempo 96 at @19: the song's bar 19")
      keys("0")
      keys(":@20<CR>")
      eq(paw.cursor.beat, paw.time.bar_start(20), ":@20 is the song's bar 20")
      keys("0")
      keys("@21|")
      eq(paw.cursor.beat, paw.time.bar_start(21), "@21| is the song's bar 21")
      reset()
    end
  end
)

test(
  "a clip across the scope's start is drawn cut, and the piano roll in a scope shows its clips and stops at its end",
  function()
    do
      start()
      local o, from = bridge()
      local clip = clip_over(o.violins, 15, 19)
      paw.flush()
      keys(":narrow Bridge<CR>")
      eq(
        line_with(screen(), "Violins"):find("‹", 1, true) ~= nil,
        true,
        "‹ at the cut: " .. line_with(screen(), "Violins")
      )
      paw.cursor.set_part(o.violins)
      paw.cursor.set_beat(from)
      keys("x")
      eq(
        #api.clip_list(o.violins.id) == 1 and api.clip_list(o.violins.id)[1].id ~= clip.id,
        true,
        "the whole clip went"
      )
      reset()
    end
    do
      start()
      local o, from, to = bridge()
      local clip = clip_over(o.violins, 15, 27)
      clip_over(o.cellos, 18, 20)
      clip_over(o.horns, 18, 20)
      paw.flush()
      keys(":narrow Bridge<CR>")
      keys(":narrow Strings<CR>")
      paw.cursor.set_part(o.violins)
      paw.cursor.set_beat(from + 1)
      keys("<CR>")
      eq(paw.ui.focused, "pianoroll", "the roll")
      local parts = {}
      for _, n in ipairs(paw.roll_clips.context()) do
        parts[api.part_get(n.part).name] = true
      end
      eq(parts.Cellos and not parts.Horns and not parts.Drums, true, "behind its notes: the cellos, not the rest")
      keys("$")
      eq(clip.start + paw.ui.views:get("pianoroll"):beat(), to, "$ stops at the scope's end")
      keys("0")
      eq(clip.start + paw.ui.views:get("pianoroll"):beat() >= from, true, "0 stays in it")
      reset()
    end
  end
)

-- What the rest does ---------------------------------------------------------------------

test(
  "scope_rest=mute silences the rest, and scope_rest=frozen plays it from files rendered in the background",
  function()
    do
      start()
      local o = orchestra()
      paw.project.tempo = 60
      paw.scope.narrow("Strings")
      paw.opt.scope_rest = "mute"
      paw.transport.seek(0)
      paw.transport.play()
      T.until_(function() return T.level(o.violins) > 0.01 end, "the violins to be heard")
      eq(T.level(o.drums) < 1e-4, true, "the drums are silent")
      eq(T.level(o.orchestra) > 0.01, true, "the group the strings pass through is not")
      keys("zW")
      T.until_(function() return T.level(o.drums) > 0.01 end, "the drums to be heard")
      T.stop()
      eq(o.drums.mute, false, "the project's mute was not touched")
      reset()
    end
    do
      start()
      local o = orchestra()
      paw.scope.narrow("Strings")
      local edits = api.project_get().edits
      eq(names(paw.scope.rest_parts()), "Brass Drums", "the parts of the rest: whole groups, not the scope's own")
      paw.opt.scope_rest = "frozen"
      T.advance_until(function() return #paw.scope.held() == 2 end, "the rest to be frozen", 60000)
      T.until_(function() return #api.engine_held() == 2 end, "the engine to play them from files")
      eq(api.project_get().edits, edits, "the project is not changed")
      keys("zW")
      eq(#api.engine_held(), 0, "the song plays everything live")
      keys("<C-o>")
      eq(#api.engine_held(), 2, "back in the scope, the files are there already")
      -- An edit to a frozen part plays it live until it is rendered again.
      o.horns:clips()[1]:set_notes({ { pitch = 62, start = 0, length = 2 } })
      T.advance_until(function() return #paw.scope.held() == 2 end, "the brass to be frozen again", 60000)
      paw.scope.widen()
      eq(#api.engine_held(), 0, "widening lets it go")
      reset()
    end
  end
)

test("the engine lets go of a held part that is gone, and another project holds none", function()
  fresh()
  local file = T.scratch .. "/held.wav"
  local gone = paw.add_part({ name = "Gone" })
  api.engine_hold(gone.id, file)
  api.part_remove(gone.id)
  api.engine_hold(gone.id, nil)
  eq(#api.engine_held(), 0, "a part that is gone is let go")
  api.engine_hold(paw.add_part({ name = "Kept" }).id, file)
  fresh()
  eq(#api.engine_held(), 0, "another project plays all its parts live")
end)

-- Freezing -----------------------------------------------------------------------------

--- The file that part `t` plays in place of its clips and devices, or nil.
local function file_of(t)
  local state = paw.freeze.frozen(t) and api.freeze_state(t.id or t)
  return state and state.file
end

--- Type `text`, and play until part `t` is frozen: its render bakes in the
--- background.
local function freeze_keys(text, t)
  keys(text)
  T.until_(function() return paw.freeze.state(t) == "frozen" end, "the freeze to be made")
end

-- Bounce ---------------------------------------------------------------------------

--- The place of each part in the song's list.
local function places()
  local out = {}
  for i, id in ipairs(api.part_list()) do
    out[id] = i
  end
  return out
end

test(
  "a bounce takes a range of parts or of bars, mutes only those bars, and before the fader gives the new part the fader",
  function()
    do
      start()
      local a, b, c = synth("A", 60), synth("B", 64), synth("C", 67)
      paw.flush()
      api.undo_checkpoint()
      local live = render()
      local count, at = #api.part_list(), places()
      local files = {}
      local function bounced()
        local t = paw.cursor.part()
        files[#files + 1] = t:clips()[1].file
        return t
      end
      local function muted() return tostring(a.mute) .. " " .. tostring(b.mute) .. " " .. tostring(c.mute) end

      keys(string.format(":t%d,t%dbounce<CR>", at[a.id], at[b.id]))
      local t = bounced()
      eq(t.name .. " " .. #t:clips(), "A + 1 (bounced) 1", "one new part with one clip for both")
      eq(#api.part_list() .. " " .. muted(), (count + 1) .. " true true false", "and both parts muted")
      eq(places()[t.id], at[b.id] + 1, "below the last of them")
      local worst = difference(live, render())
      eq(worst < 1e-5, true, "the song sounds the same: " .. worst)
      keys("u")

      paw.cursor.set_part(b)
      keys("Vj<Esc>")
      keys(":t'<,'>bounce<CR>")
      t = bounced()
      eq(t.name .. " " .. muted(), "B + 1 (bounced) false true true", "the parts of the selection")
      keys("u")
      paw.cursor.set_part(b)
      keys("Vj<Space>tb")
      t = bounced()
      eq(
        t.name .. " " .. paw.keymap.mode,
        "B + 1 (bounced) n",
        "<Space>tb in visual mode: the same, and visual mode ends"
      )
      keys("u")
      paw.cursor.set_part(b)
      keys("<Space>tb")
      eq(bounced().name, "B (bounced)", "<Space>tb in normal mode: the part at the cursor")
      keys("u")

      paw.cursor.set_part(a)
      paw.cursor.set_beat(1)
      keys("vll<Esc>")
      keys(":'<,'>bounce<CR>")
      t = bounced()
      local selection, clip = paw.selection.span(paw.selection.last()), t:clips()[1]
      eq(t.name, "A (bounced)", "the part of the selection")
      near(clip.start, selection.c0, 1e-9, "the clip starts where the selection starts")
      -- The last note that starts in it plays to beat 4. At 120 bpm the tail of
      -- 2 seconds is 4 beats.
      near(clip.length, math.max(selection.c1, 4) - selection.c0 + 4, 1e-3, "and holds its notes whole and the tail")
      keys("u")
      for _, file in ipairs(files) do
        os.remove(file)
      end
      reset()
    end
    do
      start()
      local lead = paw.add_part({ name = "Lead" })
      lead:add_device("synth", { attack = 0.001, release = 0.05 })
      local notes = {}
      for beat = 0, 46, 2 do
        notes[#notes + 1] = { pitch = 60 + beat % 12, start = beat, length = 1 }
      end
      -- One note is held into bar 5, and one rings on past bar 8.
      notes[#notes + 1] = { pitch = 48, start = 14, length = 4 }
      notes[#notes + 1] = { pitch = 50, start = 30, length = 4 }
      lead:add_clip({ name = "Lead", start = 0, length = 48, notes = notes })
      paw.flush()
      api.undo_checkpoint()
      local live = render()
      paw.cursor.set_part(lead)
      keys(":5,8bounce<CR>")
      local bounced = paw.cursor.part()
      local file = bounced:clips()[1].file
      eq(
        said(),
        "bounced bars 5–8 of Lead to “Lead (bounced)”; those bars of Lead muted · u undoes it",
        "the message names the bars and the new part"
      )
      local parts = {}
      for i, c in ipairs(api.clip_list(lead.id)) do
        parts[i] = string.format("%g-%g%s", c.start, c.start + c.length, c.muted and " muted" or "")
      end
      eq(table.concat(parts, ", "), "0-16, 16-32 muted, 32-48", "bars 5 to 8 cut out and muted, the rest plays")
      eq(
        tostring(lead.mute) .. " " .. bounced:clips()[1].start,
        "false 14",
        "the part plays, and the new clip starts with the note held into the bars"
      )
      local worst, peak, n, m = difference(live, render())
      eq(m, n, "as long as before")
      eq(peak > 0.05, true, "it sounds")
      eq(worst < 1e-5, true, "the same sound, with the notes across the edges whole: " .. worst)
      T.expect_screen("bounce_bars", 100, 16, { rows = { 1, 12 } })
      paw.cursor.set_beat(20)
      paw.cursor.set_part(lead)
      keys("K")
      eq(
        screen():find("muted by a bounce: “Lead (bounced)” plays it", 1, true) ~= nil,
        true,
        "K names the new part"
      )
      keys("<Esc>u")
      parts = {}
      for i, c in ipairs(api.clip_list(lead.id)) do
        parts[i] = string.format("%g-%g%s", c.start, c.start + c.length, c.muted and " muted" or "")
      end
      local kept = #api.clip_notes(api.clip_list(lead.id)[1].id)
      eq(
        table.concat(parts, ", ") .. " " .. #api.part_list() .. " " .. kept,
        "0-48 1 26",
        "one u puts the clip back whole"
      )
      os.remove(file)
      reset()
    end
    do
      start()
      local pad = synth("Pad", 60)
      local echo = paw.add_part({ name = "Echo" })
      echo:add_device("delay", {})
      pad.volume, pad.pan = -6, -0.5
      pad:send(echo, -9)
      paw.flush()
      api.undo_checkpoint()
      local live = render()
      paw.cursor.set_part(pad)
      keys(":bounce tap=pre<CR>")
      local bounced = paw.cursor.part()
      local send = api.part_get(bounced.id).sends[1]
      eq(
        string.format("%s %g %g %s %g", bounced.name, bounced.volume, bounced.pan, send.target == echo.id, send.level),
        "Pad (bounced) -6 -0.5 true -9",
        "the fader, the pan and the send"
      )
      local worst, peak = difference(live, render())
      eq(peak > 0.05, true, "it sounds")
      eq(worst < 1e-5, true, "the same sound, with the fader live: " .. worst)
      os.remove(bounced:clips()[1].file)
      keys("u")
      fails(function() paw.commands.exec("t*bounce tap=pre") end, "one part at a time", "tap=pre of two parts")
      fails(function() paw.commands.exec("bounce tap=master") end, "tap=post or tap=pre", "a tap that plays twice")
      reset()
    end
  end
)

test("freezing is one undo step saved with the project; :freeze, :unfreeze, and an edit asks to unfreeze", function()
  local start_options = paw.option.snapshot()
  do
    start()
    local t = synth("Pad", 55)
    paw.flush()
    api.undo_checkpoint()
    local file = paw.freeze.freeze(t, { wait = true })
    api.undo_checkpoint()
    paw.undo()
    eq(paw.freeze.state(t), nil, "undone")
    paw.redo()
    eq(file_of(t), file, "and redone")
    local dir = T.scratch .. "/frozen-project"
    os.execute("mkdir -p '" .. dir .. "'")
    paw.cmd("write", { dir .. "/song" })
    local saved = {}
    local function read(folder)
      for _, entry in ipairs(api.read_dir(folder)) do
        local path = folder .. "/" .. entry.name
        if entry.is_dir then
          read(path)
        else
          saved[#saved + 1] = T.read_file(path)
        end
      end
    end
    read(dir .. "/song/parts/Pad")
    saved = table.concat(saved, "\n")
    eq(saved:find('"media/Pad%-frozen') ~= nil, true, "the file is named relative to the project")
    paw.project.new()
    paw.open(dir .. "/song")
    local pad = paw.part(api.part_list()[1])
    local frozen = file_of(pad)
    eq(frozen and frozen:find("^/") ~= nil and io.open(frozen) ~= nil, true, "it opens frozen, the file found")
    paw.freeze.unfreeze(pad)
    eq(paw.freeze.state(pad), nil, ":unfreeze")
    reset()
  end
  do
    paw.option.restore(start_options)
    start()
    local t = synth("Keys", 64)
    paw.cursor.set_part(t)
    local clip = t:clips()[1]
    freeze_keys(":freeze<CR>", t)
    eq(paw.freeze.state(t), "frozen", ":freeze the cursor's part")
    clip:set_notes({ { pitch = 70, start = 0, length = 1 } })
    T.settle()
    eq(screen():find("Keys is frozen: unfreeze it", 1, true) ~= nil, true, "asked")
    keys("y<CR>")
    eq(paw.freeze.state(t), nil, "y: unfrozen")
    freeze_keys(":freeze Keys<CR>", t)
    eq(paw.freeze.state(t), "frozen", ":freeze by name")
    keys(":unfreeze<CR>")
    eq(paw.freeze.state(t), nil, ":unfreeze")
    reset()
  end
end)

-- What `K` says, as one text; the float closes again.
local function info()
  keys("K")
  local said = T.hover_text()
  paw.ui.close()
  return said
end

-- Freezing a block of a subproject --------------------------------------------------------

--- A return row Ballad with a block at beat 32 of the subproject Ballad (8
--- beats), whose part Keys has a synth, a delay and a few notes; the cursor
--- on the block.
local function ballad()
  local row = paw.add_part({ name = "Ballad" })
  local nest = api.nest_add({ name = "Ballad", length = 8 })
  local inside = api.part_add({ name = "Keys", nest = nest })
  paw.part(inside):add_device("synth", { attack = 0.001, release = 0.05 })
  paw.part(inside):add_device("delay", {})
  api.clip_add(inside, {
    start = 0,
    length = 4,
    notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 67, start = 2, length = 2 } },
  })
  local clip = api.clip_add(row.id, { nest = nest, start = 32 })
  paw.flush()
  api.undo_checkpoint()
  paw.cursor.set_part(row)
  paw.cursor.set_beat(33)
  return { row = row.id, nest = nest, keys = inside, clip = clip }
end

local function frozen_file(clip)
  local state = paw.freeze_block.frozen(clip) and api.freeze_state(nil, clip)
  return state and state.file
end

--- Type `text`, and play until block `clip` is frozen.
local function freeze_block_keys(text, clip)
  keys(text)
  T.until_(function() return paw.freeze_block.frozen(clip) end, "the freeze of the block to be made")
end

test(
  "a frozen part, a frozen group and a frozen block render as they did live, and a bounce sounds the same through the groups and the master",
  function()
    do
      start()
      local t = synth("Lead", 60)
      t:add_device("delay", {})
      paw.flush()
      local live = render()
      paw.freeze.freeze(t, { wait = true })
      eq(paw.freeze.state(t), "frozen", "frozen")
      eq(#t:clips(), 2, "its clip as it was, and the clip of the file")
      local frozen = render()
      local worst, peak = difference(live, frozen)
      eq(peak > 0.05, true, "it sounds")
      eq(worst < 1e-5, true, "the same sound, frozen as live: " .. worst)
      t.volume = -6
      local quieter = render()
      near(quieter.peak / frozen.peak, 10 ^ (-6 / 20), 1e-3, "the fader still works")
      reset()
    end
    do
      start()
      local o = orchestra()
      o.violins.volume, o.violins.pan = -6, 0.5
      o.strings:add_device("gain", { gain = -6 })
      paw.master:add_device("gain", { gain = -6 })
      paw.flush()
      api.undo_checkpoint()
      local live = render()
      local count = #api.part_list()
      paw.cursor.set_part(o.violins)
      keys(":bounce<CR>")
      local bounced = paw.cursor.part()
      local file = bounced:clips()[1].file
      eq(
        bounced.name .. " " .. tostring(o.violins.mute),
        "Violins (bounced) true",
        "a new part beside the muted original"
      )
      eq(said(), "bounced to “Violins (bounced)”; Violins muted · u undoes it", "the message names the new part")
      eq(places()[bounced.id], places()[o.violins.id] + 1, "right below it")
      eq(bounced.output, o.strings.id, "into the group of the original")
      eq(bounced.volume .. " " .. bounced.pan, "0 0", "its fader at 0 dB in the center")
      -- The group's gain, the master's gain and the part's fader are each heard once.
      local worst, peak = difference(live, render())
      eq(peak > 0.05, true, "it sounds")
      eq(worst < 1e-5, true, "the same sound, bounced as live: " .. worst)
      keys("u")
      eq(#api.part_list() .. " " .. tostring(o.violins.mute), count .. " false", "one u takes the bounce back")
      os.remove(file)
      reset()
    end
    do
      start()
      local o = orchestra()
      o.strings:add_device("delay", {})
      o.violins.volume = -3
      paw.flush()
      local live = render()
      paw.freeze.freeze(o.strings, { wait = true })
      eq(paw.freeze.state(o.violins), "held", "a member is held")
      eq(paw.freeze.state(o.strings), "frozen", "the group frozen")
      local worst, peak = difference(live, render())
      eq(peak > 0.05, true, "it sounds")
      eq(worst < 1e-5, true, "the song is the same: " .. worst)
      fails(function() paw.freeze.freeze(o.violins) end, "unfreeze that first", "a held part is not frozen again")
      -- The group's fader and mute stay live.
      o.strings.mute = true
      local without = render()
      o.strings.mute = false
      local w2 = difference(live, without)
      eq(w2 > 0.01, true, "muting the frozen group takes it out")
      reset()
    end
    do
      start()
      local b = ballad()
      local live = render()
      freeze_block_keys(":freeze<CR>", b.clip)
      local file = frozen_file(b.clip)
      eq(file ~= nil, true, ":freeze on the block")
      -- Muted inside, the subproject plays nothing: what sounds is the file.
      api.part_set(b.keys, { mute = true })
      paw.flush()
      api.undo_checkpoint()
      local worst, peak = difference(live, render())
      eq(peak > 0.05, true, "it sounds")
      eq(worst < 1e-5, true, "the same sound, frozen as live: " .. worst)
      keys(":unfreeze<CR>")
      eq(frozen_file(b.clip), nil, ":unfreeze")
      eq(render().peak < 1e-6, true, "live again: the muted part is silent")
      keys("u")
      eq(frozen_file(b.clip), file, "u: frozen again")
      keys("u")
      eq(api.part_get(b.keys, "mute"), false, "u: the mute undone")
      keys("u")
      eq(frozen_file(b.clip), nil, "u: the freeze undone")
      keys("<C-r>")
      eq(frozen_file(b.clip), file, "<C-r>: frozen again")
      reset()
    end
  end
)

test(
  "an edit inside a frozen part, group or block makes it stale with the reason, and only then; K says so, :freeze and u make it current",
  function()
    do
      start()
      local t = synth("Drums", 36)
      paw.cursor.set_part(t)
      paw.flush()
      freeze_keys(":freeze<CR>", t)
      local said = info()
      eq(said:find("frozen, up to date", 1, true) ~= nil, true, "K after :freeze: " .. said)
      keys("<Space>dd")
      keys("j+")
      T.until_(
        function() return screen():find("Drums is frozen: unfreeze it", 1, true) ~= nil end,
        "the question to unfreeze"
      )
      keys("n<CR>")
      keys("<Space>dd")
      eq(paw.ui.focused, "arrange", "back in the arrange view")
      said = info()
      eq(
        said:find("frozen, stale: Drums changed since: devices", 1, true) ~= nil,
        true,
        "K after + on a parameter: " .. said
      )
      keys("u")
      said = info()
      eq(said:find("frozen, up to date", 1, true) ~= nil, true, "K after u: " .. said)
      reset()
    end
    do
      -- Each edit, and what `K` says of the group after it.
      local cases = {
        {
          "a note of a member",
          function(o) o.violins:clips()[1]:set_notes({ { pitch = 70, start = 0, length = 1 } }) end,
          "stale: Strings changed since: clips",
        },
        { "a member's fader", function(o) o.violins.volume = -6 end, "stale: Strings changed since: mix" },
        {
          "a lane of a member",
          function(o) api.lane_add(o.violins.id, { target = "volume" }) end,
          "stale: Strings changed since: automation",
        },
        { "the tempo", function() api.tempo_set(0, 97) end, "stale: Strings changed since: tempo" },
        { "the group's own fader", function(o) o.strings.volume = -6 end, "up to date" },
        {
          "a lane of the group's own fader",
          function(o) api.lane_add(o.strings.id, { target = "volume" }) end,
          "up to date",
        },
      }
      for _, case in ipairs(cases) do
        start()
        local o = orchestra()
        paw.freeze.freeze(o.strings, { wait = true })
        case[2](o)
        paw.flush()
        eq(paw.freeze.describe(o.strings), "frozen, " .. case[3], case[1])
        eq(paw.freeze.describe(o.violins), "held in Strings, which is frozen, " .. case[3], case[1] .. ", of a member")
        reset()
      end
    end
    do
      start()
      local b = ballad()
      freeze_block_keys(":freeze<CR>", b.clip)
      local said = info()
      eq(said:find("frozen, up to date", 1, true) ~= nil, true, "K after :freeze: " .. said)
      paw.part(b.keys):clips()[1]:set_notes({ { pitch = 64, start = 0, length = 1 } })
      paw.flush()
      api.undo_checkpoint()
      said = info()
      eq(
        said:find("frozen, stale: Ballad changed since: clips", 1, true) ~= nil,
        true,
        "K after an edit inside: " .. said
      )
      eq(screen():find("stale: Ballad", 1, true) ~= nil, true, "the status line says so")
      keys(":freeze<CR>")
      T.until_(function() return paw.freeze_block.describe(b.clip) == "frozen, up to date" end, "the freeze made again")
      said = info()
      eq(said:find("frozen, up to date", 1, true) ~= nil, true, "K after :freeze again: " .. said)
      eq(screen():find("stale: Ballad", 1, true), nil, "the status line says nothing")
      reset()
    end
  end
)

test("two blocks at places with the same tempo use one bake file", function()
  start()
  local b = ballad()
  local same = api.clip_add(b.row, { nest = b.nest, start = 48 })
  api.tempo_set(64, 90)
  local slower = api.clip_add(b.row, { nest = b.nest, start = 64 })
  local dir = T.scratch .. "/frozen-blocks"
  os.execute("rm -rf '" .. dir .. "' && mkdir -p '" .. dir .. "'")
  paw.cmd("write", { dir .. "/song" })
  for _, place in ipairs({ { 33, b.clip }, { 49, same }, { 65, slower } }) do
    paw.cursor.set_beat(place[1])
    freeze_block_keys(":freeze<CR>", place[2])
  end
  local files = {}
  for _, entry in ipairs(api.read_dir(dir .. "/song/media")) do
    if entry.name:find("^Ballad") then files[#files + 1] = entry.name end
  end
  eq(#files, 2, "one file for the places with the same tempo, one for the other: " .. table.concat(files, " "))
  eq(frozen_file(same), frozen_file(b.clip), "the two blocks play one file")
  eq(frozen_file(slower) ~= frozen_file(b.clip), true, "the slower block has its own")
  reset()
end)

test("a block inside a subproject freezes where the window went in, renders as live, and goes stale", function()
  start()
  local b = ballad()
  -- Ballad plays only inside Album, at beats 64 and 96 of the song, 4 beats in.
  api.clip_remove(b.clip)
  local album = api.nest_add({ name = "Album", length = 32 })
  local inner_row = api.part_add({ name = "Ballad", nest = album })
  local inner = api.clip_add(inner_row, { nest = b.nest, start = 4 })
  local album_row = paw.add_part({ name = "Album" })
  api.clip_add(album_row.id, { nest = album, start = 64 })
  local way_in = api.clip_add(album_row.id, { nest = album, start = 96 })
  paw.flush()
  api.undo_checkpoint()
  local live = render()
  paw.cursor.set_part(album_row)
  paw.cursor.set_beat(97)
  keys("<CR>")
  eq(paw.scope.breadcrumb(), "Song › ⧉Album", "in Album through its second block")
  paw.cursor.set_part(paw.part(inner_row))
  paw.cursor.set_beat(5)
  freeze_block_keys(":freeze<CR>", inner)
  local frozen = api.freeze_state(nil, inner)
  eq(table.concat(frozen.path, " "), way_in .. " " .. inner, ":freeze renders it through that block")
  local said = info()
  eq(said:find("frozen, up to date", 1, true) ~= nil, true, "K after :freeze: " .. said)
  -- Muted inside, Ballad plays nothing: what sounds is the file, at each place.
  -- The mute is a part of the mix that the file was made from, so it makes
  -- the block stale; u takes it back before the edit below.
  api.part_set(b.keys, { mute = true })
  paw.flush()
  api.undo_checkpoint()
  local worst, peak = difference(live, render())
  eq(peak > 0.05, true, "it sounds")
  eq(worst < 1e-5, true, "the same sound at both places, frozen as live: " .. worst)
  keys("u")
  eq(paw.freeze_block.describe(inner), "frozen, up to date", "u: the mute undone, the file is current again")
  paw.part(b.keys):clips()[1]:set_notes({ { pitch = 64, start = 0, length = 1 } })
  paw.flush()
  api.undo_checkpoint()
  said = info()
  eq(said:find("frozen, stale: Ballad changed since: clips", 1, true) ~= nil, true, "K after an edit inside: " .. said)
  eq(screen():find("stale: Ballad", 1, true) ~= nil, true, "the status line says so")
  reset()
end)

test(
  ":freeze on a stem block freezes it; a stem that plays through its row's devices says to freeze the row",
  function()
    start()
    local b = ballad()
    local pad = api.part_add({ name = "Pad", nest = b.nest })
    api.clip_add(pad, { start = 0, length = 4, notes = { { pitch = 48, start = 0, length = 4 } } })
    paw.flush()
    api.undo_checkpoint()
    paw.cursor.set_part(paw.part(b.row))
    keys(":nest.outputs stems<CR>")
    local rows = {}
    for _, id in ipairs(api.part_list()) do
      rows[api.part_get(id, "name")] = id
    end
    paw.cursor.set_part(paw.part(rows.Keys))
    paw.cursor.set_beat(33)
    local block = api.clip_list(rows.Keys)[1].id
    freeze_block_keys(":freeze<CR>", block)
    eq(frozen_file(block) ~= nil, true, "the stem of Keys, with its own devices, is frozen")
    -- Pad has no devices: its notes play through the devices of its row.
    T.expect_error("^this block plays its notes through the devices of Pad: freeze Pad instead$")
    paw.cursor.set_part(paw.part(rows.Pad))
    keys(":freeze<CR>")
    eq(frozen_file(api.clip_list(rows.Pad)[1].id), nil, "the stem of Pad is not frozen")
    reset()
  end
)

-- Stems by group ---------------------------------------------------------------------------

test(":export stems shows a plan of one file per group, and they add up to the mix", function()
  start()
  orchestra()
  paw.flush()
  local mix = render({ master = false })
  local dir = T.scratch .. "/group-stems"
  local words = "stems " .. dir .. "/ channels=stereo wait=true bits=32 tail=1"
  keys(":export " .. words .. "<CR>")
  eq(paw.ui.float and paw.ui.float.name, "export.plan", "a plan first")
  local text = table.concat(paw.export.lines(paw.export.plan(words)), "\n")
  eq(
    text:find("Orchestra.wav", 1, true) ~= nil and text:find("Drums.wav", 1, true) ~= nil,
    true,
    "a file per group: " .. text
  )
  eq(text:find("Violins, Cellos, Horns", 1, true) ~= nil, true, "saying what each holds")
  keys("y")
  local a = { path = dir .. "/Orchestra.wav" }
  local b = { path = dir .. "/Drums.wav" }
  eq(io.open(a.path) ~= nil and io.open(b.path) ~= nil, true, "written")
  -- The stems summed are the mix (without the master's processing).
  local x, n = samples(a.path)
  local y = samples(b.path)
  local m, k = samples(mix.path)
  local worst = 0
  for i = 0, math.min(n, k) - 1 do
    worst = math.max(worst, math.abs(x[i] + y[i] - m[i]))
  end
  eq(worst < 1e-5, true, "they add up to the mix: " .. worst)
  -- Narrowed, the parts of the group.
  paw.scope.narrow("Orchestra")
  local function files(words)
    local list = {}
    for i, r in ipairs(paw.export.plan(words).renders) do
      list[i] = r.file:match("([^/]+)$")
    end
    return table.concat(list, " ")
  end
  eq(files("stems"), "Strings.wav Brass.wav", "in a scope: its groups")
  eq(files("parts"), "Violins.wav Cellos.wav Horns.wav", "per part")
  eq(files(""), "Orchestra.wav", "and the mix of the scope is the mix of its group")
  paw.scope.widen()
  reset()
end)
