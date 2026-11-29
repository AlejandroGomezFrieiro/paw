--- A song for the render gate: a part of the song that sends into the row
--- that places a subproject, and a part of the subproject that sends into
--- a return of the subproject.
local paw = require("paw")
local api = paw.api
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
local lead = mix.synth_part({ name = "Lead", volume = -6 }, { 72, 76 }, 4)
local row = paw.add_part({ name = "Bridge" })
row:add_device("eq", {})
local nest = api.nest_add({ name = "Bridge", length = 8 })
local echo = api.part_add({ name = "Echo", nest = nest, volume = -3 })
paw.part(echo):add_device("delay", { time = 250, feedback = 0.3, mix = 1 })
local pad = api.part_add({ name = "Pad", nest = nest, volume = -9 })
paw.part(pad):add_device("synth", { attack = 0.005, release = 0.05 })
local notes = {}
for beat = 0, 7 do
  notes[#notes + 1] = { pitch = ({ 48, 55 })[beat % 2 + 1], start = beat, length = 0.6 }
end
api.clip_add(pad, { start = 0, length = 8, notes = notes })
api.clip_add(row.id, { nest = nest, start = 0 })
paw.flush()
paw.part(pad):send(paw.part(echo), -6)
lead:send(row, -9)
