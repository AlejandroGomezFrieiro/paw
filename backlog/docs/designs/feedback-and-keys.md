# Feedback, windows and keys: the design of the fixes

Superseded by architecture/decisions 0233, 0234, 0235 (accepted 2026-12-19). The owner accepted each recommendation of the questions for the owner.


Status: proposed, for the owner. Ticket TASK-950. ADRs 0233, 0234 and
0235 (proposed, in `.orchestrator/pending-arch`).

The design has two sources. The first is the third review of "Neon
Tide" (`review-3.md`), with its problems [P n]. The second is the
symphonic rock review (`review.md`), with its bugs [B n], its grammar
and its messages. Both reviews say one thing:
paw fails in silence. The design finds the cause of each symptom in the
code at main `f5d42e99`, and it gives one fix for each cause.

The page uses these marks:

- **Confirmed**: the code shows the cause, or a probe test showed it.
- **Guess**: the code makes the cause likely, but no run showed it.

A probe test (`tests/zz_probe950.lua`, not committed) ran at `f5d42e99`.
It showed that `gc w` in the inspector bypasses two devices with no
message, and that `Alt-j` moves a part with no message. It did not
reproduce [P7] with the mixer, the devices view, the inspector or the
drum grid. It did not reproduce [P8] with `--clean`.

## 1. Findings and causes

