--- `paw.templates`: the kinds of template, and the templates of each kind
--- in the store (paw/store.tl). A kind captures a thing as data and makes
--- it again; the store keeps its files in four layers.
---
---   paw.templates.define("drums.kit", { capture = ..., make = ... })
---   paw.templates.list("part")                     -- each template, nearer layer first
---   paw.templates.save("part", "Lead vocal")       -- the part at the cursor, as a file of the user
---   paw.templates.insert(paw.templates.find("part", "Lead vocal"))
---
--- A template of a kind that no loaded extension defines is listed with
--- the extension that defines it (the first word of a kind `drums.kit`),
--- and paw does not make, save over or delete it.
local api = require("paw.api")
local messages = require("paw.messages")
local type contracts = require("paw.contracts")
local cursor = require("paw.cursor")
local kinds = require("paw.kinds")
local registry = require("paw.registry")
local store = require("paw.store")

--- The data of a template, of a shape that its kind alone knows.
local record Data
end

local type Kind = contracts.TemplateKind<Data>

--- A template of a kind that is defined is `ready`. One of a kind that
--- no loaded extension defines is `absent`: it is listed, not made.
local enum State
  "ready"
  "absent"
end

--- A template as `list` gives it.
local record Entry
  kind: string
  --- The name: the file without its ending.
  name: string
  layer: store.Layer
  --- Where it comes from: `project`, `user`, the name of an extension,
  --- or `paw`.
  origin: string
  state: State
  --- For an absent kind: the extension that defines it, or nil when the
  --- name of the kind does not say.
  by: string
  --- The file in the store, or nil for a template that `generate` gave.
  template: store.Template
  --- The data of a template that `generate` gave.
  generated: Data
end

--- The file of a template with paw's own form: its data as JSON.
local record Envelope
  version: integer
  kind: string
  name: string
  data: Data
end

--- Where a template is saved.
local record SaveOptions
  --- The thing to capture; the cursor's when nil.
  at: contracts.TemplateAt
  --- Keep what the thing holds, not only its shape.
  content: boolean
  --- `user` (the default) or `project`.
  layer: store.Writable
  --- Replace a template of the same name in that layer.
  replace: boolean
end

local record M
  type Data = Data
  type Kind = Kind
  type Entry = Entry
  type State = State
  type SaveOptions = SaveOptions
  --- The kinds by name, with the extension that defined each one.
  kinds: registry.Registry<Kind>
  --- The template of a file of the store, as `list` gives it.
  entry: function(t: store.Template): Entry
end

--- The fields of a kind that the kernel keeps (`paw.api.kinds_list`).
local function mirror(name: string, spec: Kind)
  kinds.mirror(
    "template", name, spec and {title = spec.title, version = spec.version, ending = spec.ending}, M.kinds:owner(name)
  )
end

M.kinds = registry.new(
  "template_kinds", "kinds of template", {changed = function(name: string, spec: Kind) mirror(name, spec) end}
)

local function define(name: string, spec: Kind): Kind
  local function check(ok: boolean, why: string)
    if not ok then
      error(string.format("template kind `%s`: %s", name, why), 4)
    end
  end
  check((spec.encode == nil) == (spec.decode == nil), "give `encode` and `decode` both, or neither for JSON")
  check(
    spec.version == nil or (math.type(spec.version) == "integer" and spec.version >= 1),
    "its version is a whole number from 1"
  )
  check(
    spec.ending == nil or (spec.ending as string):match("^[%w_-]+$") ~= nil,
    "its ending is one word, as `json` or `chain`"
  )
  spec.name = name
  spec.title = spec.title or name
  spec.version = spec.version or 1
  spec.ending = spec.ending or "json"
  kinds.put(M.kinds, name, spec)
  return spec
end

kinds.family(
  "template",
  {
    define = function(name: string, spec: contracts.Kind): contracts.Kind
      return define(name, spec as Kind) as contracts.Kind
    end,
    remove = function(name: string) M.kinds:remove(name) end,
    get = function(name: string): contracts.Kind return M.kinds:get(name) as contracts.Kind end,
    owner = function(name: string): string return M.kinds:owner(name) end,
  }
)

