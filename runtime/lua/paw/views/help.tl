-- `:help all`: the keys that work where the cursor is, as one long list.
-- `?` shows them in a picker (paw/pick/sources.tl), and `:help` with a
-- topic opens the manual (paw/help.tl).

-- `modal` sends every key to `on_key`, bypassing the mappings behind the window.
local type contracts = require("paw.contracts")
local type KeymapModule = require("paw.keymap")
local type CommandsModule = require("paw.commands")
local type util = require("paw.util")
local type Buf = contracts.Buf
local type Map = KeymapModule.Map

--- A row of `:help all`: a section's title, a key and what it does, or
--- nothing for a gap.
local record KeyLine
  title: string
  key: string
  text: string
end

--- A view that scrolls a list of rows.
local interface Scrolling is contracts.View
  scroll: number
end

local record KeysView is Scrolling
  lines: {KeyLine}
end

--- A row of the pager: its text and its style.
local record PagerLine
  text: string
  style: string
end

local record Pager is Scrolling
  lines: {PagerLine}
  wrap: function(text: string, width: integer): {string}
end

local view: KeysView = {scroll = 0, lines = {}, modal = true, is_list = true}
paw.seats.fields(
  "help", view as {string: util.Data}, {"scroll", "lines"}, {scroll = 0, lines = {}} as {string: util.Data}
)

