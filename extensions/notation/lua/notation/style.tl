--- The style of a score: the values of the options of the look
--- (`notation.look`), from the nearest of four levels. They are paw's own
--- values, the style of the user (`paw.opt.notation_style` names a template
--- of the kind `notation.style`), the song (`meta.notation.style` of the
--- project) and one part (`meta.notation.part.style`).
---
--- The score reads the level `score`. A printed part reads the look of the
--- score too, then the level `parts`, then its own, but the options of a
--- sheet of paper (its size, the height of the staves) never come from the
--- score.
---
---   style.look()        the values that the score is drawn with
---   style.look(part)    the values that a printed part is drawn with
---   style.parse(text)   the levels of a text of a style, or its errors
local type contracts = require("paw.contracts")
local look = require("notation.look")

local api, util, templates = paw.api, paw.util, paw.templates
local user_style = paw.option.define("notation_style", "")

local type Value = number | string
local type Option = look.Option

--- Values by the key of their option.
local type Values = {string: Value}

--- The values that the engraver reads, by the name of their option
--- (`staff_size`), and `stamp`, a number that is the same for the same
--- values. `ink` is such a number for the options that change how a note is
--- drawn.
local type Look = {string: Value}

--- What a style says of the parts of one name: `[2]` for the second one,
--- `[0]` for each one that has nothing of its own.
local type Named = {integer: Values}

--- What a style says, level by level: `part` has the values of single
--- parts, by the name of the part.
local record Sheet
  score: Values
  parts: Values
  part: {string: Named}
end

--- What a style is set for: the score, every printed part, or one part.
local record Target
  kind: string
  part: integer
end

--- A line of the text of a style. `section` starts the lines of `parts` or
--- of the part named `part` (`which` of them, 0 for each one).
local record Line
  key: string
  value: Value
  section: string
  part: string
  which: integer
end

--- A line of a text that is not right.
local record Problem
  line: integer
  message: string
end

--- A sheet of paper, in millimetres.
local record Paper
  width: number
  height: number
  --- Its name on the screen.
  name: string
end

local record M
  type Paper = Paper
  type Values = Values
  type Look = Look
  type Sheet = Sheet
  type Target = Target
  type Line = Line
  type Problem = Problem
  --- The height of a staff that `auto` starts from, in mm.
  STANDARD: number
  --- The sheets by the word of the option `paper`.
  PAPERS: {string: Paper}
  --- The kind of template that a file of a style is.
  KIND: string
  --- paw's own values.
  defaults: Look
end

M.STANDARD, M.KIND = 7, "notation.style"
M.PAPERS = {
  a4 = {width = 210, height = 297, name = "A4"},
  letter = {width = 215.9, height = 279.4, name = "Letter"},
  a3 = {width = 297, height = 420, name = "A3"},
}

-- Values ---------------------------------------------------------------------------

local function trim(text: string): string
  return (text:match("^%s*(.-)%s*$"))
end

--- `values` in a table of their own.
local function copy<V>(values: {string: V}): {string: V}
  return util.merge(values, {})
end

local function plain(v: number): string
  return (string.format("%.3f", v):gsub("0+$", ""):gsub("%.$", ""))
end

--- A value as the text of a style has it: `7 mm`, `auto`.
function M.show(option: Option, value: Value): string
  if value is number then
    return plain(value) .. (option.unit == "word" and "" or " " .. option.unit)
  end
  return value as string
end

--- What an option takes, in words: `2 to 20 mm, or auto`.
function M.takes(option: Option): string
  local words = option.choices and table.concat(option.choices, ", ")
  if option.unit == "word" then
    return words
  end
  return plain(option.least) .. " to " .. plain(option.most) .. " " .. option.unit .. (words and ", or " .. words or "")
end

