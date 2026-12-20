-- The writer of runtime/lua/paw/events/kernel.tl: the events of the kernel
-- (crates/paw-model/src/events.rs), each payload a record and each event a
-- descriptor, for `paw.on` and `paw.emit` in Teal.
local model = require("apidoc.model")
local names = require("apidoc.names")
local teal_type = require("apidoc.teal_type")

--- The record of the change list (`paw.api.events_take`). The kernel builds
--- its columns by hand (`change_list` in crates/paw-core/src/api/processes.rs),
--- so no struct of events.rs gives it.
local CHANGES: {string} = {
  "",
  "   --- The events of one delivery as columns (`paw.api.events_take`):",
  "   --- entry `i` is the event `name[i]`, and `#name` is the count. An event",
  "   --- of a clip, a lane or a device has its `id`, `part` and `stamp` in the",
  "   --- columns (`consts.NO_ITEM`, -1, for none: 0 is the master) and no",
  "   --- payload: `paw.changes.payload` makes one.",
  "   --- Each other event has `NO_ITEM` there and its payload in `payload[i]`.",
  "   --- `restored[i]` is true for a change that undo or redo put back.",
  "   --- `user[i]` is true for a change that the action of an input of the",
  "   --- user made (a key, a click, a paste), and false for the change of an",
  "   --- event handler, a timer, a job or a plugin.",
  "   record Changes",
  "      name: {string}",
  "      id: {integer}",
  "      part: {integer}",
  "      stamp: {integer}",
  "      restored: {boolean}",
  "      user: {boolean}",
  "      payload: {integer: Payload}",
  "   end",
  "",
}

local function text(m: model.Model): string
  local file = m.events_rs
  local out: {string} = {
    "-- " .. names.HEADER,
    "-- Made from " .. file.path .. ": the events of the kernel, each a descriptor",
    "-- with the type of its payload, for `paw.on` and `paw.emit` in Teal:",
    "--",
    '--   local kernel = require("paw.events.kernel")',
    "--   paw.on(kernel.project_saved, function(p: kernel.Saved) print(p.path) end)",
    "",
    -- A value: each descriptor declares its name (`paw.events.event`).
    'local events = require("paw.events")',
    'local type types = require("paw.types")',
    "",
    "local record kernel",
    "   --- What every payload of the kernel may have: `restored` is true for a",
    "   --- change that undo or redo put back, which a handler that answers",
    "   --- edits with edits leaves alone.",
    "   interface Payload",
    "      restored: boolean",
    "   end",
  }
  for _, r in ipairs(file.records) do
    out[#out + 1] = ""
    for _, line in ipairs(r.doc) do
      out[#out + 1] = "   --- " .. line
    end
    out[#out + 1] = "   record " .. r.name .. " is Payload"
    teal_type.fields(out, r, "      ", file)
    out[#out + 1] = "   end"
  end
  for _, line in ipairs(CHANGES) do
    out[#out + 1] = line
  end
  local records: {string: boolean} = {}
  for _, r in ipairs(file.records) do
    records[r.name] = true
  end
  local values: {string} = {}
  for _, v in ipairs(file.enums.KernelEvent or {}) do
    local t = v.teal or teal_type.field(v.type, records)
    if not t then
      error(file.path .. ": " .. v.name .. " (" .. v.type.text .. ") has no Teal type")
    end
    local key = v.serde:gsub("%.", "_")
    for _, line in ipairs(v.doc) do
      out[#out + 1] = "   --- " .. line
    end
    out[#out + 1] = "   " .. key .. ": events.Event<" .. t .. ">"
    values[#values + 1] = "kernel." .. key .. ' = events.event("' .. v.serde .. '")'
  end
  out[#out + 1] = "   --- The change list of one delivery, once, before the events by name."
  out[#out + 1] = "   changes: events.Event<Changes>"
  out[#out + 1] = "end"
  out[#out + 1] = ""
  values[#values + 1] = 'kernel.changes = events.event("changes")'
  for _, line in ipairs(values) do
    out[#out + 1] = line
  end
  out[#out + 1] = ""
  out[#out + 1] = "return kernel"
  out[#out + 1] = ""
  return table.concat(out, "\n")
end

local writer: model.Writer = {path = names.EVENTS_TL, text = text}

return writer
