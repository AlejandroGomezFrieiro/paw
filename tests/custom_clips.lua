-- Clips of a kind that an extension defines: the core keeps their data,
-- sound and signals, and needs the kind to be defined before it adds one.
local T = ...
local test, eq, fails, fresh = T.test, T.eq, T.fails, T.fresh
local paw = require("paw")
local api = paw.api

--- Take away the kind `film` that a test defined: a new project keeps the
--- kinds, and a test that counts them must find only its own.
local function forget_film() api.kinds_put("clip", "film", nil) end

--- Give the kernel a clip kind `film` of the extension `film`, as
--- `paw.kinds.define` does, without the Lua side of a kind.
local function kernel_film() api.kinds_put("clip", "film", { title = "Film clip", gives = "midi" }, "film") end

--- The clip kinds that the kernel keeps, with their owners.
local function clip_kinds()
  local out = {}
  for _, kind in ipairs(api.kinds_list("clip")) do
    out[#out + 1] = kind.name .. "=" .. kind.owner
  end
  return table.concat(out, " ")
end

test("a custom clip is added, set in one step, and undone", function()
  fresh()
  local t = paw.add_part({ name = "Film" })
  fails(
    function() api.clip_add(t.id, { kind = "film", data = { json = {} }, length = 4 }) end,
    "no clip kind `film` is defined",
    "an unknown kind"
  )
  fails(
    function() paw.kinds.define("clip", "midi", { serialize = tostring, deserialize = tostring }) end,
    "`midi` is a built%-in clip kind",
    "a built-in kind"
  )
  kernel_film()
  T.after(forget_film)
  eq(
    clip_kinds(),
    "audio=paw.clips curve=paw.clips film=film midi=paw.clips nest=paw.clips",
    "the kinds that are defined, the built-in ones of the core"
  )

  local data = { scenes = { 1, 2.5, { title = "Intro", dark = true } }, cut = "x" }
  local id = api.clip_add(t.id, { kind = "film", data = { json = data }, length = 4 })
  eq(api.clip_get(id).kind, "film", "the clip has the kind")
  eq(paw.json.encode(api.clip_custom(id).data.json), paw.json.encode(data), "its data comes back as the table")

  api.undo_checkpoint()
  api.clip_set_custom(id, {
    data = { json = { 3 } },
    sound = { kind = "midi", notes = { { start = 0, length = 1, pitch = 60 } } },
    signals = { { at = 1, to = { kind = "osc", port = "qlc", address = "/go", args = { 1 } } } },
    media = { { role = "source", path = "/a.mp4" } },
    offset = 2,
  })
  api.undo_checkpoint()
  local c = api.clip_custom(id)
  eq(
    c.data.json[1] .. " " .. c.offset .. " " .. #c.signals .. " " .. #c.media .. " " .. #c.sound.notes,
    "3 2 1 1 1",
    "all replaced"
  )
  paw.undo()
  c = api.clip_custom(id)
  eq(c.data.json.cut .. " " .. #(c.signals or {}) .. " " .. #(c.media or {}), "x 0 0", "one undo restores them all")
  fails(function() api.clip_custom(api.clip_add(t.id, { length = 1 })) end, "not a custom one", "a MIDI clip")
end)

-- A kind of film clips: its data names a file and its scenes; it sounds as
-- one note per scene. It saves its data as it is; version 1 had no scenes.
local function film(version)
  return {
    version = version,
    serialize = function(data) return data end,
    deserialize = function(stored, from)
      if from < 2 and (version or 1) >= 2 then return { file = stored.file, scenes = 2 } end
      return stored
    end,
    create = function(args) return { file = args[1], scenes = 1 } end,
    check = function(data)
      if type(data.file) ~= "string" then return "a film names its file" end
    end,
    compile = function(data)
      local notes = {}
      for i = 1, data.scenes do
        notes[i] = { start = i - 1, length = 1, pitch = 60 }
      end
      return { sound = { kind = "midi", notes = notes }, length = data.scenes }
    end,
    describe = function(clip) return clip:data().file end,
  }
end

test("clip_kinds: a kind's clip is made, set as one undo step and described; a slow kind is stopped", function()
  fresh()
  T.after(function() paw.kinds.remove("clip", "film") end)
  paw.kinds.define("clip", "film", film())
  local t = paw.add_part({ name = "Film" })
  local clip = paw.clip_kinds.add(t, "film", { "intro.mp4" })
  api.undo_checkpoint()
  eq(clip:data().file .. " " .. clip.length, "intro.mp4 1", "made by create, as long as it compiled")
  eq(paw.clip_kinds.describe(clip), "Film clip · intro.mp4", "described")

  clip:set_data({ file = "intro.mp4", scenes = 3 })
  api.undo_checkpoint()
  eq(#api.clip_custom(clip.id).sound.notes, 3, "set compiles its sound again")
  paw.undo()
  eq(clip:data().scenes .. " " .. #api.clip_custom(clip.id).sound.notes, "1 1", "one undo puts data and sound back")
  fails(
    function() clip:set_data({ scenes = 2 }) end,
    "kind `film`: a film names its file",
    "its check refuses bad data"
  )
  fails(
    function() clip:set_data({ file = "x", scenes = 1, frames = { 1, 2, print } }) end,
    "^kind `film`: .-%.frames%[3%]: a function is not data",
    "data that is not plain"
  )

  local slow = film()
  slow.compile = function()
    while true do
    end
  end
  paw.kinds.define("clip", "film", slow)
  fails(
    function() clip:set_data({ file = "x", scenes = 1 }) end,
    "ran for more than 0.05 s",
    "a compile that does not return"
  )
end)

test(
  "clip_kinds: older data is migrated when the kind is defined and when the project opens; newer data is refused",
  function()
    fresh()
    T.after(function() paw.kinds.remove("clip", "film") end)
    paw.kinds.define("clip", "film", film())
    local clip = paw.clip_kinds.add(paw.add_part({ name = "Film" }), "film", { "a.mp4" })
    api.undo_checkpoint()
    local path = T.scratch .. "/film.paw"
    api.project_save(path)
    paw.kinds.define("clip", "film", film(2))
    local c = api.clip_custom(clip.id)
    eq(
      (c.version or 1) .. " " .. clip:data().scenes .. " " .. #c.sound.notes,
      "2 2 2",
      "migrated and compiled at define"
    )

    api.project_load(path)
    paw.flush()
    clip = paw.clip(api.clip_list(api.part_list()[1])[1].id)
    eq((api.clip_custom(clip.id).version or 1) .. " " .. clip:data().scenes, "2 2", "migrated when it opens")
    eq(api.undo_pending(), false, "opening is not an undo step")

    paw.kinds.define("clip", "film", film(1))
    local data, why = clip:data()
    eq(data, nil, "a newer clip's data is not read")
    eq(why, "this clip was made by a newer film extension (data 2, this one knows 1)", "and why")
    fails(function() clip:set_data({ file = "b.mp4", scenes = 1 }) end, "data 2, this one knows 1", "nor changed")
  end
)

test("clip_kinds: unloading the extension removes its kind; its clips keep their data and say which kind", function()
  fresh()
  local root = T.scratch .. "/ext-lyrics"
  os.execute("mkdir -p '" .. root .. "'")
  local f = assert(io.open(root .. "/init.lua", "w"))
  f:write(
    'paw.kinds.define("clip", "lyrics", { serialize = function(d) return d end, deserialize = function(s) return s end,'
      .. ' create = function() return { words = "la" } end })'
  )
  f:close()
  eq(paw.ext.load(root).ok, true, "the extension loads")
  local clip = paw.clip_kinds.add(paw.add_part({ name = "Words" }), "lyrics", { length = 4 })
  api.undo_checkpoint()
  paw.ext.unload("ext-lyrics")
  eq(
    table.concat(paw.clip_kinds.list(), " ") .. "|" .. clip_kinds(),
    "|audio=paw.clips curve=paw.clips midi=paw.clips nest=paw.clips",
    "the kind is gone"
  )
  eq(paw.clip_kinds.describe(clip), "lyrics (no extension here defines it)", "described without it")
  eq(clip:data().words, "la", "its data stays")
  fails(function() clip:set_data({ words = "da" }) end, "load the extension that defines `lyrics`", "not changed")
  local _, right = paw.clip_kinds.split(clip, 1)
  eq(right.offset .. " " .. right.data.json.words, "1 la", "split without the kind: the same data, from the cut")
end)

test("a custom clip's data is plain data, never binary", function()
  fresh()
  local t = paw.add_part({ name = "Film" })
  kernel_film()
  T.after(forget_film)
  local id = api.clip_add(t.id, { kind = "film", data = { json = { n = 1 } }, length = 4 })
  local function set(json) api.clip_set_custom(id, { data = { json = json } }) end
  fails(function() set({ frames = { 1, 2, print } }) end, "^.-%.frames%[3%]: a function is not data", "a function")
  fails(
    function() set({ blob = "\255\0" }) end,
    "%.blob: a string that is not UTF%-8 is not data: binary data goes in a media file",
    "binary"
  )
  fails(function() set({ big = string.rep("x", 1100000) }) end, "over the limit of 1 MB", "too big")
  eq(api.clip_custom(id).data.json.n, 1, "a refused set changes nothing")
end)

test("the arrange view draws a built-in clip and a clip of an extension by one path, the look of its kind", function()
  T.start()
  paw.kinds.define("clip", "cue", {
    serialize = function(d) return d end,
    deserialize = function(s) return s end,
    create = function() return { words = "go" } end,
    look = function(clip, ctx)
      return { label = ctx.label .. " · cue", marks = { { at = 2, text = "*" .. clip:data().words } } }
    end,
  })
  T.after(function() paw.kinds.remove("clip", "cue") end)
  local part = paw.add_part({ name = "Mix" })
  part:add_clip({ start = 0, length = 4, name = "riff", notes = { { pitch = 60, start = 0, length = 1 } } })
  paw.clip_kinds.add(part, "cue", { name = "intro", start = 8, length = 8 })
  local seen, look = {}, paw.clip_kinds.look
  paw.clip_kinds.look = function(ctx)
    seen[#seen + 1] = ctx.clip.kind
    return look(ctx)
  end
  T.after(function() paw.clip_kinds.look = look end)
  local screen = T.screen()
  table.sort(seen)
  eq(table.concat(seen, " "), "cue midi", "each clip asks the look of its kind, through paw.clip_kinds.look")
  eq(screen:find("intro · cue", 1, true) ~= nil, true, "the label of the kind's look")
  eq(screen:find("*go", 1, true) ~= nil, true, "and its mark inside the clip")
  eq(paw.clip_kinds.spec("midi").look ~= nil, true, "the built-in kind has its look in the same registry")
end)

test("a clip whose kind no extension here defines draws as unknown, with its kind's name", function()
  T.start()
  local part = paw.add_part({ name = "Film" })
  kernel_film()
  T.after(forget_film)
  api.clip_add(part.id, { kind = "film", name = "intro", data = { json = {} }, length = 8 })
  eq(T.screen():find("?film intro", 1, true) ~= nil, true, "`?` and the kind before the clip's name")
end)
