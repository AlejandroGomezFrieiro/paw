--- The default commands and keys: modal editing. paw/defaults.tl loads it.
--- `normal` is an Ex command, with a range or without: paw/ex.tl.
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type types = require("paw.types")
local type registers = require("paw.keymap.registers")
local type EditModule = require("paw.edit")
local type Context = paw.command.Context
local api = paw.api
local command = paw.command
local cursor = paw.cursor
local keymap = paw.keymap
local common = require("paw.defaults.common")
local need_part = common.need_part
local head_kind = require("paw.head_kind")

local type Line = string | contracts.PageLine
local type Description = contracts.Description

local function words_of(args: paw.command.Args): string
  local words: {string} = {}
  for i, value in ipairs(args) do
    words[i] = tostring(value)
  end
  return table.concat(words, " ")
end

command(
  "visual",
  function(ctx: Context)
    keymap.visual_start(ctx.args[1] == "line" and "V" or ctx.args[1] == "block" and "b" or "v")
  end,
  {
    desc = "Start or stop selecting: `visual`, `visual line`, `visual block`",
    key = "v",
    mode = {"n", "x"},
    hint = "Select a stretch of time",
  }
)
command(
  "search",
  function(ctx: Context)
    local function go(text: string)
      if text == "" then
        return
      end
      keymap.push_jump()
      keymap.search(text, 1)
    end
    if ctx.args[1] then
      return go(words_of(ctx.args))
    end
    paw.ui.input({prompt = "/", history = "search"}, go)
  end,
  {
    desc = "Find a clip or part by name: `search chorus`; `n` and `N` go on to the next and previous",
    key = "/",
    mode = {"n", "x"},
    hint = "Find by name",
    opens = true,
  }
)

--- A register that holds a device (paw/views/devices_keys.tl).
local record DeviceRegister is registers.Register
  device: objects.DeviceSnapshot
end

