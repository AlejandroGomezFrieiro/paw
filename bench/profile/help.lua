-- What the first look at help costs: the index of tags that paw makes when
-- help is first asked for (paw/help.tl). The build of paw scans the pages
-- that it ships (runtime/help-index.json); this run scans only the pages
-- with no outline there.
--   paw --clean --no-plugins -l bench/profile/help.lua [project dir] [alloc]
-- One run makes the index once, as the first `:help` of a session does. Run
-- it a few times for the spread. Prints one JSON line: the processor time
-- of the build in ms, the pages, the pages scanned and the tags. With
-- `alloc`, the line also gives the MB that the build allocates, from the
-- count of the allocator, with the collector on.
local paw = require("paw")
local api = paw.api
local dir, alloc = ...
if dir and dir ~= "" then
  paw.open(dir)
  paw.flush()
end
local H = paw.help
local collector = require("paw.collector")

H.forget()
local before_kb = collector.allocated_kb()
local t0 = api.cpu_ms()
local index = H.index()
local ms = api.cpu_ms() - t0
local allocated = (collector.allocated_kb() - before_kb) / 1024

print(
  string.format(
    '{"build_ms":%.1f,"pages":%d,"scanned":%d,"tags":%d%s}',
    ms,
    #index.sources,
    #(H.scanned or {}),
    #index.list,
    alloc == "alloc" and string.format(',"allocated_mb":%.1f', allocated) or ""
  )
)
api.quit(0)
