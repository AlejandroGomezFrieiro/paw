-- `paw.attr`: the MIDI 2.0 attribute a note may carry on its start, and
-- the articulations of the Note On Orchestral Articulation Profile
-- (M2-123) that are the attribute's commonest use.
--
--   note.attr = { type = 0x11, data = 0xA000 }   -- on a note; nil for none
--   paw.attr.m2("11.A")                -- { type = 0x11, data = 0xA000 }: pizzicato
--   paw.attr.m2("10.23")               -- legato, its variation 3 ("10.2.3" too)
--   paw.attr.m2("11.A", { direction = "up", string = 4 })
--   paw.attr.m2({ type = 0x11, data = 0xA000 })   -- "11.A"
--   paw.attr.parts(attr)               -- { type, subclass, variation, direction, reset, string }
--   paw.attr.describe(attr)            -- { code = "11.A", tag = "pz", name = "Pizzicato", ... }
--   paw.attr.tag(attr)                 -- "pz": the tag alone, for the piano roll
--   paw.attr.delay_of(part, attr)     -- milliseconds the part's attr_map moves such a note: -80
--
-- A code is the classification (the attribute type, 10 to 1F in hex), a
-- dot, the subclass (one hex digit), and the variation (one more hex
-- digit) when it is not 0: "11.A" is classification 0x11 (staccatos and
-- shorts), subclass A (pizzicato); "10.23" legato, variation 3. Its sixteen bits of data are, from the top:
-- subclass 4, variation 4, direction 2, reserved 2, reset round robin 1,
-- string 3 (Figure 1 of M2-123). Types 0x1A to 0x1F are a library's own
-- articulations; 0x18 and 0x19 are reserved. Other types are not
-- articulations: 3 is a pitch in 7.9 (semitones and 512ths), 1 is a
-- manufacturer's and 2 a profile's own.
--
-- The core keeps and plays the attribute; what an instrument is told for
-- one it does not take (keyswitches, controllers) is the part's
-- `attr_map` (docs/reference/lua-objects.md). The kernel keeps the names of
-- the profile and the short tags for the piano roll
-- (crates/paw-types/src/articulation.rs); an articulation map may name them
-- its own way.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local type types = require("paw.types")
local type Attr = types.NoteAttr
local api = require("paw.api")

--- The fields of an attribute's data.
local record Parts
  type: integer
  data: integer
  subclass: integer
  variation: integer
  direction: integer
  reset: boolean
  string: integer
end

--- What `m2` adds to a code.
local record Options
  variation: integer
  direction: string | integer
  string: integer
  reset: boolean
end

--- Something with an id: a part object.
local interface HasId
  id: integer
end

local record M
end

local DIRECTIONS: {string: integer} = {down = 1, up = 2}

local function is_m2(kind: integer): boolean
  return kind >= 0x10 and kind <= 0x1F
end

--- The fields of an attribute's data, as M2-123 lays them out: `{ type,
--- data, subclass, variation, direction, reset, string }`. Nil for none.
function M.parts(attr: Attr): Parts
  if not attr or (attr.type or 0) == 0 then
    return nil
  end
  local data = attr.data or 0
  return {
    type = attr.type,
    data = data,
    subclass = math.floor(data / 4096) % 16,
    variation = math.floor(data / 256) % 16,
    direction = math.floor(data / 64) % 4,
    reset = math.floor(data / 8) % 2 == 1,
    string = data % 8,
  }
end

--- An articulation's code as an attribute, or an attribute as its code
--- (nil when it is not an articulation of M2-123). `opts` adds what a
--- code leaves out: `variation` (0 to 15), `direction` ("down", "up", 1
--- or 2), `string` (1 to 7, highest first), `reset` (round robin).
function M.m2(code: string | Attr, opts?: Options): string | Attr
  if code is Attr then
    local p = M.parts(code)
    if not p or not is_m2(p.type) then
      return nil
    end
    local out = string.format("%X.%X", p.type, p.subclass)
    if p.variation > 0 then
      out = out .. string.format("%X", p.variation)
    end
    return out
  end
  local c, s, v = tostring(code):upper():match("^%s*(1%x)%.(%x)%.?(%x?)%s*$")
  if not c then
    error("an articulation's code is like 11.A or 10.23, not " .. tostring(code), 2)
  end
  opts = opts or {}
  local variation = v ~= "" and tonumber(v, 16) as integer or opts.variation or 0
  local dir = opts.direction
  local direction = (dir is string and DIRECTIONS[dir]) or tonumber(dir) as integer or 0
  local data = tonumber(s, 16) as integer * 4096 + variation % 16 * 256 + direction % 4 * 64 + (
    opts.reset and 8 or 0
  ) + (opts.string or 0) % 8
  return {type = tonumber(c, 16) as integer, data = data}
end

--- What an attribute is, for people: `{ code, tag, name, class, text }`
--- (`code` and `class` only for articulations), where `tag` is a few
--- letters for the piano roll and `text` one line for `K`. Nil for none.
--- The kernel keeps the names (`paw.api.attr_describe`).
function M.describe(attr: Attr): types.AttrDescription
  return api.attr_describe(attr)
end

--- The `tag` of `describe` alone: the few letters that the piano roll
--- writes on a note. Nil for none.
function M.tag(attr: Attr): string
  return api.attr_tag(attr)
end

--- The milliseconds that a note with `attr` (nil for none) on `part` plays
--- early (below 0) or late, from the `attr_map` of the part. So a library
--- that speaks slowly still sounds on the beat. 0 without a map.
function M.delay_of(part: integer | HasId, attr?: Attr): number
  return api.part_attr_delay(part is HasId and part.id or part as integer, attr)
end

--- The same attribute: both none, or the same type and data.
function M.same(a?: Attr, b?: Attr): boolean
  local ta, tb = a and a.type or 0, b and b.type or 0
  if ta == 0 or tb == 0 then
    return ta == tb
  end
  return ta == tb and (a.data or 0) == (b.data or 0)
end

return M
