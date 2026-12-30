local api = paw.api
local S = require("sections")
local M = {}
local EPS = 1e-9
local INF = math.huge

--- The bars of a time, both counted whole: "bars 77 to 86".
local function bars(from, to) return paw.time.span(from, to) end

--- A length in words, in bars of the meter of each bar from `from` and
--- the beats left: "10 bars", "9 bars and 2 beats".
local function length_words(from, to)
  local whole, at = 0, from
  while at + paw.time.bar(at) <= to + 1e-6 do
    at = at + paw.time.bar(at)
    whole = whole + 1
  end
  local rest = math.floor((to - at) * 1000 + 0.5) / 1000
  local text = paw.util.amount(whole, "bar")
  if rest > 0 then text = text .. " and " .. paw.util.amount(rest, "beat") end
  return text
end

--- What a section of whole bars says nothing of; else that a bar starts
--- at its end: "Bridge is 9 bars and 2 beats long, so a new bar starts at
--- its end".
local function not_whole_bars(s)
  if paw.tempo.is_bar_line(s.start) and paw.tempo.is_bar_line(s.finish) then return "" end
  return string.format(". %s is %s long, so a new bar starts at its end", s.name, length_words(s.start, s.finish))
end

--- The words of a refusal of the kernel: the region that an edge cuts, and
--- which edge, or the stretch with no key.
local function refusal(s, refused, verb, bang)
  if refused.kind == "key" then
    local text = paw.time.refused_text(refused):gsub(": set", ". Set", 1)
    return string.format("cannot %s %s: %s", verb, s.name, text)
  end
  local name = refused.name or "with no name"
  local edge = math.abs(refused.edge - s.start) < EPS and "its start"
    or math.abs(refused.edge - s.finish) < EPS and "its end"
    or "the edge at " .. paw.time.format(refused.edge)
  local text = string.format(
    "cannot %s %s: the region %s (%s) crosses %s. Move %s with :region.set",
    verb,
    s.name,
    name,
    bars(refused.beat, refused.beat + refused.length),
    edge,
    name
  )
  if not bang then return text end
  return string.format("%s, or %s only the clips and lanes with :%s", text, verb, bang)
end

--- Rearrange the time by `plan` as one undo step named `label`, with the
--- carry `all` or `parts`. Gives the report of the piece that starts at
--- `from` in the old time and the words of what stays with a cut clip, or
--- an error in words.
local function rearrange(plan, s, how)
  plan.carry, plan.label = how.carry, how.label
  local left = paw.edit.arrange.left_words(paw.scope.parts(), { plan.from, plan.to, s.start, s.finish })
  local report = paw.time.rearrange(plan)
  if report.refused then error(refusal(s, report.refused, how.verb, how.bang), 0) end
  for _, piece in ipairs(report.pieces) do
    if math.abs(piece.from - s.start) < EPS then return piece, left end
  end
  return report.pieces[1], left
end

--- How a move, a repeat or a delete is done and named: `parts` moves the
--- clips and the lanes only.
local function how_of(verb, command, s, parts)
  return {
    verb = verb,
    bang = command and command .. "!",
    carry = parts and "parts" or "all",
    label = verb .. " section " .. s.name,
  }
end

--- The plan that puts section `s` at beat `place` of the old time, before
--- what starts there. Nil when it is there already.
local function place_plan(s, place)
  if place < s.start - EPS then
    return {
      from = place,
      to = s.finish,
      pieces = { { from = s.start, to = s.finish }, { from = place, to = s.start } },
    }
  end
  if place > s.finish + EPS then
    return {
      from = s.start,
      to = place,
      pieces = { { from = s.finish, to = place }, { from = s.start, to = s.finish } },
    }
  end
end

