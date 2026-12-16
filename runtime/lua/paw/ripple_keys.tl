--- `:ripple` and `\r` in the arrange view: the mode of `paw.opt.ripple`.
--- The edits that ripple are in paw/edit.tl, and the status line shows the
--- mode while it is on (paw/statusline.tl).
local command = require("paw.command")
local keymap = require("paw.keymap")
local messages = require("paw.messages")
local options = require("paw.options")

local record M
end

--- The modes in the order that `:ripple` alone goes through them.
local MODES: {string} = {"off", "parts", "all"}

local WORDS: {string: string} = {
  off = "ripple off: deleting time leaves a gap",
  parts = "ripple parts: deleting time closes the gap on the parts of the edit",
  all = "ripple all: deleting time closes the gap on every part, with the marks and the tempo",
}

local function next_mode(mode: string): string
  for i, m in ipairs(MODES) do
    if m == mode then
      return MODES[i % #MODES + 1]
    end
  end
  return MODES[1]
end

command(
  "ripple",
  function(ctx: command.Context)
    local word = ctx.args[1] as string
    if word and not WORDS[word] then
      return messages.notify("ripple: off, parts or all", "warn")
    end
    local mode = word or next_mode(options.opt.ripple as string)
    options.opt.ripple = mode
    messages.notify(WORDS[mode])
  end,
  {
    desc = "What deleting and pasting time move: `off`, `parts` or `all`; alone, the next of them",
    complete = function(): {string} return MODES end,
  }
)

keymap.set("<localleader>r", "ripple", {view = "arrange", desc = "Ripple: off, the parts of the edit, or all"})

return M
