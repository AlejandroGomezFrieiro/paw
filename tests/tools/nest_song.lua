--- Songs with subprojects one inside the other, for the tests of the time
--- in a subproject: `dofile("tests/tools/nest_song.lua")(T)` gives `song`,
--- which makes one from a case, and `cases`, whose `at` is one moment as a
--- beat of the song and of each subproject on the way in.

return function(T)
  local api = paw.api

  --- A tempo of its own from the points `{ beat, bpm }`, or nil to follow
  --- the tempo of the song.
  local function own(points)
    if not points then return nil end
    local list = {}
    for i, p in ipairs(points) do
      list[i] = { beat = p[1], bpm = p[2], ramp = p.ramp or false }
    end
    return { mode = "own", points = list }
  end

  --- A song at 120 bpm, with the tempo points `case.song`, and subprojects
  --- one inside the other, each with one part. `case.nests` gives them from
  --- the outside: `{ start = beat of the block, offset = beat of the
  --- subproject there, tempo = points }`. The cursor is on the row of the
  --- block in the song. Gives the
  --- blocks and the part of the innermost subproject.
  local function song(case)
    T.start({ engine = case.engine, setup = T.restore_layout })
    for _, p in ipairs(case.song or {}) do
      paw.tempo.set(p[1], p[2], { ramp = p.ramp })
    end
    local row = paw.add_part({ name = "Row" }).id
    local blocks = {}
    for i, n in ipairs(case.nests) do
      local nest = api.nest_add({ name = "Sub " .. i, length = 32, tempo = own(n.tempo) })
      blocks[i] = api.clip_add(row, { nest = nest, start = n.start, offset = n.offset })
      api.clip_set(blocks[i], "length", 64)
      row = api.part_add({ name = "Inner " .. i, nest = nest })
    end
    paw.flush()
    paw.cursor.set_part(api.clip_get(blocks[1]).part)
    return blocks, row
  end

  local cases = {
    { name = "its own tempo", nests = { { start = 16, tempo = { { 0, 60 } } } }, at = { 32, 8 } },
    {
      name = "a tempo change inside",
      nests = { { start = 16, tempo = { { 0, 60 }, { 8, 240 } } } },
      at = { 34, 12 },
    },
    {
      name = "a tempo change of the song over the block",
      song = { { 24, 60 } },
      nests = { { start = 16, tempo = { { 0, 60 } } } },
      at = { 28, 8 },
    },
    { name = "a block from beat 4 on", nests = { { start = 16, offset = 4, tempo = { { 0, 60 } } } }, at = { 24, 8 } },
    { name = "the song's tempo", song = { { 24, 60 } }, nests = { { start = 16, offset = 4 } }, at = { 28, 16 } },
    {
      name = "one that follows, inside one with its own tempo",
      nests = { { start = 16, tempo = { { 0, 60 } } }, { start = 4 } },
      at = { 28, 6, 2 },
    },
    {
      name = "one with its own tempo, inside one that follows",
      nests = { { start = 16 }, { start = 4, tempo = { { 0, 60 } } } },
      at = { 24, 8, 2 },
    },
    {
      name = "a tempo of its own in each",
      nests = { { start = 16, tempo = { { 0, 60 } } }, { start = 4, tempo = { { 0, 30 } } } },
      at = { 32, 8, 2 },
    },
  }

  return { song = song, cases = cases }
end