| Symptom | Cause | State | Fix |
| --- | --- | --- | --- |
| [P13] `gc w` in the inspector bypasses two devices, no message | `device_rows.tl:450-470` sets `bypass` and calls no `paw.notify`. No rule makes an action report. | Confirmed (probe) | R1, R3, R4 |
| [P13] `Alt-j` moves a part, no message | `defaults/parts.tl:1104-1117` (`part.move`) gives no message | Confirmed (probe) | R1, R4 |
| [P13] `\SH` moves a section, no message | The same class: the handler gives no message. The words of the section move are TASK-949's. | Confirmed by the class | R1 |
| [P13] `u` shows "and 4 more warnings", not the step | `api/keymap.rs:410-418` gives "undid X" as a `Done`. Lua shows it in the step "kernel commands" of the end of the turn. The step "events" then gives the warnings of the kernel (`turn.tl:100-108`, `messages.tl:108-121`). The command row shows the last message (`messages.rs:96-104`). | Confirmed | R2 |
| [P13] `u` shows the message before it for a second | A frame between the key and the end of its turn, or a warning of a job in a later turn. | Guess | R2 |
| [P12] A devices plan leaves out the lane that it deletes | The plan joins the words of each planner (`chain_text/graph.rs:893-905`). `apply.rs:68-77` names devices and splits. The model removes the lane wire and its lane with the device, and no planner names them. | Confirmed | R5 |
| [P8] A traceback over the whole screen, not in the log | `ui.tl:801-810` draws the error with its traceback in the window at each frame, and logs nothing. `canvas.tl:1462-1475` does the same for a picture. | Confirmed | V1 |
| [P8] `textbuf.tl:735: attempt to index field 'kind'` | `create` keeps a text buffer when `kind_of` finds no kind (`textbuf.tl:2336-2346`). `render` calls `sync`, which reads `st.kind.static` (`textbuf.tl:735`, `2491`). Why the kind was not found at that start is not known: a restart with `--clean` restores `paw://marks` with its kind. | Crash site confirmed. Trigger is a guess (an extension, or a buffer saved with no target). | V2, W2 |
| [P8] The freeze question at the start with no edit | `freeze.tl:358-376` asks for each change of a clip or device of a frozen part that undo did not put back. A change of the program (a plugin that loads, a state that a plugin gives back, ADR 0040) also asks. | Cause confirmed. The change that asked is a guess. | Q1 |
| [P14] The first command after a start is lost | The freeze question of [P8] is a line prompt (`freeze.tl:292`, `paw.ui.input`). It opened at the start, under the traceback. The user typed `:t Lead Oct<CR>` 20 s later, and the prompt took the line as its answer ("stays frozen"). ADR 0217 holds a question back only for keys typed before it shows. No reader drops a key (`paw-tui/src/terminal.rs:90-126`, `reactor.rs:248-266`). | Guess, from [P8] and the code. | Q1, Q2 |
| [P7] `:b arrange` fails with `attempt to index local 'win'` | `layout.current()` gives nil when no window of the tab is visible and takes the keyboard (`layout.tl:1930-1945`). `show_in` indexes it (`layout.tl:2344`). The callers do not check it (`layout_commands.tl:195`, `209`, `227`). The run of keys that empties the tab is not found. | Crash site confirmed. Trigger not reproduced. | W1 |
| [P7] `:bd` gives "no buffer `nil`" | `layout_commands.tl:227-233` names `tostring(ctx.args[1])` when the current window gives no buffer. | Confirmed | W1 |
| [B13] `paw path/missing` gives a Lua traceback | `paw-tui/src/main.rs:248-254` raises the error again in Lua. `kernel.rs:581-596` keeps the whole text of `mlua`, and `main.rs:405-407` prints it. | Confirmed | S1 |
| [B16] Two instances share the control socket | The default is one fixed path, `$XDG_RUNTIME_DIR/paw.sock` (`paw-proto/src/dirs.rs:79-84`). A second instance finds it in use, warns, and runs with no socket (`main.rs:190-200`, `rpc/server.rs:124-142`). `paw ctl` takes the default and talks to the first instance. | Confirmed | S2 |
| [B12] `paw doctor` records from the microphone and asks nothing | `doctor/checks.lua:696-712` records in an unattended run. `init.lua:141-146` answers "skip" to each question then, and the recording check asks none. No check of `--audio null` or of a test run. | Confirmed | S3 |
| [B10] `.` after `\a` repeats an old `Enter` and deletes a note | `\a` has `repeatable = false` (`articulations/commands.lua:783-788`). The choice runs a command line with no keys of a command (`510-512`). `finish_command` keeps a change only for a command with keys (`keymap.tl:1958-1972`). The old change stays. | Confirmed | ADR 0241 (TASK-952) |
| `12<C-x>` on a part sets the volume to -12 dB | In the arrange view `x`, `~` and `K` act on the clip at the cursor, but `+` `-` `Ctrl-a` `Ctrl-x` act on the part (`defaults/keys.tl:490-494`). After `"aP` the cursor is on the clip, and the user expected the clip. | Confirmed | K2 (owner) |
| `ic` is the clip in one view and the chord in another | `defaults/keys.tl:701` (arrange: clip), `1426-1474` (roll: chord), `drums/commands.lua:315` (drums: clip), `notation/keys.lua:1150` (score: chord) | Confirmed | K3 (owner) |
| `f` in the inspector finds in one device only | `fx.tl:1212-1226`: `param` picks among the parameters of one device. A find with no match leaves the cursor, and the next `c` changes that row. | Confirmed | K4 |
| `/d2` in the piano roll cannot reach a row | `pianoroll.tl:2811-2819` finds notes, not rows. | Confirmed | K4 |
| `7.` in insert mode makes one note | Counts in insert mode. | TASK-952 | Seam only |
| `:e arrange` opened an empty text buffer | `layout.resolve` finds the view `arrange` (`layout.tl:1432-1434`). The code at `f5d42e99` does not open a text buffer. | Not reproduced | None |

The items of [P17], [P15] and the messages of the symphonic review are
in the part "Small items" below.

## 2. The design

The fixes go in four groups. Each group removes a class of failure, and
not only the cases that the reviews found.

### 2.1 Each action reports what it changed (ADR 0233)

The cause of [P13] is that each handler must give its own message, and
no rule or check holds it to that. The kernel can word what a step
changed, because each undo state keeps a snapshot of the project.

**R1. The words of a step.** A new kernel module words the difference
between two project snapshots (`StepWords` in
`crates/paw-core/src/session/step_words.rs`). It walks the parts by id
and skips each part that the two snapshots share (`Arc::ptr_eq`). It
names what came, what went and what changed:

- parts: added, removed, renamed, moved in the order, volume, pan,
  mute, solo, arm;
