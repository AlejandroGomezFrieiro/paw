-- Text buffers: a listing of the project edited as text, after oil.nvim.
-- docs/reference/lists-edited-as-text.md says how they are used, docs/reference/lua-views.md how an
-- extension adds a kind of its own.
--
--   :e paw://parts          :vs paw://sends          :e paw://marks
--
-- A buffer is lines of text, one thing of the project on each (a part, a
-- send, a device, a mark), written by its kind. Each line carries the id
-- of what it stands for, out of the text, so that a line changed is that
-- thing changed, a line moved is it moved, a line deleted is it deleted, a
-- line copied (`yyp`) is a copy of it, and a line typed new is a new one.
-- Nothing reaches the project while the text is edited; `:w` compares the
-- lines with what the buffer was read from, shows the plan, and applies it
-- as one undo step.
--
-- Editing is Vim's: the keymap's grammar works on the lines (counts,
-- registers, `.`, visual and visual-block selections, macros) through the
-- view's `grid`, whose rows are lines and whose columns are characters. A
-- column is passed to the grammar as `row * BIG + column`, so that the two
-- ends of a selection across lines stay in order when the grammar takes
-- the smaller and the larger. The buffer keeps its own undo of the text.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local messages = require("paw.messages")
local util = require("paw.util")
local events = require("paw.events")
local kernel_events = require("paw.events.kernel")
local commands = require("paw.commands")
local registry = require("paw.registry")
local selection = require("paw.selection")
local native = require("paw.keymap.native")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type KeymapModule = require("paw.keymap")
local type UiModule = require("paw.ui")
local type GrabModule = require("paw.grab")

local type Data = util.Data
local type Buf = contracts.Buf
local type Window = contracts.Window
local type LayoutBuffer = contracts.LayoutBuffer
local type KeyContext = contracts.KeyContext
local type Region = contracts.Region
local type Id = integer | string

--- What a line reads as: its fields by name.
local type Fields = {string: Data}

local type Context = contracts.TextContext

-- The text -----------------------------------------------------------------------

--- A line: its text, and the id of what it stands for.
local record Line
  text: string
  id: Id
  order: integer
end

--- The text of a buffer (`state.text`), which the kernel keeps: `buffer`,
--- the number of the buffer, and `readonly`, what to say when a change is
--- tried. `lines` and `base` (the lines as read) are copies that each read
--- of the field makes: a loop over the rows reads `t:row(r)`.
local record Text
  buffer: integer
  readonly: string
  lines: {Line}
  base: {Line}
end

--- The copies that the fields `lines` and `base` of a text give.
local copies: {string: function(buffer: integer): {Line}} = {
  lines = function(buffer: integer): {Line} return api.textbuf_lines(buffer) as {Line} end,
  base = function(buffer: integer): {Line} return api.textbuf_base(buffer) as {Line} end,
}
local Text_mt: metatable<Text> = {
  __index = function(t: Text, key: string): {Line}
    local copy = copies[key]
    if copy then
      return copy(t.buffer)
    end
    return (Text as {string: {Line}})[key]
  end,
}

--- The payload of `textbuf.changed`: the count of changes of the text.
local record Changed
  tick: integer
end

--- What a buffer keeps (`buf.state`): its kind and what the kind's
--- pattern took from the name, the text, the fields each id was read as
--- and the place of each id, the fields each text reads as (kept), the
--- error of the last read, whether the project changed under changes,
--- the edits of the project it was read at, and whether it is modified.
local record State
  kind: contracts.TextKind<contracts.TextItem, Fields>
  args: {string}
  text: Text
  fields: {Id: Fields}
  order: {Id: integer}
  parsed: {string: {Fields | string}}
  error: string
  conflict: boolean
  seen: integer
  modified: boolean
end

--- The cursor of a window (`win.state`): row, column, the first row
--- shown, the column a vertical move wants, and the rows shown.
local record Cursor
  row: integer
  col: integer
  top: integer
  want: number
  height: integer
end

--- A buffer of the layout with its state as this module keeps it.
local record TextBuffer
  id: integer
  name: string
  type: string
  target: string
  state: State
end

--- What a register holds that this module puts: lines (with the buffer
--- they were yanked from), a block of rows, or text. Others put parts.
local record Register is KeymapModule.Register
  lines: {Line}
  source: string
  rows: {string}
  text: string
end

--- A span of the text: "line" (rows `r0` to `r1`), "char" (from (r0, c0)
--- up to (r1, c1), the end left out) or "block" (rows and columns `c0` to
--- `c1`, the end left out).
local record Span
  kind: string
  r0: integer
  r1: integer
  c0: integer
  c1: integer
end

--- A block insert: what is typed on the first line goes on the others.
local record Block
  r0: integer
  r1: integer
  col: integer
  before: string
  append: boolean
end

--- The words that `<Tab>` goes through in insert mode. The word `at` is
--- in the line now, and 0 is the text that the user typed.
local record Completion
  words: {string}
  typed: string
  at: integer
end

--- Insert mode under way: the window, the buffer, and a block insert.
local record Insert
  win: integer
  buf: integer
  block: Block
  --- The grab of the keys that insert mode holds, nil while `<C-o>` runs
  --- one normal command.
  grab: GrabModule.Grab
  --- The completion that the last key went through, nil after another key.
  completion: Completion
end

--- The cells of a line (`M.cells`).
local record Cell
  text: string
  col: integer
end

--- What `paw.keymap.set` takes besides the key and what it does.
local type MapOptions = KeymapModule.MapOptions

--- What a key of a kind gets, wrapped by `paw.layout.powers`.
local type Wrapped = function(ctx: KeyContext, region?: Region): Region

--- What `paw.layout.split` and `paw.layout.leaf` take.
local record SplitOptions
  view: string
  buf: integer
  vertical: boolean
end

--- paw/layout.tl, as far as this module calls it, with its windows as `contracts.Window`.
local record Layout
  buffers: {integer: LayoutBuffer}
  current: function(): Window
  get: function(id: integer): Window
  buf_of: function(win: Window): LayoutBuffer
  buf_create: function(type_name: string, target: string): LayoutBuffer
  buftype: function<B is contracts.Buftype>(name: string, def: B): B
  powers: function(scope: string, def: contracts.Powers, wrap: function(Wrapped): Wrapped)
  show_in: function(win: Window, name: string, buf: integer): Window
  leaf: function(view: string, fields: SplitOptions): Window
  windows: function(): {Window}
  enter: function(win: Window)
  split: function(opts: SplitOptions): Window
end

local type KeyList = {{string}}

local layout = paw.layout as Layout
local keymap = paw.keymap
local function ui(): UiModule
  return paw.ui
end

--- The edits of the project: one field of the project, quicker than the whole.
local project_edits = api.project_get as function(string): integer

--- What `paw.textbuf.open` takes: where the window goes, and `at`, the
--- id of the item whose line the cursor goes to.
local record OpenOptions
  here: boolean
  vertical: boolean
  window: boolean
  at: Id
end

--- What `paw.textbuf.insert` takes besides how.
local record InsertOptions
  block: Block
end

--- An operator of the text: what it does to the region of each member of
--- a selection.
local type Operator = function(region: Region, ctx?: KeyContext)

--- The operators of the text.
local record Ops
  delete: Operator
  yank: Operator
  change: Operator
  lower: Operator
  upper: Operator
  swapcase: Operator
  increment: function(by: integer): Operator
end

--- The part of `paw.state` (paw/init.tl, kept by the kernel) that this module keeps.
local record PawState
  last_cmdline: string
end
local function kept_state(): PawState
  return paw.state as PawState
end

local record M
  type TextBuffer = TextBuffer
  type Cursor = Cursor
  type Fields = Fields
  type Line = Line
  type Text = Text
  type State = State
  type Register = Register
  type OpenOptions = OpenOptions
  type Changed = Changed
  --- The event `textbuf.changed`: the lines of a text buffer changed, by
  --- an edit, an undo or a read. For an edit key that the kernel runs
  --- itself, the kernel sends it at the end of the turn.
  changed: events.Event<Changed>
  --- The kinds by name, with the extension that made each one.
  --- `paw.textbuf.kind` puts one.
  kinds: registry.Registry<contracts.TextKind<contracts.TextItem, Fields>>
  --- The columns of a row in a column of the grid (`row * BIG + column`).
  BIG: integer
  --- The operators of the text (`d`, `y`, `c`, `gu`, `gU`, `g~`, and
  --- `increment(by)`, which makes the operator of `Ctrl-a` and `Ctrl-x`).
  ops: Ops
  width: function(s: string): integer
  copy_lines: function(lines: {Line}): {Line}
  kind_of: function(target: string): contracts.TextKind<contracts.TextItem, Fields>, {string}
  same: function(a: Data, b: Data): boolean
  here: function(): Window, TextBuffer, Text, Cursor
  replace: function(ctx?: KeyContext)
  join: function(ctx?: KeyContext)
  tilde: function(ctx?: KeyContext)
  write: function(buf: TextBuffer, force: boolean)
  buf: function(): TextBuffer
end
M.kinds = registry.new("textbuf_kinds", "text buffer kinds")
M.changed = events.event("textbuf.changed")
local BIG = 1000000
M.BIG = BIG

-- Characters -------------------------------------------------------------------

local CHAR = "[%z\1-\127\194-\244][\128-\191]*"

--- How many characters a string has (UTF-8).
local function width(s: string): integer
  local n = 0
  for _ in s:gmatch(CHAR) do
    n = n + 1
  end
  return n
end
M.width = width

--- Text cut to `w` columns, not padded.
local function clip(text: string, w: integer): string
  if w <= 0 then
    return ""
  end
  if api.str_width(text) <= w then
    return text
  end
  return util.fit(text, w)
end

--- The text before column `col` (counted in characters from 0) and after.
local function split(s: string, col: integer): string, string
  if col <= 0 then
    return "", s
  end
  local n, at = 0, #s + 1
  for pos in s:gmatch("()" .. CHAR) do
    if n == col then
      at = pos as integer
      break
    end
    n = n + 1
  end
  return s:sub(1, at - 1), s:sub(at)
end

local function char_at(s: string, col: integer): string
  local _, after = split(s, col)
  return after:match("^" .. CHAR)
end

--- A copy of lines (`{ text, id }`).
local function copy_lines(lines: {Line}): {Line}
  local out: {Line} = {}
  for i, l in ipairs(lines) do
    out[i] = {text = l.text, id = l.id}
  end
  return out
end
M.copy_lines = copy_lines

--- The text of the buffer `buffer`, named `name`, read from `lines`. With
--- `readonly`, it cannot change, and a change says `readonly`.
function M.text(buffer: integer, name: string, lines?: {Line}, readonly?: string): Text
  api.textbuf_open(buffer, name, copy_lines(lines or {}) as {types.TextLine}, readonly)
  return setmetatable({buffer = buffer, readonly = readonly} as Text, Text_mt)
end

function Text:line(row: integer): string
  return api.textbuf_line(self.buffer, row)
end
function Text:len(row: integer): integer
  return api.textbuf_len(self.buffer, row)
end
function Text:count(): integer
  return api.textbuf_state(self.buffer).count
end
--- Line `row` with its id, or nil past the last line.
function Text:row(row: integer): Line
  return api.textbuf_row(self.buffer, row) as Line
end

--- Whether the lines differ from what was read.
function Text:modified(): boolean
  return api.textbuf_state(self.buffer).modified
end

--- Tell the listeners of `textbuf.changed` that the lines changed.
function Text:changed()
  events.emit(M.changed, {tick = api.textbuf_state(self.buffer).tick})
end

--- Start a change: the edits up to `finish` are one step of the undo (an
--- insert stays one change until it is left).
function Text:begin(row: integer, col: integer)
  api.textbuf_begin(self.buffer, row, col)
end

--- End the change. A change that changed nothing leaves nothing to undo.
function Text:finish()
  api.textbuf_finish(self.buffer)
  self:changed()
end

--- Put new lines in place of all, as read again; the undo list goes.
function Text:reset(lines: {Line})
  api.textbuf_reset(self.buffer, copy_lines(lines) as {types.TextLine})
  self:changed()
end

--- The rows that `:g` has still to run its command on, as Vim marks them:
--- each change of lines moves them, and a row whose line goes is 0. Nil
--- when no `:g` runs.
local global_marks: {integer} = nil

--- The lines `r0` to `r1` are gone: the marks on them go, the marks below move up.
local function marks_removed(r0: integer, r1: integer)
  if not global_marks or r1 < r0 then
    return
  end
  for i = 1, #global_marks do
    local m = global_marks[i]
    if m >= r0 and m <= r1 then
      global_marks[i] = 0
    elseif m > r1 then
      global_marks[i] = m - (r1 - r0 + 1)
    end
  end
end

--- `n` lines came before row `at`: the marks from there move down.
local function marks_added(at: integer, n: integer)
  if not global_marks or n <= 0 then
    return
  end
  for i = 1, #global_marks do
    if global_marks[i] >= at then
      global_marks[i] = global_marks[i] + n
    end
  end
end

--- The rows `r0` to `r1` are now the rows of `text`: the lines joined to
--- `r0` lose their marks, and the lines that `text` makes move the others.
local function marks_spliced(r0: integer, r1: integer, text: string)
  local _, made = text:gsub("\n", "")
  marks_removed(r0 + 1, r1)
  marks_added(r0 + 1, made)
end

-- A text that cannot be changed (a page of help, `readonly` being what to
-- say) stays as it is, and says so.
local function frozen(t: Text): boolean
  if not t.readonly then
    return false
  end
  paw.notify(t.readonly, "warn")
  return true
end

