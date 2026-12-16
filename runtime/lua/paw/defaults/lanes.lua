-- The default commands and keys: automation lanes as rows (see paw.lanes). Loaded by paw/defaults.lua;
-- like it, it uses nothing but the public `paw` module.
local api = paw.api
local messages = require("paw.messages")
local util = paw.util
local command, map = paw.command, paw.keymap.set
local cursor = paw.cursor
local keymap = paw.keymap
local common = require("paw.defaults.common")
local motion, need_part, read_pan, param_reader, amap =
  common.motion, common.need_part, common.read_pan, common.param_reader, common.amap

--- What a new lane's first point starts from: the target's value now.
local function value_now(lane) return paw.lanes.value_at(lane:get(), cursor.beat) end

local function clamp_to(l, v) return util.clamp(v, l.min, l.max) end

--- The lane the cursor's row is, or a warning.
local function cursor_lane()
  local id = cursor.lane_id()
  if not id then
    paw.notify(
      "the cursor is not on an automation lane: `" .. paw.keymap.hint_key("<leader>aa") .. "` shows the part's lanes",
      "warn"
    )
  end
  return id and paw.lane(id)
end

local timegrid, motions = paw.timegrid, paw.motion

--- The ticks of a lane's points, in their order.
local function point_ticks(lane_id)
  local out = {}
  for i, p in ipairs(api.lane_points(lane_id)) do
    out[i] = timegrid.tick(p[1])
  end
  return out
end

--- The point under the cursor: the first one in the cursor's cell, from
--- the cursor up to the next grid line (paw/motion.tl, rule 16). Its index
--- and the point, or nil.
local function point_under(lane_id)
  local at = motions.under(point_ticks(lane_id))
  if at then return at, api.lane_points(lane_id)[at] end
end

--- The row of the part `part` in the arrange view, or nil.
local function row_of(part)
  for i, id in ipairs(paw.groups.rows()) do
    if id == part then return i end
  end
end

--- A point of an automation lane in a set: its tick is its id, its lane
--- the owner.
paw.selection.kind("point", {
  view = "arrange",
  noun = "point",
  plural = "points",
  at = function()
    local id = cursor.lane_id()
    local at = id and point_under(id)
    return at and { kind = "point", id = point_ticks(id)[at], owner = id } or nil
  end,
  regions = function(refs)
    local out, have, rows = {}, {}, {}
    for i, ref in ipairs(refs) do
      if have[ref.owner] == nil then
        local ok, l = pcall(api.lane_get, ref.owner)
        rows[ref.owner] = ok and row_of(l.part)
        have[ref.owner] = {}
        if rows[ref.owner] then
          for _, t in ipairs(point_ticks(ref.owner)) do
            have[ref.owner][t] = true
          end
        end
      end
      local row = rows[ref.owner]
      if row and have[ref.owner][ref.id] then
        out[i] = {
          view = "arrange",
          kind = "char",
          r0 = row,
          r1 = row,
          c0 = timegrid.beat(ref.id),
          c1 = timegrid.beat(ref.id + 1),
          made = "object",
        }
      end
    end
    return out
  end,
  name = function(ref) return "the point at " .. paw.time.format(timegrid.beat(ref.id)) end,
  go = function(ref)
    local ok, l = pcall(api.lane_get, ref.owner)
    if not ok then return end
    cursor.set_part(l.part, ref.owner)
    cursor.set_tick(ref.id)
  end,
})