--- The value of a text, or nil and what is wrong with it.
function M.read(option: Option, text: string): Value, string
  text = trim(text)
  for _, word in ipairs(option.choices or {}) do
    if word == text then
      return word
    end
  end
  local digits, unit = text:match("^([%d.]+)%s*(%a*)$")
  local n = tonumber(digits)
  local counts = option.unit ~= "word" and n and (unit == "" or unit == option.unit)
  if counts and n >= option.least and n <= option.most then
    return n
  end
  return nil, string.format("`%s` takes %s, not `%s`", option.key, M.takes(option), text)
end

--- The number that a change starts from: `value`, or for `auto` the one
--- that it stands for, `real`. A staff that did not get as high as it was
--- asked for gets smaller from the height that it has.
local function base(value: Value, by: number, real: number): number
  if value is number then
    return by < 0 and real and math.min(value, real) or value
  end
  return real or M.STANDARD
end

--- The value `by` steps up from `value`: the next choice of words, or the
--- number and `by` times the step of the option, inside its limits. `real`
--- is what the pages have now, for the height of a staff.
function M.step(option: Option, value: Value, by: integer, real?: number): Value
  if option.unit == "word" then
    local at = 1
    for i, word in ipairs(option.choices) do
      if word == value then
        at = i
      end
    end
    return option.choices[math.tointeger(util.clamp(at + by, 1, #option.choices))]
  end
  local from = base(value, by, real)
  local to = math.floor((from + by * option.step) * 1000 + 0.5) / 1000
  return util.clamp(to, option.least, option.most)
end

--- `value` and `by` more, or nil and what is wrong.
function M.add(option: Option, value: Value, by: number, real?: number): Value, string
  if option.unit == "word" or not by then
    return nil, string.format("`%s` takes %s, not a sum", option.key, M.takes(option))
  end
  return M.read(option, plain(base(value, by, real) + by))
end

-- Levels ----------------------------------------------------------------------------

local project_field = api.project_get as function(string): {string: any}
local part_field = api.part_get as function(integer, string): {string: any}
local edit_count = api.project_get as function(string): integer

local function own_table(meta: {string: any}, key: string): {string: any}
  local value = meta and meta[key]
  return value is {string: any} and value or {}
end

local function values_of(value: any): Values
  return value is Values and value or {}
end

--- What the song says for the score and for every part.
local function song(): {string: any}
  return own_table(own_table(project_field("meta"), "notation"), "style")
end

--- The values that the song has at a target: its own level alone.
function M.own(target: Target): Values
  if target.kind == "part" then
    local ok, meta = pcall(part_field, target.part, "meta")
    local kept = ok and own_table(own_table(own_table(meta, "notation"), "part"), "style") or {}
    return copy(values_of(kept))
  end
  return copy(values_of(song()[target.kind]))
end

--- `values`, or nil for none: an empty level is not kept.
local function kept(values: {string: any}): {string: any}
  return next(values) and values or nil
end

--- Put `values` as what the song has at a target. The caller ends the undo
--- step.
function M.put(target: Target, values: Values)
  local held = target.kind == "part" and part_field(target.part, "meta") or project_field("meta")
  local meta = copy(held or {})
  local notation = copy(own_table(meta, "notation"))
  local field = target.kind == "part" and "part" or "style"
  local level = copy(own_table(notation, field))
  level[target.kind == "part" and "style" or target.kind] = kept(values as {string: any})
  notation[field] = kept(level)
  meta.notation = kept(notation)
  if target.kind == "part" then
    api.part_set(target.part, {meta = meta})
  else
    api.project_set({meta = meta})
  end
end

-- The text --------------------------------------------------------------------------

--- A name in quotes. A quote, a backslash and a control character of the
--- name have a backslash before them (a control character is its number).
local function quoted(name: string): string
  local function escaped(c: string): string
    return c:match('[\\"]') and "\\" .. c or string.format("\\%03d", c:byte())
  end
  return '"' .. name:gsub('[%c\\"]', escaped) .. '"'
end

--- The name that a text starts with in quotes, and what is after it, or
--- nil.
local function unquoted(text: string): string, string
  local out: {string} = {}
  local at = 2
  while text:sub(1, 1) == '"' and at <= #text do
    local c = text:sub(at, at)
    if c == '"' then
      return table.concat(out), text:sub(at + 1)
    end
    local code = c == "\\" and tonumber(text:match("^[01]%d%d", at + 1))
    if code then
      c, at = string.char(math.tointeger(code)), at + 3
    elseif c == "\\" then
      at = at + 1
      c = text:sub(at, at)
    end
    out[#out + 1], at = c, at + 1
  end
end

--- The head of the lines of a part, `which` of those with its name.
local function head_of(name: string, which: integer): string
  return "[part " .. quoted(name) .. (which > 0 and " " .. which or "") .. "]"
end

--- What a line that begins with `[` says, or nil.
local function section_of(said: string): Line
  local after = said:match("^%[parts%](.*)$")
  local line: Line = {section = "parts"}
  if not after then
    local name, rest = unquoted(said:match("^%[part%s+(.*)$") or "")
    local which: string
    which, after = (rest or ""):match("^%s*(%d*)%s*%](.*)$") as (string, string)
    line = {section = "part", part = name, which = math.tointeger(tonumber(which)) or 0}
  end
  return after and after:find("^%s*$") and line or after and after:find("^%s+#") and line or nil
end

--- What a line of the text says, an empty line for one with a comment
--- only, or nil and what is wrong.
function M.line(text: string): Line, string
  if text:find("^%s*%[") then
    local line = section_of(trim(text))
    return line, not line and 'a section is `[parts]`, `[part "Violin I"]` or `[part "Violin" 2]`' or nil
  end
  local said = trim((text:gsub("^#.*$", ""):gsub("%s#.*$", "")))
  if said == "" then
    return {}
  end
  local key, value = said:match("^([%w-]+)%s*=%s*(.-)$")
  if not key then
    return nil, "a line is `option = value`"
  end
  local option = look.find(key)
  if not option then
    return nil, "no option `" .. key .. "`"
  end
  local read, why = M.read(option, value)
  if read == nil then
    return nil, why
  end
  return {key = key, value = read}
end

--- The levels that a text says, and each line that is wrong.
function M.parse(text: string): Sheet, {Problem}
  local sheet: Sheet = {score = {}, parts = {}, part = {}}
  local problems: {Problem} = {}
  local level = sheet.score
  local n = 0
  for each in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local line, why = M.line(each)
    if not line then
      problems[#problems + 1] = {line = n, message = why}
    elseif line.section == "parts" then
      level = sheet.parts
    elseif line.section then
      local named = sheet.part[line.part] or {}
      sheet.part[line.part] = named
      named[line.which] = named[line.which] or {}
      level = named[line.which]
    elseif line.key then
      level[line.key] = line.value
    end
  end
  return sheet, problems
end

--- A line of the text with its comment.
function M.row(option: Option, value: Value, comment: string): string
  return string.format("%-24s= %-11s # %s", option.key, M.show(option, value), comment)
end

--- The lines of the values of a level, in the order of the options.
local function rows_of(values: Values): {string}
  local out: {string} = {}
  for _, option in ipairs(look.options) do
    if values[option.key] ~= nil then
      out[#out + 1] = M.row(option, values[option.key], option.about)
    end
  end
  return out
end

--- The text of a style: only what it says, not paw's own values.
function M.text(sheet: Sheet): string
  local out = rows_of(sheet.score)
  local function section(head: string, values: Values)
    if next(values) then
      out[#out + 1] = ""
      out[#out + 1] = head
      for _, row in ipairs(rows_of(values)) do
        out[#out + 1] = row
      end
    end
  end
  section("[parts]", sheet.parts)
  local names: {string} = {}
  for name in pairs(sheet.part) do
    names[#names + 1] = name
  end
  table.sort(names)
  for _, name in ipairs(names) do
    local which: {integer} = {}
    for n in pairs(sheet.part[name]) do
      which[#which + 1] = n
    end
    table.sort(which)
    for _, n in ipairs(which) do
      section(head_of(name, n), sheet.part[name][n])
    end
  end
  return table.concat(out, "\n") .. "\n"
end

-- Styles in files --------------------------------------------------------------------

--- The parts of the song by name, each name with its parts in their order.
local function parts_by_name(): {string: {integer}}
  local out: {string: {integer}} = {}
  for _, id in ipairs(api.part_list({all = true})) do
    local name = api.part_get(id).name
    out[name] = out[name] or {}
    table.insert(out[name], id)
  end
  return out
end

--- What a style says of each part of the song, by the id of the part.
local function by_part(sheet: Sheet): {integer: Values}
  local out: {integer: Values} = {}
  if next(sheet.part) then
    for name, ids in pairs(parts_by_name()) do
      local named = sheet.part[name] or {}
      for n, id in ipairs(ids) do
        out[id] = named[n] or named[0]
      end
    end
  end
  return out
end

--- What the song says, as a style: its own levels and those of its parts.
function M.captured(): Sheet
  local sheet: Sheet = {score = M.own({kind = "score"}), parts = M.own({kind = "parts"}), part = {}}
  for name, ids in pairs(parts_by_name()) do
    for n, id in ipairs(ids) do
      local values = M.own({kind = "part", part = id})
      if next(values) then
        sheet.part[name] = sheet.part[name] or {}
        sheet.part[name][#ids > 1 and n or 0] = values
      end
    end
  end
  return sheet
end

--- Give the song the levels of `sheet` in place of its own. A part that the
--- style does not name keeps nothing of its own.
function M.apply(sheet: Sheet)
  M.put({kind = "score"}, sheet.score)
  M.put({kind = "parts"}, sheet.parts)
  local named = by_part(sheet)
  for _, id in ipairs(api.part_list({all = true})) do
    local target: Target = {kind = "part", part = id}
    if named[id] or next(M.own(target)) then
      M.put(target, named[id] or {})
    end
  end
end

templates.define(
  M.KIND,
  {
    title = "style of a score",
    ending = "style",
    views = {"notation"},
    capture = function(): Sheet return M.captured() end,
    make = function(sheet: Sheet): contracts.TemplateMade
      M.apply(sheet)
      api.undo_checkpoint()
      return {message = "the song has the style: `:score.style` shows it"}
    end,
    encode = function(sheet: Sheet): string
      return "# The style of a score: `:help score.style`\n" .. M.text(sheet)
    end,
    decode = function(text: string): Sheet, integer
      local sheet, problems = M.parse(text)
      if problems[1] then
        error("line " .. problems[1].line .. ": " .. problems[1].message, 0)
      end
      return sheet, 1
    end,
  } as contracts.TemplateKind<Sheet>
)

--- The option that the key `paper` replaced.
local OLD = "notation_sheet"

--- Say what to write in place of the old option, when a configuration has it.
local function say_old()
  if paw.opt[OLD] ~= nil then
    paw.notify(
      "the option `"
        .. OLD
        .. "` is gone: the paper is `:score.style paper=a3`, for every song in a style that "
        .. "`paw.opt.notation_style` names",
      "warn"
    )
  end
end
paw.option.watch({OLD}, say_old)
say_old()

local empty: Sheet = {score = {}, parts = {}, part = {}}
--- The name of the user's style that failed last: it is said once.
local said: string

--- The style that `paw.opt.notation_style` names, empty for none.
local function user(): Sheet
  local name = user_style:get()
  if name == "" then
    said = nil
    return empty
  end
  local entry = templates.find(M.KIND, name)
  local ok, sheet = pcall(function(): Sheet return templates.read(entry) as Sheet end)
  if entry and ok then
    said = nil
    return sheet
  end
  if said ~= name then
    said = name
    paw.notify(
      entry and "the style `" .. name .. "` does not read: " .. tostring(sheet)
        or "no style `" .. name .. "`: `:score.style.save " .. name .. "` makes one",
      "warn"
    )
  end
  return empty
end

-- The values that win -----------------------------------------------------------------

--- One place that gives values: its name in words, and `sheet`, whether
--- its options of a sheet of paper count.
local record Level
  from: string
  values: Values
  sheet: boolean
end

local paws: Values = {}
for _, option in ipairs(look.options) do
  paws[option.key] = option.value
end

--- The levels that a target reads, the nearest last. The last one is what
--- the song has at the target itself.
local function levels(target: Target): {Level}
  local mine = user()
  local named = "your style `" .. user_style:get() .. "`"
  local score = M.own({kind = "score"})
  local out: {Level} = {{from = "paw", values = paws, sheet = true}}
  if target.kind == "score" then
    out[2] = {from = named, values = mine.score, sheet = true}
    out[3] = {from = "the song", values = score, sheet = true}
    return out
  end
  out[2] = {from = named .. ", for the score", values = mine.score, sheet = false}
  out[3] = {from = named .. ", for every part", values = mine.parts, sheet = true}
  if target.kind == "part" then
    out[#out + 1] = {from = named .. ", for this part", values = by_part(mine)[target.part] or {}, sheet = true}
  end
  out[#out + 1] = {from = "the score", values = score, sheet = false}
  out[#out + 1] = {from = "every part of the song", values = M.own({kind = "parts"}), sheet = true}
  if target.kind == "part" then
    out[#out + 1] = {from = "this part", values = M.own(target), sheet = true}
  end
  return out
end

local function gives(level: Level, option: Option): boolean
  return level.values[option.key] ~= nil and (level.sheet or not option.sheet)
end

--- The value of each option from the first `count` levels.
local function resolve(list: {Level}, count: integer): Values
  local out: Values = {}
  for i = 1, count do
    for _, option in ipairs(look.options) do
      if gives(list[i], option) then
        out[option.key] = list[i].values[option.key]
      end
    end
  end
  return out
end

--- What each option of a target is with nothing of its own there.
function M.inherited(target: Target): Values
  local list = levels(target)
  return resolve(list, #list - 1)
end

--- What each option of a target is.
function M.values(target: Target): Values
  local list = levels(target)
  return resolve(list, #list)
end

--- Where the value of an option comes from, in words.
function M.source(target: Target, option: Option): string
  local from: string
  for _, level in ipairs(levels(target)) do
    if gives(level, option) then
      from = level.from
    end
  end
  return from
end

--- Set options of a target: a value that it would have anyway is not kept
--- there. The caller ends the undo step.
function M.set(target: Target, values: Values)
  local without = M.inherited(target)
  local own = M.own(target)
  for key, value in pairs(values) do
    if value == without[key] then
      own[key] = nil
    else
      own[key] = value
    end
  end
  M.put(target, own)
end

--- A short stamp for each text of values that was seen.
local stamps: {string: integer} = {}
local stamped = 0

local function stamp_of(values: {string}): integer
  local text = table.concat(values, " ")
  if not stamps[text] then
    stamped = stamped + 1
    stamps[text] = stamped
  end
  return stamps[text]
end

local function look_of(values: Values): Look
  local out: Look = {}
  local all, ink: {string}, {string} = {}, {}
  for i, option in ipairs(look.options) do
    out[option.name] = values[option.key]
    all[i] = tostring(values[option.key])
    if option.ink then
      ink[#ink + 1] = all[i]
    end
  end
  out.stamp, out.ink = stamp_of(all), stamp_of(ink)
  return out
end

M.defaults = look_of(paws)

--- The looks made since the last edit, by part (0 for the score), and what
--- they were made from.
local made: {integer: Look} = {}
local made_from: string

--- Forget the looks: a file of a style changed.
function M.forget()
  made_from = nil
end

--- The look of a printed part, or of the score without `part`. Every row
--- of the engraver reads it, so it is made once after each edit.
function M.look(part?: integer): Look
  local from = edit_count("edits") .. ":" .. api.undo_current() .. ":" .. user_style:get()
  if from ~= made_from then
    made, made_from = {}, from
  end
  local key = part or 0
  if not made[key] then
    made[key] = look_of(M.values(part and {kind = "part", part = part} or {kind = "score"}))
  end
  return made[key]
end

return M
