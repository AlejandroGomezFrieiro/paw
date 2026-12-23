-- Key mappings and modal editing, with Neovim's notation and grammar.
--
-- A mapping belongs to a mode and optionally to a view; a view's mappings win
-- over global ones while that view has focus. The right hand side is a
-- command line (`"part.mute"`) or a function.
--
--   mode   what it is                      how mappings get there
--   n      normal                          `set` (the default)
--   x      visual: a selection is open     `set` with `mode = "x"`; motions, operators
--   o      an operator waits for a motion  motions and text objects
--   i      insert: keys enter material     `set` with `mode = "i"`
--   c      a prompt has the keyboard       (not mapped)
--
-- Three kinds of mapping make up the grammar. A *motion* moves the cursor. An
-- *operator* acts on a region: after `d` the next motion or text object says
-- which, `dd` means whole rows, and in visual mode it is the selection. A
-- *text object* names a region outright, such as the clip under the cursor.
-- Counts (`3w`, `2dd`), registers (`"ayy`), `.`, macros and marks work on any
-- of them, so an extension that adds one operator gets all of that with it.
--
-- A view takes part by having a `grid`: `get()` returns the cursor as a row
-- and a column in beats, and `set(row, col)` moves it. See `paw.edit` for the
-- regions the built-in views work on.
--
-- The registers and macros are in paw/keymap/registers.tl, the marks, the
-- jump list and the change list in paw/keymap/marks.tl: this module gives
-- their functions.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local registry = require("paw.registry")
local events = require("paw.events")
local options = require("paw.options")
local registers = require("paw.keymap.registers")
local marks = require("paw.keymap.marks")
local selection = require("paw.selection")
local messages = require("paw.messages")
local view_state = require("paw.view_state")
local kernel = require("paw.events.kernel")
local turn = require("paw.turn")
local commands_registry = require("paw.command")
local type contracts = require("paw.contracts")
local type types = require("paw.types")

local type Region = contracts.Region
local type Context = contracts.KeyContext
local type Grid = contracts.Grid

--- The modes: "n" normal, "x" visual, "o" after an operator, "i" insert,
--- "c" a prompt. "v" is taken as "x" where a mode is given.
local enum Mode
  "n"
  "x"
  "o"
  "i"
  "c"
  "v"
end

--- An operator's function: it acts on a selection of the focused view.
--- One made with `each = true` gets each member's region instead.
local type Operator = function(sel: contracts.Selection, ctx?: Context)
--- A text object's function: the region at the cursor, or nil, and for a
--- text object of things, the things (a selection of objects).
local type TextObject = function(ctx?: Context): Region, {contracts.ObjectRef}...
--- What a key runs: a command line, or a function.
local type Rhs = string | contracts.KeyFn

--- What `set` takes besides the keys and what they run. See `set`.
local record MapOptions
  mode: Mode | {Mode}
  view: string
  desc: string
  motion: boolean
  linewise: boolean
  --- A motion that lands on the last cell of what it names (`e`): after an
  --- operator, the region takes in that cell.
  inclusive: boolean
  jump: boolean
  repeatable: boolean
  --- The key changes the project in a way that `.` cannot do again (a tap
  --- of the tempo, a suggestion taken): after it, `.` changes nothing and
  --- says so.
  cannot_repeat: boolean
  nowait: boolean
  role: string
  --- The mapping waits for one more key, which its function gets as `ctx.char`.
  char: boolean
  --- The key answers a question on the screen: the key rule leaves it out.
  prompt: boolean
  --- What the key opens takes the keys after it: a prompt, a menu, a
  --- picker or a float. After an operator, such a key drops the operator
  --- and does its own work. A key that runs a command with `opens` and
  --- gives it no argument has it too.
  opens: boolean
  --- False to leave the key out of the insert mode list (`insert_hints`).
  hint: boolean
  --- Where the key goes in the insert mode list: lower first.
  order: number
  --- "operator": the count typed before an operator is its own (`ctx.op_count`).
  count: string
  --- An operator that acts on each member of a selection: the keymap calls
  --- it once for each member, from the last to the first.
  each: boolean
  --- The extension that made the mapping (the one that loads now by default).
  ext: string
  operator: Operator
  object: TextObject
  --- The built-in action that does what the function of the mapping does
  --- (`operator.delete`, `operator.change`, `object.clip`, `edit.paste`,
  --- `macro.record`, `macro.play`, `change.repeat`): the kernel runs it in
  --- place of the function when it can. A mapping with
  --- `macro.record`, typed while a macro records, ends the macro.
  action: string
end

--- Who made a mapping: in a scope, the mapping of the user wins over the
--- mapping of an extension, which wins over the default.
local type Origin = types.Origin

--- A mapping as `set` keeps it: the options, with the keys split
--- (`keys`), its one mode, its scope (a view, or "global"), `norepeat`
--- for `repeatable = false`, its number in the kernel and its origin.
local record Map
  id: integer
  origin: Origin
  lhs: string
  keys: {string}
  rhs: Rhs
  mode: Mode
  scope: string
  desc: string
  motion: boolean
  linewise: boolean
  inclusive: boolean
  jump: boolean
  repeatable: boolean
  norepeat: boolean
  cannot_repeat: boolean
  nowait: boolean
  role: string
  char: boolean
  prompt: boolean
  opens: boolean
  hint: boolean
  order: number
  count: string
  each: boolean
  ext: string
  operator: Operator
  object: TextObject
  action: string
end

--- Where `hint_key` finds the mapping of a key: its mode and its view.
local record HintOptions
  mode: Mode
  view: string
end

--- A test of a mapping (`first`).
local type MapTest = function(map: Map): boolean
--- What `each` calls for each mapping, with its mode, its scope and its joined keys.
local type EachMap = function(map: Map, mode: Mode, scope: string, keys: string)

--- What `all` gives for each mapping: how it is typed, as "key",
--- "motion", "operator", "object", "visual" or "insert".
local record KeyAll
  map: Map
  kind: string
end

--- A key that can come next (`hints`): the key, what it does, and how
--- many longer mappings start with it.
local record Hint
  key: string
  desc: string
  more: integer
end

--- Where an inclusive motion landed, and where the thing there ends.
local record Reach
  at: number
  to: number
end

--- What a change of mode does to the insert. "begin": insert mode
--- starts. "end": the insert stops. "hold": a prompt opens from insert
--- mode and keeps the insert. "resume": that prompt closes and insert
--- mode goes on with the same insert.
local type InsertEdge = types.InsertEdge

--- The payload of `mode.changed`: the mode, the one before, and what the
--- change does to the insert (nil when the insert is not concerned). A
--- view that ends its insert reads `insert == "end"`, not `old == "i"`:
--- a prompt opened from insert mode keeps the insert.
local type ModeChanged = kernel.ModeChanged

--- What belongs to the user, for `paw.shada`: the last search and the registers.
local record UserState
  search: string
  registers: {string: registers.Register}
end

--- An operator that waits for a motion or a text object.
local record Op
  map: Map
  count: integer
  register: string
  key: string
end

--- The last change, which `.` does again: the keys that made it, or for a
--- key of visual mode on a set, the record of the key: its mapping, its
--- counts and register, and the set that it acted on, whose shape `.` puts
--- at the cursor.
local record Change
  keys: {string}
  map: Map
  count: integer
  op_count: integer
  register: string
  set: contracts.Selection
end

--- The command being typed: its keys, the count of edits of the project
--- and of text changes when it began, whether `.` leaves it out, and
--- whether a key of visual mode on a set offered its change to the kernel.
--- A command that opens a picker is held until the picker closes
--- (`held`): then the line that the choice named (`repeat_line`) is the
--- change of `.`.
local record Command
  keys: {string}
  edits: integer
  texts: integer
  norepeat: boolean
  cannot_repeat: boolean
  offered: boolean
  --- The picker that was open when the command began: its keys belong to
  --- that picker.
  float: contracts.Float
  held: boolean
  line: string
  --- The description of the first key that acted: the name of its step.
  label: string
end

--- A mapping that `classic` made, with what it covered in each mode (to put back).
local record Classic
  lhs: string
  rhs: Rhs | boolean
  opts: MapOptions
  modes: {Mode}
  covered: {Mode: Map}
end

--- A group on a leader key: its scope, its prefix as written, its name,
--- and the keys that the prefix is now.
local record LeaderGroup
  scope: string
  prefix: string
  name: string
  keys: string
end

--- The view that has an insert that `Ctrl-o` holds, and what to run when
--- the one command is over.
local record InsertOnce
  view: string
  done: function(boolean)
end

--- What each seat has its own of.
--- The insert that ended last: its undo state, and the key that ended it.
local record LeftInsert
  undo: integer
  key: integer
end

local record Kept
  insert_undo: integer
  insert_hint_at: number
  left_insert: LeftInsert
  insert_held: boolean
  insert_once: InsertOnce
  pending: {string}
  count: integer
  register: string
  op: Op
  awaiting: function(key: string)
  timer: integer
  hint_at: number
  command: Command
  search_text: string
  cannot_repeat: string
end

-- paw/ui.tl and paw/commands.tl name this module's types, so this module
-- declares only the parts of them that it reads.

local record M
  type Mode = Mode
  type Map = Map
  type MapOptions = MapOptions
  type Operator = Operator
  type TextObject = TextObject
  type Rhs = Rhs
  type KeyAll = KeyAll
  type Hint = Hint
  type HintOptions = HintOptions
  type ModeChanged = ModeChanged
  type InsertEdge = InsertEdge
  type UserState = UserState
  type Register = registers.Register
  type Place = marks.Place
  type ProjectPlaces = marks.ProjectPlaces

  --- The mode of the seat: "n", "i", "x" (visual), "o" (after an operator)
  --- or "c". The kernel keeps it, and changes it for the keys of visual
  --- mode that it takes in the arrange view. A read asks `paw.view_state`,
  --- and an assignment is `set_mode`.
  mode: Mode
  --- The text of the last search (`/`).
  search_text: string
  --- The event `mode.changed`: the mode of the keymap of a seat changed. A key that paw's kernel takes in visual mode in the arrange view (`v`, `V`, `Ctrl-v`, `Esc`) gives it at the end of the key's turn. `insert` is `begin` or `end` when an insert starts or stops, and `hold` or `resume` when a prompt opens from insert mode and closes back into it.
  mode_changed: events.Event<kernel.ModeChanged>
  --- `Ctrl-o` in insert mode: run one command of normal mode, then go back to the same insert, which stays one undo step. `Esc` cancels the command. `done` runs when the command is over, and gets true when the insert goes on.
  insert_once: function(?function(boolean))
  --- True in insert mode, and in a prompt that opened from insert mode:
  --- what is done there joins the one undo step of the insert.
  inserting: function(): boolean
  --- A number that goes up at each jump (what goes into a jump list of any
  --- seat), so that a view can tell a jump of the cursor from a step: the
  --- view scrolls to the target of a jump.
  jump_serial: function(): integer
  --- The operator that a motion runs for, while it runs (`paw.cursor`
  --- then keeps to the parts).
  motion_for: Map
  --- Set by an inclusive motion (`e`): the place where it landed (`at`) and
  --- where the thing there ends exactly (`to`), in the beats of the grid.
  reach: Reach
  --- The registers by name.
  registers: {string: registers.Register}
  --- Every mapping by `"<mode> <scope> <lhs>"`, with the extension that
  --- made it. `set`, `operator` and `textobject` put one, and `del`
  --- removes it. The keys go to a table of each mode and scope, which the
  --- keymap reads at each key.
  mappings: registry.Registry<Map>
  --- The names of the prefixes (`group`) by `"<scope> <prefix>"`, with
  --- the extension that gave each one.
  group_registry: registry.Registry<LeaderGroup>

  setreg: function(value: registers.Register, name?: string, yank?: boolean)
  getreg: function(name?: string): registers.Register
  record: function(name: string)
  recording: function(): string
  play: function(name: string, n?: integer)
  macro: function(name: string): string, string
  push_jump: function(from?: marks.Place)
  jump: function(n: integer)
  change: function(n: integer)
  changes: function(view?: string): marks.Places
  jumps: function(view?: string): {marks.Place}
  goto_mark: function(name: string)
  --- The grid of the focused view, or nil when it has none.
  grid: function(): contracts.Grid
  set_auto: function(name: string, place: marks.Place)
  auto: function(name: string): marks.Place
  shada_project: function(): marks.ProjectPlaces
  shada_set_project: function(data: marks.ProjectPlaces)
  scopes: function(): {string}
  view_scopes: function(): {string}

  metamethod __call: function(M, lhs: string, rhs: Rhs, opts?: MapOptions)
