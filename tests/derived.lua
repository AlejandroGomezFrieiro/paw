local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local api = paw.api
local derived = require("paw.derived")

local broken = false

--- The sum of the pitches of a part's notes: an entry for each part.
local pitches = derived.node({
  name = "test.pitches",
  kind = "family",
  make = function(ctx, part)
    local sum = 0
    for _, c in ipairs(ctx:clips(part)) do
      if broken then error("the notes are not there") end
      for _, n in ipairs(api.clip_notes(c.id)) do
        sum = sum + n.pitch
      end
    end
    return sum
  end,
})

--- The sum over the parts: an entry that reads the entry of each part.
local total = derived.node({
  name = "test.total",
  kind = "join",
  make = function(ctx)
    local sum = 0
    for _, part in ipairs(ctx:parts()) do
      sum = sum + ctx:get(pitches, part)
    end
    return sum
  end,
})

--- The same sum, read from the project without the graph.
local function direct()
  local sum = 0
  for _, part in ipairs(api.part_list()) do
    for _, c in ipairs(api.clip_list(part)) do
      for _, n in ipairs(api.clip_notes(c.id)) do
        sum = sum + n.pitch
      end
    end
  end
  return sum
end

test("derived: an error deep in the job leaves no value half made: the next reading is right", function()
  fresh()
  T.after(function() broken = false end)
  local clips = {}
  for t = 1, 3 do
    local notes = {}
    for beat = 0, 7 do
      notes[#notes + 1] = { pitch = 48 + t * 4 + beat % 3, start = beat, length = 1, velocity = 90 }
    end
    clips[t] = paw.add_part({ name = "Part " .. t }):add_clip({ start = 0, length = 8, notes = notes })
  end
  paw.flush()
  eq(total:get(0, true), direct(), "the first reading")
  local notes = clips[2]:notes()
  notes[1].pitch = 70
  clips[2]:set_notes(notes)
  api.undo_checkpoint()
  paw.flush()
  total:get(0)
  broken = true
  T.fails(function()
    while not derived.run(0) do
    end
  end, "the notes are not there", "the job stops at the error")
  broken = false
  eq(total:get(0, true), direct(), "then the reading is the one of the notes")
end)

test("derived: the status component shows a job after one second of the clock of the kernel, and not before", function()
  fresh()
  T.after(derived.reset)
  local clip = paw.add_part({ name = "Slow" }):add_clip({
    start = 0,
    length = 4,
    notes = { { pitch = 60, start = 0, length = 1, velocity = 90 } },
  })
  total:get(0, true)
  clip:set_notes({ { pitch = 61, start = 0, length = 1, velocity = 90 } })
  paw.flush()
  total:get(0)
  paw.slices.stop("derived")
  eq(derived.busy(), true, "the job has work and no timer")
  local function text()
    local pieces = paw.status.components:get("derived").fn()
    return pieces and pieces[1][1]
  end
  T.advance(999)
  eq(text(), nil, "999 ms of the clock: no text")
  T.advance(1)
  eq(text(), "derived 66%", "1000 ms of the clock: the label and the share")
end)

local stepped_value = 0

--- An entry for each of 40 keys that reads a source that only the test marks.
local stepped = derived.node({
  name = "test.stepped",
  kind = "family",
  make = function(ctx, key)
    ctx:source("test.stepped")
    return stepped_value + key
  end,
})

test("derived: on the manual clock the job steps to its end and reads no wall time", function()
  fresh()
  T.after(function()
    for key = 1, 40 do
      stepped:unwant(key)
    end
    derived.reset()
    stepped_value = 0
  end)
  eq(api.clock(), "manual", "the suite runs on the manual clock")
  for key = 1, 40 do
    stepped:want(key)
  end
  T.advance_until(function() return not derived.busy() end, "the first values are made", 60000)
  local real_ms = api.real_ms
  local reads = 0
  api.real_ms = function()
    reads = reads + 1
    return real_ms()
  end
  T.after(function() api.real_ms = real_ms end)
  stepped_value = 100
  derived.source_changed("test.stepped")
  eq(derived.busy(), true, "the job has work")
  T.advance_until(function() return not derived.busy() end, "the derived work is made", 60000)
  eq(reads, 0, "no read of the wall clock")
  for key = 1, 40 do
    eq(stepped:get(key), 100 + key, "the value of key " .. key)
  end
end)
