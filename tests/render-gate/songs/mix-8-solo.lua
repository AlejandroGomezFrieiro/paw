--- A song for the render gate: a soloed part in a group, a soloed VCA,
--- and a muted return.
local paw = require("paw")
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
local kick = mix.drum_part({ name = "Kick" })
local snare = mix.synth_part({ name = "Snare", volume = -6 }, { 50 })
paw.groups.make({ kick, snare }, "Drums")
local bass = mix.synth_part({ name = "Bass", volume = -3 }, { 36, 43 })
local keys = mix.synth_part({ name = "Keys", volume = -8 }, { 60, 64, 67 })
local lead = mix.synth_part({ name = "Lead", volume = -9 }, { 72, 74 })
local reverb = paw.add_part({ name = "Reverb" })
reverb:add_device("reverb", {})
local echo = paw.add_part({ name = "Echo" })
echo:add_device("delay", { time = 250, feedback = 0.3, mix = 1 })
snare:send(reverb, -6)
keys:send(echo, -9)
lead:send(echo, -9)
local vca = paw.vca.make({ keys, bass }, "Harmony")
snare.solo = true
vca.solo = true
echo.mute = true
