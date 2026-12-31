-- Marks besides the notes: signs on chords and along a staff (a row of
-- `notation.signs` for each), text and repeat signs. They are written in the
-- score (`notation.doc`: `event.art`, `score.marks`, `measure.repeat_start`
-- and `barline`), which keeps them with the notes and the clip
-- (`notation.midi`). The ones that play write MIDI when they are written:
-- the row of a sign says how.
local util = paw.util
local view = require("notation")
local D = require("notation.doc")
local midi = require("notation.midi")
local signs = require("notation.signs")
local sign_files = require("notation.sign_files")

local M = {}
local EPS = 1e-6

M.DYNAMICS = midi.DYNAMICS

--- The signs a clip's note carries.
function M.art_of(note)
  local own = note and note.meta and type(note.meta.notation) == "table" and note.meta.notation.art
  return type(own) == "table" and own or {}
end

-- Other extensions' part in the marks goes through paw, not through this
-- module, so that each extension works without the other:
-- - `paw.query.marks` (a registry of the core): what gives the marks of a
--   note. This extension puts its own ("notation", below). The score draws
--   the marks that the others give (the articulations extension: the mark
--   and the technique text of each note's articulation), and writes none.
-- - The event `notation.marked`, after a mark is written in the score:
--   `{ kind = "art", mark, on, clip, before }` (`clip` an id, `before` the
--   clip's notes before), or `{ kind = "technique", text, from, to, clip }`
--   (`to` nil: to the end).
local marked = paw.events.event("notation.marked")

--- Tell the other extensions that a mark was written (`notation.marked`).
function M.tell(what)
  what.clip = type(what.clip) == "table" and what.clip.id or what.clip
  paw.emit(marked, what)
end

-- The marks written in the score, for `:select`, `:vimgrep` and the pickers.
paw.query.marks:put("notation", function(note) return { art = signs.names(M.art_of(note)) } end)

--- Write a sign (a row of `notation.signs`, with its values `set` or without) on
--- chords of the score, by their event ids (the chord under the cursor's, a
--- selection's), or take it away with `want` false. With `want` nil it is
--- toggled: on for all unless all have it. Returns whether it is on.
function M.write(sign, set, ids, want)
  if #ids == 0 then return nil end
  local on
  local clip = view:clip()
  local before = clip and paw.events.listened("notation.marked") and clip:notes() or nil
  view:write(function(sc)
    local evs = {}
    for _, id in ipairs(ids) do
      local mi, _, _, _, ev = D.find(sc, id)
      if ev and ev.kind == "chord" then evs[#evs + 1] = { ev = ev, mi = mi } end
    end
    if #evs == 0 then return false end
    on = want or false
    for _, x in ipairs(evs) do
      if want == nil and not signs.has(x.ev, sign, set) then on = true end
    end
    for _, x in ipairs(evs) do
      signs.set(x.ev, sign, on, set)
      D.touch(sc, x.mi)
    end
  end)
  if before and on ~= nil then M.tell({ kind = "art", mark = sign.name, on = on, clip = clip, before = before }) end
  return on
end

--- Take the signs of some families (`{ [family] = true }`, nil for all) from
--- chords, by their event ids. Returns how many went.
function M.clear(families, ids)
  local count, names = 0, {}
  local clip = view:clip()
  local before = clip and paw.events.listened("notation.marked") and clip:notes() or nil
  view:write(function(sc)
    for _, id in ipairs(ids) do
      local mi, _, _, _, ev = D.find(sc, id)
      for _, shown in ipairs(ev and signs.of(ev) or {}) do
        if not families or families[shown.sign.family] then
          signs.set(ev, shown.sign, false)
          count, names[shown.sign.name] = count + 1, true
        end
      end
      if mi then D.touch(sc, mi) end
    end
    return count > 0
  end)
  for name in pairs(before and names or {}) do
    M.tell({ kind = "art", mark = name, on = false, clip = clip, before = before })
  end
  return count
end

-- Marks along the score -----------------------------------------------------------------------

--- A place in the score for a beat of the clip: `{ measure, at }`.
function M.ref(sc, beat)
  local mi, at = view.where(sc, beat)
  D.ensure(sc, mi)
  return { measure = sc.measures[mi].id, at = D.ratio(at) }, mi
end

local KINDS = { dyn = "dynamic", cresc = "hairpin", dim = "hairpin", text = "text", slur = "slur" }

--- Put a mark at a beat of the open clip, replacing one of its kind there,
--- or take it away with `value` false: `{ at, kind = "dyn" | "cresc" |
--- "dim" | "text" | "repeat", value, to }`. (`clip` is the open clip.)
function M.put(_, mark)
  view:write(function(sc)
    if mark.kind == "repeat" then
      local mi, at = view.where(sc, mark.at)
      local here, last = sc.measures[mi], at == 0 and sc.measures[mi - 1]
      local there = here and here.repeat_start or last and last.barline == ":|"
      if mark.value == false and not there then return false end
      D.ensure(sc, mi)
      if mark.value == "start" or (mark.value == false and at == 0) then
        sc.measures[mi].repeat_start = mark.value and true or nil
      end
      local before = at == 0 and sc.measures[mi - 1] or nil
      if before and (mark.value == "end" or mark.value == false) then before.barline = mark.value and ":|" or nil end
      D.touch(sc, mi)
      if before then D.touch(sc, mi - 1) end
      return
    end
    local kind = KINDS[mark.kind]
    local ref, mi = M.ref(sc, mark.at)
    local list = {}
    local f = D.frame(sc)
    local t = midi.at_of(sc, f, ref)
    for _, mk in ipairs(sc.marks or {}) do
      local same = mk.kind == kind and midi.at_of(sc, f, mk.from) == t
      if not same then list[#list + 1] = mk end
    end
    if mark.value ~= false then
      local new = { id = D.id(sc, "k"), kind = kind, from = ref }
      if kind == "dynamic" or kind == "text" then new.value = mark.value end
      if kind == "hairpin" then
        new.value, new.to = mark.kind, M.ref(sc, mark.to)
      end
      list[#list + 1] = new
    end
    sc.marks = list
    D.touch(sc, mi)
  end)
  paw.ui.poke()
end

--- A slur over the notes written from `from` to `to` (clip beats) on a
--- staff (by its index) in a voice, or none there if one starts there.
--- Returns whether there is one now.
function M.slur(_, from, to, staff, voice)
  local on = false
  view:write(function(sc)
    local st = (sc.staves[staff or 1] or sc.staves[1]).id
    local ref, mi = M.ref(sc, from)
    local f = D.frame(sc)
    local t = midi.at_of(sc, f, ref)
    local list, removed = {}, false
    for _, mk in ipairs(sc.marks or {}) do
      if
        mk.kind == "slur"
        and mk.staff == st
        and (mk.voice or 1) == (voice or 1)
        and midi.at_of(sc, f, mk.from) == t
      then
        removed = true
      else
        list[#list + 1] = mk
      end
    end
    if not removed then
      list[#list + 1] = {
        id = D.id(sc, "k"),
        kind = "slur",
        staff = st,
        voice = (voice or 1) > 1 and voice or nil,
        from = ref,
        to = M.ref(sc, to),
      }
      on = true
    end
    sc.marks = list
    D.touch(sc, mi)
  end)
  return on
end

-- On the layout --------------------------------------------------------------------------------

--- Marks of the score as the layout draws them: `{ at, kind = "dyn" |
--- "cresc" | "dim" | "text" | "tempo" | "chord" | "technique" | "line",
--- value, to, sign, shown, id }` in clip beats (`shown` the sign with its values),
--- what goes from note to note, slurs and slides: `{ from, to, staff, to_staff,
--- shown, grace }`, and the signs of rests: `{ at, staff, shown }`. `marks` are the
--- score's (`score.marks`) with `beat(ref)` their places, or a clip's
--- `meta.notation.marks` (in beats) for a layout made without a score.
local function drawn(list, beat, staff_of)
  local marks, slurs, rests = {}, {}, {}
  -- What a popover would write is drawn as a ghost until it is written.
  local ghost = view.ghost and view.ghost.marks or {}
  for _, mk in ipairs(list) do
    local at = beat(mk.from or mk.at)
    if at then
      local first = #marks
      local to = mk.to and beat(mk.to) or at
      if mk.kind == "dynamic" or mk.kind == "dyn" then
        marks[#marks + 1] = { at = at, kind = "dyn", value = mk.value, subito = mk.subito }
      elseif mk.kind == "line" and signs.of_mark(mk).page.at ~= "slope" then
        marks[#marks + 1] = { at = at, kind = "line", value = mk.value, to = to, staff = staff_of(mk.staff) }
      elseif mk.kind == "hairpin" or mk.kind == "cresc" or mk.kind == "dim" then
        local kind = mk.kind == "hairpin" and mk.value or mk.kind
        marks[#marks + 1] = { at = at, kind = kind == "dim" and "dim" or "cresc", to = to, niente = mk.niente }
      elseif mk.kind == "tempo" or mk.kind == "chord" or mk.kind == "technique" then
        marks[#marks + 1] = { at = at, kind = mk.kind, value = mk.value, bpm = mk.bpm, change = mk.change }
      elseif mk.kind == "text" or mk.kind == "repeat" then
        marks[#marks + 1] = { at = at, kind = mk.kind, value = mk.value }
      elseif mk.kind == "slur" or mk.kind == "line" then
        slurs[#slurs + 1] = {
          from = at,
          to = to,
          staff = staff_of(mk.staff),
          voice = mk.voice,
          grace = mk.grace,
          to_staff = mk.to_staff and staff_of(mk.to_staff),
          shown = signs.mark(mk),
          id = mk.id,
        }
      elseif mk.kind == "sign" then
        rests[#rests + 1] =
          { at = at, staff = staff_of(mk.staff), shown = signs.mark(mk), id = mk.id, voice = mk.voice }
      end
      local new = marks[first + 1]
      if new then
        new.shown, new.id = signs.mark(mk), mk.id
        new.sign = new.shown and new.shown.sign
        if new.sign and new.sign.value and new.kind == "technique" then new.value = signs.words(new.shown) end
        new.ghost = mk.id and ghost[mk.id] or nil
      end
    end
  end
  table.sort(marks, function(a, b) return a.at < b.at end)
  signs.end_octaves(marks)
  return marks, slurs, rests
end

--- Whether the score draws a mark that another extension gives over a note.
local function draws(name)
  local sign = signs.get(name)
  return sign ~= nil and sign.family == "articulation"
end

--- What the other sources of `paw.query.marks` give of a clip's notes:
--- `{ art = { ["pitch@beat"] = { [sign] = true } }, marks = { technique
--- texts } }`, or nil when no other source gives anything. A technique
--- text shows where a run of notes changes it, and `ord.` where a text
--- stops.
local function others_marks(clip)
  local sources = {}
  for name, fn in pairs(paw.query.marks:entries()) do
    if name ~= "notation" then sources[#sources + 1] = { name = name, fn = fn } end
  end
  if #sources == 0 then return nil end
  table.sort(sources, function(a, b) return a.name < b.name end)
  local c = clip:get()
  local art, texts, any = {}, {}, false
  for _, source in ipairs(sources) do
    local last
    for _, n in ipairs(clip:notes()) do
      local ok, got = pcall(source.fn, n, c)
      if not ok then
        paw.api.log("notation marks of " .. source.name .. ": " .. tostring(got), "warn")
        break
      end
      got = got or {}
      local key = n.pitch .. "@" .. string.format("%.3f", n.start)
      for _, mark in ipairs(got.art or {}) do
        if draws(mark) then
          art[key] = art[key] or {}
          art[key][mark], any = true, true
        end
      end
      if got.text ~= last then
        local text = got.text or (last and "ord.")
        if text then
          texts[#texts + 1], any = { at = n.start, kind = "technique", value = text }, true
        end
        last = got.text
      end
    end
  end
  return any and { art = art, marks = texts } or nil
end

local function marks_of(layout, c)
  local sc = layout.doc
  if not sc then
    local own = view.own(c)
    local list = {}
    for _, mk in ipairs(own.marks or {}) do
      list[#list + 1] = mk
    end
    for _, sl in ipairs(own.slurs or {}) do
      list[#list + 1] = { kind = "slur", at = sl.from, to = sl.to, staff = sl.staff }
    end
    return drawn(list, function(x) return x end, function(s) return s or 1 end)
  end
  return drawn(
    sc.marks or {},
    function(ref) return midi.beat_of(sc, ref) end,
    function(s) return D.staff_index(sc, s) or 1 end
  )
end

--- Whether a drawn mark is a hairpin, which goes with the notes in the
--- MusicXML of a layout.
local function is_wedge(mk) return mk.sign ~= nil and mk.sign.mark == "hairpin" end

--- The signs of an event of its own, as a copy to put more on: a score's events are
--- laid out once and kept.
local function own_art(layout, ev)
  if not layout.doc or ev.own_art == nil then ev.own_art = ev.art or false end
  return util.merge(ev.own_art or {}, {})
end

--- Put the signs of rests on what a staff has at their beat: the event of
--- their voice, else a rest of another one (`notation.sign_rests`).
--- `ev.rest_marks` gives the marks by the name of the sign, and `rests` of the staff
--- names them all: a page that keeps the ink of the staff draws it again.
local function decorate_rests(layout, rests)
  for _, rest in ipairs(rests) do
    local found, voices
    local rank = 0
    for _, m in ipairs(layout.measures) do
      local here = rest.at > m.start - EPS and rest.at < m.start + m.length + EPS
      local evs = here and m.staves[rest.staff] or {}
      for _, ev in ipairs(evs) do
        local over = ev.start < rest.at + EPS and ev.start + ev.length > rest.at + EPS
        local mine = over and (ev.voice == (rest.voice or 1) and 3 or ev.kind == "rest" and 2 or 1) or 0
        if mine > rank then
          found, voices, rank = ev, evs, mine
        end
      end
    end
    if found then
      local name = rest.shown.sign.name
      if not found.rest_marks then own_art(layout, found) end
      local art = util.merge(found.art or {}, {})
      art[name] = signs.setting(rest.shown) or true
      found.art = art
      found.rest_marks = found.rest_marks or {}
      found.rest_marks[name] = rest.id
      local shown = rest.shown
      voices.rests =
        table.concat({ voices.rests or "", rest.id, name, shown.value or "", shown.second or "", shown.away }, " ")
    end
  end
end

--- Put the marks on a layout's measures and events, for drawing and export:
--- `ev.art`, `ev.lyric`, `ev.slurs` ("start", "stop"), `m.marks`,
--- `m.directions` (MusicXML), `m.repeat_start`, `m.repeat_end`.
function M.decorate(layout, clip)
  local c = clip:get()
  local marks, slurs, rests = marks_of(layout, c)
  -- What other extensions draw over the notes and along the score.
  local extras = others_marks(clip)
  -- A score's events are kept, so what was put on them before is taken off first.
  for _, m in ipairs(layout.doc and layout.measures or {}) do
    for _, evs in ipairs(m.staves) do
      evs.rests = nil
      for _, ev in ipairs(evs) do
        if ev.own_art ~= nil then
          ev.art, ev.own_art = ev.own_art or nil, nil
        end
        ev.rest_marks = nil
      end
    end
  end
  for _, mk in ipairs(extras and extras.marks or {}) do
    marks[#marks + 1] = mk
  end
  if extras then table.sort(marks, function(a, b) return a.at < b.at end) end
  for _, m in ipairs(layout.measures) do
    m.marks, m.directions = {}, {}
    local e = m.start + m.length
    for _, mk in ipairs(marks) do
      if mk.at >= m.start - EPS and mk.at < e - EPS then
        m.marks[#m.marks + 1] = mk
        if mk.kind == "dyn" then
          m.directions[#m.directions + 1] =
            { start = mk.at, xml = "<dynamics>" .. sign_files.xml(mk.shown) .. "</dynamics>" }
        elseif is_wedge(mk) then
          m.directions[#m.directions + 1] = { start = mk.at, xml = sign_files.xml(mk.shown) }
        elseif mk.kind == "text" or mk.kind == "technique" or (mk.kind == "tempo" and not mk.bpm) then
          m.directions[#m.directions + 1] =
            { start = mk.at, xml = "<words>" .. tostring(mk.value):gsub("&", "&amp;"):gsub("<", "&lt;") .. "</words>" }
        end
        if mk.kind == "repeat" and mk.value == "start" then m.repeat_start = true end
      end
      if is_wedge(mk) and mk.to and mk.to > m.start + EPS and mk.to <= e + EPS then
        m.directions[#m.directions + 1] = { start = math.min(mk.to, e), xml = sign_files.xml(mk.shown, nil, true) }
      end
      if mk.kind == "repeat" and mk.value == "end" and math.abs(mk.at - e) < 1e-3 then m.repeat_end = true end
      if
        mk.kind == "repeat"
        and mk.value == "end"
        and mk.at >= m.start - EPS
        and mk.at < e - EPS
        and math.abs(mk.at - m.start) < 1e-3
      then
        local before = layout.measures[m.index - 1]
        if before then before.repeat_end = true end
      end
    end
    if not layout.doc then
      -- Articulations and lyrics a MIDI clip's notes carry.
      for _, evs in ipairs(m.staves) do
        for _, ev in ipairs(evs) do
          if ev.kind == "note" and not ev.notes[1].tied then
            local art = {}
            for _, n in ipairs(ev.notes) do
              for k, v in pairs(M.art_of(n)) do
                art[k] = v
              end
              if not ev.lyric and n.lyric and n.lyric ~= "" then ev.lyric = n.lyric end
            end
            ev.art = next(art) and art or nil
          end
        end
      end
    end
    if extras then
      for _, evs in ipairs(m.staves) do
        for _, ev in ipairs(evs) do
          if ev.kind == "note" and not ev.notes[1].tied then
            local art = own_art(layout, ev)
            for _, n in ipairs(ev.notes) do
              for k in pairs(extras.art[n.pitch .. "@" .. string.format("%.3f", ev.start)] or {}) do
                art[k] = true
              end
            end
            ev.art = next(art) and art or nil
          end
        end
      end
    end
  end
  decorate_rests(layout, rests)
  -- Slurs: from the first note at or after their start to the last before
  -- their end, in the voice of the slur where that has one. A score's measures are laid out once and kept, so what was
  -- put on their events before is taken off first.
  if layout.doc then
    for _, m in ipairs(layout.measures) do
      for _, evs in ipairs(m.staves) do
        for _, ev in ipairs(evs) do
          ev.slurs, ev.links = nil, nil
        end
      end
    end
  end
  for _, sl in ipairs(slurs) do
    local first, last
    local function each(staff, found)
      for _, m in ipairs(layout.measures) do
        for _, ev in ipairs(m.staves[staff] or {}) do
          local free = ev.kind == "note" and not ev.notes[1].tied
          if free and ev.start >= sl.from - EPS and ev.start <= sl.to + EPS then found(ev) end
        end
      end
    end
    each(sl.staff, function(ev)
      if sl.grace and not ev.grace then return end
      local own = first and ev.start < first.start + EPS and ev.voice == sl.voice and first.voice ~= sl.voice
      if not first or own then first = ev end
    end)
    each(first and (sl.to_staff or sl.staff) or 0, function(ev)
      if sl.to_staff and ev.start < first.start + EPS then return end
      local own = last and ev.start > last.start - EPS and ev.voice == first.voice
      if not last or own or ev.start > last.start + EPS then last = ev end
    end)
    if first and last and (first ~= last or sl.grace) then
      first.links = first.links or {}
      table.insert(first.links, { to = last, shown = sl.shown, grace = sl.grace, id = sl.id, to_staff = sl.to_staff })
      if sl.shown.sign.mark == "slur" and first ~= last then
        first.slurs = first.slurs or {}
        table.insert(first.slurs, "start")
        last.slurs = last.slurs or {}
        table.insert(last.slurs, "stop")
      end
    end
  end
end

table.insert(view.decorators, M.decorate)
view.marks = M
return M
