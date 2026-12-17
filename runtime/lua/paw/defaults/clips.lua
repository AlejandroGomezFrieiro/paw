-- The default commands and keys: clips. Loaded by paw/defaults.lua;
-- like it, it uses nothing but the public `paw` module.
local api = paw.api
local messages = require("paw.messages")
local command = paw.command
local cursor = paw.cursor
local timegrid = paw.timegrid
local keymap, edit = paw.keymap, paw.edit
local common = require("paw.defaults.common")
local need_part, need_clip, plain_folder = common.need_part, common.need_clip, common.plain_folder

command("clip.add", function(ctx)
  local part = need_part()
  if not part then return end
  if ctx.args[1] ~= nil then
    error("clip.add puts a clip at the cursor and takes length= and name=: `clip.add length=8`", 0)
  end
  local length = ctx.args.length == nil and paw.opt.clip_length or tonumber(ctx.args.length)
  if not length or not (length > 0 and length < math.huge) then
    error("a clip's length is a number of beats above 0, not " .. tostring(ctx.args.length), 0)
  end
  local opts = { start = cursor.beat, length = length * (ctx.count or 1), name = ctx.args.name }
  local own = paw.part_kinds.clip_kind(part.id)
  if own then return paw.clip_kinds.add(part, own, opts) end
  return part:add_clip(opts)
end, { desc = "Add an empty clip at the cursor: a MIDI clip, or the clip kind of the part's kind" })
command("clip.import", function(ctx)
  local part = need_part()
  if not part then return end
  local file = ctx.args[1]
  if not file then return paw.notify("usage: clip.import <file.wav>", "warn") end
  if paw.midifile.is_midi_file(file) then
    -- A MIDI file is one clip of all its notes, on this part.
    return paw.midifile.import(tostring(file), { part = part }).clips[1]
  end
  return part:add_clip({ start = cursor.beat, file = tostring(file) })
end, {
  desc = "Add an audio or MIDI file at the cursor: `clip.import take.wav`, `clip.import riff.mid`",
  complete = { "audio_files" },
})
-- Sound files this program reads.
local audio_extensions = { "wav", "wave", "aif", "aiff", "flac", "mp3", "ogg", "oga" }

--- True if a path names a sound file, from its file ending.
function paw.is_audio_file(path)
  local ext = (tostring(path):match("%.([^./]+)$") or ""):lower()
  for _, known in ipairs(audio_extensions) do
    if ext == known then return true end
  end
  return false
end

