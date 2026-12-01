-- What the arrange view (paw/views/arrange.tl) draws of one part: the
-- props of its clips, each drawn by the look of its kind
-- (`paw.clip_kinds.look`, the built-in looks in paw/views/clip_looks.tl).
-- The head of the part's row is in paw/heads.tl.
-- Nothing here knows where the view scrolls: the view places what this
-- module draws, and gives it the time axis (paw/axis.tl) and how far into
-- its first cell each clip begins (`phase`), so that what is drawn in a
-- clip's cells is under the ruler's beats.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local axis = require("paw.axis")
local modifiers = require("paw.modifiers")
local clip_kinds = require("paw.clip_kinds")
local clip_looks = require("paw.views.clip_looks")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type DrawModule = require("paw.draw")
local type roles = require("paw.roles.arrange")
local type Buf = contracts.Buf
local type Part = types.Part
local type Clip = types.Clip
local type Hue = DrawModule.Hue
local type Axis = axis.Axis

local draw = paw.draw

local record M
  places_text: function(nest: integer): string
  notes_line: function(clip: Clip, width: integer, ax: Axis, at: number): string
  cuts: function(clip: Clip, from: number, to: number): number, number
  clip_props: function(
    clip: Clip,
    part: Part,
    hue: Hue,
    kind: string,
    ax: Axis,
    at: number,
    member?: string,
    from?: number,
    to?: number,
    colour?: string
  ): roles.ClipProps
  take_body: function(
    props: roles.ClipProps, clip: Clip, take: integer, key: string, colour: string, active: boolean, ax: Axis
  )
  waves: function(clip: Clip): boolean
  keeps_look: function(clip: Clip): boolean
end

M.places_text = clip_looks.places_text

--- What a clip's look draws in its body, with the context it was asked
--- in. Kept beside the props, not in them, as they are not data for a
--- frontend; and not in a closure made for each clip on each frame,
--- which LuaJIT does not compile.
local record Drawn
  look: contracts.ClipLook
  ctx: contracts.ClipLookContext
end
local drawn: {roles.ClipProps: Drawn} = setmetatable({}, {__mode = "k"})

--- What is drawn in a clip's body (the `clip` role's `body(buf, props)`):
--- what its look draws, then the look's pixels and its marks on the
--- first row under the name.
local function look_body(box: Buf, p: roles.ClipProps)
  local of = drawn[p]
  if not of then
    return
  end
  local look, ctx = of.look, of.ctx
  if look.body then
    look.body(box, ctx)
  end
  local w, h = box.width, box.height
  if h < 2 then
    return
  end
  if look.strip then
    box:sub(0, 1, w, h - 1):strip(0, 0, w, h - 1, look.strip)
  end
  for _, mark in ipairs(look.marks or {}) do
    local x = axis.cell(ctx.phase + ctx.axis:cells(mark.at))
    if x >= 0 and x < w then
      box:mark(mark.role or "label", x, 1, w - x, 1, {text = mark.text} as contracts.LabelMark)
    end
  end
end

--- Give `props` the body of `look`, asked in `ctx`, when it draws one.
local function give_body(props: roles.ClipProps, look: contracts.ClipLook, ctx: contracts.ClipLookContext)
  if look.body or look.strip or look.marks then
    props.body = look_body
    drawn[props] = {look = look, ctx = ctx}
  end
end

