-- The reader of the JSON Schema that the kernel gives of its data
-- (`paw.api.api_schema`, from the Rust types by schemars): a record for
-- each definition with properties and an enum for each definition of
-- string choices, with the Teal type of each field. A definition of one
-- plain value (`NestId`) has no record: a field of it has the Teal type
-- of the value.
--
-- The keyword `x-teal` on a field or a definition gives its Teal type: a
-- name that runtime/lua/paw/types/base.tl defines by hand (`Meta`).
local api = require("paw.api")
local model = require("apidoc.model")

local type Record = model.Record
local type Field = model.Field

--- A schema as JSON gives it. The keys that are not names in Teal
--- (`$ref`, `x-teal`, `enum`) are read through `Keys`.
local record Schema
  type: string | {string}
  description: string
  properties: {string: Schema}
  items: Schema
  prefixItems: {Schema}
  const: string
  anyOf: {Schema}
  oneOf: {Schema}
end

local record Keys
  ["$ref"]: string
  ["x-teal"]: string
  choices: {string}
  -- The schema of each value of a map, or true for any value.
  values: Schema | boolean
  --- The schema of each value of a map by the pattern of its keys:
  --- schemars gives a map with integer keys as `^\d+$` or `^-?\d+$`.
  patterns: {string: Schema}
end

local function keys(s: Schema): Keys
  local words = s as {string: string}
  return {
    ["$ref"] = words["$ref"],
    ["x-teal"] = words["x-teal"],
    choices = (s as {string: {string}})["enum"],
    values = (s as {string: Schema | boolean})["additionalProperties"],
    patterns = (s as {string: {string: Schema}})["patternProperties"],
  }
end

local INTEGER_KEYS: {string: boolean} = {
  ["^\\d+$"] = true,
  ["^-?\\d+$"] = true,
}

--- The schema of the values of a map whose keys are integers, which Lua
--- gets as integer keys; nil for any other schema.
local function integer_keyed(k: Keys): Schema
  local only: Schema = nil
  for pattern, values in pairs(k.patterns or {}) do
    if not INTEGER_KEYS[pattern] or only then
      return nil
    end
    only = values
  end
  return only
end

local record schema
  in_types: function(teal: string, where: string): string
end

