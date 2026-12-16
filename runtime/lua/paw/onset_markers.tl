--- @internal
--- Warp markers at the hits of an audio clip (`:clip.warp onsets`). The
--- hits come from one measurement at sensitivity 1 (`paw.api.measure_onsets`),
--- which a job makes. It is kept for each clip, so a change of the
--- sensitivity only filters the kept onsets by their strength and makes no
--- new job. A hit that is strong enough has strength of at least
--- `10^(-3 * sensitivity)`, as the measurement says.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local messages = require("paw.messages")
local util = require("paw.util")
local timers = require("paw.timers")
local type types = require("paw.types")

--- How often a running job is asked for its result, in ms.
local POLL = 50

--- How close a bisection of the beat of a moment of the file goes, in beats.
local BEAT_EPS = 1e-7

local record Kept
  key: string
  found: types.OnsetMeasurement
end

local record Job
  handle: integer
  id: integer
  key: string
end

local record M
  --- The default sensitivity.
  DEFAULT: number
  describe: function(clip: types.Clip): string
  from_to: function(clip: types.Clip, file_at: function(types.Clip, number): number): number, number
  kept: function(clip: types.Clip, file_at: function(types.Clip, number): number): types.OnsetMeasurement
  measure: function(clip: types.Clip, file_at: function(types.Clip, number): number, done: function())
  place: function(
    clip: types.Clip, found: types.OnsetMeasurement, sensitivity: number, file_at: function(types.Clip, number): number
  ): integer
end

M.DEFAULT = 0.5

local kept: {integer: Kept} = {}
local jobs: {integer: Job} = {}

--- The stretch of the file that the clip plays, in seconds: where it starts
--- and where it ends.
function M.from_to(clip: types.Clip, file_at: function(types.Clip, number): number): number, number
  return clip.offset, file_at(clip, clip.length)
end

local function key_of(clip: types.Clip, from: number, to: number): string
  return string.format("%s|%.6f|%.6f", clip.file, from, to)
end

--- The measurement of the clip that was kept for the stretch of file that it
--- plays now, or nil.
function M.kept(clip: types.Clip, file_at: function(types.Clip, number): number): types.OnsetMeasurement
  local from, to = M.from_to(clip, file_at)
  local entry = kept[clip.id]
  if entry and entry.key == key_of(clip, from, to) then
    return entry.found
  end
  return nil
end

--- Measure the onsets of the clip in a job, and call `done` when the result is
--- kept. A message tells when the job fails. Only one job runs for each clip.
function M.measure(clip: types.Clip, file_at: function(types.Clip, number): number, done: function())
  if jobs[clip.id] then
    messages.notify(clip.name .. ": its hits are being measured already", "warn")
    return
  end
  local from, to = M.from_to(clip, file_at)
  local key = key_of(clip, from, to)
  local id = api.measure_onsets({clip = clip.id, from = from, to = to, sensitivity = 1})
  local job: Job = {id = id, key = key}
  jobs[clip.id] = job
  job.handle = timers.every(
    POLL,
    function()
      local status = api.measure_poll(id)
      if not status.done then
        return
      end
      timers.cancel(job.handle)
      jobs[clip.id] = nil
      if status.error then
        messages.notify(status.error, "warn")
        return
      end
      kept[clip.id] = {key = key, found = status.onsets}
      done()
    end
  )
end

--- The beat at which the clip plays the moment `seconds` of its file, found
--- by halving the clip's length. `file_at` grows with the beat.
local function beat_of(clip: types.Clip, seconds: number, file_at: function(types.Clip, number): number): number
  local low, high = 0.0, clip.length
  while high - low > BEAT_EPS do
    local middle = (low + high) / 2
    if file_at(clip, middle) < seconds then
      low = middle
    else
      high = middle
    end
  end
  return clip.start + high
end

--- Put a warp marker at each onset of `found` that is strong enough for
--- `sensitivity` (0 to 1) and plays in the clip. Gives how many markers were
--- added: an onset on a marker that is there adds none.
function M.place(
  clip: types.Clip, found: types.OnsetMeasurement, sensitivity: number, file_at: function(types.Clip, number): number
): integer
  local floor = 10 ^ (-3 * sensitivity)
  local first, last = M.from_to(clip, file_at)
  local before = #(api.clip_get(clip.id).warp or {})
  local beats: {number} = {}
  for _, onset in ipairs(found.onsets) do
    if onset.strength >= floor and onset.at >= first and onset.at <= last then
      beats[#beats + 1] = beat_of(clip, onset.at, file_at)
    end
  end
  for _, beat in ipairs(beats) do
    api.clip_warp_add(clip.id, beat)
  end
  local after = api.clip_get(clip.id)
  if #(after.warp or {}) > before then
    api.clip_set(clip.id, {meta = util.merge(after.meta or {}, {warp_onsets = sensitivity})})
  end
  return #(after.warp or {}) - before
end

--- The line of `K` about the warp markers of a clip: how many, and the
--- sensitivity of `:clip.warp onsets` when it placed them. Nil for none.
function M.describe(clip: types.Clip): string
  local count = #(clip.warp or {})
  if count == 0 then
    return nil
  end
  local sensitivity = clip.meta and clip.meta.warp_onsets
  local made = sensitivity is number and string.format(", from the hits at sensitivity %g", sensitivity) or ""
  return string.format("%d warp marker%s%s", count, count == 1 and "" or "s", made)
end

return M
