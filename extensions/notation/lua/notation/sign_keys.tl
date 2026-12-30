--- The sign under the cursor. `]a` and `[a` go to the next and the previous
--- sign of the staff, and the keys that change a note then change that sign:
--- `+` `-` its value, `}` `{` its distance from the staff, `x` takes it away and
--- `K` describes it. The cursor stays on the note of the sign, and each other
--- motion returns to the notes.
---
--- It loads after `notation.marks`, which is in Lua.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local signs = require("notation.signs")

local type Sign = signs.Sign
local type Kept = signs.Kept

--- A sign of the layout: of a chord, by the id of its event, or a mark.
local record Entry
  sign: Sign
  value: string
  away: integer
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
  sign: Sign
  away: integer
end

local record Event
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
  sign: Sign
  away: integer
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
  away: integer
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
  return a.mark == b.mark and a.event == b.event and (a.mark ~= nil or a.sign.name == b.sign.name)
end

--- The signs of a staff of a layout, in the order that `]a` goes.
local function entries_of(layout: Layout, staff: integer): {Entry}
  local out: {Entry} = {}
  for _, m in ipairs(layout.measures) do
    for _, ev in ipairs(m.staves[staff] or {}) do
      if ev.kind == "note" and ev.source and not ev.notes[1].tied then
        for _, shown in ipairs(signs.of(ev.source as signs.Event)) do
          out[#out + 1] = {
            sign = shown.sign,
            value = shown.value,
            away = shown.away,
            at = ev.start,
            rank = #out,
            step = ev.notes[#ev.notes].step,
            event = ev.source.id,
          }
        end
      end
      for _, link in ipairs(ev.links or {}) do
        out[#out + 1] = {sign = link.sign, away = link.away or 0, at = ev.start, rank = #out, mark = link.id}
      end
    end
    for _, mk in ipairs(m.marks or {}) do
      if mk.sign and mk.id and (mk.staff == nil or mk.staff == staff) then
        out[#out + 1] = {sign = mk.sign, value = mk.value, away = mk.away or 0, at = mk.at, rank = #out, mark = mk.id}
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
  if not on or not on.event or on.sign.name ~= sign.name then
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

--- The name of a sign with its value, for a message.
local function name_of(entry: Entry): string
  if entry.sign.value and entry.value then
    return entry.sign.words[1] .. " " .. entry.value
  end
  return entry.sign.says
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
  local from: Entry = on or {at = self.beat, rank = -1, sign = nil}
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
  paw.notify(name_of(target))
end

--- Say that the cursor is on no sign.
local function none()
  paw.notify("the cursor is on no sign: ]a goes to the next one", "warn")
end

--- Make `.` do a command line again on the sign that is under the cursor then.
local function again(line: string)
  paw.keymap.repeat_as(paw.keymap.parse(":" .. line .. "<CR>"))
end

--- Change the sign under the cursor in the score. `chord` and `mark` get the
--- event or the mark that has it, and `mark` gives false to take the mark away.
local function rewrite(entry: Entry, chord: function(signs.Event), mark: function(ScoreMark): boolean)
  view:write(
    function(sc: Score): boolean
      if entry.event then
        local measure, _, _, _, ev = D.find(sc, entry.event)
        if not ev then
          return false
        end
        chord(ev)
        D.touch(sc, measure)
        return true
      end
      local kept: {ScoreMark} = {}
      for _, mk in ipairs(sc.marks) do
        if mk.id ~= entry.mark or mark(mk) then
          kept[#kept + 1] = mk
        end
      end
      sc.marks = kept
      return true
    end
  )
end

--- The value of a sign `by` steps on, or nil and why there is none.
local function value_on(entry: Entry, by: integer): string, string
  local values = entry.sign.value
  local number = math.floor(tonumber(entry.value) or 0)
  if values.digits and #entry.value > 1 then
    return nil, "more than one number: type the new ones, as in \\af35"
  end
  local new = number + by
  if new < values.least or new > values.most then
    return nil, name_of(entry) .. " is the last one"
  end
  return tostring(new)
end

--- Change the main value of the sign under the cursor: the next or the previous
--- sign of its ladder, or its number.
function view:sign_change(by: integer)
  local entry = self:sign_here()
  if not entry then
    none()
    return
  end
  again("notation.sign-change " .. by)
  local sign, value = entry.sign, entry.value
  if sign.value then
    local new, why = value_on(entry, by)
    if not new then
      paw.notify(why, "warn")
      return
    end
    value = new
  elseif not sign.ladder then
    paw.notify(sign.words[1] .. " has no other value: x takes it away", "warn")
    return
  else
    sign = signs.step(sign, by)
    if not sign then
      paw.notify(name_of(entry) .. " is the last of its kind", "warn")
      return
    end
  end
  rewrite(
    entry,
    function(ev: signs.Event) signs.set(ev, sign, true, value, entry.away) end,
    function(mk: ScoreMark): boolean mk.value = sign.text or sign.name; return true end
  )
  self.sign = {sign = sign, value = value, event = entry.event, mark = entry.mark}
  paw.notify(name_of(self:sign_here() or entry))
end

--- Move the sign under the cursor `by` half spaces up from its place.
function view:sign_move(by: integer)
  local entry = self:sign_here()
  if not entry then
    none()
    return
  end
  again("notation.sign-move " .. by)
  if entry.sign.keep or entry.sign.page.at == "head" then
    paw.notify(entry.sign.words[1] .. " stays beside its notes", "warn")
    return
  end
  local away = entry.away + by
  rewrite(
    entry,
    function(ev: signs.Event) signs.set(ev, entry.sign, true, entry.value, away) end,
    function(mk: ScoreMark): boolean mk.away = away ~= 0 and away or nil; return true end
  )
  paw.notify(name_of(entry) .. (away == 0 and ": in its usual place" or string.format(": %+d", away)))
end

--- Take the sign under the cursor away. The cursor is on its note then.
function view:sign_delete()
  local entry = self:sign_here()
  if not entry then
    none()
    return
  end
  again("notation.sign-delete")
  rewrite(entry, function(ev: signs.Event) signs.set(ev, entry.sign, false) end, function(): boolean return false end)
  self.sign = nil
  paw.notify(name_of(entry) .. " taken away")
end

--- What `K` shows of the sign under the cursor.
function view:sign_lines(): {string | {string: string}}
  local entry = self:sign_here()
  if not entry then
    return nil
  end
  local out: {string | {string: string}} = {{text = "Sign  " .. entry.sign.words[1], style = "Title"}}
  for _, line in ipairs(signs.describe(entry.sign, entry.value, entry.away)) do
    out[#out + 1] = "  " .. line
  end
  out[#out + 1] = "  + - change it, } { move it, x takes it away"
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
  "notation.sign-move",
  function(ctx: Context)
    local by = number_of(ctx, ":notation.sign-move 2")
    if by and not view:readonly() then
      view:sign_move(by)
    end
  end,
  {
    desc = "Move the sign under the cursor up by half spaces: `notation.sign-move 1` (`}`), `-1` (`{`)",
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
