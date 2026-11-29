local T = ...
local test, eq = T.test, T.eq
local writelint = dofile("tools/writelint.lua")

test(
  "writelint: no code of the runtime or of an extension writes a file by Lua outside the allow-list",
  function() eq(table.concat(writelint.check("."), "\n"), "", "the problems") end
)

test("writelint: io.open to write, os.rename and os.remove count, and reading does not", function()
  local root = T.scratch .. "/writelint"
  os.execute("mkdir -p '" .. root .. "/runtime/lua/paw' '" .. root .. "/extensions/ext/lua' '" .. root .. "/tools'")
  T.write_file(root .. "/tools/writelint-allowed.txt", "# a comment\nextensions/ext/lua/cache.lua 2 the cache\n")
  T.write_file(
    root .. "/runtime/lua/paw/save.tl",
    table.concat({
      'local f = io.open(path, "wb")',
      "os.rename(tmp, path)",
      "os.remove(path) -- os.remove(other)",
      'local g = io.open(path, "a")',
      'local r = io.open(path, "rb")',
      "local h = io.open(path)",
    }, "\n")
  )
  T.write_file(root .. "/extensions/ext/lua/cache.lua", "os.remove(old)\n")
  T.write_file(root .. "/extensions/ext/tests.lua", "os.remove(old)\n")
  eq(
    table.concat(writelint.check(root), "\n"),
    table.concat({
      'runtime/lua/paw/save.tl:1: 4 uses of a write of a file by Lua (`io.open(.., "w")`, `io.open(.., "a")`,'
        .. " `os.rename`, `os.remove`), 0 allowed. Write through the kernel (paw.util.write_file, paw.api.fs_create, fs_move,"
        .. " fs_copy, fs_trash, fs_remove, sound_write), which claims the path, or name a file that never reaches a"
        .. " project folder in tools/writelint-allowed.txt with its reason",
      "tools/writelint-allowed.txt:2: 1 now: make the line `extensions/ext/lua/cache.lua 1 ...`",
    }, "\n"),
    "the problems"
  )
end)
