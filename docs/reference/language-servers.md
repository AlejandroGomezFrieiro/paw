# Language servers and diagnostics

<!-- tags: lsp language-servers -->

A language server reads a part of the project and reports problems in it, e.g., a parallel fifth, a fader that clips, a master louder than the delivery target, or a render without dither. The Lua modules are `paw.lsp` and `paw.diagnostic`, which follow `vim.lsp` and `vim.diagnostic` in Neovim. For the design, see [About language servers](../explanation/about-language-servers.md), and for the steps to write a server, see [How to write a language server](../how-to/write-a-language-server.md).

## What a server gives

| Feature | Where it goes |
| --- | --- |
| diagnostics | the views, `:diagnostics`, the status line |
| fixes and actions | `<Space>la`, one undo step for each |
| hover | `gK` |
| chords and keys | `paw.harmony` (see [Harmony](harmony.md)) |
| suggestions | `paw.complete`, as a source (see [Completion](completion.md)) |
| labels (annotations) | next to the thing that they name, e.g., a loudness value on a mixer strip |

## How diagnostics show

The terminal shows diagnostics first, and the graphical window shows the same diagnostics.

| Subject of the diagnostic | Terminal | Graphical window |
| --- | --- | --- |
| notes | a line under the notes in the piano roll, in the color of the severity, the message after the last note, a mark on the ruler | an outline around the notes, the message in the hint line |
| a clip, or the notes or a controller of a clip | a sign of the worst severity at the end of the clip in the arrange view, when the clip is 3 cells wide or more | the same |
| a part | a sign before the name in the part header, and at the end of the name on the mixer strip | the same |
| a device or a parameter | a sign and the message after the device name in the devices view, a sign before the parameter name | the same |
| a part of the song | a mark on the ruler of the arrange view | the same |
| a render | a line under Renders in `:diagnostics`, with fixes that render again | the same |

The severity colors are red (error), amber (warning), blue (information) and gray (hint). The status line counts the diagnostics (`E1 W2`) of the clip in the piano roll, or of the project when no clip is open, and a label of a server on a part shows on the peak row of the mixer strip.

## Keys and commands

| Keys, command | Effect |
| --- | --- |
| `)d` `(d` | Go to the next or previous diagnostic in the focused view (piano roll, arrange view, mixer, devices view). |
| `gK` | Show what is known about the thing under the cursor: diagnostics, labels, and the hover of each server. |
| `<Space>la` | Show the fixes and actions for the thing under the cursor. `Enter` applies one, as one undo step. |
| `:diagnostics` | List every diagnostic, grouped by subject, and `Enter` goes to one. `:diagnostics clip` lists only the clip in the piano roll. |
| `:lsp info`, `:lsp` | Show each server: how it runs, its subjects, its features, its last error. |
| `:lsp start`, `:lsp stop`, `:lsp restart` | Start, stop or restart a server (with a name: only that server). |
| `:lsp log` | Open the log of the servers. |

In the graphical window, Ctrl and a right click on a note opens its fixes
and "What the language servers say about it".

## Addresses

Each thing in the project has an address, which is a URI made from ids, and an address stays correct after edits. The Lua module is `paw.address` (see [The Lua interface](scripting.md) for every kind).

| Address | Thing |
| --- | --- |
| `paw://project` | the project |
| `paw://part/12` | a part (the master has the id of `paw.master`) |
| `paw://part/12/device/3` | a device |
| `paw://part/12/device/3/param/cutoff` | a parameter |
| `paw://part/12/send/5` | a send |
| `paw://clip/7` | a clip |
| `paw://clip/7/note/41` | a note |
| `paw://lane/9` | an automation lane |
| `paw://tempo` | the tempo map |
| `paw://mark/5`, `paw://region/6` | a mark, a region |
| `paw://render/<path>` | a rendered file |

Extensions can add kinds of address.

Each note has an id that paw gives when it makes the note, and the id stays with the note through each move and change. A copy of a note is a different note with its own id.

