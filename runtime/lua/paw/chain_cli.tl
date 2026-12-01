local api = require("paw.api")
local type types = require("paw.types")
local lint = require("paw.chain_lint")
local chain_test = require("paw.chain_test")

--- The verbs of `paw chain` that need the kernel: each takes a request
--- that `paw` makes from its command line, and gives the text to print
--- and the exit code.
local record Cli
  --- What `paw chain <verb>` asks.
  record Request
    verb: string
    --- The text of the file, or of the standard input.
    text: string
    --- The name of the file for the diagnostics, `-` for the input.
    file: string
    --- The part of `print` and `apply`, or the part whose part graph
    --- `check`, `lint` and `test` read the text as: its name or its number
    --- from 1.
    part: string
    json: boolean
    check: boolean
    force: boolean
    dry_run: boolean
  end
end

local function find_part(name: string): integer, string
  local parts = api.part_list({all = true})
  local number = math.tointeger(tonumber(name))
  if number and parts[number] then
    return parts[number]
  end
  for _, id in ipairs(parts) do
    if api.part_get(id).name == name then
      return id
    end
  end
  return nil, ("the project has no part %q"):format(name)
end

local function line(file: string, d: types.ChainDiagnostic): string
  return ("%s:%d:%d: %s %s: %s"):format(file, d.line, d.column, d.severity as string, d.code, d.message)
end

--- What `--json` prints for `check`, `lint`, `fmt` and `print`, and for
--- a verb that stops with an error.
local record Output
  file: string
  error: string
  diagnostics: {types.ChainDiagnostic}
  formatted: boolean
  text: string
  part: integer
end

local function json(value: Output): string
  return api.json_encode(value)
end

--- The output of a verb that stops with the error `message`, such as a
--- lint of an extension that fails: one line, not a traceback.
local function stopped(request: Cli.Request, message: string): string, integer
  if request.json then
    return json({file = request.file, error = message}) .. "\n", 1
  end
  return ("%s: error: %s\n"):format(request.file, message), 1
end

local function report(
  request: Cli.Request, found: {types.ChainDiagnostic}, fails: function(d: types.ChainDiagnostic): boolean
): string, integer
  local code = 0
  for _, d in ipairs(found) do
    if fails(d) then
      code = 1
    end
  end
  if request.json then
    return json({file = request.file, diagnostics = found}) .. "\n", code
  end
  local out = {}
  for _, d in ipairs(found) do
    out[#out + 1] = line(request.file, d) .. "\n"
  end
  return table.concat(out), code
end

local function is_error(d: types.ChainDiagnostic): boolean
  return d.severity == "error"
end

local function not_hint(d: types.ChainDiagnostic): boolean
  return d.severity ~= "hint"
end

--- The part that the request names, nil when it names none, or nil and
--- the message when the project has no such part.
local function part_of(request: Cli.Request): integer, string
  if not request.part then
    return nil, nil
  end
  return find_part(request.part)
end

local function check(request: Cli.Request): string, integer
  local part, err = part_of(request)
  if err then
    return err .. "\n", 1
  end
  local ok, found = pcall(lint.run, request.text, part) as (boolean, {types.ChainDiagnostic})
  if not ok then
    return stopped(request, tostring(found))
  end
  local errors: {types.ChainDiagnostic} = {}
  for _, d in ipairs(found) do
    if is_error(d) then
      errors[#errors + 1] = d
    end
  end
  return report(request, errors, is_error)
end

local function run_lint(request: Cli.Request): string, integer
  local part, err = part_of(request)
  if err then
    return err .. "\n", 1
  end
  local ok, found = pcall(lint.run, request.text, part) as (boolean, {types.ChainDiagnostic})
  if not ok then
    return stopped(request, tostring(found))
  end
  return report(request, found, not_hint)
end

local function fmt(request: Cli.Request): string, integer
  local formatted, found = api.chain_format(request.text)
  if not formatted then
    return report(request, found, is_error)
  end
  local same = formatted == request.text
  if request.json then
    return json(
      {file = request.file, formatted = same, text = (not request.check) and formatted or nil, diagnostics = {}}
    ) .. "\n", (request.check and not same) and 1 or 0
  end
  if request.check then
    return same and "" or ("%s: not formatted\n"):format(request.file), same and 0 or 1
  end
  return formatted, 0
end

local function print_chain(request: Cli.Request): string, integer
  local part, err = find_part(request.part)
  if not part then
    return err .. "\n", 1
  end
  local text = api.part_graph_text(part)
  if request.json then
    return json({part = part, text = text}) .. "\n", 0
  end
  return text, 0
end

--- What `apply` did, for both versions of the text.
local record Applied
  applied: boolean
  refused: boolean
  diagnostics: {types.ChainDiagnostic}
  message: string
end

--- Apply the text to the part: a part graph (version 2) to the part graph
--- of the part, the inserts of a strip (version 1) to its chain. Gives
--- what the apply did, and the same as JSON.
local function apply_text(part: integer, request: Cli.Request): Applied, string
  if api.chain_lint(request.text).version == 1 then
    local applied = api.chain_apply({part = part}, request.text, {dry_run = request.dry_run, force = request.force})
    return applied as Applied, api.json_encode(applied)
  end
  local applied = api.part_graph_apply(part, request.text, {dry_run = request.dry_run, force = request.force})
  if applied.stale then
    local name = api.part_get(part).name
    applied.message = string.format(
      "%s changed since this text was printed: print it again with `paw chain print %s`, or apply with --force; nothing changed",
      name,
      name
    )
  end
  return applied as Applied, api.json_encode(applied)
end

local function apply(request: Cli.Request): string, integer
  local part, err = find_part(request.part)
  if not part then
    return err .. "\n", 1
  end
  local applied, encoded = apply_text(part, request)
  if applied.applied then
    api.project_save()
  end
  local code = applied.refused and 1 or 0
  if request.json then
    return encoded .. "\n", code
  end
  local out = {}
  for _, d in ipairs(applied.diagnostics) do
    out[#out + 1] = line(request.file, d) .. "\n"
  end
  out[#out + 1] = applied.message .. "\n"
  return table.concat(out), code
end

local function test(request: Cli.Request): string, integer
  local part, err = part_of(request)
  if err then
    return err .. "\n", 1
  end
  local ok, tested = pcall(chain_test.run, request.text, part) as (boolean, chain_test.Tested)
  if not ok then
    return stopped(request, tostring(tested))
  end
  local code = tested.passed and 0 or 1
  if request.json then
    return api.json_encode(tested) .. "\n", code
  end
  local out = {}
  for _, d in ipairs(tested.diagnostics) do
    if is_error(d) then
      out[#out + 1] = line(request.file, d) .. "\n"
    end
  end
  for _, r in ipairs(tested.results) do
    out[#out + 1] = ("%s:%d: %s\n"):format(request.file, r.line, r.message)
  end
  out[#out + 1] = tested.message .. "\n"
  return table.concat(out), code
end

local verbs: {string: function(request: Cli.Request): string, integer} = {
  test = test,
  check = check,
  lint = run_lint,
  fmt = fmt,
  print = print_chain,
  apply = apply,
}

--- Run the request `encoded` (JSON): the text to print and the exit code.
function Cli.run(encoded: string): string, integer
  local request = api.json_decode(encoded) as Cli.Request
  local verb = verbs[request.verb]
  if not verb then
    return ("paw chain has no verb %q\n"):format(request.verb), 2
  end
  return verb(request)
end

return Cli
