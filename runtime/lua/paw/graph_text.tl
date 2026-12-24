--- The part graph of a part as chain text, edited as a buffer:
--- `:e paw://part/<name>/devices` shows the file of the part (its head and
--- inserts, its sends, its MIDI output and the wires into it), then the
--- wires that leave it and its default output. `:w` gives the text to the
--- kernel, which applies it as one undo step and says what changed. The
--- buffer guards a stale text itself: it refuses `:w` when the part graph
--- changed after the buffer was read, and `:w!` applies the text anyway. A text
--- with an error changes nothing, and the quickfix list has each error.
--- The language server of the chain language checks the buffer with the
--- lanes and the outside ends of the part (extensions/chainlsp).
---
--- `:checkhealth parts` names the parts that cannot be read, the wires of the
--- files of the parts that name no part of the project, and the routes that
--- are left out because they make a loop.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local part_names = require("paw.part_names")

local api = paw.api
local tb = paw.textbuf
local A = paw.address

local record M
  --- The pattern of the name of a buffer of a part graph.
  PATTERN: string
  --- What a part graph buffer is of: a part by its name (`Kick#3` when
  --- two parts have the name), `master`, or its place in the list of
  --- parts. Nil and why when there is no such part.
  part: function(which: string): integer, string
  --- The name of the buffer of the part graph of part `id`.
  address: function(id: integer): string
  --- The part of the buffer `name`, if it is a buffer of a part graph.
  part_of_buffer: function(name: string): integer
end
M.PATTERN = "^paw://part/(.+)/devices$"

local decode, encode = A.decode, A.encode

