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
  if d.silent then
    return paw.notify(string.format("sampler: %s makes no sound: %s (:copen shows where)", d.name, d.silent), "error")
  end
  paw.notify("sampler: " .. sampler.summary(d))
  local warning = warned(d)
  if warning then paw.notify(warning, "warn") end
end

--- Name another file in the saved state of a sampler that did not load,
--- and start it again: it has no plugin to load the file into.
local function load_failed(device, path)
  local ok, text = pcall(function() return paw.bytes.unbase64(api.device_state(device)) end)
  local state = ok and paw.json.decode(text) or {}
  local saved = { version = 1, instrument = path, params = type(state) == "table" and state.params or {} }
  local name = path:match("([^/]+)$"):gsub("%.[%w]+$", "")
  api.device_load(device, { name = name, state = paw.bytes.base64(paw.json.encode(saved)) })
  api.device_restart(device)
  paw.notify("sampler: " .. name .. " loads in the background")
end

--- The instrument file that each sampler which still loads takes when it is
--- ready: `{ path, step }`, `step` the undo step of the action that asked.
local waiting = {}

local function load(device, path)
  local status = api.device_get(device, "status")
  if status == "failed" then return load_failed(device, path) end
  if status == "loading" then
    local asked = { path = path }
    waiting[device] = asked
    paw.defer(function() asked.step = api.undo_current() end, 0)
    return paw.notify("sampler: " .. path:match("([^/]+)$") .. " loads when the sampler is ready")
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
      return { label = sampler.summary(d), keep = function() loaded(d) end }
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
    local words = args.words or {}
    local path = args.path or (#words == 1 and paw.util.expand_path(words[1]))
    if path and exists(path) then
      load(device, path)
    elseif path and file_like(path) then
      paw.notify("sampler: no such file: " .. path, "error")
    elseif args.ask ~= false then
      sampler.pick(part.id, #words > 0 and table.concat(words, " ") or nil)
    end
  end,
  describe = function(id)
    local device = sampler.device_of(id)
    return device and sampler.summary(sampler.known(device)) or nil
  end,
  is = function(id) return sampler.device_of(id) ~= nil end,
})

command("sampler.part", function(ctx)
  local args = { kind = "sampler", name = ctx.args.name or "Sampler" }
  for i, word in ipairs(ctx.args) do
    args[i] = word
  end
  paw.cmd("part.add", args)
end, { desc = "Add a sampler part, with an instrument: a file, words to find one by, or chosen from a list" })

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
    lines[#lines + 1] = "not played: " .. sampler.warning_text(w)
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

--- Give a sampler that has loaded, or failed to, the file that waits for
--- it, as a part of the step that asked when nothing else came after it.
local function load_waiting(id)
  local asked = waiting[id]
  if not asked then return false end
  waiting[id] = nil
  if asked.step and asked.step == api.undo_current() then api.undo_join(asked.step) end
  load(id, asked.path)
  return true
end

paw.on("device.stopped", function(e)
  if e and waiting[e.id] then load_waiting(e.id) end
end)

paw.on("device.ready", function(e)
  local id = e and e.id
  local ok, d = pcall(api.device_get, id)
  if not ok or d.kind ~= sampler.KIND then return end
  paw.qf.changed("sampler")
  if load_waiting(id) then return end
  local described = sampler.describe(id)
  if described and described.silent then
    paw.notify(
      string.format(
        "%s: %s makes no sound: %s (:copen shows where)",
        api.part_get(d.part).name,
        described.name,
        described.silent
      ),
      "warn"
    )
  end
end)
