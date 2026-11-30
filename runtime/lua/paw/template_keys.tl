--- The commands, keys, picker and menus of templates (paw/templates.tl):
--- `:template` lists them, `:template.save`, `:template.insert`,
--- `:template.keep` and `:template.delete` act on one, and `\T` gives the
--- keys in the arrange view.
local api = require("paw.api")
local command = require("paw.command")
local cursor = require("paw.cursor")
local keymap = require("paw.keymap")
local messages = require("paw.messages")
local objects = require("paw.objects")
local pick = require("paw.pick")
local store = require("paw.store")
local templates = require("paw.templates")
local ui = require("paw.ui")
local type contracts = require("paw.contracts")

local type Entry = templates.Entry

local record M
end

--- The words before the name of a command line: `kind=rack`,
--- `content=yes`, `layer=project`.
local record Words
  kind: string
  content: boolean
  layer: store.Writable
  name: string
end

local function notify(text: string, level?: string)
  messages.notify(text, level)
end

local function clean(err: string): string
  return (tostring(err):gsub("^[^:]*:%d+: ", ""):match("^[^\n]*"))
end

--- A path as it is said: under the home folder, from `~`.
local function shown(path: string): string
  local home = os.getenv("HOME")
  if home and home ~= "" and home ~= "/" and path:sub(1, #home + 1) == home .. "/" then
    return "~" .. path:sub(#home + 1)
  end
  return path
end

local YES: {string: boolean} = {yes = true, ["1"] = true, ["true"] = true, on = true}

--- The words of a command line: the options first, then the name.
local function words_of(text: string): Words
  local out: Words = {}
  local rest = text or ""
  while true do
    local key, value, after = rest:match("^%s*([%a_]+)=(%S*)(.*)$")
    if not key then
      break
    end
    if key == "kind" then
      out.kind = value
    elseif key == "content" then
      out.content = YES[value:lower()] == true
    elseif key == "layer" then
      if value ~= "user" and value ~= "project" then
        error("a template is saved in the layer `user` or `project`", 0)
      end
      out.layer = value as store.Writable
    else
      error(string.format("`%s=`: the words are kind=, content= and layer=", key), 0)
    end
    rest = after
  end
  local name = rest:gsub("^%s+", ""):gsub("%s+$", "")
  out.name = name ~= "" and name or nil
  return out
end

--- The view that has the focus.
local function view(): string
  return ui.focused
end

--- True when the kind of `e` is made in the view `name`.
local function made_in(e: Entry, name: string): boolean
  local spec = templates.kinds:get(e.kind)
  if not spec or not spec.make then
    return false
  end
  if not spec.views or not name then
    return true
  end
  for _, v in ipairs(spec.views) do
    if v == name then
      return true
    end
  end
  return false
end

--- The line of a template in a list: its kind, name and origin, and what
--- an absent kind needs.
local function line_of(e: Entry): string
  local where = e.generated ~= nil and (e.origin .. ", made for here") or e.origin
  local text = string.format("%-8s %-24s %s", e.kind, e.name, where)
  if e.state == "absent" then
    text = text .. (e.by and string.format("  (needs the extension %s)", e.by) or "  (no kind)")
  end
  return text
end

--- The lines that the picker shows beside a template: its file.
local function preview(e: Entry): {string}
  if e.state == "absent" then
    return {templates.absent_reason(e)}
  end
  local text: string
  if e.generated ~= nil then
    text = templates.encode(e.kind, e.name, e.generated)
  else
    text = store.read(e.template) or ""
  end
  local lines: {string} = {}
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    lines[#lines + 1] = line
  end
  return lines
end

--- Choose a template among `items`, and call `done` with it.
local function choose(items: {Entry}, empty: string, done: function(e: Entry))
  if #items == 0 then
    return notify(empty, "warn")
  end
  pick.open(
    {
      title = "Templates",
      items = items,
      format = line_of,
      primary = function(e: Entry): string return e.name end,
      preview = function(e: Entry): {string | contracts.PageLine}
        return preview(e) as {string | contracts.PageLine}
      end,
      on_choose = done,
    } as contracts.PickSource<Entry>
  )
end

local function insert(e: Entry)
  api.undo_label(nil)
  api.undo_label(":template.insert " .. e.name)
  local ok, made = pcall(templates.insert, e, templates.here(view())) as (boolean, contracts.TemplateMade)
  if not ok then
    return notify(clean(tostring(made)), "error")
  end
  if made.part then
    cursor.set_part(made.part)
  end
  notify(made.message)
end

--- The templates that the focused view can make, of `kind` when given.
local function insertable(kind: string): {Entry}
  local out: {Entry} = {}
  for _, e in ipairs(templates.list(kind)) do
    if made_in(e, view()) or (kind and e.state == "absent") then
      out[#out + 1] = e
    end
  end
  return out
end

--- Ask for a name, starting from `start`, and call `done` with it.
local function named(given: string, start: string, done: function(name: string))
  if given then
    return done(given)
  end
  ui.input(
    {prompt = "Template name: ", text = start},
    function(text: string)
      if text and text:match("%S") then
        return done((text:gsub("^%s+", ""):gsub("%s+$", "")))
      end
      notify("no name given: nothing saved", "warn")
    end
  )
end

local function save(w: Words)
  local kind = w.kind or "part"
  local at = templates.here(view())
  local part = at.part and objects.part(at.part)
  named(
    w.name,
    part and (kind == "rack" and part.name .. " rack" or part.name) or "",
    function(name: string)
      local ok, kept = pcall(templates.file_name, name) as (boolean, string)
      if not ok then
        return notify(clean(kept), "warn")
      end
      local function go(replace: boolean)
        local done, t = pcall(
          templates.save, kind, name, {at = at, content = w.content, layer = w.layer, replace = replace}
        ) as (boolean, store.Template)
        if not done then
          return notify(clean(tostring(t)), "error")
        end
        local where = t.layer == "project" and "in the project" or shown(t.path)
        notify(
          string.format("%s template “%s” saved (%s)", kind, kept, where)
            .. (kept ~= name and " (a file name cannot hold some of the characters)" or "")
        )
      end
      local there = templates.find(kind, kept)
      if not there or there.name ~= kept or there.layer ~= (w.layer or "user") then
        return go(false)
      end
      ui.input(
        {prompt = string.format("there is a template “%s”: replace it? (y/n) ", kept)},
        function(answer: string)
          if answer and answer:lower():match("^%s*y") then
            return go(true)
          end
          notify("nothing saved: the template “" .. kept .. "” stays as it was")
        end
      )
    end
  )
end

--- Run `fn` with the words of the command line, or say what is wrong.
local function with_words(fn: function(w: Words)): function(ctx: command.Context)
  return function(ctx: command.Context)
    local ok, w = pcall(words_of, ctx.args[1] as string) as (boolean, Words)
    if not ok then
      return notify(clean(tostring(w)), "error")
    end
    fn(w)
  end
end

--- The template that a name gives, or a message when there is none.
local function by_name(w: Words): Entry
  local e = templates.find(w.kind, w.name, templates.here(view()))
  if not e then
    notify("no template `" .. w.name .. "`", "warn")
  end
  return e
end

local function names(): {string}
  local out: {string} = {}
  for i, e in ipairs(templates.list()) do
    out[i] = e.name
  end
  return out
end

command(
  "template",
  function()
    local items = templates.list()
    if #items == 0 then
      return notify("no templates yet, in " .. shown(store.user_dir()))
    end
    local lines: {string} = {}
    for i, e in ipairs(items) do
      lines[i] = line_of(e)
    end
    notify(table.concat(lines, "\n"))
  end,
  {desc = "List the templates of each kind, with the layer that each comes from"}
)

command(
  "template.save",
  with_words(save),
  {
    desc = "Save the part at the cursor as a template: `template.save Lead vocal`, `kind=rack` its devices, `content=yes` its clips too, `layer=project` into the project",
    raw = true,
  }
)

command(
  "template.insert",
  with_words(
    function(w: Words)
      if w.name then
        local e = by_name(w)
        if e then
          insert(e)
        end
        return
      end
      choose(insertable(w.kind), "no templates to insert here: `:template.save` saves the part", insert)
    end
  ),
  {
    desc = "Make a copy of a template here: a part below the cursor part, a rack on the end of its devices. `template.insert Lead vocal`; alone, choose from a list",
    raw = true,
    complete = names,
  }
)

command(
  "template.keep",
  with_words(
    function(w: Words)
      local function keep(e: Entry)
        local ok, t = pcall(templates.keep, e, w.layer) as (boolean, store.Template)
        if not ok then
          return notify(clean(tostring(t)), "error")
        end
        notify(
          string.format(
            "%s template “%s” kept as your own (%s)",
            e.kind,
            e.name,
            t.layer == "project" and "in the project" or shown(t.path)
          )
        )
      end
      if w.name then
        local e = by_name(w)
        if e then
          keep(e)
        end
        return
      end
      choose(templates.list(w.kind), "no templates", keep)
    end
  ),
  {
    desc = "Save a template of paw, of an extension or of the project as one of your own: `template.keep stems`",
    raw = true,
    complete = names,
  }
)

command(
  "template.delete",
  with_words(
    function(w: Words)
      local function delete(e: Entry)
        local ok, err = pcall(templates.delete, e) as (boolean, string)
        if not ok then
          return notify(clean(err), "error")
        end
        notify(string.format("%s template “%s” deleted", e.kind, e.name))
      end
      if w.name then
        local e = by_name(w)
        if e then
          delete(e)
        end
        return
      end
      choose(templates.list(w.kind), "no templates", delete)
    end
  ),
  {desc = "Delete a template of your own or of the project: `template.delete Lead vocal`", raw = true, complete = names}
)

keymap.group("<localleader>T", "templates", {view = "arrange"})
keymap.set("<localleader>Ti", "template.insert", {view = "arrange", desc = "Make a copy of a template here"})
keymap.set("<localleader>Ts", "template.save", {view = "arrange", desc = "Save the part or group as a template"})
keymap.set(
  "<localleader>Tr", "template.save kind=rack", {view = "arrange", desc = "Save the part's devices as a rack template"}
)

return M
