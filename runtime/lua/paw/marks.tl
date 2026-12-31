local api = require("paw.api")
local registry = require("paw.registry")
local timegrid = require("paw.timegrid")
local motion = require("paw.motion")
local type types = require("paw.types")
local objects = require("paw.objects")

--- A mark as `paw.marks` gives it: the kernel's fields, and `nest`, the
--- subproject whose timeline holds it (nil for the song). `pair` is the id
--- of the mark at the other end of a span.
local record Mark
  id: integer
  beat: number
  name: string
  letter: string
  part: integer
  color: string
  note: string
  kind: string
  seconds: number
  pair: integer
  meta: types.Meta
  nest: integer
end

--- What `paw.marks.set` and `paw.marks.update` change. `false` takes a
--- field off. `seconds = true` holds the time of the beat.
local record Fields
  name: string | boolean
  letter: string | boolean
  part: integer | boolean
  color: string | boolean
  note: string | boolean
  kind: string | boolean
  seconds: number | boolean
  meta: types.Meta
end

--- A mark that `paw.marks.add_all` puts: its beat and its fields.
local record Placed
  beat: number
  fields: Fields
end

--- What `paw.marks.list` takes: `all` for the marks of every timeline,
--- `kind` for the marks of one kind, `nest` for the timeline of that
--- subproject (0 for the song). With none, the timeline of the window.
--- The marks of a kind that has an `owner` come only with that `kind` or
--- with `owned`.
local record ListOptions
  all: boolean
  kind: string
  nest: integer
  owned: boolean
end

--- A kind of mark that paw shows with a sign: `paw.marks.kinds`. `owner`
--- names the extension that keeps the marks of the kind. The keys and the
--- commands of the user and the ruler do not see such a mark.
local record Kind
  sign: string
  desc: string
  owner: string
end

