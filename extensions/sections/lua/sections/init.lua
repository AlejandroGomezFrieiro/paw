local api = paw.api
local M = {}
--- The event `sections.changed`: the list of sections changed.
M.changed = paw.events.event("sections.changed")
local EPS = 1e-9

--- The level of the region tree whose regions are the sections: 1 is the
--- regions that no region holds, 2 the regions inside them.
paw.option.define("section_level", 1, { min = 1, max = 8, integer = true })

--- Where a new last section ends: the end of the project, but at least a bar
--- after it starts.
local function last_finish(start) return math.max(paw.project.length or 0, start + paw.time.bar(start)) end

--- The regions of the section level, in order: each a node of
--- `paw.regions.walk`.
local function nodes()
  local level = paw.opt.section_level
  local out = {}
  for _, node in ipairs(paw.regions.walk()) do
    if node.depth == level then out[#out + 1] = node end
  end
  table.sort(out, function(a, b) return a.region.beat < b.region.beat end)
  return out
end

--- Every section, in order: { index, id, name, start, finish }. A section is
--- a region of the section level (`paw.opt.section_level`), and `id` is
--- the id of the region.
function M.list()
  local out = {}
  for i, node in ipairs(nodes()) do
    local r = node.region
    out[i] = { index = i, id = r.id, name = r.name or "", start = r.beat, finish = r.beat + r.length }
  end
  return out
end

--- The section that holds a beat, or nil where no section is.
function M.at(beat)
  for _, s in ipairs(M.list()) do
    if s.start <= beat + EPS and beat < s.finish - EPS then return s end
  end
end

--- The section under the edit cursor.
function M.current() return M.at(paw.cursor.beat) end

--- A section by name: exactly, then ignoring case, then by the start of the
--- name. Nil when none matches.
function M.find(name)
  local list, wanted = M.list(), tostring(name):lower()
  for _, s in ipairs(list) do
    if s.name == name then return s end
  end
  for _, s in ipairs(list) do
    if s.name:lower() == wanted then return s end
  end
  for _, s in ipairs(list) do
    if s.name:lower():sub(1, #wanted) == wanted then return s end
  end
end

--- A section from what a caller may give: an index, a name, a section
--- table, or nil for the one under the cursor.
function M.get(which)
  if which == nil then return M.current() end
  if type(which) == "table" then return which.start and M.at(which.start) or nil end
  if type(which) == "number" then return M.list()[which] end
  return M.find(which)
end

local function need(which)
  local s = M.get(which)
  if not s then error(which == nil and "no section at the cursor" or "no section `" .. tostring(which) .. "`", 0) end
  return s
end
M.need = need

--- The start of the next section after a beat, or of the previous one before it.
function M.next_start(beat)
  for _, s in ipairs(M.list()) do
    if s.start > beat + EPS then return s.start end
  end
end

function M.prev_start(beat)
  local found
  for _, s in ipairs(M.list()) do
    if s.start < beat - EPS then found = s.start end
  end
  return found
end

--- Where a section that starts at `start` may end at most: the end of the
--- region one level up that holds it, at a level under the first.
local function room(start)
  local level = paw.opt.section_level
  if level <= 1 then return math.huge end
  for _, node in ipairs(paw.regions.walk()) do
    local r = node.region
    if node.depth == level - 1 and r.beat <= start + EPS and start < r.beat + r.length - EPS then
      return r.beat + r.length
    end
  end
  return math.huge
end

--- Add a section at a beat (the cursor's by default): a region to the start
--- of the next section, else to the end of the project. A section that
--- holds the beat ends there. Returns the new section; fails if one starts
--- there already.
function M.add(name, start)
  start = math.max(0, start or paw.cursor.beat)
  name = tostring(name or "")
  if name == "" then error("a section needs a name", 0) end
  for _, s in ipairs(M.list()) do
    if math.abs(s.start - start) < EPS then error("section `" .. s.name .. "` starts there already", 0) end
  end
  local holder = M.at(start)
  local finish = math.min(M.next_start(start) or last_finish(start), room(start))
  if holder then paw.regions.set(holder.id, { length = start - holder.start }) end
  paw.regions.add(start, finish - start, name)
  return M.at(start)
end

function M.rename(which, name)
  local s = need(which)
  name = tostring(name or "")
  if name == "" then error("a section needs a name", 0) end
  paw.regions.set(s.id, { name = name })
end

--- Remove a section's region. The section before it then runs to where it
--- ended, and what is on the timeline stays where it is. Returns the
--- section before, at its new length, or nil.
function M.remove(which)
  local s = need(which)
  local before = M.list()[s.index - 1]
  paw.regions.remove(s.id)
  if before then
    paw.regions.set(before.id, { length = s.finish - before.start })
    return M.at(before.start)
  end
end

--- Make regions of the list `meta.sections` of a project of an older
--- version of the extension, and remove the list. Each entry `{ name,
--- start }` runs to the start of the next. No region is made where a
--- region of any level has that start and that end, or that start and
--- that name, already, and the regions of the project stay. After an open (`opened`), the project as
--- converted is the start of its undo history: `u` does not bring the old
--- list back, and each open converts the file again.
local function convert(opened)
  local meta = api.project_get().meta
  local old = type(meta) == "table" and meta.sections
  if type(old) ~= "table" then return end
  local list = {}
  for _, s in ipairs(old) do
    if type(s) == "table" and type(s.start) == "number" then
      list[#list + 1] = { name = tostring(s.name or ""), start = math.max(0, s.start) }
    end
  end
  table.sort(list, function(a, b) return a.start < b.start end)
  local regions = paw.regions.list()
  local made = 0
  for i, s in ipairs(list) do
    local finish = list[i + 1] and list[i + 1].start or last_finish(s.start)
    local taken = false
    for _, r in ipairs(regions) do
      local same_end = math.abs(r.beat + r.length - finish) < EPS
      local same_name = s.name ~= "" and r.name == s.name
      taken = taken or (math.abs(r.beat - s.start) < EPS and (same_end or same_name))
    end
    if not taken and finish > s.start + EPS then
      paw.regions.add(s.start, finish - s.start, s.name ~= "" and s.name or nil)
      made = made + 1
    end
  end
  meta.sections = nil
  api.project_set("meta", meta)
  if opened then api.undo_reset() end
  local are = made == 1 and "is a region" or "are regions"
  paw.notify(
    string.format("sections: the %s of the old list %s now (:w keeps them)", paw.util.amount(made, "section"), are)
  )
end

local function fingerprint(list)
  local parts = {}
  for i, s in ipairs(list) do
    parts[i] = string.format("%.9g\0%.9g\0%s", s.start, s.finish, s.name)
  end
  return table.concat(parts, "\1")
end

local seen = fingerprint(M.list())
local function check()
  local now = fingerprint(M.list())
  if now == seen then return end
  seen = now
  paw.emit(M.changed, { sections = M.list() })
  api.ui_redraw()
end
paw.on("project.changed", check)
paw.on("project.loaded", function()
  convert(true)
  check()
end)
convert()

return setmetatable(M, { __index = function(_, key) return require("sections.arrange")[key] end })
