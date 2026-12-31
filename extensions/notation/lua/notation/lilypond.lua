-- LilyPond source from score documents (`notation.doc`): each part's
-- staves and voices, values, dots, ties, tuplets, grace notes, a pickup,
-- key, clef and time changes, barlines, repeats and endings, rehearsal
-- marks, tempo marks, dynamics (subito, niente), hairpins, slurs, text,
-- techniques and chord symbols (as text over the staff), articulations,
-- fermatas, ornaments, arpeggios, beams broken by hand, and lyrics in
-- verses with their hyphens and extenders.
--
--   lilypond.write(parts, opts)   -- parts = { { name, score, fifths, key_name } }; opts: the texts of the head
local D = require("notation.doc")
local syllables = require("notation.syllables")
local signs = require("notation.signs")
local sign_files = require("notation.sign_files")
local texts = require("notation.texts")

local M = {}

local W = D.W
local floor = math.floor

local LETTERS = { [0] = "c", "d", "e", "f", "g", "a", "b" }
local ALTER = { [-2] = "eses", [-1] = "es", [0] = "", [1] = "is", [2] = "isis" }
local VALUES = {
  [2 * W] = "\\breve",
  [W] = "1",
  [W / 2] = "2",
  [W / 4] = "4",
  [W / 8] = "8",
  [W / 16] = "16",
  [W / 32] = "32",
  [W / 64] = "64",
  [W / 128] = "128",
}
local CLEFS =
  { treble = "treble", bass = "bass", alto = "alto", tenor = "tenor", treble8 = '"treble_8"', bass8 = '"bass_8"' }
local UNITS = { q = "4", ["q."] = "4.", h = "2", ["h."] = "2.", e = "8", ["e."] = "8.", w = "1" }

local function pitch(n)
  local name = LETTERS[n.step] .. (ALTER[n.alter or 0] or "")
  local o = n.octave - 3
  return name .. (o > 0 and string.rep("'", o) or string.rep(",", -o))
end

local function value(ev) return (VALUES[D.ticks(ev.dur)] or "4") .. string.rep(".", ev.dots or 0) end

local function quote(text) return '"' .. tostring(text):gsub("\\", "\\\\"):gsub('"', '\\"') .. '"' end

--- A key's name ("Eb major") as LilyPond's `\key`.
local function key_of(name, fifths)
  local root, mode = tostring(name or ""):match("^([A-G][#b]?)%s+(%a+)$")
  if not root then
    local major = {
      [-7] = "ces",
      [-6] = "ges",
      [-5] = "des",
      [-4] = "aes",
      [-3] = "ees",
      [-2] = "bes",
      [-1] = "f",
      [0] = "c",
      [1] = "g",
      [2] = "d",
      [3] = "a",
      [4] = "e",
      [5] = "b",
      [6] = "fis",
      [7] = "cis",
    }
    return "\\key " .. (major[fifths or 0] or "c") .. " \\major"
  end
  local letter = root:sub(1, 1):lower()
  local acc = root:sub(2)
  local lily = letter
    .. (acc == "#" and "is" or acc == "b" and ((letter == "e" or letter == "a") and "s" or "es") or "")
  return "\\key " .. lily .. " \\" .. mode
end

--- A length in ticks as `\partial`'s duration.
local function partial(ticks, den)
  local unit = W / den
  if ticks % unit ~= 0 then
    den, unit = 32, W / 32
  end
  return "\\partial " .. den .. "*" .. floor(ticks / unit + 0.5)
end

--- The names of a staff, before its first line and before the others.
local function names_of(part)
  if not part.name then return "" end
  local short = part.short and " shortInstrumentName = " .. quote(part.short) or ""
  return " \\with { instrumentName = " .. quote(part.name) .. short .. " }"
end

