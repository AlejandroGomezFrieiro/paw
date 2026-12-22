--- @internal
-- The hooks the runtime gives around edits, undo, saving, keys and the
-- views on screen: events an extension listens for with
-- `paw.on` like any other (see docs/reference/events.md for every one).
--
-- Some events ask: a handler of `edit.before`, `project.saving` or
-- `key.pre` that returns `false, "why"` refuses what is about to happen.
--
--   paw.on("edit.before", function(e)          -- e.changes: what this turn changed
--     for _, c in ipairs(e.changes) do
--       if c.name == "part.removed" then return false, "parts stay" end
--     end
--   end)
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local events = require("paw.events")
local changes = require("paw.changes")
local type kernel = require("paw.events.kernel")
local turn_steps = require("paw.turn")
local options = require("paw.options")

--- The payload of a change event, as far as this module reads it.
local interface Change
  restored: boolean
end

--- One change of an edit: the event's name and its payload.
local record Edit
  name: string
  payload: Change
end

--- A region of a view that visual mode selects (paw/keymap.tl).

--- The payload of `undo` and `redo`.
local record Move
  from: integer
  to: integer
  how: string
  label: string
end

--- A value this module passes on and never reads.
local record Value
end

local type KernelFn = function(...: Value): Value

local record M
  type Change = Change
  type Edit = Edit
  type Move = Move
end

-- The events that say the project was edited, and so make up an edit.
local EDITS: {string: boolean} = {}
for _, name in ipairs(
  {
    "project.changed",
    "part.added",
    "part.changed",
    "part.removed",
    "part.moved",
    "device.added",
    "device.changed",
    "device.removed",
    "clip.added",
    "clip.changed",
    "clip.removed",
    "lane.added",
    "lane.changed",
    "lane.removed",
    "cue.changed",
  }
) do
  EDITS[name] = true
end

-- The events that this module sends by their names. Each is declared, so
-- that a subscription by text to one of them is not taken for a typo
-- (paw/events.tl).
for _, name in ipairs(
  {
    "edit.before",
    "edit.after",
    "view.opened",
    "view.closed",
    "key.pre",
    "undo",
    "redo",
    "project.saving",
  }
) do
  events.event(name)
end

--- The change lists of this turn that hold an edit, in order.
local lists: {kernel.Changes} = {}