- devices: added, removed, bypassed, played again, a preset, a
  parameter;
- lanes: added, removed with their count of points, points changed;
- clips: added, removed with their count of notes, moved, made longer
  or shorter, notes changed with their count;
- sends, outputs, marks, regions, tempo and meter changes.

It gives three phrases at most, and then a count of the rest. Examples:

```text
Compressor and Limiter on Master bypassed
Bass moved down to row 3 of 5
removed Synth #994 and its lane "synth cutoff" (12 points)
moved 26 notes of midi down 12 semitones, and 3 more changes
```

`paw.api.step_words(from?, to?)` gives the phrases to Lua. With no
arguments it words the open step: the project now against the last
checkpoint.

**R2. The report of a turn.** In a turn with input of the user, the
first message of the action is the report of the turn. The action is
the call that handles the input: a key in Lua, a key of the kernel (its
`Done`), a command line, a click. A message of the end of the turn (an
event handler, `messages.say_warnings`, `paw.after_turn`) is a side
message. It goes to `:messages` and to the log, and the command row
keeps the report with a count after it:

```text
undid Add GxCabinet to Bass (+4 warnings: :messages)
```

An error of the end of the turn adds its count in the color of an
error. A turn with no input (a timer, a job) shows its messages as now.
The kernel keeps the phase: `Reactor::handle` opens it for an input,
and `Reactor::end_turn` closes it. The `Done` of a kernel key is pushed
as the report, before the end of the turn.

**R3. A report for each step.** Some actions close an undo step and
give no message. At the end of such a turn with input, the kernel gives
the words of the step as the report. The log gets a line at the level
`debug`: "an action gave no message: <keys> (<label>)". Steps with no
change (`j`, a count) make no step and get no words, so the cost is only
for the silent actions.

**R4. Own words for the silent actions.** The net of R3 stays, but each
action that the reviews found gets its own message, in the words of
R1:

| Keys | Message |
| --- | --- |
| `gc` over devices in the inspector | `bypassed Compressor, Limiter on Master` or `Compressor, Limiter on Master play again` |
| `Alt-j` `Alt-k` on a part | `Bass moved down to row 3 of 5` |
| `c` on a lane point after `A` | `Volume: the point at 60.4.00 is -6.0 dB now (was -8.0 dB)` |
| `\SH` (sections) | the words of TASK-949, else the net of R3 |

A test walks a table of the keys that change the project in each view.
It checks that each key gives a message of its own (see "Tests").

**R5. A plan names what it removes.** A plan that asks before it changes
the project gets the losses of a dry run:

- `part_graph_apply` with `dry_run` applies the text to a copy of the
  project (the apply already keeps `before` and puts it back on an
  error, `graph.rs:925-950`). It adds each removal of R1 that no
  planner named.
- `paw.api.dry_run(fn)` runs `fn` with the engine and the events held
  (no `flush` reaches the engine), words what `fn` changed, and puts the
  project back. The plans of text buffers (`textbuf.tl` `M.plan`) use
  it.

The confirm view of a plan then shows:

```text
Apply to Synth?
  removed synth #994
This also deletes:
  the lane "synth cutoff" (12 points)
y applies, n keeps the text
```

**Why this design.** A `paw.notify` in each silent handler fixes the
cases that the reviews found, and not the next one. The words of a
step come from the data, so they cannot disagree with what changed. The
same words serve three needs: the net of R3, the message of `u`, and the
losses of a plan. A message queue that shows each message for a time
was rejected: the user waits to read the report.

### 2.2 A view fails in its window (ADR 0234, items 1 and 2)

**V1. One draw boundary.** One function draws each view and catches its
error: `draw_view` in `ui.tl`, `M.draw` and the paint and strips of
`canvas.tl`, and the entries `K.surface`, `K.render_view` and
`K.status` of `init.tl`. On an error:

1. The window shows one line, fitted to its width:

   ```text
   Marks and regions cannot draw: attempt to index field 'kind' (textbuf.tl:735)
   ```

   A second line, when the window has room, says `:messages has the
   error, :b arrange shows the arrange view`.
