--- The commands and the keys of windows, buffers and tabs, and the empty
--- buffer type. paw/layout.tl owns the windows, the buffers and the tabs.
local api = require("paw.api")
local events = require("paw.events")
local type kernel = require("paw.events.kernel")
local options = require("paw.options")
local seats = require("paw.seats")
local view_state = require("paw.view_state")
local command_registry = require("paw.command")
local type contracts = require("paw.contracts")
local M = require("paw.layout")
local type UiModule = require("paw.ui")
local type CanvasModule = require("paw.canvas")

local type Buffer = contracts.LayoutBuffer
local type Result = command_registry.Result
local type SpecNode = M.SpecNode
local opt = options.opt

local record SeatOpened
  seat: integer
end
local project_saving: events.Event<kernel.Nothing> = events.event("project.saving")
local seat_opened: events.Event<SeatOpened> = events.event("seat.opened")

local record C
  setup: function()
end

local function ui(): UiModule
  return paw.ui as UiModule
end

local function canvas_of(): CanvasModule
  return paw.canvas as CanvasModule
end

--- What a command of this module gets: the arguments as words.
local type Ctx = command_registry.Context

--- Say that `name` names no buffer, or why its buffer type refused it.
local function no_buffer(name: string | number | boolean, refused?: string)
  paw.notify(refused or "no buffer `" .. tostring(name) .. "`: `:ls` lists them", "warn")
end

