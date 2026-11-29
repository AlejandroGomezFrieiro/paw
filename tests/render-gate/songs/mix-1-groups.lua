--- A song for the render gate: groups nested two deep, with a device on
--- each group.
local paw = require("paw")
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
local kick = mix.drum_part({ name = "Kick" })
local snare = mix.synth_part({ name = "Snare", volume = -6 }, { 50, 55 })
local bass = mix.synth_part({ name = "Bass", volume = -3 }, { 36, 36, 43, 41 })
local drums = paw.groups.make({ kick, snare }, "Drums")
drums:add_device("compressor", { threshold = -18, ratio = 4 })
drums.volume = -2
local band = paw.groups.make({ drums, bass }, "Band")
band:add_device("delay", { time = 375, feedback = 0.3, mix = 0.2 })
band.pan = -0.2
