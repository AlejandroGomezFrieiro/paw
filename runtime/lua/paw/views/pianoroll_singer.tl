local api = require("paw.api")
local util = require("paw.util")
local lanes = require("paw.editor.lanes")
local controls = require("paw.editor.controls")
local lane_derive = require("paw.lane_derive")
local lyrics = require("paw.lyrics")
local timegrid = require("paw.timegrid")
local ruler = require("paw.ruler")
local marks = require("paw.extmarks")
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

--- A clip with lyrics in the piano roll: the singer of the clip (a
--- producer node of its part that reads its lane, else the kind of its
--- part) in the header, the phoneme row (a lane of the clip), `\w` to
--- type the lyrics from the note at the cursor on, and `gR` to sing
--- again. The fields and the curves of the singer are in the note line
--- and the lanes of a note (paw/editor/controls.tl). The keys of the
--- scope `pianoroll.sung` hold while the clip has a singer. A singer of a
--- kind of part also gives the ruler row `sung` and the line of the
--- pitch that it sang. While a producer is absent, its data shows and no
--- key changes it.
local record M
  --- How far `+` and `-` move a phoneme, in ticks: 5 ticks of 480 to a
  --- beat, as OpenUtau counts them.
  STEP_TICKS: integer
end
M.STEP_TICKS = timegrid.TPQ // 96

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

--- Where phoneme `p` of `note` starts, in beats of the clip.
local function beat_of(note: types.Note, p: Phoneme): number
  return note.start + timegrid.beat(p.tick)
end

--- Phoneme `p` of `note` as a message names it: `u +5 ms`.
local function phoneme_said(s: Singer, note: types.Note, p: Phoneme): string
  local ms = controls.phoneme_ms(s, note, p)
  local name = controls.phoneme_name(s, note, p.phoneme)
  return ms ~= 0 and string.format("%s %+d ms", name, ms) or name
end

--- The phoneme lane of the window of the roll that has the keys, or nil.
local function phoneme_lane(): Lane
  local clip = view:clip()
  local state = clip and view:lanes(clip)
  local lane = state and lanes.focused(state)
  return lane and lane.kind == "phonemes" and lane or nil
end

local NO_SINGER = "no singer sings this clip"

--- The phoneme row along its time: the phonemes of each note that shows,
--- at the beats where they start, faint while the singer works on them.
local function phonemes_along(ctx: Context): types.RollLaneAlong
  local s = controls.singer(ctx.info)
  local out: {types.RollLaneMark} = {}
  if not s then
    return {marks = out}
  end
  local notes = ctx.clip:notes({from = ctx.from - 1, to = ctx.to + 1})
  table.sort(notes, function(a: types.Note, b: types.Note): boolean return a.start < b.start end)
  for _, note in ipairs(notes) do
    local list, waits = controls.phonemes(s, note)
    for i, p in ipairs(list) do
      out[#out + 1] = {
        beat = beat_of(note, p),
        text = controls.phoneme_name(s, note, p.phoneme),
        style = waits and "Faint" or ctx.hue.fg,
        note = note.id,
        index = i,
      }
    end
  end
  return {marks = out}
end

--- The phoneme row at the cursor: with the keys, the phoneme of the note
--- at the cursor that the row chose is lit, and the text names it.
local function phoneme_here(ctx: Context): types.RollLaneHere
  local s = controls.singer(ctx.info)
  if not s then
    return {line = {{x = 0, text = util.fit(NO_SINGER, ctx.width), style = "Faint"}}}
  end
  local note = ctx.under_note
  if not note then
    return {}
  end
  local list = controls.phonemes(s, note)
  local chosen = index_of(ctx.lane, list)
  local p = list[chosen]
  if not p then
    return {}
  end
  return {
    text = phoneme_said(s, note, p),
    lit = ctx.focused and {note = note.id, index = chosen, style = "RollCursor"} or nil,
  }
end

