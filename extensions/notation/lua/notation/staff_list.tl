--- The staves of a score as a list of names, and what a changed list makes
--- of the project. A line is a staff:
---
---   2 Flauti               a part with the instrument that its name says
---   Isolde (soprano)       a name of your own, and the instrument
---   Lead (bass clef)       a name with no instrument, and the clef of the staff
---   Corno 1 + 2            two parts on one staff
---   # Tuba                 a part that the score does not show
---
--- `list.parse` reads a line, `list.rows` writes the lines of the project,
--- and `list.plan` gives the steps from one to the other.

local type contracts = require("paw.contracts")
local type types = require("paw.types")
local instruments = require("notation.instruments")
local roster = require("notation.roster")
local api, util = paw.api, paw.util

local type Seat = roster.Seat

--- A player as a line gives it. `instrument` is what names the instrument:
--- the name itself, or the words after it. Nil for a part that has none.
local record Player
  name: string
  instrument: string
  clef: string
end

--- What a line reads as.
local record Staff is {Player}
  hidden: boolean
end

--- A line of the project's list: `id` is the part of its first player.
local record Item is contracts.TextItem
  id: integer
  parts: {integer}
  text: string
end

--- A line of a changed list. `id` is that of the item that it was, or nil.
local record Line
  id: integer
  staff: Staff
end

local record M
  type Staff = Staff
  type Item = Item
  type Line = Line
  --- The language that most names are in, English for none.
  language: function(names: {string}): string
  --- Whether a part has a staff in the score when it is not hidden:
  --- `notation.parts` gives it.
  has_staff: function(seat: Seat): boolean
  --- Put the notation view on the staff of a part: `notation.parts` gives it.
  open: function(part: integer)
end

--- The clefs that a line can give, by their words, and their words.
local CLEFS: {string: string} = {
  ["treble clef"] = "treble",
  ["bass clef"] = "bass",
  ["alto clef"] = "alto",
  ["tenor clef"] = "tenor",
  ["treble clef 8"] = "treble8",
  ["bass clef 8"] = "bass8",
  ["grand staff"] = "grand",
}
local CLEF_WORDS: {string: string} = {}
for words, clef in pairs(CLEFS) do
  CLEF_WORDS[clef] = words
end

--- What `:staff.name` keeps with a part.
local record Names
  name: string
  short: string
end

local record PartMeta
  part: Names
end

local function names_of(seat: Seat): Names
  return (seat.own as PartMeta).part or {}
end

--- The name of a part in the score.
local function name_of(seat: Seat): string
  return names_of(seat).name or seat.name
end

local function by_name(name: string): Seat
  for _, seat in ipairs((roster.score())) do
    if name_of(seat) == name then
      return seat
    end
  end
end

-- Lines ------------------------------------------------------------------------------

local NUMERALS: {string} = {"I", "II", "III", "IV", "V", "VI", "VII", "VIII"}

--- The name of a player with another number: "Corno 2 in Fa".
local function with_number(name: string, number: string): string
  local before, _, after = instruments.player(name)
  return ((before .. " " .. number .. " " .. after):match("^%s*(.-)%s*$"))
end

local function unknown(name: string): string
  if name:lower():find("^satb$") then
    return "`SATB` is four staves: a line for each of Soprano, Alto, Tenor and Bass, or `Choir` for two staves"
  end
  local near = instruments.near(name)
  local likely = #near > 0 and table.concat(near, ", ") .. "? Or " or ""
  local example = near[1] and near[1]:lower() or "treble clef"
  return string.format("no instrument `%s`: %s`%s (%s)` for a name of your own", name, likely, name, example)
end

local function player_of(text: string): Player, string
  local own, word = text:match("^(.-)%s*%(([^()]*)%)$")
  if own and own ~= "" then
    local clef = CLEFS[word:lower()]
    local read = not instruments.read(text) and instruments.read(word)
    if read then
      return {name = own, instrument = word}
    elseif clef and not instruments.read(text) then
      return {name = own, clef = clef}
    elseif not instruments.read(text) then
      return nil, unknown(word)
    end
  end
  if instruments.read(text) then
    return {name = text, instrument = text}
  elseif by_name(text) then
    return {name = text}
  end
  return nil, unknown(text)
end

