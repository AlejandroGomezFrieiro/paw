-- The sampler's kind of part, its commands, and the instrument picker.
local sampler = require("sampler")
local command = paw.command
local api = paw.api

local exists = paw.api.fs_exists

local function tildes(paths)
  local out = {}
  for i, path in ipairs(paths) do
    out[i] = paw.util.tilde(path)
  end
  return out
end

--- Whether words name a file rather than words to find an instrument by:
--- a path, or a name with an instrument's extension.
local function file_like(text)
  return text:find("/", 1, true) ~= nil
    or text:lower():match("%.sfz$") ~= nil
    or text:lower():match("%.dspreset$") ~= nil
end

--- The sampler device of the cursor's part, or a warning.
local function cursor_device()
  local id = paw.cursor.part_id()
  local device = id and sampler.device_of(id)
  if not device then paw.notify("not a sampler part: `:sampler.part` adds one", "warn") end
  return device, id
end

--- One line for what the file does not play as it is written: the first
--- warning, and how many more the problems list has.
local function warned(d)
  local warnings = d.warnings or {}
  if #warnings == 0 then return nil end
  local more = #warnings > 1 and string.format(", and %d more: :copen lists them", #warnings - 1) or ""
  return "sampler: " .. sampler.warning_text(warnings[1]) .. more
end

local function loaded(d)
  paw.qf.changed("sampler")
  local trouble = sampler.trouble(d)
  if trouble then return paw.notify("sampler: " .. trouble, d.silent and "error" or "warn") end
  paw.notify("sampler: " .. sampler.summary(d))
  local warning = warned(d)
  if warning then paw.notify(warning, "warn") end
end

--- The name of the part that holds a device.
local function part_name(device) return api.part_get(api.device_get(device).part).name end