local function describe(lane: Lane): contracts.Description
  local lines: contracts.Description = {only = true, title = "Phonemes"}
  local s = singer()
  if not s then
    lines[#lines + 1] = "  " .. NO_SINGER
    return lines
  end
  if controls.absent(s) then
    lines[#lines + 1] = "  " .. controls.absent_text(s)
  end
  local note = note_here()
  if not note then
    lines[#lines + 1] = "  " .. NO_NOTE
    return lines
  end
  local list, waits = controls.phonemes(s, note)
  local chosen = index_of(lane, list)
  lines[#lines + 1] = string.format("  the lyric %q, sung by %s", note.lyric or "", s.name)
  for i, p in ipairs(list) do
    local ticks = string.format("%+d/480 beat", p.tick * 480 // timegrid.TPQ)
    lines[#lines + 1] = string.format(
      "  %s %-4s %s (%+d ms)", i == chosen and "▸" or " ", p.phoneme, ticks, controls.phoneme_ms(s, note, p)
    )
  end
  local kept = type(controls.data(s, note).phonemes) == "table"
  lines[#lines + 1] = kept and "  changed on this note: `x` gives back the singer's phoneme"
    or waits and "  the singer works on the phonemes of the phrase"
    or "  as the singer sings the lyric"
  lines[#lines + 1] = "  `]p` `[p` choose a phoneme, `+` `-` move it 5/480 beat, `c` types it"
  return lines
end

lanes.define(
  {
    name = "phonemes",
    label = function(): string return "Phonemes" end,
    short = function(): string return "phon" end,
    choices = function(clip: objects.Clip): {Lane}
      return controls.has_phonemes(clip and controls.singer(clip:get())) and {{kind = "phonemes"}} or {}
    end,
    before = "velocity",
    used = function(clip: objects.Clip): {Lane}
      return controls.has_phonemes(controls.singer(clip:get())) and {{kind = "phonemes"}} or {}
    end,
    along = phonemes_along,
    here = phoneme_here,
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
    return nil, "no singer sings this clip"
  end
  if change and controls.absent(s) then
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

--- Give the keys to the phoneme row of the roll's clip, with the first
--- phoneme of the note at the cursor lit (`dir` 1), or its last. Adds the
--- row when the window does not show it. Gives the row.
local function enter_phonemes(dir: integer): Lane
  local clip = view:clip()
  local state = clip and view:lanes(clip)
  if not state then
    return nil
  end
  local at = lanes.find(state, {kind = "phonemes"})
  if not at then
    at = lanes.add(state, {kind = "phonemes"})
  end
  lanes.focus(state, at)
  local lane = lanes.focused(state)
  local s, note = singer(), note_here()
  lane.field = dir > 0 and 1 or math.max(1, s and note and #controls.phonemes(s, note) or 1)
  return lane
end

--- `]p` (`dir` 1) and `[p`: the next phoneme, after the last one of a note
--- the first of the next note. On the notes, they give the keys to the
--- phoneme row first, on the first (`]p`) or last (`[p`) phoneme of the
--- note at the cursor.
local function by_phoneme(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local lane = phoneme_lane()
    local count = ctx.count or 1
    if not lane then
      lane = enter_phonemes(dir)
      count = count - 1
      if not lane then
        return
      end
    end
    for _ = 1, count do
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
  end
end

--- `+` (`dir` 1) and `-`: the phoneme at the cursor `STEP_TICKS` later or earlier.
local function shift(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local h, why = here(true)
    if not h then
      return paw.notify(why, "warn")
    end
    local p = h.list[h.at]
    p.tick = p.tick + dir * M.STEP_TICKS * (ctx.count or 1)
    keep(h, h.list, "phoneme " .. phoneme_said(h.singer, h.note, p))
  end
end

--- `c`: type the phoneme at the cursor; words apart by spaces or commas
--- become phonemes of their own at its place.
local function type_phoneme()
  local h, why = here(true)
  if not h then
    return paw.notify(why, "warn")
  end
  local typed = h.list[h.at]
  local shown = controls.phoneme_name(h.singer, h.note, typed.phoneme)
  paw.ui.input(
    {prompt = string.format("phoneme (%s): ", shown), text = shown},
    function(text: string)
      local out: {Phoneme} = {}
      for k, p in ipairs(h.list) do
        if k ~= h.at then
          out[#out + 1] = p
        else
          for _, w in ipairs(controls.typed_phonemes(h.singer, h.note, text)) do
            out[#out + 1] = {phoneme = w, tick = typed.tick}
          end
        end
      end
      if #out < #h.list then
        return paw.notify("a phoneme is a word: `x` gives back the singer's phoneme", "warn")
      end
      keep(h, out, "phonemes " .. controls.phonemes_text(h.singer, h.note, out))
    end
  )
end

--- `x`: the phoneme at the cursor as the singer sings it.
local function restore()
  local h, why = here(true)
  if not h then
    return paw.notify(why, "warn")
  end
  local own = controls.split(h.singer, h.note)
  local list = h.list
  if own[h.at] then
    list[h.at] = {phoneme = own[h.at].phoneme, tick = own[h.at].tick}
  elseif #own > 0 then
    list = own
  end
  local p = list[math.min(h.at, #list)]
  keep(
    h, list, "phoneme " .. controls.phoneme_name(h.singer, h.note, p.phoneme) .. " as " .. h.singer.name .. " sings it"
  )
end

local map = paw.keymap.set

local function pmap(lhs: string, rhs: contracts.KeyFn, desc: string, opts?: paw.keymap.MapOptions)
  local o: paw.keymap.MapOptions = opts or {}
  o.view, o.desc = "pianoroll.lane.phonemes", desc
  map(lhs, rhs, o)
end
pmap("]p", by_phoneme(1), "The next phoneme", {motion = true})
pmap("[p", by_phoneme(-1), "The phoneme before", {motion = true})
pmap("w", function(ctx: contracts.KeyContext) view:to_note(1, ctx.count) end, "The next note", {motion = true})
pmap("b", function(ctx: contracts.KeyContext) view:to_note(-1, ctx.count) end, "The note before", {motion = true})
pmap("+", shift(1), "The phoneme 5/480 beat later", {role = "main+"})
pmap("-", shift(-1), "The phoneme 5/480 beat earlier", {role = "main-"})
pmap("<C-a>", shift(1), "The phoneme later by the count", {role = "main+"})
pmap("<C-x>", shift(-1), "The phoneme earlier by the count", {role = "main-"})
pmap("c", function() type_phoneme() end, "Type the phoneme")
pmap("x", function() restore() end, "The phoneme as the singer sings it")

paw.ui.keybar.set(
  "pianoroll.lane.phonemes",
  "n",
  {{"]p", "phoneme"}, {"+", "later"}, {"-", "earlier"}, {"c", "type"}, {"x", "singer's"}, {"K", "phonemes"}}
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
--- `Enter` keeps it and stops, `Esc` drops the one being typed. The
--- syllables of the text (`paw.lyrics.split`: `twin-kle` is two) fill the
--- notes in order. The syllables after the last note wait for new
--- notes, and when all fit, no syllable of the clip waits. All of it is
--- one undo step. The prompt keeps the id of its note, so an edit
--- of the clip while it is open does not move it to another note. With
--- no note at the cursor, the prompt still takes the text, so that the
--- text does not run as keys, and Enter changes nothing.
local function type_lyrics()
  local first, _, portion = note_here()
  if not first then
    paw.ui.input(
      {prompt = "lyric: ", label = "Type lyrics", ghost = NO_NOTE},
      function() paw.notify(NO_NOTE .. ": no lyric typed", "warn") end
    )
    return
  end
  local id = first.id
  local group: integer
  local count, left = 0, 0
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
    local words, bad = lyrics.split(text)
    if not words then
      paw.notify(bad, "warn")
      return false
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
          local rest = {table.unpack(words, k + 1)}
          lyrics.set_waiting(portion.clip.id, rest)
          left = #rest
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
    if group and left == 0 and #lyrics.waiting(portion.clip:get()) > 0 then
      join()
      lyrics.set_waiting(portion.clip.id, {})
    end
    if group then
      api.undo_group_close(group)
    end
    local lyrics_typed = string.format("%d lyric%s", count, count == 1 and "" or "s")
    if left > 0 then
      return paw.notify(string.format("%s: %d wait%s for a note", lyrics_typed, left, left == 1 and "s" or ""))
    end
    paw.notify(lyrics_typed .. " typed")
  end
  paw.ui.input(
    {
      prompt = "lyric: ",
      label = "Type lyrics",
      ghost = "<Tab>: the next note · <CR>: done · <Esc>: drop this one",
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
          paw.after_turn(finish)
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

map(
  "<localleader>L",
  function() paw.cmd("lyrics") end,
  {
    view = "pianoroll",
    desc = "The lyric sheet of the clip: a line for each phrase, `:w` puts the syllables on the notes",
  }
)

--- A new note after the last note with a lyric takes the first syllable
--- that waits (`paw.lyrics.take_waiting`). The message comes after the
--- message of the key that added the note.
view.entering(
  "lyrics",
  function(note: objects.NoteInput, clip: objects.Clip)
    local took, left = lyrics.take_waiting(clip, note)
    if took then
      local said = string.format(
        "took %q: %s", took, left == 0 and "none wait" or left .. (left == 1 and " waits" or " wait")
      )
      paw.after_turn(function() paw.notify(said) end)
    end
  end
)

--- `gR` with the singer of a kind of part: it sings the clip again.
local function kind_sings_again(s: Singer)
  if not s.kind.sing_again then
    return paw.notify(string.format("%s cannot sing the clip again", s.name), "warn")
  end
  local ok, done, why = pcall(s.kind.sing_again, s.clip.id) as (boolean, boolean | string, string)
  if not ok then
    return paw.notify(tostring(done), "error")
  elseif not done then
    return paw.notify(why or string.format("%s cannot sing the clip again", s.name), "warn")
  end
  paw.notify(string.format("%s sings %s again", s.name, s.clip.name))
end

--- `gR`: the singer sings the clip again. A producer derives the lane that
--- its store wire feeds.
local function sing_again()
  local s = singer()
  if not s then
    return paw.notify("no singer sings this clip: wire its lane into a producer in the part graph", "warn")
  elseif s.kind then
    return kind_sings_again(s)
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

map("gR", function() sing_again() end, {view = "pianoroll", desc = "The singer sings the clip again"})

view.describer(
  "singer",
  function(_: types.Note, portion: Portion): Roll.Described
    local s = controls.singer(portion.clip:get())
    if not s then
      return nil
    end
    local out: Roll.Described = {string.format("sung by %s", s.name)}
    if controls.absent(s) then
      out[#out + 1] = controls.absent_text(s)
    end
    return out
  end
)

-- The keys of a sung clip ------------------------------------------------------------

--- `~`: switch the control that the singer names as its switch on the
--- note at the cursor.
local function switch()
  local s = singer()
  local key = s and s.kind and s.kind.switch
  if not key then
    return paw.notify("the singer names no switch: `~` in the note line switches its field", "warn")
  end
  local note, place, portion = note_here()
  if not note then
    return paw.notify(NO_NOTE, "warn")
  end
  for _, f in ipairs(controls.fields(s)) do
    if f.key == key and f.toggle then
      local change = f.toggle(note, portion.clip)
      portion.clip:set_note(place, change)
      note.meta = change.meta
      return paw.notify(f.text(note, portion.clip))
    end
  end
  paw.notify(string.format("the switch %s of %s is no control with a switch", key, s.name), "warn")
end

--- `\S`: the singer of the kind of part chooses the voice of the part.
local function choose_voice()
  local s = singer()
  if not (s and s.kind and s.kind.choose) then
    return paw.notify(string.format("%s has no voice to choose", s and s.name or "the singer"), "warn")
  end
  local ok, err = pcall(s.kind.choose, s.part) as (boolean, string)
  if not ok then
    paw.notify(err, "error")
  end
end

--- `gh`: the singer of a kind of part sings the note at the cursor. Else,
--- and with no note there, hear the pitch at the cursor.
local function sing_note()
  local s = singer()
  local note, _, portion = note_here()
  if not (s and s.kind and s.kind.audition and note) then
    return view:audition()
  end
  local ok, err = pcall(s.kind.audition, portion.clip.id, note) as (boolean, string)
  if not ok then
    return paw.notify(err, "error")
  end
  paw.notify(string.format("%s sings %s", s.name, note.lyric or paw.music.name(note.pitch)))
end

local function smap(lhs: string, rhs: contracts.KeyFn, desc: string, opts?: paw.keymap.MapOptions)
  local o: paw.keymap.MapOptions = opts or {}
  o.view, o.desc = "pianoroll.sung", desc
  map(lhs, rhs, o)
end
smap("~", function() switch() end, "Switch the singer's switch on the note (the vibrato, for example)")
smap("]p", by_phoneme(1), "The phoneme row: the first phoneme of the note", {motion = true})
smap("[p", by_phoneme(-1), "The phoneme row: the last phoneme of the note", {motion = true})
smap("<localleader>S", function() choose_voice() end, "Choose the voice of the part")
smap("gh", function() sing_note() end, "Hear the note at the cursor sung")

view:key_scope("pianoroll.sung", 80, function(): boolean return singer() ~= nil end)

-- The phrases on the ruler, and the pitch that the voice sang ---------------------------

--- Whether the singer of `clip` gives its phrases: a singer of a kind of part.
local function sings_phrases(clip: objects.Clip): boolean
  local s = controls.singer(clip:get())
  return s ~= nil and s.kind ~= nil and s.kind.phrases ~= nil
end

ruler.row("sung", {priority = 5, hidden = true, sight = false, glyphs = {}, styles = {}})
view.ruler_row("sung", 10, sings_phrases)

marks.namespace(
  "roll.sung",
  {
    sight = false,
    route = "row:sung",
    priority = 5,
    glyphs = {sign = "▏"},
    styles = {
      waiting = "RulerSungWaiting",
      rendering = "RulerSungRendering",
      draft = "RulerSungDraft",
      sung = "RulerSung",
      failed = "RulerSungFailed",
    },
    source = function(ctx: contracts.RulerContext): {contracts.RulerMark}
      local out: {contracts.RulerMark} = {}
      local clip = ctx.view == "pianoroll" and view:clip()
      local s = clip and controls.singer(clip:get())
      if not s then
        return out
      end
      for _, p in ipairs(controls.phrases(s)) do
        local from, to = s.clip.start + p.from, s.clip.start + p.to
        local style = ctx.styles[p.state as string]
        out[#out + 1] = {beat = from, to = to, style = style, priority = 1, kind = "phrase"}
        out[#out + 1] = {
          beat = from,
          sign = ctx.glyphs.sign,
          label = p.state,
          style = style,
          kind = "phrase",
          text = "phrase " .. p.state .. (p.message and ": " .. p.message or ""),
        }
      end
      return out
    end,
  }
)

--- The line of the pitch that the singer of a kind of part sang, over
--- the rows of pitch.
view.pitch_line(
  "sung pitch",
  function(c: types.Clip, from: number, to: number): types.RollPitchLine
    local s = controls.singer(c)
    local line_of = s and s.kind and s.kind.pitch_line
    if not line_of then
      return nil
    end
    local ok, points = pcall(line_of, c, from, to) as (boolean, {{number}})
    return ok and points and {points = points, style = "RollBend"} or nil
  end
)

local keybar = require("paw.keybar")
local before = keybar.lines.pianoroll and keybar.lines.pianoroll.n

--- The key bar of the roll in normal mode: the keys of lyrics for a clip
--- that a singer sings, else the keys before.
local function normal_keys(): {KeybarModule.Entry}
  if singer() then
    return {
      {"<localleader>w", "lyrics"},
      {"]p", "phonemes"},
      {"gR", "sing again"},
      {"gh", "hear"},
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
