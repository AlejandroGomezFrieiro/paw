--- The texts at the head of a score: its title, who made it, and the
--- copyright at the foot of the first page. Each one is a key of the
--- project's `meta`, has a command (`:score.composer`), comes from a
--- MusicXML file, and goes to a MusicXML and a LilyPond file.
---
---   texts.of("name", "Oboe")   what heads a page of the oboe's part
---   texts.block(look, texts, room, measure)   the lines, where the first page has them
---   texts.wrap(text, room, width)             a text in lines that fit a room
---   texts.from_xml(root)       the texts of a MusicXML score
---   texts.to_xml(texts, look)  their elements, for a MusicXML file
local type contracts = require("paw.contracts")
local missing = require("notation.letters")
local style = require("notation.style")

local type XmlModule = require("paw.xml")

local api, util, xml = paw.api, paw.util, paw.xml

--- One text. `creator` is its role in MusicXML, `credit` the kind of text
--- on the page there, and `lily` its field in the header of LilyPond.
local record Field
  name: string
  about: string
  creator: string
  credit: string
  lily: string
end

--- The texts by the name of their field, and `part`, the instrument at the
--- head of a part.
local type Texts = {string: string}

--- A line at the head of the first page: its field, its top in staff spaces from the
--- margin, its size, its letters (`bold`) and the side that it stands at.
local record Line
  name: string
  text: string
  at: number
  size: number
  letters: string
  align: string
end

local record M
  type Field = Field
  type Texts = Texts
  type Line = Line
  fields: {Field}
end

M.fields = {
  {name = "title", about = "The title", credit = "title", lily = "title"},
  {name = "subtitle", about = "The subtitle, under the title", credit = "subtitle", lily = "subtitle"},
  {
    name = "composer",
    about = "The composer, at the right",
    creator = "composer",
    credit = "composer",
    lily = "composer",
  },
  {
    name = "arranger",
    about = "The arranger, under the composer",
    creator = "arranger",
    credit = "arranger",
    lily = "arranger",
  },
  {
    name = "lyricist",
    about = "The author of the words, at the left",
    creator = "lyricist",
    credit = "lyricist",
    lily = "poet",
  },
  {name = "dedication", about = "The dedication, over the title", credit = "dedication", lily = "dedication"},
  {name = "copyright", about = "The copyright, at the foot of the first page", credit = "rights", lily = "copyright"},
}

for _, field in ipairs(M.fields) do
  paw.meta.define(field.name, {title = field.about .. " of a score"})
end

local project_field = api.project_get as function(string): Texts

--- What the project keeps as its own texts.
function M.own(): Texts
  local meta = project_field("meta") or {}
  local out: Texts = {}
  for _, field in ipairs(M.fields) do
    local text = meta[field.name]
    if text is string and text ~= "" then
      out[field.name] = text
    end
  end
  return out
end

--- Give the project texts, "" to take one away. The caller ends the undo
--- step.
function M.put(texts: Texts)
  local meta = util.merge(project_field("meta") or {}, {})
  for _, field in ipairs(M.fields) do
    local text = texts[field.name]
    if text then
      meta[field.name] = text ~= "" and text or nil
    end
  end
  api.project_set({meta = meta})
end

--- What heads a page: the project's texts, with its name (else `name`) for
--- a title that it has not, and the instrument of a `part`.
function M.of(name?: string, part?: string): Texts
  local out = M.own()
  local project = (api.project_get as function(string): string)("name")
  if not out.title then
    out.title = project and project ~= "" and project ~= "untitled" and project or name or ""
  end
  out.part = part
  return out
end

-- Long texts ------------------------------------------------------------------------

--- The least size of a long text, of its own size. A text that is a little
--- too long for one line gets smaller to `CLOSE`, and one that is too long
--- for two lines gets smaller to `LEAST` before it takes a third one.
local CLOSE, LEAST = 0.9, 0.7

--- A piece of a text that stays on one line: a word, or a character of a
--- word that is longer than a line. `space` is the room before it.
local record Piece
  text: string
  width: number
  space: number
end

