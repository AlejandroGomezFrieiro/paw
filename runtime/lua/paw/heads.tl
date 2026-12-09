-- The heads of the arrange view's rows: the cells left of the rule that
-- show a part, an automation lane or the tempo lane. A head is a record in
-- a registry by name. A kind of part (`head` in
-- `paw.kinds.define("part", ...)`) names one, and paw takes the first
-- name that is registered: the head of the part's kind, then `nest` on
-- the return row of a subproject, the default head last. The row of an
-- automation lane takes `curve`, and the tempo lane's row `tempo`. The
-- core defines these heads with the same calls as an extension:
--
--   paw.heads.define("vocal", {
--     rows = function(size) return 3 end,
--     render = function(ctx)
--       ctx:line(0, { "badge", "name" }, { "chips" })
--       ctx:text(1, 1, ctx.width - 2, "Kitane", "PartInfo")
--     end,
--     keys = { { lhs = "s", run = "utau.singer", desc = "Choose the singer" } },
--   })
--
-- A head draws with pieces (paw/heads/pieces.tl): the name, the chips,
-- the meter. The default heads are made of them (paw/heads/default.tl).
--
-- The core keeps the frame of each row: the part column, the stripe with
-- the colour and the selection, the rule, and the lit flags (a mute, a
-- solo, an arm or a monitor that is on and that the head does not show).
-- It keeps the keys of the view too: a head adds keys only on
-- `<localleader>`, and only while the cursor is on one of its rows.
--
-- A head that fails, or runs longer than `paw.opt.head_limit`, is out
-- until it is defined again: paw says so once and draws the default head
-- on its rows. A head draws again only when what it shows changes: its
-- cells are kept (`buf:keep`) by a key of all that it reads.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local songmaster = require("paw.songmaster")
local registry = require("paw.registry")
local options = require("paw.options")
local limit = require("paw.limit")
local events = require("paw.events")
local folds = require("paw.folds")
local kernel = require("paw.events.kernel")
local lane_derive = require("paw.lane_derive")
local producers = require("paw.producers")
local native = require("paw.keymap.native")
local view_state = require("paw.view_state")
local reads = require("paw.reads")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type partial = require("paw.partial")
local type DrawModule = require("paw.draw")
local type KeymapModule = require("paw.keymap")
local type UiModule = require("paw.ui")
local type UtilModule = require("paw.util")

local type Head = contracts.Head
local type Piece = contracts.HeadPiece
local type Subject = contracts.HeadSubject
local type HeadWidth = contracts.HeadWidth
local type HeadAction = contracts.HeadAction
local type Buf = contracts.Buf

--- paw/cursor.tl, the part of it that this module reads.
local record Cursor
  part_id: function(): integer
  lane_id: function(): integer
end
--- paw/nest.tl, the part of it that this module reads.
local record Nest
  returns: function(row: integer, map?: types.RowMap): integer
end
--- paw/scope.tl, the part of it that this module reads.
local record Scope
  nest: function(): {string: integer}
end
--- paw/audio.lua, the part of it that this module reads.
local record Audio
  level: function(t: types.Part): number
end
local record Paw is partial.Paw
  util: UtilModule
  audio: Audio
  draw: DrawModule
  keymap: KeymapModule
  ui: UiModule
  cursor: Cursor
  nest: Nest
  scope: Scope
  cmd: function(line: string)
end
local paw = (_G as {string: Paw}).paw
local opt = options.opt

--- A press of the pointer that a head asked for: the cells in the view's
--- columns and lines, what it does, and a word for it.
local record Hit
  x: integer
  y: integer
  w: integer
  h: integer
  action: HeadAction
  name: string
  subject: Subject
end

--- What the arrange view gives to draw the head of one row: the buffer of
--- the headers (the stripe in its first column), the row's lines, the
--- part's id, whether it has an audio input, its color, its place among
--- the parts drawn (nil for the master), whether the cursor is on it, its
--- colours, and the first column of `buf` in the view. `part` is the part
--- as `part_get` gives it: the head reads it when it draws, and reads it
--- itself when the caller does not give it.
local record Row
  buf: Buf
  y: integer
  h: integer
  id: integer
  input: boolean
  colour: string
  part: types.Part
  index: integer
  selected: boolean
  hue: DrawModule.Hue
  x: integer
  --- The row map of the window, read once for the frame.
  map: types.RowMap
end

--- The part of a row as `part_get` gives it, read once for the row.
local function part_of(row: Row): types.Part
  if not row.part then
    row.part = api.part_get(row.id)
  end
  return row.part
end

--- The gestures of the pointer that the pieces of the core start: the
--- arrange view's mouse code (paw/views/arrange_mouse.tl) sets them.
local record Gestures
  flag: function(s: Subject, e: contracts.MouseEvent, flag: string)
  volume: function(s: Subject, e: contracts.MouseEvent)
  peak: function(s: Subject, e: contracts.MouseEvent)
  pan: function(s: Subject, e: contracts.MouseEvent)
  input: function(s: Subject, e: contracts.MouseEvent)
  fold: function(s: Subject, e: contracts.MouseEvent)
end

--- What the arrange view gives to draw the head of a lane's row: the
--- buffer of the headers, the row's lines, its subject, the part and the
--- automation lane (both nil on the tempo lane's row), whether the cursor
--- is on it, and the style of the thin stripe in the first column (nil:
--- no stripe).
local record LaneRow
  buf: Buf
  y: integer
  h: integer
  subject: Subject
  part: types.Part
  lane: types.Lane
  selected: boolean
  stripe: string
end

--- A row of a window that the painter of the kernel draws, as
--- `kernel_heads` takes it: the part (or the master), the row's lines in
--- the buffer of the headers, the part's place among the parts drawn (nil
--- for the master), the curve lane that the row shows (nil for the row of
--- a part), and whether the cursor is on the row.
local record KernelRow
  id: integer
  y: integer
  h: integer
  index: integer
  lane: types.Lane
  selected: boolean
end

