-- `require("paw")`: the whole scripting surface, assembled from the modules in
-- this directory. The kernel provides `paw.api`; everything else is Lua that
-- you can read, replace or extend.

-- A larger cache of compiled traces, before the runtime compiles any
-- (paw/jit.tl).
require("paw.jit")
local api = require("paw.api")

local paw = { api = api, version = "0.1.0" }
_G.paw = paw
package.loaded["paw"] = paw

paw.util = require("paw.util")
paw.inspect = paw.util.inspect
paw.fs = require("paw.fs")
-- Pure transforms of lists of notes (paw/notes.tl).
paw.notes = require("paw.notes")

-- Messages (paw/messages.tl): `paw.notify` keeps a message, and
-- paw/ui.tl shows it. `paw.try` calls a function and gives its error as a
-- message.
local messages = require("paw.messages")
paw.notify, paw.failure, paw.try = messages.notify, messages.failure, messages.try
paw.messages = messages
paw.cmdline = require("paw.cmdline")

local events = require("paw.events")
paw.on, paw.once, paw.off, paw.emit = events.on, events.once, events.off, events.emit
paw.events = events
-- The descriptors of the kernel's events declare their names.
require("paw.events.kernel")

local options = require("paw.options")
paw.opt, paw.option = options.opt, options
paw.limit = require("paw.limit")
-- Edits, undo, saving and keys heard of (paw/hooks.tl): before anything
-- keeps the kernel's undo and save functions of its own.
paw.hooks = require("paw.hooks")
-- Before anything that keeps state of its own for each terminal and window.
paw.seats = require("paw.seats")

-- Timers (paw/timers.tl): `paw.defer`, `paw.every`, `paw.cancel`,
-- `paw.after_turn`, and `paw.timers.waiting`, which an extension's unload reads.
local timers = require("paw.timers")
paw.timers = timers
paw.defer, paw.every, paw.cancel, paw.wait = timers.defer, timers.every, timers.cancel, timers.wait
paw.after_turn = timers.after_turn

-- Long work in slices between keys (paw/slices.tl): `paw.slices(name, step)`.
paw.slices = require("paw.slices")
-- The garbage collector runs at all times (paw/collector.tl).
require("paw.collector")
-- The end of a turn, its steps and the change events (paw/turn.tl).
local turn = require("paw.turn")
paw.flush = turn.flush

-- The command registry (paw/command.tl): `paw.command(name, fn, opts)`
-- defines a command, and `paw.command.alias(alias, target)` gives it
-- another name. paw/commands.tl runs them.
paw.command = require("paw.command")
paw.commands = require("paw.commands")
-- The types of what an extension gives paw (a view, a picker, ...) for an
-- extension in Teal: `paw.contracts.View`. An empty table here.
paw.contracts = require("paw.contracts")
paw.cmd = paw.commands.run

paw.music = require("paw.music")
-- The time axis of a view: where each beat is drawn (paw/axis.tl).
paw.axis = require("paw.axis")
-- A note's MIDI 2.0 attribute and the articulations in it (paw/attr.tl).
paw.attr = require("paw.attr")
paw.params = require("paw.params")
paw.ui = require("paw.ui")
paw.view = require("paw.view")
-- The surfaces that views draw themselves (paw/surface.tl).
paw.surface = require("paw.surface")
-- Buffers, windows and tabs (paw/layout.tl).
paw.layout = require("paw.layout")
paw.buf, paw.win, paw.tab = paw.layout.buf, paw.layout.win, paw.layout.tabs
paw.buftype, paw.layouts = paw.layout.buftype, paw.layout.layouts
paw.draw = require("paw.draw")
paw.ui.keybar = require("paw.keybar")
paw.mouse = require("paw.mouse")
-- Roles views mark on their buffers, and the widgets among them (paw/roles.tl).
paw.roles = require("paw.roles")
paw.ui.role, paw.ui.roles = paw.roles.define, paw.roles.registry
require("paw.roles.widgets")
require("paw.roles.notes")
require("paw.roles.arrange")
require("paw.roles.graph")
require("paw.menu")
paw.canvas = require("paw.canvas")
paw.theme = require("paw.theme")
-- The tabs and windows as panes of a graphical frontend (paw/panes.tl).
paw.panes = require("paw.panes")
paw.keymap = require("paw.keymap")
paw.selection = require("paw.selection")
paw.keyrule = require("paw.keyrule")

