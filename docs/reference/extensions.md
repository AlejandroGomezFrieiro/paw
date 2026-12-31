# Extensions

<!-- tags: extensions-extensions -->

An extension is a directory of Lua that paw loads, and the page below describes how paw loads it and what it can register. [About the core and extensions](../explanation/about-core-and-extensions.md) explains why the line between the core and the extensions is where it is.

## Bundled extensions

Each extension has a README. Its pictures are in `extensions/<name>/images`, and the scenes in its `images/make` make them (`nix run .#gifs -- <name>`).

| Extension | What it adds | Needs |
| --- | --- | --- |
| [`ara`](../../extensions/ara/README.md) | ARA plugins on audio parts: the plugin reads whole clips (Melodyne, audio to MIDI), and its edits stay in the project | `native` |
| [`articulations`](../../extensions/articulations/README.md) | the articulation of each note as its MIDI 2.0 attribute, with names for each instrument from `.art.toml` maps, and keyswitches for MIDI 1.0 instruments. Maps from SFZ, Decent Sampler, folders and Reaticulate banks, and maps of plugins (MODO BASS 2, SINE Player) that bind themselves | none |
| [`chainlsp`](../../extensions/chainlsp/README.md) | chain-lsp, the language server of the chain language, in `paw.lsp`: diagnostics of the chain files of the project | `processes` |
| [`columnplus`](../../extensions/columnplus/README.md) | an example that personalizes the part column: a color strip, clip counts, signs for takes and frozen parts, other fold glyphs | none |
| [`comments`](../../extensions/comments/README.md) | comments on the timeline: a kind of clip that holds notes in words at their beats, and the smallest example of a kind of clip | none |
| [`continue`](../../extensions/continue/README.md) | a small completion source: how the phrase before the cursor in the piano roll can continue | none |
| [`doctor`](../../extensions/doctor/README.md) | a guided check of the hardware (audio, MIDI, recording, plugins), with a written report, also from the shell | `ffi` |
| [`drums`](../../extensions/drums/README.md) | drum parts in one step, and a grid of the pieces of the kit by name | none |
| [`interop`](../../extensions/interop/README.md) | opens and writes REAPER projects and DAWproject files (Bitwig Studio, Studio One, Cubase) with `:e`, `:import` and `:export`; the example of how to add a format of files | none |
| [`launcher`](../../extensions/launcher/README.md) | the clip launcher: slots and scenes in the session view, launched on the beat while the song plays, and a capture of the performance into the timeline | none |
| [`luafx`](../../extensions/luafx/README.md) | devices written in Lua, to use and to copy | `ffi` |
| [`midilsp`](../../extensions/midilsp/README.md) | MIDI LSP, the language server for music, in `paw.lsp`: diagnostics of voice leading with fixes, the chords it hears, suggestions | `processes` |
| [`mixdiag`](../../extensions/mixdiag/README.md) | measurements of the mix (LUFS, true peak, phase), as findings to jump to | none |
| [`musicops`](../../extensions/musicops/README.md) | musical operators: humanize, strum, arpeggiate, scales | none |
| [`notation`](../../extensions/notation/README.md) | a MIDI clip as staff notation, in the terminal and in the graphical window | none |
| [`pattern`](../../extensions/pattern/README.md) | clips written as patterns of text, as in TidalCycles | none |
| [`plugstate`](../../extensions/plugstate/README.md) | the models, impulse responses and instrument files of plugins, set without their windows, and snapshots of the state of a device | `ffi`, `processes`, `network` |
| [`projdiff`](../../extensions/projdiff/README.md) | the changes between two versions of a project, and three-way merges for git | `processes` |
| [`rulerplus`](../../extensions/rulerplus/README.md) | an example that personalizes the bar labels of the ruler: phrase marks, the chord and the key, signed relative bars | none |
| [`sampler`](../../extensions/sampler/README.md) | the sample player of paw, a CLAP plugin written in Rust | `native` |
| [`sections`](../../extensions/sections/README.md) | named sections of the song as text objects, and edits by section | none |
| [`snippets`](../../extensions/snippets/README.md) | a set of snippets to start with: chords, parts and voices | none |
| [`tutor`](../../extensions/tutor/README.md) | a course for new users, inside the program | none |
| [`undotree`](../../extensions/undotree/README.md) | a window on the undo tree, named checkpoints, A/B comparison | none |
| [`utau`](../../extensions/utau/README.md) | singing synthesis: vocal parts that sing in the piano roll, the device that plays the voice and the engine that sings | `ffi`, `processes`, `native` |
| [`vinput`](../../extensions/vinput/README.md) | virtual inputs: a guitar heard as MIDI through gdi2m, as a port that any part takes | `processes` |

