--- The signs of a score in its files: the elements of MusicXML and the words
--- of LilyPond that the rows of `notation.signs` name, with their values.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local signs = require("notation.signs")
local values = require("notation.sign_value")

local type Sign = signs.Sign
local type Shown = signs.Shown

--- An element of a MusicXML file.
local record Element
  name: string
  text: string
  attr: {string: string}
end

local record M
  type Element = Element
end

--- What this module reads of a score (`notation.doc`, `notation.midi`).
local record Ref
end

local record Frame
  starts: {number}
  index: {string: integer}
end

local record Mark
  kind: string
  value: string
  staff: string
  from: Ref
  set: signs.Setting
end

local record Score
  marks: {Mark}
end

local record Source
  id: string
  kind: string
  grace: string
end

local record Documents
  frame: function(Score): Frame
  each: function(Score, function(ev: Source, mi: integer, staff: string, voice: integer, s: number, e: number))
end

local record Midi
  at_of: function(Score, Frame, Ref): number
end

--- The signs that a score has on rests, each as an event with `art`: by the id of
--- the event that is there now, or by the measure and the staff
--- (`<measure>:<staff>`) of a bar with nothing in it.
function M.on_rests(sc: Score): {string: signs.Event}
  local out: {string: signs.Event} = {}
  local D = package.loaded["notation.doc"] as Documents
  local midi = package.loaded["notation.midi"] as Midi
  local frame: Frame = nil
  for _, mk in ipairs(sc.marks or {}) do
    if mk.kind == "sign" then
      frame = frame or D.frame(sc)
      local t = midi.at_of(sc, frame, mk.from)
      local key: string = nil
      local rests = false
      D.each(
        sc,
        function(ev: Source, _: integer, staff: string, _: integer, s: number, e: number)
          if staff == mk.staff and not ev.grace and t and s <= t and t < e and not rests then
            key, rests = ev.id, ev.kind == "rest"
          end
        end
      )
      for i, start in ipairs(frame.starts) do
        if not key and t and t >= start and t < (frame.starts[i + 1] or math.huge) then
          key = i .. ":" .. mk.staff
        end
      end
      if key then
        local sign = signs.get(mk.value) or signs.unknown(mk.value)
        out[key] = out[key] or {}
        signs.keep(out[key], sign, mk.set or {})
      end
    end
  end
  return out
end

-- MusicXML -------------------------------------------------------------------------------------

--- The attributes of a text such as `type="down" size="8"`.
local function attributes(text: string): {string: string}
  local out: {string: string} = {}
  for key, value in (text or ""):gmatch('([%w%-]+)="([^"]*)"') do
    out[key] = value
  end
  return out
end

--- The text of an element, with nothing for the usual one.
local function said_by(text: string): string
  local said = (text or ""):match("^%s*(.-)%s*$")
  return said == "normal" and "" or said
end

--- Whether a form of a row holds a value.
local function holds(form: string): boolean
  return form ~= nil and form:find("{", 1, true) ~= nil
end

--- How well an element of a file agrees with a row: nil when it says something
--- else, and more for each thing that both say.
local function agrees(sign: Sign, element: Element): integer
  local score = 0
  for key, value in pairs(attributes(sign.xml.attributes)) do
    local said = element.attr[key]
    if said and said ~= value and not holds(value) then
      return nil
    end
    score = score + (said and 10 or -1)
  end
  local text = said_by(element.text)
  local own = sign.xml.text
  if holds(own) then
    return score
  end
  if text ~= "" and own and said_by(own) ~= text then
    return nil
  end
  return score + (said_by(own) == text and 10 or 0)
end

--- What an element says where a row has `{}`: in an attribute, or else in its text.
local function value_text(sign: Sign, element: Element): string
  for key, value in pairs(attributes(sign.xml.attributes)) do
    if value == "{}" then
      return element.attr[key]
    end
  end
  return element.text
end

local FRAMES: {string: signs.Frame} = {
  rectangle = "box", square = "box", circle = "circle", oval = "circle", none = "none"
}
local ENCLOSURE: {signs.Frame: string} = {box = "rectangle", circle = "circle"}

--- The row of an element of MusicXML under `parent`, its values, and whether
--- the row is only the nearest one, or nil when no row has the element. `after` is
--- the element after it in the file, which can hold its second value.
function M.read(parent: string, element: Element, after?: Element): Sign, signs.Setting, boolean
  local best: Sign = nil
  local usual_one: Sign = nil
  local most = -math.huge
  for _, sign in ipairs(signs.with_element(parent, element.name)) do
    local score = agrees(sign, element)
    if score and score > most then
      best, most = sign, score
    end
    local kind = attributes(sign.xml.attributes).type
    local other_line = sign.form == "span" and element.attr.type and element.attr.type ~= kind
    usual_one = usual_one or sign.xml.any and not other_line and sign or nil
  end
  local sign = best or usual_one
  if not sign then
    return nil, nil, false
  end
  local near = best == nil
  for _, other in ipairs(sign.xml.near or {}) do
    near = near or other == element.name
  end
  local set: signs.Setting = {}
  if sign.value then
    local value, only_near = values.said(sign.value, value_text(sign, element))
    set.value, near = value, near or only_near
    set.frame = sign.value.kind == "text" and FRAMES[element.attr.enclosure] or nil
  end
  if sign.second and after and after.name == sign.xml.second then
    local second, only_near = values.said(sign.second, after.text)
    set.second, near = second, near or only_near
  end
  return sign, set, near
