--- @internal
--- The mixer as a grid, so that the grammar works on it as it does on the
--- timeline: `h` `l` go from column to column and `j` `k` along a strip's
--- rows, top to bottom as they are drawn: its devices (inserts), its sends,
--- the fader, the pan, then the switches of its kind (mute, solo, arm and
--- the input monitor on a strip that records). `+` `-` (and `Ctrl-a`
--- `Ctrl-x` with a count) change the row under the cursor, `[` `]` the
--- strip's pan; `d` clears rows, `y` `p` copy them from strip to strip,
--- `gc` mutes, `za` folds a group, and a selection over strips does any of
--- these to them all.
local api = require("paw.api")
local util = require("paw.util")
local songmaster = require("paw.songmaster")
local graph = require("paw.graph")
local head_kind = require("paw.head_kind")
local kernel = require("paw.events.kernel")
local mixer = require("paw.views.mixer")
local type strip = require("paw.views.mixer_strip")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type commands = require("paw.commands")
local type KeymapModule = require("paw.keymap")
local type registers = require("paw.keymap.registers")
local type edit = require("paw.edit")
local selection = require("paw.selection")

local type Row = strip.Row
local type Region = contracts.Region
local type KeyContext = contracts.KeyContext

--- A row that `y` copied: what it is and the value it held.
local record Entry
  kind: string
  field: string
  number: number
  on: boolean
  send: types.Send
  device: objects.DeviceSnapshot
end

--- What `y` over rows puts in a register: their settings.
local record MixRows is registers.Register
  rows: {Entry}
end

local record M
  type Row = Row
  rows: function(id: integer): {Row}
  current: function(): Row, integer, integer
  to: function(i: integer)
  describe_row: function(id: integer, row: Row): string, string
  to_kind: function(dir: integer, n?: integer)
  to_kind_end: function(n?: integer)
  device: function(): objects.Device
end

local view = mixer

local TOGGLES: {string: string} = {mute = "Mute", solo = "Solo", armed = "Arm", monitor = "Monitor"}

local part_name = api.part_get as function(integer, string): string
local part_field = api.part_get as function(integer, string): boolean

--- True when the head of part `id` is a VCA: it has a gain and switches,
--- and no devices, sends or pan.
local function is_vca(id: integer): boolean
  return graph.role(id) == "vca"
end

