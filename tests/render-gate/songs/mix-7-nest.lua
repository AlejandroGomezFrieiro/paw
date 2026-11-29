--- A song for the render gate: a subproject placed two times, once as
--- its master on a return row, and once as stems.
local paw = require("paw")
local api = paw.api
local mix = dofile("tests/render-gate/mix.lua")

paw.project.tempo = 120
mix.drum_part({ name = "Drums", volume = -6 }, 4)
local row = paw.add_part({ name = "Bridge" })
local stems = paw.add_part({ name = "Bridge stems" })
local nest = api.nest_add({ name = "Bridge", length = 8 })
for i, pitches in ipairs({ { 60, 64, 67 }, { 48, 55 } }) do
  local part = api.part_add({ name = "Part " .. i, nest = nest, volume = -6 * i })
  paw.part(part):add_device("synth", { attack = 0.005, release = 0.05 })
  local notes = {}
  for beat = 0, 7 do
    notes[#notes + 1] = { pitch = pitches[beat % #pitches + 1], start = beat, length = 0.6 }
  end
  api.clip_add(part, { start = 0, length = 8, notes = notes })
end
api.clip_add(row.id, { nest = nest, start = 0 })
api.clip_add(stems.id, { nest = nest, start = 8 })
paw.flush()
paw.nest.outputs(nest, stems.id, "stems")
