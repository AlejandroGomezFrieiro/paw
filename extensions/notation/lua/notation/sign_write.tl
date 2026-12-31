--- The commands that write a sign of `notation.signs` by its name: on chords
--- (`:notation.sign`), on lines of a staff (`:notation.line`), and
--- the filters of the same table that have a letter of their own (`:notation.orn`).
--- A popover, a key and the command line all come here.
---
--- A command takes a range or a selection, else the chord at the cursor. With
--- `count=3` at its end it goes over the next three chords, and with `staff=2`
--- a slide or a slur ends on that staff. It writes a sign that is there already
--- once more with nothing changed, so a change can be repeated with `.`, and
--- `off` takes away. A sign that a rest can have goes on the rest at the cursor.
---
--- It loads after `notation.write` and `notation.marks`, which are in Lua.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local signs = require("notation.signs")

local type Sign = signs.Sign
local type Shown = signs.Shown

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
  voice: integer
  from: Ref
  to: Ref
  to_staff: string
  grace: boolean
  set: signs.Setting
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
  kind: string
  voice: integer
  start: number
  length: number
  measure: integer
  source: Source
end

local record Measure
  staves: {{Event}}
end

local record Layout
  measures: {Measure}
end

local record View
  beat: number
  voice: integer
  layout: function(View): Layout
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
  write: function(sign: Sign, set: signs.Setting, ids: {string}, want: boolean): boolean
  clear: function(families: {string: boolean}, ids: {string}): integer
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

local EPS = 1e-6

local record M
  sign: function(Context, scope?: signs.Scope)
  line: function(Context)
end

--- The text of a command without the options at its end (`count=3`,
--- `staff=2`), and the options.
local function options(ctx: Context): string, {string: integer}
  local out: {string: integer} = {}
  local text, found = W.words(ctx), 1
  while found > 0 do
    text, found = text:gsub(
      "%s*(%l+)=(%d+)$",
      function(name: string, number: string): string out[name] = math.floor(tonumber(number)); return "" end
    )
  end
  return text, out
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

