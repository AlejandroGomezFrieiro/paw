--- The table of the signs of a score. A sign is one row
--- (`notation.signs`): its words, its place, its form on the page and
--- in cells, its MusicXML and LilyPond, and what it plays. The commands,
--- the popovers, the page, the cells, the import and the export read the
--- rows, so a new sign is a new row, and no other file names one.
---
--- A sign is kept in one of these places:
---
---   note    a key of `event.art` of its chord. Its value is true, a text (a
---           finger) or a number (the strokes of a tremolo), or a table
---           `{ value, away }` when the sign is moved from its place.
---   beat    a mark of a staff `{ kind, value, from, staff }`
---   span    a mark of a staff `{ kind, value, from, to, staff }`
---   bar     a sign at a barline, which all staves share
---   staff   a sign of a whole staff
---
--- The table is a registry of paw, so an extension adds rows with
--- `signs.registry:put(name, row)`. A row that goes leaves the data of its
--- signs: `unknown` gives the row that stands in for it.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local type Registry = require("paw.registry")

--- Where a sign belongs.
local enum Place
  "note"
  "beat"
  "span"
  "bar"
  "staff"
end

--- Where the page and the cells draw a sign: on the free side of a head,
--- over the staff, on the stem, beside a chord as an arpeggio, in place of the
--- head, right or left of the head, in the gap after the note, as a dynamic,
--- as words, as a line of a staff, as a line between two notes, or as a slur.
local enum At
  "near"
  "over"
  "stem"
  "roll"
  "head"
  "after"
  "before"
  "gap"
  "dynamic"
  "words"
  "line"
  "slope"
  "slur"
end

local enum Stroke
  "dashed"
  "solid"
  "wiggle"
  "none"
end

local enum Side
  "above"
  "below"
end

--- What a sign plays, in one of seven ways. `nothing` says that a sign is for the
--- reader only.
local enum Way
  "notes"
  "curve"
  "controller"
  "tempo"
  "articulation"
  "makes"
  "nothing"
end

--- The form of a sign on the page. Glyphs are names of SMuFL, and sizes are in
--- staff spaces.
local record Page
  at: At
  --- The glyph. Of a sign near its head, the name without `Above` or `Below`.
  --- Of a line, the glyph at its start.
  glyph: string
  --- The glyph at the end of a line.
  stop: string
  --- The heads of a quarter, a half and a whole.
  heads: {string}
  --- The start of the name of the glyphs that draw a value, one for each digit.
  digits: string
  --- The glyph of each value, for a sign whose value is a number.
  values: {string}
  --- The words at the start of a line, or of a sign of words.
  text: string
  stroke: Stroke
  --- A line ends with a hook to its staff.
  hook: boolean
  side: Side
  --- The place from the staff among the signs of one chord, the nearest first.
  order: number
  --- The sign is drawn at the last of the notes that a tie joins.
  late: boolean
  --- A sign near its head that is too tall for a space of the staff.
  outside: boolean
  --- An arpeggio: 1 with an arrow up, -1 with an arrow down.
  arrow: integer
  --- An arpeggio that is a bracket: the notes together.
  bracket: boolean
end

--- The form of a sign in cells, and with `ascii`. `{}` stands for its value.
local record Cell
  sign: string
  ascii: string
  --- The head of a half or a whole, and the two rows of a head that is
  --- between two lines.
  hollow: string
  ascii_hollow: string
  space: {string}
  --- A line: what fills it, and its end.
  fill: string
  stop: string
  ascii_fill: string
  ascii_stop: string
end

--- The MusicXML of a sign.
local record Xml
  --- The element that holds it: `articulations`, `technical`, `ornaments`,
  --- `notations`, `note` or `dynamics` for a sign on a note or a beat,
  --- and `direction` for a line of a staff.
  parent: string
  element: string
  --- Its attributes as text, those of the start for a line.
  attributes: string
  --- The attributes of the end of a line.
  stop: string
  --- What the element holds. `{}` stands for the value.
  text: string
  --- Other elements that are read as this sign with nothing lost, and those
  --- that it is only the nearest sign to.
  also: {string}
  near: {string}
  --- The sign for an element whose attributes or text agree with no row. The
  --- type of a line must agree.
  any: boolean
  --- An element beside this one, under the same parent.
  with: string
end

