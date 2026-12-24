-- Tests of the DAWproject extension, run by tests/suite.lua (`paw --clean -l tests/suite.lua dawproject`).
local T = ...
local paw = require("paw")
local api = paw.api
local test, eq, near = T.test, T.eq, T.near

local HERE = "extensions/interop"
local FIXTURES = HERE .. "/fixtures/dawproject/"

local dp
local function load()
  if not dp then
    paw.ext.load(HERE)
    dp = require("interop.dawproject")
  end
  return dp
end

--- The items of the group `group` of an import report. tests_rpp.lua of
--- this part uses it too.
function T.report_items(report, group)
  for _, g in ipairs(report:data()) do
    if g.name == group then return g.items end
  end
  return {}
end

--- Whether an item of the group `group` of an import report holds `text`.
function T.report_has(report, group, text)
  for _, item in ipairs(T.report_items(report, group)) do
    if item:find(text, 1, true) then return true end
  end
  return false
end

local folders = 0
local function scratch_dir()
  folders = folders + 1
  local dir = T.scratch .. "/dawproject" .. folders
  api.fs_mkdir(dir .. "/media")
  return dir
end

--- xmllint's verdict on a file against a schema of the format, or nil when
--- there is no xmllint.
local function validate(path, schema)
  if T.need("xmllint") then return nil end
  local out = path .. ".lint"
  local code =
    os.execute(string.format("xmllint --noout --schema '%s/schema/%s' '%s' > '%s' 2>&1", HERE, schema, path, out))
  return code == 0 or code == true, T.read_file(out)
end

-- The pieces ---------------------------------------------------------------------------

