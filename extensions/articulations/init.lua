-- Articulations for paw: which way each note is played, kept on the note as
-- its MIDI 2.0 attribute, named per instrument by `.art.toml` maps, and
-- told to MIDI 1.0 instruments by keyswitches, controllers or programs.
-- See README.md beside this file.
paw.option.define("art_from_notation", true) -- a mark or technique written in the score sets the notes' articulation

require("articulations")

require("articulations.roll")
require("articulations.commands")
require("articulations.diagnostics").schedule()
require("articulations.measure")
require("articulations.linked")
local stale = require("articulations.stale")

-- The score shows the articulations and sets them, when the notation
-- extension is loaded, before or after this one (its manifest: optional).
require("articulations.notation")

paw.health.register("articulations", function(h)
  local maps = require("articulations.maps")
  maps.forget()
  local list = maps.list()
  h.ok(#list .. " articulation maps: `:art.maps` lists them")
  for _, f in ipairs(list) do
    local _, err = maps.load(f.file, f.id)
    if err then h.warn(paw.util.tilde(f.file) .. " does not read: " .. err) end
    local hides = maps.hides(f.file)
    if hides then h.info(hides) end
  end
  for _, entry in ipairs(stale.list()) do
    h.warn("a map differs from its file: " .. entry)
  end
end, { desc = "the articulation maps" })
