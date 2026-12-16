-- What the articulation maps need of TOML beside the core's reader and
-- writer (`paw.toml.decode`, `paw.toml.encode`): the order of the keys, and
-- one value on one line.
--
--   toml.keys(t)                        -- the keys of paw.toml.decode's table in the order written
--   toml.key("col-legno")               -- a key as TOML writes it
--   toml.inline({ m2 = "11.0" }, order) -- a value on one line
local M = {}

--- The keys of a table that `paw.toml.decode` made, in the order they were written (a
--- map's articulations are numbered in that order); others by name.
function M.keys(t)
  local meta = getmetatable(t)
  local out = {}
  for i, k in ipairs(meta and meta.__keys or {}) do
    out[i] = k
  end
  if #out == 0 then
    for k in pairs(t) do
      out[#out + 1] = k
    end
    table.sort(out, function(a, b) return tostring(a) < tostring(b) end)
  end
  return out
end

--- A value on one line: tables inline, keys in `order` first, then the
--- rest by name.
function M.inline(v, order)
  if type(v) == "table" and order then v = setmetatable(paw.util.merge(v), { __keys = order }) end
  return paw.toml.encode(v, true)
end

--- A key as TOML writes it: bare when it can be.
function M.key(text) return (M.inline({ [tostring(text)] = true }):match("^{%s*(.-)%s*=%s*true%s*}$")) end

return M
