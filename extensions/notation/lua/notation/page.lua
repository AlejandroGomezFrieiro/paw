-- The page view and printed pages: systems laid on sheets of paper with
-- margins, the title and composer at the head of the first, page numbers
-- on the others (Dorico's Engrave and Print modes, in a small way). `zp`
-- shows the score so, `:notation.export score.pdf` (or `.svg`) writes it.
--
-- A page's size is kept in staff spaces: an A4 sheet with a staff 7 mm
-- high (Gould's size for most parts) is 120 spaces wide, so the page
-- scales with the staff, and on the screen the staff space is the largest
-- whose page fits the width (unless zoomed). The staff is smaller when a
-- system of the score is taller than the page (`P.fitted`).
local api = paw.api
local engrave = require("notation.engrave")
local look = require("notation.look").values

local floor, max, min, round = math.floor, math.max, math.min, function(v) return math.floor(v + 0.5) end

local P = {}

--- Sheets, width and height in millimetres.
P.SIZES = { a4 = { 210, 297 }, letter = { 215.9, 279.4 }, a3 = { 297, 420 } }
--- Up to so many staves, a system fits on each sheet: nothing to measure.
P.ALWAYS_FIT = 5
--- Between pages on the screen, in pixels.
P.GAP = 16

paw.option.define("notation_paper", "white") -- the page view's paper: "white", or "theme" for the theme's colours
paw.option.define("notation_sheet", "a4") -- the page view's and the PDF's sheet: "a4", "letter" or "a3"

--- The pages' geometry for a staff space `sp` in px (and a cell, for whole
--- cells), with a staff `staff_mm` high on paper: `width`, `height`,
--- `margin`, `header` (more room above the first page's music, for the
--- title), `gap`.
function P.geometry(sp, cell, staff_mm)
  staff_mm = staff_mm or look.staff_size
  local size = P.SIZES[paw.opt.notation_sheet] or P.SIZES.a4
  local px = 4 * sp / staff_mm
  local cw, ch = cell and cell.w or 1, cell and cell.h or 1
  local function cols(v) return math.ceil(v / cw) * cw end
  local function rows(v) return math.ceil(v / ch) * ch end
  return {
    width = cols(size[1] * px),
    height = rows(size[2] * px),
    margin = cols(look.page_margin * px),
    header = rows(look.page_header * sp),
    gap = rows(P.GAP),
    staff_mm = staff_mm,
    key = table.concat({ sp, cw, ch, paw.opt.notation_sheet, staff_mm }, ":"),
  }
end

--- The largest staff space of the zoom's steps whose page fits `width` px.
function P.space_for(width, staff_mm)
  local best = engrave.STEPS[1]
  for _, s in ipairs(engrave.STEPS) do
    if P.geometry(s, nil, staff_mm).width + 2 * P.GAP <= width then best = s end
  end
  return best
end

--- What heads the score: the project's title (its `meta.title`, else its
--- name, else the clip's) and composer (`meta.composer`).
function P.heading(clip_name)
  local p = api.project_get()
  local meta = type(p.meta) == "table" and p.meta or {}
  local named = p.name and p.name ~= "" and p.name ~= "untitled" and p.name
  local title = meta.title or named or clip_name or ""
  return tostring(title), tostring(meta.composer or "")
end

--- The systems of a layout on pages `geo` across a view `width` px wide,
--- centred: `engrave.systems`' result, with `pages` and `page_x`.
function P.systems(layout, st, geo, width, cache)
  local cw = st.whole and st.cell.w or 1
  local x = max(0, floor((width - geo.width) / 2 / cw) * cw)
  local eng = engrave.systems(layout, st, {
    x = x + geo.margin,
    width = x + geo.width - geo.margin,
    top = geo.gap,
    cache = cache,
    page = { height = geo.height, margin = geo.margin, header = geo.header, gap = geo.gap },
  })
  eng.page_x, eng.geometry = x, geo
  return eng
end

--- How much of the room of its page the tallest system takes (over 1: it
--- does not fit).
local function fullest(eng)
  local geo, most = eng.geometry, 0
  for i, sys in ipairs(eng.systems) do
    most = max(most, sys.height / (geo.height - 2 * geo.margin - (i == 1 and geo.header or 0)))
  end
  return most
end

--- The largest staff, in millimetres, that makes each system of a layout
--- fit on its page, with one size for the whole score, and the pages laid
--- with it (`P.systems`). The size goes down from `staff_size` in steps to
--- `smallest_staff_size`. The third value is false when a system does not
--- fit at that size either.
function P.fitted(layout, st)
  local mm = look.staff_size
  while true do
    local geo = P.geometry(st.sp, nil, mm)
    geo.gap = 0
    local eng = P.systems(layout, st, geo, geo.width)
    local full = fullest(eng)
    if full <= 1 then return mm, eng, true end
    if mm <= look.smallest_staff_size then return mm, eng, false end
    local step = look.staff_size_step
    mm = max(look.smallest_staff_size, min(mm - step, floor(mm / full / step) * step))
  end
end

local plain
local function print_style()
  plain = plain
    or engrave.style({
      space = 10,
      cell = { w = 1, h = 1 },
      ink = "#000000",
      paper = "#ffffff",
      accent = "#000000",
      whole_cells = false,
    })
  return plain
end

--- The size last fitted, and the staves and the sheet it is for.
local last = {}
local function fit_key(layout)
  return table.concat({ paw.opt.notation_sheet, #layout.staves, table.concat(layout.parts or {}, ",") }, ":")
end

--- The staff's height in millimetres that the page view shows a layout
--- with. It is fitted once for a score and a sheet, not after each edit:
--- `P.outgrown` says when an edit needs a smaller one. A few staves
--- always fit.
function P.staff_size(layout)
  if #layout.staves <= P.ALWAYS_FIT then return look.staff_size end
  local key = fit_key(layout)
  if last.key ~= key then last = { key = key, mm = (P.fitted(layout, print_style())) } end
  return last.mm
end

local measured = setmetatable({}, { __mode = "k" })
--- Whether a system of pages laid with `P.staff_size` is taller than its
--- page now, and a smaller staff can help: the size is then fitted again,
--- once for a layout.
function P.outgrown(layout, eng)
  local can_help = last.mm and eng.geometry.staff_mm > look.smallest_staff_size
  if not can_help or measured[layout] or fullest(eng) <= 1 then return false end
  measured[layout], last = true, {}
  return true
end

--- The page view's words for a staff that is smaller than `staff_size`.
function P.small_staff(layout)
  local mm = P.staff_size(layout)
  return mm < look.staff_size and string.format("  ·  staff %g mm", mm) or ""
end

--- What a writer of pages says when the staff is not `staff_size` high, or
--- when a system does not fit on the sheet.
local function size_note(layout, mm, fits)
  local staves = #layout.staves
  if not fits then
    local paper = paw.opt.notation_sheet == "a3" and "print fewer parts, or two on a staff with :staff.condense"
      or "use larger paper with :set notation_sheet=a3, or print fewer parts"
    return string.format("a system of %d staves is taller than the page with a staff of %g mm: %s", staves, mm, paper),
      true
  end
  if mm < look.staff_size then
    return string.format("the staff is %g mm high, so that a system of %d staves fits on the page", mm, staves), false
  end
end

--- The paper of the pages from `first` to `last` into drawing ops, moved
--- by `dx, dy`: each sheet, the title and composer on the first, the
--- number on the others.
function P.paper(out, eng, dx, dy, opts)
  local st, geo = eng.style, eng.geometry
  local s = st.sp
  local title, composer = opts.title or "", opts.composer or ""
  for i, page in ipairs(eng.pages) do
    if not opts.only or opts.only == i then
      local x, y = eng.page_x + dx, page.y + dy
      local height = opts.heights and opts.heights[i] or geo.height
      if opts.shadow then out[#out + 1] = { "r", x + 3, y + 3, geo.width, height, "#00000040", "", 1, 0 } end
      out[#out + 1] = { "r", x, y, geo.width, height, st.paper, "", 1, 0 }
      if i == 1 then
        out[#out + 1] = {
          "t",
          x + geo.width / 2,
          y + geo.margin,
          title,
          st.ink,
          round(look.title_size * s),
          1,
          "center",
          geo.width - 2 * geo.margin,
        }
        if composer ~= "" then
          out[#out + 1] = {
            "t",
            x + geo.width - geo.margin,
            y + geo.margin + round(4.2 * s),
            composer,
            st.ink,
            round(look.composer_size * s),
            0,
            "right",
            geo.width / 2,
          }
        end
        -- A part names its instrument at the top left, as parts are printed.
        if opts.part and opts.part ~= "" then
          out[#out + 1] = {
            "t",
            x + geo.margin,
            y + geo.margin + round(4.2 * s),
            opts.part,
            st.ink,
            round(look.part_name_size * s),
            1,
            "left",
            geo.width / 2,
          }
        end
      else
        -- Even pages' numbers at the left, odd ones' at the right.
        local right = i % 2 == 1
        out[#out + 1] = {
          "t",
          right and x + geo.width - geo.margin or x + geo.margin,
          y + round(geo.margin / 2),
          tostring(i),
          st.ink,
          round(look.page_number_size * s),
          0,
          right and "right" or "left",
          100,
        }
      end
    end
  end
end

--- Every system's ink at its place, into drawing ops moved by `dx, dy`
--- (`only`: the systems of one page).
function P.music(out, eng, layout, dx, dy, only)
  local st = eng.style
  local cache = eng.cache or { generation = 0 }
  for _, sys in ipairs(eng.systems) do
    if not only or sys.page == only then
      for _, placed in ipairs(sys.measures) do
        engrave.place(engrave.measure(cache, st, layout, sys, placed).ops, out, placed.x + dx, sys.y + dy)
      end
      local prefix, spans = engrave.system_ink(st, layout, sys, eng)
      engrave.place(spans.ops, out, dx, sys.y + dy)
      engrave.place(prefix.ops, out, dx, sys.y + dy)
    end
  end
end

--- Write a layout's pages to `path` as "pdf" (every page), "svg" (a file
--- for each page, numbered after the first) or "png" (the first page): on
--- white paper in black, on the sheet `notation_sheet`, with the staff of
--- `P.fitted`. The last page ends under its last system instead of at the
--- foot of the sheet. `heading`: `title`, `composer`, and `part` (a part's
--- instrument). Returns the files written, the number of pages, and what
--- to tell the user about the size of the staff: `{ text, warn }`, or nil.
function P.export(layout, path, format, heading)
  local mm, eng, fits = P.fitted(layout, print_style())
  last = { key = fit_key(layout), mm = mm }
  local geo = eng.geometry
  local pages = {}
  for i, page in ipairs(eng.pages) do
    local height = geo.height
    if i == #eng.pages and #page.systems > 0 then height = math.min(height, page.at - page.y + geo.margin) end
    local ops = {}
    P.paper(
      ops,
      eng,
      0,
      -page.y,
      { only = i, title = heading.title, composer = heading.composer, part = heading.part, heights = { [i] = height } }
    )
    P.music(ops, eng, layout, 0, -page.y, i)
    pages[i] = { ops = ops, width = geo.width, height = height }
  end
  local size = P.SIZES[paw.opt.notation_sheet] or P.SIZES.a4
  -- Points to a pixel: the sheet's width in points over its width in pixels.
  local scale = size[1] / 25.4 * 72 / geo.width
  local written = {}
  if format == "pdf" then
    api.canvas_export(path, "pdf", pages, scale)
    written[1] = path
  else
    for i, page in ipairs(pages) do
      if format == "png" and i > 1 then break end
      local file = i == 1 and path or path:gsub("(%.%w+)$", "-" .. i .. "%1")
      api.canvas_export(file, format, { page })
      written[#written + 1] = file
    end
  end
  local text, warn = size_note(layout, mm, fits)
  return written, #pages, text and { text = text, warn = warn }
end

--- What was written where, and how many pages, as a message; with what
--- `P.export` tells about the staff.
function P.wrote(what, files, pages, note)
  local text = "wrote "
    .. what
    .. " to "
    .. table.concat(files, ", ")
    .. ", "
    .. pages
    .. (pages == 1 and " page" or " pages")
  if note then text = text .. "; " .. note.text end
  return text, note and note.warn and "warn" or nil
end

return P
