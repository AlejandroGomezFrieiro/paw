--- The keys of a selection in visual mode: `m` adds or takes out a member,
--- `Backspace` takes out the primary member, `,` keeps only it, `)m` and
--- `(m` go to the next and the previous member, `K` describes the set,
--- `s` selects the things in it, `g/` and `g!` keep the members that a
--- query finds or does not, `Alt-s` and `Alt-S` split its ranges, and
--- `gv` in normal mode opens the last set again. A key of a set changes
--- no project data and makes no undo step. Loaded by paw/defaults.lua.
local type contracts = require("paw.contracts")
local selection = require("paw.selection")
local structure = require("paw.structure")
local query = require("paw.query")
local commands = require("paw.commands")
local type Context = commands.Context

local keymap = paw.keymap

--- The kind of the thing under the cursor of the focused view: the first
--- kind of the view (`paw.selection.kind`) with a thing there.
local function kind_here(): string
  for _, kind in ipairs(selection.kinds_of(paw.ui.focused)) do
    local spec = selection.kinds[kind]
    if spec and spec.at() then
      return kind
    end
  end
end

--- Say `text`, or warn with `why` when there is no text.
local function say(text: string, why?: string)
  if text then
    paw.notify(text)
  elseif why then
    paw.notify(why, "warn")
  end
end

local function add(ctx?: contracts.KeyContext)
  local n = ctx and ctx.count or 1
  local text: string
  local why: string
  for i = 1, n do
    local kind = kind_here()
    if kind and selection.toggle_first(kind) then
      local sel = selection.get()
      text = "added " .. selection.member_name(sel.members[sel.primary]) .. ": " .. selection.count_words(sel)
    else
      text, why = selection.toggle()
    end
    if i < n and text then
      keymap.normal("w")
    end
  end
  say(text, why)
end

local function drop()
  local text, empty = selection.drop()
  if empty then
    keymap.set_mode("n")
  end
  say(text)
end

local function keep_primary()
  selection.remember()
  say(selection.keep_primary())
end

local function step(dir: integer): function(ctx?: contracts.KeyContext)
  return function(ctx?: contracts.KeyContext) say(selection.step(dir * (ctx and ctx.count or 1))) end
end

