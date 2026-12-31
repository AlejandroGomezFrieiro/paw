# Commands, keys and options in Lua

The reference page describes how Lua defines commands, ranges, fields for `:s` and `:g`, keys, operators, text objects, registers and options. Every command and key of paw is in [Keys](keys.md) and in `:help`.

## `paw.command`

```lua
paw.command(name, function(ctx) end, { desc = "..." })   -- ctx.args, ctx.count
paw.cmd("part.add", { "Bass", device = "synth" })       -- run a command
paw.commands.exec("5,8bars.color red")                   -- run a line, as typed after `:`
```

A number before the name of a command is its count, so `:3snippet arp` gives `ctx.count = 3`. A command or a key press is one undo step.

### Keys of a command

The `key` option gives the key, or a list of keys, that run the command. `mode` gives their modes, `"n"` when it isn't given, or a list such as `{ "n", "x" }`. `view` gives the view where the keys work, or a list of views, and without it they work in every view. The hints and the list of keys show `hint` for the key, or `desc` when there's no `hint`. paw maps each key as `paw.keymap.set(key, name, { mode = mode, view = view, desc = hint })` does, and an extension that defines the command owns its keys too.

```lua
paw.command("part.mute", mute, { desc = "Mute the part", key = "M" })
paw.command("transport.loop", loop, {
  desc = "Turn the playback loop on or off: `transport.loop 1 4` sets it to bars 1 to 4",
  key = "gL",
  mode = { "n", "x" },
  hint = "Turn the playback loop on or off",
})
```

A motion, or a key with arguments after the command, is a mapping of its own, with `paw.keymap.set`. paw maps each of its own keys once: a key that paw maps twice in the same mode and view stops paw at the start, with a message that names the key.

### What a command needs

The `needs` option names what the command works on. paw finds it before the command runs and gives it in `ctx`, or it says what's missing and doesn't run the command.

| `needs` | `ctx` gets | Message when it's missing |
| --- | --- | --- |
| `{ part = true }` | `ctx.part`, the part at the cursor | `no part selected` |
| `{ clip = true }` | `ctx.clip`, the clip at the cursor, or the clip of `ctx.clip_id` when the caller gives one | `no clip under the cursor` |
| `{ clip = "fade" }` | the same, from a kind of clip that can do `fade` | `only audio clips fade`, with the kinds that can |

The words of what a clip can do are `fade`, `stretch`, `pitch`, `formants` and `warp` for audio clips, and `notes` and `modifiers` for MIDI clips. A kind of clip gives its own in `can`, and `paw.clip_kinds.capabilities` holds the words of their messages.

```lua
paw.command("clip.tidy", function(ctx) tidy(ctx.clip) end, { needs = { clip = "notes" } })
```

### The words a command reads

The `args` option names what a command reads after its name, in the form that `:help` shows: `[length] [by=N]`. A word with `=` is a named argument, another word is a positional one, and `...` stands for any number of positional words. When a typed command line has a word that `args` does not name, paw shows a warning such as `clip.resize does not read to=2: it takes [length] [by=N]; nothing changed`, and the command doesn't run. A command without `args` reads any word.

```lua
paw.command("clip.resize", resize, { args = "[length] [by=N]", desc = "..." })
```

### Completion of arguments

The `complete` option says what the arguments complete to on the command line, and it takes one of these values:

- The name of a completer, for every argument.
- A list of completer names, one for each argument by position.
- A function that returns strings, or tables `{ text = ..., desc = ... }`.

```lua
paw.command("send.to", fn, { complete = { "parts" } })
paw.command("mood", fn, { complete = function(text, info) return { "calm", "loud" } end })
```

The completers are `commands`, `parts`, `devices`, `part_devices`,
`options`, `views`, `pickers`, `files`, `audio_files` (sound and MIDI
files), `projects` and `openable` (projects, MIDI files and sound files).
You can add more with `paw.commands.completers:put(name, fn)`, and `paw.commands.complete(line)` lists the completions of a line.

