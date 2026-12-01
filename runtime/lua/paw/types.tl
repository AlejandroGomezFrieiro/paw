-- The shapes of the data that crosses `paw.api`, for the modules written in
-- Teal and for runtime/types/paw.d.tl, which names them as `types.Name` in
-- the kernel's signatures (`// @param` and `// @return` in api.rs and the
-- other files that add to `paw.api`).
--
--   local type types = require("paw.types")
--   local attr: types.NoteAttr = { type = 0x11, data = 0xA000 }
--
-- It holds types only: at run time it is an empty table. Each record is
-- what the Rust code that builds or reads the table has: the comment over
-- it names that code. A field can be nil, as in every Teal record: a view
-- leaves out what does not apply.
--
-- The records that the kernel's schema gives (from the Rust types, by
-- schemars) are in paw/types/schema.tl, which tools/apidoc.lua writes, and
-- the shapes that the schema names by hand are in paw/types/base.tl. This
-- record extends the interface of each, so each is `types.Name` too.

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

  -- Notes and controllers (model.rs) --------------------------------------

  --- What to change about a note (`session/document/notes.rs` `NoteChange`): what is
  --- left out stays. `attr = false` takes the attribute away. `index` only in
  --- `NotesEdit.set`.
  record NoteChange
    index: integer
    start: number
    length: number
    pitch: integer
    velocity: integer
    meta: types.Meta
    attr: types.NoteAttr | boolean
  end

  --- Several changes to one clip's notes, as one edit (`NotesEdit`): every
  --- index is a note's place before the call, from 1.
  record NotesEdit
    set: {NoteChange}
    remove: {integer}
    add: {types.Note}
  end

  --- New values for many notes of many clips, as one edit
  --- (`session/document/notes.rs` `NoteColumns`, `notes_set`): lists of the same
  --- length, entry i about the note at place `place[i]` (from 1, before
  --- the call) of clip `clip[i]`. A list left out keeps that value.
  record NoteColumns
    clip: {integer}
    place: {integer}
    start: {number}
    length: {number}
    pitch: {integer}
    velocity: {integer}
  end

  --- Which notes `clip_notes` gives (`NoteRange`): beats in the clip and
  --- pitches, both ends included; what is left out is open.
  record NoteRange
    from: number
    to: number
    low: integer
    high: integer
  end

  --- Which moves `clip_controls` gives and `clip_replace_controls` takes
  --- the place of (`ControlRange`): beats in the clip from `from` up to
  --- `to`, not included, on the key `key`, of the type and the number of
  --- a controller; what is left out matches each move.
  record ControlRange
    from: number
    to: number
    key: integer
    type: types.ControlType
    number: integer
    note: integer
  end

  --- What `clip_control_changes` gives: the changes of the moves of a
  --- clip since the read of `token`. In the list of that read, the
  --- `removed` moves from the place `from` are now the moves `added`,
  --- which the notes `owners` own (0 for none). `places` and `ids` give
  --- the new owner of each other move whose owner changed, by its place
  --- in the new list. With `full`, `added` is every move.
  record ControlChanges
    token: integer
    full: boolean
    from: integer
    removed: integer
    added: {types.Control}
    owners: {integer}
    places: {integer}
    ids: {integer}
  end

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

  --- A control of MIDI input that parts do not get
  --- (`session/midi_in.rs` `FilterRule`): a key (`note`) or a controller
  --- (`cc`), 0 to 127, from the port of that name (every port when left
  --- out), on `channel` 1 to 16 (every channel when left out).
  record MidiFilterRule
    port: string
    channel: integer
    note: integer
    cc: integer
  end

  -- The project and its parts (session/document/project.rs and parts.rs)

  --- What `paw.api.part_add` takes (`PartOpts`): `index` from 1; `nest`
  --- to make the part in that subproject.
  record PartOptions
    name: string
    index: integer
    volume: number
    pan: number
    output: integer
    color: string
    nest: integer
  end

  --- What `paw.api.part_list` takes: `nest` lists the parts of that
  --- subproject, `all` every part; neither, the song's.
  record PartListOptions
    nest: integer
    all: boolean
  end

  --- `follow` plays a subproject at the song's tempo where each clip is,
  --- `own` at its own.
  enum NestTempoMode
    "follow"
    "own"
  end

  --- The tempo of a subproject (`model::NestTempo`): with `follow`, `kept`
  --- is the song's tempo over it when it was made; with `own`, `points`,
  --- the first at beat 0.
  record NestTempo
    mode: NestTempoMode
    kept: {types.TempoChange}
    points: {types.TempoChange}
  end

  --- `follow` takes the song's meter where each clip is, `own` its own.
  enum NestMeterMode
    "follow"
    "own"
  end

  --- The meter of a subproject (`model::NestMeter`): with `own`,
  --- `changes`, the first at beat 0.
  record NestMeter
    mode: NestMeterMode
    changes: {types.SigChange}
  end

  --- A subproject (`Document::nest_view`): `length` in beats, `master` its
  --- master part, `parts` its other parts in order, `used` whether the
  --- song plays it.
  record Nest
    id: integer
    name: string
    length: number
    tempo: NestTempo
    meter: NestMeter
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

  --- What `paw.api.nest_add` takes (`NestOpts`).
  record NestOptions
    name: string
    length: number
    tempo: NestTempo
    meter: NestMeter
    kind: string
    meta: types.Meta
  end

  --- What `paw.api.nest_save` takes (`session::save::SaveOpts`): the
  --- subproject's `name`, the view's `parts` (of one place) and its time
  --- `from` and `to` in that place's beats, the subproject's `meter`, and
  --- `own_row` for a row of its own rather than per part.
  record NestSaveOptions
    name: string
    parts: {integer}
    from: number
    to: number
    meter: NestMeter
    own_row: boolean
  end

  --- A row that `paw.api.nest_save` gives a block per part, and the
  --- part of the subproject that the block plays (`session::save::HostRow`).
  record NestHostRow
    row: integer
    part: integer
  end

  --- What `paw.api.nest_save` did (`session::save::Saved`): the `nest`,
  --- per part the `rows` that get a block, with a row of its own the
  --- return `row`, the subproject's `parts`, the routes that changed
  --- at the boundary, in words (`changes`), the song's `group` that the
  --- return row is in, and the `buses` that no longer get the time when the
  --- row plays into the master because the parts played into several.
  record NestSaved
    nest: integer
    rows: {NestHostRow}
    row: integer
    parts: {integer}
    changes: {string}
    group: integer
    buses: {integer}
  end

  --- What `paw.api.scope_export` takes (`session::export::ExportOpts`):
  --- the project's `name`, the view's `parts` (of one place) and its
  --- time `from` and `to` in that place's beats.
  record ScopeExportOptions
    name: string
    parts: {integer}
    from: number
    to: number
  end

  --- What `paw.api.nest_export` and `paw.api.scope_export` wrote
  --- (`session::export::Exported`): the new `project.toml` (`path`), how
  --- many `parts` and `media` files, the media files that are `missing`,
  --- and the routes cut at the edge of a view, in words (`changes`).
  record NestExported
    path: string
    parts: integer
    media: integer
    missing: {string}
    changes: {string}
  end

  --- What `paw.api.nest_promote` did (`session::promote::Promoted`): the
  --- `group` part (nil for a subproject saved per part), the
  --- subproject's `parts` (per part: the rows its clips went back to),
  --- the block's window `from` and `to` and `zero` (song beats), and the
  --- targets of the lanes that were made one (`combined`).
  record NestPromoted
    group: integer
    parts: {integer}
    from: number
    to: number
    zero: number
    combined: {string}
  end

  --- A file of a project kept in a folder (`Session::project_files`).
  record ProjectFile
    path: string
    modified: boolean
    what: string
    part: integer
    clip: integer
  end

  --- How `paw.api.project_load` and `project_recover` open a project
  --- (`OpenOpts`): devices offline. `as_path` only for `project_recover`.
  record OpenOptions
    plugins_offline: boolean
    offline: {integer}
    as_path: string
  end

  -- Devices (session/devices.rs, session/document/devices.rs) ----

  --- A kind of device installed (`devices.rs` `type_json`).
  record DeviceType
    kind: string
    name: string
    category: string
    format: string
    vendor: string
    params: {types.ParamInfo}
    id: string
    version: string
    features: {string}
  end

  --- What `paw.api.device_find` looks for: each part optional.
  record DeviceQuery
    kind: string
    format: string
    id: string
    name: string
    vendor: string
  end

  --- The owner of a chain, as a handle of `paw.chain` (`OwnerRef` in
  --- model/owner.rs): a part, `{ part = id }`.
  record ChainOwner
    part: integer
  end

  --- A node of a chain (`Node` in model/chain.rs): a device of the owner
  --- by id, or a split.
  record ChainNode
    device: integer
    split: ChainSplit
  end

  --- One path through a split (`Branch`): its nodes in series. `gain` in
  --- dB, `pan` from -1 to 1, `zone` the notes or velocities it hears.
  record ChainBranch
    id: integer
    name: string
    gain: number
    pan: number
    mute: boolean
    solo: boolean
    zone: ChainZone
    nodes: {ChainNode}
  end

  --- A range of notes or velocities, 0 to 127.
  record ChainZone
    low: integer
    high: integer
  end

  --- A macro of a split (`Macro`), 0 to 1.
  record ChainMacro
    id: integer
    name: string
    value: number
  end

  --- A source of a split that moves by itself (`Modulator`): `kind` is
  --- `lfo`, `follower`, `midi`, `random`, or a kind of an extension, and
  --- `values` the values of its kind (`rate`, `shape` of an LFO).
  record ChainModulator
    id: integer
    kind: string
    name: string
    values: types.Meta
  end

  --- What `paw.api.chain_modulator_add` takes besides the kind.
  record ModulatorOpts
    name: string
    values: types.Meta
  end

  --- A macro or a modulator that moves a parameter of a device in its
  --- split (`Link`): `depth` is a share of the range of the parameter,
  --- -1 to 1.
  record ChainLink
    source: integer
    device: integer
    param: string
    depth: number
  end

  --- The definition a linked rack follows, and what it has of its own
  --- (`Linked<RackDef>` and `RackOwn`). `values` are the keys of the
  --- values it keeps, as the file has them (`5.mix`, `7.params.ratio`).
  record ChainLinked
    record Own
      ids: {integer: integer}
      values: {string}
    end
    of: integer
    overrides: Own
  end

  --- A split of a chain (`Split`): `kind` is the name of its kind
  --- (`chain`, `layer`, `band`, `ms`, `lr`, `key`, `vel`, `select`,
  --- or a kind of an extension), `values` the values of its kind
  --- (`xover` of a band split), `mix` 0 to 1 and `gain` in dB.
  record ChainSplit
    id: integer
    kind: string
    values: types.Meta
    name: string
    mix: number
    gain: number
    branches: {ChainBranch}
    macros: {ChainMacro}
    modulators: {ChainModulator}
    links: {ChainLink}
    linked: ChainLinked
  end

  --- A device that takes its key from inside its chain (`Tap`): `from`
  --- is a node, nil for the input of the chain.
  record ChainTap
    device: integer
    from: integer
  end

  --- The chain of an owner's devices (`Chain` in model/chain.rs).
  record Chain
    root: ChainSplit
    taps: {ChainTap}
  end

  --- The meters of a chain (`ChainMeters` in session/engine.rs):
  --- `latency` of the chain in ms; `peaks`, the linear peak of each
  --- device, split and branch by its id; `time`, the nanoseconds each
  --- device ran since the engine started; `loudness`, the short-term
  --- loudness of the output of each device, split and branch in LUFS
  --- (K-weighted, over about the last 3 s; -70 is silence);
  --- `loudness_seconds`, the seconds of sound behind it (up to 3);
  --- `measured`, whether a watcher watches the part (`meter_watch_set`);
  --- `loudness_in` and `loudness_out`, the same of
  --- what goes into the chain and of what comes out.
  record ChainMeters
    latency: number
    peaks: {integer: number}
    time: {integer: integer}
    loudness: {integer: number}
    loudness_in: number
    loudness_out: number
    loudness_seconds: number
    measured: boolean
  end

  --- What a kind of split takes (`KindSpec`): the fewest and the most
  --- branches, and how many a new split gets.
  record SplitKindSpec
    min: integer
    max: integer
    first: integer
  end

  --- What `paw.api.chain_wrap` takes besides the kind (`WrapOpts`).
  record ChainWrapOptions
    branches: integer
    name: string
    values: types.Meta
  end

  --- What `paw.api.chain_branch_add` takes: `index` from 1.
  record ChainBranchOptions
    name: string
    index: integer
  end

  --- A place in a chain (`Place`): before or after a node, or in a
  --- branch at `index` (from 1; the end when nil).
  record ChainPlace
    before: integer
    after: integer
    branch: integer
    index: integer
  end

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
    zone: ChainZone
    value: number
  end

  --- A linked rack's definition, as `paw.api.rack_list` gives it.
  record RackDef
    id: integer
    name: string
    split: ChainSplit
  end

  --- What `paw.api.device_add` takes (`DeviceOpts`): `index` from 1.
  record DeviceOptions
    index: integer
    params: {string: number}
    state: string
  end

  --- A request to a device, as `paw.api.device_call` makes it.
  record DeviceCallData
    method: string
    data: string
  end

  --- A preset for `paw.api.device_load` (`PresetLoad`).
  record PresetLoad
    name: string
    state: string
    params: {string: number}
    factory: string
    call: DeviceCallData
  end

  --- A device that refused data of `device_post`.
  record DeviceRefusal
    device: integer
    error: string
  end

  --- What `plugins_add_dir` found: device kinds, and notes on the files
  --- that paw cannot use.
  record PluginDir
    kinds: {string}
    notes: {string}
  end

  -- Clips (session/document/clips.rs, session.rs clip_json) ------------------

  -- Kinds (paw-types/src/stream.rs) -------------------------------------------

  --- A stream type as `paw.api.stream_check` takes it: a stream kind and
  --- its properties, each a flag, a count, a word, or a ratio `{n, d}`.
  record StreamType
    base: string
    props: types.StreamProps
  end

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
  end

  --- A port of a producer kind, as the kernel keeps it: the base kind of
  --- its stream, and the properties that it needs or gives.
  record KindPort
    port: string
    type: string
    out: boolean
    props: types.StreamProps
  end

  --- What `paw.api.clip_render` did: the modifiers that left the stack,
  --- the notes of the clip after it, and the notes that a modifier left
  --- out.
  record Rendered
    modifiers: integer
    notes: integer
    dropped: integer
  end

  --- What `paw.api.modifier_words` gives: an entry of a stack in a few
  --- characters (`q16`) and in words (`quantize 1/16 60%`).
  --- The entries of modifier kinds of extensions that wait to run
  --- (`paw.api.modifier_jobs`): all of them, and those that did not fit in
  --- the time of a turn.
  record ModifierJobs
    waiting: integer
    stale: integer
  end

  record ModifierWords
    short: string
    long: string
  end

  --- Notes as columns of numbers, one for each note, as
  --- `paw.api.modifier_run` takes and gives them. `from` gives, for each
  --- note, the place of the note that it comes from (left out: its own).
  record ModifierColumns
    start: {number}
    length: {number}
    pitch: {number}
    velocity: {number}
    from: {number}
  end

  --- Starts and lengths, as `paw.api.notes_quantize` takes and gives
  --- them, with the offset of each note on the grid when it has its own.
  record PlacedColumns
    start: {number}
    length: {number}
    offset: {number}
  end

  --- What `paw.api.clip_add` takes (`ClipOpts`): `kind` follows from
  --- `file` when left out; `cue` keeps it off the timeline. A subproject's
  --- clip (`kind = "nest"`, or `nest` given) places the subproject `nest`
  --- and plays its mix, or one part with `play = { part = id }`;
  --- `offset` is then the beat of the subproject where it starts.
  --- `lane` puts it on the playing take of that lane of the part, which
  --- must hold clips of its kind.
  record ClipOptions
    kind: types.ClipKind
    name: string
    start: number
    length: number
    notes: {types.Note}
    file: string
    offset: number
    gain: number
    fade_in: number
    fade_out: number
    controls: {types.Control}
    meta: types.Meta
    timebase: types.Timebase
    stretch: number
    pitch: number
    stretch_mode: types.StretchMode
    source_tempo: number
    warp: {types.WarpMarker}
    formants: boolean
    comp: integer
    loop: boolean
    loop_length: number
    loop_start: number
    cue: boolean
    lane: integer
    modifiers: {types.Modifier}
    version: integer
    timeline: Timeline
    data: KindData
    media: {MediaRef}
    sound: ClipContentData
    signals: {Signal}
    nest: integer
    play: string | types.NestPart
  end

  enum Timeline
    "beats"
    "seconds"
  end

  --- A plain value that a kind serialized its data or a signal's body to
  --- (`model::KindValue`): a table of lists and maps of strings, numbers
  --- and booleans, saved as JSON. Teal cannot name a type that is a list
  --- or a map at each level, so the kind's `serialize` and `deserialize`
  --- give it its own type.
  type KindValue = any

  --- The data of a custom clip (`model::KindData`): `json` a plain value,
  --- or `text` UTF-8 text in the kind's own format.
  record KindData
    json: KindValue
    text: KindText
  end

  record KindText
    ext: string
    text: string
  end

  --- A file that a custom clip uses (`model::MediaRef`), by the kind's word.
  record MediaRef
    role: string
    path: string
    derived: boolean
  end

  --- Where a custom clip's signal goes (`model::SignalTo`): `kind` is
  --- `kernel` (with `body`, a plain value) or `osc` (`port`, `address`, `args`).
  record SignalTo
    kind: string
    body: KindValue
    port: string
    address: string
    args: {number | string | boolean}
  end

  --- A timed message of a custom clip (`model::Signal`).
  record Signal
    at: number
    lead_ms: integer
    latch: string
    to: SignalTo
  end

  --- What `paw.api.clip_custom` gives (`model::CustomContent`).
  record CustomContent
    type: string
    version: integer
    timeline: Timeline
    offset: number
    data: KindData
    media: {MediaRef}
    sound: ClipContentData
    signals: {Signal}
  end

  --- What `paw.api.clip_set_custom` takes (`session::CustomSet`).
  record CustomSet
    data: KindData
    version: integer
    timeline: Timeline
    offset: number
    media: {MediaRef}
    sound: ClipContentData
    signals: {Signal}
  end

  enum AudioEditKind
    "reverse"
    "gain"
    "pencil"
  end

  --- An edit of an audio clip's sound (`edits::AudioEdit`), in seconds of
  --- its sound: `gain` with `from`, `to`, `db`; `pencil` with `at`,
  --- `channel` (0 or 1, both when nil) and `values`.
  record AudioEdit
    kind: AudioEditKind
    from: number
    to: number
    db: number
    at: number
    channel: integer
    values: {number}
  end

  --- What `clip_reverse` gives: how many edits the clip has.
  record ClipEdits
    edits: integer
  end

  --- What `clip_normalize` and `clip_glue` give: the number of the job that
  --- runs now, and the job of the same clips that the ask stopped. The same
  --- ask again gives no job.
  record ClipJobAsked
    job: integer
    stopped: integer
  end

  --- What a job on audio clips does.
  enum ClipJobKind
    "normalize"
    "glue"
  end

  --- Where the result of a job on audio clips landed: "done" in the
  --- project, or nowhere, as its clips "changed" or are "gone".
  enum ClipJobLanded
    "done"
    "changed"
    "gone"
  end

  --- What `clip_job_apply` gives: where the result landed, and for a
  --- normalize the new gain in dB, for a glue the new clip, its file and how
  --- many clips it joined, and where the file of a glue that landed nowhere
  --- went, in `unused/`.
  record ClipJobApplied
    state: ClipJobLanded
    kind: ClipJobKind
    gain: number
    id: integer
    file: string
    glued: integer
    unused: string
  end

  --- A MIDI 2.0 clip file (`clipfile`): `length` in beats; `skipped` says
  --- what the file held that a clip has no place for (`midi2_read` only).
  record Midi2Clip
    notes: {types.Note}
    controls: {types.Control}
    length: number
    skipped: {string}
  end

  -- Cues (session/cues.rs) ---------------------------------------------------

  enum Quantize
    "off"
    "1/16"
    "1/8"
    "1/4"
    "beat"
    "bar"
    "2bars"
    "4bars"
  end

  --- One part's cue for `paw.api.cue` (`CueOpts`): a `clip` of its cues,
  --- `stop`, or `timeline`.
  record Cue
    part: integer
    clip: integer
    stop: boolean
    timeline: boolean
    quantize: Quantize
    legato: boolean
    from: number
  end

  --- What a part plays and has queued (`Session::cue_state`). `queued` is
  --- a clip's id, `"stop"` or `"timeline"`, on the beat `at`.
  record CueState
    part: integer
    since: number
    clip: integer
    phase: number
    length: number
    stopped: boolean
    queued: integer | string
    at: number
  end

  -- Automation (session/document/automation.rs) ------------------------------

  --- One of the states of a state lane (`model::LaneState`).
  record LaneState
    name: string
    state: string
    params: {string: number}
    call: DeviceCallData
    program: integer
    bank: integer
  end

  --- What `paw.api.lane_add` takes (`LaneOpts`): `node` is the macro of a
  --- `macro` lane or the send node of a `send` lane, whose `param` is
  --- `level` (the default) or `mute`. In place of `target`, `to` names the
  --- end of the wire of the lane: `{ node = id, param = key }`, or
  --- `{ node = id, port = "state" }`.
  record LaneOptions
    target: types.LaneTarget
    to: types.WireEnd
    name: string
    device: integer
    param: string
    node: integer
    enabled: boolean
    points: {LanePoint}
    states: {LaneState}
  end

  --- An automation point: `{ beat, value }`.
  type LanePoint = {number, number}

  enum LaneShape
    "linear"
    "hold"
    "smooth"
  end

  --- The shape of the stretch that leaves the point at `beat`
  --- (`model::Segment`); `tension` -1 to 1.
  record LaneSegment
    beat: number
    shape: LaneShape
    tension: number
  end

  -- Tempo (tempo_api.rs) --------------------------------------------------------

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
  --- or meter, in its own beats, as the window inside it counts it, for
  --- the block `clip` it was entered through. The methods are the
  --- `paw.api.nest_tempo_*` functions of its map (bars from 0), and
  --- `song_beat` and `nest_beat` convert between its beats and the song's.
  record NestTime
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

  --- `paw.api.pending()` and `paw.api.settle()` (`Pending`): the work not
  --- done yet. `ready`: the next turn has work. `quiet`: nothing is in
  --- flight, no helper works, no plugin works or owes its state, and the
  --- engine plays nothing: only timers are left. `plugins_busy`: plugins
  --- with a thread of their own at work (a model that loads), whose result
  --- comes in a later block. `plugins_owe`: plugins that took a request (a
  --- model, a preset of their own) and show their new state only after
  --- their next blocks. `next_ms` is nil when nothing waits for the schedule clock.
  --- `in_flight` has the work of other threads and processes by kind
  --- (`bakes`, `hashes`, `loads`, `renders`, `takes`, `preview`,
  --- `measures`); a kind with none is left out.
  record Pending
    ready: boolean
    quiet: boolean
    next_ms: number
    in_flight: {string: integer}
    timers_due: integer
    timers: integer
    bakes_waiting: integer
    files: integer
    midi: integer
    helpers: integer
    helpers_busy: integer
    plugins_busy: integer
    plugins_owe: integer
    missed_wakes: integer
  end

  --- `paw.api.log_files()` (`Files`, logging/mod.rs): the paths of
  --- `paw.log` of this run (`current`), of the run before (`previous`)
  --- and of `stderr.log` (`stderr`). Each is nil in a run with no log file.
  record LogFiles
    current: string
    previous: string
    stderr: string
  end

  -- The transport and the engine (session/midi_in.rs, session/engine.rs) ------

  --- What a window shows of the song (`ViewRange`, stretched.rs): the
  --- beats from `from` up to `to`, and the parts shown (all when nil).
  record ViewRange
    from: number
    to: number
    parts: {integer}
  end

  --- The process times of the audio blocks, in milliseconds (`BlockTimes`).
  record BlockStats
    count: integer
    mean: number
    max: number
    p50: number
    p99: number
    p999: number
    budget: number
  end

  --- The audio device that went away and is waited for.
  record AudioLost
    device: string
    auto: boolean
  end

  --- `paw.api.engine_get()` (`EngineView`): latencies in
  --- milliseconds.
  record EngineInfo
    backend: string
    device: string
    sample_rate: integer
    device_id: string
    input_device_id: string
    buffer_size: integer
    cpu: number
    block: integer
    xruns: integer
    input_device: string
    input_channels: integer
    input_latency: number
    output_latency: number
    latency: number
    midi: boolean
    blocks: BlockStats
    leaked: integer
    threads: integer
    threads_wanted: integer
    device_sleep: boolean
    device_runs: integer
    device_sleeps: integer
    loudness_frames: integer
    engine_rests: integer
    shared_groups: integer
    late_blocks: integer
    midi_dropped: integer
    record_dropped: integer
    devices_stopped: integer
    audio_files: integer
    lost: AudioLost
  end

  --- What the null backend takes as input: a sine, or with `loopback` its
  --- own output one block later.
  record TestInput
    frequency: number
    level: number
    channels: integer
    loopback: boolean
  end

  --- What `paw.api.engine_restart` takes (`EngineOpts`).
  record EngineOptions
    backend: string
    sample_rate: integer
    buffer_size: integer
    input: boolean
    output_device: string
    input_device: string
    test_input: TestInput
    test_midi: {string}
    midi: boolean
  end

  --- An audio device the system offers.
  record AudioDevice
    name: string
    id: string
    channels: integer
    sample_rate: integer
    min_block: integer
    max_block: integer
  end

  --- `paw.api.audio_devices()` (`Session::audio_devices`).
  record AudioDevices
    backend: string
    outputs: {AudioDevice}
    inputs: {AudioDevice}
    output: string
    input: string
    output_id: string
    input_id: string
    buffer_size: integer
    backends: {string}
    sample_rate: integer
    rates: {integer}
  end

  --- What `paw.api.audio_use` takes (`AudioUseOpts`).
  record AudioUseOptions
    output: string
    input: string
    buffer: integer
    backend: string
    rate: integer
  end

  --- What `paw.api.audio_watch` takes: `period` in milliseconds.
  record AudioWatchOptions
    auto: boolean
    period: number
  end

  --- What `paw.api.audio_test_device` takes.
  record TestDeviceOptions
    present: boolean
    fail_after: integer
    back_after: integer
  end

  --- A MIDI port (`midi_inputs`, `midi_outputs`); `own` for a port of paw's.
  record MidiPort
    id: string
    name: string
    open: boolean
    own: boolean
  end

  enum PreviewState
    "loading"
    "playing"
    "ended"
    "failed"
  end

  --- `paw.api.preview_get()` (`Session::preview_view`): times in seconds,
  --- `outline` the loudest sample of each of 256 stretches of the file.
  record Preview
    file: string
    level: number
    state: PreviewState
    error: string
    position: number
    length: number
    outline: {number}
  end

  -- Undo (session/undo.rs, session/document/undo_tree.rs) ------------------------

  --- One state of the undo tree.
  record UndoState
    id: integer
    parent: integer
    children: {integer}
    redo: integer
    time: number
    label: string
    keys: string
    name: string
    keep: boolean
    current: boolean
    saved: boolean
  end

  --- `paw.api.undo_tree()` (`Document::undo_tree`).
  record UndoTree
    current: integer
    root: integer
    saved: integer
    limit: integer
    pending: boolean
    states: {UndoState}
    bytes: integer
    byte_limit: integer
  end

  --- `paw.api.undo_file_open()` (`Session::undo_file_open`): how many states
  --- came back from the undo file, or `stale` when it is for other files.
  record UndoFileOpen
    states: integer
    stale: boolean
  end

  --- How many of a kind of thing a diff added, removed and changed.
  record DiffCount
    added: integer
    removed: integer
    changed: integer
  end

  --- `paw.api.undo_diff()` (`undo::diff`): `items` are lines that say what
  --- changed, `project` the fields of the project that did.
  record UndoDiff
    parts: DiffCount
    devices: DiffCount
    clips: DiffCount
    notes: DiffCount
    lanes: DiffCount
    project: {string}
    items: {string}
    same: boolean
    from: integer
    to: integer
  end

  --- What `paw.api.undo_adjust()` found (`undo::AdjustStatus`): `ready`,
  --- the project is as it was before the last step; `old`, the current
  --- state has later ones; `other`, the current step is not the command's;
  --- `kept`, the step was saved or named and cannot change.
  enum AdjustStatus
    "ready"
    "old"
    "other"
    "kept"
  end

  --- `paw.api.undo_adjust()`: whether the last step can be made again, and
  --- the name that the current step had.
  record UndoAdjust
    status: AdjustStatus
    label: string
  end

  --- A checkpoint on disk; `state` only from `checkpoint_write`.
  record Checkpoint
    file: string
    name: string
    time: number
    state: integer
  end

  --- A device as a project file holds it (`model::DeviceInst`).
  record DeviceData
    id: integer
    kind: string
    bypass: boolean
    params: {string: number}
    state: string
    meta: types.Meta
    loaded: integer
    name: string
    offline: boolean
    sidechain: integer
    sidechain_pre: boolean
    outputs: {string: integer}
    param_ids: {string: string}
    files: {string: string}
  end

  --- What a clip holds, as a project file has it (`model::ClipContent`).
  record ClipContentData
    kind: types.ClipKind
    notes: {types.Note}
    controls: {types.Control}
    file: string
    offset: number
    gain: number
    edits: {AudioEdit}
    nest: integer
    play: string | types.NestPart
  end

  --- A clip as a project file holds it (`model::Clip`).
  record ClipData
    id: integer
    name: string
    start: number
    length: number
    muted: boolean
    content: ClipContentData
    fade_in: number
    fade_out: number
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
    shapes: {LaneSegment}
    states: {LaneState}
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
    devices: {DeviceData}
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
    tempo: NestTempo
    meter: NestMeter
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

  -- Media and renders (session/media.rs, session/render.rs) -------------------

  --- A file the project's clips play (`Session::media_list`).
  record MediaFile
    path: string
    missing: boolean
    inside: boolean
    on_disk: boolean
    --- `b3:` and the BLAKE3 hash of its bytes; nil until paw has read it.
    hash: string
    --- Its size in bytes; nil until paw has read it.
    size: integer
  end

  --- What `media_search` and `media_relink` did: files found, the paths
  --- still missing, and (relink) how many clips now play the new file.
  record MediaFound
    found: integer
    missing: {string}
    clips: integer
  end

  --- What `media_collect` did: files copied into `dir`, files that play a
  --- copy of the same bytes already there, files missing.
  record MediaCollected
    copied: integer
    same: integer
    missing: {string}
    dir: string
  end

  -- Bakes (bake/, session/stretching.rs) ----------------------------------------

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

  --- One bake of `bakes_list` (`BakeRow`, session/stretching.rs).
  --- `progress` is 0 to 1, `error` says why it failed, and `key` is the
  --- key of its job (`bake_key`), nil until paw has read its file.
  --- `kept` is true when the result was found in the bake cache, and
  --- `stale` when the kept result was made from other bytes of its file.
  record Bake
    what: string
    state: BakeState
    why: BakeWhy
    progress: number
    error: string
    key: string
    kept: boolean
    stale: boolean
  end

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
    edits: {AudioEdit}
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

  --- A format a render can write (`render::formats_json`): `why` says what
  --- one that is not `available` needs.
  record RenderFormat
    name: string
    extensions: {string}
    bits: {integer}
    lossy: boolean
    available: boolean
    why: string
  end

  --- What a render tags its file with, over `project.meta.tags`.
  record RenderTags
    title: string
    artist: string
    album: string
    part: string
    year: string
    genre: string
    comment: string
    cover: string
  end

  --- The point in the signal where a render listens (`render::Tap`).
  enum RenderTap
    "pre"
    "post"
    "groups"
    "master"
  end

  --- The channels of a rendered file (`render::Channels`): `auto` is one
  --- channel when the two sides are equal to the bit, else two.
  enum RenderChannels
    "stereo"
    "mono"
    "auto"
  end

  --- What `paw.api.render` and `render_start` take (`RenderOpts`): `start`
  --- and `end` in beats, `tail` and `settle` in seconds.
  record RenderOptions
    start: number
    ["end"]: number
    tail: number
    sample_rate: integer
    bits: integer
    parts: {integer}
    freeze: integer
    block: integer
    through: {integer}
    dither: boolean
    normalize: number
    loudness: number
    gain: number
    channels: RenderChannels
    tap: RenderTap
    master: boolean
    threads: integer
    sleep: boolean
    quality: string
    bitrate: integer
    ffmpeg: string
    tags: RenderTags
    settle: number
  end

  --- What a render wrote (`render.rs`): `gain` in dB, `loudness` in LUFS,
  --- `elapsed` and `processing` in milliseconds; `left_out` names devices
  --- that stopped during it, and modifiers that it played unchanged;
  --- `silenced` holds the devices that the engine silenced during it.
  record RenderResult
    path: string
    frames: integer
    seconds: number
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
    silenced: {RenderSilenced}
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

  enum RenderStage
    "rendering"
    "encoding"
  end

  --- The render that runs (`Session::render_status`).
  record RenderStatus
    path: string
    fraction: number
    seconds: number
    cancelling: boolean
    stage: RenderStage
  end

  -- Measuring (measure/) -------------------------------------------------------------

  --- What `paw.api.measure` takes (`MeasureOpts`): `start` and `end` in
  --- beats, `tail` in seconds; `part` measures that part's share, `file`
  --- a sound file instead of the project.
  record MeasureOptions
    start: number
    ["end"]: number
    tail: number
    sample_rate: integer
    part: integer
    file: string
  end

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

  --- The peak of one part's output in a measurement (`PartPeak`).
  record PartPeak
    id: integer
    peak: number
    peak_at: number
    over_at: number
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

  --- Where a measurement is (`measure_poll`): `result` or `error` once `done`.
  record MeasureStatus
    done: boolean
    progress: number
    elapsed: number
    result: Measurement
    error: string
  end

  -- Lua devices (luadev_api.rs) ------------------------------------------------------

  --- A device script found: `active` false for one hidden by a script of
  --- the same name in a directory of a higher rank.
  record LuaDeviceScript
    kind: string
    path: string
    name: string
    category: string
    error: string
    active: boolean
  end

  --- A device script that did not load.
  record LuaDeviceError
    kind: string
    path: string
    error: string
  end

  --- What `lua_devices_add` and `lua_devices_rescan` found: kinds added
  --- and changed, and the scripts that did not load.
  record LuaDeviceScan
    added: {string}
    changed: {string}
    errors: {LuaDeviceError}
  end

  -- Files, processes, the kernel (fs_api.rs, io/, api/) ---------------------

  enum FileKind
    "file"
    "dir"
    "link"
  end

  --- `paw.api.fs_stat(path)`: `dir` whether a link leads to a directory,
  --- `mtime` in seconds since 1970.
  record FileStat
    kind: FileKind
    dir: boolean
    size: number
    mtime: number
  end

  --- The format a sound file's header says (`fs_sound`).
  record SoundFormat
    rate: integer
    channels: integer
    seconds: number
  end

  --- What a build of paw has (`build`): its Lua and the features that
  --- the `needs` of a manifest names.
  record Build
    vm: string
    features: {string}
  end

  --- The space of a disk, in bytes (`fs_space`).
  record DiskSpace
    free: number
    total: number
  end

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
    scope: {SavedScope}
    --- The window's folds (paw/folds.tl) and its fold level: only in the
    --- screen a project keeps.
    folds: {SavedFold}
    foldlevel: integer
    --- The window's vertical zoom (paw/vzoom.tl): only in the screen a
    --- project keeps.
    vzoom: SavedVZoom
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
  --- number of its controller and its rows.
  record SavedEditorLane
    kind: string
    number: integer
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

  --- A window's vertical zoom as the project's screen keeps it: rows
  --- per part, `parts` (`{ part, rows }` each), rows per automation
  --- lane and rows per key of the piano roll.
  record SavedVZoom
    part_rows: integer
    parts: {SavedPartRows}
    lane_rows: integer
    key_rows: integer
  end

  --- The rows of one part in a saved vertical zoom.
  record SavedPartRows
    part: integer
    rows: integer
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

  --- A level of a window's scope stack as the project's screen keeps it.
  record SavedScope
    kind: string
    id: integer
    parts: {integer}
    from: number
    to: number
    name: string
    clip: integer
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
    scopes: {{SavedScope}}
    --- The workspaces that `:workspace.save!` keeps, by name, and the
    --- one that the project opens in.
    workspaces: {string: SavedLayout}
    workspace: string
    tab: integer
    tabs: {SavedTab}
  end

  --- An entry of `read_dir`: `mtime` in seconds since 1970.
  record DirEntry
    name: string
    is_dir: boolean
    mtime: number
  end

  --- The levels of a sound file (`ext_api::sound_envelope`), as linear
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

  --- What `paw.api.proc_spawn` takes (`SpawnOpts`).
  record SpawnOptions
    env: {string: string}
    cwd: string
    log: string
    pipe: boolean
    --- The program runs until something stops it, so paw does not wait for it.
    until_stopped: boolean
  end

  --- `paw.api.proc_status(id)`: `code` nil while it runs or when a
  --- signal ended it.
  record ProcStatus
    running: boolean
    code: integer
    pid: integer
  end

  --- `paw.api.env()`: where paw keeps its files, and how it runs.
  record Env
    config_dir: string
    runtime_dir: string
    clean: boolean
    scripted: boolean
    data_dir: string
    state_dir: string
    pid: integer
    argv: {string}
    teal_types: string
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
  --- false to clear, nil to keep.
  record CellStyle
    fg: Colour
    bg: Colour
    bold: boolean
    dim: boolean
    italic: boolean
    underline: boolean
    reverse: boolean
    strike: boolean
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
  --- shown in pixels there.
  record Caps
    graphics: boolean
    pixels: boolean
    cell: Size
    pixel_mouse: boolean
    fg: string
    bg: string
    under: boolean
  end

  --- What `ui_frames` counts: whole frames, frames of the live parts, and
  --- of those the ones that changed no cell.
  record FrameCounts
    full: integer
    live: integer
    unchanged: integer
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

  --- An axis of a plane of a scene (`paw_scene::Axis`).
  record SceneAxis
    domain: string
    from: number
    per: number
  end

  record ScenePlane
    x: SceneAxis
    y: SceneAxis
  end

  --- A hit region's action (`paw.roles`): its `kind` names the view's
  --- gesture for it, `view.gestures[kind]`. A view's own kind of hit adds
  --- what that gesture needs (`record FaderHit is types.Hit`).
  interface Hit
    kind: string
  end

  --- What `scene_open` takes (`scene.rs` `OpenOpts`). `props` is what the
  --- role shows (runtime/types/paw/role_props.d.tl, from the props that
  --- the window reads); `hit` comes back as it was in `scene_hit`.
  record SceneOpenOptions
    role: string
    props: role_props.Props
    hit: Hit
    bind: string
    key: string
    clip: Rect
    plane: ScenePlane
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
    hit: Hit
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
