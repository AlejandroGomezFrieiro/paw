-- The project builder: `T.start(spec)` gives a fresh session in the state
-- that `spec` describes, through paw's own API. tests/suite.lua loads this
-- file with `dofile` and calls it with `T`.
local api = paw.api

--- Milliseconds in which paw looks at its MIDI ports again: it then tells
--- that a test port went, in the test that had it and not in the next one.
local PORT_LOOK = 400

local function add_parts(list)
  local made = {}
  for _, spec in ipairs(list) do
    local part = paw.add_part({ name = spec.name })
    for _, clip in ipairs(spec.clips or {}) do
      part:add_clip(clip)
    end
    made[#made + 1] = part
  end
  return made
end

--- Put the session in the state of `spec`, after `T.fresh()` and
--- `<Esc><Esc>` (`T.start(spec)` does all three). Fields, all optional,
--- applied in this order:
--- `engine` (true, or the arguments of `api.engine_restart`; a table is put
--- back with `{}` after the test), `read_errors` (the errors the test makes
--- count as read when it ends), `hide` (names of views to hide), `opts`
--- (values for `paw.opt`, in no fixed order), `tempo`, `reset` (a function
--- that runs now and again after the test), `setup` (a function that runs
--- now, before the parts), `parts` (a list of `{ name, clips = { <the
--- options of add_clip> } }`), `cursor` (`{ part = <place in parts>, beat =
--- n }`) and `checkpoint` (nothing to undo before the test). The arrange
--- view has the focus. Gives the list of parts.
return function(T)
  return function(spec)
    if spec.engine then
      api.engine_restart(spec.engine == true and {} or spec.engine)
      if spec.engine ~= true then
        T.after(function()
          api.engine_restart({})
          if spec.engine.test_midi then T.advance(PORT_LOOK) end
        end)
      end
    end
    if spec.read_errors then
      T.after(function() paw.emit("command.pre", { name = "messages", command = "messages", args = {} }) end)
    end
    for _, name in ipairs(spec.hide or {}) do
      paw.ui.hide(name)
    end
    for name, value in pairs(spec.opts or {}) do
      paw.opt[name] = value
    end
    if spec.tempo then paw.project.tempo = spec.tempo end
    if spec.reset then
      spec.reset()
      T.after(spec.reset)
    end
    if spec.setup then spec.setup() end
    local made = add_parts(spec.parts or {})
    paw.ui.focus("arrange")
    if spec.cursor then
      paw.cursor.set_part(made[spec.cursor.part or 1])
      paw.cursor.set_beat(spec.cursor.beat or 0)
    end
    paw.flush()
    if spec.checkpoint then api.undo_checkpoint() end
    return made
  end
end
