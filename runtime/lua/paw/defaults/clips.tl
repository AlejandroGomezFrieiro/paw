-- The default commands and keys: clips. Loaded by paw/defaults.tl;
-- like it, it uses nothing but the public `paw` module.
local type contracts = require("paw.contracts")
local type ObjectsModule = require("paw.objects")
local type OptionModule = require("paw.options")
local type types = require("paw.types")
local type Modifier = types.Modifier
local type Stack = paw.modifiers.Stack
local type FormatsModule = require("paw.formats")
local type Context = paw.command.Context
local type Result = paw.command.Result
local type Part = ObjectsModule.Part
local type Clip = ObjectsModule.Clip
local api = paw.api
local messages = require("paw.messages")
local opening = require("paw.opening")
local command = paw.command
local cursor = paw.cursor
local timegrid = paw.timegrid
local keymap, edit = paw.keymap, paw.edit
local common = require("paw.defaults.common")
local need_clip, plain_folder = common.need_clip, opening.plain_folder

paw.is_audio_file = opening.is_audio_file
paw.import_audio = opening.import_audio
paw.is_chain_file = opening.is_chain_file
paw.open_chain = opening.open_chain
paw.open = opening.open

command.define(
  "clip.add",
  function(ctx: Context): Result
    local part = ctx.part as Part
    if ctx.args[1] ~= nil then
      error("clip.add puts a clip at the cursor and takes length= and name=: `clip.add length=8`", 0)
    end
    local length = ctx.args.length == nil and paw.opt.clip_length or tonumber(ctx.args.length)
    if not length or not (length > 0 and length < math.huge) then
      error("a clip's length is a number of beats above 0, not " .. tostring(ctx.args.length), 0)
    end
    local name = ctx.args.name
    local opts: ObjectsModule.ClipInput = {
      start = cursor.beat, length = length * (ctx.count or 1), name = name ~= nil and tostring(name) or nil
    }
    local own = paw.part_kinds.clip_kind(part.id)
    if own then
      return paw.clip_kinds.add(part, own, opts as contracts.ClipKindArgs) as Result
    end
    return part:add_clip(opts) as Result
  end,
  {
    needs = {part = true},
    desc = "Add an empty clip at the cursor: a MIDI clip, or the clip kind of the part's kind",
  }
)
command.define(
  "clip.import",
  function(ctx: Context): Result
    local part = ctx.part as Part
    local file = ctx.args[1]
    if not file then
      return paw.notify("usage: clip.import <file.wav>", "warn")
    end
    if paw.midifile.is_midi_file(tostring(file)) then
      -- A MIDI file is one clip of all its notes, on this part.
      return paw.midifile.import(tostring(file), {part = part}).clips[1] as Result
    end
    return part:add_clip({start = cursor.beat, file = tostring(file)}) as Result
  end,
  {
    needs = {part = true},
    desc = "Add an audio or MIDI file at the cursor: `clip.import take.wav`, `clip.import riff.mid`",
    complete = {"audio_files"},
  }
)

--- What a MIDI file brought in or opened came to, said.
local function midi_said(path: string, notes: integer, parts: integer, skipped: string): string
  local name = path:match("([^/]+)$") or path
  local text = string.format("%s: %d notes on %d part%s", name, notes, parts, parts == 1 and "" or "s")
  if skipped then
    text = text .. "; left out: " .. skipped
  end
  return text
end

