--- The style of a score as a text buffer, and the commands that change the
--- same options.
---
---   :score.style                      the style of the score, `paw://score/style`
---   :staff.style                      the style of one part, `paw://score/part/3/style`
---   :staff.style all                  the style of every part, `paw://score/parts/style`
---   :score.style staff-size=6 paper=a3
---
--- Each option is a line, `option = value # what it is`. `:w` gives the
--- song the values as one undo step, and a line with the value that the
--- option has anyway keeps nothing. `notation.style` holds the values.
local type contracts = require("paw.contracts")
local look = require("notation.look")
local style = require("notation.style")
local texts = require("notation.texts")

local api, util, tb, templates = paw.api, paw.util, paw.textbuf, paw.templates

local type StoreModule = require("paw.store")

local type Target = style.Target
local type Option = look.Option
local type Value = number | string

--- What the printed pages of a target are like: the height of their staff,
--- how many they are, and the bars of their lines. `name` is the part whose
--- pages stand for those of every part.
local record Pages
  staff_mm: number
  count: integer
  least: integer
  most: integer
  name: string
end

local record M
  type Pages = Pages
  --- Give the printed pages of a target to `done`, now or when they are
  --- laid between two keys: no key waits. `notation.part_keys` gives this
  --- and `real_size`.
  pages: function(target: Target, done?: function(Pages))
  --- The height that the staves of a target have now, where a change of a
  --- `staff-size` of `value` starts, or nil when they are as high as asked.
  real_size: function(target: Target, value: Value): number
  --- The name of the buffer of a target.
  address: function(target: Target): string
  --- The part whose printed part is meant, or nil: `notation.part_keys`
  --- gives it.
  part_here: function(): integer
end

function M.address(target: Target): string
  if target.kind == "part" then
    return string.format("paw://score/part/%d/style", target.part)
  end
  return target.kind == "parts" and "paw://score/parts/style" or "paw://score/style"
end

--- The target that the name of a buffer has between `score/` and `style`,
--- or nil and why.
local function target_of(name: string): Target, string
  if name == "" then
    return {kind = "score"}
  elseif name == "parts" then
    return {kind = "parts"}
  end
  local id = math.tointeger(tonumber(name:match("^part/(%d+)$")))
  if id and pcall(api.part_get, id) then
    return {kind = "part", part = id}
  elseif id then
    return nil, "the part of this style is gone: `u` in the arrange view takes it back, `:q!` closes the text"
  end
  return nil, "the style of a score is paw://score/style, paw://score/parts/style or paw://score/part/<id>/style"
end

--- A target in words.
local function words_of(target: Target): string
  if target.kind == "part" then
    return api.part_get(target.part).name
  end
  return target.kind == "parts" and "every part" or "the score"
end

--- The command that changes a target.
local function command_of(target: Target): string
  return target.kind == "score" and ":score.style" or target.kind == "parts" and ":staff.style all" or ":staff.style"
end

-- Lines -----------------------------------------------------------------------------

--- A line of the buffer: a heading, a text of the first page, or an option.
local record Row is contracts.TextItem
  text: string
end

--- What a line reads as: the `field` of the first page or the option `key`
--- that it sets, and nothing for a comment.
local record Fields
  field: string
  text: string
  key: string
  value: Value
end

local function field_named(name: string): texts.Field
  for _, field in ipairs(texts.fields) do
    if field.name == name then
      return field
    end
  end
end

--- What stands beside an option: the value that it would have anyway, when
--- it has another, and what it is.
local function comment(option: Option, value: Value, without: Value): string
  return (value ~= without and "else " .. style.show(option, without) .. ". " or "") .. option.about
end

--- What an option changes, for a user who sees cells.
local SEEN = "Seen on the printed page and in pixels, not in cells"

