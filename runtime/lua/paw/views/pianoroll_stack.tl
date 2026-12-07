local api = require("paw.api")
local note_data = require("paw.note_data")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local editor = require("paw.editor")
local modifiers = require("paw.modifiers")
local music = require("paw.music")
local options = require("paw.options")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type Roll = require("paw.views.pianoroll")
local type RollClips = require("paw.roll_clips")

local type PianoRoll = Roll.PianoRoll
local type Layer = Roll.Layer
local type Look = Roll.Look
local type Portion = RollClips.Portion
local type Buf = contracts.Buf

local view = paw.ui.views:get("pianoroll") as PianoRoll

--- The modifier stack in the piano roll: the ink and the ghosts. The roll
--- edits the notes through the top of the stack that it can take back
--- (the ink, `paw.modifiers.prefix`). Behind the ink, the ghosts (`░`) show
--- what plays where it differs: a note that an entry moved or made. A
--- cross ends a note that the stack drops, and a tick in the velocity lane
--- marks the velocity that a note plays at. `\m` steps through the looks:
--- the notes and what plays, what plays alone (not edited), the notes
--- alone. The default is the notes and what plays when the stack has an
--- entry that the ink does not hold, else the notes. The header names the
--- stacks and the look, `K` names the entry that made a ghost, and a line
--- under the lanes gives the legend (`paw.opt.roll_legend`).
local record M
  --- The look of the window of the roll: the one that `\m` chose, else
  --- the default of the stacks of its clip.
  look: function(self: PianoRoll): Look
end

--- When the legend of the ghosts shows under the lanes: "auto" the first
--- three times that the roll opens a clip with ghosts in a project and
--- after `\m`, "always" while ghosts show, "never".
options.define("roll_legend", "auto", {values = {"auto", "always", "never"}})

--- The looks in the order that `\m` steps through them.
local ORDER: {Look} = {"notes+played", "played", "notes"}

--- What an edit key says in the look `played`.
local function played_refusal(): string
  return "the roll shows what plays: " .. paw.keymap.human("<localleader>m") .. " to edit the notes"
end

--- The times that the roll showed ghosts at an open, in the project that
--- is open, and whether the legend shows now (`paw.opt.roll_legend`
--- "auto").
local opens_with_ghosts = 0
local legend_on = false

--- A clip as the kernel gives it, read once for each edit of the project:
--- a read of a clip scans its moves, and one draw asks many times.
local record Known
  edits: integer
  clip: types.Clip
end
local known: {integer: Known} = {}
local project_edits = api.project_get as function(key: string): integer

local function clip_info(id: integer): types.Clip
  local edits = project_edits("edits")
  local k = known[id]
  if not (k and k.edits == edits) then
    local ok, c = pcall(api.clip_get, id) as (boolean, types.Clip)
    k = {edits = edits, clip = ok and c or nil}
    known[id] = k
  end
  return k.clip
end

--- The stack of the lane of clip `c`, or nil.
local function lane_stack(c: types.Clip): modifiers.Stack
  local lane = c.take and paw.lanes.lane_of_take(c.part, c.take)
  return lane and lane.modifiers
end

--- True when the clip `c` plays something other than its ink: an entry of
--- its stack that the ink does not hold, or an entry of its lane's stack.
local function past_ink(c: types.Clip): boolean
  return not modifiers.reversible(c.modifiers) or modifiers.label(lane_stack(c)) ~= nil
end

--- True when the clip `c` has an entry that is on, in its stack or in the
--- stack of its lane.
local function has_stack(c: types.Clip): boolean
  return modifiers.label(c.modifiers) ~= nil or modifiers.label(lane_stack(c)) ~= nil
end

--- The active clip of the window, as the kernel gives it, or nil.
local function active(self: PianoRoll): types.Clip
  return self.clip_id and clip_info(self.clip_id)
end

