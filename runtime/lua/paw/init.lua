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
local kernel_events = require("paw.events.kernel")
local changes = require("paw.changes")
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
local collector = require("paw.collector")
--- What the kernel can do with the next keys (paw/keymap/native.tl), once the runtime has started.
local keys_native
-- What paw works out from the project (paw/derived.tl): `settle` gives it
-- the events of the kernel before it sends them.
local derived = require("paw.derived")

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

--- Say what the kernel warns of: a few at most, and how many more there
--- are (in the log), when one edit warns of thousands of things.
local function warn()
  local list = api.warnings()
  for i, warning in ipairs(list) do
    if i <= 5 then
      paw.notify(warning, "warn")
    else
      api.log(warning, "warn")
    end
  end
  if #list > 5 then paw.notify(string.format("and %d more warnings, in the log", #list - 5), "warn") end
end

-- Entry points the kernel calls. Not part of the scripting interface. Each
-- has one row in the table of the kernel (`paw.api.kernel_entries`): the
-- kernel decides by its kind whether the call may start while the Lua heap
-- is over its cap, and runs it with the time limit (`paw.limit.run`).
local K = {}
paw._kernel = K

--- Run the entries of modifier kinds of extensions that the sync collected
--- (paw/modifier_kinds.tl).
function K.modifier_jobs(jobs, first) return paw.modifier_kinds.run_jobs(jobs, first) end

function K.startup()
  paw.ui.theme(require("paw.theme").groups)
  paw.statusline = require("paw.statusline")
  paw.status = paw.statusline.status
  for _, name in ipairs({
    "arrange",
    "status",
    "cmdline",
    "mixer",
    "devices",
    "inspector",
    "pianoroll",
    "eventlist",
    "help",
    "adjust",
    "effect_windows",
  }) do
    require("paw.views." .. name)
  end
  require("paw.views.arrange_description")
  require("paw.views.pianoroll_description")
  require("paw.views.mixer_description")
  -- Insert mode's drawing, which draws on the piano roll as one of its
  -- layers (paw/roll_draw.tl). It names the roll's types, so the roll
  -- cannot load it.
  paw.roll_draw = require("paw.roll_draw")
  -- What the pointer does in them: the window's gestures, in cells.
  for _, name in ipairs({ "arrange_mouse", "pianoroll_mouse", "panels_mouse" }) do
    require("paw.views." .. name)
  end
  paw.editor.lanes = require("paw.editor.lanes")
  require("paw.editor.command")
  require("paw.views.pianoroll_lanes")
  require("paw.views.pianoroll_note")
  require("paw.views.pianoroll_takes")
  require("paw.views.pianoroll_stack")
  require("paw.views.pianoroll_singer")
  require("paw.editor.param_lane")
  paw.editor.controls = require("paw.editor.controls")
  paw.editor.velocity = require("paw.editor.velocity")
  paw.editor.noteline = require("paw.editor.noteline")
  paw.editor.takes = require("paw.editor.takes")
  require("paw.views.derived_lanes")
  paw.address = require("paw.address")
  paw.diagnostic = require("paw.diagnostic")
  paw.annotation = require("paw.annotation")
  require("paw.locators")
  paw.lsp = require("paw.lsp")
  -- Step input from a MIDI controller, and the views that take it (paw/step.tl).
  paw.step = require("paw.step")
  require("paw.defaults")
  paw.layout.setup()
  paw.curves = require("paw.curves")
  paw.plot = require("paw.plot")
  paw.curves.editor = require("paw.views.curve")
  paw.complete = require("paw.complete")
  paw.fx.setup()
  paw.routes.setup()
  paw.media = require("paw.media")
  paw.bakes = require("paw.bakes")
  paw.external = require("paw.external")
  -- Rendering: `paw.render(path, opts)` renders the project to a file, and
  -- the module has the tags and the render that runs in the background
  -- (paw/render.tl).
  paw.render = require("paw.render")
  -- Freezing parts and blocks of subprojects, and the scope of each
  -- window: a part of the song.
  paw.freeze_block = require("paw.freeze_block")
  paw.freeze = require("paw.freeze")
  -- Parts rendered into the project as a new audio part (paw/bounce.tl).
  paw.bounce = require("paw.bounce")
  paw.scope = require("paw.scope")
  paw.pick.sources:put("scopes", paw.scope.source)
  -- The marks of the song and the regions (paw/marks.tl, paw/regions.tl).
  paw.marks = require("paw.marks")
  paw.regions = require("paw.regions")
  -- The rows and the marks that paw puts on the ruler (paw/ruler_builtin.tl).
  require("paw.ruler_builtin")
  -- The chain of a part's devices: splits, branches, linked racks (paw/chain.tl).
  paw.chain = require("paw.chain")
  -- paw.chain is below the screen (tools/lint/layers.txt): it shows its messages here.
  paw.chain.say = paw.notify
  -- Subprojects: parts with a timeline of their own (paw/nest.tl).
  paw.nest = require("paw.nest")
  -- paw.nest is below this module (tools/lint/layers.txt): it gets paw.flush here.
  paw.nest.flush = paw.flush
  paw.pick.sources:put("nests", paw.nest.source)
  -- The keys and commands of the marks: they enter subprojects (paw/marks/keys.tl).
  require("paw.marks.keys")
  -- Workspaces: a named screen for each task (paw/workspace.tl). It
  -- follows paw.layout.setup, so that a project's screen is back before
  -- the project's workspace opens.
  paw.workspace = require("paw.workspace")
  -- Insert mode in the arrange view, and what its keys insert (paw/insert.tl).
  paw.insert = require("paw.insert")
  -- The keys of the devices view, with its insert mode, which reads the
  -- insert keys of paw.insert.
  require("paw.views.devices_keys")
  -- The graph view of the routes, and its keys and commands.
  require("paw.views.graph_keys")
  -- The kinds part and rack, and the commands and keys of templates.
  require("paw.template_kinds")
  require("paw.template_keys")
  require("paw.ripple_keys")
  -- Listings edited as text (`:e paw://parts`), and the kinds built in.
  paw.textbuf = require("paw.textbuf")
  -- The command-line window: `q:`, `q/`, Ctrl-f in a prompt (paw/cmdwin.tl).
  require("paw.cmdwin")
  -- `:log`, `:log!`, `:log dump` and the option `loglevel` (paw/logfile.tl).
  require("paw.logfile")
  require("paw.views.partlist")
  paw.files = require("paw.views.files")
  paw.recent = require("paw.recent")
  paw.shada = require("paw.shada")
  paw.learn = require("paw.learn")
  paw.remote = require("paw.remote")
  -- What graphical frontends are sent of the views they show (paw/scene.tl).
  paw.scene = require("paw.scene")
  paw.autosave = require("paw.autosave")
  paw.autosave.flush = paw.flush
  paw.loading = require("paw.loading")
  paw.undofile = require("paw.undofile")
  paw.reconnect = require("paw.reconnect")
  paw.qf = require("paw.qf")
  require("paw.views.qflist")
  paw.ex = require("paw.ex")
  -- `:export`: the plan of the files, the queue and the message at the end
  -- (paw/export.tl).
  paw.export = require("paw.export")
  -- Searching the project: queries over its tree, and its text.
  paw.query = require("paw.query")
  paw.grep = require("paw.grep")
  keys_native = require("paw.keymap.native")
  paw.action = require("paw.action")
  require("paw.structure")
  -- The manual inside the program (`:help`).
  paw.markdown = require("paw.markdown")
  paw.help = require("paw.help")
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
  warn()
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

