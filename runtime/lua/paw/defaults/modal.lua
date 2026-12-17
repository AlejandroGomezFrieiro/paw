-- The default commands and keys: modal editing. Loaded by paw/defaults.lua;
-- like it, it uses nothing but the public `paw` module.
local api = paw.api
local command = paw.command
local cursor = paw.cursor
local keymap = paw.keymap
local common = require("paw.defaults.common")
local need_part = common.need_part
local head_kind = require("paw.head_kind")

command(
  "visual",
  function(ctx) keymap.visual_start(ctx.args[1] == "line" and "V" or ctx.args[1] == "block" and "b" or "v") end,
  {
    desc = "Start or stop selecting: `visual`, `visual line`, `visual block`",
    key = "v",
    mode = { "n", "x" },
    hint = "Select a stretch of time",
  }
)
-- `normal` is an Ex command, with a range or without: paw/ex.tl.
command("search", function(ctx)
  local function go(text)
    if text == "" then return end
    keymap.push_jump()
    keymap.search(text, 1)
  end
  if ctx.args[1] then return go(table.concat(ctx.args, " ")) end
  paw.ui.input({ prompt = "/", history = "search" }, go)
end, {
  desc = "Find a clip or part by name: `search chorus`; `n` and `N` go on to the next and previous",
  key = "/",
  mode = { "n", "x" },
  hint = "Find by name",
})
command("registers", function()
  local lines = {}
  local names = {}
  for name in pairs(keymap.registers) do
    names[#names + 1] = name
  end
  table.sort(names)
  for _, name in ipairs(names) do
    local value, what = keymap.registers[name]
    if value.kind == "keys" then
      what = "macro   " .. value.keys
    elseif value.kind == "parts" then
      local list = {}
      for i, t in ipairs(value.parts) do
        list[i] = t.name
      end
      what = "parts  " .. table.concat(list, ", ")
    elseif value.kind == "range" then
      local clips = 0
      for _, row in ipairs(value.rows) do
        clips = clips + #row
      end
      what = string.format(
        "time    %g beats on %d part%s, %d clip%s",
        value.length,
        #value.rows,
        #value.rows == 1 and "" or "s",
        clips,
        clips == 1 and "" or "s"
      )
    elseif value.kind == "notes" then
      what = string.format("notes   %d over %g beats", #value.notes, value.length)
    elseif value.kind == "pieces" then
      local notes, clips = 0, 0
      for _, piece in ipairs(value.pieces) do
        notes = notes + #(piece.value.notes or {})
        for _, row in ipairs(piece.value.rows or {}) do
          clips = clips + #row
        end
      end
      local things = notes > 0 and paw.util.amount(notes, "note") or paw.util.amount(clips, "clip")
      what = string.format(
        "pieces  %s over %s, %s",
        paw.util.amount(#value.pieces, "piece"),
        paw.util.amount(paw.edit.pieces_span(value), "beat"),
        things
      )
    elseif value.kind == "device" then
      what = "device  " .. value.device.kind
    else
      what = value.kind
    end
    lines[#lines + 1] = string.format('"%s  %s', name, what)
  end
  if #lines == 0 then lines[1] = "Nothing yanked or recorded yet." end
  paw.ui.page("Registers", lines)
end, { desc = "Show what the registers hold" })
command("changes", function()
  local lines = {}
  local list = keymap.changes()
  for i = #list, 1, -1 do
    local pos = list[i]
    local where = pos.beat
        and paw.time.format(pos.beat) .. "  " .. (pcall(api.part_get, pos.part) and api.part_get(pos.part, "name") or "(part gone)")
      or string.format("row %d  beat %g", pos[1], (pos[2] or 0) + 1)
    lines[#lines + 1] = string.format("%3d  %s", #list - i + 1, where)
  end
  if #lines == 0 then lines[1] = "No changes yet in this view. `g;` goes to where the last edit was." end
  paw.ui.page("Changes · " .. tostring(paw.ui.focused), lines)
end, { desc = "List where the focused view's project edits happened, newest first; `g;` and `g,` walk them" })
--- The exact place of the cursor on the empty time area of the arrange
--- view, added to `lines`: its bar, beat and ticks of 1/960 of a beat,
--- how far it is after its grid line when it is off the grid, and its
--- time from the start.
local function position(lines)
  local beat = cursor.beat
  local bar, unit, frac = api.tempo_bbt(paw.time.song_beat(beat))
  lines[#lines + 1] = { text = "Position  " .. paw.scope.format(beat), style = "Title" }
  lines[#lines + 1] =
    string.format("  bar %d, beat %d, tick %d of 960", bar + 1, unit + 1, math.min(959, math.floor(frac * 960 + 0.5)))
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
local function lane_words(part, c)
  local list = paw.lanes.clip_lanes(part)
  if #list < 2 then return "" end
  for _, lane in ipairs(list) do
    for _, take in ipairs(lane.takes) do
      if take.id == c.take then return ", lane " .. lane.name end
    end
  end
  return ""
end

--- What is under the cursor, in lines: what the view says first
--- (`view:describe()`: a fold or the scope in the arrange view), then the
--- clip and the part. With the view's `only`, its lines alone. Nil with
--- no part (`need_part` says why).
local function under_cursor(full)
  local view = paw.ui.views:get(paw.ui.focused)
  local first = view and view.describe and view:describe() or nil
  if first and first.only then return first end
  local part = need_part()
  if not part then return end
  local t, lines = part:get(), first or {}
  local clip = cursor.clip()
  if not clip and paw.ui.focused == "arrange" then position(lines) end
  if clip then
    local c = clip:get()
    -- A block of a subproject is titled with its mark, as the arrange view draws it.
    local title = c.kind == "nest" and paw.draw.g.nest .. c.name or "Clip  " .. c.name
    lines[#lines + 1] = { text = title, style = "Title" }
    lines[#lines + 1] = string.format(
      "  %s to %s, %g beats%s",
      paw.time.format(c.start),
      paw.time.format(c.start + c.length),
      c.length,
      c.muted and ", muted" or ""
    )
    for _, line in ipairs(paw.takes.describe(c, cursor.take())) do
      lines[#lines + 1] = "  " .. line
    end
    local bounced = paw.bounce.describe(c)
    if bounced then lines[#lines + 1] = "  " .. bounced end
    if c.kind == "nest" then
      -- A block of a subproject, and whether its frozen file is up to
      -- date (paw/freeze_block.tl).
      for _, line in ipairs(paw.nest.describe(c)) do
        lines[#lines + 1] = "  " .. line
      end
      local frozen = paw.freeze_block.describe(c.id)
      if frozen then lines[#lines + 1] = "  " .. frozen end
      lines[#lines + 1] = {
        text = "  znn enters it · " .. keymap.hint_key("<leader>zp") .. " makes its parts the song's",
        style = "Dim",
      }
    elseif c.kind == "midi" then
      lines[#lines + 1] = string.format("  %d notes%s", c.note_count, lane_words(part.id, c))
      if c.link then lines[#lines + 1] = string.format("  linked: %s, %d clips", c.link, c.link_count) end
      local plays = paw.modifiers.text(c.modifiers)
      if plays then lines[#lines + 1] = "  plays with " .. plays end
      -- A clip from a file outside the project, or a copy of one.
      if c.source then
        lines[#lines + 1] = string.format("  refers to %s%s", c.source, c.offline and " (missing)" or "")
      end
      if c.origin then lines[#lines + 1] = string.format("  copied from %s", c.origin) end
    elseif c.kind == "audio" then
      lines[#lines + 1] = string.format("  %s%s", paw.util.basename(c.file), lane_words(part.id, c))
      lines[#lines + 1] = string.format("  from %.3f s into the file, gain %+.1f dB", c.offset, c.gain)
      local warps = require("paw.onset_markers").describe(c)
      if warps then lines[#lines + 1] = "  " .. warps end
      for _, lost in ipairs(c.lost or {}) do
        lines[#lines + 1] = {
          text = string.format(
            "  lost while recording %s: %s to %s, silence in its place",
            t.name,
            paw.time.format(lost.beat),
            paw.time.format(lost.beat_end)
          ),
          style = "Warn",
        }
      end
    else
      lines[#lines + 1] = "  " .. (paw.clip_kinds.describe(c.id) or c.kind) .. lane_words(part.id, c)
    end
    lines[#lines + 1] = ""
  end
  lines[#lines + 1] = { text = "Part  " .. t.name, style = "Title" }
  -- A part or a chain from outside the project, or a copy of one.
  if t.source then lines[#lines + 1] = "  refers to " .. t.source end
  if t.origin then lines[#lines + 1] = "  copied from " .. t.origin end
  if t.chain_source then lines[#lines + 1] = "  devices from " .. t.chain_source end
  if t.chain_origin then lines[#lines + 1] = "  devices copied from " .. t.chain_origin end
  local kind = paw.part_kinds.describe(part.id)
  if kind then lines[#lines + 1] = "  kind    " .. kind end
  -- The page of `:info` names the keys of its meta, each with the module
  -- that keeps it.
  if full then
    local keys = {}
    for key in pairs(type(t.meta) == "table" and t.meta or {}) do
      keys[#keys + 1] = key
    end
    table.sort(keys)
    for _, key in ipairs(keys) do
      lines[#lines + 1] = string.format("  meta    %s (%s)", key, paw.meta.owner(key) or "no loaded module declares it")
    end
  end
  -- What the head of the part's row says of it (paw/heads.tl).
  for _, line in ipairs(paw.heads.describe(part.id)) do
    lines[#lines + 1] = "  " .. line
  end
  -- A frozen part: whether its file is up to date (paw/freeze.lua).
  local frozen = paw.freeze.describe(part.id)
  if frozen then lines[#lines + 1] = "  " .. frozen end
  -- What the components of the part column say of it (paw/partcolumn.tl).
  for _, line in ipairs(paw.partcolumn.describe(part.id)) do
    lines[#lines + 1] = "  " .. line
  end
  -- What the head of the part is, what feeds it and where it goes.
  for _, line in ipairs(head_kind.describe(part.id)) do
    lines[#lines + 1] = "  " .. line
  end
  for _, line in ipairs(paw.templates.describe(part.id)) do
    lines[#lines + 1] = "  " .. line
  end
  if t.input then lines[#lines + 1] = "  input   " .. t.input end
  for i, device in ipairs(part:devices()) do
    local d = device:get()
    lines[#lines + 1] =
      string.format("  %-8s%d. %s%s", i == 1 and "devices" or "", i, d.name, d.bypass and "  (bypassed)" or "")
  end
  -- MIDI with nothing to play it is silent: say so, and how to fix it.
  local midi = false
  for _, c in ipairs(not part.master and api.clip_list(part.id) or {}) do
    midi = midi or c.kind == "midi"
  end
  if midi and not kind and not (t.midi_output and t.midi_output.port) and paw.fx.preferred(part.id) == "instrument" then
    lines[#lines + 1] =
      { text = "  no instrument: its MIDI makes no sound. Press `a` and choose one (synth, a plugin)", style = "Warn" }
  end
  for _, lane in ipairs(api.lane_list(part.id)) do
    lines[#lines + 1] = string.format(
      "  automation  %s, %d points%s",
      lane.param or lane.target,
      lane.point_count,
      lane.enabled and "" or ", off"
    )
  end
  return lines
end
command("info", function()
  local lines = under_cursor(true)
  if lines then paw.ui.page(lines.title or "Under the cursor", lines) end
end, { desc = "Describe all that is under the cursor in a page: a fold or the scope, the clip, the part" })
-- `K` says it in a float next to the cursor, with its first title on the
-- border; `K` again puts the keys in the float.
command("describe", function()
  if paw.ui.hovered then return paw.ui.hover_enter() end
  local lines = under_cursor()
  if not lines then return end
  local title, head = lines.title, lines[1]
  if not title and type(head) == "table" and head.style == "Title" then
    title = head.text
    table.remove(lines, 1)
  end
  paw.ui.hover(title or "Under the cursor", lines)
end, {
  desc = "Describe what is under the cursor in a small float next to it; again, go into the float (`:info` shows a page)",
})
keymap.set("K", "describe", {
  desc = "Describe what is under the cursor; K again goes into the float",
  role = "describe",
})
command("wq", function(ctx)
  paw.commands.run("write", ctx.args)
  api.quit(0)
end, { desc = "Save the project and quit", key = "ZZ", hint = "Save and quit" })
command.alias("x", "wq")
paw.limit.reserve(paw.commands.get("wq").run)
command.alias("reg", "registers")