--- Put a mark of the kind `cue` at each cue point of the sound file
--- `path` that the clip `clip` plays, with the label and the note of the
--- point, in one write of the marks. Returns how many marks it put, how
--- many points of the file paw did not read, and the most it reads.
local function cue_marks(path, clip)
  local start = paw.time.to_seconds(clip.start)
  local cues = api.media_cues(path)
  local marks = {}
  for _, cue in ipairs(cues.points) do
    local beat = paw.time.to_beat(start + cue.seconds)
    if beat < clip.start + clip.length then
      marks[#marks + 1] = { beat = beat, fields = { kind = "cue", name = cue.name, note = cue.note } }
    end
  end
  return paw.marks.add_all(marks), cues.left_out, cues.limit
end

--- Bring a sound file into the project: on a new part named after the
--- file (or on `opts.part`), at the cursor (or `opts.start`). Each cue
--- point of the file becomes a mark of the kind `cue`, up to a limit.
--- Returns the clip, how many marks the cue points made, how many points
--- paw left out, and the limit.
function paw.import_audio(path, opts)
  opts = opts or {}
  local name = (path:match("([^/]+)$") or path):gsub("%.[^.]+$", "")
  local source = path
  local made
  -- With `paw.opt.copy_imports`, the project plays a copy in its own `media` folder.
  if paw.opt.copy_imports then path = api.media_adopt(path) end
  local part = opts.part and paw.part(opts.part)
  if not part then
    part = paw.add_part({ name = name, index = cursor.index() and cursor.index() + 1 or nil })
    made = part
  end
  local ok, clip = pcall(part.add_clip, part, { start = opts.start or cursor.beat, file = path, name = name })
  if not ok then
    if made then made:remove() end
    error(messages.reason(clip), 0)
  end
  cursor.set_part(part)
  return clip, cue_marks(source, clip)
end

--- True if a path names a chain file of devices: a `devices.json`.
function paw.is_chain_file(path) return tostring(path):match("devices%.json$") ~= nil end

-- The chain file open alone, if one is: `{ path, part }` (see `open_chain`).
paw.chain_document = nil

--- Open a chain file (a `devices.json`) alone, as a new project with no
--- file: one part with its devices, and the devices view on it. `:w`
--- writes the chain back to its file. Returns the part.
function paw.open_chain(path)
  local name = (path:gsub("/devices%.json$", ""):match("([^/]+)$") or path):gsub("%.json$", "")
  api.project_new()
  api.project_set("name", name)
  local part = paw.add_part({ name = name })
  api.part_chain_file(part.id, path, false)
  api.undo_reset()
  paw.chain_document = { path = path, part = part.id, opening = true }
  cursor.set_part(part)
  pcall(paw.ui.show, "devices")
  return part
end

paw.on("project.loaded", function()
  if paw.chain_document and paw.chain_document.opening then
    paw.chain_document.opening = nil
  else
    paw.chain_document = nil
  end
end)

--- Open what a path names: a folder that is no project as a list of its
--- files, a sound file as a new part, anything else as a project, with
--- plugins offline as `opts` says (see `paw.loading.open`).
function paw.open(path, opts)
  -- A subproject's folder in a song (`song/nests/Bridge`): the song, inside it.
  if paw.nest.song_of(path) then return paw.notify(paw.nest.open(path, opts)) end
  if plain_folder(path) then return paw.files.open(path, { here = true }) end
  if paw.is_audio_file(path) then return paw.import_audio(path, { start = 0 }) end
  if paw.is_chain_file(path) then return paw.open_chain(path) end
  if paw.midifile.is_clip_file(path) then return paw.midifile.open_clip(path) end
  if paw.formats.for_path(path, "import") then
    return paw.formats.import(path, { merge = false, args = opts and opts.args or {} })
  end
  return paw.loading.open(path, opts)
end

--- What a MIDI file brought in or opened came to, said.
local function midi_said(path, done)
  local name = path:match("([^/]+)$") or path
  local text = string.format("%s: %d notes on %d part%s", name, done.notes, #done.parts, #done.parts == 1 and "" or "s")
  if done.skipped then text = text .. "; left out: " .. done.skipped end
  return text
end

-- Standard MIDI files, a format as any other (paw/formats.tl). `:import`
-- puts the file's parts at the cursor (`tempo=yes`: its tempo map too),
-- `:open` makes a new project of it. `:export` writes MIDI files with its
-- own grammar (paw/export.tl); `paw.formats.export` writes the whole project.
paw.formats.register({
  name = "midi",
  desc = "Standard MIDI files",
  extensions = paw.midifile.extensions,
  import = function(path, opts)
    if not opts.merge then
      return "opened " .. midi_said(path, paw.midifile.open(path)) .. " (`:w` asks where to save it)"
    end
    local tempo = opts.args.tempo
    return "imported "
      .. midi_said(path, paw.midifile.import(path, { tempo = tempo == true or tempo == "yes" or tempo == "on" }))
  end,
  export = function(path)
    local notes = paw.midifile.export(path)
    local lost = paw.midifile.lost_text()
    return string.format("exported %d notes to %s%s", notes, path, lost and "; MIDI 1.0 " .. lost or "")
  end,
})

command("import", function(ctx)
  local args
  local function bring(path)
    -- A project folder: a subproject that refers to it, on its own row.
    local project = path:gsub("/+$", ""):gsub("/project%.toml$", "")
    if paw.files.is_dir(project) and paw.project.is_folder(project) then
      local ok, message = pcall(paw.nest.import, project)
      if not ok then return paw.notify("could not import " .. path .. ": " .. messages.reason(message), "error") end
      return paw.notify(message)
    end
    -- A part folder (one with a part.json): a part that refers to it.
    local folder = path:gsub("/+$", ""):gsub("/part%.json$", "")
    if paw.files.is_dir(folder) and io.open(folder .. "/part.json") then
      local ok, id = pcall(api.part_import_folder, folder, cursor.index() and cursor.index() + 1 or nil)
      if not ok then return paw.notify("could not import " .. path .. ": " .. messages.reason(id), "error") end
      local part = paw.part(id)
      cursor.set_part(part)
      return paw.notify(
        string.format(
          "imported the part “%s” from %s; it refers to the folder until you edit it",
          part.name,
          folder
        )
      )
    end
    -- A chain file: the devices of the part at the cursor.
    if paw.is_chain_file(path) then
      local part = cursor.part_id() and paw.part(cursor.part_id())
      if not part then return paw.notify("put the cursor on a part first: the chain goes on it", "warn") end
      local ok, n = pcall(api.part_chain_file, part.id, path, true)
      if not ok then return paw.notify("could not import " .. path .. ": " .. messages.reason(n), "error") end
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
        part = paw.add_part({ name = (path:match("([^/]+)$") or path):gsub("%.[^.]+$", "") })
      end
      local ok, clip = pcall(paw.midifile.import_clip, path, part, cursor.beat)
      if not ok then return paw.notify("could not import " .. path .. ": " .. messages.reason(clip), "error") end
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
    if paw.formats.for_path(path, "import") then return paw.formats.import(path, { merge = true, args = args }) end
    local ok, clip, cues, left_out, limit = pcall(paw.import_audio, path, { part = ctx.args.part })
    if not ok then return paw.notify("could not import " .. path .. ": " .. tostring(clip), "error") end
    local more = ""
    if left_out > 0 then more = string.format("; paw reads at most %d cue points, and left out %d", limit, left_out) end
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
  local path
  path, args = paw.formats.split_args(ctx.args[1])
  for k, v in pairs(ctx.args) do
    if type(k) == "string" then args[k] = v end
  end
  if path ~= "" then return bring(paw.files.path(path)) end
  local endings = {}
  for _, list in ipairs({ audio_extensions, paw.formats.extensions("import") }) do
    for _, ext in ipairs(list) do
      endings[#endings + 1] = ext
    end
  end
  paw.pick.file({ title = "Import", extensions = endings, on_choose = bring })
end, {
  desc = "Bring a file in: a sound file on a new part, a MIDI file's parts at the cursor, a project of another program's parts (`:help formats`): `import take.mp3`, `import song.mid`, `import song.mid tempo=yes` (its tempo map too); alone, choose it from a list",
  raw = true,
  complete = "importable",
})

command("open", function(ctx)
  local force = paw.project.discarding()
  local args = {}
  for k, v in pairs(ctx.args) do
    if type(k) == "string" then args[k] = v end
  end
  local function go(path)
    if not paw.is_audio_file(path) and not paw.project.guard("open", force) then return end
    -- A file of another program says itself what it opened (paw/formats.tl).
    if paw.formats.for_path(path, "import") then return paw.formats.import(path, { merge = false, args = args }) end
    local ok, err = pcall(paw.open, path)
    if not ok then return paw.notify("could not open " .. path .. ": " .. messages.reason(err), "error") end
    if paw.midifile.is_clip_file(path) then
      return paw.notify(
        "opened " .. (path:match("([^/]+)$") or path) .. " alone: `:w` writes it back, `:w song` saves a project of it"
      )
    end
    if paw.is_chain_file(path) then
      return paw.notify("opened the chain " .. path .. " alone: `:w` writes it back, `:w song` saves a project of it")
    end
    paw.notify("opened " .. path)
  end
  local path = ctx.args[1]
  -- `key=value` words at the end are for the format of the file.
  if path and path ~= "" and not plain_folder(path) and not paw.files.is_dir(path) then
    local words
    path, words = paw.formats.split_args(path)
    for k, v in pairs(words) do
      args[k] = v
    end
  end
  if plain_folder(path) then return paw.files.open(path, { here = true }) end
  if path and path ~= "" then return go(paw.files.path(path)) end
  paw.pick.file({ title = "Open", on_choose = go })
end, {
  desc = "Open a project, a MIDI file or a project of another program as a new project (`:help formats`), or a sound file on a new part: `open song`, `open song.mid`, `open take.wav`; alone, choose it from a list",
  raw = true,
  complete = "files",
})

-- `:export` (paw/export.tl) writes sound itself, and a file of another
-- program, by its ending, through `paw.formats`.

command("set", function(ctx)
  local name, value = ctx.args[1], ctx.args[2]
  for key, v in pairs(ctx.args) do
    if type(key) == "string" then
      name, value = key, v
    end
  end
  if not name then return paw.pick("options") end
  name = tostring(name)
  -- `set plugins+=Surge` and `set plugins-=Surge` add to a list and take
  -- from it, as in Vim.
  local list_name, how, item = name:match("^([%w_]+)([%+%-])=(.*)$")
  if list_name then
    if type(paw.opt[list_name]) ~= "table" then
      return paw.notify(list_name .. " is not a list option: `set " .. list_name .. "=value`", "warn")
    end
    local out = {}
    for _, v in ipairs(paw.opt[list_name]) do
      if not (how == "-" and tostring(v) == item) then out[#out + 1] = v end
    end
    if how == "+" then out[#out + 1] = tonumber(item) or item end
    local value, err = paw.option.read(list_name, out)
    if value == nil then return paw.notify(err, "error") end
    paw.opt[list_name] = value
    return paw.notify(list_name .. " = " .. paw.option.show(paw.opt[list_name]))
  end
  -- `set follow?` shows an option; a name that is none is an error, as in Vim.
  local ask = name:match("^(.-)%?$")
  if ask then
    name, value = ask, nil
  end
  -- A short name stands for its option: `set rnu` is `set relativenumber`.
  local function known(n)
    n = paw.option.full(n)
    for _, o in ipairs(paw.option.list()) do
      if o.name == n then return true end
    end
    return false
  end
  -- The true/false forms of Vim: `set follow!` and `set invfollow` flip
  -- it, `set nofollow` sets it false, `set follow` alone sets it true.
  local flip = name:match("^(.-)!$")
  local off = not flip and not ask and not known(name) and name:match("^no(.+)$")
  local inv = not flip and not ask and not off and not known(name) and name:match("^inv(.+)$")
  local base = flip or off or inv or name
  if not known(base) then return paw.notify("E518: Unknown option: " .. (flip or name), "error") end
  base = paw.option.full(base)
  if not (flip or off or inv) then name = base end
  local boolean = type(paw.opt[base]) == "boolean"
  if flip or off or inv then
    name = base
    if not boolean then return paw.notify(name .. " is not a true/false option", "warn") end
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
  if value == nil then return paw.notify(name .. " = " .. paw.option.show(paw.opt[name])) end
  local err
  value, err = paw.option.read(name, value)
  if value == nil then return paw.notify(err, "error") end
  paw.opt[name] = value
  paw.notify(name .. " = " .. paw.option.show(paw.opt[name]))
end, {
  desc = "Show or set an option: `set zoom 4`, `set zoom=4`, `set zoom?` shows it, `set follow` and `set nofollow` turn it on and off, `set follow!` flips it, a list `set plugins=a,b`, `+=c`, `-=a`; `set` alone lists them",
  complete = { "options" },
})

command("clip.remove", function()
  local clip = need_clip()
  if clip then clip:remove() end
end, { desc = "Remove the clip under the cursor" })
command("clip.duplicate", function(ctx)
  local clip = need_clip()
  if not clip then return end
  -- A count makes that many copies, one after the other: `4&`.
  local copy = clip
  for _ = 1, math.max(1, ctx.count or 1) do
    copy = copy:duplicate()
  end
  cursor.set_beat(copy.start)
end, { desc = "Repeat the clip right after itself, as many times as the count" })
command("clip.link", function()
  local clip = need_clip()
  if not clip then return end
  local copy = paw.clip(api.clip_link(clip.id)):get()
  cursor.set_beat(copy.start)
  paw.notify(string.format("linked copy of %s: %s, %d clips", copy.name, copy.link, copy.link_count))
end, { desc = "Put a linked copy after the clip: the clips of a link share their notes" })
command("clip.unlink", function()
  local clip = need_clip()
  if not clip then return end
  local link = clip:get().link
  if not link then return paw.notify("the clip is not linked", "warn") end
  api.clip_unlink(clip.id)
  paw.notify(string.format("unlinked %s from %s", clip.name, link))
end, { desc = "Take the clip out of its link: it keeps its notes, and edits of it stay its own" })
-- The modifier stack of a MIDI clip (paw/modifiers.tl). Each command
-- below changes the stack as one list in one `clip_set`: one undo step.

--- The MIDI clip under the cursor and a copy of its stack, or nil after a
--- warning.
local function stacked_clip()
  local clip = need_clip()
  if not clip then return nil end
  if clip.kind ~= "midi" then return paw.notify("only MIDI clips have modifiers", "warn") end
  return clip, paw.modifiers.copy(clip.modifiers)
end

--- The entry of `stack` that the word `n` names, by its number from 1.
local function entry_at(clip, stack, n)
  local at = tonumber(n)
  if #stack == 0 then error(clip.name .. " has no modifiers", 0) end
  if not at or at % 1 ~= 0 or at < 1 or at > #stack then
    error(string.format("%s has modifiers 1 to %d, not %s", clip.name, #stack, tostring(n)), 0)
  end
  return stack[at], at
end

--- The stack in words, one entry for each number: `1 transpose +3, 2 velocity -10`.
local function stack_text(c)
  local parts = {}
  for i, m in ipairs(c.modifiers or {}) do
    parts[i] = i .. " " .. paw.modifiers.describe(m)
  end
  return #parts > 0 and table.concat(parts, ", ") or "no modifiers"
end

command("clip.override", function(ctx)
  local clip, stack = stacked_clip()
  if not clip then return end
  -- `clear` first, so that `clear transpose=2` keeps the transpose.
  local values, given = {}, ctx.args[1] == "clear"
  if given then
    values.transpose, values.velocity = 0, 0
  end
  for key, value in pairs(ctx.args) do
    if key == 1 and given then
      -- `clear`, done.
    elseif key == "transpose" or key == "velocity" then
      values[key], given = tonumber(value), true
      if not values[key] then error(key .. " is a whole number, not " .. tostring(value), 0) end
    else
      error("usage: clip.override transpose=<semitones> velocity=<change>, or clip.override clear", 0)
    end
  end
  -- Each value goes in the first entry of its kind. A new entry goes at the
  -- top, the transpose before the velocity; a value of 0 removes the entry.
  local top = 1
  for _, kind in ipairs({ "transpose", "velocity" }) do
    local value = values[kind]
    local m, at = paw.modifiers.find(stack, kind)
    if value == 0 then
      if at then table.remove(stack, at) end
    elseif value and m then
      m.params[paw.modifiers.main(kind)] = value
      top = at + 1
    elseif value then
      table.insert(stack, top, { kind = kind, params = { [paw.modifiers.main(kind)] = value } })
      top = top + 1
    end
  end
  if given then api.clip_set(clip.id, { modifiers = stack }) end
  local c = clip:get()
  paw.notify(c.name .. ": " .. (paw.modifiers.text(c.modifiers) or "no modifiers"))
end, {
  desc = "Play the clip transposed or louder without a change of its notes: `clip.override transpose=3`",
  complete = { "clear", "transpose=", "velocity=" },
})

--- The values of `clip.stack add` and `set` from the words of the command:
--- `name=value` pairs, or one bare value for the one value of a built-in
--- kind. A word that reads as a number is a number.
local function stack_params(kind, args, first)
  local params = {}
  for key, value in pairs(args) do
    if type(key) == "string" then params[key] = tonumber(value) or value end
  end
  local bare = args[first]
  if bare ~= nil then
    local main = paw.modifiers.main(kind)
    if not main then error(kind .. " takes name=value pairs, not " .. tostring(bare), 0) end
    params[main] = tonumber(bare) or bare
  end
  return params
end

local STACK_USAGE = "usage: clip.stack [add <kind> <value>|set <n> <value>|on <n>|off <n>|move <n> <to>|rm <n>]"

--- Each word after `clip.stack`: what it does to the stack, and the message.
local stack_verbs = {
  add = function(clip, stack, args)
    local kind = args[2]
    if not kind then error(STACK_USAGE, 0) end
    stack[#stack + 1] = { kind = kind, params = stack_params(kind, args, 3) }
    return "added modifier " .. #stack
  end,
  set = function(clip, stack, args)
    local m, at = entry_at(clip, stack, args[2])
    local params = stack_params(m.kind, args, 3)
    for key, value in pairs(params) do
      m.params[key] = value
    end
    return "set modifier " .. at
  end,
  on = function(clip, stack, args)
    local m, at = entry_at(clip, stack, args[2])
    m.off = nil
    return "modifier " .. at .. " on"
  end,
  off = function(clip, stack, args)
    local m, at = entry_at(clip, stack, args[2])
    m.off = true
    return "modifier " .. at .. " off"
  end,
  move = function(clip, stack, args)
    local m, at = entry_at(clip, stack, args[2])
    local _, to = entry_at(clip, stack, args[3])
    table.remove(stack, at)
    table.insert(stack, to, m)
    return string.format("moved modifier %d to %d", at, to)
  end,
  rm = function(clip, stack, args)
    local _, at = entry_at(clip, stack, args[2])
    table.remove(stack, at)
    return "removed modifier " .. at
  end,
}

command("clip.stack", function(ctx)
  local clip, stack = stacked_clip()
  if not clip then return end
  local verb = ctx.args[1]
  if verb ~= nil then
    local change = stack_verbs[verb]
    if not change then error(STACK_USAGE, 0) end
    local did = change(clip, stack, ctx.args)
    api.clip_set(clip.id, { modifiers = stack })
    return paw.notify(clip.name .. ": " .. did .. ": " .. stack_text(clip:get()))
  end
  paw.notify(clip.name .. ": " .. stack_text(clip:get()))
end, {
  desc = "Show or change the clip's modifiers: `clip.stack add transpose 3`, `clip.stack off 1`, `clip.stack move 2 1`",
  complete = function(_, info)
    if info.index == 1 then return { "add", "set", "on", "off", "move", "rm" } end
    if info.index == 2 and info.words[1] == "add" then return paw.modifiers.kinds() end
    return {}
  end,
})

--- Render the first modifiers of the clip under the cursor into its notes.
--- `unlink` takes a linked clip out of its link first.
local function render(ctx, unlink)
  local clip, stack = stacked_clip()
  if not clip then return end
  local c = clip:get()
  -- `n` or `1-n`: a render takes the first entries only.
  local word = ctx.args[1]
  local from, to = 1, nil
  if word ~= nil then
    local a, b = tostring(word):match("^(%d+)%-(%d+)$")
    from, to = tonumber(a) or 1, tonumber(b or word)
    if not to then error("usage: clip.render [n]: the number of modifiers from the top", 0) end
  end
  if from ~= 1 then
    error(
      string.format(
        "a render takes the modifiers from the top: move modifier %d to 1 first (:clip.stack move %d 1)",
        from,
        from
      ),
      0
    )
  end
  if #stack == 0 then error(c.name .. " has no modifiers to render", 0) end
  if c.link and not unlink then
    error(
      string.format("%s is linked to %d clips: :clip.render! takes it out of the link first", c.name, c.link_count),
      0
    )
  end
  if c.link then api.clip_unlink(clip.id) end
  local done = api.clip_render(clip.id, to)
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

command("clip.render", function(ctx) render(ctx, false) end, {
  desc = "Put the result of the clip's modifiers into its notes: `clip.render` for all, `clip.render 2` for the first two",
})
command("clip.render!", function(ctx) render(ctx, true) end, {
  desc = "Take a linked clip out of its link, then render its modifiers into its notes",
})
command("clip.mute", function()
  local clip = need_clip()
  if clip then clip.muted = not clip.muted end
end, { desc = "Mute or unmute the clip" })
command("clip.move", function(ctx)
  local clip = need_clip()
  if not clip then return end
  -- The whole clip moves by lines and keeps its offset from the grid.
  local start = timegrid.tick(clip.start)
  local by = paw.motion.relative(start, (tonumber(ctx.args.by) or 1) * (ctx.count or 1)) - start
  clip.start = timegrid.beat(start + by)
  cursor.set_tick(math.max(0, cursor.tick + by))
end, { desc = "Move the clip by grid steps, keeping its offset from the grid: `clip.move by=-1`" })
command("clip.resize", function(ctx)
  local clip = need_clip()
  if not clip then return end
  -- One edge: the end goes to the grid's lines, as `h` and `l` go.
  local n = (tonumber(ctx.args.by) or 1) * (ctx.count or 1)
  local start = timegrid.tick(clip.start)
  local finish = paw.motion.edge(start + timegrid.tick(clip.length), n > 0 and 1 or -1, math.abs(n))
  if finish > start then clip.length = timegrid.beat(finish - start) end
end, { desc = "Move the clip's end to the next grid line or the one before: `clip.resize by=-1`" })
command("clip.split", function()
  -- The clips of the set are split together.
  if paw.frontend.act.split_clips() then return end
  local clip = need_clip()
  if not clip then return end
  local c = clip:get()
  local at = cursor.beat - c.start
  if at <= 0 or at >= c.length then return end
  -- A linked clip leaves its link first: the cut changes its notes, and
  -- the other clips of the link keep theirs.
  if c.link then api.clip_unlink(clip.id) end
  -- A MIDI clip's right half keeps its modifiers (nil for audio). The beats
  -- of a scope are from the start of the clip: they move with the cut. A
  -- scope that ends before the cut changes nothing in the right half, and
  -- goes; a scope over the cut starts at 0.
  local stack = nil
  if c.kind == "midi" then
    stack = {}
    for _, m in ipairs(paw.modifiers.copy(c.modifiers)) do
      if not m.scope then
        stack[#stack + 1] = m
      elseif m.scope.to > at then
        m.scope = { from = math.max(0, m.scope.from - at), to = m.scope.to - at }
        stack[#stack + 1] = m
      end
    end
  end
  local right = {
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
  -- The right half plays as the clip does: stretched, shifted, looped.
  local moved = paw.stretch.carry(c, right, at)
  if c.kind == "midi" and c.loop then
    -- Each half of a looped clip repeats the whole loop, from where it begins.
    right.notes = clip:notes()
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
    local keep, move = {}, {}
    for _, note in ipairs(clip:notes()) do
      if note.start < at then
        if not comped then note.length = math.min(note.length, at - note.start) end
        keep[#keep + 1] = note
      else
        note.start = note.start - at
        move[#move + 1] = note
      end
    end
    local controls = c.control_count > 0 and clip:controls() or nil
    clip:set_notes(keep)
    right.notes = move
    -- Controller moves go to the half they happen in.
    if controls then
      local stay, go = {}, {}
      for _, control in ipairs(controls) do
        if control.start < at then
          stay[#stay + 1] = control
        else
          control.start = control.start - at
          go[#go + 1] = control
        end
      end
      clip:set_controls(stay)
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
  local added = clip:part():add_clip(right)
  -- Both halves keep every take, lined up.
  if comped then api.clip_takes_piece(added.id, c.id, at, c.length, c.loop and moved.shift or nil) end
end, { desc = "Split the clip at the cursor" })
--- The clips over a clip (a take over it), and over those, on its part.
local function clips_over(clip)
  local from, to = clip.start, clip.start + clip.length
  local found = { [clip.id] = true }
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

command("clip.join", function()
  local clip = need_clip()
  if not clip then return end
  local part = clip:part().id
  -- Clips over each other first, as `:j` joins them; else the next one.
  local over, from, to = clips_over(clip)
  if next(over, next(over)) then
    edit.arrange.join(part, from, to, over)
    return paw.notify("joined the clips over each other")
  end
  local finish, next_clip = clip.start + clip.length, nil
  for _, other in ipairs(clip:part():clips()) do
    if other.start >= finish - 1e-9 and (not next_clip or other.start < next_clip.start) then next_clip = other end
  end
  if not next_clip then return paw.notify("no clip after this one, or over it, to join it with", "warn") end
  edit.arrange.join(part, clip.start, next_clip.start + next_clip.length)
end, { desc = "Join the clip with the clips over it (a take over it), or else with the next one on the part" })
command("clip.rename", function(ctx)
  local clip = need_clip()
  if not clip then return end
  if ctx.args[1] then
    clip.name = tostring(ctx.args[1])
  else
    paw.ui.input({ prompt = "Clip name: ", text = clip.name }, function(name)
      if name ~= "" then clip.name = name end
    end)
  end
end, { desc = "Rename the clip" })
command("clip.transpose", function(ctx)
  local clip, row = need_clip(), cursor.row()
  if not clip then return end
  -- The clip at the cursor, whole: a selection goes through the visual keys.
  edit.arrange.transpose(
    { kind = "char", r0 = row, r1 = row, c0 = clip.start, c1 = clip.start + clip.length, clips = { [clip.id] = true } },
    (ctx.args.by or tonumber(ctx.args[1]) or 1) * (ctx.count or 1)
  )
end, { desc = "Move the clip's notes by semitones: `clip.transpose 12`, `clip.transpose by=-1`" })
command("clip.insert", function()
  local part = need_part()
  if not part then return end
  local clip = cursor.clip()
  if clip and clip.kind ~= "midi" then return paw.notify("notes cannot be entered in an audio clip", "warn") end
  clip = clip or part:add_clip({ start = cursor.beat, length = paw.opt.clip_length })
  local at = cursor.beat - clip.start
  local ok, why = paw.editor.open(clip)
  if not ok then return paw.notify(why, "warn") end
  local step = paw.editor.step()
  paw.editor.view("midi"):set(nil, math.floor(at / step + 1e-9) * step)
  keymap.set_mode("i")
end, { desc = "Enter notes at the cursor from the keyboard, in a new clip if there is none" })
--- How the message of a fade names its curve.
local function curve_words(curve) return string.format("with the curve %g", curve) end
--- The parameter of `:adjust` that shapes a fade: + and - in the panel of `<leader>.` change it first.
local CURVE = { name = "curve", min = -1, max = 1, step = 0.25, default = 0 }
--- The curve of a crossfade when none is given: the square root on both sides, so that the two keep the power of the sound.
local CROSSFADE_CURVE = -1

command("clip.fade", function(ctx)
  local clip = need_clip()
  if not clip then return end
  if clip.kind ~= "audio" then return paw.notify("only audio clips fade", "warn") end
  local fade_in, fade_out = tonumber(ctx.args["in"]), tonumber(ctx.args.out)
  local curve = tonumber(ctx.args.curve or ctx.args[3])
  if ctx.args[1] then
    fade_in, fade_out = tonumber(ctx.args[1]), tonumber(ctx.args[2] or ctx.args[1])
    -- `:adjust` changes one end and keeps the other as the first line gave it.
    ctx.args = { ["in"] = fade_in, out = fade_out, curve = curve }
  end
  if not fade_in and not fade_out and not curve then
    -- Alone, it asks: one number for both ends, or two.
    return paw.ui.input({
      prompt = string.format("Fade %s in and out, in beats (now %g %g): ", clip.name, clip.fade_in, clip.fade_out),
      label = "Fade the clip",
    }, function(text)
      local a, b = text:match("^%s*([%d%.]+)%s*([%d%.]*)%s*$")
      if not a then return paw.notify("type one length for both ends, or two: `1 2`", "warn") end
      paw.commands.run("clip.fade", { tonumber(a), tonumber(b) or tonumber(a) })
    end)
  end
  if fade_in then clip.fade_in = math.min(math.max(0, fade_in), clip.length) end
  if fade_out then clip.fade_out = math.min(math.max(0, fade_out), clip.length) end
  if curve then
    clip.fade_in_curve, clip.fade_out_curve = curve, curve
  end
  local curves = clip.fade_in_curve == clip.fade_out_curve and curve_words(clip.fade_in_curve)
    or string.format("with the curves %g and %g", clip.fade_in_curve, clip.fade_out_curve)
  paw.notify(
    string.format("%s fades in over %g beats and out over %g, %s", clip.name, clip.fade_in, clip.fade_out, curves)
  )
end, {
  desc = "Fade an audio clip in and out, in beats, with a curve from -1 to 1: `clip.fade in=1 out=2 curve=0.5`, `clip.fade 0.5`, `clip.fade 0`; alone, it asks",
  adjust = {
    { name = "in", min = 0, step = 0.25 },
    { name = "out", min = 0, step = 0.25 },
    { name = "curve", min = -1, max = 1, step = 0.25 },
  },
})
command("clip.fade.cursor", function(ctx)
  local which = tostring(ctx.args.side or ctx.args[1] or "")
  if which ~= "in" and which ~= "out" then return paw.notify("usage: clip.fade.cursor in|out", "warn") end
  local clip = need_clip()
  if not clip then return end
  if clip.kind ~= "audio" then return paw.notify("only audio clips fade", "warn") end
  -- A count is the length in beats; else the fade reaches the cursor.
  local beats = tonumber(ctx.args.beats) or ctx.count
  if not beats then beats = which == "in" and cursor.beat - clip.start or clip.start + clip.length - cursor.beat end
  beats = math.min(math.max(0, beats), clip.length)
  local field = "fade_" .. which
  local curve = tonumber(ctx.args.curve) or clip[field .. "_curve"]
  ctx.args = { side = which, beats = beats, curve = curve }
  clip[field], clip[field .. "_curve"] = beats, curve
  if beats == 0 then return paw.notify(string.format("%s has no fade-%s", clip.name, which)) end
  paw.commands.about("the fade-" .. which .. " of " .. clip.name)
  paw.notify(
    string.format(
      "%s fades %s over %g beat%s, %s",
      clip.name,
      which,
      beats,
      beats == 1 and "" or "s",
      curve_words(curve)
    )
  )
end, {
  desc = "Fade the audio clip in from its start to the cursor (`in`), or out from the cursor to its end (`out`); a count gives the beats, `curve=` the shape from -1 to 1",
  label = "Fade the clip",
  adjust = { CURVE, { name = "beats", min = 0, step = 0.25 } },
})
command("clip.crossfade", function(ctx)
  local clip = need_clip()
  if not clip then return end
  local finish, next_clip = clip.start + clip.length, nil
  for _, other in ipairs(clip:part():clips()) do
    if other.id ~= clip.id and other.start > clip.start and (not next_clip or other.start < next_clip.start) then
      next_clip = other
    end
  end
  if not next_clip or clip.kind ~= "audio" or next_clip.kind ~= "audio" then
    return paw.notify("a crossfade needs an audio clip here and another after it", "warn")
  end
  -- Let this clip run on under the start of the next for as long as its
  -- file has sound, and fade the two across each other there.
  local beats = tonumber(ctx.args.beats or ctx.args[1]) or ctx.count or paw.timegrid.step()
  local curve = tonumber(ctx.args.curve) or CROSSFADE_CURVE
  ctx.args = { beats = beats, curve = curve }
  local overlap = math.min(beats, next_clip.length)
  local file_end = clip.start + api.clip_source_length(clip.id)
  local reach = math.min(next_clip.start + overlap, file_end)
  if reach > finish then clip.length = reach - clip.start end
  overlap = clip.start + clip.length - next_clip.start
  if overlap <= 0 then return paw.notify("the clips do not meet: move them together first", "warn") end
  clip.fade_out, next_clip.fade_in = overlap, overlap
  clip.fade_out_curve, next_clip.fade_in_curve = curve, curve
  paw.commands.about(clip.name .. " into " .. next_clip.name)
  paw.notify(
    string.format("%s fades into %s over %g beats, %s", clip.name, next_clip.name, overlap, curve_words(curve))
  )
end, {
  desc = "Fade this audio clip into the next one over some beats, with a curve from -1 to 1: `clip.crossfade 1 curve=-1`",
  label = "Crossfade the clips",
  adjust = {
    { name = "curve", min = -1, max = 1, step = 0.25, default = CROSSFADE_CURVE },
    { name = "beats", min = 0, step = 0.25 },
  },
})
-- Stretching, pitch shifting and looping: `paw.stretch`.
local function stretch_run(f, ...)
  local ok, err = pcall(f, ...)
  if not ok then paw.notify(messages.reason(err), "warn") end
  return ok
end
command("clip.stretch", function(ctx)
  local clip = need_clip()
  if not clip then return end
  if clip.kind ~= "audio" then return paw.notify("only audio clips are stretched", "warn") end
  local word, to = ctx.args[1], tonumber(ctx.args.to)
  local ok
  if to then
    ok = stretch_run(paw.stretch.to, clip.id, to)
  elseif word == "selection" or word == "loop" then
    local from, finish = require("paw.render").ranges[word]()
    if not from then return paw.notify(finish, "warn") end
    ok = stretch_run(paw.stretch.fit, clip.id, from, finish)
  elseif word == "reset" then
    ok = stretch_run(paw.stretch.reset, clip.id)
  elseif tonumber(word) then
    ok = stretch_run(paw.stretch.set, clip.id, tonumber(word))
  else
    return paw.ui.input(
      { prompt = string.format("Stretch %s to (now ×%g): ", clip.name, clip.stretch), label = "Stretch the clip" },
      function(text) paw.commands.run("clip.stretch", { tonumber(text) or text }) end
    )
  end
  if ok then paw.notify(string.format("%s plays ×%g as long as its file", clip.name, clip.stretch)) end
end, {
  desc = "Stretch an audio clip, keeping its pitch: `clip.stretch 1.5` (times as long), `clip.stretch to=8` (beats), `clip.stretch selection`, `clip.stretch loop`, `clip.stretch reset`",
})
command("clip.pitch", function(ctx)
  local clip = need_clip()
  if not clip then return end
  if clip.kind ~= "audio" then
    return paw.notify("only audio clips are shifted: transpose a MIDI clip's notes", "warn")
  end
  local semitones = tonumber(ctx.args[1])
  if not semitones then
    return paw.ui.input(
      { prompt = string.format("Shift %s by semitones (now %+g): ", clip.name, clip.pitch), label = "Shift the pitch" },
      function(text)
        if tonumber(text) then paw.commands.run("clip.pitch", { tonumber(text) }) end
      end
    )
  end
  if stretch_run(paw.stretch.pitch, clip.id, semitones) then
    paw.notify(string.format("%s plays %+g semitones from its file", clip.name, semitones))
  end
end, {
  desc = "Shift an audio clip's pitch by semitones, keeping its length: `clip.pitch 3`, `clip.pitch -0.5`, `clip.pitch 0`",
})
command("clip.tempo", function(ctx)
  local clip = need_clip()
  if not clip then return end
  local word = ctx.args[1]
  if word == "off" then
    stretch_run(paw.stretch.follow, clip.id, false)
    return paw.notify(clip.name .. " keeps its length in seconds")
  end
  if stretch_run(paw.stretch.follow, clip.id, tonumber(word)) then
    paw.notify(string.format("%s follows the tempo; its sound is at %g BPM", clip.name, clip.source_tempo))
  end
end, {
  desc = "Make an audio clip keep its beats when the tempo changes, stretched to fit: `clip.tempo 120` (its sound's tempo), `clip.tempo` (as it plays now), `clip.tempo off`",
})
command("clip.stretch_mode", function(ctx)
  local clip = need_clip()
  if not clip then return end
  local mode = ctx.args[1]
  if mode then stretch_run(function() clip.stretch_mode = mode end) end
  paw.notify(clip.name .. " is stretched as " .. tostring(clip.stretch_mode))
end, {
  desc = "How an audio clip is stretched: `clip.stretch_mode tonal` (held notes), `percussive` (drums, speech), `auto`",
  complete = { "auto", "tonal", "percussive" },
})
local function warp_onsets(clip, ctx)
  local onsets = require("paw.onset_markers")
  local sensitivity = tonumber(ctx.args.sensitivity) or tonumber(ctx.args[2]) or onsets.DEFAULT
  if sensitivity < 0 or sensitivity > 1 then
    return paw.notify("the sensitivity goes from 0 to 1, not " .. sensitivity, "warn")
  end
  ctx.args = { sensitivity = sensitivity }
  ctx.clip_id = clip.id
  local data, file_at = paw.api.clip_get(clip.id), paw.stretch.file_at
  local found = onsets.kept(data, file_at)
  if not found then
    paw.commands.not_adjustable()
    onsets.measure(
      data,
      file_at,
      function() paw.commands.run("clip.warp", { sensitivity = sensitivity }, { clip_id = clip.id }) end
    )
    return paw.notify("measuring the hits of " .. clip.name .. "...")
  end
  local count
  if not stretch_run(function() count = onsets.place(data, found, sensitivity, file_at) end) then return end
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
command("clip.warp", function(ctx)
  local clip = ctx.clip_id and paw.clip(ctx.clip_id) or need_clip()
  if not clip then return end
  if clip.kind ~= "audio" then return paw.notify("only audio clips have warp markers", "warn") end
  local word, beat = ctx.args[1] or (ctx.args.sensitivity and "onsets") or "add", cursor.beat
  if word == "onsets" then return warp_onsets(clip, ctx) end
  paw.commands.not_adjustable()
  local index = tonumber(ctx.args[2])
  local function say(i)
    local m = api.clip_get(clip.id).warp[i]
    paw.notify(string.format("warp marker %d: %.3f s into the file, at %s", i, m.source, paw.time.format(m.beat)))
  end
  local i
  if word == "add" then
    if stretch_run(function() i = paw.stretch.warp_add(clip.id, index or beat) end) then say(i) end
  elseif word == "remove" or word == "move" then
    index = index or paw.stretch.warp_near(clip, beat)
    if not index then return paw.notify(clip.name .. " has no warp markers", "warn") end
    if word == "remove" then
      if stretch_run(paw.stretch.warp_remove, clip.id, index) then
        paw.notify("warp marker " .. index .. " taken off")
      end
    elseif stretch_run(function() i = paw.stretch.warp_move(clip.id, index, tonumber(ctx.args[3]) or beat) end) then
      say(i)
    end
  elseif word == "snap" then
    if stretch_run(paw.stretch.warp_snap, clip.id) then paw.notify(clip.name .. "'s warp markers are on the grid") end
  elseif word == "clear" then
    if stretch_run(function() clip.warp = {} end) then paw.notify(clip.name .. " has no warp markers now") end
  else
    paw.notify("clip.warp add, remove, move, snap, onsets or clear", "warn")
  end
end, {
  desc = "Warp markers: `clip.warp` pins the sound at the cursor; `clip.warp move` pulls the nearest marker to the cursor (`move 2`: marker 2, `move 2 8.5`: to beat 8.5); `clip.warp remove`, `snap` (all onto the grid), `clear`; `clip.warp onsets 0.7` puts a marker at each hit of the clip (sensitivity 0 to 1, 0.5 if left out)",
  complete = { "add", "remove", "move", "snap", "onsets", "clear" },
  adjust = { { name = "sensitivity", min = 0, max = 1, step = 0.1, default = 0.5 } },
})
command("clip.formants", function(ctx)
  local clip = need_clip()
  if not clip then return end
  if clip.kind ~= "audio" then return paw.notify("only audio clips are shifted", "warn") end
  local word = ctx.args[1]
  local on = word == "on" or (word ~= "off" and not clip.formants)
  if stretch_run(function() clip.formants = on end) then
    paw.notify(clip.name .. (on and " keeps its formants when shifted" or " shifts its formants with its pitch"))
  end
end, {
  desc = "Keep an audio clip's formants when its pitch is shifted, so that a voice keeps its size: `clip.formants on`, `off`, or turn it over",
  complete = { "on", "off" },
})
command("clip.repeat", function(ctx)
  local clip = need_clip()
  if not clip then return end
  local word = ctx.args[1]
  if word == "off" or (word == nil and clip.loop) then
    stretch_run(paw.stretch.loop, clip.id, false)
    return paw.notify(clip.name .. " no longer repeats")
  end
  if stretch_run(paw.stretch.loop, clip.id, true, tonumber(word)) then
    paw.notify(string.format("%s repeats every %g beats: drag its end out to repeat it", clip.name, clip.loop_length))
  end
end, {
  desc = "Make a clip repeat its notes or sound when you make it longer. `clip.repeat` turns it on or off, `clip.repeat 4` repeats the first 4 beats, `clip.repeat off` turns it off. It is not the playback loop (`transport.loop`)",
})
command("clip.edit", function()
  local clip = need_clip()
  if not clip then return end
  -- A subproject's clip: the window enters the subproject, as `znn` does.
  local nest = paw.scope.of_clip(clip.id)
  if nest then
    local ok, err = pcall(paw.scope.enter, nest)
    if not ok then return paw.notify(tostring(err), "warn") end
    return paw.notify(paw.scope.describe() .. " · `zw` goes back")
  end
  -- An extension with an editor of its own for this clip opens it, as it
  -- does for a double click in a graphical frontend.
  for _, opener in ipairs(paw.frontend.openers) do
    if opener(clip) then return end
  end
  local ok, why = paw.editor.open(clip)
  if not ok then paw.notify(why, "warn") end
end, {
  desc = "Open the clip in its default editor (`:editor`), or one an extension has for it; a subproject's clip enters the subproject",
})