--- The LilyPond of a sign: what is before and after its note, and for a line
--- before and after the note of its end. `{}` stands for the value.
local record Lily
  before: string
  after: string
  stop_before: string
  stop_after: string
  values: {string}
end

--- What a sign plays.
local record Plays
  way: Way
  --- How long the note sounds, of its written length.
  gate: number
  --- The part of `gate` that comes first when a note has two such signs.
  first: integer
  --- What an accent adds to the velocity.
  push: integer
  --- The velocity of a dynamic from here on.
  level: integer
  --- A dynamic of one moment: what it adds to the velocity, or the velocity.
  add: integer
  moment: integer
  --- The dynamic that holds after a dynamic of one moment.
  after: string
  --- A dynamic of no sound: a hairpin to it ends in a circle.
  silence: boolean
  --- The controller that a line holds down.
  controller: integer
  --- The articulation of the instrument.
  articulation: string
end

--- The values that a sign can have.
local record Value
  --- A number from `least` to `most`.
  least: integer
  most: integer
  --- The value when none is typed.
  usual: integer
  --- The value is a text of digits, one for each note.
  digits: boolean
end

--- A dynamic of one moment (`Plays`).
local record Moment
  add: integer
  level: integer
  after: string
end

--- Where a sign is kept that is not in the usual place.
local record Keep
  --- The field of the event, and its value (an arpeggio).
  field: string
  value: string
end

local record Sign
  --- The key of the row.
  name: string
  place: Place
  --- The filter of a popover that lists it.
  family: string
  --- What a person types, the usual word first.
  words: {string}
  --- What a person types with a value: a pattern with one capture.
  pattern: string
  --- What the completion and `K` say.
  says: string
  --- The signs of one ladder exclude each other, and `+` `-` go along it.
  ladder: string
  --- A key of the view that writes the sign at once.
  key: string
  value: Value
  keep: Keep
  --- The kind of the mark, and its value when it is not the name.
  mark: string
  text: string
  page: Page
  cell: Cell
  xml: Xml
  lily: Lily
  plays: Plays
  --- A line: how many octaves higher the notes sound than they are written.
  octaves: integer
  --- Its place in the table, which `put` writes.
  serial: integer
  --- True for the row that stands in for a row that is gone.
  gone: boolean
end

--- The value of a sign that is moved from its usual place.
local record Moved
  value: boolean | string | number
  away: integer
end

--- A value of `event.art`.
local type Kept = boolean | string | number | Moved

--- A sign that a chord shows.
local record Shown
  sign: Sign
  value: string
  away: integer
end

--- What this module reads of an event of the score, or of its layout.
local record Event
  art: {string: Kept}
  arpeggio: string | number
  detached: boolean
  late: {string: Kept}
  shown: {Shown}
  shown_art: {string: Kept}
  shown_late: {string: Kept}
end

--- What this module reads of a mark.
local record Mark
  kind: string
  value: string
end

local record Candidate
  text: string
  desc: string
end

--- An element of a MusicXML file.
local record Element
  name: string
  text: string
  attr: {string: string}
end

local record S
  type Sign = Sign
  type Shown = Shown
  type Event = Event
  type Mark = Mark
  type Plays = Plays
  type Xml = Xml
  type Kept = Kept
  type Place = Place
  type Candidate = Candidate
  registry: Registry.Registry<Sign>
  --- The kinds of mark that hold signs.
  KINDS: {string: boolean}
  --- The sign of a detached note that no mark was written for.
  DETACHED: string
  --- What the rows play, by the name of the sign: the velocity of a dynamic,
  --- a dynamic of one moment, and what an accent adds.
  levels: {string: integer}
  moments: {string: Moment}
  pushes: {string: integer}
end

S.levels, S.moments, S.pushes = {}, {}, {}
S.KINDS = {dynamic = true, hairpin = true, slur = true, technique = true, line = true}

--- What is made from the rows, and thrown away when a row changes.
local record Index
  list: {Sign}
  word: {string: Sign}
  mark: {string: Sign}
  element: {string: {Sign}}
  ladder: {string: {Sign}}
  kept: {string: Sign}
  elements: {string: boolean}
end
local index: Index
local serial = 0
local gone: {string: Sign} = {}

