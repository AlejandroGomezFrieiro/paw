# Events

<!-- tags: scripting-events -->

Every event of paw is listed below, with the payload that its handler gets.

## Listen and send

| Function | Effect |
| --- | --- |
| `paw.on(name, fn)` | calls `fn(payload, name)` for the event |
| `paw.on("family.*", fn)` | listens to a family of events, for example `clip.*` |
| `paw.on("*", fn)` | listens to all events |
| `paw.on(name, fn, { names = { ... } })` | calls `fn` only for a payload whose field `name` is in the list, for example `paw.on("option.changed", fn, { names = { "ascii" } })`. A name can hold one `*`, which stands for any text, as in `"*_width"` |
| `paw.events.hear(handle, name)` | adds a name to the list of the handler that `paw.on` gave `handle` |
| `paw.events.unhear(handle, name)` | takes a name out of that list again; the kernel stops giving the name when no handler hears it |
| `paw.emit(name, payload)` | sends an event of your own |
| `paw.flush()` | sends the edits to the engine and delivers their change events now |

## When events arrive

- Change events come from the kernel. paw delivers them at the end of the turn (see [The order of a turn](the-order-of-a-turn.md)), or at `paw.flush()`, and the other events arrive when they occur.
- A command or a key press is one undo step. A handler can answer an edit with edits of its own, and those edits join the same undo step.
- Events from undo, redo, the undo tree or `project.loaded` have `restored = true`, because that state already holds the answers of the handlers.
- Some events ask a question, namely `edit.before`, `project.saving` and `key.pre`. A handler that returns `false, "why"` refuses the action, and `paw.emit` then returns `false, "why"` to the code that sent the event.
- paw calculates `edit.before`, `edit.after`, `view.opened` and `view.closed` at the end of each turn, and it sends `key.pre`, `undo` and `redo` when they occur.
- paw sends those seven events only when a handler listens to them by name or by family, so `paw.on("*")` alone does not get them.
- paw sends the change events of the kernel, such as `clip.changed`, to a handler of their name, of their family or of `*`. With no such handler, paw makes no payload for them. The `changes` event gives the same changes to one handler as one list.
- `cursor.moved`, `view.scrolled`, `scope.changed` and `selection.changed` follow the same rule. paw keeps the cursor, the scroll, the scope and the selection of each seat and window itself. At the end of the turn, it sends one event for each seat whose cursor moved or whose selection changed, for each window that scrolled and for each window that shows another scope. With no handler, a move of the cursor or of the selection, or a key such as `]z`, runs no Lua for the event. A scroll that drawing the screen makes arrives at the end of the next turn.
- A handler of `option.changed` with no list of names runs for every option. A handler with a list runs only for the options that it names, so a change of another option costs it nothing. A key that zooms the arrange view, such as `zi`, runs no Lua when no handler hears `zoom`.

## Every event

