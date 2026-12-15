-- The focus rule of the cursor of a window: only the window with the keys
-- draws a filled cursor, and a window without them draws a hollow one.
-- Each view picks the filled style of its mode and passes it through
-- `style`, so that the rule is in one place.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local record M
  --- The style of the cursor of a window: `filled` where the window has
  --- the keys, else `CursorHollow`.
  style: function(focused: boolean, filled: string): string
end

function M.style(focused: boolean, filled: string): string
  if not focused then
    return "CursorHollow"
  end
  return filled
end

return M
