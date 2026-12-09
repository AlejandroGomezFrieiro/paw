--- The built-in actions by name: the kernel runs them, with no call into
--- Lua, where it can (crates/paw-core/src/keymap/actions.rs).
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local native = require("paw.keymap.native")
local type partial = require("paw.partial")
local type CommandsModule = require("paw.commands")

local record Paw is partial.Paw
  commands: CommandsModule
end
local paw = (_G as {string: Paw}).paw

local record M
  run: function(name: string, count?: integer)
end

--- Run a built-in action of paw by the name of its command, `count` times:
---   paw.keymap.set("<C-n>", function() paw.action.run("cursor.down", 2) end)
--- The kernel has `cursor.down`, `cursor.up`, `cursor.first_part`,
--- `cursor.last_part`, `cursor.next_clip`, `cursor.prev_clip`, `jump.back`,
--- `jump.forward`, `scroll by=N` and `zoom by=N`. It runs
--- them when the arrange view has the keyboard and no key waits in Lua:
--- in a fold, a closed block or a scope with an end in time, `jump.back`
--- and `jump.forward` run in Lua, and the moves stop at the edges of the
--- scope. In the piano roll it
--- has `roll.down`, `roll.up`, `roll.left`, `roll.right`,
--- `roll.octave_down` and `roll.octave_up`, the commands of `j`, `k`,
--- `h`, `l`, `J` and `K`. Any other command, or another view, runs as
--- `:name` does.
---
--- A key mapped to a function always calls Lua, as above. A key mapped to
--- the name of the command, as `paw.keymap.set("<C-n>", "cursor.down")`,
--- runs in the kernel with no call into Lua when the view is as above and
--- no other key waits in Lua.
function M.run(name: string, count?: integer)
  if not api.action_run(name, count, native.shape()) then
    paw.commands.exec(name, {count = count})
  end
end

return M