--- Make the empty buffer type, the commands and the keys. Run once the
--- default commands are there, as some of these take over their short names.
function C.setup()
  local command, alias = command_registry.define, command_registry.alias
  local map = paw.keymap.set

  -- An empty window shows the start page: what `:vnew` and `:tabnew` open.
  (require as function(string))("paw.views.start")

  options.define("splitright", true)
  options.define("splitbelow", true)
  options.define("layout", "")

  local names = function(_: string, _: command_registry.Info): {string | command_registry.Candidate}
    return M.buffer_names() as {string | command_registry.Candidate}
  end

  -- What a split without a name shows, as Vim shows the same buffer: a
  -- buffer of a type with many (a text list) again, a view with a state
  -- for each window again (from where this window is); a view shown in
  -- one window at a time leaves the new window empty, on the start page.
  local function same_buffer(): string, Buffer
    local buf = M.buf_of(M.current())
    if not buf then
      return "empty"
    end
    if not buf.single or not M.one_window(buf.type) then
      return buf.type, buf
    end
    return "empty"
  end

  local function split(vertical: boolean, empty?: boolean): function(ctx: Ctx): Result
    return function(ctx: Ctx): Result
      local name = ctx.args[1]
      local view, buf, target: string, Buffer, string = "empty", nil, nil
      if name ~= nil then
        local refused: string
        view, buf, target, refused = M.resolve(name as string)
        if not view then
          no_buffer(name, refused)
          return
        end
      elseif not empty then
        view, buf = same_buffer()
      end
      local made, why = M.split(
        {vertical = vertical, view = view, buf = buf and not buf.single and buf.id or nil, target = target}
      )
      if not made then
        paw.notify(why, "warn")
      end
    end
  end
  command(
    "split",
    split(false),
    {
      desc = "Split the window in two, one above the other, the new one showing a buffer: `sp roll`, or the same buffer without a name (the arrange view and the piano roll show each other, any other view leaves an empty window)",
      complete = names,
    }
  )
  command(
    "vsplit",
    split(true),
    {
      desc = "Split the window in two side by side, the new one showing a buffer: `vs roll`, or the same buffer without a name (see `split`)",
      complete = names,
    }
  )
  alias("sp", "split")
  alias("vs", "vsplit")
  command("vnew", split(true, true), {desc = "A new empty window beside this one"})

  --- Close the window, or the float, that has the keyboard. A curve that
  --- took the place of a view in its window gives the window back instead.
  local function close_window(): boolean
    if ui().float then
      ui().close()
      return true
    end
    local win = M.current()
    if win and win.view == "curve" and win.alt and win.alt.view ~= "curve" then
      return M.alternate(win) ~= nil
    end
    -- A view in a window of the graphical frontend closes with it.
    local u = ui()
    local docked = M.find(u.layout, u.focused)
    if not (docked and not docked.hidden) and canvas_of().open_views[u.focused] then
      u.close()
      return true
    end
    return M.close()
  end
  command(
    "close",
    function(): Result
      if not close_window() then
        paw.notify("the last window does not close: `:q` quits", "warn")
      end
    end,
    {desc = "Close the window; a panel's comes back where it was"}
  )
  -- A view's own name goes to it: `:arrange`, `:mixer`, `:roll`.
  for _, view in ipairs({"arrange", "mixer", "pianoroll"}) do
    local word = M.names[view] or view
    if ui().views:get(view) and not command_registry.get(word) then
      command(word, function(): Result ui().focus(view) end, {desc = "Show " .. M.titles[view] .. " and go to it"})
    end
  end
  command("only", function(): Result M.only() end, {desc = "Close every window but this one"})
  -- `:q` closes the window, and quits from the last one.
  command(
    "q",
    function(): Result
      if not close_window() then
        command_registry.run("quit")
      end
    end,
    {desc = "Close the window; in the last one, quit unless there are unsaved changes"}
  )
  command(
    "q!",
    function(): Result
      if not close_window() then
        command_registry.run("quit!")
      end
    end,
    {desc = "Close the window; in the last one, quit without saving", key = "ZQ", hint = "Quit without saving"}
  )
  -- `:e roll` shows a buffer here; `:e song` opens a project.
  command(
    "e",
    function(ctx: Ctx): Result return command_registry.run("edit", ctx.args, ctx) end,
    {
      desc = "Show a buffer in this window: `e roll`; or open a file as `open` does: `e song`, `e song.mid`, `e take.wav`",
      complete = function(_: string, info: command_registry.Info): {string | command_registry.Candidate}
        return info.index == 1 and M.buffer_names() as {string | command_registry.Candidate} or {}
      end,
      paths = "openable",
    }
  )
  -- `:e!` as in Vim: the saved project again, or another, without the unsaved work.
  paw.project.allow_discard("e")

  local function listed_step(step: integer)
    local list = M.buffers_list()
    if #list == 0 then
      return
    end
    local here = M.buf_of(M.current())
    local at = 0
    for i, buf in ipairs(list) do
      if buf == here then
        at = i
      end
    end
    local buf = list[(at - 1 + step) % #list + 1]
    if at == 0 and step < 0 then
      buf = list[#list]
    end
    M.show_in(M.current(), buf.type, not buf.single and buf.id or nil)
  end
  command(
    "buffer",
    function(ctx: Ctx): Result
      if ctx.args[1] == "#" then
        M.alternate()
        return
      end
      local view, buf, target, refused = M.resolve(ctx.args[1] as string)
      if not view then
        no_buffer(ctx.args[1], refused)
        return
      end
      M.show_in(M.current(), view, buf and not buf.single and buf.id or nil, target)
    end,
    {
      desc = "Show a buffer in this window, by name or number: `b roll`, `b 3`; `b #` what it showed before",
      complete = names,
    }
  )
  alias("b", "buffer")
  command(
    "bnext", function(ctx: Ctx): Result listed_step(ctx.count or 1) end, {desc = "Show the next buffer in this window"}
  )
  command(
    "bprevious",
    function(ctx: Ctx): Result listed_step(-(ctx.count or 1)) end,
    {desc = "Show the previous buffer in this window"}
  )
  alias("bn", "bnext")
  alias("bp", "bprevious")
  command(
    "bdelete",
    function(ctx: Ctx): Result
      if ctx.args[1] == nil then
        local win = M.current()
        local here = M.buf_of(win)
        if here then
          M.buf_delete(here)
        else
          M.close(win)
          paw.notify(":bd closes the window of " .. M.called(win.view))
        end
        return
      end
      local _, buf, _, refused = M.resolve(ctx.args[1] as string)
      if not buf then
        no_buffer(ctx.args[1], refused)
        return
      end
      M.buf_delete(buf)
    end,
    {desc = "Close every window of a buffer (this one's without a name); an empty one is forgotten", complete = names}
  )
  alias("bd", "bdelete")
  command(
    "buffers",
    function(): Result
      local here = M.buf_of(M.current())
      local on_screen: {integer: boolean} = {}
      for _, t in ipairs(ui().tabs) do
        for _, win in ipairs(M.windows(t.layout)) do
          local buf = M.buf_of(win)
          if buf then
            on_screen[buf.id] = true
          end
        end
      end
      local lines: {string | contracts.PageLine} = {}
      for _, buf in ipairs(M.buffers_list()) do
        local flags = (buf == here and "%" or " ") .. (on_screen[buf.id] and "a" or "h")
        lines[#lines + 1] = string.format("%3d %s  %-14s %s", buf.id, flags, buf.name, M.title(buf))
      end
      lines[#lines + 1] = {
        text = "% this window's   a in a window   h in none; `:b <name>` shows one here, `:vs <name>` beside",
        style = "Dim",
      }
      -- A project kept in a folder: its files, each a buffer that `:w`
      -- writes, `+` when it differs from the disk.
      local files = api.project_files()
      if #files > 0 then
        lines[#lines + 1] = ""
        lines[#lines + 1] = {text = "Files", style = "Title"}
        local changed = 0
        for _, f in ipairs(files) do
          if f.modified then
            changed = changed + 1
          end
          lines[#lines + 1] = string.format("  %s  %-10s %s", f.modified and "+" or " ", f.what, f.path)
        end
        lines[#lines + 1] = {
          text = string.format(
            "+ differs from the disk (%d); `:w` writes this window's files, `:wa` all of them", changed
          ),
          style = "Dim",
        }
      end
      ui().page("Buffers", lines)
    end,
    {desc = "List the buffers"}
  )
  alias("ls", "buffers")

  command(
    "tabnew",
    function(ctx: Ctx): Result
      local name = ctx.args[1]
      local view, buf, target, refused: string, Buffer, string, string
      if name ~= nil then
        view, buf, target, refused = M.resolve(name as string)
        if refused then
          no_buffer(name, refused)
          return
        end
      end
      -- `:tabnew mixer` shows the mixer in it, `:tabnew roll://7` the piano
      -- roll on clip 7; any other word names it.
      M.tab_new(
        name ~= nil and tostring(name) or nil, view or nil, nil, buf and not buf.single and buf.id or nil, target
      )
    end,
    {
      desc = "A new tab: `tabnew Mix` named, `tabnew mixer` showing the mixer, `tabnew roll://riff` the piano roll on the clip riff",
      complete = names,
    }
  )
  command(
    "tabclose",
    function(ctx: Ctx): Result
      local n = ctx.args[1] and tonumber(ctx.args[1]) as integer
      if ctx.args[1] and not (n and ui().tabs[n]) then
        paw.notify("no tab " .. tostring(ctx.args[1]), "warn")
        return
      end
      if not M.tab_close(n) then
        paw.notify("the last tab does not close", "warn")
      end
    end,
    {desc = "Close the tab, or tab n: `tabclose 2`"}
  )
  -- As in Vim: `:tabmove` to the end, `:tabmove 0` to the start,
  -- `:tabmove 2` after tab 2, `:tabmove +1` and `:tabmove -1` one on or back.
  command(
    "tabmove",
    function(ctx: Ctx): Result
      local u = ui()
      local text = ctx.args[1] and tostring(ctx.args[1])
      local to: integer
      if not text then
        to = #u.tabs
      else
        local sign, digits = text:match("^([%+%-]?)(%d*)$")
        if not sign or (sign == "" and digits == "") then
          paw.notify("usage: tabmove, tabmove 0, tabmove 2, tabmove +1, tabmove -1", "warn")
          return
        end
        local n = tonumber(digits) as integer or 1
        if sign == "+" then
          to = u.tab + n
        elseif sign == "-" then
          to = u.tab - n
        else
          to = n < u.tab and n + 1 or n
        end
      end
      if to < 1 or to > #u.tabs then
        paw.notify("no place " .. text .. " for the tab", "warn")
        return
      end
      M.tab_move(to)
    end,
    {desc = "Move the tab: `tabmove` to the end, `tabmove 0` to the start, `tabmove 2` after tab 2, `tabmove +1`"}
  )
  command(
    "tabnext",
    function(ctx: Ctx): Result
      local n = tonumber(ctx.args[1]) as integer
      if n then
        M.tab_go(n)
        return
      end
      M.tab_step(ctx.count or 1)
    end,
    {desc = "The next tab, or tab n: `tabn 2`", key = "gt", hint = "The next tab"}
  )
  command(
    "tabprevious",
    function(ctx: Ctx): Result M.tab_step(-((tonumber(ctx.args[1]) as integer) or ctx.count or 1)) end,
    {desc = "The previous tab", key = "gT"}
  )
  alias("tabn", "tabnext")
  alias("tabp", "tabprevious")
  command(
    "tabs",
    function(): Result
      local lines: {string | contracts.PageLine} = {}
      local here = M.current()
      for i, t in ipairs(ui().tabs) do
        lines[#lines + 1] = {
          text = "Tab " .. i .. (t.name and " " .. t.name or "") .. (i == ui().tab and "  (this one)" or ""),
          style = "Title",
        }
        for _, win in ipairs(M.windows(t.layout)) do
          local buf = M.buf_of(win)
          if buf and M.focusable(win.view) then
            lines[#lines + 1] = string.format("  %s %s", win == here and ">" or " ", buf.name)
          end
        end
      end
      ui().page("Tabs", lines)
    end,
    {desc = "List the tabs and their windows"}
  )

  -- `:resize 20`, `:resize +5`, `:vertical resize -10`.
  local function resize(axis: string, text: string)
    local sign, digits = tostring(text or ""):match("^%s*([%+%-]?)(%d+)%s*$")
    if not digits then
      paw.notify("usage: resize 20, resize +5, resize -5", "warn")
      return
    end
    local n = tonumber(digits) as integer
    if sign == "-" then
      n = -n
    end
    if not M.resize(nil, axis, n, sign ~= "") then
      paw.notify("the window has nothing to share its " .. axis .. " with", "warn")
    end
  end
  command(
    "resize",
    function(ctx: Ctx): Result resize("height", ctx.args[1] as string) end,
    {desc = "Set the window's height, or change it: `resize 20`, `resize +5`", raw = true}
  )
  command(
    "vertical",
    function(ctx: Ctx): Result
      local rest = tostring(ctx.args[1] or ""):match("^%s*res[a-z]*%s+(.*)$")
      if not rest then
        paw.notify("usage: vertical resize 40, vertical resize +5", "warn")
        return
      end
      resize("width", rest)
    end,
    {desc = "Set the window's width, or change it: `vertical resize 40`, `vertical resize -5`", raw = true}
  )

  -- Window options: `:setlocal timebind`, `:setlocal notimebind`, `:setlocal timebind!`.
  local window_options: {string: boolean} = {timebind = true}
  command(
    "setlocal",
    function(ctx: Ctx): Result
      local word = tostring(ctx.args[1] or "")
      local name, flip = word:match("^(%a+)(!?)$")
      local value = true
      if name and name:sub(1, 2) == "no" and window_options[name:sub(3)] then
        name, value = name:sub(3), false
      end
      if not (name and window_options[name]) then
        local win = M.current()
        local text: {string} = {}
        for option in pairs(window_options) do
          text[#text + 1] = option .. "=" .. tostring(win and win.opts[option] or false)
        end
        paw.notify(table.concat(text, " "))
        return
      end
      if flip == "!" then
        value = not M.win.option(nil, name)
      end
      M.set_option(nil, name, value)
      paw.notify(name .. (value and " on" or " off") .. " in this window")
    end,
    {
      desc = "Set an option of this window: `setlocal timebind` scrolls and zooms it with the other time bound windows",
      complete = function(): {string | command_registry.Candidate} return {"timebind", "notimebind", "timebind!"} end,
    }
  )
  alias("setl", "setlocal")

  command(
    "layout",
    function(ctx: Ctx): Result
      local first, name = ctx.args[1], ctx.args[2]
      if first == nil then
        local list = M.layout_names()
        paw.notify(
          #list > 0 and "layouts: " .. table.concat(list, ", ")
            or "no layouts yet: `:layout save <name>` keeps the tabs and windows as they are"
        )
        return
      end
      if first == "save" then
        if name == nil then
          paw.notify("usage: layout save <name>", "warn")
          return
        end
        local ok, where = M.save(tostring(name))
        paw.notify(ok and "layout " .. tostring(name) .. " saved" or where, ok and "info" or "error")
        return
      end
      local ok, why = M.load(tostring(first))
      if not ok then
        paw.notify(why, "warn")
      end
    end,
    {
      desc = "Put back a layout of tabs and windows: `layout edit`; `layout save edit` keeps the one now",
      complete = function(_: string, info: command_registry.Info): {string | command_registry.Candidate}
        if info.index == 2 and info.words[1] == "save" then
          return M.layout_names() as {string | command_registry.Candidate}
        end
        if info.index > 1 then
          return {}
        end
        local out: {string | command_registry.Candidate} = {
          {text = "save", desc = "keep the tabs and windows as they are"}
        }
        for _, name in ipairs(M.layout_names()) do
          out[#out + 1] = name
        end
        return out
      end,
    }
  )

  local acts: {string: function(ctx: Ctx)} = {
    s = function() split(false)({args = {}}) end,
    v = function() split(true)({args = {}}) end,
    n = function() split(false, true)({args = {}}) end,
    c = function() command_registry.run("close") end,
    q = function() command_registry.run("q") end,
    o = function() M.only() end,
    x = function(ctx: Ctx) M.exchange(ctx.count) end,
    r = function() M.rotate(false) end,
    R = function() M.rotate(true) end,
    T = function()
      if not M.to_tab() then
        paw.notify("the only window is a tab already", "warn")
      end
    end,
    p = function()
      local t = M.tab()
      local win = t.prev and M.find_id(t.layout, t.prev)
      local cur = M.current()
      if win and win ~= cur and not win.hidden and M.focusable(win.view) then
        M.enter(win)
      elseif #M.focusable_windows() == 1 then
        M.leave_editor(cur)
      end
    end,
  }
  for _, dir in ipairs({"h", "j", "k", "l"}) do
    acts[dir] = function(ctx: Ctx)
      local win = M.neighbour(dir, ctx.count)
      if win then
        M.enter(win)
      end
    end
    acts[dir:upper()] = function() M.move_to_edge(dir:upper()) end
  end
  command(
    "wincmd",
    function(ctx: Ctx): Result
      local act = acts[tostring(ctx.args[1] or "")]
      if not act then
        paw.notify("usage: wincmd h, wincmd s, ... (what follows <C-w>)", "warn")
        return
      end
      act(ctx)
    end,
    {desc = "Do what <C-w> and a key do: `wincmd l` goes to the window on the right"}
  )

  local keys: {{string}} = {
    {"s", "Split the window, one above the other"},
    {"v", "Split the window, side by side"},
    {"n", "A new empty window above or below"},
    {"h", "The window on the left"},
    {"j", "The window below"},
    {"k", "The window above"},
    {"l", "The window on the right"},
    {"H", "Move the window to the far left"},
    {"J", "Move the window to the bottom"},
    {"K", "Move the window to the top"},
    {"L", "Move the window to the far right"},
    {"x", "Exchange the window with the next one"},
    {"r", "Rotate the windows of the row or column"},
    {"R", "Rotate them the other way"},
    {"T", "Move the window to a tab of its own"},
    {"p", "The window that had the keyboard before"},
    {"c", "Close the window"},
    {"q", "Close the window; in the last one, quit"},
    {"o", "Close every other window"},
  }
  for _, k in ipairs(keys) do
    map("<C-w>" .. k[1], "wincmd " .. k[1], {desc = k[2]})
  end
  map("<C-w>w", "view.next", {desc = "The next window"})
  map("<C-w>W", "view.prev", {desc = "The previous window"})
  -- The project keeps the tabs and windows of each kind of seat (the
  -- graphical window, a terminal: `paw.seats.kind`), and a default: those
  -- of the seat that saved it. Opening it gives each seat its own, else
  -- the default. A project saved before keeps one layout, the default.
  options.define("project_screen", true)
  events.on(
    project_saving,
    function()
      if not opt.project_screen then
        return
      end
      -- The fields that other modules keep there stay (the workspaces of
      -- paw/workspace.tl), also when the project has no layout yet.
      local screen = M.project_screen() or api.project_screen() or {}
      screen.seats = screen.seats or {}
      screen.default = M.capture(true)
      screen.seats[seats.kind()] = screen.default
      -- The other seats open now keep theirs too.
      for _, id in ipairs(seats.list()) do
        if id ~= seats.current then
          screen.seats[seats.kind(id)] = seats.within(id, M.capture, true)
        end
      end
      api.project_screen_set(screen)
    end
  )
  events.on(
    kernel.project_loaded,
    function()
      -- The folds of the piano roll and the lanes of an editor were the
      -- last project's: its notes and lanes.
      local function wide()
        for _, tw in ipairs(M.all_windows()) do
          view_state.set_roll_folds(tw.win.id, nil)
          tw.win.note_zoom, tw.win.lanes = nil, nil
        end
      end
      for _, id in ipairs(seats.list()) do
        if id == seats.current then
          wide()
        else
          seats.within(id, wide)
        end
      end
      if not opt.project_screen then
        return
      end
      local screen = M.project_screen()
      if not screen then
        return
      end
      for _, id in ipairs(seats.list()) do
        local mine = screen.seats[seats.kind(id)] or screen.default
        if mine then
          if id == seats.current then
            M.restore(mine as SpecNode)
          else
            seats.within(id, M.restore, mine as SpecNode)
          end
        end
      end
    end
  )
  -- A seat that opens after the project did (a window attached to it)
  -- takes the layout that the project keeps for its kind, if any.
  events.on(
    seat_opened,
    function(event: SeatOpened)
      if not opt.project_screen then
        return
      end
      local screen = M.project_screen()
      local mine = screen and screen.seats[seats.kind(event.seat)]
      if mine then
        paw.after_turn(function() seats.within(event.seat, M.restore, mine as SpecNode) end)
      end
    end
  )

  events.on(events.startup, function() M.start() end)
end

return C
