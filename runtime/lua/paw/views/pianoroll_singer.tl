local api = require("paw.api")
local util = require("paw.util")
local lanes = require("paw.editor.lanes")
local controls = require("paw.editor.controls")
local lane_derive = require("paw.lane_derive")
local type types = require("paw.types")
local type objects = require("paw.objects")
local type contracts = require("paw.contracts")
local type Roll = require("paw.views.pianoroll")
local type RollClips = require("paw.roll_clips")
local type RollNote = require("paw.views.pianoroll_note")
local type KeybarModule = require("paw.keybar")

local type Lane = contracts.EditorLane
local type Context = lanes.Context
local type PianoRoll = Roll.PianoRoll
local type Portion = RollClips.Portion
local type Phoneme = contracts.Phoneme
local type Singer = controls.Singer

local view = paw.ui.views:get("pianoroll") as PianoRoll
local note_here = (require("paw.views.pianoroll_note") as RollNote).note_here

--- A clip with lyrics in the piano roll: the producer that sings it (the
--- producer node of its part that reads its lane) in the header, the
--- phoneme row (a lane of the clip), `\w` to type the lyrics from the note
--- at the cursor on, and `gR` to sing again. The fields and the curves of
--- the producer are in the note line and the lanes of a note
--- (paw/editor/controls.tl). While the producer is absent, its data shows
--- and no key changes it.
local record M
  --- How far `+` and `-` move a phoneme, in milliseconds.
  STEP_MS: number
end
M.STEP_MS = 5

local NO_NOTE = "no note at the cursor: `w` goes to the next note"

--- The singer of the clip that the roll edits, or nil.
local function singer(): Singer
  local clip = view:clip()
  return clip and controls.singer(clip:get())
end

view.singer_label = function(_: PianoRoll, c: types.Clip): string
  local s = controls.singer(c)
  return s and controls.title(s) or nil
end

