# Selections as sets (design)

Status: proposed, 2026-11-30. The proposed ADR is
`architecture/decisions/0097-selections-are-sets.md`. Each open question
has a decision with its reason (part 13). The owner said not to wait on
them.

## 0. The problem

A selection in paw is one range in each seat. In Helix and Kakoune, a selection is
a set of many ranges, and each key acts on each member of the
set. A musician needs the same: the pad clips of two verses and not of
the chorus, the hats on the offbeats and not on the beats, three
compressors of a long chain and not the fourth. Today each of these is
many steps and many undo steps, or it needs `:g` and a query.

The selection is a contract that every view reads: `paw.keymap.selection()`,
the `Region` record, the operators, `'<,'>`, the registers, dot and the
scene. The API lock freezes these contracts. The change must come
before it. The curve editor (bundle CE1) needs a set of points now.

## 1. What paw does today

The facts below come from the code on main (base 752cd81e) and from
captures of the real screens at 80x24 and 120x40.

| Fact | Where |
| --- | --- |
| One `Visual` record in the keymap: its `kind` (`v`, `V`, `b`, `clips`), one fixed end, and the view. `gv` keeps one last selection. | `runtime/lua/paw/keymap.tl:164`, `:349` |
| `paw.keymap.selection()` gives one `Region`, from the fixed end to the cursor. `:'<,'>` puts one region in its place while a command runs (`with_selection`). | `keymap.tl:1367`, `:1395` |
| `Region` is already a set in three places: `clips` (chosen with the pointer), `notes` (a text object such as `iv`), `nodes` (a text object of the devices view). Each view reads its own field. | `runtime/lua/paw/contracts.tl:457` |
| An operator gets one region: `fn(region, ctx)`. In visual mode the keymap calls it once. | `keymap.tl:1573` |
| Three more stores of chosen things live beside the keymap: the clips that the pointer chose (`paw.frontend.chosen_clips`), the notes that the pointer chose (`chosen_notes`), and the controller moves of the roll (`paw.controls.chosen`). | `frontend/core.tl:709`, `controls.lua:34` |
| Dot replays the keys of the last change. A visual change replays the keys of the selection too. | `keymap.tl:2235` |
| A register is a table with a `kind`. The module that yanks decides the rest. A macro is the kind `keys`. | `keymap/registers.tl:13` |
| `:select` runs a structural query and makes a visual selection of what it finds. | `docs/reference/queries.md` |
| The scene sends one region in `Modal.selection` every frame. The chosen clips go one by one in the clip props (`selected`). | `frontend/state.tl:278` |
| 52 places call `keymap.selection()` or `last_selection()`, in the core, the views and five extensions. | `grep -rn "\.selection()" runtime/lua extensions` |

The captures show these points:

- `vic` on a note in the piano roll shows `V-BLOCK` in the status line,
  because the text object gives a region of the kind `block`. The mode
  name tells the shape of a region, not what the user chose.
- The status line already gives a short summary of a selection
  (`bars 1–8 · 3 parts`), and the devices view puts one in its title
  (`Bus · 2 nodes`). The design keeps both places.

## 2. The model

A selection is an ordered set of members in one window. One member is
the primary member.

```text
Selection
  view      the view that the set belongs to
  family    "ranges" or "objects"
  kind      for objects: clip, note, point, move, node, lane, part,
            or a kind that an extension defines
  members   the members, in the order of the view (time, then row)
  primary   the place of the primary member in members
Member
  region    rows r0 to r1, ticks c0 to c1 (c1 not included),
            and a shape: cells (v), rows (V) or block (Ctrl-v)
  ref       for objects: the id of the thing and its owner
```

### 2.1 One family in each set

A set holds ranges of time and rows, or it holds objects of one kind.
It never holds both.

- A range is time on rows: bars on parts in the arrange view, time on
  pitches in the piano roll, places along the signal in the devices
  view. An operator on a range acts on the things in it, and it can cut
  them at the edges (`d` on a range cuts a clip in two).
- An object is a thing with an id: a clip, a note, a point of a curve, a
  controller move, a node of the devices graph, a lane, a part. An
  operator on an object acts on the whole thing.

Reason: one operator must have one meaning on a set. `d` on a range
empties time, and `d` on a clip deletes the clip. A set of both would
need a rule for each pair. Keys convert between the families (`s` makes
objects from ranges, part 4.3).

The first member decides the family:

