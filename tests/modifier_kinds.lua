local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

--- The init.tl of an extension in Teal that defines the kind `octaver`:
--- each note goes `octaves` octaves up.
local OCTAVER = [[
local spec: paw.contracts.ModifierKind = {
  title = "Octaver",
  main = "octaves",
  schema = { octaves = { type = "integer", minimum = 1, maximum = 3, default = 1 } },
  run = function(notes: paw.contracts.ModifierNotes, params: paw.contracts.ModifierValues): paw.contracts.ModifierNotes
    for i, pitch in ipairs(notes.pitch) do
      notes.pitch[i] = pitch + 12 * (params.octaves as integer)
    end
    return notes
  end,
  short = function(params: paw.contracts.ModifierValues): string return "8va" .. tostring(params.octaves) end,
  describe = function(params: paw.contracts.ModifierValues): string return "octaver " .. tostring(params.octaves) .. " up" end,
}
paw.kinds.define("modifier", "octaver", spec)
]]

--- Write the extension `name` with the source `init` in `file` under the
--- scratch folder, load it, and unload it after the test. Gives the path
--- of the file.
local function extension(name, init, file)
  local dir = T.scratch .. "/modifier-kinds/" .. name
  os.execute("mkdir -p '" .. dir .. "'")
  local path = dir .. "/" .. (file or "init.lua")
  T.write_file(path, init)
  T.after(function() paw.ext.unload(name) end)
  eq(paw.ext.load(dir).ok, true, "the extension " .. name .. " loads")
  return path
end

--- A part `T` with a clip `riff` (C4 D4 E4), the cursor on it in the
--- arrange view. Gives the part and the clip.
local function riff()
  T.start()
  paw.ui.focus("arrange")
  local t = paw.add_part({ name = "T" })
  t:add_device("synth", { attack = 0.001, release = 0.01 })
  local notes = {}
  for i, pitch in ipairs({ 60, 62, 64 }) do
    notes[i] = { pitch = pitch, start = i - 1, length = 1, velocity = 100 }
  end
  local clip = t:add_clip({ name = "riff", start = 0, length = 4, notes = notes })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  api.undo_checkpoint()
  return t, clip
end

--- The pitches of a clip's stored notes, as `60 62 64`.
local function pitches(clip)
  local out = {}
  for i, n in ipairs(api.clip_notes(clip.id)) do
    out[i] = n.pitch
  end
  return table.concat(out, " ")
end

test("an entry of a kind of an extension runs at the end of the turn, and :clip.render writes its result", function()
  local file = extension("octaves", OCTAVER, "init.tl")
  eq(#paw.lang.check({ file }), 0, "the extension in Teal has no type errors")
  local _, clip = riff()
  keys(":clip.stack add octaver 2<CR>")
  T.settle()
  eq(api.modifier_jobs(), { waiting = 0, stale = 0 }, "the job ran")
  eq(paw.modifiers.label(clip:get().modifiers), "8va2", "the label is the kind's own words")
  eq(paw.modifiers.describe(clip:get().modifiers[1]), "octaver 2 up", "and so is its description")
  local listed
  for _, info in ipairs(paw.kinds.list("modifier")) do
    if info.name == "octaver" then listed = info.owner .. " " .. info.main end
  end
  eq(listed, "octaves octaves", "the kernel lists the kind with its owner and main value")
  T.near(T.frequency(T.render({ bits = 16, tail = 0 }), 0.05, 0.45), 1046.5, 15, "a render plays C6, the result")
  keys(":clip.render<CR>")
  eq(pitches(clip), "84 86 88", "the render writes the result of the extension")
  keys("u")
  eq(pitches(clip), "60 62 64", "one u")
end)

test("a kind of paw is not defined again, and a kind with no run is refused", function()
  T.fails(function()
    paw.kinds.define("modifier", "transpose", { run = function(n) return n end })
  end, "`transpose` is a built%-in kind of modifier", "a built-in kind")
  T.fails(function() paw.kinds.define("modifier", "nothing", {}) end, "give `run`", "no run")
end)

test("the jobs of a turn share paw.opt.modifier_limit: a job that does not fit runs in the next turn", function()
  paw.opt.modifier_limit = 20
  extension(
    "slow",
    [[
paw.kinds.define("modifier", "slow.spin", { run = function(notes) while true do end end })
paw.kinds.define("modifier", "slow.mark", { run = function(notes)
  slow_marks = (slow_marks or 0) + 1
  return notes
end })
]]
  )
  T.after(function() rawset(_G, "slow_marks", nil) end)
  local t = riff()
  local second = t:add_clip({ name = "next", start = 8, length = 4, notes = { { pitch = 67, start = 0, length = 1 } } })
  api.clip_set(api.clip_list(t.id)[1].id, { modifiers = { { kind = "slow.spin" } } })
  api.clip_set(second.id, { modifiers = { { kind = "slow.mark" } } })
  api.step()
  eq(api.modifier_jobs(), { waiting = 1, stale = 1 }, "the spin took the time of the turn, and the mark waits")
  eq(rawget(_G, "slow_marks"), nil, "the mark did not run")
  T.settle()
  eq({ api.modifier_jobs().waiting, rawget(_G, "slow_marks") }, { 0, 1 }, "the next turn runs it")
end)

test("a stack keeps its kind of an extension that unloads, and the project saves the same bytes", function()
  extension("octaves", OCTAVER, "init.tl")
  local t, clip = riff()
  keys(":clip.stack add octaver<CR>")
  T.settle()
  local song = T.scratch .. "/modifier-kinds/song"
  keys(":w " .. song .. "<CR>")
  local file = song .. "/parts/" .. t.name .. "/lanes/Notes/takes/1/take.json"
  local before = T.read_file(file)
  eq(before:find("octaver", 1, true) ~= nil, true, "the file holds the entry")
  keys(":ext.unload octaves<CR>")
  eq(paw.modifiers.label(clip:get().modifiers), "?", "the entry waits for its extension")
  T.near(T.frequency(T.render({ bits = 16, tail = 0 }), 0.05, 0.45), 261.6, 5, "the notes pass through it: C4")
  T.expect_error("`octaver` waits: no extension that is loaded defines it")
  keys(":clip.render<CR>")
  api.project_load(song)
  paw.flush()
  keys(":w<CR>")
  eq(T.read_file(file), before, "the project loads and saves the same bytes without the extension")
end)
