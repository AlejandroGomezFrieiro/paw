local T = ...
local api = paw.api
local W, H = 100, 30

local function cells(row)
  local frame = api.ui_frame_snapshot(W, H)
  local out = {}
  for fg, bg in frame.cells[row]:gmatch("Cell { ch: '.-', fg: (.-), bg: (.-), attrs: %d+ }") do
    out[#out + 1] = { fg = fg, bg = bg }
  end
  return out
end

local function set_caps(caps)
  api.ui_caps_set(caps)
  paw.opt.termpalette = false
  paw.opt.termpalette = true
end

local function use_caps(caps)
  local before = api.ui_caps()
  T.after(function()
    api.ui_caps_set(before)
    paw.opt.termpalette = false
  end)
  set_caps(caps)
end

local mocha = {
  "#45475a",
  "#f38ba8",
  "#a6e3a1",
  "#f9e2af",
  "#89b4fa",
  "#f5c2e7",
  "#94e2d5",
  "#bac2de",
  "#585b70",
  "#f37799",
  "#89d88b",
  "#ebd391",
  "#74a8fc",
  "#f2aede",
  "#6bd7ca",
  "#a6adc8",
}

T.test("termpalette is on by default", function()
  for _, info in ipairs(paw.option.list()) do
    if info.name == "termpalette" then return T.eq(info.default, true, "the default") end
  end
  error("no option termpalette")
end)

T.test("the screen has the terminal's own colours, and termpalette! gives paw's and back", function()
  T.start({ opts = { termpalette = true } })
  local empty, status = cells(2)[1], cells(H - 1)[2]
  T.eq({ empty.fg, empty.bg }, { "Default", "Default" }, "the screen in the terminal's colours (SGR 39 and 49)")
  T.eq(status.bg, "Indexed(4)", "the mode in the terminal's blue")
  T.keys(":set termpalette!<CR>")
  T.eq(paw.opt.termpalette, false, "the option flipped")
  empty, status = cells(2)[1], cells(H - 1)[2]
  T.eq(empty.bg, "Rgb(16, 18, 22)", "paw's own background")
  T.eq(status.bg, "Rgb(106, 169, 233)", "paw's own blue")
  T.keys(":set termpalette!<CR>")
  T.eq(cells(2)[1].bg, "Default", "and the terminal's again")
end)

T.test("a terminal that does not say its colours gets paw's for the mixes", function()
  use_caps({})
  T.eq(paw.theme.palette.bg, "#101216", "paw's background for the mixes")
  T.eq(paw.theme.palette.red, "#ef5b5b", "and paw's red")
  T.start({ opts = { termpalette = true } })
  T.eq(cells(2)[1].bg, "Default", "the screen still in the terminal's background")
end)

T.test("the palette comes from the colours that the terminal said", function()
  use_caps({ fg = "#cdd6f4", bg = "#1e1e2e", palette = mocha })
  local p = paw.theme.palette
  T.eq(
    { p.bg, p.fg, p.red, p.normal, p.accent },
    { "#1e1e2e", "#cdd6f4", "#f38ba8", "#89b4fa", "#f9e2af" },
    "the terminal's"
  )
  T.eq(p.bg_alt, "#2c2d3e", "the chrome is the background a little toward the text")
  T.start({ opts = { termpalette = true } })
  T.eq(cells(1)[1].bg, "Rgb(44, 45, 62)", "the ruler is chrome, and opaque")
  T.eq(cells(2)[1].bg, "Default", "the screen shows the terminal's background")
end)

T.test("a light terminal gets a light palette with darker chrome", function()
  use_caps({ fg = "#586e75", bg = "#fdf6e3" })
  local p = paw.theme.palette
  T.eq(p.bg, "#fdf6e3", "the background")
  T.eq(p.bg_alt, "#f0ebda", "the chrome a little darker")
  T.eq(p.bg_dark, "#eee7d5", "and the rows that are darker")
end)

T.test("a group that the user set keeps its colours when the palette changes", function()
  T.start({ opts = { termpalette = true } })
  paw.ui.hl("Normal", { fg = "#ffffff", bg = "#000000" })
  T.after(function() paw.ui.hl("Normal", paw.theme.groups.Normal) end)
  T.keys(":set termpalette!<CR>")
  T.eq(cells(2)[1].bg, "Rgb(0, 0, 0)", "the user's background")
end)

--- The colours of the first cell of `text` on the screen.
local function cell_of(text)
  local frame = api.ui_frame_snapshot(W, H)
  for _, row in ipairs(frame.cells) do
    local list = {}
    for ch, fg, bg in row:gmatch("Cell { ch: '(.-)', fg: (.-), bg: (.-), attrs: %d+ }") do
      list[#list + 1] = { ch = ch, fg = fg, bg = bg }
    end
    for i = 1, #list - #text + 1 do
      local found = true
      for j = 1, #text do
        found = found and list[i + j - 1].ch == text:sub(j, j)
      end
      if found then return list[i] end
    end
  end
  error("no " .. text .. " on the screen")
end

T.test("the shades of a part's colour follow each change of the colours on the screen", function()
  use_caps({ fg = "#cdd6f4", bg = "#1e1e2e", palette = mocha })
  T.start({ opts = { termpalette = true, termcolors = "true" } })
  local lead = paw.add_part({ name = "Lead", color = "#e0605a" })
  lead:add_clip({ name = "Riff", start = 0, length = 8 })
  paw.cursor.set_part(paw.add_part({ name = "Other" }))
  paw.flush()
  T.eq(cell_of("Riff").bg, "Rgb(137, 66, 70)", "the name of the clip on the terminal's background")
  for _, case in ipairs({
    { ":set termpalette!<CR>", "Rgb(130, 61, 59)", "on paw's background" },
    { ":set termcolors=256<CR>", "Indexed(95)", "as the nearest of the 256 colours" },
  }) do
    T.keys(case[1])
    T.eq(cell_of("Riff").bg, case[2], "the name of the clip " .. case[3])
  end
end)
