# tutor

The tutor extension is a course for new users inside paw, in the way that `vimtutor` teaches Vim. It has eighteen
lessons of about ten minutes each, and each lesson uses a practice project of its own. A
panel at the bottom tells you what to do next in a sentence or two, with
the exact keys, and it sees when you finish the step, tells you, and continues.
Each lesson ends with something that you made or changed and can hear.

The same lessons are available as text in [the
course](../../docs/tutorials/course/README.md), together with a page of keys to keep
beside the keyboard, [Keys, by idea](../../docs/reference/keys.md).

```lua
paw.ext.load("/path/to/paw/extensions/tutor")   -- in ~/.config/paw/init.lua
```

![:tutor! opens lesson 1 in a practice project: the introduction, then the panel along the bottom. It tells which key to press and sees each step done, and the tutor closes again](images/tui-tutor.gif)

## Try it

1. Type `:ext.load tutor`, then `:tutor`, and a page about lesson 1 opens.
2. Press any key, and the page closes and the panel at the bottom tells you
   the first step.
3. Do the step, and the panel tells you that it is done and shows the next
   step.
4. Press `<Space>hh`, and the panel shows a hint for the step.
5. Press `<Space>hq`, and the tutor closes and your project opens again.

## How to

### How to continue the course

Type `:tutor`. The course continues where you stopped.

### How to choose a lesson

- Type `:tutor 5` or `:tutor visual`, and a lesson that you started continues
  where you were.
- To see all lessons and your progress, press `<Space>hl`.

### How to start a lesson when your project has changes

- Save the project with `:w`, then type `:tutor 3`.
- Or type `:tutor! 3`.

Warning: `:tutor!` discards the changes of your project that are not
saved.

### How to add a lesson

