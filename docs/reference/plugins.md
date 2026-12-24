# Plugins

<!-- tags: plugins plugin clap vst3 lv2 -->

paw hosts CLAP, LV2 and VST3 plugins, and a plugin is a device, the same as a built-in device (see [Devices](devices.md)). For the reason that each plugin runs in a process of its own, see [About the plugin sandbox](../explanation/about-the-plugin-sandbox.md).

## Kinds and names

| Format | Kind |
| --- | --- |
| CLAP | `clap:<id>` |
| LV2 | `lv2:<uri>` |
| VST3 | `vst3:<name>` |

`:devices` lists the devices, and `:device.add` accepts a part of a kind or of a name (`:device.add dragonfly hall`).

```lua
local amp = guitar:add_device("lv2:urn:brummer:neuralrack")
local verb = guitar:add_device("clap:michaelwillis.dragonfly.hall")
for _, p in ipairs(verb:info().params) do print(p.key, p.name, p.min, p.max) end
verb:set("dry_level", 80)       -- by key, or by the name the plugin shows
```

## Where paw finds plugins

- paw looks in `~/.clap`, `~/.lv2`, `~/.vst3`, the Nix profiles and `/usr/lib`, or in the directories in `CLAP_PATH`, `LV2_PATH` and `VST3_PATH` when you set them.
- For CLAP and VST3, paw also looks in the directories that extensions add with `paw.plugins.add_dir(dir)`, also with `--no-plugins`, and it lists these plugins as part of the extension.

### Scan

- paw reads the plugin files in a separate process and keeps each result immediately. If a file stops the scan process, paw records it.
- paw remembers a file that crashed or hung during the scan, or that was in the scan when paw stopped, with its modification time. At later starts, paw does not read the file again and shows one line that names it, and it reads the file again when the file changes or when you type `:plugins.rescan`.
- At the start in the terminal, while paw reads plugin files that it does not know yet, one line on the screen names the file that it reads. Text that the plugins print goes to the log, not to the screen.
- `:plugins.rescan` reads every file again, and `:plugins.rescan <name>` reads the files and plugins whose name contains `<name>`. paw reads the CLAP and VST3 files in the background, and you can go on working: the status line counts the files (`reading plugin files 3/12`). At the end, the message says how many files paw cannot use and names the first, and the quickfix list holds each one with its reason.
- paw skips a VST3 bundle that has no library at `Contents/x86_64-linux/<name>.so`, the place where the VST3 layout puts it. It finds the CLAP files inside a folder whose name ends in `.clap`, and skips such a folder when it has none. The quickfix list gives one line for each skipped bundle, with the reason, for example `its library is MyDrums.so, and the VST3 layout puts it at Contents/x86_64-linux/MyDrums.so`.
- The device picker (`<Space>da`) names a CLAP or VST3 file that paw could not use when you type its file name, and gives the reason. No device can be added from that line.

### Libraries

A plugin that is built for a different system needs the libraries that it names. If these libraries are not on the path of the loader (on NixOS), paw looks for them in these places:

- the nix-ld directory
- the system and user profiles
- the directories where the build found them (`PAW_PLUGIN_LIB_DIRS`, which the dev shell sets)
- the usual directories of other systems
- the directories in `PAW_PLUGIN_LIBS`

paw looks in the same places for the libraries of an LV2 plugin. When the library of a plugin does not load, the message gives the reason of the loader, for example `its library does not load: ... version 'GLIBC_2.44' not found`.

paw loads the display libraries (`libX11` and related libraries) before each plugin, because the toolkit of a plugin opens them by name when it makes its window. Without them, an editor is an empty black window.

## Notes

