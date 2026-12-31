-- Where the marks of a clip are when the clip is edited. What the notation
-- keeps with a clip (`meta.notation`) has its times in beats of the clip,
-- and the manifest of the extension says which (`meta`). The core then moves
-- them with the notes at each cut, join, trim and move of the clip, also when
-- this extension is not loaded.
--
-- A mark keeps its true place when a cut leaves its start in the clip
-- before: the place is then below 0. The page shows it at the start of the
-- first bar, with its true place in `past`.
--
-- A tuplet also keeps where it was when its notes were written, in `from` and
-- `len`: the notes keep their written places of that time (`notation.places`).
--
--   times.own(c)         what the page of a clip shows
--   times.put(c, after)  what to keep after an edit of that
--
-- Written in Teal (paw/lang.tl): paw compiles it as it loads.

local type types = require("paw.types")

--- An item of a list of the notation: a mark, a bar, a slur.
local record Item
  at: number
  from: number
  to: number
end

--- The lists of `meta.notation` that have times.
local record Lists
  marks: {Item}
  bars: {Item}
  slurs: {Item}
  tuplets: {Tuplet}
  layout: Layout

  --- A tuplet: where it is now, and where it was when it was written.
  record Tuplet
    start: number
    length: number
    from: number
    len: number
  end

  record Layout
    breaks: {Item}
  end
end

local record M
end

local NEAR = 1e-6

--- How many clips the last shown data is kept of: those of a large score.
local SHOWN_KEPT = 256

--- What the notation keeps with a clip, at its true places.
function M.kept(c: types.Clip): types.Meta
  local own = c and c.meta and (c.meta as {string: types.Meta}).notation
  return type(own) == "table" and own or {}
end

--- The beats of a clip that its page shows: the bars that it plays in.
function M.page(c: types.Clip): number, number
  local finish = c.start + c.length
  return paw.time.bar_floor(c.start) - c.start, paw.time.bar_ceil(finish) - c.start
end

--- Whether the page of a clip shows each item of a list as it is.
local function inside(list: {Item}, from: number, to: number): boolean
  for _, item in ipairs(list or {}) do
    local at = item.at or item.from
    if at and (at < math.max(from, -NEAR) or at > to + NEAR or (item.to or at) > to - NEAR) then
      return false
    end
  end
  return true
end

--- Whether the page of a clip shows each tuplet of a list as it is.
local function holds_all(list: {Lists.Tuplet}, from: number, to: number): boolean
  for _, item in ipairs(list or {}) do
    if item.start < math.max(from, -NEAR) or item.start + item.length > to + NEAR then
      return false
    end
  end
  return true
end

--- Whether two values are the same all through.
local function same<T>(a: T, b: T): boolean
  if a == b then
    return true
  end
  if type(a) ~= "table" or type(b) ~= "table" then
    return false
  end
  local mine, other = a as {string: string}, b as {string: string}
  for k, v in pairs(mine) do
    if not same(v, other[k]) then
      return false
    end
  end
  for k in pairs(other) do
    if mine[k] == nil then
      return false
    end
  end
  return true
end

--- What the page of a clip showed last, of what the notation kept with it then.
local record Shown
  kept: types.Meta
  from: number
  to: number
  own: types.Meta
end

local shown_of: {integer: Shown} = {}
local shown_count = 0

--- What the page of a clip shows of what the notation keeps with it. The
--- caller must not change it.
function M.own(c: types.Clip): types.Meta
  local kept = M.kept(c)
  local lists = kept as Lists
  local from, to = M.page(c)
  local whole = inside(lists.marks, from, to)
    and inside(lists.bars, from, to)
    and inside(lists.slurs, from, to)
    and inside(lists.layout and lists.layout.breaks, from, to)
    and holds_all(lists.tuplets, from, to)
  if whole then
    return kept
  end
  local last = shown_of[c.id]
  if last and last.from == from and last.to == to and same(last.kept, kept) then
    return last.own
  end
  if not last then
    if shown_count >= SHOWN_KEPT then
      shown_of, shown_count = {}, 0
    end
    shown_count = shown_count + 1
  end
  local own = paw.api.meta_shown("notation", kept, from, to) or kept
  shown_of[c.id] = {kept = paw.util.copy(kept), from = from, to = to, own = own}
  return own
end

--- The tuplets of a list, each with the place where its notes are written
--- now, if it has none.
function M.stamped(tuplets: {Lists.Tuplet}): {Lists.Tuplet}
  local out: {Lists.Tuplet} = {}
  for i, tp in ipairs(tuplets) do
    local new = paw.util.copy(tp)
    if not new.from then
      new.from, new.len = new.start, new.length
    end
    out[i] = new
  end
  return out
end

--- What to keep with a clip after an edit made `after` of what its page
--- shows.
function M.put(c: types.Clip, after: types.Meta): types.Meta
  local from, to = M.page(c)
  local lists = after as Lists
  if lists.tuplets then
    after = paw.util.merge(after, {tuplets = M.stamped(lists.tuplets)})
  end
  return paw.api.meta_put_back("notation", M.kept(c), after, from, to)
end

return M
