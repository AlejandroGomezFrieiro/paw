--- The list of the staves of a score as a text buffer, and its commands.
---
---   :score.staves                  the staves of the score, `paw://score/staves`
---   :score.staves string quartet   the same, with the lines of a template
---   :score.staves.save trio        keep the staves as a template
---
--- Each line is a staff (`notation.staff_list` reads it), and `:w` makes the
--- score from the lines as one undo step.
local type contracts = require("paw.contracts")
local instruments = require("notation.instruments")
local roster = require("notation.roster")
local staff_list = require("notation.staff_list")

local edit_count = paw.api.project_get as function(key: string): integer
local util, tb, templates = paw.util, paw.textbuf, paw.templates

local type StoreModule = require("paw.store")
local type Item = staff_list.Item
local type Staff = staff_list.Staff

local record M
  --- The name of the buffer.
  ADDRESS: string
  --- The kind of template that a file of names is.
  KIND: string
end
M.ADDRESS, M.KIND = "paw://score/staves", "notation.staves"

-- What a line says --------------------------------------------------------------------

--- The staves of the lines of a text, and what the instrument of the first
--- player of each one is.
local record Sheet
  text: string
  staves: {integer: Staff}
  read: {integer: instruments.Reading}
  --- The rows whose instrument `:w` gives a part.
  new: {integer: boolean}
  widest: integer
end

--- The sheet that was read last: each row of the screen asks for it.
local sheet: Sheet = {}

