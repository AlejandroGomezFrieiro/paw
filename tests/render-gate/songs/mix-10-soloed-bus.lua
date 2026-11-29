--- A song for the render gate: a soloed group bus with a device, a return
--- that a member sends to, and a part outside the group.
local paw = require("paw")
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
local snare = mix.synth_part({ name = "Snare", volume = -6 }, { 50, 52 })
local toms = mix.synth_part({ name = "Toms", volume = -4 }, { 45, 47 })
local group = paw.groups.make({ snare, toms }, "Drums")
group:add_device("eq", {})
local lead = mix.synth_part({ name = "Lead", volume = -9 }, { 72, 74 })
local reverb = paw.add_part({ name = "Reverb", volume = -5 })
reverb:add_device("reverb", {})
snare:send(reverb, -9)
lead:send(reverb, -6)
group.solo = true
