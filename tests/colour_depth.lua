local T = ...

T.test("the depth of the terminal comes from termcolors, else from the environment", function()
  local draw = paw.draw
  local real = draw.getenv
  T.after(function() draw.getenv = real end)
  local rows = {
    { "true", {}, "24bit", true },
    { 256, {}, "256", true },
    { "16", { NO_COLOR = "1" }, "16", true },
    { "none", { COLORTERM = "truecolor" }, "none", true },
    { "auto", { NO_COLOR = "1", COLORTERM = "truecolor" }, "none", true },
    { "auto", { NO_COLOR = "", COLORTERM = "truecolor" }, "24bit", true },
    { "auto", { TERM = "xterm-direct" }, "24bit", true },
    { "auto", { TERM = "linux" }, "16", false },
    { "auto", { TERM = "xterm-256color" }, "256", true },
  }
  for _, row in ipairs(rows) do
    local env = row[2]
    draw.getenv = function(name) return env[name] end
    paw.opt.termcolors = row[1]
    local said = {}
    for name, value in pairs(env) do
      said[#said + 1] = name .. "=" .. value
    end
    table.sort(said)
    local what = "termcolors " .. tostring(row[1]) .. " with " .. table.concat(said, " ")
    T.eq({ draw.depth(), draw.bright_backgrounds() }, { row[3], row[4] }, what)
  end
end)

T.test(":set termcolors sets the depth of the terminal, or says the depths it takes", function()
  T.start()
  T.keys(":set termcolors=16<CR>")
  T.eq(paw.draw.depth(), "16", "16 colours")
  T.keys(":set termcolors=none<CR>")
  T.eq(paw.draw.depth(), "none", "no colour")
  T.keys(":set termcolors=8<CR>")
  T.eq(paw.draw.depth(), "none", "the depth before stays")
  local said = paw.ui.message and paw.ui.message.text or ""
  T.eq(
    said:find('takes "auto", "true", 256, 16 or "none", not 8', 1, true) ~= nil,
    true,
    "and says what it takes: " .. said
  )
end)

local function show_each_state(depth)
  T.start({
    opts = { termcolors = depth },
    parts = {
      { name = "Drums", clips = { { start = 0, length = 4 } } },
      { name = "Bass", clips = { { start = 0, length = 4 } } },
      { name = "Keys", clips = { { start = 0, length = 4 } } },
    },
    cursor = { part = 2, beat = 0 },
  })
  paw.ui.toggle("mixer")
  T.after(function()
    local layout = require("paw.layout")
    layout.restore({ { layout = layout.default_tree() } })
  end)
  paw.ui.focus("mixer")
  T.keys("M")
  T.keys("lr")
  paw.transport.recording = true
  T.after(function() paw.transport.recording = false end)
  T.keys("hvh")
  T.settle()
end

for _, depth in ipairs({ "16", "none" }) do
  T.test("at " .. depth .. " colours each state of the screen has a look of its own", function()
    show_each_state(depth)
    T.expect_screen("states_" .. depth, 88, 30)
  end)
end

for _, depth in ipairs({ "16", "256" }) do
  T.test("at " .. depth .. " colours no text has the colour of its background", function()
    show_each_state(depth)
    local frame = paw.api.ui_frame_snapshot(88, 30)
    local hidden = {}
    for y, cells in ipairs(frame.cells) do
      for ch, fg, bg in cells:gmatch("Cell { ch: '(.-)', fg: (.-), bg: (.-), attrs: %d+ }") do
        if ch ~= " " and ch ~= "\\0" and fg == bg and fg ~= "Default" then
          hidden[#hidden + 1] = string.format("row %d %s on %s", y, ch, bg)
        end
      end
    end
    T.eq(hidden, {}, "the cells whose text has the colour of the background")
  end)
end
