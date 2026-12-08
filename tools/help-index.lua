--- The outlines of the help pages that paw ships, for the build: the manual
--- (docs/) and the bundled extensions under the current folder, by the hash
--- of each page (paw/help.tl, "Shipped pages"). tests/tools/env.sh writes
--- them for the dev build and the flake for its package:
---
---   paw --clean --no-plugins -l tools/help-index.lua <out>
---
--- This file stays Lua because `paw -l` runs a Lua file.
local paw = require("paw")
local out = ...
if not out or out == "" then
  io.stderr:write("usage: paw --clean --no-plugins -l tools/help-index.lua <out>\n")
  paw.api.quit(2)
  return
end
local count, why = paw.help.write_shipped(out, os.getenv("PWD") or ".")
if not count then
  io.stderr:write("help-index: " .. why .. "\n")
  paw.api.quit(1)
  return
end
print(string.format("help-index: %d pages in %s", count, out))
paw.api.quit(0)