local record M
  type Hit = Hit
  type Row = Row
  type LaneRow = LaneRow
  type KernelRow = KernelRow
  --- The heads by name, with the extension that defined each one. A new
  --- head of a name hides the old one until it goes.
  heads: registry.Registry<Head>
  --- The pieces by name, with the extension that defined each one.
  pieces: registry.Registry<Piece>
  --- How many heads paw drew since it started: tests count work with it.
  draws: integer
  --- The heads that are out, by name, with the first line of the error.
  out: {string: string}
  --- The gestures that the pieces of the core start.
  gestures: Gestures
  --- The marks on each part (`paw.view.set_marks`) for the frame that the
  --- arrange view draws in Lua, by part.
  part_marks: {integer: {types.ViewMark}}
  define: function(name: string, spec: Head): Head
  builtin: function(name: string, spec: Head): Head
  remove: function(name: string)
  piece: function(name: string, spec: Piece): Piece
  compose: function(lines: {contracts.HeadLine | string}): function(ctx: contracts.HeadContext)
  subject: function(part: integer, map?: types.RowMap): Subject
  of: function(s: Subject): Head
  class_of: function(width: integer): HeadWidth
  begin_layout: function(width: integer)
  wish: function(part: integer, map?: types.RowMap): integer
  draw: function(row: Row): {Hit}
  draw_lane_row: function(row: LaneRow)
  scope: function(part: integer): string
  describe: function(part: integer): {string}
  keep_core_pieces: function()
  live_place: function(
    ctx: contracts.HeadContext, name: string, x: integer, y: integer, w: integer, h: integer
  ): boolean
  kernel_hits: function(part: integer, map: types.RowMap, hits: {types.HeadHit}, out: {Hit})
  kernel_heads: function(
    window: integer, buf: Buf, x: integer, clip: types.PaintRect, rows: {KernelRow}, map: types.RowMap
  ): {Hit}
  kernel_moved_hits: function(window: integer, x: integer, rows: {KernelRow}): {Hit}
end
M.draws = 0
M.out = {}
M.part_marks = {}
M.gestures = {}

local limit_ms = options.define("head_limit", 5, {min = 0})
options.define("head_pictures", true)

-- The registries -------------------------------------------------------------------

--- The scope of the keys of the head `name` (paw/keymap.tl).
local function scope_of(name: string): string
  return "arrange.head." .. name
end

--- The function that a key of a head runs: its `run` on the subject of
--- the cursor's row.
local function key_runner(key: contracts.HeadKey): function()
  return function()
    local run = key.run
    if run is string then
      paw.cmd(run)
    else
      run(M.subject(paw.cursor.part_id()))
    end
  end
end

-- A change of the project, of a device, of an option or of a head changes
-- what a head shows: the generation of what heads read. A fold that opens
-- or closes changes it too (`folds.generation`): a folded group's head
-- says how many parts it holds.
local generation = 0
--- Whether each part's row is a return row, by part, kept until a change,
--- because the question reads the part's clips. It holds for the folds of
--- `returns_folds` and the subproject `returns_nest` that the window shows.
local returns: {integer: boolean} = {}
local returns_folds, returns_nest = -1, -1
--- The names of the heads that have keys.
local keyed: {string: boolean} = {}
local function changed()
  generation = generation + 1
  returns = {}
end

--- Mark the head `name` as out because it failed with `err`. The heads
--- changed: the keys of the part rows that it had go to the default head.
local function go_out(name: string, err: string)
  M.out[name] = err
  changed()
end

-- A head that comes maps its keys in its scope, and one that goes takes
-- them away. A new head of a name is not out, and the kept cells of the
-- head that it hides are old.
M.heads = registry.new(
  "heads",
  "heads of the arrange view",
  {
    changed = function(name: string, head: Head, old: Head)
      for _, key in ipairs(old and old.keys or {}) do
        paw.keymap.del("<localleader>" .. key.lhs, {view = scope_of(name)})
      end
      for _, key in ipairs(head and head.keys or {}) do
        paw.keymap.set(
          "<localleader>" .. key.lhs, key_runner(key), {view = scope_of(name), desc = key.desc, ext = head.ext}
        )
      end
      keyed[name] = head and head.keys and #head.keys > 0 or nil
      M.out[name] = nil
      changed()
      api.ui_redraw()
    end,
  }
)
M.pieces = registry.new(
  "head_pieces",
  "pieces of heads",
  {
    changed = function() changed(); api.ui_redraw() end,
  }
)

