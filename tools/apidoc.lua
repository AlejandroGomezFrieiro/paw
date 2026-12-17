-- The Lua API's reference and the Teal declarations, made from the source:
-- the `---` comment over each public function of the `paw` modules, the
-- typed functions of `paw.api` (`paw.api.api_functions`) and the `///`
-- comment over each other `paw.api` function in crates/paw-core/src/api/,
-- the serde structs of the kernel's events and of the window's props, and
-- the modules of the runtime in Teal. Run from the source tree:
--
--   paw --clean --no-plugins -l tools/apidoc.lua           write the files that changed
--   paw --clean --no-plugins -l tools/apidoc.lua products  write only the products
--   paw --clean --no-plugins -l tools/apidoc.lua check     say what is out of date or undocumented
--
-- The products are docs/reference/api.md (the reference that `:help`
-- shows) and runtime/meta/paw.lua (a LuaLS meta file). No build reads
-- them, and git does not keep them: tests/tools/env.sh, tools/apidoc.sh
-- and the flake make them. Git keeps the other files, because the build
-- of paw and of paw-mcp reads them before a paw exists: the Teal
-- declarations in runtime/types, the kernel's event descriptors, the
-- records of the kernel's schema in runtime/types/paw/types/schema.d.tl, the
-- schema of paw-mcp, the rows of the runtime's events in
-- docs/reference/events.md, and the lowered counts of
-- runtime/types/any-allowed.txt. `nix flake check` and tests/apidoc.lua
-- check that the kept files are up to date and that every public function
-- says what it does.
--
-- The generator is Teal, in tools/apidoc/: readers (read/) fill one model
-- (model.tl), and one writer (write/) makes each file. This file stays Lua
-- because `paw -l` runs a Lua file: it finds the Teal modules, which paw
-- compiles as it loads them (paw/lang.tl).
--
-- `loadfile("tools/apidoc.lua")("module")` gives the generator to a test:
-- `model()` and the readers' functions.
package.path = "tools/?.lua;" .. package.path
local run = require("apidoc.run")

local mode = ...
if mode == "module" then
  return {
    model = run.model,
    -- Each file from a model, with its text now and the new text.
    make = run.make,
    undocumented = run.undocumented,
    -- The functions of `paw.api` as the source shows them, by name.
    kernel_functions = run.kernel_functions,
  }
end
run.main(mode)
