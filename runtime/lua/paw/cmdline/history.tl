local record M
  all: function(): {string: {string}}
  lines: function(name: string): {string}
  remember: function(name: string, line: string)
  set: function(name: string, lines: {string})
end

local histories: {string: {string}} = {}

--- The lines of every prompt, by the name of the prompt (`cmdline` for `:`,
--- `search` for `/`), oldest line first. The table is live: `paw.shada`
--- reads it, and a prompt that is open holds one of its lists.
function M.all(): {string: {string}}
  return histories
end

--- The lines of one prompt, in a list that stays the same list. A name with
--- no lines has an empty list.
function M.lines(name: string): {string}
  histories[name] = histories[name] or {}
  return histories[name]
end

--- Add a line to the history of a prompt, as if the user typed it there. An
--- empty line, and the line that the history ends with, are not added.
function M.remember(name: string, line: string)
  local list = M.lines(name)
  if line ~= "" and list[#list] ~= line then
    list[#list + 1] = line
  end
end

--- Replace the lines of the history of a prompt.
function M.set(name: string, lines: {string})
  local list = M.lines(name)
  for i = #list, 1, -1 do
    list[i] = nil
  end
  for i, line in ipairs(lines) do
    list[i] = line
  end
end

return M