--- The events of a staff of the layout, in time.
local function events_of(staff: integer, kind: string): {Event}
  local out: {Event} = {}
  for _, m in ipairs(view:layout().measures) do
    for _, ev in ipairs(m.staves[staff] or {}) do
      if ev.kind == kind then
        out[#out + 1] = ev
      end
    end
  end
  return out
end

--- The rests that a command works on: those of its range, else the one at the
--- cursor.
local function rests(ctx: Context): {Event}
  local from, to, ranged = W.span(ctx)
  local out: {Event} = {}
  for _, ev in ipairs(events_of(view:cursor_staff(), "rest")) do
    local here = ranged and ev.start >= from - EPS and ev.start < to - EPS
      or not ranged and view.beat >= ev.start - EPS and view.beat < ev.start + ev.length - EPS
    if here and (ev.voice or 1) == (view.voice or 1) then
      out[#out + 1] = ev
    end
  end
  return out
end

--- Where the signs of each popover go, for a message.
local record Door
  scope: signs.Scope
  where: string
end
local DOORS: {Door} = {
  {scope = signs.NOTE, where = "\\a, :notation.sign"},
  {scope = signs.LINE, where = "\\L, :notation.line"},
  {scope = signs.DYNAMIC, where = "\\d, :notation.dyn or \\p, :notation.tech"},
  {scope = signs.TECHNIQUE, where = "\\d, :notation.dyn or \\p, :notation.tech"},
}

--- Say that no sign of a scope has this name: what its values can be, where a sign
--- that has the name goes, or the nearest name.
local function unknown(text: string, scope: signs.Scope, why: string)
  if text == "" then
    paw.notify("which sign? <Tab> lists them", "warn")
    return
  elseif why then
    paw.notify(why, "warn")
    return
  end
  for _, door in ipairs(DOORS) do
    if signs.named(text, door.scope) then
      paw.notify("`" .. text .. "` goes with " .. door.where, "warn")
      return
    end
  end
  local nearest = signs.nearest(text, scope)
  if nearest then
    paw.notify("`" .. text .. "` is no sign: the nearest is " .. nearest, "warn")
    return
  end
  paw.notify("`" .. text .. "` is no sign for this place: <Tab> lists them", "warn")
end

--- A name with its count: "3 chords".
local function plural(count: integer, name: string): string
  return count .. " " .. name .. (count == 1 and "" or "s")
end

--- Put a sign on rests, as marks of their staff, or take the signs of the rests
--- away with no sign. Returns how many changed.
local function on_rests(list: {Event}, shown: Shown): integer
  local count = 0
  local voice = view.voice or 1
  view:write(
    function(sc: Score): boolean
      local frame = D.frame(sc)
      local staff = (sc.staves[view:cursor_staff()] or sc.staves[1]).id
      local places: {integer: boolean} = {}
      for _, ev in ipairs(list) do
        places[midi.at_of(sc, frame, (marks.ref(sc, ev.start)))] = true
      end
      local kept: {Mark} = {}
      for _, mk in ipairs(sc.marks) do
        local here = mk.kind == "sign" and mk.staff == staff and (mk.voice or 1) == voice
        local other = here and signs.of_mark(mk as signs.Mark)
        local same = other
          and places[midi.at_of(sc, frame, mk.from)]
          and (not shown or other == shown.sign or shown.sign.ladder ~= nil and other.ladder == shown.sign.ladder)
        if same then
          count = count + 1
        else
          kept[#kept + 1] = mk
        end
      end
      if shown then
        for _, ev in ipairs(list) do
          kept[#kept + 1] = {
            id = D.id(sc, "k"),
            kind = "sign",
            value = shown.sign.name,
            staff = staff,
            voice = voice ~= 1 and voice or nil,
            set = signs.setting(shown),
            from = (marks.ref(sc, ev.start)),
          }
        end
        count = #list
      end
      sc.marks = kept
      return count > 0
    end
  )
  return count
end

--- Write the sign of a chord that a command names, or take the signs of the
--- scope away with `off`.
function M.sign(ctx: Context, scope: signs.Scope)
  if not W.need_clip() or view:readonly() then
    return
  end
  scope = scope or signs.NOTE
  local text, opts = options(ctx)
  local sign, set, why = signs.typed(text, scope)
  if not sign and text ~= "off" then
    unknown(text, scope, why)
    return
  end
  local ids: {string} = {}
  if opts.count and not W.region(ctx) then
    for i, ev in ipairs(next_chords(opts.count)) do
      ids[i] = view:tie_head(ev, ev.source)
    end
  else
    ids = W.chords(ctx)
  end
  local silent = #ids == 0 and rests(ctx) or {}
  if #silent > 0 then
    if text == "off" then
      local gone = on_rests(silent, nil)
      paw.notify(gone == 0 and "no signs here" or plural(gone, "sign") .. " taken away")
    elseif not sign.rest then
      paw.notify("a rest has no " .. sign.words[1], "warn")
    else
      local shown = signs.with(sign, set)
      paw.notify(signs.title(shown) .. " on " .. plural(on_rests(silent, shown), "rest"))
    end
    return
  end
  if #ids == 0 then
    ids = W.held(ctx)
  end
  if #ids == 0 then
    paw.notify("no chord here for a sign", "warn")
    return
  end
  if text == "off" then
    local gone = marks.clear(scope.families, ids)
    paw.notify(gone == 0 and "no signs here" or plural(gone, "sign") .. " taken away")
    return
  end
  marks.write(sign, set, ids, true)
  paw.notify(signs.title(signs.with(sign, set)) .. " on " .. plural(#ids, "chord"))
end

--- Where a line starts and ends, in beats of the clip: the range, the next
--- `count` chords, or the cursor to the end of its bar. A slide goes to the start
--- of its last chord, and from one chord to the next, which is on `staff` when
--- it ends on another one.
local function stretch(ctx: Context, sign: Sign, count: integer, staff: integer): number, number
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
    if first and staff then
      local target: Event = nil
      for _, ev in ipairs(events_of(staff, "note")) do
        local late = ranged and ev.start < to - EPS
        if ev.start > first.start + EPS and (not target or late) then
          target = ev
        end
      end
      last = target
    end
    if not first or not last or first == last then
      return nil, nil
    end
    return first.start, last.start
  end
  if count and last then
    return from, last.start + last.length
  end
  return from, to
end

--- Take away the lines, slurs and hairpins of a staff that reach into a stretch.
--- Returns how many.
local function clear_lines(sc: Score, staff: integer, from: number, to: number): integer
  local frame = D.frame(sc)
  local a, b = midi.at_of(sc, frame, (marks.ref(sc, from))), midi.at_of(sc, frame, (marks.ref(sc, to)))
  local kept: {Mark} = {}
  for _, mk in ipairs(sc.marks) do
    local s, e = midi.at_of(sc, frame, mk.from), mk.to and midi.at_of(sc, frame, mk.to)
    local sign = signs.of_mark(mk as signs.Mark)
    local mine = sign and sign.form == "span" and (mk.staff == nil or (D.staff_index(sc, mk.staff) or 1) == staff)
    local here = mine and s and e and (s < b or s <= a) and e > a
    if not here then
      kept[#kept + 1] = mk
    end
  end
  local gone = #sc.marks - #kept
  sc.marks = kept
  return gone
end

--- Put a line of a staff in the score, in place of one of its ladder, or of its
--- own kind, that starts there. Of two lines of one family the later one ends
--- the earlier one: a staff has one octave line and one pedal at a time. A slur
--- and a slide belong to the voice of the keys.
local function put_line(sc: Score, shown: Shown, staff: integer, from: number, to: number, to_staff: integer)
  local sign = shown.sign
  local frame = D.frame(sc)
  local id = (sc.staves[staff] or sc.staves[1]).id
  local start, finish = marks.ref(sc, from), marks.ref(sc, to)
  local at, stop = midi.at_of(sc, frame, start), midi.at_of(sc, frame, finish)
  local voice = sign.page.at ~= "line" and sign.mark ~= "hairpin" and view.voice or 1
  local kept: {Mark} = {}
  for _, mk in ipairs(sc.marks or {}) do
    local other = signs.of_mark(mk as signs.Mark)
    local here = other and (mk.staff == nil or mk.staff == id)
    local there = midi.at_of(sc, frame, mk.from)
    local same = here
      and there == at
      and (other == sign or sign.ladder ~= nil and other.ladder == sign.ladder)
      and (mk.voice or 1) == voice
    if not same then
      kept[#kept + 1] = mk
    end
    if here and not same and sign.page.at == "line" and other.page.at == "line" and other.family == sign.family then
      if there < at and midi.at_of(sc, frame, mk.to) > at then
        mk.to = start
      elseif there > at and there < stop then
        finish, stop = mk.from, there
      end
    end
  end
  local other_staff = to_staff and to_staff ~= staff and sc.staves[to_staff]
  kept[#kept + 1] = {
    id = D.id(sc, "k"),
    kind = sign.mark,
    value = sign.mark ~= "slur" and (sign.text or sign.name) or nil,
    set = signs.setting(shown),
    staff = sign.mark ~= "hairpin" and id or nil,
    voice = voice ~= 1 and voice or nil,
    to_staff = other_staff and other_staff.id or nil,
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
  local text, opts = options(ctx)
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
  local sign, set, why = signs.typed(text, signs.LINE)
  if not sign then
    unknown(text, signs.LINE, why)
    return
  end
  local slides = sign.page.at == "slope" or sign.page.at == "slur"
  if opts.staff and not (slides and view:layout().measures[1].staves[opts.staff]) then
    paw.notify(slides and "no staff " .. opts.staff .. " here" or sign.words[1] .. " stays on its staff", "warn")
    return
  end
  local from, to = stretch(ctx, sign, opts.count, opts.staff)
  if not from then
    paw.notify(sign.words[1] .. " goes from a note to a later one, and there is none", "warn")
    return
  end
  local shown = signs.with(sign, set)
  view:write(function(sc: Score): boolean put_line(sc, shown, staff, from, to, opts.staff); return true end)
  local there = opts.staff and " to staff " .. opts.staff or ""
  paw.notify(
    signs.title(shown)
      .. " over "
      .. string.format("%g", to - from)
      .. (to - from == 1 and " beat" or " beats")
      .. there
  )
end

view.command(
  "notation.sign",
  function(ctx: Context) M.sign(ctx) end,
  {
    range = true,
    raw = true,
    complete = signs.candidates(signs.NOTE),
    desc = "A sign on the chord under the cursor, or on each chord of the range: `notation.sign up` (an up bow), `f3` (a finger), `breath`, `fall`; `tr flat` and `fermata 2` have a value; `count=4` for the next four chords, `off` takes the signs away",
  }
)
view.command(
  "notation.line",
  M.line,
  {
    range = true,
    raw = true,
    complete = signs.candidates(signs.LINE),
    desc = "A line of the staff over the range, or to the end of the bar: `notation.line 8va`, `ped`, `gliss`, `tr~`; `count=4` over the next four chords, `staff=2` to a note of that staff, `off` takes the lines away",
  }
)
view.command(
  "notation.orn",
  function(ctx: Context) M.sign(ctx, signs.ORNAMENT) end,
  {
    range = true,
    raw = true,
    complete = signs.candidates(signs.ORNAMENT),
    desc = "An ornament or a pause on the chord or the range: `tr`, `mordent`, `prall`, `turn`, `fermata`, `trem`, `breath`, `off`",
  }
)

for _, name in ipairs({"notation.sign", "notation.orn"}) do
  paw.commands.get(name).items = true
end

return M
