local T = ...
local test, eq = T.test, T.eq
local selectionlint = dofile("tools/selectionlint.lua")

test(
  "selectionlint: no code or test reads the selection through the old names",
  function() eq(table.concat(selectionlint.check("."), "\n"), "", "the problems") end
)

test("selectionlint: the old names count, in code and tests, and comments and new names do not", function()
  local root = T.scratch .. "/selectionlint"
  os.execute("mkdir -p '" .. root .. "/runtime/lua/paw' '" .. root .. "/tests' '" .. root .. "/tools'")
  T.write_file(
    root .. "/runtime/lua/paw/old.tl",
    table.concat({
      "local r = paw.keymap.selection()",
      "local l = keymap().last_selection()",
      "keymap.with_selection(r, fn) -- keymap.visual",
      "local v = keymap.visual",
      "local s = paw.selection.extent()",
      "keymap.visual_start('v')",
    }, "\n")
  )
  T.write_file(root .. "/tests/old.lua", "local x = paw.keymap.last_visual\n")
  eq(#selectionlint.check(root), 2, "one problem for each file")
  eq(selectionlint.uses(T.read_file(root .. "/runtime/lua/paw/old.tl")), { 1, 2, 3, 4 }, "the lines of the old names")
end)
