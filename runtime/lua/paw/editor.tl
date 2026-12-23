local api = require("paw.api")
local registry = require("paw.registry")
local events = require("paw.events")
local options = require("paw.options")
local A = require("paw.address")
local timegrid = require("paw.timegrid")
local selection = require("paw.selection")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type types = require("paw.types")
local type util = require("paw.util")
local type LayoutModule = require("paw.layout")

local type Editor = contracts.Editor
local type EditorSpec = contracts.EditorSpec
local type ProgramSpec = contracts.ProgramSpec
local type Subject = contracts.EditorSubject
local type NoteEditor = contracts.NoteEditor
local type NoteLayer = contracts.NoteLayer
local type Location = contracts.Location

--- A layer of the note editors: what `paint(layer)` draws, from back to
--- front by `order`, then by name.
local record Layer
  name: string
  order: number
  paint: function(layer: NoteLayer)
end

--- `paw.editor`: the editors of clips. `define(name, spec)` registers an
--- editor for some kinds of clip in one of three places (its placement):
--- a view of paw, the layout of an independent tool in a view of paw, or
--- an outside program in its own window. Each kind has one default editor,
--- and `paw.opt.editors` (kind to name) chooses another. The modules that
--- serve every editor (Ex ranges, the language servers, snippets,
--- diagnostics, the quickfix list, locators, completion) read the subject
--- of the focused editor here (`current`, `view`), not one view. Only the
--- placement `view` opens now: an open of a tool or program editor gives
--- a message. Two windows can show one clip, in one editor or in two:
--- the cursor of the window with the keys moves the cursor of the others
--- after each key (`follow`, `paw.opt.editor_follow`), and `switch` puts
--- another editor of the clip in a window. paw/init.tl puts `lanes`
--- (paw/editor/lanes.tl, a higher layer) on this module.
--- The payload of `editor.opened`: the editor and the clip it opened.
local record Opened
  editor: string
  clip: integer
end

local record M
  type Layer = Layer
  type Opened = Opened
  --- The event `editor.opened`: an editor of placement view opened a clip
  --- in its window.
  opened: events.Event<Opened>
  --- The editors by name, with the extension that defined each one.
  editors: registry.Registry<Editor>
  --- The layers of the note editors by name, with the extension that
  --- added each one (`layer`).
  layers: registry.Registry<Layer>
  --- The lines that the describers of the note editor say of a note, for
  --- `K` in another view that shows notes. The note editor sets it.
  described: function(note: types.Note, portion: contracts.NotePortion): contracts.Description
end

M.opened = events.event("editor.opened")

options.define("editors", {} as {string: string}, {type = "table"})
options.define("editor_follow", true)

M.editors = registry.new(
  "editors",
  "editors of clips",
  {label = function(name: string, e: Editor): string return name .. " (" .. table.concat(e.kinds, ", ") .. ")" end}
)

--- The fields of a spec, and the placements that may give each one (nil:
--- every placement).
local FIELDS: {string: {string: boolean} | boolean} = {
  kinds = true,
  subject = true,
  placement = true,
  title = true,
  default = true,
  view = {view = true},
  open = {view = true},
  program = {tool = true, program = true},
  live = {tool = true},
  exchange = {program = true},
  returns = {program = true},
}

local PROGRAM_FIELDS: {string: boolean} = {name = true, argv = true, version = true, install = true, network = true}

local function fail(name: string, text: string, ...: string)
  error("paw.editor.define " .. name .. ": " .. string.format(text, ...), 0)
end

--- True if `list` is a list of one or more texts.
local function texts(list: {string}): boolean
  if type(list) ~= "table" or #list == 0 then
    return false
  end
  for _, x in ipairs(list) do
    if type(x) ~= "string" then
      return false
    end
  end
  return true
end

