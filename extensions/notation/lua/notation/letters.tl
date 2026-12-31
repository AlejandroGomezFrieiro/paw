--- The characters of a printed page that no font of paw has: Chinese
--- characters, Korean, Arabic, emoji. The page has an empty box for each
--- one, and the user hears of it.
---
---   letters.missing(ops)   what the texts of a drawing miss, or nil
---   letters.words(found)   that in words, for a message
---   letters.tell(ops)      say it, once for each text
local type types = require("paw.types")

local api = paw.api

--- The characters that are not there, each one once, one of the texts that
--- have them, and how many texts there are.
local record Missing
  characters: string
  text: string
  count: integer
end

local record M
  type Missing = Missing
end

--- What each text misses, by its face and itself.
local known: {string: string} = {}

local function missing_of(text: string, face: string): string
  if not text:find("[\128-\255]") then
    return ""
  end
  local key = face .. ":" .. text
  known[key] = known[key] or api.canvas_text_missing(text, face)
  return known[key]
end

--- Put what one more text misses to what was found.
local function add(found: Missing, text: string, characters: string): Missing
  found = found or {characters = "", text = text, count = 0}
  found.count = found.count + 1
  for char in characters:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    if not found.characters:find(char, 1, true) then
      found.characters = found.characters .. char
    end
  end
  return found
end

--- What the texts of a drawing miss that `heard` does not have yet, or nil.
local function look_in(ops: {types.CanvasOp}, heard?: {string: boolean}): Missing
  local found: Missing
  for _, op in ipairs(ops) do
    if op[1] == "t" then
      local text, face = tostring(op[4]), tostring(op[10] or "sans")
      local characters = missing_of(text, face)
      if characters ~= "" and not (heard and heard[text]) then
        found = add(found, text, characters)
        if heard then
          heard[text] = true
        end
      end
    end
  end
  return found
end

function M.missing(ops: {types.CanvasOp}): Missing
  return look_in(ops)
end

function M.words(found: Missing): string
  local more = found.count > 1 and string.format(" and %d more texts", found.count - 1) or ""
  return string.format(
    "paw has no font for %s (in “%s”%s): the page has empty boxes", found.characters, found.text, more
  )
end

--- What a text of a command misses on the printed page, in words, or nil.
function M.of(text: string, face: string): string
  local characters = missing_of(text, face)
  return characters ~= "" and M.words({characters = characters, text = text, count = 1}) or nil
end

--- The texts that the user heard of.
local heard: {string: boolean} = {}

--- Say what the texts of a drawing miss, once for each text.
function M.tell(ops: {types.CanvasOp})
  local found = look_in(ops, heard)
  if found then
    paw.notify(M.words(found), "warn")
  end
end

return M
