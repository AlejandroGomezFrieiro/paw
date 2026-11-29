local api = require("paw.api")
local history = require("paw.cmdline.history")
local type History = require("paw.cmdline.history")

--- The lines that the prompts keep: the history of each prompt
--- (`paw.cmdline.history`), and the last command line that ran. The prompt
--- itself is the view `paw.views.cmdline`.
local record M
  history: History
  ran: function(line: string)
end

M.history = history

--- Record a command line that an extension ran for the user, without the
--- command line. `@:` runs the line again, and the line goes in the history
--- of `:`.
function M.ran(line: string)
  api.state_set("last_cmdline", line)
  history.remember("cmdline", line)
end

return M