--- Define the kind of template `name` with `spec` (see
--- `contracts.TemplateKind`). An extension names its kinds
--- `<extension>.<word>`, so that paw can say which extension a template
--- of an absent kind needs. Gives the spec as completed.
function M.define<D>(name: string, spec: contracts.TemplateKind<D>): contracts.TemplateKind<D>
  return kinds.define("template", name, spec as contracts.Kind) as contracts.TemplateKind<D>
end

--- The place of the cursor: its part, and the place of that part.
function M.here(view?: string): contracts.TemplateAt
  return {part = cursor.part_id(), index = cursor.index(), view = view, lane = cursor.lane_id()}
end

--- The name that a template is kept under: `name` with each character
--- that a file name cannot hold made `_`. An error when nothing is left.
function M.file_name(name: string): string
  local text = tostring(name or ""):gsub('[/\\:%*%?"<>|%c]', "_"):gsub("^%s+", ""):gsub("%s+$", "")
  if text == "" then
    error("a template needs a name", 3)
  end
  return text
end

--- The extension that defines the kind `kind`: the first word of a name
--- with dots, or nil.
local function maker_of(kind: string): string
  return kind:match("^([^.]+)%.")
end

local function entry_of(t: store.Template): Entry
  local spec = M.kinds:get(t.kind)
  return {
    kind = t.kind,
    name = t.name,
    layer = t.layer,
    origin = t.origin,
    state = spec and "ready" or "absent",
    by = not spec and maker_of(t.kind) or nil,
    template = t,
  }
end

--- The entry of the template `t` of the store: its kind, name, layer
--- and whether paw can make it.
function M.entry(t: store.Template): Entry
  return entry_of(t)
end

--- The templates that the kind `name` generates for `at`, as entries of
--- the extension that defined it. A kind whose `generate` fails gives
--- none, and the log says why.
local function generated(name: string, spec: Kind, at: contracts.TemplateAt): {Entry}
  local out: {Entry} = {}
  if not spec.generate then
    return out
  end
  local ok, list = pcall(spec.generate, at) as (boolean, {contracts.TemplateGenerated<Data>})
  if not ok or type(list) ~= "table" then
    api.log(string.format("template kind `%s`: generate failed: %s", name, messages.reason(tostring(list))), "warn")
    return out
  end
  for _, given in ipairs(list) do
    out[#out + 1] = {
      kind = name,
      name = given.name,
      layer = "extension",
      origin = M.kinds:owner(name) or "paw",
      state = "ready",
      generated = given.data,
    }
  end
  return out
end

