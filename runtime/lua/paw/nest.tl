-- Subprojects (nests): parts with a timeline of their own, placed in the
-- song by nest clips. The kernel keeps them (crates/paw-model/src/model/nest.rs)
-- and saves each in `nests/<name>/` of the project's folder; this module
-- reads them and makes new ones.
--
--   paw.nest.list()        -- every subproject, in the order they were made
--   paw.nest.get(id)       -- one subproject, or nil
--   paw.nest.new({ name = "Ballad", bars = 8, num = 6, den = 8 })
--
-- A subproject made with `paw.nest.new` (`:nest.new`, `<Space>za`) has a
-- row of its own in the song, its return row: a usual part whose clip
-- (the block) plays the subproject's mix. Its parts are usual parts with
-- a `nest`. Lower down: `paw.api.nest_add({ name = "Bridge", length = 32 })`,
-- then `paw.api.part_add({ nest = id })` for each of its parts.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local turn = require("paw.turn")
local graph = require("paw.graph")
local options = require("paw.options")
local command = require("paw.command")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local util = require("paw.util")
local songmaster = require("paw.songmaster")
local registry = require("paw.registry")
local view_state = require("paw.view_state")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type RegionsModule = require("paw.regions")
local type ScopeModule = require("paw.scope")
local type LoadingModule = require("paw.loading")

local clip_list = api.clip_list as function(part: integer, from?: number, to?: number): {types.Clip}

--- What `paw.nest.new` takes. Beats are of the window's time.
local record NewOptions
  --- The subproject's name, and its row's: "Ballad".
  name: string
  --- How many bars from `from`: 8 when no time is given.
  bars: integer
  --- A meter of its own (`6/8`): written into the song's map over its time,
  --- unless `polymeter`: then the song's map stays as it is.
  num: integer
  den: integer
  polymeter: boolean
  --- A tempo of its own, the song's tempo at its start to begin with.
  own_tempo: boolean
  --- Its time; `from` alone: `bars` bars from there.
  from: number
  to: number
  --- The part its row goes below: the cursor's when nil.
  below: integer
  --- A kind of subproject (`paw.nest.define_kind`): its `create` makes
  --- the parts, in place of the one empty part.
  kind: string
end

--- What `paw.nest.new` made.
local record Made
  nest: integer
  row: integer
  clip: integer
  part: integer
  message: string
end

--- A clip that places a subproject, and the row it is on.
local record Block
  clip: types.Clip
  row: integer
end

--- A stretch of the window where a block of a return row plays its
--- subproject: from `from` up to `to`, beats of the window, and `shift`,
--- the beat of the window where the subproject's beat 0 is for it.
local type Window = types.InPlace

--- An entry of `:nest.list`: a block, or a subproject that no block plays.
local record Item
  nest: integer
  clip: integer
  label: string
end

--- A kind's data as this module keeps it: it gives it to the kind's own
--- functions and never reads it.
local record Data
end

--- The payload of `nest.enter` and `nest.leave`: the subproject, the
--- window, and the block that the window went in through (nil when none).
local record Crossed
  nest: integer
  win: integer
  clip: integer
end

--- The payload of `nest.changed`: the subproject, and the undo step of
--- the edit (`paw.api.undo_current`).
local record Changed
  nest: integer
  state: integer
end

local record M
  type NewOptions = NewOptions
  type Made = Made
  type Block = Block
  type Window = Window
  type Item = Item
  type Data = Data
  type Crossed = Crossed
  type Changed = Changed
  source: contracts.PickSource<Item>
  --- The kinds of subproject that are defined, by name, with the
  --- extension that defined each one.
  kinds: registry.Registry<contracts.NestKind<Data>>
  --- The event `nest.enter`: a window went inside a subproject.
  entered: events.Event<Crossed>
  --- The event `nest.leave`: a window came out of a subproject.
  left: events.Event<Crossed>
  --- The event `nest.changed`: an edit changed the parts, clips, devices
  --- or lanes of a subproject. It comes once for each undo step.
  changed: events.Event<Changed>
end

local opt = options.opt
options.define(
  "nest_part", "part"
) -- the part a new subproject starts with: "part" (a plain part, as `o` adds), or a kind of part (`vocal`)

