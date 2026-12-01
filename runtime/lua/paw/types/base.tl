-- The shapes of the data that crosses `paw.api` that the kernel's schema
-- names by `x-teal` (runtime/lua/paw/types/schema.tl names them as
-- `base.Name`): they are here so that the generated records can name them,
-- and runtime/lua/paw/types.tl gives each as `types.Name`. It holds types
-- only.

local record base
  --- What an extension keeps in `meta` (of the project, a part, a clip, a
  --- device or a note): the extension's own data, any JSON value by name.
  --- The kernel keeps it and does not look in it.
  type Meta = {string: any}

  --- `midi`, `audio`, `nest`, or the name of a clip kind that an
  --- extension defines (`paw.kinds.define("clip", ...)`).
  type ClipKind = string

  --- The properties of a stream by name, each a flag, a count, a word, or
  --- a ratio `{n, d}`: `{ channels = 1 }`, `{ lyrics = true }`.
  type StreamProps = {string: boolean | integer | string | {integer}}

  --- One articulation of an attribute map (`attr_map::Art`), as a table;
  --- the map takes the `out` line alone too.
  record AttrArt
    out: string
    delay: number
  end

  enum AttrSend
    "change"
    "every"
  end

  --- A part's attribute map (`attr_map::AttrMap`, see attr_map.rs). As
  --- the kernel gives it, the keys of `by_type` are numbers written as text.
  record AttrMap
    send: AttrSend
    chase: {integer}
    default: string | AttrArt
    arts: {string: string | AttrArt}
    by_type: {string: string | AttrArt}
    attribute: boolean
    delay: number
  end

  --- The part of a subproject that a nest clip plays (`model::NestPlay`);
  --- the string "master" plays its mix.
  record NestPart
    part: integer
  end

  --- Each type of this file, as `paw.types` gives it.
  interface Types
    type Meta = Meta
    type ClipKind = ClipKind
    type StreamProps = StreamProps
    type AttrArt = AttrArt
    type AttrSend = AttrSend
    type AttrMap = AttrMap
    type NestPart = NestPart
  end
end

return base
