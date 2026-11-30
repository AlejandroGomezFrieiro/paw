# Editors in three places: a paw view, a tool view, an outside program

Status: design only, for the owner's approval. Nothing is built.
Date: 2026-11-30. Proposed ADR: 0087 (an editor has a placement: view, tool or program).

## 1. Summary and recommendation

The owner asked on 2026-11-30 for editors outside paw's own views. A
subject can open in an independent terminal tool (notation, utau) or in
an outside program with its own window (a wave editor, Blender). The
note keeps five concerns apart and gives each one a home:

| Concern | What it is | Where it lives |
| --- | --- | --- |
| Subject | The clip, the take or the lanes that the user edits | Kernel (`Clip`, `ClipTakes`, lanes). paw owns it. |
| Editor | One entry of `paw.editor`, with a placement | Runtime registry (`paw.editor`, Teal) |
| Exchange | The format that both sides speak | Runtime registry `paw.editor.formats`, encoders in the kernel or in an extension |
| Session | Open, watch, return, cancel | Runtime (`paw.editor.sessions`) on kernel services: helper, sandbox, file watch, takes |
| Trust | The permit, the scratch `HOME`, the network | Kernel, the permits and sandbox of ADR 0029 (bundle OP) |

The main decisions:

1. `paw.editor.define(name, spec)` takes a spec table with a `placement`:
   `"view"`, `"tool"` or `"program"`. One registry holds the editors of all
   three placements. Each clip kind has one default editor.
2. A **tool view** is a Lua host view. The tool sends scene nodes, and the
   host writes them into its buffer as cells, roles and pictures. So the
   terminal and the graphical window show the same scene. No terminal runs
   inside the terminal. Keys go through paw's keymap and the key rule.
   The subject stays in paw. The tool asks for edits, and paw applies them.
3. An **outside program** gets a copy of the subject in a file in the
   cache. paw watches the file. Each save of the program is one
   **return**. A return lands as a take of the clip with an **edit
   stamp** (the editor, its version), in one undo step. A return never
   writes over content that the user changed in paw.
4. Trust reuses ADR 0029 for both new placements: one permit for each
   program in the user's state folder, a scratch `HOME`, no network
   unless declared, and nothing starts when a project opens.
5. B7 builds the spec, the registry, the default and the placement
   `view`. TASK-477 builds the tool host. TASK-478 builds the sessions of
   outside programs.

## 2. The subject

The subject is what an editor edits. paw owns it, and lanes are the truth
(ADR 0019). An editor never owns the data of a source lane.

- A **clip subject** is one clip and the take that it plays. A subject
  can also name another take of the clip (`take = n`).
- A **lanes subject** is one or more lanes of parts over a span of time.
  A score of four parts is one lanes subject. It comes with bundle LA,
  when lanes exist. Until then, a lanes subject is the clips of the
  selected parts.

`paw.editor.current(kind)` gives the subject of the focused editor:
`{ editor, owner, lane, clip, take, cursor, selection }` (B7, with
`editor` and `take` added to the shape of TASK-177). For a tool view, the
tool reports `cursor` and `selection`, so Ex ranges, diagnostics and the
quickfix list work on a tool view as on the roll.

## 3. The editor and its placement

### 3.1 `paw.editor.define(name, spec)`

| Field | Placement | Value |
| --- | --- | --- |
| `kinds` | all | The clip kinds that the editor edits: `{ "midi" }`. |
| `subject` | all | `"clip"` (default) or `"lanes"`. |
| `placement` | all | `"view"`, `"tool"` or `"program"`. |
| `title` | all | The name in the picker of editors and in `K`. |
| `default` | all | `true`: the default editor of its kinds. The user option `paw.opt.editors` (a table kind to name) wins over it. |
| `view` | view | The name of a view of `paw.ui.view`. |
| `open(subject, win)` | view | Optional. Puts the subject in the window instance. |
| `program` | tool, program | A `ProgramSpec` (3.2). |
| `exchange` | program | The name of a format of `paw.editor.formats` (see "The exchange"). |
| `live` | tool | The version of the tool protocol (5.2). Today 1. |
| `returns` | program | `"take"`. The only value now. The field keeps the place for a later `"lane"`. |

`define` checks each field, refuses an unknown field, and names the field
in its error, as `paw.producers.define` does. A name is unique in the
registry. A second `default = true` for one kind is an error that names
both editors.

### 3.2 `ProgramSpec`