-- The lines of a description.
local function lines(text: string): {string}
  local out: {string} = {}
  if text then
    for line in (text .. "\n"):gmatch("([^\n]*)\n") do
      out[#out + 1] = line
    end
  end
  return out
end

-- The string choices of a definition: its `enum`, or a `oneOf` of `const`s
-- and `enum`s (schemars puts the choices with no comment in one `enum`).
local function choices(s: Schema): {string}
  local listed = keys(s).choices
  if listed then
    return listed
  elseif s.oneOf then
    local out: {string} = {}
    for _, variant in ipairs(s.oneOf) do
      if variant.const then
        out[#out + 1] = variant.const
      elseif keys(variant).choices then
        for _, value in ipairs(keys(variant).choices) do
          out[#out + 1] = value
        end
      else
        return nil
      end
    end
    return out
  end
  return nil
end

local PLAIN: {string: string} = {
  integer = "integer",
  number = "number",
  boolean = "boolean",
  string = "string",
}

-- The Teal type of a schema; `defs` are the definitions by name.
local function teal_of(s: Schema, defs: {string: Schema}, where: string): string
  if (s as boolean | Schema) == true then
    return "any"
  end
  local k = keys(s)
  if k["x-teal"] then
    return k["x-teal"]
  elseif k["$ref"] then
    local name = k["$ref"]:match("^#/%$defs/(.+)$")
    local def = defs[name]
    if keys(def)["x-teal"] then
      return keys(def)["x-teal"]
    elseif def.properties or def.oneOf or choices(def) then
      return name
    end
    return teal_of(def, defs, where)
  end
  local alternatives = s.anyOf or s.oneOf
  if alternatives then
    local kept: {Schema} = {}
    for _, alternative in ipairs(alternatives) do
      if alternative.type ~= "null" then
        kept[#kept + 1] = alternative
      end
    end
    if #kept == 1 then
      return teal_of(kept[1], defs, where)
    end
    -- A choice of plain types is their union: `boolean | number | string`.
    local union: {string} = {}
    for i, alternative in ipairs(kept) do
      union[i] = PLAIN[alternative.type as string]
      if not union[i] or alternative.properties then
        error(where .. ": a choice of types has no Teal type: give it `x-teal`")
      end
    end
    return table.concat(union, " | ")
  end
  local kind = s.type
  if kind is {string} then
    kind = kind[1] ~= "null" and kind[1] or kind[2]
  end
  if kind == "array" and s.prefixItems then
    local items: {string} = {}
    for i, item in ipairs(s.prefixItems) do
      items[i] = teal_of(item, defs, where)
    end
    return "{" .. table.concat(items, ", ") .. "}"
  elseif kind == "array" then
    return "{" .. teal_of(s.items, defs, where) .. "}"
  end
  local values = k.values
  local by_integer = integer_keyed(k)
  if kind == "object" and by_integer then
    return "{integer: " .. teal_of(by_integer, defs, where) .. "}"
  elseif kind == "object" and values is Schema then
    return "{string: " .. teal_of(values, defs, where) .. "}"
  end
  local plain = PLAIN[kind as string]
  if not plain then
    error(where .. ": the JSON type `" .. tostring(kind) .. "` has no Teal type: give it `x-teal`")
  end
  return plain
end

-- The properties of a definition. A definition of a tagged union (serde's
-- `tag` on a flattened enum: `oneOf` of objects) has the properties of
-- each variant too, and its tag (a property that is a `const` in each
-- variant) is a field of an enum of the consts, named by the definition
-- and the tag: `Control` and `type` give `ControlType`. A variant that
-- wraps one type (`$ref` beside its tag) has the properties of that type
-- too. Gives the properties and the enums of the tags.
local function properties_of(name: string, def: Schema, defs: {string: Schema}): {string: Schema}, {model.SchemaEnum}
  local props: {string: Schema} = {}
  for field, property in pairs(def.properties or {}) do
    props[field] = property
  end
  local tags: {string: {string}} = {}
  local order: {string} = {}
  for _, variant in ipairs(def.oneOf or {}) do
    local ref = keys(variant)["$ref"]
    local wrapped = ref and defs[ref:match("^#/%$defs/(.+)$")]
    for field, property in pairs(wrapped and wrapped.properties or {}) do
      if not props[field] then
        props[field] = property
      end
    end
    for field, property in pairs(variant.properties or {}) do
      if property.const then
        if not tags[field] then
          tags[field] = {}
          order[#order + 1] = field
        end
        table.insert(tags[field], property.const)
      elseif not props[field] then
        props[field] = property
      end
    end
  end
  table.sort(order)
  local enums: {model.SchemaEnum} = {}
  for _, field in ipairs(order) do
    local enum_name = name .. field:sub(1, 1):upper() .. field:sub(2)
    enums[#enums + 1] = {name = enum_name, doc = {}, values = tags[field]}
    local tagged: Schema = {}
    (tagged as {string: string})["x-teal"] = enum_name
    props[field] = tagged
  end
  return props, enums
end

--- The properties of one variant of a `oneOf`: its own, and those of
--- the type that it wraps (`$ref` beside its tag).
local function variant_props(variant: Schema, defs: {string: Schema}): {string: Schema}
  local props: {string: Schema} = {}
  local ref = keys(variant)["$ref"]
  local wrapped = ref and defs[ref:match("^#/%$defs/(.+)$")]
  for field, property in pairs(wrapped and wrapped.properties or {}) do
    props[field] = property
  end
  for field, property in pairs(variant.properties or {}) do
    props[field] = property
  end
  return props
end

--- The field that tags each variant of the `oneOf` of `def` with a
--- `const`, when two variants give another field of one name two types
--- (the `params` of each `op` of a `BakeJob`). One record cannot hold
--- them, so the definition is a union of records, one for each variant.
--- Nil when one record holds the variants.
local function union_tag(def: Schema, defs: {string: Schema}, where: string): string
  local tag: string
  local seen: {string: string} = {}
  local conflict = false
  for _, variant in ipairs(def.oneOf or {}) do
    local own_tag: string
    for field, property in pairs(variant_props(variant, defs)) do
      if property.const then
        own_tag = field
      else
        local teal = teal_of(property, defs, where .. "." .. field)
        conflict = conflict or (seen[field] ~= nil and seen[field] ~= teal)
        seen[field] = teal
      end
    end
    if not own_tag or (tag and tag ~= own_tag) then
      return nil
    end
    tag = own_tag
  end
  return conflict and tag or nil
end

--- The record of the field `field` of `property`.
local function field_of(field: string, property: Schema, defs: {string: Schema}, where: string): Field
  return {name = field, teal = teal_of(property, defs, where .. "." .. field), doc = lines(property.description)}
end

--- The fields of `props`, sorted by name.
local function fields_of(props: {string: Schema}, defs: {string: Schema}, where: string): {Field}
  local names: {string} = {}
  for field in pairs(props) do
    names[#names + 1] = field
  end
  table.sort(names)
  local fields: {Field} = {}
  for i, field in ipairs(names) do
    fields[i] = field_of(field, props[field], defs, where)
  end
  return fields
end

--- The records of a union (see `union_tag`): for each variant, the record
--- of the definition's own properties and the variant's, named by the
--- definition and the value of the tag (`BakeJob` and `stretch` give
--- `BakeJobStretch`), with a `where` on the tag. Gives the records and the
--- union.
local function union_of(name: string, def: Schema, tag: string, defs: {string: Schema}): {Record}, model.SchemaUnion
  local records: {Record} = {}
  local union: model.SchemaUnion = {name = name, doc = lines(def.description), members = {}}
  for _, variant in ipairs(def.oneOf) do
    local props: {string: Schema} = {}
    for field, property in pairs(def.properties or {}) do
      props[field] = property
    end
    local value: string
    for field, property in pairs(variant_props(variant, defs)) do
      if field == tag then
        value = property.const
        props[field] = {type = "string"}
      else
        props[field] = property
      end
    end
    local member = name .. value:sub(1, 1):upper() .. value:sub(2)
    records[#records + 1] = {
      name = member,
      doc = lines(variant.description),
      fields = fields_of(props, defs, member),
      condition = string.format("self.%s == %q", tag, value),
    }
    union.members[#union.members + 1] = member
  end
  return records, union
end

--- The records, the enums and the unions of the definitions `defs`, each
--- sorted by name.
local function records_of(defs: {string: Schema}): {Record}, {model.SchemaEnum}, {model.SchemaUnion}
  local names: {string} = {}
  for name in pairs(defs) do
    names[#names + 1] = name
  end
  table.sort(names)
  local records: {Record} = {}
  local enums: {model.SchemaEnum} = {}
  local unions: {model.SchemaUnion} = {}
  for _, name in ipairs(names) do
    local def = defs[name]
    local values = choices(def)
    local tag = not values and union_tag(def, defs, name)
    if keys(def)["x-teal"] then
      -- paw/types/base.tl defines it by hand.
    elseif values then
      enums[#enums + 1] = {name = name, doc = lines(def.description), values = values}
    elseif tag then
      local members, union = union_of(name, def, tag, defs)
      for _, record in ipairs(members) do
        records[#records + 1] = record
      end
      unions[#unions + 1] = union
    elseif def.properties or def.oneOf then
      local props, tags = properties_of(name, def, defs)
      for _, enum in ipairs(tags) do
        enums[#enums + 1] = enum
      end
      local record: Record = {name = name, doc = lines(def.description), fields = {}}
      local fields: {string} = {}
      for field in pairs(props) do
        fields[#fields + 1] = field
      end
      table.sort(fields)
      for _, field in ipairs(fields) do
        local property = props[field]
        local f: Field = {
          name = field,
          teal = teal_of(property, defs, name .. "." .. field),
          doc = lines(property.description),
        }
        record.fields[#record.fields + 1] = f
      end
      records[#records + 1] = record
    end
  end
  table.sort(enums, function(a: model.SchemaEnum, b: model.SchemaEnum): boolean return a.name < b.name end)
  table.sort(records, function(a: Record, b: Record): boolean return a.name < b.name end)
  return records, enums, unions
end

--- The value of the JSON text that the function `name` of `paw.api` gives.
local function decoded(name: string): any
  local json = ((api as {string: any})[name] as function(): string)()
  local value, err = api.json_decode(json)
  if err then
    error("paw.api." .. name .. ": " .. err)
  end
  return value
end

--- The records, the enums and the unions of the definitions `defs` of a
--- schema, each sorted by name.
function schema.of(defs: {string: Schema}): model.Schema
  local records, enums, unions = records_of(defs)
  return {records = records, enums = enums, unions = unions}
end

--- The records, the enums and the unions of the kernel's schema, each
--- sorted by name.
function schema.read(): model.Schema
  local json = api.api_schema()
  local value, err = api.json_decode(json)
  if err then
    error("paw.api.api_schema: " .. err)
  end
  return schema.of(value as {string: Schema})
end

--- The words of Teal that name no type of paw.types.
local BUILTIN: {string: boolean} = {
  any = true,
  boolean = true,
  integer = true,
  ["nil"] = true,
  number = true,
  string = true,
}

--- A Teal type of the schema as a module that requires paw.types names it:
--- `Clip | integer` is `types.Clip | integer`. A function type has
--- parameter names, and no word-by-word rewrite can tell them from type
--- names, so it is refused: the message names the alias to add.
local function in_types(teal: string, where: string): string
  if teal:match("%f[%w_]function%f[^%w_]") then
    error(
      where
        .. ": `x-teal` gives the function type `"
        .. teal
        .. "`, which a signature cannot hold. Add a named alias of it to runtime/lua/paw/types/base.tl"
        .. " (a `type Name = "
        .. teal
        .. "` and a `type Name = Name` line in `Types`), and give `x-teal` the name `Name`"
    )
  end
  return (
    teal:gsub("[%a_][%w_]*", function(word: string): string return BUILTIN[word] and word or "types." .. word end)
  )
end

--- A schema says that its value may be nil (`Option<T>`). The schema
--- `true` (any JSON value) is not optional: Teal's `any` holds nil.
local function nullable(s: Schema): boolean
  if (s as boolean | Schema) == true then
    return false
  end
  local kinds = s.type
  if kinds is {string} then
    for _, kind in ipairs(kinds) do
      if kind == "null" then
        return true
      end
    end
  end
  for _, alternative in ipairs(s.anyOf or s.oneOf or {}) do
    if alternative.type == "null" then
      return true
    end
  end
  return false
end

--- The Teal type of a result: `nil` for a unit (`()`).
local function result_of(s: Schema, defs: {string: Schema}, where: string): string
  if (s as boolean | Schema) ~= true and s.type == "null" then
    return "nil"
  end
  return in_types(teal_of(s, defs, where), where)
end

schema.in_types = in_types

--- A typed function as `paw.api.api_functions` gives it.
local record Signature
  record Param
    name: string
    rust: string
    schema: Schema
  end
  name: string
  doc: {string}
  params: {Param}
  returns: {Schema}
end

--- The typed functions of `paw.api` (`functions!` in crates/paw-core/src/api/),
--- by name: their arguments and results from their Rust types, and their
--- doc comments. A doc line `@type function(...)` gives a form.
function schema.functions(): {string: model.KernelFunction}
  local defs = decoded("api_schema") as {string: Schema}
  local out: {string: model.KernelFunction} = {}
  for _, s in ipairs(decoded("api_functions") as {Signature}) do
    local f: model.KernelFunction = {name = s.name, params = {}, doc = {}, forms = {}}
    for _, line in ipairs(s.doc) do
      local form = line:match("^@type%s+(function.+)$")
      if form then
        f.forms[#f.forms + 1] = form
      else
        f.doc[#f.doc + 1] = line
      end
    end
    for i, p in ipairs(s.params) do
      local where = s.name .. "(" .. p.name .. ")"
      f.params[i] = {
        name = p.name,
        type = {kind = "named", text = p.rust},
        teal = in_types(teal_of(p.schema, defs, where), where),
        optional = nullable(p.schema),
      }
    end
    local results: {string} = {}
    for i, r in ipairs(s.returns) do
      results[i] = result_of(r, defs, s.name .. " result " .. i)
    end
    f.returns = table.concat(results, ", ")
    out[s.name] = f
  end
  return out
end

--- A constant of `paw.api.api_consts`.
local record Constant
  name: string
  doc: string
  schema: Schema
  value: any
end

--- The constants of the Rust source that Teal reads
--- (runtime/lua/paw/types/consts.tl), with the records and enums that
--- their types name.
function schema.consts(): model.Consts
  local given = decoded("api_consts") as {string: any}
  local defs = (given["$defs"] or {}) as {string: Schema}
  local records, enums = records_of(defs)
  local out: model.Consts = {records = records, enums = enums, constants = {}}
  for _, c in ipairs(given.constants as {Constant}) do
    out.constants[#out.constants + 1] = {
      name = c.name,
      doc = c.doc,
      teal = teal_of(c.schema, defs, c.name),
      value = c.value,
    }
  end
  return out
end

return schema
