-- The pitch a note sings by itself, as OpenUtau works it out: the transition
-- into the note (its pitch points, `note.meta.utau.pp`) and its vibrato
-- (`note.meta.utau.vb`). Pure functions on note tables; the engine does the
-- same sums when it sings.
--
--   pp = { snap = true, pts = { { x_ms, y_tenths, shape }, ... } }
--     x in milliseconds from the note's start, y in tenths of a semitone
--     from the note's pitch; `shape` says how the line goes on to the next
--     point: 0 ease in and out, 1 straight, 2 ease in, 3 ease out. With
--     `snap` the first point starts at the previous note's pitch when that
--     note ends where this one starts.
--   vb = { on = true, length, period, depth, in, out, shift, drift, volume }
--     by name: length in % of the note (from its end), period in ms, depth
--     in cents, fade in and out in % of the vibrato, shift in % of a period,
--     drift in % of the depth, volume link in %. The vibrato sings only
--     with `on`; a field that is not there has its value of DEFAULT_VB.
--     `~` in the piano roll switches `on` (the `record` control `vb`).
local M = {}

--- OpenUtau's vibrato when it is switched on.
M.DEFAULT_VB = { 75, 175, 25, 10, 10, 0, 0, 0 }
M.VB_FIELDS = {
  { i = 1, key = "length", name = "Length", unit = "%", min = 0, max = 100, step = 0.5 },
  { i = 2, key = "period", name = "Period", unit = "ms", min = 64, max = 512, step = 1 },
  { i = 3, key = "depth", name = "Depth", unit = "c", min = 5, max = 200, step = 1 },
  { i = 4, key = "in", name = "Fade in", unit = "%", min = 0, max = 100, step = 0.5 },
  { i = 5, key = "out", name = "Fade out", unit = "%", min = 0, max = 100, step = 0.5 },
  { i = 6, key = "shift", name = "Shift", unit = "%", min = 0, max = 100, step = 0.5 },
  { i = 7, key = "drift", name = "Drift", unit = "%", min = -100, max = 100, step = 0.5 },
  { i = 8, key = "volume", name = "Volume link", unit = "%", min = 0, max = 100, step = 0.5 },
}

local copy = paw.util.copy

M.copy = copy

local clamp = paw.util.clamp
M.clamp = clamp

local function props(note) return note.meta and type(note.meta.utau) == "table" and note.meta.utau or {} end

--- The vibrato of the properties `p` of a note, as the list of the
--- values of VB_FIELDS, or nil when it is off.
function M.vb_of(p)
  local vb = p.vb
  if type(vb) ~= "table" or vb.on ~= true then return nil end
  local out = {}
  for _, f in ipairs(M.VB_FIELDS) do
    out[f.i] = tonumber(vb[f.key]) or M.DEFAULT_VB[f.i]
  end
  if out[1] <= 0 then return nil end
  return out
end

--- A note's vibrato, or nil when it has none.
function M.vb(note) return M.vb_of(props(note)) end

--- Set the vibrato of the properties `p` of a note from the list of the
--- values of VB_FIELDS, or switch it off with nil. Off keeps the values.
function M.set_vb(p, list)
  if not list then
    if type(p.vb) == "table" then p.vb.on = nil end
    if type(p.vb) ~= "table" or next(p.vb) == nil then p.vb = nil end
    return
  end
  local vb = { on = true }
  for _, f in ipairs(M.VB_FIELDS) do
    vb[f.key] = list[f.i]
  end
  p.vb = vb
end

return M
