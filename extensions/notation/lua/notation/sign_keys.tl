--- The sign under the cursor. `]a` and `[a` go to the next and the previous
--- sign of the staff, and the keys that change a note then change that sign:
--- `+` `-` its first value, `}` `{` its second one, or its distance from the staff
--- when it has no second one, `x` takes it away and `K` describes it. The cursor stays on the note of the sign, and each other
--- motion returns to the notes.
---
--- It loads after `notation.marks`, which is in Lua.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local signs = require("notation.signs")

local type Sign = signs.Sign
local type Shown = signs.Shown
local type Kept = signs.Kept

--- A sign of the layout: of a chord, by the id of its event, or a mark.
local record Entry
  shown: Shown
  at: number
  --- Its place among the signs of one beat.
  rank: integer
  --- The line or space of the note that it is on, or nil for a mark.
  step: integer
  event: string
  mark: string
end

local record Source
  id: string
  arpeggio: string
  art: {string: Kept}
end

local record Note
  step: integer
  tied: boolean
end

local record Link
  id: string
  shown: Shown
end

local record Event
  rest_marks: {string: string}
  kind: string
  start: number
  notes: {Note}
  source: Source
  late: {string: Kept}
  late_of: string
  links: {Link}
end

local record Mark
  id: string
  kind: string
  value: string
  at: number
  staff: integer
  shown: Shown
end

local record Measure
  staves: {{Event}}
  marks: {Mark}
end

local record Layout
  measures: {Measure}
end

local record Context
  args: {string | number}
end

--- A mark of the score, and the score.
local record ScoreMark
  id: string
  value: string
  set: signs.Setting
end

local record Score
  marks: {ScoreMark}
end

local record View
  beat: number
  step: integer
  --- The sign under the cursor, or nil when the cursor is on the notes.
  sign: Entry
  layout: function(View): Layout
  cursor_staff: function(View): integer
  readonly: function(View): boolean
  set: function(View, step: integer, beat: number)
  write: function(View, function(Score): boolean)
  command: function(string, function(Context), {string: string | boolean})
  on_mark: function(View, string): boolean
  on_sign: function(View, Event, Sign): boolean
  sign_here: function(View): Entry
  sign_go: function(View, integer)
  sign_change: function(View, integer)
  sign_second: function(View, integer)
  sign_move: function(View, integer)
  sign_delete: function(View)
  sign_lines: function(View): {string | {string: string}}
end

local record Documents
  find: function(Score, string): integer, nil, nil, nil, signs.Event
  touch: function(Score, integer)
end

local view = package.loaded["notation"] as View
local D = package.loaded["notation.doc"] as Documents

local EPS = 1e-6

local function before(a: Entry, b: Entry): boolean
  if math.abs(a.at - b.at) > EPS then
    return a.at < b.at
  end
  return a.rank < b.rank
end

local function same(a: Entry, b: Entry): boolean
  return a.mark == b.mark and a.event == b.event and (a.mark ~= nil or a.shown.sign.name == b.shown.sign.name)
end