| How the set starts | Family |
| --- | --- |
| `v`, `V` or `Ctrl-v`, then a motion that grows it | ranges |
| A text object of time: `ib`, `ir`, `ar`, `il`, `ie` in the arrange view | ranges |
| A text object of things: `ic` in the arrange view; `in`, `ic`, `iv`, `ip`, `i=` in the piano roll; `in`, `ib`, `ir` in the devices view | objects |
| `v` and then `m` before any motion, on a thing | objects (that thing) |
| A click on a thing, or a box of the pointer | objects |
| `:select` | objects |

### 2.2 Order, merge and the primary member

- Members are in the order of the view: by start tick, then by row. In
  the devices view, by the order of the signal.
- Two ranges that share a tick on a row merge into one. Two ranges that
  only touch stay two, so a split into bars keeps its bars.
- An object is in a set at most one time.
- The primary member is the last member that a key added. The cursor
  is on it. `K` describes it, `o` swaps its ends, and the motions of a
  range set grow it. When a key takes the primary member out, the next
  member in the order becomes the primary member.

### 2.3 Where a set lives: the subject, else the window

A set lives on the subject of an editor when the window shows one, and
on the window when it does not.

- An editor of a subject (`paw.editor`, ADR 0087) keeps the set on its
  subject: the clip, or the clips that the roll edits. Each window of an
  editor of that subject shows the same set, as each shows the same
  cursor (ADR 0096: the roll and the event list side by side, with
  `paw.opt.editor_follow`). A key of the set in the roll changes the
  set that the event list shows. While `paw.opt.editor_follow` is false,
  each window keeps its own set, as each keeps its own cursor.
- A view with no subject (the arrange view, the devices view, the
  mixer, the graph view) keeps the set on the window. Two windows of the
  arrange view (`Ctrl-w v`) have two sets.
- The last set for `gv` lives in the same place as the set.
- The seat that has the focus types into the set of the focused window,
  or of its subject. The project does not save a set.

Reason: a set of notes is about the clip, as the cursor of an editor
is. Two editors of one clip with two sets would make an operator in one
window act on a set that the other window does not show. The windows of
the arrange view are two places of work, as two windows on one buffer
in Vim are. A set in the keymap, as today, follows the focus and leaks
between them.

## 3. Select, then act

Normal mode stays the mode of Vim: an operator, then a motion or a text
object. Visual mode is where a set grows. Each key of the set is in
visual mode only, on a key that visual mode does not use today, so no
key of Vim and no key of paw changes its meaning. The motions stay
motions (the key rule).

### 3.1 The keys of a set

| Keys | In visual mode |
| --- | --- |
| `m` | Adds a member. In a set of objects: adds the thing under the cursor, or takes it out when it is in the set. In a set of ranges: keeps the range that grows as a member, and the next motion only moves the cursor, until `v` starts a new range there. With a count on objects: that many things, along `w`. |
| `Backspace` | Takes the primary member out. The next member becomes the primary member. With one member, visual mode ends. |
| `,` | Keeps only the primary member. |
| `]m` `[m` | Make the next or the previous member the primary member, and move the cursor to it. A count goes that many members. |
| `s` | Selects the things in the set: a prompt takes a query, and each range becomes the things in it that match. An empty query takes every thing of the main kind of the view. The set becomes a set of objects. |
| `g/` | Keeps the members that match a query, from a prompt. A range matches when a thing in it matches. |
| `g!` | Keeps the members that do not match a query. |
| `Alt-s` | Splits each range at the bar lines. A count gives the bars of each piece: `2 Alt-s` gives pieces of two bars. |
| `Alt-S` | Splits each range by a prompt: a note value (`1/8`, `1/8t`), bars (`2bar`), or a pattern of steps (`x.x.`). |
| `Esc` | Ends visual mode. The set stays for `gv`. |
| `K` | Describes the set and its primary member (part 9). |

In normal mode, `gv` gives the last set of the window back, with its
primary member. A member whose thing is gone stays out, and the message
says how many went.

The keys come from Kakoune and Helix where paw has the key free: `s`
selects in, `,` keeps the primary member, `Alt-s` splits as Helix
splits lines. Where paw uses the key of Helix for another thing, the
design takes a key with the same idea in paw:

- `K` describes in paw, so keep and remove are `g/` and `g!`. They read
  as the Ex commands `:g/` and `:g!` read: the things that match, the
  things that do not.
- `S` splits clips in the arrange view, so the split of a selection is
  `Alt-s` and `Alt-S`.
- `(` and `)` are the phrase motions of the piano roll, so the next
  member is `]m`, by the rule of `]x`: the next item of a list.
