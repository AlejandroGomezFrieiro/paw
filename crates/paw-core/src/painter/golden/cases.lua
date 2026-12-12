--- The cases of the golden screens of the arrange view that the painter of
--- the kernel draws (painter/golden_tests.rs): one case for each row of the
--- matrix of edge cases of the row map. Each case makes its song in a new
--- kernel with the runtime, and gives the size of its frame. The test draws
--- the frame and compares it with `<name>.txt` in this folder.
local api = paw.api

--- Three parts with clips of notes and the arrange view alone, at 3
--- lines a part and 2 columns a beat. Gives the parts by name.
local function song()
  paw.cmd("view.only")
  paw.opt.part_height, paw.opt.zoom = 3, 2
  local parts = {}
  local notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 67, start = 1.5, length = 0.5 } }
  for i, name in ipairs({ "Keys", "Bass", "Pad" }) do
    parts[name] = paw.add_part({ name = name })
    api.clip_add(parts[name].id, { name = name:lower(), start = 2 * i - 2, length = 6, notes = notes })
  end
  paw.cursor.set_part(parts.Keys)
  paw.cursor.set_beat(1)
  return parts
end

--- The song of `song`, and a subproject Bridge that the part Row plays
--- in two blocks: from beat 4 for 8 beats, then from beat 16 for 6 beats
--- from beat 2 of Bridge. Bridge holds Piano and Bass, with notes.
local function nest_song()
  local parts = song()
  local notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 67, start = 2, length = 1 } }
  parts.Row = api.part_add({ name = "Row" })
  parts.nest = api.nest_add({ name = "Bridge", length = 16 })
  parts.Piano = api.part_add({ name = "Piano", nest = parts.nest })
  parts.Low = api.part_add({ name = "Low", nest = parts.nest })
  api.clip_add(parts.Piano, { name = "chords", start = 0, length = 4, notes = notes })
  api.clip_add(parts.Low, { name = "root", start = 2, length = 6, notes = { { pitch = 36, start = 1, length = 3 } } })
  api.clip_add(parts.Row, { name = "Bridge", nest = parts.nest, start = 4, length = 8 })
  api.clip_add(parts.Row, { name = "Bridge", nest = parts.nest, start = 16, length = 6, offset = 2 })
  paw.flush()
  return parts
end

--- Open the subproject that the part Row plays in place, under its row.
local function open_in_place(parts)
  paw.cursor.set_part(api.part_get(parts.Row))
  paw.keymap.feed("za")
end

return {
  {
    name = "plain",
    width = 72,
    height = 18,
    setup = function() song() end,
  },
  {
    name = "two_seats",
    width = 72,
    height = 18,
    setup = function()
      local parts = song()
      paw.groups.make({ parts.Bass, parts.Pad }, "Rhythm")
      paw._kernel.seat_open(1, "terminal")
      paw._kernel.seat(1)
      paw.cursor.set_part(paw.part("Rhythm"))
      paw.keymap.feed("za")
      paw._kernel.seat(0)
    end,
  },
  {
    name = "folded_group",
    width = 72,
    height = 18,
    setup = function()
      local parts = song()
      local group = paw.groups.make({ parts.Bass, parts.Pad }, "Rhythm")
      paw.groups.fold(group, true)
    end,
  },
  {
    name = "time_fold",
    width = 72,
    height = 18,
    setup = function()
      song()
      paw.folds.make({ kind = "range", from = 4, to = 10, name = "Verse" })
    end,
  },
  {
    name = "block_fold",
    width = 72,
    height = 18,
    setup = function()
      local parts = song()
      paw.folds.make({ kind = "range", from = 2, to = 12, parts = { parts.Bass.id, parts.Pad.id }, name = "Groove" })
    end,
  },
  {
    name = "in_place",
    width = 80,
    height = 22,
    setup = function()
      local parts = nest_song()
      open_in_place(parts)
      paw.cursor.set_part(api.part_get(parts.Piano))
      paw.cursor.set_beat(17)
    end,
  },
  {
    name = "in_place_own_tempo",
    width = 80,
    height = 22,
    setup = function()
      local parts = nest_song()
      api.nest_set(parts.nest, {
        tempo = { mode = "own", points = { { beat = 0, bpm = 90 } } },
        meter = { mode = "own", changes = { { beat = 0, num = 5, den = 4 } } },
      })
      open_in_place(parts)
    end,
  },
  {
    name = "in_place_gap",
    width = 80,
    height = 22,
    setup = function()
      local parts = nest_song()
      open_in_place(parts)
      paw.cursor.set_part(api.part_get(parts.Low))
      paw.cursor.set_beat(13)
    end,
  },
  {
    name = "master",
    width = 72,
    height = 18,
    setup = function()
      song()
      paw.keymap.feed("G")
      paw.keymap.feed("j")
    end,
  },
  {
    name = "vca",
    width = 80,
    height = 18,
    setup = function()
      local parts = song()
      paw.vca.make({ parts.Keys, parts.Pad }, "Faders")
    end,
  },
  {
    name = "two_windows",
    width = 72,
    height = 24,
    setup = function()
      local parts = song()
      paw.groups.make({ parts.Bass, parts.Pad }, "Rhythm")
      paw.cmd("split")
      paw.cursor.set_part(paw.part("Rhythm"))
      paw.keymap.feed("za")
    end,
  },
  {
    name = "extension_head",
    width = 72,
    height = 18,
    setup = function()
      local parts = song()
      paw.heads.define("goldenhead", {
        title = "Golden head",
        render = function(ctx) ctx:text(1, 0, ctx.width - 2, "own head", "PartInfo") end,
      })
      paw.kinds.define("part", "goldenkind", { title = "Golden part", letter = "G", head = "goldenhead" })
      paw.part_kinds.set(parts.Pad, "goldenkind")
    end,
  },
  {
    name = "scope_range",
    width = 72,
    height = 18,
    setup = function()
      song()
      paw.scope.enter({ kind = "range", parts = api.part_list(), from = 2, to = 8, name = "Verse" })
    end,
  },
  {
    name = "scope_group",
    width = 72,
    height = 18,
    setup = function()
      local parts = song()
      paw.groups.make({ parts.Bass, parts.Pad }, "Rhythm")
      paw.cursor.set_part(parts.Bass)
      paw.keymap.feed("znag")
    end,
  },
  {
    name = "scope_nest",
    width = 80,
    height = 18,
    setup = function()
      local parts = nest_song()
      paw.cursor.set_part(api.part_get(parts.Row))
      paw.cursor.set_beat(5)
      paw.keymap.feed("znn")
    end,
  },
  {
    name = "lane_and_take_rows",
    width = 80,
    height = 24,
    setup = function()
      local parts = song()
      local first = api.clip_list(parts.Keys.id)[1]
      api.clip_takes_set(first.id, {
        active = 2,
        list = {
          { name = "early", content = { kind = "midi", notes = { { pitch = 48, start = 2, length = 2 } } } },
          { name = "late" },
        },
      })
      api.lane_add(parts.Keys.id, { target = "volume", points = { { 0, -6 }, { 4, 0 }, { 8, -40 } } })
      paw.lanes.open(parts.Keys, true)
      paw.takes.show_lanes(parts.Keys, true)
      paw.keymap.feed("j")
    end,
  },
}