- A CLAP plugin gets notes as CLAP note events. If it prefers MIDI 2.0, it gets MIDI 2.0, and the attribute of a note (an articulation, see [The Lua interface](scripting.md)) is part of the note-on.
- A plugin that names its keys (the CLAP `note-name` extension, e.g., the drums of a drum kit or the keyswitches of a sampler) shows the names on the keys of the piano roll, and `K` says them. The built-in `drums` kit names its pieces the same way, as Kick, Snare and Closed hat. `paw.plugins.note_names(device)` and `paw.api.device_note_names(device)` give the names as `{ [pitch] = name }`.
- For controllers, MIDI 2.0 and per-note expression, see [MIDI](midi.md#where-controller-moves-go).

## Parameters

- paw lists the parameters of each instance, with keys made from their names, and the id that the plugin gives each parameter (see [Device parameters](device-parameters.md)).
- VST3 values are from 0 to 1, and CLAP and LV2 values use the ranges of the plugin.
- For a plugin with many parameters, `:param` (`f` in the devices view, or the line "and N more parameters" on the card in the graphical window) finds a parameter by a part of its name. `Enter` selects it in the panel and changes nothing, so it makes no undo step. `Ctrl-s` in the list also puts it first on the card, as one undo step, and the card shows sixteen parameters.
- paw keeps the parameters that you select this way with the device in the project, and `Ctrl-x` in that picker removes one from the top of the card.
- The last touched parameter is the parameter that moved last, in the editor of the plugin or in paw. The devices view goes to it when it moves in the editor, and the card shows it first.

| Command | Key (devices view) | Effect |
| --- | --- | --- |
| `:param` | `f` | Find a parameter by name. |
| `:param.last` | `t` | Go to the last touched parameter. |
| `:param.last automate` | | Show the automation lane of the last touched parameter. |
| `:param.last learn` | | Bind a MIDI controller to the last touched parameter (see [MIDI controllers](learn.md)). |

## State

- The project file holds the state of each plugin. paw restores the state when it loads the project, and gives it to offline renders and to the engine after a restart.
- Parameters set through the project apply after the state.
- When you save or render, paw reads the state of a plugin only if it was used since paw last read it. A plugin is used when its window is open, when a parameter moves (in the window, from a script, from paw or from a controller), when the plugin says that its state changed, when a script calls it, when it gets notes, controllers or program changes, when it puts out sound (an effect on a live input, an instrument that rings, a plugin that plays by itself), and while the song plays. paw looks for sound only at the main output of a plugin, so it doesn't see sound that a plugin puts out only on its extra outputs. It also can't see a plugin that changes its state by itself with no sound and no word to paw, for example on a timer of its own. To save such a change, open the window of the plugin, or play the song, before you save.
- paw keeps the new state only when it differs from the kept state in more than its noise. Some plugins, such as MODO BASS 2, give a few other bytes each time paw reads their state. paw learns those bytes from two reads in a row, and it counts a byte as noise only when it differed in two such pairs, each read while the plugin was idle: its window closed, the song stopped, no control held, no parameter moved, no change marked, no notes or controllers sent, and no sound put out. Then a save with no edit writes no file for the plugin, and a click in its window that changes nothing makes no undo step. Until paw knows the noise, it keeps the new state, so the project can show a change that you did not make.
- A CLAP plugin that loads files (an instrument, a patch) takes a file by its path, with `paw.api.device_load(device, { name = "Violins", factory = "file:/path/Violins.sfz" })` (one undo step) or `paw.api.device_call(device, "preset.load", "file:/path")`.
- An LV2 plugin can list properties (`patch:writable`), which are files and values outside its parameters, such as the model of an amp. `paw.api.device_call(device, "properties")` lists them as JSON in the order of their labels, with the value that the plugin told last, and a plugin tells a new value after it processes a block, so a value that you set shows a little later. `paw.api.device_call(device, "property.set", '{"property": "model", "value": "/path/amp.nam"}')` sets one, as the window of the plugin does, and a path must be absolute.
- `paw.api.device_load(device, { name = "Deluxe", params = p, call = { method = "property.set", data = json } })` makes the same change as one undo step, and the project keeps the state that the plugin has after the call. The [plugstate](../../extensions/plugstate/README.md) extension uses it.

## The calls of a plugin

`paw.api.device_call(device, method, data)` asks a plugin for one of the answers in the table below, and a format that does not answer a method fails with "no method".

| Method | Formats | Data | Answer |
| --- | --- | --- | --- |
| `presets` | CLAP, LV2, VST3 | nothing | the presets of the plugin, as JSON |
| `preset.load` | CLAP, LV2, VST3 | the id of a preset, or `file:<path>` | nothing |
| `preset.export` | VST3 | nothing | the state as a `.vstpreset` file |
| `note-names` | CLAP | nothing | the names of the keys, as JSON |
| `properties` | LV2 | nothing | the properties, as JSON |
| `property.set` | LV2 | `{"property": uri, "value": value}` | nothing |

The method names are in `paw_engine::device::method`, where each host finds them.

## Editors

| Way | Effect |
| --- | --- |
| `ge` on a part or on a device in the panel | show or hide the editor of the plugin and say which (`opened the window of MODO BASS 2`), or say why a plugin that is not loaded has none |
| `Enter` on a device row in the panel | the same |
| the `edit` button in the graphical window | the same |
| `device:open_editor()` | open the editor |
| `device.editor` | `"open"`, `"closed"` or nil |

- The editor windows belong to the kernel process, and they also work when the frontend is a terminal.
- paw reads back the changes that you make in an editor, so the project shows the value of the plugin and stops the use of its own value for that parameter.
- A plugin that you add by hand (the device picker, `:device.add`, the "Add a device" box in the graphical window) opens its editor immediately, and some instruments make no sound until their editor opens one time. `paw.opt.editor_on_add = false` stops this.
- A plugin that a script adds or that a project load adds does not open its editor, and neither does a plugin that paw adds with nobody at paw (`-l`, a kernel that no window watches).

| Kind of editor | How paw shows it |
| --- | --- |
| CLAP, VST3 and LV2 editors for X11 (JUCE, DPF, VSTGUI, Xputty, …) | In a window of paw, through XWayland on a Wayland desktop. |
| LV2 editors in any toolkit that open their own window (`ui:showInterface`, and the older "external UI"), Gtk and Qt among them | In their own window. Gtk 3 and Qt editors are native Wayland windows when the toolkit is configured for Wayland. |
| LV2 editors that are a Gtk 2 or Gtk 3 widget only | In a Gtk window, with the copy of Gtk that the editor brings. |
| CLAP editors that can only float | In their own window, a native Wayland window if they can. |

- paw tells editors the scale of the screen (`Xft.dpi`, or `PAW_UI_SCALE=1.5`), so they are not too small or blurred on a dense screen.
- An X11 error of a plugin does not stop paw.
- paw tells the window manager when an editor cannot change size. paw asks the window manager once for the size of an editor, and a size that the window manager gives (the size of the screen, for an editor larger than the screen) stays.
- paw asks the window manager to show a new editor above the other windows.
- paw cannot show an LV2 editor that is a Qt widget with no way to show itself.
- Windows plugins through yabridge draw and take the pointer in Wine, not in paw. See [How to fix a plugin editor that does not work](../how-to/fix-a-plugin-editor.md).

## Processes

Each plugin runs in a helper process, which is the `paw` program started again.

- If a plugin crashes or hangs, paw loses only that plugin, and paw tells you which plugin and why. The part continues, so an effect that is gone lets the sound through and an instrument is silent.
- `:device.restart` (`gR` in the devices view, the Restart button in the graphical window) starts the plugin again, with its last state in the project.
- The audio thread waits for a plugin for about the time of one block, so a slow plugin costs its own part a block of sound and does not cause a dropout for all parts. The notes and controllers of that block are not lost, because the plugin gets them at the start of the next block that it takes.
- A plugin that gives no block for two seconds has hung, and paw stops it and reports it as a crash.
- A render waits for a block of a plugin for 20 seconds at most, one time, and after that the render continues without the plugin and says so.
- While a plugin loads, paw watches the processor time and the disk reads of its helper and of the processes that the helper starts. If they don't move for 45 seconds, the plugin has hung, and paw stops it and says in which step: while paw made it, or while it loaded its state. A load that goes on for 10 minutes stops too.
- Each other request has a time limit, and if a plugin hangs while paw saves its state, paw stops it and reports it.
- On Linux, each new block of memory that a plugin asks for (`malloc`, and `new` in C++) starts as zeros ([why](../explanation/about-the-plugin-sandbox.md#why-the-memory-of-a-plugin-starts-as-zeros)). A plugin that contains a memory allocator of its own keeps it.
- When you install a new build of a plugin while paw runs, each plugin that paw makes after that loads the new file, because each helper is a new process. A plugin that runs already can crash when its file is written over in place, and paw then tells you, as for any crash. `:device.restart` starts it again from the new file.
- `--plugins-in-process` (or `PAW_PLUGIN_SANDBOX=0`) loads the plugins into paw itself, which removes the cost of the transfer and also removes the protection. paw then loads a plugin file only once. A plugin from a file that changed on disk after paw loaded it doesn't load, also through a link in another folder, and its reason says to restart paw. The next start loads the new file. A plugin file that is written over in place can then crash paw itself.

## Status of a device

`device.status` (in `device:get()` and in the state of the frontend) has one of the values in this table.

| Status | Meaning |
| --- | --- |
| `running` | The device plays. |
| `loading` | The helper makes the device. An instrument is silent and an effect lets the sound through. |
| `failed` | The plugin did not load. `why` gives the reason in words, and `cause` gives it as a table. |
| `stopped` | The plugin loaded and then crashed or hung. `stopped` gives the reason. |
| `offline` | The device is set offline. paw does not make it. |
| `missing` | The plugin is not installed, or its plugin file is installed and refuses to load when paw looks into it. For the second, `why` gives the file and its reason, as `its plugin file Guitarcatcher.vst3 is installed and refuses to load: the module refused to initialize`. |

`cause.kind` of a device that failed has one of the values in this table.

| `cause.kind` | Meaning | Other fields |
| --- | --- | --- |
| `hung` | The plugin did nothing for 45 seconds, or loaded for 10 minutes. | `step`: `make` or `state` |
| `crashed` | The helper of the plugin ended. | `signal` or `code` |
| `refused` | The plugin said that it can't load, for example with no license. | `words`: what the plugin said |
| `not_found` | The plugin file is not there any more. | |
| `broken` | paw could not start the helper, or did not understand it. | `words` |

### Load in the background

- When a project opens or you add a plugin, the device shows immediately, with the status `loading`, and its helper makes it, four plugins at a time.
- The plugins load in the order that the song needs them. Effects load first, then the instruments of the part under the cursor, then the instruments of the parts that play next from the playhead, then the parts that play nothing after the playhead, and the muted parts last. When you start to play, the plugins that wait take the order again from the playhead.
- When the plugin is ready, it gets its saved state, and paw sends the event `device.ready`. The events `device.ready` and `device.stopped` give in `left` the count of plugins that still wait or load.
- After a project opens, the status line shows the loads as `loading 12/30`, and one message says the result when the last ends: `30 devices are ready (41 s)`, or `28 devices are ready, 2 stopped: :plugins.restart tries them again, :copen lists why`. When you open another project, or remove the devices that still load, the count ends with no message.
- `:device.restart` tries a device that failed or stopped again.
- `:plugins.restart` (`paw.plugins.restart()` in Lua) restarts each device of the project that failed or stopped, and says `restarting 9 stopped devices: they load in the background`. When the last of them ends, one message says `9 devices are running again`, or `7 devices are running again, 2 stopped again: :copen lists why`. While the plugins of an open still load, the restarted devices join that count, and the one message of the open says the result. With no such device, it says `no device has stopped`. It is not an undo step.
- [The quickfix list](quickfix.md) has an entry for each device that failed, with the reason. When the process of the plugin ended, `:log` shows what the plugin printed.
- A device with the status `loading`, `failed` or `stopped` keeps the state that it had when the project opened, and a save writes that state back with no change.
- A render loads its own copy of each plugin in the background, and it plays when each copy is ready. It refuses to start if paw cannot make a copy, and names the device. See [Before a file plays](export.md#before-a-file-plays).
- A script run with `-l` waits for each plugin that it adds, unless it calls `paw.api.load_apart(true)`.

### Plugins that are not installed

A plugin that is not installed stays in the project. paw shows it by its name, as `missing` ("not installed"), with its saved state and parameter values. The chain does not use it, and a save writes it back with no change, and on a computer where the plugin is installed, it is the plugin again.

### Offline devices

paw does not make an offline device, so it has no process and no sound, and the chain does not use it. The device keeps its state and parameters, and the project saves the offline flag.

| Way | Effect |
| --- | --- |
| `o` in the devices view, `:device.offline` | Set the selected device offline, or online again. |
| `device:set_offline(true)` | The same in Lua. |
| the plug button on the card of a plugin | The same in the graphical window. An offline card says so, and has an Online button. |
| `:plugins.online` | Set every offline device online. |
| `:plugins.restart` | Restart each device that failed to load or stopped. |
| `:plugins.offline` | Set every plugin offline, which means CLAP, LV2 and VST3 plugins and devices written in Lua. |

To open a project with its plugins offline, use one of the ways in this table.

| Way | Example |
| --- | --- |
| command line | `paw --plugins-offline song` |
| Ex | `:edit song offline` |
| Lua | `paw.open(path, { plugins_offline = true })` |
| recovery | `Ctrl-o` on an entry of `:recover`, or `:recover 1 offline` |

The ways above also set the devices written in Lua offline, because they run code in a process of their own, as a plugin does, while the devices that come with paw stay online. The project saves the offline flags that these ways set.

### Plugins that failed to load

If a plugin hangs or crashes while a project opens, paw records the failure. A plugin that refuses, for example a state whose sample file is gone, a plugin whose file is gone, and a fault of paw are not recorded, so the next open tries them again. The record is next to the other state of the project (`$XDG_STATE_HOME/paw/projects/`), not in the project file. The next time that the project opens, that plugin is offline and a message says so, and `:edit song online` opens the project with all its plugins. When the plugin loads, paw forgets the failure.

## Attachments and ARA

An extension can load a native library that takes each CLAP plugin that paw makes, with `paw.plugins.attach(path)`. See [Attachments](attachments.md). The [ara](../../extensions/ara/README.md) extension hosts ARA plugins in this way.

`paw.api.device_types()` gives the `features` of each plugin, which are the CLAP features or the VST3 subcategories. An ARA plugin has the CLAP feature `ara:supported`, and paw reads the features when it reads a plugin file.

## Lua devices

Devices written in Lua also run in a helper process. See
[Lua devices](lua-devices.md).

## The sampler extension

`extensions/sampler` gives `paw sampler` (`clap:dev.paw.sampler`), which plays SFZ and Decent Sampler instruments and gives sampler parts. A MIDI 2.0 attribute or a keyswitch selects the articulation of each note. See its [README](../../extensions/sampler/README.md).