- `Alt-k` moves a part up, and `Alt-j` `Alt-k` are one pair in every
  view, so keep is not on `Alt-k` as in Kakoune.

The capture of every mapping in the default configuration shows `m`,
`s`, `Backspace`, `]m`, `[m`, `g/`, `g!`, `Alt-s` and `Alt-S` free in
visual mode in every view. `,` is free in visual mode outside the text
buffers. The text buffers keep the keys of Vim for text, and they get
no set.

### 3.2 `m` in a set of ranges

A range set needs a way to move without growing a range. The rule is
short. After `m`, the cursor moves and grows nothing. `v` puts the
anchor of a new range at the cursor, and the next motions grow it.
`v` on a range that grows ends visual mode, as in Vim.

```text
v 3l      the first range grows over four cells
m         the range is a member; the cursor moves free
W W       two bars later
v 3l      a second range grows from there
d         deletes both, in one undo step
```

### 3.3 The pointer

A click on a thing makes a set of that thing, in visual mode. `Ctrl`
and a click is `m`. `Shift` and a click adds the things between the
primary member and the click. A box adds what it touches. The stores
of chosen clips, chosen notes and chosen moves go: the pointer and the
keys edit one set.

## 4. Operators, values and commands on a set

### 4.1 One operator, every member, one undo step

An operator gets the whole set. It acts on each member, and the change
is one undo step. The name of the step has the count:
`undid Delete 5 clips`.

- An operator of a range acts from the last member to the first, so a
  delete with `paw.opt.ripple` does not move a member that waits.
- An operator that needs one piece refuses a set with more pieces and
  says why. `gs` in the devices view wraps nodes in a row of one branch,
  so on three pieces it says
  `gs wraps nodes that follow each other in one branch: the selection has 3 pieces`.
- `J` joins the clips of each part in the set, one clip for each part.
- `c` empties each member, then starts insert mode at the primary
  member.

### 4.2 Values and counts

`+` `-` `Ctrl-a` `Ctrl-x` and `[` `]` change the value of each member,
with the count as the step: `12+` moves each note of the set up an
octave. `>` `<` with a count move each member. The status line and the
message give the count of members that changed.

### 4.3 Commands and `'<,'>`

`:'<,'>` names the set. A command with a range runs once over the set,
and a command that declares that it runs on each piece runs once for
each member, in one undo step. `:'<,'>normal keys` types the keys at
each member. `:select query` with `'<,'>` selects the things in the
set, the same as `s`.

New commands give the set keys a name to type and to map:

| Command | Effect |
| --- | --- |
| `:selection.keep query` | Keeps the members that match. `!` keeps those that do not. |
| `:selection.split how` | Splits the ranges: `bar`, `2bar`, a note value, or a pattern of steps. |
| `:selection.primary` | Keeps only the primary member. |

## 5. Registers, dot, macros

### 5.1 Registers

A yank of a set keeps each member as a piece, with its offset in ticks
and rows from the first member. A register of one member is a set of
one piece, so every register has one shape.

| Paste | Effect |
| --- | --- |
| `p` in normal mode | Puts every piece at the cursor, each at its offset. The gaps between the pieces stay. |
| `p` in visual mode, a register of one piece | Puts the piece into each member. |
| `p` in visual mode, as many pieces as members | Puts piece 1 into member 1, piece 2 into member 2, and so on. |
| `p` in visual mode, other counts | Refuses: `the register has 3 pieces and the selection 5`. |

`:registers` shows a set as its count and span: `5 notes, bars 1–8`.

### 5.2 Dot

- In normal mode, `.` after a change on a set of ranges puts the same
  shape at the cursor: each member keeps its offset from the primary
  member. After a change on a set of objects, `.` acts on the thing
  under the cursor, as `n.` in Vim acts on the next match.
- In visual mode, `.` does the last change on each member of the set
  that is open now.

Reason: a set of objects has no shape that can move to the cursor. A
set of ranges has one, and Vim repeats a visual change on the same
amount of text from the cursor.

The keymap keeps the last change as a record (the operator, its count,
its register and the shape), not as keys. A replay of keys cannot make
the same set again, because `m` and `]m` depend on where the cursor
was.

### 5.3 Macros

`@a` in visual mode plays the macro at each member, from the last
member to the first, in normal mode, with the cursor at the start of
the member or on its thing. All the runs are one undo step. A run that
fails stops the rest, and the message says where:
`played @a at 3 of 5 clips: stopped at Pad 7: no notes`. `u` takes all
the runs back. A macro that is recorded while a set is open records
keys, as today.

## 6. Keep and remove by a query

