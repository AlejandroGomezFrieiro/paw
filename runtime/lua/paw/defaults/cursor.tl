--- The default commands and keys: cursor. paw/defaults.tl loads it.
--- The motions obey the rules of paw/motion.tl: `h` `l` go to the grid's
--- lines (rule 1), the others to the exact place of a thing (rule 2), and
--- `j` `k` keep the time that the cursor wants (rule 3, paw/cursor.tl).
local type Context = paw.command.Context
local api = paw.api
local util = paw.util
local command = paw.command
local cursor, transport, motion, timegrid = paw.cursor, paw.transport, paw.motion, paw.timegrid

command("cursor.down", function(ctx: Context) cursor.move_part(ctx.count or 1) end, {desc = "Next part"})
command("cursor.up", function(ctx: Context) cursor.move_part(-(ctx.count or 1)) end, {desc = "Previous part"})
command(
  "cursor.right",
  function(ctx: Context) cursor.move_tick(motion.grid(1, ctx.count or 1)) end,
  {desc = "Right to the next grid line"}
)
command(
  "cursor.left",
  function(ctx: Context) cursor.move_tick(motion.grid(-1, ctx.count or 1)) end,
  {desc = "Left to the grid line before"}
)
command(
  "cursor.next_bar",
  function(ctx: Context) cursor.set_beat(paw.time.bar_start(paw.time.bar_of(cursor.beat) + (ctx.count or 1))) end,
  {desc = "Start of the next bar"}
)
command(
  "cursor.prev_bar",
  function(ctx: Context)
    local bar = paw.time.bar_of(cursor.beat) - (ctx.count or 1) + (paw.tempo.is_bar_line(cursor.beat) and 0 or 1)
    cursor.set_beat(paw.time.bar_start(math.max(1, bar)))
  end,
  {desc = "Start of the previous bar"}
)
command("cursor.start", function() cursor.move_tick(0) end, {desc = "Start of the project"})

--- A block of a row where the clips of the cursor's part show: their
--- shift in beats, and the beats that the block shows.
local record Block
  shift: number
  from: number
  to: number
end