function M.look(self: PianoRoll): Look
  if self.look then
    return self.look
  end
  local c = active(self)
  return c and past_ink(c) and "notes+played" or "notes"
end

--- What a portion plays in the beats that the window shows, read once for
--- each change of what it plays and of the beats shown.
local record Cached
  key: string
  from: number
  to: number
  played: types.Played
end
local cache: {integer: Cached} = {}

local function played_of(self: PianoRoll, portion: Portion): types.Played
  local g = self.geometry
  local c = clip_info(portion.id)
  if not (g and c) then
    return nil
  end
  local from = self.scroll - portion.offset
  local to = from + g.span
  local key = modifiers.played_key(portion.id)
  local hit = cache[portion.id]
  if hit and hit.key == key and hit.from == from and hit.to == to then
    return hit.played
  end
  local played = modifiers.played(c, {from = from, to = to})
  cache[portion.id] = {key = key, from = from, to = to, played = played}
  return played
end

--- True when the note `i` of `played` shows in the look `look`: each note
--- in the look `played`, else only where it differs from the ink.
local function shows(look: Look, played: types.Played, i: integer): boolean
  return look == "played" or played.moved[i] or played.made[i]
end

--- The notes of what plays, drawn as `░` with their names, behind the ink.
view.layer(
  "stack",
  15,
  function(L: Layer)
    local look = M.look(view)
    if look == "notes" then
      return
    end
    local glyph = paw.opt.ascii and ":" or "░"
    for _, portion in ipairs(paw.roll_clips.editable_portions(L.portions)) do
      local played = played_of(view, portion)
      local hue = portion == L.portions[1] and L.hue or paw.draw.part_hue(api.part_get(portion.part))
      for i, n in ipairs(played and played.notes or {}) do
        local start = n.start + portion.offset
        local row = L.row(n.pitch)
        if row and shows(look, played, i) and start < L.to and start + n.length > L.from then
          local x0, x1 = L.axis:range(start, start + n.length)
          local width = math.max(1, x1 - x0)
          L.roll:fill(x0, row, width, L.per, glyph, hue.body)
          local name = music.name(n.pitch)
          if width > #name then
            L.roll:text(x0, row, name, hue.body)
          end
        end
      end
    end
  end
)

--- A note of what plays, as `ghost_at` finds it: its clip, the note, and
--- whether an entry made it or it plays at another place than its ink.
local record Ghost
  clip: types.Clip
  note: types.Note
  made: boolean
  moved: boolean
end

--- The note of what plays at `beat` of the roll on the row of the cursor,
--- where the look shows one, or nil.
local function ghost_at(self: PianoRoll, beat: number): Ghost
  local look = M.look(self)
  for _, portion in ipairs(paw.roll_clips.editable_portions(self:portions())) do
    local played = played_of(self, portion)
    local at = beat - portion.offset
    for i, n in ipairs(played and played.notes or {}) do
      if n.pitch == self.pitch and shows(look, played, i) and n.start <= at and at < n.start + n.length then
        return {clip = clip_info(portion.id), note = n, made = played.made[i], moved = played.moved[i]}
      end
    end
  end
end

--- What `K` says of a note of what plays: the entry that made or moved
--- it, and the note of the ink that it comes from.
local function describe(self: PianoRoll, beat: number): contracts.Description
  local look = M.look(self)
  if look == "notes" or (look == "notes+played" and self:note_at(self.pitch, beat)) then
    return nil
  end
  local ghost = ghost_at(self, beat)
  if not ghost then
    return nil
  end
  local c, n = ghost.clip, ghost.note
  local changed = ghost.made or ghost.moved
  local how = changed and modifiers.ghost(c, n, ghost.made) or "plays where its note is"
  local m = paw.keymap.human("<localleader>m")
  return {
    {text = "Plays  " .. music.name(n.pitch), style = "Title"},
    "  " .. how,
    string.format(
      "  at %s, %s long, velocity %d", paw.time.format(c.start + n.start), note_data.beats(n.length), n.velocity
    ),
    look == "played" and ("  the roll shows what plays: " .. m .. " shows the notes to edit")
      or ("  what plays is not edited: <Space>cs shows the stack, " .. m .. " the look"),
    "",
  }
