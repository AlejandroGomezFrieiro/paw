-- The shapes of the data that crosses `paw.api`, for the modules written in
-- Teal and for runtime/types/paw.d.tl, which names them as `types.Name` in
-- the kernel's signatures (`// @param` and `// @return` in api.rs and the
-- other files that add to `paw.api`).
--
--   local type types = require("paw.types")
--   local attr: types.NoteAttr = { type = 0x11, data = 0xA000 }
--
-- It holds types only: at run time it is an empty table. A field can be
-- nil, as in every Teal record: a view leaves out what does not apply.
--
-- A record of a value that a Rust type reads or writes comes from that
-- type: runtime/types/paw/types/schema.d.tl, which tools/apidoc.lua writes
-- from the kernel's schema (schemars), has it. The shapes that the schema
-- names by hand are in paw/types/base.tl. This record extends the
-- interface of each, so each is `types.Name` too.
--
-- The records here have no Rust type of their own, for one of these
-- reasons, which the comment over each group or record gives:
--
-- * Lua owns the shape, and the kernel keeps it as JSON (`SavedNode`,
--   `KindSpec`, `ProjectScreen`).
-- * The value has a function field or a metatable, which a JSON schema
--   cannot give (`NestTime`, `SoundEnvelope`, `XmlDecodeOptions`).
-- * The kernel reads or builds the table field by field in a function
--   that is not moved to a Rust type yet. The comment names that code,
--   and the record agrees with it.

local type base = require("paw.types.base")
local type role_props = require("paw.role_props")
local type schema = require("paw.types.schema")

