# The order of a turn

<!-- tags: scripting-turn -->

paw does its work in turns, and each turn runs the same steps in the same order. A key you press, a timer of an extension and a request of a connection each run in a turn. The list below gives the steps, so that an extension knows what it sees when its code runs.

## The steps of a turn

1. **Background jobs on the manual clock.** With `paw --clock manual`, paw first runs the background jobs that were asked for since the last turn, such as a bake or a measurement of a sound file, each to its end and in the order they were asked for. On the wall clock each job runs on its own and doesn't wait for a turn.
2. **Messages.** paw takes the messages that came since the last turn, in the order they came. These are the keys, the mouse and the size of each terminal, the requests of connections, and the MIDI that came in from ports, which gives `midi.*` events. Then paw hears the output of helper programs, with `proc.output` events. The input of a terminal that has a seat of its own runs in that seat, and the rest of the turn runs in the seat of the instance. When paw goes from that seat to another one, it first gives the messages of the commands that it ran in that seat, so the next frame of that terminal shows them.
3. **Upkeep.** paw looks after the plugins (their idle calls and their loads), the files that changed on the disk, the bakes, the renders and the measurements of the mix. A render or a measurement of the mix asks here for its plugins to be ready, and on the manual clock the turn after its start waits for its end. With the stepped audio backend of the tests (`paw --audio step`), the engine first plays the blocks up to the time of the turn. Then paw reads the counters of the audio engine, such as the xruns. When one went up, paw writes a warning in the log and draws the screen again, so the status line and each connection that watches the state show the new count.
4. **Timers.** paw runs the timers that are due at the time of the turn, in the order of their due times.
5. **The end of the turn.**
    1. paw sends the edits of the turn to the engine. Automation that a control holds is written, and the media files are read ahead of the playhead.
    2. paw sends the change events of the edits to their handlers: first the whole list as one `changes` event, then each event by its name. A handler can edit the project too, and paw then sends the events of those edits, for up to 64 rounds. Each round also sends `cursor.moved`, `view.scrolled`, `scope.changed` and `selection.changed` for each seat and window that changed since the round before.
    3. paw sends `edit.before`, `edit.after`, `view.opened` and `view.closed`. Then it sends the scenes and the state to the connections.
    4. paw tells the kernel whether it can take the next keys by itself. It can when the arrange view has the keyboard in any window, with no key that waits in Lua. Closed groups, closed folds of parts, closed folds of time, closed blocks, open lanes, parts open in place under their return row, and a scope with an end in time, such as a subproject, don't stop it. Then a count, the moves `j`, `k`, `gg`, `G`, `w` and `b`, and `Ctrl-o` and `Ctrl-i` in the scope of the window run with no Lua. The kernel keeps the jump list, so the place that `gg` or `G` jumps from goes on it at once. While a fold of time or a block is closed, or the scope has an end in time, only the count and the moves run in the kernel, and the operators, the edits, visual mode and the walk of the jump list with `Ctrl-o` and `Ctrl-i` go to Lua. In visual mode, `d` and `y` run with no Lua on the range that `v` or `V` made, with a register and a count. Lua runs them when the range is a rectangle, holds more than one range or a text object, ends at a time that is not where the kernel last read the grid, or the window shows a part that is open in place. The piano roll in normal mode, with a clip open and no scope in its window, runs a count and the moves `h`, `j`, `k`, `l`, `J`, `K`, `Ctrl-d` and `Ctrl-u` with no Lua, and a move to a new pitch plays it. There `d` and `y` with their own key again, with one of these moves or with the note objects `in` and `an` (`dd`, `dj`, `yl`, `din`), `x`, `p` and `P`, a register (`"a`), `q`, `@` and `.` run with no Lua too, and so do `+`, `-`, `Ctrl-a`, `Ctrl-x`, `[` and `]` on the note under the cursor. In both views, `u` and `Ctrl-r` run with no Lua, unless a handler listens for the undo, for the redo or for every event. While the command line or another prompt has the keys, the kernel edits the text, walks the history and completes the names of commands with no Lua. Lua runs Enter, the keys of a prompt's own, the completion of the arguments of a command, and the preview of a line with a range or with `:s`, `:g` or `:v`. A text buffer in normal mode, with no float, hover or grabber, runs a count, its moves (`h`, `j`, `k`, `l`, `w`, `b`, `e`, `W`, `B`, `E`, `0`, `^`, `$`, `;`, `,`, `Ctrl-d` and `Ctrl-u`), the edits `x`, `X`, `J`, `~`, `p`, `P`, `u`, `Ctrl-r`, `Ctrl-a` and `Ctrl-x`, and the operators `d`, `y`, `gu`, `gU` and `g~` with their own key again (`dd`, `yy`) with no Lua. A handler of `textbuf.changed` hears each of these edits once, at the end of the turn, and the edits stay in the kernel. Each other key goes to Lua, and so does each key that comes after it in the same turn.
    5. paw closes the undo step. The edits of the turn are one step.

    paw runs steps 2 to 4 in Lua, and only when Lua has work there. Lua has work when a Lua function ran in the turn, such as a key that Lua takes, a mouse event, a timer or a request. Lua also has work when the turn made change events, or an event that a handler listens for, such as `cursor.moved`. A turn in which the kernel took the keys and nothing listens, such as `j` in the arrange view or in the mixer, runs no Lua at its end. While a connection watches the screen with `frontend.watch` or `scene.watch`, a turn that changed the screen has work too. One case has none: when only `frontend.watch` watches and the turn only moved the cursor in the arrange view, paw sends the new state itself.