local objects = require("paw.objects")
paw.Part, paw.Device, paw.Clip, paw.Lane = objects.Part, objects.Device, objects.Clip, objects.Lane
paw.parts, paw.part, paw.device, paw.clip = objects.parts, objects.part, objects.device, objects.clip
paw.lane = objects.lane
paw.add_part = objects.add_part
paw.restore_part, paw.restore_clip, paw.restore_device =
  objects.restore_part, objects.restore_clip, objects.restore_device
paw.master, paw.project, paw.transport, paw.time = objects.master, objects.project, objects.transport, objects.time
paw.midi = objects.midi
-- The modifier stack of a MIDI clip in words, and the top of the stack (paw/modifiers.tl).
paw.modifiers = require("paw.modifiers")
paw.tempo = require("paw.tempo")
-- The grid of time: positions in ticks, and the lines of the grid (paw/timegrid.tl).
paw.timegrid = require("paw.timegrid")
paw.midifile = require("paw.midifile")
paw.audio = require("paw.audio")

-- Plugins an extension ships, and what plugins call their keys (paw/plugins.tl).
paw.plugins = require("paw.plugins")

--- Descriptions of each kind of device that you can add to a part. A kind
--- that an extension added (`paw.plugins.add_dir`) has its extension in `from`.
--- @type function(): {types.DeviceType}
function paw.device_types()
  local list = api.device_types()
  for _, info in ipairs(list) do
    info.from = paw.plugins.from[info.kind]
  end
  return list
end

paw.undo, paw.redo = api.undo, api.redo
paw.cursor = require("paw.cursor")
-- How each class of key moves a position: to grid lines, to things, by steps (paw/motion.tl).
paw.motion = require("paw.motion")
paw.edit = require("paw.edit")
-- Files in languages that compile to Lua (Teal, ...): paw/lang.tl.
paw.lang = require("paw.lang")
-- Entries by key with the extension that put each one (paw/registry.tl).
paw.registry = require("paw.registry")
-- The kinds of each family: stream, clip, part, meta, modifier and producer (paw/kinds.tl), and
-- the declared keys of `meta` (paw/meta.tl).
paw.kinds = require("paw.kinds")
paw.meta = require("paw.meta")
paw.lyrics = require("paw.lyrics")
paw.store = require("paw.store")
require("paw.chain_templates").provide()
-- The kinds of template, and the templates of each in the store (paw/templates.tl).
paw.templates = require("paw.templates")
paw.ext = require("paw.ext")
-- The part graph of a part: its head node, roles and wires (paw/graph.tl).
paw.graph = require("paw.graph")
paw.vca = require("paw.vca")
paw.groups = require("paw.groups")
-- The folds of each window: parts drawn as one row (paw/folds.tl).
paw.folds = require("paw.folds")
-- How tall the rows of each window are: the vertical zoom (paw/vzoom.tl).
paw.vzoom = require("paw.vzoom")
paw.lanes = require("paw.lanes")
-- The part column, and the ruler's rows and marks, which extensions add to.
paw.partcolumn = require("paw.partcolumn")
-- The heads of the arrange view's rows, by name (paw/heads.tl).
paw.heads = require("paw.heads")
paw.extmarks = require("paw.extmarks")
paw.ruler = require("paw.ruler")
paw.tempolane = require("paw.tempolane")
paw.frontend = require("paw.frontend")
paw.audition = require("paw.audition")
paw.regex = require("paw.regex")
paw.pick = require("paw.pick")
paw.part_kinds = require("paw.part_kinds")
-- Kinds of clip, built in and of extensions (paw/clip_kinds.tl).
paw.clip_kinds = require("paw.clip_kinds")
table.insert(paw.frontend.openers, paw.clip_kinds.open)
-- Kinds of modifier that extensions define (paw/modifier_kinds.tl).
paw.modifier_kinds = require("paw.modifier_kinds")
paw.fx = require("paw.fx")
paw.routes = require("paw.routes")
paw.controls = require("paw.controls")
-- Kinds of producer and the jobs of tier kernel (paw/producers.tl).
paw.producers = require("paw.producers")
-- Derived lanes: the store wires of producer nodes (paw/lane_derive.tl).
paw.lane_derive = require("paw.lane_derive")
paw.takes = require("paw.takes")
paw.lane_arm = require("paw.lane_arm")
paw.stretch = require("paw.stretch")
paw.harmony = require("paw.harmony")
paw.chords = require("paw.chords")
paw.editor = require("paw.editor")
paw.snippet = require("paw.snippet")
-- The window's menus, shown by it and built here (paw/window_menus.tl).
require("paw.window_menus")
paw.mouse_menus = require("paw.mouse_menus")

