-- Rendering: `paw.render`, the tags, and the render
-- that runs in the background with its progress and cancelling. The work is
-- in the kernel (crates/paw-core/src/session/render.rs).
--
-- `paw.render` is this module, and a call of it renders:
-- `paw.render(path, opts)` is `paw.render.render(path, opts)`.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local fs = require("paw.fs")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local options = require("paw.options")
local util = require("paw.util")
local type types = require("paw.types")
local producers = require("paw.producers")
local takes = require("paw.takes")
local lane_derive = require("paw.lane_derive")
local timers = require("paw.timers")
local registry = require("paw.registry")

--- A range that a render can take: where it starts and ends, in beats (no
--- end: the end of the last clip), or nil and why not.
local type Range = function(): number, number | string

--- The options of `paw.render` (see `M.render`): what the kernel takes
--- (`types.RenderOptions`), and what only Lua knows: `range`, `rate`,
--- `background`, `quiet`, `internal`, and `format` (false takes it out).
local record Options
  range: string
  start: number
  ["end"]: number
  tail: number
  sample_rate: integer
  rate: integer
  bits: integer
  channels: types.RenderChannels
  dither: boolean
  quality: string
  bitrate: integer | string
  tags: types.RenderTags
  marks: boolean
  normalize: number
  loudness: number
  gain: number
  parts: {integer}
  tap: types.RenderTap
  returns: types.RenderReturns
  master: boolean
  threads: integer
  freeze: integer
  block: integer
  through: {integer}
  sleep: boolean
  settle: number
  missing: types.RenderMissing
  ffmpeg: string
  background: boolean
  format: string | boolean
  quiet: boolean
  internal: boolean
end

--- The export that renders its files one by one (paw/export.tl): which
--- file of how many runs now. The status line shows it.
local record Batch
  index: integer
  total: integer
  --- What the status line says in place of the name of the file.
  label: string
  --- The file that the export renders now. The status line counts only
  --- while the render that runs is of this file: a freeze can render
  --- between two files of an export.
  file: string
end

--- A thing of the project that `paw.render` makes into source data, in
--- place of a file: a derived take of a clip (`{ clip = id }`, or
--- `{ clip = id, take = n }`), the first `stack` modifiers of the stack of
--- a clip (`{ clip = id, stack = n }`), the store wire that feeds a derived
--- lane (`{ lane = id }`), or the output of a producer node of a part
--- (`{ part = id, node = "p1" }`).
local record Source
  clip: integer
  take: integer
  stack: integer
  lane: integer
  part: integer
  node: string
end

--- What `paw.render` of a `Source` made: the clip and its new source take,
--- or the derived lane and the job that runs its store wire. A source take
--- keeps where it came from (`rendered` in `paw.api.clip_take`).
local record Made
  clip: integer
  take: integer
  lane: integer
  job: producers.Job
  message: string
end

--- The render that runs in the background, and how many wait after it.
local record Status
  path: string
  fraction: number
  seconds: number
  cancelling: boolean
  stage: types.RenderStage
  needs: types.RenderNeeds
  queued: integer
end

--- What a provider says of a part whose sound a render waits for: it is
--- still made (`working`), or it cannot be made (`failed`, with `why`).
local enum PendingState
  "working"
  "failed"
end

--- A part whose sound a provider still makes for a render: `what` names it
--- for the status line and the messages.
local record Pending
  part: integer
  what: string
  state: PendingState
  why: string
end

--- The time of a render, as a provider sees it: from `start` to `end` in
--- beats (no `end`: to the end of the song), the seconds that it plays on
--- after `end`, and the parts that it renders (no `parts`: all of them).
local record Span
  start: number
  ["end"]: number
  tail: number
  parts: {integer}
end

--- What waits for the providers: a render of a file, or a measurement of
--- the sound.
local enum Work
  "render"
  "measurement"
end

--- An extension that makes sound that a render needs, such as the singing
--- of a vocal part (`paw.render.provide`). `ensure(span)` starts the work
--- once, when the render gets ready. `pending(span)` is asked on each turn
--- while the render gets ready: it gives what is still made, and must
--- return at once. An empty list is ready. `limit()` gives the most
--- seconds that the list may stay the same before the render stops (600
--- when not given). Each look asks it again, so it can read an option.
--- `remedy` is what the user can do when the work stops moving, such as
--- `:utau.restart starts the singing engine again`: the messages of a
--- stalled wait name it. `stalled(span)` is asked once in a wait, when
--- the list stayed the same for a minute (or for its `limit`, when that is
--- shorter): it can start its work again, and gives the words of what it
--- did and true when it started the work again, or nil when it has
--- nothing to say.
local record Provider
  pending: function(span: Span): {Pending}
  ensure: function(span: Span)
  limit: function(): number
  remedy: string
  stalled: function(span: Span): string, boolean
end

--- The payload of `render.before`: the file, and the options as the kernel
--- takes them. A measure of the sound (`paw.api.measure`) writes no file:
--- it has no `path`, and `measure` is true.
local record Before
  path: string
  opts: types.RenderOptions
  measure: boolean
end

