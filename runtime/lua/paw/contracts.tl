-- The contracts: the tables that an extension gives to paw and that paw
-- gives back to it. A view, a buffer type, a kind of text buffer, a kind of
-- part, a kind of clip, a role, a picker, a status line component, a query field, a
-- source of grep, a health check and a manifest. Each record has the
-- fields that the runtime reads (paw/ui.tl, paw/layout.tl, paw/keymap.tl,
-- paw/mouse.tl, paw/scene.tl, paw/canvas.tl, paw/statusline.tl and the
-- other readers), with the types that they read.
--
-- Types only: the module is an empty table at run time. It requires only
-- the types of paw.types, paw.objects and paw.util, so a module of the runtime in Teal can require it, and the
-- functions of the modules in Lua that take a contract name it in their
-- `@type` lines (tools/apidoc.lua). In an extension in Teal they are
-- `paw.contracts.View`, `paw.contracts.PickSource<T>` and the others:
--
--   local record Clock is paw.contracts.View
--     ticks: integer
--   end
--   local clock: Clock = { ticks = 0 }
--   function clock:render(buf: paw.contracts.Buf) buf:text(0, 0, tostring(self.ticks)) end
--   paw.ui.view("clock", clock)
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local type types = require("paw.types")
-- The objects of parts and devices (paw/objects.tl), which a kind of
-- part gets. Only their types come in: paw/objects.tl requires no contract.
local type objects = require("paw.objects")
-- `util.Ordered`, the key and the place of an entry (`OwnedEntry`).
local type util = require("paw.util")
-- The time axis of a view (`axis.Axis`), which places the beats of a row.
local type axis = require("paw.axis")

