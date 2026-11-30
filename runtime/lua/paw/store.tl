--- The template store: one layout `templates/<kind>/<name>.<ending>` in four
--- layers. The nearer layer wins when two have a template of the same name.
---
---   project    templates/<kind>/ of the project folder, kept with the song
---              (`paw.api.section_get`); a write is one undo step
---   user       `paw.opt.templates_dir`, else $XDG_DATA_HOME/paw/templates,
---              then `<kind>/` (`paw.store.user_dir()`)
---   extension  templates/<kind>/ of each loaded extension, and the
---              templates that an extension gives with `paw.store.provide`
---   bundled    the templates that paw itself gives
---
---   paw.store.list("export")                      -- each template, nearer first
---   paw.store.find("export", "stems")             -- the one that wins
---   paw.store.read(template)                      -- its bytes
---   paw.store.write("export", "mine.json", text)  -- into the project
local api = require("paw.api")
local options = require("paw.options")
local registry = require("paw.registry")
local util = require("paw.util")
local type types = require("paw.types")

--- The layers of the store, from the nearest.
local enum Layer
  "project"
  "user"
  "extension"
  "bundled"
end

--- The layers that `paw.store.write` writes into.
local enum Writable
  "project"
  "user"
end

--- A template of one layer.
local record Template
  kind: string
  --- The name of the file without its ending: what a user types.
  name: string
  --- The name of the file: `mine.json`.
  file: string
  layer: Layer
  --- Where it comes from, in a word for a list: `project`, `user`, the
  --- name of the extension, or `paw`.
  origin: string
  --- The path of a file of the project in its folder (`templates/...`),
  --- the full path of a file of the user or of an extension, or nil for a
  --- template that `provide` gave.
  path: string
end

--- A template that `provide` gave: its bytes.
local record Provided
  kind: string
  file: string
  text: string
end

local record M
  type Layer = Layer
  type Writable = Writable
  type Template = Template
  --- The layers, from the nearest.
  layers: {Layer}
  --- The folders `templates/` of the extensions, by path. paw puts the
  --- one of each extension that it loads; it goes when the extension
  --- unloads.
  folders: registry.Registry<string>
  --- The templates given in code, by `<kind>/<file>`: paw's own are the
  --- bundled layer, and those of an extension are in its layer.
  provided: registry.Registry<Provided>
end

M.layers = {"project", "user", "extension", "bundled"}

M.folders = registry.new("template_folders", "folders of templates")
M.provided = registry.new("templates", "templates", {label = function(key: string): string return key end})

--- The order of each layer, from 1 for the nearest.
local RANK: {Layer: integer} = {}
for i, layer in ipairs(M.layers) do
  RANK[layer] = i
end

--- True when a text is the name of a kind or of a file of the store: one
--- name, so that no path leaves its folder.
local function plain(text: string): boolean
  return text ~= nil and text ~= "" and text ~= "." and text ~= ".." and not text:find("[/\\]")
end

local function check(kind: string, file?: string)
  if not plain(kind) then
    error(string.format("`%s`: a kind of template is one name", tostring(kind)), 3)
  end
  if file ~= nil and not plain(file) then
    error(string.format("`%s`: a template is a file name with no folder", tostring(file)), 3)
  end
end

local templates_dir = options.define("templates_dir", "")

--- The folder of the user's templates: `paw.opt.templates_dir` when it is
--- set, else `templates` in paw's data folder (`$XDG_DATA_HOME/paw`, else
--- `~/.local/share/paw`).
function M.user_dir(): string
  local dir = templates_dir:get()
  if dir ~= "" then
    return dir
  end
  return api.env().data_dir .. "/templates"
end

--- The name of a file without its ending.
local function stem(file: string): string
  return file:match("^(.+)%.[^.]*$") or file
end

local function template(kind: string, file: string, layer: Layer, origin: string, path: string): Template
  return {kind = kind, name = stem(file), file = file, layer = layer, origin = origin, path = path}
end

