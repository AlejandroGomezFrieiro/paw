local T = ...
local test, eq = T.test, T.eq
local privatepath = dofile("tools/privatepath.lua")

test(
  "privatepath: no module outside the piano roll names its view or requires its module",
  function() eq(table.concat(privatepath.check("."), "\n"), "", "the problems") end
)

test("privatepath: a use counts in code, and not in a comment", function()
  local text = table.concat({
    'local roll = paw.ui.views:get("pianoroll")',
    "local type Roll = require('paw.views.pianoroll')",
    'local strip = require("paw.views.pianoroll_strip")',
    '-- paw.ui.views:get("pianoroll") in a comment',
  }, "\n")
  eq(table.concat(privatepath.uses(text), " "), "1 2", "the lines of the uses")
end)