--- The send nodes of part `id`, each with the name of the part it sends to,
--- in the order of the part's sends.
local function send_nodes(id)
  local view = api.part_get(id)
  local nodes = {}
  for _, node in ipairs(view.graph.nodes) do
    if node.level ~= nil then nodes[#nodes + 1] = node end
  end
  table.sort(nodes, function(a, b) return a.id < b.id end)
  for i, node in ipairs(nodes) do
    local send = view.sends[i]
    node.to = send and paw.part(send.target).name or "?"
  end
  return nodes
end

--- The key of what a lane or an item of `lane.pick` moves: two lanes with
--- one key move the same thing.
local function key_of(item)
  if item.target == "param" then return item.device .. ":" .. item.param end
  if item.target == "state" then return item.device .. ":state" end
  if item.target == "send" then return item.node .. ":" .. item.param end
  return item.target
end

command("lane.pick", function()
  local part = need_part()
  if not part then return end
  local have = {}
  for _, l in ipairs(api.lane_list(part.id)) do
    have[key_of(l)] = true
  end
  local items = {
    { target = "volume", name = "Volume" },
    { target = "pan", name = "Pan" },
    { target = "mute", name = "Mute" },
  }
  for _, node in ipairs(send_nodes(part.id)) do
    for _, param in ipairs({ "level", "mute" }) do
      items[#items + 1] =
        { target = "send", node = node.id, param = param, name = "Send to " .. node.to .. " › " .. param }
    end
  end
  for _, device in ipairs(part:devices()) do
    local d = device:get()
    items[#items + 1] = { target = "state", device = d.id, name = d.name .. " › state (presets, models, snapshots)" }
    for _, p in ipairs(d.param_info) do
      items[#items + 1] = { target = "param", device = d.id, param = p.key, name = d.name .. " › " .. p.name }
    end
  end
  --- The lane that moves `item`, made if there is none.
  local function lane_for(item)
    if item.target == "param" then return paw.device(item.device):automate(item.param).id end
    if item.target ~= "send" then return part:automate(item.target).id end
    for _, l in ipairs(api.lane_list(part.id)) do
      if key_of(l) == key_of(item) then return l.id end
    end
    return api.lane_add(part.id, { target = "send", node = item.node, param = item.param })
  end
  paw.pick({
    title = "Automate on " .. part.name,
    items = items,
    format = function(item) return (have[key_of(item)] and "● " or "  ") .. item.name end,
    on_choose = function(item)
      if item.target == "state" then
        local lane = paw.device(item.device):automate_state()
        paw.lanes.open(part)
        cursor.set_part(part.id, lane.id)
        paw.ui.focus("arrange")
        paw.notify(
          paw.lanes.name(lane.id)
            .. " lane: `\\s` keeps the device's state at the cursor, `+` `-` `c` choose a state, `x` removes it"
        )
        return
      end
      local id = lane_for(item)
      paw.lanes.open(part)
      cursor.set_part(part.id, id)
      paw.ui.focus("arrange")
      paw.notify(paw.lanes.name(id) .. " lane: `A` adds a point, `+` `-` `c` change it, `x` removes it")
    end,
  })
end, {
  desc = "Choose what to automate on the part (volume, pan, mute, a send, a device's parameter) and show its lane",
})
command("lane.show", function(ctx)
  local which = ctx.args[1]
  if which == "all" or which == "none" then
    for _, id in ipairs(api.part_list()) do
      if which == "none" or #api.lane_list(id) > 0 then paw.lanes.open(id, which == "all") end
    end
    if which == "none" and cursor.lane_id() == nil then cursor.set_part(cursor.part_id()) end
    return
  end
  local part = need_part()
  if not part then return end
  if #api.lane_list(part.id) == 0 and #paw.lanes.clip_lanes(part.id) < 2 then
    return paw.notify(
      part.name .. " has no automation yet: `" .. paw.keymap.hint_key("<leader>al") .. "` chooses what to automate",
      "warn"
    )
  end
  local now = paw.lanes.toggle(part)
  cursor.set_part(part.id)
  paw.notify(part.name .. (now and ": lanes shown" or ": lanes hidden"))
end, {
  desc = "Show the part's clip lanes and automation lanes as rows under it, or hide them: `lane.show`, `lane.show all`, `lane.show none`",
  complete = function() return { "all", "none" } end,
})
command(
  "lane.rows",
  function()
    local part = need_part()
    if not part then return end
    local now = paw.frontend.act.lane_rows(part.id)
    paw.notify(part.name .. (now and ": lanes shown as rows" or ": lanes hidden"))
  end,
  { desc = "Show the part's automation lanes as rows under it, making one for its fader if it has none; or hide them" }
)
command("lane.point.add", function()
  local lane = cursor_lane()
  if not lane then return end
  local l = lane:get()
  local v = value_now(lane)
  lane:add(cursor.beat, v)
  paw.notify(
    string.format("%s: a point at %s, %s", paw.lanes.name(l), paw.time.format(cursor.beat), paw.lanes.format(l, v))
  )
end, { desc = "Add an automation point at the cursor, at the curve's value there", label = "Add a point" })
command(
  "lane.point.nudge",
  function(ctx)
    local lane = cursor_lane()
    if not lane then return end
    local l = lane:get()
    local at = point_under(l.id)
    if not at then return paw.notify("no point under the cursor: `A` adds one", "warn") end
    local by = (tonumber(ctx.args.by) or 1) * (ctx.count or 1) * paw.lanes.step(l)
    local v
    paw.lanes.edit(l.id, function(points)
      points[at][2] = clamp_to(l, points[at][2] + by)
      v = points[at][2]
    end)
    paw.notify(paw.lanes.name(l) .. " " .. paw.lanes.format(l, v))
  end,
  { desc = "Raise or lower the automation point under the cursor: `lane.point.nudge by=-1`", label = "Change a point" }
)
command("lane.point.set", function()
  local lane = cursor_lane()
  if not lane then return end
  local l = lane:get()
  local at, point = point_under(l.id)
  local beat = point and point[1] or cursor.beat
  local now = point and point[2] or value_now(lane)
  if l.target == "state" then
    if #l.states == 0 then
      return paw.notify("the lane has no states yet: `\\s` keeps the device's state at the cursor", "warn")
    end
    local items = {}
    for i, name in ipairs(l.states) do
      items[i] = { index = i - 1, name = name }
    end
    return paw.pick({
      title = paw.lanes.name(l) .. " at " .. paw.time.format(beat),
      items = items,
      format = function(item) return item.name end,
      on_choose = function(item)
        paw.lanes.edit(l.id, function(points)
          if at then
            points[at][2] = item.index
          else
            points[#points + 1] = { beat, item.index }
          end
        end)
        paw.notify(string.format("%s: %s from %s", paw.lanes.name(l), item.name, paw.time.format(beat)))
      end,
    })
  end
  local opts = { label = paw.lanes.name(l), now = now, min = l.min, max = l.max }
  local scale = 1
  if l.target == "volume" then
    opts.unit = "dB"
  elseif l.target == "pan" then
    scale = 100
    opts.now, opts.min, opts.max = util.round(now * 100, 1), -100, 100
    opts.parse = read_pan
    opts.show = function(v) return paw.draw.pan_text(v / 100) end
  else
    local p = paw.lanes.param_of(l)
    if p then
      opts.parse = param_reader(p)
      opts.show = function(v) return paw.frontend.format_value(p, v) end
    end
  end
  paw.ui.ask_value(opts, function(v)
    v = v / scale
    paw.lanes.edit(l.id, function(points)
      if at then
        points[at][2] = v
      else
        points[#points + 1] = { beat, v }
      end
    end)
  end)
end, { desc = "Type the value of the automation point under the cursor, or of a new one there", label = "Set a point" })
command("lane.point.remove", function()
  local lane = cursor_lane()
  if not lane then return end
  local at = point_under(lane.id)
  if not at then return paw.notify("no point under the cursor", "warn") end
  paw.lanes.edit(lane.id, function(points) table.remove(points, at) end)
end, { desc = "Remove the automation point under the cursor", label = "Remove a point" })

--- The points of the cursor's lane within a selection, by index: from its
--- start up to its end, the end not included (paw/motion.tl, rule 5). A
--- selection that did not grow is the cursor's cell.
local function points_in(lane_id, region)
  local c0, c1 = timegrid.tick(region.c0), timegrid.tick(region.c1)
  local out = {}
  for i, t in ipairs(point_ticks(lane_id)) do
    if t >= c0 and t < c1 then out[#out + 1] = i end
  end
  return out
end

--- Next (`dir` 1) or previous point of the cursor's lane: an object
--- motion, to the point's exact time.
local function to_point(dir, n)
  local id = cursor.lane_id()
  if not id then return end
  local to = motions.object(point_ticks(id), dir, n or 1)
  if to then
    cursor.move_tick(to)
    paw.keymap.screen_moved = true
  end
end

command("lane.state", function(ctx)
  local lane = cursor_lane()
  if not lane then return end
  local l = lane:get()
  if l.target ~= "state" then
    return paw.notify(
      "the cursor is not on a state lane: `" .. paw.keymap.hint_key("<leader>al") .. "` makes one for a device",
      "warn"
    )
  end
  local device = paw.device(l.device)
  local name = table.concat(ctx.args, " ")
  if name == "" then
    local d = device:get()
    name = (d.meta or {}).preset
    local taken = {}
    for _, n in ipairs(l.states) do
      taken[n] = true
    end
    if not name or taken[name] then
      for c in ("ABCDEFGHIJKLMNOPQRSTUVWXYZ"):gmatch(".") do
        if not taken[c] then
          name = c
          break
        end
      end
    end
  end
  local ok, state = pcall(device.capture, device, name)
  if not ok then return paw.notify(messages.reason(state), "error") end
  local index = lane:add_state(state)
  lane:add(cursor.beat, index)
  paw.notify(string.format("%s: %s from %s", paw.lanes.name(l), state.name, paw.time.format(cursor.beat)))
end, {
  desc = "Keep the device's state now as a state of its state lane, given from the cursor on: `lane.state crunch`",
  label = "Keep the state here",
})

local function lmap(lhs, rhs, desc, opts) map(lhs, rhs, util.merge({ view = "arrange.lane", desc = desc }, opts)) end
lmap("<localleader>s", "lane.state", "Keep the device's state now as a state of the lane, from the cursor on")
lmap("A", "lane.point.add", "Add a point at the cursor, at the curve's value")
lmap("+", "lane.point.nudge by=1", "Raise the point under the cursor", { role = "main+" })
lmap("-", "lane.point.nudge by=-1", "Lower the point under the cursor", { role = "main-" })
lmap("c", "lane.point.set", "Type the value of the point under the cursor")
lmap("x", "lane.point.remove", "Remove the point under the cursor")
lmap("w", function(ctx) to_point(1, ctx.count) end, "Next point", motion)
lmap("b", function(ctx) to_point(-1, ctx.count) end, "Previous point", motion)
--- The lane that an operator acts on: the lane of the point of the
--- member, else the cursor's.
local function lane_of(ctx)
  local ref = ctx and ctx.member and ctx.member.ref
  if ref and ref.kind == "point" then return ref.owner end
  return cursor.lane_id()
end
local function lx(lhs, fn, desc)
  map(lhs, nil, {
    view = "arrange.lane",
    mode = "x",
    desc = desc,
    each = true,
    operator = function(region, ctx)
      local id = lane_of(ctx)
      if id then fn(id, region, ctx) end
    end,
  })
end
local function remove_points(id, region)
  local gone = {}
  for _, i in ipairs(points_in(id, region)) do
    gone[i] = true
  end
  paw.lanes.edit(id, function(points)
    for i = #points, 1, -1 do
      if gone[i] then table.remove(points, i) end
    end
  end)
end
lx("x", remove_points, "Remove the points selected")
lx("d", remove_points, "Remove the points selected")
--- Move the points at the indices `chosen` of each lane in `lanes` by the
--- same ticks, in one pass per lane: the first point moves by whole lines
--- and keeps its offset from the grid (paw/motion.tl, rule 6). A point
--- moved onto the tick of a point not chosen takes its place. Gives the
--- ticks moved by.
local function shift_points(lanes, steps, count)
  local anchor
  for id, chosen in pairs(lanes) do
    local ticks = point_ticks(id)
    for i in pairs(chosen) do
      anchor = anchor and math.min(anchor, ticks[i]) or ticks[i]
    end
  end
  if not anchor then return end
  local by = motions.relative(anchor, steps * (count or 1)) - anchor
  for id, chosen in pairs(lanes) do
    local ticks = point_ticks(id)
    paw.lanes.edit(id, function(points)
      local landed = {}
      for i, p in ipairs(points) do
        if chosen[i] then
          p[1] = timegrid.beat(ticks[i] + by)
          landed[ticks[i] + by] = true
        end
      end
      for i = #points, 1, -1 do
        if not chosen[i] and landed[ticks[i]] then table.remove(points, i) end
      end
    end)
  end
  return by
end

--- The members of a set of points, as the indices of each lane.
local function set_points(sel)
  local lanes = {}
  for _, member in ipairs(sel.members) do
    local ref = member.ref
    local ticks = lanes[ref.owner] and lanes[ref.owner].ticks or {}
    if not lanes[ref.owner] then
      for i, t in ipairs(point_ticks(ref.owner)) do
        ticks[t] = i
      end
      lanes[ref.owner] = { ticks = ticks, chosen = {} }
    end
    if ticks[ref.id] then lanes[ref.owner].chosen[ticks[ref.id]] = true end
  end
  local out = {}
  for id, lane in pairs(lanes) do
    out[id] = lane.chosen
  end
  return out
end

local moved = setmetatable({}, { __mode = "k" })

--- Move the points selected by grid steps. On a set of points all the
--- members move in one pass, at its first member, and the set follows
--- them.
local function move_points(steps)
  return function(id, region, ctx)
    local sel = ctx.selection
    local ref = ctx.member and ctx.member.ref
    if ref and ref.kind == "point" and sel then
      if moved[ctx] == sel then return end
      moved[ctx] = sel
      local by = shift_points(set_points(sel), steps, ctx.count)
      for _, member in ipairs(by and sel.members or {}) do
        member.ref.id = member.ref.id + by
      end
      if by then paw.selection.update(sel) end
      return
    end
    local chosen = {}
    for _, i in ipairs(points_in(id, region)) do
      chosen[i] = true
    end
    shift_points({ [id] = chosen }, steps, ctx.count)
  end
end
lx("L", move_points(1), "Move the points selected later")
lx("H", move_points(-1), "Move the points selected earlier")
local function nudge_points(sign)
  return function(id, region, ctx)
    local l = api.lane_get(id)
    local by = sign * (ctx.count or 1) * paw.lanes.step(l)
    local chosen = {}
    for _, i in ipairs(points_in(id, region)) do
      chosen[i] = true
    end
    paw.lanes.edit(id, function(points)
      for i, p in ipairs(points) do
        if chosen[i] then p[2] = clamp_to(l, p[2] + by) end
      end
    end)
  end
end
lx("+", nudge_points(1), "Raise the points selected")
lx("-", nudge_points(-1), "Lower the points selected")
lx("<C-a>", nudge_points(1), "Raise the points selected by the count")
lx("<C-x>", nudge_points(-1), "Lower the points selected by the count")
-- On a lane row the time operators move points, not clips.
for lhs, steps in pairs({ [">"] = 1, ["<lt>"] = -1 }) do
  keymap.operator(lhs, function(region, ctx)
    local id = lane_of(ctx)
    if id then move_points(steps)(id, region, ctx) end
  end, { view = "arrange.lane", desc = steps > 0 and "Move points later" or "Move points earlier", each = true })
end
lmap("<C-a>", "lane.point.nudge by=1", "Raise the point under the cursor by the count", { role = "main+" })
lmap("<C-x>", "lane.point.nudge by=-1", "Lower the point under the cursor by the count", { role = "main-" })
lmap("gc", "lane.toggle", "Turn the lane's automation off or on", { role = "mute" })
keymap.classic("gc", "curve.open", { view = "arrange.lane", desc = "Edit this lane's curve" })
amap("<leader>cf", "clip.fade", "Fade the clip in and out: type the lengths")
-- The clip's own keys, on the local leader: fades.
keymap.group("<localleader>f", "fades", { view = "arrange" })
amap("<localleader>fi", "clip.fade.cursor in", "Fade the clip in up to the cursor; a count gives the beats")
amap("<localleader>fo", "clip.fade.cursor out", "Fade the clip out from the cursor; a count gives the beats")
amap("<localleader>ff", "clip.fade", "Fade the clip in and out: type the lengths")
amap("<localleader>fx", "clip.crossfade", "Crossfade the clip into the next one over a grid step")
for _, name in ipairs({ "arrange", "mixer" }) do
  map("grC", "part.color.pick", { view = name, desc = "Choose the part's colour" })
end
amap("<leader>al", "lane.pick", "Choose what to automate, and show its lane")
amap("<leader>aa", "lane.show", "Show or hide the part's clip lanes and automation lanes")
amap("<leader>aA", "lane.show all", "Show every part's automation lanes")
