--- The writer of runtime/types/paw/types/schema.d.tl, the one copy of the
--- schema in Teal: the records and enums of the kernel's schema (`paw.api.api_schema`, from the Rust types), and the
--- interface `Types` that runtime/lua/paw/types.tl extends, so that each is
--- `types.Name`. A Teal type that the schema gives by `x-teal` names a
--- record that paw/types/base.tl defines by hand.
local model = require("apidoc.model")
local names = require("apidoc.names")

local PATH = "runtime/types/paw/types/schema.d.tl"

local BUILTIN: {string: boolean} = {
  any = true,
  boolean = true,
  integer = true,
  ["nil"] = true,
  number = true,
  string = true,
}

local function doc(out: {string}, lines: {string}, pad: string)
  for _, line in ipairs(lines) do
    out[#out + 1] = pad .. "---" .. (line == "" and "" or " " .. line)
  end
end

--- A Teal type of the schema with each name that this file does not define
--- taken from paw/types/base.tl: `string | NestPart` is `string | base.NestPart`.
local function qualified(teal: string, defined: {string: boolean}): string
  return (
    teal:gsub(
      "[%a_][%w_]*",
      function(word: string): string
        if BUILTIN[word] or defined[word] then
          return word
        end
        return "base." .. word
      end
    )
  )
end

local function text(m: model.Model): string
  local defined: {string: boolean} = {}
  for _, enum in ipairs(m.schema.enums) do
    defined[enum.name] = true
  end
  for _, record in ipairs(m.schema.records) do
    defined[record.name] = true
  end
  for _, union in ipairs(m.schema.unions) do
    defined[union.name] = true
  end
  local out: {string} = {
    "-- " .. names.HEADER,
    "-- Made from paw.api.api_schema, the schema of the Rust types that read and",
    "-- write the data of `paw.api`: change the Rust types. runtime/lua/paw/types.tl",
    "-- gives each record and enum as `types.Name`.",
    "",
    'local type base = require("paw.types.base")',
    "",
    "local record schema",
  }
  local aliases: {string} = {}
  for _, enum in ipairs(m.schema.enums) do
    out[#out + 1] = ""
    doc(out, enum.doc, "  ")
    out[#out + 1] = "  enum " .. enum.name
    for _, value in ipairs(enum.values) do
      out[#out + 1] = "    " .. string.format("%q", value)
    end
    out[#out + 1] = "  end"
    aliases[#aliases + 1] = enum.name
  end
  for _, record in ipairs(m.schema.records) do
    out[#out + 1] = ""
    doc(out, record.doc, "  ")
    out[#out + 1] = "  record " .. record.name .. (record.condition and " where " .. record.condition or "")
    for _, f in ipairs(record.fields) do
      doc(out, f.doc, "    ")
      local name = names.KEYWORDS[f.name] and '["' .. f.name .. '"]' or f.name
      out[#out + 1] = "    " .. name .. ": " .. qualified(f.teal, defined)
    end
    out[#out + 1] = "  end"
    aliases[#aliases + 1] = record.name
  end
  for _, union in ipairs(m.schema.unions) do
    out[#out + 1] = ""
    doc(out, union.doc, "  ")
    out[#out + 1] = "  type " .. union.name .. " = " .. table.concat(union.members, " | ")
    aliases[#aliases + 1] = union.name
  end
  out[#out + 1] = ""
  out[#out + 1] = "  --- Each record and enum of this file, as `paw.types` gives it."
  out[#out + 1] = "  interface Types"
  for _, name in ipairs(aliases) do
    out[#out + 1] = "    type " .. name .. " = " .. name
  end
  out[#out + 1] = "  end"
  out[#out + 1] = "end"
  out[#out + 1] = ""
  out[#out + 1] = "return schema"
  out[#out + 1] = ""
  return table.concat(out, "\n")
end

local writer: model.Writer = {path = PATH, text = text}

return writer