end

--- The element of a sign as MusicXML. `more` is attributes beside those of
--- its row, and `stop` gives the end of a line.
function M.xml(shown: Shown, more?: string, stop?: boolean): string
  local sign = shown.sign
  local xml = sign.xml
  local value, second = values.xml(sign.value, shown.value), values.xml(sign.second, shown.second)
  local after = xml.second and second ~= "" and not stop
  local more_second = after and "<" .. xml.second .. ">" .. second .. "</" .. xml.second .. ">" or ""
  local parts = {"<" .. xml.element}
  local own = stop and xml.stop or xml.attributes
  if own then
    parts[#parts + 1] = signs.filled(own, value, second)
  end
  if more and more ~= "" then
    parts[#parts + 1] = more
  end
  local line = sign.value and sign.value.kind == "text" and ENCLOSURE[shown.frame]
  if line then
    parts[#parts + 1] = 'enclosure="' .. line .. '"'
  end
  local head = table.concat(parts, " ")
  local text = not stop and xml.text or ""
  local out = text == "" and head .. "/>"
    or head .. ">" .. signs.filled(text, value, second) .. "</" .. xml.element .. ">"
  if xml.with and not stop then
    return "<" .. xml.with .. "/>" .. more_second .. out
  end
  return out .. more_second
end

--- The elements of the signs of a chord in the `<notations>` of its note `i` of
--- `count`, the lowest first, and its `<notehead>` or nil. A sign goes on the
--- first note, but an arpeggio and a head go on each, and digits one on each.
function M.notations(ev: signs.Event, i: integer, count: integer): {string}, string
  local parents: {string} = {}
  local held: {string: {string}} = {}
  local head: string = nil
  for _, shown in ipairs(signs.of(ev)) do
    local sign = shown.sign
    local digits = sign.value and sign.value.digits and (shown.value or "")
    local mine: {Shown} = {}
    if digits then
      for digit in digits:sub(i, i == count and -1 or i):gmatch(".") do
        mine[#mine + 1] = signs.with(sign, {value = digit})
      end
    elseif i == 1 or sign.keep then
      mine[1] = shown
    end
    if sign.xml and sign.xml.parent == "note" then
      head = M.xml(shown)
    elseif sign.xml then
      for _, one in ipairs(mine) do
        local parent = sign.xml.parent
        if not held[parent] then
          held[parent] = {}
          parents[#parents + 1] = parent
        end
        table.insert(held[parent], M.xml(one))
      end
    end
  end
  local out: {string} = {}
  for _, parent in ipairs(parents) do
    local inside = table.concat(held[parent])
    out[#out + 1] = parent == "notations" and inside or "<" .. parent .. ">" .. inside .. "</" .. parent .. ">"
  end
  return out, head
end

--- The `<dynamics>` of a dynamic mark. One with no row says its name.
function M.dynamics(mk: signs.Mark): string
  local shown = signs.mark(mk)
  local inside = shown.sign.xml and M.xml(shown)
    or "<other-dynamics>" .. values.escaped(shown.sign.name) .. "</other-dynamics>"
  return "<dynamics>" .. inside .. "</dynamics>"
end

-- LilyPond -------------------------------------------------------------------------------------

--- The words of a sign with a value, inside a markup of LilyPond.
function M.words(shown: Shown): string
  local form = shown.sign.page.text or shown.sign.text or "{}"
  local before, after = form:match("^(.-){}(.*)$")
  if not before then
    return values.quoted(form)
  end
  local parts: {string} = {}
  for _, one in ipairs({before, after}) do
    parts[#parts + 1] = one ~= "" and values.quoted(one) or ""
  end
  return parts[1] .. " " .. values.lily(shown.sign.value, shown.value, shown.frame) .. " " .. parts[2]
end

--- What a sign writes in LilyPond: before its note, after it, and after all that
--- is on the note. With no form in its row, it is its words over the note.
--- `stop` gives the end of a line.
function M.lily(shown: Shown, stop?: boolean): string, string, string
  local sign = shown.sign
  local lily = sign.lily
  if not lily then
    return "", stop and "" or "^" .. values.quoted(sign.words[1]), ""
  end
  local value = values.lily(sign.value, shown.value, shown.frame)
  local second = values.lily(sign.second, shown.second, "none")
  local function filled(form: string): string
    return signs.filled(form or "", value, second)
  end
  if stop then
    return filled(lily.stop_before), filled(lily.stop_after), filled(lily.stop_later)
  end
  local after = lily.values and lily.values[tonumber(shown.value) as integer]
    or shown.second and lily.after_second
    or lily.after
  return filled(lily.before), filled(after), filled(lily.later)
end

return M
