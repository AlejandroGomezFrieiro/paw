--- The stack of a MIDI clip or of a MIDI lane as a recipe, edited as a
--- buffer: `:clip.recipe` opens `paw://clip/<id>/recipe` or
--- `paw://lane/<id>/recipe`. Each line is one entry in the words of the
--- chain language (`quantize grid=1/16 strength=60%`), top to bottom, and
--- `off` before the kind turns an entry off. `:w` gives the whole stack to
--- the clip or the lane as one undo step. A text with an error changes
--- nothing, and the quickfix list has each line that does not read.
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local stack = require("paw.views.stack")

local api = paw.api
local tb = paw.textbuf

local record M
  --- The pattern of the name of a recipe buffer.
  PATTERN: string
  --- The name of the recipe buffer of `owner`.
  address: function(owner: stack.Owner): string
  --- The owner of the recipe buffer `kind`/`id`, or nil and why.
  owner: function(kind: string, id: string): stack.Owner, string
end
M.PATTERN = "^paw://(%a+)/(%d+)/recipe$"

function M.address(owner: stack.Owner): string
  return string.format("paw://%s/%d/recipe", owner.kind, owner.id)
end

function M.owner(kind: string, id: string): stack.Owner, string
  local n = math.tointeger(tonumber(id))
  if kind == "clip" then
    local ok, c = pcall(api.clip_get, n) as (boolean, types.Clip)
    if not ok or not c then
      return nil, "no clip " .. id
    end
    if c.kind ~= "midi" then
      return nil, "only MIDI clips have modifiers: " .. c.name .. " is a clip of " .. c.kind
    end
    return {kind = "clip", id = n, part = c.part}
  elseif kind == "lane" then
    for _, part in ipairs(api.part_list({all = true})) do
      for _, lane in ipairs(paw.lanes.clip_lanes(part)) do
        if lane.id == n then
          if lane.kind ~= "midi" then
            return nil, "only MIDI lanes have modifiers: " .. lane.name .. " holds clips of " .. tostring(lane.kind)
          end
          return {kind = "lane", id = n, part = part}
        end
      end
    end
    return nil, "no clip lane " .. id
  end
  return nil, "a recipe is of a clip or of a lane: paw://clip/<id>/recipe, paw://lane/<id>/recipe"
end

--- A line of the text.
local record Line is contracts.TextItem
  text: string
end

local record Fields
  text: string
end

--- The text of the buffer, each line at its row, so that each error has
--- its line.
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

--- Put the lines that do not read in the quickfix list.
local function show_errors(name: string, errors: {types.RecipeError})
  local entries: {paw.qf.Item} = {}
  for _, e in ipairs(errors) do
    entries[#entries + 1] = {
      location = {uri = name, selector = {line = e.line, col = 1}},
      text = e.message,
      level = "error",
      source = "recipe",
    }
  end
  paw.qf.set(entries, {title = name, source = "recipe"})
end

local function plural(n: integer): string
  return n == 1 and "1 modifier" or n .. " modifiers"
end

tb.kind(
  "recipe",
  {
    pattern = M.PATTERN,
    gutter = false,
    direct = true,
    title = function(ctx: contracts.TextContext): string
      local owner = M.owner(ctx.args[1], ctx.args[2])
      return owner and "Recipe of " .. stack.name(owner) or "Recipe"
    end,
    hint = "one modifier on each line, `off` before one turns it off · `:w` sets the stack",
    read = function(ctx: contracts.TextContext): {Line}, string
      local owner, err = M.owner(ctx.args[1], ctx.args[2])
      if not owner then
        return nil, err
      end
      local out: {Line} = {}
      local text = api.modifier_recipe(stack.entries(owner))
      for line in text:gmatch("([^\n]*)\n") do
        out[#out + 1] = {id = #out + 1, text = line}
      end
      return out
    end,
    format = function(item: Line): {string} return {item.text} end,
    parse = function(text: string): Fields, string return {text = text} end,
    plan = function(changes: contracts.TextChanges<Fields>, ctx: contracts.TextContext): {contracts.PlanStep}, string
      local owner, err = M.owner(ctx.args[1], ctx.args[2])
      if not owner then
        return nil, err
      end
      local read = api.modifier_recipe_read(text_of(changes))
      if not read.entries then
        show_errors(ctx.target, read.errors)
        local first = read.errors[1]
        return nil, string.format("%s:%d: %s; nothing changed", ctx.target, first.line, first.message)
      end
      local entries = read.entries
      if api.modifier_recipe(entries) == api.modifier_recipe(stack.entries(owner)) then
        return {}, stack.name(owner) .. ": the stack is the same"
      end
      return {
        {
          text = string.format("%s: %s from the recipe", stack.name(owner), plural(#entries)),
          run = function() stack.set(owner, entries) end,
        },
      }
    end,
  } as contracts.TextKind<Line, Fields>
)

paw.command(
  "clip.recipe",
  function(): paw.commands.Result
    local owner, why: stack.Owner, string
    if paw.ui.focused == "stack" then
      owner = stack.owner()
    else
      owner, why = stack.here()
    end
    if not owner then
      paw.notify(why or "no stack here", "warn")
      return
    end
    tb.open(M.address(owner))
  end,
  {desc = "Edit the modifiers of the clip, or of the lane, at the cursor as text: one on each line, `:w` sets them"}
)

return M
