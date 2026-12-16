local api = require("paw.api")
local util = require("paw.util")
local events = require("paw.events")
local editor = require("paw.editor")
local editor_takes = require("paw.editor.takes")
local described = require("paw.view")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local selections = require("paw.selection")
local type Roll = require("paw.views.pianoroll")
local type RollClips = require("paw.roll_clips")

local type PianoRoll = Roll.PianoRoll
local type Layer = Roll.Layer
local type Portion = RollClips.Portion
local type Buf = contracts.Buf

local view = paw.ui.views:get("pianoroll") as PianoRoll

--- Takes and comps in the piano roll. The roll edits every piece of the
--- comp of the clip that it opens. The header names the take or the comp,
--- a row under the ruler shows the take of each piece of a comp, `\t`
--- shows one take behind the notes as ghosts, `]t` `[t` change the take
--- (of the piece under the cursor, in a comp), and `\c` comps the take of
--- the ghosts into a selection or the bar at the cursor, as one undo step.
--- The edges of the pieces are objects of `w` `b` `e`. A clip that plays a
--- derived take (one that a producer made) is shown and not edited: `\s`
--- goes to its source, and `:lane.render` makes a source take of it.
local record M
  --- The pieces of the comp that the roll edits, in the order of their
  --- start: the active clip alone when it is a piece of no comp.
  pieces: function(): {types.Clip}
end

local EPS = 1e-9

function M.pieces(): {types.Clip}
  local clip = view:clip()
  return clip and editor_takes.pieces(clip) or {}
end

--- The piece at a beat of the song, or nil.
local function piece_at(beat: number): types.Clip
  return editor_takes.piece_at(view:clip(), beat)
end

--- The piece under the cursor, else the active clip.
local function piece_here(): types.Clip
  local here = piece_at(view:beat() + view:clip().start)
  return here or view:clip():get()
end

--- Where a beat of the song is in the roll: the beats of the active clip.
local function roll_beat(beat: number): number
  return beat - view:clip().start
end

local take_name = editor_takes.name

