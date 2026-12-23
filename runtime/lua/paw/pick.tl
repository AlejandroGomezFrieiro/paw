-- `paw.pick`: choose one of many things by typing a few letters of it.
--
--   paw.pick({
--     title = "Parts",
--     items = { { text = "Bass", id = 3 }, "Drums" },   -- or a function returning the list
--     format = function(item) return item.text end,    -- optional: the line shown and matched
--     on_choose = function(item) end,                  -- Enter
--     on_cancel = function() end,                      -- optional: Escape
--     on_no_match = function(query) end,               -- optional: Enter, no match
--   })
--
-- Optional fields beyond those: `query` (typed in already), `prompt`,
-- `preview(item)` returning lines (strings or `{ text, style }`) for a pane
-- beside the list, `actions` mapping other keys to `function(item, query)`
-- (or `{ fn = ..., desc = ..., keep = true }` to leave the picker open,
-- with `refresh = true` to make the line of the item again after `fn`),
-- `multi = true` to mark several with Tab and get them in
-- `on_choose_multi(items)`, `width` and `height`, `top = true` to sit at the
-- top of the screen (leaving what is below in view), `choose` (what Enter does,
-- for the key line), `empty` (what to say
-- when there is nothing to choose from), `more(ms)` (a picker with many items
-- reads them in slices, the job `pick` of `paw.slices`: it reads for at most
-- `ms` milliseconds, and returns the next items, whether it is done, and a
-- note for the query line, such as `reading…`), and `primary(item)`: the part of
-- the line that counts first, so that lines matching there rank above
-- lines matching only elsewhere. `search(item)` is the whole text that
-- a query matches, where the line shows only a part of it.
--
-- `boost(item)` returns a number added to the score of an item that
-- matches (up to 120): what is used often, or belongs to the focused view.
--
-- Every picker marks lines with Tab (unless `multi = false`), steps its
-- mode with Ctrl-r (`mode` starts it "exact" or "regex"), recalls what was
-- typed with Ctrl-Up, and has the keys of `paw.pick.keys`: what they do
-- with an item comes from `location(item)` (its address), `open(item,
-- how)`, `delete(items)` and `insert(item)`. `preview(item, width,
-- height)` is given the pane's size.
--
-- `audition(item)` lets the item under the selection be heard: once the
-- selection has rested on an item for `paw.opt.audition_delay` ms, the one
-- before is stopped (its trial taken back, see `paw.audition`) and the hook
-- plays this one. It returns a label for the preview pane ("Warm Pad ·
-- loop bar 5"), or a table `{ label, loading, keep }`: `loading()` says
-- whether it is still being made ready, and `keep(item)`, when given, is
-- run in place of `on_choose` when the item heard is chosen, its trial
-- kept as the undo step. Escape takes everything back; `<C-Space>` turns
-- hearing on and off, remembered for each source (`audition_key`, else
-- the source's name or the title), on unless `audition_default = false`.
-- `audition_delay(item, ms)` may return a longer rest for an item that is
-- slow to make ready.
--
-- `paw.pick("parts")` opens a source by name. `paw.pick.sources` holds them
-- (a paw.registry): `paw.pick.sources:put(name, source)` adds a table of the
-- same fields with a `desc`, or a function returning one.
-- The picker of pickers (`paw.pick("pickers")`) lists every source.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua. A picker's
-- items are of its own type (`contracts.PickSource<T>`); this module keeps
-- them as `Item` and gives them back to the picker's own functions.
local api = require("paw.api")
local messages = require("paw.messages")
local util = require("paw.util")
local options = require("paw.options")
local seats = require("paw.seats")
local slices = require("paw.slices")
local theme = require("paw.theme")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type UiModule = require("paw.ui")
local type QfModule = require("paw.qf")
local sources = require("paw.pick.sources")
local registry = require("paw.registry")
local type SourcesModule = require("paw.pick.sources")
local type BufModule = require("paw.buf")

--- An item of a picker that is a table, as this module reads one that the
--- picker gives no `format`: its `text`, its `name`, or its first value.
local record Fields
  {string}
  text: string
  name: string
end

--- An item of a picker, as this module keeps it: a picker's items are of
--- its own type (`contracts.PickSource<T>`), and the picker alone reads
--- them. `paw.pick.open` takes the picker as one of these once.
local type Item = Fields | string | number | boolean

--- A picker as this module keeps it.
local type Source = contracts.PickSource<Item>

--- What a picker says of an item: its line, the part that counts first,
--- or the text a query matches.
local type ItemText = function(item: Item): string

--- What a picker says of an item of its own type.
local type TextOf<T> = function(item: T): string

--- The items of a picker that reads them when it opens.
local type ItemsFn = function(): {Item}

--- A source of `paw.pick.sources` that makes its picker when it opens.
local type PickFn = function(extra: contracts.PickExtra): contracts.PickInfo

--- How a query is read: letters in order (`fuzzy`), each word as it is
--- written (`exact`), or a regular expression (`regex`).
local type Mode = types.PickMode

--- An item with its line: the text shown and matched, its place in the
--- list (from 1, as the kernel numbers the lines), the part that counts
--- first and the whole text that a query matches when the picker gives
--- them.
local record Entry
  item: Item
  text: string
  index: integer
  primary: string
  hay: string
end

--- An item that matches (`paw.pick.filter`), with its line and score.
local record Match<T>
  item: T
  text: string
  score: number
end

--- An open picker: its source and its entries. The kernel keeps what is
--- typed, the mode, the matches, the selection and the marks
--- (`paw.api.pick_state`). Lua keeps the note, the steps through what was
--- typed before, and what it hears.
local record Picker
  spec: Source
  source: string
  entries: {Entry}
  multi: boolean
  footer: string
  note: string
  history_at: integer
  history_query: string
  --- The query that the picker opened with.
  given_query: string
  --- What was typed when the last action ran. An action runs after the
  --- picker closes, and then the kernel has no picker to ask.
  query_at_action: string
  typed: string
  hear_timer: integer
  more_job: slices.Job
  more_new: boolean
  more_shown: number
  hear_ticker: integer
  hear_item: Item
  heard: Item
  hearing: contracts.Hearing<Item>
  hear_error: string
end

--- The last picker opened, as `resume` opens it again.
local record Resume
  spec: Source
  query: string
  source: string
  mode: Mode
  selected: integer
end

--- A key that every picker has (`paw.pick.keys`): what the key line says,
--- whether the picker can use it (`when`), whether it takes every line
--- that matches when none is marked (`all`), whether the picker stays open
--- (`keep`), and what it does with the entries chosen.
local record Key
  desc: string
  when: function(p: Picker): boolean
  all: boolean
  keep: boolean
  fn: function(p: Picker, entries: {Entry})
end

--- What plays, for `paw.pick.state()`: whether hearing is on, the item
--- heard, its label, an error, and whether it waits for the selection to rest.
local record HearState
  on: boolean
  item: Item
  label: string
  error: string
  waiting: boolean
end

--- The open picker, for tests and frontends (`paw.pick.state()`).
local record State
  query: string
  note: string
  matches: {string}
  selected: integer
  item: Item
  title: string
  audition: HearState
  mode: Mode
  marked: {Item}
  source: string
end

--- A line of the preview pane: its text and style, and the column a sound
--- file has got to, across its outline.
local record Line
  text: string
  style: string
  at: integer
end

--- What `paw.pick.file` takes.
local record FileOptions
  title: string
  extensions: {string}
  dir: string
  hidden: boolean
  directory: boolean
  on_choose: function(path: string)
  on_cancel: function()
end

--- A line of `paw.pick.file`: a file, a directory, or the directory shown (`here`).
local record FileItem
  name: string
  path: string
  dir: boolean
  here: boolean
end

--- What a seat keeps of the pickers: the open one, and the last one.
local record SeatState
  active: Picker
  last: Resume
end

--- The layout (paw/layout.tl): what this module calls of it.
local record Layout
  record SplitOptions
    vertical: boolean
    view: string
  end
  tab_new: function(name?: string, view?: string)
  current: function(): contracts.Window
  split: function(opts: SplitOptions): contracts.Window, string
end


local type InputOptions = UiModule.InputOptions

--- What paw keeps over the program's run (`paw.state`, which paw/init.tl
--- makes and the kernel keeps): the values this module keeps there, by name.
local type Kept = {string: util.Data}
local function kept_state(): Kept
  return paw.state as Kept
end


local record M
  type Fields = Fields
  type Item = Item
  type Source = Source
  type Mode = Mode
  type Entry = Entry
  type Match<T> = Match<T>
  type TextOf<T> = TextOf<T>
  type Picker = Picker
  type Resume = Resume
  type Key = Key
  type HearState = HearState
  type State = State
  type Line = Line
  type FileOptions = FileOptions
  type FileItem = FileItem
  --- The pickers by name, for `paw.pick(name)`: a picker, or a function
  --- that makes one. `paw.pick.sources:put(name, source)` adds one.
  sources: registry.Registry<contracts.PickEntry>
  --- The ways a query is read.
  MODES: {Mode}
  --- The keys every picker has, by key.
  keys: {string: Key}
  --- The project, audio and MIDI files under a directory, walking at
  --- most `limit` entries: what the files picker lists.
  walk: function(root: string, limit: integer): {SourcesModule.FileLine}
  open: function<T>(spec: string | contracts.PickSource<T>, extra?: contracts.PickExtra): Picker
  again: function(query: string): Picker
  metamethod __call: function<T>(self: M, spec: string | contracts.PickSource<T>, extra?: contracts.PickExtra): Picker
end
M.sources = registry.new("pickers", "picker sources")

local floor, max, min = math.floor, math.max, math.min

-- Matching ---------------------------------------------------------------------
--
-- The ways a query is read: "fuzzy" (letters in order, with fzf's `'`,
-- `^`, `$` and `!` before or after a word), "exact" (each word as it is
-- written, anywhere) and "regex" (the whole query, `paw.regex`).
M.MODES = { "fuzzy", "exact", "regex" }

--- Where a regular expression is in `text`: the first and the last byte,
--- or nil. A query of only spaces is everywhere.
local function regex_span(query: string, text: string): integer, integer
  if not query:match("%S") then return 0, 0 end
  local re = paw.regex.try(query)
  if not re then return nil end
  local a, b = re:find(text)
  if a and b < a then b = a end
  return a, b
end

--- How well `query` matches `text`: a score, higher is better, and the byte
--- positions of the matched characters in order. Nil when it does not match.
--- Words of the query separated by spaces must each match. `mode` is one
--- of `paw.pick.MODES`, "fuzzy" by default.
---   paw.pick.match("bs", "Bass Synth")   --> score, { 1, 6 }
function M.match(query: string, text: string, mode?: Mode): number, {integer}
  if mode ~= "regex" then return api.pick_match(query, text, mode) end
  local a, b = regex_span(query, text)
  if not a then return nil end
  local positions: {integer} = {}
  for k = a, b do
    if k > 0 then positions[#positions + 1] = k end
  end
  return #positions, positions
end

--- Fill the texts of an entry from its item: the line, the primary part
--- and the text a query matches. `entries_of` calls it for each item, and
--- an action with `refresh` calls it again.
local function describe(e: Entry, format?: ItemText, primary?: ItemText, search?: ItemText)
  local item = e.item
  local text: string | Item
  if format then
    text = format(item)
  elseif item is Fields then
    text = item.text or item.name or item[1]
  end
  e.text = tostring(text == nil and item or text):gsub("[\r\n\t]", " ")
  if primary then e.primary = tostring(primary(item) or "") end
  if search then e.hay = tostring(search(item) or e.text):gsub("[\r\n\t]", " ") end
end

local function entries_of(items: {Item}, format?: ItemText, primary?: ItemText, search?: ItemText, from?: integer): {Entry}
  local out: {Entry} = {}
  for i, item in ipairs(items) do
    out[i] = { item = item, index = (from or 0) + i }
    describe(out[i], format, primary, search)
  end
  return out
end

--- The line of an entry for the kernel, with the boost of its item: what
--- the picker adds to the score of a line that matches (what is used
--- often, or belongs to the focused view).
local function line_of(e: Entry, boost?: function(item: Item): number): types.PickLine
  return { text = e.text, primary = e.primary, search = e.hay, boost = boost and boost(e.item) or nil }
end

local function lines_of(entries: {Entry}, spec?: Source): {types.PickLine}
  local out: {types.PickLine} = {}
  local boost = spec and spec.boost
  for i, e in ipairs(entries) do out[i] = line_of(e, boost) end
  return out
end

--- The items that match `query`, best first, each as { item, text, score }.
--- `mode` is as `paw.pick.match` takes it.
---   paw.pick.filter("bass", { "Bass", "Bass Synth", "Drums" })
function M.filter<T>(query: string, items: {T}, format?: TextOf<T>, primary?: TextOf<T>, mode?: Mode): {Match<T>}
  local entries = entries_of(items as {Item}, format as ItemText, primary as ItemText)
  local out: {Match<T>} = {}
  if mode == "regex" then
    for _, e in ipairs(entries) do
      if regex_span(query, e.text) then out[#out + 1] = { item = e.item as T, text = e.text, score = 0 } end
    end
    return out
  end
  for i, found in ipairs(api.pick_filter(query, lines_of(entries), mode)) do
    local e = entries[found.line]
    out[i] = { item = e.item as T, text = e.text, score = found.score }
  end
  return out
end

-- The picker --------------------------------------------------------------------

local active: Picker      -- the open picker
local last_spec: Resume   -- for `resume`
seats.keep("pick",
  function(): SeatState return { active = active, last = last_spec } end,
  function(s: SeatState) active, last_spec = s.active, s.last end,
  function(): SeatState return {} end)

local view: contracts.View = { modal = true }

view.named = function(_: contracts.View): boolean
  return active ~= nil and api.pick_state().query ~= active.given_query
end

--- What the kernel keeps of the open picker.
local function state_of(): types.PickState
  return api.pick_state()
end

--- Lua filters the lines of a picker that ranks them itself, and a
--- regular expression. The kernel filters the others.
local function lua_filters(p: Picker, st: types.PickState): boolean
  return p.spec.rank ~= nil or st.mode == "regex"
end

--- Filter the lines in Lua for what is typed, when Lua filters, and give
--- the matches to the kernel. A picker may match and rank its items
--- itself: `rank(item, query, line)` returns a score, higher first, or nil
--- to leave the item out. With nothing typed the list keeps its own order.
local function refilter(p: Picker)
  local st = state_of()
  if not lua_filters(p, st) then return end
  local query = st.query
  local found: {types.PickMatch} = {}
  if p.spec.rank then
    for _, e in ipairs(p.entries) do
      local score = p.spec.rank(e.item, query, e.text)
      if score then found[#found + 1] = { line = e.index, score = score } end
    end
    return api.pick_matches_set(found, query ~= "")
  end
  for _, e in ipairs(p.entries) do
    if regex_span(query, e.hay or e.text) then
      local a, b = regex_span(query, e.text)
      found[#found + 1] = { line = e.index, span = a and a > 0 and { a, b } or nil }
    end
  end
  api.pick_matches_set(found, false)
end

local function current(p: Picker): Item, Entry
  local st = state_of()
  local e = st and st.current and p.entries[st.current]
  return e and e.item, e
end

local function move(by: integer)
  local st = state_of()
  if st.matched == 0 then return end
  api.pick_set({ selected = (st.selected - 1 + by) % st.matched + 1 })
end


--- The row of the first line of the list in the float.
local LIST_Y = 2

-- Hearing ------------------------------------------------------------------------

local function hear_key(p: Picker): string
  return "pick.audition." .. tostring(p.spec.audition_key or p.source or p.spec.title or "?")
end

local function hearing_on(p: Picker): boolean
  if not p.spec.audition then return false end
  local on = kept_state()[hear_key(p)]
  if on == nil then return p.spec.audition_default ~= false end
  return on as boolean
end

--- Forget what the picker plays, and stop its timer.
local function hush(p: Picker)
  if p.hear_timer then paw.cancel(p.hear_timer) end
  if p.hear_ticker then paw.cancel(p.hear_ticker) end
  p.hear_timer, p.hear_ticker, p.hear_item, p.heard, p.hearing, p.hear_error = nil, nil, nil, nil, nil, nil
end

local function hear(p: Picker, item: Item)
  p.hear_timer = nil
  if active ~= p then return end
  paw.audition.revert()
  p.heard, p.hearing, p.hear_error = nil, nil, nil
  if item == nil then
    paw.audition.stop()
    return
  end
  local asked = paw.audition.asked
  local ok, result = pcall(p.spec.audition, item) as (boolean, string | contracts.Hearing<Item>)
  if not ok then
    paw.audition.stop()
    p.hear_error = messages.reason(tostring(result))
  else
    -- An item with nothing to hear silences the one before.
    if paw.audition.asked == asked then paw.audition.quiet() end
    p.heard = item
    if result is contracts.Hearing<Item> then p.hearing = result else p.hearing = { label = result } end
  end
  -- While something plays or loads, the pane follows it.
  if not p.hear_ticker then
    p.hear_ticker = paw.every(100, function()
      if active == p and (paw.audition.state() or (p.hearing and p.hearing.loading)) then api.ui_redraw() end
    end)
  end
  api.ui_redraw()
end

--- After the selection moved: hear the item now under it once it rests there.
local function follow(p: Picker)
  if not hearing_on(p) then return end
  local item = current(p)
  if item == p.hear_item then return end
  p.hear_item = item
  if p.hear_timer then paw.cancel(p.hear_timer) end
  -- A file stops at once; a phrase plays on until the next sound is ready.
  api.preview_stop()
  -- A source may wait longer for what is slow to make ready (a plugin).
  local delay = tonumber(options.opt.audition_delay) or 150
  if p.spec.audition_delay and item ~= nil then delay = p.spec.audition_delay(item, delay) or delay end
  p.hear_timer = paw.defer(function() hear(p, item) end, math.max(0, delay))
end

local function toggle_hearing(p: Picker)
  if not p.spec.audition then return paw.notify("nothing to hear in this picker", "warn") end
  local on = not hearing_on(p)
  kept_state()[hear_key(p)] = on
  hush(p)
  if on then follow(p) else paw.audition.stop() end
  -- The pane says so at once: `♪ off` gives way to what plays, or to `…`.
end

--- Keep what is typed, the mode and the selection of the last picker,
--- as `resume` opens it again.
local function keep_for_resume(p: Picker, st: types.PickState)
  if st and last_spec and last_spec.spec == p.spec then
    last_spec.query, last_spec.mode, last_spec.selected = st.query, st.mode, st.selected
  end
end

local function close(p: Picker)
  if active == p then
    keep_for_resume(p, state_of())
    active = nil
    api.pick_close()
  end
  if p.more_job and slices.job("pick") == p.more_job then slices.stop("pick") end
  if p.spec.audition then
    hush(p)
    paw.audition.quiet()
  end
  if paw.ui.float and paw.ui.float.name == "pick" then paw.ui.close() end
end

--- The entries marked, in their order.
local function marked_entries(p: Picker, st: types.PickState): {Entry}
  local out: {Entry} = {}
  for i, line in ipairs(st.marked) do out[i] = p.entries[line] end
  return out
end

local function choose_item(p: Picker)
  local item = current(p)
  local query = state_of().query
  local marked = p.multi and marked_entries(p, state_of()) or {}
  local keep = p.hearing and p.hearing.keep
  local kept = keep and item ~= nil and p.heard == item and #marked == 0
  close(p)
  if p.spec.audition then
    -- What was heard is what is kept, as the step that choosing it makes.
    if kept and api.trial_active() then
      paw.audition.keep()
      return keep(item)
    end
    paw.audition.revert()
  end
  if #marked > 0 then
    local items: {Item} = {}
    for i, e in ipairs(marked) do items[i] = e.item end
    if p.spec.on_choose_multi then return p.spec.on_choose_multi(items) end
    for _, it in ipairs(items) do p.spec.on_choose(it) end
    return
  end
  if item == nil then
    if p.spec.on_no_match and query ~= "" then
      p.spec.on_no_match(query)
    elseif p.spec.on_cancel then
      p.spec.on_cancel()
    end
    return
  end
  if p.spec.on_choose then p.spec.on_choose(item) end
end

local function choose(p: Picker)
  choose_item(p)
  if p.spec.title then api.undo_describe(p.spec.title) end
end

local function cancel(p: Picker)
  close(p)
  paw.audition.revert()
  if p.spec.on_cancel then p.spec.on_cancel() end
end

local function action_of(p: Picker, key: string): contracts.PickAction<Item>
  local a = p.spec.actions and p.spec.actions[key]
  if a is contracts.PickAction<Item> then return a end
  if a then return { fn = a } end
  return nil
end

-- History -------------------------------------------------------------------------
--
-- What was typed in each picker before, newest first, kept until the
-- program ends: `Ctrl-Up` and `Ctrl-Down` step through it, as Telescope's.

local HISTORY = 50

local function source_key(p: Picker): string return tostring(p.source or p.spec.title or "?") end

local function history_of(p: Picker): {string}
  return (kept_state()["pick.history." .. source_key(p)] or {}) as {string}
end

--- Remember the query of a picker that was used, unless it is the last one.
local function remember(p: Picker)
  local query = state_of().query
  if not query:match("%S") then return end
  local list = { query }
  for _, q in ipairs(history_of(p)) do
    if q ~= query and #list < HISTORY then list[#list + 1] = q end
  end
  kept_state()["pick.history." .. source_key(p)] = list as util.Data
end

--- Type `query` in the picker, in place of what was typed.
local function retype(p: Picker, query: string)
  api.pick_set({ query = query })
  refilter(p)
end

local function step_history(p: Picker, by: integer)
  local list = history_of(p)
  if #list == 0 then return paw.notify("nothing typed in this picker before", "warn") end
  local typed = state_of().query
  if p.history_at and typed ~= p.history_query then p.history_at = nil end
  if not p.history_at then p.typed = typed end
  local at = max(0, min(#list, (p.history_at or 0) + by))
  p.history_at = at
  p.history_query = at == 0 and (p.typed or "") or list[at]
  retype(p, p.history_query)
end

-- Keys every picker has --------------------------------------------------------------
--
-- As Telescope's: `Ctrl-v`, `Ctrl-x` and `Ctrl-t` open what is chosen in a
-- window beside, below or in a tab, `Ctrl-q` sends the marked lines (or all
-- that match) to the quickfix list and `Ctrl-l` to the window's location
-- list, `Ctrl-y` types the line on the command line, `Alt-d` deletes.
-- What the item is comes from the picker: `location(item)` its address,
-- `open(item, how)` opening it some way of its own, `delete(items)` and
-- `insert(item)`. A picker's own `actions` come before these.

--- The entries marked, in their order, or the one under the selection
--- (with `all`, every one that matches).
local function chosen_entries(p: Picker, all: boolean): {Entry}
  local out = marked_entries(p, state_of())
  if #out == 0 then
    if all then
      for i, line in ipairs(api.pick_matches()) do out[i] = p.entries[line] end
    else
      local _, e = current(p)
      out[1] = e
    end
  end
  return out
end

local function location_of(p: Picker, item: Item): contracts.Location
  if not p.spec.location or item == nil then return nil end
  local ok, loc = pcall(p.spec.location, item) as (boolean, string | contracts.Location)
  if not ok or not loc then return nil end
  if loc is string then return { uri = loc } end
  return loc
end

-- The view that shows an address best, for a window of its own.
local function view_for(loc: contracts.Location): string
  local parsed = paw.address.parse(loc.uri)
  if not parsed then return "arrange" end
  if parsed.kind == "note" or parsed.kind == "control" then return "pianoroll" end
  if parsed.kind == "clip" then
    local ok, c = pcall(api.clip_get, parsed.clip) as (boolean, types.Clip)
    return ok and c.kind == "midi" and "pianoroll" or "arrange"
  end
  if parsed.kind == "device" or parsed.kind == "param" then return "devices" end
  return "arrange"
end

--- Show a location: in place (`how` nil), or in a new window to the side
--- ("vsplit"), below ("split") or in a new tab ("tab"). The view that shows
--- it best moves there. Returns true if there was a place to go.
function M.show(where: string | contracts.Location, how?: string): boolean
  local loc: contracts.Location = where is string and { uri = where } or where as contracts.Location
  if not how then return paw.qf.go({ location = loc }) end
  local name = view_for(loc)
  local L = paw.layout as Layout
  if how == "tab" then
    L.tab_new(nil, name)
  elseif not (L.current() and L.current().view == name) then
    local made, why = L.split({ vertical = how == "vsplit", view = name })
    if not made then paw.notify(why, "warn") end
  end
  paw.ui.focus(name)
  local locator = paw.ui.locators[name]
  if locator and locator.place(loc, true) then
    locator.go(loc)
    return true
  end
  return paw.qf.go({ location = loc })
end

local function open_with(how: string): function(p: Picker, entries: {Entry})
  return function(p: Picker, entries: {Entry})
    local e = entries[1]
    if not e then return end
    if #entries > 1 then paw.notify(string.format("opened the first of %d marked", #entries)) end
    if p.spec.open then return p.spec.open(e.item, how) end
    local loc = location_of(p, e.item)
    if not loc then return paw.notify("this line has nowhere to open", "warn") end
    M.show(loc, how)
  end
end

--- The lines as quickfix entries, with their addresses when the picker has them.
local function send_to_list(loc: boolean): function(p: Picker, entries: {Entry})
  return function(p: Picker, entries: {Entry})
    local list: {QfModule.Item} = {}
    for i, e in ipairs(entries) do list[i] = { location = location_of(p, e.item), text = e.text } end
    local query = p.query_at_action or ""
    paw.qf.set(list, { title = (p.spec.title or "pick") .. (query ~= "" and " · " .. query or ""), win = loc or nil, source = "pick" })
    paw.qf.open({ loc = loc })
    paw.notify(string.format("%d line%s in the %s", #list, #list == 1 and "" or "s", loc and "location list" or "quickfix list"))
  end
end

local function insert(p: Picker, entries: {Entry})
  local e = entries[1]
  if not e then return end
  if p.spec.insert then return p.spec.insert(e.item) end
  local text = e.text:gsub("^%s+", ""):gsub("%s+$", "")
  local opts: InputOptions = { prompt = ":", history = "cmdline", text = text }
  paw.ui.input(opts, function(line: string)
    if line:match("%S") then paw.commands.exec(line) end
  end)
end

local lua_keys_of: function(p: Picker): {string}

--- Give the kernel the lines of the picker, with what is typed and the
--- mode, and filter them.
local function send(p: Picker, query: string, mode: Mode)
  local spec = p.spec
  api.pick_open({
    prompt = spec.prompt or "> ", query = query, mode = mode, ranker = (spec.rank and "lua" or "kernel") as types.PickRanker, multi = p.multi,
    marks_column = spec.multi == true, follows = spec.audition ~= nil, empty = spec.empty, footer = p.footer,
    note = p.note, lua_keys = lua_keys_of(p), lines = lines_of(p.entries, spec),
  })
  if spec.rank or (mode == "regex" and query ~= "") then refilter(p) end
end

--- Read a picker's items again, keeping what is typed.
local function reload(p: Picker)
  local st = state_of()
  local given = p.spec.items
  local items: {Item}
  if given is {Item} then items = given elseif given then items = (given as ItemsFn)() end
  p.entries = entries_of(items or {}, p.spec.format, p.spec.primary, p.spec.search)
  send(p, st.query, st.mode)
  api.pick_set({ selected = st.selected })
end

local function delete(p: Picker, entries: {Entry})
  if #entries == 0 then return end
  local items: {Item} = {}
  for i, e in ipairs(entries) do items[i] = e.item end
  local ok, err = pcall(p.spec.delete, items) as (boolean, string)
  if not ok then paw.notify(messages.reason(err), "error") end
  reload(p)
end

local function can_open(p: Picker): boolean return p.spec.location ~= nil or p.spec.open ~= nil end

--- The keys every picker has, by key: `{ desc, when(p), all, keep, fn(p, entries) }`.
M.keys = {
  ["<C-v>"] = { desc = "split right", when = can_open, fn = open_with("vsplit") },
  ["<C-x>"] = { desc = "split below", when = can_open, fn = open_with("split") },
  ["<C-t>"] = { desc = "tab", when = can_open, fn = open_with("tab") },
  ["<C-q>"] = { desc = "quickfix", all = true, fn = send_to_list(false) },
  ["<C-l>"] = { desc = "location list", all = true, fn = send_to_list(true) },
  ["<C-y>"] = { desc = "insert", fn = insert },
  ["<A-d>"] = { desc = "delete", when = function(p: Picker): boolean return p.spec.delete ~= nil end, keep = true, fn = delete },
}

local function generic_of(p: Picker, key: string): Key
  local g = M.keys[key]
  if g and (not g.when or g.when(p)) then return g end
  return nil
end

lua_keys_of = function(p: Picker): {string}
  local keys: {string} = {}
  for key in pairs(p.spec.actions or {}) do keys[#keys + 1] = key end
  for key in pairs(M.keys) do
    if generic_of(p, key) then keys[#keys + 1] = key end
  end
  return keys
end

local function cycle_mode(p: Picker)
  local mode = state_of().mode
  local at = 1
  for i, m in ipairs(M.MODES) do
    if m == mode then at = i end
  end
  mode = M.MODES[at % #M.MODES + 1]
  kept_state()["pick.mode." .. source_key(p)] = mode as string
  api.pick_set({ mode = mode })
  refilter(p)
end

--- An action of the picker, or a key that every picker has, on the item
--- under the selection or the entries chosen.
local function act(p: Picker, action: contracts.PickAction<Item>, g: Key)
  local item, entry = current(p)
  local entries = g and chosen_entries(p, g.all)
  local query = state_of().query
  p.query_at_action = query
  remember(p)
  if not (action and action.keep or g and g.keep) then
    close(p)
    paw.audition.revert()
  end
  if action then action.fn(item, query) else g.fn(p, entries) end
  if action and action.refresh and entry and active == p then
    describe(entry, p.spec.format, p.spec.primary, p.spec.search)
    api.pick_line_set(entry.index, line_of(entry, p.spec.boost))
  end
  if active == p then follow(p) end
end

view.takes_alt = function(_: contracts.View, key: string): boolean
  return active ~= nil and (key == "<A-BS>" or action_of(active, key) ~= nil or generic_of(active, key) ~= nil)
end

--- A key of the picker in Lua: the picker's own actions, Enter, Escape,
--- the mode, hearing and the steps through what was typed. The kernel
--- takes the other keys of the picker, also when Lua has the key (a
--- listener of `key.pre`).
function view:on_key(key: string): boolean
  local p = active
  if not p then
    paw.ui.close()
    return true
  end
  local action = action_of(p, key)
  local g = not action and generic_of(p, key) or nil
  if action or g then
    act(p, action, g)
    return true
  end
  local stepping = key == "<C-Up>" or key == "<C-Down>"
  if not stepping then p.history_at = nil end
  if key == "<CR>" then
    remember(p)
    choose(p)
    return true
  elseif key == "<Esc>" or key == "<C-c>" then
    cancel(p)
    return true
  elseif key == "<C-Space>" then
    toggle_hearing(p)
  elseif key == "<C-r>" then
    -- A picker that ranks its items itself reads what is typed its own way.
    if p.spec.rank then paw.notify("this picker reads what is typed its own way", "warn") else cycle_mode(p) end
  elseif stepping then
    step_history(p, key == "<C-Up>" and 1 or -1)
  elseif api.pick_key(key) == "query" then
    refilter(p)
  end
  follow(p)
  return true
end

--- The kernel read a key that moved the selection of a picker that hears
--- the item under it (`paw._kernel.pick_moved`).
function M.moved()
  if active then follow(active) end
end

function view:on_mouse(event: contracts.MouseEvent): boolean
  local p = active
  if not p then return false end
  if event.kind == "scroll_down" then
    move(3)
  elseif event.kind == "scroll_up" then
    move(-3)
  elseif event.kind == "down" and event.y >= LIST_Y then
    -- A row of the list: a window gives a place within the cell.
    local st = state_of()
    local at = st.top + floor(event.y) - LIST_Y
    if at >= 1 and at <= st.matched then
      if at == st.selected then
        choose(p)
        return true
      end
      api.pick_set({ selected = at })
    end
  end
  follow(p)
  return true
end

local function clock(seconds: number): string
  seconds = seconds or 0
  return string.format("%d:%04.1f", math.floor(seconds / 60), seconds % 60)
end

local marks_of_state: {string: string} = { loading = "… reading ", failed = "✗ ", ended = "■ " }

--- The top of the preview pane in a picker that can be heard: what plays,
--- and a sound file's outline with the place it has got to.
local function hearing_lines(p: Picker, width: integer): {Line}
  if not hearing_on(p) then return { { text = "♪ off · <C-Space> hears", style = "Dim" }, { text = "" } } end
  local lines: {Line} = {}
  local now = paw.audition.state()
  local h = p.hearing
  if p.hear_error then
    lines[1] = { text = "✗ " .. p.hear_error, style = "Warn" }
  elseif p.hear_timer or p.heard == nil or p.heard ~= current(p) then
    lines[1] = { text = "…", style = "Dim" }
  elseif h.loading and h.loading() then
    lines[1] = { text = "… loading " .. tostring(h.label or ""), style = "Dim" }
  elseif now and now.kind == "file" then
    local mark = marks_of_state[now.state] or "♪ "
    local name = h.label or now.file:match("[^/]*$")
    lines[1] = { text = mark .. name .. (now.error and " · " .. now.error or ""), style = now.state == "failed" and "Warn" or "PickPlaying" }
    if now.outline then
      for _, row in ipairs(paw.audition.outline_lines(now.outline, width, 3, now.position, now.length)) do
        lines[#lines + 1] = { text = row.text, style = "PickWave", at = row.at }
      end
      lines[#lines + 1] = { text = clock(now.position) .. " / " .. clock(now.length), style = "Dim" }
    end
  elseif now and now.kind == "phrase" then
    local label = h.label or now.label
    lines[1] = { text = (now.silent and "■ " or "♪ ") .. tostring(label) .. (now.silent and " · " .. now.silent or ""), style = "PickPlaying" }
  elseif h.label then
    lines[1] = { text = "♪ " .. tostring(h.label), style = "PickPlaying" }
  else
    lines[1] = { text = "■ nothing to hear here", style = "Dim" }
  end
  lines[#lines + 1] = { text = "" }
  return lines
end

local function preview_lines(p: Picker, item: Item, width: integer, height: integer): {Line}
  if item == nil or not p.spec.preview then return {} end
  local ok, lines = pcall(p.spec.preview, item, width, height) as (boolean, string | {string | contracts.PageLine})
  if not ok then return { { text = tostring(lines), style = "Error" } } end
  local list: {string | contracts.PageLine}
  if lines is string then list = { lines } else list = lines end
  local out: {Line} = {}
  for _, given in ipairs(list or {}) do
    local line: contracts.PageLine = given is contracts.PageLine and given or { text = given as string }
    for part in (tostring(line.text) .. "\n"):gmatch("([^\n]*)\n") do
      out[#out + 1] = { text = (part:gsub("\t", "  ")), style = line.style }
    end
  end
  return out
end

function view:render(given?: contracts.Buf, _ctx?: contracts.RenderContext)
  local p = active
  if not p then return end
  local buf = given as BufModule
  local w, h = buf.width, buf.height
  local st = state_of()
  -- A preview pane takes the right 40% when there is room for one.
  local has_preview = (p.spec.preview ~= nil or p.spec.audition ~= nil) and w >= 60
  local list_w = has_preview and floor(w * 0.6) or w
  local item = current(p)
  local heard = p.heard ~= nil and p.heard == item and paw.audition.state() ~= nil
  local bad: string = nil
  if st.mode == "regex" and st.matched == 0 then
    local _, err = paw.regex.try(st.query)
    bad = err
  end
  api.pick_draw({
    x = buf.x, y = buf.y, w = w, h = h, cx = buf.cx, cy = buf.cy, cw = buf.cw, ch = buf.ch,
    list_width = list_w, heard = heard and st.current or nil, error = bad,
    ellipsis = paw.draw and paw.draw.g.ellipsis or "…", rule = "─",
  })
  if not has_preview then return end
  local footer = p.footer
  local rows = h - 2 - (footer and 1 or 0)
  for y = 2, h - 1 - (footer and 1 or 0) do buf:text(list_w, y, "│", "Border") end
  local pw = w - list_w - 2
  local lines = preview_lines(p, item, pw, rows)
  if p.spec.audition then
    local top = hearing_lines(p, pw)
    for i = #top, 1, -1 do table.insert(lines, 1, top[i]) end
  end
  for i, line in ipairs(lines) do
    if i > rows then break end
    buf:text(list_w + 2, 1 + i, util.fit(line.text, pw), line.style or "Normal")
    if line.at and line.at <= pw then buf:fill(list_w + 1 + line.at, 1 + i, 1, 1, nil, "PickPlayhead") end
  end
end

paw.ui.view("pick", view)

-- The key line while a picker is open: what the keys of this one do (the
-- keys themselves are not mapped: the picker takes every key).
local keybar = paw.ui.keybar
keybar.set("pick", "n", function(): {{string}}
  local out: {{string}} = { { "", active and active.spec.choose or "choose", "<CR>" } }
  local keys: {{string}} = {}
  for key, a in pairs(active and active.spec.actions or {}) do
    if a is contracts.PickAction<Item> and a.desc then keys[#keys + 1] = { "", a.desc, keybar.show(key) } end
  end
  table.sort(keys, function(a: {string}, b: {string}): boolean return a[3] < b[3] end)
  for _, entry in ipairs(keys) do out[#out + 1] = entry end
  out[#out + 1] = { "", "close", "<Esc>" }
  return out
end)

local function footer_of(p: Picker): string
  local spec = p.spec
  local parts = { "<CR> choose", "<Esc> cancel", "<C-n>/<C-p> move" }
  if p.multi then parts[#parts + 1] = "<Tab> mark" end
  if spec.audition then parts[#parts + 1] = "<C-Space> hear" end
  local keys: {string} = {}
  for key, a in pairs(spec.actions or {}) do
    if a is contracts.PickAction<Item> and a.desc then keys[#keys + 1] = key .. " " .. a.desc end
  end
  table.sort(keys)
  for _, k in ipairs(keys) do parts[#parts + 1] = k end
  -- Then the keys every picker has that this one can use.
  if can_open(p) and not (spec.actions and spec.actions["<C-v>"]) then parts[#parts + 1] = "<C-v>/<C-x>/<C-t> split/tab" end
  if not (spec.actions and spec.actions["<C-q>"]) then parts[#parts + 1] = "<C-q> quickfix" end
  if spec.delete then parts[#parts + 1] = "<A-d> delete" end
  if not spec.rank then parts[#parts + 1] = "<C-r> mode" end
  return table.concat(parts, "  ")
end

local open_spec: function(spec: Source, source_name: string): Picker

-- While a picker reads in slices, the time between two filters and
-- frames of what it read: a filter of every item and a frame for each
-- slice would cost more than the reading.
local MORE_SHOWN_MS = 100

--- Read the next slice of a picker that gives its items in slices (`more`),
--- for at most `ms` milliseconds. At most every `MORE_SHOWN_MS`, and at the
--- end, filter what was read and draw it, and keep what is typed and the
--- item selected. True when there is no more to read.
local function read_more(p: Picker, ms: number): boolean
  if active ~= p or not p.spec.more then return true end
  local items, done, note = p.spec.more(ms)
  if items and #items > 0 then
    local added = entries_of(items, p.spec.format, p.spec.primary, p.spec.search, #p.entries)
    for _, e in ipairs(added) do p.entries[e.index] = e end
    api.pick_add(lines_of(added, p.spec))
    p.more_new = true
  end
  p.note = note
  api.pick_note(note)
  local now = api.now()
  if done or now - (p.more_shown or 0) >= MORE_SHOWN_MS then
    if p.more_new then
      p.more_new = false
      local chosen = state_of().current
      if lua_filters(p, state_of()) then refilter(p) else api.pick_refilter() end
      if chosen then api.pick_set({ line = chosen }) end
    end
    p.more_shown = now
    api.ui_redraw()
  end
  return done
end

-- A copy of a picker with one field more: its source's name, or what is typed.
local function with_field(spec: Source, key: string, value: string): Source
  local out: {string: util.Data} = {}
  for k, v in pairs(spec as {string: util.Data}) do out[k] = v end
  out[key] = value
  return out as Source
end

-- Open a picker now from its spec or the name of its source.
local function open_given(given: string | Source, extra: contracts.PickExtra): Picker
  local source_name: string
  local spec: Source
  if given is string then
    local name = given
    source_name = name
    local source = M.sources:get(name)
    if not source then error("no picker `" .. name .. "`", 2) end
    local made: contracts.PickInfo
    if source is contracts.PickInfo then made = source else made = (source as PickFn)(extra or {}) end
    if not made then return nil end
    spec = made as Source
    if extra and extra.query then spec = with_field(spec, "query", extra.query) end
    if not spec.title then spec = with_field(spec, "title", name) end
  else
    spec = given
  end
  return open_spec(spec, source_name)
end

--- Open a picker. See the top of this file for the fields of `spec`, or pass
--- the name of a source. Returns the picker's state. A picker that an event
--- handler or a timer opens while typed keys wait opens after them
--- (`paw.ui.after_typed_ahead`), and gives nil.
function M.open<T>(given: string | contracts.PickSource<T>, extra?: contracts.PickExtra): Picker
  local picker: Picker
  paw.ui.after_typed_ahead(function() picker = open_given(given as string | Source, extra) end)
  return picker
end

-- Open a picker from its spec; `source_name` is the name it was opened by.
open_spec = function(spec: Source, source_name: string): Picker
  assert(type(spec) == "table", "usage: paw.pick({ items = ..., on_choose = function(item) end })")
  local list = spec.items
  local items: {Item}
  if list is {Item} then items = list elseif list then items = (list as ItemsFn)() end
  -- A picker opened over one being heard takes over from it.
  if active and active.spec.audition then
    close(active)
    paw.audition.revert()
  end
  local p: Picker = {
    spec = spec, source = source_name, entries = entries_of(items or {}, spec.format, spec.primary, spec.search),
    multi = spec.multi ~= false, note = spec.more and "reading…" or nil,
  }
  p.footer = footer_of(p)
  local mode = not spec.rank and (kept_state()["pick.mode." .. source_key(p)] or spec.mode) as Mode or "fuzzy"
  send(p, spec.query or "", mode)
  p.given_query = spec.query or ""
  active, last_spec = p, { spec = spec, query = spec.query, source = source_name }
  local width, height = api.ui_size()
  paw.ui.open("pick", {
    title = spec.title or "Pick",
    width = spec.width or ((spec.preview ~= nil or spec.audition ~= nil) and min(120, width - 4) or min(80, width - 4)),
    height = spec.height or min(28, max(10, height - 4)),
    top = spec.top,
  })
  follow(p)
  if spec.more then p.more_job = slices.run("pick", function(ms: number): boolean return read_more(p, ms) end) end
  return p
end

--- Open the last picker again, as it was: what was typed, the mode, the
--- line selected. Its items are read again.
function M.resume(): Picker
  if not last_spec then
    paw.notify("no picker opened yet", "warn")
    return nil
  end
  local was = last_spec
  local p = open_spec(was.spec, nil)
  p.source, last_spec.source = was.source, was.source
  api.pick_set({ mode = was.mode, query = was.query or "" })
  refilter(p)
  api.pick_set({ selected = was.selected or 1 })
  follow(p)
  return p
end

--- Open the last picker again with `query` typed, from the fields that
--- opened it, and read its items again. An action of a picker that
--- changes its items calls it, so the picker keeps its own `on_choose`
--- and `on_cancel`.
function M.again(query: string): Picker
  if not last_spec then
    return nil
  end
  local was = last_spec
  local p = open_spec(was.spec, was.source)
  retype(p, query or "")
  follow(p)
  return p
end

--- The open picker, if any: its query, the matches as lines, and the item
--- under the selection. For tests and for frontends.
function M.state(): State
  local p = active
  if not p or not (paw.ui.float and paw.ui.float.name == "pick") then return nil end
  local st = state_of()
  local lines: {string} = {}
  for i, line in ipairs(api.pick_matches()) do lines[i] = p.entries[line].text end
  local hearing: HearState
  if p.spec.audition then
    hearing = { on = hearing_on(p), item = p.heard, label = p.hearing and p.hearing.label, error = p.hear_error, waiting = p.hear_timer ~= nil }
  end
  local marked: {Item} = {}
  for i, e in ipairs(marked_entries(p, st)) do marked[i] = e.item end
  return { query = st.query, matches = lines, selected = st.selected, item = (current(p)), title = p.spec.title or "Pick",
    audition = hearing, mode = st.mode, marked = marked, source = p.source, note = p.note }
end

local palette = theme.palette
for name, def in pairs({
  PickPrompt = { fg = palette.blue, bold = true },
  PickCount = { fg = palette.dim },
  PickMatch = { fg = palette.orange, bold = true },
  PickSelected = { bg = palette.bg_hl },
  PickCaret = { fg = palette.orange, bold = true },
  PickMarked = { fg = palette.green, bold = true },
  PickPlaying = { fg = palette.green, bold = true },
  PickWave = { fg = palette.blue },
  PickPlayhead = { fg = palette.bg, bg = palette.orange },
} as {string: types.CellStyle}) do
  api.hl_set(name, def)
end

local SOUND: {string: boolean} = { wav = true, wave = true, aif = true, aiff = true, flac = true, mp3 = true, ogg = true, oga = true }

--- Hear a file in a picker of files: a sound file on its own, the first
--- bars of a MIDI file through an instrument. The label for the pane.
function M.hear_file(path: string): string
  local ext = (path:match("%.([^./]+)$") or ""):lower()
  if paw.midifile.is_midi_file(path) then
    return paw.audition.try(function(): string return paw.audition.midi_file(path) end)
  end
  if SOUND[ext] then
    paw.audition.file(path)
    return path:match("[^/]*$")
  end
  return nil
end

for name, source in pairs(sources(M as SourcesModule.Pick)) do
  M.sources:put(name, source)
end
M.walk = sources.walk

--- Select a file from a tree of directories:
---
---   paw.pick.file({ title = "Import audio", extensions = { "wav", "mp3" },
---                   on_choose = function(path) end })
---
--- Directories come first, and Enter opens them. `..` goes up. The list
--- shows only files with one of `extensions` (all files without it). It
--- starts in `dir`. If not given, it starts in `paw.files.here()`, the folder
--- that relative names go to (`:cd`, else the project's, else where paw
--- started). With
--- `directory = true`, the first item selects the directory that shows,
--- and `on_choose` gets it.
function M.file(opts: FileOptions)
  local wanted: {string: boolean}
  if opts.extensions then
    wanted = {}
    for _, ext in ipairs(opts.extensions) do wanted[ext:lower()] = true end
  end
  local function open(at: string)
    local dir = at:gsub("/+$", "")
    if dir == "" then dir = "/" end
    local items: {FileItem} = {}
    if dir ~= "/" then items[1] = { name = "..", dir = true, path = dir:match("^(.*)/[^/]+$") or "/" } end
    local dirs: {FileItem} = {}
    local files: {FileItem} = {}
    for _, entry in ipairs(api.read_dir(dir)) do
      if opts.hidden or entry.name:sub(1, 1) ~= "." then
        local path = (dir == "/" and "" or dir) .. "/" .. entry.name
        if entry.is_dir then
          dirs[#dirs + 1] = { name = entry.name, dir = true, path = path }
        elseif not wanted or wanted[(entry.name:match("%.([^.]+)$") or ""):lower()] then
          files[#files + 1] = { name = entry.name, path = path }
        end
      end
    end
    -- Choosing a directory rather than a file: this one, as the first item.
    if opts.directory then table.insert(items, 1, { name = "[choose this directory]", here = true, path = dir }) end
    for _, item in ipairs(dirs) do items[#items + 1] = item end
    for _, item in ipairs(files) do items[#items + 1] = item end
    local picker: contracts.PickSource<FileItem> = {
      title = (opts.title or "Open") .. " · " .. dir,
      items = items,
      format = function(item: FileItem): string return (item.dir and "▸ " or "  ") .. item.name .. (item.dir and "/" or "") end,
      empty = "nothing here to choose",
      audition_key = "files",
      audition = function(item: FileItem): string
        if not item.dir then return M.hear_file(item.path) end
        return nil
      end,
      on_choose = function(item: FileItem)
        if item.here then
          return opts.on_choose(dir)
        end
        if item.dir then return open(item.path == "" and "/" or item.path) end
        opts.on_choose(item.path)
      end,
      on_cancel = opts.on_cancel,
    }
    M.open(picker)
  end
  open(opts.dir or paw.files.here())
end

return setmetatable(M, { __call = function<T>(_: M, spec: string | contracts.PickSource<T>, extra?: contracts.PickExtra): Picker
  return M.open(spec, extra)
end } as metatable<M>)
