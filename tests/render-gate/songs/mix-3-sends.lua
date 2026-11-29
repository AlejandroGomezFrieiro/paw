--- A song for the render gate: sends before and after the fader, two
--- returns, and a send into a group.
local paw = require("paw")
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
local lead = mix.synth_part({ name = "Lead", volume = -6 }, { 72, 74, 76, 79 })
local keys = mix.synth_part({ name = "Keys", volume = -9 }, { 60, 64 })
local pad = mix.synth_part({ name = "Pad", volume = -12 }, { 55, 59, 62 })
local group = paw.groups.make({ keys, pad }, "Keyboards")
group:add_device("eq", {})
local reverb = paw.add_part({ name = "Reverb", volume = -4 })
reverb:add_device("reverb", {})
local echo = paw.add_part({ name = "Echo", volume = -6 })
echo:add_device("delay", { time = 250, feedback = 0.4, mix = 1 })
lead:send(reverb, -9)
lead:send(echo, -12, { pre = true })
keys:send(reverb, -15, { pre = true })
lead:send(group, -18)
lead.volume = -8
