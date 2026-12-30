--- Where systems break: measures into lines of a width, balanced over the
--- whole score rather than filled one line at a time (a total fit, in the
--- manner of Knuth and Plass), with the breaks a score asks for.
---
--- Each line is as wide as the page, but the last. What a line costs grows
--- with the square of how far its measures are stretched beyond their own
--- widths, or squeezed below them, so the room is shared out evenly: three
--- lines a little loose cost less than two tight ones and one loose. A line
--- that even its least widths do not fit costs a great deal, and so does
--- one stretched beyond `STRETCH`. The last line is free while it fills at
--- least `LONELY` of the width. A line of one bar costs more than its
--- stretch: it is left only where the bar needs the room.
---
--- What a score asks for (`notation.doc`'s `layout`, by measure id): a break
--- before a measure (`zs`), a measure kept on the line before (`zj`), and a
--- fixed number of measures to a line (`:notation.bars-per-system`).

--- What lines must keep to. `least[i]` is the width of measure `i` with
--- its notes as close as they go, `breaks[i]` starts a line at `i`,
--- `joins[i]` starts none there, `per` is how many measures a line has (the
--- last one has fewer), and `rests[i]` is a good place to end a line: a
--- part breaks after its rests, where a page can turn. `pause` is called
--- where the work can stop.
local record Rules
  least: {number}
  breaks: {integer: boolean}
  joins: {integer: boolean}
  per: integer
  rests: {integer: boolean}
  pause: function()
end

local record M
  type Rules = Rules
  --- The most a line is stretched without great cost: its measures twice
  --- their own width.
  STRETCH: number
  --- How much of the width the last line fills before it costs anything.
  LONELY: number
  --- What a line of one bar costs: as much as a line stretched by three
  --- quarters of its width.
  ALONE: number
  --- What a line costs whose measures are at their least widths.
  TIGHT: number
  --- What a line that ends at a good place costs, of what it would.
  RESTS: number
end

M.STRETCH, M.LONELY, M.ALONE, M.TIGHT, M.RESTS = 1.0, 0.4, 60, 9, 0.6

local max = math.max

--- What a line costs whose measures are `own` wide, `least` at their
--- least, in a `room`.
local function weight(own: number, least: number, room: number, count: integer, last: boolean): number
  if least > room then
    return 1e6 * (1 + (least - room) / max(1, room)) * count
  end
  if own > room then
    local tight = (own - room) / (own - least)
    return M.TIGHT * tight * tight
  end
  if last then
    return 0
  end
  local stretch = (room - own) / max(1, own)
  return 100 * stretch * stretch + (stretch > M.STRETCH and 1e5 * (stretch - M.STRETCH) or 0)
end

--- The first measure of each line. `widths[i]` is each measure's own width,
--- `prefix(i)` the width of what starts a line at measure `i` (clef, key,
--- time), `width` the line's.
function M.lines(widths: {number}, prefix: function(first: integer): number, width: number, rules?: Rules): {integer}
  rules = rules or {}
  local n = #widths
  if n == 0 then
    return {}
  end
  local breaks, joins: {integer: boolean}, {integer: boolean} = rules.breaks or {}, rules.joins or {}
  local per, leasts = rules.per or 0, rules.least or widths
  -- `best[i]`: the least cost of lines over measures 1 .. i - 1 with a line
  -- starting at `i`.
  local best, from: {integer: number}, {integer: integer} = {[1] = 0}, {}
  for i = 1, n do
    if rules.pause then
      rules.pause()
    end
    local base = best[i]
    if base and (i == 1 or not joins[i]) then
      local room = width - prefix(i)
      local own, least = 0.0, 0.0
      for j = i, n do
        own, least = own + widths[j], least + leasts[j]
        local count, last = j - i + 1, j == n
        -- A line wider than twice the width is not worth weighing, unless
        -- the score asks for so many measures to a line.
        if count > 1 and least > 2 * width - prefix(i) and per <= 0 then
          break
        end
        if per > 0 and count > per then
          break
        end
        local cost = weight(own, least, room, count, last)
        local fill = (width - room + own) / width
        if last and fill < M.LONELY then
          cost = cost + 1e4 * (M.LONELY - fill) / M.LONELY
        end
        if count == 1 and n > 1 then
          cost = cost + M.ALONE
        end
        if rules.rests and rules.rests[j] and not last then
          cost = cost * M.RESTS
        end
        cost = cost + 1
        if per > 0 and count < per and not last and not breaks[j + 1] then
          cost = cost + 1e8
        end
        if not best[j + 1] or base + cost < best[j + 1] then
          best[j + 1], from[j + 1] = base + cost, i
        end
        -- A line never runs over a break the score asks for.
        if breaks[j + 1] then
          break
        end
      end
    end
  end
  local starts, at: {integer}, integer = {}, n + 1
  if not best[at] then
    -- Nothing fits the constraints (a join on the first measure of every
    -- way): one line each, as the measures come.
    for i = 1, n do
      starts[i] = i
    end
    return starts
  end
  while at > 1 do
    at = from[at]
    table.insert(starts, 1, at)
  end
  return starts
end

--- The most a line (not the last) of a breaking is stretched: for tests
--- and the curious.
function M.measure(widths: {number}, prefix: function(first: integer): number, width: number, starts: {integer}): number
  local worst = 0.0
  for k = 1, #starts - 1 do
    local own = 0.0
    for q = starts[k], starts[k + 1] - 1 do
      own = own + widths[q]
    end
    worst = max(worst, (width - prefix(starts[k]) - own) / max(1, own))
  end
  return worst
end

return M
