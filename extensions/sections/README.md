# sections

The sections extension adds song sections, which are named parts of the timeline such as intro, verse and chorus.
A section is a region of the song (`paw.regions`), so `:region`, the ruler's
row of regions, `]r` and `paw://marks` show and change the same sections.
When you add a section, it runs to the start of the next section, or to the
end of the project for at least one bar.

Sections are text objects and motions, so your usual operators work on a
full section. They are also the units that you arrange the song with, so you can move a chorus
past the verse, repeat it, cut it, or copy it to another place. Each edit
applies to every part, takes the tempo, the meter, the key, the marks and
the regions of the section with it, and is one undo step.

```lua
paw.ext.load("extensions/sections")   -- or put it in ~/.config/paw/extensions
```

![The demo song named Intro and Verse with \Sa, [[ and ]] going between them, \S& repeats the verse after itself on every part, and u undoes it, and 2u takes the names away](images/tui-sections.gif)

## Try it

1. Type `:ext.load sections`, and open a song.
2. Put the cursor on bar 1. Press `\Sa`, type `Intro` and press Enter, and the
   name `Intro` appears on the ruler's row of regions.
3. Move the cursor to bar 5. Press `\Sa`, type `Verse` and press Enter.
4. Press `[[`, then `]]`, and the cursor goes to the start of each section.
5. Press `\S&`, and the verse repeats after itself on every part. Press `u` to
   undo it.

## How to

### How to move a section

- To move it past the next section, press `\SL`. To move it past the
  section before, press `\SH`. A count moves it further.
- To move it to any place, type `:section.move Bridge before=Breakdown`
  or `:section.move Bridge after=Outro`.
- To move only its clips and automation, and not its tempo, meter, key,
  marks and regions, add `!`: `:section.move! Bridge before=Breakdown`.

### How to repeat or copy a section

- To repeat a section after itself, press `\S&`.
- To put a copy of another section before the section at the cursor, press
  `\Sc` and choose the section.

### How to edit a full section with an operator

Use the text object `is` after the operator:

- `dis` empties the section on every part. With ripple on
  (`paw.opt.ripple`), it closes the gap and moves the marks and the tempo
  changes after it too.
- `yis` yanks it, and `glis` loops it.
- `>is` moves its clips, and `vis` selects it.

### In the graphical window

- Choose More, then Sections, or "Open in a window" on `<localleader>Sl`, to open
  the list in a window of its own.

## Reference

### On the screen

- The name of each section is on the ruler's row `regions`, because a
  section is a region.
- The column where each section starts has a tint across the parts.

### Keys

In the arrange view.

| Keys | Effect |
| --- | --- |
| `]]` `[[` | `]]` goes to the start of the next section, and `[[` goes to the start of this section, or of the section before. A count goes further. After the last section, `]]` goes to the end of the project. They are motions, as in `d))`, `y((` and `v))` |
| `is` | text object for the section under the cursor, on every part. `2is` takes that section and the next |
| `as` | the same text object, made wider to full bars (for a section that starts with a pickup) |
| `<localleader>Sa` | adds a section at the cursor and asks for a name, and Tab offers the usual names. The section that holds the cursor ends there |
| `<localleader>Sr` | renames the section at the cursor |
| `<localleader>Sx` | removes the section. The section before it then runs to where it ended, and the clips stay |
| `<localleader>Ss` | goes to a section, chosen from a list |
| `<localleader>Sl` | shows the list of sections |
| `<localleader>SL` `<localleader>SH` | moves the section later, past the next section, or earlier, past the section before. A count moves it further |
| `<localleader>S&` | repeats the section after itself, and moves the rest of the song later |
| `<localleader>Sd` | deletes the section from every part and closes the gap, and the section goes into the register |
| `<localleader>Sy` | yanks the section with its automation and its name |
| `<localleader>Sp` `<localleader>SP` | inserts the register after or before the section at the cursor, on every part, and moves the rest later. The register holds the clips, the automation and the name, and no tempo, meter or key |
| `<localleader>Sc` | inserts a copy of a section, chosen from the list, before the section at the cursor |

- Registers (`"a<localleader>Sy`), counts and `.` work as in all views.
- `<localleader>Ss` and `<localleader>Sc` choose with `paw.pick`, and without it they
  ask for a name on the command line (Tab completes).
- `<localleader>Sl` shows the list of sections over the views. From the list,
  you can go to a section, rename it, add one at the cursor, or remove one (see
  `section.list`).

### Commands

| Command | Effect |
| --- | --- |
| `section.add [name] [at=beat]` | adds a section at the cursor, or at a beat. It asks for the name if there is none |
| `section.rename [name] [section=old]` | renames the section at the cursor, or the section that `section=` names |
| `section.remove [name]` | removes a section. The section before it runs on, and the clips stay |
| `section.list` | shows the list of sections, where `j` `k` choose one (or a click), Enter (or a second click) goes there, `r` renames it, `a` adds one at the cursor, `x` removes it, and `q` closes |
| `section.goto [name or number]` | goes to a section, and with neither a name nor a number you choose from the list |
| `section.move [name] [by=1]` | moves a section past the section after it. `by=-1` moves it earlier. `before=Breakdown` puts it before the section that it names, and `after=Outro` after it |
| `section.move! [name] ...` | moves only the clips and the automation of a section, as `section.move` does. The tempo, the meter, the key, the marks and the regions stay |
| `section.duplicate [name]`, `section.duplicate! [name]` | repeats a section after itself. With `!`, only its clips and automation |
| `section.delete [name]`, `section.delete! [name]` | deletes a section and closes the gap, and the section goes into the register. With `!`, only its clips and automation go |
| `section.yank [name]` | yanks a section into the register |
| `section.put [before=true]` | inserts the register after (or before) the section at the cursor |
| `section.copy [name] [after=true]` | inserts a copy of a section before (or after) the section at the cursor |