--- The marks of the song: places that the project keeps, as Neovim's
--- marks are places of a file. A mark has a beat and optional fields: a
--- name, a letter (`a` to `z`, `A` to `Z`), the part at the cursor when it
--- was put, a color, a note, a kind (`cue`, `sync`, `chapter` or another
--- word), the seconds that it holds, and the `meta` of extensions.
---
--- A timeline is the song or one subproject. A lowercase letter is on one
--- mark of a timeline at most, and an uppercase letter on one mark of the
--- project. Each change is one undo step. The keys and the commands are in
--- paw/marks/keys.tl.
---
---   paw.marks.set(16, { name = "Solo", letter = "s" })
---   paw.marks.get("s")
---   paw.marks.update(id, { kind = "cue", note = false })
---   paw.marks.delete("a-c Solo")
---
--- Two marks can be the ends of a span (`paw.marks.add_span`). An edit of
--- the time keeps them together: an end in the time that goes goes to the
--- cut, and a span with no time left goes.
local record M
  type Mark = Mark
  type Fields = Fields
  type Placed = Placed
  type ListOptions = ListOptions
  type Kind = Kind
  --- The kinds that paw shows with a sign of their own. An extension adds
  --- a kind: `paw.marks.kinds:put("take", { sign = "●", desc = "a take" })`.
  kinds: registry.Registry<Kind>
  --- Go to a mark by letter, name or id, as `'a` does; with `exact`,
  --- also to its part, as `` `a `` does. `nest` names the timeline of an
  --- id or a name (0 for the song). paw/marks/keys.tl sets it.
  jump: function(which: string | integer, exact?: boolean, nest?: integer): boolean, string
end

M.kinds = registry.new("markkinds", "kinds of marks")
M.kinds:put("cue", {sign = "◆", desc = "a cue point: a take starts or a hit goes here"})
M.kinds:put("sync", {sign = "◇", desc = "a sync point on a picture: it holds its time in seconds"})
M.kinds:put("chapter", {sign = "§", desc = "a chapter of an exported file"})

local EPS = 1e-9

--- The subproject whose timeline the window shows, or nil for the song.
function M.timeline(): integer
  local s = paw.scope and paw.scope.nest()
  return s and s.id
end

local project_marks = api.project_get as function(string): {types.Mark}

--- The marks of one timeline as the kernel keeps them.
local function stored(nest: integer): {types.Mark}
  if nest then
    local ok, n = pcall(api.nest_get, nest) as (boolean, types.Nest)
    return ok and n.marks or {}
  end
  return project_marks("marks") or {}
end

local function by_beat(a: Mark, b: Mark): boolean
  if math.abs(a.beat - b.beat) > EPS then
    return a.beat < b.beat
  end
  return a.id < b.id
end

--- The mark at the other end of each mark that is one of the two of a span
--- (`Mark.pair`), by the id of the mark.
function M.other_ends(marks: {types.Mark}): {integer: types.Mark}
  local by_id: {integer: types.Mark} = {}
  for _, m in ipairs(marks) do
    by_id[m.id] = m
  end
  local out: {integer: types.Mark} = {}
  for _, m in ipairs(marks) do
    local other = by_id[m.pair]
    if other and other.pair == m.id then
      out[m.id] = other
    end
  end
  return out
end

--- The ids of the marks of `marks` that are in the time from beat `from` to
--- beat `to`. Of a span it gives both ends or none: its end can be at `to`.
function M.inside(marks: {types.Mark}, from: number, to: number): {integer: boolean}
  local others = M.other_ends(marks)
  local out: {integer: boolean} = {}
  for _, m in ipairs(marks) do
    local far = others[m.id] and others[m.id].beat or m.beat
    local first, last = math.min(m.beat, far), math.max(m.beat, far)
    if first >= from - EPS and first < to - EPS and last <= to + EPS then
      out[m.id] = true
    end
  end
  return out
end

--- The marks of one timeline, in order of time.
local function read(nest: integer): {Mark}
  local out: {Mark} = {}
  for i, m in ipairs(stored(nest)) do
    local mark = m as Mark
    mark.nest = nest
    out[i] = mark
  end
  table.sort(out, by_beat)
  return out
end

--- What the kernel keeps of a mark: each field but `nest`.
local function kernel_mark(m: Mark): types.Mark
  return {
    id = m.id,
    beat = m.beat,
    name = m.name,
    letter = m.letter,
    part = m.part,
    color = m.color,
    note = m.note,
    kind = m.kind,
    seconds = m.seconds,
    pair = m.pair,
    meta = m.meta,
  }
end

--- Give the kernel the marks of one timeline: part of the caller's undo step.
local function write(nest: integer, list: {Mark})
  local out: {types.Mark} = {}
  for i, m in ipairs(list) do
    out[i] = kernel_mark(m)
  end
  if nest then
    api.nest_set(nest, {marks = out} as types.Nest)
  else
    api.project_set({marks = out} as types.ProjectChanges)
  end
end

--- The subprojects of the project, each a timeline besides the song.
local function timelines(): {integer}
  local out: {integer} = {}
  for _, id in ipairs(api.nest_list() as {integer}) do
    out[#out + 1] = id
  end
  return out
end

--- The timeline that `opts` names, and whether it names one.
local function wanted_timeline(opts: ListOptions): integer
  if opts and opts.nest then
    return opts.nest ~= 0 and opts.nest or nil
  end
  return M.timeline()
end

--- True for a mark that an extension keeps, by its kind.
local function is_owned(m: Mark): boolean
  local kind = m.kind and M.kinds:get(m.kind)
  return kind ~= nil and kind.owner ~= nil
end

--- The marks of the timeline of the window, in order of time. `opts.all`
--- gives the marks of every timeline, the song's first; `opts.kind` keeps
--- the marks of one kind; `opts.nest` names a timeline (0 for the song).
--- The marks that an extension keeps (`paw.marks.kinds`, `owner`) come only
--- with their `kind`, or with `opts.owned`.
function M.list(opts?: ListOptions): {Mark}
  local lists: {{Mark}} = {}
  if opts and opts.all then
    lists[1] = read(nil)
    for _, id in ipairs(timelines()) do
      lists[#lists + 1] = read(id)
    end
  else
    lists[1] = read(wanted_timeline(opts))
  end
  local out: {Mark} = {}
  for _, list in ipairs(lists) do
    for _, m in ipairs(list) do
      local taken = opts and opts.owned or not is_owned(m)
      if opts and opts.kind then
        taken = m.kind == opts.kind
      end
      if taken then
        out[#out + 1] = m
      end
    end
  end
  return out
end

--- True for a letter of a mark: one of `a` to `z` or `A` to `Z`.
function M.is_letter(text: string): boolean
  return text ~= nil and text:match("^%a$") ~= nil
end

--- The mark of uppercase letter `letter` in any timeline, or nil.
local function project_letter(letter: string): Mark
  for _, m in ipairs(M.list({all = true})) do
    if m.letter == letter then
      return m
    end
  end
end

--- A mark by its letter, its name or its id (a number). An uppercase
--- letter finds the mark in any timeline, a lowercase letter, a name or
--- an id in the timeline of the window (or `nest`, 0 for the song). A
--- letter finds only the mark of that letter. A name is found whole
--- first, then by its start, with no regard to case. An id finds also a
--- mark that an extension keeps.
function M.get(which: string | integer, nest?: integer): Mark
  if which is string and M.is_letter(which) and which:match("%u") then
    return project_letter(which)
  end
  local list = M.list({nest = nest})
  if which is integer or tonumber(which) then
    local id = math.tointeger(tonumber(which))
    for _, m in ipairs(M.list({nest = nest, owned = true})) do
      if m.id == id then
        return m
      end
    end
    return nil
  end
  local text = tostring(which)
  if M.is_letter(text) then
    for _, m in ipairs(list) do
      if m.letter == text then
        return m
      end
    end
    return nil
  end
  local lower = text:lower()
  for _, m in ipairs(list) do
    if m.name and m.name:lower() == lower then
      return m
    end
  end
  for _, m in ipairs(list) do
    if m.name and m.name:lower():find(lower, 1, true) == 1 then
      return m
    end
  end
end

--- The first mark of `marks` that starts in the cell of the cursor at
--- `beat` (paw/motion.tl): a mark has no length. An extension's mark is no
--- mark of the user.
local function under(marks: {Mark}, beat: number): Mark
  local list: {Mark} = {}
  for _, m in ipairs(marks) do
    if not is_owned(m) then
      list[#list + 1] = m
    end
  end
  local ticks: {integer} = {}
  for i, m in ipairs(list) do
    ticks[i] = timegrid.tick(m.beat)
  end
  local i = motion.under(ticks, timegrid.tick(beat))
  return i and list[i] or nil
end

--- The mark at `beat`, from there up to the next line of the grid, in the
--- timeline of the window (or `nest`, 0 for the song). Nil if none.
function M.at(beat: number, nest?: integer): Mark
  return under(M.list({nest = nest}), beat)
end

--- The first mark after `beat`, or nil.
function M.next(beat: number, nest?: integer): Mark
  for _, m in ipairs(M.list({nest = nest})) do
    if m.beat > beat + EPS then
      return m
    end
  end
end

--- The last mark before `beat`, or nil.
function M.prev(beat: number, nest?: integer): Mark
  local found: Mark
  for _, m in ipairs(M.list({nest = nest})) do
    if m.beat < beat - EPS then
      found = m
    end
  end
  return found
end

--- What a mark is called in a message: its letter and its name (`s Solo`),
--- one of them, or `mark 3` by its id.
function M.label(m: Mark): string
  if m.letter and m.name then
    return m.letter .. " " .. m.name
  end
  return m.name or m.letter or ("mark " .. m.id)
end

--- The seconds of `beat` of timeline `nest` (nil for the song) from its
--- start: in the song's tempo map, or in the tempo of a subproject as its
--- first block plays it. The kernel gives a held mark its beat by the same
--- rule when the tempo changes.
local function seconds_of(beat: number, nest: integer): number
  if not nest then
    return api.tempo_seconds(beat)
  end
  return api.nest_held_seconds(nest, beat)
end

--- The text of a held time: `0:22.000`.
function M.clock(seconds: number): string
  return string.format("%d:%06.3f", math.floor(seconds / 60), seconds % 60)
end

--- The text of a held time as paw shows it: the SMPTE timecode
--- `00:00:22:05` when the project has a frame rate, else `0:22.000`.
function M.held_text(seconds: number): string
  return objects.time.smpte(seconds) or M.clock(seconds)
end

--- The seconds of the text of a held time: a timecode `00:00:22:05` in
--- the frames of the project, `0:22.000` or a number of seconds. Nil and
--- why for another text.
function M.held_seconds(text: string): number, string
  if text:match("^%d+:%d+:%d+:%d+$") then
    return objects.time.smpte_seconds(text)
  end
  local minutes, seconds = text:match("^(%d+):(%d+%.?%d*)$")
  local value = minutes and tonumber(minutes) * 60 + tonumber(seconds) or tonumber(text)
  if not value then
    return nil, "a held time is minutes:seconds, like 0:22.000, or a timecode, like 00:00:22:05"
  end
  return value
end

--- Put each field of `fields` on `m`: `false` takes it off.
local function apply(m: Mark, fields: Fields, nest: integer)
  local function text(value: string | boolean): string
    if value == false or value == "" then
      return nil
    end
    return tostring(value)
  end
  if fields.name ~= nil then
    m.name = text(fields.name)
  end
  if fields.letter ~= nil then
    m.letter = text(fields.letter)
  end
  if fields.part ~= nil then
    m.part = fields.part ~= false and fields.part as integer or nil
  end
  if fields.color ~= nil then
    m.color = text(fields.color)
  end
  if fields.note ~= nil then
    m.note = text(fields.note)
  end
  if fields.kind ~= nil then
    m.kind = text(fields.kind)
  end
  if fields.seconds == true then
    m.seconds = seconds_of(m.beat, nest)
  elseif fields.seconds ~= nil then
    m.seconds = fields.seconds ~= false and fields.seconds as number or nil
  end
  if fields.meta then
    m.meta = fields.meta
  end
end

--- True for a mark with a letter and no other field: `ma` again moves it.
local function bare(m: Mark): boolean
  return not (m.name or m.color or m.note or m.kind or m.seconds or m.pair or (m.meta and next(m.meta)))
end

--- The next free id of a timeline: marks and regions of the song share
--- one set of ids, so that a line of `paw://marks` names one of them.
local function next_id(nest: integer, list: {Mark}): integer
  local id = 1
  for _, m in ipairs(list) do
    id = math.max(id, m.id + 1)
  end
  if not nest then
    for _, r in ipairs((api.project_get as function(string): {types.Region})("regions") or {}) do
      id = math.max(id, r.id + 1)
    end
  end
  return id
