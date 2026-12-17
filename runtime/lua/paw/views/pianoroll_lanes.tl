local events = require("paw.events")
local util = require("paw.util")
local mouse = require("paw.mouse")
local timegrid = require("paw.timegrid")
local lanes = require("paw.editor.lanes")
local strip = require("paw.views.pianoroll_strip")
local velocity_kind = require("paw.editor.velocity")
local type types = require("paw.types")
local type objects = require("paw.objects")
local type contracts = require("paw.contracts")
local selections = require("paw.selection")
local type DrawModule = require("paw.draw")
local type EditModule = require("paw.edit")
local type Roll = require("paw.views.pianoroll")

local type Buf = contracts.Buf
local type Lane = contracts.EditorLane
local type Lanes = contracts.EditorLanes
local type Context = lanes.Context
local type PianoRoll = Roll.PianoRoll
local type Layer = Roll.Layer
local type Portion = contracts.NotePortion
local type Grab = Roll.Grab

local view = paw.ui.views:get("pianoroll") as PianoRoll

--- The lanes of the piano roll in its windows (`paw.editor.lanes`): the
--- focus of the keys among the rows of pitch and the lanes (`<C-w>j`
--- `<C-w>k`), the keys of the lane that has it, the picker of lanes
--- (`\l`), and the lanes as the roll draws them. A controller's lane takes
--- the keys of the curve editor (paw/views/curve.lua): the roll gives the
--- editor the lane's curve with the roll's time (`view:curve_window()`).
local record M
  state: function(): Lanes, objects.Clip
  focus_step: function(by: integer): boolean
  open_picker: function()
end

--- The lanes of the window of the roll that has the keys, and its clip.
function M.state(): Lanes, objects.Clip
  local clip = view:clip()
  if not clip then
    return nil
  end
  return view:lanes(clip), clip
end

local function say_focus(state: Lanes)
  local lane = lanes.focused(state)
  paw.notify(lane and "lane " .. lanes.label(lane) or "the notes")
end

--- Move the focus `by` lanes down (up when negative). Gives false when no
--- lane is there.
function M.focus_step(by: integer): boolean
  local state = M.state()
  if not (state and lanes.step(state, by)) then
    return false
  end
  say_focus(state)
  return true
end

--- What the curve editor keeps for each lane besides the roll's time
--- (the value of its cursor, its last plot), by the id of the lane's
--- curve window. A window that closes takes its entries with it.
local kept: {string: contracts.CurveState} = {}

local record WinClosed
  win: integer