--- The rows of a part's strip, top to bottom: none for a folder, which
--- has no strip.
function M.rows(id: integer): {Row}
  if graph.is_folder(id) then
    return {}
  end
  local t = api.part_get(id)
  local vca = is_vca(id)
  local out: {Row} = {}
  if not vca then
    for i, device in ipairs(t.devices or {}) do
      out[#out + 1] = {key = "insert" .. i, kind = "insert", index = i, device = device}
    end
    for i, send in ipairs(t.sends or {}) do
      out[#out + 1] = {key = "send" .. i, kind = "send", index = i, send = send}
    end
  end
  out[#out + 1] = {key = "volume", kind = "volume"}
  if not vca then
    out[#out + 1] = {key = "pan", kind = "pan"}
  end
  for _, flag in ipairs(head_kind.flags(id)) do
    out[#out + 1] = {key = flag as string, kind = "toggle", field = flag as string}
  end
  return out
end

--- Where the cursor is along a part's strip: the row of the kind it was
--- last on, the nearest of its kind when this strip has fewer, or the fader.
local function index_on(id: integer, key?: string): integer, {Row}
  local rows = M.rows(id)
  key = key or view.row or "volume"
  for i, row in ipairs(rows) do
    if row.key == key then
      return i, rows
    end
  end
  local kind, n = key:match("^(%a+)(%d+)$")
  local last: integer
  for i, row in ipairs(rows) do
    if kind and row.kind == kind and row.index <= tonumber(n) then
      last = i
    end
  end
  if last then
    return last, rows
  end
  for i, row in ipairs(rows) do
    if row.key == "volume" then
      return i, rows
    end
  end
  return 1, rows
end

--- The row under the cursor, the part it is on and its place on the strip.
function M.current(): Row, integer, integer
  local id = paw.cursor.part_id()
  if not id then
    return nil
  end
  local i, rows = index_on(id)
  return rows[i], id, i
end

--- Put the cursor on row `i` (1 for the top) of the cursor part's strip.
function M.to(i: integer)
  local id = paw.cursor.part_id()
  if not id then
    return
  end
  local rows = M.rows(id)
  local row = rows[math.floor(util.clamp(i, 1, #rows))]
  if row then
    view.row = row.key
  end
  api.ui_redraw()
end

--- What a row is called and holds, for the title bar and `K`.
function M.describe_row(id: integer, row: Row): string, string
  local t = api.part_get(id)
  if row.kind == "volume" then
    return "volume", paw.draw.db_text(t.volume)
  elseif row.kind == "pan" then
    return "pan", string.format("%+.2f", t.pan or 0)
  elseif row.kind == "send" then
    local ok, name = pcall(part_name, row.send.target, "name")
    return "send to " .. (ok and name or "?"), string.format("%+.1f dB", row.send.level)
  elseif row.kind == "insert" then
    local ok, d = pcall(api.device_get, row.device) as (boolean, types.Device)
    return "insert " .. row.index .. (ok and " " .. d.name or ""), ok and (d.bypass and "off" or "on") or ""
  end
  return TOGGLES[row.field]:lower(), part_field(id, row.field) and "on" or "off"
end

view.current, view.describe_row = M.current, M.describe_row

--- Set a switch of a part: `mute`, `solo`, `armed` or `monitor`.
local function set_flag(part: objects.Part, field: string, on: boolean)
  if field == "mute" then
    part.mute = on
  elseif field == "solo" then
    part.solo = on
  elseif field == "armed" then
    part.armed = on
  elseif field == "monitor" then
    part.monitor = on
  end
end

--- Move the value of a row by `steps`: decibels on the fader and the sends,
--- tenths on the pan, and on or off for the rest (`steps` above 0 is on).
local function nudge(id: integer, row: Row, steps: integer)
  local part = paw.part(id)
  if row.kind == "volume" then
    part.volume = util.fader_db(part.volume, part.volume + steps)
  elseif row.kind == "pan" then
    part.pan = util.clamp(util.round(part.pan + 0.1 * steps, 0.01), -1, 1)
  elseif row.kind == "send" then
    local sends = api.part_get(id).sends
    local send = sends[row.index]
    if send then
      send.level = util.fader_db(send.level, send.level + steps)
      api.part_set(id, {sends = sends})
    end
  elseif row.kind == "insert" then
    paw.device(row.device).bypass = steps < 0
  elseif row.kind == "toggle" then
    set_flag(part, row.field, steps > 0)
  end
end

--- Put rows back as a new part has them: the fader at 0 dB, the pan in the
--- middle, switches off; a send or an insert is taken away.
local function clear(id: integer, rows: {Row})
  local part = paw.part(id)
  local sends: {integer: boolean} = {}
  local devices: {integer} = {}
  for _, row in ipairs(rows) do
    if row.kind == "volume" then
      part.volume = 0
    elseif row.kind == "pan" then
      part.pan = 0
    elseif row.kind == "toggle" then
      set_flag(part, row.field, false)
    elseif row.kind == "send" then
      sends[row.index] = true
    elseif row.kind == "insert" then
      devices[#devices + 1] = row.device
    end
  end
  for i = #api.part_get(id).sends, 1, -1 do
    if sends[i] then
      paw.frontend.act.remove_send(id, i)
    end
  end
  for _, device in ipairs(devices) do
    paw.device(device):remove()
  end
end

--- What a row holds, to paste on another strip.
local function entry_of(id: integer, row: Row): Entry
  local t = api.part_get(id)
  local entry: Entry = {kind = row.kind, field = row.field}
  if row.kind == "volume" then
    entry.number = t.volume
  elseif row.kind == "pan" then
    entry.number = t.pan
  elseif row.kind == "toggle" then
    entry.on = part_field(id, row.field) == true
  elseif row.kind == "send" then
    entry.send = {target = row.send.target, level = row.send.level, pre = row.send.pre}
  elseif row.kind == "insert" then
    entry.device = paw.device(row.device):snapshot()
  end
  return entry
end

local function paste_row(id: integer, entry: Entry)
  local part = paw.part(id)
  if entry.kind == "volume" then
    part.volume = entry.number
  elseif entry.kind == "pan" then
    if not is_vca(id) then
      part.pan = entry.number
    end
  elseif entry.kind == "toggle" then
    set_flag(part, entry.field, entry.on)
  elseif entry.kind == "send" then
    if entry.send.target == id then
      return
    end
    local sends, found = api.part_get(id).sends, false
    for _, send in ipairs(sends) do
      if send.target == entry.send.target then
        send.level, send.pre, found = entry.send.level, entry.send.pre, true
      end
    end
    if not found then
      sends[#sends + 1] = {target = entry.send.target, level = entry.send.level, pre = entry.send.pre}
    end
    api.part_set(id, {sends = sends})
  elseif entry.kind == "insert" then
    paw.restore_device(entry.device, part)
  end
end

paw.on(kernel.project_loaded, function() view.row = "volume" end)

--- The parts whose strips a region covers.
local function strips(region: Region): {integer}
  local list = paw.groups.rows()
  local out: {integer} = {}
  for r = math.floor(region.r0), math.floor(region.r1) do
    if list[r] then
      out[#out + 1] = list[r]
    end
  end
  return out
end

--- The rows a region covers on a strip: whole strips take the row the
--- cursor is on, as `V` and a value key mean "this row on each strip".
local function rows_in(id: integer, region: Region): {Row}
  local rows = M.rows(id)
  if region.kind == "line" then
    return {rows[index_on(id)]}
  end
  local first = math.floor(region.c0 + 0.5)
  local last = region.made ~= nil and math.ceil(region.c1 - 0.5) - 1 or math.floor(region.c1 + 0.5)
  local here = paw.cursor.part_id()
  local wanted: {string: boolean} = {}
  for i, row in ipairs(here and M.rows(here) or rows) do
    if i >= first and i <= math.max(first, last) then
      wanted[row.key] = true
    end
  end
  local out: {Row} = {}
  for _, row in ipairs(rows) do
    if wanted[row.key] then
      out[#out + 1] = row
    end
  end
  return out
end

local function grid_get(): number, number
  local id = paw.cursor.part_id()
  return paw.cursor.row() or 1, id and (index_on(id)) or 1
end

view.grid = {
  get = grid_get,
  set = function(row: number, col: number)
    local list = paw.groups.rows()
    local id = list[math.floor(util.clamp(row, 1, math.max(1, #list)))]
    if row > #list and paw.cursor.master_reachable() then
      id = songmaster.id()
    end
    local _, before = grid_get()
    if id and id ~= paw.cursor.part_id() then
      paw.cursor.set_part(id)
    end
    if col and math.floor(col + 0.5) ~= before then
      M.to(math.floor(col + 0.5))
    end
  end,
  step = function(): number return 1 end,
  search = function(text: string): {contracts.GridHit}
    local wanted, hits = text:lower(), {}
    local list = paw.groups.rows()
    local _, col = grid_get()
    for row, id in ipairs(list) do
      if part_name(id, "name"):lower():find(wanted, 1, true) then
        hits[#hits + 1] = {row = row, col = col}
      end
    end
    if part_name(songmaster.id(), "name"):lower():find(wanted, 1, true) then
      hits[#hits + 1] = {row = #list + 1, col = col}
    end
    return hits
  end,
  extent = function(_: number, col: number): number return math.floor(col + 0.5) + 1 end,
}

--- The row of the part `id` in the mixer, or nil when it shows none.
local function row_of(id: integer): integer
  for i, other in ipairs(paw.groups.rows()) do
    if other == id then
      return i
    end
  end
end

selection.kind(
  "part",
  {
    view = "mixer",
    noun = "part",
    plural = "parts",
    at = function(): contracts.ObjectRef
      local id = paw.cursor.part_id()
      return id and row_of(id) and {kind = "part", id = id, owner = id} or nil
    end,
    regions = function(refs: {contracts.ObjectRef}): {Region}
      local out: {Region} = {}
      for i, ref in ipairs(refs) do
        local row = row_of(ref.id)
        if row then
          out[i] = {view = "mixer", kind = "line", r0 = row, r1 = row, made = "object"}
        end
      end
      return out
    end,
    inside = function(region: Region): {contracts.ObjectRef}
      local out: {contracts.ObjectRef} = {}
      for _, id in ipairs(strips(region)) do
        out[#out + 1] = {kind = "part", id = id, owner = id}
      end
      return out
    end,
    name = function(ref: contracts.ObjectRef): string
      local ok, name = pcall(part_name, ref.id, "name")
      return ok and name or "the part"
    end,
    go = function(ref: contracts.ObjectRef) paw.cursor.set_part(ref.id) end,
  }
)

local map = paw.keymap.set
local motion: KeymapModule.MapOptions = {motion = true}
local far: KeymapModule.MapOptions = {motion = true, jump = true}

local function mmap(lhs: string, rhs: KeymapModule.Rhs, desc: string, opts?: KeymapModule.MapOptions)
  local o: KeymapModule.MapOptions = {
    view = "mixer",
    desc = desc,
    motion = opts and opts.motion,
    jump = opts and opts.jump,
    role = opts and opts.role,
  }
  map(lhs, rhs, o)
end

local function down(ctx: KeyContext)
  local _, _, i = M.current()
  if i then
    M.to(i + (ctx.count or 1))
  end
end
local function up(ctx: KeyContext)
  local _, _, i = M.current()
  if i then
    M.to(i - (ctx.count or 1))
  end
end

mmap("l", "cursor.down", "Next strip", motion)
mmap("h", "cursor.up", "Previous strip", motion)
mmap("<Right>", "cursor.down", "Next strip", motion)
mmap("<Left>", "cursor.up", "Previous strip", motion)
mmap("j", down, "Down the strip: the next row", motion)
mmap("k", up, "Up the strip: the row above", motion)
mmap("<Down>", down, "Down the strip: the next row", motion)
mmap("<Up>", up, "Up the strip: the row above", motion)
mmap("gg", function(ctx: KeyContext) M.to(ctx.count or 1) end, "The strip's top row, or row N", far)
mmap(
  "G",
  function(ctx: KeyContext)
    local id = paw.cursor.part_id()
    if id then
      M.to(ctx.count or #M.rows(id))
    end
  end,
  "The strip's bottom row, or row N",
  far
)
mmap("0", "cursor.first_part", "The first strip", far)
mmap("^", "cursor.first_part", "The first strip", far)
mmap(
  "$",
  function(ctx: KeyContext)
    if not ctx.count and paw.cursor.master_reachable() then
      return paw.cursor.set_part(songmaster.id())
    end
    paw.commands.exec("cursor.last_part", ctx as commands.Context)
  end,
  "The last strip: the master",
  far
)
mmap(
  "|",
  function(ctx: KeyContext)
    local list = paw.groups.rows()
    local id = list[math.floor(util.clamp(ctx.count or 1, 1, math.max(1, #list)))]
    if id then
      paw.cursor.set_part(id)
    end
  end,
  "Strip N",
  far
)
mmap(
  "w",
  function(ctx: KeyContext) M.to_kind(1, ctx.count) end,
  "The next kind of row: inserts, sends, fader, toggles",
  motion
)
mmap("b", function(ctx: KeyContext) M.to_kind(-1, ctx.count) end, "The kind of row before", motion)
mmap(
  "e", function(ctx: KeyContext) M.to_kind_end(ctx.count) end, "The last row of this kind, or the next kind's", motion
)

--- Go to the first row of the next (`dir` 1) or previous kind.
function M.to_kind(dir: integer, n?: integer)
  local row, _, i = M.current()
  if not row then
    return
  end
  local rows = M.rows(paw.cursor.part_id())
  for _ = 1, n or 1 do
    local kind = rows[i].kind
    local j = i + dir
    while rows[j] and rows[j].kind == kind do
      j = j + dir
    end
    if not rows[j] then
      break
    end
    if dir < 0 then
      local k = rows[j].kind
      while rows[j - 1] and rows[j - 1].kind == k do
        j = j - 1
      end
    end
    i = j
  end
  M.to(i)
end

--- Move the mixer's cursor to the last row of its kind (or `n` kinds on).
function M.to_kind_end(n?: integer)
  local row, _, i = M.current()
  if not row then
    return
  end
  local rows = M.rows(paw.cursor.part_id())
  for _ = 1, n or 1 do
    local j = i
    if rows[j + 1] and rows[j + 1].kind ~= rows[j].kind then
      j = j + 1
    end
    while rows[j + 1] and rows[j + 1].kind == rows[j].kind do
      j = j + 1
    end
    i = j
  end
  M.to(i)
end

--- Say that folder `id` has no strip, and how to give it one.
local function no_strip(id: integer)
  paw.notify(part_name(id, "name") .. " is a folder: it has no fader or pan, and `:group.bus` gives it a bus", "warn")
end

--- Move the pan of part `id` by `by`, or say that a VCA or a folder has
--- none.
local function pan_by(id: integer, by: number)
  if is_vca(id) then
    return paw.notify(part_name(id, "name") .. " is a VCA: a VCA has no pan", "warn")
  end
  if graph.is_folder(id) then
    return no_strip(id)
  end
  local part = paw.part(id)
  part.pan = util.clamp(util.round(part.pan + by, 0.01), -1, 1)
end

local function main(sign: integer): function(ctx: KeyContext)
  return function(ctx: KeyContext)
    local row, id = M.current()
    if row then
      nudge(id, row, sign * (ctx.count or 1))
    elseif id and graph.is_folder(id) then
      no_strip(id)
    end
  end
end
local function second(sign: integer): function(ctx: KeyContext)
  return function(ctx: KeyContext)
    local id = paw.cursor.part_id()
    if id then
      pan_by(id, 0.1 * (ctx.count or 1) * sign)
    end
  end
end
mmap("+", main(1), "The row up: 1 dB, a tenth of pan, on", {role = "main+"})
mmap("-", main(-1), "The row down: 1 dB, a tenth of pan, off", {role = "main-"})
mmap("<C-a>", main(1), "The row up by the count", {role = "main+"})
mmap("<C-x>", main(-1), "The row down by the count", {role = "main-"})
mmap("]", second(1), "Pan right", {role = "second+"})
mmap("[", second(-1), "Pan left", {role = "second-"})
mmap(
  "x",
  function(ctx: KeyContext)
    local row, id, i = M.current()
    if not row then
      return
    end
    local rows = M.rows(id)
    local cleared: {Row} = {}
    for j = i, math.min(#rows, i + (ctx.count or 1) - 1) do
      cleared[#cleared + 1] = rows[j]
    end
    clear(id, cleared)
  end,
  "Clear the row: 0 dB, centre, off; a send or insert goes"
)
mmap(
  "<CR>",
  function()
    local row, id = M.current()
    if not row then
      return
    end
    if row.kind == "volume" then
      paw.commands.exec("part.volume.set")
      return
    elseif row.kind == "pan" then
      paw.commands.exec("part.pan.set")
      return
    elseif row.kind == "insert" then
      if not paw.device(row.device).editor then
        return paw.notify("this device has no window of its own", "warn")
      end
      api.device_editor(row.device)
      return
    elseif row.kind == "send" then
      local name = M.describe_row(id, row)
      return paw.ui.ask_value(
        {label = name, now = row.send.level, unit = "dB", min = -60, max = 6},
        function(v: number)
          local sends = api.part_get(id).sends
          if sends[row.index] then
            sends[row.index].level = v
            api.part_set(id, {sends = sends})
          end
        end
      )
    end
    set_flag(paw.part(id), row.field, not part_field(id, row.field))
  end,
  "Type the row's value, switch it, or show the insert's window"
)

mmap(
  "za",
  function()
    local id = paw.cursor.part_id()
    if not (id and paw.groups.is_group(id) and #paw.groups.members(id) > 0) then
      return paw.notify("`za` folds a group: put the cursor on the column of its bus", "warn")
    end
    local closed = not paw.groups.folded(id)
    paw.groups.fold(id, closed)
    paw.notify((closed and "folded the group " or "opened the group ") .. part_name(id, "name"))
  end,
  "Fold the group of the bus column under the cursor, or open it"
)

--- The curve of the row under the cursor, for `gC` and `:curve.open`.
function view:curve_uri(): string, string
  local row, id = M.current()
  if row and (row.kind == "volume" or row.kind == "pan") then
    return paw.address.lane(paw.part(id):automate(row.kind as types.LaneTarget).id)
  end
  return nil, "only the fader and the pan have curves here"
end
mmap("gC", "curve.open", "Edit the row's automation curve (the fader or the pan)")

--- What `K` shows before the part: the row under the cursor.
function view:describe(): contracts.Description
  local row, id = M.current()
  if not row then
    return nil
  end
  local name, value = M.describe_row(id, row)
  return {{text = "Row  " .. name .. "  " .. value, style = "Title"}, ""}
end

--- The insert under the cursor, for `ge`.
function M.device(): objects.Device
  local row = M.current()
  return row and row.kind == "insert" and paw.device(row.device) or nil
end

--- What an operator of the mixer does to each member of a selection.
local type RegionOp = function(region: Region, ctx?: KeyContext)

local function op(lhs: string, fn: RegionOp, desc: string, opts?: KeymapModule.MapOptions)
  local o: KeymapModule.MapOptions = opts or {}
  o.view, o.desc = "mixer", desc
  paw.keymap.operator(lhs, selection.for_each(fn), o)
end
local function each(region: Region, fn: function(id: integer, rows: {Row}))
  for _, id in ipairs(strips(region)) do
    fn(id, rows_in(id, region))
  end
end
op(
  "d",
  function(region: Region, ctx?: KeyContext)
    if region.kind == "line" and region.r0 > #paw.groups.rows() then
      return paw.notify("the master's strip stays: `x` clears a row of it", "warn")
    end
    if region.kind == "line" then
      local first = math.floor(region.r0)
      paw.keymap.setreg(paw.edit.arrange.delete(region as edit.Region), ctx.register)
      if #api.part_list() > 0 then
        local list = paw.groups.rows()
        paw.cursor.set_part(list[math.floor(util.clamp(first, 1, #list))])
      end
      return
    end
    each(region, clear)
  end,
  "Delete: whole strips cut the parts, rows go back to how a new part has them"
)
op(
  "y",
  function(region: Region, ctx?: KeyContext)
    if region.kind == "line" then
      return paw.keymap.setreg(paw.edit.arrange.yank(region as edit.Region), ctx.register, true)
    end
    local id = strips(region)[1]
    if not id then
      return
    end
    local out: {Entry} = {}
    for _, row in ipairs(rows_in(id, region)) do
      out[#out + 1] = entry_of(id, row)
    end
    local value: MixRows = {kind = "mixrows", rows = out}
    paw.keymap.setreg(value, ctx.register, true)
    paw.notify(#out .. (#out == 1 and " row" or " rows") .. " yanked")
  end,
  "Yank: whole strips their parts, rows their settings"
)
--- Switch `field` ("mute" or "solo") of the parts of the strips of `sel`,
--- a folder's strip giving its parts: off when all of them have it on,
--- else on. It says how many changed.
local function switch_set(field: string): function(sel: contracts.Selection)
  return function(sel: contracts.Selection)
    local ids: {integer} = {}
    selection.each(
      sel,
      function(region: Region)
        for _, id in ipairs(strips(region)) do
          ids[#ids + 1] = id
        end
      end
    )
    ids = paw.groups.sounding(ids)
    if #ids == 0 then
      return
    end
    local all = true
    for _, id in ipairs(ids) do
      all = all and part_field(id, field)
    end
    for _, id in ipairs(ids) do
      local patch: {string: boolean} = {[field] = not all}
      api.part_set(id, patch as types.PartChanges)
    end
    local verb = field == "mute" and (all and "unmuted" or "muted") or (all and "unsoloed" or "soloed")
    paw.notify(verb .. " " .. #ids .. (#ids == 1 and " part" or " parts"))
  end
end
paw.keymap.operator("gc", switch_set("mute"), {view = "mixer", desc = "Mute or unmute the strips", role = "mute"})
map("M", nil, {view = "mixer", mode = "x", desc = "Mute or unmute the parts of the set", operator = switch_set("mute")})

local function paste(before: boolean): function(ctx: KeyContext)
  return function(ctx: KeyContext)
    local value = paw.keymap.getreg(ctx.register)
    if value and value.kind == "mixrows" then
      local id = paw.cursor.part_id()
      if id then
        for _, entry in ipairs((value as MixRows).rows) do
          paste_row(id, entry)
        end
      end
      return
    end
    paw.edit.arrange.paste(value as edit.Yanked, before, ctx.count)
  end
end
mmap("p", paste(false), "Paste rows' settings on this strip, or parts after it")
mmap("P", paste(true), "Paste rows' settings on this strip, or parts before it")
mmap("<localleader>g", "graph", "Open the graph view on the node of the column")

local function vop(lhs: string, fn: RegionOp, desc: string, role?: string)
  map(lhs, nil, {view = "mixer", mode = "x", desc = desc, role = role, operator = selection.for_each(fn)})
end
local function each_value(sign: integer): RegionOp
  return function(region: Region, ctx?: KeyContext)
    each(
      region,
      function(id: integer, rows: {Row})
        for _, row in ipairs(rows) do
          nudge(id, row, sign * (ctx.count or 1))
        end
      end
    )
  end
end
vop("+", each_value(1), "The rows selected up", "main+")
vop("-", each_value(-1), "The rows selected down", "main-")
vop("<C-a>", each_value(1), "The rows selected up by the count", "main+")
vop("<C-x>", each_value(-1), "The rows selected down by the count", "main-")
local function each_pan(sign: integer): RegionOp
  return function(region: Region, ctx?: KeyContext)
    for _, id in ipairs(strips(region)) do
      if not is_vca(id) then
        pan_by(id, 0.1 * (ctx.count or 1) * sign)
      end
    end
  end
end
vop("]", each_pan(1), "Pan the strips selected right", "second+")
vop("[", each_pan(-1), "Pan the strips selected left", "second-")
vop("x", function(region: Region) each(region, clear) end, "Clear the rows selected")
vop(
  "p",
  function(region: Region, ctx?: KeyContext)
    local value = paw.keymap.getreg(ctx.register)
    if not (value and value.kind == "mixrows") then
      return paw.notify("no rows in the register: `y` on some first", "warn")
    end
    for _, id in ipairs(strips(region)) do
      for _, entry in ipairs((value as MixRows).rows) do
        paste_row(id, entry)
      end
    end
  end,
  "Paste the rows' settings on every strip selected"
)

local function cmap(lhs: string, rhs: string, desc: string, opts?: KeymapModule.MapOptions)
  local o: KeymapModule.MapOptions = opts or {}
  o.view, o.desc = "mixer", desc
  paw.keymap.classic(lhs, rhs, o)
end
cmap("k", "part.volume by=1", "Volume up 1 dB", {mode = "n"})
cmap("j", "part.volume by=-1", "Volume down 1 dB", {mode = "n"})
cmap(">", "part.pan by=0.1", "Pan right")
cmap("<lt>", "part.pan by=-0.1", "Pan left")
cmap("gg", "cursor.first_part", "First part, or part N", {motion = true, linewise = true, jump = true})
cmap("G", "cursor.last_part", "Last part, or part N", {motion = true, linewise = true, jump = true})

return M
