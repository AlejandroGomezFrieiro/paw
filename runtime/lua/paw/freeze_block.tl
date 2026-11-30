-- Freezing a block of a subproject: what the block plays into its row,
-- rendered to a file that the row then plays in place of the block, so
-- that the subproject's devices rest.
--
-- A block inside a subproject is rendered where a block of the song places
-- it: through the blocks that the window was entered through, or else the
-- first ones (`paw.api.block_path`), in the time of that place.
--
-- An edit inside the subproject does not render again: `K` and the status
-- line say that the block is stale, and `:freeze` makes it current again.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local type types = require("paw.types")

--- What `M.ask` takes: `tail`, the seconds rendered after the block's
--- end (2); `through`, for a block inside a subproject, the blocks that
--- place it in the song (the window's way in), outer first.
local record Options
  tail: number
  through: {integer}
end

--- `paw.freeze_block`: the reads of a freeze of a block, and the render
--- that freezing it bakes (`paw.freeze` bakes it). A freeze is a render
--- with replace: the file is a clip on the lane `Freeze` of the row, and
--- while it plays the kernel places nothing of the block. Its take keeps
--- the key of the kernel: the clips, the devices with the versions and
--- saved states of their plugins, the automation and mix of the parts of
--- the subproject, the place of the block in it, and the tempo over the
--- block and its tail, from its start. Two blocks with the same key share
--- one file.
local record M
  type Options = Options
end

local nest_name = api.nest_get as function(id: integer, key: string): string

local function block(id: integer): types.Clip
  local ok, c = pcall(api.clip_get, id) as (boolean, types.Clip)
  if ok and c.kind == "nest" then
    return c
  end
  return nil
end

--- True while block `clip` plays a file in place of its subproject.
function M.frozen(clip: integer): boolean
  return api.freeze_played(clip) == "frozen" or nil
end

--- The name of the subproject of block `clip`, or nil.
function M.name(clip: integer): string
  local c = block(clip)
  return c and nest_name(c.nest, "name")
end

--- The words of `state` for the freeze of `name`: "up to date", or
--- "stale: Ballad changed since: clips, tempo".
function M.words(name: string, state: types.FreezeState): string
  if not state.key then
    return nil
  end
  if #state.changed == 0 then
    return "up to date"
  end
  return "stale: " .. name .. " changed since: " .. table.concat(state.changed, ", ")
end

--- What `K` says of a frozen block: "frozen, up to date", "frozen,
--- stale: Ballad changed since: clips". Nil for a block that plays live.
function M.describe(clip: integer): string
  if not M.frozen(clip) then
    return nil
  end
  local state = api.freeze_state(nil, clip)
  local words = state and M.words(M.name(clip), state)
  return words and "frozen, " .. words or "frozen"
end

--- The render that freezing block `clip` bakes. A block inside a
--- subproject is rendered at the place in the song of `opts.through`,
--- else of the first blocks that place it.
function M.ask(clip: integer, opts?: Options): types.RenderBake
  if not block(clip) then
    error("no block of a subproject here: `:freeze` freezes a part or a block", 0)
  end
  return {block = clip, through = opts and opts.through or {}, tail = opts and opts.tail}
end

--- The names of the subprojects that have a frozen block that is stale,
--- for the status line. Empty when there is none.
function M.stale(): {string}
  return api.freeze_stale()
end

return M
