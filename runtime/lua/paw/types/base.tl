-- The shapes of the data that crosses `paw.api` that the kernel's schema
-- names by `x-teal` (runtime/types/paw/types/schema.d.tl names them as
-- `base.Name`): they are here so that the generated records can name them,
-- and runtime/lua/paw/types.tl gives each as `types.Name`. It holds types
-- only.

local record base
  --- What an extension keeps in `meta` (of the project, a part, a clip, a
  --- device or a note): the extension's own data, any JSON value by name.
  --- The kernel keeps it and does not look in it.
  type Meta = {string: any}

  --- A value of the state of the frontend that `paw.frontend.state`
  --- builds (its record `State` and its sections), which the kernel keeps
  --- and sends as it is (`frontend_push`, `frontend_parts`).
  record FrontendPayload
  end

  --- `midi`, `audio`, `nest`, or the name of a clip kind that an
  --- extension defines (`paw.kinds.define("clip", ...)`).
  type ClipKind = string

  --- A plain value that a kind serialized its data or a signal's body to
  --- (`model::KindValue`): a table of lists and maps of strings, numbers
  --- and booleans, saved as JSON. Teal cannot name a type that is a list
  --- or a map at each level, so the kind's `serialize` and `deserialize`
  --- give it its own type.
  type KindValue = any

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

  --- A part's attribute map (`model::AttrMap`, see model/attr_map.rs). As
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

  --- Where a bake is: being made, waiting for its moment or for room,
  --- held until the first edit, failed, or made.
  enum BakeState
    "running"
    "waiting"
    "held"
    "failed"
    "ready"
  end

  --- Why a bake is wanted, most first: the song plays it next, a window
  --- shows it, a render waits for it, or the rest of the project.
  enum BakeWhy
    "playing"
    "visible"
    "export"
    "background"
  end

  --- A hit region's action (`paw.roles`): its `kind` names the view's
  --- gesture for it, `view.gestures[kind]`. A view's own kind of hit adds
  --- what that gesture needs (`record FaderHit is types.Hit`).
  interface Hit
    kind: string
  end

  --- The properties of the role of a node of a scene, which the kernel
  --- keeps for the frontend and does not read.
  type SceneProps = {string: any}

  --- The drawing of a picture of a scene: the operations of
  --- `paw.canvas.paint`, each a list of its name and its numbers
  --- (`types.CanvasOp`).
  type PictureOps = {{string | number}}

  --- The rows that the view of a window needs at a width, as the layout
  --- of the kernel asks them (`paw.api.ui_arrange`): the number of the
  --- window's node and the width.
  type FitRows = function(node: integer, width: integer): integer

  --- The stamp of a window of a frame that the kernel asks after the
  --- windows before it are composed (`paw.api.ui_compose`): the number of
  --- the window in the frame, from 1.
  type StampOf = function(window: integer): string

  --- Each type of this file, as `paw.types` gives it.
  interface Types
    type Meta = Meta
    type FrontendPayload = FrontendPayload
    type ClipKind = ClipKind
    type KindValue = KindValue
    type StreamProps = StreamProps
    type AttrArt = AttrArt
    type AttrSend = AttrSend
    type AttrMap = AttrMap
    type NestPart = NestPart
    type BakeState = BakeState
    type BakeWhy = BakeWhy
    type Hit = Hit
    type SceneProps = SceneProps
    type PictureOps = PictureOps
    type FitRows = FitRows
    type StampOf = StampOf
  end
end

return base
