-- The default colours. Override any group with `paw.ui.hl(name, def)`, or
-- change `palette` and call `paw.ui.theme(require("paw.theme").build())`.
--
-- What is content stays neutral: names, numbers, the grid. Colour is spent
-- on what matters now: amber for focus, the playhead and keys to press; the
-- mode's colour in the mode pill and the cursor; red for recording and
-- errors; a part's own colour for what belongs to that part.
--
-- Parts take their colour from `hues` in turn (or from `part.color`), and
-- everything that belongs to a part is drawn in shades of it: its clips,
-- its notes in the piano roll, its strip in the mixer. Those shades are made
-- on demand by `paw.draw.hue`. The window uses the same twelve hues.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local options = require("paw.options")
local type types = require("paw.types")

--- The colors of the theme by name, each `#rrggbb`.
local record Palette
  bg: string
  bg_dark: string
  bg_alt: string
  bg_hl: string
  sel: string
  raise: string
  cursor_line: string
  line: string
  line_beat: string
  line_hi: string
  faint: string
  dim: string
  fg: string
  bright: string
  accent: string
  normal: string
  insert: string
  visual: string
  mute: string
  solo: string
  red: string
  monitor: string
  automation: string
  loop_ruler: string
  loop_off: string
  loop_lane: string
  punch_ruler: string
  meter_low: string
  meter_mid: string
  meter_high: string
  playhead_clip: string
  cyan: string
  blue: string
  green: string
  yellow: string
  orange: string
  magenta: string
  lane_sel: string
  clip_cursor: string
  clip_ink: string
  cursor_tail: string
  visual_bg: string
  visual_primary: string
  piano_white: string
  piano_black: string
  piano_label: string
  roll_outside: string
  roll_outside_black: string
end

--- Highlight groups by name: what `paw.ui.theme` takes.
local type Groups = {string: types.CellStyle}

local own: Palette = {
  bg = "#101216", -- the screen
  bg_dark = "#0c0d10", -- outside a clip, black keys' rows, automation
  bg_alt = "#16191f", -- chrome: headers, the ruler, title bars, status and key lines
  bg_hl = "#20242d", -- wells: chips that are off, meter rails
  sel = "#262c38", -- the selected header, strip or row
  raise = "#2c3240", -- what stands out from a panel
  cursor_line = "#35425c", -- the row the cursor is on, within the selected strip
  line = "#1b1f26", -- grid steps
  line_beat = "#252a33", -- beat lines
  line_hi = "#363d4b", -- bar lines and rules between panes
  faint = "#565d6d",
  dim = "#8a91a3",
  fg = "#c9ced8",
  bright = "#eef1f6",
  accent = "#f5a95c", -- focus, the playhead, keys to press
  normal = "#6aa9e9", -- the modes
  insert = "#8fc96a",
  visual = "#ac93e6",
  mute = "#e8a33d",
  solo = "#e3cf4f",
  red = "#ef5b5b", -- arm, record, errors
  monitor = "#6cc3b8",
  automation = "#e98d55",
  loop_ruler = "#4a3a24",
  loop_off = "#272422",
  loop_lane = "#14161a",
  punch_ruler = "#4c2428",
  meter_low = "#6fbf73",
  meter_mid = "#e3cf4f",
  meter_high = "#ef5b5b",
  playhead_clip = "#3a3022",
  -- Older names, kept for configurations that use them.
  cyan = "#6cc3b8",
  blue = "#6aa9e9",
  green = "#8fc96a",
  yellow = "#e3cf4f",
  orange = "#e98d55",
  magenta = "#ac93e6",
  lane_sel = "#14171c",
  clip_cursor = "#c8d3f5",
  clip_ink = "#283457",
  cursor_tail = "#2a3a50",
  visual_bg = "#3a3352",
  visual_primary = "#5b4a8a",
  piano_white = "#c9ced8",
  piano_black = "#1c1f26",
  piano_label = "#5b6170",
  roll_outside = "#08090b",
  roll_outside_black = "#060709",
}

--- paw's own colors for the 16 colors of a terminal, where it does not
--- say its own.
local own_sixteen: {string} = {
  own.bg_dark,
  own.red,
  own.insert,
  own.accent,
  own.normal,
  own.visual,
  own.monitor,
  own.fg,
  own.faint,
  own.red,
  own.insert,
  own.solo,
  own.normal,
  own.visual,
  own.monitor,
  own.bright,
}

