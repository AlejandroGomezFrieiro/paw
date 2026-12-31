--- What an older paw kept with the notes and no score reads today. Notation says
--- once for each project what it is and where, and it goes when notation writes the
--- note.
---
---   older.look(clip, notes)   when the score of a clip is made
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local type kernel = require("paw.events.kernel")
local events = (require as function(string): kernel)("paw.events.kernel")
local type types = require("paw.types")

--- The ornaments of a clip under the key `orn`: how many, and their bars.
local record Found
  name: string
  count: integer
  bars: {integer}
end

local record M
end

--- The most clips that the message names.
local MOST_CLIPS = 3
local EPS = 1e-6

local looked: {integer: boolean} = {}
local found: {Found} = {}

local function tell()
  local count = 0
  local places: {string} = {}
  for i, one in ipairs(found) do
    count = count + one.count
    if i <= MOST_CLIPS then
      places[i] = one.name .. (#one.bars > 1 and " (bars " or " (bar ") .. table.concat(one.bars, ", ") .. ")"
    end
  end
  if #found > MOST_CLIPS then
    local more = #found - MOST_CLIPS
    places[#places + 1] = more .. (more > 1 and " more clips" or " more clip")
  end
  found = {}
  if count == 0 then
    return
  end
  local one = count == 1
  paw.notify(
    string.format(
      "%d ornament%s of an older paw %s not drawn: %s. Write %s again with \\a",
      count,
      one and "" or "s",
      one and "is" or "are",
      table.concat(places, ", "),
      one and "it" or "them"
    ),
    "warn"
  )
end

--- Look at the notes of a clip, the first time that its score is made. The clips
--- of one page have one message.
function M.look(clip: types.Clip, notes: {types.Note})
  if looked[clip.id] then
    return
  end
  looked[clip.id] = true
  local one: Found = {name = clip.name ~= "" and clip.name or "a clip", count = 0, bars = {}}
  for _, note in ipairs(notes) do
    local own = note.meta and (note.meta as {string: types.Meta}).notation
    if own is table and (own as {string: string}).orn then
      one.count = one.count + 1
      local bar = paw.time.bar_of(clip.start + note.start + EPS)
      if one.bars[#one.bars] ~= bar then
        one.bars[#one.bars + 1] = bar
      end
    end
  end
  if one.count == 0 then
    return
  end
  if #found == 0 then
    paw.defer(tell, 0)
  end
  found[#found + 1] = one
end

paw.on(events.project_loaded, function() looked, found = {}, {} end)

return M
