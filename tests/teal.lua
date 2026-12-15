--- Languages that compile to Lua (paw/lang.tl), Teal first: the checker, and
--- files in such languages that load as extensions and modules, compiled once
--- and then taken from the cache. tools/tlcheck.sh checks the types of every
--- Teal file of the source tree.
--- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq

local function write(path, text)
  os.execute("mkdir -p '" .. path:match("^(.*)/") .. "'")
  local f = assert(io.open(path, "w"))
  f:write(text)
  f:close()
end

test("teal: the checker finds a type error", function()
  local file = T.scratch .. "/teal/wrong.tl"
  write(file, "local n: integer = paw.music.name(60)\nreturn n\n")
  local found = paw.lang.check({ file })
  eq(#found, 1, "one error")
  eq({ found[1].file, found[1].line, found[1].kind }, { file, 1, "error" }, "in its file, on its line")
end)

test("teal: a long check goes in batches, one tool process each, with the problems of one process", function()
  local dir = T.scratch .. "/teal/batch"
  local files = {}
  write(dir .. "/lua/tb_base.tl", "local record Base\n  n: integer\nend\nreturn Base\n")
  for i = 1, 5 do
    local file = string.format("%s/tb_user%d.tl", dir, i)
    local body = 'local type Base = require("tb_base")\nlocal b: Base = { n = 1 }\n'
    if i % 2 == 1 then
      body = body .. "local s: string = b.n\nreturn s\n"
    else
      body = body .. "return b\n"
    end
    write(file, body)
    files[#files + 1] = file
  end
  local include = { dir .. "/lua" }
  local function run(batch)
    local before = paw.lang.stats.processes
    local found = paw.lang.check(files, { include = include, batch = batch })
    return found, paw.lang.stats.processes - before
  end
  local whole, whole_processes = run(100)
  local split, split_processes = run(2)
  eq(whole_processes, 1, "one process for the whole list")
  eq(split_processes, 3, "five files in batches of two make three processes")
  eq(#whole, 3, "the three files that have an error")
  eq(split, whole, "the same problems, in the same order")
end)

test("teal: the Lua state of paw never holds the Teal compiler", function()
  local file = T.scratch .. "/teal/refused.tl"
  write(file, "local n: integer = 1\nreturn n\n")
  eq(#paw.lang.check({ file }), 0, "a check")
  eq(type(paw.lang.compilers:get("tl").compile("return 1", file)), "string", "a compile")
  eq(package.loaded.tl, nil, "the compiler is not loaded")
  T.fails(function() require("tl") end, "the Teal compiler runs in its tool process", "require refuses it")
end)

test("teal: a format that an extension in Teal registers is checked", function()
  local file = T.scratch .. "/teal/format.tl"
  write(
    file,
    'paw.formats.register({ name = "notes", extensions = { "txt" },\n'
      .. "  imprt = function(path: string): string return path end })\n"
  )
  local found = paw.lang.check({ file })
  eq(#found, 1, "one error")
  eq(found[1].msg, "unknown field imprt", "the misspelled side")
end)

test(
  "teal: an event of the kernel is a descriptor: its handler gets the payload's record, and a wrong one is caught",
  function()
    local file = T.scratch .. "/teal/events.tl"
    write(
      file,
      'local kernel = require("paw.events.kernel")\n'
        .. "paw.on(kernel.project_saved, function(p: kernel.Saved) print(p.path) end)\n"
        .. "paw.on(kernel.project_saved, function(p: kernel.PartId) print(p.id) end)\n"
    )
    local found = paw.lang.check({ file })
    eq(#found, 1, "one error")
    eq(found[1].line, 3, "the handler that takes another payload")
    -- Lua gives the descriptor or the name; the payload is the kernel's.
    local path
    local id = paw.on(require("paw.events.kernel").project_saved, function(p) path = p.path end)
    paw.project.save(T.scratch .. "/teal/saved.json")
    paw.flush()
    paw.off(id)
    eq(path and path:match("saved") ~= nil, true, "the payload of project.saved")
  end
)

test("teal: a user's extension in Teal compiles once in one tool process, then comes from the cache", function()
  local file = T.scratch .. "/teal/user/scale.tl"
  write(file, T.read_file("config/extensions/scale.tl") .. "-- the user's copy\n")
  local processes = paw.lang.stats.processes
  local entry = paw.ext.load(file)
  T.after(function() paw.ext.unload("scale") end)
  eq(entry.ok, true, "it loads: " .. tostring(entry.error))
  eq(paw.ext.provides("scale")[1].items[1], ":scale.notes", "the extension owns its command")
  eq(paw.lang.stats.processes, processes + 1, "the first load starts one tool process")
  local compiled, cached = paw.lang.stats.compiled, paw.lang.stats.cached
  paw.ext.unload("scale")
  paw.ext.load(file)
  eq(paw.lang.stats.processes, processes + 1, "the second load starts none")
  eq(paw.lang.stats.compiled, compiled, "not compiled again")
  eq(paw.lang.stats.cached, cached + 1, "taken from the cache")
end)

--- A file whose `is` names the function type `Fn`, which `head` declares.
local function is_function(head)
  return head
    .. '\nlocal function call(x: Fn | string): string\n  if x is Fn then\n    x()\n    return "called"\n  end\n'
    .. "  return x\nend\nreturn call(function() end)\n"
end

test(
  "teal: a load compiles `is` a function type to a test for a function, with the types only for a type of another module",
  function()
    local compile = paw.lang.compilers:get("tl").compile
    for _, row in ipairs({
      { "a type of the file", "local type Fn = function()", 0 },
      {
        "a type of another module",
        'local type contracts = require("paw.contracts")\nlocal type Fn = contracts.KeyFn',
        1,
      },
    }) do
      local typed = paw.lang.stats.typed
      local code = assert(compile(is_function(row[2]), T.scratch .. "/teal/is.tl"))
      eq(assert(loadstring(code))(), "called", row[1] .. ": the function is called")
      eq(paw.lang.stats.typed - typed, row[3], row[1] .. ": compiles with the types")
    end
  end
)

test("teal: the Lua heap returns within 10 MB after a load and a check that make the type environment", function()
  local function heap()
    collectgarbage("collect")
    collectgarbage("collect")
    return collectgarbage("count")
  end
  local file = T.scratch .. "/teal/heap.tl"
  local source = is_function('local type contracts = require("paw.contracts")\nlocal type Fn = contracts.KeyFn')
  write(file, source)
  local before = heap()
  local typed = paw.lang.stats.typed
  assert(paw.lang.compilers:get("tl").compile(source, file))
  eq(paw.lang.stats.typed, typed + 1, "the load made the type environment")
  eq(#paw.lang.check({ file }, { loader = true }), 0, "the check made it again, with no error")
  local grown = heap() - before
  eq(grown < 10 * 1024, true, "the heap grew " .. math.floor(grown) .. " KB")
end)

-- The guide's test (tests/guides_howto.lua) runs `table.unpack`, `&`, `|`,
-- `>>`, `//` and utf8.len; this one the edges of the library.
test("teal: the Lua 5.3 library that Teal's code calls works on LuaJIT (compat-5.3)", function()
  local file = T.scratch .. "/teal/compat.tl"
  write(
    file,
    "local function kind(x: number | string): string\n"
      .. '  if x is integer then return "integer" elseif x is number then return "float" end\n'
      .. '  return "string"\nend\n'
      .. 'return { kind(3), kind(0.5), kind(2^53), kind(2^60), kind("x"), math.tointeger(4.0), math.tointeger(4.5) == nil,\n'
      .. "  1 << 31, ~0, -7 // 2, utf8.char(72, 0x20AC) }\n"
  )
  eq(
    paw.inspect(assert(paw.lang.loadfile(file))()),
    paw.inspect({
      "integer",
      "float",
      "integer",
      "float",
      "string",
      4,
      true,
      2147483648,
      4294967295,
      -4,
      "H\226\130\172",
    })
  )
end)

-- compat-5.3 puts a Lua ipairs in front of LuaJIT's (it follows __index), which
-- keeps short loops out of the compiled traces. paw gives the built-in back.
test("teal: ipairs is LuaJIT's own after compat-5.3 loads, so it does not follow __index", function()
  local proxy = setmetatable({}, {
    __index = function(_, i) return i <= 3 and i or nil end,
  })
  local seen = 0
  for _ in ipairs(proxy) do
    seen = seen + 1
  end
  eq(seen, 0, "a proxy table with no array part of its own has no items for ipairs")
  local sum = 0
  for _, v in ipairs({ 4, 5, 6 }) do
    sum = sum + v
  end
  eq(sum, 15, "a plain list is walked as before")
end)

test("teal: :checkhealth teal gives the type error of a file that loads", function()
  local file = T.scratch .. "/teal/typo.tl"
  write(file, 'local n: integer = "one"\nreturn 1\n')
  local chunk = paw.lang.loadfile(file)
  eq(chunk and chunk(), 1, "it loads and runs")
  local said
  for _, item in ipairs(paw.health.run("teal").items) do
    if item.text:find(file, 1, true) then said = item.level .. " " .. table.concat(item.advice or {}, "\n") end
  end
  eq((said or ""):match("^warn 1:"), "warn 1:", ":checkhealth teal shows the error and its line")
end)

test("teal: an error in a Teal file names the file and its line", function()
  local file = T.scratch .. "/teal/broken.tl"
  write(file, "local x = 1\nlocal function (\n")
  local chunk, err = paw.lang.loadfile(file)
  eq(chunk, nil, "no chunk")
  eq(err:find(file .. ": 2:", 1, true) ~= nil, true, "the file and the line: " .. tostring(err))
end)

test("teal: any language with a compiler joins the registry; require finds its modules", function()
  local dir = T.scratch .. "/teal/lib"
  -- A language whose compiler is a command: here `cat`, as its files are Lua.
  paw.lang.add("lul", { name = "lul", command = "cat %s" })
  T.after(function() paw.lang.compilers:remove("lul") end)
  write(dir .. "/tealtest/twice.lul", "return { twice = function(n) return 2 * n end }\n")
  write(
    dir .. "/tealtest/half.tl",
    "local record M\n  half: function(n: number): number\nend\nfunction M.half(n: number): number return n / 2 end\nreturn M\n"
  )
  local saved = package.path
  package.path = dir .. "/?.lua;" .. package.path
  T.after(function()
    package.path = saved
    package.loaded["tealtest.twice"], package.loaded["tealtest.half"] = nil, nil
  end)
  eq(require("tealtest.twice").twice(21), 42, "a module in the added language")
  eq(require("tealtest.half").half(42), 21, "a module in Teal")
end)

test("teal: the dev runtime compiler reports each file with an error, and makes Lua when there is none", function()
  local compile = assert(loadfile("tools/dev-runtime.lua"))("module").compile
  local root = T.scratch .. "/devruntime"
  os.execute(
    "mkdir -p '"
      .. root
      .. "/paw' && cp -a runtime/lua/tl.lua runtime/lua/compat53 '"
      .. root
      .. "/'"
      .. " && cp runtime/lua/paw/util.tl '"
      .. root
      .. "/paw/'"
  )
  write(root .. "/first.tl", 'local a: integer = "x"\nreturn a\n')
  write(root .. "/second.tl", "local b: string = 2\nreturn b\n")
  local compiled, errors = compile(root, "runtime/types")
  eq(next(compiled), nil, "no Lua while a file has an error")
  eq(#errors, 2, "one error in each file")
  eq(errors[1]:find("runtime/lua/first.tl:1:", 1, true), 1, "the first file, with its line")
  eq(errors[2]:find("runtime/lua/second.tl:1:", 1, true), 1, "the second file, with its line")
  os.remove(root .. "/first.tl")
  os.remove(root .. "/second.tl")
  compiled, errors = compile(root, "runtime/types")
  eq(#errors, 0, "no errors")
  eq(compiled["paw/util.tl"]:find("local record", 1, true), nil, "the types are gone from the Lua of a module")
end)

test("teal: the shadow of the global paw is not counted in a module of the runtime", function()
  local text = "local paw = (_G as {string:any}).paw\nreturn paw\n"
  local inside = T.scratch .. "/teal/shadow/runtime/lua/paw/inside.tl"
  local outside = T.scratch .. "/teal/shadow/other/outside.tl"
  write(inside, text)
  write(outside, text)
  eq(#paw.lang.check({ inside }), 0, "a module of the runtime, by an absolute path")
  local found = paw.lang.check({ outside })
  eq(#found, 1, "another file still has the warning")
  eq(found[1].kind, "warning", "a warning")
end)
