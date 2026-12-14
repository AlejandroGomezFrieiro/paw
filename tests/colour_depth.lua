local T = ...

T.test("the depth of the terminal comes from termcolors, else from the environment", function()
  local draw = paw.draw
  local real = draw.getenv
  T.after(function() draw.getenv = real end)
  local rows = {
    { "true", {}, "24bit" },
    { 256, {}, "256" },
    { "16", { NO_COLOR = "1" }, "16" },
    { "none", { COLORTERM = "truecolor" }, "none" },
    { "auto", { NO_COLOR = "1", COLORTERM = "truecolor" }, "none" },
    { "auto", { NO_COLOR = "", COLORTERM = "truecolor" }, "24bit" },
    { "auto", { TERM = "xterm-direct" }, "24bit" },
    { "auto", { TERM = "linux" }, "16" },
    { "auto", { TERM = "xterm-256color" }, "256" },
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
    T.eq(draw.depth(), row[3], "termcolors " .. tostring(row[1]) .. " with " .. table.concat(said, " "))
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

for _, depth in ipairs({ "16", "none" }) do
  T.test("at " .. depth .. " colours each state of the screen has a look of its own", function()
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
    T.expect_screen("states_" .. depth, 88, 30)
  end)
end