--- Where a move puts a section: before the section `opts.before`, after
--- `opts.after`, or past `opts.by` sections later (or earlier, below 0).
--- Gives the place in the old time and the words of it.
local function target(s, opts)
  if opts.before then
    local t = S.need(opts.before)
    return t.start, "before " .. t.name
  end
  if opts.after then
    local t = S.need(opts.after)
    return t.finish, "after " .. t.name
  end
  local by = opts.by or 1
  local list = S.list()
  local t = list[math.max(1, math.min(#list, s.index + by))]
  if by > 0 then return t.finish, "after " .. t.name end
  return t.start, "before " .. t.name
end

--- Move a section to another place on every part, with what it holds:
--- `opts` is `{ by = 1 }` (past the next section; -1 past the one before),
--- `{ before = "Breakdown" }` or `{ after = "Outro" }`. With `opts.parts`,
--- only the clips and the lanes move. Gives the section at its new place
--- and the message.
function M.move(which, opts)
  opts = opts or {}
  local s = S.need(which)
  local place, where = target(s, opts)
  local plan = place_plan(s, place)
  if not plan then return s, s.name .. " is there already" end
  local how = how_of("move", "section.move", s, opts.parts)
  local piece, left = rearrange(plan, s, how)
  local start = place < s.start and place or place - (s.finish - s.start)
  local moved = { name = s.name, start = start, finish = start + s.finish - s.start }
  if opts.parts then
    return S.at(start),
      string.format(
        "moved the clips and lanes of %s %s: %s. The tempo, meter, key, marks and regions do not move%s",
        s.name,
        where,
        piece.words,
        left
      )
  end
  return S.at(start),
    string.format(
      "moved %s %s, now %s: %s%s%s",
      s.name,
      where,
      bars(moved.start, moved.finish),
      piece.words,
      not_whole_bars(moved),
      left
    )
end

--- Put a copy of a section right after it, pushing the rest of the song
--- along. Gives the copy and the message.
function M.duplicate(which, parts)
  local s = S.need(which)
  local length = s.finish - s.start
  local how = how_of("repeat", "section.duplicate", s, parts)
  local piece, left =
    rearrange({ from = s.finish, to = s.finish, pieces = { { from = s.start, to = s.finish } } }, s, how)
  local text = string.format("repeated %s after itself, %s: %s", s.name, bars(s.finish, s.finish + length), piece.words)
  return S.at(s.finish), text .. not_whole_bars(s) .. left
end

--- What a part holds in a register value of a stretch, as clips.
local function counted(value)
  local clips, parts = 0, 0
  for _, row in pairs(value.rows or {}) do
    if #row > 0 then parts = parts + 1 end
    clips = clips + #row
  end
  return string.format("%s on %s", paw.util.amount(clips, "clip"), paw.util.amount(parts, "part"))
end

local function lerp(p, q, x)
  if q[1] - p[1] < EPS then return q[2] end
  return p[2] + (q[2] - p[2]) * (x - p[1]) / (q[1] - p[1])
end

--- A lane's value just before a beat, and at it (they differ at a step).
local function before(points, x)
  local prev, nxt
  for _, p in ipairs(points) do
    if p[1] < x - EPS then
      prev = p
    elseif not nxt then
      nxt = p
    end
  end
  if not prev then return nxt[2] end
  if not nxt then return prev[2] end
  return lerp(prev, nxt, x)
end

local function after(points, x)
  local prev, nxt
  for _, p in ipairs(points) do
    if p[1] <= x + EPS then
      prev = p
    elseif not nxt then
      nxt = p
    end
  end
  if not prev then return nxt[2] end
  if not nxt or math.abs(prev[1] - x) < EPS then return prev[2] end
  return lerp(prev, nxt, x)
end

--- A stretch of a lane as points counting from `from`, with its values at
--- both edges.
local function segment(points, from, to)
  if #points == 0 then return {} end
  local out = { { 0, after(points, from) } }
  for _, p in ipairs(points) do
    if p[1] > from + EPS and p[1] < to - EPS then out[#out + 1] = { p[1] - from, p[2] } end
  end
  if to < INF then out[#out + 1] = { to - from, before(points, to) } end
  return out
end

--- Drop points that change nothing: repeats, and points inside a level
--- stretch. At least one point stays.
local function simplify(points)
  local dedup = {}
  for _, p in ipairs(points) do
    local last = dedup[#dedup]
    if not (last and math.abs(last[1] - p[1]) < EPS and last[2] == p[2]) then dedup[#dedup + 1] = p end
  end
  local out = {}
  for i, p in ipairs(dedup) do
    local prev, nxt = dedup[i - 1], dedup[i + 1]
    local same_before = not prev or prev[2] == p[2]
    local same_after = not nxt or nxt[2] == p[2]
    if not (same_before and same_after) then out[#out + 1] = p end
  end
  if #out == 0 and dedup[1] then out[1] = dedup[1] end
  return out
end

--- What identifies a lane on its part, the same after the part is copied.
local function lane_key(lane)
  local index = ""
  if lane.device then
    local ok, d = pcall(api.device_get, lane.device)
    index = ok and d.index or lane.device
  end
  return string.format("%s|%s|%s", lane.target, lane.param or "", index)
end

--- Every part with its row (0 for the master part).
local function all_parts()
  local out = { { id = 0, row = 0 } }
  for row, id in ipairs(api.part_list()) do
    out[#out + 1] = { id = id, row = row }
  end
  return out
end

--- A stretch of every part as a register value. It is an ordinary "range"
--- that `p` and `P` can paste from the first part, with the lanes and the
--- sections in it added for `insert`. `lanes` is a list from the master
--- (row 0) at 1, so that a register keeps it.
function M.yank_range(from, to)
  local value = { kind = "range", length = to - from, rows = {}, lanes = {}, sections = {} }
  for _, t in ipairs(all_parts()) do
    if t.row > 0 then value.rows[t.row] = api.arrange_copy(t.id, from, to) end
    local lanes = {}
    for _, lane in ipairs(api.lane_list(t.id)) do
      if lane.point_count > 0 then lanes[lane_key(lane)] = segment(api.lane_points(lane.id), from, to) end
    end
    value.lanes[t.row + 1] = lanes
  end
  for _, s in ipairs(S.list()) do
    if s.start >= from - EPS and s.start < to - EPS then
      value.sections[#value.sections + 1] =
        { name = s.name, start = s.start - from, length = math.min(s.finish, to) - s.start }
    end
  end
  return value
end

--- A section as a register value, with its lanes and its name.
function M.yank(which)
  local s = S.need(which)
  return M.yank_range(s.start, s.finish)
end

--- Remove a section from every part and close the gap. Gives what it held,
--- as `yank` does, and the message, which names `register`.
--- The marks, the regions in it (not its own) and the key changes that a
--- delete of section `s` removes, in words: " with 1 mark, 1 region and 1
--- key change,", or "" when there are none.
local function removed_words(s)
  local function inside(beat) return beat >= s.start - EPS and beat < s.finish - EPS end
  local marks, regions, keys = 0, 0, 0
  for _, m in ipairs(paw.marks.list()) do
    if inside(m.beat) then marks = marks + 1 end
  end
  for _, r in ipairs(paw.regions.list()) do
    if r.id ~= s.id and inside(r.beat) and r.beat + r.length <= s.finish + EPS then regions = regions + 1 end
  end
  for _, k in ipairs(paw.harmony.key_changes()) do
    if inside(k.beat) then keys = keys + 1 end
  end
  local words = {}
  for _, row in ipairs({ { marks, "mark" }, { regions, "region" }, { keys, "key change" } }) do
    if row[1] > 0 then words[#words + 1] = paw.util.amount(row[1], row[2]) end
  end
  if #words == 0 then return "" end
  local last = table.remove(words)
  return " with " .. (#words > 0 and (table.concat(words, ", ") .. " and " .. last) or last) .. ","
end

function M.delete(which, register, parts)
  local s = S.need(which)
  local value = M.yank(s)
  local span = bars(s.start, s.finish)
  local removed = parts and "" or removed_words(s)
  local length = length_words(s.start, s.finish)
  local _, left =
    rearrange({ from = s.start, to = s.finish, pieces = {} }, s, how_of("delete", "section.delete", s, parts))
  local text = string.format(
    "deleted %s, %s,%s into register %s: %s, and the song after it moved %s earlier",
    s.name,
    span,
    removed,
    register or '"',
    counted(value),
    length
  )
  return value, text .. left
end

--- Put copies of clips on a part, each `{ snap, use }` with the number of
--- the copy. The copies of the pieces of one comp in one use are a comp of
--- their own, so that a note of the comp does not play on into its copy.
local function restore_copies(copies, part)
  local comps = {}
  for _, copy in ipairs(copies) do
    local old = copy.snap.comp
    local snap = paw.util.merge(copy.snap, {})
    snap.comp, snap.meta = nil, nil
    local clip = paw.restore_clip(snap, part)
    if type(copy.snap.meta) == "table" and next(copy.snap.meta) ~= nil then
      api.clip_set(clip.id, "meta", copy.snap.meta)
    end
    if old then
      local key = copy.use .. ":" .. old
      comps[key] = comps[key] or clip.id
      api.clip_set(clip.id, "comp", comps[key])
    end
  end
end

--- Insert a register value at a beat on every part, pushing what follows
--- along, with the marks, the regions and the tempo map. A value from
--- `yank` or `delete` brings its lanes and its sections; a plain "range"
--- goes onto the parts from the first down. Gives the first section that
--- it put, or nil.
function M.insert(value, at)
  if not value or value.kind ~= "range" then error("nothing to insert: yank a section first", 0) end
  at = math.max(0, at)
  local length = value.length
  local parts = all_parts()
  local lanes = {}
  for _, t in ipairs(parts) do
    local kept = value.lanes and value.lanes[t.row + 1] or {}
    for _, lane in ipairs(api.lane_list(t.id)) do
      local points, put = api.lane_points(lane.id), kept[lane_key(lane)]
      if #points > 0 or put then
        local out = {}
        if at > EPS then out = segment(points, 0, at) end
        for _, q in ipairs(put or {}) do
          out[#out + 1] = { q[1] + at, q[2] }
        end
        for _, q in ipairs(segment(points, at, INF)) do
          out[#out + 1] = { q[1] + at + length, q[2] }
        end
        lanes[lane.id] = simplify(out)
      end
    end
  end
  local ending = {}
  for _, r in ipairs(paw.regions.list()) do
    if r.beat < at - EPS and math.abs(r.beat + r.length - at) < EPS then ending[#ending + 1] = r end
  end
  local ids = {}
  for _, t in ipairs(parts) do
    if t.row > 0 then
      ids[#ids + 1] = t.id
      api.arrange_clear(t.id, at, at)
      api.arrange_ripple(t.id, at, length)
    end
  end
  local window = paw.scope and paw.scope.window()
  if window then api.arrange_ripple_timeline(window.id, ids, at, length, "all") end
  for _, r in ipairs(ending) do
    paw.regions.set(r.id, { length = r.length })
  end
  for _, t in ipairs(parts) do
    if t.row > 0 then
      local copies = {}
      for _, snap in ipairs(value.rows and value.rows[t.row] or {}) do
        copies[#copies + 1] = { snap = paw.util.merge(snap, { start = at + snap.start }), use = 1 }
      end
      restore_copies(copies, t.id)
    end
  end
  for id, points in pairs(lanes) do
    api.lane_set_points(id, points)
  end
  for _, s in ipairs(value.sections or {}) do
    paw.regions.add(at + s.start, s.length or length, s.name ~= "" and s.name or nil)
  end
  return S.at(at)
end

--- Insert a copy of a section at a beat, with its tempo, meter, key, marks
--- and regions. Gives the copy and the message, which says `where`.
function M.copy(which, at, where)
  local s = S.need(which)
  local how = how_of("copy", nil, s)
  local piece, left = rearrange({ from = at, to = at, pieces = { { from = s.start, to = s.finish } } }, s, how)
  local text = string.format("copied %s %s, now %s: %s", s.name, where, bars(at, at + s.finish - s.start), piece.words)
  return S.at(at), text .. left
end

M.counted = counted

return M