The prompt of `s`, `g/` and `g!` takes the language of
[the structural queries](../../../docs/reference/queries.md). A test alone
names the main kind of the view: `vel<40` is `note[vel<40]` in the
piano roll, and `kind=compressor` is `device[kind=compressor]` in the
devices view. `Tab` completes the fields and the values of the things
in the set.

| On | `g/` keeps | `s` makes |
| --- | --- | --- |
| a set of objects | the objects that match | the things inside each object that match (the notes of a clip) |
| a set of ranges | the ranges that hold a match | the things in each range that match |

A query that keeps nothing does not change the set:
`no note matches vel<40: the selection stays`. Reason: an empty set
ends visual mode, and the work of the set is then gone for a typo.

## 7. Split

`Alt-s` and `Alt-S` cut each range into pieces. The lines come from
`paw.timegrid`, so a split obeys the meter, the swing and the scope of
the window.

| Prompt | Pieces |
| --- | --- |
| `bar`, `2bar` | One bar, two bars, from each bar line |
| `1/8`, `1/8t`, `1/4` | The cells of that grid |
| `x.x.` | The cells of the grid of the window, from each bar line. `x` keeps the cell, `.` drops it, and the pattern starts again at each bar line. On a grid of 1/8, `.x` gives the offbeats. |

On a set of objects, a pattern keeps the members by their place in the
order (`x.` keeps every other note), and the other prompts refuse:
`split works on ranges; press s first to take the notes`.

## 8. Undo and feedback

- A key of the set changes no project data and makes no undo step. `gv`
  gives a set back. Reason: the undo tree is the history of the project.
  A set is a state of the window, as the cursor is.
- An operator, a value key, a command, a macro or a paste on a set is
  one undo step.
- Each key of the set gives a message:

| Key | Message |
| --- | --- |
| `m` | `added Pad 7: 3 clips` or `took out Pad 7: 2 clips` |
| `Backspace` | `took out Pad 7: 2 clips left` |
| `,` | `kept the primary: Pad 8` |
| `s` | `selected 12 notes in 3 ranges` |
| `g/`, `g!` | `kept 4 of 9 notes (vel<40)` |
| `Alt-s` | `split into 8 ranges of 1 bar` |
| `Alt-S` | `split into 8 ranges by .x` |
| `gv` | `5 clips again` or `4 of 5 clips again: 1 is gone` |

The status line gives the set in its chip, in place of the chip of
today: the count, the kind, the place of the primary member and the
span: `3 clips 3/3 · bars 4–8`. A set of ranges says `ranges`:
`8 ranges 1/8 · bars 1–8`. The mode name is `VISUAL` for every set of
objects. `V-LINE` and `V-BLOCK` stay for a set of ranges of that shape,
so `vic` in the roll says `VISUAL` and not `V-BLOCK`.

## 9. `K` on a set

In visual mode, `K` opens the description of the set, then of its
primary member, then the keys of the set:

```text
 3 clips on 1 part · bars 4–8 · 12 notes, C3 to G4
 primary 3/3  Pad 8   bar 8, 1 bar, 4 notes, vel 40–100
 m add · ]m next · , primary · s select in · g/ keep · Alt-s split
```

## 10. Screens

The screens come from captures of main at the two sizes, with the set
drawn in. The capture is text, so a mark stands for a color here: `▒`
is a cell of a member in the color `Visual`, and `▓` is a cell of the
primary member in the color `VisualPrimary` (brighter, and bold text).
Without colors (`paw.opt.ascii`, a terminal of 16 colors), a member is
in reverse video and the primary member is in reverse video and
underlined.

### 10.1 Arrange view, 80x24

Example task 1, after `m` on the third clip.

