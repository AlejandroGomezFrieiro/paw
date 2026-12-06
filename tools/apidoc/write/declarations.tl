-- The writer of the declarations of the runtime: for each module of
-- runtime/lua written in Teal, runtime/types/<the module's path>.d.tl. A
-- declaration keeps what the types of the module need: the records, the
-- enums and the aliases of types, with no comment, and the signature of each
-- function that the file defines as a field of its record. The bodies, the
-- local values and the comments go. A check that reads a declaration reads
-- a few lines for a module of thousands (docs/explanation/about-teal.md).
--
-- A module that does not end with `return` of one of its own records (a
-- view table, a function, a value) has no declaration: a check reads its
-- source.
local names = require("apidoc.names")

-- The parts of the Teal compiler (runtime/lua/tl.lua) that this file reads:
-- a node of the syntax tree, by the fields that each kind of node has.
local record Node is {Node}
  kind: string
  tk: string
  y: integer
  x: integer
  yend: integer
  var: Node
  vars: {Node}
  exps: {Node}
  value: Node
  newtype: Node
  def: Node
  typename: string
  fields: {string: Node}
  fn_owner: Node
  name: Node
  body: Node
end
local record SyntaxError
  msg: string
end
local record Compiler
  parse: function(string, string): Node, {SyntaxError}
end

local record Entry
  name: string
  text: string
  always: boolean
end

local compiler: Compiler

local record declarations
  --- A declaration of the module at `path` (a `.tl` file) from its
  --- `text`, or nil when the module has none.
  text: function(path: string, text: string): string
  --- The declaration file of the module at `path`.
  file: function(path: string): string
end

local KEPT_TYPES = {record = true, interface = true}

--- The file of the declaration of the module at `path`
--- (`runtime/lua/paw/axis.tl` is `runtime/types/paw/axis.d.tl`).
function declarations.file(path: string): string
  return (path:gsub("^runtime/lua/", "runtime/types/"):gsub("%.tl$", ".d.tl"))
end