--- The signs of a staff of a layout, in the order that `]a` goes.
local function entries_of(layout: Layout, staff: integer): {Entry}
  local out: {Entry} = {}
  for _, m in ipairs(layout.measures) do
    for _, ev in ipairs(m.staves[staff] or {}) do
      if ev.kind == "note" and ev.source and not ev.notes[1].tied then
        for _, shown in ipairs(signs.of(ev.source as signs.Event)) do
          out[#out + 1] = {
            shown = shown,
            at = ev.start,
            rank = #out,
            step = ev.notes[#ev.notes].step,
            event = ev.source.id,
          }
        end
      end
      for _, shown in ipairs(ev.rest_marks and signs.of(ev as signs.Event) or {}) do
        local mark = ev.rest_marks[shown.sign.name]
        if mark then
          out[#out + 1] = {shown = shown, at = ev.start, rank = #out, mark = mark}
        end
      end
      for _, link in ipairs(ev.links or {}) do
        out[#out + 1] = {shown = link.shown, at = ev.start, rank = #out, mark = link.id}
      end
    end
    for _, mk in ipairs(m.marks or {}) do
      if mk.shown and mk.id and (mk.staff == nil or mk.staff == staff) then
        out[#out + 1] = {shown = mk.shown, at = mk.at, rank = #out, mark = mk.id}
      end
    end
  end
  table.sort(out, before)
  return out
end

--- Whether the cursor is on a mark, by its id.
function view:on_mark(id: string): boolean
  return self.sign ~= nil and id ~= nil and self.sign.mark == id
end

--- Whether the cursor is on a sign of a chord of the layout.
function view:on_sign(ev: Event, sign: Sign): boolean
  local on = self.sign
  if not on or not on.event or on.shown.sign.name ~= sign.name then
    return false
  end
  return on.event == (ev.late_of or ev.source and ev.source.id)
end

--- The sign under the cursor as the score has it now, or nil. A sign that an
--- undo took away is not there, and the cursor is on its note again.
function view:sign_here(): Entry
  local on = self.sign
  if not on then
    return nil
  end
  self.sign = nil
  for _, entry in ipairs(entries_of(self:layout(), self:cursor_staff())) do
    if same(entry, on) then
      self.sign = entry
    end
  end
  return self.sign
end

--- The name of a sign with its values, for a message.
local function name_of(shown: Shown): string
  local sign = shown.sign
  local name = sign.value and shown.value and sign.words[1] .. " " .. shown.value or sign.says
  if sign.second and shown.second then
    name = name .. ", " .. sign.second.what .. " " .. shown.second
  end
  return name
end

--- Put the cursor on a sign, and its note under it.
local function go(entry: Entry)
  view:set(entry.step, entry.at)
  view.sign = entry
end

--- Go `by` signs on (or back) along the staff of the cursor.
function view:sign_go(by: integer)
  local on = self:sign_here()
  local list = entries_of(self:layout(), self:cursor_staff())
  local from: Entry = on or {at = self.beat, rank = -1}
  local target: Entry
  local left = math.abs(by)
  for i = by > 0 and 1 or #list, by > 0 and #list or 1, by > 0 and 1 or -1 do
    local entry = list[i]
    local past = by > 0 and before(from, entry) or by < 0 and before(entry, from)
    if past and left > 0 then
      target, left = entry, left - 1
    end
  end
  if not target then
    paw.notify(by > 0 and "no sign after this one on the staff" or "no sign before this one on the staff", "warn")
    return
  end
  go(target)
  paw.notify(name_of(target.shown))
end

--- Say that the cursor is on no sign.
local function none()
  paw.notify("the cursor is on no sign: ]a goes to the next one", "warn")
end

--- Make `.` do a command line again on the sign that is under the cursor then.
local function again(line: string)
  paw.keymap.repeat_as(paw.keymap.parse(":" .. line .. "<CR>"))
end

--- Put a sign in the place of the one under the cursor, or take that one away
--- with nil.
local function rewrite(entry: Entry, shown: Shown)
  view:write(
    function(sc: Score): boolean
      if entry.event then
        local measure, _, _, _, ev = D.find(sc, entry.event)
        if not ev then
          return false
        end
        signs.set(ev, entry.shown.sign, false)
        if shown then
          signs.write(ev, shown)
        end
        D.touch(sc, measure)
        return true
      end
      local kept: {ScoreMark} = {}
      for _, mk in ipairs(sc.marks) do
        if mk.id == entry.mark and shown then
          mk.value = shown.sign.mark ~= "slur" and (shown.sign.text or shown.sign.name) or nil
          mk.set = signs.setting(shown)
        end
        if mk.id ~= entry.mark or shown then
          kept[#kept + 1] = mk
        end
      end
      sc.marks = kept
      return true
    end
  )
end

--- Change the sign under the cursor as `change` says, and say with `name` what it is
--- then. `line` is the command that `.` does again.
local function changed(
  by: integer, line: string, change: (function(Shown, integer): Shown, string), name: function(Shown): string
)
  local entry = view:sign_here()
  if not entry then
    none()
    return
  end
  again(line .. " " .. by)
  local shown, why = change(entry.shown, by)
  if not shown then
    paw.notify(why, "warn")
    return
  end
  rewrite(entry, shown)
  view.sign = {shown = shown, event = entry.event, mark = entry.mark}
  local now = view:sign_here()
  paw.notify(name(now and now.shown or shown))
end

--- Change the first value of the sign under the cursor: its number or its word,
--- else the next or the previous sign of its ladder.
function view:sign_change(by: integer)
  changed(by, "notation.sign-change", signs.change, name_of)
end

--- Move a sign `by` half spaces up from its place.
local function moved(shown: Shown, by: integer): Shown, string
  if shown.sign.keep or shown.sign.page.at == "head" then
    return nil, shown.sign.words[1] .. " stays beside its notes"
  end
  local out = signs.with(shown.sign, shown as signs.Setting)
  out.away = shown.away + by
  return out, nil
end

--- A sign and how far it is from its usual place, for a message.
local function placed(shown: Shown): string
  return name_of(shown) .. (shown.away == 0 and ": in its usual place" or string.format(": %+d", shown.away))
end

--- Move the sign under the cursor `by` half spaces up from its place.
function view:sign_move(by: integer)
  changed(by, "notation.sign-move", moved, placed)
end

--- Change the second value of the sign under the cursor, or move the sign when it
--- has none.
function view:sign_second(by: integer)
  local entry = self:sign_here()
  if entry and entry.shown.sign.second then
    changed(by, "notation.sign-second", signs.change_second, name_of)
  else
    self:sign_move(by)
  end
end

--- Take the sign under the cursor away. The cursor is on its note then.
function view:sign_delete()
  local entry = self:sign_here()
  if not entry then
    none()
    return
  end
  again("notation.sign-delete")
  rewrite(entry, nil)
  self.sign = nil
  paw.notify(name_of(entry.shown) .. " taken away")
end

--- What `K` shows of the sign under the cursor.
function view:sign_lines(): {string | {string: string}}
  local entry = self:sign_here()
  if not entry then
    return nil
  end
  local out: {string | {string: string}} = {{text = "Sign  " .. entry.shown.sign.words[1], style = "Title"}}
  for _, line in ipairs(signs.describe(entry.shown)) do
    out[#out + 1] = "  " .. line
  end
  local second = entry.shown.sign.second
  out[#out + 1] = "  + - change it, } { " .. (second and "change " .. second.what or "move it") .. ", x takes it away"
  out[#out + 1] = ""
  return out
end

--- The whole number that a command was given, or nil with a message.
local function number_of(ctx: Context, example: string): integer
  local number = tonumber(ctx.args[1])
  if not number or number ~= math.floor(number) or number == 0 then
    paw.notify("by how many steps? " .. example, "warn")
    return nil
  end
  return math.floor(number)
end

view.command(
  "notation.sign-change",
  function(ctx: Context)
    local by = number_of(ctx, ":notation.sign-change 1")
    if by and not view:readonly() then
      view:sign_change(by)
    end
  end,
  {
    desc = "The next sign of its kind in place of the one under the cursor, or a number one higher: `notation.sign-change 1` (`+`), `-1` (`-`)",
  }
)
view.command(
  "notation.sign-second",
  function(ctx: Context)
    local by = number_of(ctx, ":notation.sign-second 1")
    if by and not view:readonly() then
      view:sign_second(by)
    end
  end,
  {
    desc = "Change the second value of the sign under the cursor, how long a fermata holds or the accidental of a trill, or move a sign that has none: `notation.sign-second 1` (`}`), `-1` (`{`)",
  }
)
view.command(
  "notation.sign-move",
  function(ctx: Context)
    local by = number_of(ctx, ":notation.sign-move 2")
    if by and not view:readonly() then
      view:sign_move(by)
    end
  end,
  {
    desc = "Move the sign under the cursor up by half spaces, also one with a second value: `notation.sign-move 1`, `-1` down",
  }
)
view.command(
  "notation.sign-delete",
  function()
    if not view:readonly() then
      view:sign_delete()
    end
  end,
  {desc = "Take the sign under the cursor away (`x` on a sign)"}
)

paw.on(
  paw.keymap.mode_changed,
  function()
    if paw.keymap.mode == "i" then
      view.sign = nil
    end
  end
)

return view
