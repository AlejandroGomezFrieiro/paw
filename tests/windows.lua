-- Tests of windows, buffers and tabs in the terminal UI: splits, moving
-- between windows, sizes, tabs, views shown in one window at a time, time
-- bound windows, saved layouts and each seat's own. Loaded by
-- tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local K = paw._kernel
local L = paw.layout

local W, H = 160, 48

local function start() return T.start({ setup = T.restore_layout }) end

--- The buffers of empty windows that paw keeps.
local function empties()
  local n = 0
  for _, buf in pairs(L.buffers) do
    if buf.type == "empty" then n = n + 1 end
  end
  return n
end

--- The names of the buffers of the windows of the tab, in order.
local function windows()
  local out = {}
  for _, win in ipairs(L.windows(paw.ui.layout)) do
    out[#out + 1] = L.buf_of(win).name
  end
  return table.concat(out, " ")
end

local keys = T.keys

local function riff(start_beat)
  local t = paw.add_part({ name = "Keys" })
  local clip = t:add_clip({
    start = start_beat or 0,
    length = 8,
    name = "riff",
    notes = { { pitch = 60, start = 0, length = 1 } },
  })
  paw.cursor.set_part(t)
  return t, clip
end

test("on start the screen is laid out as it always was", function()
  start()
  eq(#paw.ui.tabs, 1, "one tab")
  eq(T.windows(W, H), "arrange", "the arrange view alone")
  local lines = api.ui_snapshot(W, H)
  eq(lines[1]:find("1 arrange", 1, true), nil, "no tab line with one tab")
  paw.ui.show("mixer")
  paw.ui.show("devices")
  eq(T.windows(W, H), "arrange devices inspector mixer", "the panels in their places, the inspector under the devices")
  local r = T.window_rects(W, H)
  eq(r.devices.x > r.arrange.x and r.devices.y == r.arrange.y, true, "the device panel beside the arrange view")
  eq(r.mixer.y > r.arrange.y, true, "the mixer below")
end)

test(":vs roll puts the piano roll beside the arrange view, both drawn and both usable", function()
  start()
  local t, clip = riff()
  paw.ui.views:get("pianoroll").clip_id = clip.id
  T.sized(W, H, function() keys(":vs roll<CR>") end)
  eq(paw.ui.focused, "pianoroll", "the new window has the keyboard")
  local r = T.window_rects(W, H)
  eq(r.pianoroll ~= nil and r.arrange ~= nil, true, "both on screen")
  eq(r.pianoroll.y, r.arrange.y, "side by side")
  eq(r.pianoroll.x > r.arrange.x, true, "the roll on the right")
  eq(math.abs(r.pianoroll.w - r.arrange.w) <= 1, true, "each half the width: " .. r.arrange.w .. " " .. r.pianoroll.w)
  local text = T.screen(W, H)
  eq(text:find("Keys", 1, true) ~= nil, true, "the arrange view draws its part")
  eq(text:find("riff", 1, true) ~= nil, true, "the roll draws its clip")
  eq(text:find("cannot draw", 1, true), nil, "neither failed")
  local roll = paw.ui.views:get("pianoroll")
  local pitch = roll.pitch
  keys("k")
  eq(roll.pitch, pitch + 1, "keys in the roll move its cursor")
  keys("<C-w>h")
  eq(paw.ui.focused, "arrange", "Ctrl-w h goes to the arrange view")
  paw.add_part({ name = "Bass" })
  paw.cursor.set_part(t)
  keys("j")
  eq(paw.cursor.part().name, "Bass", "and keys there move its cursor")
  keys("<C-w>l")
  eq(paw.ui.focused, "pianoroll", "Ctrl-w l back to the roll")
  -- Opening a clip shows it in the window the roll is in.
  paw.ui.focus("arrange")
  roll:edit(clip)
  eq(T.windows(W, H), "arrange pianoroll", "the roll stays where it was put")
end)

test('with editor_open = "split" Enter on a clip opens the piano roll below the arrange view', function()
  start()
  paw.opt.editor_open = "split"
  local _, clip = riff()
  paw.ui.views:get("pianoroll"):edit(clip)
  local r = T.window_rects(W, H)
  eq(r.pianoroll.y > r.arrange.y and r.pianoroll.x == r.arrange.x, true, "below")
  eq(paw.ui.focused, "pianoroll", "with the keyboard")
  keys("<C-w>c")
  eq(T.windows(W, H), "arrange", "Ctrl-w c closes it")
  eq(paw.ui.focused, "arrange", "and the keyboard goes back")
  paw.ui.views:get("pianoroll"):edit(clip)
  eq(T.windows(W, H), "arrange pianoroll", "it comes back where it was")
end)

test(
  "a view without a state for each window is in one window at a time: showing it in another moves it there",
  function()
    start()
    riff()
    -- A view of one state, as an extension may make.
    if not paw.ui.views:get("single") then
      paw.ui.view("single", { render = function(_, buf) buf:text(0, 0, "single") end })
    end
    T.sized(W, H, function()
      keys(":vs single<CR>")
      keys("<C-w>h")
      keys(":sp single<CR>")
    end)
    eq(T.windows(W, H), "arrange single", "one window of it, now below the arrange view")
    local r = T.window_rects(W, H)
    eq(r.single.x == r.arrange.x and r.single.y > r.arrange.y, true, "below it")
    eq(
      paw.ui.message and paw.ui.message.text:find("moved", 1, true) ~= nil,
      true,
      "with a message: " .. tostring(paw.ui.message and paw.ui.message.text)
    )
    keys(":e roll<CR>")
    eq(T.windows(W, H), "arrange pianoroll", ":e shows another buffer in the window")
  end
)

test("a size that is a fraction and a share with a field of a view's own still lay the screen out", function()
  start()
  if not paw.ui.views:get("shares") then
    paw.ui.view("shares", {
      render = function(_, buf) buf:text(0, 0, "shares") end,
      share = { most = 0.9, mine = "a field that the layout does not read" },
    })
  end
  T.sized(W, H, function() keys(":vs shares<CR>") end)
  L.find(paw.ui.layout, "shares").size = 12.5
  eq(T.window_rects(W, H).shares.w, 12, "the size is floored")
  eq(T.screen(W, H):find("shares", 1, true) ~= nil, true, "the frame draws")
end)

test("splits, empty windows, closing, only, and :q closing a window before it quits", function()
  start()
  local quits = 0
  local quit = api.quit
  api.quit = function() quits = quits + 1 end
  local ok, err = pcall(function()
    T.sized(W, H, function()
      keys(":vnew<CR>")
      eq(T.windows(W, H), "arrange empty", ":vnew opens an empty window")
      eq(T.screen(W, H):find("Show something here", 1, true) ~= nil, true, "the start page, which says what to do")
      keys("<C-w>s")
      eq(T.windows(W, H), "arrange empty empty", "Ctrl-w s splits it")
      keys("<C-w>o")
      eq(T.windows(W, H), "empty", "Ctrl-w o keeps only it")
      keys(":e arrange<CR>")
      eq(T.windows(W, H), "arrange", "the arrange view shown in it")
      keys(":vs mixer<CR>")
    end)
    keys(":q<CR>")
    eq(T.windows(W, H), "arrange", ":q closes the window")
    eq(quits, 0, "and does not quit")
    keys(":close<CR>")
    eq(T.windows(W, H), "arrange", "the last window does not close")
    keys(":q<CR>")
    eq(quits, 1, "and :q in it quits")
  end)
  api.quit = quit
  if not ok then error(err, 0) end
  eq(empties(), 0, "empty buffers are forgotten with their windows")
end)

test("Ctrl-w moves between windows, moves them, exchanges and rotates them", function()
  start()
  riff()
  T.sized(W, H, function()
    keys(":vs roll<CR>")
    keys(":sp mixer<CR>")
  end)
  eq(T.windows(W, H), "arrange pianoroll mixer", "three windows")
  local r = T.window_rects(W, H)
  eq(r.mixer.x == r.pianoroll.x and r.mixer.y > r.pianoroll.y, true, "the mixer below the roll")
  keys("<C-w>k")
  eq(paw.ui.focused, "pianoroll", "Ctrl-w k goes up")
  keys("<C-w>j")
  eq(paw.ui.focused, "mixer", "Ctrl-w j goes down")
  keys("<C-w>h")
  eq(paw.ui.focused, "arrange", "Ctrl-w h goes left")
  keys("<C-w>p")
  eq(paw.ui.focused, "mixer", "Ctrl-w p goes back to the window before")
  keys("<C-w>w")
  eq(paw.ui.focused, "arrange", "Ctrl-w w goes round")
  keys("<C-w>l")
  keys("<C-w>x")
  eq(T.windows(W, H), "arrange mixer pianoroll", "Ctrl-w x exchanges the roll and the mixer")
  eq(paw.ui.focused, "pianoroll", "the keyboard stays with the roll")
  keys("<C-w>r")
  eq(T.windows(W, H), "arrange pianoroll mixer", "Ctrl-w r rotates them")
  keys("<C-w>J")
  r = T.window_rects(W, H)
  eq(r.pianoroll.x, 0, "Ctrl-w J: the roll along the bottom")
  eq(r.pianoroll.w, W, "the whole width")
  eq(r.pianoroll.y > r.arrange.y and r.pianoroll.y > r.mixer.y, true, "below the others")
  keys("<C-w>K")
  r = T.window_rects(W, H)
  eq(r.pianoroll.y, 0, "Ctrl-w K: along the top")
  keys("<C-w>L")
  r = T.window_rects(W, H)
  eq(r.pianoroll.x + r.pianoroll.w, W, "Ctrl-w L: along the right")
  eq(r.pianoroll.h, H - 2, "the whole height")
  keys("<C-w>H")
  r = T.window_rects(W, H)
  eq(r.pianoroll.x, 0, "Ctrl-w H: along the left")
end)

test("windows are resized by keys, by :resize and by dragging their border", function()
  start()
  riff()
  T.sized(W, H, function()
    keys(":vs roll<CR>")
    keys(":vertical resize 50<CR>")
    eq(T.window_rects(W, H).pianoroll.w, 50, ":vertical resize sets the width")
    keys(":vertical resize -10<CR>")
    eq(T.window_rects(W, H).pianoroll.w, 40, "and changes it")
    keys("4<C-w>>")
    eq(T.window_rects(W, H).pianoroll.w, 48, "Ctrl-w > with a count, two columns a step")
    keys("<C-w>=")
    local r = T.window_rects(W, H)
    eq(math.abs(r.pianoroll.w - r.arrange.w) <= 1, true, "Ctrl-w = makes them equal")
    keys(":sp mixer<CR>")
    keys(":resize 20<CR>")
    eq(paw.opt.mixer_height, 20, "a panel's height is its option")
    keys(":resize +2<CR>")
    eq(paw.opt.mixer_height, 22, "and grows")
    paw.opt.mixer_height = 12
    -- The rule between the arrange view and the roll, dragged.
    T.screen(W, H)
    local border = T.window_rects(W, H).pianoroll.x
    paw.ui.mouse({ kind = "down", button = "left", x = border, y = 10 })
    paw.ui.mouse({ kind = "drag", button = "left", x = 100, y = 10 })
    paw.ui.mouse({ kind = "up", button = "left", x = 100, y = 10 })
    r = T.window_rects(W, H)
    eq(r.arrange.w, 100, "dragging the border resizes")
    eq(r.pianoroll.x, 100, "both sides")
    -- A click in a window gives it the keyboard.
    T.screen(W, H)
    paw.ui.mouse({ kind = "down", button = "left", x = 5, y = 5 })
    paw.ui.mouse({ kind = "up", button = "left", x = 5, y = 5 })
    eq(paw.ui.focused, "arrange", "a click focuses the window")
  end)
end)

test("Ctrl-w + resizes a window only, never the parts", function()
  start()
  keys("<C-w>+")
  eq(paw.api.view_zoom(L.current().id), nil, "alone: no taller parts (that is Ctrl-=)")
  T.sized(W, H, function()
    keys(":sp mixer<CR>")
    keys("<C-w>k")
    local before = T.window_rects(W, H).arrange.h
    keys("<C-w>+")
    eq(T.window_rects(W, H).arrange.h, before + 1, "the window")
  end)
end)

test("Ctrl-w _ gives a window the tab and puts the others back", function()
  start()
  riff()
  T.sized(W, H, function() keys(":vs roll<CR>") end)
  keys("<C-w>_")
  eq(T.windows(W, H), "pianoroll", "the roll alone")
  keys("<C-w>_")
  eq(T.windows(W, H), "arrange pianoroll", "and back")
  eq(paw.ui.focused, "pianoroll", "with the keyboard where it was")
end)

test("q in a list shows the view from before with the keys, also when the list fills the screen", function()
  for _, row in ipairs({
    { ":copen<CR>", "beside the arrange view" },
    { ":copen<CR><C-w>_", "with the whole tab" },
    { ":copen<CR>:only<CR>", "alone in the tab" },
    { ":e quickfix<CR>", "in place of the arrange view" },
    { ":tabnew quickfix<CR>gt:tabclose<CR>", "in the only tab, with no window before" },
  }) do
    start()
    riff()
    keys(row[1])
    eq(paw.ui.focused, "qflist", row[2] .. ": the list has the keys")
    keys("q")
    eq(T.windows(W, H) .. " · " .. paw.ui.focused, "arrange · arrange", row[2])
  end
end)

test("a window with the whole tab gives the others back when another window gets the keys", function()
  for _, row in ipairs({
    { "<C-w>p", "arrange qflist · arrange" },
    { ":arrange<CR>", "arrange qflist · arrange" },
    { "<C-w>c", "arrange · arrange" },
    { ":only<CR>", "qflist · qflist" },
  }) do
    start()
    riff()
    keys(":copen<CR><C-w>_")
    keys(row[1])
    eq(T.windows(W, H) .. " · " .. paw.ui.focused, row[2], row[1])
  end
end)

test("a project opens with the keys in an editor, not in the list that had them", function()
  for i, row in ipairs({
    { ":copen<CR>", "arrange qflist · arrange", "a list beside the arrange view" },
    { ":copen<CR><C-w>_", "arrange qflist · arrange", "a list with the whole tab" },
    { ":copen<CR>:only<CR>", "arrange qflist · arrange", "a list alone" },
    { ":vs roll<CR>", "arrange pianoroll · pianoroll", "the roll keeps the keys" },
    { ":vs graph<CR>", "arrange graph · graph", "the graph beside the arrange view keeps the keys" },
    { ":e graph<CR>:only<CR>", "graph · graph", "the graph alone keeps the keys" },
    { ":e mixer<CR>:only<CR>:copen<CR>", "mixer qflist · mixer", "a list under the mixer" },
    { ":vnew<CR>", "arrange empty · arrange", "the start page beside the arrange view" },
    { ":tabnew mixer<CR>:copen<CR>", "mixer qflist · mixer", "a list in the second tab" },
    { ":copen<CR>:tabnew mixer<CR>", "mixer · mixer", "a list in the tab that does not show" },
    { ":help all<CR>", "arrange textbuf · arrange", "a page of help" },
    { ":vs paw://parts<CR>", "arrange textbuf · textbuf", "a text that edits the parts keeps the keys" },
  }) do
    start()
    local part = riff()
    local dir = T.scratch .. "/opens" .. i
    T.sized(W, H, function() keys(row[1]) end)
    keys(":w " .. dir .. "<CR>")
    start()
    keys(":e " .. dir .. "<CR>")
    eq(T.windows(W, H) .. " · " .. paw.ui.focused, row[2], row[3])
    if paw.ui.focused == "arrange" then
      keys("M")
      eq(paw.part(part.id).mute, true, row[3] .. ": the first key edits the project")
    end
  end
end)

test("a project opens when the is_list of a view fails, and the view keeps the keys", function()
  start()
  riff()
  paw.ui.view("broken_list", {
    render = function(_, buf) buf:text(0, 0, "it") end,
    is_list = function() error("no list today", 0) end,
  })
  local dir = T.scratch .. "/opens-broken"
  keys(":vs broken_list<CR>")
  keys(":w " .. dir .. "<CR>")
  local before = #paw.ui.messages()
  keys(":e " .. dir .. "<CR>")
  local said = false
  for i = before + 1, #paw.ui.messages() do
    said = said or paw.ui.messages()[i].text == "no list today"
  end
  eq(said, true, "a message tells the error of the view")
  eq(paw.ui.focused, "broken_list", "the view has the keys")
end)

test("a project opens with the keys in the view of an extension that waits for its first use", function()
  start()
  riff()
  local root = T.scratch .. "/opens/waits"
  T.write_file(root .. "/manifest.lua", 'return { view = "waits" }')
  T.write_file(root .. "/init.lua", [[paw.ui.view("waits", { render = function(_, buf) buf:text(0, 0, "it") end })]])
  T.after(function() paw.ext.unload("waits", { force = true }) end)
  paw.ext.load(root)
  local dir = T.scratch .. "/opens-waiting"
  keys(":vs waits<CR>")
  keys(":w " .. dir .. "<CR>")
  start()
  paw.ext.unload("waits", { force = true })
  paw.ext.use(root)
  keys(":e " .. dir .. "<CR>")
  eq(paw.ui.focused, "waits", "the view has the keys")
  T.until_(function()
    T.screen(W, H)
    return paw.ext.loaded.waits
  end, "the view to load its extension")
  eq(T.windows(W, H) .. " · " .. paw.ui.focused, "arrange waits · waits", "and keeps them when it loads")
end)

test("a project that opens over another one puts the keys where its own screen had them", function()
  start()
  riff()
  local roll, list = T.scratch .. "/over-roll", T.scratch .. "/over-list"
  keys(":vs roll<CR>:w " .. roll .. "<CR>")
  start()
  riff()
  keys(":copen<CR>:w " .. list .. "<CR>")
  for _, row in ipairs({ { roll, "pianoroll" }, { list, "arrange" }, { roll, "pianoroll" } }) do
    keys(":e " .. row[1] .. "<CR>")
    eq(paw.ui.focused, row[2], row[1]:match("[^/]+$"))
  end
  paw.ui.open("mixer")
  paw.commands.exec("e " .. list)
  paw.flush()
  eq(paw.ui.focused, "mixer", "a float that is open keeps the keys")
  paw.ui.close()
  eq(paw.ui.focused, "arrange", "and gives them to the editor when it closes")
end)

test("tabs: :tabnew, gt and gT, a tab line, Ctrl-w T, :tabclose", function()
  start()
  riff()
  keys(":tabnew mixer<CR>")
  eq(#paw.ui.tabs, 2, "two tabs")
  eq(paw.ui.tab, 2, "in the new one")
  eq(T.windows(W, H), "mixer", "showing the mixer")
  eq(paw.ui.focused, "mixer", "with the keyboard")
  local lines = api.ui_snapshot(W, H)
  eq(
    lines[1]:find("1 arrange", 1, true) ~= nil and lines[1]:find("2 mixer", 1, true) ~= nil,
    true,
    "a tab line: " .. lines[1]
  )
  keys("gt")
  eq(paw.ui.tab, 1, "gt to the next tab, round the end")
  eq(paw.ui.focused, "arrange", "where the keyboard was")
  keys("gT")
  eq(paw.ui.tab, 2, "gT back")
  keys("gt")
  paw.ui.toggle("mixer")
  eq(T.windows(W, H), "arrange mixer", "Space mm shows the mixer here")
  keys("gt")
  eq(T.windows(W, H), "mixer", "and the other tab keeps its own: the mixer shows in any number of windows")
  T.screen(W, H)
  paw.ui.mouse({ kind = "down", button = "left", x = 1, y = 0 })
  eq(paw.ui.tab, 1, "a click on a tab goes to it")
  T.sized(W, H, function()
    keys("<C-w>j")
    keys("<C-w>T")
  end)
  eq(paw.ui.tab, 2, "Ctrl-w T: the mixer in a tab of its own, after this one")
  eq(#paw.ui.tabs, 3, "three tabs")
  eq(T.windows(W, H), "mixer", "alone there")
  keys(":tabclose<CR>")
  keys(":tabclose<CR>")
  eq(#paw.ui.tabs, 1, ":tabclose")
  keys(":tabnew Mix<CR>")
  eq(paw.layout.tab_title(paw.ui.tabs[2]), "Mix", "a tab named")
  eq(T.windows(W, H), "empty", "with an empty window")
  keys(":q<CR>")
  eq(#paw.ui.tabs, 1, ":q in a tab's last window closes the tab")
end)

test("buffers are listed, named and gone through", function()
  start()
  riff()
  local names = {}
  for _, buf in ipairs(paw.buf.list()) do
    names[#names + 1] = buf.name
  end
  local list = " " .. table.concat(names, " ") .. " "
  eq(
    list:find(" arrange ", 1, true) ~= nil
      and list:find(" roll ", 1, true) ~= nil
      and list:find(" mixer ", 1, true) ~= nil,
    true,
    "the views' buffers: " .. list
  )
  local done = {}
  for _, c in ipairs(paw.commands.complete("vs ro")) do
    done[#done + 1] = c.text
  end
  eq(done[1], "vs roll", "names complete")
  keys(":b mixer<CR>")
  eq(T.windows(W, H), "mixer", ":b shows a buffer in the window")
  keys(":b arrange<CR>")
  local before = T.windows(W, H)
  keys(":bn<CR>")
  eq(T.windows(W, H) ~= before, true, ":bn shows the next")
  keys(":bp<CR>")
  eq(T.windows(W, H), before, ":bp the one before")
  keys(":ls<CR>")
  eq(paw.ui.float and paw.ui.float.title, "Buffers", ":ls lists them")
end)

test(":bd on a text buffer shows again what the window showed, and :b1 shows buffer 1", function()
  start()
  riff()
  keys(":only<CR>:e paw://parts<CR>")
  eq(T.windows(W, H), "textbuf", "the list is in the window of the arrange view")
  keys(":bd<CR>")
  eq(T.windows(W, H), "arrange", ":bd shows the arrange view again, not an empty window")
  local first = L.buffers[1]
  keys(first.type == "mixer" and ":b arrange<CR>" or ":b mixer<CR>")
  keys(":b1<CR>")
  eq(T.windows(W, H), first.type, ":b1 is :b 1")
  keys(":b999<CR>")
  eq(T.message(), "no buffer `999`: `:ls` lists them", "a number that no buffer has")
end)

test("a buffer type of its own has a buffer for each target and any number of windows", function()
  start()
  local drawn = {}
  paw.buftype("probe", {
    create = function(target) return { label = "probe " .. tostring(target) } end,
    render = function(win, canvas, ctx)
      win.state.draws = (win.state.draws or 0) + 1
      drawn[#drawn + 1] = ctx.buf.state.label
      canvas:text(0, 0, ctx.buf.state.label)
    end,
    on_key = function(win, key) win.state.key = key end,
  })
  T.sized(W, H, function()
    keys(":vs probe://a<CR>")
    keys(":sp probe://b<CR>")
    keys(":sp probe://a<CR>")
  end)
  eq(T.windows(W, H), "arrange probe probe probe", "three windows of the type")
  local text = T.screen(W, H)
  eq(text:find("probe a", 1, true) ~= nil and text:find("probe b", 1, true) ~= nil, true, "each drawing its buffer")
  local a = 0
  for _, buf in pairs(L.buffers) do
    if buf.type == "probe" and buf.target == "a" then a = a + 1 end
  end
  eq(a, 1, "one buffer for a target, in two windows")
  keys("<F9>")
  eq(L.current().state.key, "<F9>", "keys with no mapping go to the type, with the window")
  T.restore_layout()
  paw.ui.views:remove("probe")
  L.types:remove("probe")
  for id, buf in pairs(L.buffers) do
    if buf.type == "probe" then L.buffers[id] = nil end
  end
end)

test("time bound windows scroll and zoom together, led by the one with the keyboard", function()
  start()
  local _, clip = riff(8)
  local roll, arrange = paw.ui.views:get("pianoroll"), paw.ui.views:get("arrange")
  roll.clip_id = clip.id
  local zoom, note_zoom = paw.opt.zoom, paw.opt.note_zoom
  T.sized(W, H, function() keys(":vs roll<CR>") end)
  keys(":setlocal timebind<CR>")
  keys("<C-w>h")
  keys(":setlocal timebind<CR>")
  eq(paw.win.option(nil, "timebind"), true, "a window option")
  T.screen(W, H)
  arrange.scroll = 16
  T.screen(W, H)
  eq(roll.scroll, 8, "the roll shows from where the arrange view does, its clip starting at 8")
  eq(roll:note_zoom(), paw.opt.zoom, "at its zoom")
  keys("<C-w>l")
  T.screen(W, H)
  roll:set(nil, 6)
  roll.scroll = 4
  T.screen(W, H)
  eq(arrange.scroll, 12, "led by the roll, the arrange view follows")
  keys(":setlocal notimebind<CR>")
  roll.scroll = 0
  T.screen(W, H)
  eq(arrange.scroll, 12, "unbound, it stays")
  paw.opt.zoom, paw.opt.note_zoom = zoom, note_zoom
end)

test("layouts are saved and put back, and a configuration names its own", function()
  start()
  riff()
  T.sized(W, H, function() keys(":vs roll<CR>") end)
  keys(":setlocal timebind<CR>")
  keys(":layout save probe_split<CR>")
  T.restore_layout()
  eq(T.windows(W, H), "arrange", "back to the start")
  keys(":layout probe_split<CR>")
  eq(T.windows(W, H), "arrange pianoroll", "the saved layout")
  eq(paw.win.option(nil, "timebind"), true, "with its window options")
  paw.layouts.probe_tabs = {
    { name = "Edit", layout = { dir = "h", "arrange", "roll" } },
    { name = "Mix", layout = "mixer" },
  }
  keys(":layout probe_tabs<CR>")
  eq(#paw.ui.tabs, 2, "a configuration's layout: two tabs")
  eq(T.windows(W, H), "arrange pianoroll", "the first as it says")
  eq(paw.layout.tab_title(paw.ui.tabs[2]), "Mix", "the second named")
  local found = {}
  for _, name in ipairs(L.layout_names()) do
    found[name] = true
  end
  eq(found.probe_split and found.probe_tabs, true, "both listed")
  os.remove(api.env().state_dir .. "/layouts/probe_split.json")
  paw.layouts.probe_tabs = nil
  paw.ui.toggle("mixer")
  eq(T.windows(W, H), "arrange mixer pianoroll", "a panel not in a layout docks below the window with the keyboard")
end)

test("a layout put back forgets the empty windows it closes", function()
  start()
  paw.layouts.probe_plain = { { layout = "arrange" } }
  T.after(function()
    paw.layouts.probe_plain = nil
    T.restore_layout()
  end)
  local function empties()
    local n = 0
    for _, buf in pairs(L.buffers) do
      if buf.type == "empty" then n = n + 1 end
    end
    return n
  end
  local before = empties()
  keys(":vnew<CR>")
  eq(empties(), before + 1, ":vnew makes an empty buffer")
  keys(":layout probe_plain<CR>")
  eq(T.windows(W, H), "arrange", "the layout")
  eq(empties(), before, "the empty window's buffer goes with it")
end)

test("every seat has tabs and windows of its own", function()
  start()
  riff()
  K.seat_open(7, "terminal")
  local ok, err = pcall(function()
    K.seat(7)
    T.sized(W, H, function() paw.cmd("vsplit", { "roll" }) end)
    local there = T.windows(W, H)
    K.seat(0)
    eq(there, "arrange pianoroll", "a split in the terminal's seat")
    eq(T.windows(W, H), "arrange", "not in the instance's")
    K.seat(7)
    paw.cmd("tabnew", { "Mix" })
    local tabs = #paw.ui.tabs
    K.seat(0)
    eq(tabs, 2, "a tab there")
    eq(#paw.ui.tabs, 1, "not here")
  end)
  K.seat(0)
  local before = empties()
  K.seat_close(7)
  if not ok then error(err, 0) end
  eq(before > 0, true, "the seat's new tab has an empty window")
  eq(empties(), 0, "which is forgotten with the seat")
end)

test("every view still opens: by its keys, and in a window of its own", function()
  start()
  local _, clip = riff()
  paw.cursor.set_beat(0)
  keys("<leader>mm")
  eq(paw.ui.visible("mixer"), true, "Space mm the mixer")
  keys("<leader>dd")
  eq(paw.ui.visible("devices"), true, "Space dd the device panel")
  keys("<leader>vp")
  eq(paw.ui.visible("pianoroll"), true, "Space vp the piano roll")
  T.restore_layout()
  keys("?")
  eq(paw.ui.float ~= nil, true, "? the keys, floating")
  T.restore_layout()
  -- An extension's painted views are views too.
  paw.cmd("ext.load", { "undotree" })
  paw.ui.views:get("pianoroll").clip_id = clip.id
  local failed = {}
  for name, view in pairs(paw.ui.views:entries()) do
    if view.focusable ~= false and not view.buftype then
      T.sized(W, H, function()
        keys(":vnew<CR>")
        keys(":e " .. (L.names[name] or view.bufname or name) .. "<CR>")
      end)
      local text = T.screen(W, H)
      if not paw.ui.visible(name) then
        failed[#failed + 1] = name .. " (not shown)"
      elseif text:find("cannot draw", 1, true) then
        failed[#failed + 1] = name .. " (failed to draw)"
      end
      T.restore_layout()
    end
  end
  table.sort(failed)
  eq(table.concat(failed, ", "), "", "every view shows in a window")
end)

test("`,m` in a window that is only the mixer leaves the mixer there, as Ctrl-w c does", function()
  T.start({ reset = T.restore_layout })
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  L.only()
  eq(windows(), "mixer", "the mixer alone")
  paw.keymap.feed("<leader>mm")
  eq(windows(), "mixer", "the last window does not close, and no arrange view comes back")
  eq(paw.ui.message and paw.ui.message.text:find("last window", 1, true) ~= nil, true, "it says so")
  paw.keymap.feed("<C-w>c")
  eq(windows(), "mixer", "nor with Ctrl-w c")
end)

test(":vs and :sp without a name show the same buffer as far as a view can", function()
  T.start({ reset = T.restore_layout })
  paw.cmd("vs")
  eq(windows(), "arrange arrange", "the arrange view shows in both windows, each with its own scroll")
  paw.cmd("only")
  paw.commands.exec("e mixer")
  paw.cmd("sp")
  eq(windows(), "mixer mixer", "the mixer shows in both windows, each with its own scroll")
  paw.cmd("only")
  paw.ui.view("one_window_probe", { render = function(_, buf) buf:text(0, 0, "one window") end })
  T.after(function() paw.ui.views:remove("one_window_probe") end)
  paw.commands.exec("e one_window_probe")
  paw.cmd("sp")
  eq(windows():find("[No Name]", 1, true) ~= nil, true, "a view shown in one window at a time leaves an empty window")
  eq(T.screen(W, H):find("Recent projects", 1, true) ~= nil, true, "which shows the start page")
  paw.cmd("only")
  paw.commands.exec("e paw://parts")
  local buf = L.buf_of(L.current())
  paw.cmd("vs")
  eq(L.buf_of(L.current()), buf, "a text buffer shows in both windows")
  eq(#L.windows(paw.ui.layout), 2, "two windows")
  paw.cmd("vnew")
  eq(L.buf_of(L.current()).type, "empty", ":vnew is always empty")
end)

test("empty windows are numbered among those there are, from none", function()
  T.start({ reset = T.restore_layout })
  paw.cmd("tabnew")
  eq(L.tab_title(paw.ui.tabs[2]), "[No Name]", "the first is not numbered")
  paw.cmd("tabnew")
  eq(L.tab_title(paw.ui.tabs[3]), "[No Name 2]", "the second is")
  paw.cmd("tabclose")
  paw.cmd("tabclose")
  paw.cmd("tabnew")
  eq(L.tab_title(paw.ui.tabs[2]), "[No Name]", "the numbers are free again once the windows are closed")
  eq(L.tab_title(paw.ui.tabs[1]), "arrange", "the first tab is named after its buffer")
  paw.cmd("tabclose")
end)

--- The commands of the property test of windows: each run types some of
--- them in an order that its seed gives.
local WINDOW_COMMANDS = {
  "<C-w>o",
  ":b arrange<CR>",
  ":b mixer<CR>",
  ":b devices<CR>",
  ":b roll<CR>",
  ":b inspector<CR>",
  ":bd<CR>",
  "<C-^>",
  ":close<CR>",
  "<C-w>c",
  "<C-w>w",
  ":sp<CR>",
  ":vs mixer<CR>",
  ":view.toggle mixer<CR>",
  ":view.toggle devices<CR>",
  ":tabnew<CR>",
  ":tabclose<CR>",
}

test("each run of window commands leaves the tab a window on screen that takes the keyboard", function()
  start()
  local _, clip = riff()
  paw.ui.views:get("pianoroll").clip_id = clip.id
  for seed = 1, 12 do
    T.restore_layout()
    local state, run = seed, {}
    for _ = 1, 30 do
      state = (state * 1103515245 + 12345) % 2147483648
      local typed = WINDOW_COMMANDS[state % #WINDOW_COMMANDS + 1]
      run[#run + 1] = typed
      T.sized(W, H, function() keys("<Esc>" .. typed) end)
      local win = L.current()
      local shown = win and not win.hidden and L.focusable(win.view)
      eq(shown, true, "seed " .. seed .. ": the keyboard is in a window on screen after " .. table.concat(run, " "))
    end
  end
  T.restore_layout()
end)

test("a tab whose windows are all hidden shows the arrange view and says so", function()
  start()
  T.after(T.restore_layout)
  for _, win in ipairs(L.windows(L.tab().layout)) do
    win.hidden = true
  end
  local win = L.current()
  eq({ win.view, win.hidden }, { "arrange", false }, "the arrange view shows")
  eq(T.message(), "no window here takes the keyboard: it shows the arrange view", "it says so")
end)

test("a buffer type that cannot take a target makes no buffer and says why", function()
  start()
  for _, typed in ipairs({ ":b textbuf<CR>", ":sp textbuf<CR>", ":tabnew textbuf<CR>" }) do
    local tabs = #paw.ui.tabs
    T.sized(W, H, function() keys(typed) end)
    eq(T.message(), "no kind of text buffer takes a buffer with no name", typed .. " says why")
    eq(#paw.ui.tabs, tabs, typed .. " opens no tab")
    for _, buf in pairs(L.buffers) do
      eq(buf.type == "textbuf" and buf.state.kind == nil, false, typed .. " leaves no text buffer with no kind")
    end
  end
end)

test("a saved screen with a window that cannot come back opens the arrange view and names the window", function()
  start()
  local said = #paw.ui.messages()
  eq(
    L.restore({ tabs = { { layout = { dir = "v", children = { { view = "textbuf", target = "paw://gone" } } } } } }),
    true,
    "restored"
  )
  eq(windows(), "arrange", "the arrange view in place of the window")
  local texts = {}
  for i = said + 1, #paw.ui.messages() do
    texts[#texts + 1] = paw.ui.messages()[i].text
  end
  eq(texts, { "a window did not come back: paw://gone: no kind of text buffer takes `paw://gone`" }, "one message")
  T.restore_layout()
end)
