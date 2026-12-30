local api = require("paw.api")
local consts = require("paw.types.consts")
local command = require("paw.command")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local producers = require("paw.producers")
local songmaster = require("paw.songmaster")
local freeze_block = require("paw.freeze_block")
local messages = require("paw.messages")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type objects = require("paw.objects")
local type RenderModule = require("paw.render")

--- What `M.freeze` takes: `tail`, the seconds rendered after the end (2);
--- `through`, for a block inside a subproject, the blocks that place it in
--- the song; `wait`, to wait for the file, for a script.
local record Options
  tail: number
  through: {integer}
  wait: boolean
  background: boolean
end

--- What `M.render_opts` gives: the options of `paw.render` for a render
--- of a part as its freeze plays it.
local type RenderOpts = RenderModule.Options

--- `paw.freeze`: a part, a group or a block of a subproject rendered in
--- place to a sound file, which then plays in place of it, so that its
--- devices rest. A freeze is a render with replace: the file is a clip on
--- the lane `Freeze` of the part, whose take keeps the provenance of the
--- render (the producer `freeze`, the devices that it holds and the key of
--- what it was made from). While that clip plays, the kernel plays the
--- file in place of the clips and devices of the part and of every part
--- that sounds through it, and holds those devices. The fader, pan, mute
--- and sends stay live. The clips, notes and devices are not touched.
---
--- The render runs in the background as a bake of the producer `freeze`
--- (tier bake): the part plays live until the file is ready, then plays
--- the file. The swap is one undo step: `u` plays the part live again.
--- The bake cache keeps the file under the key of its job, so a freeze of
--- the same content again ends at once. A project that opens bakes no
--- freeze: a stale freeze plays what it holds until `:freeze`.
---
---   paw.freeze.freeze(strings)     -- render it, and play the file
---   paw.freeze.unfreeze(strings)   -- play the clips and devices again
---   paw.freeze.state(violins)      -- "frozen", "held" (inside a frozen group) or nil
---
--- Editing what a frozen part plays asks whether to unfreeze it: the edit
--- is not heard until it is.
local record M
  type Options = Options
end

--- The tail of a freeze when none is given, in seconds.
local TAIL = 2

--- The freezes that bake, by the key of their bake: what each freezes.
local record Baking
  job: producers.Job
  ask: types.RenderBake
  name: string
  part: integer
  block: integer
  waiting: boolean
end
local baking: {string: Baking} = {}

local function id_of(part: integer | objects.Part): integer
  if part is objects.Part then
    return part.id
  end
  return part as integer
end

local part_name = api.part_get as function(id: integer, key: string): string
local part_output = api.part_get as function(id: integer, key: string): integer
local part_nest = part_output
local nest_name = api.nest_get as function(id: integer, key: string): string

--- "frozen", "held" (its sound is in a frozen part it feeds), or nil.
function M.state(part: integer | objects.Part): string
  return api.freeze_played(id_of(part))
end

--- True while part `part` plays its file.
function M.frozen(part: integer | objects.Part): boolean
  return M.state(part) == "frozen" or nil
end

--- The frozen part that a part sounds through, if any: the one whose file
--- holds its sound.
function M.holder(part: integer | objects.Part): integer
  local ok, out = pcall(part_output, id_of(part), "output") as (boolean, integer)
  local at, steps = ok and out, 0
  while at and at ~= 0 and steps < 64 do
    if M.frozen(at) then
      return at
    end
    local found, next_out = pcall(part_output, at, "output") as (boolean, integer)
    at, steps = found and next_out or nil, steps + 1
  end
  return nil
end

--- The freeze that bakes for part `part` or block `block`, or nil.
local function bake_of(part: integer, block: integer): Baking
  for _, b in pairs(baking) do
    if (part and b.part == part) or (block and b.block == block) then
      return b
    end
  end
  return nil
end

--- True when the freeze of part `part` rests: the part is inside a
--- subproject, and the blocks do not play it where they did when the file
--- was made. The part plays live then.
function M.resting(part: integer | objects.Part): boolean
  local state = api.freeze_state(id_of(part), nil)
  return state ~= nil and state.resting
end