```text
 Song 8.1           │1       3      ▕5       7       9       11      13      15
 1 ▌ Drums     MSRI │▏Dru▏Dru▏   ▏Dru▏Dru▏   ▏Dru▏Dru▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌in ──────── 0.0 │  ▀   ▀ ▏     ▀   ▀ ▏     ▀   ▀ ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌   C            │▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▏   ▏   ▏   ▏   ▏   ▏
 2 ▌ Bass      MSRI │▏Bas▏   ▏Bas▏Bas▏   ▏Bas▏Bas▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌in ──────── 0.0 │  ▀ ▏     ▀   ▀ ▏     ▀   ▀ ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌   C            │▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 3 ▌ Keys      MSRI │▏   ▏Key▏Key▏   ▏Key▏Key▏   ▏Key▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌in ──────── 0.0 │▏     ▀   ▀ ▏     ▀   ▀ ▏     ▀ ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌   C            │▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▏   ▏   ▏   ▏   ▏   ▏   ▏
 4 █ Pad       MSRI │▏Pad▏Pad▏   ▒Pad▒Pad▒   ▏Pad▓Pad▓   ▏   ▏   ▏   ▏   ▏   ▏
   █in ──────── 0.0 │  ▀   ▀ ▏   ▒ ▀ ▒ ▀ ▒     ▀ ▓ ▀ ▓   ▏   ▏   ▏   ▏   ▏   ▏
   █   C            │▄▀ ▄▄▀ ▄▏   ▒▀ ▄▒▀ ▄▒   ▄▀ ▄▓▀ ▄▓   ▏   ▏   ▏   ▏   ▏   ▏
 5 ▌ Lead      MSRI │▏Lea▏   ▏Lea▏Lea▏   ▏Lea▏Lea▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌in ──────── 0.0 │  ▀ ▏     ▀   ▀ ▏     ▀   ▀ ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌   C            │▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
       o new part   │
                    │
                    │
                    │
                    │
   ▌ Master         │
 VISUAL·arrange  ■ 8.1.00 │ 120 bpm 4/4 │ 3 clips 3/3 · bars 4–8 ● untitled
 m add · ]m next · , primary · s select in · g/ keep · K   :help visual-sets
added Pad 8: 3 clips
```

At 80 columns a clip of one bar is four cells, so the edges of a member
carry the mark (`▒Pad▒`), and the cells of its notes carry it too. The
hint line gives the keys of the set while a set is open.

### 10.2 Arrange view, 120x40

The same set. The wider status line keeps the grid and the time.

```text
 Song 8.1                   │1       3      ▕5       7       9       11      13      15      17      19      21      23
 1 ▌ Drums          M S R I │▏Dru▏Dru▏   ▏Dru▏Dru▏   ▏Dru▏Dru▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌in ──────────────── 0.0 │  ▀   ▀ ▏     ▀   ▀ ▏     ▀   ▀ ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌   C                    │▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 2 ▌ Bass           M S R I │▏Bas▏   ▏Bas▏Bas▏   ▏Bas▏Bas▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌in ──────────────── 0.0 │  ▀ ▏     ▀   ▀ ▏     ▀   ▀ ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌   C                    │▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 3 ▌ Keys           M S R I │▏   ▏Key▏Key▏   ▏Key▏Key▏   ▏Key▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌in ──────────────── 0.0 │▏     ▀   ▀ ▏     ▀   ▀ ▏     ▀ ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌   C                    │▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 4 █ Pad            M S R I │▏Pad▏Pad▏   ▒Pad▒Pad▒   ▏Pad▓Pad▓   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   █in ──────────────── 0.0 │  ▀   ▀ ▏   ▒ ▀ ▒ ▀ ▒     ▀ ▓ ▀ ▓   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   █   C                    │▄▀ ▄▄▀ ▄▏   ▒▀ ▄▒▀ ▄▒   ▄▀ ▄▓▀ ▄▓   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 5 ▌ Lead           M S R I │▏Lea▏   ▏Lea▏Lea▏   ▏Lea▏Lea▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌in ──────────────── 0.0 │  ▀ ▏     ▀   ▀ ▏     ▀   ▀ ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ▌   C                    │▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▄▀ ▄▄▀ ▄▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
       o new part           │
                            │
                         (19 empty rows)
   ▌ Master                 │
   ▌   ▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀ 0.0 │
 VISUAL·arrange  ■ 8.1.00 │ 0:14.0 │ 120 bpm 4/4 │ grid 1/1 │ 3 clips 3/3 · bars 4–8      ● untitled │ null 48k 512
 m add · ]m next · [m previous · , primary · Backspace take out · s select in · g/ keep · Alt-s split · K describe
added Pad 8: 3 clips
```

### 10.3 Piano roll, 80x24

Example task 2, after `s` with `pitch=f#2`: the hats on the offbeats of
bar 1. The primary member is the last hat. A grid of 1/8 is eight cells
at this zoom.

