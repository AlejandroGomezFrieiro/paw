local zoomlint = dofile("tools/zoomlint.lua")

--- The check of the private path to the piano roll: the services of every
--- note editor (Ex ranges, the language servers, snippets, diagnostics, the
--- quickfix list, locators, completion) reach the editor through
--- `paw.editor` (runtime/lua/paw/editor.tl), so another note editor gets
--- them too. No module outside the piano roll names the roll's view
--- (`paw.ui.views:get("pianoroll")`) or requires its module for its types
--- (`require("paw.views.pianoroll")`). It reads text only, so plain LuaJIT
--- runs it, and so does paw (the suite's tests/privatepath.lua).
---
---   luajit tools/privatepath.lua          check the code against the allow-list
---   luajit tools/privatepath.lua counts   print the uses of today, in the format of the allow-list
---
--- tools/privatepath-allowed.txt holds one line `<file> <count> <reason>`
--- for each file that keeps such a use with a reason: a feature of the
--- piano roll itself, which no other editor has. It works as the list of
--- tools/zoomlint.lua: a count that goes up fails, and a count that goes
--- down fails until its line is made smaller. Tests are not checked.
local M = {}

M.ALLOWED = "tools/privatepath-allowed.txt"

--- The files of the piano roll, which own its view.
M.OWN = {
  "^runtime/lua/paw/views/pianoroll[%w_]*%.tl$",
  "^runtime/lua/paw/roll_[%w_]+%.tl$",
}

--- The files to check, relative to `root`: those of the runtime and of
--- the extensions, but not the files of the piano roll or tests.
function M.files(root)
  local out = {}
  for _, path in ipairs(zoomlint.files(root, {})) do
    local own = false
    for _, pattern in ipairs(M.OWN) do
      own = own or path:match(pattern) ~= nil
    end
    if not own then out[#out + 1] = path end
  end
  return out
end

--- The uses of the private path in a text: the line of each. What
--- follows `--` on a line is a comment, and is left out.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local code = line:gsub("%-%-.*$", "")
    for _ in code:gmatch("views:get%(%s*[\"']pianoroll[\"']%s*%)") do
      out[#out + 1] = n
    end
    for _ in code:gmatch("require%(%s*[\"']paw%.views%.pianoroll[\"']%s*%)") do
      out[#out + 1] = n
    end
  end
  return out
end

local PRIVATE = {
  allowed = M.ALLOWED,
  files = M.files,
  uses = M.uses,
  what = "the piano roll's own view or module",
  fix = "Reach the note editor through paw.editor (current, focused, view, open, layer)."
    .. " If the code is a feature of the piano roll alone, give the file a line in"
    .. " tools/privatepath-allowed.txt with the reason",
}

--- The problems under `root`: each a line of text. Empty when all is well.
function M.check(root) return zoomlint.scan(root, PRIVATE) end

--- The uses of today, as lines of the allow-list (with no reason).
function M.counts(root) return zoomlint.scan_counts(root, PRIVATE) end

if arg and arg[0] and arg[0]:match("privatepath%.lua$") and not paw then
  if arg[1] == "counts" then
    print(table.concat(M.counts("."), "\n"))
    os.exit(0)
  end
  local problems = M.check(".")
  if #problems > 0 then
    io.stderr:write(table.concat(problems, "\n") .. "\n")
    os.exit(1)
  end
  print("privatepath: every note editor is reached through paw.editor")
end

return M
