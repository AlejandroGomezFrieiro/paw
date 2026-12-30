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
--
-- The pages are laid out once, in a style of their own (`P.plan`): the
-- export draws them, and the page view follows them in the pixels and
-- cells of the screen, so both have the same systems on the same pages.
local api = paw.api
local engrave = require("notation.engrave")
local look = require("notation.look").values

local floor, max, min, round = math.floor, math.max, math.min, function(v) return math.floor(v + 0.5) end

local P = {}

--- Sheets, width and height in millimetres.
P.SIZES = { a4 = { 210, 297 }, letter = { 215.9, 279.4 }, a3 = { 297, 420 } }
--- How long edits rest before the page view tries a larger staff again,
--- in milliseconds.
P.REST = 400
--- Between pages on the screen, in pixels.
P.GAP = 16

paw.option.define("notation_paper", "white") -- the page view's paper: "white", or "theme" for the theme's colours
paw.option.define("notation_sheet", "a4") -- the page view's and the PDF's sheet: "a4", "letter" or "a3"

--- The pages' geometry for a staff space `sp` in px (and a cell, for whole
--- cells), with a staff `staff_mm` high on `sheet` (the option's, if not
--- given): `width`, `height`, `margin`, `header` (more room above the
--- first page's music, for the title), `gap`.
function P.geometry(sp, cell, staff_mm, sheet)
  staff_mm, sheet = staff_mm or look.staff_size, sheet or paw.opt.notation_sheet
  local size = P.SIZES[sheet] or P.SIZES.a4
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
    key = table.concat({ sp, cw, ch, sheet, staff_mm }, ":"),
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
--- centred: `engrave.systems`' result, with `pages` and `page_x`. `o` may
--- have its `cache`, `plan` and `watch`.
function P.systems(layout, st, geo, width, o)
  o = o or {}
  local cw = st.whole and st.cell.w or 1
  local x = max(0, floor((width - geo.width) / 2 / cw) * cw)
  local eng = engrave.systems(layout, st, {
    x = x + geo.margin,
    width = x + geo.width - geo.margin,
    top = geo.gap,
    cache = o.cache,
    plan = o.plan,
    watch = o.watch,
    page = { height = geo.height, margin = geo.margin, header = geo.header, gap = geo.gap },
  })
  if eng then
    eng.page_x, eng.geometry = x, geo
  end
  return eng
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
      printed = true,
    })
  return plain
end

--- The pages of a layout with a staff `mm` high on `sheet`. When a system
--- is taller than its page and a smaller staff can help, nothing, and how
--- many times the room of the page it takes. `pause` is called between
--- systems.
local function lay(layout, mm, sheet, cache, pause)
  local geo = P.geometry(print_style().sp, nil, mm, sheet)
  geo.gap = 0
  local full
  local function too_tall(sys, i)
    if pause then pause() end
    full = sys.height / (geo.height - 2 * geo.margin - (i == 1 and geo.header or 0))
    return full > 1 and mm > look.smallest_staff_size
  end
  return P.systems(layout, print_style(), geo, geo.width, { cache = cache, watch = too_tall }), full
end

--- The pages of a layout with the largest staff that makes each system fit
--- on its page, one size for the whole score: from `staff_size` down in
--- steps to `smallest_staff_size`, where a system can still be too tall
--- (`P.cut`). `sheet` is the option's, if not given. The size is
--- `geometry.staff_mm` of the result.
function P.fitted(layout, sheet, pause)
  local mm, step = look.staff_size, look.staff_size_step
  while true do
    local eng, full = lay(layout, mm, sheet, { generation = 0 }, pause)
    if eng then return eng end
    mm = max(look.smallest_staff_size, min(mm - step, floor(mm / full / step) * step))
  end
end

