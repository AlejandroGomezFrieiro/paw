-- Tests for the mix diagnostics, run by tests/suite.lua with its helpers.
local T = ...
local test, eq, near, fresh, scratch = T.test, T.eq, T.near, T.fresh, T.scratch
local api = paw.api

local mixdiag

local function load()
  if not mixdiag then
    paw.ext.load("extensions/mixdiag")
    mixdiag = require("mixdiag")
  end
  mixdiag.clear()
  paw.opt.mixdiag_target = "streaming"
  paw.opt.mixdiag_ignore = ""
  return mixdiag
end

local function rate() return api.engine_get().sample_rate end

--- Write a 16-bit stereo WAV of `seconds`, with `fn(t)` giving left and right.
local function wav(name, seconds, fn)
  local sr = rate()
  local left, right = {}, {}
  for i = 0, math.floor(seconds * sr) - 1 do
    local l, r = fn(i / sr)
    left[#left + 1], right[#right + 1] = math.max(-1, math.min(1, l)), math.max(-1, math.min(1, r))
  end
  return T.write_wav(scratch .. "/" .. name, left, right, sr)
end

local function sine(freq, db)
  local amp = 10 ^ (db / 20)
  return function(t)
    local x = amp * math.sin(2 * math.pi * freq * t)
    return x, x
  end
end

--- A synth part holding notes over a stretch of beats.
local function synth(name, start, length, opts)
  local t = paw.add_part({ name = name, volume = opts and opts.volume or 0 })
  t:add_device("synth", { wave = opts and opts.wave or 0, attack = 0.005, release = 0.05, sustain = 1 })
  t:add_clip({
    name = name,
    start = start,
    length = length,
    notes = { { pitch = opts and opts.pitch or "A3", start = 0, length = length } },
  })
  return t
end

local function audio(name, start, path)
  local t = paw.add_part({ name = name })
  t:add_clip({ name = name, start = start, file = path })
  return t
end

local function by_rule(findings, rule)
  local out = {}
  for _, f in ipairs(findings) do
    if f.rule == rule then out[#out + 1] = f end
  end
  return out
end

local function describe(findings)
  local lines = {}
  for _, f in ipairs(findings) do
    lines[#lines + 1] = f.severity .. " " .. f.rule .. ": " .. mixdiag.format(f)
  end
  return table.concat(lines, "\n")
end

local function one(findings, rule, pattern)
  local list = by_rule(findings, rule)
  if #list == 0 then error("no `" .. rule .. "` finding among:\n" .. describe(findings), 2) end
  if not pattern then return list[1], list end
  for _, f in ipairs(list) do
    if mixdiag.format(f):find(pattern) then return f, list end
  end
  error(string.format("no `%s` finding mentions %q among:\n%s", rule, pattern, describe(list)), 2)
end

local function none(findings, rule)
  if #by_rule(findings, rule) > 0 then error("unexpected `" .. rule .. "` finding:\n" .. describe(findings), 2) end
end

local function measure(scope)
  paw.flush()
  return mixdiag.analyze(scope or "song", { wait = true, quiet = true })
end

-- Measurement through the API -------------------------------------------------

test("mixdiag: a file of a -23 dBFS 1 kHz sine reads -23 LUFS", function()
  load()
  local path = wav("tone.wav", 12, sine(1000, -23))
  local r = api.measure({ file = path })
  near(r.integrated, -23, 0.1, "integrated")
  near(r.true_peak, -23, 0.1, "true peak")
  near(r.short_term_max, -23, 0.1, "short-term max")
  eq(r.clip_runs, 0, "no clipping")
  near(r.correlation, 1, 1e-3, "mono file")
  eq(#r.series.momentary, 120, "a point every 100 ms")
end)

test(
  "mixdiag: a measure of a sound file decodes it on its thread, so a file that cannot be read fails in the poll",
  function()
    load()
    local path = scratch .. "/not-a-sound.wav"
    T.write_file(path, "these bytes are not a sound file")
    local id = api.measure_start({ file = path })
    T.settle()
    local status = api.measure_poll(id)
    eq(status.done, true, "the start returned before the decode, which ended on the thread")
    eq(type(status.error), "string", "the poll gives why the file cannot be read")
  end
)

test("mixdiag: a part's contribution is measured alone", function()
  load()
  fresh()
  paw.project.tempo = 120
  local a = synth("A", 0, 8, { volume = 0 })
  synth("B", 0, 8, { volume = -20, pitch = "E4" })
  paw.flush()
  local both = api.measure({ start = 0, ["end"] = 8 })
  local alone = api.measure({ start = 0, ["end"] = 8, part = a.id })
  local b_alone = api.measure({ start = 0, ["end"] = 8, part = paw.part("B").id })
  eq(alone.part, a.id, "the result says which part")
  near(alone.integrated, both.integrated, 0.2, "A is most of the mix")
  near(alone.integrated - b_alone.integrated, 20, 1, "B alone is 20 dB lower")
  eq(paw.part("B").solo, false, "the project's solos are untouched")
  near(alone.seconds, 4 + 1, 0.01, "8 beats at 120 bpm and a 1 s tail")
end)

-- Findings ------------------------------------------------------------------------

test("mixdiag: meeting EBU R 128 after following the advice", function()
  load()
  fresh()
  paw.project.tempo = 120
  synth("Pad", 0, 16, { volume = 0 })
  paw.opt.mixdiag_target = "ebu"
  local f = one(measure(), "loudness", "EBU R 128")
  eq(f.severity, "error", "a delivery rule")
  local r = mixdiag.result
  -- "lower the master by X dB": do it and measure again.
  paw.master.volume = paw.master.volume + (-23 - r.integrated)
  local after = measure()
  none(after, "loudness")
  eq(describe(after), "", "a clean mix has no findings")
  near(mixdiag.result.integrated, -23, 0.1, "now at -23 LUFS")
  eq(mixdiag.line:find("LUFS") ~= nil, true, "a summary line")
end)

test("mixdiag: clipping, true peak, loudness and a part over full scale", function()
  load()
  fresh()
  paw.project.tempo = 120
  synth("Quiet", 0, 24, { volume = -18 })
  local hot = synth("Hot", 8, 8, { volume = 18, wave = 1 })
  local findings = measure()
  local clip = one(findings, "clip", "clips at bar 3")
  eq(clip.severity, "error", "clipping is an error")
  near(clip.beat, 8, 0.1, "where the hot part starts")
  local over = one(findings, "part_over", "Hot")
  eq(over.part, hot.id, "on the hot part")
  near(over.beat, 8, 0.1, "where it first went over")
  local tp = one(findings, "true_peak", "dBTP")
  eq(tp.part, 0, "on the master")
  one(findings, "loudness", "turns the song down")
end)

test("mixdiag: true peak over the ceiling without clipping", function()
  load()
  fresh()
  paw.project.tempo = 120
  audio("Tone", 0, wav("hot.wav", 6, sine(1000, -0.4)))
  local findings = measure()
  none(findings, "clip")
  local f = one(findings, "true_peak", "ceiling")
  near(f.beat, 0, 12, "placed in the song")
  -- Louder than -14 LUFS, so the stricter -2 dBTP applies.
  eq(mixdiag.format(f):find("-2.0 dBTP") ~= nil, true, "Spotify's ceiling for loud masters: " .. mixdiag.format(f))
  paw.opt.mixdiag_target = "none"
  none(measure(), "true_peak")
end)

test("mixdiag: a passage out of phase, and a mix that cancels in mono", function()
  load()
  fresh()
  paw.project.tempo = 120
  synth("Bed", 0, 24, { volume = -12 })
  local flipped = wav("flipped.wav", 3, function(t)
    local x = 0.5 * math.sin(2 * math.pi * 300 * t)
    return x, -x
  end)
  audio("Wide", 10, flipped)
  local f = one(measure(), "phase", "correlation down to %-0.9%d from bar 3")
  near(f.beat, 10, 0.01, "where the flipped part starts")

  fresh()
  audio("Wide", 0, flipped)
  local g = one(measure(), "mono", "cancels completely")
  eq(g.severity, "error", "nothing left in mono")
end)

test("mixdiag: DC offset, infrasonic energy and silence at the ends", function()
  load()
  fresh()
  paw.project.tempo = 120
  audio(
    "Offset",
    8,
    wav("dc.wav", 4, function(t)
      local x = 0.2 * math.sin(2 * math.pi * 200 * t)
      return x + 0.05, x
    end)
  )
  audio(
    "Rumble",
    16,
    wav("rumble.wav", 4, function(t)
      local x = 0.5 * math.sin(2 * math.pi * 12 * t)
      return x, x
    end)
  )
  local tail = paw.add_part({ name = "Late" })
  tail:add_device("synth")
  tail:add_clip({ start = 28, length = 8, notes = {} }) -- an empty clip keeps the song going
  local findings = measure()
  local dc = one(findings, "dc", "left side from bar 3 for 4 s")
  eq(mixdiag.format(dc):find("5.00 %%") ~= nil, true, "5 % offset: " .. mixdiag.format(dc))
  near(dc.beat, 8, 1e-6, "placed where the offset starts")
  eq(#by_rule(findings, "dc"), 1, "only the left side")
  one(findings, "infrasonic", "below 22 Hz")
  local silence = by_rule(findings, "silence")
  eq(#silence, 2, "silence at both ends:\n" .. describe(findings))
  eq(silence[1].message:find("starts with 4.0 s") ~= nil, true, silence[1].message)
  eq(silence[2].message:find("before the end") ~= nil, true, silence[2].message)
  none(findings, "no_sound")
end)

test("mixdiag: things that look forgotten", function()
  load()
  fresh()
  paw.project.tempo = 120
  local a = synth("Lead", 0, 8)
  a:devices()[1].bypass = true
  local b = synth("Pad", 0, 8, { volume = -10 })
  b.mute = true
  local c = synth("Keys", 0, 8, { volume = -10 })
  c:add_clip({ start = 8, length = 4, notes = { { pitch = 60, start = 0 } } }).muted = true
  local lane = c:automate("volume")
  lane:add(0, -6)
  lane:add(4, 0)
  lane.enabled = false
  local findings = measure()
  local forgotten = by_rule(findings, "forgotten")
  local text = describe(forgotten)
  for _, want in ipairs({
    "on Lead is bypassed",
    "Pad is muted",
    "Keys has 1 muted clip",
    "volume automation on Keys is switched off",
  }) do
    eq(text:find(want, 1, true) ~= nil, true, "mentions `" .. want .. "`:\n" .. text)
  end
  -- A bypassed instrument also makes no sound.
  eq(one(findings, "no_sound").part, a.id, "the bypassed instrument's part")
  -- Solo: the measurement only hears soloed parts, and names a soloed part that made no sound.
  c.solo = true
  a.solo = true
  local soloed = measure()
  one(soloed, "forgotten", "soloed")
  eq(one(soloed, "no_sound").part, a.id, "the soloed part with no sound")
  -- Rules can be switched off by name.
  paw.opt.mixdiag_ignore = "forgotten, no_sound"
  local quiet = measure()
  none(quiet, "forgotten")
  none(quiet, "no_sound")
end)

test("mixdiag: a silent render, and rules other extensions add", function()
  load()
  fresh()
  local t = synth("Lead", 0, 8)
  t.mute = true
  one(measure(), "silent", "silent")
  mixdiag.rules.always = {
    desc = "a test rule",
    check = function(ctx, add) add({ severity = "hint", message = "hello " .. ctx.range.label, beat = 2 }) end,
  }
  local ok, findings = pcall(measure)
  mixdiag.rules.always = nil
  assert(ok, findings)
  eq(one(findings, "always").message, "hello song", "the added rule ran")
end)

-- Running it ----------------------------------------------------------------------

--- Poll a measurement started without waiting until it is done.
local function settle()
  T.until_(function()
    mixdiag.poll()
    return not mixdiag.job
  end, "the measurement to finish", 60000)
end

test("mixdiag: measuring in the background, the loop and a selection", function()
  load()
  fresh()
  paw.ui.focus("arrange")
  paw.keymap.feed("<Esc><Esc>")
  paw.project.tempo = 120
  synth("Pad", 0, 32, { volume = -6 })
  paw.flush()
  local done
  mixdiag.analyze("song", { quiet = true, done = function(f) done = f end })
  eq(mixdiag.job ~= nil, true, "running")
  eq(type(mixdiag.job.progress), "number", "with progress")
  settle()
  eq(type(done), "table", "the callback got the findings")
  near(mixdiag.result.seconds, 16 + 1, 0.01, "the whole song")

  paw.transport.loop_start, paw.transport.loop_end = 8, 16
  paw.cmd("mix.analyze", { "loop" })
  settle()
  eq(mixdiag.result.start, 8, "the loop's start")
  near(mixdiag.result.seconds, 4 + 1, 0.01, "the loop's length")
  eq(mixdiag.range_measured.label, "loop", "labelled")

  -- In visual mode <leader>ma measures the selection.
  paw.opt.grid = 1
  paw.cursor.set_part(paw.part("Pad"))
  paw.cursor.set_beat(4)
  paw.keymap.feed("v3l<leader>ma")
  eq(paw.keymap.mode, "n", "back to normal mode")
  settle()
  eq(mixdiag.range_measured.label, "selection", "the selection")
  eq(mixdiag.result.start, 4, "from the selection's start")
  near(mixdiag.result["end"], 8, 1e-9, "to its end, with the cell of the cursor")

  -- A measurement can be cancelled.
  mixdiag.analyze("song", { quiet = true })
  eq(mixdiag.cancel(), true, "cancelled")
  eq(mixdiag.job, nil, "nothing running")
  mixdiag.clear()
end)

test("mixdiag: <leader>ma measures the mix without an error message", function()
  load()
  T.start()
  paw.ui.focus("arrange")
  synth("Pad", 0, 8, { volume = -6 })
  paw.flush()
  local first = #paw.ui.messages() + 1
  T.keys("<leader>ma")
  settle()
  local errors = {}
  for i = first, #paw.ui.messages() do
    if paw.ui.messages()[i].level == "error" then errors[#errors + 1] = paw.ui.messages()[i].text end
  end
  eq(table.concat(errors, "\n"), "", "no error message")
  mixdiag.clear()
end)

test("mixdiag: the status line says how far it measured, and the result stays on screen until a key", function()
  load()
  T.start()
  paw.ui.focus("arrange")
  synth("Pad", 0, 8, { volume = -6 })
  paw.flush()
  T.keys("<leader>ma")
  eq(paw.status.components:get("work").fn(), { { "measuring the song 0%", "StatusLine" } }, "the status line")
  settle()
  eq(paw.status.components:get("work").fn(), nil, "nothing after the end")
  T.advance(60000)
  local shown = api.message_shown()
  eq(shown and shown.text:match("^mix %(song, 0:04 measured%): LUFS") ~= nil, true, shown and shown.text)
  T.keys("<Esc>")
  eq(api.message_shown(), nil, "the next key takes it off")
  mixdiag.clear()
end)

test("mixdiag: a measurement waits on a timer for a provider of sound, while the keys work", function()
  load()
  T.start()
  synth("Pad", 0, 8, { volume = -6 })
  local looks = 0
  paw.render.provide("test", {
    pending = function()
      looks = looks + 1
      if looks > 3 then return {} end
      return { { what = "Pad: 1 phrase", state = "working" } }
    end,
  })
  T.after(function() paw.render.provide("test", nil) end)
  local found
  mixdiag.analyze("song", { quiet = true, done = function(findings) found = findings end })
  eq({ mixdiag.job ~= nil, mixdiag.job and mixdiag.job.id }, { true, nil }, "it waits, and no measurement runs yet")
  T.advance_until(function()
    mixdiag.poll()
    return found
  end, "the measurement after the provider is ready", 5000)
  eq(looks, 4, "it measured after the fourth look")
  mixdiag.clear()
end)

test("mixdiag: a measurement that a provider of sound stops does not offer a word of a render", function()
  load()
  T.start()
  synth("Pad", 0, 8, { volume = -6 })
  paw.render.provide("test", {
    pending = function() return { { what = "Pad: 1 phrase", state = "failed", why = "no voice" } } end,
  })
  T.after(function() paw.render.provide("test", nil) end)
  local said = "measurement not started: Pad: 1 phrase is not ready (no voice)"
  mixdiag.analyze("song")
  eq(paw.ui.messages()[#paw.ui.messages()].text, "mix: " .. said, "while the keys work")
  local ok, why = pcall(mixdiag.analyze, "song", { wait = true })
  eq({ ok, why }, { false, said }, "and with a wait")
end)

--- A project with findings at known places: clipping from beat 8 (bar 3) on
--- the Hot part, a passage out of phase at beat 20 (bar 6), silence from
--- beat 26 and a muted clip at beat 28 on Keys.
local function findings_at_known_places()
  load()
  fresh()
  paw.ui.focus("arrange")
  paw.keymap.feed("<Esc><Esc>")
  paw.project.tempo = 120
  paw.opt.mixdiag_target = "none"
  local hot = synth("Hot", 8, 4, { volume = 18, wave = 1 })
  audio(
    "Wide",
    20,
    wav("flipped2.wav", 3, function(t)
      local x = 0.5 * math.sin(2 * math.pi * 300 * t)
      return x, -x
    end)
  )
  local keys = synth("Keys", 0, 4, { volume = -20 })
  keys:add_clip({ start = 28, length = 4, notes = { { pitch = 60, start = 0 } } }).muted = true
  measure()
  return hot, keys
end

test("mixdiag: the findings are diagnostics on their parts, fixed from the mixer", function()
  load()
  fresh()
  paw.project.tempo = 120
  synth("Quiet", 0, 24, { volume = -18 })
  local hot = synth("Hot", 8, 8, { volume = 18, wave = 1 })
  local findings = measure()
  paw.lsp.settle()
  local over = one(findings, "part_over", "Hot")
  local about = paw.diagnostic.get(paw.address.part(hot.id), { namespace = "mixdiag" })
  eq(#about, 1, "the part over full scale is a diagnostic on the part")
  eq(about[1].message, mixdiag.format(over), "saying what the report says")
  eq(#paw.diagnostic.get(nil, { namespace = "mixdiag" }), #findings, "one for each finding")
  -- The mixer marks the strip, and the fix is offered there.
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  paw.cursor.set_part(hot.id)
  local screen = table.concat(api.ui_snapshot(140, 50), "\n")
  eq(
    screen:find(paw.draw.g.warn, 1, true) ~= nil or screen:find(paw.draw.g.error, 1, true) ~= nil,
    true,
    "the strip is marked:\n" .. screen
  )
  api.undo_checkpoint()
  paw.keymap.feed("<leader>la")
  local state = paw.pick.state()
  eq(state and state.matches[1]:find("Lower Hot by", 1, true) ~= nil, true, "the fix, in the picker")
  paw.keymap.feed("<CR>")
  api.undo_checkpoint()
  near(paw.part(hot.id).volume, 18 - over.lower, 1e-6, "the fader comes down by what the finding says")
  paw.undo()
  eq(paw.part(hot.id).volume, 18, "one undo puts it back")
  paw.ui.hide("mixer")
  paw.ui.focus("arrange")
  mixdiag.clear()
  eq(#paw.diagnostic.get(nil, { namespace = "mixdiag" }), 0, "cleared with the findings")
end)

test("mixdiag: the findings are diagnostics: ]d and [d go from one to the next", function()
  local hot, keys = findings_at_known_places()
  local placed = {}
  for _, f in ipairs(mixdiag.findings) do
    if f.beat then placed[#placed + 1] = f end
  end
  eq(#placed >= 3, true, "findings with places:\n" .. describe(mixdiag.findings))
  paw.cursor.set_part(keys)
  paw.cursor.set_beat(2)
  T.keys("]d")
  near(paw.cursor.beat, 8, 0.01, "]d goes to the clipping on the master")
  eq(paw.cursor.part_id(), keys.id, "which leaves the cursor's part alone")
  eq(paw.ui.message.text:find("clips at bar 3", 1, true) ~= nil, true, "its message is shown: " .. paw.ui.message.text)
  T.keys("]d")
  near(paw.cursor.beat, 8, 0.1, "then to the part that went over, in the same block")
  eq(paw.cursor.part_id(), hot.id, "on that part")
  paw.cursor.set_beat(12)
  T.keys("]d")
  near(paw.cursor.beat, 20, 0.01, "the passage out of phase")
  T.keys("]d")
  near(paw.cursor.beat, 26, 0.1, "the silence after the last sound")
  T.keys("]d")
  near(paw.cursor.beat, 28, 1e-6, "the muted clip")
  eq(paw.cursor.part_id(), keys.id, "on its part")
  T.keys("2[d")
  near(paw.cursor.beat, 20, 0.01, "2(d goes back two")
  T.keys("[d")
  eq(paw.cursor.beat < 19, true, "a count goes further: " .. paw.cursor.beat .. "\n" .. describe(placed))
  -- Past the last finding it wraps to the first.
  paw.cursor.set_beat(40)
  T.keys("]d")
  -- The cursor is on the nearest whole tick of the finding.
  eq(paw.cursor.tick, paw.timegrid.tick(placed[1].beat), "wraps to the first")
  -- <C-o> comes back from a jump.
  paw.cursor.set_beat(12)
  T.keys("]d")
  T.keys("<C-o>")
  eq(paw.cursor.beat, 12, "<C-o> returns")
  mixdiag.clear()
end)

test("mixdiag: the list of findings, in a picker or in its own view", function()
  findings_at_known_places()
  local had = paw.pick
  -- Without a picker: a list of its own.
  paw.pick = nil
  paw.cursor.set_beat(0)
  T.keys("<leader>mx")
  eq(paw.ui.float and paw.ui.float.name, "mixdiag", "the list is open")
  local screen = table.concat(api.ui_snapshot(140, 40), "\n")
  eq(screen:find("clips at bar 3", 1, true) ~= nil, true, "it shows the clipping")
  eq(screen:find("error", 1, true) ~= nil, true, "with its severity")
  local view = require("mixdiag.view").list_view
  local wanted
  for i, item in ipairs(view.items) do
    if item.finding.rule == "phase" then wanted = i end
  end
  for _ = 1, wanted - 1 do
    paw.keymap.feed("j")
  end
  paw.keymap.feed("<CR>")
  eq(paw.ui.float, nil, "Enter closes it")
  near(paw.cursor.beat, 20, 0.01, "and goes to the finding")
  -- With a picker, the list goes to it.
  local spec
  paw.pick = function(s) spec = s end
  mixdiag.list()
  eq(spec.title, "Mix", "picker title")
  eq(#spec.items, #mixdiag.findings, "an item per finding")
  local item
  for _, it in ipairs(spec.items) do
    if it.finding.rule == "clip" then item = it end
  end
  eq(item.text:find("^error") ~= nil, true, "text starts with the severity: " .. item.text)
  near(item.beat, 8, 0.1, "the item has a beat")
  paw.cursor.set_beat(30)
  spec.on_choose(item)
  near(paw.cursor.beat, 8, 0.1, "choosing goes there")
  paw.pick = had
  mixdiag.clear()
end)

--- What a window of the report shows, as one string of its runs.
local function report_text()
  local painted = paw.canvas.paint("mixdiag", 1200, 400, { cell = { w = 10, h = 20 }, fresh = true })
  local text = {}
  for _, op in ipairs(painted.ops) do
    if op[1] == "m" then text[#text + 1] = op[6] end
  end
  return table.concat(text, " ")
end

test("mixdiag: the report in a window of its own measures, reads and goes to findings", function()
  load()
  fresh()
  paw.ui.focus("arrange")
  paw.keymap.feed("<Esc><Esc>")
  paw.canvas.open_view("mixdiag")
  eq(report_text():find("nothing measured yet", 1, true) ~= nil, true, "before a measurement")
  synth("Hot", 8, 4, { volume = 18, wave = 1 })
  paw.flush()
  paw.canvas.key("mixdiag", "a")
  eq(mixdiag.job ~= nil, true, "a measures the song")
  eq(report_text():find("measuring the song", 1, true) ~= nil, true, "and the report says so")
  settle()
  local text = report_text()
  eq(text:find("LUFS", 1, true) ~= nil and text:find("dBTP", 1, true) ~= nil, true, "the numbers: " .. text)
  eq(text:find("clips at bar 3", 1, true) ~= nil, true, "and the findings")
  -- The findings with a place are in a band under the window's ruler.
  local flag
  for _, e in ipairs(paw.frontend.band_state().entries) do
    if e.name:match("^clip") then flag = e end
  end
  eq(flag ~= nil and flag.color == paw.canvas.palette.error, true, "the clipping is flagged in the colour of an error")
  paw.cursor.set_beat(0)
  paw.frontend.act.band(flag.band, flag.index)
  near(paw.cursor.beat, 8, 0.01, "a click on it goes there")
  -- In the report, Enter goes to the finding chosen and leaves it open.
  paw.cursor.set_beat(0)
  local items = mixdiag.items()
  for i, item in ipairs(items) do
    if item.finding.rule == "clip" then
      for _ = 1, i - 1 do
        paw.canvas.key("mixdiag", "j")
      end
    end
  end
  paw.canvas.key("mixdiag", "<CR>")
  near(paw.cursor.beat, 8, 0.01, "Enter goes to the finding")
  eq(paw.canvas.open_views.mixdiag ~= nil, true, "and the report stays open")
  paw.canvas.close("mixdiag")
  mixdiag.clear()
  flag = nil
  for _, e in ipairs(paw.frontend.band_state().entries) do
    if e.name:match("^clip") then flag = e end
  end
  eq(flag, nil, "cleared, the flags go")
end, { tier = "window" })

test("mixdiag: marks above the arrange view, and the summary", function()
  findings_at_known_places()
  paw.opt.zoom = 2
  -- The strip places its marks by the arrange view's geometry, which the view
  -- has only after its first paint. Paint once, so this test needs no earlier one.
  paw.ui.focus("arrange")
  api.ui_snapshot(120, 20)
  local screen = api.ui_snapshot(120, 20)
  eq(screen[1]:find("mix", 1, true) ~= nil, true, "the strip is docked on top: " .. screen[1])
  eq(screen[1]:find("E", 1, true) ~= nil, true, "with a mark for the clipping: " .. screen[1])
  T.keys("<leader>ms")
  eq(paw.ui.message.text:find("LUFS", 1, true) ~= nil, true, "summary: " .. paw.ui.message.text)
  T.keys("<leader>mt")
  eq(paw.opt.mixdiag_target ~= "none", true, "<leader>mt goes to the next target")
  paw.opt.mixdiag_target = "streaming"
  mixdiag.clear()
  screen = api.ui_snapshot(120, 20)
  eq(screen[1]:find("^ mix") == nil, true, "the strip goes with the findings")
end)

test("mixdiag: plugins are measured on the worker thread as a render plays them", function()
  load()
  local ran = 0
  for _, format in ipairs({ "clap", "lv2", "vst3" }) do
    local kind
    for _, info in ipairs(paw.device_types()) do
      if not kind and info.format == format and info.name:find("Limiter Stereo$") then kind = info.kind end
    end
    if kind then
      fresh()
      paw.project.tempo = 120
      local t = synth("Lead", 0, 8, { volume = 6, wave = 1 })
      t:add_device(kind)
      paw.flush()
      local rendered = T.render({ tail = 1, bits = 32 })
      local r = api.measure({ start = 0, ["end"] = 8, tail = 1 })
      near(r.sample_peak, 20 * math.log10(rendered.peak), 0.05, format .. ": the same peak as a render")
      eq(r.integrated ~= nil, true, format .. ": measured")
      ran = ran + 1
    end
  end
  if ran == 0 then return "skipped: test plugins not found" end
end)

test("mixdiag: the painted report draws meters, a spectrum and the findings, which can be clicked", function()
  load()
  fresh()
  paw.ui.focus("arrange")
  paw.keymap.feed("<Esc><Esc>")
  local offered = {}
  for _, entry in ipairs(paw.canvas.openable()) do
    offered[entry.name] = true
  end
  eq(offered.mixdiag_paint, true, "the window offers the painted report")
  eq(offered.mixdiag, nil, "instead of the terminal's")
  paw.canvas.open("mixdiag_paint")
  local function drawn()
    local ops = paw.canvas.paint("mixdiag_paint", 1000, 560, { fresh = true }).ops
    local texts = {}
    for _, op in ipairs(ops) do
      if op[1] == "t" then texts[#texts + 1] = op[4] end
    end
    return ops, table.concat(texts, "\n")
  end
  eq(select(2, drawn()):find("nothing measured yet", 1, true) ~= nil, true, "before a measurement")
  synth("Hot", 8, 4, { volume = 18, wave = 1 })
  paw.flush()
  paw.canvas.key("mixdiag_paint", "a")
  eq(mixdiag.job ~= nil, true, "a measures the song")
  settle()
  local ops, text = drawn()
  for _, word in ipairs({ "integrated", "true peak", "Spectrum", "Findings", "Hot" }) do
    eq(text:find(word, 1, true) ~= nil, true, "the report says " .. word)
  end
  local shape, outline, meters = 0, 0, 0
  for _, op in ipairs(ops) do
    if op[1] == "p" and op[5] ~= "" then shape = shape + 1 end
    if op[1] == "p" and op[3] == paw.canvas.palette.select and op[4] == 2 then outline = outline + 1 end
    if op[1] == "r" and op[6] == paw.canvas.palette.meter_clip then meters = meters + 1 end
  end
  eq(shape, 1, "the spectrum is one filled shape")
  eq(outline >= 1, true, "with its outline")
  eq(meters >= 1, true, "the hot part's meter is in the clipping colour")
  -- A click chooses a finding, and a click on the chosen one goes there.
  local wanted
  for i, item in ipairs(mixdiag.items()) do
    if item.finding.rule == "clip" then wanted = i end
  end
  local paint = paw.ui.views:get("mixdiag_paint")
  local function row_y() return paint.findings_top + paint.top + (wanted - 1 - paint.first) * 22 + 11 end
  paw.cursor.set_beat(0)
  paw.canvas.pointer("mixdiag_paint", { kind = "down", x = paint.right_x + 20, y = row_y(), button = "left" })
  eq(require("mixdiag.view").list_view.at, wanted, "a click chooses the finding")
  eq(paw.cursor.beat, 0, "without going there")
  paw.canvas.pointer("mixdiag_paint", { kind = "down", x = paint.right_x + 20, y = row_y(), button = "left" })
  near(paw.cursor.beat, 8, 0.01, "the second click goes there")
  paw.canvas.pointer("mixdiag_paint", { kind = "hover", x = paint.right_x + 20, y = row_y() })
  eq(select(2, drawn()):find("clips", 1, true) ~= nil, true, "resting on it shows it in full")
  paw.canvas.key("mixdiag_paint", "q")
  eq(paw.canvas.open_views.mixdiag_paint, nil, "q closes the window")
  mixdiag.clear()
end, { tier = "window" })

test(
  "mixdiag: <leader>mp opens the painted report in pixels where the terminal shows them, and the report in cells where it does not",
  function()
    load()
    fresh()
    local function closed()
      paw.keymap.feed("<Esc><Esc>")
      while paw.ui.float do
        paw.ui.close()
      end
      paw.ui.hide("mixdiag_paint")
      paw.ui.focus("arrange")
    end
    T.after(function()
      api.ui_caps_set({ graphics = false, cell = { w = 0, h = 0 } })
      paw.opt.graphics = true
      closed()
    end)
    for _, on in ipairs({ true, false }) do
      closed()
      api.ui_caps_set({ graphics = true, cell = { w = 10, h = 20 }, pixel_mouse = true, fg = "#cdd6f4" })
      paw.opt.graphics = on
      paw.keymap.feed("<leader>mp")
      eq(paw.ui.focused, "mixdiag_paint", "the key opens it, graphics " .. tostring(on))
      local lines = api.ui_snapshot(100, 30)
      local surface = (paw.ui.rects.surfaces or {})[1]
      if on then
        eq(surface and surface.name, "mixdiag_paint", "pixels: it keeps a surface")
      else
        eq(surface, nil, "cells: no surface")
        eq(table.concat(lines, "\n"):find("nothing measured yet", 1, true) ~= nil, true, "the report is drawn in cells")
      end
    end
  end
)