--- Why the freeze of part `id` rests, and what to type.
local function rest_words(id: integer): string
  local state = api.freeze_state(id, nil)
  local placed = state ~= nil and state.key ~= nil and state.key.blocks ~= nil
  local why = "its frozen file was not made for its place in the song"
  if placed and not part_nest(id, "nest") then
    why = "its frozen file was made in a subproject"
  elseif placed then
    local moved: {string} = {}
    for _, piece in ipairs(state.changed) do
      if piece == "tempo" or piece == "blocks" then
        moved[#moved + 1] = piece
      end
    end
    local pieces = #moved > 0 and " (" .. table.concat(moved, ", ") .. ")" or ""
    why = "its place in the song changed since its freeze" .. pieces
  end
  return why .. ". `:freeze` renders it again"
end

--- What `K` says of a frozen part, or of a part held in one: "frozen, up
--- to date", "frozen, stale: Drums changed since: devices", "held in
--- Drums, which is frozen, up to date". "freezing" while its freeze
--- bakes. Nil for a part that plays live.
function M.describe(part: integer | objects.Part): string
  local id = id_of(part)
  local holder = M.holder(id)
  local frozen = holder or (M.frozen(id) and id)
  if not frozen then
    if bake_of(id, nil) then
      return "freezing: it plays live until the file is ready"
    end
    return M.resting(id) and "live: " .. rest_words(id) or nil
  end
  local name = part_name(frozen, "name")
  local state = api.freeze_state(frozen, nil)
  local words = state and freeze_block.words(name, state)
  local text = holder and string.format("held in %s, which is frozen", name) or "frozen"
  return words and text .. ", " .. words or text
end

--- The render options of a freeze: the whole song from its start, the
--- part alone before its fader, as 32-bit float. So the file plays
--- what the part did.
function M.render_opts(part: integer, opts?: Options): RenderOpts
  return {
    freeze = part,
    start = 0,
    tail = opts and opts.tail or TAIL,
    bits = 32,
    master = false,
    background = opts and opts.background,
  }
end

producers.define(
  "freeze",
  {
    tier = "bake",
    title = "freeze",
    job = function(run: contracts.ProducerRun): types.Meta return run.params end,
  } as contracts.ProducerKind
)

--- Play the file of the bake `key` in place of what it rendered, as one
--- undo step, and say so.
local bake: function(ask: types.RenderBake, name: string, opts?: Options): string

local function apply(key: string, b: Baking)
  api.undo_checkpoint()
  local ok, state = pcall(api.freeze_apply, key) as (boolean, string)
  if not ok then
    paw.notify("could not freeze " .. b.name .. ": " .. messages.failure(state), "error")
    return
  elseif state == "gone" then
    return
  elseif state == "changed" then
    paw.notify(b.name .. " changed while it baked: freezing again")
    bake(b.ask, b.name)
    return
  end
  api.undo_label("freeze " .. b.name)
  api.undo_checkpoint()
  local what = b.block and "the block of " .. b.name or b.name
  paw.notify(string.format("frozen: %s · its devices rest; `:unfreeze` plays them again", what))
end

--- Start the bake of a freeze of `ask` (`paw.freeze_block.ask`, or a
--- part), named `name`. With `opts.wait`, the bake ends and is applied
--- before this returns, and the file is returned.
bake = function(ask: types.RenderBake, name: string, opts?: Options): string
  local b: Baking = {name = name, ask = ask, part = ask.part, block = ask.block, waiting = opts and opts.wait}
  b.job = producers.bake(
    "freeze",
    {params = ask as types.Meta, inputs = {}},
    function(_: string, err: string)
      baking[b.job.key] = nil
      if b.waiting then
        return
      elseif err then
        paw.notify("could not freeze " .. name .. ": " .. err, "error")
      else
        apply(b.job.key, b)
      end
    end
  )
  baking[b.job.key] = b
  if not b.waiting then
    return nil
  end
  local made_ok, made = pcall(api.bake_render_wait, b.job.key) as (boolean, string)
  baking[b.job.key] = nil
  if not made_ok then
    error(made, 0)
  end
  local apply_ok, state = pcall(api.freeze_apply, b.job.key) as (boolean, string)
  if not apply_ok then
    error(state, 0)
  elseif state == "changed" then
    return bake(ask, name, opts)
  end
  return made
end

--- Freeze a part or a group: render it in the background, and play the
--- file from then on, as one undo step. `opts.tail` is the seconds
--- rendered after the song's end (2). A part frozen before is made
--- current. With `opts.wait`, the render ends first and the file is
--- returned.
function M.freeze(part: integer | objects.Part, opts?: Options): string
  local id = id_of(part)
  if songmaster.is(id) then
    error("the master part cannot be frozen", 0)
  end
  local name = part_name(id, "name")
  local holder = M.holder(id)
  if holder then
    error(
      string.format("%s sounds through %s, which is frozen: unfreeze that first", name, part_name(holder, "name")), 0
    )
  end
  return bake({part = id, tail = opts and opts.tail}, name, opts)
end

--- Freeze block `clip` of a subproject, as `M.freeze` does a part. A block
--- inside a subproject is rendered at the place in the song of
--- `opts.through`, else of the first blocks that place it.
function M.freeze_block(clip: integer, opts?: Options): string
  local ask = freeze_block.ask(clip, {tail = opts and opts.tail, through = opts and opts.through})
  return bake(ask, freeze_block.name(clip), opts)
end

--- Stop the freeze of part `part` or block `block` that bakes. True when
--- one baked.
function M.cancel(part: integer, block: integer): boolean
  local b = bake_of(part, block)
  if not b then
    return false
  end
  baking[b.job.key] = nil
  producers.cancel(b.job)
  return true
end

--- Play a frozen part's clips and devices again, as one undo step. A
--- freeze that does not play, as when no block plays the part, goes too. The
--- file stays where it is, as undo can bring the freeze back.
function M.unfreeze(part: integer | objects.Part)
  local id = id_of(part)
  if not api.freeze_state(id, nil) then
    error(part_name(id, "name") .. " is not frozen", 0)
  end
  api.freeze_remove(id, nil)
end

--- Play the subproject of block `clip` live again.
function M.unfreeze_block(clip: integer)
  if not freeze_block.frozen(clip) then
    error("this block is not frozen", 0)
  end
  api.freeze_remove(nil, clip)
end

--- What an edit of a clip or a device is, for the question of a frozen part.
local record ItemEdit
  removed: boolean
  clip: boolean
end
local ITEM_EDITS: {string: ItemEdit} = {
  [kernel.clip_added.name] = {removed = false, clip = true},
  [kernel.clip_changed.name] = {removed = false, clip = true},
  [kernel.clip_removed.name] = {removed = true, clip = true},
  [kernel.device_added.name] = {removed = false, clip = false},
  [kernel.device_changed.name] = {removed = false, clip = false},
  [kernel.device_removed.name] = {removed = true, clip = false},
}

--- Frozen parts already asked about since they were frozen: one question
--- each, not one per note.
local asked: {integer: boolean} = {}

--- Frozen parts already told about a change of the program since they
--- were frozen: one message each. A told part still gets the question
--- at the next edit of the user.
local told: {integer: boolean} = {}

--- True when the freeze of part `part` holds what the part plays now:
--- an edit that the kernel does not count (a mark, a note of an
--- extension) leaves the file as it is.
local function up_to_date(part: integer): boolean
  local state = api.freeze_state(part, nil)
  return state ~= nil and #state.changed == 0
end

--- The frozen part that holds part `part` and that its edit makes stale,
--- the first time for `seen` only: nil when there is none, or when `seen`
--- has it already.
local function stale_holder(part: integer, seen: {integer: boolean}): integer
  local frozen = M.frozen(part) and part or M.holder(part)
  if not frozen or seen[frozen] or up_to_date(frozen) then
    return nil
  end
  seen[frozen] = true
  return frozen
end

--- Ask the user, after an edit of theirs, to unfreeze the frozen part that
--- holds part `part`.
local function ask(part: integer)
  local frozen = stale_holder(part, asked)
  if not frozen then
    return
  end
  local name = part_name(frozen, "name")
  paw.ui.ask(
    name .. " is frozen: unfreeze it to hear this edit?",
    {{key = "y", does = "unfreezes"}, {key = "n", does = "keeps it"}},
    function(key: string)
      if key == "y" then
        M.unfreeze(frozen)
        api.undo_checkpoint()
        paw.notify(name .. " is unfrozen")
      elseif key == "n" then
        paw.notify(name .. " stays frozen: the edit is heard once it is unfrozen (`:unfreeze`)")
      else
        paw.notify("the question about " .. name .. " is closed: :unfreeze " .. name .. " unfreezes it")
      end
    end
  )
end

--- Tell, with no question, of a change that paw or a plugin made to the
--- frozen part that holds part `part`: no action of the user asked for it.
local function tell(part: integer, how: ItemEdit)
  local frozen = stale_holder(part, told)
  if not frozen then
    return
  end
  local name = part_name(frozen, "name")
  local what = how.clip and "its clips" or "its plugin"
  paw.notify(string.format("%s is frozen: a change of %s plays after :unfreeze %s", name, what, name))
end

--- True when part `part` is gone: a clip or device removed with its part.
local function gone(part: integer): boolean
  for _, id in ipairs(api.part_list({all = true})) do
    if id == part then
      return false
    end
  end
  return true
end

--- True when clip `id` of frozen part `part` is the clip of its file: the
--- freeze put it there, and it is not an edit of what the file plays.
local function file_clip(id: integer, part: integer): boolean
  local ok, c = pcall(api.clip_get, id) as (boolean, types.Clip)
  if not ok or c.kind ~= "audio" then
    return false
  end
  local state = api.freeze_state(part, nil)
  return state ~= nil and state.file == c.file
end

--- Ask or tell about the frozen part of item `id` of part `part` that an
--- edit changed: ask after an edit of the user, tell after a change of the
--- program. True when no other edit of that part in the list can change
--- the answer: the part is gone, has no freeze, or was asked about.
local function edited(id: integer, part: integer, how: ItemEdit, user: boolean): boolean
  if how.removed and gone(part) then
    return true
  end
  if not M.state(part) then
    return true
  end
  if how.clip and not how.removed and M.frozen(part) and file_clip(id, part) then
    return false
  end
  if user then
    ask(part)
  else
    tell(part, how)
  end
  return true
end

--- The parts whose freeze rests and that the user was told about.
local told_resting: {integer: boolean} = {}

--- The most parts that the message of the freezes that rest names.
local MOST_NAMED = 3

--- `ids` as names, each with its subproject and one time, the first few of
--- them and then a count.
local function named(ids: {integer}): string
  local labels: {string} = {}
  local seen: {string: boolean} = {}
  local left = 0
  for _, id in ipairs(ids) do
    local nest = part_nest(id, "nest")
    local label = part_name(id, "name") .. (nest and " in " .. nest_name(nest, "name") or "")
    if #labels < MOST_NAMED and not seen[label] then
      seen[label] = true
      labels[#labels + 1] = label
    elseif not seen[label] then
      left = left + 1
    end
  end
  if left > 0 then
    return string.format("%s and %d more", table.concat(labels, ", "), left)
  end
  local last = table.remove(labels)
  return #labels > 0 and table.concat(labels, ", ") .. " and " .. last or last
end

--- Tell of each part that began to play live because its freeze rests, in
--- the change `list`: one time for a project that opens.
local function tell_resting(list: kernel.Changes)
  for _, name in ipairs(list.name) do
    if name == kernel.project_loaded.name then
      told_resting = {}
    end
  end
  local now: {integer: boolean} = {}
  local fresh: {integer} = {}
  for _, id in ipairs(api.freeze_resting()) do
    now[id] = true
    if not told_resting[id] then
      fresh[#fresh + 1] = id
    end
  end
  told_resting = now
  if #fresh == 1 then
    paw.notify(string.format("%s plays live: %s", part_name(fresh[1], "name"), rest_words(fresh[1])))
  elseif #fresh > 1 then
    paw.notify(
      named(fresh)
        .. " play live: their place in the song is not that of their frozen files. `:freeze` renders each again"
    )
  end
end

events.on(kernel.project_loaded, function() baking = {} end)
events.on(
  kernel.changes,
  function(list: kernel.Changes)
    tell_resting(list)
    local settled: {integer: boolean} = {}
    for i = 1, #list.name do
      local name = list.name[i]
      local how = ITEM_EDITS[name]
      local part = list.part[i]
      if how and part ~= consts.NO_ITEM and not settled[part] and not list.restored[i] then
        settled[part] = edited(list.id[i], part, how, list.user[i])
      elseif name == kernel.part_changed.name then
        local id = (list.payload[i] as kernel.PartChange).id
        if not M.frozen(id) then
          asked[id], told[id] = nil, nil
        end
      end
    end
  end
)

--- The parts a freeze command is about: a range of parts, those named,
--- or the cursor's part.
local function chosen(ctx: contracts.CommandContext): {integer}
  if ctx.range and ctx.range.parts then
    return ctx.range.parts
  end
  local name = ctx.args[1]
  if name and name ~= true then
    local wanted = tostring(name):lower()
    for _, id in ipairs(paw.scope.parts()) do
      if part_name(id, "name"):lower() == wanted then
        return {id}
      end
    end
    for _, id in ipairs(paw.scope.parts()) do
      if part_name(id, "name"):lower():find(wanted, 1, true) then
        return {id}
      end
    end
    error("no part `" .. tostring(name) .. "`", 0)
  end
  local id = paw.cursor.part_id()
  if not id then
    error("no part selected", 0)
  end
  return {id}
end

local function part_names(): {string}
  local out: {string} = {}
  for _, id in ipairs(paw.scope.parts()) do
    out[#out + 1] = part_name(id, "name")
  end
  return out
end

--- The block of a subproject under the cursor, when a freeze command names
--- no part: the clip's id, or nil.
local function chosen_block(ctx: contracts.CommandContext): integer
  local name = ctx.args[1]
  if ctx.range or (name and name ~= true) then
    return nil
  end
  local clip = paw.cursor.clip()
  local c = clip and clip:get()
  return c and c.kind == "nest" and c.id or nil
end

--- The blocks that the window went into subprojects through, outer first:
--- where a block inside a subproject is rendered.
local function way_in(): {integer}
  local out: {integer} = {}
  local s = paw.scope.current()
  while s do
    if s.kind == "nest" and s.clip then
      table.insert(out, 1, s.clip)
    end
    s = s.parent
  end
  return out
end

--- True when the freeze of part `part` or block `block` plays and is up
--- to date.
local function current(part: integer, block: integer): boolean
  local state = api.freeze_state(part, block)
  return state ~= nil and state.key ~= nil and #state.changed == 0
end

local function tail_of(ctx: contracts.CommandContext): number
  return tonumber(ctx.args.tail)
end

command(
  "freeze",
  function(ctx: contracts.CommandContext)
    local block = chosen_block(ctx)
    if block then
      local name = freeze_block.name(block)
      if freeze_block.frozen(block) and current(nil, block) then
        return paw.notify(string.format("%s is frozen and up to date", name))
      end
      M.freeze_block(block, {tail = tail_of(ctx), through = way_in()})
      return paw.notify(string.format("freezing the block of %s: it plays live until the file is ready", name))
    end
    local done: {string} = {}
    local fresh: {string} = {}
    for _, id in ipairs(chosen(ctx)) do
      if M.frozen(id) and current(id, nil) then
        fresh[#fresh + 1] = part_name(id, "name")
      else
        M.freeze(id, {tail = tail_of(ctx)})
        done[#done + 1] = part_name(id, "name")
      end
    end
    if #done == 0 then
      return paw.notify(table.concat(fresh, ", ") .. " is frozen and up to date")
    end
    paw.notify(string.format("freezing %s: it plays live until the file is ready", table.concat(done, ", ")))
  end,
  {
    desc = "Render the part or group in place, or the block of a subproject at the cursor, in the background, and play that, its devices at rest: `freeze`, `freeze Strings`, `:t2,t4freeze`, `freeze tail=4`",
    range = true,
    complete = part_names,
  }
)

command(
  "unfreeze",
  function(ctx: contracts.CommandContext)
    local block = chosen_block(ctx)
    if block then
      local name = freeze_block.name(block)
      if M.cancel(nil, block) then
        return paw.notify("the freeze of the block of " .. name .. " is cancelled")
      end
      M.unfreeze_block(block)
      return paw.notify("unfrozen: the block of " .. name)
    end
    local done: {string} = {}
    local cancelled: {string} = {}
    for _, id in ipairs(chosen(ctx)) do
      if M.cancel(id, nil) then
        cancelled[#cancelled + 1] = part_name(id, "name")
      else
        local which = M.frozen(id) and id or M.holder(id) or id
        M.unfreeze(which)
        done[#done + 1] = part_name(which, "name")
      end
    end
    if #done == 0 then
      return paw.notify("the freeze of " .. table.concat(cancelled, ", ") .. " is cancelled")
    end
    paw.notify("unfrozen: " .. table.concat(done, ", "))
  end,
  {
    desc = "Play a frozen part's clips and devices again, or the subproject of a frozen block at the cursor; stop a freeze that bakes: `unfreeze`, `unfreeze Strings`",
    range = true,
    complete = part_names,
  }
)

return M