| Event | Payload | When |
| --- | --- | --- |
| `changed` | `{}` | something in the project changed in this turn. paw draws the screen again |
| `changes` | `{ name, id, part, stamp, restored, payload }` | the change events of one delivery, as columns: entry `i` of each list is about event `i`. A clip, lane or device event has its `id`, `part` and `stamp` (-1 for none, because 0 is the master) and no `payload[i]`. Another event has its payload in `payload[i]` and -1 in the other lists. paw sends it before the events by name, and it makes the payload of an event only for a handler that listens to that name or its family, so an edit of thousands of clips costs a handler of `changes` one call. Only a handler of its own name gets it, not one of `*` |
| `project.changed` | `{}` | a field of the project changed: tempo, signature, name, meta, marks, regions, key changes |
| `project.loaded` | `{ path }` | a project opened, or a new project started |
| `project.saving` | `{ path }` | paw will write a project. A handler can refuse |
| `project.saved` | `{ path, written, unused, moved, over }` | paw wrote the project; for a project folder, the files written, moved to `unused/`, moved, and written over after a change outside paw |
| `files.changed` | `{ paths }` | files of the project changed outside paw (see [Project files](project-files.md#changes-from-outside-paw)) |
| `part.added`, `part.removed` | `{ id }` | a part, by its id |
| `part.changed` | `{ id, fields }` | a part, by its id, and the names of the fields that changed, as `part_get` names them, e.g., `{ "mute" }` or `{ "clips" }` |
| `part.moved` | `{ order }` | the order of the parts changed |
| `part.frozen`, `part.thawed` | `{ id, file }` | a part is rendered to a file and plays from it, or plays live again |
| `device.added`, `device.changed`, `device.removed` | `{ id, part }` | a device in the project |
| `device.added_by_hand` | `{ id, kind }` | the user added a device (not a script) |
| `device.ready`, `device.stopped`, `device.invalid` | `{ id, part, name, left, cause, ... }` | a plugin is ready, did not load (`cause`), stopped (it crashed or went offline), or cannot be used; `left` counts the plugins that still load |
| `device.loads_dropped` | `{ left }` | plugins that were loading stopped with no result, because their devices were removed or the audio engine started again; `left` counts the plugins that still load |
| `device.state_applied` | `{ device, part, name, seq }` | a running plugin took on a state that paw gave it, e.g., a snapshot, a preset, an undo step or a point of a state lane. `seq` counts the states given to the device since paw made it |
| `preset.loaded` | `{ id, name }` | a preset loaded into a device |
| `param.touched` | `{ device, param, from }` | a parameter moved in the editor of the plugin |
| `clip.added`, `clip.changed`, `clip.removed` | `{ id, part, stamp }` | a clip. A MIDI clip has the `stamp` of its notes, as `clip_get` gives it, so a handler can see that the notes did not change |
| `clip.copied` | `{ clip, name, origin }` | the first edit of a clip from a file outside the project made it the project's own |
| `part.copied`, `chain.copied` | `{ part, name, origin }` | the first edit of a part from a part folder outside the project, other than of its output, its sends and its group, or of a chain from a chain file outside it, made it the project's own |
| `nest.copied` | `{ nest, name, origin }` | the first edit of a subproject from a project folder outside the song (`:import`) made it the song's own |
| `lane.added`, `lane.changed`, `lane.removed` | `{ id, part }` | an automation lane |
| `edit.ripple` | `{ from, by, part, nest }` | a ripple moved what follows a stretch of time that went or came (`paw.opt.ripple`, `:d!`). Each thing at or after `from` moved by `by` beats, and when `by` is below 0, the time from `from + by` to `from` went. With `part`, the clips and the automation of that part moved, in the beats of the part. Without `part`, the marks, the regions and the tempo map of the song moved, or of the subproject `nest`. An extension moves the data that it keeps in time in the same way. The ripple events of a delivery come before its other events |
| `edit.rearrange` | `{ from, to, pieces, parts, nest }` | a rearrange (`paw.time.rearrange`, a move of a section, `:m!`, `:co!`) put the spans of old time in `pieces` (`{ from, to }` each) in a row from `from`, in place of the time from `from` to `to`. The time after `to` moved by the change of length. The clips and the automation of each part moved, and with them the marks, the regions, the key changes and the tempo map of the song, or of the subproject `nest`. With `parts`, a list of part ids, only the clips and the automation of those parts moved. An extension moves the data that it keeps in time in the same way. It comes before the clip events of its delivery |
| `cue.changed` | `{ part }` | the clips off the timeline of a part, which cues play ([About cues](../explanation/about-cues.md)) |
| `edit.before` | `{ changes }` | a turn edited the project, and the edit will become an undo step. `changes` is a list of `{ name, payload }`: the events above that make the edit. A handler can refuse: paw then puts the project back as the turn found it. Edits of a handler join the step |
| `edit.after` | `{ changes, state }` | paw made the step. `state` is its id in the undo tree. Edits made here are a separate edit |
| `undo`, `redo` | `{ from, to, how, label }` | a move in the undo tree. `from` and `to` are states, `label` the step. `how` is `undo`, `redo`, `goto`, `step` or `travel`. A jump to an older state is an `undo` |
| `transport.play`, `transport.stop` | `{ position, count_in }` | the transport started (after the count-in) or stopped |
| `transport.seek` | `{ position }` | the playhead moved |
| `transport.record` | `{ ... }` | recording started, or a take started |
| `transport.recorded` | `{ take }` | a take that stopped is now clips in the project, as one undo step. It comes a moment after the stop |
| `transport.lost` | `{ take, part, seconds }` | the input of a part that records began to lose sound because the disk falls behind. It comes once for each part in a take |
| `automation.pass` | `{ part, control, mode, from, to, points, path }` | a pass of automation ended: its ride ended in touch mode, or the song stopped. `control` is `volume`, `pan`, `mute` or the name of the lane, `mode` is `touch`, `latch` or `write`, `from` and `to` are the beats of its first and its last point in the time of the part, and `points` counts the points that it wrote. `path` has the ids of the blocks that place the part in the song, from the song inwards, and is empty for a part of the song. The control has its value from before the pass again |
| `transport.changed` | `{}` | the loop, the punch, the metronome or a similar setting changed |
| `midi.in` | `{ port, ... }` | a MIDI message arrived |
| `midi.lost`, `midi.returned` | `{ port, parts }` | a MIDI port disappeared, or is available again |
| `audio.lost`, `audio.restored` | `{ device, ... }` | the audio device disappeared, or is available again |
| `engine.started` | engine info | the audio engine started or started again |
| `bake.progress` | `{ running, waiting, held, fraction }` | paw makes sound for clips (stretches) or freezes in the background: at most 4 times each second, and one time when all are done. `held` counts the bakes that wait for the first edit after a project opens |
| `bake.rendered` | `{ key, file, error }` | the render of a freeze ended in the background: `file` is the sound file in the media folder, or `error` says why it failed. `key` is the key that `paw.api.bake_render` gave |
| `media.missing` | `{ files, found }` | the sound files of a project are not at their paths |
| `proc.output` | `{ id }` | a helper process wrote output (see [Timers, programs and other modules](lua-other.md#helper-programs)) |
| `render.progress` | `{ path, fraction, ... }` | a render in the background moved forward |
| `render.done`, `render.failed`, `render.cancelled` | `{ path, ... }` | a render in the background stopped |
| `render.free` | `{}` | the render thread of the session finished its work and can take the next render. It comes after a render of a file, a freeze or a glue of clips, also one that was stopped |
| `project.pack_progress` | `{ path, stage, files, of_files, bytes, of_bytes }` | a pack (`:pack`) moved forward: `stage` is `copying`, `writing` or `checking` |
| `project.packed` | `{ path, state, error, files, bytes, missing }` | a pack stopped: `state` is `done`, `failed` or `cancelled`. `missing` lists the files that the copy names and doesn't hold |
| `safety_copy.failed` | `{ file, error }` | a safety copy could not be written, and the copies before it stay. It comes once, and again only after a copy is written |
| `key.pre` | `{ key, mode, view }` | a key, before the keymap gets it. A handler can refuse: then the key does nothing more |
| `escape` | `{ cancelled }` | `Esc` in normal mode had nothing to cancel in the view. A handler that ends something, such as a recording, or asks about it, sets `cancelled` to true, and paw then shows no hint about how to leave the view |
| `selection.changed` | `{ seat, window, clip, view, family, count }` | the selection of a seat opened, changed or closed. `window` is the window that holds it, or `clip` the clip of an editor while `paw.opt.editor_follow` is on. `family` is `ranges` (visual mode with `v`, `V` or `Ctrl-v`) or `objects` (things such as clips or notes), and `count` is the number of members. When the selection closes, `count` is 0 and there is no `family`. `paw.selection.get()` gives the members |
| `command.pre`, `command.post` | `{ name, command, args }` | before and after a command. A key that the kernel runs, such as `j`, `x` or `u`, sends neither |
| `cursor.moved` | `{ seat, part, beat, lane, take, source }` | the edit cursor of a seat moved. `lane`, `take` and `source` name the row of the part that it is on, if it is on one. The cursor of another seat moves in a turn of that seat |
| `mouse` | `{ seat, kind, button, x, y, mods }` | an event of the mouse of a seat. `kind` is `down`, `up`, `drag`, `move` or a scroll (`scroll_up`, `scroll_down`, `scroll_left`, `scroll_right`), `x` and `y` are the cell, and `mods` holds the letters `C`, `A` and `S` of the held modifiers. A handler hears each event, also one that paw takes without Lua |
| `surface.cursor` | `{ seat, window, id }` | the cursor of a window that shows a surface went to the box `id`. A turn sends one event for each window, with the box where the cursor went last |
| `view.scrolled` | `{ seat, window, view, left, top }` | a window of the arrange view or the mixer scrolled. `left` is the beat or the strip at the left edge, `top` the first row. `window` is 0 for a view that no window shows |
| `view.focused` | `{ view, old }` | another view gets the keys |
| `view.opened`, `view.closed` | `{ name }` | a view came on the screen, or went off the screen |
| `win.enter`, `win.leave` | `{ win }` | the keys went into a window, or left it |
| `win.closed` | `{ win }` | a window left the screen for good: `:close`, `:only` and the other ways to close a window, a tab that closes, a layout put in place of the tabs, and a second window of a view that has one window. A window that is only hidden does not send it: its view gets `on_hide` |
| `win.resized` | `{ win }` | a window changed size |
| `win.option` | `{ win, name, value }` | a window option changed |
| `buf.enter`, `buf.leave` | `{ buf, name }` | a window shows a different buffer |
| `tab.enter` | `{ tab }` | a different tab |
| `ui.resized` | `{ width, height }` | the screen changed size |
| `seat.opened`, `seat.closing` | `{ seat }` | a terminal or a graphical window attached, or will go |
| `ext.loaded` | `{ name, ok }` | an extension loaded, or failed to load |
| `ext.unloading`, `ext.unloaded` | `{ name }` | paw will unload an extension, and unloaded it |

## Events with a descriptor

The module of paw that sends one of these events also gives its descriptor.
In Teal, `paw.on` takes the descriptor in place of the name, so that the
handler gets the type of the payload:

```lua
local options = require("paw.options")
paw.on(options.changed, function(e: options.Changed) print(e.name) end)
```

<!-- The rows below come from tools/apidoc.lua: change the descriptors, not the rows. -->

| Event | Payload | When | In Teal |
| --- | --- | --- | --- |
| `address.changed` | `{ uris, revision, rendered }` | things with addresses changed | `paw.address.changed` |
| `annotation.changed` | `{ namespace, document }` | annotations changed | `paw.annotation.changed` |
| `command.keyed` | `{ name, keys, mode, view, desc }` | `paw.command` defined a command with `opts.key`. paw/keymap.tl maps its keys | `paw.command.keyed` |
| `complete.changed` | `{ shown }` | suggestions appeared or disappeared | `paw.complete.changed` |
| `derived.changed` | `{ names }` | a slice of the work that paw derives from the project ended, and the values of these kinds of node changed | `require("paw.derived").changed` |
| `diagnostic.changed` | `{ namespace, document, clip }` | the diagnostics of a document changed | `paw.diagnostic.changed` |
| `editor.opened` | `{ editor, clip }` | an editor of placement view opened a clip in its window | `paw.editor.opened` |
| `exit` | `{}` | the program will stop | `paw.events.exit` |
| `harmony.changed` | `{ provider }` | the chords that paw hears changed | `paw.harmony.changed` |
| `key.changed` | `{ key }` | `:key` set or cleared the key of the song | `require("paw.harmony.keys").changed` |
| `lanes.changed` | `{}` | the lanes shown (automation or takes) changed | `paw.lanes.changed` |
| `lsp.analysis` | `{ clip, client }` | the analysis of a clip arrived from a language server | `paw.lsp.analysed` |
| `lsp.status` | `{ client, status, document }` | a language server started, failed or stopped | `paw.lsp.status_changed` |
| `luadev.checked` | `{ added, changed, errors }` | paw checked the devices in Lua again | `paw.luadev.checked` |
| `mode.changed` | `{ seat, mode, old, insert }` | the mode of the keymap of a seat changed. A key that paw's kernel takes in visual mode in the arrange view (`v`, `V`, `Ctrl-v`, `Esc`) gives it at the end of the key's turn. `insert` is `begin` or `end` when an insert starts or stops, and `hold` or `resume` when a prompt opens from insert mode and closes back into it | `paw.keymap.mode_changed` |
| `nest.changed` | `{ nest, state }` | an edit changed the parts, clips, devices or lanes of a subproject. It comes once for each undo step | `paw.nest.changed` |
| `nest.enter` | `{ nest, win, clip }` | a window went inside a subproject | `paw.nest.entered` |
| `nest.leave` | `{ nest, win, clip }` | a window came out of a subproject | `paw.nest.left` |
| `notes.unsettled` | `{ clip }` | a command must know where the notes of a clip are written, and something changed their time and said nothing. The extension that wrote them settles them | `paw.written.unsettled` |
| `option.changed` | `{ name, value, old }` | an option got a different value | `paw.option.changed` |
| `plugins.scanned` | `{ notes, dir, kinds, name }` | a scan for plugins ended | `paw.plugins.scanned` |
| `qf.changed` | `{ title, win }` | the quickfix list or a location list changed | `paw.qf.event` |
| `render.before` | `{ path, opts, measure }` | a render will start. A handler must return at once: an extension that makes sound for a render waits for it as a provider (`paw.render.provide`), not in a handler | `paw.render.before` |
| `render.finished` | `{ path, frames, seconds, start, sample_rate, peak, format, bits, channels, gain, loudness, nonfinite, elapsed, processing, blocks, threads, device_runs, device_sleeps, left_out, skipped, silenced, parts, soloed, unrepeated }` | what a render in the foreground wrote | `paw.render.finished` |
| `roll_clips.changed` | `{ active, count }` | the clips that the piano roll edits changed | `paw.roll_clips.changed` |
| `scope.changed` | `{ seat, window, group, levels }` | a window shows a different scope (`paw.scope`), or the whole song. `levels` is the scope stack of the window, outermost first, and empty for the song. `group` is the innermost group of the scope, if any. The kernel gives it at the end of the turn, and only to a listener of `scope.changed` or `scope.*` | `paw.scope.changed` |
| `selection.kind` | `{ name, view }` | a kind of object was declared (`name`, and `view` its view) | `paw.selection.declared` |
| `snippet.expanded` | `{ name, clip }` | a snippet went into a clip | `paw.snippet.expanded` |
| `snippet.finished` | `{ name }` | a snippet stopped, and the notes that it wrote stay | `paw.snippet.finished` |
| `startup` | `{}` | the runtime, the extensions and the configuration loaded | `paw.events.startup` |
| `textbuf.changed` | `{ tick }` | the lines of a text buffer changed, by an edit, an undo or a read. For an edit key that the kernel runs itself, the kernel sends it at the end of the turn | `paw.textbuf.changed` |
| `ui.focus` | `{ focused }` | the terminal (mode 1004) or the window got the focus of the desktop, or lost it | `paw.ui.desktop_focus` |
| `view.focused` | `{ view, old }` | a view got the keys (`view`, and `old` the view that had them) | `paw.ui.view_focused` |

<!-- The end of the rows from tools/apidoc.lua. -->

## A name that no part of paw sends

paw writes a line in the log when a handler waits for an event by a name
that no part of paw and no extension declares, for example
`paw.on("projet.saved", fn)`. The same goes for a family that holds no
declared event, for example `paw.on("undo.*", fn)`: the events of undo are
`undo` and `redo`, so no event starts with `undo.`. Such a handler never
runs. `:checkhealth events` lists these names. An extension declares the events that it sends with
`paw.events.event("name")`.
