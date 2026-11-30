--- The layout of the graph view: nodes in columns by the depth of the
--- signal, and wires drawn in cells. The view (paw/views/graph.tl) gives
--- it the nodes and the wires, and takes back where each node is and the
--- cells of each wire. The module knows no project and no screen, so a
--- test can lay out any graph.
---
--- The steps:
---
--- 1. A node with no audio input has column 0. Each other node has column
---    1 plus the largest column of the nodes that feed it. A node with an
---    input and no output, and each `sink`, takes the last column.
--- 2. The nodes of column 0 come in the order of `rank`. Each takes its
---    rows, and one free row follows it for the branches of its sends.
--- 3. A node of another column takes the middle row of the rows that feed
---    it, else the nearest free row, down first. A row is not free where a
---    long wire passes.
--- 4. A wire goes right on its row. In the channel before the column of
---    its end, it goes up or down on a rail, then right into its end. The
---    wires into one port share one rail, and the rails of a channel do
---    not overlap.
--- 5. A send rides on its wire: its label sits in the channel after the
---    node that feeds it, on the row under the node.
--- 6. With `keys_in_margin`, a key wire between two nodes of column 0 goes
---    in the left margin, and it sets no column.
local record M
  --- A node: its card is `width` cells wide and `height` rows high.
  --- `rank` orders column 0, and a `sink` takes the last column.
  record Node
    id: integer
    width: integer
    height: integer
    rank: integer
    sink: boolean
  end

  --- What a wire carries, for its column and its glyphs.
  enum Kind
    "audio"
    "key"
    "control"
  end

  --- A wire from node `from` into node `to`, at the row `port` of the card
  --- of its end (0 for the first row). `label` is the label of a send
  --- that rides on the wire, and `id` the node that the cursor stops on
  --- for it.
  record Wire
    from: integer
    to: integer
    kind: Kind
    default: boolean
    port: integer
    label: string
    id: integer
  end

  --- Where a node is: its column, its first row and its first cell.
  record Placed
    id: integer
    col: integer
    row: integer
    x: integer
    width: integer
    height: integer
  end

  --- One cell of a wire: its glyph, and whether it is dim (only default
  --- wires pass there).
  record Cell
    glyph: string
    dim: boolean
  end

  --- A text that the layout puts at `x`, `row`: the label of a send.
  record Label
    x: integer
    row: integer
    text: string
    id: integer
    wire: integer
  end

  --- The result: the place of each node, the cells of the wires by row
  --- and column, the labels, the nodes of each column by row, the left
  --- cell of each column, and the size.
  record Laid
    nodes: {integer: Placed}
    cells: {integer: {integer: Cell}}
    labels: {Label}
    columns: {{integer}}
    xs: {integer}
    width: integer
    height: integer
    --- The cells of each wire, by its index in the wires given.
    paths: {integer: {{integer}}}
  end

  record Options
    --- The cells before column 0, for the key wires.
    margin: integer
    keys_in_margin: boolean
  end
end

local type Node = M.Node
local type Wire = M.Wire
local type Laid = M.Laid

local UP, DOWN, LEFT, RIGHT = 1, 2, 4, 8

local SOLID: {integer: string} = {
  [LEFT] = "─",
  [RIGHT] = "─",
  [LEFT + RIGHT] = "─",
  [UP] = "│",
  [DOWN] = "│",
  [UP + DOWN] = "│",
  [DOWN + RIGHT] = "┌",
  [DOWN + LEFT] = "┐",
  [UP + RIGHT] = "└",
  [UP + LEFT] = "┘",
  [UP + DOWN + RIGHT] = "├",
  [UP + DOWN + LEFT] = "┤",
  [LEFT + RIGHT + DOWN] = "┬",
  [LEFT + RIGHT + UP] = "┴",
  [UP + DOWN + LEFT + RIGHT] = "┼",
}

--- What one group of wires (the wires into one port) leaves in a cell.
local record Mark
  dirs: integer
  dashed: boolean
  dim: boolean
end

--- The marks of each group in each cell, while the layout draws.
local type Grid = {integer: {integer: {string: Mark}}}

local function has(dirs: integer, bit: integer): boolean
  return math.floor(dirs / bit) % 2 == 1
end

local function add(dirs: integer, bit: integer): integer
  return has(dirs, bit) and dirs or dirs + bit
end

local function put(grid: Grid, x: integer, y: integer, group: string, bit: integer, wire: Wire)
  grid[y] = grid[y] or {}
  local row = grid[y]
  row[x] = row[x] or {}
  local mark = row[x][group]
  if not mark then
    mark = {dirs = 0, dashed = true, dim = true}
    row[x][group] = mark
  end
  mark.dirs = add(mark.dirs, bit)
  mark.dashed = mark.dashed and wire.kind ~= "audio"
  mark.dim = mark.dim and wire.default
