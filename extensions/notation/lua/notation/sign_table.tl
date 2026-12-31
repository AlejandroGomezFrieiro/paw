--- The table of the signs of a score. A sign is one row
--- (`notation.signs`): its words, its form, what has it, its look on the page and
--- in cells, its MusicXML and LilyPond, and what it plays. The commands,
--- the popovers, the page, the cells, the import and the export read the
--- rows, so a new sign is a new row, and no other file names one.
--- `notation.sign_value` tells of the values of a sign, and
--- `notation.sign_files` of the files.
---
--- Where a sign is kept comes from its owner:
---
---   note    a key of `event.art` of its chord: true, its value, or a
---           `Setting` (a second value, a distance, the frame of a text)
---   staff   a mark of the score `{ kind, value, from, to?, staff?, to_staff?,
---           set? }`: `value` the name, `set` a `Setting`, `to` for a span,
---           `to_staff` where it ends on another staff
---   song    a mark of the song (`paw.marks`), kept once for all parts, of the
---           kind `score` with `meta.notation = { sign, set }`. A span is two
---           marks that name each other, and the song moves each of them
---           with its section (`to_song`, `in_song`).
---
--- A sign of a note that a rest can have too (`rest`) is there a mark of the
--- staff of the kind `sign`.
---
--- The table is a registry of paw, so an extension adds rows with
--- `signs.registry:put(name, row)`. A row that goes leaves the data of its
--- signs: `unknown` gives the row that stands in for it.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local values = require("notation.sign_value")
local type Registry = require("paw.registry")

--- Whether a sign is at one place or goes from one place to another.
local enum Form
  "point"
  "span"
end

--- What has a sign: a chord, the staves of a part, or the song, whose signs are
--- drawn on all staves.
local enum Owner
  "note"
  "staff"
  "song"
end

--- The rows that a popover or a command takes.
local record Scope
  form: Form
  owner: Owner
  families: {string: boolean}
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
  --- The words at the start of a line, or of a sign of words. `{}` stands for
  --- the value.
  text: string
  stroke: Stroke
  --- A line ends with a hook to its staff.
  hook: boolean
  --- A line that ends at the first beat of a bar goes over the barline to it.
  --- Without this, it ends before the barline.
  over_bar: boolean
  side: Side
  --- The place from the staff among the signs of one chord, the nearest first.
  --- Of a line, the place among all that is written outside a staff
  --- (`ORDER` of `notation.skyline`): 18 without this, next to the notes.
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

--- The form of a sign in cells, and with `ascii`. `{}` stands for its value and
--- `{2}` for its second one.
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

--- The MusicXML of a sign. In the attributes and in the text, `{}` stands for
--- the value and `{2}` for the second one.
local record Xml
  --- The element that holds it: `articulations`, `technical`, `ornaments`,
  --- `notations`, `note` or `dynamics` for a sign on a note or a beat,
  --- `direction` for a line or a text of a staff, and `barline`.
  parent: string
  element: string
  --- Its attributes as text, those of the start for a line.
  attributes: string
  --- The attributes of the end of a line.
  stop: string
  --- What the element holds.
  text: string
  --- The element after this one that holds the second value.
  second: string
  --- Other elements that are read as this sign with nothing lost, and those
  --- that it is only the nearest sign to.
  also: {string}
  near: {string}
  --- The sign for an element whose attributes or text agree with no row. The
  --- type of a line must agree.
  any: boolean
  --- An element beside this one, under the same parent.
  with: string
  --- The attributes of an element that is only on the lowest note of a chord
  --- (`low`) and on the highest one (`high`).
  low: string
  high: string
end

--- The LilyPond of a sign: what is before and after its note, and for a line
--- before and after the note of its end. `{}` stands for the value and `{2}`
--- for the second one.
local record Lily
  before: string
  after: string
  --- What takes the place of `after` when the sign has a second value.
  after_second: string
  --- What comes after the note and all that is on it: LilyPond has it as an
  --- event of its own.
  later: string
  stop_before: string
  stop_after: string
  --- What comes after the last note of a line and all that is on it.
  stop_later: string
  --- The value counts strokes, and `{}` is the note value that they stand for with
  --- the flags of the note: three strokes are 32 on a quarter and 64 on an eighth.
  strokes: boolean
