-- The pieces of the core that heads draw with (paw/heads.tl): the name,
-- the badge of the kind, the chips, the automation letter, the bake
-- letter, the volume, the word of the kind of the head, the input
-- button, the meter, the route, the sends, the input. Each piece draws
-- in the cells of a head from
-- the part of the context, and gives the columns that it used. The pieces
-- that take the pointer give hits; the arrange view's mouse code does
-- what they start (`paw.heads.gestures`).
--
-- The columns of a head count from the first cell after the stripe. A
-- head keeps its first column empty, and its last column too.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local songmaster = require("paw.songmaster")
local kernel = require("paw.events.kernel")
local type types = require("paw.types")
local places_text = require("paw.views.clip_looks").places_text
local type contracts = require("paw.contracts")
local type roles = require("paw.roles.arrange")
local type Ctx = contracts.HeadContext
local type Part = types.Part
local type Buf = contracts.Buf

local draw = paw.draw
local util = paw.util
local heads = require("paw.heads")
local lane_derive = require("paw.lane_derive")
local head_kind = require("paw.head_kind")
local graph = require("paw.graph")
local gestures = heads.gestures

local record M
  level_glyph: function(level: number): string
  meter: function(
    buf: Buf, part: integer, master: boolean, volume: number, x: integer, y: integer, w: integer, rest?: boolean
  )
end

-- What is kept between frames -------------------------------------------------------

-- What a part's devices are called, by the part and its list of devices: a
-- head draws its route on each frame. Forgotten when a device changes, and
-- when there are too many.
local KEEP = 4096
local chains: {string: string} = {}
local chain_count = 0

local function forget_chains()
  chains, chain_count = {}, 0
end
paw.on(kernel.device_changed, forget_chains)
paw.on(kernel.device_ready, forget_chains)
paw.on(kernel.project_loaded, forget_chains)