end

--- A horizontal run from `x1` to `x2` on row `y`, each cell joined to
--- the cells beside it.
local function across(grid: Grid, x1: integer, x2: integer, y: integer, group: string, wire: Wire, path: {{integer}})
  if x2 < x1 then
    return
  end
  for x = x1, x2 do
    if x > x1 then
      put(grid, x, y, group, LEFT, wire)
    end
    if x < x2 then
      put(grid, x, y, group, RIGHT, wire)
    end
    path[#path + 1] = {x, y}
  end
end

--- A vertical run from `y1` to `y2` in column `x`.
local function along(grid: Grid, x: integer, y1: integer, y2: integer, group: string, wire: Wire, path: {{integer}})
  local a, b = math.min(y1, y2), math.max(y1, y2)
  for y = a, b do
    if y > a then
      put(grid, x, y, group, UP, wire)
    end
    if y < b then
      put(grid, x, y, group, DOWN, wire)
    end
    path[#path + 1] = {x, y}
  end
end

--- The glyph of a cell: the vertical of one group stays where it crosses
--- the horizontal of another, and the groups that join show the joint.
local function glyph(marks: {string: Mark}): M.Cell
  local count, through, all, dashed, dim = 0, nil as Mark, 0, true, true
  for _, mark in pairs(marks) do
    count = count + 1
    if has(mark.dirs, UP) and has(mark.dirs, DOWN) and not has(mark.dirs, LEFT) and not has(mark.dirs, RIGHT) then
      through = mark
    end
    all = all | mark.dirs
    dashed = dashed and mark.dashed
    dim = dim and mark.dim
  end
  if count > 1 and through then
    all, dashed, dim = through.dirs, through.dashed, through.dim
  end
  if dashed and (all == LEFT + RIGHT or all == LEFT or all == RIGHT) then
    return {glyph = "┄", dim = dim}
  elseif dashed and (all == UP + DOWN or all == UP or all == DOWN) then
    return {glyph = "┆", dim = dim}
  end
  return {glyph = SOLID[all] or "─", dim = dim}
end

--- The column of each node by the depth of the signal (step 1).
local function columns_of(nodes: {Node}, wires: {Wire}): {integer: integer}, integer
  local feeders: {integer: {integer}} = {}
  local feeds: {integer: boolean} = {}
  local known: {integer: boolean} = {}
  for _, node in ipairs(nodes) do
    known[node.id] = true
  end
  for _, wire in ipairs(wires) do
    if wire.kind == "audio" and known[wire.from] and known[wire.to] then
      feeders[wire.to] = feeders[wire.to] or {}
      table.insert(feeders[wire.to], wire.from)
      feeds[wire.from] = true
    end
  end
  local col: {integer: integer} = {}
  local function depth(id: integer, seen: {integer: boolean}): integer
    if col[id] then
      return col[id]
    end
    if seen[id] then
      return 0
    end
    seen[id] = true
    local d = 0
    for _, from in ipairs(feeders[id] or {}) do
      d = math.max(d, depth(from, seen) + 1)
    end
    col[id] = d
    return d
  end
  local last, before, any_sink = 0, 0, false
  for _, node in ipairs(nodes) do
    local d = depth(node.id, {})
    last = math.max(last, d)
    if node.sink then
      any_sink = true
    else
      before = math.max(before, d)
    end
  end
  if any_sink then
    last = math.max(last, before + 1)
  end
  for _, node in ipairs(nodes) do
    if node.sink or (feeders[node.id] and not feeds[node.id]) then
      col[node.id] = last
    end
  end
  return col, last
end

--- Whether the rows from `row` for `height` rows are free in `used`.
local function free(used: {integer: boolean}, row: integer, height: integer): boolean
  for r = row, row + height - 1 do
    if used[r] then
      return false
    end
  end
  return true
end

--- The nearest free place to `want` for `height` rows, down first.
local function nearest(used: {integer: boolean}, want: integer, height: integer): integer
  for step = 0, 4096 do
    if free(used, want + step, height) then
      return want + step
    end
    if want - step >= 0 and free(used, want - step, height) then
      return want - step
    end
  end
  return want
end

--- Lay out `nodes` and `wires` (see the steps at the top of the module).
function M.lay(nodes: {Node}, wires: {Wire}, opts?: M.Options): Laid
  local margin = opts and opts.margin or 0
  local in_margin = opts and opts.keys_in_margin
  local col, last = columns_of(nodes, wires)
  local by_id: {integer: Node} = {}
  for _, node in ipairs(nodes) do
    by_id[node.id] = node
  end
  local cols: {{Node}} = {}
  for c = 0, last do
    cols[c + 1] = {}
  end
  for _, node in ipairs(nodes) do
    table.insert(cols[col[node.id] + 1], node)
  end
  table.sort(cols[1], function(a: Node, b: Node): boolean return (a.rank or 0) < (b.rank or 0) end)
  local sends: {integer: integer} = {}
  local outs: {integer: {Wire}} = {}
  local ins: {integer: {Wire}} = {}
  for _, wire in ipairs(wires) do
    if by_id[wire.from] and by_id[wire.to] then
      if wire.label then
        sends[wire.from] = (sends[wire.from] or 0) + 1
      end
      outs[wire.from] = outs[wire.from] or {}
      table.insert(outs[wire.from], wire)
      ins[wire.to] = ins[wire.to] or {}
      table.insert(ins[wire.to], wire)
    end
  end
  local placed: {integer: M.Placed} = {}
  local entry: {Wire: integer} = {}
  local used: {integer: {integer: boolean}} = {}
  for c = 0, last do
    used[c] = {}
  end
  --- The row where a wire leaves its start: the row of the node, or the
  --- row of the branch of its send.
  local function leave(node: M.Placed)
    local branch = node.row + node.height
    for _, wire in ipairs(outs[node.id] or {}) do
      if wire.label then
        entry[wire] = branch
        branch = branch + 1
      else
        entry[wire] = node.row
      end
      local to = col[wire.to]
      if wire.kind == "audio" and to then
        for k = node.col + 1, to - 1 do
          used[k][entry[wire]] = true
        end
      end
    end
  end
  local row = 0
  for _, node in ipairs(cols[1]) do
    local height = node.height or 1
    placed[node.id] = {id = node.id, col = 0, row = row, width = node.width, height = height}
    for r = row, row + height - 1 do
      used[0][r] = true
    end
    leave(placed[node.id])
    row = row + height + math.max(1, sends[node.id] or 0)
  end
  for c = 1, last do
    local list = cols[c + 1]
    local want: {Node: number} = {}
    for _, node in ipairs(list) do
      local rows: {integer} = {}
      for _, wire in ipairs(ins[node.id] or {}) do
        local start = placed[wire.from]
        if start and entry[wire] then
          rows[#rows + 1] = entry[wire] - (wire.port or 0)
        end
      end
      table.sort(rows)
      local n = #rows
      want[node] = n == 0 and 0 or (rows[math.floor((n + 1) / 2)] + rows[math.floor(n / 2) + 1]) / 2
    end
    table.sort(
      list,
      function(a: Node, b: Node): boolean
        if want[a] ~= want[b] then
          return want[a] < want[b]
        end
        return (a.rank or 0) < (b.rank or 0)
      end
    )
    for _, node in ipairs(list) do
      local height = node.height or 1
      local at = nearest(used[c], math.floor(want[node]), height)
      placed[node.id] = {id = node.id, col = c, row = at, width = node.width, height = height}
      for r = at, at + height - 1 do
        used[c][r] = true
      end
      leave(placed[node.id])
    end
  end
  local laid: Laid = {nodes = placed, cells = {}, labels = {}, columns = {}, xs = {}, paths = {}}
  for c = 0, last do
    local ids: {integer} = {}
    for _, node in ipairs(cols[c + 1]) do
      ids[#ids + 1] = node.id
    end
    table.sort(ids, function(a: integer, b: integer): boolean return placed[a].row < placed[b].row end)
    laid.columns[c + 1] = ids
  end
  local rails: {integer: {string}} = {}
  local spans: {string: {integer}} = {}
  local label_room: {integer: integer} = {}
  local function group_of(wire: Wire): string
    return wire.to .. ":" .. (wire.port or 0)
  end
  local margin_wire: {Wire: boolean} = {}
  for _, wire in ipairs(wires) do
    local a, b = placed[wire.from], placed[wire.to]
    if a and b then
      if in_margin and wire.kind ~= "audio" then
        margin_wire[wire] = a.col == 0 and b.col == 0
      elseif b.col > a.col then
        local group = group_of(wire)
        local y = entry[wire]
        local target = b.row + (wire.port or 0)
        if not spans[group] then
          spans[group] = {target, target, b.col}
          rails[b.col - 1] = rails[b.col - 1] or {}
          table.insert(rails[b.col - 1], group)
        end
        local span = spans[group]
        span[1], span[2] = math.min(span[1], y), math.max(span[2], y)
      end
      if wire.label then
        label_room[a.col] = math.max(label_room[a.col] or 0, utf8.len(wire.label) or #wire.label)
      end
    end
  end
  local lane_of: {string: integer} = {}
  local count: {integer: integer} = {}
  for c = 0, last - 1 do
    local list = rails[c] or {}
    table.sort(
      list,
      function(a: string, b: string): boolean
        if spans[a][1] ~= spans[b][1] then
          return spans[a][1] < spans[b][1]
        end
        return a < b
      end
    )
    local ends: {integer} = {}
    for _, group in ipairs(list) do
      local lane = nil as integer
      for i, stop in ipairs(ends) do
        if stop < spans[group][1] then
          lane = i
          break
        end
      end
      if not lane then
        lane = #ends + 1
      end
      ends[lane] = spans[group][2]
      lane_of[group] = lane
    end
    count[c] = #ends
  end
  local x = margin
  local width_of: {integer: integer} = {}
  local branch_x: {integer: integer} = {}
  local rail_x: {integer: integer} = {}
  for c = 0, last do
    laid.xs[c + 1] = x
    local w = 0
    for _, node in ipairs(cols[c + 1]) do
      w = math.max(w, node.width)
    end
    width_of[c] = w
    if c < last then
      local start = x + w + 1
      branch_x[c] = start + 2
      local t0 = label_room[c] and (start + 2 + label_room[c] + 3) or (start + 2)
      rail_x[c] = t0
      x = t0 + 2 * math.max(1, count[c] or 0) + 2
    else
      x = x + w
    end
  end
  laid.width = x
  local grid: Grid = {}
  local margin_ends: {M.Label} = {}
  local function rail(group: string): integer
    local span = spans[group]
    return rail_x[span[3] - 1] + 2 * ((lane_of[group] or 1) - 1)
  end
  for index, wire in ipairs(wires) do
    local a, b = placed[wire.from], placed[wire.to]
    local path: {{integer}} = {}
    laid.paths[index] = path
    if a and b and margin_wire[wire] then
      local mx = math.max(0, wire.kind == "control" and margin - 4 or margin - 2)
      local y1, y2 = a.row, b.row + (wire.port or 0)
      local top, bottom = math.min(y1, y2), math.max(y1, y2)
      for y = top + 1, bottom - 1 do
        put(grid, mx, y, wire.kind, UP + DOWN, wire)
        path[#path + 1] = {mx, y}
      end
      margin_ends[#margin_ends + 1] = {x = mx, row = top, text = top == y1 and "╭┄" or "╭▶", wire = index}
      margin_ends[#margin_ends + 1] = {x = mx, row = bottom, text = bottom == y2 and "╰▶" or "╰┄", wire = index}
    elseif a and b and b.col > a.col then
      local group = group_of(wire)
      local y = entry[wire]
      local start = laid.xs[a.col + 1] + width_of[a.col] + 1
      local tx = rail(group)
      if wire.label then
        local bx = branch_x[a.col]
        across(grid, start, bx, a.row, group, wire, path)
        along(grid, bx, a.row, y, group, wire, path)
        put(grid, bx, y, group, RIGHT, wire)
        local lx = bx + 2
        laid.labels[#laid.labels + 1] = {x = lx, row = y, text = wire.label, id = wire.id, wire = index}
        across(grid, bx, lx - 1, y, group, wire, path)
        across(grid, lx + (utf8.len(wire.label) or #wire.label), tx, y, group, wire, path)
      else
        across(grid, start, tx, y, group, wire, path)
      end
      local target = b.row + (wire.port or 0)
      along(grid, tx, y, target, group, wire, path)
      local into = laid.xs[b.col + 1] - 2
      across(grid, tx, into, target, group, wire, path)
      laid.labels[#laid.labels + 1] = {
        x = into, row = target, text = wire.kind == "audio" and "▶" or "▷", wire = index
      }
    end
  end
  for _, label in ipairs(margin_ends) do
    local above = grid[label.row - 1] and grid[label.row - 1][label.x]
    local below = grid[label.row + 1] and grid[label.row + 1][label.x]
    local text = label.text
    if above and below then
      text = "├" .. text:sub(4)
    elseif above and text:sub(1, 3) == "╭" then
      text = "├" .. text:sub(4)
    elseif below and text:sub(1, 3) == "╰" then
      text = "├" .. text:sub(4)
    end
    laid.labels[#laid.labels + 1] = {x = label.x, row = label.row, text = text, wire = label.wire}
  end
  local height = 0
  for _, node in pairs(placed) do
    height = math.max(height, node.row + node.height)
  end
  for _, wire in ipairs(wires) do
    if entry[wire] then
      height = math.max(height, entry[wire] + 1)
    end
  end
  for y, row_marks in pairs(grid) do
    laid.cells[y] = {}
    for gx, marks in pairs(row_marks) do
      laid.cells[y][gx] = glyph(marks)
    end
  end
  for id, node in pairs(placed) do
    node.x = laid.xs[node.col + 1]
    placed[id] = node
  end
  laid.height = height
  return laid
end

return M
