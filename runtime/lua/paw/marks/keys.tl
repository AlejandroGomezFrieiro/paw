local api = require("paw.api")
local messages = require("paw.messages")
local command = require("paw.command")
local marks = require("paw.marks")
local type types = require("paw.types")
local type contracts = require("paw.contracts")

local type Mark = marks.Mark
local type Place = contracts.GridMark

--- The keys and the commands of the marks of the song (paw/marks.tl):
--- `ma` and `'a`, `m Enter`, `:mark`, `:marks`, `:delmarks`, and what `K`
--- says of a mark. The automatic marks (`'[`, `'<`, `'^`, `'"`, `''`,
--- `'.`) are places of the work that the keymap keeps (paw/keymap/marks.tl).
local record M
  --- The automatic marks that `'` and `m` take, besides the letters.
  automatic: {string: string}
end

M.automatic = {
  ["["] = "the start of the last change",
  ["]"] = "the end of the last change",
  ["<"] = "the start of the last selection",
  [">"] = "the end of the last selection",
  ["^"] = "where insert mode ended",
  ['"'] = "when the project closed",
}

--- The time of a view whose grid has no time and that tells how it goes to
--- a beat of the song (`paw.ex.view`), as the event list: one row, and
--- columns that are beats of the song.
local places: contracts.Grid = {
  get = function(): number, number return 0, paw.ex.at() end,
  set = function(_: number, col: number) paw.ex.to(col) end,
  part = function(): integer return paw.ex.part() end,
  time = true,
}

--- The grid of the focused view when its columns are beats of the
--- timeline, else nil and a message that says why.
local function time_grid(): contracts.Grid
  local g = paw.keymap.grid()
  if g and g.time then
    return g
  end
  if paw.ex.has_cursor() then
    return places
  end
  paw.notify("marks are places in the song: go to a view with time first", "warn")
end

--- Give the open undo step the name `text`, in place of the name of the key.
local function label(text: string)
  api.undo_label(nil)
  api.undo_label(text)
end

local function part_name(id: integer): string
  local ok, part = pcall(api.part_get, id) as (boolean, types.Part)
  return ok and part and part.name or nil
end

local function origin(g: contracts.Grid): number
  return g.origin and g.origin() or 0
end

--- The beat of the timeline at the cursor of grid `g`.
local function cursor_of(g: contracts.Grid): number
  local _, col = g.get()
  return col + origin(g)
end

--- Go to `beat` of the timeline in grid `g`, and with `exact` to `part` too.
local function go(g: contracts.Grid, beat: number, part: integer, exact: boolean)
  local row = g.get()
  if exact and part and g.jump and part_name(part) then
    g.jump({part = part, beat = beat})
    return
  end
  g.set(row, beat - origin(g))
end