local function sheet_of(text: paw.textbuf.Text): Sheet
  local lines: {string} = {}
  local ids: {integer} = {}
  for row = 1, text:count() do
    local line = text:row(row)
    lines[row], ids[row] = line.text, line.id as integer or 0
  end
  local whole = table.concat({table.concat(lines, "\n"), table.concat(ids, " "), tostring(edit_count("edits"))}, "\n")
  if whole ~= sheet.text then
    sheet = {text = whole, staves = {}, read = {}, new = {}, widest = 0}
    local rows: {integer} = {}
    local read: {staff_list.Line} = {}
    for row, line in ipairs(lines) do
      local staff = line:find("%S") and staff_list.parse(line) or nil
      sheet.staves[row] = staff
      if staff then
        rows[#rows + 1], read[#read + 1] = row, {id = ids[row] ~= 0 and ids[row] or nil, staff = staff}
      end
      sheet.widest = math.max(sheet.widest, utf8.len(line) or #line)
    end
    for i, reading in ipairs(staff_list.readings(read)) do
      sheet.read[rows[i]], sheet.new[rows[i]] = reading[1], reading[2]
    end
  end
  return sheet
end

--- The language of the names in the buffer.
local function language(text: paw.textbuf.Text): string
  local names: {string} = {}
  for _, staff in pairs(sheet_of(text).staves) do
    names[#names + 1] = staff[1].instrument
  end
  return staff_list.language(names)
end

--- The other instruments that the name of a line can mean, in the language
--- of the name: "`Contrabbasso`, `Basso elettrico`".
local function others(read: instruments.Reading): string
  local names: {string} = {}
  for i, row in ipairs(read.others) do
    names[i] = "`" .. instruments.name(row, read.language ~= "" and read.language or nil) .. "`"
  end
  return table.concat(names, ", ")
end

--- What stands dim beside a line: how its staff is written.
local function beside(row: integer, text: paw.textbuf.Text): string
  local all = sheet_of(text)
  local staff, read = all.staves[row], all.read[row]
  if not staff then
    return ""
  end
  local out: {string} = {}
  if staff.hidden then
    out[1] = "not in the score"
  end
  if read then
    out[#out + 1] = instruments.name(read.row)
    if read.shared and all.new[row] then
      out[#out + 1] = staff_list.clef(read.row) .. " (or " .. others(read):gsub("`", "") .. ")"
    else
      out[#out + 1] = staff_list.written(read.row, read.key)
    end
  elseif staff[1].clef then
    out[#out + 1] = staff[1].clef .. " clef"
  end
  return table.concat(out, ", ")
end

local function paint(
  buf: contracts.Buf,
  x: integer,
  y: integer,
  text: string,
  _: contracts.TextKind<Item, Staff>,
  width: integer,
  row: integer,
  lbuf: contracts.LayoutBuffer
)
  local lines = (lbuf as paw.textbuf.TextBuffer).state.text
  if text == "" and lines:count() == 1 then
    buf:text(
      x + 1, y, util.fit("a name on each line: 2 Flauti, Horn in F, Violin I, Isolde (soprano)", width - 1), "Dim"
    )
    return
  end
  local hidden = text:find("^%s*#") ~= nil
  buf:text(x, y, util.fit(text, width), hidden and "Dim" or "PartName")
  local at = math.max(sheet_of(lines).widest, 22) + 2
  if at < width - 12 then
    buf:text(x + at, y, util.fit(beside(row, lines), width - at), "Dim")
  end
end

-- Keys --------------------------------------------------------------------------------

--- The staff of the line at the cursor, and the row.
local function here(): Staff, paw.textbuf.Text, integer
  local _, _, text, cursor = tb.here()
  return sheet_of(text).staves[cursor.row], text, cursor.row
end

local NOTE_NAMES = {"C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"}
local function note_name(pitch: integer): string
  return NOTE_NAMES[pitch % 12 + 1] .. tostring(pitch // 12 - 1)
end

--- What `K` says of the line at the cursor.
local function describe(): contracts.Description
  local staff, text, row = here()
  if not staff then
    local _, why = staff_list.parse(text:line(row))
    return {
      title = "A line of the score",
      only = true,
      why or "a name on each line is a staff: `2 Flauti`, `Isolde (soprano)`",
    }
  end
  local out: contracts.Description = {title = staff[1].name, only = true}
  local read = sheet_of(text).read[row]
  if not read then
    out[1] = "Its name says no instrument: the notes decide the clef"
    out[2] = "`" .. staff[1].name .. " (viola)` gives it one, and `(bass clef)` a clef"
    return out
  end
  local instrument = read.row
  out[1] = instruments.name(instrument) .. ", of the " .. instruments.family(instrument)
  out[2] = (staff_list.written(instrument, read.key):gsub("^%l", string.upper))
  local low, high = instruments.range_of(instrument)
  if low then
    out[3] = "Sounds from " .. note_name(low) .. " to " .. note_name(high)
  end
  if read.shared then
    out[#out + 1] = "The name can also mean " .. others(read)
  end
  if staff[2] then
    out[#out + 1] = "Two players on one staff: " .. staff[1].name .. " and " .. staff[2].name
  end
  if staff.hidden then
    out[#out + 1] = "The score does not show it: `#` keeps a part off the score"
  end
  return out
end

local function complete(_: contracts.TextContext, before: string, _: integer): contracts.TextWords
  local from = select(2, before:find("^%s*#?%s*")) as integer
  local rest = before:sub(from + 1)
  for _, head in ipairs({"^.*%s%+%s+", "^.*%(%s*", "^%d+%s+"}) do
    local taken = rest:match(head)
    if taken then
      from, rest = from + #taken, rest:sub(#taken + 1)
    end
  end
  local _, _, text = tb.here()
  return {from = utf8.len(before:sub(1, from)) or from, words = instruments.words(language(text), rest ~= "")}
end

--- Put the lines of a region in the order of a score.
local function in_order(region: contracts.Region)
  local _, _, text = tb.here()
  local all = sheet_of(text)
  local rows: {integer} = {}
  local read: {integer: instruments.Reading} = {}
  local first, last = math.tointeger(region.r0), math.tointeger(region.r1)
  for row = first, last do
    if all.staves[row] then
      rows[#rows + 1] = row
      read[#rows] = all.read[row]
    elseif text:line(row):find("%S") then
      paw.notify("line " .. row .. " does not read: " .. select(2, staff_list.parse(text:line(row))) as string, "warn")
      return
    end
  end
  local lines: {paw.textbuf.Line} = {}
  local moved = 0
  for i, from in ipairs(staff_list.score_order(read, #rows)) do
    lines[i] = text:row(rows[from])
    moved = moved + (from == i and 0 or 1)
  end
  if moved == 0 then
    paw.notify("these staves are in the order of a score")
    return
  end
  text:begin(first, 0)
  text:insert_lines(first, lines)
  text:delete_lines(first + #lines, last + #lines)
  text:finish()
  paw.notify(#lines .. " staves in the order of a score: `:w` applies it")
end

local function through(redo: boolean): contracts.KeyFn
  return function(ctx?: contracts.KeyContext) tb.undo_through(redo, ctx and ctx.count) end
end

-- The buffer --------------------------------------------------------------------------

local function plan(changes: contracts.TextChanges<Staff>): {contracts.PlanStep}, string
  local lines: {staff_list.Line} = {}
  for i, line in ipairs(changes.lines) do
    lines[i] = {id = line.id as integer, staff = line.fields}
  end
  return staff_list.plan(lines, staff_list.rows()), "the score has these staves"
end

--- Show the score at the part of a line.
local function open(_: contracts.TextContext, line: contracts.TextLine<Staff>)
  local part = line and line.id as integer
  if part and roster.of(part) then
    paw.cursor.set_part(part)
    staff_list.open(part)
  end
  paw.commands.exec("score all")
end

tb.kind(
  "score.staves",
  {
    pattern = "^paw://score/staves$",
    direct = true,
    hint = "<Tab> completes · `==` score order · `K` explains · `:w` applies · <CR> score",
    title = function(): string return "Staves of the score" end,
    read = function(): {Item}, string return staff_list.rows() end,
    format = function(item: Item): {string} return {item.text} end,
    parse = function(text: string): Staff, string return staff_list.parse(text) end,
    plan = plan,
    open = open,
    paint = paint,
    describe = describe,
    complete = complete,
    operators = {["="] = in_order},
    keymaps = {
      ["u"] = {through(false), desc = "Undo a change of the text, then of the project", repeatable = false},
      ["<C-r>"] = {through(true), desc = "Redo a change of the text, then of the project", repeatable = false},
    },
  } as contracts.TextKind<Item, Staff>
)

-- Templates ---------------------------------------------------------------------------

--- The names of a file, a staff each. A line with `#` is a comment.
local type Names = {string}

local function names_in(text: string): Names, integer
  local out: Names = {}
  local row = 0
  for line in (text .. "\n"):gmatch("(.-)\n") do
    row = row + 1
    if line:find("^%s*[^%s#]") then
      local staff, why = staff_list.parse(line)
      if not staff then
        error("line " .. row .. ": " .. why, 0)
      end
      out[#out + 1] = line:match("^%s*(.-)%s*$")
    end
  end
  return out, 1
end

templates.define(
  M.KIND,
  {
    title = "list of staves",
    ending = "staves",
    views = {"notation", "arrange"},
    capture = function(_: contracts.TemplateAt): Names
      local out: Names = {}
      for _, item in ipairs(staff_list.rows()) do
        if not item.text:find("^#") then
          out[#out + 1] = item.text
        end
      end
      return out
    end,
    make = function(names: Names): contracts.TemplateMade
      local lines: {staff_list.Line} = {}
      for _, item in ipairs(staff_list.rows()) do
        lines[#lines + 1] = {id = item.id, staff = (staff_list.parse(item.text))}
      end
      for _, name in ipairs(names) do
        lines[#lines + 1] = {staff = (staff_list.parse(name))}
      end
      local said: {string} = {}
      for _, step in ipairs(staff_list.plan(lines, staff_list.rows())) do
        step.run({made = {}, undo = {}})
        if not step.quiet then
          said[#said + 1] = step.text
        end
      end
      return {message = table.concat(said, ", ")}
    end,
    encode = function(names: Names): string
      return "# The staves of a score: `:help score.staves`\n" .. table.concat(names, "\n") .. "\n"
    end,
    decode = names_in,
  } as contracts.TemplateKind<Names>
)

--- Put the lines of a template at the end of the buffer, to change before
--- `:w`.
local function fill(name: string)
  local entry = templates.find(M.KIND, name)
  if not entry then
    local names: {string} = {}
    for i, each in ipairs(templates.list(M.KIND)) do
      names[i] = each.name
    end
    paw.notify("no list of staves `" .. name .. "`: " .. table.concat(names, ", "), "warn")
    return
  end
  local ok, names = pcall(function(): Names return templates.read(entry) as Names end)
  if not ok then
    paw.notify("the list `" .. entry.name .. "` does not read: " .. tostring(names), "error")
    return
  end
  tb.open(M.ADDRESS)
  local _, _, text, cursor = tb.here()
  local lines: {paw.textbuf.Line} = {}
  for i, each in ipairs(names) do
    lines[i] = {text = each}
  end
  local empty = text:count() == 1 and not text:line(1):find("%S")
  local at = empty and 1 or text:count() + 1
  text:begin(cursor.row, 0)
  text:insert_lines(at, lines)
  text:finish()
  cursor.row, cursor.col = at, 0
  paw.notify(entry.name .. ": " .. #lines .. (#lines == 1 and " staff" or " staves") .. " to change, `:w` makes them")
end

-- Commands ----------------------------------------------------------------------------

local function trimmed(args: {string: contracts.CommandArg}): string
  return (tostring((args as {integer: contracts.CommandArg})[1] or ""):match("^%s*(.-)%s*$"))
end

local function list_names(_: string, _: contracts.CompleteInfo): {string | contracts.CompleteCandidate}
  local out: {string | contracts.CompleteCandidate} = {}
  for _, entry in ipairs(templates.list(M.KIND)) do
    local candidate: contracts.CompleteCandidate = {text = entry.name, desc = entry.origin}
    out[#out + 1] = candidate
  end
  return out
end

paw.command(
  "score.staves",
  function(ctx: contracts.CommandContext): paw.commands.Result
    local name = trimmed(ctx.args)
    if name == "" then
      tb.open(M.ADDRESS)
    else
      fill(name)
    end
  end,
  {
    raw = true,
    desc = "The staves of the score as text to edit, a name on each line; `score.staves string quartet` "
      .. "puts the lines of a list there",
    complete = list_names,
  }
)

local function save(line: string, replace: boolean)
  local named = line:match("^(.-)%s+project$")
  local name = named or line
  local layer: StoreModule.Writable = named and "project" or "user"
  if name == "" then
    paw.notify("usage: score.staves.save <name> [project]", "warn")
    return
  end
  local ok, why = pcall(function() templates.save(M.KIND, name, {layer = layer, replace = replace}) end)
    as (boolean, string)
  if not ok then
    paw.notify(tostring(why) .. (replace and "" or "; `:score.staves.save!` replaces it"), "error")
    return
  end
  paw.api.undo_checkpoint()
  local where_ = named and " in the project" or ""
  paw.notify("saved the staves `" .. name .. "`" .. where_ .. ": `:score.staves " .. name .. "` puts them in a score")
end

for _, mark in ipairs({"", "!"}) do
  paw.command(
    "score.staves.save" .. mark,
    function(ctx: contracts.CommandContext): paw.commands.Result save(trimmed(ctx.args), mark == "!") end,
    {
      raw = true,
      desc = "Save the staves of the score as a list: `score.staves.save trio`, "
        .. "`score.staves.save trio project` in the project's folder"
        .. (mark == "!" and ", in place of the one there" or ""),
      complete = list_names,
    }
  )
end

paw.keymap.set("<localleader>Pl", "score.staves", {view = "notation", desc = "The list of the staves, to edit as text"})
paw.keymap.set("<leader>nl", "score.staves", {desc = "The list of the staves of the score, to edit as text"})

return M
