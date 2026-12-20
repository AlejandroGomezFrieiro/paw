-- The status line, like lualine's: sections of components, set up in Lua.
--
--   paw.statusline.setup({
--     sections = { a = { "mode" }, c = { "transport", "tempo" }, z = { "project" } },
--     theme = "default",
--     views = { pianoroll = { sections = { c = { "cursor" } } } },
--   })
--
-- Six sections, `a b c` from the left and `x y z` to the right edge. A
-- component is the name of one (`paw.status.components`), a function
-- `fn(ctx)`, or a table `{ name_or_function, min = 90, rank = 6, style =
-- "StatusDim", cond = fn, fmt = fn }`. What it returns is nothing (it has
-- nothing to say), a string, or a list of `{ text, style }` pieces. `min`
-- is the narrowest screen it is shown on and `rank` how late it is dropped
-- when the line is too long (higher goes first; 0 never). A component with
-- `key(ctx)` is called again only when that changes, so that a line with
-- many components costs what has changed. A component with `bind` is a
-- value that the kernel formats on each frame (the clock), and one with
-- `update` says when the kernel asks its `fn` again. The kernel draws the
-- line on the terminal's screen (`describe`), and fits it to the width.
-- The window is told the same line (`paw.frontend`), so that both show one
-- status line.
--
-- Other bars use the same sections: `winbar` (on the title bar of the
-- window with the keys) and `inactive_winbar` (of the others), and
-- `tabline` (at the right of the tabs; `always = true` shows the row with
-- one tab too). `views` changes sections for the view that has the keys;
-- `inactive_sections` are used while a float has them.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local util = require("paw.util")
local options = require("paw.options")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local derived = require("paw.derived")
local pack = require("paw.pack")
local registry = require("paw.registry")
local messages = require("paw.messages")
local seats = require("paw.seats")
local timegrid = require("paw.timegrid")
local type contracts = require("paw.contracts")
local type types = require("paw.types")

local type Context = contracts.StatusContext
local type Theme = contracts.StatusContext.Theme
local type Component = contracts.StatusComponent
local type StatusText = contracts.StatusText
local type Piece = contracts.Piece

--- A value this module copies and never reads.
local record Value
end

local opt = options.opt

--- A function that is a component (`fn(ctx)`).
local type ComponentFn = function(ctx?: Context): StatusText

--- An entry of a section given as a table: the component (its name or a
--- function) first, or as `fn`, and what changes it here.
local record Entry is {string | ComponentFn}
  fn: ComponentFn
  min: integer
  rank: integer
  style: string
  cond: function(ctx?: Context): boolean
  fmt: function(text: string): string
end

--- An entry of a section: the name of a component, a function, or a table.
local type SectionEntry = string | ComponentFn | Entry

--- The sections by letter: `a b c` from the left, `x y z` to the right.
local type Sections = {string: {SectionEntry}}

--- The separators between sections and between components (nil for the
--- default, "" for none).
local record Separators
  section: string
  component: string
end

--- A bar's sections, and the sections for the view that has the keys.
local record Bar
  sections: Sections
  views: {string: Bar}
  --- The tab line shows with one tab too.
  always: boolean
end

--- What `setup` takes, and what the line is made from (`config`): the
--- theme, by name or as groups, the separators, the sections, the sections
--- of each view, the sections while a float has the keys, and the other bars.
local record Config
  theme: string | Theme
  separators: Separators
  sections: Sections
  views: {string: Bar}
  inactive_sections: Sections
  winbar: Bar
  inactive_winbar: Bar
  tabline: Bar
end

--- What `setup` takes: as `Config`, and false to take a bar away.
local record Setup
  theme: string | Theme
  separators: Separators
  sections: Sections
  views: {string: Bar}
  inactive_sections: Sections
  winbar: Bar | boolean
  inactive_winbar: Bar | boolean
  tabline: Bar | boolean
end

--- A segment of the line: its pieces, its `rank`, `pill` for a coloured
--- label, `name` for the segment cut before others go, and its section.
--- A segment of a value that the kernel formats has `bind`, and its
--- pieces of now. One that the kernel asks again has `every` and `id`.
local record Segment is {Piece}
  rank: integer
  pill: boolean
  name: boolean
  section: string
  bind: types.Bound
  every: number
  id: integer
end

--- The segments of a line (`paw.statusline.segments`), and the errors of
--- the components that failed.
local record Segments
  left: {Segment}
  right: {Segment}
  errors: {string}
end

--- A line fitted to its width (`paw.statusline.line`): each side as pieces.
local record Line
  left: {Piece}
  right: {Piece}
  errors: {string}
end

--- What `M.draw`, `M.line` and `M.segments` may add to the context.
local record Extra
  view: string
  focused: boolean
end

--- What `paw.statusline.stats` counts: components called and taken from
--- their cache, or kept while the song plays (`update = "stopped"`).
local record Stats
  calls: integer
  cached: integer
end

local record M
  type Context = Context
  type Theme = Theme
  type Entry = Entry
  type SectionEntry = SectionEntry
  type Sections = Sections
  type Separators = Separators
  type Bar = Bar
  type Config = Config
  type Setup = Setup
  type Segment = Segment
  type Segments = Segments
  type Line = Line
  type Extra = Extra
  type Stats = Stats
  themes: {string: Theme}
  stats: Stats
  --- True after `setup`.
  set_up: boolean
  config: function(): Config
  --- What work in the background tells the component `work`: its words
  --- (`measuring the song`) and how much of it is done, from 0 to 1.
  record Work
    label: string
    fraction: number
  end
  --- A function that tells how far its work is, or nil while it does
  --- not run.
  type WorkFn = function(): Work
  --- `paw.status`: the components of the status line. `components`
  --- holds them by name, and `component` puts one. `work` holds the
  --- functions of the work in the background that the component `work`
  --- shows, by name.
  record Status
    components: registry.Registry<Component>
    component: function(name: string, spec: Component | ComponentFn): Component
    work: registry.Registry<WorkFn>
  end
  status: Status