2. The first failure of a view with a given first line gives one
   message at the level `error`, and the log gets the whole traceback.
   The same failure in later frames gives nothing more. A new first line
   is a new failure.
3. `messages.failure` makes the line (`messages.tl:140-160`), so a draw
   error reads as each other error of paw.

**V2. A buffer exists only with its kind.** A buffer type can refuse a
target. `create` of the text buffers gives nil and the reason when
`kind_of` finds no kind. `paw.layout.buf_create` then gives nil and the
reason, and the callers say the reason. So no text buffer has a nil
kind, and the class of `textbuf.tl:735` is gone, whatever its trigger
was.

### 2.3 A tab keeps a window with the keyboard (ADR 0234, items 3 and 4)

**W1. The invariant of a tab.** After each change of the layout
(`M.tidy`, `show_in`, `close`, `conceal`, `restore`), `paw.layout`
checks the current tab. If no window is visible and takes the keyboard,
the first window shows the arrange view, and a message says:

```text
no window here takes the keyboard: it shows the arrange view
```

`paw.layout.current()` then never gives nil, and no caller needs a check
of its own. `:bd` with no buffer in the window names the view:
`:bd closes the window of the mixer`.

**W2. A restore keeps only what can return.** `M.restore` and
`import` (`layout.tl:2964-3092`) leave out a window whose view is not
registered or whose buffer refuses its target (V2). One message names
each window left out:

```text
the window of paw://marks did not come back: no text buffer kind takes it
```

A tab with no window left shows the arrange view.

**Why this design.** The checks go in the one module that owns the
layout. A check at each caller of `current()` would need the same check
in each new caller. The flow of keys of [P7] was not found, so a
property test over seeded runs of window commands guards the invariant
(see "Tests"). It finds the flow if one is left.

### 2.4 A question belongs to the action that asks it (ADR 0235, items 1 and 2)

**Q1. The change list names the user's changes.** The change list of the
kernel (`kernel.Changes`, ADR 0135) gets a column `user`.

The column is true for a change that the action of the input of the
turn made, while `Reactor::handle` handles that input. Other changes are not the user's.
Examples are the changes of an event handler, a timer or a job. The
changes of a plugin that loads, or of its state, are also not the user's.

The freeze question asks only for a change of the user.
A module that must tell of a change of the program gives a message with
the command:

```text
Str Pad is frozen: a change of its plugin plays after :unfreeze Str Pad
```

**Q2. A question takes one key.** `paw.ui.ask(text, choices, on_answer)`
asks a question that one key answers (`cmdline.ask_key` has the base,
`views/cmdline.tl:368-386`). The question draws on the command row in
the color of a question:

```text
Str Pad is frozen: unfreeze it to hear this edit? y unfreezes, n keeps it
```

`Esc` cancels. Any other key closes the question, gives a message, and
then runs as the key that it is:

```text
the question about Str Pad is closed: :unfreeze Str Pad unfreezes it
```

So `:t Lead Oct<CR>` typed into the question runs as a command. Each
y/n question moves to `paw.ui.ask`: `freeze.tl:292`,
`template_keys.tl:228`, `external.tl:103`. The confirm of `:s///c`
(`ex.tl:2801`) keeps its own keys, and it lets other keys through in
the same way. `paw.ui.input` stays for an answer of words.

**Why this design.** ADR 0217 holds a question back while keys typed
before it wait. It cannot help with a question that shows when the user
does not look, because the next keys come after it. A line prompt takes
every key as the answer. A one-key question that lets other keys through
loses no command. Q1 removes the question that had no cause in the
first place.

### 2.5 One meaning for each key (ADR 0235, items 3 to 5)

**K1. `.` repeats the last change or says why not.** ADR 0241 (proposed
for TASK-952, page `note-entry.md`) decides it, and this design takes it
with no change.

In ADR 0241, a key that leaves a prompt open holds the change of `.`
until the prompt closes. The change is the line that the prompt names
with `paw.keymap.repeat_line`, else the keys of the prompt. Each other
key that changes the project is the change, or it clears the change.
Then `.` says `. cannot repeat <the name of the step>`.

