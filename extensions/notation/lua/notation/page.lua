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
local later = require("notation.later")
local letters = require("notation.letters")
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

--- The lines at the head of the first page and their height, in staff
--- spaces, for a page whose texts have a width of `room`.
local function heading_lines(look, heading, room) return texts.block(look, heading, room, engrave.words_measure(look)) end

--- The pages' geometry for a layout in a staff space `sp` in px (and a
--- cell, for whole cells), with a staff `staff_mm` high on the paper of its
--- style, or on `paper`: `width`, `height`, `margin`, `header` (more room
--- above the first page's music, for its texts), `gap`.
function P.geometry(layout, sp, cell, staff_mm, paper)
  local look = look_of(layout)
  paper = paper or look.paper
  local size = style.PAPERS[paper]
  local px = 4 * sp / staff_mm
  local room = (size.width - 2 * look.page_margin) * 4 / staff_mm
  local _, height = heading_lines(look, texts.of("title", layout.part_name), room)
  local head = max(look.page_header, height)
  local cw, ch = cell and cell.w or 1, cell and cell.h or 1
  local function cols(v) return ceil(v / cw) * cw end
  local function rows(v) return ceil(v / ch) * ch end
  return {
    width = cols(size.width * px),
    height = rows(size.height * px),
    margin = cols(look.page_margin * px),
    header = rows(head * sp),
    gap = rows(P.GAP),
    room = room,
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
--- have its `cache`, `plan`, `watch`, `first` and `pause`.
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
    first = o.first,
    pause = o.pause,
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
--- its staves as close as they go, and a bar of that system. `pause` is
--- called where the work can stop. The system of the bar `first` is laid
--- before the others.
local function lay(layout, mm, paper, cache, pause, first)
  local st = print_style(look_of(layout))
  local geo = P.geometry(layout, st.sp, nil, mm, paper)
  geo.gap = 0
  local function too_tall(sys, i)
    first = sys.first + floor(#sys.measures / 2)
    return sys.height + (i == 1 and geo.header or 0) > geo.height - 2 * geo.margin and mm > P.LEAST
  end
  return P.systems(layout, st, geo, geo.width, { cache = cache, watch = too_tall, pause = pause, first = first }), first
end

--- The ink of the staves on printed pages, kept while the options that
--- change how a note is drawn stay the same: each size of a staff uses it.
local inks = {}
local function ink_cache(look)
  local key = print_style(look).ink_key
  if inks.key ~= key then inks = { key = key, generation = 0 } end
  inks.generation = inks.generation + 1
  engrave.sweep(inks)
  return inks
end

--- The height of a staff that a style asks for, in millimetres.
local function asked_size(look) return look.staff_size == "auto" and style.STANDARD or look.staff_size end

--- The height of a staff, in millimetres, that makes the page of a layout
--- as tall as a system with its staves as close as they go and nothing
--- outside them. No larger staff fits.
local function largest_size(layout, paper)
  local look = look_of(layout)
  local spaces = look.system_top + (#layout.staves - 1) * (4 + look.tight_staff_distance) + 4 + look.system_foot
  return (style.PAPERS[paper or look.paper].height - 2 * look.page_margin) * 4 / spaces
end

--- The pages of a layout with the largest staff that makes each system fit
--- on its page, one size for the whole score, from the size that the style
--- asks for down in steps of `STEP`. `paper` is the style's, if not given.
--- Each step is tried, because a smaller staff breaks the lines at other
--- bars, and a system of other bars can be taller. The bars that were too
--- tall are laid first, because they often are again. With `below`, only the
--- sizes under it are tried. The size is `geometry.staff_mm` of the result.
function P.fitted(layout, paper, pause, below)
  local function smaller(size) return max(P.LEAST, (ceil(size / P.STEP - 1e-6) - 1) * P.STEP) end
  local cache = ink_cache(look_of(layout))
  local mm = below and smaller(below) or min(asked_size(look_of(layout)), smaller(largest_size(layout, paper) + P.STEP))
  local eng, first
  while true do
    eng, first = lay(layout, mm, paper, cache, pause, first)
    if eng then return eng end
    mm = smaller(mm)
  end
end

--- The pages kept: of which `layout` (and its `key`), the result `eng`,
--- and whether its staff is the largest that fits (`settled`).
local kept = {}
--- The job that lays pages between two keys (`notation.later`).
local JOB = "notation.pages"

--- What the laid pages of each layout are like, with the `key` of their
--- look, and who waits for those of one layout.
local results = setmetatable({}, { __mode = "k" })
local waits

--- Keep what the pages `eng` of a layout are like, and tell who waits.
local function remember(layout, key, eng)
  local least, most = math.huge, 0
  for _, sys in ipairs(eng.systems) do
    least, most = min(least, #sys.measures), max(most, #sys.measures)
  end
  local result = {
    key = key,
    asked = asked_size(look_of(layout)),
    staff_mm = eng.geometry.staff_mm,
    count = #eng.pages,
    least = least,
    most = most,
  }
  results[layout] = result
  local waited = waits
  if waited and waited.layout == layout and waited.key == key then
    waits = nil
    waited.done(result)
  end
  return result
end

--- Try a larger staff when the edits rest, between two keys, and show the
--- pages again if one fits.
local function settle_later()
  local from = kept.eng
  later.run(JOB, function(pause)
    local eng = P.fitted(kept.layout, nil, pause)
    kept.settled = true
    remember(kept.layout, kept.key, eng)
    if eng.geometry.key ~= from.geometry.key then
      kept.eng = eng
      api.ui_redraw()
    end
  end, P.REST)
end

--- What the pages that are kept depend on, besides the music.
local function pages_key(layout)
  local look, heading = look_of(layout), texts.of("title", layout.part_name)
  local head = {}
  for i, field in ipairs(texts.fields) do
    head[i] = heading[field.name] or ""
  end
  return table.concat({
    look.stamp,
    table.concat(head, "\1"),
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

--- Lay the pages of a layout in a new look between two keys, and show them
--- when they are ready.
local function lay_later(layout, key)
  later.ask(JOB, key .. ":" .. tostring(layout), function(pause)
    local eng = P.fitted(layout, nil, pause)
    kept = { layout = layout, key = key, eng = eng, settled = true }
    remember(layout, key, eng)
    api.ui_redraw()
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
  local eng, before
  if kept.key == key and not settled then
    before = kept.eng.geometry.staff_mm
    eng = lay(layout, before, nil, ink_cache(look)) or P.fitted(layout, nil, nil, before)
  end
  eng = eng or P.fitted(layout)
  local largest = not before or eng.geometry.staff_mm == asked_size(look)
  if settled and kept.layout ~= layout then return eng end
  later.stop(JOB)
  kept = { layout = layout, key = key, eng = eng, settled = largest }
  if largest then remember(layout, key, eng) end
  if not largest then settle_later() end
  return eng
end

--- What the printed pages of a layout are like: `{ staff_mm, count, least,
--- most, asked }`, the height of the staff, how many pages there are, the
--- fewest and the most bars of a line, and the height that the style asks
--- for. With `done`, no key waits: it gets
--- them now or when they are laid between two keys, for the last call only.
function P.result(layout, done)
  local key = pages_key(layout)
  local result = results[layout]
  waits = nil
  if result and result.key == key then
    if done then done(result) end
    return result
  end
  if not done then return remember(layout, key, P.fitted(layout)) end
  waits = { layout = layout, key = key, done = done }
  if not kept.layout or same_bars(kept.layout, layout) then
    lay_later(layout, key)
  else
    later.ask(
      "notation.result",
      key .. ":" .. tostring(layout),
      function(pause) remember(layout, key, P.fitted(layout, nil, pause)) end
    )
  end
end

--- The bars of all staves of a score whose pages a key can lay at once.
local QUICK = 500

--- The `P.result` of a layout that a key can have without a wait: of a long
--- score that is not laid yet, the last one, which can be of the look
--- before, or nil.
function P.known_result(layout)
  if #layout.measures * #layout.staves <= QUICK then return P.result(layout) end
  return results[layout]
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
      local function put(text, at, size, how, align, most)
        out[#out + 1] = engrave.text_op(places[align], at, text, st.ink, size, how, align, most + 1)
      end
      --- A text of the page on lines that end `at`, no wider than `most`.
      local function lines_over(text, at, size, most)
        local lines, scale = texts.wrap(
          text,
          most,
          function(part) return engrave.text_width(part, size, letters.roman) end
        )
        for k, line in ipairs(lines) do
          put(line, at - round((#lines - k + 1) * 1.2 * size * scale), size * scale, letters.roman, "center", most)
        end
      end
      if opts.shadow then out[#out + 1] = { "r", x + 3, y + 3, geo.width, height, "#00000040", "", 1, 0 } end
      out[#out + 1] = { "r", x, y, geo.width, height, st.paper, "", 1, 0 }
      if i == 1 then
        for _, line in ipairs((heading_lines(look, heading, geo.room))) do
          local how = letters[line.letters:gsub("-", "_")]
          put(line.text, y + geo.margin + round(line.at * s), line.size * s, how, line.align, room)
        end
        if heading.copyright then
          lines_over(heading.copyright, y + height - round(geo.margin / 2), look.copyright_size * s, room)
        end
      else
        -- Even pages' numbers at the left, odd ones' at the right.
        local size = round(look.page_number_size * s)
        put(tostring(i), y + round(geo.margin / 2), size, letters.roman, i % 2 == 1 and "right" or "left", room)
        local name = heading.part or heading.title
        if name and name ~= "" then
          -- The first line of a long name says enough here.
          local lines, scale = texts.wrap(
            name,
            0.7 * room,
            function(part) return engrave.text_width(part, size, letters.italic) end
          )
          name = lines[1] .. (lines[2] and " …" or "")
          put(name, y + round(geo.margin / 2), size * scale, letters.italic, "center", room)
        end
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
--- what to tell the user about the size of the staff and the characters
--- that no font has: `{ text, warn }`, or nil.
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
  local all = {}
  for _, page in ipairs(pages) do
    for _, op in ipairs(page.ops) do
      if op[1] == "t" then all[#all + 1] = op end
    end
  end
  local missing = letters.missing(all)
  if missing then
    text, warn = (text and text .. "; " or "") .. letters.words(missing), true
  end
  return written, #pages, text and { text = text, warn = warn }
end

--- What was written where, and how many pages, as a message; with what
--- `P.export` tells about the pages.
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