end

--- The value of a sign that says how much of it is played.
local enum By
  "value"
  "second"
end

--- What a sign plays.
local record Plays
  way: Way
  --- The value that says how much: of a pause how long it holds, of a tremolo how
  --- many strokes.
  by: By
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
  form: Form
  owner: Owner
  --- The filter of a popover that lists it.
  family: string
  --- What a person types, the usual word first.
  words: {string}
  --- What a person types with a value, beside a word and the value (`trem 2`): a
  --- pattern with one capture.
  pattern: string
  --- What the completion and `K` say.
  says: string
  --- The signs of one ladder exclude each other, and `+` `-` go along it.
  ladder: string
  --- A key of the view that writes the sign at once.
  key: string
  --- The first value: `+` `-` change it, or go along the ladder when there is
  --- none.
  value: values.Value
  --- The second value: `}` `{` change it. Without one they move the sign.
  second: values.Value
  --- A rest can have the sign.
  rest: boolean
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

--- A value of `event.art`.
local type Kept = boolean | string | number | values.Setting

--- A sign that the score has, with its values as text.
local record Shown
  sign: Sign
  value: string
  second: string
  frame: values.Frame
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
  --- The marks of the signs that it has on a rest, by the name of the sign.
  rest_marks: {string: string}
end

--- What this module reads of a mark.
local record Mark
  kind: string
  value: string
  set: values.Setting
end

--- What a mark of the song (`paw.marks`) keeps of a sign: the name of its row and its
--- values. The mark at the end of a span keeps nothing.
local record SongSetting
  sign: string
  set: values.Setting
end

local record SongMeta
  notation: SongSetting
end

--- The fields of a mark of the song that notation reads and writes.
local record SongMark
  id: integer
  beat: number
  kind: string
  pair: integer
  meta: SongMeta
end

--- A sign of the song at its place: where a span ends, and the mark that keeps it.
local record InSong
  shown: Shown
  at: number
  to: number
  id: integer
end

local record Candidate
  text: string
  desc: string
end

local record S
  type Sign = Sign
  type Shown = Shown
  type Event = Event
  type Mark = Mark
  type Plays = Plays
  type Xml = Xml
  type Kept = Kept
  type Scope = Scope
  type Setting = values.Setting
  type Frame = values.Frame
  type Candidate = Candidate
  type InSong = InSong
  registry: Registry.Registry<Sign>
  --- The signs of a note, the lines of a staff, and those with a popover of
  --- their own.
  NOTE: Scope
  LINE: Scope
  DYNAMIC: Scope
  TECHNIQUE: Scope
  ORNAMENT: Scope
  --- The kinds of mark that hold signs.
  KINDS: {string: boolean}
  --- The sign of a detached note that no mark was written for.
  DETACHED: string
  --- The kind of the marks of the song that keep signs. Notation owns it
  --- (`paw.marks.kinds`), so the keys of the user on marks pass such a mark.
  SONG: string
  --- What the rows play, by the name of the sign: the velocity of a dynamic,
  --- a dynamic of one moment, and what an accent adds.
  levels: {string: integer}
  moments: {string: Moment}
  pushes: {string: integer}
end

S.levels, S.moments, S.pushes = {}, {}, {}
S.SONG = "score"
S.KINDS = {dynamic = true, hairpin = true, slur = true, technique = true, line = true, sign = true}
S.NOTE = {form = "point", owner = "note"}
S.LINE = {form = "span", owner = "staff"}
S.DYNAMIC = {form = "point", owner = "staff", families = {dynamic = true}}
S.TECHNIQUE = {form = "point", owner = "staff", families = {technique = true}}
S.ORNAMENT = {form = "point", owner = "note", families = {ornament = true, breath = true}}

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
      if sign and not sign.serial then
        serial = serial + 1
        sign.serial = serial
      end
      if sign then
        sign.name = key
      end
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

--- The key of a word in the index: a word has one sign for each form and owner.
local function word_key(form: Form, owner: Owner, word: string): string
  return form .. ":" .. owner .. ":" .. word
end

