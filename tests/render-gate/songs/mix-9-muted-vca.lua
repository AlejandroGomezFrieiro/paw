--- A song for the render gate: a muted VCA over two parts, beside a part
--- that it does not hold.
local paw = require("paw")
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
local kick = mix.drum_part({ name = "Kick", volume = -4 })
local bass = mix.synth_part({ name = "Bass", volume = -3 }, { 36, 43 })
local keys = mix.synth_part({ name = "Keys", volume = -8 }, { 60, 64, 67 })
local vca = paw.vca.make({ bass, keys }, "Harmony")
vca.volume = -2
vca.mute = true
kick.pan = 0.2
