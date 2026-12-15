--- The Teal files that paw ships load from the Lua that the build made
--- (paw.lang.built_dirs, tools/lang-build.lua): the kernel does not load the
--- Teal compiler for them. tests/harness/alone.txt runs this part in a paw
--- of its own, so no other part loads the compiler first.
--- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq

local function shipped_teal()
  local files = {}
  local find = assert(io.popen("find extensions config -name '*.tl' | LC_ALL=C sort"))
  for line in find:lines() do
    files[#files + 1] = line
  end
  find:close()
  return files
end

test("teal: the kernel loads no Teal compiler for a file that paw ships", function()
  eq(package.loaded.tl, nil, "the compiler is not loaded at the start")
  local compiled, built = paw.lang.stats.compiled, paw.lang.stats.built
  for _, name in ipairs(paw.ext.bundled()) do
    if not paw.ext.loaded[name] then paw.ext.load_bundled(name) end
    eq(package.loaded.tl, nil, "after the load of " .. name)
  end
  local files = shipped_teal()
  for _, file in ipairs(files) do
    eq(type(paw.lang.compile(file)), "string", file .. " gives its Lua")
  end
  eq(package.loaded.tl, nil, "after the Lua of each shipped Teal file")
  eq(paw.lang.stats.compiled, compiled, "no shipped file compiled")
  eq(paw.lang.stats.built - built >= #files, true, "each shipped file from the Lua of the build")
end)