```text
▌ Drums › Beat 1                                          F#2 1.4.50 v80 · 1/8
     ▼1                                                             ]2
A#2  ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
F#2 •╌╌╌╌╌╌╌╌▒▒▒▒▒▒▒▒╌╌╌╌╌╌╌╌▒▒▒▒▒▒▒▒╌╌╌╌╌╌╌╌▒▒▒▒▒▒▒▒╌╌╌╌╌╌╌╌▓▓▓▓▓▓▓▓▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
D2   ▏   ▏   ▏   ▏   ╌╌╌╌╌╌╌╌▏   ▏   ▏   ▏   ▏   ▏   ╌╌╌╌╌╌╌╌▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
▁C2▁▁╌╌╌╌╌╌╌╌▏   ▏   ▏   ▏   ▏   ▏   ╌╌╌╌╌╌╌╌▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
vel  ▏       ▒       ▏       ▒       ▏       ▒       ▏       ▓
     █       █       █       █       █       █       █       █
 VISUAL·pianoroll  ■ 1.4.50 │ 120 bpm 4/4 │ 4 notes 4/4 · bar 1    ● untitled
 m add · ]m next · , primary · s select in · g/ keep · [ softer · K
selected 4 notes in 4 ranges
```

The velocity lane marks the bars of the members, so a change of `[`
shows where it acts.

### 10.4 Piano roll, 120x40

The same set. The taller window shows more pitches, and the wider
status line keeps the grid and the time.

```text
▌ Drums › Beat 1                                                                                  F#2 1.4.50 v80 · 1/8
     ▼1                                                             ]2
A#2  ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
F#2 •╌╌╌╌╌╌╌╌▒▒▒▒▒▒▒▒╌╌╌╌╌╌╌╌▒▒▒▒▒▒▒▒╌╌╌╌╌╌╌╌▒▒▒▒▒▒▒▒╌╌╌╌╌╌╌╌▓▓▓▓▓▓▓▓▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
D2   ▏   ▏   ▏   ▏   ╌╌╌╌╌╌╌╌▏   ▏   ▏   ▏   ▏   ▏   ╌╌╌╌╌╌╌╌▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
▁C2▁▁╌╌╌╌╌╌╌╌▏   ▏   ▏   ▏   ▏   ▏   ╌╌╌╌╌╌╌╌▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
     ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
vel  ▏       ▒       ▏       ▒       ▏       ▒       ▏       ▓
     █       █       █       █       █       █       █       █
 VISUAL·pianoroll  ■ 1.4.50 │ 0:01.8 │ 120 bpm 4/4 │ grid 1/8 │ 4 notes 4/4 · bar 1      ● untitled │ null 48k 512
 m add · ]m next · [m previous · , primary · Backspace take out · s select in · g/ keep · [ softer · K describe
selected 4 notes in 4 ranges
```

### 10.5 Devices view, 80x24

Example task 3, after `g/` with `kind=compressor` and `Backspace`. The
chain wraps at 80 columns with `↩`, as today.

```text
▌ Devices  Bus · 2 nodes 2/2                                     7 dev · 8.1 ms
 Bus › Compressor
 in ━▶ EQ        ▁ ━▶ ▒Compress…▒━▶ Saturati… ▁ ━▶ ▓Compress…▓↩
       1 on Off      ▒threshold ▒    drive 6.0 …    ▓ratio 4:1 ▓
 ↪ ━▶ Delay     ▁ ━▶ Compress… ▁ ━▶ Limiter   ▁ ━▶ out
       time 1/8       ratio 2:1      ceiling -1…
▌ Inspector  Compressor
  Threshold    ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━●─────────────── -18.0 dB A L
  Ratio        ━━━━━━━━━━━━━━━━━━━━●──────────────────────────────   4:1 A L
  Attack       ━━━━━━━━━━●────────────────────────────────────────  10 ms A L
 ▾ Compressor ▾                                                      ↑ ↓ ×  on
 + add a device
 → Master ▾                                                             + send
 VISUAL·devices  ■ 1.1.00 │ 120 bpm 4/4 │ 2 nodes 2/2               ● untitled
 m add · ]m next · , primary · g/ keep · gc bypass · K       :help visual-sets
took out Compressor: 2 nodes left
```

### 10.6 Devices view, 120x40

```text
▌ Devices  Bus · 2 nodes 2/2                                                                             7 dev · 8.1 ms
 Bus › Compressor
 in ━▶ EQ          ▁ ━▶ ▒Compressor  ▒━▶ Saturation  ▁ ━▶ ▓Compressor  ▓━▶ Delay       ▁ ↩
       1 on Off        ▒threshold -1…▒    drive 6.0 dB     ▓ratio 4:1    ▓    time 1/8
 ↪ ━▶ Compressor  ▁ ━▶ Limiter     ▁ ━▶ out
       ratio 2:1        ceiling -1.0…
▌ Inspector  Compressor
  Threshold    ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━●────────── -18.0 dB A L
  Ratio        ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━●──────────────────────────────────────────────────────   4:1 A L
                                       (the other parameters of the primary member)
 ▾ Compressor ▾                                                                                              ↑ ↓ ×  on
 + add a device
 → Master ▾                                                                                                     + send
 VISUAL·devices  ■ 1.1.00 │ 0:00.0 │ 120 bpm 4/4 │ grid 1/4 │ 2 nodes 2/2                  ● untitled │ null 48k 512
 m add · ]m next · [m previous · , primary · Backspace take out · g/ keep · gc bypass · K describe
took out Compressor: 2 nodes left
```

