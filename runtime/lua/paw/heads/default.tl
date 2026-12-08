-- The heads of the core (paw/heads.tl), made of the pieces of
-- paw/heads/pieces.tl: the default head of a part, the return row's, the
-- master's, an automation lane's, the tempo lane's and a derived lane's.
-- A user replaces one with a head of the same name in init.lua:
--
--   paw.heads.define("default", { render = paw.heads.compose({ ... }) })
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
require("paw.heads.pieces")

local heads = require("paw.heads")
local type contracts = require("paw.contracts")

heads.keep_core_pieces()

-- A part: its badge and name, then the volume on one row, the bake, the
-- automation and the chips; under them the input's button (or the word of
-- a bus or a VCA) and the meter,
-- then the route, the sends and the input, as many as there are rows for.
local part_lines: {contracts.HeadLine | string} = {
  {left = {"badge", "name"}, right = {"volume", "bake", "automation", "chips"}},
  {left = {"input_button", "head_word", "meter"}, right = {}},
  "route",
  "sends",
  "input",
}
heads.builtin("default", {title = "Part", render = heads.compose(part_lines)})

-- The return row of a subproject: the lines of a part, where the name
-- says `⧉` and the places that the song plays the subproject in.
heads.builtin("nest", {title = "Return row", render = heads.compose(part_lines)})

-- An automation lane: `↳` and what it moves, then its value at the
-- cursor and whether it is read.
heads.builtin(
  "curve",
  {
    title = "Automation lane",
    render = function(ctx: contracts.HeadContext)
      ctx:line(0, {"name"}, {})
      ctx:piece("value", 1, 1, ctx.width - 2)
    end,
  }
)

-- The tempo lane: its name, then the tempo at the cursor.
heads.builtin(
  "tempo",
  {
    title = "Tempo lane",
    render = function(ctx: contracts.HeadContext)
      local w = math.max(1, ctx.width - 2)
      ctx.buf:text(1, 0, paw.util.fit("tempo", w), "PartHeader")
      ctx.buf:text(1, 1, paw.util.fit(string.format("%g bpm", paw.time.tempo_at(paw.cursor.beat)), w), "PartInfo")
    end,
  }
)

-- The master: its name, the volume on one row and the automation, then
-- its meter, with both sides, and its route.
heads.builtin(
  "master",
  {
    title = "Master",
    render = heads.compose(
      {
        {left = {"name"}, right = {"volume", "automation"}},
        "meter",
        "route",
        "sends",
      }
    ),
  }
)

-- A derived lane: its name, then the lanes that its producer reads and
-- how fresh it is.
heads.builtin(
  "script",
  {
    title = "Derived lane",
    render = heads.compose({{left = {"name"}, right = {"source", "stack", "bake"}}}),
  }
)

return heads
