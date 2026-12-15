--- The mixer: a column for each head of the parts in the scope (strips and
--- buses), a part of its own for the VCAs after a rule, and the master
--- after a heavier rule. The columns are the heads of the mix filter of
--- the project graph (`paw.graph.project`), in the rows of the arrange
--- view (`paw.groups.rows`): a folded group shows only its bus, and a bracket
--- over the columns names each group. The title counts the strips, the
--- buses and the VCAs, and `›` says that more columns are to the right.
--- paw/views/mixer_strip.tl draws each column.
local api = require("paw.api")
local util = require("paw.util")
local songmaster = require("paw.songmaster")
local graph = require("paw.graph")
local strip = require("paw.views.mixer_strip")
local selection = require("paw.selection")
local cursor_focus = require("paw.cursor_focus")
local type contracts = require("paw.contracts")
local type types = require("paw.types")

local type Buf = contracts.Buf
local type Row = strip.Row
local type Placed = strip.Placed

--- Where the mixer drew its columns last: their width with the gap, how
--- many parts show, and where the pieces of each column are.
local record Geometry
  sw: integer
  shown: integer
  strips: {Placed}
end

local record Mixer is contracts.View
  type Row = Row
  type Placed = Placed
  type Geometry = Geometry
  --- The first of the columns that shows, from 0.
  scroll: integer
  --- The row of a strip that the cursor is on (paw/mixer_rows.tl):
  --- "volume", "pan", "send2", "insert1", "mute" ...
  row: string
  --- The lane strip whose column the cursor is on, when it is a lane
  --- strip of the cursor's part (paw/mixer_rows.tl): `l` goes on to it.
  lane_strip: integer
  --- The columns in order, parts and lane strips, with the node of each
  --- lane strip.
  columns: function(): {integer}, {integer: types.GraphNode}
  geometry: Geometry
  strip_width: function(w: integer): integer
  fader_position: function(volume: number): number
  fader_volume: function(position: number): number
  fader_row: function(volume: number, rows: integer): integer
  --- How many columns the mixer drew since paw started, the kept ones
  --- left out: tests count work with it.
  draws: function(): integer
  --- The row under the cursor and its part (paw/mixer_rows.tl sets it).
  current: function(): Row, integer, integer
  --- What a row is called and holds (paw/mixer_rows.tl sets it).
  describe_row: function(id: integer, row: Row): string, string
  --- Listen to the moves of the cursor while a lane strip is chosen, so
  --- that a move to another part forgets it (paw/mixer_rows.tl sets it).
  follow_lane: function()
  curve_uri: function(self: Mixer): string, string
  --- The kernel may draw the body of a window (`paw.api.mixer_paint`).
  --- Only the parity tests turn it off.
  kernel_paints: boolean
  --- Why the kernel did not draw the body of the window in the frame
  --- drawn last, or nil.
  kernel_declined: string
  --- The kernel drew the body of the window in the frame drawn last: a
  --- move of the cursor alone draws it again (`view:moved`).
  kernel_painted: boolean
end

local view = Mixer
view.scroll, view.row = 0, "volume"
view.kernel_paints = true
view.window_state = {"scroll", "geometry", "row", "kernel_declined", "kernel_painted"}
view.window_fresh = {"geometry"}
view.window_scroll = {scroll = "left"}
view.window_kept = {
  fields = {"row"},
  get = function(window: integer): contracts.KeptValue return api.mixer_row(window) as contracts.KeptValue end,
  set = function(window: integer, _: string, value: contracts.KeptValue)
    api.mixer_row_set(window, value as string)
  end,
  copy = api.mixer_row_copy,
  forget = api.mixer_row_forget,
}
view.live_roles = {"meter", "peak"}
view.fader_position, view.fader_volume, view.fader_row = strip.fader_position, strip.fader_volume, strip.fader_row

--- Columns of the dB scale on the left.
local SCALE = 4
--- Columns of the rule before the VCAs, and of the `›` after the last column.
local RULE, MORE = 2, 2

--- Columns a strip takes on a screen `w` wide, the gap after it included.
function view.strip_width(w: integer): integer
  return w < 80 and 8 or 10
end

function view.draws(): integer
  return strip.draws
end

--- What the scale names: where the fader's cap is at each of these levels.
local marks = {6, 0, -6, -12, -24, -48}

--- The words of the title: how many strips, buses, VCAs and folders the
--- scope has.
local function counts(): string
  local win = paw.scope.window()
  return api.mixer_counts(win and win.id or 0)
end

--- True when part `id` is inside the group `group`, at any depth.
local function inside(id: integer, group: integer): boolean
  local at = paw.groups.of(id)
  local seen: {integer: boolean} = {}
  while at and not seen[at] do
    if at == group then
      return true
    end
    seen[at] = true
    at = paw.groups.of(at)
  end
  return false
