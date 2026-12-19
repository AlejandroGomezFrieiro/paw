--- Racks in the devices view (paw/views/devices.tl): rack templates of
--- the store (paw/templates.tl, the kind `rack` of
--- paw/template_kinds.tl) saved from the node at the cursor and loaded
--- after it, as a copy or linked.
---
--- - `:rack.save`, `:rack.load` and `:rack.link` save and add templates;
---   `\Rs`, `\Ri` and `\Rl` are their keys.
--- - `:rack.update` (`\Rp`), `:rack.reset` (`\Rr`) and `:rack.unlink`
---   (`\Ru`) act on the rack at the cursor.
--- - `:chain.copy` and `:chain.link` copy or link that rack to another part.
--- - The picker of `a` lists the rack templates and the presets with the
---   devices (`M.extras`), with a preview of each rack.
--- - When a template names keys, a form shows the part that fills each.
---   A key that no part fills is a diagnostic until `gS` sets it.
---
--- Each command is one undo step and says what it did.
local address = require("paw.address")
local api = require("paw.api")
local messages = require("paw.messages")
local commands = require("paw.commands")
local diagnostic = require("paw.diagnostic")
local ui = require("paw.ui")
local util = require("paw.util")
local devices = require("paw.views.devices")
local part_names = require("paw.part_names")
local rack_keys = require("paw.rack_keys")
local store = require("paw.store")
local template_kinds = require("paw.template_kinds")
local templates = require("paw.templates")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local type types = require("paw.types")
local type contracts = require("paw.contracts")

local type Entry = templates.Entry
local type Place = devices.Place

local view = devices.view

--- A preset of a device as the picker lists it.
local record Preset
  kind: string
  name: string
  device: string
  user: boolean
  params: {string: number | string}
end

--- An item that the picker of `a` lists besides the devices: a rack
--- template or a preset.
local record Extra is contracts.PickInfo
  template: Entry
  preset: Preset
end

local record M
  type Extra = Extra
  --- Whether `item` of the picker of `a` is one of `extras`.
  is_extra: function(item: contracts.PickInfo): boolean
end

local function owner(): types.ChainOwner
  return {part = view:part_id()}
end

--- Run `fn` as the undo step `label`, and say its message or its error.
local function step(label: string, fn: function(): string)
  api.undo_label(nil)
  api.undo_label(label)
  local ok, message = pcall(fn) as (boolean, string)
  paw.notify(messages.reason(tostring(message)), not ok and "error" or nil)
end

--- True when `s` is a rack: a split of the kind `chain` with one branch.
local function is_rack(s: types.ChainSplit): boolean
  return s ~= nil and s.kind == "chain" and #s.branches == 1
end

--- The innermost rack of `split`, or of the splits in it, that is the
--- node `id` or holds it. `outer` is the rack that holds `split`.
local function rack_of(split: types.ChainSplit, id: integer, outer: types.ChainSplit): types.ChainSplit
  local rack = is_rack(split) and split or outer
  if split.id == id then
    return rack
  end
  for _, branch in ipairs(split.branches) do
    for _, node in ipairs(branch.nodes) do
      if node.device == id then
        return rack
      end
      local found = node.split and rack_of(node.split, id, rack)
      if found then
        return found
      end
    end
  end
  return nil
end

--- The part of the focused window when it shows the part graph of one part
--- as text (`paw://part/<name>/devices`), and the id that the line at its
--- cursor names.
local function text_here(): integer, integer
  local textbuf = require("paw.textbuf")
  local _, buf, text, cursor = textbuf.here()
  local part = buf and require("paw.graph_text").part_of_buffer(buf.name)
  if not part then
    return nil
  end
  return part, tonumber(text:line(cursor.row):match("#(%d+)")) as integer
end

