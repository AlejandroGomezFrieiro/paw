local api = require("paw.api")
local lane_derive = require("paw.lane_derive")
local type types = require("paw.types")
local type Roll = require("paw.views.pianoroll")

--- The commands of derived lanes, in the arrange view and the piano roll:
--- `:lane.derive` runs the store wire of the lane at the cursor again,
--- `:lane.render` makes a source take of a derived take, and
--- `:lane.detach` cuts the provenance of a lane. Each is one undo step and
--- says what it did. The lane is the clip lane row of the cursor, else the
--- lane of the clip at the cursor (in the roll, of the clip that it shows).
local record M
  --- The lane and the part of the cursor, and the clip there, or nil and
  --- why not.
  here: function(): integer, integer, types.Clip
end

--- The clip of lane `lane` of part `part` at beat `beat`, or nil.
local function clip_at(part: integer, lane: integer, beat: number): types.Clip
  for _, c in ipairs(lane_derive.clips(part, lane)) do
    if c.start <= beat and beat < c.start + c.length then
      return c
    end
  end
end

M.here = function(): integer, integer, types.Clip
  local lanes = paw.lanes
  if paw.ui.focused == "pianoroll" then
    local roll = paw.ui.views:get("pianoroll") as Roll.PianoRoll
    local shown = roll:clip()
    local clip = shown and api.clip_get(shown.id)
    local lane = clip and lanes.lane_of_take(clip.part, clip.take)
    return lane and lane.id, clip and clip.part, clip
  end
  local part = paw.cursor.part_id()
  local source = paw.cursor.source()
  if part and source then
    return source, part, clip_at(part, source, paw.cursor.beat)
  end
  local clip = paw.cursor.clip()
  local c = clip and api.clip_get(clip.id)
  local lane = c and lanes.lane_of_take(c.part, c.take)
  return lane and lane.id, c and c.part, c
end

--- Warn that the cursor is on no clip lane.
local function nowhere(): paw.commands.Result
  paw.notify("the cursor is on no clip lane: put it on a clip or on a lane row (`:lane.show`)", "warn")
end

paw.command(
  "lane.render",
  function(): paw.commands.Result
    local lane, part, clip = M.here()
    if clip and paw.takes.provenance(clip.id) then
      local n = lane_derive.render_clip(clip.id)
      paw.notify(
        string.format("take %d of %s: a source take, made from the derived take, which you can edit", n, clip.name)
      )
      return
    end
    if not lane then
      return nowhere()
    end
    if not lane_derive.is_derived(part, lane) then
      paw.notify(
        "the lane " .. lane_derive.name(part, lane) .. " plays source takes: only a derived take is rendered", "warn"
      )
      return
    end
    local n = lane_derive.render_lane(part, lane)
    if n == 0 then
      paw.notify(
        "no clip of " .. lane_derive.name(part, lane) .. " plays a derived take: `:lane.derive` makes them", "warn"
      )
      return
    end
    paw.notify(
      string.format(
        "%s: %d source takes, made from the derived takes, which you can edit", lane_derive.name(part, lane), n
      )
    )
  end,
  {
    desc = "Make a source take of the derived take at the cursor, or of each derived take of the lane: copies that play and can be edited",
  }
)

paw.command(
  "lane.derive",
  function(): paw.commands.Result
    local lane, part = M.here()
    if not lane then
      return nowhere()
    end
    local name = lane_derive.name(part, lane)
    local ok, err = pcall(
      function()
        local _, n = lane_derive.derive(
          part,
          lane,
          function()
            paw.notify(string.format("%s: derived again, a new take on each clip; the old takes stay", name))
          end
        )
        paw.notify(string.format("%s: deriving %d clips", name, n))
      end
    ) as (boolean, string)
    if not ok then
      paw.notify(err, "warn")
    end
  end,
  {desc = "Run the producer that feeds the lane at the cursor again: a new derived take on each clip, one undo step"}
)

paw.command(
  "lane.detach",
  function(): paw.commands.Result
    local lane, part = M.here()
    if not lane then
      return nowhere()
    end
    local name = lane_derive.name(part, lane)
    local ok, cut = pcall(lane_derive.detach, lane) as (boolean, types.LaneDetached | string)
    if not ok then
      paw.notify(tostring(cut), "warn")
      return
    end
    local detached = cut as types.LaneDetached
    local what: {string} = {}
    if detached.producer then
      what[#what + 1] = detached.producer .. " no longer feeds it"
    end
    if detached.takes > 0 then
      what[#what + 1] = detached.takes == 1 and "1 take is a source take now"
        or string.format("%d takes are source takes now", detached.takes)
    end
    paw.notify(string.format("%s is a source lane: %s", name, table.concat(what, ", ")))
  end,
  {desc = "Cut the provenance of the lane at the cursor: no producer feeds it again, and its takes become source takes"}
)

return M
