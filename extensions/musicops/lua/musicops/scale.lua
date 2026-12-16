-- The key that musicops works in: the project's own key, else C major.
-- The theory (scales, degrees, the parse of a key's name) is the core's
-- `paw.harmony`; a key is what `paw.harmony.parse_key` gives.
local M = {}

M.default = "C major"

--- The key to work in: the project's, or C major.
function M.current() return paw.harmony.project_key() or paw.harmony.parse_key(M.default) end

--- Set the project's key (one edit), or clear it with nil.
function M.set(spec)
  local key = paw.harmony.set_key(spec)
  paw.emit("musicops.key", { key = key and paw.harmony.key_name(key) or nil })
  return key
end

return M