The seam with this design has two points:

- The one-key question of Q2 is a prompt in the sense of ADR 0241. A
  key that the question lets through is a key of its own for `.`.
- When the change of `.` gives no message, the report of its step (R3)
  is the message of `.`.

**K2. One thing under the cursor in each view (owner).** Each view names
the one thing under the cursor, and every key of the key rule acts on
it. In the arrange view, `x`, `~`, `K` and `c` act on the clip at the
cursor now.

With K2, `+` `-` `Ctrl-a` `Ctrl-x` and `}` `{` act on it too:

| Under the cursor | `+` `-` `Ctrl-a` `Ctrl-x` | `}` `{` |
| --- | --- | --- |
| a MIDI clip | the pitch of its notes, a semitone | the velocity of its notes, by 10 |
| an audio clip | its gain, a dB | none |
| a cell with no clip | the volume of the part, a dB | the pan of the part |
| a part in `V` | the volume of the parts | the pan of the parts |

The messages name the thing: `moved 26 notes of midi down 12
semitones`, `Cellos volume -12.0 dB (was 0.0 dB)`.

**K3. One letter, one thing (owner).** A text object letter names one
thing in every view. `ic` `ac` is the clip in each view with clips, as
in the arrange view and the drum grid now. The chord moves to `ih` `ah`
(harmony) in the piano roll and the score. The hit of the drum grid moves
from `ih` to `in`, because a hit is a note there.

`tests/keys_constitution.lua` gets a table of letters and things, and
fails on a letter with two things.

**K4. A find covers the view.** `f` in the inspector finds a parameter of
each device of the part. The device under the cursor comes first, and
each row of the list names its device. A find or a search with no match says
where the cursor stays:

```text
no parameter matches "dry": the cursor stays on Gain of Compressor
```

In the piano roll, a search can give one key with its octave (`/d2`,
`/F#3`). When no note matches, the cursor goes to the row of that key,
at the beat of the cursor.

**K5. Counts in insert mode.** The design of TASK-952 (ADR 0239,
item 4) gives counts in insert mode. The key rule page then says it.

### 2.6 An instance fails alone (ADR 0234, items 5 to 7)

**S1. A start error is one line.** `paw` prints the first line of an
error (`messages.failure` in Rust form) and the path of the log, and
exits with 1. The log has the whole text. A project path that does not
exist opens a new empty project with that path, as Vim opens a new
file:

```text
new project song: :w makes the folder
```

An empty folder opens the file list as now.

**S2. One socket for each instance.** The default socket is
`$XDG_RUNTIME_DIR/paw/<pid>.sock`. paw sets `PAW_SOCKET` for the
processes that it starts. `paw ctl` takes `--socket`, else `PAW_SOCKET`,
else the only live socket of the folder. A stale file goes. With two or
more, it stops:

```text
paw ctl: 2 instances run, give one with --socket:
  4120  ashes-of-the-cathedral  /run/user/1000/paw/4120.sock
  5371  neon-tide               /run/user/1000/paw/5371.sock
```

`paw ctl list` prints the same list. The hello of the socket gives the
project, so the list can name it. `--listen <path>` keeps a fixed path,
and a path in use stops the start with one line. paw-mcp finds its
kernel by the same rule.

**S3. A device only when asked.** The recording check of the doctor
asks first in an attended run. In an unattended run it is skipped with
a line that names `paw doctor --record`. With `--audio null`, or with
`PAW_TEST_IN_SUITE`, no check opens a device:

```text
recording: skipped, it records 4 s from the default input (paw doctor --record runs it)
```

### 2.7 Small items

See the table below. Each is small and follows a pattern that paw has.