Without a name, the commands act on the section under the cursor. A name
matches exactly first, then without regard to case, and then by its start (`chor`).

### What moves

- Each command that arranges acts on every part at the same time.
- Clips across an edge where the song changes are cut there first, and
  the pieces go with their sections. A MIDI note belongs to the piece that it starts in,
  and becomes shorter to fit in it, as with the built-in operators.
- A clip that moves keeps its id and its `meta`. When a clip is cut at an
  edge, the pieces that move do not keep its `meta`, as with the built-in
  operators, and the message counts these clips.
- Automation lanes (volume, pan and device parameters, on every part and
  the master part) move with their sections. Each piece of the song takes
  the values of the lane at its edges as points, so a moved section sounds
  as before. Where it touches a different section, the lane steps from one
  value to the other, and paw then removes the points that it made and
  that change nothing.
- The tempo, the time signature and the key go with their section. A
  section starts at its new place with the tempo, the meter and the key
  that it had, and the music after it goes on with its own. A section
  that is not whole bars long makes a new bar start at its end, and the
  message says so.
- The marks and the regions in a section move with it, and the region of
  the section too. A duplicate or a copy makes copies of them, and a mark
  that a copy makes has no letter.
- A region that crosses an edge of the move stops it, and nothing
  changes. The message names the region, and `!` moves the clips and the
  automation only.
- A song can have key changes and no key at its start. A move that puts
  bars with no key after a key change stops, because those bars would
  play in that key. The message says `bars 1 to 4 have no key. Set the
  key of the song first (:key at bar 1)`.
- A region over the song grows when you repeat its last section, so the
  copy is inside it too.
- A delete names the marks, the regions and the key changes that go
  with the section, such as `deleted Verse, bars 9 to 16, with 1 mark
  and 1 key change, into register "`.
- The message says what moved, such as `moved Bridge before Breakdown,
  now bars 77 to 86: 14 clips on 9 parts, 2 marks and 1 region, with 78
  bpm, 6/8 and A minor`. It names the tempo, the meter and the key that the
  section brings where they differ from the values at its new place.
- The loop and the playhead do not move.

### The Lua module

```lua
local sections = require("sections")

sections.list()                 -- { { index, id, name, start, finish }, ... } in order
sections.at(beat)               -- the section that holds a beat, or nil
sections.current()              -- the section under the edit cursor
sections.find("chor")           -- by name: exact, any case, or its start
sections.get(which)             -- an index, a name, a section, or nil for the current one
sections.next_start(beat)       sections.prev_start(beat)

sections.add("Chorus", 64)      -- a region. Fails if a section starts there
sections.rename("Chorus", "Hook")
sections.remove(3)              -- the section before runs on

-- Arrange, on every part, with paw.time.rearrange. Each returns the
-- section at its new place and the message.
sections.move("Verse", { by = 1 })            -- past the next section. -1 past the section before
sections.move("Bridge", { before = "Breakdown" })
sections.move("Bridge", { after = "Outro", parts = true })   -- the clips and the automation only
sections.duplicate("Chorus")
local value = sections.delete("Bridge")   -- a register value and the message
sections.insert(value, 96)                -- moves what is at 96 later and puts it there
sections.copy("Chorus", 128, "after Outro")
sections.yank("Chorus")

paw.on("sections.changed", function(event) print(#event.sections) end)
```

- The project keeps the sections as its regions, so they are saved with
  the project, and `u` undoes each change. The option `section_level`
  (1 when not set) gives the level of the regions that are the sections:
  1 for the regions that no region holds, 2 for the regions inside them,
  as in a song with one region over all of it.
- A project of an older version of the extension kept its sections in
  `project.meta.sections`. When such a project opens, paw makes a region
  for each section, unless a region has its start and its end already.
  The other regions stay. paw removes the old list and says `sections:
  the 6 sections of the old list are regions now (:w keeps them)`. The
  change is part of the opened project, so `u` does not bring the old
  list back.
- paw sends `sections.changed` when the list changes for any reason, such as edits,
  undo, redo, or a new or opened project. It sends the event when the command that
  changed the list returns, or at `paw.flush()`.
- A register value from `sections.yank` or `sections.delete` is an ordinary
  `range` value, so `p` and `P` paste it too, from the cursor part down,
  without automation or names. The value also has `lanes` and `sections`.

### Limits

- The status line does not show the current section, because the extension adds no
  component to the status line.
- An insert finds parts by their position, so if you add, remove or move
  parts between the yank and the insert, its clips go on the parts that
  are now at those positions.
- An insert finds automation by target, parameter and position of the
  device on the part. paw drops a lane that has no match where the section
  goes.
- Notes that sound across the edge of a section become shorter and do
  not continue into the next piece.
- The right half of a clip cut at the edge of a section is a new clip, which
  keeps the `meta` of the clip but not its id.
- You cannot drag sections with the pointer.
