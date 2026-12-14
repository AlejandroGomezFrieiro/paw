--- A stub of a singer: the producer `voice`, of tier kernel, that runs
--- no outside program. It gives back the notes it reads, with their lyrics,
--- and has the controls of a singer: a pitch curve and a breath curve over
--- the note, a vibrato with a switch, a gender value and the phonemes. A
--- lyric splits into its consonants and its vowel: the consonants start
--- a 12th of a beat before the note. `dofile` gives the function that defines it, and
--- that function gives the one that removes it.

local VOWELS = { a = true, e = true, i = true, o = true, u = true }

--- The phonemes of a lyric: each letter, the consonants before the first
--- vowel a 12th of a beat early.
local function split(lyric)
  local out, vowel = {}, false
  for ch in lyric:lower():gmatch("%a") do
    vowel = vowel or VOWELS[ch] == true
    out[#out + 1] = { phoneme = ch, tick = vowel and 0 or -paw.timegrid.TPQ / 12 }
  end
  return out
end

return function()
  paw.producers.define("voice", {
    tier = "kernel",
    ports = { { port = "in", type = "midi" }, { port = "out", out = true, type = "midi" } },
    run = function(run)
      local out = {}
      for i, n in ipairs(run.input.notes) do
        out[i] = { start = n.start, length = n.length, pitch = n.pitch, velocity = n.velocity, lyric = n.lyric }
        run:step()
      end
      return { notes = out }
    end,
    controls = {
      { key = "pitch", kind = "curve", unit = "cents", range = { -1200, 1200 }, over = "note", move = "bend" },
      { key = "breath", kind = "curve", unit = "dB", range = { -96, 0 }, over = "note", move = "pressure" },
      { key = "phonemes", kind = "phonemes", split = split },
      { key = "vib", kind = "record", fields = { depth = "c", rate = "Hz" }, toggle = "on" },
      { key = "gender", kind = "value", range = { -100, 100 }, step = 5, default = 0 },
    },
  })
  return function() paw.producers.remove("voice") end
end