--- The progress of the providers of one render: the list of each
--- provider, and when it last changed, in milliseconds of `now`.
local record Watch
  keys: {string: string}
  since: {string: number}
  now: function(): number
  --- The providers that were asked what to do of a stall in this wait.
  told: {string: boolean}
end

--- A wait for the providers of one render on a timer
--- (`paw.render.when_ready`). `waiting` holds what they still make.
local record Wait
  span: Span
  skip: boolean
  work: Work
  broken: {string: string}
  watch: Watch
  waiting: {Pending}
  timer: integer
  ended: boolean
  done: function(message: string, needs?: {kernel.NeedFailed}, skipped?: {Pending})
  --- Stop the wait: `done` is not called.
  cancel: function(self: Wait)
end

local record M
  type Work = Work
  type Range = Range
  type Options = Options
  type Status = Status
  type Before = Before
  type Batch = Batch
  type Source = Source
  type Made = Made
  type Pending = Pending
  type Span = Span
  type Provider = Provider
  type Wait = Wait
  --- The providers of sound by name, with the extension that added each
  --- one (`M.provide`).
  providers: registry.Registry<Provider>
  --- Named ranges a render can take besides beats: each a function giving
  --- `start, end` in beats, or nil and why not. Extensions may add their own
  --- (`paw.render.ranges.chorus = function() return 32, 48 end`).
  ranges: {string: Range}
  --- The tags that `paw.render.tags` reads and sets, in order.
  tag_names: {string}
  --- The event `render.before`: a render will start. A handler must return
  --- at once: an extension that makes sound for a render waits for it as a
  --- provider (`paw.render.provide`), not in a handler.
  before: events.Event<Before>
  --- The event `render.finished`: what a render in the foreground wrote.
  finished: events.Event<types.RenderResult>
  --- The folder that renders go to when no place is named (defined below).
  renders_dir: function(): string
  --- The export that runs, while it runs (paw/export.tl sets it).
  batch: Batch
  --- The parts of this project, by id, that sounded different in two
  --- renders of the same time with no edit between them, and the devices
  --- that each had then: the kind of each device, by its id. One of them
  --- plays at random, was not ready, or read a file that changed.
  unrepeated: {integer: {integer: string}}
  --- `paw.render(path, opts)` is `paw.render.render(path, opts)`, and
  --- `paw.render(source)` is `paw.render.source(source)` (its result is the
  --- second value).
  metamethod __call: function(self: M, what: string | Source, opts?: Options): types.RenderResult, Made
end

M.providers = registry.new("render_providers", "providers of sound for renders")
M.unrepeated = {}

events.on(kernel.project_loaded, function() M.unrepeated = {} end)

--- Keep the parts of `info` that did not repeat in `M.unrepeated`.
local function keep_unrepeated(info: types.RenderResult)
  for _, id in ipairs(info.unrepeated or {}) do
    local kinds: {integer: string} = {}
    for _, device in ipairs(api.part_get(id).devices or {}) do
      kinds[device] = api.device_get(device).kind
    end
    M.unrepeated[id] = kinds
  end
end

--- Whether the device `device`, of the kind `kind`, was on part `part` when
--- the part sounded different in two renders of the same time
--- (`paw.render.unrepeated`). A device put on the part later was not.
function M.sounded_different(part: integer, device: integer, kind: string): boolean
  local kinds = M.unrepeated[part]
  return kinds ~= nil and kinds[device] == kind
end

--- Add the provider `name` of sound that a render needs, or take it away
--- with nil. Each render first asks the providers what they still make in
--- its time, and plays only when none makes anything. A render in the
--- background waits for them while the keys work: the status line says
--- `getting ready`. A provider that says `failed`, or whose list stays the
--- same for longer than its `limit`, stops the render before it plays, and
--- the message names the part. With `missing=skip`, the render plays
--- without what failed, and a warning names it.
---   paw.render.provide("voices", {
---     pending = function(span) return { { part = 4, what = "Lead: 3 phrases", state = "working" } } end,
---     ensure = function(span) start_singing() end,
---   })
function M.provide(name: string, provider: Provider)
  if provider then
    M.providers:put(name, provider)
  else
    M.providers:remove(name)
  end
end

--- The span of a render with the options `opts`, as the providers see it.
local function span_of(opts: types.RenderOptions): Span
  return {start = opts.start or 0, ["end"] = opts["end"], tail = opts.tail or 1, parts = opts.parts}
end

