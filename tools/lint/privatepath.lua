-- The private path to the piano roll: the services of every note editor
-- (Ex ranges, the language servers, snippets, diagnostics, the quickfix
-- list, locators, completion) reach the editor through `paw.editor`
-- (runtime/lua/paw/editor.tl), so another note editor gets them too. No
-- module outside the piano roll names the roll's view
-- (`paw.ui.views:get("pianoroll")`) or requires its module for its types
-- (`require("paw.views.pianoroll")`). The allow-list gives each file that
-- is a feature of the piano roll itself, which no other editor has.
local zoom = dofile("tools/lint/zoom.lua")

local M = {}

M.allowed = "tools/lint/privatepath-allowed.txt"
M.ok = function() return "every note editor is reached through paw.editor" end
M.what = "the piano roll's own view or module"
M.fix = "Reach the note editor through paw.editor (current, focused, view, open, layer)."
  .. " If the code is a feature of the piano roll alone, give the file a line in"
  .. " tools/lint/privatepath-allowed.txt with the reason"

--- The files of the piano roll, which own its view.
local OWN = {
  "^runtime/lua/paw/views/pianoroll[%w_]*%.tl$",
  "^runtime/lua/paw/roll_[%w_]+%.tl$",
}

function M.wants(path)
  if not zoom.code(path) then return false end
  for _, pattern in ipairs(OWN) do
    if path:match(pattern) then return false end
  end
  return true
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

return M