The manifests of doctor, drums, mixdiag, notation, plugstate and tutor name their commands, keys and views, so `paw.ext.use` makes them wait for their first use ([Load on first use](#load-on-first-use)). The other extensions load at once, for example articulations, which sends keyswitches while the song plays, and the extensions whose devices a project needs when it opens.

`crates/paw-mcp` is not an extension, but it is also outside the core. It is a Model Context Protocol server in front of the control socket.

## Files

An extension is a directory or a single file in `~/.config/paw/extensions`:

```
extensions/euclid/init.lua      runs at startup
extensions/euclid/manifest.lua  what it is and what it needs (optional)
extensions/euclid/lua/          on the require path
extensions/euclid/devices/      devices written in Lua
extensions/euclid/README.md     its page of :help
extensions/euclid/doc/*.md      more pages of :help
extensions/euclid/skills/       skills that paw-mcp gives an agent
extensions/clock.lua            an extension in one file
extensions/scale.tl             an extension in one file, in Teal
```

Each Lua file can also be a file of Teal (`init.tl`, `lua/euclid/rhythm.tl`, `scale.tl`) or of another language that `paw.lang.add` registers. paw compiles the file when it loads it and keeps the Lua in `~/.cache/paw/lang`. The Teal compiler runs in a process of its own (`paw lang`), so the first load of a new or changed Teal file waits for that process.

The Teal files of the bundled extensions were compiled when paw was built, and paw loads their Lua from the folder that `PAW_LANG_BUILT` names. A load of a file of Teal does not check the types, so a file with type errors still loads, and `:checkhealth teal` lists the errors. `manifest.lua` stays Lua. [How to write an extension in Teal](../how-to/write-an-extension-in-teal.md) has the steps.

| Name | Effect |
| --- | --- |
| `paw.lang.add(ext, spec)` | registers a language whose files end in `.ext`: `spec.compile(source, path)` or `spec.command` (`"fennel --compile %s"`) makes the Lua |
| `paw.lang.loadfile(path)` | loads a file of Lua or of a registered language |
| `paw.lang.check(files, opts)` | checks the types of `.tl` files, with `tlconfig.lua`, in processes of the Teal compiler (one for each 64 files, or `opts.batch` files), and returns the errors, sorted by file and line. With `opts.loader`, it finds the modules as a load does, in place of `tlconfig.lua` |
| `paw.lang.loaded` | the files in a registered language that paw loaded, by path |

Files in `~/.config/paw/lua/` replace the built-in modules with the same name, so you can replace any part of the runtime.

The `skills` folder holds one folder for each skill, with a `SKILL.md` in it. While the extension is loaded, `paw-mcp` gives each of these skills to an agent, as it gives the skills of the core, and the unload takes them away. [The skills of paw-mcp](../../crates/paw-mcp/README.md#skills) tells how to write one.

## Load and unload

| Name | Effect |
| --- | --- |
| `paw.ext.use(name or path, spec)` | loads an extension, or makes it wait for its first use when its manifest or `spec` gives triggers ([Load on first use](#load-on-first-use)). A name alone is a bundled extension |
| `paw.ext.load(path)` | loads an extension from a directory, a `.lua` file or a `.tl` file now |
| `paw.ext.load_bundled(name)` | loads a bundled extension by name now |
| `:ext.load name` | loads a bundled extension, or one that waits, now. Tab completes the names, and those that wait come first |
| `:extensions` | lists the extensions that loaded, with the version, what loaded each one, what each registered, and the error of each extension that failed. It also lists the extensions that wait, with what each waits for |
| `paw.ext.unload(name)`, `:ext.unload name` | unloads an extension |
| `paw.ext.unload(name, { force = true })`, `:ext.unload! name` | unloads an extension when its devices are on parts |
| `paw.ext.loaded[name]` | the entry of a loaded extension: `version`, `ok`, `error`, and `loaded_by`, the words that say what loaded it (`at start`, `paw.ext.use`, `:ext.load`, `:notation`, `<leader>nn`, `event project.loaded`, `kind film`, `view tutor`, `format musicxml`, `required by tutor`) |
| `paw.ext.lazy.waiting[name]` | the record of an extension that waits for its first use, with its `triggers` |
| `paw.ext.bundled()` | the names of the bundled extensions: in `extensions` of the folder that `PAW_HOME` names, else under the working directory, else in `extensions` of the `share/paw` folder beside the program or of the source tree of the program |
| `paw.ext.provides(name)` | what an extension registered |

A command of an extension that is not loaded tells you so, instead of saying "no command". `:help name` and the extension picker (`:pick extensions`) say whether an extension is loaded, waits for its first use, or failed. Extensions have no separate interface. An extension is Lua that calls `paw.command`, `paw.keymap.set`, `paw.on` and `paw.ui.view` in the same way as a configuration does. [How to load an extension](../how-to/load-an-extension.md) gives the steps.

### Load on first use

An extension can wait until you first use it, so that paw starts faster. Its manifest, or the `spec` of `paw.ext.use`, names the triggers. Until a trigger comes, paw puts a stub in place of each command, key, view and file format, and the extension's code doesn't run.

| Trigger | Value | The extension loads when |
| --- | --- | --- |
| `cmd` | a name, or a list of names and of `{ name, desc = ... }`. A name that ends in `*` is a prefix (`"notation.*"`) | you run the command. Its stub completes and shows in `:help` with `desc`, or with the description of the manifest |
| `keys` | a key, or a list of keys and of `{ lhs, mode = "n" or { "n", "x" }, view = name, desc = ... }` | you press the key. Its stub shows in the key hints with `desc` |
| `event` | the name of an event, or a list of names or patterns (`"project.*"`) | paw sends the event. The handlers of the extension get the event that loaded it |
| `kind` | a key of a registry, or a list of them. A name alone is a kind of clip or of part. `{ registry = "pickers", key = "film" }` is a key of any registry, by the `kind` of the registry | paw asks the registry for that key, for example when a project with a clip of that kind opens |
| `view` | the name of a view, or a list of them | the view opens |
| `format` | the name of a format, or a list of names and of `{ name, desc = ..., extensions = { "musicxml" }, import = true, export = true, project = true }`. `import`, `export` and `project` say what the format does, as in `paw.formats.register`. Without `import` and `export`, it does both. Without `extensions`, the name is the ending | `:open`, `:import`, `:edit` or `:export` gets a file with one of the endings. The format that the extension then registers opens or writes the file. Until then, `:help formats` lists it with `desc`. When the extension doesn't load, another format of the same ending takes the file |
| `lazy` | `false` | at once, even when the manifest gives triggers. `true` with no trigger waits for `:ext.load` |

The first use loads the extension and then does what you asked. The command runs with its range, count and arguments, and the key runs with its count and register, and both are one step that `u` undoes. If the extension fails to load, paw says why once, and the stubs stay.

A project whose clips have a kind of a waiting extension opens and plays as it was saved. The kind loads the extension while the project opens, and opening it isn't a step to undo.

`paw.ext.use` takes the triggers of `spec` in place of those of the manifest, field by field. The extensions in `~/.config/paw/extensions` and the extensions that Nix packaged go through `paw.ext.use` too, so those with triggers wait. `paw.ext.load` always loads at once.

```lua
paw.ext.use("notation")                                  -- the triggers of its manifest
paw.ext.use("drums", { lazy = false })                   -- now
paw.ext.use("mixdiag", { keys = { "<leader>ma" } })      -- only this key
paw.ext.use("~/code/euclid", { cmd = { "euclid.*" } })   -- one of your own
```

### What an extension owns

paw records all that an extension registers while it loads, which includes the following:

- commands, keys and key groups, the lines of the key bar (`paw.ui.keybar.set`), views, buffer types, kinds of text buffer, and kinds of part
- picker sources, query fields, fields and views of `:s` and `:g`, completers, status line components, and grep sources
- the components and signs of the part column and the components of the bar labels (`paw.partcolumn`, `paw.ruler`), the bands under the ruler of the window (`paw.frontend.bands`), the keys of insert mode in the arrange view (`paw.insert`), and the parts and the keys of paw that it changes with `set`
- curve providers, address schemes, completion sources, layers, language servers with their subjects and dialects (`paw.lsp.config`, `paw.lsp.subject`, `paw.lsp.adapter`), health checks, hooks (`paw.on`), options, and timers (`paw.every`, `paw.defer`)
- its directory of devices written in Lua, and the plugin directories that it adds (`paw.plugins.add_dir`)
- the keys that it takes with `paw.ui.grab_keys`, and the messages that it takes with `paw.messages.push_sink`

paw also records what the extension registers later, from a command, a handler or a timer of its own. An entry belongs to the extension when a function of its files is in the entry, or when its code made the entry, and a key mapped from its code shows this in `map.ext`. A timer that the core starts while an extension loads belongs to the core.

`:extensions` lists what an extension owns, and `paw.ext.unload` and `paw.ext.provides(name)` use the same record. A command or a key tells its owner (`spec.ext`, `map.ext`), and `:help` uses this.

Two extensions can map the same key in the same view, or define the same command, and then the extension that loads last wins. `:checkhealth extensions` gives a warning for each such entry. To choose the other one, load the extensions in the other order, or map the key again in `init.lua`: your own mapping wins over the mapping of any extension, also one that loads after `init.lua`.

An extension can also map a key of the core again. When the new mapping has a different description, `:checkhealth extensions` gives a warning, because a key has the same meaning in every view. A mapping that keeps the description gives no warning, for example when it adds to the action of the core, such as Enter on a vocal part.

### Registries

A registry holds entries by name and records which extension put each entry there. The functions that make an entry, such as `paw.command` and `paw.ui.view`, put it in its registry, and you read an entry with `get`, for example `paw.ui.views:get("pianoroll")`. paw has the following registries.

| Registry | Entries |
| --- | --- |
| `paw.commands.specs` | commands, by name |
| `paw.commands.completers` | completers of command arguments |
| `paw.ui.views` | views |
| `paw.layout.types` | buffer types |
| `paw.textbuf.kinds` | kinds of text buffer |
| `paw.kinds.streams` | kinds of stream |
| `paw.part_kinds.kinds` | kinds of part |
| `paw.heads.heads` | heads of parts |
| `paw.heads.pieces` | pieces that heads draw with |
| `paw.clip_kinds.kinds` | kinds of clip |
| `paw.modifier_kinds.kinds` | kinds of modifier |
| `paw.nest.kinds` | kinds of subproject |
| `paw.meta.keys` | the keys of `meta` that a module declares |
| `paw.ui.roles` | roles |
| `paw.pick.sources` | picker sources |
| `paw.status.components` | status line components |
| `paw.status.work` | work in the background that the status line shows, such as a measure of the mix: `function()` gives `{ label, fraction }` or nil |
| `paw.query.fields` | query fields, by kind and name (`"note pitch"`) |
| `paw.query.marks` | what gives the marks of a note, by a name: `function(note, clip)` gives `{ art = { "staccato" }, text = "pizz." }` or nil. Queries (`note[art=...]`), `:vimgrep` and the pickers find a note by its marks, and the score draws the marks of the other entries. The notation extension gives the marks written in the score, and the articulations extension gives those of each note's articulation |
| `paw.ex.fields` | fields of `:s` and `:g` |
| `paw.ex.views` | views of ranges |
| `paw.partcolumn.components` | components of the part column |
| `paw.partcolumn.signs` | signs of the part column |
| `paw.ruler.rows` | rows of the ruler |
| `paw.extmarks.namespaces` | namespaces of marks on the ruler |
| `paw.insert.kinds` | keys of insert mode in the arrange view |
| `paw.grep.sources` | grep sources |
| `paw.curves.providers` | curve providers |
| `paw.keymap.mappings` | keys, by mode, view and key (`"n arrange <localleader>e"`), where the view is `global` for a key of every view |
| `paw.keymap.group_registry` | names of key groups, by view and prefix (`"global <leader>m"`) |
| `paw.events.hooks` | hooks of `paw.on`, by their handle |
| `paw.timers.waiting` | timers of `paw.every` and `paw.defer`, by their handle. A timer belongs to the extension whose files made its function |
| `paw.option.defined` | options that `paw.option.define` defined, by name. When an extension unloads, the definition that it replaced comes back, or the option goes with its value |
| `paw.lsp.configs` | language servers, by name |
| `paw.formats.registry` | file formats, by name |
| `paw.health.checks` | health checks, by name |
| `paw.lang.compilers` | languages, by the end of their file names |
| `paw.complete.sources` | completion sources |
| `paw.address.schemes` | address schemes |
| `paw.learn.triggers` | kinds of controller button for `:learn` |
| `paw.harmony.compasses` | sources of the keys that an instrument plays (`paw.harmony.compass`) |
| `paw.ui.layer_registry` | layers of views, by view, part and name (`"arrange header mine"`) |
| `paw.editor.editors` | editors of clips, by name (`paw.editor.define`) |
| `paw.editor.layers` | layers of the note editors, by name (`paw.editor.layer`) |
| `paw.ui.keybar.registry` | lines of the key bar, by view and mode (`"arrange n"`) |
| `paw.roll_draw.keys` | keys of the pencil |
| `paw.frontend.bands` | bands under the ruler of the window |
| `paw.plugins.dirs` | plugin directories |
| `paw.luadev.dirs` | directories of devices written in Lua |

A module or an extension that takes entries from other extensions can make its own registry, and then `:extensions`, `paw.ext.provides` and `paw.ext.unload` work with it without any other change.

| Name | Effect |
| --- | --- |
| `paw.registry.new(kind, title, options)` | makes a registry. `kind` is its name in `paw.ext.provides`, and `title` is its name in `:extensions`. `options.label(key, value)` gives the words for an entry, or nil to leave it out of `:extensions`, and `options.changed(key, value, old)` runs after the entry at a key changes or goes away, with the entry that was there before |
| `reg:put(key, value)` | puts an entry at `key`. Its owner is the extension whose code calls `put`, or no extension for the core and your configuration |
| `reg:get(key)` | gives the entry at `key`, or nil |
| `reg:remove(key)` | takes away the entry at `key` and gives it. The entry that it replaced comes back |
| `reg:entries()` | gives all of the entries by key, in a new table |
| `reg:owned_by(name)` | gives the keys of the entries that the extension `name` put, sorted |
| `reg:put_by(key, name)` | gives the entry that the extension `name` put at `key`, and the entry that it replaced |
| `reg:label(key, value)` | gives the words for an entry, as `:extensions` shows them |
| `paw.registry.all()` | gives each registry, in the order they were made |

An entry that one extension puts over the entry of another extension or of the core does not delete the old entry. When the new entry goes, with `remove` or when its extension unloads, the old entry comes back. When the extension of the old entry unloads first, only its own entry goes, and the new entry stays. `:checkhealth extensions` gives a warning when an extension puts an entry over the entry of another extension.

In Teal, a registry has the type of its entries:

```lua
local registry = require("paw.registry")
local styles: registry.Registry<Style> = registry.new("styles", "note styles")
styles:put("swing", { amount = 0.6 })
```

### Unload

`paw.ext.unload(name)` removes all that the extension owns, in the following order.

- paw removes its hooks and stops its timers first, so that its code does not run while paw removes the rest.
- paw restores what the extension replaced, which is a key of the core that it mapped again, a command that it defined again, an option of the core with a different default, and a component of the part column or of the bar labels that it changed.
- Its options go, with their values, and its timers stop.
- paw gives back the keys and the messages that it took. When another extension held them before, that extension has them again.
- paw no longer offers its devices in Lua and the plugins in its directories, and a script with the same name in another place takes their place.
- paw forgets its modules, so when it loads again, it runs from the start.
- paw sends `ext.unloading` and `ext.unloaded`.

paw does not unload an extension in two cases.

- Another loaded extension requires it.
- Its devices are on parts. paw names the devices and the parts, and `:ext.unload! name` unloads the extension anyway. The devices stay and play until you remove them, and a project saved with them opens without them when the extension is not there.

`:reload` starts the full runtime again and does not need this.

## Manifests and versions

An extension can describe itself in a `manifest.lua` beside its `init.lua`. The file returns a table, and each bundled extension has one.

```lua
return {
  name = "euclid", version = "1.2.0",
  description = "Euclidean rhythms as clips",
  requires = { paw = "^1.0", sections = ">=0.1" },   -- the API, and other extensions
  optional = { notation = "*" },                    -- extensions it uses when they are there
  provides = { "rhythms" },                         -- names that other extensions can require
  needs = { "processes" },                          -- what the build of paw must have
  cmd = { "euclid.*" },                             -- it waits for its first use
}
```

- `paw.api.version` is the version of the Lua interface (`1.0.0`). Its minor number increases when something is added, and its major number increases when something is removed or changed.
- `requires` gives the versions that the extension works with. `paw` is the API, and any other name is an extension, or a name in the `provides` of an extension.

| Requirement | Matches |
| --- | --- |
| `>=1.2`, `>1`, `<=2`, `<2.0`, `=1.2.3` | the comparison |
| `^1.2` | the same first number, 1.2 or more |
| `~1.2` | the same first two numbers |
| `1.2` | as `^1.2` |
| `*` | any version |
| `>=1.2, <2` | all of the requirements |

Before an extension runs, paw loads what it requires (first from beside it, then from the bundled extensions) and checks every version. paw does not run an extension whose requirements are not met, and `:extensions` and `:checkhealth extensions` give the reason. When a required extension isn't there, the message says where to put it, for example `needs the extension sections, which is not to be found: put it beside euclid, or in ~/.config/paw/extensions`.

`optional` names the extensions that the extension uses when they are there, with the versions it works with, in the same form as `requires`. When both load from one folder, or are both packaged, the optional extension loads first. An optional extension that isn't there, or that waits for its first use, isn't an error, and a loaded one of another version gives a warning. You can unload an optional extension while the other extension stays loaded, so the extension must work without it. The bundled extensions articulations, interop, musicops and tutor name their optional extensions.

The fields `cmd`, `keys`, `event`, `kind`, `view` and `lazy` give the triggers that the extension waits for, as [Load on first use](#load-on-first-use) describes.

`meta` lists the keys of `meta` that the extension keeps, as `{ "notation", title = "...", version = 1, written = { ... }, times = { ... } }`. paw knows them from the start, also while the extension waits for its first use. `written` names the fields that hold the written time of a note, and `times` the lists that hold beats of a clip (see [Project objects in Lua](lua-objects.md)).

`needs` lists the features of the build that the extension uses. `paw.api.build()` gives what the running build has, as `{ vm, features }`. `vm` is the Lua that runs the code, `luajit` on Linux and `lua52` in the web build.

| Feature | The extension uses |
| --- | --- |
| `ffi` | LuaJIT's `ffi` library, for example in devices written in Lua |
| `processes` | helper programs, through `paw.api.proc_spawn`, `io.popen` or `paw.lsp` |
| `network` | requests over the network |
| `native` | a part that Nix builds, such as a plugin or a library |

paw does not run an extension whose `needs` names a feature that the build doesn't have, and a name that paw doesn't know counts as missing. `:extensions` and `:checkhealth extensions` say what is missing, for example `needs ffi and native, which this build of paw does not have`. Each bundled extension declares its `needs`, and the table of [bundled extensions](#bundled-extensions) lists them.

An extension that works without a feature, but has one part that uses it, leaves the feature out of `needs`. The part checks `paw.ext.build_has(feature)` and says what is missing when it can't run. For example, notation's filter `!` with a shell command needs `processes`, and in a build without them it says so, while the named filters and the rest of notation still work.

`needs` isn't a security sandbox. paw only reads the list before it loads the extension, and an extension that is loaded can still call any function that the build has.

`paw.ext.satisfies(version, want)` checks a version, and `paw.ext.manifest(path, name)` reads a manifest.

## The time limit of Lua

paw stops Lua that uses more than two seconds of processor time and does not return. The limit applies to a handler of a key, a command, an event handler, a timer and the drawing of a view, and also to a request on the control socket (`paw ctl`, the graphical window, the MCP server). The error names the code, for example `the key gZ (…) ran for more than 2 s without returning, and was stopped`, and the program continues.

| Name | Effect |
| --- | --- |
| `paw.opt.lua_limit` | the limit in milliseconds of processor time. 0 is no limit. Default 2000 |
| `paw.limit.unhurried(fn, ...)` | runs `fn` without the limit, for work that is known to be long |
| `paw.limit.within(ms, name, fn, ...)` | runs `fn` with a shorter limit, and gives its error to the caller |
| `paw.api.limit_async` | tells if the build can stop compiled loops |
| `paw.api.cpu_ms()` | the processor time of the thread that runs Lua, in milliseconds: the clock of the limit |

- The limit counts the processor time of the thread that runs Lua. While the kernel waits, for example for a render or a measure of the mix, the code uses no processor time. Other programs on a busy computer change the processor time much less than the time on the wall.
- Work that the kernel does for the code doesn't count either: the read and the save of a project, the start of a plugin, a job that the code waits for, and the turns of `paw.wait`. Code that runs in those turns, such as a timer, has a limit of its own.
- A file of another program that you open, bring in or write, such as `:w song.rpp` or `:export song.dawproject`, gets five minutes of processor time (`paw.opt.format_limit`), because a big song takes longer than two seconds to read or write. A format that loops is still stopped then. When the work runs past `paw.opt.lua_limit`, the status row says `writing song.rpp…` until it ends, unless the format shows its own progress with `opts.progress`.
- Code that waits for paw uses no processor time, so the limit can't stop it, for example code that waits for a plugin that doesn't answer. After `paw.opt.stall_ms` (10 seconds) of such a wait, paw writes one line to the log with the name of the code and the function of `paw.api` that it waits in, for example `stall: the key gZ waited 10.0 s in paw.api.device_add and used no processor time`. The message line shows the same warning when the code returns.
- `:lua` that you type gets one minute, and so does a file that you run with `:luafile {file}`, as in Vim. When the file stops on an error, the message line names the file and the line, for example `fade.lua stopped at line 3: no part`. A relative name is in the folder of the project, or the folder of `:cd`, so when the file isn't there, the message names its full path and that folder, which `:pwd` shows too. Scripts that run with `-l` have no limit.
- `paw.opt.budget_ms` is a much shorter time that warns and doesn't stop the code. See [The budget of a callback](lua-other.md#the-budget-of-a-callback).
- A build without `LUAJIT_ENABLE_CHECKHOOK` uses a count hook, and code that is not part of the runtime then runs in the interpreter of LuaJIT.

## The garbage collector

The Lua garbage collector always runs, so that the memory of Lua stays near what your code keeps.

| Call | Effect |
| --- | --- |
| `collectgarbage("stop")` | an error |
| `collectgarbage("setpause", n)` | an error when `n` is over 400 |
| `collectgarbage("setstepmul", n)` | an error when `n` is under 100 |
| `require("paw.collector").measure(fn)` | runs `fn` with the collector stopped, and gives the kB that the heap grew |
| `require("paw.collector").allocated_kb()` | the kB that Lua allocated since the Lua state started, with what the collector freed. A reload of the Lua state starts the count again. The difference of two calls is what the code between them allocated, with the collector on |

The collector works faster when the memory of Lua is over half of `paw.opt.lua_memory`, and after a key that left much garbage it frees the memory between keys.

## The memory cap of Lua

paw stops Lua code that takes the memory of Lua past `paw.opt.lua_memory` (1024 MiB). The cap applies to the same code as the time limit. The error names the code and the cap, for example `the key gZ (…) took the Lua heap past 1 GiB, and was stopped`, and the program continues.

- paw stops the code at its next line of Lua. One call of C or of `paw.api` can allocate any size before that, for example `string.rep` with a large count.
- The cap works with `paw.opt.lua_limit = 0` too.
- After the first stop, Lua can use a little more memory and no further until the memory is under the cap again: 64 MiB, or a quarter of a cap under 256 MiB. Later stops give no more.
- When the memory passes the cap, the next key, command, event handler or timer first runs the collector. When the data that Lua keeps stays over the cap, the Lua heap is full, and the message row says so:
  - paw keeps the screen as it was and draws only the status row and the message row. Views and status components do not run.
  - Only `:`, the command line, `:w`, `:wa`, `:wq`, `:x`, `:wqa`, `:xa`, their forms with `!`, `:q` and `:q!` run, with the event handlers and hooks that they start, for example those of a save. `:` opens the command line also over a menu or `:step.learn`: it gives them `Esc` first, so they end. A paste goes into the open command line. The message row shows the prompt as you type it. The command line does not complete or preview as you type, but `<Tab>` still completes.
  - Each other key, click or paste shows on the message row again that the heap is full. Other commands, event handlers and hooks do not run.
  - A timer of `paw.defer` waits, and runs when the heap is no longer full. So does the next slice of a job of `paw.slices`. A timer of `paw.every` skips its ticks until then.
- Save the project and quit.
- `paw.limit.reserve(fn)` marks the function of a command of your own, its `run`, so that the command runs while the Lua heap is full, for example a command that saves data. Only commands run in the reserve: a timer, an event handler and a view of your own do not. It gives `fn` back.

## Views in the graphical window

A view that an extension registers with `paw.ui.view` and draws in cells works in the graphical window with no more code. The window offers it under More, and `:view.window name` opens it. The window draws it the way the terminal does, with its keys and its `on_mouse`. "Views in windows of their own" in [The graphical window](window.md#views-in-windows-of-their-own) describes this, and [Views that paint](window-lua.md#views-that-paint) describes `paint`.

| Field of the view | Effect |
| --- | --- |
| `title` | its name in the menu |
| `window = false` | the window does not offer it |
| `paint(g, ctx)`, `pointer(e)` | the window paints the view in pixels with `paw.canvas`. The terminal continues to draw `render` |
| `painted = "name"` | a second view, painted, beside the view of the terminal. The painted view has `window = false`. More offers it under the title of the view of the terminal |

A painted view gets `hover` events in `pointer`, which are pointer moves over the window with no button pressed. The undo tree and the mix report use this in `paint.lua` beside `view.lua`.

Braille in a view of cells, or in `g:mono`, shows as dots in the window. A layer of the arrange view in the terminal goes into the ruler of the window as a band (see [`paw.frontend.bands`](window-lua.md#pawfrontendbands) and [Bands under the ruler](window.md#bands-under-the-ruler)).

## Health checks

`:checkhealth` runs the checks of the program and of the extensions, in the same way as in Neovim. Each result is OK, WARN (it may not be correct) or ERROR, with advice under it, and `:checkhealth audio ffmpeg` runs only those checks.

| Check | What it checks |
| --- | --- |
| `paw` | the program and its Lua |
| `audio` | the audio engine and MIDI |
| `plugins` | the plugin host |
| `ffmpeg` | `ffmpeg`, for compressed renders |
| `terminal` | pictures in the terminal |
| `window` | the OpenGL renderer of the graphical window: the graphics card or the processor, and what to do about the processor |
| `fonts` | the fonts that the graphical window uses when its own font has no glyph |
| `extensions` | the extensions, their versions and their requirements |
| `teal` | the type errors of the configuration and the extensions in Teal |
| `derived` | the data that paw reads from the project, such as the chords of the song: for each kind, how many values, the memory and its limit, and how many paw made again |

The utau extension checks its engine, and the sampler extension checks its plugin. An extension adds its own check, as in this example.

```lua
paw.health.register("euclid", function(h)
  h.ok("patterns loaded")
  if not paw.ext.loaded.sections then h.warn("no sections", { ":ext.load sections names them" }) end
end, { desc = "Euclidean rhythms" })
```

- `h.ok(text)`, `h.info(text)`, `h.warn(text, advice)` and `h.error(text, advice)` report, and advice is a line or a list of lines.
- A check that fails shows as an error of its own.
- `paw.health.run(name)` and `paw.health.check(names)` return the results as data.

`:doctor` (the doctor extension) is a different feature, which is a guided check of the hardware with a person.

## What the core gives an extension

The core has parts that let an extension own a full feature, and the utau extension uses all of them.

### Devices in Lua

`devices/` holds devices written in Lua (see "Writing a device in Lua" in [Devices](devices.md)). Each device runs in a helper process with its own LuaJIT state, so a device that fails stops alone.

- `paw.api.device_call(device, method, data)` sends data to the `dev.call` of one device.
- `paw.api.device_post(kind, topic, data)` sends data to every device of a kind, which means the devices that exist and each device made later. The devices of an offline render get it before their first block.
- `paw.api.device_sound_changed(device)` tells paw that a device plays something
  else with no edit of the project, for example because it read a file again.
  Without it, the next render can name the part as one that plays at random.
- Large data goes in files. A device maps a file with `dsp.map(path)`, and all the devices that map a file share it.

### Kinds of part

`paw.kinds.define("part", name, spec)` defines a kind of part.

| Field | Value |
| --- | --- |
| `title` | the name of the kind |
| `letter` | shown in the part header before the name |
| `head` | the name of the head that draws the header of its parts (see [Heads of parts](#heads-of-parts)). Without it, or when no extension defines that head, the part has the default header |
| `create(part, args)` | makes an ordinary part this kind, with its devices or a question |
| `editor(clip)` | what Enter, a double click and `:clip.edit` open for its clips. It returns true when it opened an editor |
| `describe(part)` | a few words for `K` and the part header of the graphical window |
| `is(part)` | true for a part of the kind that does not say so |
| `clip_kind` | the kind of clip that `m` in insert mode and `:clip.add` make on a part of the kind, so its clips and its clip lanes are of that kind |
| `strip` | `false` for a part with no strip: a folder that does not sum. It holds parts and no clips, and its parts play where it would play |
| `singer` | a singer that sings the clips of its parts in the piano roll (see [A singer of a kind of part](#a-singer-of-a-kind-of-part)) |

After that, `:part.add <name> [words]`, `:part.new` (a list of every kind), the buttons and menus of the graphical window that make a part, the header, `K` and `:clip.edit` know the kind.

The kind is in the field `kind` of the part, and the project saves it. `:part.kind <name>` sets it and `:part.kind` alone clears it, and each is one undo step. Without the extension, the part is an ordinary part that keeps its kind, its clips, its lanes and its devices, and `K` gives the kind that it was. Vocal parts (utau) and drum parts (drums) are kinds. `paw.part_kinds.add(name, opts)`, `set(part, name, args)`, `clear(part)`, `of(part)` and `describe(part)` are for scripts.

#### A singer of a kind of part

A kind of part with a `singer` gives the piano roll a singer for the clips of its parts, unless a producer in the part graph reads the lane of the clip (see [Lyrics and a singer](piano-roll.md#lyrics-and-a-singer)). The roll knows the singer only by these fields:

| Field | Value |
| --- | --- |
| `meta` | the key of the `meta` of a note that keeps the values of the controls, the name of the kind when not given |
| `controls` | the controls of the singer, as for a producer (see [Derived takes](takes.md#derived-takes)) |
| `switch` | the key of the `record` control whose switch `~` switches |
| `voices` | `1` for a voice that sings one note at a time. Then `c` and `C` in insert mode refuse a chord, and step input takes the highest key |
| `name(part)` | the voice, for the header and `K` |
| `phrases(clip)` | the phrases of the clip, each `{ from = 4, to = 8, state = "sung" }` in beats of the clip, with a `message` for a phrase that failed. The state is `waiting`, `rendering`, `draft`, `sung` or `failed`. Call `paw.editor.controls.changed(part)` when a state changes, and the ruler row `sung` shows it |
| `sing_again(clip)` | sings the clip again for `gR`. It returns true, or false and the reason |
| `audition(clip, note)` | sings one note for `gh` |
| `choose(part)` | chooses the voice for `\S` |
| `pitch_line(clip, from, to)` | the pitch that the voice sang from and to beats of the clip, as points `{ beat, pitch }`. The roll draws it over the notes |

```lua
paw.kinds.define("part", "choir", {
  title = "Choir part",
  singer = {
    meta = "choir",
    switch = "vb",
    voices = 1,
    controls = {
      { key = "vb", kind = "record", fields = { depth = "c" }, toggle = "on" },
      { key = "po", kind = "choice", choices = function(part) return { "en", "es" } end },
      { key = "ph", kind = "phonemes", split = split },
    },
    name = function(part) return "Alto" end,
    phrases = function(clip) return {} end,
  },
})
```

While the clip is on a part of the kind, the keys of the scope `pianoroll.kind.<name>` hold in the roll. Map a key of the kind there, on `<localleader>`:

```lua
paw.keymap.set("<localleader>v", fn, { view = "pianoroll.kind.choir", desc = "Sing the clip with vibrato" })
```

### Heads of parts

A head draws the header of a part in the arrange view. paw has a default head, which shows the name, the switches, the volume, the meter, the input and the sends. A kind of part can name a head of its own in its `head` field, and `paw.heads.define(name, spec)` defines one.

```lua
paw.heads.define("vocal", {
  rows = function(size) return 3 end,
  render = function(ctx)
    ctx:line(0, { "badge", "name" }, { "chips" })
    ctx:text(1, 1, ctx.width - 2, "Kitane", "PartInfo")
  end,
  keys = { { lhs = "s", run = "utau.singer", desc = "Choose the singer" } },
})
```

| Field | Value |
| --- | --- |
| `render(ctx)` | draws the header. `ctx.buf` holds the cells of the header only, without the part column, the stripe and the rule |
| `rows(size)` | the rows that the head asks for, from 1 to 6. `size.width` is its columns, and `size.class` is `narrow` (under 15 columns), `default` or `wide` (23 columns or more) |
| `keys` | keys on `<localleader>`, each with `lhs`, `run` (a command, or a function of the row) and `desc` |
| `describe(subject)` | lines that `K` shows after its own lines |
| `stamp(subject)` | a text of what the head reads outside the project, such as a file. paw reads it when it draws the whole screen, and the header is drawn again when the text changes. A move of the cursor alone doesn't read it, so call `paw.ui.redraw()` when the file changes. A head that reads the cursor (`paw.cursor`) or a level (`paw.audio.level`, `paw.draw.part_peak`) when it draws is drawn again on each move of the cursor and on each frame of the sound, so it costs more than a head that doesn't. To show a level cheaply, use the `meter` and `input` pieces, which paw draws as live parts. A head has one `meter` and one `input` piece |
| `title` | the name of the head |

`ctx` has these functions:

| Function | Effect |
| --- | --- |
| `ctx:line(y, left, right)` | draws one line of pieces, `left` from the left and `right` from the right. When the line is too short, the piece that is least needed goes first |
| `ctx:piece(name, x, y, w)` | draws one piece and returns the columns that it used |
| `ctx:text(x, y, w, words, style)` | writes `words`, cut to `w` columns |
| `ctx:picture(x, y, w, h, key)` | shows a picture of `paw.canvas.image`. Where the terminal shows no images, it shows half blocks, and with `paw.opt.head_pictures` set to `false` it shows nothing |
| `ctx:sub(x, y, w, h)` | a context for some of the cells of the header, such as the columns beside a picture |
| `ctx:hit(x, y, w, h, action, name)` | a click on the cells runs `action`, a command or a function |

The pieces are `name`, `badge` (the letter of the kind), `chips` (the switches `M S R I`), `automation`, `bake`, `volume`, `input_button`, `meter`, `route`, `sends`, `input`, `value` (the value of an automation lane at the cursor, and `read` or `bypass`) and `stack` (the modifiers of a MIDI lane, as `≡ v-10 q16`). `paw.heads.piece(name, spec)` defines another one.

paw draws its own rows with heads of the same kind, defined with the same calls. A head that you define with one of these names replaces paw's head until it's removed:

| Head | Rows |
| --- | --- |
| `default` | a part whose kind names no head |
| `nest` | the return row of a subproject, when its kind names no head |
| `master` | the master |
| `curve` | the row of an automation lane. `ctx.lane` is the lane |
| `tempo` | the row of the tempo lane. `ctx.part` is nil |
| `script` | the row of a derived lane |

`ctx.subject.row` is `merged` on the row of a part, `master`, `lane` on the row of an automation lane, or `tempo`. A head of an automation lane or of the tempo lane that fails is out, and its row shows only the ground.

The rules for a head:

- The height that you set wins over the rows that a head asks for, and when the parts get one row each, a head gets one row too. A head gets more rows than the other parts only when they have 2 rows or more.
- The keys of a head work only while the cursor is on one of its parts. A head can't take a key that paw or the arrange view uses, and `paw.heads.define` gives an error that names the key and who uses it.
- When a switch is on and the head doesn't show it, paw shows it at the right of the header, and `K` says it.
- A head that fails, or that takes longer than `paw.opt.head_limit`, is out until it's defined again. paw says so once, and its parts get the default header.
- Without the extension, the part has the default header, and `K` names the head that it asked for.

### Kinds of clip

`paw.kinds.define("clip", name, spec)` defines a kind of clip, for example a film, lyrics or light cues. A clip of the kind keeps the data of the kind, and the core does not read the data. The kind compiles the data into what the clip plays, which is a MIDI or audio sound, signals and media files. The project saves these too, so the project plays without the extension. In Teal, the spec is `paw.contracts.ClipKind<D>`, and `D` is the record of the data.

The kind tells how its data is saved, and this is the job of the extension.

- `serialize(data)` gives plain data, which is text, numbers, booleans, and lists and maps of them. One text alone is data in a text format of the kind, for example an `.lrc` file. Any other value is an error that names the kind and the place, for example `` kind `film`: .frames[3]: a function is not data ``.
- `deserialize(stored, version)` gives the data back. `version` is the version that the data has in the project, and the kind changes data of an older version here.
- Bytes, for example pictures, sound or video, do not go in the data. They go in media files that `compile` names.

| Field | Value |
| --- | --- |
| `title`, `letter` | the name of the kind, and its letter |
| `can` | what its clips can do, for the commands that need it: a list of words such as `{ "fade", "notes" }`. A new word gets its message with `paw.clip_kinds.capabilities:put(word, "can be cut")`. See [What a command needs](lua-commands.md#what-a-command-needs) |
| `gives` | the stream kind of what the clip plays: `midi` (default), `audio` or a stream kind of an extension |
| `schema` | optional: the fields of the data, as the schema of a parameter gives them, by name. `paw.api.kinds_list` gives it, so a tool outside paw can read and change the data. A kind without a schema is read only for such a tool |
| `version` | the version of the data, 1 if not given |
| `timeline` | `beats` (default) or `seconds`: what the positions in the data count |
| `serialize(data)`, `deserialize(stored, version)` | required: how the data is saved (see above) |
| `ext` | the file extension of data that `serialize` gives as one text, for example `lrc` |
| `create(args)` | gives the data of a new clip |
| `check(data)` | tells what is wrong with the data, or nil |
| `compile(data, clip)` | gives `{ sound, signals, media, length }` |
| `split`, `trim`, `slip` | optional: change the data for these edits. Without them, the clip keeps its data and moves its offset in it |
| `describe(clip)` | a few words for `K` |
| `look(clip, ctx)` | how the arrange view draws the clip (see [The look of a clip](#the-look-of-a-clip)) |
| `editor(clip)` | opens the clip |
| `insert` | a key of insert mode in the arrange view that inserts a clip of the kind. `Enter` after it calls `editor`. See [Insert mode](insert-mode.md) |
| `on_signal`, `chase`, `chase_back`, `on_stop` | for the time when the project plays |

The functions of a kind must be fast, and each one stops after `paw.opt.clip_kind_limit` milliseconds (50).

| Function | Effect |
| --- | --- |
| `paw.clip_kinds.add(part, name, args, data)` | makes a clip of the kind, with `data` or with the data that `create` gives. One undo step |
| `clip:data()` | gives the data of the clip |
| `clip:set_data(data)`, `paw.clip_kinds.set(clip, data)` | changes the data and compiles it again. One undo step |
| `paw.clip_kinds.compile(clip)` | compiles the data again. One undo step |
| `paw.clip_kinds.describe(clip)` | `Film clip · intro.mp4`, or `film (no extension here defines it)` |
| `paw.clip_kinds.list()`, `spec(name)` | the kinds. `paw.kinds.remove("clip", name)` takes one away |
| `paw.clip_kinds.can(kind, word)` | true when the clips of the kind can do `word` |
| `paw.clip_kinds.refusal(word)` | the message for a clip that can't: `only audio clips fade` |

#### The look of a clip

The arrange view draws each clip by the `look` of its kind, and the built-in kinds `midi`, `audio`, `nest` and `curve` use the same `look`: a MIDI clip draws its notes, an audio clip its waveform, and a block of a subproject its notes in a frame. `paw.clip_kinds.spec("midi").look` is the look of MIDI clips. `look(clip, ctx)` gives a table, and each field is optional.

| Field | Value |
| --- | --- |
| `label` | the text on the clip in place of its name. `ctx.label` is the name with its marks, to add to |
| `marks` | marks inside the clip, on the row under the name: `{ at, text, role }` each, `at` in beats from the start of the clip |
| `strip` | pixels in the body of the clip, as `buf:strip` takes them |
| `color` | a color in place of the part's color, for the graphical window |
| `body(box, ctx)` | draws the rows of the clip under its name, from row 1 of `box` |
| `moves` | the height of a controller in each column, from 0 to 1, or `false` |
| `frame` | true to draw the clip in a frame |
| `line` | the clip in one line of text, when `ctx.overview` asks for it (the members of a folded group) |

`ctx` gives the clip as `paw.api.clip_get` gives it (`ctx.clip`), its width in cells, the beats of the clip that the cells show (`from`, `to`), the time axis of the view (`axis`) and where the clip begins in its first cell (`phase`), the part's color, and `faint` for a clip that is muted or does not play. On a take lane, `ctx.take` is the take to draw. A clip whose kind no extension here defines draws as `?` and its kind, for example `?film intro`, and so does a clip whose `look` fails.

A kind may also set `keep_look = true` when the look of a clip depends only on the clip and draws only text, so that the arrange view can keep a drawn row, and `wave = true` when its body shows sound as a waveform.

Each clip keeps the version of its data. When the project opens, and when the kind is defined, paw migrates a clip with an older version, and a message tells how many clips changed. A clip with a newer version does not change, and paw shows a message such as `this clip was made by a newer film extension (data 2, this one knows 1)`. Without the extension, the clip keeps its data and its sound, and you can move, copy and delete it. When paw unloads the extension, its kinds go too.

### Kinds of modifier

A kind of modifier is an entry of the modifier stack of a MIDI clip ([Modifiers of a clip](arrange-view.md#modifiers-of-a-clip)). Its function gets the notes before the entry and gives the notes after it:

```lua
paw.kinds.define("modifier", "octaver", {
  title = "Octaver",
  main = "octaves",
  schema = { octaves = { type = "integer", minimum = 1, maximum = 3, default = 1 } },
  run = function(notes, params)
    for i, pitch in ipairs(notes.pitch) do
      notes.pitch[i] = pitch + 12 * params.octaves
    end
    return notes
  end,
  short = function(params) return "8va" end,
  describe = function(params) return "octaver " .. params.octaves .. " up" end,
})
```

| Field | What it is |
| --- | --- |
| `run(notes, params, version)` | gives the notes after the entry. `notes` has the columns `start`, `length`, `pitch`, `velocity` and `from`, one item for each note. `from` is the number of the note that each note comes from: keep it on the notes that you change, and give a new note the `from` of the note that it comes from. Change, add or remove items |
| `main` | the value that `:clip.stack add octaver 2` sets |
| `schema` | the values of an entry, in the words of JSON Schema. A tool such as the MCP server reads it |
| `version` | a whole number from 1. Make it larger when `run` gives other notes for the same notes and values |
| `short(params)`, `describe(params)` | the words of an entry in the label of a clip, and in `K` and `:clip.stack` |

In Teal, the spec is a `paw.contracts.ModifierKind`, and `run` takes and gives `paw.contracts.ModifierNotes`, with the values of the entry as `paw.contracts.ModifierValues`.

paw runs the entries of these kinds after each change, at the end of the key or the command, and keeps each result. A copy with the same notes and the same stack uses the same result. The functions of one key share `paw.opt.modifier_limit` milliseconds (50 by default, 0 for no limit). An entry that doesn't fit in that time runs after the next key, or a moment later. So does an entry that the end of that time stops: it runs again with all of the time, and its result never depends on the entries that ran before it. A function that runs past all of the time, gives an error or gives no notes lets the notes through, and paw says why in a message.

A built-in kind (`transpose`, `quantize` and the others of the table) is not defined again. When paw unloads the extension, its kinds go, and their entries let the notes through until the extension is loaded again. The stack keeps each entry, so the project opens, plays and saves the same bytes without the extension.

### Kinds of subproject

`paw.nest.define_kind(name, spec)` defines a kind of [subproject](subprojects.md), for example a drum pattern that opens in a step grid. `:nest.new kind=<name>` makes one. In Teal, the spec is `paw.contracts.NestKind<D>`, and `D` is the record of the data of the kind.

| Field | Value |
| --- | --- |
| `title` | the name of the kind, which messages and `K` show |
| `letter` | shown after `⧉` on the blocks of the subproject, for example `⧉D Groove`. The first letter of the name if not given |
| `create(region)` | adds the parts and clips of a new subproject, and gives the data of the kind, or nil and a reason to stop. `region` has `nest`, `row` and `clip` (the subproject, its return row and its block), `name`, and `from` and `to` in beats. A kind that adds no part gets one empty part |
| `enter(nest)` | runs when a window goes inside the subproject, for example to open the view of the kind in place of the arrange view |
| `describe(nest)` | a few words for `K` on a block |

The project keeps the kind in the `kind` of the subproject, and the data in its `meta` under the name of the kind. The parts and the clips are the music: without the extension, the subproject plays, the arrange view edits it, and `K` gives the kind that it was. When `create` fails, `:nest.new` leaves the project as it was and shows the reason. When paw unloads the extension, its kinds go too.

| Function | Effect |
| --- | --- |
| `paw.nest.data(nest)` | gives the data of the kind of a subproject |
| `paw.nest.set_data(nest, data)` | changes the data. One undo step |
| `paw.nest.kind(nest)` | gives the spec of the kind of a subproject, or nil |
| `paw.nest.letter(nest)` | gives the letter of the kind of a subproject, or nil |

The events `nest.enter` and `nest.leave` come when a window goes inside a subproject and when it comes out, and `nest.changed` comes once for each undo step that changes the parts, clips, devices or lanes of a subproject. See [Events](events.md).

### Plugins of an extension

An extension can include a CLAP or VST3 plugin built from its own source. Its Nix package puts the plugin beside the extension, and `paw.plugins.add_dir(dir)` adds the directory to the scan.

- paw then finds its plugins as if they were installed, for the session.
- `paw.plugins.from[kind]` lists them as plugins of the extension.
- They run in helper processes, as all plugins do.
- paw makes the devices of these plugins that a project held when the plugins were not found.
- `CLAP_PATH` and similar variables replace the plugin paths, and paw reads them one time at the start. `add_dir` adds to the paths.

The sampler extension is an example. It is a CLAP plugin written in Rust in `native/`, which is a Cargo workspace of its own, and a build of paw does not compile it. Its package puts `paw-sampler.clap` in `clap/` beside the extension.

An extension can also ship an attachment: a native library that paw
offers each CLAP plugin, loaded with `paw.plugins.attach(path)`. [Attachments](attachments.md) describes it. The ara extension is an example, and its package puts `paw-ara.so` in `lib/` beside the extension.

Scripts call such a plugin by name, in the same way as they call a device in Lua.

- `paw.api.device_call(device, method, data)` reaches a method that paw
  does not know through the extension `dev.paw.call/1` of the plugin, and the sampler answers `describe`. paw itself asks a plugin of a
  render for the files that it lacks with [`missing-files`](attachments.md#the-calls-of-paw),
  and for the notes that it does not sound with [`silent-notes`](attachments.md#the-silent-notes).
- `device_call(device, "preset.load", "file:<path>")` loads a file through
  the preset-load extension of the plugin.

### Programs of an extension

An extension can start a program and talk to it over a socket or its standard input and output (see [Helper programs](lua-other.md#helper-programs)). The engine of utau is such a program, built from the `engine/` source of the extension. Its package puts it in `bin/` beside the extension, and the extension looks there first, after the `utau_engine` option and `$PAW_UTAU_ENGINE`.

### Renamed devices

`paw.api.device_alias(old, new)` makes devices of a renamed kind as the new kind, so projects saved when the utau device was part of the program get the device in Lua.

### Nix packages

The flake makes a package of each extension, which holds
`share/paw/extensions/<name>`.

- Most packages are a copy of the Lua.
- An extension with parts to build has its own `nix/default.nix`, and it gets the flake inputs that it asks for. The utau extension asks for `openutau`, the OpenUtau source of its engine, pinned in the flake.
- An extension with its own Rust workspace asks for `craneLib` and builds the way paw builds. Its dependencies are a separate derivation (the `nix/engine.nix` of the sampler).
- The package of an extension can give checks in `passthru.checks`, an attribute set of derivations. `nix flake check` builds each one as `extension-<name>-<check>`. The sampler gives clippy and the tests of its crate there, so a change that stops the build of the crate fails the check.
- `withExtensions` wraps the commands of the program. `$PAW_EXTENSIONS` names the directories of the extensions, separated by `:`, and paw loads them at startup, before the configuration, also with `--clean`. A configuration that loads the same extension from another place gets the packaged one.
- `nix run .#paw-utau` is paw with utau. `nix run .` has no .NET.

## The API reference

[The Lua API](api.md) lists every public function of the `paw` modules and of `paw.api`, with the comment from the source. It is a page of `:help` (`:help paw.ext.unload`).

`tools/apidoc.lua` makes it from the doc comments, and it also writes `runtime/meta/paw.lua`, a meta file for LuaLS. If you point the `workspace.library` of LuaLS at `runtime/meta`, editors complete `paw.*` in a configuration or an extension. In the source tree, the tests and the dev shell make both files, and git does not keep them. The package of paw has the meta file in `share/paw/runtime/meta`. A test fails when a public function has no `---` comment.

### The public surface

A module whose source file starts with the doc tag `@internal` is for the runtime, and so is a function whose doc comment has the tag. `tools/apidoc.lua` leaves them out of [the Lua API](api.md) and out of `runtime/meta/paw.lua`, and the API lock does not cover them. They stay in the declarations that the runtime uses. No bundled extension requires an internal module, and the rule `internal` of `tools/lint.lua` checks this. An extension that needs something from an internal module needs a public form first. The following forms exist for what extensions used to take from internal modules.

| Name | Effect |
| --- | --- |
| `paw.cmdline.ran(line)` | records a command line that the extension ran for the user. `@:` runs it again, and it goes in the history of `:` |
| `paw.cmdline.history` | the history of each prompt. `remember(name, line)` adds a line, `lines(name)` gives the list of one prompt, `all()` gives every list, and `set(name, lines)` replaces a list |
| `paw.ui.input(opts, on_submit)` and `paw.ui.prompt()` | `input` opens a prompt on the command line. `prompt` gives the state of the prompt that is open (the text before and after the caret, the candidates and the preview) for a view that draws its own, or nil when no prompt is open |
| `paw.ui.grab_keys(fn)` and `paw.ui.release_keys()` | take every key and every pasted text, and give them back. The extension that takes them owns them. Each seat has a stack of grabs: a prompt, a menu or another extension that takes the keys later goes on top, and when the grab on top goes, the grab below it has the keys again. When the extension releases its grab under another, the one on top keeps the keys. An unload gives the keys back in each seat that the extension took them in |
| `paw.ui.grab(fn, cancel)`, `paw.ui.grabbed()` and `paw.ui.overlaid()` | `grab` puts a grab on the stack of the seat and gives it: `fn(key, pasted)` gets every key while it is on top, and `grab:release()` takes it off. `cancel()` runs when paw ends the grab itself, for example when `:` opens the command line while the Lua heap is full. `grabbed` gives the grab on top, or nil. `overlaid` is true while a float, a hover or a grab takes the keys before the view |
| `paw.messages.push_sink(fn)` and `paw.messages.pop_sink()` | take the messages of `paw.notify`. `fn(text, level)` gets each message, and paw does not keep, log or show it. The extension that pushes a sink owns it, and its unload pops it. A pop takes off only the sink of the extension that calls it, wherever that sink is in the stack |
| `paw.render.tags`, `paw.render.ranges`, `paw.render.status` and `paw.render.cancel` | the tags of rendered files, the named ranges, the render that runs and its cancel. They are in `paw.render` only |
| `paw.theme.palette` and `paw.canvas.palette` | the colors of the terminal and of the window |
| `paw.curves.editor.open(uri, opts)` | opens the curve editor |
| `paw.mouse_menus` | the entries of the context menus of the terminal, for `paw.ui.menu` |

`paw.api`, the functions of the kernel, is public for extensions, and the shapes of its data are the contract of the API lock.

Every event is in [Events](events.md).
