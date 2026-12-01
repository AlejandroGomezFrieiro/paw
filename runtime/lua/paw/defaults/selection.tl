--- The keys of a selection in visual mode: `m` adds or takes out a member,
--- `Backspace` takes out the primary member, `,` keeps only it, `]m` and
--- `[m` go to the next and the previous member, `K` describes the set,
--- and `gv` in normal mode opens the last set again. A key of a set
--- changes no project data and makes no undo step. Loaded by
--- paw/defaults.lua.
local type contracts = require("paw.contracts")
local selection = require("paw.selection")

local keymap = paw.keymap

--- The views whose sets the keys of a set edit, and the kind of thing
--- that `v` then `m` takes in each.
local VIEWS: {string: string} = {arrange = "clip", pianoroll = "note"}

--- Say `text`, or warn with `why` when there is no text.
local function say(text: string, why?: string)
  if text then
    paw.notify(text)
  elseif why then
    paw.notify(why, "warn")
  end
end

local function add(ctx?: contracts.KeyContext)
  local kind = VIEWS[paw.ui.focused]
  local n = ctx and ctx.count or 1
  local text: string
  local why: string
  for i = 1, n do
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

for view in pairs(VIEWS) do
  local function set(lhs: string, fn: contracts.KeyFn, desc: string, role?: string)
    keymap.set(lhs, fn, {view = view, mode = "x", desc = desc, repeatable = false, role = role})
  end
  set("m", add, "Add the thing under the cursor to the selection, or take it out; keep the range that grows")
  set("<BS>", drop, "Take the primary member out of the selection")
  set(",", keep_primary, "Keep only the primary member of the selection")
  set("]m", step(1), "The next member of the selection")
  set("[m", step(-1), "The member of the selection before")
  set("K", describe, "Describe the selection and its primary member", "describe")
end

keymap.set(
  "gv",
  function()
    local sel, gone = keymap.visual_restore()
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
  end,
  {desc = "Select what was selected last"}
)
