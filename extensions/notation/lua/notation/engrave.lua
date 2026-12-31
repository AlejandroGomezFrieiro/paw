-- The page in pixels: a layout's measures engraved with a SMuFL font,
-- snapped to the pixel grid, as `paw.canvas` drawing operations.
--
--   style    the staff space in whole pixels (one of STEPS), the font's
--            engraving defaults turned into whole-pixel thicknesses, and
--            the colours: ink (the terminal's foreground, or the window's
--            text), staff lines part of the way to the paper, accents
--   systems  measures broken into systems across the width, balanced
--            (`notation.breaks`), or all of them in one endless system
--            ("galley"), or systems on pages; what stands outside the staff
--            placed against each staff's skyline (`notation.skyline`), and
--            the staves as far apart as their skylines need; measure widths
--            in whole cell columns and system heights in whole cell rows,
--            so a frontend can cut the page at barlines into images that
--            sit on cells
--   ink      what is written, staff by staff and measure by measure, kept
--            by what it holds: an edit engraves again only the measures it
--            changed, and a cursor move none
--
-- Staff lines, stems, barlines and ledger lines are rectangles on whole
-- pixels; note heads, clefs, accidentals, flags, rests, dots, numbers and
-- dynamics are the font's glyphs; beams, ties and slurs are paths.
local model = require("notation.model")
local smufl = require("notation.smufl")
local skyline = require("notation.skyline")
local breaks = require("notation.breaks")
local spacing = require("notation.spacing")
local lyrics = require("notation.lyrics")
local signs = require("notation.signs")
local sign_page = require("notation.sign_page")
local style = require("notation.style")
local api = paw.api

local floor, ceil, abs, max, min = math.floor, math.ceil, math.abs, math.max, math.min
local log, LOG2 = math.log, math.log(2)
local EPS = 1e-6

local E = {}

--- The staff spaces the page is drawn at, in pixels: zoom steps through these.
E.STEPS = { 6, 7, 8, 9, 10, 12, 14, 16, 18, 20, 24 }

local function round(v) return floor(v + 0.5) end

-- Colours ------------------------------------------------------------------------------------

local function rgb(hex)
  hex = tostring(hex or ""):gsub("^#", "")
  return tonumber(hex:sub(1, 2), 16) or 0, tonumber(hex:sub(3, 4), 16) or 0, tonumber(hex:sub(5, 6), 16) or 0
end

local function lightness(hex)
  local r, g, b = rgb(hex)
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
end

--- `a` taken `t` of the way to `b`.
local function mix(a, b, t)
  local r1, g1, b1 = rgb(a)
  local r2, g2, b2 = rgb(b)
  return string.format("#%02x%02x%02x", round(r1 + (r2 - r1) * t), round(g1 + (g2 - g1) * t), round(b1 + (b2 - b1) * t))
end
E.mix = mix

-- Letters ------------------------------------------------------------------------------------

--- The letters of a text: the face, whether they are bold and italic, and
--- `drop`, how much lower the top of a line is than with the sans face, in
--- ems, so that a text of each face has its baseline at one place.
local known_letters = {}
local function letters(face, name)
  local key = face .. " " .. name
  if known_letters[key] then return known_letters[key] end
  local _, sans = api.canvas_text_width("", "sans")
  local _, ascent = api.canvas_text_width("", face)
  known_letters[key] = {
    face = face,
    bold = name:find("bold") ~= nil,
    italic = name:find("italic") ~= nil,
    drop = sans - ascent,
    key = key,
  }
  return known_letters[key]
end
local SANS, SANS_BOLD = letters("sans", "roman"), letters("sans", "bold")

--- The letters of each kind of text of a look (`tempo_letters`), and the
--- plain ones: `roman`, `italic`, `bold` and `bold_italic`.
local function letters_of(look)
  local out = {}
  for _, name in ipairs({ "roman", "italic", "bold", "bold-italic" }) do
    out[name:gsub("-", "_")] = letters(look.text_face, name)
  end
  for name, value in pairs(look) do
    local kind = tostring(name):match("^(.*)_letters$")
    if kind then out[kind] = out[value:gsub("-", "_")] end
  end
  return out
end

-- Style --------------------------------------------------------------------------------------