--- The name of the scope where a mapping of `keys` is, and the mapping,
--- when it clashes with `keys`: the same keys, or keys that start with the
--- other's.
local function clash(keys: string): string, KeymapModule.Map
  local scope_found: string
  local found: KeymapModule.Map
  paw.keymap.each(
    function(map: KeymapModule.Map, mode: string, scope: string, joined: string)
      local near = joined:sub(1, #keys) == keys or keys:sub(1, #joined) == joined
      if
        not found and mode == "n" and near and (scope == "arrange" or scope == "arrange.lane" or scope == "global")
      then
        scope_found, found = scope, map
      end
    end
  )
  return scope_found, found
end

--- Refuse a key of the head `name` that a key of the arrange view, or of
--- all views, has: an error that names who uses it.
local function check_key(name: string, key: contracts.HeadKey)
  if type(key) ~= "table" or type(key.lhs) ~= "string" or key.lhs == "" then
    error("a key of the head " .. name .. " needs `lhs`, the keys after <localleader>", 3)
  end
  local keys = table.concat(paw.keymap.parse("<localleader>" .. key.lhs))
  local scope, map = clash(keys)
  if map then
    local groups = paw.keymap.groups()[scope] or {}
    local group = groups[table.concat(paw.keymap.parse("<localleader>" .. key.lhs:sub(1, 1)))]
    local who = map.ext and ("the extension " .. map.ext) or scope == "global" and "paw" or "the arrange view"
    error(
      string.format(
        "the head %s cannot take %s: %s uses it (%s)", name, paw.keymap.human(keys), who, group or map.desc or map.lhs
      ),
      3
    )
  end
end

--- Define a head. `name` is a word, the one that a kind of part names in
--- its `head` field, and `spec` is a `Head` (paw/contracts.tl). A new head
--- with the name of a head that's already defined hides the old one until
--- the new one is removed. Returns the head.
function M.define(name: string, spec: Head): Head
  if type(name) ~= "string" or not name:match("^[%w_.]+$") then
    error("a head is named by a word", 2)
  end
  if type(spec) ~= "table" or type(spec.render) ~= "function" then
    error("paw.heads.define takes a name and a table with `render`", 2)
  end
  for _, key in ipairs(spec.keys or {}) do
    check_key(name, key)
  end
  spec.name = name
  spec.title = spec.title or name
  M.heads:put(name, spec)
  return spec
end

--- The heads of the core (paw/heads/default.tl): they run without the
--- limit of heads.
local core: {Head: boolean} = setmetatable({}, {__mode = "k"})

--- Define a head of the core, the same way as `define`. paw doesn't time
--- the heads of the core.
function M.builtin(name: string, spec: Head): Head
  core[spec] = true
  return M.define(name, spec)
end

--- The pieces of the core by name (paw/heads/pieces.tl), as they were
--- when the heads of the core were defined.
local core_pieces: {string: Piece} = {}

--- Keep the pieces defined now as the pieces of the core
--- (paw/heads/default.tl calls it once, after it loads them).
function M.keep_core_pieces()
  core_pieces = M.pieces:entries()
end

--- Whether the pieces are the pieces of the core: no extension and no
--- user replaced one.
local function core_pieces_only(): boolean
  for name, piece in pairs(core_pieces) do
    if M.pieces:get(name) ~= piece then
      return false
    end
  end
  return true
end

--- Remove a head, so that the head it hid, if there's one, comes back.
function M.remove(name: string)
  M.heads:remove(name)
end

--- Define a piece that heads draw with, such as the name or the meter
--- (paw/heads/pieces.tl). Returns the piece.
function M.piece(name: string, spec: Piece): Piece
  if type(name) ~= "string" or not name:match("^[%w_]+$") then
    error("a piece is named by a word", 2)
  end
  if type(spec) ~= "table" or type(spec.draw) ~= "function" then
    error("paw.heads.piece takes a name and a table with `draw`", 2)
  end
  spec.name = name
  spec.keep = spec.keep or 50
  spec.min = spec.min or 1
  M.pieces:put(name, spec)
  return spec
end

-- The choice of a head --------------------------------------------------------------

--- The name of the head that the kind of a part asks for, and the kind.
local function wanted(part: integer): string, string
  if songmaster.is(part) then
    return "master", "master"
  end
  local kind = paw.part_kinds.of(part) as string
  local spec = kind and paw.part_kinds.spec(part) as contracts.PartKind
  return spec and spec.head or nil, kind
end

--- Whether the row of `part` is the return row of a subproject: a row
--- that stands for a fold is not. `map` is the row map of the window, as
--- for `paw.nest.returns`.
local function is_return(part: integer, map?: types.RowMap): boolean
  local here = paw.scope.nest()
  local nest = here and here.id or 0
  if returns_folds ~= folds.generation or returns_nest ~= nest then
    returns, returns_folds, returns_nest = {}, folds.generation, nest
  end
  local known = returns[part]
  if known == nil then
    known = not folds.row(part, nil, map) and paw.nest.returns(part, map) ~= nil
    returns[part] = known
  end
  return known
end

--- What the row of a part shows. Until parts have lanes of their own, the
--- row of a part shows the part and its lane in one head. `map` is the
--- row map of the window, which a frame reads once.
function M.subject(part: integer, map?: types.RowMap): Subject
  local _, kind = wanted(part)
  if songmaster.is(part) then
    return {row = "master", part = part, kind = "master"}
  end
  return {row = "merged", part = part, kind = kind or (is_return(part, map) and "nest") or "default"}
end

--- The names of the heads that a row asks for, the first choice first.
local function choices(s: Subject): {string}
  if s.row == "lane" then
    return {"curve"}
  elseif s.row == "tempo" or s.row == "master" then
    return {s.row}
  end
  local list: {string} = {}
  local name = wanted(s.part)
  if name then
    list[#list + 1] = name
  end
  if is_return(s.part) then
    list[#list + 1] = "nest"
  end
  list[#list + 1] = "default"
  return list
end

--- The head that a row uses, which is the first head that the row asks for
--- that's defined and isn't out. A row of a part falls back to the default
--- head; a lane's row has no head when none of its heads can draw.
function M.of(s: Subject): Head
  for _, try in ipairs(choices(s)) do
    local head = not M.out[try] and M.heads:get(try)
    if head then
      return head
    end
  end
  return (s.row == "merged" or s.row == "master") and M.heads:get("default") or nil
end

--- The width class of a head that's `width` columns wide, without the
--- stripe.
function M.class_of(width: integer): HeadWidth
  if width < 15 then
    return "narrow"
  end
  return width >= 23 and "wide" or "default"
end

-- The height ------------------------------------------------------------------------

--- The wishes of the layout that runs, by part: the width they were asked
--- for and the head's stamp, then the rows. A new project clears them.
local wishes: {integer: {string, integer}} = {}
local layout_width = 0
events.on(kernel.project_loaded, function() wishes = {} end)

--- Start a layout of heads that are `width` columns wide. paw asks the
--- heads for their rows again when the width class or the stamp of a head
--- changes.
function M.begin_layout(width: integer)
  layout_width = width
end

--- The rows that the head of a part asks for, from 1 to 6, or nil when the
--- head doesn't ask. `map` as for `subject`.
function M.wish(part: integer, map?: types.RowMap): integer
  local s = M.subject(part, map)
  local head = M.of(s)
  if not (head and head.rows) then
    return nil
  end
  local ok_stamp, stamp = true, ""
  if head.stamp then
    ok_stamp, stamp = pcall(head.stamp, s) as (boolean, string)
  end
  local class = M.class_of(layout_width)
  local key = head.name .. "\0" .. class .. "\0" .. tostring(ok_stamp and stamp or "")
  local kept = wishes[part]
  if kept and kept[1] == key then
    return kept[2]
  end
  local ok, rows = pcall(head.rows, {subject = s, width = layout_width, class = class}) as (boolean, integer)
  local n = ok and math.tointeger(tonumber(rows)) or nil
  n = n and math.max(1, math.min(6, n)) or nil
  wishes[part] = {key, n}
  return n
end

-- The context of a head ---------------------------------------------------------------

--- A context as `render` gets it, with what the core reads back: the
--- flags that the pieces drawn show, the hits, and where its cells are
--- in the head (`ox`, `oy`).
local record Ctx is contracts.HeadContext
  ox: integer
  oy: integer
  root: Ctx
  shown: {string: boolean}
  hits: {Hit}
  --- The places of the levels that the kernel draws live, in the cells of
  --- the root, when the head draws for the painter of the kernel: the
  --- meter and the level at the input. Nil else.
  live: {string: types.PaintRect}
  --- The levels that the pieces of the head placed so far, by name: a head
  --- has one meter and one input level.
  placed: {string: boolean}
  --- The head showed a picture in pixels while it drew for the kernel.
  pictured: boolean
end

local Ctx_mt: metatable<Ctx> = {__index = Ctx}

local function new_ctx(buf: Buf, width: integer, height: integer, from?: Ctx): Ctx
  local ctx: Ctx = setmetatable(
    {buf = buf, width = width, height = height, ox = 0, oy = 0, shown = {}, hits = {}, mark_at = 0} as Ctx, Ctx_mt
  )
  if from then
    ctx.class, ctx.subject, ctx.part, ctx.lane = from.class, from.subject, from.part, from.lane
    ctx.clip_lane, ctx.map = from.clip_lane, from.map
    ctx.selected, ctx.focused, ctx.g = from.selected, from.focused, from.g
    ctx.root = from.root
  else
    ctx.root = ctx
  end
  return ctx
end

function Ctx:piece(name: string, x: integer, y: integer, w: integer): integer
  local p = M.pieces:get(name)
  if not p or y < 0 or y >= self.height or w < (p.min or 1) then
    return 0
  end
  if p.has and not p.has(self) then
    return 0
  end
  for _, flag in ipairs(p.flags or {}) do
    self.root.shown[flag] = true
  end
  return math.tointeger(p.draw(self, x, y, w)) or 0
end

--- The columns that a piece takes on a line before the last of the left.
local function width_of(ctx: Ctx, p: Piece): integer
  return p.width and p.width(ctx) or p.min
end

--- The columns that a line of pieces needs: the margin, the pieces of the
--- left with a gap after each, the least of the last one, and the
--- pieces of the right with a gap before each, then a blank last column.
local function need(ctx: Ctx, left: {Piece}, right: {Piece}): integer
  local n = (left[1] and left[1].edge) and 0 or 1
  for i, p in ipairs(left) do
    n = n + (i < #left and width_of(ctx, p) + 1 or p.min)
  end
  for _, p in ipairs(right) do
    n = n + width_of(ctx, p) + 1
  end
  return n + 1
end

function Ctx:line(y: integer, left: {string}, right: {string})
  if y < 0 or y >= self.height then
    return
  end
  -- The pieces that have something to show.
  local function present(names: {string}): {Piece}
    local out: {Piece} = {}
    for _, name in ipairs(names) do
      local p = M.pieces:get(name)
      if p and not (p.has and not p.has(self)) then
        out[#out + 1] = p
      end
    end
    return out
  end
  local L, R = present(left), present(right)
  -- Short of room, the piece with the lowest `keep` goes first.
  while #L + #R > 1 and need(self, L, R) > self.width do
    local list, at, low = L, 1, math.huge
    for _, side in ipairs({L, R}) do
      for i, p in ipairs(side) do
        if p.keep < low then
          list, at, low = side, i, p.keep
        end
      end
    end
    table.remove(list, at)
  end
  -- The right side from the right edge, a gap before each piece. The last
  -- column stays blank, before the rule.
  local edge = self.width - 1
  for i = #R, 1, -1 do
    local n = width_of(self, R[i])
    local used = self:piece(R[i].name, edge - n, y, n)
    if used > 0 then
      edge = edge - used - 1
    end
  end
  -- The left side, a gap after each piece; the last gets what is left.
  local x = (L[1] and L[1].edge) and 0 or 1
  for i, p in ipairs(L) do
    if i < #L then
      local used = self:piece(p.name, x, y, edge - x)
      if used > 0 then
        x = x + used + 1
      end
    else
      for _, flag in ipairs(p.flags or {}) do
        self.root.shown[flag] = true
      end
      p.draw(self, x, y, math.max(1, edge - x))
    end
  end
end

function Ctx:text(x: integer, y: integer, w: integer, words: string, style: string)
  if w <= 0 or y < 0 or y >= self.height then
    return
  end
  if api.str_width(words) > w then
    words = paw.util.fit(words, w)
  end
  self.buf:text(x, y, words, style)
end

function Ctx:picture(x: integer, y: integer, w: integer, h: integer, key: string): boolean
  if not opt.head_pictures or w <= 0 or h <= 0 then
    return false
  end
  if self.root.live and paw.ui.can_picture(false) then
    self.root.pictured = true
    return true
  end
  self.buf:image(x, y, w, h, key)
  return true
end

function Ctx:sub(x: integer, y: integer, w: integer, h: integer): contracts.HeadContext
  w = math.max(0, math.min(w, self.width - x))
  h = math.max(0, math.min(h, self.height - y))
  local ctx = new_ctx(self.buf:sub(x, y, w, h), w, h, self)
  ctx.ox, ctx.oy = self.ox + x, self.oy + y
  ctx.hits = self.root.hits
  return ctx
end

--- Whether the head of `ctx` draws for the painter of the kernel, which
--- draws the level `name` ("meter" or "input") live over the cells `x`,
--- `y`, `w`, `h` of `ctx`: then the piece draws the level at rest. The
--- painter keeps the cells, so a level drawn in them would stay.
function M.live_place(ctx: contracts.HeadContext, name: string, x: integer, y: integer, w: integer, h: integer): boolean
  local c = ctx as Ctx
  local root = c.root or c
  root.placed = root.placed or {}
  if root.placed[name] then
    error(string.format("a head has one %s, and a second piece of it draws one", name), 0)
  end
  root.placed[name] = true
  local live = root.live
  if not live then
    return false
  end
  live[name] = {x = c.ox + x, y = c.oy + y, w = w, h = h}
  return true
end

function Ctx:hit(x: integer, y: integer, w: integer, h: integer, action: HeadAction, name?: string)
  local list = self.root.hits
  list[#list + 1] = {x = self.ox + x, y = self.oy + y, w = w, h = h, action = action, name = name}
end

-- Drawing a row -------------------------------------------------------------------------

--- The switches of a part, in the order of the chips, with the style of
--- each when it is on.
local FLAGS: {{string, string, string}} = {
  {"mute", "M", "Mute"},
  {"solo", "S", "Solo"},
  {"armed", "R", "Armed"},
  {"monitor", "I", "Monitor"},
}
--- The colours a window lights each switch in.
local TONES: {string: string} = {mute = "mute", solo = "solo", armed = "rec", monitor = "select"}

--- The lit flags: each switch that is on and that the head did not show,
--- in the last cells of its first line, over what the head drew there.
local function lit_flags(ctx: Ctx)
  local lit: {{string, string, string}} = {}
  local fields = ctx.part as {string: boolean}
  for _, f in ipairs(FLAGS) do
    if fields[f[1]] and not ctx.shown[f[1]] then
      lit[#lit + 1] = f
    end
  end
  local x = ctx.width - 1 - #lit
  for i, f in ipairs(lit) do
    local props: contracts.SwitchMark = {
      letter = f[2],
      on = true,
      style = f[3],
      tone = TONES[f[1]],
      label = f[1],
    }
    ctx.buf:mark("switch", x + i - 1, 0, 1, 1, props)
  end
end

--- What a head drew, kept: the key it was drawn from, its hits, and the
--- column where the layers mark (`mark_at`).
local record Kept
  key: string
  hits: {Hit}
  mark_at: integer
end
local kept: {string: Kept} = {}

events.on(kernel.changed, changed)
events.on(kernel.device_changed, changed)
events.on(kernel.device_ready, changed)
events.on(kernel.project_loaded, changed)
--- The options that a head reads: the glyphs and colors of every head,
--- and each option that a render read.
local option_reads = options.watch({"ascii", "termcolors", "termpalette"}, changed)

--- What `head` reads outside the project for `subject` (its `stamp`), as
--- text: "?" when the stamp fails.
local function stamp_of(head: Head, subject: Subject): string
  if not head.stamp then
    return ""
  end
  local ok, s = pcall(head.stamp, subject) as (boolean, string)
  return ok and tostring(s) or "?"
end

--- All that the head of a row reads, as text: when it is the same, the
--- kept cells are the same. The levels of the meter and of the input
--- are in it, so a head draws again while the song plays.
local function keep_key(head: Head, subject: Subject, width: integer, focused: boolean, row: Row): string
  local stamp = stamp_of(head, subject)
  local left, right, hold, clipped = paw.draw.part_peak(row.id)
  local input = row.input and string.format("%.4f", paw.audio.level(part_of(row))) or ""
  return table.concat(
    {
      head.name,
      generation,
      folds.generation,
      row.id,
      row.index or 0,
      width,
      row.h,
      tostring(row.selected),
      tostring(focused),
      stamp,
      string.format("%.4f %.4f %.4f %s", left, right, hold, tostring(clipped)),
      input,
    } as {string},
    "\0"
  )
end

--- Run `head`'s render on `ctx` under the limit of heads: nil, or the
--- first line of its error.
local function run(head: Head, ctx: Ctx): string
  M.draws = M.draws + 1
  local outer = option_reads:start()
  -- The heads of the core are not timed: only the ones that the user or an
  -- extension gives.
  if core[head] then
    head.render(ctx)
    option_reads:finish(outer)
    return nil
  end
  local ok, err = pcall(limit.within, limit_ms:get(), "the head " .. head.name, head.render, ctx) as (boolean, string)
  option_reads:finish(outer)
  if ok then
    return nil
  end
  return (tostring(err):match("^[^\n]*"))
end

--- Draw the frame of the head of `row`: the ground and the stripe.
local function draw_frame(row: Row)
  local frame: contracts.PartheadMark = {
    style = row.selected and "PartHeaderSel" or "PartHeader",
    stripe = row.selected and paw.draw.g.stripe_sel or paw.draw.g.stripe,
    stripe_style = row.hue.fg,
    color = row.colour,
    selected = row.selected or nil,
  }
  row.buf:mark("parthead", 0, row.y, row.buf.width, row.h, frame)
end

--- Draw the head `head` of the row `row` for `subject` on `row.buf`, in
--- the cells after the frame, and the lit switches. A head that fails is
--- out, and the head after it in the choice draws. `live` takes the places
--- of the levels when the head draws for the painter of the kernel. Gives
--- the context that drew last.
local function render_row(
  row: Row, subject: Subject, head: Head, focused: boolean, live?: {string: types.PaintRect}
): Ctx
  local buf = row.buf
  local w = buf.width - 1
  local hb = buf:sub(1, row.y, w, row.h)
  local ctx = new_ctx(hb, w, row.h)
  ctx.class = M.class_of(w)
  ctx.subject = subject
  ctx.selected = row.selected
  ctx.focused = focused
  ctx.g = paw.draw.g
  ctx.part = part_of(row)
  ctx.map = row.map
  ctx.live = live
  local err = run(head, ctx)
  if err then
    -- A head that fails is out: the default head draws over its row,
    -- and paw says so once.
    go_out(head.name, err)
    paw.notify(string.format("the head %s failed: %s; paw shows the default head", head.name, err), "error")
    hb:fill(0, 0, w, row.h, " ", row.selected and "PartHeaderSel" or "PartHeader")
    local fallback = M.of(ctx.subject)
    ctx = new_ctx(hb, w, row.h, ctx)
    ctx.root.placed = nil
    run(fallback, ctx)
  end
  lit_flags(ctx)
  return ctx
end

--- Draw the head of a row with its frame, its kept cells or a new render,
--- the lit switches, and what other modules mark there. Returns the places
--- that a click reaches, in the columns and lines of the view.
function M.draw(row: Row): {Hit}
  local buf = row.buf
  draw_frame(row)
  local w = buf.width - 1
  local hb = buf:sub(1, row.y, w, row.h)
  local subject = M.subject(row.id, row.map)
  local focused = paw.ui.focused == "arrange"
  local head = M.of(subject)
  local place = "head:" .. (hb as {string: integer}).x .. ":" .. (hb as {string: integer}).y
  local key = not paw.ui.scene_drawing and keep_key(head, subject, w, focused, row)
  local was = key and kept[place]
  local hits: {Hit}
  local mark_at: integer
  if was and was.key == key and hb:put_kept(place, 0, 0, w, row.h) then
    hits, mark_at = was.hits, was.mark_at
  else
    local ctx = render_row(row, subject, head, focused)
    hits, mark_at = ctx.hits, ctx.mark_at
    if key then
      hb:keep(place, 0, 0, w, row.h)
      kept[place] = {key = key, hits = hits, mark_at = mark_at}
    end
  end
  -- What other modules mark on the head: `x` is the free column before
  -- the name, in the columns of `buf`.
  local marks = M.part_marks[row.id]
  if marks then
    local x = 1 + mark_at
    local box = buf:sub(x, row.y, buf.width - x, 1)
    for _, m in ipairs(marks) do
      local text = m.text or ""
      if m.place == "over" then
        box:fill(0, 0, box.width, 1, nil, m.style)
      end
      if text ~= "" and api.str_width(text) <= box.width then
        box:text(m.place == "end" and box.width - api.str_width(text) or 0, 0, text, m.style)
      end
    end
  end
  if paw.ui.painting("arrange", "header") then
    paw.ui.paint(
      "arrange", "header", {buf = buf, x = 1 + mark_at, y = row.y, width = buf.width, height = row.h, part = row.id}
    )
  end
  local out: {Hit} = {}
  for _, h in ipairs(hits) do
    out[#out + 1] = {
      x = row.x + 1 + h.x,
      y = row.y + h.y,
      w = h.w,
      h = h.h,
      action = h.action,
      name = h.name,
      subject = subject,
    }
  end
  return out
end

--- What a press on a cell of a head that the kernel drew does, by the
--- gesture that the kernel names (`paw.api.arrange_paint`).
local presses: {string: HeadAction} = {
  mute = function(s: Subject, e: contracts.MouseEvent) M.gestures.flag(s, e, "mute") end,
  solo = function(s: Subject, e: contracts.MouseEvent) M.gestures.flag(s, e, "solo") end,
  armed = function(s: Subject, e: contracts.MouseEvent) M.gestures.flag(s, e, "armed") end,
  monitor = function(s: Subject, e: contracts.MouseEvent) M.gestures.flag(s, e, "monitor") end,
  input = function(s: Subject, e: contracts.MouseEvent) M.gestures.input(s, e) end,
  volume = function(s: Subject, e: contracts.MouseEvent) M.gestures.volume(s, e) end,
  peak = function(s: Subject, e: contracts.MouseEvent) M.gestures.peak(s, e) end,
  pan = function(s: Subject, e: contracts.MouseEvent) M.gestures.pan(s, e) end,
}

--- Add to `out` the hits of the head of `part` that the kernel drew,
--- as `M.draw` gives them. `map` is the row map of the window.
function M.kernel_hits(part: integer, map: types.RowMap, hits: {types.HeadHit}, out: {Hit})
  local subject = M.subject(part, map)
  for _, h in ipairs(hits) do
    out[#out + 1] = {
      x = h.x,
      y = h.y,
      w = h.w,
      h = h.h,
      action = presses[h.gesture as string],
      name = h.gesture as string,
      subject = subject,
    }
  end
end

--- Draw the head of a lane's row: an automation lane or the tempo lane.
--- The core draws the ground and the thin stripe, and the head draws in
--- the cells after the stripe. A head that fails draws nothing more, and
--- paw says so once. `live` as for `render_row`. Gives the context.
local function render_lane(row: LaneRow, live?: {string: types.PaintRect}): Ctx
  local buf, style = row.buf, row.selected and "PartHeaderSel" or "PartHeader"
  buf:fill(0, row.y, buf.width, row.h, " ", style)
  if row.stripe then
    for r = 0, row.h - 1 do
      buf:text(0, row.y + r, "▏", row.stripe)
    end
  end
  local w = buf.width - 1
  local ctx = new_ctx(buf:sub(1, row.y, w, row.h), w, row.h)
  ctx.class = M.class_of(w)
  ctx.subject = row.subject
  ctx.part, ctx.lane = row.part, row.lane
  ctx.selected = row.selected
  ctx.focused = paw.ui.focused == "arrange"
  ctx.g = paw.draw.g
  ctx.live = live
  local head = M.of(row.subject)
  local err = head and run(head, ctx)
  if err then
    go_out(head.name, err)
    paw.notify(string.format("the head %s failed: %s", head.name, err), "error")
  end
  return ctx
end

--- Draw the head of a lane's row (`render_lane`).
function M.draw_lane_row(row: LaneRow)
  render_lane(row)
end

-- The heads that Lua draws for the painter of the kernel ------------------------------

--- What Lua drew of a head for the painter: its subject, and the hits of
--- the head in each state of its row.
local record KernelKept
  subject: Subject
  reads: reads.Read
  plain: {Hit}
  selected: {Hit}
end

--- What Lua drew for the painter in each window, by part and lane.
local kernel_kept: {integer: {string: KernelKept}} = {}

--- A head of a row that the painter does not draw itself: the row and
--- its subject.
local record Asked
  row: KernelRow
  subject: Subject
end

--- Whether the painter of the kernel draws `head` itself: a head of the
--- core that is not out, with the pieces of the core (`pieces`).
local function kernel_draws(head: Head, pieces: boolean): boolean
  return head ~= nil and core[head] == true and not M.out[head.name] and pieces
end

--- The subject of a row that the painter draws.
local function kernel_subject(row: KernelRow, map: types.RowMap): Subject
  if row.lane then
    return {row = "lane", part = row.id, lane = row.lane.id, kind = "curve"}
  end
  return M.subject(row.id, map)
end

--- The state that a move or the sound changes, as text, for a head that
--- read it when it drew (`seen`): the cursor, and the levels of the part
--- and of its input.
local function moving_text(row: KernelRow, seen: reads.Read): string
  if not seen then
    return ""
  end
  local text = ""
  if seen.cursor then
    text = table.concat({view_state.cursor()} as {string}, " ")
  end
  if seen.level then
    local left, right, hold, clipped = paw.draw.part_peak(row.id)
    text = text .. string.format(" %.4f %.4f %.4f %s", left, right, hold, tostring(clipped))
    local part = row.lane == nil and api.part_get(row.id)
    if part and part.input then
      text = text .. string.format(" %.4f", paw.audio.level(part))
    end
  end
  return text
end

--- All that the head of a row reads but the state of the row, as text:
--- while it is the same, the cells that Lua drew for the painter are the
--- same. A head that read the cursor or a level when it drew (`seen`) has
--- that state in its key.
local function kernel_key(
  head: Head, subject: Subject, width: integer, focused: boolean, row: KernelRow, seen?: reads.Read
): string
  return table.concat(
    {
      head and head.name or "",
      generation,
      folds.generation,
      subject.kind,
      row.id,
      row.lane and tostring(row.lane.id) or "",
      row.index or 0,
      width,
      row.h,
      tostring(focused),
      head and stamp_of(head, subject) or "",
      moving_text(row, seen),
    } as {string},
    "\0"
  )
end

--- Draw the head of `asked` on `buf` in the state `selected`, give its
--- cells to the painter of `window`, and give its hits.
local function draw_for_kernel(
  window: integer, buf: Buf, asked: Asked, selected: boolean, map: types.RowMap
): {Hit}, reads.Read
  local row = asked.row
  local live: {string: types.PaintRect} = {}
  local ctx: Ctx
  local seen = reads.watching(
    function()
      if row.lane then
        local part = api.part_get(row.id)
        ctx = render_lane(
          {
            buf = buf,
            y = row.y,
            h = row.h,
            subject = asked.subject,
            part = part,
            lane = row.lane,
            selected = selected,
            stripe = paw.draw.part_hue(part).fg,
          },
          live
        )
      else
        local part = api.part_get(row.id)
        local colour = songmaster.is(row.id) and paw.draw.part_colour(part) or paw.draw.colour_of(row.id)
        local drawn: Row = {
          buf = buf,
          y = row.y,
          h = row.h,
          id = row.id,
          part = part,
          colour = colour,
          hue = songmaster.is(row.id) and paw.draw.part_hue(part) or paw.draw.hue(colour),
          index = row.index,
          selected = selected,
          map = map,
        }
        draw_frame(drawn)
        ctx = render_row(drawn, asked.subject, M.of(asked.subject), paw.ui.focused == "arrange", live)
      end
    end
  )
  api.arrange_head_keep(
    window,
    {
      part = row.id,
      lane = row.lane and row.lane.id,
      selected = selected,
      meter = live.meter,
      input = live.input,
      name_at = not row.lane and 1 + ctx.mark_at or nil,
      pictured = ctx.root.pictured or nil,
      moving = (seen.cursor or seen.level) or nil,
    }
  )
  return ctx.hits, seen
end

--- The place of the head of `row` among the heads that Lua drew for the
--- painter.
local function place_of(row: KernelRow): string
  return row.id .. ":" .. (row.lane and tostring(row.lane.id) or "")
end

--- Add to `out` the hits of the head `drawn` of `row` in the state of the
--- row, in the columns of the view (the headers start at its column `x`).
local function add_state_hits(drawn: KernelKept, row: KernelRow, x: integer, out: {Hit})
  for _, h in ipairs(row.selected and drawn.selected or drawn.plain) do
    out[#out + 1] = {
      x = x + 1 + h.x,
      y = row.y + h.y,
      w = h.w,
      h = h.h,
      action = h.action,
      name = h.name,
      subject = drawn.subject,
    }
  end
end

--- The hits of the heads that Lua drew for the painter of `window`, for
--- the rows `rows` in the state of each row now: the hits after a move
--- of the cursor alone. `x` as for `kernel_heads`.
function M.kernel_moved_hits(window: integer, x: integer, rows: {KernelRow}): {Hit}
  local by_place = kernel_kept[window] or {}
  local out: {Hit} = {}
  for _, row in ipairs(rows) do
    local drawn = by_place[place_of(row)]
    if drawn then
      add_state_hits(drawn, row, x, out)
    end
  end
  return out
end

--- Tell the painter of the kernel the heads of `rows` in the window
--- `window` that it does not draw itself, and draw for it, on `buf` (the
--- headers, which show the cells `clip` of the screen), each head whose
--- cells it lacks, in both states of its row. Gives the hits of those
--- heads in the state of their rows, in the columns of the view (`buf`
--- starts at its column `x`). `map` is the row map of the window.
function M.kernel_heads(
  window: integer, buf: Buf, x: integer, clip: types.PaintRect, rows: {KernelRow}, map: types.RowMap
): {Hit}
  local pieces = core_pieces_only()
  local focused = paw.ui.focused == "arrange"
  local at = buf as {string: integer}
  local list: {Asked} = {}
  local asks: {types.ArrangeHead} = {}
  local before = kernel_kept[window] or {}
  for _, row in ipairs(rows) do
    local subject = kernel_subject(row, map)
    local head = M.of(subject)
    if not kernel_draws(head, pieces) then
      local was = before[place_of(row)]
      local key = kernel_key(head, subject, buf.width, focused, row, was and was.reads)
      list[#list + 1] = {row = row, subject = subject}
      asks[#asks + 1] = {
        part = row.id,
        lane = row.lane and row.lane.id,
        key = key,
        at = {x = at.x, y = at.y + row.y, w = buf.width, h = row.h},
      }
    end
  end
  local missing: {integer: boolean} = {}
  for _, i in ipairs(api.arrange_heads(window, clip, asks)) do
    missing[i] = true
  end
  local now: {string: KernelKept} = {}
  local out: {Hit} = {}
  for i, asked in ipairs(list) do
    local row = asked.row
    local place = place_of(row)
    local drawn = before[place]
    if missing[i] or not drawn then
      local plain, seen_plain = draw_for_kernel(window, buf, asked, false, map)
      local chosen, seen_chosen = draw_for_kernel(window, buf, asked, true, map)
      drawn = {
        subject = asked.subject,
        plain = plain,
        selected = chosen,
        reads = {
          cursor = seen_plain.cursor or seen_chosen.cursor,
          level = seen_plain.level or seen_chosen.level,
        },
      }
    end
    now[place] = drawn
    add_state_hits(drawn, row, x, out)
  end
  kernel_kept[window] = next(now) and now or nil
  return out
end

--- The head of the row of a derived lane: the head that the lane names in
--- `meta.head`, else the `head` of the producer that feeds it, else
--- `script`.
function M.of_lane(part: integer, lane: types.ClipLane): Head
  local meta = lane.meta as {string: string}
  local wire = lane_derive.wire(part, lane.id)
  local spec = wire and producers.get(wire.producer)
  for _, try in ipairs({meta and meta.head or false, spec and spec.head or false, "script"} as {string}) do
    local head = try and not M.out[try] and M.heads:get(try)
    if head then
      return head
    end
  end
  return M.heads:get("script")
end

--- Draw the head of the row of the derived lane `lane` of part `part` in
--- `w` columns of `buf` from `x`, on line `y`. A head that fails draws
--- nothing, and paw says so once.
function M.draw_lane(
  buf: Buf, x: integer, y: integer, w: integer, part: types.Part, lane: types.ClipLane, selected: boolean
)
  local hb = buf:sub(x, y, w, 1)
  local ctx = new_ctx(hb, w, 1)
  ctx.class = M.class_of(w)
  ctx.subject = M.subject(part.id)
  ctx.part, ctx.clip_lane = part, lane
  ctx.selected = selected
  ctx.focused = paw.ui.focused == "arrange"
  ctx.g = paw.draw.g
  local head = M.of_lane(part.id, lane)
  local err = run(head, ctx)
  if err then
    go_out(head.name, err)
    paw.notify(string.format("the head %s failed: %s", head.name, err), "error")
  end
end

-- Keys and K ------------------------------------------------------------------------------

--- The scope of the keys of the head of a part, or nil when the head has
--- no keys.
function M.scope(part: integer): string
  local head = M.of(M.subject(part))
  return head and head.keys and #head.keys > 0 and scope_of(head.name) or nil
end

--- What the kernel was last told of the heads of each window: the
--- generations and the row map that the scopes came from.
local told: {integer: string} = {}

--- Tell the kernel the scope of the keys of the head of each part of the
--- arrange view in the window `window`, when a head, the project, a fold
--- or the rows changed since the last time. The kernel puts the scope of
--- the cursor's row first when it looks up a key (`paw.api.keymap_row_scope`).
function M.tell_scopes(window: integer)
  local map = view_state.row_map(window)
  local stamp = string.format("%d %d %s", generation, folds.generation, tostring(view_state.row_serial(window)))
  if told[window] == stamp then
    return
  end
  told[window] = stamp
  local list: {types.HeadScope} = {}
  if next(keyed) and map then
    local parts: {integer} = {table.unpack(map.parts)}
    parts[#parts + 1] = map.master
    for _, part in ipairs(parts) do
      local scope = M.scope(part)
      if scope then
        list[#list + 1] = {part = part, scope = scope}
      end
    end
  end
  api.keymap_head_scopes(window, list)
end
native.head_scopes = M.tell_scopes

local record WinEvent
  win: integer
end
local win_closed: events.Event<WinEvent> = events.event("win.closed")
events.on(win_closed, function(e: WinEvent) told[e.win] = nil; kernel_kept[e.win] = nil end)

--- The lines that `K` shows about the head of a part's row. When no
--- extension here defines the head that the row asks for, or the head is
--- out, the first line says so, and the head's own lines come after it.
function M.describe(part: integer): {string}
  local out: {string} = {}
  local s = M.subject(part)
  local name = wanted(part)
  if name and not M.heads:get(name) then
    out[#out + 1] = "head    " .. name .. " (no extension here defines it)"
  elseif name and M.out[name] then
    out[#out + 1] = "head    " .. name .. " (out: " .. M.out[name] .. ")"
  end
  local head = M.of(s)
  if head and head.describe then
    local ok, lines = pcall(head.describe, s) as (boolean, {string})
    for _, line in ipairs(ok and lines or {}) do
      out[#out + 1] = line
    end
  end
  return out
end

--- A render made of lines. The first line always shows, and each later line
--- shows when its pieces have something to show and there are rows left. A
--- line is a `HeadLine`, or the name of a piece that takes a whole line and
--- starts under the name.
function M.compose(lines: {contracts.HeadLine | string}): function(ctx: contracts.HeadContext)
  return function(ctx: contracts.HeadContext)
    local y = 0
    for i, l in ipairs(lines) do
      if y >= ctx.height then
        return
      end
      if l is string then
        local indent = ctx.class == "narrow" and 1 or 3
        if ctx:piece(l, indent, y, ctx.width - 1 - indent) > 0 then
          y = y + 1
        end
      else
        ctx:line(y, l.left or {}, l.right or {})
        y = y + 1
      end
      if i == 1 then
        y = 1
      end
    end
  end
end

return M
