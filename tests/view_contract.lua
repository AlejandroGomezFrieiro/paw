local T = ...
local test, eq = T.test, T.eq

local function names(description)
  local out = {}
  for i, column in ipairs(description.columns) do
    out[i] = column.field or column.widget
  end
  return table.concat(out, " ")
end

--- The message of the error of `f`, and whether it names the line of this file.
local function refused(f)
  local ok, message = pcall(f)
  eq(ok, false, "the call fails")
  return (message:gsub("^[^:]*view_contract%.lua:%d+: ", "")), message:find("view_contract.lua:", 1, true) ~= nil
end

test("the arrange view has its description as data", function()
  local description, revision = paw.view.get("arrange")
  eq(description.rows, "parts", "a row for each part")
  eq(names(description), "index stripe name chips volume timeline", "the columns")
  eq(description.columns[1], { field = "index", width = 3, align = "right" }, "the first column")
  eq(description.columns[4].items, { "automation", "mute", "solo", "armed", "input" }, "the states that the chips show")
  eq(table.concat(description.layers, " "), "grid clips selection cursor playhead marks", "the layers")
  eq(table.concat(description.status, " "), "mode position time tempo grid cpu", "the status line")
  eq(type(revision) == "number" and revision % 1 == 0, true, "a revision")
end)

test("an extension adds its columns at their places and a new description keeps them", function()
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
  paw.view.define("contract_refused", { rows = "parts", columns = { { field = "name" } } })
  local cases = {
    {
      function() paw.view.define("contract_refused", { rows = "parts", columns = { { field = "name", widht = 4 } } }) end,
      "^unknown field `widht`, expected one of `field`, `widget`",
    },
    {
      function()
        paw.view.define("contract_refused", { rows = "parts", columns = { { field = "a" }, { field = "a" } } })
      end,
      "^the view `contract_refused`: the view has two columns `a`$",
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
  eq(#paw.view.marks("arrange", "contract_marks").marks, 0, "no marks")
  eq(paw.view.marks("arrange", "contract_none"), nil, "a layer that has no marks")
end)