local record contracts
  -- Drawing in cells ----------------------------------------------------------

  --- How a cell is drawn: the name of a highlight group, or the colors
  --- and attributes (`{ fg = "#ff9e64", bold = true }`). Nil keeps the
  --- colors already there.
  type Style = string | types.CellStyle

  --- A piece of a line with its style: `{ "text", "Dim" }`.
  type Piece = {string, string}

  --- A line of a page: text, or text in a style.
  record PageLine
    text: string
    style: string
  end

  --- The action of a hit region, as data: `{ kind = "fader", part = 4 }`.
  --- A press, a move or the wheel on it goes to the view's gesture for its
  --- kind. Without one, `keys` are typed, or `cmd` runs as an Ex command.
  --- `hint` is what the status line says of it under the pointer.
  interface HitAction is types.Hit
    kind: string
    keys: string
    cmd: string
    hint: string
    part: integer
    clip: integer
    device: integer
    lane: integer
    index: integer
    --- The key of a parameter, and the width in cells of its slider.
    key: string
    bar: integer
    --- The state of a device that a click on its status changes.
    status: string
    --- The switch of a part that a click flips: `mute`, `solo`, `armed`
    --- or `monitor`.
    flag: string
    --- The node that the region is a piece of, when it is not the head of
    --- `part`: a lane strip of the mixer.
    node: integer
  end

  --- The props of a mark (`buf:mark(role, x, y, w, h, props)`): what the
  --- role draws, and three that every role has. `hit` makes the mark a hit
  --- region. `bind` ties it to a live value (`position`, `meter:<id>`, or
  --- a name that a view's `live_values` gives). `key` names it for a
  --- frontend. A role's own props are in a record of its own that
  --- extends this one.
  interface MarkProps
    hit: HitAction
    bind: string
    key: string
  end

  --- The props of the role `selection`, a range of the set of visual
  --- mode: `member` is "member", or "primary" for the primary member.
  record SelectionProps is MarkProps
    member: string
  end

  --- One axis of a plane: values of `domain` (`beat`, `pitch`), `from`
  --- at the edge of the area, `per` cells for one unit. It goes to the
  --- scene as it is (`types.SceneAxis`).
  type Axis = types.SceneAxis

  --- What `buf:plane` takes.
  record PlaneOptions
    key: string
    x: Axis
    y: Axis
    hit: HitAction
  end

  --- An area that places marks by the values of its domains (beats,
  --- pitches), not by cells: `mark` a role, `hit` a hit region over a
  --- rectangle of the domain, and `cells` where a terminal shows it
  --- (x, y, w, h in cells).
  interface Plane
    mark: function(self: Plane, role: string, x: number, y: number, w: number, h: number, props?: MarkProps): Buf
    hit: function(self: Plane, x: number, y: number, w: number, h: number, action: HitAction)
    cells: function(self: Plane, x: number, y: number, w: number, h: number): integer, integer, integer, integer
  end

  --- The size of a strip of pixels (`buf:strip`): `w` and `h`, the cell
  --- of the terminal in pixels, its colors, and the part that shows.
  record StripPixels
    w: number
    h: number
    record Cell
      w: number
      h: number
    end
    cell: Cell
    fg: string
    bg: string
    view: types.Rect
  end

  --- What `buf:strip` takes: `draw(g, px)` paints the strip, `key` names
  --- it, and with `under` the cells drawn there stay over the picture.
  record StripOptions
    key: string
    under: boolean
    draw: function(g: Painter, px: StripPixels)
  end

  --- A buffer of cells: a rectangle of the screen that a view draws in
  --- (paw/buf.tl). Coordinates count cells from 0 at its corner. `x`,
  --- `y`, `width` and `height` are its cells on the screen, and `cx`,
  --- `cy`, `cw` and `ch` the cells of the screen that it may draw on (a
  --- painter of the kernel, as the ruler's, draws there).
  interface Buf
    x: integer
    y: integer
    width: integer
    height: integer
    cx: integer
    cy: integer
    cw: integer
    ch: integer
    text: function(self: Buf, x: number, y: number, text: string, style?: Style): integer
    fill: function(self: Buf, x: number, y: number, w: number, h: number, char?: string, style?: Style)
    sub: function(self: Buf, x: number, y: number, w: number, h: number): Buf
    surface: function(self: Buf, x: number, y: number, w: number, h: number, name?: string): boolean
    strip: function(self: Buf, x: number, y: number, w: number, h: number, opts: StripOptions): boolean
    image: function(self: Buf, x: number, y: number, w: number, h: number, key: string): boolean
    mark: function(self: Buf, role: string, x: number, y: number, w: number, h: number, props?: MarkProps): Buf
    hit: function(self: Buf, x: number, y: number, w: number, h: number, action: HitAction)
    plane: function(self: Buf, x: number, y: number, w: number, h: number, opts: PlaneOptions): Plane
    columns: function(self: Buf, widths: {integer | string}, gap?: integer): Buf...
    keep: function(self: Buf, key: string, x: number, y: number, w: number, h: number)
    put_kept: function(self: Buf, key: string, x: number, y: number, w: number, h: number): boolean
  end

  -- The props of the widget roles ----------------------------------------------

  --- A `parthead`: the frame of a head in the arrange view, with its
  --- ground in `style`, the `stripe` glyph in `stripe_style` and the
  --- part's `color`.
  record PartheadMark is MarkProps
    style: Style
    stripe: string
    stripe_style: Style
    color: string
    selected: boolean
  end

  --- A `label`: its `text` in `style`, placed by `align`; a window writes
  --- it in `font` ("sans", "title", else monospace) in the colour `tone`.
  record LabelMark is MarkProps
    text: string
    style: Style
    align: string
    font: string
    tone: string
    capital: boolean
    strike: boolean
    label: string
  end

  --- A `button`: its `text` in `style`, in `on_style` when `on`; a
  --- window draws `icon` or writes `words`, with no face when `quiet`.
  record ButtonMark is MarkProps
    text: string
    words: string
    icon: string
    style: Style
    on_style: Style
    tone: string
    on: boolean
    off: boolean
    quiet: boolean
    menu: boolean
    label: string
  end

  --- A `switch`: its `letter`, in `style` when `on`; a window lights it
  --- in `tone`, or draws `icon`.
  record SwitchMark is MarkProps
    letter: string
    on: boolean
    style: Style
    tone: string
    icon: string
    label: string
  end

  --- A `knob`: `value` from -1 to 1, or its `text`, in `style`; round
  --- in a window with `round`.
  record KnobMark is MarkProps
    value: number
    text: string
    style: Style
    round: boolean
    label: string
  end

  --- A `param`: a slider `bar` cells long, filled to `fraction` (0 to 1)
  --- in `style` over `off_style`, from the middle when `centred`, with a
  --- mark for each of `steps`; its value `text` in `value_style`; `dim`
  --- when it does not apply.
  record ParamMark is MarkProps
    fraction: number
    text: string
    bar: number
    centred: boolean
    steps: integer
    dim: boolean
    style: Style
    off_style: Style
    value_style: Style
    label: string
  end

  --- A `power`: a device's power button, `on` while it plays.
  record PowerMark is MarkProps
    on: boolean
    label: string
  end

  --- A `selection`: a range of the set of visual mode, `member` being
  --- "member", or "primary" for the primary member.
  record SelectionMark is MarkProps
    member: string
  end

  --- A `fader`: its cap `at` (0 at the bottom to 1 at the top of its
  --- travel), 0 dB marked at `zero`, and `value` the level in dB.
  record FaderMark is MarkProps
    at: number
    zero: number
    value: number
    selected: boolean
  end

  --- The `meter` of a part: `levels` (linear, a column each), `hold`, the
  --- loudest of late, and `clipped`, the clip light on top.
  record MeterMark is MarkProps
    levels: {number}
    hold: number
    clipped: boolean
  end

  --- The `peak`: the loudest of late (`hold`, linear) in dB, red with
  --- `clipped`.
  record PeakMark is MarkProps
    hold: number
    clipped: boolean
  end

  --- A `chip`: a name on a plate in the highlight group `style`, with the
  --- part's `color` and its `number` for a window.
  record ChipMark is MarkProps
    text: string
    style: Style
    color: string
    selected: boolean
    number: integer
  end

  --- A `band`: the heading of a group of rows, `selected` where the cursor
  --- is, `off` dimmed.
  record BandMark is MarkProps
    selected: boolean
    off: boolean
    label: string
  end

  --- A part of the playhead's line: `{ y, h, style, glyph }`, rows of
  --- the rectangle; `glyph` false keeps the character under it.
  type PlayheadSpan = {number, number, string, string | boolean}

  --- The `playhead`: the beat `at`, from the beat `from` at the left edge,
  --- `per` columns a beat, shown between `lo` and `hi`. `spans` are where
  --- a terminal draws its line, `spans_at(x)` those at another column, and
  --- `jumps` (`{ from, to, width }` each) the time folds it waits on.
  --- `cap` false places its cap with the spans, for a view whose ruler has
  --- a label at the playhead's column.
  record PlayheadMark is MarkProps
    at: number
    from: number
    per: number
    lo: number
    hi: number
    spans: {PlayheadSpan}
    spans_at: function(x: integer): {PlayheadSpan}
    jumps: {{number, number, number}}
    cap: boolean
    --- paw records: the playhead is red.
    recording: boolean
  end

  --- A `note` of a roll: a bar in `style` with its `label`, in the part's
  --- `color` in a window, fainter the softer its `velocity`; `selected`,
  --- under the `cursor`, `pending` (being drawn), a `ghost` of a drag, its
  --- own `bend` at its end (from `bend_at` of its length), a start off the
  --- grid (`late`), or `dropped` by the modifier stack of its clip.
  record NoteMark is MarkProps
    label: string
    style: string
    color: string
    velocity: integer
    selected: boolean
    member: string
    cursor: boolean
    pending: boolean
    ghost: boolean
    bend: number
    bend_at: number
    late: boolean
    dropped: boolean
  end

  --- The `keyboard` of a roll: `per` rows a pitch from `top` down, or
  --- `rows` (`{ pitch, count }` each) when some are folded; the
  --- `cursor` pitch, `names` and `labels` of keys (`{ pitch, name }`,
  --- `{ pitch, label, style }`) and the pitches `sounding` at the cursor.
  record KeyboardMark is MarkProps
    top: integer
    rows: {{integer}}
    per: integer
    cursor: integer
    names: {{integer | string}}
    labels: {{integer | string}}
    sounding: {integer}
  end

  --- A `scrollbar` along `axis` "x" or "y": its thumb over `from` to
  --- `from + span` of `total`.
  record ScrollbarMark is MarkProps
    axis: string
    from: number
    span: number
    total: number
  end

  -- Painting in pixels ---------------------------------------------------------

  --- How a painter draws a shape or text: `fill`, `stroke`, `color`,
  --- `width`, `radius`, `size`, `bold`, `italic`, `align` (`left`,
  --- `center`, `right`), `face` and, for `g:mono`, `background`,
  --- `underline` and `strike`. Colors are `#rrggbb` or `#rrggbbaa`.
  record PaintStyle
    fill: string
    stroke: string
    color: string
    background: string
    width: number
    radius: number
    size: number
    bold: boolean
    italic: boolean
    underline: boolean
    strike: boolean
    align: string
    --- The face of a text: "sans" (when nil), "serif" or "mono".
    face: string
  end

  --- A painter of paw/canvas.tl: what a view's `paint` draws with.
  interface Painter
    x: number
    y: number
    width: number
    height: number
    sub: function(self: Painter, x: number, y: number, w: number, h: number): Painter
    origin_x: function(self: Painter): number
    origin_y: function(self: Painter): number
    rect: function(self: Painter, x: number, y: number, w: number, h: number, style: PaintStyle)
    text: function(self: Painter, x: number, y: number, text: string, style: PaintStyle)
    poly: function(self: Painter, points: {number}, style: PaintStyle)
    line: function(self: Painter, x0: number, y0: number, x1: number, y1: number, style: PaintStyle)
    mono: function(self: Painter, x: number, y: number, text: string, style: PaintStyle, cells?: integer)
    glyph: function(
      self: Painter, x: number, y: number, size: number, codepoint: integer, colour: string, font?: string
    )
    image: function(self: Painter, x: number, y: number, w: number, h: number, key: string)
    cut: function(self: Painter, x: number, y0: number, y1: number)
    layer: function(self: Painter, name: string)
    contains: function(self: Painter, x: number, y: number): boolean
  end

  --- A role that a painted view marks over its picture (`ctx.marks`), in
  --- pixels: a window paints it and moves it by the live values (the
  --- playhead), with no new picture.
  record PaintMark
    role: string
    x: number
    y: number
    w: number
    h: number
    props: MarkProps
  end

  --- What a painted view's `paint` gets besides the painter: its size in
  --- pixels, whether it has the keyboard, and, in a terminal that shows
  --- images, the cell in pixels and the terminal's colors. In a scene,
  --- `marks` takes the roles it marks over its picture.
  record PaintContext
    width: number
    height: number
    focused: boolean
    surface: boolean
    cell: StripPixels.Cell
    fg: string
    bg: string
    marks: {PaintMark}
  end

  -- The pointer ------------------------------------------------------------------

  --- A pointer event of the terminal (and of a view drawn in cells in a
  --- window): `kind` is `down`, `up`, `drag`, `move`, `scroll_up`,
  --- `scroll_down`, `scroll_left` or `scroll_right`. `x` and `y` are in
  --- the view's cells (fractions in a window, which says so with
  --- `fine`). `mods` holds `C`, `A` and `S`. On a hit region, `hit` is its
  --- action and `rect` the region; in a plane, `at` is where in its domain.
  --- A terminal that reports the pointer in pixels gives them too (`px`,
  --- `py`, on the screen).
  record MouseEvent
    kind: string
    button: string
    x: number
    y: number
    px: number
    py: number
    mods: string
    double: boolean
    fine: boolean
    view_x: number
    view_y: number
    w: number
    h: number
    win: integer
    hit: HitAction
    rect: types.Rect
    at: types.Point
    dx: number
    dy: number
    moved: boolean
    clip: integer
  end

  --- A pointer event in pixels, for a view's `pointer`: `kind` is
  --- `down`, `up`, `move` (a button held), `hover`, `double` or `wheel`.
  --- From a terminal, `col` and `row` are the cell of the screen under
  --- the pointer, where a menu opens. A window gives `drop` with the
  --- `clip` dragged from another window and let go here (paw/panes.tl).
  record PointerEvent
    kind: string
    x: number
    y: number
    col: number
    row: number
    clip: integer
    button: string
    ctrl: boolean
    shift: boolean
    alt: boolean
    dx: number
    dy: number
  end

  --- One place of a hit list (`Hits:add`): what each part of a gesture
  --- does there. `label` is a button's (`paw.canvas.button`).
  record HitPlace
    down: function(e: PointerEvent)
    drag: function(e: PointerEvent)
    up: function(e: PointerEvent)
    double: function(e: PointerEvent)
    wheel: function(e: PointerEvent)
    right: function(e: PointerEvent)
    x: number
    y: number
    w: number
    h: number
    label: string
  end

  --- The places a painted view acts on (`paw.canvas.hit_list()`).
  interface Hits
    clear: function(self: Hits)
    add: function(
      self: Hits, g: Painter, x: number, y: number, w: number, h: number, on: HitPlace | function(PointerEvent)
    ): HitPlace
    under: function(self: Hits, x: number, y: number): HitPlace
    pointer: function(self: Hits, e: PointerEvent): boolean
  end

  -- Keys -------------------------------------------------------------------------

  --- An area of a view's grid: rows `r0` to `r1`, columns `c0` to `c1`.
  --- `kind` is the shape: `char` a stretch of time on rows, `line` whole
  --- rows, `block` a rectangle. `c1` is where the region ends, the end not
  --- included: a selection ends after the cell of its later end. `made`
  --- tells what made it, so that a view knows if the end is a cell that the
  --- user put the cursor on (`selection`), the end of a thing (`object`),
  --- or where a motion landed (nil).
  record Region
    view: string
    kind: string
    r0: number
    r1: number
    c0: number
    c1: number
    made: RegionMade
    --- What a text object covers as a scope (`zn{motion}`): `ar` the
    --- region, `ag` the group, `it` the part. Nil for a block.
    scope: Scope
    --- True for the whole of what the view shows (`ie`): `znie` enters nothing.
    entire: boolean
  end

  --- What made a region: visual mode (`selection`), or a text object
  --- (`object`). A motion makes a region with no `made`.
  enum RegionMade
    "selection"
    "object"
  end

  --- What a selection holds: stretches of time and rows (`ranges`), or
  --- things of one kind (`objects`).
  enum SelectionFamily
    "ranges"
    "objects"
  end

  --- The shape of a member of a range selection: `char` a stretch of time
  --- (`v`), `line` whole rows (`V`), `block` a rectangle (`Ctrl-v`).
  enum MemberShape
    "char"
    "line"
    "block"
  end

  --- A thing that a selection of objects holds: its kind (`clip`, `note`),
  --- its id, and the id of what owns it (the clip of a note).
  record ObjectRef
    kind: string
    id: integer
    owner: integer
  end

  --- One member of a selection: the region that it covers and, in a
  --- selection of objects, the thing.
  record Member
    region: Region
    ref: ObjectRef
  end

  --- A selection: an ordered set of members in one view, with one primary
  --- member (`primary`, a place in `members`). `members` are in the order of
  --- the view: by start, then by row. `kind` is the kind of the objects, nil
  --- for ranges.
  record Selection
    view: string
    family: SelectionFamily
    kind: string
    members: {Member}
    primary: integer
  end

  --- A kind of object that a selection can hold (`paw.selection.kind`):
  --- the view whose sets hold it, its words (`noun`, `plural`), the thing
  --- under the cursor (`at`), where each thing is (`regions`, nil for one
  --- that is gone), its name in a message (`name`), and a function that
  --- puts the cursor on it (`go`). `name` and `go` get the region of the
  --- thing too, when the set placed it: they need not look for it again.
  --- `stamp`, when there is one, gives a text that changes when the places
  --- of the things can change: the set places its things again only then.
  --- Without it, they are placed again after each edit of the project.
  ---
  --- The kind of a view is its main kind: a test alone in a query of `s`
  --- or `g/` names it. `inside(region)` gives the things in a range of the
  --- view (a thing is in the range that it starts in). `origin()` gives the
  --- tick of the song at column 0 of the view's ranges (0 when not
  --- given), and `note_grid` is true when the view splits by the grid of
  --- the note editors. `holds` names the kind of the things that a thing
  --- of this kind holds, which `s` takes on a set of objects (`note` in a
  --- clip).
  interface SelectionKind
    view: string
    noun: string
    plural: string
    at: function(): ObjectRef
    regions: function(refs: {ObjectRef}): {Region}
    name: function(ref: ObjectRef, region?: Region): string
    go: function(ref: ObjectRef, region?: Region)
    stamp: function(): string
    inside: function(region: Region): {ObjectRef}
    origin: function(): integer
    note_grid: boolean
    holds: string
  end

  --- What a function of a key mapping gets: the count typed before it,
  --- the register, the keys, the key typed after a `char` mapping and the
  --- mode. In a buffer type's keys, also its window and its buffer; in a
  --- kind of text buffer's, also the kind, what its pattern took
  --- and the name.
  record KeyContext
    count: integer
    --- An operator's own count, when it is made with `count = "operator"`.
    op_count: integer
    register: string
    keys: string
    char: string
    mode: string
    win: Window
    buf: LayoutBuffer
    kind: TextKindInfo
    args: {string}
    target: string
    --- The selection that an operator acts on: the whole set.
    selection: Selection
    --- The member that an operator made with `each = true` acts on now.
    member: Member
  end

  --- A key mapping's function.
  type KeyFn = function(ctx?: KeyContext)

  --- What a key maps to in `keymaps` and `motions`: a function, a
  --- command line, or `{ fn, desc = ..., mode = ... }`.
  record KeyEntry is {KeyFn | string}
    desc: string
    mode: string | {string}
    motion: boolean
    linewise: boolean
    inclusive: boolean
    jump: boolean
    repeatable: boolean
    nowait: boolean
    opens: boolean
    role: string
  end
  type KeyRhs = KeyFn | string | KeyEntry

  --- The keys that a buffer type or a kind of text buffer declares where
  --- it is made (`paw.layout.powers`).
  interface Powers
    keymaps: {string: KeyRhs}
    motions: {string: KeyRhs}
    textobjects: {string: function(ctx?: KeyContext): Region}
    operators: {string: function(region: Region, ctx?: KeyContext)}
  end

  --- A place that a view's `grid.mark` keeps and `grid.jump` goes back
  --- to: the row and the column, and what else the view needs to find it
  --- again (a text buffer's name), or the arrange view's `part` and `beat`.
  --- A place on the jump list also has the levels of the scope of the
  --- window (`levels`, empty for the song). A place with no `levels`
  --- keeps the scope that the window shows.
  record GridMark is {number | string}
    part: integer
    beat: number
    levels: {types.ScopeLevel}
  end

  --- A place of a search in a grid.
  record GridHit
    row: number
    col: number
  end

  --- The cursor of a view that the keymap moves (`view.grid`): `get` and
  --- `set` its row and column. `step` is a step of the columns, `label`
  --- the grid as the status line shows it (`1/8t`), `down` -1
  --- for rows that count upwards. `extent(row, col)` is the end of what
  --- is at a place. `stands(col)` is where what starts at `col` is written,
  --- when it plays a little beside it. `cell(col)` is the end of the cell of the cursor at
  --- `col`: the next line of the grid, which a selection that did not grow
  --- ends at. `offset()` is how many ticks the cursor is after the line
  --- before it, 0 on a line: the status line shows it. `mark` and `jump`
  --- keep a place that moves with what is there (a mark), and
  --- `search(text)` gives the places that match. `time` is true when the
  --- columns are beats of the timeline that the window shows, so that the
  --- marks of the song (`paw.marks`) apply: `origin()` is the beat of
  --- column 0 (the start of the piano roll's clip; 0 when not given), and
  --- `part()` gives the part at the cursor.
  record Grid
    get: function(): number, number
    set: function(row: number, col: number)
    step: function(): number
    cell: function(col: number): number
    offset: function(): integer
    label: function(): string
    down: integer
    extent: function(row: number, col: number): number
    stands: function(col: number): number
    mark: function(): GridMark
    jump: function(pos: GridMark)
    search: function(text: string): {GridHit}
    time: boolean
    origin: function(): number
    part: function(): integer
  end

  --- A curve that the curve editor edits (paw/views/curve.tl): the id of
  --- its window, the address of the curve (`paw.curves`), and the state of
  --- the editor there. A window of the layout has an integer id. A lane of
  --- another view has a text id, and its state reads and writes the time
  --- of that view. `host` is the name of that view: `h` and `l` of the
  --- lane move on its grid (`view:time_grid()`), and `z[` `z]` change it.
  --- A window of the curve has no host, and its grid comes from its own
  --- state.
  record CurveWindow
    id: integer | string
    uri: string
    state: CurveState
    host: string
  end

  --- Where the curve editor last drew its plot in a window: the first
  --- column and row, the width in cells and the rows.
  record CurveGeo
    x: number
    y: number
    w: number
    rows: number
  end

  --- The state of the curve editor in a window. `tick` is the cursor, a
  --- tick of the song (`paw.timegrid`): that of `paw.cursor` in a window of
  --- the curve, that of the roll in a lane of the roll. `left` and `zoom` are the time
  --- axis, in beats of the song. `grid` is the setting of the grid of the
  --- window (as `paw.opt.grid`, nil for that option), and `density` the
  --- density of its "auto" (nil for `paw.opt.grid_density`). `value` is
  --- the cursor's value, and `geo` the last plot. `origin` is the beat of
  --- the curve at column 0 of the keys: nil (0) in a window of the curve,
  --- the start of the clip in a lane of the roll, whose columns are beats
  --- of the clip.
  record CurveState
    tick: integer
    left: number
    zoom: number
    grid: number | string
    density: number
    value: number
    origin: number
    geo: CurveGeo
  end

  --- What `K` shows: lines, with `title`. With `only`, that is all there
  --- is to say.
  record Description is {string | PageLine}
    only: boolean
    title: string
  end

  -- Views ------------------------------------------------------------------------

  --- What a view's `render` gets besides the buffer: whether it has the
  --- keyboard, where it is on the screen, and its window, if any.
  --- `follower` draws a window that follows another.
  record RenderContext
    focused: boolean
    x: integer
    y: integer
    win: Window
    buf: LayoutBuffer
    follower: boolean
  end

  --- What the maker of the surface of a view gets (`View.surface`): the
  --- number of the window and its size in cells.
  record SurfaceContext
    window: integer
    width: integer
    height: integer
    --- In a frame of an animation: the schedule clock in ms.
    t: number
  end

  --- The part of the room a view keeps where windows share it: fractions.
  record Share
    column: number
    least: number
    most: number
  end

  --- The live values a view adds, by group, then by bind, then the props
  --- of the bound mark: `{ params = { [bind] = { fraction, text } } }`.
  type LiveValues = {string: {string: {string: number | string | boolean}}}

  --- Which side of the scroll of a window a field of a view is: along
  --- the columns (`left`) or along the rows (`top`).
  enum ScrollSide
    "left"
    "top"
  end

  --- A value of a field of the state of a window that the kernel keeps.
  --- The view that names the field knows its type.
  record KeptValue
  end

  --- The fields of the state of each window of a view that the kernel
  --- keeps (`window_kept`): their names, and the calls that read, write,
  --- copy and forget them. Window 0 is the view while no window shows it.
  record WindowKept
    fields: {string}
    get: function(window: integer, field: string): KeptValue
    set: function(window: integer, field: string, value: KeptValue)
    copy: function(from: integer, to: integer)
    forget: function(window: integer)
  end

  --- A view (`paw.ui.view`): a table with a `render` that draws in cells,
  --- or a `paint` that draws in pixels, or both. `docs/reference/lua-views.md`
  --- tells each field. A view of an extension in Teal is a record of its
  --- own that is a View, with its state in its own fields.
  interface View
    name: string
    title: string
    bufname: string
    help: string
    focusable: boolean
    modal: boolean
    --- Whether the user typed text in the modal view that names what Enter
    --- chooses there, as the filter of a picker does. Such an Enter counts
    --- also when it was typed before the view showed. With no `named`, no
    --- such Enter counts, as a letter can be a command there.
    named: function(self: View): boolean
    --- The view stands in for the view of an extension that waits for its
    --- first use. Each window that shows it calls its `render`, also a
    --- window too small to draw it, so that the extension loads.
    placeholder: boolean
    --- On a screen with fewer rows than this, a window of the view takes
    --- no rows, and the other windows of its stack get them. The view
    --- floats over them when it gets the keys.
    hide_below: integer
    --- The rows that a window of the view needs at `width` columns to show
    --- all of its content. In a stack of windows, the window takes no more
    --- than this when it has more, and the other windows get the rows.
    --- It takes more when it has less, as far as the `min` of the other
    --- windows allows.
    fit_rows: function(self: View, width: integer): integer
    --- Before each draw of a window of the view, with the size of the
    --- window: brings the window's state in line with what it can show
    --- (keeps the cursor on screen, does a fit that waits). The one step of
    --- a draw that changes state: `render` reads it and changes nothing.
    settle: function(self: View, width: integer, height: integer, ctx?: RenderContext)
    --- Draws the view in cells.
    render: function(self: View, buf?: Buf, ctx?: RenderContext)
    --- A text of what `render` reads that no event announces, such as
    --- the cursor and the scroll of the window. A window without the
    --- keyboard whose text did not change keeps its cells.
    stamp: function(self: View, ctx?: RenderContext): string
    --- The cursor alone moved since the last whole frame: draw again on
    --- `buf`, the window drawn then, what shows the cursor. True when it
    --- did, false (having drawn nothing) for a whole frame.
    moved: function(self: View, buf: Buf, ctx: RenderContext): boolean
    --- True when the view now draws something else while an operator
    --- waits for its motion (mode "o") than in normal mode. Then the key
    --- of an operator draws the whole screen, not only the status line
    --- and the command line.
    operator_shown: function(self: View): boolean
    --- Gets the keys that have no mapping. True when it took the key.
    on_key: function(self: View, key: string): boolean
    --- Whether `on_key` takes the Alt key `key`, such as `<A-d>`. An Alt
    --- key that no mapping and no view takes is `<Esc>` and the key: a
    --- terminal sends the two typed fast as one.
    takes_alt: function(self: View, key: string): boolean
    on_mouse: function(self: View, e: MouseEvent): boolean
    --- A press on the box `id` of the surface of the view, or a move of a
    --- drag after it (no `id` off the boxes). The kernel puts the cursor on
    --- the box first. A view with `on_mouse` gets each event there instead.
    on_box: function(self: View, id: integer, e: MouseEvent)
    --- A frame of the animation of a window of the surface of the view
    --- (`paw.surface.animate`): the nodes of a layer that paw draws over
    --- the surface, in cells of the window.
    animate: function(self: View, ctx: SurfaceContext): {types.SceneNode}
    on_show: function(self: View)
    on_hide: function(self: View)
    on_close: function(self: View)
    --- A clip let go over the view from another window (`e.clip`, in the cell `e.x`, `e.y`).
    on_drop: function(self: View, e: MouseEvent)
    --- Functions for the hit regions of roles, by the kind of action.
    gestures: {string: function(self: View, e: MouseEvent): boolean}
    grid: Grid
    --- The view shows time: while the song stops, the status line shows
    --- the place of its cursor (`cur 29.1.00`), else the place of the
    --- playhead.
    timed: boolean
    --- The view is a list or a page to read, and not a place where the
    --- user edits music: when a project opens, it gives the keyboard to
    --- another view. A function gives it for one window.
    is_list: boolean | function(win: Window): boolean
    status: function(self: View, ctx?: StatusContext): string | {Piece}
    describe: function(self: View): Description
    --- The screen cell of the cursor at the last draw, or nil. `K`
    --- opens its float next to it.
    caret: ScreenRect
    --- The scopes of mappings that come before the view's own: one, or a
    --- list with the first first (`paw.keymap.scopes`).
    subscope: function(self: View): string | {string}
    --- True when insert mode is a choice of keys that the key line lists.
    insert_hints: boolean
    --- In insert mode: the name of the variant of insert mode that the
    --- view is in, for the mode pill and `Modal.name` (`GRAB`, `STEP`),
    --- and its short name for a screen under 80 columns (`GRB`). Nil
    --- gives `INSERT`. Each seat has its own variant, so the function
    --- reads the state of the seat with the keys. A change of the variant
    --- must also draw again (`paw.frontend.refresh` or
    --- `paw.api.ui_redraw`): the frontend state keeps its modal state
    --- until a redraw, a key or an edit, and does not ask this function.
    mode_name: function(self: View): string, string
    title_of: function(self: View): string
    --- Pixels, in a graphical frontend and a terminal that shows images.
    paint: function(self: View, g: Painter, ctx?: PaintContext)
    pointer: function(self: View, e: PointerEvent): boolean
    hits: Hits
    --- The maker of the surface of a window of the view (`paw.surface`):
    --- paw calls it when the size of the window changes, and after
    --- `paw.surface.changed`. `true` keeps an area of the window for the
    --- pixels of `paint`.
    surface: boolean | function(self: View, ctx: SurfaceContext): types.Surface
    painted: string
    window: boolean
    window_keys: {string: string}
    --- What moves while the song plays (`docs/reference/lua-views.md`, Roles).
    live_roles: {string}
    still: boolean
    live_part: boolean
    --- For a `live_part` view: a text of what it is drawn from now, for a
    --- buffer `width` cells wide. The part is drawn again only when the
    --- text changes; nil draws it again on each frame of what moves. For
    --- a `bar` view: a text of what it is described from, so that a frame
    --- of what moves describes the row again only when the text changes.
    live_stamp: function(self: View, width: integer): string
    --- A row along the bottom that the kernel draws on the terminal's
    --- screen, as a live part: describe the row to the kernel for a screen
    --- `width` cells wide (`paw.api.status_set`, `paw.api.cmdrow_set`) and
    --- give its kind, or nil when the view draws itself now.
    bar: function(self: View, width: integer): types.Bar
    live_values: function(): LiveValues
    moving: function(self: View): boolean
    --- The kernel asks whether the view must be drawn again as it moves
    --- (`moving`) in each of its windows now: then a frame of what moves
    --- calls no Lua for the view.
    kernel_moving: function(self: View): boolean
    redraw_every: number
    scene_key: function(self: View): string
    scene_roles: {string}
    titled: boolean
    --- The state of each window, by the names of its fields: each window
    --- has its own table of them (an instance). The view's table reads and
    --- writes them in the bound window, so `rawget`, `pairs` and `next` on
    --- it do not see them.
    window_state: {string}
    window_fresh: {string}
    --- The fields of `window_state` that are the scroll of the window, by
    --- side: `{ scroll = "left", top = "top" }`. The kernel keeps them for
    --- each window and seat, and tells a change to the listeners of
    --- `view.scrolled`.
    window_scroll: {string: ScrollSide}
    --- The fields of `window_state` that the kernel keeps for each window
    --- and seat, and the calls that read and write them: a read or a write
    --- of the field goes to the kernel, and no table of the window holds it.
    window_kept: WindowKept
    open_target: function(self: View, target: string): boolean, string
    window_target: function(self: View): string | integer
    share: Share
    --- The curve of what is under the cursor, for `:curve.open`: an
    --- address of `paw.curves`, with `note` the curve of the note's own.
    --- Nil and the reason when there is none.
    curve_uri: function(self: View, note?: boolean): string, string
    --- The curve of a lane of the view that has the keys, for the keys of
    --- the curve editor (paw/views/curve.tl), or nil.
    curve_window: function(self: View): CurveWindow
    --- Focus the lane of the controller under the cursor, or add it
    --- (`:curve.open lane`). Gives nil and the reason when it cannot.
    curve_lane: function(self: View): boolean, string
    time_axis: function(self: View, ctx?: RenderContext): number, number, number
    set_time_axis: function(self: View, left: number, zoom: number, ctx?: RenderContext)
    buftype: Buftype
  end

  --- What each layer of the arrange view gets (`paw.ui.views:get("arrange").layers`):
  --- `ruler`, the timeline's part of the ruler's first line (the bars);
  --- `lanes`, the timeline
  --- below, down to the master part; `x(beat)`, the column of a beat in
  --- any of them, and `axis`, the view's time axis (paw/axis.tl), which
  --- gives it and the cells of a stretch (`axis:range(a, b)`); `scroll` the
  --- beat at the left edge, `zoom` columns a beat, `span` the beats shown;
  --- `top`, `rows` and `th`, the first part shown, how many rows, and rows
  --- a part.
  record ArrangeLayer
    ruler: Buf
    lanes: Buf
    x: function(beat: number): integer
    axis: axis.Axis
    scroll: number
    zoom: number
    span: number
    top: integer
    rows: integer
    th: integer
  end

  --- Where the arrange view drew its parts last: the columns of the
  --- headers with the rule (`hw`), rows a part (`th`), how many rows,
  --- columns a beat (`zoom`), the beats the timeline shows (`span`) and
  --- the time axis that placed them (`axis`, paw/axis.tl).
  interface ArrangeGeometry
    hw: integer
    th: integer
    rows: integer
    zoom: number
    span: number
    axis: axis.Axis
  end

  --- The arrange view (paw/views/arrange.tl), as other modules use it:
  --- what an extension draws on its timeline (`layers`, by name, in name
  --- order); its scroll, its
  --- geometry, and its time axis (`axis`, paw/axis.tl): the column of a
  --- beat, and the beat of a column.
  interface ArrangeView is View
    scroll: number
    top: integer
    geometry: ArrangeGeometry
    layers: {string: function(view: ArrangeView, layer: ArrangeLayer)}
    axis: axis.Axis
    center: function(self: ArrangeView)
    place: function(self: ArrangeView, right?: boolean)
    scroll_by: function(self: ArrangeView, bars: number)
  end

  --- An entry of a menu at the pointer (`paw.ui.menu`): its `label`, what
  --- choosing it does (`run`) or the entries of its submenu (`items`), the
  --- keys that do the same (`keys`, shown at the right), a mark when it is
  --- `checked`, and `enabled = false` to show it but not choose it. An
  --- entry that the window does itself names it in `window` (paw/window_menus.tl).
  --- `separator`, or the text `"-"` in place of an entry, is a line.
  record MenuItem
    label: string
    run: function()
    items: {MenuEntry}
    keys: string
    checked: boolean
    enabled: boolean
    window: string
    separator: boolean
  end

  --- An entry of a menu, or `"-"` for a line between entries.
  type MenuEntry = string | MenuItem

  --- A candidate that the open prompt offers: its `label` and its `desc`.
  record PromptCandidate
    label: string
    desc: string
  end

  --- Where `paw.ui.menu` opens: a cell of the screen.
  record MenuOptions
    x: number
    y: number
  end

  --- Where a view is on the screen (`paw.ui.arrange`): its name, its
  --- window, and its rectangle in cells.
  record ScreenRect
    name: string
    win: integer
    x: integer
    y: integer
    w: integer
    h: integer
    after: string
  end

  --- The view that floats over the others (`paw.ui.open`), and the view
  --- that has the keyboard after it.
  record Float
    name: string
    title: string
    width: integer
    height: integer
    top: boolean
    near_cursor: boolean
    back: string
    --- How many frames the terminal of the seat had shown when the float
    --- opened (`paw.api.frames_shown`).
    opened: integer
  end

  -- Buffer types -----------------------------------------------------------------

  --- What a scope is made from (paw/scope.tl). A group or a region scope
  --- follows its source: a part added to the group, or the region moved,
  --- changes the scope.
  type ScopeKind = types.ScopeKind

  --- A scope: what a window shows of the song (paw/scope.tl). `id` is the
  --- group, part, region or subproject ("nest") it is made of; `parts` a
  --- fixed list ("parts", "range"), nil for every part of the parent;
  --- `from` and `to` its time in beats ("range"), nil for all the time of
  --- the parent. A subproject has its own parts and timeline; `clip` is
  --- the clip of it that the window entered through, which places its
  --- beats in the song's. `parent` is the scope it was entered from (nil:
  --- the song): the window's stack.
  record Scope
    kind: ScopeKind
    id: integer
    parts: {integer}
    from: number
    to: number
    name: string
    clip: integer
    parent: Scope
  end

  --- A fold of a window (paw/folds.tl): a scope drawn in place, as one
  --- row ("group", "parts") or one column ("region", "range"). `closed`
  --- says whether it is folded now; nil for a region means that the
  --- window's fold level decides. View state: never in the project.
  type Fold = types.Fold

  --- The folds of a window of the piano roll (paw/roll_rows.tl): the
  --- pitches it hides (`hidden`) and how they were chosen (`mode`: "fit",
  --- "zM" or "zK"). A run of three hidden pitches or more shows as one gap
  --- row, but with "zM". A pitch that has a note always shows. View state:
  --- never in the project, never an undo step. The kernel keeps them
  --- (`paw.view_state.roll_folds`).
  type PitchFolds = types.RollFolds

  --- A lane of an editor (paw/editor/lanes.tl): its kind ("velocity",
  --- "cc", "bend", "param"), the number of a controller or the id of a
  --- device, the key of a parameter of that device (`param`), its rows
  --- (nil: as the height of the window gives), and in a note line the
  --- place of the field that has the cursor (nil: the first).
  record EditorLane
    kind: string
    number: integer
    param: string
    height: integer
    field: integer
  end

  --- The lanes of a window of an editor (paw/editor/lanes.tl): the set in
  --- order, the lane that has the keys (`focus`, 0 for the rows of the
  --- editor), the clip whose lanes the set shows (`clip`), and whether the
  --- user changed the set (`custom`). View state: never in the project,
  --- never an undo step.
  record EditorLanes
    list: {EditorLane}
    focus: integer
    clip: integer
    custom: boolean
  end

  --- A window of the layout (paw/layout.tl): its id, the view or buffer
  --- type it shows, its buffer, its options and its own state. An
  --- interface: a window of the layout is a node of a tab's tree too
  --- (`paw.layout.Node`). `scope` is the part of the song it shows, the
  --- innermost level of its stack (nil: the whole song). The kernel keeps
  --- its folds (paw/folds.tl), how tall its rows are (paw/vzoom.tl) and
  --- the folds of the rows of pitch of the piano roll
  --- (`paw.view_state.roll_folds`). `note_zoom` is the piano roll's
  --- columns per beat (nil: as `paw.opt.note_zoom` says). `lanes` are the
  --- lanes of an editor under its rows (paw/editor/lanes.tl).
  interface Window
    id: integer
    view: string
    buf: integer
    hidden: boolean
    opts: {string: string | number | boolean}
    state: {string: string | number | boolean}
    note_zoom: number
    lanes: EditorLanes
  end

  --- A buffer (paw/layout.tl): its number, its name, its type, the
  --- target it was made for, the state that the type's `create` gave,
  --- and its options, from the type's `options`.
  record LayoutBuffer
    id: integer
    name: string
    type: string
    target: string
    listed: boolean
    single: boolean
    state: {string: string | number | boolean}
    options: {string: string | number | boolean}
  end

  --- How a buffer type keeps the time of a window (`timebind`): the beat
  --- at the left edge, the columns of a beat, and the beats shown.
  record TimeAxis
    get: function(win: Window): number, number, number
    set: function(win: Window, left: number, zoom: number)
  end

  --- A buffer type (`paw.buftype`): a buffer for each target, shown in
  --- any number of windows. Its functions get the window, whose `state`
  --- is the window's own, and `ctx.buf`, the buffer.
  interface Buftype is Powers
    name: string
    --- The state of a new buffer for `target`. A type that cannot claim the
    --- target gives nil and the reason, and paw makes no buffer.
    create: function(target: string, buf: LayoutBuffer): {string: string | number | boolean}, string
    render: function(win: Window, buf: Buf, ctx?: RenderContext)
    on_key: function(win: Window, key: string): boolean
    --- Whether `on_key` takes the Alt key `key` (see `View.takes_alt`).
    takes_alt: function(win: Window, key: string): boolean
    on_mouse: function(win: Window, e: MouseEvent): boolean
    title: function(buf: LayoutBuffer): string
    bufname: function(target: string, buf: LayoutBuffer): string
    options: {string: string | number | boolean}
    listed: boolean
    modal: boolean
    --- As `is_list` of a view: when a project opens, a window of the type
    --- gives the keyboard to another view.
    is_list: boolean | function(win: Window): boolean
    delete: function(buf: LayoutBuffer)
    alive: function(buf: LayoutBuffer): boolean
    time: TimeAxis
    claims: function(name: string): boolean
    window: function(): Window
    grid: function(win: Window): Grid
    describe: function(win: Window): Description
    status: function(win: Window, ctx?: StatusContext): string | {Piece}
    subscope: function(win: Window): string
    paint: function(win: Window, g: Painter, ctx?: PaintContext)
    pointer: function(win: Window, e: PointerEvent): boolean
    help: string
  end

  -- Text buffers -----------------------------------------------------------------

  --- An item that a kind of text buffer reads: one line, with its id.
  interface TextItem
    id: integer | string
  end

  --- What a kind's functions get: the buffer, the kind, what the pattern
  --- took from the name, and the name.
  record TextContext
    buf: LayoutBuffer
    kind: TextKindInfo
    args: {string}
    target: string
  end

  --- A line that changed (`changes.changed`): its fields as read and as
  --- they are now, and the names of the fields that differ.
  --- `row` is the line's row in the text.
  record TextChange<F>
    id: integer | string
    fields: F
    base: F
    keys: {string}
    row: integer
  end

  --- A line that is new, a copy, gone or moved: its row in the text
  --- (`row`; of a line gone, where it was read), its place among the
  --- lines that read (`place`) and where it was read (`from`).
  record TextLine<F>
    id: integer | string
    copy_of: integer | string
    fields: F
    base: F
    keys: {string}
    row: integer
    place: integer
    from: integer
  end

  --- A line that does not read: its row, its text and what is wrong.
  record TextError
    row: integer
    text: string
    error: string
  end

  --- What changed in the text, for `plan`: also the lines that do not
  --- read, and `moved` when the lines kept are in another order.
  record TextChanges<F>
    changed: {TextChange<F>}
    deleted: {TextLine<F>}
    copied: {TextLine<F>}
    added: {TextLine<F>}
    lines: {TextLine<F>}
    moves: {TextLine<F>}
    errors: {TextError}
    moved: boolean
  end

  --- What the steps of a plan share: what each step made for a line,
  --- and the functions that undo a change outside the project.
  record PlanState
    made: {integer: integer | string}
    undo: {function()}
  end

  --- A step of a plan: what it does, in words, and `run`.
  record PlanStep
    text: string
    quiet: boolean
    --- A line of what the plan also deletes: shown under the changes,
    --- under "This also deletes:", and never run.
    loss: boolean
    run: function(state: PlanState)
  end

  --- A kind of text buffer (`paw.textbuf.kind`): a list edited as text.
  --- It reads items (`I`), writes each as cells, reads a line back into
  --- fields (`F`), and makes a plan of steps from the changes.
  --- A kind of text buffer, whatever its items and fields: what a kind's
  --- functions and keys get as `ctx.kind`. A kind with fields of its own
  --- (`tree` of the files' kinds) is read with a cast.
  interface TextKindInfo
    name: string
    pattern: string
    readonly: string
    --- The lines are to edit and use, not to write: `:w` gives this
    --- message, and `:q` closes the window with the changes.
    scratch: string
    gutter: boolean
    static: boolean
    hint: string
    --- `:w` applies the plan at once, with no float to confirm it, and
    --- gives the text of each step that is not quiet: for a kind whose
    --- lines are one text that the kernel checks as a whole. A plan with a
    --- step that is a `loss` still shows the float. A plan with
    --- no step gives its second value as the message.
    direct: boolean
    --- The steps change only the project: the plan runs them in a dry run
    --- first, and lists the lanes and clips that they delete.
    dry_run: boolean
  end

  --- The words that can come next in a line of a text buffer: they stand
  --- in place of what was typed from column `from` (the first is 0).
  record TextWords
    from: integer
    words: {string}
  end

  record TextKind<I is TextItem, F> is Powers, TextKindInfo
    name: string
    pattern: string
    title: function(ctx?: TextContext): string
    read: function(ctx?: TextContext): {I}, string
    format: function(item: I, ctx?: TextContext): {string}
    parse: function(text: string, ctx?: TextContext): F, string
    plan: function(changes: TextChanges<F>, ctx?: TextContext): {PlanStep}, string
    keywords: {string: boolean}
    open: function(ctx?: TextContext, line?: TextLine<F>, text?: string)
    parent: function(ctx?: TextContext): string
    readonly: string
    gutter: boolean
    static: boolean
    paint: function(
      buf: Buf,
      x: integer,
      y: integer,
      text: string,
      kind: TextKind<I, F>,
      width: integer,
      row: integer,
      lbuf: LayoutBuffer
    )
    style: function(cell: string, index: integer): string
    first_style: string
    hint: string
    describe: function(ctx?: TextContext): Description
    --- The words that `<Tab>` puts in insert mode, for the text of the
    --- line `row` before the cursor. A kind without it takes `<Tab>` as
    --- two spaces.
    complete: function(ctx: TextContext, before: string, row: integer): TextWords
    status: function(ctx?: TextContext, line?: StatusContext): string | {Piece}
    keys: {{string}}
  end

  -- The status line --------------------------------------------------------------

  --- The characters views draw with, by what they are for
  --- (`paw.draw.g`): plain ASCII ones while `paw.opt.ascii` is on.
  record Glyphs
    rule: string
    bar: string
    beat: string
    step: string
    tick: string
    cap: string
    playhead: string
    loop_in: string
    loop_out: string
    clip_start: string
    --- At the start of a note that starts in the second half of its cell.
    late_start: string
    --- Along a gap row of the piano roll: empty rows folded into one.
    gap: string
    --- In the last cell of a block of a subproject, at its right edge.
    clip_end: string
    --- Before the name of a block of a subproject.
    nest: string
    --- After the name of a linked clip.
    link: string
    --- Before the name of a muted clip.
    muted: string
    punch_in: string
    punch_out: string
    meter_full: string
    meter_half: string
    meter_off: string
    peak: string
    upper: string
    lower: string
    full: string
    slider_on: string
    knob: string
    slider_off: string
    pan_rail: string
    pan_mark: string
    fader: string
    fader_rail: string
    zero: string
    point: string
    open: string
    closed: string
    stripe: string
    stripe_sel: string
    send: string
    out: string
    chain: string
    sep: string
    dot: string
    play: string
    stop: string
    rec: string
    modified: string
    bypass: string
    on: string
    ellipsis: string
    cursor: string
    warn: string
    error: string
    hairline: string
    strip_sep: string
    tl: string
    tr: string
    bl: string
    br: string
    h: string
    v: string
    mark: string
    move_up: string
    move_down: string
    remove: string
    editor: string
    --- The end of a scope's time, on the ruler and down every row.
    scope_end: string
    --- The guide down the rows of a subproject shown under its return row.
    nest_guide: string
    --- The dotted line that closes the rows of a subproject shown in place.
    nest_close: string
    --- After the name of a subproject that the song plays in more places: `×2`.
    places: string
    --- Where a part that a row stands for has clips: on a group's row,
    --- a folded group's, and in a closed block fold.
    overview: string
    --- Before the count of sends that feed a bus: `bus ←2`.
    send_in: string
    --- The mark of a MIDI lane on its row.
    notes: string
    --- The mark of an audio lane on its row.
    wave: string
    --- On the row of a lane that feeds no strip: it is silent.
    silent: string
    --- More columns of the mixer to the right.
    more: string
    --- A cell filled from the bottom, one eighth to eight.
    eighths: {string}
  end

  --- What a status line component gets: the width of the screen, the
  --- bar (`status`, `winbar`, `inactive_winbar`, `tabline`), the mode,
  --- the focused view (and on a window's bar whether it has the keys),
  --- the glyphs, the theme, and the transport, the project and the engine
  --- (read when asked for).
  record StatusContext
    width: integer
    which: string
    mode: string
    view: string
    focused: boolean
    active: boolean
    g: Glyphs
    --- The highlight group of the mode pill by mode, of each section by
    --- its letter, and of the separators.
    record Theme
      mode: {string: string}
      a: string
      b: string
      c: string
      x: string
      y: string
      z: string
      sep: string
    end
    theme: Theme
    transport: types.Transport
    project: types.Project
    engine: types.EngineInfo
  end

  --- What a component gives: nothing, text, or pieces.
  type StatusText = string | {Piece}

  --- A value of the status line that the kernel reads and formats on each
  --- frame, with no call into Lua: the transport and the playhead's place,
  --- the time in minutes and seconds, the tempo and the signature, the
  --- load of the engine, the engine, the take that records, the part and
  --- the clip under the cursor, and the keys that wait for more keys.
  enum StatusBind
    "transport"
    "clock"
    "tempo"
    "cpu"
    "engine"
    "take"
    "cursor"
    "keys"
  end

  --- When the kernel asks a component with `fn` for its text again:
  --- "events" (the default) at each whole frame (after a key, an edit or
  --- `paw.api.ui_redraw`), "stopped" the same, but never while the song
  --- plays (it keeps the text it gave before).
  enum StatusUpdate
    "events"
    "stopped"
  end

  --- A component with `fn` that the kernel asks again at most each
  --- `every` milliseconds while something moves, between whole frames.
  record StatusEvery
    every: number
  end

  --- A status line component (`paw.status.component`). It is a value
  --- that the kernel reads and formats itself (`bind`), or a function
  --- `fn` with its `update` policy. `min` is the narrowest screen it shows
  --- on, `rank` how late it goes when the line is too long (0 never).
  --- With `key(ctx)`, `fn` runs again only when that changes. With
  --- `shrink`, its text is cut before any component goes.
  record StatusComponent
    name: string
    bind: StatusBind
    fn: function(ctx?: StatusContext): StatusText
    update: StatusUpdate | StatusEvery
    min: integer
    rank: integer
    style: string
    key: function(ctx?: StatusContext): string | number
    cond: function(ctx?: StatusContext): boolean
    fmt: function(text: string): string
    pill: boolean
    shrink: boolean
  end

  -- The part column and the ruler's bar labels --------------------------------

  --- What a component of the part column or a bar label gives: nothing,
  --- text, or pieces (`{ { "3", "PartNr" } }`).
  type ColumnCells = string | {Piece}

  --- What the part column knows of all the parts drawn, once a draw:
  --- what a component's `width` function gets. `rows` are the ids of the
  --- parts drawn, in order (`paw.groups.rows()`); `count` how many lines
  --- the counts of `j` and `k` go over (parts, and lanes in normal mode
  --- when lanes are open).
  record PartColumnFrame
    rows: {integer}
    count: integer
  end

  --- What a component of the part column draws one line from. `row` is
  --- the part's number (its place among the parts drawn, what `5G`
  --- takes); `line` 0 for the first line of the part's row, then 1, 2,
  --- for the lines under it; `kind` `part`, or `lane` (an automation
  --- lane shown as a row, `lane` its id) or `take` (a take lane), or
  --- `end` (the line that closes the parts of a subproject shown under
  --- its return row, which is the part given);
  --- `relative` how many `j` or `k` reach the line, nil for a line the
  --- counts skip; `cursor` true on the cursor's line; `width` the
  --- component's columns; `x` the column clicked, for `click` only;
  --- `glyphs` and `styles` the component's own (what `set` gave it).
  record PartColumnContext
    row: integer
    line: integer
    --- The lines of the row: the last line is `height - 1`.
    height: integer
    kind: string
    lane: integer
    relative: integer
    cursor: boolean
    width: integer
    x: integer
    g: Glyphs
    glyphs: {string: string}
    styles: {string: string}
  end

  --- How wide a component is: a number of columns, or a function of the
  --- frame that gives it (0 hides the component for this draw).
  type PartColumnWidth = function(frame: PartColumnFrame): integer

  --- A component of the part column (`paw.partcolumn.add`), as Neovim's
  --- 'statuscolumn': its place among the others (`order`, lower to the
  --- left), its `width`, what it draws on each line of a part
  --- (`render`), what a click on it does (`click`), and what `K` says of
  --- the cursor's part (`describe`, a line or nothing). `glyphs` and
  --- `styles` are the characters and highlight groups it draws with, by
  --- name, which a user changes with `paw.partcolumn.set`.
  record PartColumnComponent
    name: string
    order: number
    width: integer | PartColumnWidth
    render: function(part: integer, ctx: PartColumnContext): ColumnCells
    click: function(part: integer, ctx: PartColumnContext)
    describe: function(part: integer, ctx: PartColumnContext): string
    glyphs: {string: string}
    styles: {string: string}
    --- Added, but not put in `paw.opt.partcolumn`.
    hidden: boolean
    --- True: its columns come out of the part headers, not out of the
    --- timeline, so the timeline stays in place when it comes and goes.
    --- For a part whose width follows the project (signs, the tree of
    --- groups), not the options.
    from_header: boolean
    --- The extension whose code added or last changed it, nil for the
    --- user's (paw/ext.tl: what an extension owns).
    ext: string
  end

  --- A sign of the `signs` component (`paw.partcolumn.sign`): one
  --- character for a part, or nothing. Where several have one, the
  --- highest `priority` shows. `glyphs` and `styles` as a component's;
  --- `describe` what `K` says of the part.
  record PartSign
    name: string
    priority: integer
    render: function(part: integer, ctx: PartColumnContext): ColumnCells
    describe: function(part: integer, ctx: PartColumnContext): string
    glyphs: {string: string}
    styles: {string: string}
    --- The extension whose code added or last changed it, nil for the
    --- user's (paw/ext.tl: what an extension owns).
    ext: string
  end

  -- Heads of the arrange view's rows (paw/heads.tl) ---------------------------------

  --- The kind of row that a head shows: a part with zero or two or more
  --- lanes (`part`), one lane under its part (`lane`), a part with one
  --- lane, shown in one head (`merged`), the master (`master`), or the
  --- tempo lane (`tempo`). Until parts have lanes of their own, each part
  --- row is `merged`, and a `lane` row is an automation lane.
  enum HeadRow
    "part"
    "lane"
    "merged"
    "master"
    "tempo"
  end

  --- How wide a head is, the stripe not counted: under 15 columns
  --- (`narrow`), 15 to 22 (`default`), or 23 and more (`wide`).
  enum HeadWidth
    "narrow"
    "default"
    "wide"
  end

  --- What a head shows: the row's kind, the part (nil on the tempo lane's
  --- row), the lane (nil on a part row, the master row and the tempo
  --- lane's row), and `kind`, the name that chose the head: a kind of
  --- part, "nest" for the return row of a subproject, "curve" for an
  --- automation lane, "tempo", or "default".
  record HeadSubject
    row: HeadRow
    part: integer
    lane: integer
    kind: string
  end

  --- What a head's `rows` gets: the subject, the head's columns and its
  --- width class.
  record HeadSize
    subject: HeadSubject
    width: integer
    class: HeadWidth
  end

  --- What a press on a hit of a head does: a command as `:` takes it, or
  --- a function of the subject and the press.
  type HeadAction = string | function(s: HeadSubject, e: MouseEvent)

  --- What a head's `render` gets. `buf` holds the cells of the head only:
  --- the part column, the stripe and the rule are not in it, and paw drew
  --- the ground. `part` is the part as `paw.api.part_get` gives it.
  --- `selected` is true when the cursor is on the row, `focused` when the
  --- view has the keyboard. `g` holds the glyphs (`paw.draw.g`).
  interface HeadContext
    buf: Buf
    width: integer
    height: integer
    class: HeadWidth
    subject: HeadSubject
    part: types.Part
    lane: types.Lane
    --- The clip lane of a lane row (a derived lane), nil on the row of a
    --- part.
    clip_lane: types.ClipLane
    selected: boolean
    focused: boolean
    g: Glyphs
    --- The column before the name: the layers of other modules
    --- (`paw.ui.layer("arrange", "header", ...)`) mark there.
    mark_at: integer
    --- The column after the text of the name, as the piece `name` drew it.
    name_end: integer
    --- The row map of the window of the head, which the frame read once
    --- (`paw.groups.row_map`). Nil outside a frame of the arrange view.
    map: types.RowMap
    --- Draw the piece `name` at `x`, `y` in at most `w` columns. Gives the
    --- columns that it used: 0 when it has nothing to show or does not fit.
    piece: function(self: HeadContext, name: string, x: integer, y: integer, w: integer): integer
    --- Draw one line of pieces: `left` from the left, `right` from the
    --- right. The last piece of `left` gets the columns that are left.
    --- When the room is short, the piece with the lowest `keep` goes first.
    line: function(self: HeadContext, y: integer, left: {string}, right: {string})
    --- Write `words` in `style` at `x`, `y`, cut with "…" to `w` columns.
    text: function(self: HeadContext, x: integer, y: integer, w: integer, words: string, style: string)
    --- Show the picture `key` (`paw.canvas.image`) over `x, y, w, h`: an
    --- image where the terminal shows images, else half blocks. Shows
    --- nothing when `paw.opt.head_pictures` is false. Gives true when it
    --- showed the picture.
    picture: function(self: HeadContext, x: integer, y: integer, w: integer, h: integer, key: string): boolean
    --- A context for a part of the head, for example the columns beside a
    --- picture.
    sub: function(self: HeadContext, x: integer, y: integer, w: integer, h: integer): HeadContext
    --- A press of the pointer on the cells `x, y, w, h` does `action`.
    --- `name` is a word for the hit, for the tests and the hints.
    hit: function(self: HeadContext, x: integer, y: integer, w: integer, h: integer, action: HeadAction, name?: string)
  end

  --- A key of a head: `<localleader>` and `lhs`, only while the cursor is
  --- on a row of the head. `run` is a command as `:` takes it, or a
  --- function of the subject of the row.
  record HeadKey
    lhs: string
    run: string | function(s: HeadSubject)
    desc: string
  end

  --- A head (`paw.heads.define`): what the left part of a row in the
  --- arrange view shows.
  record Head
    name: string
    title: string
    --- The rows that the head wishes for, 1 to 6. Nil: the height of the
    --- view. It depends only on the subject's settings and the width
    --- class, never on data that comes late (a picture that loads).
    rows: function(size: HeadSize): integer
    render: function(ctx: HeadContext)
    keys: {HeadKey}
    --- Lines that `K` adds after the lines of paw.
    describe: function(s: HeadSubject): {string}
    --- What the head reads outside the project, as text: the singer, a
    --- file. A change of it draws the head again on the next whole frame of
    --- the view. A move of the cursor alone does not read it, so when what
    --- it reads changes, call `paw.ui.redraw()`. A head whose `render`
    --- reads the cursor or a level (`paw.cursor`, `paw.audio.level`,
    --- `paw.draw.part_peak`) is drawn again on each move and each change of
    --- the level. The `meter` and `input` pieces show a level without that
    --- cost, and a head has one `meter` and one `input`.
    stamp: function(s: HeadSubject): string
    --- The extension that defined it (paw/ext.tl), nil for the user's.
    ext: string
  end

  --- A piece of a head (`paw.heads.piece`): a small drawing that heads
  --- share. `keep` is higher for a piece that stays longer when the room
  --- is short. `min` is the fewest columns that it draws in. `width` gives
  --- the columns that it takes on the right of a line (nil: `min`). `line`
  --- is true for a piece that takes a whole line. `edge` is true for a
  --- piece that starts in the first column when it comes first on a line
  --- (else that column stays empty). `flags` are the switches that it
  --- shows: "mute", "solo", "armed", "monitor". `has` tells whether it has
  --- something to show (nil: always).
  record HeadPiece
    name: string
    keep: integer
    min: integer
    width: function(ctx: HeadContext): integer
    line: boolean
    edge: boolean
    flags: {string}
    has: function(ctx: HeadContext): boolean
    draw: function(ctx: HeadContext, x: integer, y: integer, w: integer): integer
    ext: string
  end

  --- A line of a head that `paw.heads.compose` makes: the pieces from the
  --- left and the pieces from the right.
  record HeadLine
    left: {string}
    right: {string}
  end

  --- The time in sight of a window's ruler, as a row or a namespace
  --- computes its marks from it. Beats are the window's: `here(beat)`
  --- gives the window's beat of a beat of the song (they differ inside a
  --- subproject), and `from` and `to` are the time of the window's scope
  --- (nil when it shows all of the song). `left` and `right` are the beats
  --- at the edges of the ruler, and `axis` (paw/axis.tl) places them. A row
  --- or a namespace with `sight = false` gets no `axis`, and its `left` and
  --- `right` are the edges of a stretch of time wider than the ruler: it
  --- gives each mark of that stretch, and the ruler keeps them while you
  --- scroll and zoom inside it.
  --- `folded(beat)` is true for a beat inside a closed time fold, after
  --- its start, and `closed(id)` for a region folded into its column.
  --- `cursor` is the cursor's beat in the window (nil when the cursor is
  --- elsewhere). `glyphs` and `styles` are those of the row or the
  --- namespace. A row's `height` gets the fields of time only. A row's
  --- `draw` gets its lines over the timeline (`buf`) and over the part
  --- headers (`header`).
  record RulerContext
    here: function(song_beat: number): number
    from: number
    to: number
    left: number
    right: number
    axis: axis.Axis
    folded: function(beat: number): boolean
    closed: function(region: integer): boolean
    cursor: number
    --- The rows that show, from the top (nil: `paw.opt.rulerrows`): a view
    --- with rows of its own, as the piano roll, gives them.
    rows: {string}
    --- The view whose ruler it is ("arrange", "pianoroll"): a namespace of
    --- one view gives marks only to its ruler.
    view: string
    glyphs: {string: string}
    styles: {string: string}
    buf: Buf
    header: Buf
  end

  --- A mark of the ruler: a thing at a time (`beat`), or over a stretch
  --- of time (`beat` to `to`).
  ---
  --- A mark at a time has a `sign`, one cell in the column of its time,
  --- and a `label`, the text after the sign (or from that column when
  --- there is no sign). A `whole` label (a number, a value) is shown whole
  --- or not at all; another label gets shorter with `…`. `priority` says
  --- which sign a column shows and which label keeps its room: the higher
  --- one. `style` is the style of the sign and the label, `label_style`
  --- the style of the label when it differs. `edge` puts the sign in the
  --- cell before the column of its time, as the loop's edges are. A label
  --- never covers a sign, except a `soft` one of a lower priority: a mark
  --- of the grid, as the ticks of the beats and the edges of the loop are,
  --- that shows only in a cell no such label takes. A `soft` sign doesn't
  --- show in the column of a label of a higher priority either, as the
  --- point of the cursor doesn't show on the number of a bar.
  ---
  --- A mark with `to` colors the background of its stretch in `style`,
  --- and gives no text. A sign or a label in the stretch takes the style
  --- that `restyle` gives for its own style, if any.
  ---
  --- `row` or `over` names the row that shows it: `row` gives that row a
  --- line for it, `over` only draws on the row when the row has lines.
  --- `line` is the line of the row, from 0. `text` says what the mark is
  --- for `K` (the label when not given). `kind` and `ref` say what it marks
  --- (`"region"` and the id of the region), for the pointer, and a click on
  --- the mark runs `cmd`, a command, when it has one. `ns` is the name of
  --- the namespace, and `id` the id that `paw.extmarks.set` gave.
  ---
  --- A mark with `stays_to` stays in sight at the left edge of the ruler
  --- while its beat is left of the edge and `stays_to` is right of it, with
  --- the sign `stays_sign`: the name of a section whose start scrolled
  --- away.
  record RulerMark
    id: integer
    ns: string
    beat: number
    to: number
    sign: string
    label: string
    whole: boolean
    priority: integer
    style: string
    label_style: string
    edge: boolean
    soft: boolean
    restyle: {string: string}
    row: string
    over: string
    line: integer
    text: string
    kind: string
    ref: integer
    cmd: string
    stays_to: number
    stays_sign: string
  end

  --- A row of the ruler whose marks the kernel makes: the numbers of the
  --- bars, and the ticks of the beats.
  enum KernelRulerRow
    "bars"
    "beats"
  end

  --- A row of the ruler (`paw.ruler.row`): a line, or a few, that the
  --- user puts in its place with `paw.opt.rulerrows`. `marks(ctx)` gives
  --- its marks for the time in sight (beats of the window). `height(ctx)`
  --- gives how many lines it takes now (one when not given; 0 hides it).
  --- `draw(ctx)` draws its lines itself, as the tempo lane does. With
  --- `over`, it has no line of its own and draws on that row, as the
  --- beats do on the bars. `priority` is the priority of the marks that
  --- give none, and `glyphs` and `styles` are what it draws with
  --- (`paw.ruler.set`). `after` names the row that it goes after in
  --- `paw.opt.rulerrows` when it is added; `hidden` keeps it out.
  --- `kernel` names the row of paw whose marks the kernel makes; such a
  --- row has no `marks`. `sight = false` says that `marks`, `height` and
  --- `draw` do not read the time in sight (`ctx.axis`, `ctx.left`,
  --- `ctx.right`): then a scroll or a zoom draws the ruler with no call into
  --- Lua (see `RulerContext`). A row that does not say so reads it.
  record RulerRow
    name: string
    sight: boolean
    marks: function(ctx: RulerContext): {RulerMark}
    kernel: KernelRulerRow
    height: function(ctx: RulerContext): integer
    draw: function(ctx: RulerContext)
    over: string
    priority: integer
    after: string
    hidden: boolean
    glyphs: {string: string}
    styles: {string: string}
    --- The extension whose code added or last changed it, nil for the
    --- user's (paw/ext.tl: what an extension owns).
    ext: string
  end

  --- A namespace of marks (`paw.extmarks.namespace`): the marks of one owner,
  --- by id, and where they go (`route`: `"row:name"` or `"over:name"`).
  --- `source(ctx)`, when it is given, computes the marks for the time in
  --- sight, in beats of the window, as paw does for its own namespaces.
  --- The marks that `paw.extmarks.set` puts are at beats of the song.
  --- `sight = false` says that `source` does not read the time in sight,
  --- as for a row (`RulerRow`).
  record RulerNamespace
    name: string
    sight: boolean
    id: integer
    route: string
    priority: integer
    glyphs: {string: string}
    styles: {string: string}
    source: function(ctx: RulerContext): {RulerMark}
    marks: {integer: RulerMark}
    --- The extension whose code made or last changed it, nil for the
    --- user's.
    ext: string
  end

  --- What `paw.ruler.set` changes of a row or a namespace: only the fields
  --- given; `glyphs` and `styles` are merged into its own.
  record RulerPatch
    priority: integer
    glyphs: {string: string}
    styles: {string: string}
  end

  --- What `paw.partcolumn.set` and `paw.partcolumn.set_sign` change of
  --- a component or a sign: only the fields given; `glyphs` and `styles`
  --- are merged into its own.
  record ColumnPatch
    order: number
    width: integer | PartColumnWidth
    priority: integer
    render: function(part: integer, ctx: PartColumnContext): ColumnCells
    click: function(part: integer, ctx: PartColumnContext)
    describe: function(part: integer, ctx: PartColumnContext): string
    glyphs: {string: string}
    styles: {string: string}
  end

  -- Insert mode in the arrange view ------------------------------------------------

  --- How long an inserted item is: a number of beats, or text: `"2 bars"`,
  --- `"3 steps"` (grid steps), `"8 beats"`, or `"mark"` (up to the next
  --- mark, or the start or the end of a region, after the cursor).
  type InsertLength = number | string

  --- What an insert key gets (`paw.insert`): the key and the kind as it is
  --- for the cursor's part (`per_part` applied), the cursor's part
  --- (nil when the cursor is on no part, the id of the master on the master part) and lane
  --- (the automation lane row it is on, or nil), the beat, the length in
  --- beats (from the kind's `length`), and `index` of `count` (`3m` makes
  --- three: 1, 2, 3). `name` is the kind's `name`, with `%d` made a number:
  --- the number of the clip on its part, of the mark or of the region.
  --- `placed(item)` is for a kind that asks first (a file): it gives the
  --- item when it is made, as `insert` returns it otherwise.
  record InsertContext
    key: string
    spec: InsertKind
    part: integer
    lane: integer
    beat: number
    length: number
    index: integer
    count: integer
    name: string
    placed: function(item: InsertedItem)
  end

  --- What an insert key made. `what` is a word (`clip`, `mark`,
  --- `region`, `point`, or the kind's own) and `id` its id. The cursor
  --- goes on by `length` beats. When it is nil, the cursor stays, and the
  --- same key again inserts one grid step later. `remove` takes the item
  --- back (`<BS>`). `text` says what it is, in the message.
  record InsertedItem
    what: string
    id: integer
    start: number
    length: number
    text: string
    remove: function()
  end

  --- An entry that an extension adds to a list of keys (an insert kind,
  --- a key of the pencil): its key, what it does in a few words, its
  --- place in the lists (lower first, then by key; 50 when not given),
  --- and the extension that added it (nil for the user's).
  --- `paw.ext.unload` takes away the entries of an extension.
  interface OwnedEntry is util.Ordered
    desc: string
    ext: string
  end

  --- A key of the arrange view's insert mode (`paw.insert.add`): what it
  --- inserts at the cursor. `kind` is `midi`, `audio` (a file, asked
  --- for), `region`, `mark`, `automation` (a point of the lane), or the
  --- name of a kind of clip (`paw.clip_kinds`); `insert(ctx)` in place of
  --- what the kind does gives full control. The data of what it inserts:
  --- `length`, `name` (`"Verse %d"`), `notes` that a MIDI clip starts
  --- with, `args` for a kind of clip's `create`. `parts` lists the kinds
  --- of part it goes on (`part` for a part of no kind; nil for every
  --- one), and `per_part` changes it on a kind of part. `open(ctx,
  --- item)` is what `<CR>` does after it: open the item in its editor.
  --- `order` places it in `paw.opt.insertkeys` when it is added;
  --- `hidden` keeps it out of `paw.opt.insertkeys`.
  ---
  --- With `view = "devices"` it is a key of the insert mode of the devices
  --- view, listed in `paw.opt.graph_insertkeys`: it inserts the device
  --- `device` (with the preset `preset`), or a split of the kind `split`
  --- (`chain` is a rack, which asks for its name).
  record InsertKind is OwnedEntry
    view: string
    device: string
    preset: string
    split: string
    kind: string
    length: InsertLength
    name: string
    notes: {objects.NoteInput}
    args: {string}
    parts: {string}
    per_part: {string: InsertPatch}
    insert: function(ctx: InsertContext): InsertedItem, string
    open: function(ctx: InsertContext, item: InsertedItem)
    hidden: boolean
  end

  --- What `paw.insert.set` changes of a key: only the fields given. `key`
  --- moves it to another key.
  record InsertPatch
    key: string
    kind: string
    desc: string
    length: InsertLength
    name: string
    notes: {objects.NoteInput}
    args: {string}
    parts: {string}
    per_part: {string: InsertPatch}
    insert: function(ctx: InsertContext): InsertedItem, string
    open: function(ctx: InsertContext, item: InsertedItem)
    order: integer
    hidden: boolean
  end

  -- Step input -------------------------------------------------------------------

  --- A key that the controller played for step input (`paw.step.target`):
  --- its pitch, its velocity (1 to 127, or `paw.opt.step_velocity`), its
  --- MIDI 2.0 attribute, where it came from, and `chord` when another key
  --- is still held (the key joins the chord of that key).
  record StepNote
    pitch: integer
    velocity: integer
    attr: types.NoteAttr
    channel: integer
    port: string
    chord: boolean
  end

  --- A view that takes step input (`paw.step.target(name, spec)`).
  --- `active()` is true while it listens. `part()` is the part whose
  --- MIDI input it listens to, and that plays the controller. `note(e)`
  --- enters a key, `release()` is told when the last held key is released,
  --- and `status()` is its title, for example `STEP C4 · 1 beat`.
  --- `actions` does what a control of the controller asks
  --- (`paw.step.bind`), by the name of the action: `rest`, `tie`, `back`,
  --- `dur.8` and the others. An action that the target does not have says
  --- `not here: <action>`.
  interface StepTarget
    active: function(): boolean
    part: function(): integer
    note: function(e: StepNote)
    release: function()
    status: function(): string
    actions: {string: StepAction}
  end

  --- An action of step input: `count` is how many times (1 from a control).
  type StepAction = function(count: integer)

  --- A control of the controller (`paw.step.bind`): a key or pad (`note`)
  --- or a controller (`cc`, 64 the sustain pedal), 0 to 127, from the port
  --- of that name (every port when left out), on `channel` 1 to 16 (every
  --- channel when left out).
  record StepSource
    port: string
    channel: integer
    note: integer
    cc: integer
  end

  --- What a control does besides one action (`paw.step.bind`): `keys`, the
  --- keys typed in the view (`"=8t"`); or `down`, the action when no key is
  --- held, and `held`, the action while keys are held (the sustain pedal:
  --- `{ down = "rest", held = "tie" }`).
  record StepDo
    keys: string
    down: string
    held: string
  end

  -- Pickers ----------------------------------------------------------------------

  --- What `audition(item)` gives: a label, and with `loading()` whether
  --- it is still made ready, and `keep(item)` in place of `on_choose`.
  record Hearing<T>
    label: string
    loading: function(): boolean
    keep: function(item: T)
  end

  --- An action of a picker on another key. `desc` lists the key at the
  --- bottom, `keep` keeps the picker open, and `refresh` makes the line
  --- of the item again after `fn`, for an action that changes what the
  --- line shows (a check box, say).
  record PickAction<T>
    fn: function(item: T, query: string)
    desc: string
    keep: boolean
    refresh: boolean
  end

  --- What every picker has, whatever its items: what `paw.pick.sources`
  --- holds, and what the picker of pickers lists.
  interface PickInfo
    title: string
    desc: string
  end

  --- What a source that is a function gets, and what `paw.pick(name,
  --- extra)` gives it: `query` is typed in already.
  record PickExtra
    query: string
  end

  --- A source of `paw.pick.sources`: a picker, or a function that makes
  --- one.
  type PickEntry = PickInfo | function(extra: PickExtra): PickInfo

  --- A picker of items of type `T` (`paw.pick`, `paw.pick.sources`): the
  --- items, the line of each, and what Enter does. A source in
  --- `paw.pick.sources` has a `desc` too. The top of paw/pick.tl tells
  --- each field.
  record PickSource<T> is PickInfo
    prompt: string
    query: string
    items: {T} | function(): {T}
    more: function(ms: number): {T}, boolean, string
    format: function(item: T): string
    primary: function(item: T): string
    search: function(item: T): string
    on_choose: function(item: T)
    on_choose_multi: function(items: {T})
    on_cancel: function()
    on_no_match: function(query: string)
    preview: function(item: T, width: integer, height: integer): {string | PageLine}
    actions: {string: function(item: T, query: string) | PickAction<T>}
    multi: boolean
    width: integer
    height: integer
    top: boolean
    choose: string
    empty: string
    mode: string
    rank: function(item: T, query: string, text: string): number
    boost: function(item: T): number
    location: function(item: T): string | Location
    open: function(item: T, how: string)
    delete: function(items: {T})
    insert: function(item: T)
    audition: function(item: T): string | Hearing<T>
    audition_key: string
    audition_default: boolean
    audition_delay: function(item: T, ms: number): number
  end

  -- Queries and grep -------------------------------------------------------------

  --- The kinds of node of a query. `project` is the root of the tree,
  --- which a query does not find.
  enum QueryKind
    "project"
    "part"
    "group"
    "clip"
    "note"
    "cc"
    "device"
    "lane"
    "point"
    "mark"
    "region"
  end

  --- A node of a query: `data` is the thing as `paw.api` gives it, the
  --- record of its kind (types.Part, types.Clip, types.Note, ...).
  --- Cast it to that record: `node.data as paw.types.Note`.
  record QueryNode
    kind: QueryKind
    id: integer
    data: QueryData
    parent: QueryNode
    part: integer
    clip: integer
    index: integer
    place: integer
    location: Location
    text: string
  end

  --- The fields that the data of every kind of node may have. Each kind
  --- has the rest of its record.
  interface QueryData
    id: integer
    name: string
    meta: types.Meta
  end

  --- What a query field gives: a number, text, true or false, or a list
  --- of texts any of which may match.
  type QueryValue = number | string | boolean | {string}

  --- A field of a kind of node (`paw.query.field`).
  type QueryField = function(node: QueryNode): QueryValue

  --- A part of an address (paw/address.tl): a stretch of time `{ from,
  --- to }` in beats, notes by id, pitches `{ low, high }`, or a value; in
  --- a render, a stretch `{ from, to }` in seconds; in a page of help
  --- (`paw://help/...`), a line of its source, the byte of the line and
  --- the words found there (`text`, from `:helpgrep`).
  record Selector
    time: {number}
    notes: {integer}
    pitch: {number}
    value: number
    seconds: {number}
    line: integer
    col: integer
    text: string
  end

  --- A place: an address and, optionally, a part of it.
  record Location
    uri: string
    selector: Selector
  end

  --- How a view places locations (`paw.ui.locator`): `at` the location
  --- under its cursor, `position` where its cursor is and `place` where a
  --- location is in it (with `anywhere`, also one it does not show now),
  --- each as a list of numbers to sort by; `go` puts its cursor there.
  record Locator
    at: function(): Location
    position: function(): {number}
    place: function(location: Location, anywhere?: boolean): {number}
    go: function(location: Location)
  end

  --- A text that `paw.grep` searches: what it says, what kind of text it
  --- is (`part`, `lyric`), where it is (an address or a location), and
  --- that place in a few words.
  record GrepRecord
    text: string
    field: string
    location: string | Location
    where: string
  end

  --- A source of text for grep: it calls `add` for each text.
  type GrepSource = function(add: function(record: GrepRecord))

  -- Health -------------------------------------------------------------------------

  --- What a check reports through: `ok`, `info`, `warn` and `error`,
  --- each with a text and, for the last two, advice (a line or a list).
  record Health
    ok: function(text: string)
    info: function(text: string, advice?: string | {string})
    warn: function(text: string, advice?: string | {string})
    error: function(text: string, advice?: string | {string})
  end

  --- A health check (`paw.health.register`).
  type HealthCheck = function(h: Health)

  --- What `paw.health.register` takes besides the check.
  record HealthOptions
    desc: string
  end

  -- Kinds (paw.kinds) -----------------------------------------------------------

  --- What a kind of each family of `paw.kinds` has: its name (which
  --- `paw.kinds.define` sets), its title, and the schema of its data in
  --- the words of JSON Schema. A tool (the MCP server) writes the data of
  --- a kind only when the kind gives a schema.
  interface Kind
    name: string
    title: string
    schema: {string: types.ParamSchema}
  end

  --- A stream kind (`paw.kinds.define("stream", ...)`): what a lane
  --- carries. `time` is what its positions count, `records` is true for a
  --- stream of events and false for a signal, `control` is true for a
  --- stream that changes parameters, and `props` gives the properties of
  --- a stream type of the kind (`midi` with `lyrics`).
  record StreamKind is Kind
    time: types.StreamTime
    records: boolean
    control: boolean
    props: {string: types.ParamSchema}
  end

  --- A declared key of `meta` (`paw.meta.define`): the version of its
  --- data, so that its owner can move data of an older version.
  record MetaKey is Kind
    version: integer
    --- The names of its fields that hold the written time of a note, for a
    --- key of `note.meta` (`paw.written`).
    written: types.WrittenFields
    --- Where its data in the `meta` of a clip holds beats of the clip: the
    --- times of each list of items, by the path of the list (`marks`,
    --- `layout.breaks`).
    times: {string: types.ListTimes}
  end

  -- Kinds of producer ------------------------------------------------------------

  --- When a producer runs: in the engine (`live`, a device), on the kernel
  --- thread in the work steps of a turn (`kernel`), or as a bake job
  --- (`bake`).
  enum ProducerTier
    "live"
    "kernel"
    "bake"
  end

  --- A port of a producer: its name, true for an output, and the kind of
  --- stream that it carries (`midi`, `audio`).
  record ProducerPort
    port: string
    out: boolean
    type: string
    props: types.StreamProps
  end

  --- What the `run` of a producer gets: the content of each input clip as
  --- `paw.api.clip_take` gives it, the first of them as `input`, the
  --- params and the seed of the derive, and `step`, which says that the
  --- job did `ms` milliseconds of work (1 when not given). The jobs of one
  --- turn share a budget of 50 of them: a job that is over it waits for
  --- the next turn there. `progress` says the share of the job that is
  --- done, from 0 to 1, for the head of a derived lane.
  record ProducerRun
    inputs: {types.TakeContent}
    input: types.TakeContent
    params: types.Meta
    seed: integer
    step: function(self: ProducerRun, ms?: number)
    progress: function(self: ProducerRun, share: number)
  end

  --- The kind of a control of a singer: a curve over the note, a value,
  --- a record of values with a switch, a choice among names, a parameter
  --- of a device of the part, or the phonemes of the lyric.
  enum ProducerControlKind
    "curve"
    "value"
    "record"
    "choice"
    "param"
    "phonemes"
  end

  --- A phoneme of a note: its text, and where it starts, in ticks of
  --- `paw.timegrid` from the start of the note (below 0 before it). A
  --- start in ticks keeps its place in the beat when the tempo changes.
  record Phoneme
    phoneme: string
    tick: integer
  end

  --- A value that a producer reads on each note (`controls` of a
  --- `ProducerKind`). The note keeps it in its `meta`, under the key of
  --- the producer (`meta` of the kind) and then `key`. `label` names it in
  --- the editors (`key` when not given), and `unit` gives its unit.
  --- - A `curve` is a lane of the note (`over` "note"): the own moves of
  ---   the note of the type `move` (`bend`, `pressure` or `cc` with
  ---   `number`), so that it goes with the note. `range` is its least and
  ---   most value in `unit`.
  --- - A `value` is a number from `range[1]` to `range[2]`, a field of the
  ---   note line, `step` (1 when not given) for each `+` or `-`, and
  ---   `default` when the note has none.
  --- - A `record` is a field of the note line with values by name
  ---   (`fields`: name to unit) and a switch (`toggle`: the name of the
  ---   switch, which `~` switches).
  --- - A `choice` is a field of the note line with one of the names that
  ---   `choices(part)` gives, or none (the part's own). A typed text that
  ---   is not a whole name means the names that `find(part, text)` gives,
  ---   or else the names that hold it in any case; it must mean one.
  --- - A `param` is the parameter `param` of a device of the part: the
  ---   note line shows its value at the start of the note.
  --- - The `phonemes` are the phoneme row: `split(lyric)` gives the
  ---   phonemes that the producer sings for a lyric. `of(note, clip)`,
  ---   when given, gives them in the context of the phrase of the note,
  ---   and true while they are not ready. `short(name, note, clip)`, when
  ---   given, is the name that the editors show for a phoneme, and
  ---   `full(typed, note, clip)` the name of a typed one.
  record ProducerControl
    key: string
    kind: ProducerControlKind
    label: string
    unit: string
    range: {number}
    step: number
    default: number
    over: string
    move: types.ControlType
    number: integer
    fields: {string: string}
    toggle: string
    choices: function(part: integer): {string}
    find: function(part: integer, text: string): {string}
    param: string
    split: function(lyric: string): {Phoneme}
    of: function(note: types.Note, clip: types.Clip): {Phoneme}, boolean
    short: function(name: string, note: types.Note, clip: types.Clip): string
    full: function(typed: string, note: types.Note, clip: types.Clip): string
  end

  --- A kind of producer (`paw.producers.define`): what makes a derived
  --- take. `tier` says where it runs, `version` (1 when not given) is the
  --- version of what it makes, `ports` its inputs and outputs, `span`
  --- where its output goes for an input (the start and the length in
  --- beats), `run` makes the output of tier kernel from a `ProducerRun`,
  --- `job` makes the bake job of tier bake, `controls` gives the values
  --- that it reads on each note (the roll shows them), `meta` the key of
  --- the `meta` of a note that keeps them (the name of the producer when
  --- not given), and `head` names the lane head that shows it.
  record ProducerKind is Kind
    tier: ProducerTier
    converts: boolean
    version: integer
    ports: {ProducerPort}
    span: function(input: types.TakeContent): number, number
    run: function(run: ProducerRun): types.TakeContent
    job: function(run: ProducerRun): types.Meta
    controls: {ProducerControl}
    meta: string
    head: string
  end

  -- Singers of a kind of part ---------------------------------------------------

  --- The state of a phrase that a singer sings: it waits for its turn,
  --- renders now, has a draft, is sung, or failed.
  enum SungState
    "waiting"
    "rendering"
    "draft"
    "sung"
    "failed"
  end

  --- A phrase of a clip as its singer has it: from and to beats of the
  --- clip, its state, and a message (the error of a failed phrase).
  record SungPhrase
    from: number
    to: number
    state: SungState
    message: string
  end

  --- The singer that a kind of part gives the clips of its parts
  --- (`PartKind.singer`). The piano roll reads it when no producer node
  --- sings the clip.
  --- - `meta`, `controls`: as in `ProducerKind`. `switch` is the key of
  ---   the `record` control whose switch `~` switches.
  --- - `voices`: 1 for a voice that sings one note at a time. Step input
  ---   then takes the highest key of a chord, and `c` `C` of insert mode
  ---   refuse a chord. Nil for no limit.
  --- - `name(part)`: the voice, for the header and `K`.
  --- - `phrases(clip)`: the phrases of the clip and their states, for the
  ---   ruler row `sung`. Call `paw.editor.controls.changed(part)` when a
  ---   state changes.
  --- - `sing_again(clip)`: sing the clip again (`gR`). Gives false and
  ---   why when it cannot.
  --- - `audition(clip, note)`: sing one note (`gh`).
  --- - `choose(part)`: choose the voice (`\S`).
  --- - `pitch_line(clip, from, to)`: the pitch that the voice sang from
  ---   and to beats of the clip, as points `{beat, pitch}`, with a pitch
  ---   in semitones that can have a fraction.
  record SingerKind
    meta: string
    controls: {ProducerControl}
    switch: string
    voices: integer
    name: function(part: integer): string
    phrases: function(clip: types.Clip): {SungPhrase}
    sing_again: function(clip: integer): boolean, string
    audition: function(clip: integer, note: types.Note)
    choose: function(part: integer)
    pitch_line: function(clip: types.Clip, from: number, to: number): {{number}}
  end

  -- Kinds of part ---------------------------------------------------------------

  --- What `create` gets besides the part: the words after
  --- `:part.add <kind>` (`words`), and the options of `paw.part_kinds.add`.
  record PartKindArgs is {string}
    name: string
    index: integer
    words: {string}
  end

  --- A part as `paw.part(id)` gives it (`paw.Part`).
  type PartHandle = objects.Part

  --- A kind of part (`paw.kinds.define("part", ...)`). `title` and `letter`
  --- say how it is offered and shown. `create` makes an ordinary part
  --- this kind. `editor` opens a clip, `describe` gives a few words for
  --- `K`, and `is` claims a part that does not say its kind. `head` names
  --- the head of its rows in the arrange view (`paw.heads`).
  --- `clip_kind` names the kind of clip that `m` in insert mode and
  --- `:clip.add` make on a part of the kind, so its clips and lanes are
  --- of that kind. With `strip` false, the part has no strip: it is a
  --- folder that does not sum, which holds parts and no clips. `singer`
  --- sings the clips of its parts in the piano roll (`SingerKind`).
  record PartKind is Kind
    --- A few words on the kind, beside its title in `:part.new`.
    desc: string
    letter: string
    head: string
    clip_kind: string
    strip: boolean
    singer: SingerKind
    create: function(part: PartHandle, args: PartKindArgs)
    editor: function(clip: objects.Clip): boolean
    describe: function(part: integer): string
    is: function(part: integer): boolean
  end

  -- Kinds of clip ----------------------------------------------------------------

  --- A clip as `paw.clip(id)` gives it (`paw.Clip`).
  type ClipHandle = objects.Clip

  --- Plain data, as the project saves a kind's data: text, a number,
  --- a boolean, or a list or a map of them. A kind's `serialize` gives
  --- it, and its `deserialize` takes it. Text alone is data in the
  --- kind's own text format (an `.lrc` file).
  type KindJson = string | number | boolean | {KindJson: KindJson}

  --- What a kind's `create` gets: the words after the kind's name in a
  --- command, and the options of `paw.clip_kinds.add`.
  record ClipKindArgs is {string}
    name: string
    start: number
    length: number
    part: integer
  end

  --- The clip that a kind's `compile` makes the output of: where it is
  --- and where it starts in its data (`offset`, in its `timeline`).
  record ClipInfo
    id: integer
    part: integer
    start: number
    length: number
    offset: number
    timeline: types.Timeline
  end

  --- What a kind's `compile` gives: what the clip sounds as (a MIDI or
  --- audio content: `{ kind = "midi", notes = ... }`), what it makes
  --- happen (`signals`, in its timeline from the start of its data), the
  --- files it uses, and its natural length in beats (optional).
  record Compiled
    sound: types.ClipContentData
    signals: {types.Signal}
    media: {types.MediaRef}
    length: number
  end

  --- A mark inside a clip in the arrange view: `at` in beats from the
  --- clip's start, its text, and the role that draws it (`label` if not
  --- given). The marks go on the first row under the clip's name.
  record ClipMark
    at: number
    text: string
    role: string
  end

  --- Where a kind's `look` draws. `clip` is the clip as the view has it
  --- (`paw.api.clip_get`), `width` its width in cells, and `from` and
  --- `to` the beats of the clip that the cells show, from its start.
  --- `axis` is the view's time axis, and the clip begins `phase` of a
  --- cell into its first cell. `color` is the part's color, and `faint`
  --- is true for a clip that is muted or does not play. `label` is the
  --- name that the view writes on the clip, with its marks (muted,
  --- linked, modifiers). `take` is the take to draw, on a take lane, and
  --- nil for the take that plays. `content`, when the view has it, is a
  --- text that changes exactly when the sound of that take changes. With
  --- `overview`, the view asks for the clip in one line of text
  --- (`ClipLook.line`), for a folded group.
  record ClipLookContext
    clip: types.Clip
    width: integer
    from: number
    to: number
    axis: axis.Axis
    phase: number
    color: string
    faint: boolean
    label: string
    take: integer
    content: string
    overview: boolean
  end

  --- How a clip of a kind looks in the arrange view. Each field is
  --- optional. `label` takes the place of the name on the clip, `marks`
  --- go inside it, `strip` draws pixels in its body (as `buf:strip`
  --- does), and `color` takes the place of the part's color.
  --- `body(box, ctx)` draws the rows of the clip under its name, in the
  --- cells of `box`: row 0 is the name's row, so the body starts at row
  --- 1. `moves` gives the height (0 to 1, or false) of a controller in
  --- each column. A clip with `frame` is drawn in a frame, as a block of
  --- a subproject. `line` is the clip in one line of text, when the
  --- context asks for an `overview`.
  record ClipLook
    label: string
    marks: {ClipMark}
    strip: StripOptions
    color: string
    body: function(box: Buf, ctx: ClipLookContext)
    moves: {number | boolean}
    frame: boolean
    line: string
  end

  --- A signal of a clip at play, as the kind's `on_signal` gets it: its
  --- index in the clip's signals, where it is in the clip's timeline,
  --- when it is heard (nanoseconds), its payload (JSON text) and latch.
  record SignalInfo
    index: integer
    at: number
    at_ns: number
    body: string
    latch: string
  end

  --- What a jump on a part takes back: the clip's own state, or the
  --- whole part's.
  enum ChaseBack
    "clip"
    "part"
  end

  --- A kind of modifier of an extension (`paw.kinds.define("modifier",
  --- ...)`). `run` gives the notes after an entry of the kind from the
  --- notes before it, as columns, and the values of the entry; it may
  --- change, add or remove notes. `main` names the value of `schema` that
  --- `+ -` change. `version` goes up when `run` gives other notes for the
  --- same input. `short` gives the words of an entry in a clip's label,
  --- and `describe` its words in `K` and `:clip.stack`.
  record ModifierKind is Kind
    version: integer
    main: string
    run: function(notes: ModifierNotes, params: ModifierValues, version: integer): ModifierNotes
    short: function(params: ModifierValues): string
    describe: function(params: ModifierValues): string
  end

  --- The notes that the `run` of a modifier kind takes and gives, as
  --- columns.
  type ModifierNotes = types.ModifierColumns

  --- The values of an entry of a modifier kind, by name.
  type ModifierValues = types.Meta

  --- A kind of clip (`paw.kinds.define("clip", ...)`). `D` is the record of its
  --- data. The core keeps the data and never looks inside it: saving it
  --- is the kind's own job. `serialize` (required but for a built-in kind) turns `D` into plain
  --- data (`KindJson`): text, numbers, booleans, lists and maps. It is
  --- an error to give anything else (a function, a cycle, a number that
  --- is not finite). `deserialize` (required) turns the plain data and
  --- the version it was saved with back into `D`: migration from an
  --- older version happens there. Bytes (pictures, sound, video) never
  --- go in the data: they go in media files (`Compiled.media`).
  ---
  --- `title` and `letter` say how the kind is offered and shown;
  --- `version` is the version of `D` (1 if not given), and `ext` the
  --- file extension of data that `serialize` gives as one text (`lrc`).
  --- `create` makes the data of a new clip, `check` tells what is wrong
  --- with data (nil when it is good), and `compile` gives what the clip
  --- sounds as and makes happen. These must be fast and change nothing:
  --- each runs under `paw.opt.clip_kind_limit` milliseconds.
  ---
  --- The edits `split`, `trim` and `slip` are optional: without them, a
  --- clip keeps its data and moves its offset in it. Their positions are
  --- in the kind's `timeline`, from the start of the data. `describe`
  --- gives a few words for `K`, `look` how the clip is drawn, and
  --- `editor` opens it. `on_signal`, `chase`, `chase_back` and `on_stop`
  --- run at play. `insert` is a key of the arrange view's insert mode
  --- that inserts a clip of the kind (`paw.insert`), and `editor` is what
  --- `<CR>` does after it.
  ---
  --- The core defines the built-in kinds `midi`, `audio`, `nest` and
  --- `curve` the same way, with `look` and no `serialize` or
  --- `deserialize`: the kernel keeps their content. `keep_look` says
  --- that a clip's look depends only on the clip (`paw.api.clip_get`)
  --- and draws only text, so the arrange view can keep a row of such
  --- clips and draw it again only when a clip changes. `wave` says that
  --- the body of its clips shows sound as a waveform, for a frontend that
  --- draws the body itself. `can` lists what its clips can do, by the
  --- words of `paw.clip_kinds.capabilities` (`fade`, `stretch`, `notes`,
  --- ...): a command that needs a clip that can (`needs = { clip = "fade" }`)
  --- takes the clips of the kinds that list the word.
  record ClipKind<D> is Kind
    letter: string
    can: {string}
    --- The stream kind that the clip plays into its lane (`midi` if not
    --- given): what `compile` gives.
    gives: string
    insert: string
    version: integer
    timeline: types.Timeline
    ext: string
    part_kind: string

    serialize: function(data: D): KindJson
    deserialize: function(stored: KindJson, version: integer): D, string

    create: function(args: ClipKindArgs): D, string
    check: function(data: D): string

    compile: function(data: D, clip: ClipInfo): Compiled, string

    on_signal: function(clip: ClipHandle, signal: SignalInfo)
    chase: function(clip: ClipHandle, beat: number)
    chase_back: ChaseBack
    on_stop: function(clip: ClipHandle)

    split: function(data: D, at: number): D, D
    trim: function(data: D, from: number, to: number): D
    slip: function(data: D, offset: number): D, number

    describe: function(clip: ClipHandle): string
    look: function(clip: ClipHandle, ctx: ClipLookContext): ClipLook
    keep_look: boolean
    wave: boolean
    editor: function(clip: ClipHandle): boolean

    formats: {string}
  end

  -- Kinds of template ------------------------------------------------------------

  --- Where a template is captured from or made: the part at the cursor,
  --- the view that has the focus, the place in the list of parts below
  --- which a new part goes, and the automation lane at the cursor. In the
  --- devices view, `node` is the split at the cursor (a save of a rack
  --- keeps what it holds), and `place` is where a rack goes. `keys` gives
  --- the part that each key of a rack template listens to, by the name of
  --- the key: an empty text leaves the key empty, and a key that it does
  --- not name is guessed from the names of the parts. Each may be nil.
  record TemplateAt
    part: integer
    view: string
    index: integer
    lane: integer
    node: integer
    place: types.ChainPlace
    keys: {string: string}
  end

  --- How a template is captured. `content` keeps what the thing holds
  --- (the clips of a part) besides its shape.
  record TemplateCapture
    content: boolean
  end

  --- What a kind's `make` did: the part that it made or changed, and the
  --- words of the message.
  record TemplateMade
    part: integer
    message: string
  end

  --- A template that a kind's `generate` gives for a place: its name and
  --- its data. It is listed with the extension that gave it, and
  --- `:template.keep` saves it as a template of your own.
  record TemplateGenerated<D>
    name: string
    data: D
  end

  --- A kind of template (`paw.templates.define(name, spec)`, or
  --- `paw.kinds.define("template", ...)`). `D` is the record of its data.
  ---
  --- `capture` gives the data of the thing at a place, and `make` makes
  --- the data again at a place, in one undo step. A kind without `make`
  --- is used by its own command (an export preset by `:export`).
  ---
  --- A file of the kind is `templates/<kind>/<name>.<ending>` in a layer
  --- of the store (`ending` is `json` if not given). The store keeps the
  --- bytes and never reads them. Without `encode` and `decode`, paw
  --- writes the data as JSON with its version (`version`, `kind`,
  --- `name`, `data`). With them, the file is in the kind's own form:
  --- `encode` gives its text (`name` is the name of the template), and
  --- `decode` gives the data and the version that the text holds. `version` is the version of `D` (1 if
  --- not given), and `migrate` moves data of an older version to it.
  ---
  --- A linked instance of a template: a thing in the project that follows
  --- the definition `name` of its kind. `part` holds it, `id` is the
  --- kind's own handle of it (the split of a linked rack), and
  --- `overrides` names the values that it keeps when the definition
  --- changes, in words for a message.
  record TemplateInstance
    kind: string
    name: string
    part: integer
    id: integer
    overrides: {string}
  end

  --- How a kind keeps linked instances of a definition in the project
  --- (`TemplateKind.link`). The definition of a name is a template of the
  --- project layer, and the kind keeps what follows it.
  ---
  --- `make` makes a linked instance of the definition `name`, whose data
  --- is `data`, at a place (one undo step). `at` gives the linked
  --- instances at a place. `push` makes the definition what the instance
  --- is now, and gives the data of the definition. `pull` gives the
  --- definition `name` the data `data`: each instance follows it and
  --- keeps its overrides. It gives the count of instances. `unlink` makes
  --- an instance a plain copy that follows nothing. `held` gives the data
  --- of the definition `name` that the song holds itself, or nil: a link of
  --- that name uses it, and the project's template of it is written again
  --- when it is gone. `at` gives each instance that the song holds, also
  --- one whose template the project no longer has, so that it can always
  --- be unlinked. `define` makes the thing at a place (`at.node`) the
  --- first instance of a new definition `name`, as `paw.templates.share`
  --- asks; a kind without it shares nothing.
  record TemplateLink<D>
    make: function(data: D, at: TemplateAt, name: string): TemplateMade
    held: function(name: string): D
    at: function(at: TemplateAt): {TemplateInstance}
    push: function(instance: TemplateInstance): D
    pull: function(name: string, data: D): integer
    unlink: function(instance: TemplateInstance)
    define: function(at: TemplateAt, name: string)
  end

  --- `generate` gives templates for a place, made when they are listed.
  --- `views` names the views where the kind is made from the list of
  --- templates; without it, every view. `link` makes linked instances; a
  --- kind without it is inserted as a copy only.
  record TemplateKind<D> is Kind
    version: integer
    ending: string
    views: {string}
    capture: function(at: TemplateAt, opts: TemplateCapture): D
    make: function(data: D, at: TemplateAt): TemplateMade
    encode: function(data: D, version: integer, name: string): string
    decode: function(text: string): D, integer
    migrate: function(data: D, from: integer): D
    generate: function(at: TemplateAt): {TemplateGenerated<D>}
    link: TemplateLink<D>
  end

  -- Kinds of subproject ----------------------------------------------------------

  --- What a kind of subproject's `create` gets: the new subproject
  --- (`nest`), its return row and the block on it (`row`, `clip`), its
  --- name, and its time (`from` and `to`, in beats of the window that
  --- makes it).
  record NestRegion
    nest: integer
    row: integer
    clip: integer
    name: string
    from: number
    to: number
  end

  --- A kind of subproject (`paw.nest.define_kind`), such as a drum
  --- pattern that opens in a step grid. `D` is the record of its data,
  --- which paw keeps in the subproject's `meta` under the kind's name.
  --- `title` and `letter` say how the kind is offered and shown.
  --- `create` adds the parts and clips of a new subproject and gives
  --- its data, or nil and why it cannot. `enter` runs when a window goes
  --- inside one, to open the kind's view, and `describe` gives a few
  --- words for `K`. Each is optional. The parts and clips are the
  --- truth: without the kind, the subproject plays and the arrange view
  --- edits it.
  record NestKind<D>
    name: string
    title: string
    letter: string
    create: function(region: NestRegion): D, string
    enter: function(nest: integer)
    describe: function(nest: integer): string
  end

  -- Roles ------------------------------------------------------------------------

  --- What a role's `cells` gets besides the buffer and the props.
  record RoleContext
    role: string
  end

  --- A role (`paw.roles.define`): `cells(buf, props, ctx)` draws it in
  --- cells, as the terminal comes first. `props` names its props and
  --- their contents, for documentation. `bound` is the props that a
  --- frontend takes from the live value of a bound mark. `P` is the
  --- record of its props. `stamp(buf, props)` gives a text of what `cells`
  --- shows for these props in `buf`: a bound mark is drawn again between
  --- whole frames only when it changes (a meter that falls by less than a
  --- cell keeps its cells). Without it, any change of the bound value
  --- draws the mark again.
  record Role<P is MarkProps>
    cells: function(buf: Buf, props: P, ctx?: RoleContext)
    stamp: function(buf: Buf, props: P): string
    props: {string: string}
    bound: {string}
    ext: string
  end

  -- Commands ---------------------------------------------------------------------

  --- An argument as the command line reads it: text, a number, true or false.
  type CommandArg = string | number | boolean

  --- A command's arguments: positional ones in order, named ones by name
  --- (`part.add Bass volume=-6` is `{ "Bass", volume = -6 }`).
  record CommandArgs is {CommandArg}
    metamethod __index: function(CommandArgs, string): CommandArg
    metamethod __newindex: function(CommandArgs, string, CommandArg)
  end

  --- What an Ex pattern matches (`paw.ex.items`): a note, a clip or a part.
  enum ExLevel
    "note"
    "clip"
    "part"
  end

  --- A note, a clip or a part that a range holds (`kind`): the part's id,
  --- the clip as `paw.api` gives it, the note and its place in the clip,
  --- and `at`, its beat in the song.
  record ExItem
    kind: ExLevel
    part: integer
    clip: types.Clip
    note: types.Note
    place: integer
    at: number
    order: integer
  end

  --- A range before a command (`paw.ex`): of time (`from` and `to` in
  --- beats of the song, `to` not included, and `bars`, the first and last
  --- bar they touch), of parts (`parts`), or the visual selection
  --- (`selection`, the set, with `region` the span of it and `view`;
  --- `pitches` { low, high } when it was of some pitches, `clip_ids` when
  --- it was a selection of clips). `items` are the matches that `:g` hands a command, `clips` the
  --- clips that a view's own address named, `single` one plain number (a
  --- count to commands without a range), `text` the range as typed.
  record CommandRange
    from: number
    to: number
    bars: {integer}
    parts: {integer}
    part_range: boolean
    whole: boolean
    selection: Selection
    region: Region
    view: string
    pitches: {integer}
    clip_ids: {integer: boolean}
    items: {ExItem}
    clips: {integer}
    single: boolean
    text: string
  end

  --- What a command's function gets. The one who runs it may add fields of
  --- its own, which a command in Teal reads with a record of its own.
  interface CommandContext
    args: CommandArgs
    name: string
    count: integer
    range: CommandRange
    line: string
    --- The part and the clip that `opts.needs` asked for.
    part: PartHandle
    clip: ClipHandle
    --- The clip that a caller gives to a command that needs a clip, in
    --- place of the clip at the cursor.
    clip_id: integer
  end

  --- What a command gives back to the one who runs it: its own data.
  record CommandResult
  end

  --- Where the word being completed is: `word`, its `index` among the
  --- arguments (from 1), the `words` before it and the whole `line`.
  --- `range` is the range typed in front of the command (`'<,'>`), or nil.
  record CompleteInfo
    word: string
    index: integer
    words: {string}
    line: string
    range: string
  end

  --- What a function of `complete` may give for each candidate: a table with
  --- `text` (or the text first) and `desc`.
  record CompleteCandidate is {string}
    text: string
    desc: string
  end

  type CompleteFn = function(string, CompleteInfo): {string | CompleteCandidate}

  --- How a command completes its arguments: a completer's name, a name for
  --- each argument, or a function.
  type Complete = string | {string} | CompleteFn

  --- A parameter that a command lets the user change after it ran
  --- (`paw.command`'s `adjust`): its `name`, the limits `min` and `max` and
  --- the `step` of a number, the `default` that it has when none was given,
  --- and the `values` that the command line suggests.
  record AdjustParam
    name: string
    min: number
    max: number
    step: number
    default: CommandArg
    values: {string}
  end

  --- What the panel of `<leader>.` shows (`paw.commands.panel()`): its
  --- `title`, the `params` of the last command that can be adjusted, and
  --- their `values` now.
  record AdjustPanel
    title: string
    params: {AdjustParam}
    values: {string: CommandArg}
  end

  --- The built-in completers of a path (`CommandOptions.paths`).
  enum PathCompleter
    "files"
    "audio_files"
    "importable"
    "exportable"
    "projects"
    "dirs"
    "openable"
  end

  --- What `paw.command` takes besides the name and the function.
  record CommandOptions
    desc: string
    raw: boolean
    complete: Complete
    paths: PathCompleter
    label: string
    range: boolean
    --- With `range`: the command runs one time on all the clips that an
    --- address of the view names (`ctx.range.clips`), not on each clip in
    --- turn.
    whole: boolean
    ext: string
    adjust: {AdjustParam}
    --- What the command reads after its name, as `:help` shows it:
    --- `"[length] [by=N]"`. A word with `=` is a named argument, another
    --- word is a positional one, and `...` stands for any number more. A
    --- command line with a word that `args` does not name gives a warning,
    --- and the command does not run.
    args: string
    --- The key, or the keys, that run the command. paw maps each one with
    --- the `hint` or the `desc` of the command, as `paw.keymap.set` does.
    key: string | {string}
    --- The modes of `key`: "n" when not given, or a list such as
    --- `{ "n", "x" }`.
    mode: string | {string}
    --- The views where `key` runs the command, or a list of them: every
    --- view when not given.
    view: string | {string}
    --- The text of `key` in the hints and the key list, when it is shorter
    --- than `desc`.
    hint: string
    --- What the command needs before it runs. paw gives it in the context,
    --- or says what is missing and does not run the command.
    needs: CommandNeeds
    --- With no argument, the command opens what takes the keys after it: a
    --- prompt, a menu, a picker or a float. After an operator, its key drops the operator
    --- and opens it, so that those keys go there and not to the song.
    opens: boolean
  end

  --- What a command needs (`opts.needs`). `part = true` needs the part at
  --- the cursor (`ctx.part`). `clip = true` needs the clip at the cursor,
  --- or the clip of `ctx.clip_id` (`ctx.clip`), and `clip = "fade"` a
  --- clip of a kind that can do `fade` (`paw.clip_kinds.can`).
  record CommandNeeds
    part: boolean
    clip: boolean | string
  end

  --- `paw.command`: `paw.command(name, fn, opts)` defines a command, and
  --- `paw.command.alias(alias, target)` gives it another name.
  record Command
    alias: function(alias: string, target: string)
    metamethod __call: function<C is CommandContext>(
      self: Command, name: string, run: function(C), opts?: CommandOptions
    )
  end

  -- Ex: fields and views -----------------------------------------------------------

  --- What a field of an Ex pattern reads and sets: a number or text.
  type ExValue = number | string

  --- What `:s` changes in a note, a clip or a part: the fields that
  --- `paw.api` keeps for it.
  record ExChange
    start: number
    length: number
    pitch: integer
    velocity: integer
    lyric: string
    meta: types.Meta
    attr: types.NoteAttr | boolean
    name: string
    muted: boolean
  end

  --- How a field's value is read: a number, beats (`1/8` too), a pitch
  --- (`c4`, `c`, `60`) or text.
  enum ExFieldType
    "number"
    "beats"
    "pitch"
    "text"
  end

  --- A field that `:s` and `:g` patterns can name (`paw.ex.field`): its
  --- `level`, its `type`, `get(item)` and `set(item, value, change)`,
  --- which writes what changes into `change`. `min` and `max` bound a
  --- number.
  record ExField
    name: string
    level: ExLevel
    type: ExFieldType
    desc: string
    min: number
    max: number
    get: function(item: ExItem): ExValue
    set: function(item: ExItem, value: ExValue, change: ExChange)
  end

  --- How a view reads ranges (`paw.ex.view`): its columns as beats of the
  --- song (`song`, `col`), the clips it edits, its part, and how to go
  --- to a beat. A view of several clips may also say `clips_at(s, i)`,
  --- the clips that an address of its own at `i` names and where it ends
  --- (an id below 0 is a place of the view with no clip yet, which only the
  --- commands of the view know);
  --- `selection(region, r)`, what a selection of its grid is as a range;
  --- `each_clip(r, run)`, how a command of its own runs on its clips.
  --- How `each_clip` runs a command on a range.
  type ExRun = function(r: CommandRange): CommandResult

  record ExView
    song: function(col: number): number
    col: function(beat: number): number
    clips: function(): {integer}
    part: function(): integer
    go: function(beat: number)
    clips_at: function(s: string, i: integer): {integer}, integer
    selection: function(region: Region, r: CommandRange)
    each_clip: function(r: CommandRange, run: ExRun): CommandResult
  end

  -- Extensions -------------------------------------------------------------------

  --- A command that loads an extension that waits: its name first
  --- (`{ "undotree", desc = "Open the undo tree" }`). A name that ends in
  --- `*` is a prefix (`"notation.*"`), which loads on any command that
  --- starts with it and does not show in the lists.
  record CmdTrigger is {string}
    desc: string
  end

  --- A key that loads an extension that waits: its keys first
  --- (`{ "<leader>pu", desc = "Undo tree", mode = "n", view = "arrange" }`).
  --- Without `mode`, normal mode; without `view`, every view.
  record KeyTrigger is {string}
    desc: string
    mode: string | {string}
    view: string
  end

  --- A key of a registry that loads an extension that waits, when a part
  --- of paw asks the registry for it: `{ registry = "clip_kinds", key =
  --- "video" }`. `registry` is the kind of the registry (`paw.registry.all()`).
  record KindTrigger
    registry: string
    key: string
  end

  --- A format of files that loads an extension that waits, when paw
  --- opens, imports or writes a file with one of its endings: the name of
  --- the format first (`{ "musicxml", desc = "MusicXML scores", extensions =
  --- { "musicxml", "mxl" }, import = true, export = true }`). `import`,
  --- `export` and `project` say what the format does, as in
  --- `paw.formats.register`. Without `import` and `export`, and for a name
  --- alone, it does both.
  record FormatTrigger is {string}
    desc: string
    extensions: {string}
    import: boolean
    export: boolean
    project: boolean
  end

  --- A key of `meta` that an extension keeps, known before the extension
  --- loads: its name first, and the rest as `paw.meta.define` takes it
  --- (`{ "notation", title = "...", written = { at = "at", ... } }`).
  record MetaEntry is {string}
    title: string
    version: integer
    written: types.WrittenFields
    times: {string: types.ListTimes}
  end

  --- When an extension loads (`paw.ext.use`, and the fields of a
  --- manifest): on its first command, key, event, kind, view or file of a
  --- format. A kind as a name alone is a kind of part or of clip. An extension with a
  --- trigger waits for it, unless `lazy` is false. Each field is one value
  --- or a list.
  interface Triggers
    cmd: string | {string | CmdTrigger}
    keys: string | {string | KeyTrigger}
    event: string | {string}
    kind: string | {string | KindTrigger}
    view: string | {string}
    format: string | {string | FormatTrigger}
    lazy: boolean
  end

  --- An extension's `manifest.lua`: its name, its version, what it is,
  --- the versions of the API and of other extensions it needs, the
  --- extensions it can use when they are there, the names others may
  --- require it by, what it needs of the build
  --- (`paw.api.build().features`), the keys of `meta` that it keeps, and
  --- when it loads (`Triggers`).
  record Manifest is Triggers
    name: string
    version: string
    description: string
    requires: {string: string}
    optional: {string: string}
    provides: {string}
    needs: {string}
    meta: {MetaEntry}
  end

  --- An extension that paw loaded, or tried to (`paw.ext.loaded`): its
  --- name, where it is, its manifest, and whether it loaded, or why not.
  record ExtEntry
    name: string
    path: string
    manifest: Manifest
    version: string
    ok: boolean
    error: string
    --- True when it did not load because the build lacks what it needs.
    needs_unmet: boolean
    --- How it came to load, in words for `:extensions`: "at start", the
    --- command or key that loaded it, "required by sections".
    loaded_by: string
    --- True for one that the program was built with (`paw.ext.load_packaged`).
    packaged: boolean
    --- The entries that it put over the entries of other extensions.
    overrides: {ExtOverride}
    --- The paths of its modules on the `require` path, for one that is a directory.
    lua_path: string
    --- Its folder of devices written in Lua, if it has one.
    devices: string
  end

  --- An entry that an extension put over the entry of another extension
  --- (`ExtEntry.overrides`): the title of the registry, the key, and the
  --- extension whose entry it covers (nil for the core's or the user's).
  record ExtOverride
    kind: string
    what: string
    of: string
  end

  --- Where an editor shows its subject: a view of paw, the layout of an
  --- independent tool in a view of paw, or an outside program in its own
  --- window.
  enum EditorPlacement
    "view"
    "tool"
    "program"
  end

  --- What an editor edits: one clip, or lanes of parts over a span of time.
  enum EditorSubjectKind
    "clip"
    "lanes"
  end

  --- The program of a tool or outside editor: its name, its command
  --- (`{file}`, `{socket}` and `{dir}` are filled in), how to find its
  --- version, the line that `K` gives when it is missing, and whether it
  --- uses the network.
  record ProgramSpec
    name: string
    argv: {string}
    version: {string} | function(): string
    install: string
    network: boolean
  end

  --- The cursor of an editor: a tick of the song and a pitch.
  record EditorCursor
    tick: integer
    pitch: integer
  end

  --- What the focused editor edits (`paw.editor.current`): the editor,
  --- the part that owns the clip (`owner`), the lane (nil until parts have
  --- lanes), the clip, the take that it plays, the cursor and the
  --- selection.
  record EditorSubject
    editor: string
    owner: integer
    lane: integer
    clip: integer
    take: integer
    cursor: EditorCursor
    selection: Selection
  end

  --- What `paw.editor.define(name, spec)` takes.
  interface EditorSpec
    kinds: {string}
    subject: EditorSubjectKind
    placement: EditorPlacement
    title: string
    default: boolean
    view: string
    open: function(subject: EditorSubject, win: Window)
    program: ProgramSpec
    exchange: string
    live: integer
    returns: string
  end

  --- An editor of the registry: its spec and its name.
  record Editor is EditorSpec
    name: string
  end

  --- An editable clip of a note editor: its id, a handle whose pitches
  --- are those that the clip plays, where it starts in the editor's beats
  --- (`offset`) and in the song's, its length, part and name, and why the
  --- editor shows it and does not edit it (`locked`, nil for a clip that
  --- it edits).
  interface NotePortion
    id: integer
    clip: objects.Clip
    offset: number
    start: number
    length: number
    part: integer
    name: string
    locked: string
  end

  --- What a layer of a note editor gets (`paw.editor.layer`). `roll` and
  --- `ruler` are cell buffers, `plane` the notes as a plane of beats along
  --- and pitches up (see `buf:plane`), `clip` the active clip and `data`
  --- its fields, `portions` every clip edited, `x(beat)` a column,
  --- `row(pitch)` its first row (nil when off screen or folded),
  --- `rank(pitch)` its place on the plane's axis of pitch, `from` and `to`
  --- the beats that show, `top` and `low` the highest and lowest pitch
  --- that show, `rows` the rows shown, `per` the lines of a row, and the
  --- note under the cursor (`under_place` in `under_portion`). Beats count
  --- from the start of the active clip.
  interface NoteLayer
    roll: Buf
    ruler: Buf
    plane: Plane
    clip: objects.Clip
    data: types.Clip
    portions: {NotePortion}
    scroll: number
    from: number
    to: number
    top: integer
    low: integer
    rows: integer
    per: integer
    zoom: number
    axis: axis.Axis
    width: integer
    focused: boolean
    under_place: integer
    under_portion: NotePortion
    x: function(beat: number): integer
    row: function(pitch: integer): integer
    rank: function(pitch: integer): number
  end

  --- A switch that a module adds to the row of tools of a note editor
  --- (`tool`): its label, whether it is on, what the pointer over it says,
  --- and the name of the `paw.frontend.act` function that a click calls
  --- with the clip.
  record NoteTool
    label: string
    on: boolean
    act: string
    tip: string
  end

  --- A chip of a layer that does something: a click calls
  --- `paw.frontend.act[act](clip, arg)`, and `tip` is what the pointer
  --- over it says.
  record ActHit is HitAction
    act: string
    arg: integer
    tip: string
  end

  --- The view of a note editor (an editor of placement `view` for MIDI
  --- clips): its clip and cursor in the window that drew or acted last.
  --- The modules that serve every note editor (ranges, the language
  --- servers, snippets, diagnostics, the quickfix list, locators,
  --- completion) read and move it through this interface. `beat()` and
  --- the beat of `set` count from the start of the clip. `portions()`
  --- gives the clips edited together, the active one first: without it,
  --- the editor edits its clip alone. `key_scope(name, order, active)`
  --- gives the keys of the scope `name` while `active()` is true, and
  --- `tool(name, fn)` adds a switch to its row of tools.
  --- `take_cursor(tick, pitch)` puts the cursor where another window of the
  --- clip has it (`paw.opt.editor_follow`): without it, paw sets `tick`
  --- and `pitch`. The three are optional.
  interface NoteEditor is View
    clip_id: integer
    pitch: integer
    tick: integer
    clip: function(self: NoteEditor): objects.Clip
    beat: function(self: NoteEditor): number
    set: function(self: NoteEditor, pitch: integer, beat: number)
    edit: function(self: NoteEditor, clip: objects.Clip)
    portions: function(self: NoteEditor): {NotePortion}
    key_scope: function(self: NoteEditor, name: string, order: number, active: function(): boolean)
    tool: function(self: NoteEditor, name: string, fn: function(): NoteTool)
    take_cursor: function(self: NoteEditor, tick: integer, pitch: integer)
  end
end

return contracts
