--- The writer of runtime/lua/paw/types/consts.tl: the constants of the Rust
--- source that Teal reads (`paw.api.api_consts`), with their values, and the
--- records and enums that their types name. Git keeps the file, because the
--- build of paw reads it.
local model = require("apidoc.model")
local names = require("apidoc.names")

local PATH = "runtime/lua/paw/types/consts.tl"

local function doc(out: {string}, lines: {string}, pad: string)
  for _, line in ipairs(lines) do
    out[#out + 1] = pad .. "---" .. (line == "" and "" or " " .. line)
  end
end

local function key(name: string): string
  return names.KEYWORDS[name] and '["' .. name .. '"]' or name
end

--- A JSON value as a Lua literal: a table's keys sorted, a list in order.
local function literal(value: any, pad: string): string
  if value is string then
    return string.format("%q", value)
  elseif value is number or value is boolean then
    return tostring(value)
  elseif value is {any: any} then
    local inner = pad .. "  "
    local items: {string} = {}
    if #(value as {any}) > 0 then
      for _, item in ipairs(value as {any}) do
        items[#items + 1] = inner .. literal(item, inner) .. ","
      end
    else
      local fields: {string} = {}
      for field in pairs(value as {string: any}) do
        fields[#fields + 1] = field
      end
      table.sort(fields)
      for _, field in ipairs(fields) do
        items[#items + 1] = inner .. key(field) .. " = " .. literal((value as {string: any})[field], inner) .. ","
      end
    end
    if #items == 0 then
      return "{}"
    end
    return "{\n" .. table.concat(items, "\n") .. "\n" .. pad .. "}"
  end
  error("consts.tl: a constant holds a value that is not JSON")
end

local function text(m: model.Model): string
  local c = m.consts
  local out: {string} = {
    "-- " .. names.HEADER,
    "-- Made from paw.api.api_consts, the constants of the Rust source that Teal",
    "-- reads: change them in Rust.",
    "",
    "local record consts",
  }
  for _, enum in ipairs(c.enums) do
    doc(out, enum.doc, "  ")
    out[#out + 1] = "  enum " .. enum.name
    for _, value in ipairs(enum.values) do
      out[#out + 1] = "    " .. string.format("%q", value)
    end
    out[#out + 1] = "  end"
    out[#out + 1] = ""
  end
  for _, record in ipairs(c.records) do
    doc(out, record.doc, "  ")
    out[#out + 1] = "  record " .. record.name
    for _, f in ipairs(record.fields) do
      doc(out, f.doc, "    ")
      out[#out + 1] = "    " .. key(f.name) .. ": " .. f.teal
    end
    out[#out + 1] = "  end"
    out[#out + 1] = ""
  end
  for i, constant in ipairs(c.constants) do
    doc(out, {constant.doc}, "  ")
    out[#out + 1] = "  " .. constant.name .. ": " .. constant.teal
    if i < #c.constants then
      out[#out + 1] = ""
    end
  end
  out[#out + 1] = "end"
  out[#out + 1] = ""
  for _, constant in ipairs(c.constants) do
    out[#out + 1] = "consts." .. constant.name .. " = " .. literal(constant.value, "")
    out[#out + 1] = ""
  end
  out[#out + 1] = "return consts"
  out[#out + 1] = ""
  return table.concat(out, "\n")
end

local writer: model.Writer = {path = PATH, text = text}

return writer