end

--- The ids of the ink notes of a portion that the stacks drop, in the
--- beats shown.
local function dropped(self: PianoRoll, portion: Portion): {integer: boolean}
  local out: {integer: boolean} = {}
  if M.look(self) == "notes" then
    return out
  end
  local played = played_of(self, portion)
  for _, id in ipairs(played and played.dropped or {}) do
    out[id] = true
  end
  return out
end

--- The notes that a portion plays at another start or velocity than its
--- ink note, or that an entry made, for the ticks of the velocity lane. Nil in
--- the look `notes`.
local function velocities(self: PianoRoll, portion: Portion): {types.Note}
  if M.look(self) == "notes" then
    return nil
  end
  local played = played_of(self, portion)
  if not played then
    return nil
  end
  local from = self.scroll - portion.offset
  local shown = portion.clip:notes({from = from, to = from + self.geometry.span})
  local ink: {integer: types.Note} = {}
  for _, n in ipairs(shown) do
    ink[n.id] = n
  end
  local out: {types.Note} = {}
  for i, n in ipairs(played.notes) do
    local own = not played.made[i] and ink[n.id]
    if not (own and own.start == n.start and own.velocity == n.velocity) then
      out[#out + 1] = n
    end
  end
  return out
end

--- The pitches that a clip plays, by the key of what it plays: each fold
--- asks, and a read of all that a long clip plays is slow.
local record Pitches
  key: string
  set: {integer: boolean}
end
local played_pitches: {integer: Pitches} = {}

--- The pitches that the clip `c` plays.
local function pitches_of(c: types.Clip): {integer: boolean}
  local key = modifiers.played_key(c.id)
  local hit = played_pitches[c.id]
  if not (hit and hit.key == key) then
    local set: {integer: boolean} = {}
    for _, n in ipairs(modifiers.played(c).notes) do
      set[n.pitch] = true
    end
    hit = {key = key, set = set}
    played_pitches[c.id] = hit
  end
  return hit.set
end

--- The pitches of what the clips edited play, for the folds, in the looks
--- that show it, in a new table.
local function pitches(self: PianoRoll): {integer: boolean}
  local out: {integer: boolean} = {}
  if M.look(self) == "notes" then
    return out
  end
  for _, portion in ipairs(paw.roll_clips.editable_portions(self:portions())) do
    local c = clip_info(portion.id)
    if c and has_stack(c) then
      for pitch in pairs(pitches_of(c)) do
        out[pitch] = true
      end
    end
  end
  return out
end

--- What the header says after the name of the clip: its stack and the
--- stack of its lane after `≡`, then the look. Nil with no stack.
local function label(self: PianoRoll, c: types.Clip): string
  local own = modifiers.label(c.modifiers)
  local lane = modifiers.label(lane_stack(c))
  if not (own or lane) then
    return nil
  end
  local stacks = own and lane and (own .. " · lane " .. lane) or own or ("lane " .. lane)
  return "≡ " .. stacks .. " · " .. M.look(self)
end

--- Whether the legend shows under the lanes now.
local function legend(self: PianoRoll): boolean
  local mode = paw.opt.roll_legend
  if mode == "never" or M.look(self) == "notes" then
    return false
  end
  return mode == "always" or legend_on
end

--- One entry of the legend: a sample in the style that the roll draws it
--- with, and what it is.
local record Entry
  sample: string
  style: string
  text: string
end

--- The line of the legend: the ink, the ghosts, the cross of a dropped
--- note, the tick of a velocity, and the keys of the look and the panel
--- of the stack. A narrow window gets the short words.
local function draw_legend(self: PianoRoll, buf: Buf)
  local c = active(self)
  local hue = paw.draw.part_hue(api.part_get(c and c.part or 0))
  local ascii = paw.opt.ascii
  local wide = buf.width >= 110
  local m = paw.keymap.human("<localleader>m")
  local entries: {Entry} = {
    {
      sample = (ascii and "|" or "▏") .. "C4", style = hue.note, text = wide and "notes (you edit them)" or "you edit"
    },
    {sample = ascii and "::" or "░░", style = hue.body, text = wide and "what plays" or "plays"},
    {sample = ascii and "x" or "✕", style = "Normal", text = "dropped"},
    {sample = ascii and "-" or "▔", style = "Bright", text = wide and "played velocity" or "velocity"},
    {sample = m, style = "Bright", text = wide and "notes · played · both" or "look"},
    {sample = "<Space>cs", style = "Bright", text = wide and "the stack" or "stack"},
  }
  buf:fill(0, 0, buf.width, 1, " ", "Normal")
  local x = 1
  for _, e in ipairs(entries) do
    local need = api.str_width(e.sample) + 1 + api.str_width(e.text)
    if x + need > buf.width then
      break
    end
    buf:text(x, 0, e.sample, e.style)
    buf:text(x + api.str_width(e.sample) + 1, 0, e.text, "Comment")
    x = x + need + 2
  end
end

view.stack_host = {
  look = M.look,
  label = label,
  dropped = dropped,
  velocities = velocities,
  pitches = pitches,
  describe = describe,
  legend = legend,
  draw_legend = draw_legend,
}

--- Why the roll does not edit a clip now for a reason of the roll, or
--- nil: in the look `played`, it shows what plays and not the notes.
paw.roll_clips.refusal = function(_: types.Clip): string return view.look == "played" and played_refusal() or nil end

--- `K` on a note of the ink adds what it plays, where the stacks change it.
view.describer(
  "stack",
  function(note: types.Note, portion: Portion): Roll.Described
    local c = clip_info(portion.id)
    local plays = c and has_stack(c) and modifiers.plays(c, note.id)
    return plays and {"  " .. plays} or nil
  end
)

--- `\m`: the next look of the stack, a toggle of the view and not an undo
--- step. The legend shows after it.
local function step_look()
  local c = active(view)
  if not c then
    return paw.notify("the piano roll has no clip open", "warn")
  end
  if not has_stack(c) then
    return paw.notify("the clip plays its notes as they are: <Space>ca adds a modifier", "warn")
  end
  local now = M.look(view)
  local next_look = ORDER[1]
  for i, look in ipairs(ORDER) do
    if look == now then
      next_look = ORDER[i % #ORDER + 1]
    end
  end
  view.look = next_look
  legend_on = true
  api.ui_redraw()
  local said: {string: string} = {
    ["notes+played"] = "look: the notes, and what plays as ░",
    played = "look: what plays, not edited: " .. paw.keymap.human("<localleader>m") .. " to edit the notes",
    notes = "look: the notes",
  }
  paw.notify(said[next_look])
end

paw.keymap.set(
  "<localleader>m",
  function() step_look() end,
  {view = "pianoroll", desc = "The look of the modifier stack: the notes and what plays, what plays, the notes"}
)

events.on(
  editor.opened,
  function(opened: editor.Opened)
    if opened.editor ~= "pianoroll" then
      return
    end
    view.look = nil
    if M.look(view) == "notes" then
      return
    end
    opens_with_ghosts = opens_with_ghosts + 1
    legend_on = opens_with_ghosts <= 3
  end
)

events.on(
  options.changed,
  function(changed: options.Changed)
    if changed.name == "roll_legend" then
      api.ui_redraw()
    end
  end,
  {names = {"roll_legend"}}
)

events.on(
  kernel.project_loaded,
  function() opens_with_ghosts, legend_on = 0, false; known, cache, played_pitches = {}, {}, {} end
)

return M