end
-- A change of a component draws the line again.
local components: registry.Registry<Component> = registry.new(
  "statusline", "status line components", {changed = function() api.ui_redraw() end}
)
M.themes, M.stats = {}, {calls = 0, cached = 0}

local LEFT, RIGHT = {"a", "b", "c"}, {"x", "y", "z"}
local SIDES: {string: {string}} = {left = LEFT, right = RIGHT}
local NONE: {SectionEntry} = {}

-- What each is called, so that the line does not change shape as the width
-- changes by a column; see the specs below for the narrowest screens.
local default: Config = {
  theme = "default",
  separators = {},
  sections = {
    a = {"mode"},
    b = {},
    c = {
      "macro",
      "loading",
      "transport",
      "clock",
      "tempo",
      "flags",
      "render",
      "pack",
      "rescan",
      "work",
      "frozen",
      "diagnostics",
      "qf",
      "pointer",
      "grid",
      "selection",
      "view",
    },
    x = {"keys", "workspace", "scope", "project", "engine", "cpu"},
    y = {},
    z = {},
  },
}

local config: Config

local unpack = (_G as {string: function({SectionEntry}): SectionEntry...}).unpack

local function copy_sections(sections: Sections): Sections
  local out: Sections = {}
  for _, letter in ipairs({"a", "b", "c", "x", "y", "z"}) do
    out[letter] = sections and sections[letter] and {unpack(sections[letter])} or nil
  end
  return out
end

local function fresh(): Config
  return {theme = default.theme, separators = {}, sections = copy_sections(default.sections), views = {}}
end

--- Change the line: only what is given changes. `sections` replaces the
--- sections it names, `views` and the other bars likewise.
function M.setup(opts?: Setup)
  config = config or fresh()
  M.set_up = true
  opts = opts or {}
  if opts.theme ~= nil then
    config.theme = opts.theme
  end
  if opts.separators ~= nil then
    config.separators = opts.separators
  end
  if opts.inactive_sections ~= nil then
    config.inactive_sections = opts.inactive_sections
  end
  for letter, list in pairs(opts.sections or {}) do
    config.sections[letter] = list
  end
  for view, spec in pairs(opts.views or {}) do
    config.views[view] = spec
  end
  -- A bar given as false goes.
  local function bar(given: Bar | boolean): Bar
    if given is Bar then
      return given
    end
    return nil
  end
  if opts.winbar ~= nil then
    config.winbar = bar(opts.winbar)
  end
  if opts.inactive_winbar ~= nil then
    config.inactive_winbar = bar(opts.inactive_winbar)
  end
  if opts.tabline ~= nil then
    config.tabline = bar(opts.tabline)
  end
  api.ui_redraw()
end

--- Back to the line as it comes.
function M.reset()
  config = fresh()
  M.set_up = false
  api.ui_redraw()
end

--- The status line's configuration as `setup` made it.
function M.config(): Config
  config = config or fresh()
  return config
end

--- The longest interval of `update = { every = ms }`: a day.
local LONGEST_EVERY = 86400000

--- The options of a component that are gone, and what to give in place
--- of each.
local GONE: {string: string} = {
  still = "`update = \"events\"` (the default)",
  moves = "`bind` (a value that paw formats) or `update = { every = ms }`",
}

--- Add a component, as an extension does: `paw.status.component("pulse",
--- function(ctx) return "♥" end)`, or with the fields of a table: `fn`
--- with `update` ("events", "stopped" or `{ every = ms }`), or `bind` (a
--- value that the kernel formats: "transport", "clock", "tempo", "cpu",
--- "engine", "take"); and `min`, `rank`, `style`, `key`, `cond`.
local function define(name: string, spec: Component | ComponentFn): Component
  local c: Component
  if spec is ComponentFn then
    c = {fn = spec}
  else
    c = spec
  end
  assert(
    type(name) == "string" and type(c) == "table" and (type(c.fn) == "function") ~= (c.bind ~= nil),
    "usage: paw.status.component(name, function(ctx) ... end), or with { bind = value } in place of the function"
  )
  local update = c.update
  assert(
    update == nil or update == "events" or update == "stopped" or update is contracts.StatusEvery,
    "paw.status.component: update is \"events\", \"stopped\" or { every = ms }"
  )
  if update is contracts.StatusEvery then
    local every = update.every
    assert(
      type(every) == "number" and every >= 1 and every <= LONGEST_EVERY,
      "paw.status.component: every is a number of milliseconds from 1 to "
        .. LONGEST_EVERY
        .. ", not "
        .. tostring(every)
    )
  end
  local old = c as {string: boolean | function}
  for option, instead in pairs(GONE) do
    if rawget(old, option) ~= nil then
      messages.notify(
        "paw.status.component(\"" .. name .. "\"): `" .. option .. "` is gone, give " .. instead .. " in its place",
        "warn"
      )
    end
  end
  c.name = name
  components:put(name, c)
  return c
end
local work: registry.Registry<M.WorkFn> = registry.new("status work", "work on the status line")
work:put(
  "derived", function(): M.Work local p = derived.progress(); return p and {label = p.label, fraction = p.fraction} end
)
M.status = {components = components, component = define, work = work}

-- Themes ----------------------------------------------------------------------------

-- Which highlight group each part is drawn in. `mode` is by mode letter
-- (`n`, `i`, `x`, `o`, `c`); a section's group is what a component that
-- gives only text is drawn in.
M.themes.default = {
  mode = {
    n = "StatusMode",
    i = "StatusInsert",
    x = "StatusVisual",
    o = "StatusPending",
    c = "StatusCommand",
    REC = "StatusModeRec",
  },
  a = "StatusLine",
  b = "StatusLine",
  c = "StatusLine",
  x = "StatusLine",
  y = "StatusLine",
  z = "StatusLine",
  sep = "StatusSep",
}