The `paths` option names one of the file completers (`files`, `audio_files`, `importable`, `exportable`, `projects`, `dirs` or `openable`). The first argument then completes as a path of that kind, after what the `complete` function gives. The kernel lists the folder, so a folder with many thousand entries completes fast.

```lua
paw.command("show", fn, { complete = function() return { "mixer", "roll" } end, paths = "openable" })
```

### Adjustable parameters

The `adjust` option lists the parameters that the user can change after the command ran. Each entry has a `name`, and may have `min`, `max` and `step` for a number, a `default`, and `values` that the command line suggests.

```lua
paw.command("shift", fn, { adjust = { { name = "grid" }, { name = "strength", min = 0, max = 100, step = 5, default = 100 } } })
```

The command reads its parameters with `paw.commands.params(ctx)`. It gives a table by name, from `name=value` words or from positional words in the order of the list, and a parameter that nobody gave is not in it. A command with `raw = true` gets its text, and `params` reads the same words from it.

`:adjust` runs the last command that has `adjust` again, in place of its undo step. See [Ex commands](ex.md#adjusting-the-last-command). `paw.commands.adjust(args)` does the same from Lua. paw records the command only when it ran outside of another command and changed the project. A command with several forms calls `paw.commands.not_adjustable()` in a form that has no parameters, so that `<Space>.` does not open for that run.

### Ranges

A range before the name of a command gives the command a part of the project, as in Vim. The syntax of ranges is in [Ex commands](ex.md).

| Range | `ctx.range` | Which commands get it |
| --- | --- | --- |
| `:'<,'>name` | `{ selection = set, region = ... }`: the last selection of the focused window, and the region that its members span | all |
| `:5,8name`, `:5name`, `:%name`, `:'a,'bname`, `:.+4name` | `{ bars = { 5, 8 }, from, to }`: beats of the time of the window (inside a subproject, `paw.time.song_beat` gives the beat of the song), without `to` | only those made with `range = true` |
| `:t2,t4name`, `t*`, `t/Drums/` | adds `parts = { ids }` | `range = true`. Other commands run once on each part, with the cursor on it |
| `:g/pattern/name` | `{ items = <the matches> }` | all |

When a view gives an address of its own to a range, such as `:s1,s2` in a score, the command runs once on each clip that the address names. A command with `whole = true` beside `range = true` runs one time, with every clip in `ctx.range.clips`.

`:` in visual mode starts the prompt with `'<,'>`, and while the command runs, `paw.selection.get()` gives the selection and `paw.selection.extent()` the region that it spans, so a command that works on the selection takes the range without more code. `paw.commands.range(line)` separates the range from the rest of a line.

```lua
paw.command("bars.color", function(ctx) local r = ctx.range end, { range = true })
```

### Items of a range with `paw.ex`

A range holds notes, clips or parts. `paw.ex.items(range, kind)` gives the items of one kind (`"note"`, `"clip"` or `"part"`), and each item is `{ kind, part, clip, note, place, at }`, with `at` in the beats of its part, which inside a subproject are the beats of the subproject. A range of time alone holds the items of every part, and in the piano roll it holds the notes of the clips that the piano roll edits.

```lua
paw.command("vel.half", function(ctx)
  local changes = {}
  for i, item in ipairs(paw.ex.items(ctx.range, "note")) do
    changes[i] = { item = item, change = { velocity = math.floor(item.note.velocity / 2) } }
  end
  paw.ex.apply(changes)                  -- one edit for each clip. paw.ex.apply(nil, items) removes them
end, { range = true, desc = "Halve the velocity of the notes in a range" })
```

### Fields of `:s` and `:g`

`paw.ex.field(name, spec)` adds a field to the patterns of `:s` and `:g`, e.g., `:%s/lyric:la/lyric=lu/g`.

| Key of `spec` | Value |
| --- | --- |
| `level` | what the field belongs to: `"note"`, `"clip"` or `"part"` |
| `type` | `"number"`, `"beats"` (takes `1/8`), `"pitch"` or `"text"` |
| `get(item)` | the value of the field |
| `set(item, value, change)` | writes the value into `change`, in the form that `paw.api` keeps |
| `desc` | a description |

```lua
paw.ex.field("fret", { level = "note", type = "number", desc = "the fret of a guitar note",
  get = function(item) return item.note.meta and item.note.meta.fret end,
  set = function(item, value, change) change.meta = paw.util.merge(item.note.meta or {}, { fret = value }) end })
```

In an extension in Teal, the `ctx` of a command is a `paw.contracts.CommandContext` and its range is a `paw.contracts.CommandRange`. An item is a `paw.contracts.ExItem`, the spec of a field is a `paw.contracts.ExField`, and its `change` is a `paw.contracts.ExChange`.

### Ranges in a view of an extension

`paw.ex.view(name, spec)` tells ranges about a view whose beats are not the beats of the song, or that edits some clips.

```lua
paw.ex.view("myview", { song = function(col) return clip_start + col end,
  clips = function() return { clip_id } end, part = function() return part_id end,
  go = function(beat) end })                -- put the cursor at a beat of the song
```

The spec is a `paw.contracts.ExView`. A view with `go` has a time cursor of its own, so `:9`, `@9|`, `:+1/16` and the keys of marks move that cursor. In a view without `go`, they move the cursor of the song.

## `paw.keymap`

```lua
paw.keymap.set("<leader>mz", "command and arguments", { desc = "..." })  -- the leader: a domain (m, the mix), then a key
paw.keymap.set("gx", function(ctx) end)                    -- ctx.count, ctx.register
paw.keymap.set("<localleader>x", fn, { view = "myview" })  -- the leader of one view (a backslash)
paw.keymap.set("gz", fn, { mode = { "n", "x" } })          -- normal and visual mode. "i" is insert mode
paw.keymap.set("}", fn, { view = "arrange", motion = true })  -- a motion: also after operators and in visual mode
paw.keymap.group("<leader>m", "mix")                       -- the name of a prefix in the key hints: `+mix`
```

The keys of one view use `<localleader>`, and `<leader>` keys are only for keys that apply in every view.

When more than one mapping has the typed keys, paw picks one in this order:

1. The mode decides which mappings count.
2. The mapping of the most specific scope wins: a part of the view, then the view, then the global mappings.
3. In one scope, your own mapping wins over the mapping of an extension, and the mapping of an extension wins over the mapping that paw has by default. A mapping from `init.lua`, a command or a script is your own, also when an extension that loads later maps the same keys. Of two mappings of the same kind, the one made last wins.
4. When a longer mapping in any scope starts with the typed keys, paw waits for the next key.

`paw.action.run(name, count)` runs a built-in action of paw by the name of its command, such as `cursor.down`. The built-in actions are `cursor.down`, `cursor.up`, `cursor.first_part`, `cursor.last_part`, `cursor.next_clip`, `cursor.prev_clip`, `jump.back`, `jump.forward`, `scroll by=N` and `zoom by=N`. `jump.back` and `jump.forward` are the commands of `<C-o>` and `<C-i>`, and they run in Lua when the place that they go to is in another scope or another view. `scroll by=N` scrolls the arrange view N bars later, or earlier when N is negative, and it is the command of `zl` and `zh`. `zoom by=N` multiplies the columns of a beat by N, and it is the command of `zi` and `zo`.

After `zl`, `zh`, `zi` or `zo`, the kernel also draws the arrange view at its new place, with no Lua. Lua draws the whole view instead while another view, a float or a closed fold of time shows, while the window shows a scope, a band, a layer or a picture, while a row of the ruler reads the time in sight, while a derived lane waits to be made, and when the window follows the playhead and must scroll to it.

In the piano roll, the built-in actions are `roll.down` and `roll.up` (`j` and `k`, a row down or up, where a gap row of folded rows is one row), `roll.left` and `roll.right` (`h` and `l`, a line of the note grid), and `roll.octave_down` and `roll.octave_up` (`J` and `K`, or `Ctrl-d` and `Ctrl-u`). A move to a new pitch plays it.

A key that you map to the name of one of these commands, as in `paw.keymap.set("<C-n>", "cursor.down")`, runs in the kernel with no Lua when all of these are true:

- The arrange view has the keyboard, in any window. Or the piano roll has it, in normal mode, with a clip open and no scope in its window.
- Closed groups, closed folds of parts, closed folds of time, closed blocks, open lanes, parts open in place under their return row, and a scope with an end in time, such as a subproject or a region, are fine. In a scope with an end in time, the moves stop at its edges. While a fold of time or a block is closed in the window, or the scope has an end in time, the moves still run in the kernel, but `jump.back` and `jump.forward` run in Lua. `scroll by=N` runs in Lua while a fold of time or a block is closed, and in a subproject with its own tempo or meter.
- No other key waits in Lua.

In the mixer, the built-in actions are `mixer.down` and `mixer.up` (`j` and `k`, a row down or up the strip of the cursor) and `mixer.right` and `mixer.left` (`l` and `h`, the next or the previous strip). They run in the kernel in normal mode while no strip of a lane shows, and each other key of the mixer runs in Lua.

In the piano roll, only its own built-in actions run in the kernel, and `h` or `l` runs in Lua when the note grid is a grid of frames or of seconds. Else the key runs in Lua, as before. When Lua runs one of these commands, in visual mode or in a window with a scope, the cursor moves by the same rule as in the kernel, and only a grid of frames or of seconds has its own walk in Lua. A key that you map to a function always runs in Lua, also when the function calls `paw.action.run`.

### Operators and text objects

An operator gets the selection: a set of members, each with a region, and for a set of things such as clips or notes, a reference to its thing (`ref.kind`, `ref.id`, and `ref.owner`, the clip of a note). A motion or a text object after the operator gives a set of one member. With `each = true`, the operator gets the region of each member instead, from the last member to the first, and `ctx.member` is the member. A region has rows `r0` to `r1`, beats `c0` to `c1`, and a kind, which is `"char"`, `"line"` or `"block"`. Counts, text objects, visual mode, `.` and macros then work with the operator, and all that it changes is one undo step. If an `each` operator fails at a member, the members that it did before stay changed in that undo step, and `u` takes them back.

In the arrange view, the kernel keeps the operator that waits for its motion, with its count. The operator's own key again (`dd`) gives whole rows, and a built-in motion (`j`, `k`, `w`, `b`, `gg`, `G`) gives the region from the cursor to where the motion goes. Then the kernel calls the operator one time with that region, and no key goes to Lua.

With `action = "operator.delete"`, `action = "operator.yank"` or `action = "operator.change"`, the kernel does the work of `d`, `y` or `c` itself, on whole parts or on a stretch of time, and calls no Lua function of the operator. After `c`, Lua opens the new clip in the editor of its kind, in insert mode. A text object with `action = "object.clip"` gives the clip under the cursor in the kernel. A key with `action = "edit.delete_clip"`, `"edit.paste"` or `"edit.paste_before"` does the work of `x`, `p` or `P`. Another text object of Lua, or a motion of Lua, gives its own region, as before. On the master part, these keys run in Lua, which says that the master has no clips.

A key that you map to the command `undo` or `redo` runs in the kernel in the arrange view and in the piano roll, with its count, and says what it undid or redid. It runs in Lua while a handler listens for `undo` or `redo`. As with the other keys that run in the kernel, no `command.pre` or `command.post` event comes for it.

In the piano roll, an operator with `action = "operator.delete"` or `action = "operator.yank"` does the work of `d` or `y` on notes in the kernel, when its own key follows it (`dd`, `3dd`) or a move of the roll does (`dj`, `yl`, `d<C-d>`). The notes go to the register, and a delete is one undo step that `.` does again. Another operator, `c` too, gets its region from the kernel after its own key or a move of the roll (`cl`, `c2j`), and runs one time in Lua with it, as in the arrange view.

With `action = "object.note"` or `action = "object.note_around"`, a text object is the note object `in` or `an` of the roll, and `din`, `yan` and `2din` run in the kernel too. A key with `action = "edit.delete_note"` (`x`), `action = "edit.paste"` (`p`) or `action = "edit.paste_before"` (`P`) does its work in the kernel, with a count and a register.

A key with `action = "note.pitch by=N"` moves the note under the cursor N semitones for each of the count, and the cursor goes with it (`+`, `-`, `Ctrl-a`, `Ctrl-x`). A key with `action = "note.velocity by=N"` makes the note N steps louder for each of the count, from 1 to 127 (`]`, `[`). When the roll shows what plays, or a clip plays a derived take, `d`, `x`, `p`, `P` and these keys run in Lua, which says why the clip keeps its notes. When the pointer chose notes or controller moves, `x` runs in Lua. Another motion or text object runs the operator in Lua.

In a text buffer, the kernel keeps the lines and the cursor of each window. The moves have the commands `text.left`, `text.right`, `text.down`, `text.up`, `text.first` (`gg`), `text.last` (`G`), `text.home`, `text.nonblank`, `text.line_end`, `text.word_next`, `text.word_back`, `text.word_end`, `text.big_word_next`, `text.big_word_back`, `text.big_word_end`, `text.find_again`, `text.find_back_again`, `text.half_down` and `text.half_up`. The edits are `text.delete_char` (`x`), `text.delete_before` (`X`), `text.join`, `text.tilde`, `text.put`, `text.put_before`, `text.undo`, `text.redo`, `text.increment` and `text.decrement`. An operator with `action = "text.delete"`, `"text.yank"`, `"text.lower"`, `"text.upper"` or `"text.swapcase"` runs in the kernel on whole lines (`dd`, `yy`, `guu`). In normal mode these keys run with no Lua. Another motion, a text object, `c` and visual mode run in Lua, which calls the same motions and edits of the kernel (`paw.api.textbuf_move`, `textbuf_operate`, `textbuf_edit`).

An operator written for a region before paw had sets of members must change. It gets the set now, and a read of `r0`, `r1`, `c0`, `c1`, `clips`, `notes`, `nodes`, `visual` or `object` on the set stops it with the error `operator got a selection: pass each = true or read sel.members`. `paw.selection.ids(set)` gives the ids of the things of a set, and `paw.selection.notes(set)` its notes by the id of their clip, for `paw.edit.roll.inside_each(notes, region, clip_id, only)`.

```lua
paw.keymap.operator("gR", function(region, ctx)
  for _, id in ipairs(paw.edit.arrange.parts(region)) do
    for _, clip in ipairs(paw.part(id):clips()) do
      if clip.start >= region.c0 and clip.start < region.c1 then clip.name = "take" end
    end
  end
end, { view = "arrange", desc = "Name clips `take`", each = true })

paw.keymap.textobject("ip", function()               -- from the cursor to the playhead
  local row = paw.cursor.index()
  return { kind = "char", r0 = row, r1 = row, c0 = paw.cursor.beat, c1 = paw.transport.position }
end, { view = "arrange", desc = "Up to the playhead" })
```

### Registers, selections and typed keys

| Function | Effect |
| --- | --- |
| `paw.keymap.setreg(value, name)`, `paw.keymap.getreg(name)` | write and read a register. A register holds data: each read gives a new table, so compare two values by what they hold, not with `==`. A value with a function, a table inside itself, number keys that are not a list from 1, or a text that is not UTF-8 is an error |
| `paw.keymap.registers` | the registers by name. `paw.keymap.registers.a = nil` empties `a`, and `pairs(paw.keymap.registers)` lists each register that holds a value |
| `paw.selection.get()` | the selection, a set of members, while a command runs |
| `paw.selection.extent()` | the region that the selection spans |
| `paw.selection.last()` | the selection that is open, or the last selection of visual mode (`'<,'>`) |
| `paw.selection.with(set, fn, ...)` | run `fn` with `set` as the selection, as `:'<,'>` does. `paw.selection.ranges({ region })` makes a set of one region |
| `paw.selection.keep(set, fn)` | the members of `set` for which `fn(member, index)` is true, as a new set, or nil when none is |
| `paw.selection.split(set, how)` | the ranges of `set` split by `bar`, `2bar`, a note value or a pattern of steps (`x.`), as `Alt-S` splits them. Gives nil and the reason when it cannot |
| `paw.selection.kind(name, spec)` | a kind of thing that a selection holds. Besides where its things are, `spec.inside(region)` gives the things in a range, `spec.origin()` the tick of the song at the start of the view, `spec.note_grid` makes a split use the grid of the note editors, and `spec.holds` names the kind of the things that a thing holds, for `s`. The view of `spec.view` then gets the keys of a set, and `m` takes the thing that `spec.at()` gives. The first kind of a view is its main kind. The event `selection.kind` says that a kind was declared |
| `paw.selection.kinds_of(view)` | the names of the kinds of the view, in the order they were declared |
| `paw.selection.set_last(set, win)` | make `set` the last selection of the window, for `gv` to open, as `m` in the event list does |
| `paw.keymap.feed("3jdd")` | keys as typed |
| `paw.keymap.normal("dic")` | keys as typed, from inside a mapping |
| `paw.keymap.at_members(set, keys, what)` | type the list of keys `keys` (`paw.keymap.parse("x")`) in normal mode at each member of `set`, from the last to the first, as `@a` in visual mode does. A run that fails stops the rest. The message starts with `what` (`played @a`). Gives true when every run ended |
| `paw.keymap.macro(name)` | the keys of the macro in register `name`, or nil with a warning |
| `paw.edit.arrange.yank(region)`, `paw.edit.arrange.paste(value)`, `paw.edit.roll.delete(clip, region)` | the edits of the keys `y` and `p` in the arrange view and `d` in the piano roll |

### A grid for a view

A view of an extension can have a grid, which says where its cursor is and how to move it, and then counts, motions and visual mode work in the view.

```lua
view.grid = { get = function() return row, beat end, set = function(row, beat) end, step = function() return 1 end }
-- Optional: where the thing under the cursor ends (a note). A selection that ends on it then includes it. Without it, the selection ends one step after the cursor.
view.grid.extent = function(row, beat) return beat + 1 end
-- Optional: the grid as the status line shows it, when it is not a note value.
view.grid.label = function() return "1/8t" end
```

The grid of time is in `paw.timegrid`. `paw.timegrid.step()` gives the step of the grid of the arrange view in beats. `paw.editor.step()` gives the step of the note grid of the note editor that has the keys, at the zoom of its window, and `paw.timegrid.step("note")` the step of the note grid at the zoom of `paw.opt.note_zoom`. `paw.timegrid.window()` gives the lines of the grid as whole ticks, 61440 to a beat: `g:next(t)`, `g:prev(t)` and `g:lines(from, to)`.

## Options

```lua
paw.opt.grid = 0.5                            -- every option is in runtime/lua/paw/options.tl
paw.option.define("my_option", 42)
paw.option.define("lanes", 4, { min = 1, max = 16, integer = true })
paw.option.define("look", "plain", { values = { "plain", "fancy" } })
```

- An option with a default takes values of the type of the default. An option with no default names its type in the spec, as in `paw.option.define("seed", nil, { type = "number", integer = true })`, and `paw.option.define` refuses an option with neither.
- The numbers of the runtime have ranges, e.g., `grid` from 1/128 to 64 beats and `velocity` from 1 to 127.
- `paw.opt.grid = "abc"` is an error that says what `grid` takes, and `:set grid=abc` shows the error and does not change `grid`.
- An option that nobody defined takes all values.

The third argument of `paw.option.define`:

| Key | Value |
| --- | --- |
| `min`, `max` | the range of a number |
| `integer` | true for whole numbers only |
| `values` | the only strings or booleans that the option takes |
| `type` | a list of types, for an option such as `part_height` that is a number or `"auto"` |

`paw.option.define` gives a handle of the option, where `handle:get()` gives the value and `handle:set(value)` sets it. In Teal, the handle has the type of the default. `paw.option.spec(name)` gives the third argument of an option, and `paw.option.check(name, value)` checks a value without setting it.
