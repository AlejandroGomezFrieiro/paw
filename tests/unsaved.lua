-- Tests of what stands between a project with unsaved work and every way of
-- replacing it. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local api = paw.api

local function said() return paw.ui.messages()[#paw.ui.messages()].text end

--- A project that came from a MIDI file: it has notes, no file, and nothing
--- in its undo history, so it is not "modified". Its name is typed relative
--- to the scratch folder: the completion of a long path lists each folder
--- on the way, and the folders of the machine have no limit of size.
local function imported()
  fresh()
  T.after(function() paw.files.cd(false) end)
  paw.files.cd(T.scratch)
  local t = paw.add_part({ name = "Keys" })
  t:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1, velocity = 90 } } })
  local path = "unsaved.mid"
  paw.midifile.export(T.scratch .. "/" .. path)
  fresh()
  T.keys(":open " .. path .. "<CR>")
  eq(#paw.parts(), 1, "the file is open")
  eq(api.project_get().path, nil, "it has no file of its own")
  eq(api.project_get().modified, false, "and nothing to undo")
  return path
end

local function kept(why) eq(#paw.parts(), 1, why) end

test("a project opened from a MIDI file counts as unsaved work, and the window asks about it", function()
  imported()
  eq(paw.project.unsaved(), true, "no file, and something in it")
  eq(paw.frontend.closing().modified, true, "the window's question is asked")
  fresh()
  eq(paw.project.unsaved(), false, "an empty untitled project has nothing to lose")
end)

test("a new project with a part in it is unsaved work until it has a file", function()
  fresh()
  paw.add_part({ name = "Idea" })
  api.undo_checkpoint()
  eq(paw.project.unsaved(), true, "changed")
  T.keys(":new<CR>")
  eq(#paw.parts(), 1, "refused")
  T.keys(":new!<CR>")
  eq(#paw.parts(), 0, "forced")
end)

test(
  "each way to replace unsaved work is refused and says why, its ! form goes on, and saved work is replaced",
  function()
    local copy = T.scratch .. "/guard-copy.json"
    T.write_file(T.scratch .. "/broken.mid", "not a MIDI file")
    local function keys(text)
      return function() T.keys(text .. "<CR>") end
    end
    local ways = {
      {
        name = ":open",
        refuse = keys(":open broken.mid"),
        file = "broken.mid",
        force = function(path) T.keys(":open! " .. path .. "<CR>") end,
        parts = 1,
      },
      {
        name = ":edit",
        refuse = keys(":edit other.json"),
        file = "other.json",
        force = function(path) T.keys(":edit! " .. path .. "<CR>") end,
        parts = 1,
      },
      { name = ":new", refuse = keys(":new"), force = keys(":new!"), parts = 0 },
      { name = ":recent", refuse = keys(":recent") },
      { name = ":q", refuse = keys(":q") },
      {
        name = ":recover",
        refuse = function() paw.autosave.recover(copy) end,
        file = "guard-copy.json",
        force = function() paw.autosave.recover(copy, { force = true }) end,
        parts = 1,
      },
      {
        name = "the file picker",
        quiet = true,
        refuse = function() paw.pick.sources:get("files").on_choose({ kind = "project", path = copy }) end,
        file = "guard-copy.json",
      },
    }
    local io_open, opened = io.open, {}
    T.after(function() rawset(io, "open", io_open) end)
    for _, way in ipairs(ways) do
      local path = imported()
      api.project_backup(copy, {})
      local before = paw.ui.messages()[#paw.ui.messages()]
      rawset(io, "open", function(name, mode)
        opened[#opened + 1] = name
        return io_open(name, mode)
      end)
      way.refuse(path)
      rawset(io, "open", io_open)
      for _, name in ipairs(opened) do
        eq(way.file ~= nil and name:sub(-#way.file) == way.file, false, way.name .. " reads nothing of " .. name)
      end
      opened = {}
      kept(way.name .. " leaves the work in place")
      if not way.quiet then
        eq(
          paw.ui.messages()[#paw.ui.messages()] ~= before and said():find("unsaved work", 1, true) ~= nil,
          true,
          way.name .. " says why: " .. said()
        )
      end
      if way.force then
        way.force(path)
        eq(#paw.parts(), way.parts, way.name .. "! goes on")
        eq(paw.project.discarding(), false, way.name .. "!: the ! is over when it is done")
      end
    end
    imported()
    paw.project.save(T.scratch .. "/guard-saved.json")
    eq(paw.project.unsaved(), false, "saved")
    T.keys(":new<CR>")
    eq(#paw.parts(), 0, "a saved project is replaced without asking")
  end
)
