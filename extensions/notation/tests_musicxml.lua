-- Tests of MusicXML in and out: hand-written files as MuseScore, Dorico,
-- Sibelius and Finale write them, read into scores, written out and read
-- back to the same score; `:open` and `:import` of them; what the score
-- then plays. Loaded by tests/suite.lua.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local paw = require("paw")
local api = paw.api

local function load()
  if not paw.ext.loaded.notation then paw.ext.load("extensions/notation") end
  return require("notation.musicxml"), require("notation.doc")
end

local HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="no"?>\n'
  .. '<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">\n'

-- A piano piece: two staves, two voices on the upper, a tie over the
-- barline, a slur, a hairpin between dynamics, a tempo mark.
local PIANO = HEAD
  .. [[
<score-partwise version="4.0">
  <work><work-title>Little Piece</work-title></work>
  <identification><creator type="composer">A. Composer</creator></identification>
  <part-list>
    <score-part id="P1"><part-name>Piano</part-name>
      <score-instrument id="P1-I1"><instrument-name>Piano</instrument-name></score-instrument>
      <midi-instrument id="P1-I1"><midi-channel>1</midi-channel><midi-program>1</midi-program></midi-instrument>
    </score-part>
  </part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>2</divisions><key><fifths>2</fifths><mode>major</mode></key>
        <time><beats>4</beats><beat-type>4</beat-type></time><staves>2</staves>
        <clef number="1"><sign>G</sign><line>2</line></clef><clef number="2"><sign>F</sign><line>4</line></clef></attributes>
      <direction placement="above"><direction-type><words>Andante</words></direction-type>
        <direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>72</per-minute></metronome></direction-type>
        <staff>1</staff><sound tempo="72"/></direction>
      <direction placement="below"><direction-type><dynamics><p/></dynamics></direction-type><staff>1</staff></direction>
      <note><pitch><step>F</step><alter>1</alter><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type>
        <stem>up</stem><staff>1</staff><notations><slur type="start" number="1"/></notations></note>
      <note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><staff>1</staff>
        <beam number="1">begin</beam></note>
      <note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><staff>1</staff>
        <beam number="1">end</beam></note>
      <direction placement="below"><direction-type><wedge type="crescendo" number="1"/></direction-type><staff>1</staff></direction>
      <note><pitch><step>A</step><octave>5</octave></pitch><duration>4</duration><tie type="start"/><voice>1</voice><type>half</type>
        <staff>1</staff><notations><tied type="start"/><slur type="stop" number="1"/></notations></note>
      <backup><duration>8</duration></backup>
      <note><pitch><step>A</step><octave>4</octave></pitch><duration>4</duration><voice>2</voice><type>half</type><stem>down</stem><staff>1</staff></note>
      <note><pitch><step>B</step><octave>4</octave></pitch><duration>4</duration><voice>2</voice><type>half</type><stem>down</stem><staff>1</staff></note>
      <backup><duration>8</duration></backup>
      <note><pitch><step>D</step><octave>3</octave></pitch><duration>4</duration><voice>5</voice><type>half</type><staff>2</staff></note>
      <note><chord/><pitch><step>A</step><octave>3</octave></pitch><duration>4</duration><voice>5</voice><type>half</type><staff>2</staff></note>
      <note><pitch><step>G</step><octave>2</octave></pitch><duration>2</duration><voice>5</voice><type>quarter</type><staff>2</staff>
        <notations><articulations><staccato/></articulations></notations></note>
      <note><rest/><duration>2</duration><voice>5</voice><type>quarter</type><staff>2</staff></note>
    </measure>
    <measure number="2">
      <note><pitch><step>A</step><octave>5</octave></pitch><duration>2</duration><tie type="stop"/><voice>1</voice><type>quarter</type>
        <staff>1</staff><notations><tied type="stop"/></notations></note>
      <direction placement="below"><direction-type><wedge type="stop" number="1"/></direction-type><staff>1</staff></direction>
      <direction placement="below"><direction-type><dynamics><f/></dynamics></direction-type><staff>1</staff></direction>
      <note><pitch><step>G</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type><staff>1</staff>
        <notations><articulations><accent/></articulations></notations></note>
      <note><pitch><step>F</step><alter>1</alter><octave>5</octave></pitch><duration>4</duration><voice>1</voice><type>half</type><staff>1</staff>
        <notations><fermata type="upright"/></notations></note>
      <backup><duration>8</duration></backup>
      <note><pitch><step>D</step><octave>2</octave></pitch><duration>8</duration><voice>5</voice><type>whole</type><staff>2</staff></note>
      <barline location="right"><bar-style>light-heavy</bar-style></barline>
    </measure>
  </part>
</score-partwise>
]]