-- JSON, for what extensions keep in files: `paw.json.encode(value, pretty)`
-- gives text, `paw.json.decode(text)` the value, or nil and the reason.
paw.json = { encode = api.json_encode, decode = api.json_decode }
-- Binary formats: base64 and little-endian numbers (paw/bytes.tl), ZIP
-- archives (paw/zip.tl); under them, paw.api's base64_encode/decode,
-- deflate/inflate (raw, zlib, gzip) and crc32.
paw.bytes = require("paw.bytes")
paw.zip = require("paw.zip")
-- XML (paw/xml.tl) and TOML, read and written by the core: a TOML table
-- keeps the order of its keys in `getmetatable(t).__keys`.
paw.xml = require("paw.xml")
paw.toml = { encode = api.toml_encode, decode = api.toml_decode }
-- The files of other programs that `:import`, `:open` and `:export` take
-- (paw/formats.tl): MIDI files here, others from extensions.
paw.formats = require("paw.formats")

-- Values kept by the kernel, so they survive `:reload`.
paw.state = setmetatable({}, {
  __index = function(_, key) return api.state_get(key) end,
  __newindex = function(_, key, value) api.state_set(key, value) end,
})

-- Entry points the kernel calls. Not part of the scripting interface. Each
-- has one row in the table of the kernel (`paw.api.kernel_entries`): the
-- kernel decides by its kind whether the call may start while the Lua heap
-- is over its cap, and runs it with the time limit (`paw.limit.run`).
local K = {}
paw._kernel = K

--- Run the entries of modifier kinds of extensions that the sync collected
--- (paw/modifier_kinds.tl).
function K.modifier_jobs(jobs, first) return paw.modifier_kinds.run_jobs(jobs, first) end

