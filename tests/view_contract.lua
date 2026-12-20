local T = ...
local test, eq, keys = T.test, T.eq, T.keys

local function names(description)
  local out = {}
  for i, column in ipairs(description.columns) do
    out[i] = column.name or column.field or column.widget
  end
  return table.concat(out, " ")
end

--- The message of the error of `f`, and whether it names the line of this file.
local function refused(f)
  local ok, message = pcall(f)
  eq(ok, false, "the call fails")
  return (message:gsub("^[^:]*view_contract%.lua:%d+: ", "")), message:find("view_contract.lua:", 1, true) ~= nil
end

test(
  "the arrange view has its description as data",
  function() eq(names(paw.view.get("arrange")), "index stripe name chips volume timeline", "the columns") end
)

test("an extension adds its columns at their places and a new description keeps them", function()
  T.after(function() paw.view.remove("contract_extend") end)
  local first = paw.view.define("contract_extend", {
    rows = "parts",
    columns = { { field = "index" }, { field = "name", flex = 1 }, { widget = "timeline", lane = "clips", flex = 4 } },
  })
  local extended = paw.view.extend("contract_extend", {
    columns = { { field = "meta.lyrics", after = "name", width = 8 }, { widget = "stripe", before = "index" } },
  })
  eq(names(paw.view.get("contract_extend")), "stripe index name meta.lyrics timeline", "the columns of the extension")
  eq(extended > first, true, "the extension gives a new revision")
  local again =
    paw.view.define("contract_extend", { rows = "parts", columns = { { field = "name" }, { field = "index" } } })
  local description, revision = paw.view.get("contract_extend")
  eq(names(description), "name meta.lyrics stripe index", "the extension in the new description")
  eq(revision, again, "the revision of the new description")
end)

test("a wrong description, extension or mark is refused with a message at the line of the caller", function()
  T.after(function() paw.view.remove("contract_refused") end)
  paw.view.define("contract_refused", { rows = "parts", columns = { { field = "name" } } })
  local cases = {
    {
      function() paw.view.define("contract_refused", { rows = "parts", columns = { { field = "name", widht = 4 } } }) end,
      "^unknown field `widht`, expected one of `name`, `field`, `widget`",
    },
    {
      function() paw.view.extend("contract_none", { columns = { { field = "a" } } }) end,
      "^no view `contract_none`: give its description with paw.view.define first$",
    },
    {
      function() paw.view.extend("contract_refused", { columns = { { field = "a", after = "gain" } } }) end,
      "^the view `contract_refused`: the view has no column `gain` to place a column next to$",
    },
    {
      function() paw.view.set_marks("arrange", "contract", { marks = { { part = 1, clip = 2, style = "Error" } } }) end,
      "^a mark has 2 of `part`, `clip` and `from`: give one of them$",
    },
  }
  for i, case in ipairs(cases) do
    local message, here = refused(case[1])
    eq(message:find(case[2]) ~= nil, true, "case " .. i .. ": " .. message)
    eq(here, true, "case " .. i .. " names the line of the caller")
  end
  eq(names(paw.view.get("contract_refused")), "name", "the view after the refused calls")
end)

test("the marks of a layer come back as they were given, with a new revision for each change", function()
  T.after(function() paw.view.set_marks("arrange", "contract_marks", nil) end)
  local marks = {
    priority = 30,
    marks = {
      { clip = 12, text = "E", style = "DiagnosticError", place = "end" },
      { from = 4, to = 8.5, style = "DiagnosticUnderline", place = "over" },
      { part = 3, text = "*", style = "Annotation" },
    },
  }
  local first = paw.view.set_marks("arrange", "contract_marks", marks)
  local got, revision = paw.view.marks("arrange", "contract_marks")
  eq(got, marks, "the marks")
  eq(revision, first, "their revision")
  local cleared = paw.view.set_marks("arrange", "contract_marks", { marks = {} })
  eq(cleared > first, true, "a change gives a new revision")
  paw.view.set_marks("arrange", "contract_marks", nil)
  eq(paw.view.marks("arrange", "contract_marks"), nil, "nil takes the layer away")
end)

test("the columns and the marks of an extension go at its unload and come again at its next load", function()
  local dir = T.scratch .. "/view-contract/lyricscol"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(
    dir .. "/init.lua",
    [[
paw.view.extend("arrange", { columns = { { field = "meta.lyrics", after = "name", width = 8 } } })
paw.view.set_marks("arrange", "lyricscol", { marks = { { part = 1, text = "L", style = "Annotation" } } })
]]
  )
  T.after(function() paw.ext.unload("lyricscol") end)
  local before = names(paw.view.get("arrange"))
  eq(paw.ext.load(dir).ok, true, "the extension loads")
  eq(names(paw.view.get("arrange")), "index stripe name meta.lyrics chips volume timeline", "its column")
  keys(":ext.unload lyricscol<CR>")
  eq(names(paw.view.get("arrange")), before, "its column goes")
  eq(paw.view.marks("arrange", "lyricscol"), nil, "its marks go")
  eq(paw.ext.load(dir).ok, true, "the extension loads again")
  eq(#paw.view.marks("arrange", "lyricscol").marks, 1, "its marks again")
end)

test("the marks that the core gives the arrange view follow their data", function()
  T.start()
  local bass = paw.add_part({ name = "Bass" })
  local clip = bass:add_clip({
    name = "riff",
    start = 0,
    length = 4,
    notes = { { pitch = 60, start = 0, length = 1 } },
    controls = { { start = 1, type = "cc", number = 74, value = 0.5 } },
  })
  if not paw.ext.loaded.sections then
    paw.ext.load("extensions/sections")
    T.after(function() paw.ext.unload("sections") end)
  end
  local sections = require("sections")
  T.after(function()
    paw.diagnostic.reset()
    paw.keymap.feed("<Esc><Esc>")
    for _, section in ipairs(sections.list()) do
      sections.remove(section.index)
    end
  end)
  local rows = {
    {
      layer = "diagnostics",
      give = function()
        paw.diagnostic.set("contract", "test://controls", {
          { location = "paw://clip/" .. clip.id .. "/control/cc/74", message = "too loud", severity = 1 },
        })
      end,
      want = {
        priority = 30,
        marks = { { clip = clip.id, text = paw.draw.g.error, style = "DiagnosticError", place = "end" } },
      },
      take = function() paw.diagnostic.set("contract", "test://controls", {}) end,
    },
    {
      layer = "ex",
      give = function()
        paw.cursor.set_part(bass.id)
        keys("V:s/c4/d4/g")
      end,
      want = {
        priority = 45,
        marks = {
          { part = bass.id, text = "▌", style = "ExCurrent" },
          { clip = clip.id, style = "ExMatch", place = "over" },
          { clip = clip.id, text = "1", style = "ExMatch", place = "end" },
        },
      },
      take = function() keys("<Esc>") end,
    },
    {
      layer = "sections",
      give = function()
        sections.add("Verse", 8)
        T.input({})
      end,
      want = { priority = 10, marks = { { from = 8, style = "SectionEdge", place = "over" } } },
      take = function()
        sections.remove("Verse")
        T.input({})
      end,
    },
  }
  for _, row in ipairs(rows) do
    row.give()
    eq(paw.view.marks("arrange", row.layer), row.want, "the marks of " .. row.layer)
    row.take()
    eq(paw.view.marks("arrange", row.layer), nil, "the marks of " .. row.layer .. " go")
  end
end)