--- What the page is drawn with. `o`: `space` (staff space in px), `cell`
--- (`{ w, h }`), `ink`, `paper`, `accent`, `font`, `whole_cells` (measure
--- widths and system heights in whole cells), `printed` (small text keeps
--- its size on paper, and does not get larger to stay legible), `look` (the
--- options of `notation.style`; paw's own without it). Styles with one
--- `ink_key` draw a staff of a bar in one way, so they share its ink.
function E.style(o)
  local look = o.look or style.defaults
  local sp = o.space
  local font = smufl.font(o.font)
  local d = font.defaults
  -- Light ink on a dark page looks heavier than dark on light: thinner.
  local thin = lightness(o.ink) > lightness(o.paper) and 0.9 or 1
  local function px(v) return max(1, round(v * sp * thin)) end
  local st = {
    sp = sp,
    em = 4 * sp,
    font = font,
    cell = o.cell,
    whole = o.whole_cells,
    printed = o.printed,
    line = px(d.staffLineThickness),
    stem = px(d.stemThickness),
    ledger = px(d.legerLineThickness),
    ledger_ext = d.legerLineExtension * sp,
    beam = max(2, round(d.beamThickness * sp * thin)),
    beam_gap = max(1, round(d.beamSpacing * sp)),
    bar = px(d.thinBarlineThickness),
    thick = px(d.thickBarlineThickness),
    bar_gap = round(d.barlineSeparation * sp),
    dot_gap = d.repeatBarlineDotSeparation * sp,
    tie_end = d.tieEndpointThickness * sp,
    tie_mid = d.tieMidpointThickness * sp * thin,
    slur_end = d.slurEndpointThickness * sp,
    slur_mid = d.slurMidpointThickness * sp * thin,
    hairpin = max(1, d.hairpinThickness * sp * thin),
    bracket = px(d.tupletBracketThickness),
    ink = o.ink,
    paper = o.paper,
    accent = o.accent,
    problem = o.problem or o.accent,
    staff = o.printed and o.ink or mix(o.ink, o.paper, 0.55),
    faint = o.printed and o.ink or mix(o.ink, o.paper, 0.45),
    muted = o.printed and o.ink or mix(o.ink, o.paper, 0.3),
    look = look,
    letters = letters_of(look),
  }
  local own = { sp, o.cell.w, o.cell.h, o.ink, o.paper, font.name, tostring(o.whole_cells), tostring(o.printed) }
  local base = table.concat(own, ":")
  st.base_key, st.key, st.ink_key = base, base .. ":" .. look.stamp, base .. ":" .. look.ink
  return st
end

local function glyph(st, name) return st.font.glyphs[name] end
local function gwidth(st, name, scale)
  local g = glyph(st, name)
  return (g.bbox[3] - g.bbox[1]) * st.sp * (scale or 1)
end

-- Ink: drawing kept in coordinates of its own ------------------------------------------------

-- Ink keeps, beside its operations, its shape: a box for each rectangle,
-- glyph and text, and the segments of each path, which is what a skyline
-- (`notation.skyline`) is made of.
local Ink = {}
Ink.__index = Ink
local function ink() return setmetatable({ ops = {}, heads = {}, shape = {}, signs = {}, graces = {} }, Ink) end
E.ink = ink

--- A rectangle; `bare` leaves it out of the shape (a staff line, which the
--- skyline has already).
function Ink:rect(x, y, w, h, colour, bare)
  if w <= 0 or h <= 0 then return end
  self.ops[#self.ops + 1] = { "r", x, y, w, h, colour, "", 1, 0 }
  if not bare then self.shape[#self.shape + 1] = { 1, x, y, x + w, y + h } end
end

--- Keep where a sign of a chord is: the box of what is drawn after the
--- `drawn` first pieces of the shape.
function Ink:keep(ev, sign, drawn)
  local pieces = {}
  for i = drawn + 1, #self.shape do
    pieces[#pieces + 1] = self.shape[i]
  end
  local id = ev.late_of or ev.source and ev.source.id
  if id and sign and #pieces > 0 then
    local mark = ev.rest_marks and ev.rest_marks[sign.name]
    self.signs[#self.signs + 1] = { event = id, mark = mark, name = sign.name, box = { skyline.bounds(pieces) } }
  end
end

function Ink:glyph(st, x, y, name, colour, scale)
  local g = glyph(st, name)
  if not g then return end
  self.ops[#self.ops + 1] = { "g", x, y, st.em * (scale or 1), g.cp, colour, g.font }
  local bb = g.bbox
  if bb then
    local k = st.sp * (scale or 1)
    self.shape[#self.shape + 1] = { 1, x + bb[1] * k, y - bb[4] * k, x + bb[3] * k, y - bb[2] * k }
  end
end

--- The widths of texts in ems, by the key of their letters, and how many.
local widths, widths_kept = {}, 0

--- How wide a line of text is.
local function text_width(text, size, how)
  how = type(how) == "table" and how or how and SANS_BOLD or SANS
  text = tostring(text)
  local kept = widths[how.key]
  local ems = kept and kept[text]
  if not ems then
    ems = (api.canvas_text_width(text, how.face, how.bold, how.italic))
    if widths_kept > 5000 then
      widths, widths_kept, kept = {}, 0, nil
    end
    if not kept then
      kept = {}
      widths[how.key] = kept
    end
    kept[text], widths_kept = ems, widths_kept + 1
  end
  return ems * size
end
E.text_width = text_width

--- What measures a text in the letters of a look (`bold`), for the lines at
--- the head of a page (`notation.texts`).
local measures = setmetatable({}, { __mode = "k" })
function E.words_measure(look)
  if measures[look] then return measures[look] end
  local known = letters_of(look)
  measures[look] = function(text, size, name) return text_width(text, size, known[(name:gsub("-", "_"))]) end
  return measures[look]
end

--- The height of a text from its top to its baseline, of its size.
local BASELINE = select(2, api.canvas_text_width("", "sans"))

--- A size of the look in pixels, at least `least` on a screen.
local function text_size(st, name, least)
  local size = round(st.look[name] * st.sp)
  return st.printed and size or max(least or 0, size)
end

--- The size lyrics are set in.
local function lyric_size(st) return text_size(st, "lyric_size", 10) end

--- Text with its flats and sharps as the music font draws them: `Bb7` and
--- `Clarinet in Bb` have a flat, `blues` has none.
local function name_text(text)
  return (
    text:gsub("%f[%a]([ABD-G])([b#])%f[^%a.]", function(root, sign) return root .. (sign == "b" and "\1" or "\2") end)
  )
end
local function chord_text(text)
  local function signed(before, sign) return before .. (sign == "b" and "\1" or "\2") end
  text = text:gsub("^([A-G])([b#])", signed):gsub("(/[A-G])([b#])", signed)
  return (text:gsub("([b#])(%d)", function(sign, degree) return signed("", sign) .. degree end))
end
local SIGNS = { ["\1"] = "accidentalFlat", ["\2"] = "accidentalSharp" }

--- The drawing operation of a line of text in the letters `how` (of
--- `st.letters`), or in the sans face, bold when `how` is true.
function E.text_op(x, y, text, colour, size, how, align, width)
  how = type(how) == "table" and how or how and SANS_BOLD or SANS
  local op =
    { "t", x, y + round(how.drop * size), text, colour, size, how.bold and 1 or 0, align or "left", width or 400 }
  if how.face ~= "sans" or how.italic then
    op[10], op[11] = how.face, how.italic and 1 or 0
  end
  return op
end

--- Text with its top at `y`, in the letters `how` (`E.text_op`). Its shape
--- is a box from the top of its capitals to the foot of its descenders.
function Ink:text(x, y, text, colour, size, how, align, width)
  text = tostring(text)
  self.ops[#self.ops + 1] = E.text_op(x, y, text, colour, size, how, align, width)
  local w = min(width or 400, text_width(text, size, how))
  local l = align == "center" and x - w / 2 or align == "right" and x - w or x
  self.shape[#self.shape + 1] = { 1, l, y + 0.2 * size, l + w, y + 1.2 * size }
end

--- Text whose flats and sharps are the music font's (`name_text`,
--- `chord_text`), from `x`, or up to `x` with `ends`. Returns its width.
function Ink:signed_text(st, x, y, text, colour, size, how, ends)
  local k = 0.38 * size / st.sp
  local pieces, width = {}, 0
  for plain, sign in (text .. "\0"):gmatch("([^%z\1\2]*)([%z\1\2])") do
    local w = plain ~= "" and text_width(plain, size, how) or 0
    pieces[#pieces + 1] = { plain, sign, width }
    width = width + w
    if SIGNS[sign] then width = width + gwidth(st, SIGNS[sign], k) + 0.08 * size end
  end
  if ends then x = x - width end
  for _, piece in ipairs(pieces) do
    local plain, sign, at = piece[1], piece[2], x + piece[3]
    local w = plain ~= "" and text_width(plain, size, how) or 0
    if plain ~= "" and SIGNS[sign] then
      self:text(round(at + w), y, plain, colour, size, how, "right")
    elseif plain ~= "" then
      self:text(round(at), y, plain, colour, size, how)
    end
    if SIGNS[sign] then
      local up = sign == "\1" and 0.27 or 0.36
      self:glyph(st, round(at + w + 0.04 * size), round(y + (BASELINE - up) * size), SIGNS[sign], colour, k)
    end
  end
  return width
end

--- A path: `{ "M", x, y, "C", ..., "Z" }` kept as numbers until placed.
--- Its shape is its outline, curves as straight segments.
function Ink:path(cmds, stroke, width, fill)
  self.ops[#self.ops + 1] = { "P", cmds, stroke or "", width or 1, fill or "" }
  local shape, w = self.shape, stroke and stroke ~= "" and width or 1
  local x, y, sx, sy = 0, 0, 0, 0
  local i = 1
  while i <= #cmds do
    local c = cmds[i]
    if c == "M" then
      x, y = cmds[i + 1], cmds[i + 2]
      sx, sy = x, y
      i = i + 3
    elseif c == "L" then
      shape[#shape + 1] = { 2, x, y, cmds[i + 1], cmds[i + 2], w }
      x, y = cmds[i + 1], cmds[i + 2]
      i = i + 3
    elseif c == "C" then
      local ax, ay, bx, by, ex, ey = cmds[i + 1], cmds[i + 2], cmds[i + 3], cmds[i + 4], cmds[i + 5], cmds[i + 6]
      local px, py = x, y
      -- A segment every 16 px or so, at least six.
      local steps = max(6, ceil(abs(ex - x) / 16))
      for k = 1, steps do
        local t = k / steps
        local u = 1 - t
        local qx = u * u * u * x + 3 * u * u * t * ax + 3 * u * t * t * bx + t * t * t * ex
        local qy = u * u * u * y + 3 * u * u * t * ay + 3 * u * t * t * by + t * t * t * ey
        shape[#shape + 1] = { 2, px, py, qx, qy, w }
        px, py = qx, qy
      end
      x, y = ex, ey
      i = i + 7
    elseif c == "Z" then
      shape[#shape + 1] = { 2, x, y, sx, sy, w }
      x, y = sx, sy
      i = i + 1
    else
      i = i + 1
    end
  end
end

--- Ink's operations, heads and shape added to another's, moved down by `dy`.
local function offset(src, dst, dy)
  local ops = dst.ops
  for _, op in ipairs(src.ops) do
    if op[1] == "P" then
      local cmds, moved, axis = op[2], {}, 0
      for i, v in ipairs(cmds) do
        if type(v) == "string" then
          moved[i] = v
          axis = 0
        else
          moved[i] = axis == 1 and v + dy or v
          axis = 1 - axis
        end
      end
      ops[#ops + 1] = { "P", moved, op[3], op[4], op[5] }
    else
      local o = { op[1], op[2], op[3] + dy }
      for i = 4, #op do
        o[i] = op[i]
      end
      ops[#ops + 1] = o
    end
  end
  for _, h in ipairs(src.heads) do
    local moved = {}
    for k, v in pairs(h) do
      moved[k] = v
    end
    moved.y = h.y + dy
    dst.heads[#dst.heads + 1] = moved
  end
  if dst.shape then
    for _, s in ipairs(src.shape) do
      dst.shape[#dst.shape + 1] = { s[1], s[2], s[3] + dy, s[4], s[5] + dy, s[6] }
    end
  end
end
E.offset = offset

local function fmt(v) return string.format("%.1f", v) end

--- Put ink into a drawing at `dx, dy`.
local function place(src, out, dx, dy)
  for _, op in ipairs(src) do
    local kind = op[1]
    if kind == "P" then
      local cmds, parts, axis = op[2], {}, 0
      for i, v in ipairs(cmds) do
        if type(v) == "string" then
          parts[i] = v
          axis = 0
        else
          parts[i] = fmt(v + (axis == 0 and dx or dy))
          axis = 1 - axis
        end
      end
      out[#out + 1] = { "p", table.concat(parts, " "), op[3], op[4], op[5] }
    else
      local o = { kind, op[2] + dx, op[3] + dy }
      for i = 4, #op do
        o[i] = op[i]
      end
      out[#out + 1] = o
    end
  end
end
E.place = place

-- Shapes ------------------------------------------------------------------------------------

--- A tie or slur from `x0, y0` to `x1, y1` bowing `bow` px towards `dir`
--- (1 down, -1 up), thicker in the middle. `inset` is how far in from the
--- ends the curve's control points are, as a part of its length: small for
--- a flat curve, a quarter for a round one.
local function arc(dst, x0, y0, x1, y1, bow, dir, thick_end, thick_mid, colour, inset)
  local dx, dy = x1 - x0, y1 - y0
  inset = inset or 0.25
  -- A cubic's middle is three quarters of the way to its control points.
  local outer, inner = (bow + thick_mid / 2) / 0.75, (bow - thick_mid / 2) / 0.75
  local e = thick_end / 2
  local ax, ay = x0 + dx * inset, y0 + dy * inset
  local bx, by = x0 + dx * (1 - inset), y0 + dy * (1 - inset)
  dst:path({
    "M",
    x0,
    y0 + dir * e,
    "C",
    ax,
    ay + dir * outer,
    bx,
    by + dir * outer,
    x1,
    y1 + dir * e,
    "L",
    x1,
    y1 - dir * e,
    "C",
    bx,
    by + dir * inner,
    ax,
    ay + dir * inner,
    x0,
    y0 - dir * e,
    "Z",
  }, "", 1, colour)
end
E.arc = arc

--- The most a tie rises, in staff spaces.
E.TIE_HEIGHT = 0.6

--- A tie from `x0` to `x1` at `y`, towards `dir` (1 down): flat, close to
--- the heads, rising a little more the longer it is (Gould).
local function tie(dst, st, x0, x1, y, dir, colour)
  local s = st.sp
  local bow = min(E.TIE_HEIGHT, 0.3 + 0.02 * (x1 - x0) / s) * s
  arc(dst, x0, y, x1, y, bow, dir, st.tie_end, st.tie_mid, colour, 0.12)
end

--- Where the tie of a chord's `i`th note (from the lowest) goes: `dir` (1
--- below the heads, -1 above) and whether it lies outside the chord, over
--- or under the heads, or between them. A single note's tie and a chord's
--- outer ones are outside, on the side away from the stem (a stemless note
--- by where it sits on the staff); a chord's upper notes tie up, its lower
--- ones down.
local function tie_side(ev, i)
  local notes = ev.notes
  local away = ev.stem and (ev.stem > 0 and 1 or -1) or (notes[#notes].pos >= 4 and -1 or 1)
  local count = #notes
  if count == 1 then return away, true end
  if i == count then return -1, true end
  if i == 1 then return 1, true end
  if 2 * i - 1 == count then return away, false end
  return 2 * i > count and -1 or 1, false
end

--- A tie's ends for a head whose left edge is at `hx` (`hw` wide) and the
--- next head's left edge at `nx`, and its height: outside a chord over the
--- heads, inside it between them.
local function tie_ends(st, hw, hx, nx, y, dir, outside, dotted)
  local s = st.sp
  if outside then return dotted and hx + hw + 0.85 * s or hx + 0.7 * hw, nx and nx + 0.3 * hw, y + dir * 0.7 * s end
  return hx + hw + 0.15 * s + (dotted and 0.5 * s or 0), nx and nx - 0.15 * s, y + dir * 0.25 * s
end

-- Heads, accidentals and what else stands beside a head --------------------------------

--- Accidentals of a chord in columns: the highest nearest the notes, each
--- next one in the first column where it clears those above it by six
--- staff positions. Returns the column of each note (0 nearest).
local function accidental_columns(notes)
  local cols, placed = {}, {}
  for i = #notes, 1, -1 do
    local n = notes[i]
    if n.acc then
      local c = 0
      while true do
        local clash = false
        for _, q in ipairs(placed) do
          if q.col == c and abs(q.pos - n.pos) < 6 then clash = true end
        end
        if not clash then break end
        c = c + 1
      end
      cols[i] = c
      placed[#placed + 1] = { col = c, pos = n.pos }
    end
  end
  return cols
end

local ACC_GLYPH = {
  [1] = "accidentalSharp",
  [-1] = "accidentalFlat",
  [0] = "accidentalNatural",
  [2] = "accidentalDoubleSharp",
  [-2] = "accidentalDoubleFlat",
}
local HEAD_GLYPH = function(base)
  if not base or base < 2 then return "noteheadBlack" end
  if base < 4 then return "noteheadHalf" end
  if base < 8 then return "noteheadWhole" end
  return "noteheadDoubleWhole"
end
local REST_GLYPH = {
  [4] = "restWhole",
  [2] = "restHalf",
  [1] = "restQuarter",
  [0.5] = "rest8th",
  [0.25] = "rest16th",
  [0.125] = "rest32nd",
}
local FLAG_GLYPH = { "flag8th", "flag16th", "flag32nd", "flag64th" }
E.ACC_GLYPH, E.HEAD_GLYPH = ACC_GLYPH, HEAD_GLYPH
--- The glyph of a dynamic mark, or nil when it is drawn as text.
local function dynamic_glyph(mk)
  local sign = mk.sign or signs.of_mark(mk)
  return sign and sign.page.glyph
end

--- How far a dynamic goes left and right of the middle of its head, in px, with the
--- word after it: its letters are centred there, by their optical middle where the
--- font gives one.
local function dynamic_reach(st, mk)
  local name = dynamic_glyph(mk)
  local left, right
  if name then
    local found = glyph(st, name)
    local bb, optical = found.bbox, found.anchors and found.anchors.opticalCenter
    local middle = optical and optical[1] or (bb[1] + bb[3]) / 2
    left, right = (middle - bb[1]) * st.sp, (bb[3] - middle) * st.sp
  else
    left = text_width(tostring(mk.value), text_size(st, "dynamic_size"), true) / 2
    right = left
  end
  if mk.subito then right = right + 0.4 * st.sp + text_width("subito", text_size(st, "subito_size"), false) end
  return left, right
end
local CLEF_GLYPH = {
  treble = { "gClef", 2 },
  treble8 = { "gClef8vb", 2 },
  bass = { "fClef", 6 },
  bass8 = { "fClef8vb", 6 },
  alto = { "cClef", 4 },
  tenor = { "cClef", 6 },
}
E.CLEF_GLYPH = CLEF_GLYPH

--- Between a head and its accidental, and between columns of accidentals,
--- in staff spaces.
local ACC_GAP, ACC_COLUMN_GAP = 0.2, 0.15

--- An accidental's width, its parentheses included.
local function acc_width(st, n)
  local w = gwidth(st, ACC_GLYPH[n.acc])
  if n.courtesy then w = w + gwidth(st, "accidentalParensLeft") + gwidth(st, "accidentalParensRight") end
  return w
end

--- A chord's accidentals placed left of its heads: for each note with one,
--- how far left of the heads' left edge its sign (parentheses included)
--- begins, each right-aligned in a column as wide as the column's widest;
--- and the room they all take, from the heads' edge (0 with none).
local function accidentals(st, notes)
  local cols = accidental_columns(notes)
  local widths = {}
  for i, n in ipairs(notes) do
    if n.acc then widths[cols[i] + 1] = max(widths[cols[i] + 1] or 0, acc_width(st, n)) end
  end
  if #widths == 0 then return {}, 0 end
  local edge, from = ACC_GAP * st.sp, {}
  for c, w in ipairs(widths) do
    from[c] = edge
    edge = edge + w + ACC_COLUMN_GAP * st.sp
  end
  local at = {}
  for i, n in ipairs(notes) do
    if n.acc then at[i] = from[cols[i] + 1] + acc_width(st, n) end
  end
  return at, edge - ACC_COLUMN_GAP * st.sp
end

--- Which of a chord's heads go on the other side of the stem, and whether
--- any does: the upper head of a second is always the right one, so they
--- are counted from the foot of a stem up and from the top of a stem down.
local function seconds(ev)
  local shifted, any = {}, false
  local notes, down = ev.notes, (ev.stem or 1) < 0
  local from, to, step = 1, #notes, 1
  if down then
    from, to, step = #notes, 1, -1
  end
  for i = from, to, step do
    local before = notes[i - step]
    shifted[i] = before and abs(notes[i].step - before.step) == 1 and not shifted[i - step] or false
    any = any or shifted[i]
  end
  return shifted, any
end

--- The staff position of the dot of each note of a chord, from the top
--- down: in the space of its head, or over the line of its head, or in the
--- next space under it that no other dot has. `taken` holds the positions
--- that are taken, and gets these.
local function dot_places(notes, taken)
  local places = {}
  for i = #notes, 1, -1 do
    local pos = notes[i].pos
    local at = pos % 2 == 0 and pos + 1 or pos
    while taken[at] do
      at = at - 2
    end
    taken[at], places[notes[i]] = true, at
  end
  return places
end

--- How far a syllable reaches left and right of the middle of its note: it
--- is centred under it, but one that holds over more notes starts at the
--- note's left edge.
local function syllable_reach(st, syllable)
  local w = text_width(syllable.text, lyric_size(st), st.letters.lyric)
  if not syllable.melisma then return w / 2, w / 2 end
  local half = min(gwidth(st, "noteheadBlack"), w) / 2
  return half, w - half
end

--- How wide the dots of an event are, from its heads.
local function dots_width(st, ev)
  if ev.dots == 0 then return 0 end
  return (st.look.dot_distance + 0.5 * (ev.dots - 1)) * st.sp + gwidth(st, "augmentationDot")
end

--- What a chord draws around the time of its place, as boxes: `x0` and
--- `x1` in px from the middle of its heads, `low` and `high` in staff
--- positions, a little inside the ink, so that what only touches is
--- clear. Heads have their `note`; the stem goes on without an end. With
--- `dotted`, the dots after the heads too.
local function chord_boxes(st, ev, dotted)
  local hw, dir = gwidth(st, HEAD_GLYPH(ev.base)), ev.stem or 1
  local shifted, any = seconds(ev)
  local side, half = hw - st.stem, hw / 2
  local boxes = { left = -half, right = half }
  for i, n in ipairs(ev.notes) do
    local x = shifted[i] and side * dir or 0
    boxes[i] = { note = n, x0 = x - half, x1 = x + half, low = n.pos - 0.9, high = n.pos + 0.9 }
  end
  if any then boxes[dir > 0 and "right" or "left"] = dir * (half + side) end
  if ev.stem and dir > 0 then
    boxes[#boxes + 1] = { x0 = half - st.stem, x1 = half, low = ev.notes[1].pos + 1, high = math.huge }
  elseif ev.stem then
    boxes[#boxes + 1] = { x0 = -half, x1 = st.stem - half, low = -math.huge, high = ev.notes[#ev.notes].pos - 1 }
  end
  if dotted and ev.dots > 0 then
    local x0 = boxes.right + st.look.dot_distance * st.sp
    for _, at in pairs(dot_places(ev.notes, {})) do
      boxes[#boxes + 1] =
        { x0 = x0, x1 = boxes.right + dots_width(st, ev) + 0.2 * st.sp, low = at - 0.4, high = at + 0.4 }
    end
  end
  return boxes
end

--- Whether two notes of two voices that start together can be one head:
--- the same pitch, the same kind of head and the same dots.
local function one_head(a, b, upper, lower)
  return a.pos == b.pos
    and a.alter == b.alter
    and HEAD_GLYPH(upper.base) == HEAD_GLYPH(lower.base)
    and upper.dots == lower.dots
end

--- How far right the heads of an event go to be clear of the events of
--- the voices before it at the same place (`{ ev, boxes, shift }`).
local function clear_shift(st, ev, boxes, before)
  local gap, shift, moved = st.look.voice_distance * st.sp, 0, true
  while moved do
    moved = false
    for _, other in ipairs(before) do
      for _, a in ipairs(other.boxes) do
        for _, b in ipairs(boxes) do
          local shared = shift == other.shift and a.note and b.note and one_head(a.note, b.note, other.ev, ev)
          local x0, x1 = a.x0 + other.shift, a.x1 + other.shift
          if
            not shared
            and a.low < b.high
            and b.low < a.high
            and b.x0 + shift < x1 + gap - EPS
            and x0 < b.x1 + shift + gap - EPS
          then
            shift, moved = round(x1 + gap - b.x0 + 0.5), true
          end
        end
      end
    end
  end
  return shift
end

--- Whether the dots of all the events of a place can stand in one column
--- after all the heads: each voice has as many, and no two voices have a
--- head on one line or in one space that is not the same head.
local function dots_together(slot)
  for i, ev in ipairs(slot) do
    if ev.dots ~= slot[1].dots then return false end
    for k = 1, i - 1 do
      for _, a in ipairs(slot[k].notes) do
        for _, b in ipairs(ev.notes) do
          if a.pos == b.pos and not one_head(a, b, slot[k], ev) then return false end
        end
      end
    end
  end
  return true
end

--- The columns of the events of several voices that start together:
--- `voice_columns` tells what each gets.
local function place_columns(st, slot, out)
  table.sort(slot, function(a, b) return a.voice < b.voice end)
  local together = dots_together(slot)
  local placed, notes, left, right = {}, {}, 0, 0
  for i, ev in ipairs(slot) do
    local boxes = chord_boxes(st, ev, not together)
    local shift = clear_shift(st, ev, boxes, placed)
    local half = gwidth(st, HEAD_GLYPH(ev.base)) / 2
    placed[i] = { ev = ev, boxes = boxes, shift = shift }
    left, right = min(left, shift + boxes.left + half), max(right, shift + boxes.right)
    out[ev] = { shift = shift, acc = {}, dots = 0, dot = {} }
  end
  local taken, order = {}, {}
  for i, at in ipairs(placed) do
    local col, own = out[at.ev], {}
    for _, n in ipairs(at.ev.notes) do
      local same, twin
      for k = 1, i - 1 do
        for _, other in ipairs(placed[k].ev.notes) do
          same = same or placed[k].shift == at.shift and one_head(other, n, placed[k].ev, at.ev)
          twin = twin or other.pos == n.pos and other.acc == n.acc and n.acc
        end
      end
      if not same then own[#own + 1] = n end
      if twin then
        col.acc[n] = false
      else
        notes[#notes + 1] = n
        order[n] = #notes
      end
    end
    col.dot = dot_places(own, together and taken or {})
    if together then col.dots = right - at.shift - at.boxes.right end
  end
  table.sort(notes, function(a, b)
    if a.pos ~= b.pos then return a.pos < b.pos end
    return order[a] < order[b]
  end)
  local acc_at, acc_room = accidentals(st, notes)
  for i, n in ipairs(notes) do
    for _, ev in ipairs(slot) do
      if out[ev].acc[n] == nil then out[ev].acc[n] = acc_at[i] end
    end
  end
  for _, ev in ipairs(slot) do
    out[ev].left, out[ev].acc_room = -left, acc_room
  end
end

--- The columns of a place in a bar where more than one voice starts notes
--- on a staff: by event, how far right its heads go (`shift`), how far
--- right of them its dots begin (`dots`) and the staff position of each
--- (`dot`, by note, nil for a head that an upper voice has already), how
--- far the heads of all the voices go left of the place (`left`), and the
--- accidentals of all of them together (`acc`, by note, as `accidentals`
--- gives them, false for one that an upper voice has already;
--- `acc_room`). Nil for a bar with one voice.
local function voice_columns(st, m)
  local out
  for _, evs in ipairs(m.staves) do
    local slots, order = {}, {}
    local several = false
    for _, ev in ipairs(evs) do
      if ev.voice ~= evs[1].voice then several = true end
    end
    for _, ev in ipairs(several and evs or {}) do
      if ev.notes then
        local key = floor(ev.start * 4096 + 0.5)
        if not slots[key] then
          slots[key] = {}
          order[#order + 1] = slots[key]
        end
        table.insert(slots[key], ev)
      end
    end
    for _, slot in ipairs(order) do
      if #slot > 1 then
        out = out or {}
        place_columns(st, slot, out)
      end
    end
  end
  return out
end

--- How far right of its time a spaced measure puts an event's heads.
local function shift_of(p, ev) return p.columns and p.columns[ev] and p.columns[ev].shift or 0 end

--- The room that the strokes of a tremolo take on the stem, in staff spaces.
local HEAD_HALF, TREMOLO_GAP, TREMOLO_FLAG = 0.53, 0.25, 2.5
local function tremolo_room(st, strokes)
  local box = glyph(st, strokes).bbox
  return HEAD_HALF + 2 * TREMOLO_GAP + box[4] - box[2]
end

--- How far an event's writing reaches left and right of its time (the
--- middle of its heads), in px: accidentals, grace notes and the arpeggio
--- on the left; heads on the other side of the stem, dots and a flag on
--- the right. As `measure_ink` draws them. `col` is the event's column
--- (`voice_columns`), `sung` its lyrics by verse (`notation.lyrics`): how
--- far those reach comes after, if it has any.
local function room(st, ev, col, sung)
  local s = st.sp
  if ev.kind == "rest" then
    local _, after = sign_page.room(st, ev)
    if ev.whole then return 0, after end
    local rw = gwidth(st, REST_GLYPH[ev.base] or "rest16th")
    return rw / 2, rw / 2 + after + (ev.dots > 0 and 0.3 * s + gwidth(st, "augmentationDot") or 0)
  end
  local hw = gwidth(st, sign_page.head(ev) or HEAD_GLYPH(ev.base))
  local dir = ev.stem or 1
  -- Most chords have no second and no accidental: nothing to place for those.
  local any, altered = false, false
  for i, n in ipairs(ev.notes) do
    if n.acc then altered = true end
    if i > 1 and n.step - ev.notes[i - 1].step == 1 then any = true end
  end
  local side = any and hw - st.stem or 0
  local acc = 0
  if col then
    acc = col.acc_room
  elseif altered then
    acc = select(2, accidentals(st, ev.notes))
  end
  local left = hw / 2 + (col and col.left or dir < 0 and side or 0) + acc
  local right = hw / 2 + (dir > 0 and side or 0) + (col and col.shift + (ev.dots > 0 and col.dots or 0) or 0)
  if ev.arpeggio or ev.grace then left = left + 0.4 * s end
  local before, after = sign_page.room(st, ev)
  left, right = left + before, right + after
  for _, gn in ipairs(ev.grace or {}) do
    if not gn.stacked then left = left + gwidth(st, "noteheadBlack", st.look.grace_size) + 0.5 * s end
    if gn.acc then left = left + gwidth(st, ACC_GLYPH[gn.acc], st.look.grace_size) + 0.15 * s end
  end
  right = right + dots_width(st, ev)
  if ev.stem and dir > 0 and not ev.beam and (ev.flags or 0) > 0 then
    right = max(right, hw / 2 - st.stem + gwidth(st, FLAG_GLYPH[min(4, ev.flags)] .. "Up"))
  end
  if not sung then return left, right end
  local sung_left, sung_right = 0, 0
  for _, syllable in pairs(sung) do
    local l, r = syllable_reach(st, syllable)
    sung_left = max(sung_left, l + st.look.lyric_distance / 2 * s)
    sung_right = max(sung_right, r + (st.look.lyric_distance / 2 + (syllable.hyphen and st.look.hyphen_width or 0)) * s)
  end
  return left, right, sung_left, sung_right
end
E.room = room

-- Spacing ------------------------------------------------------------------------------------

--- How wide the sign of a repeat is, from its thick line to its dots.
local function repeat_width(st) return st.thick + st.bar_gap + st.bar + st.dot_gap + gwidth(st, "repeatDot") end

--- How close the springs between notes go before a line has one bar less.
local SQUEEZE = 0.85

--- From a barline to a dynamic, in staff spaces.
local BARLINE_GAP = 0.3

--- The signs of a measure that share a line, for each line of each staff:
--- they never move apart up or down, so the notes under them do. The line
--- is of a kind of mark that says how far `apart` two of them stand. A wide
--- one at the start of the bar, whose first column is `lead` from the
--- barline, goes to the right of the middle of its head.
local function signs_in_line(st, m, lead)
  local rows
  for _, mk in ipairs(m.marks or {}) do
    local spec = skyline.kinds[mk.kind]
    if spec and spec.apart then
      rows = rows or {}
      local key = spec.row .. ":" .. (mk.staff or 1)
      if not rows[key] then
        rows[key] = {}
        rows[#rows + 1] = rows[key]
      end
      local out, apart = ink(), spec.apart(st.look) * st.sp / 2
      spec.ink(out, st, setmetatable({ x = 0 }, { __index = mk }))
      local left, _, right = skyline.bounds(out.shape)
      if left then
        local over = mk.at < m.start + EPS and max(0, apart + BARLINE_GAP * st.sp - left - lead) or 0
        table.insert(rows[key], { start = mk.at, left = apart - left - over, right = right + apart + over })
      end
    end
  end
  return rows
end

--- The lines of a measure (an octave line, a trill) that end in it, each
--- with the room for its sign and its end.
local function lines_in(st, m)
  local out = {}
  local stop = m.start + m.length
  for _, mk in ipairs(m.marks or {}) do
    if mk.kind == "line" and mk.to > mk.at + EPS and mk.to <= stop + EPS then
      out[#out + 1] = { start = mk.at, stop = mk.to, length = sign_page.least(st, mk.shown) }
    end
  end
  return out
end

--- Put the columns of a spaced measure where a force on its springs has
--- them (`notation.spacing`). When its signs alone are wider than `width`,
--- they move together. `places` names where the columns are, for what
--- keeps the ink of the measure.
local function place_slots(p, force, width)
  local xs = {}
  local wide = spacing.place(p.springs, force, xs)
  local share = width and wide > width + 0.5 and width / wide or 1
  local slots, places = {}, {}
  for i, t in ipairs(p.springs.times) do
    slots[i] = { t = t, x = xs[i] * share }
    places[i] = floor(slots[i].x + 0.5)
  end
  p.slots, p.width, p.places = slots, width or wide, table.concat(places, ",")
end

--- A measure's spacing without touching the layout's measure: a proxy
--- carries `slots` and `width` (in px), with its springs at rest, and
--- `least`, its width with the springs as short as a line may have them.
--- `before` is the measure before on the same system, for the signs that
--- change between them. The proxy's `signs` is where those signs end,
--- `columns` where the heads of its voices go.
local function spaced(m, st, spread, before, shown)
  local p = setmetatable({}, { __index = m })
  local s, look = st.sp, st.look
  local columns = voice_columns(st, m)
  local signs = E.change_signs(st, m, before).width
  local start = signs
    + (m.repeat_start and repeat_width(st) + (look.repeat_distance - look.bar_start) * s + 0.65 * s or 0)
  local lead = look.bar_start * s + start
  local stop = m.repeat_end and repeat_width(st) or m.barline and 0.7 * s or 0
  local quarter, ratio = s * spread * look.note_spacing, look.note_spacing_ratio
  p.columns, p.signs = columns, signs
  p.springs = spacing.measure(m, {
    lead = lead,
    from = start,
    stop = stop,
    lines = signs_in_line(st, m, lead),
    spans = lines_in(st, m),
    gap = look.note_clearance * s,
    tail = look.bar_end * s + stop,
    -- A multi-measure rest is as wide as a bar of a few notes, whatever it counts.
    least = m.multirest and 6 * s or 0,
    unit = function(beats) return quarter * ratio ^ (log(beats) / LOG2) end,
    reach = function(ev) return room(st, ev, columns and columns[ev], shown[ev]) end,
  })
  place_slots(p, 1)
  p.natural, p.least = p.width, (spacing.place(p.springs, SQUEEZE))
  return p
end

--- Draw the springs of a spaced measure out, or in, until it is `width` px wide.
local function stretch(p, width, force) place_slots(p, spacing.fit({ p.springs }, width, force), width) end

-- Systems ------------------------------------------------------------------------------------

local SHARP_POS = { 8, 5, 9, 6, 3, 7, 4 }
local FLAT_POS = { 4, 7, 3, 6, 2, 5, 1 }
E.SHARP_POS, E.FLAT_POS = SHARP_POS, FLAT_POS

local function meter_changes(layout, i)
  local before = layout.measures[i - 1]
  return i == 1 or (before and before.meter ~= layout.measures[i].meter)
end
E.meter_changes = meter_changes

local function time_width(st, meter)
  local w = 0
  for _, digits in ipairs({ tostring(meter.num), tostring(meter.den) }) do
    local dw = 0
    for ch in digits:gmatch("%d") do
      dw = dw + gwidth(st, "timeSig" .. ch)
    end
    w = max(w, dw)
  end
  return w
end

--- What starts a system at measure `i` (clef, key signature, and the time
--- signature where it is written): where its measures begin, and where
--- the signs end.
local function prefix(st, layout, i, left)
  local s = st.sp
  local x = left + 0.6 * s + gwidth(st, "gClef") + 0.8 * s
  local signs = x - 0.8 * s
  local fifths = layout.measures[i].fifths or layout.fifths
  if fifths ~= 0 then
    x = x
      + abs(fifths) * (gwidth(st, fifths > 0 and "accidentalSharp" or "accidentalFlat") + st.look.key_sign_distance * s)
      + 0.6 * s
    signs = x - 0.6 * s
  end
  if meter_changes(layout, i) then
    local tw = time_width(st, layout.measures[i].meter)
    signs = x + tw
    x = x + tw + 0.8 * s
  end
  return x, signs
end

--- The y of a staff position in a staff's own frame, whose y 0 is the top
--- of its top line.
local function staff_y(st, pos) return (8 - pos) * st.sp / 2 + st.line / 2 end

--- The y of a staff position (0 the bottom line, 8 the top) on a staff,
--- at the middle of its line.
function E.y_of(st, sys, staff, pos) return sys.staff_top[staff] + staff_y(st, pos) end

-- A staff's ink in a measure -----------------------------------------------------------------

--- What a staff's ink in a measure depends on, as text: two that say the
--- same draw the same.
local function staff_signature(m, p, k)
  local parts = {
    k,
    p.places,
    floor((p.signs or 0) + 0.5),
    tostring(m.repeat_start),
    tostring(m.repeat_end),
    m.start,
    tostring(m.ghost),
    tostring(m.staves[k] and m.staves[k].rests),
  }
  for _, ev in ipairs(m.staves[k] or {}) do
    parts[#parts + 1] = table.concat({
      ev.kind,
      ev.start,
      ev.length,
      tostring(ev.base),
      ev.dots,
      tostring(ev.stem),
      tostring(ev.flags),
      tostring(ev.beam and true),
      tostring(ev.whole),
      tostring(ev.shift),
      ev.voice,
      tostring(ev.arpeggio),
      sign_page.signature(ev),
      tostring(ev.tuplet and ev.tuplet.n),
      tostring(ev.tuplet and ev.tuplet.s),
      tostring(ev.cue),
      tostring(ev.multirest),
    }, ",")
    for _, n in ipairs(ev.notes or {}) do
      parts[#parts + 1] = table.concat({
        n.pos,
        n.id or n.index,
        tostring(n.acc),
        tostring(n.courtesy),
        tostring(n.tie),
        tostring(n.tied),
        tostring(ev.next and ev.next.measure == ev.measure and ev.next.start),
      }, ".")
    end
    for _, n in ipairs(ev.grace or {}) do
      parts[#parts + 1] = "g" .. n.pos .. tostring(n.acc) .. tostring(n.stacked)
    end
  end
  return table.concat(parts, ";")
end

--- Where a beam group's beams run: `y0` at `x0`, slope per px, direction.
--- The slope is at most a staff space over the group and comes in quarter
--- spaces; inside the staff the beam's middle sits on a line, or a
--- quarter space above or below one, never in the middle of a space.
local function beam_line(st, evs, stem_x, Y, dir)
  local s = st.sp
  local first, last = evs[1], evs[#evs]
  local function far(ev) return dir > 0 and ev.notes[#ev.notes].pos or ev.notes[1].pos end
  local x0, x1 = stem_x(first), stem_x(last)
  local span = max(1, x1 - x0)
  local rise = (Y(far(last)) - Y(far(first)))
  rise = max(-s, min(s, rise / 2))
  rise = round(rise / (s / 4)) * (s / 4)
  -- A group whose inner notes reach further than its ends lies flat.
  for k = 2, #evs - 1 do
    local p = far(evs[k])
    if (dir > 0 and p > max(far(first), far(last))) or (dir < 0 and p < min(far(first), far(last))) then rise = 0 end
  end
  local slope = rise / span
  -- Every stem at least three spaces (shorter with more beams), and the
  -- beam reaching the middle line.
  local levels = 1
  for _, ev in ipairs(evs) do
    levels = max(levels, ev.flags or 1)
  end
  local need = (3.0 + max(0, levels - 2) * 0.5) * s
  for _, ev in ipairs(evs) do
    local strokes = sign_page.on_stem(ev)
    if strokes then need = max(need, tremolo_room(st, strokes) * s + levels * st.beam + (levels - 1) * st.beam_gap) end
  end
  local y0 = dir > 0 and math.huge or -math.huge
  for _, ev in ipairs(evs) do
    local at = Y(far(ev)) - dir * need - slope * (stem_x(ev) - x0)
    if dir > 0 then
      y0 = min(y0, at)
    else
      y0 = max(y0, at)
    end
  end
  local mid = Y(4)
  for _, ev in ipairs(evs) do
    local yb = y0 + slope * (stem_x(ev) - x0)
    if dir > 0 and yb > mid then y0 = y0 - (yb - mid) end
    if dir < 0 and yb < mid then y0 = y0 + (mid - yb) end
  end
  -- The primary beam's middle on the quarter-space grid, avoiding mid-space.
  local centre = y0 + dir * st.beam / 2
  local top = Y(8) - st.line / 2
  local rel = (centre - top) / (s / 4)
  local q = round(rel)
  if q >= -1 and q <= 17 and q % 4 == 2 then q = q + (dir > 0 and -1 or 1) end
  local snapped = top + q * s / 4
  -- On a whole pixel, so that a flat beam's edges are sharp.
  y0 = round(y0 + (snapped - centre))
  return {
    x0 = x0,
    x1 = x1,
    y0 = y0,
    slope = slope,
    dir = dir,
    levels = levels,
    at = function(x) return y0 + slope * (x - x0) end,
  }
end

--- The articulations of a staff's measure, in the spaces of the staff and
--- clear of all that is drawn there: on the side away from the stem, or,
--- where two voices share the bar, each voice's on its own side.
local function articulations(st, out, p, evs, colour)
  local s, sky, several = st.sp, nil, false
  for _, ev in ipairs(evs) do
    if ev.voice ~= evs[1].voice then several = true end
  end
  for _, ev in ipairs(evs) do
    local near = ev.notes and sign_page.near(ev)
    if near then
      if not sky then
        sky = skyline.new(p.width + 1)
        sky:shape(out.shape)
      end
      local low, high = ev.notes[1].pos, ev.notes[#ev.notes].pos
      local above = low + high >= 8
      if several then
        above = ev.voice % 2 == 1
      elseif ev.stem then
        above = ev.stem < 0
      end
      local d = above and 1 or -1
      local middle = round(model.x_of(p, ev.start)) + shift_of(p, ev)
      local pos = above and high + 2 or low - 2
      for _, one in ipairs(near) do
        if one.outside then pos = above and max(pos, 9) or min(pos, -1) end
        local name = one.glyph .. (above and "Above" or "Below")
        local half = gwidth(st, name) / 2
        local stem_side = (ev.stem or 0) == d
        local reach = stem_side and gwidth(st, "noteheadBlack") / 2 + st.stem or 0
        local top, bottom =
          sky:over(middle - max(half, d < 0 and reach or 0), middle + max(half, d > 0 and reach or 0), true)
        local edge = above and top - 0.2 * s or bottom + 0.2 * s
        while (staff_y(st, pos) - edge) * d > 0 or (pos % 2 == 0 and pos >= 0 and pos <= 8) do
          pos = pos + d
        end
        local drawn = #out.shape
        out:glyph(st, round(middle - half), round(staff_y(st, pos + d * one.away)), name, colour)
        sky:shape({ out.shape[drawn + 1] })
        out:keep(ev, one.sign, drawn)
      end
    end
  end
end

--- Engrave a staff's music in a measure, in coordinates from the
--- measure's left edge and the staff's own frame: its stretch of the staff
--- lines, heads, stems, beams, accidentals, dots, ledger lines,
--- articulations, ties within the measure, tuplets and repeat signs. What
--- crosses barlines or stands outside the staff is the system's.
local function staff_ink(st, m, p, staff)
  local s, out = st.sp, ink()
  -- What a popover would write is drawn in the accent until Enter.
  local colour = m.ghost and st.accent or st.ink
  local function xt(beat) return model.x_of(p, beat) end
  local w = p.width
  local function Y(pos) return staff_y(st, pos) end
  for pos = 0, 8, 2 do
    out:rect(0, round(Y(pos) - st.line / 2), round(w), st.line, st.staff, true)
  end
  local head_w = gwidth(st, "noteheadBlack")
  local stem_up_x = round(glyph(st, "noteheadBlack").anchors.stemUpSE[1] * s)
  local evs = m.staves[staff] or {}
  -- Heads are placed with their left edge on a whole pixel, centred on
  -- the event's time; stems hang from the font's anchors.
  local function head_x(ev) return round(xt(ev.start) - head_w / 2) + shift_of(p, ev) end
  local function stem_x(ev, dir)
    local hx = head_x(ev)
    if dir > 0 then return hx + stem_up_x - st.stem end
    return hx
  end
  local beams = {}
  for _, ev in ipairs(evs) do
    if ev.beam then
      local b = beams[ev.beam] or { dir = ev.stem, events = {} }
      b.events[#b.events + 1] = ev
      beams[ev.beam] = b
    end
  end
  for _, b in pairs(beams) do
    b.line = beam_line(st, b.events, function(ev) return stem_x(ev, b.dir) + st.stem / 2 end, Y, b.dir)
  end
  --- The upper edge of the highest beam that goes through a box, or nil.
  local function beam_through(x0, y0, x1, y1)
    local top
    for _, b in pairs(beams) do
      local line = b.line
      if x1 > line.x0 and x0 < line.x1 then
        local outer, inner = min(line.at(x0), line.at(x1)), max(line.at(x0), line.at(x1))
        local thick = line.levels * st.beam + (line.levels - 1) * st.beam_gap
        if b.dir > 0 then
          inner = inner + thick
        else
          outer = outer - thick
        end
        if y1 > outer and y0 < inner then top = min(top or outer, outer) end
      end
    end
    return top
  end

  --- Draw what stands left and right of a chord or a rest and in the gap after it.
  --- Returns the room that it takes on the left.
  local function signs_beside(ev, left, right, low, high)
    local drawn, stop = #out.shape, ev.start + ev.length
    local at = {
      left = left,
      right = right,
      next = xt(stop) - (stop < m.start + m.length - EPS and head_w / 2 or 0),
      low = low,
      high = high,
      top = Y(8),
      beam = beam_through,
    }
    return sign_page.beside(out, st, ev, at, colour, function(sign)
      out:keep(ev, sign, drawn)
      drawn = #out.shape
    end)
  end

  for _, ev in ipairs(evs) do
    local ex = xt(ev.start)
    -- A cue (another part's notes, to come in by) is drawn small.
    local k = ev.cue and st.look.cue_size or 1
    if ev.kind == "rest" and ev.multirest then
      -- A multi-measure rest: a thick bar on the middle line between two
      -- serifs, how many bars it counts over the staff.
      local x0, x1 = round(1.2 * s), round(w - 1.6 * s)
      local h = round(0.6 * s)
      out:rect(x0, round(Y(4) - h / 2), x1 - x0, h, colour)
      out:rect(x0, round(Y(6)), st.thick, round(2 * s), colour)
      out:rect(x1 - st.thick, round(Y(6)), st.thick, round(2 * s), colour)
      local digits = tostring(ev.multirest)
      local dw = 0
      for ch in digits:gmatch("%d") do
        dw = dw + gwidth(st, "timeSig" .. ch)
      end
      local dx = (x0 + x1 - dw) / 2
      for ch in digits:gmatch("%d") do
        out:glyph(st, round(dx), round(Y(11)), "timeSig" .. ch, colour)
        dx = dx + gwidth(st, "timeSig" .. ch)
      end
    elseif ev.kind == "rest" then
      local rx = ev.whole and (w / 2) or ex
      local sh = ev.shift or 0
      local base = ev.whole and 4 or ev.base
      local name = REST_GLYPH[base] or "rest16th"
      local rw = gwidth(st, name, k)
      local pos = (base >= 4) and 6 or 4
      out:glyph(st, round(rx - rw / 2), round(Y(pos + sh)), name, colour, k)
      if ev.dots > 0 and not ev.whole then
        out:glyph(st, round(rx + rw / 2 + 0.3 * s), round(Y(5 + sh)), "augmentationDot", colour, k)
      end
      signs_beside(ev, rx - rw / 2, rx + rw / 2 + dots_width(st, ev), Y(4), Y(4))
    else
      local dir = ev.stem or 1
      local own_head = sign_page.head(ev)
      local hname = own_head or HEAD_GLYPH(ev.base)
      local hw = gwidth(st, hname, k)
      local col = p.columns and p.columns[ev]
      local shift = col and col.shift or 0
      local hx = round(ex - hw / 2) + shift
      -- A second up from its neighbour goes on the other side of the stem.
      local shifted, any_shift = seconds(ev)
      local side = round(hw - st.stem)
      local low, high = ev.notes[1].pos, ev.notes[#ev.notes].pos
      local ext = st.ledger_ext
      local lx0 = round(hx - ext - ((any_shift and dir < 0) and side or 0))
      local lx1 = round(hx + hw + ext + ((any_shift and dir > 0) and side or 0))
      for _, pos in ipairs(model.ledger_steps(low, high)) do
        out:rect(lx0, round(Y(pos) - st.ledger / 2), lx1 - lx0, st.ledger, colour)
      end
      local acc_at, acc_room
      if col then
        acc_at, acc_room = {}, col.acc_room
        for i, n in ipairs(ev.notes) do
          acc_at[i] = col.acc[n]
        end
      else
        acc_at, acc_room = accidentals(st, ev.notes)
      end
      local acc_left = hx - shift - (col and round(col.left) or (any_shift and dir < 0) and side or 0)
      local dot_at = col and col.dot or ev.dots > 0 and dot_places(ev.notes, {}) or {}
      for i, n in ipairs(ev.notes) do
        local nx = hx + (shifted[i] and (dir > 0 and side or -side) or 0)
        local ny = Y(n.pos)
        out:glyph(st, nx, ny, hname, colour, k)
        out.heads[#out.heads + 1] = {
          x = nx + hw / 2,
          y = ny,
          index = n.index,
          id = n.id,
          step = n.step,
          start = ev.start,
          staff = staff,
          base = ev.base,
          glyph = hname,
          gx = nx,
          player = ev.player,
          clip = ev.clip,
        }
        if n.acc and acc_at[i] then
          local name = ACC_GLYPH[n.acc]
          local ax = acc_left - acc_at[i]
          if n.courtesy then
            local lw = gwidth(st, "accidentalParensLeft")
            out:glyph(st, round(ax), round(ny), "accidentalParensLeft", st.faint)
            out:glyph(st, round(ax + lw), round(ny), name, st.faint)
            out:glyph(st, round(ax + lw + gwidth(st, name)), round(ny), "accidentalParensRight", st.faint)
          else
            out:glyph(st, round(ax), round(ny), name, colour, k)
          end
        end
        for d = 1, dot_at[n] and ev.dots or 0 do
          local dy = Y(dot_at[n])
          local dx = hx
            + hw
            + (col and col.dots or 0)
            + ((any_shift and dir > 0) and side or 0)
            + (st.look.dot_distance + 0.5 * (d - 1)) * s
          out:glyph(st, round(dx), round(dy), "augmentationDot", colour, k)
        end
        if n.tie and ev.next and ev.next.measure == ev.measure then
          local tdir, outside = tie_side(ev, i)
          local x0, x1, y = tie_ends(
            st,
            hw,
            nx,
            round(xt(ev.next.start) - hw / 2) + shift_of(p, ev.next),
            ny,
            tdir,
            outside,
            ev.dots > 0
          )
          tie(out, st, x0, x1, y, tdir, colour)
        end
      end
      -- The arpeggio and the other signs beside the heads, then grace notes.
      local left = acc_left - acc_room - 0.4 * s
      if ev.arpeggio then
        local drawn = #out.shape
        left = left - sign_page.roll(out, st, ev, left, Y(low), Y(high), colour)
        out:keep(ev, signs.arpeggio(ev.arpeggio), drawn)
      end
      local right = hx + hw + ((any_shift and dir > 0) and side or 0) + dots_width(st, ev)
      left = left - signs_beside(ev, left + 0.4 * s, right, Y(low), Y(high))
      if ev.grace then
        local scale = st.look.grace_size
        local gw = head_w * scale
        for gi = #ev.grace, 1, -1 do
          local gn = ev.grace[gi]
          local gx, gy = round(left - gw), Y(gn.pos)
          if ev.source then out.graces[ev.source.id] = { x = gx + gw / 2, y = gy } end
          for pos = -2, gn.pos, -2 do
            out:rect(round(gx - 0.25 * s), round(Y(pos) - st.ledger / 2), round(gw + 0.5 * s), st.ledger, colour)
          end
          for pos = 10, gn.pos, 2 do
            out:rect(round(gx - 0.25 * s), round(Y(pos) - st.ledger / 2), round(gw + 0.5 * s), st.ledger, colour)
          end
          out:glyph(st, gx, gy, "noteheadBlack", colour, scale)
          local sx = gx + round(stem_up_x * scale) - st.stem
          local tip = round(gy - 2.5 * s)
          out:rect(sx, tip, st.stem, round(gy) - tip, colour)
          out:glyph(st, sx, tip, "flag8thUp", colour, scale)
          out:path({ "M", sx - 0.5 * s, gy - 0.9 * s, "L", sx + 0.8 * s, gy - 2.0 * s }, colour, max(1, 0.1 * s))
          if not gn.stacked then left = gx - 0.5 * s end
          if gn.acc then
            local name = ACC_GLYPH[gn.acc]
            local aw = gwidth(st, name, scale)
            out:glyph(st, round(gx - aw - 0.15 * s), round(gy), name, colour, scale)
            if not gn.stacked then left = left - aw - 0.15 * s end
          end
        end
      end
      -- Stem, then flags when nothing beams it.
      if ev.stem then
        local sx = stem_x(ev, dir)
        local anchors = glyph(st, hname).anchors or {}
        local anchor = dir > 0 and anchors.stemUpSE
        if ev.cue then sx = dir > 0 and hx + round(stem_up_x * k) - st.stem or hx end
        local base_y = dir > 0 and Y(low) - (anchor and anchor[2] or 0.16) * s * k or Y(high) + 0.17 * s * k
        if own_head and not ev.beam then
          local foot = anchor or dir < 0 and anchors.stemDownNW
          sx = foot and hx + round(foot[1] * s) - (dir > 0 and st.stem or 0) or sx
          base_y = (dir > 0 and Y(low) or Y(high)) - (foot and foot[2] or 0) * s
        end
        local strokes = sign_page.on_stem(ev)
        local tip
        local b = ev.beam and beams[ev.beam]
        if b then
          tip = b.line.at(sx + st.stem / 2)
        else
          local len = (st.look.stem_length * s + ((ev.flags or 0) >= 2 and (ev.flags - 1) * 0.5 * s or 0)) * k
          if strokes and (ev.flags or 0) > 0 then len = max(len, (tremolo_room(st, strokes) + TREMOLO_FLAG) * s) end
          -- A stem reaches the middle line at least; a cue's keeps its own length.
          local mid = not ev.cue and Y(4) or nil
          tip = dir > 0 and min(Y(high) - len, mid or math.huge) or max(Y(low) + len, mid or -math.huge)
        end
        local y0, y1 = round(min(base_y, tip)), round(max(base_y, tip))
        out:rect(sx, y0, st.stem, y1 - y0, colour)
        if not b and (ev.flags or 0) > 0 then
          local name = FLAG_GLYPH[min(4, ev.flags)] .. (dir > 0 and "Up" or "Down")
          out:glyph(st, sx, round(tip), name, colour, k)
        end
        if strokes then
          local flags = ev.flags or 0
          local taken = b and flags * st.beam + (flags - 1) * st.beam_gap or flags > 0 and TREMOLO_FLAG * s or 0
          local head = dir > 0 and Y(high) or Y(low)
          local middle = (head - dir * HEAD_HALF * s + tip + dir * taken) / 2
          out:glyph(st, sx + st.stem / 2, round(middle), strokes, colour)
        end
      elseif sign_page.on_stem(ev) then
        local strokes = sign_page.on_stem(ev)
        local above = low + high < 8
        local from = (HEAD_HALF + TREMOLO_GAP) * s + glyph(st, strokes).bbox[4] * s
        out:glyph(st, hx + hw / 2, round(above and Y(high) - from or Y(low) + from), strokes, colour)
      end
    end
  end

  -- Beams: the first joins every note of the group, the others the
  -- notes short enough for them, with a stub where one stands alone.
  for _, b in pairs(beams) do
    local list, line = b.events, b.line
    local th = st.beam
    for level = 1, 4 do
      -- Beams a whole number of pixels apart, the font's gap between them.
      local off = (level - 1) * (th + st.beam_gap) * b.dir
      for i, ev in ipairs(list) do
        if (ev.flags or 0) >= level then
          local xa = stem_x(ev, b.dir)
          local nxt, prev = list[i + 1], list[i - 1]
          local function draw(x0, x1)
            local y0, y1 = line.at(x0) + off, line.at(x1) + off
            if b.dir < 0 then
              y0, y1 = y0 - th, y1 - th
            end
            out:path({ "M", x0, y0, "L", x1, y1, "L", x1, y1 + th, "L", x0, y0 + th, "Z" }, "", 1, colour)
          end
          if nxt and (nxt.flags or 0) >= level then
            draw(xa, stem_x(nxt, b.dir) + st.stem)
          elseif not (prev and (prev.flags or 0) >= level) and level > 1 then
            if nxt then
              draw(xa, xa + 1.1 * s)
            else
              draw(xa + st.stem - 1.1 * s, xa + st.stem)
            end
          end
        end
      end
    end
  end

  articulations(st, out, p, evs, colour)

  -- Tuplets, clear of what is drawn so far. A group under one beam of its
  -- own has only its number, on the beam's side, past the beam's middle;
  -- any other has a bracket from its first head's left edge to its last
  -- head's right edge on the stems' side, clear of them, with the number
  -- in a gap in the middle.
  local tuplets, order = {}, {}
  for _, ev in ipairs(evs) do
    if ev.tuplet then
      local tp = tuplets[ev.tuplet]
      if not tp then
        tp = { span = ev.tuplet, events = {}, up = 0 }
        tuplets[ev.tuplet] = tp
        order[#order + 1] = tp
      end
      tp.events[#tp.events + 1] = ev
      if ev.kind == "note" then tp.up = tp.up + ((ev.stem or 1) > 0 and 1 or -1) end
    end
  end
  local sky = #order > 0 and skyline.new(w + 1, 0, 4 * s + st.line)
  if sky then sky:shape(out.shape) end
  for _, tp in ipairs(order) do
    local first, last = tp.events[1], tp.events[#tp.events]
    local name = "tuplet" .. tostring(tp.span.n)
    local nw = gwidth(st, name)
    local nh = glyph(st, name).bbox[4] * s
    local b = first.beam and beams[first.beam]
    local drawn = #out.shape
    if b and #b.events == #tp.events and last.beam == first.beam then
      local mid = (stem_x(first, b.dir) + stem_x(last, b.dir) + st.stem) / 2
      local edge = b.line.at(mid)
      local base = b.dir > 0 and edge - 0.4 * s or edge + 0.4 * s + nh
      local top, bottom = sky:over(mid - nw / 2, mid + nw / 2)
      if b.dir > 0 then
        base = min(base, top - 0.25 * s)
      else
        base = max(base, bottom + 0.25 * s + nh)
      end
      out:glyph(st, round(mid - nw / 2), round(base), name, colour)
    else
      local up = tp.up >= 0
      local x0, x1 = head_x(first), head_x(last) + round(head_w)
      local top, bottom = sky:over(x0, x1)
      local clear = max(0.75 * s, nh / 2 + 0.3 * s)
      local edge = round(up and min(top - clear, Y(10)) or max(bottom + clear, Y(-2)))
      local hook = round(up and 0.5 * s or -0.5 * s)
      local mid = (x0 + x1) / 2
      local th = st.bracket
      if x1 - x0 > nw + 1.6 * s then
        out:rect(x0, min(edge, edge + hook), th, abs(hook), st.faint)
        out:rect(x0, edge, round(mid - nw / 2 - 0.3 * s) - x0, th, st.faint)
        out:rect(round(mid + nw / 2 + 0.3 * s), edge, x1 - round(mid + nw / 2 + 0.3 * s), th, st.faint)
        out:rect(x1 - th, min(edge, edge + hook), th, abs(hook), st.faint)
      end
      out:glyph(st, round(mid - nw / 2), round(edge + nh / 2), name, colour)
    end
    for i = drawn + 1, #out.shape do
      sky:shape({ out.shape[i] })
    end
  end

  local function dots(x)
    out:glyph(st, round(x), round(Y(5)), "repeatDot", colour)
    out:glyph(st, round(x), round(Y(3)), "repeatDot", colour)
  end
  local dot_w = gwidth(st, "repeatDot")
  if m.repeat_start then dots((p.signs or 0) + repeat_width(st) - dot_w) end
  if m.repeat_end then dots(round(w) - repeat_width(st)) end
  return out
end

--- The runs of staves a barline joins, `{ first, last }`: a score's
--- `layout.spans` (its barlines stop between the families of
--- instruments), else every staff.
function E.bar_spans(layout) return layout.spans or { { 1, #layout.staves } } end

--- A measure's barline, and its stretch of the tablature, in coordinates
--- from its left edge and the system's top.
local function frame_ink(st, layout, sys, placed)
  local m, p = placed.m, placed.p
  local s, out = st.sp, ink()
  local colour = st.ink
  local w = p.width
  local nstaves = #layout.staves
  local bx = round(w) - st.bar
  for _, span in ipairs(E.bar_spans(layout)) do
    local top_y = sys.staff_top[span[1]] - sys.y
    local bottom_y = sys.staff_top[span[2]] - sys.y + 4 * s + st.line
    out:rect(bx, round(top_y), st.bar, round(bottom_y - top_y), colour)
  end
  local tab = layout.tab
  if tab and sys.tab_top then
    local function ty(i) return sys.tab_top - sys.y + (i - 1) * sys.tab_line end
    for i = 1, tab.strings do
      out:rect(0, ty(i), round(w), st.line, st.staff)
    end
    out:rect(bx, ty(1), st.bar, (tab.strings - 1) * sys.tab_line + st.line, colour)
    -- Fret numbers on a patch that breaks the string line.
    for k = 1, nstaves do
      for _, ev in ipairs(m.staves[k] or {}) do
        if ev.kind == "note" then
          for _, n in ipairs(ev.notes) do
            if n.string and not n.tied then
              local label = tostring(n.fret)
              local size = text_size(st, "finger_size", 9)
              local fw = round((#label * 0.62 + 0.25) * size)
              local fx, fy = model.x_of(p, ev.start), ty(n.string)
              out:rect(round(fx - fw / 2), round(fy - size * 0.45), fw, round(size * 0.9), st.paper)
              out:text(round(fx), round(fy - size * 0.62), label, colour, size, st.letters.roman, "center", fw + 4)
            end
          end
        end
      end
    end
  end
  return out
end

--- A staff's skyline in a measure, from its ink, kept with it.
local function staff_sky(st, si, width)
  local sky = si.sky
  if not sky then
    sky = skyline.new(width + 1, 0, 4 * st.sp + st.line)
    sky:shape(si.shape)
    si.sky = sky
  end
  return sky
end

--- A staff's ink in a measure (`staff_ink`), kept by its signature while
--- the style holds.
function E.staff(cache, st, m, p, k)
  -- A score's layout keeps the events of a measure it did not lay out
  -- again: their signature is known while the measure and its columns are
  -- at the same places.
  local evs = m.staves[k]
  local known = cache.known
  if not known then
    known = setmetatable({}, { __mode = "k" })
    cache.known = known
  end
  local seen = evs and known[evs]
  local sig
  if
    seen
    and seen.places == p.places
    and seen.start == m.start
    and seen.signs == p.signs
    and seen.k == k
    and seen.rs == m.repeat_start
    and seen.re == m.repeat_end
    and seen.ghost == m.ghost
    and seen.rests == evs.rests
  then
    sig = seen.sig
  else
    sig = staff_signature(m, p, k)
    if evs then
      known[evs] = {
        places = p.places,
        start = m.start,
        signs = p.signs,
        k = k,
        rs = m.repeat_start,
        re = m.repeat_end,
        ghost = m.ghost,
        rests = evs.rests,
        sig = sig,
      }
    end
  end
  local hit = cache[sig]
  if hit then
    hit.used = cache.generation
    return hit
  end
  local made = staff_ink(st, m, p, k)
  made.used = cache.generation
  cache[sig] = made
  cache.count = (cache.count or 0) + 1
  return made
end

--- A measure's ink in coordinates from its left edge and the system's
--- top: its staves' ink where the system puts them, the barline, and the
--- tablature.
function E.measure(cache, st, layout, sys, placed)
  local out = { ops = {}, heads = {} }
  for k = 1, #layout.staves do
    offset(E.staff(cache, st, placed.m, placed.p, k), out, sys.staff_top[k] - sys.y)
  end
  for _, op in ipairs(frame_ink(st, layout, sys, placed).ops) do
    out.ops[#out.ops + 1] = op
  end
  for _, op in ipairs(E.change_ink(st, layout, sys, placed).ops) do
    out.ops[#out.ops + 1] = op
  end
  return out
end

--- Forget measures not used for a while.
function E.sweep(cache)
  if (cache.count or 0) < 400 then return end
  local keep = 0
  for k, v in pairs(cache) do
    if type(v) == "table" and v.used then
      if v.used < cache.generation - 2 then
        cache[k] = nil
      else
        keep = keep + 1
      end
    end
  end
  cache.count = keep
end

-- Marks the engraver places ------------------------------------------------------------------

local function dynamics_side(item) return (item.over or item.system.lyrics[item.staff]) and "above" or "below" end

skyline.kind("number", {
  side = "above",
  pad = 0.3,
  ink = function(out, st, item)
    local size = text_size(st, "bar_number_size", 9)
    out:text(round(item.x), -2 * size, tostring(item.value), st.muted, size, st.letters.bar_number)
  end,
})

--- A verse: its syllables, each under its note, and what links them (a
--- hyphen between two of a word, several in a wide gap; the line after one
--- that holds over more notes), all on one line.
local function lyric_ink(out, st, item)
  local size = lyric_size(st)
  local baseline = round(BASELINE * size)
  if item.link == "hyphen" then
    local s = st.sp
    local wide, thick = round(st.look.hyphen_width * s), max(1, round(0.08 * size))
    local gap = item.x1 - item.x
    local count = max(1, floor(gap / (st.look.hyphen_distance * s) + 0.5))
    if gap < wide then return end
    for i = 1, count do
      out:rect(round(item.x + gap * (i - 0.5) / count - wide / 2), baseline - round(0.28 * size), wide, thick, st.ink)
    end
  elseif item.link == "extender" then
    local thick = max(1, round(st.look.extender_thickness * st.sp))
    out:rect(round(item.x), baseline - thick, round(item.x1 - item.x), thick, st.ink)
  else
    out:text(round(item.x), 0, item.value, st.ink, size, st.letters.lyric)
  end
end

local function lyric_step(st) return lyric_size(st) + 0.3 * st.sp end
skyline.kind(
  "lyric",
  { side = "below", pad = 0.6, row = "lyrics", stack = "lyrics", step = lyric_step, ink = lyric_ink }
)
for line = 2, lyrics.LINES do
  skyline.kind("verse" .. line, {
    order = 20 + line / 10,
    side = "below",
    pad = 0.3,
    row = "verse" .. line,
    stack = "lyrics",
    step = lyric_step,
    ink = lyric_ink,
  })
end

-- Dynamics and hairpins are one row along the system: a dynamic's glyph
-- sits on the line, a hairpin's middle at the height of its letters.
skyline.kind("dyn", {
  order = skyline.ORDER.dynamics,
  side = dynamics_side,
  pad = 0.7,
  row = "dynamics",
  apart = function() return 0.3 end,
  ink = function(out, st, item)
    local s = st.sp
    local name = dynamic_glyph(item)
    local colour = item.sign and item.sign.gone and st.problem or item.ghost and st.accent or st.ink
    local x = round(item.x - dynamic_reach(st, item))
    if name then
      out:glyph(st, round(x - glyph(st, name).bbox[1] * s), 0, name, colour)
      x = x + round(gwidth(st, name))
    else
      out:text(x, round(-1.3 * s), item.value, colour, text_size(st, "dynamic_size"), st.letters.bold_italic)
      x = x + round(text_width(item.value, text_size(st, "dynamic_size"), st.letters.bold_italic))
    end
    if item.subito then
      out:text(x + round(0.4 * s), round(-1.2 * s), "subito", colour, text_size(st, "subito_size"), st.letters.italic)
    end
  end,
})

local function hairpin(out, st, item)
  local s = st.sp
  local x0, x1 = item.x, max(item.x + s, item.x1 or item.x + 4 * s)
  local mid = -0.5 * s
  local open, shut = x0, x1
  if item.kind == "cresc" then
    open, shut = x1, x0
  end
  local colour = item.ghost and st.accent or st.ink
  out:path({ "M", open, mid - 0.55 * s, "L", shut, mid, "L", open, mid + 0.55 * s }, colour, st.hairpin)
  -- Niente: a small circle at the point, from or to nothing.
  if item.niente then out:glyph(st, round(shut - 0.9 * s), round(mid + 0.4 * s), "dynamicNiente", colour, 0.6) end
end
skyline.kind(
  "cresc",
  { order = skyline.ORDER.dynamics, side = dynamics_side, pad = 0.7, row = "dynamics", ink = hairpin }
)
skyline.kind(
  "dim",
  { order = skyline.ORDER.dynamics, side = dynamics_side, pad = 0.7, row = "dynamics", ink = hairpin }
)

--- The left edge of a head whose middle is at `x`: where words over it start.
local function over_head(st, x) return round(x - gwidth(st, "noteheadBlack") / 2) end

skyline.kind("text", {
  side = "above",
  pad = 0.6,
  ink = function(out, st, item)
    local colour = item.ghost and st.accent or st.ink
    out:text(
      over_head(st, item.x),
      0,
      tostring(item.value),
      colour,
      text_size(st, "expression_size"),
      st.letters.expression
    )
  end,
})

--- The x of a beat on a system, or nil off it. `ending`: the beat ends
--- something (a hairpin), so a barline's beat is just before the barline.
local function x_on(st, sys, beat, ending)
  local list = sys.measures
  for i, placed in ipairs(list) do
    local m = placed.m
    if ending and i > 1 and abs(beat - m.start) < EPS then return placed.x - 0.6 * st.sp end
    if beat >= m.start - EPS and beat < m.start + m.length - EPS then return placed.x + model.x_of(placed.p, beat) end
  end
  local last = list[#list]
  if ending and abs(beat - (last.m.start + last.m.length)) < EPS then return last.x + last.p.width - 0.6 * st.sp end
end
E.x_on = x_on

-- What the popovers write (`notation.popover`) -------------------------------------------------

local METRONOME = { q = "metNoteQuarterUp", h = "metNoteHalfUp", e = "metNote8thUp" }

local function mark_colour(st, item) return item.ghost and st.accent or st.ink end

skyline.kind("chord", {
  side = "above",
  pad = 0.6,
  row = "chords",
  apart = function(look) return look.chord_distance end,
  ink = function(out, st, item)
    local size = text_size(st, "chord_size")
    out:signed_text(
      st,
      over_head(st, item.x),
      -size,
      chord_text(item.value),
      mark_colour(st, item),
      size,
      st.letters.chord
    )
  end,
})

skyline.kind("technique", {
  order = 45,
  side = function(item) return item.below and "below" or "above" end,
  pad = 0.5,
  ink = function(out, st, item)
    local size = text_size(st, "technique_size")
    out:text(over_head(st, item.x), -size, item.value, mark_colour(st, item), size, st.letters.technique)
  end,
})

-- Words, then the metronome mark: the note's glyph and its number.
skyline.kind("tempo", {
  side = "above",
  pad = 0.6,
  ink = function(out, st, item)
    local s, colour = st.sp, mark_colour(st, item)
    local size, k = text_size(st, "tempo_size"), st.look.tempo_note_size
    local words, unit, per = item.value:match("^(.-)%s*([qhe]%.?)%s*=%s*(%d+%.?%d*)$")
    if not unit and item.bpm and not item.change then
      words, unit, per = item.value, "q", tostring(floor(item.bpm + 0.5))
    end
    words = words or item.value
    local x = over_head(st, item.x)
    if words ~= "" then
      local how = item.change and st.letters.italic or st.letters.tempo
      out:text(x, -size, words, colour, size, how)
      x = x + round(text_width(words, size, how) + 0.5 * s)
    end
    if unit then
      local name = METRONOME[unit:sub(1, 1)]
      local foot = round((BASELINE - 1) * size - HEAD_HALF * k * s)
      out:glyph(st, x, foot, name, colour, k)
      x = x + round(gwidth(st, name, k))
      if unit:find("%.") then
        out:glyph(st, x + round(0.15 * s), foot, "metAugmentationDot", colour, k)
        x = x + round(0.4 * s)
      end
      out:text(x + round(0.5 * s), -size, "= " .. per, colour, size, st.letters.roman)
    end
  end,
})

-- A rehearsal mark in its box over the bar's start.
skyline.kind("rehearsal", {
  side = "above",
  pad = 0.8,
  collect = function(m, _, add)
    if m.rehearsal then add({ at = m.start, staff = 1, value = m.rehearsal, ghost = m.ghost }) end
  end,
  ink = function(out, st, item)
    local s, colour = st.sp, mark_colour(st, item)
    local size = text_size(st, "rehearsal_size")
    local w = round(text_width(item.value, size, st.letters.rehearsal) + 0.8 * s)
    local h = round(1.25 * size)
    local x = round(item.x - 0.5 * s)
    out:rect(x, -h, w, st.line, colour)
    out:rect(x, 0, w + st.line, st.line, colour)
    out:rect(x, -h, st.line, h, colour)
    out:rect(x + w, -h, st.line, h, colour)
    out:text(x + round(w / 2), -h + round(0.16 * size), item.value, colour, size, st.letters.rehearsal, "center", w)
  end,
})

-- An ending's bracket over its bars, one piece on a system, its number
-- where it starts, and a hook down where it goes back.
skyline.kind("volta", {
  order = 65,
  side = "above",
  pad = 0.8,
  row = "voltas",
  ink = function(out, st, item)
    local s, colour = st.sp, mark_colour(st, item)
    local x0, x1 = round(item.x), round(item.x1)
    local h = round(st.look.ending_height * s)
    out:rect(x0, -h, x1 - x0, st.line, colour)
    if item.closes then out:rect(x1 - st.line, -h, st.line, h, colour) end
    if item.starts then
      out:rect(x0, -h, st.line, h, colour)
      out:text(
        x0 + round(0.4 * s),
        -h + round(0.2 * s),
        item.value .. ".",
        colour,
        text_size(st, "ending_size"),
        st.letters.roman
      )
    end
  end,
})

--- The endings of a system, the bars that follow each other in one as one.
local function endings(st, layout, sys, add)
  local open
  for i, placed in ipairs(sys.measures) do
    local m = placed.m
    if m.volta and open and open.value == m.volta then
      open.x1, open.closes = placed.x + placed.p.width, m.repeat_end
    elseif m.volta then
      local before = i == 1 and layout.measures[m.index - 1]
      open = {
        kind = "volta",
        staff = 1,
        value = m.volta,
        ghost = m.ghost,
        x = placed.x,
        x1 = placed.x + placed.p.width,
        starts = not (before and before.volta == m.volta),
        closes = m.repeat_end,
      }
      add(open)
    else
      open = nil
    end
    if open then open.x1 = open.x1 - (sys.measures[i + 1] and 0.4 * st.sp or 0) end
  end
end

-- The signs over their chords, and the lines of a staff.
skyline.kind("sign", {
  side = function(item) return item.below and "below" or "above" end,
  pad = 0.4,
  collect = sign_page.collect,
  ink = function(out, st, item)
    item.words = text_size(st, "technique_size")
    sign_page.over(out, item.sign.gone and setmetatable({ ink = st.problem }, { __index = st }) or st, item)
  end,
})
skyline.kind("line", {
  order = 18,
  side = function(item) return item.below and "below" or item.sign.page.side or "above" end,
  row = function(item) return item.sign.family end,
  pad = 0.5,
  ink = sign_page.line,
})

--- The signs that change where a measure starts, inside a system: where
--- its `clef`, `key` and `time` go from its left edge, in the order that
--- print has them, and the `width` they take in all (0 for none). `before`
--- is the measure before, nil where a system starts.
function E.change_signs(st, m, before)
  local s = st.sp
  local out, x = {}, 0.4 * s
  if not before then return { width = 0 } end
  if m.clef_change then
    out.clef = x
    x = x + gwidth(st, "gClef", st.look.clef_change_size) + st.look.sign_distance * s
  end
  if m.key_change then
    out.key = x
    local from, to = m.key_from or 0, m.fifths or 0
    local cancels = (to == 0 or (from ~= 0 and (from > 0) ~= (to > 0))) and abs(from) or 0
    x = x
      + cancels * (gwidth(st, "accidentalNatural") + st.look.key_sign_distance * s)
      + abs(to) * (gwidth(st, to > 0 and "accidentalSharp" or "accidentalFlat") + st.look.key_sign_distance * s)
      + st.look.sign_distance * s
  end
  if before.meter ~= m.meter then
    out.time = x
    x = x + time_width(st, m.meter) + st.look.sign_distance * s
  end
  out.width = x > 0.4 * s and x or 0
  return out
end

--- A time signature on a staff, its left edge at `x`: its numbers centred
--- one over the other.
local function time_ink(out, st, meter, x, Y, colour)
  local wide = time_width(st, meter)
  for pos, number in pairs({ [6] = meter.num, [2] = meter.den }) do
    local digits, w = tostring(number), 0
    for ch in digits:gmatch("%d") do
      w = w + gwidth(st, "timeSig" .. ch)
    end
    local at = x + (wide - w) / 2
    for ch in digits:gmatch("%d") do
      out:glyph(st, round(at), round(Y(pos)), "timeSig" .. ch, colour)
      at = at + gwidth(st, "timeSig" .. ch)
    end
  end
end

--- What a measure changes where it starts, inside a system (at a system's
--- start its clef, key and time say it): a smaller clef, the key's signs
--- (the old ones cancelled where they must be), the time signature; and
--- the lines of a repeat, and of a double or final barline, through the
--- staves that a barline joins. In coordinates from its left edge and the
--- system's top.
function E.change_ink(st, layout, sys, placed)
  local m, p = placed.m, placed.p
  local s, out = st.sp, ink()
  local colour = m.ghost and st.accent or st.ink
  local nstaves = #layout.staves
  local function Y(staff, pos) return sys.staff_top[staff] - sys.y + staff_y(st, pos) end
  local before = sys.measures[1] ~= placed and layout.measures[m.index - 1] or nil
  local at = E.change_signs(st, m, before)
  for staff, clef in pairs(at.clef and m.clef_change or {}) do
    local cg = CLEF_GLYPH[clef] or CLEF_GLYPH.treble
    out:glyph(st, round(at.clef), round(Y(staff, cg[2])), cg[1], colour, st.look.clef_change_size)
  end
  for staff = 1, at.key and nstaves or 0 do
    local from, fifths = m.key_from or 0, m.fifths or 0
    local clef = m.clefs and m.clefs[staff] or layout.staves[staff]
    local x = at.key
    local function sign(name, pos)
      out:glyph(st, round(x), round(Y(staff, pos)), name, colour)
      x = x + gwidth(st, name) + st.look.key_sign_distance * s
    end
    if fifths == 0 or (from ~= 0 and (from > 0) ~= (fifths > 0)) then
      for _, pos in ipairs(model.key_positions(from, clef)) do
        sign("accidentalNatural", pos)
      end
    end
    for _, pos in ipairs(model.key_positions(fifths, clef)) do
      sign(fifths > 0 and "accidentalSharp" or "accidentalFlat", pos)
    end
  end
  for staff = 1, at.time and nstaves or 0 do
    time_ink(out, st, m.meter, at.time, function(pos) return Y(staff, pos) end, colour)
  end
  local w = round(p.width)
  local function line(x, wide)
    for _, span in ipairs(E.bar_spans(layout)) do
      local t0 = round(sys.staff_top[span[1]] - sys.y)
      out:rect(round(x), t0, wide, round(sys.staff_top[span[2]] - sys.y + 4 * s + st.line) - t0, colour)
    end
  end
  if m.repeat_start then
    line(at.width, st.thick)
    line(at.width + st.thick + st.bar_gap, st.bar)
  end
  if m.repeat_end or m.barline == "|." then
    line(w - st.thick, st.thick)
    line(w - st.thick - st.bar_gap - st.bar, st.bar)
  elseif m.barline == "||" then
    line(w - st.bar - st.bar_gap - st.bar, st.bar)
  end
  return out
end

--- Slurs and hairpins of a layout, which may run over systems. A hairpin
--- ends at the first dynamic after its start, if that comes before its end.
local function spanners(layout)
  local slurs, hairpins, dynamics = {}, {}, {}
  for _, m in ipairs(layout.measures) do
    for k, evs in ipairs(m.staves) do
      for _, ev in ipairs(evs) do
        for _, link in ipairs(ev.links or {}) do
          slurs[#slurs + 1] = {
            a = ev,
            b = link.to,
            staff = k,
            to_staff = k + (link.to.staff or k) - (ev.staff or k),
            shown = link.shown,
            grace = link.grace,
            id = link.id,
          }
        end
      end
    end
    for _, mk in ipairs(m.marks or {}) do
      if (mk.kind == "cresc" or mk.kind == "dim") and skyline.kinds[mk.kind] then hairpins[#hairpins + 1] = mk end
      if mk.kind == "dyn" then dynamics[#dynamics + 1] = mk.at end
    end
  end
  for i, hp in ipairs(hairpins) do
    local to = hp.to or hp.at
    for _, at in ipairs(dynamics) do
      if at > hp.at + EPS and at < to then to = at end
    end
    hairpins[i] = {
      kind = hp.kind,
      at = hp.at,
      to = to,
      staff = hp.staff,
      over = hp.over,
      niente = hp.niente,
      ghost = hp.ghost,
      id = hp.id,
      shown = hp.shown,
    }
  end
  return slurs, hairpins
end

--- Which side a slur goes: under the heads when every stem under it
--- points up, else over them; a lower voice's below, an upper voice's
--- above where there are two (Gould). With one voice, the slur of a grace
--- note is under the heads.
local function slur_side(layout, sl)
  local up, down, voices = false, false, false
  for mi = sl.a.measure, sl.b.measure do
    for _, ev in ipairs(layout.measures[mi] and layout.measures[mi].staves[sl.staff] or {}) do
      if ev.voice ~= sl.a.voice and ev.kind == "note" then voices = true end
      if
        ev.kind == "note"
        and ev.voice == sl.a.voice
        and ev.start >= sl.a.start - EPS
        and ev.start <= sl.b.start + EPS
        and ev.stem
      then
        if ev.stem > 0 then
          up = true
        else
          down = true
        end
      end
    end
  end
  if voices then return sl.a.voice >= 2 and 1 or -1 end
  return (sl.grace or up and not down) and 1 or -1
end

--- Bow a slur from `x0, y0` to `x1, y1` (its middle line) over a skyline
--- towards `d` (-1 up): as round as its length asks, rounder where what is
--- under it needs, and where a bow cannot clear it (it would be too round),
--- both ends rise. `roundest` is how round it may be, if not as its length
--- asks. Returns the ends' heights and the bow.
local function fit_slur(st, sky, x0, y0, x1, y1, d, roundest)
  local s = st.sp
  local len = max(1, x1 - x0)
  local clear = 0.3 * s
  local half = st.slur_mid / 2
  local bow = min(2.0 * s, 0.6 * s + len * 0.08)
  local most = roundest or max(bow, min(3.0 * s, len / 4))
  local function want(x)
    local t = (x - x0) / len
    local base = y0 + (y1 - y0) * t
    local obstacle = d < 0 and sky.top[x] or sky.bottom[x]
    return (d < 0 and base - obstacle or obstacle - base) + clear, t
  end
  local need = bow
  for x = max(0, ceil(x0)), min(sky.n, floor(x1)) do
    local w, t = want(x)
    if w > 0 and t > 0.15 and t < 0.85 then need = max(need, w / (4 * t * (1 - t)) + half) end
  end
  bow = min(need, most)
  -- What the bow leaves uncleared: each end rises for what is nearer it,
  -- and both together for what is still left.
  local short = {}
  local lift0, lift1 = 0, 0
  for x = max(0, ceil(x0)), min(sky.n, floor(x1)) do
    local w, t = want(x)
    local left = w - (bow - half) * 4 * t * (1 - t)
    if left > 0 then
      short[#short + 1] = { t, left }
      if t < 0.5 then
        lift0 = max(lift0, left)
      else
        lift1 = max(lift1, left)
      end
    end
  end
  local more = 0
  for _, sh in ipairs(short) do
    local t = sh[1]
    more = max(more, sh[2] - (lift0 * (1 - t) + lift1 * t))
  end
  return y0 + d * (lift0 + more), y1 + d * (lift1 + more), bow
end

--- Where a line between two chords goes on a system: the head at its start and the
--- one at its end, each `{ x, staff, pos }`. A part that goes on in another
--- system runs to the edge at the height of its head. Nil when it has no part here.
local function between_heads(st, sys, sl, where)
  local s = st.sp
  local function head_of(ev, right, staff)
    local placed = where[ev.measure]
    if not placed then return nil end
    local half = gwidth(st, HEAD_GLYPH(ev.base)) / 2 + 0.25 * s
    local x = placed.x + model.x_of(placed.p, ev.start) + shift_of(placed.p, ev)
    local first = ev.notes[#ev.notes]
    if right then return { x = x + half + dots_width(st, ev), staff = staff, pos = first.pos } end
    local sign = first.acc and gwidth(st, ACC_GLYPH[first.acc]) + 0.2 * s or 0
    return { x = x - half - sign, staff = staff, pos = first.pos }
  end
  local from, to = head_of(sl.a, true, sl.staff), head_of(sl.b, false, sl.to_staff)
  if not from and not to then return nil end
  from = from or { x = sys.signs + 0.5 * s, staff = to.staff, pos = to.pos }
  to = to or { x = sys.width - 0.3 * s, staff = from.staff, pos = from.pos }
  if to.x - from.x < 0.6 * s then return nil end
  return from, to
end

--- Keep a slur or a slide to another staff: the staves have no places yet, so
--- `E.system_ink` draws it.
local function place_crossing(st, sys, sl, where)
  local from, to = between_heads(st, sys, sl, where)
  if from then
    sys.marks[#sys.marks + 1] =
      { kind = "crossing", ink = ink(), staff = sl.staff, dy = 0, id = sl.id, from = from, to = to, shown = sl.shown }
  end
end

--- Draw a slur or a slide to another staff, in the frame of the staff that it
--- starts on.
local function crossing_ink(st, sys, item)
  local s, out = st.sp, ink()
  local function y_of(one) return sys.staff_top[one.staff] - sys.staff_top[item.staff] + staff_y(st, one.pos) end
  local x0, y0, x1, y1 = item.from.x, y_of(item.from), item.to.x, y_of(item.to)
  if item.shown.sign.page.at == "slope" then
    sign_page.slope(out, st, item.shown, { x0, y0 }, { x1, y1 }, text_width, st.ink)
  else
    arc(out, x0, y0, x1, y1, min(2 * s, 0.6 * s + (x1 - x0) * 0.08), -1, st.slur_end, st.slur_mid, st.ink, 1 / 3)
  end
  item.ink = out
end

--- Place a slur's part on a system, against the skyline of its staff,
--- and add it there. A slur that starts on a system before begins after
--- the clef and key; one that ends on a system after runs to the end.
local function place_slur(st, layout, sys, sl, where)
  local s = st.sp
  local sky = sys.skies[sl.staff]
  local d = slur_side(layout, sl)
  local over_grace = sl.grace and d < 0
  local function end_of(ev, grace)
    local placed = where[ev.measure]
    if not placed then return nil end
    local at = grace and ev.source and placed.inks[sl.staff].graces[ev.source.id]
    if at then return placed.x + at.x - (d < 0 and 0.4 * s or 0), at.y + d * 0.6 * s end
    local hw = gwidth(st, HEAD_GLYPH(ev.base))
    local cx = round(placed.x + model.x_of(placed.p, ev.start) - hw / 2) + hw / 2 + shift_of(placed.p, ev)
    -- From a grace note it goes to the head, left of a stem that goes down.
    if over_grace then return cx, staff_y(st, ev.notes[#ev.notes].pos) - 0.75 * s end
    if sl.grace then
      local y = staff_y(st, ev.notes[1].pos)
      if (ev.stem or 0) < 0 then return cx - hw / 2 - 0.2 * s, y + d * 0.45 * s end
      return cx, y + d * 0.75 * s
    end
    local top, bottom = sky:over(cx - hw / 2, cx + hw / 2, true)
    return cx, d < 0 and top - 0.35 * s or bottom + 0.35 * s
  end
  local x0, y0 = end_of(sl.a, sl.grace)
  local x1, y1 = end_of(sl.b)
  if not x0 and not x1 then
    x0, x1 = sys.signs + 0.5 * s, sys.width - 0.3 * s
    y0 = d < 0 and -0.5 * s or 4.5 * s
    y1 = y0
  elseif not x0 then
    x0, y0 = sys.signs + 0.5 * s, y1
  elseif not x1 then
    x1, y1 = sys.width - 0.3 * s, y0
  end
  if x1 - x0 < (sl.grace and 0.5 or 1) * s then return end
  local clear0, clear1, bow = fit_slur(st, sky, x0, y0, x1, y1, d, over_grace and 1.9 * s or nil)
  -- A leap up from a grace note goes through its stem to the head.
  if not (sl.grace and d > 0 and y0 - y1 > 2.5 * s) then
    y0, y1 = clear0, clear1
  end
  local out = ink()
  arc(out, x0, y0, x1, y1, bow, d, st.slur_end, st.slur_mid, st.ink, over_grace and 0.1 or 1 / 3)
  sky:shape(out.shape)
  sys.marks[#sys.marks + 1] = {
    kind = "slur",
    id = sl.id,
    ink = out,
    staff = sl.staff,
    dy = 0,
    slur = { x0 = x0, y0 = y0, x1 = x1, y1 = y1, bow = bow, d = d },
  }
end

--- Draw a line between the heads of two chords on a system.
local function place_slope(st, sys, sl, where)
  local from, to = between_heads(st, sys, sl, where)
  if not from then return end
  local out = ink()
  local a, b = { from.x, staff_y(st, from.pos) }, { to.x, staff_y(st, to.pos) }
  sign_page.slope(out, st, sl.shown, a, b, text_width, st.ink)
  sys.skies[sl.staff]:shape(out.shape)
  sys.marks[#sys.marks + 1] = { kind = "line", ink = out, staff = sl.staff, dy = 0, id = sl.id }
end

--- The syllables of a system and what links them: a link that goes on from
--- the system before starts after the signs, one that goes on after it
--- runs to its end.
local function lyric_items(st, layout, sys, where, add)
  local s = st.sp
  local sung = lyrics.of(layout)
  if #sung.links == 0 and next(sung.shown) == nil then return end
  local function kind(verse) return verse == 1 and "lyric" or "verse" .. verse end
  local function middle(ev)
    local placed = where[ev.measure]
    return placed and placed.x + model.x_of(placed.p, ev.start) + shift_of(placed.p, ev)
  end
  local function edges(ev, verse)
    local x, l, r = middle(ev), syllable_reach(st, sung.shown[ev][verse])
    if x then return x - l, x + r end
  end
  for _, placed in ipairs(sys.measures) do
    for staff, evs in ipairs(placed.m.staves) do
      for _, ev in ipairs(evs) do
        for verse, syllable in pairs(sung.shown[ev] or {}) do
          sys.lyrics[staff] = true
          add({ kind = kind(verse), staff = staff, value = syllable.text, x = (edges(ev, verse)) })
        end
      end
    end
  end
  local from, to = sys.measures[1].m.index, sys.measures[#sys.measures].m.index
  local half = gwidth(st, "noteheadBlack") / 2
  for _, link in ipairs(sung.links) do
    if link.a.measure <= to and link.b.measure >= from then
      local _, x = edges(link.a, link.verse)
      local x1
      if link.kind == "extender" or link.open then
        x1 = middle(link.b)
        x1 = x1 and x1 + half
        -- The next syllable can reach under the last note that this one holds.
        local word = x1 and link.after and edges(link.after, link.verse)
        if word then x1 = min(x1, word - 0.3 * s) end
      else
        x1 = edges(link.b, link.verse)
      end
      local goes_on = not x
      x = x and x + (link.kind == "extender" and 0.2 * s or 0) or sys.signs + 0.5 * s
      x1 = x1 or sys.width - 0.6 * s
      local least = link.kind == "extender" and st.look.extender_shortest or goes_on and 3 * st.look.hyphen_width or 0
      if x1 - x > least * s then
        sys.lyrics[link.staff] = true
        add({ kind = kind(link.verse), staff = link.staff, link = link.kind, x = x, x1 = x1 })
      end
    end
  end
end

--- Place a system's marks: slurs first, then each kind of mark in its
--- order (`notation.skyline`), each clear of what is placed before.
local function place_marks(st, layout, sys, left, slurs, hairpins)
  local s = st.sp
  local where = {}
  for _, placed in ipairs(sys.measures) do
    where[placed.m.index] = placed
  end
  local first, last = sys.measures[1], sys.measures[#sys.measures]
  local from, to = first.m.start, last.m.start + last.m.length
  sys.marks, sys.lyrics = {}, {}
  -- The shorter slurs first, so that one inside another is inside it.
  local here = {}
  for _, sl in ipairs(slurs) do
    if sl.b.start >= from - EPS and sl.a.start < to - EPS then here[#here + 1] = sl end
  end
  table.sort(here, function(a, b)
    local la, lb = a.b.start - a.a.start, b.b.start - b.a.start
    if la ~= lb then return la < lb end
    return a.a.start < b.a.start
  end)
  for _, sl in ipairs(here) do
    if sl.to_staff ~= sl.staff then
      place_crossing(st, sys, sl, where)
    elseif sl.shown.sign.page.at == "slope" then
      place_slope(st, sys, sl, where)
    else
      place_slur(st, layout, sys, sl, where)
    end
  end
  local items = {}
  local staves = #layout.staves
  local function add(item)
    local spec = skyline.kinds[item.kind]
    if not spec then return end
    item.lift = item.lift or (item.shown and item.shown.away or 0) * s / 2
    item.staff = item.staff or (spec.staff == "last" and staves) or spec.staff or 1
    item.x = item.x or (item.at and x_on(st, sys, item.at))
    if not item.x or not sys.skies[item.staff] then return end
    item.system, item.limit = sys, sys.limit
    items[#items + 1] = item
  end
  if (tonumber(first.m.number) or 2) > 1 then add({ kind = "number", x = left, value = first.m.number, staff = 1 }) end
  endings(st, layout, sys, add)
  lyric_items(st, layout, sys, where, add)
  local dynamics = {}
  for i, placed in ipairs(sys.measures) do
    for _, mk in ipairs(placed.m.marks or {}) do
      if mk.kind ~= "cresc" and mk.kind ~= "dim" and mk.kind ~= "line" then
        local item = setmetatable({}, { __index = mk })
        item.kind, item.at, item.staff = mk.kind, mk.at, mk.staff
        if i > 1 and mk.kind == "dyn" and mk.at < placed.m.start + EPS then
          item.x = max(x_on(st, sys, mk.at), placed.x + BARLINE_GAP * s + dynamic_reach(st, item))
        end
        add(item)
        if mk.kind == "dyn" and item.x then dynamics[#dynamics + 1] = item end
      end
    end
  end
  for name, spec in pairs(skyline.kinds) do
    if spec.collect then
      for _, placed in ipairs(sys.measures) do
        spec.collect(placed.m, s, function(item)
          item.kind = item.kind or name
          add(item)
        end)
      end
    end
  end
  for _, mk in ipairs(signs.lines(layout)) do
    if mk.to > from + EPS and mk.at < to - EPS then
      local starts, ends = mk.at >= from - EPS, mk.to <= to + EPS
      local half = gwidth(st, "noteheadBlack") / 2
      local x1
      if ends then
        local beat, barline = x_on(st, sys, mk.to), x_on(st, sys, mk.to, true)
        local before = beat and beat - half - 0.4 * s
        x1 = before and (mk.sign.page.over_bar and before or min(before, barline)) or barline
      end
      add({
        kind = "line",
        order = mk.sign.page.order,
        at = mk.at,
        x = starts and x_on(st, sys, mk.at) - half or sys.signs + 0.5 * s,
        x1 = x1 or sys.width - 0.6 * s,
        starts = starts,
        ends = ends,
        sign = mk.sign,
        shown = mk.shown,
        staff = mk.staff,
        below = mk.below,
        ghost = mk.ghost,
        id = mk.id,
      })
    end
  end
  -- Hairpins over the system, those begun on a system before too; clear
  -- of a dynamic at either end.
  for _, hp in ipairs(hairpins) do
    if hp.to and hp.to > from + EPS and hp.at < to - EPS then
      local x = hp.at >= from - EPS and x_on(st, sys, hp.at) or (sys.signs + 0.5 * s)
      local x1 = hp.to <= to + EPS and x_on(st, sys, hp.to, true) or (sys.width - 0.6 * s)
      for _, dyn in ipairs(dynamics) do
        local dl, dr = dynamic_reach(st, dyn)
        dl, dr = dyn.x - dl, dyn.x + dr
        local one_row = (dyn.over or false) == (hp.over or false)
        if one_row and abs(dyn.at - hp.at) < EPS then x = max(x, dr + 0.4 * s) end
        local meets = dyn.staff == (hp.staff or 1) and dyn.at > hp.at + EPS and dl < x1 + 0.4 * s
        if one_row and (meets or abs(dyn.at - hp.to) < EPS) then x1 = min(x1, dl - 0.4 * s) end
      end
      if x and x1 then
        add({
          kind = hp.kind,
          at = hp.at,
          to = hp.to,
          x = x,
          x1 = x1,
          staff = hp.staff,
          over = hp.over,
          niente = hp.niente,
          ghost = hp.ghost,
          id = hp.id,
          shown = hp.shown,
        })
      end
    end
  end
  for _, item in ipairs(skyline.place(items, sys.skies, st, ink)) do
    if item.dy then sys.marks[#sys.marks + 1] = item end
  end
end

-- Systems ------------------------------------------------------------------------------------

--- The breaks a layout's score asks for, by measure (`notation.breaks`'
--- `breaks`, `joins` and `per`); a layout made of parts says its own
--- (`layout.asked`).
local function asked(layout)
  if layout.asked then return layout.asked end
  local own = layout.doc and layout.doc.layout
  if not own then return {} end
  local index = {}
  for i, m in ipairs(layout.measures) do
    if m.id then index[m.id] = i end
  end
  local out = { breaks = {}, joins = {}, per = own.per_system }
  for _, b in ipairs(own.breaks or {}) do
    local i = index[b.measure]
    if i then
      if b.kind == "join" then
        out.joins[i] = true
      else
        out.breaks[i] = true
      end
    end
  end
  return out
end
E.asked = asked

--- The free height of a page given to the room between its systems and,
--- `system_spread` times less, between their staves: at most `staff_spread`
--- between two staves, so that a page of a few systems does not open wide
--- gaps. `grid` is the staff `space`, the `row` that heights are whole
--- numbers of, and the `look`.
local function spread(systems, free, set_y, grid)
  local look = grid.look
  local staves = #systems[1].rel
  local gaps = (#systems - 1) * look.system_spread + #systems * (staves - 1)
  if gaps == 0 then return end
  local each = min(free / gaps, look.staff_spread * grid.space)
  local inside = floor(each * (staves - 1) / grid.row) * grid.row
  local between = floor(each * look.system_spread / grid.row) * grid.row
  for i, sys in ipairs(systems) do
    for k = 2, staves do
      sys.rel[k] = sys.rel[k] + round((k - 1) * inside / (staves - 1))
    end
    if sys.tab_rel then sys.tab_rel = sys.tab_rel + inside end
    sys.height = sys.height + inside
    set_y(sys, sys.y + (i - 1) * (inside + between))
  end
end

--- Systems down pages: each page `pg.height` tall, `pg.gap` between, its
--- systems from `pg.margin` (the first page's below `pg.header` more), a
--- system that does not fit starting the next. The systems of a page that
--- is `page_fill` full are spread over it, but the last page's, and a last
--- page has more than one bar. Returns the
--- pages (`{ y, systems }`) and their end.
local function paginate(systems, pg, y0, set_y, grid)
  local pages, page = {}, nil
  local function new_page()
    local top = y0 + #pages * (pg.height + pg.gap)
    page = { y = top, systems = {}, at = top + pg.margin + (#pages == 0 and pg.header or 0) }
    pages[#pages + 1] = page
  end
  new_page()
  local limit = function() return page.y + pg.height - pg.margin end
  local function put(sys)
    page.systems[#page.systems + 1] = sys
    sys.page = #pages
    set_y(sys, page.at)
    page.at = page.at + sys.height
  end
  -- A part's page is turned after each odd page: there the page had
  -- better end with a system that ends in rests (`pg.turn(sys)`), when
  -- one does in its second half; the systems after it go over.
  local function turn_over()
    local list = page.systems
    if not pg.turn or #pages % 2 == 0 or pg.turn(list[#list]) then return {} end
    for k = #list - 1, math.max(1, math.ceil(#list / 2)), -1 do
      if pg.turn(list[k]) then
        local moved = {}
        for j = k + 1, #list do
          moved[#moved + 1] = list[j]
          list[j] = nil
        end
        page.at = list[k].y + list[k].height
        return moved
      end
    end
    return {}
  end
  for _, sys in ipairs(systems) do
    if #page.systems > 0 and page.at + sys.height > limit() then
      local moved = turn_over()
      new_page()
      for _, m in ipairs(moved) do
        put(m)
      end
    end
    put(sys)
  end
  -- One bar is not left alone on the last page: the system before it goes
  -- with it.
  local before, last = pages[#pages - 1], pages[#pages]
  local alone = last.systems[1]
  if before and #before.systems > 1 and #last.systems == 1 and #(alone.measures or {}) == 1 then
    local moved = table.remove(before.systems)
    if moved.height + alone.height <= pg.height - 2 * pg.margin then
      local under = before.systems[#before.systems]
      before.at = under.y + under.height
      last.systems, last.at = {}, last.y + pg.margin
      put(moved)
      put(alone)
    else
      before.systems[#before.systems + 1] = moved
    end
  end
  for i, p in ipairs(pages) do
    local room = pg.height - 2 * pg.margin - (i == 1 and pg.header or 0)
    local free = p.y + pg.height - pg.margin - p.at
    if i < #pages and free > 0 and room - free >= grid.look.page_fill * room then
      spread(p.systems, free, set_y, grid)
    end
  end
  return pages, y0 + #pages * (pg.height + pg.gap) - pg.gap
end
E.paginate = paginate

--- The skyline of each staff of a system (the staff, its clef and its
--- measures) and the marks placed against them.
local function dress(st, layout, cache, sys, spans, pause)
  local s, staves = st.sp, #layout.staves
  local staff_h, first, sys_left = 4 * s, sys.first, sys.left
  local reach = sys.width + 4 * s
  sys.skies = {}
  for k2 = 1, staves do
    local sky = skyline.new(reach, 0, staff_h + st.line)
    local fm = layout.measures[first]
    local cg = CLEF_GLYPH[fm.clefs and fm.clefs[k2] or layout.staves[k2]] or CLEF_GLYPH.treble
    local bb = glyph(st, cg[1]).bbox
    local cy = staff_y(st, cg[2])
    sky:box(sys_left, cy - bb[4] * s, sys.signs, cy - bb[2] * s)
    local name = layout.names and layout.names[k2]
    if name and name ~= "" then
      local size = text_size(st, "instrument_name_size", 10)
      sky:box(
        sys_left,
        -2.4 * s + 0.2 * size,
        sys_left + text_width(name, size, st.letters.instrument_name),
        -2.4 * s + 1.2 * size
      )
    end
    for _, placed in ipairs(sys.measures) do
      local drawn = E.staff(cache, st, placed.m, placed.p, k2)
      placed.inks = placed.inks or {}
      placed.inks[k2] = drawn
      sky:merge(staff_sky(st, drawn, placed.p.width), placed.x)
    end
    sys.skies[k2] = sky
    if pause then pause() end
  end
  place_marks(st, layout, sys, sys_left, spans.slurs, spans.hairpins)
end

--- The staves of a system as far apart as their skylines need. When the
--- system is taller than `room`, they move together, each gap by the same
--- share of the way to the `tight` distances, until the system fits. Each
--- staff goes to a whole pixel, which can take one more for each.
local function stack(st, layout, sys, room)
  local s, staves, tab, look = st.sp, #layout.staves, layout.tab, st.look
  local staff_h, reach = 4 * s, sys.width + 4 * s
  local top = round(max(look.system_top * s, -sys.skies[1]:over(0, reach) + look.system_top_clearance * s))
  local _, low = sys.skies[staves]:over(0, reach)
  local foot = max(staff_h + look.system_foot * s, low + look.system_foot_clearance * s)
  if tab then
    sys.tab_line = round(1.5 * s)
    foot = max(staff_h + 3 * s, low + 1.5 * s) + (tab.strings - 1) * sys.tab_line + s
  end
  local begins = {}
  for _, span in ipairs(layout.spans or {}) do
    begins[span[1]] = look.family_distance * s
  end
  local gaps, height = {}, top + foot
  for k2 = 2, staves do
    local gap = max(
      staff_h + look.staff_distance * s,
      skyline.distance(sys.skies[k2 - 1], sys.skies[k2], look.staff_clearance * s)
    ) + (begins[k2] or 0)
    gaps[k2], height = gap, height + gap
  end
  if room and height + staves > room and staves > 1 then
    local spare = {}
    local most = 0
    for k2 = 2, staves do
      local tight = max(
        staff_h + look.tight_staff_distance * s,
        skyline.distance(sys.skies[k2 - 1], sys.skies[k2], look.tight_staff_clearance * s)
      )
      spare[k2] = max(0, gaps[k2] - tight)
      most = most + spare[k2]
    end
    local share = most > 0 and min(1, (height - room + staves) / most) or 0
    for k2 = 2, staves do
      gaps[k2] = gaps[k2] - share * spare[k2]
    end
    sys.tight = share
  end
  local rel = { top }
  for k2 = 2, staves do
    rel[k2] = round(rel[k2 - 1] + gaps[k2])
  end
  sys.rel, sys.height = rel, rel[staves] + foot
  if tab then sys.tab_rel = round(sys.height - (tab.strings - 1) * sys.tab_line - s) end
end

--- Systems where a plan has them (`E.systems`' result for the same layout
--- in another staff space), its pages from `y0` down, `pg.height` tall and
--- `pg.gap` apart. A system starts on a whole `row`; its staves are where
--- the plan has them, to a pixel. Returns the pages and their end.
local function follow(systems, plan, k, pg, y0, set_y, row)
  local pages = {}
  for i, planned in ipairs(plan.pages) do
    local top = y0 + (i - 1) * (pg.height + pg.gap)
    local page = { y = top, systems = {}, at = top + (planned.at - planned.y) * k }
    pages[i] = page
    for _, from in ipairs(planned.systems) do
      local sys = systems[from.index]
      local y = top + (from.y - planned.y) * k
      local at = floor(y / row + EPS) * row
      sys.rel = {}
      for staff, rel in ipairs(from.rel) do
        sys.rel[staff] = round(rel * k + y - at)
      end
      if from.tab_rel then
        sys.tab_rel, sys.tab_line = round(from.tab_rel * k + y - at), round(from.tab_line * k)
      end
      sys.page, sys.height = i, ceil((y + from.height * k - at) / row - EPS) * row
      local before = page.systems[#page.systems]
      if before then before.height = min(before.height, at - before.y) end
      page.systems[#page.systems + 1] = sys
      set_y(sys, at)
    end
  end
  return pages, y0 + #pages * (pg.height + pg.gap) - pg.gap
end

--- Measures broken into systems (`notation.breaks`), each system spread
--- to the width, its marks placed against its staves' skylines and its
--- staves as far apart as those need. `o`: `width` (where systems end),
--- `x` (where they start, 0), `top`, `galley`, `spread`, `cache` (where
--- staves' ink is kept, `gui.measures`), `page` (`{ height, margin,
--- header, gap }` to lay the systems on pages), `plan` (this function's
--- result for the same layout on pages in another staff space: the same
--- systems on the same pages), `watch(sys, i)` (called for each system when
--- its height is known: true stops, and nothing is returned), `first`
--- (the system with this bar is laid before the others), `pause` (called
--- wherever the work can stop: `notation.later`). Returns
--- `{ systems, total, left, s, style, pages, cache }`; each system has `y`,
--- `height`, `x0` (where its measures start), `signs` (where its clef, key
--- and time end), `width`, `staff_top[st]`, the tab staff's `tab_top`,
--- `skies[st]`, `marks` (what is placed: `{ kind, ink, staff, dy }`) and
--- `measures` (`{ m, p, x }`: the measure, its spacing, where it starts).
--- With a plan, `skies` and `marks` come with the system's ink.
function E.systems(layout, st, o)
  local s = st.sp
  local cw = st.whole and st.cell.w or 1
  local ch = st.whole and st.cell.h or 1
  local function cols(v) return ceil(v / cw - EPS) * cw end
  local function rows(v) return ceil(v / ch - EPS) * ch end
  local cache, plan = o.cache or { generation = 0 }, o.plan
  local pause = o.pause or function() end
  local staves = #layout.staves
  -- Room at the left for a grand staff's brace, and a score's names and
  -- brackets: the full names on the first system, the short ones after.
  local left = (o.x or 0) + cols(max(cw, (staves >= 2 and not layout.names and 1.8 or 0.8) * s))
  local full, short = E.label_room(st, layout)
  local function left_of(i) return left + cols(i == 1 and full or short) end
  local width = o.width
  local shown = lyrics.of(layout).shown
  local spaced_of = {}
  for i, m in ipairs(layout.measures) do
    pause()
    spaced_of[i] = spaced(m, st, o.spread or 1, layout.measures[i - 1], shown)
  end
  local n = #layout.measures
  local function begins(i) return cols((prefix(st, layout, i, left_of(i)))) end
  local starts = { 1 }
  if plan then
    starts = plan.starts
  elseif not o.galley then
    local widths, least = {}, {}
    for i = 1, n do
      widths[i], least[i] = spaced_of[i].natural, spaced_of[i].least
    end
    starts = breaks.lines(
      widths,
      begins,
      width - cw,
      setmetatable({ least = least, pause = pause }, { __index = asked(layout) })
    )
  end
  local spans = {}
  spans.slurs, spans.hairpins = spanners(layout)
  local systems = {}
  --- Lay the system `k`. Gives false when `o.watch` stops.
  local function lay(k)
    local first = starts[k]
    local x0 = begins(first)
    local sys_left = left_of(first)
    local _, signs = prefix(st, layout, first, sys_left)
    local sys = {
      index = k,
      measures = {},
      x0 = x0,
      signs = signs,
      first = first,
      layout_measures = layout.measures,
      left = sys_left,
    }
    local x = x0
    for j = first, (starts[k + 1] or n + 1) - 1 do
      local p = spaced_of[j]
      -- What changes where a system starts is written with its clef.
      if j == first and p.signs > 0 then p = spaced(layout.measures[j], st, o.spread or 1, nil, shown) end
      sys.measures[#sys.measures + 1] = { m = layout.measures[j], p = p, x = x }
      x = x + p.width
    end
    -- Every system is spread to the full width, as on a page, but a last
    -- one under three quarters full; each barline on a whole cell column.
    sys.filled = not o.galley and (starts[k + 1] ~= nil or x - x0 >= 0.75 * (width - cw - x0))
    if plan then sys.filled = plan.systems[k].filled end
    -- One force on the springs of the whole line, so equal values have equal
    -- room, and a bar with many signs takes its room from the calm ones.
    local springs, force = {}, 1
    for q, placed in ipairs(sys.measures) do
      springs[q] = placed.p.springs
    end
    if sys.filled or x > width - cw then force = spacing.fit(springs, width - cw - x0) end
    local at, wide = x0, x0
    for q, placed in ipairs(sys.measures) do
      wide = wide + (spacing.place(springs[q], force))
      local right = max(at + cw, floor(wide / cw + 0.5) * cw)
      stretch(placed.p, right - at, force)
      placed.x = at
      at = right
    end
    sys.width, sys.limit = at, not o.galley and max(at, width - cw) or nil
    if not plan then
      dress(st, layout, cache, sys, spans, pause)
      pause()
      stack(st, layout, sys, o.page and o.page.height - 2 * o.page.margin - (k == 1 and o.page.header or 0))
      sys.height = rows(sys.height)
    end
    systems[k] = sys
    return plan or not o.watch or not o.watch(sys, k)
  end
  for k = #starts, 1, -1 do
    if o.first and starts[k] <= o.first then
      if not lay(k) then return nil end
      break
    end
  end
  for k = 1, #starts do
    if not systems[k] and not lay(k) then return nil end
  end
  local function set_y(sys, y)
    sys.y = y
    sys.staff_top = {}
    for k = 1, staves do
      sys.staff_top[k] = y + sys.rel[k]
    end
    if sys.tab_rel then sys.tab_top = y + sys.tab_rel end
  end
  local y = o.top or 0
  local pages
  if plan then
    pages, y = follow(systems, plan, s / plan.s, o.page, y, set_y, ch)
  elseif o.page and not o.galley then
    o.page.turn = o.page.turn
      or (
        layout.turns
        and function(sys)
          local last = sys.measures[#sys.measures]
          return layout.turns[last.m.index] == true
        end
      )
    pages, y = paginate(systems, o.page, y, set_y, { space = s, row = ch, look = st.look })
  else
    for _, sys in ipairs(systems) do
      set_y(sys, y)
      y = y + sys.height
    end
  end
  return {
    systems = systems,
    starts = starts,
    spans = spans,
    total = y,
    left = left,
    s = s,
    style = st,
    pages = pages,
    cache = cache,
  }
end

-- What starts and spans a system -------------------------------------------------------------

--- The size of a score's instrument names.
local function label_size(st) return text_size(st, "instrument_name_size", 10) end

--- How much room a score's names and brackets take at the left of its
--- first system and of the others: `layout.labels` (`{ first, last, full,
--- short }`, a name for staves `first` to `last`) and `layout.brackets`.
function E.label_room(st, layout)
  if not layout.labels then return 0, 0 end
  local size = label_size(st)
  local full, short = 0, 0
  for _, l in ipairs(layout.labels) do
    full = max(full, text_width(l.full or "", size, st.letters.instrument_name))
    short = max(short, text_width(l.short or "", size, st.letters.instrument_name))
  end
  local bracket = (layout.brackets and #layout.brackets > 0) and 1.2 * st.sp
    or (layout.braces and #layout.braces > 0) and 0.5 * st.sp
    or 0
  return (full > 0 and full + 0.8 * st.sp or 0) + bracket, (short > 0 and short + 0.8 * st.sp or 0) + bracket
end

--- A score's names, brackets (each family of instruments) and braces (an
--- instrument of two staves) at the start of a system.
local function label_ink(out, st, layout, sys, Y, left)
  local s = st.sp
  local brackets = layout.brackets or {}
  local brace_room = (#layout.staves >= 2 and not layout.names and 1.8 or 0.8) * s
  local bx = round(left - brace_room - (#brackets > 0 and 0.5 * s or 0))
  for _, b in ipairs(brackets) do
    local top, bottom = round(Y(b[1], 8) - 0.6 * s), round(Y(b[2], 0) + 0.6 * s)
    local th = round(0.5 * s)
    out:rect(bx, top, th, bottom - top, st.ink)
    -- The hooks at either end, curving out to the right.
    out:path({
      "M",
      bx,
      top + th,
      "L",
      bx,
      top,
      "C",
      bx + 0.8 * s,
      top,
      bx + 1.4 * s,
      top - 0.2 * s,
      bx + 1.8 * s,
      top - 0.7 * s,
      "C",
      bx + 1.4 * s,
      top + 0.1 * s,
      bx + 0.8 * s,
      top + th,
      bx,
      top + th,
      "Z",
    }, "", 1, st.ink)
    out:path({
      "M",
      bx,
      bottom - th,
      "L",
      bx,
      bottom,
      "C",
      bx + 0.8 * s,
      bottom,
      bx + 1.4 * s,
      bottom + 0.2 * s,
      bx + 1.8 * s,
      bottom + 0.7 * s,
      "C",
      bx + 1.4 * s,
      bottom - 0.1 * s,
      bx + 0.8 * s,
      bottom - th,
      bx,
      bottom - th,
      "Z",
    }, "", 1, st.ink)
  end
  for _, b in ipairs(layout.braces or {}) do
    local top, bottom = round(Y(b[1], 8) - st.line / 2), round(Y(b[2], 0) + st.line / 2)
    local h = bottom - top
    out:glyph(st, round(left - 0.4 * s - gwidth(st, "brace") * h / (4 * s)), bottom, "brace", st.ink, h / (4 * s))
  end
  local size = label_size(st)
  local right = bx - (#brackets > 0 and 0.4 * s or layout.braces and #layout.braces > 0 and 0.5 * s or 0)
  for _, l in ipairs(layout.labels or {}) do
    local text = sys.first == 1 and l.full or l.short
    if text and text ~= "" then
      local mid = (Y(l.first, 4) + Y(l.last, 4)) / 2
      out:signed_text(
        st,
        right,
        round(mid - 0.6 * size),
        name_text(text),
        st.ink,
        size,
        st.letters.instrument_name,
        true
      )
    end
  end
end

--- The system's own ink, in coordinates from the page's left edge and the
--- system's top, as two parts: what starts it (staff lines up to the
--- first measure, the left barline and brace, clefs, key and time
--- signatures, names, the first measure's number), which the galley keeps
--- at the left; and what spans its measures (time signatures that change
--- inside it, ties across barlines, and what is placed against the
--- skylines: slurs, dynamics, hairpins, text, lyrics and the rest).
function E.system_ink(st, layout, sys, eng)
  if not sys.marks then dress(st, layout, eng.cache, sys, eng.spans) end
  local s, out, spans = st.sp, ink(), ink()
  local colour = st.ink
  local nstaves = #layout.staves
  local sy = sys.y
  local function Y(staff, pos) return E.y_of(st, sys, staff, pos) - sy end
  local left = sys.left or eng.left
  local right = sys.measures[1].x
  local top_y, bottom_y = round(Y(1, 8) - st.line / 2), round(Y(nstaves, 0) + st.line / 2)
  local first_m = sys.measures[1].m
  for staff, clef in ipairs(layout.staves) do
    clef = first_m.clefs and first_m.clefs[staff] or clef
    for pos = 0, 8, 2 do
      out:rect(left, round(Y(staff, pos) - st.line / 2), right - left, st.line, st.staff)
    end
    if layout.names and layout.names[staff] and layout.names[staff] ~= "" then
      out:text(
        left,
        round(Y(staff, 8) - 2.4 * s),
        layout.names[staff],
        st.faint,
        text_size(st, "instrument_name_size", 10),
        st.letters.instrument_name
      )
    end
    local cx = round(left + 0.6 * s)
    local cg = CLEF_GLYPH[clef] or CLEF_GLYPH.treble
    out:glyph(st, cx, round(Y(staff, cg[2])), cg[1], colour)
    local x = cx + gwidth(st, "gClef") + 0.8 * s
    local fifths = first_m.fifths or layout.fifths
    if fifths ~= 0 then
      local name = fifths > 0 and "accidentalSharp" or "accidentalFlat"
      for _, pos in ipairs(model.key_positions(fifths, clef)) do
        out:glyph(st, round(x), round(Y(staff, pos)), name, colour)
        x = x + gwidth(st, name) + st.look.key_sign_distance * s
      end
      x = x + 0.6 * s
    end
    local first = sys.measures[1].m
    if meter_changes(layout, first.index) then
      time_ink(out, st, first.meter, x, function(pos) return Y(staff, pos) end, colour)
    end
  end
  -- One line joins all the staves of a system, also where barlines do not.
  if nstaves > 1 then out:rect(left, top_y, st.bar, bottom_y - top_y, colour) end
  if layout.labels then
    label_ink(out, st, layout, sys, Y, left)
  elseif nstaves >= 2 and not layout.names then
    -- A grand staff's brace.
    local h = bottom_y - top_y
    out:glyph(st, round(left - 0.4 * s - gwidth(st, "brace") * h / (4 * s)), bottom_y, "brace", colour, h / (4 * s))
  end
  local tab = layout.tab
  if tab and sys.tab_top then
    local t0 = sys.tab_top - sy
    for i = 1, tab.strings do
      out:rect(left, t0 + (i - 1) * sys.tab_line, right - left, st.line, st.staff)
    end
    out:rect(left, t0, st.bar, (tab.strings - 1) * sys.tab_line + st.line, colour)
    local mid = t0 + (tab.strings - 1) * sys.tab_line / 2
    for k, letter in ipairs({ "T", "A", "B" }) do
      out:text(round(left + 0.9 * s), round(mid + (k - 2.5) * 1.4 * s), letter, colour, round(1.3 * s), true)
    end
  end
  -- Ties that cross a barline: they belong to two measures. A tie from
  -- the system before begins after the clef and key, as long as a tie.
  local where = {}
  for _, placed in ipairs(sys.measures) do
    where[placed.m.index] = placed
  end
  for k, placed in ipairs(sys.measures) do
    local m = placed.m
    local function xt(beat) return placed.x + model.x_of(placed.p, beat) end
    for staff = 1, nstaves do
      for ei, ev in ipairs(m.staves[staff] or {}) do
        if ev.notes then
          local hw = gwidth(st, HEAD_GLYPH(ev.base))
          for i, n in ipairs(ev.notes) do
            local dir, outside = tie_side(ev, i)
            local hx = round(xt(ev.start) - hw / 2) + shift_of(placed.p, ev)
            if n.tie and ev.next and ev.next.measure ~= ev.measure then
              local target = where[ev.next.measure]
              local nx = target
                and round(target.x + model.x_of(target.p, ev.next.start) - hw / 2) + shift_of(target.p, ev.next)
              local x0, x1, y = tie_ends(st, hw, hx, nx, Y(staff, n.pos), dir, outside, ev.dots > 0)
              tie(spans, st, x0, x1 or (sys.width + 0.3 * s), y, dir, colour)
            end
            if n.tied and k == 1 and ei == 1 then
              local _, x1, y = tie_ends(st, hw, hx, hx, Y(staff, n.pos), dir, outside, false)
              local x0 = min(sys.signs + 0.4 * s, x1 - s)
              tie(spans, st, x0, x1, y, dir, colour)
            end
          end
        end
      end
    end
  end
  -- What was placed against the skylines, each where its staff is.
  for _, item in ipairs(sys.marks or {}) do
    if item.kind == "crossing" then crossing_ink(st, sys, item) end
    offset(item.ink, item.kind == "number" and out or spans, sys.staff_top[item.staff] - sy + item.dy)
  end
  return out, spans
end

return E