local function channels(colour: string): number, number, number
  return tonumber(colour:sub(2, 3), 16), tonumber(colour:sub(4, 5), 16), tonumber(colour:sub(6, 7), 16)
end

--- The color `amount` of the way from `a` to `b`, both `#rrggbb`.
local function mix(a: string, b: string, amount: number): string
  local ar, ag, ab = channels(a)
  local br, bg, bb = channels(b)
  local function at(x: number, y: number): integer
    return math.floor(x + (y - x) * amount + 0.5)
  end
  return string.format("#%02x%02x%02x", at(ar, br), at(ag, bg), at(ab, bb))
end

--- Whether a color (`#rrggbb`) is dark: light text reads on it.
local function is_dark(colour: string): boolean
  local r, g, b = channels(colour)
  return 0.2126 * r + 0.7152 * g + 0.0722 * b < 128
end

--- The palette made from a terminal's colors: `fg` and `bg`, and its 16
--- colors (`sixteen`, from 1); paw's own colors for what it did not say,
--- and paw's own palette when it said nothing.
local function from_terminal(fg?: string, bg?: string, sixteen?: {string}): Palette
  if not fg and not bg and not sixteen then
    return own
  end
  bg = bg or own.bg
  fg = fg or own.fg
  local ansi = sixteen and #sixteen == 16 and sixteen or own_sixteen
  local dark = is_dark(bg)
  local black, white = "#000000", "#ffffff"
  local function toward(amount: number): string
    return mix(bg, fg, amount)
  end
  local red, green, yellow, blue, magenta, cyan = ansi[2], ansi[3], ansi[4], ansi[5], ansi[6], ansi[7]
  local bright_yellow = ansi[12]
  local orange = mix(red, yellow, 0.5)
  local piano_white = dark and fg or mix(bg, white, 0.7)
  local piano_black = dark and toward(0.08) or mix(fg, black, 0.2)
  return {
    bg = bg,
    bg_dark = mix(bg, black, dark and 0.3 or 0.06),
    bg_alt = toward(0.08),
    bg_hl = toward(0.14),
    sel = toward(0.18),
    raise = toward(0.22),
    cursor_line = mix(bg, blue, 0.3),
    line = toward(0.07),
    line_beat = toward(0.12),
    line_hi = toward(0.22),
    faint = toward(0.4),
    dim = toward(0.62),
    fg = fg,
    bright = mix(fg, dark and white or black, 0.4),
    accent = yellow,
    normal = blue,
    insert = green,
    visual = magenta,
    mute = yellow,
    solo = bright_yellow,
    red = red,
    monitor = cyan,
    automation = orange,
    loop_ruler = mix(bg, yellow, 0.3),
    loop_off = toward(0.1),
    loop_lane = toward(0.04),
    punch_ruler = mix(bg, red, 0.3),
    meter_low = green,
    meter_mid = bright_yellow,
    meter_high = red,
    playhead_clip = mix(bg, yellow, 0.2),
    cyan = cyan,
    blue = blue,
    green = green,
    yellow = bright_yellow,
    orange = orange,
    magenta = magenta,
    lane_sel = toward(0.03),
    clip_cursor = mix(fg, blue, 0.25),
    clip_ink = mix(blue, black, 0.7),
    cursor_tail = mix(bg, blue, 0.25),
    visual_bg = mix(bg, magenta, 0.25),
    visual_primary = mix(bg, magenta, 0.5),
    piano_white = piano_white,
    piano_black = piano_black,
    piano_label = mix(piano_white, piano_black, 0.55),
    roll_outside = mix(bg, black, dark and 0.5 or 0.12),
    roll_outside_black = mix(bg, black, dark and 0.6 or 0.16),
  }
end

--- The palette in use: paw's own colors, or the terminal's. `use` fills
--- it again in place, so a module that keeps the table sees the change.
local c: Palette = {}
for key, value in pairs(own as {string: string}) do
  (c as {string: string})[key] = value
end

--- Which of the 16 colors of the terminal shows each accent of the
--- palette, from 0.
local accent_index: {string: integer} = {
  red = 1,
  insert = 2,
  accent = 3,
  normal = 4,
  visual = 5,
  monitor = 6,
  solo = 11,
  mute = 3,
  meter_low = 2,
  meter_mid = 11,
  meter_high = 1,
  green = 2,
  yellow = 11,
  blue = 4,
  magenta = 5,
  cyan = 6,
}

