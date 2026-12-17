--- The event list: every note and controller move of a clip, a row each in
--- time order, with its time, kind, which note or controller, value and
--- length. Each cell is changed in place. It is an editor of MIDI clips
--- (`paw.editor`): `E` in the piano roll and `\v` open it in the window,
--- each window has its own clip and cursor, and its cursor follows the
--- other editors of the clip (`paw.opt.editor_follow`).
local api = require("paw.api")
local util = require("paw.util")
local events = require("paw.events")
local timegrid = require("paw.timegrid")
local editor = require("paw.editor")
local selection = require("paw.selection")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type types = require("paw.types")

local type Buf = contracts.Buf

--- A row of the list (`paw.controls.rows`): a note or a move, its place in
--- the clip's list of notes or moves, and its start in the clip's beats.
local record Row
  kind: string
  place: integer
  start: number
  note: types.Note
  control: types.Control
end

--- What the list uses of `paw.controls`, a module in Lua.
local record Controls
  columns: {string}
  rows: function(clip: integer): {Row}
  cells: function(clip: integer, row: Row): {string: string}
  edit: function(clip: integer, row: Row, column: string, text: string)
  add: function(clip: integer, at: number, kind: string, number: integer): types.Control
  remove_row: function(clip: integer, row: Row)
end

local controls = paw.controls as Controls

--- The view. Each window keeps its clip, the row and the column of the
--- cursor and the first row that shows, and the tick and the pitch of
--- the cursor's row (`tick` in ticks of the song, `pitch` the note's, or
--- the last note's for a move).
local record EventList is contracts.NoteEditor
  row: integer
  column: integer
  scroll: integer
  shown: integer
  rows: function(self: EventList): {Row}, objects.Clip
end

local view: EventList = {
  title = "Event list",
  focusable = true,
  row = 1,
  column = 1,
  scroll = 0,
  pitch = 60,
  tick = 0,
  shown = 5,
  window_state = {"clip_id", "row", "column", "scroll", "tick", "pitch", "shown"},
}

local HEADINGS: {string: string} = {time = "Time", kind = "Kind", which = "Which", value = "Value", length = "Length"}

--- The widths of the columns of a clip, each as wide as its heading and
--- its widest cell, so that no column cuts a value. Kept until the
--- project or the clip changes: a measure reads every row.
local record Measured
  edits: integer
  clip: integer
  widths: {string: integer}
end
local measured: Measured = {}

local project_field = api.project_get as function(key: string): integer

local function widths_of(clip: objects.Clip, rows: {Row}): {string: integer}
  local edits = project_field("edits")
  if measured.edits == edits and measured.clip == clip.id then
    return measured.widths
  end
  local widths: {string: integer} = {}
  for _, name in ipairs(controls.columns) do
    widths[name] = api.str_width(HEADINGS[name])
  end
  for _, row in ipairs(rows) do
    for name, text in pairs(controls.cells(clip.id, row)) do
      widths[name] = math.max(widths[name] or 0, api.str_width(text))
    end
  end
  measured = {edits = edits, clip = clip.id, widths = widths}
  return widths
end

--- How many columns show in `room` cells: all of them, or all but the
--- length when the window is too narrow. `K` gives the length then.
local function shown_in(widths: {string: integer}, room: integer): integer
  local count = #controls.columns
  local need = 1
  for _, name in ipairs(controls.columns) do
    need = need + widths[name] + 1
  end
  if need - 1 > room then
    count = count - 1
  end
  return count
end

--- The rows above the first row of events: the title and the headings.
local HEAD = 2

function view:clip(): objects.Clip
  if self.clip_id and pcall(api.clip_get, self.clip_id) then
    return paw.clip(self.clip_id)
  end
  self.clip_id = nil
end

function view:beat(): number
  local clip = self:clip()
  return clip and timegrid.beat(self.tick) - clip.start or 0
end

--- The tick of the song at which a row starts.
local function tick_of(clip: objects.Clip, row: Row): integer
  return timegrid.tick(clip.start + row.start)
end