function Text:set(row: integer, text: string)
  if frozen(self) then
    return
  end
  marks_spliced(row, row, text)
  api.textbuf_splice(self.buffer, row, 0, row, self:len(row), text)
end

--- The text from (r0, c0) up to (r1, c1), the end left out, lines joined
--- with "\n".
function Text:get_span(r0: integer, c0: integer, r1: integer, c1: integer): string
  return api.textbuf_span(self.buffer, r0, c0, r1, c1)
end

--- Remove the text from (r0, c0) up to (r1, c1); the lines between go, and
--- the first keeps its id. Returns what was removed.
function Text:delete_span(r0: integer, c0: integer, r1: integer, c1: integer): string
  if frozen(self) then
    return ""
  end
  local gone = self:get_span(r0, c0, r1, c1)
  marks_spliced(r0, r1, "")
  api.textbuf_splice(self.buffer, r0, c0, r1, c1, "")
  return gone
end

--- Put text (which may hold "\n") at a position. Lines it makes are new.
--- Returns where it ends.
function Text:insert(row: integer, col: integer, text: string): integer, integer
  if frozen(self) then
    return row, col
  end
  marks_spliced(row, row, text)
  return api.textbuf_splice(self.buffer, row, col, row, col, text)
end

--- Remove whole lines; returns them.
function Text:delete_lines(r0: integer, r1: integer): {Line}
  if frozen(self) then
    return {}
  end
  marks_removed(r0, r1)
  return api.textbuf_delete_rows(self.buffer, r0, r1) as {Line}
end

