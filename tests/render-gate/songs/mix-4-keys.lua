--- A song for the render gate: a side-chain key from a part in another
--- group, and a device with several outputs that play into other parts.
local paw = require("paw")
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
local kit_part, kit = mix.drum_part({ name = "Kit" })
local hats = paw.add_part({ name = "Hats", volume = -6 })
local toms = paw.add_part({ name = "Toms", volume = -3 })
toms:add_device("delay", { time = 125, feedback = 0.2, mix = 0.3 })
paw.groups.make({ kit_part, hats, toms }, "Drums")
local bass = mix.synth_part({ name = "Bass", volume = -2 }, { 36, 38, 43, 41 })
local pad = mix.synth_part({ name = "Pad", volume = -10 }, { 60, 63, 67 })
paw.groups.make({ bass, pad }, "Music")
local comp = bass:add_device("compressor", { threshold = -30, ratio = 8, attack = 0.5, release = 40 })
comp:set_sidechain(kit_part)
local duck = pad:add_device("compressor", { threshold = -24, ratio = 4 })
duck:set_sidechain(kit_part, { pre = true })
kit:set_output(2, hats)
kit:set_output(4, toms)