--- True when the body of a clip of its kind shows sound as a waveform
--- (the kind's `wave`).
function M.waves(clip: Clip): boolean
  local spec = clip_kinds.spec(clip.kind)
  return spec ~= nil and spec.wave == true
end

--- True when the arrange view may keep a drawn row with the clip in it
--- (its kind's `keep_look`).
function M.keeps_look(clip: Clip): boolean
  local spec = clip_kinds.spec(clip.kind)
  return spec ~= nil and spec.keep_look == true
end

--- The width in cells of a clip that begins `phase` of a cell into its
--- first cell on the axis `ax`.
local function width_of(clip: Clip, ax: Axis, phase: number): integer
  return math.max(1, axis.cell(phase + ax:cells(clip.length)))
end

--- A clip's notes in one line `width` cells wide (its waveform for an
--- audio clip), as its look gives it (`overview`), for an overview of
--- its part (a member of a folded group): on the axis `ax`, the clip at
--- place `at` (`ax:view` of its start). Nil for a clip with nothing to
--- draw in one line: no notes, or a block of a subproject.
function M.notes_line(clip: Clip, width: integer, ax: Axis, at: number): string
  local look = clip_kinds.look(
    {clip = clip, width = width, from = 0, to = clip.length, axis = ax, phase = ax:phase_at(at), overview = true}
  )
  return look and look.line
end

--- Give a take lane's clip (`props`, take `take` of `clip`) what the
--- look of its kind draws of the take in its body. `key` is what the
--- take plays (`paw.frontend.take_rows`), `colour` its part's, and the
--- take is faint where it does not play (not `active`).
function M.take_body(
  props: roles.ClipProps, clip: Clip, take: integer, key: string, colour: string, active: boolean, ax: Axis
)
  local phase = props.phase or 0
  local ctx: contracts.ClipLookContext = {
    clip = clip,
    width = width_of(clip, ax, phase),
    from = 0,
    to = clip.length,
    axis = ax,
    phase = phase,
    color = colour,
    faint = not active,
    label = props.label,
    take = take,
    content = key,
  }
  local look = clip_kinds.look(ctx)
  if look then
    give_body(props, look, ctx)
  end
end

--- The styles of a clip's title and body by its kind ("", "_cur", "_off").
local title_of: {string: string} = {[""] = "title", _cur = "title_cur", _off = "title_off"}
local body_of: {string: string} = {[""] = "body", _cur = "body_cur", _off = "body_off"}

--- Where the window's scope (`paw.scope`) cuts a clip that crosses one of
--- its edges, in beats from the clip's start: `cut_in` at its start,
--- `cut_out` at its end, each nil where it does not cut. Only the drawing
--- is cut: an edit of the clip is an edit of all of it.
function M.cuts(clip: Clip, from: number, to: number): number, number
  if not from then
    return nil, nil
  end
  local finish = clip.start + clip.length
  local EPS = 1e-9
  local cut_in = (clip.start < from - EPS and finish > from + EPS) and from - clip.start or nil
  local cut_out = (clip.start < to - EPS and finish > to + EPS) and to - clip.start or nil
  return cut_in, cut_out
end

--- What a clip's title says before its kind's look: its name, and marks
--- of what is done to it.
local function name_label(clip: Clip): string
  local label = clip.offline and ("offline · " .. clip.name) or clip.name
  -- A muted clip: `⊘ riff`, beside its faint body, so it reads as off at a glance.
  if clip.muted then
    label = draw.g.muted .. label
  end
  -- A linked clip: `riff ≡`; with modifiers, `riff ≡ +3 v-10`.
  if clip.link then
    label = label .. " " .. draw.g.link
  end
  local stack = modifiers.label(clip.modifiers)
  if stack then
    label = label .. " " .. stack
  end
  return label
end

--- What a clip's title says: the label of its look (else its name with
--- its marks), after the marks of a stretch, a shift and a loop
--- (`×1.5 ↻ drums`).
local function clip_label(clip: Clip, look: contracts.ClipLook, named: string): string
  local label = look and look.label or named
  local mark = paw.stretch.badge(clip) as string
  if mark then
    label = mark .. " " .. label
  end
  return label
end

--- A clip on the timeline's plane, as the `clip` role it is. `kind` is
--- "" or "_cur" (the cursor's) or "_off" (muted). `ax` is the view's axis
--- and `at` the place on the plane where the clip's box begins (`ax:view`
--- of its start). `member` is "member" or "primary" for a clip of the
--- set of visual mode: its name row is lit (`Visual`, `VisualPrimary`).
--- `from`, `to`: the time of the window's scope, which cuts
--- it (`cut_in`, `cut_out`). `colour` is its part's
--- (`paw.draw.part_colour`), when the caller has it.
function M.clip_props(
  clip: Clip,
  part: Part,
  hue: Hue,
  kind: string,
  ax: Axis,
  at: number,
  member?: string,
  from?: number,
  to?: number,
  colour?: string
): roles.ClipProps
  colour = colour or draw.part_colour(part)
  local cut_in, cut_out = M.cuts(clip, from, to)
  local warps: {number}
  for i, m in ipairs(clip.warp or {}) do
    warps = warps or {}
    warps[i] = m.beat - clip.start
  end
  local hues = hue as {string: string}
  local phase = ax:phase_at(at)
  local named = name_label(clip)
  local ctx: contracts.ClipLookContext = {
    clip = clip,
    width = width_of(clip, ax, phase),
    from = cut_in or 0,
    to = cut_out or clip.length,
    axis = ax,
    phase = phase,
    color = colour,
    faint = kind == "_off",
    label = named,
  }
  local look = clip_kinds.look(ctx)
  local props: roles.ClipProps = {
    key = "clip:" .. clip.id,
    name = clip.name,
    label = clip_label(clip, look, named),
    -- A clip with takes says which plays: `take 3 ‹2/4›` (the role puts
    -- the mark first where the label does not fit).
    mark = paw.takes.badge(clip),
    per = ax.zoom,
    phase = phase,
    repeats = clip.loop and paw.stretch.repeats(clip) as {number} or nil,
    warps = warps,
    moves = look and look.moves,
    cut_in = cut_in,
    cut_out = cut_out,
    title_style = member == "primary" and "VisualPrimary" or member and "Visual" or hues[title_of[kind]],
    member = member,
    body_style = hues[body_of[kind]],
    nest = look and look.frame or nil,
  }
  if look then
    give_body(props, look, ctx)
  end
  -- What only a frontend that gets scenes reads: the terminal draws the
  -- same cells without it.
  if paw.ui.scene_drawing then
    props.id = clip.id
    props.color = look and look.color or colour
    props.midi = not M.waves(clip)
    props.muted = clip.muted or nil
    props.current = kind == "_cur" or nil
    props.chosen = member and true or nil
    props.offline = clip.offline or nil
    props.length = clip.length
    props.repeats = props.repeats or {}
    props.warps = warps or {}
    props.fade_in = clip.fade_in
    props.fade_out = clip.fade_out
    props.gain = clip.gain
    props.content = paw.frontend.content_key(clip)
  end
  return props
end

return M