--- Go to a mark by letter, name or id: to its beat, the cursor on its row
--- (`'a`), and with `exact` to its part too (`` `a ``). A mark in another
--- timeline takes the window inside it first. With `keep`, the jump list
--- does not change (`g'a`). `nest` names the timeline of an id or a name
--- (0 for the song). Returns false and why when there is no mark.
function M.jump(which: string | integer, exact?: boolean, keep?: boolean, nest?: integer): boolean, string
  local m = marks.get(which, nest)
  if not m or (which is string and marks.is_letter(which) and m.letter ~= which) then
    local why = "mark `" .. tostring(which) .. "` is not set"
    paw.notify(why, "warn")
    return false, why
  end
  if not keep then
    paw.keymap.push_jump()
  end
  if m.nest ~= marks.timeline() then
    local ok, err = paw.nest.show(m.nest)
    if not ok then
      paw.notify(err, "warn")
      return false, err
    end
  end
  local g = time_grid()
  if not g then
    return false, "no view with time"
  end
  go(g, m.beat, m.part, exact)
  if exact and m.part and not part_name(m.part) then
    paw.notify("mark " .. marks.label(m) .. ": its part is gone", "warn")
  end
  return true
end
--- Go to a mark by letter, name or id, as `'a` does: its beat, and with
--- `exact` its part too (`` `a ``). `nest` names the timeline of an id or
--- a name (0 for the song). Returns false and why when there is no mark.
marks.jump = function(which: string | integer, exact?: boolean, nest?: integer): boolean, string
  return M.jump(which, exact, false, nest)
end

--- Go to the automatic mark `name`, or to the place of the last jump or
--- edit (`'`, `` ` ``, `.`).
local function go_automatic(name: string, exact: boolean, keep: boolean)
  if name == "'" or name == "`" or name == "." then
    return paw.keymap.goto_mark(name)
  end
  local place = paw.keymap.auto(name)
  if not place then
    return paw.notify("mark `" .. name .. "` is not set", "warn")
  end
  local g = time_grid()
  if g then
    if not keep then
      paw.keymap.push_jump()
    end
    go(g, place.beat, place.part, exact)
  end
end

--- What `'` and `` ` `` do with the key after them: `exact` for the
--- backtick, `keep` after `g`.
function M.goto_key(char: string, exact?: boolean, keep?: boolean)
  if marks.is_letter(char) then
    M.jump(char, exact, keep)
  elseif M.automatic[char] or char == "'" or char == "`" or char == "." then
    go_automatic(char, exact, keep)
  else
    paw.notify("`" .. char .. "` is not a mark", "warn")
  end
end

--- What a new mark says: `set mark a at 1.2.37 · 0:00.897, m Enter names
--- it`, or the name that it has.
local function set_text(m: Mark): string
  local at = " at " .. paw.time.at_text(m.beat)
  if m.name then
    return "set mark " .. m.letter .. " on " .. m.name .. at
  end
  return "set mark " .. m.letter .. at .. ", m Enter names it"
end

--- Put the letter mark `letter` at the cursor, as `ma` does: on the mark
--- there, or a new one.
function M.set_letter(letter: string): Mark
  local g = time_grid()
  if not g then
    return nil
  end
  local beat = cursor_of(g)
  label("set mark " .. letter)
  local m = marks.set(beat, {letter = letter, part = g.part and g.part() or nil})
  paw.notify(set_text(m))
  return m
end

--- Name the mark at the cursor, as `m Enter` does: the prompt shows its
--- name of today. With no mark there, a new mark gets the name.
function M.name_prompt()
  local g = time_grid()
  if not g then
    return
  end
  local beat = cursor_of(g)
  local here = marks.at(beat)
  local part = g.part and g.part() or nil
  local prompt = "name of a new mark: "
  if here then
    prompt = here.letter and ("name of mark " .. here.letter .. ": ") or "name of the mark: "
  end
  paw.ui.input(
    {prompt = prompt, text = here and here.name or ""},
    function(text: string)
      local name = text:match("^%s*(.-)%s*$")
      if here then
        label("name mark " .. marks.label(here))
        local m = marks.update(here.id, {name = name ~= "" and name or false}, here.nest or 0)
        paw.notify("named mark " .. marks.label(m))
      elseif name ~= "" then
        label("put mark " .. name)
        local m = marks.set(beat, {name = name, part = part})
        paw.notify("put mark " .. marks.label(m) .. " at " .. paw.time.format(m.beat))
      end
    end
  )
end

--- What `m` does with the key after it: a letter sets a mark, Enter
--- names the mark at the cursor, `'` and `` ` `` set the jump mark, and
--- `[ ] < >` set those automatic marks.
function M.mark_key(char: string)
  if marks.is_letter(char) then
    M.set_letter(char)
  elseif char == "<CR>" then
    M.name_prompt()
  elseif char == "'" or char == "`" then
    paw.keymap.push_jump()
  elseif char == "[" or char == "]" or char == "<" or char == ">" then
    local g = time_grid()
    if g then
      local beat = cursor_of(g)
      paw.keymap.set_auto(char, {beat = beat, part = g.part and g.part() or nil} as Place)
    end
  else
    paw.notify("`" .. char .. "` is not a mark to set", "warn")
  end
end

--- What `:mark` takes after the name: the fields of a mark.
local FIELDS: {string: boolean} = {kind = true, note = true, color = true, hold = true, letter = true}

--- The fields of the words of `:mark`.
local function fields_of(args: command.Args): marks.Fields, string
  local fields: marks.Fields = {}
  for key, value in pairs(args as {string: string}) do
    if type(key) == "string" and key ~= "at" and key ~= "id" then
      if not FIELDS[key] then
        return nil, "`" .. key .. "` is not a field of a mark: kind, note, color, hold or letter"
      end
      local text = tostring(value)
      local off = text == "" or text == "none" or text == "false" or text == "no"
      if key == "hold" then
        fields.seconds = not off
      elseif key == "letter" then
        fields.letter = not off and text or false
      else
        (fields as {string: string | boolean})[key] = not off and text or false
      end
    end
  end
  return fields
end

--- What a mark is, in a message: `mark Hit: sync, held at 0:22.000`.
function M.describe(m: Mark): string
  local more: {string} = {}
  if m.kind then
    more[#more + 1] = m.kind
  end
  if m.seconds then
    more[#more + 1] = "held at " .. marks.held_text(m.seconds)
  else
    more[#more + 1] = "at " .. paw.time.format(m.beat)
  end
  return "mark " .. marks.label(m) .. ": " .. table.concat(more, ", ")
end

--- The beat of the cursor of a view with time, or nil and a message.
local function cursor_beat(): number, integer
  local g = time_grid()
  if not g then
    return nil
  end
  local beat = cursor_of(g)
  return beat, g.part and g.part() or nil
end

local type Context = command.Context
local type Result = command.Result

local function mark_command(ctx: Context): Result
  local fields, err = fields_of(ctx.args)
  if not fields then
    paw.notify(err, "warn")
    return
  end
  local words: {string} = {}
  for _, w in ipairs(ctx.args as {string}) do
    words[#words + 1] = tostring(w)
  end
  local name = table.concat(words, " ")
  if marks.is_letter(name) then
    fields.letter, name = name, ""
  end
  local beat, part = tonumber(ctx.args.at) as number, nil as integer
  if not beat then
    beat, part = cursor_beat()
    if not beat then
      return
    end
  end
  local here = marks.at(beat)
  if name ~= "" then
    fields.name = name
  elseif not here and not fields.letter and next(fields as {string: string}) == nil then
    fields.name = "Mark " .. (#marks.list() + 1)
  end
  if not here then
    fields.part = part
  end
  label(":mark")
  local m = here and marks.update(here.id, fields, here.nest or 0) or marks.set(beat, fields)
  paw.notify(M.describe(m))
end

local function names(): {string}
  local out: {string} = {}
  for _, m in ipairs(marks.list()) do
    out[#out + 1] = m.letter or m.name
  end
  table.sort(out)
  return out
end

command.define(
  "mark",
  mark_command,
  {
    desc = "Put a mark at the cursor or change the mark there: `mark Solo`, `mark a`, `mark Hit kind=sync note=\"door slam\"`; `kind=`, `note=`, `color=`, `hold=yes` alone change the mark at the cursor",
  }
)
command.alias("k", "mark")

--- The mark that a command names (`id=`, a letter, a name), or the one at
--- the cursor; nil and a message when there is none.
local function wanted(ctx: Context, nearest?: boolean): Mark
  if ctx.args.id then
    local m = marks.get(math.tointeger(tonumber(ctx.args.id)))
    if not m then
      paw.notify("that mark is gone", "warn")
    end
    return m
  end
  local words: {string} = {}
  for _, w in ipairs(ctx.args as {string}) do
    words[#words + 1] = tostring(w)
  end
  if #words > 0 then
    local which = table.concat(words, " ")
    local m = marks.get(which)
    if not m then
      paw.notify("no mark `" .. which .. "`", "warn")
    end
    return m
  end
  local beat = cursor_beat()
  if not beat then
    return nil
  end
  local m = marks.at(beat)
  if not m and nearest then
    local far: number
    for _, x in ipairs(marks.list()) do
      if not far or math.abs(x.beat - beat) < far then
        m, far = x, math.abs(x.beat - beat)
      end
    end
  end
  if not m then
    paw.notify(nearest and "there are no marks" or "no mark at the cursor", "warn")
  end
  return m
end

command.define(
  "mark.goto",
  function(ctx: Context): Result
    local m = wanted(ctx)
    if m then
      M.jump(m.id, false, false, m.nest or 0)
    end
  end,
  {desc = "Go to a mark by its name, letter or id: `mark.goto Solo`", complete = names}
)

command.define(
  "mark.move",
  function(ctx: Context): Result
    local m = wanted(ctx, true)
    if not m then
      return
    end
    local beat = tonumber(ctx.args.beat) as number or cursor_beat()
    if not beat then
      return
    end
    label("move mark " .. marks.label(m))
    local ok, moved = pcall(marks.move, m.id, beat, m.nest or 0) as (boolean, Mark)
    if not ok then
      return paw.notify(tostring(moved), "warn")
    end
    paw.notify("moved mark " .. marks.label(moved) .. " to " .. paw.time.format(moved.beat))
  end,
  {
    desc = "Move a mark to the cursor: the one named, or the nearest; `mark.move id=3 beat=16` for a frontend",
    complete = names,
  }
)

command.define(
  "mark.remove",
  function(ctx: Context): Result
    local m = wanted(ctx)
    if not m then
      return
    end
    label("remove mark " .. marks.label(m))
    marks.remove(m.id, m.nest or 0)
    paw.notify("removed mark " .. marks.label(m))
  end,
  {
    desc = "Remove the mark at the cursor, or the one named: `mark.remove Solo`",
    key = "<leader>rx",
    hint = "Remove the mark at the cursor",
    complete = names,
  }
)

command.define(
  "mark.name",
  function(ctx: Context): Result
    if ctx.args.id then
      local m = wanted(ctx)
      if m then
        paw.ui.input(
          {prompt = "name of the mark: ", text = m.name or ""},
          function(text: string)
            label("name mark " .. marks.label(m))
            marks.update(m.id, {name = text ~= "" and text or false}, m.nest or 0)
          end
        )
      end
      return
    end
    M.name_prompt()
  end,
  {
    desc = "Name the mark at the cursor, or put a new named mark there (`m Enter`)",
    key = "<leader>rm",
    hint = "Name the mark at the cursor, or put a named mark there",
  }
)

--- `:delmarks`: the letters, ranges and names of the spec, or with `all`
--- every lowercase letter.
local function delmarks(spec: string, all: boolean)
  label(all and ":delmarks!" or ":delmarks " .. spec)
  local gone, err, missing = marks.delete(spec, all)
  if not gone then
    return paw.notify(err, "warn")
  end
  local unset = missing
    and #missing > 0
    and (table.concat(missing, ", ") .. (#missing == 1 and " is" or " are") .. " not set") or nil
  if #gone == 0 then
    return paw.notify(unset or "no such mark is set", "warn")
  end
  local text = "removed " .. (#gone == 1 and "mark " or "marks ") .. table.concat(gone, ", ")
  paw.notify(unset and (text .. "; " .. unset) or text)
end

command.define(
  "delmarks",
  function(ctx: Context): Result
    local spec = tostring(ctx.args[1] or ""):match("^%s*(.-)%s*$")
    if spec == "" then
      return paw.notify("usage: delmarks a b c-e Solo; delmarks! removes every lowercase mark", "warn")
    end
    delmarks(spec, false)
  end,
  {desc = "Remove marks: `delmarks a`, `delmarks a-d x`, `delmarks Solo`", raw = true, complete = names}
)
command.define(
  "delmarks!",
  function(): Result delmarks("", true) end,
  {desc = "Remove every lowercase mark of the timeline; the uppercase marks stay"}
)
command.alias("delm", "delmarks")
command.alias("delm!", "delmarks!")

--- The columns of a line of `:marks`. `held` is the time that a mark
--- holds, as text; the page has its column only when a mark holds one.
local record Line
  name: string
  beat: number
  part: integer
  kind: string
  held: string
  title: string
  note: string
end

--- The text of a line of `:marks` from the texts of its columns: the
--- mark, where, the part, the kind, the held time when `held_column`, the
--- name and the note.
local function columns(
  name: string, at: string, part: string, kind: string, held: string, title: string, note: string, held_column: boolean
): string
  local text = string.format(
    " %-5s %-9s %-9s %-7s " .. (held_column and "%-12s " or "%s") .. "%-8s %s",
    name,
    at,
    part,
    kind,
    held_column and held or "",
    title,
    note
  )
  return (text:gsub("%s+$", ""))
end

--- A line of `:marks`.
local function line(l: Line, held_column: boolean): string
  return columns(
    l.name,
    l.beat and paw.time.format(l.beat) or "",
    l.part and part_name(l.part) or "",
    l.kind or "",
    l.held or "",
    l.title or "",
    l.note or "",
    held_column
  )
end

--- The line of `:marks` of mark `m`, with `note` in the column of the note.
local function mark_line(m: Mark, note: string): Line
  return {
    name = m.letter or "",
    beat = m.beat,
    part = m.part,
    kind = m.kind,
    held = m.seconds and marks.held_text(m.seconds),
    title = m.name,
    note = note,
  }
end

command.define(
  "marks",
  function(): Result
    local rows: {Line} = {}
    local here = marks.timeline()
    for _, m in ipairs(marks.list()) do
      rows[#rows + 1] = mark_line(m, m.note and m.note:gsub("\n", " ") as string)
    end
    for _, m in ipairs(marks.list({all = true})) do
      if m.nest ~= here and m.letter and m.letter:match("%u") then
        local where = m.nest and paw.nest.get(m.nest)
        rows[#rows + 1] = mark_line(m, where and ("in the subproject " .. where.name) or "in the song")
      end
    end
    local held = false
    for _, row in ipairs(rows) do
      held = held or row.held ~= nil
    end
    local lines: {string | contracts.PageLine} = {
      {text = columns("mark", "at", "part", "kind", "held", "name", "note", held), style = "Title"},
    }
    for _, row in ipairs(rows) do
      lines[#lines + 1] = line(row, held)
    end
    for _, name in ipairs({"'", "\"", ".", "[", "]", "<", ">", "^"}) do
      local place: Place
      local what = M.automatic[name]
      if name == "'" then
        local list = paw.keymap.jumps()
        place, what = list[#list], "before the jump"
      elseif name == "." then
        local list = paw.keymap.changes()
        place, what = list[#list], "the last edit"
      else
        place = paw.keymap.auto(name)
      end
      if place and place.beat then
        lines[#lines + 1] = line({name = name, beat = place.beat, part = place.part, note = what}, held)
      end
    end
    if #lines == 1 then
      lines[2] = "No marks. `ma` sets mark a at the cursor, `'a` goes back to it."
    end
    lines[#lines + 1] = ""
    lines[#lines + 1] = {text = " Enter go to the mark   'a  `a  ]'  :delmarks", style = "Dim"}
    paw.ui.page("Marks", lines)
  end,
  {desc = "List the marks of the timeline, the uppercase marks of the project and the automatic marks"}
)

--- Set, show or take off the frame rate of the project, which shows a
--- held time as SMPTE timecode: `:framerate 25`, `:framerate`,
--- `:framerate none`.
local function framerate_command(ctx: Context): Result
  local word = tostring(ctx.args[1] or ""):match("^%s*(.-)%s*$")
  if word == "" then
    local rate = paw.time.frame_rate()
    return paw.notify(rate and string.format("frame rate %g fps", rate) or "no frame rate: `:framerate 25` sets one")
  end
  if word == "none" or word == "off" then
    api.project_set("frame_rate", nil)
    return paw.notify("no frame rate: held times show as minutes and seconds")
  end
  local rate = tonumber(word)
  if not rate then
    return paw.notify("a frame rate is a number of frames per second, like 25 or 29.97, or none", "warn")
  end
  local ok, err = pcall(api.project_set, {frame_rate = rate} as types.ProjectChanges) as (boolean, string)
  if not ok then
    return paw.notify(messages.reason(err), "warn")
  end
  paw.notify(string.format("frame rate %g fps: held times show as timecode", rate))
end

command.define(
  "framerate",
  framerate_command,
  {
    desc = "Set the frame rate of the project, which shows held times of marks as timecode: `framerate 25`, `framerate none`",
    raw = true,
  }
)

--- Edit the marks and the regions as text (`paw://marks`), the cursor on
--- the line of the mark at the cursor, as `<Space>re` does.
function M.edit()
  local g = paw.keymap.grid()
  local here: Mark
  if g and g.time then
    local beat = cursor_of(g)
    here = marks.at(beat)
  end
  paw.commands.exec("textbuf.open marks" .. (here and (" at=" .. here.id) or ""))
end

--- The next mark (`dir` 1) or the one before (-1), `count` times: to its
--- beat, and with `exact` to its part too. Says so when there is none.
function M.step(dir: integer, count?: integer, exact?: boolean)
  local g = time_grid()
  if not g then
    return
  end
  local beat = cursor_of(g)
  local found: Mark
  for _ = 1, count or 1 do
    local m: Mark
    if dir > 0 then
      m = marks.next(beat)
    else
      m = marks.prev(beat)
    end
    if not m then
      break
    end
    found, beat = m, m.beat
  end
  if not found then
    return paw.notify(dir > 0 and "no mark after the cursor" or "no mark before the cursor", "warn")
  end
  go(g, found.beat, found.part, exact)
end

--- What `K` says of the mark in the column of the cursor at `beat`: each
--- of its fields, as the screen of a mark shows them. Nil with no mark.
function M.describe_at(beat: number): contracts.Description
  local m = marks.at(beat)
  if not m then
    return nil
  end
  local title = "Mark " .. (m.letter or "") .. (m.name and ("  " .. m.name) or "")
  local at = paw.time.format(m.beat) .. " (" .. marks.held_text(m.seconds or paw.time.seconds(m.beat)) .. ")"
  if m.seconds then
    at = at .. ", held"
  end
  local lines: contracts.Description = {
    {text = title, style = "Title"},
    string.format("  %-9s %s", "at", at),
    string.format("  %-9s %s", "part", m.part and (part_name(m.part) or "gone") or "none"),
    string.format("  %-9s %s", "kind", m.kind or "none"),
    string.format("  %-9s %s", "note", m.note and m.note:gsub("\n", " ") as string or "none"),
    string.format("  %-9s %s", "color", m.color or "none"),
    {
      text = "  m<CR> renames   "
        .. paw.keymap.hint_key("<leader>re")
        .. " edits all   :delmarks "
        .. (m.letter or m.name or "")
        .. " removes",
      style = "Dim",
    },
  }
  return lines
end

return M