--- What a part's sound goes through, in a few words: `synth › delay`.
local function chain(t: Part): string
  local key = t.id .. ":" .. table.concat(t.devices or {}, ",") .. (paw.opt.ascii and "a" or "")
  local kept = chains[key]
  if kept then
    return kept
  end
  local names: {string} = {}
  for _, id in ipairs(t.devices or {}) do
    local ok, device = pcall(api.device_get, id)
    if ok then
      names[#names + 1] = device.name
    end
  end
  kept = table.concat(names, " " .. draw.g.chain .. " ")
  if chain_count >= KEEP then
    forget_chains()
  end
  chains[key], chain_count = kept, chain_count + 1
  return kept
end

-- Small helpers ------------------------------------------------------------------------

--- Words on a head in `style`, which a window writes in its font for
--- words, in the colour `tone` (a name of the palette).
local function words(ctx: Ctx, x: integer, y: integer, text: string, style: string, tone: string)
  local props: contracts.LabelMark = {text = text, style = style, font = "sans", tone = tone}
  ctx.buf:mark("label", x, y, math.max(1, api.str_width(text)), 1, props)
end

--- Where a fader of the volume stands, from 0 at -60 dB to 1 at +6 dB.
local function fader_at(volume: number): number
  return util.clamp(((volume or 0) + 60) / 66, 0, 1)
end

--- One character for a level, 0 to 1 linear, from -60 dB up: a dot for silence.
function M.level_glyph(level: number): string
  if level <= 0.001 then
    return draw.g.dot
  end
  local db = 20 * math.log10(level)
  return draw.g.eighths[math.floor(util.clamp(math.floor((db + 60) / 60 * 8) + 1, 1, 8))]
end

local function not_master(ctx: Ctx): boolean
  return not ctx.part.master
end

--- Whether the head draws a switch that is off or a value at its default:
--- only on the row of the cursor, so that the other rows show only what
--- is set.
local function shows_defaults(ctx: Ctx): boolean
  return ctx.selected
end

--- Whether `db` is the default volume, as the head writes it.
local function default_volume(db: number): boolean
  return draw.db_text(db) == "0.0"
end

-- The first line ----------------------------------------------------------------------

--- The name a head shows. A folded group says how many parts it holds,
--- and a group with linked faders has `≡` after its name. The part
--- column's `fold` shows the groups as a tree; without it, a member
--- stands a step in under its group, and a group has a mark that says
--- whether it is open.
local function name_text(t: Part, map: types.RowMap): string
  local name = t.name
  if t.master then
    return name
  end
  local g, groups = draw.g, paw.groups
  -- The first row of a fold of parts stands for all of it, by its name.
  local fold = paw.folds.row(t.id, nil, map)
  local returned = not fold and paw.nest.returns(t.id, map)
  if fold then
    name = paw.folds.name(fold) .. " +" .. paw.folds.count(fold)
  elseif groups.is_group(t.id) and groups.folded(t.id) then
    name = name .. " +" .. #groups.members(t.id)
  elseif returned then
    -- A return row: `⧉ Bridge ×2`, the places the song plays it in.
    name = g.nest .. name .. places_text(returned)
  end
  -- A group whose members' faders move together: `Drums ≡`, as a linked
  -- clip says it.
  if groups.is_group(t.id) and groups.linked(t.id) then
    name = name .. " " .. g.link
  end
  if not paw.partcolumn.shows("fold") then
    name = string.rep(" ", groups.depth(t.id)) .. name
    if fold then
      name = g.closed .. " " .. name
    elseif groups.is_group(t.id) then
      name = (groups.folded(t.id) and g.closed or g.open) .. " " .. name
    end
  end
  return name
end

--- The kind of a part as defined, or nil.
local function kind_of(ctx: Ctx): contracts.PartKind
  return not ctx.part.master and paw.part_kinds.spec(ctx.part.id) or nil
end

--- The name of a part's kind that no loaded extension defines, or nil.
local function absent_kind(ctx: Ctx): string
  local kind = not ctx.part.master and ctx.part.kind or nil
  return kind and not kind_of(ctx) and kind or nil
end

heads.piece(
  "name",
  {
    keep = 100,
    min = 5,
    draw = function(ctx: Ctx, x: integer, y: integer, w: integer): integer
      if ctx.lane then
        local style = ctx.selected and "PartHeaderSel" or "PartHeader"
        ctx.buf:text(x, y, util.fit("↳ " .. paw.lanes.name(ctx.lane), w), style)
        return w
      end
      if ctx.clip_lane then
        local lane = ctx.clip_lane
        local mark = lane.kind == "audio" and ctx.g.wave or lane.kind == "midi" and ctx.g.notes or " "
        local label: contracts.LabelMark = {
          text = util.fit("↳ " .. mark .. " " .. lane.name, w),
          style = ctx.selected and "PartHeaderSel" or "PartHeader",
          tone = "text",
        }
        ctx.buf:mark("label", x, y, w, 1, label)
        return w
      end
      local t = ctx.part
      local name = name_text(t, ctx.map)
      if api.str_width(name) > w then
        name = util.fit(name, w)
      end
      -- The name of a kind that no loaded extension defines, dim after the
      -- name: the part plays as an ordinary one and keeps its kind.
      local kind, full = absent_kind(ctx), w
      ctx.name_end = x + api.str_width(name)
      local rest = w - api.str_width(name) - 1
      if kind and rest >= 4 then
        ctx.buf:text(x + w - rest, y, util.fit(kind, rest), "Dim")
        ctx.name_end = x + full
        w = w - rest - 1
      end
      -- In words, in a window.
      local label: contracts.LabelMark = {
        text = name,
        style = ctx.selected and "PartNameSel" or "PartName",
        font = "title",
        tone = "text",
      }
      ctx.buf:mark("label", x, y, w, 1, label)
      ctx.mark_at = x - 1
      -- Without the column's `fold`, the mark of a group before its name
      -- folds it.
      if paw.groups.is_group(t.id) and not paw.partcolumn.shows("fold") then
        ctx:hit(x, y, 1, 1, function(s: contracts.HeadSubject, e: contracts.MouseEvent) gestures.fold(s, e) end, "fold")
      end
      return full
    end,
  }
)

-- The letter of the part's kind. On a narrow head it stands in the first
-- column, and else a column in from the stripe, clear of the name.
heads.piece(
  "badge",
  {
    keep = 90,
    edge = true,
    width = function(ctx: Ctx): integer return ctx.class == "narrow" and 1 or 2 end,
    has = function(ctx: Ctx): boolean return kind_of(ctx) ~= nil end,
    draw = function(ctx: Ctx, x: integer, y: integer, _: integer): integer
      local narrow = ctx.class == "narrow"
      ctx.buf:text(x + (narrow and 0 or 1), y, kind_of(ctx).letter:sub(1, 1), "PartIndex")
      return narrow and 1 or 2
    end,
  }
)

-- An automation lane: its value at the cursor, and at the right whether
-- the lane is read or bypassed.
heads.piece(
  "value",
  {
    keep = 70,
    has = function(ctx: Ctx): boolean return ctx.lane ~= nil end,
    draw = function(ctx: Ctx, x: integer, y: integer, w: integer): integer
      local l = ctx.lane
      local state = l.enabled and "read" or "bypass"
      ctx.buf:text(math.max(x, x + w - #state), y, state, l.enabled and "Automation" or "FlagOff")
      local value = paw.lanes.format(l, paw.lanes.value_at(l, paw.cursor.beat))
      ctx.buf:text(x + 2, y, util.fit(value, math.max(1, w - #state - 2)), "PartInfo")
      return w
    end,
  }
)

--- A chip of a head: its letter, whether it is on, its style when on,
--- and the flag it switches.
local record Chip
  letter: string
  on: boolean
  style: string
  flag: string
end

--- The colours a window lights each chip in.
local chip_tones: {string: string} = {mute = "mute", solo = "solo", armed = "rec", monitor = "select"}

--- The letter and the style of each chip, by the flag it switches.
local CHIP_LOOK: {string: {string, string}} = {
  mute = {"M", "Mute"},
  solo = {"S", "Solo"},
  armed = {"R", "Armed"},
  monitor = {"I", "Monitor"},
}

--- The chips to show: those of the kind of the head (`M S R I` on a
--- strip, `M S` on a bus or a VCA), or on a narrow head only those that
--- are on.
local function chips(ctx: Ctx): {Chip}
  local fields = ctx.part as {string: boolean}
  local all: {Chip} = {}
  for _, flag in ipairs(head_kind.flags(ctx.part.id, ctx.map)) do
    local look = CHIP_LOOK[flag as string]
    local on, some = head_kind.chip(ctx.part.id, flag, fields[flag as string])
    local letter = some and look[1]:lower() or look[1]
    all[#all + 1] = {letter = letter, on = on, style = look[2], flag = flag as string}
  end
  if ctx.class ~= "narrow" then
    return all
  end
  local lit: {Chip} = {}
  for _, chip in ipairs(all) do
    if chip.on then
      lit[#lit + 1] = chip
    end
  end
  return lit
end

--- The columns between two chips: one on a wide head.
local function chip_gap(ctx: Ctx): integer
  return ctx.class == "wide" and 1 or 0
end

-- M S R I with room, MSRI in less, only those that are on in less still.
-- Each is a switch, which a window paints as a button, and a press on one
-- switches it.
heads.piece(
  "chips",
  {
    keep = 80,
    flags = {"mute", "solo", "armed", "monitor"},
    has = not_master,
    width = function(ctx: Ctx): integer local n = #chips(ctx); return n > 0 and n + chip_gap(ctx) * (n - 1) or 0 end,
    draw = function(ctx: Ctx, x: integer, y: integer, _: integer): integer
      local list, gap = chips(ctx), chip_gap(ctx)
      local drawn = false
      for i, chip in ipairs(list) do
        local cx = x + (i - 1) * (1 + gap)
        if chip.on or shows_defaults(ctx) then
          drawn = true
          local props: contracts.SwitchMark = {
            letter = chip.letter,
            on = chip.on or false,
            style = chip.style,
            tone = chip_tones[chip.flag],
            icon = chip.flag == "monitor" and "speaker" or nil,
            label = chip.flag,
          }
          ctx.buf:mark("switch", cx, y, 1, 1, props)
        end
        local flag = chip.flag
        ctx:hit(
          cx, y, 1, 1, function(s: contracts.HeadSubject, e: contracts.MouseEvent) gestures.flag(s, e, flag) end, flag
        )
      end
      return drawn and #list + gap * (#list - 1) or 0
    end,
  }
)

--- The letter of each automation mode before the chips.
local mode_letters: {string: string} = {read = "A", touch = "T", latch = "L", write = "W", off = "-"}

-- An `A` when the part has automation, and the letter of its automation
-- mode when that is not the usual one (Touch, Latch, Write, or `-` for
-- off).
heads.piece(
  "automation",
  {
    keep = 40,
    width = function(): integer return 1 end,
    has = function(ctx: Ctx): boolean
      return (ctx.part.automation or "read") ~= "read" or #api.lane_list(ctx.part.id) > 0
    end,
    draw = function(ctx: Ctx, x: integer, y: integer, _: integer): integer
      local mode = ctx.part.automation or "read"
      local on = false
      for _, lane in ipairs(api.lane_list(ctx.part.id)) do
        on = on or lane.enabled and lane.point_count > 0
      end
      local writes = mode == "touch" or mode == "latch" or mode == "write"
      local style = writes and "Armed" or (on and mode ~= "off") and "Automation" or "PartIndex"
      ctx.buf:text(x, y, mode_letters[mode as string] or "A", style)
      return 1
    end,
  }
)

--- How the part is frozen: "frozen", "held" inside a frozen group, or nil.
local function frozen(ctx: Ctx): string
  return not ctx.part.master and paw.freeze and paw.freeze.state(ctx.part.id) as string or nil
end

--- The mark of a derived lane, and its style: `✓` when it is fresh, `!`
--- when a source changed, `◔` and the share that is done while a job
--- runs, `?` when its producer is not defined.
local function lane_bake(ctx: Ctx): string, string
  local state, share = lane_derive.bake(ctx.part.id, ctx.clip_lane.id)
  if state == "fresh" then
    return "✓", "PartInfo"
  elseif state == "stale" then
    return "!", "Warn"
  elseif state == "progress" then
    return string.format("◔%d%%", math.floor((share or 0) * 100)), "PartInfo"
  elseif state == "absent" then
    return "?", "Dim"
  end
end

-- An `F` on a frozen part, an `f` on one held inside a frozen group. On
-- the row of a derived lane: how fresh the lane is (`lane_bake`).
heads.piece(
  "bake",
  {
    keep = 60,
    width = function(ctx: Ctx): integer
      if ctx.clip_lane then
        return api.str_width(lane_bake(ctx) or "")
      end
      return 1
    end,
    has = function(ctx: Ctx): boolean
      if ctx.clip_lane then
        return lane_bake(ctx) ~= nil
      end
      return frozen(ctx) ~= nil
    end,
    draw = function(ctx: Ctx, x: integer, y: integer, _: integer): integer
      if ctx.clip_lane then
        local text, style = lane_bake(ctx)
        ctx.buf:text(x, y, text, style)
        return api.str_width(text)
      end
      ctx.buf:text(x, y, frozen(ctx) == "frozen" and "F" or "f", "PartInfo")
      return 1
    end,
  }
)

--- The lanes that a derived lane reads, as the piece `source` shows them.
local function source_text(ctx: Ctx): string
  local names = lane_derive.sources(ctx.part.id, ctx.clip_lane.id)
  return #names > 0 and ("← " .. table.concat(names, ",")) or nil
end

-- On the row of a derived lane: the lanes that its producer reads.
heads.piece(
  "source",
  {
    keep = 20,
    width = function(ctx: Ctx): integer return api.str_width(source_text(ctx) or "") end,
    has = function(ctx: Ctx): boolean return ctx.clip_lane ~= nil and source_text(ctx) ~= nil end,
    draw = function(ctx: Ctx, x: integer, y: integer, _: integer): integer
      local text = source_text(ctx)
      ctx.buf:text(x, y, text, "PartInfo")
      return api.str_width(text)
    end,
  }
)

-- The volume in dB, on a head of one row: a taller head has the meter.
--- The stack of a MIDI lane as the piece `stack` shows it: `≡ v-10 q16`,
--- or nil when no entry of it is on.
local function stack_text(ctx: Ctx): string
  local label = ctx.clip_lane and paw.modifiers.label(ctx.clip_lane.modifiers)
  return label and "≡ " .. label
end

heads.piece(
  "stack",
  {
    keep = 35,
    width = function(ctx: Ctx): integer return api.str_width(stack_text(ctx) or "") end,
    has = function(ctx: Ctx): boolean return stack_text(ctx) ~= nil end,
    draw = function(ctx: Ctx, x: integer, y: integer, w: integer): integer
      local text = util.fit(stack_text(ctx), w)
      ctx.buf:text(x, y, text, "PartInfo")
      return api.str_width(text)
    end,
  }
)

heads.piece(
  "volume",
  {
    keep = 30,
    width = function(ctx: Ctx): integer return #draw.db_text(ctx.part.volume) end,
    has = function(ctx: Ctx): boolean return ctx.height == 1 and ctx.class ~= "narrow" end,
    draw = function(ctx: Ctx, x: integer, y: integer, _: integer): integer
      local vol = draw.db_text(ctx.part.volume)
      if not shows_defaults(ctx) and default_volume(ctx.part.volume) then
        return 0
      end
      ctx.buf:text(x, y, vol, "PartInfo")
      return #vol
    end,
  }
)

-- The meter line -------------------------------------------------------------------------

-- The input's button, which a press chooses from: lit when the part has
-- one. It stands in the first column of the head.
heads.piece(
  "input_button",
  {
    keep = 20,
    edge = true,
    width = function(): integer return 2 end,
    has = function(ctx: Ctx): boolean return ctx.class ~= "narrow" and head_kind.records(ctx.part.id, ctx.map) end,
    draw = function(ctx: Ctx, x: integer, y: integer, _: integer): integer
      local on = ctx.part.input ~= nil
      if on or shows_defaults(ctx) then
        local input: contracts.ButtonMark = {
          text = "in",
          icon = "mic",
          on = on,
          on_style = "Input",
          style = "PartIndex",
          quiet = true,
          label = "input",
        }
        ctx.buf:mark("button", x, y, 2, 1, input)
      end
      ctx:hit(x, y, 2, 1, function(s: contracts.HeadSubject, e: contracts.MouseEvent) gestures.input(s, e) end, "input")
      return 2
    end,
  }
)

-- In place of the input's button, what the head is when it is no strip:
-- `bus`, `bus ←2` for a bus that two sends feed, `vca 3` for a VCA over
-- three parts.
heads.piece(
  "head_word",
  {
    keep = 20,
    edge = true,
    width = function(ctx: Ctx): integer return api.str_width(head_kind.word(ctx.part.id) or "") end,
    has = function(ctx: Ctx): boolean return ctx.class ~= "narrow" and head_kind.word(ctx.part.id) ~= nil end,
    draw = function(ctx: Ctx, x: integer, y: integer, _: integer): integer
      local word = head_kind.word(ctx.part.id)
      ctx.buf:text(x, y, word, "PartIndex")
      return api.str_width(word)
    end,
  }
)

--- The meter of the part `part` (the master's with both sides) on `w`
--- cells from `x`, `y` of `buf`, with the fader's place at `volume`: a
--- live part that moves with the levels. With `rest`, the meter shows no
--- level and is not a live part: the kernel draws the levels over it.
function M.meter(
  buf: Buf, part: integer, master: boolean, volume: number, x: integer, y: integer, w: integer, rest?: boolean
)
  local left: number = 0
  local right: number = 0
  local hold: number = 0
  local clipped = false
  if not rest then
    left, right, hold, clipped = draw.part_peak(part)
  end
  local meter: roles.HmeterProps = {
    levels = {left, right},
    hold = hold,
    clipped = clipped,
    stereo = master or nil,
    at = fader_at(volume),
    bind = not rest and "meter:" .. part or nil,
  }
  buf:mark("hmeter", x, y, w, 1, meter)
end

-- The meter with the fader's place, which a window moves with the live
-- values, the volume at its end, and the clip light (both sides on the
-- master's). A drag along it moves the volume; a press on the volume puts
-- the clip light out.
heads.piece(
  "meter",
  {
    keep = 70,
    line = true,
    has = function(ctx: Ctx): boolean return ctx.part.master or graph.role(ctx.part.id) ~= nil end,
    draw = function(ctx: Ctx, x: integer, y: integer, w: integer): integer
      local t = ctx.part
      local vol = draw.db_text(t.volume)
      local vol_at = x + w - #vol
      if vol_at - 1 > x then
        local rest = heads.live_place(ctx, "meter", x, y, vol_at - 1 - x, 1)
        M.meter(ctx.buf, t.id, t.master, t.volume, x, y, vol_at - 1 - x, rest)
        ctx:hit(
          x,
          y,
          vol_at - x,
          1,
          function(s: contracts.HeadSubject, e: contracts.MouseEvent) gestures.volume(s, e) end,
          "volume"
        )
      end
      if shows_defaults(ctx) or not default_volume(t.volume) then
        ctx.buf:text(vol_at, y, vol, ctx.selected and "Bright" or "PartInfo")
      end
      ctx:hit(
        vol_at, y, #vol, 1, function(s: contracts.HeadSubject, e: contracts.MouseEvent) gestures.peak(s, e) end, "peak"
      )
      return w
    end,
  }
)

-- The lines under the meter --------------------------------------------------------------

local part_name = api.part_get as function(integer, string): string

--- The names of the parts that a VCA moves, in a few words: `Kick Snare Bass`.
local function member_names(vca: integer): string
  local names: {string} = {}
  for _, id in ipairs(paw.vca.members(vca)) do
    local ok, name = pcall(part_name, id, "name")
    if ok then
      names[#names + 1] = name
    end
  end
  return table.concat(names, " ")
end

-- The pan as a knob (a window turns it, a drag moves it), the devices the
-- sound goes through, and the part it goes out to.
heads.piece(
  "route",
  {
    keep = 50,
    line = true,
    has = function(ctx: Ctx): boolean return ctx.part.master or graph.role(ctx.part.id) ~= nil end,
    draw = function(ctx: Ctx, x: integer, y: integer, w: integer): integer
      local t, g = ctx.part, draw.g
      if graph.role(t.id) == "vca" then
        words(ctx, x, y, util.fit(member_names(t.id), w), "PartInfo", "text_2")
        return w
      end
      local right = x + w
      local narrow = ctx.class == "narrow"
      local pan = draw.pan_text(t.pan or 0)
      local at = x
      if not (narrow and pan == "C") then
        if pan ~= "C" or shows_defaults(ctx) then
          local knob: contracts.KnobMark = {
            value = t.pan or 0,
            text = pan,
            style = pan == "C" and "PartIndex" or "PartInfo",
            round = true,
            label = "pan",
          }
          ctx.buf:mark("knob", at, y, math.max(3, #pan), 1, knob)
        end
        ctx:hit(at, y, 4, 1, function(s: contracts.HeadSubject, e: contracts.MouseEvent) gestures.pan(s, e) end, "pan")
        at = at + (narrow and #pan + 1 or math.max(4, #pan + 1))
      end
      local out = ""
      if t.output and not songmaster.is(t.output) then
        local ok, to = pcall(api.part_get, t.output)
        if ok then
          out = g.out .. " " .. to.name
        end
      end
      local devices = chain(t)
      local room_left = right - at
      if out ~= "" then
        local out_w = api.str_width(out)
        if out_w > room_left - 2 then
          out = util.fit(out, math.max(1, room_left - 2))
          out_w = api.str_width(out)
        end
        words(ctx, right - out_w, y, out, "PartInfo", "text_3")
        room_left = room_left - out_w - 1
      end
      if devices ~= "" and room_left > 2 then
        if api.str_width(devices) > room_left then
          devices = util.fit(devices, room_left)
        end
        words(ctx, at, y, devices, "PartRoute", "text_2")
      end
      return w
    end,
  }
)

--- What a part sends, in a few words: `↗ Reverb -9  ↗ Delay -12`.
local function sends_text(t: Part): string
  local out: {string} = {}
  for _, send in ipairs(t.sends or {}) do
    local ok, to = pcall(api.part_get, send.target)
    if ok then
      out[#out + 1] = draw.g.send
        .. " "
        .. to.name
        .. " "
        .. string.format("%g", math.floor(send.level * 10 + 0.5) / 10)
    end
  end
  return table.concat(out, "  ")
end

heads.piece(
  "sends",
  {
    keep = 40,
    line = true,
    has = function(ctx: Ctx): boolean return #(ctx.part.sends or {}) > 0 end,
    draw = function(ctx: Ctx, x: integer, y: integer, w: integer): integer
      local text = sends_text(ctx.part)
      if api.str_width(text) > w then
        text = util.fit(text, w)
      end
      words(ctx, x, y, text, "PartInfo", "text_3")
      return w
    end,
  }
)

-- What the part takes in, with the level that arrives there whether or
-- not it is heard, so that a guitar can be seen before anything is armed.
heads.piece(
  "input",
  {
    keep = 45,
    line = true,
    has = function(ctx: Ctx): boolean return not ctx.part.master and paw.audio.label(ctx.part) ~= nil end,
    draw = function(ctx: Ctx, x: integer, y: integer, w: integer): integer
      local t = ctx.part
      local label = paw.audio.label(t)
      local right = x + w
      local heard = t.input and (t.monitor or t.armed)
      if t.input then
        local level = heads.live_place(ctx, "input", x, y, 1, 1) and 0 or paw.audio.level(t)
        ctx.buf:text(x, y, M.level_glyph(level), level > 0.001 and "Input" or "PartIndex")
        x = x + 2
      end
      label = util.fit(label, math.max(1, right - x))
      words(ctx, x, y, label, heard and "Input" or "PartInfo", heard and "select" or "text_3")
      return w
    end,
  }
)

return M