| Item | Cause | State | Fix |
| --- | --- | --- | --- |
| [P17] `:enew` does not exist | No command `enew`. `:edit` and `:new` are in `defaults/project.tl:290`, `350`. | Confirmed | `:enew` opens an empty text buffer in the window. `:w <file>` writes it as a file. |
| [P17] `:set musicops_arp_step=banana` is taken | `paw.option.check` takes any value for an option with no default (`options.tl:348-371`). musicops defines its option with `nil` (`extensions/musicops/init.lua:12`). | Confirmed | `paw.option.define` needs a default or a `type` in its spec, and gives an error without one. musicops gives its options a type. A test walks `paw.option.definitions()` and checks that each has a type. |
| [P17] A relative `:luafile` path is read from the project folder | `:luafile` uses `paw.files.path` (`defaults/project.tl:797`). Each relative name of paw is in `paw.files.here()`: the folder of the project, or the folder of `:cd` (`views/files.tl:165-181`). | Confirmed. Rule of paw, not a fault. | Owner question 4. The message of a file that is not there names the full path and `:pwd`. |
| [P17] The status line shows the playhead, not the cursor | The component `transport` shows the place of the playhead (`statusline.tl:511-516`). The cursor shows only in a scope (`statusline.tl:794-796`). | Confirmed | When the song stops, the component shows `cur 29.1.00`. While it plays, it shows `▶ 30.2.50`. The clock follows the same place. |
| [P17] A small window says what it needs | `ui.tl:942-948`, `ui.tl:1767` (`window.small`). The sizes of each view were not traced. | Partly confirmed | A view draws what fits. Only a window that cannot draw one row of its view says "needs 60×16". |
| [B14] `:clip.resize 16` makes a clip of 5 beats | `clip.resize` reads only `by=` and the count (`defaults/clips.tl:724-736`). The 16 is not read, so the end moves one grid line: 4 + 1 = 5 beats. | Confirmed by code | A number with no name is the new length in beats (`:clip.resize 16`), and `by=` stays. A command line gives a warning for a word that its command does not read. |
| `:help clip.resize` has no entry | `:help` finds tags in the pages (`help.tl`). No page names `clip.resize`. | Confirmed | `:help` of a command with no page gives its description and its arguments. |
| `High cut … 5000 kHz is past it` | The prompt says "a number is in kHz" (`views/cmdline.tl:692-699`), but the default `parse` drops a unit that the user types (`views/cmdline.tl:661-676`). `5000 Hz` is read as 5000 kHz. | Confirmed | `read_value` reads a unit of the same kind (`Hz` `kHz`, `ms` `s`, `dB`) and converts it. A unit of another kind gives a reason. |
| After `A`, the message gives the old value | The flow of `A` and its value prompt was not traced. | Not traced | The test of R4 types `A` and a value, and reads the message. |
| [P15] MODO BASS 2 does not repaint after a click | Not traced here. TASK-947 works on plugin windows. | Not traced | TASK-947 |
| The RPP list of losses is a pager | ADR 0229 (TASK-948) puts the losses in the quickfix list. | TASK-948 | None here |

## 3. Contracts

| Contract | Change | ADR |
| --- | --- | --- |
| `paw.api.step_words(from?, to?)` | New: the phrases of the difference of two states | 0233 |
| `paw.api.dry_run(fn)` | New: run `fn` with the engine and the events held, give its words, put the project back | 0233 |
| `part_graph_apply` with `dry_run` | Its `changes` also name the removals of the model | 0233 |
| Messages of the kernel (`crates/paw-core/src/messages.rs`) | A report of a turn, and side messages counted after it | 0233 |
| `paw.layout.buf_create`, `Buftype.create` | A type can refuse a target: nil and a reason | 0234 |
| `paw.layout.current()` | Never nil | 0234 |
| The control socket | One path for each instance, `PAW_SOCKET`, `paw ctl list` | 0234 |
| `kernel.Changes` | A new column `user` | 0235 |
| `paw.ui.ask(text, choices, on_answer)` | New: a one-key question that lets other keys through | 0235 |
| The keys of the arrange view and the text objects | K2 and K3, after the owner chooses | 0235 |

No saved format changes. The layer of each new Lua function is the
layer of its module now.

## 4. Tests

Each test uses real keys where the symptom is about keys. Each test
fails on `f5d42e99`.