-- A lead sheet in 3/4 with a pickup: chord symbols (with and without the
-- kind's text, a bass, an offset, N.C.), lyrics in two verses with
-- hyphens and an extender, a rehearsal mark and text.
local LEAD = HEAD
  .. [[
<score-partwise version="3.1">
  <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
  <part id="P1">
    <measure number="0" implicit="yes">
      <attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>3</beats><beat-type>4</beat-type></time>
        <clef><sign>G</sign><line>2</line></clef></attributes>
      <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type>
        <lyric number="1"><syllabic>single</syllabic><text>Oh</text></lyric><lyric number="2"><syllabic>single</syllabic><text>And</text></lyric></note>
    </measure>
    <measure number="1">
      <direction placement="above"><direction-type><rehearsal>A</rehearsal></direction-type></direction>
      <harmony><root><root-step>C</root-step></root><kind text="">major</kind></harmony>
      <direction placement="above"><direction-type><words>dolce</words></direction-type></direction>
      <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type>
        <lyric number="1"><syllabic>begin</syllabic><text>hap</text></lyric><lyric number="2"><syllabic>begin</syllabic><text>sing</text></lyric></note>
      <note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type>
        <lyric number="1"><syllabic>end</syllabic><text>py</text></lyric><lyric number="2"><syllabic>end</syllabic><text>ing</text></lyric></note>
      <harmony><root><root-step>A</root-step></root><kind>minor-seventh</kind></harmony>
      <note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type>
        <lyric number="1"><syllabic>single</syllabic><text>day</text><extend/></lyric><lyric number="2"><syllabic>single</syllabic><text>now</text></lyric></note>
    </measure>
    <measure number="2">
      <harmony><root><root-step>F</root-step></root><kind text="">major</kind><bass><bass-step>A</bass-step></bass></harmony>
      <harmony><root><root-step>G</root-step></root><kind>dominant</kind><offset>2</offset></harmony>
      <note><pitch><step>A</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>half</type></note>
      <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type>
        <lyric number="1"><syllabic>single</syllabic><text>the</text></lyric></note>
    </measure>
    <measure number="3">
      <harmony><root><root-step>C</root-step></root><kind>none</kind></harmony>
      <note><pitch><step>C</step><octave>5</octave></pitch><duration>3</duration><voice>1</voice><type>half</type><dot/>
        <lyric number="1"><syllabic>single</syllabic><text>end</text></lyric></note>
      <barline location="right"><bar-style>light-heavy</bar-style></barline>
    </measure>
  </part>
</score-partwise>
]]

-- Key, clef and time signature changes: C (common time), Eb in 3/4, a
-- bass clef written at the end of the bar before (as MuseScore does), C
-- minor in 6/8, the guitar's clef in 3+3+2/8.
local CHANGES = HEAD
  .. [[
<score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>Cello</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>2</divisions><key><fifths>0</fifths></key><time symbol="common"><beats>4</beats><beat-type>4</beat-type></time>
        <clef><sign>G</sign><line>2</line></clef></attributes>
      <note><pitch><step>C</step><octave>5</octave></pitch><duration>8</duration><voice>1</voice><type>whole</type></note>
    </measure>
    <measure number="2">
      <attributes><key><fifths>-3</fifths><mode>major</mode></key><time><beats>3</beats><beat-type>4</beat-type></time></attributes>
      <note><pitch><step>E</step><alter>-1</alter><octave>5</octave></pitch><duration>6</duration><voice>1</voice><type>half</type><dot/></note>
      <attributes><clef><sign>F</sign><line>4</line></clef></attributes>
    </measure>
    <measure number="3">
      <note><pitch><step>C</step><octave>3</octave></pitch><duration>6</duration><voice>1</voice><type>half</type><dot/></note>
    </measure>
    <measure number="4">
      <attributes><key><fifths>-3</fifths><mode>minor</mode></key><time><beats>6</beats><beat-type>8</beat-type></time></attributes>
      <note><pitch><step>C</step><octave>3</octave></pitch><duration>3</duration><voice>1</voice><type>quarter</type><dot/></note>
      <note><pitch><step>G</step><octave>2</octave></pitch><duration>3</duration><voice>1</voice><type>quarter</type><dot/></note>
    </measure>
    <measure number="5">
      <attributes><time><beats>3+3+2</beats><beat-type>8</beat-type></time><clef><sign>G</sign><line>2</line><clef-octave-change>-1</clef-octave-change></clef></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>3</duration><voice>1</voice><type>quarter</type><dot/></note>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>3</duration><voice>1</voice><type>quarter</type><dot/></note>
      <note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type></note>
    </measure>
  </part>
</score-partwise>
]]

-- Repeats with first and second endings, a double and a final barline.
local REPEATS = HEAD
  .. [[
<score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>Flute</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <barline location="left"><bar-style>heavy-light</bar-style><repeat direction="forward"/></barline>
      <attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
      <note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>half</type></note>
    </measure>
    <measure number="2">
      <barline location="left"><ending number="1" type="start">1.</ending></barline>
      <note><pitch><step>D</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>half</type></note>
      <barline location="right"><bar-style>light-heavy</bar-style><ending number="1" type="stop"/><repeat direction="backward"/></barline>
    </measure>
    <measure number="3">
      <barline location="left"><ending number="2" type="start">2.</ending></barline>
      <note><pitch><step>E</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>half</type></note>
      <barline location="right"><ending number="2" type="discontinue"/></barline>
    </measure>
    <measure number="4">
      <note><pitch><step>F</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>half</type></note>
      <barline location="right"><bar-style>light-light</bar-style></barline>
    </measure>
    <measure number="5">
      <note><pitch><step>G</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>half</type></note>
      <barline location="right"><bar-style>light-heavy</bar-style></barline>
    </measure>
  </part>
</score-partwise>
]]

-- Tuplets, grace notes and the marks on chords: a triplet, a quintuplet,
-- an acciaccatura and an appoggiatura, ornaments, an arpeggio, sfz, p
-- subito, a diminuendo to nothing; a pedal and a fingering are not kept.
local TUPLETS = HEAD
  .. [[
<score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>Violin</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>60</divisions><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>
      <note><pitch><step>C</step><octave>5</octave></pitch><duration>20</duration><voice>1</voice><type>eighth</type>
        <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>
        <beam number="1">begin</beam><notations><tuplet type="start" bracket="no"/></notations></note>
      <note><pitch><step>D</step><octave>5</octave></pitch><duration>20</duration><voice>1</voice><type>eighth</type>
        <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification><beam number="1">continue</beam></note>
      <note><pitch><step>E</step><octave>5</octave></pitch><duration>20</duration><voice>1</voice><type>eighth</type>
        <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>
        <beam number="1">end</beam><notations><tuplet type="stop"/></notations></note>
      <note><pitch><step>F</step><octave>5</octave></pitch><duration>12</duration><voice>1</voice><type>16th</type>
        <time-modification><actual-notes>5</actual-notes><normal-notes>4</normal-notes></time-modification><notations><tuplet type="start"/></notations></note>
      <note><pitch><step>G</step><octave>5</octave></pitch><duration>12</duration><voice>1</voice><type>16th</type>
        <time-modification><actual-notes>5</actual-notes><normal-notes>4</normal-notes></time-modification></note>
      <note><pitch><step>A</step><octave>5</octave></pitch><duration>12</duration><voice>1</voice><type>16th</type>
        <time-modification><actual-notes>5</actual-notes><normal-notes>4</normal-notes></time-modification></note>
      <note><pitch><step>B</step><octave>5</octave></pitch><duration>12</duration><voice>1</voice><type>16th</type>
        <time-modification><actual-notes>5</actual-notes><normal-notes>4</normal-notes></time-modification></note>
      <note><pitch><step>C</step><octave>6</octave></pitch><duration>12</duration><voice>1</voice><type>16th</type>
        <time-modification><actual-notes>5</actual-notes><normal-notes>4</normal-notes></time-modification><notations><tuplet type="stop"/></notations></note>
      <note><grace slash="yes"/><pitch><step>D</step><octave>5</octave></pitch><voice>1</voice><type>eighth</type></note>
      <note><pitch><step>C</step><octave>5</octave></pitch><duration>60</duration><voice>1</voice><type>quarter</type>
        <notations><ornaments><trill-mark/></ornaments><technical><fingering>3</fingering></technical></notations></note>
      <note><grace/><pitch><step>B</step><octave>4</octave></pitch><voice>1</voice><type>eighth</type></note>
      <note><pitch><step>A</step><octave>4</octave></pitch><duration>60</duration><voice>1</voice><type>quarter</type>
        <notations><ornaments><mordent/></ornaments></notations></note>
    </measure>
    <measure number="2">
      <direction placement="below"><direction-type><dynamics><sfz/></dynamics></direction-type></direction>
      <direction placement="below"><direction-type><pedal type="start"/></direction-type></direction>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>60</duration><voice>1</voice><type>quarter</type>
        <notations><arpeggiate direction="up"/><articulations><accent/></articulations></notations></note>
      <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>60</duration><voice>1</voice><type>quarter</type><notations><arpeggiate/></notations></note>
      <note><chord/><pitch><step>G</step><octave>4</octave></pitch><duration>60</duration><voice>1</voice><type>quarter</type><notations><arpeggiate/></notations></note>
      <direction placement="below"><direction-type><dynamics><p/></dynamics></direction-type><direction-type><words>subito</words></direction-type></direction>
      <note><pitch><step>E</step><octave>5</octave></pitch><duration>60</duration><voice>1</voice><type>quarter</type>
        <notations><ornaments><inverted-mordent/></ornaments><articulations><tenuto/></articulations></notations></note>
      <direction placement="below"><direction-type><wedge type="diminuendo" number="1"/></direction-type></direction>
      <note><pitch><step>G</step><octave>5</octave></pitch><duration>60</duration><voice>1</voice><type>quarter</type>
        <notations><articulations><strong-accent type="up"/><staccatissimo/></articulations></notations></note>
      <direction placement="below"><direction-type><wedge type="stop" number="1" niente="yes"/></direction-type></direction>
      <note><pitch><step>C</step><octave>6</octave></pitch><duration>60</duration><voice>1</voice><type>quarter</type>
        <notations><ornaments><turn/></ornaments><fermata type="upright">angled</fermata></notations></note>
    </measure>
  </part>
</score-partwise>
]]

-- A zip from Python's zipfile, deflated: fourteen bars of half notes.
local DEFLATED = ""
  .. "504b03041400000008008b28715d9076213e5d00000075000000160000004d4554412d494e462f636f6e7461696e65722e786d6cb3b1afc8cd51284b"
  .. "2d2acecccfb35532d433505248cd4bce4fc9cc4bb7550a0d71d3b550b2b7b349cecf2b49cccc4b2db2b329cacf2f49cbcc492d463015d24a7372740b"
  .. "124b326c958a93f38b52f580862ae9dbd9e82329d647980100504b03041400000008008b28715d5eefda4b41010000190900000900000073636f7265"
  .. "2e786d6ccd96c94ec3301086ef7d8a28f7e0bab450a4a92bb670e5000fe02403b5944df624c0dbe3d481b4c2679c9367c6b37c73f82dc3feb32aa31e"
  .. "b5514dbd8bf9c5328eb0ce9b42d5efbbf8f5254db6f15e2cc0e48dc6a4959a3e94c1a9606d0b040cf1a45486c44962a48a5dfccc7fae6b59a148cb8e"
  .. "10d81400361588f1c2353a6f51a1349dc6a8eeaa0cb505b53149a455661b1a0185ead5406404073639406a1892a1242356c09c71f413fa6a51ac5dcc"
  .. "39c05c3a3bed5c376443ada2fc60b7236cc5bd851e4e6872923d8a0db0d1b20bb8bca2d3922cc130f3d786be51390e80ce80e3d0832cdfec6037df0d"
  .. "63e3b67fd75ec53ea0877040975ea0c770406b2f501a0e68e3057a0a0774e505ba0d0774ed05ba0b07b4f5020594fdcddc64cf9773d33de773133ef7"
  .. "3fd60195cffdaf7540e973ff73fd8fda67e3cfe3fc832316df504b010214031400000008008b28715d9076213e5d0000007500000016000000000000"
  .. "00000000008001000000004d4554412d494e462f636f6e7461696e65722e786d6c504b010214031400000008008b28715d5eefda4b41010000190900"
  .. "0009000000000000000000000080019100000073636f72652e786d6c504b050600000000020002007b000000f90100000000"

--- A score said in plain lines, ids left out: what two scores must share
--- to be the same score.
local function describe(sc)
  local D = require("notation.doc")
  local midi = require("notation.midi")
  local LET = { [0] = "C", "D", "E", "F", "G", "A", "B" }
  local f = D.frame(sc)
  local function beat(t) return string.format("%g", t / D.Q) end
  local out = { "origin " .. beat(D.origin(sc)) }
  local index = {}
  for i, st in ipairs(sc.staves) do
    index[st.id] = i
    out[#out + 1] = "staff " .. i .. " " .. st.clef
  end
  local function keys(t)
    local list = {}
    for k in pairs(t or {}) do
      list[#list + 1] = k
    end
    table.sort(list)
    return table.concat(list, ",")
  end
  for mi, m in ipairs(sc.measures) do
    local line = { "m" .. mi }
    if m.meter then
      line[#line + 1] = "meter "
        .. m.meter[1]
        .. "/"
        .. m.meter[2]
        .. (m.groups and ("(" .. table.concat(m.groups, "+") .. ")") or "")
    end
    if m.meter_symbol then line[#line + 1] = m.meter_symbol end
    if m.key then line[#line + 1] = "key " .. m.key.fifths .. " " .. tostring(m.key.name) end
    if m.clef then
      for id, clef in pairs(m.clef) do
        line[#line + 1] = "clef " .. index[id] .. "=" .. clef
      end
    end
    for _, k in ipairs({ "barline", "repeat_start", "volta", "rehearsal" }) do
      if m[k] then line[#line + 1] = k .. " " .. tostring(m[k]) end
    end
    out[#out + 1] = table.concat(line, " ")
    local entries = {}
    for _, e in ipairs(m.voices) do
      entries[#entries + 1] = e
    end
    table.sort(entries, function(a, b)
      if index[a.staff] ~= index[b.staff] then return index[a.staff] < index[b.staff] end
      return a.voice < b.voice
    end)
    for _, e in ipairs(entries) do
      local evs, tuplets = {}, {}
      for _, ev in ipairs(e.events) do
        local s = ev.kind == "rest" and "r" or ""
        for i, n in ipairs(ev.notes or {}) do
          local acc = (n.alter or 0) > 0 and string.rep("#", n.alter) or string.rep("b", -(n.alter or 0))
          s = s .. (i > 1 and "+" or "") .. LET[n.step] .. acc .. n.octave .. (n.tie and "~" or "")
        end
        s = s .. "/" .. ev.dur[1] .. ":" .. ev.dur[2] .. string.rep(".", ev.dots or 0)
        if ev.tuplet then
          tuplets[ev.tuplet.id] = tuplets[ev.tuplet.id] or (#evs + 1)
          s = s .. "{" .. ev.tuplet.actual .. ":" .. ev.tuplet.normal .. "#" .. tuplets[ev.tuplet.id] .. "}"
        end
        if ev.grace then s = s .. " g" .. ev.grace end
        if ev.art then s = s .. " [" .. keys(ev.art) .. "]" end
        for _, k in ipairs({ "arpeggio", "beam", "lyric" }) do
          if ev[k] then s = s .. " " .. k .. "=" .. tostring(ev[k]) end
        end
        if ev.lyrics then s = s .. " lyrics=" .. table.concat(ev.lyrics, "|") end
        evs[#evs + 1] = s
      end
      out[#out + 1] = "  s" .. index[e.staff] .. "v" .. e.voice .. ": " .. table.concat(evs, "  ")
    end
  end
  local marks = {}
  for _, mk in ipairs(sc.marks or {}) do
    local parts = { mk.kind, beat(midi.at_of(sc, f, mk.from)) }
    if mk.to then parts[#parts + 1] = "to " .. beat(midi.at_of(sc, f, mk.to)) end
    for _, k in ipairs({ "value", "subito", "niente", "bpm", "change", "grace" }) do
      if mk[k] ~= nil then parts[#parts + 1] = k .. "=" .. tostring(mk[k]) end
    end
    if mk.staff then parts[#parts + 1] = "staff " .. tostring(index[mk.staff]) end
    marks[#marks + 1] = table.concat(parts, " ")
  end
  table.sort(marks)
  for _, s in ipairs(marks) do
    out[#out + 1] = "mark " .. s
  end
  for _, b in ipairs(sc.layout and sc.layout.breaks or {}) do
    out[#out + 1] = "break " .. tostring(f.index[b.measure]) .. " " .. b.kind
  end
  return table.concat(out, "\n")
end

--- Read a file's text, write its parts out and read that back: the two
--- scores, the text written, and the file read first.
local function round(text)
  local mx = load()
  local file = assert(mx.parse(text))
  local parts = {}
  for i, p in ipairs(file.parts) do
    parts[i] = { name = p.name, score = p.score, program = p.program, drums = p.drums }
  end
  local out = mx.write(parts, file.texts)
  local again = assert(mx.parse(out))
  return file.parts[1].score, again.parts[1].score, out, file, again
end

local function write_file(path, data)
  local f = assert(io.open(path, "wb"))
  f:write(data)
  f:close()
end

-- Reading -------------------------------------------------------------------------------------

test("musicxml: a piano piece reads as two staves, voices, a tie, a slur, a hairpin and a tempo mark", function()
  local mx = load()
  local file = assert(mx.parse(PIANO))
  eq(file.texts, { title = "Little Piece", composer = "A. Composer" }, "the title and the composer")
  local part = file.parts[1]
  eq(part.name .. " " .. tostring(part.program), "Piano 0", "the part's name and its MIDI program, from 0")
  local text = describe(part.score)
  eq(text:find("staff 1 treble\nstaff 2 bass", 1, true) ~= nil, true, "a grand staff:\n" .. text)
  eq(text:find("m1 meter 4/4 key 2 D major", 1, true) ~= nil, true, "time and key in the first bar")
  eq(text:find("  s1v1: F#5/1:4  E5/1:8  D5/1:8  A5~/1:2", 1, true) ~= nil, true, "the upper voice, tied into bar 2")
  eq(text:find("  s1v2: A4/1:2  B4/1:2", 1, true) ~= nil, true, "the second voice")
  eq(
    text:find("  s2v1: D3+A3/1:2  G2/1:4 [staccato]  r/1:4", 1, true) ~= nil,
    true,
    "MuseScore's voice 5 is the lower staff's first"
  )
  eq(text:find("  s2v1: D2/1:1", 1, true) ~= nil, true, "a whole note in bar 2")
  eq(text:find("m2 barline |.", 1, true) ~= nil, true, "the final barline")
  eq(text:find("mark slur 0 to 2 staff 1", 1, true) ~= nil, true, "the slur, to the A")
  eq(text:find("mark hairpin 2 to 5 value=cresc", 1, true) ~= nil, true, "the hairpin, to the f")
  eq(text:find("mark dynamic 5 value=f", 1, true) ~= nil, true, "the f")
  eq(text:find("mark tempo 0 value=Andante q=72 bpm=72", 1, true) ~= nil, true, "the tempo mark with its bpm")
  eq(mx.skipped_text(file), nil, "nothing left out")
end)

test("musicxml: a second voice that stops before the end of its bar gets rests to the barline", function()
  -- Finale and Dorico leave out the rests at the end of a second voice.
  local mx = load()
  local file = assert(mx.parse(HEAD .. [[
  <score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>Flute</part-name></score-part></part-list>
  <part id="P1">
  <measure number="1">
    <attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time>
      <clef><sign>G</sign><line>2</line></clef></attributes>
    <note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type></note>
    <backup><duration>4</duration></backup>
    <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice><type>quarter</type></note>
  </measure>
  </part>
  </score-partwise>]]))
  local text = describe(file.parts[1].score)
  eq(
    text:find("  s1v2: E4/1:4  r/1:4  r/1:2", 1, true) ~= nil,
    true,
    "the quarter, then rests to the barline:\n" .. text
  )
end)

test("musicxml: a lead sheet keeps its pickup, chord symbols, lyrics in verses, rehearsal mark and text", function()
  local mx, D = load()
  local file = assert(mx.parse(LEAD))
  local sc = file.parts[1].score
  local text = describe(sc)
  eq(D.origin(sc), -2 * D.Q, "a pickup of one beat in 3/4: the bar starts two beats before the clip")
  eq(
    text:find("  s1v1: r/1:2  G4/1:4 lyric=Oh lyrics=And", 1, true) ~= nil,
    true,
    "the pickup's note after the bar's empty start:\n" .. text
  )
  eq(
    text:find("C5/1:4 lyric=hap- lyrics=sing-  B4/1:4 lyric=py lyrics=ing  A4/1:4 lyric=day lyrics=now", 1, true) ~= nil,
    true,
    "hyphens, two verses"
  )
  eq(
    text:find("A4/1:2 lyric=-  G4/1:4 lyric=the", 1, true) ~= nil,
    true,
    "the line after a syllable holds the next note"
  )
  eq(text:find("m2 rehearsal A", 1, true) ~= nil, true, "the rehearsal mark")
  for _, want in ipairs({
    "mark chord 3 value=C",
    "mark chord 5 value=Am7",
    "mark chord 6 value=F/A",
    "mark chord 8 value=G7",
    "mark chord 9 value=N.C.",
    "mark text 3 value=dolce",
  }) do
    eq(text:find(want, 1, true) ~= nil, true, want)
  end
end)

test("musicxml: key, clef and time signature changes are on their bars", function()
  local mx = load()
  local text = describe(assert(mx.parse(CHANGES)).parts[1].score)
  eq(text:find("m1 meter 4/4 common key 0 C major", 1, true) ~= nil, true, "common time in C:\n" .. text)
  eq(text:find("m2 meter 3/4 key -3 Eb major", 1, true) ~= nil, true, "Eb major in 3/4")
  eq(text:find("m3 clef 1=bass", 1, true) ~= nil, true, "the clef written at the end of bar 2 is bar 3's")
  eq(text:find("m4 meter 6/8 key -3 C minor", 1, true) ~= nil, true, "C minor in 6/8")
  eq(text:find("m5 meter 8/8(3+3+2) clef 1=treble8", 1, true) ~= nil, true, "3+3+2/8 in the guitar's clef")
end)

test("musicxml: repeats, first and second endings, double and final barlines", function()
  local mx = load()
  local text = describe(assert(mx.parse(REPEATS)).parts[1].score)
  eq(text:find("m1 meter 2/4 repeat_start true", 1, true) ~= nil, true, "the repeat starts:\n" .. text)
  eq(text:find("m2 barline :| volta 1", 1, true) ~= nil, true, "the first ending, the repeat ends")
  eq(text:find("m3 volta 2", 1, true) ~= nil, true, "the second ending")
  eq(text:find("m4 barline ||", 1, true) ~= nil, true, "a double barline")
  eq(text:find("m5 barline |.", 1, true) ~= nil, true, "the final barline")
end)

test("musicxml: tuplets, grace notes, ornaments and dynamics; what cannot be kept is counted", function()
  local mx = load()
  local file = assert(mx.parse(TUPLETS))
  local text = describe(file.parts[1].score)
  eq(
    text:find("C5/1:8{3:2#1}  D5/1:8{3:2#1}  E5/1:8{3:2#1}  F5/1:16{5:4#4}", 1, true) ~= nil,
    true,
    "a triplet and a quintuplet:\n" .. text
  )
  eq(
    text:find("D5/1:8 gacciaccatura  C5/1:4 [finger,trill]  B4/1:8 gappoggiatura  A4/1:4 [mordent]", 1, true) ~= nil,
    true,
    "grace notes and ornaments"
  )
  eq(
    text:find(
      "C4+E4+G4/1:4 [accent] arpeggio=up  E5/1:4 [prall,tenuto]  G5/1:4 [marcato,staccatissimo]  C6/1:4 [fermata_short,turn]",
      1,
      true
    ) ~= nil,
    true,
    "marks on chords"
  )
  eq(text:find("mark dynamic 4 value=sfz", 1, true) ~= nil, true, "sfz")
  eq(text:find("mark dynamic 5 value=p subito=true", 1, true) ~= nil, true, "p subito")
  eq(text:find("mark hairpin 6 to 7 value=dim niente=true", 1, true) ~= nil, true, "a diminuendo to nothing")
  eq(mx.skipped_text(file), "1 line with no end", "the pedal that nothing lifts is said, not kept")
end)

-- What a file opens as ------------------------------------------------------------------------------

local TYPE = { [4] = "whole", [2] = "half", [1] = "quarter", [0.5] = "eighth", [0.25] = "16th", [0.125] = "32nd" }

--- A `<note>`: "C5", "Bb3", "r" (a rest) or "+E5" (in the chord of the one
--- before), written `value` beats long. `opts`: `tuplet` { actual, normal,
--- what of the nested ones }, `as` its type where it is not the value's,
--- `staff`, `voice`, `head` and `tail` (XML before its pitch and at its end).
local function N(name, value, opts)
  opts = opts or {}
  local chord, step, flat, octave = name:match("^(%+?)([A-G])(b?)(%d)$")
  local lasts = opts.tuplet and value * opts.tuplet[2] / opts.tuplet[1] or value
  return "<note>"
    .. (opts.head or "")
    .. (chord == "+" and "<chord/>" or "")
    .. (step and ("<pitch><step>" .. step .. "</step>" .. (flat == "b" and "<alter>-1</alter>" or "") .. "<octave>" .. octave .. "</octave></pitch>") or "<rest/>")
    .. ((opts.head or ""):find("<grace", 1, true) and "" or ("<duration>" .. math.floor(lasts * 720720 + 0.5) .. "</duration>"))
    .. "<voice>"
    .. (opts.voice or 1)
    .. "</voice><type>"
    .. (opts.as or TYPE[value])
    .. "</type>"
    .. (opts.tuplet and ("<time-modification><actual-notes>" .. opts.tuplet[1] .. "</actual-notes><normal-notes>" .. opts.tuplet[2] .. "</normal-notes></time-modification>") or "")
    .. "<staff>"
    .. (opts.staff or 1)
    .. "</staff>"
    .. (opts.tail or "")
    .. "</note>"
end

local function tuplet_sign(kind, number)
  return '<notations><tuplet type="' .. kind .. '" number="' .. (number or 1) .. '"/></notations>'
end

--- A run of a tuplet's notes, up from C5, with the signs of its ends.
local function run(actual, normal, value)
  local out = {}
  for i = 0, actual - 1 do
    local sign = i == 0 and tuplet_sign("start") or i == actual - 1 and tuplet_sign("stop") or nil
    out[#out + 1] = N(
      ("CDEFGAB"):sub(i % 7 + 1, i % 7 + 1) .. (5 + math.floor(i / 7)),
      value,
      { tuplet = { actual, normal }, tail = sign }
    )
  end
  return table.concat(out)
end

--- A `<part>`: `attributes` (XML before the clefs) and its bars in 4/4.
local function part_xml(id, attributes, bars, staves)
  local out = { '<part id="' .. id .. '">' }
  for i, bar in ipairs(bars) do
    out[#out + 1] = '<measure number="'
      .. i
      .. '">'
      .. (i == 1 and ("<attributes><divisions>720720</divisions>" .. attributes .. "<time><beats>4</beats><beat-type>4</beat-type></time>" .. (staves == 2 and '<staves>2</staves><clef number="1"><sign>G</sign><line>2</line></clef><clef number="2"><sign>F</sign><line>4</line></clef>' or "<clef><sign>G</sign><line>2</line></clef>") .. "</attributes>") or "")
      .. bar
      .. "</measure>"
  end
  return table.concat(out) .. "</part>"
end

local function score_xml(names, parts, inside)
  local list = {}
  for i, name in ipairs(names) do
    list[i] = '<score-part id="P' .. i .. '"><part-name>' .. name .. "</part-name>" .. (inside or "") .. "</score-part>"
  end
  return "<score-partwise><part-list>"
    .. table.concat(list)
    .. "</part-list>"
    .. table.concat(parts)
    .. "</score-partwise>"
end

--- Open a file of that text in a new project. Returns what the message
--- says is left out, and the scores of its parts.
local function open_text(name, text)
  fresh()
  load()
  local path = T.scratch .. "/" .. name .. ".musicxml"
  write_file(path, text)
  paw.commands.exec("open! " .. path)
  local scores = {}
  for i, part in ipairs(paw.parts()) do
    scores[i] = describe(require("notation").score_of(part:clips()[1]:get()))
  end
  return T.last_message():match("; left out: (.-) %(`:w`"), scores
end

local BACK = "<backup><duration>2882880</duration></backup>"
local SMALL = '<grace slash="yes"/>'
local ROLL = "<notations><arpeggiate/></notations>"

for _, case in ipairs({
  {
    "nine notes in a beat, and what follows them",
    { run(9, 8, 0.125) .. N("C5", 1) .. N("r", 2) },
    {
      "s1v1: C5/1:32{9:8#1}  D5/1:32{9:8#1}  E5/1:32{9:8#1}  F5/1:32{9:8#1}  G5/1:32{9:8#1}  A5/1:32{9:8#1}  B5/1:32{9:8#1}  C6/1:32{9:8#1}  D6/1:32{9:8#1}  C5/1:4  r/1:2",
    },
  },
  {
    "seven notes in the time of four",
    { run(7, 4, 0.25) .. N("C5", 1) .. N("r", 2) },
    {
      "s1v1: C5/1:16{7:4#1}  D5/1:16{7:4#1}  E5/1:16{7:4#1}  F5/1:16{7:4#1}  G5/1:16{7:4#1}  A5/1:16{7:4#1}  B5/1:16{7:4#1}  C5/1:4  r/1:2",
    },
  },
  {
    "eleven notes in a beat",
    { run(11, 8, 0.125) .. N("C5", 1) .. N("r", 2) },
    {
      "A5/1:32{11:8#1}  B5/1:32{11:8#1}  C6/1:32{11:8#1}  D6/1:32{11:8#1}  E6/1:32{11:8#1}  F6/1:32{11:8#1}  C5/1:4  r/1:2",
    },
  },
  {
    "a triplet inside a triplet, as one tuplet of nine",
    {
      N("C5", 0.5, { tuplet = { 3, 2 }, tail = tuplet_sign("start", 1) })
        .. N("D5", 0.25, { tuplet = { 9, 4 }, tail = tuplet_sign("start", 2) })
        .. N("E5", 0.25, { tuplet = { 9, 4 } })
        .. N("F5", 0.25, { tuplet = { 9, 4 }, tail = tuplet_sign("stop", 2) })
        .. N("G5", 0.5, { tuplet = { 3, 2 }, tail = tuplet_sign("stop", 1) })
        .. N("C5", 1)
        .. N("r", 2),
    },
    { "s1v1: C5/1:16.{9:8#1}  D5/1:32{9:8#1}  E5/1:32{9:8#1}  F5/1:32{9:8#1}  G5/1:16.{9:8#1}  C5/1:4  r/1:2" },
    "1 nested tuplet (written as one)",
  },
  {
    "the bar of a cue, as long as its bar",
    { N("C5", 1, { head = "<cue/>" }) .. N("D5", 1) .. N("r", 2), N("E5", 4) },
    { "m1 meter 4/4\n  s1v1: r/1:4  D5/1:4  r/1:2\nm2\n" },
    "1 cue note",
  },
  {
    "a bar under a repeat sign, written out",
    {
      N("C5", 4),
      '<attributes><measure-style><measure-repeat type="start">1</measure-repeat></measure-style></attributes>'
        .. N("r", 4),
      '<attributes><measure-style><measure-repeat type="stop"/></measure-style></attributes>' .. N("D5", 4),
    },
    { "m2\n  s1v1: C5/1:1\nm3\n  s1v1: D5/1:1" },
    "1 measure repeat sign (the bars written out)",
  },
  {
    "two halves of a tremolo, each as long as it lasts",
    {
      N(
        "C5",
        1,
        { as = "half", tail = '<notations><ornaments><tremolo type="start">3</tremolo></ornaments></notations>' }
      ) .. N(
        "E5",
        1,
        { as = "half", tail = '<notations><ornaments><tremolo type="stop">3</tremolo></ornaments></notations>' }
      ) .. N("r", 2),
    },
    { "s1v1: C5/1:4  E5/1:4  r/1:2" },
    "1 tremolo between two notes",
  },
}) do
  test("musicxml: :open keeps " .. case[1], function()
    local left_out, scores = open_text("kept", score_xml({ "Flute" }, { part_xml("P1", "", case[2]) }))
    for _, want in ipairs(case[3]) do
      eq(scores[1]:find(want, 1, true) ~= nil, true, want .. " in\n" .. scores[1])
    end
    eq(left_out, case[4], "what the message says is left out")
  end)
end

for _, case in ipairs({
  {
    "a grace note of the right hand",
    N("E5", 0.5, { head = SMALL }) .. N("F5", 4) .. BACK .. N("C3", 4, { staff = 2, voice = 5 }),
    { "s1v1: E5/1:8 gacciaccatura  F5/1:1", "s2v1: C3/1:1" },
  },
  {
    "a grace note of the left hand",
    N("F5", 4) .. BACK .. N("D3", 0.5, { head = SMALL, staff = 2, voice = 5 }) .. N("C3", 4, { staff = 2, voice = 5 }),
    { "s1v1: F5/1:1", "s2v1: D3/1:8 gacciaccatura  C3/1:1" },
  },
  {
    "a grace note of its main note's pitch",
    N("F5", 0.5, { head = SMALL }) .. N("F5", 4) .. BACK .. N("C3", 4, { staff = 2, voice = 5 }),
    { "s1v1: F5/1:8 gacciaccatura  F5/1:1", "s2v1: C3/1:1" },
  },
  {
    "an arpeggio of the right hand",
    N("C5", 4, { tail = ROLL }) .. N("+E5", 4, { tail = ROLL }) .. BACK .. N("C3", 4, { staff = 2, voice = 5 }) .. N(
      "+G3",
      4,
      { staff = 2, voice = 5 }
    ),
    { "s1v1: C5+E5/1:1 arpeggio=plain", "s2v1: C3+G3/1:1\nm2" },
  },
  {
    "an arpeggio of the left hand",
    N("C5", 4) .. N("+E5", 4) .. BACK .. N("C3", 4, { staff = 2, voice = 5, tail = ROLL }) .. N(
      "+G3",
      4,
      { staff = 2, voice = 5, tail = ROLL }
    ),
    { "s1v1: C5+E5/1:1\n", "s2v1: C3+G3/1:1 arpeggio=plain" },
  },
}) do
  test("musicxml: :open keeps " .. case[1] .. " on its staff", function()
    local bars = { case[2], N("C5", 4) .. BACK .. N("C3", 4, { staff = 2, voice = 5 }) }
    local _, scores = open_text("hands", score_xml({ "Piano" }, { part_xml("P1", "", bars, 2) }))
    for _, want in ipairs(case[3]) do
      eq(scores[1]:find(want, 1, true) ~= nil, true, want .. " in\n" .. scores[1])
    end
  end)
end

--- A voice in another count of `divisions` to a quarter, as programs write
--- one: each duration to the nearest. Returns it and how much it counts.
local function counted(voice, divisions)
  local count = 0
  local text = voice:gsub("<note>.-</note>", function(note)
    return (
      note:gsub("<duration>(%d+)", function(exact)
        local rounded = math.floor(exact * divisions / 720720 + 0.5)
        if not note:find("<chord/>", 1, true) then count = count + rounded end
        return "<duration>" .. rounded
      end)
    )
  end)
  return text, count
end

--- A file of two voices made from the seed: tuplets of each size, eighths,
--- quarters, chords and grace notes, a beat each, in a count of `divisions`
--- to a quarter.
local function random_file(seed, divisions)
  local state = seed
  local function pick(n)
    state = (state * 16807) % 2147483647
    return state % n + 1
  end
  local kinds = {
    function(voice) return N(({ "C5", "E5", "Bb4" })[pick(3)], 1, { voice = voice }) end,
    function(voice) return N("G4", 0.5, { voice = voice }) .. N("r", 0.5, { voice = voice }) end,
    function(voice) return N("D4", 0.5, { head = SMALL, voice = voice }) .. N("F4", 1, { voice = voice }) end,
    function(voice) return N("C4", 1, { voice = voice }) .. N("+E4", 1, { voice = voice }) end,
  }
  for _, t in ipairs({
    { 3, 2, 0.5 },
    { 5, 4, 0.25 },
    { 7, 4, 0.25 },
    { 9, 8, 0.125 },
    { 11, 8, 0.125 },
    { 13, 8, 0.125 },
  }) do
    local sign = "<voice>%d</voice>"
    kinds[#kinds + 1] = function(voice) return (run(t[1], t[2], t[3]):gsub(sign:format(1), sign:format(voice))) end
  end
  local bars = {}
  for i = 1, 3 do
    local voices = {}
    for voice = 1, 2 do
      local beats = {}
      for beat = 1, 4 do
        beats[beat] = kinds[pick(#kinds)](voice)
      end
      voices[voice] = table.concat(beats)
    end
    local first, count = counted(voices[1], divisions)
    bars[i] = first .. "<backup><duration>" .. count .. "</duration></backup>" .. counted(voices[2], divisions)
  end
  local text = score_xml({ "Flute" }, { part_xml("P1", "", bars) })
  return (text:gsub("<divisions>%d+", "<divisions>" .. divisions))
end

for _, divisions in ipairs({ 480, 960, 10080, 24, 481 }) do
  test("musicxml: a file that counts " .. divisions .. " to a quarter opens as one that counts exactly", function()
    for _, seed in ipairs({ 11, 12, 13 }) do
      local text = random_file(seed, 720720)
      local _, want = open_text("exact", text)
      local notes = #paw.parts()[1]:clips()[1]:notes()
      eq(notes, select(2, text:gsub("<pitch>", "")), "each note of the file plays")
      local left_out, scores = open_text("counted", random_file(seed, divisions))
      eq(scores[1], want[1], "the score of seed " .. seed)
      eq(#paw.parts()[1]:clips()[1]:notes(), notes, "and its notes")
      eq(left_out, nil, "nothing left out")
    end
  end)
end

--- How far the seven notes of a tuplet count, how the file goes from the end
--- of the bar to a mark, and the beat of the mark.
for _, case in ipairs({
  { "on a note of the tuplet, back by what the notes count", 69, { "backup", 1716 }, "0.428571" },
  { "between two notes, back by whole beats", 69, { "backup", 720 }, "2.5" },
  { "after the tuplet, on by what its notes lack", 68, { "backup", 1440, "forward", 4 }, "1" },
}) do
  test("musicxml: a mark in a bar with a rounded tuplet is " .. case[1], function()
    local moves = {}
    for i = 1, #case[3], 2 do
      moves[#moves + 1] = ("<%s><duration>%d</duration></%s>"):format(case[3][i], case[3][i + 1], case[3][i])
    end
    local bar = run(7, 4, 0.25):gsub("<duration>%d+", "<duration>" .. case[2])
      .. counted(N("r", 1) .. N("r", 2), 480)
      .. table.concat(moves)
      .. "<direction><direction-type><dynamics><f/></dynamics></direction-type></direction>"
    local text = score_xml({ "Flute" }, { part_xml("P1", "", { bar }) }):gsub("<divisions>%d+", "<divisions>480")
    local _, scores = open_text("mark", text)
    eq(scores[1]:match("mark.*"), "mark dynamic " .. case[4] .. " value=f", "the mark")
  end)
end

test("musicxml: a file of dotted rhythms opens as it is written, not as swing", function()
  local bar = (N("C5", 0.75, { as = "eighth" }) .. N("D5", 0.25)):rep(4):gsub("<type>eighth</type>", "%0<dot/>")
  local _, scores = open_text("dots", score_xml({ "Flute" }, { part_xml("P1", "", { bar }) }))
  eq(scores[1]:match("s1v1: (.*)"), ("C5/1:8.  D5/1:16  "):rep(4):sub(1, -3))
end)

test("musicxml: notes that overlap in a voice are named, and those before and after them kept", function()
  local over = "<backup><duration>360360</duration></backup>"
  local left_out, scores = open_text(
    "over",
    score_xml({ "Flute" }, { part_xml("P1", "", { N("C5", 1) .. over .. N("D5", 1) .. N("E5", 2) .. N("r", 0.5) }) })
  )
  eq(left_out, "1 note overlapping others in their voice", "the note that starts inside another")
  eq(scores[1]:match("s1v1.*"), "s1v1: C5/1:4  r/1:8  E5~/1:8  E5/1:4.  r/1:8", "the others")
end)

for _, case in ipairs({
  { "a short bar", 730720, "17/64" },
  { "a cadenza of twenty quarters", 20 * 720720 + 10000, "41/8" },
}) do
  test("musicxml: " .. case[1] .. " of a length that no time signature has opens in the first that holds it", function()
    local odd = N("D5", 1):gsub("<duration>%d+", "<duration>" .. case[2])
    local bars = { N("C5", 4), odd, N("E5", 4) }
    local _, scores = open_text("odd", score_xml({ "Flute" }, { part_xml("P1", "", bars) }))
    eq(scores[1]:match("m2 meter (%S+)"), case[3], "its time signature")
    eq(scores[1]:match("m3.*"), "m3 meter 4/4\n  s1v1: E5/1:1", "the bar after it")
  end)
end

local KEY = "<key><fifths>%d</fifths></key>"
local CLARINET = KEY:format(2) .. "<transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose>"
local VIOLIN = KEY:format(0)

--- The parts of a file of a clarinet in Bb and violins, and what each has:
--- its key at bar 1 and the first note, as they sound and as they are
--- written in the file that `:staff.export` makes.
for _, case in ipairs({
  { "first", { "Clarinet", "Violin" } },
  { "last", { "Violin", "Clarinet" } },
  { "alone", { "Clarinet" } },
}) do
  test(
    "musicxml: a transposing part " .. case[1] .. " in a file has its sounding key, and prints in its written one",
    function()
      local parts = {}
      for i, name in ipairs(case[2]) do
        parts[i] =
          part_xml("P" .. i, name == "Clarinet" and CLARINET or VIOLIN, { N(name == "Clarinet" and "D5" or "C5", 4) })
      end
      local left_out, scores = open_text("keys", score_xml(case[2], parts))
      eq(left_out, nil, "nothing left out")
      eq((require("notation").key()), 0, "the song is in C")
      for i in ipairs(case[2]) do
        eq(scores[i]:find("s1v1: C5/1:1", 1, true) ~= nil, true, "each part sounds a C:\n" .. scores[i])
      end
      local out = T.scratch .. "/keys-out.musicxml"
      paw.commands.exec("staff.export " .. out)
      local written = {}
      for name, first in T.read_file(out):gmatch('<part%-name>(.-)</part%-name>.-<score%-instrument id="(P%d)') do
        local part = T.read_file(out):match('<part id="' .. first .. '">(.-)</part>')
        written[name] = part:match("<fifths>(%-?%d+)</fifths>") .. " " .. part:match("<step>(%u)</step>")
      end
      eq(written.Clarinet, "2 D", "the clarinet prints in D")
      eq(written.Violin, case[2][2] and "0 C" or nil, "the violin in C")
    end
  )
end

test("musicxml: a key change inside a bar goes to the next, and the song keeps its first key", function()
  local change = "<attributes>" .. KEY:format(3) .. "</attributes>"
  local bars = { N("C5", 2) .. change .. N("D5", 2), N("E5", 4) }
  local left_out, scores = open_text("inside", score_xml({ "Flute" }, { part_xml("P1", KEY:format(0), bars) }))
  eq((require("notation").key()), 0, "the song is in C")
  eq(left_out, "1 key change inside a bar (moved to the next)", "what the message says")
  eq(
    scores[1]:match("m1.*"),
    "m1 meter 4/4 key 0 C major\n  s1v1: C5/1:2  D5/1:2\nm2 key 3 A major\n  s1v1: E5/1:1",
    "the key of the second bar"
  )
end)

for _, case in ipairs({
  { "alone keeps its notes", "", "1 tablature stave (written as notes)", "treble8" },
  {
    "that says the notes again is left out",
    N("C5", 4) .. BACK,
    "1 tablature stave (the staff above has their notes)",
    "treble",
  },
  {
    "that has one more note than the staff above is left out with that note named",
    N("C5", 4) .. BACK,
    "1 note only on a tablature staff, 1 tablature stave (the staff above has their notes)",
    "treble",
    N("+G5", 4, { staff = 2 }),
  },
}) do
  test("musicxml: a tablature staff " .. case[1], function()
    local clef = '<clef number="%d"><sign>%s</sign></clef>'
    local staves = case[2] == "" and clef:format(1, "TAB")
      or "<staves>2</staves>" .. clef:format(1, "G") .. clef:format(2, "TAB")
    local text = score_xml(
      { "Guitar" },
      { part_xml("P1", "", { case[2] .. N("C5", 4, { staff = case[2] == "" and 1 or 2 }) .. (case[5] or "") }) }
    ):gsub("<clef>.-</clef>", staves)
    local left_out, scores = open_text("tab", text)
    eq(left_out, case[3], "what the message says")
    eq(scores[1], "origin 0\nstaff 1 " .. case[4] .. "\nm1 meter 4/4\n  s1v1: C5/1:1", "the score")
  end)
end

local function slurred(kind) return { head = SMALL, tail = '<notations><slur type="' .. kind .. '"/></notations>' } end

local function small(...)
  local out = {}
  for i, name in ipairs({ ... }) do
    out[i] = N(name, 0.25, { head = SMALL })
  end
  return table.concat(out)
end

--- Each row: a bar whose grace notes start with other notes of its rhythm, and
--- what the score has, after an export and another open too.
for _, case in ipairs({
  {
    "the grace notes of quick notes, each before its own note",
    N("C5", 0.25) .. small("E5", "G5", "B4") .. N("D5", 0.25) .. small("A5", "F5", "+C5") .. N("E5", 0.25) .. N(
      "F5",
      0.25
    ) .. N("G5", 2) .. N("A5", 1),
    "s1v1: C5/1:16  E5/1:8 gacciaccatura  G5/1:8 gacciaccatura  B4/1:8 gacciaccatura  "
      .. "D5/1:16  A5/1:8 gacciaccatura  C5+F5/1:8 gacciaccatura  E5/1:16",
  },
  {
    "the slur from a grace note to its own note",
    N("D5", 0.5, slurred("start")) .. N("C5", 4, { tail = '<notations><slur type="stop"/></notations>' }),
    "mark slur 0 to 0 grace=true staff 1",
  },
  {
    "the slur over two grace notes and their note",
    N("C5", 2)
      .. N("E5", 0.5, slurred("start"))
      .. N("D5", 0.5, { head = SMALL })
      .. N("C5", 2, { tail = '<notations><slur type="stop"/></notations>' }),
    "mark slur 2 to 2 grace=true staff 1",
  },
}) do
  test("musicxml: an export and :open keep " .. case[1], function()
    local _, scores = open_text("grace", score_xml({ "Flute" }, { part_xml("P1", KEY:format(0), { case[2] }) }))
    eq(scores[1]:find(case[3], 1, true) ~= nil, true, "opened:\n" .. scores[1])
    local out = T.scratch .. "/grace-again.musicxml"
    paw.commands.exec("staff.export " .. out)
    local _, again = open_text("grace-again", T.read_file(out))
    eq(again[1], scores[1], "opened again")
  end)
end

for _, case in ipairs({
  { "beside a tenor is a singer", { "Tenore", "Basso" }, "", "53 53" },
  { "with words is a singer", { "Violini", "Basso" }, "<lyric><text>la</text></lyric>", "41 53" },
  { "beside violins is a string bass", { "Violini", "Basso" }, "", "41 33" },
}) do
  test("musicxml: a part named Basso " .. case[1] .. " in the file of the score", function()
    local text = score_xml(case[2], {
      part_xml("P1", "", { N("C5", 4) }),
      part_xml("P2", "", { N("C3", 4, { tail = case[3] }) }),
    })
    open_text("bass", text)
    local out = T.scratch .. "/bass-" .. case[4]:gsub(" ", "-") .. ".musicxml"
    paw.commands.exec("staff.export " .. out)
    local programs = {}
    for program in T.read_file(out):gmatch("<midi%-program>(%d+)") do
      programs[#programs + 1] = program
    end
    eq(table.concat(programs, " "), case[4], "their programs of General MIDI")
  end)
end

test("musicxml: a song opens in the key that most of its parts have", function()
  local parts = {}
  for i, fifths in ipairs({ 0, -3, -3 }) do
    parts[i] = part_xml("P" .. i, KEY:format(fifths), { N("C5", 4) })
  end
  open_text("most", score_xml({ "Timpani", "Violin", "Viola" }, parts))
  eq((require("notation").key()), -3, "not the key of the timpani, which have none of their own")
end)

local function direction(kind) return "<direction><direction-type>" .. kind .. "</direction-type></direction>" end
local function notation(sign, value) return N("C5", value or 4, { tail = "<notations>" .. sign .. "</notations>" }) end
local function attributes(sign) return "<attributes>" .. sign .. "</attributes>" .. N("C5", 4) end
local function barline(inside, place)
  return N("C5", 4) .. '<barline location="' .. (place or "right") .. '">' .. inside .. "</barline>"
end

--- Each thing of a MusicXML file that paw leaves out or changes, and how
--- the message names it.
local LEFT_OUT = {
  { direction('<pedal type="sostenuto"/>') .. N("C5", 4) .. direction('<pedal type="stop"/>'), "1 <pedal> in bar 2" },
  { direction("<segno/>") .. direction("<coda/>") .. N("C5", 4), "1 <coda> in bar 2, 1 <segno> in bar 2" },
  {
    direction('<dashes type="start"/>') .. direction("<harp-pedals/>") .. N("C5", 4),
    "1 <dashes> in bar 2, 1 <harp-pedals> in bar 2",
  },
  {
    direction("<metronome><metronome-note/></metronome>") .. direction(
      "<metronome><beat-unit>quarter</beat-unit><beat-unit>eighth</beat-unit></metronome>"
    ) .. N("C5", 4),
    "2 metronomes with two note values in bar 2",
  },
  {
    direction("<dynamics><other-dynamics>dolce</other-dynamics></dynamics>") .. N("C5", 4),
    "1 dynamic of other kinds in bar 2",
  },
  { '<sound dalsegno="yes"/>' .. N("C5", 4), "1 jump (not played)" },
  { notation("<technical><hole/><fingering>3</fingering></technical>"), "1 <hole> in bar 2" },
  {
    notation("<articulations><breath-mark>salzedo</breath-mark></articulations>"),
    "1 <breath-mark> of other kinds (written as a breath) in bar 2",
  },
  {
    notation("<ornaments><delayed-turn/><schleifer/></ornaments>"),
    "1 <delayed-turn> (written as a turn) in bar 2, 1 <schleifer> in bar 2",
  },
  { notation('<ornaments><trill-mark/><wavy-line type="start"/></ornaments>'), "1 line with no end" },
  { notation("<fermata>curlew</fermata>"), "1 <fermata> of other kinds (written as a fermata) in bar 2" },
  { notation('<tied type="let-ring"/>'), "1 tie to no note" },
  {
    notation('<slur type="start" line-type="dashed"/>', 2) .. notation('<slur type="stop"/>', 2),
    "1 dashed slur (drawn solid)",
  },
  { N("C5", 4, { tail = "<notehead>cluster</notehead>" }), "1 notehead of other shapes in bar 2" },
  { N("C5", 4, { tail = "<stem>none</stem>" }), "1 note without a stem (given one)" },
  { N("C5", 4, { tail = '<accidental editorial="yes">natural</accidental>' }), "1 editorial accidental" },
  {
    N("C5", 0.5, { tail = '<beam number="1" fan="accel">begin</beam>' }) .. N("C5", 2) .. N("r", 1) .. N("r", 0.5),
    "1 feathered beam",
  },
  { N("C5", 0.25, { head = SMALL }) .. N("C5", 4), "1 grace note of other values (written as eighths) in bar 2" },
  {
    N("C5", 2, { tail = '<tie type="start"/>' })
      .. N("C5", 2, { tail = '<tie type="stop"/><lyric number="2"><text>la</text></lyric>' }),
    "1 syllable on tied notes",
  },
  { N("C5", 4, { tail = "<lyric><laughing/></lyric>" }), "1 <laughing> in bar 2" },
  {
    "<harmony><root><root-step>C</root-step></root><kind>major</kind><frame/></harmony>" .. N("C5", 4),
    "1 <frame> in bar 2",
  },
  {
    "<figured-bass><figure><figure-number>6</figure-number></figure></figured-bass>" .. N("C5", 4),
    "1 <figured-bass> in bar 2",
  },
  { attributes('<measure-style><slash type="start"/></measure-style>'), "1 <slash> in bar 2" },
  { attributes('<measure-style><beat-repeat type="start"/></measure-style>'), "1 <beat-repeat> in bar 2" },
  {
    attributes("<staff-details><staff-lines>1</staff-lines></staff-details>"),
    "1 stave of other than five lines (given five) in bar 2",
  },
  { attributes('<key number="2"><fifths>3</fifths></key>'), "1 key signature of one staff (that of the first kept)" },
  { attributes("<clef><sign>percussion</sign></clef>"), "1 percussion stave (written in the treble clef)" },
  { attributes("<clef><sign>C</sign><line>1</line></clef>"), "1 clef of other kinds in bar 2" },
  {
    attributes("<transpose><chromatic>-2</chromatic><diatonic>-1</diatonic></transpose>"),
    "1 change of a part's transposition (written at its first)",
  },
  { attributes("<transpose><chromatic>0</chromatic><double/></transpose>"), "1 <double> in bar 2" },
  {
    attributes(
      "<time><beats>4</beats><beat-type>4</beat-type><interchangeable><beats>2</beats><beat-type>2</beat-type></interchangeable></time>"
    ),
    "1 <interchangeable> in bar 2",
  },
  {
    N("C5", 2) .. attributes("<time><beats>4</beats><beat-type>4</beat-type></time>")
      :gsub("whole", "half")
      :gsub("2882880", "1441440"),
    "1 time signature inside a bar (moved to the next)",
  },
  { direction("<rehearsal>A</rehearsal><rehearsal>B</rehearsal>") .. N("C5", 4), "1 second rehearsal mark of a bar" },
  {
    N("C5", 2) .. direction("<rehearsal>A</rehearsal>") .. N("C5", 2),
    "1 rehearsal mark inside a bar (written at its start)",
  },
  { barline("<bar-style>dashed</bar-style>"), "1 barline of style dashed" },
  { barline("<bar-style>light-light</bar-style>", "middle"), "1 barline inside a bar" },
  { barline("<fermata/>"), "1 fermata on barlines" },
  { barline('<repeat direction="backward" times="4"/>'), "1 repeat of more than two times (played twice)" },
}

for _, case in ipairs(LEFT_OUT) do
  test(
    "musicxml: the message of :open names " .. case[2]:gsub("^1 ", ""):gsub(", 1 ", " and "):gsub(" in bar 2", ""),
    function()
      local text = score_xml({ "Flute" }, {
        part_xml(
          "P1",
          KEY:format(0) .. "<transpose><chromatic>0</chromatic></transpose>",
          { N("C5", 4), case[1], N("C5", 4) }
        ),
      })
      eq((open_text("left-out", text)), case[2], "what is left out")
    end
  )
end

test("musicxml: the message of :open counts each thing, and names what the head of the file says", function()
  local head = '<identification><creator type="composer">A. B.</creator><creator type="translator">C. D.</creator>'
    .. "<rights>All of them</rights></identification>"
    .. "<credit><credit-words>A. B.</credit-words></credit><credit><credit-words>for my cat</credit-words></credit>"
  local mark = direction("<segno/>")
  local group = '<part-group type="%s" number="1"/>'
  local bars = { N("C5", 4, { tail = "<notehead>cluster</notehead>" }) }
  for bar = 2, 12 do
    bars[bar] = bar >= 9 and mark .. N("C5", 4) or N("C5", 4)
  end
  local text = score_xml({ "Flute", "Violin" }, { part_xml("P1", "", bars), part_xml("P2", "", bars) })
    :gsub("<part%-list>", function(list) return head .. list .. group:format("start") end)
    :gsub("</part%-list>", function(list) return group:format("stop") .. list end)
  eq(
    (open_text("head", text)),
    "1 <creator> translator, 1 bracket over several families, 1 text on the page, 2 noteheads of other shapes in bar 1, 8 <segno> in bars 9, 10, 11 and more",
    "what is left out"
  )
end)

test("musicxml: the texts of the head come in from the head or the page, and go out to both", function()
  local mx = load()
  local texts, ly = require("notation.texts"), require("notation.lilypond")
  local function credit(kind, text)
    return "<credit><credit-type>" .. kind .. "</credit-type><credit-words>" .. text .. "</credit-words></credit>"
  end
  local function person(role, name) return '<creator type="' .. role .. '">' .. name .. "</creator>" end
  local function head(inside) return "<identification>" .. inside .. "</identification>" end
  for _, case in ipairs({
    { "<work><work-title>Suite</work-title></work><movement-title>Air</movement-title>", "Suite", "subtitle", "Air" },
    { "<movement-title>Air</movement-title>", "Air", "title", "Air" },
    { head(person("composer", "A") .. person("composer", "B &amp; C")), nil, "composer", "A, B & C" },
    { head(person("poet", "D")), nil, "lyricist", "D" },
    { head(person("composer", "A")) .. credit("composer", "by A"), nil, "composer", "A" },
    { head("<rights>© F</rights>"), nil, "copyright", "© F" },
    { credit("arranger", "arr.\n E"), nil, "arranger", "arr. E" },
  }) do
    local text = score_xml({ "Flute" }, { part_xml("P1", "", { N("C5", 4) }) }):gsub(
      "<part%-list>",
      function(list) return case[1] .. list end
    )
    local read = assert(mx.parse(text)).texts
    eq({ read.title, read[case[3]] }, { case[2], case[4] }, case[1])
  end

  fresh()
  local all = {}
  for _, field in ipairs(texts.fields) do
    all[field.name] = 'The "' .. field.name .. '" & more'
  end
  local clip = paw.add_part({ name = "Flute" }):add_clip({ start = 0, length = 4, notes = { T.note(72, 0, 4) } })
  texts.put(all)
  local path = T.scratch .. "/texts.musicxml"
  require("notation.files").export(path, { clip }, texts.of("score"))
  paw.commands.exec("open! " .. path)
  eq(texts.own(), all, "every text of a file that paw wrote comes back")
  eq(T.last_message():find("left out", 1, true), nil, "with nothing left out: " .. T.last_message())
  local lines = {}
  for line in ly.write({}, all):gmatch('  (%l+ = "[^\n]*")') do
    lines[#lines + 1] = line:match("^%l+")
  end
  eq(table.concat(lines, " "), "title subtitle composer arranger poet dedication copyright", "the header of LilyPond")
end)

test("musicxml: a file of measures of parts opens as one of parts of measures", function()
  local bar = "<attributes><divisions>720720</divisions></attributes>"
  local text = "<score-timewise><part-list>"
    .. '<score-part id="P1"><part-name>Flute</part-name></score-part><score-part id="P2"><part-name>Oboe</part-name></score-part></part-list>'
    .. '<measure number="1"><part id="P1">'
    .. bar
    .. N("C5", 4)
    .. '</part><part id="P2">'
    .. bar
    .. N("E5", 4)
    .. "</part></measure>"
    .. '<measure number="2"><part id="P1">'
    .. N("D5", 4)
    .. '</part><part id="P2">'
    .. N("F5", 4)
    .. "</part></measure></score-timewise>"
  local left_out, scores = open_text("timewise", text)
  eq(left_out, nil, "nothing left out")
  eq(scores[1]:match("m1.*"), "m1 meter 4/4\n  s1v1: C5/1:1\nm2\n  s1v1: D5/1:1", "the flute")
  eq(scores[2]:match("m1.*"), "m1 meter 4/4\n  s1v1: E5/1:1\nm2\n  s1v1: F5/1:1", "the oboe")
end)

--- The drums of a file: by the MIDI note it gives, by the name of their
--- instrument, by the name of the part, by their place on the staff.
for _, case in ipairs({
  {
    "its MIDI note",
    "Drumset",
    "<instrument-name>Thing</instrument-name>",
    "<midi-unpitched>50</midi-unpitched>",
    "C",
    5,
    49,
  },
  { "the name of its instrument", "Drumset", "<instrument-name>Bass Drum</instrument-name>", "", "C", 5, 36 },
  { "the name of its part", "Triangolo", "<instrument-name>Thing</instrument-name>", "", "E", 4, 81 },
  { "its place on the staff", "Drumset", "<instrument-name>Thing</instrument-name>", "", "C", 5, 38 },
}) do
  test("musicxml: an unpitched note plays the drum of " .. case[1], function()
    local inside = '<score-instrument id="I">'
      .. case[3]
      .. '</score-instrument><midi-instrument id="I"><midi-channel>10</midi-channel>'
      .. case[4]
      .. "</midi-instrument>"
    local note = N("r", 4):gsub(
      "<rest/>",
      "<unpitched><display-step>"
        .. case[5]
        .. "</display-step><display-octave>"
        .. case[6]
        .. "</display-octave></unpitched>"
    ):gsub("<voice>", '<instrument id="I"/>%0')
    open_text("drum", score_xml({ case[2] }, { part_xml("P1", "", { note }) }, inside))
    eq(paw.parts()[1]:clips()[1]:notes()[1].pitch, case[7], "the drum's MIDI note")
  end)
end

test("musicxml: an export has the barlines, repeats and endings in every part, and each part's program", function()
  local first = {
    N("C5", 4) .. '<barline location="right"><bar-style>light-light</bar-style></barline>',
    '<barline location="left"><ending number="1" type="start"/><repeat direction="forward"/></barline>'
      .. N("C5", 4)
      .. '<barline location="right"><ending number="1" type="stop"/><repeat direction="backward"/></barline>',
    N("C5", 4) .. '<barline location="right"><bar-style>light-heavy</bar-style></barline>',
  }
  local plain = { N("C5", 4), N("C5", 4), N("C5", 4) }
  local out = T.scratch .. "/barlines-out.musicxml"
  open_text(
    "barlines",
    score_xml({ "Violini I", "Corno", "Drums" }, {
      part_xml("P1", "", first),
      part_xml("P2", "", plain),
      part_xml("P3", "", { N("C2", 4), N("C2", 4), N("C2", 4) }),
    })
  )
  for _, export in ipairs({ "staff.export " .. out, "notation.export " .. out .. " all" }) do
    paw.commands.exec(export)
    local text = T.read_file(out)
    local sounds = {}
    for id in text:gmatch('<score%-part id="(P%d)"') do
      local head = text:match('<score%-part id="' .. id .. '">(.-)</score%-part>')
      sounds[head:match("<part%-name>(.-)</part%-name>")] =
        head:match("<midi%-instrument.*</midi%-instrument>"):gsub("<[^>]*>", " "):gsub("%s+", " ")
      local styles = {}
      for line in text:match('<part id="' .. id .. '">(.-)</part>'):gmatch("<barline.-</barline>") do
        styles[#styles + 1] = line
          :gsub('^<barline location="(%w+)">', "%1 ")
          :gsub("</?bar%-style>", " ")
          :gsub("</?ending>?", " ")
          :gsub("%s+", " ")
      end
      eq(
        table.concat(styles, "\n"),
        table.concat({
          "right light-light </barline>",
          'left heavy-light number="1" type="start">1. <repeat direction="forward"/></barline>',
          'right light-heavy number="1" type="stop"/><repeat direction="backward"/></barline>',
          "right light-heavy </barline>",
        }, "\n"),
        id .. " of " .. export
      )
    end
    eq(sounds["Violini I"]:match("%d+ $"), "41 ", "a violin plays program 41")
    eq(sounds["Corno"]:match("%d+ $"), "61 ", "a horn plays program 61")
    eq(sounds["Drums"], " 10 1 37 ", "a kick on channel 10")
  end
end)

test("musicxml: a drum part goes out on a percussion staff, and comes back as the same drums", function()
  fresh()
  local mx = load()
  local part = paw.add_part({ name = "Drums" })
  part:add_device("drums")
  part:add_clip({
    start = 0,
    length = 4,
    notes = {
      { pitch = 42, start = 0, length = 2, velocity = 90 },
      { pitch = 38, start = 2, length = 1, velocity = 90 },
      { pitch = 81, start = 3, length = 1, velocity = 90 },
    },
  })
  paw.flush()
  local out = T.scratch .. "/drums-out.musicxml"
  for _, export in ipairs({ "staff.export " .. out, "notation.export " .. out .. " all" }) do
    paw.commands.exec(export)
    local text = T.read_file(out)
    eq(text:find("<sign>percussion</sign>", 1, true) ~= nil, true, "a percussion clef")
    eq(text:find("<pitch>", 1, true), nil, "no note with a pitch")
    local places = {}
    for note in text:gmatch("<note.-</note>") do
      places[#places + 1] = note:match("<display%-step>(.-)<")
        .. note:match("<display%-octave>(.-)<")
        .. (note:match("<notehead>(.-)<") or "")
    end
    eq(table.concat(places, " "), "G5x C5 E4", "a hat, a snare, and a triangle on the lowest line")
    local pitches = {}
    for _, ev in ipairs(assert(mx.read(out)).parts[1].score.measures[1].voices[1].events) do
      pitches[#pitches + 1] = require("notation.doc").pitch(ev.notes[1])
    end
    eq(table.concat(pitches, " "), "42 38 81", "the same drums")
  end
end)

test("musicxml: a score is the first thing that a session opens, before notation loads", function()
  fresh()
  paw.ext.unload("notation", { force = true })
  T.after(load)
  paw.ext.use("extensions/notation")
  eq(paw.ext.loaded.notation, nil, "notation waits")
  local path = T.scratch .. "/first.musicxml"
  write_file(path, score_xml({ "Flute" }, { part_xml("P1", "", { N("C5", 4) }) }))
  T.keys(":open! " .. path .. "<CR>")
  eq(T.last_message():match("^opened first%.musicxml") ~= nil, true, T.last_message())
  eq(paw.parts()[1].name, "Flute", "the part of the file")
  eq(#paw.parts()[1]:clips()[1]:notes(), 1, "with its note")
end)

-- Round trips -----------------------------------------------------------------------------------

for name, fixture in pairs({
  piano = PIANO,
  ["lead sheet"] = LEAD,
  changes = CHANGES,
  repeats = REPEATS,
  tuplets = TUPLETS,
}) do
  test("musicxml: the " .. name .. " written out and read back is the same score", function()
    local mx = load()
    local a, b, out = round(fixture)
    eq(describe(b), describe(a), "the score again")
    local twice = mx.write({ { name = "x", score = b } }, {})
    local once = mx.write({ { name = "x", score = a } }, {})
    eq(twice, once, "and written again, the same file")
    eq(out:find("<score-partwise", 1, true) ~= nil, true, "a partwise file")
  end)
end

test("musicxml: a slur written out ends on a chord of the voice it starts in", function()
  local _, _, out = round(PIANO)
  local stop = out:match('<note[^>\n]*>[^\n]-slur type="stop"[^\n]-</note>')
  eq(
    stop and stop:find("<voice>1</voice>", 1, true) ~= nil and stop:find("<step>A</step>", 1, true) ~= nil,
    true,
    tostring(stop)
  )
end)

test("musicxml: a .mxl, zipped as MuseScore writes it (deflated), reads as the score inside", function()
  local mx = load()
  -- A stored archive written here, and deflate streams of fixed and
  -- dynamic codes from zlib.
  local path = T.scratch .. "/mx-stored.mxl"
  write_file(path, mx.mxl(REPEATS, "repeats"))
  local file = assert(mx.read(path))
  eq(describe(file.parts[1].score), describe(assert(mx.parse(REPEATS)).parts[1].score), "the stored archive")
  local bytes = DEFLATED:gsub("%x%x", function(h) return string.char(tonumber(h, 16)) end)
  path = T.scratch .. "/mx-deflated.mxl"
  write_file(path, bytes)
  local text = describe(assert(mx.read(path)).parts[1].score)
  eq(
    text:find("  s1v1: B5/1:2", 1, true) ~= nil and text:find("m14", 1, true) ~= nil,
    true,
    "dynamic codes: all fourteen bars, the last a B:\n" .. text
  )
end)

-- The project ----------------------------------------------------------------------------------

test(
  "musicxml: :open makes a project of the file, its tempo, title, key and marker; the score plays what it says",
  function()
    fresh()
    load()
    local path = T.scratch .. "/mx-piano.musicxml"
    write_file(path, PIANO)
    paw.commands.exec("open! " .. path)
    local parts = paw.parts()
    eq(#parts, 1, "a part for the part of the score")
    eq(parts[1].name, "Piano", "named after it")
    eq(api.project_get("name"), "mx-piano", "the project is named after the file")
    eq(api.project_get("path"), nil, "and has no file of its own")
    eq(api.project_get().meta.title, "Little Piece", "the title for the page")
    eq(math.floor(paw.tempo.at(0) + 0.5), 72, "the tempo mark's bpm is the song's tempo")
    local clip = parts[1]:clips()[1]
    require("notation")
    eq((clip:notes()[1].meta or {}).notation ~= nil, true, "a MIDI clip whose notes keep what the score decided")
    local found
    for _, n in ipairs(clip:notes()) do
      if n.pitch == 81 then
        eq(found, nil, "the tied A is one note")
        found = n
      end
    end
    eq(found and math.floor(found.start * 1000 + 0.5) / 1000, 2, "it starts on beat 3")
    eq(found and math.floor(found.length * 1000 + 0.5) / 1000, 3, "and lasts the half and the quarter tied")
    eq(clip:notes()[1].velocity, 52, "p")
    local programs = 0
    for _, k in ipairs(clip:controls()) do
      if k.type == "program" and k.program == 0 then programs = programs + 1 end
    end
    eq(programs, 1, "the part's program as a program change")
  end
)

test("musicxml: grace notes play before the beat or on it, and a pickup's clip starts at its note", function()
  fresh()
  load()
  local path = T.scratch .. "/mx-tuplets.musicxml"
  write_file(path, TUPLETS)
  paw.cursor.set_beat(8)
  paw.commands.exec("import " .. path)
  local part = paw.parts()[1]
  local clip = part:clips()[1]
  eq(clip:get().start, 8, "the first bar at the cursor")
  local at = {}
  for _, n in ipairs(clip:notes()) do
    at[#at + 1] = string.format(
      "%s@%g+%g",
      paw.music.name(n.pitch),
      math.floor(n.start * 1e4 + 0.5) / 1e4,
      math.floor(n.length * 1e4 + 0.5) / 1e4
    )
  end
  local text = table.concat(at, " ")
  eq(text:find("D5@1.875+0.125", 1, true) ~= nil, true, "the acciaccatura a 32nd before beat 3: " .. text)
  eq(
    text:find("B4@2.875+0.125", 1, true) ~= nil and text:find("A4@3+", 1, true) ~= nil,
    true,
    "the appoggiatura a 32nd before beat 4, its note on the beat: " .. text
  )
  eq(text:find("D5@0.3333+", 1, true) ~= nil, true, "the triplet's second note a third of a beat in")
  fresh()
  path = T.scratch .. "/mx-lead.musicxml"
  write_file(path, LEAD)
  paw.cursor.set_beat(0)
  paw.commands.exec("import " .. path .. " tempo=yes")
  clip = paw.parts()[1]:clips()[1]
  eq(clip:get().start, 2, "the pickup's note on beat 3 of the first bar")
  eq(clip:notes()[1].start, 0, "where the clip starts")
  local names = {}
  for _, m in ipairs(paw.marks.list()) do
    names[#names + 1] = m.name .. "@" .. m.beat
  end
  eq(table.concat(names, " "), "A@3", "a mark at the rehearsal mark")
  local num, den = paw.tempo.signature_at(1)
  eq(num .. "/" .. den, "3/4", "the time signature with tempo=yes")
end)

test("musicxml: :notation.export writes the score clip back, and `all` every part as a part of the score", function()
  fresh()
  local mx = load()
  local path = T.scratch .. "/mx-changes.musicxml"
  write_file(path, CHANGES)
  paw.commands.exec("open! " .. path)
  local part = paw.parts()[1]
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  local out = T.scratch .. "/mx-changes-out.musicxml"
  paw.commands.exec("notation.export " .. out)
  local again = assert(mx.read(out))
  eq(describe(again.parts[1].score), describe(assert(mx.parse(CHANGES)).parts[1].score), "the score as it came in")
  local other = paw.add_part({ name = "Bass" })
  other:add_clip({ start = 0, length = 4, notes = { { pitch = 40, start = 0, length = 4, velocity = 80 } } })
  paw.flush()
  paw.commands.exec("notation.export " .. T.scratch .. "/mx-all.mxl all")
  local both = assert(mx.read(T.scratch .. "/mx-all.mxl"))
  eq(#both.parts, 2, "two parts")
  eq(both.parts[2].name, "Bass", "the plain MIDI clip's part too, written as a score")
  eq(#both.parts[2].score.measures, #both.parts[1].score.measures, "as many bars as the longest part")
  eq(describe(both.parts[2].score):find("s1v1: E2/1:1", 1, true) ~= nil, true, "the bass's whole note")
end)

--- A lyric of a file: its verse, syllabic, text and what is after the text.
local function L(verse, syllabic, text, rest)
  return ('<lyric number="%d"><syllabic>%s</syllabic><text>%s</text>%s</lyric>'):format(
    verse,
    syllabic,
    text,
    rest or ""
  )
end
local function line(kind) return '<lyric number="1"><extend type="' .. kind .. '"/></lyric>' end
local TIE, TIED = '<tie type="start"/>', '<tie type="stop"/>'

--- The notes of a bar (their pitches; `r` a rest) with what is on each, the
--- syllables that paw reads (a verse in a string, `.` for none), the lyrics
--- that it writes, and what it says of the file.
for _, case in ipairs({
  {
    "a syllable over three notes",
    { "C5", L(1, "single", "la", "<extend/>"), "D5", "", "E5", "", "F5", L(1, "single", "mi") },
    { "la - - mi" },
    "1 single:la>, 1 single:mi",
  },
  {
    "a syllable on a tied note",
    { "C5", TIE .. L(1, "single", "la", "<extend/>"), "C5", TIED, "D5", L(1, "single", "mi"), "r", "" },
    { "la . mi" },
    "1 single:la>, 1 single:mi",
  },
  {
    "a word with hyphens over more notes than syllables",
    { "C5", L(1, "begin", "glo"), "D5", "", "E5", L(1, "middle", "ri"), "F5", L(1, "end", "a") },
    { "glo- - ri- a" },
    "1 begin:glo>, 1 middle:ri, 1 end:a",
  },
  {
    "two verses that hold other notes",
    {
      "C5",
      L(1, "single", "la", "<extend/>") .. L(2, "begin", "a"),
      "D5",
      L(2, "end", "men", "<extend/>"),
      "E5",
      L(1, "single", "mi"),
      "F5",
      L(1, "single", "fa") .. L(2, "single", "so"),
    },
    { "la - mi fa", "a- men - so" },
    "1 single:la>, 2 begin:a, 2 end:men>, 1 single:mi, 1 single:fa, 2 single:so",
  },
  {
    "the last syllable of a second verse, up to where the first goes on",
    {
      "C5",
      L(1, "begin", "a") .. L(2, "single", "so", "<extend/>"),
      "D5",
      "",
      "E5",
      L(1, "end", "men"),
      "F5",
      "",
    },
    { "a- - men .", "so - . ." },
    "1 begin:a>, 2 single:so>, 2 >stop, 1 end:men",
  },
  {
    "two words that a file joins in one text",
    { "C5", L(1, "single", "ra‿es"), "D5", L(1, "single", "mi"), "r", "", "r", "" },
    { "ra_es mi" },
    "1 single:ra+single:es, 1 single:mi",
  },
  {
    "a line that stops before a note with no syllable",
    { "C5", L(1, "single", "la", '<extend type="start"/>'), "D5", line("stop"), "E5", "", "F5", L(1, "single", "mi") },
    { "la - . mi" },
    "1 single:la>, 1 >stop, 1 single:mi",
  },
  {
    "a line that stops on a tied note",
    { "C5", L(1, "single", "la", "<extend/>"), "D5", TIE, "D5", TIED .. line("stop"), "E5", "" },
    { "la - . ." },
    "1 single:la>, 1 >stop",
  },
  {
    "a line up to a rest",
    { "C5", L(1, "single", "la", "<extend/>"), "D5", "", "r", "", "E5", "" },
    { "la - ." },
    "1 single:la>",
  },
  {
    "a line that goes on after a rest",
    { "C5", L(1, "single", "la", "<extend/>"), "r", "", "D5", line("continue"), "E5", "" },
    { "la - -" },
    "1 single:la, 1 >continue",
    "1 line after a syllable on one note",
  },
  {
    "two words on one note",
    {
      "C5",
      L(1, "begin", "ca"),
      "D5",
      L(1, "end", "ra", "<elision> </elision><syllabic>begin</syllabic><text>es</text>"),
      "E5",
      L(1, "end", "ta"),
      "r",
      "",
    },
    { "ca- ra_es- ta" },
    "1 begin:ca, 1 end:ra+begin:es, 1 end:ta",
  },
}) do
  test("musicxml: lyrics keep " .. case[1], function()
    local bar = {}
    for i = 1, #case[2], 2 do
      bar[#bar + 1] = N(case[2][i], 1, { tail = case[2][i + 1] })
    end
    local text = score_xml({ "Soprano" }, { part_xml("P1", "", { table.concat(bar) }) })
    local score, again, out = round(text)
    for verse, want in ipairs(case[3]) do
      local got = {}
      for _, ev in ipairs(score.measures[1].voices[1].events) do
        if ev.kind == "chord" then
          local sung = ev.lyric
          if verse > 1 then sung = ev.lyrics and ev.lyrics[verse - 1] end
          got[#got + 1] = sung or "."
        end
      end
      eq(table.concat(got, " "), want, "verse " .. verse)
    end
    local written = {}
    for number, inside in out:gmatch('<lyric number="(%d)">(.-)</lyric>') do
      written[#written + 1] = number
        .. " "
        .. inside
          :gsub("<syllabic>(%w+)</syllabic><text>(.-)</text>", "%1:%2")
          :gsub("<elision>‿</elision>", "+")
          :gsub("<extend/>", ">")
          :gsub('<extend type="(%w+)"/>', ">%1")
    end
    eq(table.concat(written, ", "), case[4], "the lyrics written")
    eq(describe(again), describe(score), "read again")
    eq(open_text("sung", text), case[5], "what the message says")
  end)
end

test("musicxml: LilyPond is written from the score with its changes, endings, tuplets, graces and lyrics", function()
  local mx = load()
  local ly = require("notation.lilypond")
  local function lily(text)
    local file = assert(mx.parse(text))
    return ly.write({ { name = file.parts[1].name, score = file.parts[1].score } }, { title = "t" })
  end
  local a = lily(CHANGES)
  for _, want in ipairs({
    "\\key es \\major",
    "\\time 3/4",
    "\\clef bass",
    "\\key c \\minor",
    "\\time 3,3,2 8/8",
    '\\clef "treble_8"',
    "\\defaultTimeSignature",
  }) do
    eq(a:find(want, 1, true) ~= nil, true, want .. " in\n" .. a)
  end
  local b = lily(REPEATS)
  for _, want in ipairs({ '\\bar ".|:"', '\\bar ":|."', '(volta "1.")', '(volta "2.")', '\\bar "||"', '\\bar "|."' }) do
    eq(b:find(want, 1, true) ~= nil, true, want .. " in\n" .. b)
  end
  local c = lily(TUPLETS)
  for _, want in ipairs({
    "\\tuplet 3/2 {",
    "\\tuplet 5/4 {",
    "\\acciaccatura { d''8 }",
    "\\appoggiatura { b'8 }",
    "\\trill",
    "\\sfz",
    "\\arpeggio",
    "\\shortfermata",
    "\\>",
    "\\!",
  }) do
    eq(c:find(want, 1, true) ~= nil, true, want .. " in\n" .. c)
  end
  local d = lily(LEAD)
  for _, want in ipairs({
    "\\partial 4*1",
    '\\mark "A"',
    '\\lyricsto "p1s1v1" { "Oh" "hap" -- "py" "day" __',
    '"And" "sing" -- "ing" "now"',
    '^\\markup { "Am7" }',
  }) do
    eq(d:find(want, 1, true) ~= nil, true, want .. " in\n" .. d)
  end
  local e = lily(PIANO)
  for _, want in ipairs({ "\\new PianoStaff", "\\voiceTwo", '\\tempo "Andante" 4 = 72', "a''2~", "\\p", "\\<", "\\f" }) do
    eq(e:find(want, 1, true) ~= nil, true, want .. " in\n" .. e)
  end
end)

test(":notation.export takes the focused notation view's clip, else the arrange cursor's, and says which", function()
  fresh()
  if not paw.ext.loaded.notation then paw.ext.load("extensions/notation") end
  local view = require("notation")
  local lead = paw.add_part({ name = "Lead" })
  local drums = paw.add_part({ name = "Drums" })
  local melody = lead:add_clip({
    start = 0,
    length = 4,
    name = "melody",
    notes = { { pitch = 72, start = 0, length = 1 }, { pitch = 74, start = 1, length = 1 } },
  })
  drums:add_clip({ start = 0, length = 4, name = "beat", notes = { { pitch = 36, start = 0, length = 1 } } })
  paw.flush()
  local path = T.scratch .. "/uifix-export.pdf"
  paw.cursor.set_part(lead)
  paw.cursor.set_beat(1)
  paw.commands.exec("notation.export " .. path)
  eq(T.last_message(), "wrote 'melody' (Lead) to " .. path .. ", 1 page", "the clip under the arrange cursor")
  local f = io.open(path, "rb")
  local pdf = f and f:read("*a") or ""
  if f then f:close() end
  local box = { pdf:match("/MediaBox%s*%[%s*([%d%.]+)%s+([%d%.]+)%s+([%d%.]+)%s+([%d%.]+)") }
  eq(
    { math.floor(tonumber(box[3]) or 0), math.floor(tonumber(box[4]) or 0) },
    { 595, 842 },
    "a short score is on a whole sheet of A4 too"
  )
  os.remove(path)
  paw.cursor.set_part(drums)
  paw.commands.exec("notation.export " .. T.scratch .. "/uifix-export.musicxml")
  eq(T.last_message():find("'beat' (Drums)", 1, true) ~= nil, true, T.last_message())
  view:edit(melody)
  paw.ui.focus("notation")
  paw.commands.exec("notation.export " .. T.scratch .. "/uifix-export.musicxml")
  eq(
    T.last_message():find("'melody' (Lead)", 1, true) ~= nil,
    true,
    "the focused notation view's clip wins over the cursor: " .. T.last_message()
  )
  os.remove(T.scratch .. "/uifix-export.musicxml")
  paw.ui.focus("arrange")
end)