6. **Wait.** paw waits until a message comes, work in the background ends, or the next timer is due. Each background job wakes paw when it ends. While a plugin window is open or a plugin asks for a call, paw also takes a turn about 60 times a second. When nothing is due and nothing runs, paw sleeps until something happens.

After a turn that changed the screen, paw draws it again on each terminal. paw lays out the windows and draws their edges. A view draws only a window that changed, and the other windows keep their cells (see [A stamp for each window](lua-views.md#a-stamp-for-each-window)). paw draws the tab line itself. Then it puts the boxes over the windows: the hover of `K`, a float, the list of keys that can follow, the list of the command line and each open menu. paw draws the edge and the title of each box, and a box whose content stays the same keeps its cells, so a key in a float draws only the float.

When the frame scrolls a window, or makes another event that a handler listens for, paw ends the turn again after the frame, so the handler hears it at the end of the same turn.

While the song plays, and for a moment after paw plays a note, paw also draws the parts of the screen that move, at most `paw.opt.fps` times a second. A message leaves the command line when `paw.opt.message_time` ends. paw times these frames itself, so they're not timers of Lua, and a timer of an extension doesn't run on them.

## What follows from the order

- When a key and a timer are due in the same turn, the key runs first. MIDI that came in is heard before the timers too.
- A timer that a handler starts with no delay runs in the next turn, not in the turn that started it.
- Code that reads the project in a change handler sees the edits that the engine has. `paw.flush()` does steps 5.1 and 5.2 at once, in the middle of a turn.
- A request of a connection is a turn of its own. Its events are sent and its undo step closes before paw answers it.
- `paw.api.step()` takes one turn. `paw.wait(ms)` takes a turn at each due time on the way. Code that waits in a handler gets the MIDI and the helper output, but the keys and the requests wait for the turn that is running to end.

## Times

| Function | Clock |
| --- | --- |
| `paw.api.now()` | The time of the turn: the clock that timers and delays use. With `paw --clock manual` it moves only when a script waits. |
| `paw.api.real_ms()` | The time on the wall, to measure how long work takes. |

See also [Events](events.md), [Timers, programs and other modules in Lua](lua-other.md) and [Programs](programs.md).