--- The systems of pages that are taller than the room of their page.
function P.overfull(eng)
  local geo, out = eng.geometry, {}
  for _, sys in ipairs(eng.systems) do
    if sys.y + sys.height > eng.pages[sys.page].y + geo.height - geo.margin + 1 then out[#out + 1] = sys end
  end
  return out
end

--- How many staves of a system the end of its page cuts off, the most of
--- any system.
function P.cut(eng)
  local most = 0
  for _, sys in ipairs(eng.systems) do
    local foot, count = eng.pages[sys.page].y + eng.geometry.height, 0
    for _, top in ipairs(sys.staff_top) do
      if top + 4 * eng.s > foot then count = count + 1 end
    end
    most = max(most, count)
  end
  return most
end

--- The pages kept: of which `layout` (and its `key`), the result `eng`,
--- and whether its staff is the largest that fits (`settled`).
local kept = {}

--- Try a larger staff when the edits rest, in slices between keys, and
--- show the pages again if one fits.
local function settle_later()
  local from, sheet, eng = kept.eng, paw.opt.notation_sheet, nil
  local work = coroutine.wrap(function()
    eng = P.fitted(kept.layout, sheet, coroutine.yield)
    return true
  end)
  paw.slices("notation.pages", function(ms)
    if kept.eng ~= from then return true end
    local deadline = api.real_ms() + ms
    repeat
      if work() then
        local same = eng.geometry.key == from.geometry.key
        kept.settled = true
        if not same then
          kept.eng = eng
          api.ui_redraw()
        end
        return true
      end
    until api.real_ms() >= deadline
    return false
  end, { after = P.REST })
end

--- The pages of a layout as they are printed. An edit keeps the size of
--- the staff, so that only what it changed is engraved again. The staff
--- gets smaller at once when a system does not fit, and larger when the
--- edits rest. With `settled`, the staff is the largest that fits now.
function P.plan(layout, settled)
  local key = table.concat({ paw.opt.notation_sheet, #layout.staves, table.concat(layout.parts or {}, ",") }, ":")
  if kept.layout == layout and kept.key == key and (kept.settled or not settled) then return kept.eng end
  local eng
  if kept.key == key and not settled then
    local cache = kept.eng.cache
    cache.generation = cache.generation + 1
    engrave.sweep(cache)
    eng = lay(layout, kept.eng.geometry.staff_mm, nil, cache)
  end
  local largest = not eng or eng.geometry.staff_mm == look.staff_size
  eng = eng or P.fitted(layout)
  if settled and kept.layout ~= layout then return eng end
  kept = { layout = layout, key = key, eng = eng, settled = largest }
  if not largest then settle_later() end
  return eng
end

--- The staff's height in millimetres that a layout is shown and printed
--- with.
function P.staff_size(layout) return P.plan(layout).geometry.staff_mm end

--- The page view's words for a staff that is smaller than `staff_size`,
--- and for staves that the page cuts off.
function P.small_staff(layout)
  local eng = P.plan(layout)
  local mm, cut = eng.geometry.staff_mm, P.cut(eng)
  if mm >= look.staff_size then return "" end
  return string.format(
    "  ·  staff %g mm%s",
    mm,
    cut > 0 and ", " .. cut .. (cut == 1 and " staff cut" or " staves cut") or ""
  )
end

--- The smallest sheet, taller than the option's, that a layout fits on.
local function sheet_that_fits(layout)
  local now, best = P.SIZES[paw.opt.notation_sheet] or P.SIZES.a4, nil
  for name, size in pairs(P.SIZES) do
    if size[2] > now[2] and (not best or size[2] < P.SIZES[best][2]) and #P.overfull(P.fitted(layout, name)) == 0 then
      best = name
    end
  end
  return best
end

--- What a writer of pages says when the staff is not `staff_size` high, or
--- when a system does not fit on the sheet, and whether it is a warning.
local function size_note(layout, eng)
  local staves, mm = #layout.staves, eng.geometry.staff_mm
  if #P.overfull(eng) > 0 then
    local sheet, cut = sheet_that_fits(layout), P.cut(eng)
    return string.format(
      "%s: a system of %d staves is taller than the page, with a staff of %g mm too. %s",
      cut == 1 and "the lowest staff is cut"
        or cut > 1 and "the lowest " .. cut .. " staves are cut"
        or "the lowest staves are in the margin",
      staves,
      mm,
      (sheet and "Use larger paper with :set notation_sheet=" .. sheet .. ", or put" or "Put")
        .. " two players on a staff with :staff.condense, or print the parts with :staff.export parts.pdf all"
    ),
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
--- white paper in black, on the sheet `notation_sheet`, as `P.plan` lays
--- them. The last page ends under its last system instead of at the
--- foot of the sheet. `heading`: `title`, `composer`, and `part` (a part's
--- instrument). Returns the files written, the number of pages, and what
--- to tell the user about the size of the staff: `{ text, warn }`, or nil.
function P.export(layout, path, format, heading)
  local eng = P.plan(layout, true)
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
  local text, warn = size_note(layout, eng)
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
