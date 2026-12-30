local zoom = dofile("tools/lint/zoom.lua")

--- The signs of a score. `extensions/notation/lua/notation/signs.tl` holds a
--- row for each sign, and a new sign is a new row and no other edit. This rule
--- finds a file of the extension that names a row, as a text (`"tenuto"`) or as
--- a field of the signs of a note (`art.tenuto`): such code knows one sign and
--- not the others. A name of one or two letters, and a word that is also a kind
--- of mark or a field of a chord, do not count.
local M = {}

local FOLDER = "extensions/notation/"
local TABLE = FOLDER .. "lua/notation/signs.tl"
local OTHER_USE = { dim = true, cresc = true, slur = true, arpeggio = true }

M.allowed = "tools/lint/signs-allowed.txt"
M.ok = function() return "no file but its table names a sign of the score" end

function M.wants(path) return zoom.code(path) and path:sub(1, #FOLDER) == FOLDER end

--- The names of the rows in the text of the table.
function M.names(text)
  local out = {}
  local function add(name)
    if #name > 2 and not OTHER_USE[name] then out[name] = true end
  end
  for name in text:gmatch('%f[%w_]name = "([%w_]+)"') do
    add(name)
  end
  for name in text:gmatch('\n[%a_%.]+%(%s*"([%w_]+)",') do
    add(name)
  end
  return out
end

local function named(line, names)
  for name in line:gmatch("[\"']([%w_]+)[\"']") do
    if names[name] then return name end
  end
  for name in line:gmatch("%f[%w_]art%.([%w_]+)") do
    if names[name] then return name end
  end
end

function M.check(ctx, mode)
  local names = M.names(ctx.read(TABLE))
  local allowed, err = ctx.allowed(M.allowed)
  if not allowed then return { err } end
  local out = {}
  for _, path in ipairs(ctx.files) do
    local uses, first, sign = 0, nil, nil
    local n = 0
    for line in (path == TABLE and "" or ctx.read(path) .. "\n"):gmatch("([^\n]*)\n") do
      n = n + 1
      local name = named((line:gsub("%-%-.*$", "")), names)
      if name then
        uses = uses + 1
        first, sign = first or n, sign or name
      end
    end
    local allow = allowed[path]
    allowed[path] = nil
    if mode == "counts" then
      if uses > 0 then out[#out + 1] = path .. " " .. uses end
    elseif uses > (allow and allow.count or 0) then
      out[#out + 1] = ("%s:%d: names the sign `%s`. Put what differs in a field of its row in %s"):format(
        path,
        first,
        sign,
        TABLE
      )
    elseif allow and uses < allow.count then
      out[#out + 1] = ("%s:%d: %d now: make the line `%s %d ...`"):format(M.allowed, allow.line, uses, path, uses)
    end
  end
  for path, allow in pairs(allowed) do
    if mode ~= "counts" then
      out[#out + 1] = ("%s:%d: %s is gone: remove the line"):format(M.allowed, allow.line, path)
    end
  end
  return out
end

return M