--- What the register `value` holds, in the words of `:registers`.
local function register_words(value: registers.Register): string
  if value.kind == "keys" then
    return "macro   " .. (value as registers.Macro).keys
  elseif value.kind == "parts" then
    local list: {string} = {}
    for i, t in ipairs((value as EditModule.Yanked).parts) do
      list[i] = t.name
    end
    return "parts  " .. table.concat(list, ", ")
  elseif value.kind == "range" then
    local yanked = value as EditModule.Yanked
    local clips = 0
    for _, row in ipairs(yanked.rows) do
      clips = clips + #row
    end
    return string.format(
      "time    %g beats on %d part%s, %d clip%s",
      yanked.length,
      #yanked.rows,
      #yanked.rows == 1 and "" or "s",
      clips,
      clips == 1 and "" or "s"
    )
  elseif value.kind == "notes" then
    local yanked = value as EditModule.Yanked
    return string.format("notes   %d over %g beats", #yanked.notes, yanked.length)
  elseif value.kind == "pieces" then
    local pieces = value as EditModule.Pieces
    local notes, clips = 0, 0
    for _, piece in ipairs(pieces.pieces) do
      notes = notes + #(piece.value.notes or {})
      for _, row in ipairs(piece.value.rows or {}) do
        clips = clips + #row
      end
    end
    local things = notes > 0 and paw.util.amount(notes, "note") or paw.util.amount(clips, "clip")
    return string.format(
      "pieces  %s over %s, %s",
      paw.util.amount(#pieces.pieces, "piece"),
      paw.util.amount(paw.edit.pieces_span(pieces), "beat"),
      things
    )
  elseif value.kind == "device" then
    return "device  " .. (value as DeviceRegister).device.kind
  end
  return value.kind
end

command(
  "registers",
  function()
    local lines: {Line} = {}
    local names: {string} = {}
    for name in pairs(keymap.registers) do
      names[#names + 1] = name
    end
    table.sort(names)
    for _, name in ipairs(names) do
      lines[#lines + 1] = string.format('"%s  %s', name, register_words(keymap.registers[name]))
    end
    if #lines == 0 then
      lines[1] = "Nothing yanked or recorded yet."
    end
    paw.ui.page("Registers", lines)
  end,
  {desc = "Show what the registers hold"}
)

local function part_name(id: integer): string
  local ok, part = pcall(api.part_get, id)
  return ok and part.name or "(part gone)"
end

command(
  "changes",
  function()
    local lines: {Line} = {}
    local list = keymap.changes()
    for i = #list, 1, -1 do
      local pos = list[i]
      local where = pos.beat and paw.time.format(pos.beat) .. "  " .. part_name(pos.part)
        or string.format("row %d  beat %g", math.floor(tonumber(pos[1])), (tonumber(pos[2]) or 0) + 1)
      lines[#lines + 1] = string.format("%3d  %s", #list - i + 1, where)
    end
    if #lines == 0 then
      lines[1] = "No changes yet in this view. `g;` goes to where the last edit was."
    end
    paw.ui.page("Changes · " .. tostring(paw.ui.focused), lines)
  end,
  {desc = "List where the focused view's project edits happened, newest first; `g;` and `g,` walk them"}
)

--- The exact place of the cursor on the empty time area of the arrange
--- view, added to `lines`: its bar, beat and ticks of 1/960 of a beat,
--- how far it is after its grid line when it is off the grid, and its
--- time from the start.
local function position(lines: Description)
  local beat = cursor.beat
  local bar, unit, frac = api.tempo_bbt(paw.time.song_beat(beat))
  lines[#lines + 1] = {text = "Position  " .. paw.scope.format(beat), style = "Title"} as contracts.PageLine
  lines[#lines + 1] = string.format(
    "  bar %d, beat %d, tick %d of 960", bar + 1, unit + 1, math.min(959, math.floor(frac * 960 + 0.5))
  )
  local offset = paw.motion.offset()
  if offset ~= 0 then
    lines[#lines + 1] = "  off the grid: "
      .. paw.statusline.offset_text(offset)
      .. " beat after its line, and `h` or `l` go to a line"
  end
  lines[#lines + 1] = string.format("  %.1f ms from the start", paw.time.to_seconds(beat) * 1000)
  lines[#lines + 1] = ""
end

--- `, lane Notes` after what a clip holds, when its part has two or more
--- clip lanes: which of them the clip is on.
local function lane_words(part: integer, c: types.Clip): string
  local list = paw.lanes.clip_lanes(part)
  if #list < 2 then
    return ""
  end
  for _, lane in ipairs(list) do
    for _, take in ipairs(lane.takes) do
      if take.id == c.take then
        return ", lane " .. lane.name
      end
    end
  end
  return ""
end

local function add_lines(lines: Description, more: {string}, indent: string)
  for _, line in ipairs(more) do
    lines[#lines + 1] = indent .. line
  end
end

--- What a clip is, in lines: its title, its place, its takes, and what
--- its kind says of it.
local function describe_clip(lines: Description, part: paw.Part, t: types.Part, c: types.Clip)
  local title = c.kind == "nest" and paw.draw.g.nest .. c.name or "Clip  " .. c.name
  lines[#lines + 1] = {text = title, style = "Title"} as contracts.PageLine
  lines[#lines + 1] = string.format(
    "  %s to %s, %g beats%s",
    paw.time.format(c.start),
    paw.time.format(c.start + c.length),
    c.length,
    c.muted and ", muted" or ""
  )
  add_lines(lines, paw.takes.describe(c, cursor.take()), "  ")
  local bounced = paw.bounce.describe(c)
  if bounced then
    lines[#lines + 1] = "  " .. bounced
  end
  if c.kind == "nest" then
    add_lines(lines, paw.nest.describe(c), "  ")
    local frozen = paw.freeze_block.describe(c.id)
    if frozen then
      lines[#lines + 1] = "  " .. frozen
    end
    lines[#lines + 1] = {
      text = "  znn enters it · " .. keymap.hint_key("<leader>zp") .. " makes its parts the song's",
      style = "Dim",
    } as contracts.PageLine
  elseif c.kind == "midi" then
    lines[#lines + 1] = string.format("  %d notes%s", c.note_count, lane_words(part.id, c))
    if c.link then
      lines[#lines + 1] = string.format("  linked: %s, %d clips", c.link, c.link_count)
    end
    local plays = paw.modifiers.text(c.modifiers)
    if plays then
      lines[#lines + 1] = "  plays with " .. plays
    end
    if c.source then
      lines[#lines + 1] = string.format("  refers to %s%s", c.source, c.offline and " (missing)" or "")
    end
    if c.origin then
      lines[#lines + 1] = string.format("  copied from %s", c.origin)
    end
  elseif c.kind == "audio" then
    lines[#lines + 1] = string.format("  %s%s", paw.util.basename(c.file), lane_words(part.id, c))
    lines[#lines + 1] = string.format("  from %.3f s into the file, gain %+.1f dB", c.offset, c.gain)
    local warps = require("paw.onset_markers").describe(c)
    if warps then
      lines[#lines + 1] = "  " .. warps
    end
    for _, lost in ipairs(c.lost or {}) do
      lines[#lines + 1] = {
        text = string.format(
          "  lost while recording %s: %s to %s, silence in its place",
          t.name,
          paw.time.format(lost.beat),
          paw.time.format(lost.beat_end)
        ),
        style = "Warn",
      } as contracts.PageLine
    end
  else
    lines[#lines + 1] = "  " .. (paw.clip_kinds.describe(c.id) or c.kind) .. lane_words(part.id, c)
  end
  lines[#lines + 1] = ""
end

--- What is under the cursor, in lines: what the view says first
--- (`view:describe()`: a fold or the scope in the arrange view), then the
--- clip and the part. With the view's `only`, its lines alone. Nil with
--- no part (`need_part` says why).
local function under_cursor(full?: boolean): Description
  local view = paw.ui.views:get(paw.ui.focused)
  local first = view and view.describe and view:describe() or nil
  if first and first.only then
    return first
  end
  local part = need_part()
  if not part then
    return
  end
  local t = part:get()
  local lines: Description = first or {}
  local clip = cursor.clip()
  if not clip and paw.ui.focused == "arrange" then
    position(lines)
  end
  if clip then
    describe_clip(lines, part, t, clip:get())
  end
  lines[#lines + 1] = {text = "Part  " .. t.name, style = "Title"} as contracts.PageLine
  if t.source then
    lines[#lines + 1] = "  refers to " .. t.source
  end
  if t.origin then
    lines[#lines + 1] = "  copied from " .. t.origin
  end
  if t.chain_source then
    lines[#lines + 1] = "  devices from " .. t.chain_source
  end
  if t.chain_origin then
    lines[#lines + 1] = "  devices copied from " .. t.chain_origin
  end
  local kind = paw.part_kinds.describe(part.id)
  if kind then
    lines[#lines + 1] = "  kind    " .. kind
  end
  if full then
    local keys: {string} = {}
    for key in pairs(type(t.meta) == "table" and t.meta as {string: types.Meta} or {}) do
      keys[#keys + 1] = key
    end
    table.sort(keys)
    for _, key in ipairs(keys) do
      lines[#lines + 1] = string.format("  meta    %s (%s)", key, paw.meta.owner(key) or "no loaded module declares it")
    end
  end
  add_lines(lines, paw.heads.describe(part.id), "  ")
  local frozen = paw.freeze.describe(part.id)
  if frozen then
    lines[#lines + 1] = "  " .. frozen
  end
  add_lines(lines, paw.partcolumn.describe(part.id), "  ")
  add_lines(lines, head_kind.describe(part.id), "  ")
  add_lines(lines, paw.templates.describe(part.id), "  ")
  if t.input then
    lines[#lines + 1] = "  input   " .. t.input
  end
  for i, device in ipairs(part:devices()) do
    local d = device:get()
    lines[#lines + 1] = string.format(
      "  %-8s%d. %s%s", i == 1 and "devices" or "", i, d.name, d.bypass and "  (bypassed)" or ""
    )
  end
  local midi = false
  for _, c in ipairs(not part.master and api.clip_list(part.id) or {}) do
    midi = midi or c.kind == "midi"
  end
  if midi and not kind and not (t.midi_output and t.midi_output.port) and paw.fx.preferred(part.id) == "instrument" then
    lines[#lines + 1] = {
      text = "  no instrument: its MIDI makes no sound. Press `a` and choose one (synth, a plugin)",
      style = "Warn",
    } as contracts.PageLine
  end
  for _, lane in ipairs(api.lane_list(part.id)) do
    local start = paw.lane(lane.id):points()[1]
    local held = start
      and start[1] > 0
      and string.format(", %g plays from the start up to %s", start[2], paw.time.format(start[1])) or ""
    lines[#lines + 1] = string.format(
      "  automation  %s, %d point%s%s%s",
      lane.param or lane.target,
      lane.point_count,
      lane.point_count == 1 and "" or "s",
      held,
      lane.enabled and "" or ", off"
    )
  end
  return lines
end
command(
  "info",
  function()
    local lines = under_cursor(true)
    if lines then
      paw.ui.page(lines.title or "Under the cursor", lines)
    end
  end,
  {desc = "Describe all that is under the cursor in a page: a fold or the scope, the clip, the part"}
)
command(
  "describe",
  function()
    if paw.ui.hovered then
      return paw.ui.hover_enter()
    end
    local lines = under_cursor()
    if not lines then
      return
    end
    local title, head = lines.title, lines[1]
    if not title and head is contracts.PageLine and head.style == "Title" then
      title = head.text
      table.remove(lines, 1)
    end
    paw.ui.hover(title or "Under the cursor", lines)
  end,
  {
    desc = "Describe what is under the cursor in a small float next to it; again, go into the float (`:info` shows a page)",
  }
)
keymap.set(
  "K",
  "describe",
  {
    desc = "Describe what is under the cursor; K again goes into the float",
    role = "describe",
  }
)
command.alias("reg", "registers")