--- Give `<Esc>` to each grabber that is not the command line's, while
--- that ends it, then drop one that stays.
local function end_grabbers()
  for _ = 1, 8 do
    local grabber = paw.ui.grabber
    if not grabber or cmdline().grabbing() then return end
    grabber("<Esc>")
    if paw.ui.grabber == grabber then break end
  end
  if paw.ui.grabber and not cmdline().grabbing() then paw.ui.grabber = nil end
end

--- A key in the reserve of a full heap: `:` opens the command line also
--- over another grabber (a menu, `:step.learn`), which gets `<Esc>` first,
--- so that its owner ends it.
local function typed_in_reserve(key)
  if key == ":" and paw.limit.full() then end_grabbers() end
  paw.keymap.dispatch(key)
end

--- A key of the user, with `dispatch` for it.
local function typed(key, dispatch)
  if paw.remote and paw.remote.touch then paw.remote.touch() end
  paw.keymap.screen_kept = false
  paw.keymap.screen_moved = false
  if paw.hooks.key(key) then
    -- The keys of a finished command (`dd`, `3>ic`) label the undo step it makes.
    -- Keys typed into a prompt are text, not commands.
    local keys = not paw.ui.grabber and paw.keymap.pending() .. key
    -- A key acts in the window with the keyboard, with its state.
    paw.layout.settle()
    paw.try(paw.limit.named, "the key " .. key, dispatch, key)
    if keys and paw.keymap.pending() == "" then api.undo_keys(keys) end
  end
  tell_cmdline()
  -- The kernel draws no frame for a key by itself: the whole screen,
  -- unless the keymap drew only the lines (the key of a prompt, a key
  -- that only waits for the next one).
  if paw.keymap.screen_kept then return end
  if paw.keymap.screen_moved and not api.ui_whole_asked() then
    api.ui_moved()
  else
    api.ui_redraw()
  end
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
  if paw.ui.grabber then paw.ui.grabber(text, true) end
