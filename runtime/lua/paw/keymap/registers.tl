-- Registers and macros of the keymap (paw/keymap.tl gives their functions
-- as `paw.keymap.setreg`, `getreg`, `record`, `recording` and `play`).
--
-- A register holds what a yank or a delete took: a table with a `kind`. The
-- code that yanks and pastes it decides what else is in it. A macro is the
-- register kind "keys": the keys typed while it was recorded.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local type partial = require("paw.partial")
local type types = require("paw.types")

--- What a register holds: its `kind`, and what the code that yanked it
--- put in it. A module that yanks gives it a record of its own that is a
--- Register, and casts what `getreg` gives back to that record.
local interface Register
  kind: string
end

--- A macro: the keys typed while it was recorded, as `feed` takes them.
local record Macro is Register
  keys: string
end

local paw = (_G as {string: partial.Paw}).paw

local type Registers = {string: Register}

--- A facade: the kernel keeps the registers, the macro that records and
--- the last macro of each seat (crates/paw-core/src/keymap/registers.rs),
--- and this module reads and writes them through `paw.api`. A read gives a
--- new table, so a change of it does not change the register.
local record M
  type Register = Register
  type Macro = Macro
  --- The registers by name: `"` the unnamed one, `0` the last yank, `a`
  --- to `z`. Each read gives a new table of the register of the seat
  --- whose turn it is, an assignment puts a value in a register, and nil
  --- empties it. `pairs` lists the registers that hold a value.
  registers: Registers
  --- Plays keys inside the command that runs now (`paw.keymap.normal`):
  --- paw/keymap.tl sets it. False when a key failed.
  replay: function(keys: string): boolean
end

local type Next = function(Registers, string): (string, Register)

local record RegistersMeta
  __index: function(self: Registers, name: string): Register
  __newindex: function(self: Registers, name: string, value: Register)
  __pairs: function(self: Registers): (Next, Registers, string)
end

local meta: RegistersMeta = {
  __index = function(_: Registers, name: string): Register return api.register_get(name) as Register end,
  __newindex = function(_: Registers, name: string, value: Register) api.register_put(name, value as types.Meta) end,
  __pairs = function(_: Registers): (Next, Registers, string)
    return next as Next, api.register_all() as Registers, nil
  end,
}
M.registers = setmetatable({} as Registers, meta as metatable<Registers>)

--- Put a value in a register: the unnamed register, and `name` if given.
--- With `yank` and no name, it also goes to `"0`, which a delete never
--- changes. A value is a table with a `kind`. The code that yanks and
--- pastes it decides what else it contains. `"_` discards.
function M.setreg(value: Register, name?: string, yank?: boolean)
  api.register_set(value as types.Meta, name, yank)
end

--- What a register holds (the unnamed one when `name` is nil): a new
--- table at each call.
function M.getreg(name?: string): Register
  return api.register_get(name) as Register
end

--- Start recording keys into a register, or stop with no name.
function M.record(name: string)
  if not api.macro_record(name) then
    return paw.notify("a macro goes in a register named a to z", "warn")
  end
  api.ui_redraw()
end

--- The register being recorded into, if any.
function M.recording(): string
  return api.macro_recording()
end

--- Add a key that the keyboard typed to the macro being recorded, if any.
function M.typed(key: string)
  api.macro_typed(key)
end

--- End the recording: its register holds the keys typed since it began.
--- Says which register has it.
function M.stop()
  local name = api.macro_stop()
  if name then
    paw.notify("recorded @" .. name)
  end
  api.ui_redraw()
end

--- The keys of the macro in register `name`, which becomes the register
--- that `@@` plays: `@` names the last one. Nil, with a warning, when the
--- register holds no macro.
function M.macro(name: string): string, string
  local keys, found = api.macro_keys(name)
  if not keys then
    paw.notify("no macro in register `" .. tostring(name) .. "`", "warn")
    return nil
  end
  return keys, found
end

--- Play the keys in a register `n` times. `@` as the name plays the last register again.
function M.play(name: string, n?: integer)
  local keys = M.macro(name)
  if not keys then
    return
  end
  for _ = 1, n or 1 do
    if not M.replay(keys) then
      break
    end
  end
end

return M
