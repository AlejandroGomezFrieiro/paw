-- The page view and printed pages: systems laid on sheets of paper with
-- margins, the title and composer at the head of the first, page numbers
-- on the others (Dorico's Engrave and Print modes, in a small way). `zp`
-- shows the score so, `:notation.export score.pdf` (or `.svg`) writes it.
-- The paper and all sizes come from the style (`notation.style`).
--
-- A page's size is kept in staff spaces: an A4 sheet with a staff 7 mm
-- high (Gould's size for most parts) is 120 spaces wide, so the page
-- scales with the staff, and on the screen the staff space is the largest
-- whose page fits the width (unless zoomed). When a system of the score is
-- taller than the page, its staves first move together
-- (`engrave.systems`), and then the staff of the whole score gets smaller
-- (`P.fitted`): no staff is cut.
--
-- The pages are laid out once, in a style of their own (`P.plan`): the
-- export draws them, and the page view follows them in the pixels and
-- cells of the screen, so both have the same systems on the same pages.
local api = paw.api
local engrave = require("notation.engrave")
local style = require("notation.style")
local texts = require("notation.texts")

local ceil, floor, max, min, round =
  math.ceil, math.floor, math.max, math.min, function(v) return math.floor(v + 0.5) end

local P = {}

--- How long edits rest before the page view tries a larger staff again,
--- in milliseconds.
P.REST = 400
--- The steps from one height of the staff to the next that is tried, and
--- the least height, in millimetres. The least one holds a system of more
--- than a hundred staves on A4.
P.STEP, P.LEAST = 0.1, 1
--- Between pages on the screen, in pixels.
P.GAP = 16

paw.option.define("notation_paper", "white") -- the page view's paper: "white", or "theme" for the theme's colours

--- The style of what a layout shows: a printed part has its own.
local function look_of(layout) return style.look(layout.look_of) end
P.look_of = look_of

--- The room over the first page's music, in staff spaces: `page-header`, or
--- what the texts at its head take.
local function header(look, part)
  local _, height = texts.block(look, texts.of("title", part))
  return max(look.page_header, height)
end

--- The pages' geometry for a layout in a staff space `sp` in px (and a
--- cell, for whole cells), with a staff `staff_mm` high on the paper of its
--- style, or on `paper`: `width`, `height`, `margin`, `header` (more room
--- above the first page's music, for its texts), `gap`.
function P.geometry(layout, sp, cell, staff_mm, paper)
  local look = look_of(layout)
  paper = paper or look.paper
  local size, head = style.PAPERS[paper], header(look, layout.part_name)
  local px = 4 * sp / staff_mm
  local cw, ch = cell and cell.w or 1, cell and cell.h or 1
  local function cols(v) return ceil(v / cw) * cw end
  local function rows(v) return ceil(v / ch) * ch end
  return {
    width = cols(size.width * px),
    height = rows(size.height * px),
    margin = cols(look.page_margin * px),
    header = rows(head * sp),
    gap = rows(P.GAP),
    staff_mm = staff_mm,
    paper = paper,
    key = table.concat({ sp, cw, ch, paper, staff_mm, head, look.stamp }, ":"),
  }
end

--- The largest staff space of the zoom's steps whose page fits `width` px.
function P.space_for(layout, width)
  local best, mm = engrave.STEPS[1], P.staff_size(layout)
  for _, s in ipairs(engrave.STEPS) do
    if P.geometry(layout, s, nil, mm).width + 2 * P.GAP <= width then best = s end
  end
  return best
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

--- The style of printed pages for each look, a staff space of ten pixels.
local printed = setmetatable({}, { __mode = "k" })
local function print_style(look)
  printed[look] = printed[look]
    or engrave.style({
      space = 10,
      cell = { w = 1, h = 1 },
      ink = "#000000",
      paper = "#ffffff",
      accent = "#000000",
      whole_cells = false,
      printed = true,
      look = look,
    })
  return printed[look]
end

--- The pages of a layout with a staff `mm` high on `paper` (the style's,
--- if not given), and nothing when a system is taller than its page with
--- its staves as close as they go, and how many times the room of the page
--- it takes. `pause` is called between systems.
local function lay(layout, mm, paper, cache, pause)
  local st = print_style(look_of(layout))
  local geo = P.geometry(layout, st.sp, nil, mm, paper)
  geo.gap = 0
  local full = 0
  local function too_tall(sys, i)
    if pause then pause() end
    full = (sys.height + (i == 1 and geo.header or 0)) / (geo.height - 2 * geo.margin)
    return full > 1 and mm > P.LEAST
  end
  return P.systems(layout, st, geo, geo.width, { cache = cache, watch = too_tall }), full
end

--- The height of a staff that a style asks for, in millimetres.
local function asked_size(look) return look.staff_size == "auto" and style.STANDARD or look.staff_size end

--- The pages of a layout with the largest staff that makes each system fit
--- on its page, one size for the whole score, from the size that the style
--- asks for down in steps of `STEP`. `paper` is the style's, if not given.
--- The size is `geometry.staff_mm` of the result.
function P.fitted(layout, paper, pause)
  local mm = asked_size(look_of(layout))
  while true do
    local eng, full = lay(layout, mm, paper, { generation = 0 }, pause)
    if eng then return eng end
    mm = max(P.LEAST, min(mm - P.STEP, floor(mm / full / P.STEP) * P.STEP))
  end
end

--- The pages kept: of which `layout` (and its `key`), the result `eng`,
--- and whether its staff is the largest that fits (`settled`). `coming`
--- names the look whose pages are laid now, between two keys.
local kept = {}

--- Try a larger staff when the edits rest, a system between two keys, and
--- show the pages again if one fits.
local function settle_later()
  local from, eng = kept.eng, nil
  local work = coroutine.wrap(function()
    eng = P.fitted(kept.layout, nil, coroutine.yield)
    return true
  end)
  paw.slices("notation.pages", function()
    if kept.eng ~= from then return true end
    if not work() then return false end
    kept.settled = true
    if eng.geometry.key ~= from.geometry.key then
      kept.eng = eng
      api.ui_redraw()
    end
    return true
  end, { after = P.REST })
end

--- What the pages that are kept depend on, besides the music.
local function pages_key(layout)
  local look = look_of(layout)
  return table.concat({
    look.stamp,
    header(look, layout.part_name),
    #layout.staves,
    table.concat(layout.parts or {}, ","),
  }, ":")
end

--- Whether two layouts have the same staves and the same number of bars, so
--- that the pages of one can stand for those of the other.
local function same_bars(a, b)
  return a ~= nil
    and #a.measures == #b.measures
    and #a.staves == #b.staves
    and a.part_name == b.part_name
    and table.concat(a.parts or {}, ",") == table.concat(b.parts or {}, ",")
end

--- Lay the pages of a layout in a new look, a system between two keys, and
--- show them when they are ready.
local function lay_later(layout, key)
  if kept.coming == key and kept.coming_layout == layout then return end
  kept.coming, kept.coming_layout = key, layout
  local from, eng = kept, nil
  local work = coroutine.wrap(function()
    eng = P.fitted(layout, nil, coroutine.yield)
    return true
  end)
  paw.slices("notation.pages", function()
    if kept ~= from then return true end
    if not work() then return false end
    kept = { layout = layout, key = key, eng = eng, settled = true }
    api.ui_redraw()
    return true
  end)
end

--- The pages of a layout as they are printed. An edit keeps the size of
--- the staff, so that only what it changed is engraved again. The staff
--- gets smaller at once when a system does not fit, and larger when the
--- edits rest. A change of the look shows the pages before until the new
--- ones are ready. With `settled`, the staff is the largest that fits now.
function P.plan(layout, settled)
  local look, key = look_of(layout), pages_key(layout)
  if kept.layout == layout and kept.key == key and (kept.settled or not settled) then return kept.eng end
  if not settled and kept.key ~= key and same_bars(kept.layout, layout) then
    lay_later(layout, key)
    return kept.eng
  end
  local eng
  if kept.key == key and not settled then
    local cache = kept.eng.cache
    cache.generation = cache.generation + 1
    engrave.sweep(cache)
    eng = lay(layout, kept.eng.geometry.staff_mm, nil, cache)
  end
  local largest = not eng or eng.geometry.staff_mm == asked_size(look)
  eng = eng or P.fitted(layout)
  if settled and kept.layout ~= layout then return eng end
  kept = { layout = layout, key = key, eng = eng, settled = largest }
  if not largest then settle_later() end
  return eng
end

--- The staff's height in millimetres that a layout is shown and printed
--- with.
function P.staff_size(layout) return P.plan(layout).geometry.staff_mm end

--- The page view's words for the paper, the height of the staff and the
--- face of the letters. With `later`, an edit lays no page: the size is the
--- one before until the edits rest.
function P.size_text(layout, later)
  local eng
  if later and kept.key == pages_key(layout) then
    eng = kept.eng
    if kept.layout ~= layout then
      paw.slices("notation.size", function()
        if P.plan(layout) ~= eng then api.ui_redraw() end
        return true
      end, { after = P.REST })
    end
  end
  local geo = (eng or P.plan(layout)).geometry
  return string.format("%s, staff %g mm, %s", style.PAPERS[geo.paper].name, geo.staff_mm, look_of(layout).text_face)
end

--- The smallest paper, taller than the style's, on which the staff of a
--- layout is not too small to read.
local function larger_paper(layout, look)
  local papers, best = style.PAPERS, nil
  for name, paper in pairs(papers) do
    if
      paper.height > papers[look.paper].height
      and (not best or paper.height < papers[best].height)
      and P.fitted(layout, name).geometry.staff_mm >= look.smallest_staff_size
    then
      best = name
    end
  end
  return best
end

--- What a writer of pages says when the staff is smaller than the style
--- asks for, and whether it is a warning: the staff is too small to read.
local function size_note(layout, eng)
  local look = look_of(layout)
  local staves, mm = #layout.staves, eng.geometry.staff_mm
  if mm >= asked_size(look) then return nil end
  local note = string.format("the staff is %g mm high, so that a system of %d staves fits on the page", mm, staves)
  if mm >= look.smallest_staff_size then return note, false end
  local paper = larger_paper(layout, look)
  return note
    .. ", and it is too small to read. "
    .. (paper and "Use larger paper with :" .. (layout.look_of and "staff" or "score") .. ".style paper=" .. paper .. ", or put" or "Put")
    .. " two players on a staff with :staff.condense, or print the parts with :staff.export parts.pdf all",
    true
end

--- The paper of the pages into drawing ops, moved by `dx, dy`: each sheet,
--- the texts at the head and the foot of the first, the number on the
--- others. `opts`: `heading` (`notation.texts`), `shadow`, `only` (one
--- page) and `heights` (of each page).
function P.paper(out, eng, dx, dy, opts)
  local st, geo = eng.style, eng.geometry
  local s, look, letters, heading = st.sp, st.look, st.letters, opts.heading
  local room = geo.width - 2 * geo.margin
  for i, page in ipairs(eng.pages) do
    if not opts.only or opts.only == i then
      local x, y = eng.page_x + dx, page.y + dy
      local height = opts.heights and opts.heights[i] or geo.height
      local places = { left = x + geo.margin, center = x + geo.width / 2, right = x + geo.width - geo.margin }
      --- A line of text that gets smaller when it is wider than `most`.
      local function put(text, at, size, how, align, most)
        local wide = engrave.text_width(text, size, how)
        out[#out + 1] =
          engrave.text_op(places[align], at, text, st.ink, size * min(1, most / wide), how, align, most + 1)
      end
      if opts.shadow then out[#out + 1] = { "r", x + 3, y + 3, geo.width, height, "#00000040", "", 1, 0 } end
      out[#out + 1] = { "r", x, y, geo.width, height, st.paper, "", 1, 0 }
      if i == 1 then
        for _, line in ipairs((texts.block(look, heading))) do
          put(
            line.text,
            y + geo.margin + round(line.at * s),
            round(line.size * s),
            letters[line.letters:gsub("-", "_")],
            line.align,
            line.align == "center" and room or room / 2 - s
          )
        end
        if heading.copyright then
          local size = round(look.copyright_size * s)
          put(heading.copyright, y + height - round(geo.margin / 2) - size, size, letters.roman, "center", room)
        end
      else
        -- Even pages' numbers at the left, odd ones' at the right.
        local size = round(look.page_number_size * s)
        put(tostring(i), y + round(geo.margin / 2), size, letters.roman, i % 2 == 1 and "right" or "left", room)
        local name = heading.part or heading.title
        if name and name ~= "" then put(name, y + round(geo.margin / 2), size, letters.italic, "center", room / 2) end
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

--- Write a layout's pages to `path` as "pdf" (one file) or as "svg" or
--- "png" (a file for each page, numbered after the first): on white paper
--- in black, as `P.plan` lays them. A picture of the last page ends under
--- its last system instead of at the foot of the sheet. `heading` is
--- `texts.of(...)`. Returns the files written, the number of pages, and
--- what to tell the user about the size of the staff: `{ text, warn }`, or
--- nil.
function P.export(layout, path, format, heading)
  local eng = P.plan(layout, true)
  local geo = eng.geometry
  local pages = {}
  for i, page in ipairs(eng.pages) do
    local height = geo.height
    if i == #eng.pages and #page.systems > 0 and format ~= "pdf" then
      height = min(height, page.at - page.y + geo.margin)
    end
    local ops = {}
    P.paper(ops, eng, 0, -page.y, { only = i, heading = heading, heights = { [i] = height } })
    P.music(ops, eng, layout, 0, -page.y, i)
    pages[i] = { ops = ops, width = geo.width, height = height }
  end
  -- Points to a pixel: the sheet's width in points over its width in pixels.
  local scale = style.PAPERS[geo.paper].width / 25.4 * 72 / geo.width
  local written = {}
  if format == "pdf" then
    api.canvas_export(path, "pdf", pages, scale)
    written[1] = path
  else
    for i, page in ipairs(pages) do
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
    .. (#files > 3 and files[1] .. " to " .. files[#files]:match("[^/]*$") or table.concat(files, ", "))
    .. ", "
    .. pages
    .. (pages == 1 and " page" or " pages")
  if note then text = text .. "; " .. note.text end
  return text, note and note.warn and "warn" or nil
end

return P