--- The names of the providers, in order.
local function provider_names(): {string}
  local names: {string} = {}
  for name in pairs(M.providers:entries()) do
    names[#names + 1] = name
  end
  table.sort(names)
  return names
end

--- Ask each provider to start the work of `span`. A provider whose
--- `ensure` fails says why in its next answer.
local function ensure_all(span: Span): {string: string}
  local broken: {string: string} = {}
  for _, name in ipairs(provider_names()) do
    local p = M.providers:get(name)
    if p.ensure then
      local ok, err = pcall(p.ensure, span) as (boolean, string)
      if not ok then
        broken[name] = tostring(err)
      end
    end
  end
  return broken
end

--- What each provider still makes for `span`, by provider: a provider that
--- fails to answer fails its own need.
local function ask_all(span: Span, broken: {string: string}): {string: {Pending}}
  local out: {string: {Pending}} = {}
  for _, name in ipairs(provider_names()) do
    local why = broken[name]
    local list: {Pending}
    if why then
      list = {{what = name, state = "failed", why = why}}
    else
      local ok, got = pcall(M.providers:get(name).pending, span)
      list = ok and (got as {Pending} or {}) or {{what = name, state = "failed", why = tostring(got)}}
    end
    if #list > 0 then
      out[name] = list
    end
  end
  return out
end

--- A list of what a provider makes, as one text: it changes when the list
--- changes.
local function key_of(list: {Pending}): string
  local parts: {string} = {}
  for i, p in ipairs(list) do
    parts[i] = tostring(p.part) .. "\0" .. tostring(p.what) .. "\0" .. tostring(p.state)
  end
  return table.concat(parts, "\1")
end

--- The most milliseconds that the list of a provider stays the same
--- before the wait tells of a stall, when the limit is longer.
local STALL = 60000

--- Tell of the stall of provider `name`, once in a wait: what its
--- `stalled` did, or else its remedy. A provider that started its work
--- again gets its whole limit again.
local function tell_stall(name: string, provider: Provider, list: {Pending}, span: Span, watch: Watch, seconds: integer)
  watch.told[name] = true
  local did: string
  local again = false
  if provider.stalled then
    local ok, got, started = pcall(provider.stalled, span) as (boolean, string, boolean)
    did, again = ok and got or nil, ok and started or false
  end
  if did then
    if again then
      watch.since[name] = watch.now()
    end
    paw.notify(did, "warn")
  elseif provider.remedy then
    paw.notify(string.format("%s makes no progress for %d s: %s", list[1].what, seconds, provider.remedy), "warn")
  end
end

--- Each pending item that failed: the ones a provider says failed, and
--- every item of a provider whose list stayed the same longer than its
--- limit. A list that stays the same for a minute tells of a stall once.
local function failures(all: {string: {Pending}}, watch: Watch, span: Span): {Pending}
  local out: {Pending} = {}
  local now = watch.now()
  for _, name in ipairs(provider_names()) do
    local list = all[name]
    if list then
      local key = key_of(list)
      if watch.keys[name] ~= key then
        watch.keys[name], watch.since[name] = key, now
      end
      local provider = M.providers:get(name)
      local limit = (provider and provider.limit and provider.limit() or 600) * 1000
      local still = now - watch.since[name]
      if provider and not watch.told[name] and still >= math.min(STALL, limit) then
        tell_stall(name, provider, list, span, watch, math.floor(still / 1000))
        still = now - watch.since[name]
      end
      local remedy = provider and provider.remedy and (": " .. provider.remedy) or ""
      for _, p in ipairs(list) do
        if p.state == "failed" then
          out[#out + 1] = p
        elseif still > limit then
          out[#out + 1] = {
            part = p.part,
            what = p.what,
            state = "failed",
            why = string.format("no progress for %d s%s", math.floor(limit / 1000), remedy),
          }
        end
      end
    end
  end
  return out
end

--- The message of the `work` that its providers stopped, and the needs that
--- failed as `render.failed` names them. A measurement takes no
--- `missing=skip`, so its message does not offer it.
local function refusal(failed: {Pending}, work: Work): string, {kernel.NeedFailed}
  local first = failed[1]
  local more = #failed > 1 and string.format(", and %d more", #failed - 1) or ""
  local needs: {kernel.NeedFailed} = {}
  for i, p in ipairs(failed) do
    needs[i] = {what = p.what, why = p.why or "it failed", part = p.part}
  end
  local skip = work == "render" and ": missing=skip renders without " .. (#failed > 1 and "them" or "it") or ""
  local words = string.format(
    "%s not started: %s is not ready (%s)%s%s", work, first.what, first.why or "it failed", more, skip
  )
  return words, needs
end

--- Every item that the providers still make, in the order of the providers.
local function flat(all: {string: {Pending}}): {Pending}
  local out: {Pending} = {}
  for _, name in ipairs(provider_names()) do
    for _, p in ipairs(all[name] or {}) do
      out[#out + 1] = p
    end
  end
  return out
end

local function name_of(path: string): string
  return tostring(path):match("([^/]+)$") or tostring(path)
end

--- A warning for each failed item of `left`, whose sound the render of
--- `path` plays without with `missing=skip`. No `path`: no file.
local function warn_left_out(left: {Pending}, path?: string)
  local file = path and name_of(path) .. ": " or ""
  for _, p in ipairs(left) do
    local why = p.why or "it failed"
    paw.notify(string.format("%s%s is not ready (%s): the render plays without that sound", file, p.what, why), "warn")
  end
end

--- One look at the providers: nil while they still make something, else
--- "ready" or "refused". With `skip`, the items that failed are left out:
--- the render is ready when only they are left.
local function look(span: Span, broken: {string: string}, watch: Watch, skip: boolean): string, {Pending}, {Pending}
  local all = ask_all(span, broken)
  local items = flat(all)
  if #items == 0 then
    return "ready", items, {}
  end
  local failed = failures(all, watch, span)
  if skip and #failed == #items then
    return "ready", items, failed
  end
  if #failed > 0 and not skip then
    return "refused", items, failed
  end
  return nil, items, failed
end

--- Wait on this thread until the providers have the sound of a render
--- with the options `opts`, for a render in the foreground and a
--- measurement that waits. The time passes by the schedule clock, and
--- no timer and no key runs while it waits: the render plays the project
--- of the command that asked for it, and the undo step of the command
--- stays one step. An error says what is not ready.
--- `paw.render.when_ready` waits on a timer. `work` is what waits, for the
--- words of the error: a render when not given. `path` is the file of the
--- render, which a warning names.
function M.ready(opts: types.RenderOptions, work?: Work, path?: string)
  if #provider_names() == 0 then
    return
  end
  local span = span_of(opts)
  local broken = ensure_all(span)
  local watch: Watch = {keys = {}, since = {}, now = api.now, told = {}}
  while true do
    local state, _, failed = look(span, broken, watch, opts.missing == "skip")
    if state == "ready" then
      warn_left_out(failed, path)
      return
    elseif state == "refused" then
      error((refusal(failed, work or "render")), 0)
    end
    api.wait(10, false)
  end
end

--- Stop the wait `self`: `done` is not called.
local function cancel_wait(self: Wait)
  self.ended = true
  if self.timer then
    timers.cancel(self.timer)
  end
end

--- Look at the providers of `w`, and end the wait when they are ready or
--- one of them failed.
local function look_at(w: Wait)
  local state, items, failed = look(w.span, w.broken, w.watch, w.skip)
  w.waiting = items
  if not state then
    api.ui_redraw()
    return
  end
  w:cancel()
  if state == "ready" then
    w.done(nil, nil, failed)
  else
    w.done(refusal(failed, w.work))
  end
end

--- Wait on a timer until the providers have the sound of a render with
--- the options `opts`, while the keys work. Then `done(nil, nil, skipped)`
--- runs, with what `missing=skip` plays without, or `done(message, needs)`
--- when a provider failed: `needs` names each part as the event
--- `render.failed` does. With no provider, `done` runs at once. Gives the
--- wait: `wait:cancel()` stops it.
function M.when_ready(
  opts: types.RenderOptions,
  done: function(message: string, needs?: {kernel.NeedFailed}, skipped?: {Pending}),
  work?: Work
): Wait
  local span = span_of(opts)
  local w: Wait = {
    span = span,
    skip = opts.missing == "skip",
    work = work or "render",
    broken = ensure_all(span),
    watch = {keys = {}, since = {}, now = api.now, told = {}},
    waiting = {},
    done = done,
    cancel = cancel_wait,
  }
  look_at(w)
  if not w.ended then
    w.timer = timers.every(100, function() look_at(w) end)
  end
  return w
end

M.before = events.event("render.before")
M.finished = events.event("render.finished")

M.ranges = {
  song = function(): number, number | string return 0, nil end,
  loop = function(): number, number | string
    local t = api.transport_get()
    if not (t.loop_end > t.loop_start) then
      return nil, "there is no loop"
    end
    return t.loop_start, t.loop_end
  end,
  selection = function(): number, number | string
    local sel = paw.selection.extent()
    if not (sel and sel.c0 and sel.c1 and sel.c1 > sel.c0) then
      return nil, "nothing is selected: select a stretch of time first"
    end
    return sel.c0, sel.c1
  end,
}

--- The options as the kernel takes them: `range` turned into `start` and
--- `end`, and what only Lua knows taken out.
local function kernel_opts(opts: Options): types.RenderOptions
  local out = util.shallow_copy(opts or {})
  local range = out.range
  out.range, out.background, out.format, out.quiet, out.internal = nil, nil, nil, nil, nil
  if out.rate then
    out.sample_rate, out.rate = out.rate, nil
  end
  local rate = out.sample_rate
  if rate ~= nil and not (type(rate) == "number" and rate % 1 == 0 and rate >= 8000 and rate <= 384000) then
    error("a sample rate is a whole number of Hz from 8000 to 384000, not " .. tostring(rate), 0)
  end
  out.ffmpeg = out.ffmpeg or options.opt.ffmpeg
  out.bitrate = tonumber(out.bitrate) as integer
  if out.tags and next(out.tags as {string: string}) == nil then
    out.tags = nil
  end
  if range and range ~= "song" then
    local resolve = M.ranges[range]
    if not resolve then
      local names: {string} = {}
      for name in pairs(M.ranges) do
        names[#names + 1] = name
      end
      table.sort(names)
      error(
        string.format(
          "no range `%s`: use %s, or start= and end= in beats", tostring(range), table.concat(names, ", ")
        ),
        0
      )
    end
    local start, finish = resolve()
    if not start then
      error(finish as string, 0)
    end
    out.start, out["end"] = start, finish as number
  end
  return out as types.RenderOptions
end

local function check(path: string)
  local why = api.render_check(path, options.opt.ffmpeg)
  if why then
    error(why, 0)
  end
end

--- A render waiting for the one running.
local record Queued
  path: string
  opts: types.RenderOptions
end

-- Renders waiting for the one running: one render runs at a time.
local queue: {Queued} = {}
-- The files of renders in the background that say nothing when they end:
-- the export that started them says what they came to.
local quiet: {string: boolean} = {}
-- The files of the renders in the background that the user asked for, and
-- not paw for itself (`internal`).
local asked: {string: boolean} = {}
--- The tap of each of the renders in the background, by its file.
local taps: {string: types.RenderTap} = {}
local provider_skips: {string: {Pending}} = {}

--- What the providers could not make for the quiet render of `path`,
--- which played without it (`missing=skip`): the export that started the
--- render names it. Gives it once.
function M.skipped_by_providers(path: string): {Pending}
  local list = provider_skips[path] or {}
  provider_skips[path] = nil
  return list
end

--- A render in the background that waits for its providers before the
--- kernel starts it.
local record Getting
  path: string
  started: number
  wait: Wait
end

-- The render that waits for its providers, while it waits.
local getting: Getting = nil

--- Whether a render runs or gets ready.
local function busy(): boolean
  return getting ~= nil or api.render_status() ~= nil
end

--- Stop the wait for the providers, if it runs.
local function stop_getting()
  if getting then
    getting.wait:cancel()
    getting = nil
  end
end

local function start(path: string, opts: types.RenderOptions)
  events.emit(M.before, {path = path, opts = opts})
  if #provider_names() == 0 then
    api.render_start(path, opts)
    paw.ui.poke()
    return
  end
  local g: Getting = {path = path, started = api.now()}
  getting = g
  g.wait = M.when_ready(
    opts,
    function(message: string, needs: {kernel.NeedFailed}, skipped: {Pending})
      if getting == g then
        getting = nil
      end
      if message then
        events.emit(kernel.render_failed, {path = path, error = message, needs = needs})
        return
      end
      if skipped and #skipped > 0 then
        if quiet[path] then
          provider_skips[path] = skipped
        else
          warn_left_out(skipped, path)
        end
      end
      local ok, err = pcall(api.render_start, path, opts) as (boolean, string)
      if not ok then
        events.emit(kernel.render_failed, {path = path, error = tostring(err)})
      end
    end
  )
  paw.ui.poke()
end

--- Render the project to a file: WAV or FLAC, or MP3, Ogg Vorbis or Opus
--- when ffmpeg is installed (`paw.opt.ffmpeg` says where it is, if not on
--- the PATH), by the file's extension. A lossy file is rendered to a
--- temporary WAV, which ffmpeg then encodes.
--- `opts` (all optional):
---   range       "song" (the default), "loop", "selection", or a name in `paw.render.ranges`
---   start, end  beats, instead of a range (`end` defaults to the end of the last clip)
---   tail        seconds after the end, for reverbs and delays to ring out (1)
---   sample_rate (or rate) Hz; the engine's by default
---   bits        16, 24 or 32 (float; WAV only); 24 by default
---   channels    "stereo" (the default), "mono" (one channel: (left + right) / 2) or
---               "auto" (one channel when the two sides are equal to the bit, else two)
---   dither      true to add dither when writing 16 or 24 bits
---   quality     for MP3, Ogg Vorbis and Opus: "low", "medium", "high" (the
---               default) or "best"; `bitrate` (kbit/s) instead of it for a number
---   tags        { title, artist, album, track, year, genre, comment, cover } written into
---               the file, over the project's own (`paw.render.tags`); `cover` is a PNG or
---               JPEG file (a WAV holds no cover); the title of a lossy file is the project's name by default
---   marks       true to write the marks of the song into the file: a cue point for each
---               mark and region in a WAV, and in a FLAC, MP3, Ogg or Opus file a chapter
---               for each mark of the kind `chapter`; false for none. By default a WAV
---               has no cue points and the other formats have their chapters
---   normalize   bring the loudest sample to this level in dB, such as -1
---   loudness    bring the integrated loudness to this level in LUFS, such as -14;
---               with `normalize` too, the peak level is a ceiling
---   gain        raise or lower the whole file by this many dB, such as -3.5; not with
---               `normalize` or `loudness` (an export of stems gives each stem the gain of the mix)
---   parts      { id, ... }: only these, with what they pass through (a stem)
---   tap         where in the sound of the parts the render listens:
---               "pre"     their clips and devices, without the fader, pan or mute
---               "post"    with the fader, pan and mute, without the groups, sends or master
---               "groups"  as when they are soloed, through their groups and the
---                         returns of their sends, without the master
---               "master"  through the master as well (the default)
---               "pre" and "post" need `parts`. The files of "groups" and
---               "master" add up to the mix.
---   returns     with `parts` and the tap "groups" or "master", what the file does with
---               the returns that sends reach (a return is a part that a send reaches,
---               with no clips in it or in a part that plays into it):
---               "in"      the returns play in the file of each part that sends to them
---                         (the default)
---               "own"     `parts` that is one return gives the return alone, as the parts
---                         that send to it play into it; other parts play without the
---                         returns. The files still add up to the mix
---   master      false is the same as tap = "groups"
---   freeze      a part id: that part alone, before its fader, as a freeze renders it
---   block       a clip id of a block of a subproject: what the block plays into its row,
---               and nothing else, as a freeze of the block renders it
---   through     with `block` inside a subproject: the blocks that place it in the song,
---               outer first (`paw.api.block_path`); its first ones when left out
---   threads     threads to render on
---   missing     what the render does when a plugin does not load or a sound file is
---               not ready: "stop" (the default) renders nothing and names what is
---               missing, "skip" renders without it and names it in `left_out`
---   background  true to return at once and render on a thread of its own:
---               `render.progress` ({ path, fraction, seconds }) follows now
---               and then, and `render.done` (what is returned below),
---               `render.failed` ({ path, error }) or `render.cancelled` at the end;
---               a render in the foreground emits `render.finished` with what it returns
---   quiet       with `background`: no message when it ends, for a caller that
---               says itself what it rendered
---   internal    with `background`: a render that paw makes for itself, and that you did
---               not ask for: `Esc` does not ask about it and does not stop it
--- When it is done, it returns `types.RenderResult`. The result has the path,
--- the frames, the seconds, the peak, the gain and the loudness. It also has
--- the format, the bits (nil for a lossy format) and the channels.
---
--- Before the render plays, paw makes its own copy of each plugin and
--- gets each sound file ready, apart from your work; the render plays
--- only when each is ready. paw emits `render.before` first. paw refuses a
--- file that it cannot write before it renders. When a render fails or
--- stops, no file has the name that you gave.
function M.render(path: string, opts?: Options): types.RenderResult
  path = util.expand_path(path)
  check(path)
  -- The renders folder is made when the first render goes into it.
  local dir = M.renders_dir()
  if dir and path:match("^(.*)/[^/]+$") == dir then
    local made, why = fs.ensure_dir(dir)
    if not made then
      error(why, 0)
    end
  end
  local background = opts and opts.background
  local kopts = kernel_opts(opts)
  if background then
    quiet[path] = opts.quiet or nil
    asked[path] = not opts.internal or nil
    taps[path] = kopts.tap
    if busy() then
      queue[#queue + 1] = {path = path, opts = kopts}
    else
      start(path, kopts)
    end
    return nil
  end
  events.emit(M.before, {path = path, opts = kopts})
  M.ready(kopts, "render", path)
  local info = api.render(path, kopts)
  keep_unrepeated(info)
  for _, why in ipairs(info.left_out or {}) do
    paw.notify(name_of(path) .. ": " .. why, "warn")
  end
  -- As `render.done` says of a render in the background.
  local finished = util.shallow_copy(info)
  finished.path = info.path or path
  events.emit(M.finished, finished)
  return info
end

--- Make a source take of the derived take `index` of clip `id` (the take
--- that plays when nil). The take plays and can be edited.
local function source_take(id: integer, index?: integer): Made
  local now = takes.of(id)
  if index and now and index ~= now.active then
    local entry = now.list[index]
    if not entry then
      error(string.format("the clip has %d takes", #now.list), 0)
    end
    if not entry.provenance then
      error(string.format("take %d of the clip is a source take: only a derived take is rendered", index), 0)
    end
    takes.select(id, index)
  end
  local take = lane_derive.render_clip(id)
  return {clip = id, take = take, message = string.format("rendered the derived take into the source take %d", take)}
end

--- Make a source take of the first `count` modifiers of the stack of clip
--- `id`: a new take with them applied, which keeps the clip and the count
--- that it came from.
local function stack_take(id: integer, count: integer): Made
  local c = api.clip_get(id)
  if not (math.type(count) == "integer" and count >= 1 and count <= #(c.modifiers or {})) then
    error(string.format("the clip has %d modifiers: `stack` is a count from 1 to it", #(c.modifiers or {})), 0)
  end
  local hash = api.clips_hash({id})
  local before = takes.of(c)
  api.clip_take_new(
    id, before and before.list[before.active].name or c.name, string.format("%s stack %d", c.name, count)
  )
  local rendered = api.clip_render(id, count)
  local now = takes.of(id)
  local list: {types.TakeData} = {}
  for i, entry in ipairs(now.list) do
    list[i] = {name = entry.name, provenance = entry.provenance, rendered = entry.rendered, from = i}
  end
  list[now.active].rendered = {
    producer = "modifiers",
    version = 1,
    params = {count = count},
    inputs = {id},
    source = hash,
  }
  api.clip_takes_set(id, {active = now.active, list = list})
  return {
    clip = id,
    take = now.active,
    message = string.format("rendered %d modifiers into the source take %d", rendered.modifiers, now.active),
  }
end

--- Run the store wire of the derived lane `lane`, then make a source take
--- of each derived take that it made.
local function lane_takes(lane: integer): Made
  local part = lane_derive.part_of(lane)
  if not part then
    error(string.format("no clip lane %s", tostring(lane)), 0)
  end
  local wire = lane_derive.wire(part, lane)
  if not wire then
    error(
      string.format(
        "the lane %s has no store wire: `paw.render({ clip = id })` renders a derived take",
        lane_derive.name(part, lane)
      ),
      0
    )
  end
  local spec = producers.get(wire.producer)
  if spec and spec.tier == "live" then
    error(string.format("the producer %s is live: paw renders only a producer of tier kernel yet", wire.producer), 0)
  end
  local job, n = lane_derive.derive(part, lane, function() lane_derive.render_lane(part, lane) end)
  return {lane = lane, job = job, message = string.format("rendering %s: %d clips", lane_derive.name(part, lane), n)}
end

--- Make source data of a thing of the project, in place of a file, and
--- keep where it came from (`rendered` in `paw.api.clip_take`).
--- `paw.render(what)` with a table is the same. `what` is one of these:
---
---   { clip = id }               the derived take that the clip plays
---   { clip = id, take = n }     take n of the clip, a derived take
---   { clip = id, stack = n }    the first n modifiers of the stack of the clip
---   { lane = id }               the store wire that feeds a derived lane
---   { part = id, node = "p1" }  a producer node, into a new lane
---
--- A derived take and a stack become a source take of the clip now, as one
--- undo step. A lane and a node run their producer in a job, and give each
--- clip that it makes a source take when the job ends, as one undo step.
--- A producer of tier live is refused. Gives `{ clip, take }` or
--- `{ lane, job }`, and `message`.
function M.source(what: Source): Made
  if what.clip and what.stack then
    return stack_take(what.clip, what.stack)
  elseif what.clip then
    return source_take(what.clip, what.take)
  elseif what.lane then
    return lane_takes(what.lane)
  elseif what.part and what.node then
    local node = tostring(what.node):gsub("^#", "")
    local lane = lane_derive.store_into(what.part, node, node .. " render")
    return lane_takes(lane)
  end
  error(
    "paw.render takes a path, or { clip = id }, { clip = id, stack = n }, { lane = id } or { part = id, node = \"p1\" }",
    0
  )
end

M.tag_names = {"title", "artist", "album", "track", "year", "genre", "comment", "cover"}

--- What the project's rendered files are tagged with (`project.meta.tags`):
--- `paw.render.tags()` gives `{ title, artist, album, track, year, genre, comment, cover }`
--- as far as set; `paw.render.tags({ artist = "Me" })` sets those fields and keeps the others,
--- an empty string takes one out. A relative `cover` is from the project's directory.
function M.tags(set?: types.RenderTags): types.RenderTags
  local meta = api.project_get().meta
  local tags = (meta.tags or {}) as {string: string}
  local given = set as {string: string | number}
  local changed = false
  for _, key in ipairs(M.tag_names) do
    local value = given and given[key]
    if value ~= nil then
      local text = tostring(value) ~= "" and tostring(value) or nil
      changed = changed or tags[key] ~= text
      tags[key] = text
    end
  end
  -- The project is only touched when a tag is different.
  if changed then
    meta.tags = next(tags) ~= nil and tags or nil
    api.project_set({meta = meta})
  end
  return tags as types.RenderTags
end

--- The render in the background: `{ path, fraction, seconds, cancelling,
--- stage, queued }`, or nil. `stage` is "rendering", or "encoding" when
--- ffmpeg makes a lossy file from the render. Then `fraction` tells how
--- far the encoding is.
function M.status(): Status
  if getting then
    local waiting: {types.RenderNeed} = {}
    for i, p in ipairs(getting.wait.waiting) do
      waiting[i] = {what = p.what, part = p.part, kind = "sound"}
    end
    return {
      path = getting.path,
      fraction = 0,
      seconds = (api.now() - getting.started) / 1000,
      cancelling = false,
      stage = "preparing",
      needs = {met = 0, total = #waiting, waiting = waiting},
      queued = #queue,
    }
  end
  local s = api.render_status() as Status
  if s then
    s.queued = #queue
  end
  return s
end

--- The renders in the background that you asked for, by their files: the
--- one that runs, then those that wait. A render that stops, a render that
--- is `internal`, and the sound of a freeze or a glue are not in it.
function M.asked_for(): {string}
  local out: {string} = {}
  local running = M.status()
  if running and asked[running.path] and not running.cancelling then
    out[1] = running.path
  end
  for _, waiting in ipairs(queue) do
    if asked[waiting.path] then
      out[#out + 1] = waiting.path
    end
  end
  return out
end

--- Take the renders that `drops` names off the queue, and say
--- `render.cancelled` of each.
local function drop_waiting(drops: function(path: string): boolean)
  local kept, dropped: {Queued}, {Queued} = {}, {}
  for _, waiting in ipairs(queue) do
    local list = drops(waiting.path) and dropped or kept
    list[#list + 1] = waiting
  end
  queue = kept
  for _, waiting in ipairs(dropped) do
    events.emit(kernel.render_cancelled, {path = waiting.path})
  end
end

local function stop_running(): boolean
  if getting then
    local path = getting.path
    stop_getting()
    events.emit(kernel.render_cancelled, {path = path})
    return true
  end
  return api.render_cancel()
end

--- Stop the render in the background, and the renders that wait after it.
--- paw does not write its file. Returns true if a render ran.
function M.cancel(): boolean
  drop_waiting(function(): boolean return true end)
  return stop_running()
end

--- Stop the renders of `asked_for`. The other renders go on. Returns true
--- if the render that runs is one of them.
function M.cancel_asked_for(): boolean
  local running = M.status()
  local stops = running ~= nil and asked[running.path] ~= nil
  drop_waiting(function(path: string): boolean return asked[path] end)
  return stops and stop_running()
end

local function next_in_queue()
  local nxt = table.remove(queue, 1)
  if nxt then
    local ok, err = pcall(start, nxt.path, nxt.opts) as (boolean, string)
    if not ok then
      paw.notify("could not render " .. nxt.path .. ": " .. tostring(err), "error")
      return next_in_queue()
    end
  end
end

--- What can be lowered in a file of each tap. Before the fader there is none.
local LOWER: {string: string} = {post = "fader", groups = "fader", master = "master"}

--- What to do about a file of the render `info` whose peak is over full
--- scale, in parentheses: a program that plays the file clips it. Empty
--- for a file under full scale, and for a file of 32-bit float, which
--- keeps such peaks. The advice names only a level that is in the file,
--- which `tap` gives ("master" when nil). `subject` says what clips in place
--- of "clips".
function M.clip_words(info: types.RenderResult, tap?: types.RenderTap, subject?: string): string
  if (info.peak or 0) <= 1 or info.bits == 32 then
    return ""
  end
  local lower = LOWER[tap as string or "master"]
  local advice: string
  if info.format == "WAV" then
    advice = "bits=32 keeps the peaks, or " .. (lower and "lower the " .. lower or "normalize=-1 lowers them")
  else
    advice = "normalize=-1" .. (lower and " or a lower " .. lower or "") .. " stops it"
  end
  return " (" .. (subject or "clips") .. ": " .. advice .. ")"
end

--- Say what a render came to. The peak has its sign (`+6.2 dB` is over
--- full scale) and a peak that the file clips is a warning.
local function notify_rendered(path: string, info: types.RenderResult, more: string, tap: types.RenderTap)
  local peak = 20 * math.log10(math.max(info.peak, 1e-6))
  local clips = M.clip_words(info, tap)
  paw.notify(
    string.format("rendered %s: %.1f s, peak %+.1f dB%s%s", name_of(path), info.seconds, peak, more, clips),
    clips ~= "" and "warn" or "info"
  )
end

events.on(kernel.render_progress, function() api.ui_redraw() end)
events.on(
  kernel.render_done,
  function(info: types.RenderResult)
    keep_unrepeated(info)
    local told = not quiet[info.path]
    if told then
      local lufs = info.loudness and string.format(", %.1f LUFS", info.loudness) or ""
      notify_rendered(info.path, info, lufs, taps[info.path])
    end
    quiet[info.path] = nil
    for _, why in ipairs(told and info.left_out or {}) do
      paw.notify(name_of(info.path) .. ": " .. why, "warn")
    end
  end
)
--- Start the render that waits, when no render runs. The kernel says
--- `render.free` at the end of each work of its render, a freeze or a
--- glue of clips too, also one that stopped. A render that failed before
--- the kernel started it says only `render.failed`.
local function start_waiting()
  if not busy() then
    next_in_queue()
  end
end
events.on(
  kernel.render_failed,
  function(e: kernel.RenderEnd)
    if not quiet[e.path] then
      paw.notify("render of " .. name_of(e.path) .. " failed: " .. tostring(e.error), "error")
    end
    quiet[e.path] = nil
    start_waiting()
  end
)
events.on(kernel.render_free, start_waiting)
events.on(
  kernel.render_cancelled,
  function(e: kernel.RenderEnd)
    if not quiet[e.path] then
      paw.notify("render of " .. name_of(e.path) .. " cancelled; no file written")
    end
    quiet[e.path] = nil
    start_waiting()
  end
)

--- The folder that renders go to when no place is named: `renders/` in
--- the project's folder, apart from the files of the project; the folder
--- of a project kept in one file; nil before the first save.
function M.renders_dir(): string
  local p = api.project_get()
  local path = p.path and tostring(p.path)
  if not path or path == "" then
    return nil
  end
  local dir = path:match("^(.*)/[^/]+$") or "."
  if path:match("/project%.toml$") then
    return dir .. "/renders"
  end
  return dir
end

--- The file a render writes when no file is named: the project's name, in `renders_dir()`.
function M.default_path(): string
  local p = api.project_get()
  local name = (p.name and p.name ~= "" and p.name or "render"):gsub("[^%w%-_ ]", "_")
  local dir = M.renders_dir()
  return (dir and dir .. "/" or "") .. name .. ".wav"
end

return setmetatable(
  M,
  {
    __call = function(_: M, what: string | Source, opts?: Options): types.RenderResult, Made
      if what is Source then
        return nil, M.source(what)
      end
      return M.render(what, opts)
    end,
  } as metatable<M>
)