--- A word with no dot at its end, so that `pizz` is `pizz.`.
local function undotted(word: string): string
  return #word > 1 and word:gsub("%.$", "") or word
end

local function build(): Index
  local out: Index = {list = {}, word = {}, mark = {}, element = {}, ladder = {}, kept = {}, elements = {}}
  for _, sign in pairs(S.registry:entries()) do
    out.list[#out.list + 1] = sign
  end
  table.sort(out.list, by_serial)
  for _, sign in ipairs(out.list) do
    for _, word in ipairs(sign.words) do
      local key = word_key(sign.form, sign.owner, word:lower())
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
      if sign.xml.second then
        out.elements[sign.xml.second] = true
      end
    end
  end
  for _, sign in ipairs(out.list) do
    for _, word in ipairs(sign.words) do
      local key = word_key(sign.form, sign.owner, undotted(word:lower()))
      out.word[key] = out.word[key] or sign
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
      form = "point",
      owner = "note",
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

local function inside(scope: Scope, sign: Sign): boolean
  return not scope
    or sign.form == scope.form
      and sign.owner == scope.owner
      and (not scope.families or scope.families[sign.family] == true)
end

--- Every row, in the order of the table: those of a scope, or all.
function S.list(scope?: Scope): {Sign}
  local out: {Sign} = {}
  for _, sign in ipairs(rows().list) do
    if inside(scope, sign) then
      out[#out + 1] = sign
    end
  end
  return out
end

--- The rows that have an element of MusicXML under a parent.
function S.with_element(parent: string, element: string): {Sign}
  return rows().element[mark_key(parent, element)] or {}
end

--- Whether a row has an element of MusicXML.
function S.reads(name: string): boolean
  return rows().elements[name] == true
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

--- The row that has a word, or nil.
local function by_word(text: string, scope: Scope): Sign
  local known = rows().word
  local sign = known[word_key(scope.form, scope.owner, text)]
    or known[word_key(scope.form, scope.owner, undotted(text))]
  return sign and inside(scope, sign) and sign or nil
end

--- Read the values that come after the word of a sign, or nil and what they can be.
local function values_of(sign: Sign, text: string): values.Setting, string
  local first, second = sign.value, sign.second
  if first then
    local value, frame = values.parse(first, text)
    if value then
      return {value = value, frame = frame}, nil
    end
  end
  if second then
    local before, last = text:match("^(.-)%s*(%S+)$")
    local out: values.Setting = {value = values.usual(first)}
    if first and before ~= "" then
      out.value, out.frame = values.parse(first, before)
    end
    out.second = (values.parse(second, first and last or text))
    if out.second and (out.value or not first) then
      return out, nil
    end
  end
  return nil, sign.words[1] .. " takes " .. values.range(first or second)
end

--- The sign that a person typed, with its values: a word (`trill`), a word and its
--- values (`trill flat`, `fermata 2`), or a short form (`f3`). Else nil, and why when
--- the word is known.
function S.typed(typed: string, scope: Scope): Sign, values.Setting, string
  local text = typed:match("^%s*(.-)%s*$")
  local lower = text:lower()
  local sign = by_word(lower, scope)
  if sign then
    return sign, {value = values.usual(sign.value)}, nil
  end
  for _, row in ipairs(rows().list) do
    local value = row.pattern and inside(scope, row) and lower:match(row.pattern)
    if value then
      return row, {value = value}, nil
    end
  end
  local at = #lower
  while at > 1 do
    at = at - 1
    local row = lower:sub(at + 1, at + 1) == " " and by_word(lower:sub(1, at), scope)
    if row and (row.value or row.second) then
      local set, why = values_of(row, text:sub(at + 2):match("^%s*(.-)$"))
      return set and row or nil, set, why
    end
  end
  return nil, nil, nil
end

--- The row of a word that a person typed, or nil.
function S.named(typed: string, scope: Scope): Sign
  return (S.typed(typed, scope))
end

--- How many letters apart two words are: one for each letter that is
--- missing, added, changed, or in the place of its neighbour.
local function distance(a: string, b: string): integer
  local rows_of: {{integer}} = {}
  for i = 0, #a do
    rows_of[i] = {[0] = i}
    for j = 1, #b do
      if i == 0 then
        rows_of[i][j] = j
      else
        local cost = a:sub(i, i) == b:sub(j, j) and 0 or 1
        local best = math.min(rows_of[i - 1][j] + 1, rows_of[i][j - 1] + 1, rows_of[i - 1][j - 1] + cost)
        if i > 1 and j > 1 and a:sub(i, i) == b:sub(j - 1, j - 1) and a:sub(i - 1, i - 1) == b:sub(j, j) then
          best = math.min(best, rows_of[i - 2][j - 2] + 1)
        end
        rows_of[i][j] = best
      end
    end
  end
  return rows_of[#a][#b]
end

--- The word of a sign that is nearest to one that no sign has, or nil when none is
--- near: one letter in three can be wrong.
function S.nearest(typed: string, scope: Scope): string
  local lower = typed:lower()
  local best: string = nil
  local least = math.floor(#lower / 3) + 1
  for _, sign in ipairs(S.list(scope)) do
    for _, word in ipairs(sign.words) do
      local away = #word > 2 and distance(lower, word:lower()) or least
      if away < least then
        best, least = word, away
      end
    end
  end
  return best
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

--- The sign with each word that its value can have, for the completion.
local function add_values(out: {Candidate}, sign: Sign, text: string)
  for _, word in ipairs(sign.words) do
    for _, of in ipairs({sign.value or sign.second, sign.value and sign.second}) do
      for _, one in ipairs(of.choices or {}) do
        local whole = word .. " " .. one.word
        if #text > #word and whole:sub(1, #text) == text then
          out[#out + 1] = {text = whole, desc = sign.says .. ", " .. (of.what or "") .. " " .. one.word}
        end
      end
    end
  end
end

--- The completion of a popover over the rows of a scope: those with a word that
--- starts with what is typed.
function S.candidates(scope: Scope): function(string): {Candidate}
  return function(typed: string): {Candidate}
    local text = typed:lower():match("^%s*(.-)%s*$")
    local first: {Candidate} = {}
    local rest: {Candidate} = {}
    for _, sign in ipairs(S.list(scope)) do
      local mine = {text = sign.words[1], desc = sign.says}
      if sign.words[1]:sub(1, #text) == text then
        first[#first + 1] = mine
      elseif has_word(table.concat(sign.words, " ") .. " " .. sign.says .. " " .. sign.family, text) then
        rest[#rest + 1] = mine
      end
      add_values(rest, sign, text)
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

--- What a score keeps of a sign, as a setting.
local function read(kept: Kept): values.Setting
  if kept is boolean or kept == nil then
    return {}
  elseif kept is string or kept is number then
    return {value = kept as (string | number)}
  end
  return kept as values.Setting
end

--- What a score keeps for a setting: nil when a sign has only its name.
local function setting(sign: Sign, set: values.Setting): values.Setting
  local out: values.Setting = {
    value = values.kept(sign.value, values.text(set.value)),
    second = values.kept(sign.second, values.text(set.second)),
    frame = sign.value and sign.value.kind == "text" and set.frame ~= sign.value.frame and set.frame or nil,
    away = set.away ~= 0 and set.away or nil,
  }
  if sign.second and out.second == sign.second.usual then
    out.second = nil
  end
  return next(out as {string: string}) and out or nil
end

--- What `event.art` keeps for a setting: only a value is a value.
local function written(sign: Sign, set: values.Setting): Kept
  local out = setting(sign, set)
  if not out then
    return true
  end
  return (out.second or out.frame or out.away) and out or out.value
end

--- A sign with its values as text, the usual ones where none is given.
function S.with(sign: Sign, set?: values.Setting): Shown
  set = set or {}
  return {
    sign = sign,
    value = values.text(set.value) or values.usual(sign.value),
    second = values.text(set.second) or values.usual(sign.second),
    frame = set.frame or sign.value and sign.value.frame,
    away = set.away or 0,
  }
end

local function by_order(a: Shown, b: Shown): boolean
  local x, y = a.sign.page.order or 50, b.sign.page.order or 50
  if x ~= y then
    return x < y
  end
  return a.sign.serial < b.sign.serial or (a.sign.serial == b.sign.serial and a.sign.name < b.sign.name)
end

local function add(out: {Shown}, name: string, kept: Kept)
  out[#out + 1] = S.with(S.get(name) or S.unknown(name), read(kept))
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
    local on_rest = ev.rest_marks and ev.rest_marks[name]
    if kept and (on_rest or not (sign and sign.page.late)) then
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
--- none of them says. Of two that have the same rank, the shorter one says it.
function S.gate(art: {string: Kept}): number
  local gate, first = math.huge, math.huge
  for name, kept in pairs(art or {}) do
    local sign = kept and S.get(name)
    local plays = sign and sign.plays
    local nearer = plays and plays.gate and (plays.first < first or plays.first == first and plays.gate < gate)
    if nearer then
      gate, first = plays.gate, plays.first
    end
  end
  return gate < math.huge and gate or nil
end

--- Whether an event of the score has a sign, with a value when one is given.
function S.has(ev: Event, sign: Sign, set?: values.Setting): boolean
  if sign.keep then
    return ev.arpeggio == sign.keep.value
  end
  local kept = ev.art and ev.art[sign.name]
  if not kept then
    return false
  end
  return not set or S.with(sign, read(kept)).value == S.with(sign, set).value
end

--- A setting with the fields of another one over its own.
local function over(set: values.Setting, more: values.Setting): values.Setting
  more = more or {}
  return {
    value = more.value or set.value,
    second = more.second or set.second,
    frame = more.frame or set.frame,
    away = more.away or set.away,
  }
end

--- Put a sign on an event of the score as it is shown, in place of the others of
--- its ladder.
function S.write(ev: Event, shown: Shown)
  local sign = shown.sign
  if sign.keep then
    ev.arpeggio = sign.keep.value
    return
  end
  local art: {string: Kept} = {}
  for name, kept in pairs(ev.art or {}) do
    local other = S.get(name)
    if not (sign.ladder and other and other.ladder == sign.ladder) then
      art[name] = kept
    end
  end
  art[sign.name] = written(sign, shown as values.Setting)
  ev.art = art
end

--- Put a sign on an event of the score, or take it away with `on` false. The
--- fields of the setting that are not given stay as they are.
function S.set(ev: Event, sign: Sign, on: boolean, set?: values.Setting)
  if on then
    S.write(ev, S.with(sign, over(read(ev.art and ev.art[sign.name]), set)))
  elseif sign.keep then
    ev.arpeggio = nil
  elseif ev.art then
    ev.art[sign.name] = nil
    ev.art = next(ev.art) and ev.art or nil
  end
end

--- Put a sign that a file has on an event, beside the others that it has. The
--- digits of a sign with one for each note come after those that are there.
function S.keep(ev: Event, sign: Sign, set: values.Setting)
  if sign.keep then
    ev.arpeggio = ev.arpeggio or sign.keep.value
    return
  end
  local was = sign.value and sign.value.digits and ev.art and ev.art[sign.name]
  if was then
    set = over(set, {value = values.text(read(was).value) .. values.text(set.value)})
  end
  ev.art = ev.art or {}
  ev.art[sign.name] = written(sign, set)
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
  elseif kind == "sign" then
    return S.get(value) or S.unknown(value)
  end
  local sign = rows().mark[mark_key(kind, tostring(value))]
  if sign or kind == "technique" then
    return sign
  end
  return S.unknown(tostring(value))
end

--- The sign of a mark with its values, or nil for a mark that is no sign.
function S.mark(mk: Mark): Shown
  local sign = S.of_mark(mk)
  return sign and S.with(sign, mk.set) or nil
end

--- What a mark keeps for the values of a sign (`mark.set`), or nil.
function S.setting(shown: Shown): values.Setting
  return setting(shown.sign, shown as values.Setting)
end

-- Signs of the song ----------------------------------------------------------------------------

--- What this module calls of `paw.marks`.
local record Marks
  list: function({string: string | integer}): {SongMark}
  add: function(number, SongMark, integer): SongMark
  add_span: function(number, number, SongMark, SongMark, integer): SongMark, SongMark
end

--- Put a sign of the song at a beat of its timeline (`nest`, 0 for the song). A span
--- has its end `to` too: a mark of its own, which knows its start and which each edit
--- of the time moves with its section. Returns the mark.
function S.to_song(shown: Shown, at: number, to?: number, nest?: integer): SongMark
  local marks = paw.marks as Marks
  local kept: SongSetting = {sign = shown.sign.name, set = S.setting(shown)}
  local fields: SongMark = {kind = S.SONG, meta = {notation = kept}}
  if to then
    return (marks.add_span(at, to, fields, {kind = S.SONG}, nest))
  end
  return marks.add(at, fields, nest)
end

--- The signs of a timeline (`nest`, 0 for the song), in order of time.
function S.in_song(nest?: integer): {InSong}
  local out: {InSong} = {}
  local list = (paw.marks as Marks).list({kind = S.SONG, nest = nest})
  local ends: {integer: number} = {}
  for _, mark in ipairs(list) do
    ends[mark.id] = mark.beat
  end
  for _, mark in ipairs(list) do
    local kept = mark.meta and mark.meta.notation
    if kept and kept.sign then
      local sign = S.get(kept.sign) or S.unknown(kept.sign)
      out[#out + 1] = {shown = S.with(sign, kept.set), at = mark.beat, to = ends[mark.pair], id = mark.id}
    end
  end
  return out
end

--- A line of a layout, in beats.
local record Line
  kind: string
  staff: integer
  at: number
  to: number
  sign: Sign
  --- Of two players on one staff, the one that it is for: nil for both.
  player: integer
end

local record Measure
  marks: {Line}
end

local record Layout
  measures: {Measure}
end

--- End each octave line of a staff where the next one starts: a note has one written
--- place. The list is in any order, and its places are of one kind.
function S.end_octaves(list: {Line})
  for _, line in ipairs(list) do
    for _, later in ipairs(line.sign and line.sign.octaves and list or {}) do
      local other = later.sign and later.sign.octaves and later.staff == line.staff
      if other and later.at > line.at and later.at < line.to then
        line.to = later.at
      end
    end
  end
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
--- of a layout: 0 with no octave line there. `player` is the one of the two
--- players of a staff that reads it (1 without it).
function S.octaves(layout: Layout, staff: integer, beat: number, player?: integer): integer
  for _, mk in ipairs(S.lines(layout)) do
    local reads = not mk.player or mk.player == (player or 1)
    if reads and mk.sign.octaves and mk.staff == staff and beat >= mk.at - 1e-6 and beat < mk.to - 1e-6 then
      return mk.sign.octaves
    end
  end
  return 0
end

-- The ends of a span --------------------------------------------------------------------------

--- A chord that a span can start or end at: its place in time, and its voice from 1.
local interface Place
  at: number
  voice: integer
end

--- The chord of a voice (nil for any) from `from` to `to` that is the last, or the first
--- without `last`. Of two at one place it is the one of the voice `own`.
local function outermost<P is Place>(
  list: {P}, from: number, to: number, own: integer, voice: integer, last: boolean
): P
  local best: P
  for _, place in ipairs(list) do
    if place.at >= from - 1e-6 and place.at <= to + 1e-6 and (not voice or place.voice == voice) then
      local by = best and (last and place.at - best.at or best.at - place.at)
      if not by or by > 1e-6 or by > -1e-6 and place.voice == own then
        best = place
      end
    end
  end
  return best
end

--- The chords that a span of a voice goes from and to, in the places `from` to `to`: the
--- first and the last of that voice, and of another voice only where it has none.
--- `starts` and `stops` are the chords in order, two lists for a span to another staff.
--- `alone` lets one chord be both, as a trill line over it is. Nil without two chords.
function S.ends<P is Place>(starts: {P}, stops: {P}, from: number, to: number, voice: integer, alone: boolean): P, P
  local own = outermost(starts, from, to, voice, voice, false)
  local finish = own and outermost(stops, own.at + 1e-5, to, voice, voice, true)
  if own and (finish or alone) then
    return own, finish or own
  end
  local first = outermost(starts, from, to, voice, nil, false)
  if not first then
    return nil, nil
  end
  local last = outermost(stops, first.at + 1e-5, to, first.voice, first.voice, true)
    or outermost(stops, first.at + 1e-5, to, first.voice, nil, true)
  if last or alone then
    return first, last or first
  end
  return nil, nil
end

-- Text -----------------------------------------------------------------------------------------

--- A form of a row with its values in it.
function S.filled(form: string, value: string, second?: string): string
  if not form:find("{", 1, true) then
    return form
  end
  return (
    form:gsub(
      "{(2?)}", function(which: string): string return (which == "2" and second or which == "" and value) or "" end
    )
  )
end

--- A form of a row in cells, with its values in it.
function S.cell_form(shown: Shown, form: string, ascii: boolean): string
  local sign = shown.sign
  return S.filled(
    form,
    values.cell(sign.value, shown.value, shown.frame, ascii),
    values.cell(sign.second, shown.second, "none", ascii)
  )
end

--- The name of a sign with the values that are not the usual ones, for a message.
function S.title(shown: Shown): string
  local sign = shown.sign
  local set = setting(sign, shown as values.Setting) or {}
  local name = #sign.words[1] > 1 and sign.words[1] or sign.words[2] or sign.words[1]
  for _, value in ipairs({sign.value and shown.value or "", set.second and shown.second or ""}) do
    name = value ~= "" and name .. " " .. value or name
  end
  return name
end

--- The words of a sign of words, with its value: what the page writes.
function S.words(shown: Shown): string
  local sign = shown.sign
  return S.filled(sign.page.text or sign.text or sign.words[1], shown.value or "", shown.second)
end

--- A sign of a chord in cells.
function S.cell(shown: Shown, ascii: boolean, hollow?: boolean): string
  local cell = shown.sign.cell
  local form = ascii and (hollow and cell.ascii_hollow or cell.ascii) or hollow and cell.hollow or cell.sign
  return S.cell_form(shown, form, ascii)
end

-- Changes --------------------------------------------------------------------------------------

--- The sign `by` steps on with its first value: its number or its word, else the
--- next sign of its ladder. Or nil, and why there is none.
function S.change(shown: Shown, by: integer): Shown, string
  local sign = shown.sign
  local out = S.with(sign, shown as values.Setting)
  if sign.value then
    local new, why = values.step(sign.value, shown.value, by)
    out.value = new
    return new and out or nil, why
  elseif not sign.ladder then
    return nil, sign.words[1] .. " has no other value: x takes it away"
  end
  out.sign = S.step(sign, by)
  if not out.sign then
    return nil, sign.says .. " is the last of its kind"
  end
  if not out.sign.second or out.sign.second ~= sign.second then
    out.second = values.usual(out.sign.second)
  end
  return out, nil
end

--- The sign `by` steps on with its second value, or nil and why there is none.
function S.change_second(shown: Shown, by: integer): Shown, string
  local new, why = values.step(shown.sign.second, shown.second, by)
  if not new then
    return nil, why
  end
  local out = S.with(shown.sign, shown as values.Setting)
  out.second = new ~= "" and new or nil
  return out, nil
end

--- What `K` says of what a sign plays.
local WAYS: {Way: string} = {
  notes = "changes how loud or how long the notes play",
  curve = "a curve of loudness",
  controller = "a controller, down along the line",
  tempo = "a pause for the player: the song does not wait yet",
  articulation = "an articulation of the instrument",
  makes = "plays more notes than are written",
  nothing = "for the reader: plays nothing",
}

--- A sign in lines, for `K`: what it is, its values, what it plays, and its keys.
function S.describe(shown: Shown): {string}
  local sign = shown.sign
  local out = {sign.says .. (sign.value and shown.value and (": " .. shown.value) or "")}
  if sign.second and shown.second then
    out[#out + 1] = sign.second.what .. ": " .. shown.second
  end
  local plays = sign.plays
  if plays.level then
    out[#out + 1] = "notes from here play at velocity " .. plays.level
  elseif plays.gate and plays.way ~= "tempo" then
    out[#out + 1] = string.format("sounds %d%% of the written length", math.floor(plays.gate * 100 + 0.5))
  elseif plays.push then
    out[#out + 1] = string.format("louder by %d", plays.push)
  else
    out[#out + 1] = WAYS[plays.way]
  end
  if shown.away ~= 0 then
    out[#out + 1] = string.format("%d half spaces from its usual place", shown.away)
  end
  return out
end

return S