--- Keep a change list of this turn when it holds an edit. Undo, redo and
--- the open of a project are not edits (`restored`).
function M.note(list: kernel.Changes)
  for i = 1, #list.name do
    if EDITS[list.name[i]] and not list.restored[i] then
      lists[#lists + 1] = list
      return
    end
  end
end

--- The edits of change lists as `edit.before` and `edit.after` give them.
local function edits_of(from: {kernel.Changes}): {Edit}
  local out: {Edit} = {}
  for _, list in ipairs(from) do
    for i = 1, #list.name do
      local name = list.name[i]
      if EDITS[name] and not list.restored[i] then
        out[#out + 1] = {name = name, payload = changes.payload(list, i) as Change}
      end
    end
  end
  return out
end

--- The payload of `edit.after`. `changes` is made the first time a handler
--- reads it: a handler that does not read it makes no table for each edit.
local record Done
  changes: {Edit}
  state: integer
end

local function done(turn: {kernel.Changes}, state: integer): Done
  local made: metatable<Done> = {
    __index = function(self: Done, key: string): {Edit}
      if key ~= "changes" then
        return nil
      end
      local list = edits_of(turn)
      rawset(self as {string: {Edit}}, key, list)
      return list
    end,
  }
  local payload = setmetatable({state = state} as Done, made)
  events.lazy(payload as events.Payload, {"changes"})
  return payload
end

-- Edits ------------------------------------------------------------------------------

--- The end of an edit: the turn changed the project, and its changes are
--- about to become an undo step. `edit.before` may refuse them, which puts
--- the project back as the turn found it; handlers that answer with edits
--- of their own join the step. `edit.after` hears of the step made.
local function finish_edit(): boolean
  local turn = lists
  lists = {}
  if #turn == 0 or not (events.listened("edit.before") or events.listened("edit.after")) then
    return false
  end
  if not api.undo_pending() then
    return false
  end
  if events.listened("edit.before") then
    local ok, why = events.emit("edit.before", {changes = edits_of(turn)})
    if ok == false then
      api.undo_discard()
      paw.flush()
      lists = {}
      paw.notify("not done: " .. tostring(why or "an extension refused the edit"), "warn")
      return false
    end
  end
  -- What the handlers changed in answer is part of it.
  paw.flush()
  for _, list in ipairs(lists) do
    turn[#turn + 1] = list
  end
  lists = {}
  api.undo_checkpoint()
  events.emit("edit.after", done(turn, api.undo_current()))
  -- Edits made in answer to it are an edit of their own.
  paw.flush()
  return #lists > 0
end

-- The views on screen -------------------------------------------------------------------
--
-- They are compared at the end of each turn, and only while something
-- listens for them by name or family: working them out costs a little.

local last_views: {string: boolean} = nil

--- The names of the views on screen.
function M.views_shown(): {string: boolean}
  local out: {string: boolean} = {}
  for _, rect in ipairs(paw.ui.arrange()) do
    if rect.name then
      out[rect.name] = true
    end
  end
  local float = paw.ui.float
  if float then
    out[float.name] = true
  end
  return out
end

local function views_change()
  if not (events.listened("view.opened") or events.listened("view.closed")) then
    last_views = nil
    return
  end
  local now = M.views_shown()
  local before = last_views
  last_views = now
  if not before then
    return
  end
  for name in pairs(before) do
    if not now[name] then
      events.emit("view.closed", {name = name})
    end
  end
  for name in pairs(now) do
    if not before[name] then
      events.emit("view.opened", {name = name})
    end
  end
end

--- The end of a turn, after its events are delivered: the kernel's
--- `close_turn`. A nested turn (a command that waits) leaves the edits to
--- the end of the outer turn, so that they are one undo step.
function M.turn()
  if api.turn_nested() then
    views_change()
    return
  end
  for _ = 1, 8 do
    if not finish_edit() then
      break
    end
  end
  views_change()
end

-- Keys -----------------------------------------------------------------------------------

--- Before a key is dispatched: `key.pre` sees it first. False when a
--- handler took it, and the keymap is not to have it.
function M.key(key: string): boolean
  if not events.listened("key.pre") then
    return true
  end
  local ok = events.emit("key.pre", {key = key, mode = paw.keymap.mode, view = paw.ui.focused})
  return ok ~= false
end

-- Undo, redo and saving ------------------------------------------------------------------
--
-- The kernel's functions are wrapped where every caller reaches them (the
-- keys, commands, frontends over the socket), so that each move in the
-- undo tree and each save is heard of.

local function label_of(id: integer): string
  for _, state in ipairs(api.undo_tree().states) do
    if state.id == id then
      return state.label
    end
  end
end

local function moving(fn: KernelFn, how: string): KernelFn
  return function(...: Value): Value
    -- A step still open is closed first, so that `from` is the state it made.
    api.undo_checkpoint()
    local from = api.undo_current()
    local result = fn(...)
    local to = api.undo_current()
    if to ~= from then
      local name = how == "undo" and "undo" or how == "redo" and "redo" or (to < from and "undo" or "redo")
      if events.listened(name) then
        local move: Move = {from = from, to = to, how = how, label = label_of(name == "undo" and from or to)}
        events.emit(name, move)
      end
    end
    return result
  end
end

local calls = api as {string: KernelFn}
for name, how in pairs(
  {undo = "undo", redo = "redo", undo_goto = "goto", undo_step = "step", undo_travel = "travel"}
) do
  calls[name] = moving(calls[name], how)
end

--- Whether a save writes over the files that changed outside paw: when its
--- caller says so, or when the user keeps paw's version of each file.
local function writes_over(over: boolean): boolean
  return over or options.opt.on_external_change == "keep"
end

local save = api.project_save
--- `project.saving` before a project is written, which may refuse it;
--- `project.saved` comes after, as a change event.
api.project_save = function(path?: string, over?: boolean): string
  local ok, why = events.emit("project.saving", {path = path or api.project_get().path})
  if ok == false then
    error("not saved: " .. tostring(why or "an extension refused"), 2)
  end
  return save(path, writes_over(over))
end

local save_files = api.project_save_files
api.project_save_files = function(paths: {string}, over?: boolean): {string}
  return save_files(paths, writes_over(over))
end

turn_steps.on_changes(M.note)
turn_steps.on("hooks", M.turn)

return M