| Field | Value |
| --- | --- |
| `name` | The program name that `K` and the permit question show: `"audacity"`. |
| `argv` | The command: `{ "audacity", "{file}" }`. `{file}`, `{socket}` and `{dir}` are filled in by paw. paw finds the first word on `PATH` or takes an absolute path. |
| `version` | A command that prints the version (`{ "audacity", "--version" }`), or a function of the extension that gives it. |
| `install` | One line for `K` when the program is missing: `"Install the package audacity."` |
| `network` | `false` by default. `true` only when the extension declares it, and the permit question says so. |

### 3.3 The open of an editor

- `Enter` on a clip opens the default editor of its kind (ADR 0049).
- `:editor [name]` opens a named editor. With no name, it opens a picker
  of the editors of the kind under the cursor. The picker marks the
  default and each editor whose program is missing.
- `K` on a clip names its editors and the sessions that are open on it.
- An editor of placement `view` or `tool` opens in the window, as the roll
  does. An editor of placement `program` starts a session (see "The session") and
  the window does not change.

## 4. The exchange

An outside program reads and writes files. A tool view speaks the live
channel of the tool view. `paw.editor.formats.define(name, spec)` adds a file
format:

| Field | Value |
| --- | --- |
| `ext` | The file extension: `"wav"`. |
| `kinds` | The clip kinds that it can carry. |
| `encode(subject, dir)` | Writes the subject into `dir` and gives the main file. |
| `decode(file, subject)` | Reads the file and gives a `ClipContent` of the clip kind, or an error with a reason. |

Built-in formats: `midi` (a standard MIDI file of one clip), `midi2` (the
`.midi2` clip file of the project folder) and `wav` (32-bit float, the
span that the clip plays). An extension adds its own: notation adds
`musicxml`, utau adds `ustx`. When the stream type of a decoded content
differs from the lane (for example mono and stereo), a converter of TY
(ADR 0028) runs, or paw refuses the return and names the property.

## 5. The tool view

### 5.1 How paw shows a tool

The host is one Lua view, `paw.editor.tool`, with window instances. Each
window instance holds a frame of the tool: a tree of `paw-scene` nodes.
On each draw, the host writes the frame into its buffer:

- a `run` and a `fill` become cells (`buf:text`, `buf:fill`),
- a `role` becomes a mark with its props and its cells (`buf:mark`),
- a `plane` becomes `buf:plane`, and a `picture` a picture of the buffer.

The kernel then records the scene of the host view as for any other view.
The terminal shows the cells, and the graphical window paints the roles.
`tests/scene_parity.lua` covers the host as any view. A tool must give
cells for each role, because the terminal comes first. The host refuses
a role with no cells, and shows its rectangle empty.

The kernel never waits for a tool. A key sends an action, and the host
draws the last frame until the next frame comes. The host marks a frame
that is older than the last key with a dim status chip `…`.

### 5.2 The protocol of a tool

The extension starts the tool with `paw.api.proc_spawn` in the sandbox (see
"Trust"), and listens with `paw.api.sock_listen`, as utau does today.
The frames are length-prefixed JSON. The node shape is the shape of
`scene.patch` in `docs/reference/protocol.md`, so a tool in Rust can use
the crate `paw-scene` (it has no dependency on paw).

paw to the tool:

| Message | Fields |
| --- | --- |
| `hello` | `version`, `theme`, `cell` |
| `subject.put` | `id`, `kind`, `content` (the JSON of `ClipContent`, as the kernel keeps it) |
| `subject.patch` | `id`, `patch`, `restored` (true after undo, redo or an open) |
| `window.open`, `window.area`, `window.close` | `win`, `subject`, `w`, `h` |
| `act` | `win`, `action`, `count`, `operator` (the operator that waits for a motion, or nil) |
| `pointer` | `win`, the fields of `scene.input` |
| `describe` | `win`: the answer is the text of `K` |

The tool to paw:

| Message | Fields |
| --- | --- |
| `hello` | `name`, `version`, `actions` (5.3), `kinds` |
| `frame` | `win`, and `set`, `drop`, `root`, `size`, `cursor` as in `scene.patch` |
| `state` | `win`, `cursor`, `selection` (ids of notes or a span), `status` |
| `edit` | `subject`, `patch`, `label`: paw applies it as one undo step and shows `label` |
| `range` | `win`, `from`, `to`: the answer to a motion after an operator |
| `text` | `win`, `text`: the answer to `describe` |

An `edit` goes through `paw.api` as any edit of an extension. So the lock
of a derived take (ADR 0082) refuses it, and paw sends the error back to
the tool and shows it.

### 5.3 Keys of a tool

