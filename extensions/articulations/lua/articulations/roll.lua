-- The piano roll set up by a part's map: the playable range shaded, the
-- keyswitch rows labelled with their articulations, each note's tag and
-- colour, a band of the articulation in time above the ruler, the pen new
-- notes are entered with, and `K` saying what a note plays.
local api = paw.api
local util = paw.util
local art = require("articulations")
local m2 = art.m2

local M = {}
local roll = paw.ui.views:get("pianoroll")

local function palette() return paw.theme.palette end

local function styles()
  local c, mix = palette(), paw.draw.mix
  paw.ui.hl("ArtOutOfRange", { fg = c.line, bg = "#08090b" })
  paw.ui.hl("ArtUncomfortable", { fg = c.line, bg = mix(c.bg, "#08090b", 0.5) })
  paw.ui.hl("ArtKeyswitchRow", { fg = c.line, bg = mix(c.bg, c.accent, 0.07) })
  paw.ui.hl("ArtBand", { fg = c.dim, bg = c.bg_alt })
  paw.ui.hl("ArtBandEdge", { fg = c.line_hi, bg = c.bg_alt })
end
styles()

--- The keyswitch keys of a map: `{ [pitch] = art }`.
function M.keyswitch_keys(map)
  if map.keyswitch_keys then return map.keyswitch_keys end
  local keys = {}
  map.keyswitch_keys = keys
  for _, a in ipairs(map.arts) do
    for _, e in ipairs(a.events) do
      if (e.type == "note" or e.type == "hold") and not keys[e.key] then keys[e.key] = a end
    end
  end
  return keys
end

local function inside(range, pitch) return range and pitch >= range[1] and pitch <= range[2] end

--- What a map says of a row: a keyswitch's label, or a shade outside the
--- playable or comfortable range.
function M.row(map, pitch)
  local keys = M.keyswitch_keys(map)
  local a = keys[pitch]
  if a then return { label = a.tag, style = paw.draw.hue(a.colour).note, shade = "ArtKeyswitchRow", art = a } end
  if inside(map.keyswitches, pitch) then return { shade = "ArtKeyswitchRow" } end
  if map.range and not inside(map.range, pitch) then return { shade = "ArtOutOfRange" } end
  if map.comfortable and not inside(map.comfortable, pitch) then return { shade = "ArtUncomfortable" } end
end

roll.rows("articulations", function(pitch, part)
  local map = art.map_of(part)
  return map and M.row(map, pitch)
end)

-- The tags and colours of the notes, over the roll's own notes.
paw.editor.layer("articulations", 22, function(L)
  for _, portion in ipairs(L.portions) do
    local part = portion.part
    local set = paw.ui.focused == "pianoroll" and paw.selection.get()
    local by_clip = paw.selection.notes(set)
    local chosen = by_clip and by_clip[portion.id] or {}
    local first = by_clip and #set.members > 1 and set.members[set.primary].ref
    local shown, places = portion.clip:notes({
      from = L.from - portion.offset,
      to = L.to - portion.offset,
      low = math.max(0, L.top - L.rows + 1),
      high = L.top,
    })
    for k, note in ipairs(shown) do
      local attr = art.attr_of(note)
      if attr then
        local tag, a = art.tag_of(part, note)
        local row = L.top - note.pitch
        local x0, x1 = L.x(note.start + portion.offset), L.x(note.start + portion.offset + note.length)
        local nw = math.max(1, x1 - x0)
        local at_cursor = L.under_portion and L.under_portion.id == portion.id and places[k] == L.under_place
        local style
        if at_cursor then
          style = "NoteCursor"
        elseif chosen[note.id] then
          style = first.owner == portion.id and first.id == note.id and "VisualPrimary" or "Visual"
        else
          style = paw.draw.note_style(paw.draw.hue(a and a.colour or art.maps.colour()), note.velocity)
          L.roll:fill(x0, row, nw, 1, " ", style)
          L.roll:text(x0, row, paw.draw.g.clip_start, style)
        end
        if nw >= 3 and tag then L.roll:text(x0 + 1, row, util.fit(tag, nw - 1):gsub("%s+$", ""), style) end
      end
    end
  end
end)