The inspector shows the primary member. A value key in the inspector
changes the parameter on each member of the set that has it, as the
inspector does today for the devices that `v` selects.

## 11. Example tasks

### 11.1 Transpose the pad of both verses, not the chorus

The song has a verse in bars 4 and 5 and a verse in bar 8. The chorus
is bar 7. The musician wants the pad of the verses an octave up.

1. On the Pad part at bar 4, `vic` selects the clip. The set has one
   clip. The status line says `1 clip 1/1 · bar 4`.
2. `w` moves to the clip of bar 5. In a set of objects, a motion only
   moves. `m` adds it: `added Pad 5: 2 clips`.
3. `w` `w` go past the chorus to bar 8. `m` adds it:
   `added Pad 8: 3 clips` (screen 10.1).
4. `12+` moves the notes of the three clips up 12 semitones:
   `moved 12 notes up 12 semitones in 3 clips`. One undo step.
5. The musician hears that bar 5 is wrong. `u` takes all of it back.
   `gv` gives the set back, `[m` goes to Pad 5, `Backspace`
   takes it out, and `.` in visual mode moves the two other clips.

### 11.2 Softer hats on the offbeats

A drum clip of one bar has a hat on each eighth. The musician wants the
hats on the offbeats softer.

1. In the piano roll, `vie` selects the time of the clip (one range).
2. `Alt-S` and `.x` with `Enter` split the range into the offbeat cells
   of the grid of 1/8: `split into 4 ranges by .x`.
3. `s` and `pitch=f#2` with `Enter` take the hats in those cells:
   `selected 4 notes in 4 ranges` (screen 10.3).
4. `3[` lowers the velocity of each by 30:
   `velocity down 30 on 4 notes`. One undo step.

The same set in Ex is
`:'<,'>selection.split .x` then `:'<,'>select note[pitch=f#2]`.

### 11.3 Bypass three compressors of a long bus

A bus has seven devices, with three compressors. The musician wants to
hear the bus without the first two compressors, and keep the last one.

1. In the devices view, `vie` selects the chain (one range of seven
   nodes).
2. `g/` and `kind=compressor` with `Enter` keep the compressors:
   `kept 3 of 7 nodes (kind=compressor)`.
3. The primary member is the last compressor. `Backspace` takes it out:
   `took out Compressor: 2 nodes left` (screen 10.5).
4. `gc` bypasses both: `bypassed 2 devices`. One undo step.
5. `gv` and `gc` play them again.

## 12. The contract and the scene

### 12.1 What `paw.*` gets

| Contract | Change |
| --- | --- |
| `paw.selection` (new, layer input) | `get(win?)`, `last(win?)`, `set(sel, win?)`, `clear(win?)`, `each(sel, fn)` in the safe order, `keep(sel, query, invert?)`, `within(sel, query)`, `split(sel, how)`, `with(sel, fn, ...)` (what `'<,'>` uses), `describe(sel)`, and the constructors `ranges(regions)` and `objects(kind, refs)`. |
| `paw.selection.kind(name, spec)` (new) | An extension declares a kind of object for its view: how to find the thing at the cursor, its region, the things in a region, its query kind and its words for messages. The drum grid, the score and the vocal editor use it. The core registers clips, notes, points, moves, nodes, lanes and parts through the same function. |
| `contracts.Selection`, `Member`, `ObjectRef`, `SelectionFamily`, `MemberShape` (new records and closed lists of values) | Part 2. |
| `contracts.Region` | Loses `clips`, `notes`, `nodes`, `visual` and `object`: a member keeps what it names in `ref`. Keeps the rows, the ticks, the shape, `scope` and `entire`. |
| `paw.keymap.operator(lhs, fn, opts)` | `fn(sel, ctx)` gets the set. With `each = true`, the keymap calls `fn(region, ctx)` once for each member, last to first, in one undo step. |
| `paw.keymap.textobject(lhs, fn, opts)` | `fn(ctx)` returns a `Selection` (one member or many). |
| `paw.keymap.selection`, `last_selection`, `with_selection` | Go. `paw.selection.get`, `last` and `with` replace them. |
| `paw.frontend.chosen_clips`, `chosen_notes`, `chosen_refs`, `chosen_text` | Go. `paw.frontend.selection()` gives the summary of the set of the focused window. |
| `paw.controls.select`, `select_box`, `chosen`, `remove` | Read and write the set of the lane window (kind `move`). |
| `contracts.CommandRange` | `selection` becomes a `Selection`. `region`, `pitches` and `clip_ids` go. A command declares `each = true` to run once for each member. |
| `contracts.EditorSubject.selection` | A `Selection`, kept on the subject and shared by the windows of its editors (part 2.3). `paw.editor.follow()` also tells each window of the subject that the set changed. |
| Events | `selection.changed` with the window, the view, the family and the count. |
| Registers | A register of a set has `pieces`, each with its offset in ticks and rows. |
| The keymap | The last change is a record (operator, count, register, shape), not keys. |