--- The parts that have the name `name`.
local function named(name: string): {integer}
  local out: {integer} = {}
  for _, id in ipairs(api.part_list({all = true})) do
    if api.part_get(id).name == name then
      out[#out + 1] = id
    end
  end
  return out
end

function M.part(which: string): integer, string
  if which == "master" then
    return paw.master.id
  end
  local name = decode(which)
  local found = named(name)
  if #found == 1 then
    return found[1]
  elseif #found > 1 then
    return nil,
      string.format("two parts are called \"%s\": write the id after the name, as %s#%d", name, name, found[1])
  end
  local base, id = name:match("^(.*)#(%d+)$")
  local n = math.tointeger(tonumber(id))
  if n then
    for _, other in ipairs(named(base)) do
      if other == n then
        return n
      end
    end
  end
  local parts = api.part_list({all = true})
  local place = math.tointeger(tonumber(which))
  if place and parts[place] then
    return parts[place]
  end
  local found_part, err = part_names.find(name)
  if found_part then
    return found_part
  end
  return nil, err .. ": paw://part/<name>/devices takes the name of a part, or master"
end

function M.address(id: integer): string
  if id == paw.master.id then
    return "paw://part/master/devices"
  end
  local name = api.part_get(id).name
  if #named(name) > 1 then
    name = name .. "#" .. id
  end
  return "paw://part/" .. encode(name) .. "/devices"
end

function M.part_of_buffer(name: string): integer
  local which = name:match(M.PATTERN)
  return which and (M.part(which))
end

--- A line of the text.
local record Line is contracts.TextItem
  text: string
end

--- What a line reads as: its text. The kernel reads the whole text.
local record Fields
  text: string
end

--- The text of the buffer, each line at its row: the lines that changes
--- leave out (the blank ones) are blank, so that each error has its line.
local function text_of(changes: contracts.TextChanges<Fields>): string
  local rows: {string} = {}
  local last = 0
  for _, line in ipairs(changes.lines) do
    rows[line.row] = line.fields.text
    last = math.max(last, line.row)
  end
  local out: {string} = {}
  for row = 1, last do
    out[row] = rows[row] or ""
  end
  return table.concat(out, "\n") .. "\n"
end

--- Put the errors of a refused text in the quickfix list.
local function show_errors(name: string, applied: types.GraphApplied)
  local entries: {paw.qf.Item} = {}
  for _, d in ipairs(applied.diagnostics) do
    if d.severity == "error" then
      entries[#entries + 1] = {
        location = {uri = name, selector = {line = d.line, col = d.column}},
        text = d.message,
        level = "error",
        source = "chain",
      }
    end
  end
  paw.qf.set(entries, {title = name, source = "chain"})
end

--- The message of a refused text: the buffer and the line of its first error.
local function refusal(name: string, applied: types.GraphApplied): string
  for _, d in ipairs(applied.diagnostics) do
    if d.severity == "error" then
      return string.format("%s:%d: %s; nothing changed", name, d.line, d.message)
    end
  end
  return name .. ": " .. applied.message
end

tb.kind(
  "devices",
  {
    pattern = M.PATTERN,
    gutter = false,
    title = function(ctx: contracts.TextContext): string
      local id = M.part(ctx.args[1])
      return id and "Part graph of " .. api.part_get(id).name or "Part graph"
    end,
    hint = "edit the part graph and `:w` · each wire goes to the part of its `to` end · `-` the parts",
    read = function(ctx: contracts.TextContext): {Line}, string
      local id, err = M.part(ctx.args[1])
      if not id then
        return nil, err
      end
      local out: {Line} = {}
      for line in api.part_graph_text(id):gmatch("([^\n]*)\n") do
        out[#out + 1] = {id = #out + 1, text = line}
      end
      return out
    end,
    format = function(item: Line): {string} return {item.text} end,
    parse = function(text: string): Fields, string return {text = text} end,
    parent = function(): string return "paw://parts" end,
    plan = function(changes: contracts.TextChanges<Fields>, ctx: contracts.TextContext): {contracts.PlanStep}, string
      local id, err = M.part(ctx.args[1])
      if not id then
        return nil, err
      end
      local text = text_of(changes)
      local dry = api.part_graph_apply(id, text, {dry_run = true, force = true, losses = true})
      if dry.refused then
        show_errors(ctx.target, dry)
        return nil, refusal(ctx.target, dry)
      end
      if #dry.changes == 0 then
        return {}, dry.message
      end
      local steps: {contracts.PlanStep} = {}
      for _, change in ipairs(dry.changes) do
        steps[#steps + 1] = {text = change}
      end
      for _, loss in ipairs(dry.losses) do
        steps[#steps + 1] = {text = loss, loss = true}
      end
      steps[#steps + 1] = {
        text = "apply " .. ctx.target,
        quiet = true,
        run = function()
          local applied = api.part_graph_apply(id, text, {force = true})
          if applied.refused then
            show_errors(ctx.target, applied)
            error(refusal(ctx.target, applied), 0)
          end
        end,
      }
      return steps
    end,
  } as contracts.TextKind<Line, Fields>
)

A.scheme(
  "part/devices",
  {
    resolve = function(uri: string): A.Thing
      local id = M.part_of_buffer(uri)
      return id and {id = id} as A.Thing or nil
    end,
    go = function(location: contracts.Location): boolean
      local at = location.selector and location.selector.line
      return tb.open(location.uri, {at = at}) ~= nil
    end,
    where = function(location: contracts.Location): string
      local line = location.selector and location.selector.line
      return location.uri .. (line and ":" .. line or "")
    end,
  }
)

--- Each part that is left out of the project, and each wire of the file of
--- a part that names no part of the project, and each route that makes a loop.
paw.health.register(
  "parts",
  function(h: contracts.Health)
    for _, part in ipairs(api.project_left_out()) do
      h.warn(
        string.format("%s is left out of the project: %s", part.name, part.error),
        {
          "put the file right, type `:w` to keep your edits, then `:e!` opens the project with the part",
          "until then, a save keeps " .. part.folder .. " and what the other parts send to it",
        }
      )
    end
    local routes = api.project_routes_left_out()
    for _, route in ipairs(routes) do
      h.warn(route)
    end
    local found = #routes
    for _, id in ipairs(api.part_list({all = true})) do
      local part = api.part_get(id)
      for _, line in ipairs(part.graph and part.graph.unresolved or {}) do
        found = found + 1
        h.warn(
          string.format("%s: %s names no part of the project and plays nothing", part.name, line),
          {"fix or delete the line in " .. M.address(id), "a part that was renamed outside paw takes its old name back"}
        )
      end
    end
    if found == 0 then
      h.ok("each wire of the files of the parts names a part of the project")
    end
  end,
  {desc = "The parts that cannot be read, and the wires of the files of the parts"}
)

return M