-- Standard MIDI files, a format as any other (paw/formats.tl). `:import`
-- puts the file's parts at the cursor (`tempo=yes`: its tempo map too),
-- `:open` makes a new project of it. `:export` writes MIDI files with its
-- own grammar (paw/export.tl); `paw.formats.export` writes the whole project.
paw.formats.register(
  {
    name = "midi",
    desc = "Standard MIDI files",
    extensions = paw.midifile.extensions,
    import = function(path: string, opts: FormatsModule.Options): FormatsModule.Result
      if not opts.merge then
        local opened = paw.midifile.open(path)
        return "opened "
          .. midi_said(path, opened.notes, #opened.parts, opened.skipped)
          .. " (`:w` asks where to save it)"
      end
      local tempo = opts.args.tempo
      local done = paw.midifile.import(path, {tempo = tempo == true or tempo == "yes" or tempo == "on"})
      return "imported " .. midi_said(path, done.notes, #done.parts, done.skipped)
    end,
    export = function(path: string): FormatsModule.Result
      local notes = paw.midifile.export(path)
      local said: FormatsModule.Said = {
        said = string.format("exported %d notes to %s", notes, path), losses = paw.midifile.last_export.losses
      }
      return said
    end,
  }
)

--- The named words of a command, for a format of files.
local function named_args(ctx: Context, into: {string: FormatsModule.Arg})
  for k, v in pairs(ctx.args as {string | integer: contracts.CommandArg}) do
    if k is string then
      into[k] = v
    end
  end
end

command(
  "import",
  function(ctx: Context)
    local args: {string: FormatsModule.Arg}
    local function bring(path: string)
      -- A project folder: a subproject that refers to it, on its own row.
      local project = path:gsub("/+$", ""):gsub("/project%.toml$", "")
      if paw.files.is_dir(project) and paw.project.is_folder(project) then
        local ok, message = pcall(paw.nest.import, project) as (boolean, string)
        if not ok then
          return paw.notify("could not import " .. path .. ": " .. messages.reason(message), "error")
        end
        return paw.notify(message)
      end
      -- A part folder (one with a part.json): a part that refers to it.
      local folder = path:gsub("/+$", ""):gsub("/part%.json$", "")
      if paw.files.is_dir(folder) and io.open(folder .. "/part.json") then
        local ok, id = pcall(api.part_import_folder, folder, cursor.index() and cursor.index() + 1 or nil)
          as (boolean, integer)
        if not ok then
          return paw.notify("could not import " .. path .. ": " .. messages.reason(id as string), "error")
        end
        local part = paw.part(id)
        cursor.set_part(part)
        return paw.notify(
          string.format(
            "imported the part “%s” from %s; it refers to the folder until you edit it", part.name, folder
          )
        )
      end
      -- A chain file: the devices of the part at the cursor.
      if opening.is_chain_file(path) then
        local part = cursor.part_id() and paw.part(cursor.part_id())
        if not part then
          return paw.notify("put the cursor on a part first: the chain goes on it", "warn")
        end
        local ok, n = pcall(api.part_chain_file, part.id, path, true) as (boolean, integer)
        if not ok then
          return paw.notify("could not import " .. path .. ": " .. messages.reason(n as string), "error")
        end
        return paw.notify(
          string.format(
            "the chain of %s (%d device%s) is on part “%s”; it refers to the file until you edit it",
            path,
            n,
            n == 1 and "" or "s",
            part.name
          )
        )
      end
      if paw.midifile.is_clip_file(path) then
        local part = cursor.part_id() and paw.part(cursor.part_id())
        if not part or part.master then
          part = paw.add_part({name = (path:match("([^/]+)$") or path):gsub("%.[^.]+$", "")})
        end
        local ok, clip = pcall(paw.midifile.import_clip, path, part, cursor.beat) as (boolean, Clip)
        if not ok then
          return paw.notify("could not import " .. path .. ": " .. messages.reason(clip as string), "error")
        end
        return paw.notify(
          string.format(
            "imported %s: %d notes on part “%s”; it refers to the file until you edit it",
            path:match("([^/]+)$") or path,
            clip.note_count or #clip:notes(),
            part.name
          )
        )
      end
      -- A file of another program: its format (paw/formats.tl).
      if paw.formats.for_path(path, "import") then
        paw.formats.import(path, {merge = true, args = args as {string | integer: FormatsModule.Arg}})
        return
      end
      local ok, clip, cues, left_out, limit = pcall(
        opening.import_audio, path, {part = ctx.args.part as number | string}
      ) as (boolean, Clip, integer, integer, integer)
      if not ok then
        return paw.notify("could not import " .. path .. ": " .. tostring(clip), "error")
      end
      local more = ""
      if left_out > 0 then
        more = string.format("; paw reads at most %d cue points, and left out %d", limit, left_out)
      end
      paw.notify(
        string.format(
          "imported %s: %.1f beats on part “%s”%s%s",
          path:match("([^/]+)$") or path,
          clip.length,
          clip:part().name,
          cues > 0 and string.format(", %d cue point%s as marks", cues, cues == 1 and "" or "s") or "",
          more
        ),
        left_out > 0 and "warn" or nil
      )
    end
    -- `tempo=yes` and other `key=value` words at the end of the line, the
    -- path being the rest.
    local path: string
    path, args = paw.formats.split_args(tostring(ctx.args[1] or ""))
    named_args(ctx, args)
    if path ~= "" then
      return bring(paw.files.path(path))
    end
    local endings: {string} = {}
    for _, list in ipairs({opening.audio_extensions, paw.formats.extensions("import")}) do
      for _, ext in ipairs(list) do
        endings[#endings + 1] = ext
      end
    end
    paw.pick.file({title = "Import", extensions = endings, on_choose = bring})
  end,
  {
    desc = "Bring a file in: a sound file on a new part, a MIDI file's parts at the cursor, a project of another program's parts (`:help formats`): `import take.mp3`, `import song.mid`, `import song.mid tempo=yes` (its tempo map too); alone, choose it from a list",
    raw = true,
    complete = "importable",
  }
)

command(
  "open",
  function(ctx: Context)
    local force = paw.project.discarding()
    local args: {string: FormatsModule.Arg} = {}
    named_args(ctx, args)
    local function go(path: string)
      if not opening.is_audio_file(path) and not paw.project.guard("open", force) then
        return
      end
      -- A file of another program says itself what it opened (paw/formats.tl).
      if paw.formats.for_path(path, "import") then
        paw.formats.import(path, {merge = false, args = args as {string | integer: FormatsModule.Arg}})
        return
      end
      local ok, err = pcall(opening.open, path) as (boolean, string)
      if not ok then
        return paw.notify("could not open " .. path .. ": " .. messages.reason(err), "error")
      end
      if paw.midifile.is_clip_file(path) then
        return paw.notify(
          "opened "
            .. (path:match("([^/]+)$") or path)
            .. " alone: `:w` writes it back, `:w song` saves a project of it"
        )
      end
      if opening.is_chain_file(path) then
        return paw.notify("opened the chain " .. path .. " alone: `:w` writes it back, `:w song` saves a project of it")
      end
      paw.notify("opened " .. path)
    end
    local path: string = ctx.args[1] ~= nil and tostring(ctx.args[1]) or nil
    -- `key=value` words at the end are for the format of the file.
    if path and path ~= "" and not plain_folder(path) and not paw.files.is_dir(path) then
      local words: {string: FormatsModule.Arg}
      path, words = paw.formats.split_args(path)
      for k, v in pairs(words) do
        args[k] = v
      end
    end
    if plain_folder(path) then
      paw.files.open(path, {here = true})
    elseif path and path ~= "" then
      go(paw.files.path(path))
    else
      paw.pick.file({title = "Open", on_choose = go})
    end
  end,
  {
    desc = "Open a project, a MIDI file or a project of another program as a new project (`:help formats`), or a sound file on a new part: `open song`, `open song.mid`, `open take.wav`; alone, choose it from a list",
    raw = true,
    complete = "files",
  }
)

-- `:export` (paw/export.tl) writes sound itself, and a file of another
-- program, by its ending, through `paw.formats`.

command(
  "set",
  function(ctx: Context)
    local word, value: contracts.CommandArg, OptionModule.Value = ctx.args[1], ctx.args[2]
    for key, v in pairs(ctx.args as {string | integer: contracts.CommandArg}) do
      if key is string then
        word, value = key, v
      end
    end
    if not word then
      paw.pick("options")
      return
    end
    local name = tostring(word)
    -- `set plugins+=Surge` and `set plugins-=Surge` add to a list and take
    -- from it, as in Vim.
    local list_name, how, item = name:match("^([%w_]+)([%+%-])=(.*)$")
    if list_name then
      if type(paw.opt[list_name]) ~= "table" then
        return paw.notify(list_name .. " is not a list option: `set " .. list_name .. "=value`", "warn")
      end
      local out: {string | number} = {}
      for _, v in ipairs(paw.opt[list_name] as {string | number}) do
        if not (how == "-" and tostring(v) == item) then
          out[#out + 1] = v
        end
      end
      if how == "+" then
        out[#out + 1] = tonumber(item) or item
      end
      local read, err = paw.option.read(list_name, out)
      if read == nil then
        return paw.notify(err, "error")
      end
      paw.opt[list_name] = read
      return paw.notify(list_name .. " = " .. paw.option.show(paw.opt[list_name]))
    end
    -- `set follow?` shows an option; a name that is none is an error, as in Vim.
    local ask = name:match("^(.-)%?$")
    if ask then
      name, value = ask, nil
    end
    -- A short name stands for its option: `set rnu` is `set relativenumber`.
    local function known(n: string): boolean
      n = paw.option.full(n)
      for _, o in ipairs(paw.option.list()) do
        if o.name == n then
          return true
        end
      end
      return false
    end
    -- The true/false forms of Vim: `set follow!` and `set invfollow` flip
    -- it, `set nofollow` sets it false, `set follow` alone sets it true.
    local flip = name:match("^(.-)!$")
    local off = not flip and not ask and not known(name) and name:match("^no(.+)$")
    local inv = not flip and not ask and not off and not known(name) and name:match("^inv(.+)$")
    local base = flip or off or inv or name
    if not known(base) then
      return paw.notify("E518: Unknown option: " .. (flip or name), "error")
    end
    base = paw.option.full(base)
    if not (flip or off or inv) then
      name = base
    end
    local boolean = type(paw.opt[base]) == "boolean"
    if flip or off or inv then
      name = base
      if not boolean then
        return paw.notify(name .. " is not a true/false option", "warn")
      end
      if value ~= nil then
        return paw.notify("E474: Invalid argument: " .. tostring(ctx.args[1]) .. " takes no value", "error")
      end
      if off then
        value = false
      else
        value = not paw.opt[name]
      end
    elseif value == nil and boolean and not ask then
      value = true
    end
    if value == nil then
      return paw.notify(name .. " = " .. paw.option.show(paw.opt[name]))
    end
    local err: string
    value, err = paw.option.read(name, value)
    if value == nil then
      return paw.notify(err, "error")
    end
    paw.opt[name] = value
    paw.notify(name .. " = " .. paw.option.show(paw.opt[name]))
  end,
  {
    desc = "Show or set an option: `set zoom 4`, `set zoom=4`, `set zoom?` shows it, `set follow` and `set nofollow` turn it on and off, `set follow!` flips it, a list `set plugins=a,b`, `+=c`, `-=a`; `set` alone lists them",
    complete = {"options"},
  }
)

command(
  "clip.remove",
  function()
    local clip = need_clip()
    if clip then
      clip:remove()
    end
  end,
  {desc = "Remove the clip under the cursor"}
)
command(
  "clip.duplicate",
  function(ctx: Context)
    local clip = ctx.clip
    -- A count makes that many copies, one after the other: `4&`.
    local copy = clip
    for _ = 1, math.max(1, ctx.count or 1) do
      copy = copy:duplicate()
    end
    cursor.set_beat(copy.start)
  end,
  {needs = {clip = true}, desc = "Repeat the clip right after itself, as many times as the count"}
)
command(
  "clip.link",
  function(ctx: Context)
    local clip = ctx.clip
    local copy = paw.clip(api.clip_link(clip.id)):get()
    cursor.set_beat(copy.start)
    paw.notify(string.format("linked copy of %s: %s, %d clips", copy.name, copy.link, copy.link_count))
  end,
  {needs = {clip = true}, desc = "Put a linked copy after the clip: the clips of a link share their notes"}
)
command(
  "clip.unlink",
  function(ctx: Context)
    local clip = ctx.clip
    local link = clip:get().link
    if not link then
      return paw.notify("the clip is not linked", "warn")
    end
    api.clip_unlink(clip.id)
    paw.notify(string.format("unlinked %s from %s", clip.name, link))
  end,
  {needs = {clip = true}, desc = "Take the clip out of its link: it keeps its notes, and edits of it stay its own"}
)
-- The modifier stack of a MIDI clip (paw/modifiers.tl). Each command
-- below changes the stack as one list in one `clip_set`: one undo step.

--- The MIDI clip under the cursor and a copy of its stack, or nil after a
--- warning.
local function stacked_clip(): Clip, Stack
  local clip = need_clip()
  if not clip then
    return nil
  end
  if not paw.clip_kinds.can(clip.kind, "modifiers") then
    paw.notify(paw.clip_kinds.refusal("modifiers"), "warn")
    return nil
  end
  return clip, paw.modifiers.copy(clip.modifiers)
end

--- The entry of `stack` that the word `n` names, by its number from 1.
local function entry_at(clip: Clip, stack: Stack, n: contracts.CommandArg): Modifier, integer
  local at = tonumber(n) as integer
  if #stack == 0 then
    error(clip.name .. " has no modifiers", 0)
  end
  if not at or at % 1 ~= 0 or at < 1 or at > #stack then
    error(string.format("%s has modifiers 1 to %d, not %s", clip.name, #stack, tostring(n)), 0)
  end
  return stack[at], at
end

--- The stack in words, one entry for each number: `1 transpose +3, 2 velocity -10`.
local function stack_text(c: types.Clip): string
  local parts: {string} = {}
  for i, m in ipairs(c.modifiers or {}) do
    parts[i] = i .. " " .. paw.modifiers.describe(m)
  end
  return #parts > 0 and table.concat(parts, ", ") or "no modifiers"
end

command(
  "clip.override",
  function(ctx: Context)
    local clip, stack = stacked_clip()
    if not clip then
      return
    end
    -- `clear` first, so that `clear transpose=2` keeps the transpose.
    local values: {string: number} = {}
    local given = ctx.args[1] == "clear"
    if given then
      values.transpose, values.velocity = 0, 0
    end
    for key, value in pairs(ctx.args as {string | integer: contracts.CommandArg}) do
      if key == 1 and given then
        -- `clear`, done.
      elseif key == "transpose" or key == "velocity" then
        local kind = key as string
        values[kind], given = tonumber(value), true
        if not values[kind] then
          error(kind .. " is a whole number, not " .. tostring(value), 0)
        end
      else
        error("usage: clip.override transpose=<semitones> velocity=<change>, or clip.override clear", 0)
      end
    end
    -- Each value goes in the first entry of its kind. A new entry goes at the
    -- top, the transpose before the velocity; a value of 0 removes the entry.
    local top = 1
    for _, kind in ipairs({"transpose", "velocity"}) do
      local value = values[kind]
      local m, at = paw.modifiers.find(stack, kind)
      if value == 0 then
        if at then
          table.remove(stack, at)
        end
      elseif value and m then
        m.params[paw.modifiers.main(kind)] = value
        top = at + 1
      elseif value then
        table.insert(stack, top, {kind = kind, params = {[paw.modifiers.main(kind)] = value}})
        top = top + 1
      end
    end
    if given then
      api.clip_set(clip.id, {modifiers = stack})
    end
    local c = clip:get()
    paw.notify(c.name .. ": " .. (paw.modifiers.text(c.modifiers) or "no modifiers"))
  end,
  {
    desc = "Play the clip transposed or louder without a change of its notes: `clip.override transpose=3`",
    complete = {"clear", "transpose=", "velocity="},
  }
)

--- The values of `clip.stack add` and `set` from the words of the command:
--- `name=value` pairs, or one bare value for the one value of a built-in
--- kind. A word that reads as a number is a number.
local function stack_params(kind: string, args: contracts.CommandArgs, first: integer): {string: contracts.CommandArg}
  local params: {string: contracts.CommandArg} = {}
  for key, value in pairs(args as {string | integer: contracts.CommandArg}) do
    if key is string then
      params[key] = tonumber(value) or value
    end
  end
  local bare = args[first]
  if bare ~= nil then
    local main = paw.modifiers.main(kind)
    if not main then
      error(kind .. " takes name=value pairs, not " .. tostring(bare), 0)
    end
    params[main] = tonumber(bare) or bare
  end
  return params
end

local STACK_USAGE = "usage: clip.stack [add <kind> <value>|set <n> <value>|on <n>|off <n>|move <n> <to>|rm <n>]"

--- Each word after `clip.stack`: what it does to the stack, and the message.
local type StackVerb = function(clip: Clip, stack: Stack, args: contracts.CommandArgs): string
local stack_verbs: {string: StackVerb} = {
  add = function(_: Clip, stack: Stack, args: contracts.CommandArgs): string
    if args[2] == nil then
      error(STACK_USAGE, 0)
    end
    local kind = tostring(args[2])
    stack[#stack + 1] = {kind = kind, params = stack_params(kind, args, 3)}
    return "added modifier " .. #stack
  end,
  set = function(clip: Clip, stack: Stack, args: contracts.CommandArgs): string
    local m, at = entry_at(clip, stack, args[2])
    local params = stack_params(m.kind, args, 3)
    for key, value in pairs(params) do
      m.params[key] = value
    end
    return "set modifier " .. at
  end,
  on = function(clip: Clip, stack: Stack, args: contracts.CommandArgs): string
    local m, at = entry_at(clip, stack, args[2])
    m.off = nil
    return "modifier " .. at .. " on"
  end,
  off = function(clip: Clip, stack: Stack, args: contracts.CommandArgs): string
    local m, at = entry_at(clip, stack, args[2])
    m.off = true
    return "modifier " .. at .. " off"
  end,
  move = function(clip: Clip, stack: Stack, args: contracts.CommandArgs): string
    local m, at = entry_at(clip, stack, args[2])
    local _, to = entry_at(clip, stack, args[3])
    table.remove(stack, at)
    table.insert(stack, to, m)
    return string.format("moved modifier %d to %d", at, to)
  end,
  rm = function(clip: Clip, stack: Stack, args: contracts.CommandArgs): string
    local _, at = entry_at(clip, stack, args[2])
    table.remove(stack, at)
    return "removed modifier " .. at
  end,
}

command(
  "clip.stack",
  function(ctx: Context)
    local clip, stack = stacked_clip()
    if not clip then
      return
    end
    local verb = ctx.args[1]
    if verb ~= nil then
      local change = stack_verbs[tostring(verb)]
      if not change then
        error(STACK_USAGE, 0)
      end
      local did = change(clip, stack, ctx.args)
      api.clip_set(clip.id, {modifiers = stack})
      return paw.notify(clip.name .. ": " .. did .. ": " .. stack_text(clip:get()))
    end
    paw.notify(clip.name .. ": " .. stack_text(clip:get()))
  end,
  {
    desc = "Show or change the clip's modifiers: `clip.stack add transpose 3`, `clip.stack off 1`, `clip.stack move 2 1`",
    complete = function(_: string, info: contracts.CompleteInfo): {string | contracts.CompleteCandidate}
      if info.index == 1 then
        return {"add", "set", "on", "off", "move", "rm"}
      end
      if info.index == 2 and info.words[1] == "add" then
        return paw.modifiers.kinds() as {string | contracts.CompleteCandidate}
      end
      return {}
    end,
  }
)

--- Render the first modifiers of the clip under the cursor into its notes.
--- `unlink` takes a linked clip out of its link first.
local function render(ctx: Context, unlink: boolean)
  local clip, stack = stacked_clip()
  if not clip then
    return
  end
  local c = clip:get()
  -- `n` or `1-n`: a render takes the first entries only.
  local word = ctx.args[1]
  local from, to: integer, integer = 1, nil
  if word ~= nil then
    local a, b = tostring(word):match("^(%d+)%-(%d+)$")
    from, to = tonumber(a) as integer or 1, tonumber(b or word) as integer
    if not to then
      error("usage: clip.render [n]: the number of modifiers from the top", 0)
    end
  end
  if from ~= 1 then
    error(
      string.format(
        "a render takes the modifiers from the top: move modifier %d to 1 first (:clip.stack move %d 1)", from, from
      ),
      0
    )
  end
  if #stack == 0 then
    error(c.name .. " has no modifiers to render", 0)
  end
  if c.link and not unlink then
    error(
      string.format("%s is linked to %d clips: :clip.render! takes it out of the link first", c.name, c.link_count), 0
    )
  end
  if c.link then
    api.clip_unlink(clip.id)
  end
  local done = paw.modifiers.render(clip.id, to)
  paw.notify(
    string.format(
      "%s: rendered %d modifiers into its notes: %d notes%s",
      c.name,
      done.modifiers,
      done.notes,
      done.dropped > 0 and string.format(", %d left out", done.dropped) or ""
    )
  )
end

command(
  "clip.render",
  function(ctx: Context) render(ctx, false) end,
  {
    desc = "Put the result of the clip's modifiers into its notes: `clip.render` for all, `clip.render 2` for the first two",
  }
)
command(
  "clip.render!",
  function(ctx: Context) render(ctx, true) end,
  {
    desc = "Take a linked clip out of its link, then render its modifiers into its notes",
  }
)
command(
  "clip.mute",
  function()
    local clip = need_clip()
    if clip then
      clip.muted = not clip.muted
    end
  end,
  {desc = "Mute or unmute the clip"}
)
command(
  "clip.move",
  function(ctx: Context)
    local clip = ctx.clip
    -- The whole clip moves by lines and keeps its offset from the grid.
    local start = timegrid.tick(clip.start)
    local by = paw.motion.relative(start, math.floor((tonumber(ctx.args.by) or 1) * (ctx.count or 1))) - start
    clip.start = timegrid.beat(start + by)
    cursor.set_tick(math.max(0, cursor.tick + by))
  end,
  {needs = {clip = true}, desc = "Move the clip by grid steps, keeping its offset from the grid: `clip.move by=-1`"}
)
command(
  "clip.resize",
  function(ctx: Context)
    local clip = ctx.clip
    local length = ctx.args[1]
    local unit = ctx.args[2]
    if length ~= nil then
      if not (length is number) or length <= 0 then
        return paw.notify(
          "clip.resize takes a length in beats or bars, as in :clip.resize 16 or :clip.resize 4 bars, not "
            .. tostring(length),
          "warn"
        )
      end
      if unit == "bar" or unit == "bars" then
        local finish = clip.start
        for _ = 1, math.floor(length) do
          finish = finish + paw.time.bar(finish)
        end
        length = finish + (length - math.floor(length)) * paw.time.bar(finish) - clip.start
      elseif unit ~= nil and unit ~= "beat" and unit ~= "beats" then
        return paw.notify("clip.resize counts beats or bars, not " .. tostring(unit), "warn")
      end
      clip.length = length
      if ctx.args.by ~= nil then
        paw.notify("clip.resize " .. tostring(length) .. " sets the length: by= is not read with a length", "warn")
      end
      return
    end
    -- One edge: the end goes to the grid's lines, as `h` and `l` go.
    local n = (tonumber(ctx.args.by) or 1) * (ctx.count or 1)
    local start = timegrid.tick(clip.start)
    local finish = paw.motion.edge(start + timegrid.tick(clip.length), n > 0 and 1 or -1, math.floor(math.abs(n)))
    if finish > start then
      clip.length = timegrid.beat(finish - start)
    end
  end,
  {
    needs = {clip = true},
    args = "[length [bars]] [by=N]",
    desc = "Make the clip `length` beats long (`clip.resize 16`) or bars long (`clip.resize 4 bars`), or move its end by grid lines: `clip.resize by=-1`",
  }
)
command(
  "clip.split",
  function()
    -- The clips of the set are split together.
    if paw.frontend.act.split_clips() then
      return
    end
    local clip = need_clip()
    if not clip then
      return
    end
    local c = clip:get()
    local at = cursor.beat - c.start
    if at <= 0 or at >= c.length then
      return
    end
    -- A linked clip leaves its link first: the cut changes its notes, and
    -- the other clips of the link keep theirs.
    if c.link then
      api.clip_unlink(clip.id)
    end
    -- A MIDI clip's right half keeps its modifiers (nil for audio). The beats
    -- of a scope are from the start of the clip: they move with the cut. A
    -- scope that ends before the cut changes nothing in the right half, and
    -- goes; a scope over the cut starts at 0.
    local stack: Stack = nil
    if c.kind == "midi" then
      stack = {}
      for _, m in ipairs(paw.modifiers.copy(c.modifiers)) do
        if not m.scope then
          stack[#stack + 1] = m
        elseif m.scope.to > at then
          m.scope = {from = math.max(0, m.scope.from - at), to = m.scope.to - at}
          stack[#stack + 1] = m
        end
      end
    end
    local right: types.ClipSnapshot = {
      start = cursor.beat,
      length = c.length - at,
      name = c.name,
      kind = c.kind,
      modifiers = stack and #stack > 0 and stack or nil,
    }
    local comped = paw.takes.of(c) ~= nil
    if comped then
      paw.takes.start_comp(c)
      right.comp = c.kind == "midi" and (c.comp or c.id) or nil
    end
    -- Each half keeps what extensions say at its times (`paw.meta.define`).
    local marks = c.loop and {} or api.clip_meta_piece(c.id, 0, at)
    right.meta = api.clip_meta_piece(c.id, c.loop and 0 or at, c.length)
    if next(marks) then
      clip.meta = paw.util.merge(c.meta, marks)
    end
    -- The right half plays as the clip does: stretched, shifted, looped.
    local moved = paw.stretch.carry(c, right, at)
    if c.kind == "midi" and c.loop then
      -- Each half of a looped clip repeats the whole loop, from where it begins.
      right.notes = (clip:notes())
      for _, note in ipairs(right.notes) do
        note.start = note.start + moved.shift
      end
      if c.control_count > 0 then
        right.controls = clip:controls()
        for _, control in ipairs(right.controls) do
          control.start = control.start + moved.shift
        end
      end
    elseif c.kind == "midi" then
      paw.written.settle(c.id)
      local keep, move: {types.Note}, {types.Note} = {}, {}
      for _, note in ipairs((clip:notes())) do
        if (paw.written.stands(note)) < at - 1e-9 and note.start < at then
          if not comped then
            local length = math.min(note.length, at - note.start)
            local over = paw.written.finish(note) - at
            if length < note.length or over > 1e-9 then
              note.meta = paw.written.ends(note, math.min(0, -over), length)
              note.length = length
            end
          end
          keep[#keep + 1] = note
        else
          local start = math.max(0, note.start - at)
          local length = note.length + math.min(0, note.start - at)
          note.meta, note.start = paw.written.goes(note, -at, start), start
          if length < note.length then
            note.meta, note.length = paw.written.plays(note, start, length), length
          end
          move[#move + 1] = note
        end
      end
      local controls = c.control_count > 0 and clip:controls() or nil
      clip:set_notes(keep as {ObjectsModule.NoteInput})
      right.notes = move
      -- Controller moves go to the half they happen in.
      if controls then
        local stay, go: {types.Control}, {types.Control} = {}, {}
        for _, control in ipairs(controls) do
          if control.start < at then
            stay[#stay + 1] = control
          else
            control.start = control.start - at
            go[#go + 1] = control
          end
        end
        clip:set_controls(stay as {ObjectsModule.ControlInput})
        right.controls = go
      end
    else
      right.file, right.gain = c.file, c.gain
      right.offset = moved.offset
      -- The fade out goes with the end, which the right half now has.
      right.fade_out = math.min(c.fade_out, right.length)
      right.fade_out_curve = c.fade_out_curve
      clip.fade_out = 0
      clip.fade_in = math.min(c.fade_in, at)
    end
    clip.length = at
    local added = clip:part():add_clip(right as ObjectsModule.ClipInput)
    if c.loop then
      api.clip_move_times(added.id, moved.shift)
    end
    -- Both halves keep every take, lined up.
    if comped then
      api.clip_takes_piece(added.id, c.id, at, c.length, c.loop and moved.shift or nil)
    end
    paw.notify(string.format("split %s at %s", c.name, paw.time.at_text(cursor.beat)))
  end,
  {desc = "Split the clip at the cursor"}
)
--- The clips over a clip (a take over it), and over those, on its part.
local function clips_over(clip: Clip): {integer: boolean}, number, number
  local from, to = clip.start, clip.start + clip.length
  local found: {integer: boolean} = {[clip.id] = true}
  local list = clip:part():clips()
  local grew = true
  while grew do
    grew = false
    for _, other in ipairs(list) do
      if not found[other.id] and other.start < to - 1e-9 and other.start + other.length > from + 1e-9 then
        found[other.id], grew = true, true
        from, to = math.min(from, other.start), math.max(to, other.start + other.length)
      end
    end
  end
  return found, from, to
end

command(
  "clip.join",
  function(ctx: Context)
    local clip = ctx.clip
    local part = clip:part().id
    -- Clips over each other first, as `:j` joins them; else the next one.
    local over, from, to = clips_over(clip)
    local first = next(over)
    if next(over, first) then
      edit.arrange.join(part, from, to, over)
      return paw.notify("joined the clips over each other")
    end
    local finish = clip.start + clip.length
    local next_clip: Clip = nil
    for _, other in ipairs(clip:part():clips()) do
      if other.start >= finish - 1e-9 and (not next_clip or other.start < next_clip.start) then
        next_clip = other
      end
    end
    if not next_clip then
      return paw.notify("no clip after this one, or over it, to join it with", "warn")
    end
    edit.arrange.join(part, clip.start, next_clip.start + next_clip.length)
  end,
  {
    needs = {clip = true},
    desc = "Join the clip with the clips over it (a take over it), or else with the next one on the part",
  }
)
command(
  "clip.rename",
  function(ctx: Context)
    local clip = ctx.clip
    if ctx.args[1] then
      clip.name = tostring(ctx.args[1])
    else
      paw.ui.input(
        {prompt = "Clip name: ", text = clip.name},
        function(name: string)
          if name ~= "" then
            clip.name = name
          end
        end
      )
    end
  end,
  {needs = {clip = true}, desc = "Rename the clip"}
)
command(
  "clip.transpose",
  function(ctx: Context)
    local clip, row = need_clip(), cursor.row()
    if not clip then
      return
    end
    -- The clip at the cursor, whole: a selection goes through the visual keys.
    edit.arrange.transpose(
      {kind = "char", r0 = row, r1 = row, c0 = clip.start, c1 = clip.start + clip.length},
      ((tonumber(ctx.args.by) or tonumber(ctx.args[1]) or 1) * (ctx.count or 1)) as integer,
      {[clip.id] = true}
    )
  end,
  {desc = "Move the clip's notes by semitones: `clip.transpose 12`, `clip.transpose by=-1`"}
)
command(
  "clip.velocity",
  function(ctx: Context)
    local clip = need_clip()
    if not clip then
      return
    end
    if not paw.clip_kinds.can(clip.kind, "notes") then
      return paw.notify(clip.name .. " has no notes: only the notes of a MIDI clip have a velocity", "warn")
    end
    local by = math.floor((tonumber(ctx.args.by) or tonumber(ctx.args[1]) or 10) * (ctx.count or 1))
    local notes = api.clip_notes(clip.id)
    local changed = 0
    for _, n in ipairs(notes) do
      local velocity = math.max(1, math.min(127, n.velocity + by))
      if velocity ~= n.velocity then
        n.meta = paw.written.varies(n, velocity as integer)
        n.velocity, changed = velocity, changed + 1
      end
    end
    if changed == 0 then
      return paw.notify(
        string.format("the notes of %s are as %s as they go", clip.name, by > 0 and "loud" or "soft"), "warn"
      )
    end
    api.clip_set_notes(clip.id, notes)
    paw.notify(
      string.format(
        "made %d note%s of %s %s by %d",
        changed,
        changed == 1 and "" or "s",
        clip.name,
        by > 0 and "louder" or "softer",
        math.abs(by)
      )
    )
  end,
  {desc = "Make the notes of the clip louder or softer: `clip.velocity by=10`, `clip.velocity -20`"}
)
command(
  "clip.insert",
  function(ctx: Context)
    local part = ctx.part
    local clip = cursor.clip()
    if clip and not paw.clip_kinds.can(clip.kind, "notes") then
      return paw.notify("notes cannot be entered in an audio clip", "warn")
    end
    clip = clip or part:add_clip({start = cursor.beat, length = paw.opt.clip_length})
    local at = cursor.beat - clip.start
    local ok, why = paw.editor.open(clip)
    if not ok then
      return paw.notify(why, "warn")
    end
    local step = paw.editor.step()
    paw.editor.view("midi"):set(nil, math.floor(at / step + 1e-9) * step)
    keymap.set_mode("i")
  end,
  {needs = {part = true}, desc = "Enter notes at the cursor from the keyboard, in a new clip if there is none"}
)
--- How the message of a fade names its curve.
local function curve_words(curve: number): string
  return string.format("with the curve %g", curve)
end
--- The parameter of `:adjust` that shapes a fade: + and - in the panel of `<leader>.` change it first.
local CURVE: contracts.AdjustParam = {name = "curve", min = -1, max = 1, step = 0.25, default = 0}
--- The curve of a crossfade when none is given: the square root on both sides, so that the two keep the power of the sound.
local CROSSFADE_CURVE = -1

command(
  "clip.fade",
  function(ctx: Context)
    local clip = ctx.clip
    local fade_in, fade_out = tonumber(ctx.args["in"]), tonumber(ctx.args.out)
    local curve = tonumber(ctx.args.curve or ctx.args[3])
    if ctx.args[1] then
      fade_in, fade_out = tonumber(ctx.args[1]), tonumber(ctx.args[2] or ctx.args[1])
      -- `:adjust` changes one end and keeps the other as the first line gave it.
      ctx.args = {["in"] = fade_in, out = fade_out, curve = curve} as contracts.CommandArgs
    end
    if not fade_in and not fade_out and not curve then
      -- Alone, it asks: one number for both ends, or two.
      return paw.ui.input(
        {
          prompt = string.format("Fade %s in and out, in beats (now %g %g): ", clip.name, clip.fade_in, clip.fade_out),
          label = "Fade the clip",
        },
        function(text: string)
          local a, b = text:match("^%s*([%d%.]+)%s*([%d%.]*)%s*$") as (string, string)
          if not a then
            return paw.notify("type one length for both ends, or two: `1 2`", "warn")
          end
          paw.commands.run("clip.fade", {tonumber(a), tonumber(b) or tonumber(a)} as contracts.CommandArgs)
        end
      )
    end
    if fade_in then
      clip.fade_in = math.min(math.max(0, fade_in), clip.length)
    end
    if fade_out then
      clip.fade_out = math.min(math.max(0, fade_out), clip.length)
    end
    if curve then
      clip.fade_in_curve, clip.fade_out_curve = curve, curve
    end
    local curves = clip.fade_in_curve == clip.fade_out_curve and curve_words(clip.fade_in_curve)
      or string.format("with the curves %g and %g", clip.fade_in_curve, clip.fade_out_curve)
    paw.notify(
      string.format("%s fades in over %g beats and out over %g, %s", clip.name, clip.fade_in, clip.fade_out, curves)
    )
  end,
  {
    needs = {clip = "fade"},
    desc = "Fade an audio clip in and out, in beats, with a curve from -1 to 1: `clip.fade in=1 out=2 curve=0.5`, `clip.fade 0.5`, `clip.fade 0`; alone, it asks",
    adjust = {
      {name = "in", min = 0, step = 0.25},
      {name = "out", min = 0, step = 0.25},
      {name = "curve", min = -1, max = 1, step = 0.25},
    },
  }
)
command(
  "clip.fade.cursor",
  function(ctx: Context)
    local which = tostring(ctx.args.side or ctx.args[1] or "")
    if which ~= "in" and which ~= "out" then
      return paw.notify("usage: clip.fade.cursor in|out", "warn")
    end
    local clip = ctx.clip
    -- A count is the length in beats; else the fade reaches the cursor.
    local beats = tonumber(ctx.args.beats) or ctx.count
    if not beats then
      beats = which == "in" and cursor.beat - clip.start or clip.start + clip.length - cursor.beat
    end
    beats = math.min(math.max(0, beats), clip.length)
    local curve = tonumber(ctx.args.curve) or (which == "in" and clip.fade_in_curve or clip.fade_out_curve)
    ctx.args = {side = which, beats = beats, curve = curve} as contracts.CommandArgs
    if which == "in" then
      clip.fade_in, clip.fade_in_curve = beats, curve
    else
      clip.fade_out, clip.fade_out_curve = beats, curve
    end
    if beats == 0 then
      return paw.notify(string.format("%s has no fade-%s", clip.name, which))
    end
    paw.commands.about("the fade-" .. which .. " of " .. clip.name)
    local edge = which == "in" and clip.start + beats or clip.start + clip.length - beats
    paw.notify(
      string.format(
        "%s fades %s over %g beat%s, %s, %s %s",
        clip.name,
        which,
        beats,
        beats == 1 and "" or "s",
        curve_words(curve),
        which == "in" and "to" or "from",
        paw.time.at_text(edge)
      )
    )
  end,
  {
    needs = {clip = "fade"},
    desc = "Fade the audio clip in from its start to the cursor (`in`), or out from the cursor to its end (`out`); a count gives the beats, `curve=` the shape from -1 to 1",
    label = "Fade the clip",
    adjust = {CURVE, {name = "beats", min = 0, step = 0.25}},
  }
)
command(
  "clip.crossfade",
  function(ctx: Context)
    local clip = ctx.clip
    local finish = clip.start + clip.length
    local next_clip: Clip = nil
    for _, other in ipairs(clip:part():clips()) do
      if other.id ~= clip.id and other.start > clip.start and (not next_clip or other.start < next_clip.start) then
        next_clip = other
      end
    end
    if not next_clip or not paw.clip_kinds.can(clip.kind, "fade") or not paw.clip_kinds.can(next_clip.kind, "fade") then
      return paw.notify("a crossfade needs an audio clip here and another after it", "warn")
    end
    -- Let this clip run on under the start of the next for as long as its
    -- file has sound, and fade the two across each other there.
    local beats = tonumber(ctx.args.beats or ctx.args[1]) or ctx.count or paw.timegrid.step()
    local curve = tonumber(ctx.args.curve) or CROSSFADE_CURVE
    ctx.args = {beats = beats, curve = curve} as contracts.CommandArgs
    local overlap = math.min(beats, next_clip.length)
    local file_end = clip.start + api.clip_source_length(clip.id)
    local reach = math.min(next_clip.start + overlap, file_end)
    if reach > finish then
      clip.length = reach - clip.start
    end
    overlap = clip.start + clip.length - next_clip.start
    if overlap <= 0 then
      return paw.notify("the clips do not meet: move them together first", "warn")
    end
    clip.fade_out, next_clip.fade_in = overlap, overlap
    clip.fade_out_curve, next_clip.fade_in_curve = curve, curve
    paw.commands.about(clip.name .. " into " .. next_clip.name)
    paw.notify(
      string.format("%s fades into %s over %g beats, %s", clip.name, next_clip.name, overlap, curve_words(curve))
    )
  end,
  {
    needs = {clip = true},
    desc = "Fade this audio clip into the next one over some beats, with a curve from -1 to 1: `clip.crossfade 1 curve=-1`",
    label = "Crossfade the clips",
    adjust = {
      {name = "curve", min = -1, max = 1, step = 0.25, default = CROSSFADE_CURVE},
      {name = "beats", min = 0, step = 0.25},
    },
  }
)
-- Stretching, pitch shifting and looping: `paw.stretch`.
local function stretch_run(f: function()): boolean
  local ok, err = pcall(f) as (boolean, string)
  if not ok then
    paw.notify(messages.reason(err), "warn")
  end
  return ok
end
command(
  "clip.stretch",
  function(ctx: Context)
    local clip = ctx.clip
    local word, to = ctx.args[1], tonumber(ctx.args.to)
    local ok: boolean
    if to then
      ok = stretch_run(function() paw.stretch.to(clip.id, to) end)
    elseif word == "selection" or word == "loop" then
      local from, finish = paw.render.ranges[word as string]()
      if not from then
        return paw.notify(finish as string, "warn")
      end
      ok = stretch_run(
        function() paw.stretch.fit(clip.id, paw.time.local_beat(from), paw.time.local_beat(finish as number)) end
      )
    elseif word == "reset" then
      ok = stretch_run(function() paw.stretch.reset(clip.id) end)
    elseif tonumber(word) then
      ok = stretch_run(function() paw.stretch.set(clip.id, tonumber(word)) end)
    else
      return paw.ui.input(
        {prompt = string.format("Stretch %s to (now ×%g): ", clip.name, clip.stretch), label = "Stretch the clip"},
        function(text: string)
          local typed: contracts.CommandArg = tonumber(text) or text
          paw.commands.run("clip.stretch", {typed} as contracts.CommandArgs)
        end
      )
    end
    if ok then
      paw.notify(string.format("%s plays ×%g as long as its file", clip.name, clip.stretch))
    end
  end,
  {
    needs = {clip = "stretch"},
    desc = "Stretch an audio clip, keeping its pitch: `clip.stretch 1.5` (times as long), `clip.stretch to=8` (beats), `clip.stretch selection`, `clip.stretch loop`, `clip.stretch reset`",
  }
)
command(
  "clip.pitch",
  function(ctx: Context)
    local clip = ctx.clip
    local semitones = tonumber(ctx.args[1])
    if not semitones then
      return paw.ui.input(
        {
          prompt = string.format("Shift %s by semitones (now %+g): ", clip.name, clip.pitch),
          label = "Shift the pitch",
        },
        function(text: string)
          if tonumber(text) then
            paw.commands.run("clip.pitch", {tonumber(text)} as contracts.CommandArgs)
          end
        end
      )
    end
    if stretch_run(function() paw.stretch.pitch(clip.id, semitones) end) then
      paw.notify(string.format("%s plays %+g semitones from its file", clip.name, semitones))
    end
  end,
  {
    needs = {clip = "pitch"},
    desc = "Shift an audio clip's pitch by semitones, keeping its length: `clip.pitch 3`, `clip.pitch -0.5`, `clip.pitch 0`",
  }
)
command(
  "clip.tempo",
  function(ctx: Context)
    local clip = ctx.clip
    local word = ctx.args[1]
    if word == "off" then
      stretch_run(function() paw.stretch.follow(clip.id, false) end)
      return paw.notify(clip.name .. " keeps its length in seconds")
    end
    if stretch_run(function() paw.stretch.follow(clip.id, tonumber(word)) end) then
      paw.notify(string.format("%s follows the tempo; its sound is at %g BPM", clip.name, clip.source_tempo))
    end
  end,
  {
    needs = {clip = true},
    desc = "Make an audio clip keep its beats when the tempo changes, stretched to fit: `clip.tempo 120` (its sound's tempo), `clip.tempo` (as it plays now), `clip.tempo off`",
  }
)
command(
  "clip.stretch_mode",
  function(ctx: Context)
    local clip = ctx.clip
    local mode = ctx.args[1]
    if mode then
      stretch_run(function() clip.stretch_mode = tostring(mode) as types.StretchMode end)
    end
    paw.notify(clip.name .. " is stretched as " .. tostring(clip.stretch_mode))
  end,
  {
    needs = {clip = true},
    desc = "How an audio clip is stretched: `clip.stretch_mode tonal` (held notes), `percussive` (drums, speech), `auto`",
    complete = {"auto", "tonal", "percussive"},
  }
)
local function warp_onsets(clip: Clip, ctx: Context)
  local onsets = require("paw.onset_markers")
  local sensitivity = tonumber(ctx.args.sensitivity) or tonumber(ctx.args[2]) or onsets.DEFAULT
  if sensitivity < 0 or sensitivity > 1 then
    return paw.notify("the sensitivity goes from 0 to 1, not " .. sensitivity, "warn")
  end
  ctx.args = {sensitivity = sensitivity} as contracts.CommandArgs
  ctx.clip_id = clip.id
  local data, file_at = paw.api.clip_get(clip.id), paw.stretch.file_at
  local found = onsets.kept(data, file_at)
  if not found then
    paw.commands.not_adjustable()
    onsets.measure(
      data,
      file_at,
      function()
        paw.commands.run(
          "clip.warp", {sensitivity = sensitivity} as contracts.CommandArgs, {clip_id = clip.id} as Context
        )
      end
    )
    return paw.notify("measuring the hits of " .. clip.name .. "...")
  end
  local count: integer
  if not stretch_run(function() count = onsets.place(data, found, sensitivity, file_at) end) then
    return
  end
  if #found.onsets == 0 then
    paw.commands.not_adjustable()
    return paw.notify(clip.name .. " has no hits to put markers at", "warn")
  elseif count == 0 then
    paw.commands.not_adjustable()
    return paw.notify("the hits of " .. clip.name .. " have warp markers already", "warn")
  end
  paw.commands.about(string.format("%d warp markers", count))
  paw.notify(string.format("%d warp markers at the hits of %s (sensitivity %g)", count, clip.name, sensitivity))
end
command(
  "clip.warp",
  function(ctx: Context)
    local clip = ctx.clip
    local word, beat = ctx.args[1] or (ctx.args.sensitivity and "onsets") or "add", cursor.beat
    if word == "onsets" then
      return warp_onsets(clip, ctx)
    end
    paw.commands.not_adjustable()
    local index = tonumber(ctx.args[2]) as integer
    local function say(i: integer)
      local m = api.clip_get(clip.id).warp[i]
      paw.notify(string.format("warp marker %d: %.3f s into the file, at %s", i, m.source, paw.time.format(m.beat)))
    end
    local i: integer
    if word == "add" then
      if stretch_run(function() i = paw.stretch.warp_add(clip.id, index or beat) end) then
        say(i)
      end
    elseif word == "remove" or word == "move" then
      index = index or paw.stretch.warp_near(clip:get(), beat)
      if not index then
        return paw.notify(clip.name .. " has no warp markers", "warn")
      end
      if word == "remove" then
        if stretch_run(function() paw.stretch.warp_remove(clip.id, index) end) then
          paw.notify("warp marker " .. index .. " taken off")
        end
      elseif stretch_run(function() i = paw.stretch.warp_move(clip.id, index, tonumber(ctx.args[3]) or beat) end) then
        say(i)
      end
    elseif word == "snap" then
      if stretch_run(function() paw.stretch.warp_snap(clip.id) end) then
        paw.notify(clip.name .. "'s warp markers are on the grid")
      end
    elseif word == "clear" then
      if stretch_run(function() clip.warp = {} end) then
        paw.notify(clip.name .. " has no warp markers now")
      end
    else
      paw.notify("clip.warp add, remove, move, snap, onsets or clear", "warn")
    end
  end,
  {
    needs = {clip = "warp"},
    desc = "Warp markers: `clip.warp` pins the sound at the cursor; `clip.warp move` pulls the nearest marker to the cursor (`move 2`: marker 2, `move 2 8.5`: to beat 8.5); `clip.warp remove`, `snap` (all onto the grid), `clear`; `clip.warp onsets 0.7` puts a marker at each hit of the clip (sensitivity 0 to 1, 0.5 if left out)",
    complete = {"add", "remove", "move", "snap", "onsets", "clear"},
    adjust = {{name = "sensitivity", min = 0, max = 1, step = 0.1, default = 0.5}},
  }
)
command(
  "clip.formants",
  function(ctx: Context)
    local clip = ctx.clip
    local word = ctx.args[1]
    local on = word == "on" or (word ~= "off" and not clip.formants)
    if stretch_run(function() clip.formants = on end) then
      paw.notify(clip.name .. (on and " keeps its formants when shifted" or " shifts its formants with its pitch"))
    end
  end,
  {
    needs = {clip = "formants"},
    desc = "Keep an audio clip's formants when its pitch is shifted, so that a voice keeps its size: `clip.formants on`, `off`, or turn it over",
    complete = {"on", "off"},
  }
)
command(
  "clip.repeat",
  function(ctx: Context)
    local clip = ctx.clip
    local word = ctx.args[1]
    if word == "off" or (word == nil and clip.loop) then
      stretch_run(function() paw.stretch.loop(clip.id, false) end)
      return paw.notify(clip.name .. " no longer repeats")
    end
    if stretch_run(function() paw.stretch.loop(clip.id, true, tonumber(word)) end) then
      paw.notify(string.format("%s repeats every %g beats: drag its end out to repeat it", clip.name, clip.loop_length))
    end
  end,
  {
    needs = {clip = true},
    desc = "Make a clip repeat its notes or sound when you make it longer. `clip.repeat` turns it on or off, `clip.repeat 4` repeats the first 4 beats, `clip.repeat off` turns it off. It is not the playback loop (`transport.loop`)",
  }
)
command(
  "clip.edit",
  function(ctx: Context)
    local clip = ctx.clip
    -- A subproject's clip: the window enters the subproject, as `znn` does.
    local nest = paw.scope.of_clip(clip.id)
    if nest then
      local ok, err = pcall(paw.scope.enter, nest)
      if not ok then
        return paw.notify(tostring(err), "warn")
      end
      return paw.notify(paw.scope.describe() .. " · `zw` goes back")
    end
    -- An extension with an editor of its own for this clip opens it, as it
    -- does for a double click in a graphical frontend.
    for _, opener in ipairs(paw.frontend.openers) do
      if opener(clip) then
        return
      end
    end
    local ok, why = paw.editor.open(clip)
    if not ok then
      paw.notify(why, "warn")
    end
  end,
  {
    needs = {clip = true},
    desc = "Open the clip in its default editor (`:editor`), or one an extension has for it; a subproject's clip enters the subproject",
  }
)