end
local win_closed: events.Event<WinClosed> = events.event("win.closed")
events.on(
  win_closed,
  function(e: WinClosed)
    local prefix = "pianoroll:" .. e.win .. ":"
    for id in pairs(kept) do
      if id:sub(1, #prefix) == prefix then
        kept[id] = nil
      end
    end
  end
)

local type Field = number | contracts.CurveGeo

--- The state of the curve editor for a lane: its beat, scroll and zoom are
--- the roll's, in beats of the song, and its columns start at the clip
--- (`origin`); the rest is the lane's own.
local function curve_state(clip: objects.Clip, own: contracts.CurveState): contracts.CurveState
  local start = clip.start
  local fields = own as {string: Field}
  local mt: metatable<contracts.CurveState> = {
    __index = function(_: contracts.CurveState, key: string): Field
      if key == "beat" then
        return start + view:beat()
      elseif key == "left" then
        return start + view.scroll
      elseif key == "zoom" then
        return view:note_zoom()
      elseif key == "grid" then
        return view:grid_step()
      elseif key == "origin" then
        return start
      end
      return fields[key]
    end,
    __newindex = function(_: contracts.CurveState, key: string, value: Field)
      if key == "beat" then
        local tick = view:origin() + timegrid.tick(value as number - start)
        if tick ~= view.tick then
          view:set_tick(tick)
        end
      elseif key == "left" then
        view.scroll = value as number - start
      elseif key == "zoom" then
        if value ~= view:note_zoom() then
          view:set_note_zoom(value as number)
        end
      elseif key ~= "grid" and key ~= "origin" then
        fields[key] = value
      end
    end,
  }
  return setmetatable({} as contracts.CurveState, mt)
end

--- The lane with a curve that has the keys, the roll's clip and the
--- address of the curve.
local function focused_control(): Lane, objects.Clip, string
  local state, clip = M.state()
  local lane = state and lanes.focused(state)
  local kind = lane and lanes.kind(lane.kind)
  local uri = kind and kind.curve and kind.curve(lane, clip)
  if uri then
    return lane, clip, uri
  end
  return nil
end

view.curve_window = function(_: contracts.View): contracts.CurveWindow
  local lane, clip, uri = focused_control()
  local win = lane and paw.vzoom.window("pianoroll")
  if not win then
    return nil
  end
  local id = "pianoroll:" .. win.id .. ":" .. lanes.id(lane)
  kept[id] = kept[id] or {}
  return {id = id, uri = uri, state = curve_state(clip, kept[id])}
end

view.curve_uri = function(_: contracts.View, note?: boolean): string, string
  local state, clip = M.state()
  if not clip then
    return nil, "no clip in the piano roll"
  end
  local _, _, own = focused_control()
  if own and not note then
    return own
  end
  local lane = lanes.focused(state)
  if not (lane and strip.is_control(lane)) then
    lane = {kind = "cc", number = 1}
    for _, l in ipairs(state.list) do
      if strip.is_control(l) then
        lane = l
        break
      end
    end
  end
  local uri = strip.curve_of(lane, clip)
  if note then
    local n = view:note_at(view.pitch, view:beat())
    if not n then
      return nil, "no note under the cursor"
    end
    uri = uri .. "#key=" .. n.pitch
  end
  return uri
end

--- The controller with a move nearest before the cursor, of those the clip
--- has: its lane, or nil.
local function control_at_cursor(clip: objects.Clip): Lane
  local beat, best: number, types.Control = view:beat(), nil
  for _, c in ipairs(strip.all_controls(clip)) do
    local lane: Lane = {kind = c.type, number = c.type == "cc" and c.number or nil}
    if c.key == nil and strip.is_control(lane) and c.start <= beat + 1e-9 and (not best or c.start >= best.start) then
      best = c
    end
  end
  return best and {kind = best.type, number = best.type == "cc" and best.number or nil}
end

view.curve_lane = function(_: contracts.View): boolean, string
  local state, clip = M.state()
  if not clip then
    return false, "no clip in the piano roll"
  end
  local lane = control_at_cursor(clip) or {kind = "cc", number = 1}
  local at, new = lanes.add(state, lane)
  lanes.focus(state, at)
  paw.notify((new and "lane added: " or "lane ") .. lanes.label(lane))
  return true
end

--- In visual mode in the roll, the notes chosen in the clip, or nil.
local function chosen_notes(clip: objects.Clip): {types.Note}
  local set = paw.ui.focused == "pianoroll" and selections.get()
  if not (set and set.view == "pianoroll") or set.kind == "move" then
    return nil
  end
  if set.family == "objects" then
    return (paw.edit.roll.notes(clip, selections.span(set), selections.notes(set)))
  end
  local out: {types.Note} = {}
  selections.each(
    set,
    function(region: contracts.Region)
      for _, note in ipairs((paw.edit.roll.notes(clip, region))) do
        out[#out + 1] = note
      end
    end
  )
  return out
end

--- What the `Context` of each lane of the window shares, for a window
--- `width` columns of time wide on `clip`: the clip, the axis, the cursor,
--- the note under the cursor and the colors of the part.
local function shared_of(self: PianoRoll, clip: objects.Clip, width: integer): Context
  local g = self.geometry
  local info = clip:get()
  local cursor = self:beat()
  local note, place, portion = paw.roll_clips.note_in(self.pitch, cursor)
  return {
    clip = clip,
    info = info,
    portions = self:portions(),
    axis = g.axis,
    x = function(beat: number): integer return g.axis:x_of(beat) end,
    from = self.scroll,
    to = self.scroll + g.span,
    width = width,
    cursor = cursor,
    under_note = note,
    under_place = place,
    under_portion = portion,
    hue = paw.draw.hue(paw.draw.colour_of(info.part)),
  }
end

--- The `Context` of the lane `p` that `shared` gives, with no cells:
--- what a kind that describes its lane reads.
local function lane_context(shared: Context, p: lanes.Placed, focused: boolean): Context
  return setmetatable(
    {lane = p.lane, index = p.index, focused = focused, rows = p.rows} as Context,
    {__index = shared} as metatable<Context>
  )
end

--- The lanes under the notes for the painter of the kernel
--- (`paw.api.roll_paint`): each lane of `placed`, its cells on the screen
--- from the column `x` and the line `top`, `width` columns wide, and its
--- name in the column of names, `names` wide, over `tw` columns of time. A
--- lane of velocity also has the notes that visual mode chose in `clip`, a
--- controller lane the fields of `strip.kernel_lane`, and a lane of a kind
--- that describes it what the kind describes. Gives nil and why when the
--- kernel cannot draw a lane.
local function kernel_lanes(
  self: PianoRoll,
  clip: objects.Clip,
  placed: {lanes.Placed},
  names: integer,
  focused: boolean,
  x: integer,
  top: integer,
  width: integer,
  tw: integer
): {types.RollLane}, string
  local _, focus = lanes.focused(self:lanes(clip))
  local out: {types.RollLane} = {}
  local shared: Context
  for _, p in ipairs(placed) do
    local has = focused and focus == p.index
    local lane: types.RollLane = {
      kind = p.lane.kind,
      place = {x = x, y = top + p.top, w = width, h = p.rows},
      name = lanes.name_text(p.lane, names, has),
      focused = has,
    }
    if p.lane.kind == "velocity" then
      local chosen = chosen_notes(clip) or {}
      local ids: {integer} = {}
      for i, note in ipairs(chosen) do
        ids[i] = note.id
      end
      lane.chosen, lane.chosen_text = ids, velocity_kind.chosen_range(chosen)
    end
    local why = strip.kernel_lane(lane, p.lane, clip, has)
    if why then
      return nil, why
    end
    local kind = lanes.kind(p.lane.kind)
    if lanes.described(kind) then
      shared = shared or shared_of(self, clip, tw)
      local ctx = lane_context(shared, p, has)
      lane.along = kind.along and kind.along(ctx)
      lane.here = kind.here and kind.here(ctx)
    end
    out[#out + 1] = lane
  end
  return out
end

--- What each lane of a kind that describes it shows of the cursor after a
--- move of the cursor alone (`paw.api.roll_moved`), by its place among the
--- lanes of `placed`, over `tw` columns of time.
local function moved_lanes(
  self: PianoRoll, clip: objects.Clip, placed: {lanes.Placed}, focused: boolean, tw: integer
): {types.RollLaneMoved}
  local _, focus = lanes.focused(self:lanes(clip))
  local out: {types.RollLaneMoved} = {}
  local shared: Context
  for i, p in ipairs(placed) do
    local kind = lanes.kind(p.lane.kind)
    if kind and kind.here then
      shared = shared or shared_of(self, clip, tw)
      out[#out + 1] = {lane = i, here = kind.here(lane_context(shared, p, focused and focus == p.index))}
    end
  end
  return out
end

--- The lanes under the notes, drawn by the lane host (`paw.editor.lanes`),
--- and what a drag on a lane is about to do. When the kernel `painted`
--- the lanes, their hit regions, and the lanes of `left` (their places)
--- that it did not draw.
local function draw(
  self: PianoRoll, buf: Buf, L: Layer, lines: {DrawModule.RulerLine}, painted: boolean, left: {integer}
)
  local g = self.geometry
  local placed = g.lanes or {}
  if #placed > 0 then
    local _, focus = lanes.focused(self:lanes(L.clip))
    local frame: lanes.Frame = {
      placed = placed, top = g.head + g.lines, names = g.keys, focus = focus or 0, focused = L.focused
    }
    if painted then
      lanes.hits(buf, frame)
    end
    local only: {integer: boolean}
    if painted and left and #left > 0 then
      only = {}
      for _, i in ipairs(left) do
        only[i] = true
      end
    end
    if not painted or only or paw.ui.can_picture(true) then
      local shared = shared_of(self, L.clip, L.width)
      shared.lines = lines
      shared.chosen = chosen_notes(L.clip)
      shared.played = self.stack_host
        and function(portion: Portion): {types.RollChange} return self.stack_host.velocities(self, portion) end
      frame.shared = shared
    end
    if painted and frame.shared then
      lanes.pictures(buf, frame)
    end
    if not painted or only then
      lanes.paint(buf, frame, only)
    end
  end
  local gesture = mouse.gesture() as Grab
  if gesture and gesture.strip then
    gesture.strip(self, buf)
  end
end

--- The notes of the clip under the cursor that start where its note
--- under the cursor starts, lowest first, and that note.
local function chord_at(): {paw.roll_clips.Note}, paw.roll_clips.Note
  local _, place, portion = view:note_at(view.pitch, view:beat())
  if not place then
    return nil
  end
  local note: paw.roll_clips.Note
  for _, n in ipairs(view:ordered()) do
    if n.clip == portion.id and n.place == place then
      note = n
    end
  end
  local out: {paw.roll_clips.Note} = {}
  for _, n in ipairs(view:ordered()) do
    if note and n.clip == note.clip and math.abs(n.start - note.start) < 1e-9 then
      out[#out + 1] = n
    end
  end
  table.sort(out, function(a: paw.roll_clips.Note, b: paw.roll_clips.Note): boolean return a.pitch < b.pitch end)
  return note and out, note
end

--- `K` in the velocity lane: the note under the cursor and how hard it
--- plays, and each note of its chord.
local function describe_velocity(): contracts.Description
  local chord, note = chord_at()
  if not chord then
    return {only = true, title = "Velocity", "  no note at the cursor: `l` goes to the next note"}
  end
  local lines: contracts.Description = {only = true, title = "Velocity"}
  lines[#lines + 1] = string.format("  %s plays at %d of 127", paw.music.name(note.pitch), note.velocity)
  if #chord > 1 then
    lines[#lines + 1] = string.format("  a chord of %d notes:", #chord)
    for _, n in ipairs(chord) do
      local mark = n.pitch == note.pitch and "▸" or " "
      lines[#lines + 1] = string.format("  %s %s %d", mark, paw.music.name(n.pitch), n.velocity)
    end
  end
  return lines
end

--- `K` in a controller lane: the controller, the value at the cursor and
--- whether a point is there, and how many moves the clip has of it.
local function describe_control(lane: Lane, clip: objects.Clip): contracts.Description
  local t = paw.curves.target(strip.curve_of(lane, clip))
  local lines: contracts.Description = {only = true, title = lanes.label(lane)}
  if not t then
    return lines
  end
  local beat = clip.start + view:beat()
  local points = t.points()
  local value = paw.curves.value_at(points, beat)
  local here = false
  for _, q in ipairs(points) do
    here = here or math.abs(q.beat - beat) < 1e-6
  end
  lines[#lines + 1] = value and string.format("  %s at %s", t.format(value), paw.time.format(beat))
    or string.format("  no move before %s", paw.time.format(beat))
  lines[#lines + 1] = here and "  a point at the cursor: `+` `-` change it, `x` removes it"
    or "  no point at the cursor: `o` adds one"
  lines[#lines + 1] = string.format("  %d moves in the clip", #points)
  return lines
end

local function describe(_: PianoRoll): contracts.Description
  local state, clip = M.state()
  local lane = state and lanes.focused(state)
  if not lane then
    return nil
  end
  if lane.kind == "velocity" then
    return describe_velocity()
  end
  local kind = lanes.kind(lane.kind)
  if kind and kind.describe then
    return kind.describe(lane, clip)
  end
  if strip.is_control(lane) then
    return describe_control(lane, clip)
  end
  return {only = true, title = lanes.label(lane), "  " .. lanes.label(lane) .. " of " .. clip:get().name}
end

local function scopes(_: PianoRoll): {string}
  local state = M.state()
  local lane = state and lanes.focused(state)
  if not lane then
    return {}
  end
  local kind = lanes.kind(lane.kind)
  local out = {"pianoroll.lane", kind and kind.scope or nil}
  if kind and kind.curve and kind.scope ~= "curve" then
    out[#out + 1] = "curve"
  end
  return out
end

local function grid(_: PianoRoll): contracts.Grid
  if focused_control() then
    return paw.ui.views:get("curve").grid
  end
  return nil
end

view.lane_host = {
  draw = draw, kernel = kernel_lanes, moved = moved_lanes, scopes = scopes, describe = describe, grid = grid
}

--- Show or hide the lanes, by name or number: velocity, each controller,
--- the pitch wheel, the pressure, the program, the takes. A lane that
--- shows is ticked; choosing it hides it.
function M.open_picker()
  local state, clip = M.state()
  if not state then
    return paw.notify("no clip open in the piano roll", "warn")
  end
  paw.pick.open(
    {
      title = "Lanes of the piano roll",
      items = lanes.choices(clip),
      format = function(lane: Lane): string
        local mark = lanes.find(state, lane) and "[x] " or "[ ] "
        local kind = lanes.kind(lane.kind)
        local over = kind and kind.over == "note" and "  of the note at the cursor" or ""
        return mark .. lanes.label(lane) .. ((lane.number and not lane.param) and "  cc" .. lane.number or "") .. over
      end,
      on_choose = function(lane: Lane)
        local at = lanes.find(state, lane)
        if at then
          lanes.remove(state, at)
          paw.notify("lane removed: " .. lanes.label(lane))
        else
          lanes.focus(state, (lanes.add(state, lane)))
          paw.notify("lane added: " .. lanes.label(lane))
        end
      end,
    }
  )
end

paw.command(
  "roll.lanes",
  function() M.open_picker() end,
  {
    desc = "Show or hide the lanes under the piano roll: velocity, a controller by name or number, bend, pressure, program, takes",
  }
)

local map = paw.keymap.set
local motion = {motion = true}

map(
  "<localleader>l",
  "roll.lanes",
  {view = "pianoroll", desc = "Show or hide the lanes under the notes: velocity, controllers, takes"}
)
map(
  "<C-w>j",
  function(ctx: contracts.KeyContext)
    local state = M.state()
    local left = state and #state.list - (state.focus or 0) or 0
    if not (left > 0 and M.focus_step(math.min(ctx.count or 1, left))) then
      paw.commands.run("wincmd", {"j"})
    end
  end,
  {
    view = "pianoroll",
    mode = {"n", "x"},
    desc = "Focus the lane below the notes or this lane; from the last, the window below",
  }
)
map(
  "<C-w>k",
  function(ctx: contracts.KeyContext)
    local state = M.state()
    if not (state and (state.focus or 0) > 0 and M.focus_step(-math.min(ctx.count or 1, state.focus))) then
      paw.commands.run("wincmd", {"k"})
    end
  end,
  {view = "pianoroll", mode = {"n", "x"}, desc = "Focus the lane above, or the notes; from the notes, the window above"}
)

local function lmap(lhs: string, rhs: string | contracts.KeyFn, desc: string, opts?: paw.keymap.MapOptions)
  local o: paw.keymap.MapOptions = opts or {}
  o.view, o.desc = "pianoroll.lane", desc
  map(lhs, rhs, o)
end

local function step(by: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local state = M.state()
    if not state then
      return
    end
    local to = math.max(0, math.min(#state.list, (state.focus or 0) + by * (ctx.count or 1)))
    lanes.focus(state, to)
    say_focus(state)
  end
end
lmap("j", step(1), "The lane below", motion)
lmap("k", step(-1), "The lane above, or the notes from the first lane", motion)

local function resize(by: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local state = M.state()
    local _, at = lanes.focused(state)
    if not at then
      return
    end
    local g = view.geometry
    local rows = lanes.resize(state, at, by * (ctx.count or 1), g and g.head + g.lines + g.vel or 24)
    paw.notify(string.format("lane %s: %d rows", lanes.label(state.list[at]), rows))
  end
end
lmap("z+", resize(1), "The lane taller")
lmap("z-", resize(-1), "The lane shorter")
lmap(
  "<C-w>f",
  function()
    if focused_control() then
      paw.commands.run("curve.open", {"split"})
      return
    end
    paw.notify("this lane has no curve: `<C-w>f` opens the lane of a controller", "warn")
  end,
  "Open the lane's curve in a window of its own"
)

--- `]e` (`dir` 1) and `[e`: the lane with the keys shows the next or the
--- previous curve of its kind, which the window does not show yet.
local function next_curve(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local state, clip = M.state()
    local lane, at = lanes.focused(state)
    if not lane then
      return
    end
    local to = lanes.next_of(state, at, clip, dir * (ctx.count or 1))
    if not to then
      return paw.notify("no other curve of this kind: `\\l` lists the lanes", "warn")
    end
    lanes.replace(state, at, to)
    paw.notify("lane " .. lanes.label(to))
  end
end
lmap("]e", next_curve(1), "The next curve of the lane's kind in this lane")
lmap("[e", next_curve(-1), "The previous curve of the lane's kind in this lane")

--- The notes of the clips edited, in order, and the place among them of
--- the note under the cursor. With `range` (the roll's beats), only the
--- notes that sound in it.
local function notes_here(range?: paw.roll_clips.Range): {paw.roll_clips.Note}, integer
  local notes = range and paw.roll_clips.notes(range) or view:ordered()
  local _, place, portion = view:note_at(view.pitch, view:beat())
  if place then
    for i, n in ipairs(notes) do
      if n.clip == portion.id and n.place == place then
        return notes, i
      end
    end
  end
  return notes, nil
end

local function to(n: paw.roll_clips.Note)
  if n then
    view:set(n.pitch, n.start)
  end
end

--- The place in `notes` (in order) that `count` steps of `dir` from the
--- note at `at` give, or from the cursor at `beat` when `at` is nil.
local function step_from(notes: {paw.roll_clips.Note}, at: integer, beat: number, dir: integer, count: integer): integer
  for _ = 1, count do
    if at then
      at = at + dir
    else
      for i, n in ipairs(notes) do
        if (dir > 0 and n.start > beat + 1e-9 and not at) or (dir < 0 and n.start < beat - 1e-9) then
          at = i
        end
      end
    end
  end
  return at
end

--- Beats on each side of the cursor that `h` and `l` read first: the
--- notes that start there are in their order with no note left out.
local NEAR = 32

--- `h` `l`: the note before or after, the notes of a chord one by one.
--- The notes near the cursor serve when the note that the steps give
--- starts among them, so a step on a long clip reads few notes.
local function by_note(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local beat, count = view:beat(), ctx.count or 1
    local from = beat - NEAR
    local near, here = notes_here({from = from, to = beat + NEAR})
    local at = step_from(near, here, beat, dir, count)
    local sure = at and near[at] and near[at].start >= from and (not here or near[here].start >= from)
    local notes = near
    if not sure then
      local all, place = notes_here()
      notes, at = all, step_from(all, place, beat, dir, count)
    end
    to(at and notes[util.clamp(at, 1, math.max(1, #notes)) as integer])
  end
end

--- `w` `b`: the first note of the next start, or of the start before.
local function by_start(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local notes = view:ordered()
    local beat = view:beat()
    for _ = 1, ctx.count or 1 do
      local found: paw.roll_clips.Note
      for _, n in ipairs(notes) do
        if dir > 0 and n.start > beat + 1e-9 and not found then
          found = n
        elseif dir < 0 and n.start < beat - 1e-9 and (not found or n.start > found.start + 1e-9) then
          found = n
        end
      end
      if not found then
        break
      end
      beat = found.start
      to(found)
    end
  end
end

local function vmap(lhs: string, rhs: string | contracts.KeyFn, desc: string, opts?: paw.keymap.MapOptions)
  local o: paw.keymap.MapOptions = opts or {}
  o.view, o.desc = "pianoroll.lane.velocity", desc
  map(lhs, rhs, o)
end
vmap("h", by_note(-1), "The note before", motion)
vmap("l", by_note(1), "The note after", motion)
vmap("<Left>", by_note(-1), "The note before", motion)
vmap("<Right>", by_note(1), "The note after", motion)
vmap("w", by_start(1), "The next note that starts later", motion)
vmap("b", by_start(-1), "The note that starts before", motion)
vmap("e", by_start(1), "The next note that starts later", motion)

--- The clips the roll edits: the active one, or each when there are several.
local function editing(): EditModule.Target
  local portions = view:portions()
  return #portions > 1 and portions as EditModule.Target or view:clip() as EditModule.Target
end

local function louder(sign: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local by = sign * (ctx.count or 1)
    local velocity: integer
    if view:change(
      function(n: types.Note) n.velocity = math.floor(util.clamp(n.velocity + by, 1, 127)); velocity = n.velocity end
    ) then
      paw.notify("velocity " .. velocity)
    else
      paw.notify("no note at the cursor: `l` goes to the next note", "warn")
    end
  end
end
vmap("+", louder(1), "The note louder by 1", {role = "main+"})
vmap("-", louder(-1), "The note softer by 1", {role = "main-"})
vmap("<C-a>", louder(1), "The note louder by the count", {role = "main+"})
vmap("<C-x>", louder(-1), "The note softer by the count", {role = "main-"})

local function louder_region(sign: integer): paw.keymap.Operator
  return function(sel: contracts.Selection, ctx: contracts.KeyContext)
    if not view:clip() then
      return
    end
    local by = sign * (ctx and ctx.count or 1)
    local only = selections.notes(sel)
    selections.each(
      sel,
      function(region: contracts.Region)
        paw.edit.roll.each(
          editing(),
          region,
          function(n: types.Note) n.velocity = math.floor(util.clamp(n.velocity + by, 1, 127)) end,
          only
        )
      end
    )
  end
end
for _, k in ipairs({{"+", 1, "main+"}, {"-", -1, "main-"}, {"<C-a>", 1, "main+"}, {"<C-x>", -1, "main-"}}) do
  local sign = k[2] as integer
  map(
    k[1] as string,
    nil,
    {
      view = "pianoroll.lane.velocity",
      mode = "x",
      role = k[3] as string,
      desc = sign > 0 and "The chosen notes louder" or "The chosen notes softer",
      operator = louder_region(sign),
    }
  )
end
vmap(
  "c",
  function()
    local note = view:note_at(view.pitch, view:beat())
    if not note then
      return paw.notify("no note at the cursor: `l` goes to the next note", "warn")
    end
    paw.ui.ask_value(
      {label = "velocity of " .. paw.music.name(note.pitch), now = note.velocity, min = 1, max = 127},
      function(v: number) view:change(function(n: types.Note) n.velocity = math.floor(util.clamp(v, 1, 127)) end) end
    )
  end,
  "Type how hard the note plays"
)

paw.ui.keybar.set(
  "pianoroll.lane.velocity", "n", {{"h", "note"}, {"+", "louder"}, {"-", "softer"}, {"c", "type"}, {"K", "chord"}}
)

return M