local function describe()
  local sel = selection.get()
  if not sel then
    return
  end
  local lines: {string | contracts.PageLine} = {}
  for _, line in ipairs(selection.describe(sel)) do
    lines[#lines + 1] = line
  end
  paw.ui.hover("The selection", lines)
end

local IS_KIND: {string: boolean} = {}
for _, k in ipairs(query.KINDS) do
  IS_KIND[k as string] = true
end

--- The query `text`, where a test alone is a test of the kind `kind`:
--- `vel<40` is `note[vel<40]`, and nothing is every `kind`.
local function full(text: string, kind: string): string
  text = (text or ""):match("^%s*(.-)%s*$")
  if text == "" then
    return kind
  end
  local first = text:sub(1, 1)
  if first == "*" then
    return text
  end
  local word = text:match("^(%a+)")
  if word and IS_KIND[word] then
    local after = text:sub(#word + 1, #word + 1)
    if after == "" or after:match("[%s%[:>,]") then
      return text
    end
  end
  if first == "[" or first == ":" then
    return kind .. text
  end
  return kind .. "[" .. text .. "]"
end

local function key(kind: string, owner: integer, id: integer): string
  return kind .. ":" .. tostring(owner) .. ":" .. tostring(id)
end

--- The key of each thing that a node names, as a ref of a set names it.
local function key_of(node: contracts.QueryNode): string
  if node.kind == "note" then
    return key("note", node.clip, node.data.id)
  elseif node.kind == "clip" then
    return key("clip", node.part, node.id)
  end
  return key(node.kind as string, node.part or node.clip, node.id)
end

--- What the query `q` finds in the clips `clips` (a set of ids) and
--- their notes: the nodes in order, their keys, and the clips that hold a
--- note it finds. Nil and the error for a query that does not read.
local function found(q: string, clips: {integer: boolean}): {contracts.QueryNode}, {string: boolean}, {integer: boolean}
  local ok, nodes = pcall(query.run, q, {clips = clips})
  if not ok then
    paw.notify(tostring(nodes), "error")
    return nil
  end
  local keys: {string: boolean} = {}
  local holders: {integer: boolean} = {}
  for _, n in ipairs(nodes as {contracts.QueryNode}) do
    keys[key_of(n)] = true
    if n.kind == "note" then
      holders[n.clip] = true
    end
  end
  return nodes as {contracts.QueryNode}, keys, holders
end

--- The set of visual mode, or else the last one of the window.
local function the_set(): contracts.Selection
  return selection.get() or selection.last()
end

--- Make `sel` the set of visual mode in its view.
local function apply(sel: contracts.Selection)
  paw.frontend.choose_set(sel)
end

--- Make `sel` the set in place of the set before it, which `gv` in visual
--- mode gives back.
local function replace(sel: contracts.Selection)
  selection.remember()
  apply(sel)
end

--- The things of the main kind of the view in the range `member`.
local function inside(sel: contracts.Selection, member: contracts.Member): {contracts.ObjectRef}
  local spec = selection.kinds[selection.main(sel.view) or ""]
  return spec and spec.inside and spec.inside(member.region) or {}
end

--- The things of each member of `sel`: an object itself, or the things in
--- a range. And the clips that they are or are in, as a set of ids: a
--- query reads only those.
local function things_of(sel: contracts.Selection): {{contracts.ObjectRef}}, {integer: boolean}
  local things: {{contracts.ObjectRef}} = {}
  local clips: {integer: boolean} = {}
  for i, m in ipairs(sel.members) do
    local refs = m.ref and {m.ref} or inside(sel, m)
    things[i] = refs
    for _, r in ipairs(refs) do
      if r.kind == "note" then
        clips[r.owner] = true
      elseif r.kind == "clip" then
        clips[r.id] = true
      end
    end
  end
  return things, clips
end

--- `g/` and `:selection.keep`: keep the members that the query `q` finds
--- (with `negate`, those that it does not). An object matches when it is
--- found or holds a thing that is found, a range when a thing in it is.
--- A query that keeps nothing leaves the set as it was.
local function keep(q: string, negate: boolean)
  local sel = the_set()
  if not sel then
    return paw.notify("no selection to keep in: press v first", "warn")
  end
  local kind = sel.kind or selection.main(sel.view)
  local spec = selection.kinds[kind or ""]
  local things, clips = things_of(sel)
  local _, keys, holders = found(full(q, kind or "*"), clips)
  if not keys then
    return apply(sel)
  end
  local function matches(i: integer): boolean
    for _, r in ipairs(things[i]) do
      if keys[key(r.kind, r.owner, r.id)] or (r.kind == "clip" and holders[r.id]) then
        return true
      end
    end
    return false
  end
  local label = (negate and "not " or "") .. (q:match("^%s*(.-)%s*$"))
  local kept = selection.keep(sel, function(_: contracts.Member, i: integer): boolean return matches(i) ~= negate end)
  if not kept then
    apply(sel)
    local noun = sel.family == "objects" and spec and spec.noun or "range"
    return paw.notify(string.format("no %s matches %s: the selection stays", noun, label), "warn")
  end
  replace(kept)
  paw.notify(string.format("kept %d of %s (%s)", #kept.members, selection.count_words(sel), label))
end

--- The ids of the clips of a set of clips that hold a note the query
--- found, in the order of the set.
local function holding(sel: contracts.Selection, holders: {integer: boolean}): {integer}
  local out: {integer} = {}
  for _, m in ipairs(sel.members) do
    if holders[m.ref.id] then
      out[#out + 1] = m.ref.id
    end
  end
  return out
end

--- `s` and `:'<,'>select`: the things in the set that the query `q`
--- finds become the set. In a range, the things of the main kind of the
--- view; in an object, the things that it holds (the notes of a clip).
--- An empty query takes all of them. Nothing found leaves the set as it
--- was.
local function select_in(q: string): boolean
  if not selection.within() then
    return false
  end
  local sel = selection.get()
  if not sel then
    return false
  end
  local kind: string
  if sel.family == "objects" then
    local spec = selection.kinds[sel.kind]
    kind = spec and spec.holds
    if not kind then
      apply(sel)
      paw.notify("a " .. (spec and spec.noun or "thing") .. " holds nothing to select: the selection stays", "warn")
      return true
    end
  else
    kind = selection.main(sel.view)
  end
  local things, scope = things_of(sel)
  local nodes, keys, holders = found(full(q, kind), scope)
  if not nodes then
    apply(sel)
    return true
  end
  local refs: {contracts.ObjectRef} = {}
  local primary_ref: contracts.ObjectRef
  local places = 0
  if sel.family == "objects" then
    local clips = holding(sel, holders)
    for _, n in ipairs(nodes) do
      if n.kind == "note" then
        refs[#refs + 1] = {kind = "note", id = n.data.id, owner = n.clip}
      end
    end
    places = #clips
    if #clips > 1 then
      paw.roll_clips.open(clips, clips[1])
    elseif #clips == 1 then
      paw.editor.open(paw.clip(clips[1]))
    end
  else
    local seen: {string: boolean} = {}
    for i = 1, #sel.members do
      local any = false
      for _, r in ipairs(things[i]) do
        local k = key(r.kind, r.owner, r.id)
        if keys[k] and not seen[k] then
          seen[k], any = true, true
          refs[#refs + 1] = r
          if i == sel.primary and not primary_ref then
            primary_ref = r
          end
        end
      end
      places = places + (any and 1 or 0)
    end
  end
  local text = (q or ""):match("^%s*(.-)%s*$")
  local spec = selection.kinds[kind]
  local within = sel.family == "objects" and (places == 1 and "clip" or "clips")
    or (places == 1 and "range" or "ranges")
  if #refs == 0 then
    apply(sel)
    paw.notify(
      string.format(
        "no %s in the %s matches %s: the selection stays",
        spec and spec.noun or kind,
        within,
        text ~= "" and text or kind
      ),
      "warn"
    )
    return true
  end
  local after = selection.objects(kind, refs, primary_ref)
  if not after then
    apply(sel)
    paw.notify("the " .. (spec and spec.plural or kind) .. " found do not show here: the selection stays", "warn")
    return true
  end
  replace(after)
  paw.notify(string.format("selected %s in %d %s", selection.count_words(after), places, within))
  return true
end
structure.select_in = select_in

--- What a split by `how` says: `of 1 bar`, `of 2 bars`, `of 1/8`, `by .x`.
local function split_words(how: string): string
  local bars = how:match("^(%d*)bars?$")
  if bars then
    local n = tonumber(bars) or 1
    return "of " .. n .. (n == 1 and " bar" or " bars")
  end
  return how:match("^[x%.]+$") and "by " .. how or "of " .. how
end

--- `Alt-s`, `Alt-S` and `:selection.split`: split the ranges of the set by `how`.
local function split(how: string)
  local sel = the_set()
  if not sel then
    return paw.notify("no selection to split: press v first", "warn")
  end
  how = (how or ""):match("^%s*(.-)%s*$")
  if how == "" then
    how = "bar"
  end
  local after, why = selection.split(sel, how)
  if not after then
    apply(sel)
    return paw.notify(why, "warn")
  end
  replace(after)
  if sel.family == "objects" then
    return paw.notify(string.format("kept %d of %s by %s", #after.members, selection.count_words(sel), how))
  end
  paw.notify("split into " .. selection.count_words(after) .. " " .. split_words(how))
end

--- `:selection.primary`: keep only the primary member.
local function primary()
  local sel = the_set()
  if not sel then
    return paw.notify("no selection: press v first", "warn")
  end
  local kept = selection.keep(sel, function(_: contracts.Member, i: integer): boolean return i == sel.primary end)
  replace(kept)
  paw.notify("kept the primary: " .. selection.member_name(kept.members[1]))
end

--- The kind of the members of `sel`: its kind, or the main kind of its view.
local function kind_of(sel: contracts.Selection): string
  return sel and (sel.kind or selection.main(sel.view)) or selection.main(paw.ui.focused) or "note"
end

--- The kind that `s` takes in `sel`: the kind that a set of objects
--- holds, else the main kind of the view.
local function held_kind(sel: contracts.Selection): string
  if sel and sel.family == "objects" then
    local spec = selection.kinds[sel.kind]
    return spec and spec.holds or sel.kind
  end
  return kind_of(sel)
end

--- Complete the trailing field of a query: the fields of `kind`, or of the
--- kind that the step before names.
local function complete_fields(text: string, kind: string): {string}
  local before, word = text:match("^(.-)([%w_]*)$")
  kind = before:match("(%a+)%[[^%]]*$") or kind
  local out: {string} = {}
  if before == "" or before:match("[%[,&|]%s*$") or before:match("^%s*!$") or before:match("[%[,]%s*!$") then
    for _, name in ipairs(query.field_names(kind)) do
      if name:sub(1, #word) == word then
        out[#out + 1] = before .. name
      end
    end
  end
  if before == "" then
    for _, k in ipairs(query.KINDS) do
      if (k as string):sub(1, #word) == word then
        out[#out + 1] = k as string
      end
    end
  end
  return out
end

--- The completion of `g/` and `g!`: the fields of the members.
local function complete_keep(text: string): {string}
  return complete_fields(text, kind_of(the_set()))
end

structure.complete_in = function(text: string): {string} return complete_fields(text, held_kind(the_set())) end

local SPLITS = {"bar", "2bar", "4bar", "1/4", "1/8", "1/8t", "1/16", "x.", ".x", "x..", "x.x."}

local function complete_split(text: string): {string}
  local out: {string} = {}
  for _, how in ipairs(SPLITS) do
    if how:sub(1, #text) == text then
      out[#out + 1] = how
    end
  end
  return out
end

commands.define(
  "selection.keep",
  function(ctx: Context): commands.Result keep(ctx.args[1] as string or "", false) end,
  {
    raw = true,
    complete = complete_keep,
    desc = "Keep the members of the selection that a query finds: `selection.keep vel<40`. A test alone is of the view's things",
  }
)
commands.define(
  "selection.keep!",
  function(ctx: Context): commands.Result keep(ctx.args[1] as string or "", true) end,
  {raw = true, complete = complete_keep, desc = "Keep the members of the selection that a query does not find"}
)
commands.define(
  "selection.split",
  function(ctx: Context): commands.Result split(ctx.args[1] as string or "") end,
  {
    raw = true,
    complete = complete_split,
    desc = "Split the ranges of the selection: `bar`, `2bar`, a note value (`1/8`), or a pattern of steps (`x.`)",
  }
)
commands.define(
  "selection.primary",
  function(): commands.Result primary() end,
  {desc = "Keep only the primary member of the selection"}
)

--- What the command `cmdline` reads of the one who runs it: the mode.
local record CmdlineContext is Context
  mode: string
end

--- Open the command line on `line` for the set.
local function prompt(line: string): contracts.KeyFn
  return function()
    local args: commands.Args = {}
    args.text = "'<,'>" .. line
    local ctx: CmdlineContext = {mode = keymap.mode}
    commands.run("cmdline", args, ctx)
  end
end

local function split_bars(ctx?: contracts.KeyContext)
  local n = ctx and ctx.count or 1
  split(n > 1 and n .. "bar" or "bar")
end

--- The views that have the keys of a set, and the extension that owns
--- them ("" for the core).
local keyed: {string: string} = {}

--- The views whose `s` in visual mode selects in the set.
local selecting: {string: boolean} = {}

--- True when a kind of the view `view` finds things in a range.
local function finds_inside(view: string): boolean
  for _, name in ipairs(selection.kinds_of(view)) do
    if selection.kinds[name].inside then
      return true
    end
  end
  return false
end

--- Give the view `view` the keys of a set, once. `s` goes only to a view
--- with a kind that finds things in a range: in another view (the mixer)
--- the view keeps its own `s`.
local function key_view(view: string)
  local function set(lhs: string, fn: contracts.KeyFn, desc: string, role?: string)
    keymap.set(lhs, fn, {view = view, mode = "x", desc = desc, repeatable = false, role = role})
  end
  if not keyed[view] then
    keyed[view] = commands.owner() or ""
    set("m", add, "Add the thing under the cursor to the selection, or take it out; keep the range that grows")
    set("<BS>", drop, "Take the primary member out of the selection")
    set(",", keep_primary, "Keep only the primary member of the selection")
    set(")m", step(1), "The next member of the selection")
    set("(m", step(-1), "The member of the selection before")
    set("K", describe, "Describe the selection and its primary member", "describe")
    set("g/", prompt("selection.keep "), "Keep the members of the selection that a query finds")
    set("g!", prompt("selection.keep! "), "Keep the members of the selection that a query does not find")
    set("<A-s>", split_bars, "Split the ranges of the selection at the bar lines; a count gives the bars of each")
    set("<A-S>", prompt("selection.split "), "Split the ranges of the selection by bars, a note value or a pattern")
  end
  if not selecting[view] and finds_inside(view) then
    selecting[view] = true
    set("s", prompt("select "), "Select the things in the selection that a query finds: empty for all")
  end
end

for _, spec in pairs(selection.kinds) do
  key_view(spec.view)
end
paw.on(selection.declared, function(e: selection.Declared) key_view(e.view) end)

--- An extension that unloaded: the keys of a set that it gave a view
--- went with it, and a view that still has a kind gets them again.
local record Unloaded
  name: string
end
paw.on(
  paw.events.event("ext.unloaded") as paw.events.Event<Unloaded>,
  function(e: Unloaded)
    local gone: {string} = {}
    for view, owner in pairs(keyed) do
      if owner == e.name then
        gone[#gone + 1] = view
      end
    end
    for _, view in ipairs(gone) do
      keyed[view], selecting[view] = nil, nil
      if #selection.kinds_of(view) > 0 then
        key_view(view)
      end
    end
  end
)

--- What `gv` says of the set `sel` that it gives back, with `gone` the
--- members whose things are gone.
local function again(sel: contracts.Selection, gone: integer)
  if not sel then
    return
  end
  if gone and gone > 0 then
    paw.notify(
      string.format(
        "%d of %s again: %d %s gone",
        #sel.members,
        selection.count_words(sel, #sel.members + gone),
        gone,
        gone == 1 and "is" or "are"
      )
    )
  elseif #sel.members > 1 or sel.family == "objects" then
    paw.notify(selection.count_words(sel) .. " again")
  end
end

keymap.set("gv", function() again(keymap.visual_restore()) end, {desc = "Select what was selected last"})
keymap.set(
  "gv",
  function() again(selection.exchange()) end,
  {mode = "x", desc = "Swap the selection with the one before it", repeatable = false}
)