end

--- A paste into the command line runs while the Lua heap is full, as its
--- keys do: a path can go into `:w `.
function K.cmdline_paste(text)
  K.paste(text)
  tell_cmdline()
end

function K.mouse(event)
  if paw.remote and paw.remote.touch then paw.remote.touch() end
  paw.ui.mouse(event)
end

--- A frame of the animation of the view `name` in the window `win` of
--- `w` by `h` cells, at `t` ms of the schedule clock.
function K.animate(name, win, w, h, t) return paw.surface.frame(name, win, w, h, t) end

--- A press on a box of a surface that the kernel took, or a move of a
--- drag after it.
function K.box_press(win, id, event)
  if paw.remote and paw.remote.touch then paw.remote.touch() end
  paw.ui.box_pressed(win, id, event)
end

--- The terminal or the window got the focus of the desktop, or lost it.
function K.focus(on)
  paw.ui.has_focus = on
  paw.emit("ui.focus", { focused = on })
end

function K.resize(width, height) paw.emit("ui.resized", { width = width, height = height }) end

--- Deliver the change events of the edits pushed to the engine until now.
--- @type function()
local function deliver_rounds()
  -- Handlers may edit the project and cause more events, so go round until
  -- it is quiet, with a limit in case two handlers keep triggering each other.
  -- The kernel pushed the edits of the turn before the first round; the
  -- edits of the handlers are pushed before each round after it.
  for round = 1, 64 do
    if round > 1 then api.flush() end
    local list = api.events_take()
    local count = changes.count(list)
    if count == 0 then return end
    derived.taken(list)
    paw.hooks.note(list)
    events.emit_named(kernel_events.changes, list)
    for i = 1, count do
      local name = list.name[i]
      if name == "changed" then
        warn()
        api.ui_redraw()
      elseif name == "transport.record" or name == "transport.recorded" or name == "transport.lost" then
        -- What starting a take has to say (a punch range already passed),
        -- what making its clips had to say (a writer failed), and an input
        -- that loses sound while it records (the disk falls behind).
        warn()
      end
      if events.heard(name) then paw.emit(name, changes.payload(list, i)) end
    end
  end
  paw.notify("event handlers keep triggering each other; stopped delivering events for this turn", "error")
end

--- `deliver_rounds`, marked as one delivery for the kernel: what the
--- handlers change as a project opens is part of the opening.
local function deliver() api.events_deliver(deliver_rounds) end

--- Push the edits made until now to the engine, and send their change
--- events. The kernel does this at the end of each turn. Call `paw.flush()`
--- to make handlers run sooner.
function paw.flush()
  api.flush()
  deliver()
end

--- The steps of the end of a turn, each with its name for the time limit.
--- Hooks come before the scenes: `edit.before` may take the turn back, and
--- the scenes sent after it must show what stayed. A step that fails does
--- not stop the steps after it.
local turn_steps = {
  { "the commands of the kernel", function() paw.keymap.take_done() end },
  { "an event handler", deliver },
  { "the end of a turn", function() paw.hooks.turn() end },
  { "a function of paw.after_turn", function() timers.run_after_turn(paw.flush) end },
  {
    "sending scenes",
    function()
      if paw.scene then paw.scene.turn() end
    end,
  },
  {
    "sending the state",
    function()
      if paw.remote and paw.remote.turn then paw.remote.turn() end
    end,
  },
  {
    "the keys for the kernel",
    function()
      if keys_native then keys_native.turn() end
    end,
  },
  { "the collector", function() collector.turn() end },
  {
    "the reader of the keys",
    function()
      api.keys_reader_set(paw.keymap.reader(cmdline().reader()))
      api.keys_to_cmdline(cmdline().grabbing())
    end,
  },
}

--- The kernel's own call at the end of a turn, after it pushed the edits to
--- the engine (docs/reference/the-order-of-a-turn.md).
function K.close_turn()
  for _, step in ipairs(turn_steps) do
    paw.try(paw.limit.named, step[1], step[2])
  end
end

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

--- Calls from the control socket: `eval`, `cmd`, `keys`, what `paw.remote`
--- offers a connection (`client` is its number), or any `paw.api` function.
--- Each has the time limit a key has: the window's gestures come this way.
local function rpc(method, params, client)
  local offered = paw.remote and paw.remote.methods[method]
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
    return paw.commands.exec(line)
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
  if paw.remote and paw.remote.touch then paw.remote.touch() end
  return paw.limit.named("the request `" .. tostring(method) .. "`", rpc, method, params, client)
end

function K.rpc(method, params, client) return request(method, params, client) end

--- A connection on the control socket closed.
function K.rpc_closed(client)
  if paw.remote then paw.remote.closed(client) end
  if paw.scene then paw.scene.closed(client) end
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
