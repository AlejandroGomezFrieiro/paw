-- What an import or export could not carry over, grouped by kind.
--
--   report:add("Plugins not installed here", "Guitar: VST3: Archetype (Neural DSP)")
--   report:lines()   -- for showing to the user
local type formats = require("paw.formats")

local record M
  --- Where a thing that did not carry over is, and its level when it is
  --- not the level of its group.
  record At
    level: formats.LossLevel
    part: integer
    device: integer
    clip: integer
    file: string
  end

  --- The level of each group whose things are not warnings.
  levels: {string: formats.LossLevel}

  --- The short reason of each group whose name has no reason in
  --- parentheses, as a loss gives it after what it is.
  reasons: {string: string}

  --- The short reason of a group by its name.
  reason: function(name: string): string

  --- One group of a report as plain data: its name, how many things it
  --- holds, and the text of each (with its total when it was counted).
  record GroupData
    name: string
    count: integer
    items: {string}
  end

  --- The list of what did not carry over.
  record Report
    title: string
    --- The groups by name.
    groups: {string: Group}
    --- The names of the groups in the order they were first used.
    order: {string}

    add: function(self: Report, name: string, text: string, at?: At)
    count: function(self: Report, name: string, text: string, n?: integer, at?: At)
    losses: function(self: Report): {formats.Loss}
    empty: function(self: Report): boolean
    data: function(self: Report): {GroupData}
    lines: function(self: Report, limit?: integer): {string}
    text: function(self: Report, limit?: integer): string
  end

  --- One group: the texts in the order they came, and for counted texts
  --- the total of each (a text is listed once).
  record Group
    name: string
    items: {string}
    count: integer
    totals: {string: integer}
    --- The place of each text that has one.
    at: {string: At}
  end
end

local type Report = M.Report
local type Group = M.Group
local type At = M.At

local Report_meta: metatable<Report> = {__index = M.Report}

M.levels = {
  ["Subprojects (written as audio)"] = "info",
  ["Subprojects (written as the audio of their freeze)"] = "info",
  ["Subprojects not written (they play nothing in the file)"] = "error",
  ["Instruments that only paw has (written as audio)"] = "info",
  ["Frozen parts (written as the audio of their freeze)"] = "info",
  ["Instruments (only paw has it, bounce=true writes its sound)"] = "error",
  ["Instruments that could not be written as audio (they play nothing in the file)"] = "error",
  ["Clips not written (they play nothing in the file)"] = "error",
  ["Missing media"] = "error",
  ["Unreadable media"] = "error",
  ["Modifier stacks (written as the notes they play)"] = "info",
  ["Regions written as markers at their start (paw reads them back as regions)"] = "info",
  ["Smooth automation curves (written as straight lines)"] = "info",
  ["Tempo curve shapes (made straight ramps)"] = "info",
  ["Note times rounded to 1/960 beat"] = "info",
  ["Devices of paw (written as built-in devices that only paw reads)"] = "info",
  ["Missing audio files (written as a reference to where they were)"] = "info",
}

M.reasons = {
  ["Plugins not installed here"] = "not installed here",
  ["Plugins not written"] = "not written",
  ["Plugins left as placeholders"] = "left as a placeholder",
  ["Plugins and devices left as placeholders"] = "left as a placeholder",
  ["Missing media"] = "its file is missing",
  ["Unreadable media"] = "its file cannot be read",
  ["Media REAPER may not read"] = "REAPER may not read its file",
}

--- The short reason of the group `name`: its text in parentheses, else
--- its entry in `M.reasons`, else the name, which starts in lower case
--- unless its first word is an abbreviation (`MIDI`).
function M.reason(name: string): string
  local word = name:match("^%u%l") and name:sub(1, 1):lower() .. name:sub(2) or name
  return name:match("%(([^()]*)%)$") or M.reasons[name] or word
end

function M.new(title: string): Report
  return setmetatable({title = title, groups = {}, order = {}} as Report, Report_meta)
end

local function group(self: Report, name: string): Group
  local g = self.groups[name]
  if not g then
    g = {name = name, items = {}, count = 0}
    self.groups[name] = g
    self.order[#self.order + 1] = name
  end
  return g
end

--- Add one thing that was not carried over, under a group name.
function M.Report:add(name: string, text: string, at?: At)
  local g = group(self, name)
  g.count = g.count + 1
  g.items[#g.items + 1] = text
  if at then
    g.at = g.at or {}
    g.at[text] = at
  end
end

--- Count things of a group without listing each (`n` defaults to 1); the
--- same `text` is listed once with its total.
function M.Report:count(name: string, text: string, n?: integer, at?: At)
  local g = group(self, name)
  if at then
    g.at = g.at or {}
    g.at[text] = at
  end
  g.count = g.count + (n or 1)
  g.totals = g.totals or {}
  if not g.totals[text] then
    g.totals[text] = 0
    g.items[#g.items + 1] = text
  end
  g.totals[text] = g.totals[text] + (n or 1)
end

--- True when nothing was left out.
function M.Report:empty(): boolean
  return #self.order == 0
end

--- The groups as plain data: { { name, count, items = { "text", ... } } }.
function M.Report:data(): {M.GroupData}
  local out: {M.GroupData} = {}
  for _, name in ipairs(self.order) do
    local g = self.groups[name]
    local items: {string} = {}
    for i, text in ipairs(g.items) do
      local total = g.totals and g.totals[text]
      items[i] = total and total > 1 and string.format("%s (%d)", text, total) or text
    end
    out[#out + 1] = {name = name, count = g.count, items = items}
  end
  return out
end

--- Each thing that did not carry over as a `paw.formats.Loss`, in the
--- order of its group: what it is, the short reason of the group as why
--- (`M.reason`), its level (the level of its place, else of its group,
--- else `warning`) and its place.
function M.Report:losses(): {formats.Loss}
  local out: {formats.Loss} = {}
  for _, g in ipairs(self:data()) do
    local group_of = self.groups[g.name]
    for i, text in ipairs(g.items) do
      local at = group_of.at and group_of.at[group_of.items[i]] or {}
      out[#out + 1] = {
        level = at.level or M.levels[g.name] or "warning",
        group = g.name,
        what = text,
        why = M.reason(g.name),
        part = at.part,
        device = at.device,
        clip = at.clip,
        file = at.file,
      }
    end
  end
  return out
end

--- Lines of text, at most `limit` items per group (default 12).
function M.Report:lines(limit?: integer): {string}
  limit = limit or 12
  local lines: {string} = {}
  if self.title then
    lines[#lines + 1] = self.title
  end
  if self:empty() then
    lines[#lines + 1] = "Everything was carried over."
    return lines
  end
  for _, g in ipairs(self:data()) do
    lines[#lines + 1] = ""
    lines[#lines + 1] = string.format("%s (%d)", g.name, g.count)
    for i, text in ipairs(g.items) do
      if i > limit then
        lines[#lines + 1] = string.format("  ... and %d more", #g.items - limit)
        break
      end
      lines[#lines + 1] = "  " .. text
    end
  end
  return lines
end

function M.Report:text(limit?: integer): string
  return table.concat(self:lines(limit), "\n")
end

return M
