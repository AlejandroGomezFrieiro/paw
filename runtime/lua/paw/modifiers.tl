-- `paw.modifiers`: the modifier stack of a MIDI clip as Lua reads it. The
-- kernel runs the stack (crates/paw-model/src/model/modifiers.rs). This
-- module gives the words of each entry (the label of a clip, `K`, the
-- list of `:clip.stack`), the top of the stack that the piano roll and
-- the readers of a clip use (`prefix`), what a clip plays beside that
-- top (`played`, `plays`, `ghost`, from `paw.api.clip_played`), and a
-- copy of a stack to change.
-- The top is the part of the stack that Lua can apply and take back: a
-- `transpose` and a `velocity` change for all of the clip. The words of a
-- kind of an extension come from its own functions (paw/modifier_kinds.tl
-- sets `extern`).
--
-- Each function takes the entries of a clip (`clip.modifiers`). A clip
-- with no stack has no entries (nil), and each function accepts nil.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local music = require("paw.music")
local objects = require("paw.objects")
local written = require("paw.written")
local type types = require("paw.types")

local type Stack = {types.Modifier}

local record M
  --- A stack: its entries, top to bottom.
  type Stack = Stack

  --- What the top of a stack does: the semitones up, and the velocity
  --- changes in the order of the entries.
  record Prefix
    transpose: integer
    velocities: {integer}
    --- How many entries of the stack the top holds, from the first:
    --- what `paw.api.clip_played` takes as `ink`.
    entries: integer
  end

  --- What this module reads of a kind of an extension: its title and
  --- the functions that give the words of an entry.
  record Extern
    title: string
    main: string
    schema: {string: types.ParamSchema}
    short: function(params: types.Meta): string
    describe: function(params: types.Meta): string
  end

  key: function(stack: Stack): string
  --- The kind of an extension `kind` as defined now, or nil.
  extern: function(kind: string): Extern
end

--- More entries than this show as `ƒN` in the label of a clip.
local LABEL_ENTRIES = 3

--- The built-in kinds by name, as the kernel lists them, with their main
--- value and its default. The kernel's kinds do not change while paw runs.
local builtin: {string: types.KindInfo}

local function builtins(): {string: types.KindInfo}
  if not builtin then
    builtin = {}
    for _, info in ipairs(api.kinds_list("modifier")) do
      if info.owner == "paw.modifiers" then
        builtin[info.name] = info
      end
    end
  end
  return builtin
end

--- The main value and the schema of the kind `kind`: of a built-in kind,
--- or of a kind of an extension that is defined now.
local function main_of(kind: string): string, {string: types.ParamSchema}
  local info = builtins()[kind]
  if info then
    return info.main, info.schema
  end
  local spec = M.extern and M.extern(kind)
  if spec then
    return spec.main, spec.schema
  end
end

--- The name of the main value of the kind `kind`, which `+ -` change, or
--- nil for a kind with none or that no one defines.
function M.main(kind: string): string
  return (main_of(kind))
end

