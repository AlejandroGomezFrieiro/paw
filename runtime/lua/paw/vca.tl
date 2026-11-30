-- VCAs: a fader, a mute and a solo that belong to other parts without
-- carrying their sound, as on a desk. Nothing is routed: the members play
-- where they played, each at its own fader, and the VCA moves them all.
--
--   local drums = paw.vca.make({ kick, snare, hats }, "Drums")
--   drums.volume = -3        -- every member 3 dB quieter than its own fader
--   drums.mute = true        -- and silent
--   paw.vca.assign(room, drums)
--   paw.vca.unassign(snare, drums)
--
-- A part may be in several VCAs; their gains add in dB. The VCA is a part
-- whose head node is a VCA, which is how its fader can have automation
-- lanes like any other; each member keeps a control wire from the VCA to
-- the gain of its head (paw/graph.tl). Both are saved, undone and copied
-- with the parts. The sync folds the VCAs' faders into each member's gain,
-- and their lanes into the member's own, so what is heard (and rendered)
-- is the sum, sample by sample.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local events = require("paw.events")
local graph = require("paw.graph")
local kernel = require("paw.events.kernel")
local type contracts = require("paw.contracts")
local type partial = require("paw.partial")
local type objects = require("paw.objects")

--- A part: its id, or the part itself (`paw.part`).
local type PartRef = integer | contracts.PartHandle

-- What this module reads of `paw`, which paw/init.lua makes.
local record Paw is partial.Paw
  add_part: function(opts?: objects.PartInput): objects.Part
end
local paw = (_G as {string: Paw}).paw

local record M
  type PartRef = PartRef
end

local function id_of(part: PartRef): integer
  if part is contracts.PartHandle then
    return part.id
  end
  return part
end

--- True if a part is a VCA.
function M.is_vca(part: PartRef): boolean
  return graph.role(id_of(part)) == "vca"
end

--- The VCAs of a part (their ids), in the order in which paw put the part in them.
function M.of(part: PartRef): {integer}
  local out: {integer} = {}
  for _, head in ipairs(graph.vca_heads(id_of(part))) do
    local id = graph.part_of(head)
    if id and M.is_vca(id) then
      out[#out + 1] = id
    end
  end
  return out
end

-- The members of each VCA, made once for each `paw.events.stamp()`: the
-- mixer asks for them for each VCA strip on each draw.
local kept_members: {integer: {integer}} = nil
local kept_stamp = -1

local function all_members(): {integer: {integer}}
  local now = events.stamp()
  if now ~= kept_stamp or not kept_members then
    kept_members, kept_stamp = {}, now
    for _, id in ipairs(api.part_list()) do
      for _, v in ipairs(M.of(id)) do
        local list = kept_members[v] or {}
        list[#list + 1] = id
        kept_members[v] = list
      end
    end
  end
  return kept_members
end

--- The parts in a VCA, in the order of the part list.
function M.members(vca: PartRef): {integer}
  local out: {integer} = {}
  for i, id in ipairs(all_members()[id_of(vca)] or {}) do
    out[i] = id
  end
  return out
end

--- Every VCA, in the order of the part list.
function M.list(): {integer}
  local out: {integer} = {}
  for _, id in ipairs(api.part_list()) do
    if M.is_vca(id) then
      out[#out + 1] = id
    end
  end
  return out
end

--- Put a part under a VCA.
function M.assign(part: PartRef, vca: PartRef)
  local tid, vid = id_of(part), id_of(vca)
  if not M.is_vca(vid) then
    error("not a VCA", 2)
  end
  if tid == vid or M.is_vca(tid) then
    error("a VCA cannot be put under a VCA", 2)
  end
  api.wire_add({node = graph.head(vid)}, {node = graph.head(tid), param = "gain"})
end

--- Take a part out of a VCA, or out of all of them without `vca`.
function M.unassign(part: PartRef, vca?: PartRef): boolean
  local head = graph.head(id_of(part))
  local only = vca ~= nil and graph.head(id_of(vca)) or nil
  local removed = false
  for _, v in ipairs(graph.vca_heads(id_of(part))) do
    if (vca == nil or v == only) and api.wire_remove({node = v}, {node = head, param = "gain"}) then
      removed = true
    end
  end
  return removed
end

--- A new VCA over `parts` (ids or parts), after the last part. Returns
--- its part.
function M.make(parts?: {PartRef}, name?: string): contracts.PartHandle
  local vca = paw.add_part({name = name or "VCA"})
  api.node_set(graph.head(vca.id), {role = "vca"})
  for _, part in ipairs(parts or {}) do
    M.assign(part, vca.id)
  end
  return vca
end

--- Take a VCA away: its parts stay, at their own faders.
function M.dissolve(vca: PartRef): boolean
  local vid = id_of(vca)
  if not M.is_vca(vid) then
    return false
  end
  for _, id in ipairs(M.members(vid)) do
    M.unassign(id, vid)
  end
  api.part_remove(vid)
  return true
end

-- A VCA that is removed leaves control wires from a head that is not
-- there, which do nothing; they are tidied when it is removed. Its head
-- has the id of the part (the kernel gives a new part a head with its id).
events.on(
  kernel.part_removed,
  function(event: kernel.PartId)
    if event.restored then
      return
    end
    for _, id in ipairs(api.part_list()) do
      local head = graph.head(id)
      for _, v in ipairs(graph.vca_heads(id)) do
        if v == event.id then
          api.wire_remove({node = v}, {node = head, param = "gain"})
        end
      end
    end
  end
)

return M