--- One part: its staves' music and the lyrics under its voices.
local function part_text(part, pi, first_part)
  local sc = part.score
  local f = D.frame(sc)
  local origin = D.origin(sc)
  local midi = require("notation.midi")
  local write_cmds = require("notation.write")
  -- A pickup when the first bar holds only rests before the clip starts.
  local cut = origin < 0 and -origin or 0
  for _, entry in ipairs(sc.measures[1] and sc.measures[1].voices or {}) do
    local t = 0
    for _, ev in ipairs(entry.events) do
      if t < cut and (ev.kind ~= "rest" or ev.grace or t + D.length(ev) > cut) then cut = 0 end
      t = t + D.length(ev)
    end
  end
  -- The events of every voice in time, and which notes are tied into.
  local voices, tied_in = {}, {}
  for s, st in ipairs(sc.staves) do
    for v = 1, 4 do
      local seq = D.sequence(sc, st.id, v)
      local has = false
      for _, it in ipairs(seq) do
        has = has or it.ev.kind == "chord"
      end
      if has or v == 1 then voices[#voices + 1] = { staff = s, id = st.id, v = v, seq = seq } end
      local prev
      for _, it in ipairs(seq) do
        if it.ev.kind == "chord" and not it.ev.grace then
          if prev and prev.e == it.s then
            local all = true
            for _, n in ipairs(it.ev.notes) do
              local found = false
              for _, p in ipairs(prev.ev.notes) do
                found = found or (p.tie and D.pitch(p) == D.pitch(n))
              end
              all = all and found
            end
            tied_in[it.ev.id] = all
          end
          prev = it
        elseif it.ev.kind == "rest" then
          prev = nil
        end
      end
    end
  end
  -- What is put after a chord (`post`) or before it (`pre`), by event id.
  local post, pre, closing = {}, {}, {}
  local function add(tbl, id, text)
    tbl[id] = tbl[id] or {}
    table.insert(tbl[id], text)
  end
  local top = voices[1]
  --- The event of a voice at a place: the one starting there, else the
  --- one sounding there (`after`: the next to start).
  local function event_at(voice, t, after)
    local best
    for _, it in ipairs(voice.seq) do
      if not it.ev.grace then
        if it.s == t then return it end
        if after and it.s > t then return it end
        if not after and it.s < t then best = it end
      end
    end
    return best or voice.seq[#voice.seq]
  end
  for _, mk in ipairs(sc.marks or {}) do
    local t = midi.at_of(sc, f, mk.from)
    local it = t and event_at(top, t)
    if it then
      local id = it.ev.id
      if mk.kind == "dynamic" then
        local _, after = sign_files.lily(signs.mark(mk))
        add(post, id, after)
        if mk.subito then add(post, id, '_\\markup { \\italic "subito" }') end
      elseif mk.kind == "hairpin" then
        local lily = signs.of_mark(mk).lily
        add(post, id, lily.after)
        local e = midi.at_of(sc, f, mk.to)
        local stop = e and event_at(top, e, true)
        if stop and stop ~= it then add(post, stop.ev.id, lily.stop_after) end
      elseif mk.kind == "text" or mk.kind == "technique" then
        local shown = signs.mark(mk)
        local words = shown and shown.sign.value and sign_files.words(shown) or "\\italic " .. quote(mk.value or "")
        add(post, id, "^\\markup { " .. words .. " }")
      elseif mk.kind == "chord" then
        add(post, id, "^\\markup { " .. quote(mk.value or "") .. " }")
      elseif mk.kind == "tempo" then
        local tp = write_cmds.parse_tempo(tostring(mk.value or "")) or {}
        if tp.change or not (tp.unit or mk.bpm) then
          add(post, id, "^\\markup { \\italic " .. quote(mk.value or "") .. " }")
        elseif tp.unit and UNITS[tp.unit] then
          add(
            pre,
            id,
            "\\tempo "
              .. (tp.words and (quote(tp.words) .. " ") or "")
              .. UNITS[tp.unit]
              .. " = "
              .. string.format("%g", tp.per)
          )
        else
          add(pre, id, "\\tempo " .. quote(tp.words or mk.value or "") .. " 4 = " .. string.format("%g", mk.bpm))
        end
      elseif (mk.kind == "slur" or mk.kind == "line") and signs.of_mark(mk).lily then
        local sign = signs.of_mark(mk)
        local e = midi.at_of(sc, f, mk.to)
        if e and sign.page.at == "line" then e = e - 1 end
        local own_first = {}
        for _, voice in ipairs(voices) do
          table.insert(own_first, voice.v == (mk.voice or 1) and 1 or #own_first + 1, voice)
        end
        for _, voice in ipairs(own_first) do
          if voice.id == (mk.staff or sc.staves[1].id) then
            local starts, stops, leading = {}, {}, nil
            for _, x in ipairs(voice.seq) do
              if x.ev.kind == "chord" and x.ev.grace then
                leading = leading or x
              elseif x.ev.kind == "chord" then
                if not tied_in[x.ev.id] then
                  stops[#stops + 1] = { at = x.s, voice = voice.v, ev = x.ev, grace = leading and leading.ev }
                  if leading or not mk.grace then starts[#starts + 1] = stops[#stops] end
                end
                leading = nil
              end
            end
            local alone = mk.grace or sign.page.at == "line"
            local a, b = signs.ends(starts, stops, t, e or t - 1, voice.v, alone)
            if a then
              local start = (mk.grace and a.grace or a.ev).id
              local shown = signs.mark(mk)
              local before, after, later = sign_files.lily(shown)
              local _, stop, after_all = sign_files.lily(shown, true)
              for tbl, text in pairs({ [pre] = before, [post] = after, [closing] = later }) do
                if text ~= "" then add(tbl, start, text) end
              end
              if stop ~= "" then add(post, b.ev.id, stop) end
              if after_all ~= "" then add(closing, b.ev.id, after_all) end
              break
            end
          end
        end
      end
    end
  end
  local rest_signs = sign_files.on_rests(sc)
  --- The signs that were put on a rest: what follows its value, and what comes
  --- after all that is on it.
  local function rest_text(key)
    local own, last = "", ""
    for _, one in ipairs(rest_signs[key] and signs.of(rest_signs[key]) or {}) do
      local _, after, later = sign_files.lily(one)
      own, last = own .. after, last .. later
    end
    return own, last
  end
  for _, voice in ipairs(voices) do
    local words = {}
    local function w(x) words[#words + 1] = x end
    local is_top = voice == top
    local first_of_staff = voice.v == 1
    if first_of_staff then
      w("\\clef " .. (CLEFS[sc.staves[voice.staff].clef] or "treble"))
      local m1 = sc.measures[1]
      w(key_of(m1 and m1.key and m1.key.name or part.key_name, m1 and m1.key and m1.key.fifths or part.fifths))
      w("\\numericTimeSignature")
    end
    if #voices > 1 and sc.staves[voice.staff] then
      local count = 0
      for _, other in ipairs(voices) do
        if other.staff == voice.staff then count = count + 1 end
      end
      if count > 1 then w(({ "\\voiceOne", "\\voiceTwo", "\\voiceThree", "\\voiceFour" })[voice.v]) end
    end
    local by_measure = {}
    for _, it in ipairs(voice.seq) do
      by_measure[it.mi] = by_measure[it.mi] or {}
      table.insert(by_measure[it.mi], it)
    end
    for mi, m in ipairs(sc.measures) do
      local meter = f.meters[mi]
      local len = f.lengths[mi]
      local skip = mi == 1 and cut or 0
      if first_of_staff then
        if mi == 1 and skip > 0 then w(partial(len - skip, meter[2])) end
        if m.key and mi > 1 then w(key_of(m.key.name, m.key.fifths)) end
        if m.clef and m.clef[voice.id] and mi > 1 then w("\\clef " .. (CLEFS[m.clef[voice.id]] or "treble")) end
        if mi == 1 or m.meter then
          if m.meter_symbol then
            w("\\defaultTimeSignature")
          elseif mi > 1 then
            w("\\numericTimeSignature")
          end
          w(
            "\\time "
              .. (meter.groups and (table.concat(meter.groups, ",") .. " ") or "")
              .. meter[1]
              .. "/"
              .. meter[2]
          )
        end
      end
      if is_top and first_part then
        if m.rehearsal then w("\\mark " .. quote(m.rehearsal)) end
        local before = sc.measures[mi - 1]
        if m.volta and not (before and before.volta == m.volta) then
          w("\\set Score.repeatCommands = #'((volta \"" .. m.volta .. '."))')
        end
        if m.repeat_start and not (before and before.barline) then w('\\bar ".|:"') end
      end
      local items = by_measure[mi]
      if not items or #items == 0 then
        local silence = voice.v == 1 and "R1*" or "s1*"
        local own, later = rest_text(mi .. ":" .. voice.id)
        w(silence .. meter[1] .. "/" .. meter[2] .. own)
        if later ~= "" then w(later) end
      else
        local open_tuplet, graces = nil, {}
        for _, it in ipairs(items) do
          local ev = it.ev
          local at = it.s - f.starts[mi]
          if not (skip > 0 and at + D.length(ev) <= skip and not ev.grace) then
            if open_tuplet and (not ev.tuplet or ev.tuplet.id ~= open_tuplet) and not ev.grace then
              w("}")
              open_tuplet = nil
            end
            if ev.grace then
              graces[#graces + 1] = ev
            else
              if ev.tuplet and ev.tuplet.id ~= open_tuplet then
                w("\\tuplet " .. ev.tuplet.actual .. "/" .. ev.tuplet.normal .. " {")
                open_tuplet = ev.tuplet.id
              end
              if #graces > 0 then
                local g = {}
                for _, ge in ipairs(graces) do
                  local ps = {}
                  for i, n in ipairs(ge.notes) do
                    ps[i] = pitch(n)
                  end
                  g[#g + 1] = (#ps > 1 and ("<" .. table.concat(ps, " ") .. ">") or ps[1])
                    .. value(ge)
                    .. table.concat(post[ge.id] or {})
                end
                w(
                  (graces[1].grace == "appoggiatura" and "\\appoggiatura" or "\\acciaccatura")
                    .. " { "
                    .. table.concat(g, " ")
                    .. " }"
                )
                graces = {}
              end
              for _, x in ipairs(pre[ev.id] or {}) do
                w(x)
              end
              if ev.kind == "rest" then
                local own, later = rest_text(ev.id)
                w("r" .. value(ev) .. own .. table.concat(post[ev.id] or {}))
                if later ~= "" then w(later) end
              else
                local ps = {}
                local all_tied = #ev.notes > 0
                for i, n in ipairs(ev.notes) do
                  ps[i] = pitch(n) .. ((n.tie and #ev.notes > 1) and "~" or "")
                  all_tied = all_tied and n.tie
                end
                local after = {}
                for _, one in ipairs(signs.of(ev)) do
                  local digits = one.sign.value and one.sign.value.digits and one.value
                  local rest_of = digits and signs.with(one.sign, { value = digits:sub(#ps, -1) }) or one
                  local before, behind, later = sign_files.lily(rest_of, false, ev.dur)
                  for i = 1, digits and #ps > 1 and #digits or 0 do
                    ps[math.min(i, #ps)] = ps[math.min(i, #ps)]
                      .. select(2, sign_files.lily(signs.with(one.sign, { value = digits:sub(i, i) })))
                    behind = ""
                  end
                  if before ~= "" then w((before:gsub("%s+$", ""))) end
                  if later ~= "" then add(closing, ev.id, later) end
                  -- The strokes of a tremolo are a part of the length of the note.
                  table.insert(after, one.sign.page.at == "stem" and 1 or #after + 1, behind)
                end
                local strokes = after[1] and after[1]:match("^:%d+$") and table.remove(after, 1) or ""
                local text = (#ps > 1 and ("<" .. table.concat(ps, " ") .. ">") or ps[1]) .. value(ev)
                text = text .. strokes
                if #ev.notes == 1 and ev.notes[1].tie then text = text .. "~" end
                if ev.beam == "break" then text = text .. "\\noBeam" end
                local own, last = rest_text(ev.id)
                w(text .. table.concat(after) .. own .. table.concat(post[ev.id] or {}))
                for _, x in ipairs(closing[ev.id] or {}) do
                  w(x)
                end
                if last ~= "" then w(last) end
              end
            end
          end
        end
        if open_tuplet then w("}") end
      end
      if is_top and first_part then
        local after = sc.measures[mi + 1]
        local ends_volta = m.volta and not (after and after.volta == m.volta)
        local bar = m.barline
        if bar == ":|" and after and after.repeat_start then
          w('\\bar ":|.|:"')
        elseif bar == ":|" then
          w('\\bar ":|."')
        elseif bar == "||" or bar == "|." then
          w('\\bar "' .. bar .. '"')
          if after and after.repeat_start then w('\\bar ".|:"') end
        end
        if ends_volta then w("\\set Score.repeatCommands = #'((volta #f))") end
      end
      w("|")
    end
    voice.text = table.concat(words, " ")
    -- Lyrics, a verse at a time, a syllable to each chord not tied into.
    voice.verses = {}
    local chords = syllables.chords(sc, voice.id, voice.v)
    for verse = 1, syllables.verses(chords) do
      local line = syllables.line(chords, verse)
      local syl = {}
      for i in ipairs(chords) do
        local s = line[i]
        syl[i] = s and s.words and quote(table.concat(s.words, "~")) .. (s.hyphen and " --" or s.held and " __" or "")
          or "_"
      end
      voice.verses[verse] = table.concat(syl, " ")
    end
  end
  -- Staves of voices, lyrics under the voice they follow.
  local staves = {}
  for s in ipairs(sc.staves) do
    local lines = {}
    local lyric_lines = {}
    for _, voice in ipairs(voices) do
      if voice.staff == s then
        local name = "p" .. pi .. "s" .. s .. "v" .. voice.v
        local melisma = #voice.verses > 0 and "\\set melismaBusyProperties = #'(tieMelismaBusy) " or ""
        lines[#lines + 1] = '      \\new Voice = "' .. name .. '" { ' .. melisma .. voice.text .. " }"
        for _, text in ipairs(voice.verses) do
          lyric_lines[#lyric_lines + 1] = '    \\new Lyrics \\lyricsto "' .. name .. '" { ' .. text .. " }"
        end
      end
    end
    local with = #sc.staves == 1 and names_of(part) or ""
    staves[#staves + 1] = "    \\new Staff" .. with .. " <<\n" .. table.concat(lines, "\n") .. "\n    >>"
    for _, l in ipairs(lyric_lines) do
      staves[#staves + 1] = l
    end
  end
  if #sc.staves > 1 then
    return "  \\new PianoStaff" .. names_of(part) .. " <<\n" .. table.concat(staves, "\n") .. "\n  >>"
  end
  return table.concat(staves, "\n")
end

--- LilyPond source for score parts (as `notation.musicxml.write` takes
--- them). `heading`: the texts of the head (`notation.texts`).
function M.write(parts, heading)
  local body = {}
  for i, p in ipairs(parts) do
    if p.group then body[#body + 1] = "  \\new " .. (p.group.through and "StaffGroup" or "ChoirStaff") .. " <<" end
    body[#body + 1] = part_text(p, i, i == 1)
    if p.group_end then body[#body + 1] = "  >>" end
  end
  local head = {}
  for _, field in ipairs(texts.fields) do
    local text = heading and heading[field.name]
    if text and text ~= "" then head[#head + 1] = "  " .. field.lily .. " = " .. quote(text) .. "\n" end
  end
  return '\\version "2.24.0"\n\\header {\n'
    .. table.concat(head)
    .. "  tagline = ##f\n}\n\n\\score {\n  <<\n"
    .. table.concat(body, "\n")
    .. "\n  >>\n  \\layout { }\n}\n"
end

return M