S.registry = (paw.registry as Registry).new(
  "signs",
  "signs of the score",
  {
    label = function(key: string, sign: Sign): string return key .. ": " .. sign.says end,
    changed = function(key: string, sign: Sign)
      index = nil
      local plays = sign and sign.plays
      local sudden = plays and (plays.after ~= nil or plays.add ~= nil or plays.moment ~= nil)
      S.levels[key] = plays and plays.level
      S.pushes[key] = plays and plays.push
      S.moments[key] = sudden and {add = plays.add, level = plays.moment, after = plays.after} or nil
    end,
  }
)

--- Add a row to the table, or put one in the place of another.
function S.put(name: string, sign: Sign)
  serial = serial + 1
  sign.name, sign.serial = name, sign.serial or serial
  S.registry:put(name, sign)
end

--- Add rows that hold their own names.
function S.rows(list: {Sign})
  for _, sign in ipairs(list) do
    S.put(sign.name, sign)
  end
end

local function by_serial(a: Sign, b: Sign): boolean
  return a.serial < b.serial
end

local function mark_key(kind: string, value: string): string
  return kind .. ":" .. value
end

local function build(): Index
  local out: Index = {list = {}, word = {}, mark = {}, element = {}, ladder = {}, kept = {}, elements = {}}
  for name, sign in pairs(S.registry:entries()) do
    if not sign.serial then
      serial = serial + 1
      sign.serial = serial
    end
    sign.name = name
    out.list[#out.list + 1] = sign
  end
  table.sort(out.list, by_serial)
  for _, sign in ipairs(out.list) do
    for _, word in ipairs(sign.words) do
      local key = mark_key(sign.place, word:lower())
      out.word[key] = out.word[key] or sign
    end
    if sign.mark then
      out.mark[mark_key(sign.mark, sign.text or sign.name)] = sign
    end
    if sign.ladder then
      out.ladder[sign.ladder] = out.ladder[sign.ladder] or {}
      table.insert(out.ladder[sign.ladder], sign)
    end
    if sign.keep then
      out.kept[mark_key(sign.keep.field, sign.keep.value)] = sign
    end
    if sign.xml then
      local names = {sign.xml.element}
      for _, other in ipairs(sign.xml.also or {}) do
        names[#names + 1] = other
      end
      for _, other in ipairs(sign.xml.near or {}) do
        names[#names + 1] = other
      end
      for _, element in ipairs(names) do
        out.elements[element] = true
        local key = mark_key(sign.xml.parent, element)
        out.element[key] = out.element[key] or {}
        table.insert(out.element[key], sign)
      end
      if sign.xml.with then
        out.elements[sign.xml.with] = true
      end
    end
  end
  return out
end

local function rows(): Index
  index = index or build()
  return index
end

--- The row that stands in for one that is gone: the sign shows its name.
function S.unknown(name: string): Sign
  gone[name] = gone[name]
    or {
      name = name,
      gone = true,
      place = "note",
      family = "gone",
      words = {name},
      says = "a sign with no row: the extension that adds it is not loaded",
      page = {at = "over", order = 99},
      cell = {sign = name, ascii = name},
      plays = {way = "nothing"},
      serial = math.huge as integer,
    }
  return gone[name]
end

--- The row of a name, or nil.
function S.get(name: string): Sign
  return S.registry:get(name)
end

--- Every row, in the order of the table: of the places and the families
--- given, or all.
function S.list(places?: {Place: boolean}, families?: {string: boolean}): {Sign}
  local out: {Sign} = {}
  for _, sign in ipairs(rows().list) do
    if (not places or places[sign.place]) and (not families or families[sign.family]) then
      out[#out + 1] = sign
    end
  end
  return out
end

--- The rows that have a key of the view, in the order of the table.
function S.with_key(): {Sign}
  local out: {Sign} = {}
  for _, sign in ipairs(rows().list) do
    if sign.key then
      out[#out + 1] = sign
    end
  end
  return out
end

--- The value that a sign has when none is typed, as text, or nil.
local function usual(sign: Sign): string
  return sign.value and sign.value.usual and tostring(sign.value.usual) or nil
end

--- The row that a person typed, and its value as text, or nil. `families`
--- keeps the search to the filter of a popover.
function S.named(typed: string, place: Place, families?: {string: boolean}): Sign, string
  local text = typed:lower()
  local sign = rows().word[mark_key(place, text)]
  if sign and (not families or families[sign.family]) then
    return sign, usual(sign)
  end
  for _, row in ipairs(rows().list) do
    if row.place == place and row.pattern and (not families or families[row.family]) then
      local value = text:match(row.pattern)
      if value then
        return row, value
      end
    end
  end
  return nil, nil
end

--- Whether a word of a text starts with `start`.
local function has_word(text: string, start: string): boolean
  for word in text:lower():gmatch("%S+") do
    if word:sub(1, #start) == start then
      return true
    end
  end
  return false
end

--- The completion of a popover over the rows of a place (and of some families):
--- those with a word that starts with what is typed.
function S.candidates(place: Place, families?: {string: boolean}): function(string): {Candidate}
  return function(typed: string): {Candidate}
    local text = typed:lower():match("^%s*(.-)%s*$")
    local first: {Candidate} = {}
    local rest: {Candidate} = {}
    for _, sign in ipairs(S.list({[place] = true}, families)) do
      local mine = {text = sign.words[1], desc = sign.says}
      if sign.words[1]:sub(1, #text) == text then
        first[#first + 1] = mine
      elseif has_word(table.concat(sign.words, " ") .. " " .. sign.says .. " " .. sign.family, text) then
        rest[#rest + 1] = mine
      end
    end
    for _, candidate in ipairs(rest) do
      first[#first + 1] = candidate
    end
    if ("off"):sub(1, #text) == text then
      first[#first + 1] = {text = "off", desc = "take them away here"}
    end
    return first
  end
end

--- The dynamics that hold until the next one, in the order of the table.
function S.holding(): {string}
  local out: {string} = {}
  for _, sign in ipairs(rows().list) do
    if sign.plays.level or sign.plays.after then
      out[#out + 1] = sign.name
    end
  end
  return out
end

--- The signs of a ladder, the lowest first.
function S.ladder(name: string): {Sign}
  return rows().ladder[name] or {}
end

--- The sign `by` steps up the ladder of a sign, or nil at its end.
function S.step(sign: Sign, by: integer): Sign
  local ladder = S.ladder(sign.ladder)
  for i, other in ipairs(ladder) do
    if other == sign then
      return ladder[i + by]
    end
  end
  return nil
end

-- Signs of a chord -----------------------------------------------------------------------------

--- The value and the distance of a sign as `event.art` keeps it.
local function read(kept: Kept): string, integer
  local away = 0
  if kept is Moved then
    kept, away = kept.value, kept.away or 0
  end
  if kept is boolean then
    return nil, away
  end
  return tostring(kept), away
end

--- What `event.art` keeps for a value and a distance.
local function written(sign: Sign, value: string, away: integer): Kept
  local kept: boolean | string | number = true
  if sign.value and value then
    kept = sign.value.digits and value or math.floor(tonumber(value))
  end
  if away and away ~= 0 then
    return {value = kept, away = away}
  end
  return kept
end

local function by_order(a: Shown, b: Shown): boolean
  local x, y = a.sign.page.order or 50, b.sign.page.order or 50
  if x ~= y then
    return x < y
  end
  return a.sign.serial < b.sign.serial or (a.sign.serial == b.sign.serial and a.sign.name < b.sign.name)
end

local function add(out: {Shown}, name: string, kept: Kept)
  local sign = S.get(name) or S.unknown(name)
  local value, away = read(kept)
  out[#out + 1] = {sign = sign, value = value or usual(sign), away = away}
end

--- The signs that an event of the score has, the nearest to the staff first. An
--- arpeggio is one of them.
function S.of(ev: Event): {Shown}
  local out: {Shown} = {}
  for name, kept in pairs(ev.art or {}) do
    if kept then
      add(out, name, kept)
    end
  end
  local arpeggio = ev.arpeggio
  local kept = arpeggio is string and rows().kept[mark_key("arpeggio", arpeggio)]
  if kept then
    out[#out + 1] = {sign = kept, away = 0}
  end
  if ev.detached and not (ev.art and ev.art[S.DETACHED]) then
    add(out, S.DETACHED, true)
  end
  table.sort(out, by_order)
  return out
end

local NONE: {Shown} = {}

--- Whether an event of a layout draws a sign, which most do not.
function S.drawn(ev: Event): boolean
  return ev.art ~= nil or ev.late ~= nil or ev.detached == true or ev.arpeggio ~= nil
end

--- The signs that an event of a layout draws, the nearest to the staff first: a sign
--- that waits for the last of tied notes is on that one (`ev.late`).
function S.shown(ev: Event): {Shown}
  if not ev.art and not ev.late and not ev.detached then
    return NONE
  end
  if ev.shown and ev.shown_art == ev.art and ev.shown_late == ev.late then
    return ev.shown
  end
  local out: {Shown} = {}
  for name, kept in pairs(ev.art or {}) do
    local sign = S.get(name)
    if kept and not (sign and sign.page.late) then
      add(out, name, kept)
    end
  end
  if ev.detached and not (ev.art and ev.art[S.DETACHED]) then
    add(out, S.DETACHED, true)
  end
  for name, kept in pairs(ev.late or {}) do
    add(out, name, kept)
  end
  table.sort(out, by_order)
  ev.shown, ev.shown_art, ev.shown_late = out, ev.art, ev.late
  return out
end

--- The signs of an event that wait for the last of its tied notes, or nil.
function S.late(ev: Event): {string: Kept}
  local out: {string: Kept}
  for name, kept in pairs(ev.art or {}) do
    local sign = kept and S.get(name)
    if sign and sign.page.late then
      out = out or {}
      out[name] = kept
    end
  end
  return out
end

--- How much of its written length a note with these signs sounds, or nil when
--- none of them says.
function S.gate(art: {string: Kept}): number
  local gate: number = nil
  local first = math.huge
  for name, kept in pairs(art or {}) do
    local sign = kept and S.get(name)
    local plays = sign and sign.plays
    if plays and plays.gate and plays.first < first then
      gate, first = plays.gate, plays.first
    end
  end
  return gate
end

--- Whether an event of the score has a sign, with a value when one is given.
function S.has(ev: Event, sign: Sign, value?: string): boolean
  if sign.keep then
    return ev.arpeggio == sign.keep.value
  end
  local kept = ev.art and ev.art[sign.name]
  if not kept then
    return false
  end
  return value == nil or (read(kept) or usual(sign)) == value
end

--- Put a sign on an event of the score, in place of the others of its ladder,
--- or take it away with `on` false. A value and a distance that are not given
--- stay as they are.
function S.set(ev: Event, sign: Sign, on: boolean, value?: string, away?: integer)
  if sign.keep then
    ev.arpeggio = on and sign.keep.value or nil
    return
  end
  local art: {string: Kept} = {}
  for name, kept in pairs(ev.art or {}) do
    local other = S.get(name)
    local excluded = on and sign.ladder and other and other.ladder == sign.ladder
    if name ~= sign.name and not excluded then
      art[name] = kept
    end
  end
  if on then
    local was_value, was_away = read(ev.art and ev.art[sign.name])
    if not (ev.art and ev.art[sign.name]) then
      was_value, was_away = nil, 0
    end
    art[sign.name] = written(sign, value or was_value, away or was_away)
  end
  ev.art = next(art) and art or nil
end

--- Put a sign that a file has on an event, beside the others that it has. The
--- digits of a sign with one for each note come after those that are there.
function S.keep(ev: Event, sign: Sign, value: string)
  if sign.keep then
    ev.arpeggio = ev.arpeggio or sign.keep.value
    return
  end
  local was = sign.value and sign.value.digits and ev.art and ev.art[sign.name]
  ev.art = ev.art or {}
  ev.art[sign.name] = written(sign, was and tostring((read(was))) .. value or value, 0)
end

--- The names of the signs of notes that a chord carries, for a message and for `:select`.
function S.names(art: {string: Kept}): {string}
  local out: {string} = {}
  for name, on in pairs(art or {}) do
    if on then
      out[#out + 1] = name
    end
  end
  table.sort(out)
  return out
end

--- The arpeggio of a name that the notes keep (`up`, `down`), or nil.
function S.arpeggio(value: string): Sign
  return value and rows().kept[mark_key("arpeggio", value)] or nil
end

-- Signs of a staff -----------------------------------------------------------------------------

--- The row of a mark of the score or of its layout, or nil for a mark that
--- is no sign (a text, a tempo). A line or a dynamic with no row has the row
--- of `unknown`.
function S.of_mark(mk: Mark): Sign
  local kind, value = mk.kind, mk.value
  if kind == "dyn" then
    kind = "dynamic"
  elseif kind == "cresc" or kind == "dim" then
    kind, value = "hairpin", kind
  elseif kind == "slur" then
    value = kind
  end
  if not S.KINDS[kind] then
    return nil
  end
  local sign = rows().mark[mark_key(kind, tostring(value))]
  if sign or kind == "technique" then
    return sign
  end
  return S.unknown(tostring(value))
end

--- A line of a layout, in beats.
local record Line
  kind: string
  staff: integer
  at: number
  to: number
  sign: Sign
end

local record Measure
  marks: {Line}
end

local record Layout
  measures: {Measure}
end

local lines_of = setmetatable({} as {Layout: {Line}}, {__mode = "k"})

--- The lines of all staves of a layout, by their starts.
function S.lines(layout: Layout): {Line}
  local lines = lines_of[layout]
  if not lines then
    lines = {}
    for _, m in ipairs(layout.measures) do
      for _, mk in ipairs(m.marks or {}) do
        if mk.kind == "line" then
          lines[#lines + 1] = mk
        end
      end
    end
    lines_of[layout] = lines
  end
  return lines
end

--- How many octaves higher than written the notes of a staff sound at a beat
--- of a layout: 0 with no octave line there.
function S.octaves(layout: Layout, staff: integer, beat: number): integer
  for _, mk in ipairs(S.lines(layout)) do
    if mk.sign.octaves and mk.staff == staff and beat >= mk.at - 1e-6 and beat < mk.to - 1e-6 then
      return mk.sign.octaves
    end
  end
  return 0
end

-- Text -----------------------------------------------------------------------------------------

--- A form of a row with its value in it.
function S.filled(form: string, value: string): string
  if not value then
    return form
  end
  return (form:gsub("{}", function(): string return value or "" end))
end

--- A sign of a chord in cells.
function S.cell(shown: Shown, ascii: boolean, hollow?: boolean): string
  local cell = shown.sign.cell
  local form = ascii and (hollow and cell.ascii_hollow or cell.ascii) or hollow and cell.hollow or cell.sign
  return S.filled(form, shown.value)
end

--- What `K` says of what a sign plays.
local WAYS: {Way: string} = {
  notes = "changes how loud or how long the notes play",
  curve = "a curve of loudness",
  controller = "a controller, down along the line",
  tempo = "the time waits here",
  articulation = "an articulation of the instrument",
  makes = "plays more notes than are written",
  nothing = "for the reader: plays nothing",
}

--- A sign in lines, for `K`: what it is, its value, what it plays, and its keys.
function S.describe(sign: Sign, value?: string, away?: integer): {string}
  local out = {sign.says .. (sign.value and value and (": " .. value) or "")}
  local plays = sign.plays
  if plays.level then
    out[#out + 1] = "notes from here play at velocity " .. plays.level
  elseif plays.gate then
    out[#out + 1] = string.format("sounds %d%% of the written length", math.floor(plays.gate * 100 + 0.5))
  elseif plays.push then
    out[#out + 1] = string.format("louder by %d", plays.push)
  else
    out[#out + 1] = WAYS[plays.way]
  end
  if away and away ~= 0 then
    out[#out + 1] = string.format("%d half spaces from its usual place", away)
  end
  return out
end

-- MusicXML -------------------------------------------------------------------------------------

--- The attributes of a text such as `type="down" size="8"`.
local function attributes(text: string): {string: string}
  local out: {string: string} = {}
  for key, value in (text or ""):gmatch('([%w%-]+)="([^"]*)"') do
    out[key] = value
  end
  return out
end

--- The text of an element, with nothing for the usual one.
local function said_by(text: string): string
  local said = (text or ""):match("^%s*(.-)%s*$")
  return said == "normal" and "" or said
end

--- How well an element of a file agrees with a row: nil when it says something
--- else, and more for each thing that both say.
local function agrees(sign: Sign, element: Element): integer
  local score = 0
  for key, value in pairs(attributes(sign.xml.attributes)) do
    local said = element.attr[key]
    if said and said ~= value then
      return nil
    end
    score = score + (said and 10 or -1)
  end
  local text = said_by(element.text)
  local own = sign.xml.text
  if own and own:find("{}", 1, true) then
    return score
  end
  if text ~= "" and own and said_by(own) ~= text then
    return nil
  end
  return score + (said_by(own) == text and 10 or 0)
end

--- The row of an element of MusicXML under `parent`, its value, and whether
--- the row is only the nearest one, or nil when no row has the element.
function S.read(parent: string, element: Element): Sign, string, boolean
  local best: Sign = nil
  local usual_one: Sign = nil
  local most = -math.huge
  for _, sign in ipairs(rows().element[mark_key(parent, element.name)] or {}) do
    local score = agrees(sign, element)
    if score and score > most then
      best, most = sign, score
    end
    local kind = attributes(sign.xml.attributes).type
    local other_line = sign.place == "span" and element.attr.type and element.attr.type ~= kind
    usual_one = usual_one or sign.xml.any and not other_line and sign or nil
  end
  local sign = best or usual_one
  if not sign then
    return nil
  end
  local near = best == nil
  for _, other in ipairs(sign.xml.near or {}) do
    near = near or other == element.name
  end
  local value: string = nil
  if sign.value then
    value = (element.text or ""):match("%d+")
    local number = tonumber(value)
    if sign.value.digits then
      near, value = near or value == nil, value or usual(sign)
    elseif not number or number < sign.value.least or number > sign.value.most then
      near, value = near or number ~= nil, usual(sign)
    end
  end
  return sign, value, near
end

--- Whether a row has an element of MusicXML.
function S.reads(name: string): boolean
  return rows().elements[name] == true
end

--- The element of a sign as MusicXML. `more` is attributes beside those of
--- its row, and `stop` gives the end of a line.
function S.xml(sign: Sign, value?: string, more?: string, stop?: boolean): string
  local own = stop and sign.xml.stop or sign.xml.attributes
  local head = "<" .. sign.xml.element .. (own and (" " .. own) or "") .. (more and more ~= "" and (" " .. more) or "")
  local text = not stop and sign.xml.text
  if not text or text == "" then
    return head .. "/>"
  end
  return head .. ">" .. S.filled(text, value) .. "</" .. sign.xml.element .. ">"
end

--- The elements of the signs of a chord in the `<notations>` of its note `i` of
--- `count`, the lowest first, and its `<notehead>` or nil. A sign goes on the
--- first note, but an arpeggio and a head go on each, and digits one on each.
function S.notations(ev: Event, i: integer, count: integer): {string}, string
  local parents: {string} = {}
  local held: {string: {string}} = {}
  local head: string = nil
  local list = S.of(ev)
  for _, shown in ipairs(list) do
    local sign = shown.sign
    local digits = sign.value and sign.value.digits and (shown.value or "")
    local values: {string} = {}
    if digits then
      for digit in digits:sub(i, i == count and -1 or i):gmatch(".") do
        values[#values + 1] = digit
      end
    elseif i == 1 or sign.keep then
      values[1] = shown.value or ""
    end
    if sign.xml and sign.xml.parent == "note" then
      head = S.xml(sign, shown.value)
    elseif sign.xml then
      for _, value in ipairs(values) do
        local parent = sign.xml.parent
        if not held[parent] then
          held[parent] = {}
          parents[#parents + 1] = parent
        end
        table.insert(held[parent], S.xml(sign, value))
      end
    end
  end
  local out: {string} = {}
  for _, parent in ipairs(parents) do
    local inside = table.concat(held[parent])
    out[#out + 1] = parent == "notations" and inside or "<" .. parent .. ">" .. inside .. "</" .. parent .. ">"
  end
  return out, head
end

--- The `<dynamics>` of a dynamic mark. One with no row says its name.
function S.dynamics(mk: Mark): string
  local sign = S.of_mark(mk)
  local inside = sign.xml and S.xml(sign)
    or "<other-dynamics>" .. sign.name:gsub("&", "&amp;"):gsub("<", "&lt;") .. "</other-dynamics>"
  return "<dynamics>" .. inside .. "</dynamics>"
end

-- LilyPond -------------------------------------------------------------------------------------

--- What a sign of a chord writes before and after its note in LilyPond: its
--- words over the note when its row gives nothing.
function S.lily(sign: Sign, value: string): string, string
  local lily = sign.lily
  if not lily then
    return "", '^"' .. sign.words[1] .. '"'
  end
  local after = lily.values and lily.values[tonumber(value) as integer] or lily.after or ""
  return S.filled(lily.before or "", value), S.filled(after, value)
end

return S