### Locations

A location is an address and, optionally, a part of the thing, written `{ uri, selector }`.

| Selector | Part |
| --- | --- |
| `{ time = { from, to } }` | a time range, in beats |
| `{ notes = { ids } }` | some notes |
| `{ pitch = { lo, hi } }` | a pitch range |
| `{ seconds = { from, to } }` | a time range in a render, in seconds |
| `{ value = x }` | a value |

### Workspace edits

A workspace edit is a list of changes. paw checks all the changes before it applies any of them, and it applies them as one undo step, and every fix and every edit that a server asks for is a workspace edit. paw refuses a fix or an edit of a clip whose modifiers change its notes, because the server saw the notes that play and the change goes to the notes as kept. The message asks you to render the modifiers first (`<Space>cA`).

| Change | Effect |
| --- | --- |
| `{ uri, set = { ... } }` | Set fields of the thing. |
| `{ uri, insert = { ... } }` | Insert a thing. |
| `{ uri, delete = true }` | Delete the thing. |

paw accepts these changes:

- a note: pitch, start, length, velocity
- a clip: insert notes
- a part: volume, pan, mute, solo, name, output, insert a device
- a device: bypass, parameters
- a parameter: value
- a send: level
- a render: render again with other options

## Subjects

A server gets subjects, and a subject is a part of the project as plain data, in a document named by its address. If the subject is not the usual subject of the address, the name has `#subject` at the end.

| Subject | Document | Contents | With `focus` |
| --- | --- | --- | --- |
| `clip` | `paw://clip/7` | The notes that the clip plays, through the modifiers of the clip and of its lane, in ticks (960 to the beat), each with the id of the note it comes from, the part and its devices, the time signature and the bar where the clip starts, the tempo map over the clip, the key, the controller moves, and as `context` the notes of other parts that sound with it. The format is the one that MIDI LSP uses. | the clips open in a piano roll |
| `part` | `paw://part/3` | The fader, pan, mute, solo, output and sends, the devices with the values and ranges of their parameters, and the clips. | the part at a cursor |
| `mix` | `paw://project#mix` | Each part as above with its address, the master, the tempo and time signatures, the sample rate, the loudness targets, the options of the last render. | |
| `project` | `paw://project` | A summary: the parts with their number of clips and devices, the marks and regions, the tempo, the length. | |
| `render` | `paw://render/...` | A rendered file: its path, format, rate, bits, channels, length, measured peak and loudness, its render options, the devices of the master. | |

The loudness targets of the `mix` subject are `paw.opt.loudness_target`
(-14 LUFS) and `paw.opt.true_peak_target` (-1 dBTP).

paw sends a document when a server attaches to it, and it sends the document again when an address that it uses changes and the document is different. The send waits until the edits stop for 250 ms, and paw closes the document when the thing goes away.

A server attaches to subjects by the first rule that applies in this list:

1. by the `attach` field of its config:
   `attach = { subjects = { "mix", "render" }, where = { focus = true, parts = { "Flute*" }, drums = false } }`
2. otherwise, by the subjects that it asks for in its `initialize` answer
   (`capabilities.paw.subjects`)
3. otherwise, to clips.

With `focus = true`, the server gets only what a person looks at, which is the clip in the piano roll and the part at the cursor. Without it, a server of the mix or of renders gets the full subject at all times.

## Server config

`paw.lsp.config(name, config)` tells paw how to start a server, and `paw.lsp.enable(name)` starts it.

```lua
paw.lsp.config("mixcheck", {
  cmd = { "python3", "/path/to/mixcheck.py" },  -- or a function that gives it
  framing = "lines",                       -- or "headers" (Content-Length)
  attach = { subjects = { "mix" } },
  init_options = { target = -14 },         -- sent once, at initialize
  settings = { strict = true },            -- sent at initialize, and again when they change
  restart = { max = 3, within_s = 60 },    -- restarts after it stops (none by default)
})
paw.lsp.enable("mixcheck")
```

