-- Tests of what the extensions' review turned up in notation: a clip undone
-- out of existence under the view, entry at the top of the MIDI range.
-- Loaded by tests/suite.lua.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local paw = require("paw")
local api = paw.api

--- A part with a clip open as notation.
local function song(notes, length)
  fresh()
  local view = T.extension("notation", "notation.model")
  local part = paw.add_part({ name = "Lead" })
  local clip = part:add_clip({ start = 0, length = length or 8, name = "tune", notes = notes or {} })
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  view.value, view.dots, view.voice, view.triplets, view.tuplet = 1, 0, 1, false, nil
  api.undo_checkpoint()
  return view, clip, part
end

--- The errors shown since `from` (a `T.message_mark()`).
local function errors(from)
  local out = {}
  for _, m in ipairs(T.messages_since(from)) do
    if m.level == "error" then out[#out + 1] = m.text:match("[^\n]*") end
  end
  return out
end

local LEAVE = { ZZ = true, ["<localleader>n"] = true, zS = true }

test("notation: every key of the view says the clip is gone when an undo took it, and a redo brings it back", function()
  fresh()
  local view = T.extension("notation", "notation.model")
  api.undo_checkpoint()
  local part = paw.add_part({ name = "Lead" })
  local clip = part:add_clip({ start = 0, length = 4, notes = { T.note(60, 0, 1), T.note(64, 1, 1) } })
  paw.flush()
  api.undo_checkpoint()
  paw.ui.focus("notation")
  paw.keymap.set_mode("n")
  view:edit(clip)
  paw.undo()
  eq(view:clip(), nil, "the clip is gone")
  local screen = table.concat(api.ui_snapshot(120, 30), "\n")
  eq(screen:find("gone: undone or deleted", 1, true) ~= nil, true, "the view says so")
  local from, tried = T.message_mark(), 0
  for _, m in ipairs(paw.keymap.list("n", "notation")) do
    if m.scope == "notation" and not LEAVE[m.lhs] then
      paw.ui.focus("notation")
      paw.keymap.set_mode("n")
      paw.keymap.feed(m.lhs .. "<Esc>")
      tried = tried + 1
    end
  end
  eq(tried > 100, true, "every key of the view was tried: " .. tried)
  eq(table.concat(errors(from), "; "), "", "no key raised an error")
  T.keys("G")
  eq(paw.ui.message.text:find("gone (undone or deleted)", 1, true) ~= nil, true, "G says the clip is gone")
  paw.redo()
  eq(view:clip() and view:clip().id, clip.id, "a redo shows it again")
  paw.ui.focus("arrange")
end)

test(
  "notation: on a long song the title does not read the song's key on every key, but once the edits pause",
  function()
    local notes = {}
    for i = 1, 3000 do
      notes[i] = T.note(57 + i % 12, (i - 1) * 0.25, 0.25)
    end
    local view, clip = song(notes, 750)
    paw.ui.focus("notation")
    api.ui_snapshot(120, 30)
    clip:add_note(T.note(60, 0.125, 0.125))
    api.undo_checkpoint()
    api.ui_snapshot(120, 30)
    eq(paw.harmony.fresh(), false, "a draw after an edit leaves the reading for later")
    T.advance_until(function() return paw.harmony.fresh() end, "the key to be read once the edits pause", 5000)
    eq(view:clip().id, clip.id, "")
    paw.ui.focus("arrange")
  end
)

test("notation: a page of a few tall systems keeps them close, not spread over the page", function()
  T.extension("notation", "notation.model")
  local E = require("notation.engrave")
  local systems = {}
  for i = 1, 3 do
    systems[i] = { height = 400, rel = { 0, 200 } }
  end
  local pg = { height = 1200, gap = 20, margin = 50, header = 0 }
  local pages = E.paginate(
    systems,
    pg,
    0,
    function(sys, y) sys.y = y end,
    { space = 10, row = 1, look = require("notation.style").defaults }
  )
  eq(#pages, 2, "two systems on the first page, the third on the next")
  local gap = systems[2].y - (systems[1].y + systems[1].height)
  eq({ gap, systems[1].rel[2], systems[3].rel[2] }, { 120, 240, 200 }, "a little room is added, none on the last page")
end)

test("notation: one bar is not alone on the last page, the system before it goes there too", function()
  T.extension("notation", "notation.model")
  local function pages_of(bars, height)
    local systems = {}
    for i, count in ipairs(bars) do
      systems[i] = { height = height, rel = { 0, 200 }, measures = {} }
      for k = 1, count do
        systems[i].measures[k] = {}
      end
    end
    local pages = require("notation.engrave").paginate(
      systems,
      { height = 1600, gap = 20, margin = 50, header = 0 },
      0,
      function(sys, y) sys.y = y end,
      { space = 10, row = 1, look = require("notation.style").defaults }
    )
    local out = {}
    for i, sheet in ipairs(pages) do
      out[i] = #sheet.systems
    end
    local last = pages[#pages].systems
    return table.concat(out, " "), #last > 1 and last[2].y - last[1].y >= height
  end
  eq({ pages_of({ 2, 2, 2, 1 }, 400) }, { "2 2", true }, "the last bar has a system over it")
  eq((pages_of({ 2, 2, 2, 2 }, 400)), "3 1", "two bars stay")
  eq((pages_of({ 2, 1 }, 1400)), "1 1", "a page is not left empty")
end)

test("notation: the key bar names + and - for sharp and flat, as the manual does", function()
  song({ T.note(60, 0, 1) }, 4)
  paw.ui.focus("notation")
  paw.keymap.set_mode("n")
  local words = {}
  for _, e in ipairs(paw.ui.keybar.entries()) do
    words[#words + 1] = e[1] .. " " .. e[2]
  end
  local line = table.concat(words, " · ")
  eq(line:find("+ sharp", 1, true) ~= nil and line:find("- flat", 1, true) ~= nil, true, "the key bar: " .. line)
  paw.keymap.feed("+")
  eq(paw.ui.views:get("notation"):clip():notes()[1].pitch, 61, "and + sharpens")
  paw.ui.focus("arrange")
end)

test("notation: entering and moving notes at the top of the MIDI range stops at G9 and raises no error", function()
  local view, clip = song({}, 4)
  paw.ui.focus("notation")
  local from = T.message_mark()
  view:set(72, 0)
  T.keys("ieabgab<Esc>")
  T.keys("0kkkkk<C-a><C-a>")
  T.keys("0vwKK<Esc>")
  T.keys("0i=16=8=4=2<Esc>")
  T.keys("0>>")
  eq(table.concat(errors(from), "; "), "", "no error")
  for _, n in ipairs(clip:notes()) do
    eq(n.pitch <= 127, true, "every pitch within MIDI: " .. n.pitch)
  end
  eq(#clip:notes() > 0, true, "the notes that fit were entered")
  paw.ui.focus("arrange")
end)
