--- The commands that write a sign of `notation.signs` by its name: on chords
--- (`:notation.sign`), on lines of a staff (`:notation.line`), and
--- the filters of the same table that have a letter of their own (`:notation.orn`).
--- A popover, a key and the command line all come here.
---
--- A command takes a range or a selection, else the chord at the cursor. With
--- `count=3` at its end it goes over the next three chords. It writes a sign
--- that is there already once more with nothing changed, so a change can be
--- repeated with `.`, and `off` takes away.
---
--- It loads after `notation.write` and `notation.marks`, which are in Lua.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local signs = require("notation.signs")

local type Sign = signs.Sign
local type Families = {string: boolean}

local record Clip
  id: integer
end

local record Region
  c0: number
  c1: number
end

local record Context
  args: {string | number}
end

--- A place in the score, and a mark there.
local record Ref
  measure: string
end

local record Mark
  id: string
  kind: string
  value: string
  staff: string
  from: Ref
  to: Ref
  grace: boolean
  away: integer
end

local record Staff
  id: string
end

local record Score
  staves: {Staff}
  marks: {Mark}
end

--- A chord of the score, and of its layout.
local record Source
  id: string
  kind: string
end

local record Event
  start: number
  length: number
  measure: integer
  source: Source
end

local record View
  beat: number
  editable: function(View): Clip
  readonly: function(View): boolean
  chord_indices: function(View): {string}
  tie_head: function(View, Event, Source): string
  cursor_staff: function(View): integer
  write: function(View, function(Score): boolean)
  command: function(string, function(Context), {string: string | boolean | function(string): {signs.Candidate}})
end

local record Frame
end

local record Documents
  frame: function(Score): Frame
  id: function(Score, string): string
  staff_index: function(Score, string): integer
end

local record Midi
  at_of: function(Score, Frame, Ref): integer
end

--- What `notation.marks` gives.
local record Marks
  write: function(sign: Sign, value: string, ids: {string}, want: boolean): boolean
  clear: function(families: Families, ids: {string}): integer
  ref: function(Score, number): Ref, integer
end

--- What `notation.write` gives: where a command works.
local record Write
  region: function(Context): Region
  words: function(Context): string
  need_clip: function(): boolean
  span: function(Context): number, number, boolean
  chords: function(Context): {string}
  held: function(Context): {string}
  chord_from: function(beat: number, after: boolean): Event
end

local view = package.loaded["notation"] as View
local D = package.loaded["notation.doc"] as Documents
local midi = package.loaded["notation.midi"] as Midi
local marks = package.loaded["notation.marks"] as Marks
local W = package.loaded["notation.write"] as Write

local record M
  sign: function(Context, families?: Families)
  line: function(Context)
end

local EPS = 1e-6

--- The text of a command without the count at its end, and the count or nil.
local function counted(ctx: Context): string, integer
  local count: integer
  local text = W.words(ctx):gsub(
    "%s*count=(%d+)$", function(n: string): string count = math.floor(tonumber(n)); return "" end
  )
  return text, count
end