| Fix | Test | It would have caught |
| --- | --- | --- |
| R1 | Rust, `step_words`: a removed device with a lane wire names the lane and its points. A part moved names its row. | [P12], [P13] |
| R2 | `tests/ui.lua`: `u` of a step whose undo gives a kernel warning shows "undid ..." with "(+1 warning: :messages)". | [P13] `u` |
| R3, R4 | `tests/action_reports.lua`: a table, by view, of the keys that change the project (the keys of the key rule, `Alt-j`, `Alt-k`, `gc`, `p`, `d`, `x`, `~`, `A`, `c`). Each key, typed with `T.keys` on a small project, gives a message of its own, and the log has no line "an action gave no message". | [P13] |
| R5 | `tests/textbuf.lua`: `:w` in `paw://part/Synth/devices` after the line of a device with a lane is deleted: the plan names the lane and its points. | [P12] |
| V1 | `tests/ui.lua`: a view that raises an error draws one line, gives one message in two frames, and the log has the traceback. | [P8] |
| V2, W2 | `tests/windows.lua`: a saved screen with a text buffer of a kind that is not there opens with the arrange view and one message. | [P8] |
| W1 | `tests/windows.lua`: a property test types seeded runs of 30 window commands (`<C-w>o`, `:b` of each view and buffer, `:bd`, `<C-^>`, `:close`, `<C-w>c`, the keys that show and hide the docked views). After each one, the tab has a visible window with the keyboard. It prints the seed and the run on a failure. | [P7] |
| Q1 | `tests/freeze.lua`: a change of a frozen part's device that a handler makes asks nothing. A paste asks. | [P8] question |
| Q2 | `tests/typed_ahead.lua`: with the freeze question open, `T.input(":t Keys<CR>")` closes it with a message and runs the command. | [P14] |
| K1 | The tests of ADR 0241 (TASK-952). Here, `tests/typed_ahead.lua` adds a row: a key that the question lets through, then `.`, repeats that key. | [B10] |
| K2, K3 | `tests/keys_constitution.lua`: the table of text objects, and the main value of the thing under the cursor in the arrange view. | `12<C-x>`, `ic` |
| K4 | `tests/roll_ux.lua`: `/d2<CR>` puts the cursor on row D2. `tests/device_panel.lua`: `f` finds a parameter of the second device. | `/d2`, `f` |
| S1 | A Rust test of `paw-tui`: a start error prints one line. `tests/project_folder.lua`: a path that does not exist opens a new project, and `:w` makes it. | [B13] |
| S2 | A Rust test of `rpc/server.rs`: two servers take two paths, and `paw ctl` with two live sockets refuses. | [B16] |
| S3 | `extensions/doctor/tests.lua`: an unattended run with `--audio null` opens no device and names `--record`. | [B12] |

## 5. The build plan

Each step is one commit. "Worker" is a paw-worker, "builder" a
paw-builder.

| # | Step | Files | Who | Size |
| --- | --- | --- | --- | --- |
| 1 | V1: the draw boundary and its test | `ui.tl`, `canvas.tl`, `init.tl`, `messages.tl`, `tests/ui.lua` | Worker | S |
| 2 | V2, W1, W2: a type refuses a target, the tab invariant, the restore filter, `:bd` words, the property test | `layout.tl`, `layout_commands.tl`, `textbuf.tl`, `tests/windows.lua` | Builder | M |
| 3 | R2: the report of a turn | `messages.rs`, `kernel/reactor.rs`, `api/messages.rs`, `turn.tl`, `messages.tl`, `tests/ui.lua` | Builder | M |
| 4 | R1, R3: `StepWords`, `paw.api.step_words`, the net of R3, the words of `u` | `session/step_words.rs` (new), `session/editing.rs`, `api/keymap.rs`, `defaults/project.tl` | Builder | L |
| 5 | R5: the losses of a dry run in plans | `chain_text/graph.rs`, `api` (`dry_run`), `textbuf.tl`, `graph_text.tl`, `tests/textbuf.lua` | Builder | M |
| 6 | R4: own messages and `tests/action_reports.lua` | `device_rows.tl`, `defaults/parts.tl`, lane keys, the test | Worker | M |
| 7 | Q1: the column `user` and the freeze question | `session` events, `api/processes.rs`, `events/kernel.tl` (generated), `freeze.tl`, `tests/freeze.lua` | Builder | M |
| 8 | Q2: `paw.ui.ask` and the y/n questions | `ui.tl`, `views/cmdline.tl`, `freeze.tl`, `template_keys.tl`, `external.tl`, `ex.tl`, `tests/typed_ahead.lua` | Worker | S |
| 9 | K4: `f` in the inspector and `/d2` in the roll | `fx.tl`, `pianoroll.tl`, tests | Worker | S |
| 10 | S1: one line at a start error, a new project for a path that does not exist | `paw-tui/src/main.rs`, `opening.tl`, tests | Worker | S |
| 11 | S2: one socket for each instance | `paw-proto/src/dirs.rs`, `rpc/server.rs`, `paw-tui/src/main.rs`, `remote.rs`, `paw-mcp/src/kernel.rs`, docs | Builder | M |
| 12 | S3: the doctor asks | `extensions/doctor`, its README | Worker | S |
| 13 | K2, K3 after the owner chooses: the keys and every page that names them | `defaults/keys.tl`, `drums`, `notation`, docs, tutor lessons | Worker | M |
| 14 | The small items, one commit each | see their table | Worker | S each |