--- A theme with the groups of `over` laid over those of `base`.
local function merged(base: Theme, over: Theme): Theme
  return util.merge(base as {string: Value}, over as {string: Value}) as Theme
end

-- One colour for the mode, whichever it is.
M.themes.mono = merged(
  M.themes.default, {mode = {n = "StatusMode", i = "StatusMode", x = "StatusMode", o = "StatusMode", c = "StatusMode"}}
)

local function theme_of(name: string | Theme): Theme
  if name is Theme then
    return merged(M.themes.default, name)
  end
  return M.themes[name or "default"] or M.themes.default
end

-- Components ---------------------------------------------------------------------------

local modes: {string: string} = {n = "NORMAL", c = "COMMAND", i = "INSERT", o = "PENDING", x = "VISUAL"}
local short: {string: string} = {
  NORMAL = "NOR",
  COMMAND = "CMD",
  INSERT = "INS",
  PENDING = "PND",
  VISUAL = "VIS",
  ["V-LINE"] = "VLN",
  ["V-BLOCK"] = "VBL",
  GRAB = "GRB",
  STEP = "STP",
}
local visual: {string: string} = {v = "VISUAL", V = "V-LINE", b = "V-BLOCK"}

--- The views whose `mode_name` failed once: the warning comes only the
--- first time, because each frame asks again.
local failed_names: {contracts.View: boolean} = setmetatable({}, {__mode = "k"})

--- The variant of insert mode that the view with the keys gives
--- (`View.mode_name`), and its short name, or nil for plain insert mode.
--- A view whose `mode_name` fails gives no variant, and a warning the
--- first time.
local function insert_variant(): string, string
  local view = paw.ui.focused and paw.ui.views:get(paw.ui.focused)
  if not (view and view.mode_name) then
    return nil
  end
  local ok, name, brief = pcall(view.mode_name, view)
  if ok then
    return name, brief
  end
  if not failed_names[view] then
    failed_names[view] = true
    api.log(tostring(name), "error")
    messages.notify("the mode name of the view " .. paw.ui.focused .. " failed: " .. messages.failure(name), "warn")
  end
end

--- The modes whose pill reads `REC` while paw records: the others last
--- for a few keys, and their pill says what the next key does.
local records_over: {string: boolean} = {n = true, i = true}

--- The name of `mode` (the mode of the seat with the keys when nil) as
--- the mode pill and the frontend state (`Modal.name`) show it, and its
--- short name for a screen under 80 columns. While paw records, normal
--- and insert mode are `REC`. In insert mode it is the name of the
--- variant that the view with the keys gives, else `INSERT`.
function M.mode_name(mode?: string): string, string
  mode = mode or paw.keymap.shown_mode()
  local name: string
  local brief: string
  if records_over[mode] and paw.ui.transport().recording then
    return "REC", "REC"
  elseif mode == "i" then
    name, brief = insert_variant()
  elseif mode == "x" then
    name = visual[paw.selection.shape() or ""]
  end
  name = name or modes[mode] or mode:upper()
  return name, brief or short[name] or name:sub(1, 3)
end

--- A grid in beats as a note value: 1 is `1/4`, 0.25 is `1/16`.
function M.grid_text(grid: number): string
  return timegrid.note_text(grid)
end

--- An offset after a grid line, in ticks, as beats in hundredths, as the
--- position shows them: `+.31`, `+2.50`.
function M.offset_text(ticks: integer): string
  local hundredths = math.floor(ticks * 100 / timegrid.TPQ + 0.5)
  local whole = hundredths // 100
  return string.format("+%s.%02d", whole > 0 and tostring(whole) or "", hundredths % 100)
end

local function spec(name: string, def: Component)
  def.name = name
  def.rank = def.rank or 3
  def.min = def.min or 0
  components:put(name, def)
end

spec(
  "mode",
  {
    rank = 0,
    pill = true,
    fn = function(ctx: Context): StatusText
      local mode = ctx.mode
      local name, brief = M.mode_name(mode)
      local style = ctx.theme.mode[name] or ctx.theme.mode[mode] or ctx.theme.mode.n
      if ctx.width < 80 then
        name = brief
      elseif paw.ui.focused then
        -- The view that has the keys, so that focus can be told at a glance.
        name = name .. ctx.g.dot .. paw.ui.focused
      end
      return {{" " .. name .. " ", style}}
    end,
  }
)

spec(
  "macro",
  {
    rank = 1,
    fn = function(): StatusText
      local recording = paw.keymap.recording()
      if recording then
        return {{"@" .. recording, "StatusMacro"}}
      end
    end,
  }
)

-- The state of the transport and the playhead's place
-- (`bar.beat.hundredths`), numbered as the ruler numbers it, or the beats
-- of a count-in. In a scope with time it is in the scope's bars while the
-- playhead is inside that time. Outside it, the place is the song's with
-- `@` before it, as a bar typed with `@` is the song's (`@1.1.00`).
spec("transport", {bind = "transport", rank = 2})

-- The time in minutes and seconds.
spec("clock", {bind = "clock", min = 90, rank = 8})

-- Tempo and time signature where the playhead is, in the window's time:
-- inside a subproject with its own tempo or meter, its own.
spec("tempo", {bind = "tempo", min = 70, rank = 5})