view.takes_label = function(self: PianoRoll, c: types.Clip): string, string
  local takes = paw.takes.of(c)
  if not takes then
    return nil
  end
  local parts: {string} = {}
  local here: string
  local made = takes.list[takes.active].provenance
  local pieces = M.pieces()
  if made then
    parts[1] = string.format("take %s (derived) · read-only", take_name(takes, takes.active))
    local freshness = paw.takes.freshness(c, takes.active)
    if freshness ~= "fresh" then
      parts[2] = freshness
    end
  elseif #pieces > 1 then
    local numbers: {string} = {}
    for i, p in ipairs(pieces) do
      local _, active = paw.takes.count(p)
      numbers[i] = tostring(active)
    end
    parts[1] = "comp " .. table.concat(numbers, "│")
    local _, active = paw.takes.count(piece_here())
    here = "take " .. active
  else
    parts[1] = string.format("take %d of %d", takes.active, #takes.list)
  end
  if self.ghost_take then
    parts[#parts + 1] = "┄ take " .. self.ghost_take
  end
  return table.concat(parts, " · "), here
end

view.edges = function(_: PianoRoll): {integer}
  local clip = view:clip()
  if not clip then
    return {}
  end
  local pieces = M.pieces()
  if #pieces < 2 and not paw.takes.of(pieces[1]) then
    return {}
  end
  local seen: {integer: boolean} = {}
  local out: {integer} = {}
  for _, p in ipairs(pieces) do
    for _, beat in ipairs({p.start, p.start + p.length}) do
      local tick = paw.timegrid.tick(beat)
      if not seen[tick] then
        seen[tick] = true
        out[#out + 1] = tick
      end
    end
  end
  table.sort(out)
  return out
end

view.band(
  "comp",
  20,
  {
    title = "comp",
    active = function(): boolean return #M.pieces() > 1 end,
    paint = function(buf: Buf, ctx: Roll.BandContext)
      local here = piece_here()
      for _, p in ipairs(M.pieces()) do
        local x0 = math.max(0, ctx.x(roll_beat(p.start)))
        local x1 = math.min(ctx.width, ctx.x(roll_beat(p.start + p.length)))
        if x1 > x0 then
          local _, active = paw.takes.count(p)
          local glyph = p.id == here.id and "━" or "─"
          local style = p.id == here.id and "RulerChord" or "RulerChordEdge"
          buf:fill(x0, 0, x1 - x0, 1, glyph, style)
          local label, at = tostring(active), math.max(x0, 1)
          if at + #label <= x1 then
            buf:text(at, 0, label, "RulerChord")
          end
        end
      end
    end,
  }
)

--- Draw `notes` of a clip that starts `offset` beats into the roll as
--- `glyph` over the rows that show.
local function draw_notes(L: Layer, notes: {types.Note}, offset: number, glyph: string, style: string)
  for _, n in ipairs(notes) do
    local start = n.start + offset
    if start >= L.to then
      break
    end
    local row = L.row(n.pitch)
    if row and start + n.length > L.from then
      local x0, x1 = L.axis:range(start, start + n.length)
      L.roll:fill(x0, row, math.max(1, x1 - x0), L.per, glyph, style)
    end
  end
end

local made_by = editor_takes.made_by

--- The pieces whose take `view.ghost_take` shows behind the notes, each
--- with its offset in beats from the start of `first`: those that have
--- that take and do not play it. Nil when no take shows.
local function ghost_clips(first: Portion): {types.RollGhostClip}
  local ghost = view.ghost_take
  if not (ghost and first) then
    return nil
  end
  local out: {types.RollGhostClip} = {}
  for _, p in ipairs(M.pieces()) do
    local n, playing = paw.takes.count(p)
    if ghost <= n and ghost ~= playing then
      out[#out + 1] = {clip = p.id, offset = p.start - first.start}
    end
  end
  return out
end

--- The lines that say what made the derived take that `first` plays, at
--- the foot of a grid `width` columns wide and `lines` lines tall. Nil
--- when `first` plays no derived take.
local function notice(first: Portion, width: integer, lines: integer): types.RollNotice
  local takes = first and first.locked and paw.takes.of(first.id)
  if not takes then
    return nil
  end
  local entry = takes.list[takes.active]
  local said = {
    made_by(entry.provenance) .. " It is kept, not edited.",
    paw.keymap.hint_key("<localleader>s") .. " goes to its source. :lane.render makes a source take of it.",
  }
  for i, line in ipairs(said) do
    said[i] = util.fit(line, width - 1)
  end
  return {y = math.max(0, lines - #said - 1), lines = said}
end

view.takes_shown = function(
  _: PianoRoll, first: Portion, width: integer, lines: integer
): types.RollGhostTake, types.RollNotice
  local clips = ghost_clips(first)
  return clips and {take = view.ghost_take, clips = clips}, notice(first, width, lines)
end

view.layer(
  "takes",
  15,
  function(L: Layer)
    local glyphs = described.get("pianoroll").glyphs
    local first = L.portions[1]
    for _, ghost in ipairs(ghost_clips(first) or {}) do
      draw_notes(L, paw.takes.content(ghost.clip, view.ghost_take).notes, ghost.offset, glyphs.take, "Faint")
    end
    for _, portion in ipairs(L.portions) do
      if portion.locked then
        draw_notes(L, portion.clip:notes(), portion.offset, glyphs.derived, L.hue.body)
      end
    end
    local said = notice(first, L.width, L.rows * L.per)
    for i, line in ipairs(said and said.lines or {}) do
      L.roll:fill(0, said.y + i - 1, L.width, 1, " ", "Normal")
      L.roll:text(1, said.y + i - 1, line, "Comment")
    end
  end
)

view.describer(
  "takes",
  function(_: types.Note, portion: Portion): Roll.Described
    local takes = paw.takes.of(portion.id)
    if not takes then
      return nil
    end
    local entry = takes.list[takes.active]
    local out: Roll.Described = {
      string.format("take %d of %d: %s", takes.active, #takes.list, take_name(takes, takes.active)),
    }
    if entry.provenance then
      out[#out + 1] = made_by(entry.provenance)
      local freshness = paw.takes.freshness(portion.id, takes.active)
      if freshness == "stale" then
        out[#out + 1] = "stale: its source changed since it was made"
      elseif freshness == "absent" then
        out[#out + 1] = "absent: its producer is not loaded, and the take plays what it keeps"
      end
    end
    return out
  end
)

--- After a comp or a change of take, the roll edits the pieces of the comp
--- `comp` of part `part` that are there now, the piece under the cursor
--- the active one. A join of pieces can take away the clip that was active.
local function follow(part: integer, comp: integer, beat: number)
  if not comp then
    return
  end
  local pieces: {integer} = {}
  local active: integer
  for _, c in ipairs(api.clip_list(part)) do
    if c.comp == comp then
      pieces[#pieces + 1] = c.id
      if beat >= c.start - EPS and beat < c.start + c.length - EPS then
        active = c.id
      end
    end
  end
  active = active or pieces[1]
  if not active then
    return
  end
  if active ~= view.clip_id then
    paw.roll_clips.activate(active)
  end
  paw.roll_clips.add(pieces)
end

--- The active clip and the beat of the song at the cursor, or nil and a
--- warning when the roll has no clip.
local function here(): types.Clip, number
  local clip = view:clip()
  if not clip then
    paw.notify("the piano roll has no clip open", "warn")
    return nil
  end
  local c = clip:get()
  return c, view:beat() + c.start
end

local function said_take(id: integer)
  local n, active = paw.takes.count(id)
  local takes = paw.takes.of(id)
  paw.notify(string.format("take %d of %d plays: %s", active, n, takes and take_name(takes, active) or ""))
end

--- `]t` (`by` 1) and `[t`: the next take of the clip, or in a comp of the
--- piece under the cursor, round and round.
local function step_take(by: integer)
  local c, beat = here()
  if not c then
    return
  end
  local piece = piece_here()
  local n, active = paw.takes.count(piece)
  if n < 2 then
    return paw.notify("the clip has no other takes: record with the loop on, or `:take.new`", "warn")
  end
  local take = (active - 1 + by) % n + 1
  if c.comp then
    paw.takes.choose_at(c.part, take, beat)
    follow(c.part, c.comp, beat)
    said_take(piece_here().id)
  else
    paw.takes.select(c.id, take)
    said_take(c.id)
  end
end

--- `\t`: the take `count` behind the notes as ghosts, or a list of the
--- takes to choose from; the take that shows again hides them.
local function ghost_take(count: integer)
  local c = here()
  if not c then
    return
  end
  local takes = paw.takes.of(piece_here())
  if not takes then
    return paw.notify("the clip has no other takes: record with the loop on, or `:take.new`", "warn")
  end
  local function show(k: integer)
    if not k or k == view.ghost_take then
      view.ghost_take = nil
      paw.notify("no take shows as ghosts")
    else
      view.ghost_take = k
      paw.notify(string.format("take %d shows as ghosts: %s", k, take_name(takes, k)))
    end
    api.ui_redraw()
  end
  if count then
    if not takes.list[count] then
      return paw.notify(string.format("the clip has %d takes", #takes.list), "warn")
    end
    return show(count)
  end
  local record Choice
    text: string
    index: integer
  end
  local items: {Choice} = {}
  for i = 1, #takes.list do
    local mark = i == view.ghost_take and "┄" or " "
    items[i] = {text = string.format("%s %d  %s", mark, i, take_name(takes, i)), index = i}
  end
  paw.pick({title = "Show a take as ghosts", items = items, on_choose = function(item: Choice) show(item.index) end})
end

--- `\c`: the take of the ghosts plays over the selection, or over the bar
--- at the cursor, as one undo step.
local function comp_here()
  local c, beat = here()
  if not c then
    return
  end
  local take = view.ghost_take
  if not take then
    return paw.notify(
      paw.keymap.hint_key("<localleader>t") .. " first: choose the take to comp from, which shows as ghosts", "warn"
    )
  end
  local from, to: number, number
  local sel = paw.keymap.mode == "x" and selections.extent()
  if sel and sel.c1 and sel.c0 and sel.c1 > sel.c0 then
    from, to = sel.c0 + c.start, sel.c1 + c.start
  else
    local bar = paw.time.bar_of(beat)
    from, to = paw.time.bar_start(bar), paw.time.bar_start(bar + 1)
  end
  paw.keymap.set_mode("n")
  local comp = c.comp or c.id
  if paw.takes.comp(c.part, take, from, to) == 0 then
    return paw.notify(string.format("no clip there has a take %d", take), "warn")
  end
  follow(c.part, comp, beat)
  paw.notify(string.format("comp: %s to %s from take %d", paw.time.format(from), paw.time.format(to), take))
end

--- `\s`: open the source of the derived take that the clip plays.
local function to_source()
  local c = here()
  if not c then
    return
  end
  local made = paw.takes.provenance(c)
  if not made then
    return paw.notify(
      "the clip plays a source take: "
        .. paw.keymap.hint_key("<localleader>s")
        .. " goes to the source of a derived take",
      "warn"
    )
  end
  local source = editor_takes.source_of(made)
  if not source then
    return paw.notify("the source of this take is gone", "warn")
  end
  paw.roll_clips.open({source.id})
  paw.notify("the source of the take: " .. source.name)
end

local map = paw.keymap.set
local nx = {"n", "x"}
map(
  "]t",
  function(ctx: contracts.KeyContext) step_take(ctx.count or 1) end,
  {view = "pianoroll", desc = "The next take of the clip, or of the piece of the comp under the cursor"}
)
map(
  "[t",
  function(ctx: contracts.KeyContext) step_take(-(ctx.count or 1)) end,
  {view = "pianoroll", desc = "The take before, of the clip or of the piece of the comp under the cursor"}
)
map(
  "<localleader>t",
  function(ctx: contracts.KeyContext) ghost_take(ctx.count) end,
  {view = "pianoroll", desc = "Show a take behind the notes as ghosts: with a count that take, else choose"}
)
map(
  "<localleader>c",
  function() comp_here() end,
  {view = "pianoroll", mode = nx, desc = "The take of the ghosts plays over the selection, or the bar at the cursor"}
)
map(
  "<localleader>s",
  function() to_source() end,
  {view = "pianoroll", desc = "Open the source of the derived take that the clip plays"}
)

events.on(
  editor.opened,
  function(opened: editor.Opened)
    view.ghost_take = nil
    local ok, c = pcall(api.clip_get, opened.clip) as (boolean, types.Clip)
    if ok and c.comp then
      follow(c.part, c.comp, c.start)
    end
  end
)

local type KeybarModule = require("paw.keybar")
local keybar = require("paw.keybar")
local normal_line = keybar.lines.pianoroll and keybar.lines.pianoroll.n

--- The key bar of the roll in normal mode: the keys of a derived take, or
--- of the takes of a comp, else the keys that the roll gives.
local function normal_keys(): {KeybarModule.Entry}
  local first = view:clip() and paw.roll_clips.portions()[1]
  if first and first.locked then
    return {{"<localleader>s", "source"}, {"]t", "takes"}, {":lane.render", "source take"}, {"K", "what made it"}}
  end
  if view:clip() and (view.ghost_take or #M.pieces() > 1) then
    return {{"]t", "take"}, {"<localleader>t", "ghost take"}, {"<localleader>c", "comp"}, {"K", "names the take"}}
  end
  if normal_line is {KeybarModule.Entry} then
    return normal_line
  end
  return normal_line and (normal_line as KeybarModule.EntriesFn)() or {}
end
keybar.set("pianoroll", "n", normal_keys)

return M