--- The articulation of the active clip in time, as segments `{ from, to,
--- tag, art }` (roll beats): the top line's, a new segment where it changes.
function M.segments(clip)
  local c = clip:get()
  local default = art.default_of(c.part)
  local out = {}
  local notes = clip:notes()
  -- The top line: of the notes that start together, the highest.
  local tops = {}
  for _, n in ipairs(notes) do
    local last = tops[#tops]
    if last and math.abs(last.start - n.start) < 1e-9 then
      if n.pitch > last.pitch then tops[#tops] = n end
    else
      tops[#tops + 1] = n
    end
  end
  for _, n in ipairs(tops) do
    local tag, a = art.tag_of(c.part, n)
    if not tag then
      tag, a = default and default.tag, default
    end
    tag = tag or "·"
    local last = out[#out]
    if last and last.tag == tag then
      last.to = n.start + n.length
    else
      if last then last.to = math.max(last.to, n.start) end
      out[#out + 1] = { from = n.start, to = n.start + n.length, tag = tag, art = a }
    end
  end
  return out
end

roll.band("articulations", 10, {
  title = "art",
  active = function(clip)
    local c = clip:get()
    return art.map_of(c.part) ~= nil
  end,
  paint = function(buf, B)
    buf:fill(0, 0, B.width, 1, " ", "ArtBand")
    local line = paw.opt.ascii and "-" or "─"
    local edge = paw.opt.ascii and "|" or "│"
    for _, s in ipairs(M.segments(B.clip)) do
      local x0, x1 = B.x(s.from), B.x(s.to)
      if x1 > 0 and x0 < B.width then
        local style = s.art and paw.draw.hue(s.art.colour).fg or "ArtBand"
        buf:fill(math.max(0, x0), 0, math.max(0, math.min(B.width, x1) - math.max(0, x0)), 1, line, style)
        if x0 >= 0 then buf:text(x0, 0, edge .. s.tag, style) end
      end
    end
    -- The pen, at the right.
    local pen = art.pen(B.data.part)
    if pen then
      local text = " pen " .. (pen.art and pen.art.tag or m2.code(pen.attr)) .. " "
      buf:text(math.max(0, B.width - api.str_width(text)), 0, text, "ArtBandEdge")
    end
  end,
})

--- What the part sends for the articulation `a`: the line of its downgrade
--- map (in paw's key names), and ", key N" for the keyswitches in that line.
--- With no entry in the downgrade map, the map's own line and no key.
local function sent_of(part, a)
  local sends = art.attr_map(part)
  local entry = sends and sends.arts and sends.arts[a.code]
  if type(entry) == "table" then entry = entry.out end
  if not entry then return a.send or a.out, "" end
  local out = entry
  local keys = {}
  for _, e in ipairs(art.maps.events(out) or {}) do
    if e.type == "note" or e.type == "hold" then keys[#keys + 1] = e.key end
  end
  if #keys == 0 then return out, "" end
  return out, (#keys == 1 and ", key " or ", keys ") .. table.concat(keys, " ")
end

--- The lines of `K` that say the articulation a note plays on a part with
--- `map`; nil to leave it to the roll's own line.
local function articulation_lines(note, part, map)
  local attr = art.attr_of(note)
  if not attr then
    local d = art.default_of(part, map)
    local sent = ""
    if d then
      local send, numbers = sent_of(part, d)
      if numbers ~= "" then sent = ", sent as " .. send .. numbers end
    end
    local lines =
      { "  articulation  none: the part's default plays, " .. (d and d.name or "?") .. sent, articulation = true }
    local delay = d and d.delay or map.delay
    if delay then lines[2] = "  delay         " .. art.maps.delay_text(delay) end
    return lines
  end
  local a, exact = art.resolve(map, attr)
  if not a then
    return { "  articulation  " .. m2.describe(attr) .. ", which " .. map.name .. " cannot play", articulation = true }
  end
  -- As the map writes it; in paw's key names too when they differ (a map
  -- whose `middle_c` is C3, a part whose keyswitches are shifted).
  local send, numbers = sent_of(part, a)
  local sent = a.out ~= "" and ", sent as " .. a.out or ""
  if send ~= "" and send ~= a.out then
    sent = a.out ~= "" and (", sent as " .. send .. " (" .. a.out .. " in the map)") or (", sent as " .. send)
  end
  sent = sent .. numbers
  local how = exact and "" or ", played as " .. a.name .. " (" .. a.code .. ") by M2-123's fallback"
  local lines = {
    "  articulation  " .. (exact and a.name .. " (" .. a.code .. ")" or m2.describe(attr)) .. how .. sent,
    articulation = true,
  }
  local delay = a.delay or map.delay
  if delay then
    lines[2] = "  delay         " .. art.maps.delay_text(delay) .. (a.delay and "" or " (the instrument's)")
  end
  return lines
end

--- The line of a note that the instrument does not sound, or not each time.
local function silence_line(note, part)
  local diagnostics = require("articulations.diagnostics")
  local told = diagnostics.silent_of(part, { note })[1]
  if not told or told.silent == "switch" then return nil end
  local when = told.silent == "always" and "none: " or "not each time: "
  return "  sound         " .. when .. diagnostics.silent_text(note.pitch, told)
end

roll.describer("articulations", function(note, portion)
  local part = portion and portion.part
  if not part then return nil end
  local map = art.map_of(part)
  local silence = silence_line(note, part)
  if not map then return silence and { silence } end
  local lines = articulation_lines(note, part, map)
  local sounds = map.sounds and note.pitch + map.sounds
  if sounds and sounds >= 0 and sounds <= 127 then lines.heading = "(sounds " .. paw.music.name(sounds) .. ")" end
  local hides = art.maps.hides(map.file)
  if hides then lines[#lines + 1] = "  map           " .. hides end
  if silence then lines[#lines + 1] = silence end
  local unchecked = art.maps.unchecked(map)
  if unchecked then lines[#lines + 1] = "  map           " .. map.name .. ", " .. unchecked end
  return lines
end)

--- The names of articulations that the pencil completes for a part: the
--- names of its map, or the words libraries use without a map.
local function names_of(part)
  local map = art.map_of(part)
  local out, seen = {}, {}
  local function add(name)
    if name and not seen[name] then
      seen[name], out[#out + 1] = true, name
    end
  end
  if map then
    for _, a in ipairs(map.arts) do
      add(a.id)
      add(a.name)
    end
  else
    for _, w in ipairs(m2.words) do
      add(w[1])
    end
  end
  add("none")
  return out
end

--- `a` in the pencil of the piano roll: an articulation on the notes being
--- drawn, asked by name.
local function articulate()
  local clip = roll:clip()
  if not clip then return end
  local part = api.clip_get(clip.id).part
  local names = names_of(part)
  paw.ui.input({
    prompt = "Articulation: ",
    mode = "i",
    complete = function(typed)
      local out = {}
      for _, k in ipairs(names) do
        if k:lower():find(typed:lower(), 1, true) == 1 then out[#out + 1] = k end
      end
      return out
    end,
  }, function(text)
    local pen = paw.roll_draw.pen()
    if #pen == 0 then return end
    local map = art.map_of(part)
    local choice, why = art.lookup(map, text)
    if choice == nil then return paw.notify(why or ("no articulation " .. text), "warn") end
    local pitches = {}
    for i, d in ipairs(pen) do
      d.fields = art.attr_fields(
        { pitch = d.pitch, start = d.start, length = d.length, velocity = d.velocity },
        choice and choice.attr or nil
      )
      pitches[i] = paw.music.name(d.pitch)
    end
    paw.notify(text .. " on " .. table.concat(pitches, " "))
    paw.roll_draw.shown()
  end)
end

paw.roll_draw.key("a", {
  desc = "An articulation on the note: asked by name, from the part's map",
  run = function() articulate() end,
})

-- New notes take the pen of their part.
roll.entering("articulations", function(note, clip)
  local pen = art.pen(clip:get().part)
  if pen then
    for k, v in pairs(art.attr_fields(note, pen.attr)) do
      note[k] = v
    end
  end
end)

return M