--- The files in the folder `dir`, sorted. None when it is not there.
local function files_in(dir: string): {string}
  local ok, entries = pcall(api.read_dir, dir) as (boolean, {types.DirEntry})
  local out: {string} = {}
  for _, entry in ipairs(ok and entries or {}) do
    if not entry.is_dir and plain(entry.name) then
      out[#out + 1] = entry.name
    end
  end
  table.sort(out)
  return out
end

local function project_layer(kind: string, out: {Template})
  local folder = "templates/" .. kind
  for _, path in ipairs(api.section_list(folder)) do
    local file = path:sub(#folder + 2)
    if plain(file) then
      out[#out + 1] = template(kind, file, "project", "project", path)
    end
  end
end

local function folder_layer(kind: string, dir: string, layer: Layer, origin: string, out: {Template})
  for _, file in ipairs(files_in(dir .. "/" .. kind)) do
    out[#out + 1] = template(kind, file, layer, origin, dir .. "/" .. kind .. "/" .. file)
  end
end

local function code_layer(kind: string, out: {Template})
  local keys: {string} = {}
  for key, given in pairs(M.provided:entries()) do
    if given.kind == kind then
      keys[#keys + 1] = key
    end
  end
  table.sort(keys)
  for _, key in ipairs(keys) do
    local owner = M.provided:owner(key)
    local given = M.provided:get(key)
    out[#out + 1] = template(kind, given.file, owner and "extension" or "bundled", owner or "paw", nil)
  end
end

--- Each template of `kind` in each layer, the nearer layer first, and in
--- a layer by origin and name. Two templates of one name are both in the
--- list: the first one wins. With `ending` (`json`), only the files that
--- end so.
function M.list(kind: string, ending?: string): {Template}
  check(kind)
  local out: {Template} = {}
  project_layer(kind, out)
  folder_layer(kind, M.user_dir(), "user", "user", out)
  local folders: {string} = {}
  for dir in pairs(M.folders:entries()) do
    folders[#folders + 1] = dir
  end
  table.sort(folders)
  for _, dir in ipairs(folders) do
    folder_layer(kind, dir, "extension", M.folders:owner(dir) or "extension", out)
  end
  code_layer(kind, out)
  if ending then
    local kept: {Template} = {}
    for _, t in ipairs(out) do
      if t.file:sub(-#ending - 1) == "." .. ending then
        kept[#kept + 1] = t
      end
    end
    out = kept
  end
  table.sort(
    out,
    function(a: Template, b: Template): boolean
      if a.layer ~= b.layer then
        return RANK[a.layer] < RANK[b.layer]
      elseif a.origin ~= b.origin then
        return a.origin < b.origin
      end
      return a.file < b.file
    end
  )
  return out
end

--- The folders in the folder `dir`, as names of kinds. None when it is
--- not there.
local function kinds_in(dir: string, out: {string: boolean})
  local ok, entries = pcall(api.read_dir, dir) as (boolean, {types.DirEntry})
  for _, entry in ipairs(ok and entries or {}) do
    if entry.is_dir and plain(entry.name) then
      out[entry.name] = true
    end
  end
end

--- The kinds that a layer has a template of, sorted: also the kinds that
--- no loaded extension defines.
function M.kinds(): {string}
  local found: {string: boolean} = {}
  for _, path in ipairs(api.section_list("templates")) do
    local kind = path:match("^templates/([^/]+)/")
    if kind and plain(kind) then
      found[kind] = true
    end
  end
  kinds_in(M.user_dir(), found)
  for dir in pairs(M.folders:entries()) do
    kinds_in(dir, found)
  end
  for _, given in pairs(M.provided:entries()) do
    found[given.kind] = true
  end
  local out: {string} = {}
  for kind in pairs(found) do
    out[#out + 1] = kind
  end
  table.sort(out)
  return out
end

--- The template of `kind` named `name` (the file without its ending) that
--- wins: the one of the nearest layer. With `after`, only the layers after
--- that one: a template of the project can name the one under it. Nil when
--- there is none.
function M.find(kind: string, name: string, ending?: string, after?: Layer): Template
  local floor = after and RANK[after] or 0
  for _, t in ipairs(M.list(kind, ending)) do
    if t.name == name and RANK[t.layer] > floor then
      return t
    end
  end
  return nil
end

--- The bytes of a template, or nil and the reason when they cannot be read.
function M.read(t: Template): string, string
  if t.layer == "project" then
    local text = api.section_get(t.path)
    return text, text == nil and (t.path .. ": the project has no such template") or nil
  elseif t.path == nil then
    local given = M.provided:get(t.kind .. "/" .. t.file)
    return given and given.text, given == nil and (t.kind .. "/" .. t.file .. ": no such template") or nil
  end
  local file, err = io.open(t.path, "rb")
  if not file then
    return nil, err
  end
  local text = file:read("*a")
  file:close()
  return text
end

--- Write `text` as the template `file` of `kind`, into the project (the
--- default: one undo step, saved with the song) or into the user's folder.
--- Gives the template.
function M.write(kind: string, file: string, text: string, layer?: Writable): Template
  check(kind, file)
  if (layer or "project") == "project" then
    local path = "templates/" .. kind .. "/" .. file
    api.section_set(path, text)
    return template(kind, file, "project", "project", path)
  end
  local dir = M.user_dir() .. "/" .. kind
  api.fs_mkdir(dir)
  local ok, err = util.write_file(dir .. "/" .. file, text)
  if not ok then
    error(string.format("cannot write the template %s/%s: %s", kind, file, err), 2)
  end
  return template(kind, file, "user", "user", dir .. "/" .. file)
end

--- Take the template `file` of `kind` out of the project, as one undo
--- step. A save moves its file to `unused/`.
function M.remove(kind: string, file: string)
  check(kind, file)
  api.section_set("templates/" .. kind .. "/" .. file, nil)
end

--- Give the template `file` of `kind` in code. From an extension, it is a
--- template of the extension's layer, and it goes when the extension
--- unloads; from paw, a template of the bundled layer.
function M.provide(kind: string, file: string, text: string)
  check(kind, file)
  M.provided:put(kind .. "/" .. file, {kind = kind, file = file, text = text})
end

--- Look in `dir` (a folder with a folder for each kind) for the
--- templates of the calling extension. paw does it for the `templates`
--- folder of each extension that it loads.
function M.add_folder(dir: string)
  M.folders:put(dir, dir)
end

return M
