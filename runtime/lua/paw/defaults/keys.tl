-- The default commands and keys: keys. Loaded by paw/defaults.tl;
-- like it, it uses nothing but the public `paw` module.
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type KeymapModule = require("paw.keymap")
local type registers = require("paw.keymap.registers")
local type EditModule = require("paw.edit")
local type PianoRollView = require("paw.views.pianoroll")
local type RollClips = require("paw.roll_clips")
local type NoteObjects = require("paw.note_objects")
local type RollDrawModule = require("paw.roll_draw")
local type Context = paw.command.Context
local type KeyContext = contracts.KeyContext
local type Selection = contracts.Selection
local type Member = contracts.Member
local type Region = contracts.Region
local type ObjectRef = contracts.ObjectRef
local type MapOptions = KeymapModule.MapOptions
local type Rhs = KeymapModule.Rhs
local type Mode = KeymapModule.Mode
local type Register = registers.Register
local type Yanked = EditModule.Yanked
local type Pieces = EditModule.Pieces
local type Piece = EditModule.Piece
local type Target = EditModule.Target
local type Only = EditModule.Only
local type Note = types.Note
local type RollNote = RollClips.Note
local type ObjectNote = NoteObjects.Note
local type CommandArg = contracts.CommandArg
local type Candidates = {string | contracts.CompleteCandidate}
local api = paw.api
local songmaster = require("paw.songmaster")
local written = require("paw.written")
local util = paw.util
local command, map = paw.command, paw.keymap.set
local cursor, transport = paw.cursor, paw.transport
local keymap, edit = paw.keymap, paw.edit
local selection = paw.selection
--- Run `fn(region, ctx, only)` on the selection `sel` of an operator: once
--- on the span of a set of things, with `only` the ids that `only_of` gives
--- for them, else on each range from the last to the first.
local function on_set<O>(
  sel: Selection, ctx: KeyContext, only_of: (function(Selection): O), fn: function(Region, KeyContext, O)
)
  if sel.kind == "move" then
    return paw.notify("this key acts on notes: on a set of controller moves, x and d take them away", "warn")
  end
  if sel.family == "objects" then
    ctx.member = sel.members[sel.primary]
    return fn(selection.span(sel), ctx, only_of(sel))
  end
  selection.each(sel, function(region: Region, member: Member) ctx.member = member; fn(region, ctx, nil) end)
end
--- The place of `member` among the members of `sel`, from 1.
local function index_of(sel: Selection, member: Member): integer
  for i, m in ipairs(sel.members) do
    if m == member then
      return i
    end
  end
  return 1
end
--- The number of pieces that the selection `sel` fills a register with: one
--- for a set of things (one value over their span), else one per range.
local function piece_count(sel: Selection): integer
  return sel.family == "objects" and 1 or #sel.members
end
--- Run `take(region, ctx, only)` on the selection as `on_set` does, and put
--- one value in the register: what `take` gave, or with several ranges a
--- register of pieces, each member's value with its offset from the first
--- member. Gives the value. `yank` as for `paw.keymap.setreg`.
local function to_register<O>(
  sel: Selection,
  ctx: KeyContext,
  only_of: (function(Selection): O),
  take: (function(Region, KeyContext, O): Register),
  yank?: boolean
): Register
  if sel.kind == "move" then
    on_set(sel, ctx, only_of, function(region: Region, c: KeyContext, only: O) take(region, c, only) end)
    return nil
  end
  if piece_count(sel) == 1 then
    local value: Register
    on_set(sel, ctx, only_of, function(region: Region, c: KeyContext, only: O) value = take(region, c, only) end)
    keymap.setreg(value, ctx.register, yank)
    return value
  end
  local first = sel.members[1].region
  local pieces: {Piece} = {}
  on_set(
    sel,
    ctx,
    only_of,
    function(region: Region, c: KeyContext)
      pieces[index_of(sel, c.member)] = {
        value = take(region, c, nil) as Yanked, row = region.r0 - first.r0, beat = region.c0 - first.c0
      }
    end
  )
  local value: Pieces = {kind = "pieces", pieces = pieces}
  keymap.setreg(value, ctx.register, yank)
  return value