### 12.2 What the scene gets

- `Modal.selection` becomes a summary: the view, the family, the kind,
  the count, the place of the primary member and the text of the chip.
  The members do not go in `Modal`, because `Modal` goes out on each
  key and a set can have thousands of notes.
- The view draws its members. A prop `mark` (`member` or `primary`)
  goes on the props that a member can be: a clip, a note, a point, a
  move, a node card, a part header. A range member is a fill with the
  role `selection` or `selection/primary`.
- The theme gets the group `VisualPrimary`.

`paw-scene` changes, so the graphical window can stop building. The new
field has a default in serde, so a scene of today reads, and the window
draws no mark until it reads the new prop.

## 13. Decisions

| Question | Decision | Reason |
| --- | --- | --- |
| Is a set always on, as in Kakoune? | No. Normal mode stays the grammar of Vim, and a set lives in visual mode and in `gv`. | The users know Vim. The key rule keeps `h` `j` `k` `l` as motions, and a set that is always on makes each motion a change of the set. |
| Ranges and objects in one set? | No, one family for each set. | One meaning for each operator (part 2.1). |
| One set for the seat, the window or the subject? | The subject of an editor, shared by its windows while `editor_follow` is on; else the window. | The set is about the clip, as the cursor is. Two windows of the arrange view are two places of work (part 2.3). |
| Is a change of the set an undo step? | No. `gv` and `Backspace` give the way back. | The undo tree is the history of the project. |
| What does a query that keeps nothing do? | Nothing, with a message. | An empty set ends visual mode and loses the set. |
| Merge ranges that touch? | No, only ranges that overlap. | A split into bars must keep its bars. |
| `p` with a count of pieces that differs from the members? | Refuse, with the counts. | A cycle of pieces gives a result that the user did not see. |
| `.` after a change on objects? | The thing under the cursor. | A set of objects has no shape to move. |
| A macro over a set that fails? | Stop, keep what ran, one undo step, a message. | The same as a macro in Vim. `u` takes it all back. |
| `m` of the curve editor (CE1) | `m` in visual mode, the same as in every view. In normal mode, `m` stays the key of marks. | `m` is a mark in normal mode in every view, the curve editor too. `vm` selects the point under the cursor. |
| Text buffers? | No set. They keep visual mode of Vim. | They are text, and the keys of Vim for text stay (the key rule). |
| `,` when `paw.opt.leader` is `,`? | The leader wins, and `:selection.primary` stays. `:lua =paw.keyrule.broken()` names the clash. | A leader of `,` is a choice of the user. |

## 14. Bundles

| Bundle | Content | Waits for |
| --- | --- | --- |
| SS1 | The model and the keys in the arrange view and the piano roll: `paw.selection`, the records, one owner of the region, operators on a set, `m`, `Backspace`, `,`, `]m` `[m`, `gv`, `K`, the chip, the scene summary and the `mark` prop, the pointer into the set, the set on the subject of an editor and shared by its windows, every caller moved | nothing |
| SS2 | Query and split: `s`, `g/`, `g!`, `Alt-s`, `Alt-S`, `:selection.*`, `:select` and `'<,'>` on a set | SS1 |
| SS3 | Registers of pieces, `p` on a set, dot as a record, `@a` and `:normal` on each member | SS1 |
| SS4 | The other views: the devices view, the lanes of the arrange view and the roll, the mixer, the curve editor, and the kinds of the drum grid, the score and the vocal editor through `paw.selection.kind` | SS1 |

CE1 waits for SS1. It builds the kind `point` of the curve editor with
`paw.selection.kind`, and SS4 then does not need to.
