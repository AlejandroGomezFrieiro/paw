-- `paw.silences`: the parts of a render or a measurement whose notes play
-- and give no sound, with the words of the messages. The export and the
-- mix check name the same parts with it. The kernel judges the notes
-- (crates/paw-core/src/session/render/unheard.rs).
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local graph = require("paw.graph")
local lanes = require("paw.lanes")
local type types = require("paw.types")

--- A heard part whose notes or recordings play and give no sound: in the
--- whole render (`whole`), or in some bars of it. `from` is the beat of
--- the first note with no sound, and nil for the whole render. `words`
--- come after the name of the part, such as `has no sound in bars 3-4,
--- where its clips play notes`.
local record Silence
  part: integer
  whole: boolean
  from: number
  words: string
end

local record M
  type Silence = Silence
end

--- The most stretches of bars that the words of a part list.
local MOST = 4

--- Whether the notes of `part` play the instrument of another part: a
--- wire of notes from one of its lanes to a node or a device of another
--- part. Its sound is in that part.
local function plays_elsewhere(part: integer): boolean
  local own: {integer: boolean} = {}
  for _, lane in ipairs(lanes.clip_lanes(part)) do
    own[lane.id] = true
  end
  for _, wire in ipairs(graph.project().wires) do
    if wire.kind == "notes" and wire.from.lane and own[wire.from.lane] then
      local to = wire.to.device and graph.device_part(wire.to.device) or wire.to.node and graph.part_of(wire.to.node)
      if to and to ~= part then
        return true
      end
    end
  end
  return false
end

--- The bars of `stretches`, which are in beats: `bar 3`, or `bars 3-4, 9
--- and 12`.
local function bars_of(stretches: {{number}}): string
  local each: {string} = {}
  for i = 1, math.min(#stretches, MOST) do
    local first = api.tempo_bar_of(stretches[i][1]) + 1
    local final = math.max(first, api.tempo_bar_of(stretches[i][2] - 1e-6) + 1)
    each[i] = first == final and tostring(first) or string.format("%d-%d", first, final)
  end
  if #stretches > MOST then
    each[#each + 1] = string.format("%d more places", #stretches - MOST)
  end
  local last = table.remove(each)
  local one = #each == 0 and not last:find("-", 1, true)
  return (one and "bar " or "bars ") .. (#each > 0 and table.concat(each, ", ") .. " and " or "") .. last
end

--- Each part of `parts`, the parts of a render or a measurement, whose
--- notes or recordings play and give no sound. A rest is no silence, nor
--- is a release that rang out, a very soft note or a part that nobody
--- hears.
function M.of(parts: {types.PartPeak}): {Silence}
  local out: {Silence} = {}
  for _, p in ipairs(parts or {}) do
    if (p.silent or #p.unheard > 0) and not plays_elsewhere(p.id) then
      out[#out + 1] = {
        part = p.id,
        whole = p.silent,
        from = not p.silent and p.unheard[1][1] or nil,
        words = p.silent and string.format("plays %d clip%s and has no sound", p.clips, p.clips == 1 and "" or "s")
          or "has no sound in " .. bars_of(p.unheard) .. ", where its clips play notes",
      }
    end
  end
  return out
end

return M
