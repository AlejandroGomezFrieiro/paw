-- Files from outside the window: dropped on it, or chosen in the desktop's
-- own dialog. What either means is decided here, for the window to pass on.
local T = ...
local test, eq = T.test, T.eq
local paw = require("paw")
local act = paw.frontend.act

--- A folder whose name has a space in it, made if it is not there.
local function some_where()
  local dir = T.scratch .. "/some where"
  os.execute("mkdir -p '" .. dir .. "'")
  return dir
end

--- A short sound file called `name` in the folder with a space.
local function sound(name)
  local s = {}
  for i = 1, 4800 do
    s[i] = 0.25
  end
  return T.write_wav(some_where() .. "/" .. name, s)
end

local function start() return T.start({ opts = { grid = 1 }, parts = { { name = "a" }, { name = "b" } } }) end

test(
  "sound files dropped on a lane go one after another on its part; below the parts or nowhere, on new parts",
  function()
    local cases = {
      { "on the second lane, snapped to the grid", { "kick.wav" }, 2, 3.4, "b 3", 2 },
      { "two on the first lane", { "one.wav", "two.wav" }, 1, 8, "a 8, a 8.2", 2 },
      { "two below the parts", { "one.wav", "two.wav" }, 3, 4, "one 4, two 4", 4 },
      { "with no place", { "three.wav" }, nil, nil, "three 0", 3 },
    }
    for _, case in ipairs(cases) do
      local what, names, lane, beat, want, parts = case[1], case[2], case[3], case[4], case[5], case[6]
      start()
      local paths = {}
      for i, name in ipairs(names) do
        paths[i] = sound(name)
      end
      local out = act.drop(paths, lane, beat)
      local got = {}
      for i, id in ipairs(out.clips) do
        local clip = paw.clip(id)
        got[i] = clip:part().name .. " " .. clip.start
      end
      eq(table.concat(got, ", "), want, what .. ": the part and the beat of each clip")
      eq(#paw.parts(), parts, what .. ": the parts")
    end
  end
)

test("a dropped project is handed back to be opened, and anything else is refused in words", function()
  start()
  local folder = T.scratch .. "/dropped/song"
  paw.project.save(folder)
  local out = act.drop({ folder .. ".json", sound("kick.wav") })
  eq(out.open, folder, "a .json beside a project folder opens the folder")
  eq(#out.clips, 0, "and the sound dropped with it waits")
  eq(#paw.parts(), 2, "nothing was added")
  out = act.drop({ "/x/notes.txt" })
  eq(out.refused, 1, "one refused")
  eq(paw.ui.message.text:find("notes.txt", 1, true) ~= nil, true, "the status line names it")
  eq(paw.ui.message.text:find("not a sound file, a MIDI file or a project", 1, true) ~= nil, true, "and says why")
  out = act.drop({ T.scratch .. "/nothing.json" })
  eq(out.open, nil, "a .json that is no project opens nothing")
  eq(paw.ui.message.text:find("could not open " .. T.scratch .. "/nothing.json", 1, true) ~= nil, true, "and says so")
end)

test(
  "the window is told the dialog option and where to start, and a file chosen in the dialog is imported or saved to as it is, spaces and all",
  function()
    start()
    eq(paw.frontend.dialog_info().native, true, "on by default")
    eq(paw.frontend.dialog_info().render[1], "flac", "with the endings a render can write")
    paw.opt.native_dialogs = false
    eq(paw.frontend.dialog_info().native, false, "and off when asked")
    paw.opt.native_dialogs = true
    eq(paw.frontend.dialog_info().dir, paw.files.here(), "starting in the folder for relative names")
    local path = sound("take one.wav")
    act.chosen("import", path)
    eq(#paw.parts(), 3, "a part for the sound file")
    eq(paw.parts()[paw.cursor.index()]:clips()[1].file, path, "playing that file, on the part the cursor went to")
    local project = T.scratch .. "/some where/my song"
    act.chosen("saveas", project)
    eq(#T.read_file(project .. "/project.toml") > 10, true, "saved as the folder of that name")
  end
)

test("a project chosen in the dialog opens through the leave question", function()
  start()
  local path = some_where() .. "/other"
  paw.project.save(path)
  paw.add_part({ name = "c" })
  paw.project.new()
  eq(#paw.parts(), 0, "an empty project")
  act.leave("go", "open:" .. path)
  eq(#paw.parts(), 2, "the project with a space in its path opened")
end)
