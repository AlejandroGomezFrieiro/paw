local paw = require("paw")

--- Helpers for the songs of the mix in the render gate (tools/render-gate.lua):
--- parts that play a short figure, and an audio file made with no sine, so
--- that each file has the same bytes on each machine.
local M = {}

--- A part with a synth and one clip of `pitches`, one note each beat,
--- repeated for `bars` bars. `opts` go to `paw.add_part`.
function M.synth_part(opts, pitches, bars)
  local part = paw.add_part(opts)
  part:add_device("synth", { attack = 0.005, release = 0.05, cutoff = 1800 })
  local notes = {}
  for beat = 0, (bars or 2) * 4 - 1 do
    notes[#notes + 1] = { pitch = pitches[beat % #pitches + 1], start = beat, length = 0.7, velocity = 90 }
  end
  part:add_clip({ name = opts.name, start = 0, length = (bars or 2) * 4, notes = notes })
  return part
end

--- A part with the drum kit and a beat of kick, snare and hats for `bars` bars.
function M.drum_part(opts, bars)
  local part = paw.add_part(opts)
  local kit = part:add_device("drums")
  local notes = {}
  for step = 0, (bars or 2) * 8 - 1 do
    local pitch = ({ 36, 42, 38, 42 })[step % 4 + 1]
    notes[#notes + 1] = { pitch = pitch, start = step * 0.5, length = 0.25, velocity = 100 }
  end
  part:add_clip({ name = opts.name, start = 0, length = (bars or 2) * 4, notes = notes })
  return part, kit
end

local function u16(v) return string.char(v % 256, math.floor(v / 256) % 256) end
local function u32(v) return u16(v % 65536) .. u16(math.floor(v / 65536)) end

--- Write a 16-bit stereo WAV of a falling saw wave, `seconds` long at 48 kHz,
--- at `path`, and return the path.
function M.saw_wav(path, seconds, period)
  local data = {}
  local frames = math.floor(seconds * 48000)
  for i = 0, frames - 1 do
    local v = 1 - 2 * ((i % period) / period)
    local s = math.floor(v * 0.4 * (1 - i / frames) * 32767 + 0.5)
    local word = u16(s < 0 and s + 65536 or s)
    data[#data + 1] = word .. word
  end
  local body = table.concat(data)
  local file = assert(io.open(path, "wb"))
  file:write("RIFF", u32(36 + #body), "WAVEfmt ", u32(16), u16(1), u16(2), u32(48000), u32(48000 * 4), u16(4), u16(16))
  file:write("data", u32(#body), body)
  file:close()
  return path
end

return M