--- The names of the kinds that are defined now, sorted.
function M.kinds(): {string}
  local names: {string} = {}
  for _, info in ipairs(api.kinds_list("modifier")) do
    names[#names + 1] = info.name
  end
  return names
end

--- The main value of an entry, or its default when the entry doesn't give
--- it. Nil for a kind with no main value.
function M.value(m: types.Modifier): number
  local main, schema = main_of(m.kind)
  if not main then
    return nil
  end
  local given = tonumber((m.params or {})[main])
  if given then
    return given
  end
  local field = schema and schema[main]
  return field and tonumber(field.default) or 0
end

--- The words of each entry, by the key of the entry: the kernel's words
--- do not change for one entry.
local words: {string: types.ModifierWords | boolean} = {}

--- The words that the function `fn` of a kind of an extension gives, or
--- `fallback` when it has none or fails.
local function said(fn: function(params: types.Meta): string, params: types.Meta, fallback: string): string
  if not fn then
    return fallback
  end
  local ok, text = pcall(fn, params or {}) as (boolean, string)
  return ok and type(text) == "string" and text or fallback
end

--- The words of an entry of a kind of an extension that is defined, or
--- nil.
local function extern_words(m: types.Modifier): types.ModifierWords
  local spec = M.extern and M.extern(m.kind)
  if not spec then
    return nil
  end
  return {short = said(spec.short, m.params, m.kind), long = said(spec.describe, m.params, m.kind)}
end

--- The words of an entry whose kind is defined, or nil.
local function words_of(m: types.Modifier): types.ModifierWords
  if not builtins()[m.kind] then
    return extern_words(m)
  end
  local key = M.key({m})
  local cached = words[key]
  if cached == nil then
    cached = api.modifier_words(m) or false
    words[key] = cached
  end
  return cached ~= false and cached as types.ModifierWords or nil
end

--- The entry in words, as `transpose +3` or `quantize 1/16 60%`. A kind
--- of an extension gives its own words. A kind that no extension that is
--- loaded defines shows as its name and a `?`, and it waits for its
--- extension.
function M.describe(m: types.Modifier): string
  local w = words_of(m)
  local text = w and w.long or (m.kind .. " ?")
  return m.off and (text .. " (off)") or text
end

--- The label of a stack, as `+3 v-10 q16`, with the short form of each
--- entry that is on. A kind that waits for its extension shows as `?`, and
--- more than three entries show as `ƒ4`. Gives nil when no entry is on.
function M.label(stack: Stack): string
  local on: Stack = {}
  for _, m in ipairs(stack or {}) do
    if not m.off then
      on[#on + 1] = m
    end
  end
  if #on == 0 then
    return nil
  end
  if #on > LABEL_ENTRIES then
    return "ƒ" .. #on
  end
  local parts: {string} = {}
  for _, m in ipairs(on) do
    local w = words_of(m)
    parts[#parts + 1] = w and w.short or "?"
  end
  return table.concat(parts, " ")
end

--- The entries that are on, in words, as `transpose +3, velocity -10`.
--- Gives nil when no entry is on.
function M.text(stack: Stack): string
  local parts: {string} = {}
  for _, m in ipairs(stack or {}) do
    if not m.off then
      parts[#parts + 1] = M.describe(m)
    end
  end
  return #parts > 0 and table.concat(parts, ", ") or nil
end

--- True when the entry is in the top of a stack: a `transpose`, or a
--- `velocity` that only adds, for all of the clip.
local function in_top(m: types.Modifier): boolean
  if m.scope then
    return false
  end
  if m.kind == "transpose" then
    return true
  end
  if m.kind ~= "velocity" then
    return false
  end
  for name in pairs(m.params or {}) do
    if name ~= "add" then
      return false
    end
  end
  return true
end

--- What the top of a stack does to the notes. The top is the entries at
--- the start of the stack that are a `transpose` or a `velocity` that only
--- adds, for all of the clip, and an entry that is off doesn't end it. The
--- piano roll shows the notes after the top, and the export of a MIDI file
--- and the chord names read the notes through it.
function M.prefix(stack: Stack): M.Prefix
  local out: M.Prefix = {transpose = 0, velocities = {}, entries = 0}
  for i, m in ipairs(stack or {}) do
    if not m.off then
      if not in_top(m) then
        break
      end
      local value = math.floor(M.value(m))
      if m.kind == "transpose" then
        out.transpose = out.transpose + value
      else
        out.velocities[#out.velocities + 1] = value
      end
    end
    out.entries = i
  end
  return out
end

--- Whether the top of the stack is all of it, so that each entry that is
--- on is a `transpose` or a `velocity` that only adds, for all of the clip.
function M.reversible(stack: Stack): boolean
  for _, m in ipairs(stack or {}) do
    if not m.off and not in_top(m) then
      return false
    end
  end
  return true
end

--- The semitones that the top of the stack moves the notes, which is what
--- `Clip:shifted` takes.
function M.shift(stack: Stack): integer
  return M.prefix(stack).transpose
end

--- The `velocity` of a note after the velocity changes at the top of the
--- stack. Each change keeps it in 1 to 127, as the kernel does.
function M.velocity(stack: Stack, velocity: integer): integer
  for _, add in ipairs(M.prefix(stack).velocities) do
    velocity = math.max(1, math.min(127, velocity + add))
  end
  return velocity
end

--- What the MIDI clip `c` plays in `range` (beats of the clip and
--- pitches, all of it when nil), beside its ink: its notes through the top
--- of its stack, which the piano roll shows and edits as the notes. See
--- `paw.api.clip_played`.
function M.played(c: types.Clip, range?: types.NoteRange): types.Played
  return api.clip_played(c.id, range, M.prefix(c.modifiers).entries)
end

--- A text that changes when what the MIDI clip `id` plays changes: its
--- notes, its stack or the stack of its lane. A reader of the result
--- keeps what it made by this key.
function M.played_key(id: integer): string
  return api.clip_played(id, {from = math.huge}).key
end

--- The name of the entry of a step of `paw.api.clip_played_note`, with
--- `(lane)` for an entry of the stack of the lane.
local function step_name(step: types.PlayedStep): string
  return step.lane and (step.kind .. " (lane)") or step.kind
end

--- A note in words: `E5 at 1.2.50`, at its place in the song.
local function placed(c: types.Clip, n: types.Note): string
  return music.name(n.pitch) .. " at " .. objects.time.format(c.start + n.start)
end

--- What the note `id` of the MIDI clip `c` plays, in words, for `K` on a
--- note of the ink: `plays E5 v60 at 1.2.50 (quantize, echo)` with the
--- entries that change it, or `dropped by range`. Nil when it plays as the
--- ink shows it.
function M.plays(c: types.Clip, id: integer): string
  local trace = api.clip_played_note(c.id, id, M.prefix(c.modifiers).entries)
  if #trace.steps == 0 then
    return nil
  end
  local names: {string} = {}
  for _, step in ipairs(trace.steps) do
    names[#names + 1] = step_name(step)
  end
  local last = trace.steps[#trace.steps].notes
  if #last == 0 then
    return "dropped by " .. step_name(trace.steps[#trace.steps])
  end
  local first = last[1]
  for _, n in ipairs(last) do
    if n.start < first.start then
      first = n
    end
  end
  local more = #last > 1 and string.format(" and %d more", #last - 1) or ""
  return string.format(
    "plays %s v%d at %s%s (%s)",
    music.name(first.pitch),
    first.velocity,
    objects.time.format(c.start + first.start),
    more,
    table.concat(names, ", ")
  )
end

--- True when `a` and `b` start, last, sound and play alike.
local function same_note(a: types.Note, b: types.Note): boolean
  return a.start == b.start and a.length == b.length and a.pitch == b.pitch and a.velocity == b.velocity
end

--- The note of `notes` that plays as `note`, or nil.
local function kept(notes: {types.Note}, note: types.Note): types.Note
  for _, n in ipairs(notes) do
    if same_note(n, note) then
      return n
    end
  end
end

--- What a ghost of the MIDI clip `c` is, in words, for `K`: `n` is a note
--- of `M.played`, and `made` its flag there. Gives `made by echo from E5
--- at 1.2.00` for a note that an entry made, else `moved by quantize from
--- E5 at 1.2.10`, with the entries that changed the note that continues
--- the ink note: an entry that makes more notes and keeps it is not named.
function M.ghost(c: types.Clip, n: types.Note, made: boolean): string
  local trace = api.clip_played_note(c.id, n.id, M.prefix(c.modifiers).entries)
  local names: {string} = {}
  local count = trace.ink and 1 or 0
  local before = trace.ink
  for _, step in ipairs(trace.steps) do
    if not made then
      local same = before and kept(step.notes, before)
      if not same then
        names[#names + 1] = step_name(step)
      end
      before = same or step.notes[1]
    elseif #step.notes > count and #names == 0 then
      names[1] = step_name(step)
    end
    count = #step.notes
  end
  local from = trace.ink and (" from " .. placed(c, trace.ink)) or ""
  return string.format("%s by %s%s", made and "made" or "moved", table.concat(names, ", "), from)
end

--- The stack as one line of text, which is the same for the same stack, for
--- the key of a cache. It names each value, also of a kind that paw doesn't
--- know.
function M.key(stack: Stack): string
  local parts: {string} = {}
  for _, m in ipairs(stack or {}) do
    local names: {string} = {}
    for k in pairs(m.params or {}) do
      names[#names + 1] = k
    end
    table.sort(names)
    local values: {string} = {}
    for _, k in ipairs(names) do
      values[#values + 1] = k .. "=" .. tostring(m.params[k])
    end
    local scope = m.scope and string.format("@%.17g:%.17g", m.scope.from, m.scope.to) or ""
    parts[#parts + 1] = string.format(
      "%s%s v%d (%s)%s", m.off and "-" or "", m.kind, m.version or 1, table.concat(values, ","), scope
    )
  end
  return table.concat(parts, "|")
end

--- A copy of the entries, to change and give to `clip_set`.
function M.copy(stack: Stack): Stack
  local out: Stack = {}
  for i, m in ipairs(stack or {}) do
    local params: types.Meta = {}
    for k, v in pairs(m.params or {}) do
      params[k] = v
    end
    out[i] = {kind = m.kind, params = params, off = m.off, scope = m.scope, version = m.version}
  end
  return out
end

--- The first entry of `kind` in `stack`, and its place.
function M.find(stack: Stack, kind: string): types.Modifier, integer
  for i, m in ipairs(stack or {}) do
    if m.kind == kind then
      return m, i
    end
  end
  return nil, nil
end

--- The built-in kinds that move a note to another place of the music. The
--- others change how a note plays there.
local MOVES: {string: boolean} = {delay = true, arpeggiate = true}

--- Whether the first `count` entries of `stack` keep the written time of the
--- notes. What a kind of an extension means is not known.
local function only_plays(stack: Stack, count: integer): boolean
  for i = 1, count do
    local m = stack[i]
    if not m.off and (MOVES[m.kind] or not builtins()[m.kind]) then
      return false
    end
  end
  return true
end

--- Put the result of the first `count` entries of the clip `id` (all of them
--- when nil) into its notes, as `paw.api.clip_render` does. The notes keep
--- their written time (`paw.written`) when the entries only change how they
--- play.
function M.render(id: integer, count?: integer): types.Rendered
  local c = api.clip_get(id)
  local stack = c.modifiers or {}
  local keeps = only_plays(stack, math.min(count or #stack, #stack))
  if keeps then
    written.settle(id)
  end
  local before = keeps and api.clip_notes(id)
  local done = api.clip_render(id, count)
  if before then
    local set: {types.NoteChange} = {}
    local after = api.clip_notes(id)
    local metas: {integer: types.Meta} = {}
    for i, n in ipairs(after) do
      metas[i] = n.meta
    end
    for i, n in ipairs(written.played(before, after)) do
      if n.meta ~= metas[i] then
        set[#set + 1] = {index = i, meta = n.meta}
      end
    end
    if #set > 0 then
      api.clip_notes_edit(id, {set = set, remove = {}, add = {}})
    end
  end
  return done
end

return M