local function pieces_of(text: string, room: number, width: function(string): number): {Piece}
  local out: {Piece} = {}
  local space = width(" ")
  for word in text:gmatch("%S+") do
    local whole = width(word)
    if whole <= room then
      out[#out + 1] = {text = word, width = whole, space = space}
    else
      for char in word:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
        out[#out + 1] = {text = char, width = width(char), space = 0}
      end
    end
  end
  return out
end

--- The lines that pieces make in a room, each one as full as it can be.
local function filled(pieces: {Piece}, room: number): {string}
  local out: {string} = {}
  local used = math.huge
  for _, piece in ipairs(pieces) do
    if used + piece.space + piece.width > room then
      out[#out + 1], used = piece.text, piece.width
    else
      out[#out] = out[#out] .. (piece.space > 0 and " " or "") .. piece.text
      used = used + piece.space + piece.width
    end
  end
  return out
end

--- The same number of lines, as equal in width as they can be.
local function shared(pieces: {Piece}, room: number): {string}
  local best = filled(pieces, room)
  local least, most = room / #best / 2, room
  for _ = 1, 12 do
    local try = (least + most) / 2
    local lines = filled(pieces, try)
    if #lines == #best then
      best, most = lines, try
    else
      least = try
    end
  end
  return best
end

--- A text in lines that fit `room`, and the size of its letters, of their
--- own size. `width` measures a text in its own size.
function M.wrap(text: string, room: number, width: function(string): number): {string}, number
  local whole = width(text)
  if whole * CLOSE <= room then
    return {text}, math.min(1, room / whole)
  end
  local pieces = pieces_of(text, room, width)
  for _, scale in ipairs({1.0, (1 + LEAST) / 2, LEAST}) do
    if #filled(pieces, room / scale) <= 2 or scale == LEAST then
      return shared(pieces, room / scale), scale
    end
  end
end

--- How wide a text is in letters of a size, both in one unit.
local type Measure = function(text: string, size: number, letters: string): number

--- The lines at the head of the first page, and the height that they take
--- in staff spaces. The copyright is not one of them. `room` is the width
--- between the margins, in staff spaces.
function M.block(look: style.Look, texts: Texts, room: number, measure: Measure): {Line}, number
  local out: {Line} = {}
  local at = 0.0
  local small = look.composer_size as number
  local function put(name: string, size: number, letters: string, align: string, leading: number)
    local text = texts[name]
    if text and text ~= "" then
      local most = align == "center" and room or room / 2 - 1
      local lines, scale = M.wrap(text, most, function(part: string): number return measure(part, size, letters) end)
      size = size * scale
      for i, line in ipairs(lines) do
        out[#out + 1] = {name = name, text = line, at = at, size = size, letters = letters, align = align}
        at = at + (i < #lines and 1.2 or leading) * size
      end
    end
  end
  put("dedication", small, "italic", "center", 1.7)
  put("title", look.title_size as number, look.title_letters as string, "center", 1.3)
  put("subtitle", look.subtitle_size as number, look.subtitle_letters as string, "center", 1.4)
  local sides = math.max(at + 0.4, 4.2)
  local function column(names: {string}, align: string): number
    at = sides
    for _, name in ipairs(names) do
      if name == "part" then
        put(name, look.part_name_size as number, look.part_name_letters as string, align, 1.5)
      else
        put(name, small, look.composer_letters as string, align, 1.4)
      end
    end
    return at
  end
  local left = column({"part", "lyricist"}, "left")
  local right = column({"composer", "arranger"}, "right")
  return out, math.max(left, right) + 2
end

-- MusicXML --------------------------------------------------------------------------

--- A text of a file on one line, with single spaces.
function M.plain(text: string): string
  return (tostring(text or ""):gsub("%s+", " "):match("^%s*(.-)%s*$"))
end

--- The words of a text on the page of a file.
local function words_of(credit: XmlModule.Element): string
  local out: {string} = {}
  for _, words in ipairs(xml.children(credit, "credit-words")) do
    out[#out + 1] = words.text
  end
  return M.plain(table.concat(out, " "))
end

--- The texts of a MusicXML score: from its head, and from the page for the
--- ones that the head has not. Several names of one role are one text.
function M.from_xml(root: XmlModule.Element): Texts
  local out: Texts = {}
  local function add(name: string, text: string)
    text = M.plain(text)
    if text ~= "" then
      out[name] = out[name] and out[name] .. ", " .. text or text
    end
  end
  local head = xml.child(root, "identification")
  add("title", xml.text(xml.child(root, "work"), "work-title"))
  local movement = M.plain(xml.text(root, "movement-title"))
  if movement ~= (out.title or "") then
    add(out.title and "subtitle" or "title", movement)
  end
  for _, creator in ipairs(xml.children(head, "creator")) do
    local role = creator.attr.type as string
    for _, field in ipairs(M.fields) do
      if field.creator and (field.creator == role or field.lily == role) then
        add(field.name, creator.text)
      end
    end
  end
  for _, rights in ipairs(xml.children(head, "rights")) do
    add("copyright", rights.text)
  end
  local headed = util.merge(out, {})
  for _, credit in ipairs(xml.children(root, "credit")) do
    local kind = xml.text(credit, "credit-type")
    for _, field in ipairs(M.fields) do
      if field.credit == kind and not headed[field.name] then
        add(field.name, words_of(credit))
      end
    end
  end
  return out
end

--- The words on the page of a MusicXML score, one text for each `credit`.
function M.credits(root: XmlModule.Element): {string}
  local out: {string} = {}
  for _, credit in ipairs(xml.children(root, "credit")) do
    if xml.text(credit, "credit-type") ~= "page number" then
      out[#out + 1] = words_of(credit)
    end
  end
  return out
end

--- The lines of a MusicXML file that hold the texts, up to its list of
--- parts: its head, the sheet of paper, and each text at the place that it
--- has on paw's first page. A tenth is a tenth of a staff space.
function M.to_xml(texts: Texts, look: style.Look, measure: Measure): {string}
  local out: {string} = {}
  local people: {string} = {}
  local credits: {string} = {}
  local asked = look.staff_size
  local staff: number = asked is number and asked or style.STANDARD
  local tenths = 40 / staff
  local sheet = style.PAPERS[look.paper as string]
  local width, height = sheet.width * tenths, sheet.height * tenths
  local margin = (look.page_margin as number) * tenths
  local across: {string: number} = {left = margin, center = width / 2, right = width - margin}

  local function credit(name: string, text: string, size: number, align: string, down: number, letters: string)
    credits[#credits + 1] = string.format(
      '  <credit page="1"><credit-type>%s</credit-type><credit-words default-x="%.0f" default-y="%.0f"'
        .. ' font-size="%.1f"%s justify="%s" valign="top">%s</credit-words></credit>',
      name,
      across[align],
      height - margin - down * 10,
      size * staff / 4 * 72 / 25.4,
      (letters:find("bold") and ' font-weight="bold"' or "")
        .. (letters:find("italic") and ' font-style="italic"' or ""),
      align,
      xml.escape(text)
    )
  end

  local places: {string: Line} = {}
  for _, line in ipairs((M.block(look, texts, (width - 2 * margin) / 10, measure))) do
    places[line.name] = places[line.name] or line
  end
  for _, field in ipairs(M.fields) do
    local text, line = texts[field.name], places[field.name]
    if text and text ~= "" then
      if field.name == "title" then
        out[#out + 1] = "  <work><work-title>" .. xml.escape(text) .. "</work-title></work>"
      elseif field.creator then
        people[#people + 1] = '<creator type="' .. field.creator .. '">' .. xml.escape(text) .. "</creator>"
      elseif field.name == "copyright" then
        people[#people + 1] = "<rights>" .. xml.escape(text) .. "</rights>"
        credit(field.credit, text, look.copyright_size as number, "center", (height - 1.5 * margin) / 10, "roman")
      end
      if line then
        credit(field.credit, text, line.size, line.align, line.at, line.letters)
      end
    end
  end
  out[#out + 1] = "  <identification>"
    .. table.concat(people)
    .. "<encoding><software>paw</software></encoding></identification>"
  if credits[1] then
    out[#out + 1] = string.format(
      "  <defaults><scaling><millimeters>%g</millimeters><tenths>40</tenths></scaling><page-layout>"
        .. "<page-height>%.0f</page-height><page-width>%.0f</page-width><page-margins type=\"both\">"
        .. "<left-margin>%.0f</left-margin><right-margin>%.0f</right-margin>"
        .. "<top-margin>%.0f</top-margin><bottom-margin>%.0f</bottom-margin></page-margins></page-layout></defaults>",
      staff,
      height,
      width,
      margin,
      margin,
      margin,
      margin
    )
  end
  for _, line in ipairs(credits) do
    out[#out + 1] = line
  end
  return out
end

for _, field in ipairs(M.fields) do
  local command = "score." .. field.name
  paw.command(
    command,
    function(ctx: contracts.CommandContext): paw.commands.Result
      local text = tostring(ctx.args[1] or ""):match("^%s*(.-)%s*$")
      local now = M.own()[field.name]
      if text == "" then
        paw.notify(now and field.name .. ": " .. now or "no " .. field.name .. ": `:" .. command .. " ...` writes one")
        return
      end
      if text == "off" then
        if not now then
          paw.notify("no " .. field.name .. " to take away", "warn")
          return
        end
        text = ""
      end
      M.put({[field.name] = text})
      api.undo_checkpoint()
      local boxes = missing.of(text, style.look().text_face as string)
      paw.notify(
        text == "" and field.name .. " taken away" or field.name .. ": " .. text .. (boxes and "; " .. boxes or ""),
        boxes and "warn" or nil
      )
    end,
    {
      raw = true,
      desc = field.about
        .. " of the score's first page: `"
        .. command
        .. " ...` writes it, `off` takes it away, alone it says it",
    }
  )
end

return M