local record types is base.Types, schema.Types
  --- How `paw.api.base64_encode` writes: `url` for the URL alphabet (`-_`),
  --- `pad = false` for no `=` at the end.
  record Base64Options
    url: boolean
    pad: boolean
  end

  -- Notes and controllers (model/clip.rs) ---------------------------------

  enum MidiEventType
    "note_on"
    "note_off"
    "cc"
    "bend"
    "pressure"
    "registered"
    "assignable"
    "program"
  end

  --- A MIDI message from a script (`api.rs` `midi_kind`): a note
  --- (`note_on`, `note_off` with `pitch`, `velocity` 0 to 127 and `attr`),
  --- or a controller move as a clip keeps them (see `Control`), on
  --- `channel` 1 to 16 (1 when left out). `port` only for `midi_inject`.
  record MidiEvent
    type: MidiEventType
    channel: integer
    pitch: integer
    velocity: number
    attr: types.NoteAttr
    value: number
    key: integer
    number: integer
    bank: integer
    index: integer
    program: integer
    port: string
    --- In a `midi.in` event: true when parts do not get it
    --- (`engine_midi_filter`).
    filtered: boolean
  end

  -- The project and its parts (document/project.rs and parts.rs)

  --- A subproject (`Document::nest_view`): `length` in beats, `master` its
  --- master part, `parts` its other parts in order, `used` whether the
  --- song plays it.
  record Nest
    id: integer
    name: string
    length: number
    tempo: types.NestTempo
    meter: types.NestMeter
    master: integer
    parts: {integer}
    kind: string
    --- Its marks, regions and key changes, in beats of the subproject.
    marks: {types.Mark}
    regions: {types.Region}
    key_changes: {types.KeyChange}
    meta: types.Meta
    source: string
    origin: string
    used: boolean
  end

  -- Devices (session/devices.rs, document/devices.rs) ----

  --- What `paw.api.chain_set` changes: of a split, a branch, a macro or a
  --- modulator.
  record ChainPatch
    name: string
    mix: number
    gain: number
    kind: string
    values: types.Meta
    pan: number
    mute: boolean
    solo: boolean
    zone: types.ChainZone
    value: number
  end

  -- Kinds (paw-types/src/stream.rs) -------------------------------------------

  --- The time a stream counts in: `samples`, `beats` or `seconds`.
  enum StreamTime
    "samples"
    "beats"
    "seconds"
  end

  --- A kind as `paw.api.kinds_put` takes it: the fields that the kernel
  --- keeps of each family. `title` and `schema` (the words of each field
  --- of the kind's data) are of each family. `time`, `records`, `control`
  --- and `props` (its properties, in the words of `schema`) are of a
  --- stream kind, `gives` of a clip kind, `version` of a `meta` key, a
  --- modifier kind or a template kind, `main` of a modifier kind, and
  --- `ending` (of its files) of a template kind.
  record KindSpec
    title: string
    schema: {string: types.ParamSchema}
    time: StreamTime
    records: boolean
    control: boolean
    props: {string: types.ParamSchema}
    gives: string
    version: integer
    main: string
    ending: string
    tier: string
    --- The ports of a producer kind.
    ports: {KindPort}
    --- A producer kind with one input and one output that turns one type
    --- of a stream into another.
    converts: boolean
    --- The fields of a `meta` key that hold the written time of a note.
    written: types.WrittenFields
    --- Where the data of a `meta` key holds beats of its clip, by the path
    --- of each list.
    times: {string: types.ListTimes}
  end

  --- A port of a producer kind, as the kernel keeps it: the base kind of
  --- its stream, and the properties that it needs or gives.
  record KindPort
    port: string
    type: string
    out: boolean
    props: types.StreamProps
  end

  -- Automation (document/automation.rs) ------------------------------

  --- An automation point: `{ beat, value }`.
  type LanePoint = {number, number}

  -- Tempo (api/tempo.rs) --------------------------------------------------------

  --- A tempo point of `tempo_points` and `tempo_set_points`.
  record TempoPoint
    beat: number
    bpm: number
    ramp: boolean
  end

  --- A time signature point; `bar` (from 1) only from `tempo_points`.
  record SigPoint
    beat: number
    num: integer
    den: integer
    bar: integer
  end

  --- `paw.api.tempo_points()`: every point of the project's map.
  record TempoPoints
    tempos: {TempoPoint}
    signatures: {SigPoint}
  end

  --- A bar or beat line of `tempo_lines`: `bar` from 1, `index` 0 on a bar line.
  record TempoLine
    beat: number
    bar: integer
    index: integer
  end

  --- `paw.scope.own_time()`: the time of a subproject with its own tempo
  --- or meter, in its own beats, as the window inside it counts it. `path`
  --- has the blocks it was entered through, from the song inwards, and
  --- `clip` is the last of them. The methods are the
  --- `paw.api.nest_tempo_*` functions of its map (bars from 0), and
  --- `song_beat` and `nest_beat` convert between its beats and the song's.
  record NestTime
    path: {integer}
    clip: integer
    own_tempo: boolean
    song_beat: function(self: NestTime, beat: number): number
    nest_beat: function(self: NestTime, song_beat: number): number
    seconds: function(self: NestTime, beat: number): number
    tempo: function(self: NestTime, beat: number): number
    signature: function(self: NestTime, beat: number): integer, integer
    bar_of: function(self: NestTime, beat: number): integer
    bar_start: function(self: NestTime, bar: integer): number
    bar_length: function(self: NestTime, beat: number): number
    is_bar_line: function(self: NestTime, beat: number): boolean
    bbt: function(self: NestTime, beat: number): integer, integer, number
    from_bbt: function(self: NestTime, bar: integer, beat: integer, fraction?: number): number
    points: function(self: NestTime): TempoPoints
    lines: function(self: NestTime, from: number, to: number, limit?: integer): {TempoLine}
  end

  --- A tempo point placed in seconds, for `tempo_from_seconds`.
  record TempoSecondsPoint
    seconds: number
    bpm: number
    ramp: boolean
  end

  --- A time signature placed in seconds, for `tempo_from_seconds`.
  record SigSecondsPoint
    seconds: number
    num: integer
    den: integer
  end

  --- What `tempo_from_seconds` gives: the points in beats, and the
  --- conversions of that map.
  record TempoMapInSeconds
    tempos: {TempoPoint}
    signatures: {SigPoint}
    beat: function(seconds: number): number
    seconds: function(beat: number): number
  end

  -- The loop of the kernel (api/timers.rs) -----------------------------------

  -- The transport and the engine (session/midi_in.rs, session/engine.rs) ------

  --- A clip as a project file holds it (`model::Clip`).
  record ClipData
    id: integer
    name: string
    start: number
    length: number
    muted: boolean
    content: types.ClipContentData
    fade_in: number
    fade_out: number
    fade_in_curve: number
    fade_out_curve: number
    timebase: types.Timebase
    stretch: number
    pitch: number
    stretch_mode: types.StretchMode
    source_tempo: number
    warp: {types.WarpMarker}
    formants: boolean
    loop: boolean
    loop_length: number
    loop_start: number
    comp: integer
    meta: types.Meta
    source: string
    origin: string
  end

  --- What a lane moves, as a project file holds it (`model::Target`).
  record LaneTargetData
    kind: types.LaneTarget
    device: integer
    param: string
  end

  --- A lane as a project file holds it (`model::Lane`).
  record LaneData
    id: integer
    target: LaneTargetData
    enabled: boolean
    points: {LanePoint}
    shapes: {types.LaneSegment}
    states: {types.LaneState}
  end

  --- A part as a project file holds it (`model::Part`).
  record PartData
    id: integer
    name: string
    volume: number
    pan: number
    mute: boolean
    solo: boolean
    armed: boolean
    output: integer
    sends: {types.Send}
    devices: {types.DeviceData}
    clips: {ClipData}
    lanes: {LaneData}
    color: string
    meta: types.Meta
    input: string
    monitor: boolean
    midi_input: types.MidiInput
    midi_output: types.MidiOutput
    height: number
    automation: types.AutoMode
    cues: {ClipData}
    attr_map: types.AttrMap
    source: string
    origin: string
    chain_source: string
    chain_origin: string
    nest: integer
  end

  --- A subproject as a project file holds it (`model::Nest`).
  record NestData
    id: integer
    name: string
    length: number
    tempo: types.NestTempo
    meter: types.NestMeter
    master: integer
    kind: string
    meta: types.Meta
    source: string
    origin: string
  end

  --- A project as a project file holds it (`model::Project`), for
  --- `undo_project` and `project_file_text`.
  record ProjectData
    name: string
    tempo: number
    sig_num: integer
    sig_den: integer
    tempo_ramp: boolean
    tempo_changes: {types.TempoChange}
    sig_changes: {types.SigChange}
    key: string
    master: PartData
    parts: {PartData}
    nests: {NestData}
    meta: types.Meta
  end

  -- Bakes (bake/, session/stretching.rs) ----------------------------------------

  --- A whole file as the input of a bake, by the hash of its bytes.
  record FileInput where self.source ~= nil
    source: string
  end

  --- A range of frames of one stream of a file as the input of a bake.
  record RangeInput where self.hash ~= nil
    hash: string
    stream: integer
    from: integer
    to: integer
    reverse: boolean
  end

  --- What another bake made as the input of a bake, by the key of its job.
  record ChainedInput where self.key ~= nil
    key: string
  end

  --- One input of a bake's job (`bake::Input`). Teal lets a `where` name
  --- one field only, so the kernel refuses an input with the fields of two
  --- kinds.
  type BakeInput = FileInput | RangeInput | ChainedInput

  --- What a bake makes (`bake::Stream`).
  enum BakeStream
    "sound"
    "picture"
    "data"
  end

  --- What a bake makes (`bake::Output`): its stream, with its frames a
  --- second, or the form of its data.
  record BakeOutput
    stream: BakeStream
    rate: integer
    format: string
  end

  --- The values of a stretch or of an edit list (`bake::StretchParams`).
  --- The floats are kept as their bits: `warp` as `Warp::bits` gives it,
  --- and `pitch` as the bits of the shift in semitones.
  record StretchParams
    warp: {integer}
    pitch: integer
    mode: types.StretchMode
    formants: boolean
    edits: {types.AudioEdit}
  end

  --- The values of a waveform overview (`bake::PeaksParams`): the frames
  --- of each point.
  record PeaksParams
    block: integer
  end

  --- A job that stretches, warps or shifts a sound, after its edit list.
  record StretchJob where self.op == "stretch"
    op: string
    version: integer
    params: StretchParams
    inputs: {BakeInput}
    output: BakeOutput
  end

  --- A job that applies the edit list of a sound, with no stretch.
  record EditJob where self.op == "edit"
    op: string
    version: integer
    params: StretchParams
    inputs: {BakeInput}
    output: BakeOutput
  end

  --- A job that makes the waveform overview of a sound.
  record PeaksJob where self.op == "peaks"
    op: string
    version: integer
    params: PeaksParams
    inputs: {BakeInput}
    output: BakeOutput
  end

  --- All that a bake needs (`bake::BakeJob`), and nothing else: its key
  --- (`bake_key`) is a hash of it. `op` names the operation, and `params`
  --- has the values of that operation.
  type BakeJob = StretchJob | EditJob | PeaksJob

  --- `{ min, max }` of a stretch of an audio clip, or `{ min, max, rms }`
  --- of a sound file's (`media_peaks`).
  type Peak = {number}

  --- What a render wrote (`render.rs`): `gain` in dB, `loudness` in LUFS,
  --- `elapsed` and `processing` in milliseconds; `left_out` names devices
  --- that stopped during it, and modifiers that it played unchanged;
  --- `silenced` holds the devices that the engine silenced during it.
  --- `skipped` holds each need that it played without (`missing=skip`).
  --- `parts` gives the peak of each part before the gain of the file, and
  --- `soloed` the parts that are soloed in what it played. `start` is the
  --- beat of the song where it starts. `unrepeated` holds the parts that
  --- sounded different from the render before of the same time, with no
  --- edit between them: a plugin of each plays at random, was not ready,
  --- or read a file that changed.
  record RenderResult
    path: string
    frames: integer
    seconds: number
    start: number
    sample_rate: integer
    peak: number
    format: string
    bits: integer
    channels: integer
    gain: number
    loudness: number
    nonfinite: integer
    elapsed: number
    processing: number
    blocks: integer
    threads: integer
    device_runs: integer
    device_sleeps: integer
    left_out: {string}
    skipped: {SkippedNeed}
    silenced: {RenderSilenced}
    parts: {PartPeak}
    soloed: {integer}
    unrepeated: {integer}
  end

  --- A need that a render played without: a device that did not load, or
  --- a sound that is not ready. `what` names it in words, `why` says why,
  --- and `part`, `device` or `file` is where it is. With `plays`, the
  --- device plays, without some of its files.
  record SkippedNeed
    what: string
    why: string
    part: integer
    device: integer
    file: string
    plays: boolean
  end

  --- Why the engine silenced a device in a render: it panicked, or it put
  --- out NaN or infinity.
  enum SilenceReason
    "panicked"
    "not_finite"
  end

  --- A device that the engine silenced in a render, and why.
  record RenderSilenced
    device: integer
    reason: SilenceReason
  end

  --- What a render does now: it makes its devices and gets its sounds
  --- ready, it plays, or it encodes the file.
  enum RenderStage
    "preparing"
    "rendering"
    "encoding"
  end

  --- A need of a render that is not met yet: a device that loads, or a
  --- sound or a stretched clip that is not ready.
  record RenderNeed
    what: string
    part: integer
    kind: string
  end

  --- What a render that gets ready still waits for: how many needs are
  --- met of how many, and the ones that are not met yet.
  record RenderNeeds
    met: integer
    total: integer
    waiting: {RenderNeed}
  end

  --- The render that runs (`Session::render_status`). `needs` is there
  --- while it gets ready (stage `preparing`).
  record RenderStatus
    path: string
    fraction: number
    seconds: number
    cancelling: boolean
    stage: RenderStage
    needs: RenderNeeds
  end

  -- Measuring (measure/) -------------------------------------------------------------

  --- A stretch of clipped samples: `at` in seconds, `peak` in dBFS.
  record ClipRun
    at: number
    frames: integer
    peak: number
  end

  --- A band of the spectrum: edges in Hz, `share` of the energy in dB.
  record SpectrumBand
    name: string
    low: number
    high: number
    share: number
  end

  --- Values every `hop` seconds (`analysis::Series`).
  record MeasureSeries
    hop: number
    momentary: {number}
    short_term: {number}
    correlation: {number}
    correlation_hop: {number}
    mono_loss: {number}
    sample_peak: {number}
    true_peak: {number}
    dc_left: {number}
    dc_right: {number}
  end

  --- Why the notes of a key gave no sound, as the instrument told it:
  --- `why` comes after the name of the key, such as `has no region`.
  record SilentKey
    key: integer
    why: string
  end

  --- The peak of a part in a render or a measurement, after its fader:
  --- `peak` in dBFS, `peak_at` and `over_at` in seconds from the start.
  --- `clips` counts the clips of the part that play a note or a recording
  --- in that time, and `heard` is false when a mute or a solo of other
  --- parts silences it. `silent` is true when the part gave no sound at
  --- all, and its clips play notes or a recording. `unheard` holds each
  --- stretch, from and to in beats of the song, whose notes gave no sound:
  --- a rest is not in it. `causes` holds the reasons that the instrument
  --- gives for the notes with no sound. `sound` is a hash of the levels of the part:
  --- two renders with the same sound of the part give the same hash.
  record PartPeak
    id: integer
    peak: number
    peak_at: number
    over_at: number
    clips: integer
    heard: boolean
    silent: boolean
    unheard: {{number}}
    causes: {SilentKey}
    sound: string
  end

  --- What a measurement gives (`analysis::Analysis` with the parts' peaks,
  --- `elapsed`, `floor`, and what was measured: `file`, or `start`,
  --- `tempo`, `end`, `tail`, `part` and `edits`). Levels in LUFS, LU, dB.
  record Measurement
    sample_rate: number
    frames: integer
    seconds: number
    integrated: number
    momentary_max: number
    short_term_max: number
    lra: number
    lra_low: number
    lra_high: number
    true_peak: number
    true_peak_at: number
    sample_peak: number
    sample_peak_at: number
    plr: number
    crest: number
    rms: number
    clipped_samples: integer
    over_samples: integer
    clip_runs: integer
    runs: {ClipRun}
    dc: {number}
    dc_mean: {number}
    correlation: number
    width: number
    side: number
    mono_integrated: number
    mono_loss: number
    sound_start: number
    sound_end: number
    bands: {SpectrumBand}
    centroid: number
    series: MeasureSeries
    parts: {PartPeak}
    soloed: {integer}
    elapsed: number
    floor: number
    file: string
    start: number
    tempo: number
    ["end"]: number
    tail: number
    part: integer
    edits: integer
  end

  --- An onset: `at` in seconds of the file, `strength` from 0 to 1, where
  --- 1 is the strongest onset of the measured stretch, and `foot` in
  --- seconds of the file, where its sound starts to rise: at `at` or
  --- before.
  record Onset
    at: number
    strength: number
    foot: number
  end

  --- What `measure_onsets` finds (`rhythm::Found`): the onsets in time
  --- order, the stretch of the file that was measured (`from`, `to` in
  --- seconds) and what was measured (`file`, `clip`).
  record OnsetMeasurement
    onsets: {Onset}
    sample_rate: number
    from: number
    to: number
    sensitivity: number
    file: string
    clip: integer
    elapsed: number
  end

  --- What `measure_tempo` finds: the fields of `OnsetMeasurement`, and
  --- `bpm`, `confidence` (0 to 1) and `first_beat` (seconds of the file),
  --- which are nil when the onsets give no tempo.
  record TempoMeasurement
    onsets: {Onset}
    sample_rate: number
    from: number
    to: number
    sensitivity: number
    file: string
    clip: integer
    elapsed: number
    bpm: number
    confidence: number
    first_beat: number
  end

  --- Where a measurement is (`measure_poll`): once `done`, `error`, or the
  --- result in the field of its kind: `result` for `measure_start`,
  --- `onsets` for `measure_onsets`, `tempo` for `measure_tempo`.
  record MeasureStatus
    done: boolean
    progress: number
    elapsed: number
    result: Measurement
    onsets: OnsetMeasurement
    tempo: TempoMeasurement
    error: string
  end

  -- Lua devices (api/luadev.rs) ------------------------------------------------------

  -- Files, processes, the kernel (api/fs.rs, io/, api/) ---------------------

  --- A node of a tab's tree as a layout keeps it (`paw.layout.capture`,
  --- `project_screen`): a window, with its view, the target of its buffer or
  --- what its view opens in it, its options and whether it is closed; or a
  --- split, with `dir` and its `children`. Both may have a `size`, a
  --- `weight` and a `min`. The kernel keeps it as JSON.
  record SavedNode
    view: string
    target: string
    size: integer
    weight: number
    min: integer
    float_below: integer
    hidden: boolean
    opts: {string: string | number | boolean}
    dir: string
    children: {SavedNode}
    --- The window's scope stack (paw/scope.tl), outermost first: only in
    --- the screen a project keeps.
    scope: {types.ScopeLevel}
    --- The window's folds (paw/folds.tl) and its fold level: only in the
    --- screen a project keeps.
    folds: {SavedFold}
    foldlevel: integer
    --- The window's vertical zoom (paw/vzoom.tl): only in the screen a
    --- project keeps.
    vzoom: types.VZoom
    --- The folds of the piano roll's rows (paw/roll_rows.tl): only in the
    --- screen a project keeps.
    pitch_folds: SavedPitchFolds
    --- The piano roll's columns per beat after a fit (nil: as
    --- `paw.opt.note_zoom` says): only in the screen a project keeps.
    note_zoom: number
    --- The lanes of an editor under its rows (paw/editor/lanes.tl): only
    --- in the screen a project keeps.
    lanes: SavedEditorLanes
  end

  --- A lane of an editor as the project's screen keeps it: its kind, the
  --- number of its controller or the id of its device, the key of its
  --- parameter and its rows.
  record SavedEditorLane
    kind: string
    number: integer
    param: string
    height: integer
  end

  --- The lanes of a window of an editor as the project's screen keeps
  --- them: the set in order, and whether the user changed it.
  record SavedEditorLanes
    list: {SavedEditorLane}
    custom: boolean
  end

  --- The folds of the piano roll's rows as the project's screen keeps
  --- them: how they were chosen and the pitches they hide.
  record SavedPitchFolds
    mode: string
    hidden: {integer}
  end

  --- A fold of a window as the project's screen keeps it.
  record SavedFold
    kind: string
    id: integer
    parts: {integer}
    from: number
    to: number
    name: string
    closed: boolean
  end

  --- A tab as a layout keeps it: its name, its tree, and the place in the
  --- tree's order of the window with the keyboard.
  record SavedTab
    name: string
    layout: SavedNode
    current: integer
  end

  --- The tabs and windows of a seat (`paw.layout.capture`): the tabs and
  --- the current one.
  record SavedLayout
    tab: integer
    tabs: {SavedTab}
  end

  --- The tabs and windows that a project keeps (`project_screen`): a
  --- `default`, and the layout of each kind of seat (`paw.seats.kind`). A
  --- project saved with one layout has the fields of that layout instead.
  record ProjectScreen
    default: SavedLayout
    seats: {string: SavedLayout}
    --- The named scopes (`:scope.name`), each a stack outermost first.
    scopes: {{types.ScopeLevel}}
    --- The workspaces that `:workspace.save!` keeps, by name, and the
    --- one that the project opens in.
    workspaces: {string: SavedLayout}
    workspace: string
    tab: integer
    tabs: {SavedTab}
  end

  --- The levels of a sound file (`api::system::sound::sound_envelope`), as linear
  --- gain: `peaks` the loudest sample of each channel. `onset` gives the
  --- time of the first frame at `from` or later louder than `level`;
  --- `blocks` the loudest sample of each block of `ms` milliseconds.
  record SoundEnvelope
    rate: integer
    channels: integer
    frames: integer
    seconds: number
    peaks: {number}
    peak: number
    onset: function(level: number, from?: number): number
    blocks: function(from?: number, to?: number, ms?: number): {number}
  end

  --- How `sound_write` writes a WAV file: `bits` 16, 24, or 32 for float.
  record SoundWriteOptions
    rate: integer
    channels: integer
    bits: integer
  end

  -- XML (xml.rs) ---------------------------------------------------------------------

  --- The bytes an element takes in the text it was read from (`spans`).
  record XmlSpan
    from: integer
    open: integer
    close: integer
    to: integer
    lead: integer
    tail: integer
  end

  --- An XML element as `xml_decode` gives it and `xml_encode` takes it.
  record XmlElement
    name: string
    attr: {string: string | number}
    order: {string}
    children: {XmlElement}
    text: string
    span: XmlSpan
  end

  --- How `xml_decode` reads: `meta` is set as the metatable of each element.
  record XmlDecodeOptions
    spans: boolean
    meta: metatable<XmlElement>
  end

  --- How `xml_encode` writes (see its comment).
  record XmlEncodeOptions
    indent: string
    digits: integer
    declaration: boolean | string
    source: string
  end

  -- The screen (api.rs, grid.rs, scene.rs) ---------------------------------------------

  --- A colour: a name, `#rrggbb`, or 0 to 255.
  type Colour = string | integer

  --- A style of cells (`api.rs` `parse_style`): attributes true to set,
  --- false to clear, nil to keep. `cue` is the form of a highlight group
  --- where the terminal shows 16 colors or none (`colour_depth.rs`).
  record CellStyle
    fg: Colour
    bg: Colour
    bold: boolean
    dim: boolean
    italic: boolean
    underline: boolean
    reverse: boolean
    strike: boolean
    cue: CellStyle
  end

  --- `{ w, h }`, or `{ x, y }`, in cells, pixels or units of a scene.
  record Size
    w: number
    h: number
  end

  record Point
    x: number
    y: number
  end

  --- A rectangle in units of a scene (`scene.rs` `Area`).
  record Rect
    x: number
    y: number
    w: number
    h: number
  end

  --- What a terminal can show besides cells (`ui_caps`, `ui_caps_set`):
  --- `cell` is a cell's size in pixels, `pixels` whether a view can be
  --- shown in pixels there; `fg`, `bg` and the 16 colours of `palette`
  --- (`#rrggbb`) as the terminal said them, nil where it did not.
  record Caps
    graphics: boolean
    pixels: boolean
    cell: Size
    pixel_mouse: boolean
    fg: string
    bg: string
    palette: {string}
    under: boolean
  end

  --- What `ui_frames` counts: whole frames, frames of the live parts, of
  --- those the ones that changed no cell, frames of a move of the cursor
  --- alone, and the rows of windows of the arrange view that the painter
  --- of the kernel gave.
  record FrameCounts
    full: integer
    live: integer
    unchanged: integer
    moved: integer
    painted: integer
  end

  --- `ui_frame_snapshot`: each row as text and as its cells with their
  --- styles; `live` the number of live parts.
  record FrameSnapshot
    text: {string}
    cells: {string}
    live: integer
  end

  --- A run of cells of one style (`paw_scene::cells::Run`): from column
  --- `x`, `w` wide; `attrs` the bits of bold, italic, underline, strike.
  record CellRun
    x: integer
    w: integer
    text: string
    fg: string
    bg: string
    attrs: integer
  end

  --- A view drawn by itself (`ui_view_snapshot`, `scene_cells`): rows of
  --- runs of one style, the colours of the theme, and the cursor.
  record ViewSnapshot
    width: integer
    height: integer
    fg: string
    bg: string
    rows: {{CellRun}}
    cursor: Point
  end

  --- An operation of `paw.canvas.paint`: its letter, then its numbers and
  --- texts (see `paw.canvas`).
  type CanvasOp = {string | number}

  --- A picture of pixels as a window is sent it (`canvas_pixels`): its
  --- size, and its pixels as straight RGBA in base64, row by row.
  record PictureBlob
    w: integer
    h: integer
    rgba: string
  end

  --- A page of `canvas_export`, in pixels.
  record CanvasPage
    ops: {CanvasOp}
    width: number
    height: number
  end

  --- What `scene_open` takes (`scene.rs` `OpenOpts`). `props` is what the
  --- role shows (runtime/types/paw/role_props.d.tl, from the props that
  --- the window reads); `hit` comes back as it was in `scene_hit`.
  record SceneOpenOptions
    role: string
    props: role_props.Props
    hit: types.Hit
    bind: string
    key: string
    clip: Rect
    plane: types.ScenePlane
    into: string
  end

  --- What `scene_picture` takes: the drawing, the size `px` (`{ w, h }`)
  --- it was drawn at, `under` the cells, and the part that shows.
  record ScenePictureOptions
    ops: {CanvasOp}
    px: {number}
    under: boolean
    clip: Rect
  end

  --- What `scene_hit` finds: `hit` is what `scene_open` was given.
  record SceneHit
    key: string
    hit: types.Hit
    at: Point
    rect: Rect
  end

  --- A box of a glyph in staff spaces: `{ x, y }` corners.
  record GlyphBox
    bBoxNE: {number}
    bBoxSW: {number}
  end

  --- A music font's SMuFL metadata (`smufl`): `engravingDefaults` by name
  --- (numbers, and `textFontFamily`, a list of names), anchors by glyph
  --- and name, and `glyphs`, every glyph name with its code point.
  record Smufl
    fontName: string
    fontVersion: number
    engravingDefaults: {string: number | {string}}
    glyphBBoxes: {string: GlyphBox}
    glyphsWithAnchors: {string: {string: {number}}}
    glyphs: {string: integer}
  end
end

return types
