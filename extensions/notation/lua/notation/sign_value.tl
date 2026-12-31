--- The values of a sign of the score: a number (a finger, the strokes of a
--- tremolo), one word of a list (the accidental of a trill), or a text (a
--- direction in a box). A row of `notation.signs` names up to two of them:
--- `+` `-` change the first, and `}` `{` the second.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local enum Kind
  "number"
  "word"
  "text"
end

--- The line around a text.
local enum Frame
  "none"
  "box"
  "circle"
end

--- One word of a list, and its form in each place. A form that is not given is the
--- word.
local record Choice
  word: string
  --- Other words that a person types for it.
  also: {string}
  --- The glyph of SMuFL that the page draws beside the sign.
  glyph: string
  sign: string
  ascii: string
  xml: string
  lily: string
end

--- What a value of a sign can be.
local record Value
  kind: Kind
  --- Its name, for `K` and the messages.
  what: string
  --- A number from `least` to `most`, by steps of `step` (1).
  least: number
  most: number
  step: number
  --- What it is when none is typed: a number, or a word of the list. Without one the
  --- sign has no such value until it is typed.
  usual: number | string
  --- The value is a text of digits, one for each note.
  digits: boolean
  choices: {Choice}
  --- The usual line around a text.
  frame: Frame
end

--- What a score keeps of one sign beside its name.
local record Setting
  value: string | number
  second: string | number
  frame: Frame
  --- How many half spaces it is above its usual place.
  away: integer
end

local record M
  type Kind = Kind
  type Frame = Frame
  type Choice = Choice
  type Value = Value
  type Setting = Setting
end

--- A value as text, or nil.
function M.text(value: string | number): string
  if value is number then
    return string.format("%g", value)
  end
  return value as string
end

--- The value that a sign has when none is typed, as text, or nil.
function M.usual(of: Value): string
  return of and M.text(of.usual) or nil
end

--- The word of a list that has a name, or nil.
local function choice(of: Value, word: string): Choice
  for _, one in ipairs(of.choices or {}) do
    if one.word == word then
      return one
    end
  end
  return nil
end

local FRAMED: {string: Frame} = {["^%[(.+)%]$"] = "box", ["^%((.+)%)$"] = "circle"}

--- Read what a person typed for a value: the value as text and the line around
--- a text (`[text]` a box, `(text)` a circle), or nil when it is none.
function M.parse(of: Value, typed: string): string, Frame
  if of.kind == "text" then
    for pattern, frame in pairs(FRAMED) do
      local inside = typed:match(pattern)
      if inside then
        return inside, frame
      end
    end
    return typed ~= "" and typed or nil, nil
  end
  local lower = typed:lower()
  if of.kind == "word" then
    for _, one in ipairs(of.choices) do
      for _, word in ipairs({one.word, table.unpack(one.also or {})}) do
        if word == lower then
          return one.word, nil
        end
      end
    end
    return nil, nil
  end
  if of.digits then
    local set = string.format("^[%g-%g]+$", of.least, of.most)
    return lower:match(set), nil
  end
  local number = tonumber(lower)
  if not number or number < of.least or number > of.most then
    return nil, nil
  end
  return M.text(number), nil
end

--- What a value can be, for a message.
function M.range(of: Value): string
  if of.kind == "text" then
    return "a text"
  elseif of.kind == "word" then
    local words: {string} = {}
    for i, one in ipairs(of.choices) do
      words[i] = one.word
    end
    return table.concat(words, ", ")
  end
  return string.format("%g to %g", of.least, of.most)
end

--- The value `by` steps on, as text, or nil and why there is none. A list with
--- no usual word has a step before its first one, where the sign has no value.
function M.step(of: Value, value: string, by: integer): string, string
  local name = (of.what or "value") .. (value and " " .. value or "")
  if of.kind == "text" then
    return nil, "a text has no next one: type the new text"
  elseif of.kind == "word" then
    local at = 0
    for i, one in ipairs(of.choices) do
      if one.word == value then
        at = i
      end
    end
    local new = at + by
    if new > #of.choices or new < (of.usual and 1 or 0) then
      return nil, name .. " is the last one"
    end
    return new == 0 and "" or of.choices[new].word, nil
  end
  if of.digits and #(value or "") > 1 then
    return nil, "more than one number: type the new ones, as in \\af35"
  end
  local new = (tonumber(value) or 0) + by * (of.step or 1)
  if new < of.least - 1e-9 or new > of.most + 1e-9 then
    return nil, name .. " is the last one"
  end
  return M.text(new), nil
end

--- What the score keeps for a value, or nil for none. A number is a number,
--- but for one digit for each note.
function M.kept(of: Value, value: string): string | number
  if not of or not value or value == "" then
    return nil
  end
  if of.kind == "number" and not of.digits then
    return tonumber(value)
  end
  return value
end

--- A value in cells, or "" for none: a text with its frame as brackets.
function M.cell(of: Value, value: string, frame: Frame, ascii: boolean): string
  if not of or not value then
    return ""
  elseif of.kind == "word" then
    local one = choice(of, value)
    return one and (ascii and one.ascii or one.sign) or value
  elseif frame == "box" then
    return "[" .. value .. "]"
  elseif frame == "circle" then
    return "(" .. value .. ")"
  end
  return value
end

--- The glyph of a value beside its sign, or nil.
function M.glyph(of: Value, value: string): string
  local one = of and value and choice(of, value)
  return one and one.glyph or nil
end

local XML: {string: string} = {["&"] = "&amp;", ["<"] = "&lt;", [">"] = "&gt;", ['"'] = "&quot;"}

--- A text for MusicXML.
function M.escaped(text: string): string
  return (text:gsub('[&<>"]', XML))
end

--- A value in MusicXML, or "" for none.
function M.xml(of: Value, value: string): string
  if not of or not value then
    return ""
  end
  local one = choice(of, value)
  return M.escaped(one and one.xml or value)
end

--- A text as a string of LilyPond.
function M.quoted(text: string): string
  return '"' .. text:gsub("\\", "\\\\"):gsub('"', '\\"') .. '"'
end

--- A value in LilyPond, or "" for none: a text is a markup with its frame.
function M.lily(of: Value, value: string, frame: Frame): string
  if not of or not value then
    return ""
  elseif of.kind ~= "text" then
    local one = choice(of, value)
    return one and one.lily or value
  end
  local line = frame == "box" and "\\box " or frame == "circle" and "\\circle " or ""
  return line .. M.quoted(value)
end

--- The value that an element of a file says, and whether it is only near to it:
--- nil and true for a word that is not in the list, or a number out of range.
function M.said(of: Value, text: string): string, boolean
  local said = (text or ""):match("^%s*(.-)%s*$")
  if of.kind == "text" then
    return said ~= "" and said or nil, said == ""
  elseif of.kind == "word" then
    for _, one in ipairs(of.choices) do
      if (one.xml or one.word) == said then
        return one.word, false
      end
    end
    return nil, said ~= ""
  end
  local number = tonumber(said:match("%d+%.?%d*"))
  if of.digits then
    local digits = said:match("%d+")
    return digits or M.usual(of), digits == nil
  elseif not number or number < of.least or number > of.most then
    return M.usual(of), number ~= nil
  end
  return M.text(number), false
end

return M