local function collect(target: string): {KeyLine}
  local lines: {KeyLine} = {}
  local function section(title: string, list: {Map})
    if #list == 0 then
      return
    end
    lines[#lines + 1] = {title = title}
    for _, map in ipairs(list) do
      local rhs = map.rhs
      local what = map.desc or (rhs is string and rhs) or "(function)"
      lines[#lines + 1] = {key = paw.keymap.human(map.lhs), text = what}
    end
    lines[#lines + 1] = {}
  end
  local function of(mode: KeymapModule.Mode, keep?: function(map: Map): boolean): {Map}, {Map}
    local own, global: {Map}, {Map} = {}, {}
    for _, map in ipairs(paw.keymap.list(mode, target)) do
      if not keep or keep(map) then
        table.insert(map.scope == "global" and global or own, map)
      end
    end
    return own, global
  end
  local function plain(map: Map): boolean
    return not map.operator and not map.motion
  end
  local function join(a: {Map}, b: {Map}): {Map}
    for _, map in ipairs(b) do
      a[#a + 1] = map
    end
    return a
  end
  local own, global = of("n", plain)
  section(target .. " view", own)
  section("everywhere", global)
  section(
    "motions: alone, after an operator, or to stretch a selection",
    join(of("n", function(map: Map): boolean return map.motion end))
  )
  section(
    "operators: then a motion or text object, twice for whole rows, or on a selection",
    join(of("n", function(map: Map): boolean return map.operator ~= nil end))
  )
  section(
    "text objects: after an operator, or in a selection",
    join(of("o", function(map: Map): boolean return map.object ~= nil end))
  )
  section(
    "on a selection (v, V, <C-v>)",
    join(
      of("x", function(map: Map): boolean return not map.motion and not map.object and not paw.keymap.has("n", map) end)
    )
  )
  section("insert mode", join(of("i")))
  return lines
end

function view:render(buf: Buf, _ctx: contracts.RenderContext)
  local rows = buf.height - 1
  self.scroll = paw.util.clamp(self.scroll, 0, math.max(0, #self.lines - rows))
  for row = 0, rows - 1 do
    local line = self.lines[row + 1 + math.floor(self.scroll)]
    if line and line.title then
      buf:text(1, row, line.title, "HelpSection")
    elseif line and line.key then
      buf:text(2, row, line.key, "HelpKey")
      buf:text(16, row, line.text, "Normal")
    end
  end
  buf:text(1, buf.height - 1, "j/k scroll   any other key closes   `:` runs any command by name", "Dim")
end

--- Scroll with `j` `k` and the pages; `:` goes on to the command line,
--- and any other key closes.
local function on_key(self: Scrolling, key: string): boolean
  if key == ":" then
    return false
  elseif key == "j" or key == "<Down>" then
    self.scroll = self.scroll + 1
  elseif key == "k" or key == "<Up>" then
    self.scroll = self.scroll - 1
  elseif key == "<C-d>" or key == "<PageDown>" then
    self.scroll = self.scroll + 10
  elseif key == "<C-u>" or key == "<PageUp>" then
    self.scroll = self.scroll - 10
  else
    paw.ui.close()
  end
end

local function on_mouse(self: Scrolling, event: contracts.MouseEvent): boolean
  if event.kind == "scroll_down" then
    self.scroll = self.scroll + 3
  end
  if event.kind == "scroll_up" then
    self.scroll = self.scroll - 3
  end
end

view.on_key = on_key as function(self: contracts.View, key: string): boolean
view.on_mouse = on_mouse as function(self: contracts.View, e: contracts.MouseEvent): boolean
paw.ui.view("help", view)

paw.command(
  "help",
  function(ctx: paw.command.Context)
    local topic = tostring(ctx.args[1] or ""):gsub("^%s+", ""):gsub("%s+$", "")
    if topic == "all" then
      local target = paw.ui.focused
      view.lines, view.scroll = collect(target), 0
      paw.ui.open("help", {title = "Keys · " .. tostring(target) .. " · all", width = 76, height = 30})
    end
    paw.help.open(topic)
  end,
  {
    desc = "The manual: `help` its contents, `help gU` a key, `help :s` a command, `help 'timebind'` an option, `help paw.qf` a module, `help key-rule` a section (<Tab> completes). `help all` lists every key",
    raw = true,
    complete = function(rest: string): CommandsModule.Candidates return paw.help.complete(rest) end,
  }
)

-- A scrollable list of text lines, used for `:messages` and similar. Lines
-- longer than the window go on over the next rows, indented.
local pager: Pager = {scroll = 0, lines = {}, modal = true, is_list = true}
paw.seats.fields(
  "pager", pager as {string: util.Data}, {"scroll", "lines"}, {scroll = 0, lines = {}} as {string: util.Data}
)

--- The first `n` characters of `text` (not bytes), and the rest.
local function split(text: string, n: integer): string, string
  local i, count = 1, 0
  while i <= #text and count < n do
    i = i + 1
    while i <= #text and text:byte(i) >= 128 and text:byte(i) < 192 do
      i = i + 1
    end
    count = count + 1
  end
  return text:sub(1, i - 1), text:sub(i)
end

local function length(text: string): integer
  local _, n = text:gsub("[^\128-\191]", "")
  return n
end

--- `text` cut into rows of at most `width` characters, at a space where
--- there is one after the indent, the rows after the first indented by two.
--- A word longer than the width is cut where the row ends.
local function wrap(text: string, width: integer): {string}
  local rows: {string} = {}
  while length(text) > width do
    local head, tail = split(text, width)
    local at = head:match("^.*() ")
    if tail:sub(1, 1) == " " then
      tail = tail:sub(2)
    elseif at and at > #text:match("^ *") then
      head, tail = text:sub(1, at - 1), text:sub(at + 1)
    end
    rows[#rows + 1] = head
    text = "  " .. tail
  end
  rows[#rows + 1] = text
  return rows
end

pager.wrap = wrap

function pager:render(buf: Buf, _ctx: contracts.RenderContext)
  local rows: {PagerLine} = {}
  for _, line in ipairs(self.lines) do
    for _, part in ipairs(wrap(line.text, math.max(8, buf.width - 2))) do
      rows[#rows + 1] = {text = part, style = line.style}
    end
  end
  self.scroll = paw.util.clamp(self.scroll, 0, math.max(0, #rows - buf.height))
  for row = 0, buf.height - 1 do
    local line = rows[row + 1 + math.floor(self.scroll)]
    if line then
      buf:text(1, row, line.text, line.style or "Normal")
    end
  end
end

pager.on_key, pager.on_mouse = view.on_key, view.on_mouse
paw.ui.view("pager", pager)

--- Show lines of text in a float. Each line is a string or
--- `{ text = ..., style = ... }`. With `opts.bottom`, it opens at the end.
--- `opts.width` and `opts.height` give its size (100 by 30). With
--- `opts.near_cursor`, it opens next to the cursor, not in the middle.
paw.ui.page = function(title: string, lines: {string | contracts.PageLine}, opts?: paw.ui.PageOptions)
  pager.lines, pager.scroll = {}, opts and opts.bottom and math.huge or 0
  for _, given in ipairs(lines) do
    local line: contracts.PageLine = given is contracts.PageLine and given or {text = given as string}
    for part in (tostring(line.text) .. "\n"):gmatch("([^\n]*)\n") do
      pager.lines[#pager.lines + 1] = {text = (part:gsub("\t", "  ")), style = line.style}
    end
  end
  opts = opts or {}
  paw.ui.open(
    "pager", {title = title, width = opts.width or 100, height = opts.height or 30, near_cursor = opts.near_cursor}
  )
end
