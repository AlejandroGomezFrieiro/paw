--- `:keys` in the devices view (paw/views/devices.tl): a page that lists
--- each device of the chain of the part that listens to a key, and where
--- the key comes from (`paw.chain.keys`).
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local devices = require("paw.views.devices")

local view = devices.view

--- The lines of the page of the keys of `part`.
local function lines_of(part: integer): {string}
  local lines: {string} = {}
  for _, key in ipairs(paw.chain.keys({part = part})) do
    local source = key.tap and "the chain" or "a part"
    lines[#lines + 1] = string.format("%-24s ← %-24s %s", key.name, key.from, source)
  end
  if #lines == 0 then
    lines[1] = "No device of " .. api.part_get(part).name .. " listens to a key. `gS` on a device chooses one."
  end
  return lines
end

local function show_keys()
  local part = view:part_id()
  if not part then
    return paw.notify("no part here", "warn")
  end
  paw.ui.page("Keys of " .. api.part_get(part).name, lines_of(part))
end

paw.command("keys", show_keys, {desc = "List each key of the chain of the part, and where it comes from"})