--- Say what a look at the files of a sampler found.
local function tell_refreshed(device, told)
  api.device_sound_changed(device)
  paw.qf.changed("sampler")
  local more = told.changed > 1 and string.format(" and %d more files", told.changed - 1) or ""
  local said = string.format("%s: %s%s changed on the disk", part_name(device), paw.util.tilde(told.file), more)
  if told.error then
    return paw.notify(said .. ", and the instrument from before plays on: " .. paw.util.tilde(told.error), "error")
  end
  local wrong = {}
  if told.kept then
    local others = told.kept.count > 1 and string.format(", and %d more", told.kept.count - 1) or ""
    wrong[1] = string.format("the sound from before plays for %s%s", paw.util.tilde(told.kept.why), others)
  end
  wrong[#wrong + 1] = sampler.trouble(sampler.known(device) or {})
  said = said .. (told.waits and ": read again, and plays when a held note ends" or ": read again")
  if #wrong == 0 then return paw.notify(said) end
  paw.notify(said .. "; " .. table.concat(wrong, "; "), "warn")
end

--- How often paw asks a sampler whether its look ended, in milliseconds.
local ASK_EVERY = 100
local looking, asker = {}, nil

local function ask()
  for device in pairs(looking) do
    local told = sampler.refreshed(device)
    if not (told and told.looks) then looking[device] = nil end
    if told and not told.looks then tell_refreshed(device, told) end
  end
  if next(looking) then return end
  paw.cancel(asker)
  asker = nil
end

--- Read the instrument of a sampler again, apart from the keys and the
--- sound, when its files changed on the disk, and say so. Not an edit: the
--- project names the same file.
local function refresh(device)
  if not sampler.refresh(device) then return end
  looking[device] = true
  asker = asker or paw.every(ASK_EVERY, ask)
end

--- Each sampler of the project with a status.
local function with_status(status)
  local out = {}
  for _, part in ipairs(api.part_list()) do
    for _, id in ipairs(api.part_get(part, "devices")) do
      local d = api.device_get(id)
      if d.kind == sampler.KIND and d.status == status then out[#out + 1] = id end
    end
  end
  return out
end

local function refresh_all()
  for _, device in ipairs(with_status("running")) do
    refresh(device)
  end
end

--- The last file that a sampler was given before its plugin ran: `{ device,
--- path, group }`, with the undo group of the command.
local given

--- Tell `sampler.loaded` when the plugin is ready, in the undo step of this
--- command.
local function tell_when_ready(device, path)
  if given then api.undo_group_close(given.group) end
  local ok, group = pcall(api.undo_group_open)
  given = ok and { device = device, path = path, group = group } or nil
end

--- The plugin of `device` is ready. An undo or another edit since the command
--- closed the group: then nothing is told, and the redo stays.
local function tell_given(device)
  if not given or given.device ~= device then return end
  local now = given
  given = nil
  if api.undo_group_join(now.group) then paw.emit(sampler.loaded, { device = device, path = now.path }) end
  api.undo_group_close(now.group)
end

--- Name the instrument file in the saved state of a sampler that has no
--- plugin yet, because it still loads or did not load, and start it again.
--- The state is part of the project: the plugin takes it when it loads, and
--- the edit is part of the step of the command.
local function name_instrument(device, path)
  local saved = { version = 1, instrument = path, params = {} }
  local name = path:match("([^/]+)$"):gsub("%.[%w]+$", "")
  api.device_load(device, {
    name = name,
    state = paw.bytes.base64(paw.json.encode(saved)),
    params = api.device_get(device).params,
  })
  tell_when_ready(device, path)
  api.device_restart(device)
end

local function load(device, path)
  local status = api.device_get(device, "status")
  if status == "loading" or status == "failed" then
    name_instrument(device, path)
    local file = path:match("([^/]+)$")
    return paw.notify(
      status == "loading" and ("sampler: " .. file .. " loads when the sampler is ready")
        or ("sampler: the sampler starts again with " .. file)
    )
  end
  local d, err = sampler.load(device, path)
  if not d then return paw.notify("sampler: " .. tostring(err), "error") end
  loaded(d)
  return d
end

--- Why the sampler `device` did not load, or nil when it runs.
local function failure(device)
  local d = api.device_get(device)
  if d.status == "failed" then return tostring(d.why) end
end

--- Choose the instrument of a part's sampler from the library folders,
--- each heard as the selection rests on it: loaded as a trial and played
--- a short phrase through the part. Escape puts back what was there.
function sampler.pick(part_id, query)
  local device = sampler.device_of(part_id)
  if not device then return paw.notify("the part has no sampler", "warn") end
  local why = failure(device)
  if why then
    return paw.notify(
      "sampler: it did not load ("
        .. why
        .. "): `:device.restart` tries again, `:sampler.load <file>` loads another file",
      "error"
    )
  end
  local roots = sampler.roots()
  paw.pick({
    title = "Instruments",
    items = function() return sampler.instruments() end,
    query = query,
    format = function(i)
      return string.format("%-24s %-4s %s", i.name, i.format == "dspreset" and "DS" or "SFZ", i.folder)
    end,
    primary = function(i) return i.name end,
    empty = "no instruments in " .. table.concat(tildes(roots), ", ") .. " (the folders are paw.opt.sampler_libraries)",
    on_choose = function(i) load(device, i.path) end,
    audition_key = "sampler.instrument",
    -- Reading a library takes a moment: wait a little longer before trying one.
    audition_delay = function(_, ms) return ms * 2 end,
    audition = function(i)
      if api.device_get(device, "status") == "loading" then return i.name .. " · the sampler is not ready yet" end
      local d, err = paw.audition.try(function() return sampler.load(device, i.path) end)
      if not d then return i.name .. " · " .. tostring(err) end
      paw.audition.phrase(part_id, sampler.phrase(d), { length = 4, label = d.name })
      return {
        label = sampler.summary(d),
        keep = function()
          paw.emit(sampler.loaded, { device = device, path = i.path })
          loaded(d)
        end,
      }
    end,
    preview = function(i) return sampler.preview(device, i) end,
  })
end

-- A sampler part is a kind of part (`paw.part_kinds`): `:part.add
-- sampler`, `:part.new`, the window's menus that make a part, the
-- header's `S` and `K` come from here. Its clips open in the piano roll.
paw.kinds.define("part", "sampler", {
  title = "Sampler part",
  letter = "S",
  desc = "an SFZ or Decent Sampler instrument, played by paw's sampler",
  -- The device first, then the instrument: a file named after the kind
  -- (`part.add sampler ~/sfz/Violins.sfz`), or words to find one by, or
  -- chosen from the list (not with `ask = false`).
  create = function(part, args)
    if not sampler.device_of(part.id) then
      if not sampler.available() then
        error("paw's sampler plugin is not installed: build extensions/sampler/native (see its README)", 0)
      end
      part:add_device(sampler.KIND, nil, { index = 1 })
    end
    local device = sampler.device_of(part.id)
    local words = table.concat(args.words or {}, " ")
    local path = args.path or (words ~= "" and paw.util.expand_path(words))
    if path and exists(path) then
      load(device, path)
    elseif path and file_like(path) then
      paw.notify("sampler: no such file: " .. path, "error")
    elseif args.ask ~= false then
      sampler.pick(part.id, words ~= "" and words or nil)
    end
  end,
  describe = function(id)
    local device = sampler.device_of(id)
    return device and sampler.summary(sampler.known(device)) or nil
  end,
  is = function(id) return sampler.device_of(id) ~= nil end,
})

command("sampler.part", function(ctx)
  local text = table.concat(ctx.args, " ")
  local file = file_like(text) and text:match("([^/]+)%.%w+$")
  local args = { kind = "sampler", name = ctx.args.name or file or "Sampler" }
  for i, word in ipairs(ctx.args) do
    args[i] = word
  end
  paw.cmd("part.add", args)
end, {
  desc = "Add a sampler part, with an instrument: a file, words to find one by, or chosen from a list",
  complete = "files",
})

command("sampler.load", function(ctx)
  local device, part = cursor_device()
  if not device then return end
  local text = ctx.args[1] and (tostring(ctx.args[1]):gsub("^%s+", ""):gsub("%s+$", "")) or ""
  local path = paw.util.expand_path(text)
  if path ~= "" and exists(path) then return load(device, path) end
  if file_like(path) then return paw.notify("sampler: no such file: " .. path, "error") end
  sampler.pick(part, text ~= "" and text or nil)
end, {
  desc = "Choose the sampler's instrument: a file (`sampler.load ~/sfz/Violins.sfz`), or from a list where each is heard (`sampler.load violin`)",
  raw = true,
  complete = "files",
})

command("sampler.info", function()
  local device = cursor_device()
  if not device then return end
  local why = failure(device)
  if why then return paw.notify("sampler: it did not load: " .. why .. ": `:device.restart` tries again", "error") end
  refresh(device)
  local d = sampler.describe(device)
  if not d then return paw.notify("sampler: not running", "warn") end
  local lines = { sampler.summary(d) }
  if d.path and d.path ~= "" then lines[#lines + 1] = d.path end
  if d.error then lines[#lines + 1] = d.error end
  if d.silent then lines[#lines + 1] = "makes no sound: " .. d.silent end
  if type(d.range) == "table" and d.range[1] then
    lines[#lines + 1] = "plays " .. paw.music.name(d.range[1]) .. " to " .. paw.music.name(d.range[2])
  end
  for _, a in ipairs(d.articulations or {}) do
    lines[#lines + 1] =
      string.format("%s (%s)%s", a.name, a.m2, a.keyswitch and (", keyswitch " .. paw.music.name(a.keyswitch)) or "")
  end
  if d.name and d.name ~= "" then
    local own = sampler.controllers_text(d)
    lines[#lines + 1] = own and ("follows " .. own .. ", and " .. sampler.EVERY_CONTROLLER)
      or ("follows only " .. sampler.EVERY_CONTROLLER .. ": the file sets no controller of its own")
  end
  for _, w in ipairs(d.warnings or {}) do
    lines[#lines + 1] = "not played as written: " .. sampler.warning_text(w)
  end
  paw.notify(table.concat(lines, "\n"))
end, { desc = "What the sampler's instrument is: range, articulations, what it does not play" })

table.insert(paw.frontend.menus.part, { label = "Sampler instrument…", command = "sampler.load" })

paw.qf.source("sampler", function()
  local out = {}
  for _, part in ipairs(api.part_list()) do
    local device = sampler.device_of(part)
    local d = device and api.device_get(device, "status") == "running" and sampler.known(device)
    if d then
      local address = "paw://part/" .. part .. "/device/" .. device
      local name = api.part_get(part).name
      if d.silent then
        out[#out + 1] =
          { address = address, level = "error", text = name .. ": " .. d.name .. " makes no sound: " .. d.silent }
      end
      for _, w in ipairs(d.warnings or {}) do
        out[#out + 1] = { address = address, level = "warning", text = name .. ": " .. sampler.warning_text(w) }
      end
    end
  end
  return out
end)

local troubled = {}

--- One message for the samplers that came up with something missing, when
--- no plugin loads any more.
local function tell_troubled()
  local first, more = nil, 0
  for _, id in ipairs(troubled) do
    local there = pcall(api.device_get, id)
    local d = there and sampler.known(id)
    local trouble = d and sampler.trouble(d)
    if trouble and first then
      more = more + 1
    elseif trouble then
      first = part_name(id) .. ": " .. trouble
    end
  end
  troubled = {}
  if not first then return end
  local others = more > 0 and string.format("; %d more of the samplers lack%s something", more, more == 1 and "s" or "")
  paw.notify(first .. (others or ""), "warn")
end

--- Look at a sampler that came up.
local function came_up(id)
  paw.qf.changed("sampler")
  local described = sampler.describe(id)
  if described and sampler.trouble(described) then troubled[#troubled + 1] = id end
end

paw.on("device.ready", function(e)
  local ok, d = pcall(api.device_get, e.id)
  if ok and d.kind == sampler.KIND then
    came_up(e.id)
    tell_given(e.id)
  end
  if (e.left or 0) == 0 then tell_troubled() end
end)

paw.on("device.stopped", function(e)
  if (e.left or 0) == 0 then tell_troubled() end
end)

paw.on("project.loaded", function()
  troubled, given = {}, nil
  for _, id in ipairs(with_status("running")) do
    came_up(id)
  end
  if #with_status("loading") == 0 then tell_troubled() end
end)

paw.on("ui.focus", function(e)
  if e.focused then refresh_all() end
end)
paw.on("transport.play", refresh_all)