local function rows_of(target: Target): {Row}
  local out: {Row} = {}
  local function add(text: string)
    out[#out + 1] = {id = #out + 1, text = text}
  end
  if target.kind == "score" then
    add("# The first page")
    local own = texts.own()
    for _, field in ipairs(texts.fields) do
      add((string.format("%-12s= %s", field.name, own[field.name] or ""):gsub("%s+$", "")))
    end
  elseif target.kind == "parts" then
    add("# Every printed part. What does not differ here comes from the score")
  else
    add("# The printed part " .. words_of(target) .. ". What does not differ here comes from the score")
  end
  add("# " .. SEEN)
  local values, without = style.values(target), style.inherited(target)
  local group: string
  for _, option in ipairs(look.options) do
    if option.group ~= group then
      group = option.group
      add("")
      add("# " .. group)
    end
    local value = values[option.key]
    add(style.row(option, value, comment(option, value, without[option.key])))
  end
  return out
end

local function parse(text: string, ctx: contracts.TextContext): Fields, string
  local name, said = text:match("^%s*(%l+)%s*=%s*(.-)%s*$")
  if name and field_named(name) then
    if ctx.args[1] ~= "" then
      return nil, "the texts of the first page are of the score: `:score." .. name .. "`"
    end
    return {field = name, text = said}
  end
  local line, why = style.line(text)
  if not line then
    return nil, why
  elseif line.section then
    return nil, "a buffer is of one style: `:staff.style` has the parts'"
  end
  return {key = line.key, value = line.value}
end

--- The options and the texts whose values differ, as `staff-size 6 mm`.
local function differences(before: style.Values, after: style.Values): {string}
  local out: {string} = {}
  for _, option in ipairs(look.options) do
    local value = after[option.key]
    if value ~= before[option.key] then
      out[#out + 1] = option.key .. " " .. style.show(option, value)
    end
  end
  return out
end

--- The first changes of a list, and how many more there are.
local function few(said: {string}): string
  local most = 4
  local first = table.concat(said, ", ", 1, math.min(most, #said))
  return first .. (#said > most and " and " .. #said - most .. " more" or "")
end

--- What changed, in a line of the screen.
local function told(target: Target, said: {string}): string
  return words_of(target) .. ": " .. few(said)
end

-- The result ------------------------------------------------------------------------

--- What the last change made of the pages, in words: `staff 2.7 mm, 2
--- pages, 3 to 5 bars a line`. `asked` is the height of a staff that the
--- change asked for.
local function result_of(pages: Pages, asked: Value): string
  local staff = string.format("staff %g mm", pages.staff_mm)
  if asked is number then
    staff = asked > pages.staff_mm and string.format("does not fit: the staff is %g mm", pages.staff_mm) or nil
  end
  local bars = (pages.least < pages.most and pages.least .. " to " or "") .. pages.most
  local count = pages.count .. (pages.count == 1 and " page" or " pages")
  local line = bars .. (pages.most == 1 and " bar a line" or " bars a line")
  return (pages.name and pages.name .. ": " or "") .. (staff and staff .. ", " or "") .. count .. ", " .. line
end

local edit_count = api.project_get as function(string): integer

--- The number of the last message.
local function last_message(): integer
  local messages = paw.ui.messages()
  return #messages > 0 and messages[#messages].serial or 0
end

--- Say `text`, and with it what the change made of the printed pages, now
--- or when they are laid. A result that comes late is said only when there
--- was no other message and no edit after `text`.
local function follow(target: Target, text: string)
  local edits = edit_count("edits")
  local mine: integer
  local whole: string
  if M.pages then
    M.pages(
      target,
      function(pages: Pages)
        local result = text .. " · " .. result_of(pages, style.values(target)["staff-size"])
        if not mine then
          whole = result
        elseif mine == last_message() and edits == edit_count("edits") then
          paw.notify(result, "info", {ended = true})
        end
      end
    )
  end
  paw.notify(whole or text)
  mine = last_message()
end

--- Where a change of an option starts, when it is not from its value.
local function real_size(target: Target, option: Option, value: Value): number
  return option.key == "staff-size" and M.real_size and M.real_size(target, value) or nil
end

local function plan(changes: contracts.TextChanges<Fields>, ctx: contracts.TextContext): {contracts.PlanStep}, string
  local target, err = target_of(ctx.args[1])
  if not target then
    return nil, err
  end
  local without = style.inherited(target)
  local values: style.Values = util.merge(without, {})
  local heads: texts.Texts = {}
  for _, field in ipairs(texts.fields) do
    heads[field.name] = ""
  end
  for _, line in ipairs(changes.lines) do
    local fields = line.fields
    if fields.key then
      values[fields.key] = fields.value
    elseif fields.field then
      heads[fields.field] = fields.text
    end
  end
  local said = differences(style.values(target), values)
  if target.kind == "score" then
    local own = texts.own()
    for _, field in ipairs(texts.fields) do
      if heads[field.name] ~= (own[field.name] or "") then
        said[#said + 1] = heads[field.name] == "" and "no " .. field.name or field.name .. " " .. heads[field.name]
      end
    end
  end
  if #said == 0 then
    return {}, words_of(target) .. " has this style"
  end
  return {
    {
      text = told(target, said),
      run = function()
        style.set(target, values)
        if target.kind == "score" then
          texts.put(heads)
        end
        follow(target, told(target, said))
      end,
    },
  }
end

-- Keys ------------------------------------------------------------------------------

--- The target of the buffer at the cursor and its text, or nil: then the
--- user knows why.
local function here(): Target, paw.textbuf.Text, paw.textbuf.Cursor
  local win, buf, text, cursor = tb.here()
  if not win then
    return
  end
  local target, why = target_of(buf.state.args[1])
  if not target then
    paw.notify(why, "warn")
  end
  return target, text, cursor
end

--- Give a target values, and name the undo step after them.
local function give(target: Target, values: style.Values, said: {string})
  api.undo_label("Style: " .. told(target, said))
  style.set(target, values)
end

--- The option of a line of the buffer and its value there, or nil.
local function option_at(text: paw.textbuf.Text, row: integer): Option, Value
  local line = style.line(text:line(row))
  local option = line and line.key and look.find(line.key)
  return option, line and line.value
end

--- Move the values of the lines at the cursor or selected `by` steps. A
--- buffer with no other change gives them to the song at once; the lines of
--- a changed buffer wait for `:w`.
local function step(by: integer): contracts.KeyFn
  return function(ctx?: contracts.KeyContext)
    local region = paw.keymap.mode ~= "n" and paw.selection.extent() or nil
    if region then
      paw.keymap.set_mode("n")
    end
    local target, text, cursor = here()
    if not target then
      return
    end
    local first = region and math.tointeger(region.r0) or cursor.row
    local last = region and math.tointeger(region.r1) or cursor.row
    cursor.row = first
    local before, after: style.Values, style.Values = {}, {}
    local rows: {string: integer} = {}
    for r = first, last do
      local option, value = option_at(text, r)
      if option then
        local steps = by * (ctx and ctx.count or 1)
        before[option.key], after[option.key] =
          value, style.step(option, value, steps, real_size(target, option, value))
        rows[option.key] = r
      end
    end
    if not next(rows) then
      paw.notify("no option on this line: `+ -` change a value", "warn")
      return
    end
    local said = differences(before, after)
    if #said == 0 then
      paw.notify("the value is at its end: `K` says what it takes")
      return
    end
    if not text:modified() then
      give(target, after, said)
      local _, buf = tb.here()
      tb.sync(buf)
      follow(target, told(target, said))
      return
    end
    local without = style.inherited(target)
    text:begin(first, 0)
    for key, r in pairs(rows) do
      local option, value = look.find(key), after[key]
      text:set(r, style.row(option, value, comment(option, value, without[key])))
    end
    text:finish()
    paw.notify(told(target, said) .. " in the text: `:w` applies it")
  end
end

--- What `K` says of the line at the cursor.
local function describe(): contracts.Description
  local target, text, cursor = here()
  if not target then
    return
  end
  local option, value = option_at(text, cursor.row)
  if not option then
    local field = field_named(text:line(cursor.row):match("^%s*(%l+)%s*=") or "")
    if not field then
      return {title = "The style of " .. words_of(target), "`:help score.style` has every option"}
    end
    return {title = field.name, field.about, "`:score." .. field.name .. " ...` writes it too"}
  end
  local out: contracts.Description = {
    title = option.key .. " = " .. style.show(option, value) .. " · printed page",
    option.about,
    SEEN,
    "Takes " .. style.takes(option),
    "Comes from " .. style.source(target, option) .. "; paw's own value is " .. style.show(option, option.value),
  }
  if option.unit ~= "word" then
    out[#out + 1] = "`+` and `-` change it by " .. style.show(option, option.step)
  end
  out[#out + 1] = "The same as a command: `" .. command_of(target) .. " " .. option.key .. "=...`"
  return out
end

--- The values that a line or a command proposes for an option.
local function values_for(option: Option): {string}
  local out: {string} = {}
  for _, word in ipairs(option.choices or {}) do
    out[#out + 1] = word
  end
  local value = option.value
  if value is number then
    out[#out + 1] = style.show(option, value)
  end
  return out
end

local function complete(ctx: contracts.TextContext, before: string, _: integer): contracts.TextWords
  local key, from = before:match("^%s*([%w-]+)%s*=%s*()[^#]*$") as (string, integer)
  if key then
    local option = look.find(key)
    return {from = from - 1, words = option and values_for(option) or {}}
  end
  local out: {string} = {}
  for _, option in ipairs(look.options) do
    out[#out + 1] = option.key .. " = "
  end
  if ctx.args[1] == "" then
    for _, field in ipairs(texts.fields) do
      out[#out + 1] = field.name .. " = "
    end
  end
  return {from = #before:match("^%s*"), words = before:find("^%s*[%w-]*$") and out or {}}
end

local function through(redo: boolean): contracts.KeyFn
  return function(ctx?: contracts.KeyContext)
    local _, buf = tb.here()
    if not buf then
      return
    end
    local place = api.undo_current()
    -- The part of the style can be gone before the undo, or after it.
    local target = target_of(buf.state.args[1])
    local before = target and style.values(target)
    tb.undo_through(redo, ctx and ctx.count)
    target = target_of(buf.state.args[1])
    local now = target and before and differences(before, style.values(target))
    if now and (#now > 0 or api.undo_current() ~= place) then
      local said = paw.ui.messages()
      follow(target, said[#said].text .. (#now > 0 and "; now " .. few(now) or ""))
    end
  end
end

tb.kind(
  "score.style",
  {
    pattern = "^paw://score/(.-)/?style$",
    direct = true,
    hint = "`+ -` change a value · `K` explains it · `:w` applies the text · `u` undoes",
    title = function(ctx: contracts.TextContext): string
      local target = target_of(ctx.args[1])
      return target and "Style of " .. words_of(target) or "Style"
    end,
    read = function(ctx: contracts.TextContext): {Row}, string
      local target, err = target_of(ctx.args[1])
      if not target then
        return nil, err
      end
      return rows_of(target)
    end,
    format = function(row: Row): {string} return {row.text} end,
    parse = parse,
    plan = plan,
    describe = describe,
    complete = complete,
    keymaps = {
      ["+"] = {step(1), desc = "The next value: a step more, or the next word", role = "main+", mode = {"n", "x"}},
      ["-"] = {
        step(-1), desc = "The value before: a step less, or the word before", role = "main-", mode = {"n", "x"}
      },
      ["<C-a>"] = {step(1), desc = "As `+`", role = "main+", mode = {"n", "x"}},
      ["<C-x>"] = {step(-1), desc = "As `-`", role = "main-", mode = {"n", "x"}},
      ["u"] = {through(false), desc = "Undo a change of the text, then of the project", repeatable = false},
      ["<C-r>"] = {through(true), desc = "Redo a change of the text, then of the project", repeatable = false},
    },
  } as contracts.TextKind<Row, Fields>
)

-- Commands --------------------------------------------------------------------------

--- The words of a line of options read as the values that they give, or nil
--- and what is wrong. `shown` are the options that are only asked for.
local function read_words(target: Target, line: string): style.Values, {Option}, string
  local values: style.Values = {}
  local shown: {Option} = {}
  local now, without = style.values(target), style.inherited(target)
  for word in line:gmatch("%S+") do
    local key, sign, text = word:match("^([%w-]-)([-+]?=)(.*)$")
    if not key then
      key, sign = word:match("^([%w-]+)([?&]?)$")
    end
    if key == "all" and sign == "&" then
      for _, option in ipairs(look.options) do
        values[option.key] = without[option.key]
      end
    else
      local option = key and look.find(key)
      if not option then
        return nil, nil, "no option `" .. (key or word) .. "`: `" .. command_of(target) .. "` shows them all"
      end
      local value, why: Value, string = values[key] or now[key], nil
      if sign == "=" then
        value, why = style.read(option, text)
      elseif sign == "&" then
        value = without[key]
      elseif sign == "+=" or sign == "-=" then
        value, why = style.add(option, value, tonumber(sign:sub(1, 1) .. text), real_size(target, option, value))
      else
        shown[#shown + 1] = option
        value = values[key]
      end
      if why then
        return nil, nil, why
      end
      values[key] = value
    end
  end
  return values, shown
end

--- Run a line of options on a target: open the buffer for none.
local function run(target: Target, line: string)
  if line == "" then
    tb.open(M.address(target))
    -- The first `+` of a staff size starts from the size on these pages.
    if M.pages then
      M.pages(target)
    end
    return
  end
  local values, shown, why = read_words(target, line)
  if not values then
    paw.notify(why, "error")
    return
  end
  local said: {string} = {}
  for _, option in ipairs(shown) do
    local value = values[option.key] or style.values(target)[option.key]
    said[#said + 1] = option.key .. "=" .. style.show(option, value)
  end
  local changed: {string} = {}
  if next(values) then
    local now = style.values(target)
    changed = differences(now, util.merge(now, values))
    if #changed > 0 then
      give(target, values, changed)
      said[#said + 1] = told(target, changed)
    elseif #said == 0 then
      said[1] = words_of(target) .. " has this style"
    end
  end
  local text = table.concat(said, " · ")
  if #changed > 0 then
    follow(target, text)
  else
    paw.notify(text)
  end
end

--- The options, and after `option=` its values, for the command line.
local function candidates(info: contracts.CompleteInfo): {string | contracts.CompleteCandidate}
  local out: {string | contracts.CompleteCandidate} = {}
  local key = info.word:match("^([%w-]+)=")
  local chosen = key and look.find(key)
  if chosen then
    for _, value in ipairs(values_for(chosen)) do
      out[#out + 1] = key .. "=" .. value:match("^%S+")
    end
    return out
  end
  for _, option in ipairs(look.options) do
    local candidate: contracts.CompleteCandidate = {text = option.key .. "=", desc = "Printed page: " .. option.about}
    out[#out + 1] = candidate
  end
  return out
end

local function trimmed(args: {string: contracts.CommandArg}): string
  return (tostring((args as {integer: contracts.CommandArg})[1] or ""):match("^%s*(.-)%s*$"))
end

paw.command(
  "score.style",
  function(ctx: contracts.CommandContext): paw.commands.Result run({kind = "score"}, trimmed(ctx.args)) end,
  {
    raw = true,
    desc = "The style of the score as text to edit; `score.style staff-size=6 paper=a3` sets options, "
      .. "`staff-size+=0.5` adds, `staff-size&` goes back to the default, `staff-size` alone says it",
    complete = function(_: string, info: contracts.CompleteInfo): {string | contracts.CompleteCandidate}
      return candidates(info)
    end,
  }
)

paw.command(
  "staff.style",
  function(ctx: contracts.CommandContext): paw.commands.Result
    local line = trimmed(ctx.args)
    local first, rest = line:match("^(%S+)%s*(.*)$")
    if first == "all" then
      run({kind = "parts"}, rest)
      return
    end
    local part = M.part_here()
    if not part then
      paw.notify("no part here: `:staff.style all` is the style of every part", "warn")
      return
    end
    run({kind = "part", part = part}, line)
  end,
  {
    raw = true,
    desc = "The style of the part shown (or of the open clip's part) as text to edit, "
      .. "or with `all` of every printed part; `staff.style staff-size=8` sets options as `score.style` does",
    complete = function(_: string, info: contracts.CompleteInfo): {string | contracts.CompleteCandidate}
      local out = candidates(info)
      if info.index == 1 then
        table.insert(out, 1, "all")
      end
      return out
    end,
  }
)

--- A name of a style and where it is kept: `project` after the name is the
--- folder of the project, else the user's.
local function name_and_layer(line: string): string, StoreModule.Writable
  local name = line:match("^(.-)%s+project$")
  return name or line, name and "project" or "user"
end

local function style_names(): {string | contracts.CompleteCandidate}
  local out: {string | contracts.CompleteCandidate} = {}
  for _, entry in ipairs(templates.list(style.KIND)) do
    local candidate: contracts.CompleteCandidate = {text = entry.name, desc = entry.origin}
    out[#out + 1] = candidate
  end
  return out
end

local function save(line: string, replace: boolean)
  local name, layer = name_and_layer(line)
  if name == "" then
    paw.notify("usage: score.style.save <name> [project]", "warn")
    return
  end
  local ok, why = pcall(function() templates.save(style.KIND, name, {layer = layer, replace = replace}) end)
    as (boolean, string)
  if not ok then
    paw.notify(tostring(why) .. (replace and "" or "; `:score.style.save!` replaces it"), "error")
    return
  end
  api.undo_checkpoint()
  style.forget()
  api.ui_redraw()
  local where_ = layer == "project" and " in the project" or ""
  paw.notify("saved the style `" .. name .. "`" .. where_ .. ": `:score.style.load " .. name .. "` gives it to a song")
end

for _, mark in ipairs({"", "!"}) do
  paw.command(
    "score.style.save" .. mark,
    function(ctx: contracts.CommandContext): paw.commands.Result save(trimmed(ctx.args), mark == "!") end,
    {
      raw = true,
      desc = "Save the style of the score and its parts as a file: `score.style.save opera`, "
        .. "`score.style.save opera project` in the project's folder"
        .. (mark == "!" and ", in place of the one there" or ""),
      complete = function(_: string, _: contracts.CompleteInfo): {string | contracts.CompleteCandidate}
        return style_names()
      end,
    }
  )
end

paw.command(
  "score.style.load",
  function(ctx: contracts.CommandContext): paw.commands.Result
    local name = trimmed(ctx.args)
    local entry = name ~= "" and templates.find(style.KIND, name) or nil
    if not entry then
      paw.notify(name == "" and "usage: score.style.load <name>" or "no style `" .. name .. "`", "warn")
      return
    end
    local ok, why = pcall(templates.insert, entry) as (boolean, string)
    if not ok then
      paw.notify("the style `" .. name .. "` does not read: " .. tostring(why), "error")
      return
    end
    paw.notify("the song has the style `" .. name .. "`: `:score.style` shows it")
  end,
  {
    raw = true,
    desc = "Give the song a saved style in place of its own, as one undo step: `score.style.load opera`",
    complete = function(_: string, _: contracts.CompleteInfo): {string | contracts.CompleteCandidate}
      return style_names()
    end,
  }
)

return M
