local api = require("paw.api")
local registry = require("paw.registry")
local type types = require("paw.types")

--- The lints of the chain language: those of the kernel (L001 to L010)
--- and those that extensions add. A lint of an extension reads the nodes
--- of a text with no error, so it parses nothing again.
local record Lint
  --- What a lint of an extension finds: the index of its node in
  --- `linted.nodes`, its message, and `hint` for a finding that a tool
  --- shows less loudly than a warning.
  record Finding
    node: integer
    message: string
    hint: boolean
  end
  --- A lint of an extension: it reads what `paw.api.chain_lint` gives for
  --- a text with no error, and gives its findings.
  type Check = function(linted: types.ChainLinted): {Finding}
  --- The lints of the extensions, by their codes.
  lints: registry.Registry<Check>
end

Lint.lints = registry.new("chain_lints", "lints of the chain language")

--- Add the lint `check` with the code `code`, such as `X001`. A code of a
--- letter E, W or L and three digits belongs to the language.
function Lint.add(code: string, check: Lint.Check)
  if code:match("^[EWL]%d%d%d$") then
    error(("the code %s belongs to the chain language: choose another, such as X001"):format(code), 2)
  end
  Lint.lints:put(code, check)
end

local function before(a: types.ChainDiagnostic, b: types.ChainDiagnostic): boolean
  if a.line ~= b.line then
    return a.line < b.line
  end
  return a.column < b.column
end

--- The errors of the routes of the part graph `linted` of `text`, as an
--- apply to `part` gives them: none for a text of version 1, with no
--- part, or with an error of the text. A text with an old `rev` is
--- checked too: the lint changes nothing.
function Lint.routes(text: string, linted: types.ChainLinted, part: integer): {types.ChainDiagnostic}
  local out: {types.ChainDiagnostic} = {}
  if not part or linted.version == 1 or #linted.nodes == 0 then
    return out
  end
  for _, d in ipairs(api.part_graph_apply(part, text, {dry_run = true, force = true}).diagnostics) do
    if d.severity == "error" then
      out[#out + 1] = d
    end
  end
  return out
end

--- The diagnostics of `text`: those of the parser, the check and the lints
--- of the kernel, then those of the lints of the extensions, in the order
--- of the text. A lint of an extension does not run on a text with an
--- error, and `-- allow` turns its code off as it does a code of the kernel.
--- With `part`, a part graph (version 2) is checked against that part: its
--- lanes, its ends in other parts and its routes.
function Lint.run(text: string, part?: integer): {types.ChainDiagnostic}
  local linted = api.chain_lint(text, {part = part})
  local out = linted.diagnostics
  if #linted.nodes == 0 then
    return out
  end
  for _, d in ipairs(Lint.routes(text, linted, part)) do
    out[#out + 1] = d
  end
  for code, check in pairs(Lint.lints:entries()) do
    local ok, found = pcall(check, linted) as (boolean, {Lint.Finding})
    if not ok then
      error(("the lint %s failed: %s"):format(code, tostring(found)), 0)
    end
    for _, finding in ipairs(found or {}) do
      local node = linted.nodes[finding.node]
      local allowed = false
      for _, allow in ipairs(node and node.allow or {}) do
        allowed = allowed or allow == code
      end
      if node and not allowed then
        out[#out + 1] = {
          line = node.line,
          column = node.column,
          end_line = node.line,
          end_column = node.column,
          code = code,
          severity = finding.hint and "hint" or "warning",
          message = finding.message,
        }
      end
    end
  end
  table.sort(out, before)
  return out
end

return Lint
