--- An extension uses the public forms of paw. A module of the runtime that
--- starts with the comment `@internal` is the kernel's or the runtime's own,
--- and its form can change in any commit. The rule refuses a `require` of
--- such a module, and a read of `paw.<module>`, in the code of a bundled
--- extension. The tests of an extension are not read: they can check a
--- module of the runtime.
local M = {}

M.ok = function(count) return string.format("%d files of extensions, none uses an internal module", count) end

local function code(path) return path:match("%.lua$") or path:match("%.tl$") end

function M.wants(path)
  if path:match("^runtime/lua/paw/") then return code(path) ~= nil end
  if not path:match("^extensions/") or not code(path) then return false end
  local base = path:match("[^/]+$")
  return not (base:match("^tests") or path:find("/tests/", 1, true))
end

--- Whether `text` starts with comment lines that hold the tag `@internal`.
function M.tagged(text)
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    if not line:match("^%-%-") then return false end
    if line:match("^%-%-+%s*@internal%s*$") then return true end
  end
  return false
end

--- The name of the module of the runtime at `path`: `paw.x.y`.
function M.module(path) return (path:match("^runtime/lua/(.*)%.%w+$"):gsub("/init$", ""):gsub("/", ".")) end

local function uses(name, token) return token == name or token:sub(1, #name + 1) == name .. "." end

--- The names that line `line` requires or reads: `require("x")` and `paw.x.y`.
function M.tokens(line)
  local out = {}
  for name in line:gmatch("require%s*%(?%s*[\"']([%w_.]+)[\"']") do
    out[#out + 1] = name
  end
  for name in line:gmatch("paw%.[%a_][%w_.]*") do
    out[#out + 1] = name
  end
  return out
end

function M.check(ctx, mode)
  if mode then return nil end
  local internal, extensions = {}, {}
  for _, path in ipairs(ctx.files) do
    if path:match("^runtime/") then
      if M.tagged(ctx.read(path)) then internal[#internal + 1] = M.module(path) end
    else
      extensions[#extensions + 1] = path
    end
  end
  local problems = {}
  for _, path in ipairs(extensions) do
    local n = 0
    for line in (ctx.read(path) .. "\n"):gmatch("([^\n]*)\n") do
      n = n + 1
      for _, token in ipairs(M.tokens((line:gsub("%-%-.*$", "")))) do
        for _, name in ipairs(internal) do
          if uses(name, token) then
            problems[#problems + 1] =
              string.format("%s:%d: the extension uses the internal module %s: use its public form", path, n, name)
          end
        end
      end
    end
  end
  table.sort(problems)
  return problems, #extensions
end

return M
