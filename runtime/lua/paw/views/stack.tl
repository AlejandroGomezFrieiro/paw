local api = require("paw.api")
local util = require("paw.util")
local modifiers = require("paw.modifiers")
local selection = require("paw.selection")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type KeymapModule = require("paw.keymap")

local type Modifier = types.Modifier
local type Stack = modifiers.Stack
local type Buf = contracts.Buf

--- What holds a stack: a MIDI clip, or a MIDI lane of a part.
local enum OwnerKind
  "clip"
  "lane"
end

--- A stack's owner: a clip by its id, or a lane by its id and its part.
local record Owner
  kind: OwnerKind
  id: integer
  part: integer
end

--- A row of the panel: the heading of entry `entry`, or its value
--- `field`, or (with no entry) the row that adds an entry.
local record Row
  entry: integer
  field: string
end

--- The register of a cut or yanked entry.
local record Taken is KeymapModule.Register
  entries: Stack
end

local record Panel is contracts.View
  --- The row of the cursor, from 1.
  row: integer
  --- The owner that the panel follows, when the keyboard is elsewhere.
  followed: Owner
  --- The owner that `\p` pinned, or nil.
  pin: Owner
end

--- The stack panel: the modifiers of a MIDI clip, or of a MIDI lane, as
--- rows (paw/modifiers.tl). Each entry has a heading, then a row for each
--- of its values, as the inspector has a heading for each device and a row
--- for each parameter (paw/views/inspector.tl). The last row adds an entry.
---
--- The panel follows the clip under the cursor of the arrange view, the
--- clip of the piano roll, or the lane row of the cursor, whose stack runs
--- after the stack of each clip of the lane. On a part with one clip lane,
--- the part row off a clip stands for that lane. `\p` pins it. Each key that
--- changes the stack is one undo step and says what it did.
---
--- `<leader>cs` shows or hides it, `<leader>ca` adds an entry and
--- `<leader>cA` renders the whole stack of the clip. `:clip.recipe` edits
--- the same stack as text (paw/views/stack_recipe.tl).
local record M
  type Owner = Owner
  type Row = Row
  --- The owner of the stack that the cursor is on, or nil and why.
  here: function(): Owner, string
  --- The owner of the panel: pinned, or what it follows.
  owner: function(): Owner
  --- The entries of `owner`'s stack, or nil when it is gone.
  entries: function(owner: Owner): Stack
  --- Give `owner` the stack `stack`: one undo step.
  set: function(owner: Owner, stack: Stack)
  --- The name of `owner` for a message: `riff`, `the lane Notes`.
  name: function(owner: Owner): string
  --- The rows of the panel.
  rows: function(): {Row}
  --- Show the picker of kinds and add the kind chosen to `owner` after
  --- entry `after` (at the end when nil).
  add: function(owner: Owner, after?: integer)
  view: Panel
end

local view: Panel = {row = 1, focusable = true}
M.view = view

--- The clip lane `lane` of part `part`, or nil.
local function lane_of(part: integer, lane: integer): types.ClipLane
  for _, l in ipairs(paw.lanes.clip_lanes(part)) do
    if l.id == lane then
      return l
    end
  end
end

--- The one clip lane of part `part` when it has one and it holds MIDI
--- clips, else nil. On such a part the lane has no row of its own, so
--- the part row stands for it.
local function only_midi_lane(part: integer): types.ClipLane
  local lanes = paw.lanes.clip_lanes(part)
  if #lanes == 1 and lanes[1].kind == "midi" then
    return lanes[1]
  end
end

--- The owner of the MIDI clip `id`, or nil and why.
local function clip_owner(id: integer): Owner, string
  local c = api.clip_get(id)
  if c.kind ~= "midi" then
    return nil, "only MIDI clips have modifiers: " .. c.name .. " is a clip of " .. c.kind
  end
  return {kind = "clip", id = id, part = c.part}
end