end

M.mode_changed = kernel.mode_changed
M.registers = registers.registers

-- The registers and macros (paw/keymap/registers.tl).
M.setreg, M.getreg = registers.setreg, registers.getreg
M.record, M.recording, M.play = registers.record, registers.recording, registers.play
M.macro = registers.macro

-- The marks and the lists of places (paw/keymap/marks.tl).
M.push_jump, M.jump, M.change, M.changes = marks.push_jump, marks.jump, marks.change, marks.changes
M.jumps, M.grid = marks.jumps, marks.grid
M.jump_serial = api.jump_serial
M.goto_mark, M.set_auto, M.auto = marks.goto_mark, marks.set_auto, marks.auto
M.shada_project, M.shada_set_project = marks.shada_project, marks.shada_set_project

local opt = options.opt

-- Each seat's own: two people can be half way through two commands, in
-- two modes. (The kernel keeps the registers and the change that `.` does
-- again, and the marks keep theirs in their module.)
local pending: {string} = {} -- keys typed so far of an unfinished sequence
local count: integer -- number typed before the sequence
local register: string -- register named with `"x` for the next command
local op: Op -- the operator waiting for a motion
local awaiting: function(key: string) -- takes the next key, whatever it is
local timer: integer
local hint_at: number -- when to start listing the keys that can follow
local command: Command = {} -- the command being typed
--- The name of the step of the last change that `.` cannot repeat, which
--- cleared the change of `.`: what `.` says then.
local cannot_repeat: string
--- The undo state current when insert mode began. What is done from then
--- until insert mode ends (the clip `i` made, the notes drawn into it) is
--- one undo step, as an insert is in Vim: the steps after the first join it.
local insert_undo: integer
--- When insert mode's keys show, in a view that lists them.
local insert_hint_at: number
local left_insert: LeftInsert
--- True while a prompt that opened from insert mode is open: the insert
--- goes on after the prompt closes.
local insert_held = false
--- Set while `Ctrl-o` runs one command of normal mode over a held insert:
--- the view that has the insert, and what to run when the command is done.
local insert_once: InsertOnce

paw.seats.keep(
  "keymap",
  function(): Kept
    return {
      insert_undo = insert_undo,
      insert_hint_at = insert_hint_at,
      left_insert = left_insert,
      insert_held = insert_held,
      insert_once = insert_once,
      pending = pending,
      count = count,
      register = register,
      op = op,
      awaiting = awaiting,
      timer = timer,
      hint_at = hint_at,
      command = command,
      search_text = M.search_text,
      cannot_repeat = cannot_repeat,
    }
  end,
  function(k: Kept)
    pending, count, register, op, awaiting = k.pending, k.count, k.register, k.op, k.awaiting
    timer, hint_at, command = k.timer, k.hint_at, k.command
    M.search_text, cannot_repeat = k.search_text, k.cannot_repeat
    insert_undo, insert_hint_at, left_insert = k.insert_undo, k.insert_hint_at, k.left_insert
    insert_held, insert_once = k.insert_held, k.insert_once
  end,
  function(): Kept return {pending = {}, command = {}, insert_held = false} end
)

local replaying = false -- `.` is running: its keys are not a new change
local depth = 0 -- how many replays (macros, `.`) are running inside each other

-- A one-field read of the project: the count of its edits, on each key.
local project_field = api.project_get as function(key: string): integer
--- The redraw that a half-typed key of `seat` asks for after the delay
--- of its hint: the frame lists the keys that can follow. Keys that ran
--- before the hint was due ask for no frame.
local function redraw_hint_of(seat: integer): function()
  return function()
    if paw.seats.within(seat, function(): boolean return hint_at ~= nil and api.now() >= hint_at end) then
      api.ui_redraw()
    end
  end
end

local function edits(): integer
  return project_field("edits")
end

--- A leader option as a key: a space (the default leader) is `<Space>`.
local function leader_key(value: string): string
  return value == " " and "<Space>" or value
end

local function localleader_key(): string
  return leader_key(opt.localleader)
end

local function leader_name(): string
  return leader_key(opt.leader)
end

--- Write `<leader>` and `<localleader>` as the keys the options name.
function M.expand(lhs: string): string
  return (lhs:gsub("<[Ll]ocal[Ll]eader>", localleader_key):gsub("<[Ll]eader>", leader_name))
end

