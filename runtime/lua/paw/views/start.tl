-- The start page: what an empty window shows (`:vnew`, `:tabnew`, a tab
-- left with no view). It is a buffer type, "empty", with a buffer for each
-- such window. It shows the transport, the recent projects (Enter opens
-- the one under the cursor) and how to show a view here. Nothing in paw
-- needs a window of a particular view: this page is what there is when a
-- window shows nothing.
local type contracts = require("paw.contracts")
local type RecentModule = require("paw.recent")
local type Window = contracts.Window
local type kernel = require("paw.events.kernel")
local type KeyContext = contracts.KeyContext
local api = paw.api
local util = paw.util
local layout = paw.layout

local record M
  move: function(win: Window, by: integer)
  open: function(win: Window)
end

-- The recent projects, read again at most each two seconds: the page is
-- drawn on every tick while the song plays.
local recent: {RecentModule.Entry} = {}
local read_at = -math.huge

local function projects(): {RecentModule.Entry}
  if not paw.recent then
    return {}
  end
  if api.now() - read_at > 2000 then
    recent, read_at = paw.recent.list(), api.now()
  end
  return recent
end

-- A project saved or opened is at the top of the list at once.
paw.on(kernel.project_saved, function() read_at = -math.huge end)
paw.on(kernel.project_loaded, function() read_at = -math.huge end)

local function home(path: string): string
  local dir = os.getenv("HOME")
  if dir and dir ~= "" and path:sub(1, #dir + 1) == dir .. "/" then
    return "~" .. path:sub(#dir + 1)
  end
  return path
end

-- What to type to show something here, each with what it shows.
local HINTS: {{string, string}} = {
  {":e arrange", "the arrange view: the parts in time"},
  {":e roll://riff", "the clip riff in the piano roll (or its number, roll://7)"},
  {":e mixer", "the mixer; also devices, session, and the views of extensions"},
  {":vs <view>", "a view beside this window (:sp <view> below it)"},
  {":tabnew <view>", "a new tab that shows a view"},
  {":e song", "open a project"},
  {":ls", "the buffers; :close closes this window, :only closes the others"},
}

--- The row of the cursor of a start page: a recent project, from 1.
local function row_of(win: Window): integer
  return math.tointeger(win.state.row) or 1
end

local function set_row(win: Window, row: integer)
  win.state.row = row
end

--- Where each part of the page is, in the rows of its body: the first row
--- of the projects, and how many show.
local function places(h: integer, n: integer): integer, integer
  local first = 4
  local room = math.max(0, h - first - #HINTS - 3)
  return first, math.min(n, math.max(n > 0 and 1 or 0, room))
end

local function render(win: Window, canvas: contracts.Buf, ctx: contracts.RenderContext)
  local body = paw.ui.titlebar(canvas, {name = "Start", context = "an empty window", focused = ctx.focused})
  local w, h = body.width, body.height
  local p, t = api.project_get(), api.transport_get()
  local at = paw.time.format(paw.time.local_beat(t.position))
  local where = t.playing and ("playing at " .. at) or ("stopped at " .. at)
  local line = string.format("%s  ·  %g bpm %d/%d  ·  %s", p.name, p.tempo, p.sig_num, p.sig_den, where)
  body:text(2, 1, util.fit(line, math.max(1, w - 4)), "Bright")
  local list = projects()
  set_row(win, math.floor(util.clamp(row_of(win), 1, math.max(1, #list))))
  local row = row_of(win)
  local first, shown = places(h, #list)
  body:text(2, first - 1, "Recent projects", "Title")
  if #list == 0 then
    body:text(4, first, util.fit("None yet: :e song opens one, :w song saves this one.", math.max(1, w - 6)), "Empty")
    shown = 1
  end
  local top = math.max(0, row - shown)
  for i = 1, #list > 0 and shown or 0 do
    local entry = list[top + i]
    if not entry then
      break
    end
    local y = first + i - 1
    local here = top + i == row
    if here and ctx.focused then
      body:fill(2, y, w - 4, 1, " ", "Selected")
    end
    local style = here and ctx.focused and "Selected" or "Normal"
    body:text(2, y, here and paw.draw.g.cursor or " ", here and ctx.focused and "SelectedMark" or "Accent")
    local name = util.fit(entry.name or "", 24)
    body:text(4, y, name, here and ctx.focused and "Selected" or "Bright")
    body:text(30, y, util.fit(home(entry.path), math.max(1, w - 32)), style)
  end
  local y = first + shown + 1
  body:text(2, y, "Show something here", "Title")
  for i, hint in ipairs(HINTS) do
    if y + i >= h then
      break
    end
    body:text(4, y + i, hint[1], "HintKey")
    body:text(22, y + i, util.fit(hint[2], math.max(1, w - 24)), "Empty")
  end
end

local record Start is contracts.Buftype
end

local start: Start = {
  listed = false,
  is_list = true,
  -- Numbered among the empty windows there are now, the lowest free
  -- number first, so a long session does not climb to `[No Name 14]`.
  bufname = function(_: string, buf: contracts.LayoutBuffer): string
    local taken: {string: boolean} = {}
    for _, other in pairs(layout.buffers) do
      if other ~= buf and other.type == "empty" then
        taken[other.name] = true
      end
    end
    local name, n = "[No Name]", 1
    while taken[name] do
      n = n + 1
      name = "[No Name " .. n .. "]"
    end
    return name
  end,
  title = function(): string return "Start" end,
  render = render,
  on_mouse = function(win: Window, event: contracts.MouseEvent): boolean
    local list = projects()
    local step = paw.mouse.wheel(event)
    if step then
      set_row(win, math.floor(util.clamp(row_of(win) + step, 1, math.max(1, #list))))
      return
    end
    if event.kind ~= "down" and event.kind ~= "double" then
      return
    end
    -- The body starts under the title row.
    local first, shown = places(math.floor(event.h or 0) - 1, #list)
    local row = event.y - 1 - first
    if row < 0 or row >= shown then
      return
    end
    set_row(win, math.floor(math.max(0, row_of(win) - shown) + row + 1))
    if event.kind == "double" then
      M.open(win)
    end
  end,
  keymaps = {
    ["<CR>"] = {function(ctx: KeyContext) M.open(ctx.win) end, desc = "Open the recent project under the cursor"},
  },
  motions = {
    j = {function(ctx: KeyContext) M.move(ctx.win, ctx.count or 1) end, desc = "The next recent project"},
    k = {function(ctx: KeyContext) M.move(ctx.win, -(ctx.count or 1)) end, desc = "The recent project above"},
  },
}
layout.buftype("empty", start)

--- Move the cursor of a start page `by` projects.
function M.move(win: Window, by: integer)
  if not win then
    return
  end
  set_row(win, math.floor(util.clamp(row_of(win) + by, 1, math.max(1, #projects()))))
end

--- Open the recent project under the cursor of a start page.
function M.open(win: Window)
  if not win then
    return
  end
  local entry = projects()[row_of(win)]
  if not entry then
    return paw.notify("no recent projects yet: `:e song` opens one", "warn")
  end
  if not paw.project.guard("open") then
    return
  end
  paw.recent.open(entry.path)
end

if paw.ui.keybar then
  paw.ui.keybar.set("empty", "n", {{"j", "next"}, {"k", "previous"}, {"<CR>", "open"}, {"?", "keys"}})
end

return M