M.here = function(): Owner, string
  local editor = paw.editor.focused()
  if editor then
    local shown = editor:clip()
    if not shown then
      return nil, "the editor shows no clip"
    end
    return clip_owner(shown.id)
  end
  local part = paw.cursor.part_id()
  local source = paw.cursor.source()
  if part and source then
    local lane = lane_of(part, source)
    if lane and lane.kind ~= "midi" then
      return nil, "only MIDI lanes have modifiers: " .. lane.name .. " holds clips of " .. tostring(lane.kind)
    end
    return lane and {kind = "lane", id = source, part = part} or nil, "no lane at the cursor"
  end
  local clip = paw.cursor.clip()
  if clip then
    return clip_owner(clip.id)
  end
  local only = part and only_midi_lane(part)
  if only then
    return {kind = "lane", id = only.id, part = part}
  end
  return nil, "no clip under the cursor: put it on a MIDI clip, or on a lane row (`:lane.show`)"
end

M.entries = function(owner: Owner): Stack
  if owner.kind == "clip" then
    local ok, c = pcall(api.clip_get, owner.id) as (boolean, types.Clip)
    return ok and (c.modifiers or {}) or nil
  end
  local lane = lane_of(owner.part, owner.id)
  return lane and (lane.modifiers or {}) or nil
end

M.name = function(owner: Owner): string
  if owner.kind == "clip" then
    local ok, c = pcall(api.clip_get, owner.id) as (boolean, types.Clip)
    return ok and c.name or "the clip"
  end
  local lane = lane_of(owner.part, owner.id)
  return "the lane " .. (lane and lane.name or "")
end

M.set = function(owner: Owner, stack: Stack)
  if owner.kind == "clip" then
    api.clip_set(owner.id, {modifiers = stack})
  else
    api.lane_set(owner.id, {modifiers = stack})
  end
end

--- Whether `owner` still has a stack: its clip or lane is there.
local function alive(owner: Owner): boolean
  return owner ~= nil and M.entries(owner) ~= nil
end

M.owner = function(): Owner
  if alive(view.pin) then
    return view.pin
  end
  view.pin = nil
  if paw.ui.focused ~= "stack" then
    view.followed = (M.here())
  end
  return alive(view.followed) and view.followed or nil
end

--- The kinds of modifier by name, as the kernel lists them now.
local function kinds(): {string: types.KindInfo}
  local out: {string: types.KindInfo} = {}
  for _, info in ipairs(api.kinds_list("modifier")) do
    out[info.name] = info
  end
  return out
end