Steps 1, 2 and 10 come first, because they remove the Lua errors on
the screen. Step 3 comes before step 4, because the net of R3 uses the
report of R2. Step 8 and the build of ADR 0241 change the same prompts:
give them to one agent, or merge step 8 first. K1 has no step here,
because TASK-952 builds ADR 0241.

## 6. Questions for the owner

1. **K2: `Ctrl-x` on a clip in the arrange view.** Should `+` `-`
   `Ctrl-a` `Ctrl-x` act on the clip at the cursor, as `x` and `~` do?
   Recommendation: yes. The part volume stays on a cell with no clip, on
   `V` over parts and in the mixer. The other choice keeps the volume and
   only makes the message louder. The user then changes the wrong thing
   first, and a change of volume makes no sound to warn.
2. **K3: `ic` is the clip everywhere, the chord moves to `ih`.**
   Recommendation: yes. The drum grid already has `ic` as its clip, and
   two of four views agree. The other choice keeps the chord on `ic` in
   the roll and the score, and gives the clip a new letter in the
   arrange view and the drum grid. Then `ic` has two meanings until a
   user learns the new letter.
3. **S2: the socket path changes.** A script that uses the old fixed
   path must give `--socket`. Recommendation: accept it now, before a
   tagged release (ADR 0008, no compatibility before release).
4. **The folder of a relative name.** In Vim, `:luafile x.lua` reads
   from the current folder of the shell. In paw, each relative name
   (`:e`, `:w`, `:r`, `:luafile`) is in the folder of the project, until
   `:cd` changes it. Recommendation: keep one rule for all names, show
   the folder on `:pwd`, and name the full path in each message of a file
   that is not there. The other choice, the folder of the shell for
   `:luafile` only, gives two rules.

## 7. Overlaps with the other designs

- **TASK-948** (renders): ADR 0229 puts the losses of every writer in the
  quickfix list, and removes the pager of RPP losses. That covers the
  item "the RPP list goes into `:messages` and the problems list". This
  design adds only R2: the message of the write is the report of its
  turn. An export that freezes the screen and `Esc` that cancels it are
  TASK-948's.
- **TASK-949** (sections): the words of `\SH` and of a section move are
  TASK-949's. Until then the net of R3 says what changed.
- **TASK-951** (load and save): the start of a large project, and the
  devices that load at the start, are TASK-951's. Q1 makes the changes
  of those loads not the user's, so they ask no question.
- **TASK-952** (note entry): `.` for each change (ADR 0241) and counts
  in insert mode (ADR 0239) are TASK-952's. [B10] is fixed there. K1
  gives the seam: Q2 is a prompt of ADR 0241, and R3 gives the message
  of `.`.
- **TASK-947** (plugin windows): the repaint of MODO BASS 2 ([P15]) goes
  with the work on plugin windows there (see "Small items").