local function lines_of(text: string): {string}
  local out: {string} = {}
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    out[#out + 1] = line
  end
  return out
end

-- A line without its comment, or nil when it is only a comment. A `--`
-- inside a text between quotes stays.
local function code_of(line: string): string
  if line:match("^%s*%-%-") then
    return nil
  end
  local at = 1
  while true do
    local found = line:find("%s%-%-", at)
    if not found then
      return line
    end
    local quotes = select(2, line:sub(1, found):gsub('"', ""))
    if quotes % 2 == 0 then
      return (line:sub(1, found - 1):gsub("%s+$", ""))
    end
    at = found + 1
  end
end

-- The lines `from` to `to` of `lines` without comments, and without the
-- blank lines at their ends. A generic type that a record gives under its
-- own name (`type Option<T> = Option<T>`) loses its parameters: a
-- declaration file does not resolve the instances of the other form.
local function code_lines(lines: {string}, from: integer, to: integer): {string}
  local out: {string} = {}
  for i = from, to do
    local code = code_of(lines[i])
    if code then
      out[#out + 1] = (code:gsub("^(%s*type [%w_]+)%b<>( = [%w_]+)%b<>%s*$", "%1%2"))
    end
  end
  while #out > 0 and out[#out]:match("^%s*$") do
    out[#out] = nil
  end
  return out
end

-- The text of the lines `from` to `to`, cut at column `x` of the line `to`.
local function until_column(lines: {string}, from: integer, to: integer, x: integer): string
  local cut: {string} = {}
  for i = from, to do
    cut[#cut + 1] = lines[i]
  end
  cut[#cut] = cut[#cut]:sub(1, x - 1)
  return table.concat(code_lines(cut, 1, #cut), " "):gsub("%s+", " "):gsub("%s+$", "")
end

-- The field of a record that a `function Owner.name(...)` or
-- `function Owner:name(...)` statement defines: `name: function(...)`.
local function field_of(statement: Node, lines: {string}, owner: string): string, string
  local header = until_column(lines, statement.y, statement.body.y, statement.body.x)
  local separator, name, rest = header:match("^function%s+[%w_]+([.:])([%w_]+)(.*)$")
  if not name then
    return nil
  end
  local generics = rest:match("^%b<>") or ""
  local arguments = rest:sub(#generics + 1)
  if separator == ":" then
    arguments = arguments:gsub("^%(%s*%)", "(self: " .. owner .. ")", 1)
    if not arguments:find("^%(self: ") then
      arguments = arguments:gsub("^%(", "(self: " .. owner .. ", ", 1)
    end
  end
  return name, name .. ": function" .. generics .. arguments
end

local function is_record(statement: Node): boolean
  local def = statement.kind == "local_type" and statement.value.newtype and statement.value.newtype.def
  return def and KEPT_TYPES[def.typename] or false
end

-- Whether `text` names the type `name`: after `name.`, or where a type goes.
local function uses(text: string, name: string): boolean
  return text:find("%f[%w_]" .. name .. "%.") ~= nil
    or text:find("[:<{|(,=]%s*" .. name .. "%f[^%w_]") ~= nil
    or text:find("%sis%s+" .. name .. "%f[^%w_]") ~= nil
end

-- Put `field` in the record at the end of `path` (`{"M", "Axis"}` is the
-- record `Axis` in the record `M`) in the lines `body` of the outer record,
-- unless it has a field of that name already.
local function add_field(body: {string}, path: {string}, name: string, field: string)
  local at = 1
  local finish: integer
  local indent = ""
  for step = 1, #path do
    if step > 1 then
      local found: integer
      for i = at + 1, finish - 1 do
        local pad = body[i]:match("^(%s*)record " .. path[step] .. "%f[^%w_]")
          or body[i]:match("^(%s*)interface " .. path[step] .. "%f[^%w_]")
        if pad then
          found, indent = i, pad
          break
        end
      end
      if not found then
        return
      end
      at = found
    end
    finish = nil
    for i = at + 1, #body do
      if body[i]:match("^" .. indent .. "end%s*$") then
        finish = i
        break
      end
    end
    if not finish then
      return
    end
  end
  local inner = (body[at + 1] and body[at + 1]:match("^(%s+)%S") and finish > at + 1) and body[at + 1]:match("^(%s+)")
    or indent .. "  "
  for i = at + 1, finish - 1 do
    if body[i]:match("^" .. inner .. name .. "%??:") then
      return
    end
  end
  table.insert(body, finish, inner .. field)
end

--- The declaration of a module, or nil when it has none.
function declarations.text(path: string, text: string): string
  compiler = compiler or (require as function(string): Compiler)("tl")
  local tree, errors = compiler.parse(text, path)
  if #errors > 0 then
    return nil
  end
  local last = tree[#tree]
  local returned = last and last.kind == "return" and #last.exps == 1 and last.exps[1].kind == "variable" and last.exps[1].tk
  if not returned then
    return nil
  end
  local lines = lines_of(text)
  local bodies: {string: {string}} = {}
  local places: {string: {string}} = {}
  for i, statement in ipairs(tree) do
    if is_record(statement) then
      local finish = statement.value.yend or (tree[i + 1] and tree[i + 1].y - 1) or #lines
      bodies[statement.var.tk] = code_lines(lines, statement.y, finish)
      places[statement.var.tk] = {statement.var.tk}
    end
  end
  if not bodies[returned] then
    return nil
  end
  for _, statement in ipairs(tree) do
    if statement.kind == "local_type" and not bodies[statement.var.tk] then
      local alias, target = lines[statement.y]:match("^local type ([%w_]+) = ([%w_.]+)%s*$")
      local place: {string} = {}
      for part in (target or ""):gmatch("[^.]+") do
        place[#place + 1] = part
      end
      if alias and bodies[place[1]] then
        places[alias] = place
      end
    end
  end
  for _, statement in ipairs(tree) do
    local owner = statement.kind == "record_function" and statement.fn_owner.kind == "type_identifier" and statement.fn_owner.tk
    local place = owner and places[owner]
    if place then
      local name, field = field_of(statement, lines, place[#place])
      if name then
        add_field(bodies[place[1]], place, name, field)
      end
    end
  end
  local entries: {Entry} = {}
  for i, statement in ipairs(tree) do
    local finish = tree[i + 1] and tree[i + 1].y - 1 or #lines
    if statement.kind == "local_type" then
      local body = bodies[statement.var.tk] or code_lines(lines, statement.y, statement.value.yend or finish)
      local def = statement.value.newtype and statement.value.newtype.def
      entries[#entries + 1] = {
        name = statement.var.tk,
        text = table.concat(body, "\n"),
        always = is_record(statement) or (def ~= nil and def.typename == "enum"),
      }
    elseif statement.kind == "local_declaration" and #statement.vars == 1 then
      local name, value = lines[statement.y]:match("^local ([%w_]+) = (require%b())%s*$")
      name = name or lines[statement.y]:match("^local ([%w_]+) = [%w_]+%.[%w_.]+%s*$")
      value = value or lines[statement.y]:match("^local [%w_]+ = ([%w_]+%.[%w_.]+)%s*$")
      if name and value then
        entries[#entries + 1] = {name = name, text = "local type " .. name .. " = " .. value}
      end
    end
  end
  local kept: {boolean} = {}
  for i, entry in ipairs(entries) do
    kept[i] = entry.always
  end
  local changed = true
  while changed do
    changed = false
    for i, entry in ipairs(entries) do
      for j, other in ipairs(entries) do
        if not kept[i] and kept[j] and uses(other.text, entry.name) then
          kept[i], changed = true, true
        end
      end
    end
  end
  local out: {string} = {"-- " .. names.HEADER, ""}
  for i, entry in ipairs(entries) do
    if kept[i] then
      out[#out + 1] = entry.text
    end
  end
  out[#out + 1] = ""
  out[#out + 1] = "return " .. returned
  out[#out + 1] = ""
  return table.concat(out, "\n")
end

return declarations