test("dawproject: tempo points in seconds are placed in beats", function()
  local d = load()
  local path = scratch_dir() .. "/seconds.dawproject"
  T.write_file(
    path,
    paw.zip.write({
      {
        name = "project.xml",
        data = [[<?xml version="1.0"?>
<Project version="1.0"><Transport><Tempo value="120"/></Transport><Arrangement>
<TempoAutomation timeUnit="seconds"><RealPoint time="2" value="60" interpolation="hold"/></TempoAutomation>
</Arrangement></Project>]],
      },
    })
  )
  d.import(path)
  local points = paw.tempo.points()
  eq(#points, 2, "a tempo change")
  near(points[2].beat, 4, 1e-9, "2 s at 120 BPM is beat 4")
end)

test("dawproject: an import is an action of the user, so its bakes are not held", function()
  local d = load()
  local dir = scratch_dir()
  T.write_file(dir .. "/studio.dawproject", T.read_file(FIXTURES .. "studio.dawproject"))
  d.import(dir .. "/studio.dawproject")
  T.until_(function() return #paw.bakes.list() > 0 end, "the stretched clips of the import ask for their bakes")
  for _, bake in ipairs(paw.bakes.list()) do
    eq(bake.state ~= "held", true, bake.what .. " is not held")
  end
end)

test("dawproject: import, part by part and clip by clip", function()
  local d = load()
  local dir = scratch_dir()
  T.write_file(dir .. "/studio.dawproject", T.read_file(FIXTURES .. "studio.dawproject"))
  local result = d.import(dir .. "/studio.dawproject")
  local report = result.report
  paw.flush()
  local p = paw.project.get()
  eq(p.name, "Studio Song", "the title of metadata.xml")
  eq(p.tempo, 120, "tempo")
  local points = paw.tempo.points()
  eq(#points, 2, "a tempo change")
  near(points[2].beat, 16, 1e-9, "at its beat")
  eq(points[2].bpm, 90, "to 90")
  eq(paw.tempo.bar_of(17), 5, "bar 5 starts the 3/4")
  local num, den = paw.tempo.signature_at(17)
  eq(num .. "/" .. den, "3/4", "the time signature changes")
  near(paw.master.volume, -6.0206, 1e-3, "master volume")

  local names = {}
  for i, t in ipairs(paw.parts()) do
    names[i] = t.name
  end
  eq(table.concat(names, ","), "Group,Bass,Drumloop,Reverb", "parts in order, the nested one after its group")
  local group, bass, drums, verb = paw.part("Group"), paw.part("Bass"), paw.part("Drumloop"), paw.part("Reverb")
  eq(bass.output, group.id, "Bass goes into its group")
  eq(group.output, nil, "the group to the master")
  eq(group.color, "#334455", "colour")
  near(bass.volume, 20 * math.log10(0.65914), 1e-3, "volume from a linear value")
  near(bass.pan, -0.5, 1e-9, "pan from a normalized value")
  eq(bass.solo, true, "solo")
  eq(drums.mute, true, "mute")
  eq(#bass.sends, 1, "a send")
  eq(bass.sends[1].target, verb.id, "to the reverb")
  near(bass.sends[1].level, -12.0412, 1e-3, "its level")
  eq(bass.sends[1].pre, true, "before the fader")

  -- Bass: notes, controllers, a looped clip.
  local clips = bass:clips()
  eq(#clips, 2, "two clips")
  local a = clips[1]:get()
  eq(a.name, "Bassline", "name")
  near(a.length, 8, 1e-9, "length")
  local notes = clips[1]:notes()
  eq(#notes, 2, "notes")
  eq(notes[1].velocity, 100, "velocity 0.787 is 100")
  eq(notes[2].meta.channel, 2, "MIDI channel 1 (from 0) is channel 2")
  near(notes[2].length, 0.5, 1e-9, "length")
  local moves = clips[1]:controls()
  eq(#moves, 3, "two controller points and a bend")
  eq(moves[1].type .. moves[1].number, "cc74", "CC 74")
  near(moves[1].value, 0.25, 1e-9, "its value")
  eq(moves[3].type, "bend", "the pitch wheel")
  near(moves[3].value, 0.5, 1e-9, "0.75 normalized is half up")
  local b = clips[2]:get()
  eq(b.muted, true, "a clip that is not enabled is muted")
  eq(b["loop"], true, "loops")
  near(b.loop_length, 2, 1e-9, "every 2 beats")
  near(b.loop_start, 0, 1e-9, "from its start")

  -- Drumloop: audio in a clip of clips, stretched by its warps.
  local dc = drums:clips()
  eq(#dc, 2, "two audio clips")
  local w = dc[1]:get()
  eq(w.name, "Drumfunk", "the outer clip's name")
  near(w.start, 4, 1e-9, "start")
  near(w.length, 4, 1e-9, "length")
  near(w.stretch, 2, 1e-9, "1 s of the file over 4 beats at 120 BPM: twice as long")
  near(w.offset, 0, 1e-9, "from the file's start")
  near(w.fade_in, 0.5, 1e-9, "the outer clip's fade in")
  near(w.fade_out, 0.25, 1e-9, "and fade out")
  eq(w.file:match("loop%.wav$") ~= nil, true, "the file taken out of the archive: " .. w.file)
  eq(T.read_file(w.file), T.read_file(FIXTURES .. "studio/audio/loop.wav"), "with the same bytes")
  local plain = dc[2]:get()
  near(plain.offset, 0.25, 1e-9, "playStart in seconds is the offset")
  near(plain.length, 2, 1e-9, "length")

  -- Automation: Bass volume, with a held stretch; the master's pan.
  local vol = bass:lane("volume")
  local pts = vol:points()
  eq(#pts, 3, "volume points")
  near(pts[2][2], -6.0206, 1e-3, "linear 0.5 is -6 dB")
  local shapes = api.lane_shapes(vol.id)
  eq(#shapes, 1, "the point without interpolation holds")
  near(shapes[1].beat, 4, 1e-9, "at beat 4")
  local mp = paw.master:lane("pan"):points()
  near(mp[1][2], -1, 1e-9, "master pan from normalized 0")

  -- Markers.
  local marks = require("interop").markers()
  eq(#marks, 2, "markers")
  eq(marks[1].name, "Intro", "name")
  eq(marks[1].color, "#ff0000", "colour")
  near(marks[2].beat, 8, 1e-9, "beat")

  -- What did not come across.
  eq(
    T.report_has(report, "Plugins and devices left as placeholders", "Nowhere Synth (not installed here)"),
    true,
    "CLAP left behind"
  )
  eq(T.report_has(report, "Plugins and devices left as placeholders", "Nowhere Verb"), true, "VST3 left behind")
  eq(T.report_has(report, "Note-off velocities", "Bass"), true, "a release velocity")
  local holders = bass.meta.dawproject_placeholders
  eq(holders[1].name, "Nowhere Synth", "the placeholder keeps the plugin")
  eq(paw.bytes.unbase64(holders[1].state), "nowhere-state-bytes", "and its state")
end)

-- Export -------------------------------------------------------------------------------

--- The project as plain data, for comparing two projects.
local function describe()
  local p = paw.project.get()
  local out = {
    tempo = p.tempo,
    sig = p.sig_num .. "/" .. p.sig_den,
    master = string.format("%.4f %.4f %s", paw.master.volume, paw.master.pan, tostring(paw.master.mute)),
    parts = {},
  }
  local name_of = {}
  for _, t in ipairs(paw.parts()) do
    name_of[t.id] = t.name
  end
  local map = paw.tempo.points()
  local tempo = {}
  for _, tp in ipairs(map) do
    tempo[#tempo + 1] = string.format("%.4f:%g:%s", tp.beat, tp.bpm, tostring(tp.ramp))
  end
  out.map = table.concat(tempo, " ")
  local lists = { paw.parts() }
  table.insert(lists[1], paw.master)
  for _, t in ipairs(lists[1]) do
    local g = t:get()
    local d = {
      string.format(
        "%s vol %.4f pan %.4f mute %s solo %s out %s colour %s",
        g.name,
        g.volume,
        g.pan,
        tostring(g.mute),
        tostring(g.solo),
        tostring(name_of[g.output]),
        tostring(g.color)
      ),
    }
    for _, s in ipairs(g.sends or {}) do
      d[#d + 1] = string.format("send %s %.4f pre %s", name_of[s.target], s.level, tostring(s.pre))
    end
    for _, lane in ipairs(t:lanes()) do
      local l = lane:get()
      local pts = {}
      for _, pt in ipairs(lane:points()) do
        pts[#pts + 1] = string.format("%.6f:%.4f", pt[1], pt[2])
      end
      for _, s in ipairs(api.lane_shapes(l.id)) do
        pts[#pts + 1] = string.format("%s@%.6f", s.shape, s.beat)
      end
      d[#d + 1] = string.format("lane %s %s %s", l.target, tostring(l.param), table.concat(pts, " "))
    end
    for _, dev in ipairs(t:devices()) do
      local keys = {}
      for k in pairs(dev.params) do
        keys[#keys + 1] = k
      end
      table.sort(keys)
      local params = {}
      for _, k in ipairs(keys) do
        params[#params + 1] = string.format("%s=%.4f", k, dev.params[k])
      end
      d[#d + 1] = string.format("device %s bypass %s %s", dev.kind, tostring(dev.bypass), table.concat(params, ","))
    end
    for _, c in ipairs(t.id ~= 0 and t:clips() or {}) do
      local cg = c:get()
      local line =
        string.format("clip %s %s %.6f+%.6f muted %s", cg.kind, cg.name, cg.start, cg.length, tostring(cg.muted))
      if cg["loop"] then line = line .. string.format(" loop %.6f+%.6f", cg.loop_start, cg.loop_length) end
      if cg.kind == "audio" then
        line = line
          .. string.format(
            " %s offset %.6f gain %.4f fades %.6f %.6f stretch %.6f",
            cg.file:match("[^/]+$"),
            cg.offset,
            cg.gain,
            cg.fade_in,
            cg.fade_out,
            cg.stretch
          )
      else
        for _, n in ipairs(c:notes()) do
          line = line
            .. string.format(
              " [%d %.6f %.6f %d %s]",
              n.pitch,
              n.start,
              n.length,
              n.velocity,
              tostring(n.meta and n.meta.channel)
            )
        end
        for _, m in ipairs(c:controls()) do
          line = line
            .. string.format(
              " {%s %s %s %.6f %.4f}",
              m.type,
              tostring(m.number or m.program),
              tostring(m.key),
              m.start,
              m.value
            )
        end
      end
      d[#d + 1] = line
    end
    out.parts[#out.parts + 1] = table.concat(d, "\n  ")
  end
  local marks = {}
  for _, m in ipairs(require("interop").markers()) do
    marks[#marks + 1] =
      string.format("%s@%.4f+%s %s %s", m.name, m.beat, tostring(m.length), tostring(m.color), tostring(m.note))
  end
  out.markers = table.concat(marks, ", ")
  return out
end

local function same(a, b)
  for _, key in ipairs({ "tempo", "sig", "master", "map", "markers" }) do
    eq(b[key], a[key], key)
  end
  eq(#b.parts, #a.parts, "number of parts")
  for i = 1, #a.parts do
    eq(b.parts[i], a.parts[i], "part " .. i)
  end
end

local function build(dir)
  T.fresh()
  T.move_master(9)
  paw.project.tempo = 100
  paw.project.sig_num = 3
  paw.project.sig_den = 4
  paw.tempo.set(12, 100, { ramp = true })
  paw.tempo.set(24, 80)
  paw.tempo.set_signature(10, 4, 4)
  paw.master.volume = -2
  paw.master.pan = 0.1
  paw.master.mute = true
  local bus = paw.add_part({ name = "Drum Bus", volume = -1.5 })
  local kick = paw.add_part({ name = "Kick", output = bus, pan = -0.2 })
  local snare = paw.add_part({ name = "Snare", output = bus, volume = -4 })
  local keys = paw.add_part({ name = "Keys", volume = -6, pan = 0.3 })
  local verb = paw.add_part({ name = "Verb" })
  local gtr = paw.add_part({ name = "Gtr" })
  kick.mute = true
  snare.solo = true
  keys.color = "#3a7bd5"
  bus.color = "#e04020"
  keys:send(verb, -9)
  api.part_set(snare.id, "sends", { { target = verb.id, level = -15.5, pre = true } })
  kick:add_clip({
    name = "kick",
    start = 0,
    length = 3,
    notes = {
      { pitch = 36, start = 0, length = 0.25, velocity = 120 },
      { pitch = 36, start = 1.5, length = 0.25, velocity = 90, meta = { channel = 10 } },
    },
  })
  local chords = keys:add_clip({
    name = "chords",
    start = 3,
    length = 6,
    notes = {
      { pitch = 60, start = 0, length = 2, velocity = 80 },
      { pitch = 64, start = 0, length = 2, velocity = 80 },
      { pitch = 67, start = 2.5, length = 0.125, velocity = 64 },
    },
  })
  chords:set_controls({
    { start = 0, type = "cc", number = 1, value = 0.5 },
    { start = 0.5, type = "program", program = 5 },
    { start = 1, type = "bend", value = -0.5 },
    { start = 1.5, type = "pressure", value = 0.75 },
    { start = 2, type = "pressure", key = 64, value = 0.25 },
  })
  local quiet =
    keys:add_clip({ name = "muted", start = 12, length = 3, notes = { { pitch = 72, start = 0, length = 1 } } })
  quiet.muted = true
  api.clip_add(kick.id, {
    name = "loop",
    start = 4,
    length = 5,
    notes = {
      { pitch = 38, start = -0.5, length = 0.25, velocity = 100 },
      { pitch = 42, start = 0.5, length = 0.25, velocity = 70 },
    },
    ["loop"] = true,
    loop_length = 2,
    loop_start = -0.5,
  })
  local wav = dir .. "/media/tone.wav"
  local audio = gtr:add_clip({ name = "tone", start = 1, file = wav, offset = 0.25, gain = 0 })
  audio.length = 2
  api.clip_set(audio.id, "fade_in", 0.25)
  api.clip_set(audio.id, "fade_out", 0.5)
  api.clip_add(gtr.id, { name = "slow", start = 4, file = wav, offset = 0.5, length = 2, stretch = 2 })
  api.clip_add(gtr.id, {
    name = "looped",
    start = 6,
    file = wav,
    offset = 0.75,
    length = 6,
    ["loop"] = true,
    loop_length = 2.5,
    loop_start = -0.4166666666666667,
  })
  keys:automate("volume"):set_points({ { 0, -10 }, { 4, 0 }, { 8, -120 } })
  api.lane_set_shapes(keys:lane("volume").id, { { beat = 0, shape = "hold", tension = 0 } })
  gtr:automate("pan"):set_points({ { 0, -1 }, { 6, 0.5 } })
  paw.master:automate("volume"):set_points({ { 0, 0 }, { 16, -6 } })
  local synth = verb:add_device("synth", { cutoff = 1200 })
  synth.bypass = true
  synth:automate("cutoff"):set_points({ { 0, 300 }, { 8, 3000 } })
  paw.marks.add(0, { name = "Intro" })
  paw.marks.add(9, { name = "Drop", color = "#ff8000", note = "the snare is late here" })
  paw.regions.add(3, 6, "Verse")
  paw.flush()
end

test("dawproject: export, then import, gives the same project", function()
  local d = load()
  local dir = scratch_dir()
  T.sine_wav(dir .. "/media/tone.wav", 2, 440, nil, 22050)
  build(dir)
  local before = describe()
  local path = dir .. "/built.dawproject"
  local result = d.export(path)
  local report = result.report
  eq(
    T.report_has(report, "Devices of paw (written as built-in devices that only paw reads)", "Verb: synth"),
    true,
    "paw's own devices are listed: " .. report:text()
  )
  eq(
    T.report_has(report, "Regions written as markers at their start (paw reads them back as regions)", "regions"),
    true,
    "regions are listed"
  )
  -- The archive holds the project, the metadata and the audio, once.
  local files, names = paw.zip.read(T.read_file(path))
  eq(table.concat(names, ","), "project.xml,metadata.xml,audio/tone.wav", "the files of the archive")
  eq(files["audio/tone.wav"], T.read_file(dir .. "/media/tone.wav"), "the audio file in it")
  -- Both XML files are valid by the official schemas.
  T.write_file(dir .. "/project.xml", files["project.xml"])
  T.write_file(dir .. "/metadata.xml", files["metadata.xml"])
  local ok, why = validate(dir .. "/project.xml", "Project.xsd")
  if ok ~= nil then
    eq(ok, true, "project.xml is valid: " .. tostring(why))
    eq((validate(dir .. "/metadata.xml", "MetaData.xsd")), true, "metadata.xml is valid")
  end
  -- And it comes back.
  d.import(path, { media_dir = dir .. "/back" })
  local after = describe()
  same(before, after)
  return ok == nil and "skipped the schema check: no xmllint (it is in the dev shell)" or nil
end)

test("dawproject: a note that plays across the edge of a comp is as long as it plays, and is listed", function()
  local d = load()
  T.fresh()
  local t = paw.add_part({ name = "Lead" })
  local clip = t:add_clip({ start = 0, length = 8, notes = { { pitch = 60, start = 1, length = 5, velocity = 90 } } })
  paw.takes.new(clip.id)
  clip:set_notes({ { pitch = 72, start = 0, length = 8, velocity = 90 } })
  paw.takes.comp(t.id, 1, 0, 2)
  api.clip_set(t:clips()[2].id, { length = 1 })
  paw.flush()
  local dir = scratch_dir()
  local result = d.export(dir .. "/comp.dawproject")
  local group = "Notes that play on across the edge of a comp, which a program stops at the end of the clip"
  eq(T.report_has(result.report, group, "Lead"), true, "the note is listed: " .. result.report:text())
  local files = paw.zip.read(T.read_file(dir .. "/comp.dawproject"))
  eq(files["project.xml"]:find('duration="2"', 1, true) ~= nil, true, "the note stops where the run of pieces ends")
end)

test("dawproject: the official schema accepts what paw writes of an imported project", function()
  local d = load()
  local dir = scratch_dir()
  T.write_file(dir .. "/studio.dawproject", T.read_file(FIXTURES .. "studio.dawproject"))
  d.import(dir .. "/studio.dawproject")
  d.export(dir .. "/again.dawproject")
  local files = paw.zip.read(T.read_file(dir .. "/again.dawproject"))
  T.write_file(dir .. "/project.xml", files["project.xml"])
  local ok, why = validate(dir .. "/project.xml", "Project.xsd")
  if ok == nil then return "skipped: no xmllint (it is in the dev shell)" end
  eq(ok, true, "valid: " .. tostring(why))
  -- The plugins that stayed behind go out again, with their states.
  local root = d.xml.parse(files["project.xml"])
  local clap =
    root:child("Structure"):child("Track"):child("Track"):child("Channel"):child("Devices"):child("ClapPlugin")
  eq(clap.attr.deviceID, "com.nowhere.synth", "the placeholder is written back")
  eq(files[clap:child("State").attr.path], "nowhere-state-bytes", "with its state")
  d.import(dir .. "/again.dawproject", { media_dir = dir .. "/back" })
  eq(paw.part("Bass").meta.dawproject_placeholders[1].name, "Nowhere Synth", "and comes back again")
end)

test("dawproject: plugins go out and come back with their settings", function()
  local d = load()
  local clap = "clap:in.lsp-plug.gate_mono"
  local vst3 = "vst3:Gate Mono"
  if not (T.has_device_kind(clap) and T.has_device_kind(vst3)) then return "skipped: LSP plugins not installed" end
  T.fresh()
  local t = paw.add_part({ name = "FX" })
  local a = t:add_device(clap)
  a:set("output_gain", -6)
  local v = t:add_device(vst3)
  v:set("sidechain_reactivity", 0.2)
  a:automate("output_gain"):set_points({ { 0, -12 }, { 4, 0 } })
  T.next_block(3) -- plugins take new values with their next audio block
  local want = api.device_get(v.id).params.sidechain_reactivity
  local path = T.scratch .. "/fx.dawproject"
  local result = d.export(path)
  eq(
    T.report_has(
      result.report,
      "VST3 plugins written without their class id (not installed here; a DAW finds them by name)",
      "FX: Gate Mono"
    ),
    false,
    "the VST3 class id is known"
  )
  local files = paw.zip.read(T.read_file(path))
  local cid = api.device_get(v.id).plugin.id
  eq(
    files["project.xml"]:find('<Vst3Plugin id="[^"]*" name="Gate Mono" deviceID="' .. cid .. '"') ~= nil,
    true,
    "written as deviceID"
  )
  eq(files["plugins/001.clap-preset"] ~= nil, true, "the CLAP state")
  eq(files["plugins/002.vstpreset"]:sub(1, 4), "VST3", "the VST3 state as a .vstpreset")
  d.import(path)
  local devs = paw.part("FX"):devices()
  eq(#devs, 2, "both plugins")
  eq(devs[1].kind, clap, "CLAP back")
  near(devs[1].params.output_gain, -6, 1e-3, "CLAP setting from its state")
  eq(devs[2].kind, vst3, "VST3 back")
  near(devs[2].params.sidechain_reactivity, want, 1e-6, "VST3 setting from its .vstpreset")
  local lane = devs[1]:lane("output_gain")
  eq(lane ~= nil, true, "the parameter's automation")
  near(lane:points()[1][2], -12, 1e-3, "its first point")
end)

-- Commands -------------------------------------------------------------------------------

test("dawproject: a plugin's id of a parameter is written signed, as DAWs write it", function()
  load()
  local own = require("interop.dawproject.export").own_param_id
  eq(own({ id = "12" }), 12, "a small id as it is")
  eq(own({ id = "2683833795" }), -1611133501, "one of 2^31 and above below 0")
  eq(own({ id = "wet" }), nil, "the host's own parameters have none")
end)

for _, format in ipairs({ "clap", "vst3" }) do
  test("dawproject: " .. format .. " plugin lanes and ids go out with the plugin's own ids, and come back", function()
    local d = load()
    local kind
    for _, t in ipairs(api.device_types()) do
      if not kind and t.format == format and t.name == "Limiter Stereo" then kind = t.kind end
    end
    if not kind then return "skipped: test plugins not found" end
    T.fresh()
    local part = paw.add_part({ name = "Lim" })
    part:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 4 } } })
    local fx = part:add_device(kind)
    local gain = api.device_param(fx.id, "input_gain")
    api.lane_add(
      part.id,
      { target = "param", device = fx.id, param = "input_gain", points = { { 0, gain.min }, { 4, gain.max } } }
    )
    local dir = scratch_dir()
    d.export(dir .. "/ids.dawproject")
    local xml = paw.zip.read(T.read_file(dir .. "/ids.dawproject"))["project.xml"]
    local n = tonumber(gain.id)
    local signed = string.format("%d", n >= 2 ^ 31 and n - 2 ^ 32 or n)
    eq(
      xml:find('name="Input gain" parameterID="' .. signed .. '"', 1, true) ~= nil,
      true,
      "the plugin's own id of the parameter"
    )
    local plugin = fx:get().plugin
    eq(xml:find('deviceID="' .. plugin.id .. '"', 1, true) ~= nil, true, "and of the plugin: " .. plugin.id)
    T.write_file(dir .. "/project.xml", xml)
    local ok, why = validate(dir .. "/project.xml", "Project.xsd")
    if ok ~= nil then eq(ok, true, "project.xml is valid: " .. tostring(why)) end
    T.fresh()
    d.import(dir .. "/ids.dawproject", { media_dir = dir .. "/back" })
    local lanes = api.lane_list(paw.parts()[1].id)
    eq(#lanes, 1, "the lane comes back")
    eq(lanes[1].param, "input_gain", "on the same parameter")
  end)
end

test("dawproject: a CLAP plugin that refuses its state comes in with its defaults, and the report says so", function()
  local built = os.getenv("PAW_TEST_STUB")
  if not (built and io.open(built)) then return "skipped: the stub plugin is not built" end
  local d = load()
  local dir = scratch_dir()
  os.execute("mkdir -p '" .. dir .. "/plugs' && cp '" .. built .. "' '" .. dir .. "/plugs/stub.clap'")
  paw.plugins.add_dir(dir .. "/plugs", "stubs")
  T.after(function() paw.plugins.remove_dir(dir .. "/plugs") end)
  T.write_file(
    dir .. "/refused.dawproject",
    paw.zip.write({
      {
        name = "project.xml",
        data = [[<?xml version="1.0"?>
<Project version="1.0"><Transport><Tempo value="120"/></Transport><Structure>
<Track contentType="notes" id="t1" name="Stub"><Channel id="c1" role="regular"><Devices>
<ClapPlugin deviceID="dev.paw.stub" deviceName="Stub" deviceRole="instrument" id="p1" name="Stub">
<State path="plugins/stub.clap-preset"/></ClapPlugin></Devices></Channel></Track></Structure></Project>]],
      },
      { name = "plugins/stub.clap-preset", data = "\255\255\255\255" },
    })
  )
  local result = d.import(dir .. "/refused.dawproject")
  local devices = paw.part("Stub"):devices()
  eq(devices[1] and devices[1].kind, "clap:dev.paw.stub", "the plugin comes in: " .. result.report:text())
  eq(
    T.report_has(result.report, "Plugin settings", "the plugin did not take its state; defaults used"),
    true,
    "the report says so: " .. result.report:text()
  )
end)

test("dawproject: the level of a send is written, and a lane that is not is named by its part and lane", function()
  local d = load()
  local dir = scratch_dir()
  T.fresh()
  local verb = paw.add_part({ name = "Verb" })
  local drums = paw.add_part({ name = "Drums" })
  drums:send(verb, -6)
  local node
  for _, n in ipairs(api.part_get(drums.id).graph.nodes) do
    if n.level then node = n.id end
  end
  api.lane_add(drums.id, { target = "send", node = node, points = { { 0, -12 }, { 4, 0 } } })
  local mute = api.lane_add(drums.id, { target = "mute", points = { { 0, 1 } } })
  paw.flush()
  local result = d.export(dir .. "/send.dawproject")
  local group = "Automation lanes that are not written (the file plays without them)"
  eq(T.report_items(result.report, group), { "Drums: " .. api.lane_get(mute).name }, result.report:text())
  local xml = paw.zip.read(T.read_file(dir .. "/send.dawproject"))["project.xml"]
  local send = xml:match("<Send [^>]*>.-</Send>")
  local id = send and send:match('<Volume [^>]-id="([^"]+)"')
  eq(xml:find('<Target parameter="' .. tostring(id) .. '"', 1, true) ~= nil, true, "a timeline moves the level")
  T.write_file(dir .. "/project.xml", xml)
  local ok, why = validate(dir .. "/project.xml", "Project.xsd")
  if ok == nil then return "skipped the schema check: no xmllint (it is in the dev shell)" end
  eq(ok, true, "project.xml is valid: " .. tostring(why))
end)