--- The rack at the cursor and its part: the node at the cursor when it is
--- a rack, else the innermost rack that holds it. In the text of a part
--- graph, the node is the one that the line at the cursor names. No rack
--- when none does.
local function rack_here(): types.ChainSplit, integer
  local part, id = text_here()
  if part then
    local chain = id and api.chain_get({part = part})
    return chain and rack_of(chain.root, id, nil), part
  end
  local place = view:node()
  local places = view:places()
  while place do
    if is_rack(place.chain_split) then
      return place.chain_split, view:part_id()
    end
    place = place.split and places[place.split]
  end
  return nil, view:part_id()
end

--- The place after the node at the cursor, where `a` adds.
local function place_after(place: Place): types.ChainPlace
  if not place then
    return nil
  elseif place.node.kind == "split" and not place.chain_split then
    return {branch = place.node.id, index = 1}
  end
  return {after = place.node.id}
end

--- Where a template is saved from or made in the devices view: the part
--- of the view, the split at the cursor, and the place after the cursor.
local function here(place?: types.ChainPlace): contracts.TemplateAt
  local at = templates.here("devices")
  local node = view:node()
  at.part = view:part_id()
  at.node = node and node.chain_split and node.node.id or nil
  at.place = place or place_after(node)
  return at
end

--- The lines of a template text, after the header and before `checks`.
local function body_of(e: Entry): {string}
  return template_kinds.rack_body(templates.read(e) as string)
end

--- The value of the check `latency` of a rack template, in words, or nil.
local function latency_of(text: string): string
  local limit = text:match("\n%s*latency%s*<=%s*([%d%.]+%s*ms)")
  return limit and ("at most " .. limit:gsub("%s", "") .. ", by its checks")
end

