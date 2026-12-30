-- Commands and keys of the UTAU extension. Everything here uses the public
-- `paw` module, like runtime/lua/paw/defaults/ does.
local api = paw.api
local utau = require("utau")
local batch = require("utau.batch")
local picker = require("utau.singer_picker")
local command, map = paw.command, paw.keymap.set

--- The vocal part the cursor is on, or a warning.
local function vocal_part()
  local id = paw.cursor.part_id()
  if id and utau.device_of(id) then return id end
  paw.notify("not a vocal part: `:utau.part` adds one, `:utau.voice` makes this one sing", "warn")
end

local function is_vocal(clip_id)
  local clip = api.clip_get(clip_id)
  return clip.kind == "midi" and utau.device_of(clip.part) ~= nil
end

--- The place of the note of `clip` at `beat` of the clip and `pitch`, or nil.
local function note_at(clip_id, beat, pitch)
  for place, note in ipairs(api.clip_notes(clip_id)) do
    if note.pitch == pitch and note.start <= beat and beat < note.start + note.length then return place end
  end
end

--- The vocal clips of the selected notes of the note editor `editor`, else
--- of the note at its cursor, else its clip.
local function editor_targets(editor, sel)
  local out = {}
  if sel and sel.view ~= "arrange" then
    for _, portion in ipairs(editor:portions()) do
      local _, places = paw.edit.roll.notes(portion.clip, sel)
      if #places > 0 and is_vocal(portion.id) then
        local which = {}
        for _, place in ipairs(places) do
          which[place] = true
        end
        out[#out + 1] = { clip = portion.id, which = which, count = #places }
      end
    end
    return out
  end
  local clip = editor:clip()
  if not (clip and is_vocal(clip.id)) then return out end
  local place = note_at(clip.id, editor:beat(), editor.pitch)
  if place then return { { clip = clip.id, which = { [place] = true }, count = 1 } } end
  return { { clip = clip.id, count = #api.clip_notes(clip.id) } }
end

--- What a utau command of notes changes, as `{ clip, which, count }`
--- each: `which` the set of note places (nil for each note of the clip)
--- and `count` the number of notes. In a note editor: the selected notes,
--- else the note at the cursor, else the notes of the clip. Elsewhere: the
--- selected vocal clips, else the vocal clip under the cursor. Gives a
--- warning when there is none.
local function note_targets()
  local sel = paw.selection.extent()
  local editor = paw.editor.focused()
  local out
  if editor then
    out = editor_targets(editor, sel)
  elseif sel and sel.view == "arrange" then
    out = {}
    for _, c in ipairs(paw.edit.arrange.clips(sel)) do
      if is_vocal(c.id) then out[#out + 1] = { clip = c.id, count = #api.clip_notes(c.id) } end
    end
  else
    local clip = paw.cursor.clip()
    out = clip and is_vocal(clip.id) and { { clip = clip.id, count = #api.clip_notes(clip.id) } } or {}
  end
  if #out == 0 then
    paw.notify("no vocal clip under the cursor or in the selection", "warn")
    return nil
  end
  return out
end

--- What a command did to `targets`: `preset vib_gentle on 3 clips of
--- Lead: 48 notes`.
local function on_targets(what, targets)
  local notes, parts, names = 0, {}, {}
  for _, t in ipairs(targets) do
    notes = notes + t.count
    local part = api.clip_get(t.clip).part
    if not parts[part] then
      parts[part] = true
      names[#names + 1] = api.part_get(part, "name")
    end
  end
  return string.format(
    "%s on %d %s of %s: %d %s",
    what,
    #targets,
    #targets == 1 and "clip" or "clips",
    #names == 1 and names[1] or (#names .. " parts"),
    notes,
    notes == 1 and "note" or "notes"
  )
end

local function set_singer(part, words)
  if #words == 0 then return picker:open(part) end
  local query = table.concat(words, " ")
  local s = utau.choose_singer(part, query)
  if s then
    paw.notify("singer: " .. s.name)
  elseif #utau.singers > 0 then
    paw.notify("no singer matches `" .. query .. "`", "warn")
  end
end

-- The keys of meta that the extension keeps: the voice of each note
-- (phonemes, tuning, vibrato, expressions), the voice of a device, and the
-- id of a vocal clip. A note's lyric is the note's own field.
paw.meta.define("utau", { title = "The voice of a note or a device: phonemes, tuning, the singer" })
paw.meta.define("utau_clip", { title = "The id of a vocal clip, which a copy keeps" })

-- A vocal part is a kind of part (`paw.part_kinds`): `:part.add vocal`,
-- `:part.new`, the window's menus that make a part, the header's `V`, `K`
-- and Enter on its clips all come from here.
paw.kinds.define("part", "vocal", {
  title = "Vocal part",
  letter = "V",
  desc = "sung by a singer of OpenUtau's",
  -- The singing device first, then the singer: the words after the kind
  -- (`part.add vocal Katyusha`), or chosen from a list (not with `ask = false`).
  create = function(part, args)
    if not utau.device_of(part.id) then part:add_device(utau.DEVICE, nil, { index = 1 }) end
    utau.sync()
    if args.ask ~= false then set_singer(part.id, args.words or {}) end
  end,
  singer = require("utau.singer"),
  describe = function(id)
    local config = utau.config(id)
    local singer = config.singer and utau.find_singer(config.singer)
    local words = singer and singer.name or config.singer or "no singer yet"
    if utau.frozen(id) then words = words .. ", frozen" end
    return words
  end,
  -- Vocal parts made before there were kinds of part have the device.
  is = function(id) return utau.device_of(id) ~= nil end,
})

command("utau.part", function(ctx)
  local args = { kind = "vocal", name = ctx.args.name or "Vocal" }
  for i, word in ipairs(ctx.args) do
    args[i] = word
  end
  paw.cmd("part.add", args)
end, { desc = "Add a vocal part, with a singer: `utau.part Katyusha` (as `part.add vocal Katyusha`)" })

command("utau.voice", function()
  local part = paw.cursor.part()
  if not part then return paw.notify("no part selected", "warn") end
  if utau.device_of(part.id) then return paw.notify("already a vocal part") end
  paw.part_kinds.set(part, "vocal", { ask = false })
end, { desc = "Make the cursor part a vocal part" })

command("utau.singer", function(ctx)
  local part = vocal_part()
  if part then set_singer(part, ctx.args) end
end, { desc = "Choose the singer of the vocal part; with no name, from a list" })

for _, field in ipairs({ "renderer", "resampler" }) do
  command("utau." .. field, function(ctx)
    local part = vocal_part()
    if not part then return end
    local value = ctx.args[1]
    if not value then
      return paw.notify(string.format("%s: %s", field, utau.config(part)[field] or "(the singer's default)"))
    end
    utau.configure(part, { [field] = value == "default" and false or value })
  end, { desc = "Set the vocal part's " .. field .. " (`default` for the singer's own)" })
end

local sung = require("utau.sung")

--- The phonemizers of the engine in a pager: a title with the phonemizer
--- that sings the part, then a line for each with its tag, the name that
--- OpenUtau shows and its language.
local function page_phonemizers(part)
  if #utau.phonemizers == 0 then
    return paw.notify("the engine has listed no phonemizers yet: the engine is " .. tostring(utau.engine.state), "warn")
  end
  local current, why = utau.phonemizer_of(part), ""
  if not utau.config(part).phonemizer then
    if current ~= "" then
      why = " (the singer's default)"
    elseif utau.chosen[part] then
      current, why = utau.chosen[part], " (a test of the voicebank chose it)"
    end
  end
  local title = string.format(
    "Phonemizers for %s: %s%s",
    api.part_get(part, "name"),
    current ~= "" and sung.display_name(current, utau.phonemizers)
      or "OpenUtau's default, which sings each lyric as an alias of the voicebank",
    why
  )
  local tag_width, name_width = 0, 0
  for _, p in ipairs(utau.phonemizers) do
    tag_width = math.max(tag_width, #(p.tag or ""))
    name_width = math.max(name_width, #(p.name or ""))
  end
  local lines = {}
  for _, p in ipairs(utau.phonemizers) do
    lines[#lines + 1] = string.format(
      "%s %-" .. tag_width .. "s  %-" .. name_width .. "s  %s",
      p.id == current and "●" or " ",
      p.tag or "",
      p.name or "",
      (p.language or ""):lower()
    )
  end
  paw.ui.page(title, lines)
end

--- The language that the voice of `part` sings when no phonemizer is set
--- (its singer's own phonemizer, or the one that a test of the voicebank
--- chose), and the name of the singer; nil when nothing tells.
local function voice_language(part)
  local name = utau.config(part).singer
  local singer = name and utau.find_singer(name)
  if not singer then return nil end
  local own = singer.phonemizer
  if (own or "") == "" then own = utau.chosen[part] end
  return own and sung.language(own, utau.phonemizers), singer.name
end

--- Say that `part` has the phonemizer `chosen` now, and warn when it reads
--- another language than the voice sings.
local function tell_phonemizer(part, chosen)
  local name = chosen.name ~= "" and chosen.name or chosen.id
  local reads = sung.language(chosen.id, utau.phonemizers)
  local sings, singer = voice_language(part)
  if not (reads and sings) or reads == sings then return paw.notify("phonemizer: " .. name) end
  paw.notify(
    string.format(
      "phonemizer: %s reads %s, and %s is a voice of %s: it can lack the sounds. `:utau.phonemizer default` gives back its own",
      name,
      sung.language_name(reads),
      singer,
      sung.language_name(sings)
    ),
    "warn"
  )
end

command("utau.phonemizer", function(ctx)
  local part = vocal_part()
  if not part then return end
  local query = table.concat(ctx.args, " ")
  if query == "" then return page_phonemizers(part) end
  if query == "default" then
    utau.configure(part, { phonemizer = false })
    return paw.notify("phonemizer: the singer's default")
  end
  if #utau.phonemizers == 0 then
    if not query:find(".", 1, true) then
      return paw.notify(
        "the engine has listed no phonemizers yet, so `"
          .. query
          .. "` names none: give the whole id, as `OpenUtau.Plugin.Builtin.ArpasingPhonemizer`",
        "warn"
      )
    end
    utau.configure(part, { phonemizer = query })
    return paw.notify("phonemizer: " .. query .. " (the engine has listed no phonemizers yet to check it)", "warn")
  end
  local found = utau.find_phonemizers(query, part)
  if #found == 0 then
    return paw.notify("no phonemizer matches `" .. query .. "`: `:utau.phonemizer` lists them", "warn")
  end
  if #found > 1 then
    local names = {}
    for i, p in ipairs(found) do
      names[i] = sung.short_name(p.id)
    end
    return paw.notify(
      string.format("`%s` names %d phonemizers: %s: give more of the name", query, #found, table.concat(names, ", ")),
      "warn"
    )
  end
  utau.configure(part, { phonemizer = found[1].id })
  tell_phonemizer(part, found[1])
end, {
  desc = "Set the vocal part's phonemizer by its tag or a part of its name (`default` for the singer's own); with no name, list them in a pager",
  complete = function()
    local out = { "default" }
    for _, p in ipairs(utau.phonemizers) do
      out[#out + 1] = sung.short_name(p.id)
    end
    return out
  end,
})

command("utau.color", function(ctx)
  local part = vocal_part()
  if part then utau.configure(part, { voice_color = ctx.args[1] or false }) end
end, { desc = "Set the vocal part's voice colour (a subbank name), or clear it" })

command("utau.batch", function(ctx)
  local id = ctx.args[1]
  if not id then
    local names = {}
    for _, op in ipairs(batch.OPS) do
      names[#names + 1] = op.id .. ": " .. op.name
    end
    return paw.notify(table.concat(names, "\n"))
  end
  if not batch.BY_ID[id] then return paw.notify("no batch edit `" .. id .. "`: `:utau.batch` lists them", "warn") end
  local targets = note_targets()
  if not targets then return end
  local count = 0
  for _, t in ipairs(targets) do
    count = count + batch.run(id, t.clip, ctx.args, t.which)
  end
  paw.notify(string.format("%s, %d changed", on_targets(id, targets), count))
end, {
  desc = "Run a batch edit on the selected notes or vocal clips, else the note or vocal clip at the cursor; no name lists them",
  range = true,
  complete = function()
    local out = {}
    for _, op in ipairs(batch.OPS) do
      out[#out + 1] = op.id
    end
    return out
  end,
})

command("utau.preset", function(ctx)
  local id = ctx.args[1]
  if not id then
    local names = {}
    for _, p in ipairs(batch.PRESETS) do
      names[#names + 1] = p.id .. ": " .. p.name
    end
    return paw.notify(table.concat(names, "\n"))
  end
  if not batch.PRESET_BY_ID[id] then
    return paw.notify("no tuning preset `" .. id .. "`: `:utau.preset` lists them", "warn")
  end
  local targets = note_targets()
  if not targets then return end
  for _, t in ipairs(targets) do
    batch.preset(id, t.clip, t.which)
  end
  paw.notify(on_targets("preset " .. id, targets))
end, {
  desc = "Apply a tuning preset to the selected notes or vocal clips, else the note or vocal clip at the cursor; no name lists them",
  range = true,
  complete = function()
    local out = {}
    for _, p in ipairs(batch.PRESETS) do
      out[#out + 1] = p.id
    end
    return out
  end,
})

command("utau.render", function()
  local part = vocal_part()
  if part then utau.sing_again(part) end
end, { desc = "Render the vocal part again from scratch" })

command("utau.import", function(ctx)
  local path = ctx.args[1]
  if not path then return paw.notify("usage: utau.import <file.ustx|.ust|.vsqx|.svp|.mid|.musicxml>", "warn") end
  local ok, result = pcall(require("utau.import").file, path, { at = paw.cursor.beat })
  if not ok then return paw.notify("utau.import: " .. tostring(result), "error") end
  paw.notify(string.format("imported %d vocal parts from %s", #result, path))
end, { desc = "Import an OpenUtau, UTAU or other singing project as vocal parts", raw = true, complete = "files" })

-- Getting the work out ----------------------------------------------------------------

local function args_parts(ctx)
  if ctx.args.all then return nil end
  local part = vocal_part()
  return part and { part } or false
end

command("utau.export", function(ctx)
  local path = ctx.args[1]
  if not path then return paw.notify("usage: utau.export <file.ustx|.ust|.mid> [all=1] [clip=1]", "warn") end
  local opts = {}
  if ctx.args.clip then
    local clip = paw.cursor.clip()
    if not clip or not utau.device_of(api.clip_get(clip.id).part) then
      return paw.notify("no vocal clip under the cursor", "warn")
    end
    opts.clip = clip.id
  else
    opts.parts = args_parts(ctx)
    if opts.parts == false then return end
  end
  local ok, files = pcall(require("utau.export").write, tostring(path), opts)
  if not ok then return paw.notify("utau.export: " .. tostring(files), "error") end
  paw.notify("exported " .. table.concat(files, ", "))
end, {
  desc = "Export the vocal part to OpenUtau (.ustx), UTAU (.ust) or MIDI with lyrics (.mid); `all=1` every vocal part, `clip=1` the clip",
})

command("utau.openutau", function()
  local ok, path, argv = pcall(require("utau.export").open)
  if not ok then return paw.notify("utau.openutau: " .. tostring(path), "error") end
  paw.notify("opening " .. path .. " in OpenUtau (" .. argv[1] .. ")")
end, { desc = "Write the vocal parts to a .ustx in the project folder and open it in OpenUtau" })

-- Freezing ---------------------------------------------------------------------------------

command("utau.freeze", function()
  local part = vocal_part()
  if not part then return end
  local ok, audio = pcall(require("utau.freeze").freeze, part)
  if not ok then return paw.notify("utau.freeze: " .. tostring(audio), "warn") end
  paw.notify(
    api.part_get(part, "name")
      .. " is frozen: it plays as audio on "
      .. audio.name
      .. "; `:utau.unfreeze` to sing it again"
  )
end, { desc = "Render the vocal part to audio on a part below it, and stop singing it" })

command("utau.unfreeze", function()
  local id = paw.cursor.part_id()
  -- On the audio part of a frozen part too.
  for _, vocal in ipairs(utau.vocal_parts()) do
    if require("utau.freeze").audio(vocal.part) == id then id = vocal.part end
  end
  if not id or not utau.device_of(id) then return paw.notify("not a vocal part", "warn") end
  local ok, err = pcall(require("utau.freeze").unfreeze, id)
  if not ok then return paw.notify("utau.unfreeze: " .. tostring(err), "warn") end
  paw.cursor.set_part(id)
end, { desc = "Sing the frozen vocal part again, and remove its audio" })

-- Singer presets -------------------------------------------------------------------------

local presets = require("utau.singer_presets")

command("utau.singer_save", function(ctx)
  local part = vocal_part()
  if not part then return end
  local name = table.concat(ctx.args, " ")
  if name == "" then return paw.notify("usage: utau.singer_save <name>", "warn") end
  local ok, path = pcall(presets.save, part, name)
  if not ok then return paw.notify("utau.singer_save: " .. tostring(path), "error") end
  paw.notify("saved the voice as `" .. name .. "` (" .. path .. ")")
end, { desc = "Save the vocal part's voice as a singer preset: `utau.singer_save Soft Kitane`" })

local function preset_line(p)
  local options = {}
  for k, v in pairs(p.options or {}) do
    options[#options + 1] = k .. "=" .. tostring(v)
  end
  table.sort(options)
  return {
    tostring(p.name),
    "singer: " .. tostring(p.singer),
    "phonemizer: " .. (p.phonemizer ~= "" and p.phonemizer or "default"),
    "renderer: " .. (p.renderer ~= "" and p.renderer or "default"),
    "resampler: " .. (p.resampler ~= "" and p.resampler or "default"),
    "options: " .. (#options > 0 and table.concat(options, " ") or "none"),
  }
end

paw.pick.sources:put("utau_presets", {
  desc = "Give the vocal part a saved singer preset",
  title = "Singer presets",
  items = function() return presets.list() end,
  format = function(p) return string.format("%s  (%s)", p.name, p.singer ~= "" and p.singer or "no singer") end,
  preview = preset_line,
  empty = "no singer presets yet: `:utau.singer_save <name>` saves one",
  on_choose = function(p)
    local part = vocal_part()
    if part then
      presets.apply(part, p)
      paw.notify("voice: " .. p.name)
    end
  end,
})

command("utau.singer_preset", function(ctx)
  local part = vocal_part()
  if not part then return end
  local name = table.concat(ctx.args, " ")
  if name == "" then return paw.pick("utau_presets") end
  local ok, p = pcall(presets.apply, part, name)
  if not ok then return paw.notify("utau.singer_preset: " .. tostring(p), "warn") end
  paw.notify("voice: " .. p.name)
end, {
  desc = "Give the vocal part a singer preset; with no name, from a list",
  complete = function()
    local out = {}
    for _, p in ipairs(presets.list()) do
      out[#out + 1] = p.name
    end
    return out
  end,
})

command("utau.singer_delete", function(ctx)
  local name = table.concat(ctx.args, " ")
  if name == "" then return paw.notify("usage: utau.singer_delete <name>", "warn") end
  paw.notify(
    presets.delete(name) and ("deleted the singer preset `" .. name .. "`") or ("no singer preset `" .. name .. "`")
  )
end, { desc = "Delete a singer preset" })

-- Installing singers -----------------------------------------------------------------------

local install = require("utau.install")

command("utau.install", function(ctx)
  local path = ctx.args[1]
  if not path then
    return paw.notify("usage: utau.install <voicebank.zip|.rar|.7z|.uar|.vogeon|.oudep|folder>", "warn")
  end
  paw.notify("installing " .. tostring(path) .. " into " .. install.target() .. " ...")
  local ok, installed = pcall(install.install, tostring(path))
  if not ok then return paw.notify("utau.install: " .. tostring(installed), "error") end
  local lines = {}
  for _, x in ipairs(installed) do
    lines[#lines + 1] = x.path .. " (" .. x.kind .. ")"
  end
  paw.notify("installed " .. table.concat(lines, ", "))
end, {
  desc = "Install a voicebank archive, Vogen singer, dependency package or voicebank folder for OpenUtau",
  raw = true,
})

paw.pick.sources:put("utau_singers", {
  desc = "The installed singers; choosing one gives it to the vocal part",
  title = "Installed singers",
  items = function()
    if #utau.singers == 0 and utau.engine.state == "off" then utau.sync() end
    return install.installed()
  end,
  format = function(s) return string.format("%s  [%s]", s.name, s.type or "?") end,
  preview = function(s)
    return { s.name, "type: " .. tostring(s.type), "author: " .. tostring(s.author or ""), tostring(s.path or "") }
  end,
  empty = "no singers installed: `:utau.install <voicebank.zip>` installs one",
  on_choose = function(s)
    local part = paw.cursor.part_id()
    if part and utau.device_of(part) and s.id then
      utau.configure(part, { singer = s.id })
      paw.notify("singer: " .. s.name)
    end
  end,
})

command(
  "utau.singers",
  function() paw.pick("utau_singers") end,
  { desc = "List the installed singers (choosing one gives it to the vocal part)" }
)

-- Harmony and doubling ---------------------------------------------------------------------

local harmony = require("utau.harmony")

command("utau.harmony", function(ctx)
  local part = vocal_part()
  if not part then return end
  local ok, made, info = pcall(harmony.create, part, {
    interval = ctx.args[1] or "3up",
    key = ctx.args.key,
    preset = ctx.args.preset,
  })
  if not ok then return paw.notify("utau.harmony: " .. tostring(made), "warn") end
  paw.cursor.set_part(made)
  paw.notify(
    string.format(
      "%s: %d notes, a %s in %s (%s)",
      made.name,
      info.notes,
      info.interval.name,
      #info.keys > 0 and table.concat(info.keys, ", ") or harmony.key_name(info.key),
      info.key_source
    )
  )
end, {
  desc = "Add a harmony part under the vocal part: `utau.harmony 3up` (3up 3down 5up 4down 6down 8up 8down), `key=Dm`, `key=F#_major`, `preset=name`",
  complete = function()
    local out = {}
    for _, iv in ipairs(harmony.INTERVALS) do
      out[#out + 1] = iv.id
    end
    return out
  end,
})

command("utau.double", function(ctx)
  local part = vocal_part()
  if not part then return end
  local ok, made, info = pcall(harmony.create, part, {
    interval = "double",
    take = tonumber(ctx.args.take) or 1,
    preset = ctx.args.preset,
  })
  if not ok then return paw.notify("utau.double: " .. tostring(made), "warn") end
  paw.cursor.set_part(made)
  paw.notify(string.format("%s: %d notes with their own timing and tuning", made.name, info.notes))
end, {
  desc = "Add a double of the vocal part: the same notes, a little apart in timing and tuning (`take=2` for another)",
})

-- What depends on the renderer -------------------------------------------------------------

local renderer = require("utau.renderer")

local function on_off(value, current)
  if value == nil then return not current end
  value = tostring(value):lower()
  return value == "on" or value == "true" or value == "1"
end

command("utau.ai_pitch", function(ctx)
  local part = vocal_part()
  if not part then return end
  local on = on_off(ctx.args[1], renderer.option(part, "pitchmode") ~= "manual")
  renderer.ai_pitch(part, on)
  local singer = utau.find_singer(utau.config(part).singer or "")
  if on and singer and singer.sings_pitch == false then
    return paw.notify(
      "AI pitch is on, but "
        .. singer.name
        .. " has no pitch model: the voice sings the notes, their vibrato and the drawn pitch",
      "warn"
    )
  end
  paw.notify(
    on and "AI pitch on (the pitch model of the voice sings, with the vibrato and the drawn pitch on top)"
      or "AI pitch off (the voice sings the notes, their vibrato and the drawn pitch alone)"
  )
end, { desc = "AI pitch on or off for the vocal part (DiffSinger and other renderers with a pitch model)" })

command("utau.retake", function(ctx)
  local targets = note_targets()
  if not targets then return end
  local action = ctx.args[1] or "new"
  for _, t in ipairs(targets) do
    local id = renderer.retake(t.clip, action, {
      kind = ctx.args.kind or "pitch",
      whole = ctx.args.whole and true or nil,
      index = tonumber(ctx.args.index),
      notes = t.which,
    })
    if not id then return paw.notify("the singing engine is not connected", "warn") end
  end
end, {
  desc = "AI takes of the selected notes or vocal clips: `utau.retake` a new one, `prev`, `next`, `info`; `kind=timbre` for timbre takes",
  range = true,
  complete = function() return { "new", "prev", "next", "info", "select" } end,
})

command("utau.timing", function(ctx)
  local targets = note_targets()
  if not targets then return end
  local take = tonumber(ctx.args[1]) or 1
  local n = 0
  for _, t in ipairs(targets) do
    n = n + renderer.timing(t.clip, take, t.which)
  end
  local what = take > 0 and ("timing take " .. take) or "timing reset"
  paw.notify(string.format("%s, %d changed", on_targets(what, targets), n))
end, {
  desc = "A timing take of the selected notes or vocal clips: note onsets humanized, `utau.timing 2` another, `utau.timing 0` back",
  range = true,
})

command("utau.curve", function(ctx)
  local part = vocal_part()
  if not part then return end
  local abbr = ctx.args[1]
  local list = renderer.extra_expressions(part)
  if not abbr then
    local names, drawn = {}, {}
    for _, x in ipairs(utau.extra_curves(part)) do
      drawn[#drawn + 1] = x.abbr .. " on " .. x.key
    end
    for _, e in ipairs(list) do
      names[#names + 1] = string.format("%s: %s (%g to %g), the renderer's own", e.abbr, e.name, e.min, e.max)
    end
    return paw.notify(table.concat(names, "\n") .. (#drawn > 0 and ("\ndrawn: " .. table.concat(drawn, ", ")) or ""))
  end
  if ctx.args.off then
    return paw.notify(
      renderer.remove_curve(part, abbr) and (abbr .. " is no longer drawn") or ("no curve " .. abbr),
      "info"
    )
  end
  for _, e in ipairs(list) do
    if e.abbr == abbr then
      local ok, slot = pcall(renderer.add_curve, part, e)
      if not ok then return paw.notify("utau.curve: " .. tostring(slot), "warn") end
      return paw.notify(string.format("%s (%s) is drawn on the device's `%s` lane", e.name, abbr, slot))
    end
  end
  paw.notify("no curve `" .. abbr .. "` of the renderer; `:utau.curve` lists them", "warn")
end, {
  desc = "Give a vocal part one of the renderer's own curves (energy, voice colour blends...) as a lane: `utau.curve ene`; `off=1` takes it away; no name lists them",
  complete = function()
    local out = {}
    local part = paw.cursor.part()
    for _, e in ipairs(part and renderer.extra_expressions(part.id) or {}) do
      out[#out + 1] = e.abbr
    end
    return out
  end,
})

command("utau.unison", function(ctx)
  local part = vocal_part()
  if not part then return end
  local voices = tonumber(ctx.args[1]) or 1
  renderer.unison(part, voices, {
    spacing = ctx.args.spacing,
    pitch = ctx.args.pitch,
    timing = ctx.args.timing,
    level = ctx.args.level,
  })
  paw.notify(voices >= 2 and ("unison: " .. voices .. " voices") or "unison off")
end, {
  desc = "Sing the vocal part with several voices: `utau.unison 4 spacing=60 pitch=8 timing=20 level=0`, `utau.unison 1` off",
})

command(
  "utau.shift",
  function(ctx)
    local part = vocal_part()
    if not part then return end
    renderer.shift(part, tonumber(ctx.args[1]) or 0, tonumber(ctx.args.cents) or 0)
  end,
  { desc = "Sing the vocal part higher or lower without moving its notes: `utau.shift 12`, `utau.shift 0 cents=-20`" }
)

command("utau.restart", function()
  utau.engine.stop()
  utau.sync()
end, { desc = "Restart the singing engine" })

command("utau.status", function()
  local e = utau.engine
  local lines = { string.format("engine: %s%s", e.state, e.reason and (" (" .. e.reason .. ")") or "") }
  if e.path then lines[#lines + 1] = "path: " .. e.path end
  if e.info then
    local major, minor = require("utau.proto").version_parts(e.info.version or 0)
    lines[#lines + 1] = string.format(
      "paw-utau-engine %s, OpenUtau %s, protocol %d.%d, can: %s",
      e.info.engine,
      e.info.openutau,
      major,
      minor,
      table.concat(e.info.capabilities or {}, ", ")
    )
  end
  if utau.no_cuda() then lines[#lines + 1] = "no CUDA GPU: DiffSinger renders on the processor" end
  lines[#lines + 1] = string.format("%d singers; log: %s", #utau.singers, e.log_path())
  for _, vocal in ipairs(utau.vocal_parts()) do
    local state, counts, why = utau.status(vocal.part)
    local parts = {}
    for name, n in pairs(counts) do
      parts[#parts + 1] = n .. " " .. name
    end
    table.sort(parts)
    local line = string.format("%s: %s %s", api.part_get(vocal.part, "name"), state, table.concat(parts, ", "))
    lines[#lines + 1] = line .. (why and " (" .. why .. ")" or "")
  end
  local errors = utau.log_errors(10)
  if #errors > 0 then lines[#lines + 1] = "the last errors of the engine:" end
  for _, message in ipairs(errors) do
    lines[#lines + 1] = "  " .. message
  end
  paw.notify(table.concat(lines, "\n"))
end, { desc = "Show what the singing engine is doing" })

-- Keys ------------------------------------------------------------------------------------

-- In the arrange view's insert mode, `u` inserts a vocal clip on a vocal
-- part, and Enter after it opens it in the piano roll (paw.insert).
paw.insert.add("u", {
  kind = "midi",
  desc = "A vocal clip, to sing; Enter opens it in the piano roll",
  order = 15,
  parts = { "vocal" },
  name = "Vocal %d",
  open = function(_, item)
    paw.cursor.set_beat(item.start)
    paw.cmd("clip.insert")
  end,
})
-- From every view, on the leader.
paw.keymap.group("<leader>u", "utau")
map("<leader>ut", "utau.part", { desc = "Add a vocal part" })
map("<leader>uv", "utau.voice", { desc = "Make the cursor part a vocal part" })
map("<leader>us", "utau.singer", { desc = "Choose the vocal part's singer" })
map("<leader>ul", "lyrics", { desc = "Edit the lyrics of the clip as text" })
map("<leader>ur", "utau.render", { desc = "Render the vocal part again from scratch" })
map("<leader>uf", "utau.freeze", { desc = "Render the vocal part to audio, and stop singing it" })
map("<leader>uF", "utau.unfreeze", { desc = "Sing the frozen vocal part again" })
map("<leader>uo", "utau.openutau", { desc = "Open the vocal parts in OpenUtau" })
map("<leader>ui", "utau.status", { desc = "What the singing engine is doing" })
paw.keymap.group("<localleader>V", "vocal", { view = "arrange" })
map("<localleader>Vt", "utau.part", { view = "arrange", desc = "Add a vocal part" })
map("<localleader>Vs", "utau.singer", { view = "arrange", desc = "Choose the vocal part's singer" })

return {}