--- Where the clips on the cursor's part start or end, in ticks, in order,
--- where the window shows them: for a part open in place, the pieces of
--- its clips in each block of its return row, later by the shift of the block.
local function clip_edges(which: string): {integer}
  local part = cursor.part()
  local out: {integer} = {}
  if not part then
    return out
  end
  local blocks: {Block} = {}
  for _, place in ipairs(paw.groups.row_map().places) do
    if place.part == part.id then
      blocks[#blocks + 1] = {shift = place.shift, from = place.from, to = place.to}
    end
  end
  if #blocks == 0 then
    blocks[1] = {shift = 0, from = -math.huge, to = math.huge}
  end
  for _, c in ipairs(api.clip_list(part.id)) do
    for _, block in ipairs(blocks) do
      local from, to = math.max(c.start + block.shift, block.from), math.min(c.start + c.length + block.shift, block.to)
      if from < to then
        out[#out + 1] = timegrid.tick(which == "end" and to or from)
      end
    end
  end
  table.sort(out)
  return out
end

command(
  "cursor.end",
  function() local ends = clip_edges("end"); cursor.move_tick(ends[#ends] or 0) end,
  {desc = "End of the part's last clip"}
)
command(
  "cursor.first_clip",
  function() cursor.move_tick(clip_edges("start")[1] or 0) end,
  {desc = "Start of the part's first clip"}
)
command(
  "cursor.next_clip",
  function(ctx: Context)
    local ends = clip_edges("end")
    local list = clip_edges("start")
    list[#list + 1] = ends[#ends]
    local to = motion.object(list, 1, ctx.count or 1)
    if to then
      cursor.set_tick(to)
    end
  end,
  {desc = "Start of the next clip on the part"}
)
command(
  "cursor.prev_clip",
  function(ctx: Context)
    local list = clip_edges("start")
    list[#list + 1] = 0
    local to = motion.object(list, -1, ctx.count or 1)
    if to then
      cursor.set_tick(to)
    end
  end,
  {desc = "Start of the clip under the cursor, or of the one before"}
)

--- The last cell of a clip: its tick, and the tick where the clip ends.
local record Cell
  at: integer
  to: integer
end

--- The last cell of each clip on the cursor's part, with where the clip
--- ends: the line before its end, or its start when it is shorter than a step.
local function clip_last_cells(): {Cell}
  local part = cursor.part()
  local out: {Cell} = {}
  for _, c in ipairs(part and api.clip_list(part.id) or {}) do
    local start, finish = timegrid.tick(c.start), timegrid.tick(c.start + c.length)
    out[#out + 1] = {at = math.max(start, motion.grid(-1, 1, finish)), to = finish}
  end
  return out
end
local function reach(to: integer)
  paw.keymap.reach = {at = cursor.beat, to = timegrid.beat(to)}
end
command(
  "cursor.clip_end",
  function(ctx: Context)
    local cells = clip_last_cells()
    local ticks: {integer} = {}
    for i, cell in ipairs(cells) do
      ticks[i] = cell.at
    end
    local to = motion.object(ticks, 1, ctx.count or 1)
    to = to or cursor.tick
    local finish: integer
    for _, cell in ipairs(cells) do
      if cell.at == to then
        finish = math.max(finish or 0, cell.to)
      end
    end
    if not finish then
      return
    end
    cursor.move_tick(to)
    reach(finish)
  end,
  {desc = "The last cell of the clip under the cursor, or of the next one"}
)
command(
  "cursor.bar_end",
  function(ctx: Context)
    local function last_of(bar: integer): integer
      return motion.grid(-1, 1, timegrid.tick(paw.time.bar_start(bar + 1)))
    end
    local at = cursor.tick
    for _ = 1, ctx.count or 1 do
      local bar = paw.time.bar_of(timegrid.beat(at))
      local to = last_of(bar)
      if to <= at then
        to = last_of(bar + 1)
      end
      at = to
    end
    cursor.set_tick(at)
    reach(timegrid.tick(paw.time.bar_start(paw.time.bar_of(cursor.beat) + 1)))
  end,
  {desc = "The last cell of the bar"}
)
command(
  "cursor.bar",
  function(ctx: Context)
    local bar = ctx.count or math.tointeger(tonumber(ctx.args[1])) or 1
    local beat = paw.time.bar_start(paw.scope.song_bar(bar))
    local note = paw.ui.focused == "pianoroll" and paw.editor.focused()
    if not note then
      return cursor.set_beat(beat)
    end
    paw.ex.go({from = beat})
    local past = timegrid.tick(beat) - note.tick
    if past ~= 0 then
      local side, edge = "past the end", "end"
      if past < 0 then
        side, edge = "before the start", "start"
      end
      paw.notify(string.format("bar %d is %s of the clip: the cursor stops at its %s", bar, side, edge))
    end
  end,
  {desc = "Start of a bar: `cursor.bar 9` (in a scope with time, its bar 9). In the piano roll, its cursor goes there"}
)
command(
  "cursor.place",
  function(ctx: Context)
    local text = table.concat(ctx.args as {string}, " ")
    local roll = paw.ui.focused == "pianoroll" and paw.editor.focused() or nil
    local from = roll and roll.tick or cursor.tick
    local beat = paw.time.place(text, timegrid.beat(from), paw.scope.song_bar)
    if not beat then
      paw.notify(paw.time.PLACES, "warn")
      return
    end
    local at = math.max(0, timegrid.tick(beat))
    if roll and paw.roll_draw.grabbing() then
      paw.roll_draw.edge_to(at)
    elseif roll then
      roll:set(roll.pitch, timegrid.beat(at))
    else
      cursor.set_tick(at)
    end
  end,
  {
    desc = "Go to a place typed after `:`: `3.2.50` (bar, beat, hundredths), `+2` bars, `+1/16` a note value, `+12ms` a time; in grab mode the held edge goes there",
  }
)
command(
  "cursor.first_part",
  function(ctx: Context)
    local list = paw.scope.parts()
    if #list > 0 then
      cursor.set_part(list[math.floor(util.clamp(ctx.count or 1, 1, #list))])
    end
  end,
  {desc = "First part, or part number N"}
)
command(
  "cursor.last_part",
  function(ctx: Context)
    local list = paw.scope.parts()
    if #list > 0 then
      cursor.set_part(list[math.floor(util.clamp(ctx.count or #list, 1, #list))])
    end
  end,
  {desc = "Last part, or part number N"}
)
command(
  "cursor.to_playhead", function() cursor.set_beat(transport.position) end, {desc = "Move the cursor to the playhead"}
)
