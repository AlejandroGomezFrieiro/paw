# The programs and their options

<!-- tags: programs command-line-options -->

paw has three programs, which are `paw` (the kernel and the terminal interface),
`paw-gui` (the graphical window) and `paw-mcp` (a Model Context Protocol
server for AI assistants), and `--help` on each program prints its options.
The package also has `chain-lsp`, the language server of the chain
language, which needs nothing else of paw.

## paw

| Use | Effect |
| --- | --- |
| `paw [options] [project]` | Opens the terminal interface. A sound file as the project starts a new project with it. |
| `paw -l <script.lua> [args...]` | Runs a Lua script without a UI, then stops. |
| `paw --headless [project]` | Runs without a UI until it gets a quit command. |
| `paw ctl [--json] <method> [params...]` | Calls a method of an instance that runs, through its socket. |
| `paw attach` | Shows the terminal interface of an instance that runs, in this terminal. |
| `paw doctor [options]` | Checks the audio, MIDI, plugins and environment, and prints a report. |
| `paw lang check <files> [--include <dir>] [--tlconfig] [--compare]` | Prints each type error and warning of Teal files, one to a line, as `file:line:col: kind: message`. It finds modules as paw does when it loads a file: in `lua/` of your configuration, in each folder of `--include`, and in the runtime of paw. `--tlconfig` finds them with the `tlconfig.lua` of the current folder, as `tl check` does. `--compare` also reports a file whose Lua at load differs from its Lua with the types. It ends with code 1 when a file has a problem. |
| `paw lang compile <file>` | Prints the Lua of a Teal file, as paw makes it when it loads the file. A file that doesn't compile gives its error with the file and the line, and code 1. |
| `paw clip cat <file.midi2>` | Prints a MIDI 2.0 clip file as text, one note to a line. Git uses it to show the changes of project folders. |
| `paw chain schema [options]` | Prints paw's schema of the [chain language](chain-language.md) as JSON: the kinds of stream and the nodes of a part, each kind of device that paw has after it starts, with your plugins and the Lua devices of your extensions, and each kind of split and modulator. `--clean` leaves out your extensions, and `--no-plugins` leaves out your plugins. The [schema format](chain-schema.md) gives each field. |
| `paw chain check <file> [--project <project> --part <part>]` | Prints each error of a chain file: a line that does not parse, or a kind, a parameter or a value that paw's schema does not take. It ends with code 1 when the file has an error. `-` reads the standard input. |
| `paw chain lint <file> [--project <project> --part <part>]` | Prints each error, warning and hint of a chain file, with the [lints](chain-language.md#lints) of paw and of your extensions. It ends with code 1 when the file has an error or a warning. |
| `paw chain fmt <file> [--check]` | Prints the file in its one layout. With `--check`, it prints nothing and ends with code 1 when the file is not in that layout. |
| `paw chain test <file> [--project <project> --part <part>]` | Runs the checks of the `checks` block of a chain file. paw makes a part with a clip of a test signal, puts the chain on it, renders the part offline, and prints each check with the value that it measured. For a part graph (`chain 2`), the chain is the inserts of its strip, bus or master, with the `bypass` and `offline` of each device. A `key` from another part is silent in the test. It ends with code 1 when a check fails, when the sound out of the chain has a sample that is not a finite number, when paw silenced a device of the chain, or when the file has an error. See [the checks that paw measures](#the-checks-that-paw-measures). The test changes nothing on disk. |
| `paw chain print <project> <part>` | Prints the part graph of a part as a text of version 2, the same text as `:e paw://part/<part>/devices`: its strip with each device and its id, its sends, the wires that end in it, the wires that leave it, and the part that it plays into. The part is its name or its number from 1. |
| `paw chain apply <project> <part> <file> [--dry-run] [--force]` | Applies a chain file to a part as one undo step, saves the project, and prints what changed, such as `Bass: send To Reverb -9 dB to -6 dB`. A part graph (`chain 2`) changes the whole part graph of the part, as `:w` in `paw://part/<part>/devices` does. The inserts of a strip (`chain 1`) change only the devices of the part, A file with an old `rev` changes nothing unless you give `--force`. For a file of version 2, the message names the part and says to print the text again with `paw chain print` and the part, or to apply with `--force`. A file with no `rev` applies. A file with an error changes nothing in the project or on disk, and each error line names its line and its code. `--dry-run` prints what would change and changes nothing. Don't run it on a project that is open in paw, because it doesn't know about that paw, and a save in either one can write over the change of the other. |

The Teal compiler of `paw lang` runs in a process of its own, with at most 1 GiB of data memory and 60 seconds of processor time. paw starts the same process when it loads a Teal file that isn't in its cache and when it checks types, so the compiler never runs inside paw itself.

`--project` and `--part` read a part graph as the part graph of that part of the project. The check then knows the lanes of the part and the other parts, and it checks each route as `apply` would, so a wire to a part that the project doesn't have is an error. Without them, each path to another part gets the warning `W302`, and the routes aren't checked.

Each verb of `paw chain` takes `--clean`, `--no-plugins`, `--config <dir>` and `--json`. With `--json`, it prints its result as one JSON object. For `check`, `lint` and `fmt`, the object has `diagnostics`: each one has `line`, `column`, `end_line`, `end_column`, `code`, `severity`, `message` and, when the lint has one, a `fix` with its `title` and `edits`.

For `apply` of a part graph, the object has `applied`, `stale`, `refused`, `changes`, `diagnostics` and `message`. For `apply` of a file of version 1, it also has `rev`. For `print`, it has `part` and `text`. For `test`, it has `passed`, `results` (each with `line`, `text`, `measured`, `unit`, `passed` and `message`), `diagnostics` and `message`.

### The checks that paw measures

| Check | What paw measures |
| --- | --- |
| `latency <= 6ms` | The latency of the chain, from the delays that its devices report. |
| `gain pink -20dB = 0dB +- 1dB` | The level of the part with the chain, less its level with no devices, for a test signal. The signal is `pink` noise or a `sine` at 1 kHz, at the level that the check names (in dB, the power of the signal). It is pink noise at -20 dB when the check names none. |
| `peak <= -1dB` | The loudest sample out of the chain, for a test signal as for `gain`. |

A tolerance after `+-` widens each comparison. paw also renders pink noise at -20 dB once, with or without checks, and the test fails when the chain puts out a sample that is not a finite number, or when paw silenced a device of the chain because it crashed or put out such a sample. paw gives three chain templates of built-in devices, each with checks: `vocal.chain`, `drum-bus.chain` and `master-safety.chain`. They are in the template store as the kind `chain`.

| Option | Effect |
| --- | --- |
| `-e <lua>` | Runs Lua code after the start. You can give it more than once. |
| `--keys <keys>` | Types keys after the start, for example `'jj<Space>'`. |
| `--clean` | Does not load your configuration and extensions. |
| `--config <dir>` | The configuration directory. The default is `~/.config/paw`. |
| `--runtime <dir>` | Loads the Lua runtime from this directory, not the copy in the program. |
| `--audio <name>` | The audio backend: `auto`, `null`, `step`, `pipewire`, `alsa` or `jack`. paw in a BrowserPod pod has `page` instead of the last three (see [paw in a BrowserPod pod](../../web/browserpod/README.md)). `step` is the null backend for the tests: paw plays the sound only as the clock moves, so a test knows how much sound played. Use it with `--clock manual`. `paw.api.engine_get().backend` then says `step`. |
| `--rate <hz>` | The sample rate. |
| `--buffer <n>` | The frames for each audio callback. |
| `--output <name>` | The output device, by its name or a part of it (see `:audio`). |
| `--input <name>` | The input device, by its name or a part of it. |
| `--no-input` | Does not open the input of the audio device. |
| `--clock <clock>` | The clock that timers and delays wait for. `wall` (the default) is the time on the wall. With `manual`, the time moves only when a script waits with `paw.wait`, so a test steps the timers in order. The tests use it. |
| `--listen <path>` | The path of the control socket. The default is `$XDG_RUNTIME_DIR/paw/<pid>.sock`, one for each instance. When another instance listens on the path, paw stops with one line that says so. |
| `--no-listen` | Does not open a control socket. paw stops with an error if you also give `--listen`. The graphical window always gives `--listen`, so `paw-gui --no-listen` stops at once with this error. |
| `--listen-tcp <address>` | Also accepts connections from the network, on `host:port`, in TLS. `127.0.0.1:7700` accepts only this computer, `0.0.0.0:7700` any computer that knows the token. |
| `--no-tls` | Accepts network connections without encryption. |
| `--token-file <path>` | The file of the token for network connections. The default is `~/.local/state/paw/token`. paw makes it if it does not exist. |
| `--no-plugins` | Does not look for CLAP, LV2 and VST3 plugins. |
| `--plugins-in-process` | Loads plugins into this process, not each into a process of its own. |
| `--plugins-offline` | Opens the project with every plugin offline (see `:plugins.online`). |
| `--startuptime <file>` | Writes the time of each step of the start to the file, in the format of Neovim's `--startuptime`. Each module that paw loads, each extension and your `init.lua` gets a line with the clock, its whole time and its own time without the modules that it loads. The last lines are the project and the first frame. paw adds the lines to the end of the file. `paw-gui` passes the option to its kernel, and there the file ends when the kernel is ready. |
| `-h`, `--help` | Shows the help. |
| `-V`, `--version` | Shows the version. |

After `-l <script.lua>`, paw gives all the other arguments to the script,
including those that start with `-`. A wrong option makes paw print the usage
and stop with the exit code 2.

### Options of `paw ctl` and `paw attach`

`paw ctl` and `paw attach` connect to the socket of the instance on this
computer, unless an option names a different one. With two or more
instances, they stop and list them. `paw ctl list` prints the list.

| Option | Effect |
| --- | --- |
| `--socket <path>` | The socket of the instance. The default is `$PAW_SOCKET`, else the socket of the one instance that runs. |
| `--connect <host:port>` | An instance that listens on the network. |
| `--token <token>`, `--token-file <path>` | The token of that instance. `$PAW_TOKEN` also gives it. |
| `--accept-certificate` | Accepts the certificate that the instance shows, though a different one is remembered for it. |
| `--no-tls` | Connects without encryption, to an instance started with `--no-tls`. |
| `--listen-audio` | (`attach` only) Plays the sound of the instance on this computer, at about 1 Mbit/s. |
| `--listen-audio-to <file.wav>` | (`attach` only) Writes the sound of the instance to a file. |

In an attached terminal, `:detach` leaves and the instance continues to run,
`:upload <file>` sends a sound file from this computer into the project, and
`:listen` starts and stops the sound on this computer.

### The terminal after a crash or a stop

paw and `paw attach` put the terminal in raw mode, show the alternate
screen, hide the cursor, and ask the terminal to report the pointer,
pasted text and the focus. They give all of it back in each of these cases:

| Case | What paw does |
| --- | --- |
| paw ends, or fails with an error | Gives the terminal back, then prints the error. |
| A bug in paw (a panic), also in `paw attach` | Gives the terminal back, then prints the message of the bug. |
| `SIGTERM` or `SIGHUP` | Gives the terminal back, then ends. |
| A crash: `SIGSEGV`, `SIGBUS`, `SIGABRT`, `SIGILL` or `SIGFPE`, for example from a plugin that runs in the process of paw | Gives the terminal back, then ends with the same signal, so that the shell reports the crash. |
| `SIGTSTP` | Gives the terminal back, then stops. |
| `SIGCONT`, after `SIGTSTP` or `SIGSTOP` (for example `fg` in the shell) | Takes the terminal again and draws the whole screen. |

`Ctrl-z` is a key of paw (undo), so it does not stop paw. To stop paw
from another terminal, use `kill -TSTP <pid>`, and continue it with `fg`
in its shell or with `kill -CONT <pid>`.

### Options of `paw doctor`

| Option | Effect |
| --- | --- |
| `--seconds <n>` | The length of the dropout runs. |
| `--plugin <name>` | A plugin to load and play. You can give it more than one time. |
| `--only <ids>` | Only these checks, separated by commas. |
| `--record` | Opens the output and the input device, and lets the recording check record from the input device. Without it, `paw doctor` skips that check. |

`paw doctor` also takes the audio options of `paw` (`--audio`, `--output` and the others). It opens a sound device only when one of these options asks for one: `--audio auto` or `--output <name>` opens the output device, and `--record` or `--input <name>` opens the input device too. With none of them, it opens no sound device.

### Examples of `paw ctl`

```sh
paw ctl eval 'return paw.transport.position'
paw ctl cmd transport.toggle
paw ctl --json eval 'return paw.project.tempo'
paw ctl part_add '{"name": "Bass"}'
paw ctl --connect studio:7700 --token-file studio.token cmd transport.toggle
```

## paw-gui

| Use | Effect |
| --- | --- |
| `paw-gui [kernel options] [project]` | Starts a kernel (`paw --headless`) and shows it. The kernel options go to `paw`. |
| `paw-gui --socket <path>` | Shows a kernel that runs already. |
| `paw-gui --connect <host:port> --token-file <path>` | Shows a kernel on a different computer, started with `--listen-tcp`. `--token` and `$PAW_TOKEN` also give the token. |

| Option | Effect |
| --- | --- |
| `--accept-certificate` | Accepts the certificate that the kernel shows, though a different one is remembered for it. |
| `--no-tls` | Connects without encryption, to a kernel started with `--no-tls`. |
| `--listen-audio` | Plays the sound of the kernel on this computer. The engine menu also has this. |
| `--renderer gpu\|software` | Draws with OpenGL on the graphics card (the default), or with Mesa on the processor (llvmpipe). `PAW_GUI_RENDERER` also sets it. |

## paw-mcp

`paw-mcp` is a Model Context Protocol server that talks over stdin and stdout. It writes its log to stderr.

| Use | Effect |
| --- | --- |
| `paw-mcp [options]` | Attaches to a kernel that runs. |
| `paw-mcp --spawn [project] [-- kernel options...]` | Starts a headless kernel of its own, and stops it at the end. The options after `--` go to the kernel, for example `--audio null`. |

| Option | Effect |
| --- | --- |
| `--socket <path>` | The control socket of the kernel. The default is `$PAW_SOCKET`, else the socket of the one `paw` that runs. With two or more, it stops and lists them. |
| `--paw <path>` | The `paw` program for `--spawn`. The default is `$PAW_BIN`, the `paw` next to this program, or `paw` on the `PATH`. |
| `--root <dir>` | Where relative paths start, and where files can be written. The default is the current directory. |
| `--allow-eval` | Gives the tools `lua`, `run_command` and `send_keys`, which run any code in paw. |
| `--allow-any-path` | Lets save and render write outside `--root`. |
| `--timeout <secs>` | The time to wait for the kernel for each call. The default is 600. |

## chain-lsp

`chain-lsp` is the language server of the [chain language](chain-language.md). It talks LSP over stdin and stdout, and the [README of the crate](../../crates/chain-lsp/README.md) lists what it does.

| Use | Effect |
| --- | --- |
| `chain-lsp [options]` | Serves one editor, from its `initialize` to its `exit`. |

| Option | Effect |
| --- | --- |
| `--schema <file>` | The [schema](chain-schema.md) of the host, as a JSON file. |
| `--schema-command <program> [args...]` | A program that prints the schema of the host, for example `paw chain schema`. It takes the rest of the command line, so it goes last. |
| `--link-folder <dir>` | A folder of the definitions of linked racks, for going to the definition from `link "Name"`. Give it once for each folder, the nearest first. The server looks for a relative folder from the folder of the text upward. |
| `--stdio` | Does nothing, because the server always talks over stdin and stdout. Some editors give it. |

The `initializationOptions` of the editor come before these options. Without a schema, the server checks only the grammar.

## The chain command

`chain` checks, lints and formats files of the [chain language](chain-language.md) against the schema of any host, with no host running. The [README of the crate](../../crates/chain-cli/README.md) gives each verb and option.

| Use | Effect |
| --- | --- |
| `chain check <file> [options]` | Prints each error of the file. It ends with code 1 when the file has an error. |
| `chain lint <file> [options]` | Prints each error, warning and hint, with the lints. It ends with code 1 when the file has an error or a warning. |
| `chain fmt <file> [--check] [options]` | Prints the file in its one layout, or with `--check` fails when the file is not in it. |

| Option | Effect |
| --- | --- |
| `--schema <file>` | The [schema](chain-schema.md) of the host, as a JSON file. Without it, `chain` reads the file that `CHAIN_SCHEMA` names. |
| `--schema-command <command>` | A program and its arguments, in one word, that prints the schema, for example `"paw chain schema"`. |
| `--json` | Prints the result as one JSON object, as `paw chain` does. |

## Environment variables

| Variable | Effect |
| --- | --- |
| `PAW_HOME` | The source tree, or the `share/paw` directory of the package. paw finds the extensions, the examples and the manual there. The package sets it. Without it, paw looks in `share/paw` beside the folder of the program (`bin/paw` and `share/paw`), and then in the folders above the program (a source tree, where the program is in `target/debug` or `target/release`). |
| `PAW_LANG_BUILT` | The folders, with `:` between them, of the Lua that the build made of the Teal files that paw ships (`tools/lang-build.lua`). paw loads that Lua in place of a compile. The package sets it to its `share/paw/lang`. |
| `PAW_TOKEN` | The token for a network connection. |
| `PAW_LOG` | The levels of the log for this run, in the form of [`paw.opt.loglevel`](options.md#the-log), for example `debug` or `info,plugin=debug`. It wins over the option. For `paw-mcp`, the levels of its standard error. |
| `PAW_SOCKET` | The control socket for `paw ctl`, `paw attach` and `paw-mcp`. paw sets it to its own socket for the programs that it starts. A paw with no socket, with `--no-listen` or for a script, takes it away from the programs that it starts. |
| `PAW_BIN` | The `paw` program for `paw-mcp --spawn`. |
| `PAW_GUI_RENDERER` | `gpu` or `software`, as `--renderer`. |
| `PAW_TTIMEOUTLEN` | How long the terminal waits after an Escape key for the rest of a key, in milliseconds. The default is 15. A slow link can send the Escape first and the arrow after it. A character that comes in this time makes [an Alt key](key-rule.md#an-alt-key-with-no-mapping) with the Escape. `0` turns the wait off. |
| `XDG_RUNTIME_DIR` | The directory of the folder of the default control sockets, `paw/<pid>.sock`. When it is not set, the sockets are in a folder of your own in the temporary directory, `paw-<uid>`, where `<uid>` is your user number. |
| `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` | The base directories of [the files that paw keeps](state-files.md). |
