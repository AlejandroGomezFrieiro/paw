-- Languages that compile to Lua (paw/lang.tl), Teal first: the types of
-- every Teal file of the source tree, and files in such languages that load
-- as extensions and modules, compiled once and then taken from the cache.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq

local function write(path, text)
  os.execute("mkdir -p '" .. path:match("^(.*)/") .. "'")
  local f = assert(io.open(path, "w"))
  f:write(text)
  f:close()
end

test("teal: every Teal file of the source tree passes a strict tl check", function()
  -- The check of tools/tlcheck.sh and of the flake: the same files and rules.
  local check = assert(loadfile("tools/tlcheck.lua"))("module")
  eq(#check.files() > 5, true, "the Teal files are found")
  eq(table.concat(check.problems(), "\n"), "", "type errors")
end)

test("teal: the checker finds a type error", function()
  local file = T.scratch .. "/teal/wrong.tl"
  write(file, "local n: integer = paw.music.name(60)\nreturn n\n")
  local found = paw.lang.check({ file })
  eq(#found, 1, "one error")
  eq(found[1].line, 1, "on its line")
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

test("teal: an extension in Teal compiles once, then comes from the cache", function()
  local entry = paw.ext.load("config/extensions/scale.tl")
  T.after(function() paw.ext.unload("scale") end)
  eq(entry.ok, true, "it loads: " .. tostring(entry.error))
  eq(paw.ext.provides("scale")[1].items[1], ":scale.notes", "the extension owns its command")
  local compiled, cached = paw.lang.stats.compiled, paw.lang.stats.cached
  paw.ext.unload("scale")
  paw.ext.load("config/extensions/scale.tl")
  eq(paw.lang.stats.compiled, compiled, "not compiled again")
  eq(paw.lang.stats.cached, cached + 1, "taken from the cache")
end)

test("teal: the loader compiles with the types: `is` a name of a function type tests for a function", function()
  local file = T.scratch .. "/teal/alias.tl"
  write(
    file,
    "local type Fn = function(): string\n"
      .. "local function call(x: Fn | string): string\n  if x is Fn then return x() end\n  return x\nend\n"
      .. 'return call(function(): string return "called" end)\n'
  )
  eq(assert(paw.lang.loadfile(file))(), "called", "the function is called")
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

test("teal: a file with a type error loads, and its errors stay known from the cache", function()
  local file = T.scratch .. "/teal/typo.tl"
  write(file, 'local n: integer = "one"\nreturn 1\n')
  local chunk = paw.lang.loadfile(file)
  eq(chunk and chunk(), 1, "it loads and runs")
  local function said()
    local items = paw.health.run("teal").items
    for _, item in ipairs(items) do
      if item.text:find(file, 1, true) then return item.level .. " " .. table.concat(item.advice or {}, "\n") end
    end
  end
  eq((said() or ""):match("^warn 1:"), "warn 1:", ":checkhealth teal shows the error and its line")
  paw.lang.problems[file] = nil
  local cached = paw.lang.stats.cached
  paw.lang.loadfile(file)
  eq(paw.lang.stats.cached, cached + 1, "taken from the cache")
  eq((said() or ""):match("^warn 1:"), "warn 1:", "the error comes back with it")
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
  os.execute("mkdir -p '" .. root .. "' && cp -a runtime/lua/. '" .. root .. "'")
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

test("teal: a check reads the declarations of the runtime, not its sources", function()
  local file = T.scratch .. "/teal/small.tl"
  write(file, "local n: integer = 1\nreturn n\n")
  local compiler = require("tl")
  local search = compiler.search_module
  local sources = {}
  compiler.search_module = function(name, all)
    local found, handle, tried = search(name, all)
    if found and not found:find("%.d%.tl$") then sources[#sources + 1] = found end
    return found, handle, tried
  end
  local ok, found = pcall(paw.lang.check, { file })
  compiler.search_module = search
  assert(ok, found)
  eq(#found, 0, "no error")
  eq(table.concat(sources, " "), "", "a module of the runtime read from its source")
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