end

--- Take letter `letter` off the mark that has it, other than `keep`: in
--- `list` (the timeline being changed), or in another timeline for an
--- uppercase letter, which is written at once. A mark with the letter and
--- no other field is the one that moves, and is given back.
local function free_letter(letter: string, nest: integer, list: {Mark}, keep: Mark): Mark
  for i, m in ipairs(list) do
    if m.letter == letter and m ~= keep then
      if bare(m) and not keep then
        return m
      end
      if bare(m) then
        table.remove(list, i)
      else
        m.letter = nil
      end
      return nil
    end
  end
  if letter:match("%u") then
    for _, id in ipairs({0, table.unpack(timelines())}) do
      local other = id ~= 0 and id or nil
      if other ~= nest then
        local theirs = read(other)
        for i, m in ipairs(theirs) do
          if m.letter == letter then
            if bare(m) then
              table.remove(theirs, i)
            else
              m.letter = nil
            end
            write(other, theirs)
            return nil
          end
        end
      end
    end
  end
end

--- The timeline that `nest` names: 0 is the song, nil the window's.
local function timeline_of(nest: integer): integer
  if nest == nil then
    return M.timeline()
  end
  return nest ~= 0 and nest or nil
end

--- Put a mark at `beat` of timeline `nest` (0 for the song; the window's
--- when nil), or change the mark there, with `fields`. A letter that
--- another mark has moves to this mark, and a mark that had only that
--- letter goes, as `ma` again moves mark `a`. A new `sync` mark holds its
--- time. Returns the mark.
function M.set(beat: number, fields?: Fields, nest?: integer): Mark
  fields = fields or {}
  assert(beat is number and beat >= 0, "a mark is at a beat from 0 up")
  nest = timeline_of(nest)
  local list = read(nest)
  local here = under(list, beat)
  local letter = fields.letter
  if letter is string then
    assert(M.is_letter(letter), "a mark's letter is one of a to z or A to Z")
    local moved = free_letter(letter, nest, list, here)
    if moved and not here then
      moved.beat, moved.seconds = beat, nil
      here = moved
    end
  end
  local new = here == nil
  if new then
    here = {id = next_id(nest, list), beat = beat, nest = nest}
    list[#list + 1] = here
  end
  apply(here, fields, nest)
  if new and here.kind == "sync" and fields.seconds == nil then
    here.seconds = seconds_of(beat, nest)
  end
  write(nest, list)
  return M.get(here.id, nest or 0)
end

--- Append a new mark with `id` at `beat` of timeline `nest` to `list`,
--- with `fields`. A letter that another mark has moves to the new mark.
--- A new `sync` mark holds its time.
local function append(list: {Mark}, id: integer, beat: number, fields: Fields, nest: integer): Mark
  assert(beat is number and beat >= 0, "a mark is at a beat from 0 up")
  local m: Mark = {id = id, beat = beat, nest = nest}
  local letter = fields.letter
  if letter is string then
    assert(M.is_letter(letter), "a mark's letter is one of a to z or A to Z")
    free_letter(letter, nest, list, m)
  end
  list[#list + 1] = m
  apply(m, fields, nest)
  if m.kind == "sync" and fields.seconds == nil then
    m.seconds = seconds_of(beat, nest)
  end
  return m
end

--- Put a new mark at `beat` of timeline `nest` (0 for the song; the
--- window's when nil) with `fields`, also where a mark is already. A
--- letter that another mark has moves to the new mark. A new `sync` mark
--- holds its time. Returns the mark.
function M.add(beat: number, fields?: Fields, nest?: integer): Mark
  nest = timeline_of(nest)
  local list = read(nest)
  local m = append(list, next_id(nest, list), beat, fields or {}, nest)
  write(nest, list)
  return M.get(m.id, nest or 0)
end

--- Put new marks into timeline `nest` (0 for the song; the window's when
--- nil) as `paw.marks.add` puts each one, with one write of the list:
--- `paw.marks.add_all({ { beat = 4, fields = { kind = "cue" } } })`.
--- Returns how many it put.
function M.add_all(marks: {Placed}, nest?: integer): integer
  if #marks == 0 then
    return 0
  end
  nest = timeline_of(nest)
  local list = read(nest)
  local id = next_id(nest, list)
  for i, placed in ipairs(marks) do
    append(list, id + i - 1, placed.beat, placed.fields or {}, nest)
  end
  write(nest, list)
  return #marks
end

--- Put two new marks into timeline `nest` (0 for the song; the window's
--- when nil): the ends of a span from beat `from` to beat `to`, which name
--- each other in `pair`. The first one has `fields`, and the last one
--- `last`, or only the kind of `fields`. Returns the two marks.
function M.add_span(from: number, to: number, fields?: Fields, last?: Fields, nest?: integer): Mark, Mark
  assert(to > from, "a span ends after its start")
  nest = timeline_of(nest)
  local list = read(nest)
  local id = next_id(nest, list)
  local a = append(list, id, from, fields or {}, nest)
  local b = append(list, id + 1, to, last or {kind = a.kind}, nest)
  a.pair, b.pair = b.id, a.id
  write(nest, list)
  return M.get(a.id, nest or 0), M.get(b.id, nest or 0)
end

--- Take a mark out of `list`, and the mark at the other end of its span.
local function take_out(list: {Mark}, m: Mark)
  for i = #list, 1, -1 do
    local other = list[i]
    if other == m or (m.pair == other.id and other.pair == m.id) then
      table.remove(list, i)
    end
  end
end

--- The mark `id` of timeline `nest` (0 for the song; the window's when nil)
--- and the list it is in. An error names a mark that is gone.
local function find(id: integer, nest: integer): Mark, {Mark}, integer
  local timeline = nest
  if nest == nil then
    timeline = M.timeline()
  elseif nest == 0 then
    timeline = nil
  end
  local list = read(timeline)
  for _, m in ipairs(list) do
    if m.id == id then
      return m, list, timeline
    end
  end
  error("no mark " .. tostring(id), 3)
end

--- Change the fields of mark `id`: `false` takes a field off. A letter
--- that another mark has moves to this one. Returns the mark.
function M.update(id: integer, fields: Fields, nest?: integer): Mark
  local m, list, timeline = find(id, nest)
  local letter = fields.letter
  if letter is string then
    free_letter(letter, timeline, list, m)
  end
  apply(m, fields, timeline)
  write(timeline, list)
  return M.get(id, timeline or 0)
end

--- Hold mark `id` at its time in seconds, so that a change of the tempo
--- keeps it on its time, or let its beat be the truth again.
function M.hold(id: integer, on: boolean, nest?: integer): Mark
  return M.update(id, {seconds = on and true or false}, nest)
end

--- Move mark `id` to `beat`. A held mark gets the time of its new beat.
function M.move(id: integer, beat: number, nest?: integer): Mark
  local m, list, timeline = find(id, nest)
  local other = M.other_ends(list as {types.Mark})[id]
  if other and (beat >= other.beat) ~= (m.beat >= other.beat) or other and math.abs(beat - other.beat) < EPS then
    error(
      string.format(
        "mark %s is the %s of a span: it stays %s %s",
        M.label(m),
        m.beat < other.beat and "start" or "end",
        m.beat < other.beat and "before" or "after",
        paw.time.format(other.beat)
      ),
      0
    )
  end
  m.beat = math.max(0, beat)
  if m.seconds then
    m.seconds = seconds_of(m.beat, timeline)
  end
  write(timeline, list)
  return M.get(id, timeline or 0)
end

--- Move the marks in the time from beat `from` to beat `to` by `by` beats, in
--- one write. A span moves only when both its ends are in that time. Returns
--- how many moved.
function M.shift(from: number, to: number, by: number, nest?: integer): integer
  nest = timeline_of(nest)
  local list = read(nest)
  local going = M.inside(list as {types.Mark}, from, to)
  local count = 0
  for _, m in ipairs(list) do
    if going[m.id] then
      m.beat = math.max(0, m.beat + by)
      m.seconds = m.seconds and seconds_of(m.beat, nest)
      count = count + 1
    end
  end
  write(nest, list)
  return count
end

--- Remove mark `id`, and the mark at the other end of its span. Returns
--- whether it was there.
function M.remove(id: integer, nest?: integer): boolean
  local ok, m, list, timeline = pcall(find, id, nest) as (boolean, Mark, {Mark}, integer)
  if not ok then
    return false
  end
  take_out(list, m)
  write(timeline, list)
  return true
end

--- True when a mark of the timeline of the window has the name `word`.
local function named(word: string): boolean
  for _, m in ipairs(M.list()) do
    if m.name and m.name:lower() == word:lower() then
      return true
    end
  end
  return false
end

--- The letters and names of a spec of `:delmarks`: letters, ranges
--- (`a-d`), letters together (`abc`, unless a mark has that name) and
--- names, apart by spaces. Nil and
--- what is wrong for a range that does not go up, or goes from one case
--- to the other.
local function delmarks_words(spec: string): {string}, string
  local out: {string} = {}
  for word in spec:gmatch("%S+") do
    local first, last = word:match("^(%a)%-(%a)$")
    if first then
      if last:byte() < first:byte() or (last:match("%l") == nil) ~= (first:match("%l") == nil) then
        return nil, "`" .. word .. "` is not a range of marks"
      end
      for c = first:byte(), last:byte() do
        out[#out + 1] = string.char(c)
      end
    elseif #word > 1 and word:match("^%a+$") and not named(word) then
      for c in word:gmatch(".") do
        out[#out + 1] = c
      end
    else
      out[#out + 1] = word
    end
  end
  return out
end

--- Remove marks as `:delmarks` does. `spec` lists letters, ranges
--- (`a-c`) and names; a letter on a mark with a name takes off the letter
--- only. `all` removes every lowercase letter of the timeline and keeps
--- the uppercase ones. Returns the labels of what went and the letters
--- that no mark has, as Vim removes the marks that are set; or nil and
--- what is wrong.
function M.delete(spec: string, all?: boolean): {string}, string, {string}
  local nest = M.timeline()
  local list = read(nest)
  local gone: {string} = {}
  local missing: {string} = {}
  local changed = false
  local function take(m: Mark, list_of: {Mark}, by_letter: boolean)
    gone[#gone + 1] = by_letter and m.letter or M.label(m)
    changed = changed or list_of == list
    if by_letter and m.name then
      m.letter = nil
      return
    end
    take_out(list_of, m)
  end
  if not all and spec and named(spec:match("^%s*(.-)%s*$")) then
    local whole = spec:match("^%s*(.-)%s*$"):lower()
    for _, m in ipairs(list) do
      if m.name and m.name:lower() == whole then
        take(m, list, false)
      end
    end
  elseif all then
    for i = #list, 1, -1 do
      local m = list[i]
      if m and m.letter and m.letter:match("%l") then
        take(m, list, true)
      end
    end
  else
    local words, err = delmarks_words(spec or "")
    if not words then
      return nil, err
    end
    for _, word in ipairs(words) do
      local m: Mark
      local by_letter = M.is_letter(word)
      for _, x in ipairs(list) do
        if (by_letter and x.letter == word) or (not by_letter and x.name and x.name:lower() == word:lower()) then
          m = x
        end
      end
      if not (m or by_letter) then
        return nil, "no mark `" .. word .. "`"
      end
      if m then
        take(m, list, by_letter)
      elseif by_letter and word:match("%l") then
        missing[#missing + 1] = word
      elseif by_letter then
        local other = project_letter(word)
        if not other then
          missing[#missing + 1] = word
        else
          local theirs = read(other.nest)
          for _, x in ipairs(theirs) do
            if x.letter == word then
              take(x, theirs, true)
            end
          end
          write(other.nest, theirs)
        end
      end
    end
  end
  if changed then
    write(nest, list)
  end
  return gone, nil, missing
end

return M