--- The names of the values of the kind `info`, in its order: the main
--- value first. A kind that no one defines has the names that `m` gives.
local function fields_of(info: types.KindInfo, m: Modifier): {string}
  if info and info.fields then
    return info.fields
  end
  local names: {string} = {}
  local seen: {string: boolean} = {}
  if info and info.main then
    names[1], seen[info.main] = info.main, true
  end
  local rest: {string} = {}
  for name in pairs((info and info.schema or {}) as {string: types.ParamSchema}) do
    if not seen[name] then
      rest[#rest + 1], seen[name] = name, true
    end
  end
  for name in pairs((m.params or {}) as {string: types.Meta}) do
    if not seen[name] then
      rest[#rest + 1], seen[name] = name, true
    end
  end
  table.sort(rest)
  for _, name in ipairs(rest) do
    names[#names + 1] = name
  end
  return names
end

--- The schema of the value `field` of the kind `info`, or nil.
local function schema_of(info: types.KindInfo, field: string): types.ParamSchema
  return info and info.schema and info.schema[field]
end

--- The value `field` of `m`, or its default.
local function value_of(m: Modifier, info: types.KindInfo, field: string): boolean | number | string
  local given = (m.params or {} as types.Meta)[field] as boolean | number | string
  if given ~= nil then
    return given
  end
  local schema = schema_of(info, field)
  return schema and schema.default
end

--- The value `field` of `m` as the recipe writes it: `1/16`, `60%`, `on`.
local function value_text(m: Modifier, info: types.KindInfo, field: string): string
  local value = value_of(m, info, field)
  if value == nil then
    return "-"
  end
  local line = api.modifier_recipe({{kind = m.kind, params = {[field] = value} as types.Meta}})
  local _, _, text = line:find("=(%S+)")
  return text or tostring(value)
end

M.rows = function(): {Row}
  local owner = M.owner()
  local out: {Row} = {}
  if not owner then
    return out
  end
  local known = kinds()
  for i, m in ipairs(M.entries(owner)) do
    out[#out + 1] = {entry = i}
    for _, field in ipairs(fields_of(known[m.kind], m)) do
      out[#out + 1] = {entry = i, field = field}
    end
  end
  out[#out + 1] = {}
  return out
end

--- The row of the cursor, kept on the rows there are.
local function here_row(): Row, integer
  local list = M.rows()
  view.row = math.tointeger(util.clamp(view.row or 1, 1, math.max(1, #list)))
  return list[view.row], view.row
end

local function go_to(index: integer)
  view.row = index
  here_row()
  api.ui_redraw()
end

view.grid = {
  get = function(): integer, integer local _, at = here_row(); return at, 0 end,
  set = function(row: number) go_to(math.tointeger(row)) end,
  step = function(): number return 1 end,
}

local NAME_W = 12
local VALUE_W = 7

--- The heading of entry `i`: its number, its words, and on, off or `?`.
local function heading(buf: Buf, y: integer, i: integer, m: Modifier, waits: boolean, chosen: boolean)
  local state = waits and "?" or m.off and "off" or "on"
  local words = modifiers.describe({kind = m.kind, params = m.params, version = m.version})
  if m.scope then
    words = string.format("%s, beats %g to %g", words, m.scope.from, m.scope.to)
  end
  local style = chosen and "Bright" or (m.off or waits) and "Dim" or "Title"
  buf:text(0, y, chosen and "▌" or " ", "Visual")
  buf:text(1, y, util.fit(i .. " " .. words, buf.width - 6), style)
  buf:text(buf.width - #state - 1, y, state, waits and "WarningMsg" or m.off and "Mute" or "FlagOff")
end

--- The row of the value `field` of entry `m`: its name, a slider for a
--- number with a range, and the value as the recipe writes it.
local function value_row(buf: Buf, y: integer, m: Modifier, info: types.KindInfo, field: string, chosen: boolean)
  buf:mark(
    "label",
    3,
    y,
    NAME_W,
    1,
    {text = field, style = chosen and "Bright" or "Param", font = "sans"} as contracts.LabelMark
  )
  if chosen then
    buf:text(1, y, "▌", "Visual")
  end
  local schema = schema_of(info, field)
  local value = value_of(m, info, field)
  local text = value_text(m, info, field)
  local bar_at = 3 + NAME_W + 1
  local room = buf.width - bar_at - 1
  local fraction, bar = 0.0, 0
  if
    schema
    and value is number
    and not text:match("/")
    and schema.minimum
    and schema.maximum
    and schema.maximum > schema.minimum
  then
    fraction = (value - schema.minimum) / (schema.maximum - schema.minimum)
    bar = math.max(0, room - VALUE_W)
  end
  buf:mark(
    "param",
    bar_at,
    y,
    room,
    1,
    {
      fraction = fraction,
      text = text,
      bar = bar,
      dim = m.off or nil,
      style = chosen and "ParamBar" or "ParamBarDim",
      off_style = "ParamBarOff",
      value_style = chosen and "Bright" or "ParamValue",
      label = field .. " of " .. m.kind,
    } as contracts.ParamMark
  )
end

--- The name of `owner` in the title of the panel: the clip or the lane.
local function short_name(owner: Owner): string
  if owner.kind == "lane" then
    local lane = lane_of(owner.part, owner.id)
    return lane and lane.name or ""
  end
  return M.name(owner)
end

function view:render(buf: Buf, ctx: contracts.RenderContext)
  buf:fill(0, 0, buf.width, buf.height, " ", "Normal")
  local owner = M.owner()
  local title = owner and owner.kind == "lane" and "Lane stack" or "Stack"
  buf:text(0, 0, "▌", ctx.focused and "Visual" or "Dim")
  buf:text(2, 0, title, "Title")
  if not owner then
    local _, why = M.here()
    buf:text(2, 2, util.fit(why or "no MIDI clip under the cursor", buf.width - 3), "Dim")
    return
  end
  buf:text(3 + #title, 0, util.fit(short_name(owner), buf.width - #title - 12), "Normal")
  local stack = M.entries(owner)
  local count = #stack == 1 and "1 entry" or #stack .. " entries"
  local tail = view.pin and count .. " · pinned" or count
  buf:text(buf.width - paw.api.str_width(tail) - 1, 0, tail, "Dim")
  local top = 1
  if owner.kind == "lane" then
    buf:text(2, 1, util.fit("runs after the stack of each clip", buf.width - 3), "Dim")
    top = 2
  end
  local known = kinds()
  local list = M.rows()
  local _, at = here_row()
  local first = math.max(1, at - (buf.height - top) + 1)
  for i = first, #list do
    local y = top + i - first
    if y >= buf.height then
      break
    end
    local row, chosen = list[i], i == at and ctx.focused
    local m = row.entry and stack[row.entry]
    if not m then
      buf:text(1, y, chosen and "▌+ add a modifier" or " + add a modifier", chosen and "Bright" or "Dim")
    elseif row.field then
      value_row(buf, y, m, known[m.kind], row.field, chosen)
    else
      heading(buf, y, row.entry, m, known[m.kind] == nil, chosen)
    end
  end
  if #stack == 0 and top + 2 < buf.height then
    buf:text(2, top + 2, "No modifiers.", "Dim")
  end
end

function view:status(_?: contracts.StatusContext): string | {contracts.Piece}
  local owner = M.owner()
  return owner and (owner.kind == "lane" and "lane stack" or "stack") or "stack"
end

--- Change the stack of the panel's owner with `change`, which edits a copy
--- and gives the message, or nil and a warning. One undo step.
local function edit(change: function(stack: Stack): string, string)
  local owner = M.owner()
  if not owner then
    local _, why = M.here()
    return paw.notify(why or "no stack here", "warn")
  end
  local stack = modifiers.copy(M.entries(owner))
  local said, warn = change(stack)
  if not said then
    return paw.notify(warn, "warn")
  end
  local ok, err = pcall(M.set, owner, stack) as (boolean, string)
  if not ok then
    return paw.notify(tostring(err):gsub("^[^:]*:%d+: ", ""), "warn")
  end
  api.ui_redraw()
  paw.notify(M.name(owner) .. ": " .. said)
end

--- The next value of `value` by `steps` steps of its schema: a whole
--- number by 1, a percent by 1, another number by a hundredth of its
--- range; a switch on or off; a choice the next or the one before.
local function stepped(
  value: boolean | number | string, schema: types.ParamSchema, steps: number
): boolean | number | string
  if not schema then
    return value
  end
  if schema.type == "boolean" then
    return steps > 0
  end
  if schema.enum and #schema.enum > 0 then
    local at = 1
    for i, word in ipairs(schema.enum) do
      if word == value then
        at = i
      end
    end
    return schema.enum[math.tointeger(util.clamp(at + (steps > 0 and 1 or -1), 1, #schema.enum))]
  end
  local now = tonumber(value) or 0
  local low, high = schema.minimum or -math.huge, schema.maximum or math.huge
  local step = 1.0
  if schema.type ~= "integer" and schema.unit ~= "%" and low > -math.huge and high < math.huge then
    step = (high - low) / 100
  end
  local to = math.floor((now + step * steps) * 1e6 + 0.5) / 1e6
  return util.clamp(to, low, high)
end

--- Change the value `field` of entry `i` by `steps`: a note value
--- doubles or halves for each step, so `1/16` goes to `1/8`.
local function adjust_field(i: integer, field: string, steps: number)
  edit(
    function(stack: Stack): string, string
      local m = stack[i]
      local info = kinds()[m.kind]
      if not field then
        return nil, m.kind .. " has no main value: `c` on a value types it"
      end
      local before = value_of(m, info, field)
      local schema = schema_of(info, field)
      if before is number and value_text(m, info, field):match("^%d+/%d+[.t]?$") then
        local doubled = before * 2 ^ steps
        m.params[field] = util.clamp(doubled, schema.minimum or doubled, schema.maximum or doubled) as types.Meta
      else
        m.params[field] = stepped(before, schema, steps) as types.Meta
      end
      return string.format("%s %s %s", m.kind, field, value_text(m, info, field))
    end
  )
end

--- The row of the cursor, or nil after a warning on the add row.
local function entry_row(): Row
  local row = here_row()
  if not row or not row.entry then
    paw.notify("the cursor is on no entry: `a` adds one", "warn")
    return nil
  end
  return row
end

--- The field that `+ -` change on `row`: its own, or the main value on a
--- heading. `second` gives the second value of the kind.
local function field_of(row: Row, second: boolean): string
  if row.field and not second then
    return row.field
  end
  local m = M.entries(M.owner())[row.entry]
  local names = fields_of(kinds()[m.kind], m)
  return second and names[2] or names[1]
end

local function adjust(sign: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local row = entry_row()
    if row then
      adjust_field(row.entry, field_of(row, false), sign * (ctx.count or 1))
    end
  end
end

local function second(sign: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local row = entry_row()
    if not row then
      return
    end
    local field = field_of(row, true)
    if not field then
      return paw.notify("this kind has no second value", "warn")
    end
    adjust_field(row.entry, field, sign * (ctx.count or 1))
  end
end

--- Type the value `field` of entry `i`, in the words of the recipe.
local function type_value(i: integer, field: string)
  local owner = M.owner()
  local m = M.entries(owner)[i]
  local info = kinds()[m.kind]
  paw.ui.input(
    {prompt = field .. " of " .. m.kind .. ": ", text = value_text(m, info, field)},
    function(text: string)
      if not text or text == "" then
        return
      end
      local read = api.modifier_recipe_read(m.kind .. " " .. field .. "=" .. text)
      if not read.entries then
        return paw.notify(read.errors[1] and read.errors[1].message or "the value does not read", "warn")
      end
      local value = (read.entries[1].params as {string: boolean | number | string})[field]
      edit(
        function(stack: Stack): string, string
          stack[i].params[field] = value as types.Meta
          return string.format("%s %s %s", m.kind, field, text)
        end
      )
    end
  )
end

M.add = function(owner: Owner, after?: integer)
  local names = modifiers.kinds()
  local known = kinds()
  paw.pick.open(
    {
      prompt = "Add a modifier: ",
      items = names,
      format = function(name: string): string
        local info = known[name]
        return info and info.title ~= "" and info.title or name
      end,
      on_choose = function(name: string)
        local stack = modifiers.copy(M.entries(owner))
        local at = after and after + 1 or #stack + 1
        table.insert(stack, at, {kind = name, params = {} as types.Meta})
        local ok, err = pcall(M.set, owner, stack) as (boolean, string)
        if not ok then
          return paw.notify(tostring(err):gsub("^[^:]*:%d+: ", ""), "warn")
        end
        if owner == M.owner() then
          for index, row in ipairs(M.rows()) do
            if row.entry == at and not row.field then
              view.row = index
            end
          end
        end
        api.ui_redraw()
        paw.notify(string.format("%s: added %s as modifier %d", M.name(owner), name, at))
      end,
    } as contracts.PickSource<string>
  )
end

--- The entries whose headings rows `r0` to `r1` cover, from the first.
local function entries_in(r0: integer, r1: integer): {integer}
  local list, out = M.rows(), {}
  for i = r0, r1 do
    local row = list[i]
    if row and row.entry and not row.field then
      out[#out + 1] = row.entry
    end
  end
  if #out == 0 and list[r0] and list[r0].entry then
    out[1] = list[r0].entry
  end
  return out
end

--- The entries whose headings the selection `sel` covers.
local function entries_of(sel: contracts.Selection): {integer}
  local region = selection.span(sel)
  return entries_in(math.tointeger(region.r0), math.tointeger(region.r1))
end

--- Render the entries of the clip `owner` from the top down to entry
--- `last`, all of them when nil, into its notes: one undo step.
local function render_to(owner: Owner, last?: integer)
  if not owner then
    local _, why = M.here()
    return paw.notify(why, "warn")
  end
  if owner.kind == "lane" then
    return paw.notify("a lane stack does not render: render the stack of each clip of the lane", "warn")
  end
  local c = api.clip_get(owner.id)
  if #(c.modifiers or {}) == 0 then
    return paw.notify(c.name .. " has no modifiers to render", "warn")
  end
  if c.link then
    return paw.notify(
      string.format("%s is linked to %d clips: :clip.render! takes it out of the link first", c.name, c.link_count),
      "warn"
    )
  end
  local done = api.clip_render(owner.id, last)
  api.ui_redraw()
  paw.notify(
    string.format(
      "%s: rendered %d modifiers into its notes: %d notes%s",
      c.name,
      done.modifiers,
      done.notes,
      done.dropped > 0 and string.format(", %d left out", done.dropped) or ""
    )
  )
end

local keymap = paw.keymap
local lines: KeymapModule.MapOptions = {motion = true, linewise = true}
--- The options `opts` of a key of the panel, with its view and its words.
local function options(desc: string, opts?: KeymapModule.MapOptions): KeymapModule.MapOptions
  local given: KeymapModule.MapOptions = opts or {}
  local o: KeymapModule.MapOptions = {motion = given.motion, linewise = given.linewise, role = given.role}
  o.view, o.desc = "stack", desc
  return o
end
local function smap(lhs: string, rhs: KeymapModule.Rhs, desc: string, opts?: KeymapModule.MapOptions)
  keymap.set(lhs, rhs, options(desc, opts))
end
local function step(n: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext) go_to(view.row + n * (ctx.count or 1)) end
end

--- The first row and the last row of the entry at `index`.
local function span_of(index: integer): integer, integer
  local list = M.rows()
  local entry = list[index] and list[index].entry
  if not entry then
    return index, index
  end
  local first, last: integer, integer
  for i, row in ipairs(list) do
    if row.entry == entry then
      first, last = first or i, i
    end
  end
  return first, last
end

smap("j", step(1), "Next row", lines)
smap("k", step(-1), "Previous row", lines)
smap("<Down>", step(1), "Next row", lines)
smap("<Up>", step(-1), "Previous row", lines)
smap("gg", function(ctx: contracts.KeyContext) go_to(ctx.count or 1) end, "The first row, or row N", lines)
smap("G", function(ctx: contracts.KeyContext) go_to(ctx.count or #M.rows()) end, "The last row, or row N", lines)
smap(
  "w",
  function(ctx: contracts.KeyContext)
    for _ = 1, ctx.count or 1 do
      local _, last = span_of(view.row)
      go_to(last + 1)
    end
  end,
  "The next entry",
  lines
)
smap(
  "b",
  function(ctx: contracts.KeyContext)
    for _ = 1, ctx.count or 1 do
      local first = span_of(view.row)
      if first < view.row then
        go_to(first)
      elseif first > 1 then
        go_to((span_of(first - 1)))
      end
    end
  end,
  "This entry's heading, or the entry before",
  lines
)
smap(
  "e",
  function(ctx: contracts.KeyContext)
    for _ = 1, ctx.count or 1 do
      local _, last = span_of(view.row)
      if last > view.row then
        go_to(last)
      else
        local _, after = span_of(last + 1)
        go_to(after)
      end
    end
  end,
  "The last value of this entry, or of the next",
  lines
)
smap("+", adjust(1), "Raise the value, or the entry's main value", {role = "main+"})
smap("-", adjust(-1), "Lower the value, or the entry's main value", {role = "main-"})
smap("<C-a>", adjust(1), "Raise the value a step for each of the count", {role = "main+"})
smap("<C-x>", adjust(-1), "Lower the value a step for each of the count", {role = "main-"})
smap("]", second(1), "Raise the second value of the entry", {role = "second+"})
smap("[", second(-1), "Lower the second value of the entry", {role = "second-"})
smap(
  "c",
  function()
    local row = entry_row()
    if not row then
      return
    end
    local field = field_of(row, false)
    if not field then
      return paw.notify("this kind has no main value to type", "warn")
    end
    type_value(row.entry, field)
  end,
  "Type the value, or the entry's main value"
)
smap(
  "x",
  function()
    local row = entry_row()
    if not row then
      return
    end
    edit(
      function(stack: Stack): string, string
        local m = stack[row.entry]
        if row.field then
          m.params[row.field] = nil
          return string.format("%s %s back to its default", m.kind, row.field)
        end
        table.remove(stack, row.entry)
        return string.format("removed modifier %d (%s)", row.entry, m.kind)
      end
    )
  end,
  "Remove the entry; on a value, put it back at its default"
)
smap(
  "a",
  function()
    local owner = M.owner()
    if not owner then
      local _, why = M.here()
      return paw.notify(why, "warn")
    end
    local row = here_row()
    M.add(owner, row and row.entry)
  end,
  "Add a modifier after the entry"
)
smap(
  "<CR>",
  function()
    local row = here_row()
    if row and row.entry then
      return paw.notify("`c` types a value, and Enter on `+ add a modifier` adds one", "warn")
    end
    local owner = M.owner()
    if owner then
      M.add(owner)
    end
  end,
  "On the last row: add a modifier"
)

--- Move entry `i` by `by` places.
local function move(by: integer): contracts.KeyFn
  return function()
    local row = entry_row()
    if not row then
      return
    end
    edit(
      function(stack: Stack): string, string
        local to_at = row.entry + by
        if to_at < 1 or to_at > #stack then
          return nil, "modifier " .. row.entry .. " is already " .. (by > 0 and "the last" or "the first")
        end
        local m = table.remove(stack, row.entry)
        table.insert(stack, to_at, m)
        local passed = stack[row.entry]
        view.row = view.row + by * (1 + #fields_of(kinds()[passed.kind], passed))
        return string.format("moved modifier %d (%s) to %d", row.entry, m.kind, to_at)
      end
    )
  end
end
smap("<A-j>", move(1), "Move the entry down: it runs later")
smap("<A-k>", move(-1), "Move the entry up: it runs earlier")

--- Switch the entries `ids` off, or on when all of them are off.
local function switch(ids: {integer})
  edit(
    function(stack: Stack): string, string
      if #ids == 0 then
        return nil, "the cursor is on no entry"
      end
      local all = true
      for _, i in ipairs(ids) do
        all = all and stack[i].off == true
      end
      for _, i in ipairs(ids) do
        stack[i].off = not all or nil
      end
      local which = #ids == 1 and "modifier " .. ids[1] or #ids .. " modifiers"
      return which .. (all and " on" or " off")
    end
  )
end

local function op(lhs: string, fn: KeymapModule.Operator, desc: string, opts?: KeymapModule.MapOptions)
  keymap.operator(lhs, fn, options(desc, opts))
end
op(
  "gc",
  function(sel: contracts.Selection) switch(entries_of(sel)) end,
  "Turn the entries off, or on again",
  {role = "mute"}
)
smap(
  "~",
  function()
    local row = entry_row()
    if row then
      switch({row.entry})
    end
  end,
  "Turn the entry off, or on again"
)

--- The entries `ids` of the panel's stack, copied.
local function copied(ids: {integer}): Stack
  local stack = modifiers.copy(M.entries(M.owner()))
  local out: Stack = {}
  for _, i in ipairs(ids) do
    out[#out + 1] = stack[i]
  end
  return out
end

local function plural(n: integer): string
  return n == 1 and "1 modifier" or n .. " modifiers"
end

op(
  "d",
  function(sel: contracts.Selection, ctx: contracts.KeyContext)
    local ids = entries_of(sel)
    if #ids == 0 then
      return
    end
    keymap.setreg({kind = "modifiers", entries = copied(ids)} as Taken, ctx and ctx.register)
    edit(
      function(stack: Stack): string, string
        for k = #ids, 1, -1 do
          table.remove(stack, ids[k])
        end
        return plural(#ids) .. " cut"
      end
    )
  end,
  "Cut the entries"
)
op(
  "y",
  function(sel: contracts.Selection, ctx: contracts.KeyContext)
    local ids = entries_of(sel)
    if #ids == 0 then
      return
    end
    keymap.setreg({kind = "modifiers", entries = copied(ids)} as Taken, ctx and ctx.register, true)
    paw.notify(plural(#ids) .. " yanked")
  end,
  "Yank the entries"
)

local function paste(offset: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local value = keymap.getreg(ctx.register) as Taken
    if not (value and value.kind == "modifiers") then
      return paw.notify("no modifier in the register: `yy` or `dd` on one first", "warn")
    end
    local row = here_row()
    edit(
      function(stack: Stack): string, string
        local at = row and row.entry and row.entry + offset or #stack + 1
        for k, m in ipairs(modifiers.copy(value.entries)) do
          table.insert(stack, at + k - 1, m)
        end
        return plural(#value.entries) .. " put at " .. at
      end
    )
  end
end
smap("p", paste(1), "Put the entries after this one")
smap("P", paste(0), "Put the entries before this one")

smap(
  "<localleader>a",
  function()
    local row = entry_row()
    if row then
      render_to(M.owner(), row.entry)
    end
  end,
  "Render the stack from the top down to this entry into the notes"
)
smap(
  "<localleader>p",
  function()
    if view.pin then
      view.pin = nil
      return paw.notify("the stack panel follows the cursor again")
    end
    local owner = M.owner()
    if not owner then
      return paw.notify("nothing to pin the stack panel to", "warn")
    end
    view.pin = owner
    api.ui_redraw()
    paw.notify("the stack panel stays on " .. M.name(owner))
  end,
  "Pin the panel to its stack, or follow the cursor again"
)

--- What `K` shows: the entry under the cursor, in words.
function view:describe(): contracts.Description
  local owner = M.owner()
  local row = here_row()
  if not owner or not row or not row.entry then
    return nil
  end
  local m = M.entries(owner)[row.entry]
  local info = kinds()[m.kind]
  local out: contracts.Description = {only = true, title = m.kind}
  out[#out + 1] = {text = string.format("Modifier %d of %s", row.entry, M.name(owner)), style = "Title"}
    as contracts.PageLine
  out[#out + 1] = "  " .. modifiers.describe(m)
  out[#out + 1] = info and "  " .. info.title or "  waits: no extension that is loaded defines " .. m.kind
  if m.scope then
    out[#out + 1] = string.format("  changes the beats %g to %g of the clip", m.scope.from, m.scope.to)
  end
  for _, field in ipairs(fields_of(info, m)) do
    out[#out + 1] = string.format("  %-12s %s", field, value_text(m, info, field))
  end
  return out
end

paw.ui.keybar.set(
  "stack",
  "n",
  {
    {"j", "row"},
    {"+", "raise"},
    {"-", "lower"},
    {"a", "add"},
    {"gc", "off"},
    {"x", "remove"},
    {"<localleader>a", "render"},
  }
)

paw.layout.homes.stack = {side = "right", size = 40, float_below = 80}
paw.ui.view("stack", view)

paw.command(
  "stack.toggle",
  function(): paw.commands.Result
    local from = paw.layout.current()
    view.followed = (M.here())
    paw.ui.toggle("stack")
    if not paw.ui.visible("stack") then
      return
    end
    paw.ui.focus("stack")
    if from then
      paw.layout.set_previous(from)
    end
  end,
  {desc = "Show or hide the stack panel: the modifiers of the clip or the lane at the cursor"}
)

paw.command(
  "stack.add",
  function(): paw.commands.Result
    local owner, why = M.here()
    if not owner then
      paw.notify(why, "warn")
      return
    end
    M.add(owner)
  end,
  {desc = "Add a modifier to the clip or the lane at the cursor: choose its kind"}
)

keymap.group("<leader>c", "clip", {view = "pianoroll"})
for _, v in ipairs({"arrange", "pianoroll"}) do
  keymap.set("<leader>cs", "stack.toggle", {view = v, desc = "Show or hide the stack panel of the clip or lane"})
  keymap.set("<leader>ca", "stack.add", {view = v, desc = "Add a modifier to the clip or lane"})
  keymap.set(
    "<leader>cA",
    function()
      local owner, why = M.here()
      if not owner then
        return paw.notify(why, "warn")
      end
      render_to(owner)
    end,
    {view = v, desc = "Render the whole stack of the clip into its notes"}
  )
end

return M
