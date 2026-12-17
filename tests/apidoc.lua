-- The Lua API's reference: every public function says what it does, the
-- files that tools/apidoc.lua makes and git keeps are up to date, and the
-- products (docs/reference/api.md, runtime/meta/paw.lua) hold each
-- function. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq

--- What `paw -l tools/apidoc.lua check` says, run in a program of its own
--- (a fresh runtime, with nothing a test has added), and whether it passed.
local function check()
  local binary = assert(os.getenv("PAW_TEST_BIN"), "tests/tools/env.sh sets PAW_TEST_BIN") .. "/paw"
  local out = T.scratch .. "/apidoc.txt"
  local code = os.execute(string.format("'%s' --clean --no-plugins -l tools/apidoc.lua check > '%s' 2>&1", binary, out))
  return T.read_file(out), code == 0 or code == true
end

test(
  "apidoc: each public function has a doc comment, and the declarations, schemas and events are up to date",
  function()
    local text, passed = check()
    eq(text:match("undocumented: [^\n]*") or "", "", "a function with no `---` comment over it")
    eq(text:match("out of date: [^\n]*") or "", "", "run `paw --clean --no-plugins -l tools/apidoc.lua`")
    eq(passed, true, "apidoc check passes:\n" .. text)
  end
)

test("apidoc: the reference is a page of help, and its names are tags", function()
  local apidoc = assert(loadfile("tools/apidoc.lua"))("module")
  local model = apidoc.model()
  local made = {}
  for _, file in ipairs(apidoc.make(model)) do
    made[file.path] = file.text
  end
  local page = made["docs/reference/api.md"]
  eq(
    page:find("- `paw.command.define(name, run, opts)`: Define or replace a command.", 1, true) ~= nil,
    true,
    "a function with its comment"
  )
  eq(page:find("- `paw.api.undo_discard()`", 1, true) ~= nil, true, "the kernel's functions too")
  local meta = made["runtime/meta/paw.lua"]
  eq(meta:find("---@meta", 1, true), 1, "a LuaLS meta file")
  eq(
    meta:find("function paw.command.define(name, run, opts) end", 1, true) ~= nil,
    true,
    "a function with its parameters"
  )
  eq(meta:find("function paw.Part:clips() end", 1, true) ~= nil, true, "a method")
  eq(
    meta:find("---@param id integer\nfunction paw.api.clip_get(id) end", 1, true) ~= nil,
    true,
    "a kernel function with its parameter's type"
  )
  eq(#model.functions > 500, true, "it finds the functions")
  local tag = paw.help.lookup("paw.ext.unload")
  eq(tag ~= nil, true, ":help paw.ext.unload finds it")
end)

test("apidoc: a declaration keeps the types and the signatures of a module, and nothing else", function()
  assert(loadfile("tools/apidoc.lua"))("module")
  local declarations = require("apidoc.write.declarations")
  local source = table.concat({
    "--- A point.",
    "local record Point",
    "  x: number -- the column",
    "end",
    "local record M",
    "  origin: Point",
    "end",
    "local secret = 1",
    "--- Move.",
    "function M.move(p: Point, by: number): Point",
    "  return {x = p.x + by + secret}",
    "end",
    "return M",
    "",
  }, "\n")
  local text = declarations.text("runtime/lua/paw/sample.tl", source)
  eq(text:find("secret", 1, true), nil, "no local value")
  eq(text:find("return {x", 1, true), nil, "no body")
  eq(text:find("the column", 1, true), nil, "no comment")
  eq(text:find("move: function(p: Point, by: number): Point", 1, true) ~= nil, true, "a function is a field")
  eq(text:find("x: number", 1, true) ~= nil, true, "a record keeps its fields")
  eq(declarations.file("runtime/lua/paw/views/a.tl"), "runtime/types/paw/views/a.d.tl", "the file of a declaration")
  eq(declarations.text("runtime/lua/paw/f.tl", "return function() end\n"), nil, "a module that is a function has none")
end)

test("apidoc: a function type of x-teal in a signature is refused with the alias to add", function()
  assert(loadfile("tools/apidoc.lua"))("module")
  local schema = require("apidoc.read.schema")
  eq(schema.in_types("FitRows | integer", "ui_place(fit)"), "types.FitRows | integer", "a named alias is qualified")
  eq(schema.in_types("{string}", "x"), "{string}", "builtin words stay")
  local ok, message = pcall(schema.in_types, "function(node: integer): integer", "ui_place(fit)")
  eq(ok, false, "a function type is refused")
  eq(message:find("ui_place(fit)", 1, true) ~= nil, true, "the message names the parameter")
  eq(message:find("named alias", 1, true) ~= nil, true, "the message tells to add an alias")
end)

-- The records of the definitions `defs` of a schema, by name: the
-- condition of each and its fields as `name: type`.
local function records_of(defs)
  assert(loadfile("tools/apidoc.lua"))("module")
  local got = require("apidoc.read.schema").of(defs)
  local records = {}
  for _, record in ipairs(got.records) do
    local fields = {}
    for _, field in ipairs(record.fields) do
      fields[#fields + 1] = field.name .. ": " .. field.teal
    end
    records[record.name] = { condition = record.condition, fields = table.concat(fields, ", ") }
  end
  return records, got.unions
end

test("apidoc: a map by integer keys is a map of integers", function()
  local records = records_of({
    Meters = {
      type = "object",
      properties = {
        peaks = {
          type = "object",
          patternProperties = { ["^\\d+$"] = { type = "number" } },
          additionalProperties = false,
        },
      },
    },
  })
  eq(records.Meters.fields, "peaks: {integer: number}", "the keys of the map are integers")
end)

test("apidoc: variants that give one field two types are a union of records", function()
  local function op(name, params)
    return {
      type = "object",
      properties = { op = { type = "string", const = name }, params = { ["$ref"] = "#/$defs/" .. params } },
    }
  end
  local records, unions = records_of({
    Job = {
      properties = { version = { type = "integer" } },
      oneOf = { op("stretch", "Stretch"), op("peaks", "Peaks") },
    },
    Same = { oneOf = { op("one", "Peaks"), op("two", "Peaks") } },
    Stretch = { type = "object", properties = { pitch = { type = "integer" } } },
    Peaks = { type = "object", properties = { block = { type = "integer" } } },
  })
  eq(
    records.JobStretch,
    { condition = 'self.op == "stretch"', fields = "op: string, params: Stretch, version: integer" },
    "a member of the union"
  )
  eq(records.JobPeaks.condition, 'self.op == "peaks"', "each variant is a member")
  eq(records.Job, nil, "no one record mixes the variants")
  eq(unions, { { name = "Job", doc = {}, members = { "JobStretch", "JobPeaks" } } }, "the union of the members")
  eq(records.Same.fields, "op: SameOp, params: Peaks", "variants that agree are one record with the enum of the tag")
end)