The tool declares its actions in `hello`. Each action has a `name`, a
`role`, its `keys` and a `desc`. The role is one of the key rule:
`motion`, `main`, `second`, `time`, `describe`, `cancel`, or `local`.
paw maps the keys in the scope `tool.<editor>` with `paw.keymap`:

- A `local` key goes under `<localleader>`.
- `K` always sends `describe`. `Esc` keeps its meaning of the key rule.
- An operator of paw (`d`, `y`, `>`, `gc`) waits for a motion. paw sends
  the motion with `operator` set, the tool answers `range`, and paw
  applies the operator to the subject in the kernel.
- At `hello`, paw checks the keys with `paw.keyrule`. A key that breaks
  the rule is not mapped, and `:checkhealth` names it with its action.

### 5.4 Life of a tool

- One process for each editor, for all its windows. It starts at the
  first open of the editor in a session of paw, and stops with paw.
- A tool that stops or crashes leaves the window with its last frame and
  a line: "notation stopped: `:editor.restart`". The data is safe in paw.
- A missing program: `Enter` opens the next editor of the kind (the roll
  for `midi`) with a message, and `K` gives the `install` line.

## 6. The session of an outside program

A session is runtime state. It is not project data and it is not saved.
`:editors` lists the sessions: subject, program, state, returns.

1. **Open.** paw checks the permit (see "Trust"). It encodes the subject
   into a new folder `$XDG_CACHE_HOME/paw/editors/<session>/` and keeps
   the hash of the content (the base). It starts the program in the
   sandbox with the file.
2. **Watch.** The kernel watches the session folder. A write that closes
   the main file, with a hash that differs from the last one, is a return.
3. **Return.** paw decodes the file. In one undo step, paw adds a take of
   the clip, makes it play, and gives it an edit stamp. The message says
   "audacity: take 3 of Bass". Later returns of the session replace the
   content of that take, each in one undo step.
4. **Cancel.** `:editor.cancel` (or `d` on a row of `:editors`) stops the
   watch and ends the program. The returns stay, because each one is an
   undo step.

**What paw allows while a session is open.** Each edit is allowed. The
arrange view marks the clip with a chip of the program. A move, a trim,
a copy and a take step keep the session on the same clip id.

**When both sides changed the subject.** A return never writes over
content that paw changed. If the take of the session changed in paw
after the last return, the return lands as a new take, and the message
names both takes. If the clip is gone, paw refuses the return, keeps the
file in the session folder, and `:editors` shows "the clip is gone".

**The quit of paw.** `:q` with an open session asks as for a buffer that
is not saved. paw does not stop the program, so the user loses no work in
it. The session ends, and the next start of paw does not read the folder.

**The edit stamp.** A return is a source take, not a derived take. So it
does not use the provenance of ADR 0082, which locks a take and marks it
stale.

`ClipTake` gets `stamp: Option<EditStamp>`, with `editor`,
`program`, `version` and `base` (the name of the take that was exported).
`take.json` saves it. `paw.takes.stamp(clip, n)` reads it, and `K` on the
take shows "edited in audacity 3.4.2 from take 1". A take with a stamp is
an ordinary source take: the user can edit it in paw.

## 7. Trust

Both new placements start an outside program, so both obey ADR 0029:

- The first start of each program in a project asks one time. The
  `Permit` (project id, program path, hash of the program) is kept in
  `$XDG_STATE_HOME/paw/permits.json`, not in the project.
- The program runs with a scratch `HOME` and the working folder of the
  session. It has no network unless `network = true`, and the question
  then says so.
- An open of a project starts no tool and no program. A window of a tool
  view in `screen.json` shows the last frame from the cache, dim, with
  the line "press a key to start notation". The first key in the window
  starts the tool.
- A missing program keeps the data. `K` names the program and gives the
  `install` line. The subject plays as before.

Tests use a stub tool and a stub program from the repository, a scratch
`HOME` and a permit from the scratch state folder (plan V2.16 P8).

## 8. The contract for an extension that adds an editor

An extension that adds an editor must:

1. Define the editor with `paw.editor.define` and, for placement
   `program`, use a format of `paw.editor.formats` or define its own.
2. Keep its own data in `meta` of the clip or the part. It never writes
   the content of a source lane outside `paw.api`.
3. Give a `ProgramSpec` with `install` for each outside program.
4. Name the editor, its keys and its commands in its README.
5. For a tool: declare each action with a role of the key rule, give
   cells for each role, and answer `describe`.
6. Open with no tool and no program: the project plays without them.

## 9. Worked examples