--- Split `gg<C-x>` into { "g", "g", "<C-x>" }.
local function split(text: string): {string}
  local keys: {string} = {}
  local pos = 1
  while pos <= #text do
    -- A key with modifiers may be a punctuation mark: `<C-]>`.
    local special = text:match("^<[%w%-]+>", pos) or text:match("^<[%a%-]-%a%-[^%w%s>]>", pos)
    local key = special or text:match("^[%z\1-\127\194-\244][\128-\191]*", pos)
    -- A space is the Space key, as the keyboard sends it: `paw.keymap.set(" z", ...)`.
    keys[#keys + 1] = key == " " and "<Space>" or key
    pos = pos + #key
  end
  return keys
end

--- Split `gg<C-x>` into { "g", "g", "<C-x>" }, and expand `<leader>` and `<localleader>`.
function M.parse(lhs: string): {string}
  return split(M.expand(lhs))
end

--- The names of special keys as the docs write them in prose (`spoken`).
local spoken_names: {string: string} = {
  CR = "Enter",
  Enter = "Enter",
  Return = "Enter",
  Space = "Space",
  Esc = "Esc",
  BS = "Backspace",
  Del = "Delete",
  Tab = "Tab",
  lt = "<",
  Bar = "|",
  Bslash = "\\",
  Up = "Up",
  Down = "Down",
  Left = "Left",
  Right = "Right",
  Home = "Home",
  End = "End",
  PageUp = "PageUp",
  PageDown = "PageDown",
}
local spoken_modifiers: {string: string} = {C = "Ctrl", A = "Alt", M = "Alt", S = "Shift", D = "Super"}

--- The keys of `keys`: an `lhs` is parsed, a list is taken as it is.
local function key_list(keys: string | {string}): {string}
  if keys is string then
    return M.parse(keys)
  end
  return keys
end

--- Keys as the pages of the docs write them in prose: `<A-h>` is `Alt-h`,
--- `<C-w>o` is `Ctrl-w o`, `<CR>` is `Enter`. `:help` finds a tag by it.
--- The screen shows keys with `human`.
function M.spoken(keys: string | {string}): string
  local out: {string} = {}
  local prev_word = false
  for i, key in ipairs(key_list(keys)) do
    local inner = key:match("^<(.+)>$")
    local text, word = key, false
    if inner then
      local mods = ""
      while inner:match("^%a%-.") do
        local m = inner:sub(1, 1):upper()
        mods = mods .. (spoken_modifiers[m] or m) .. "-"
        inner = inner:sub(3)
      end
      text = mods .. (spoken_names[inner] or inner)
      word = mods ~= "" or #text > 1
    end
    if i > 1 and (word or prev_word) then
      out[#out + 1] = " "
    end
    out[#out + 1] = text
    prev_word = word
  end
  return table.concat(out)
end

--- The one name of each special key in Vim notation, by its name in lower case.
local vim_names: {string: string} = {
  cr = "CR",
  enter = "CR",
  ["return"] = "CR",
  space = "Space",
  esc = "Esc",
  bs = "BS",
  backspace = "BS",
  del = "Del",
  delete = "Del",
  tab = "Tab",
  up = "Up",
  down = "Down",
  left = "Left",
  right = "Right",
  home = "Home",
  ["end"] = "End",
  pageup = "PageUp",
  pagedown = "PageDown",
  insert = "Insert",
}
--- The keys in angle brackets that are one plain character on the screen.
local plain_names: {string: string} = {lt = "<", bar = "|", bslash = "\\"}

--- One key in Vim notation: `<c-W>` is `<C-W>`, `<M-k>` is `<A-k>`, `<Enter>` is `<CR>`.
local function vim_key(key: string): string
  local inner = key:match("^<(.+)>$")
  if not inner then
    return key
  end
  local mods = ""
  while inner:match("^%a%-.") do
    local m = inner:sub(1, 1):upper()
    mods = mods .. (m == "M" and "A" or m) .. "-"
    inner = inner:sub(3)
  end
  local lower = inner:lower()
  if mods == "" and plain_names[lower] then
    return plain_names[lower]
  end
  local name = vim_names[lower] or (lower:match("^f%d+$") and inner:upper()) or inner
  return "<" .. mods .. name .. ">"
end

--- Keys as the screen shows them, in Vim notation: `<leader>mm` is
--- `<Space>mm` (the key that `paw.opt.leader` names), `<c-w>o` is `<C-w>o`,
--- `<Enter>` is `<CR>`, `<M-k>` is `<A-k>`, `<lt>` is `<`. Takes an `lhs`
--- or a list of keys. `hint_key` gives the keys that run an action now.
function M.human(keys: string | {string}): string
  local out: {string} = {}
  for i, key in ipairs(key_list(keys)) do
    out[i] = vim_key(key)
  end
  return table.concat(out)
end

-- The mapping table -------------------------------------------------------------

--- The mappings that the kernel has, by their numbers. The kernel keeps
--- the keys of each mapping, its mode, its scope and its origin, and finds
--- the mapping of typed keys (crates/paw-core/src/keymap.rs): in a scope,
--- the mapping of the user wins over the mapping of an extension, which
--- wins over the default.
local by_id: {integer: Map} = {}

--- The change that `.` does again, which the kernel keeps for the seat.
local function last_change(): Change
  local kept = api.change_get()
  if not kept then
    return nil
  elseif kept.kind == "keys" then
    return {keys = kept.keys}
  end
  local map = by_id[kept.binding]
  return map
    and {
      map = map,
      count = kept.count,
      op_count = kept.op_count,
      register = kept.register,
      set = kept.set as contracts.Selection,
    }
end

--- Make `change` the change that `.` does again.
local function keep_change(change: Change)
  cannot_repeat = nil
  if change.map then
    api.change_set(
      {
        kind = "set",
        binding = change.map.id,
        count = change.count,
        op_count = change.op_count,
        register = change.register,
        set = change.set as types.Meta,
      }
    )
  else
    api.change_set({kind = "keys", keys = change.keys})
  end
end
local last_id = 0
--- Goes up at each change of the mappings or the leaders: the lists made
--- from the kernel's (`maps_of`, `M.groups`) stay until it moves.
local revision = 0
local listed: {string: {Map}} = {}
local listed_at = -1
local groups_of: {string: {string: string}}
local groups_at = -1

--- The origin of a mapping with no extension: the defaults while the
--- runtime starts (`defaults_done`), then the user's. `classic` makes
--- defaults at any time.
local origin_now: Origin = "default"
local forced_origin: Origin

--- `mode` as the kernel names it.
local function kernel_mode(mode: string): types.Mode
  return mode as types.Mode
end

--- The keys of `lhs` as written: a key each, with `<leader>` and
--- `<localleader>` as they are, which the kernel writes as the keys that
--- the options name.
local function written(lhs: string): {string}
  return split(lhs)
end

--- The command line that the kernel can run for `map` with no call into
--- Lua: a command with no key to wait for, which `.` and a count treat as
--- any key.
local function plain_command(map: Map): string
  local rhs = map.rhs
  if not (rhs is string) or map.char or map.operator or map.object then
    return nil
  end
  return rhs
end

--- What `map` is in the grammar of keys, for the kernel: an operator
--- waits there for its motion or text object.
local function grammar_of(map: Map): types.Grammar
  if map.operator and not map.char then
    return "operator"
  elseif map.object then
    return "object"
  elseif map.motion then
    return "motion"
  end
  return "key"
end

--- How `map` joins the dot repeat and the undo steps: a key that `.`
--- does not repeat (`.`, `@a`) leaves the step to the keys that it runs.
local function joins_of(map: Map): types.Joins
  if map.norepeat then
    return {repeats = "ignore", undo = "inherit"}
  end
  return {repeats = "atom", undo = "own"}
end

--- Give the kernel the mapping of each origin at `key` of `M.mappings`:
--- the one nearest the top of the entries of its origin.
local function sync(key: string)
  local mode, scope, lhs = key:match("^(%S+) (%S+) (.*)$")
  local keys = written(lhs)
  local given: {Origin: boolean} = {}
  for _, map in ipairs(M.mappings:stack(key)) do
    if not given[map.origin] then
      given[map.origin] = true
      by_id[map.id] = map
      if map.lhs:lower():find("leader>", 1, true) then
        map.keys = M.parse(map.lhs)
      end
      local log = not map.norepeat and "key " .. M.human(map.lhs) .. (map.desc and " (" .. map.desc .. ")" or "") or nil
      api.keymap_put(
        kernel_mode(mode),
        scope,
        map.origin,
        {
          id = map.id,
          keys = keys,
          command = plain_command(map) or map.action,
          jump = map.jump,
          desc = map.desc,
          log = log,
          grammar = grammar_of(map),
          linewise = map.linewise,
          inclusive = map.inclusive,
          joins = joins_of(map),
        }
      )
    end
  end
  for _, origin in ipairs({"default", "extension", "user"} as {Origin}) do
    if not given[origin] then
      api.keymap_remove(kernel_mode(mode), scope, origin, keys)
    end
  end
  revision = revision + 1
end

--- The mapping of `mode` in `scope` with the joined keys `keys`, if any.
local function mapped(mode: Mode, scope: string, keys: string): Map
  local id = api.keymap_get(kernel_mode(mode), scope, keys)
  return id and by_id[id]
end

--- The mappings of `mode` in `scope` that win in their place, in no order.
--- The list stays until the mappings change: do not change it.
local function maps_of(mode: Mode, scope: string): {Map}
  if listed_at ~= revision then
    listed, listed_at = {}, revision
  end
  local name = (mode as string) .. " " .. scope
  local list = listed[name]
  if not list then
    list = {}
    for _, id in ipairs(api.keymap_ids(kernel_mode(mode), scope)) do
      list[#list + 1] = by_id[id]
    end
    listed[name] = list
  end
  return list
end

--- Call `fn(map, mode, scope)` for each mapping, in no order.
local function each_map(fn: EachMap)
  for _, id in ipairs(api.keymap_ids()) do
    local map = by_id[id]
    if map then
      fn(map, map.mode, map.scope, table.concat(map.keys))
    end
  end
end

--- The key of a mapping in `M.mappings`.
local function key_of(map: Map): string
  return (map.mode as string) .. " " .. map.scope .. " " .. map.lhs
end

M.mappings = registry.new(
  "keys",
  "keys",
  {
    label = function(_: string, map: Map): string
      return map.lhs .. " (" .. (map.mode as string) .. (map.scope ~= "global" and ", " .. map.scope or "") .. ")"
    end,
    changed = function(key: string, _: Map, old: Map)
      if old then
        by_id[old.id] = nil
      end
      sync(key)
    end,
  }
)

--- Remove `map` from `M.mappings`, on top or below another mapping.
local function drop(map: Map)
  local key = key_of(map)
  M.mappings:remove_value(key, map)
  by_id[map.id] = nil
  sync(key)
end

M.group_registry = registry.new(
  "key_groups",
  "key groups",
  {
    label = function(_: string, g: LeaderGroup): string return g.prefix end,
    changed = function(_: string, g: LeaderGroup, old: LeaderGroup)
      if old then
        api.keymap_group(old.scope, written(old.prefix), nil)
      end
      if g then
        g.keys = table.concat(M.parse(g.prefix))
        api.keymap_group(g.scope, written(g.prefix), g.name)
      end
      revision = revision + 1
    end,
  }
)

--- The modes a mapping goes in: `opts.mode` (one or a list), else `default`.
--- "v" is "x".
local function modes_of(opts: MapOptions, default: {Mode}): {Mode}
  local given = opts.mode
  local list: {Mode}
  if given is {Mode} then
    list = given
  elseif given then
    list = {given}
  else
    list = default
  end
  local out: {Mode} = {}
  for i, mode in ipairs(list) do
    out[i] = mode == "v" and "x" or mode
  end
  return out
end

--- The last mapping that paw or an extension made at each key of
--- `M.mappings`. It stays when the user maps the keys again or removes
--- them, so that `hint_key` finds the keys that the user gave its action.
local made_by_paw: {string: Map} = {}

--- Make the mapping of `lhs` in each of `modes`, with the options of `opts`.
local function define(lhs: string, rhs: Rhs, opts: MapOptions, modes: {Mode}, operator: Operator, object: TextObject)
  local scope = opts.view or "global"
  local keys = M.parse(lhs)
  local ext = opts.ext or paw.commands.owner()
  local origin: Origin = forced_origin or (ext and "extension") or origin_now
  for _, mode in ipairs(modes) do
    last_id = last_id + 1
    local key = (mode as string) .. " " .. scope .. " " .. lhs
    local map: Map = {
      id = last_id,
      origin = origin,
      lhs = lhs,
      keys = keys,
      rhs = rhs,
      mode = mode,
      scope = scope,
      desc = opts.desc,
      motion = opts.motion,
      linewise = opts.linewise,
      inclusive = opts.inclusive,
      jump = opts.jump,
      repeatable = opts.repeatable,
      norepeat = opts.repeatable == false,
      cannot_repeat = opts.cannot_repeat,
      nowait = opts.nowait,
      role = opts.role,
      char = opts.char,
      prompt = opts.prompt,
      opens = opts.opens,
      hint = opts.hint,
      order = opts.order,
      count = opts.count,
      each = opts.each,
      ext = ext,
      operator = operator,
      object = object,
      action = opts.action,
    }
    local before = made_by_paw[key]
    if
      not forced_origin and origin == "default" and not ext and before and before.origin == "default" and not before.ext
    then
      error(string.format("paw maps %s twice in mode %s of %s: one map of each key", lhs, mode, scope), 3)
    end
    if origin ~= "user" then
      made_by_paw[key] = map
    end
    M.mappings:put(key, map)
  end
end

--- Map keys.
---   paw.keymap.set("M", "part.mute", { desc = "Mute part" })
---   paw.keymap.set("<leader>mz", function(ctx) ... end, { desc = "Check the mix" })
--- `ctx` has `count`, `register` and, for mappings made with `char = true`,
--- the key typed after the mapping as `char`.
---
--- The options are `mode` (one mode or a list, default "n"), `view` and
--- `desc`. `motion = true` is for a mapping that only moves the cursor.
--- Such a mapping also works in visual mode and after an operator.
---
--- `linewise = true` is for a motion across rows. `inclusive = true` is for
--- a motion that lands on the last cell of a thing (`e`): an operator then
--- takes that cell in. The motion can tell where the thing ends exactly
--- with `paw.keymap.reach = { at = beat, to = beat }`. `jump = true` keeps the
--- position of the cursor for `<C-o>`.
---
--- With `repeatable = false`, `.` does not repeat the mapping and repeats
--- the change before it, as Vim's `.` after `u`: it is for the keys of the
--- undo history. With `cannot_repeat = true`, the key changes the project
--- in a way that `.` cannot do again, so `.` after it changes nothing and
--- says so. `nowait = true` makes a key that also starts longer mappings
--- run at once, without the wait for more keys: the longer mappings cannot
--- be typed where it is mapped, as with Vim's `<nowait>`.
---
--- After an operator, a key that is no motion and no text object drops the
--- operator and does nothing, as in Vim. With `opens = true`, for a key
--- that opens a prompt, a menu, a picker or a float, it drops the operator
--- and then opens it, so that the keys typed after it go there. A key that
--- runs a command with `opens = true` does so too.
---
--- Each key with `role` "second+" or "second-" (the `{` and `}` of a view)
--- does so, so `{` and `}` never wait, and `}}` is two steps. The lists go
--- on `]x` and `[x`, as in Vim (`]q`, `[t`). A key `}x` cannot be typed.
function M.set(lhs: string, rhs: Rhs, opts?: MapOptions)
  opts = opts or {}
  local default: {Mode} = opts.motion and {"n", "x", "o"} or {"n"}
  define(lhs, rhs, opts, modes_of(opts, default), opts.operator, opts.object)
end

--- Give a name to a prefix that only leads to more keys. The hints after it
--- then show `+mix`, not the number of keys after it.
---   paw.keymap.group("<leader>m", "mix")
--- With `opts.view`, the name applies only while that view has focus.
function M.group(prefix: string, name: string, opts?: MapOptions)
  local scope = opts and opts.view or "global"
  M.group_registry:put(scope .. " " .. prefix, {scope = scope, prefix = prefix, name = name})
end

--- Define an operator: `fn(region, ctx)` acts on a region of the focused
--- view. A region has `r0`, `r1` (rows, inclusive), `c0`, `c1` (beats, the
--- end not included) and `kind`: "char" for a stretch of time, "line" for
--- whole rows, "block" for a rectangle.
---   paw.keymap.operator("gl", function(region) ... end, { view = "arrange", desc = "Loop" })
--- With `count = "operator"`, the count typed before the operator is its
--- own, as `ctx.op_count`. It tells how far or how many times: `3gUib` is
--- three steps up over a bar. `ctx.count` is the count of the motion or
--- object alone.
function M.operator(lhs: string, fn: Operator, opts?: MapOptions)
  define(lhs, nil, opts or {}, {"n", "x"}, fn, nil)
end

--- Define a text object: `fn(ctx)` returns a region, or nil when there is
--- nothing of that kind at the cursor.
---   paw.keymap.textobject("ic", function() ... end, { view = "arrange", desc = "The clip" })
function M.textobject(lhs: string, fn: TextObject, opts?: MapOptions)
  define(lhs, nil, opts or {}, {"o", "x"}, nil, fn)
end

--- Remove a mapping: `opts.mode` and `opts.view` as `set` took them.
function M.del(lhs: string, opts?: MapOptions)
  opts = opts or {}
  local mode = (opts.mode or "n") as Mode
  local map = mapped(mode, opts.view or "global", table.concat(M.parse(lhs)))
  if map then
    drop(map)
  end
end

--- Call `fn(map, mode, scope, keys)` for each mapping, in no order, with
--- `keys` joined as `put` takes them. It is `every` without the sort.
function M.each(fn: EachMap)
  each_map(fn)
end

--- Put a mapping back as `map` (a mapping that `every` gave), or remove it
--- with nil. The mapping is found by its mode, scope and joined keys
--- (`table.concat(map.keys)`). An extension that unloads does this with
--- the keys that it mapped.
function M.put(mode: Mode, scope: string, keys: string, map: Map)
  if map then
    M.mappings:put(key_of(map), map)
    return
  end
  local was = mapped(mode, scope, keys)
  if was then
    drop(was)
  end
end

-- The keys as they were before every view kept to one rule (docs/reference/key-rule.md,
-- "The classic keys"), made only with `paw.opt.keys = "classic"`.
local classic: {Classic} = {}

--- Make a classic mapping, keeping what it covers to put back.
local function apply(entry: Classic)
  local opts, rhs = entry.opts, entry.rhs
  local default: {Mode} = (opts.motion or opts.operator ~= nil) and {"n", "x", "o"} or {"n"}
  local scope, keys = opts.view or "global", table.concat(M.parse(entry.lhs))
  entry.modes, entry.covered = modes_of(opts, default), {}
  for _, mode in ipairs(entry.modes) do
    entry.covered[mode] = mapped(mode, scope, keys)
    if rhs == false and entry.covered[mode] then
      M.put(mode, scope, keys, nil)
    end
  end
  if rhs ~= false then
    forced_origin = "default"
    M.set(entry.lhs, rhs as Rhs, opts)
    forced_origin = nil
  end
end

--- Take a classic mapping away again, putting back what it covered.
local function revert(entry: Classic)
  local scope, keys = entry.opts.view or "global", table.concat(M.parse(entry.lhs))
  for _, mode in ipairs(entry.modes or {}) do
    M.put(mode, scope, keys, nil)
    if entry.covered[mode] then
      M.put(mode, scope, keys, entry.covered[mode])
    end
  end
  entry.modes, entry.covered = nil, nil
end

--- A mapping as it was before the key rule. paw makes it when
--- `paw.opt.keys` is "classic", now or later. It goes over the mapping that
--- the rule gives the same keys. paw removes it again when the option
--- changes back. A false `rhs` removes the keys.
---   paw.keymap.classic("j", "part.volume by=-1", { view = "mixer", desc = "Volume down 1 dB" })
function M.classic(lhs: string, rhs: Rhs | boolean, opts?: MapOptions)
  local entry: Classic = {lhs = lhs, rhs = rhs, opts = opts or {}}
  classic[#classic + 1] = entry
  if opt.keys == "classic" then
    apply(entry)
  end
end

events.on(
  options.changed,
  function(e: options.Changed)
    if e.name ~= "keys" then
      return
    end
    if e.value == "classic" then
      for _, entry in ipairs(classic) do
        apply(entry)
      end
    elseif e.old == "classic" then
      for i = #classic, 1, -1 do
        revert(classic[i])
      end
    end
  end,
  {names = {"keys"}}
)

--- The names given to prefixes with `group`: scope -> keys -> name.
function M.groups(): {string: {string: string}}
  if groups_at ~= revision then
    groups_of, groups_at = api.keymap_groups(), revision
  end
  return groups_of
end

-- What `list` sorts each mapping by, made once for each: the status line
-- lists the mappings on each frame.
local sort_keys: {Map: string} = setmetatable({}, {__mode = "k"})
local function by_keys(a: Map, b: Map): boolean
  local ka, kb = sort_keys[a], sort_keys[b]
  if not ka then
    ka = a.lhs:lower() .. a.lhs
    sort_keys[a] = ka
  end
  if not kb then
    kb = b.lhs:lower() .. b.lhs
    sort_keys[b] = kb
  end
  return ka < kb
end

--- The mappings of `mode` in a view, then the global ones.
--- The scopes of the keys of `view`, from the most specific: the view,
--- the boxes of its surface when it shows one (`paw.surface`), then all
--- views.
local function scope_chain(view?: string): {string}
  if not view then
    return {"global"}
  end
  local surface = paw.surface
  if surface and surface.shows(view) then
    return {view, "surface", "global"}
  end
  return {view, "global"}
end

local function scope_lists(mode: Mode, view: string): {{Map}}
  local out: {{Map}} = {}
  for _, scope in ipairs(scope_chain(view)) do
    out[#out + 1] = maps_of(mode, scope)
  end
  return out
end

--- The first mapping of `mode` (in `view`, then global) that `test(map)`
--- is true for, in the order of `list`, with no list made and sorted.
function M.first(mode: Mode, test: MapTest, view?: string): Map
  for _, maps in ipairs(scope_lists(mode, view)) do
    local best: Map
    for _, map in ipairs(maps) do
      if test(map) and (not best or by_keys(map, best)) then
        best = map
      end
    end
    if best then
      return best
    end
  end
end

--- Mappings that apply in `mode` for `view`, the view's own first.
function M.list(mode: Mode, view?: string): {Map}
  local out: {Map} = {}
  for _, maps in ipairs(scope_lists(mode, view)) do
    local list: {Map} = {}
    for _, map in ipairs(maps) do
      list[#list + 1] = map
    end
    table.sort(list, by_keys)
    for _, map in ipairs(list) do
      out[#out + 1] = map
    end
  end
  return out
end

--- Every mapping in every mode and scope, sorted by scope, mode and keys.
--- What checks the key rules walks (`tests/keys_constitution.lua`).
function M.every(): {Map}
  local out: {Map} = {}
  each_map(function(map: Map) out[#out + 1] = map end)
  table.sort(
    out,
    function(a: Map, b: Map): boolean
      if a.scope ~= b.scope then
        return a.scope < b.scope
      end
      if a.mode ~= b.mode then
        return (a.mode as string) < (b.mode as string)
      end
      return a.lhs < b.lhs
    end
  )
  return out
end

--- True if a mapping with the same keys and scope is also made in `mode`.
function M.has(mode: Mode, map: Map): boolean
  return mapped(mode, map.scope, table.concat(map.keys)) ~= nil
end

--- True when `a` and `b` run the same thing: one command, one function,
--- one operator or one text object.
local function same_action(a: Map, b: Map): boolean
  if a.operator or b.operator then
    return a.operator == b.operator
  elseif a.object or b.object then
    return a.object == b.object
  end
  return a.rhs ~= nil and a.rhs == b.rhs
end

--- The keys that run now what `lhs` runs as paw or an extension mapped it,
--- in `mode` ("n" when not given) of `view` (the focused view, then all
--- views, when not given). It asks no view for its parts at the cursor
--- (`subscope`): a view can make a hint while it finds them. It is `lhs` until the user maps
--- that action to other keys, or maps other work to `lhs`.
local function key_now(lhs: string, mode: Mode, view: string): string
  local scopes = view and {view, "global"} or M.view_scopes()
  for _, scope in ipairs(scopes) do
    local made = made_by_paw[(mode as string) .. " " .. scope .. " " .. lhs]
    if made then
      local now = mapped(mode, scope, table.concat(M.parse(lhs)))
      if now and same_action(now, made) then
        return lhs
      end
      for _, map in ipairs(maps_of(mode, scope)) do
        if map.origin == "user" and same_action(map, made) then
          return map.lhs
        end
      end
      return lhs
    end
  end
  return lhs
end

--- A key as a hint on the screen shows it (`human`): the keys that run
--- now what `lhs` runs by default. When the user maps the action of
--- `<leader>mm` to `<leader>x`, `hint_key("<leader>mm")` is `<Space>x`.
--- `opts.mode` is the mode ("n" when not given), `opts.view` the scope of
--- the mapping (else the focused view, then all views).
function M.hint_key(lhs: string, opts?: HintOptions): string
  return M.human(key_now(lhs, opts and opts.mode or "n", opts and opts.view))
end

--- Where paw finds mappings, first to last. First comes the part of the
--- focused view that has the cursor, if the view has such parts
--- (`view:subscope()`). For example, "arrange.lane" on an automation lane
--- row, or a list of parts, the first part first. Then comes the view,
--- then all views.
function M.scopes(): {string}
  local name = paw.ui.focused
  local view = name and paw.ui.views:get(name)
  local out: {string} = {}
  if view and view.subscope then
    local ok, sub = pcall(view.subscope, view) as (boolean, string | {string})
    if ok and sub is {string} then
      for _, s in ipairs(sub) do
        out[#out + 1] = s
      end
    elseif ok and sub then
      out[#out + 1] = sub as string
    end
  end
  for _, s in ipairs(M.view_scopes()) do
    out[#out + 1] = s
  end
  return out
end

--- The scopes of `scopes()` without the part of the view at the cursor:
--- the focused view, the boxes of its surface when it shows one, then all
--- views.
function M.view_scopes(): {string}
  return scope_chain(paw.ui.focused)
end

--- Every mapping that can be typed while `view` has focus, each once:
--- normal mode, then what only a selection, an operator or insert mode
--- takes. Each comes with `kind`: "key", "motion", "operator", "object",
--- "visual" or "insert".
function M.all(view: string): {KeyAll}
  local out: {KeyAll} = {}
  local shadowed: {string: boolean} = {} -- mode .. keys the part of the view takes over
  -- A part of the view the cursor is in comes first: its keys win.
  if view == paw.ui.focused then
    local sub = M.scopes()
    for i = 1, #sub - #M.view_scopes() do
      for _, mode in ipairs({"n", "x", "i"} as {Mode}) do
        local list: {Map} = {}
        for _, map in ipairs(maps_of(mode, sub[i])) do
          list[#list + 1] = map
        end
        table.sort(list, function(a: Map, b: Map): boolean return a.lhs:lower() .. a.lhs < b.lhs:lower() .. b.lhs end)
        for _, map in ipairs(list) do
          local id = mode .. table.concat(map.keys)
          if not shadowed[id] and (mode ~= "x" or not M.has("n", map)) then
            local kind = mode == "x" and "visual" or mode == "i" and "insert" or map.motion and "motion" or "key"
            out[#out + 1] = {map = map, kind = kind}
          end
          shadowed[id] = true
        end
      end
    end
  end
  for _, map in ipairs(M.list("n", view)) do
    if not shadowed["n" .. table.concat(map.keys)] then
      out[#out + 1] = {map = map, kind = map.operator and "operator" or map.motion and "motion" or "key"}
    end
  end
  for _, map in ipairs(M.list("x", view)) do
    if not shadowed["x" .. table.concat(map.keys)] and not map.motion and not map.object and not M.has("n", map) then
      out[#out + 1] = {map = map, kind = "visual"}
    end
  end
  for _, map in ipairs(M.list("o", view)) do
    if map.object then
      out[#out + 1] = {map = map, kind = "object"}
    end
  end
  for _, map in ipairs(M.list("i", view)) do
    if not shadowed["i" .. table.concat(map.keys)] then
      out[#out + 1] = {map = map, kind = "insert"}
    end
  end
  return out
end

-- Modes and the selection ----------------------------------------------------------

local grid = marks.grid

local function stop_timer()
  if timer then
    api.timer_stop(timer)
    timer = nil
  end
end

-- What the key being handled did, for the frame after it (`dispatch`): nil
-- when nothing yet, true when it only changed what waits for the next key
-- (the keys typed so far, a count, a register, an operator), false when it
-- did more. A key that only waits draws the lines that show the keys, not
-- the views (`lines_show_waiting`).
local only_waits: boolean

--- The key acted: its frame draws the whole screen.
local function acted()
  only_waits = false
end

--- The key changed only what waits for the next key, unless it acted before.
local function waited()
  if only_waits == nil then
    only_waits = true
  end
end

--- True when the screen shows a change of what waits on its lines only
--- (the keymap decides the frame of a key, so it asks the screen here):
--- no list of the keys that can follow is up (`hint_up`), no title bar of
--- a window shows the status line's sections, and when the mode changed
--- between normal and an operator (`mode_before`), no view on the screen
--- draws that change (`View.operator_shown`).
local function lines_show_waiting(mode_before: Mode, hint_up: boolean): boolean
  if hint_up then
    return false
  end
  local status = paw.statusline
  if status and (status.winbar(paw.ui.focused, true) or status.winbar(paw.ui.focused, false)) then
    return false
  end
  if M.mode ~= mode_before then
    for _, r in ipairs(paw.ui.rects or {}) do
      local view = paw.ui.views:get(r.name)
      if view and view.operator_shown and view:operator_shown() then
        return false
      end
    end
  end
  return true
end

local key_serial = 0 -- counts the keys handled: what one key did together

--- Set the automatic marks `first` and `last` (`[` and `]`, `<` and `>`)
--- to beats `c0` and `c1`, in a view whose columns are beats of the
--- timeline. The project does not keep them.
local function remember(first: string, last: string, c0: number, c1: number)
  local g = grid()
  if not (g and g.time and c0) then
    return
  end
  local part = g.part and g.part()
  local origin = g.origin and g.origin() or 0
  marks.set_auto(first, {beat = origin + math.min(c0, c1 or c0), part = part})
  if last then
    marks.set_auto(last, {beat = origin + math.max(c0, c1 or c0), part = part})
  end
end

--- What the change from `old` to `mode` does to the insert. A prompt
--- ("c") opened from insert mode holds the insert, as Ctrl-o `:` does in
--- Vim, and gives it back when it closes into insert mode.
local function insert_edge(old: Mode, mode: Mode): InsertEdge
  if mode == "i" then
    return insert_held and "resume" or "begin"
  elseif old == "i" then
    return (mode == "c" or insert_once ~= nil) and "hold" or "end"
  elseif insert_once then
    return nil
  elseif insert_held then
    return "end"
  end
  return nil
end

--- True in insert mode, and in a prompt that holds an insert.
function M.inserting(): boolean
  return M.mode == "i" or insert_held
end

--- Change mode, and say so (`mode.changed`), but ask for no frame. True
--- when the mode changed. A selection stays open through a prompt asked
--- from visual mode, and closes when the prompt does not give back visual
--- mode.
local function change_mode(mode: Mode): boolean
  if mode == "v" then
    mode = "x"
  end
  local old = M.mode
  if (old == "x" or old == "c") and mode ~= "x" and mode ~= "c" then
    local g = grid()
    local row, col: number, number
    if g then
      row, col = g.get()
    end
    local fixed = selection.close(row, col)
    if fixed then
      remember("<", ">", fixed, col)
    end
  end
  if mode == old then
    return false
  end
  local edge = insert_edge(old, mode)
  if edge or not insert_once then
    insert_held = edge == "hold"
  end
  if mode == "i" then
    insert_once = nil
  end
  if edge == "begin" then
    insert_undo = api.undo_current()
    -- Insert mode that hands over to another view's in the same key (the
    -- arrange view's `m` then Enter: the piano roll) is one insert still.
    if left_insert and left_insert.key == key_serial then
      insert_undo = left_insert.undo
    end
  end
  if mode == "i" then
    -- A view whose insert mode is a choice of keys lists them after a moment.
    local view = paw.ui.views:get(paw.ui.focused)
    if view and view.insert_hints then
      insert_hint_at = api.now() + opt.hint_delay
      paw.defer(api.ui_redraw, opt.hint_delay + 1)
    end
  end
  view_state.set_mode(kernel_mode(mode))
  events.emit(
    M.mode_changed, {seat = paw.seats.current, mode = kernel_mode(mode), old = kernel_mode(old), insert = edge}
  )
  if edge == "end" then
    local g = grid()
    if g then
      local _, col = g.get()
      remember("^", nil, col, nil)
    end
    left_insert = {undo = insert_undo, key = key_serial}
    insert_undo = nil
  end
  return true
end

--- Change mode. When visual mode stops, the selection closes. `gv` opens it again.
function M.set_mode(mode: Mode)
  if change_mode(mode) then
    api.ui_redraw()
  end
end

-- Drop what waits for the next key, and leave the mode of an operator.
local function clear()
  pending, count, register, awaiting, hint_at = {}, nil, nil, nil, nil
  stop_timer()
  if op then
    op = nil
    change_mode("n")
  end
end

local function reset()
  clear()
  api.ui_redraw()
end

local region = selection.region

--- The row a region starts on: rows count downwards in most views, upwards
--- (`grid.down = -1`) in the piano roll.
local function first_row(g: Grid, reg: Region): number
  return g.down == -1 and reg.r1 or reg.r0
end

--- Start a selection from the cursor: "v" a range of time, "V" whole rows,
--- "b" a rectangle. The same kind again stops visual mode. In a set of
--- ranges with no range that grows, a new range starts at the cursor. In a
--- set of objects, visual mode stops.
function M.visual_start(kind: string)
  local g = grid()
  if not g then
    return paw.notify("nothing to select in this view", "warn")
  end
  if M.mode == "x" and selection.get() then
    local growing = selection.growing()
    if growing == kind or (not growing and selection.get().family == "objects") then
      return M.set_mode("n")
    end
    selection.start(kind)
    return
  end
  selection.start(kind)
  M.set_mode("x")
end

--- Open the last selection again. Gives the selection and how many of its
--- things are gone.
function M.visual_restore(): contracts.Selection, integer
  local sel, gone = selection.restore()
  if sel then
    M.set_mode("x")
  end
  return sel, gone
end

--- Swap the cursor with the selection's other end.
function M.visual_swap()
  selection.swap()
end

-- Search ----------------------------------------------------------------------

--- Move to the next (`dir` 1) or previous (-1) thing in the focused view that
--- matches the last search. Views say what matches through `grid.search`.
function M.search_next(dir: integer, n?: integer)
  local g = grid()
  if not (g and g.search) then
    return
  end
  if not M.search_text then
    return paw.notify("nothing searched for yet: `/`", "warn")
  end
  local hits = g.search(M.search_text)
  if #hits == 0 then
    return paw.notify("nothing matches `" .. M.search_text .. "`", "warn")
  end
  table.sort(
    hits,
    function(a: contracts.GridHit, b: contracts.GridHit): boolean
      if a.col ~= b.col then
        return a.col < b.col
      end
      return a.row < b.row
    end
  )
  local row, col = g.get()
  for _ = 1, n or 1 do
    local found: contracts.GridHit
    if dir > 0 then
      for _, hit in ipairs(hits) do
        if hit.col > col + 1e-9 or (math.abs(hit.col - col) < 1e-9 and hit.row > row) then
          found = hit
          break
        end
      end
      found = found or hits[1]
    else
      for i = #hits, 1, -1 do
        local hit = hits[i]
        if hit.col < col - 1e-9 or (math.abs(hit.col - col) < 1e-9 and hit.row < row) then
          found = hit
          break
        end
      end
      found = found or hits[#hits]
    end
    row, col = found.row, found.col
  end
  g.set(row, col)
end

--- Search the focused view for `text`, forward (`dir` 1) or back (-1).
function M.search(text: string, dir?: integer)
  M.search_text = text
  M.search_next(dir or 1)
end

--- What belongs to the user, for `paw.shada`: the last search and the
--- registers (as a table of registers by name).
function M.shada_user(): UserState
  return {search = M.search_text, registers = api.register_all() as {string: registers.Register}}
end

--- Put back what `shada_user` gave.
function M.shada_set_user(data: UserState)
  if type(data.search) == "string" then
    M.search_text = data.search
  end
  for name, value in pairs(data.registers or {}) do
    if api.register_get(name) == nil then
      api.register_put(name, value as types.Meta)
    end
  end
end

-- Running mappings --------------------------------------------------------------

--- Describe the undo step a key makes by its description. A key typed
--- (not one a macro or a mapping plays) first takes back the name of a
--- key before it that changed nothing: `3G` then `dd` is the delete.
local function label(text: string)
  if depth == 0 then
    api.undo_label(nil)
  end
  -- A key of insert mode is one of many that make the step, so its
  -- description does not name the step: the words of the step do.
  if text and not M.inserting() then
    api.undo_describe(text)
  end
end

local function exec(map: Map, ctx: Context, motion?: boolean)
  -- The key's description names the undo step it makes. Keys that replay
  -- others (`.`, `@a`) leave the name to what they replay, and an
  -- operator's motion to the operator.
  if not map.norepeat and not motion then
    label(map.desc)
    command.label = command.label or map.desc
    -- The flight recorder keeps each key that acts, for a log of what led
    -- to a crash. The file leaves it out (it is `debug`), as each motion.
    api.log("key " .. M.human(map.lhs) .. (map.desc and " (" .. map.desc .. ")" or ""), "debug")
  end
  local rhs = map.rhs
  if rhs is string then
    paw.commands.exec(rhs, ctx as contracts.CommandContext)
  elseif rhs then
    paw.limit.named("the key " .. M.human(map.lhs) .. (map.desc and " (" .. map.desc .. ")" or ""), rhs, ctx)
  end
end

local function times(a: integer, b: integer): integer
  if a or b then
    return (a or 1) * (b or 1)
  end
end

--- The name of the undo step of an operator on `sel`: its description,
--- with the count of members when there are more than one
--- (`Delete 5 clips`).
local function step_name(map: Map, sel: contracts.Selection): string
  if not map.desc or #sel.members < 2 then
    return map.desc
  end
  return map.desc .. " " .. selection.count_words(sel)
end

--- Run the operator of `map` on `sel`: once with the set, or with `each`
--- once for each member, from the last to the first. All of it is one undo
--- step. An error at member N stops the operator there: the members after
--- N in that order (N+1 to the last) stay changed, in the same undo step.
--- An operator without `each` that reads a field of the old region on the
--- set (`r0`, `c0`, `clips`...) gets an error that says so.
local function apply_operator(map: Map, sel: contracts.Selection, ctx: Context)
  ctx.selection = sel
  if not map.each then
    return map.operator(selection.guarded(sel), ctx)
  end
  local fn = map.operator as function(region: Region, ctx?: Context)
  selection.each(sel, function(r: Region, member: contracts.Member) ctx.member = member; fn(r, ctx) end)
end

--- The selection that a text object names: its things, or its region.
local function object_selection(reg: Region, refs: {contracts.ObjectRef}): contracts.Selection
  local things = refs and #refs > 0 and selection.objects(refs[1].kind, refs)
  return things or (reg and selection.ranges({reg}))
end

-- A motion or a text object for the operator that was waiting for one.
local function run_for_operator(map: Map, ctx: Context, g: Grid)
  local o = op
  op = nil
  M.set_mode("n")
  label(o.map.desc)
  if o.map.count == "operator" then
    ctx.op_count, ctx.register = o.count, o.register
  else
    ctx.count, ctx.register = times(o.count, ctx.count), o.register
  end
  local r, c = g.get()
  local reg: Region
  local refs: {contracts.ObjectRef}
  if map.object then
    reg, refs = map.object(ctx)
  else
    -- The motion knows it moves for an operator (`paw.cursor` then
    -- keeps to the parts).
    M.motion_for = o.map
    M.reach = nil
    local ok, err = pcall(exec, map, ctx, true) as (boolean, string)
    M.motion_for = nil
    if not ok then
      error(err, 0)
    end
    local r2, c2 = g.get()
    local reach = map.inclusive and M.reach and M.reach.at == c2 and M.reach or nil
    if not (map.linewise or reach) and r == r2 and c == c2 then
      return
    end
    reg = region(r, c, r2, c2, map.linewise and "line" or "char")
    if map.inclusive then
      reg.c1 = math.max(reg.c1, reach and reach.to or g.cell and g.cell(c2) or c2 + g.step())
    end
  end
  local sel = object_selection(reg, refs)
  if not sel then
    return
  end
  reg = sel.members[1].region
  -- The cursor ends up where the region starts.
  if reg.kind == "line" then
    g.set(first_row(g, reg), c)
  else
    g.set(r, reg.c0)
  end
  local span = selection.span(sel)
  remember("[", "]", span.c0, span.c1)
  label(step_name(o.map, sel))
  apply_operator(o.map, sel, ctx)
end

-- An operator: on the selection in visual mode, else it waits for a motion.
local function run_operator(map: Map, ctx: Context, g: Grid)
  if M.mode == "x" then
    local sel = selection.get()
    local _, col = g.get()
    M.set_mode("n")
    if not sel then
      return
    end
    label(step_name(map, sel))
    if map.count == "operator" then
      ctx.op_count = ctx.count
    end
    local reg = sel.members[1].region
    if reg.kind == "line" then
      g.set(first_row(g, reg), col)
    else
      g.set(first_row(g, reg), reg.c0)
    end
    local span = selection.span(sel)
    remember("[", "]", span.c0, span.c1)
    api.change_offer(
      {
        kind = "set",
        binding = map.id,
        count = ctx.count,
        op_count = ctx.op_count,
        register = ctx.register,
        set = sel as types.Meta,
      }
    )
    command.offered = true
    return apply_operator(map, sel, ctx)
  end
  if not g then
    acted()
    return paw.notify("nothing in this view for `" .. map.lhs .. "` to act on", "warn")
  end
  op = {map = map, count = ctx.count, register = ctx.register, key = map.keys[#map.keys]}
  change_mode("o")
  waited()
end

-- A text object outside an operator: in visual mode it becomes the
-- selection. The same object again, with the cursor where it left it,
-- takes in one more: it is asked again from where the first one started,
-- with a count one higher.
local function run_object(map: Map, ctx: Context, g: Grid)
  local key = map.scope .. " " .. map.lhs
  local again: selection.Made
  if g and M.mode == "x" then
    local r, c = g.get()
    again = selection.made_by(key, r, c)
  end
  local from_row, from_col: number, number
  if g then
    from_row, from_col = g.get()
  end
  if again then
    from_row, from_col = again.row, again.col
    g.set(from_row, from_col)
    ctx.count = again.count + (ctx.count or 1)
  end
  local reg, refs = map.object(ctx)
  if again and not reg then
    g.set(again.at_row, again.at_col)
  end
  if not (reg and M.mode == "x" and g and selection.get()) then
    return
  end
  g.set(reg.r1, reg.kind == "line" and reg.c1 or math.max(reg.c0, reg.c1 - g.step()))
  local at_row, at_col = g.get()
  local made: selection.Made = {
    key = key,
    count = ctx.count or 1,
    row = from_row,
    col = from_col,
    at_row = at_row,
    at_col = at_col,
    finish = reg.c1,
  }
  if refs and #refs > 0 then
    selection.object_things(refs[1].kind, refs, false, made)
  else
    selection.object_range(reg, made)
  end
end

local function run(map: Map, char?: string)
  local ctx: Context = {count = count, register = register, keys = map.lhs, char = char, mode = M.mode}
  local g = grid()
  pending, count, register, hint_at = {}, nil, nil, nil
  stop_timer()
  if map.norepeat then
    command.norepeat = true
  end
  if map.cannot_repeat then
    command.cannot_repeat = true
  end
  -- Only an operator in normal mode waits (for its motion).
  if not map.operator or M.mode == "o" or M.mode == "x" then
    acted()
  end
  if M.mode == "o" then
    return run_for_operator(map, ctx, g)
  end
  if map.operator then
    return run_operator(map, ctx, g)
  end
  if map.object then
    return run_object(map, ctx, g)
  end
  if map.jump then
    M.push_jump()
  end
  exec(map, ctx)
end

--- The mapping for exactly `seq`, and whether a longer mapping starts with
--- it: the kernel finds it in the scopes of `M.scopes`.
local function lookup(seq: string): Map, boolean
  local id, longer = api.keymap_lookup(kernel_mode(M.mode), M.scopes(), seq)
  return id and by_id[id], longer
end

-- Escape cancels and stays, in every view, as in Vim: a Vim hand presses it
-- to be sure it is in normal mode, and the keys after it must land where
-- they were going. Leaving is `<C-w>p`, `:q`, `ZZ` or the view's own key.
-- A second one soon after says so.
local escaped_at = -math.huge

-- The payload of the `escape` event. A listener that ended something sets
-- `cancelled`, and its message stays on the line.
local record Escaped
  cancelled: boolean
end

--- Give an Escape to the listeners of the `escape` event, which end what
--- goes on (a count-in, a take, a render, a snippet). True when one of
--- them ended something: then the Escape is used. A view whose Escape
--- leaves it (the classic keys) calls it first, so that it leaves on the
--- next Escape.
function M.escape_ends(): boolean
  local escaped: Escaped = {}
  events.emit("escape", escaped)
  if escaped.cancelled then
    escaped_at = -math.huge
    return true
  end
  return false
end

--- After an Escape that had nothing to cancel in the view: the listeners
--- of the `escape` event end what goes on (a count-in, a take, a render,
--- a snippet). When none of them ended anything, a second one within two
--- seconds outside the arrange view says how to leave: `how`, `zw` in an
--- editor of a clip that opened in its place, or the keys that leave any
--- view. A view that maps `<Esc>` calls it when it has
--- nothing of its own to cancel.
function M.escape_hint(how?: string)
  if M.escape_ends() then
    return
  end
  local now = api.now()
  if now - escaped_at < 2000 and paw.ui.focused and paw.ui.focused ~= "arrange" then
    local origin = paw.layout.current() and paw.layout.current().origin
    if not how and origin then
      how = "zw goes up to the " .. (origin.view == "arrange" and "arrange view" or origin.view)
    end
    paw.notify("normal mode: " .. (how or "<C-w>p goes back to the window before, :q closes this one"))
    escaped_at = -math.huge
    return
  end
  escaped_at = now
end

--- Whether a part of the focused view (not the view itself, nor the global
--- mappings) maps `key` in this mode. The kernel owns the rule.
local function held(key: string): boolean
  return api.keymap_held(kernel_mode(M.mode), M.scopes(), key)
end

local kernel_typing: function(): types.Typing

--- True when nothing that this module keeps waits for the next key.
local function nothing_waits(): boolean
  return #pending == 0 and not count and not register and not op and not awaiting and not paw.ui.grabbed()
end

local function idle(): boolean
  return M.mode == "n" and nothing_waits()
end

-- Changes made outside the project that `.` repeats too: a text buffer's.
local text_changes = 0

--- Record a change that is not an edit of the project (the lines of a text
--- buffer). Then `.` repeats the command that made it.
function M.changed()
  text_changes = text_changes + 1
end

--- What to run once the next whole command is done.
local record After
  fn: function()
  armed: boolean
end
local after: After

--- Run `fn` after paw gets and does the next whole command. Insert mode uses
--- it for Ctrl-o, to return to insert mode after one command.
function M.after_next(fn: function())
  after = {fn = fn}
end

--- `Ctrl-o` in insert mode: run one command of normal mode, then go back
--- to the same insert. The insert is held, so the command joins its undo
--- step. `Esc` cancels the command and goes back. `done` runs when the
--- command is over, and gets true when the insert goes on. If the focus
--- moved to another view, or the command made its own insert, the insert
--- of the key does not go on.
function M.insert_once(done?: function(boolean))
  if M.mode ~= "i" then
    return
  end
  local once: InsertOnce = {view = paw.ui.focused, done = done}
  insert_once = once
  change_mode("n")
  M.after_next(
    function()
      local resume = insert_once == once and M.mode == "n" and paw.ui.focused == once.view
      if resume then
        change_mode("i")
      end
      if once.done then
        once.done(resume)
      end
      if insert_once == once then
        insert_once, insert_held = nil, false
        if not resume then
          local mode = kernel_mode(M.mode)
          events.emit(M.mode_changed, {seat = paw.seats.current, mode = mode, old = mode, insert = "end"})
          left_insert = {undo = insert_undo, key = key_serial}
          insert_undo = nil
        end
      end
      api.ui_redraw()
    end
  )
end

--- The float of a picker that is open, or nil: a picker makes its change
--- when the user chooses, so the keys typed in it are not the change.
local function open_picker(): contracts.Float
  local float = paw.ui.float
  return float and float.name == "pick" and float or nil
end

--- True while the picker that the command opened is open.
local function float_opened(): boolean
  local float = open_picker()
  return float ~= nil and float ~= command.float
end

--- The keys that type `line` on the command line and run it.
local function line_keys(line: string): {string}
  return M.parse(":" .. line:gsub("<", "<lt>") .. "<CR>")
end

--- `.` cannot repeat the change that the command made: `.` then changes
--- nothing and says why.
local function clear_change()
  api.change_set(nil)
  cannot_repeat = command.label or "a change in a picker"
end

--- Keep the change of the command for `.`. A picker that the command
--- opened names its line; keys typed in a picker that was open already
--- mean nothing outside it.
local function keep_command()
  if command.line then
    keep_change({keys = line_keys(command.line)})
  elseif command.offered then
    api.change_keep_offer()
  elseif command.cannot_repeat then
    clear_change()
  elseif command.norepeat then
    return
  elseif command.held or command.float then
    clear_change()
  else
    keep_change({keys = command.keys})
  end
end

--- Once a command is complete, remember it for `.` if it changed the
--- project. A command that opened a picker waits until the picker closes.
local function finish_command()
  if not idle() then
    return
  end
  if command.keys and float_opened() then
    command.held = true
    return
  end
  local edited = command.keys and edits() ~= command.edits
  if edited then
    marks.push_change()
  end
  local changed = command.keys and (edited or text_changes ~= command.texts)
  if changed and not replaying then
    keep_command()
  end
  command = {}
  -- The command that asked is done now; the one after it is the one waited for.
  if after and depth == 0 then
    if after.armed then
      local fn = after.fn
      after = nil
      fn()
    else
      after.armed = true
    end
  end
end

--- Run a mapping, or wait for the key it wants first (`ma`, `"ayy`, `@q`).
local function take(map: Map)
  if not map.char then
    return run(map)
  end
  waited()
  awaiting = function(key: string)
    if key == "<Esc>" or key == "<C-c>" then
      return reset()
    end
    run(map, key == "<Space>" and " " or key == "<lt>" and "<" or key)
  end
end

--- Wait for the key after `"` that names the register of the next command.
local function await_register()
  waited()
  awaiting = function(name: string)
    if name:match('^[%w_"]$') then
      register = name
      waited()
    else
      reset()
    end
  end
end

local handle: function(key: string)

-- The keys that a command starts with, before any mapping: a count, a
-- register, the key that ends the recording of a macro, and an operator's
-- own key again. True when the key was one of them.
local function command_start(key: string): boolean
  if key:match("^%d$") and (count or key ~= "0") then
    count = (count or 0) * 10 + math.floor(tonumber(key))
    waited()
    return true
  end
  if key == '"' then
    await_register()
    return true
  end
  -- While a macro is being recorded, the key that started it ends it.
  if (M.mode == "n" or M.mode == "x") and registers.recording() then
    local map = lookup(key)
    if map and map.action == "macro.record" then
      registers.stop()
      return true
    end
  end
  -- The operator's own key again: whole rows, as many as the count.
  if M.mode == "o" and key == op.key then
    local o, g = op, grid()
    local n = times(o.count, count) or 1
    op, count = nil, nil
    M.set_mode("n")
    local row, col = g.get()
    local reg = region(row, col, row + (n - 1) * (g.down or 1), col, "line")
    if o.map.desc then
      api.undo_describe(o.map.desc)
    end
    remember("[", "]", reg.c0, reg.c1)
    apply_operator(
      o.map, selection.ranges({reg}), {count = n, op_count = o.count, register = o.register, keys = o.map.lhs .. key}
    )
    return true
  end
  return false
end

--- Whether the keys `seq` take the keys typed after them in normal mode:
--- they start longer mappings, wait for one more key, or open a prompt, a
--- menu, a picker or a float.
local function takes_next_keys(seq: string): boolean
  local map, longer = lookup(seq)
  if longer or not map then
    return longer
  end
  local rhs = map.rhs
  local spec = rhs is string and paw.command.get(rhs)
  return map.char or map.opens or (spec and spec.opens) or false
end

--- Drop the operator that waits, with the keys `keys` that are no motion
--- and no text object. Keys that take the keys after them do their own
--- work then, so that those never run on the song.
local function drop_operator(keys: {string})
  reset()
  if takes_next_keys(table.concat(keys)) then
    for _, key in ipairs(keys) do
      handle(key)
    end
  end
end

-- The keys led nowhere. Run the longest mapping they began with, if there
-- is one, and take what was typed after it as new keys.
local function dead_end()
  local keys, n = pending, #pending - 1
  local found: Map
  while n >= 1 and not found do
    found = lookup(table.concat(keys, "", 1, n))
    if not found then
      n = n - 1
    end
  end
  if found then
    pending = {}
    take(found)
  elseif M.mode == "o" then
    return drop_operator(keys)
  else
    -- Nothing is mapped, not even the start of it: say so and drop the
    -- rest, rather than run the last key as if it were typed alone.
    local typed = M.human(keys)
    reset()
    return paw.notify(typed .. " is not mapped", "warn")
  end
  for i = n + 1, #keys do
    handle(keys[i])
  end
end

-- A key that no mapping starts with: the view's own `on_key` in normal
-- mode, or a word on what went wrong.
local function unmapped(key: string)
  local mode = M.mode
  if mode == "o" then
    return drop_operator({key})
  end
  reset()
  local view = paw.ui.views:get(paw.ui.focused)
  if mode == "i" and view and view.insert_hints and key ~= "<Esc>" then
    return paw.notify(M.human({key}) .. " inserts nothing here: K lists the keys, <Esc> ends insert mode", "warn")
  end
  if mode ~= "n" then
    return
  end
  if key == "<Esc>" then
    M.escape_hint()
  elseif view and view.on_key then
    view:on_key(key)
  end
end

--- A modal view that does not take `:` gives it to the command line, as
--- Vim's pager does: a float closes first, so that the typed command and
--- the keys after it never reach the view under the float.
local function command_line_over(view: contracts.View)
  local float = paw.ui.float
  if float and float.name == view.name then
    paw.ui.close()
  end
  paw.commands.run("cmdline")
end

--- Handle one key press.
handle = function(key: string)
  local grab = paw.ui.grabbed()
  if grab then
    return grab.key(key)
  end
  local focused = paw.ui.views:get(paw.ui.focused)
  if focused and focused.modal then
    acted()
    if paw.ui.modal_key(focused, key) == false and key == ":" then
      return command_line_over(focused)
    end
    return
  end
  if awaiting then
    local fn = awaiting
    awaiting = nil
    return fn(key)
  end
  local escape = key == "<Esc>" or key == "<C-c>"
  if escape and (#pending > 0 or count or register or op) then
    clear()
    return waited()
  end
  -- Escape leaves visual and insert mode, unless something that holds keys
  -- for a while (a suggestion showing: see `view:subscope()`) maps it first.
  if escape and (M.mode == "x" or M.mode == "i") and not held(key) then
    return M.set_mode("n")
  end
  if #pending == 0 and M.mode ~= "i" and command_start(key) then
    return
  end

  pending[#pending + 1] = key
  local exact, longer = lookup(table.concat(pending))
  stop_timer()

  if exact and not longer then
    return take(exact)
  elseif longer then
    -- Wait for the rest. Only when what was typed is a mapping already does
    -- the wait end by itself, in favour of that one; a bare prefix stays
    -- until it is finished or Escape drops it.
    local second = exact and (exact.role == "second+" or exact.role == "second-")
    if exact and #pending == 1 and M.mode ~= "o" and not exact.char and (exact.nowait or second) then
      return take(exact)
    end
    if exact then
      timer = api.timer_start(
        opt.timeoutlen, false, function() timer = nil; take(exact); finish_command(); api.ui_redraw() end
      )
    end
    waited()
  elseif #pending > 1 then
    dead_end()
  else
    unmapped(key)
  end
end

local next_key: {function()} = {}

--- Add the digits of `n`, if any, to `keys`.
local function add_digits(keys: {string}, n: integer)
  if n then
    for digit in tostring(n):gmatch("%d") do
      keys[#keys + 1] = digit
    end
  end
end

--- Go on from the keys that wait in the kernel: an operator with its
--- count, a count and the keys of a mapping that waits, which the kernel
--- took (crates/paw-core/src/keymap/seats.rs).
local function adopt_typing()
  local typed = api.keymap_typing_take()
  if not typed then
    return
  end
  pending, count, hint_at, register = typed.keys, typed.count, typed.hint_at, typed.register
  command.keys, command.edits, command.texts = {}, edits(), text_changes
  if register then
    command.keys[1], command.keys[2] = '"', register
  end
  if typed.naming_register then
    command.keys[1] = '"'
    await_register()
  end
  local waiting = typed.operator
  local map = waiting and by_id[waiting.id]
  if map then
    op = {map = map, count = waiting.count, register = typed.register, key = map.keys[#map.keys]}
    add_digits(command.keys, waiting.count)
    for _, typed_key in ipairs(waiting.keys) do
      command.keys[#command.keys + 1] = typed_key
    end
    change_mode("o")
  end
  add_digits(command.keys, count)
  for _, typed_key in ipairs(pending) do
    command.keys[#command.keys + 1] = typed_key
  end
end

--- Take what the commands that the kernel ran left here: the places of
--- the change list, their messages, the clip that `c` made to fill in
--- the editor of its kind in insert mode (`paw.api.keymap_done_take`),
--- and a move of the cursor of an editor, which the other windows on its
--- clip follow (`paw.editor.follow`).
function M.take_done()
  local moved = false
  for _, done in ipairs(api.keymap_done_take()) do
    moved = moved or done.moved
    if done.edited or done.edited_cell then
      marks.push_change(done.edited, done.edited_cell)
    end
    if done.message then
      paw.notify(done.message.text, done.message.level)
    end
    if done.insert then
      local opened, why = paw.editor.open(paw.clip(done.insert))
      if opened then
        M.set_mode("i")
      else
        paw.notify(why, "warn")
      end
    end
  end
  if moved and paw.editor then
    paw.editor.follow()
  end
end

--- Run an operator on the region that the kernel found after it, as the
--- keys `spec.keys` do (crates/paw-core/src/api/keymap.rs): the kernel
--- calls it for an operator of Lua and for a region that a built-in
--- operator does not take. One undo step, and `.` does it again.
function M.operate(spec: types.Operate)
  M.take_done()
  local map, g = by_id[spec.operator], grid()
  if not (map and map.operator and g) then
    return
  end
  command = {keys = spec.keys, edits = edits(), texts = text_changes}
  local ctx: Context = {keys = table.concat(spec.keys), mode = "o", register = spec.register}
  if map.count == "operator" then
    ctx.op_count, ctx.count = spec.count, spec.motion_count
  else
    ctx.count, ctx.op_count = times(spec.count, spec.motion_count), spec.count
  end
  local given = spec.region
  local reg: Region = {
    view = paw.ui.focused, kind = given.kind, r0 = given.r0, r1 = given.r1, c0 = given.c0, c1 = given.c1
  }
  local sel = selection.ranges({reg})
  local r, c = g.get()
  if reg.kind == "line" then
    g.set(first_row(g, reg), c)
  else
    g.set(r, reg.c0)
  end
  remember("[", "]", reg.c0, reg.c1)
  label(step_name(map, sel))
  local ok, err = pcall(apply_operator, map, sel, ctx) as (boolean, string)
  finish_command()
  if not ok then
    error(err, 0)
  end
end

--- Run `fn` once, after the next key did its work: for what waits until the
--- person is back at the keyboard (a file changed outside paw).
function M.on_next_key(fn: function())
  for _, f in ipairs(next_key) do
    if f == fn then
      return
    end
  end
  next_key[#next_key + 1] = fn
end

--- The modal view that takes the next key with nothing before it: no
--- prompt, no function that waits for the next key, and no macro that
--- records. Nil when something else takes the key first. The kernel reads
--- the keys of a picker while it is the picker's view. While a grab has
--- the keys, the reader is `prompt`: the reader of the prompt of the
--- command line when it has them.
function M.reader(prompt?: string): string
  if #next_key > 0 or registers.recording() then
    return nil
  end
  if paw.ui.grabbed() then
    return prompt
  end
  local name = paw.ui.focused
  local view = paw.ui.views:get(name)
  return view and view.modal and name or nil
end

--- Ask for the frame of a key that no setter of state asked a frame for:
--- the status line and the command line when the key `only_waits` for the
--- next one (`d` before its motion, a count, `"a`), else the whole screen.
--- A key that a setter asked a frame for draws that frame: a move of the
--- cursor alone (`paw.api.ui_moved`), the line of a prompt
--- (`paw.api.ui_redraw_line`) or the whole screen.
local function ask_unasked_frame(only_waits_now: boolean)
  if only_waits_now then
    api.ui_redraw_line()
  else
    api.ui_redraw()
  end
end

--- The key of an Alt key without its Alt: `:` for `<A-:>`, `<C-x>` for
--- `<C-A-x>`. Nil for a key with no Alt.
local function without_alt(key: string): string
  local inner = vim_key(key):match("^<(.+)>$")
  local mods, alt = "", false
  while inner and inner:match("^%u%-.") do
    if inner:sub(1, 1) == "A" then
      alt = true
    else
      mods = mods .. inner:sub(1, 2)
    end
    inner = inner:sub(3)
  end
  if not alt then
    return nil
  end
  local named = mods ~= "" or inner:match("^%w%w+$") ~= nil
  return named and "<" .. mods .. inner .. ">" or inner
end

--- Whether the reader of the next key takes the Alt key `key` as it is: a
--- mapping of the mode, alone or after the keys that wait, or a view that
--- says so (`view.takes_alt`). A prompt takes `<A-BS>`. A question, a menu
--- and a command that waits for one more key take none.
local function takes_alt(key: string): boolean
  local grab = paw.ui.grabbed()
  if grab then
    return grab.takes_alt ~= nil and grab.takes_alt(key)
  end
  local view = paw.ui.views:get(paw.ui.focused)
  if view and view.takes_alt and (view.modal or M.mode == "n") and view:takes_alt(key) then
    return true
  end
  if view and view.modal or awaiting then
    return false
  end
  for _, seq in ipairs({table.concat(pending) .. key, key}) do
    local map, longer = lookup(seq)
    if map or longer then
      return true
    end
  end
  return false
end

--- Handle one key that is as the user means it (see `dispatch`).
local function press(key: string)
  local outer = depth == 0
  -- What the frame after a key that only waits must draw: what the screen
  -- showed and was asked for before it (`lines_show_waiting`).
  local redraws, mode_before = api.ui_redraws(), M.mode
  local hint_up = hint_at ~= nil and api.now() >= hint_at
  if outer then
    only_waits = nil
  end
  if #next_key > 0 and outer then
    for _, fn in ipairs(next_key) do
      paw.defer(fn)
    end
    next_key = {}
  end
  key_serial = key_serial + 1
  local recording = outer and registers.recording() ~= nil
  -- A key of insert mode, or of a prompt that holds the insert: its edits
  -- join the step the insert made first.
  if M.inserting() and insert_undo and api.undo_current() ~= insert_undo then
    api.undo_join(api.undo_current())
  end
  if outer and command.held and not float_opened() then
    finish_command()
  end
  if not command.keys then
    command.keys, command.edits, command.texts = {}, edits(), text_changes
    command.float = open_picker()
  end
  for _, read in ipairs(api.cmdline_keys_take()) do
    command.keys[#command.keys + 1] = read
  end
  command.keys[#command.keys + 1] = key
  -- The hover that `K` showed closes after the next key, which does what
  -- it does; a key that puts the keys in it (`K` again) leaves it open.
  local hovered = outer and paw.ui.hovered
  local ok, err = xpcall(handle, messages.traceback, key) as (boolean, string)
  if recording then
    registers.typed(key)
  end
  if hovered and paw.ui.hovered == hovered then
    paw.ui.hover_close()
  end
  if not ok then
    reset()
    if M.mode == "o" then
      M.set_mode("n")
    end
    command = {}
    error(err, 0)
  end
  if #pending > 0 or op then
    -- Something is half typed: offer what can follow, after a moment.
    if not hint_at then
      hint_at = api.now() + opt.hint_delay
      paw.defer(redraw_hint_of(paw.seats.current), opt.hint_delay + 1)
    end
  else
    hint_at = nil
  end
  if api.ui_redraws() == redraws then
    ask_unasked_frame(outer and only_waits and mode_before ~= "i" and lines_show_waiting(mode_before, hint_up))
  end
  if outer and paw.editor then
    paw.editor.follow()
  end
  if outer and M.mode == "x" then
    selection.follow()
  end
  finish_command()
end

--- Handle one key as if the user typed it. The kernel calls this. Scripts use `feed`.
--- A terminal sends Escape and a key typed fast after it as one Alt key.
--- So an Alt key that nothing takes is those two keys, in each mode and in
--- each frontend: `<Esc>:w` runs `:w` however fast it is typed.
function M.dispatch(key: string)
  if depth == 0 then
    M.take_done()
    adopt_typing()
  end
  local plain = without_alt(key)
  if plain and not takes_alt(key) then
    press("<Esc>")
    return press(plain)
  end
  press(key)
end

--- Handle `keys`, which a mapping or a macro holds, up to the first one
--- that fails: false when one did.
local function type_written(keys: {string}): boolean
  local ok = true
  api.keys_written(
    function()
      for _, key in ipairs(keys) do
        ok = paw.try(M.dispatch, key)
        if not ok then
          break
        end
      end
    end
  )
  return ok
end

--- Run keys inside the command that is running now, as a macro does.
local function replay(keys: {string}): boolean
  if depth > 40 then
    error("a macro is running itself without end", 0)
  end
  depth = depth + 1
  local outer = command
  command = {}
  local ok = type_written(keys)
  command, depth = outer, depth - 1
  return ok
end

--- Type the keys of a macro or of `.` from the first one that the kernel
--- could not take, inside the command that runs, after the keys that wait
--- in the kernel (crates/paw-core/src/kernel/reactor/keys.rs).
function M.replay_kernel(keys: {string})
  M.take_done()
  adopt_typing()
  depth = depth + 1
  type_written(keys)
  depth = depth - 1
end

--- Type keys as if from the keyboard: `paw.keymap.feed("jj<Space>")`.
function M.feed(keys: string)
  api.keys_written(
    function()
      for _, key in ipairs(M.parse(keys)) do
        api.message_key()
        paw.try(M.dispatch, key)
      end
    end
  )
end

--- Type keys from inside a mapping, as `:normal` does. The keys run as a
--- part of the current command, not as a separate command.
function M.normal(keys: string): boolean
  return replay(M.parse(keys))
end

registers.replay = M.normal

-- Repeating ---------------------------------------------------------------------

--- The set that `.` in normal mode gives to the change `change` of a
--- set: the shape of its ranges with the primary member at the cursor,
--- or the thing under the cursor for a set of things. Nil, with a
--- warning, when the cursor is on no such thing, or in another view than
--- the set's.
local function set_at_cursor(change: Change): contracts.Selection
  local set = change.set
  if set.view and set.view ~= paw.ui.focused then
    local view = paw.ui.views:get(set.view)
    local name = view and view.title or set.view .. " view"
    paw.notify("the last change was in the " .. name .. ": press `.` there to do it again", "warn")
    return nil
  end
  if set.family == "objects" then
    local spec = selection.kinds[set.kind]
    local ref = spec and spec.at()
    if not ref then
      paw.notify("no " .. (spec and spec.noun or "thing") .. " under the cursor for `.`", "warn")
      return nil
    end
    return selection.objects(set.kind, {ref})
  end
  local g = grid()
  if not g then
    return nil
  end
  local row, col = g.get()
  local anchor = set.members[set.primary].region
  local regions: {Region} = {}
  for i, m in ipairs(set.members) do
    local r = m.region
    local dr, dc = row - anchor.r0, col - anchor.c0
    regions[i] = {
      view = r.view, kind = r.kind, r0 = r.r0 + dr, r1 = r.r1 + dr, c0 = r.c0 and r.c0 + dc, c1 = r.c1 and r.c1 + dc
    }
  end
  return selection.ranges(regions)
end

--- Do the change `change` of a set again on `sel`, with `n` in place of
--- its count if given.
local function change_set(change: Change, sel: contracts.Selection, n?: integer)
  local ctx: Context = {
    count = n or change.count,
    op_count = change.op_count,
    register = change.register,
    keys = change.map.lhs,
    mode = "x",
  }
  if n and change.map.count == "operator" then
    ctx.op_count = n
  end
  label(step_name(change.map, sel))
  replaying = true
  local ok, err = pcall(apply_operator, change.map, sel, ctx) as (boolean, string)
  replaying = false
  if not ok then
    error(err, 0)
  end
end

--- The keys of the change `change`, with `n` in place of its count if
--- given.
local function keys_of(change: Change, n?: integer): {string}
  local keys: {string} = {}
  for i, key in ipairs(change.keys) do
    keys[i] = key
  end
  if n then
    -- The count sits after a register name, if there is one.
    local at = keys[1] == '"' and 3 or 1
    while keys[at] and keys[at]:match("^%d$") do
      table.remove(keys, at)
    end
    for digit in tostring(n):reverse():gmatch("%d") do
      table.insert(keys, at, digit)
    end
  end
  return keys
end

--- Do the last change again, with `n` in place of its count if given.
--- After a change of a set, on the set that the cursor gives
--- (`set_at_cursor`).
function M.repeat_last(n?: integer)
  local change = last_change()
  if not change and cannot_repeat then
    return paw.notify(". cannot repeat the last change (" .. cannot_repeat .. ")", "warn")
  elseif not change then
    return paw.notify("nothing to repeat yet")
  end
  if change.map then
    local sel = set_at_cursor(change)
    if sel then
      change_set(change, sel, n)
    end
    return
  end
  replaying = true
  local ok, err = pcall(replay, keys_of(change, n))
  replaying = false
  if not ok then
    error(err, 0)
  end
end

--- The count of messages of `level` so far.
local function count_of(level: string): integer
  return messages.counts[level] or 0
end

--- How one run of keys at a member ended: the reason it failed, or nil,
--- and how many warnings it gave when it did not fail. A run fails on a
--- key that gave an error, on an error message, or on a warning when it
--- changed nothing.
local function run_at_member(keys: {string}): string, integer
  local errors, warnings = count_of("error"), count_of("warn")
  local edits_before, texts_before = edits(), text_changes
  local ok = replay(keys)
  local new_errors, new_warnings = count_of("error") - errors, count_of("warn") - warnings
  if new_errors > 0 then
    return messages.last_text.error
  elseif not ok then
    return "a key failed"
  end
  local changed = edits() ~= edits_before or text_changes ~= texts_before
  if new_warnings > 0 and not changed then
    return messages.last_text.warn
  end
  return nil, new_warnings
end

--- Type `keys` in normal mode at each member of `sel`, from the last
--- member to the first, with the cursor on the thing of the member or at
--- the start of its range. All the runs are a part of the command that
--- runs now, so one undo step. A run that fails (`run_at_member`) stops
--- the rest; the members that ran stay changed. The message says what
--- ran, as `what` (`played @a`), where it stopped, and how many warnings
--- the other runs gave. Gives true when every run ended.
function M.at_members(sel: contracts.Selection, keys: {string}, what: string): boolean
  local done, warned = 0, 0
  for i = #sel.members, 1, -1 do
    local member = sel.members[i]
    M.set_mode("n")
    selection.go(member)
    local why, warnings = run_at_member(keys)
    if why then
      M.set_mode("n")
      paw.notify(
        string.format(
          "%s at %d of %s: stopped at %s: %s",
          what,
          done,
          selection.count_words(sel),
          selection.member_name(member),
          why
        ),
        "warn"
      )
      return false
    end
    done, warned = done + 1, warned + warnings
  end
  M.set_mode("n")
  local words = what .. " at " .. selection.count_words(sel)
  if warned > 0 then
    paw.notify(words .. ", " .. warned .. (warned == 1 and " warning" or " warnings"), "warn")
  else
    paw.notify(words)
  end
  return true
end

--- `.` in visual mode: do the last change on each member of the open set.
--- A change of a set acts on the open set once; a change of keys is typed
--- at each member (`at_members`).
function M.repeat_in_set(n?: integer)
  local sel = selection.get()
  if not sel then
    return
  end
  local change = last_change()
  if not change then
    M.set_mode("n")
    return paw.notify("nothing to repeat yet")
  end
  M.set_mode("n")
  if change.map then
    return change_set(change, sel, n)
  end
  replaying = true
  local ok, err = pcall(M.at_members, sel, keys_of(change, n), "repeated") as (boolean, string)
  replaying = false
  if not ok then
    error(err, 0)
  end
end

--- Make `.` repeat `keys` (a list of keys), not the keys typed for the
--- command that runs now. `:adjust` does it, so that `.` does the adjusted
--- command again.
function M.repeat_as(keys: {string})
  keep_change({keys = keys})
  command.norepeat = true
end

--- Name the command line `line` (with no range) as the change that `.`
--- does again, when a key opened the picker that runs it: the picker
--- calls it as it runs the choice. In normal mode, `.` then runs the line
--- on the thing under the cursor, and in visual mode on each member of
--- the selection. With no key that waits for its picker, `line` is the
--- change at once.
---   paw.keymap.repeat_line("art stc")
function M.repeat_line(line: string)
  if command.held then
    command.line = line
  elseif not command.keys then
    keep_change({keys = line_keys(line)})
  end
end

-- What to show --------------------------------------------------------------------

--- The keys that wait in Lua and not in the kernel, for display. The
--- kernel draws the rows along the bottom with this text when it holds no
--- keys itself (`paw.api.keys_held`).
function M.held(): string
  local out = ""
  if op then
    out = (op.register and '"' .. op.register or "") .. (op.count and tostring(op.count) or "") .. op.map.lhs
  end
  return out .. (register and '"' .. register or "") .. (count and tostring(count) or "") .. table.concat(pending)
end

--- The keys typed for a command that is not complete, for display: `"a2d3`.
function M.pending(): string
  local shown = api.keymap_shown()
  if shown ~= "" then
    return shown
  end
  return M.held()
end

--- The name given to a prefix with `group`, if any.
function M.group_name(keys: string): string
  local groups = M.groups()
  for _, scope in ipairs(M.scopes()) do
    local name = groups[scope] and groups[scope][keys]
    if name then
      return name
    end
  end
end

--- In insert mode of a view that sets `insert_hints` (the arrange view),
--- its keys of insert mode, after a moment: what each key inserts.
local function insert_hints(): {Hint}, string
  local view = paw.ui.views:get(paw.ui.focused)
  if not (view and view.insert_hints and insert_hint_at and api.now() >= insert_hint_at) then
    return nil
  end
  local shown: {Map} = {}
  for _, map in ipairs(maps_of("i", paw.ui.focused)) do
    if map.hint ~= false then
      shown[#shown + 1] = map
    end
  end
  if #shown == 0 then
    return nil
  end
  table.sort(
    shown,
    function(a: Map, b: Map): boolean
      if (a.order or 1e9) ~= (b.order or 1e9) then
        return (a.order or 1e9) < (b.order or 1e9)
      end
      return a.lhs:lower() .. a.lhs < b.lhs:lower() .. b.lhs
    end
  )
  local out: {Hint} = {}
  for i, map in ipairs(shown) do
    out[i] = {key = map.lhs, desc = map.desc or ""}
  end
  return out, "-- INSERT -- <CR> opens, <BS> takes back, <Esc> ends"
end

--- The keys that can come after the typed keys, when the user stops to
--- type: a list of { key, desc }, and a title. Nil when there is nothing to show.
function M.hints(): {Hint}, string
  if M.mode == "i" and #pending == 0 and not op then
    return insert_hints()
  end
  local keys, at, mode, o = pending, hint_at, M.mode, op
  local waiting = kernel_typing()
  if waiting then
    keys, at = waiting.keys, waiting.hint_at
    local map = waiting.operator and by_id[waiting.operator.id]
    if map then
      mode, o = "o", {map = map, count = waiting.operator.count, key = map.keys[#map.keys]}
    end
  end
  if not at or api.now() < at then
    return nil
  end
  local seq = table.concat(keys)
  local found: {string: Hint} = {}
  for _, scope in ipairs(M.scopes()) do
    for _, map in ipairs(maps_of(mode, scope)) do
      local lhs = table.concat(map.keys)
      if #lhs > #seq and lhs:sub(1, #seq) == seq then
        local key = map.keys[#keys + 1]
        local entry = found[key] or {key = key, more = 0}
        found[key] = entry
        if #map.keys == #keys + 1 then
          local rhs = map.rhs
          entry.desc = entry.desc or map.desc or (rhs is string and rhs) or ""
        else
          entry.more = entry.more + 1
        end
      end
    end
  end
  if o and #keys == 0 then
    found[o.key] = found[o.key] or {key = o.key, desc = "the whole row, or as many as the count", more = 0}
  end
  local out: {Hint} = {}
  for _, entry in pairs(found) do
    if not entry.desc then
      local named = M.group_name(seq .. entry.key)
      entry.desc = named and "+" .. named or "+" .. entry.more .. " more"
    end
    out[#out + 1] = entry
  end
  if #out == 0 then
    return nil
  end
  table.sort(out, function(a: Hint, b: Hint): boolean return a.key:lower() .. a.key < b.key:lower() .. b.key end)
  return out, o and (o.map.desc or o.map.lhs) .. " …" or M.pending() .. " …"
end

--- The mode to show: "o" while an operator waits in the kernel for its
--- motion, else `paw.keymap.mode`.
function M.shown_mode(): Mode
  local waiting = kernel_typing()
  return waiting and waiting.operator and "o" or M.mode
end

-- Changing view ends whatever was half done in the old one.
events.on(
  events.event("view.focused") as events.Event<events.Payload>,
  function()
    if M.mode == "x" or M.mode == "i" or M.mode == "o" then
      reset()
      M.set_mode("n")
    end
  end
)

--- Give the kernel the keys of the leaders that the options name.
local function send_leaders()
  api.keymap_leaders(M.parse("<leader>"), M.parse("<localleader>"))
end
send_leaders()

-- A leader set in init.lua or with `:set` moves every key on it, the
-- keys mapped before too: `paw.opt.leader = ","` puts the mixer on `,m`.
events.on(
  options.changed,
  function(e: options.Changed)
    if e.name ~= "leader" and e.name ~= "localleader" then
      return
    end
    send_leaders()
    for _, map in pairs(by_id) do
      if map.lhs:lower():find("leader>", 1, true) then
        map.keys = M.parse(map.lhs)
      end
    end
    for _, g in pairs(M.group_registry:entries()) do
      g.keys = table.concat(M.parse(g.prefix))
    end
    revision = revision + 1
    reset()
  end,
  {names = {"leader", "localleader"}}
)

--- True when the kernel can take the next key of the seat: normal mode,
--- nothing half typed or waited for here, and nothing that runs after
--- the next key (paw/keymap/native.tl reads it).
function M.kernel_may_take(): boolean
  return (M.mode == "n" or M.mode == "x")
    and nothing_waits()
    and depth == 0
    and not after
    and #next_key == 0
    and not insert_held
    and not insert_once
end

--- Paw has made its own keys: a key mapped from now on with no extension
--- is the user's, and wins over an extension's and a default (paw/init.tl
--- calls it before it loads the extensions and the configuration).
function M.defaults_done()
  origin_now = "user"
end

--- The keys that wait in the kernel, when nothing waits here
--- (crates/paw-core/src/keymap/seats.rs).
kernel_typing = function(): types.Typing
  if #pending > 0 or count or register or op then
    return nil
  end
  return api.keymap_typing()
end

turn.on(
  "kernel commands",
  function()
    M.take_done()
    if command.held and not float_opened() then
      finish_command()
    end
  end
)

local function map_keyed(keyed: commands_registry.Keyed)
  local view = keyed.view
  local views: {string} = {}
  if view is string then
    views = {view}
  elseif view then
    views = view
  end
  for i = 1, math.max(#views, 1) do
    for _, lhs in ipairs(keyed.keys) do
      M.set(lhs, keyed.name, {mode = keyed.mode as Mode | {Mode}, view = views[i], desc = keyed.desc})
    end
  end
end
events.on(commands_registry.keyed, map_keyed)
for _, spec in ipairs(commands_registry.list()) do
  if spec.keyed then
    map_keyed(spec.keyed)
  end
end

events.on(kernel.project_loaded, function() api.change_set(nil); cannot_repeat = nil end)

-- A seat that closes leaves no key waiting to run in it.
events.on(events.event("seat.closing") as events.Event<events.Payload>, function() reset() end)

return setmetatable(
  M,
  {
    __call = function(_: M, lhs: string, rhs: Rhs, opts?: MapOptions) M.set(lhs, rhs, opts) end,
    __index = function(_: M, key: string): Mode
      if key == "mode" then
        return view_state.mode() as Mode
      end
      return nil
    end,
    __newindex = function(self: M, key: string, value: any)
      if key == "mode" then
        M.set_mode(value as Mode)
      else
        rawset(self, key, value)
      end
    end,
  } as metatable<M>
)
