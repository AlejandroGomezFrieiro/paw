--- The default commands and keys: automation. paw/defaults.tl loads it.
local type types = require("paw.types")
local command = paw.command
local cursor = paw.cursor
local common = require("paw.defaults.common")
local need_part = common.need_part

local type Context = paw.command.Context
local type Lane = paw.Lane

--- The part or the device that owns a lane, by the lane's target.
local record Owner
  lane: function(target: string): Lane
  automate: function(target: string): Lane
  value_at: function(target: string, beat: number): number
end

local function part_owner(part: paw.Part): Owner
  return {
    lane = function(target: string): Lane return part:lane(target as types.LaneTarget) end,
    automate = function(target: string): Lane return part:automate(target as types.LaneTarget) end,
    value_at = function(target: string, beat: number): number
      return part:value_at(target as types.LaneTarget, beat)
    end,
  }
end

local function device_owner(device: paw.Device): Owner
  return {
    lane = function(target: string): Lane return device:lane(target) end,
    automate = function(target: string): Lane return device:automate(target) end,
    value_at = function(target: string, beat: number): number return device:value_at(target, beat) end,
  }
end

--- What a lane command acts on: the cursor part's volume, or what
--- `target=pan` or `target=<param> device=<kind>` names. Returns the part or
--- device that owns the lane, and the target.
local function lane_owner(ctx: Context): Owner, string
  local part = need_part()
  if not part then
    return
  end
  local target = tostring(ctx.args.target or "volume")
  if not ctx.args.device then
    return part_owner(part), target
  end
  local device = part:device(tostring(ctx.args.device))
  if not device then
    paw.notify("no device `" .. tostring(ctx.args.device) .. "` on the part", "warn")
    return nil, target
  end
  return device_owner(device), target
end

local function need_lane(ctx: Context): Lane
  if not ctx.args.target and not ctx.args.device and cursor.lane_id() then
    return paw.lane(cursor.lane_id())
  end
  local owner, target = lane_owner(ctx)
  local lane = owner and owner.lane(target)
  if owner and not lane then
    paw.notify("no " .. target .. " automation on the part", "warn")
  end
  return lane
end

command(
  "lane.add",
  function(ctx: Context)
    local owner, target = lane_owner(ctx)
    if not owner then
      return
    end
    local beat = cursor.beat
    local function add(value: number)
      local lane = owner.automate(target)
      local first = #lane:points() == 0
      lane:add(beat, value)
      local said = string.format("%s %g at %s", target, value, paw.time.format(beat))
      if first and beat > 0 then
        said = said .. string.format(": the first point, %g plays from the start of the song up to it", value)
      end
      paw.notify(said)
    end
    local current = owner.value_at(target, beat)
    if tonumber(ctx.args[1]) then
      return add(tonumber(ctx.args[1]))
    end
    if ctx.args.by then
      return add(current + tonumber(ctx.args.by) * (ctx.count or 1))
    end
    paw.ui.input(
      {prompt = target .. " at " .. paw.time.format(beat) .. ": ", text = string.format("%g", current)},
      function(text: string)
        if tonumber(text) then
          add(tonumber(text))
        end
      end
    )
  end,
  {
    desc = "Add an automation point at the cursor: `lane.add -6`, `lane.add by=1 target=pan`, `lane.add 800 target=cutoff device=synth`",
    opens = true,
  }
)
command(
  "lane.clear",
  function(ctx: Context)
    local lane = need_lane(ctx)
    if lane then
      lane:clear()
    end
  end,
  {desc = "Remove every point of the part's volume automation, or of `target=...`"}
)
command(
  "lane.toggle",
  function(ctx: Context)
    local lane = need_lane(ctx)
    if not lane then
      return
    end
    lane.enabled = not lane.enabled
    paw.notify(lane.target .. " automation " .. (lane.enabled and "on" or "off"))
  end,
  {desc = "Turn the part's volume automation, or `target=...`, off or on"}
)
command(
  "lane.remove",
  function(ctx: Context)
    local lane = need_lane(ctx)
    if lane then
      lane:remove()
    end
  end,
  {desc = "Remove the part's volume automation, or `target=...`"}
)