--- The place of the phoneme with the cursor among `list`.
local function index_of(lane: Lane, list: {Phoneme}): integer
  return math.floor(util.clamp(lane.field or 1, 1, math.max(1, #list)))
end

--- Where phoneme `p` of a note of `clip` starts, in beats of the clip.
local function beat_of(clip: types.Clip, note: types.Note, p: Phoneme): number
  if p.ms == 0 then
    return note.start
  end
  local song = clip.start + note.start
  return api.tempo_beat(api.tempo_seconds(song) + p.ms / 1000) - clip.start
end

--- The phoneme lane of the window of the roll that has the keys, or nil.
local function phoneme_lane(): Lane
  local clip = view:clip()
  local state = clip and view:lanes(clip)
  local lane = state and lanes.focused(state)
  return lane and lane.kind == "phonemes" and lane or nil
end

--- The phoneme row: the phonemes of each note at the columns where they
--- start, apart by a cell at least. With the keys, the phoneme at the
--- cursor is lit. Gives the phoneme at the cursor and where it starts.
local function draw(ctx: Context): string
  local s = controls.singer(ctx.info)
  if not s then
    ctx.buf:text(0, 0, util.fit("no producer sings this clip", ctx.width), "Faint")
    return nil
  end
  local notes = ctx.clip:notes({from = ctx.from - 1, to = ctx.to + 1})
  table.sort(notes, function(a: types.Note, b: types.Note): boolean return a.start < b.start end)
  local here = ctx.under_portion and ctx.under_place and ctx.under_portion.clip:notes()[ctx.under_place]
  local said: string
  local last = -1
  for _, note in ipairs(notes) do
    local list = controls.phonemes(s, note)
    local at_cursor = here and here.id == note.id
    local chosen = at_cursor and index_of(ctx.lane, list)
    for i, p in ipairs(list) do
      local x = math.max(ctx.x(beat_of(ctx.info, note, p)), last + 1)
      if x >= ctx.width then
        break
      end
      if x >= 0 then
        local lit = ctx.focused and chosen == i
        ctx.buf:text(x, 0, p.phoneme, lit and "RollCursor" or ctx.hue.fg)
        last = x + api.str_width(p.phoneme)
      end
      if chosen == i then
        said = p.ms ~= 0 and string.format("%s %+g ms", p.phoneme, p.ms) or p.phoneme
      end
    end
  end
  return said
end

local function describe(lane: Lane): contracts.Description
  local lines: contracts.Description = {only = true, title = "Phonemes"}
  local s = singer()
  if not s then
    lines[#lines + 1] = "  no producer sings this clip"
    return lines
  end
  if not s.spec then
    lines[#lines + 1] = "  " .. controls.absent_text(s)
  end
  local note = note_here()
  if not note then
    lines[#lines + 1] = "  " .. NO_NOTE
    return lines
  end
  local list = controls.phonemes(s, note)
  local chosen = index_of(lane, list)
  lines[#lines + 1] = string.format("  the lyric %q, sung by %s", note.lyric or "", s.producer)
  for i, p in ipairs(list) do
    lines[#lines + 1] = string.format("  %s %-4s %+g ms", i == chosen and "▸" or " ", p.phoneme, p.ms)
  end
  local kept = type(controls.data(s, note).phonemes) == "table"
  lines[#lines + 1] = kept and "  changed on this note: `x` gives back the producer's phoneme"
    or "  as the producer sings the lyric"
  lines[#lines + 1] = "  `)p` `(p` choose a phoneme, `+` `-` move it 5 ms, `c` types it"
  return lines
end

lanes.define(
  {
    name = "phonemes",
    label = function(): string return "Phonemes" end,
    short = function(): string return "phon" end,
    choices = function(): {Lane} return controls.has_phonemes(singer()) and {{kind = "phonemes"}} or {} end,
    before = "velocity",
    used = function(clip: objects.Clip): {Lane}
      return controls.has_phonemes(controls.singer(clip:get())) and {{kind = "phonemes"}} or {}
    end,
    draw = draw,
    describe = function(lane: Lane): contracts.Description return describe(lane) end,
    scope = "pianoroll.lane.phonemes",
  }
)

--- The phoneme at the cursor: its note, the place of the note in the
--- clip of `portion`, the singer, the phonemes of the note, and the place
--- of the phoneme among them (`at`).
local record Here
  note: types.Note
  place: integer
  portion: Portion
  singer: Singer
  list: {Phoneme}
  at: integer
end

--- The phoneme at the cursor, or nil and what is wrong. With `change`,
--- an absent singer is refused.
local function here(change: boolean): Here, string
  local s = singer()
  if not s then
    return nil, "no producer sings this clip"
  end
  if change and not s.spec then
    return nil, controls.absent_text(s)
  end
  local note, place, portion = note_here()
  if not note then
    return nil, NO_NOTE
  end
  local list = controls.phonemes(s, note)
  if #list == 0 then
    return nil, "the note has no phonemes: `\\w` gives it a lyric"
  end
  local at = index_of(phoneme_lane() or {kind = "phonemes"}, list)
  return {note = note, place = place, portion = portion, singer = s, list = list, at = at}
end

--- Keep `list` as the phonemes of the note of `h`, and say `said`.
local function keep(h: Here, list: {Phoneme}, said: string)
  h.portion.clip:set_note(h.place, {meta = controls.keep_phonemes(h.singer, h.note, list)})
  paw.notify(said)
end

--- `)p` (`dir` 1) and `(p`: the next phoneme, after the last one of a note
--- the first of the next note.
local function by_phoneme(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local lane = phoneme_lane()
    if not lane then
      return
    end
    for _ = 1, ctx.count or 1 do
      local h, why = here(false)
      if not h then
        return paw.notify(why, "warn")
      end
      if h.at + dir >= 1 and h.at + dir <= #h.list then
        lane.field = h.at + dir
      else
        local before = view.tick
        view:to_note(dir, 1)
        local next_note = note_here()
        if view.tick == before or not next_note then
          return paw.notify(dir > 0 and "the last phoneme" or "the first phoneme", "warn")
        end
        lane.field = dir > 0 and 1 or #controls.phonemes(h.singer, next_note)
      end
    end
    api.ui_redraw()
  end
end

--- `+` (`dir` 1) and `-`: the phoneme at the cursor `STEP_MS` later or earlier.
local function shift(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local h, why = here(true)
    if not h then
      return paw.notify(why, "warn")
    end
    local p = h.list[h.at]
    p.ms = p.ms + dir * M.STEP_MS * (ctx.count or 1)
    keep(h, h.list, string.format("phoneme %s at %+g ms", p.phoneme, p.ms))
  end
end

--- `c`: type the phoneme at the cursor; words apart by spaces become
--- phonemes of their own at its place.
local function type_phoneme()
  local h, why = here(true)
  if not h then
    return paw.notify(why, "warn")
  end
  local typed = h.list[h.at]
  paw.ui.input(
    {prompt = string.format("phoneme (%s): ", typed.phoneme), text = typed.phoneme},
    function(text: string)
      local out: {Phoneme} = {}
      for k, p in ipairs(h.list) do
        if k ~= h.at then
          out[#out + 1] = p
        else
          for w in text:gmatch("%S+") do
            out[#out + 1] = {phoneme = w, ms = typed.ms}
          end
        end
      end
      if #out < #h.list then
        return paw.notify("a phoneme is a word: `x` gives back the producer's phoneme", "warn")
      end
      keep(h, out, "phonemes " .. controls.phonemes_text(out))
    end
  )
end

--- `x`: the phoneme at the cursor as the producer sings it.
local function restore()
  local h, why = here(true)
  if not h then
    return paw.notify(why, "warn")
  end
  local own = controls.split(h.singer, h.note)
  local list = h.list
  if own[h.at] then
    list[h.at] = {phoneme = own[h.at].phoneme, ms = own[h.at].ms}
  elseif #own > 0 then
    list = own
  end
  local p = list[math.min(h.at, #list)]
  keep(h, list, "phoneme " .. p.phoneme .. " as " .. h.singer.producer .. " sings it")
end

local map = paw.keymap.set

local function pmap(lhs: string, rhs: contracts.KeyFn, desc: string, opts?: paw.keymap.MapOptions)
  local o: paw.keymap.MapOptions = opts or {}
  o.view, o.desc = "pianoroll.lane.phonemes", desc
  map(lhs, rhs, o)
end
pmap(")p", by_phoneme(1), "The next phoneme", {motion = true})
pmap("(p", by_phoneme(-1), "The phoneme before", {motion = true})
pmap("w", function(ctx: contracts.KeyContext) view:to_note(1, ctx.count) end, "The next note", {motion = true})
pmap("b", function(ctx: contracts.KeyContext) view:to_note(-1, ctx.count) end, "The note before", {motion = true})
pmap("+", shift(1), "The phoneme 5 ms later", {role = "main+"})
pmap("-", shift(-1), "The phoneme 5 ms earlier", {role = "main-"})
pmap("<C-a>", shift(1), "The phoneme later by the count", {role = "main+"})
pmap("<C-x>", shift(-1), "The phoneme earlier by the count", {role = "main-"})
pmap("c", function() type_phoneme() end, "Type the phoneme")
pmap("x", function() restore() end, "The phoneme as the producer sings it")

paw.ui.keybar.set(
  "pianoroll.lane.phonemes",
  "n",
  {{")p", "phoneme"}, {"+", "later"}, {"-", "earlier"}, {"c", "type"}, {"x", "producer's"}, {"K", "phonemes"}}
)

--- The note with the id `id` in the clip of `portion`, and its place, or nil.
local function find(portion: Portion, id: integer): types.Note, integer
  local notes: {types.Note} = portion.clip:notes()
  for i, n in ipairs(notes) do
    if n.id == id then
      return n, i
    end
  end
  return nil
end

--- The note after `note` in the clip of `portion`: the next start, and at
--- one start the next lower pitch.
local function next_note(portion: Portion, note: types.Note): types.Note
  local best: types.Note
  local notes: {types.Note} = portion.clip:notes()
  for _, n in ipairs(notes) do
    local same = math.abs(n.start - note.start) < 1e-9
    local after = n.start > note.start + 1e-9 or (same and n.pitch < note.pitch)
    local better = not best
      or n.start < best.start - 1e-9
      or (math.abs(n.start - best.start) < 1e-9 and n.pitch > best.pitch)
    if after and better then
      best = n
    end
  end
  return best
end

--- `\w`: type the lyrics from the note at the cursor on. The first key
--- replaces the lyric, `Tab` keeps it and goes on to the next note,
--- `Enter` keeps it and stops, `Esc` drops the one being typed. Words
--- apart by spaces (pasted, for example) fill the notes in order. All of
--- it is one undo step. The prompt keeps the id of its note, so an edit
--- of the clip while it is open does not move it to another note.
local function type_lyrics()
  local first, _, portion = note_here()
  if not first then
    return paw.notify(NO_NOTE, "warn")
  end
  local id = first.id
  local group: integer
  local count = 0
  local function join()
    if group then
      api.undo_group_join(group)
      return
    end
    local ok, opened = pcall(api.undo_group_open) as (boolean, integer | string)
    if ok then
      group = opened as integer
    else
      paw.notify("each lyric is an undo step of its own: " .. tostring(opened), "warn")
    end
  end
  local function put(text: string): boolean
    local words: {string} = {}
    for w in text:gmatch("%S+") do
      words[#words + 1] = w
    end
    local note, place = find(portion, id)
    if #words == 0 or not note then
      return note ~= nil
    end
    join()
    for k, w in ipairs(words) do
      portion.clip:set_note(place, {lyric = w})
      count = count + 1
      note.lyric = w
      if k < #words then
        local after = next_note(portion, note)
        if not after then
          paw.notify(string.format("%d lyric%s: no note for the rest", count, count == 1 and "" or "s"), "warn")
          return false
        end
        id = after.id
        note, place = find(portion, id)
      end
    end
    return true
  end
  local function advance(): boolean
    local note = find(portion, id)
    local after = note and next_note(portion, note)
    if not after then
      return false
    end
    id = after.id
    view:set(after.pitch, after.start + portion.offset)
    return true
  end
  local function said(): string
    local note = find(portion, id)
    if not note then
      return "the note is gone"
    end
    return paw.music.name(note.pitch) .. (note.lyric and " " .. note.lyric or "")
  end
  local done = false
  local function finish()
    if done then
      return
    end
    done = true
    if group then
      api.undo_group_close(group)
    end
    paw.notify(string.format("%d lyric%s typed", count, count == 1 and "" or "s"))
  end
  paw.ui.input(
    {
      prompt = "lyric: ",
      label = "Type lyrics",
      ghost = "Tab: the next note · Enter: done · Esc: drop this one",
      on_key = function(key: string, text: string): boolean | string
        if key ~= "<Tab>" then
          return nil
        end
        if put(text) and not advance() then
          paw.notify("the last note: Enter ends", "warn")
        end
        return ""
      end,
      preview = function(text: string): string, string
        if text == nil then
          paw.defer(finish, 0)
          return nil
        end
        return said(), nil
      end,
    },
    function(text: string) put(text); finish() end
  )
end

map(
  "<localleader>w",
  function() type_lyrics() end,
  {view = "pianoroll", desc = "Type the lyrics from the note at the cursor on: Tab the next note, Enter done"}
)

--- `gR`: the producer sings the clip again: a derive of the lane that its
--- store wire feeds.
local function sing_again()
  local s = singer()
  if not s then
    return paw.notify("no producer sings this clip: wire its lane into a producer in the part graph", "warn")
  elseif not s.spec then
    return paw.notify(controls.absent_text(s), "warn")
  elseif not s.store then
    return paw.notify(string.format("%s keeps its result in no lane: give it a store wire", s.producer), "warn")
  end
  local ok, err = pcall(lane_derive.derive, s.part, s.store) as (boolean, string)
  if not ok then
    return paw.notify(err, "error")
  end
  paw.notify(string.format("%s sings %s again", s.producer, lane_derive.name(s.part, s.store)))
end

map("gR", function() sing_again() end, {view = "pianoroll", desc = "The producer sings the clip again"})

view.describer(
  "singer",
  function(_: types.Note, portion: Portion): Roll.Described
    local s = controls.singer(portion.clip:get())
    if not s then
      return nil
    end
    local out: Roll.Described = {string.format("sung by %s", s.producer)}
    if not s.spec then
      out[#out + 1] = controls.absent_text(s)
    end
    return out
  end
)

local keybar = require("paw.keybar")
local before = keybar.lines.pianoroll and keybar.lines.pianoroll.n

--- The key bar of the roll in normal mode: the keys of lyrics for a clip
--- that a producer sings, else the keys before.
local function normal_keys(): {KeybarModule.Entry}
  if singer() then
    return {
      {"<localleader>w", "lyrics"},
      {"gR", "sing again"},
      {"<C-w>j", "lanes"},
      {"K", "the singer"},
    }
  end
  if before is {KeybarModule.Entry} then
    return before
  end
  return before and (before as KeybarModule.EntriesFn)() or {}
end
keybar.set("pianoroll", "n", normal_keys)

return M
