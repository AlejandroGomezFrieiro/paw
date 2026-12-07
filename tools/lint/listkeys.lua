local zoom = dofile("tools/lint/zoom.lua")

--- The keys of the lists. `[` and `]` change the second value at once in
--- every view, so no key starts with them, and the lists are `)x` `(x`.
--- `paw.keyrule.broken()` checks the mappings, but a view that reads its
--- own keys in `on_key`, a hint, a message or a page can still name `]x`.
--- This rule finds such a key in the code of the runtime and of the
--- extensions, and in the pages of the docs.
local M = {}

M.allowed = "tools/lint/listkeys-allowed.txt"
M.ok = function() return "no code or page names a list key that starts with `[` or `]`" end
M.what = "a key that starts with `[` or `]`"
M.fix = "Write the key of a list as `)x` `(x`, and the grid as `z]` `z[`"

local function page(path)
  if not path:match("%.md$") then return false end
  if path:match("^docs/tutorials/course/") or path == "docs/reference/api.md" then return false end
  if path:match("^docs/") then return true end
  return path:match("^extensions/[^/]+/README%.md$") ~= nil or path:match("^extensions/[^/]+/doc/") ~= nil
end

function M.wants(path) return zoom.code(path) or page(path) end

--- The lines that name a key of `[` or `]` and a small letter, alone in
--- its word: after a space, a quote, a backtick or a count, and before a
--- space, a quote, a backtick, `,` `:` `;` or `)`. The mark keys `]'` `['`
--- count between spaces or backticks. A Lua pattern (`%[`), an index
--- (`t[k]`, `t[x.y]`) and a link (`[A page]`) do not count.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local padded = " " .. line .. " "
    for at, mark, after in padded:gmatch("()[%]%[]([%l'])()") do
      local left = padded:sub(at - 1, at - 1)
      local right = padded:sub(after, after)
      local alone
      if mark == "'" then
        alone = left:match("[%s`]") and right:match("[%s`]")
      else
        alone = left:match("[%s\"'`%d]") and right:match("[%s\"'`:;)]")
      end
      if alone then
        out[#out + 1] = n
        break
      end
    end
  end
  return out
end

return M