| Field | Value |
| --- | --- |
| `cmd` | The program and its arguments, or a function that gives them. |
| `framing` | `"lines"` means one message for each line, and `"headers"` means LSP `Content-Length` headers. |
| `attach` | The subjects, and `where` (see Subjects). |
| `init_options` | Sent once, in `initialize`. |
| `settings` | Sent in `initialize`, and again when they change. |
| `restart` | `{ max, within_s }`, the restarts after the server stops. The default is no restart. |
| `kind` | `"oneshot"` for a one-shot command. |
| `timeout_ms` | The time limit of a one-shot command. |
| `server` | A Lua table of handlers, for a server in the kernel process. |
| `adapter` | The name of an adapter, for a server that speaks a different protocol. |

### Kinds of server

- A process speaks JSON-RPC on its standard input and output, with one message for each line or with LSP `Content-Length` headers, and its errors go to `$XDG_STATE_HOME/paw/lsp-<name>.log`.
- A one-shot command (`kind = "oneshot"`) runs once for each version of each subject, with a time limit (`timeout_ms`).
  - In `cmd`, paw replaces `{file}` (the path of a render), `{input}` (a file with the subject as JSON, or what `input(doc)` makes of it), `{uri}`, `{subject}` and each setting. If a word is only a placeholder with no value, paw removes it and the option before it.
  - paw also writes the subject to the standard input of the command.
  - The command prints `{ "findings": [ { "rule", "severity", "message", "time_s"? } ] }`, and paw ignores findings with the severity `off`.
  - `diagnostic(finding, doc)` in the config can give a location and fixes, and `accepts(doc)` tells which documents the command takes.
  - If the command prints `{ "error": ... }`, or text that is not JSON, the server fails, and `:lsp info` shows the reason.
- A Lua table in the kernel process (`server = { initialize = fn, ... }`) gets its handlers called directly by paw, with the parameters and a `ctx`. `ctx.notify(method, params)` sends a notification to paw, `ctx.request(method, params)` sends a request to paw, and a server in Lua gets the subject as a table in `p.textDocument.data`.

### Protocol

The protocol is LSP, and the locations and workspace edits of paw go in the `data` fields that LSP does not use.

| Message | Direction | Contents |
| --- | --- | --- |
| `initialize` | to the server | paw offers `capabilities.paw = { subjects, addresses, workspaceEdit, features }`. The server answers with its capabilities, e.g., `{ "capabilities": { "hoverProvider": true, "codeActionProvider": true, "paw": { "subjects": ["mix"], "annotations": true } } }`. |
| `textDocument/didOpen` | to the server | `{ textDocument: { uri, languageId: "paw-mix", version, text } }`. `text` is the subject as JSON. |
| `textDocument/didChange` | to the server | The full text again. |
| `textDocument/didClose` | to the server | The document closed. |
| `textDocument/publishDiagnostics` | to paw | The diagnostics of a document. Each has `data.location` and `data.fixes` (`{ title, edit }`). |
| `paw/publishAnnotations` | to paw | `{ uri, annotations: [ { location, label, kind } ] }`, which puts labels on things. |
| `paw/publishAnalysis` | to paw | `{ uri, chords, keys, key }` in project beats, for `paw.harmony`. |
| `textDocument/hover` | request to the server | `params.paw.location` is the thing. |
| `textDocument/codeAction` | request to the server | `params.paw.location` is the thing. An action is `{ title, edit: { paw: changes } }` or `{ title, command }`. |
| `textDocument/completion` | request to the server | On clips: `params.paw.at`. The items give notes in `data.notes`. |
| `workspace/applyEdit` | request to paw | `{ edit: { paw: changes }, label }`. |

A diagnostic, as the server publishes it:

```json
{ "uri": "paw://project#mix",
  "diagnostics": [ { "severity": 2, "code": "hot-fader", "source": "mixcheck",
    "message": "Bass's fader is at +3.0 dB: it may clip",
    "data": { "location": { "uri": "paw://part/4" },
              "fixes": [ { "title": "Bring Bass to 0 dB",
                           "edit": [ { "uri": "paw://part/4", "set": { "volume": 0 } } ] } ] } } ] }
```