--- Put lines before row `at` (after the last with the count + 1). Into an
--- empty listing, the lines take the place of its one empty line.
function Text:insert_lines(at: integer, lines: {Line})
  if frozen(self) then
    return
  end
  marks_added(at, #lines)
  api.textbuf_insert_rows(self.buffer, at, copy_lines(lines) as {types.TextLine})
end

-- Kinds -------------------------------------------------------------------------------

--- The buffer shown in the keyboard's window, if it is a text buffer.
local function current_buf(): TextBuffer
  local _, buf = M.here()
  return buf
end

--- Make a kind of text buffer. It shows for the names that its `pattern`
--- matches (`paw://` and the others). See `docs/reference/lua-views.md`. A kind with
--- `readonly` (the message for a change) cannot change. A kind with
--- `scratch` (the message for `:w`) is never written, and `:q` closes it
--- with its changes. A `direct` kind applies its plan at `:w` with no
--- float to confirm it, except a plan that deletes something. `gutter = false`
--- removes the line numbers. paw does not read a `static` kind again when
--- the project changes. `paint(canvas, x, y, text, kind, width, row, buf)`
--- draws a line in place of the usual colors.
---   paw.textbuf.kind("clips", { pattern = "^paw://clips$", read = ..., format = ..., parse = ..., plan = ... })
--- A kind also has the fields of a buffer type, next to the text:
--- `keymaps`, `motions`, `textobjects` and `operators` (see
--- `paw.layout.powers`. Their `ctx` has `buf`, `kind`, `args` and `target`).
--- `complete(ctx, before, row)` gives the words that `<Tab>` puts.
--- `describe(ctx)` is for `K`, and `status(ctx, line)` is for the `view`
--- component of the status line. Its keys are in key scope
--- `textbuf.<name>`, before the keys of the text.
function M.kind<I is contracts.TextItem, F>(name: string, spec: contracts.TextKind<I, F>): contracts.TextKind<I, F>
  spec.name = name
  spec.pattern = spec.pattern or ("^paw://" .. name:gsub("%p", "%%%0") .. "$")
  M.kinds:put(name, spec as contracts.TextKind<contracts.TextItem, Fields>)
  layout.powers(
    "textbuf." .. name,
    spec,
    function(fn: Wrapped): Wrapped
      return function(ctx: KeyContext, region?: Region): Region
        local buf = current_buf()
        ctx = ctx or {}
        if buf then
          ctx.buf, ctx.kind, ctx.args, ctx.target = buf as LayoutBuffer, buf.state.kind, buf.state.args, buf.target
        end
        return fn(ctx, region)
      end
    end
  )
  return spec
end

--- The kind a buffer name is of, and what its pattern took from it.
local function kind_of(target: string): contracts.TextKind<contracts.TextItem, Fields>, {string}
  if not (target is string) then
    return nil
  end
  for _, spec in pairs(M.kinds:entries()) do
    local found = {target:match(spec.pattern)}
    if found[1] ~= nil then
      if found[1] == target and not spec.pattern:find("%(") then
        found = {}
      end
      return spec, found
    end
  end
end
M.kind_of = kind_of

--- Put cells in columns. Each column is as wide as its widest cell, with
--- two spaces between columns. paw removes the spaces at the end.
function M.align(rows: {{string}}): {string}
  local widths: {integer} = {}
  for _, cells in ipairs(rows) do
    for i, cell in ipairs(cells) do
      widths[i] = math.max(widths[i] or 0, width(cell))
    end
  end
  local out: {string} = {}
  for r, cells in ipairs(rows) do
    local parts: {string} = {}
    for i, cell in ipairs(cells) do
      parts[i] = i < #cells and cell .. string.rep(" ", widths[i] - width(cell)) or cell
    end
    out[r] = (table.concat(parts, "  "):gsub("%s+$", ""))
  end
  return out
end

--- The cells of a line: the stretches between runs of two spaces or more
--- (or a tab), each with the column it starts at.
function M.cells(text: string): {Cell}
  local out: {Cell} = {}
  local col = 0
  local pos = 1
  while pos <= #text do
    local s, e = text:find("%S.-%f[%s]", pos)
    if not s then
      s, e = text:find("%S.*$", pos)
      if not s then
        break
      end
    end
    -- A quoted name goes on to its closing quote, whatever spaces it holds.
    if text:sub(s, s) == '"' then
      local close = s + 1
      while true do
        local q = text:find('"', close, true)
        if not q then
          break
        end
        if text:sub(q - 1, q - 1) ~= "\\" then
          e = math.max(e, q)
          break
        end
        close = q + 1
      end
      local rest = text:find("%f[%s]", e + 1)
      e = rest and rest - 1 or #text
    end
    -- A cell goes on through single spaces.
    while true do
      local ns, ne = text:find("^ %S.-%f[%s]", e + 1)
      if not ns then
        ns, ne = text:find("^ %S.*$", e + 1)
      end
      if not ns then
        break
      end
      e = ne
    end
    col = col + width(text:sub(pos, s - 1))
    local cell = text:sub(s, e)
    out[#out + 1] = {text = cell, col = col}
    col = col + width(cell)
    pos = e + 1
  end
  return out
end

--- A name as a cell: quoted when it would not read back as itself.
function M.quote(name: string | number): string
  local text = tostring(name or "")
  if text == "" or text:find("  ") or text:find("\t") or text:match("^%s") or text:match("%s$") or text:match('^"') then
    return '"' .. text:gsub('"', '\\"') .. '"'
  end
  return text
end

--- A cell's text without the quotes `quote` put round it.
function M.unquote(cell: string): string
  local inner = cell:match('^"(.*)"$')
  if inner then
    return (inner:gsub('\\"', '"'))
  end
  return cell
end

-- Buffers ----------------------------------------------------------------------------

local function ctx_of(buf: TextBuffer): Context
  local st = buf.state
  return {target = buf.target, args = st.args, buf = buf as LayoutBuffer, kind = st.kind}
end

--- An item as a kind's `read` may give it: with the fields it reads as.
local record Item is contracts.TextItem
  fields: Fields
end

--- The lines a kind gives now: `{ text, id }` each, and the fields each id
--- reads as.
local function read(buf: TextBuffer): {Line}, {Id: Fields}, string
  local st = buf.state
  local ctx = ctx_of(buf)
  local items: {contracts.TextItem}
  local err: string
  local ok, failed = pcall(function() items, err = st.kind.read(ctx) end) as (boolean, string)
  if not ok then
    return nil, nil, messages.reason(failed)
  end
  if not items then
    return nil, nil, err
  end
  local rows: {{string}} = {}
  for i, item in ipairs(items) do
    local cells: {string}
    local fine, why = pcall(function() cells = st.kind.format(item, ctx) end) as (boolean, string)
    if not fine then
      return nil, nil, messages.reason(why)
    end
    rows[i] = cells
  end
  local texts = M.align(rows)
  local lines: {Line} = {}
  local fields: {Id: Fields} = {}
  for i, item in ipairs(items) do
    lines[i] = {text = texts[i], id = item.id}
    -- What the text reads as, not what the project holds: a line left as
    -- it was is no change, however the project rounds.
    local parsed = st.kind.parse(texts[i], ctx)
    fields[item.id] = parsed or (item as Item).fields or {}
  end
  return lines, fields
end

local function texts_equal(a: {Line}, b: {Line}): boolean
  if #a ~= #b then
    return false
  end
  for i = 1, #a do
    if a[i].text ~= b[i].text or a[i].id ~= b[i].id then
      return false
    end
  end
  return true
end

--- Read the buffer again from the project: the text, what it was read
--- from, and its undo list.
function M.reload(buf: TextBuffer)
  local st = buf.state
  local lines, fields, err = read(buf)
  if not lines then
    st.error = err
    lines, fields = {}, {}
  else
    st.error = nil
  end
  st.text:reset(lines)
  st.fields, st.conflict = fields, false
  st.order = {}
  for i, l in ipairs(lines) do
    st.order[l.id] = i
  end
  st.seen = project_edits("edits")
  st.parsed = {}
  api.ui_redraw()
end

--- Call it after the project changed. paw reads an unmodified buffer again.
--- paw marks a modified buffer as older than the project.
function M.sync(buf: TextBuffer)
  local st = buf.state
  if st.kind.static then
    return
  end
  local edits = project_edits("edits")
  if edits == st.seen then
    return
  end
  st.seen = edits
  local lines = read(buf)
  if not lines or texts_equal(lines, st.text.base) then
    return
  end
  if st.text:modified() then
    st.conflict = true
  else
    M.reload(buf)
  end
end

-- Every text buffer keeps up with the project as it changes.
local function sync_all()
  for _, buf in pairs(layout.buffers) do
    local tb = buf as TextBuffer
    if buf.type == "textbuf" and tb.state and tb.state.kind then
      M.sync(tb)
    end
  end
end
-- What was not written of another project is not for this one.
events.on(
  kernel_events.project_loaded,
  function()
    for _, buf in pairs(layout.buffers) do
      local tb = buf as TextBuffer
      if buf.type == "textbuf" and tb.state and tb.state.kind and not tb.state.kind.static then
        M.reload(tb)
      end
    end
  end
)
for _, family in ipairs({"part.*", "device.*", "project.*", "tempo.*"}) do
  events.on(events.pattern(family), sync_all)
end

--- What one line reads as: the fields, or nil and what is wrong. Kept by
--- text, as lines are read on every redraw.
local function parse(buf: TextBuffer, text: string): Fields, string
  local st = buf.state
  if text:match("^%s*$") then
    return nil
  end
  local hit = st.parsed[text]
  if hit then
    return hit[1] as Fields, hit[2] as string
  end
  local fields: Fields
  local err: string
  local ok, failed = pcall(function() fields, err = st.kind.parse(text, ctx_of(buf)) end) as (boolean, string)
  if not ok then
    fields, err = nil, messages.reason(failed)
  end
  st.parsed[text] = {fields, err}
  return fields, err
end

--- True if the values of two fields are the same: numbers within a small tolerance,
--- and tables field by field.
local function same(a: Data, b: Data): boolean
  if a == b then
    return true
  end
  if not (a is {Data: Data}) or not (b is {Data: Data}) then
    if a is number and b is number then
      return math.abs(a - b) < 1e-9
    end
    return false
  end
  for k, v in pairs(a) do
    if not same(v, b[k]) then
      return false
    end
  end
  for k in pairs(b) do
    if a[k] == nil then
      return false
    end
  end
  return true
end

M.same = same

--- The changes that the lines ask for, compared with the data that paw
--- read. They are the lines that paw cannot read, and the items deleted,
--- changed (with the fields that changed), copied and added. It also tells if the kept items
--- are in a different order.
function M.changes(buf: TextBuffer): contracts.TextChanges<Fields>
  local st = buf.state
  local out: contracts.TextChanges<Fields> = {
    deleted = {}, changed = {}, copied = {}, added = {}, lines = {}, errors = {}, moved = false
  }
  local seen: {Id: boolean} = {}
  local kept: {Id} = {}
  for row, line in ipairs(st.text.lines) do
    if not line.text:match("^%s*$") then
      local fields, err = parse(buf, line.text)
      if not fields then
        out.errors[#out.errors + 1] = {row = row, text = line.text, error = err or "this line does not read"}
      else
        local entry: contracts.TextLine<Fields> = {row = row, fields = fields, id = line.id}
        local base = line.id ~= nil and st.fields[line.id]
        if base and not seen[line.id] then
          seen[line.id] = true
          entry.base = base
          entry.keys = {}
          for k, v in pairs(fields) do
            if not same(v, base[k]) then
              entry.keys[#entry.keys + 1] = k
            end
          end
          for k in pairs(base) do
            if fields[k] == nil then
              entry.keys[#entry.keys + 1] = k
            end
          end
          table.sort(entry.keys)
          if #entry.keys > 0 then
            out.changed[#out.changed + 1] = entry as contracts.TextChange<Fields>
          end
          kept[#kept + 1] = line.id
        elseif base then
          entry.copy_of, entry.base, entry.id = line.id, base, nil
          out.copied[#out.copied + 1] = entry
        else
          entry.id = nil
          out.added[#out.added + 1] = entry
        end
        out.lines[#out.lines + 1] = entry
      end
    end
  end
  local before: {Id} = {}
  for _, l in ipairs(st.text.base) do
    if not seen[l.id] then
      out.deleted[#out.deleted + 1] = {id = l.id, base = st.fields[l.id], row = st.order[l.id]}
    else
      before[#before + 1] = l.id
    end
  end
  for i, id in ipairs(kept) do
    if before[i] ~= id then
      out.moved = true
    end
  end
  -- The lines that moved: those out of the longest run that kept its
  -- order, each with where it was read (`from`) and where it is (`place`).
  local seq: {contracts.TextLine<Fields>} = {}
  for i, e in ipairs(out.lines) do
    e.place = i
    if e.base and not e.copy_of then
      seq[#seq + 1] = e
    end
  end
  local len: {integer} = {}
  local prev: {integer: integer} = {}
  local best = 0
  local last: integer
  for i, e in ipairs(seq) do
    e.from = st.order[e.id]
    len[i] = 1
    for j = 1, i - 1 do
      if seq[j].from < e.from and len[j] + 1 > len[i] then
        len[i], prev[i] = len[j] + 1, j
      end
    end
    if len[i] > best then
      best, last = len[i], i
    end
  end
  local stays: {integer: boolean} = {}
  while last do
    stays[last], last = true, prev[last]
  end
  out.moves = {}
  for i, e in ipairs(seq) do
    if not stays[i] then
      out.moves[#out.moves + 1] = e
    end
  end
  return out
end

-- Windows ---------------------------------------------------------------------------

-- The window a graphical frontend shows a buffer in, of its own.
local loose: Window
-- Insert mode under way.
local ins: Insert
paw.seats.keep(
  "textbuf", function(): Insert return ins end, function(i: Insert) ins = i end, function(): Insert return nil end
)

--- The text buffer window the keyboard is in.
function M.current(): Window
  local win = layout.current()
  if win and win.view == "textbuf" then
    return win
  end
  if ui().focused == "textbuf" and loose then
    return loose
  end
end

local function win_by_id(id: integer): Window
  return layout.get(id) or (loose and loose.id == id and loose) or nil
end

--- The fields of a cursor that the kernel keeps for each window.
local CURSOR_FIELDS: {string: boolean} = {row = true, col = true, top = true, want = true, height = true}
--- The window of each cursor, by the cursor.
local window_of: {Cursor: integer} = setmetatable({}, {__mode = "k"})
--- A cursor reads and writes its fields in the kernel: a key that the
--- kernel runs moves it with no call into Lua.
local Cursor_mt: metatable<Cursor> = {
  __index = function(c: Cursor, key: string): integer
    if CURSOR_FIELDS[key] then
      return (api.textbuf_cursor(window_of[c]) as {string: integer})[key]
    end
  end,
  __newindex = function(c: Cursor, key: string, value: integer)
    if not CURSOR_FIELDS[key] then
      rawset(c as {string: integer}, key, value)
      return
    end
    local now = api.textbuf_cursor(window_of[c]) as {string: integer}
    now[key] = value
    api.textbuf_cursor_set(window_of[c], now as types.TextCursor)
  end,
}

--- The cursor of a window (`win.state`), which the kernel keeps.
local function state(win: Window): Cursor
  local s = win.state as Cursor
  if window_of[s] == win.id then
    return s
  end
  api.textbuf_cursor_set(win.id, {row = 1, col = 0, top = 1})
  local c = setmetatable({} as Cursor, Cursor_mt)
  window_of[c] = win.id
  for k, v in pairs(s as {string: integer}) do
    (c as {string: integer})[k] = v
  end
  win.state = c as {string: string | number | boolean}
  return c
end

--- The window, its buffer, the buffer's text and the window's cursor.
function M.here(): Window, TextBuffer, Text, Cursor
  local win = M.current()
  local buf = win and layout.buf_of(win) as TextBuffer
  if not (buf and buf.state and buf.state.text) then
    return nil
  end
  return win, buf, buf.state.text, state(win)
end
local here = M.here

--- The text buffer of the focused window and the window, when the kernel
--- can take its keys: in normal mode, with no float, hover or grab.
native.text = function(): integer, integer
  local u = ui()
  if keymap.mode ~= "n" or u.focused ~= "textbuf" or u.overlaid() then
    return nil
  end
  local win, buf = here()
  if win then
    return buf.id, win.id
  end
end

--- Keep the cursor on the text: on a line, and on a character of it (or
--- at the end with `past`, as insert mode may be).
local function clamp(t: Text, s: Cursor, past?: boolean)
  s.row = math.tointeger(util.clamp(s.row, 1, t:count()))
  local n = t:len(s.row)
  s.col = math.tointeger(util.clamp(s.col, 0, math.max(0, past and n or n - 1)))
end

local function first_nonblank(t: Text, row: integer): integer
  local text = t:line(row)
  local lead = text:match("^%s*")
  return width(lead) < width(text) and width(lead) or 0
end

--- A change has been made that `.` may repeat.
local function changed(buf: TextBuffer)
  local st = buf.state
  st.modified = st.text:modified()
  if keymap.changed then
    keymap.changed()
  end
end

-- Motions --------------------------------------------------------------------------

--- The motions: each moves the cursor of the current window.
local motions: {string: contracts.KeyFn} = {}

--- The motion of the kernel named `name` (`text.word_next`, or `f`, `F`,
--- `t`, `T` with the character typed).
local function move(name: string): contracts.KeyFn
  return function(ctx?: KeyContext)
    local win, buf = here()
    if not win then
      return
    end
    api.textbuf_move(buf.id, win.id, name, ctx.count, ctx.mode == "o", ctx.char)
  end
end

--- The motions of the kernel, by key: the name of each, which the kernel
--- runs a key by.
local MOTIONS: {{string}} = {
  {"left", "text.left"},
  {"right", "text.right"},
  {"down", "text.down"},
  {"up", "text.up"},
  {"first", "text.first"},
  {"last", "text.last"},
  {"home", "text.home"},
  {"nonblank", "text.nonblank"},
  {"line_end", "text.line_end"},
  {"w", "text.word_next"},
  {"W", "text.big_word_next"},
  {"b", "text.word_back"},
  {"B", "text.big_word_back"},
  {"e", "text.word_end"},
  {"E", "text.big_word_end"},
  {";", "text.find_again"},
  {",", "text.find_back_again"},
  {"half_down", "text.half_down"},
  {"half_up", "text.half_up"},
  {"f", "f"},
  {"F", "F"},
  {"t", "t"},
  {"T", "T"},
}
for _, pair in ipairs(MOTIONS) do
  motions[pair[1]] = move(pair[2])
end

-- Regions ---------------------------------------------------------------------------

--- A region of the keymap as a span of the text: `kind` "line" (rows
--- `r0` to `r1`), "char" (from (r0, c0) up to (r1, c1), the end left out)
--- or "block" (rows and columns `c0` to `c1`, the end left out). The end
--- of the region is the end of its last character (`paw.selection` and
--- the inclusive motions give it so). A selection that takes the end of a
--- line takes its line break.
local function span(region: Region, t: Text): Span
  if region.kind == "line" then
    return {
      kind = "line", r0 = math.tointeger(math.max(1, region.r0)), r1 = math.tointeger(math.min(t:count(), region.r1))
    }
  end
  local a, b = math.tointeger(region.c0), math.tointeger(region.c1)
  local r0, c0 = a // BIG, a % BIG
  local r1, c1 = b // BIG, b % BIG
  if region.kind == "block" then
    local lo, hi = math.min(c0, c1 - 1), math.max(c0, c1 - 1)
    return {kind = "block", r0 = math.tointeger(region.r0), r1 = math.tointeger(region.r1), c0 = lo, c1 = hi + 1}
  end
  if region.made == "selection" and c1 > t:len(r1) then
    if r1 < t:count() then
      r1, c1 = r1 + 1, 0
    else
      c1 = t:len(r1)
    end
  end
  return {kind = "char", r0 = r0, c0 = c0, r1 = r1, c1 = c1}
end

local function region_of(r0: integer, c0: integer, r1: integer, c1: integer, kind?: string): Region
  return {
    view = "textbuf",
    kind = kind or "char",
    r0 = r0,
    r1 = r1,
    c0 = r0 * BIG + c0,
    c1 = r1 * BIG + c1,
    made = "object",
  }
end

-- Insert mode ---------------------------------------------------------------------

local insert_key: function(key: string, pasted?: boolean)

--- Show what an edit of the kernel says.
local function say(said: types.Said)
  if said then
    paw.notify(said.text, said.level)
  end
end

--- Run the edit `e` at the cursor of `win` on the text of `buf`, and show
--- what it says.
local function edit(win: Window, buf: TextBuffer, e: types.TextEdit): types.TextEdited
  local done = api.textbuf_edit(buf.id, win.id, e)
  say(done.said)
  return done
end

local function insert_finish()
  local done = ins
  ins = nil
  if done and done.grab then
    done.grab:release()
  end
  if not done then
    return
  end
  local win = win_by_id(done.win)
  local buf = layout.buffers[done.buf] as TextBuffer
  if not (win and buf and buf.state.text) then
    return
  end
  edit(win, buf, {kind = "finish_insert", block = done.block as types.TextBlock})
  buf.state.text:changed()
  if keymap.mode == "i" then
    keymap.set_mode("n")
  end
  changed(buf)
end

--- The words that begin with `typed`, then those that hold it, in the
--- order that the kind gives them.
local function matching(words: {string}, typed: string): {string}
  local first, others: {string}, {string} = {}, {}
  local want = typed:lower()
  for _, word in ipairs(words) do
    local at = word:lower():find(want, 1, true)
    if at == 1 then
      first[#first + 1] = word
    elseif at then
      others[#others + 1] = word
    end
  end
  return table.move(others, 1, #others, #first + 1, first)
end

--- Put the next word of the completion (or the one before, `by` -1) at the
--- cursor. False when the kind of the buffer has no completion.
local function complete_word(win: Window, buf: TextBuffer, by: integer): boolean
  local kind = buf.state.kind
  if not kind.complete then
    return false
  end
  local now = ins.completion
  if not now then
    local cursor = api.textbuf_cursor(win.id)
    local before = split(buf.state.text:line(cursor.row), cursor.col)
    local given = kind.complete(ctx_of(buf), before, cursor.row)
    local _, typed = split(before, given.from)
    now = {words = matching(given.words, typed), typed = typed, at = 0}
    if #now.words == 0 then
      paw.notify(typed == "" and "nothing to complete here" or "nothing completes `" .. typed .. "`", "warn")
      return true
    end
    ins.completion = now
  end
  local shown = now.words[now.at] or now.typed
  now.at = math.tointeger((now.at + by) % (#now.words + 1))
  for _ = 1, width(shown) do
    edit(win, buf, {kind = "type", key = "<BS>"})
  end
  edit(win, buf, {kind = "paste", text = now.words[now.at] or now.typed})
  return true
end

--- What each key of insert mode does to a completion.
local COMPLETES: {string: integer} = {["<Tab>"] = 1, ["<C-n>"] = 1, ["<S-Tab>"] = -1, ["<C-p>"] = -1}

insert_key = function(key: string, pasted?: boolean)
  local win = ins and win_by_id(ins.win)
  local buf = ins and layout.buffers[ins.buf] as TextBuffer
  if not (win and buf) then
    if ins and ins.grab then
      ins.grab:release()
    end
    ins = nil
    return
  end
  if COMPLETES[key] and not pasted and complete_word(win, buf, COMPLETES[key]) then
    return
  end
  ins.completion = nil
  if pasted then
    edit(win, buf, {kind = "paste", text = key})
    return
  end
  if key == "<Esc>" or key == "<C-c>" or key == "<C-[>" then
    return insert_finish()
  end
  if key == "<C-o>" then
    ins.grab:release()
    ins.grab = nil
    keymap.insert_once(
      function(resumed: boolean)
        if resumed and ins then
          ins.grab = ui().grab(insert_key, insert_finish)
        end
      end
    )
    return
  end
  edit(win, buf, {kind = "type", key = key})
end

--- Hand the keyboard to insert mode in a window, its change begun.
local function begin_insert(win: Window, buf: TextBuffer, block?: Block)
  ins = {win = win.id, buf = buf.id, block = block}
  ins.grab = ui().grab(insert_key, insert_finish)
  keymap.set_mode("i")
end

--- How insert mode starts, by the key of Vim.
local INSERTS: {string: types.TextInsert} = {
  i = "before", a = "after", I = "nonblank", A = "end", o = "below", O = "above"
}

--- Start insert mode at the cursor of the current window. `how` is "i"
--- before the cursor, "a" after it, or "I" at the first character that is
--- not a space. It is "A" at the end, "o" on a new line below, or "O" above.
function M.insert(how: string, opts?: InsertOptions)
  local win, buf, t = here()
  if not win then
    return
  end
  if t.readonly then
    return paw.notify(t.readonly, "warn")
  end
  if keymap.mode == "x" then
    keymap.set_mode("n")
  end
  edit(win, buf, {kind = "insert", how = INSERTS[how]})
  begin_insert(win, buf, opts and opts.block)
end

--- The payload of `mode.changed` (paw/keymap.tl): the mode, and the one before.
local type ModeChanged = KeymapModule.ModeChanged

-- Insert mode ends when the window loses the keyboard.
events.on(
  paw.keymap.mode_changed,
  function(e: ModeChanged)
    if e.insert == "end" and ins then
      insert_finish()
    end
  end
)

-- Operators -----------------------------------------------------------------------

--- The operator of the kernel named `operator`, on the region of each
--- member of a selection. `c` goes on in insert mode.
local function on_span(operator: types.TextOperator): Operator
  return function(region: Region, ctx?: KeyContext)
    local win, buf, t = here()
    if not win then
      return
    end
    ctx = ctx or {}
    local sp = span(region, t) as types.TextSpan
    local done = api.textbuf_operate(buf.id, win.id, operator, sp, ctx.keys, ctx.register)
    say(done.said)
    if done.insert then
      return begin_insert(win, buf, done.block as Block)
    end
    t:changed()
    changed(buf)
  end
end

M.ops = {
  delete = on_span("delete"),
  yank = on_span("yank"),
  change = on_span("change"),
  lower = on_span("lower"),
  upper = on_span("upper"),
  swapcase = on_span("swapcase"),
}

-- Numbers: Ctrl-a and Ctrl-x -----------------------------------------------------------

--- Add `n` to the number at or after column `col` of a text, up to column
--- `limit`. A sign before it counts. Decimals also count, and paw keeps
--- them. Returns the new text and the column of the last character of the number.
function M.add_number(text: string, col: integer, n: number, limit?: integer): string, integer
  local done = api.textbuf_add_number(text, col, math.tointeger(n), limit)
  if done then
    return done.text, done.col
  end
end

--- Run the edit `e` of a key in normal or visual mode at the cursor of
--- the current window. A change that `.` does again tells the keymap.
local function edit_here(e: types.TextEdit, repeats: boolean)
  local win, buf, t = here()
  if not win then
    return
  end
  edit(win, buf, e)
  t:changed()
  if repeats then
    changed(buf)
  end
end

--- Add `n` to the number at or after the cursor (`Ctrl-a`, `Ctrl-x`).
function M.increment(n: number)
  edit_here({kind = "increment", by = math.tointeger(n)}, true)
end

--- The operator that adds `by` times the count to the numbers selected.
M.ops.increment = function(by: integer): Operator
  return function(region: Region, ctx?: KeyContext)
    local _, _, t = here()
    if t then
      local n = by * (ctx and ctx.count or 1)
      edit_here({kind = "increment_span", span = span(region, t) as types.TextSpan, by = n}, true)
    end
  end
end

-- Putting ---------------------------------------------------------------------------

--- Put a register's text after the cursor, or before it (`p`, `P`).
function M.put(before: boolean, register?: string, count?: integer)
  edit_here({kind = "put", before = before, register = register, count = count or 1}, true)
end

-- Small changes -----------------------------------------------------------------------

--- Replace the characters under the cursor with the one typed (`r`).
function M.replace(ctx?: KeyContext)
  if ctx.char and not ctx.char:match("^<.+>$") then
    edit_here({kind = "replace", char = ctx.char, count = ctx.count or 1}, true)
  end
end

--- Join lines (`J`).
function M.join(ctx?: KeyContext)
  edit_here({kind = "join", count = ctx.count or 1}, true)
end

--- Swap the case of the characters under the cursor (`~`).
function M.tilde(ctx?: KeyContext)
  edit_here({kind = "tilde", count = ctx.count or 1}, true)
end

--- Undo `n` changes of the text, or redo them.
function M.undo(redo: boolean, n?: integer)
  edit_here({kind = "undo", redo = redo, count = n or 1}, false)
end

--- Undo or redo as `M.undo` does while the text has a change left, and
--- then the project: for the keys of a kind whose `:w` applies at once, so
--- that `u` after `:w` takes back what it did.
function M.undo_through(redo: boolean, n?: integer)
  local _, buf = M.here()
  if not buf then
    return
  end
  local state_of = api.textbuf_state(buf.id)
  local left = redo and state_of.redos or state_of.undos
  if left > 0 then
    M.undo(redo, n)
  else
    commands.exec((n or 1) .. (redo and "redo" or "undo"))
    M.sync(buf)
  end
end

-- Text objects ------------------------------------------------------------------------

local type Object = KeymapModule.TextObject

local function word_object(around: boolean, big: boolean): Object
  return function(): Region
    local win, buf, _, s = here()
    if not win then
      return nil
    end
    local word = api.textbuf_word(buf.id, win.id, around, big)
    if word then
      return region_of(s.row, word.c0, s.row, word.c1)
    end
  end
end

--- A field of the line under the cursor: its value (after a keyword the
--- kind names), or with `around` the whole field.
local function field_object(around: boolean): Object
  return function(): Region
    local win, buf, t, s = here()
    if not win then
      return nil
    end
    local cells = M.cells(t:line(s.row))
    local pick: Cell
    for _, cell in ipairs(cells) do
      if cell.col <= s.col then
        pick = cell
      end
    end
    pick = pick or cells[1]
    if not pick then
      return nil
    end
    local from, to = pick.col, pick.col + width(pick.text)
    if not around then
      local kw = buf.state.kind.keywords or {}
      local word = pick.text:match("^(%S+) (.+)$")
      if word and kw[word] then
        from = from + width(word) + 1
      end
      local sign = pick.text:match("^(▸) ") or pick.text:match("^(>) ")
      if sign then
        from = pick.col + width(sign) + 1
      end
    end
    return region_of(s.row, from, s.row, to)
  end
end

-- Ex lines -----------------------------------------------------------------------------
--
-- What `:` takes in a text buffer, before the commands do: `:w`, `:w!`,
-- `:e!`, a line number, and ranges of lines (`%`, `.`, `$`, `'<,'>`,
-- numbers, `+n`) for `:s`, `:g`, `:v`, `:sort`, `:d`, `:y`, `:m`, `:normal`.

local function address(text: string, t: Text, s: Cursor): integer, string
  local base: integer
  local rest = text
  local function take(pat: string): string
    local got = rest:match("^" .. pat)
    if got then
      rest = rest:sub(#got + 1)
    end
    return got
  end
  if take("%.") then
    base = s.row
  elseif take("%$") then
    base = t:count()
  elseif take("'<") then
    local v = selection.span(selection.last())
    base = v and math.tointeger(v.r0) or s.row
  elseif take("'>") then
    local v = selection.span(selection.last())
    base = v and math.tointeger(v.r1) or s.row
  else
    local n = take("%d+")
    if n then
      base = math.tointeger(tonumber(n))
    end
  end
  while true do
    local sign, n = rest:match("^([%+%-])(%d*)")
    if not sign then
      break
    end
    rest = rest:sub(#sign + #n + 1)
    base = (base or s.row) + (sign == "-" and -1 or 1) * (math.tointeger(tonumber(n)) or 1)
  end
  return base, rest
end

local function range(line: string, t: Text, s: Cursor): integer, integer, string, boolean
  if line:sub(1, 1) == "%" then
    return 1, t:count(), line:sub(2), true
  end
  local a, rest = address(line, t, s)
  if not a then
    return nil, nil, line, false
  end
  local b = a
  if rest:sub(1, 1) == "," or rest:sub(1, 1) == ";" then
    local second: integer
    second, rest = address(rest:sub(2), t, s)
    b = second or a
  end
  if a > b then
    a, b = b, a
  end
  return a, b, rest, true
end

--- What a `\` before a letter means in a Vim pattern, as Lua's.
local VIM_CLASSES: {string: string} = {
  d = "%d",
  D = "%D",
  s = "%s",
  S = "%S",
  w = "[%w_]",
  W = "[^%w_]",
  a = "%a",
  A = "%A",
  l = "%l",
  u = "%u",
  x = "%x",
  t = "\t",
  ["<"] = "%f[%w_]",
  [">"] = "%f[^%w_]",
}
--- What a `\` before a sign means in a Vim pattern, as Lua's: a repeat or a group.
local VIM_SIGNS: {string: string} = {["+"] = "+", ["?"] = "?", ["="] = "?", ["("] = "(", [")"] = ")"}
--- What Vim cannot say in a Lua pattern, with what to write in place of it.
local VIM_REFUSED: {string: string} = {
  ["|"] = "`\\|` (one of two): run `:s` once for each",
  ["{"] = "`\\{n,m}` (a count): write the item again, or `\\{-}` for as few as can be",
}
local LUA_MAGIC = "^$()%.[]*+-?"

--- True when the Vim pattern `pat` has a repeat at `i`: `*`, `\+`, `\?`, `\=` or `\{`.
local function repeat_at(pat: string, i: integer): boolean
  local ch = pat:sub(i, i)
  return ch == "*" or (ch == "\\" and ("+?={"):find(pat:sub(i + 1, i + 1), 1, true) ~= nil)
end

--- A pattern of Vim (`magic`, as `:s` takes it) as a Lua pattern, or nil
--- and what it cannot be. `.` `*` `[...]`, `^` at the start, `$` at the
--- end and `\+ \? \= \( \) \{-} \< \> \d \s \w` keep their sense; every
--- other sign is itself. A repeat of a group, and a `\` before another
--- letter or a digit, are refused: Lua cannot say them.
local function lua_pattern(pat: string): string, string
  local out: {string} = {}
  local i, n = 1, #pat
  local function literal(ch: string)
    out[#out + 1] = LUA_MAGIC:find(ch, 1, true) and "%" .. ch or ch
  end
  while i <= n do
    local ch = pat:sub(i, i)
    if ch == "\\" then
      local nx = pat:sub(i + 1, i + 1)
      if pat:sub(i + 1, i + 3) == "{-}" then
        out[#out + 1], i = "-", i + 4
      elseif VIM_CLASSES[nx] then
        out[#out + 1], i = VIM_CLASSES[nx], i + 2
      elseif nx == ")" and repeat_at(pat, i + 2) then
        return nil, "Lua patterns have no repeat of a group: write the group again"
      elseif VIM_SIGNS[nx] then
        out[#out + 1], i = VIM_SIGNS[nx], i + 2
      elseif VIM_REFUSED[nx] then
        return nil, "Lua patterns have no " .. VIM_REFUSED[nx]
      elseif nx:match("%w") then
        return nil, "Lua patterns have no `\\" .. nx .. "`: write the character itself, or a class such as `\\s`"
      else
        literal(nx ~= "" and nx or "\\")
        i = i + 2
      end
    elseif ch == "[" and pat:find("]", i + 2, true) then
      local close = pat:find("]", i + 2, true)
      local body = pat:sub(i + 1, close - 1)
      body = body:gsub("%%", "%%%%"):gsub(
        "\\([dswDSWa])",
        function(c: string): string local class = VIM_CLASSES[c]; return class:match("^%[(.*)%]$") or class end
      )
      out[#out + 1], i = "[" .. body .. "]", close + 1
    elseif ch == "." or ch == "*" then
      out[#out + 1], i = ch, i + 1
    elseif ch == "^" and i == 1 then
      out[#out + 1], i = ch, i + 1
    elseif ch == "$" and i == n then
      out[#out + 1], i = ch, i + 1
    else
      literal(ch)
      i = i + 1
    end
  end
  local lua = table.concat(out)
  if not pcall(string.find, "", lua) then
    return nil, "the pattern does not read: " .. pat
  end
  return lua
end

local function replacement(rep: string): string
  return (rep:gsub("%%", "%%%%"):gsub("\\(%d)", "%%%1"):gsub("&", "%%0"):gsub("\\%%%%0", "&"))
end

--- A match that `:s` with the flag `c` asks about: its line, and the
--- number of the match in that line.
local record Match
  row: integer
  nth: integer
end

--- The pattern, the replacement and the flags of the line of `:s`, or
--- nil and the reason.
local function substitute_parts(args: string): string, string, string, string
  local sep = args:sub(1, 1)
  if sep == "" or sep:match("[%w%s\"|]") then
    return nil, nil, nil, "usage: s/pattern/replacement/[gc]"
  end
  local parts: {string} = {}
  local cur, i = "", 2
  while i <= #args do
    local ch = args:sub(i, i)
    if ch == "\\" and args:sub(i + 1, i + 1) == sep then
      cur, i = cur .. sep, i + 2
    elseif ch == "\\" then
      cur, i = cur .. ch .. args:sub(i + 1, i + 1), i + 2
    elseif ch == sep and #parts < 2 then
      parts[#parts + 1], cur, i = cur, "", i + 1
    else
      cur, i = cur .. ch, i + 1
    end
  end
  parts[#parts + 1] = cur
  local pat, rep, flags = parts[1] or "", parts[2] or "", parts[3] or ""
  if pat == "" then
    return nil, nil, nil, "no pattern"
  end
  local bad = flags:match("[^gc]")
  if bad then
    return nil, nil, nil, "s takes the flags g and c, not " .. bad
  end
  local lua, why = lua_pattern(pat)
  if not lua then
    return nil, nil, nil, why
  end
  return lua, replacement(rep), flags
end

--- Replace the matches of `pat` in the lines `a` to `b`: each match with
--- the flag `g`, else the first of each line. With `chosen`, only the
--- matches that it names. Gives the count of the matches replaced and of
--- the lines.
local function replace_matches(
  t: Text, a: integer, b: integer, pat: string, rep: string, all: boolean, chosen?: {string: boolean}
): integer, integer
  local anchored = pat:sub(1, 1) == "^"
  local body = anchored and pat:sub(2) or pat
  local escapes = body:match("(%%*)%$$")
  local at_end = escapes ~= nil and #escapes % 2 == 0
  if at_end then
    body = body:sub(1, -2)
  end
  local placed = (anchored and "^" or "") .. "()" .. body .. "()" .. (at_end and "$" or "")
  local whole = "^" .. body .. "$"
  local count, lines = 0, 0
  for r = a, b do
    local line, nth = t:line(r), 0
    local new = line:gsub(
      placed,
      function(...: string | integer): string
        local n = select("#", ...)
        local from, to = select(1, ...) as integer, select(n, ...) as integer
        nth = nth + 1
        if (nth > 1 and not all) or (chosen and not chosen[r .. ":" .. nth]) then
          return nil
        end
        count = count + 1
        return (line:sub(from, to - 1):gsub(whole, rep))
      end
    )
    if new ~= line then
      t:set(r, new)
      lines = lines + 1
    end
  end
  return count, lines
end

--- The matches that `:s` with the flag `c` asks about, in order.
local function matches(t: Text, a: integer, b: integer, pat: string, all: boolean): {Match}
  local out: {Match} = {}
  for r = a, b do
    local nth = 0
    for _ in t:line(r):gmatch(pat) do
      nth = nth + 1
      if nth > 1 and not all then
        break
      end
      out[#out + 1] = {row = r, nth = nth}
    end
  end
  return out
end

local function said_substitutions(count: integer, lines: integer)
  paw.notify(
    string.format("%d substitution%s on %d line%s", count, count == 1 and "" or "s", lines, lines == 1 and "" or "s")
  )
end

local function sort_lines(t: Text, a: integer, b: integer, flags: string)
  local list: {Line} = {}
  for r = a, b do
    list[#list + 1] = t:row(r)
  end
  local numeric, fold, reverse = flags:find("n"), flags:find("i"), flags:find("!")
  local pat = flags:match("/(.-)/")
  -- A line's key: a number with `n`, else its text.
  local function key(l: Line): string | number
    local text = l.text
    if pat then
      local _, e = text:find(lua_pattern(pat) or "")
      text = e and text:sub(e + 1) or text
    end
    if numeric then
      return tonumber(text:match("%-?%d+%.?%d*")) or -math.huge
    end
    return fold and text:lower() or text
  end
  for i, l in ipairs(list) do
    l.order = i
  end
  table.sort(
    list,
    function(x: Line, y: Line): boolean
      local kx, ky = key(x), key(y)
      if kx ~= ky then
        if kx is number and ky is number then
          if reverse then
            return kx > ky
          end
          return kx < ky
        end
        if reverse then
          return tostring(kx) > tostring(ky)
        end
        return tostring(kx) < tostring(ky)
      end
      return x.order < y.order
    end
  )
  for _, l in ipairs(list) do
    l.order = nil
  end
  t:insert_lines(a, list)
  t:delete_lines(a + #list, b + #list)
end

--- What a command of the buffer's own gets: the window, the buffer, its
--- text and cursor, the lines `a` to `b`, the bang, what follows the
--- name, and whether a range was typed.
local record ExLine
  win: Window
  buf: TextBuffer
  t: Text
  s: Cursor
  a: integer
  b: integer
  bang: boolean
  args: string
  ranged: boolean
end

--- A command of the buffer's own: false leaves the line to the command
--- of that name.
local type ExFn = function(c: ExLine): boolean

local ex: {string: ExFn} = {}

--- Run a line typed after `:` in a text buffer. Returns true when it was
--- the buffer's to run.
function M.exec(line: string): boolean
  local win, buf, t, s = here()
  if not win then
    return false
  end
  line = line:gsub("^[%s:]+", ""):gsub("%s+$", "")
  local a, b, rest, ranged = range(line, t, s)
  local name, bang, args = rest:match("^(%a*)(!?)%s*(.-)$")
  if not name then
    return false
  end
  if name == "" and bang == "" and args == "" and ranged then
    s.row = math.tointeger(util.clamp(b, 1, t:count()))
    s.col = first_nonblank(t, s.row)
    return true
  end
  local fn = ex[name]
  if not fn then
    return false
  end
  local default_all = name == "sort" or name == "g" or name == "global" or name == "v" or name == "vglobal"
  if not ranged then
    if default_all then
      a, b = 1, t:count()
    else
      a, b = s.row, s.row
    end
  end
  a, b = math.tointeger(util.clamp(a, 1, t:count())), math.tointeger(util.clamp(b, 1, t:count()))
  -- A command may leave the line to the command of that name (false).
  return fn(
    {win = win, buf = buf, t = t, s = s, a = a, b = b, bang = bang == "!", args = args, ranged = ranged}
  ) ~= false
end

local function edit_lines(fn: function(c: ExLine): string): ExFn
  return function(c: ExLine): boolean
    if not global_marks then
      c.t:begin(c.s.row, c.s.col)
    end
    local err = fn(c)
    if not global_marks then
      c.t:finish()
    end
    clamp(c.t, c.s)
    changed(c.buf)
    if err then
      paw.notify(err, "warn")
    end
  end
end

--- Ask for each match of `list` in turn, as Vim's `:s` with the flag `c`:
--- `y` replaces it, `n` leaves it, `a` replaces it and the rest, `l`
--- replaces it and stops, `q`, `Esc` or another key stops. Then the
--- matches chosen are replaced as one change.
local function confirm_matches(c: ExLine, list: {Match}, pat: string, rep: string, all: boolean)
  local chosen: {string: boolean} = {}
  local function finish()
    c.t:begin(c.s.row, c.s.col)
    local count, lines = replace_matches(c.t, c.a, c.b, pat, rep, all, chosen)
    c.t:finish()
    clamp(c.t, c.s)
    changed(c.buf)
    said_substitutions(count, lines)
  end
  local function ask(i: integer)
    local m = list[i]
    if not m then
      return finish()
    end
    c.s.row = m.row
    ui().ask(
      string.format("replace match %d of %d, on line %d?", i, #list, m.row),
      {
        {key = "y", does = "yes"},
        {key = "n", does = "no"},
        {key = "a", does = "all"},
        {key = "l", does = "this, then stop"},
        {key = "q", does = "stop"},
      },
      function(key: string)
        key = key and key:lower()
        local id = m.row .. ":" .. m.nth
        if key == "y" then
          chosen[id] = true
          ask(i + 1)
        elseif key == "n" then
          ask(i + 1)
        elseif key == "a" then
          for j = i, #list do
            chosen[list[j].row .. ":" .. list[j].nth] = true
          end
          finish()
        elseif key == "l" then
          chosen[id] = true
          finish()
        else
          finish()
        end
      end
    )
  end
  ask(1)
end

ex.s = function(c: ExLine): boolean
  local pat, rep, flags, err = substitute_parts(c.args)
  if not pat then
    paw.notify(err, "warn")
    return true
  end
  local all = flags:find("g") ~= nil
  if flags:find("c") then
    local list = matches(c.t, c.a, c.b, pat, all)
    if #list == 0 then
      paw.notify("pattern not found", "warn")
      return true
    end
    confirm_matches(c, list, pat, rep, all)
    return true
  end
  return edit_lines(
    function(): string
      local count, lines = replace_matches(c.t, c.a, c.b, pat, rep, all)
      if count == 0 then
        return "pattern not found"
      end
      said_substitutions(count, lines)
    end
  )(c)
end
ex.substitute = ex.s
ex.sort = edit_lines(function(c: ExLine): string sort_lines(c.t, c.a, c.b, (c.bang and "!" or "") .. c.args) end)
ex.sor = ex.sort
--- The lines `a` to `b` of a buffer, for a register.
local function rows_of(t: Text, a: integer, b: integer, buf: TextBuffer): Register
  local lines: {Line} = {}
  for r = a, b do
    lines[#lines + 1] = t:row(r)
  end
  return {kind = "lines", lines = lines, source = buf.name}
end
ex.d = edit_lines(
  function(c: ExLine): string
    keymap.setreg(rows_of(c.t, c.a, c.b, c.buf), c.args:match("^%S"))
    c.t:delete_lines(c.a, c.b)
    c.s.row = c.a
  end
)
ex.delete = ex.d
ex.y = function(c: ExLine): boolean keymap.setreg(rows_of(c.t, c.a, c.b, c.buf), c.args:match("^%S"), true) end
ex.yank = ex.y
ex.m = edit_lines(
  function(c: ExLine): string
    local to = c.args:match("^%s*(%S+)")
    local dest: integer
    if to == "0" then
      dest = 0
    elseif to then
      dest = address(to, c.t, c.s)
    end
    if not dest then
      return "usage: m <line>: `:m 0` to the top, `:m $` to the end"
    end
    if dest >= c.a and dest < c.b then
      return "lines do not move into themselves"
    end
    local lines = c.t:delete_lines(c.a, c.b)
    if dest > c.b then
      dest = dest - #lines
    end
    c.t:insert_lines(dest + 1, lines)
    c.s.row = dest + #lines
  end
)
ex.move = ex.m
ex.normal = function(c: ExLine): boolean
  for r = c.a, c.b do
    c.s.row, c.s.col = r, 0
    keymap.normal(c.args)
    if ins then
      insert_finish()
    end
  end
end
ex.norm = ex.normal

--- The lines from `a` to `b` that match the Lua pattern `pat`, or with
--- `invert` that do not.
local function matching_rows(t: Text, a: integer, b: integer, pat: string, invert: boolean): {integer}
  local rows: {integer} = {}
  for r = a, b do
    if (t:line(r):find(pat) ~= nil) ~= invert then
      rows[#rows + 1] = r
    end
  end
  return rows
end

--- Put the lines `rows` of the buffer in the quickfix list, and the cursor on the first.
local function list_rows(c: ExLine, rows: {integer}, title: string)
  local entries: {paw.qf.Item} = {}
  for i, r in ipairs(rows) do
    entries[i] = {location = {uri = c.buf.name, selector = {line = r, col = 1}}, text = c.t:line(r), source = "g"}
  end
  paw.qf.set(entries, {title = title, source = "g"})
  c.s.row, c.s.col = rows[1], first_nonblank(c.t, rows[1])
end

--- `:g/pattern/command` in a text buffer, as in Vim: the command runs on
--- each line that matches, from the first down, in one change that one
--- `u` takes back. A line that an earlier run removed is left out. With no
--- command, the lines go to the quickfix list. `:g!` and `:v` take the lines
--- that do not match.
local function global(invert: boolean): ExFn
  return function(c: ExLine): boolean
    if global_marks then
      paw.notify(":g cannot run inside :g", "warn")
      return
    end
    local inverted = invert or c.bang
    local sep = c.args:sub(1, 1)
    local pattern, command = c.args:sub(2):match("^(.-)" .. sep:gsub("%p", "%%%0") .. "(.*)$")
    if sep == "" or sep:match("[%w%s]") or not pattern or pattern == "" then
      paw.notify("usage: g/pattern/command: `:g/Pad/d`, `:g/Pad/s/-6/-9/`; alone, `:g/Pad/` lists the lines", "warn")
      return
    end
    local pat, why = lua_pattern(pattern)
    if not pat then
      paw.notify(why, "warn")
      return
    end
    local rows = matching_rows(c.t, c.a, c.b, pat, inverted)
    if #rows == 0 then
      paw.notify("no line " .. (inverted and "without" or "with") .. " /" .. pattern .. "/", "warn")
      return
    end
    local title = (inverted and ":v/" or ":g/") .. pattern .. "/"
    if not command:match("%S") then
      list_rows(c, rows, title)
      paw.notify(string.format("%d line%s with /%s/: `]q` goes to the next", #rows, #rows == 1 and "" or "s", pattern))
      return
    end
    c.t:begin(c.s.row, c.s.col)
    global_marks = rows
    local ok, err = pcall(
      function()
        for k = 1, #rows do
          if rows[k] > 0 then
            M.exec(tostring(rows[k]) .. command)
          end
        end
      end
    ) as (boolean, string)
    global_marks = nil
    c.t:finish()
    clamp(c.t, c.s)
    changed(c.buf)
    if not ok then
      paw.notify(tostring(err), "warn")
      return
    end
    paw.notify(string.format("%s%s on %d line%s", title, command, #rows, #rows == 1 and "" or "s"))
  end
end
ex.g = global(false)
ex.global = ex.g
ex.v = global(true)
ex.vglobal = ex.v
--- `:w file` in an empty buffer of `:enew`: its lines go into the file.
--- A file that is there already is replaced only by `:w!`, as Vim's E13.
local function write_text(c: ExLine): boolean
  local path = paw.files.path(c.args)
  if not c.bang and api.fs_exists(path) then
    paw.notify(c.args .. " exists: :w! replaces it", "warn")
    return true
  end
  local lines: {string} = {}
  for i = 1, c.t:count() do
    lines[i] = c.t:line(i)
  end
  local ok, why = util.write_file(path, table.concat(lines, "\n") .. "\n")
  if not ok then
    paw.notify("cannot write " .. path .. ": " .. tostring(why), "error")
    return true
  end
  paw.notify(string.format("wrote %s: %d line%s", path, #lines, #lines == 1 and "" or "s"))
  return true
end

-- `:w file`, `:e name` and the like are the commands', not the buffer's.
ex.w = function(c: ExLine): boolean
  if c.args ~= "" and not c.ranged and c.buf.state.kind.name == "new" then
    return write_text(c)
  end
  if c.args ~= "" or c.ranged then
    return false
  end
  if c.buf.state.kind.scratch then
    paw.notify(c.buf.state.kind.scratch, "warn")
    return
  end
  M.write(c.buf, c.bang)
end
ex.write = ex.w
ex.e = function(c: ExLine): boolean
  if c.args ~= "" then
    return false
  end
  if c.bang or not c.t:modified() then
    M.reload(c.buf)
    paw.notify(c.buf.name .. " read again")
    return
  end
  paw.notify("the buffer has changes: `:e!` throws them away and reads it again, `:w` applies them", "warn")
end
ex.edit = ex.e
ex.wq = function(c: ExLine): boolean
  if c.buf.state.kind.scratch then
    return ex.w(c)
  end
  if not c.t:modified() then
    return false
  end
  paw.notify("the buffer has changes: `:w` applies them first", "warn")
end
ex.x = ex.wq
ex.q = function(c: ExLine): boolean
  if c.bang then
    M.reload(c.buf)
  end
  -- A scratch kind's changes are never written: they go with the window.
  if c.buf.state.kind.scratch or not c.t:modified() then
    return false
  end
  paw.notify("the buffer has changes: `:w` applies them, `:q!` closes the window without", "warn")
end
ex.quit = ex.q
ex.close = ex.q

-- Writing --------------------------------------------------------------------------------

--- The lanes and clips that `steps` delete: a dry run applies them and
--- puts the project back. A step that fails ends the run with what came
--- before it.
local function losses_of(steps: {contracts.PlanStep}): {string}
  local plan_state: contracts.PlanState = {made = {}, undo = {}}
  api.dry_run_begin()
  pcall(
    function()
      for _, s in ipairs(steps) do
        if s.run then
          s.run(plan_state)
        end
      end
    end
  )
  return api.dry_run_end().losses
end

--- The plan a buffer's changes make: `{ text, run }` steps and the note
--- of the kind, or nil and why (and the line that does not read).
function M.plan(buf: TextBuffer): {contracts.PlanStep}, string, contracts.TextError
  M.sync(buf)
  local st = buf.state
  local ch = M.changes(buf)
  if #ch.errors > 0 then
    local e = ch.errors[1]
    return nil, string.format("line %d does not read: %s  (%s)", e.row, e.error, clip(e.text, 40)), e
  end
  local steps: {contracts.PlanStep}
  local err: string
  local ok, failed = pcall(function() steps, err = st.kind.plan(ch, ctx_of(buf)) end) as (boolean, string)
  if not ok then
    return nil, messages.reason(failed)
  end
  if not steps then
    return nil, err
  end
  if st.kind.dry_run then
    for _, loss in ipairs(losses_of(steps)) do
      steps[#steps + 1] = {text = loss, loss = true}
    end
  end
  return steps, err
end

--- The name of a buffer as the screen shows it: a folder under the home
--- folder shows as `paw://files~/music`, not by its whole path.
local function shown_name(buf: TextBuffer): string
  local scheme, path = buf.name:match("^(paw://%a+)(/.*)$")
  if scheme then
    return scheme .. util.tilde(path)
  end
  return buf.name
end

--- Apply steps as one undo step, then read the buffer again.
--- A step that fails takes back what the steps before it did, and the
--- buffer keeps its changes.
function M.apply(buf: TextBuffer, steps: {contracts.PlanStep}): boolean, string
  api.undo_label("Write " .. shown_name(buf))
  local before = project_edits("edits")
  -- A step that changes something outside the project (a file) notes how
  -- to take it back in `state.undo`.
  local plan_state: contracts.PlanState = {made = {}, undo = {}}
  for _, s in ipairs(steps) do
    if s.run then
      local ok, err = pcall(s.run, plan_state) as (boolean, string)
      if not ok then
        for i = #plan_state.undo, 1, -1 do
          pcall(plan_state.undo[i])
        end
        if project_edits("edits") ~= before then
          api.undo_checkpoint()
          paw.undo()
        end
        buf.state.seen = project_edits("edits")
        return false, string.format("%s failed, and nothing was changed: %s", s.text, messages.reason(err))
      end
    end
  end
  M.reload(buf)
  return true
end

--- The plan shown before writing, as oil.nvim shows it: a float that takes
--- one key by the rule of `paw.ui.plan_key`.
local record Confirm is contracts.View
  scroll: integer
  steps: {contracts.PlanStep}
  shown: {contracts.PlanStep}
  buf: TextBuffer
  loose: boolean
end
local confirm: Confirm = {modal = true, focusable = true, window = false, scroll = 0, steps = {}}
paw.seats.fields(
  "textbuf.plan",
  confirm as {string: Data},
  {"scroll", "steps", "shown", "buf", "loose"},
  {scroll = 0, steps = {}, shown = {}} as {string: Data}
)

local FOOTER = "y or <CR>: apply, as one undo step · n or <Esc>: back · another key closes it"
local verbs: {string: string} = {delete = "Error", remove = "Error", add = "Info", copy = "Info", new = "Info"}

function confirm:render(canvas: Buf, _: contracts.RenderContext)
  local lines = self.shown or {}
  local h = canvas.height - 1
  self.scroll = math.tointeger(util.clamp(self.scroll, 0, math.max(0, #lines - h)))
  for row = 0, h - 1 do
    local s = lines[row + 1 + self.scroll]
    if s and s.loss then
      canvas:text(1, row, util.fit(s.text, canvas.width - 2), s.quiet and "Normal" or "Error")
    elseif s then
      local verb = s.text:match("^(%a+)")
      canvas:text(1, row, util.fit(s.text, canvas.width - 2), verbs[verb or ""] or "Normal")
    end
  end
  canvas:fill(0, canvas.height - 1, canvas.width, 1, " ", "FloatFooter")
  canvas:text(1, canvas.height - 1, FOOTER, "FloatFooter")
end

--- Close the plan; from a graphical frontend's window, back to the buffer's.
local function close_plan()
  local to_window = confirm.loose
  confirm.loose = nil
  ui().close()
  if to_window and paw.canvas.open_views.textbuf then
    ui().focus("textbuf")
  end
end

function confirm:on_key(key: string): boolean
  ui().plan_key(
    key,
    {
      what = "write " .. (self.buf and shown_name(self.buf) or "the buffer"),
      apply = function()
        local buf, steps, n = self.buf, self.steps, 0
        for _, s in ipairs(self.shown) do
          n = n + (s.loss and 0 or 1)
        end
        close_plan()
        self.steps, self.shown, self.buf = {}, {}, nil
        if not (buf and layout.buffers[buf.id]) then
          return
        end
        local ok, err = M.apply(buf, steps)
        if ok then
          paw.notify(string.format("%s written: %d change%s, one undo step", shown_name(buf), n, n == 1 and "" or "s"))
        else
          paw.notify(err, "error")
        end
      end,
      back = function() self.steps, self.shown, self.buf = {}, {}, nil; close_plan() end,
      scroll = function(rows: integer) self.scroll = self.scroll + rows end,
    }
  )
  return true
end

ui().view("textbuf.plan", confirm)

--- `:w` in a text buffer: the plan, to confirm. With `force`, also when the
--- project changed after paw read the buffer.
function M.write(buf: TextBuffer, force: boolean)
  local st = buf.state
  M.sync(buf)
  if not st.text:modified() then
    -- Nothing to apply: `:w` saves the project, as it does anywhere else.
    commands.run("write", {})
    return
  end
  if st.conflict and not force then
    return paw.notify(
      buf.name
        .. " changed in the project since it was read: `:e!` reads it again (your changes go), `:w!` applies them over it",
      "warn"
    )
  end
  local steps, err, e = M.plan(buf)
  local direct = st.kind.direct
  if not steps then
    if e then
      local win = M.current()
      if win then
        state(win).row, state(win).col = e.row, 0
      end
    end
    return paw.notify(err, "error")
  end
  -- Steps marked `quiet` are applied but not listed: they carry out what
  -- the listed ones say.
  local shown: {contracts.PlanStep} = {}
  local losses: {contracts.PlanStep} = {}
  for _, s in ipairs(steps) do
    if s.loss then
      losses[#losses + 1] = {text = "  " .. s.text, loss = true}
    elseif not s.quiet then
      shown[#shown + 1] = s
    end
  end
  local changes = #shown
  if #losses > 0 and changes > 0 then
    shown[#shown + 1] = {text = "This also deletes:", loss = true, quiet = true}
    for _, s in ipairs(losses) do
      shown[#shown + 1] = s
    end
  end
  if changes == 0 then
    M.reload(buf)
    return paw.notify(direct and err or "nothing to change: " .. buf.name .. " read again")
  end
  if direct and #losses == 0 then
    local ok, failed = M.apply(buf, steps)
    local said: {string} = {}
    for _, s in ipairs(shown) do
      said[#said + 1] = s.text
    end
    return paw.notify(ok and table.concat(said, "; ") or failed, not ok and "error" or nil)
  end
  confirm.steps, confirm.shown, confirm.buf, confirm.scroll = steps, shown, buf, 0
  local w = width(FOOTER) + 4
  for _, s in ipairs(shown) do
    w = math.max(w, width(s.text) + 4)
  end
  local win = M.current()
  ui().open(
    "textbuf.plan",
    {
      title = "Write " .. shown_name(buf) .. ": " .. changes .. " change" .. (changes == 1 and "" or "s"),
      width = math.min(w, 110),
      height = math.min(#shown + 3, 30),
    }
  )
  -- Typed in a graphical frontend's window, the plan opens in one too.
  if win and win == loose and paw.canvas.open_views.textbuf then
    confirm.loose = true
    paw.canvas.open_view("textbuf.plan")
  end
end

-- Drawing -----------------------------------------------------------------------------------

local GUTTER = 5

--- The columns left of the text: the line numbers and signs, if the kind has them.
local function gutter(buf: TextBuffer): integer
  return buf.state.kind and buf.state.kind.gutter == false and 0 or GUTTER
end

--- What a line is, for the gutter: its place when read, `+` new or a
--- copy, `~` changed, `!` not readable, and what is wrong with it.
local record Sign
  sign: string
  number: string
  style: string
  error: string
end

local record SignCache
  tick: integer
  signs: {Sign}
end
local sign_cache: {Text: SignCache} = setmetatable({}, {__mode = "k"} as metatable<{Text: SignCache}>)

--- The signs of the rows of a text. They are made again only when the
--- text changed (its `tick`), so a key that only moves the cursor reads no
--- line. An insert is one change until it ends, so while one is open they
--- are made each time.
local function signs(buf: TextBuffer): {Sign}
  local st = buf.state
  local tick = api.textbuf_state(st.text.buffer).tick
  local cached = sign_cache[st.text]
  if cached and cached.tick == tick and not (ins and ins.buf == buf.id) then
    return cached.signs
  end
  local out: {Sign} = {}
  local seen: {Id: boolean} = {}
  local lines, as_read = st.text.lines, st.text.base
  for row, line in ipairs(lines) do
    local blank = line.text:match("^%s*$") ~= nil
    local fields: Fields
    local err: string
    if not blank then
      fields, err = parse(buf, line.text)
    end
    local sign, number, style = " ", "", "Dim"
    if line.id ~= nil and st.order[line.id] and not seen[line.id] then
      seen[line.id] = true
      number = tostring(st.order[line.id])
      local base = as_read[st.order[line.id]]
      if base and base.text ~= line.text then
        sign, style = "~", "Warn"
      end
    elseif not blank then
      sign, style = "+", "Info"
      if line.id ~= nil and st.order[line.id] then
        number = tostring(st.order[line.id])
      end
    end
    if not blank and not fields then
      sign, style = "!", "Error"
    end
    out[row] = {
      sign = sign, number = number, style = style, error = not blank and not fields and (err or "does not read") or nil
    }
  end
  sign_cache[st.text] = {tick = tick, signs = out}
  return out
end

--- Styles for the parts of a line: keywords dim, the first cell bright.
local function paint_line(
  canvas: Buf, x: integer, y: integer, text: string, kind: contracts.TextKind<contracts.TextItem, Fields>, maxw: integer
)
  canvas:text(x, y, clip(text, maxw), "Normal")
  local kw = kind.keywords or {}
  for i, cell in ipairs(M.cells(text)) do
    if cell.col < maxw then
      local word = cell.text:match("^(%S+)")
      local style = kind.style and kind.style(cell.text, i)
      if style then
        canvas:text(x + cell.col, y, clip(cell.text, maxw - cell.col), style)
      elseif i == 1 then
        canvas:text(x + cell.col, y, clip(cell.text, maxw - cell.col), kind.first_style or "PartName")
      elseif word and kw[word] then
        canvas:text(x + cell.col, y, clip(word, maxw - cell.col), "Dim")
      end
    end
  end
end

--- The words of a completion along the row `y`, the one in the line in the
--- colours of a selection. The row starts at that word when they are too many.
local function draw_words(canvas: Buf, y: integer, completion: Completion)
  local function room(from: integer): integer
    local used = 1
    for i = from, completion.at do
      used = used + width(completion.words[i]) + 2
    end
    return used
  end
  local first = 1
  while first < completion.at and room(first) > canvas.width do
    first = first + 1
  end
  local x = 1
  for i = first, #completion.words do
    if x < canvas.width then
      local style = i == completion.at and "Visual" or "Dim"
      canvas:text(x, y, clip(completion.words[i], canvas.width - x), style)
    end
    x = x + width(completion.words[i]) + 2
  end
end

local function render(win: Window, canvas: Buf, ctx?: contracts.RenderContext)
  local buf = ctx.buf as TextBuffer
  local st = buf and buf.state
  if not (st and st.text) then
    ui().titlebar(canvas, {name = buf and shown_name(buf) or "text", focused = ctx.focused})
    canvas:text(2, 2, "nothing to show", "Empty")
    return
  end
  M.sync(buf)
  state(win)
  local t, s = st.text, api.textbuf_cursor(win.id) as Cursor
  clamp(t, s, ins and ins.win == win.id)
  local modified = t:modified()
  local count = t:count()
  local title = st.kind.title and st.kind.title(ctx_of(buf)) or buf.name
  local right = (modified and "[+] " or "") .. count .. " line" .. (count == 1 and "" or "s")
  if st.conflict then
    right = "changed elsewhere · " .. right
  end
  ui().titlebar(
    canvas, {name = shown_name(buf), context = title ~= buf.name and title or nil, focused = ctx.focused, right = right}
  )
  local W, H = canvas.width, canvas.height
  local rows = H - 2
  if rows < 1 then
    api.textbuf_cursor_set(win.id, s as types.TextCursor)
    return
  end
  s.height = rows
  if s.row < s.top then
    s.top = s.row
  elseif s.row >= s.top + rows then
    s.top = s.row - rows + 1
  end
  s.top = math.max(1, s.top)
  api.textbuf_cursor_set(win.id, s as types.TextCursor)
  local gs: {Sign} = st.text.readonly and {} or signs(buf)
  local G = gutter(buf)
  local tw = W - G
  local mode = ctx.focused and keymap.mode or "n"
  local sel = ctx.focused and selection.extent()
  local sp = sel and sel.view == "textbuf" and span(sel, t)
  canvas:fill(0, 1, W, rows, " ", "Normal")
  for i = 0, rows - 1 do
    local row = s.top + i
    local y = 1 + i
    if row > count then
      canvas:text(0, y, "~", "Faint")
    else
      local g = gs[row]
      if g and G > 0 then
        canvas:text(0, y, string.format("%3s", g.number), "PartIndex")
        canvas:text(3, y, g.sign, g.style)
      end
      local text = t:line(row)
      if st.kind.paint then
        st.kind.paint(canvas, G, y, text, st.kind, tw, row, buf as LayoutBuffer)
      else
        paint_line(canvas, G, y, text, st.kind, tw)
      end
      if sp and row >= sp.r0 and row <= sp.r1 then
        local a, b: integer, integer
        if sp.kind == "line" then
          a, b = 0, math.max(1, width(text))
        elseif sp.kind == "block" then
          a, b = sp.c0, sp.c1
        else
          a = row == sp.r0 and sp.c0 or 0
          b = row == sp.r1 and sp.c1 or width(text) + 1
        end
        a, b = math.max(0, a), math.min(tw, b)
        if b > a then
          canvas:fill(G + a, y, b - a, 1, nil, "Visual")
        end
      end
      if row == s.row and ctx.focused then
        local cx = s.col
        if cx < tw then
          local ch = char_at(text, cx) or " "
          canvas:text(G + cx, y, ch, mode == "i" and "InsertCursor" or (mode == "x" and "CursorVisual" or "Cursor"))
        end
      end
    end
  end
  -- The line along the bottom: what is wrong with the line under the
  -- cursor, else what to do.
  local g = gs[s.row]
  canvas:fill(0, H - 1, W, 1, " ", "Ruler")
  local text, style: string, string
  if st.error then
    text, style = st.error, "Error"
  elseif mode == "i" and ins and ins.win == win.id and ins.completion then
    return draw_words(canvas, H - 1, ins.completion)
  elseif g and g.error then
    text, style = "line " .. s.row .. ": " .. g.error, "Error"
  elseif st.conflict then
    text, style =
      "the project changed since this was read: `:e!` reads it again, `:w!` applies your changes over it", "Warn"
  elseif mode == "i" and ins and ins.win == win.id and ins.completion then
    return draw_words(canvas, H - 1, ins.completion)
  elseif mode == "i" then
    local tab = st.kind.complete and "<Tab> completes" or "fields are two spaces apart"
    text, style = "<Esc> leaves insert mode · " .. tab, "Dim"
  elseif modified and not st.kind.scratch then
    local writes = st.kind.direct and "`:w` applies the changes" or "`:w` shows what will change and applies it"
    text, style = writes .. " · `:e!` throws the changes away · `u` undoes", "Dim"
  else
    text, style =
      st.kind.hint or "edit the lines and `:w` · `dd` deletes, `yyp` copies, `cw` renames, <C-a> adds 1", "Dim"
  end
  canvas:text(1, H - 1, util.fit(text, W - 2), style)
end

-- The buffer type ------------------------------------------------------------------------------

--- The buffer type of text buffers.
local record Def is contracts.Buftype
end

local def: Def = layout.buftype(
  "textbuf",
  {
    claims = function(name: string): boolean return kind_of(name) ~= nil end,
    bufname = function(target: string): string return target end,
    title = function(lbuf: LayoutBuffer): string
      local buf = lbuf as TextBuffer
      local st = buf.state
      if st and st.kind and st.kind.title then
        local text: string
        local ok = pcall(function() text = st.kind.title(ctx_of(buf)) end)
        if ok and text then
          return text
        end
      end
      return buf.target
    end,
    create = function(target: string, lbuf: LayoutBuffer): {string: string | number | boolean}, string
      local buf = lbuf as TextBuffer
      local kind, args = kind_of(target)
      if not kind then
        return nil, "no kind of text buffer takes " .. (target and "`" .. target .. "`" or "a buffer with no name")
      end
      local readonly = kind.readonly as string | boolean
      local frozen_by = readonly and (readonly is string and readonly or "this buffer cannot be changed") or nil
      local text = M.text(buf.id, buf.name, {}, frozen_by)
      local st: State = {kind = kind, args = args, text = text, fields = {}, order = {}, parsed = {}}
      buf.state = st
      M.reload(buf)
      return st as {string: string | number | boolean}
    end,
    render = render,
    is_list = function(win: Window): boolean
      local buf = layout.buf_of(win) as TextBuffer
      local kind = buf and buf.state and buf.state.kind
      return kind ~= nil and (kind.readonly ~= nil or kind.scratch ~= nil)
    end,
    delete = function(buf: LayoutBuffer) api.textbuf_close(buf.id) end,
    window = function(): Window return loose end,
  } as Def
)
local view = ui().views:get("textbuf")
view.title = "Text"

-- What a kind adds: its keys first, then `K` and its part of the status line.
local function kind_here(): contracts.TextKind<contracts.TextItem, Fields>, TextBuffer
  local _, buf = here()
  local kind = buf and buf.state.kind
  return kind, buf
end

view.subscope = function(_: contracts.View): string
  local kind = kind_here()
  return kind and "textbuf." .. kind.name
end

view.describe = function(_: contracts.View): contracts.Description
  local kind, buf = kind_here()
  if kind and kind.describe then
    return kind.describe(ctx_of(buf))
  end
end

view.status = function(_: contracts.View, line?: contracts.StatusContext): string | {contracts.Piece}
  local kind, buf = kind_here()
  if kind and kind.status then
    return kind.status(ctx_of(buf), line)
  end
end

local grid: contracts.Grid = {
  get = function(): number, number
    local win, _, t, s = here()
    if not win then
      return 0, 0
    end
    -- A motion after an operator may end past the last character.
    clamp(t, s, true)
    return s.row, s.row * BIG + s.col
  end,
  set = function(row: number, col: number)
    local win, _, t, s = here()
    if not win then
      return
    end
    s.row = math.tointeger(util.clamp(math.floor(row), 1, t:count()))
    s.col = math.floor(col % BIG)
    clamp(t, s)
    s.want = s.col
  end,
  step = function(): number return 1 end,
  -- A place for marks and jumps names its buffer too, so that `Ctrl-o`
  -- goes back across buffers, as Vim's jump list does.
  mark = function(): contracts.GridMark
    local win, buf, _, s = here()
    if not win then
      return {0, 0}
    end
    return {s.row, s.row * BIG + s.col, buf.name}
  end,
}
grid.jump = function(pos: contracts.GridMark)
  local win, buf = here()
  if not win then
    return
  end
  local name = pos[3]
  if name is string and name ~= buf.name and kind_of(name) then
    layout.show_in(win, "textbuf", layout.buf_create("textbuf", name).id)
  end
  grid.set(pos[1] as number, pos[2] as number)
end
grid.search = function(text: string): {contracts.GridHit}
  local _, _, t = here()
  local out: {contracts.GridHit} = {}
  if not t then
    return out
  end
  for r = 1, t:count() do
    local found = util.find_name(text, t:line(r))
    if found then
      out[#out + 1] = {row = r, col = r * BIG + width(t:line(r):sub(1, found - 1))}
    end
  end
  return out
end
view.grid = grid

def.on_mouse = function(win: Window, e: contracts.MouseEvent): boolean
  local buf = layout.buf_of(win) as TextBuffer
  if not (buf and buf.state.text) then
    return
  end
  local t, s = buf.state.text, state(win)
  local step_ = paw.mouse.wheel(e)
  if step_ then
    s.top = math.max(1, s.top + step_ * 3)
    s.row = math.tointeger(util.clamp(s.row, s.top, s.top + (s.height or 10) - 1))
    clamp(t, s)
    return
  end
  if e.kind ~= "down" or e.button ~= "left" then
    return
  end
  if layout.current() ~= win and win ~= loose then
    layout.enter(win)
  end
  local row = s.top + math.floor(e.y) - 1
  if e.y >= 1 and row <= t:count() then
    s.row, s.col = row, math.max(0, math.floor(e.x) - gutter(buf))
    clamp(t, s)
    s.want = s.col
    -- A double click opens what the line stands for, as Enter does.
    if e.double and buf.state.kind.open then
      buf.state.kind.open(ctx_of(buf), t:row(s.row) as contracts.TextLine<Fields>, t:line(s.row))
    end
  end
end

-- Opening ---------------------------------------------------------------------------------

--- Show a text buffer: in this window (`opts.here`), split below (beside
--- with `opts.vertical`), or in a graphical frontend's window of its own
--- (`opts.window`). With `opts.at`, the cursor goes to the line of that item. Returns the window.
function M.open(name: string, opts?: OpenOptions): Window, string
  opts = opts or {}
  if not kind_of(name) then
    return nil, "no text buffer `" .. tostring(name) .. "`"
  end
  local buf = layout.buf_create("textbuf", name)
  local win: Window
  if opts.window then
    loose = layout.leaf("textbuf", {buf = buf.id})
    win = loose
    paw.canvas.open_view("textbuf", {title = buf.name})
  elseif opts.here then
    win = layout.show_in(layout.current(), "textbuf", buf.id)
  else
    for _, w in ipairs(layout.windows()) do
      if w.view == "textbuf" and w.buf == buf.id then
        win = w
      end
    end
    if win then
      layout.enter(win)
    else
      win = layout.split({view = "textbuf", buf = buf.id, vertical = opts.vertical})
      if not win then
        win = layout.show_in(layout.current(), "textbuf", buf.id)
      end
    end
  end
  if opts.at ~= nil then
    M.sync(buf as TextBuffer)
    local text = (buf as TextBuffer).state.text
    for row, line in ipairs(text and text.lines or {}) do
      if line.id == opts.at then
        local s = state(win)
        s.row, s.col = row, 0
      end
    end
  end
  api.ui_redraw()
  return win
end

--- The buffer shown in the keyboard's window, if it is a text buffer.
M.buf = current_buf

--- The lines of the text buffer of `name` as they are now, with the
--- changes that are not written: nil when no buffer has the name.
function M.lines(name: string): {string}
  for _, buf in pairs(layout.buffers) do
    if buf.type == "textbuf" and buf.target == name then
      local text = (buf as TextBuffer).state.text
      local out: {string} = {}
      for i, line in ipairs(text and text.lines or {}) do
        out[i] = line.text
      end
      return out
    end
  end
end

-- Keys -----------------------------------------------------------------------------------------

local map = keymap.set
local nx: {KeymapModule.Mode} = {"n", "x"}
local function tmap(lhs: string, rhs: contracts.KeyFn, desc: string, opts?: MapOptions)
  local o: MapOptions = opts and util.merge(opts as {string: Data}, {}) as MapOptions or {}
  o.view, o.desc = "textbuf", desc
  map(lhs, rhs, o)
end
--- A motion, with `action` the name of the motion of the kernel.
local function motion(action?: string): MapOptions
  return {motion = true, action = action}
end
local function linewise(action?: string): MapOptions
  return {motion = true, linewise = true, action = action}
end
--- A motion that takes the character it lands on after an operator.
local function inclusive(action?: string): MapOptions
  return {motion = true, inclusive = true, action = action}
end
local function with_count(fn: function(n: integer, ctx: KeyContext)): contracts.KeyFn
  return function(ctx?: KeyContext) fn(ctx.count or 1, ctx) end
end

tmap("h", motions.left, "Left", motion("text.left"))
tmap("<Left>", motions.left, "Left", motion("text.left"))
tmap("l", motions.right, "Right", motion("text.right"))
tmap("<Right>", motions.right, "Right", motion("text.right"))
tmap("j", motions.down, "Down a line", linewise("text.down"))
tmap("<Down>", motions.down, "Down a line", linewise("text.down"))
tmap("k", motions.up, "Up a line", linewise("text.up"))
tmap("<Up>", motions.up, "Up a line", linewise("text.up"))
tmap("gg", motions.first, "First line, or line N", {motion = true, linewise = true, jump = true})
tmap("G", motions.last, "Last line, or line N", {motion = true, linewise = true, jump = true})
tmap("0", motions.home, "Start of the line", motion("text.home"))
tmap("<Home>", motions.home, "Start of the line", motion("text.home"))
tmap("^", motions.nonblank, "First character of the line", motion("text.nonblank"))
tmap("$", motions.line_end, "End of the line", inclusive("text.line_end"))
tmap("<End>", motions.line_end, "End of the line", inclusive("text.line_end"))
tmap("w", motions.w, "Next word", motion("text.word_next"))
tmap("W", motions.W, "Next WORD", motion("text.big_word_next"))
tmap("b", motions.b, "Previous word", motion("text.word_back"))
tmap("B", motions.B, "Previous WORD", motion("text.big_word_back"))
tmap("e", motions.e, "End of the word", inclusive("text.word_end"))
tmap("E", motions.E, "End of the WORD", inclusive("text.big_word_end"))
tmap("f", motions.f, "To the next character typed", {motion = true, char = true, inclusive = true})
tmap("F", motions.F, "To the previous character typed", {motion = true, char = true})
tmap("t", motions.t, "Till the next character typed", {motion = true, char = true, inclusive = true})
tmap("T", motions.T, "Till the previous character typed", {motion = true, char = true})
tmap(";", motions[";"], "The last f, t, F or T again", inclusive("text.find_again"))
tmap(",", motions[","], "The last f, t, F or T, the other way", inclusive("text.find_back_again"))
tmap("<C-d>", motions.half_down, "Down half a window", linewise("text.half_down"))
tmap("<C-u>", motions.half_up, "Up half a window", linewise("text.half_up"))

--- An operator, with `action` the name of the operator of the kernel:
--- the kernel runs `dd`, `yy`, `guu` with no call into Lua.
local function op(lhs: string, fn: Operator, desc: string, action: string)
  map(lhs, nil, {view = "textbuf", mode = nx, desc = desc, operator = selection.for_each(fn), action = action})
end
op("d", M.ops.delete, "Delete", "text.delete")
op("y", M.ops.yank, "Yank", "text.yank")
op("c", M.ops.change, "Change", "text.change")
op("gu", M.ops.lower, "Make lowercase", "text.lower")
op("gU", M.ops.upper, "Make uppercase", "text.upper")
op("g~", M.ops.swapcase, "Swap case", "text.swapcase")
local function vop(lhs: string, fn: Operator, desc: string)
  map(lhs, nil, {view = "textbuf", mode = "x", desc = desc, operator = selection.for_each(fn)})
end
vop("x", M.ops.delete, "Delete the selection")
vop("u", M.ops.lower, "Make the selection lowercase")
vop("U", M.ops.upper, "Make the selection uppercase")
vop("~", M.ops.swapcase, "Swap the selection's case")
vop("<C-a>", M.ops.increment(1), "Add 1 to the numbers selected, or the count")
vop("<C-x>", M.ops.increment(-1), "Take 1 from the numbers selected, or the count")
vop(
  "J",
  function(region: Region)
    local _, _, t, s = here()
    if t then
      s.row = math.tointeger(region.r0)
    end
    M.join({count = math.tointeger(region.r1 - region.r0 + 1)})
  end,
  "Join the lines selected"
)
-- Visual block: `I` and `A` type on every line of the block.
local function block_insert(append: boolean): Operator
  return function(region: Region)
    local win, _, t, s = here()
    if not win then
      return
    end
    local sp = span(region, t)
    if sp.kind ~= "block" then
      s.row, s.col =
        sp.r0, append and (sp.kind == "line" and t:len(sp.r1) or sp.c1) or (sp.kind == "line" and 0 or sp.c0)
      return M.insert("i")
    end
    local col = append and sp.c1 or sp.c0
    s.row, s.col = sp.r0, math.min(col, t:len(sp.r0))
    if append and t:len(sp.r0) < col then
      t:set(sp.r0, t:line(sp.r0) .. string.rep(" ", col - t:len(sp.r0)))
      s.col = col
    end
    M.insert("i", {block = {r0 = sp.r0, r1 = sp.r1, col = col, before = t:line(sp.r0), append = append}})
  end
end
vop("I", block_insert(false), "Insert before the block, on every line")
vop("A", block_insert(true), "Append after the block, on every line")
map(
  "r",
  function(ctx?: KeyContext)
    local region = selection.extent()
    local ch = ctx.char
    keymap.set_mode("n")
    if not (region and ch) or ch:match("^<.+>$") then
      return
    end
    local _, _, t = here()
    if t then
      edit_here({kind = "replace_span", span = span(region, t) as types.TextSpan, char = ch}, true)
    end
  end,
  {view = "textbuf", mode = "x", char = true, desc = "Replace every character selected with the one typed"}
)

local function object(lhs: string, fn: Object, desc: string)
  map(lhs, nil, {view = "textbuf", mode = {"o", "x"}, desc = desc, object = fn})
end
object("iw", word_object(false, false), "The word")
object("aw", word_object(true, false), "The word and the spaces after it")
object("iW", word_object(false, true), "The WORD")
object("aW", word_object(true, true), "The WORD and the spaces after it")
object("if", field_object(false), "The field's value (after its keyword)")
object("af", field_object(true), "The whole field")

local function insert_at(how: string): contracts.KeyFn
  return function() M.insert(how) end
end
local function normal(keys: function(ctx: KeyContext): string): contracts.KeyFn
  return function(ctx?: KeyContext) keymap.normal(keys(ctx)) end
end
tmap("i", insert_at("i"), "Insert before the cursor")
tmap("a", insert_at("a"), "Append after the cursor")
tmap("I", insert_at("I"), "Insert at the start of the line")
tmap("A", insert_at("A"), "Append at the end of the line")
tmap("o", insert_at("o"), "A new line below")
tmap("O", insert_at("O"), "A new line above")
tmap(
  "x",
  normal(function(ctx: KeyContext): string return (ctx.count or 1) .. "dl" end),
  "Delete the character under the cursor",
  {action = "text.delete_char"}
)
tmap(
  "<Del>",
  normal(function(ctx: KeyContext): string return (ctx.count or 1) .. "dl" end),
  "Delete the character under the cursor",
  {action = "text.delete_char"}
)
tmap(
  "X",
  normal(function(ctx: KeyContext): string return (ctx.count or 1) .. "dh" end),
  "Delete the character before the cursor",
  {action = "text.delete_before"}
)
tmap("D", normal(function(): string return "d$" end), "Delete to the end of the line")
tmap("C", normal(function(): string return "c$" end), "Change to the end of the line")
tmap(
  "s",
  normal(function(ctx: KeyContext): string return (ctx.count or 1) .. "cl" end),
  "Change the character under the cursor"
)
tmap("S", normal(function(): string return "cc" end), "Change the line")
tmap("Y", normal(function(ctx: KeyContext): string return (ctx.count or 1) .. "yy" end), "Yank the line")
tmap(
  "p",
  function(ctx?: KeyContext) M.put(false, ctx.register, ctx.count) end,
  "Put after the cursor, or below the line",
  {action = "text.put"}
)
tmap(
  "P",
  function(ctx?: KeyContext) M.put(true, ctx.register, ctx.count) end,
  "Put before the cursor, or above the line",
  {action = "text.put_before"}
)
tmap("r", M.replace, "Replace the character under the cursor with the one typed", {char = true})
tmap("~", M.tilde, "Swap the case of the character under the cursor", {action = "text.tilde"})
tmap("J", M.join, "Join the line below to this one", {action = "text.join"})
tmap(
  "u",
  function(ctx?: KeyContext) M.undo(false, ctx.count) end,
  "Undo a change to the text",
  {repeatable = false, action = "text.undo"}
)
tmap(
  "<C-r>",
  function(ctx?: KeyContext) M.undo(true, ctx.count) end,
  "Redo a change to the text",
  {repeatable = false, action = "text.redo"}
)
tmap(
  "<C-a>",
  with_count(function(n: integer) M.increment(n) end),
  "Add 1 to the number under or after the cursor, or the count",
  {action = "text.increment"}
)
tmap(
  "<C-x>",
  with_count(function(n: integer) M.increment(-n) end),
  "Take 1 from the number under or after the cursor, or the count",
  {action = "text.decrement"}
)
tmap(
  "<CR>",
  function()
    local win, buf, t, s = here()
    if not win then
      return
    end
    local open = buf.state.kind.open
    if not open then
      return paw.notify("nothing to open from this line", "warn")
    end
    open(ctx_of(buf), t:row(s.row) as contracts.TextLine<Fields>, t:line(s.row))
  end,
  "Open what the line stands for: a part's devices",
  {repeatable = false}
)
tmap(
  "-",
  function()
    local win, buf = here()
    if not win then
      return
    end
    local up = buf.state.kind.parent and buf.state.kind.parent(ctx_of(buf))
    if not up then
      return paw.notify("nothing above this buffer", "warn")
    end
    M.open(up, {here = true})
  end,
  "The buffer this one belongs to: paw://parts from a part's devices",
  {repeatable = false}
)
tmap(
  "<C-w>f",
  function()
    local _, buf = here()
    if buf then
      M.open(buf.name, {window = true})
    end
  end,
  "Show the buffer in a window of its own, in the graphical frontend",
  {repeatable = false}
)

-- `:` here takes the buffer's own lines first; from a selection it starts
-- with its lines, as Vim's does.
local function cmdline(from_visual: boolean): contracts.KeyFn
  return function()
    local text = ""
    if from_visual then
      keymap.set_mode("n")
      text = "'<,'>"
    end
    ui().input(
      {
        prompt = ":",
        history = "cmdline",
        text = text,
        complete = function(line: string): {commands.Entry} return commands.complete(line) end,
      },
      function(line: string)
        if line:match("%S") then
          kept_state().last_cmdline = line
          commands.used(line:match("^%s*:?(%S+)"))
        end
        commands.exec(line)
      end
    )
  end
end
tmap(":", cmdline(false), "Type a command: the buffer's own (`:w`, `:s`, `:sort`, `:e!`) or any", {repeatable = false})
map(
  ":", cmdline(true), {view = "textbuf", mode = "x", desc = "Type a command on the lines selected", repeatable = false}
)

local text_keys: KeyList = {
  {"c", "change"},
  {"d", "delete"},
  {"y", "yank"},
  {"p", "put"},
  {"<C-a>", "+1"},
  {":", "command, :w applies"},
  {"<CR>", "open"},
  {"?", "keys"},
}
-- A kind with keys of its own (`keys` in its spec, as the files buffers
-- have) shows those.
ui().keybar.set(
  "textbuf",
  "n",
  function(): KeyList
    local buf = M.buf()
    local kind = buf and buf.state and buf.state.kind
    return kind and kind.keys or text_keys
  end
)
ui().keybar.set("textbuf", "i", {{"<Esc>", "normal"}})
ui().keybar.set(
  "textbuf", "x", {{"d", "delete"}, {"y", "yank"}, {"c", "change"}, {"<C-a>", "+1"}, {"I", "insert"}, {":", "on lines"}}
)

-- Commands -------------------------------------------------------------------------------------

-- Lines typed after `:` in a text buffer are its own first.
table.insert(commands.line_handlers, function(line: string): boolean return M.exec(line) end)

--- A line of an empty buffer of `:enew`.
local record NewLine is contracts.TextItem
  text: string
end

M.kind(
  "new",
  {
    pattern = "^paw://new/(%d+)$",
    gutter = false,
    scratch = "an empty buffer is written to a file: `:w notes.txt`",
    title = function(): string return "Empty buffer" end,
    hint = "type, then `:w <file>` writes the lines to a file · `:q` closes",
    read = function(): {NewLine}, string return {} end,
    format = function(item: NewLine): {string} return {item.text} end,
    parse = function(): Fields, string return {} end,
  } as contracts.TextKind<NewLine, Fields>
)

local made_empty = 0
commands.define(
  "enew",
  function(): contracts.CommandResult
    made_empty = made_empty + 1
    M.open("paw://new/" .. made_empty, {here = true})
  end,
  {desc = "Open an empty text buffer in the window, as Vim's `:enew`: `:w notes.txt` then writes it to a file"}
)

-- By name too, for completion and scripts; typed after `:` in a text buffer
-- these lines are taken before they get here.
commands.define(
  "sort",
  function(ctx: contracts.CommandContext): contracts.CommandResult
    local args = tostring(ctx.args[1] or "")
    if not M.exec("sort" .. (args ~= "" and " " .. args or "")) then
      paw.notify("`:sort` sorts the lines of a text buffer: `:e paw://parts` opens one", "warn")
    end
  end,
  {
    desc = "Sort the lines of a text buffer: `sort`, `sort!` the other way, `sort n` by number, `sort i` ignoring case",
    raw = true,
  }
)

commands.define(
  "textbuf.open",
  function(ctx: contracts.CommandContext): contracts.CommandResult
    local name = ctx.args[1] and tostring(ctx.args[1]) or "paw://parts"
    if not name:find("://") then
      name = "paw://" .. name
    end
    local opts: {string: boolean} = {}
    for i = 2, #ctx.args do
      opts[tostring(ctx.args[i])] = true
    end
    local open_opts = opts as OpenOptions
    open_opts.at = math.tointeger(tonumber(ctx.args.at)) or ctx.args.at as string
    local win, err = M.open(name, open_opts)
    if not win then
      paw.notify(err, "warn")
    end
  end,
  {
    desc = "Edit a listing as text: `textbuf.open parts`, `sends`, `marks`, `part/Bass/devices`; `vertical`, `here` or `window` says where; `at=3` puts the cursor on the line of item 3",
    complete = function(_: string, info: contracts.CompleteInfo): {string | contracts.CompleteCandidate}
      if info.index > 1 then
        return {"vertical", "here", "window"}
      end
      local out: {string} = {}
      for name in pairs(M.kinds:entries()) do
        out[#out + 1] = "paw://" .. name
      end
      out[#out + 1] = "paw://part/master/devices"
      table.sort(out)
      return out
    end,
  }
)
commands.define(
  "textbuf.window",
  function(): contracts.CommandResult
    local _, buf = here()
    if not buf then
      paw.notify("no text buffer here: `:e paw://parts` opens one", "warn")
      return
    end
    M.open(buf.name, {window = true})
  end,
  {desc = "Show this text buffer in a window of its own, in the graphical frontend"}
)

--- The gestures (paw/gestures.tl), as far as this module adds one.
local record Gestures
  act: {string: function(name: string, window: boolean): Window, string}
end

-- The frontends' menus.
local gestures = require("paw.gestures") as Gestures
gestures.act.open_textbuf = function(name: string, window: boolean): Window, string
  return M.open(name, {window = window})
end

return M
