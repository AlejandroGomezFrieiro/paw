-- The change list of a delivery of events (`paw.api.events_take`): the
-- events as columns, so that an edit of many clips makes no table for each
-- clip. The runtime's own listeners read the list once (`kernel.changes`);
-- paw makes the payload of an event only for a listener of its name.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local kernel = require("paw.events.kernel")
local consts = require("paw.types.consts")

local record M
end

--- The number of events in the list.
function M.count(list: kernel.Changes): integer
  return #list.name
end

--- The payload of event `i` of the list, as `paw.on` gives it: the payload
--- of the kernel, or for an event of a clip, a lane or a device a new
--- `kernel.Item` made from the columns.
function M.payload(list: kernel.Changes, i: integer): kernel.Payload
  local payload = list.payload[i]
  if payload then
    return payload
  end
  local item: kernel.Item = {id = list.id[i]}
  if list.part[i] ~= consts.NO_ITEM then
    item.part = list.part[i]
  end
  if list.stamp[i] ~= consts.NO_ITEM then
    item.stamp = list.stamp[i]
  end
  if list.restored[i] then
    item.restored = true
  end
  return item
end

return M
