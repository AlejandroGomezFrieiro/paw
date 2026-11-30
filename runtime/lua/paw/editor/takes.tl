local api = require("paw.api")
local util = require("paw.util")
local takes = require("paw.takes")
local lanes = require("paw.editor.lanes")
local type objects = require("paw.objects")
local type types = require("paw.types")

local type Context = lanes.Context
local type Provenance = takes.Provenance

--- `paw.editor.takes`: the takes and the comp of the clip that an editor
--- opens, for every editor of a lane. A clip that is a piece of a comp is
--- edited with the other pieces (`pieces`). The takes lane shows a row
--- for each take, a line over each piece, thick where the take plays. The
--- words for a take (`name`, `made_by`, `role`) are the same in each
--- editor. The keys that change the take are the editor's own.
local record M
end

local EPS = 1e-9

--- The pieces that `M.pieces` found, and the count of edits and the clip
--- then. A read of a clip with takes reads every take.
local record Found
  edits: integer
  clip: integer
  pieces: {types.Clip}
end
local found: Found = {pieces = {}}

local project_field = api.project_get as function(key: string): integer

--- The pieces of the comp of `clip`, in the order of their start: the clip
--- alone when it is a piece of no comp.
function M.pieces(clip: objects.Clip): {types.Clip}
  local edits = project_field("edits")
  if found.edits == edits and found.clip == clip.id then
    return found.pieces
  end
  local c = clip:get()
  local out: {types.Clip} = {}
  if c.comp then
    for _, other in ipairs(api.clip_list(c.part)) do
      if other.comp == c.comp then
        out[#out + 1] = other
      end
    end
    table.sort(out, function(a: types.Clip, b: types.Clip): boolean return a.start < b.start end)
  else
    out[1] = c
  end
  found = {edits = edits, clip = clip.id, pieces = out}
  return out
end

--- The piece of the comp of `clip` at a beat of the song, or nil.
function M.piece_at(clip: objects.Clip, beat: number): types.Clip
  for _, p in ipairs(M.pieces(clip)) do
    if beat >= p.start - EPS and beat < p.start + p.length - EPS then
      return p
    end
  end
  return nil
end

--- The name of take `k` of a clip with takes.
function M.name(list: takes.Takes, k: integer): string
  local entry = list.list[k]
  return entry and entry.name or ("take " .. k)
end

--- The first clip that a producer read, or nil when it read none or the
--- clip is gone.
function M.source_of(made: Provenance): types.Clip
  local id = made.inputs and made.inputs[1]
  if not id then
    return nil
  end
  local ok, source = pcall(api.clip_get, id) as (boolean, types.Clip)
  return ok and source or nil
end

--- The source of a derived take and who made it, in words.
function M.made_by(made: Provenance): string
  local source = M.source_of(made)
  return string.format(
    "This take was made from %s by %s%s.",
    source and source.name or (#(made.inputs or {}) == 0 and "nothing" or "a clip that is gone"),
    made.producer,
    made.seed and string.format(", seed %d", made.seed) or ""
  )
end

--- What kind of take an entry is: "source", or "derived" and its seed.
function M.role(entry: takes.Take): string
  local made = entry.provenance
  if not made then
    return "source"
  end
  return "derived" .. (made.seed and string.format(" · seed %d", made.seed) or "")
end

--- Draw the takes lane: a row for each take, a line over each piece,
--- thick where the take plays, dotted for a derived take, and its role at
--- the right. Gives the take that plays at the cursor and how many there are.
function M.draw(ctx: Context): string
  local pieces = M.pieces(ctx.clip)
  local list = pieces[1] and takes.of(pieces[1])
  local x0 = math.max(0, ctx.axis:x_of(0))
  if not list then
    ctx.buf:text(x0, 0, util.fit("one take", math.max(1, ctx.width - x0)), "Faint")
    return nil
  end
  local origin = ctx.clip.start
  for k = 1, math.min(#list.list, ctx.rows) do
    local y = k - 1
    local entry = list.list[k]
    local derived = entry.provenance ~= nil
    for _, p in ipairs(pieces) do
      local a = math.max(0, ctx.axis:x_of(p.start - origin))
      local b = math.min(ctx.width, ctx.axis:x_of(p.start + p.length - origin))
      if b > a then
        local _, playing = takes.count(p)
        local glyph = derived and "┈" or (playing == k and "━" or "─")
        ctx.buf:fill(a, y, b - a, 1, glyph, playing == k and ctx.hue.fg or "Faint")
      end
    end
    ctx.buf:text(x0, y, tostring(k), ctx.hue.fg)
    local said = M.role(entry)
    ctx.buf:text(math.max(0, ctx.width - api.str_width(said) - 1), y, said, "Faint")
  end
  local here = M.piece_at(ctx.clip, origin + ctx.cursor) or ctx.clip:get()
  local _, playing = takes.count(here)
  return string.format("%d/%d", playing, #list.list)
end

lanes.define(
  {
    name = "takes",
    label = function(): string return "Takes" end,
    short = function(): string return "take" end,
    draw = M.draw,
  }
)

return M
