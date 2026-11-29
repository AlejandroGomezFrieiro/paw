--- A song for the render gate: a part with a MIDI lane and an audio lane
--- that play through the same devices. The first argument is a folder for
--- the audio file.
local paw = require("paw")
local mix = dofile("tests/render-gate/mix.lua")
local media = ...

paw.project.tempo = 120
local bass = mix.synth_part({ name = "Bass", volume = -4 }, { 36, 36, 43, 41 }, 1)
bass:add_device("compressor", { threshold = -20, ratio = 3 })
bass:add_clip({ name = "bass DI", start = 4, length = 4, file = mix.saw_wav(media .. "/bass-di.wav", 2, 220) })
mix.drum_part({ name = "Drums", volume = -6 })