-- What is switched on, and only that.
spec(
  "flags",
  {
    rank = 4,
    fn = function(ctx: Context): StatusText
      local t, g = ctx.transport, ctx.g
      local on: {Piece} = {}
      if t.loop_enabled and t.loop_end > t.loop_start then
        -- The bars it touches, as the ruler numbers them (in a scope with time, its own).
        -- A loop that is off is not shown here: every project has a range, and the
        -- ruler keeps it in sight in dim colors.
        local from, to = paw.ruler.bars_of(t.loop_start, t.loop_end)
        on[#on + 1] = {"loop " .. from .. (g.ellipsis == "…" and "–" or "-") .. to, "StatusOn"}
      end
      if t.metronome then
        on[#on + 1] = {"click", "StatusOn"}
      end
      if #(t.clock_out or {}) > 0 then
        on[#on + 1] = {"clock out", "StatusOn"}
      end
      if t.punch_enabled and t.punch_end > t.punch_start then
        local from = paw.time.bar_of(t.punch_start)
        local to = math.max(from, paw.time.bar_of(t.punch_end - 1e-9))
        on[#on + 1] = {"punch " .. from .. (g.ellipsis == "…" and "–" or "-") .. to, "StatusRec"}
      end
      if (t.count_in or 0) > 0 then
        on[#on + 1] = {"count " .. t.count_in, "StatusOn"}
      end
      if t.recording and M.mode_name() ~= "REC" then
        on[#on + 1] = {"rec", "StatusRec"}
      end
      if t.write then
        on[#on + 1] = {"write", "StatusRec"}
      end
      if opt.ripple ~= "off" then
        on[#on + 1] = {opt.ripple == "all" and "ripple all" or "ripple", "StatusOn"}
      end
      -- What plays live is not the sound of a render.
      if opt.quality == "edit" then
        on[#on + 1] = {"edit q", "StatusOn"}
      end
      if #on == 0 then
        return nil
      end
      local out: {Piece} = {}
      for i, piece in ipairs(on) do
        if i > 1 then
          out[#out + 1] = {" ", "StatusLine"}
        end
        out[#out + 1] = piece
      end
      return out
    end,
  }
)

-- A render in the background: how far it has got, and how to stop it;
-- only the percentage on a narrow screen. An export of several files
-- says which file of how many: `exporting 3/12 Bass.wav 43%`.
spec(
  "render",
  {
    update = {every = 250},
    fn = function(ctx: Context): StatusText
      local job = paw.render.status()
      if not job then
        return nil
      end
      local width = ctx.width
      local pct = string.format("%d%%", math.floor(job.fraction * 100))
      if job.stage == "preparing" and job.needs then
        pct = string.format("getting ready %d/%d", job.needs.met, job.needs.total)
      end
      local file = tostring(job.path):match("([^/]+)$") or tostring(job.path)
      local verb = job.stage == "encoding" and "encoding" or "rendering"
      local batch = paw.render.batch
      local count = ""
      if batch and batch.file == job.path then
        verb = "exporting"
        file = batch.label or file
        count = batch.total > 1 and (batch.index .. "/" .. batch.total .. " ") or ""
      end
      local stop = count ~= "" and "<Esc> asks to stop" or "<Esc> cancels"
      local text = width >= 120 and (verb .. " " .. count .. file .. " " .. pct .. " · " .. stop)
        or width >= 80 and (verb:sub(1, 6) .. " " .. count .. pct .. " · <Esc>")
        or (verb:sub(1, 6) .. " " .. pct)
      return {{text, "StatusRec"}}
    end,
  }
)

spec(
  "pack",
  {
    update = {every = 250},
    fn = function(ctx: Context): StatusText
      local text = pack.status(ctx.width)
      return text and {{text, "StatusRec"}} or nil
    end,
  }
)

-- The plugins that load after an open or a restart: how many ended, of all.
spec(
  "loading",
  {
    fn = function(): StatusText
      local p = paw.loading and paw.loading.progress()
      if not p or p.left == 0 then
        return nil
      end
      return {{string.format("loading %d/%d", p.done, p.done + p.left), "StatusLine"}}
    end,
  }
)

spec(
  "rescan",
  {
    update = {every = 250},
    fn = function(ctx: Context): StatusText
      local job = api.plugins_rescan_status()
      if not job then
        return nil
      end
      local count = job.files .. "/" .. job.of_files
      return {{ctx.width >= 100 and ("reading plugin files " .. count) or ("plugins " .. count), "StatusRec"}}
    end,
  }
)

-- Work in the background, each what and how far: the data that paw
-- derives from the project (the chords of the song) when it takes more than
-- a second to make again after an edit, and the work of extensions
-- (`paw.status.work`), such as a measure of the mix.
spec(
  "work",
  {
    update = {every = 250},
    fn = function(): StatusText
      local out: StatusText = {}
      local entries = work:entries()
      local names: {string} = {}
      for name in pairs(entries) do
        names[#names + 1] = name
      end
      table.sort(names)
      for _, name in ipairs(names) do
        local p = entries[name]()
        if p then
          if #out > 0 then
            out[#out + 1] = {" ", "StatusLine"}
          end
          out[#out + 1] = {string.format("%s %d%%", p.label, math.floor(p.fraction * 100)), "StatusLine"}
        end
      end
      return #out > 0 and out or nil
    end,
  }
)

-- How many diagnostics of each kind, for the piano roll's clip or the project.
spec("diagnostics", {fn = function(): StatusText return paw.diagnostic and paw.diagnostic.status() end})

-- The quickfix list, while it has entries.
spec("qf", {fn = function(): StatusText return paw.qf and paw.qf.status() end})

-- What is under the pointer, or what it would do there, in what room is left.
spec(
  "pointer",
  {
    fn = function(ctx: Context): StatusText
      local pointer = paw.mouse.hint_text()
      local room = ctx.width - 70
      if not (pointer and room >= 12) then
        return nil
      end
      if api.str_width(pointer) > room then
        pointer = util.fit(pointer, room)
      end
      return {{pointer, "StatusHint"}}
    end,
  }
)

-- The grid of the view that has focus: the roll and the drums keep their own.
local record Steps
  step: function(): number
  label: function(): string
  offset: function(): integer
  rows: number
end
spec(
  "grid",
  {
    min = 100,
    rank = 9,
    fn = function(): StatusText
      local focused = paw.ui.views:get(paw.ui.focused)
      local cells = focused and focused.grid as Steps
      local text: string
      if not (cells and cells.step) or cells.rows then
        text = timegrid.label()
      else
        text = cells.label and cells.label() or M.grid_text(cells.step())
      end
      -- How far the cursor is after its line, in a view that says it.
      local offset = cells and cells.offset and cells.offset() or 0
      if offset ~= 0 then
        text = text .. " · " .. M.offset_text(offset)
      end
      return {{"grid " .. text, "StatusDim"}}
    end,
  }
)

--- Where a selection of the arrange view lies in time, as the ruler numbers
--- it: `bars 3–10` (`bar 3` for one) when both ends are on bar lines, else
--- `3.2.00–4.1.00`, with `dash` between the ends, as the loop's.
local function selected_time(from: number, to: number, dash: string): string
  local time = paw.time
  local function on_bar(beat: number): boolean
    return math.abs(time.bar_floor(beat) - beat) < 1e-6
  end
  if on_bar(from) and on_bar(to) then
    local first, last = time.bar_of(from), time.bar_of(to) - 1
    return first == last and "bar " .. first or "bars " .. first .. dash .. last
  end
  return time.format(from) .. dash .. time.format(to)
end

-- How much a visual selection of the arrange view holds, the same in each
-- mode: `bars 3–10 · 3 parts`; `V` selects whole parts, so only those.
-- When the line is too long, only the mode stays longer (rank 1).
spec(
  "selection",
  {
    rank = 1,
    fn = function(ctx: Context): StatusText
      local set = ctx.mode == "x" and paw.ui.focused == "arrange" and paw.selection.get()
      if not set then
        return nil
      end
      local selection = paw.selection.span(set)
      local parts = math.floor(selection.r1 - selection.r0 + 1)
      local text = parts .. (parts == 1 and " part" or " parts")
      if selection.kind ~= "line" then
        local dash = ctx.g.ellipsis == "…" and "–" or "-"
        text = selected_time(selection.c0, selection.c1, dash) .. " " .. ctx.g.dot .. " " .. text
      end
      if set.family == "objects" or #set.members > 1 then
        text = paw.selection.chip(set) .. " " .. ctx.g.dot .. " " .. text
      end
      return {{text, "StatusLine"}}
    end,
  }
)

-- What the view with the keys says of itself (`status(ctx)`): a buffer
-- type's or a text buffer kind's own part of the line.
spec(
  "view",
  {
    min = 90,
    rank = 5,
    fn = function(ctx: Context): StatusText
      local view = paw.ui.views:get(paw.ui.focused)
      if view and view.status then
        return view:status(ctx)
      end
    end,
  }
)

-- Keys typed so far, or the register chosen: the kernel shows the keys
-- that wait in it, in each frame, also after a move that runs no Lua.
-- This row is the one place that shows them, so they stay as long as the
-- mode (rank 1).
spec("keys", {bind = "keys", rank = 1})

-- The scope shown, as its path without the song (`Bridge › Strings`); in
-- a scope with time, the cursor's place in its bars and in the song's
-- (`3.2 @19.2`); and what the rest of the song does. On a time fold
-- (paw/folds.tl), its name and its bars (`Bridge ▸ 8`), in a scope or not.
spec(
  "scope",
  {
    rank = 2,
    fn = function(ctx: Context): StatusText
      local scope = paw.scope and paw.scope.current()
      -- The cursor on a time fold: its name and its bars.
      local fold = paw.folds and paw.folds.time_at(paw.cursor.beat)
      if not scope then
        return fold and {{fold.label, "StatusOn"}} or nil
      end
      local out: {Piece} = {{paw.scope.where(scope), "StatusOn"}}
      if fold then
        out[#out + 1] = {" " .. fold.label, "StatusOn"}
      end
      if paw.scope.span(scope) then
        out[#out + 1] = {" " .. paw.scope.place(paw.cursor.beat), "StatusDim"}
      end
      -- A subproject with a tempo of its own says so: the song's tempo
      -- does not change it.
      local own = paw.time.own()
      if own and own.own_tempo then
        out[#out + 1] = {" own tempo", "StatusDim"}
      end
      local rest = opt.scope_rest
      if rest ~= "play" and ctx.width >= 100 then
        out[#out + 1] = {" rest " .. rest, "StatusDim"}
      end
      return out
    end,
  }
)

-- The project, with an amber dot when it has unsaved changes. Its name is
-- cut before anything is dropped. Its key reads the two fields alone: the
-- whole project (`ctx.project`) looks at every clip for its length, and
-- the key is asked for on each frame while the song plays.
local project_field = api.project_get as function(key: string): string | boolean
spec(
  "project",
  {
    rank = 1,
    shrink = true,
    key = function(_: Context): string
      return tostring(project_field("name")) .. (project_field("modified") and "*" or "")
    end,
    fn = function(ctx: Context): StatusText
      local p = ctx.project
      local out: {Piece} = {{p.name, "StatusName"}}
      if p.modified then
        table.insert(out, 1, {ctx.g.modified .. " ", "StatusModified"})
      end
      return out
    end,
  }
)

-- The engine: backend, rate and block size.
spec("engine", {bind = "engine", min = 120, rank = 7})

-- How busy the engine is, and dropouts since it started.
spec("cpu", {bind = "cpu", min = 90, rank = 6})

-- The part the cursor is on and the clip under it: the kernel names them
-- in each frame, also after a move that runs no Lua.
spec("cursor", {bind = "cursor", min = 100, rank = 6})

-- A take being recorded: its number.
spec("take", {bind = "take", rank = 2})

-- The text buffer with the keys, with its name.
spec(
  "buffer",
  {
    rank = 4,
    fn = function(ctx: Context): StatusText
      if paw.ui.focused ~= "textbuf" then
        return nil
      end
      local buf = paw.textbuf.buf()
      if not buf then
        return nil
      end
      -- A long address keeps its end, where the name is.
      local name = buf.name
      if api.str_width(name) > 40 then
        name = ctx.g.ellipsis .. name:sub(-39)
      end
      return {{name, "StatusName"}}
    end,
  }
)

-- MIDI coming in: lit for a moment after each message.
local MIDI_LIT_MS = 300
local last_midi: number
local midi_port: string
--- The one timer that puts the light out when no message came for
--- `MIDI_LIT_MS`: a burst of messages starts one timer, not one each.
local midi_timer: integer
local function midi_dark()
  local left = last_midi + MIDI_LIT_MS - api.now()
  midi_timer = left > 0 and paw.defer(midi_dark, left) or nil
  if not midi_timer then
    api.ui_redraw()
  end
end
events.on(
  kernel.midi_in,
  function(event: types.MidiEvent)
    local lit_before = midi_timer ~= nil and event.port == midi_port
    last_midi, midi_port = api.now(), event.port
    if not lit_before then
      api.ui_redraw()
    end
    midi_timer = midi_timer or paw.defer(midi_dark, MIDI_LIT_MS)
  end
)
spec(
  "midi",
  {
    min = 90,
    rank = 7,
    fn = function(ctx: Context): StatusText
      if last_midi and api.now() - last_midi < MIDI_LIT_MS then
        return {{"midi " .. ctx.g.dot, "StatusOn"}, {midi_port and (" " .. midi_port) or "", "StatusDim"}}
      end
    end,
  }
)

-- Building ----------------------------------------------------------------------------------

--- A function that reads one of the values a context reads when asked.
local type Read = function(): Value

-- What a context reads when a component asks for it.
local lazy: {string: Read} = {
  -- The frame's transport, read once for the status line and the views.
  transport = function(): Value return paw.ui.transport() as Value end,
  project = api.project_get as Read,
  engine = api.engine_get as Read,
}
local lazy_meta: metatable<{string: Value}> = {
  __index = function(t: {string: Value}, k: string): Value
    local read = lazy[k]
    if not read then
      return nil
    end
    local v = read()
    rawset(t, k, v)
    return v
  end,
}

--- What a component is called with: the screen's width, the mode, the view
--- that has the keys, and (read when asked for) the transport, the project
--- and the engine.
-- The context of each bar, emptied and filled again for each line: a
-- frame makes no new one. A context in use (a component that asks for a
-- line of the same bar) is left as it is, and that line gets a new one.
local contexts: {string: {string: Value}} = {}
local in_use: {string: boolean} = {}

local function context(width: integer, which: string, extra: Extra): Context
  local fields = contexts[which]
  if fields and not in_use[which] then
    for k in pairs(fields) do
      fields[k] = nil
    end
  else
    fields = setmetatable({}, lazy_meta)
    if not in_use[which] then
      contexts[which] = fields
    end
  end
  local ctx = fields as Context
  ctx.width, ctx.which, ctx.mode, ctx.view = width, which, paw.keymap.shown_mode(), paw.ui.focused
  ctx.g, ctx.active = paw.draw.g, not paw.ui.float
  if extra then
    for k, v in pairs(extra as {string: Value}) do
      fields[k] = v
    end
  end
  return ctx
end

--- What a component gave last, by the key it gave (`key(ctx)`), and its
--- text while the song plays, for `update = "stopped"`.
local record Kept
  mark: string
  pieces: StatusText
end
local cached: {Component: Kept} = setmetatable({}, {__mode = "k"})
local kept_still: {Component: StatusText} = setmetatable({}, {__mode = "k"})

-- The entry of a component given by its name or its function alone.
local plain: Entry = {}

-- The text of `piece` as the entry `def` shows it.
local function text_of(def: Entry, piece: Piece): string
  if def.fmt then
    return tostring(def.fmt(piece[1]))
  end
  return tostring(piece[1])
end

--- The characters of the bound values and of a cut text, for the kernel.
local function glyphs(): types.StatusGlyphs
  local g = paw.draw.g
  return {rec = g.rec, play = g.play, stop = g.stop, eighths = g.eighths, ellipsis = g.ellipsis}
end

--- The time of the window with the keys, as the bound values count it.
local function window_time(): types.StatusTime
  local time = paw.time
  local shown = paw.ui.views:get(paw.ui.focused)
  local out: types.StatusTime = {origin = time.origin(), bar_offset = 0, cursor = shown and shown.timed or false}
  local scope = paw.scope
  if not scope then
    return out
  end
  local from, to = scope.span()
  if from then
    out.span = {from, to}
    out.bar_offset = scope.bar_offset()
  end
  local own = time.own()
  out.own = own and own.clip or nil
  return out
end

--- The value `bind` as the kernel reads it: the engine with what it is now.
local function bound(bind: contracts.StatusBind): types.Bound
  if bind == "engine" then
    local e = api.engine_get()
    return {value = "engine", backend = e.backend, rate = e.sample_rate, buffer = e.buffer_size or 0}
  end
  return {value = bind} as types.Bound
end

--- The component of an entry, or an error.
local function component_of(entry: SectionEntry): Component, Entry, string
  local def: Entry = entry is Entry and entry or plain
  local what = def[1] or def.fn
  if def == plain then
    what = entry as string | ComponentFn
  end
  if what is string then
    local component = components:get(what)
    if not component then
      return nil, def, "no status line component `" .. what .. "`"
    end
    return component, def
  elseif what is ComponentFn then
    return {fn = what, rank = 3, min = 0}, def
  end
  return nil, def, "a status line component is a name, a function or a table"
end

--- The pieces that the function of a component gives now, or an error.
local function call(component: Component, ctx: Context): StatusText, string
  local key = component.key and component.key(ctx)
  local keep = key ~= nil and cached[component]
  -- The glyphs are part of what a component gives (`ctx.g`): plain ASCII
  -- while `paw.opt.ascii` is on.
  local mark = key ~= nil
    and table.concat(
      {tostring(key), tostring(ctx.width), ctx.which, tostring(ctx.mode), tostring(ctx.view), tostring(opt.ascii)}, "|"
    )
  if keep and keep.mark == mark then
    M.stats.cached = M.stats.cached + 1
    return keep.pieces
  end
  if component.update == "stopped" and kept_still[component] ~= nil and api.transport_playhead() then
    M.stats.cached = M.stats.cached + 1
    return kept_still[component]
  end
  M.stats.calls = M.stats.calls + 1
  local ok, out = pcall(component.fn, ctx)
  if not ok then
    return nil, tostring(out):match("^[^\n]*")
  end
  local pieces = out as StatusText
  if key ~= nil then
    cached[component] = {mark = mark, pieces = pieces}
  end
  if component.update == "stopped" then
    kept_still[component] = pieces or false as StatusText
  end
  return pieces
end

--- `pieces` as a list, as the entry `def` shows them, in `style` where a
--- piece has none: nil when there is nothing to show.
local function listed(pieces: StatusText, def: Entry, style: string): {Piece}
  if pieces == nil or (pieces as boolean) == false or pieces == "" then
    return nil
  end
  local list: {Piece}
  if pieces is string then
    list = {{pieces}}
  else
    list = pieces
  end
  if #list == 0 then
    return nil
  end
  local out: {Piece} = {}
  for _, piece in ipairs(list) do
    out[#out + 1] = {text_of(def, piece), piece[2] or style}
  end
  return out
end

--- The ids of the components that the kernel asks again at an interval
--- (`update = { every = ms }`), and what each is asked with.
local record Asked
  component: Component
  def: Entry
  style: string
end
local asked_ids: {Component: integer} = setmetatable({}, {__mode = "k"})
--- For each seat: the components that its row asks again, by id, and the
--- width of the row that it described last.
local record SeatAsked
  asked: {integer: Asked}
  width: integer
end
local by_seat: {integer: SeatAsked} = {}
local next_id = 0

local function seat_asked(): SeatAsked
  local seat = by_seat[seats.current]
  if not seat then
    seat = {asked = {}, width = 80}
    by_seat[seats.current] = seat
  end
  return seat
end

local function id_of(component: Component): integer
  local id = asked_ids[component]
  if not id then
    next_id = next_id + 1
    id = next_id
    asked_ids[component] = id
  end
  return id
end

--- The segment a component entry gives now, with its `min`, `rank` and the
--- rest of what it is: nil when it has nothing to show. A bound value gives
--- its value, and its pieces only with `format`.
local function evaluate(entry: SectionEntry, ctx: Context, base: string, format: boolean): Segment, string
  local component, def, err = component_of(entry)
  if not component then
    return nil, err
  end
  local min = def.min or component.min or 0
  if ctx.width < min then
    return nil
  end
  if def.cond and not def.cond(ctx) then
    return nil
  end
  local style = def.style or component.style or base
  local seg: Segment = {rank = def.rank or component.rank or 3, pill = component.pill, name = component.shrink}
  if component.bind then
    seg.bind = bound(component.bind)
    if format then
      for i, piece in ipairs(api.status_format(seg.bind, glyphs(), window_time())) do
        seg[i] = piece
      end
      if #seg == 0 then
        return nil
      end
    end
    return seg
  end
  local pieces, failed = call(component, ctx)
  if failed then
    return nil, failed
  end
  local list = listed(pieces, def, style)
  local update = component.update
  if update is contracts.StatusEvery then
    seg.every, seg.id = update.every, id_of(component)
    seat_asked().asked[seg.id] = {component = component, def = def, style = style}
  elseif not list then
    return nil
  end
  for i, piece in ipairs(list or {}) do
    seg[i] = piece
  end
  return seg
end

local function sections_for(which: string, view: string, active: boolean): Sections
  local c = M.config()
  local bar: Bar
  if which == "status" then
    bar = c as Bar
  else
    bar = (c as {string: Bar})[which] or {}
  end
  local sections = bar.sections or {}
  if which == "status" and not active and c.inactive_sections then
    sections = util.merge(sections, c.inactive_sections)
  end
  local per = bar.views and bar.views[view]
  if per and per.sections then
    sections = util.merge(sections, per.sections)
  end
  return sections
end

--- The segments of a line, with the pieces of the bound values when
--- `format` is set.
local function segments(width: integer, which: string, extra: Extra, format: boolean): Segments
  local c = M.config()
  local theme = theme_of(c.theme)
  local ctx = context(width, which, extra)
  ctx.theme = theme
  local sections = sections_for(which, ctx.view, ctx.active)
  local out: Segments = {left = {}, right = {}, errors = {}}
  local styles = theme as {string: string}
  local was_in_use = in_use[which]
  in_use[which] = true
  for side, letters in pairs(SIDES) do
    local into = side == "left" and out.left or out.right
    for _, letter in ipairs(letters) do
      for _, entry in ipairs(sections[letter] or NONE) do
        local seg, err = evaluate(entry, ctx, styles[letter] or "StatusLine", format)
        if seg then
          seg.section = letter
          into[#into + 1] = seg
        elseif err then
          out.errors[#out.errors + 1] = err
        end
      end
    end
  end
  in_use[which] = was_in_use
  return out
end

--- The segments for a screen `width` wide, as `{ left = {...}, right = {...} }`.
--- Each is a list of `{ text, style }` pieces with a `rank` (lower ranks go
--- last) and the `section` that it came from. `pill` is for a colored label.
--- `name` is for the segment that paw cuts before it removes segments.
--- `bind` is the value of a segment that the kernel formats.
---   which: "status" (default), "winbar", "inactive_winbar" or "tabline"
function M.segments(width: integer, which?: string, extra?: Extra): Segments
  return segments(width, which or "status", extra, true)
end

-- Drawing ----------------------------------------------------------------------------------

--- The separators between segments, as the kernel takes them.
local function separators(theme: Theme): types.Separators
  local c = M.config()
  local sep = paw.draw.g.sep
  local section, component = c.separators.section, c.separators.component
  return {
    section = section == nil and sep or section, component = component == nil and sep or component, style = theme.sep
  }
end

--- A side of a line as the kernel takes it.
local function side_in(segs: {Segment}): {types.SegmentIn}
  local out: {types.SegmentIn} = {}
  for i, seg in ipairs(segs) do
    local pieces: {{string, string}} = {}
    if not seg.bind then
      for j, piece in ipairs(seg) do
        pieces[j] = {piece[1], piece[2]}
      end
    end
    out[i] = {
      rank = seg.rank,
      pill = seg.pill or false,
      name = seg.name or false,
      section = seg.section,
      pieces = pieces,
      bind = seg.bind,
      every = seg.every,
      id = seg.id,
    }
  end
  return out
end

--- The line of `which` as the kernel takes it, and the errors of the
--- components that failed.
local function row_of(width: integer, which: string, extra: Extra): types.StatusRowIn, {string}
  local theme = theme_of(M.config().theme)
  local s = segments(width, which, extra, false)
  return {
    left = side_in(s.left),
    right = side_in(s.right),
    separators = separators(theme),
    glyphs = glyphs(),
    time = window_time(),
  }, s.errors
end

--- The line for `width` columns, fitted: `{ left, right }` as `segments`
--- gives them. `text` is for each side, as `{ text, style }` pieces with the
--- separators between them, ready to draw or to send to a window. The
--- kernel fits it: the name is cut to a few characters first, then the
--- least needed segments go.
function M.line(width: integer, which?: string, extra?: Extra): Line
  local row, errors = row_of(width, which or "status", extra)
  local line = api.status_line(row, width)
  return {left = line.left, right = line.right, errors = errors}
end

--- A text of what the line of `which` ("status" if not given) shows that
--- moves between whole frames: the mode and the keys that wait. The
--- functions of the components run only at a whole frame, so a frame of
--- what moves describes the line again only when this text changes
--- (paw/ui.tl).
function M.stamp(width: integer, which?: string): string
  return table.concat({which or "status", tostring(width), paw.keymap.shown_mode() as string, paw.keymap.held()}, "\0")
end

--- Describe the status line for a screen `width` wide to the kernel,
--- which draws it on the terminal's screen and draws its bound values
--- again on each frame of what moves.
function M.describe(width: integer)
  seat_asked().width = width
  api.keys_held(paw.keymap.held())
  local row = row_of(width, "status", nil)
  api.status_set(row)
end

--- The kernel asks the components with `update = { every = ms }` again:
--- `ids` are their numbers (`paw._kernel.status`).
function M.answer(ids: {integer})
  local seat = seat_asked()
  local ctx = context(seat.width, "status", nil)
  ctx.theme = theme_of(M.config().theme)
  for _, id in ipairs(ids) do
    local a = seat.asked[id]
    if a then
      local pieces = call(a.component, ctx)
      local list = listed(pieces, a.def, a.style) or {}
      local given: {{string, string}} = {}
      for i, piece in ipairs(list) do
        given[i] = {piece[1], piece[2]}
      end
      api.status_answer(id, given)
    end
  end
end

local function pieces_width(list: {Piece}): integer
  local n = 0
  for _, piece in ipairs(list) do
    n = n + api.str_width(piece[1])
  end
  return n
end

--- Draw the status line along the first row of `buf`.
function M.draw(buf: contracts.Buf, which?: string, y?: integer, extra?: Extra): Line
  y = y or 0
  local w = buf.width
  buf:fill(0, y, w, 1, " ", "StatusLine")
  local line = M.line(w, which, extra)
  local x = 0
  for _, piece in ipairs(line.left) do
    x = x + buf:text(x, y, piece[1], piece[2])
  end
  x = math.max(x + 1, w - pieces_width(line.right) - 1)
  for _, piece in ipairs(line.right) do
    x = x + buf:text(x, y, piece[1], piece[2])
  end
  return line
end

-- Other bars ---------------------------------------------------------------------------------

--- What the window with the keys (or another) adds to its title bar: the
--- text of the `winbar` (or `inactive_winbar`), or nil when there is none.
function M.winbar(view: string, focused: boolean): string
  local c = M.config()
  local which = focused and "winbar" or "inactive_winbar"
  if not (c as {string: Bar})[which] then
    return nil
  end
  local s = M.segments(1000, which, {view = view, focused = focused})
  local text: {string} = {}
  for _, side in ipairs({s.left, s.right}) do
    for i, seg in ipairs(side) do
      if #text > 0 or i > 1 then
        text[#text + 1] = " " .. (c.separators.component or paw.draw.g.sep) .. " "
      end
      for _, piece in ipairs(seg) do
        text[#text + 1] = piece[1]
      end
    end
  end
  return #text > 0 and table.concat(text) or nil
end

--- The sections of the tab line as the kernel takes them for `width`
--- columns (`paw.api.tabrow_set`), or nil when the tab line has none.
--- Only the right side shows, at the right end of the tab line.
function M.tabline_row(width: integer): types.StatusRowIn
  local c = M.config()
  if not c.tabline then
    return nil
  end
  return (row_of(width, "tabline", nil))
end

--- True if the tab line shows with one tab.
function M.tabline_always(): boolean
  local c = M.config()
  return c.tabline ~= nil and c.tabline.always == true
end

--- True if `setup` changed the line from the line that comes with paw.
function M.customized(): boolean
  return M.set_up == true
end

--- What the window is told: the line as pieces, for the width it has.
function M.frontend(width?: integer): Line
  local line = M.line(width or 120)
  return {left = line.left, right = line.right}
end

config = fresh()
return M
