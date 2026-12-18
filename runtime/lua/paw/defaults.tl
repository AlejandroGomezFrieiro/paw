-- The default commands and key mappings, one file for each area in
-- paw/defaults/. They use nothing but the public `paw` module: anything
-- there can be redefined from `init.lua` with the same calls. No part
-- maps a key over another's (paw/keymap.tl refuses it), so the order
-- does not count.
for _, part in ipairs(
  {
    "transport",
    "cursor",
    "parts",
    "clips",
    "devices",
    "automation",
    "views",
    "project",
    "modal",
    "keys",
    "selection",
    "surface",
    "sizes",
    "values",
    "lanes",
    "pickers",
  }
) do
  require("paw.defaults." .. part)
end