--- What the terminal is shown in place of each color of the palette, for
--- the foreground and for the background; empty with paw's own palette.
local shown_fg: {string: types.Colour} = {}
local shown_bg: {string: types.Colour} = {}

-- One per part, in turn: the same twelve as the window's.
local hues: {string} = {
  "#e0605a",
  "#e58a45",
  "#d9ab3a",
  "#a9c04a",
  "#5fb56a",
  "#45b3a3",
  "#4aa3df",
  "#6d8ff0",
  "#9a7ff0",
  "#c773d6",
  "#e06b9a",
  "#b39c7d",
}
-- Their names, for `:part.color`.
local hue_names: {string} = {
  "coral", "orange", "gold", "lime", "green", "teal", "sky", "blue", "violet", "purple", "pink", "sand"
}

--- The highlight groups made from the palette as it is now.
local function build(): Groups
  local alt = c.bg_alt
  return {
    Normal = {fg = c.fg, bg = c.bg},
    Dim = {fg = c.dim},
    Faint = {fg = c.faint},
    Bright = {fg = c.bright, bold = true},
    Accent = {fg = c.accent},
    Title = {fg = c.accent, bold = true},
    Error = {fg = c.red},
    Warn = {fg = c.mute},
    Info = {fg = c.fg},
    Border = {fg = c.line_hi},
    BorderFocus = {fg = c.accent, cue = {fg = c.accent, bold = true}},
    Rule = {fg = c.line_hi},
    Panel = {fg = c.fg, bg = alt},
    PanelTitle = {fg = c.dim, bg = alt, bold = true},
    PanelTitleFocus = {fg = c.bright, bg = alt, bold = true, cue = {fg = c.accent, bold = true, reverse = true}},
    -- A docked panel's title bar (`paw.ui.titlebar`).
    TitleBar = {fg = c.dim, bg = alt},
    TitleBarName = {fg = c.dim, bg = alt, bold = true},
    TitleBarFocus = {fg = c.bg, bg = c.accent, cue = {fg = c.accent, reverse = true}},
    TitleBarNameFocus = {fg = c.bg, bg = c.accent, bold = true, cue = {fg = c.accent, bold = true, reverse = true}},
    TitleBarMark = {fg = c.line_hi, bg = alt},
    -- The bar of a view inside the focused panel (the inspector under
    -- the devices view): the panel's title is amber, this bar is lit.
    TitleBarSel = {fg = c.bright, bg = c.sel, cue = {bold = true, underline = true}},
    TitleBarMarkFocus = {fg = c.bg, bg = c.accent, bold = true, cue = {fg = c.accent, bold = true, reverse = true}},
    TitleBarFaint = {fg = c.faint, bg = alt},
    FloatFooter = {fg = c.dim, bg = c.bg},

    Ruler = {fg = c.faint, bg = alt},
    RulerBar = {fg = c.dim, bg = alt, bold = true},
    RulerTick = {fg = c.faint, bg = alt},
    -- With `relativebar`: the cursor's bar, and the counts of the others.
    RulerBarCursor = {fg = c.accent, bg = alt, bold = true},
    RulerBarRelative = {fg = c.faint, bg = alt},
    RulerTempo = {fg = c.accent, bg = alt},
    RulerLoop = {fg = c.bright, bg = c.loop_ruler, bold = true},
    RulerLoopTick = {fg = c.dim, bg = c.loop_ruler},
    RulerLoopEdge = {fg = c.accent, bg = alt},
    RulerLoopEdgeIn = {fg = c.accent, bg = c.loop_ruler},
    -- A loop that is off: the same band, dim.
    RulerLoopOff = {fg = c.faint, bg = c.loop_off},
    RulerLoopOffBar = {fg = c.dim, bg = c.loop_off},
    RulerLoopOffTick = {fg = c.faint, bg = c.loop_off},
    RulerLoopOffEdge = {fg = c.faint, bg = c.loop_off},
    -- The punch range: where recording starts and stops.
    RulerPunch = {fg = c.bright, bg = c.punch_ruler, bold = true},
    RulerPunchTick = {fg = c.dim, bg = c.punch_ruler},
    RulerPunchEdge = {fg = c.red, bg = alt, bold = true},
    RulerCorner = {fg = c.fg, bg = alt},
    RulerCornerLabel = {fg = c.faint, bg = alt},
    -- The window bar in the ruler's left cells: where the window is.
    RulerWhere = {fg = c.bright, bg = alt, bold = true},
    -- Where the window is, while the arrange view has the keys and shares
    -- the tab: the amber title of the focused window.
    RulerWhereFocus = {fg = c.accent, bg = alt, bold = true, cue = {fg = c.accent, bold = true, reverse = true}},
    RulerPlayhead = {fg = c.accent, bg = alt, bold = true},
    -- The playhead while paw records: red, as the mode pill.
    RulerPlayheadRec = {fg = c.red, bg = alt, bold = true, cue = {fg = c.red, bold = true, reverse = true}},
    Ruler2 = {fg = c.faint, bg = c.bg},
    -- Marks and regions, under the ruler's bar numbers: a row for each
    -- level of regions (paw/regions.tl), the marks (paw/marks.tl) on the
    -- first, a mark's letter in its own style.
    Mark = {fg = c.accent, bg = c.bg, bold = true},
    MarkLetter = {fg = c.bg, bg = c.accent, bold = true, cue = {fg = c.accent, bold = true, reverse = true}},
    -- The key changes over the bar numbers, and a key that paw cannot read.
    RulerKey = {fg = c.monitor, bg = alt, bold = true},
    RulerKeyError = {fg = c.red, bg = alt, bold = true},
    Region = {fg = c.dim, bg = c.sel},
    RegionName = {fg = c.monitor, bg = c.sel, bold = true},
    RulerRegion1 = {fg = c.monitor, bg = c.sel, bold = true},
    RulerRegion2 = {fg = c.fg, bg = c.bg_hl, bold = true},
    RulerRegionDeep = {fg = c.dim, bg = c.bg_hl},

    PartHeader = {fg = c.fg, bg = alt},
    PartHeaderSel = {fg = c.bright, bg = c.sel},
    PartName = {fg = c.fg, bg = alt},
    PartNameSel = {fg = c.bright, bg = c.sel, bold = true, cue = {fg = c.bright, bold = true, underline = true}},
    PartIndex = {fg = c.faint},
    -- The part column (paw/partcolumn.tl), as Neovim's LineNr,
    -- CursorLineNr, FoldColumn and SignColumn.
    PartColumn = {fg = c.faint, bg = alt},
    PartColumnCursor = {fg = c.dim, bg = c.sel},
    PartNr = {fg = c.faint},
    PartNrCursor = {fg = c.accent, bold = true},
    PartFold = {fg = c.line_hi},
    PartSign = {fg = c.dim},
    PartInfo = {fg = c.dim},
    PartRoute = {fg = c.faint},
    FlagOff = {fg = c.faint, bg = c.bg_hl},
    Mute = {fg = c.bg, bg = c.mute, bold = true, cue = {fg = c.mute, bold = true, reverse = true}},
    Solo = {fg = c.bg, bg = c.solo, bold = true, cue = {fg = c.solo, bold = true, reverse = true}},
    Armed = {fg = c.bg, bg = c.red, bold = true, cue = {fg = c.red, bold = true, reverse = true}},
    Monitor = {fg = c.bg, bg = c.monitor, bold = true, cue = {fg = c.monitor, bold = true, reverse = true}},
    Input = {fg = c.monitor},

    Lane = {fg = c.line_hi, bg = c.bg},
    LaneSel = {fg = c.line_hi, bg = c.lane_sel},
    LaneBar = {fg = c.line_hi},
    LaneBeat = {fg = c.line_beat},
    LaneLoop = {bg = c.loop_lane},
    -- A take lane: the takes that do not play, faint; the header's words.
    TakeLane = {fg = c.faint, bg = c.bg_dark},
    TakeLaneName = {fg = c.dim, bg = c.bg_dark},
    ClipEdge = {fg = c.bg},
    ClipWarp = {fg = c.yellow, bold = true},
    ClipLost = {fg = c.red, bold = true},
    ClipMidi = {fg = c.bg, bg = c.blue},
    ClipAudio = {fg = c.bg, bg = c.green},
    ClipMuted = {fg = c.dim, bg = c.bg_hl},
    ClipCursor = {bg = c.clip_cursor, cue = {reverse = true}},
    ClipNotes = {fg = c.clip_ink},
    Automation = {fg = c.automation},
    ClipWave = {fg = c.clip_ink},
    -- Waveform cells that need their own style: a block that grows from the top
    -- (the wave drawn in reverse video), and columns that reach full scale.
    ClipWaveFlip = {reverse = true},
    ClipWaveClip = {fg = c.red},
    ClipWaveClipFlip = {fg = c.red, reverse = true},
    AudioWave = {fg = c.green},
    AudioWaveFlip = {fg = c.green, reverse = true},
    AudioWaveCut = {fg = c.accent},
    AudioWaveCutFlip = {fg = c.accent, reverse = true},
    AudioWaveHidden = {fg = c.faint},
    AudioWaveHiddenFlip = {fg = c.faint, reverse = true},
    AudioWaveZero = {fg = c.faint},
    AudioFade = {fg = c.dim},
    AudioSlice = {fg = c.bright, bold = true},
    AudioSliceQuiet = {fg = c.faint},
    AudioOutside = {fg = c.faint},
    AudioCursor = {fg = c.bg, bg = c.normal, cue = {reverse = true}},
    AudioCursorFlip = {fg = c.normal, bg = c.bg, cue = {reverse = true}},
    AudioCursorEdge = {fg = c.bg, bg = c.bright, cue = {bold = true, reverse = true}},
    AudioCursorEdgeFlip = {fg = c.bright, bg = c.bg, cue = {bold = true, reverse = true}},
    AudioVisual = {fg = c.bg, bg = c.visual, cue = {underline = true}},
    AudioVisualFlip = {fg = c.visual, bg = c.bg, cue = {underline = true}},
    Playhead = {fg = c.accent},
    PlayheadClip = {fg = c.accent},
    PlayheadShade = {bg = c.playhead_clip}, -- a column that keeps its cells (a clip's body, the drum grid)
    PlayheadRec = {fg = c.red},
    PlayheadRecClip = {fg = c.red},
    PlayheadRecShade = {bg = c.punch_ruler},
    Cursor = {bg = c.normal, fg = c.bg, cue = {fg = c.normal, bold = true, underline = true, reverse = true}},
    CursorVisual = {bg = c.visual, fg = c.bg, cue = {fg = c.visual, bold = true, underline = true, reverse = true}},
    -- The cursor off the grid (after `w` to the end of a take that ends
    -- between two lines): one column, amber; `h` or `l` put it on a line.
    CursorOff = {bg = c.accent, fg = c.bg, cue = {fg = c.accent, bold = true, underline = true, reverse = true}},
    CursorTail = {bg = c.cursor_tail, cue = {underline = true}},
    CursorEdge = {bg = c.bright, fg = c.bg, cue = {fg = c.bright, bold = true, reverse = true}},
    RulerPoint = {fg = c.accent, bold = true, cue = {bold = true, underline = true}},
    -- The cursor of a window that does not have the keys: a line under
    -- its cells, with no fill.
    CursorHollow = {underline = true, cue = {underline = true}},
    Visual = {bg = c.visual_bg, fg = c.bright, cue = {fg = c.visual, reverse = true}},
    VisualPrimary = {
      bg = c.visual_primary, fg = c.bright, bold = true, cue = {fg = c.visual, bold = true, reverse = true}
    },
    ScopeOutside = {fg = c.faint, bg = c.bg},
    -- The end of a scope's time (`┃`), and what the ruler says after it.
    ScopeEnd = {fg = c.dim, bg = c.bg, bold = true},
    ScopeEndText = {fg = c.dim, bg = c.bg},
    -- The parts of a subproject shown under its return row: the dotted
    -- edges of its blocks down them, and their closing line.
    NestGuide = {fg = c.line_hi},
    -- A time fold (paw/folds.tl): its column, its name on the ruler and on each part.
    TimeFold = {fg = c.bright, bg = c.sel, bold = true},
    TimeFoldBody = {fg = c.faint, bg = c.sel},
    InsertCursor = {bg = c.insert, fg = c.bg, cue = {fg = c.insert, bold = true, underline = true, reverse = true}},
    RulerInsert = {fg = c.bg, bg = c.insert, bold = true, cue = {fg = c.insert, bold = true, reverse = true}},
    HintKey = {fg = c.accent, bold = true},
    Welcome = {fg = c.fg},
    WelcomeTitle = {fg = c.bright, bold = true},
    Empty = {fg = c.dim},
    EmptyKey = {fg = c.accent, bold = true},

    MeterLow = {fg = c.meter_low},
    MeterMid = {fg = c.meter_mid},
    MeterHigh = {fg = c.meter_high},
    MeterOff = {fg = c.bg_hl},
    MeterPeak = {fg = c.bright},
    MeterClip = {fg = c.red, bold = true},
    MeterScale = {fg = c.faint},
    Fader = {fg = c.fg, bold = true},
    FaderSel = {fg = c.accent, bold = true},
    FaderZero = {fg = c.dim},
    FaderPart = {fg = c.line_hi},

    StatusLine = {fg = c.fg, bg = alt},
    StatusDim = {fg = c.dim, bg = alt},
    StatusFaint = {fg = c.faint, bg = alt},
    StatusHint = {fg = c.dim, bg = alt, italic = true},
    StatusSep = {fg = c.line_hi, bg = alt},
    StatusTime = {fg = c.bright, bg = alt, bold = true},
    StatusOn = {fg = c.accent, bg = alt},
    StatusMode = {fg = c.bg, bg = c.normal, bold = true, cue = {fg = c.normal, bold = true, reverse = true}},
    StatusVisual = {fg = c.bg, bg = c.visual, bold = true, cue = {fg = c.visual, bold = true, reverse = true}},
    StatusInsert = {fg = c.bg, bg = c.insert, bold = true, cue = {fg = c.insert, bold = true, reverse = true}},
    StatusPending = {fg = c.bg, bg = c.solo, bold = true, cue = {fg = c.solo, bold = true, reverse = true}},
    StatusCommand = {fg = c.bg, bg = c.accent, bold = true, cue = {fg = c.accent, bold = true, reverse = true}},
    StatusModeRec = {fg = c.bg, bg = c.red, bold = true, cue = {fg = c.red, bold = true, reverse = true}},
    StatusMacro = {fg = c.red, bg = alt, bold = true},
    StatusPlay = {fg = c.insert, bg = alt, bold = true},
    StatusStop = {fg = c.dim, bg = alt},
    StatusRec = {fg = c.red, bg = alt, bold = true, cue = {fg = c.red, bold = true, reverse = true}},
    StatusRecOn = {fg = c.red, bg = alt, bold = true, cue = {fg = c.red, bold = true, reverse = true}},
    StatusModified = {fg = c.accent, bg = alt},
    StatusName = {fg = c.fg, bg = alt, bold = true},
    StatusWarn = {fg = c.mute, bg = alt},
    StatusError = {fg = c.red, bg = alt, bold = true},
    StatusOff = {fg = c.faint, bg = alt},

    KeyBar = {fg = c.faint, bg = alt},
    KeyBarKey = {fg = c.accent, bg = alt},
    KeyBarText = {fg = c.dim, bg = alt},
    KeyBarSep = {fg = c.line_hi, bg = alt},
    FooterKey = {fg = c.accent, bg = c.bg},
    FooterText = {fg = c.dim, bg = c.bg},
    FooterSep = {fg = c.line_hi, bg = c.bg},

    PianoWhite = {fg = c.piano_label, bg = c.piano_white},
    PianoBlack = {fg = c.dim, bg = c.piano_black},
    PianoC = {fg = c.piano_black, bg = c.piano_white, bold = true},
    PianoCursor = {fg = c.bg, bg = c.accent, bold = true, cue = {fg = c.accent, bold = true, reverse = true}},
    RollRow = {fg = c.line, bg = c.bg},
    RollRowBlack = {fg = c.line, bg = c.bg_dark},
    RollBar = {fg = c.line_hi},
    RollBeat = {fg = c.line_beat},
    RollStep = {fg = c.line, bg = c.bg},
    RollStepBlack = {fg = c.line, bg = c.bg_dark},
    RollOutside = {fg = c.bg_alt, bg = c.roll_outside},
    RollOutsideBlack = {fg = c.bg_alt, bg = c.roll_outside_black},
    ScrollThumb = {fg = c.dim},
    Note = {fg = c.bg, bg = c.green, cue = {fg = c.green, reverse = true}},
    NoteCursor = {
      fg = c.bg, bg = c.bright, bold = true, cue = {fg = c.bright, bold = true, underline = true, reverse = true}
    },
    RollCursor = {bg = c.cursor_tail, cue = {underline = true}},
    RollBend = {fg = c.accent},
    Velocity = {fg = c.dim},
    VelocityLane = {fg = c.faint, bg = c.bg_dark},
    -- Chord symbols over the piano roll, and a snippet: its notes while it
    -- is active, its span on the chord row, what the picker would write.
    RulerChord = {fg = c.fg, bg = c.bg_alt, bold = true},
    RulerChordEdge = {fg = c.faint, bg = c.bg_alt},
    -- The phrases of a singer on the ruler row `sung`, by their state.
    RulerSungWaiting = {fg = c.faint, bg = c.bg_alt},
    RulerSungRendering = {fg = c.accent, bg = c.bg_alt, bold = true},
    RulerSungDraft = {fg = c.dim, bg = c.bg_alt},
    RulerSung = {fg = c.green, bg = c.bg_alt},
    RulerSungFailed = {fg = c.red, bg = c.bg_alt, bold = true},
    SnippetNote = {fg = c.bg, bg = c.visual, bold = true},
    SnippetSpan = {fg = c.bg, bg = c.visual},
    SnippetGhost = {fg = c.visual, bg = c.bg_hl},
    -- What an Ex line being typed acts on (paw.ex): its stretch of time,
    -- the things that match, the one asked about, what a change would make.
    ExRange = {bg = c.visual_bg},
    ExMatch = {fg = c.bg, bg = c.solo, cue = {fg = c.solo, reverse = true}},
    ExCurrent = {fg = c.bg, bg = c.accent, bold = true, cue = {fg = c.accent, bold = true, reverse = true}},
    ExGhost = {fg = c.visual, bg = c.bg_hl},
    -- Diagnostics (paw.diagnostic): the mark, a note underlined, the message
    -- after it.
    DiagnosticError = {fg = c.red, bold = true},
    DiagnosticWarn = {fg = c.mute, bold = true},
    DiagnosticInfo = {fg = c.normal},
    DiagnosticHint = {fg = c.dim},
    DiagnosticUnderlineError = {fg = c.red, underline = true, bold = true},
    DiagnosticUnderlineWarn = {fg = c.mute, underline = true, bold = true},
    DiagnosticUnderlineInfo = {fg = c.normal, underline = true},
    DiagnosticUnderlineHint = {underline = true},
    DiagnosticVirtualTextError = {fg = c.red, italic = true},
    DiagnosticVirtualTextWarn = {fg = c.mute, italic = true},
    DiagnosticVirtualTextInfo = {fg = c.normal, italic = true},
    DiagnosticVirtualTextHint = {fg = c.faint, italic = true},
    -- A label a server puts on something (paw.annotation).
    Annotation = {fg = c.monitor, italic = true},

    DeviceName = {fg = c.bright, bold = true},
    DeviceOff = {fg = c.faint, strike = true},
    DeviceFormat = {fg = c.faint},
    Param = {fg = c.fg},
    ParamValue = {fg = c.dim},
    ParamBar = {fg = c.accent},
    ParamBarDim = {fg = c.dim},
    ParamBarOff = {fg = c.bg_hl},
    Selected = {bg = c.sel, cue = {reverse = true}},
    SurfaceNote = {fg = c.red},
    SurfaceCursor = {bg = c.visual_bg, fg = c.bright, cue = {fg = c.visual, reverse = true}},
    SurfaceHover = {underline = true},
    SurfaceSelected = {bg = c.sel},
    SelectedMark = {fg = c.accent, bg = c.sel},
    CursorLine = {fg = c.bright, bg = c.cursor_line, cue = {fg = c.bright, bold = true, underline = true}},
    CursorLineMark = {fg = c.accent, bg = c.cursor_line},

    HelpKey = {fg = c.accent, bold = true},
    HelpSection = {fg = c.dim, bold = true},
    -- Pages of help (`:help`): titles, headings and their tags, links, code.
    HelpTitle = {fg = c.bright, bold = true},
    HelpHeading = {fg = c.accent, bold = true},
    HelpTag = {fg = c.faint},
    HelpRule = {fg = c.line_hi},
    HelpLink = {fg = c.normal, underline = true},
    HelpCode = {fg = c.monitor},
    HelpBold = {fg = c.bright, bold = true},
    HelpItalic = {italic = true},
    HelpBullet = {fg = c.dim},
    HelpTableHead = {fg = c.bright, bold = true},
    HelpDim = {fg = c.dim},

    TooSmall = {fg = c.dim, bg = c.bg},
    TooSmallTitle = {fg = c.bright, bg = c.bg, bold = true},

    -- The completion list above the command line.
    Pmenu = {fg = c.fg, bg = c.raise},
    PmenuSel = {fg = c.bright, bg = c.sel, bold = true, cue = {fg = c.bright, bold = true, reverse = true}},
    PmenuDesc = {fg = c.dim, bg = c.raise},
    PmenuSelDesc = {fg = c.fg, bg = c.sel},
    PmenuThumb = {fg = c.accent, bg = c.raise},
    -- Where a drag with the pointer will put what it holds, and the box it draws.
    MouseGhost = {fg = c.bright, bg = c.visual},
    MouseBox = {fg = c.visual, bold = true},
  }
end

--- Use the terminal's colors (`terminal`), as it said them in `caps`, or
--- paw's own: fill the palette again, and what the terminal is shown in
--- place of its colors.
local function use(terminal: boolean, caps?: types.Caps)
  local palette = own
  if terminal then
    palette = from_terminal(caps and caps.fg, caps and caps.bg, caps and caps.palette)
  end
  for key, value in pairs(palette as {string: string}) do
    (c as {string: string})[key] = value
  end
  shown_fg, shown_bg = {}, {}
  if not terminal then
    return
  end
  for key, index in pairs(accent_index) do
    local value = (c as {string: string})[key]
    shown_fg[value], shown_bg[value] = index, index
  end
  shown_fg[c.fg], shown_bg[c.bg] = "default", "default"
end

--- A group as the terminal is shown it: with the terminal's colors, the
--- palette's foreground and background become the terminal's own, and its
--- accents the terminal's 16 colors, in the group and in its cue. Any
--- other color stays.
local function terminal_form(def: types.CellStyle): types.CellStyle
  local own_fg, own_bg = def.fg, def.bg
  local fg = own_fg is string and shown_fg[own_fg]
  local bg = own_bg is string and shown_bg[own_bg]
  local cue = def.cue and terminal_form(def.cue)
  if not fg and not bg and cue == def.cue then
    return def
  end
  local out: types.CellStyle = {}
  for key, value in pairs(def as {string: types.Colour | boolean | types.CellStyle}) do
    (out as {string: types.Colour | boolean | types.CellStyle})[key] = value
  end
  out.fg = fg or def.fg
  out.bg = bg or def.bg
  out.cue = cue
  return out
end

local record M
  type Palette = Palette
  type Groups = Groups
  --- The colors by name: change one, then `paw.ui.theme(theme.build())`.
  palette: Palette
  --- A color for each part in turn, and the names of those colors.
  hues: {string}
  hue_names: {string}
  build: function(): Groups
  --- The groups of the palette in use.
  groups: Groups
  --- paw's own colors, whatever the palette in use is.
  own: Palette
  use: function(terminal: boolean, caps?: types.Caps)
  terminal_form: function(def: types.CellStyle): types.CellStyle
  --- The colors of the palette that the terminal shows as its own: as a
  --- foreground, and as a background.
  shown: function(): {string: types.Colour}, {string: types.Colour}
  --- Whether a color (`#rrggbb`) is dark: light text reads on it.
  is_dark: function(colour: string): boolean
end

M.palette, M.hues, M.hue_names, M.build, M.own = c, hues, hue_names, build, own
M.terminal_form, M.is_dark = terminal_form, is_dark
--- How the terminal shows each color of the palette: the form of a color
--- as a foreground, then as a background, by the color.
function M.shown(): {string: types.Colour}, {string: types.Colour}
  return shown_fg, shown_bg
end

--- Use the terminal's colors or paw's own, as `paw.opt.termpalette`
--- says, and make the groups again: what paw does when the option
--- changes. The terminal's palette is its foreground, background and 16
--- colors as it said them at the start, or paw's own colors where it
--- said nothing. The terminal is then shown its default colors for the
--- screen and its 16 colors for the accents (`terminal_form`), so its
--- theme and a transparent background show. The window and the mixes of
--- `paw.draw` keep the RGB values.
function M.use(terminal: boolean, caps?: types.Caps)
  use(terminal, caps)
  M.groups = build()
end

M.use(options.opt.termpalette ~= false, api.ui_caps())
return M
