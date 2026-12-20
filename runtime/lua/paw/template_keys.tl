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
local util = require("paw.util")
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

--- The part that the focused window shows alone: the part of a buffer of
--- a part graph (`paw://part/<name>/devices`), or nil. Its templates are
--- the ones at the cursor, not those of the part of the arrange cursor.
local function part_of_window(): integer
  local textbuf = require("paw.textbuf")
  local _, buf = textbuf.here()
  return buf and require("paw.graph_text").part_of_buffer(buf.name)
end

--- Where the cursor is for templates: the place of `paw.templates.here`,
--- on the part of the focused window when it shows one part alone.
local function here(): contracts.TemplateAt
  local at = templates.here(view())
  local part = part_of_window()
  if part then
    at.part, at.index, at.lane = part, nil, nil
  end
  return at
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
  local ok, made = pcall(templates.insert, e, here()) as (boolean, contracts.TemplateMade)
  if not ok then
    return notify(messages.reason(tostring(made)), "error")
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
  local at = here()
  local part = at.part and objects.part(at.part)
  named(
    w.name,
    part and (kind == "rack" and part.name .. " rack" or part.name) or "",
    function(name: string)
      local ok, kept = pcall(templates.file_name, name) as (boolean, string)
      if not ok then
        return notify(messages.reason(kept), "warn")
      end
      local function go(replace: boolean)
        local done, t = pcall(
          templates.save, kind, name, {at = at, content = w.content, layer = w.layer, replace = replace}
        ) as (boolean, store.Template)
        if not done then
          return notify(messages.reason(tostring(t)), "error")
        end
        local where = t.layer == "project" and "in the project" or util.tilde(t.path)
        local shadowed = t.layer == "user" and templates.definition(kind, kept) ~= nil
        notify(
          string.format("%s template “%s” saved (%s)", kind, kept, where)
            .. (kept ~= name and " (a file name cannot hold some of the characters)" or "")
            .. (shadowed and "; the project's template of that name comes first in this song" or "")
        )
      end
      local there = templates.find(kind, kept)
      if not there or there.name ~= kept or there.layer ~= (w.layer or "user") then
        return go(false)
      end
      ui.ask(
        string.format("there is a template “%s”: replace it?", kept),
        {{key = "y", does = "replaces it"}, {key = "n", does = "keeps it"}},
        function(key: string)
          if key == "y" then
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
      return notify(messages.reason(tostring(w)), "error")
    end
    fn(w)
  end
end

--- The template that a name gives, or a message when there is none.
local function by_name(w: Words): Entry
  local e = templates.find(w.kind, w.name, here())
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
      return notify("no templates yet, in " .. util.tilde(store.user_dir()))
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
          return notify(messages.reason(tostring(t)), "error")
        end
        notify(
          string.format(
            "%s template “%s” kept as your own (%s)",
            e.kind,
            e.name,
            t.layer == "project" and "in the project" or util.tilde(t.path)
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
          return notify(messages.reason(err), "error")
        end
        notify(string.format("%s template “%s” deleted", e.kind, e.name))
      end
      if w.name then
        for _, e in ipairs(templates.list(w.kind, here())) do
          if e.name == w.name then
            return delete(e)
          end
        end
        return notify("no template `" .. w.name .. "`: give its whole name to delete it", "warn")
      end
      choose(templates.list(w.kind), "no templates", delete)
    end
  ),
  {desc = "Delete a template of your own or of the project: `template.delete Lead vocal`", raw = true, complete = names}
)

--- The templates that the focused view can link, of `kind` when given.
local function linkable(kind: string): {Entry}
  local out: {Entry} = {}
  for _, e in ipairs(insertable(kind)) do
    local spec = templates.kinds:get(e.kind)
    if spec and spec.link then
      out[#out + 1] = e
    end
  end
  return out
end

local function link(e: Entry)
  api.undo_label(nil)
  api.undo_label(":template.link " .. e.name)
  local ok, made = pcall(templates.link, e, here()) as (boolean, contracts.TemplateMade)
  if not ok then
    return notify(messages.reason(tostring(made)), "error")
  end
  if made.part then
    cursor.set_part(made.part)
  end
  notify(made.message)
end

--- The line of a linked instance in a list: its kind, its name and its
--- overrides.
local function instance_line(i: contracts.TemplateInstance): string
  return string.format(
    "%-8s %-24s %s", i.kind, i.name, #i.overrides == 0 and "no overrides" or table.concat(i.overrides, ", ")
  )
end

--- Choose a linked instance of a template at the cursor, and call `done`
--- with it. A part with one goes at once; a part with none says so.
local function with_instance(none: string, done: function(i: contracts.TemplateInstance))
  local at = here()
  local list = templates.instances(at)
  if #list == 0 then
    local part = at.part and objects.part(at.part)
    return notify(string.format(none, part and part.name or "the cursor"), "warn")
  elseif #list == 1 then
    return done(list[1])
  end
  pick.open(
    {
      title = "Linked templates",
      items = list,
      format = instance_line,
      primary = function(i: contracts.TemplateInstance): string return i.name end,
      on_choose = done,
    } as contracts.PickSource<contracts.TemplateInstance>
  )
end

--- Run `fn` as the undo step `label`, and say its message or its error.
local function step(label: string, fn: function(): string)
  api.undo_label(nil)
  api.undo_label(label)
  local ok, message = pcall(fn) as (boolean, string)
  notify(messages.reason(tostring(message)), not ok and "error" or nil)
end

local function count_text(n: integer): string
  return string.format("%d linked instance%s", n, n == 1 and "" or "s")
end

--- Pull the definition `name` of `kind` from its layer outside the project.
local function pull(kind: string, name: string)
  step(
    ":template.pull " .. name,
    function(): string
      local from, count = templates.pull(kind, name)
      return string.format(
        "%s template “%s” pulled from %s: %s follow it", kind, name, from.origin, count_text(count)
      )
    end
  )
end

command(
  "template.link",
  with_words(
    function(w: Words)
      if w.name then
        local e = by_name(w)
        if e then
          link(e)
        end
        return
      end
      choose(linkable(w.kind), "no templates to link here: `:template.save kind=rack` saves a rack", link)
    end
  ),
  {
    desc = "Add a linked instance of a template here, which follows its definition in the project: `template.link Glue`; alone, choose from a list",
    raw = true,
    complete = names,
  }
)

command(
  "template.unlink",
  function()
    with_instance(
      "“%s” has no linked template: it is a plain copy already",
      function(i: contracts.TemplateInstance)
        step(
          ":template.unlink " .. i.name,
          function(): string
            templates.unlink(i)
            return string.format("%s template “%s” unlinked: a plain copy now", i.kind, i.name)
          end
        )
      end
    )
  end,
  {desc = "Make the linked template at the cursor a plain copy, which keeps what it is and follows nothing"}
)

command(
  "template.update",
  function()
    with_instance(
      "“%s” has no linked template to update",
      function(i: contracts.TemplateInstance)
        step(
          ":template.update " .. i.name,
          function(): string
            templates.update(i)
            return string.format(
              "%s template “%s” is now as in “%s”: its other linked instances follow",
              i.kind,
              i.name,
              objects.part(i.part).name
            )
          end
        )
      end
    )
  end,
  {desc = "Make the definition of the linked template at the cursor what it is now: each other instance follows"}
)

command(
  "template.pull",
  with_words(
    function(w: Words)
      if w.name then
        return pull(w.kind or "rack", w.name)
      end
      with_instance(
        "“%s” has no linked template to pull", function(i: contracts.TemplateInstance) pull(i.kind, i.name) end
      )
    end
  ),
  {
    desc = "Take the template of a linked definition again from your templates or paw's: each linked instance follows and keeps its overrides. `template.pull Glue`; alone, the one at the cursor",
    raw = true,
    complete = names,
  }
)

keymap.group("<localleader>T", "templates", {view = "arrange"})
keymap.set("<localleader>Tl", "template.link", {view = "arrange", desc = "Add a linked instance of a template here"})
keymap.set("<localleader>Tu", "template.unlink", {view = "arrange", desc = "Make the linked template a plain copy"})
keymap.set(
  "<localleader>Tp", "template.pull", {view = "arrange", desc = "Take the linked template again from your templates"}
)
keymap.set("<localleader>Ti", "template.insert", {view = "arrange", desc = "Make a copy of a template here"})
keymap.set("<localleader>Ts", "template.save", {view = "arrange", desc = "Save the part or group as a template"})
keymap.set(
  "<localleader>Tr", "template.save kind=rack", {view = "arrange", desc = "Save the part's devices as a rack template"}
)

return M