--- The templates of one kind: the files of each layer, nearer first, and
--- the generated ones with the extension's files.
local function list_kind(kind: string, at: contracts.TemplateAt): {Entry}
  local spec = M.kinds:get(kind)
  local out: {Entry} = {}
  local made = spec and generated(kind, spec, at) or {}
  for _, t in ipairs(store.list(kind, spec and spec.ending or nil)) do
    if t.layer == "bundled" and #made > 0 then
      for _, e in ipairs(made) do
        out[#out + 1] = e
      end
      made = {}
    end
    out[#out + 1] = entry_of(t)
  end
  for _, e in ipairs(made) do
    out[#out + 1] = e
  end
  return out
end

--- The names of the kinds: each kind that is defined, and each kind that
--- a layer of the store has a template of. Sorted.
function M.kind_names(): {string}
  local seen: {string: boolean} = {}
  local out: {string} = {}
  local function add(name: string)
    if not seen[name] then
      seen[name] = true
      out[#out + 1] = name
    end
  end
  for name in pairs(M.kinds:entries()) do
    add(name)
  end
  for _, name in ipairs(store.kinds()) do
    add(name)
  end
  table.sort(out)
  return out
end

--- Each template of `kind` (of every kind when nil): the files of each
--- layer, the nearer layer first, and the templates that the kinds
--- generate for `at` (the cursor's place when nil). By kind, then layer.
function M.list(kind?: string, at?: contracts.TemplateAt): {Entry}
  at = at or M.here()
  if kind then
    return list_kind(kind, at)
  end
  local out: {Entry} = {}
  for _, name in ipairs(M.kind_names()) do
    for _, e in ipairs(list_kind(name, at)) do
      out[#out + 1] = e
    end
  end
  return out
end

--- The template named `name` that wins: of `kind` (of any kind when nil),
--- in the nearest layer. When no name is the same, one that differs only in
--- its capitals is enough, or a part of a name if one template alone has it.
--- Nil when none.
function M.find(kind: string, name: string, at?: contracts.TemplateAt): Entry
  local list = M.list(kind, at)
  for _, e in ipairs(list) do
    if e.name == name then
      return e
    end
  end
  local found: Entry
  local want = tostring(name):lower()
  for _, e in ipairs(list) do
    if e.name:lower() == want then
      return e
    end
  end
  for _, e in ipairs(list) do
    if e.name:lower():find(want, 1, true) then
      if found and found.name ~= e.name then
        return nil
      end
      found = found or e
    end
  end
  return found
end

--- Why the template `e` cannot be made, saved over or deleted: its kind
--- is absent. Nil when it is ready.
function M.absent_reason(e: Entry): string
  if e.state == "ready" then
    return nil
  elseif e.by then
    return string.format(
      "the template %s is of the kind `%s` of the extension %s, which is not loaded: `:ext.load %s` makes it usable",
      e.name,
      e.kind,
      e.by,
      e.by
    )
  end
  return string.format("the template %s is of the kind `%s`, which nothing defines", e.name, e.kind)
end

local function ready_kind(e: Entry): Kind
  local why = M.absent_reason(e)
  if why then
    error(why, 0)
  end
  return M.kinds:get(e.kind)
end

--- The data of a template in paw's own form, and its version. Nil data
--- when the JSON holds none: the kind says what it wants.
local function from_envelope(text: string, where: string): Data, integer
  local decoded, reason = api.json_decode(text) as (Envelope, string)
  if decoded == nil and reason ~= nil then
    error(string.format("the template %s is not JSON: %s", where, tostring(reason)), 0)
  elseif type(decoded) ~= "table" then
    return nil, 1
  end
  return decoded.data, decoded.version or 1
end

--- Where a template is, in a message: the path of a file, or the kind
--- and the file of a template of paw or of the project.
local function where_of(t: store.Template): string
  if t.layer == "user" or t.layer == "extension" then
    return t.path or (t.kind .. "/" .. t.file)
  end
  return t.kind .. "/" .. t.file
end

--- The data of the template `e`, moved to the version of its kind. An
--- error when its kind is absent, when the file cannot be read, or when a
--- newer paw or extension wrote it.
function M.read(e: Entry): Data
  local spec = ready_kind(e)
  if e.generated ~= nil then
    return e.generated
  end
  local where = where_of(e.template)
  local text, err = store.read(e.template)
  if not text then
    error(string.format("the template %s cannot be read: %s", where, tostring(err)), 0)
  end
  local decode = spec.decode or function(t: string): Data, integer return from_envelope(t, where) end
  local ok, data, version = pcall(decode, text) as (boolean, Data, integer)
  if not ok then
    error(messages.reason(tostring(data)), 0)
  end
  version = version or 1
  if version > spec.version then
    error(string.format("the template %s is of version %d, newer than its kind (%d)", where, version, spec.version), 0)
  elseif version < spec.version and spec.migrate then
    data = spec.migrate(data, version)
  end
  return data
end

--- The text of a file of the kind `kind` that holds `data`: the kind's
--- own form, or paw's.
function M.encode(kind: string, name: string, data: Data): string
  local spec = M.kinds:get(kind)
  if spec.encode then
    return spec.encode(data, spec.version, name)
  end
  return api.json_encode({version = spec.version, kind = kind, name = name, data = data}, true) .. "\n"
end

--- The template of `layer` with the name `name` and the kind `kind`, or nil.
local function in_layer(kind: string, name: string, layer: store.Layer): store.Template
  for _, t in ipairs(store.list(kind)) do
    if t.layer == layer and t.name == name then
      return t
    end
  end
  return nil
end

--- Save `data` as the template `name` of `kind` in the user's folder or
--- in the project (one undo step). Gives the template, and the name that
--- it is kept under. An error when one of the name is there and
--- `replace` is not given, or when that one is of another form.
local function write(
  kind: string, name: string, data: Data, layer: store.Writable, replace: boolean
): store.Template, string
  local spec = M.kinds:get(kind)
  local kept = M.file_name(name)
  local there = in_layer(kind, kept, layer as store.Layer)
  if there and not replace then
    error(string.format("there is a %s template %s: replace it, or give another name", kind, kept), 0)
  end
  return store.write(kind, kept .. "." .. spec.ending, M.encode(kind, kept, data), layer), kept
end

--- Save the thing at `opts.at` (the cursor's) as the template `name` of
--- `kind`. Gives the template and the name that it is kept under.
function M.save(kind: string, name: string, opts?: SaveOptions): store.Template, string
  opts = opts or {}
  local spec = M.kinds:get(kind)
  if not spec then
    error(string.format("no kind of template `%s`", tostring(kind)), 0)
  elseif not spec.capture then
    error(string.format("a %s template is not saved from a place", spec.title), 0)
  end
  local data = spec.capture(opts.at or M.here(), {content = opts.content == true})
  return write(kind, name, data, opts.layer or "user", opts.replace)
end

--- Save the template `e` of another layer, or a generated one, as a
--- template of the user (or of `layer`). The bytes of a file stay as
--- they are.
function M.keep(e: Entry, layer?: store.Writable, replace?: boolean): store.Template, string
  ready_kind(e)
  layer = layer or "user"
  if e.generated ~= nil then
    return write(e.kind, e.name, e.generated, layer, replace)
  end
  if e.template.layer == layer as store.Layer then
    error(string.format("the template %s is in that layer already", e.name), 0)
  end
  if in_layer(e.kind, e.name, layer as store.Layer) and not replace then
    error(string.format("there is a %s template %s: replace it, or give another name", e.kind, e.name), 0)
  end
  local text, err = store.read(e.template)
  if not text then
    error(string.format("the template %s cannot be read: %s", e.name, tostring(err)), 0)
  end
  return store.write(e.kind, e.template.file, text, layer), e.name
end

--- Make the template `e` at `at` (the cursor's place when nil), in one
--- undo step. Gives what the kind made.
function M.insert(e: Entry, at?: contracts.TemplateAt): contracts.TemplateMade
  local spec = ready_kind(e)
  if not spec.make then
    error(string.format("a %s template is not made in place: its own command uses it", spec.title), 0)
  end
  return spec.make(M.read(e), at or M.here())
end

--- The kind `kind`, when it makes linked instances; else an error.
local function linking(kind: string): Kind
  local spec = M.kinds:get(kind)
  if not spec or not spec.link then
    error(string.format("a %s template is inserted as a copy: it has no linked form", spec and spec.title or kind), 0)
  end
  return spec
end

--- The definition of the linked templates `name` of `kind`: the template
--- of that name in the project layer, or nil.
function M.definition(kind: string, name: string): Entry
  local t = in_layer(kind, name, "project")
  return t and entry_of(t)
end

--- The template outside the project with the name of the definition
--- `name` of `kind`: the one of the nearest layer after the project, or
--- nil.
function M.source(kind: string, name: string): Entry
  local spec = M.kinds:get(kind)
  local t = store.find(kind, name, spec and spec.ending or nil, "project")
  return t and entry_of(t)
end

--- Make a linked instance of the template `e` at `at` (the cursor's place
--- when nil), in one undo step. The project keeps a copy of the template
--- as the definition, so that the song opens and plays without the
--- template. An instance of a name that the project has a definition of
--- follows that definition, and the message says so. The instance is
--- made first, so a template that cannot be made leaves no file.
function M.link(e: Entry, at?: contracts.TemplateAt): contracts.TemplateMade
  ready_kind(e)
  local spec = linking(e.kind)
  local name = M.file_name(e.name)
  local def = M.definition(e.kind, name)
  local held = spec.link.held(name)
  local data: Data
  if def then
    data = M.read(def)
  elseif held ~= nil then
    data = held
  else
    data = M.read(e)
  end
  local made = spec.link.make(data, at or M.here(), name)
  if not def then
    if held ~= nil then
      write(e.kind, name, held, "project", true)
    else
      M.keep(e, "project")
    end
  end
  if def or held ~= nil then
    made.message = made.message .. "; it uses the definition in the project"
  end
  return made
end

--- Share the thing at `from` (`from.node`) with the place `to`, in one
--- undo step: when it follows no definition, it becomes the first
--- instance of a new definition `name` of `kind`; then a linked instance
--- of its definition goes at `to`. It is the one path that links a
--- thing of the song, as `link` is for a template.
function M.share(
  kind: string, name: string, from: contracts.TemplateAt, to: contracts.TemplateAt
): contracts.TemplateMade
  local spec = linking(kind)
  local follows: contracts.TemplateInstance
  for _, instance in ipairs(spec.link.at(from)) do
    if instance.id == from.node then
      follows = instance
    end
  end
  if follows then
    name = follows.name
  elseif not spec.link.define then
    error(string.format("a %s template is not shared from the song", spec.title), 0)
  elseif spec.link.held(name) ~= nil then
    error(string.format("the song has a linked %s “%s” already: give this one another name", spec.title, name), 0)
  else
    spec.link.define(from, name)
  end
  local e: Entry = {kind = kind, name = name, layer = "project", origin = "project", state = "ready"}
  e.generated = spec.link.held(name)
  return M.link(e, to)
end

--- The linked instances of templates at `at` (the cursor's place when
--- nil), of each kind that links, by kind.
function M.instances(at?: contracts.TemplateAt): {contracts.TemplateInstance}
  at = at or M.here()
  local names: {string} = {}
  for name, spec in pairs(M.kinds:entries()) do
    if spec.link then
      names[#names + 1] = name
    end
  end
  table.sort(names)
  local out: {contracts.TemplateInstance} = {}
  for _, name in ipairs(names) do
    for _, instance in ipairs(M.kinds:get(name).link.at(at)) do
      instance.kind = name
      out[#out + 1] = instance
    end
  end
  return out
end

--- Copy the instance `instance` into its definition, in one undo step: each other instance follows it and keeps its
--- overrides. The template outside the project stays as it is.
function M.update(instance: contracts.TemplateInstance)
  local spec = linking(instance.kind)
  write(instance.kind, instance.name, spec.link.push(instance), "project", true)
end

--- Give the definition `name` of `kind` the bytes of the template of
--- that name outside the project, in one undo step: each instance
--- follows it and keeps its overrides. Gives that template and the count
--- of instances.
function M.pull(kind: string, name: string): Entry, integer
  local spec = linking(kind)
  local def = M.definition(kind, name)
  if not def then
    error(string.format("the project has no linked %s template %s", spec.title, name), 0)
  end
  local from = M.source(kind, name)
  if not from then
    error(
      string.format("the %s template %s is only in the project: there is no other one to take", spec.title, name), 0
    )
  end
  ready_kind(from)
  local text, err = store.read(from.template)
  if not text then
    error(string.format("the template %s cannot be read: %s", name, tostring(err)), 0)
  end
  local count = spec.link.pull(name, M.read(from))
  store.write(kind, def.template.file, text, "project")
  return from, count
end

--- Cut the link of the instance `instance`, in one undo step: it becomes
--- a plain copy that follows no definition. It keeps what it is now.
function M.unlink(instance: contracts.TemplateInstance)
  linking(instance.kind).link.unlink(instance)
end

--- What `K` says of the linked templates of the part `part`, a line each:
--- the kind and the name, where the definition is, and the overrides.
function M.describe(part: integer): {string}
  local lines: {string} = {}
  for _, instance in ipairs(M.instances({part = part})) do
    local from = M.source(instance.kind, instance.name)
    local overrides = #instance.overrides == 0 and "no overrides"
      or ("overrides " .. table.concat(instance.overrides, ", "))
    local where = "the definition is in the project"
    if not M.definition(instance.kind, instance.name) then
      where = "the project has no template of it"
    elseif from then
      where = where .. ", from " .. from.origin
    end
    lines[#lines + 1] = string.format(
      "linked  %s template “%s”: %s; %s", M.kinds:get(instance.kind).title, instance.name, where, overrides
    )
  end
  return lines
end

--- Delete the template `e`: a file of the user goes to the trash, and a
--- template of the project goes in one undo step (a save moves its file
--- to `unused/`). paw does not delete a template of paw or of
--- an extension, or one of an absent kind.
function M.delete(e: Entry)
  ready_kind(e)
  if e.layer == "project" then
    store.remove(e.kind, e.template.file)
  elseif e.layer == "user" then
    local ok, err = pcall(api.fs_trash, e.template.path) as (boolean, string)
    if not ok then
      error(string.format("the template %s cannot be deleted: %s", e.name, tostring(err)), 0)
    end
  else
    error(string.format("the template %s is %s's: paw does not delete it", e.name, e.origin), 0)
  end
end

return M