end

--- True when the columns from `first` (counted from 1) to `last` fit in
--- `w` cells with the master: a VCA among them takes the rule, and a
--- column after them the `›`.
local function fits(list: {integer}, first: integer, last: integer, w: integer, sw: integer): boolean
  local width = SCALE + (last - first + 1) * sw + 1 + sw
  for i = first, last do
    if paw.vca.is_vca(list[i]) then
      width = width + RULE
      break
    end
  end
  if last < #list then
    width = width + MORE
  end
  return width <= w
end

--- How many columns from `first` show in `w` cells: one at least.
local function room(list: {integer}, first: integer, w: integer, sw: integer): integer
  local n = 1
  while first + n <= #list and fits(list, first, first + n, w, sw) do
    n = n + 1
  end
  return n
end

--- The bracket over the columns of each group that shows: `╭─Drums──╮`
--- from the group's column to its last member's.
local function brackets(body: Buf, columns: {integer}, xs: {integer}, sw: integer)
  local g = paw.draw.g
  for i, id in ipairs(columns) do
    if paw.groups.is_group(id) and #paw.groups.members(id) > 0 then
      local last = i
      while columns[last + 1] and inside(columns[last + 1], id) do
        last = last + 1
      end
      local from, to = xs[i] + 1, xs[last] + sw - 1
      local name = (api.part_get as function(integer, string): string)(id, "name")
      local inner = to - from - 1
      local text = g.h .. name
      local have = api.str_width(text)
      text = have > inner and util.fit(text, inner) or text .. string.rep(g.h, inner - have)
      local line = g.tl .. text .. g.tr
      body:text(from, 0, line, "PartIndex")
    end
  end
end