--- The modules that paw starts, in order, after the kernel is ready. An
--- entry is a module, or `{ module, as = "field" }` that also puts it at
--- `paw.<field>`, or `{ name = ..., call = fn }`. `after` names the entries
--- that must start first, with the reason in `why`: `start` stops paw with
--- a message when the list breaks one.
local STARTUP = {
  { name = "theme", call = function() paw.ui.theme(require("paw.theme").groups) end },
  { "paw.statusline", as = "statusline" },
  { name = "status", call = function() paw.status = paw.statusline.status end, after = { "paw.statusline" } },
  "paw.views.arrange",
  "paw.views.status",
  "paw.views.cmdline",
  "paw.views.mixer",
  "paw.views.devices",
  "paw.views.inspector",
  "paw.views.pianoroll",
  "paw.views.eventlist",
  "paw.views.audioclip_description",
  "paw.views.audioclip",
  "paw.views.help",
  "paw.views.adjust",
  "paw.views.effect_windows",
  "paw.views.arrange_description",
  "paw.views.pianoroll_description",
  "paw.views.mixer_description",
  {
    "paw.roll_draw",
    as = "roll_draw",
    after = { "paw.views.pianoroll" },
    why = "it draws on the piano roll as one of its layers, and names the roll's types",
  },
  "paw.views.arrange_mouse",
  "paw.views.pianoroll_mouse",
  "paw.views.panels_mouse",
  { "paw.editor.lanes", as = "editor.lanes" },
  "paw.editor.command",
  "paw.editor.scope",
  "paw.views.pianoroll_lanes",
  "paw.views.pianoroll_note",
  "paw.views.pianoroll_takes",
  "paw.views.pianoroll_stack",
  "paw.views.pianoroll_singer",
  "paw.editor.param_lane",
  { "paw.editor.controls", as = "editor.controls" },
  { "paw.editor.velocity", as = "editor.velocity" },
  { "paw.editor.noteline", as = "editor.noteline" },
  { "paw.editor.takes", as = "editor.takes" },
  "paw.views.derived_lanes",
  { "paw.address", as = "address" },
  { "paw.diagnostic", as = "diagnostic" },
  { "paw.annotation", as = "annotation" },
  "paw.locators",
  { "paw.lsp", as = "lsp" },
  { "paw.step", as = "step" },
  "paw.defaults",
  { name = "layout.setup", call = function() require("paw.layout_commands").setup() end, after = { "paw.defaults" } },
  { "paw.curves", as = "curves" },
  { "paw.plot", as = "plot" },
  { "paw.views.curve", as = "curves.editor", after = { "paw.curves" } },
  { "paw.complete", as = "complete" },
  { name = "fx.setup", call = function() paw.fx.setup() end },
  { name = "routes.setup", call = function() paw.routes.setup() end },
  { "paw.media", as = "media" },
  { "paw.bakes", as = "bakes" },
  { "paw.external", as = "external" },
  { "paw.render", as = "render" },
  { "paw.freeze_block", as = "freeze_block" },
  { "paw.freeze", as = "freeze" },
  { "paw.bounce", as = "bounce" },
  { "paw.scope", as = "scope" },
  { name = "scope.source", call = function() paw.pick.sources:put("scopes", paw.scope.source) end },
  { "paw.marks", as = "marks" },
  { "paw.regions", as = "regions" },
  "paw.ruler_builtin",
  { "paw.chain", as = "chain" },
  { "paw.nest", as = "nest" },
  { name = "nest.source", call = function() paw.pick.sources:put("nests", paw.nest.source) end },
  "paw.marks.keys",
  {
    "paw.workspace",
    as = "workspace",
    after = { "layout.setup" },
    why = "a project's screen is back before the project's workspace opens",
  },
  { "paw.insert", as = "insert" },
  {
    "paw.views.devices_keys",
    after = { "paw.insert" },
    why = "the insert mode of the devices view reads the insert keys",
  },
  "paw.views.graph_keys",
  "paw.template_kinds",
  "paw.template_keys",
  "paw.ripple_keys",
  { "paw.textbuf", as = "textbuf" },
  "paw.cmdwin",
  "paw.logfile",
  "paw.views.partlist",
  { "paw.views.files", as = "files" },
  { "paw.recent", as = "recent" },
  { "paw.shada", as = "shada" },
  { "paw.learn", as = "learn" },
  { "paw.remote", as = "remote" },
  { "paw.scene", as = "scene" },
  { "paw.autosave", as = "autosave" },
  { "paw.loading", as = "loading" },
  { "paw.undofile", as = "undofile" },
  { "paw.reconnect", as = "reconnect" },
  { "paw.qf", as = "qf" },
  "paw.views.qflist",
  { "paw.ex", as = "ex" },
  { "paw.export", as = "export" },
  { "paw.query", as = "query" },
  { "paw.grep", as = "grep" },
  "paw.keymap.native",
  { "paw.action", as = "action" },
  "paw.structure",
  { "paw.markdown", as = "markdown" },
  { "paw.help", as = "help" },
}

