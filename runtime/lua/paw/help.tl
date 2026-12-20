-- Help, as Vim's: the manual inside the program. docs/reference/help.md says how
-- it is used, docs/reference/lua-views.md how an extension ships help of its own.
--
--   :help                the contents
--   :help gU             a key        :help :s           a command
--   :help 'timebind'     an option    :help paw.qf       a Lua module
--   :help key-rule       a section    :helpgrep stretch  every line that says it
--
-- The pages are the Markdown under docs/ (the manual, by kind: tutorials,
-- how-to guides, reference and explanation, as docs/README.md lists them),
-- every extension's README.md and doc/*.md (bundled beside the program or in
-- the configuration, loaded or not), and what `paw.help.add` names, made into
-- text by paw/markdown.tl and shown in text buffers (`help://help.md`)
-- that cannot be changed. Their keys are the text buffers' own (motions,
-- `v`, `y`, `/`), with `Ctrl-]` (or `Enter`, or a double click) to follow
-- the link or look up the word under the cursor, `K` to look a word up,
-- `Ctrl-o` and `Ctrl-t` to go back.
--
-- Tags are made the first time help is asked for, from the outline of each
-- page that the build of paw made (see "Shipped pages"), else from a scan
-- of the page. A page is made into lines only when it is shown. The tags
-- come from the headings (the page's name for its title, the heading's
-- words joined by `-` below it, after the extension's name or `course-N` in
-- theirs), from `<!-- tags: a b -->` comments, and from every key, command
-- (`:s`), option (`'timebind'`), Lua name (`paw.qf.feed`) and address
-- (`paw://parts`) written as code: each at the first place it is described
-- (a table's first column, the start of a list item), else where it is
-- first named.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local util = require("paw.util")
local fs = require("paw.fs")
local md = require("paw.markdown")
local seats = require("paw.seats")
local events = require("paw.events")
local A = require("paw.address")
local options = require("paw.options")
local commands = require("paw.commands")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type KeymapModule = require("paw.keymap")
local type KeybarModule = require("paw.keybar")
local type QfModule = require("paw.qf")
local type TextbufModule = require("paw.textbuf")

--- A kind of page of the manual: its folder of docs/ and its heading.
local record Kind
  name: string
  title: string
end

--- A section of a page in the contents: its heading's words and tag.
local record Section
  text: string
  tag: string
end

--- A page of help: its file (`path`, written at `mtime`) or its text
--- (`text()`), its name (`help://name`), its tags (`aliases`, the first is
--- its title's), the start of the tags of its headings (`prefix`), and its
--- `group` (a kind of the manual, `extensions` or `added`). A page of an
--- extension has its name (`ext`) and folder (`dir`). Once scanned: its
--- title, the tag of each heading by its line, and its sections. Its lines
--- are not kept here (`M.page`).
local record Source
  path: string
  mtime: number
  text: function(): string
  name: string
  aliases: {string}
  prefix: string
  group: string
  manual: boolean
  lesson: integer
  rank: integer
  key: string
  keytable: boolean
  ext: string
  dir: string
  index: boolean
  readme: string
  title: string
  heading_tags: {integer: string}
  sections: {Section}
  loaded: boolean
  order: integer
end

--- A tag: a name for a place in a page (the line of the source, nil for
--- the top of the page), and how good a place it is for the name (`prio`,
--- lower first). `M.place` gives its row in the page.
local record Tag
  name: string
  source: Source
  line: integer
  prio: integer
end

--- What help knows: the pages, the tags by name and in a list, the pages
--- by name and by path, each extension's own tags, when the files were
--- looked at, and the places found by `mention` (and the names not found).
local record Index
  checked: number
  loaded: string
  signature: string
  sources: {Source}
  tags: {string: Tag}
  list: {Tag}
  by_name: {string: Source}
  by_path: {string: Source}
  ext_tags: {string: {string: Tag}}
  mentions: {string: Tag}
  unmentioned: {string: boolean}
end

--- What `paw.help.add` takes.
local record AddOptions
  tag: string
  ext: string
  dir: string
end

--- A place a tag jump came from, for `Ctrl-t`.
local record Place
  name: string
  row: integer
  col: integer
end

--- What is under the cursor of a help window: a link, code, or a word.
local record Here
  link: string
  code: string
  word: string
  source: Source
end

--- A line of a page as the kind of text buffer reads it.
local record HelpLine is contracts.TextItem
  text: string
end

--- What a line of help is read back as: nothing, as help is not changed.
local record NoFields
end

--- A key mapping (paw/keymap.tl).
local type Map = KeymapModule.Map

--- A window that a split makes (paw/layout.tl): its size, which this
--- module sets.
local record Split
  size: integer
  weight: number
end

--- What `paw.layout.split` takes.
local record SplitOptions
  view: string
  buf: integer
end

--- The layout (paw/layout.tl): what this module calls of it.
--- A window and its tab, as `paw.layout.all_windows` gives them.
local record TabWindow
  win: contracts.Window
  tab: integer
end

local record Layout
  all_windows: function(): {TabWindow}
  buf_create: function(type: string, target: string): contracts.LayoutBuffer
  buf_of: function(win: contracts.Window): contracts.LayoutBuffer
  current: function(): contracts.Window
  windows: function(): {contracts.Window}
  enter: function(win: contracts.Window)
  show_in: function(win: contracts.Window, view: string, buf: integer): contracts.Window
  split: function(opts: SplitOptions): contracts.Window, string
end

--- The lines of the key line of a view and mode: `{ keys, what }` each, or
--- a function that gives them (paw/keybar.tl).
local type KeyRows = {KeybarModule.Entry}
local type KeyRowsFn = KeybarModule.EntriesFn

local layout = paw.layout as Layout
local keymap = paw.keymap
local textbuf = paw.textbuf
local ext = paw.ext

local record M
  type Kind = Kind
  type Section = Section
  type Source = Source
  type Tag = Tag
  type Index = Index
  type AddOptions = AddOptions
  type Place = Place
  type Here = Here
  type HelpLine = HelpLine
  type Map = Map
  --- The width that pages are made to.
  width: integer
  --- The pages that `paw.help.add` named.
  extra: {Source}
  --- True when the pages are read again at the next look.
  dirty: boolean
  --- The names of the pages that the last build of the index scanned:
  --- each page with no shipped outline.
  scanned: {string}
  --- The manual's four kinds of page.
  kinds: {Kind}
  --- The topic of help of a view of the core, by the view's name.
  view_topics: {string: string}
  owned: function(index: Index, topic: string, exact: Tag): Tag
  lookup: function(topic: string): Tag
end
M.width = 78
M.extra = {}
M.scanned = {}

-- Files -------------------------------------------------------------------------

local function list_dir(dir: string): {types.DirEntry}
  local ok, items = pcall(api.read_dir, dir) as (boolean, {types.DirEntry})
  return ok and items or {}
end

local exists = api.fs_exists

--- A path without `.` and `..`, made absolute from the current directory.
function M.normalize(path: string): string
  if not path:match("^/") then
    path = (os.getenv("PWD") or ".") .. "/" .. path
  end
  local parts: {string} = {}
  for part in path:gmatch("[^/]+") do
    if part == ".." then
      parts[#parts] = nil
    elseif part ~= "." then
      parts[#parts + 1] = part
    end
  end
  return "/" .. table.concat(parts, "/")
end
local normalize = M.normalize

local function dir_of(path: string): string
  return path:match("^(.*)/[^/]*$") or "."
end

--- The directories that can be a copy of the source tree, with the manual
--- and the bundled extensions in it. They are `$PAW_HOME`, the parent of
--- the runtime (`--runtime`), the tree of a loaded extension, the current
--- directory, and the folder of what comes with paw (the `share/paw` folder
--- of an installed program, or the source tree of the program).
function M.roots(): {string}
  local out: {string} = {}
  local seen: {string: boolean} = {}
  local function add(dir: string)
    if not dir or dir == "" then
      return
    end
    dir = normalize(dir)
    if not seen[dir] then
      seen[dir] = true
      out[#out + 1] = dir
    end
  end
  add(os.getenv("PAW_HOME"))
  local env = api.env()
  if env.runtime_dir then
    add(env.runtime_dir .. "/..")
  end
  for _, entry in ipairs(ext.list()) do
    local tree = normalize(entry.path):match("^(.*)/extensions/[^/]+$")
    add(tree)
  end
  add(os.getenv("PWD"))
  add(env.bundle_dir)
  return out
end

-- The manual's four kinds of page, each in its folder of docs/ and under its
-- heading in docs/README.md and in the contents, in the order shown there.
M.kinds = {
  {name = "tutorials", title = "Tutorials"},
  {name = "how-to", title = "How-to guides"},
  {name = "reference", title = "Reference"},
  {name = "explanation", title = "Explanation"},
}

local function ext_loaded(name: string): boolean
  local entry = paw.ext.loaded[name]
  return entry ~= nil and entry.ok ~= false
end

--- What loads the extension `name` that waits for its first use, in
--- words (`:undotree`, `<leader>pu`), or nil when it does not wait.
local function ext_waits(name: string): {string}
  local lazy = ext.lazy
  return lazy and lazy.describe(name)
end

--- What docs/README.md says of the pages it links: the kind of the section
--- each is listed under, and the order they are listed in. Paths are
--- absolute.
local function readme_order(docs: string): {string: string}, {string: integer}
  local kind_of: {string: string} = {}
  local rank: {string: integer} = {}
  local by_title: {string: string} = {}
  for _, kind in ipairs(M.kinds) do
    by_title[kind.title:lower()] = kind.name
  end
  local kind: string
  local n = 0
  for line in (fs.read(docs .. "/README.md") or ""):gmatch("[^\n]*") do
    local heading = line:match("^##%s+(.-)%s*$")
    if heading then
      kind = by_title[heading:lower()]
    end
    for target in line:gmatch("%]%(([^)#%s]+%.md)[^)]*%)") do
      if kind and not target:match("^%a+:") then
        local path = normalize(docs .. "/" .. target)
        if not rank[path] then
          n = n + 1
          kind_of[path], rank[path] = kind, n
        end
      end
    end
  end
  return kind_of, rank
end

--- A Markdown file: its path relative to a folder, and when it was written.
local record MarkdownFile
  rel: string
  mtime: number
end

--- Every Markdown file under `dir`; `images` is skipped.
local function markdown_files(dir: string, rel?: string, out?: {MarkdownFile}): {MarkdownFile}
  out = out or {}
  for _, item in ipairs(list_dir(dir .. (rel and "/" .. rel or ""))) do
    local path = rel and rel .. "/" .. item.name or item.name
    if item.is_dir then
      if path ~= "images" then
        markdown_files(dir, path, out)
      end
    elseif item.name:match("%.md$") then
      out[#out + 1] = {rel = path, mtime = item.mtime}
    end
  end
  return out
end

--- When the file at `path` was written, or nil when it is not there.
local function mtime_of(path: string): number
  local name = path:match("[^/]+$")
  for _, item in ipairs(list_dir(dir_of(path))) do
    if item.name == name then
      return item.mtime
    end
  end
  return nil
end

--- A file name as it sorts in its folder: the folder's README first, numbered
--- pages (lessons) by number, the rest by name after them.
local function sort_key(rel: string): string
  return (
    rel:gsub(
      "[^/]+$",
      function(file: string): string
        if file == "README.md" then
          return ""
        end
        if file:match("^%d") then
          return file
        end
        return "~" .. file
      end
    )
  )
end

--- A page of the manual before it has its names.
local record Page
  path: string
  mtime: number
  kind: string
  inner: string
  rank: integer
  lesson: integer
end

--- The pages of the manual: each Markdown file under docs/. The kind of a
--- page is the kind of its folder (docs/reference/...). If not, it is the
--- section of docs/README.md that lists it, or the README of its folder.
--- The name of a page is its base name (`help://options.md`, tags
--- `options`). When two kinds have pages with the same name, the kind
--- comes before the name (`how-to/x.md`, `how-to-x`). A page in a separate
--- folder has its path in its kind as name (`course/05-grammar.md`). Its
--- tags come after the folder: `course` for the README of the folder, and
--- `course-5` and `course-grammar` for a numbered page.
function M.manual_sources(docs: string): {Source}
  local kind_of, rank = readme_order(docs)
  local is_kind: {string: boolean} = {}
  for _, kind in ipairs(M.kinds) do
    is_kind[kind.name] = true
  end
  local pages: {Page} = {}
  local bases: {string: integer} = {}
  for _, file in ipairs(markdown_files(docs)) do
    local rel = file.rel
    if rel ~= "README.md" then
      local path = docs .. "/" .. rel
      local top, rest = rel:match("^([^/]+)/(.+)$")
      local kind, inner: string, string
      if top and is_kind[top] then
        kind, inner = top, rest
      else
        inner = rel
        kind = kind_of[path] or (top and kind_of[docs .. "/" .. top .. "/README.md"]) or "reference"
      end
      local page: Page = {
        path = path,
        mtime = file.mtime,
        kind = kind,
        inner = inner,
        rank = rank[path] or (top and rank[docs .. "/" .. top .. "/README.md"]),
      }
      pages[#pages + 1] = page
      if not inner:find("/") then
        local base = inner:gsub("%.md$", "")
        bases[base] = (bases[base] or 0) + 1
      end
    end
  end
  local out: {Source} = {}
  for _, page in ipairs(pages) do
    local inner, kind = page.inner, page.kind
    local folder, file = inner:match("^(.+)/([^/]+)$")
    local name, prefix: string, string
    local aliases: {string}
    if folder then
      local tag = folder:gsub("/", "-")
      local n, rest = file:match("^(%d+)%-(.+)%.md$")
      name = inner
      if n then
        local number = math.floor(tonumber(n))
        aliases, prefix = {tag .. "-" .. number, tag .. "-" .. rest}, tag .. "-" .. number
        page.lesson = number
      elseif file == "README.md" then
        aliases, prefix = {tag}, tag
        -- The course was found as the tutor's too.
        if tag == "course" then
          aliases[2] = "tutor-course"
        end
      else
        local base = file:gsub("%.md$", "")
        aliases, prefix = {tag .. "-" .. base}, tag .. "-" .. base
      end
    else
      local base = inner:gsub("%.md$", "")
      if bases[base] > 1 then
        name, aliases = kind .. "/" .. inner, {kind .. "-" .. base, kind .. "/" .. inner}
      else
        name, aliases = inner, {base, inner}
      end
      -- The key table's sections are named as the pages that describe
      -- the same keys at length: those keep the plain tags.
      prefix = inner == "keys.md" and "keys" or ""
    end
    out[#out + 1] = {
      path = page.path,
      mtime = page.mtime,
      name = name,
      aliases = aliases,
      prefix = prefix,
      group = kind,
      manual = true,
      lesson = page.lesson,
      rank = page.rank,
      key = sort_key(inner),
      -- The key table is where every key is described in one line.
      keytable = inner:match("[^/]+$") == "keys.md",
    }
  end
  -- Pages that describe come before those that teach, so that where two
  -- name a thing alike, the reference's is found first.
  local weight: {string: integer} = {reference = 1, ["how-to"] = 2, explanation = 3, tutorials = 4}
  table.sort(
    out,
    function(a: Source, b: Source): boolean
      if a.group ~= b.group then
        return (weight[a.group] or 5) < (weight[b.group] or 5)
      end
      local ra: number = a.rank or math.huge
      local rb: number = b.rank or math.huge
      if ra ~= rb then
        return ra < rb
      end
      return a.key < b.key
    end
  )
  return out
end
local manual_sources = M.manual_sources

--- Each page of help, in order: the contents, the manual (reference, how-to
--- guides, explanation, tutorials), the extensions (each with a flag that
--- tells if it is loaded) and the added pages. A page is `{ path, name,
--- aliases, prefix, group, ext? }`. `name` is the name of its buffer
--- (`help://name`). `aliases` is its tags (its title shows the first).
--- `prefix` is the start of the tags of its headings. `group` is the kind
--- of page in the manual, or `extensions` or `added`.
function M.sources(): {Source}
  local out: {Source} = {{name = "index", aliases = {"help", "index", "contents"}, prefix = "help", index = true}}
  local roots = M.roots()
  local docs: string
  for _, root in ipairs(roots) do
    if not docs and exists(root .. "/docs/README.md") then
      docs = root .. "/docs"
    end
  end
  if docs then
    -- A link to the manual's contents page goes to help's.
    out[1].readme = docs .. "/README.md"
    for _, source in ipairs(manual_sources(docs)) do
      out[#out + 1] = source
    end
  end
  -- Extensions: a loaded one where it was loaded from, then those in the
  -- configuration, then those bundled in the source tree.
  local exts: {string: string} = {}
  local order: {string} = {}
  local function add_ext(name: string, path: string)
    if exts[name] then
      return
    end
    exts[name] = path
    order[#order + 1] = name
  end
  for _, entry in ipairs(ext.list()) do
    if not entry.path:match("%.lua$") then
      add_ext(entry.name, normalize(entry.path))
    end
  end
  for _, item in ipairs(list_dir(api.env().config_dir .. "/extensions")) do
    if item.is_dir then
      add_ext(item.name, normalize(api.env().config_dir .. "/extensions/" .. item.name))
    end
  end
  for _, root in ipairs(roots) do
    for _, item in ipairs(list_dir(root .. "/extensions")) do
      if item.is_dir then
        add_ext(item.name, root .. "/extensions/" .. item.name)
      end
    end
  end
  table.sort(order)
  for _, name in ipairs(order) do
    local dir = exts[name]
    local readme = mtime_of(dir .. "/README.md")
    if readme then
      out[#out + 1] = {
        path = dir .. "/README.md",
        mtime = readme,
        name = name .. "/README.md",
        aliases = {name},
        prefix = name,
        ext = name,
        dir = dir,
        group = "extensions",
      }
    end
    for _, item in ipairs(list_dir(dir .. "/doc")) do
      local file = item.name
      if file:match("%.md$") then
        local base = file:gsub("%.md$", "")
        local tag = (base == name or base == "README") and name or name .. "-" .. base
        out[#out + 1] = {
          path = dir .. "/doc/" .. file,
          mtime = item.mtime,
          name = name .. "/doc/" .. file,
          aliases = {tag},
          prefix = tag,
          ext = name,
          dir = dir,
          group = "extensions",
        }
      end
    end
  end
  for _, extra in ipairs(M.extra) do
    extra.mtime = mtime_of(extra.path)
    out[#out + 1] = extra
  end
  -- The formats registered now (paw/formats.tl), a page made from them.
  if docs then
    out[#out + 1] = {
      path = docs .. "/reference/formats.generated.md",
      text = paw.formats.help_text,
      name = "formats.md",
      aliases = {"formats"},
      prefix = "formats",
      group = "added",
    }
  end
  return out
end

--- Add a page of help: a Markdown file in any folder. `opts.tag` is its tag
--- and the start of the tags of its headings (the name of the file by
--- default). `opts.ext` is the extension that it is about, and `opts.dir`
--- is the folder of that extension. The page shows a note while the
--- extension is not loaded. You do not add the README.md and doc/*.md of
--- an extension.
---   paw.help.add("/path/to/mine/notes.md", { tag = "mine-notes" })
function M.add(path: string, opts?: AddOptions)
  opts = opts or {}
  path = normalize(path)
  local tag = opts.tag or path:match("([^/]+)%.md$") or path:match("([^/]+)$")
  for i, extra in ipairs(M.extra) do
    if extra.path == path then
      table.remove(M.extra, i)
      break
    end
  end
  M.extra[#M.extra + 1] = {
    path = path,
    name = tag .. ".md",
    aliases = {tag},
    prefix = tag,
    ext = opts.ext,
    dir = opts.dir and normalize(opts.dir),
    group = "added",
  }
  M.dirty = true
end

-- Tags ----------------------------------------------------------------------------

--- A heading's words as a tag: `Ex: ranges, :s and :g` is `ex-ranges-s-and-g`.
function M.slug(text: string): string
  local s = md.plain(text):lower():gsub("[^%w%.]+", "-"):gsub("^%-+", ""):gsub("%-+$", "")
  s = s:gsub("^the%-", ""):gsub("^an?%-", "")
  return s
end
local slug = M.slug

--- The words of a heading as GitHub makes its anchor, for links written
--- `page.md#anchor`.
local function anchor(words: string): string
  return (words:lower():gsub("[^%w%s%-_]", ""):gsub("%s", "-"))
end

--- The command an Ex line runs: `:%s/a/b/g` runs `s`, `:5,8co 17` `co`.
function M.ex_name(line: string): string
  local s = line:gsub("^:", "")
  local before: string
  repeat
    before = s
    s = s:gsub("^%s+", ""):gsub("^%%", ""):gsub("^[%d%.]+", ""):gsub("^[,;]", ""):gsub("^%$", "")
    s = s:gsub("^'[%a<>]", ""):gsub("^[+%-]%d*", ""):gsub("^t[%d%.%$%*]+", ""):gsub("^t/[^/]*/", ""):gsub("^t'<,'>", "")
  until s == before
  -- Names may hold `-` (`:notation.apply-marks`).
  return s:match("^([%a][%w%._%-]*!?)")
end
local ex_name = M.ex_name

local known_keys: {string: boolean}
local function keys_known(): {string: boolean}
  if known_keys then
    return known_keys
  end
  known_keys = {}
  for _, map in ipairs(keymap.every()) do
    known_keys[map.lhs] = true
    known_keys[keymap.spoken(map.lhs)] = true
  end
  return known_keys
end

local known_options: {string: boolean}
local function option_known(name: string): boolean
  if not known_options then
    known_options = {}
    for _, o in ipairs(options.list()) do
      known_options[o.name] = true
    end
  end
  return known_options[name] == true
end

--- The command that a piece of code names by its dotted name, alone or
--- with its arguments (`drums.part [name]`), as `:name`, or nil.
local function command_of(text: string): string
  local word = text:match("^([%a][%w%._%-]*!?)")
  local cmd = word and word:find("%.") and commands.get((word:gsub("!$", "")))
  if cmd and (word == text or text:sub(#word + 1, #word + 1) == " ") then
    return ":" .. word:gsub("!$", "")
  end
  return nil
end

--- The Lua name that a piece of code starts with, and its modules, after
--- the names in `out`.
local function lua_names(text: string, out: {string}): {string}
  local lua = text:match("^(paw[%.:][%w_%.:]*[%w_])")
  if not lua then
    return out
  end
  out[#out + 1] = lua
  local parent = lua
  while true do
    parent = parent:match("^(.+)[%.:][^%.:]+$")
    if not parent or parent == "paw" then
      break
    end
    out[#out + 1] = parent
  end
  return out
end

--- The tags that a piece of code names. A command line names its command,
--- and `:set x` also names the option. A Lua name names itself and its
--- modules. An address, an option, the name of a command and a key name
--- themselves. With `first`, the code is where an item is described (the
--- first column of a table), so each short word in it is a tag.
function M.tags_of_code(text: string, first?: boolean): {string}
  local out: {string} = {}
  if #text > 48 then
    out[1] = command_of(text)
    return #out > 0 and out or lua_names(text, out)
  end
  if text:match("^:") then
    local cmd = ex_name(text)
    if cmd then
      out[#out + 1] = ":" .. cmd:gsub("!$", "")
      local opt = (cmd == "set" or cmd == "setlocal") and text:match("^:set%a*%s+([%w_]+)")
      if opt then
        if not option_known(opt) and opt:match("^no") and option_known(opt:sub(3)) then
          opt = opt:sub(3)
        end
        out[#out + 1] = "'" .. opt .. "'"
      end
    end
    return out
  end
  local opt = text:match("^paw%.opt%.([%w_]+)")
  if opt then
    out[#out + 1] = "'" .. opt .. "'"
    return out
  end
  if text:match("^paw[%.:][%w_%.:]*[%w_]") then
    return lua_names(text, out)
  end
  if text:match("^paw://") then
    out[#out + 1] = text:match("^(paw://[%w_/%.%*]+)")
    return out
  end
  if text:match("^'[%w_]+'$") then
    out[#out + 1] = text
    return out
  end
  if text:match("^[%w_]+$") and option_known(text) and text:find("_") then
    out[#out + 1] = "'" .. text .. "'"
  end
  out[#out + 1] = command_of(text)
  -- Keys after the leader are named as they are typed (`<leader>SL` is `Space SL`).
  if text:match("^<leader>") or text:match("^<localleader>") then
    text = keymap.spoken(text)
  end
  -- Keys written as mappings write them (`<C-w>o`) are named as people
  -- write them (`Ctrl-w o`), as the docs do.
  -- The default leader too: `<Space>ma` is `Space ma`.
  if text:match("^<%a%-.->") or text:match("^<%u%a+>$") or text:match("^<Space>%S") then
    text = keymap.spoken(text)
  end
  local short = #text <= 16 and not text:find("  ") and not text:find("^%s")
  local keyish = short
    and (not text:find(" ") or text:match("^%u%l+%-%S+ %S+$") ~= nil or text:match("^Space %S+$") ~= nil)
  if keyish and (keys_known()[text] or first) then
    out[#out + 1] = text
  end
  return out
end
local tags_of_code = M.tags_of_code

-- Building ------------------------------------------------------------------------

local built: Index

--- The pages made into lines, by name: each page that a window shows, and
--- the last page looked at (`last_page`). A page goes when no window
--- shows it.
local pages: {string: md.Document} = {}
local last_page: string

--- The text of a page: made (`text()`), or its file.
local function page_text(source: Source): string
  if source.text then
    return source.text()
  end
  return fs.read(source.path) or ""
end

--- The contents page, as Markdown.
local function index_text(sources: {Source}): string
  local out = {
    "# paw help",
    "",
    "This page is the contents of the help. Each line below is a link to a page or to a section.",
    "",
    "The keys of a text move the cursor in this page: `j` and `k` move it, `/` searches, "
      .. "`v` selects and `y` copies. `<C-]>` follows the link or the word under the cursor. "
      .. "`<CR>` and a double click do the same. `<C-o>` and `<C-t>` return to the previous place. "
      .. "`K` finds the word under the cursor in the help. `-` shows this page again.",
    "",
    "`:help` with a topic shows that topic, and `Tab` completes the topic. A topic is a key "
      .. "(`:help gU`), a command (`:help :s`), an option (`:help 'timebind'`), a Lua module "
      .. "(`:help paw.qf`) or a section (`:help key-rule`). `:helpgrep` with words puts each "
      .. "line of help that contains the words in the quickfix list. `]q` moves to the next line "
      .. "of that list. `?` shows the keys of the current view. `:q` closes this window.",
  }
  local has_manual = false
  for _, source in ipairs(sources) do
    has_manual = has_manual or source.manual == true
  end
  if not has_manual then
    out[#out + 1] = ""
    out[#out + 1] = "paw did not find the manual (`docs/`). Run paw from its source tree, or set `PAW_HOME` to a directory that contains `docs/`."
  end
  local groups: {{string}} = {}
  for _, kind in ipairs(M.kinds) do
    groups[#groups + 1] = {kind.name, kind.title}
  end
  groups[#groups + 1] = {"extensions", "Extensions"}
  groups[#groups + 1] = {"added", "Added"}
  for _, group in ipairs(groups) do
    local any = false
    for _, source in ipairs(sources) do
      if source.group == group[1] then
        if not any then
          out[#out + 1] = ""
          out[#out + 1] = "## " .. group[2]
          out[#out + 1] = ""
          any = true
        end
        local title = source.title or source.name
        local note = ""
        if source.ext and ext_waits(source.ext) then
          note = " (loads when you use it)"
        elseif source.ext and not ext_loaded(source.ext) then
          note = " (not loaded)"
        end
        out[#out + 1] = "- [" .. title:gsub("[%[%]]", "") .. "](help:" .. source.aliases[1] .. ")" .. note
        for _, section in ipairs(source.sections or {}) do
          out[#out + 1] = "    - [" .. section.text:gsub("[%[%]]", "") .. "](help:" .. section.tag .. ")"
        end
      end
    end
  end
  return table.concat(out, "\n")
end

--- The note at the top of the page of an extension that is not loaded.
local function unloaded_note(source: Source): string
  local waits = ext_waits(source.ext)
  if waits then
    local typed: {string} = {}
    for i, word in ipairs(waits) do
      typed[i] = "`" .. word .. "`"
    end
    return table.concat(
      {
        "**This extension loads when you first use one of these:** " .. table.concat(typed, ", ") .. ".",
        "To load it now, type:",
        "",
        "    :ext.load " .. source.ext,
      },
      "\n"
    )
  end
  local env = api.env()
  -- A bundled extension is loaded by its name.
  local bundled = ext.bundled_dir and ext.bundled_dir()
  local by_name = bundled and normalize(bundled) == dir_of(source.dir)
  local now = by_name and ":ext.load " .. source.ext or ":lua paw.ext.load(\"" .. source.dir .. "\")"
  return table.concat(
    {
      "**This extension is not loaded.** For this session:",
      "",
      "    " .. now,
      "",
      "To have it every time, link it into your configuration:",
      "",
      "    ln -s " .. source.dir .. " " .. env.config_dir .. "/extensions/",
    },
    "\n"
  )
end

--- Give each heading of a page its tag: the page's own name for its title,
--- else the words of the heading after the page's `prefix`, made unique
--- with the names in `used`. Keep the tags by the line of the heading,
--- and the second level for the contents.
local function name_headings(source: Source, blocks: {md.Block}, used: {string: boolean | Source})
  local function take(name: string): string
    if used[name] then
      return nil
    end
    used[name] = true
    return name
  end
  source.title = nil
  source.heading_tags, source.sections = {}, {}
  for _, block in ipairs(blocks) do
    if block.type == "heading" then
      local tag: string
      if block.level == 1 and not source.title then
        source.title = md.plain(block.text)
        tag = source.aliases[1]
      else
        local base = slug(block.text)
        local name = source.prefix ~= "" and source.prefix .. "-" .. base or base
        tag = take(name) or take(source.aliases[1] .. "-" .. base)
        local n = 2
        while not tag do
          tag = take(name .. "-" .. n)
          n = n + 1
        end
      end
      source.heading_tags[block.line] = tag
      if block.level == 2 then
        source.sections[#source.sections + 1] = {text = md.plain(block.text), tag = tag}
      end
    end
  end
end

--- The tags that an anchor of a page names, each given to `put` with how
--- good a place it is for the name (`prio`, lower first). The scan of the
--- index and `paw.help.place` use it, so a tag is found at the anchor that made it.
function M.tags_of_anchor(source: Source, a: md.Anchor, put: function(name: string, prio: integer))
  if a.kind == "heading" then
    local tag = source.heading_tags and source.heading_tags[a.line]
    if tag then
      put(tag, 1)
    end
  elseif a.kind == "tags" then
    for _, name in ipairs(a.names) do
      put(name, 1)
    end
  elseif a.kind == "lead" then
    local base = slug(a.text)
    put(source.prefix ~= "" and source.prefix .. "-" .. base or base, 3)
  elseif a.kind == "code" then
    -- Where the manual describes or uses a thing comes before where a
    -- tutorial or an extension's page does.
    local after = source.manual and source.group ~= "tutorials" and 0 or 3
    -- A row of the key table is a one-line entry for its keys: it beats
    -- every mention in prose, and a key's own heading.
    local prio = (a.first and 2 or 4) + after
    if a.first and source.keytable then
      prio = 1
    end
    -- The generated reference (docs/reference/api.md) lists every Lua
    -- name: it is where a name goes that the manual does not mention.
    if source.name == "api.md" then
      prio = 5
    end
    for _, name in ipairs(tags_of_code(a.text, a.first)) do
      put(name, prio)
    end
  end
end
local tags_of_anchor = M.tags_of_anchor

--- What the scan of a page gives each tag: its name, its page, the line
--- of the source and its `prio`.
local type AddTag = function(name: string, source: Source, line: integer, prio: integer)

--- Give a page its tags from its outline (`paw.markdown.outline`): name
--- its headings, and give `add` its names and the tags of its anchors.
local function tag_page(source: Source, outline: md.Outline, used: {string: boolean | Source}, add: AddTag)
  name_headings(source, outline.headings, used)
  for _, alias in ipairs(source.aliases) do
    add(alias, source, nil, 0)
  end
  for _, a in ipairs(outline.anchors) do
    tags_of_anchor(source, a, function(name: string, prio: integer) add(name, source, a.line, prio) end)
  end
end

-- Shipped pages ---------------------------------------------------------------------
--
-- The build of paw scans the pages that it ships (the manual and the
-- bundled extensions) and writes their outlines in `runtime/help-index.json`
-- (`M.write_shipped`, tools/help-index.lua). Each outline is kept by the
-- hash of the page's bytes, so a page that changed after the build, or that
-- paw does not ship, is scanned at its first look. The tags come from the
-- outlines then, as they depend on the keys, commands and options of the
-- session. The file is read for each build of the index and not kept.

--- The file of the shipped outlines, under a root (`M.roots`).
local SHIPPED = "runtime/help-index.json"

--- A page in the file of the shipped outlines: its path under the root,
--- and its outline.
local record ShippedPage
  path: string
  headings: {md.Block}
  anchors: {md.Anchor}
end
--- What the file of the shipped outlines holds: the version of its form,
--- the hash of the Markdown reader that made the outlines, the width, and
--- each page by the hash of its bytes.
local record Shipped
  form: integer
  reader: string
  width: integer
  pages: {string: ShippedPage}
end
local FORM = 1

--- The hash of the Markdown reader that this paw runs (paw/markdown.tl):
--- the source of the module that `require` finds on the disk, else the
--- source that the program holds. An outline is kept only for this reader.
local function reader_hash(): string
  local lua = package.searchpath("paw.markdown", package.path)
  local tl = lua and lua:gsub("%.lua$", ".tl")
    or package.searchpath("paw.markdown", (package.path:gsub("%.lua", ".tl")))
  local text = tl and fs.read(tl) or lua and fs.read(lua) or api.runtime_file("lua/paw/markdown.tl")
  return api.text_hash(text or "")
end

--- True when a page of the file of the shipped outlines has the shape of
--- an outline: each heading a table with its line and text, and each
--- anchor with its line and its text or names.
local function well_formed(page: ShippedPage): boolean
  if type(page) ~= "table" or type(page.headings) ~= "table" or type(page.anchors) ~= "table" then
    return false
  end
  for _, heading in ipairs(page.headings) do
    if type(heading) ~= "table" or math.type(heading.line) ~= "integer" or type(heading.text) ~= "string" then
      return false
    end
  end
  for _, a in ipairs(page.anchors) do
    local named = type(a) == "table" and (type(a.text) == "string" or type(a.names) == "table")
    if not named or math.type(a.line) ~= "integer" then
      return false
    end
  end
  return true
end

--- The shipped outlines by the hash of their page, from the file of the
--- first root that has one, when this reader and width made it. A page of
--- the file that has not the shape of an outline is left out, so it is
--- scanned.
local function shipped_outlines(): {string: md.Outline}
  local out: {string: md.Outline} = {}
  for _, root in ipairs(M.roots()) do
    local path = root .. "/" .. SHIPPED
    if exists(path) then
      local file = fs.read_json(path) as Shipped
      if
        type(file) == "table"
        and file.form == FORM
        and file.reader == reader_hash()
        and file.width == M.width
        and type(file.pages) == "table"
      then
        for hash, page in pairs(file.pages) do
          if well_formed(page) then
            out[hash] = {headings = page.headings, anchors = page.anchors}
          end
        end
      end
      return out
    end
  end
  return out
end

--- The hash of each file of `sources`, by its path.
local function hashes_of(sources: {Source}): {string: string}
  local paths: {string} = {}
  for _, source in ipairs(sources) do
    if source.path and not source.text then
      paths[#paths + 1] = source.path
    end
  end
  return api.files_hash(paths)
end

--- Write the outlines of the pages under `root` (the manual and the
--- extensions in that folder) to `path`, as the build of paw does. Returns
--- the count of pages, or nil and a message.
function M.write_shipped(path: string, root: string): integer, string
  root = normalize(root) .. "/"
  local sources: {Source} = {}
  for _, source in ipairs(M.sources()) do
    if source.path and not source.text and source.path:sub(1, #root) == root then
      sources[#sources + 1] = source
    end
  end
  local hashes = hashes_of(sources)
  local outlines: {string: ShippedPage} = {}
  local count = 0
  for _, source in ipairs(sources) do
    local hash = hashes[source.path]
    if hash and not outlines[hash] then
      local outline = md.outline(page_text(source), {width = M.width})
      outlines[hash] = {path = source.path:sub(#root + 1), headings = outline.headings, anchors = outline.anchors}
      count = count + 1
    end
  end
  local file: Shipped = {form = FORM, reader = reader_hash(), width = M.width, pages = outlines}
  local ok, why = util.write_file(path, api.json_encode(file) .. "\n")
  if not ok then
    return nil, path .. ": " .. tostring(why)
  end
  return count
end

--- What tells that the pages changed: the name, the file, when the file
--- was written (or the made text) and whether the extension is loaded,
--- of each page.
local function signature_of(sources: {Source}): string
  local parts: {string} = {}
  for _, source in ipairs(sources) do
    if not source.index then
      source.loaded = not source.ext or ext_loaded(source.ext)
      local waits = source.ext and ext_waits(source.ext)
      parts[#parts + 1] = table.concat(
        {
          source.name,
          source.path or "",
          source.text and source.text() or tostring(source.mtime),
          tostring(source.loaded),
          tostring(waits ~= nil),
        },
        "\0"
      )
    end
  end
  return table.concat(parts, "\n")
end

--- Give every page its tags: from its shipped outline, else from a scan
--- of the page. Done again when a page changed, an extension was loaded or
--- a page was added.
local function build_now(): Index
  -- The files are looked at again at most every two seconds.
  local names: {string} = {}
  for _, entry in ipairs(ext.list()) do
    names[#names + 1] = entry.name .. tostring(entry.ok)
  end
  local loaded = table.concat(names, " ")
  if built and not M.dirty and built.loaded == loaded and api.now() - built.checked < 2000 then
    return built
  end
  local sources = M.sources()
  local signature = signature_of(sources)
  if built and built.signature == signature and not M.dirty then
    built.checked, built.loaded = api.now(), loaded
    return built
  end
  M.dirty = false
  known_keys, known_options = nil, nil
  pages, last_page = {}, nil
  local tags: {string: Tag} = {}
  -- Each extension's pages' own tags too, for what the extension owns
  -- (`ext_tags[name][tag]`): its commands and keys are found there even
  -- where the manual names them first.
  local ext_tags: {string: {string: Tag}} = {}
  local function put(name: string, source: Source, line: integer, prio: integer, wins_ties: boolean)
    if not name or name == "" then
      return
    end
    local tag: Tag = {name = name, source = source, line = line, prio = prio}
    if source.ext then
      local own = ext_tags[source.ext] or {}
      ext_tags[source.ext] = own
      if not own[name] or own[name].prio > prio then
        own[name] = tag
      end
    end
    local old = tags[name]
    if old and (old.prio < prio or (old.prio == prio and not wins_ties)) then
      return
    end
    tags[name] = tag
  end
  local function add(name: string, source: Source, line: integer, prio: integer)
    put(name, source, line, prio, false)
  end
  local used: {string: boolean | Source} = {}
  for _, source in ipairs(sources) do
    for _, alias in ipairs(source.aliases) do
      if not used[alias] then
        used[alias] = source
      end
    end
  end
  local by_name: {string: Source} = {}
  local by_path: {string: Source} = {}
  local shipped = shipped_outlines()
  local hashes = hashes_of(sources)
  local scanned: {string} = {}
  local function outline_of(source: Source): md.Outline
    local outline = source.path and shipped[hashes[source.path] or ""]
    if outline then
      return outline
    end
    scanned[#scanned + 1] = source.name
    return md.outline(page_text(source), {width = M.width})
  end
  for i, source in ipairs(sources) do
    source.order = i
    by_name[source.name] = source
    if source.path then
      by_path[source.path] = source
    end
    if source.readme then
      by_path[source.readme] = source
    end
    if not source.index then
      tag_page(source, outline_of(source), used, add)
    end
  end
  local index = sources[1]
  local contents = index_text(sources)
  index.text = function(): string return contents end
  local index_used: {string: boolean | Source} = {}
  for _, alias in ipairs(index.aliases) do
    index_used[alias] = index
  end
  tag_page(
    index,
    outline_of(index),
    index_used,
    function(name: string, source: Source, line: integer, prio: integer) put(name, source, line, prio, true) end
  )
  M.scanned = scanned
  local list: {Tag} = {}
  for _, tag in pairs(tags) do
    list[#list + 1] = tag
  end
  table.sort(list, function(a: Tag, b: Tag): boolean return a.name < b.name end)
  built = {
    checked = api.now(),
    loaded = loaded,
    signature = signature,
    sources = sources,
    tags = tags,
    list = list,
    by_name = by_name,
    by_path = by_path,
    ext_tags = ext_tags,
    mentions = {},
    unmentioned = {},
  }
  return built
end

-- Pages ---------------------------------------------------------------------------

--- A page made into lines `M.width` wide, and not kept: its blocks, with
--- the note of an extension that is not loaded after its title. The lines
--- and the anchors carry the line of the source.
function M.render(source: Source): md.Document
  local blocks = md.parse(page_text(source))
  if source.ext and not source.loaded and source.dir then
    local note = md.parse(unloaded_note(source))
    for _, block in ipairs(note) do
      block.line, block.row_lines = nil, nil
    end
    local at = 1
    while blocks[at] and blocks[at].type ~= "heading" do
      at = at + 1
    end
    table.insert(blocks, at + 1, {type = "blank"})
    for j, block in ipairs(note) do
      table.insert(blocks, at + 1 + j, block)
    end
    table.insert(blocks, at + 2 + #note, {type = "blank"})
  end
  local heading_tags = source.heading_tags or {}
  return md.render(
    blocks, {width = M.width, heading_tag = function(block: md.Block): string return heading_tags[block.line] end}
  )
end

--- The names of the pages that a window of this seat shows.
local function shown_pages(): {string: boolean}
  local out: {string: boolean} = {}
  for _, at in ipairs(layout.all_windows()) do
    local buf = layout.buf_of(at.win)
    local name = buf and buf.name and buf.name:match("^help://(.+)$")
    if name then
      out[name] = true
    end
  end
  return out
end

--- Let go each page that no window shows, but the last page looked at.
local function let_go()
  local shown = shown_pages()
  for name in pairs(pages) do
    if not shown[name] and name ~= last_page then
      pages[name] = nil
    end
  end
end

--- A page made into lines (`paw.help.render`), kept while a window shows it.
function M.page(source: Source): md.Document
  local doc = pages[source.name]
  last_page = source.name
  if not doc then
    doc = M.render(source)
    pages[source.name] = doc
    let_go()
  end
  return doc
end

local record WinClosed
  win: integer
end
local win_closed: events.Event<WinClosed> = events.event("win.closed")
events.on(win_closed, function() last_page = nil; let_go() end)

--- True when code `code` names `text`: it is `text`, or `text` and its arguments.
local function names_code(code: string, text: string): boolean
  return code == text or code:sub(1, #text + 1) == text .. " "
end

--- True when anchor `a` gives `tag`: the anchor names it with the tag's
--- `prio`, or, for a tag with no `prio` (a mention), it is the code.
local function gives(tag: Tag, a: md.Anchor): boolean
  if not tag.prio then
    return a.kind == "code" and names_code(a.text, tag.name)
  end
  local found = false
  tags_of_anchor(
    tag.source, a, function(name: string, prio: integer) found = found or (name == tag.name and prio == tag.prio) end
  )
  return found
end

--- The row and column where a tag is in its page: the anchor of its line
--- that gives it, else the first anchor of its line, else the first row
--- of its line or after it. The top of the page for a tag with no line.
--- The page is made into lines and kept (`paw.help.page`).
function M.place(tag: Tag): integer, integer
  if not tag.line then
    return 1, 0
  end
  local doc = M.page(tag.source)
  local first: md.Anchor
  for _, a in ipairs(doc.anchors) do
    if a.line == tag.line then
      if gives(tag, a) then
        return a.row, a.col or 0
      end
      first = first or a
    end
  end
  if first then
    return first.row, first.col or 0
  end
  for row, line in ipairs(doc.lines) do
    if line.line and line.line >= tag.line then
      return row, 0
    end
  end
  return 1, 0
end

--- Let go of the index of help and of the pages kept: the next look at
--- help gives the pages their tags again.
function M.forget()
  built, pages, last_page = nil, {}, nil
end

--- What help knows: `{ sources, tags = name -> { name, source, line, prio }, list }`.
--- `paw.help.place(tag)` gives the row and column of a tag in its page.
function M.index(): Index
  return build_now()
end

-- Finding ---------------------------------------------------------------------------

--- How well `name` matches `q` (lowercase both), lower is better, or nil:
--- whole, start, inside, then the letters in order (fewer gaps first).
local function score(name: string, q: string): number
  local lower = name:lower()
  if lower == q then
    return 1
  end
  if lower:sub(1, #q) == q then
    return 2 + #name / 1000
  end
  local at = lower:find(q, 1, true)
  if at then
    return 3 + #name / 1000
  end
  local pos, gaps = 0, 0
  for i = 1, #q do
    local found = lower:find(q:sub(i, i), pos + 1, true)
    if not found then
      return nil
    end
    if found > pos + 1 and pos > 0 then
      gaps = gaps + 1
    end
    pos = found
  end
  return 4 + gaps / 100 + #name / 100000
end

--- A tag that a topic finds, and how well.
local record Found
  tag: Tag
  score: number
end

--- The tags that a topic finds, best first, in the order of the `:help` of
--- Vim. First the tag itself, then the tags that start with it, the tags
--- that contain it, and the tags that contain its letters in order. You can
--- write keys in the two ways: `<C-w>o` finds `Ctrl-w o`.
function M.find(given?: string, limit?: integer): {Tag}
  local index = build_now()
  local topic = (given or ""):gsub("^%s+", ""):gsub("%s+$", "")
  if topic == "" then
    return {index.tags.help}
  end
  local exact = index.tags[topic]
  if not exact and topic:match("^<.+>") then
    exact = index.tags[keymap.spoken(topic)]
  end
  exact = M.owned(index, topic, exact)
  local q = topic:lower()
  local found: {Found} = {}
  for _, tag in ipairs(index.list) do
    if tag ~= exact then
      local s = score(tag.name, q)
      if s then
        found[#found + 1] = {tag = tag, score = s}
      end
    end
  end
  table.sort(
    found,
    function(a: Found, b: Found): boolean
      if a.score ~= b.score then
        return a.score < b.score
      end
      if a.tag.prio ~= b.tag.prio then
        return a.tag.prio < b.tag.prio
      end
      if a.tag.source.order ~= b.tag.source.order then
        return a.tag.source.order < b.tag.source.order
      end
      return a.tag.name < b.tag.name
    end
  )
  local out: {Tag} = {exact}
  for _, f in ipairs(found) do
    if limit and #out >= limit then
      break
    end
    out[#out + 1] = f.tag
  end
  return out
end

--- The extensions that own what a topic names: the command's (`:name`),
--- or a key's when only extensions map it (a key the core maps is the
--- core's). A list, empty for the core's.
function M.owners(topic: string): {string}
  local cmd = topic:match("^:(.+)$")
  if cmd then
    local spec = commands.get(cmd)
    return spec and spec.ext and {spec.ext} or {}
  end
  local out: {string} = {}
  local seen: {string: boolean} = {}
  for _, map in ipairs(keymap.every()) do
    if map.lhs == topic or keymap.human(map.lhs) == topic or keymap.spoken(map.lhs) == topic then
      if not map.ext then
        return {}
      end
      if not seen[map.ext] then
        seen[map.ext] = true
        out[#out + 1] = map.ext
      end
    end
  end
  return out
end

--- The tag a topic an extension owns goes to: its place in the owner's
--- pages (where `exact` is not already), else the owner's first page.
function M.owned(index: Index, topic: string, exact: Tag): Tag
  local owners = M.owners(topic)
  if #owners == 0 then
    return exact
  end
  for _, name in ipairs(owners) do
    if exact and exact.source.ext == name then
      return exact
    end
  end
  local spoken = topic:match("^<.+>") and keymap.spoken(topic)
  -- `:name!` is described with `:name`.
  local plain = topic:match("^(:.+)!$")
  for _, name in ipairs(owners) do
    local own = index.ext_tags[name]
    local tag = own and (own[topic] or (spoken and own[spoken]) or (plain and own[plain]))
    if tag then
      return tag
    end
  end
  for _, name in ipairs(owners) do
    local page = index.tags[name]
    if page and page.source.ext == name then
      return page
    end
  end
  return exact
end

--- The tag a topic goes to, or nil.
function M.lookup(topic: string): Tag
  return M.find(topic, 1)[1]
end

-- The buffers -------------------------------------------------------------------------

--- True if a buffer is a page of help.
function M.is_help(buf: contracts.LayoutBuffer): boolean
  if not (buf and buf.type == "textbuf" and buf.state) then
    return false
  end
  local kind = (buf as TextbufModule.TextBuffer).state.kind
  return kind and kind.name == "help" or false
end
local is_help = M.is_help

local function source_of(buf: contracts.LayoutBuffer): Source
  local name = buf.name:match("^help://(.+)$")
  return name and build_now().by_name[name]
end

--- The window showing help in this tab, if any.
local function help_window(): contracts.Window
  local cur = layout.current()
  if cur and is_help(layout.buf_of(cur)) then
    return cur
  end
  for _, win in ipairs(layout.windows()) do
    if is_help(layout.buf_of(win)) then
      return win
    end
  end
  return nil
end

--- Put the cursor of a help window at a row and column, the row near the
--- top as a tag jump does.
local function place(win: contracts.Window, row: integer, col?: integer)
  local s = win.state
  s.row, s.col, s.want = row, col or 0, col or 0
  -- A section's rule stays in sight above its heading.
  s.top = math.max(1, row - 1)
  api.ui_redraw()
end

-- Where tag jumps came from, for `Ctrl-t`.
local stack: {Place} = {}
seats.keep(
  "help.tagstack",
  function(): {Place} return stack end,
  function(s: {Place}) stack = s end,
  function(): {Place} return {} end
)

--- Show a page at a row. It shows in the help window, or in a window split
--- from the current window (as the `:help` of Vim splits). In a graphical
--- frontend, it shows as a docked pane (`gw` moves it to a separate window).
--- Returns the window.
function M.show(source: Source, row: integer, col?: integer): contracts.Window
  local name = "help://" .. source.name
  local buf = layout.buf_create("textbuf", name)
  local win = help_window()
  if win then
    layout.enter(win)
    win = layout.show_in(win, "textbuf", buf.id)
  else
    local new = layout.split({view = "textbuf", buf = buf.id})
    -- Help takes half the screen, as Vim gives it 'helpheight' rows, whatever
    -- else shares the column.
    if new then
      local _, height = paw.ui.size()
      local split = new as Split
      split.size, split.weight = math.max(8, math.floor(height / 2)), nil
    end
    win = new or layout.show_in(layout.current(), "textbuf", buf.id)
  end
  place(win, row, col)
  return win
end

--- Go to a tag: remember where from (for `Ctrl-t` and `Ctrl-o`) and show it.
function M.jump(tag: Tag): contracts.Window
  local win, buf, _, s = textbuf.here()
  if win and buf then
    stack[#stack + 1] = {name = buf.name, row = s.row, col = s.col}
    if #stack > 50 then
      table.remove(stack, 1)
    end
    keymap.push_jump()
  end
  local source = tag.source
  if source.ext and ext_waits(source.ext) then
    paw.notify(source.ext .. " loads when you first use it: the page says how")
  elseif source.ext and not source.loaded then
    paw.notify(source.ext .. " is not loaded: the page says how to load it", "warn")
  end
  local row, col = M.place(tag)
  return M.show(source, row, col)
end

--- What a command with no page of help says of itself: its name, its
--- arguments and its description, on one line. Nil for a name that is no
--- command.
local function command_line(topic: string): string
  local spec = commands.get((tostring(topic):gsub("^:", "")))
  if not spec then
    return nil
  end
  local args = spec.args and (" " .. spec.args) or ""
  return string.format(":%s%s  %s", spec.name, args, spec.desc ~= "" and spec.desc or "(no description)")
end

--- `:help topic`: go to the best tag for it. A command that no page names
--- gives its arguments and its description, and another topic with no tag
--- says there is none.
function M.open(topic: string): contracts.Window
  local name = tostring(topic):gsub("^:", "")
  local tags = build_now().tags
  local line = command_line(topic)
  if line and not tags[":" .. name] and not tags[name] then
    paw.notify(line)
    return nil
  end
  local tag = M.lookup(topic)
  if not tag then
    paw.notify("no help for " .. tostring(topic), "warn")
    return nil
  end
  return M.jump(tag)
end

--- Back along the tags followed (`Ctrl-t`).
function M.back(n?: integer): contracts.Window
  local win: contracts.Window
  for _ = 1, n or 1 do
    local last = table.remove(stack)
    if not last then
      if not win then
        paw.notify("at the bottom of the tag stack", "warn")
      end
      return win
    end
    local source = source_of({name = last.name})
    if source then
      win = M.show(source, last.row, last.col)
    end
  end
  return win
end

--- Where a link's target leads from a page: a tag (`help:tag`), another
--- page (`mixing.md`, `../docs/reference/ex.md#flags`), or a place on the web.
local function link_target(source: Source, target: string): Tag, string
  local tag = target:match("^help:(.+)$")
  if tag then
    return build_now().tags[tag]
  end
  if target:match("^%a+:") then
    return nil, target
  end
  local path, frag = target:match("^([^#]*)#?(.*)$")
  local dest = source
  if path ~= "" then
    if not source.path then
      return nil
    end
    dest = build_now().by_path[normalize(dir_of(source.path) .. "/" .. path)]
    if not dest then
      return nil, path
    end
  end
  if frag ~= "" then
    for _, a in ipairs(M.page(dest).anchors) do
      if a.kind == "heading" and anchor(a.text) == frag then
        return {name = frag, source = dest, line = a.line}
      end
    end
  end
  return {name = frag, source = dest}
end

--- The word under the cursor as help reads it: the run of characters that
--- are not blanks, `*`, `|` or `"`.
local function word_at(text: string, col: integer): string
  local chars: {string} = {}
  for ch in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    chars[#chars + 1] = ch
  end
  local function part(ch: string): boolean
    return ch and not ch:match("^[%s%*|\"]$")
  end
  local i = col + 1
  if not part(chars[i]) then
    return nil
  end
  local a, b = i, i
  while part(chars[a - 1]) do
    a = a - 1
  end
  while part(chars[b + 1]) do
    b = b + 1
  end
  return table.concat(chars, "", a, b)
end

--- Look a word up: as written, then without the punctuation around it.
local function lookup_word(word: string): Tag
  local tags = build_now().tags
  local tries = {word, (word:gsub("[%.,;:!%?%)%]}]+$", "")), (word:gsub("^[%(%[{]+", ""):gsub("[%.,;:!%?%)%]}]+$", ""))}
  for _, w in ipairs(tries) do
    if tags[w] then
      return tags[w]
    end
  end
  for _, w in ipairs(tries) do
    if w ~= "" then
      local tag = M.lookup(w)
      if tag then
        return tag
      end
    end
  end
  return nil
end

--- What is under the cursor of a help window: a link, code, or a word.
local function under_cursor(): Here
  local win, text_buf, t, s = textbuf.here()
  local buf = text_buf as contracts.LayoutBuffer
  if not (win and is_help(buf)) then
    return nil
  end
  local source = source_of(buf)
  local line = source and M.page(source).lines[s.row]
  if line then
    for _, link in ipairs(line.links) do
      if s.col >= link[1] and s.col < link[2] then
        return {link = link[3], source = source}
      end
    end
    for _, code in ipairs(line.codes) do
      if s.col >= code[1] and s.col < code[2] then
        return {code = code[3], source = source}
      end
    end
  end
  return {word = word_at(t:line(s.row), s.col), source = source}
end

--- `Ctrl-]`: follow the link under the cursor, or find the code or the word there.
function M.follow()
  local here = under_cursor()
  if not here then
    return paw.notify("<C-]> follows links in help: `:help` opens it", "warn")
  end
  if here.link then
    local tag, other = link_target(here.source, here.link)
    if tag then
      M.jump(tag)
      return
    end
    return paw.notify(other and ("not a page of help: " .. other) or "the link leads nowhere", "warn")
  end
  local text = here.code or here.word
  if not text then
    return
  end
  local tag: Tag
  if here.code then
    for _, name in ipairs(tags_of_code(text, true)) do
      tag = tag or build_now().tags[name]
    end
  end
  tag = tag or lookup_word(text)
  if not tag then
    return paw.notify("no help for " .. text, "warn")
  end
  M.jump(tag)
end

--- `K`: find the word under the cursor in help. It works in a page of help and in other text.
function M.keyword()
  local win, buf, t, s = textbuf.here()
  if not win then
    return
  end
  local here = is_help(buf as contracts.LayoutBuffer) and under_cursor() or {word = word_at(t:line(s.row), s.col)}
  local text = here.code or here.word
  if not text then
    return
  end
  local tag = lookup_word(text)
  if not tag then
    return paw.notify("no help for " .. text, "warn")
  end
  M.jump(tag)
end

--- How `:helpgrep` compares the words with a page: case counts only when
--- the words have a capital, as with 'smartcase', and the Markdown is read
--- as the page shows it, unless the words hold a mark of code or bold.
local function grep_query(words: string): types.TextQuery
  local query: types.TextQuery = {words = words, fold = not words:find("%u"), read = "markdown"}
  if words:find("[`*]") then
    query.read = "lines"
  end
  return query
end

--- True when a line of the source shows no text in its page: a comment or
--- the fence of a block of code.
local function hidden(line: string): boolean
  return line:match("^%s*<!%-%-") ~= nil or line:match("^%s*```") ~= nil
end

--- A line of the source as the quickfix list shows it: its words without
--- the marks of Markdown.
local function listed(line: string): string
  local text = line:gsub("^%s*#+%s+", ""):gsub("^%s*[-*+]%s+", ""):gsub("^%s*%d+[.)]%s+", ""):gsub("^%s*>%s?", "")
  if text:match("^%s*|") then
    text = text:gsub("^%s*|%s*", ""):gsub("%s*|%s*$", ""):gsub("%s*|%s*", "  ")
  end
  return (md.plain(text):gsub("^%s+", ""):gsub("%s+$", ""))
end

--- `:helpgrep`: every line of help that holds the words, in the quickfix
--- list. The kernel searches the source of each page; a page is made into
--- lines only when a result in it is opened.
function M.grep(given?: string): {QfModule.Item}
  local pattern = (given or ""):gsub("^%s+", ""):gsub("%s+$", "")
  if pattern == "" then
    paw.notify("usage: helpgrep words", "warn")
    return nil
  end
  local index = build_now()
  local places: {types.TextPlace} = {}
  for i, source in ipairs(index.sources) do
    places[i] = source.text and {text = source.text()} or {path = source.path}
  end
  local entries: {QfModule.Item} = {}
  for _, found in ipairs(api.text_find(places, grep_query(pattern))) do
    if not hidden(found.text) then
      entries[#entries + 1] = {
        location = {
          uri = "paw://help/" .. index.sources[found.place].name,
          selector = {line = found.line, col = found.col, text = pattern},
        },
        text = listed(found.text),
        source = "helpgrep",
      }
    end
  end
  if #entries == 0 then
    paw.notify("no help holds " .. pattern, "warn")
    return nil
  end
  paw.qf.set(entries, {title = "helpgrep " .. pattern})
  paw.qf.jump(1)
  return entries
end

--- The row and column of a page where the line `line` of its source shows
--- the words `words`. A block of the source is made into rows that each
--- name the first line of the block. The words found on the line are the
--- n-th of the block in its source, so they are the n-th in the rows of
--- the block, read as one text. Else the first row of the block, or the
--- top of the page.
local function row_of_line(source: Source, line: integer, words?: string): integer, integer
  local doc = M.page(source)
  local block: integer
  for _, l in ipairs(doc.lines) do
    if l.line and l.line <= line and (not block or l.line > block) then
      block = l.line
    end
  end
  if not block then
    return 1, 0
  end
  local rows: {integer} = {}
  local texts: {string} = {}
  for row, l in ipairs(doc.lines) do
    if l.line == block then
      rows[#rows + 1] = row
      texts[#texts + 1] = l.text
    end
  end
  if not words then
    return rows[1], 0
  end
  local lines: {string} = {}
  for text in (page_text(source) .. "\n"):gmatch("([^\n]*)\n") do
    lines[#lines + 1] = text
  end
  local query = grep_query(words)
  query.each = true
  local before = 0
  for _, found in ipairs(api.text_find({{text = table.concat(lines, "\n", block, line)}}, query)) do
    if found.line < line - block + 1 then
      before = before + 1
    end
  end
  local shown = api.text_find(
    {{text = table.concat(texts, "\n")}}, {words = words, fold = query.fold, read = "joined", each = true}
  )
  local found = shown[before + 1]
  if not found then
    return rows[1], 0
  end
  return rows[found.line], md.width(texts[found.line]:sub(1, found.col))
end

-- Help as a kind of text buffer, and where its entries in the quickfix list go.
paw.textbuf.kind(
  "help",
  {
    pattern = "^help://(.+)$",
    readonly = "help cannot be changed: its pages are the Markdown files under docs/ and in the extensions",
    gutter = false,
    static = true,
    read = function(ctx?: contracts.TextContext): {HelpLine}, string
      local source = build_now().by_name[ctx.args[1]]
      if not source then
        return nil, "no page of help " .. tostring(ctx.args[1])
      end
      local items: {HelpLine} = {}
      for i, line in ipairs(M.page(source).lines) do
        items[i] = {id = i, text = line.text}
      end
      return items
    end,
    format = function(item: HelpLine): {string} return {item.text} end,
    parse = function(): NoFields, string return {} end,
    title = function(ctx?: contracts.TextContext): string
      local source = build_now().by_name[ctx.args[1]]
      return "Help · " .. (source and source.title or tostring(ctx.args[1]))
    end,
    hint = "<C-]> follows a link or looks up the word · <C-o> back · K looks up · :helpgrep searches · - contents",
    paint = function(
      canvas: contracts.Buf,
      x: integer,
      y: integer,
      text: string,
      _: contracts.TextKind<HelpLine, NoFields>,
      maxw: integer,
      row: integer,
      buf: contracts.LayoutBuffer
    )
      local chars: {string} = {}
      for ch in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
        chars[#chars + 1] = ch
      end
      canvas:text(x, y, table.concat(chars, "", 1, math.min(#chars, maxw)), "Normal")
      local source = source_of(buf)
      local line = source and M.page(source).lines[row]
      if not (line and line.text == text) then
        return
      end
      for _, span in ipairs(line.spans) do
        local part = table.concat(chars, "", span[1] + 1, math.min(span[2], maxw, #chars))
        if part ~= "" then
          canvas:text(x + span[1], y, part, span[3])
        end
      end
    end,
    open = function() M.follow() end,
    parent = function(ctx?: contracts.TextContext): string return ctx.args[1] ~= "index" and "help://index" or nil end,
  }
)

-- The page of help a location names, or nil.
local function page_of(uri: string): Source
  return build_now().by_name[uri:match("^paw://help/([^#]+)") or ""]
end

--- The address of a tag: its page and its name, `paw://help/keys.md#gU`.
--- The row is found when a frontend goes there, so no page is made into
--- lines for the address.
function M.location(tag: Tag): contracts.Location
  return {uri = "paw://help/" .. tag.source.name .. "#" .. tag.name}
end

A.scheme(
  "help",
  {
    resolve = function(uri: string): A.Thing return page_of(uri) as A.Thing end,
    where = function(loc: contracts.Location): string
      local name = loc.uri:match("^paw://help/(.+)$") or "?"
      if name:find("#", 1, true) then
        return name
      end
      return name .. ":" .. tostring(loc.selector and loc.selector.line or 1)
    end,
    go = function(loc: contracts.Location): boolean
      local source = page_of(loc.uri)
      if not source then
        return false
      end
      local tag = build_now().tags[loc.uri:match("#(.*)$") or ""]
      if tag and tag.source == source then
        M.show(source, M.place(tag))
        return true
      end
      local sel = loc.selector or {}
      if not sel.line then
        M.show(source, 1, 0)
        return true
      end
      M.show(source, row_of_line(source, sel.line, sel.text))
      return true
    end,
  }
)

-- Keys and commands ------------------------------------------------------------------

keymap.set(
  "<C-]>",
  M.follow,
  {view = "textbuf", desc = "Help: follow the link, or look up the word, under the cursor", repeatable = false}
)
keymap.set(
  "<C-t>",
  function(ctx?: contracts.KeyContext) M.back(ctx.count or 1) end,
  {view = "textbuf", desc = "Help: back to where the last link was followed from", repeatable = false}
)
keymap.set(
  "K",
  function()
    if is_help(textbuf.buf() as contracts.LayoutBuffer) then
      return M.keyword()
    end
    commands.run("describe")
  end,
  {
    view = "textbuf",
    role = "describe",
    desc = "Look up the word under the cursor in help (`:help`)",
    repeatable = false,
  }
)

--- True when Markdown `body` may hold a code that starts with the word
--- `word`: the word after a backtick and before a backtick or a blank, or
--- after two backticks for a word that holds one.
local function holds_code(body: string, word: string): boolean
  if word:find("`", 1, true) then
    return body:find("`` " .. word, 1, true) ~= nil
  end
  for _, after in ipairs({"`", " ", "\n"}) do
    if body:find("`" .. word .. after, 1, true) then
      return true
    end
  end
  return false
end

--- The first place in help that names `text` as code, in the page `source`
--- (with the text `body`), or nil.
local function mention_in(source: Source, body: string, text: string): Tag
  if not holds_code(body, text:match("^%S+") or text) then
    return nil
  end
  for _, a in ipairs(md.anchors(md.parse(body), {width = M.width})) do
    if a.kind == "code" and names_code(a.text, text) then
      return {name = text, source = source, line = a.line}
    end
  end
  return nil
end

--- Find the first place in help that names each of `names` as code, the
--- manual's first, in one read of the pages. Only a page whose text holds
--- a code that starts with the first word of a name is scanned (a code can
--- go on over a line break), and no page is made into lines. The index
--- keeps what it finds. The search stops at the first name that is found,
--- as the names after it are not needed.
local function find_mentions(index: Index, names: {string})
  local open: {string} = {}
  for _, text in ipairs(names) do
    if index.mentions[text] then
      break
    end
    if not index.unmentioned[text] then
      open[#open + 1] = text
    end
  end
  if #open == 0 then
    return
  end
  for _, source in ipairs(index.sources) do
    local body = page_text(source)
    for _, text in ipairs(open) do
      if not index.mentions[text] then
        index.mentions[text] = mention_in(source, body, text)
      end
    end
    if index.mentions[open[1]] then
      return
    end
  end
  for _, text in ipairs(open) do
    if not index.mentions[text] then
      index.unmentioned[text] = true
    end
  end
end

--- Where the help of the first of `names` is: a tag, else where it is
--- named. Nil when there is none.
local function place_for(names: {string}): Tag
  local index = build_now()
  for _, name in ipairs(names) do
    if index.tags[name] then
      return index.tags[name]
    end
  end
  find_mentions(index, names)
  for _, name in ipairs(names) do
    if index.mentions[name] then
      return index.mentions[name]
    end
  end
  return nil
end

--- Go to the help of the first of `names` that is a tag, else to where the
--- first of them is named; say so when none is.
local function help_for(names: {string}, shown: string): contracts.Window
  local at = place_for(names)
  if at then
    return M.jump(at)
  end
  paw.notify("no help for " .. shown .. ": `:helpgrep " .. shown .. "` searches every page", "warn")
  return nil
end

local function names_of(map: Map): {string}, string
  local human = keymap.human(map.lhs)
  local names = {keymap.spoken(map.lhs), human, map.lhs}
  local rhs = map.rhs
  if rhs is string then
    names[#names + 1] = ":" .. rhs:match("^%S+")
  end
  return names, human
end

--- The help for a key mapping: of its keys, else of the command it runs
--- (what `Ctrl-]` does in the keys picker).
function M.for_map(map: Map): contracts.Window
  local names, human = names_of(map)
  return help_for(names, human)
end

--- The section of help that `for_map` would go to, as at most `rows` lines
--- `{ text, style }` wrapped to `width`. It is for a pane next to a list of keys.
--- The name of the page comes first. Nil when there is no help for the key.
function M.excerpt_for_map(map: Map, width: integer, rows: integer): {contracts.PageLine}
  local at = place_for((names_of(map)))
  if not at then
    return nil
  end
  local out: {contracts.PageLine} = {{text = at.source.title or at.source.name, style = "HelpSection"}, {text = ""}}
  local lines = M.page(at.source).lines
  local blank = 0
  for row = (M.place(at)), #lines do
    local text = lines[row].text
    blank = text:match("%S") and 0 or blank + 1
    if blank == 2 then
      break
    end
    for _, part in ipairs(util.wrap(text, width)) do
      if #out >= rows then
        return out
      end
      out[#out + 1] = {text = part}
    end
  end
  return out
end

--- The help for a command (what `Ctrl-]` does in the commands picker).
function M.for_command(name: string): contracts.Window
  return help_for({":" .. name, name}, ":" .. name)
end

-- The key line of a help window: its own keys, not those that edit.
local keybar = paw.ui.keybar
local text_keys = keybar.lines.textbuf and keybar.lines.textbuf.n
keybar.set(
  "textbuf",
  "n",
  function(): KeyRows
    if is_help(textbuf.buf() as contracts.LayoutBuffer) then
      return {
        {"<C-]>", "follow"},
        {"<C-t>", "back"},
        {"K", "look up"},
        {"-", "contents"},
        {"v", "select"},
        {"y", "yank"},
        {"?", "keys"},
      }
    end
    if text_keys is KeyRows then
      return text_keys
    end
    return text_keys and (text_keys as KeyRowsFn)() or {}
  end
)

commands.define(
  "helpgrep",
  function(ctx: commands.Context): commands.Result M.grep(ctx.args[1] as string) end,
  {
    desc = "Every line of help that holds the words, in the quickfix list: `helpgrep stretch`",
    raw = true,
  }
)

--- What `:help` completes: the tags, ranked as `:help` ranks them.
function M.complete(rest: string): commands.Candidates
  local out: commands.Candidates = {ranked = true}
  if not rest:match("%S") then
    return out
  end
  for _, tag in ipairs(M.find(rest, 200)) do
    out[#out + 1] = {text = tag.name, desc = tag.source.title or tag.source.name}
  end
  return out
end

--- The topic of help for a view, for the key line: its `help` field, a
--- section of the manual, or the page of its extension.
function M.topic_of(view: string): string
  if view == "textbuf" and is_help(textbuf.buf() as contracts.LayoutBuffer) then
    return "help"
  end
  local v = paw.ui.views:get(view)
  if v and v.help then
    return v.help
  end
  return M.view_topics[view] or (paw.ext.loaded[view] and view) or nil
end

M.view_topics = {
  arrange = "arrange-view",
  pianoroll = "piano-roll",
  mixer = "mixer",
  devices = "devices-view",
  textbuf = "lists-edited-as-text",
  qflist = "quickfix-list",
}

return M