Two complete examples are `tests/fixtures/mix_lint.py`, a server for the mix, and `tests/fixtures/range_lint.py`, a server for clips.

### Adapters

A server that speaks a different protocol gets an adapter, which you register with `paw.lsp.adapter(name, spec)` and name with `adapter = name` in the config of the server. An adapter is a set of small functions that turn the subject into the messages of the server and turn the answers into locations and workspace edits. `runtime/lua/paw/lsp/standard.tl` shows the fields of an adapter, and the `midi/*` protocol of MIDI LSP has an adapter in `extensions/midilsp/lua/midilsp/adapter.lua`.

## Diagnostics from Lua

Any Lua code can publish diagnostics with `paw.diagnostic.set`, and the code does not need to be a server.

```lua
paw.diagnostic.set("mylint", "mylint", {
  { location = { uri = "paw://part/3" }, severity = "warning", message = "too loud",
    fixes = { { title = "Lower it", edit = { { uri = "paw://part/3", set = { volume = -6 } } } } } },
})
```

The older form for the notes of a clip also works, and it names the notes by their position in the clip at the time of the call.

```lua
paw.diagnostic.set("mylint", clip, { { notes = { 3 }, message = "...", fixes = { { title, edits = { { note = 3, pitch = 72 } } } } } })
```

## Servers that come with paw

- chain-lsp (`extensions/chainlsp`, see its [README](../../extensions/chainlsp/README.md)) is the language server of the [chain language](chain-language.md). It is a program of its own, which knows nothing of paw and works in other editors too. The extension starts it as the server `chain-lsp` with paw's schema, and shows it each `.chain` file of the project folder, as text. Its diagnostics show in `:diagnostics`, each with its line and column. The server is `paw.opt.chainlsp_cmd`, or `$CHAIN_LSP` if that is not set, or `chain-lsp` on the PATH.
- MIDI LSP (`extensions/midilsp`, see its [README](../../extensions/midilsp/README.md)) has an engine that checks voice leading, counterpoint, ranges, rhythm and form, finds chords and keys, and suggests melodies, velocities and controller curves. The extension starts the engine as two servers on clips in the `midi/*` protocol, which are `midi-lsp` (the language role) and `midi-lsp-suggest` (the suggestion role, `paw.opt.midilsp_suggest`). The servers start when the extension loads (`paw.opt.midilsp_autostart`). The engine is `paw.opt.midilsp_cmd`, or `$MIDI_LSP_ENGINE` if that is not set, or `reaper-midi-lsp` on the PATH. The project saves the preset and the rules, and paw sends them to the engine when they change.
- The MIDI LSP render checks run when `paw.opt.midilsp_render_checks` is on (the default). Two one-shot servers then check each render, if their programs are installed next to the engine:
  - `midilsp-delivery` runs `reaper-midi-lsp-delivery` on each WAV render. It checks the integrated loudness, the true peak, clipped samples, the loudest passage and the loudness range against `paw.opt.midilsp_delivery_target` (`spotify`, `ebu-r128`, or empty for information only), and if the render is too loud or above the true-peak ceiling, a fix lowers the master by the difference.
  - `midilsp-settings` runs `reaper-midi-lsp-settings` on the render settings, which paw makes from the render options and the devices of the master. It finds these problems:
    - a 16-bit render without dither (fix: render again with dither)
    - normalization on
    - a rate that is not the rate of the project (fix: render again at
      that rate)
    - a limiter on the master that is bypassed (fix: enable it) or not last

    The messages of this server name the render dialog of REAPER, where paw has the render options.
- mixdiag (`extensions/mixdiag`) is a server in Lua, and its results show as diagnostics on the parts that they name. If a result gives the number of dB to lower a fader, the diagnostic has a fix, so the report of mixdiag and `:diagnostics` agree.