--- The rows of the clip, with the cursor kept on one of them and the
--- tick and the pitch of the cursor taken from it.
function view:rows(): {Row}, objects.Clip
  local clip = self:clip()
  local rows = clip and controls.rows(clip.id) or {}
  self.row = math.floor(util.clamp(self.row, 1, math.max(1, #rows)))
  self.column = math.floor(util.clamp(self.column, 1, self.shown or #controls.columns))
  local row = rows[self.row]
  if row then
    self.tick = tick_of(clip, row)
    self.pitch = row.note and row.note.pitch or self.pitch
  end
  return rows, clip
end

--- Put the cursor on the row of the note of `pitch` that starts at
--- `tick`, else on the first row that starts at `tick` or after it, else
--- on the last row.
function view:take_cursor(tick: integer, pitch?: integer)
  local clip = self:clip()
  if not clip then
    return
  end
  local rows = controls.rows(clip.id)
  local at = #rows
  for i = #rows, 1, -1 do
    if tick_of(clip, rows[i]) >= tick then
      at = i
    end
  end
  for i, row in ipairs(rows) do
    if tick_of(clip, row) == tick and row.note and row.note.pitch == pitch then
      at = i
      break
    end
  end
  self.row = math.max(1, at)
  self:rows()
end

function view:set(pitch: integer, beat: number)
  local clip = self:clip()
  if clip then
    self:take_cursor(beat and timegrid.tick(clip.start + beat) or self.tick, pitch or self.pitch)
  end
end

--- Open `clip` in this window, with the cursor on its first row.
local function open(self: EventList, clip: objects.Clip)
  self.clip_id, self.row, self.column, self.scroll = clip.id, 1, 1, 0
  self:rows()
  events.emit(editor.opened, {editor = "eventlist", clip = clip.id})
end

function view:edit(clip: objects.Clip)
  open(self, clip)
  paw.ui.edit("eventlist")
end

--- Open the clip that a window's name gives: by its name, its number or
--- its address.
function view:open_target(target: string): boolean, string
  local clip = paw.layout.clip_named(target)
  if not clip then
    return false, "no clip `" .. tostring(target) .. "`"
  end
  if not paw.clip_kinds.can(clip.kind, "notes") then
    return false, "only MIDI clips open in the event list"
  end
  open(self, clip)
  return true
end

--- What a saved layout keeps of the window: the number of its clip.
function view:window_target(): string | integer
  return self:clip() and self.clip_id or nil
end

--- The row of the title: the part and the clip, "list", and the time of
--- the cursor.
local function draw_title(self: EventList, buf: Buf, clip: objects.Clip, focused: boolean)
  local c = clip:get()
  local part = api.part_get(c.part)
  paw.ui.titlebar(
    buf,
    {
      pill = {c.name, paw.draw.part_hue(part).pill},
      name = part.name,
      context = "list",
      right = paw.time.format(timegrid.beat(self.tick)),
      focused = focused,
    }
  )
end

--- The rows of `clip` that the set of the subject of the window `win`
--- holds: its notes by id, its controller moves by place.
local function in_set(clip: objects.Clip, win: contracts.Window): {string: boolean}
  local out: {string: boolean} = {}
  local sel = selection.last(win)
  if not (sel and (sel.kind == "note" or sel.kind == "move")) then
    return out
  end
  for _, m in ipairs(sel.members) do
    if m.ref.owner == clip.id then
      out[sel.kind .. ":" .. m.ref.id] = true
    end
  end
  return out
end

--- The key of a row in `in_set`.
local function set_key(row: Row): string
  return row.kind == "note" and "note:" .. row.note.id or "move:" .. row.place
end

function view:render(buf: Buf, ctx: contracts.RenderContext)
  local self = self as EventList
  local rows, clip = self:rows()
  local w, h = buf.width, buf.height
  buf:fill(0, 0, w, h, " ", "Normal")
  if not clip then
    paw.ui.titlebar(buf, {name = "Event list", focused = ctx.focused})
    buf:text(1, HEAD, "No clip. Open one with Enter on a clip, then E or \\v.", "Empty")
    return
  end
  draw_title(self, buf, clip, ctx.focused)
  local widths = widths_of(clip, rows)
  self.shown = shown_in(widths, w)
  self.column = math.min(self.column, self.shown)
  local x = 1
  for c = 1, self.shown do
    local name = controls.columns[c]
    buf:text(x, 1, HEADINGS[name], "HelpSection")
    x = x + widths[name] + 1
  end
  local room = math.max(1, h - HEAD)
  if self.row <= self.scroll then
    self.scroll = self.row - 1
  end
  if self.row > self.scroll + room then
    self.scroll = self.row - room
  end
  self.scroll = math.floor(util.clamp(self.scroll, 0, math.max(0, #rows - room)))
  local chosen = in_set(clip, ctx.win)
  for i = 1, room do
    local index = i + self.scroll
    local row = rows[index]
    if not row then
      break
    end
    local y = HEAD + i - 1
    local here = index == self.row
    if here then
      buf:fill(0, y, w, 1, " ", "Selected")
    end
    if chosen[set_key(row)] then
      local props: contracts.SelectionProps = {member = "member"}
      buf:mark("selection", 0, y, 1, 1, props)
      buf:text(0, y, "▌", "Visual")
    end
    local cells = controls.cells(clip.id, row)
    x = 1
    for c = 1, self.shown do
      local name = controls.columns[c]
      local style = here and (c == self.column and ctx.focused and "RollCursor" or "Selected")
        or name == "kind" and (row.kind == "note" and "Bright" or "Accent")
        or "Normal"
      buf:text(x, y, util.fit(cells[name], widths[name]), style)
      x = x + widths[name] + 1
    end
  end
  if #rows == 0 then
    buf:text(1, HEAD, "The clip has no notes or controller moves.", "Empty")
  end
end

--- What `K` says: each cell of the row under the cursor, the length too
--- when the window is too narrow to show it.
function view:describe(): contracts.Description
  local self = self as EventList
  local rows, clip = self:rows()
  local row = rows[self.row]
  if not row then
    return nil
  end
  local cells = controls.cells(clip.id, row)
  local lines: contracts.Description = {{text = "Row " .. self.row .. " of " .. #rows, style = "Title"}}
  for _, name in ipairs(controls.columns) do
    if cells[name] ~= "" then
      lines[#lines + 1] = string.format("  %-7s %s", HEADINGS[name], cells[name])
    end
  end
  return lines
end

--- The row under the cursor and the clip, or nil.
local function here(): Row, objects.Clip
  local rows, clip = view:rows()
  local row = rows[view.row]
  if row then
    return row, clip
  end
  return nil
end

--- Ask for a new text for the cell under the cursor, and set it.
local function change_cell()
  local row, clip = here()
  if not row then
    return paw.notify("no row to change: `a` adds a move", "warn")
  end
  local name = controls.columns[view.column]
  local id = clip.id
  paw.ui.input(
    {prompt = HEADINGS[name] .. ": ", text = controls.cells(id, row)[name]},
    function(text: string)
      local ok, err = pcall(controls.edit, id, row, name, text) as (boolean, string)
      if not ok then
        return paw.notify(tostring(err), "warn")
      end
      paw.notify(HEADINGS[name]:lower() .. " " .. text)
    end
  )
end

--- Ask what kind of move to add at the time of the row under the cursor:
--- `cc 74`, `bend`, `pressure` or `program`.
local function add_move()
  local rows, clip = view:rows()
  if not clip then
    return paw.notify("no clip in the event list", "warn")
  end
  local at = rows[view.row] and rows[view.row].start or 0
  local id = clip.id
  paw.ui.input(
    {prompt = "Add a move (cc 74, bend, pressure, program): ", text = "cc 1"},
    function(text: string)
      local kind, number = text:match("^%s*(%a+)%s*(%d*)%s*$")
      if not (kind == "cc" or kind == "bend" or kind == "pressure" or kind == "program") then
        return paw.notify("a move is cc and its number, bend, pressure or program", "warn")
      end
      local made = controls.add(id, at, kind, math.tointeger(tonumber(number)))
      for i, r in ipairs(controls.rows(id)) do
        if r.control and r.start == made.start and r.control.type == made.type then
          view.row = i
        end
      end
      view.column = 4
      paw.notify("added " .. text)
    end
  )
end

local function remove_row()
  local row, clip = here()
  if not row then
    return paw.notify("no row to delete", "warn")
  end
  controls.remove_row(clip.id, row)
  paw.notify(row.kind == "note" and "note deleted" or "move deleted")
end

--- Add the note of the row under the cursor to the set of the clip, or
--- take it out. The set is the one that `gv` opens in the piano roll.
local function toggle_member()
  local row, clip = here()
  if not row then
    return
  end
  if row.kind ~= "note" then
    return paw.notify("m takes notes: choose controller moves in the lane under the roll", "warn")
  end
  local win = paw.layout.current()
  local sel = selection.last(win)
  local refs: {contracts.ObjectRef} = {}
  local ref: contracts.ObjectRef = {kind = "note", id = row.note.id, owner = clip.id}
  local took = false
  if sel and sel.kind == "note" then
    for _, m in ipairs(sel.members) do
      if m.ref.owner == ref.owner and m.ref.id == ref.id then
        took = true
      else
        refs[#refs + 1] = m.ref
      end
    end
  end
  if not took then
    refs[#refs + 1] = ref
  end
  local made = #refs > 0 and selection.objects("note", refs, not took and ref or nil) or nil
  selection.set_last(made, win)
  local name = paw.music.name(row.note.pitch)
  local count = made and selection.count_words(made) or "no notes"
  paw.notify((took and "took out " or "added ") .. name .. ": " .. count)
end

--- Move the cursor `by` rows down (up when negative).
local function move_row(by: number)
  view.row = math.floor(util.clamp(view.row + by, 1, math.max(1, #(view:rows()))))
  view:rows()
  api.ui_redraw()
end

--- Move the cursor `by` columns right (left when negative).
local function move_column(by: integer)
  view.column = math.floor(util.clamp(view.column + by, 1, view.shown or #controls.columns))
  api.ui_redraw()
end

--- Close the window, or show again what it showed before the list.
local function close()
  local win = paw.layout.current()
  if paw.canvas.open_views["eventlist"] then
    return paw.ui.close()
  end
  if win and not paw.layout.alternate(win) and not paw.layout.close(win) then
    paw.notify("the last window does not close", "warn")
  end
end

local map = paw.keymap.set
local motion: paw.keymap.MapOptions = {motion = true}

local function lmap(lhs: string, rhs: contracts.KeyFn, desc: string, opts?: paw.keymap.MapOptions)
  local o: paw.keymap.MapOptions = {}
  for k, v in pairs((opts or {}) as {string: boolean}) do
    (o as {string: boolean})[k] = v
  end
  o.view, o.desc = "eventlist", desc
  map(lhs, rhs, o)
end

lmap("j", function(ctx: contracts.KeyContext) move_row(ctx.count or 1) end, "The row below", motion)
lmap("k", function(ctx: contracts.KeyContext) move_row(-(ctx.count or 1)) end, "The row above", motion)
lmap("<Down>", function(ctx: contracts.KeyContext) move_row(ctx.count or 1) end, "The row below", motion)
lmap("<Up>", function(ctx: contracts.KeyContext) move_row(-(ctx.count or 1)) end, "The row above", motion)
lmap("h", function(ctx: contracts.KeyContext) move_column(-(ctx.count or 1)) end, "The column to the left", motion)
lmap("l", function(ctx: contracts.KeyContext) move_column(ctx.count or 1) end, "The column to the right", motion)
lmap("<Left>", function() move_column(-1) end, "The column to the left", motion)
lmap("<Right>", function() move_column(1) end, "The column to the right", motion)
lmap("<Tab>", function() move_column(1) end, "The column to the right", motion)
lmap("<S-Tab>", function() move_column(-1) end, "The column to the left", motion)
lmap("0", function() move_column(-#controls.columns) end, "The first column", motion)
lmap("$", function() move_column(#controls.columns) end, "The last column", motion)
lmap("<C-d>", function() move_row(10) end, "Ten rows down")
lmap("<C-u>", function() move_row(-10) end, "Ten rows up")
lmap(
  "gg",
  function(ctx: contracts.KeyContext) move_row((ctx.count or 1) - view.row) end,
  "The first row, or row N",
  {motion = true, jump = true}
)
lmap(
  "G",
  function(ctx: contracts.KeyContext) move_row(ctx.count and ctx.count - view.row or math.huge) end,
  "The last row, or row N",
  {motion = true, jump = true}
)
lmap("<CR>", change_cell, "Type the cell under the cursor")
lmap("c", change_cell, "Type the cell under the cursor")
lmap("i", change_cell, "Type the cell under the cursor")
lmap("x", remove_row, "Delete the row under the cursor")
lmap("<Del>", remove_row, "Delete the row under the cursor")
lmap("dd", remove_row, "Delete the row under the cursor")
lmap("a", add_move, "Add a controller move at the time of the row")
lmap("o", add_move, "Add a controller move at the time of the row")
lmap(
  "m", toggle_member, "Add the note of the row to the set of the clip, or take it out: gv opens it in the piano roll"
)
lmap("q", close, "Close the list, or show what the window showed before")

paw.ui.keybar.set(
  "eventlist",
  "n",
  {{"j", "row"}, {"l", "column"}, {"<CR>", "change"}, {"x", "delete"}, {"a", "add"}, {"<localleader>v", "editor"}}
)

function view:on_mouse(event: contracts.MouseEvent): boolean
  local self = self as EventList
  if event.kind == "scroll_down" then
    move_row(3)
  elseif event.kind == "scroll_up" then
    move_row(-3)
  elseif (event.kind == "down" or event.kind == "double") and event.y >= HEAD then
    self.row = self.scroll + math.floor(event.y) - HEAD + 1
    local clip = self:clip()
    local widths = clip and widths_of(clip, controls.rows(clip.id)) or {}
    local x = 1
    for c = 1, self.shown do
      if event.x >= x - 1 then
        self.column = c
      end
      x = x + (widths[controls.columns[c]] or 0) + 1
    end
    self:rows()
    if event.kind == "double" then
      change_cell()
    end
  end
  api.ui_redraw()
  return true
end

paw.ui.view("eventlist", view)
editor.define("eventlist", {kinds = {"midi"}, placement = "view", view = "eventlist", title = "Event list"})

return view
