--- Producers and derived takes: `paw.producers.define` checks a spec,
--- `paw.takes.derive` makes a derived take through a job of tier kernel in
--- the work steps of the turns, the kernel keeps its provenance and
--- refuses each edit of it, and its freshness is computed: fresh, stale
--- after an edit of its source, absent with no producer. Loaded by
--- tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local roll = paw.ui.views:get("pianoroll")

local runs = 0

--- Define the producer `test.sing` of tier kernel: each note of its input
--- an octave up, one work step for each note. `extra` adds to the spec.
local function define_sing(extra)
  local spec = {
    tier = "kernel",
    head = "script",
    ports = { { port = "words", type = "midi" }, { port = "voice", out = true, type = "midi" } },
    run = function(run)
      runs = runs + 1
      local out = {}
      for i, n in ipairs(run.input.notes) do
        out[i] = { start = n.start, length = n.length, pitch = n.pitch + 12, velocity = n.velocity }
        run:step()
      end
      return { notes = out }
    end,
  }
  for k, v in pairs(extra or {}) do
    spec[k] = v
  end
  paw.producers.define("test.sing", spec)
  T.after(function() paw.producers.remove("test.sing") end)
end

--- A part Words with the clip Lyrics (C4, D4), and a part Voice with the
--- clip melody (C3). The undo history starts here.
local function words_and_voice()
  T.start()
  local words = paw.add_part({ name = "Words" })
  local lyrics = words:add_clip({
    name = "Lyrics",
    start = 0,
    length = 4,
    notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 1, length = 1 } },
  })
  local voice = paw.add_part({ name = "Voice" })
  local melody =
    voice:add_clip({ name = "melody", start = 0, length = 4, notes = { { pitch = 48, start = 0, length = 4 } } })
  paw.flush()
  api.undo_checkpoint()
  return lyrics, melody
end

--- Derive the take s1 of `melody` from `lyrics` with `test.sing`, and wait
--- for its job.
local function derive(melody, lyrics)
  local job = paw.takes.derive(melody, "test.sing", { style = "soft" }, { from = lyrics.id, seed = 7, name = "s1" })
  T.settle()
  eq(job.done and job.error, nil, "the job ends with no error")
  return job
end

--- The pitches of a clip, as it plays them.
local function pitches(clip)
  local out = {}
  for i, n in ipairs(api.clip_notes(clip.id)) do
    out[i] = tostring(n.pitch)
  end
  return table.concat(out, " ")
end

test("paw.producers.define refuses a spec with a message that names the field", function()
  local run = function() return { notes = {} } end
  local cases = {
    { { tier = "soon" }, "`tier` is live, kernel or bake" },
    { { tier = "kernel" }, "`run` is the function" },
    { { tier = "bake" }, "`job` is the function" },
    { { tier = "kernel", run = run, version = 0 }, "`version` is a whole number from 1" },
    { { tier = "kernel", run = run, ports = { { type = "midi" } } }, "`ports%[1%]%.port` is the name of the port" },
    { { tier = "kernel", run = run, ports = { { port = "in" } } }, "`ports%[1%]%.type` is the kind of stream" },
    { { tier = "kernel", run = run, span = 3 }, "`span` is a function" },
    { { tier = "kernel", run = run, head = 3 }, "`head` is the name of a lane head" },
    { { tier = "kernel", run = run, controls = 3 }, "`controls` is a list" },
    { { tier = "kernel", run = run, controls = { { kind = "value" } } }, "`controls%[1%]%.key` is the name" },
    { { tier = "kernel", run = run, controls = { { key = "a", kind = "knob" } } }, "`controls%[1%]%.kind` is curve" },
    {
      { tier = "kernel", run = run, controls = { { key = "a", kind = "curve" } } },
      "`controls%[1%]%.move` is the type",
    },
    {
      { tier = "kernel", run = run, controls = { { key = "a", kind = "phonemes" } } },
      "`controls%[1%]%.split` is a function",
    },
    {
      { tier = "kernel", run = run, controls = { { key = "a", kind = "record" } } },
      "`controls%[1%]%.fields` is a table",
    },
    { { tier = "kernel", run = run, meta = 3 }, "`meta` is the key" },
  }
  for _, case in ipairs(cases) do
    T.fails(function() paw.producers.define("test.bad", case[1]) end, case[2], case[2])
    eq(paw.producers.get("test.bad"), nil, "nothing is defined for " .. case[2])
  end
  define_sing()
  local listed
  for _, kind in ipairs(paw.kinds.list("producer")) do
    listed = kind.name == "test.sing" and kind or listed
  end
  eq(listed and listed.version, 1, "the kernel keeps the producer, version 1")
end)

