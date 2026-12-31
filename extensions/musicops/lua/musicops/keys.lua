-- The keys of musicops: operators under `gz`,
-- the key commands, and the scale lock. The piano roll's text objects
-- (`ip`, `ih` and the rest) are paw's own.
--
-- Operators act in the piano roll on the notes of the
-- region (as `d` and `>` do), and in the arrange view on the notes of the
-- MIDI clips the region reaches. A count typed in visual mode before the
-- operator sets its amount (`v3gzk` is up three scale steps); with a motion
-- or text object the count belongs to that, as with every operator.
local mo = require("musicops")
local scale = mo.scale
local api, keymap, edit = paw.api, paw.keymap, paw.edit
local EPS = 1e-9

local M = {}

local NOTES = { "pianoroll" } -- views that edit one clip's notes
local ALL = { "pianoroll", "arrange" }

-- Targets ---------------------------------------------------------------------

--- The clip open in a note view, as a handle, and the view.
function M.view_clip(name)
  local v = paw.ui.views:get(name)
  if not (v and v.clip_id) then return end
  local ok, c = pcall(api.clip_get, v.clip_id)
  if ok and c.kind == "midi" then return paw.clip(v.clip_id), v end
end

--- Replace the notes of a clip that `pick(notes)` chooses with what
--- `fn(notes)` makes of them. The clip grows to hold notes that now reach
--- past its end, or that now start there when `fn` says, with a second value
--- of true, that it only changed how they play. When `fn` scaled the time of
--- every note of the clip (`scaled`), what other extensions keep at a time of
--- the clip goes along. Returns how many notes were picked.
function M.apply_to_clip(clip, pick, fn)
  local inside, keep = {}, {}
  paw.written.settle(clip.id)
  local all = clip:notes()
  local picked = pick(all)
  for i, n in ipairs(all) do
    if picked[i] then
      inside[#inside + 1] = n
    else
      keep[#keep + 1] = n
    end
  end
  if #inside == 0 then return 0 end
  local finish, whole = 0, #keep == 0
  local made, feel = fn(inside)
  local scaled = whole and made.scaled
  for _, n in ipairs(made) do
    keep[#keep + 1] = n
    if not feel or n.start > clip.length - EPS then finish = math.max(finish, n.start + n.length) end
  end
  if finish > clip.length + EPS then
    local grid = paw.editor.step()
    clip.length = math.ceil(finish / grid - EPS) * grid
  end
  clip:set_notes(keep)
  if scaled then api.clip_move_times(clip.id, scaled.anchor * (1 - scaled.factor), scaled.factor) end
  return #inside
end

--- Whether a clip is on a drum part (one with a drum map): its pitches
--- name drum sounds, not notes, so pitch operators leave it alone.
function M.on_drum_part(clip)
  local ok, t = pcall(api.part_get, clip:get().part)
  return ok and type(t.meta) == "table" and t.meta.drums ~= nil
end

--- Call `fn(region, only)` for a selection: once over the span of a set
--- of things, with `only` the things, so that a chord or a voice is one
--- group; once for each range of a set of ranges, from the last to the
--- first.
function M.on_set(sel, fn)
  if sel.family == "objects" then
    return fn(paw.selection.span(sel), paw.selection.notes(sel) or paw.selection.ids(sel))
  end
  paw.selection.each(sel, function(region) fn(region) end)
end

--- Apply `fn(notes, index, start)` to the notes of the MIDI clips that a
--- region of the arrange view reaches: for whole parts every note,
--- otherwise the notes that start inside the region. `start` is the
--- clip's start in the song. Each clip is done on its own; clips that
--- `skip(clip)` names are left as they are, and with `only` (clip ids)
--- only those clips are done.
function M.apply_arrange(region, fn, skip, only)
  local index, count = 0, 0
  for _, part in ipairs(edit.arrange.parts(region)) do
    for _, c in ipairs(api.clip_list(part)) do
      local whole = region.kind == "line"
      if
        c.kind == "midi"
        and (not only or only[c.id])
        and (whole or (c.start < region.c1 - EPS and c.start + c.length > region.c0 + EPS))
        and not (skip and skip(paw.clip(c.id)))
      then
        index = index + 1
        local i = index
        count = count
          + M.apply_to_clip(paw.clip(c.id), function(list)
            local picked = {}
            for i, n in ipairs(list) do
              local at = c.start + n.start
              picked[i] = whole or (at >= region.c0 - EPS and at < region.c1 - EPS)
            end
            return picked
          end, function(notes) return fn(notes, i, c.start) end)
      end
    end
  end
  return count
end

--- Apply `fn(notes, index, start)` to what a region of `view` holds,
--- leaving the clips that `skip(clip)` names as they are. `only` names
--- the things of a selection: clip ids in the arrange view, else note ids
--- by clip (`paw.selection.ids`, `paw.selection.notes`).
function M.apply(view, region, fn, skip, only)
  if view == "arrange" then return M.apply_arrange(region, fn, skip, only) end
  -- The piano roll may edit several clips at once: each is done on its own,
  -- the region taken in its own beats, so that its notes stay in it.
  local portions = view == "pianoroll" and paw.roll_clips and paw.roll_clips.portions() or {}
  if #portions > 1 then
    local count = 0
    for i, portion in ipairs(portions) do
      if not (skip and skip(portion.clip)) then
        local mine = paw.util.merge(region, { c0 = region.c0 - portion.offset, c1 = region.c1 - portion.offset })
        count = count
          + M.apply_to_clip(
            portion.clip,
            function(list) return edit.roll.inside_each(list, mine, portion.clip.id, only) end,
            function(notes) return fn(notes, i, portion.start) end
          )
      end
    end
    return count
  end
  local clip = M.view_clip(view)
  if not clip or (skip and skip(clip)) then return 0 end
  return M.apply_to_clip(
    clip,
    function(list) return edit.roll.inside_each(list, region, clip.id, only) end,
    function(notes) return fn(notes, 1, clip:get().start) end
  )
end

-- Operators ---------------------------------------------------------------------

--- Every operator: { lhs, desc, views, pitched }, for the help and the tests.
M.operators = {}
--- What an operator says when it is done in place of its description and
--- the count of notes: its `fn` sets it.
M.said = nil

--- Define a musical operator: `fn(notes, amount, info)` returns the new
--- notes; `amount` is the count typed in visual mode, or nil; `info.index`
--- counts the clips done by one use (arrange regions reach several), and
--- `info.start` is the start of the clip in the song. A
--- `pitched` operator changes pitches and leaves drum parts alone.
function M.operator(lhs, desc, views, fn, pitched)
  M.operators[#M.operators + 1] = { lhs = lhs, desc = desc, views = views, pitched = pitched }
  for _, view in ipairs(views) do
    keymap.operator(lhs, function(sel, ctx)
      local amount = ctx.mode == "x" and ctx.count or nil
      local drums = 0
      local skip = pitched
        and function(clip)
          if not M.on_drum_part(clip) then return false end
          drums = drums + 1
          return true
        end
      local count = 0
      M.said = nil
      M.on_set(sel, function(region, only)
        count = count
          + M.apply(
            view,
            region,
            function(notes, index, start)
              return fn(notes, amount, { index = index, view = view, ctx = ctx, start = start })
            end,
            skip,
            only
          )
      end)
      if count == 0 and drums == 0 then
        paw.notify(lhs .. ": no notes here to change", "warn")
      elseif count > 0 then
        paw.notify(M.said or string.format("%s: %d note%s", desc, count, count == 1 and "" or "s"))
      end
      if drums > 0 then
        paw.notify(
          string.format(
            "left %d clip%s of drum parts alone: their pitches are drum sounds",
            drums,
            drums == 1 and "" or "s"
          ),
          "warn"
        )
      end
    end, { view = view, desc = desc })
  end
end

local function opt(name) return paw.opt["musicops_" .. name] end
local function pct(amount) return amount and amount / 100 end

local seeds = 0
local function seed()
  local fixed = opt("seed")
  if fixed then return fixed end
  seeds = seeds + 1
  return math.floor(api.now() * 1000 + seeds) % 2147483646
end

--- The functions of the module that change how notes play and not what is
--- written: the page of a score stays as it is (`paw.written`).
local plays = {}
for _, name in ipairs({ "humanize", "strum", "legato", "staccato", "quantize", "remove_overlaps" }) do
  plays[name] = function(notes, opts) return paw.written.played(notes, mo[name](notes, opts)), true end
end

--- The functions of the module that make other music of the notes: they make
--- the same of the notes as they are written.
local moves = {
  arpeggiate = function(notes, opts)
    return paw.written.moved(
      notes,
      function(list, page) return mo.arpeggiate(list, page and paw.util.merge(opts, { gate = 1 }) or opts) end
    )
  end,
}
for _, name in ipairs({ "stretch", "double_time", "half_time", "set_length" }) do
  moves[name] = function(notes, opts)
    return paw.written.moved(notes, function(list) return mo[name](list, opts) end)
  end
end
--- The notes of a clip that starts at the beat `start` of the song, the last
--- one first. The lines of a grid that swings stay where they are.
function moves.reverse(notes, start) return paw.written.moved(notes, mo.reverse, start) end

local last_seed
local op = M.operator
keymap.group("gz", "music ops")
op("gzh", "Humanize timing and velocity", ALL, function(notes, amount, info)
  if info.index == 1 then
    last_seed = seed()
    M.said = string.format("humanized, seed %d (:lua paw.opt.musicops_seed = %d repeats it)", last_seed, last_seed)
  end
  return plays.humanize(notes, {
    timing = pct(amount) or opt("humanize_timing"),
    velocity = amount or opt("humanize_velocity"),
    length = opt("humanize_length"),
    seed = last_seed + info.index - 1,
  })
end)
op(
  "gzs",
  "Strum chords upwards",
  ALL,
  function(notes, amount)
    return plays.strum(notes, { step = pct(amount) or opt("strum"), dir = "up", tolerance = opt("together") })
  end
)
op(
  "gzS",
  "Strum chords downwards",
  ALL,
  function(notes, amount)
    return plays.strum(notes, { step = pct(amount) or opt("strum"), dir = "down", tolerance = opt("together") })
  end
)
for lhs, mode in pairs({ gzp = "up", gzP = "down", gzb = "updown", gzB = "played" }) do
  op(
    lhs,
    "Arpeggiate chords " .. (mode == "played" and "as played" or mode),
    ALL,
    function(notes, amount)
      return moves.arpeggiate(notes, {
        mode = mode,
        step = amount and 1 / amount or opt("arp_step") or paw.editor.step(),
        gate = opt("arp_gate"),
        tolerance = opt("together"),
      })
    end
  )
end
op(
  "gzl",
  "Legato: hold each note to the next",
  ALL,
  function(notes) return plays.legato(notes, { gap = opt("legato_gap") }) end
)
op(
  "gzt",
  "Staccato: shorten the notes",
  ALL,
  function(notes, amount) return plays.staccato(notes, { factor = pct(amount) or opt("staccato") }) end
)
op(
  "gzq",
  "Quantize, with strength and swing",
  ALL,
  function(notes, amount, info)
    return plays.quantize(notes, {
      grid = paw.editor.step(),
      strength = pct(amount) or opt("strength"),
      swing = opt("swing"),
      offset = info.start,
    })
  end
)
op(
  "gzw",
  "Quantize with swing",
  ALL,
  function(notes, amount, info)
    return plays.quantize(notes, {
      grid = paw.editor.step(),
      strength = opt("strength"),
      swing = pct(amount) or opt("swing_amount"),
      offset = info.start,
    })
  end
)
op("gz>", "Crescendo", ALL, function(notes, amount) return mo.crescendo(notes, { amount = amount or opt("ramp") }) end)
op(
  "gz<lt>",
  "Diminuendo",
  ALL,
  function(notes, amount) return mo.diminuendo(notes, { amount = amount or opt("ramp") }) end
)
op(
  "gzc",
  "Compress velocities towards their average",
  ALL,
  function(notes, amount) return mo.compress(notes, { ratio = pct(amount) or opt("compress") }) end
)
op(
  "gzv",
  "Even out velocities: all the average, or the count",
  ALL,
  function(notes, amount) return mo.set_velocity(notes, { velocity = amount }) end
)
op(
  "gze",
  "Accent the notes on the beat",
  ALL,
  function(notes, amount) return mo.accent(notes, { amount = amount or opt("accent"), grid = 1 }) end
)
op("gzr", "Reverse in time", ALL, function(notes, _, info) return moves.reverse(notes, info.start) end)
op("gzd", "Double time: twice as fast", ALL, function(notes) return moves.double_time(notes) end)
op("gzD", "Half time: half as fast", ALL, function(notes) return moves.half_time(notes) end)
op(
  "gzu",
  "Invert chords upwards",
  ALL,
  function(notes, amount) return mo.invert(notes, { dir = 1, times = amount or 1, tolerance = opt("together") }) end,
  true
)
op(
  "gzU",
  "Invert chords downwards",
  ALL,
  function(notes, amount) return mo.invert(notes, { dir = -1, times = amount or 1, tolerance = opt("together") }) end,
  true
)
op(
  "gzk",
  "Up a step of the scale",
  ALL,
  function(notes, amount) return mo.transpose_scale(notes, amount or 1, scale.current()) end,
  true
)
op(
  "gzj",
  "Down a step of the scale",
  ALL,
  function(notes, amount) return mo.transpose_scale(notes, -(amount or 1), scale.current()) end,
  true
)
op(
  "gzn",
  "Snap to the scale",
  ALL,
  function(notes) return mo.snap_scale(notes, scale.current(), { dir = opt("snap") }) end,
  true
)
op(
  "gzm",
  "Mirror the melody around its first note, in the scale",
  ALL,
  function(notes) return mo.mirror(notes, { key = opt("mirror_chromatic") and nil or scale.current() }) end,
  true
)
op(
  "gzo",
  "Double an octave up",
  ALL,
  function(notes, amount) return mo.add_octave(notes, { by = 12 * (amount or 1) }) end,
  true
)
op(
  "gzO",
  "Double an octave down",
  ALL,
  function(notes, amount) return mo.add_octave(notes, { by = -12 * (amount or 1) }) end,
  true
)
op("gzx", "Remove overlapping notes of a pitch", ALL, function(notes) return plays.remove_overlaps(notes) end)

-- Key and scale -----------------------------------------------------------------------

paw.on("key.changed", function(event) paw.emit("musicops.key", { key = event.key }) end)
paw.command(
  "musicops.scales",
  function() paw.ui.page("Scales", paw.harmony.scale_names()) end,
  { desc = "List the scales `key` knows" }
)

local function lock(ctx)
  local arg = ctx and ctx.args and ctx.args[1]
  if arg == nil then
    paw.opt.musicops_scale_lock = not paw.opt.musicops_scale_lock
  else
    paw.opt.musicops_scale_lock = arg == true or arg == "on" or arg == 1
  end
  paw.notify(
    "scale lock " .. (paw.opt.musicops_scale_lock and ("on: " .. paw.harmony.key_name(scale.current())) or "off")
  )
end
paw.command(
  "musicops.lock",
  lock,
  { desc = "Keep note entry and transposing in the key: `musicops.lock on|off`, alone toggles" }
)
keymap.set("gzL", function() lock() end, { desc = "Scale lock on or off", repeatable = false })

--- Apply a function of the module to the notes of the clip being edited:
--- `:musicops.apply humanize timing=0.05 seed=3`, `:musicops.apply transpose_scale 2`.
local APPLY = {
  humanize = true,
  quantize = true,
  legato = true,
  staccato = true,
  set_length = true,
  reverse = true,
  stretch = true,
  double_time = true,
  half_time = true,
  strum = true,
  arpeggiate = true,
  invert = true,
  add_octave = true,
  transpose = true,
  transpose_scale = true,
  snap_scale = true,
  mirror = true,
  ramp = true,
  crescendo = true,
  diminuendo = true,
  compress = true,
  set_velocity = true,
  accent = true,
  remove_overlaps = true,
}
paw.command("musicops.apply", function(ctx)
  local name = ctx.args[1]
  if not APPLY[name] then
    local names = {}
    for k in pairs(APPLY) do
      names[#names + 1] = k
    end
    table.sort(names)
    return paw.notify("usage: musicops.apply <" .. table.concat(names, "|") .. "> name=value ...", "warn")
  end
  local opts = {}
  for k, v in pairs(ctx.args) do
    if type(k) == "string" then opts[k] = v end
  end
  local clip = M.view_clip(paw.ui.focused)
  if not clip then
    local at = paw.cursor.clip()
    clip = at and at.kind == "midi" and at or nil
  end
  if not clip then return paw.notify("no MIDI clip to change", "warn") end
  M.apply_to_clip(clip, function(list)
    local all = {}
    for i = 1, #list do
      all[i] = true
    end
    return all
  end, function(notes)
    if name == "transpose" then return mo.transpose(notes, ctx.args[2] or opts.by) end
    if name == "transpose_scale" then return mo.transpose_scale(notes, ctx.args[2] or opts.by, opts.key) end
    if name == "snap_scale" then return mo.snap_scale(notes, opts.key, opts) end
    if name == "mirror" and opts.key == true then opts.key = scale.current() end
    return (plays[name] or moves[name] or mo[name])(notes, opts)
  end)
end, { desc = "Apply a musicops function to the clip being edited: `musicops.apply humanize seed=3`" })

-- Scale lock: entering notes and moving them stays in the key -----------------------------
--
-- With `musicops_scale_lock` on, the piano roll's insert-mode keys enter the
-- nearest pitch of the key, and `<C-a>` `<C-x>` move notes by scale steps in
-- the piano roll (normal and visual mode). These replace the runtime's mappings and hand back to them while
-- the lock is off.

paw.state.musicops_originals = paw.state.musicops_originals or {}
local saved = paw.state.musicops_originals

local function original(mode, view, lhs)
  local id = mode .. "|" .. view .. "|" .. lhs
  local want = table.concat(keymap.parse(lhs))
  for _, m in ipairs(keymap.list(mode, view)) do
    if m.scope == view and table.concat(m.keys) == want and not m.musicops then saved[id] = m end
  end
  return saved[id]
end

local function call(m, ...)
  if not m then return end
  if m.operator and m.each then
    local sel, ctx = ...
    return paw.selection.each(sel, function(region, member)
      ctx.member = member
      m.operator(region, ctx)
    end)
  end
  if m.operator then return m.operator(...) end
  if type(m.rhs) == "function" then return m.rhs(...) end
  if type(m.rhs) == "string" then return paw.commands.exec(m.rhs, ...) end
end

local function locked() return paw.opt.musicops_scale_lock end

--- Put the scale-lock mappings in place over the runtime's.
function M.install_locks()
  -- Insert mode drawing: the note being drawn moves by steps of the scale.
  for lhs, dir in pairs({ ["+"] = 1, ["<C-a>"] = 1, ["-"] = -1, ["<C-x>"] = -1 }) do
    local orig = original("i", "pianoroll", lhs)
    keymap.set(lhs, function(ctx)
      if not locked() then return call(orig, ctx) end
      paw.roll_draw.pitch(dir, function(pitch, n) return paw.harmony.step(scale.current(), pitch, dir * n) end)
    end, { view = "pianoroll", mode = "i", desc = orig and orig.desc, musicops = true })
  end

  -- `+` `-` are the pitch as `Ctrl-a` `Ctrl-x` are (docs/reference/key-rule.md).
  for lhs, dir in pairs({ ["<C-a>"] = 1, ["<C-x>"] = -1, ["+"] = 1, ["-"] = -1 }) do
    local orig = original("n", "pianoroll", lhs)
    keymap.set(lhs, function(ctx)
      if not locked() then return call(orig, ctx) end
      local roll = paw.ui.views:get("pianoroll")
      local key, to = scale.current(), nil
      if
        roll:change(function(n)
          n.pitch = math.max(0, math.min(127, paw.harmony.step(key, n.pitch, dir * (ctx.count or 1))))
          to = n.pitch
        end)
      then
        roll:move_pitch(to - roll.pitch)
      end
    end, { view = "pianoroll", desc = orig and orig.desc, role = orig and orig.role, musicops = true })

    for _, view in ipairs(NOTES) do
      local xorig = original("x", view, lhs)
      keymap.set(lhs, nil, {
        view = view,
        mode = "x",
        desc = xorig and xorig.desc,
        musicops = true,
        operator = function(sel, ctx)
          if not locked() then return call(xorig, sel, ctx) end
          M.on_set(sel, function(region, only)
            M.apply(
              view,
              region,
              function(notes) return mo.transpose_scale(notes, dir * (ctx.count or 1), scale.current()) end,
              nil,
              only
            )
          end)
        end,
      })
    end
  end
end

M.install_locks()

return M
