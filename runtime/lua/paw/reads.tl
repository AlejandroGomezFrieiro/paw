--- A record of what a draw reads from the state that a move of the cursor or
--- the sound changes. A head that Lua draws for the painter of the kernel
--- is kept while its key stays the same, and the key does not hold that
--- state, so the readers of the state tell this module (`note`) and the
--- head keeps the answer (`heads.kernel_heads`).
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.

--- What a draw read.
local record Read
  cursor: boolean
  level: boolean
end

local record M
  type Read = Read
  note: function(kind: string)
  watching: function(fn: function()): Read
end

local open: Read = nil

--- Tell that the code that runs read the state `kind`: "cursor" (its part,
--- its tick or its rows) or "level" (a meter or the level at an input).
--- Does nothing outside `watching`.
function M.note(kind: string)
  if not open then
    return
  end
  if kind == "cursor" then
    open.cursor = true
  elseif kind == "level" then
    open.level = true
  end
end

--- Run `fn` and give what it read. A call inside another gives its own
--- reads, and the outer record has them too.
function M.watching(fn: function()): Read
  local outer = open
  local mine: Read = {}
  open = mine
  local ok, err = pcall(fn) as (boolean, string)
  open = outer
  if outer then
    outer.cursor = outer.cursor or mine.cursor
    outer.level = outer.level or mine.level
  end
  if not ok then
    error(err, 0)
  end
  return mine
end

return M