--- The fields of `t` that `known` does not name, sorted.
local function unknown(t: {string: util.Data}, known: {string: {string: boolean} | boolean}): {string}
  local out: {string} = {}
  for k in pairs(t) do
    if known[k] == nil then
      out[#out + 1] = tostring(k)
    end
  end
  table.sort(out)
  return out
end

--- True if `e` edits clips of `kind`.
local function edits(e: Editor, kind: string): boolean
  for _, k in ipairs(e.kinds) do
    if k == kind then
      return true
    end
  end
  return false
end

--- The editors that handle `kind`, sorted by name.
local function of_kind(kind: string): {Editor}
  local out: {Editor} = {}
  for _, e in pairs(M.editors:entries()) do
    for _, k in ipairs(e.kinds) do
      if k == kind then
        out[#out + 1] = e
        break
      end
    end
  end
  table.sort(out, function(a: Editor, b: Editor): boolean return a.name < b.name end)
  return out
end

local function check_program(name: string, program: ProgramSpec)
  if type(program) ~= "table" then
    fail(name, "`program` must be a table: name, argv, version, install, network")
  end
  local extra = unknown(program as {string: util.Data}, PROGRAM_FIELDS as {string: boolean})
  if #extra > 0 then
    fail(name, "unknown field `program.%s`", extra[1])
  end
  if type(program.name) ~= "string" then
    fail(name, "`program.name` must be the name of the program")
  end
  if not texts(program.argv) then
    fail(name, "`program.argv` must be a list of words: the command")
  end
  local version = program.version
  if version ~= nil and not (version is function or texts(version as {string})) then
    fail(name, "`program.version` must be a command (a list of words) or a function")
  end
  if program.install ~= nil and type(program.install) ~= "string" then
    fail(name, "`program.install` must be text: what to install")
  end
  if program.network ~= nil and type(program.network) ~= "boolean" then
    fail(name, "`program.network` must be true or false")
  end
end

--- Check each field of a spec by its name, and that no other editor is
--- the default of one of its kinds.
local function check_spec(name: string, spec: EditorSpec)
  local extra = unknown(spec as {string: util.Data}, FIELDS)
  if #extra > 0 then
    fail(name, "unknown field `%s`", extra[1])
  end
  if not texts(spec.kinds) then
    fail(name, "`kinds` must be a list of kinds of clip: { \"midi\" }")
  end
  local placement = spec.placement as string
  if placement ~= "view" and placement ~= "tool" and placement ~= "program" then
    fail(name, '`placement` must be "view", "tool" or "program"')
  end
  if spec.subject ~= nil and spec.subject ~= "clip" and spec.subject ~= "lanes" then
    fail(name, '`subject` must be "clip" or "lanes"')
  end
  if spec.title ~= nil and type(spec.title) ~= "string" then
    fail(name, "`title` must be text")
  end
  if spec.default ~= nil and type(spec.default) ~= "boolean" then
    fail(name, "`default` must be true or false")
  end
  for field, places in pairs(FIELDS) do
    local given = (spec as {string: util.Data})[field] ~= nil or field == "open" and spec.open ~= nil
    if given and places is {string: boolean} and not places[placement] then
      fail(name, "`%s` is not for an editor of placement %s", field, placement)
    end
  end
  if placement == "view" then
    if type(spec.view) ~= "string" then
      fail(name, "`view` must be the name of the view that shows the subject")
    end
    local open = spec.open as util.Data
    if open ~= nil and type(open) ~= "function" then
      fail(name, "`open` must be a function(subject, win)")
    end
  else
    check_program(name, spec.program)
  end
  if spec.live ~= nil and spec.live ~= 1 then
    fail(name, "`live` must be 1, the version of the tool protocol")
  end
  if placement == "program" then
    if type(spec.exchange) ~= "string" then
      fail(name, "`exchange` must be the name of the format that paw and the program share")
    end
    if spec.returns ~= nil and spec.returns ~= "take" then
      fail(name, '`returns` must be "take"')
    end
  end
  if spec.default then
    for _, kind in ipairs(spec.kinds) do
      for _, other in ipairs(of_kind(kind)) do
        if other.default and other.name ~= name then
          fail(
            name, "%s is already the default editor of %s: %s and %s cannot both be", other.name, kind, other.name, name
          )
        end
      end
    end
  end
end

--- The time of a location's selector, or nil.
local function time_of(location: Location): number
  local t = location.selector and location.selector.time
  return t and t[1] or nil
end

--- How a note editor places locations: the notes and stretches of its
--- clip, for diagnostics, the quickfix list and `]d` `[d`.
local function note_locator(name: string): contracts.Locator
  local function v(): NoteEditor
    return paw.ui.views:get(name) as NoteEditor
  end
  local locator: contracts.Locator
  locator = {
    at = function(): Location
      local roll = v()
      local id = roll.clip_id
      if not id then
        return nil
      end
      local n = api.clip_note_at(id, roll.pitch, roll:beat())
      if n and n.id then
        return A.location(A.note(id, n.id))
      end
      return A.location(A.clip(id), {time = {roll:beat(), roll:beat()}, pitch = {roll.pitch, roll.pitch}})
    end,
    position = function(): {number} local roll = v(); return {roll:beat(), 127 - roll.pitch} end,
    place = function(location: Location, anywhere?: boolean): {number}
      local p = A.parse(location.uri)
      if not p or not p.clip or (p.kind ~= "clip" and p.kind ~= "note") then
        return nil
      end
      if p.clip ~= v().clip_id then
        return anywhere and {0} or nil
      end
      local first: types.Note
      local ids = p.kind == "note" and {p.note} or (location.selector and location.selector.notes) or {}
      for _, id in ipairs(ids) do
        local n = A.find_note(p.clip, id)
        if n and (not first or n.start < first.start or (n.start == first.start and n.pitch > first.pitch)) then
          first = n
        end
      end
      if first then
        return {first.start, 127 - first.pitch}
      end
      return {time_of(location) or 0, 0}
    end,
    go = function(location: Location)
      local roll = v()
      local p = A.parse(location.uri)
      if p.clip ~= roll.clip_id then
        roll:edit(paw.clip(p.clip))
      end
      local at = locator.place(location)
      if at and at[2] and at[2] > 0 then
        roll:set(127 - at[2] as integer, at[1])
      else
        roll:set(nil, at and at[1] or 0)
      end
    end,
  }
  return locator
end

--- The keys of the scope of an editor in a view (paw/editor/scope.tl):
--- the key, the command and the hint.
local SCOPE_KEYS: {{string}} = {
  {"zw", "editor.up", "Up to the view that the editor opened from, at the time of the editor"},
  {"zW", "editor.song", "Up to the whole song"},
  {"]z", "editor.next_clip", "The next clip of the part in this editor"},
  {"[z", "editor.prev_clip", "The clip before this one on the part"},
}

--- Map the keys of the scope of an editor in the view `view`: `zw` and
--- `zW` go up to the arrange view and to the whole song, and `]z` `[z`
--- show the next and the previous clip of the part. Each editor of
--- placement view gets them. A view that edits a clip and is no editor of
--- `paw.editor` (the drum grid, notation) maps them with this function.
--- Its view gives `clip()` and `edit(clip)`, and `play_beat()` for the
--- time of its cursor.
---   paw.editor.scope_keys("drums")
function M.scope_keys(view: string)
  for _, key in ipairs(SCOPE_KEYS) do
    paw.keymap.set(key[1], key[2], {view = view, desc = key[3]})
  end
end

--- Define an editor of clips, or define it again (the same extension).
---   paw.editor.define("pianoroll", { kinds = { "midi" }, placement = "view", view = "pianoroll", default = true })
--- `kinds` are the kinds of clip that it edits, `subject` is `"clip"`
--- (the default) or `"lanes"`, `placement` is `"view"`, `"tool"` or
--- `"program"`, `title` is its name in the picker of `:editor`, and
--- `default = true` makes it the default editor of its kinds. A view
--- editor names its `view` and may give `open(subject, win)`. A tool or
--- program editor gives `program` (`name`, `argv`, `version`, `install`,
--- `network`). A program editor also gives `exchange` and `returns =
--- "take"`, and a tool editor `live = 1`. An unknown field, a field of
--- the wrong type and a second default of a kind are errors that name
--- the field or the editors. An editor of the name of another one takes
--- its place until the extension that defined it unloads.
function M.define(name: string, spec: EditorSpec): Editor
  if type(name) ~= "string" or name == "" then
    error("usage: paw.editor.define(name, spec)", 2)
  end
  if type(spec) ~= "table" then
    error("paw.editor.define " .. name .. ": the spec must be a table", 2)
  end
  check_spec(name, spec)
  local entry: Editor = {
    name = name,
    kinds = spec.kinds,
    subject = spec.subject or "clip",
    placement = spec.placement,
    title = spec.title or name,
    default = spec.default,
    view = spec.view,
    open = spec.open,
    program = spec.program,
    exchange = spec.exchange,
    live = spec.live,
    returns = spec.returns,
  }
  M.editors:put(name, entry)
  if entry.placement == "view" then
    M.scope_keys(entry.view)
  end
  if entry.placement == "view" and edits(entry, "midi") and not paw.ui.locators[entry.view] then
    paw.ui.locator(entry.view, note_locator(entry.view))
  end
  return entry
end

--- The editor `name`, or nil.
function M.get(name: string): Editor
  return M.editors:get(name)
end

--- The editors of a kind of clip, sorted by name.
function M.list(kind: string): {Editor}
  return of_kind(kind)
end

--- The default editor of a kind of clip: the one that `paw.opt.editors`
--- names for it, else the one defined with `default`, else the first by
--- name. Nil when the kind has none.
function M.default(kind: string): Editor
  local chosen = (options.opt.editors as {string: string} or {})[kind]
  local list = of_kind(kind)
  for _, e in ipairs(list) do
    if e.name == chosen then
      return e
    end
  end
  for _, e in ipairs(list) do
    if e.default then
      return e
    end
  end
  return list[1]
end

--- The editor of placement view whose view is `name`, or nil.
local function editor_of_view(name: string): Editor
  local found: Editor
  for _, e in pairs(M.editors:entries()) do
    if e.placement == "view" and e.view == name and (not found or e.name < found.name) then
      found = e
    end
  end
  return found
end

--- The editor of placement view whose view has the keys, or nil.
local function focused_editor(): Editor
  local focused = paw.ui and paw.ui.focused
  return focused and editor_of_view(focused)
end

--- The view of an editor of placement view, in its window with the keys,
--- else in the window that had them last.
local function view_of(e: Editor): NoteEditor
  return (paw.ui.instance(e.view) or paw.ui.views:get(e.view)) as NoteEditor
end

--- The view of the note editor that the modules serve: the focused
--- editor of `kind` (`"midi"` when not given), else the default editor of
--- the kind when it is a view. Nil when neither is.
function M.view(kind?: string): NoteEditor
  kind = kind or "midi"
  local e = focused_editor()
  if not (e and edits(e, kind)) then
    e = M.default(kind)
  end
  if not (e and e.placement == "view") then
    return nil
  end
  return view_of(e)
end

--- The view of the focused editor when it is a note editor of placement
--- view, or nil.
function M.focused(): NoteEditor
  local e = focused_editor()
  return e and view_of(e)
end

--- A note editor whose window has a note grid of its own (the piano
--- roll's zoom, paw/roll_window.tl).
local record Gridded
  time_grid: function(self: Gridded): timegrid.Grid
end

--- The note grid of the note editor that the modules serve (`view`). An
--- editor whose windows have a zoom of their own, as the piano roll, gives
--- the grid of its window (`time_grid`). Else it is the grid of the note
--- editors at the zoom of `paw.opt.note_zoom`.
function M.grid(): timegrid.Grid
  local v = M.view() as Gridded
  if v and v.time_grid then
    return v:time_grid()
  end
  return timegrid.window({note = true, bare = true})
end

--- The step of `paw.editor.grid()` in beats, at beat `at` of the song.
--- Commands and keys that snap notes to the grid use it.
function M.step(at?: number): number
  return timegrid.step_of(M.grid(), at)
end

--- The clips that a note editor edits, the active one first.
function M.clips(v: NoteEditor): {integer}
  if not v.portions then
    return {v.clip_id}
  end
  local out: {integer} = {}
  for _, p in ipairs(v:portions()) do
    out[#out + 1] = p.id
  end
  return out
end

--- The view of the note editor of `kind` (`"midi"` when not given) that
--- shows on the screen: the focused editor, else the default editor when
--- a window shows it. Nil when none shows.
function M.shown(kind?: string): NoteEditor
  kind = kind or "midi"
  local e = focused_editor()
  if e and edits(e, kind) then
    return view_of(e)
  end
  e = M.default(kind)
  if e and e.placement == "view" and paw.ui.visible(e.view) then
    return view_of(e)
  end
  return nil
end

--- The editor whose view is `name` (an editor of placement view), or nil.
function M.of_view(name: string): Editor
  return editor_of_view(name)
end

--- The subject of the focused editor: `{ editor, owner, lane, clip,
--- take, cursor, selection }`. With `kind`, only an editor of that kind
--- of clip. Nil when no editor has the keys, or it shows no clip.
function M.current(kind?: string): Subject
  local e = focused_editor()
  if not e or (kind and not edits(e, kind)) then
    return nil
  end
  local v = view_of(e)
  local id = v and v.clip_id
  if not id then
    return nil
  end
  local ok, clip = pcall(api.clip_get, id)
  if not (ok and clip) then
    return nil
  end
  return {
    editor = e.name,
    owner = clip.part,
    clip = id,
    take = clip.takes and clip.takes.active,
    cursor = {tick = v.tick, pitch = v.pitch},
    selection = selection.get(),
  }
end

--- What an open of an editor that this paw cannot show says.
local CANNOT: {string: string} = {
  tool = "this paw cannot host a tool view yet",
  program = "this paw cannot run an outside program as an editor yet",
}

--- True when the window `win` shows an editor of a clip that opened in
--- its place, so that `zw` gives the window back (paw/editor/scope.tl).
function M.in_place(win: contracts.Window): boolean
  return win ~= nil and (win as LayoutModule.Node).origin ~= nil
end

--- Where the clip of an editor is, in words, for the window bar of an
--- editor that opened in its place: the scope of the window `win` (the
--- current one when nil), the part and the clip: `Song › Bridge › Drums ›
--- loop`.
function M.path(clip: objects.Clip, win?: contracts.Window): string
  return paw.scope.breadcrumb(paw.scope.current(win)) .. " › " .. clip:part().name .. " › " .. clip.name
end

--- Where an editor that opens `clip` puts its cursor: at the tick of the
--- arrange cursor when that tick is in the clip, else at the start of
--- the clip. So `Enter` keeps the place in the song.
function M.start_tick(clip: objects.Clip): integer
  local from = timegrid.tick(clip.start)
  local at = paw.cursor.tick
  if at > from and at < timegrid.tick(clip.start + clip.length) then
    return at
  end
  return from
end

--- Open `clip` in the editor `name`, or in the default editor of its kind
--- (`paw.opt.editors`): the view of the editor in the window, then its
--- `open`, else `view:edit(clip)`. Gives false and the reason when it
--- cannot: no editor, an editor of another kind, or one of placement
--- tool or program.
function M.open(clip: objects.Clip, name?: string): boolean, string
  local kind = clip.kind as string
  local e = name and M.editors:get(name) or not name and M.default(kind) or nil
  if not e and name then
    return false, "no editor " .. name
  elseif not e then
    local article = kind:match("^[aeiou]") and "an" or "a"
    return false, string.format("%s is %s %s clip: no editor for kind %s", clip.name, article, kind, kind)
  end
  if not edits(e, clip.kind as string) then
    return false, string.format("%s does not edit %s clips", e.title, clip.kind as string)
  end
  local cannot = CANNOT[e.placement as string]
  if cannot then
    return false, e.title .. ": " .. cannot
  end
  local v = paw.ui.views:get(e.view) as NoteEditor
  if not v then
    return false, "no view " .. e.view
  end
  if e.open then
    paw.ui.edit(e.view)
    local win = paw.layout.find(paw.ui.layout as LayoutModule.Node, e.view)
    e.open({editor = e.name, owner = clip:part().id, clip = clip.id}, win as contracts.Window)
  else
    v:edit(clip)
  end
  local cur = paw.layout.current()
  if M.in_place(cur) and cur.view == e.view then
    paw.notify(M.path(clip) .. " · `zw` goes up")
  end
  return true
end

--- The note editor that the window `win` shows, with the window's own
--- state, and its entry. Nil for a window of another view.
local function editor_in(win: LayoutModule.Node): NoteEditor, Editor
  local e = win and editor_of_view(win.view)
  if not (e and e.placement == "view") then
    return nil
  end
  return (paw.ui.instance_of(win as contracts.Window) or paw.ui.views:get(e.view)) as NoteEditor, e
end

--- The clip that the window `win` shows in a note editor, or nil: the
--- subject that the windows of its editors share a selection of.
--- It makes no state of the window: a window that has none yet shows
--- the state of the view.
function M.subject_of(win: contracts.Window): integer
  local node = win as LayoutModule.Node
  local e = node and editor_of_view(node.view)
  if not (e and e.placement == "view") then
    return nil
  end
  local own = node.instances and node.instances[node.view]
  local v = (own as NoteEditor) or paw.ui.views:get(e.view) as NoteEditor
  return v.clip_id
end

--- Put the cursor of `v` at `tick` and `pitch`: with its own
--- `take_cursor` when it has one.
local function move_to(v: NoteEditor, tick: integer, pitch: integer)
  if v.take_cursor then
    v:take_cursor(tick, pitch)
  else
    v.tick, v.pitch = tick, pitch
  end
end

--- The cursor of an editor window when `follow` ran last: the clip,
--- the tick and the pitch.
local record Seen
  clip: integer
  tick: integer
  pitch: integer
end

--- For each window, the cursor that it had after the last `follow`. A
--- window whose cursor did not change since then moves no other window,
--- so a key that does not move the cursor costs no work of the editors.
local seen: {LayoutModule.Node: Seen} = setmetatable({}, {__mode = "k"})

local function same(a: Seen, v: NoteEditor): boolean
  return a ~= nil and a.clip == v.clip_id and a.tick == v.tick and a.pitch == v.pitch
end

local function remember(win: LayoutModule.Node, v: NoteEditor)
  seen[win] = {clip = v.clip_id, tick = v.tick, pitch = v.pitch}
end

--- The windows of note editors at their own place, which show the clip
--- under the arrange cursor: with the part and the tick of that cursor
--- when they took it last.
local arrange_seen: {LayoutModule.Node: string} = setmetatable({}, {__mode = "k"})

--- While the arrange view has the keys, each window of a note editor that
--- did not open in its place shows the clip under the arrange cursor,
--- when the editor edits its kind, with the cursor at the arrange tick.
--- It asks for the whole frame: `open_target` only sets the fields of the
--- view, and the key of the arrange view asked for a move frame, which
--- does not draw the other window (ADR 0211, point 3).
local function follow_arrange()
  if paw.ui.focused ~= "arrange" then
    return
  end
  local place: string
  for _, win in ipairs(paw.layout.windows()) do
    local v, e = editor_in(win)
    if v and not win.origin then
      place = place or string.format("%d %d", paw.cursor.part_id() or 0, paw.cursor.tick)
      if arrange_seen[win] ~= place then
        arrange_seen[win] = place
        local clip = paw.cursor.clip()
        if clip and clip.id ~= v.clip_id and edits(e, clip.kind as string) then
          paw.layout.within(win, function() v:open_target(tostring(clip.id)) end)
          api.ui_redraw()
        end
      end
    end
  end
end

--- After a key: while `paw.opt.editor_follow` is on, a window of a note
--- editor at its own place shows the clip under the arrange cursor
--- (`follow_arrange`). And each other window of
--- an editor that shows the clip of the window with the keys takes its
--- cursor, its tick of the song and its pitch. Nothing moves when the
--- cursor of the window with the keys is where it was after the last call.
function M.follow()
  if not options.opt.editor_follow then
    return
  end
  follow_arrange()
  local cur = paw.layout.current()
  local from = editor_in(cur)
  local clip = from and from.clip_id
  if not clip or same(seen[cur], from) then
    return
  end
  remember(cur, from)
  local tick, pitch = from.tick, from.pitch
  for _, win in ipairs(paw.layout.windows()) do
    local other = win ~= cur and editor_in(win)
    if other and other.clip_id == clip and (other.tick ~= tick or other.pitch ~= pitch) then
      move_to(other, tick, pitch)
      remember(win, other)
      api.ui_redraw()
    end
  end
end

--- Show the clip of the window with the keys in the editor `name`, in
--- the same window, with the same cursor. `Ctrl-^` shows the editor
--- before again. Gives false and the reason when it cannot: no editor in
--- the window, no clip, or an editor that does not edit the clip.
function M.switch(name: string): boolean, string
  local cur = paw.layout.current()
  local from, was = editor_in(cur)
  local clip = from and from:clip()
  if not clip then
    return false, "no clip in this window to show in another editor"
  end
  local e = M.editors:get(name)
  if not e then
    return false, "no editor " .. name
  end
  if not edits(e, clip.kind as string) then
    return false, string.format("%s does not edit %s clips", e.title, clip.kind as string)
  end
  local cannot = CANNOT[e.placement as string]
  if cannot then
    return false, e.title .. ": " .. cannot
  end
  if e.name == was.name then
    return true
  end
  local tick, pitch = from.tick, from.pitch
  paw.layout.show_in(cur, e.view, nil, tostring(clip.id))
  local to = editor_in(cur)
  if not (to and to.clip_id == clip.id) then
    return false, e.title .. " does not open " .. clip.name
  end
  move_to(to, tick, pitch)
  return true
end

local sorted: {Layer}

M.layers = registry.new(
  "editor_layers",
  "layers of note editors",
  {
    changed = function() sorted = nil; api.ui_redraw() end,
  }
)

--- Draw `paint(layer)` as a layer of every note editor, replacing one of
--- the same name (nil removes it), from back to front by `order`.
--- `contracts.NoteLayer` tells what `layer` holds. A failing layer is
--- skipped and logged.
function M.layer(name: string, order: number, paint: function(layer: NoteLayer))
  if paint then
    M.layers:put(name, {name = name, order = order or 0, paint = paint})
  else
    M.layers:remove(name)
  end
end

--- The layers of the note editors, from back to front.
function M.layer_list(): {Layer}
  if not sorted then
    sorted = {}
    for _, l in pairs(M.layers:entries()) do
      sorted[#sorted + 1] = l
    end
    table.sort(
      sorted,
      function(a: Layer, b: Layer): boolean
        if a.order ~= b.order then
          return a.order < b.order
        end
        return a.name < b.name
      end
    )
  end
  return sorted
end

--- Draw each layer of the note editors with `layer`.
function M.paint_layers(layer: NoteLayer)
  for _, l in ipairs(M.layer_list()) do
    local ok, err = pcall(l.paint, layer) as (boolean, string)
    if not ok then
      api.log("layer " .. l.name .. " of a note editor: " .. tostring(err), "warn")
    end
  end
end

return M
