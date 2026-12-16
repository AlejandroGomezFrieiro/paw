-- Hooks: edits before and after they become undo steps, undo and redo,
-- saving, keys before the keymap, the selection and the views on screen,
-- and the table of every event in docs/reference/events.md. Loaded by
-- tests/suite.lua with its helpers.
local T = ...
local test, eq, fails = T.test, T.eq, T.fails
local api = paw.api

-- Listen for `name` for the rest of the test; returns what was heard.
local function hear(name, fn)
  local heard = {}
  local id = paw.on(name, function(e, n)
    heard[#heard + 1] = e
    if fn then return fn(e, n) end
  end)
  T.after(function() paw.off(id) end)
  return heard
end

-- The end of a turn, as between two key presses.
local function turn() T.settle() end

local function names(changes)
  local out = {}
  for _, c in ipairs(changes) do
    out[#out + 1] = c.name
  end
  table.sort(out)
  return table.concat(out, " ")
end

test("edit.before and edit.after hear what a turn changed, once, as one undo step", function()
  T.fresh()
  turn()
  local before = hear("edit.before")
  local after = hear("edit.after")
  local t = paw.add_part({ name = "Heard" })
  t.volume = -6
  turn()
  eq(#before, 1, "edit.before once")
  eq(
    names(before[1].changes):find("part.added", 1, true) ~= nil,
    true,
    "with what changed: " .. names(before[1].changes)
  )
  eq(#after, 1, "edit.after once")
  eq(after[1].state, api.undo_current(), "with the undo state the edit made")
  turn()
  eq(#before, 1, "a turn that changes nothing is no edit")
  paw.undo()
  turn()
  eq(#before, 1, "nor is undoing")
  eq(paw.part("Heard"), nil, "the edit was one step")
end)

--- Part Many with 500 clips of one note off the grid, made in a turn of
--- their own.
local function many_clips()
  T.fresh()
  local t = paw.add_part({ name = "Many" })
  for c = 0, 499 do
    t:add_clip({ start = c, length = 1, notes = { { 60, 0.1, 0.5 } } })
  end
  turn()
  return t
end

test("an edit of many clips comes to a handler of changes as one list, with a row for each clip", function()
  many_clips()
  local lists = hear("changes")
  paw.commands.exec("%quantize 1/16")
  paw.flush()
  eq(#lists, 1, "one change list")
  local clips = 0
  for _, name in ipairs(lists[1].name) do
    if name == "clip.changed" then clips = clips + 1 end
  end
  eq(clips, 500, "a row for each clip that changed")
end)

-- The payload of a clip, lane or device event is made from the columns
-- (`paw.changes.payload` with no `payload[i]`); the other events come with
-- theirs. With no handler of clip.changed, its family or `*`, none is made.
test("paw makes no payload of a clip event that no handler hears by name", function()
  many_clips()
  local changes = require("paw.changes")
  local made = 0
  local payload = changes.payload
  changes.payload = function(list, i)
    if list.payload[i] == nil then made = made + 1 end
    return payload(list, i)
  end
  T.after(function() changes.payload = payload end)
  paw.commands.exec("%quantize 1/16")
  paw.flush()
  eq(made, 0, "no payload made for the 500 clip events")
end)

test("a handler of a change event by name gets its id and its part, the master's too", function()
  T.fresh()
  local t = paw.add_part({ name = "One" })
  local clip = t:add_clip({ start = 0, length = 1 })
  local d = paw.master:add_device("gain")
  turn()
  local clips, devices = hear("clip.changed"), hear("device.removed")
  clip.start = 1
  api.device_remove(d.id)
  turn()
  eq(
    { clips[1].id, clips[1].part, devices[1].id, devices[1].part },
    { clip.id, t.id, d.id, paw.master.id },
    "the clip of part One, and the device of the master"
  )
end)

test("the change list has the columns of kernel.Changes", function()
  local record = T.read_file("runtime/lua/paw/events/kernel.tl"):match("\n   record Changes\n(.-)\n   end")
  local fields = {}
  for name in record:gmatch("\n?%s+([%w_]+):") do
    fields[#fields + 1] = name
  end
  table.sort(fields)
  T.fresh()
  local lists = hear("changes")
  paw.add_part({ name = "Columns" })
  turn()
  local columns = {}
  for name in pairs(lists[1]) do
    columns[#columns + 1] = name
  end
  table.sort(columns)
  eq(columns, fields, "the columns that events_take gives")
end)

test("a connection that subscribes to edit.after gets its changes", function()
  T.fresh()
  turn()
  local pushed = {}
  local push = api.rpc_push
  api.rpc_push = function(client, name, payload)
    if name == "edit.after" then
      pushed[#pushed + 1] = { client = client, changes = rawget(payload, "changes"), state = rawget(payload, "state") }
    end
    return true
  end
  T.after(function()
    api.rpc_push = push
    paw.remote.methods.unsubscribe(99)
  end)
  paw.remote.methods.subscribe(99, "edit.after")
  paw.add_part({ name = "Pushed" })
  turn()
  eq(#pushed, 1, "one push")
  local said = names(pushed[1].changes or {})
  eq(said:find("part.added", 1, true) ~= nil, true, "with the changes as raw fields, as serde reads them: " .. said)
  eq(pushed[1].state, api.undo_current(), "and the undo state")
end)

-- What paw.groups, paw.scope and the kept windows of the screen keep their
-- reads by: they read the project again after an edit in the same turn.
test("paw.events.stamp changes with an edit at once and with each event, and not otherwise", function()
  T.fresh()
  turn()
  local stamp = paw.events.stamp
  local quiet = stamp()
  eq(stamp(), quiet, "no edit and no event")
  paw.add_part({ name = "Stamped" })
  local edited = stamp()
  eq(edited ~= quiet, true, "an edit, before its event at the end of the turn")
  paw.events.emit("test.stamp")
  eq(stamp() ~= edited, true, "an event")
end)

test("edit.before refuses an edit, and the project is as the turn found it", function()
  T.fresh()
  local keep = paw.add_part({ name = "Keep" })
  turn()
  local state = api.undo_current()
  hear("edit.before", function(e)
    for _, c in ipairs(e.changes) do
      if c.name == "part.removed" then return false, "parts stay" end
    end
  end)
  local after = hear("edit.after")
  keep:remove()
  turn()
  eq(paw.part("Keep") ~= nil, true, "the part is back")
  eq(api.undo_current(), state, "and no undo step was made")
  eq(#after, 0, "edit.after did not hear of it")
  local messages = paw.ui.messages()
  eq(messages[#messages].text, "not done: parts stay", "the reason is shown")
  paw.part("Keep").name = "Renamed"
  turn()
  eq(paw.part("Renamed") ~= nil, true, "other edits go on")
end)

test("an edit.before handler's own edits join the step", function()
  T.fresh()
  turn()
  hear("edit.before", function(e)
    for _, c in ipairs(e.changes) do
      if c.name == "part.added" then
        local t = paw.part(c.payload.id)
        if t and t.name == "raw" then t.name = "cooked" end
      end
    end
  end)
  paw.add_part({ name = "raw" })
  turn()
  eq(paw.part("cooked") ~= nil, true, "the handler's answer")
  paw.undo()
  eq(#paw.parts(), 0, "one undo takes both away")
end)

test("undo and redo are heard of, with the states and the step's label", function()
  T.fresh()
  turn()
  local undos, redos = hear("undo"), hear("redo")
  api.undo_label("my step")
  paw.add_part({ name = "U" })
  turn()
  local made = api.undo_current()
  paw.undo()
  eq(#undos, 1, "undo heard")
  eq(undos[1].from, made, "from the step")
  eq(undos[1].to, api.undo_current(), "to its parent")
  eq(undos[1].label, "my step", "with its label")
  paw.redo()
  eq(#redos, 1, "redo heard")
  eq(redos[1].to, made, "back to the step")
  api.undo_goto(undos[1].to)
  eq(#undos, 2, "going back in the tree is an undo")
  eq(undos[2].how, "goto", "and says how")
  paw.undo()
  paw.undo()
  eq(#undos, 2, "nothing to undo is not heard of")
end)

test("project.saving may refuse a save, and project.saved comes after one", function()
  T.fresh()
  local path = T.scratch .. "/hooks-save.json"
  local refuse = true
  local saving = hear("project.saving", function()
    if refuse then return false, "not yet" end
  end)
  local saved = hear("project.saved")
  fails(function() paw.project.save(path) end, "not saved: not yet", "a refused save")
  eq(io.open(path) == nil, true, "nothing written")
  refuse = false
  paw.project.save(path)
  paw.flush()
  eq(saving[#saving].path, path, "project.saving names the file")
  eq(#saved, 1, "project.saved after")
end)

test("key.pre sees each key first and may take it from the keymap", function()
  T.fresh()
  paw.add_part({ name = "A" })
  paw.add_part({ name = "B" })
  paw.flush()
  paw.cursor.set_part(paw.part("A"))
  local seen = hear("key.pre", function(e)
    if e.key == "j" then return false end
  end)
  paw._kernel.key("j")
  eq(paw.cursor.index(), 1, "a key taken does nothing")
  eq(seen[1].key, "j", "the key")
  eq(seen[1].view, "arrange", "the view")
  eq(seen[1].mode, "n", "the mode")
end)

test("view.opened and view.closed hear views come on and off the screen", function()
  T.fresh()
  turn()
  local opened, closed = hear("view.opened"), hear("view.closed")
  turn()
  paw.ui.toggle("mixer")
  turn()
  local found = false
  for _, e in ipairs(opened) do
    found = found or e.name == "mixer"
  end
  eq(found, true, "the mixer opened")
  paw.ui.toggle("mixer")
  turn()
  found = false
  for _, e in ipairs(closed) do
    found = found or e.name == "mixer"
  end
  eq(found, true, "and closed")
end)

test("ext.loaded and ext.unloaded are heard", function()
  local loaded, unloaded = hear("ext.loaded"), hear("ext.unloaded")
  local dir = T.scratch .. "/hooks-ext"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/heard.lua", "paw.command('heard.hi', function() end)")
  paw.ext.load(dir .. "/heard.lua")
  eq(loaded[#loaded].name, "heard", "loaded")
  eq(loaded[#loaded].ok, true, "and how it went")
  paw.ext.unload("heard")
  eq(unloaded[#unloaded].name, "heard", "unloaded")
end)

test("each listener of option.changed in the runtime names the options it hears", function()
  local files = io.popen("find runtime/lua/paw -name '*.tl' -o -name '*.lua'")
  for path in files:lines() do
    local text = T.read_file(path)
    if text:find("option%.changed") or text:find("options%.changed") or text:find("options%.watch") then
      require((path:match("^runtime/lua/(.-)%.[tl][lu]a?$"):gsub("/", ".")))
    end
  end
  files:close()
  local every = {}
  for key, handler in pairs(paw.events.hooks:entries()) do
    if (handler.pattern == "option.changed" or handler.pattern == "option.*") and not handler.names then
      every[#every + 1] = key .. " " .. tostring(debug.getinfo(handler.fn, "S").short_src)
    end
  end
  eq(every, {}, "the listeners of every option")
end)

test("a listener with names hears only the options it names", function()
  local heard = {}
  local function listen(label, names)
    local id = paw.on("option.changed", function(e) heard[#heard + 1] = label .. " " .. e.name end, { names = names })
    T.after(function() paw.off(id) end)
    return id
  end
  listen("every")
  listen("ascii", { "ascii" })
  listen("star", { "*ii" })
  listen("two stars", { "a*i*" })
  local later = listen("later", {})
  paw.events.hear(later, "hints")
  paw.opt.ascii = true
  paw.opt.hints = false
  eq(heard, { "every ascii", "ascii ascii", "star ascii", "every hints", "later hints" }, "who heard each change")
end)

test("a watch of the options hears each option that its function read", function()
  local changes = 0
  local watch = paw.option.watch({ "ascii" }, function() changes = changes + 1 end)
  T.after(function() paw.off(watch.handle) end)
  watch:run(function() return paw.opt.hints end)
  paw.opt.keybar = false
  eq(changes, 0, "an option that it did not read")
  paw.opt.hints = false
  paw.opt.ascii = true
  eq(changes, 2, "an option that it read, and one that it named")
end)

test("a frontend that read the state reads the project again after :set threads", function()
  local before = paw.frontend.revision
  paw.frontend.state(before)
  T.keys(":set threads=3<CR>")
  T.next_block()
  local again = paw.frontend.state(before)
  eq(again.project and again.project.threads, paw.api.engine_get().threads, "the threads in use, in the new state")
end)

test("every event the runtime and the kernel emit is in the table of events", function()
  local doc = T.read_file("docs/reference/events.md")
  local section = doc:match("\n## Every event\n(.*)$")
  assert(section, "docs/reference/events.md has a section of every event")
  local listed = {}
  for name in section:gmatch("`([%w_.*]+)`") do
    listed[name] = true
  end
  local missing = {}
  local function check(name)
    if not listed[name] and not listed[name:match("^[^.]+") .. ".*"] then missing[name] = true end
  end
  local function scan(dir, ext, patterns)
    local p = io.popen("find " .. dir .. " -name '*." .. ext .. "'")
    for path in p:lines() do
      local text = T.read_file(path)
      for _, pattern in ipairs(patterns) do
        for name in text:gmatch(pattern) do
          check(name)
        end
      end
    end
    p:close()
  end
  scan(
    "runtime/lua/paw",
    "lua",
    { 'paw%.emit%("([%w_]+%.[%w_.]+)"', 'events%.emit%("([%w_]+%.[%w_.]+)"', 'paw%.emit, "([%w_]+%.[%w_.]+)"' }
  )
  for _, dir in ipairs({ "crates/paw-core/src", "crates/paw-model/src" }) do
    scan(dir, "rs", {
      'emit%(%s*"([%w_]+%.[%w_.]+)"',
      'push%(%(%s*"([%w_]+%.[%w_.]+)"',
      '%(%s*"([%w_]+%.[%w_.]+)",%s*json!',
      '%(%s*"([%w_]+%.[%w_.]+)",%s*with_',
    })
  end
  -- The kinds of thing whose events are made by name: `clip.added`, `lane.removed`.
  for _, kind in ipairs({ "clip", "lane" }) do
    for _, what in ipairs({ "added", "changed", "removed" }) do
      check(kind .. "." .. what)
    end
  end
  local list = {}
  for name in pairs(missing) do
    list[#list + 1] = name
  end
  table.sort(list)
  eq(table.concat(list, " "), "", "events missing from the table")
end)