end
--- `p` in visual mode on the selection `sel`: `put(region, ctx, only, value)`
--- replaces each member with the register, or with a register of pieces as
--- many as the members, member N with piece N. What was replaced goes to
--- the unnamed register, as pieces when there are several.
local function replace_each<O>(
  sel: Selection,
  ctx: KeyContext,
  only_of: (function(Selection): O),
  put: function(Region, KeyContext, O, Yanked, boolean): Register
): Register
  local value = keymap.getreg(ctx.register)
  if not value then
    paw.notify("nothing to paste yet", "warn")
    return nil
  end
  local n = piece_count(sel)
  local pieces = value.kind == "pieces" and (value as Pieces).pieces or nil
  if pieces and #pieces ~= n then
    paw.notify(string.format("the register has %d pieces and the selection %d", #pieces, n), "warn")
    return nil
  end
  local replaced = to_register(
    sel,
    {register = nil, mode = ctx.mode, count = ctx.count, selection = sel},
    only_of,
    function(region: Region, c: KeyContext, only: O): Register
      local piece = pieces and pieces[index_of(sel, c.member)].value or value as Yanked
      return put(region, c, only, piece, n > 1)
    end
  )
  return replaced
end
--- True when the operator acts on the primary member of its selection now.
local function on_primary(ctx: KeyContext): boolean
  local sel = ctx.selection
  return not sel or ctx.member == sel.members[sel.primary]
end
local roll = paw.ui.views:get("pianoroll") as PianoRollView.PianoRoll
local common = require("paw.defaults.common")
local motion, need_part, amap = common.motion, common.need_part, common.amap

--
-- Neovim's grammar on a timeline. Beats are the columns and parts the lines
-- of the arrange view; a clip is a word. In the piano roll pitches are the
-- lines and a note is a word. So `dw` deletes up to the next clip, `yy` yanks
-- a part, `3>ic` nudges a clip three steps later, `.` does it again.

-- The names the key hints give to prefixes that only lead to more keys.
-- The leader keys are a noun, then a verb or an object: `<leader>f` finds,
-- `<leader>fc` finds a clip, `<leader>dd` shows the devices, `<leader>ts`
-- sends the part (docs/reference/keys.md, "The leader keys"). The
-- extensions name their own: `g` versions, `h` tutor, `n` notation, `u` utau.
keymap.group("<leader>a", "automation")
keymap.group("<leader>c", "clip", {view = "arrange"})
keymap.group("<leader>d", "devices")
keymap.group("<leader>e", "export")
keymap.group("<leader>f", "find")
keymap.group("<leader>l", "language servers")
keymap.group("<leader>m", "mix")
keymap.group("<leader>p", "project")
keymap.group("<leader>r", "marks and regions")
keymap.group("<leader>t", "parts", {view = "arrange"})
keymap.group("<leader>T", "tempo and transport")
keymap.group("<leader>v", "views")
keymap.group("<leader>w", "workspaces")
keymap.group("<leader>z", "scopes")
keymap.group("gr", "set a value")

local nx: {Mode} = {"n", "x"}
local linewise: MapOptions = {motion = true, linewise = true}
local inclusive: MapOptions = {motion = true, inclusive = true}
local far: MapOptions = {motion = true, jump = true}
local far_lines: MapOptions = {motion = true, linewise = true, jump = true}

--- `opts` with `desc`, and with `view` unless `opts` names one.
local function scoped(view: string, desc: string, opts?: MapOptions): MapOptions
  local o: MapOptions = opts and util.shallow_copy(opts) or {}
  o.view = o.view or view
  o.desc = o.desc or desc
  return o
end

-- Space is the leader: Space Space plays and stops, at once (no other key
-- starts with it, so it never waits).
map("<leader><Space>", "transport.toggle", {mode = nx, role = "play", desc = "Play or stop"})
map("gs", "transport.start", {mode = nx, desc = "Playhead to the start"})
map("g0", "transport.start", {mode = nx, desc = "Playhead to the start, in every view"})
map("gp", "transport.to_cursor", {mode = nx, desc = "Playhead to the cursor"})
map("gm", "transport.metronome", {mode = nx, desc = "Toggle the metronome"})
-- The metronome's: `gC` opens curves in every view.
map("gM", "countin", {mode = nx, desc = "Count a bar in before recording, or not"})
keymap.classic("gC", "countin", {mode = nx, desc = "Count a bar in before recording, or not"})
-- `K` describes what is under the cursor in every view: paw/defaults/modal.lua.
map("gI", "punch selection", {mode = "x", desc = "Punch in and out over the selection"})
map("?", "pick.keys", {mode = nx, desc = "Show key mappings"})
map("u", "undo", {desc = "Undo", repeatable = false})
map("<C-r>", "redo", {desc = "Redo", repeatable = false})
map(
  ".",
  function(ctx: KeyContext) keymap.repeat_last(ctx.count) end,
  {desc = "Repeat the last change", repeatable = false, action = "change.repeat"}
)
map(
  ".",
  function(ctx: KeyContext) keymap.repeat_in_set(ctx.count) end,
  {mode = "x", desc = "Do the last change on each member of the selection", repeatable = false}
)
map(
  "q",
  function(ctx: KeyContext)
    -- `q:` and `q/` open a history to edit, as in Vim (paw/cmdwin.tl).
    if ctx.char == ":" or ctx.char == "/" then
      return require("paw.cmdwin").open(ctx.char)
    end
    keymap.record(ctx.char)
  end,
  {
    mode = nx,
    char = true,
    action = "macro.record",
    desc = "Record keys into a register; `q` again stops. `q:` and `q/` edit the history of `:` and `/`",
  }
)
--- The part of `paw.state` (paw/init.tl, kept by the kernel) that `@:` reads.
local record PawState
  last_cmdline: string
end
--- `@19|`: bar 19 of the song, whatever bar a scope (`paw.scope`) shows
--- there. The digits after `@` are read until `|`.
local function song_bar(digits: string)
  require("paw.views.cmdline").ask_key(
    "@" .. digits,
    function(key: string)
      if key:match("^%d$") then
        return song_bar(digits .. key)
      end
      if key ~= "|" then
        return paw.notify("`@" .. digits .. "` goes to a bar of the song with `|`: `@19|`", "warn")
      end
      keymap.push_jump()
      paw.ex.to(paw.time.bar_start(tonumber(digits) as integer))
    end
  )
end
map(
  "@",
  function(ctx: KeyContext)
    if ctx.char:match("^%d$") then
      song_bar(ctx.char)
    elseif ctx.char == ":" then
      for _ = 1, ctx.count or 1 do
        paw.commands.exec((paw.state as PawState).last_cmdline or "")
      end
    elseif ctx.mode == "x" and selection.get() then
      local sel = selection.get()
      local keys, name = keymap.macro(ctx.char)
      if not keys then
        return keymap.set_mode("n")
      end
      keymap.at_members(sel, keymap.parse(keys:rep(ctx.count or 1)), "played @" .. name)
    else
      keymap.play(ctx.char, ctx.count)
    end
  end,
  {
    mode = nx,
    char = true,
    repeatable = false,
    action = "macro.play",
    desc = "Play the keys in a register, in visual mode at each member; `@@` the last one, `@:` the last command; `@19|` bar 19 of the song",
  }
)
local mark_keys = require("paw.marks.keys")
map(
  "m",
  function(ctx: KeyContext) mark_keys.mark_key(ctx.char) end,
  {
    char = true,
    desc = "Set a mark at the cursor: `ma`; `m Enter` names the mark at the cursor",
  }
)
map(
  "'",
  function(ctx: KeyContext) mark_keys.goto_key(ctx.char) end,
  {
    motion = true,
    char = true,
    desc = "Go to the beat of a mark; `''` goes back, `'.` to the last edit",
  }
)
map(
  "`",
  function(ctx: KeyContext) mark_keys.goto_key(ctx.char, true) end,
  {
    motion = true,
    char = true,
    desc = "Go to the beat and the part of a mark",
  }
)
map(
  "g'",
  function(ctx: KeyContext) mark_keys.goto_key(ctx.char, false, true) end,
  {
    motion = true,
    char = true,
    desc = "Go to the beat of a mark and leave the jump list as it is",
  }
)
map(
  "g`",
  function(ctx: KeyContext) mark_keys.goto_key(ctx.char, true, true) end,
  {
    motion = true,
    char = true,
    desc = "Go to the beat and the part of a mark and leave the jump list as it is",
  }
)
map("]'", function(ctx: KeyContext) mark_keys.step(1, ctx.count) end, scoped(nil, "The next mark", far))
map("['", function(ctx: KeyContext) mark_keys.step(-1, ctx.count) end, scoped(nil, "The mark before", far))
map(
  "]`", function(ctx: KeyContext) mark_keys.step(1, ctx.count, true) end, scoped(nil, "The next mark, on its part", far)
)
map(
  "[`",
  function(ctx: KeyContext) mark_keys.step(-1, ctx.count, true) end,
  scoped(nil, "The mark before, on its part", far)
)
map(
  "g;",
  function(ctx: KeyContext) keymap.change(ctx.count or 1) end,
  {desc = "Back to where the project was edited before"}
)
map("g,", function(ctx: KeyContext) keymap.change(-(ctx.count or 1)) end, {desc = "Forward again through the edits"})
command(
  "jump.back",
  function(ctx: Context) keymap.jump(ctx.count or 1) end,
  {desc = "Back to where the cursor jumped from", key = "<C-o>"}
)
command(
  "jump.forward",
  function(ctx: Context) keymap.jump(-(ctx.count or 1)) end,
  {desc = "Forward again through the jumps", key = "<C-i>", hint = "Forward again"}
)
map("V", "visual line", {mode = nx, desc = "Select whole rows"})
map("<C-v>", "visual block", {mode = nx, desc = "Select a block"})
map("o", keymap.visual_swap, {mode = "x", desc = "Go to the other end of the selection"})
map("n", function(ctx: KeyContext) keymap.search_next(1, ctx.count) end, scoped(nil, "Next match", far))
map("N", function(ctx: KeyContext) keymap.search_next(-1, ctx.count) end, scoped(nil, "Previous match", far))
map("<Tab>", "view.next", {mode = nx, desc = "Focus the next view"})
map("<S-Tab>", "view.prev", {mode = nx, desc = "Focus the previous view"})
-- Windows and tabs (`Ctrl-w`, `gt`) are mapped in paw/layout.tl.
map("<leader>mm", "view.toggle mixer", {desc = "Show or hide the mixer"})
-- The devices view is the devices view and the inspector under it. The
-- inspector gets the keys: its rows are the parameters, and `Ctrl-w k`
-- goes to the graph.
local function device_panel()
  local from = paw.layout.current()
  paw.cmd("view.toggle", {"devices"})
  if not paw.ui.visible("devices") then
    return
  end
  paw.ui.focus("inspector")
  -- `Ctrl-w p` goes back to the window before the panel, not to the graph.
  if from then
    paw.layout.set_previous(from)
  end
end
map("<leader>dd", device_panel, {desc = "Show or hide the devices view"})
map("<leader>vm", "view.toggle mixer", {desc = "Show or hide the mixer"})
map("<leader>vd", device_panel, {desc = "Show or hide the devices view"})
-- Workspaces: a screen for each task (paw/workspace.tl). The letters of
-- the three default ones: record, edit and mix. The notation extension
-- adds score.
map("<leader>wr", "workspace record", {desc = "The record workspace: the arrange view and the mixer"})
map("<leader>we", "workspace edit", {desc = "The edit workspace: the arrange view and the piano roll"})
map("<leader>wm", "workspace mix", {desc = "The mix workspace: the mixer and the devices view"})
-- Tempo and transport. `gm` and `gM` do the same without the leader.
map("<leader>Tm", "transport.metronome", {desc = "Turn the metronome on or off"})
map("<leader>Tc", "countin", {desc = "Count a bar in before recording, or not"})
-- Marks and regions. `m Enter` names a mark, and `gX` removes a region in the arrange view.
map(
  "<leader>re",
  function() mark_keys.edit() end,
  {desc = "Edit the marks and the regions as text, at the mark at the cursor"}
)
-- Export (paw/export.tl): the mix, the stems, the parts, the regions, a
-- preset from a list, and the last export again. In visual mode, for the time and parts of the
-- selection, as `:'<,'>export` is.
local function export_with(words: string): function()
  return function()
    local from_visual = keymap.mode == "x" and selection.get() ~= nil
    if from_visual then
      keymap.set_mode("n")
    end
    paw.commands.exec((from_visual and "'<,'>" or "") .. "export " .. words)
  end
end
map("<leader>em", export_with(""), {mode = nx, desc = "Export the mix: the song, or the selection, to a WAV file"})
map("<leader>es", export_with("stems"), {mode = nx, desc = "Export the stems: one file for each group"})
map("<leader>et", export_with("parts"), {mode = nx, desc = "Export the parts: one file for each part"})
map("<leader>er", export_with("regions"), {mode = nx, desc = "Export the regions: one file for each region"})
map(
  "<leader>ep",
  function()
    local from_visual = keymap.mode == "x" and selection.get() ~= nil
    if from_visual then
      keymap.set_mode("n")
    end
    paw.export.pick(from_visual and "'<,'>" or nil)
  end,
  {mode = nx, desc = "Pick an export preset: its plan shows, Enter exports"}
)
map(
  "<leader>ee",
  function()
    if not paw.export.again() then
      paw.notify("no export yet: " .. keymap.hint_key("<leader>em") .. " exports the mix", "warn")
    end
  end,
  {desc = "Export again, with the words of the last export"}
)
-- `.` repeats the last change; `<leader>.` adjusts it: a panel shows its parameters (paw/views/adjust.tl).
-- With no command to adjust, the command line says why.
map(
  "<leader>.",
  function()
    if not require("paw.views.adjust").open() then
      paw.commands.run("cmdline", {text = paw.commands.adjusting() or "adjust "} as contracts.CommandArgs)
    end
  end,
  {desc = "Adjust the last command: change its parameters in place of its undo step", repeatable = false}
)
-- What other programs have taught the fingers.
map("<Del>", function() keymap.normal("x") end, {desc = "Delete what is under the cursor"})
-- On a selection it is the operator: what the Delete key does anywhere else.
map("<Del>", function() keymap.normal("d") end, {mode = "x", desc = "Delete the selection"})
map("<C-z>", "undo", {mode = nx, desc = "Undo", repeatable = false})
map("<C-y>", "redo", {mode = nx, desc = "Redo", repeatable = false})
-- As in Vim: text that another program wrote on the terminal goes away.
map("<C-l>", function() api.ui_repaint() end, {mode = nx, desc = "Draw the whole screen again", repeatable = false})
map("zi", "zoom by=2", {mode = nx, desc = "Zoom in"})
map("zo", "zoom by=0.5", {mode = nx, desc = "Zoom out"})
map("z]", "grid by=2", {mode = nx, desc = "Coarser grid"})
map("z[", "grid by=0.5", {mode = nx, desc = "Finer grid"})

--- Whole parts from a row down, as a region.
local function rows(first: number, n?: integer): Region
  return {view = "arrange", kind = "line", r0 = first, r1 = first + (n or 1) - 1, c0 = 0, c1 = 0}
end

--- Put the cursor on the part now at a row, after parts came or went.
local function settle(row: number)
  local list = paw.scope.parts()
  if #list > 0 then
    cursor.set_part(list[math.floor(util.clamp(row, 1, #list))])
  end
end

-- Parts can be driven from the arrange view and the mixer alike. The
-- mixer's motions, values and operators are in paw/mixer_rows.tl: its
-- strips are a grid of rows.
for _, name in ipairs({"arrange", "mixer"}) do
  local function vmap(lhs: string, rhs: Rhs, desc: string, opts?: MapOptions)
    map(lhs, rhs, scoped(name, desc, opts))
  end
  vmap("O", "part.add above=true", "Add a part above")
  if name == "arrange" then
    vmap("M", "part.mute", "Mute the part")
    vmap("s", "part.solo", "Solo")
  end
  vmap("r", "part.armed", "Arm for recording")
  vmap("<A-i>", "part.monitor", "Hear the input without arming")
  local both: MapOptions = name == "arrange" and {mode = nx} or nil
  vmap("<A-j>", "part.move by=1", "Move the part down", both)
  vmap("<A-k>", "part.move by=-1", "Move the part up", both)
  vmap("a", "device.add", "Add a device")
end
local function tmap(lhs: string, rhs: Rhs, desc: string, opts?: MapOptions)
  map(lhs, rhs, scoped("arrange", desc, opts))
end
tmap("j", "cursor.down", "Next part", linewise)
tmap("k", "cursor.up", "Previous part", linewise)
tmap("<Down>", "cursor.down", "Next part", linewise)
tmap("<Up>", "cursor.up", "Previous part", linewise)
tmap("gg", "cursor.first_part", "First part, or part N", far_lines)
tmap("G", "cursor.last_part", "Last part, or part N", far_lines)
--- What the values of the thing under the cursor change, by `n` steps: a
--- MIDI clip, an audio clip, or the part on a cell with no clip.
local record CursorValues
  main: function(n: integer)
  second: function(n: integer)
end
--- The arguments `by=n` of a command.
local function by_args(n: number): contracts.CommandArgs
  local args: contracts.CommandArgs = {}
  args["by"] = n
  return args
end
local CURSOR_VALUES: {string: CursorValues} = {
  midi = {
    main = function(n: integer) command.run("clip.transpose", by_args(n)) end,
    second = function(n: integer) command.run("clip.velocity", by_args(10 * n)) end,
  },
  audio = {main = function(n: integer) command.run("clip.gain.by", {tostring(n)}) end},
  part = {
    main = function(n: integer) command.run("part.volume", by_args(n)) end,
    second = function(n: integer) command.run("part.pan", by_args(0.1 * n)) end,
  },
}

--- A key of the main or the `second` value of the thing under the cursor,
--- in the direction `dir`, a step for each of the count. On a MIDI clip
--- the main value is the pitch of its notes and the second their velocity.
--- On an audio clip the main value is its gain. On a cell with no clip
--- they are the volume and the pan of the part, as in the mixer.
local function cursor_value(second: boolean, dir: integer): function(KeyContext)
  return function(ctx: KeyContext)
    local clip = cursor.clip()
    local thing = not clip and "part" or paw.clip_kinds.can(clip.kind, "notes") and "midi" or "audio"
    local values = CURSOR_VALUES[thing]
    local change = second and values.second or values.main
    if second and not values.second then
      return paw.notify(clip.name .. " is an audio clip: it has no second value, only its gain (+ and -)", "warn")
    end
    change(dir * (ctx.count or 1))
  end
end
tmap(
  "+", cursor_value(false, 1), "Up a step: the clip's notes a semitone, its gain or the volume a dB", {role = "main+"}
)
tmap(
  "-",
  cursor_value(false, -1),
  "Down a step: the clip's notes a semitone, its gain or the volume a dB",
  {role = "main-"}
)
tmap("<C-a>", cursor_value(false, 1), "Up a step for each of the count", {role = "main+"})
tmap("<C-x>", cursor_value(false, -1), "Down a step for each of the count", {role = "main-"})
tmap("}", cursor_value(true, 1), "Louder notes of the clip, or pan the part right", {role = "second+"})
tmap("{", cursor_value(true, -1), "Softer notes of the clip, or pan the part left", {role = "second-"})
keymap.classic("<C-a>", "clip.transpose by=1", {view = "arrange", desc = "Transpose the clip up a semitone"})
keymap.classic("<C-x>", "clip.transpose by=-1", {view = "arrange", desc = "Transpose the clip down a semitone"})
require("paw.mixer_rows")

--- The context that `<leader>za` gives `:cmdline`: the mode of the key.
local record ModeContext is contracts.CommandContext
  mode: string
end
--- The scrolls of the arrange view that `zz` `zs` `ze` run.
local record Scrolls
  center: function(self: Scrolls)
  place: function(self: Scrolls, right?: boolean)
end
local function arrange_view(): Scrolls
  return paw.ui.views:get("arrange") as Scrolls
end

-- Arrange: motions.
amap("l", "cursor.right", "Right one grid step", motion)
amap("h", "cursor.left", "Left one grid step", motion)
amap("<Right>", "cursor.right", "Right one grid step", motion)
amap("<Left>", "cursor.left", "Left one grid step", motion)
amap("w", "cursor.next_clip", "Start of the next clip", motion)
amap("b", "cursor.prev_clip", "Start of this clip, or the one before", motion)
amap("e", "cursor.clip_end", "The last cell of this clip, or of the next", inclusive)
amap("W", "cursor.next_bar", "Next bar", motion)
amap("B", "cursor.prev_bar", "Previous bar", motion)
amap("E", "cursor.bar_end", "The last cell of the bar", inclusive)
amap("0", "cursor.start", "Start of the project", motion)
amap("^", "cursor.first_clip", "Start of the part's first clip", motion)
amap("$", "cursor.end", "End of the part's last clip", motion)
amap("|", "cursor.bar", "Bar N", far)
amap("gP", "cursor.to_playhead", "Cursor to the playhead", far)
amap("<C-d>", function(ctx: KeyContext) cursor.move_part(4 * (ctx.count or 1)) end, "Four parts down", linewise)
amap("<C-u>", function(ctx: KeyContext) cursor.move_part(-4 * (ctx.count or 1)) end, "Four parts up", linewise)
amap(
  "*",
  function()
    local clip = cursor.clip()
    if clip then
      keymap.search(util.escape_name(clip.name), 1)
    end
  end,
  "Next clip with this one's name",
  far
)
amap("zz", function() arrange_view():center() end, "Scroll the cursor to the middle")
amap("zs", function() arrange_view():place(false) end, "Scroll the cursor to the left")
amap("ze", function() arrange_view():place(true) end, "Scroll the cursor to the right")
-- Groups of parts.
amap("<leader>tG", "part.ungroup", "Take the part out of its group; dissolve a group")
-- Folds (paw/folds.tl): view state of this window, as Vim's. `zo` stays
-- zoom out; `za` opens.
amap("za", "fold.toggle", "Fold the group or fold at the cursor, or open it")
amap("zc", "fold.close", "Fold the group or fold at the cursor")
amap("zd", "fold.delete", "Delete the fold at the cursor (its parts stay)")
amap("zE", "fold.clear", "Delete every fold of this window")
keymap.operator(
  "zf",
  function(sel: Selection)
    local f, why = paw.folds.make(paw.scope.of_region(selection.span(sel)))
    if not f then
      return paw.notify(why, "warn")
    end
    paw.notify(
      string.format("folded %s (%s) · `za` opens it, `zd` deletes it", paw.folds.name(f), paw.folds.describe(f))
    )
  end,
  {
    view = "arrange",
    repeatable = false,
    desc = "Fold a region (zfar) into a column, a group (zfag) or parts (Vjjzf) into one line, a block into one cell",
  }
)
amap("zm", "fold.more", "Fold one more level of regions")
amap("zr", "fold.less", "Open one more level of regions")
-- Scopes (paw/scope.tl): `zn` enters what a motion covers in this window,
-- `znn` the innermost scope at the cursor; `zw` goes up, `zW` to the song,
-- `]z` `[z` to the scopes beside. The `<leader>z` keys open and name them.
keymap.operator(
  "zn",
  function(sel: Selection, ctx: KeyContext)
    local region = selection.span(sel)
    local spec: contracts.Scope
    if ctx.keys == "znn" then
      spec = paw.scope.at_cursor()
      if not spec then
        return paw.notify("nothing smaller to enter at the cursor: `zw` goes up", "warn")
      end
    else
      spec = paw.scope.of_region(region)
      if not spec then
        return paw.notify("that is all that the window shows: nothing to enter", "warn")
      end
    end
    local ok, err = pcall(paw.scope.enter, spec)
    if not ok then
      return paw.notify(tostring(err), "warn")
    end
    paw.notify(paw.scope.describe() .. " · `zw` goes back")
  end,
  {
    view = "arrange",
    repeatable = false,
    desc = "Enter a scope in this window: znar the region, znag the group, znit the part, znn the innermost at the cursor",
  }
)
amap("zw", "widen", "Up one level of scope")
amap("zW", "widen!", "Up to the whole song")
-- The scope at the cursor, or the selection's, in a new window.
for _, how in ipairs({{"s", "split", "split"}, {"v", "vsplit", "vertical split"}, {"t", "tab", "tab"}}) do
  map(
    "<leader>z" .. how[1],
    function()
      local spec: contracts.Scope
      if keymap.mode == "x" then
        local sel = selection.get()
        keymap.set_mode("n")
        spec = sel and paw.scope.of_region(selection.span(sel))
      end
      local ok, err = pcall(paw.scope.open, how[2], spec)
      if not ok then
        return paw.notify(tostring(err), "warn")
      end
      paw.notify(paw.scope.describe())
    end,
    {mode = nx, desc = "The scope at the cursor, or the selection, in a new " .. how[3]}
  )
end
-- Subprojects (paw/nest.tl): `<leader>za` adds one here, and asks its
-- name, its bars and its meter on the command line (`Ballad 8 6/8`).
map(
  "<leader>zp",
  "nest.promote",
  {desc = "Promote the subproject at the cursor to a view: its parts come back into the song"}
)
map(
  "<leader>za",
  function()
    local text = keymap.mode == "x" and "'<,'>nest.new " or "nest.new "
    paw.commands.run("cmdline", {text = text} as contracts.CommandArgs, {mode = keymap.mode} as ModeContext)
  end,
  {mode = nx, desc = "Add a subproject with its own row and parts: type its name, bars and meter"}
)
-- Save the window's view as a subproject: `<leader>zw` per part (`.` saves
-- the next view beside it), `<leader>zW` with a row of its own.
map(
  "<leader>zw",
  function(ctx: KeyContext) paw.commands.run("scope.write"); keymap.repeat_as(keymap.parse("]z" .. ctx.keys)) end,
  {desc = "Save this view as a subproject: the rows play its clips through their own devices"}
)
map(
  "<leader>zW", "scope.write!", {desc = "Save this view as a subproject with its own row: its parts and devices go in"}
)
amap("]z", "scope.next", "The next scope beside this one: region, group, part", {motion = true, mode = "n"})
amap("[z", "scope.prev", "The scope before this one, beside it", {motion = true, mode = "n"})
-- VCAs, and the faders of a group moving together.
amap("<leader>tx", "vca.dissolve", "Take the VCA at the cursor away")
amap("<leader>tl", "group.link", "Link the faders of the group's members")
amap("<leader>ts", "send", "Send the part's sound to another as well")
-- Freeze (paw/freeze.lua): the part, or the selected parts, plays a render of itself.
for lhs, name in pairs({["<leader>tf"] = "freeze", ["<leader>tF"] = "unfreeze"}) do
  map(
    lhs,
    function()
      local from_visual = keymap.mode == "x" and selection.get() ~= nil
      if from_visual then
        keymap.set_mode("n")
      end
      paw.commands.exec((from_visual and "t'<,'>" or "") .. name)
    end,
    {
      view = "arrange",
      mode = nx,
      desc = name == "freeze" and "Freeze the part, or the selected parts: its devices rest"
        or "Unfreeze the part, or the selected parts: its devices play again",
    }
  )
end
amap("<leader>to", "part.output", "Choose where the part's sound goes")
amap("<leader>tS", "lane.strip toggle", "Give the clip lane at the cursor a strip of its own, or take it away")
map(
  "<leader>tb",
  "bounce",
  {
    view = "arrange",
    mode = nx,
    desc = "Bounce the part, or the selected parts, to a new audio part and mute them",
  }
)
amap("zM", "fold.closeall", "Fold every group and fold of this window")
amap("zR", "fold.openall", "Open every group and fold of this window")
amap("zl", "scroll by=1", "Scroll a bar later")
amap("zh", "scroll by=-1", "Scroll a bar earlier")

-- Arrange: text objects.
local function aobject(lhs: string, fn: KeymapModule.TextObject, desc: string, opts?: MapOptions)
  keymap.textobject(lhs, fn, scoped("arrange", desc, opts))
end
local function on_row(c0: number, c1: number): Region
  local row = cursor.row() or 1
  return {view = "arrange", kind = "char", r0 = row, r1 = row, c0 = c0, c1 = c1}
end
aobject(
  "ic",
  function(): Region, {ObjectRef}
    local clip = cursor.clip()
    if clip then
      return on_row(clip.start, clip.start + clip.length)
    end
  end,
  "The clip under the cursor",
  {action = "object.clip"}
)
aobject(
  "ac",
  function(): Region, {ObjectRef}
    local clip = cursor.clip()
    if not clip then
      return
    end
    -- With the silence after it, up to the next clip.
    local c1 = clip.start + clip.length
    local finish = c1
    for _, other in ipairs(clip:part():clips()) do
      if other.start >= c1 - 1e-9 and (finish == c1 or other.start < finish) then
        finish = other.start
      end
    end
    return on_row(clip.start, finish)
  end,
  "The clip and the gap after it"
)
for _, lhs in ipairs({"ib", "ab"}) do
  aobject(
    lhs,
    function(ctx: KeyContext): Region, {ObjectRef}
      local n = paw.time.bar_of(cursor.beat)
      return on_row(paw.time.bar_start(n), paw.time.bar_start(n + (ctx.count or 1)))
    end,
    "This bar, or N bars from it"
  )
end
for _, lhs in ipairs({"il", "al"}) do
  aobject(
    lhs,
    function(): Region, {ObjectRef}
      return on_row(paw.time.local_beat(transport.loop_start), paw.time.local_beat(transport.loop_end))
    end,
    "The loop"
  )
end
-- A region: its time on this part (`ir`), or on every part (`ar`), so
-- `dar` empties the region in the whole song and keeps the region itself.
-- The innermost region at the cursor; with a count, the region around it
-- (`2ar`), as Vim's `2a(`.
--- A stretch of time cut at the edges of the window's scope (`paw.scope`)
--- when it has time: a text object takes only what the scope shows.
local function in_scope(c0: number, c1: number): number, number
  local from, to = paw.scope.span()
  if from then
    return math.max(c0, from), math.min(c1, to)
  end
  return c0, c1
end
local function region_here(ctx: KeyContext): types.Region
  local r = paw.regions.at_cursor(ctx.count)
  if not r then
    paw.notify("the cursor is in no region", "warn")
  end
  return r
end
aobject(
  "ir",
  function(ctx: KeyContext): Region, {ObjectRef}
    local r = region_here(ctx)
    if r then
      return on_row(in_scope(paw.regions.window_span(r)))
    end
  end,
  "The region the cursor is in, on this part (2ir: the region around it)"
)
aobject(
  "ar",
  function(ctx: KeyContext): Region, {ObjectRef}
    local r = region_here(ctx)
    local n = #paw.groups.rows()
    if r and n > 0 then
      local c0, c1 = in_scope(paw.regions.window_span(r))
      return {
        view = "arrange",
        kind = "block",
        r0 = 1,
        r1 = n,
        c0 = c0,
        c1 = c1,
        scope = {kind = "region", id = r.id},
      }
    end
  end,
  "The region the cursor is in, on every part of the scope (2ar: the region around it)"
)
for _, lhs in ipairs({"it", "at"}) do
  aobject(
    lhs,
    function(): Region, {ObjectRef}
      local row = cursor.row() or 1
      local c0, c1 = in_scope(edit.arrange.span(rows(row)))
      if c1 > c0 then
        local reg = on_row(c0, c1)
        local id = cursor.part_id()
        reg.scope = id and not songmaster.is(id) and {kind = "part", id = id} or nil
        return reg
      end
    end,
    "Everything on the part"
  )
end
for _, lhs in ipairs({"ie", "ae"}) do
  aobject(
    lhs,
    function(): Region, {ObjectRef}
      local n = #paw.groups.rows()
      local c0, c1 = paw.scope.span()
      if not c0 then
        c0, c1 = 0, paw.project.length
      end
      if n == 0 or c1 <= c0 then
        return
      end
      return {view = "arrange", kind = "block", r0 = 1, r1 = n, c0 = c0, c1 = c1, entire = true}
    end,
    "The entire project, or the entire scope in a narrowed window"
  )
end

-- Arrange: operators.
-- An operator acts on parts and clips: on the master, which has no clips
-- and no place in the list of parts, it says so.
--- An operator of the arrange view: `fn(region, ctx, only)` on each range
--- of the selection, or on the span of a selection of clips with `only`
--- the set of their ids.
local function aop(lhs: string, fn: function(Region, KeyContext, {integer: boolean}), desc: string, opts?: MapOptions)
  keymap.operator(
    lhs,
    function(sel: Selection, ctx: KeyContext)
      local n = #paw.groups.rows()
      if cursor.on_master() or (n > 0 and selection.span(sel).r0 > n) then
        return paw.notify("the master part has no clips and stays: move to a part with `k`", "warn")
      end
      return on_set(sel, ctx, selection.ids, fn)
    end,
    scoped("arrange", desc, opts)
  )
end
--- What a delete or a yank in the arrange view of `sel` took, in words:
--- `verb` and the parts, the members or the beats of `value`.
local function say_taken(verb: string, value: Register, sel: Selection)
  if not value then
    return
  end
  local said = value.kind == "pieces" and verb .. " " .. selection.count_words(sel)
    or api.taken_said(verb, value as types.Meta)
  if said then
    paw.notify(said)
  end
end
--- Remove the automation lane of the cursor's row, when the operator's own
--- key names that one row: `dd` there means the lane and not its part.
--- False when it is not so.
local function remove_lane_row(sel: Selection): boolean
  local id = cursor.lane_id()
  local region = sel.members[1].region
  if not id or not region or region.made or region.kind ~= "line" or region.r0 ~= region.r1 then
    return false
  end
  local lane = paw.lane(id)
  local name, part = paw.lanes.name(id), lane:part()
  lane:remove()
  cursor.set_part(part.id)
  paw.notify(string.format("deleted the lane %s of %s; the part and its clips stay", name, part.name))
  return true
end
--- An operator of the arrange view that fills the register once for the
--- whole selection: `take(region, ctx, only)` gives the value of a member.
--- `opts.verb` says what it took, and `opts.action` names the built-in
--- operator that the kernel runs in its place when it can.
--- The options of `aop_register`: what it says it took, and the kernel's action.
local record RegisterOptions
  verb: string
  action: string
end
local function aop_register(
  lhs: string, take: (function(Region, KeyContext, {integer: boolean}): Register), desc: string, opts?: RegisterOptions
)
  opts = opts or {}
  keymap.operator(
    lhs,
    function(sel: Selection, ctx: KeyContext)
      local n = #paw.groups.rows()
      if cursor.on_master() or (n > 0 and selection.span(sel).r0 > n) then
        return paw.notify("the master part has no clips and stays: move to a part with `k`", "warn")
      end
      if opts.action == "operator.delete" and remove_lane_row(sel) then
        return
      end
      local value = to_register(sel, ctx, selection.ids, take)
      if opts.verb then
        say_taken(opts.verb, value, sel)
      end
    end,
    {view = "arrange", desc = desc, action = opts.action}
  )
end
aop_register(
  "d",
  function(region: Region, _: KeyContext, only: {integer: boolean}): Register
    local value = edit.arrange.delete(region, only)
    if region.kind == "line" and not only then
      settle(region.r0)
    end
    return value
  end,
  "Delete",
  {verb = "deleted", action = "operator.delete"}
)
keymap.operator(
  "y",
  function(sel: Selection, ctx: KeyContext)
    local value = to_register(
      sel,
      ctx,
      selection.ids,
      function(region: Region, _: KeyContext, only: {integer: boolean}): Register
        return edit.arrange.yank(region, only)
      end,
      true
    )
    say_taken("yanked", value, sel)
  end,
  {view = "arrange", desc = "Yank", action = "operator.yank"}
)
aop_register(
  "c",
  function(region: Region, ctx: KeyContext, only: {integer: boolean}): Register
    local c0, c1 = edit.arrange.span(region)
    if c1 - c0 < 1e-9 then
      c0, c1 = cursor.beat, cursor.beat + paw.opt.clip_length
    end
    local chars = util.shallow_copy(region)
    chars.kind, chars.c0, chars.c1 = "char", c0, c1
    local removed = edit.arrange.delete(chars, only)
    if not on_primary(ctx) then
      return removed
    end
    local part = need_part()
    if not part then
      return removed
    end
    cursor.set_beat(c0)
    -- The new clip takes the name of the one it replaces.
    local first = removed.rows[1] and removed.rows[1][1]
    roll:edit(part:add_clip({start = c0, length = c1 - c0, name = first and first.name or nil}))
    keymap.set_mode("i")
    return removed
  end,
  "Change: empty it and enter notes",
  {action = "operator.change"}
)
--- Move a region's clips by grid steps, each keeping its offset from the
--- grid, and the cursor with them so that `.` finds them again.
local function shift(region: Region, steps: integer, only: {integer: boolean}, ctx: KeyContext)
  local by = edit.arrange.shift(region, steps, only)
  if region.kind ~= "line" and on_primary(ctx) then
    cursor.set_tick(cursor.tick + paw.timegrid.tick(by))
  end
end
aop(
  ">",
  function(region: Region, ctx: KeyContext, only: {integer: boolean})
    shift(region, ctx.mode == "x" and ctx.count or 1, only, ctx)
  end,
  "Move clips later"
)
aop(
  "<lt>",
  function(region: Region, ctx: KeyContext, only: {integer: boolean})
    shift(region, -(ctx.mode == "x" and ctx.count or 1), only, ctx)
  end,
  "Move clips earlier"
)
aop(
  "=",
  function(region: Region, _: KeyContext, only: {integer: boolean}) edit.arrange.quantize(region, only) end,
  "Snap clips and their notes to the grid"
)
aop(
  "gc",
  function(region: Region, _: KeyContext, only: {integer: boolean}) edit.arrange.mute(region, only) end,
  "Mute or unmute",
  {role = "mute"}
)
keymap.operator(
  "gl",
  function(sel: Selection)
    local region = selection.span(sel)
    local c0, c1 = edit.arrange.span(region)
    if c1 <= c0 then
      return
    end
    paw.cmd("transport.loop_beats", {c0, c1})
  end,
  {view = "arrange", desc = "Set the playback loop to this and turn looping on"}
)

-- Arrange: what is done so often that it has a key of its own.
amap("x", function() keymap.normal("dic") end, "Delete the clip", {action = "edit.delete_clip"})
amap("D", function() keymap.normal("d$") end, "Delete to the end of the part")
amap("C", function() keymap.normal("c$") end, "Change to the end of the part")
amap("Y", function() keymap.normal("y$") end, "Yank to the end of the part")
amap(
  "p",
  function(ctx: KeyContext) edit.arrange.paste(keymap.getreg(ctx.register) as Yanked, false, ctx.count) end,
  "Paste after the clip, or parts below",
  {action = "edit.paste"}
)
amap(
  "P",
  function(ctx: KeyContext) edit.arrange.paste(keymap.getreg(ctx.register) as Yanked, true, ctx.count) end,
  "Paste at the cursor, or parts above",
  {action = "edit.paste_before"}
)
amap("&", "clip.duplicate", "Repeat the clip after itself")
amap("<leader>cl", "clip.link", "Put a linked copy after the clip: an edit of one changes all")
amap("<leader>cu", "clip.unlink", "Take the clip out of its link")
amap("~", "clip.mute", "Mute or unmute the clip")
amap("S", "clip.split", "Split the clip at the cursor")
amap("J", "clip.join", "Join the clip with those over it, or with the next one")
amap(
  "<CR>",
  function()
    if #paw.scope.parts() > 0 or not paw.autosave.open_without() then
      paw.commands.exec("clip.edit")
    end
  end,
  "Edit the clip: its notes in the piano roll, its sound in the audio clip view",
  {action = "clip.edit"}
)
amap(
  "i",
  function() paw.insert.start() end,
  "Insert mode: m a MIDI clip, a an automation point, r a region, ' a mark; Enter enters notes"
)
amap("grc", "clip.rename", "Rename the clip")
amap("gw", "clip.warp", "Put a warp marker on the audio clip at the cursor")
amap("gW", "clip.warp remove", "Take off the clip's warp marker nearest the cursor")
amap("L", "clip.move by=1", "Move the clip right")
amap("H", "clip.move by=-1", "Move the clip left")
amap("<A-l>", "clip.resize by=1", "Lengthen the clip")
amap("<A-h>", "clip.resize by=-1", "Shorten the clip")
amap("A", "lane.add", "Add a volume automation point at the cursor")
amap("<leader>at", "lane.toggle", "Turn volume automation off or on")
amap("<leader>aw", "lane.write", "Write automation by moving things while playing, or stop")
amap("<leader>am", "automation", "The part's automation mode: read, touch, latch, write, off in turn")
amap("]t", "take next", "The clip's next take, or of each selected clip with takes", {mode = nx})
amap("[t", "take prev", "The clip's take before, or of each selected clip with takes", {mode = nx})
amap("zT", "tempo.lane", "Show or hide the tempo curve under the ruler")
amap("zt", "take.lanes", "Show the part's takes as lanes under its clips, or hide them")
paw.takes.key_name = keymap.human
--- A key of a take lane row: the second value is the take that plays the
--- piece under the cursor, and the local leader comps to the take of the row.
local function takemap(lhs: string, rhs: Rhs, desc: string, opts?: MapOptions)
  map(lhs, rhs, scoped("arrange.take", desc, opts))
end
takemap("}", "take next", "The next take plays the piece under the cursor", {role = "second+"})
takemap("{", "take prev", "The take before plays the piece under the cursor", {role = "second-"})
takemap(
  "<localleader>c",
  "take.comp",
  "This lane's take plays over the selection, or in the piece under the cursor",
  {mode = nx}
)
amap("]r", "region.next", "The next region at the level of the one the cursor is in", far)
amap("[r", "region.prev", "The region before, at the level of the one the cursor is in", far)
amap("gX", "region.remove", "Remove the region the cursor is in; its clips stay")
amap("<leader>ax", "lane.clear", "Clear the volume automation")

-- Arrange: on a selection.
-- `role` as in normal mode: `}` `{` run at once, as they do there.
local function ax(lhs: string, fn: function(Region, KeyContext, {integer: boolean}), desc: string, role?: string)
  map(
    lhs,
    nil,
    {
      view = "arrange",
      mode = "x",
      operator = function(sel: Selection, ctx: KeyContext) on_set(sel, ctx, selection.ids, fn) end,
      desc = desc,
      role = role,
    }
  )
end
map(
  "x",
  nil,
  {
    view = "arrange",
    mode = "x",
    desc = "Delete",
    operator = function(sel: Selection, ctx: KeyContext)
      to_register(
        sel,
        ctx,
        selection.ids,
        function(region: Region, _: KeyContext, only: {integer: boolean}): Register
          return edit.arrange.delete(region, only)
        end
      )
    end,
  }
)
map(
  "p",
  nil,
  {
    view = "arrange",
    mode = "x",
    desc = "Replace with the register",
    operator = function(sel: Selection, ctx: KeyContext)
      replace_each(
        sel,
        ctx,
        selection.ids,
        function(region: Region, c: KeyContext, only: {integer: boolean}, value: Yanked, several: boolean): Register
          local replaced = edit.arrange.delete(region, only)
          if region.kind == "line" and not only then
            settle(region.r0)
          end
          if several then
            cursor.set_part(paw.groups.rows()[math.floor(region.r0)])
            cursor.set_beat(region.c0)
          end
          edit.arrange.paste(value, true, c.count)
          return replaced
        end
      )
    end,
  }
)
ax(
  "J",
  function(region: Region, _: KeyContext, only: {integer: boolean})
    for _, id in ipairs(edit.arrange.parts(region)) do
      local c0, c1 = edit.arrange.span(region)
      edit.arrange.join(id, c0, c1, only)
    end
  end,
  "Join the clips"
)
map("S", "clip.split", {view = "arrange", mode = "x", desc = "Split the chosen clips at the cursor"})
ax(
  "~",
  function(region: Region, _: KeyContext, only: {integer: boolean}) edit.arrange.mute(region, only) end,
  "Mute or unmute"
)
ax(
  "M",
  function(region: Region, _: KeyContext, only: {integer: boolean}) edit.arrange.mute(region, only) end,
  "Mute or unmute"
)
map(
  "<CR>",
  nil,
  {
    view = "arrange",
    mode = "x",
    desc = "Edit the notes of the selected MIDI clips together",
    operator = function(sel: Selection)
      local ids: {integer} = {}
      local seen: {integer: boolean} = {}
      selection.each(
        sel,
        function(region: Region, member: Member)
          for _, part in ipairs(edit.arrange.parts(region)) do
            for _, c in ipairs(api.clip_list(part)) do
              local inside: boolean
              if member.ref then
                inside = member.ref.id == c.id
              else
                inside = region.kind == "line" or (c.start < region.c1 - 1e-9 and c.start + c.length > region.c0 + 1e-9)
              end
              if inside and c.kind == "midi" and not seen[c.id] then
                seen[c.id] = true
                table.insert(ids, 1, c.id)
              end
            end
          end
        end
      )
      local under = paw.cursor.clip()
      paw.roll_clips.open(ids, under and under.id)
    end,
  }
)
-- The main value of what is selected: whole parts (`V`) their volume, a
-- stretch of time the pitch of the notes that start in it; the second the parts' pan.
local function main_value(sign: integer): function(Region, KeyContext, {integer: boolean})
  return function(region: Region, ctx: KeyContext, only: {integer: boolean})
    local n = sign * (ctx.count or 1)
    if region.kind ~= "line" or only then
      return edit.arrange.transpose(region, n, only)
    end
    common.change_parts(paw.groups.sounding(edit.arrange.parts(region)), "volume", n)
  end
end
--- The parts of a region, or of the clips `only`.
local function parts_of(region: Region, only: {integer: boolean}): {integer}
  if not only then
    return edit.arrange.parts(region)
  end
  local out: {integer} = {}
  local seen: {integer: boolean} = {}
  for id in pairs(only) do
    local part = api.clip_get(id).part
    if not seen[part] then
      seen[part], out[#out + 1] = true, part
    end
  end
  table.sort(out)
  return out
end
local function pan_value(sign: integer): function(Region, KeyContext, {integer: boolean})
  return function(region: Region, ctx: KeyContext, only: {integer: boolean})
    common.change_parts(paw.groups.sounding(parts_of(region, only)), "pan", 0.1 * sign * (ctx.count or 1))
  end
end
ax("<C-a>", main_value(1), "Parts louder, or the notes in the selection up")
ax("<C-x>", main_value(-1), "Parts softer, or the notes in the selection down")
ax("+", main_value(1), "Parts louder, or the notes in the selection up")
ax("-", main_value(-1), "Parts softer, or the notes in the selection down")
ax("}", pan_value(1), "Pan the parts right", "second+")
ax("{", pan_value(-1), "Pan the parts left", "second-")
ax(
  "L",
  function(region: Region, ctx: KeyContext, only: {integer: boolean}) shift(region, ctx.count or 1, only, ctx) end,
  "Move the clips right"
)
ax(
  "H",
  function(region: Region, ctx: KeyContext, only: {integer: boolean}) shift(region, -(ctx.count or 1), only, ctx) end,
  "Move the clips left"
)

-- Devices view: its rows are devices and parameters (paw/device_rows.lua).
paw.device_rows = require("paw.device_rows")

-- Piano roll: motions.
local function pmap(lhs: string, rhs: Rhs, desc: string, opts?: MapOptions)
  map(lhs, rhs, scoped("pianoroll", desc, opts))
end
local noteobj = require("paw.note_objects")
--- The notes of the roll, and the one under the cursor among them.
local function here(): {ObjectNote}, ObjectNote
  if not roll:clip() then
    return nil
  end
  local notes = roll:ordered()
  local _, place, portion = roll:note_at(roll.pitch, roll:beat())
  if place then
    for _, n in ipairs(notes) do
      if n.clip == portion.id and n.place == place then
        return notes as {ObjectNote}, n as ObjectNote
      end
    end
  end
  return notes as {ObjectNote}
end
--- A grid motion of the roll: `h` `l` go to the lines of the song's grid
--- (paw/motion.tl, rule 1).
local function move_time(dir: integer): function(Context)
  return function(ctx: Context) roll:move_time(dir, ctx.count or 1) end
end
--- A move by rows of the roll: `j` `k` keep the time (rule 3).
local function move_pitch(dpitch: integer): function(Context)
  return function(ctx: Context) roll:move_pitch(dpitch * (ctx.count or 1)) end
end
--- A move by the rows that show: a gap row of folded rows is one row.
local function move_row(drow: integer): function(Context)
  return function(ctx: Context) roll:move_row(drow * (ctx.count or 1)) end
end
command("roll.left", move_time(-1), {desc = "Left to the grid line before"})
command("roll.right", move_time(1), {desc = "Right to the next grid line"})
command("roll.down", move_row(-1), {desc = "Down a row"})
command("roll.up", move_row(1), {desc = "Up a row"})
command("roll.octave_down", move_pitch(-12), {desc = "Down an octave"})
command("roll.octave_up", move_pitch(12), {desc = "Up an octave"})
pmap("h", "roll.left", "Left to the grid line before", motion)
pmap("l", "roll.right", "Right to the next grid line", motion)
pmap("j", "roll.down", "Down a row", linewise)
pmap("k", "roll.up", "Up a row", linewise)
pmap("<Left>", "roll.left", "Left to the grid line before", motion)
pmap("<Right>", "roll.right", "Right to the next grid line", motion)
pmap("<Down>", "roll.down", "Down a row", linewise)
pmap("<Up>", "roll.up", "Up a row", linewise)
pmap("zx", function() roll:fold("fit") end, "Fit the time and the rows to the notes")
pmap("zM", function() roll:fold("close") end, "Hide every empty row")
pmap("zR", function() roll:fold("open") end, "Open every row")
pmap("za", function() roll:fold("toggle") end, "Open the gap row at the cursor, or fold the empty rows there")
pmap("zK", function() roll:fold("scale") end, "Show the rows of the key's scale and the rows with notes")
pmap("<localleader>T", function() roll:toggle_tools() end, "Show or hide the row of tools")
-- An octave is half a page of pitches: `Ctrl-d` `Ctrl-u`, as in Vim. `K`
-- describes, as in every view.
pmap("<C-d>", "roll.octave_down", "Down an octave", linewise)
pmap("<C-u>", "roll.octave_up", "Up an octave", linewise)
keymap.classic("J", "roll.octave_down", {view = "pianoroll", desc = "Down an octave", motion = true, linewise = true})
keymap.classic("K", "roll.octave_up", {view = "pianoroll", desc = "Up an octave", motion = true, linewise = true})
pmap("w", function(ctx: KeyContext) roll:to_note(1, ctx.count) end, "Next note", motion)
pmap("b", function(ctx: KeyContext) roll:to_note(-1, ctx.count) end, "Previous note", motion)
pmap(
  "e",
  function(ctx: KeyContext) roll:to_note_end(ctx.count) end,
  "The last cell of this note, or of the next",
  inclusive
)
pmap("|", "cursor.bar", "Bar N", far)
pmap("W", function(ctx: KeyContext) roll:to_bar(ctx.count or 1) end, "Next bar", motion)
pmap("B", function(ctx: KeyContext) roll:to_bar(-(ctx.count or 1)) end, "Previous bar", motion)
pmap("0", function() roll:set(nil, (roll:span())) end, "Start of the clip", motion)
pmap("^", function() roll:to_edge(1) end, "The first note", motion)
pmap("$", function() roll:to_edge(-1) end, "End of the clip", motion)
pmap("gg", function() roll:to_extreme(1) end, "The highest note", far_lines)
pmap("G", function() roll:to_extreme(-1) end, "The lowest note", far_lines)
pmap("*", function() keymap.search(paw.music.name(roll.pitch), 1) end, "Next note of this pitch", far)
-- The phrases, as Vim's sentences: `)` the next, `(` the start of this
-- one or the one before.
--- Go to the exact start of the `count`-th of `things` after the cursor
--- (`dir` 1) or before it (-1), each `{ start, pitch }` with its start in
--- the roll's beats (paw/motion.tl, rule 2). Gives false when there is none.
--- A thing that `to_start` goes to: where it starts, and its pitch.
local record Start
  start: number
  pitch: integer
end
local function to_start(things: {Start}, dir: integer, count: integer): boolean
  local origin = roll:origin()
  local ticks: {integer} = {}
  for i, thing in ipairs(things) do
    ticks[i] = origin + paw.timegrid.tick(thing.start)
  end
  local to = paw.motion.object(ticks, dir, count, roll.tick)
  if not to then
    return false
  end
  for i, t in ipairs(ticks) do
    if t == to then
      roll:set(things[i].pitch)
      break
    end
  end
  roll:set_tick(to)
  return true
end
local function to_phrase(dir: integer, count: integer)
  local notes = here()
  if not notes then
    return
  end
  local starts: {Start} = {}
  for i, p in ipairs(noteobj.phrases(notes as {ObjectNote}, paw.opt.phrase_rest)) do
    starts[i] = {start = p.start, pitch = p.notes[1].pitch}
  end
  if not to_start(starts, dir, count) then
    local lo, hi = roll:span()
    roll:set(nil, dir > 0 and hi or lo)
  end
end
-- The chords: `]c` the start of the next place where two or more notes
-- start together, `[c` of the one before (`ih` is the chord).
local function to_chord(dir: integer, count: integer)
  local notes = here()
  if not notes then
    return
  end
  local starts: {Start} = {}
  -- The lowest note of each chord: the first of the notes of one start.
  for i, n in ipairs(notes) do
    local before, after = notes[i - 1], notes[i + 1]
    local first = not before or not noteobj.together(before, n)
    if first and after and noteobj.together(after, n) then
      starts[#starts + 1] = n as Start
    end
  end
  to_start(starts, dir, count)
end
pmap("]c", function(ctx: KeyContext) to_chord(1, ctx.count) end, "Next chord", far)
pmap("[c", function(ctx: KeyContext) to_chord(-1, ctx.count) end, "Previous chord", far)
pmap("]f", function(ctx: KeyContext) to_phrase(1, ctx.count) end, "Next phrase", far)
pmap("[f", function(ctx: KeyContext) to_phrase(-1, ctx.count) end, "Start of this phrase, or the one before", far)
pmap("gp", "transport.to_cursor", "Playhead to the cursor")

-- Piano roll: text objects. The musical objects of the notes
-- (paw/note_objects.tl): `in` the note, `ih` the chord, `ip` the phrase,
-- `iv` the voice, `i=` the pitch, then `ib` the bar, `ic` the clip, `ir`
-- the region and `ie` everything. `a` takes in what surrounds the object. A count takes
-- more of them, and the same object again in visual mode takes one more.
local function pobject(lhs: string, fn: KeymapModule.TextObject, desc: string, action?: string)
  keymap.textobject(lhs, fn, {view = "pianoroll", desc = desc, action = action})
end
--- The region of `picked`. With `things`, and when the block holds other
--- notes, the notes too: a selection of notes. Else a plain block.
local function region_of(notes: {ObjectNote}, picked: {ObjectNote}, to?: number, things?: boolean): Region, {ObjectRef}
  local reg, refs = noteobj.region(picked, to)
  if not reg then
    return
  end
  if things then
    return reg, refs
  end
  local count = 0
  for _, n in ipairs(notes) do
    if n.pitch >= reg.r0 and n.pitch <= reg.r1 and n.start >= reg.c0 - 1e-9 and n.start < reg.c1 - 1e-9 then
      count = count + 1
    end
  end
  if count == #picked then
    return reg
  end
  return reg, refs
end
--- A stretch of the roll's time at every pitch.
local function stretch(c0: number, c1: number): Region
  return {view = "pianoroll", kind = "char", r0 = roll.pitch, r1 = roll.pitch, c0 = c0, c1 = c1}
end

for _, lhs in ipairs({"in", "an"}) do
  pobject(
    lhs,
    function(ctx: KeyContext): Region, {ObjectRef}
      local notes, at = here()
      if not at then
        return
      end
      -- The note, and with a count the next notes of its voice.
      local voice = noteobj.voice(notes, at)
      local first = 1
      for i, n in ipairs(voice) do
        if n == at then
          first = i
        end
      end
      local last = math.min(#voice, first + (ctx.count or 1) - 1)
      local picked = {}
      for i = first, last do
        picked[#picked + 1] = voice[i]
      end
      -- `an`: up to where the next note of the voice starts.
      local after = lhs == "an" and voice[last + 1]
      return region_of(notes, picked, after and after.start, lhs == "in")
    end,
    lhs == "in" and "The note under the cursor (2in: and the next of its voice)"
      or "The note and the rest after it, up to the next of its voice",
    lhs == "in" and "object.note" or "object.note_around"
  )
end
for _, lhs in ipairs({"ih", "ah"}) do
  pobject(
    lhs,
    function(ctx: KeyContext): Region, {ObjectRef}
      local notes, at = here()
      if not notes then
        return
      end
      local chord = noteobj.chords(notes, at, roll:beat(), ctx.count or 1)
      if #chord == 0 then
        return
      end
      if lhs == "ih" then
        return region_of(notes, chord, nil, true)
      end
      -- `ah`: the chord as the harmony reads it (a broken chord too): every
      -- note that starts while it holds, in the phrase of the chord. Where
      -- no chord is read, the notes that sound with these.
      local s0, s1, e1 = math.huge, -math.huge, -math.huge
      for _, n in ipairs(chord) do
        s0, s1, e1 = math.min(s0, n.start), math.max(s1, n.start), math.max(e1, n.start + n.length)
      end
      local base = roll:clip().start
      local h0, h1 = paw.harmony.at(base + s0), paw.harmony.at(base + s1)
      local from, to, starting = s0, e1, false
      if h0 and h1 then
        local phrases = noteobj.phrases(notes, paw.opt.phrase_rest)
        local p0, p1 = phrases[noteobj.phrase_at(phrases, s0)], phrases[noteobj.phrase_at(phrases, s1)]
        from, to, starting = math.max(h0.at - base, p0.start), math.min(h1.at + h1.length - base, p1.finish), true
      end
      local inside = {}
      for _, n in ipairs(chord) do
        inside[n] = true
      end
      local picked = {}
      for _, n in ipairs(notes) do
        local yes = inside[n]
        if starting then
          yes = yes or (n.start >= from - 1e-9 and n.start < to - 1e-9)
        else
          yes = yes or (n.start < to - 1e-9 and n.start + n.length > from + 1e-9)
        end
        if yes then
          picked[#picked + 1] = n
        end
      end
      return region_of(notes, picked)
    end,
    lhs == "ih" and "The chord: the notes that start with the one under the cursor (2ih: and the next chord)"
      or "The chord as the harmony reads it: every note that starts while it holds"
  )
end
for _, lhs in ipairs({"ic", "ac"}) do
  pobject(
    lhs,
    function(): Region, {ObjectRef}
      if not roll:clip() then
        return
      end
      local portion = paw.roll_clips.target(roll:beat())
      return stretch(portion.offset, portion.offset + portion.length)
    end,
    "Every note of the clip under the cursor"
  )
end
for _, lhs in ipairs({"ip", "ap"}) do
  pobject(
    lhs,
    function(ctx: KeyContext): Region, {ObjectRef}
      local notes = here()
      if not notes then
        return
      end
      local list = noteobj.phrases(notes, paw.opt.phrase_rest)
      local first = noteobj.phrase_at(list, roll:beat())
      if not first then
        return
      end
      local last = math.min(#list, first + (ctx.count or 1) - 1)
      local c0, c1 = list[first].start, list[last].finish
      if lhs == "ap" then
        c1 = list[last + 1] and list[last + 1].start or math.max(c1, select(2, roll:span()))
      end
      return stretch(c0, c1)
    end,
    lhs == "ip" and "The phrase: notes with no long rest between them (from a rest, the next)"
      or "The phrase and the rest after it"
  )
end
for _, lhs in ipairs({"iv", "av"}) do
  pobject(
    lhs,
    function(): Region, {ObjectRef}
      local notes, at = here()
      if not at then
        return
      end
      local voice = noteobj.voice(notes, at)
      if lhs == "av" then
        voice = noteobj.doublings(notes, voice)
      end
      return region_of(notes, voice, nil, lhs == "iv")
    end,
    lhs == "iv" and "The voice of the note under the cursor: the top line, the bass, or the line between"
      or "The voice and the notes that double it in other octaves"
  )
end
for _, lhs in ipairs({"i=", "a="}) do
  pobject(
    lhs,
    function(): Region, {ObjectRef}
      local notes, at = here()
      if not notes then
        return
      end
      return region_of(notes, noteobj.pitch(notes, at and at.pitch or roll.pitch, lhs == "a="), nil, lhs == "i=")
    end,
    lhs == "i=" and "Every note of the pitch under the cursor"
      or "Every note of the pitch class under the cursor, in every octave"
  )
end
for _, lhs in ipairs({"ib", "ab"}) do
  pobject(
    lhs,
    function(ctx: KeyContext): Region, {ObjectRef}
      local clip = roll:clip()
      if not clip then
        return
      end
      local n = paw.time.bar_of(clip.start + roll.grid.stands(paw.timegrid.beat(roll.tick) - clip.start))
      return stretch(paw.time.bar_start(n) - clip.start, paw.time.bar_start(n + (ctx.count or 1)) - clip.start)
    end,
    "This bar, or N bars from it"
  )
end
-- A region of the song: the innermost one at the cursor, and with a count
-- the one around it.
for _, lhs in ipairs({"ir", "ar"}) do
  pobject(
    lhs,
    function(ctx: KeyContext): Region, {ObjectRef}
      local clip = roll:clip()
      if not clip then
        return
      end
      local r = paw.regions.around(paw.time.song_beat(paw.timegrid.beat(roll.tick)), ctx.count)
      if not r then
        paw.notify("the cursor is in no region", "warn")
        return nil
      end
      local c0, c1 = in_scope(paw.regions.window_span(r))
      return stretch(c0 - clip.start, c1 - clip.start)
    end,
    "The region of the song the cursor is in (2ir: the region around it)"
  )
end
for _, lhs in ipairs({"ie", "ae"}) do
  pobject(
    lhs,
    function(): Region, {ObjectRef}
      if not roll:clip() then
        return
      end
      return stretch(roll:span())
    end,
    "Every note of the clip, or of the clips edited"
  )
end

-- Piano roll: operators. They act on every clip the roll edits.
--- What an operator of the piano roll does on a range.
local type RollOp = function(Target, Region, KeyContext, Only)
local function editing(): Target
  local portions = roll:portions()
  if #portions > 0 then
    return portions as Target
  end
  return roll:clip() as Target
end
--- An operator of the piano roll: `fn(clip, region, ctx, only)` on each
--- range of the selection, or on the span of a selection of notes with
--- `only` their ids by clip.
local function pop(lhs: string, fn: RollOp, desc: string)
  keymap.operator(
    lhs,
    function(sel: Selection, ctx: KeyContext)
      if not roll:clip() then
        return
      end
      on_set(
        sel,
        ctx,
        selection.notes,
        function(region: Region, c: KeyContext, only: Only) fn(editing(), region, c, only) end
      )
    end,
    {view = "pianoroll", desc = desc}
  )
end
--- An operator of the piano roll that fills the register once for the
--- whole selection: `take(clip, region, ctx, only)` gives the value of a
--- member.
--- Take away the controller moves of the set `sel`, and say how many.
local function remove_moves(sel: Selection)
  local places: {integer: {integer}} = {}
  for _, m in ipairs(sel.members) do
    places[m.ref.owner] = places[m.ref.owner] or {}
    table.insert(places[m.ref.owner], m.ref.id)
  end
  local gone = 0
  for clip, list in pairs(places) do
    if paw.controls.fresh(clip) then
      gone = gone + paw.controls.remove(clip, list)
    end
  end
  paw.notify(gone == 1 and "1 move taken away" or gone .. " moves taken away")
end
--- `action` names the built-in operator that the kernel runs in its place
--- when it can.
local function pop_register(
  lhs: string, take: (function(Target, Region, KeyContext, Only): Register), desc: string, mode?: Mode, action?: string
)
  local function operator(sel: Selection, ctx: KeyContext)
    if not roll:clip() then
      return
    end
    if sel.kind == "move" and (lhs == "d" or lhs == "x") then
      return remove_moves(sel)
    end
    to_register(
      sel,
      ctx,
      selection.notes,
      function(region: Region, c: KeyContext, only: Only): Register return take(editing(), region, c, only) end
    )
  end
  if mode then
    return map(lhs, nil, {view = "pianoroll", mode = mode, desc = desc, operator = operator})
  end
  keymap.operator(lhs, operator, {view = "pianoroll", desc = desc, action = action})
end
pop_register(
  "d",
  function(clip: Target, region: Region, _: KeyContext, only: Only): Register
    return edit.roll.delete(clip, region, only)
  end,
  "Delete",
  nil,
  "operator.delete"
)
keymap.operator(
  "y",
  function(sel: Selection, ctx: KeyContext)
    if not roll:clip() then
      return
    end
    local value = to_register(
      sel,
      ctx,
      selection.notes,
      function(region: Region, _: KeyContext, only: Only): Register return edit.roll.yank(editing(), region, only) end,
      true
    )
    if not value then
      return
    end
    if value.kind == "pieces" then
      return paw.notify("yanked " .. selection.count_words(sel))
    end
    paw.notify(api.taken_said("yanked", value as types.Meta))
  end,
  {view = "pianoroll", desc = "Yank", action = "operator.yank"}
)
pop_register(
  "c",
  function(clip: Target, region: Region, ctx: KeyContext, only: Only): Register
    local removed = edit.roll.delete(clip, region, only)
    if not on_primary(ctx) then
      return removed
    end
    if region.kind ~= "line" then
      roll:set(nil, region.c0)
    end
    keymap.set_mode("i")
    return removed
  end,
  "Change: delete and enter notes"
)
--- How many ticks `steps` lines of the grid are from the beat `line` of the
--- roll, and how many they are on the page from `place`, where that line is
--- there.
local function lines_on(line: number, place: number, steps: integer): integer, integer
  local origin, g = roll:origin(), roll:time_grid()
  local from, at = origin + paw.timegrid.tick(line), origin + paw.timegrid.tick(place)
  return paw.motion.relative(from, steps, g) - from, paw.motion.relative(at, steps, g:even()) - at
end
--- `>` `<`: the notes of a region move `steps` grid steps, and keep their
--- offsets from the grid (paw/motion.tl, rule 6). The first note goes to
--- the line `steps` lines after its own, and the others and the cursor
--- move as far. On the page they go as many lines of the straight grid, also
--- when the grid swings. No note goes before the start of its clip.
local function shift_notes(clip: Target, region: Region, steps: integer, only: Only, ctx: KeyContext)
  edit.roll.settle(clip)
  local line, place = edit.roll.first(clip, region, only)
  if not line then
    return
  end
  local by, page = lines_on(line, place, steps)
  if region.kind ~= "line" and line >= 0 then
    by, page = math.max(by, -paw.timegrid.tick(line)), math.max(page, -paw.timegrid.tick(place))
  end
  edit.roll.step(clip, region, {by = paw.timegrid.beat(by), page = paw.timegrid.beat(page)}, only)
  if region.kind ~= "line" and on_primary(ctx) then
    roll:set_tick(roll.tick + by)
  end
end
pop(
  ">",
  function(clip: Target, region: Region, ctx: KeyContext, only: Only)
    shift_notes(clip, region, ctx.mode == "x" and ctx.count or 1, only, ctx)
  end,
  "Move notes later"
)
pop(
  "<lt>",
  function(clip: Target, region: Region, ctx: KeyContext, only: Only)
    shift_notes(clip, region, -(ctx.mode == "x" and ctx.count or 1), only, ctx)
  end,
  "Move notes earlier"
)
--- `=`: each note's start and end go to the nearest lines of the song's
--- grid (rule 8). A note keeps one cell at least, and does not go before
--- the start of its clip.
pop(
  "=",
  function(clip: Target, region: Region, _: KeyContext, only: Only)
    local origin, g = roll:origin(), roll:time_grid()
    edit.roll.settle(clip)
    edit.roll.each(
      clip,
      region,
      function(n: Note, offset: number)
        local base = origin + paw.timegrid.tick(offset)
        local start = paw.motion.nearest(base + paw.timegrid.tick(n.start), g)
        if start < base then
          start = paw.motion.grid(1, 1, base - 1, g)
        end
        local finish = paw.motion.nearest(base + paw.timegrid.tick(n.start + n.length), g)
        if finish <= start then
          finish = paw.motion.edge(start, 1, 1, g)
        end
        local to, length = paw.timegrid.beat(start - base), paw.timegrid.beat(finish - start)
        n.meta = written.plays(n, to, length)
        n.start, n.length = to, length
      end,
      only
    )
  end,
  "Snap notes to the grid"
)
keymap.operator(
  "gl",
  function(sel: Selection)
    local clip = roll:clip()
    if not clip then
      return
    end
    local region = selection.span(sel)
    local c0, c1 = region.c0, region.c1
    if region.kind == "line" then
      c0, c1 = roll:span()
    end
    paw.cmd("transport.loop_beats", {clip.start + c0, clip.start + c1})
  end,
  {view = "pianoroll", desc = "Set the playback loop to this and turn looping on"}
)

-- Piano roll: single keys.
pmap("<CR>", function() roll:toggle_note() end, "Add or remove a note")
pmap(
  "i",
  function(ctx: KeyContext) paw.roll_draw.length_next(ctx.count or 1); keymap.set_mode("i") end,
  "Grab the start of the note under the cursor (3i: and the next two), or draw a new one (a count is its steps)"
)
pmap(
  "a",
  function(ctx: KeyContext)
    paw.roll_draw.length_next(ctx.count or 1)
    -- The pencil takes the note at its end, or starts a step on: past the
    -- end of the clip if need be, which grows to hold what is drawn.
    paw.roll_draw.append()
    keymap.set_mode("i")
  end,
  "Grab the end of the note under the cursor (3a: and the next two), or draw a new one a step on"
)
--- The notes of the roll that start in the visual selection `sel`, as `+`
--- takes them, the first in time first and the highest of a chord first.
local function notes_in(sel: Selection): {RollNote}
  local only = selection.notes(sel)
  local by_clip: {integer: {RollNote}} = {}
  for _, n in ipairs(paw.roll_clips.notes()) do
    by_clip[n.clip] = by_clip[n.clip] or {}
    table.insert(by_clip[n.clip], n)
  end
  local out: {RollNote} = {}
  local seen: {RollNote: boolean} = {}
  selection.each(
    sel,
    function(region: Region)
      for clip, notes in pairs(by_clip) do
        for i, inside in ipairs(edit.roll.inside_each(notes as {Note}, region, clip, only)) do
          if inside and not seen[notes[i]] then
            seen[notes[i]] = true
            out[#out + 1] = notes[i]
          end
        end
      end
    end
  )
  table.sort(
    out,
    function(a: RollNote, b: RollNote): boolean
      if a.start ~= b.start then
        return a.start < b.start
      end
      return a.pitch > b.pitch
    end
  )
  return out
end
for lhs, edge in pairs({I = "start", A = "end"} as {string: RollDrawModule.Edge}) do
  map(
    lhs,
    function()
      local held = notes_in(selection.get())
      if #held == 0 then
        return paw.notify("no note starts in the selection", "warn")
      end
      paw.roll_draw.grab_next(held, edge)
      keymap.set_mode("i")
    end,
    {
      view = "pianoroll",
      mode = "x",
      desc = "Grab the " .. edge .. " of each note that starts in the selection",
    }
  )
end
pmap(
  "I",
  function() paw.roll_draw.step_next(); keymap.set_mode("i") end,
  "Step input: notes played on a MIDI keyboard go in at the cursor"
)
pmap(
  "x",
  function(ctx: KeyContext)
    local clip = roll:clip()
    local moves = clip and paw.controls.remove(clip.id) or 0
    if moves > 0 then
      return
    end
    local register = ctx.register and '"' .. ctx.register or ""
    keymap.normal(register .. (ctx.count and tostring(ctx.count) or "") .. "din")
  end,
  "Delete the note, or the controller moves chosen with the pointer",
  {
    action = "edit.delete_note",
  }
)
pmap(
  "gA",
  function()
    local clip = roll:clip()
    if clip then
      paw.frontend.act.select_all_notes(clip.id)
    end
  end,
  "Choose every note"
)
command(
  "notes.quantize",
  function(ctx: Context)
    local clip = roll:clip()
    if not clip then
      return paw.notify("open a clip in the piano roll first", "warn")
    end
    local n = paw.frontend.act.quantize_notes(clip.id, tonumber(ctx.args[1]) and tonumber(ctx.args[1]) / 100 or 1)
    paw.notify(string.format("%d note%s on the %g-beat grid", n, n == 1 and "" or "s", roll:grid_step()))
  end,
  {desc = "Quantize the piano roll's chosen notes, or all, to its grid: `notes.quantize [strength%]`"}
)
command(
  "notes.list",
  function()
    local clip = roll:clip()
    if not clip then
      return paw.notify("open a clip in the piano roll first", "warn")
    end
    local ok: boolean
    local why: string
    if paw.editor.focused() then
      ok, why = paw.editor.switch("eventlist")
    else
      ok, why = paw.editor.open(clip, "eventlist")
    end
    if not ok then
      return paw.notify(why, "warn")
    end
  end,
  {
    desc = "Show the piano roll's notes and controller moves as a list in its window, each cell changed in place (<CR>); zw goes up",
    key = "E",
    view = "pianoroll",
    hint = "The clip's notes and controller moves as a list, to change in place",
  }
)
command(
  "controls.line",
  function(ctx: Context)
    local clip = roll:clip()
    if not clip then
      return paw.notify("open a clip in the piano roll first", "warn")
    end
    local args = ctx.args
    local kind, at = args[1] and tostring(args[1]), 2
    local number: integer
    if kind == "cc" then
      number, at = tonumber(args[2]) as integer, 3
    end
    local from, to = tonumber(args[at]), tonumber(args[at + 1])
    if not (kind == "cc" and number or kind == "bend" or kind == "pressure") or not from or not to then
      return paw.notify(
        "controls.line cc 74 0 127, controls.line bend -8192 8191, controls.line pressure 0 127", "warn"
      )
    end
    -- From and to in the units the event list shows: seven-bit steps, or the wheel's -8192 to 8191.
    local function height(v: number): number
      return kind == "bend" and (v / 8192 + 1) / 2 or v / 127
    end
    local sel = selection.get()
    local span = sel and selection.span(sel)
    local b0, b1: number, number = 0, clip.length
    if span and paw.ui.focused == "pianoroll" and span.kind ~= "line" then
      b0, b1 = span.c0, span.c1
    end
    -- The last step of the stretch reaches `to`.
    b1 = math.max(b0, b1 - roll:grid_step())
    local made = paw.frontend.act.line_controls(clip.id, kind, number, b0, height(from), b1, height(to), false)
    keymap.set_mode("n")
    paw.notify(string.format("%d %s moves in a line", made, kind == "cc" and "CC " .. number or kind))
  end,
  {
    desc = "Draw a straight line of controller moves over the piano roll's selection, or its whole clip: "
      .. "`controls.line cc 74 0 127`, `controls.line bend 0 8191`, `controls.line pressure 127 0`",
  }
)
pmap("D", function() keymap.normal("d$") end, "Delete to the end of the clip")
pmap("C", function() keymap.normal("c$") end, "Change to the end of the clip")
pmap("Y", function() keymap.normal("y$") end, "Yank to the end of the clip")
pmap(
  "p",
  function(ctx: KeyContext) roll:paste(keymap.getreg(ctx.register) as Yanked, false, ctx.count) end,
  "Paste after the note",
  {action = "edit.paste"}
)
pmap(
  "P",
  function(ctx: KeyContext) roll:paste(keymap.getreg(ctx.register) as Yanked, true, ctx.count) end,
  "Paste at the cursor",
  {action = "edit.paste_before"}
)
--- The note under the cursor: where it starts and ends for a command, in
--- beats of the roll, and how late it plays there.
local function note_lines(): number, number, number
  local note = roll:note_at(roll.pitch, roll:beat())
  if not note then
    return
  end
  local swung = paw.timegrid.swung(roll:time_grid())
  local start, finish = written.stands(note as Note, swung, paw.timegrid.beat(roll:origin()))
  return start, finish, note.start - start
end
--- Put the end of the note `n` on the line at the beat `line` of its clip,
--- which is at `place` on the page.
local function end_on(n: Note, line: number, place: number)
  local length = math.max(1 / 64, line - n.start)
  n.meta = written.ends(n, place - written.finish(n), length)
  n.length = length
end
--- A note's length is `Alt-h` `Alt-l`, as a clip's is in the arrange view:
--- its end goes to the lines of the grid (paw/motion.tl, rule 7). `+` `-`
--- are its pitch, its main value.
local function resize(dir: integer): function(KeyContext)
  return function(ctx: KeyContext)
    edit.roll.settle(paw.roll_clips.portions() as Target)
    local start, finish, late = note_lines()
    if not start then
      return
    end
    local origin, g = roll:origin(), roll:time_grid()
    local to = paw.motion.edge(origin + paw.timegrid.tick(finish), dir, ctx.count or 1, g)
    if to <= origin + paw.timegrid.tick(start) then
      return paw.notify("the note is as short as the grid lets it be", "warn")
    end
    local by = paw.timegrid.beat(to - origin) - start
    roll:change(
      function(n: Note)
        local line = n.start - late + by
        end_on(n, line, line - paw.timegrid.beat(to - g:straight(to)))
      end
    )
  end
end
pmap("<A-l>", resize(1), "Lengthen the note to the next grid line")
pmap("<A-h>", resize(-1), "Shorten the note to the grid line before")
keymap.classic("+", resize(1), {view = "pianoroll", desc = "Lengthen the note"})
keymap.classic("-", resize(-1), {view = "pianoroll", desc = "Shorten the note"})
--- A whole note moves by grid steps and keeps its offset from the grid
--- (rule 6). The cursor moves with it.
local function move_note(dir: integer): function(KeyContext)
  return function(ctx: KeyContext)
    edit.roll.settle(paw.roll_clips.portions() as Target)
    local line, _, late = note_lines()
    if not line then
      return
    end
    local origin, g = roll:origin(), roll:time_grid()
    local place = paw.timegrid.beat(g:straight(origin + paw.timegrid.tick(line)) - origin)
    if math.abs(line + late - place) < math.abs(late) then
      line, late = place, line + late - place
    end
    local by, page = lines_on(line, place, dir * (ctx.count or 1))
    local moved = roll:change(
      function(n: Note)
        by = math.max(by, -paw.timegrid.tick(n.start - late))
        page = math.max(page, -paw.timegrid.tick(n.start - late + place - line))
        local to = paw.timegrid.beat(math.max(0, paw.timegrid.tick(n.start) + by))
        n.meta = written.goes(n, paw.timegrid.beat(page), to)
        n.start = to
      end
    )
    if moved then
      roll:set_tick(roll.tick + by)
    end
  end
end
pmap("L", move_note(1), "Move the note a grid step later")
pmap("H", move_note(-1), "Move the note a grid step earlier")
--- The note under the cursor `sign` semitones higher for each of the
--- count. The kernel runs the action `note.pitch` of these keys, and this
--- function, as the functions of `}` and `{`, runs only when the kernel
--- gives the key to Lua: a clip that refuses edits, or another seat.
local function transpose(sign: integer): function(KeyContext)
  return function(ctx: KeyContext)
    local by = sign * (ctx.count or 1)
    if roll:change(function(n: Note) n.pitch = math.floor(util.clamp(n.pitch + by, 0, 127)) end) then
      roll:move_pitch(by)
    end
  end
end
local up: MapOptions = {role = "main+", action = "note.pitch by=1"}
local down: MapOptions = {role = "main-", action = "note.pitch by=-1"}
pmap("+", transpose(1), "Move the note up a semitone", up)
pmap("-", transpose(-1), "Move the note down a semitone", down)
pmap("<C-a>", transpose(1), "Move the note up a semitone for each of the count", up)
pmap("<C-x>", transpose(-1), "Move the note down a semitone for each of the count", down)
pmap(
  "}",
  function(ctx: KeyContext) roll:change(written.louder(10 * (ctx.count or 1))) end,
  "Louder",
  {role = "second+", action = "note.velocity by=10"}
)
pmap(
  "{",
  function(ctx: KeyContext) roll:change(written.louder(-10 * (ctx.count or 1))) end,
  "Softer",
  {role = "second-", action = "note.velocity by=-10"}
)
pmap("gh", function() roll:audition() end, "Hear the pitch under the cursor")
-- The clips the roll edits (`paw.roll_clips`). The parts it shows are
-- REAPER's editable and visible: `Tab` `Shift-Tab` make the next or
-- previous one active (its notes the ones edited, the old ones behind),
-- round; with no other part shown, `Tab` is the next view as everywhere.
-- `]t` `[t` are the takes (paw/views/pianoroll_takes.tl); the classic keys
-- keep them on the parts.
--- Another part becomes the one edited: a move by rows, so the cursor
--- keeps its time, or goes back to the time it asked for (rule 3). False
--- when the roll shows no other part.
local function step_part(n: integer, wrap?: boolean): boolean
  if not paw.roll_clips.step_part(n, wrap) then
    return false
  end
  roll:to_pitch(roll.pitch)
  return true
end
keymap.classic(
  "]t",
  function(ctx: KeyContext) step_part(ctx.count or 1) end,
  {
    view = "pianoroll",
    desc = "The next part shown becomes the one edited",
  }
)
keymap.classic(
  "[t",
  function(ctx: KeyContext) step_part(-(ctx.count or 1)) end,
  {
    view = "pianoroll",
    desc = "The part shown before becomes the one edited",
  }
)
pmap(
  "<Tab>",
  function(ctx: KeyContext)
    if not step_part(ctx.count or 1, true) then
      paw.cmd("view.next")
    end
  end,
  "The next part shown becomes the one edited, round; else the next view"
)
pmap(
  "<S-Tab>",
  function(ctx: KeyContext)
    if not step_part(-(ctx.count or 1), true) then
      paw.cmd("view.prev")
    end
  end,
  "The part shown before becomes the one edited, round; else the view before"
)
local function clip_here(): integer
  -- The clip of the note under the cursor: one edited, or one shown behind.
  local _, _, portion = roll:note_at(roll.pitch, roll:beat())
  if portion then
    return portion.id
  end
  local note = paw.roll_clips.context_at(roll.pitch, roll:beat())
  if note then
    return note.clip
  end
  paw.notify("no note under the cursor", "warn")
end
pmap(
  "ga",
  function()
    local id = clip_here()
    if id then
      paw.roll_clips.activate(id)
    end
  end,
  "Edit the clip of the note under the cursor: new notes go there"
)
pmap(
  "gE",
  function()
    local id = clip_here()
    if id then
      paw.roll_clips.toggle(id)
    end
  end,
  "Edit the clip of the note under the cursor too, or no longer"
)
pmap(
  "gn",
  function(ctx: KeyContext) paw.roll_clips.cycle(ctx.count or 1) end,
  "The next clip edited becomes the active one"
)
pmap(
  "gN",
  function(ctx: KeyContext) paw.roll_clips.cycle(-(ctx.count or 1)) end,
  "The clip edited before becomes the active one"
)
command(
  "roll.parts",
  function() paw.roll_clips.pick() end,
  {desc = "Choose whose notes the piano roll shows behind its own, and which clips it edits together"}
)
command("roll.only", function() paw.roll_clips.only() end, {desc = "Edit the piano roll's active clip alone"})
command(
  "roll.rulerrows",
  function(ctx: Context)
    local names: {string} = {}
    for _, word in ipairs(ctx.args as {CommandArg}) do
      for name in tostring(word):gmatch("[^,%s]+") do
        names[#names + 1] = name
      end
    end
    local ok, why = roll:set_rulerrows(names)
    if not ok then
      return paw.notify(why, "warn")
    end
    paw.notify(
      #names > 0 and "the ruler of this window shows " .. table.concat(names, ", ")
        or "the ruler of this window shows the rows for its height"
    )
  end,
  {
    desc = "Set the rows of the ruler of this piano roll window: `roll.rulerrows bars chords`; none gives back the rows for its height",
  }
)
-- Escape cancels and stays, as in every view: `zw` goes up to the
-- arrange view, `<C-w>p` to the window before, `<leader>vp` hides the roll.
pmap("<Esc>", function() keymap.escape_hint() end, "Cancel", {repeatable = false})
-- In the classic keys Escape leaves the roll, but first it ends what
-- records, as in every view: the next Escape leaves.
keymap.classic(
  "<Esc>",
  function()
    if keymap.escape_ends() then
      return
    end
    paw.layout.back()
  end,
  {view = "pianoroll", desc = "End a take; back to the window before"}
)

-- Diagnostics and language servers (paw.diagnostic, paw.lsp), on whatever
-- is under the cursor in each view: a note, a clip, a part, a strip, a
-- device or parameter. `K` means other things in these views, so asking
-- what is known about it is `gK`.
for _, v in ipairs({"pianoroll", "arrange", "mixer", "devices", "inspector"}) do
  map(
    "]d",
    function(ctx: KeyContext) paw.diagnostic.jump(1, ctx.count) end,
    {view = v, desc = "Next diagnostic here", jump = true}
  )
  map(
    "[d",
    function(ctx: KeyContext) paw.diagnostic.jump(-1, ctx.count) end,
    {view = v, desc = "Previous diagnostic here", jump = true}
  )
  map(
    "gK",
    function() paw.lsp.show_hover() end,
    {view = v, desc = "What the diagnostics and language servers say about what is under the cursor"}
  )
  map(
    "<leader>la",
    function() paw.lsp.code_actions() end,
    {view = v, desc = "Fixes and actions for what is under the cursor"}
  )
  map(
    "<leader>ll",
    function() paw.lsp.show_hover() end,
    {view = v, desc = "The problems and what the language servers say about what is under the cursor"}
  )
end
map("<leader>li", "lsp info", {desc = "The language servers and what they can do"})
command(
  "diagnostics",
  function(ctx: Context)
    paw.diagnostic.list(ctx.args[1] == "clip" and paw.editor.view("midi") and paw.editor.view("midi").clip_id or nil)
  end,
  {
    desc = "List the diagnostics, grouped by what they are about, or (`diagnostics clip`) the piano roll's; Enter goes to one",
    complete = {"clip"},
  }
)
command(
  "lsp",
  function(ctx: Context) paw.lsp.command(ctx) end,
  {
    desc = "Language servers: `lsp info`, `lsp start|stop|restart [name]`, `lsp log`",
    complete = function(): Candidates return paw.lsp.command_complete() as Candidates end,
  }
)

-- Piano roll: on a selection.
local function px(lhs: string, fn: RollOp, desc: string, role?: string)
  map(
    lhs,
    nil,
    {
      view = "pianoroll",
      mode = "x",
      desc = desc,
      role = role,
      operator = function(sel: Selection, ctx: KeyContext)
        if not roll:clip() then
          return
        end
        on_set(
          sel,
          ctx,
          selection.notes,
          function(region: Region, c: KeyContext, only: Only) fn(editing(), region, c, only) end
        )
      end,
    }
  )
end
pop_register(
  "x",
  function(clip: Target, region: Region, _: KeyContext, only: Only): Register
    return edit.roll.delete(clip, region, only)
  end,
  "Delete",
  "x"
)
map(
  "p",
  nil,
  {
    view = "pianoroll",
    mode = "x",
    desc = "Replace with the register",
    operator = function(sel: Selection, ctx: KeyContext)
      if not roll:clip() then
        return
      end
      replace_each(
        sel,
        ctx,
        selection.notes,
        function(region: Region, c: KeyContext, only: Only, value: Yanked, several: boolean): Register
          local replaced = edit.roll.delete(editing(), region, only)
          if several then
            roll:set(nil, region.c0)
          end
          roll:paste(value, true, c.count)
          return replaced
        end
      )
    end,
  }
)
px(
  "<C-a>",
  function(clip: Target, region: Region, ctx: KeyContext, only: Only)
    local by = ctx.count or 1
    edit.roll.each(clip, region, function(n: Note) n.pitch = math.min(127, n.pitch + by) end, only)
  end,
  "Up a semitone"
)
px(
  "<C-x>",
  function(clip: Target, region: Region, ctx: KeyContext, only: Only)
    local by = ctx.count or 1
    edit.roll.each(clip, region, function(n: Note) n.pitch = math.max(0, n.pitch - by) end, only)
  end,
  "Down a semitone"
)
px(
  "}",
  function(clip: Target, region: Region, _: KeyContext, only: Only)
    edit.roll.step(clip, region, {louder = 10}, only)
  end,
  "Louder",
  "second+"
)
px(
  "{",
  function(clip: Target, region: Region, _: KeyContext, only: Only)
    edit.roll.step(clip, region, {louder = -10}, only)
  end,
  "Softer",
  "second-"
)
--- The end of each note of a region goes `dir` lines of the grid on
--- (paw/motion.tl, rule 7). A note keeps its length when its end would go
--- to its start or before.
local function resize_region(dir: integer): RollOp
  return function(clip: Target, region: Region, ctx: KeyContext, only: Only)
    local origin, g = roll:origin(), roll:time_grid()
    local swung = paw.timegrid.swung(g)
    edit.roll.settle(clip)
    edit.roll.each(
      clip,
      region,
      function(n: Note, offset: number)
        local from = origin + paw.timegrid.tick(offset)
        local start, finish = written.stands(n, swung, paw.timegrid.beat(from))
        local to = paw.motion.edge(from + paw.timegrid.tick(finish), dir, ctx.count or 1, g)
        if to > from + paw.timegrid.tick(start) then
          end_on(n, paw.timegrid.beat(to - from), paw.timegrid.beat(g:straight(to) - from))
        end
      end,
      only
    )
  end
end
px("<A-l>", resize_region(1), "Lengthen")
px("<A-h>", resize_region(-1), "Shorten")
px(
  "+",
  function(clip: Target, region: Region, ctx: KeyContext, only: Only)
    local by = ctx.count or 1
    edit.roll.each(clip, region, function(n: Note) n.pitch = math.min(127, n.pitch + by) end, only)
  end,
  "Up a semitone"
)
px(
  "-",
  function(clip: Target, region: Region, ctx: KeyContext, only: Only)
    local by = ctx.count or 1
    edit.roll.each(clip, region, function(n: Note) n.pitch = math.max(0, n.pitch - by) end, only)
  end,
  "Down a semitone"
)
for lhs, fn in pairs({["+"] = resize_region(1), ["-"] = resize_region(-1)} as {string: RollOp}) do
  keymap.classic(
    lhs,
    nil,
    {
      view = "pianoroll",
      mode = "x",
      desc = lhs == "+" and "Lengthen" or "Shorten",
      operator = function(sel: Selection)
        if not roll:clip() then
          return
        end
        on_set(
          sel,
          {},
          selection.notes,
          function(region: Region, c: KeyContext, only: Only) fn(editing(), region, c, only) end
        )
      end,
    }
  )
end

-- Piano roll: insert mode is a pencil (`paw.roll_draw`). It draws a note
-- from the cursor, or takes up the note under it; `h` `l` move the edge
-- of the note that the cursor is on. What is drawn is written when insert
-- mode ends, as one undo step.
local function drawmap(lhs: string, fn: Rhs, desc: string, extra?: MapOptions)
  local o = scoped("pianoroll", desc, extra)
  if not o.mode then
    o.mode = "i"
  end
  map(lhs, fn, o)
end
local drawing = paw.roll_draw
for digit = 0, 9 do
  drawmap(
    tostring(digit),
    function() drawing.digit(digit) end,
    digit == 0 and "The start of the note (or a count)" or "A count for the next key"
  )
end
for _, lhs in ipairs({"l", "<Right>"}) do
  drawmap(lhs, function() drawing.grow(1) end, "The edge a step right: longer at the end, shorter at the start")
end
for _, lhs in ipairs({"h", "<Left>"}) do
  drawmap(lhs, function() drawing.grow(-1) end, "The edge a step left: shorter at the end, longer at the start")
end
for _, lhs in ipairs({"k", "<Up>"}) do
  drawmap(lhs, function() drawing.pitch(1) end, "The note up a semitone")
end
for _, lhs in ipairs({"j", "<Down>"}) do
  drawmap(lhs, function() drawing.pitch(-1) end, "The note down a semitone")
end
drawmap("<A-k>", function() drawing.bend(1) end, "Bend the note up at its end")
drawmap("<A-j>", function() drawing.bend(-1) end, "Bend the note down at its end")
drawmap("z[", "grid by=0.5", "Finer grid: the step of h l < >")
drawmap("z]", "grid by=2", "Coarser grid: the step of h l < >")
drawmap("o", function() drawing.edge() end, "The other edge of the note")
drawmap("^", function() drawing.edge("start") end, "The start of the note")
drawmap("$", function() drawing.edge("end") end, "The end of the note")
for _, lhs in ipairs({"+", "<C-a>"}) do
  drawmap(lhs, function() drawing.pitch(1) end, "The note up a semitone")
end
for _, lhs in ipairs({"-", "<C-x>"}) do
  drawmap(lhs, function() drawing.pitch(-1) end, "The note down a semitone")
end
drawmap("K", function() drawing.pitch(12) end, "The note up an octave")
drawmap("J", function() drawing.pitch(-12) end, "The note down an octave")
drawmap(
  "r", function(ctx: KeyContext) drawing.name(ctx.char) end, "The pitch by its name: r c, r f then #", {char = true}
)
drawmap("#", function() drawing.accidental(1) end, "After r and a name: sharp")
drawmap("b", function() drawing.accidental(-1) end, "After r and a name: flat")
drawmap(">", function() drawing.nudge(1) end, "The note a step later")
drawmap("<lt>", function() drawing.nudge(-1) end, "The note a step earlier")
drawmap("=", function() drawing.length_key() end, "The length in note values: =4 a beat, =8. dotted, =8t triplet")
drawmap(
  ".",
  function()
    if not drawing.length_key(".") then
      drawing.again()
    end
  end,
  "The note or chord again, after this one"
)
drawmap("t", function() drawing.length_key("t") end, "After = and a value: a triplet")
drawmap("<CR>", function() drawing.next("legato") end, "Keep the note, and draw the next where it ends")
drawmap("<Space>", function() drawing.next("rest") end, "Keep the note, and draw the next after a step's rest")
drawmap("c", function() drawing.pick_chord() end, "A chord here: choose or type its symbol (V7, ii, Cmaj7, F#m9/C#)")
drawmap(
  "m",
  function(ctx: KeyContext) drawing.mark(ctx.char) end,
  "A mark of the song here: mk a key, mt a tempo, ms a time signature, m' a mark",
  {char = true}
)
drawmap(
  "C",
  function() drawing.pick_chord(true) end,
  "A strummed chord here: its notes one after the other (strum, strum_dir)"
)
drawmap("~", function() drawing.tie() end, "Tie the note to the next note: it ends where the next one starts")
drawmap(
  "<C-r>",
  function(ctx: KeyContext) drawing.put_register(ctx.char) end,
  "Put the notes of a register at the note: <C-r> and its name",
  {char = true}
)
drawmap("<Tab>", function() drawing.snippet() end, "Expand a snippet here: choose one")
drawmap(
  "e",
  function(ctx: KeyContext) drawing.expression(ctx.char) end,
  "A controller here: em modulation, ee expression, eb breath, es sustain, e and a number",
  {char = true}
)
drawmap("<C-n>", function() drawing.suggest(1) end, "Suggest what comes next here: the next suggestion")
drawmap("<C-p>", function() drawing.suggest(-1) end, "Suggest what comes next here: the suggestion before")
drawmap("<C-e>", function() drawing.unsuggest() end, "Put back what was there before the suggestions")
drawmap("x", function() drawing.erase() end, "Erase the note: a note of the clip goes when insert mode ends")
drawmap("<BS>", function() drawing.back() end, "Take back the note kept last, to draw it again (grab: the last key)")
drawmap("<C-w>", function() drawing.back() end, "Take back the note kept last, to draw it again (grab: the last key)")
drawmap(
  "<C-u>", function() drawing.back_all() end, "Take back all that this insert drew (grab: put the held notes back)"
)
drawmap("}", function() drawing.velocity(1) end, "Louder notes")
drawmap("{", function() drawing.velocity(-1) end, "Softer notes")
drawmap("I", function() drawing.toggle_step() end, "Step input on or off: notes played on a MIDI keyboard go in")
drawmap("<C-o>", function() keymap.insert_once() end, "One command of normal mode, then draw again")
roll:key_scope("pianoroll.grab", 30, function(): boolean return drawing.grabbing() end)
--- A motion of normal mode in grab mode: it moves the cursor from the held
--- edge, and the edge goes where the cursor lands.
local function grabmap(lhs: string, move: function(KeyContext), desc: string)
  map(
    lhs,
    function(ctx: KeyContext) move(ctx); drawing.edge_to(roll.tick) end,
    {view = "pianoroll.grab", mode = "i", desc = desc}
  )
end
grabmap("w", function(ctx: KeyContext) roll:to_note(1, ctx.count) end, "The held edge to the start of the next note")
grabmap("W", function(ctx: KeyContext) roll:to_bar(ctx.count or 1) end, "The held edge to the next bar")
grabmap("B", function(ctx: KeyContext) roll:to_bar(-(ctx.count or 1)) end, "The held edge to the bar before")
map(
  "b",
  function(ctx: KeyContext)
    if drawing.accidental(-1) then
      return
    end
    roll:to_note(-1, ctx.count)
    drawing.edge_to(roll.tick)
  end,
  {
    view = "pianoroll.grab",
    mode = "i",
    desc = "The held edge to the start of the note before; after r and a name: flat",
  }
)
map(
  ":",
  "cmdline",
  {view = "pianoroll.grab", mode = "i", desc = "Type a place for the held edge: :3.2.50, :+1/16, :+12ms"}
)

-- Piano roll: step input by name. In the STEP variant of the pencil a
-- letter enters a note of that name in the key, and the pencil keys that
-- the letters take move to Alt.
roll:key_scope("pianoroll.step", 35, function(): boolean return drawing.stepping() end)
local function stepmap(lhs: string, fn: Rhs, desc: string, extra?: MapOptions)
  local o = scoped("pianoroll.step", desc, extra)
  o.mode = "i"
  map(lhs, fn, o)
end
for letter in ("cdefgab"):gmatch(".") do
  local name = letter:upper()
  stepmap(letter, function() drawing.enter_name(letter) end, "Enter " .. name .. ", the nearest in the key")
  stepmap(name, function() drawing.enter_name(letter, true) end, "Add " .. name .. " above the last note or chord")
end
local INTERVALS = {"second", "third", "fourth", "fifth", "sixth", "seventh", "octave"}
for n = 2, 8 do
  stepmap(
    "<A-" .. n .. ">",
    function() drawing.add_interval(n) end,
    "Add the " .. INTERVALS[n - 1] .. " in the key above the lowest note of the last chord"
  )
end
for _, lhs in ipairs({"#", "+"}) do
  stepmap(lhs, function() drawing.last_pitch(1) end, "The last note up a semitone")
end
stepmap("-", function() drawing.last_pitch(-1) end, "The last note down a semitone")
stepmap("'", function() drawing.last_pitch(12) end, "The last note up an octave")
stepmap(",", function() drawing.last_pitch(-12) end, "The last note down an octave")
stepmap(
  "=",
  function() drawing.length_key() end,
  "The note value of the next notes and rests: =4 a beat, =8. dotted, =8t triplet"
)
stepmap(
  "<A-=>",
  function() drawing.length_key(nil, true) end,
  "The note value of the last note or chord and of the next: <A-=>2 a half note"
)
stepmap("<A-c>", function() drawing.pick_chord() end, "A chord here: choose or type its symbol (c out of step input)")
stepmap(
  "<A-C>",
  function() drawing.pick_chord(true) end,
  "A strummed chord here: its notes one after the other (C out of step input)"
)
stepmap(
  "<A-e>",
  function(ctx: KeyContext) drawing.expression(ctx.char) end,
  "A controller here: <A-e>m modulation, <A-e>e expression (e out of step input)",
  {char = true}
)

-- Piano roll: snippets (runtime/lua/paw/snippet.tl). While one is active its
-- keys come first; otherwise each key does what it does everywhere else.
paw.editor.layer("snippet", 40, function(p: PianoRollView.Layer) paw.snippet.paint(p) end)
command(
  "snippet",
  function(ctx: Context)
    local name = ctx.args[1]
    local region = paw.snippet.take_cmdline_selection()
    if name == nil then
      paw.snippet.pick({count = ctx.count, selection = region})
      return
    end
    local _, why = paw.snippet.expand(tostring(name), {count = ctx.count, selection = region})
    if why then
      paw.notify(why, "warn")
    end
  end,
  {
    desc = "Expand a snippet at the piano roll's cursor: `snippet dominant`, `3snippet arp`; alone, choose one",
    complete = function(): Candidates
      local out: Candidates = {}
      for _, s in ipairs(paw.snippet.offered("pianoroll")) do
        out[#out + 1] = {text = s.name, desc = s.desc}
      end
      return out
    end,
  }
)
-- While a snippet is active its keys come first, before a suggestion's and
-- before Escape leaves insert mode.
roll:key_scope("pianoroll.snippet", 40, function(): boolean return paw.snippet.active() ~= nil end)
local function smap(lhs: string, fn: Rhs, desc: string)
  map(lhs, fn, {view = "pianoroll.snippet", mode = {"n", "i"}, desc = desc, repeatable = false})
end
smap("<Tab>", function() paw.snippet.jump(1) end, "The snippet's next choice")
smap("<S-Tab>", function() paw.snippet.jump(-1) end, "The snippet's choice before")
smap("<C-n>", function() paw.snippet.step(1) end, "The snippet's choice: its next value")
smap("<C-p>", function() paw.snippet.step(-1) end, "The snippet's choice: its value before")
smap("<C-y>", function() paw.snippet.finish() end, "End the snippet, keeping its notes")
smap("<Esc>", function() paw.snippet.finish() end, "End the snippet, keeping its notes")
map(
  "<C-s>",
  function(ctx: KeyContext) paw.snippet.pick({count = ctx.count}) end,
  {view = "pianoroll", mode = {"n", "i", "x"}, desc = "Choose a snippet to expand here", opens = true}
)

-- Piano roll: suggestions (`paw.complete`). Ctrl-Space asks the sources;
-- while a suggestion shows, its keys come first, in normal and insert mode.
local ni: {Mode} = {"n", "i"}
map(
  "<C-Space>",
  function() paw.complete.request("manual") end,
  {view = "pianoroll", mode = ni, desc = "Suggest what comes next", repeatable = false}
)
local function cmap(lhs: string, fn: Rhs, desc: string, modes?: {Mode})
  local mode: {Mode} = modes or ni
  map(lhs, fn, {view = "pianoroll.complete", mode = mode, desc = desc, cannot_repeat = true})
end
cmap("<Tab>", function() paw.complete.accept() end, "Accept the suggestion")
cmap("<C-l>", function() paw.complete.accept(true) end, "Accept the suggestion's next note or chord")
cmap("<C-n>", function() paw.complete.select(1) end, "The next alternative")
cmap("<C-p>", function() paw.complete.select(-1) end, "The previous alternative")
for n = 1, 9 do
  cmap("<A-" .. n .. ">", function() paw.complete.select(n, true) end, "Alternative " .. n)
end
cmap("<C-e>", function() paw.complete.dismiss() end, "Dismiss the suggestion")
cmap("<Esc>", function() paw.complete.dismiss() end, "Dismiss the suggestion")
cmap("gh", function() paw.complete.audition() end, "Hear the suggestion, from a bar before", {"n"})

command("complete", function() paw.complete.request("manual") end, {desc = "Suggest what comes next in the piano roll"})
command(
  "complete.accept",
  function(ctx: Context) paw.complete.accept(ctx.args[1] == "next") end,
  {desc = "Accept the suggestion: `:complete.accept next` takes its next note or chord only"}
)
command("complete.dismiss", function() paw.complete.dismiss() end, {desc = "Dismiss the suggestion"})
command(
  "complete.audition",
  function() paw.complete.audition() end,
  {desc = "Hear the suggestion through the part, from a bar before"}
)
command(
  "complete.sources",
  function()
    local lines: {string} = {}
    for _, s in ipairs(paw.complete.list()) do
      lines[#lines + 1] = string.format(
        "%-16s priority %-4d %s%s",
        s.name,
        math.floor(s.priority),
        table.concat(s.views, ","),
        s.auto and "  auto" or ""
      )
    end
    paw.notify(#lines > 0 and table.concat(lines, "\n") or "no completion sources: an extension adds them")
  end,
  {desc = "List the completion sources"}
)