--- Read a line: the staff, or nil and what is wrong.
function M.parse(text: string): Staff, string
  local hidden, rest = text:match("^%s*(#?)%s*(.-)%s*$")
  local out: Staff = {hidden = hidden ~= "" or nil}
  if by_name(rest) and not instruments.read(rest) then
    out[1] = {name = rest}
    return out
  end
  if (" " .. rest .. " "):find("%+%s+%+") or rest:find("^%+%s") or rest:find("%s%+$") then
    return nil, "a `+` stands between two players: `Flute 1 + 2`"
  end
  for piece in (rest .. " + "):gmatch("%s*(.-)%s+%+%s+") do
    if out[1] and (piece:match("^%d+$") or piece:match("^[IV]+$")) then
      piece = with_number(out[1].name, piece)
    end
    local player, why = player_of(piece)
    if not player then
      return nil, why
    end
    out[#out + 1] = player
  end
  if #out > 2 then
    return nil, "a staff takes two players: put the third on a line of its own"
  end
  return out
end

--- A line for each staff of the score, and for each hidden part.
function M.rows(): {Item}
  local seats, with = roster.score()
  local names: {string} = {}
  for i, seat in ipairs(seats) do
    names[i] = name_of(seat)
  end
  local read, language = instruments.read_all(names), M.language(names)
  local texts: {integer: string} = {}
  for i, seat in ipairs(seats) do
    local name = names[i]
    if seat.said and not (read[i] and read[i].row == seat.row) then
      local key = seat.own.key and " in " .. seat.own.key or ""
      name = string.format("%s (%s%s)", name, instruments.word(seat.row, language), key)
    elseif not seat.sure and seat.own.clef then
      name = string.format("%s (%s)", name, CLEF_WORDS[seat.own.clef])
    end
    texts[seat.id] = name
  end
  local out: {Item} = {}
  local second: {integer: boolean} = {}
  for _, seat in ipairs(seats) do
    if not second[seat.id] and M.has_staff(seat) then
      local item: Item = {id = seat.id, parts = {seat.id}, text = (seat.own.hidden and "# " or "") .. texts[seat.id]}
      local other = with[seat.id]
      if other then
        second[other] = true
        item.parts[2] = other
        local base, number = instruments.without_player(texts[other])
        local same = number and texts[other] == with_number(texts[seat.id], number) and base ~= texts[seat.id]
        item.text = item.text .. " + " .. (same and number or texts[other])
      end
      out[#out + 1] = item
    end
  end
  return out
end

function M.language(names: {string}): string
  return instruments.language(instruments.read_all(names))
end

-- From one list to the other --------------------------------------------------------

--- A player of the new list, with the part that plays it: one of the
--- project, or a new one.
local record Role
  player: Player
  part: integer
  read: instruments.Reading
  hidden: boolean
  --- The name that another part has already.
  twin: string
end

local record Plan
  staves: {{Role}}
  roles: {Role}
  --- The parts that no line names any more.
  left: {integer}
end

--- Give each player of the lines a part: the one of its line, else a part
--- of the same name that no line has now, else a new one.
local function assign(lines: {Line}, items: {Item}): Plan
  local plan: Plan = {staves = {}, roles = {}, left = {}}
  local item_of: {integer: Item} = {}
  local kept: {integer: boolean} = {}
  for _, item in ipairs(items) do
    item_of[item.id] = item
  end
  for i, line in ipairs(lines) do
    local staff: {Role} = {}
    for k, player in ipairs(line.staff) do
      staff[k] = {player = player, hidden = line.staff.hidden}
      plan.roles[#plan.roles + 1] = staff[k]
    end
    plan.staves[i] = staff
    local parts = line.id and item_of[line.id] and item_of[line.id].parts or {}
    local function take(role: Role, part: integer)
      role.part, kept[part] = part, true
    end
    for _, role in ipairs(staff) do
      for _, part in ipairs(parts) do
        if not role.part and not kept[part] and name_of(roster.of(part)) == role.player.name then
          take(role, part)
        end
      end
    end
    if #staff >= #parts then
      for _, role in ipairs(staff) do
        for _, part in ipairs(parts) do
          if not role.part and not kept[part] then
            take(role, part)
          end
        end
      end
    end
  end
  for _, item in ipairs(items) do
    for _, part in ipairs(item.parts) do
      if not kept[part] then
        plan.left[#plan.left + 1] = part
      end
    end
  end
  for _, role in ipairs(plan.roles) do
    for i, part in ipairs(plan.left) do
      if not role.part and instruments.same(name_of(roster.of(part)), role.player.name) then
        role.part = part
        table.remove(plan.left, i)
      end
    end
  end
  return plan
end

--- The next free name after one that a part has: "Viole 2", "Violini III".
local function free_name(name: string, taken: {string: boolean}): string
  local _, number = instruments.player(name)
  local roman = number and not tonumber(number)
  local n = 1
  for i, numeral in ipairs(NUMERALS) do
    if numeral == number then
      n = i
    end
  end
  n = not roman and math.tointeger(tonumber(number)) or n
  local out: string
  repeat
    n = n + 1
    out = with_number(name, roman and NUMERALS[n] or tostring(n))
  until not taken[out]
  return out
end

--- Read the instrument of each player. A part keeps the one that it has
--- while its line can mean it, and the names beside a line say the others.
local function read_roles(plan: Plan)
  local words: {string} = {}
  local known: {integer: instruments.Known} = {}
  for i, role in ipairs(plan.roles) do
    local player = role.player
    local seat = role.part and roster.of(role.part)
    words[i] = player.instrument or ""
    known[i] = {
      row = seat and seat.row and instruments.can_mean(words[i], seat.row) and seat.row or nil,
      person = player.instrument ~= player.name,
    }
  end
  for i, read in pairs(instruments.read_all(words, known)) do
    plan.roles[i].read = read
  end
end

--- Give a new part whose name is there already the next number.
local function name_twins(plan: Plan)
  local taken: {string: boolean} = {}
  for _, role in ipairs(plan.roles) do
    if role.part then
      taken[role.player.name] = true
    end
  end
  for _, role in ipairs(plan.roles) do
    local name = role.player.name
    if not role.part and taken[name] then
      local seat = by_name(name)
      role.twin = name
      role.player = {
        name = free_name(name, taken),
        instrument = role.player.instrument,
        clef = role.player.clef or seat and seat.own.clef,
      }
    end
    taken[role.player.name] = true
  end
end

--- What the first player of each line plays, and whether that is new: the
--- line is of no part, or gives its part another name.
function M.readings(lines: {Line}): {{instruments.Reading, boolean}}
  local plan = assign(lines, M.rows())
  read_roles(plan)
  local out: {{instruments.Reading, boolean}} = {}
  for i, staff in ipairs(plan.staves) do
    local first = staff[1]
    out[i] = {first.read, not first.part or name_of(roster.of(first.part)) ~= first.player.name}
  end
  return out
end

--- The part templates of the user and the project that are named for an
--- instrument, by its id: they give its sound.
local function sounds_of_user(): {string: paw.templates.Entry}
  local out: {string: paw.templates.Entry} = {}
  for _, entry in ipairs(paw.templates.list("part")) do
    local read = (entry.layer == "user" or entry.layer == "project") and instruments.read(entry.name)
    if read and not out[read.row.id] then
      out[read.row.id] = entry
    end
  end
  return out
end

local DRUM_KIT = paw.plugins.builtin_names.drums

--- Where the sound of a new part comes from, in words.
local enum Sound
  "your part templates"
  "paw's drum kit"
  "paw's synth"
end

--- The sound of a new part: the user's own for the instrument, else the drum
--- kit for a drum that it has, else paw's synth.
local function sound_of(role: Role, own: {string: paw.templates.Entry}): Sound
  local row = role.read and role.read.row
  if row and own[row.id] then
    return "your part templates"
  elseif row and row.kit and (not row.drum or DRUM_KIT[row.drum]) then
    return "paw's drum kit"
  end
  return "paw's synth"
end

--- The synth of an instrument whose notes fade.
local FADES: {string: number} = {sustain = 0, decay = 1.4, release = 0.4}

--- Make the part of a new staff at a place among the parts, with its sound.
local function make_part(role: Role, index: integer, own: {string: paw.templates.Entry}): integer
  local row = role.read and role.read.row
  local sound = sound_of(role, own)
  if sound == "your part templates" then
    local made = paw.templates.insert(own[row.id], {index = index - 1})
    api.part_set(made.part, {name = role.player.name})
    return made.part
  end
  local part = paw.add_part({name = role.player.name, index = index})
  if sound == "paw's drum kit" then
    part:add_device("drums")
  else
    part:add_device("synth", row and not row.sustains and FADES or nil)
  end
  return part.id
end

--- What a part keeps, with no name that `:staff.name` gave it.
local function without_names(own: roster.Own): roster.Own
  local kept = (own as PartMeta).part
  if kept then
    local rest = util.merge(kept as {string: string}, {}) as Names
    rest.name, rest.short = nil, nil
    (own as PartMeta).part = next(rest as {string: string}) and rest or nil
  end
  return own
end

--- What a part says of its instrument from now on.
local function keep_role(part: integer, role: Role, before: Seat)
  local meta = util.merge((api.part_get(part).meta or {}) as {string: roster.Own}, {})
  local own = util.merge((meta.notation or {}) as {string: string}, {}) as roster.Own
  local row = role.read and role.read.row
  if row and row ~= (before and before.row) then
    own.instrument, own.clef, own.transpose = row.id, nil, nil
  elseif row and role.read.key ~= before.key then
    own.transpose = nil
  end
  own.key = role.player.instrument ~= role.player.name and role.read and role.read.key or nil
  own.clef = role.player.clef or own.clef
  own.hidden = role.hidden
  if before and name_of(before) ~= role.player.name then
    own = without_names(own)
    api.part_set(part, {name = role.player.name})
  end
  meta.notation = own
  api.part_set(part, {meta = meta as {string: types.Meta}})
end

--- The clef of an instrument in words.
function M.clef(row: instruments.Row): string
  return row.clefs and CLEF_WORDS[#row.clefs == 2 and "grand" or row.clefs[1]] or "clef by the notes"
end

--- How a staff is written, in words: "alto clef", "treble clef, in F".
function M.written(row: instruments.Row, key: string): string
  local clef = M.clef(row)
  local written = instruments.written(row, key)
  if not written then
    return clef
  end
  local letter, rest = written:match("^(%S+)%s*(.*)$")
  if letter == "C" then
    return rest == "" and clef or clef .. (rest:find("^up") and ", sounds higher" or ", sounds an octave lower")
  end
  return clef .. ", in " .. letter
end

local type Order = {integer | {integer}}

local function order_text(order: Order): string
  local out: {string} = {}
  for i, item in ipairs(order) do
    out[i] = item is integer and tostring(item) or table.concat(item as {integer}, "+")
  end
  return table.concat(out, " ")
end

--- The order that a plan asks for.
local function order_of(plan: Plan): Order
  local out: Order = {}
  for i, staff in ipairs(plan.staves) do
    out[i] = #staff == 2 and {staff[1].part, staff[2].part} or staff[1].part
  end
  return out
end

--- The order that the project has now of the parts of a plan.
local function order_now(plan: Plan): Order
  local listed: {integer: boolean} = {}
  for _, role in ipairs(plan.roles) do
    listed[role.part or 0] = true
  end
  local out: Order = {}
  for _, item in ipairs(roster.order()) do
    if listed[item is integer and item or (item as {integer})[1]] then
      out[#out + 1] = item
    end
  end
  return out
end

local function has_order(plan: Plan): boolean
  return order_text(order_now(plan)) == order_text(order_of(plan))
end

--- Two or more names, the first three of them and how many more there are.
local function some(names: {string}): string
  if #names <= 3 then
    return table.concat(names, ", ")
  end
  return table.concat(names, ", ", 1, 2) .. string.format(" and %d more", #names - 2)
end

--- Whether a part has the sound that a new staff gets, with no change.
local function has_first_sound(part: integer): boolean
  local devices = paw.part(part):devices()
  if #devices > 1 or #api.lane_list(part) > 0 then
    return false
  end
  local device = devices[1] and api.device_get(devices[1].id)
  if not device then
    return true
  elseif device.kind ~= "synth" and device.kind ~= "drums" then
    return false
  end
  for _, info in ipairs(device.param_info) do
    local value = device.params[info.key] or info.default
    local first = value - info.default
    local fades = value - (FADES[info.key] or info.default)
    if math.abs(first) > 1e-4 and math.abs(fades) > 1e-4 then
      return false
    end
  end
  return true
end

--- What goes with a part, in words: its clips, and a sound that the user
--- chose. Nil for an empty staff as `:w` made it.
local function held_by(part: integer): string
  local count = #api.clip_list(part)
  local held: {string} = {}
  if count > 0 then
    held[1] = count .. (count == 1 and " clip" or " clips")
  end
  if not has_first_sound(part) then
    held[#held + 1] = "its devices"
  end
  return #held > 0 and api.part_get(part).name .. ": " .. table.concat(held, ", ") or nil
end

--- Make the new parts of a plan, each one after the part before it.
local function make_new(plan: Plan)
  local own = sounds_of_user()
  local index = 0
  for _, role in ipairs(plan.roles) do
    if role.part then
      index = roster.index(role.part)
    else
      index = index + 1
      role.part = make_part(role, index, own)
      keep_role(role.part, role, nil)
    end
  end
end

--- How many new parts get each sound, in words: "17 with paw's synth".
local function sounds_text(roles: {Role}): string
  local own = sounds_of_user()
  local sounds: {Sound} = {}
  local counts: {string: integer} = {}
  for _, role in ipairs(roles) do
    local sound = sound_of(role, own)
    if not counts[sound] then
      sounds[#sounds + 1] = sound
    end
    counts[sound] = (counts[sound] or 0) + 1
  end
  local out: {string} = {}
  for i, sound in ipairs(sounds) do
    out[i] = (#sounds > 1 and counts[sound] .. " " or "") .. "with " .. sound
  end
  return table.concat(out, ", ")
end

--- The steps from the staves of the project (`items`) to the ones that the
--- lines ask for. A part that no line names any more is deleted, and what
--- it holds is a loss that is said first.
function M.plan(lines: {Line}, items: {Item}): {contracts.PlanStep}
  local plan = assign(lines, items)
  read_roles(plan)
  name_twins(plan)
  local steps: {contracts.PlanStep} = {}
  local function add(text: string, run: function())
    steps[#steps + 1] = {text = text, run = function() run() end}
  end

  local gone: {string} = {}
  for i, part in ipairs(plan.left) do
    gone[i] = name_of(roster.of(part))
  end
  if #gone > 0 then
    add(
      some(gone) .. " deleted",
      function()
        for _, part in ipairs(plan.left) do
          api.part_remove(part)
        end
      end
    )
  end
  for _, part in ipairs(plan.left) do
    local held = held_by(part)
    if held then
      steps[#steps + 1] = {text = held, loss = true}
    end
  end

  for _, role in ipairs(plan.roles) do
    local seat = role.part and roster.of(role.part)
    if seat then
      local row = role.read and role.read.row
      local other = row and seat.row and (row ~= seat.row or role.read.key ~= seat.key)
      local renamed = name_of(seat) ~= role.player.name
      local clef = role.player.clef and role.player.clef ~= seat.own.clef
      local text: string
      if renamed or other then
        local now = renamed and role.player.name or instruments.word(role.read.row, role.read.language)
        text = string.format("%s is %s now", name_of(seat), now)
        if other then
          text = text .. " (" .. M.written(row, role.read.key) .. ")"
        end
      elseif clef then
        text = string.format("%s has the %s clef", role.player.name, role.player.clef)
      elseif (seat.own.hidden == true) ~= (role.hidden == true) then
        text = role.player.name .. (role.hidden and " is not in the score" or " is in the score")
      end
      if text then
        add(text, function() keep_role(role.part, role, seat) end)
      end
    end
  end

  local new: {Role} = {}
  local names: {string} = {}
  local twins: {string} = {}
  for _, role in ipairs(plan.roles) do
    if not role.part then
      new[#new + 1], names[#names + 1] = role, role.player.name
      if role.twin then
        twins[#twins + 1] = string.format("%s is there: the new staff is %s", role.twin, role.player.name)
      end
    end
  end
  if #new > 0 then
    local what = #new == 1 and names[1] .. " is new, " or string.format("%d new staves, ", #new)
    add(
      (#twins > 0 and twins[1] .. (#twins > 1 and string.format(" (and %d more)", #twins - 1) or "") .. ", " or what)
        .. sounds_text(new),
      function() make_new(plan) end
    )
  end

  local moved = #plan.left == 0 and #new == 0 and not has_order(plan)
  steps[#steps + 1] = {
    text = "the staves have a new order",
    quiet = not moved,
    run = function()
      if not has_order(plan) then
        roster.keep_order(order_of(plan))
      end
    end,
  }
  return steps
end

--- The places of lines in the order of a score, by where the instrument of
--- each stands: what `=` does. Lines of no known instrument stay after the
--- line before them.
function M.score_order(read: {integer: instruments.Reading}, count: integer): {integer}
  local record Key
    line: integer
    family: integer
    place: integer
  end
  local keys: {Key} = {}
  local family, place = 0, 0
  for i = 1, count do
    if read[i] then
      place, family = instruments.place(read[i].row)
    end
    keys[i] = {line = i, family = family, place = place}
  end
  table.sort(
    keys,
    function(a: Key, b: Key): boolean
      if a.family ~= b.family then
        return a.family < b.family
      elseif a.place ~= b.place then
        return a.place < b.place
      end
      return a.line < b.line
    end
  )
  local out: {integer} = {}
  for i, key in ipairs(keys) do
    out[i] = key.line
  end
  return out
end

return M
