-- The how-to guide docs/how-to/arrange-your-screen.md, driven with the keys
-- and commands that it gives. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local api = paw.api
local L = paw.layout

local W, H = 160, 48

local keys = T.keys

local function windows()
  local out = {}
  for _, r in ipairs(paw.ui.arrange(W, H)) do
    if r.win then out[#out + 1] = r.name end
  end
  return table.concat(out, " ")
end

--- Each row: type `row[1]` (keys, or a list of keys and functions run in
--- order), and compare `windows()` with `row[2]`.
local function walk(rows)
  for _, row in ipairs(rows) do
    for _, step in ipairs(type(row[1]) == "table" and row[1] or { row[1] }) do
      if type(step) == "function" then
        step()
      else
        keys(step)
      end
    end
    eq(windows(), row[2], row[3])
  end
end

test("guide: arrange your screen: windows, tabs and layouts", function()
  fresh()
  local initial = L.capture()
  local size = api.ui_size
  api.ui_size = function() return W, H end
  T.after(function()
    api.ui_size = size
    paw.ui.start_layout = nil
    L.restore(initial)
    paw.ui.focus("arrange")
  end)
  if not paw.ext.loaded.notation then
    paw.ext.load("extensions/notation")
    T.after(function() paw.ext.unload("notation", { force = true }) end)
  end
  local t = paw.add_part({ name = "Piano" })
  local riff = t:add_clip({ start = 0, length = 4, name = "riff", notes = { { pitch = 60, start = 0, length = 1 } } })
  local hook = t:add_clip({ start = 4, length = 4, name = "hook", notes = { { pitch = 67, start = 0, length = 1 } } })
  -- Show a view in a window.
  keys(":only<CR>")
  keys(":e mixer<CR>")
  eq(windows(), "mixer", ":e mixer")
  keys(":e roll://riff<CR>")
  eq(windows() .. " " .. paw.ui.views:get("pianoroll").clip_id, "pianoroll " .. riff.id, ":e roll://riff")
  keys(":e roll://" .. hook.id .. "<CR>")
  eq(paw.ui.views:get("pianoroll").clip_id, hook.id, "a number names a clip")
  keys(":e notation://riff<CR>")
  eq(windows(), "notation", ":e notation://riff")
  walk({
    { "<C-^>", "pianoroll", "Ctrl-^ returns to the view before" },
    { { ":e roll://riff<CR>", ":vs roll://hook<CR>" }, "pianoroll pianoroll", ":vs roll://hook" },
    { ":sp mixer<CR>", "pianoroll pianoroll mixer", ":sp mixer below" },
  })
  keys("<C-w>c")
  keys("<C-w>h")
  eq(paw.ui.views:get("pianoroll").clip_id, riff.id, "Ctrl-w h: the left window, with its own clip")
  walk({
    { "<C-w>v", "pianoroll pianoroll pianoroll", "Ctrl-w v shows the same view again" },
    { "<C-w>|", "pianoroll", "Ctrl-w | for some time" },
    { "<C-w>|", "pianoroll pianoroll pianoroll", "and back" },
    { "<C-w>o", "pianoroll", "Ctrl-w o" },
    { "<C-w>c", "pianoroll", "the last window does not close" },
  })
  -- The devices of two parts.
  local bass = paw.add_part({ name = "Bass" })
  bass:add_device("gain")
  paw.cursor.set_part(t)
  keys(":only<CR>")
  keys(":e devices<CR>")
  keys(":vs devices://Bass<CR>")
  eq(windows(), "devices devices inspector", ":vs devices://Bass")
  eq(table.concat(api.ui_snapshot(W, H), "\n"):find("Bass · pinned", 1, true) ~= nil, true, "its title says pinned")
  keys(":device.add delay<CR>")
  eq(#api.part_get(bass.id).devices, 2, "a in the pinned panel adds a device to Bass")
  keys("<C-w>h")
  keys("\\p")
  eq(paw.ui.views:get("devices").pin, t.id, "\\p pins the panel to the part that it shows")
  paw.cursor.set_part(bass)
  eq(paw.ui.views:get("devices"):part_id(), t.id, "it stays there when the cursor moves")
  keys("\\p")
  eq(paw.ui.views:get("devices"):part_id(), bass.id, "\\p again: it follows the cursor")
  keys(":only<CR>")
  keys(":e roll://riff<CR>")
  -- Tabs.
  keys(":tabnew mixer<CR>")
  eq(#paw.ui.tabs .. " " .. windows(), "2 mixer", ":tabnew mixer")
  keys("gt")
  eq(paw.ui.tab, 1, "gt")
  keys(":tabmove 0<CR>")
  eq(windows() .. " " .. paw.ui.tab, "pianoroll 1", "gt, then :tabmove 0 keeps the first tab first")
  keys("gt")
  keys(":tabmove 0<CR>")
  eq(windows() .. " " .. paw.ui.tab, "mixer 1", ":tabmove 0 makes the mixer's tab the first")
  keys(":tabclose<CR>")
  eq(#paw.ui.tabs, 1, ":tabclose")
  keys(":tabnew<CR>")
  eq(windows(), "empty", "a tab without a view: the start page")
  eq(
    table.concat(api.ui_snapshot(W, H), "\n"):find("Recent projects", 1, true) ~= nil,
    true,
    "which lists the recent projects"
  )
  keys(":tabclose<CR>")
  -- A start layout.
  local function start_layout(layout)
    return function()
      paw.ui.start_layout = layout
      L.start()
    end
  end
  walk({
    { start_layout("notation"), "notation", 'paw.ui.start_layout = "notation"' },
    { start_layout({ dir = "h", "notation", "roll" }), "notation pianoroll", "a start layout that splits the screen" },
  })
  paw.ui.start_layout = { { name = "Write", layout = "notation" }, { name = "Mix", layout = "mixer" } }
  L.start()
  eq(#paw.ui.tabs .. " " .. L.tab_title(paw.ui.tabs[2]), "2 Mix", "a start layout with tabs")
  -- The layout with the project.
  local path = T.scratch .. "/guide-screen"
  keys(":w " .. path .. "<CR>")
  L.restore(initial)
  keys(":e " .. path .. "<CR>")
  eq(#paw.ui.tabs .. " " .. windows(), "2 notation", "the project opens with its tabs and windows")
  keys(":set noproject_screen<CR>")
  T.after(function() paw.opt.project_screen = true end)
  L.restore(initial)
  keys(":e " .. path .. "<CR>")
  eq(windows(), "arrange", ":set noproject_screen keeps the screen")
  keys(":layout save guide_write<CR>")
  T.after(function() os.remove(api.env().state_dir .. "/layouts/guide_write.json") end)
  keys(":e mixer<CR>")
  keys(":layout guide_write<CR>")
  eq(windows(), "arrange", ":layout puts a saved layout back")
end)

-- Workspaces ------------------------------------------------------------------------

--- A fresh project on a screen of W by H, put back when the test ends.
local function sized()
  fresh()
  local size = api.ui_size
  api.ui_size = function() return W, H end
  T.after(function() api.ui_size = size end)
end

--- The status line of the screen.
local function status() return api.ui_snapshot(W, H)[H - 1] end

test("guide: arrange your screen: workspaces", function()
  sized()
  paw.add_part({ name = "Piano" })
  keys("<Space>we")
  eq(windows(), "arrange pianoroll", "Space we: the edit workspace")
  eq(status():find(" edit ", 1, true) ~= nil, true, "the status line names it")
  keys("4l")
  local beat = paw.cursor.beat
  keys(":tabnew mixer<CR>")
  keys("gt")
  keys("<C-w>j")
  keys("<Space>wm")
  eq(#paw.ui.tabs .. " " .. windows(), "1 mixer devices", "Space wm: the mix workspace")
  eq(status():find(" mix ", 1, true) ~= nil, true, "the status line names it")
  keys("<Space>we")
  eq(
    #paw.ui.tabs .. " " .. paw.ui.tab .. " " .. windows() .. " " .. paw.ui.focused,
    "2 1 arrange pianoroll pianoroll",
    "Space we: its two tabs, the first one, and the keys in the piano roll, as left"
  )
  eq(paw.cursor.beat, beat, "the cursor where it was")
  -- Space wr: the first armed part.
  sized()
  local first = paw.add_part({ name = "Drums" })
  local vox = paw.add_part({ name = "Vox" })
  paw.cursor.set_part(first)
  local function said() return paw.ui.messages()[#paw.ui.messages()].text end
  keys("<Space>wr")
  eq(paw.cursor.part_id(), first.id, "with no part armed, the cursor stays")
  eq(said():find("no part is armed", 1, true) ~= nil, true, "and the message says so: " .. said())
  keys("<Space>we")
  keys("j")
  keys("r")
  eq(api.part_get(vox.id).armed, true, "r arms Vox")
  keys("k")
  keys("<Space>wr")
  eq(paw.cursor.part_id(), vox.id, "Space wr: the cursor on Vox, the armed part")
  -- Space ws and Space ww.
  sized()
  local file = api.env().state_dir .. "/layouts/guide_desk.json"
  T.after(function() os.remove(file) end)
  keys("<Space>wm")
  keys("<Space>ws")
  keys("guide_desk<CR>")
  eq(T.read_file(file) ~= nil, true, "the layouts folder has it")
  keys("<Space>ww")
  T.after(function() paw.ui.close() end)
  eq(table.concat(paw.pick.state().matches, "\n"):find("guide_desk", 1, true) ~= nil, true, "the picker lists it")
  -- :workspace.save!.
  sized()
  keys("<Space>wm")
  eq(api.project_get("modified"), false, "going to a workspace changes nothing in the project")
  keys(":workspace.save! guide_desk<CR>")
  eq(api.project_get("modified"), true, "the project has a change to save")
  keys("<Space>we")
  local path = T.scratch .. "/guide-workspace"
  keys(":w " .. path .. "<CR>")
  local screen = api.json_decode(T.read_file(path .. "/screen.json"))
  eq(screen.workspace, "guide_desk", "screen.json names the workspace that the project opens in")
  keys(":e " .. path .. "<CR>")
  eq(paw.workspace.current() .. " " .. windows(), "guide_desk mixer devices", "the project opens in it")
end)
