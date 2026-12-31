-- The written time of a note: a command that changes the start or the
-- length of a note says what it did to its written time (paw.written), or a
-- page of notation shows another rhythm than the one that was typed. No
-- tool sees whether a call does that, so the allow-list counts the calls of
-- each file that change notes, with what they tell. A new call fails until
-- its author reads this and writes the reason.
local zoom = dofile("tools/lint/zoom.lua")
local M = {}

M.allowed = "tools/lint/notetime-allowed.txt"
M.ok = function() return "every command that changes notes says what it does to their written time" end
M.what = "calls that change notes"
M.fix = "Where a call changes a start or a length, first `paw.written.settle(clip)`, then give the note the `meta` of"
  .. " `paw.written` (plays, goes, ends, put, played, moved). Then count the call in the allow-list, with what it tells"

M.wants = zoom.code

local CALLS = {
  "clip_notes_edit",
  "clip_note_set",
  "clip_set_notes",
  "notes_set",
  "notes_snap",
  "edit_notes",
  "set_notes",
  "set_note",
  "roll%.each",
  "roll:change",
}

--- The calls in a text that change notes: the line of each. A definition and
--- what follows `--` do not count.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local code = line:gsub("%-%-.*$", "")
    if not code:match("^%s*function") and not code:match("^%s*local function") then
      for _, call in ipairs(CALLS) do
        for _ in code:gmatch("%f[%w_]" .. call .. "%s*%(") do
          out[#out + 1] = n
        end
      end
    end
  end
  return out
end

return M