--- The next `count` chords of the voice from the cursor.
local function next_chords(count: integer): {Event}
  local out: {Event} = {}
  local ev = W.chord_from(view.beat, false)
  while ev and #out < count do
    out[#out + 1] = ev
    ev = W.chord_from(ev.start, true)
  end
  return out
end

--- The places where a word is the word of a sign, for a message: the popover
--- of each.
local POPOVER: {signs.Place: string} = {
  note = "\\a, :notation.sign",
  span = "\\L, :notation.line",
  beat = "\\d, :notation.dyn or \\p, :notation.tech",
}

--- Say that no sign of a place has this name, and where one that has it goes.
local function unknown(text: string, place: signs.Place)
  if text == "" then
    paw.notify("which sign? <Tab> lists them", "warn")
    return
  end
  for other, popover in pairs(POPOVER) do
    local sign = other ~= place and signs.named(text, other)
    if sign then
      paw.notify("`" .. text .. "` goes with " .. popover, "warn")
      return
    end
  end
  paw.notify("`" .. text .. "` is no sign for this place: <Tab> lists them", "warn")
end

--- A name with its count: "3 chords".
local function plural(count: integer, name: string): string
  return count .. " " .. name .. (count == 1 and "" or "s")
end

--- Write the sign of a chord that a command names, or take the signs of the
--- families away with `off`.
function M.sign(ctx: Context, families: Families)
  if not W.need_clip() or view:readonly() then
    return
  end
  local text, count = counted(ctx)
  local sign, value = signs.named(text, "note", families)
  if not sign and text ~= "off" then
    unknown(text, "note")
    return
  end
  local ids: {string} = {}
  if count and not W.region(ctx) then
    for i, ev in ipairs(next_chords(count)) do
      ids[i] = view:tie_head(ev, ev.source)
    end
  else
    ids = W.chords(ctx)
    if #ids == 0 then
      ids = W.held(ctx)
    end
  end
  if #ids == 0 then
    paw.notify("no chord here for a sign", "warn")
    return
  end
  if text == "off" then
    local gone = marks.clear(families, ids)
    paw.notify(gone == 0 and "no signs here" or plural(gone, "sign") .. " taken away")
    return
  end
  marks.write(sign, value, ids, true)
  local name = sign.words[1] .. (sign.value and value and " " .. value or "")
  paw.notify(name .. " on " .. plural(#ids, "chord"))
end

--- Where a line starts and ends, in beats of the clip: the range, the next
--- `count` chords, or the cursor to the end of its bar. A slide goes to the start
--- of its last chord, and from one chord to the next.
local function stretch(ctx: Context, sign: Sign, count: integer): number, number
  local from, to, ranged = W.span(ctx)
  local slides = sign.page.at == "slope" or sign.page.at == "slur"
  if ranged and not slides then
    return from, to
  end
  local list = next_chords(count or slides and 2 or 1)
  if ranged then
    list = {}
    local ev = W.chord_from(from, false)
    while ev and ev.start < to - EPS do
      list[#list + 1] = ev
      ev = W.chord_from(ev.start, true)
    end
    if #list == 1 then
      list[2] = W.chord_from(list[1].start, true)
    end
  end
  local first, last = list[1], list[#list]
  if slides then
    if not first or first == last then
      return nil, nil
    end
    return first.start, last.start
  end
  if count and last then
    return from, last.start + last.length
  end
  return from, to
end

--- Take away the lines of a staff that reach into a stretch. Returns how many.
local function clear_lines(sc: Score, staff: integer, from: number, to: number): integer
  local frame = D.frame(sc)
  local a, b = midi.at_of(sc, frame, (marks.ref(sc, from))), midi.at_of(sc, frame, (marks.ref(sc, to)))
  local kept: {Mark} = {}
  for _, mk in ipairs(sc.marks) do
    local s, e = midi.at_of(sc, frame, mk.from), mk.to and midi.at_of(sc, frame, mk.to)
    local here = mk.kind == "line" and (D.staff_index(sc, mk.staff) or 1) == staff and s and e and s < b and e > a
    if not here then
      kept[#kept + 1] = mk
    end
  end
  local gone = #sc.marks - #kept
  sc.marks = kept
  return gone
end

--- Put a line of a staff in the score, in place of one of its ladder, or of its
--- own kind, that starts there.
local function put_line(sc: Score, sign: Sign, staff: integer, from: number, to: number)
  local frame = D.frame(sc)
  local id = (sc.staves[staff] or sc.staves[1]).id
  local start, finish = marks.ref(sc, from), marks.ref(sc, to)
  local at = midi.at_of(sc, frame, start)
  local kept: {Mark} = {}
  for _, mk in ipairs(sc.marks or {}) do
    local other = signs.of_mark(mk as signs.Mark)
    local same = other
      and (other == sign or sign.ladder ~= nil and other.ladder == sign.ladder)
      and (mk.staff == nil or mk.staff == id)
      and midi.at_of(sc, frame, mk.from) == at
    if not same then
      kept[#kept + 1] = mk
    end
  end
  kept[#kept + 1] = {
    id = D.id(sc, "k"),
    kind = sign.mark,
    value = sign.mark ~= "slur" and (sign.text or sign.name) or nil,
    staff = sign.mark ~= "hairpin" and id or nil,
    from = start,
    to = finish,
  }
  sc.marks = kept
end

--- Write the line that a command names, or take the lines of the stretch away with
--- `off`.
function M.line(ctx: Context)
  if not W.need_clip() or view:readonly() then
    return
  end
  local text, count = counted(ctx)
  local staff = view:cursor_staff()
  if text == "off" then
    local from, to, ranged = W.span(ctx)
    local gone = 0
    view:write(
      function(sc: Score): boolean gone = clear_lines(sc, staff, from, ranged and to or from + EPS); return gone > 0 end
    )
    paw.notify(gone == 0 and "no line here" or plural(gone, "line") .. " taken away")
    return
  end
  local sign = signs.named(text, "span")
  if not sign then
    unknown(text, "span")
    return
  end
  local from, to = stretch(ctx, sign, count)
  if not from then
    paw.notify(sign.words[1] .. " goes from a note to a later one, and there is none", "warn")
    return
  end
  view:write(function(sc: Score): boolean put_line(sc, sign, staff, from, to); return true end)
  local name = sign.words[#sign.words[1] > 1 and 1 or 2]
  paw.notify(name .. " over " .. string.format("%g", to - from) .. (to - from == 1 and " beat" or " beats"))
end

view.command(
  "notation.sign",
  function(ctx: Context) M.sign(ctx) end,
  {
    range = true,
    raw = true,
    complete = signs.candidates("note"),
    desc = "A sign on the chord under the cursor, or on each chord of the range: `notation.sign up` (an up bow), `f3` (a finger), `breath`, `fall`; `count=4` for the next four chords, `off` takes the signs away",
  }
)
view.command(
  "notation.line",
  M.line,
  {
    range = true,
    raw = true,
    complete = signs.candidates("span"),
    desc = "A line of the staff over the range, or to the end of the bar: `notation.line 8va`, `ped`, `gliss`, `tr~`; `count=4` over the next four chords, `off` takes the lines away",
  }
)
view.command(
  "notation.orn",
  function(ctx: Context) M.sign(ctx, {ornament = true, breath = true}) end,
  {
    range = true,
    raw = true,
    complete = signs.candidates("note", {ornament = true, breath = true}),
    desc = "An ornament or a pause on the chord or the range: `tr`, `mordent`, `prall`, `turn`, `fermata`, `trem`, `breath`, `off`",
  }
)

for _, name in ipairs({"notation.sign", "notation.orn"}) do
  paw.commands.get(name).items = true
end

return M
