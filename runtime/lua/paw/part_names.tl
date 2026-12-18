--- A part named by the user in a command: one rule for each command and
--- address that takes the name of a part.
---
--- - Quotes are not needed: `:send Vox Plate -10` and `:send "Vox Plate" -10`
---   name the same part.
--- - The name of a part matches with no regard to case. When no part has
---   the name, a part whose name holds it matches, if it is the only one.
--- - `master` names the master part.
--- - Two or more parts that match, or none, give a message. The command
---   never guesses.
local api = require("paw.api")
local songmaster = require("paw.songmaster")

local M = {}

local function name_of(id: integer): string
  return api.part_get(id).name
end

local function list(ids: {integer}): string
  local names: {string} = {}
  for i = 1, math.min(#ids, 4) do
    names[i] = name_of(ids[i])
  end
  return table.concat(names, ", ") .. (#ids > 4 and ", …" or "")
end

--- The parts of `ids` (else every part) whose name is `name` (`exact`),
--- else whose name holds it.
local function matches(name: string, exact: boolean, ids?: {integer}): {integer}
  local wanted = name:lower()
  local out: {integer} = {}
  for _, id in ipairs(ids or api.part_list()) do
    local known = name_of(id):lower()
    if (exact and known == wanted) or (not exact and known:find(wanted, 1, true)) then
      out[#out + 1] = id
    end
  end
  return out
end

--- Remove the quotes around a name, if it has them.
function M.unquote(text: string): string
  local inner = text:match('^%s*"(.*)"%s*$') or text:match("^%s*'(.*)'%s*$")
  return inner or (text:match("^%s*(.-)%s*$"))
end

--- The one of the parts `ids` that `name` names by the rule of this
--- module, or nil and the message that tells why not. `what` names the
--- kind in the messages: "part", "group", "VCA", "send".
function M.among(name: string, ids: {integer}, what: string): integer, string
  name = M.unquote(name or "")
  if name == "" then
    return nil, "give the name of a " .. what
  end
  local exact = matches(name, true, ids)
  if #exact == 1 then
    return exact[1]
  elseif #exact > 1 then
    return nil, string.format("%d %ss are called “%s”: rename one", #exact, what, name)
  end
  local found = matches(name, false, ids)
  if #found == 1 then
    return found[1]
  elseif #found > 1 then
    return nil, string.format("“%s” names %d %ss: %s; give the whole name", name, #found, what, list(found))
  end
  return nil, string.format("no %s named “%s”", what, name)
end

--- The part that `name` names, or nil and the message that tells why not.
function M.find(name: string): integer, string
  if M.unquote(name or ""):lower() == "master" then
    return songmaster.id()
  end
  return M.among(name, api.part_list(), "part")
end

--- The part that the first words of `words` name, and the number of words
--- that its name took. The longest run of words that names one part wins, so
--- `Vox Plate -10` gives the part "Vox Plate" and 2. With no part, nil and
--- the message for the longest run that matched more than one part, else
--- for the words without the numbers at their end.
function M.take(words: {string}): integer, integer, string
  for n = #words, 1, -1 do
    local name = table.concat(words, " ", 1, n)
    local exact = name:lower() == "master" and {songmaster.id()} or matches(M.unquote(name), true)
    if #exact == 1 then
      return exact[1], n
    end
  end
  for n = #words, 1, -1 do
    local name = table.concat(words, " ", 1, n)
    local id, err = M.find(name)
    if id then
      return id, n
    end
    if #matches(M.unquote(name), false) > 1 then
      return nil, 0, err
    end
  end
  local last = #words
  while last > 1 and tonumber(words[last]) do
    last = last - 1
  end
  local _, err = M.find(table.concat(words, " ", 1, last))
  return nil, 0, err
end

return M
