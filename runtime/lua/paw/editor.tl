local type LanesModule = require("paw.editor.lanes")

--- `paw.editor`: what the editors of clips share. `lanes` is the host of
--- the lanes under an editor (paw/editor/lanes.tl).
local record M
  lanes: LanesModule
end

M.lanes = require("paw.editor.lanes")

return M
