local zoom = dofile("tools/lint/zoom.lua")

--- The keys of the lists. `]x` `[x` go to the next and the previous item
--- of a list, as in Vim, and `}` `{` change the second value at once.
--- `paw.keyrule.broken()` checks the mappings, but a view that reads its
--- own keys in `on_key`, a hint, a message or a page can still name a
--- list key on `)` or `(`. This rule finds such a key in the code of the
--- runtime and of the extensions, and in the pages of the docs.
local M = {}

M.allowed = "tools/lint/listkeys-allowed.txt"
M.ok = function() return "no code or page names a list key that starts with `(` or `)`" end
M.what = "a key of a list that starts with `(` or `)`"
M.fix = "Write the key of a list as `]x` `[x`, as in Vim"

local function page(path)
  if not path:match("%.md$") then return false end
  if path:match("^docs/tutorials/course/") or path == "docs/reference/api.md" then return false end
  if path:match("^docs/") then return true end
  return path:match("^extensions/[^/]+/README%.md$") ~= nil or path:match("^extensions/[^/]+/doc/") ~= nil
end

function M.wants(path) return zoom.code(path) or page(path) end

--- The lines that name a key of `(` or `)` and a letter, a mark (`'` or
--- a backtick) or a bracket of the structure (`))` `((` `({` `)}`), alone
--- in a string or a code span: after a quote, a backtick or a count, and
--- before a quote or a backtick. Prose in parentheses, `()`, a Lua pattern
--- and a call do not count.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local padded = " " .. line .. " "
    for at, key, after in padded:gmatch("()([()][%a'`(){}])()") do
      local left = padded:sub(at - 1, at - 1)
      local right = padded:sub(after, after)
      local pair = key == "()" or key == ")("
      if not pair and left:match("[\"'`%d]") and right:match("[\"'`]") then
        out[#out + 1] = n
        break
      end
    end
  end
  return out
end

return M
