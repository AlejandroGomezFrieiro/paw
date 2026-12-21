-- The Vim commands that save and leave: :wq :x :wa :qa :qa! :wqa :xa, ZZ, ZQ.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

local views = {
  { name = "arrange view", open = "", windows = 1 },
  { name = "piano roll", open = ":e roll<CR>", windows = 1 },
  { name = "text buffer", open = ":help<CR>", windows = 2 },
}

--- For each command: paw quits (in a view that is the last window), the
--- project is saved, and the windows that stay. `last` and `other` are the
--- results with one window and with a second window.
local commands = {
  { keys = ":wq<CR>", quits = { 1, 0 }, saved = true },
  { keys = ":x<CR>", quits = { 1, 0 }, saved = true },
  { keys = "ZZ", quits = { 1, 0 }, saved = true },
  { keys = ":wa<CR>", quits = { 0, 0 }, saved = true },
  { keys = ":wqa<CR>", quits = { 1, 1 }, saved = true },
  { keys = ":wqall<CR>", quits = { 1, 1 }, saved = true },
  { keys = ":xa<CR>", quits = { 1, 1 }, saved = true },
  { keys = ":qa<CR>", quits = { 0, 0 }, saved = false },
  { keys = ":qall<CR>", quits = { 0, 0 }, saved = false },
  { keys = ":qa!<CR>", quits = { 1, 1 }, saved = false },
  { keys = "ZQ", quits = { 1, 0 }, saved = false },
  { keys = ":q!<CR>", quits = { 1, 0 }, saved = false },
}

local function watching_quit(fn)
  local quits, real = 0, api.quit
  api.quit = function() quits = quits + 1 end
  local ok, err = pcall(fn)
  api.quit = real
  if not ok then error(err, 0) end
  return quits
end

local function unsaved_project(name)
  T.start()
  paw.add_part({ name = "Lead" })
  keys(":w " .. T.scratch .. "/" .. name .. "<CR>")
  paw.parts()[1].volume = -6
  api.undo_checkpoint()
  eq(paw.project.unsaved(), true, "the edit is not saved")
end

for _, view in ipairs(views) do
  for i, command in ipairs(commands) do
    test(command.keys .. " in the " .. view.name .. " as Vim does", function()
      unsaved_project("quit-" .. view.name:gsub(" ", "-") .. "-" .. i)
      keys(view.open)
      eq(#paw.layout.windows(), view.windows, "the windows before")
      local quits = watching_quit(function() keys(command.keys) end)
      local last = view.windows == 1 and 1 or 2
      eq(quits, command.quits[last], "quits")
      eq(paw.project.unsaved(), not command.saved, "saved")
    end)
  end
end

test(":wq and :wqa on a project with no file ask for a name, and leave only once it is saved", function()
  T.start()
  local real_interactive, real_save_as = paw.fx.interactive, paw.frontend.save_as
  local asked, after = 0, nil
  paw.fx.interactive = function() return true end
  paw.frontend.save_as = function(then_run)
    asked, after = asked + 1, then_run
  end
  local quits = watching_quit(function()
    for _, line in ipairs({ ":wq<CR>", ":wqa<CR>" }) do
      keys(line)
    end
  end)
  paw.fx.interactive, paw.frontend.save_as = real_interactive, real_save_as
  eq(asked, 2, "each asks where to save")
  eq(quits, 0, "and none leaves before the name is typed")
  eq(type(after), "function", "leaving waits for the save")
end)