**Notation as a tool view.** The notation tool (TASK-474) runs alone in a
terminal with its own front end. In paw, the extension defines `score`
with `placement = "tool"`, `kinds = { "midi" }`, `subject = "lanes"`,
and `program.argv = { "paw-notation", "--paw", "{socket}" }`. paw sends
the MIDI of the lanes, and the tool sends its engraved page as runs,
glyph pictures and `note` roles. A sharpen is `main` (`+`), so paw maps
it, the tool answers with an `edit` of the pitch, and paw makes the
undo step. The tool also adds the format `musicxml` for `:export`.

**utau as a tool view.** The vocal editor moves to the engine process
(ADR 0007, TASK-135). It defines `vocal` with `placement = "tool"`,
`kinds = { "midi" }` for clips with lyrics. The tool draws notes,
phonemes and curves. The per-note controls stay on the source notes
(ADR 0019), so an `edit` of a phoneme is a patch of the note's data. The
current `:utau.openutau` becomes an editor `openutau` with
`placement = "program"` and `exchange = "ustx"`, so its return lands as
a take with a stamp, in place of `:utau.import`.

**An audio clip in an outside wave editor.** A user config defines
`audacity` with `placement = "program"`, `kinds = { "audio" }`,
`exchange = "wav"`. `:editor audacity` on a clip asks for the permit,
writes the span of the clip as WAV, and starts Audacity. Each save in
Audacity is a return. paw copies the file into `media/` through the
own-writes seam (ADR 0045), and the new take names it with offset 0.

**A video lane in an outside program.** The video extension (VD,
TASK-320) defines `blender` with `placement = "program"`,
`kinds = { "video" }` and its own format `blend`. `encode` writes the
video and the `.blend` of the take if it has one. The program renders
to a declared output file. `decode` gives a video content that names
the rendered file and the `.blend`, both copied into `media/`. The
content shape is the business of the video clip kind.

## 10. What each ticket builds

| Ticket | Builds |
| --- | --- |
| B7 (TASK-177) | `paw.editor.define(name, spec)` with all fields of 3.1 and 3.2 checked, the registry, one default for each kind, `paw.opt.editors`, `paw.editor.list(kind)`, `paw.editor.current(kind)`, `:editor` and its picker, the placement `view`. The roll is the default of `midi`. An open of a `tool` or `program` editor gives the message "this paw cannot host a tool view yet" (or "an outside program"). |
| TASK-477 | The tool host view, the protocol of 5.2, the keys of 5.3, the life of 5.4, the start on a key after an open, a stub tool. |
| TASK-478 | `paw.editor.formats` with `midi`, `midi2` and `wav`, the sessions of an outside program, `:editors`, `EditStamp` on `ClipTake`, the stub program. It depends on OP (TASK-319) for the sandbox and the permits. |

## 11. Alternatives that this design rejects

- **A terminal inside the terminal** (a pseudo-terminal that shows the
  tool's own screen). The graphical window gets nothing, the keys of the
  tool obey no rule of paw, and Ex ranges cannot read the subject.
- **The tool sends only cells.** The graphical window then loses roles,
  planes and pictures. Cells stay required inside each role.
- **The tool owns the data** (it writes its own file in the project). A
  project then does not open and play without the tool (rule 4).
- **A return replaces the content of the clip.** A bad save of the
  program then destroys the user's work. A take keeps the old content.
- **A lock on the subject while a program is open.** A session in
  Blender can last hours, and the user cannot work on the clip.
- **The provenance of ADR 0082 on a return.** It locks the take and
  marks it stale after each edit of the source. A return is a source.
- **A session as a bake job of OP.** A bake is a batch with progress. A
  session waits for the user. The design reuses the sandbox and permits
  of OP, not its queue.
- **`define(clip_kind, view, impl)`, three registries for three
  placements.** The picker of editors and the default need one list,
  and a positional signature cannot carry a `ProgramSpec`.

## 12. Questions for the owner

1. Permit scope for a tool that an installed extension ships: one
   question for each project (ADR 0029), or one for each user?
   Recommendation: for each user when the program is in the store path
   of the extension's own package, else for each project.
2. A scratch `HOME` hides the user's settings of an outside program
   (Blender extensions). Recommendation: scratch by default, and a choice
   "use my settings" in the permit question, kept in the permit.
3. Later returns of one session: replace the content of the session's
   take (this design), or add a take for each save? Recommendation:
   replace. A take for each save fills the take list fast.
4. A tool view after an open: start on the first key in its window (this
   design), or start at once when the user has a permit?
   Recommendation: the first key, to keep ADR 0029 exact.