--- The scale beside the first strip, on the rows the fader's cap takes.
local function scale(body: Buf, block: Placed)
  if not block or block.rows < 6 then
    return
  end
  local last: integer
  for _, mark in ipairs(marks) do
    local row = block.y + block.rows - 1 - strip.fader_row(mark, block.rows)
    local label = (mark > 0 and "+" or "") .. mark
    if row ~= last then
      body:text(SCALE - 1 - #label, row, label, mark == 0 and "FaderZero" or "MeterScale")
    end
    last = row
  end
end

--- The parts that have a column: each row of the arrange view whose part
--- has a head in the mix filter of the project graph, and each folder.
local function column_parts(): {integer}, {integer: types.GraphNode}
  local mix = graph.project({filter = "mix"})
  local heads: {integer: boolean} = {}
  local strips: {integer: {types.GraphNode}} = {}
  local lane_nodes: {integer: types.GraphNode} = {}
  for _, node in ipairs(mix.nodes) do
    if node.role and graph.head(node.part) == node.id then
      heads[node.part] = true
    elseif node.role then
      strips[node.part] = strips[node.part] or {}
      table.insert(strips[node.part], node)
    end
  end
  local out: {integer} = {}
  for _, id in ipairs(paw.groups.rows()) do
    if heads[id] or not graph.head(id) then
      out[#out + 1] = id
      for _, node in ipairs(strips[id] or {}) do
        out[#out + 1] = node.id
        lane_nodes[node.id] = node
      end
    end
  end
  return out, lane_nodes
end

view.columns = column_parts

--- The rows of the strips that the set of the mixer holds, while the
--- window has the keys.
local function set_rows(focused: boolean): {integer: boolean}
  local out: {integer: boolean} = {}
  local sel = focused and selection.get()
  if sel and sel.view == "mixer" then
    selection.each(
      sel,
      function(region: contracts.Region)
        for r = math.floor(region.r0), math.floor(region.r1) do
          out[r] = true
        end
      end
    )
  end
  return out
end

--- The roles that the painter of the kernel draws as paw/roles/widgets.lua
--- defines them: Lua draws the strips when one is defined again.
local KERNEL_ROLES: {string} = {"chip", "button", "switch", "knob", "fader", "meter", "peak", "label"}
local core_roles: {string: contracts.Role<contracts.MarkProps>} = {}
for _, name in ipairs(KERNEL_ROLES) do
  core_roles[name] = paw.roles.registry:get(name)
end

--- Why Lua draws the strips of the body, or nil when the kernel may.
local function lua_draws(self: Mixer, ctx: contracts.RenderContext): string
  if not (self.kernel_paints and ctx and ctx.win) or paw.ui.scene_drawing then
    return "the kernel does not draw here"
  end
  if self.lane_strip then
    return "a strip of a lane"
  end
  if paw.ui.painting("mixer", "strip") or paw.ui.painting("mixer", "strip_foot") then
    return "a layer of the strips"
  end
  for name, spec in pairs(core_roles) do
    if paw.roles.registry:get(name) ~= spec then
      return "the role " .. name .. " defined again"
    end
  end
end

--- The groups that mark the row of the cursor: filled in the window with
--- the keys, hollow in another window (paw/cursor_focus.tl).
local function row_mark(focused: boolean): types.MixerRowMark
  return {
    line = cursor_focus.style(focused, "CursorLine"),
    mark = cursor_focus.style(focused, "CursorLineMark"),
    switch = cursor_focus.style(focused, "Cursor"),
  }
end

--- The row under the cursor, its part, and the text of the title bar.
local function cursor_row(focused: boolean): Row, integer, string
  local row, row_part: Row, integer
  if view.current then
    row, row_part = view.current()
  end
  local here: string
  if row and focused then
    local lane: types.GraphNode
    if view.lane_strip then
      local _, lane_nodes = column_parts()
      lane = lane_nodes[row_part]
    end
    if lane then
      local name, value = view.describe_row(row_part, row)
      here = lane.name .. " " .. name .. " " .. value
    else
      local text = api.mixer_row_text(row_part, row.key)
      here = text and text.title
    end
  end
  return row, row_part, here
end

--- The title bar of the window `buf` with the keys, which the kernel draws
--- again on a move of the cursor alone: none when a winbar adds to it.
local function kernel_title(buf: Buf, ctx: contracts.RenderContext): types.MixerTitle
  local winbar = paw.statusline and paw.statusline.winbar("mixer", true)
  if not (ctx.focused and ctx.win) or winbar then
    return nil
  end
  local b = buf
  return {
    window = (ctx.win as contracts.Window).id,
    name = "Mixer",
    area = {x = b.x, y = b.y, w = buf.width, h = buf.height},
    clip = {x = b.cx, y = b.cy, w = b.cw, h = b.ch},
  }
end

--- What the painter of the kernel takes of the window: its rows, the
--- body under the title bar, the cursor and the set of visual mode, and
--- the title bar `title`.
local function kernel_window(
  self: Mixer, body: Buf, ctx: contracts.RenderContext, row: Row, title?: types.MixerTitle
): types.MixerWindow
  local b = body as {string: integer}
  local chosen: {integer} = {}
  for r in pairs(set_rows(ctx.focused)) do
    chosen[#chosen + 1] = r
  end
  table.sort(chosen)
  local win = paw.scope.window()
  local here: types.MixerHere
  if row then
    here = {kind = row.kind as types.MixerRowKind, index = row.index, field = row.field}
  end
  return {
    rows = win and win.id or 0,
    body = {x = b.x, y = b.y, w = body.width, h = body.height},
    clip = {x = b.cx, y = b.cy, w = b.cw, h = b.ch},
    cursor_part = paw.cursor.part_id(),
    here = here,
    row_mark = row_mark(ctx.focused),
    chosen = chosen,
    scroll = self.scroll or 0,
    master_colour = paw.theme.palette.dim,
    title = title,
  }
end

--- Take what the painter of the kernel drew of the body: its hits, its
--- scroll and the places of its strips. False when it declined. A move
--- of the cursor alone (`moved`) keeps the hits, the scroll and the
--- places of the frame before.
local function kernel_took(self: Mixer, body: Buf, painted: types.PaintedMixer, moved?: boolean): boolean
  if painted.declined then
    self.kernel_declined = painted.declined
    return false
  end
  if moved then
    return true
  end
  for _, h in ipairs(painted.hits) do
    body:hit(h.x, h.y, h.w, h.h, h.action as contracts.HitAction)
  end
  self.scroll = painted.scroll
  self.geometry = {sw = painted.sw, shown = painted.shown, strips = painted.strips as {Placed}}
  return true
end

--- The body drawn by the painter of the kernel: true when it drew it.
local function kernel_body(self: Mixer, buf: Buf, body: Buf, ctx: contracts.RenderContext, row: Row): boolean
  self.kernel_declined, self.kernel_painted = lua_draws(self, ctx), false
  if self.kernel_declined then
    return false
  end
  local painted = api.mixer_paint(kernel_window(self, body, ctx, row, kernel_title(buf, ctx)), paw.ui.live_drawing())
  if not kernel_took(self, body, painted) then
    return false
  end
  paw.ui.kernel_live(painted.live)
  self.kernel_painted = true
  return true
end

function view:render(buf?: Buf, ctx?: contracts.RenderContext)
  if view.follow_lane then
    view.follow_lane()
  end
  local g = paw.draw.g
  local row, row_part, here = cursor_row(ctx.focused)
  local body = paw.ui.titlebar(buf, {name = "Mixer", context = counts(), focused = ctx.focused, right = here})
  if kernel_body(self, buf, body, ctx, row) then
    return
  end
  local list, lane_nodes = column_parts()
  local w, h = body.width, body.height
  body:fill(0, 0, w, h, " ", "PartHeader")
  local sw = view.strip_width(w + 1)
  local cursor_part = paw.cursor.part_id()
  local cursor_column = lane_nodes[row_part] and row_part or cursor_part
  local index = 1
  for i, id in ipairs(list) do
    if id == cursor_column then
      index = i
    end
  end
  if songmaster.is(cursor_part) then
    index = #list
  end
  local scroll = math.max(0, math.min(self.scroll or 0, index - 1))
  while index > scroll + room(list, scroll + 1, w, sw) do
    scroll = scroll + 1
  end
  while scroll > 0 and scroll + 1 + room(list, scroll, w, sw) > #list + 1 do
    scroll = scroll - 1
  end
  self.scroll = scroll
  local shown = math.min(room(list, scroll + 1, w, sw), #list - scroll)
  local top = 0
  for i = 1, #list do
    local group = paw.groups.is_group(list[i]) and #paw.groups.members(list[i]) > 0
    if not lane_nodes[list[i]] and (paw.vca.is_vca(list[i]) or group) then
      top = 1
    end
  end
  local chosen = set_rows(ctx.focused)
  local row_groups = row_mark(ctx.focused)
  local columns, xs, strips: {integer}, {integer}, {Placed} = {}, {}, {}
  local x, ruled, block = SCALE, false, nil as Placed
  for i = 1, shown do
    local id = list[scroll + i]
    local lane_node = lane_nodes[id]
    if lane_node then
      local owner = api.part_get(lane_node.part)
      local on = id == cursor_column
      local placed = strip.draw_lane(
        body, x, {node = lane_node, part = owner, index = scroll + i, selected = on, width = sw, top = top}
      )
      if on and row then
        strip.mark_row(body, placed, row, row_groups)
      end
      strips[#strips + 1] = placed
      x = x + sw
      goto continue
    end
    if paw.vca.is_vca(id) and not ruled then
      ruled = true
      body:fill(x + 1, 0, 1, h, g.rule, "Rule")
      body:text(x + RULE + 1, 0, "VCA", "PartIndex")
      x = x + RULE
    end
    local folded = paw.groups.is_group(id) and paw.groups.folded(id)
    local selected = id == cursor_column or chosen[scroll + i]
    block = strip.draw(
      body,
      x,
      {
        part = api.part_get(id),
        index = scroll + i,
        selected = selected,
        here = selected and row or nil,
        width = sw,
        mark = folded and g.closed or nil,
        top = top,
      }
    )
    if selected and row then
      strip.mark_row(body, block, row, row_groups)
    end
    columns[#columns + 1], xs[#xs + 1], strips[#strips + 1] = id, x, block
    x = x + sw
    ::continue::
  end
  if scroll + shown < #list then
    body:text(x - 1, top, g.more, "PartIndex")
    x = x + MORE
  end
  body:fill(x, 0, 1, h, g.strip_sep, "Rule")
  local master_id = songmaster.id()
  local on_master = cursor_part == master_id
  local master = strip.draw(
    body,
    x + 1,
    {
      part = api.part_get(master_id),
      selected = on_master,
      here = on_master and row or nil,
      width = sw,
      top = top,
    }
  )
  if on_master and row then
    strip.mark_row(body, master, row, row_groups)
  end
  strips[#strips + 1] = master
  if top > 0 then
    brackets(body, columns, xs, sw)
  end
  scale(body, master or block)
  self.geometry = {sw = sw, shown = shown, strips = strips}
end

--- A move of the cursor alone since the whole frame drawn last, when the
--- kernel did not draw it itself (a winbar, visual mode): the title bar
--- again, and the body that the kernel drew again with its live parts
--- kept. False when the frame must be whole.
function view:moved(buf: Buf, ctx: contracts.RenderContext): boolean
  if not self.kernel_painted or lua_draws(self, ctx) then
    return false
  end
  local row, _, here = cursor_row(ctx.focused)
  local body = paw.ui.titlebar(buf, {name = "Mixer", context = counts(), focused = ctx.focused, right = here})
  return kernel_took(self, body, api.mixer_moved(kernel_window(self, body, ctx, row)), true)
end

--- What a window of the mixer shows besides what events announce (the
--- screen keeps the window while it is the same): its scroll.
function view:stamp(_?: contracts.RenderContext): string
  return tostring(self.scroll) .. " " .. selection.stamp()
end

paw.ui.view("mixer", view)
return Mixer
