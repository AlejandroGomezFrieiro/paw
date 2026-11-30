--- A song for the render gate: a frozen group, and a part that plays
--- into it and is held in its file.
local paw = require("paw")
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
local pad = mix.synth_part({ name = "Pad", volume = -6 }, { 55, 59, 62 })
pad:add_device("delay", { time = 375, feedback = 0.3, mix = 0.3 })
local strings = mix.synth_part({ name = "Strings", volume = -9 }, { 67, 71 })
local group = paw.groups.make({ pad, strings }, "Keys")
group:add_device("compressor", { threshold = -18, ratio = 3 })
mix.drum_part({ name = "Drums", volume = -4 })
paw.flush()
paw.freeze.freeze(group, { tail = 0, wait = true })
group.volume = -3
