-- What an extension keeps at a time of a clip (`times` of
-- `paw.meta.define`) goes with the notes through each edit of the clip,
-- also when the extension is not loaded. Loaded by tests/suite.lua with its
-- helpers.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

local TIMES = {
  signs = { at = "at", to = "to", holds = { items = { kind = { "level" } }, by = "staff" } },
}

--- A p that holds, a slur over the middle, a word near the end, and a
--- value with no time, which each piece of the clip keeps.
local function signs()
  return {
    signs = {
      { kind = "level", at = 1, value = "p" },
      { kind = "slur", at = 6, to = 10 },
      { kind = "word", at = 13, value = "dolce" },
    },
    color = "red",
  }
end

--- A clip of 16 beats with a note on each and the signs, in a part, the
--- cursor at beat 8.
local function song(unloaded)
  T.after(function() paw.meta.keys:remove("clip_times") end)
  paw.meta.define("clip_times", { title = "Signs", times = TIMES })
  local notes = {}
  for beat = 0, 15 do
    notes[#notes + 1] = { pitch = 60, start = beat, length = 1 }
  end
  local parts = T.start({
    opts = { ripple = "off" },
    parts = {
      {
        name = "A",
        clips = { { name = "a", start = 0, length = 16, notes = notes, meta = { clip_times = signs() } } },
      },
    },
    cursor = { part = 1, beat = 8 },
    checkpoint = true,
  })
  if unloaded then paw.meta.keys:remove("clip_times") end
  return parts[1]
end

local function sign_text(s)
  return string.format("%s@%g%s", s.value or s.kind, s.at, s.to and string.format("-%g", s.to) or "")
end

--- Clips with their signs, in timeline order.
local function clips_text(clips)
  local out = {}
  for _, c in ipairs(clips) do
    local own = c.meta and c.meta.clip_times or {}
    local words = { string.format("%g+%g%s:", c.start, c.length, own.color and " " .. own.color or "") }
    for _, s in ipairs(own.signs or {}) do
      words[#words + 1] = sign_text(s)
    end
    out[#out + 1] = table.concat(words, " ")
  end
  return table.concat(out, " | ")
end

local function layout(part) return clips_text(api.clip_list(part.id)) end

local function trim(edge, by, slip)
  return function(part) paw.frontend.act.trim_clips(part:clips()[1].id, edge, by, true, slip) end
end

local WHOLE = "0+16 red: p@1 slur@6-10 dolce@13"
local EDITS = {
  { "S", "S", "0+8 red: p@1 slur@6-10 | 8+8 red: p@-7 slur@-2-2 dolce@5" },
  { "S and J", "S0J", WHOLE },
  { "a drag of the start", trim("start", 8), "8+8 red: p@-7 slur@-2-2 dolce@5" },
  {
    "a drag of the start and back",
    function(part)
      trim("start", 8)(part)
      trim("start", -8)(part)
    end,
    WHOLE,
  },
  { "a drag of the end", trim("end", -8), "0+8 red: p@1 slur@6-10 dolce@13" },
  { "a slip", trim("start", 2, true), "0+16 red: p@3 slur@8-12 dolce@15" },
  {
    "a comp of two takes",
    function(part)
      paw.takes.new(part:clips()[1].id)
      paw.takes.comp(part.id, 1, 0, 8)
    end,
    "0+8 red: p@1 slur@6-10 | 8+8 red: p@-7 slur@-2-2 dolce@5",
  },
  {
    "a comp that is one take again",
    function(part)
      paw.takes.new(part:clips()[1].id)
      paw.takes.comp(part.id, 1, 0, 8)
      paw.takes.comp(part.id, 2, 0, 8)
    end,
    WHOLE,
  },
  { ":3,4m!", ":3,4m! 1<CR>", "0+8 red: p@-7 slur@-2-2 dolce@5 | 8+8 red: p@1 slur@6-10" },
  { ":3d!", ":3d!<CR>", "0+8 red: p@1 slur@6-10 | 8+4 red: p@-11 dolce@1" },
  { ":3co!", ":3co! 4<CR>", "0+12 red: p@1 slur@6-10 | 12+4 red: p@-7 slur@-2-2 | 16+4 red: p@-11 dolce@1" },
  {
    "paw.time.rearrange",
    function() paw.time.rearrange({ from = 0, to = 16, pieces = { { from = 8, to = 16 }, { from = 0, to = 8 } } }) end,
    "0+8 red: p@-7 slur@-2-2 dolce@5 | 8+8 red: p@1 slur@6-10",
  },
}

for _, loaded in ipairs({ true, false }) do
  for _, row in ipairs(EDITS) do
    test(row[1] .. " moves the signs of a clip in one undo step" .. (loaded and "" or ", with no extension"), function()
      local part = song(not loaded)
      if type(row[2]) == "string" then
        keys(row[2])
      else
        row[2](part)
        api.undo_checkpoint()
      end
      eq(layout(part), row[3], "the clips and their signs")
      paw.undo()
      eq(layout(part), WHOLE, "after u")
    end)
  end
end

test("a paw that never had the extension moves the signs of the clips of a saved project", function()
  song()
  local path = T.scratch .. "/clip-times"
  keys(":w " .. path .. "<CR>")
  local script = T.scratch .. "/clip-times.lua"
  T.write_file(
    script,
    string.format(
      [[
        paw.keymap.feed(":e! %s<CR>")
        paw.flush()
        paw.cursor.set_beat(8)
        paw.keymap.feed("S")
        for _, clip in ipairs(paw.api.clip_list(paw.parts()[1].id)) do
          print("SIGNS " .. paw.json.encode({ clip }))
        end
      ]],
      path
    )
  )
  local bin = assert(os.getenv("PAW_TEST_BIN"), "tests/tools/env.sh sets PAW_TEST_BIN") .. "/paw"
  local other =
    io.popen("'" .. bin .. "' --clean --no-plugins --no-listen --audio null -l '" .. script .. "' 2>/dev/null")
  local clips = {}
  for line in other:read("*a"):gmatch("SIGNS ([^\n]+)") do
    clips[#clips + 1] = paw.json.decode(line)[1]
  end
  other:close()
  eq(clips_text(clips), EDITS[1][3], "the clips and their signs")
end)

test("a trim of a linked clip moves the signs of each clip of the link, as it moves their notes", function()
  local part = song()
  keys("<Space>cl")
  trim("start", 2)(part)
  eq(
    layout(part),
    "2+14 red: p@-1 slur@4-8 dolce@11 | 16+16 red: p@-1 slur@4-8 dolce@11",
    "the signs stay on their notes"
  )
end)

test("the signs of a clip go with its bars into a subproject", function()
  local part = song()
  paw.regions.add(4, 8, "Mid")
  keys("znar<Space>zw")
  local _, inner = next(paw.nest.list())
  eq(
    layout(part) .. " and " .. layout({ id = inner.parts[1] }),
    "0+4 red: p@1 | 4+8: | 12+4 red: p@-11 dolce@1 and 0+8 red: p@-3 slur@2-6",
    "the bars before, those of the subproject and those after"
  )
  keys("<Space>zp")
  local out = {}
  for i, p in ipairs(paw.parts()) do
    out[i] = layout(p)
  end
  eq(table.concat(out, " and "), "0+4 red: p@1 | 4+8 red: p@-3 slur@2-6 | 12+4 red: p@-11 dolce@1", "the song")
end)

test("a key that declares no times stays with the first piece of a cut", function()
  local part = song()
  api.clip_set(part:clips()[1].id, "meta", { plain = { at = 1 } })
  keys("S")
  local list = api.clip_list(part.id)
  eq(list[1].meta, { plain = { at = 1 } }, "the first piece")
  eq(next(list[2].meta or {}), nil, "the second piece")
end)