--- Start the entries of `list` in order. Stops paw with a message when an
--- entry starts before an entry that it names in `after`.
local function start(list)
  local started = {}
  for _, entry in ipairs(list) do
    if type(entry) == "string" then entry = { entry } end
    local name = entry.name or entry[1]
    for _, first in ipairs(entry.after or {}) do
      if not started[first] then
        local why = entry.why and " (" .. entry.why .. ")" or ""
        error(string.format("paw starts %s after %s%s, but %s has not started", name, first, why, first), 0)
      end
    end
    if entry.call then
      entry.call()
    else
      local module = require(entry[1])
      if entry.as then
        local place, field = paw, entry.as
        local head, rest = field:match("^([^.]+)%.(.+)$")
        while head do
          place, field = place[head], rest
          head, rest = field:match("^([^.]+)%.(.+)$")
        end
        place[field] = module
      end
    end
    started[name] = true
  end
end

function K.startup()
  start(STARTUP)
  paw.ui.start_ticker()

  paw.luadev = require("paw.luadev")
  -- `:checkhealth`, and the checks extensions add (paw/health.lua).
  paw.health = require("paw.health")
  require("paw.graph_text")
  require("paw.views.stack_recipe")
  require("paw.views.lyric_sheet")
  -- `:profile`: LuaJIT's sampling profiler (paw/profile.tl).
  paw.profile = require("paw.profile")
  -- Extensions that wait for their first use (paw/lazy.tl).
  paw.ext.lazy = require("paw.lazy")
  local env = api.env()
  -- The keys mapped from now on are the user's or an extension's, not paw's own.
  paw.keymap.defaults_done()
  -- Extensions the program was built with (`paw.withExtensions` in the
  -- flake): part of the program, so loaded with `--clean` too.
  paw.ext.load_packaged(os.getenv("PAW_EXTENSIONS"))
  if not env.clean then
    paw.luadev.add_dir(env.config_dir .. "/devices", paw.luadev.RANK_CONFIG)
    paw.ext.load_dir(env.config_dir .. "/extensions")
    -- init.lua, or init.tl (or another language's) when there is no init.lua.
    local init = paw.lang.find(env.config_dir .. "/init")
    if init then
      api.startup_enter()
      local chunk, err = paw.lang.loadfile(init)
      if chunk then
        paw.try(paw.limit.untrusted(chunk))
      else
        paw.notify(err, "error")
      end
      api.startup_leave("sourcing " .. init)
    end
    paw.snippet.load_dir(env.config_dir .. "/snippets", "config")
  end
  messages.say_warnings()
  -- An extension that loads from now on says why in `:extensions`.
  paw.ext.started = true
  -- All modules, extensions and the configuration declared their events
  -- now: check the names that subscriptions gave as text (paw/events.tl).
  events.check_names()
  paw.emit(events.startup, {})
end

--- The program is about to end.
function K.exit() paw.emit(events.exit, {}) end

--- The command line, which runs while the Lua heap is full: `:w` and
--- `:q` stay. While the heap is over its cap, the kernel gives `:` and
--- the keys of a seat whose keys go to the command line
--- (`paw.api.keys_to_cmdline`) to `K.cmdline_key`. Lua draws no frame
--- then, so the kernel draws the prompt on the command row.
local function cmdline() return require("paw.views.cmdline") end

--- Tell the kernel whether the keys of the seat go to the command line,
--- and while the heap is full, describe the command row that it draws.
local function tell_cmdline()
  api.keys_to_cmdline(cmdline().grabbing())
  if paw.limit.full() then cmdline().describe_for_kernel() end
end

--- Tell the kernel whether the keys of the seat that is left go to the
--- command line: a prompt that closed in it in the turn of another seat
--- does not leave its keys in the reserve of a full heap. Take what the
--- commands that the kernel ran for the seat left (`paw.keymap.take_done`):
--- the end of the turn is in the instance's seat, and the frame of the
--- seat that is left shows its message.
local function leave_seat()
  api.keys_to_cmdline(cmdline().grabbing())
  paw.keymap.take_done()
end
paw.seats.on_leave(leave_seat)

--- A key in the reserve of a full heap: `:` opens the command line also
--- over another grab (a menu, `:step.learn`): each grab over the prompt
--- of the command line, or each grab when no prompt is open, ends.
local function typed_in_reserve(key)
  if key == ":" and paw.limit.full() then require("paw.grab").cancel_over(cmdline().grab()) end
  paw.keymap.dispatch(key)
end

--- A key of the user, with `dispatch` for it. The kernel draws no frame
--- for a key by itself: the key draws the frame that the setters of state
--- asked for (paw/keymap.tl), else the whole screen.
local function typed(key, dispatch)
  turn.had_input()
  local redraws = api.ui_redraws()
  if paw.hooks.key(key) then
    -- The keys of a finished command (`dd`, `3>ic`) label the undo step it makes.
    -- Keys typed into a prompt are text, not commands.
    local keys = not paw.ui.grabbed() and paw.keymap.pending() .. key
    -- A key acts in the window with the keyboard, with its state.
    paw.layout.settle()
    paw.try(paw.limit.named, "the key " .. key, dispatch, key)
    if keys and paw.keymap.pending() == "" then api.undo_keys(keys) end
  end
  tell_cmdline()
  if api.ui_redraws() == redraws then api.ui_redraw() end
end

function K.key(key) typed(key, paw.keymap.dispatch) end

function K.cmdline_key(key) typed(key, typed_in_reserve) end

--- A key that the kernel read in a prompt changed its text, and Lua hears
--- the change: it finds the completions when `find`, and shows what the
--- line acts on.
function K.cmdline_changed(find)
  paw.try(cmdline().changed, find)
  tell_cmdline()
end

--- Enter in a prompt whose keys the kernel read: the prompt runs its text.
function K.cmdline_enter() typed("<CR>", paw.keymap.dispatch) end

--- The Lua heap got full: the kernel draws the command row from now on.
function K.heap_full() tell_cmdline() end

--- The cursor alone moved: draw the move in the window with the keyboard.
function K.moved() return paw.ui.moved() end

--- An operator on the region that the kernel found after it.
function K.operator(spec)
  paw.try(paw.keymap.operate, spec)
  api.ui_redraw()
end

--- The keys of a macro or of `.` from the first one that the kernel could
--- not take.
function K.replay(keys)
  paw.try(paw.keymap.replay_kernel, keys)
  api.ui_redraw()
end

function K.paste(text)
  local grab = paw.ui.grabbed()
  if grab then grab.key(text, true) end
end

--- A paste into the command line runs while the Lua heap is full, as its
--- keys do: a path can go into `:w `.
function K.cmdline_paste(text)
  K.paste(text)
  tell_cmdline()
end

function K.mouse(event)
  turn.had_input()
  paw.ui.mouse(event)
end

--- A frame of the animation of the view `name` in the window `win` of
--- `w` by `h` cells, at `t` ms of the schedule clock.
function K.animate(name, win, w, h, t) return paw.surface.frame(name, win, w, h, t) end

--- A press on a box of a surface that the kernel took, or a move of a
--- drag after it.
function K.box_press(win, id, event)
  turn.had_input()
  paw.ui.box_pressed(win, id, event)
end

--- The terminal or the window got the focus of the desktop, or lost it.
function K.focus(on)
  paw.ui.has_focus = on
  paw.emit("ui.focus", { focused = on })
end

function K.resize(width, height) paw.emit("ui.resized", { width = width, height = height }) end

--- The kernel's own call at the end of a turn, after it pushed the edits to
--- the engine, with the seats in which Lua ran in the turn
--- (docs/reference/the-order-of-a-turn.md).
function K.close_turn(seats) turn.close(seats) end

--- The kernel read a key of a picker that hears the item under its
--- selection, and the selection went to another item.
function K.pick_moved() paw.pick.moved() end

--- A timer fired.
function K.timer(fn) fn() end

function K.render(width, height) paw.ui.render(paw.ui.Buf.root(width, height)) end

--- Only the live parts of the screen drawn again (`paw.api.ui_redraw_live`):
--- false when it must be drawn whole.
function K.render_live(width, height) return paw.ui.render_live(paw.ui.Buf.root(width, height)) == true end

--- The components of the status line that the kernel asks again at an
--- interval, by their numbers (`paw.statusline.answer`).
function K.status(ids) paw.statusline.answer(ids) end

--- One view drawn by itself: the window number `window` of the frame
--- that the kernel composes (`paw.api.ui_compose`), or with no `window`
--- a window of a graphical frontend (`paw.api.ui_view_snapshot`).
function K.render_view(name, width, height, window)
  if window then return paw.ui.render_window(window) end
  paw.ui.render_view(name, paw.ui.Buf.root(width, height))
end

--- The surface that the maker of the view `name` gives the window
--- `window` of `width` by `height` cells.
function K.surface(name, window, width, height) return paw.surface.make(name, window, width, height) end

--- Ask for the whole frame, and give back what a command of the control
--- socket returned: a command asks for no frame itself.
local function drawn(...)
  api.ui_redraw()
  return ...
end

--- Calls from the control socket: `eval`, `cmd`, `keys`, what `paw.remote`
--- offers a connection (`client` is its number), or any `paw.api` function.
--- Each has the time limit a key has: the window's gestures come this way.
local function rpc(method, params, client)
  local offered = paw.remote.methods[method]
  if offered then
    return offered(client or 0, unpack(params))
  elseif method == "eval" then
    local code = params[1]
    if type(code) ~= "string" then error("`eval` takes the code to run, as a string", 0) end
    local chunk, err = loadstring("return " .. code, "=rpc")
    if not chunk then
      chunk, err = loadstring(code, "=rpc")
    end
    if not chunk then error(err, 0) end
    return chunk(unpack(params, 2))
  elseif method == "cmd" then
    local line = table.concat(params, " ")
    -- Named by the line, as one typed after `:` is.
    api.undo_label(nil)
    api.undo_label(":" .. line)
    return drawn(paw.commands.exec(line))
  elseif method == "keys" then
    return paw.keymap.feed(params[1])
  elseif method == "render" then
    -- Through `paw.render`, so that what listens for `render.before` hears of it.
    return paw.render(unpack(params))
  elseif api[method] then
    return api[method](unpack(params))
  end
  error("no method `" .. tostring(method) .. "`", 0)
end

--- A request of the connection `client`, named by its method for the time
--- limit. Its error goes to the connection.
local function request(method, params, client)
  if type(params) ~= "table" then params = { params } end
  turn.had_input()
  return paw.limit.named("the request `" .. tostring(method) .. "`", rpc, method, params, client)
end

function K.rpc(method, params, client) return request(method, params, client) end

--- A connection on the control socket closed.
function K.rpc_closed(client)
  paw.remote.closed(client)
  paw.scene.closed(client)
  paw.seats.close(client)
end

--- Whose turn it is: a connection with a seat of its own, or 0.
function K.seat(client) paw.seats.enter(client) end

--- A connection's terminal attached, or went away.
function K.seat_open(client, why) paw.seats.open(client, why) end

function K.seat_close(client, why) paw.seats.close(client, why) end

-- With a screen attached, stdout belongs to the terminal UI.
local raw_print = print
function print(...)
  if not api.ui_attached() then return raw_print(...) end
  local parts = {}
  for i = 1, select("#", ...) do
    parts[i] = tostring((select(i, ...)))
  end
  paw.notify(table.concat(parts, "  "))
end

return paw