--- The names of the macros of the lines `body`.
local function macros_of(body: {string}): {string}
  local out: {string} = {}
  for _, line in ipairs(body) do
    local name = line:match('^%s*macro%s+"(.-)"')
    if name then
      out[#out + 1] = name
    end
  end
  return out
end

--- The keys of the lines `body` in words, with the part that would fill
--- each.
local function keys_words(body: {string}): string
  local _, names = rack_keys.wanted(body)
  if #names == 0 then
    return "none to fill"
  end
  local out: {string} = {}
  for _, key in ipairs(rack_keys.fill(names, nil, view:part_id())) do
    out[#out + 1] = key.part and string.format("%s ▸ %s (%s)", key.name, api.part_get(key.part).name, key.why)
      or string.format("%s ▸ none (%s)", key.name, key.why)
  end
  return table.concat(out, ", ")
end

--- What the preview of the picker shows of the rack template `e`: its
--- outline, macros, keys, what it adds and whether it links.
local function preview_rack(e: Entry, width: integer): {string | contracts.PageLine}
  local ok, text = pcall(templates.read, e) as (boolean, string)
  if not ok then
    return {messages.reason(tostring(text))}
  end
  local body = template_kinds.rack_body(text)
  local wanted = rack_keys.wanted(body)
  local count = rack_keys.count(body)
  local macros = macros_of(body)
  local linked = templates.definition("rack", e.name) ~= nil
  local lines: {string | contracts.PageLine} = {
    {text = string.format("▣ %s    rack · %s", e.name, e.origin), style = "Title"},
    "Loads    " .. (linked and "a copy; <C-l> links it to the song's definition" or "a copy; <C-l> adds it linked"),
    string.format("Adds     %d device%s", count, count == 1 and "" or "s"),
    "Macros   " .. (#macros > 0 and table.concat(macros, ", ") or "none"),
    "Keys     " .. keys_words(body),
    "Latency  " .. (latency_of(text) or "not checked"),
    "CPU      shown once it plays",
  }
  if #wanted > 0 then
    lines[#lines + 1] = {text = "A form shows the keys before it loads", style = "Dim"}
  end
  lines[#lines + 1] = ""
  for _, line in ipairs(body) do
    lines[#lines + 1] = util.fit((line:gsub("%s*%-%-.*$", "")), math.max(8, (width or 60) - 1))
  end
  return lines
end

local FOOTER = "<CR> keeps them · <Tab> next · <C-n> <C-p> other parts · <Esc>: no keys"

--- The float that shows the keys of a template before it loads.
local record Form is contracts.View
  keys: {rack_keys.Key}
  row: integer
  done: function(chosen: {string: string})
end
local form: Form = {modal = true, focusable = true, window = false, keys = {}, row = 1}
paw.seats.fields(
  "rack.keys", form as {string: util.Data}, {"keys", "row", "done"}, {keys = {}, row = 1} as {string: util.Data}
)

--- The line of the key `key` in the form.
local function key_line(key: rack_keys.Key): string
  local part = key.part and api.part_get(key.part).name or "none"
  return string.format("%-10s ▸ %-20s %s", key.name, part, key.why)
end

function form:render(canvas: contracts.Buf, _: contracts.RenderContext)
  for i, key in ipairs(self.keys) do
    canvas:text(1, i - 1, util.fit(key_line(key), canvas.width - 2), i == self.row and "Visual" or "Normal")
  end
  canvas:fill(0, canvas.height - 1, canvas.width, 1, " ", "FloatFooter")
  canvas:text(1, canvas.height - 1, util.fit(FOOTER, canvas.width - 2), "FloatFooter")
end

--- Give the key at the row the part `step` places after its part in the
--- list of parts, with none between the last and the first.
local function other_part(step_by: integer)
  local key = form.keys[form.row]
  local list = api.part_list({all = true})
  local at = 0
  for i, id in ipairs(list) do
    if id == key.part then
      at = i
    end
  end
  at = (at + step_by) % (#list + 1)
  key.part = list[at]
  key.why = key.part and "chosen" or "left empty"
end

--- Close the form and load with the parts of the keys, or with none.
local function finish(keep: boolean)
  local done, chosen = form.done, {}
  for _, key in ipairs(form.keys) do
    chosen[key.name] = keep and key.part and api.part_get(key.part).name or ""
  end
  form.keys, form.done = {}, nil
  paw.ui.close()
  if done then
    done(chosen)
  end
end

function form:on_key(key: string): boolean
  if key == "<CR>" then
    finish(true)
  elseif key == "<Esc>" or key == "<C-c>" then
    finish(false)
  elseif key == "<Tab>" or key == "j" or key == "<Down>" then
    self.row = self.row % #self.keys + 1
  elseif key == "<S-Tab>" or key == "k" or key == "<Up>" then
    self.row = (self.row - 2) % #self.keys + 1
  elseif key == "<C-n>" then
    other_part(1)
  elseif key == "<C-p>" then
    other_part(-1)
  end
  return true
end

paw.ui.view("rack.keys", form)

--- Show the keys that the lines `body` of the template `name` need, and
--- call `done` with the parts chosen. With no keys, call it at once.
local function ask_keys(name: string, body: {string}, done: function(chosen: {string: string}))
  local _, names = rack_keys.wanted(body)
  if #names == 0 then
    return done({})
  end
  form.keys, form.row, form.done = rack_keys.fill(names, nil, view:part_id()), 1, done
  local width = api.str_width(FOOTER) + 4
  for _, key in ipairs(form.keys) do
    width = math.max(width, api.str_width(key_line(key)) + 4)
  end
  paw.ui.open(
    "rack.keys",
    {
      title = string.format("%s needs %d key%s", name, #names, #names == 1 and "" or "s"),
      width = width,
      height = #names + 3,
    }
  )
end

--- Load the rack template `e` after the cursor (or at `place`): a copy, or
--- linked when `linked` is set. A template with keys asks for them first.
local function add_rack(e: Entry, linked: boolean, place?: types.ChainPlace)
  local at = here(place)
  if not at.part then
    return paw.notify("no part here", "warn")
  end
  local ok, body = pcall(body_of, e) as (boolean, {string})
  if not ok then
    return paw.notify(messages.reason(tostring(body)), "error")
  end
  ask_keys(
    e.name,
    body,
    function(chosen: {string: string})
      at.keys = chosen
      step(
        (linked and ":rack.link " or ":rack.load ") .. e.name,
        function(): string
          local made = linked and templates.link(e, at) or templates.insert(e, at)
          return made.message
        end
      )
    end
  )
end

--- The rack templates, nearer layer first.
local function rack_list(): {Entry}
  return templates.list("rack", here())
end

--- The line of a rack template in a list: its name, kind, origin and count of devices.
local function rack_line(e: Entry): string
  local ok, body = pcall(body_of, e) as (boolean, {string})
  local count = ok and rack_keys.count(body) or 0
  return string.format("▣ %-26s rack  %-8s %d dev", e.name, e.origin, count)
end

--- Choose a rack template, and call `done` with it.
local function choose_rack(done: function(e: Entry))
  local list = rack_list()
  if #list == 0 then
    return paw.notify("no rack templates: `:rack.save` saves the rack at the cursor", "warn")
  end
  paw.pick.open(
    {
      title = "Rack templates",
      items = list,
      format = rack_line,
      primary = function(e: Entry): string return e.name end,
      preview = function(e: Entry, width: integer): {string | contracts.PageLine} return preview_rack(e, width) end,
      on_choose = done,
    } as contracts.PickSource<Entry>
  )
end

--- The rack template named `name` (a part of the name is enough when one
--- alone has it), or nil after a message.
local function rack_named(name: string): Entry
  local e = templates.find("rack", name, here())
  if not e then
    paw.notify("no rack template `" .. name .. "`", "warn")
  end
  return e
end

local function args_text(ctx: contracts.CommandContext): string
  local out: {string} = {}
  for i, a in ipairs(ctx.args or {}) do
    out[i] = tostring(a)
  end
  local text = table.concat(out, " "):gsub("^%s+", ""):gsub("%s+$", "")
  return text
end

local function rack_names(): {string}
  local out: {string} = {}
  for i, e in ipairs(templates.list("rack")) do
    out[i] = e.name
  end
  return out
end

--- Run `go` with the rack template that the command names, or one chosen.
local function with_template(ctx: contracts.CommandContext, go: function(e: Entry))
  local name = args_text(ctx)
  if name ~= "" then
    local e = rack_named(name)
    if e then
      go(e)
    end
    return
  end
  choose_rack(go)
end

--- The words of `:rack.save`: `layer=project`, then the name.
local function save_words(text: string): store.Writable, string
  local layer, rest = text:match("^layer=(%S+)%s*(.*)$")
  if layer and layer ~= "user" and layer ~= "project" then
    error("a template is saved in the layer `user` or `project`", 0)
  end
  return (layer or "user") as store.Writable, rest or text
end

--- Save the rack template `name` from `at` into `layer`.
local function save_as(at: contracts.TemplateAt, layer: store.Writable, name: string, replace: boolean)
  local done, t, kept = pcall(templates.save, "rack", name, {at = at, layer = layer, replace = replace})
    as (boolean, store.Template, string)
  if not done then
    local why = messages.reason(tostring(t))
    if why:match("^there is a") then
      why = string.format("there is a rack template %s: `:rack.save! %s` replaces it", name, name)
    end
    return paw.notify(why, "error")
  end
  local where = t.layer == "project" and "in the project" or util.tilde(t.path)
  paw.notify(string.format("rack template “%s” saved (%s)", kept, where))
end

--- `:rack.save`: with no name, ask for one, starting from the name of the
--- rack at the cursor.
local function save(ctx: contracts.CommandContext)
  local at = here()
  if not at.part then
    return paw.notify("no part here", "warn")
  end
  local ok, layer, name = pcall(save_words, args_text(ctx)) as (boolean, store.Writable, string)
  if not ok then
    return paw.notify(messages.reason(tostring(layer)), "error")
  end
  local replace = (ctx.name or ""):sub(-1) == "!"
  if name ~= "" then
    return save_as(at, layer, name, replace)
  end
  local split = at.node and view:places()[at.node].chain_split
  ui.input(
    {
      prompt = "Rack template name: ",
      text = split and (split.name or "") ~= "" and split.name or (api.part_get(at.part).name .. " rack"),
    },
    function(text: string)
      if text and text:match("%S") then
        return save_as(at, layer, (text:gsub("^%s+", ""):gsub("%s+$", "")), replace)
      end
      paw.notify("no name given: nothing saved", "warn")
    end
  )
end

--- The linked instance of a template that the split `split` of the part
--- `part` is, or nil.
local function instance_of(split: types.ChainSplit, part: integer): contracts.TemplateInstance
  for _, instance in ipairs(templates.instances({part = part})) do
    if instance.id == split.id then
      return instance
    end
  end
  return nil
end

--- Run `fn` with the rack at the cursor and its part, or say that there
--- is none.
local function with_rack(fn: function(split: types.ChainSplit, part: integer))
  local split, part = rack_here()
  if not split then
    return paw.notify("the cursor is in no rack", "warn")
  end
  fn(split, part)
end

--- `:rack.update`: a linked rack takes its template again from outside
--- the project; a copy takes the template of its name again.
local function update(split: types.ChainSplit, part: integer)
  local instance = instance_of(split, part)
  if instance then
    return step(
      ":rack.update " .. instance.name,
      function(): string
        local from, count = templates.pull("rack", instance.name)
        return string.format(
          "rack “%s” updated from %s: %d linked instance%s follow it",
          instance.name,
          from.origin,
          count,
          count == 1 and "" or "s"
        )
      end
    )
  end
  local e = split.name ~= "" and templates.find("rack", split.name, here())
  if not e or e.name ~= split.name then
    return paw.notify(
      string.format("no rack template is named “%s”: nothing to update it from", split.name), "warn"
    )
  end
  step(
    ":rack.update " .. e.name,
    function(): string
      local words = template_kinds.refill(part, split.id, templates.read(e) as string, here())
      return string.format("rack “%s” updated from %s: %s", e.name, e.origin, words)
    end
  )
end

local function reset(split: types.ChainSplit, part: integer)
  local instance = instance_of(split, part)
  if not instance then
    return paw.notify(string.format("“%s” is a copy: it has no overrides", split.name), "warn")
  end
  step(
    ":rack.reset " .. instance.name,
    function(): string
      local count = api.rack_reset(owner(), split.id)
      return string.format(
        "rack “%s”: %d override%s gone, it plays its definition", instance.name, count, count == 1 and "" or "s"
      )
    end
  )
end

local function unlink(split: types.ChainSplit, part: integer)
  local instance = instance_of(split, part)
  if not instance then
    return paw.notify(string.format("“%s” is a copy already: it follows no definition", split.name), "warn")
  end
  step(
    ":rack.unlink " .. instance.name,
    function(): string
      templates.unlink(instance)
      return string.format("rack “%s” unlinked: a plain copy now", instance.name)
    end
  )
end

--- The part named `name`, or nil after a message.
local function target_part(name: string, from: integer): integer
  if name == "" then
    paw.notify("give the part: `:chain.copy Bass`", "warn")
    return nil
  end
  local id, err = part_names.find(name)
  if not id then
    paw.notify(err, "warn")
  elseif id == from then
    paw.notify("the rack is on " .. name .. " already: give another part", "warn")
    return nil
  end
  return id
end

--- `:chain.copy {part}`: a copy of the rack at the cursor, or of the whole
--- chain when the cursor is in no rack, on the end of the chain of `part`.
local function copy_to(ctx: contracts.CommandContext)
  local split, part = rack_here()
  local target = target_part(args_text(ctx), part)
  if not target then
    return
  end
  local kind = templates.kinds:get("rack")
  local at = here()
  at.part, at.node = part, split and split.id or nil
  step(
    ":chain.copy " .. api.part_get(target).name,
    function(): string
      local text = kind.capture(at, {}) as string
      local made = kind.make(text as templates.Data, {part = target})
      return made.message
    end
  )
end

--- `:chain.link {part}`: the rack at the cursor becomes linked, when it is
--- not, and a linked instance of it goes on the end of the chain of `part`.
local function link_to(ctx: contracts.CommandContext)
  with_rack(
    function(split: types.ChainSplit, part: integer)
      local target = target_part(args_text(ctx), part)
      if not target then
        return
      end
      local name = split.name ~= "" and split.name or "Rack"
      step(
        ":chain.link " .. api.part_get(target).name,
        function(): string
          local from = here()
          from.part, from.node = part, split.id
          return templates.share("rack", name, from, {part = target}).message
        end
      )
    end
  )
end

local NAMESPACE = "rack.keys"
--- The devices that a load left waiting for a key, by id.
local waiting: {integer: boolean} = {}

--- What the diagnostics said last, so that a change that says the same
--- sends no event.
local last_said = ""

--- The diagnostics of the devices that wait for a key: those whose meta
--- names a key and that listen to no part.
local function publish()
  local list: {diagnostic.Published} = {}
  local ids: {integer} = {}
  for id in pairs(waiting) do
    ids[#ids + 1] = id
  end
  table.sort(ids)
  local said: {string} = {}
  for _, id in ipairs(ids) do
    local ok, d = pcall(api.device_get, id) as (boolean, types.Device)
    local name = ok and d and d.meta and (d.meta as {string: string})[rack_keys.META]
    if name and not d.sidechain then
      list[#list + 1] = {
        location = address.device(id),
        severity = "warning",
        message = string.format("%s listens to nothing: set the key %s (`gS`)", d.name or d.kind, name),
        source = "rack",
      }
      said[#said + 1] = id .. list[#list].message
    end
  end
  local now = table.concat(said, "\n")
  if now ~= last_said then
    last_said = now
    diagnostic.set(NAMESPACE, NAMESPACE, list)
  end
end

--- Note each device of the song that waits for a key.
local function scan()
  waiting = {}
  for _, part in ipairs(api.part_list({all = true})) do
    for _, id in ipairs(api.part_get(part).devices or {}) do
      local meta = api.device_get(id).meta
      if meta and (meta as {string: string})[rack_keys.META] then
        waiting[id] = true
      end
    end
  end
  publish()
end

events.on(kernel.project_loaded, function() scan() end)
events.on(
  kernel.device_changed,
  function(e: kernel.Item)
    if waiting[e.id] then
      publish()
    end
  end
)
events.on(
  kernel.device_added,
  function(e: kernel.Item)
    local ok, d = pcall(api.device_get, e.id) as (boolean, types.Device)
    if ok and d and d.meta and (d.meta as {string: string})[rack_keys.META] then
      waiting[e.id] = true
      publish()
    end
  end
)
events.on(kernel.device_removed, function() publish() end)

--- The rack templates and the presets of the devices, for the picker of `a`.
function M.extras(): {Extra}
  local out: {Extra} = {}
  for _, e in ipairs(rack_list()) do
    if e.state == "ready" then
      out[#out + 1] = {template = e}
    end
  end
  local names: {string: string} = {}
  for _, info in ipairs(api.device_types()) do
    names[info.kind] = info.name
  end
  local kinds: {string} = {}
  for kind in pairs(paw.fx.factory) do
    kinds[#kinds + 1] = kind
  end
  table.sort(kinds)
  for _, kind in ipairs(kinds) do
    for _, user in ipairs(paw.fx.user_presets(kind)) do
      out[#out + 1] = {preset = {kind = kind, name = user.name, device = names[kind] or kind, user = true}}
    end
    for _, p in ipairs(paw.fx.factory[kind]) do
      out[#out + 1] = {preset = {kind = kind, name = p.name, device = names[kind] or kind}}
    end
  end
  return out
end

M.is_extra = function(item: contracts.PickInfo): boolean
  local extra = item as Extra
  return extra.template ~= nil or extra.preset ~= nil
end

--- The line of an extra in the picker.
function M.format(item: Extra): string
  if item.template then
    return rack_line(item.template)
  end
  local p = item.preset
  return string.format("  %-40s preset %s", p.device .. ": " .. p.name, p.user and "user" or "built-in")
end

--- How well the typed text matches an extra, or nil when it does not
--- match: by the same rule as a device (`paw.fx.rank`), so that a rack whose
--- name is typed comes before a device whose line only holds its letters.
function M.rank(item: Extra, query: string, line: string): number
  if not query:match("%S") then
    return 0
  end
  local score = paw.pick.match(query, line)
  if not score then
    return nil
  end
  local name = item.template and item.template.name or item.preset.name
  return score + paw.fx.name_rank(name, query)
end

--- The preview of an extra in the picker.
function M.preview(item: Extra, width: integer): {string | contracts.PageLine}
  if item.template then
    return preview_rack(item.template, width)
  end
  local p = item.preset
  local lines: {string | contracts.PageLine} = {
    {text = p.device .. ": " .. p.name, style = "Title"},
    "",
    "Adds     a " .. p.device .. " with this preset",
    "Preset   " .. (p.user and "yours" or "built into paw"),
  }
  return lines
end

--- Add the extra `item` at `place` of the part of the view: a copy of a
--- rack, or linked when `linked` is set; a device with its preset.
function M.choose(item: Extra, place: types.ChainPlace, linked: boolean)
  if item.template then
    return add_rack(item.template, linked, place)
  elseif linked then
    return paw.notify("only a rack template links: Enter adds the preset", "warn")
  end
  local p = item.preset
  local part = paw.part(view:part_id())
  api.undo_label("add " .. p.device .. ": " .. p.name .. " to " .. part.name)
  local device = paw.fx.add(part, p.kind)
  local ok, err = pcall(paw.fx.load, device, p.name) as (boolean, string)
  if not ok then
    return paw.notify(messages.reason(err), "error")
  end
  paw.notify(string.format("added %s with the preset “%s” to %s", p.device, p.name, part.name))
end

paw.command(
  "rack.save",
  save,
  {
    desc = "Save the rack at the cursor (or the devices of the part) as a rack template: `rack.save Glue`, `layer=project` into the project; `rack.save!` replaces one",
    raw = true,
  }
)
commands.alias("rack.save!", "rack.save")
paw.command(
  "rack.load",
  function(ctx: contracts.CommandContext) with_template(ctx, function(e: Entry) add_rack(e, false) end) end,
  {
    desc = "Add a copy of a rack template after the cursor: `rack.load Glue`; alone, choose from a list",
    raw = true,
    complete = rack_names,
  }
)
paw.command(
  "rack.link",
  function(ctx: contracts.CommandContext) with_template(ctx, function(e: Entry) add_rack(e, true) end) end,
  {
    desc = "Add a linked rack of a template after the cursor: `rack.link Glue`; alone, choose from a list",
    raw = true,
    complete = rack_names,
  }
)
paw.command(
  "rack.update",
  function() with_rack(update) end,
  {desc = "Take the template of the rack at the cursor again: a linked rack and each other instance follow it"}
)
paw.command(
  "rack.reset",
  function() with_rack(reset) end,
  {desc = "Give the linked rack at the cursor each value of its definition"}
)
paw.command("rack.unlink", function() with_rack(unlink) end, {desc = "Make the linked rack at the cursor a plain copy"})
paw.command(
  "chain.copy",
  copy_to,
  {
    desc = "Copy the rack at the cursor, or the whole chain, onto the end of the chain of another part: `chain.copy Bass`",
    raw = true,
  }
)
paw.command(
  "chain.link",
  link_to,
  {desc = "Link the rack at the cursor, and add a linked instance of it to another part: `chain.link Bass`", raw = true}
)

paw.keymap.group("<localleader>R", "racks", {view = "devices"})
local function rmap(lhs: string, rhs: string, desc: string)
  paw.keymap.set(lhs, rhs, {view = "devices", desc = desc})
end
rmap("<localleader>Rs", "rack.save", "Save the rack at the cursor as a rack template")
rmap("<localleader>Ri", "rack.load", "Add a copy of a rack template after the cursor")
rmap("<localleader>Rl", "rack.link", "Add a linked rack of a template after the cursor")
rmap("<localleader>Rp", "rack.update", "Take the template of the rack at the cursor again")
rmap("<localleader>Rr", "rack.reset", "Give the linked rack its definition's values")
rmap("<localleader>Ru", "rack.unlink", "Make the linked rack a plain copy")

return M