test(
  "a derived take plays and keeps its provenance, goes stale on an edit of its source, and u makes it fresh",
  function()
    local start_options = paw.option.snapshot()
    do
      define_sing()
      local lyrics, melody = words_and_voice()
      derive(melody, lyrics)
      eq(pitches(melody), "72 74", "the derived take plays")
      local made = paw.takes.provenance(melody)
      eq(
        { made.producer, made.version, made.seed, made.inputs, made.params.style },
        { "test.sing", 1, 7, { lyrics.id }, "soft" },
        "the producer, its version, the seed, the inputs and the params"
      )
      eq(made.source, api.clips_hash({ lyrics.id }), "the hash of the source when it was read")
      eq(paw.takes.freshness(melody), "fresh", "fresh")
      eq(paw.takes.freshness(melody, 1), nil, "the first take is a source take")
      paw.ui.focus("arrange")
      T.keys("u")
      eq(pitches(melody) .. " " .. paw.takes.count(melody), "48 1", "one u takes the derive away")
    end
    do
      paw.option.restore(start_options)
      define_sing()
      local lyrics, melody = words_and_voice()
      derive(melody, lyrics)
      paw.ui.focus("arrange")
      paw.roll_clips.open({ lyrics.id })
      T.settle()
      roll:set(60, 0)
      T.keys("+")
      eq(pitches(lyrics), "61 62", "+ moves the note of the source up")
      eq(paw.takes.freshness(melody), "stale", "stale")
      eq(paw.takes.stale(melody), true, "paw.takes.stale says so")
      T.keys("u")
      eq(paw.takes.freshness(melody), "fresh", "u makes it fresh again")
    end
  end
)

test("the kernel refuses an edit of a derived take through paw.api and says what to do instead", function()
  define_sing()
  local lyrics, melody = words_and_voice()
  derive(melody, lyrics)
  local refusal = "plays the derived take s1, which the producer test.sing made: a derived take is kept, not edited"
  T.fails(function() api.clip_set_notes(melody.id, { { pitch = 40, start = 0, length = 1 } }) end, refusal, "set notes")
  T.fails(function() api.clip_note_add(melody.id, { pitch = 40, start = 0, length = 1 }) end, "derive it again", "add")
  T.fails(function() api.clip_note_remove(melody.id, 1) end, ":lane%.render makes a source take", "remove")
  eq(pitches(melody), "72 74", "the take keeps its notes")
  api.clip_set(melody.id, { start = 2 })
  eq(api.clip_get(melody.id).start, 2, "a move is no edit of the take")
end)

test("a derived take without its producer keeps what it holds, and a stale one opened starts no job", function()
  local start_options = paw.option.snapshot()
  do
    define_sing()
    local lyrics, melody = words_and_voice()
    derive(melody, lyrics)
    paw.producers.remove("test.sing")
    eq(paw.takes.freshness(melody), "absent", "absent")
    eq(pitches(melody), "72 74", "it plays what it keeps")
    define_sing()
    eq(paw.takes.freshness(melody), "fresh", "fresh again when the producer is back")
  end
  do
    paw.option.restore(start_options)
    define_sing()
    local lyrics, melody = words_and_voice()
    derive(melody, lyrics)
    api.clip_set_notes(lyrics.id, { { pitch = 65, start = 0, length = 1 } })
    eq(paw.takes.freshness(melody), "stale", "stale before the save")
    local path = T.scratch .. "/stale-derived.paw"
    api.project_save(path)
    local before = runs
    T.fresh()
    api.project_load(path)
    paw.flush()
    T.settle()
    local clip
    for _, part in ipairs(paw.parts()) do
      for _, c in ipairs(part:clips()) do
        clip = c.name == "melody" and c or clip
      end
    end
    eq(runs - before, 0, "no producer ran")
    eq(#paw.producers.jobs(), 0, "no job waits")
    eq(paw.takes.freshness(clip.id), "stale", "the take is stale")
    eq(pitches(clip), "72 74", "and plays what it keeps")
  end
end)

test("the jobs of tier kernel share a budget of steps in each turn, and a step of no work counts one", function()
  local start_options = paw.option.snapshot()
  do
    local function steps(n)
      return function(run)
        for _ = 1, n do
          run:step()
        end
        return { notes = { { pitch = 50 + n % 40, start = 0, length = 1 } } }
      end
    end
    paw.producers.define("test.long", { tier = "kernel", run = steps(120) })
    paw.producers.define("test.short", { tier = "kernel", run = steps(30) })
    T.after(function()
      paw.producers.remove("test.long")
      paw.producers.remove("test.short")
    end)
    local _, melody = words_and_voice()
    local long = paw.takes.derive(melody, "test.long")
    local short = paw.takes.derive(melody, "test.short")
    local seen, ready = {}, {}
    for turn = 1, 4 do
      api.step()
      seen[turn] = string.format("%d:%s %d:%s", long.steps, tostring(long.done), short.steps, tostring(short.done))
      ready[turn] = api.pending().ready
    end
    eq(seen, { "50:false 0:false", "100:false 0:false", "120:true 30:false", "120:true 30:true" }, "the turns")
    eq((long.turns .. " " .. short.turns), "3 2", "the long job spread over three turns, and the short one waited")
    eq(ready, { true, true, true, false }, "each turn returned with the rest of the work for the next turn")
    eq(paw.takes.count(melody), 3, "each job made a take")
  end
  do
    paw.option.restore(start_options)
    paw.producers.define("test.idle", {
      tier = "kernel",
      run = function(run)
        for _ = 1, 60 do
          run:step(0)
        end
        return { notes = { { pitch = 50, start = 0, length = 1 } } }
      end,
    })
    T.after(function() paw.producers.remove("test.idle") end)
    local _, melody = words_and_voice()
    local job = paw.takes.derive(melody, "test.idle")
    local seen = {}
    for turn = 1, 2 do
      api.step()
      seen[turn] = string.format("%d:%s", job.steps, tostring(job.done))
    end
    eq(seen, { "50:false", "60:true" }, "the steps of each turn")
  end
end)
