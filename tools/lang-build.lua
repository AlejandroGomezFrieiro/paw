--- The Lua of the Teal files that paw ships (extensions/ and config/ under
--- the current folder), for the build: paw.lang.build writes it into <out>,
--- and a paw with `PAW_LANG_BUILT=<out>` loads it without the Teal compiler.
--- tests/tools/env.sh runs it for the dev build and the flake for its
--- package:
---
---   paw --clean --no-plugins -l tools/lang-build.lua <out>
---
--- This file stays Lua because `paw -l` runs a Lua file.
local paw = require("paw")
local util = require("paw.util")
local out = ...
if not out or out == "" then
  io.stderr:write("usage: paw --clean --no-plugins -l tools/lang-build.lua <out>\n")
  paw.api.quit(2)
  return
end
local files = {}
local find = io.popen("find extensions config -name '*.tl' -not -name '*.d.tl' | LC_ALL=C sort")
for line in find:lines() do
  files[#files + 1] = line
end
find:close()
os.execute("rm -rf " .. util.shell_quote(out))
local count, problems = paw.lang.build(files, out)
for _, p in ipairs(problems) do
  io.stderr:write(string.format("%s:%d:%d: %s\n", p.file, p.line, p.col, p.msg))
end
if #problems > 0 then
  io.stderr:write("lang-build: the Teal files above do not compile alone\n")
  paw.api.quit(1)
  return
end
print(string.format("lang-build: %d Teal files in %s", count, out))
paw.api.quit(0)