--- Every subproject, in the order they were made: { id, name, length,
--- tempo, meter, master, parts, kind, meta, used }.
function M.list(): {types.Nest}
  local out: {types.Nest} = {}
  for _, id in ipairs(api.nest_list()) do
    out[#out + 1] = api.nest_get(id)
  end
  return out
end

--- The subproject `id`, or nil when there is none.
function M.get(id: integer): types.Nest
  local ok, nest = pcall(api.nest_get, id) as (boolean, types.Nest)
  if ok then
    return nest
  end
  return nil
end

-- Kinds of subproject, and the events of subprojects -----------------------------------

M.kinds = registry.new("nest_kinds", "kinds of subproject")
M.entered = events.event("nest.enter")
M.left = events.event("nest.leave")
M.changed = events.event("nest.changed")

--- Define a kind of subproject that `:nest.new kind=<name>` makes, such
--- as a drum pattern that opens in a step grid. `spec` gives `title`,
--- `letter`, `create(region)`, `enter(nest)` and `describe(nest)`, each
--- optional (`paw.contracts.NestKind`). The kind's data is in the
--- subproject's `meta` under the kind's name: read it with
--- `paw.nest.data(nest)`. Without the kind, the subproject plays and the
--- arrange view edits it. Returns the spec.
function M.define_kind<D>(name: string, spec: contracts.NestKind<D>): contracts.NestKind<D>
  if not (name is string and name:match("^[%w_][%w_.-]*$")) then
    error("a kind of subproject has a name of letters, digits, `_`, `-` and `.`: " .. tostring(name), 2)
  end
  spec.name = name
  spec.title = spec.title or name
  spec.letter = spec.letter or name:sub(1, 1):upper()
  M.kinds:put(name, spec as contracts.NestKind<Data>)
  return spec
end

--- The kind of subproject `nest` as defined, or nil: for a plain
--- subproject, and for one whose kind no extension here defines.
function M.kind<D>(nest: integer): contracts.NestKind<D>
  local n = M.get(nest)
  if n and n.kind then
    return M.kinds:get(n.kind) as contracts.NestKind<D>
  end
  return nil
end

--- The data of subproject `nest`'s kind: what its `create` gave, or what
--- `paw.nest.set_data` stored last. Nil for a plain subproject.
function M.data<D>(nest: integer): D
  local n = M.get(nest)
  if n and n.kind and n.meta then
    return n.meta[n.kind] as D
  end
  return nil
end

--- Store the data of subproject `nest`'s kind, as one undo step.
function M.set_data<D>(nest: integer, data: D)
  local n = M.get(nest)
  if not (n and n.kind) then
    error("subproject " .. tostring(nest) .. " has no kind to keep data for", 2)
  end
  local meta = n.meta or {}
  meta[n.kind] = data
  api.nest_set(nest, {meta = meta} as types.Nest)
end

--- The letter of the kind of subproject `nest`, which its blocks show
--- after `⧉`, or nil for a plain subproject.
function M.letter(nest: integer): string
  local kind = M.kind(nest) as contracts.NestKind<Data>
  return kind and kind.letter
end

--- Make the parts of a new subproject of `kind` with its `create`, and
--- keep the data it gives. A kind that makes no part gets one empty
--- part. Gives the first part of the subproject.
local function create(kind: contracts.NestKind<Data>, region: contracts.NestRegion): integer
  if kind.create then
    local data, why = kind.create(region)
    if why then
      error(kind.title .. ": " .. why, 0)
    end
    if data ~= nil then
      M.set_data(region.nest, data)
    end
  end
  local parts = api.nest_get(region.nest).parts
  if #parts == 0 then
    return api.part_add({nest = region.nest} as types.PartOptions)
  end
  return parts[1]
end

-- The subproject of each part of a subproject, as the last edit left
-- them: a part that an edit removes is no longer in the kernel.
local nest_parts: {integer: integer} = {}

--- Read the parts of every subproject again into `nest_parts`.
local function remember_parts()
  nest_parts = {}
  for _, n in ipairs(api.nest_list()) do
    local got = api.nest_get(n)
    nest_parts[got.master] = n
    for _, id in ipairs(got.parts) do
      nest_parts[id] = n
    end
  end
end

-- The subprojects that each window is inside, outermost first, by the
-- window's id: the levels of its scope of kind `nest`. Each scope that an
-- action shows (`paw.scope.shown`) changes it. A window that closes keeps
-- its entry.
local windows_inside: {integer: {contracts.Scope}} = {}

--- The levels of kind `nest` from the song to `level`, outermost first.
local function nest_levels(level: contracts.Scope): {contracts.Scope}
  local out: {contracts.Scope} = {}
  while level do
    if level.kind == "nest" then
      table.insert(out, 1, level)
    end
    level = level.parent
  end
  return out
end

--- Run the `enter` of the kind of subproject `nest`, if it has one. A
--- failure is a message: the window stays inside, in the arrange view.
local function enter_kind(nest: integer)
  local kind = M.kind(nest) as contracts.NestKind<Data>
  if not (kind and kind.enter) then
    return
  end
  local ok, err = pcall(kind.enter, nest) as (boolean, string)
  if not ok then
    paw.notify(kind.title .. ": " .. tostring(err), "warn")
  end
end

-- A window that shows another scope leaves the subprojects that it is no
-- longer inside, innermost first, and enters the new ones, outermost first.
-- A move between two blocks of one subproject is no leave. The kind of the
-- innermost subproject that it entered opens its view.
table.insert(
  paw.scope.shown,
  function(win: integer, level: ScopeModule.Scope)
    local was = windows_inside[win] or {}
    local now = nest_levels(level)
    windows_inside[win] = #now > 0 and now or nil
    local kept = 0
    while kept < #was and kept < #now and was[kept + 1].id == now[kept + 1].id do
      kept = kept + 1
    end
    for i = #was, kept + 1, -1 do
      events.emit(M.left, {nest = was[i].id, win = win, clip = was[i].clip})
    end
    for i = kept + 1, #now do
      events.emit(M.entered, {nest = now[i].id, win = win, clip = now[i].clip})
    end
    if #now > kept then
      -- The edits inside come next: `nest.changed` finds the parts that
      -- they remove.
      if events.listened(M.changed.name) then
        remember_parts()
      end
      enter_kind(now[#now].id)
    end
  end
)

--- The fields of a change's payload that name a part: `id` for the
--- events of a part, `part` for a clip, device, lane or cue.
local record Touched
  id: integer
  part: integer
end
--- One change of an edit, as `edit.after` gives it (paw/hooks.tl).
local record EditChange
  name: string
  payload: Touched
end
--- The payload of `edit.after`.
local record EditDone
  changes: {EditChange}
  state: integer
end
-- paw/hooks.tl sends `edit.after` and declares its name. That module is in
-- a higher layer, so this one names the event by its own descriptor.
local edit_after: events.Event<EditDone> = events.event("edit.after")

--- The subproject of a part, or nil for a part of the song.
local function nest_of_part(id: integer): integer
  local ok, n = pcall(api.part_get as (function(integer, string): integer), id, "nest") as (boolean, integer)
  if ok then
    return n
  end
  return nest_parts[id]
end

-- `nest.changed` once for each subproject that an edit changed, in the
-- order of its first change. Only while something listens to it: the work
-- reads each change's part. This handler makes paw/hooks.tl send
-- `edit.after` for each edit, which costs a few calls of the kernel.
events.on(
  edit_after,
  function(e: EditDone)
    if not events.listened(M.changed.name) then
      return
    end
    local order: {integer} = {}
    local seen: {integer: boolean} = {}
    for _, change in ipairs(e.changes) do
      local p = change.payload
      local part = change.name:match("^part%.") and p.id or p.part
      local nest = part and nest_of_part(part)
      if nest and not seen[nest] then
        seen[nest] = true
        order[#order + 1] = nest
      end
    end
    for _, nest in ipairs(order) do
      events.emit(M.changed, {nest = nest, state = e.state})
    end
    remember_parts()
  end
)

-- Making one ----------------------------------------------------------------------------

--- The bars from one beat of the window to another, as a message names
--- them: "bars 33-40", or "bar 33". With `song`, `from` and `to` are
--- beats of the song, and the bars are the song's even in a view whose
--- bars count from 1.
local function bars_text(from: number, to: number, song?: boolean): string
  local function bar(beat: number): integer
    if song then
      return api.tempo_bar_of(beat) + 1
    end
    return paw.time.bar_of(beat) - paw.scope.bar_offset()
  end
  local a = bar(from)
  local b = bar(math.max(from, to - 1e-6))
  return a == b and ("bar " .. a) or string.format("bars %d-%d", a, b)
end

--- Write a meter into the map that the window counts in from beat `from`
--- to `to` of its time, and the meter that was at `to` back after it.
--- Changes inside go: the section has one meter.
local function write_meter(from: number, to: number, num: integer, den: integer)
  local lane = paw.tempolane
  local back_num, back_den = paw.time.signature_at(to)
  for _, s in ipairs(paw.time.signature_points()) do
    if s.beat > from + 1e-9 and s.beat < to - 1e-9 then
      lane.signature_remove(s.beat)
    end
  end
  lane.signature_set(from, num, den)
  local at_end = false
  for _, s in ipairs(paw.time.signature_points()) do
    if math.abs(s.beat - to) < 1e-9 then
      at_end = true
    end
  end
  if not at_end and not (back_num == num and back_den == den) then
    lane.signature_set(to, back_num, back_den)
  end
end

--- Move what starts at or after beat `at` of the window by `by` beats: the
--- clips and the automation of the parts of the place `place` (the song
--- when nil, with its master), and in the song its marks, regions, key
--- changes and tempo and meter changes. A held mark keeps its time. Part
--- of the caller's undo step.
local function shift_after(place: ScopeModule.Scope, at: number, by: number)
  local parts = api.part_list({nest = place and place.id or nil})
  if not place then
    parts[#parts + 1] = 0
  end
  local function moved(beat: number): number
    return beat >= at - 1e-9 and math.max(0, beat + by) or beat
  end
  for _, id in ipairs(parts) do
    -- Later clips first when they move later, so that none lands on one not moved yet.
    local clips = clip_list(id)
    for i = 1, #clips do
      local c = by > 0 and clips[#clips + 1 - i] or clips[i]
      if c.start >= at - 1e-9 then
        api.clip_set(c.id, {start = moved(c.start)})
      end
    end
    for _, lane in ipairs(api.lane_list(id)) do
      local points: {types.LanePoint} = api.lane_points(lane.id)
      local any = false
      for _, p in ipairs(points) do
        if p[1] >= at - 1e-9 then
          p[1], any = moved(p[1]), true
        end
      end
      if any then
        api.lane_set_points(lane.id, points)
      end
    end
  end
  if place then
    return
  end
  local origin = paw.time.origin()
  local p = api.project_get()
  for _, m in ipairs(p.marks) do
    m.beat = moved(m.beat)
  end
  for _, g in ipairs(p.regions) do
    g.beat = moved(g.beat)
  end
  for _, k in ipairs(p.key_changes) do
    k.beat = moved(k.beat)
  end
  api.project_set({marks = p.marks, regions = p.regions, key_changes = p.key_changes} as types.ProjectChanges)
  local map = api.tempo_points()
  local tempos: {types.TempoPoint} = {}
  for _, t in ipairs(map.tempos) do
    tempos[#tempos + 1] = {beat = moved(t.beat - origin) + origin, bpm = t.bpm, ramp = t.ramp}
  end
  local signatures: {types.SigPoint} = {}
  for _, s in ipairs(map.signatures) do
    signatures[#signatures + 1] = {beat = moved(s.beat - origin) + origin, num = s.num, den = s.den}
  end
  api.tempo_set_points(tempos, signatures)
end

--- The first part of a new subproject, in the window that is inside it:
--- `paw.opt.nest_part`.
local function first_part(): objects.Part
  local kind = opt.nest_part as string
  local kinds = paw.part_kinds
  if kind and kind ~= "" and kind ~= "part" then
    if not kinds.kinds:get(kind) then
      error("nest_part is `" .. kind .. "`, which is no kind of part here", 0)
    end
    return kinds.add(kind, {})
  end
  return paw.add_part()
end

--- A new return row named `name` where `o` on part `below` puts a part,
--- among the parts of `place` (the subproject the window shows, or the
--- song): after `below`, and in the group that `o` puts it in, so it
--- plays into that group. Returns the row and its group (nil at the top
--- level).
local function return_row(name: string, below: integer, place: ScopeModule.Scope): objects.Part, integer
  local index: integer
  for i, id in ipairs(api.part_list({nest = place and place.id or nil})) do
    if id == below then
      index = i + 1
    end
  end
  local row = paw.add_part({name = name, index = index})
  local group = index and paw.groups.home(below)
  if group then
    paw.groups.add(row.id, group)
  end
  return row, group
end

--- The words of a message on the group of a return row: ` in the group
--- Keys`, or nothing at the top level.
local function group_words(group: integer): string
  return group and (" in the group " .. (api.part_get(group) as types.Part).name) or ""
end

--- Make a subproject with a row of its own, as `:nest.new` does (see the
--- top): the subproject over the time given, a return row below the
--- part `below` (in its group, as `o` puts a part) with one block, the
--- meter in the song's map when one is given; then the window enters it,
--- with one empty part (`paw.opt.nest_part`), or with the parts that
--- the `create` of its kind (`o.kind`) makes. Call it in one undo step (a
--- command is one).
function M.new(o: NewOptions): Made
  local from = o.from or paw.time.bar_floor(paw.cursor.beat)
  local to = o.to
  local bars = o.bars or 8
  local ends: number
  if o.num and o.den then
    if not (
      o.num >= 1
      and o.num <= 64
      and (o.den == 1 or o.den == 2 or o.den == 4 or o.den == 8 or o.den == 16 or o.den == 32)
    ) then
      error(string.format("%d/%d is not a meter", o.num, o.den), 0)
    end
    if not to then
      to = from + bars * o.num * 4 / o.den
      -- The song after the section keeps its bars: it moves by what the
      -- section's beats changed (8 bars of 6/8 are 8 beats shorter than
      -- 8 bars of 4/4).
      ends = paw.time.bar_start(paw.time.bar_of(from) + bars)
    end
  else
    to = to or paw.time.bar_start(paw.time.bar_of(from) + bars)
  end
  if not (to > from) then
    error("a subproject needs some time", 0)
  end
  local name = o.name and o.name:match("^%s*(.-)%s*$") or ""
  if name == "" then
    name = "Subproject " .. (#api.nest_list() + 1)
  end
  local kind: contracts.NestKind<Data>
  if o.kind then
    kind = M.kinds:get(o.kind)
    if not kind then
      local names: {string} = {}
      for known in pairs(M.kinds:entries()) do
        names[#names + 1] = known
      end
      table.sort(names)
      error(
        string.format(
          "no kind of subproject `%s` here%s",
          o.kind,
          #names > 0 and (": the kinds are " .. table.concat(names, ", ")) or ""
        ),
        0
      )
    end
  end
  local place = paw.scope.nest()
  local meter: types.NestMeter = nil
  -- With a meter of its own apart from the song's (polymeter), the song's
  -- map and its bars after the section stay as they are.
  local moved = not o.polymeter and ends and math.abs(to - ends) > 1e-9 and to - ends or nil
  if moved then
    shift_after(place, ends, moved)
  end
  if o.num then
    meter = {mode = "own", changes = {{beat = 0, num = o.num, den = o.den}}}
    if not o.polymeter then
      write_meter(from, to, o.num, o.den)
    end
  end
  local tempo: types.NestTempo = nil
  if o.own_tempo then
    tempo = {mode = "own", points = {{beat = 0, bpm = paw.time.tempo_at(from), ramp = false}}}
  end
  -- The words of the message: the song's bars, the meter written.
  local where = bars_text(from, to)
  local nest = api.nest_add({name = name, length = to - from, meter = meter, tempo = tempo, kind = o.kind})
  -- The return row, below the part given (in the place the window
  -- shows), where `o` puts a part: in its group, if it has one.
  local below = o.below or paw.cursor.part_id()
  local row, group = return_row(name, below, place)
  local clip = api.clip_add(row.id, {nest = nest, start = from} as types.ClipOptions)
  local part: integer
  if kind then
    -- The kind makes the parts before the window enters, so that its
    -- `enter` finds them and its data.
    part = create(kind, {nest = nest, row = row.id, clip = clip, name = name, from = from, to = to})
    paw.scope.enter({kind = "nest", id = nest, clip = clip})
  else
    paw.scope.enter({kind = "nest", id = nest, clip = clip})
    part = first_part().id
  end
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  local message = string.format(
    "added the subproject %s%s over %s%s%s, on its own row%s; inside it now: `zw` goes back",
    name,
    kind and (" (" .. kind.title .. ")") or "",
    where,
    o.num and string.format(" in %d/%d", o.num, o.den) or "",
    (o.polymeter and o.num) and " (the song's meter stays)" or "",
    group_words(group)
  )
  if o.own_tempo then
    message = message .. string.format("; its own tempo, %g bpm", tempo.points[1].bpm)
  end
  if moved then
    message = message
      .. string.format(
        "; the rest of the song moved %g beat%s %s",
        math.abs(moved),
        math.abs(moved) == 1 and "" or "s",
        moved < 0 and "earlier" or "later"
      )
  end
  return {nest = nest, row = row.id, clip = clip, part = part, message = message}
end

--- `:nest.new`'s words: a meter (`6/8`), a number of bars (`8`), and the
--- rest is the name; or `name=`, `bars=`, `meter=`.
local function parse(args: contracts.CommandArgs): NewOptions
  local o: NewOptions = {}
  local words: {string} = {}
  local function meter(text: string)
    local num, den = text:match("^(%d+)/(%d+)$")
    o.num, o.den = math.tointeger(tonumber(num)), math.tointeger(tonumber(den))
  end
  for _, given in ipairs(args as {string}) do
    local word = tostring(given)
    if word:match("^%d+/%d+$") then
      meter(word)
    elseif word:match("^%d+$") and not o.bars then
      o.bars = math.tointeger(tonumber(word))
    else
      words[#words + 1] = word
    end
  end
  local named = args as {string: string}
  if named.meter == "own" then
    o.polymeter = true
  elseif named.meter then
    if not tostring(named.meter):match("^%d+/%d+$") then
      error("a meter is written 6/8, or meter=own, not " .. tostring(named.meter), 0)
    end
    meter(tostring(named.meter))
  end
  if named.tempo == "own" then
    o.own_tempo = true
  elseif named.tempo then
    error("tempo=own gives the subproject its own tempo, not tempo=" .. tostring(named.tempo), 0)
  end
  if named.bars then
    o.bars = math.tointeger(tonumber(named.bars))
  end
  if named.kind then
    o.kind = tostring(named.kind)
  end
  o.name = named.name and tostring(named.name) or table.concat(words, " ")
  if o.bars and o.bars < 1 then
    error("a subproject is a bar long at least", 0)
  end
  return o
end

command.define(
  "nest.new",
  function(ctx: contracts.CommandContext): contracts.CommandResult
    local o = parse(ctx.args)
    local r = ctx.range
    if r and r.from and r.to and r.to > r.from then
      -- Over the selection or the range typed.
      o.from, o.to = r.from, r.to
    elseif not o.bars and not paw.scope.nest() and paw.regions then
      -- The region at the cursor, if any.
      local path = paw.regions.path(paw.cursor.beat)
      local region = path[#path]
      if region and region.length then
        o.from, o.to = region.beat, region.beat + region.length
        if o.name == "" then
          o.name = region.name
        end
      end
    end
    -- A failure leaves the project as the command found it: a kind's
    -- `create` can fail after the subproject is there.
    local clean = not api.undo_pending()
    local ok, made = pcall(M.new, o) as (boolean, Made)
    if not ok then
      if clean and api.undo_pending() then
        api.undo_discard()
      end
      error(made, 0)
    end
    paw.notify(made.message)
  end,
  {
    range = true,
    label = "Add a subproject",
    desc = "Add a subproject with its own row and parts, and go inside: `nest.new Ballad 8 6/8` (8 bars of 6/8 from the cursor's bar; `meter=own` keeps the song's meter, `tempo=own` gives it its own tempo, `kind=` makes a kind of subproject that an extension defines); over the selection or the region at the cursor when no bars are given",
  }
)

-- Blocks: the clips that place a subproject ----------------------------------------------

local part_nest = api.part_get as function(id: integer, key: string): integer
local part_name = api.part_get as function(id: integer, key: string): string

--- A part's name.
local function name_of(id: integer): string
  return part_name(id, "name")
end

--- The subproject a part belongs to, or nil for a part of the song.
local function nest_of(part: integer): integer
  local ok, n = pcall(part_nest, part, "nest") as (boolean, integer)
  return ok and n or nil
end

--- The part that a clip plays alone (a stem), or nil when it plays the mix.
local function stem_of(c: types.Clip): integer
  local play = c.play
  if play is types.NestPart then
    return play.part
  end
  return nil
end

--- Every clip that places subproject `nest`, in order of time.
function M.blocks(nest: integer): {Block}
  local out: {Block} = {}
  for _, id in ipairs(api.part_list({all = true})) do
    for _, c in ipairs(clip_list(id)) do
      if c.nest == nest then
        out[#out + 1] = {clip = c, row = id}
      end
    end
  end
  table.sort(
    out,
    function(a: Block, b: Block): boolean
      if a.clip.start ~= b.clip.start then
        return a.clip.start < b.clip.start
      end
      return a.clip.id < b.clip.id
    end
  )
  return out
end

--- The levels of scope from the song in that show subproject `id`: one
--- for each subproject on the way, each entered through its first block.
--- The way goes through the song's block of a subproject when it has one.
--- Nil when the project has no such subproject.
local function way_into(id: integer): {contracts.Scope}
  local way: {contracts.Scope} = {}
  local seen: {integer: boolean} = {}
  while id and not seen[id] do
    if not M.get(id) then
      return nil
    end
    seen[id] = true
    local through: Block
    local holder: integer
    for _, block in ipairs(M.blocks(id)) do
      local inside = nest_of(block.row)
      if not through or (holder and not inside) then
        through, holder = block, inside
      end
    end
    table.insert(way, 1, {kind = "nest", id = id, clip = through and through.clip.id})
    id = holder
  end
  return way
end

--- Put the window in front inside subproject `id`, as if you entered it
--- from the song through each subproject that holds it. It does nothing
--- when the window shows that subproject already. With no `id`, the
--- window goes back to the song. Returns false and why when the project
--- has no such subproject.
function M.show(id?: integer): boolean, string
  if not id then
    if paw.scope.nest() then
      paw.scope.widen(true)
    end
    return true
  end
  local way = way_into(id)
  if not way then
    return false, "the project has no subproject " .. tostring(id)
  end
  local path = paw.scope.path()
  local same = #path == #way
  for i, level in ipairs(path) do
    same = same and level.kind == "nest" and level.id == way[i].id
  end
  if same then
    return true
  end
  paw.scope.widen(true)
  for _, level in ipairs(way) do
    local ok, err = pcall(paw.scope.enter, level) as (boolean, string)
    if not ok then
      return false, err
    end
  end
  return true
end

--- What tells one place of a subproject in the song from another: the
--- stems of one block start at the same beat, from the same beat of it.
local function place_key(c: types.Clip): string
  return string.format("%.9g:%.9g", c.start, c.offset or 0)
end

--- How many times the song plays a subproject (its places): its blocks,
--- counting the stems of one block once.
local function instances(nest: integer): integer
  local seen: {string: boolean} = {}
  local n = 0
  for _, b in ipairs(M.blocks(nest)) do
    local key = place_key(b.clip)
    if not seen[key] then
      seen[key], n = true, n + 1
    end
  end
  return n
end

--- The song's bars where the other places of block `c`'s subproject
--- start, as a message names them: "bar 97", "bars 49 and 97".
local function other_places(c: types.Clip): string
  local bars: {string} = {}
  local seen: {string: boolean} = {[place_key(c)] = true}
  for _, b in ipairs(M.blocks(c.nest)) do
    local key = place_key(b.clip)
    if not seen[key] then
      seen[key] = true
      bars[#bars + 1] = tostring(api.tempo_bar_of(b.clip.start) + 1)
    end
  end
  if #bars == 0 then
    return nil
  elseif #bars == 1 then
    return "bar " .. bars[1]
  end
  local last = table.remove(bars)
  return "bars " .. table.concat(bars, ", ") .. " and " .. last
end

--- The places of each subproject, kept while the project has no new
--- edit: the arrange view asks for them for each block on each frame.
local places_of: {integer: integer} = {}
local places_edits: integer = -1
local edits_field = api.project_get as function(key: string): integer

--- How many places the song plays subproject `nest` in: `×2` on its
--- return row and on each of its blocks.
function M.places(nest: integer): integer
  local edits = edits_field("edits")
  if edits ~= places_edits then
    places_of, places_edits = {}, edits
  end
  local n = places_of[nest]
  if not n then
    n = instances(nest)
    places_of[nest] = n
  end
  return n
end

--- The notes that a block plays, from its start, for the small picture
--- inside it: { start, length, pitch } each, at most `limit`.
function M.notes(c: types.Clip, limit?: integer): {types.Note}
  local out: {types.Note} = {}
  local offset, length = c.offset or 0, c.length
  local only = stem_of(c)
  limit = limit or 2000
  local inside: {types.Note} = {}
  local beats: {number} = {}
  for _, t in ipairs(api.part_list({nest = c.nest})) do
    if not only or only == t then
      for _, inner in ipairs(clip_list(t, offset, math.huge)) do
        if inner.kind == "midi" and inner.note_count > 0 then
          local notes: {types.Note} = api.clip_notes(inner.id)
          for _, n in ipairs(notes) do
            if n.start < inner.length then
              inside[#inside + 1] = n
              local at = inner.start + n.start
              beats[#beats + 1], beats[#beats + 2] = at, at + n.length
            end
          end
        end
      end
    end
  end
  beats = #beats > 0 and api.block_beats(c.id, beats, paw.scope.blocks()) or beats
  for i, n in ipairs(inside) do
    local at, finish = beats[2 * i - 1], beats[2 * i]
    if at >= 0 and at < length and #out < limit then
      out[#out + 1] = {start = at, length = finish - at, pitch = n.pitch, velocity = n.velocity}
    end
  end
  return out
end

--- A key that changes when what a block plays changes: the stamps of the
--- clips of its subproject, and the block's own place in it.
function M.content_key(c: types.Clip): string
  local sum = 0.0
  for _, t in ipairs(api.part_list({nest = c.nest})) do
    for _, inner in ipairs(clip_list(t)) do
      sum = sum + (inner.stamp or 0) + inner.start * 7 + inner.length * 13
    end
  end
  local own = api.nest_get(c.nest).tempo.mode == "own" and events.stamp() or 0
  return string.format("nest|%d|%.17g|%.17g|%.17g|%d", c.nest, c.offset or 0, c.length, sum, own)
end

--- What `K` says of a subproject's kind: ` (Drum pattern: 16 steps)`,
--- or the kind's name when no extension here defines it. Empty for a
--- plain subproject.
local function kind_text(n: types.Nest): string
  if not n.kind then
    return ""
  end
  local kind = M.kinds:get(n.kind)
  if not kind then
    return string.format(" (%s, which no extension here defines)", n.kind)
  end
  local words: string
  if kind.describe then
    local ok, said = pcall(kind.describe, n.id) as (boolean, string)
    words = ok and said or nil
  end
  return string.format(" (%s%s)", kind.title, words and (": " .. words) or "")
end

--- Where the song plays subproject `nest`, as `K` says it: `@9 (here),
--- @25`. A place is a bar of the song where a block starts; the stems of
--- one block count once. `here` is the block under the cursor.
local function places(nest: integer, here: types.Clip): {string}
  local out: {string} = {}
  local seen: {string: boolean} = {}
  for _, b in ipairs(M.blocks(nest)) do
    local key = place_key(b.clip)
    if not seen[key] then
      seen[key] = true
      local mine = key == place_key(here)
      out[#out + 1] = "@" .. tostring(api.tempo_bar_of(b.clip.start) + 1) .. (mine and " (here)" or "")
    end
  end
  return out
end

--- What `K` says of a block, in three lines. The first gives the
--- subproject, its meter, its bars, its tempo and whether it is live or
--- frozen, with the stem's name after it for a stem. The second gives its
--- parts, and the third gives the bars of the song where it plays, for
--- example `subproject Ballad · 6/8 · 8 bars · follows the tempo · live`,
--- `2 parts: Piano, Strings` and `plays in 2 places: @9 (here), @25`.
--- `c` is the clip, in the window's time.
function M.describe(c: types.Clip): {string}
  local n = M.get(c.nest)
  if not n then
    return {"a subproject that is gone"}
  end
  local meter: string
  local bars: number
  if n.meter and n.meter.mode == "own" and n.meter.changes and n.meter.changes[1] then
    local first = n.meter.changes[1]
    meter = first.num .. "/" .. first.den
    bars = n.length / (first.num * 4 / first.den)
  else
    local path = util.shallow_copy(paw.scope.blocks())
    path[#path + 1] = c.id
    local own = paw.scope.nest_time(path)
    local num, den: integer, integer
    if own then
      num, den = own:signature(0)
      bars = own:bar_of(n.length - 1e-6) + 1
    else
      local zero = c.start - (c.offset or 0)
      num, den = paw.time.signature_at(zero)
      bars = paw.time.bar_of(zero + n.length - 1e-6) - paw.time.bar_of(zero) + 1
    end
    meter = num .. "/" .. den .. " of the song"
  end
  local names: {string} = {}
  for i, id in ipairs(n.parts) do
    names[i] = name_of(id)
  end
  local where = places(c.nest, c)
  return {
    string.format(
      "subproject %s%s · %s · %g bar%s · %s · %s%s",
      n.name,
      kind_text(n),
      meter,
      bars,
      bars == 1 and "" or "s",
      (n.tempo and n.tempo.mode == "own") and "own tempo" or "follows the tempo",
      api.freeze_played(c.id) == "frozen" and "frozen" or "live",
      stem_of(c) and (" · the stem " .. name_of(stem_of(c))) or ""
    ),
    string.format(
      "%d part%s%s", #names, #names == 1 and "" or "s", #names > 0 and (": " .. table.concat(names, ", ")) or ""
    ),
    string.format("plays in %d place%s: %s", #where, #where == 1 and "" or "s", table.concat(where, ", ")),
  }
end

-- In place: `za` on a return row -------------------------------------------------------

--- The return rows open in place, and the subproject each shows, as the
--- kernel keeps them. View state: no undo step, not saved.
local function open(): {integer: integer}
  return view_state.open_rows().in_place
end

--- The first block on a row that plays the whole of subproject `nest`,
--- or nil.
local function block_on(row: integer, nest: integer): types.Clip
  for _, c in ipairs(clip_list(row)) do
    if c.nest == nest and not stem_of(c) then
      return c
    end
  end
end

--- The map that `under_of` and `blocks_of` index, and the index: the
--- return row and the blocks of each part shown in place.
local indexed: types.RowMap
local under_of: {integer: integer} = {}
local blocks_of: {integer: {Window}} = {}

local function index(map: types.RowMap)
  if map == indexed then
    return
  end
  indexed, under_of, blocks_of = map, {}, {}
  for _, place in ipairs(map.places) do
    under_of[place.part] = place.row
    local list = blocks_of[place.part] or {}
    list[#list + 1] = place
    blocks_of[place.part] = list
  end
end

--- The return row that a part of a subproject is shown under, in place
--- (`za`), or nil for any other part. The row map of the window gives it:
--- `map` when the caller read it once for a draw, else
--- `paw.groups.row_map()`.
function M.shown_under(part: integer, map?: types.RowMap): integer
  if next(open()) == nil then
    return nil
  end
  index(map or paw.groups.row_map())
  return under_of[part]
end

--- For a part shown in place under its return row: each block of the
--- row that plays the whole subproject, in order of time. The arrange view
--- draws the part's clips in each of them, and nothing outside them.
--- Nil for any other part. `map` as for `shown_under`.
function M.windows(part: integer, map?: types.RowMap): {Window}
  if next(open()) == nil then
    return nil
  end
  index(map or paw.groups.row_map())
  return blocks_of[part]
end

--- The subproject that a row returns, when the window shows the row's
--- place: what `za` shows under it. Nil for any other row. `map` is the
--- row map of the window, which a frame reads once and gives to each row;
--- by default the map of the window that a view shows.
function M.returns(row: integer, map?: types.RowMap): integer
  local shown = map or paw.groups.row_map()
  return api.row_returns(row, shown and shown.nest)
end

--- What `za` on a return row says: the parts shown, and that an edit
--- there changes each place the song plays the subproject in, by the
--- song's bars (`@9`).
local function shown_words(nest: integer): string
  local n = M.get(nest)
  local parts = #api.part_list({nest = nest})
  local words = string.format(
    "showing the %d part%s of ⧉%s under its row", parts, parts == 1 and "" or "s", n and n.name or "?"
  )
  local count = M.places(nest)
  if count < 2 then
    return words
  end
  local bars: {string} = {}
  local seen: {string: boolean} = {}
  for _, b in ipairs(M.blocks(nest)) do
    local key = place_key(b.clip)
    if not seen[key] then
      seen[key] = true
      bars[#bars + 1] = "@" .. tostring(api.tempo_bar_of(paw.time.song_beat(b.clip.start)) + 1)
    end
  end
  return string.format(
    "%s: an edit here changes %s places (%s)",
    words,
    count == 2 and "both" or ("all " .. count),
    table.concat(bars, ", ")
  )
end

--- What `za` says when it closes the rows of a subproject.
local function closed_words(nest: integer): string
  local n = M.get(nest)
  return string.format("closed ⧉%s under its row", n and n.name or "?")
end

--- `za` on a return row: open its subproject's parts under it, in the
--- song's time, or close them. On a part shown in place: close its row.
--- False when the part is neither.
function M.toggle(part: integer): boolean
  for row, n in pairs(open()) do
    if nest_of(part) == n and row ~= part then
      view_state.set_in_place(row, nil)
      paw.notify(closed_words(n))
      paw.cursor.set_part(row)
      api.ui_redraw()
      return true
    end
  end
  local n = api.nest_returned(part)
  if not n then
    return false
  end
  if open()[part] then
    view_state.set_in_place(part, nil)
    paw.notify(closed_words(n))
  else
    view_state.set_in_place(part, n)
    paw.notify(shown_words(n))
  end
  api.ui_redraw()
  return true
end

--- Whether a row is open in place.
function M.is_open(row: integer): boolean
  return open()[row] ~= nil
end

-- The list: `:nest.list` ---------------------------------------------------------------

local function items(): {Item}
  local out: {Item} = {}
  for _, n in ipairs(M.list()) do
    local blocks = M.blocks(n.id)
    if #blocks == 0 then
      out[#out + 1] = {nest = n.id, label = string.format("%s · unused · %d parts", n.name, #n.parts)}
    end
    for _, b in ipairs(blocks) do
      local row = name_of(b.row)
      out[#out + 1] = {
        nest = n.id,
        clip = b.clip.id,
        label = string.format(
          "%s · bar %d on %s · %d parts%s",
          n.name,
          paw.time.bar_of(b.clip.start),
          row,
          #n.parts,
          stem_of(b.clip) and (" · stem " .. name_of(stem_of(b.clip))) or ""
        ),
      }
    end
  end
  return out
end

--- Enter the subproject of an entry, from the song.
local function choose(item: Item)
  local s: contracts.Scope = {kind = "nest", id = item.nest, clip = item.clip}
  local ok, err = pcall(paw.scope.enter, s) as (boolean, string)
  if not ok then
    paw.scope.widen(true)
    ok, err = pcall(paw.scope.enter, s) as (boolean, string)
  end
  if not ok then
    paw.notify(tostring(err), "warn")
    return
  end
  paw.notify(paw.scope.breadcrumb())
end

M.source = {
  desc = "Enter a subproject: each block, and the subprojects that no block plays",
  title = "Subprojects",
  empty = "No subproject: `:nest.new` adds one.",
  items = items,
  format = function(item: Item): string return item.label end,
  primary = function(item: Item): string return item.label end,
  search = function(item: Item): string return item.label end,
  on_choose = choose,
} as contracts.PickSource<Item>

command.define(
  "nest.list",
  function(): contracts.CommandResult command.run("pick", {"nests"}) end,
  {desc = "List the subprojects, their blocks and the unused ones; choose one to enter it"}
)

-- Outputs: one stereo return, or stems ---------------------------------------------------

local part_meta = api.part_get as function(id: integer, key: string): types.Meta

--- The meta of a part, a copy to change.
local function meta_of(id: integer): types.Meta
  local out: types.Meta = {}
  local ok, m = pcall(part_meta, id, "meta")
  for k, v in pairs(ok and m or {}) do
    out[k] = v
  end
  return out
end

local function set_meta(id: integer, m: types.Meta)
  api.part_set(id, {meta = m})
end

--- The group that a part is in (its field `parent`), or nil.
local part_parent = api.part_get as function(id: integer, key: string): integer
local function parent_of(id: integer): integer
  local ok, parent = pcall(part_parent, id, "parent")
  return ok and parent or nil
end

--- The stem rows of a subproject under a row: parts marked `nest_stem`.
local function stem_rows(row: integer, nest: integer): {integer}
  local out: {integer} = {}
  for _, id in ipairs(api.part_list({all = true})) do
    local m = meta_of(id)
    if m.nest_stem == nest and parent_of(id) == row then
      out[#out + 1] = id
    end
  end
  return out
end

--- The subproject and the return row at the cursor: the block under the
--- cursor, else the row's block, else the group row of its stems.
local function at_cursor(): integer, integer
  local id = paw.cursor.part_id()
  if not id or songmaster.is(id) then
    return nil, nil
  end
  local m = meta_of(id)
  if m.nest_stem then
    return m.nest_stem as integer, parent_of(id)
  end
  local n = api.nest_returned(id)
  if n then
    return n, id
  end
  for _, other in ipairs(api.part_list({all = true})) do
    local om = meta_of(other)
    if om.nest_stem and parent_of(other) == id then
      return om.nest_stem as integer, id
    end
  end
  return nil, nil
end

--- Give a subproject one row of its own for each of its parts (`stems`),
--- or one stereo return again (`master`), on its return row `row`. Call it
--- in one undo step. Returns the message.
function M.outputs(nest: integer, row: integer, how: string): string
  local n = M.get(nest)
  if not n then
    error("no subproject " .. tostring(nest), 0)
  end
  local m = meta_of(row)
  if how == "stems" then
    local blocks: {types.Clip} = {}
    for _, c in ipairs(clip_list(row)) do
      if c.nest == nest and not stem_of(c) then
        blocks[#blocks + 1] = c
      end
    end
    if #blocks == 0 then
      error(n.name .. " has stems already: `:nest.outputs master` gives one row again", 0)
    end
    if #n.parts == 0 then
      error(n.name .. " has no parts to make stems of", 0)
    end
    if paw.groups.is_group(row) then
      error(name_of(row) .. " is a group already", 0)
    end
    -- The row becomes a group: the stems play into it, and its fader,
    -- sends and devices act on their sum, as on the stereo return.
    m.nest_stems = nest
    set_meta(row, m)
    api.node_set(graph.head(row), {role = "bus"})
    -- The bus each part played into in the song before `:scope.write!`
    -- took it, when they played into several: its stem plays there again.
    local buses = (m.nest_buses or {}) as {string: integer}
    local names: {string} = {}
    for i, t in ipairs(n.parts) do
      local name = name_of(t)
      names[i] = name
      local stem = api.part_add({name = name, nest = nest_of(row)})
      local sm = meta_of(stem)
      sm.nest_stem = nest
      set_meta(stem, sm)
      for _, c in ipairs(blocks) do
        local made = api.clip_add(
          stem,
          {nest = nest, start = c.start, length = c.length, offset = c.offset, play = {part = t}} as types.ClipOptions
        )
        if c.muted then
          api.clip_set(made, {muted = true})
        end
      end
      paw.groups.add(stem, row)
      local bus = buses[tostring(t)]
      if bus and pcall(part_name, bus, "name") then
        api.part_set(stem, {output = bus})
      end
    end
    for _, c in ipairs(blocks) do
      api.clip_remove(c.id)
    end
    return string.format(
      "%s: a stem row for each part, %s, under %s", n.name, table.concat(names, " and "), name_of(row)
    )
  elseif how == "master" then
    local stems = stem_rows(row, nest)
    if #stems == 0 then
      error(n.name .. " has one row already", 0)
    end
    -- The blocks again, where the first stem's are.
    for _, c in ipairs(clip_list(stems[1])) do
      if c.nest == nest then
        local made = api.clip_add(
          row, {nest = nest, start = c.start, length = c.length, offset = c.offset} as types.ClipOptions
        )
        if c.muted then
          api.clip_set(made, {muted = true})
        end
      end
    end
    for _, s in ipairs(stems) do
      api.part_remove(s)
    end
    m = meta_of(row)
    m.nest_stems = nil
    if #paw.groups.members(row) == 0 then
      m.group_folded = nil
      api.node_set(graph.head(row), {role = "strip"})
    end
    set_meta(row, m)
    return string.format("%s: one row again, %s", n.name, name_of(row))
  end
  error("nest.outputs takes stems or master, not " .. tostring(how), 0)
end

command.define(
  "nest.outputs",
  function(ctx: contracts.CommandContext): contracts.CommandResult
    local how = tostring(ctx.args[1] or "")
    local nest, row = at_cursor()
    if not nest then
      error("not on a subproject's row: put the cursor on its block", 0)
    end
    paw.notify(M.outputs(nest, row, how))
  end,
  {
    label = "Change the outputs of the subproject",
    desc = "Give the subproject at the cursor a row for each of its parts, under its row (`nest.outputs stems`), or one row again (`nest.outputs master`)",
    complete = function(): {string} return {"stems", "master"} end,
  }
)

-- Promote: a subproject becomes a view ---------------------------------------------------

--- The block at the cursor: the clip under it when it places a
--- subproject, else the block on the cursor's row; inside a subproject,
--- the block the window entered it through.
local function block_at_cursor(): types.Clip
  local here = paw.scope.nest()
  if here and here.clip then
    local ok, c = pcall(api.clip_get, here.clip) as (boolean, types.Clip)
    if ok and c and c.nest == here.id then
      return c
    end
  end
  local clip = paw.cursor.clip()
  if clip then
    local c = api.clip_get(clip.id)
    if c.nest then
      return c
    end
  end
  local id = paw.cursor.part_id()
  local n = id and not songmaster.is(id) and api.nest_returned(id)
  return n and block_on(id, n) or nil
end

--- The next free id of the song's marks and regions, which share one
--- set of ids (`paw.marks`, `paw.regions`).
local function next_mark_id(p: types.Project): integer
  local id = 1
  for _, m in ipairs(p.marks) do
    id = math.max(id, m.id + 1)
  end
  for _, m in ipairs(p.regions) do
    id = math.max(id, m.id + 1)
  end
  return id
end

--- The mark at the other end of each mark that is one of the two of a span
--- (`Mark.pair`), by the id of the mark.
local function other_ends(marks: {types.Mark}): {integer: types.Mark}
  local by_id: {integer: types.Mark} = {}
  for _, m in ipairs(marks) do
    by_id[m.id] = m
  end
  local out: {integer: types.Mark} = {}
  for _, m in ipairs(marks) do
    local other = by_id[m.pair]
    if other and other.pair == m.id then
      out[m.id] = other
    end
  end
  return out
end

--- Give the marks `moved` the new ids of the other ends of their spans.
local function pair_again(moved: {types.Mark}, ids: {integer: integer})
  for _, m in ipairs(moved) do
    m.pair = ids[m.pair]
  end
end

--- Bring the marks, the regions and the key changes of subproject `n`
--- back to the song, as `:nest.promote` does: each one whose beat plus
--- `zero` is in `from..to` of the song, a region or a span cut at `to`. A mark keeps
--- its fields, but a lowercase letter that the song has goes, and a held
--- time becomes a time of the song. Part of the caller's undo step.
--- Returns how many marks and regions came back, and the letters that went.
local function markings_back(n: types.Nest, zero: number, from: number, to: number): integer, {string}
  local p = api.project_get()
  local id = next_mark_id(p)
  local taken: {string: boolean} = {}
  for _, m in ipairs(p.marks) do
    if m.letter then
      taken[m.letter] = true
    end
  end
  local function fits(beat: number): boolean
    return beat + zero >= from - 1e-9 and beat + zero < to
  end
  local count, gone: integer, {string} = 0, {}
  local others = other_ends(n.marks or {})
  local ids: {integer: integer} = {}
  local back: {types.Mark} = {}
  for _, m in ipairs(n.marks or {}) do
    local other = others[m.id]
    local ends = other and other.beat < m.beat
    if fits(ends and other.beat or m.beat) then
      local at = ends and math.min(m.beat + zero, to) or m.beat + zero
      local letter = m.letter
      if letter and taken[letter] then
        gone[#gone + 1], letter = letter, nil
      elseif letter then
        taken[letter] = true
      end
      back[#back + 1] = {
        id = id,
        beat = at,
        name = m.name,
        letter = letter,
        part = m.part,
        color = m.color,
        note = m.note,
        kind = m.kind,
        seconds = m.seconds and api.tempo_seconds(at),
        pair = m.pair,
        meta = m.meta,
      }
      p.marks[#p.marks + 1], ids[m.id] = back[#back], id
      id, count = id + 1, count + 1
    end
  end
  pair_again(back, ids)
  for _, g in ipairs(n.regions or {}) do
    if fits(g.beat) then
      local at = g.beat + zero
      p.regions[#p.regions + 1] = {
        id = id, beat = at, length = math.min(g.length, to - at), name = g.name, color = g.color, key = g.key
      }
      id, count = id + 1, count + 1
    end
  end
  for _, k in ipairs(n.key_changes or {}) do
    if fits(k.beat) then
      p.key_changes[#p.key_changes + 1] = {beat = k.beat + zero, key = k.key}
    end
  end
  api.project_set({marks = p.marks, regions = p.regions, key_changes = p.key_changes} as types.ProjectChanges)
  return count, gone
end

--- A region over `from..to` of the song named `name`: the one there, or a new one.
local function region_over(from: number, to: number, name: string): RegionsModule.Region
  for _, m in ipairs(paw.regions.list()) do
    if math.abs(m.beat - from) < 1e-9 and math.abs(m.beat + m.length - to) < 1e-9 then
      return m
    end
  end
  return paw.regions.add(from, to - from, name)
end

--- Write the own tempo of subproject `n` into the song's map over its block
--- `c` (a block of the song), and the song's tempo back after it, so that
--- the sound and the beats stay: the block then lasts its beats of the
--- subproject, and the song after it moves by what that changes. The
--- subproject then follows the song's tempo. Part of the caller's undo
--- step. Returns the words of the message.
local function tempo_into_song(c: types.Clip, n: types.Nest): string
  local own = paw.scope.nest_time({c.id})
  local offset = c.offset or 0
  local finish = c.start + c.length
  local span = own:nest_beat(finish) - offset
  local back = api.tempo_at(finish)
  -- The song after the block keeps its seconds: it moves by the beats the
  -- block gains or loses.
  local moved = span - c.length
  if math.abs(moved) > 1e-9 then
    shift_after(nil, finish, moved)
  end
  local to = c.start + span
  local tempos: {types.TempoPoint} = {}
  for _, t in ipairs(api.tempo_points().tempos) do
    if t.beat < c.start - 1e-9 or t.beat > to + 1e-9 then
      tempos[#tempos + 1] = t
    end
  end
  -- The tempo in effect where the block starts, then its changes inside.
  local ramp = false
  for _, p in ipairs(n.tempo.points) do
    if p.beat <= offset + 1e-9 then
      ramp = p.ramp
    elseif p.beat < offset + span - 1e-9 then
      tempos[#tempos + 1] = {beat = c.start + p.beat - offset, bpm = p.bpm, ramp = p.ramp}
    end
  end
  tempos[#tempos + 1] = {beat = c.start, bpm = own:tempo(offset), ramp = ramp}
  tempos[#tempos + 1] = {beat = to, bpm = back, ramp = false}
  table.sort(tempos, function(a: types.TempoPoint, b: types.TempoPoint): boolean return a.beat < b.beat end)
  api.tempo_set_points(tempos, api.tempo_points().signatures)
  api.nest_set(n.id, {tempo = {mode = "follow"}} as types.Nest)
  local bpms: {string} = {}
  for _, p in ipairs(n.tempo.points) do
    bpms[#bpms + 1] = string.format("%g", p.bpm)
  end
  return string.format(
    "its own tempo, %s bpm, in the song's map over %s, and %g bpm back after it",
    table.concat(bpms, " to "),
    bars_text(c.start, to, true),
    back
  )
end

--- Promote the subproject of block `clip` to a view, as `:nest.promote`
--- does: its parts come back in a group named after it at the place of
--- its return row (`paw.api.nest_promote`); its regions come back as
--- children of a region named after it over the block (made if there is
--- none); its own meter goes into the song's map over the block; and the
--- window that was inside it is now inside a view of the group's parts
--- over the region's time, at the same place. With `deep`, the
--- subprojects inside it too. Call it in one undo step. Returns the message.
function M.promote(clip: integer, deep?: boolean): string
  local c = api.clip_get(clip)
  local n = c and c.nest and M.get(c.nest)
  if not n then
    error("not a block of a subproject: put the cursor on one", 0)
  end
  local old_name = n.name
  local inside = paw.scope.nest()
  local was_inside = inside and inside.id == n.id
  local part, beat = paw.cursor.part_id(), paw.cursor.beat
  -- Per part: the row that each of its parts plays on.
  local row_of: {integer: integer} = {}
  for _, b in ipairs(M.blocks(n.id)) do
    local t = stem_of(b.clip)
    if t then
      row_of[t] = b.row
    end
  end
  -- Other blocks play it too: this block gets a copy of its own to promote.
  local still = other_places(c)
  if still then
    -- The copy goes in this step: the group takes the subproject's name.
    local copy = api.nest_unique(clip)
    api.nest_set(copy, {name = old_name} as types.Nest)
    c = api.clip_get(clip)
    n = M.get(copy)
  end
  -- Its own tempo, into the song's map over the block, from the song's
  -- time (the song moves after the block).
  local tempo_words: string = nil
  if n.tempo and n.tempo.mode == "own" then
    paw.scope.widen(true)
    tempo_words = tempo_into_song(c, n)
  end
  local r = api.nest_promote(clip)
  -- Its meter, where the song plays it.
  local own = n.meter and n.meter.mode == "own" and n.meter.changes and n.meter.changes[1]
  local wrote = false
  if own then
    local num, den = api.tempo_signature(r.from)
    if not (num == own.num and den == own.den) then
      paw.scope.through({}, function() write_meter(r.from, r.to, own.num, own.den) end)
      wrote = true
    end
  end
  -- The bars of the message, with its meter in the song's map.
  local where = bars_text(r.from, r.to, true)
  -- Its regions, inside a region named after it.
  local parent = region_over(r.from, r.to, n.name)
  -- Its key, when it has one of its own (`meta.key`), on that region: the
  -- region is a key over its time for harmony (paw/harmony.tl).
  local key = n.meta and n.meta.key
  local keyed = false
  if key is string and key ~= "" and key ~= api.project_get().key then
    paw.regions.set(parent.id, {key = key})
    keyed = true
  end
  local regions, gone = markings_back(n, r.zero, r.from, r.to)
  -- The view that takes its place: the group's parts over the region's
  -- time; per part, the rows.
  local parts: {integer} = {r.group}
  for _, id in ipairs(r.parts) do
    parts[#parts + 1] = id
  end
  paw.scope.widen(true)
  paw.scope.enter({kind = "range", parts = parts, from = parent.beat, to = parent.beat + parent.length})
  paw.scope.name(n.name)
  if was_inside and not r.group then
    -- Its clips went back to the rows: the cursor on the row of its part.
    part = row_of[part] or r.parts[1]
  end
  if was_inside then
    paw.cursor.set_part(part)
    paw.cursor.set_beat(beat + r.zero)
  else
    paw.cursor.set_part(parts[1])
    paw.cursor.set_beat(r.from)
  end
  local words: {string} = {}
  if r.group then
    words[1] = string.format(
      "promoted %s: %d part%s in the group %s, %s", n.name, #r.parts, #r.parts == 1 and "" or "s", n.name, where
    )
  else
    words[1] = string.format(
      "promoted %s: its clips back on %d row%s, %s", n.name, #r.parts, #r.parts == 1 and "" or "s", where
    )
  end
  if regions > 0 then
    words[#words + 1] = string.format("%d regions inside the region %s", regions, n.name)
  end
  if keyed then
    words[#words + 1] = string.format("the region %s is in %s", n.name, key as string)
  end
  if #gone > 0 then
    words[#words + 1] = string.format(
      "the song has the letter%s %s: %s marks lost %s",
      #gone == 1 and "" or "s",
      table.concat(gone, ", "),
      n.name,
      #gone == 1 and "it" or "them"
    )
  end
  if wrote then
    words[#words + 1] = string.format("%d/%d in the song's map", own.num, own.den)
  end
  if tempo_words then
    words[#words + 1] = tempo_words
  end
  if #r.combined > 0 then
    words[#words + 1] = "its master's and its row's lanes made one: " .. table.concat(r.combined, ", ")
  end
  if still then
    words[#words + 1] = string.format("%s still plays at %s", old_name, still)
  end
  -- The subprojects inside it, with `!`.
  if deep then
    for _, id in ipairs(r.parts) do
      for _, inner in ipairs(clip_list(id)) do
        if inner.nest and not stem_of(inner) then
          local ok, said = pcall(M.promote, inner.id, true) as (boolean, string)
          words[#words + 1] = ok and said or (n.name .. " keeps a subproject: " .. tostring(said))
        end
      end
    end
  end
  return table.concat(words, "; ")
end

for _, bang in ipairs({"", "!"}) do
  command.define(
    "nest.promote" .. bang,
    function(): contracts.CommandResult
      local c = block_at_cursor()
      if not c then
        error("not on a block of a subproject: put the cursor on one", 0)
      end
      paw.notify(M.promote(c.id, bang == "!"))
    end,
    {
      label = "Promote the subproject to a view",
      desc = bang == ""
        and "Promote the subproject at the cursor to a view: its parts come back into the song in a group named after it, and a view of them takes its place" or "Promote the subproject at the cursor to a view, and the subprojects inside it too",
    }
  )
end

-- Its own time, and a block of its own ----------------------------------------------------

--- The tempo that a subproject plays at in its block `c`, from its beat 0,
--- as a tempo of its own keeps it: the sound does not change when it
--- starts to keep it. A block inside a subproject with its own tempo plays
--- at that tempo, and each other block at the song's.
local function tempo_in(c: types.Clip, length: number): {types.TempoChange}
  local placed, path = pcall(api.block_path, c.id) as (boolean, {integer})
  local own = placed and paw.scope.nest_time(path)
  local zero = own and 0 or placed and api.nest_song_beat(path, 0) or c.start - (c.offset or 0)
  local points: {types.TempoChange} = {{beat = 0, bpm = own and own:tempo(0) or api.tempo_at(zero), ramp = false}}
  for _, t in ipairs((own and own:points() or api.tempo_points()).tempos) do
    if t.beat <= zero + 1e-9 then
      points[1].ramp = t.ramp
    elseif t.beat < zero + length - 1e-9 then
      points[#points + 1] = {beat = t.beat - zero, bpm = t.bpm, ramp = t.ramp}
    end
  end
  return points
end

--- Give subproject `nest` a tempo of its own (`own`: the song's over its
--- first block, or `bpm` throughout) or the song's again (`follow`), as
--- `:nest.time` does. Its blocks keep their start; their length in the
--- song follows. Call it in one undo step. Returns the message.
function M.set_time(nest: integer, how: string, bpm?: number): string
  local n = M.get(nest)
  if not n then
    error("no subproject " .. tostring(nest), 0)
  end
  if how == "follow" then
    if n.tempo.mode ~= "own" then
      error(n.name .. " follows the song's tempo already", 0)
    end
    api.nest_set(nest, {tempo = {mode = "follow"}} as types.Nest)
    return n.name .. " follows the song's tempo again: a tempo change of the song changes it"
  elseif how ~= "own" then
    error("nest.time takes own or follow, not " .. tostring(how), 0)
  end
  if bpm and not (bpm >= 1 and bpm <= 999) then
    error(string.format("a tempo is from 1 to 999 bpm, not %s", tostring(bpm)), 0)
  end
  local points: {types.TempoChange}
  if bpm then
    points = {{beat = 0, bpm = bpm, ramp = false}}
  else
    local first = M.blocks(nest)[1]
    points = first and tempo_in(first.clip, n.length) or {{beat = 0, bpm = api.tempo_at(0), ramp = false}}
  end
  api.nest_set(nest, {tempo = {mode = "own", points = points}} as types.Nest)
  return string.format(
    "%s has its own tempo, %g bpm: a tempo change of the song leaves it as it is, and its blocks last its seconds",
    n.name,
    points[1].bpm
  )
end

--- Give subproject `nest` a meter of its own (`6/8`), with the song's map
--- as it is (polymeter), or the song's meter again (`follow`), as
--- `:nest.meter` does. Returns the message.
function M.set_meter(nest: integer, meter: string): string
  local n = M.get(nest)
  if not n then
    error("no subproject " .. tostring(nest), 0)
  end
  if meter == "follow" then
    api.nest_set(nest, {meter = {mode = "follow"}} as types.Nest)
    return n.name .. " follows the song's meter"
  end
  local num, den = (meter or ""):match("^(%d+)/(%d+)$")
  local a, b = math.tointeger(tonumber(num)), math.tointeger(tonumber(den))
  if not (a and b and a >= 1 and a <= 64 and (b == 1 or b == 2 or b == 4 or b == 8 or b == 16 or b == 32)) then
    error("nest.meter takes a meter (6/8) or follow, not " .. tostring(meter), 0)
  end
  api.nest_set(nest, {meter = {mode = "own", changes = {{beat = 0, num = a, den = b}}}} as types.Nest)
  return string.format("%s in %d/%d of its own; the song's meter stays as it is", n.name, a, b)
end

--- The subproject at the cursor: the one the window is in, else the one of
--- the block at the cursor.
local function nest_here(): integer
  local here = paw.scope.nest()
  if here then
    return here.id
  end
  local c = block_at_cursor()
  if not c then
    error("not in a subproject or on a block of one", 0)
  end
  return c.nest
end

command.define(
  "nest.time",
  function(ctx: contracts.CommandContext): contracts.CommandResult
    local how = tostring(ctx.args[1] or "")
    local bpm = ctx.args[2] and tonumber(ctx.args[2]) or nil
    if ctx.args[2] and not bpm then
      error("a tempo is a number of bpm, not " .. tostring(ctx.args[2]), 0)
    end
    paw.notify(M.set_time(nest_here(), how, bpm))
  end,
  {
    label = "Give the subproject its own tempo, or the song's",
    desc = "Give the subproject at the cursor its own tempo (`nest.time own`, or `nest.time own 90`): the song's tempo no longer changes it; or the song's again (`nest.time follow`)",
    complete = function(): {string} return {"own", "follow"} end,
  }
)

command.define(
  "nest.meter",
  function(ctx: contracts.CommandContext): contracts.CommandResult
    paw.notify(M.set_meter(nest_here(), tostring(ctx.args[1] or "")))
  end,
  {
    label = "Give the subproject its own meter, or the song's",
    desc = "Give the subproject at the cursor a meter of its own with the song's meter as it is (`nest.meter 6/8`), or the song's meter again (`nest.meter follow`)",
    complete = function(): {string} return {"follow", "6/8", "3/4", "4/4", "7/8"} end,
  }
)

--- Make the block `clip` a subproject of its own, as `:nest.unique` does:
--- a copy of its subproject that only this block plays; the others keep
--- the subproject. A window inside it through this block goes inside the
--- copy. Call it in one undo step. Returns the message.
function M.unique(clip: integer): string
  local c = api.clip_get(clip)
  local n = c and c.nest and M.get(c.nest)
  if not n then
    error("not a block of a subproject: put the cursor on one", 0)
  end
  local still = other_places(c)
  local here = paw.scope.nest()
  local copy = api.nest_unique(clip)
  local made = M.get(copy)
  if here and here.clip == clip then
    paw.scope.widen(true)
    paw.scope.enter({kind = "nest", id = copy, clip = clip})
  end
  return string.format(
    "%s: the block at bar %d is a subproject of its own; %s still plays at %s",
    made.name,
    api.tempo_bar_of(c.start) + 1,
    n.name,
    still
  )
end

command.define(
  "nest.unique",
  function(): contracts.CommandResult
    local c = block_at_cursor()
    if not c then
      error("not on a block of a subproject: put the cursor on one", 0)
    end
    paw.notify(M.unique(c.id))
  end,
  {
    label = "Make the block a subproject of its own",
    desc = "Make the block at the cursor a subproject of its own: an edit inside it then changes this block only, and the other blocks keep the subproject",
  }
)

-- Save a view: <Space>zw per part, <Space>zW with a row of its own ----------------------

--- The meter of the window's time from `from` to `to` (its beats): the
--- meter at `from` and its changes inside, from beat 0, as a subproject
--- keeps it. Inside a subproject with its own time, its own map; else
--- the song's map, from the window's origin.
local function meter_over(from: number, to: number): types.NestMeter
  local own = paw.time.own()
  local origin = own and 0 or paw.time.origin()
  local points = own and own:points() or api.tempo_points()
  local a, b = from + origin, to + origin
  local num, den = paw.time.signature_at(from)
  local changes: {types.SigChange} = {{beat = 0, num = num, den = den}}
  for _, s in ipairs(points.signatures) do
    if s.beat > a + 1e-9 and s.beat < b - 1e-9 then
      changes[#changes + 1] = {beat = s.beat - a, num = s.num, den = s.den}
    end
  end
  return {mode = "own", changes = changes}
end

--- The name a saved view takes when none is given: the view's, else its
--- region's, else `fallback`, else `Subproject N`.
local function view_name(s: contracts.Scope, fallback?: string): string
  if s.name and s.name ~= "" then
    return s.name
  end
  if s.kind == "region" and paw.regions then
    local m = paw.regions.find({id = s.id})
    if m then
      return m.name
    end
  end
  return fallback or ("Subproject " .. (#api.nest_list() + 1))
end

--- The time of the parts when a view has none: from 0 to the end of
--- their last clip.
local function extent(parts: {integer}): number
  local to = 0.0
  for _, id in ipairs(parts) do
    for _, c in ipairs(clip_list(id)) do
      to = math.max(to, c.start + c.length)
    end
  end
  return to
end

--- Move the marks, the regions and the key changes strictly inside
--- `from..to` of the window's time into subproject `nest`, from its beat 0.
--- A region over the whole time stays. A held time moves with the start.
--- Returns how many moved.
local function move_markings(nest: integer, from: number, to: number): integer
  local p = api.project_get()
  local function inside(beat: number): boolean
    return beat >= from - 1e-9 and beat < to - 1e-9
  end
  local function is_range(g: types.Region): boolean
    return math.abs(g.beat - from) < 1e-9 and math.abs(g.beat + g.length - to) < 1e-9
  end
  local start = api.tempo_seconds(from)
  local song: types.Project = {marks = {}, regions = {}, key_changes = {}}
  local moved: types.Nest = {marks = {}, regions = {}, key_changes = {}}
  local others = other_ends(p.marks)
  local ids: {integer: integer} = {}
  local function goes(m: types.Mark): boolean
    local other = others[m.id]
    if other then
      return inside(math.min(m.beat, other.beat)) and math.max(m.beat, other.beat) <= to + 1e-9
    end
    return inside(m.beat)
  end
  local going: {boolean} = {}
  for i, m in ipairs(p.marks) do
    going[i] = goes(m)
  end
  for i, m in ipairs(p.marks) do
    if going[i] then
      m.beat, m.seconds = m.beat - from, m.seconds and m.seconds - start
      ids[m.id] = #moved.marks + #moved.regions + 1
      m.id = ids[m.id]
      moved.marks[#moved.marks + 1] = m
    else
      song.marks[#song.marks + 1] = m
    end
  end
  pair_again(moved.marks, ids)
  for _, g in ipairs(p.regions) do
    if inside(g.beat) and g.beat + g.length <= to + 1e-9 and not is_range(g) then
      g.beat, g.id = g.beat - from, #moved.marks + #moved.regions + 1
      moved.regions[#moved.regions + 1] = g
    else
      song.regions[#song.regions + 1] = g
    end
  end
  for _, k in ipairs(p.key_changes) do
    if inside(k.beat) then
      k.beat = k.beat - from
      moved.key_changes[#moved.key_changes + 1] = k
    else
      song.key_changes[#song.key_changes + 1] = k
    end
  end
  local count = #moved.marks + #moved.regions + #moved.key_changes
  if count == 0 then
    return 0
  end
  api.project_set({marks = song.marks, regions = song.regions, key_changes = song.key_changes} as types.ProjectChanges)
  api.nest_set(nest, moved)
  return count
end

--- The names of `ids` as a message lists them: "Piano and Pad", "Kick,
--- Snare and Bass", or "8 parts" when there are more than three.
local function names_text(ids: {integer}): string
  if #ids > 3 then
    return #ids .. " parts"
  end
  local names: {string} = {}
  for i, id in ipairs(ids) do
    names[i] = name_of(id)
  end
  if #names == 1 then
    return names[1]
  end
  return util.listed(names, #names)
end

--- The buses of `ids` as a message names them: "the Drums bus and the
--- Keys bus".
local function buses_text(ids: {integer}): string
  local names: {string} = {}
  for i, id in ipairs(ids) do
    names[i] = "the " .. name_of(id) .. " bus"
  end
  if #names == 1 then
    return names[1]
  end
  return util.listed(names, #names)
end

--- What `:scope.write!` says about where its return row plays, or nil
--- when it plays where the parts played and that is not a group. `view`
--- is the view's parts: the group part of a view whose parts all moved
--- is the return row.
local function route_words(saved: types.NestSaved, view: {integer}, name: string, span: string, stems: boolean): string
  for _, id in ipairs(view) do
    if id == saved.row then
      return string.format("the group part %s is its row now, so it plays as before", name_of(id))
    end
  end
  if saved.group then
    return string.format("its row is in the group %s, so it plays as before", name_of(saved.group))
  end
  if #saved.buses == 0 then
    return nil
  end
  local buses = buses_text(saved.buses)
  if stems then
    return string.format("a stem row for each part, so %s still process %s", buses, span)
  end
  local one = #saved.buses == 1
  return string.format(
    "%s no longer process%s %s: `:scope.write! %s stems` keeps %s",
    buses,
    one and "es" or "",
    span,
    name,
    one and "it" or "them"
  )
end

--- Save the window's view as a subproject, as `:scope.write` does: per
--- part, or with a row of its own (`own_row`, `:scope.write!`). The
--- view's clips move into the subproject (`paw.api.nest_save`); the rows
--- get its blocks. In a view with time, its marks and regions inside
--- move in, and a region over its time stays; a view with no time takes
--- none of them. The meter of the time is the subproject's own. With a
--- row of its own, no route of the song changes: the row plays where the
--- parts played, in their group; when they played into several buses, it
--- plays into the master, and `stems` gives a stem row for each part,
--- into its bus. Per part, the window stays in the view; with a row of
--- its own, it is inside the subproject at the same place. Call it in one
--- undo step. Returns the message.
function M.save(name?: string, own_row?: boolean, stems?: boolean): string
  local s = paw.scope.current()
  if not s then
    error("the window shows the whole song: enter a view first, for example `znar` on a region", 0)
  end
  if s.kind == "nest" then
    error("this is a subproject already: `:nest.promote` makes it a view", 0)
  end
  local parts = paw.scope.parts()
  local from, to = paw.scope.span()
  local timed = from ~= nil
  local meter: types.NestMeter = {mode = "follow"}
  if timed then
    meter = meter_over(from, to)
  else
    from, to = 0, extent(parts)
  end
  if not (to > from) then
    error("the view has no time to save", 0)
  end
  name = name and name:match("^%s*(.-)%s*$") or ""
  -- A name has no slash; a word with one is a path (a folder).
  if name:find("/", 1, true) then
    error(
      string.format(
        "%s is a path: a subproject's name has no `/`; `:export project %s` writes a project folder", name, name
      ),
      0
    )
  end
  if name == "" then
    name = view_name(s)
  end
  local part, beat = paw.cursor.part_id(), paw.cursor.beat
  local saved = api.nest_save({name = name, parts = parts, from = from, to = to, meter = meter, own_row = own_row})
  if own_row then
    api.clip_add(saved.row, {nest = saved.nest, start = from} as types.ClipOptions)
    if stems and #saved.buses > 0 then
      M.outputs(saved.nest, saved.row, "stems")
    end
  else
    for _, r in ipairs(saved.rows) do
      api.clip_add(
        r.row, {nest = saved.nest, start = from, length = to - from, play = {part = r.part}} as types.ClipOptions
      )
    end
  end
  -- The marks and regions of the song, when the view has a time of its
  -- own: a view with none (a group over the whole song) leaves them all in
  -- the song. A view inside a subproject keeps them there.
  local markings = (timed and not paw.scope.nest()) and move_markings(saved.nest, from, to) or 0
  local first = meter.changes and meter.changes[1]
  local span = bars_text(paw.time.song_beat(from), paw.time.song_beat(to), true)
  local signature = first and string.format(" (%d/%d)", first.num, first.den) or ""
  local words: {string} = {}
  if own_row then
    words[1] = string.format("made the subproject ⧉%s from %s, %s%s", name, names_text(saved.parts), span, signature)
    words[#words + 1] = route_words(saved, parts, name, span, stems)
  else
    words[1] = string.format(
      "nested %d part%s, %s, as %s%s", #saved.parts, #saved.parts == 1 and "" or "s", span, name, signature
    )
  end
  for _, change in ipairs(saved.changes) do
    words[#words + 1] = change
  end
  if markings > 0 then
    words[#words + 1] = string.format(
      "%d mark%s and region%s moved in", markings, markings == 1 and "" or "s", markings == 1 and "" or "s"
    )
  end
  if own_row then
    -- The view's parts went in: the window goes inside, at the same place,
    -- through its block (on the row, or on its first stem).
    local block = M.blocks(saved.nest)[1]
    paw.scope.widen()
    paw.scope.enter({kind = "nest", id = saved.nest, clip = block and block.clip.id})
    local inside = false
    for _, id in ipairs(saved.parts) do
      inside = inside or id == part
    end
    paw.cursor.set_part(inside and part or saved.parts[1])
    paw.cursor.set_beat(beat - from)
  end
  return table.concat(words, "; ")
end

-- Out of the song: a project folder of its own --------------------------------------------

--- The message of an export to `folder` (as typed) of `what`.
local function exported_words(what: string, folder: string, made: types.NestExported): string
  local words = {
    string.format(
      "wrote %s to %s: %d part%s%s",
      what,
      folder,
      made.parts,
      made.parts == 1 and "" or "s",
      made.media > 0 and string.format(", %d media file%s", made.media, made.media == 1 and "" or "s") or ""
    ),
  }
  for _, change in ipairs(made.changes) do
    words[#words + 1] = change
  end
  if #made.missing > 0 then
    words[#words + 1] = string.format(
      "%d media file%s missing: %s offline there too",
      #made.missing,
      #made.missing == 1 and " is" or "s are",
      #made.missing == 1 and "its clips are" or "their clips are"
    )
  end
  words[#words + 1] = "the song did not change"
  return table.concat(words, "; ")
end

--- `paw.api.song_export` (crates/paw-core/src/session/export.rs). The
--- declarations of `paw.api` get it when `tools/apidoc.lua` runs on a
--- binary that has it; until then this record names it.
local record SongExport
  song_export: function(dir: string): types.NestExported
end

--- Write subproject `nest` as a project folder of its own at `folder`
--- (`~/` is the home folder): its parts, its master, its marks and
--- regions, its tempo and meter as its first block plays them, and its
--- media copied in (`paw.api.nest_export`). The song does not change.
--- Returns the message.
function M.export(nest: integer, folder: string): string
  local n = M.get(nest)
  if not n then
    error("no subproject " .. tostring(nest), 0)
  end
  local made = api.nest_export(nest, util.expand_path(folder))
  return exported_words("the subproject " .. n.name, folder, made)
end

--- Write what the window shows as a project folder of its own at
--- `folder` (`~/` is the home folder), as `:export project <folder>/`
--- does. The whole song is a copy of the project with its media
--- (`paw.api.song_export`). A subproject is as `paw.nest.export` writes
--- it. A view is copies of its parts with their devices, their clips and
--- lanes in its time, the marks and regions inside, the tempo and meter
--- of its time, and the media (`paw.api.scope_export`). The song does not
--- change. Returns the message.
function M.write(folder: string): string
  local s = paw.scope.current()
  if not s then
    local made = (api as SongExport).song_export(util.expand_path(folder))
    return exported_words("the song", folder, made)
  end
  if s.kind == "nest" then
    return M.export(s.id as integer, folder)
  end
  local parts = paw.scope.parts()
  local from, to = paw.scope.span()
  if not from then
    from, to = 0, extent(parts)
  end
  local name = view_name(s, (folder:gsub("/+$", "")):match("([^/]+)$"))
  local made = api.scope_export({name = name, parts = parts, from = from, to = to}, util.expand_path(folder))
  return exported_words("the view " .. name, folder, made)
end

for _, bang in ipairs({"", "!"}) do
  command.define(
    "scope.write" .. bang,
    function(ctx: contracts.CommandContext): contracts.CommandResult
      local words: {string} = {}
      for _, word in ipairs(ctx.args as {string}) do
        words[#words + 1] = tostring(word)
      end
      local text = table.concat(words, " ")
      -- `stems` as the last word of `:scope.write!` keeps the buses.
      local stems = bang == "!" and words[#words] == "stems"
      if stems then
        text = table.concat(words, " ", 1, #words - 1)
      end
      paw.notify(M.save(text, bang == "!", stems))
    end,
    {
      label = bang == "" and "Save the view as a subproject, per part"
        or "Save the view as a subproject with its own row",
      desc = bang == ""
        and "Save this window's view as a subproject: its clips move in, and the rows they came from play them through their own devices (`scope.write Bridge`)" or "Save this window's view as a subproject with its own row: its parts, their devices and lanes go in, and one row plays its mix where the parts played (`scope.write! Bridge`); `stems` gives a row for each part when they played into several buses (`scope.write! Bridge stems`)",
    }
  )
end

-- Into the song: a project folder as a subproject -----------------------------------------

local tilde = util.tilde

--- Bring the project folder `folder` (`~/` is the home folder) into the
--- song as a subproject, as `:import <folder>` does: a subproject that
--- refers to the folder (`paw.api.nest_import`), on a row of its own below
--- the cursor's part with one block from the cursor's bar. It plays at
--- once. Its first edit, or `:nest.own`, makes it the song's own copy.
--- Call it in one undo step (a command is one). Returns the message.
function M.import(folder: string): string
  local id = api.nest_import(util.expand_path(folder))
  local n = M.get(id)
  local from = paw.time.bar_floor(paw.cursor.beat)
  local row, group = return_row(n.name, paw.cursor.part_id(), paw.scope.nest())
  api.clip_add(row.id, {nest = id, start = from} as types.ClipOptions)
  paw.cursor.set_part(row.id)
  local parts = #n.parts
  local message = string.format(
    "imported the subproject %s from %s at %s, on its own row%s: %d part%s; it refers to the folder until you edit it",
    n.name,
    tilde(folder),
    bars_text(from, from + 1e-3),
    group_words(group),
    parts,
    parts == 1 and "" or "s"
  )
  -- It follows the song's tempo: say so when the folder's was another.
  local kept = n.tempo.kept
  local bpm = kept and kept[1] and kept[1].bpm
  if bpm and math.abs(bpm - paw.time.tempo_at(from)) > 1e-6 then
    message = message
      .. string.format("; it plays at the song's tempo, `:nest.time own %g` gives it its own %g bpm", bpm, bpm)
  end
  return message
end

--- Make subproject `nest`, which refers to a project folder, the song's own
--- copy now, as `:nest.own` does: the subprojects that came with it too.
--- One undo step: `u` makes it refer to the folder again. Returns the
--- message.
function M.own(nest: integer): string
  local n = M.get(nest)
  if not n then
    error("no subproject " .. tostring(nest), 0)
  end
  local folder = api.nest_own(nest)
  return string.format("the subproject %s is now the song's own copy (was %s)", n.name, tilde(folder))
end

command.define(
  "nest.own",
  function(): contracts.CommandResult paw.notify(M.own(nest_here())) end,
  {
    label = "Make the subproject the song's own copy",
    desc = "Make the subproject at the cursor, which refers to a project folder (`import ~/lib/Ballad`), the song's own copy now; its first edit does it too",
  }
)

-- The first edit of a subproject that refers to a project folder.
events.on(
  kernel.nest_copied,
  function(e: kernel.NestCopied)
    paw.notify(
      string.format("the subproject %s is now the song's own copy (was %s)", e.name, tilde(tostring(e.origin)))
    )
  end
)

--- The song and the subproject that a path inside a song names
--- (`song/nests/Bridge`, or its `nest.toml`): the song's folder and the
--- subproject's id. Nil for any other path.
function M.song_of(path: string): string, integer
  local folder = (path:gsub("/nest%.toml$", ""):gsub("/+$", ""))
  local song = folder:match("^(.*)/nests/[^/]+$")
  if not song then
    return nil
  end
  local head = io.open(song .. "/project.toml")
  if not head then
    return nil
  end
  head:close()
  local file = io.open(folder .. "/nest.toml")
  if not file then
    return nil
  end
  local text = file:read("*a") as string
  file:close()
  local id = math.tointeger(tonumber(text:match("^id%s*=%s*(%d+)") or text:match("\nid%s*=%s*(%d+)")))
  if not id then
    return nil
  end
  return song, id
end

--- Open the song of `path`, a path inside a song (`song/nests/Bridge`, see
--- `song_of`), and enter that subproject in the window, as `:e` of the path
--- does. The song opens only when it is not open already; `opts` go to
--- `paw.loading.open`. Returns the message.
function M.open(path: string, opts?: LoadingModule.OpenOptions): string
  local song, id = M.song_of(path)
  if not song then
    error(path .. " is no subproject of a song", 0)
  end
  local current = api.project_get().path
  if not (current and (current:gsub("/project%.toml$", ""):gsub("/+$", "")) == song) then
    paw.loading.open(song, opts)
    -- `project.loaded` gives the windows the song's saved screen and no
    -- scope (paw/layout.tl). Send it now, so that it comes before the
    -- window enters the subproject and does not undo that.
    turn.flush()
  end
  local n = M.get(id)
  if not n then
    error(string.format("%s has no subproject %s: the song does not play it", song, path:match("([^/]+)/?$")), 0)
  end
  local first = M.blocks(id)[1]
  paw.scope.widen(true)
  paw.scope.enter({kind = "nest", id = id, clip = first and first.clip.id or nil})
  return string.format("opened %s inside the subproject %s: `zw` goes up to the song", tilde(song), n.name)
end

return M
