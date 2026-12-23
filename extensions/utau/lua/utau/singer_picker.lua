-- The singer picker: a list of the engine's singers that filters as you type.
local util = paw.util
local utau = require("utau")

local picker = { row = 1, filter = "", modal = true, is_list = true }

function picker:matches()
  local out = {}
  local filter = self.filter:lower()
  for _, s in ipairs(utau.singers) do
    local text = (s.name .. " " .. s.id .. " " .. s.type):lower()
    if filter == "" or text:find(filter, 1, true) then out[#out + 1] = s end
  end
  return out
end

function picker:open(part_id)
  self.part, self.filter, self.row = part_id, "", 1
  if #utau.singers == 0 then
    return paw.notify("no singers yet: " .. (utau.engine.reason or ("the engine is " .. utau.engine.state)), "warn")
  end
  paw.ui.open("utau_singers", { title = "Singer", width = 72, height = 20 })
end

function picker:render(buf)
  local list = self:matches()
  self.row = util.clamp(self.row, 1, math.max(1, #list))
  local current = self.part and utau.config(self.part).singer
  buf:text(0, 0, "/" .. self.filter, "Accent")
  local rows = buf.height - 2
  local first = math.max(1, self.row - rows + 1)
  for i = first, math.min(#list, first + rows - 1) do
    local s = list[i]
    local y = i - first + 1
    if i == self.row then buf:fill(0, y, buf.width, 1, " ", "Selected") end
    buf:text(1, y, (s.id == current and "● " or "  ") .. s.name, i == self.row and "Title" or "Normal")
    buf:text(buf.width - 12, y, s.type, "Dim")
  end
  buf:text(0, buf.height - 1, "type to filter  ↑↓ choose  Enter sets the singer  Esc closes", "Dim")
end

--- Text in the filter names the singer that Enter chooses, also when it was
--- typed before the picker showed.
function picker:named() return self.filter ~= "" end

function picker:on_key(key)
  local list = self:matches()
  if key == "<Esc>" then return paw.ui.close() end
  if key == "<Down>" or key == "<C-n>" then
    self.row = self.row + 1
  elseif key == "<Up>" or key == "<C-p>" then
    self.row = self.row - 1
  elseif key == "<CR>" then
    local s = list[self.row]
    paw.ui.close()
    if s and self.part then
      utau.configure(self.part, { singer = s.id })
      paw.notify("singer: " .. s.name)
    end
  elseif key == "<BS>" then
    self.filter = self.filter:sub(1, -2)
  elseif not key:match("^<.+>$") or key == "<Space>" then
    self.filter = self.filter .. (key == "<Space>" and " " or key)
    self.row = 1
  end
end

paw.ui.view("utau_singers", picker)

return picker
