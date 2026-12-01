-- The crates of the chain language (crates/chain-*) stay generic: no chain
-- crate depends on a crate of paw, so another host can use the language. It
-- reads the manifests as text.
--
-- A dependency is a line `name = ...` or `name.workspace = true` in a
-- section of dependencies, or a section `[dependencies.name]`. It is a
-- crate of paw when its name, its `package` or its `path` names paw.
local M = {}

M.ok = function(count) return string.format("%d chain crates, none depends on paw", count) end

function M.wants(path) return path:match("^crates/chain%-[^/]+/Cargo%.toml$") ~= nil end

local function is_dependencies(section)
  return section:match("dependencies$") ~= nil or section:match("dependencies%.[^.]+$") ~= nil
end

local function names_paw(text) return text:match("paw") ~= nil end

--- The problems of one manifest's text: one line for each dependency on
--- a crate of paw, as `<path>:<line>: <message>`.
function M.check_manifest(path, text)
  local problems = {}
  local section = ""
  local number = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    number = number + 1
    local code = line:gsub("#.*$", "")
    local header = code:match("^%s*%[([^%]]+)%]%s*$")
    if header then
      section = header
      -- `[dependencies.paw-core]`: the name is in the header.
      local name = header:match("dependencies%.([^.]+)$")
      if name and names_paw(name) then
        problems[#problems + 1] = string.format(
          "%s:%d: a chain crate depends on the paw crate `%s`: the chain language must not depend on paw",
          path,
          number,
          name
        )
      end
    elseif is_dependencies(section) then
      local name, rest = code:match("^%s*([%w_%-]+)[%.%s]*[%w_]*%s*=%s*(.*)$")
      if name and (names_paw(name) or names_paw(rest)) then
        problems[#problems + 1] = string.format(
          "%s:%d: a chain crate depends on the paw crate `%s`: the chain language must not depend on paw",
          path,
          number,
          name
        )
      end
    end
  end
  return problems
end

--- The problems of the chain crates in `ctx`, and how many manifests it read.
function M.check(ctx, mode)
  if mode then return nil end
  local problems = {}
  for _, path in ipairs(ctx.files) do
    for _, problem in ipairs(M.check_manifest(path, ctx.read(path))) do
      problems[#problems + 1] = problem
    end
  end
  if #ctx.files == 0 then problems[1] = "no crate crates/chain-*: run it at the top of the tree" end
  return problems, #ctx.files
end

return M
