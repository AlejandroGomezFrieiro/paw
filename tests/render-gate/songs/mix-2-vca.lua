--- A song for the render gate: a VCA over three parts, with fader
--- automation on the VCA and on one of its members.
local paw = require("paw")
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
local kick = mix.drum_part({ name = "Kick" })
local bass = mix.synth_part({ name = "Bass", volume = -4 }, { 36, 43 })
local keys = mix.synth_part({ name = "Keys", volume = -8, pan = 0.3 }, { 60, 64, 67 })
local lead = mix.synth_part({ name = "Lead", volume = -10 }, { 72, 76 })
local rhythm = paw.vca.make({ kick, bass, keys }, "Rhythm")
rhythm.volume = -3
rhythm:automate("volume"):set_points({ { 0, -12 }, { 4, 0 }, { 8, -6 } })
bass:automate("volume"):set_points({ { 0, 0 }, { 6, -9 } })
lead.pan = -0.4