1. Write the lesson as a Lua table (see [Lessons](#lessons)).
2. Call `require("tutor").register(lesson)`. To put the lesson after another
   lesson, call `register(lesson, { after = "visual" })`.
3. Run the suite, because `tests.lua` plays every registered lesson.
4. If the lesson is in this extension, write the course again from the top
   of the repository:

   ```sh
   paw --clean --no-plugins -l extensions/tutor/make-docs.lua
   ```

   The tests fail while the files and the lessons differ.

## Reference

### Commands

| Command | Effect |
| --- | --- |
| `:tutor` | the course, where you stopped (lesson 1 the first time) |
| `:tutor 5`, `:tutor visual` | a lesson by number or name, and a lesson that you started continues where you were |
| `:tutor list`, `:tutor.list`, `<Space>hl` | the lessons and your progress, to choose one |
| `<Space>hh` (`:tutor hint`, `:tutor.hint`) | a hint for the step |
| `<Space>hn` (`:tutor next`, `:tutor.next`) | skips the step, or at the end of a lesson goes to the next lesson |
| `<Space>hr` (`:tutor restart`, `:tutor.restart`) | starts the lesson again from a new practice project |
| `<Space>hq` (`:tutor quit`, `:tutor.quit`) | closes the tutor and opens your own project again |
| `:tutor reset` | forgets all progress |
| `:tutor.try sections` | loads one of the bundled extensions for this session (lesson 16) |

A lesson starts with a page about it, which gives its subject, the idea of its keys,
and what is different for a user of Vim, and any key closes the page.

### Your project during a lesson

- A lesson opens its own practice project, so your project closes while
  you practice, and `<Space>hq` opens it again, as it is on the disk.
- If your project has changes that are not saved, the lesson does not
  start, and the tutor tells you. Save first (`:w`), or start with `:tutor! 3`.
- An untitled empty project is replaced.
- The tutor never writes to your project. When you leave, it restores the
  options that lessons change, which are `grid`, `note_grid`, `octave`, `velocity`,
  `ripple` and `clip_length`.
- If you open another project during a lesson (`:e`), the tutor waits, and
  `:tutor` returns to the lesson.

### Files

The tutor keeps your progress in its own directory, which is
`$XDG_STATE_HOME/paw/tutor` (`~/.local/state/paw/tutor`), or the directory
of the option `tutor_dir`.

| File | Contents |
| --- | --- |
| `progress.lua` | the lesson and the step where you are, and the steps that you did |
| `practice/<lesson>/` | the practice projects, each a project folder with its recordings in `media` |

When you quit paw in a lesson (`:q`, `ZZ`, `ZQ`), the tutor saves the
practice project and your place, and `:tutor` continues from there next time.
`:reload` keeps the tutor where it was.

### Lessons

[The course](../../docs/tutorials/course/README.md) lists the lessons. The
built-in lessons are in `lua/tutor/lessons/`, in order in
`lua/tutor/lessons/init.lua`, and an extension can add lessons about itself.

```lua
require("tutor").register({
  id = "euclid",                          -- letters, digits, dashes: names the practice file
  title = "Euclidean rhythms",
  intro = [[What the lesson is about, shown when it starts.]],
  idea = [[The idea behind the keys.]],    -- optional
  vim = [[Where this differs from Vim.]],  -- optional
  setup = function(look)                   -- makes the practice project, with the public API
    local t = paw.add_part({ name = "Drums" })
    t:add_device("drums")
  end,
  at = function(look) paw.cursor.set_part(paw.part("Drums")) end,   -- optional: where to start
  steps = {
    {
      say = "Press `o` to add a part.",   -- one or two sentences, with every key in backticks
      keys = { "o" },                     -- exactly what the learner types, for the tests
      start = function(ctx, look) ctx.parts = #paw.parts() end,      -- optional
      check = function(ctx, look) return #paw.parts() == ctx.parts + 1 end,
      done = "A new part.",              -- said when it is done
      hint = "`o` is a small o.",         -- optional, for `,hh`
    },
  },
  outro = "What the learner did.",
})
```

Checks: the tutor calls `check(ctx, look)` after every event and a few
times a second, and the function returns true when the step is done. `ctx` is the table
of the step, which `start` fills and in which the tutor records what occurred
after the step started. `look` reads the table:

| `look.` | Returns |
| --- | --- |
| `ran(ctx, "undo")` | true when the command ran. Aliases count as their command: `:w` is `write` |
| `saw(ctx, "transport.play")` | true when the event occurred |
| `said(ctx, "text")` | true when a message with the text showed |
| `played(ctx)` | true when the transport played and stopped |
| `became(ctx, "name", condition)` | true when the condition is true after it was false, for an end state that can already be true |
| `names(part)`, `layout(part)`, `clips(part)`, `clip(part, name)`, `melody(clip)` | what a part or a clip holds, as text |
| `cursor_part()`, `focused()`, `mode()`, `float()`, `visible(view)`, `roll()`, `device(part, kind)`, `param(device, key)`, `register(name)` | where the learner is |
| `notes("C4:0:1 E4:1:1")`, `drums(rows, bars)`, `beat`, `pulse(pitch, beats)`, `chord(pitches, beats)` | helpers for `setup` |

A check must not be true before the step is done, even when the learner
skipped the step before. Use `ran`, `became` or a value saved in `start`,
and not an end state that the project can already have.

Keys: `keys` lists what the learner types, in the notation of Vim.
Each string must also be in backticks in `say` (or `hint`), and the tests check
this, so the text and the test stay the same. Other items are:

| Item | Effect |
| --- | --- |
| `{ advance = 300 }` | lets the time pass, in milliseconds, so that the learner can listen |
| `{ sim = function(lesson, advance) end, instead = { "keys" } }` | what a person does away from the computer keyboard: a test tone on the input, MIDI notes, a quit. `advance(ms)` lets the time pass between two notes |
| `{ sim = "quit", instead = { ":q", "<CR>" } }` | quits |

Other fields:

- `unchecked = "why"` in place of `check` marks a step that the tutor cannot
  see, and the panel tells the learner to press `<Space>hn` when done.
- `on_quit = true` makes the step complete when you quit paw.
- `browser_lacks = "sound input or MIDI keyboard"` on a lesson says what
  the lesson needs that paw in a browser doesn't have. The course page in
  the browser then gives no buttons for the lesson, and it tells the reader
  to do the lesson in paw on their computer. On a step, it gives the step
  a button that skips it, and it says why.
- `test = { before = fn, after = fn }` on a lesson prepares the test run
  (an audio engine with a test input) and removes what it made (files
  written beside the program).

Tests: `tests.lua` plays every registered lesson from start to end, and it
types the keys of each step one at a time, as the kernel gets them. It
checks the following:

- that the panel shows the step on the screen
- that the tutor does not see the step before its keys, or before the last
  of them, and that it sees it after
- that a skipped step does not complete the next step
- the hints, a restart, a quit, the return after a restart of the program,
  unsaved projects, and the list of lessons

A new lesson is tested when you add it, so you write nothing more.

The text: `make-docs.lua` writes `docs/tutorials/course/` from the
lessons, with a page for each lesson and
[the course in your browser](../../docs/tutorials/course/in-the-browser.md),
which has every lesson on one page beside a live paw. On that page, the
"Type it" button of a step types the step's `keys`. It waits a moment
between two parts of the keys, so that you see each part happen, and a wait
is two seconds at least, so that you can listen. A step with a `sim`
function has no button, and the button of an `unchecked` step types
`<Space>hn`.
A person writes `docs/reference/keys.md` by hand, and the tests check that
each key in its first column is a key of paw.

### Steps that the tests cannot do

The tests type the keys of every step. Where a person does something else,
the tests act in place of the person, and two steps are not checked:

| Lesson, step | What the learner does | What the tests do |
| --- | --- | --- |
| 1, 8 | `:q` quits paw | send `:q` (`command.pre`) without a quit. The tutor saves the place on that event |
| 12, 1 to 3 | records from a microphone | the test tone of the silent engine is the input |
| 12, 5 | plays a MIDI keyboard | `paw.midi.note_on` and `note_off`, as if from a port |
| 9, 9 | adds a plugin and opens its window | **unchecked**: the plugins are different on each computer, and a window needs a desktop |
| 15, 4 | copies lines into `~/.config/paw/init.lua` and types `:reload` | **unchecked**: the tutor does not read or write your configuration |

- The tests check a step where you listen by the transport, which means that the transport played and
  stopped, but they do not check what you heard.
- The mixdiag step of lesson 16 checks that a measurement started and not its
  result.
- Lesson 9 teaches plugin windows through what paw reports for a built-in
  device (it has no window).

### What the course does not teach

- the graphical frontend (`paw-gui`) and the pointer
- the control socket (`paw ctl`) and the MCP server
- extensions beyond a mapping and a command (operators, text objects and
  views of your own), and the Lua API beyond `:lua` lines
- plugin parameters through automation (`:lane.add ... device=`), and pan
  automation
- the edits of audio clips (fades, crossfades, `:clip.import`)
- `:engine`, sample rates and latency, `:midi.select`
- `<C-v>` blocks in the piano roll, `o` in visual mode, `ac` `it` `ie`, `=`,
  `S` `J` on clips, `<A-j>` `<A-k>`, zoom and scroll (in the text of the
  lessons and in `keys.md`, but not practiced)
- ripple edits, and tempo and time signature beyond `:tempo`
- controller edits, autosave, stems and other export options, and more
  options of recording

### Limits of the extension interface

- No event tells the tutor that a key was handled. When a
  float closes (`paw.ui.close`) or the key hints show, there is no event, so
  the tutor also looks on a 200 ms timer. Timers do not run in `paw -l`
  scripts, so the tests call `tutor.poll()` after each key. To do: add an
  event `key.done` that `paw._kernel.key` sends after each key, with the
  key and the mode, and add `ui.float_closed`.
- The tutor finds `$XDG_STATE_HOME/paw` itself.
  `paw.api.env().state_dir` now gives the directory, but the tutor does not use it
  yet.
- `paw.project.save(path)` makes `path` the file
  of the project (as `:saveas` of Vim), and the tutor has no way to save a copy. The tutor can only save the
  practice project in place, so it keeps the state of a step only when it
  saves the practice project (when you leave, quit, or type `:w`). After a
  crash, the lesson continues at the step of the last save. To do: add
  `paw.project.write_copy(path)` or `save(path, { copy = true })`.
- Nothing resets the remembered state of a view, so the tutor sets
  `paw.ui.views:get("inspector").row = 1` and `paw.ui.views:get("pianoroll"):set_step(nil)`
  directly at the start of a lesson.

### Problems found while the lessons were written

paw keeps these behaviors as they are, and the lessons teach them as they are. Each
row gives the lesson and a change that would help a new user.

| Lesson | What occurs | What would help |
| --- | --- | --- |
| 12 | After `<Space><Space>` stops a take, record mode stays on (`rec` lit), the next `R` stops record mode, and the next `<Space><Space>` records again, so the lesson must teach `R` then `<Space><Space>` | Stop record mode when the transport stops, or make `R` always start a take when stopped |
| 9 | The devices view keeps its row when the part changes, so `<Space>dd` can open on a row of the list of another device | Start at the top for a new part |
| 3, 10 | Prompts have text in them (`grn` with the old name, `A` with the current value), and new text goes at the end, so the lesson must teach `<C-u>` first | The first key replaces the text, as in the lyric prompt of the vocal editor |
| 4 | The note length set with a digit in insert mode stays for the session, across clips, and it is also the length that `<CR>` gives a new note in normal mode, but nothing shows it outside insert mode | Reset it when insert mode ends, or always show it in the title row of the piano roll |
| 3 | A clip made with `i` `m` has the name `midi` | No name, or the name of the part |
| 3, 4 | `a` adds a device in the arrange view but appends notes in the piano roll, while a user of Vim expects "append" in both | Say so in `?`, or move "add device" to another key |
| 5, 7 | Mute has four keys with two meanings: `M` the part, `~` the clip, `gc` clips and `gcc` the part. and `~` on a `V` selection mutes the parts, but on a `v` selection it mutes the clips | One rule: `gc` for clips, `M` for parts, everywhere |
| 6 | `dw` from a gap deletes nothing (a note belongs to its start), so `.` after a move into a gap does nothing, with no message | A message when the region of an operator is empty |
| 2 | Many terminals and tmux cannot tell `<S-CR>` (play from the playhead) from Enter | A second key, such as `g<Space>` |
| 13 | `:w name` is the `:saveas` of Vim, so the project moves to the new file, while a user of Vim expects a copy, which only `:export project copy/` writes | `:w name` for a copy, as in Vim |
| 14 | Key hints group `grn` and `grc` as `r +2 more` under `g` and hide the rename keys | List the keys of the group when there are few |
| none | `command.pre` and `command.post` carry the alias typed (`q`, `w`) and not the command (`quit`, `write`), so an extension that listens for `quit` does not see `:q` | Add the name of the command to the event |
| none | In a script, `paw.project.save` while an undo step is open counts later edits of that step as saved (`modified` is false after a part is added) | Close the open step before the save |

## About

The order of the lessons follows the order in which a person needs things.
First you learn to play and quit (1), then to move (2), and then to make something to
hear (3, 4).

The grammar (5 to 8) comes when there is something to edit, because everything
that follows is easier with it. The grammar comes first on clips, where it is
easiest to see, then on notes, and then with the selection first. After that,
the lessons show where deleted and yanked things go.

The studio lessons (9 to 13) follow the order in which a song is made, with
sounds and balance first, then loops to work on a part, then recording, and a
file at the end. The
next three lessons are for work alone, and they cover how to find any key, how to change
paw, and what the extensions add. Lesson 17 edits by line, as Ex does. Lesson 18 splits a chain in the devices view.

Each lesson teaches the idea of a family of keys and not a list, and the `?` page
and the pickers give the lists. The first page of each lesson tells you where
the keys differ from Vim, so a user of Vim can go fast, and a person
who never used Vim still gets the full explanation.
